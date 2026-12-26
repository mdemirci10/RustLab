//! Draws the plot engine's primitives with egui.
use eframe::egui::{self, epaint, pos2, Color32, FontFamily, FontId, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};
use crate::controls::{Local, View};
use rustlab_core::controls::{Action, UiEvent};
use rustlab_core::plot::{measure, value_at, Dash, Figure, Kind, Prim, Rgb};

/// One open figure window.
pub struct FigView {
    pub fig: Figure,
    prims: Vec<Prim>,
    size: Vec2,
    textures: Vec<TextureHandle>,
    drag: Option<usize>,
    /// Outcome of the last export, shown in the toolbar.
    note: String,
    local: Local,
    /// Window size asked for by the program.
    pub want: (f64, f64),
    /// Drawing area last seen, and the one the program was told about.
    seen: Option<Vec2>,
    told: (f64, f64),
    tool: Tool,
    /// Limits of the axes before zooming.
    whole: Option<Vec<[Option<(f64, f64)>; 3]>>,
    /// Corner where a box to zoom into begins.
    from: Option<Pos2>,
    /// Places of the two cursors along x, and the one being moved.
    pub cursors: Option<[f64; 2]>,
    held: usize,
    /// The user closed the window; hide it until the program has done so.
    pub closed: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    None,
    Zoom,
    Cursors,
}
fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl FigView {
    pub fn new(fig: Figure) -> Self {
        let (want, told) = (fig.size, fig.size);
        FigView { fig, prims: vec![], size: Vec2::ZERO, textures: vec![], drag: None, note: String::new(), local: Local::default(), want, seen: None, told, tool: Tool::None, whole: None, from: None, cursors: None, held: 0, closed: false }
    }
    pub fn set(&mut self, fig: Figure) {
        if fig.size != self.told {
            (self.want, self.told, self.seen) = (fig.size, fig.size, None);
        }
        // A zoomed view stays while the program adds to the same axes.
        let near = self.whole.take().filter(|w| w.len() == fig.axes.len()).map(|_| self.fig.axes.iter().map(|a| a.lim).collect::<Vec<_>>());
        self.fig = fig;
        if let Some(l) = near {
            self.whole = Some(self.fig.axes.iter().map(|a| a.lim).collect());
            self.fig.axes.iter_mut().zip(l).for_each(|(a, l)| a.lim = l);
        }
        self.size = Vec2::ZERO;
        self.local.renew();
    }
    pub fn title(&self) -> String {
        if self.fig.plain && !self.fig.name.is_empty() { self.fig.name.clone() } else if self.fig.name.is_empty() { format!("Figure {}", self.fig.num) } else { format!("Figure {}: {}", self.fig.num, self.fig.name) }
    }
    /// Size of the window around the drawing area.
    pub fn window(&self) -> Vec2 {
        let menu = self.fig.controls.iter().any(|c| c.style == rustlab_core::controls::Style::Menu) as u8 as f32 * 24.0;
        let s = egui::vec2(self.want.0 as f32, self.want.1 as f32 + menu);
        if self.fig.bare { s } else { s + egui::vec2(16.0, 42.0) }
    }
    /// Show the figure; returns what the user did with its controls.
    pub fn ui(&mut self, ui: &mut egui::Ui, fixed: bool) -> Vec<UiEvent> {
        // Figures are light whatever the theme of the program.
        if !self.fig.controls.is_empty() {
            *ui.visuals_mut() = egui::Visuals::light();
        }
        let mut view = View { fig: &self.fig, local: &mut self.local, out: vec![] };
        view.menus(ui);
        let mut out = view.out;
        if !self.fig.bare {
        ui.horizontal(|ui| {
            for ext in ["png", "svg"] {
                if ui.button(format!("Save as {}…", ext.to_uppercase())).clicked() {
                    if let Some(p) = rfd::FileDialog::new().set_file_name(format!("figure_{}.{ext}", self.fig.num)).add_filter(ext.to_uppercase(), &[ext]).save_file() {
                        self.note = match self.fig.save(&p, 800.0, 600.0) {
                            Ok(()) => format!("Saved {}", p.display()),
                            Err(e) => e.msg,
                        };
                    }
                }
            }
            if self.fig.controls.is_empty() && self.fig.axes.iter().any(|a| !a.is3d) {
                ui.separator();
                if ui.selectable_label(self.tool == Tool::Zoom, "Zoom").on_hover_text("Drag a box around what you want to see; double-click to see everything").clicked() {
                    self.tool = if self.tool == Tool::Zoom { Tool::None } else { Tool::Zoom };
                }
                if ui.selectable_label(self.cursors.is_some(), "Cursors").on_hover_text("Two cursors to drag, with the values of all lines there and between them").clicked() {
                    (self.tool, self.cursors) = if self.cursors.is_some() { (Tool::None, None) } else { (Tool::Cursors, self.start_cursors()) };
                }
                if self.whole.is_some() && ui.button("Reset View").clicked() {
                    self.unzoom();
                }
            }
            ui.weak(if !self.note.is_empty() { self.note.as_str() } else if self.fig.axes.iter().any(|a| a.is3d) { "Drag to rotate" } else { "" });
        });
        }
        if let Some(c) = self.cursors {
            self.measurements(ui, c);
        }
        let room = if fixed { egui::vec2(self.want.0 as f32, self.want.1 as f32) } else { ui.available_size().max(Vec2::splat(40.0)) };
        let (r, resp) = ui.allocate_exact_size(room, egui::Sense::click_and_drag());
        if self.seen.is_some_and(|s| (s - r.size()).length() > 0.5) && !ui.input(|i| i.pointer.any_down()) {
            self.told = (r.width() as f64, r.height() as f64);
            out.push(UiEvent { fig: self.fig.num, id: 0, what: Action::Resize(self.told.0, self.told.1) });
            self.seen = Some(r.size());
        } else if self.seen.is_none() {
            self.seen = Some(r.size());
        }
        let at = |p: Pos2| ((p.x - r.min.x) / r.width(), (p.y - r.min.y) / r.height());
        if resp.drag_started() {
            self.drag = resp.interact_pointer_pos().map(at).and_then(|(x, y)| {
                self.fig.axes.iter().position(|a| {
                    let q = a.pos.map(|v| v as f32);
                    a.is3d && x >= q[0] && x <= q[0] + q[2] && y >= q[1] && y <= q[1] + q[3]
                })
            });
        }
        if let Some(a) = self.drag.and_then(|i| self.fig.axes.get_mut(i)) {
            let d = resp.drag_delta();
            if d != Vec2::ZERO {
                a.view = (a.view.0 - d.x as f64 * 0.5, (a.view.1 + d.y as f64 * 0.5).clamp(-90.0, 90.0));
                self.size = Vec2::ZERO;
            }
        }
        if resp.drag_stopped() {
            self.drag = None;
        }
        self.tools(ui, r, &resp);
        if self.size != r.size() {
            self.size = r.size();
            self.prims = self.fig.render(r.width() as f64, r.height() as f64);
            self.textures = self
                .prims
                .iter()
                .filter_map(|p| match p {
                    Prim::Image { nx, ny, rgb, .. } => {
                        let img = egui::ColorImage::from_rgb([*nx, *ny], &rgb.concat());
                        Some(ui.ctx().load_texture("figure", img, egui::TextureOptions::NEAREST))
                    }
                    _ => None,
                })
                .collect();
        }
        let p = ui.painter_at(r);
        if self.fig.controls.is_empty() {
            paint(&p, r.min, &self.prims, &self.textures);
        } else {
            let at = self.fig.layout(r.width() as f64, r.height() as f64);
            paint(&p, r.min, &self.prims[..1], &[]);
            let mut view = View { fig: &self.fig, local: &mut self.local, out: vec![] };
            view.backs(ui, r.min, &at);
            paint(&p, r.min, &self.prims[1..], &self.textures);
            let clip = ui.clip_rect();
            ui.set_clip_rect(r.intersect(clip));
            view.controls(ui, r.min, &at);
            ui.set_clip_rect(clip);
            // Text typed before a button was pressed comes first.
            view.out.sort_by_key(|e| !matches!(e.what, Action::Text(_) | Action::Number(_) | Action::Cell(..)));
            out.extend(view.out);
        }
        self.overlay(&p, r);
        let mut view = View { fig: &self.fig, local: &mut self.local, out };
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let (x, y) = at(p);
            view.send(0, Action::Press(x as f64, y as f64));
        }
        if !fixed {
            view.keys(ui);
        }
        view.out
    }
    /// Cursors at a third and two thirds of the first flat axes.
    fn start_cursors(&self) -> Option<[f64; 2]> {
        let f = self.fig.axes.iter().find_map(|a| self.fig.frame(a, 600.0, 400.0))?;
        let x = |k: f64| f.data(f.rect[0] + k * f.rect[2], f.rect[1]).0;
        Some([x(1.0 / 3.0), x(2.0 / 3.0)])
    }
    fn unzoom(&mut self) {
        if let Some(w) = self.whole.take() {
            self.fig.axes.iter_mut().zip(w).for_each(|(a, l)| a.lim = l);
            self.size = Vec2::ZERO;
        }
    }
    /// Zooming, and moving the cursors.
    fn tools(&mut self, ui: &egui::Ui, r: Rect, resp: &egui::Response) {
        let (w, h) = (r.width() as f64, r.height() as f64);
        let here = |p: Pos2| ((p.x - r.min.x) as f64, (p.y - r.min.y) as f64);
        if self.tool == Tool::Zoom {
            ui.ctx().output_mut(|o| if resp.hovered() { o.cursor_icon = egui::CursorIcon::Crosshair });
            if resp.double_clicked() {
                self.unzoom();
            }
            if resp.drag_started() {
                self.from = ui.input(|i| i.pointer.press_origin());
            }
            if let (true, Some(a), Some(b)) = (resp.drag_stopped(), self.from.take_if(|_| resp.drag_stopped()), resp.interact_pointer_pos()) {
                self.zoom(here(a), here(b), w, h);
            }
        }
        if let Some(c) = &mut self.cursors {
            let Some(p) = resp.interact_pointer_pos().or(resp.hover_pos()).map(here) else { return };
            let fig = &self.fig;
            let Some(f) = fig.axes.iter().filter_map(|a| fig.frame(a, w, h)).find(|f| f.holds(p.0.clamp(f.rect[0], f.rect[0] + f.rect[2]), p.1)) else { return };
            let far = |k: usize| (f.at(c[k], 1.0).0 - p.0).abs();
            let near = if far(0) <= far(1) { 0 } else { 1 };
            if resp.hovered() && far(near) < 8.0 && self.from.is_none() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if resp.drag_started() {
                self.held = if far(near) < 12.0 { near } else { 2 };
            }
            if resp.dragged() && self.held < 2 && self.tool != Tool::Zoom {
                c[self.held] = f.data(p.0.clamp(f.rect[0], f.rect[0] + f.rect[2]), p.1).0;
            }
        }
    }
    /// Show only what lies between two points; axes that shared their x limits keep doing so.
    fn zoom(&mut self, a: (f64, f64), b: (f64, f64), w: f64, h: f64) {
        let Some((i, f)) = self.fig.axes.iter().enumerate().find_map(|(i, q)| self.fig.frame(q, w, h).filter(|f| f.holds(a.0, a.1)).map(|f| (i, f))) else { return };
        if (a.0 - b.0).abs() < 4.0 || (a.1 - b.1).abs() < 4.0 {
            return;
        }
        let into = |p: (f64, f64)| f.data(p.0.clamp(f.rect[0], f.rect[0] + f.rect[2]), p.1.clamp(f.rect[1], f.rect[1] + f.rect[3]));
        let (p, q) = (into(a), into(b));
        let same: Vec<bool> = self.fig.axes.iter().map(|q| self.fig.frame(q, w, h).is_some_and(|g| g.x == f.x && g.log[0] == f.log[0])).collect();
        self.whole.get_or_insert_with(|| self.fig.axes.iter().map(|a| a.lim).collect());
        for (k, x) in self.fig.axes.iter_mut().enumerate() {
            if same[k] || k == i {
                x.lim[0] = Some((p.0.min(q.0), p.0.max(q.0)));
            }
            if k == i {
                x.lim[1] = Some((p.1.min(q.1), p.1.max(q.1)));
            }
        }
        self.size = Vec2::ZERO;
    }
    fn overlay(&self, p: &egui::Painter, r: Rect) {
        let (w, h) = (r.width() as f64, r.height() as f64);
        if let (Some(a), Some(b)) = (self.from, p.ctx().input(|i| i.pointer.interact_pos())) {
            p.rect(Rect::from_two_pos(a, b), 0.0, Color32::from_rgba_unmultiplied(0, 90, 200, 24), Stroke::new(1.0, Color32::from_rgb(0, 90, 200)), egui::StrokeKind::Middle);
        }
        let Some(c) = self.cursors else { return };
        for f in self.fig.axes.iter().filter_map(|a| self.fig.frame(a, w, h)) {
            for (k, x) in c.iter().enumerate() {
                let x = f.at(*x, 1.0).0;
                if x < f.rect[0] - 0.5 || x > f.rect[0] + f.rect[2] + 0.5 {
                    continue;
                }
                let at = |y: f64| pos2(r.min.x + x as f32, r.min.y + y as f32);
                let ink = Color32::from_rgb(90, 90, 90);
                let (top, end) = (at(f.rect[1]), at(f.rect[1] + f.rect[3]));
                if k == 0 {
                    p.line_segment([top, end], Stroke::new(1.2, ink));
                } else {
                    p.extend(Shape::dashed_line(&[top, end], Stroke::new(1.2, ink), 5.0, 3.0));
                }
                p.rect_filled(Rect::from_center_size(top + Vec2::new(0.0, 7.0), Vec2::new(14.0, 14.0)), 2.0, ink);
                p.text(top + Vec2::new(0.0, 7.0), egui::Align2::CENTER_CENTER, format!("{}", k + 1), FontId::proportional(10.0), Color32::WHITE);
            }
        }
    }
    /// Values of every line at the cursors and between them.
    fn measurements(&self, ui: &mut egui::Ui, c: [f64; 2]) {
        let num = |v: f64| rustlab_core::format::g(v, 5);
        egui::ScrollArea::both().id_salt("measurements").max_height(130.0).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("measurements").striped(true).spacing([14.0, 2.0]).show(ui, |ui| {
                for t in ["", "Cursor 1", "Cursor 2", "Difference", "Min", "Max", "Mean", "RMS"] {
                    ui.strong(t);
                }
                ui.end_row();
                ui.label("x");
                for v in [c[0], c[1], c[1] - c[0]] {
                    ui.monospace(num(v));
                }
                if c[0] != c[1] {
                    ui.weak("1/|difference|");
                    ui.monospace(num(1.0 / (c[1] - c[0]).abs()));
                }
                ui.end_row();
                for a in self.fig.axes.iter().filter(|a| !a.is3d) {
                    let lines = a.items.iter().filter_map(|i| if let Kind::Line(l) = &i.kind { Some((i, l)) } else { None });
                    for (k, (i, l)) in lines.enumerate() {
                        let named = a.legend.as_ref().and_then(|g| g.0.get(k)).unwrap_or(&i.name);
                        let name = if !named.is_empty() { named.clone() } else if !a.title.is_empty() { format!("{} {}", a.title, k + 1) } else { format!("Line {}", k + 1) };
                        ui.colored_label(rgb(l.color), name);
                        let v = c.map(|x| value_at(&l.x, &l.y, x));
                        let d = v[0].zip(v[1]).map(|(a, b)| b - a);
                        let m = measure(&l.x, &l.y, c[0], c[1]);
                        for v in [v[0], v[1], d].into_iter().chain((0..4).map(|k| m.map(|m| m[k]))) {
                            ui.monospace(v.map_or("-".into(), num));
                        }
                        ui.end_row();
                    }
                }
            });
        });
        ui.separator();
    }
}

