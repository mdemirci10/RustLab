//! Shows the controls of a figure window and reports what the user does with them.
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontId, Key, Layout, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui, UiBuilder, Vec2};
use rustlab_core::controls::{Action, Control, Style, UiEvent};
use rustlab_core::plot::Figure;
use std::collections::HashMap;

/// What the user is in the middle of, not yet known to the program.
#[derive(Default)]
pub struct Local {
    /// Text of the program and the text being typed.
    text: HashMap<u32, (String, String)>,
    drag: HashMap<u32, f64>,
    /// Table cell being edited and its text; new until it has the focus.
    cell: Option<(u32, usize, usize, String, bool)>,
    at: HashMap<u32, (usize, usize)>,
    images: HashMap<u32, TextureHandle>,
}
impl Local {
    /// The program changed the figure.
    pub fn renew(&mut self) {
        self.images.clear();
        self.drag.clear();
    }
}
fn paint(c: Option<[u8; 3]>, d: Color32) -> Color32 {
    c.map_or(d, |c| Color32::from_rgb(c[0], c[1], c[2]))
}
const EDGE: Color32 = Color32::from_rgb(190, 190, 190);
const BLUE: Color32 = Color32::from_rgb(0, 114, 189);

fn rich(c: &Control, s: &str) -> RichText {
    let mut t = RichText::new(s).size(c.font as f32);
    if c.bold {
        t = t.strong();
    }
    if c.italic {
        t = t.italics();
    }
    if let Some(f) = c.fg {
        t = t.color(paint(Some(f), Color32::BLACK));
    }
    t
}
fn name(k: Key) -> String {
    match k {
        Key::ArrowLeft => "leftarrow".into(),
        Key::ArrowRight => "rightarrow".into(),
        Key::ArrowUp => "uparrow".into(),
        Key::ArrowDown => "downarrow".into(),
        Key::Enter => "return".into(),
        k => k.name().to_lowercase(),
    }
}

