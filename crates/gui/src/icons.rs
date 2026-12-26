//! Toolstrip pictures, drawn as shapes so they stay sharp at any size.
use eframe::egui::{pos2, vec2, Color32, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Icon {
    Script,
    File,
    Page,
    Table,
    Function,
    Folder,
    Save,
    Import,
    SaveVars,
    ClearVars,
    ClearText,
    Run,
    RunSection,
    RunSelection,
    Stop,
    Layout,
    Theme,
    Help,
    Comment,
    Uncomment,
    Indent,
    Outdent,
    Back,
    Forward,
    Up,
    Plot,
    Scatter,
    Stem,
    Stairs,
    Bar,
    Area,
    Pie,
    Histogram,
    SemilogY,
    Loglog,
    Image,
    Contour,
    Surf,
    Mesh,
    Model,
    Library,
    Settings,
    Scope,
    Undo,
    Redo,
    Fit,
    Arrange,
    Subsystem,
    Code,
}

const BLUE: Color32 = Color32::from_rgb(0x1f, 0x77, 0xc4);
const ORANGE: Color32 = Color32::from_rgb(0xd9, 0x5f, 0x1e);
const GREEN: Color32 = Color32::from_rgb(0x3a, 0xa0, 0x3f);
const RED: Color32 = Color32::from_rgb(0xcf, 0x3a, 0x34);
const YELLOW: Color32 = Color32::from_rgb(0xf2, 0xc1, 0x4e);
const GOLD: Color32 = Color32::from_rgb(0xc9, 0x93, 0x1f);

/// Shapes on a 24 by 24 grid.
struct Pen<'a> {
    p: &'a Painter,
    o: Pos2,
    k: f32,
    line: Color32,
    paper: Color32,
}
impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.o + vec2(x, y) * self.k
    }
    fn stroke(&self, w: f32, c: Color32) -> Stroke {
        Stroke::new((w * self.k).max(1.0), c)
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: Color32) {
        self.p.rect_filled(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k), 0.0, c);
    }
    fn frame(&self, x: f32, y: f32, w: f32, h: f32, fill: Color32, c: Color32) {
        self.p.rect(Rect::from_min_size(self.at(x, y), vec2(w, h) * self.k), self.k, fill, self.stroke(1.0, c), StrokeKind::Middle);
    }
    fn path(&self, v: &[(f32, f32)], w: f32, c: Color32) {
        self.p.add(Shape::line(v.iter().map(|q| self.at(q.0, q.1)).collect(), self.stroke(w, c)));
    }
    /// The outline must be convex.
    fn fill(&self, v: &[(f32, f32)], c: Color32, edge: Color32) {
        self.p.add(Shape::convex_polygon(v.iter().map(|q| self.at(q.0, q.1)).collect(), c, self.stroke(0.8, edge)));
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color32) {
        self.p.circle_filled(self.at(x, y), r * self.k, c);
    }
    fn sheet(&self, x: f32, y: f32, w: f32, h: f32) {
        let f = 4.5;
        self.fill(&[(x, y), (x + w - f, y), (x + w, y + f), (x + w, y + h), (x, y + h)], self.paper, self.line);
        self.path(&[(x + w - f, y), (x + w - f, y + f), (x + w, y + f)], 0.9, self.line);
    }
    fn text_lines(&self, x: f32, y: f32, w: &[f32], c: Color32) {
        for (i, w) in w.iter().enumerate() {
            let y = y + i as f32 * 3.4;
            self.path(&[(x, y), (x + w, y)], 1.2, c);
        }
    }
    fn plus(&self, x: f32, y: f32) {
        self.dot(x, y, 4.6, GREEN);
        self.path(&[(x - 2.6, y), (x + 2.6, y)], 1.5, Color32::WHITE);
        self.path(&[(x, y - 2.6), (x, y + 2.6)], 1.5, Color32::WHITE);
    }
    fn cross(&self, x: f32, y: f32) {
        self.path(&[(x - 3.4, y - 3.4), (x + 3.4, y + 3.4)], 2.2, RED);
        self.path(&[(x - 3.4, y + 3.4), (x + 3.4, y - 3.4)], 2.2, RED);
    }
    fn play(&self, x: f32, y: f32, s: f32) {
        self.fill(&[(x, y), (x + s * 0.88, y + s / 2.0), (x, y + s)], GREEN, GREEN);
    }
    fn table(&self, x: f32, y: f32, w: f32, h: f32) {
        self.frame(x, y, w, h, self.paper, self.line);
        self.rect(x, y, w, h * 0.28, BLUE);
        for i in 1..3 {
            let t = x + w * i as f32 / 3.0;
            self.path(&[(t, y), (t, y + h)], 0.7, self.line);
        }
        for i in 1..3 {
            let t = y + h * (0.28 + 0.36 * (i - 1) as f32);
            self.path(&[(x, t), (x + w, t)], 0.7, self.line);
        }
    }
    fn axes(&self) {
        self.path(&[(3.0, 2.5), (3.0, 21.0), (22.0, 21.0)], 1.1, self.line);
    }
    fn arrow(&self, dx: f32, dy: f32) {
        let c = BLUE;
        let (cx, cy) = (12.0, 12.0);
        self.path(&[(cx - dx * 8.0, cy - dy * 8.0), (cx + dx * 5.0, cy + dy * 5.0)], 3.2, c);
        let (tx, ty) = (cx + dx * 9.5, cy + dy * 9.5);
        let (bx, by) = (cx + dx * 2.0, cy + dy * 2.0);
        self.fill(&[(tx, ty), (bx - dy * 7.5, by + dx * 7.5), (bx + dy * 7.5, by - dx * 7.5)], c, c);
    }
}

