//! Pictures of blocks.
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use rustlab_core::sim::mask::{self, Draw};
use rustlab_core::sim::{Block, Mask};
use std::cell::RefCell;
use std::rc::Rc;

#[path = "parts.rs"]
pub mod parts;
#[path = "addons.rs"]
mod addons;

struct Ink<'a> {
    p: &'a Painter,
    r: Rect,
    /// Zoom.
    k: f32,
    line: Color32,
    paper: Color32,
    flip: bool,
    rot: u8,
}
impl Ink<'_> {
    /// A place in the upright block, 0 to 1 from its inputs to its outputs and from top to
    /// bottom, on the screen.
    fn at(&self, u: f32, v: f32) -> Pos2 {
        let (x, y) = (if self.flip { 0.5 - u } else { u - 0.5 }, v - 0.5);
        let (x, y) = match self.rot % 4 {
            1 => (-y, x),
            2 => (-x, -y),
            3 => (y, -x),
            _ => (x, y),
        };
        self.r.center() + vec2(x * self.r.width(), y * self.r.height())
    }
    fn seg(&self, a: (f32, f32), b: (f32, f32)) {
        self.p.line_segment([self.at(a.0, a.1), self.at(b.0, b.1)], self.stroke());
    }
    /// A label just inside the edge of the block at a port.
    fn beside(&self, q: Pos2, s: &str) {
        let d = [(q.x - self.r.min.x, vec2(1.0, 0.0), Align2::LEFT_CENTER), (self.r.max.x - q.x, vec2(-1.0, 0.0), Align2::RIGHT_CENTER), (q.y - self.r.min.y, vec2(0.0, 1.0), Align2::CENTER_TOP), (self.r.max.y - q.y, vec2(0.0, -1.0), Align2::CENTER_BOTTOM)];
        let (_, v, al) = d.into_iter().min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap();
        self.p.with_clip_rect(self.r.intersect(self.p.clip_rect())).text(q + v * 4.0 * self.k, al, s, FontId::proportional(9.5 * self.k), self.line);
    }
    /// The same labels for the ports of blocks whose inputs have names.
    fn ports(&self, b: &Block, ins: &[&str], outs: &[&str]) {
        for (i, s) in ins.iter().enumerate().take(b.inputs()) {
            self.beside(self.place(b, b.in_at(i)), s);
        }
        for (i, s) in outs.iter().enumerate().take(b.ports().1) {
            self.beside(self.place(b, b.out_at(i)), s);
        }
    }
    fn place(&self, b: &Block, q: (f64, f64)) -> Pos2 {
        let f = |v: f64, a: f64, z: f64| if z > a { ((v - a) / (z - a)) as f32 } else { 0.5 };
        pos2(self.r.min.x + self.r.width() * f(q.0, b.pos[0], b.pos[2]), self.r.min.y + self.r.height() * f(q.1, b.pos[1], b.pos[3]))
    }
    /// Two rows of small text.
    fn two(&self, a: &str, b: &str) {
        let c = self.r.center();
        self.text_in(Rect::from_min_max(self.r.min, pos2(self.r.max.x, c.y)).translate(vec2(0.0, self.k)), a, 9.5, true);
        self.text_in(Rect::from_min_max(pos2(self.r.min.x, c.y), self.r.max).translate(vec2(0.0, -self.k)), b, 9.5, true);
    }
    fn stroke(&self) -> Stroke {
        Stroke::new(self.k.clamp(0.6, 2.0), self.line)
    }
    fn frame(&self) {
        self.p.rect(self.r, 0.0, self.paper, self.stroke(), StrokeKind::Middle);
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        self.p.layout_no_wrap(s.into(), FontId::proportional(size), self.line).size().x
    }
    /// Centred text, made smaller when it does not fit; false when it is still too wide.
    fn text_in(&self, r: Rect, s: &str, size: f32, force: bool) -> bool {
        let mut f = size * self.k;
        let (w, room) = (self.width(s, f), r.width() - 3.0 * self.k);
        if w > room {
            f *= (room / w).max(0.6);
        }
        let mut s = s.to_string();
        if self.width(&s, f) > room + 0.5 {
            if !force {
                return false;
            }
            while s.chars().count() > 1 && self.width(&format!("{s}…"), f) > room {
                s.pop();
            }
            s.push('…');
        }
        self.p.text(r.center(), Align2::CENTER_CENTER, s, FontId::proportional(f), self.line);
        true
    }
    fn text(&self, s: &str) {
        self.text_in(self.r, s, 11.0, true);
    }
    fn fraction(&self, a: &str, b: &str) {
        let c = self.r.center();
        let (top, bot) = (Rect::from_min_max(self.r.min, pos2(self.r.max.x, c.y)), Rect::from_min_max(pos2(self.r.min.x, c.y), self.r.max));
        self.text_in(top, a, 11.0, true);
        self.text_in(bot, b, 11.0, true);
        let w = (self.width(a, 11.0 * self.k).max(self.width(b, 11.0 * self.k)) / 2.0 + 2.0 * self.k).min(self.r.width() / 2.0 - 3.0 * self.k);
        self.p.hline(c.x - w..=c.x + w, c.y, self.stroke());
    }
    /// A curve on a square from 0 to 1, y upwards, with faint axes at `axes`.
    fn curve(&self, axes: Option<(f32, f32)>, v: &[(f32, f32)]) {
        let q = self.r.shrink(self.r.width().min(self.r.height()) * 0.17);
        let at = |(x, y): (f32, f32)| pos2(q.min.x + x * q.width(), q.max.y - y * q.height());
        if let Some((x, y)) = axes {
            let s = Stroke::new((0.7 * self.k).max(0.5), self.line.gamma_multiply(0.35));
            self.p.line_segment([at((0.0, y)), at((1.0, y))], s);
            self.p.line_segment([at((x, 0.0)), at((x, 1.0))], s);
        }
        self.p.add(Shape::line(v.iter().map(|x| at(*x)).collect(), Stroke::new((1.3 * self.k).max(0.8), self.line)));
    }
    fn poly(&self, v: Vec<Pos2>) {
        self.p.add(Shape::convex_polygon(v, self.paper, self.stroke()));
    }
}