fn paint(p: &egui::Painter, o: Pos2, prims: &[Prim], tex: &[TextureHandle]) {
    let pt = |q: &(f64, f64)| pos2(o.x + q.0 as f32, o.y + q.1 as f32);
    let mut tex = tex.iter();
    for x in prims {
        match x {
            Prim::Line { pts, color, width, dash } => {
                let v: Vec<Pos2> = pts.iter().map(pt).collect();
                let w = *width as f32;
                let s = Stroke::new(w, rgb(*color));
                match dash {
                    Dash::None => {}
                    Dash::Solid => {
                        p.add(Shape::line(v, s));
                    }
                    Dash::Dashed => p.extend(Shape::dashed_line(&v, s, 6.0 * w.max(1.0), 4.0 * w.max(1.0))),
                    Dash::Dotted => p.extend(Shape::dashed_line(&v, s, 1.0 * w.max(1.0), 2.5 * w.max(1.0))),
                    Dash::DashDot => p.extend(Shape::dashed_line_with_offset(&v, s, &[6.0 * w.max(1.0), 1.5 * w.max(1.0)], &[3.0 * w.max(1.0), 3.0 * w.max(1.0)], 0.0)),
                }
            }
            Prim::Poly { pts, fill, stroke } => {
                let v: Vec<Pos2> = pts.iter().map(pt).collect();
                if let Some((c, a)) = fill {
                    let c = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (a * 255.0) as u8);
                    let mut m = Mesh::default();
                    for q in &v {
                        m.colored_vertex(*q, c);
                    }
                    for t in triangulate(&v) {
                        m.add_triangle(t[0], t[1], t[2]);
                    }
                    p.add(Shape::mesh(m));
                }
                if let Some((c, w)) = stroke {
                    // Separate edges: mitred joins of sliver faces shoot out as spikes.
                    let s = Stroke::new(*w as f32, rgb(*c));
                    p.extend((0..v.len()).map(|i| Shape::line_segment([v[i], v[(i + 1) % v.len()]], s)));
                }
            }
            Prim::Text { x, y, s, size, color, h, v, vertical, bold } => {
                let c = rgb(*color);
                let g = p.layout_no_wrap(s.clone(), FontId::new(*size as f32, FontFamily::Proportional), c);
                let (w, ht) = (g.size().x, g.size().y);
                let fx = |k: i8, l: f32| match k { -1 => 0.0, 0 => -l / 2.0, _ => -l };
                let at = pt(&(*x, *y));
                if *vertical {
                    // Reads bottom to top: the text's x axis points up.
                    let pos = pos2(at.x + fx(*v, ht), at.y - fx(*h, w));
                    p.add(epaint::TextShape::new(pos, g, c).with_angle(-std::f32::consts::FRAC_PI_2));
                } else {
                    let pos = at + Vec2::new(fx(*h, w), fx(*v, ht));
                    if *bold {
                        p.galley(pos + Vec2::new(0.4, 0.0), g.clone(), c);
                    }
                    p.galley(pos, g, c);
                }
            }
            Prim::Image { x, y, w, h, .. } => {
                if let Some(t) = tex.next() {
                    let r = Rect::from_min_size(pt(&(*x, *y)), Vec2::new(*w as f32, *h as f32));
                    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
            }
        }
    }
}