pub fn draw(p: &Painter, r: Rect, icon: Icon, dark: bool) {
    let (line, paper) = if dark { (Color32::from_gray(0xb8), Color32::from_gray(0x3c)) } else { (Color32::from_gray(0x5a), Color32::WHITE) };
    let d = Pen { p, o: pos2(r.min.x, r.min.y), k: r.width() / 24.0, line, paper };
    let faint = line.gamma_multiply(0.6);
    match icon {
        Icon::Script => {
            d.sheet(4.0, 1.5, 14.0, 20.0);
            d.text_lines(6.5, 8.5, &[8.0, 6.0, 7.0], faint);
            d.plus(18.5, 18.5);
        }
        Icon::File => {
            d.sheet(4.0, 1.5, 16.0, 21.0);
            d.play(8.0, 9.0, 10.0);
        }
        Icon::Page => {
            d.sheet(4.0, 1.5, 16.0, 21.0);
            d.text_lines(7.0, 9.5, &[9.0, 7.0, 9.0], faint);
        }
        Icon::Table => d.table(2.0, 3.0, 20.0, 18.0),
        Icon::Function => {
            d.sheet(4.0, 1.5, 15.0, 21.0);
            // A small "f(x)" made of strokes.
            d.path(&[(12.0, 8.0), (10.8, 7.6), (10.0, 8.6), (9.0, 17.6), (8.0, 18.8), (6.9, 18.4)], 1.3, BLUE);
            d.path(&[(7.8, 12.0), (11.8, 12.0)], 1.3, BLUE);
            d.path(&[(12.8, 12.6), (16.6, 17.6)], 1.3, ORANGE);
            d.path(&[(16.6, 12.6), (12.8, 17.6)], 1.3, ORANGE);
        }
        Icon::Folder => {
            d.fill(&[(2.0, 4.0), (9.0, 4.0), (11.0, 7.0), (2.0, 7.0)], GOLD, GOLD);
            d.frame(2.0, 6.5, 19.0, 13.5, GOLD, GOLD);
            d.fill(&[(5.0, 10.0), (23.0, 10.0), (20.5, 20.5), (2.0, 20.5)], YELLOW, GOLD);
        }
        Icon::Save => {
            d.fill(&[(2.5, 2.5), (18.5, 2.5), (21.5, 5.5), (21.5, 21.5), (2.5, 21.5)], BLUE, BLUE);
            d.rect(6.5, 2.5, 10.0, 6.5, Color32::from_gray(0xe8));
            d.rect(12.8, 3.6, 2.2, 4.2, BLUE);
            d.rect(5.5, 12.5, 13.0, 9.0, Color32::WHITE);
            d.text_lines(7.5, 15.0, &[9.0, 9.0], Color32::from_gray(0x90));
        }
        Icon::Import => {
            d.table(8.0, 6.0, 14.5, 15.5);
            d.path(&[(5.0, 1.5), (5.0, 10.0)], 3.0, GREEN);
            d.fill(&[(0.5, 9.0), (9.5, 9.0), (5.0, 14.5)], GREEN, GREEN);
        }
        Icon::SaveVars => {
            d.table(1.5, 2.0, 15.5, 15.0);
            d.frame(12.0, 12.0, 10.5, 10.5, BLUE, d.paper);
            d.rect(14.5, 12.5, 5.5, 3.5, Color32::WHITE);
            d.rect(14.0, 18.0, 6.5, 4.0, Color32::WHITE);
        }
        Icon::ClearVars => {
            d.table(1.5, 2.0, 15.5, 15.0);
            d.cross(18.0, 18.0);
        }
        Icon::ClearText => {
            d.frame(1.5, 3.0, 17.0, 14.5, d.paper, d.line);
            d.path(&[(4.5, 6.5), (7.5, 9.0), (4.5, 11.5)], 1.4, BLUE);
            d.path(&[(9.0, 12.0), (14.0, 12.0)], 1.4, d.line);
            d.cross(18.0, 18.0);
        }
        Icon::Run => d.play(4.5, 1.5, 21.0),
        Icon::Code => {
            d.sheet(4.0, 1.5, 16.0, 21.0);
            d.path(&[(9.6, 10.0), (6.8, 13.5), (9.6, 17.0)], 1.5, BLUE);
            d.path(&[(14.4, 10.0), (17.2, 13.5), (14.4, 17.0)], 1.5, BLUE);
            d.path(&[(13.0, 9.0), (11.0, 18.0)], 1.3, ORANGE);
        }
        Icon::RunSection => {
            d.sheet(2.0, 1.5, 14.0, 20.0);
            d.rect(2.6, 8.0, 12.8, 7.0, YELLOW.gamma_multiply(0.7));
            d.text_lines(4.5, 10.0, &[8.0, 6.0], faint);
            d.play(13.0, 11.5, 11.5);
        }
        Icon::RunSelection => {
            d.rect(2.0, 6.6, 14.0, 6.4, BLUE.gamma_multiply(0.35));
            d.text_lines(2.0, 4.4, &[11.0, 14.0, 12.0, 9.0], d.line);
            d.play(13.0, 11.5, 11.5);
        }
        Icon::Stop => {
            d.p.rect_filled(Rect::from_min_size(d.at(4.0, 4.0), vec2(16.0, 16.0) * d.k), 2.0 * d.k, RED);
        }
        Icon::Layout => {
            d.frame(2.0, 3.0, 20.0, 18.0, d.paper, d.line);
            d.rect(2.5, 3.5, 19.0, 3.2, BLUE);
            d.path(&[(7.5, 6.7), (7.5, 21.0)], 1.0, d.line);
            d.path(&[(16.5, 6.7), (16.5, 21.0)], 1.0, d.line);
            d.path(&[(7.5, 14.0), (16.5, 14.0)], 1.0, d.line);
        }
        Icon::Theme => {
            d.p.circle(d.at(12.0, 12.0), 9.0 * d.k, d.paper, d.stroke(1.2, d.line));
            let v: Vec<_> = (0..=16).map(|i| (i as f32 / 16.0 * std::f32::consts::PI).sin_cos()).map(|(s, c)| (12.0 + 9.0 * s, 12.0 - 9.0 * c)).collect();
            d.fill(&v, d.line, d.line);
        }
        Icon::Help => {
            d.dot(12.0, 12.0, 10.0, BLUE);
            d.path(&[(8.6, 9.4), (9.2, 7.2), (12.0, 6.0), (14.8, 7.2), (15.2, 9.4), (12.0, 12.4), (12.0, 14.6)], 2.0, Color32::WHITE);
            d.dot(12.0, 17.8, 1.4, Color32::WHITE);
        }
        Icon::Comment | Icon::Uncomment => {
            d.path(&[(17.0, 3.0), (7.0, 21.0)], 2.2, GREEN);
            d.p.circle_stroke(d.at(7.0, 7.0), 3.4 * d.k, d.stroke(2.0, GREEN));
            d.p.circle_stroke(d.at(17.0, 17.0), 3.4 * d.k, d.stroke(2.0, GREEN));
            if icon == Icon::Uncomment {
                d.path(&[(2.0, 4.0), (22.0, 20.0)], 2.2, RED);
            }
        }
        Icon::Indent | Icon::Outdent => {
            d.path(&[(2.0, 4.0), (22.0, 4.0)], 1.8, d.line);
            d.path(&[(12.0, 9.5), (22.0, 9.5)], 1.8, d.line);
            d.path(&[(12.0, 14.5), (22.0, 14.5)], 1.8, d.line);
            d.path(&[(2.0, 20.0), (22.0, 20.0)], 1.8, d.line);
            let (a, b) = if icon == Icon::Indent { (2.0, 8.5) } else { (8.5, 2.0) };
            d.fill(&[(a, 7.5), (b, 12.0), (a, 16.5)], BLUE, BLUE);
        }
        Icon::Back => d.arrow(-1.0, 0.0),
        Icon::Forward => d.arrow(1.0, 0.0),
        Icon::Up => {
            draw(p, r, Icon::Folder, dark);
            d.path(&[(12.0, 19.0), (12.0, 8.0)], 2.6, GREEN);
            d.fill(&[(6.5, 9.5), (12.0, 2.0), (17.5, 9.5)], GREEN, GREEN);
        }
        Icon::Plot => {
            d.axes();
            d.path(&[(4.0, 17.0), (8.0, 9.0), (12.0, 13.5), (16.0, 6.0), (21.0, 9.5)], 1.8, BLUE);
        }
        Icon::Scatter => {
            d.axes();
            for (x, y) in [(6.5, 17.0), (9.0, 12.5), (11.5, 15.0), (14.0, 9.5), (17.0, 11.0), (19.5, 5.5)] {
                d.dot(x, y, 1.6, BLUE);
            }
        }
        Icon::Stem => {
            d.axes();
            for (x, y) in [(6.5, 12.0), (10.5, 6.0), (14.5, 9.0), (18.5, 14.0)] {
                d.path(&[(x, 21.0), (x, y)], 1.2, BLUE);
                d.dot(x, y, 1.9, BLUE);
            }
        }
        Icon::Stairs => {
            d.axes();
            d.path(&[(4.0, 18.0), (8.0, 18.0), (8.0, 13.5), (12.5, 13.5), (12.5, 9.0), (17.0, 9.0), (17.0, 5.0), (21.5, 5.0)], 1.8, BLUE);
        }
        Icon::Bar | Icon::Histogram => {
            let v: &[f32] = if icon == Icon::Bar { &[8.0, 14.0, 10.5] } else { &[4.0, 9.0, 15.5, 11.0, 5.0] };
            let step = 16.5 / v.len() as f32;
            for (i, h) in v.iter().enumerate() {
                let w = if icon == Icon::Bar { step * 0.7 } else { step };
                d.p.rect(Rect::from_min_size(d.at(4.5 + i as f32 * step, 20.5 - h), vec2(w, *h) * d.k), 0.0, BLUE, Stroke::new(0.7, d.paper), StrokeKind::Inside);
            }
            d.axes();
        }
        Icon::Area => {
            // Two convex pieces make the hollow outline.
            d.fill(&[(4.0, 20.5), (4.0, 14.0), (10.0, 7.0), (14.0, 11.5), (14.0, 20.5)], BLUE, BLUE);
            d.fill(&[(14.0, 20.5), (14.0, 11.5), (21.0, 5.5), (21.0, 20.5)], BLUE, BLUE);
            d.axes();
        }
        Icon::Pie => {
            let arc = |a: f32, b: f32, c: Color32| {
                let mut v = vec![(12.0, 12.0)];
                v.extend((0..=14).map(|i| a + (b - a) * i as f32 / 14.0).map(|t| (12.0 + 9.5 * (t * std::f32::consts::TAU).sin(), 12.0 - 9.5 * (t * std::f32::consts::TAU).cos())));
                d.fill(&v, c, d.paper);
            };
            arc(0.0, 0.4, BLUE);
            arc(0.4, 0.75, ORANGE);
            arc(0.75, 1.0, YELLOW);
        }
        Icon::SemilogY | Icon::Loglog => {
            for y in [5.0, 6.5, 9.0, 13.0, 14.5, 17.0] {
                d.path(&[(3.0, y), (21.5, y)], 0.5, faint);
            }
            if icon == Icon::Loglog {
                for x in [8.0, 12.0, 14.0, 19.0] {
                    d.path(&[(x, 3.0), (x, 21.0)], 0.5, faint);
                }
            }
            d.axes();
            d.path(&[(4.0, 18.5), (21.0, 4.5)], 1.8, BLUE);
        }
        Icon::Model | Icon::Arrange => {
            d.path(&[(8.0, 7.0), (13.0, 7.0), (13.0, 7.0)], 1.4, d.line);
            d.path(&[(18.5, 11.0), (18.5, 17.0), (12.0, 17.0)], 1.4, d.line);
            d.frame(1.5, 3.0, 7.0, 8.0, d.paper, BLUE);
            d.frame(15.0, 3.0, 7.0, 8.0, d.paper, BLUE);
            d.fill(&[(12.5, 4.2), (15.5, 7.0), (12.5, 9.8)], d.line, d.line);
            d.fill(&[(12.5, 12.5), (12.5, 21.5), (4.5, 17.0)], if icon == Icon::Model { YELLOW } else { d.paper }, BLUE);
            if icon == Icon::Arrange {
                d.path(&[(1.5, 1.0), (22.0, 1.0)], 1.2, ORANGE);
                d.path(&[(1.5, 13.0), (22.0, 13.0)], 1.2, ORANGE);
            }
        }
        Icon::Library => {
            for (i, c) in [BLUE, ORANGE, GREEN, YELLOW].into_iter().enumerate() {
                d.frame(3.0 + (i % 2) as f32 * 10.0, 3.0 + (i / 2) as f32 * 10.0, 8.0, 8.0, c, c);
            }
        }
        Icon::Settings => {
            for i in 0..8 {
                let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                d.path(&[(12.0 + 5.0 * c, 12.0 + 5.0 * s), (12.0 + 10.0 * c, 12.0 + 10.0 * s)], 3.4, d.line);
            }
            d.p.circle(d.at(12.0, 12.0), 5.4 * d.k, d.paper, d.stroke(3.0, d.line));
        }
        Icon::Scope => {
            d.frame(2.0, 3.0, 20.0, 18.0, Color32::from_gray(0x20), d.line);
            d.path(&[(4.0, 12.0), (6.5, 7.0), (9.0, 7.0), (12.0, 12.0), (15.0, 17.0), (17.5, 17.0), (20.0, 12.0)], 1.6, YELLOW);
        }
        Icon::Undo | Icon::Redo => {
            let m = |x: f32| if icon == Icon::Undo { x } else { 24.0 - x };
            d.path(&[(m(5.0), 9.0), (m(14.0), 9.0), (m(18.5), 11.0), (m(19.5), 15.0), (m(17.5), 18.5), (m(13.0), 20.0)], 2.2, BLUE);
            d.fill(&[(m(9.5), 3.5), (m(9.5), 14.5), (m(2.5), 9.0)], BLUE, BLUE);
        }
        Icon::Fit => {
            for (x, y) in [(3.0, 3.0), (21.0, 3.0), (3.0, 21.0), (21.0, 21.0)] {
                let (a, b) = (x + (12.0f32 - x).signum() * 5.0, y + (12.0f32 - y).signum() * 5.0);
                d.path(&[(a, y), (x, y), (x, b)], 1.8, BLUE);
            }
            d.frame(8.0, 9.0, 8.0, 6.0, d.paper, d.line);
        }
        Icon::Subsystem => {
            d.frame(2.0, 4.0, 20.0, 16.0, d.paper, BLUE);
            d.frame(5.0, 9.0, 5.0, 6.0, YELLOW, d.line);
            d.frame(14.0, 9.0, 5.0, 6.0, YELLOW, d.line);
            d.path(&[(10.0, 12.0), (14.0, 12.0)], 1.2, d.line);
        }
        Icon::Image => {
            let c = [0x352a87, 0x1484d4, 0x06a7c6, 0x1484d4, 0x38b99e, 0xd1bb59, 0x06a7c6, 0xd1bb59, 0xf9fb0eu32];
            for (i, c) in c.into_iter().enumerate() {
                let c = Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8);
                d.rect(3.0 + (i % 3) as f32 * 6.0, 3.0 + (i / 3) as f32 * 6.0, 6.0, 6.0, c);
            }
        }
        Icon::Contour => {
            for (r, c) in [(8.5, BLUE), (5.5, GREEN), (2.5, ORANGE)] {
                let v: Vec<_> = (0..=24).map(|i| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| (12.0 + r * 1.1 * c, 12.0 + r * 0.8 * s - r * 0.25 * c)).collect();
                d.path(&v, 1.5, c);
            }
        }
        Icon::Surf | Icon::Mesh => {
            // A bump seen from above, as a grid of quadrilaterals drawn back to front.
            let n = 5;
            let q = |i: usize, j: usize| {
                let (u, v) = (i as f32 / n as f32 * 2.0 - 1.0, j as f32 / n as f32 * 2.0 - 1.0);
                let z = (-(u * u + v * v) * 2.2).exp();
                ((12.0 + (u - v) * 5.4, 15.5 + (u + v) * 3.2 - z * 11.0), z)
            };
            for i in 0..n {
                for j in 0..n {
                    let c = [q(i, j), q(i + 1, j), q(i + 1, j + 1), q(i, j + 1)];
                    let z = c.iter().map(|c| c.1).sum::<f32>() / 4.0;
                    let v = c.map(|c| c.0);
                    let col = if z > 0.6 { YELLOW } else if z > 0.3 { Color32::from_rgb(0x38, 0xb9, 0x9e) } else { BLUE };
                    if icon == Icon::Surf {
                        d.p.add(Shape::convex_polygon(v.iter().map(|q| d.at(q.0, q.1)).collect(), col, Stroke::new(0.4 * d.k, Color32::from_gray(0x40))));
                    } else {
                        d.p.add(Shape::closed_line(v.iter().map(|q| d.at(q.0, q.1)).collect(), d.stroke(0.9, col)));
                    }
                }
            }
        }
    }
}