/// Coefficients written out as a polynomial, or `name(s)` when they are not plain numbers.
fn polynomial(src: &str, x: &str, name: &str) -> String {
    let c: Option<Vec<f64>> = src.trim().trim_matches(['[', ']']).split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
    let Some(c) = c.filter(|c| !c.is_empty()) else { return format!("{name}({x})") };
    let n = c.len() - 1;
    let mut o = String::new();
    for (i, v) in c.iter().enumerate().filter(|v| *v.1 != 0.0) {
        o.push_str(if *v < 0.0 { "-" } else if o.is_empty() { "" } else { "+" });
        let e = n - i;
        if v.abs() != 1.0 || e == 0 {
            o.push_str(&v.abs().to_string());
        }
        match e {
            0 => {}
            1 => o.push_str(x),
            2 => o.push_str(&format!("{x}²")),
            3 => o.push_str(&format!("{x}³")),
            e => o.push_str(&format!("{x}^{e}")),
        }
    }
    if o.is_empty() { "0".into() } else { o }
}
pub fn number(v: f64) -> String {
    let s = format!("{v:.4}");
    if v == 0.0 {
        "0".into()
    } else if v.is_finite() && (v.abs() >= 1e6 || v.abs() < 1e-3) {
        format!("{v:.3e}")
    } else if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}

