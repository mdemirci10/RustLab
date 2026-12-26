//! The window of a Chart block: its states and transitions, drawn and edited.
use super::chart_table::{self, Said};
use crate::panels::skin;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, KeyboardShortcut, Modifiers, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use rustlab_core::sim::chart::{head, label, word, Chart, Data, Form, Kind, Scope, State, Trans};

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
    Bend(usize),
}
#[derive(Clone, Copy, PartialEq)]
enum Pick {
    State(usize),
    Trans(usize),
}
pub struct View {
    /// The Chart block, in the diagram that is open.
    pub id: u32,
    /// An atomic subchart or a function whose block is to be opened.
    pub enter: Option<String>,
    chart: Chart,
    /// Text that `chart` came from.
    text: String,
    /// The subchart whose inside is shown.
    sheet: Option<usize>,
    picked: Option<Pick>,
    drag: Drag,
    edit: Option<(Pick, String, bool)>,
    /// Declarations of a state or of the chart.
    data: Option<(Option<usize>, String)>,
    source: Option<String>,
    /// The truth table that is shown as a grid.
    grid: Option<String>,
    /// Show the drawing of a table.
    drawn: bool,
    menu: Pos2,
    note: String,
    origin: Vec2,
    pub zoom: f32,
    fit: bool,
    area: Rect,
}

