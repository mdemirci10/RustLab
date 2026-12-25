//! Draws the plot engine's primitives with egui.
use eframe::egui::{self, epaint, pos2, Color32, FontFamily, FontId, Mesh, Pos2, Rect, Shape, Stroke, TextureHandle, Vec2};
use rustlab_core::plot::{Dash, Figure, Prim, Rgb};

/// One open figure window.
pub struct FigView {
    pub fig: Figure,
    prims: Vec<Prim>,
    size: Vec2,
    textures: Vec<TextureHandle>,
    drag: Option<usize>,
    /// Outcome of the last export, shown in the toolbar.
    note: String,
}
fn rgb(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl FigView {
    pub fn new(fig: Figure) -> Self {
        FigView { fig, prims: vec![], size: Vec2::ZERO, textures: vec![], drag: None, note: String::new() }
    }
    pub fn set(&mut self, fig: Figure) {
        self.fig = fig;
        self.size = Vec2::ZERO;
    }
    pub fn title(&self) -> String {
        if self.fig.name.is_empty() { format!("Figure {}", self.fig.num) } else { format!("Figure {}: {}", self.fig.num, self.fig.name) }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui) {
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
            ui.weak(if !self.note.is_empty() { self.note.as_str() } else if self.fig.axes.iter().any(|a| a.is3d) { "Drag to rotate" } else { "" });
        });
        let (r, resp) = ui.allocate_exact_size(ui.available_size().max(Vec2::splat(80.0)), egui::Sense::click_and_drag());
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
        paint(&ui.painter_at(r), r.min, &self.prims, &self.textures);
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