/// Draw `b` in the screen rectangle `r`. `shown` is what a Display last received.
pub fn draw(p: &Painter, r: Rect, b: &Block, k: f32, line: Color32, paper: Color32, shown: Option<&[f64]>) {
    // Colours chosen for the block; white and black mean those of the window.
    let line = colour(b.get("ForegroundColor")).filter(|_| b.get("ForegroundColor") != "black").unwrap_or(line);
    let paper = match b.get("BackgroundColor") {
        "white" | "automatic" => paper,
        s => colour(s).unwrap_or(paper),
    };
    // Dark ink on light blocks, whatever the theme.
    let line = if colour(b.get("BackgroundColor")).is_some() && b.get("BackgroundColor") != "white" && b.get("ForegroundColor") == "black" { if paper.r() as u32 + paper.g() as u32 + paper.b() as u32 > 330 { Color32::BLACK } else { Color32::WHITE } } else { line };
    let out = b.get("Commented");
    let (line, paper) = if out == "on" || out == "through" { (line.gamma_multiply(0.4), paper) } else { (line, paper) };
    picture(p, r, b, k, line, paper, shown);
    let d = Ink { p, r, k, line, paper, flip: b.flip, rot: b.rot };
    parts::labels(&d, b, line);
    match out {
        "on" => {
            p.text(r.left_top() + vec2(3.0, 1.0) * k, Align2::LEFT_TOP, "%", FontId::proportional(11.0 * k), line);
        }
        "through" => {
            p.line_segment([d.at(0.0, 0.5), d.at(1.0, 0.5)], Stroke::new(2.5 * k, line));
        }
        _ => {}
    }
    if b.link.is_some() {
        // A bent arrow: the block comes from a library.
        let q = r.left_bottom() + vec2(4.0, -4.0) * k;
        p.line_segment([q, q + vec2(0.0, -5.0) * k], d.stroke());
        p.arrow(q + vec2(0.0, -5.0) * k, vec2(7.0, 0.0) * k, d.stroke());
    }
}
/// Colour names of block diagrams, or three numbers from 0 to 1.
pub fn colour(s: &str) -> Option<Color32> {
    let c = |r: u8, g: u8, b: u8| Some(Color32::from_rgb(r, g, b));
    match s.trim().to_lowercase().as_str() {
        "black" => c(0, 0, 0),
        "white" => c(255, 255, 255),
        "red" => c(235, 70, 60),
        "green" => c(90, 200, 90),
        "blue" => c(70, 110, 235),
        "cyan" => c(110, 225, 235),
        "magenta" => c(225, 110, 225),
        "yellow" => c(250, 235, 100),
        "gray" => c(180, 180, 180),
        "lightblue" => c(170, 210, 250),
        "orange" => c(250, 175, 80),
        "darkgreen" => c(30, 130, 60),
        s => {
            let v: Vec<f32> = s.trim_matches(['[', ']']).split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
            if let [r, g, b, ..] = v[..] { Some(Color32::from_rgb((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)) } else { None }
        }
    }
}
/// Pictures of masks, worked out once for each version of a mask.
fn strokes(m: &Mask) -> Rc<Vec<Draw>> {
    thread_local!(static KNOWN: RefCell<Vec<(Mask, Rc<Vec<Draw>>)>> = const { RefCell::new(vec![]) });
    KNOWN.with(|k| {
        let mut k = k.borrow_mut();
        if let Some(x) = k.iter().find(|x| x.0 == *m) {
            return x.1.clone();
        }
        if k.len() > 300 {
            k.clear();
        }
        let v = Rc::new(mask::icon(m));
        k.push((m.clone(), v.clone()));
        v
    })
}
fn masked(d: &Ink, b: &Block, v: &[Draw]) {
    let r = d.r;
    let at = |x: f64, y: f64| pos2(r.min.x + r.width() * x as f32, r.max.y - r.height() * y as f32);
    for s in v {
        match s {
            Draw::Center(t) => {
                let n = t.lines().count().max(1) as f32;
                for (i, l) in t.lines().enumerate() {
                    d.text_in(r.translate(vec2(0.0, (i as f32 - (n - 1.0) / 2.0) * 12.0 * d.k)), l, 11.0, true);
                }
            }
            Draw::At(x, y, t) => {
                d.p.text(at(*x, *y), Align2::LEFT_CENTER, t, FontId::proportional(10.0 * d.k), d.line);
            }
            Draw::Curve(v) => {
                d.p.add(Shape::line(v.iter().map(|q| at(0.08 + 0.84 * q.0, 0.1 + 0.8 * q.1)).collect(), Stroke::new((1.2 * d.k).max(0.8), d.line)));
            }
            Draw::Port { out, i, text } => {
                let n = if *out { b.ports().1 } else { b.inputs() };
                if *i < n {
                    d.beside(d.place(b, if *out { b.out_at(*i) } else { b.in_at(*i) }), text);
                }
            }
            Draw::Fraction(a, z) => d.fraction(&polynomial(a, "s", "num"), &polynomial(z, "s", "den")),
            Draw::Fill(v, c) => {
                let c = Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
                d.p.add(Shape::convex_polygon(v.iter().map(|q| at(q.0, q.1)).collect(), c, Stroke::NONE));
            }
        }
    }
}
fn picture(p: &Painter, r: Rect, b: &Block, k: f32, line: Color32, paper: Color32, shown: Option<&[f64]>) {
    let d = Ink { p, r, k, line, paper, flip: b.flip, rot: b.rot };
    let c = r.center();
    let g = |n: &str| b.get(n);
    let wave = |f: &dyn Fn(f32) -> f32| -> Vec<(f32, f32)> { (0..=24).map(|i| i as f32 / 24.0).map(|x| (x, f(x))).collect() };
    let tau = std::f32::consts::TAU;
    if let Some(m) = &b.mask {
        let v = strokes(m);
        if !v.is_empty() {
            if m.frame {
                d.frame();
            }
            return masked(&d, b, &v);
        }
    }
    if parts::picture(&d, b) || addons::picture(&d, b, shown) {
        return;
    }
    match b.kind.as_str() {
        "Gain" | "SliderGain" => {
            d.poly(vec![d.at(0.0, 0.0), d.at(1.0, 0.5), d.at(0.0, 1.0)]);
            // The text sits in the wide part of the triangle.
            let q = Rect::from_center_size(d.at(0.36, 0.5), r.size() * if b.rot % 2 == 0 { vec2(0.66, 1.0) } else { vec2(0.8, 0.66) });
            if !d.text_in(q, if b.kind == "Gain" { g("Gain") } else { g("gain") }, 11.0, false) {
                d.text_in(q, "-K-", 10.0, true);
            }
            return;
        }
        "Sum" if g("IconShape") == "round" => {
            p.circle(c, r.width() / 2.0, paper, d.stroke());
            for (i, s) in b.signs().iter().enumerate() {
                let (x, y) = b.in_at(i);
                let q = vec2((x - (b.pos[0] + b.pos[2]) / 2.0) as f32, (y - (b.pos[1] + b.pos[3]) / 2.0) as f32) * k * 0.55;
                p.text(c + q, Align2::CENTER_CENTER, if *s == '-' { "−" } else { "+" }, FontId::proportional(10.0 * k), line);
            }
            return;
        }
        "Inport" | "Outport" => {
            p.rect(r, r.height() / 2.0, paper, d.stroke(), StrokeKind::Middle);
            d.text(g("Port"));
            return;
        }
        "Mux" | "Demux" | "BusCreator" | "BusSelector" => {
            p.rect_filled(r, 0.0, line);
            return;
        }
        "Goto" | "From" => {
            // The arrow tip is where the signal leaves the page, or comes from.
            let t = 0.3 * r.height().min(r.width()) / if b.rot % 2 == 0 { r.width() } else { r.height() };
            d.poly(if b.kind == "Goto" { vec![d.at(0.0, 0.0), d.at(1.0 - t, 0.0), d.at(1.0, 0.5), d.at(1.0 - t, 1.0), d.at(0.0, 1.0)] } else { vec![d.at(t, 0.0), d.at(1.0, 0.0), d.at(1.0, 1.0), d.at(t, 1.0), d.at(0.0, 0.5)] });
            d.text(&if g("TagVisibility") == "global" { format!("{{{}}}", g("GotoTag")) } else { format!("[{}]", g("GotoTag")) });
            return;
        }
        "Ground" | "Terminator" => {
            if b.kind == "Ground" {
                d.seg((1.0, 0.5), (0.5, 0.5));
                p.line_segment([c, c + vec2(0.0, r.height() * 0.15)], d.stroke());
                for (i, h) in [0.4, 0.25, 0.1].into_iter().enumerate() {
                    p.hline(c.x - r.width() * h..=c.x + r.width() * h, c.y + r.height() * (0.15 + 0.14 * i as f32), d.stroke());
                }
            } else {
                d.seg((0.0, 0.5), (0.5, 0.5));
                d.seg((0.5, 0.15), (0.5, 0.85));
            }
            return;
        }
        "Stop" => {
            let v = (0..8).map(|i| (tau * (i as f32 + 0.5) / 8.0).sin_cos()).map(|(s, q)| c + vec2(q * r.width(), s * r.height()) * 0.52).collect();
            d.poly(v);
            d.text_in(r.shrink(2.0 * k), "STOP", 9.0, true);
            return;
        }
        "DataStoreMemory" => {
            d.frame();
            for x in [0.08, 0.92] {
                p.vline(r.min.x + r.width() * x, r.y_range(), d.stroke());
            }
            d.text_in(r.shrink2(vec2(r.width() * 0.08, 0.0)), g("DataStoreName"), 11.0, true);
            return;
        }
        "GotoTagVisibility" => {
            p.rect(r, r.height() / 2.0, paper, d.stroke(), StrokeKind::Middle);
            d.text(&format!("{{{}}}", g("GotoTag")));
            return;
        }
        _ => d.frame(),
    }
    let axes = Some((0.5, 0.5));
    let named = |s: &str| s.split(',').map(|x| x.trim().to_string()).collect::<Vec<_>>();
    match b.kind.as_str() {
        "Constant" => {
            if !d.text_in(r, g("Value"), 11.0, false) {
                d.text("-C-");
            }
        }
        "Step" => d.curve(None, &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]),
        "Ramp" => d.curve(None, &[(0.0, 0.0), (0.35, 0.0), (1.0, 1.0)]),
        "Sin" => d.curve(Some((0.0, 0.5)), &wave(&|x| 0.5 + 0.5 * (x * tau).sin())),
        "DiscretePulseGenerator" => d.curve(None, &[(0.0, 0.0), (0.15, 0.0), (0.15, 1.0), (0.4, 1.0), (0.4, 0.0), (0.65, 0.0), (0.65, 1.0), (0.9, 1.0), (0.9, 0.0), (1.0, 0.0)]),
        "SignalGenerator" => match g("WaveForm") {
            "square" => d.curve(None, &[(0.0, 0.0), (0.0, 1.0), (0.5, 1.0), (0.5, 0.0), (1.0, 0.0), (1.0, 1.0)]),
            "sawtooth" => d.curve(None, &[(0.0, 0.0), (0.5, 1.0), (0.5, 0.0), (1.0, 1.0), (1.0, 0.0)]),
            _ => d.curve(Some((0.0, 0.5)), &wave(&|x| 0.5 + 0.5 * (x * 2.0 * tau).sin())),
        },
        "RepeatingSequence" => d.curve(None, &[(0.0, 0.0), (0.5, 1.0), (0.5, 0.0), (1.0, 1.0), (1.0, 0.0)]),
        "ChirpSignal" => d.curve(None, &wave(&|x| 0.5 + 0.5 * (x * x * 3.0 * tau).sin())),
        "RandomNumber" | "UniformRandomNumber" => d.curve(Some((0.0, 0.5)), &[(0.0, 0.5), (0.1, 0.8), (0.2, 0.3), (0.3, 0.6), (0.4, 1.0), (0.5, 0.2), (0.6, 0.55), (0.7, 0.0), (0.8, 0.7), (0.9, 0.4), (1.0, 0.6)]),
        "RepeatingSequenceInterpolated" => d.curve(None, &[(0.0, 0.6), (0.25, 0.1), (0.5, 0.95), (0.75, 0.3), (1.0, 0.1)]),
        "RepeatingSequenceStair" => d.curve(None, &[(0.0, 0.6), (0.25, 0.6), (0.25, 0.1), (0.5, 0.1), (0.5, 0.95), (0.75, 0.95), (0.75, 0.3), (1.0, 0.3)]),
        "BandLimitedNoise" => d.curve(None, &[(0.0, 0.45), (0.06, 0.8), (0.13, 0.2), (0.2, 0.65), (0.27, 0.35), (0.34, 1.0), (0.41, 0.3), (0.48, 0.6), (0.55, 0.0), (0.62, 0.7), (0.7, 0.4), (0.78, 0.9), (0.86, 0.15), (0.93, 0.6), (1.0, 0.4)]),
        "CounterFreeRunning" | "CounterLimited" => {
            d.curve(None, &[(0.0, 0.0), (0.2, 0.0), (0.2, 0.33), (0.4, 0.33), (0.4, 0.66), (0.6, 0.66), (0.6, 1.0), (0.8, 1.0), (0.8, 0.0), (1.0, 0.0)]);
            if b.kind == "CounterLimited" {
                p.text(r.right_top() + vec2(-2.0, 1.0) * k, Align2::RIGHT_TOP, format!("≤{}", g("uplimit")), FontId::proportional(7.5 * k), line);
            }
        }
        "SignalBuilder" => {
            d.curve(None, &[(0.0, 0.55), (0.2, 0.55), (0.35, 0.95), (0.6, 0.95), (0.7, 0.55), (1.0, 0.55)]);
            d.curve(None, &[(0.0, 0.05), (0.4, 0.05), (0.4, 0.4), (0.8, 0.4), (0.8, 0.05), (1.0, 0.05)]);
        }
        "FromFile" | "FromSpreadsheet" => d.text(g("FileName")),
        "ToFile" => d.text(g("Filename")),
        "Clock" => {
            let q = r.width().min(r.height()) * 0.36;
            p.circle_stroke(c, q, d.stroke());
            p.line_segment([c, c - vec2(0.0, q * 0.75)], d.stroke());
            p.line_segment([c, c + vec2(q * 0.5, 0.0)], d.stroke());
        }
        "DigitalClock" => d.text("12:34"),
        "FromWorkspace" | "ToWorkspace" => d.text(g("VariableName")),
        "Scope" | "XYGraph" => {
            let q = Rect::from_min_max(r.min + r.size() * vec2(0.16, 0.14), r.max - r.size() * vec2(0.16, 0.34));
            p.rect_stroke(q, 0.0, d.stroke(), StrokeKind::Middle);
            if b.kind == "XYGraph" {
                p.circle_stroke(q.center(), q.height() * 0.3, d.stroke());
            }
        }
        "Display" => {
            let v = shown.unwrap_or(&[]);
            let s: Vec<String> = v.iter().take(4).map(|x| number(*x)).collect();
            let s = if v.is_empty() { "0".into() } else { s.join("  ") + if v.len() > 4 { " …" } else { "" } };
            d.text(&s);
        }
        "Integrator" => {
            d.fraction("1", "s");
            let full = b.on("LimitOutput");
            if full {
                let q = Rect::from_center_size(d.at(0.85, 0.22), vec2(8.0, 7.0) * k);
                Ink { r: q, ..d }.curve(None, &[(0.0, 0.0), (0.3, 0.0), (0.7, 1.0), (1.0, 1.0)]);
            }
            let mut v = vec![""];
            if g("ExternalReset") != "none" {
                v.push(match g("ExternalReset") { "rising" => "/", "falling" => "\\", "either" => "±", _ => "R" });
            }
            if g("InitialConditionSource") == "external" {
                v.push("x₀");
            }
            d.ports(b, &v, &[]);
        }
        "SecondOrderIntegrator" => {
            d.fraction("1", "s²");
            d.ports(b, &["u"], &["x", "dx"]);
        }
        "Derivative" => d.fraction("du", "dt"),
        "TransferFcn" => d.fraction(&polynomial(g("Numerator"), "s", "num"), &polynomial(g("Denominator"), "s", "den")),
        "DiscreteTransferFcn" => d.fraction(&polynomial(g("Numerator"), "z", "num"), &polynomial(g("Denominator"), "z", "den")),
        "ZeroPole" | "DiscreteZeroPole" => {
            let x = if b.kind == "ZeroPole" { "s" } else { "z" };
            let f = |s: &str| {
                let v: Option<Vec<f64>> = s.trim().trim_matches(['[', ']']).split([' ', ',', ';']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
                v.map(|v| v.iter().map(|z| if *z == 0.0 { x.to_string() } else if *z > 0.0 { format!("({x}-{z})") } else { format!("({x}+{})", -z) }).collect::<String>())
            };
            let gain = if g("Gain").trim() == "1" { String::new() } else { g("Gain").to_string() };
            let n = format!("{gain}{}", f(g("Zeros")).unwrap_or(format!("zeros({x})")));
            d.fraction(if n.is_empty() { "1" } else { &n }, &f(g("Poles")).map_or(format!("poles({x})"), |s| if s.is_empty() { "1".into() } else { s }));
        }
        "StateSpace" | "DiscreteStateSpace" => {
            let [a, z] = if b.kind == "StateSpace" { ["x' = Ax+Bu", "y = Cx+Du"] } else { ["x(n+1)=Ax+Bu", "y(n)=Cx+Du"] };
            d.text_in(Rect::from_min_max(r.min, pos2(r.max.x, c.y)).translate(vec2(0.0, k)), a, 9.5, true);
            d.text_in(Rect::from_min_max(pos2(r.min.x, c.y), r.max).translate(vec2(0.0, -k)), z, 9.5, true);
        }
        "PIDController" | "DiscretePIDController" => {
            let v: String = [("P", "P"), ("I", "I"), ("D", "D")].iter().filter(|x| g(x.1).trim() != "0").map(|x| x.0).collect();
            d.text(&format!("{}({})", if v.is_empty() { "PID" } else { &v }, if b.kind == "PIDController" { "s" } else { "z" }));
        }
        "PIDController2DOF" => {
            d.text("PID(s)");
            d.ports(b, &["r", "y"], &[]);
        }
        "VariableTransportDelay" => d.two("u(t-d)", "d varies"),
        "FirstOrderHold" => d.curve(None, &[(0.0, 0.1), (0.3, 0.45), (0.3, 0.35), (0.6, 0.9), (0.6, 0.75), (1.0, 0.95)]),
        "TappedDelay" => d.two(&format!("{} delays", g("NumDelays")), "z^-1 … z^-n"),
        "Difference" => d.fraction("z-1", "z"),
        "DiscreteFilter" => d.fraction(&inverse(g("Numerator"), "num"), &inverse(g("Denominator"), "den")),
        "DiscreteFir" => d.text(&inverse(g("Coefficients"), "num")),
        "TransportDelay" => d.curve(None, &[(0.0, 0.15), (0.2, 0.15), (0.45, 0.85), (0.45, 0.85), (0.6, 0.85), (0.6, 0.85), (0.35, 0.15), (0.75, 0.15), (1.0, 0.85)]),
        "UnitDelay" => d.fraction("1", "z"),
        "Delay" => {
            d.text(&if g("DelayLengthSource") == "Input port" { "z^-d".into() } else { format!("z^-{}", g("DelayLength")) });
            let mut v = vec!["u"];
            if g("DelayLengthSource") == "Input port" {
                v.push("d");
            }
            if g("ExternalReset") != "None" {
                v.push("R");
            }
            if v.len() > 1 {
                d.ports(b, &v, &[]);
            }
        }
        "Memory" => d.curve(None, &[(0.0, 0.1), (0.3, 0.1), (0.3, 0.7), (0.7, 0.7), (0.7, 0.1), (1.0, 0.1)]),
        "ZeroOrderHold" => d.curve(None, &[(0.0, 0.1), (0.2, 0.1), (0.2, 0.6), (0.4, 0.6), (0.4, 0.95), (0.7, 0.95), (0.7, 0.5), (1.0, 0.5)]),
        "DiscreteIntegrator" => match g("IntegratorMethod") {
            m if m.contains("Backward") => d.fraction("K Ts z", "z-1"),
            m if m.contains("Trap") => d.fraction("K Ts (z+1)", "2(z-1)"),
            m if m.starts_with("Accum") => d.fraction("K", "z-1"),
            _ => d.fraction("K Ts", "z-1"),
        },
        "DiscreteDerivative" => d.fraction("K (z-1)", "Ts z"),
        "Sum" | "Product" => {
            let s = b.signs();
            if b.kind == "Product" && s.iter().all(|c| *c == '*') {
                d.text_in(r, "×", 16.0, true);
            } else {
                for (i, q) in s.iter().enumerate() {
                    let at = d.at(0.24, (2 * i + 1) as f32 / (2 * s.len()) as f32);
                    let t = match q {
                        '-' => "−",
                        '/' => "÷",
                        '*' => "×",
                        _ => "+",
                    };
                    p.text(at, Align2::CENTER_CENTER, t, FontId::proportional(11.0 * k), line);
                }
            }
        }
        "Abs" => d.text("|u|"),
        "Signum" => d.curve(axes, &[(0.0, 0.1), (0.5, 0.1), (0.5, 0.9), (1.0, 0.9)]),
        "Bias" => d.text(&format!("u+{}", g("Bias"))),
        "Math" => d.text(match g("Operator") {
            "exp" => "e^u",
            "square" => "u²",
            "reciprocal" => "1/u",
            "pow" => "u^v",
            o => o,
        }),
        "Sqrt" => d.text("√u"),
        "Trigonometry" | "Rounding" | "Logic" | "RelationalOperator" => d.text(match g("Operator") {
            "<=" => "≤",
            ">=" => "≥",
            "~=" => "≠",
            o => o,
        }),
        "MinMax" => d.text(g("Function")),
        "DotProduct" => {
            d.text_in(r, "•", 18.0, true);
        }
        "SumOfElements" => {
            d.text_in(r, "Σ", 16.0, true);
        }
        "UnaryMinus" => d.text("−u"),
        "SampleTimeMath" => d.text(&format!("u{}Ts", match g("TsampMathOp") { "*" => "·", o => o })),
        "Polyval" => d.two("P(u)", "O(P)=n"),
        "AlgebraicConstraint" => {
            d.two("Solve", "f(z)=0");
            d.ports(b, &["f"], &["z"]);
        }
        "Assignment" => {
            d.ports(b, &["Y₀", "U"], &["Y(E)=U"]);
        }
        "Find" => d.two("find", "u≠0"),
        "MinMaxRunningResettable" => {
            d.ports(b, &["u", "R"], &[&format!("{}(u,y)", g("Function"))]);
        }
        "PermuteDimensions" => d.two("permute", g("Order")),
        "Reshape" => d.text("U(:)"),
        "Squeeze" => d.text("squeeze"),
        "Concatenate" => {
            let n = b.ports().0.max(1);
            for i in 1..n.min(8) {
                let y = i as f32 / n as f32;
                p.line_segment([d.at(0.0, y), d.at(1.0, y)], Stroke::new(0.7 * k, line));
            }
        }
        "ComplexToMagnitudeAngle" => d.ports(b, &["u"], if b.ports().1 == 2 { &["|u|", "arg u"] } else if g("Output") == "Angle" { &["arg u"] } else { &["|u|"] }),
        "ComplexToRealImag" => d.ports(b, &["u"], if b.ports().1 == 2 { &["Re", "Im"] } else if g("Output").starts_with("Im") { &["Im"] } else { &["Re"] }),
        "MagnitudeAngleToComplex" => d.ports(b, if b.ports().0 == 2 { &["|u|", "arg u"] } else if g("Input") == "Angle" { &["arg u"] } else { &["|u|"] }, &["u"]),
        "RealImagToComplex" => d.ports(b, if b.ports().0 == 2 { &["Re", "Im"] } else if g("Input").starts_with("Im") { &["Im"] } else { &["Re"] }, &["u"]),
        "IntervalTest" => d.curve(axes, &[(0.0, 0.1), (0.3, 0.1), (0.3, 0.9), (0.7, 0.9), (0.7, 0.1), (1.0, 0.1)]),
        "IntervalTestDynamic" => {
            d.curve(None, &[(0.35, 0.3), (0.45, 0.3), (0.45, 0.7), (0.8, 0.7), (0.8, 0.3), (0.95, 0.3)]);
            d.ports(b, &["up", "u", "lo"], &[]);
        }
        "SaturationDynamic" | "DeadZoneDynamic" | "RateLimiterDynamic" => {
            let v: &[(f32, f32)] = match b.kind.as_str() {
                "SaturationDynamic" => &[(0.4, 0.2), (0.55, 0.2), (0.8, 0.8), (1.0, 0.8)],
                "DeadZoneDynamic" => &[(0.4, 0.1), (0.6, 0.5), (0.78, 0.5), (1.0, 0.9)],
                _ => &[(0.45, 0.1), (0.9, 0.9)],
            };
            d.curve(None, v);
            d.ports(b, &["up", "u", "lo"], &["y"]);
        }
        "HitCross" => {
            d.curve(None, &[(0.0, 0.5), (1.0, 0.5)]);
            d.curve(None, &[(0.1, 0.0), (0.4, 0.35), (0.6, 0.65), (0.9, 1.0)]);
            p.circle_stroke(c, 3.0 * k, d.stroke());
        }
        "WrapToZero" => d.curve(axes, &[(0.0, 0.0), (0.7, 0.9), (0.7, 0.5), (1.0, 0.5)]),
        "CombinatorialLogic" => {
            for x in [0.35, 0.65] {
                p.vline(r.min.x + r.width() * x, r.shrink(5.0 * k).y_range(), Stroke::new(0.7 * k, line));
            }
            for (i, t) in ["0 0 1", "0 1 0", "1 1 1"].into_iter().enumerate() {
                for (j, t) in t.split(' ').enumerate() {
                    p.text(pos2(r.min.x + r.width() * (0.2 + 0.3 * j as f32), r.min.y + r.height() * (0.25 + 0.25 * i as f32)), Align2::CENTER_CENTER, t, FontId::proportional(7.5 * k), line);
                }
            }
        }
        "DetectChange" => d.two("U ≠", "U/z"),
        "DetectIncrease" => d.two("U >", "U/z"),
        "DetectDecrease" => d.two("U <", "U/z"),
        "DetectRisePositive" => d.two("U > 0", "& ≤ 0 /z"),
        "DetectRiseNonnegative" => d.two("U ≥ 0", "& < 0 /z"),
        "DetectFallNegative" => d.two("U < 0", "& ≥ 0 /z"),
        "DetectFallNonpositive" => d.two("U ≤ 0", "& > 0 /z"),
        "BitwiseOperator" => d.two(g("logicop"), if b.on("UseBitMask") && g("logicop") != "NOT" { g("BitMask") } else { "bits" }),
        "ArithShift" => d.two(if g("BitShiftDirection") == "Right" { "Vy = Vu >>" } else { "Vy = Vu <<" }, g("BitShiftNumber")),
        "BitSet" => d.two("set", &format!("bit {}", g("iBit"))),
        "BitClear" => d.two("clear", &format!("bit {}", g("iBit"))),
        "PreLookup" => {
            d.curve(None, &[(0.2, 0.0), (0.2, 0.3), (0.45, 0.3), (0.45, 0.6), (0.7, 0.6), (0.7, 0.95)]);
            d.ports(b, &["u"], &["k", "f"]);
        }
        "Interpolation_n-D" => {
            d.text(&format!("{}-D T(k,f)", g("NumberOfTableDimensions")));
            d.ports(b, &["k1", "f1", "k2", "f2", "k3", "f3"], &[]);
        }
        "LookupNDDirect" => {
            d.two(&format!("{}-D T[k]", g("NumberOfTableDimensions")), g("InputsSelectThisObjectFromTable"));
        }
        "LookupTableDynamic" => {
            d.curve(None, &[(0.4, 0.1), (0.6, 0.35), (0.75, 0.8), (1.0, 0.95)]);
            d.ports(b, &["x", "xdat", "ydat"], &["y"]);
        }
        "SineLookup" => d.text("sin(2πu)"),
        "CosineLookup" => d.text("cos(2πu)"),
        "IndexVector" => {
            d.text_in(Rect::from_min_max(d.at(0.4, 0.0).min(d.at(1.0, 1.0)), d.at(0.4, 0.0).max(d.at(1.0, 1.0))), "U(k)", 9.5, true);
            d.ports(b, &["k", "U"], &[]);
        }
        "ManualSwitch" => {
            let y = if g("sw") == "0" { 0.75 } else { 0.25 };
            d.seg((0.0, 0.25), (0.28, 0.25));
            d.seg((0.0, 0.75), (0.28, 0.75));
            d.seg((0.72, 0.5), (1.0, 0.5));
            d.seg((0.28, y), (0.72, 0.5));
            for q in [(0.28, 0.25), (0.28, 0.75), (0.72, 0.5)] {
                p.circle(d.at(q.0, q.1), 2.0 * k, paper, d.stroke());
            }
        }
        "Merge" => {
            let n = b.ports().0.min(12);
            for i in 0..n {
                d.seg((0.0, (2 * i + 1) as f32 / (2 * n) as f32), (0.45, 0.5));
            }
            d.seg((0.45, 0.5), (1.0, 0.5));
        }
        "BusAssignment" => {
            let v = named(g("AssignedSignals"));
            d.ports(b, &std::iter::once("Bus").chain(v.iter().map(|s| s.rsplit('.').next().unwrap_or(s))).collect::<Vec<_>>(), &[":="]);
        }
        "DataStoreRead" | "DataStoreWrite" => d.text(g("DataStoreName")),
        "CompareToConstant" => d.text(&format!("{} {}", g("relop"), g("const"))),
        "CompareToZero" => d.text(&format!("{} 0", g("relop"))),
        "Saturate" => d.curve(axes, &[(0.0, 0.1), (0.25, 0.1), (0.75, 0.9), (1.0, 0.9)]),
        "DeadZone" => d.curve(axes, &[(0.0, 0.05), (0.33, 0.5), (0.67, 0.5), (1.0, 0.95)]),
        "Relay" => d.curve(axes, &[(0.0, 0.1), (0.7, 0.1), (0.7, 0.9), (1.0, 0.9), (0.3, 0.9), (0.3, 0.1)]),
        "Quantizer" => d.curve(axes, &[(0.0, 0.05), (0.15, 0.05), (0.15, 0.3), (0.4, 0.3), (0.4, 0.5), (0.6, 0.5), (0.6, 0.7), (0.85, 0.7), (0.85, 0.95), (1.0, 0.95)]),
        "RateLimiter" => d.curve(axes, &[(0.2, 0.0), (0.8, 1.0)]),
        "Backlash" => d.curve(axes, &[(0.0, 0.1), (0.35, 0.1), (0.8, 0.9), (1.0, 0.9), (0.65, 0.9), (0.2, 0.1)]),
        "Coulomb" => d.curve(axes, &[(0.0, 0.0), (0.5, 0.25), (0.5, 0.75), (1.0, 1.0)]),
        "Lookup_n-D" => {
            if b.ports().0 > 1 {
                d.two(&format!("{}-D", b.ports().0), "T(u)");
            } else {
                d.curve(axes, &wave(&|x| 0.5 + 0.48 * ((x - 0.5) * 6.0).tanh()));
            }
        }
        "Switch" | "MultiPortSwitch" => {
            let n = b.ports().0;
            let y = |i: usize| (2 * i + 1) as f32 / (2 * n) as f32;
            for i in 0..n {
                d.seg((0.0, y(i)), (0.28, y(i)));
                if (b.kind == "Switch") == (i != 1) && (b.kind == "Switch" || i > 0) || b.kind != "Switch" && i > 0 {
                    p.circle_filled(d.at(0.28, y(i)), 1.6 * k, line);
                }
            }
            d.seg((1.0, 0.5), (0.72, 0.5));
            d.seg((0.72, 0.5), (0.28, y(if b.kind == "Switch" { 0 } else { 1 })));
            if b.kind == "Switch" {
                let t = match g("Criteria") { "u2 ~= 0" => "≠0".into(), c if c.contains(">=") => format!("≥{}", g("Threshold")), _ => format!(">{}", g("Threshold")) };
                p.text(d.at(0.3, 0.5) + vec2(0.0, 5.0 * k), Align2::CENTER_TOP, t, FontId::proportional(7.0 * k), line);
            }
        }
        "Selector" => d.text(&format!("U({})", g("Indices").trim_matches(['[', ']']))),
        "Fcn" => {
            if !d.text_in(r, g("Expr"), 11.0, false) {
                d.text("f(u)");
            }
        }
        "MATLABFcn" => d.text(g("MATLABFcn")),
        "MATLABFunction" => {
            let n = g("Script").lines().find(|l| l.trim_start().starts_with("function")).map_or("fcn", |l| {
                let l = l.trim_start()["function".len()..].trim();
                l.split_once('=').map_or(l, |x| x.1).split('(').next().unwrap_or("fcn").trim()
            });
            d.text(n);
        }
        "SubSystem" => {
            let Some(s) = &b.sub else { return };
            for kind in ["Inport", "Outport"] {
                for (i, id) in s.numbered(kind).into_iter().enumerate() {
                    d.beside(d.place(b, if kind == "Inport" { b.in_at(i) } else { b.out_at(i) }), &s.blocks[&id].name);
                }
            }
            for (i, n) in b.controls().iter().enumerate() {
                let q = d.place(b, b.in_at(b.ports().0 + i));
                let q = q + (c - q).normalized() * 8.0 * k;
                match *n {
                    "Ifaction" | "Reset" => {
                        p.text(q, Align2::CENTER_CENTER, if *n == "Reset" { "R" } else { "if { }" }, FontId::proportional(8.0 * k), line);
                    }
                    n => control(&Ink { r: Rect::from_center_size(q, vec2(9.0, 7.0) * k), ..d }, n == "Enable"),
                }
            }
            let mark = if b.on("Variant") { "variant" } else if s.count("ForIterator") > 0 { "for { }" } else if s.count("WhileIterator") > 0 { "while { }" } else if s.blocks.values().any(|b| b.kind == "TriggerPort" && b.get("TriggerType") == "function-call") { "f()" } else { "" };
            if !mark.is_empty() {
                d.text_in(r, mark, 9.5, true);
            }
            if b.on("TreatAsAtomicUnit") {
                p.rect_stroke(r.shrink(2.0 * k), 0.0, Stroke::new(0.6 * k, line), StrokeKind::Middle);
            }
        }
        "If" => {
            let n = b.ports().0;
            let names: Vec<String> = (1..=n).map(|i| format!("u{i}")).collect();
            let mut o = vec![format!("if ({})", g("IfExpression"))];
            o.extend(rustlab_core::sim::split_top(g("ElseIfExpressions")).into_iter().map(|e| format!("elseif ({e})")));
            o.push("else".into());
            d.ports(b, &names.iter().map(|s| s.as_str()).collect::<Vec<_>>(), &o.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        }
        "SwitchCase" => {
            let mut o: Vec<String> = rustlab_core::sim::split_top(g("CaseConditions").trim().trim_start_matches('{').trim_end_matches('}')).into_iter().map(|c| format!("case {c}:")).collect();
            o.push("default:".into());
            d.ports(b, &["u1"], &o.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        }
        "ForIterator" => d.two("For", "1 : N"),
        "WhileIterator" => {
            d.text(if g("WhileBlockType") == "while" { "while" } else { "do…while" });
        }
        "FunctionCallGenerator" => d.text("f()"),
        "ActionPort" => d.text("if"),
        "ResetPort" => d.text("R"),
        "ModelReference" => {
            // Bevelled corners tell another model from a subsystem.
            for (q, x, y) in [(r.left_top(), 1.0, 1.0), (r.right_top(), -1.0, 1.0), (r.left_bottom(), 1.0, -1.0), (r.right_bottom(), -1.0, -1.0)] {
                let t = 6.0 * k;
                p.add(Shape::convex_polygon(vec![q, q + vec2(x * t, 0.0), q + vec2(0.0, y * t)], line, Stroke::NONE));
            }
            d.text(if g("ModelName").is_empty() { "Model" } else { g("ModelName") });
        }
        "S-Function" | "M-S-Function" => d.text(g("FunctionName")),
        "MATLABSystem" => if g("System").is_empty() { d.two("MATLAB", "System") } else { d.text(g("System")) },
        "Chart" => chart(&d, b),
        "SignalConversion" => d.text("copy"),
        "SignalSpecification" => d.two("inherit", ""),
        "RateTransition" => d.curve(None, &[(0.0, 0.1), (0.3, 0.1), (0.3, 0.35), (0.5, 0.35), (0.5, 0.6), (0.6, 0.6), (0.6, 0.72), (0.7, 0.72), (0.7, 0.84), (0.8, 0.84), (0.8, 0.95), (1.0, 0.95)]),
        "InitialCondition" => d.text(&format!("[{}]", g("Value"))),
        "Width" => d.text("#"),
        "Assertion" => {
            // A gate that must stay open.
            d.seg((0.0, 0.5), (0.35, 0.5));
            p.circle_stroke(c + vec2(2.0, 0.0) * k, r.width() * 0.2, d.stroke());
            p.text(c + vec2(2.0, 0.0) * k, Align2::CENTER_CENTER, "!", FontId::proportional(12.0 * k), line);
        }
        t if t.starts_with("Check") => {
            let level = |y: f32| p.line_segment([pos2(r.min.x + r.width() * 0.12, r.max.y - y * r.height()), pos2(r.max.x - r.width() * 0.12, r.max.y - y * r.height())], Stroke::new(1.8 * k, line));
            match t {
                "CheckDiscreteGradient" => d.curve(None, &[(0.1, 0.1), (0.4, 0.1), (0.4, 0.8), (0.7, 0.8), (0.7, 0.95), (1.0, 0.95)]),
                _ => {
                    d.curve(None, &wave(&|x| 0.5 + if t.ends_with("Gap") { 0.35 } else { 0.18 } * (x * 2.0 * tau).sin()));
                    if !t.ends_with("LowerBound") {
                        level(if t.ends_with("Gap") { 0.6 } else { 0.8 });
                    }
                    if !t.ends_with("UpperBound") {
                        level(if t.ends_with("Gap") { 0.4 } else { 0.2 });
                    }
                }
            }
            match t {
                "CheckDynamicLowerBound" => d.ports(b, &["min", "sig"], &[]),
                "CheckDynamicUpperBound" => d.ports(b, &["max", "sig"], &[]),
                "CheckDynamicRange" | "CheckDynamicGap" => d.ports(b, &["max", "min", "sig"], &[]),
                _ => {}
            }
        }
        "EnablePort" | "TriggerPort" => control(&d, b.kind == "EnablePort"),
        "LTISystem" => d.text(g("sys")),
        "KalmanFilter" => {
            d.text("Kalman");
            d.ports(b, &["u", "y"], &["xhat"]);
        }
        "LMSFilter" => {
            d.text("LMS");
            d.ports(b, &["x", "d"], &["y", "e", "w"]);
        }
        "ErrorRateCalculation" => {
            d.text("Errors");
            d.ports(b, &["Tx", "Rx"], &[]);
        }
        "DFlipFlop" => d.ports(b, &["D", "CLK", "CLR"], &["Q", "!Q"]),
        "DLatch" => d.ports(b, &["D", "C"], &["Q", "!Q"]),
        "SRFlipFlop" => d.ports(b, &["S", "R"], &["Q", "!Q"]),
        "JKFlipFlop" => d.ports(b, &["J", "CLK", "K"], &["Q", "!Q"]),
        "Downsample" => d.text(&format!("{}:1", g("N"))),
        "Upsample" => d.text(&format!("1:{}", g("N"))),
        "FIRDecimation" => d.text(&format!("FIR {}:1", g("D"))),
        "FIRInterpolation" => d.text(&format!("FIR 1:{}", g("L"))),
        "SpectrumAnalyzer" => d.curve(None, &[(0.0, 0.1), (0.25, 0.12), (0.32, 0.9), (0.39, 0.12), (0.6, 0.1), (0.66, 0.5), (0.72, 0.1), (1.0, 0.1)]),
        "ArrayPlot" => [0.3, 0.7, 0.9, 0.5, 0.35].iter().enumerate().for_each(|(i, y)| d.seg((0.15 + 0.17 * i as f32, 0.9), (0.15 + 0.17 * i as f32, 1.0 - *y))),
        "AnalogFilterDesign" | "BiquadFilter" => d.curve(None, &[(0.0, 0.85), (0.45, 0.85), (0.65, 0.15), (1.0, 0.1)]),
        "MPSKModulator" | "RectangularQAMModulator" => d.text(&format!("{}-{}", g("M"), if b.kind.starts_with("MPSK") { "PSK" } else { "QAM" })),
        "MPSKDemodulator" | "RectangularQAMDemodulator" => d.two(&format!("{}-{}", g("M"), if b.kind.starts_with("MPSK") { "PSK" } else { "QAM" }), "demod"),
        k if rustlab_core::sim::vision::SPECS.iter().any(|s| s.kind == k) => {
            let (i, o) = rustlab_core::sim::vision::labels(b);
            d.ports(b, i, o);
            match rustlab_core::sim::spec(k).map_or(k, |s| s.name).split_once(' ') {
                Some((x, y)) => d.two(x, y),
                None => d.text(rustlab_core::sim::spec(k).map_or(k, |s| s.name)),
            }
        }
        // Short names speak for themselves; long ones take two lines.
        k => match rustlab_core::sim::spec(k).map_or(k, |s| s.name).split_once(' ') {
            Some((x, y)) => d.two(x, y),
            None => d.text(k),
        },
    }
}
/// A small picture of the first states of a chart, with the names of its ports.
fn chart(d: &Ink, b: &Block) {
    let (i, o) = rustlab_core::sim::chart::names(b.get("Chart"));
    let k = d.k;
    let q = Rect::from_center_size(d.r.center(), d.r.size() * vec2(0.34, 0.6));
    if rustlab_core::sim::chart::form(b.get("Chart")) != Default::default() {
        // A small table.
        d.p.rect_stroke(q, 0.0, d.stroke(), StrokeKind::Middle);
        for f in [0.25, 0.5, 0.75] {
            d.p.hline(q.x_range(), q.min.y + q.height() * f, d.stroke());
        }
        d.p.vline(q.min.x + q.width() * 0.45, q.y_range(), d.stroke());
    } else {
        for (y, x) in [(0.0, 0.0), (0.62, 0.35)] {
            d.p.rect_stroke(Rect::from_min_size(q.min + q.size() * vec2(x, y), q.size() * vec2(0.65, 0.38)), 2.5 * k, d.stroke(), StrokeKind::Middle);
        }
        d.p.arrow(q.min + q.size() * vec2(0.4, 0.38), q.size() * vec2(0.18, 0.22), d.stroke());
    }
    for i in 0..b.controls().len() {
        let q = d.place(b, b.in_at(b.ports().0 + i));
        let q = q + (d.r.center() - q).normalized() * 8.0 * k;
        control(&Ink { r: Rect::from_center_size(q, vec2(9.0, 7.0) * k), ..*d }, false);
    }
    d.ports(b, &i.iter().map(|s| s.as_str()).collect::<Vec<_>>(), &o.iter().map(|s| s.as_str()).collect::<Vec<_>>());
}
/// Coefficients as a polynomial in 1/z.
fn inverse(src: &str, name: &str) -> String {
    let c: Option<Vec<f64>> = src.trim().trim_matches(['[', ']']).split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
    let Some(c) = c.filter(|c| !c.is_empty() && c.len() < 5) else { return format!("{name}(z)") };
    let mut o = String::new();
    for (i, v) in c.iter().enumerate().filter(|v| *v.1 != 0.0) {
        o.push_str(if *v < 0.0 { "-" } else if o.is_empty() { "" } else { "+" });
        if v.abs() != 1.0 || i == 0 {
            o.push_str(&number(v.abs()));
        }
        if i > 0 {
            o.push_str(&format!("z^-{i}"));
        }
    }
    if o.is_empty() { "0".into() } else { o }
}
fn control(d: &Ink, enable: bool) {
    if enable {
        d.curve(None, &[(0.0, 0.0), (0.25, 0.0), (0.25, 1.0), (0.75, 1.0), (0.75, 0.0), (1.0, 0.0)]);
    } else {
        d.curve(None, &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]);
        d.curve(None, &[(0.3, 0.45), (0.5, 0.7), (0.7, 0.45)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions() {
        assert_eq!(polynomial("[1 2 -3]", "s", "num"), "s²+2s-3");
        assert_eq!(polynomial("[1 0 0 0 0.5]", "s", "num"), "s^4+0.5");
        assert_eq!(polynomial("[1 b]", "s", "den"), "den(s)");
        assert_eq!(polynomial("[-1]", "z", "num"), "-1");
        assert_eq!((number(0.25), number(1234567.0), number(-2.0)), ("0.25".into(), "1.235e6".into(), "-2".into()));
    }
}