/// The text of one state without what lies inside it.
pub fn state_text(s: &State) -> String {
    if s.kind.func() {
        return format!("{}\n{}", s.head, s.code).trim_end().into();
    }
    std::iter::once(s.name.clone()).chain(s.actions().into_iter().map(|(k, c)| format!("{k}: {c}"))).collect::<Vec<_>>().join("\n")
}
/// Take the name and actions typed for a state.
pub fn rewrite(c: &mut Chart, i: usize, t: &str) -> Result<(), String> {
    let (name, body) = t.trim().split_once('\n').unwrap_or((t.trim(), ""));
    let old = c.states[i].clone();
    let first = name.trim().trim_end_matches(';');
    let name = if old.kind.func() { head(first).map(|h| h.0).unwrap_or_default() } else { first.to_string() };
    if !word(&name) {
        return Err(if old.kind.func() { format!("'{first}' is not the head of a function, such as y = f(x).") } else { format!("'{name}' is not a name for a state.") });
    }
    if c.states.iter().enumerate().any(|(j, s)| j != i && s.parent == old.parent && s.name == name) {
        return Err(format!("There is already '{name}' here."));
    }
    let mut s = State { name, ..old.clone() };
    match old.kind {
        Kind::State => {
            (s.entry, s.during, s.exit, s.bind, s.on) = Default::default();
            s.read_actions(body);
        }
        Kind::Matlab | Kind::Table => {
            (s.head, s.code) = (first.into(), format!("{}\n", body.trim_end()));
            // Only the head was changed: the text of the function follows it.
            if old.kind == Kind::Matlab && s.code == old.code && s.head != old.head {
                s.code = s.code.replacen(&old.head, &s.head, 1);
            }
        }
        Kind::Flow | Kind::Diagram => s.head = first.into(),
        _ => {}
    }
    if !matches!(old.kind, Kind::State | Kind::Matlab | Kind::Table) && !body.trim().is_empty() {
        return Err("Only one line belongs here.".into());
    }
    let before = std::mem::replace(&mut c.states[i], s);
        // What cannot be read again is not taken.
    if let Err(e) = Chart::parse(&c.to_text()) {
        c.states[i] = before;
        return Err(e.msg);
    }
    c.complete(i);
    Ok(())
}
impl View {
    pub fn new(id: u32, text: &str) -> View {
        let mut v = View { id: 0, enter: None, chart: Chart::default(), text: String::new(), sheet: None, picked: None, drag: Drag::None, edit: None, data: None, source: None, grid: None, drawn: false, menu: Pos2::ZERO, note: String::new(), origin: Vec2::ZERO, zoom: 1.0, fit: true, area: Rect::NOTHING };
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
            Ok(c) => {
                self.show(c);
                self.note.clear();
            }
            Err(e) => {
                self.note = e.msg;
                self.source = Some(text.into());
            }
        }
    }
    fn show(&mut self, mut c: Chart) {
        c.layout();
        // Stay in the same subchart where it is still there.
        let at = self.sheet.map(|i| self.chart.path(i));
        self.sheet = at.and_then(|p| (0..c.states.len()).find(|i| c.states[*i].sub && c.path(*i) == p));
        self.chart = c;
        (self.picked, self.edit, self.data, self.drag) = (None, None, None, Drag::None);
    }
    fn rect(&self, i: usize) -> Rect {
        let r = self.chart.rect(i).map(|v| v as f32);
        Rect::from_min_size(pos2(r[0], r[1]), vec2(r[2], r[3]))
    }
    fn depth(&self, i: usize) -> usize {
        self.chart.states[i].parent.map_or(0, |u| self.depth(u) + 1)
    }
    fn within(&self, i: usize, up: usize) -> bool {
        self.chart.within(i, up)
    }
    /// States of the open sheet, the outer ones first.
    fn seen(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.chart.states.len()).filter(|i| self.chart.sheet(self.chart.states[*i].parent) == self.sheet).collect();
        v.sort_by_key(|i| self.depth(*i));
        v
    }
    fn ways(&self) -> Vec<usize> {
        (0..self.chart.trans.len()).filter(|k| self.chart.sheet(self.chart.trans[*k].parent) == self.sheet).collect()
    }
    /// Where a transition runs, as points of a curve through its middle.
    fn arrow(&self, k: usize) -> Vec<Pos2> {
        let [a, m, b] = self.chart.curve(k).map(|p| pos2(p[0] as f32, p[1] as f32));
        let line = a + (b - a) / 2.0;
        if m.distance(line) < 0.5 {
            return vec![a, b];
        }
        let c = m + (m - line);
        (0..=12).map(|i| i as f32 / 12.0).map(|t| a + (c - a) * 2.0 * t * (1.0 - t) + (b - a) * t * t).collect()
    }
    fn hit(&self, p: Pos2) -> Spot {
        let tol = 6.0 / self.zoom;
        let mut v = self.seen();
        // The innermost state counts.
        v.reverse();
        for i in &v {
            let r = self.rect(*i);
            if !r.expand(tol / 2.0).contains(p) {
                continue;
            }
            if self.chart.states[*i].kind.round() {
                return if r.shrink(4.0).contains(p) || self.chart.states[*i].kind == Kind::History { Spot::State(*i) } else { Spot::Edge(*i) };
            }
            if r.right_bottom().distance(p) < tol * 1.6 {
                return Spot::Corner(*i);
            }
            if !r.shrink(tol).contains(p) {
                return if self.chart.states[*i].kind == Kind::State { Spot::Edge(*i) } else { Spot::State(*i) };
            }
            break;
        }
        let far = |k: usize| crate::wires::distance(p, &self.arrow(k)).min(if self.label_at(k).is_some_and(|r| r.contains(p)) { 0.0 } else { f32::INFINITY });
        if let Some(k) = self.ways().into_iter().filter(|k| far(*k) < tol).min_by(|a, b| far(*a).total_cmp(&far(*b))) {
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
        let (w, h) = (t.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f32, t.lines().count() as f32);
        let m = if v.len() == 2 { a + (b - a) / 2.0 } else { v[v.len() / 2] };
        let level = (b - a).x.abs() > (b - a).y.abs();
        // Beside a transition the other way, on the side away from it.
        let t = &self.chart.trans[k];
        let other = self.chart.trans.iter().position(|o| t.from.is_some() && t.from != Some(t.to) && o.from == Some(t.to) && Some(o.to) == t.from).map(|o| self.chart.curve(o)[1]);
        let m = m + match other {
            Some(o) if level && (o[1] as f32) < m.y => vec2(-w * 2.8, 4.0),
            Some(o) if !level && (o[0] as f32) > m.x => vec2(-w * 5.8 - 3.0, -6.0 * h),
            _ if level => vec2(-w * 2.8, -2.0 - 12.0 * h),
            _ => vec2(5.0, -6.0 * h),
        };
        Some(Rect::from_min_size(m, vec2(w * 5.8, 12.0 * h)))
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
    /// Middle of a transition on the screen.
    #[cfg(test)]
    pub fn middle(&self, k: usize) -> Pos2 {
        let m = self.chart.curve(k)[1];
        self.to_screen(pos2(m[0] as f32, m[1] as f32))
    }
    fn free_name(&self, stem: &str) -> String {
        (1..).map(|i| format!("{stem}{i}")).find(|n| self.chart.states.iter().all(|s| s.name != *n)).unwrap()
    }
    fn add(&mut self, at: Pos2, kind: Kind) {
        // Into the state below the pointer, where such things may be.
        let mut up = match self.hit(at) {
            Spot::State(i) => Some(i),
            _ => self.sheet,
        };
        while let Some(u) = up {
            let k = self.chart.states[u].kind;
            if (!self.chart.states[u].sub || Some(u) == self.sheet) && !self.chart.states[u].atom {
                if matches!(k, Kind::State | Kind::Box) || k == Kind::Flow && kind == Kind::Junction {
                    break;
                }
            }
            up = self.chart.states[u].parent;
        }
        let o = self.chart.base(up);
        let name = self.free_name(match kind {
            Kind::State => "State",
            Kind::Junction => "J",
            Kind::History => "H",
            Kind::Box => "Box",
            _ => "f",
        });
        let first = kind == Kind::State && !self.chart.is_parallel(up) && !self.chart.states.iter().any(|s| s.parent == up && s.kind == Kind::State);
        let (head, code) = match kind {
            Kind::Flow | Kind::Diagram => (format!("y = {name}(u)"), String::new()),
            Kind::Matlab => (format!("y = {name}(u)"), format!("function y = {name}(u)\ny = u;\nend\n")),
            Kind::Table => (format!("y = {name}(u)"), "u > 0 : T F\nactions : 1 2\n1 : y = 1;\n2 : y = 0;\n".into()),
            _ => Default::default(),
        };
        let size = if kind == Kind::State { [110.0, 60.0] } else if kind.round() { [14.0, 14.0] } else { [150.0, 80.0] };
        self.chart.states.push(State { name, parent: up, kind, head, code, pos: Some([at.x as f64 - o[0], at.y as f64 - o[1], size[0], size[1]].map(f64::round)), ..Default::default() });
        let i = self.chart.states.len() - 1;
        self.chart.complete(i);
        if first {
            self.chart.trans.push(Trans { to: i, parent: up, ..Default::default() });
        }
        if let Some(u) = up {
            self.room(u);
        }
        self.picked = Some(Pick::State(i));
    }
    /// Make a state large enough for what lies inside it.
    fn room(&mut self, i: usize) {
        if self.chart.states[i].sub {
            return;
        }
        let kids = self.chart.states.iter().filter(|s| s.parent == Some(i)).filter_map(|s| s.pos);
        let (w, h) = kids.fold((60.0, 40.0), |a, p| (f64::max(a.0, p[0] + p[2] + 14.0), f64::max(a.1, p[1] + p[3] + 14.0)));
        if let Some(p) = &mut self.chart.states[i].pos {
            (p[2], p[3]) = (p[2].max(w), p[3].max(h));
        }
        if let Some(u) = self.chart.states[i].parent {
            self.room(u);
        }
    }
    /// Curves with a shape of their own follow a state that moved.
    fn follow(&mut self, i: usize, d: Vec2) {
        for k in 0..self.chart.trans.len() {
            let t = &self.chart.trans[k];
            if t.pts.is_none() || t.parent.is_some_and(|p| self.within(p, i)) {
                continue;
            }
            let (a, b) = (t.from.map_or(self.within(t.to, i), |f| self.within(f, i)), self.within(t.to, i));
            if let Some(p) = &mut self.chart.trans[k].pts {
                let part = [a as i32 as f64, (a as i32 + b as i32) as f64 / 2.0, b as i32 as f64];
                for (j, v) in p.iter_mut().enumerate() {
                    *v += part[j / 2] * if j % 2 == 0 { d.x } else { d.y } as f64;
                }
            }
        }
    }
    fn remove(&mut self, k: Pick) {
        self.picked = None;
        match k {
            Pick::Trans(i) => {
                self.chart.trans.remove(i);
            }
            Pick::State(i) => {
                // The open sheet has another number afterwards.
                let at = self.sheet.map(|s| self.chart.path(s));
                self.chart.remove(i);
                self.sheet = at.and_then(|p| (0..self.chart.states.len()).find(|i| self.chart.path(*i) == p));
            }
        }
    }
    /// Take over the text typed for a state or transition.
    fn accept(&mut self, k: Pick, t: &str) -> Result<(), String> {
        match k {
            Pick::Trans(i) => {
                label(t.trim()).map_err(|e| e.msg)?;
                self.chart.trans[i].label = t.trim().into();
            }
            Pick::State(i) => {
                rewrite(&mut self.chart, i, t)?;
                let (n, old) = (self.chart.lines(i), self.chart.states[i].kind);
                let first = t.trim().lines().next().unwrap_or("").trim();
                let w = n.iter().map(|l| l.chars().count()).max().unwrap_or(0).max(first.len() + 8) as f64 * 6.0 + 20.0;
                if let (Some(p), false) = (&mut self.chart.states[i].pos, old.round()) {
                    (p[2], p[3]) = (p[2].max(w), p[3].max(34.0 + 13.0 * n.len() as f64));
                }
            }
        }
        Ok(())
    }
    /// A new transition, with the innermost state around both ends as its owner.
    fn join(&mut self, f: usize, t: usize) {
        let mut up = self.chart.states[f].parent;
        while up.is_some_and(|u| !self.within(t, u)) {
            up = self.chart.states[up.unwrap()].parent;
        }
        // Into its own inside, a transition starts at the inner edge.
        if f != t && self.within(t, f) && self.chart.states[f].kind == Kind::State {
            up = Some(f);
        }
        self.chart.trans.push(Trans { from: Some(f), to: t, parent: up, ..Default::default() });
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
            let tab = self.tab();
            if !matches!(tab, Some(Some(_))) && ui.button("Add State").on_hover_text("Also: double-click an empty place").clicked() {
                if tab == Some(None) {
                    chart_table::add(&mut self.chart, None, Kind::State);
                } else {
                    self.add(c, Kind::State);
                }
                changed = true;
            }
            if tab.is_none() {
                ui.menu_button("Add Other", |ui| {
                    for (n, k, tip) in OTHERS {
                        if ui.button(n).on_hover_text(tip).clicked() {
                            self.add(c, k);
                            changed = true;
                        }
                    }
                });
            }
            if ui.button("Data…").on_hover_text("Inputs, outputs, local data and events").clicked() {
                self.data = Some((None, self.chart.declarations(None)));
            }
            ui.menu_button("Options", |ui| {
                let c = &mut self.chart;
                for (v, n, tip) in [
                    (&mut c.parallel, "Parallel states", "All states of the chart are active together"),
                    (&mut c.initialize, "Enter states at the start", "The first states are entered before the first step"),
                    (&mut c.continuous, "Continuous time", "The chart runs with the solver; data can have derivatives"),
                    (&mut c.c, "C action language", "Actions use ++, +=, ! and indices from 0"),
                ] {
                    changed |= ui.checkbox(v, n).on_hover_text(tip).changed();
                }
            });
            if tab.is_none() && ui.button("Fit").clicked() {
                self.fit = true;
            }
            if let Some(i) = self.sheet {
                if ui.button("Go Up").on_hover_text("Close this subchart").clicked() {
                    let up = self.chart.sheet(self.chart.states[i].parent);
                    self.open(up);
                }
                ui.label(self.chart.path(i));
            }
            let mut on = self.source.is_some();
            if ui.checkbox(&mut on, "As text").changed() {
                self.source = on.then(|| self.chart.to_text());
                self.note.clear();
            }
            if self.chart.form == Form::States {
                ui.checkbox(&mut self.drawn, "As chart").on_hover_text("Show the drawing that belongs to the table");
            }
            if self.grid.is_some() && ui.button("Go Up").on_hover_text("Close this truth table").clicked() {
                self.grid = None;
            }
            if !self.note.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &self.note);
            }
        });
        if let (None, Some(tab)) = (&self.source, self.tab()) {
            let said = match tab {
                None => chart_table::states(ui, &mut self.chart, active),
                Some(i) => {
                    let new = chart_table::truth(ui, &self.chart.states[i].code);
                    let r = new.map(|code| {
                        let old = std::mem::replace(&mut self.chart.states[i].code, code);
                        Chart::parse(&self.chart.to_text()).map(|_| ()).map_err(|e| {
                            self.chart.states[i].code = old;
                            e.msg
                        })
                    });
                    Said { changed: matches!(r, Some(Ok(()))), note: r.map(|r| r.err().unwrap_or_default()) }
                }
            };
            self.note = said.note.unwrap_or(std::mem::take(&mut self.note));
            if !(changed | said.changed | self.dialogs(ui)) {
                return None;
            }
            self.text = self.chart.to_text();
            // What follows from the change, such as where a table begins, comes with the text.
            if let Ok(c) = Chart::parse(&self.text) {
                self.show(c);
            }
            self.text = self.chart.to_text();
            return Some(self.text.clone());
        }
        if let Some(mut t) = self.source.take() {
            let mut keep = true;
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                if ui.button("Apply text").clicked() {
                    match Chart::parse(&t) {
                        Ok(c) => {
                            self.show(c);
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
            let all = self.seen().into_iter().map(|i| self.rect(i)).reduce(|a, b| a.union(b)).unwrap_or(Rect::from_min_size(Pos2::ZERO, r.size())).expand(40.0);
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
    /// Whether a table takes the place of the drawing: of the states, or of the truth table with this number.
    fn tab(&self) -> Option<Option<usize>> {
        let table = |s: &&State| s.kind == Kind::Table;
        match self.chart.form {
            Form::States if !self.drawn => Some(None),
            Form::Truth => self.chart.states.iter().position(|s| table(&s)).map(Some),
            _ => self.chart.find(self.grid.as_deref()?, None).filter(|i| table(&&self.chart.states[*i])).map(Some),
        }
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
                    Drag::Bend(i)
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
                    self.follow(i, d);
                    self.drag = Drag::Move(i, p);
                }
                // The middle of the curve goes along, the ends stay.
                Drag::Bend(k) => {
                    let (c, o) = (self.chart.curve(k), self.chart.base(self.chart.trans[k].parent));
                    let m = [p.x as f64, p.y as f64];
                    self.chart.trans[k].pts = Some(std::array::from_fn(|j| if j / 2 == 1 { m[j % 2] } else { c[j / 2][j % 2] } - o[j % 2]));
                }
                Drag::Size(i) => {
                    let r = self.rect(i);
                    // Its border runs elsewhere now.
                    self.chart.trans.iter_mut().filter(|t| t.from == Some(i) || t.to == i).for_each(|t| t.pts = None);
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
                (Drag::Bend(_), _) => changed = true,
                (Drag::Arrow(f), Some(p)) => {
                    if let Spot::State(t) | Spot::Edge(t) | Spot::Corner(t) = self.hit(p) {
                        if !matches!(self.chart.states[t].kind, Kind::State | Kind::Junction | Kind::History) {
                            self.note = "Transitions connect states and junctions.".into();
                            return changed;
                        }
                        self.join(f, t);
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
                    Some(Pick::State(i)) if self.chart.states[i].sub => self.open(Some(i)),
                    Some(Pick::State(i)) if self.block(i) => self.enter = Some(self.chart.path(i)),
                    Some(k) => self.begin_edit(k),
                    None => {
                        self.add(p, Kind::State);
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
        let to = (0..self.chart.states.len()).filter(|j| !self.within(*j, i) && matches!(self.chart.states[*j].kind, Kind::State | Kind::Box) && !self.chart.states[*j].sub && !self.chart.states[*j].atom && self.chart.sheet(self.chart.states[*j].parent) == self.sheet && self.rect(*j).contains(r.center())).max_by_key(|j| self.depth(*j)).or(self.sheet);
        // Junctions of a function stay in it.
        let own = self.chart.states[i].parent;
        let to = if own.is_some_and(|p| self.chart.states[p].kind == Kind::Flow) { own } else { to };
        if to != self.chart.states[i].parent {
            let o = self.chart.base(to);
            let name = self.chart.states[i].name.clone();
            if self.chart.kids(to).any(|j| self.chart.states[j].name == name) {
                self.chart.states[i].name = self.free_name(&name);
            }
            if let Some(q) = &mut self.chart.states[i].pos {
                (q[0], q[1]) = (r.min.x as f64 - o[0], r.min.y as f64 - o[1]);
            }
            self.chart.states[i].parent = to;
            self.chart.trans.retain(|t| !(t.from.is_none() && t.to == i));
            // Transitions belong to the innermost state around both ends again.
            for k in 0..self.chart.trans.len() {
                let t = self.chart.trans[k].clone();
                if let Some(f) = t.from.filter(|f| self.within(*f, i) != self.within(t.to, i)) {
                    self.join(f, t.to);
                    let n = self.chart.trans.pop().unwrap();
                    self.chart.trans[k] = Trans { parent: n.parent, pts: None, ..t };
                }
            }
        }
        if let Some(q) = &mut self.chart.states[i].pos {
            let low = if to.is_some_and(|t| Some(t) != self.sheet) { (4.0, 22.0) } else { (f64::MIN, f64::MIN) };
            (q[0], q[1]) = (q[0].max(low.0).round(), q[1].max(low.1).round());
        }
        self.follow(i, self.rect(i).min - r.min);
        if let Some(u) = to {
            self.room(u);
        }
    }
    /// Its inside is a block of its own.
    fn block(&self, i: usize) -> bool {
        self.chart.states[i].atom || self.chart.states[i].kind == Kind::Diagram
    }
    fn open(&mut self, sheet: Option<usize>) {
        (self.sheet, self.picked, self.fit) = (sheet, None, true);
    }
    fn context(&mut self, ui: &mut Ui) -> bool {
        let mut changed = false;
        match self.picked {
            None => {
                for (n, k) in [("Add state", Kind::State)].into_iter().chain(OTHERS.map(|o| (o.0, o.1))) {
                    if ui.button(n).clicked() {
                        self.add(self.menu, k);
                        changed = true;
                    }
                }
            }
            Some(k) => {
                if ui.button("Edit…").clicked() {
                    self.begin_edit(k);
                }
                match k {
                    Pick::State(i) => changed |= self.state_menu(ui, i),
                    Pick::Trans(i) => changed |= self.trans_menu(ui, i),
                }
                if ui.button("Delete").clicked() {
                    self.remove(k);
                    changed = true;
                }
            }
        }
        changed
    }
    fn state_menu(&mut self, ui: &mut Ui, i: usize) -> bool {
        let mut changed = false;
        let (up, kind) = (self.chart.states[i].parent, self.chart.states[i].kind);
        let parallel = self.chart.is_parallel(up);
        if matches!(kind, Kind::State | Kind::Junction) && !(kind == Kind::State && parallel) && ui.button("Start here").on_hover_text("Default transition").clicked() {
            self.chart.trans.retain(|t| !(t.from.is_none() && t.parent == up));
            self.chart.trans.push(Trans { to: i, parent: up, ..Default::default() });
            changed = true;
        }
        if parallel && kind == Kind::State {
            let v: Vec<usize> = self.chart.kids(up).filter(|k| self.chart.states[*k].kind == Kind::State).collect();
            let at = v.iter().position(|k| *k == i).unwrap();
            for (n, to) in [("Run earlier", at.checked_sub(1)), ("Run later", Some(at + 1))] {
                if let Some(j) = to.and_then(|t| v.get(t)) {
                    if ui.button(n).clicked() {
                        self.chart.swap(i, *j);
                        self.picked = None;
                        return true;
                    }
                }
            }
        }
        let block = self.block(i);
        if kind == Kind::Table && ui.button("Open").on_hover_text("Edit the conditions and actions in a grid").clicked() {
            self.grid = Some(self.chart.path(i));
        }
        if block && ui.button("Open").clicked() {
            self.enter = Some(self.chart.path(i));
        }
        if matches!(kind, Kind::State | Kind::Box) && !self.chart.states[i].sub && !block {
            for (n, k) in [("Add state inside", Kind::State), ("Add junction inside", Kind::Junction), ("Add history junction inside", Kind::History)] {
                if (kind == Kind::State || k == Kind::State) && ui.button(n).clicked() {
                    self.add(self.menu, k);
                    changed = true;
                }
            }
        }
        if matches!(kind, Kind::State | Kind::Box) {
            let mut on = self.chart.states[i].atom;
            if ui.checkbox(&mut on, "Atomic").on_hover_text("Its inside is a chart of its own, with inputs, outputs and parameters").changed() {
                if self.chart.kids(Some(i)).next().is_some() || self.chart.data.iter().any(|d| d.owner == Some(i)) {
                    self.note = "Only a state without states and data inside can become atomic.".into();
                } else {
                    let s = &mut self.chart.states[i];
                    (s.atom, s.sub, s.parallel) = (on, false, false);
                    s.map.clear();
                    changed = true;
                }
            }
            if block && ui.button("Mapping…").on_hover_text("What the inputs, outputs and parameters of its chart are here").clicked() {
                self.data = Some((Some(i), self.chart.states[i].map.iter().map(|(a, b)| format!("{a} = {b}\n")).collect()));
            }
        }
        if kind == Kind::State {
            changed |= ui.checkbox(&mut self.chart.states[i].stop, "Break on entry").on_hover_text("The simulation is held when the state is entered").changed();
        }
        if kind == Kind::State && !block {
            changed |= ui.checkbox(&mut self.chart.states[i].parallel, "Parallel states inside").changed();
        }
        if !kind.round() && !block {
            if self.chart.states[i].sub && ui.button("Open").clicked() {
                self.open(Some(i));
            }
            if matches!(kind, Kind::State | Kind::Box | Kind::Flow) && ui.checkbox(&mut self.chart.states[i].sub, "Subchart").on_hover_text("Shows its inside on a sheet of its own").changed() {
                self.chart.trans.iter_mut().for_each(|t| t.pts = None);
                self.room(i);
                changed = true;
            }
            if kind != Kind::Box && ui.button("Data…").clicked() {
                self.data = Some((Some(i), self.chart.declarations(Some(i))));
            }
        }
        changed
    }
    fn trans_menu(&mut self, ui: &mut Ui, i: usize) -> bool {
        let mut changed = false;
        let v = self.chart.group(i);
        let at = v.iter().position(|k| *k == i).unwrap();
        for (n, to) in [("Try earlier", at.checked_sub(1)), ("Try later", Some(at + 1))] {
            if let Some(j) = to.and_then(|t| v.get(t)) {
                if ui.button(n).on_hover_text("Order among the transitions from here").clicked() {
                    self.chart.trans.swap(i, *j);
                    self.picked = Some(Pick::Trans(*j));
                    return true;
                }
            }
        }
        changed |= ui.checkbox(&mut self.chart.trans[i].stop, "Break when taken").on_hover_text("The simulation is held when the transition is taken").changed();
        let t = self.chart.trans[i].clone();
        if t.pts.is_some() && ui.button("Straighten").clicked() {
            self.chart.trans[i].pts = None;
            changed = true;
        }
        if let Some(f) = t.from.filter(|f| self.within(t.to, *f) && self.chart.states[*f].kind == Kind::State) {
            let mut on = self.chart.inner(i);
            if ui.checkbox(&mut on, "Inner transition").on_hover_text("Its source stays active").changed() {
                (self.chart.trans[i].parent, self.chart.trans[i].pts) = (if on { Some(f) } else { self.chart.states[f].parent }, None);
                changed = true;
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
                    // Return ends a transition; with Shift it begins a new line.
                    let key = KeyboardShortcut::new(if matches!(k, Pick::Trans(_)) { Modifiers::SHIFT } else { Modifiers::NONE }, Key::Enter);
                    let r = ui.add(egui::TextEdit::multiline(&mut t).return_key(key).code_editor().hint_text(hint).desired_rows(rows).desired_width(f32::INFINITY));
                    r.clone().accessible_name("Label");
                    if first {
                        r.request_focus();
                    }
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() || matches!(k, Pick::Trans(_)) && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift) {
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
        if let Some((up, mut t)) = self.data.take() {
            let mut keep = true;
            egui::Window::new(up.map_or("Chart Data".into(), |i| format!("Data of {}", self.chart.states[i].name))).id(egui::Id::unique(("chart_data", self.id))).collapsible(false).default_width(430.0).pivot(Align2::CENTER_CENTER).default_pos(self.area.center()).show(ui.ctx(), |ui| {
                let atom = up.is_some_and(|i| self.chart.states[i].atom);
                ui.label(if atom { "One on each line: the name in the atomic subchart, and what it is here:\nu = speed, y = out, gain = 2*k" } else { "One on each line: input u, output y = 0, local n (2,3) int32 = 0, constant c = 5, parameter p,\noutput on active State1, event tick rising, event go output, event E local" });
                ui.add(egui::TextEdit::multiline(&mut t).code_editor().desired_rows(8).desired_width(f32::INFINITY)).accessible_name("Chart data");
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        match if atom { self.chart.mapped(up.unwrap(), &t) } else { self.chart.declare(up, &t) } {
                            Ok(()) => {
                                self.note.clear();
                                (changed, keep) = (true, false);
                            }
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
                self.data = Some((up, t));
            }
        }
        changed
    }
    fn paint(&self, ui: &Ui, active: &[String], now: Option<Pos2>) {
        let k = skin(ui.visuals().dark_mode);
        let p = ui.painter().with_clip_rect(self.area.intersect(ui.clip_rect()));
        let z = self.zoom;
        let all = self.seen();
        if all.is_empty() {
            p.text(self.area.center(), Align2::CENTER_CENTER, "Double-click to add a state.\nDrag from the edge of a state to another one to add a transition.", FontId::proportional(14.0), k.weak);
        }
        let live = Color32::from_rgb(0x2f, 0x7d, 0xe1);
        for i in all {
            let s = &self.chart.states[i];
            let r = Rect::from_min_max(self.to_screen(self.rect(i).min), self.to_screen(self.rect(i).max));
            let (on, picked) = (active.contains(&self.chart.path(i)), self.picked == Some(Pick::State(i)));
            let edge = Stroke::new(if on { 3.0 } else if picked { 2.0 } else { 1.2 }, if on { live } else if picked { k.accent } else { k.text });
            if s.kind.round() {
                p.circle(r.center(), r.width() / 2.0, k.paper, edge);
                if s.kind == Kind::History {
                    p.text(r.center(), Align2::CENTER_CENTER, "H", FontId::proportional(9.5 * z), edge.color);
                }
                continue;
            }
            let state = s.kind == Kind::State;
            let fill = if on { live.gamma_multiply(0.12) } else if s.sub { k.header } else { k.header.gamma_multiply(0.35) };
            let round = if state { 9.0 * z } else { 0.0 };
            let order = if state && self.chart.is_parallel(s.parent) { self.chart.kids(s.parent).filter(|j| self.chart.states[*j].kind == Kind::State).position(|j| j == i) } else { None };
            if order.is_some() {
                p.rect(r, round, fill, Stroke::NONE, StrokeKind::Middle);
                p.extend(Shape::dashed_line(&outline(r, round), edge, 7.0 * z.max(0.6), 4.0 * z.max(0.6)));
            } else {
                p.rect(r, round, fill, edge, StrokeKind::Middle);
            }
            let q = p.with_clip_rect(r.intersect(p.clip_rect()));
            let title = if s.kind.func() { s.head.as_str() } else { &s.name };
            q.text(r.min + vec2(9.0, 5.0) * z, Align2::LEFT_TOP, title, FontId::proportional(12.5 * z), k.text);
            // A word in the corner tells what it is.
            let tag = match s.kind {
                Kind::Flow => "function".into(),
                Kind::Matlab => "MATLAB".into(),
                Kind::Table => "truth table".into(),
                Kind::Diagram => "Simulink".into(),
                Kind::Box => "box".into(),
                _ => order.map_or(String::new(), |n| (n + 1).to_string()),
            };
            q.text(r.right_top() + vec2(-8.0, 5.0) * z, Align2::RIGHT_TOP, tag, FontId::proportional(10.0 * z), k.weak);
            if s.atom {
                q.text(r.right_bottom() + vec2(-8.0, -4.0) * z, Align2::RIGHT_BOTTOM, "atomic", FontId::proportional(10.0 * z), k.weak);
            } else if s.sub && self.chart.kids(Some(i)).next().is_some() {
                q.text(r.right_bottom() + vec2(-8.0, -4.0) * z, Align2::RIGHT_BOTTOM, "subchart", FontId::proportional(10.0 * z), k.weak);
            }
            if s.stop {
                p.circle_filled(r.left_top() + vec2(1.0, 1.0) * z, 4.5 * z, Color32::from_rgb(0xd0, 0x30, 0x30));
            }
            for (j, l) in self.chart.lines(i).iter().enumerate() {
                q.text(r.min + vec2(9.0, 22.0 + 13.0 * j as f32) * z, Align2::LEFT_TOP, l, FontId::monospace(10.0 * z), k.weak);
            }
        }
        for i in self.ways() {
            let on = self.picked == Some(Pick::Trans(i));
            let c = if on { k.accent } else { k.text };
            let v: Vec<Pos2> = self.arrow(i).into_iter().map(|q| self.to_screen(q)).collect();
            if self.chart.trans[i].from.is_none() {
                p.circle_filled(v[0], 3.5 * z, c);
            }
            tip(&p, &v, Stroke::new(if on { 2.0 } else { 1.2 }, c), z);
            if self.chart.trans[i].stop {
                p.circle_filled(v[1], 4.0 * z, Color32::from_rgb(0xd0, 0x30, 0x30));
            }
            // The order, where there is a choice.
            let g = self.chart.group(i);
            if g.len() > 1 {
                let d = (v[1] - v[0]).normalized();
                p.text(v[0] + (d * 9.0 + vec2(-d.y, d.x) * 7.0) * z, Align2::CENTER_CENTER, (g.iter().position(|j| *j == i).unwrap() + 1).to_string(), FontId::proportional(9.0 * z), if on { c } else { k.weak });
            }
            if let Some(r) = self.label_at(i) {
                p.text(self.to_screen(r.min), Align2::LEFT_TOP, &self.chart.trans[i].label, FontId::monospace(10.0 * z), c);
            }
        }
        if let (Drag::Arrow(f), Some(q)) = (&self.drag, now) {
            tip(&p, &[self.to_screen(self.rect(*f).center()), q], Stroke::new(1.5, k.accent), z);
        }
        if let (Drag::None, Some(q)) = (&self.drag, now) {
            match self.hit(self.to_model(q)) {
                Spot::Edge(_) => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
                Spot::Corner(_) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeNwSe),
                _ => {}
            }
        }
        // What goes in and out.
        let names = |s: &[Scope]| self.chart.data.iter().filter(|d: &&Data| d.owner.is_none() && s.contains(&d.scope)).map(|d| d.name.as_str()).collect::<Vec<_>>().join(", ");
        let t = [("In", names(&[Scope::Input, Scope::EventIn])), ("Out", names(&[Scope::Output, Scope::EventOut])), ("Local", names(&[Scope::Local, Scope::EventLocal])), ("Constant", names(&[Scope::Constant])), ("Parameter", names(&[Scope::Parameter]))].into_iter().filter(|x| !x.1.is_empty()).map(|x| format!("{}: {}", x.0, x.1)).collect::<Vec<_>>().join("    ");
        p.text(self.area.left_bottom() + vec2(8.0, -6.0), Align2::LEFT_BOTTOM, t, FontId::proportional(11.0), k.weak);
    }
}
/// What can be added besides states.
const OTHERS: [(&str, Kind, &str); 7] = [
    ("Add junction", Kind::Junction, "Joins and splits transitions"),
    ("Add history junction", Kind::History, "The state around it goes on where it was left"),
    ("Add box", Kind::Box, "Groups states and functions"),
    ("Add function", Kind::Flow, "A flow chart of junctions that actions can call"),
    ("Add MATLAB function", Kind::Matlab, "A function written as text"),
    ("Add Simulink function", Kind::Diagram, "A subsystem that actions can call"),
    ("Add truth table", Kind::Table, "Conditions, and which action follows from them"),
];
/// The border of a box with round corners as a closed line.
fn outline(r: Rect, round: f32) -> Vec<Pos2> {
    let k = round.min(r.width() / 2.0).min(r.height() / 2.0);
    let mut o = vec![];
    for (n, c) in [r.right_top() + vec2(-k, k), r.right_bottom() - vec2(k, k), r.left_bottom() + vec2(k, -k), r.left_top() + vec2(k, k)].into_iter().enumerate() {
        o.extend((0..=4).map(|j| (n as f32 + j as f32 / 4.0 - 1.0) * std::f32::consts::FRAC_PI_2).map(|a| c + vec2(a.cos(), a.sin()) * k));
    }
    o.push(o[0]);
    o
}
fn tip(p: &Painter, v: &[Pos2], s: Stroke, z: f32) {
    p.add(Shape::line(v.to_vec(), s));
    if let [.., a, b] = v {
        if a != b {
            let d = (*b - *a).normalized() * 8.0 * z;
            let n = vec2(-d.y, d.x) * 0.4;
            p.add(Shape::convex_polygon(vec![*b, *b - d + n, *b - d - n], s.color, Stroke::NONE));
        }
    }
}
