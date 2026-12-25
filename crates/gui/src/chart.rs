//! The window of a Chart block: its states and transitions, drawn and edited.
use crate::panels::skin;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use rustlab_core::sim::chart::{Chart, Data, Scope, State, Trans};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    State(usize),
    /// The border of a state, where transitions begin.
    Edge(usize),
    Corner(usize),
    Trans(usize),
    Nothing,
}
enum Drag {
    None,
    Pan,
    Move(usize, Pos2),
    Size(usize),
    Arrow(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    State(usize),
    Trans(usize),
}
pub struct View {
    /// The Chart block, in the diagram that is open.
    pub id: u32,
    chart: Chart,
    /// Text that `chart` came from.
    text: String,
    picked: Option<Pick>,
    drag: Drag,
    edit: Option<(Pick, String, bool)>,
    data: Option<String>,
    source: Option<String>,
    menu: Pos2,
    note: String,
    origin: Vec2,
    pub zoom: f32,
    fit: bool,
    area: Rect,
}

fn data_text(c: &Chart) -> String {
    Chart { data: c.data.clone(), ..Default::default() }.to_text()
}
/// The text of one state without what lies inside it.
fn state_text(s: &State) -> String {
    let one = Chart { states: vec![State { parent: None, pos: None, ..s.clone() }], ..Default::default() }.to_text();
    let v: Vec<&str> = one.lines().skip(1).collect();
    std::iter::once(s.name.as_str()).chain(v[..v.len().saturating_sub(1)].iter().map(|l| l.strip_prefix("  ").unwrap_or(l))).collect::<Vec<_>>().join("\n")
}
impl View {
    pub fn new(id: u32, text: &str) -> View {
        let mut v = View { id: 0, chart: Chart::default(), text: String::new(), picked: None, drag: Drag::None, edit: None, data: None, source: None, menu: Pos2::ZERO, note: String::new(), origin: Vec2::ZERO, zoom: 1.0, fit: true, area: Rect::NOTHING };
        // Not yet open: even an empty text is taken.
        v.take(text);
        v.id = id;
        v
    }
    /// Follow a text that changed elsewhere.
    pub fn take(&mut self, text: &str) {
        if self.text == text && self.id != 0 {
            return;
        }
        self.text = text.into();
        match Chart::parse(text) {
            Ok(mut c) => {
                c.layout();
                self.chart = c;
                self.note.clear();
            }
            Err(e) => {
                self.note = e.msg;
                self.source = Some(text.into());
            }
        }
        (self.picked, self.edit, self.drag) = (None, None, Drag::None);
    }
    fn rect(&self, i: usize) -> Rect {
        let s = &self.chart.states[i];
        let p = s.pos.unwrap_or([0.0, 0.0, 14.0, 14.0]);
        let o = s.parent.map_or(Pos2::ZERO, |u| self.rect(u).min);
        Rect::from_min_size(o + vec2(p[0] as f32, p[1] as f32), if s.junction { vec2(14.0, 14.0) } else { vec2(p[2] as f32, p[3] as f32) })
    }
    fn depth(&self, i: usize) -> usize {
        self.chart.states[i].parent.map_or(0, |u| self.depth(u) + 1)
    }
    fn within(&self, i: usize, up: usize) -> bool {
        i == up || self.chart.states[i].parent.is_some_and(|p| self.within(p, up))
    }
    /// Where a transition runs, as points of a curve.
    fn arrow(&self, k: usize) -> Vec<Pos2> {
        let t = &self.chart.trans[k];
        let b = self.rect(t.to);
        let Some(f) = t.from else {
            let q = pos2(b.min.x + b.width().min(60.0) * 0.4, b.min.y);
            return vec![q - vec2(16.0, 20.0), q - vec2(3.0, 14.0), q];
        };
        let a = self.rect(f);
        if f == t.to {
            let q = a.right_top();
            return vec![q + vec2(-18.0, 0.0), q + vec2(-14.0, -22.0), q + vec2(14.0, -20.0), q + vec2(20.0, 8.0), q + vec2(0.0, 14.0)];
        }
        if self.within(t.to, f) {
            return vec![pos2(a.min.x, b.center().y), pos2(b.min.x, b.center().y)];
        }
        if self.within(f, t.to) {
            return vec![pos2(a.max.x, a.center().y), pos2(b.max.x, a.center().y)];
        }
        // Several transitions between two states run side by side.
        let same: Vec<usize> = (0..self.chart.trans.len()).filter(|j| matches!(self.chart.trans[*j].from, Some(g) if (g, self.chart.trans[*j].to) == (f, t.to) || (self.chart.trans[*j].to, g) == (f, t.to))).collect();
        let d = (b.center() - a.center()).normalized();
        let side = vec2(-d.y, d.x) * if f < t.to { 1.0 } else { -1.0 };
        let lane = (same.iter().position(|j| *j == k).unwrap_or(0) as f32 - (same.len() as f32 - 1.0) / 2.0) * 22.0;
        let (p, q) = (a.center() + side * lane, b.center() + side * lane);
        let out = |r: Rect, from: Pos2, to: Pos2| {
            // The border of the box on the way to the other one.
            let d = to - from;
            let t = |c: f32, lo: f32, hi: f32, d: f32| if d > 0.0 { (hi - c) / d } else if d < 0.0 { (lo - c) / d } else { f32::INFINITY };
            let k = t(from.x, r.min.x, r.max.x, d.x).min(t(from.y, r.min.y, r.max.y, d.y));
            if k.is_finite() { from + d * k.clamp(0.0, 1.0) } else { from }
        };
        vec![out(a, p, q), out(b, q, p)]
    }
    fn hit(&self, p: Pos2) -> Spot {
        let tol = 6.0 / self.zoom;
        let mut v: Vec<usize> = (0..self.chart.states.len()).collect();
        // The innermost state counts.
        v.sort_by_key(|i| std::cmp::Reverse(self.depth(*i)));
        for i in &v {
            let r = self.rect(*i);
            if !r.expand(tol / 2.0).contains(p) {
                continue;
            }
            if self.chart.states[*i].junction {
                return if r.shrink(4.0).contains(p) { Spot::State(*i) } else { Spot::Edge(*i) };
            }
            if r.right_bottom().distance(p) < tol * 1.6 {
                return Spot::Corner(*i);
            }
            if !r.shrink(tol).contains(p) {
                return Spot::Edge(*i);
            }
            break;
        }
        let far = |k: usize| crate::wires::distance(p, &self.arrow(k)).min(if self.label_at(k).is_some_and(|r| r.contains(p)) { 0.0 } else { f32::INFINITY });
        if let Some(k) = (0..self.chart.trans.len()).filter(|k| far(*k) < tol).min_by(|a, b| far(*a).total_cmp(&far(*b))) {
            return Spot::Trans(k);
        }
        v.into_iter().find(|i| self.rect(*i).contains(p)).map_or(Spot::Nothing, Spot::State)
    }
    fn label_at(&self, k: usize) -> Option<Rect> {
        let t = &self.chart.trans[k].label;
        if t.is_empty() {
            return None;
        }
        let v = self.arrow(k);
        let (a, b) = (v[0], v[v.len() - 1]);
        let m = a + (b - a) / 2.0 + if (b - a).x.abs() > (b - a).y.abs() { vec2(-(t.chars().count() as f32) * 2.8, -14.0) } else { vec2(5.0, -6.0) };
        Some(Rect::from_min_size(m, vec2(t.chars().count() as f32 * 5.8, 12.0)))
    }
    fn to_model(&self, p: Pos2) -> Pos2 {
        ((p - self.area.min) / self.zoom + self.origin).to_pos2()
    }
    fn to_screen(&self, p: Pos2) -> Pos2 {
        self.area.min + (p.to_vec2() - self.origin) * self.zoom
    }
    #[cfg(test)]
    pub fn spot(&self, name: &str) -> Rect {
        let r = self.rect(self.chart.find(name, None).unwrap());
        Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max))
    }
    fn free_name(&self, stem: &str) -> String {
        (1..).map(|i| format!("{stem}{i}")).find(|n| self.chart.states.iter().all(|s| s.name != *n)).unwrap()
    }
    fn add(&mut self, at: Pos2, junction: bool) {
        let up = match self.hit(at) {
            Spot::State(i) if !self.chart.states[i].junction => Some(i),
            _ => None,
        };
        let o = up.map_or(Pos2::ZERO, |u| self.rect(u).min);
        let d = at - o;
        let name = self.free_name(if junction { "J" } else { "State" });
        let first = !junction && !self.chart.states.iter().any(|s| s.parent == up && !s.junction);
        self.chart.states.push(State { name, parent: up, junction, pos: Some([d.x.round() as f64, d.y.round() as f64, 110.0, 60.0]), ..Default::default() });
        let i = self.chart.states.len() - 1;
        if first {
            self.chart.trans.push(Trans { from: None, to: i, parent: up, label: String::new() });
        }
        if let Some(u) = up {
            self.room(u);
        }
        self.picked = Some(Pick::State(i));
    }
    /// Make a state large enough for what lies inside it.
    fn room(&mut self, i: usize) {
        let kids = self.chart.states.iter().filter(|s| s.parent == Some(i)).filter_map(|s| s.pos);
        let (w, h) = kids.fold((60.0, 40.0), |a, p| (f64::max(a.0, p[0] + p[2] + 14.0), f64::max(a.1, p[1] + p[3] + 14.0)));
        if let Some(p) = &mut self.chart.states[i].pos {
            (p[2], p[3]) = (p[2].max(w), p[3].max(h));
        }
        if let Some(u) = self.chart.states[i].parent {
            self.room(u);
        }
    }
    fn remove(&mut self, k: Pick) {
        self.picked = None;
        match k {
            Pick::Trans(i) => {
                self.chart.trans.remove(i);
            }
            Pick::State(i) => {
                let gone: Vec<bool> = (0..self.chart.states.len()).map(|j| self.within(j, i)).collect();
                let new: Vec<usize> = gone.iter().scan(0, |n, g| { let k = *n; *n += !*g as usize; Some(k) }).collect();
                let c = &mut self.chart;
                c.trans.retain(|t| !gone[t.to] && !t.from.is_some_and(|f| gone[f]) && !t.parent.is_some_and(|f| gone[f]));
                for t in &mut c.trans {
                    t.to = new[t.to];
                    t.from = t.from.map(|f| new[f]);
                    t.parent = t.parent.map(|f| new[f]);
                }
                let mut j = 0;
                c.states.retain(|_| { j += 1; !gone[j - 1] });
                c.states.iter_mut().for_each(|s| s.parent = s.parent.map(|p| new[p]));
            }
        }
    }
    /// Take over the text typed for a state or transition.
    fn accept(&mut self, k: Pick, t: &str) -> Result<(), String> {
        match k {
            Pick::Trans(i) => {
                let l = t.split_whitespace().collect::<Vec<_>>().join(" ");
                rustlab_core::sim::chart::label(&l).map_err(|e| e.msg)?;
                self.chart.trans[i].label = l;
            }
            Pick::State(i) => {
                let (name, body) = t.trim().split_once('\n').unwrap_or((t.trim(), ""));
                let name = name.trim();
                let bad = || format!("'{name}' is not a name for a state.");
                if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
                    return Err(bad());
                }
                let up = self.chart.states[i].parent;
                if self.chart.states.iter().enumerate().any(|(j, s)| j != i && s.parent == up && s.name == name) {
                    return Err(format!("There is already a state '{name}' here."));
                }
                let junction = self.chart.states[i].junction;
                let c = Chart::parse(&if junction { format!("junction {name}\n") } else { format!("state {name}\n{body}\nend\n") }).map_err(|e| e.msg)?;
                if c.states.len() != 1 || !c.trans.is_empty() {
                    return Err("Only entry, during, exit and on lines belong here.".into());
                }
                let old = self.chart.states[i].clone();
                self.chart.states[i] = State { parent: old.parent, pos: old.pos, ..c.states[0].clone() };
                let n = self.chart.lines(i);
                let w = n.iter().map(|l| l.chars().count()).max().unwrap_or(0).max(name.len()) as f64 * 6.0 + 20.0;
                if let (Some(p), false) = (&mut self.chart.states[i].pos, junction) {
                    (p[2], p[3]) = (p[2].max(w), p[3].max(34.0 + 13.0 * n.len() as f64));
                }
            }
        }
        Ok(())
    }
    fn begin_edit(&mut self, k: Pick) {
        let t = match k {
            Pick::State(i) => state_text(&self.chart.states[i]),
            Pick::Trans(i) => self.chart.trans[i].label.clone(),
        };
        self.edit = Some((k, t, true));
    }
    /// Draw the chart; returns its new text when it was changed.
    pub fn ui(&mut self, ui: &mut Ui, active: &[String]) -> Option<String> {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            let c = self.to_model(self.area.center()) - vec2(50.0, 30.0);
            if ui.button("Add State").on_hover_text("Also: double-click an empty place").clicked() {
                self.add(c, false);
                changed = true;
            }
            if ui.button("Add Junction").clicked() {
                self.add(c, true);
                changed = true;
            }
            if ui.button("Data…").on_hover_text("Inputs, outputs, local data and events").clicked() {
                self.data = Some(data_text(&self.chart));
            }
            if ui.button("Fit").clicked() {
                self.fit = true;
            }
            let mut on = self.source.is_some();
            if ui.checkbox(&mut on, "As text").changed() {
                self.source = on.then(|| self.chart.to_text());
                self.note.clear();
            }
            if !self.note.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.note);
            }
        });
        if let Some(mut t) = self.source.take() {
            let mut keep = true;
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                if ui.button("Apply text").clicked() {
                    match Chart::parse(&t) {
                        Ok(mut c) => {
                            c.layout();
                            self.chart = c;
                            (changed, keep) = (true, false);
                            self.fit = true;
                            self.note.clear();
                        }
                        Err(e) => self.note = e.msg,
                    }
                }
            });
            egui::ScrollArea::vertical().id_salt("chart_text").show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut t).code_editor().desired_width(f32::INFINITY).desired_rows(24)).accessible_name("Chart text");
            });
            if keep {
                self.source = Some(t);
                return None;
            }
        }
        let (r, resp) = ui.allocate_exact_size(ui.available_size().max(Vec2::splat(50.0)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Chart"));
        self.area = r;
        if std::mem::take(&mut self.fit) {
            let all = (0..self.chart.states.len()).map(|i| self.rect(i)).reduce(|a, b| a.union(b)).unwrap_or(Rect::from_min_size(Pos2::ZERO, r.size())).expand(40.0);
            self.zoom = (r.width() / all.width()).min(r.height() / all.height()).clamp(0.3, 1.4);
            self.origin = all.center().to_vec2() - r.size() / self.zoom / 2.0;
        }
        changed |= self.pointer(ui, &resp);
        self.paint(ui, active, resp.hover_pos().or(resp.interact_pointer_pos()));
        changed |= self.dialogs(ui);
        resp.context_menu(|ui| changed |= self.context(ui));
        if !changed {
            return None;
        }
        self.text = self.chart.to_text();
        Some(self.text.clone())
    }
    fn pointer(&mut self, ui: &mut Ui, resp: &egui::Response) -> bool {
        let mut changed = false;
        if resp.contains_pointer() {
            let (scroll, z, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            self.origin -= scroll / self.zoom;
            if let (true, Some(p)) = (z != 1.0, at) {
                let m = self.to_model(p);
                self.zoom = (self.zoom * z).clamp(0.2, 4.0);
                self.origin = m.to_vec2() - (p - self.area.min) / self.zoom;
            }
        }
        if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
            resp.request_focus();
        }
        let press = ui.input(|i| i.pointer.press_origin()).map(|p| self.to_model(p));
        let now = resp.interact_pointer_pos().map(|p| self.to_model(p));
        if resp.drag_started() {
            self.drag = match press.filter(|_| resp.drag_started_by(PointerButton::Primary)).map(|p| (p, self.hit(p))) {
                Some((p, Spot::State(i))) => {
                    self.picked = Some(Pick::State(i));
                    Drag::Move(i, p)
                }
                Some((_, Spot::Corner(i))) => Drag::Size(i),
                Some((_, Spot::Edge(i))) => Drag::Arrow(i),
                Some((_, Spot::Trans(i))) => {
                    self.picked = Some(Pick::Trans(i));
                    Drag::None
                }
                _ => Drag::Pan,
            };
        }
        if let (true, Some(p)) = (resp.dragged(), now) {
            match self.drag {
                Drag::Pan => self.origin -= resp.drag_delta() / self.zoom,
                Drag::Move(i, from) => {
                    let d = p - from;
                    if let Some(q) = &mut self.chart.states[i].pos {
                        (q[0], q[1]) = (q[0] + d.x as f64, q[1] + d.y as f64);
                    }
                    self.drag = Drag::Move(i, p);
                }
                Drag::Size(i) => {
                    let r = self.rect(i);
                    if let Some(q) = &mut self.chart.states[i].pos {
                        (q[2], q[3]) = (((p.x - r.min.x) as f64).max(50.0), ((p.y - r.min.y) as f64).max(30.0));
                    }
                }
                _ => {}
            }
        }
        if resp.drag_stopped() {
            match (std::mem::replace(&mut self.drag, Drag::None), now) {
                (Drag::Move(i, _), _) => {
                    self.settle(i);
                    changed = true;
                }
                (Drag::Size(i), _) => {
                    self.room(i);
                    changed = true;
                }
                (Drag::Arrow(f), Some(p)) => {
                    if let Spot::State(t) | Spot::Edge(t) | Spot::Corner(t) = self.hit(p) {
                        // It belongs to the innermost state around both ends.
                        let mut up = self.chart.states[f].parent;
                        while up.is_some_and(|u| !self.within(t, u)) {
                            up = self.chart.states[up.unwrap()].parent;
                        }
                        self.chart.trans.push(Trans { from: Some(f), to: t, parent: up, label: String::new() });
                        let k = Pick::Trans(self.chart.trans.len() - 1);
                        self.picked = Some(k);
                        self.begin_edit(k);
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        if let Some(p) = now {
            let h = self.hit(p);
            let k = match h {
                Spot::State(i) | Spot::Edge(i) | Spot::Corner(i) => Some(Pick::State(i)),
                Spot::Trans(i) => Some(Pick::Trans(i)),
                Spot::Nothing => None,
            };
            if resp.double_clicked() {
                match k {
                    Some(k) => self.begin_edit(k),
                    None => {
                        self.add(p, false);
                        changed = true;
                    }
                }
            } else if resp.clicked() || resp.secondary_clicked() {
                (self.picked, self.menu) = (k, p);
            }
        }
        if resp.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete) || i.consume_key(Modifiers::NONE, Key::Backspace)) {
            if let Some(k) = self.picked {
                self.remove(k);
                changed = true;
            }
        }
        changed
    }
    /// A state let go over another one goes inside it, and leaves its parent when it is outside.
    fn settle(&mut self, i: usize) {
        let r = self.rect(i);
        let to = (0..self.chart.states.len()).filter(|j| !self.within(*j, i) && !self.chart.states[*j].junction && self.rect(*j).contains(r.center())).max_by_key(|j| self.depth(*j));
        if to != self.chart.states[i].parent {
            let o = to.map_or(Pos2::ZERO, |u| self.rect(u).min);
            if let Some(q) = &mut self.chart.states[i].pos {
                (q[0], q[1]) = ((r.min.x - o.x) as f64, (r.min.y - o.y) as f64);
            }
            self.chart.states[i].parent = to;
            self.chart.trans.retain(|t| !(t.from.is_none() && t.to == i));
        }
        if let Some(q) = &mut self.chart.states[i].pos {
            let low = if to.is_some() { (4.0, 22.0) } else { (f64::MIN, f64::MIN) };
            (q[0], q[1]) = (q[0].max(low.0).round(), q[1].max(low.1).round());
        }
        if let Some(u) = to {
            self.room(u);
        }
    }
    fn context(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        match self.picked {
            None => {
                if ui.button("Add state").clicked() {
                    self.add(self.menu, false);
                    changed = true;
                }
                if ui.button("Add junction").clicked() {
                    self.add(self.menu, true);
                    changed = true;
                }
            }
            Some(k) => {
                if ui.button("Edit…").clicked() {
                    self.begin_edit(k);
                }
                if let Pick::State(i) = k {
                    if ui.button("Start here").on_hover_text("Default transition").clicked() {
                        let up = self.chart.states[i].parent;
                        self.chart.trans.retain(|t| !(t.from.is_none() && t.parent == up));
                        self.chart.trans.push(Trans { from: None, to: i, parent: up, label: String::new() });
                        changed = true;
                    }
                    if !self.chart.states[i].junction && ui.button("Add state inside").clicked() {
                        self.add(self.menu, false);
                        changed = true;
                    }
                }
                if ui.button("Delete").clicked() {
                    self.remove(k);
                    changed = true;
                }
            }
        }
        changed
    }
    fn dialogs(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        if let Some((k, mut t, first)) = self.edit.take() {
            let at = match k {
                Pick::State(i) if i < self.chart.states.len() => self.rect(i).left_bottom(),
                Pick::Trans(i) if i < self.chart.trans.len() => self.arrow(i)[0],
                _ => return false,
            };
            let mut keep = true;
            egui::Area::new(egui::Id::unique(("chart_edit", self.id))).order(egui::Order::Foreground).fixed_pos(self.to_screen(at) + vec2(0.0, 4.0)).show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(260.0);
                    let (hint, rows) = if matches!(k, Pick::State(_)) { ("Name\nentry: y = 1;\nduring: …", 4) } else { ("event[condition]{action}/action", 1) };
                    let r = ui.add(egui::TextEdit::multiline(&mut t).code_editor().hint_text(hint).desired_rows(rows).desired_width(f32::INFINITY));
                    r.clone().accessible_name("Label");
                    if first {
                        r.request_focus();
                    }
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() || matches!(k, Pick::Trans(_)) && ui.input(|i| i.key_pressed(Key::Enter)) {
                            match self.accept(k, &t) {
                                Ok(()) => {
                                    self.note.clear();
                                    (changed, keep) = (true, false);
                                }
                                Err(e) => self.note = e,
                            }
                        }
                        if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                            keep = false;
                        }
                    });
                });
            });
            if keep {
                self.edit = Some((k, t, false));
            }
        }
        if let Some(mut t) = self.data.take() {
            let mut keep = true;
            egui::Window::new("Chart Data").id(egui::Id::unique(("chart_data", self.id))).collapsible(false).default_width(330.0).pivot(Align2::CENTER_CENTER).default_pos(self.area.center()).show(ui.ctx(), |ui| {
                ui.label("One on each line: input u, output y = 0, local n = 0, event tick rising, event go output");
                ui.add(egui::TextEdit::multiline(&mut t).code_editor().desired_rows(8).desired_width(f32::INFINITY)).accessible_name("Chart data");
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        match Chart::parse(&t) {
                            Ok(c) if c.states.is_empty() && c.trans.is_empty() => {
                                self.chart.data = c.data;
                                self.note.clear();
                                (changed, keep) = (true, false);
                            }
                            Ok(_) => self.note = "Only declarations belong here.".into(),
                            Err(e) => self.note = e.msg,
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        keep = false;
                    }
                });
                if !self.note.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &self.note);
                }
            });
            if keep {
                self.data = Some(t);
            }
        }
        changed
    }
    fn paint(&self, ui: &Ui, active: &[String], now: Option<Pos2>) {
        let k = skin(ui.visuals().dark_mode);
        let p = ui.painter().with_clip_rect(self.area.intersect(ui.clip_rect()));
        let z = self.zoom;
        if self.chart.states.is_empty() {
            p.text(self.area.center(), Align2::CENTER_CENTER, "Double-click to add a state.\nDrag from the edge of a state to another one to add a transition.", FontId::proportional(14.0), k.weak);
        }
        let mut v: Vec<usize> = (0..self.chart.states.len()).collect();
        v.sort_by_key(|i| self.depth(*i));
        let live = Color32::from_rgb(0x2f, 0x7d, 0xe1);
        for i in v {
            let s = &self.chart.states[i];
            let r = Rect::from_min_max(self.to_screen(self.rect(i).min), self.to_screen(self.rect(i).max));
            let (on, picked) = (active.contains(&self.chart.path(i)), self.picked == Some(Pick::State(i)));
            let edge = Stroke::new(if on { 3.0 } else if picked { 2.0 } else { 1.2 }, if on { live } else if picked { k.accent } else { k.text });
            if s.junction {
                p.circle(r.center(), r.width() / 2.0, k.paper, edge);
                continue;
            }
            let fill = if on { live.gamma_multiply(0.12) } else { k.header.gamma_multiply(0.35) };
            p.rect(r, 9.0 * z, fill, edge, StrokeKind::Middle);
            let q = p.with_clip_rect(r.intersect(p.clip_rect()));
            q.text(r.min + vec2(9.0, 5.0) * z, Align2::LEFT_TOP, &s.name, FontId::proportional(12.5 * z), k.text);
            for (j, l) in self.chart.lines(i).iter().enumerate() {
                q.text(r.min + vec2(9.0, 22.0 + 13.0 * j as f32) * z, Align2::LEFT_TOP, l, FontId::monospace(10.0 * z), k.weak);
            }
        }
        for i in 0..self.chart.trans.len() {
            let on = self.picked == Some(Pick::Trans(i));
            let c = if on { k.accent } else { k.text };
            let v: Vec<Pos2> = self.arrow(i).into_iter().map(|q| self.to_screen(q)).collect();
            if self.chart.trans[i].from.is_none() {
                p.circle_filled(v[0], 3.5 * z, c);
            }
            head(&p, &v, Stroke::new(if on { 2.0 } else { 1.2 }, c), z);
            if let Some(r) = self.label_at(i) {
                p.text(self.to_screen(r.min), Align2::LEFT_TOP, &self.chart.trans[i].label, FontId::monospace(10.0 * z), c);
            }
        }
        if let (Drag::Arrow(f), Some(q)) = (&self.drag, now) {
            head(&p, &[self.to_screen(self.rect(*f).center()), q], Stroke::new(1.5, k.accent), z);
        }
        if let (Drag::None, Some(q)) = (&self.drag, now) {
            match self.hit(self.to_model(q)) {
                Spot::Edge(_) => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
                Spot::Corner(_) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe),
                _ => {}
            }
        }
        // What goes in and out.
        let names = |s: &[Scope]| self.chart.data.iter().filter(|d: &&Data| s.contains(&d.scope)).map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ");
        let t = [("In", names(&[Scope::Input, Scope::EventIn])), ("Out", names(&[Scope::Output, Scope::EventOut])), ("Local", names(&[Scope::Local]))].into_iter().filter(|x| !x.1.is_empty()).map(|x| format!("{}: {}", x.0, x.1)).collect::<Vec<_>>().join("    ");
        p.text(self.area.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, t, FontId::proportional(11.0), k.weak);
    }
}
fn head(p: &Painter, v: &[Pos2], s: Stroke, z: f32) {
    p.add(Shape::line(v.to_vec(), s));
    if let [.., a, b] = v {
        if a != b {
            let d = (*b - *a).normalized() * 8.0 * z;
            let n = vec2(-d.y, d.x) * 0.4;
            p.add(Shape::convex_polygon(vec![*b, *b - d + n, *b - d - n], s.color, Stroke::NONE));
        }
    }
}