pub struct View<'a> {
    pub fig: &'a Figure,
    pub local: &'a mut Local,
    pub out: Vec<UiEvent>,
}
impl View<'_> {
    pub fn send(&mut self, id: u32, what: Action) {
        self.out.push(UiEvent { fig: self.fig.num, id, what });
    }
    pub fn menus(&mut self, ui: &mut Ui) {
        if !self.fig.controls.iter().any(|c| c.style == Style::Menu && c.place.parent == self.fig.num) {
            return;
        }
        egui::MenuBar::new().ui(ui, |ui| self.menu(ui, self.fig.num, 0));
    }
    fn menu(&mut self, ui: &mut Ui, parent: u32, depth: usize) {
        for c in self.fig.controls.iter().filter(|c| c.style == Style::Menu && c.place.parent == parent && c.visible) {
            let kids = self.fig.controls.iter().any(|k| k.style == Style::Menu && k.place.parent == c.id);
            let s = c.text.replace('&', "");
            if kids && depth < 8 {
                ui.add_enabled_ui(c.enabled, |ui| ui.menu_button(rich(c, &s), |ui| self.menu(ui, c.id, depth + 1)));
            } else {
                if ui.add_enabled(c.enabled, egui::Button::new(rich(c, &s)).selected(c.value != 0.0)).clicked() {
                    self.send(c.id, Action::Click);
                    ui.close();
                }
            }
        }
    }
    pub fn keys(&mut self, ui: &Ui) {
        if ui.memory(|m| m.focused().is_some()) {
            return;
        }
        let k: Vec<String> = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Text(t) if !t.trim().is_empty() => Some(t.clone()),
                    egui::Event::Key { key, pressed: true, .. } if key.name().chars().count() > 1 && !matches!(key.name(), "Minus" | "Plus" | "Equals" | "Comma" | "Period") => Some(name(*key)),
                    _ => None,
                })
                .collect()
        });
        k.into_iter().for_each(|k| self.send(0, Action::Key(k)));
    }
    /// Panels go below the axes.
    pub fn backs(&mut self, ui: &mut Ui, o: Pos2, at: &HashMap<u32, [f64; 4]>) {
        for c in self.fig.controls.iter().filter(|c| c.container()) {
            let Some(r) = at.get(&c.id).map(|r| rect(o, r)) else { continue };
            let p = ui.painter();
            if let Some(b) = c.bg {
                p.rect_filled(r, 0.0, paint(Some(b), Color32::WHITE));
            }
            if !matches!(c.style, Style::Panel | Style::Buttons | Style::Tabs) {
                continue;
            }
            let k = c.head() as f32;
            p.rect_stroke(Rect::from_min_max(r.min + vec2(0.0, if c.style == Style::Tabs { k } else { 0.0 }), r.max), 0.0, Stroke::new(1.0, EDGE), StrokeKind::Inside);
            if c.style == Style::Tabs {
                let mut x = r.min.x + 2.0;
                let on = c.picked.first().copied().unwrap_or(0);
                for (i, t) in self.fig.tabs(c.id).into_iter().enumerate() {
                    let Some(t) = self.fig.control(t) else { continue };
                    let g = ui.painter().layout_no_wrap(t.text.clone(), FontId::proportional(12.0), Color32::from_gray(30));
                    let q = Rect::from_min_size(pos2(x, r.min.y + 2.0), vec2(g.size().x + 24.0, k - 1.0));
                    x = q.max.x + 1.0;
                    let resp = ui.interact(q, ui.scope_id().with(("tab", t.id)), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == on, &t.text));
                    ui.painter().rect(q, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, if i == on { Color32::WHITE } else { Color32::from_gray(225) }, Stroke::new(1.0, EDGE), StrokeKind::Inside);
                    if i == on {
                        ui.painter().line_segment([q.min + vec2(1.0, 1.0), pos2(q.max.x - 1.0, q.min.y + 1.0)], Stroke::new(2.0, BLUE));
                    }
                    ui.painter().galley(q.center() - g.size() / 2.0, g, Color32::BLACK);
                    if resp.clicked() && i != on {
                        self.send(c.id, Action::Pick(vec![i]));
                    }
                }
            } else if !c.text.is_empty() {
                p.text(r.min + vec2(8.0, 4.0), Align2::LEFT_TOP, &c.text, FontId::proportional(c.font as f32), paint(c.fg, Color32::from_gray(30)));
                p.line_segment([r.min + vec2(0.0, k), pos2(r.max.x, r.min.y + k)], Stroke::new(1.0, Color32::from_gray(215)));
            }
        }
    }
    pub fn controls(&mut self, ui: &mut Ui, o: Pos2, at: &HashMap<u32, [f64; 4]>) {
        for c in self.fig.controls.iter().filter(|c| !c.container()) {
            let Some(r) = at.get(&c.id).map(|r| rect(o, r)) else { continue };
            let b = UiBuilder::new().id_salt(("control", c.id)).max_rect(r).layout(Layout::left_to_right(Align::Center));
            let resp = ui.scope_builder(b, |ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 2.0);
                ui.spacing_mut().button_padding = vec2(4.0, 1.0);
                ui.spacing_mut().interact_size.y = r.height().min(22.0);
                if !c.enabled {
                    ui.disable();
                }
                let w = &mut ui.visuals_mut().widgets;
                w.inactive.bg_stroke = Stroke::new(1.0, Color32::from_gray(170));
                w.noninteractive.bg_stroke = w.inactive.bg_stroke;
                self.control(ui, c, r);
            });
            if !c.tip.is_empty() {
                resp.response.on_hover_text(&c.tip);
            }
        }
    }
    fn control(&mut self, ui: &mut Ui, c: &Control, r: Rect) {
        let size = r.size();
        if let (Some(b), false) = (c.bg, matches!(c.style, Style::Push | Style::Toggle | Style::Edit | Style::Number)) {
            ui.painter().rect_filled(r, 0.0, paint(Some(b), Color32::WHITE));
        }
        match c.style {
            Style::Push | Style::Toggle => {
                let image = c.image.is_some().then(|| self.texture(ui, c)).flatten();
                let mut b = match &image {
                    Some(t) => egui::Button::image_and_text(egui::Image::new((t.id(), size.min(t.resolution_vec2()))), rich(c, &c.text)),
                    None => egui::Button::new(rich(c, &c.text)),
                };
                b = b.stroke(Stroke::new(1.0, EDGE)).corner_radius(3.0);
                if let Some(f) = c.bg {
                    b = b.fill(paint(Some(f), Color32::WHITE));
                }
                if c.style == Style::Toggle {
                    b = b.selected(c.value == c.range.1);
                }
                if ui.add_sized(size, b).clicked() {
                    self.send(c.id, Action::Click);
                }
            }
            Style::Radio => {
                if ui.radio(c.value == c.range.1, rich(c, &c.text)).clicked() {
                    self.send(c.id, Action::Click);
                }
            }
            Style::Check => {
                let mut b = c.value == c.range.1;
                if ui.checkbox(&mut b, rich(c, &c.text)).clicked() {
                    self.send(c.id, Action::Click);
                }
            }
            Style::Label => {
                let l = Layout::top_down(match c.align { -1 => Align::Min, 1 => Align::Max, _ => Align::Center });
                let g = ui.painter().layout(c.text.clone(), FontId::proportional(c.font as f32), Color32::BLACK, size.x);
                // Labels of apps are centered from top to bottom.
                let y = if c.modern { ((size.y - g.size().y) / 2.0).max(0.0) } else { 0.0 };
                ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_max(r.min + vec2(0.0, y), r.max)).layout(l), |ui| ui.add(egui::Label::new(rich(c, &c.text)).wrap()));
            }
            Style::Edit | Style::TextArea | Style::Date => {
                let many = c.style == Style::TextArea || c.style == Style::Edit && c.multi && !c.modern;
                self.edit(ui, c, r, &c.text, many, &|s| Some(Action::Text(s.into())));
            }
            Style::Number => {
                self.edit(ui, c, r, &short(c.value), false, &|s| s.trim().replace(',', ".").parse().ok().map(Action::Number));
            }
            Style::Spinner => {
                let w = 18.0;
                self.edit(ui, c, Rect::from_min_max(r.min, pos2(r.max.x - w, r.max.y)), &short(c.value), false, &|s| s.trim().replace(',', ".").parse().ok().map(Action::Number));
                ui.spacing_mut().interact_size.y = size.y / 2.0;
                ui.spacing_mut().button_padding = Vec2::ZERO;
                for k in 0..2 {
                    let q = Rect::from_min_size(pos2(r.max.x - w, r.min.y + k as f32 * size.y / 2.0), vec2(w, size.y / 2.0));
                    if {
                        let resp = ui.put(q, egui::Button::new("").corner_radius(0.0));
                        let (m, d) = (q.center(), if k == 0 { -2.0 } else { 2.0 });
                        ui.painter().add(egui::Shape::convex_polygon(vec![m + vec2(-3.5, -d), m + vec2(3.5, -d), m + vec2(0.0, d)], Color32::from_gray(80), Stroke::NONE));
                        resp.clicked()
                    } {
                        self.send(c.id, Action::Number(c.value + if k == 0 { c.step } else { -c.step }));
                    }
                }
            }
            Style::Slider => {
                let mut v = self.local.drag.get(&c.id).copied().unwrap_or(c.value);
                let up = c.vertical || !c.modern && size.y > size.x;
                ui.spacing_mut().slider_width = if up { size.y - 8.0 } else { size.x - 8.0 };
                let mut s = egui::Slider::new(&mut v, c.range.0..=c.range.1).show_value(false);
                if up {
                    s = s.vertical();
                }
                let resp = ui.add(s);
                self.slid(c, &resp, v);
            }
            Style::Knob if c.items.is_empty() => {
                let resp = ui.interact(r, ui.scope_id().with("knob"), Sense::click_and_drag());
                let mut v = self.local.drag.get(&c.id).copied().unwrap_or(c.value);
                if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
                    let d = p - r.center();
                    let a = d.x.atan2(-d.y).to_degrees().clamp(-135.0, 135.0);
                    v = c.range.0 + (a as f64 + 135.0) / 270.0 * (c.range.1 - c.range.0);
                }
                let k = size.min_elem() / 2.0 - 12.0;
                dial(ui, c, r, k + 6.0);
                ui.painter().circle(r.center(), k, Color32::from_gray(235), Stroke::new(1.0, EDGE));
                needle(ui, c, r, k * 0.35, k * 0.9, v);
                self.slid(c, &resp, v);
                resp.on_hover_text(short(v));
            }
            Style::Gauge => {
                let k = size.min_elem() / 2.0 - 12.0;
                ui.painter().circle(r.center(), k + 10.0, Color32::WHITE, Stroke::new(1.0, EDGE));
                dial(ui, c, r, k);
                needle(ui, c, r, 0.0, k * 0.85, c.value);
                ui.painter().circle_filled(r.center(), 4.0, Color32::from_gray(80));
            }
            Style::Lamp => {
                let k = size.min_elem() / 2.0;
                ui.painter().circle(r.center(), k - 1.0, paint(c.fg, Color32::GREEN), Stroke::new(1.0, Color32::from_gray(140)));
            }
            Style::Switch | Style::Knob => {
                let on = c.picked.first().copied().unwrap_or(0);
                if c.items.len() == 2 {
                    let resp = ui.interact(r, ui.scope_id().with("switch"), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on == 1, &c.items[1]));
                    let q = Rect::from_center_size(r.center(), vec2(40.0, 18.0).min(size));
                    ui.painter().rect(q, 9.0, if on == 1 { BLUE } else { Color32::from_gray(200) }, Stroke::new(1.0, EDGE), StrokeKind::Inside);
                    ui.painter().circle_filled(pos2(if on == 1 { q.max.x - 9.0 } else { q.min.x + 9.0 }, q.center().y), 7.0, Color32::WHITE);
                    let f = FontId::proportional(c.font as f32);
                    ui.painter().text(pos2(q.min.x - 5.0, q.center().y), Align2::RIGHT_CENTER, &c.items[0], f.clone(), paint(c.fg, Color32::from_gray(30)));
                    ui.painter().text(pos2(q.max.x + 5.0, q.center().y), Align2::LEFT_CENTER, &c.items[1], f, paint(c.fg, Color32::from_gray(30)));
                    if resp.clicked() {
                        self.send(c.id, Action::Pick(vec![1 - on.min(1)]));
                    }
                } else {
                    self.popup(ui, c, size);
                }
            }
            Style::Popup => self.popup(ui, c, size),
            Style::List => {
                ui.painter().rect(r, 0.0, paint(c.bg, Color32::WHITE), Stroke::new(1.0, EDGE), StrokeKind::Inside);
                ui.scope_builder(UiBuilder::new().max_rect(r.shrink(2.0)).layout(Layout::top_down_justified(Align::Min)), |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        for (i, s) in c.items.iter().enumerate() {
                            let on = c.picked.contains(&i);
                            if ui.selectable_label(on, rich(c, s)).clicked() {
                                let m = ui.input(|i| i.modifiers);
                                let p = if c.multi && m.command {
                                    let mut p: Vec<usize> = c.picked.iter().copied().filter(|k| *k != i).collect();
                                    if !on {
                                        p.push(i);
                                    }
                                    p.sort_unstable();
                                    p
                                } else if c.multi && m.shift && !c.picked.is_empty() {
                                    let a = c.picked[0];
                                    (a.min(i)..=a.max(i)).collect()
                                } else {
                                    vec![i]
                                };
                                self.send(c.id, Action::Pick(p));
                            }
                        }
                    });
                });
            }
            Style::Image => {
                if let Some(t) = self.texture(ui, c) {
                    let k = (size / t.resolution_vec2()).min_elem();
                    let q = Rect::from_center_size(r.center(), t.resolution_vec2() * k);
                    ui.painter().image(t.id(), q, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
                }
                if ui.interact(r, ui.scope_id().with("image"), Sense::click()).clicked() {
                    self.send(c.id, Action::Click);
                }
            }
            Style::Link => {
                if ui.link(rich(c, &c.text)).clicked() {
                    self.send(c.id, Action::Click);
                }
            }
            Style::Progress => {
                let k = ((c.value - c.range.0) / (c.range.1 - c.range.0)).clamp(0.0, 1.0) as f32;
                ui.painter().rect(r, 2.0, Color32::from_gray(228), Stroke::new(1.0, EDGE), StrokeKind::Inside);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(size.x * k, size.y)).shrink(1.0), 2.0, paint(c.fg, BLUE));
            }
            Style::Table => self.table(ui, c, r),
            Style::Panel | Style::Buttons | Style::Grid | Style::Tabs | Style::Tab | Style::Menu => {}
        }
    }
    fn slid(&mut self, c: &Control, resp: &egui::Response, v: f64) {
        if resp.drag_stopped() || resp.clicked() || resp.changed() && !resp.dragged() {
            self.local.drag.insert(c.id, v);
            self.send(c.id, Action::Number(v));
        } else if resp.dragged() && self.local.drag.insert(c.id, v) != Some(v) {
            self.send(c.id, Action::Sliding(v));
        }
    }
    fn popup(&mut self, ui: &mut Ui, c: &Control, size: Vec2) {
        let now = c.picked.first().copied();
        let shown = now.and_then(|i| c.items.get(i)).unwrap_or(&c.text);
        egui::ComboBox::from_id_salt("items").width(size.x).selected_text(rich(c, shown)).show_ui(ui, |ui| {
            for (i, s) in c.items.iter().enumerate() {
                if ui.selectable_label(now == Some(i), rich(c, s)).clicked() {
                    self.send(c.id, Action::Pick(vec![i]));
                }
            }
        });
    }
    fn edit(&mut self, ui: &mut Ui, c: &Control, r: Rect, text: &str, many: bool, done: &dyn Fn(&str) -> Option<Action>) {
        let b = self.local.text.entry(c.id).or_insert_with(|| (text.into(), text.into()));
        if b.0 != text {
            *b = (text.into(), text.into());
        }
        let was = b.1.clone();
        let hint = if c.style == Style::Date && c.hint.is_empty() { "yyyy-mm-dd" } else { &c.hint };
        let e = if many { TextEdit::multiline(&mut b.1) } else { TextEdit::singleline(&mut b.1) };
        let e = e.font(FontId::proportional(c.font as f32)).hint_text(hint).text_color(paint(c.fg, Color32::from_gray(20))).background_color(paint(c.bg, Color32::WHITE)).align(match (c.align, many) { (-1, false) => Align2::LEFT_CENTER, (1, false) => Align2::RIGHT_CENTER, (_, false) => Align2::CENTER_CENTER, (-1, _) => Align2::LEFT_TOP, (1, _) => Align2::RIGHT_TOP, _ => Align2::CENTER_TOP }).interactive(c.editable).desired_width(r.width() - 8.0);
        let resp = if many {
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| ui.add_sized(r.size(), e)).inner).inner
        } else {
            ui.put(r, e)
        };
        let now = self.local.text[&c.id].1.clone();
        if resp.lost_focus() && now != text {
            match done(&now) {
                Some(a) => self.send(c.id, a),
                None => drop(self.local.text.remove(&c.id)),
            }
        } else if resp.changed() && now != was && c.modern && c.style != Style::Number {
            self.send(c.id, Action::Typing(now));
        }
    }
    fn texture(&mut self, ui: &Ui, c: &Control) -> Option<TextureHandle> {
        let (w, h, p) = c.image.as_ref()?;
        Some(self.local.images.entry(c.id).or_insert_with(|| ui.ctx().load_texture("control", egui::ColorImage::from_rgb([*w, *h], &p.concat()), Default::default())).clone())
    }
    fn table(&mut self, ui: &mut Ui, c: &Control, r: Rect) {
        let t = &c.table;
        let n = t.rows.iter().map(|r| r.len()).max().unwrap_or(0).max(t.heads.len());
        let (hr, font) = (c.font as f32 + 9.0, FontId::proportional(c.font as f32));
        let left = 12.0 + 7.0 * t.names.iter().map(|s| s.chars().count()).max().unwrap_or(0).max(t.rows.len().to_string().len()) as f32;
        let wide = |j: usize| t.widths.get(j).copied().flatten().map_or_else(|| if c.modern { ((r.width() - left - 4.0) / n.max(1) as f32).max(60.0) } else { 75.0 }, |w| w as f32);
        let mut xs = vec![left];
        (0..n).for_each(|j| xs.push(xs[j] + wide(j)));
        ui.painter().rect(r, 0.0, paint(c.bg, Color32::WHITE), Stroke::new(1.0, EDGE), StrokeKind::Inside);
        let gray = Color32::from_gray(240);
        ui.scope_builder(UiBuilder::new().max_rect(r.shrink(1.0)).layout(Layout::top_down(Align::Min)), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::both().auto_shrink(false).show_viewport(ui, |ui, view| {
                let total = vec2(xs[n], hr * (t.rows.len() + 1) as f32);
                let (q, _) = ui.allocate_exact_size(total.max(view.size()), Sense::hover());
                let o = q.min;
                let first = ((view.min.y / hr) as usize).min(t.rows.len());
                let last = ((view.max.y / hr) as usize + 1).min(t.rows.len());
                let cell = |i: usize, j: usize| Rect::from_min_max(o + vec2(xs[j], (i + 1) as f32 * hr), o + vec2(xs[j + 1], (i + 2) as f32 * hr));
                for i in first..last {
                    if i % 2 == 1 {
                        ui.painter().rect_filled(Rect::from_min_size(o + vec2(0.0, (i + 1) as f32 * hr), vec2(xs[n], hr)), 0.0, Color32::from_gray(247));
                    }
                    for j in 0..n {
                        let b = cell(i, j);
                        if b.max.x < o.x + view.min.x || b.min.x > o.x + view.max.x {
                            continue;
                        }
                        self.cell(ui, c, i, j, b, &font);
                    }
                    let q = Rect::from_min_size(o + vec2(view.min.x, (i + 1) as f32 * hr), vec2(left, hr));
                    ui.painter().rect(q, 0.0, gray, Stroke::new(0.5, EDGE), StrokeKind::Inside);
                    ui.painter().text(q.center(), Align2::CENTER_CENTER, t.names.get(i).cloned().unwrap_or_else(|| (i + 1).to_string()), font.clone(), Color32::from_gray(60));
                }
                // The heading stays in place while the rows scroll.
                for j in 0..n {
                    let q = Rect::from_min_max(o + vec2(xs[j], view.min.y), o + vec2(xs[j + 1], view.min.y + hr));
                    ui.painter().rect(q, 0.0, gray, Stroke::new(0.5, EDGE), StrokeKind::Inside);
                    ui.painter().with_clip_rect(q.intersect(ui.clip_rect())).text(q.center(), Align2::CENTER_CENTER, t.heads.get(j).cloned().unwrap_or_else(|| (j + 1).to_string()), font.clone(), Color32::from_gray(30));
                }
                ui.painter().rect(Rect::from_min_size(o + view.min.to_vec2(), vec2(left, hr)), 0.0, gray, Stroke::new(0.5, EDGE), StrokeKind::Inside);
            });
        });
    }
    fn cell(&mut self, ui: &mut Ui, c: &Control, i: usize, j: usize, b: Rect, font: &FontId) {
        let s = c.table.rows[i].get(j).map_or("", |s| s.as_str());
        let can = c.table.editable.get(j).or(c.table.editable.first().filter(|_| c.table.editable.len() == 1)).copied().unwrap_or(false);
        if let Some((id, a, k, buf, new)) = self.local.cell.as_mut().filter(|e| (e.0, e.1, e.2) == (c.id, i, j)) {
            let (id, a, k) = (*id, *a, *k);
            let resp = ui.put(b, TextEdit::singleline(buf).font(font.clone()).id_salt("cell"));
            if std::mem::take(new) {
                resp.request_focus();
            } else if resp.lost_focus() {
                let text = buf.clone();
                let keep = !ui.input(|i| i.key_pressed(Key::Escape)) && text != s;
                self.local.cell = None;
                if keep {
                    self.send(id, Action::Cell(a, k, text));
                }
            }
            return;
        }
        let resp = ui.interact(b, ui.scope_id().with((i, j)), Sense::click());
        let on = self.local.at.get(&c.id) == Some(&(i, j));
        ui.painter().rect(b, 0.0, if on { Color32::from_rgb(205, 228, 247) } else { Color32::TRANSPARENT }, Stroke::new(0.5, Color32::from_gray(220)), StrokeKind::Inside);
        if matches!(s, "true" | "false") {
            let q = Rect::from_center_size(b.center(), Vec2::splat(12.0));
            ui.painter().rect(q, 2.0, Color32::WHITE, Stroke::new(1.0, Color32::from_gray(130)), StrokeKind::Inside);
            if s == "true" {
                ui.painter().line(vec![q.min + vec2(2.5, 6.0), q.min + vec2(5.0, 9.0), q.min + vec2(9.5, 3.0)], Stroke::new(1.8, BLUE));
            }
            if resp.clicked() && can {
                self.send(c.id, Action::Cell(i, j, (s == "false").to_string()));
            }
        } else {
            let number = s.parse::<f64>().is_ok() || s == "NaN";
            let (p, a) = if number { (b.right_center() - vec2(4.0, 0.0), Align2::RIGHT_CENTER) } else { (b.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER) };
            ui.painter().with_clip_rect(b.intersect(ui.clip_rect())).text(p, a, s, font.clone(), paint(c.fg, Color32::from_gray(20)));
        }
        if resp.clicked() {
            self.local.at.insert(c.id, (i, j));
            self.send(c.id, Action::CellPick(i, j));
        }
        if resp.double_clicked() && can {
            self.local.cell = Some((c.id, i, j, s.into(), true));
        }
    }
}
fn short(x: f64) -> String {
    rustlab_core::format::g(x, 11)
}
fn rect(o: Pos2, r: &[f64; 4]) -> Rect {
    Rect::from_min_size(pos2(o.x + r[0] as f32, o.y + r[1] as f32), vec2(r[2] as f32, r[3] as f32))
}
fn turn(k: f64) -> Vec2 {
    let a = (-135.0 + 270.0 * k.clamp(0.0, 1.0)).to_radians() as f32;
    vec2(a.sin(), -a.cos())
}
/// Scale marks around a knob or gauge.
fn dial(ui: &Ui, c: &Control, r: Rect, k: f32) {
    for i in 0..=20 {
        let d = turn(i as f64 / 20.0);
        let big = i % 4 == 0;
        ui.painter().line_segment([r.center() + d * (k - if big { 5.0 } else { 3.0 }), r.center() + d * k], Stroke::new(1.0, Color32::from_gray(100)));
        if big && k > 25.0 {
            let v = c.range.0 + (c.range.1 - c.range.0) * i as f64 / 20.0;
            ui.painter().text(r.center() + d * (k - 11.0), Align2::CENTER_CENTER, rustlab_core::format::g(v, 4), FontId::proportional(8.0), Color32::from_gray(80));
        }
    }
}
fn needle(ui: &Ui, c: &Control, r: Rect, a: f32, b: f32, v: f64) {
    let d = turn((v - c.range.0) / (c.range.1 - c.range.0));
    ui.painter().line_segment([r.center() + d * a, r.center() + d * b], Stroke::new(2.5, Color32::from_rgb(217, 83, 25)));
}