/// Ear clipping. egui only fills convex shapes itself.
fn triangulate(v: &[Pos2]) -> Vec<[u32; 3]> {
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let area: f32 = (0..v.len()).map(|i| { let (a, b) = (v[i], v[(i + 1) % v.len()]); a.x * b.y - b.x * a.y }).sum();
    let s = if area < 0.0 { -1.0 } else { 1.0 };
    let mut ix: Vec<usize> = (0..v.len()).collect();
    let mut o = vec![];
    while ix.len() > 3 {
        let n = ix.len();
        let ear = (0..n).find(|&i| {
            let (a, b, c) = (ix[(i + n - 1) % n], ix[i], ix[(i + 1) % n]);
            s * cross(v[a], v[b], v[c]) >= 0.0
                && !ix.iter().any(|&k| {
                    k != a && k != b && k != c && s * cross(v[a], v[b], v[k]) > 0.0 && s * cross(v[b], v[c], v[k]) > 0.0 && s * cross(v[c], v[a], v[k]) > 0.0
                })
        });
        // Self-intersecting outlines may have no ear; cut anywhere to finish.
        let i = ear.unwrap_or(0);
        o.push([ix[(i + n - 1) % n] as u32, ix[i] as u32, ix[(i + 1) % n] as u32]);
        ix.remove(i);
    }
    if ix.len() == 3 {
        o.push([ix[0] as u32, ix[1] as u32, ix[2] as u32]);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concave_polygons_keep_their_area() {
        let v: Vec<Pos2> = [(0., 0.), (4., 0.), (4., 4.), (2., 1.), (0., 4.)].iter().map(|p| pos2(p.0, p.1)).collect();
        for v in [v.clone(), v.into_iter().rev().collect::<Vec<_>>()] {
            let t = triangulate(&v);
            assert_eq!(t.len(), 3);
            let a: f32 = t.iter().map(|t| { let [a, b, c] = t.map(|i| v[i as usize]); ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs() / 2.0 }).sum();
            assert!((a - 10.0).abs() < 1e-4, "{a}");
        }
    }
}
