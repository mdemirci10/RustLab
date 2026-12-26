//! Figure model and a renderer that turns figures into backend-independent primitives.
//! The GUI paints the primitives directly; `to_svg` writes them to a file.
use std::collections::BTreeMap;
use std::fmt::Write;

pub type Rgb = [u8; 3];
pub const COLORS: [Rgb; 7] = [[0, 114, 189], [217, 83, 25], [237, 177, 32], [126, 47, 142], [119, 172, 48], [77, 190, 238], [162, 20, 47]];
const INK: Rgb = [38, 38, 38];
const GRID: Rgb = [223, 223, 223];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dash {
    Solid,
    Dashed,
    Dotted,
    DashDot,
    None,
}

#[derive(Clone)]
pub struct Line {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Option<Vec<f64>>,
    pub color: Rgb,
    pub width: f64,
    pub dash: Dash,
    pub marker: Option<char>,
    pub msize: f64,
    pub mfill: Option<Rgb>,
}
#[derive(Clone)]
pub enum Kind {
    Line(Line),
    /// Filled polygons sharing one style.
    Patch { polys: Vec<Vec<(f64, f64)>>, color: Rgb, edge: Option<Rgb>, alpha: f64 },
    /// Independent segments, each with its own colour.
    Segments { segs: Vec<([f64; 4], Rgb)>, width: f64 },
    /// Column-major grids of size ny-by-nx.
    Surface { x: Vec<f64>, y: Vec<f64>, z: Vec<f64>, c: Vec<f64>, ny: usize, nx: usize, fill: bool, edge: bool },
    Image { c: Vec<f64>, rgb: Option<Vec<Rgb>>, ny: usize, nx: usize, x: (f64, f64), y: (f64, f64) },
    Text { x: f64, y: f64, z: f64, s: String, color: Rgb, size: f64 },
    /// Line spanning the axes: vertical when `v`.
    Ref { at: f64, v: bool, color: Rgb, width: f64, dash: Dash, label: String },
}
#[derive(Clone)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone)]
pub struct Axes {
    pub id: u32,
    /// x, y (from the top), width, height as fractions of the figure
    pub pos: [f64; 4],
    pub items: Vec<Item>,
    pub title: String,
    pub labels: [String; 3],
    pub lim: [Option<(f64, f64)>; 3],
    pub log: [bool; 3],
    pub ticks: [Option<Vec<f64>>; 3],
    pub ticklabels: [Option<Vec<String>>; 3],
    /// Axes in days that show dates, with the format or an empty text.
    pub dates: [Option<String>; 3],
    pub clim: Option<(f64, f64)>,
    pub grid: bool,
    pub hold: bool,
    pub legend: Option<(Vec<String>, String)>,
    pub equal: bool,
    pub tight: bool,
    pub ydir_rev: bool,
    pub off: bool,
    pub colorbar: bool,
    pub boxed: bool,
    pub is3d: bool,
    pub view: (f64, f64),
    pub color_idx: usize,
    pub font: f64,
    /// Set for axes placed among controls, or at a given position.
    pub place: Option<crate::controls::Place>,
    /// The position is that of the box, without the labels around it.
    pub inner: bool,
}
impl Axes {
    pub fn new(id: u32, pos: [f64; 4]) -> Self {
        Axes {
            id,
            pos,
            items: vec![],
            title: String::new(),
            labels: Default::default(),
            lim: [None; 3],
            log: [false; 3],
            ticks: Default::default(),
            ticklabels: Default::default(),
            dates: Default::default(),
            clim: None,
            grid: false,
            hold: false,
            legend: None,
            equal: false,
            tight: false,
            ydir_rev: false,
            off: false,
            colorbar: false,
            boxed: true,
            is3d: false,
            view: (-37.5, 30.0),
            color_idx: 0,
            font: 11.0,
            place: None,
            inner: false,
        }
    }
    /// Reset for a new high-level plot unless `hold` is on.
    pub fn prepare(&mut self) {
        if !self.hold {
            *self = Axes { place: self.place.take(), inner: self.inner, ..Axes::new(self.id, self.pos) };
        }
    }
    pub fn next_color(&mut self) -> Rgb {
        let c = COLORS[self.color_idx % 7];
        self.color_idx += 1;
        c
    }
}
#[derive(Clone)]
pub struct Figure {
    pub num: u32,
    pub name: String,
    pub axes: Vec<Axes>,
    pub cur: usize,
    pub colormap: String,
    pub custom_map: Option<Vec<Rgb>>,
    pub sgtitle: String,
    /// Rows, columns and the last tile used by `tiledlayout`.
    pub tiles: Option<(usize, usize, usize)>,
    pub controls: Vec<crate::controls::Control>,
    pub color: Rgb,
    /// Size of the drawing area and place on the screen in pixels.
    pub size: (f64, f64),
    pub at: (f64, f64),
    pub visible: bool,
    /// No toolbar above the drawing area.
    pub bare: bool,
    /// The title does not show the number.
    pub plain: bool,
    /// Made by `uifigure`.
    pub uifigure: bool,
    /// The program decides what closing the window does.
    pub keep: bool,
}
impl Figure {
    pub fn new(num: u32) -> Self {
        Figure { num, name: String::new(), axes: vec![], cur: 0, colormap: "parula".into(), custom_map: None, sgtitle: String::new(), tiles: None, controls: vec![], color: [255; 3], size: (640.0, 480.0), at: (100.0, 100.0), visible: true, bare: false, plain: false, uifigure: false, keep: false }
    }
    pub fn modern(&mut self) {
        (self.uifigure, self.bare, self.plain) = (true, true, true);
        self.color = [240, 240, 240];
    }
    /// Rectangle of axes in a window of the given size, or None while hidden.
    pub fn axes_rect(&self, a: &Axes, w: f64, h: f64) -> Option<[f64; 4]> {
        if a.place.is_some() {
            return self.layout(w, h).get(&a.id).copied();
        }
        let top = if self.sgtitle.is_empty() { 0.0 } else { 28.0 };
        Some([a.pos[0] * w, top + a.pos[1] * (h - top), a.pos[2] * w, a.pos[3] * (h - top)])
    }
}
/// The box of flat axes, with limits as logarithms where the scale is logarithmic.
pub struct Frame {
    /// Left, top, width and height.
    pub rect: [f64; 4],
    pub x: (f64, f64),
    pub y: (f64, f64),
    pub log: [bool; 2],
    rev: bool,
    xt: Vec<f64>,
    yt: Vec<f64>,
    ylab: Vec<String>,
    /// Room for the labels of the y axis.
    tw: f64,
}
impl Frame {
    /// The data at a point of the drawing.
    pub fn data(&self, x: f64, y: f64) -> (f64, f64) {
        let [l, t, w, h] = self.rect;
        let fy = if self.rev { (y - t) / h } else { (t + h - y) / h };
        let back = |v: f64, log: bool| if log { 10f64.powf(v) } else { v };
        (back(self.x.0 + (x - l) / w * (self.x.1 - self.x.0), self.log[0]), back(self.y.0 + fy * (self.y.1 - self.y.0), self.log[1]))
    }
    /// Where data lies in the drawing.
    pub fn at(&self, x: f64, y: f64) -> (f64, f64) {
        let [l, t, w, h] = self.rect;
        let lg = |v: f64, log: bool| if log { v.log10() } else { v };
        let fy = (lg(y, self.log[1]) - self.y.0) / (self.y.1 - self.y.0);
        (l + (lg(x, self.log[0]) - self.x.0) / (self.x.1 - self.x.0) * w, if self.rev { t + fy * h } else { t + h - fy * h })
    }
    pub fn holds(&self, x: f64, y: f64) -> bool {
        let [l, t, w, h] = self.rect;
        x >= l && x <= l + w && y >= t && y <= t + h
    }
}
/// Value of a line at `x`, between its points; none beyond its ends.
pub fn value_at(xs: &[f64], ys: &[f64], x: f64) -> Option<f64> {
    let i = xs.windows(2).position(|w| w[0] <= x && x <= w[1] && w[1] > w[0])?;
    let f = (x - xs[i]) / (xs[i + 1] - xs[i]);
    Some(if f == 0.0 { ys[i] } else if f == 1.0 { ys[i + 1] } else { ys[i] + f * (ys[i + 1] - ys[i]) })
}
/// Measurements of a line between two places: least, greatest, mean and root mean square over x.
pub fn measure(xs: &[f64], ys: &[f64], a: f64, b: f64) -> Option<[f64; 4]> {
    let (a, b) = (a.min(b), a.max(b));
    let mut p: Vec<(f64, f64)> = value_at(xs, ys, a).map(|v| (a, v)).into_iter().collect();
    p.extend(xs.iter().zip(ys).filter(|q| *q.0 > a && *q.0 < b && q.1.is_finite()).map(|q| (*q.0, *q.1)));
    p.extend(value_at(xs, ys, b).map(|v| (b, v)));
    let (first, last) = (p.first()?, p.last()?);
    let span = last.0 - first.0;
    if !(span > 0.0) {
        return None;
    }
    // Straight pieces: the square of one integrates to (u^2 + u v + v^2) / 3.
    let (m, s) = p.windows(2).fold((0.0, 0.0), |(m, s), w| {
        let (h, u, v) = (w[1].0 - w[0].0, w[0].1, w[1].1);
        (m + h * (u + v) / 2.0, s + h * (u * u + u * v + v * v) / 3.0)
    });
    let lo = p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min);
    let hi = p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max);
    Some([lo, hi, m / span, (s / span).sqrt()])
}
#[derive(Clone, Default)]
pub struct Graphics {
    pub figs: BTreeMap<u32, Figure>,
    pub current: u32,
    pub dirty: bool,
    next_id: u32,
    /// A figure was written to a file.
    pub saved: bool,
}
impl Graphics {
    pub fn id(&mut self) -> u32 {
        self.next_id += 1;
        // Offset keeps object handles distinct from figure numbers.
        self.next_id + 1000
    }
    pub fn figure(&mut self, n: Option<u32>) -> &mut Figure {
        let n = n.unwrap_or_else(|| (1..).find(|k| !self.figs.contains_key(k)).unwrap());
        self.current = n;
        self.dirty = true;
        self.figs.entry(n).or_insert_with(|| Figure::new(n))
    }
    pub fn fig(&mut self) -> &mut Figure {
        let n = if self.figs.contains_key(&self.current) { self.current } else { 1 };
        self.figure(Some(n))
    }
    pub fn ax(&mut self) -> &mut Axes {
        if self.fig().axes.is_empty() {
            let id = self.id();
            let f = self.fig();
            f.axes.push(Axes::new(id, [0.0, 0.0, 1.0, 1.0]));
            f.cur = 0;
        }
        let f = self.fig();
        let c = f.cur;
        &mut f.axes[c]
    }
    pub fn add(&mut self, name: &str, kind: Kind) -> u32 {
        let id = self.id();
        self.ax().items.push(Item { id, name: name.into(), kind });
        id
    }
    pub fn item(&mut self, id: u32) -> Option<&mut Item> {
        self.dirty = true;
        self.figs.values_mut().flat_map(|f| f.axes.iter_mut()).flat_map(|a| a.items.iter_mut()).find(|i| i.id == id)
    }
    pub fn axes_by_id(&mut self, id: u32) -> Option<&mut Axes> {
        self.dirty = true;
        self.figs.values_mut().flat_map(|f| f.axes.iter_mut()).find(|a| a.id == id)
    }
}

// ---- colour maps ----

pub fn colormap(name: &str, t: f64) -> Option<Rgb> {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    let lerp = |p: &[[f64; 3]]| {
        let s = t * (p.len() - 1) as f64;
        let i = (s as usize).min(p.len() - 2);
        let f = s - i as f64;
        [0, 1, 2].map(|k| ((p[i][k] + (p[i + 1][k] - p[i][k]) * f) * 255.0).round() as u8)
    };
    let bump = |c: f64| (1.5 - (4.0 * t - c).abs()).clamp(0.0, 1.0);
    let b = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(match name {
        "parula" | "default" => lerp(&[
            [0.242, 0.150, 0.660],
            [0.281, 0.323, 0.958],
            [0.179, 0.529, 0.985],
            [0.108, 0.667, 0.859],
            [0.198, 0.761, 0.660],
            [0.504, 0.799, 0.349],
            [0.859, 0.741, 0.178],
            [0.994, 0.784, 0.213],
            [0.977, 0.984, 0.081],
        ]),
        "jet" | "turbo" => [b(bump(3.0)), b(bump(2.0)), b(bump(1.0))],
        "gray" | "grey" => [b(t); 3],
        "hot" => [b(t * 8.0 / 3.0), b(t * 8.0 / 3.0 - 1.0), b(t * 4.0 - 3.0)],
        "cool" => [b(t), b(1.0 - t), 255],
        "spring" => [255, b(t), b(1.0 - t)],
        "summer" => [b(t), b(0.5 + t / 2.0), b(0.4)],
        "autumn" => [255, b(t), 0],
        "winter" => [0, b(t), b(1.0 - t / 2.0)],
        "copper" => [b(t * 1.25), b(t * 0.7812), b(t * 0.4975)],
        "bone" => lerp(&[[0.0, 0.0, 0.0], [0.32, 0.32, 0.45], [0.65, 0.78, 0.78], [1.0, 1.0, 1.0]]),
        "hsv" => lerp(&[[1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, 0.0]]),
        _ => return None,
    })
}
impl Figure {
    fn map(&self, t: f64) -> Rgb {
        if let Some(m) = &self.custom_map {
            if !m.is_empty() {
                let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
                return m[((t * m.len() as f64) as usize).min(m.len() - 1)];
            }
        }
        colormap(&self.colormap, t).unwrap_or([0, 0, 0])
    }
}

// ---- primitives ----

#[derive(Clone, Debug)]
pub enum Prim {
    Line { pts: Vec<(f64, f64)>, color: Rgb, width: f64, dash: Dash },
    Poly { pts: Vec<(f64, f64)>, fill: Option<(Rgb, f64)>, stroke: Option<(Rgb, f64)> },
    /// `h`: -1 left, 0 centre, 1 right; `v`: -1 top, 0 middle, 1 bottom
    Text { x: f64, y: f64, s: String, size: f64, color: Rgb, h: i8, v: i8, vertical: bool, bold: bool },
    Image { x: f64, y: f64, w: f64, h: f64, nx: usize, ny: usize, rgb: Vec<Rgb> },
}

pub fn nice_step(span: f64, n: f64) -> f64 {
    let raw = span / n;
    let p = 10f64.powf(raw.log10().floor());
    let f = raw / p;
    p * if f <= 1.0 + 1e-9 { 1.0 } else if f <= 2.0 + 1e-9 { 2.0 } else if f <= 5.0 + 1e-9 { 5.0 } else { 10.0 }
}
/// Limits widened to tick marks, and the ticks themselves.
fn auto_axis(lo: f64, hi: f64, n: f64, fixed: bool, log: bool) -> ((f64, f64), Vec<f64>) {
    if log {
        // Working in log10 units.
        let (a, b) = if fixed { (lo, hi) } else { ((lo + 1e-9).floor(), (hi - 1e-9).ceil()) };
        let b = if b <= a { a + 1.0 } else { b };
        let step = ((b - a) / n).ceil().max(1.0);
        let mut t = vec![];
        let mut x = a.ceil();
        while x <= b + 1e-9 {
            t.push(x);
            x += step;
        }
        return ((a, b), t);
    }
    let (mut lo, mut hi) = (lo, hi);
    if hi <= lo {
        let d = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
        lo -= d;
        hi += d;
    }
    let s = nice_step(hi - lo, n);
    if !fixed {
        lo = (lo / s + 1e-9).floor() * s;
        hi = (hi / s - 1e-9).ceil() * s;
    }
    let mut t = vec![];
    let mut k = (lo / s - 1e-9).ceil();
    while k * s <= hi + s * 1e-9 {
        t.push(k * s + 0.0);
        k += 1.0;
    }
    ((lo, hi), t)
}
fn tick_text(v: f64, all: &[f64]) -> String {
    let m = all.iter().fold(0.0f64, |m, x| m.max(x.abs()));
    if v.abs() < m * 1e-12 {
        return "0".into();
    }
    crate::format::g((v / m * 1e10).round() / 1e10 * m, 5)
}
/// Subset of TeX markup used in labels.
pub fn tex(s: &str) -> String {
    if !s.contains(['\\', '^', '_']) {
        return s.into();
    }
    let mut o = s.to_string();
    for (a, b) in [
        ("\\alpha", "α"), ("\\beta", "β"), ("\\gamma", "γ"), ("\\delta", "δ"), ("\\epsilon", "ε"), ("\\zeta", "ζ"), ("\\theta", "θ"), ("\\lambda", "λ"), ("\\mu", "μ"), ("\\nu", "ν"), ("\\xi", "ξ"), ("\\pi", "π"), ("\\rho", "ρ"), ("\\sigma", "σ"),
        ("\\tau", "τ"), ("\\phi", "φ"), ("\\chi", "χ"), ("\\psi", "ψ"), ("\\omega", "ω"), ("\\Omega", "Ω"), ("\\Delta", "Δ"), ("\\Sigma", "Σ"), ("\\Phi", "Φ"), ("\\Gamma", "Γ"), ("\\eta", "η"), ("\\infty", "∞"), ("\\circ", "°"), ("\\pm", "±"),
        ("\\times", "×"), ("\\cdot", "·"), ("\\leq", "≤"), ("\\geq", "≥"), ("\\rightarrow", "→"), ("\\leftarrow", "←"), ("\\bf", ""), ("\\it", ""), ("\\rm", ""),
    ] {
        o = o.replace(a, b);
    }
    let sup = |c: char| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(c.to_digit(10)? as usize).or(None);
    let sub = |c: char| "₀₁₂₃₄₅₆₇₈₉".chars().nth(c.to_digit(10)? as usize);
    let c: Vec<char> = o.chars().collect();
    let mut r = String::new();
    let mut i = 0;
    while i < c.len() {
        if (c[i] == '^' || c[i] == '_') && i + 1 < c.len() {
            let up = c[i] == '^';
            let mut depth = 0;
            let len = if c[i + 1] == '{' {
                // Up to the matching brace.
                c[i + 1..].iter().take_while(|x| { depth += (**x == '{') as i32 - (**x == '}') as i32; depth > 0 }).count() - 1
            } else {
                1
            };
            let braced = c[i + 1] == '{';
            let body = &c[i + 1 + braced as usize..][..len];
            i += 1 + len + 2 * braced as usize;
            let m: Option<String> = body.iter().map(|x| match (up, *x) {
                (true, '-') => Some('⁻'),
                (true, '+') => Some('⁺'),
                (true, 'n') => Some('ⁿ'),
                (true, 'i') => Some('ⁱ'),
                (true, '°') => Some('°'),
                (false, '-') => Some('₋'),
                (true, x) => sup(x),
                (false, x) => sub(x),
            }).collect();
            match m {
                Some(m) => r.push_str(&m),
                // No raised or lowered form exists: keep it readable instead.
                None => {
                    r.push(if up { '^' } else { '_' });
                    let t = tex(&body.iter().collect::<String>());
                    r.push_str(&if len > 1 { format!("({t})") } else { t });
                }
            }
        } else {
            r.push(c[i]);
            i += 1;
        }
    }
    r
}

type Pt = (f64, f64);
fn clip_seg(a: Pt, b: Pt, r: [f64; 4]) -> Option<(Pt, Pt)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - r[0]), (dx, r[2] - a.0), (-dy, a.1 - r[1]), (dy, r[3] - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let t = q / p;
            if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) }
        }
    }
    (t0 <= t1).then(|| ((a.0 + t0 * dx, a.1 + t0 * dy), (a.0 + t1 * dx, a.1 + t1 * dy)))
}
fn clip_poly(p: &[Pt], r: [f64; 4]) -> Vec<Pt> {
    let mut v = p.to_vec();
    for side in 0..4 {
        let ins = |q: Pt| match side { 0 => q.0 >= r[0], 1 => q.0 <= r[2], 2 => q.1 >= r[1], _ => q.1 <= r[3] };
        let cut = |a: Pt, b: Pt| {
            let t = match side { 0 => (r[0] - a.0) / (b.0 - a.0), 1 => (r[2] - a.0) / (b.0 - a.0), 2 => (r[1] - a.1) / (b.1 - a.1), _ => (r[3] - a.1) / (b.1 - a.1) };
            (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1))
        };
        let mut o = vec![];
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            if ins(a) {
                o.push(a);
            }
            if ins(a) != ins(b) {
                o.push(cut(a, b));
            }
        }
        v = o;
    }
    v
}
fn marker(out: &mut Vec<Prim>, m: char, p: Pt, size: f64, color: Rgb, fill: Option<Rgb>) {
    let r = size / 2.0;
    let poly = |pts: Vec<Pt>, out: &mut Vec<Prim>, f: Option<Rgb>| out.push(Prim::Poly { pts, fill: f.map(|c| (c, 1.0)), stroke: Some((color, 1.0)) });
    let ring = |n: usize, r: f64, a0: f64| -> Vec<Pt> { (0..n).map(|k| { let a = a0 + k as f64 * std::f64::consts::TAU / n as f64; (p.0 + r * a.cos(), p.1 + r * a.sin()) }).collect() };
    let mut seg = |a: Pt, b: Pt| out.push(Prim::Line { pts: vec![(p.0 + a.0 * r, p.1 + a.1 * r), (p.0 + b.0 * r, p.1 + b.1 * r)], color, width: 1.2, dash: Dash::Solid });
    use std::f64::consts::FRAC_PI_2 as Q;
    match m {
        '.' => poly(ring(10, (r * 0.6).max(1.5), 0.0), out, Some(color)),
        'o' => poly(ring(18, r, 0.0), out, fill),
        's' => poly(vec![(p.0 - r, p.1 - r), (p.0 + r, p.1 - r), (p.0 + r, p.1 + r), (p.0 - r, p.1 + r)], out, fill),
        'd' => poly(ring(4, r * 1.2, 0.0), out, fill),
        '^' => poly(ring(3, r * 1.2, -Q), out, fill),
        'v' => poly(ring(3, r * 1.2, Q), out, fill),
        '>' => poly(ring(3, r * 1.2, 0.0), out, fill),
        '<' => poly(ring(3, r * 1.2, 2.0 * Q), out, fill),
        'p' | 'h' => {
            let n = if m == 'p' { 5 } else { 6 };
            let (a, b) = (ring(n, r * 1.3, -Q), ring(n, r * 0.55, -Q + std::f64::consts::PI / n as f64));
            poly(a.into_iter().zip(b).flat_map(|(x, y)| [x, y]).collect(), out, fill)
        }
        'x' => {
            seg((-0.8, -0.8), (0.8, 0.8));
            seg((-0.8, 0.8), (0.8, -0.8));
        }
        '*' => {
            seg((-1.0, 0.0), (1.0, 0.0));
            seg((0.0, -1.0), (0.0, 1.0));
            seg((-0.7, -0.7), (0.7, 0.7));
            seg((-0.7, 0.7), (0.7, -0.7));
        }
        _ => {
            seg((-1.0, 0.0), (1.0, 0.0));
            seg((0.0, -1.0), (0.0, 1.0));
        }
    }
}
fn text(x: f64, y: f64, s: impl Into<String>, size: f64, h: i8, v: i8) -> Prim {
    Prim::Text { x, y, s: s.into(), size, color: INK, h, v, vertical: false, bold: false }
}

struct Range1 {
    lo: f64,
    hi: f64,
}
impl Range1 {
    fn new() -> Self {
        Range1 { lo: f64::INFINITY, hi: f64::NEG_INFINITY }
    }
    fn add(&mut self, v: f64, log: bool) {
        let v = if log { if v > 0.0 { v.log10() } else { return } } else { v };
        if v.is_finite() {
            self.lo = self.lo.min(v);
            self.hi = self.hi.max(v);
        }
    }
}

/// Data bounds along x, y, z (already in log10 for log axes).
fn bounds(a: &Axes) -> [Option<(f64, f64)>; 3] {
    let mut r = [Range1::new(), Range1::new(), Range1::new()];
    for it in &a.items {
        let mut add = |k: usize, v: f64| r[k].add(v, a.log[k]);
        match &it.kind {
            Kind::Line(l) => {
                l.x.iter().for_each(|v| add(0, *v));
                l.y.iter().for_each(|v| add(1, *v));
                l.z.iter().flatten().for_each(|v| add(2, *v));
            }
            Kind::Patch { polys, .. } => polys.iter().flatten().for_each(|p| {
                add(0, p.0);
                add(1, p.1);
            }),
            Kind::Segments { segs, .. } => segs.iter().for_each(|(s, _)| {
                add(0, s[0]);
                add(1, s[1]);
                add(0, s[2]);
                add(1, s[3]);
            }),
            Kind::Surface { x, y, z, .. } => {
                x.iter().for_each(|v| add(0, *v));
                y.iter().for_each(|v| add(1, *v));
                z.iter().for_each(|v| add(2, *v));
            }
            Kind::Image { x, y, nx, ny, .. } => {
                let hx = if *nx > 1 { (x.1 - x.0) / (*nx - 1) as f64 / 2.0 } else { 0.5 };
                let hy = if *ny > 1 { (y.1 - y.0) / (*ny - 1) as f64 / 2.0 } else { 0.5 };
                add(0, x.0 - hx);
                add(0, x.1 + hx);
                add(1, y.0 - hy);
                add(1, y.1 + hy);
            }
            Kind::Text { .. } => {}
            Kind::Ref { at, v, .. } => add(!*v as usize, *at),
        }
    }
    r.map(|r| (r.lo <= r.hi).then_some((r.lo, r.hi)))
}

/// Current axis limits in data units, as returned by xlim/ylim/zlim.
pub fn limits(a: &Axes) -> [(f64, f64); 3] {
    let b = bounds(a);
    [0, 1, 2].map(|k| {
        let ((lo, hi), _) = axis_of(a, k, b[k], if k == 0 { 10.0 } else { 8.0 });
        if a.log[k] { (10f64.powf(lo), 10f64.powf(hi)) } else { (lo, hi) }
    })
}
fn axis_of(a: &Axes, k: usize, b: Option<(f64, f64)>, n: f64) -> ((f64, f64), Vec<f64>) {
    let f = |v: f64| if a.log[k] { v.max(1e-300).log10() } else { v };
    let has_img = k < 2 && a.items.iter().any(|i| matches!(i.kind, Kind::Image { .. }));
    let (l, t) = match (a.lim[k], b) {
        (Some((lo, hi)), d) => {
            // Infinite limits fall back to the data.
            let d = d.unwrap_or((0.0, 1.0));
            let lo = if lo.is_finite() { f(lo) } else { d.0 };
            let hi = if hi.is_finite() { f(hi) } else { d.1 };
            auto_axis(lo, hi, n, true, a.log[k])
        }
        (None, Some((lo, hi))) => auto_axis(lo, hi, n, a.tight || has_img || a.dates[k].is_some(), a.log[k]),
        (None, None) => auto_axis(0.0, 1.0, n, true, a.log[k]),
    };
    match &a.ticks[k] {
        Some(v) => (l, v.iter().map(|x| f(*x)).filter(|x| *x >= l.0 - 1e-9 && *x <= l.1 + 1e-9).collect()),
        None if a.dates[k].is_some() => (l, crate::builtins::dates::date_ticks(l.0, l.1, n)),
        None => (l, t),
    }
}
fn tick_labels(a: &Axes, k: usize, t: &[f64]) -> Vec<String> {
    if let Some(l) = &a.ticklabels[k] {
        return (0..t.len()).map(|i| if l.is_empty() { String::new() } else { tex(&l[i % l.len()]) }).collect();
    }
    if a.log[k] {
        return t.iter().map(|v| tex(&format!("10^{{{}}}", crate::format::g(*v, 3)))).collect();
    }
    if let Some(f) = &a.dates[k] {
        return crate::builtins::dates::date_labels(t, f);
    }
    t.iter().map(|v| tick_text(*v, t)).collect()
}

impl Figure {
    pub fn render(&self, w: f64, h: f64) -> Vec<Prim> {
        let mut o = vec![Prim::Poly { pts: vec![(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], fill: Some((self.color, 1.0)), stroke: None }];
        let top = if self.sgtitle.is_empty() { 0.0 } else { 28.0 };
        if top > 0.0 {
            o.push(Prim::Text { x: w / 2.0, y: 8.0, s: tex(&self.sgtitle), size: 15.0, color: INK, h: 0, v: -1, vertical: false, bold: true });
        }
        for a in &self.axes {
            let Some(r) = self.axes_rect(a, w, h) else { continue };
            if a.is3d { self.draw3(a, r, &mut o) } else { self.draw2(a, r, &mut o) }
        }
        o
    }
    fn clim(&self, a: &Axes) -> (f64, f64) {
        if let Some(c) = a.clim {
            return c;
        }
        let mut r = Range1::new();
        for i in &a.items {
            if let Kind::Surface { c, .. } | Kind::Image { c, rgb: None, .. } = &i.kind {
                c.iter().for_each(|v| r.add(*v, false));
            }
        }
        if r.lo < r.hi { (r.lo, r.hi) } else if r.lo == r.hi { (r.lo - 0.5, r.hi + 0.5) } else { (0.0, 1.0) }
    }
    fn draw_colorbar(&self, a: &Axes, x: f64, y: f64, h: f64, o: &mut Vec<Prim>) {
        let n = 64;
        let rgb = (0..n).map(|i| self.map(1.0 - (i as f64 + 0.5) / n as f64)).collect();
        o.push(Prim::Image { x, y, w: 14.0, h, nx: 1, ny: n, rgb });
        o.push(Prim::Poly { pts: vec![(x, y), (x + 14.0, y), (x + 14.0, y + h), (x, y + h)], fill: None, stroke: Some((INK, 0.8)) });
        let c = self.clim(a);
        let (_, t) = auto_axis(c.0, c.1, 8.0, true, false);
        for v in &t {
            let py = y + h - (v - c.0) / (c.1 - c.0) * h;
            o.push(Prim::Line { pts: vec![(x + 10.0, py), (x + 14.0, py)], color: INK, width: 0.8, dash: Dash::Solid });
            o.push(text(x + 18.0, py, tick_text(*v, &t), a.font, -1, 0));
        }
    }

    /// Where the box of flat axes lies in a drawing of the given size, and what it spans.
    pub fn frame(&self, a: &Axes, w: f64, h: f64) -> Option<Frame> {
        self.axes_rect(a, w, h).filter(|_| !a.is3d).map(|r| self.frame_in(a, r))
    }
    fn frame_in(&self, a: &Axes, r: [f64; 4]) -> Frame {
        let fs = a.font;
        let b = bounds(a);
        let (mt, mb) = if a.inner { (0.0, 0.0) } else { (if a.title.is_empty() { 14.0 } else { fs + 21.0 }, fs * 1.6 + if a.labels[0].is_empty() { 10.0 } else { fs * 1.6 + 10.0 }) };
        let ph = (r[3] - mt - mb).max(10.0);
        let (mut yl, yt) = axis_of(a, 1, b[1], (ph / 38.0).clamp(2.0, 10.0));
        let ylab = tick_labels(a, 1, &yt);
        let tw = ylab.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f64 * fs * 0.6;
        let ml = if a.inner { 0.0 } else { tw + 14.0 + if a.labels[1].is_empty() { 8.0 } else { fs * 1.6 + 6.0 } };
        let mr = if a.colorbar { 70.0 } else if a.inner { 0.0 } else { 20.0 };
        let pw = (r[2] - ml - mr).max(10.0);
        let (mut xl, xt) = axis_of(a, 0, b[0], (pw / 40.0).clamp(2.0, 10.0));
        let (mut px, mut py, mut pw, mut ph) = (r[0] + ml, r[1] + mt, pw, ph);
        if a.equal && !a.log[0] && !a.log[1] {
            let (sx, sy) = ((xl.1 - xl.0) / pw, (yl.1 - yl.0) / ph);
            if a.items.iter().any(|i| matches!(i.kind, Kind::Image { .. })) || a.tight {
                // Shrink the box around images.
                if sx > sy {
                    let n = (yl.1 - yl.0) / sx;
                    py += (ph - n) / 2.0;
                    ph = n;
                } else {
                    let n = (xl.1 - xl.0) / sy;
                    px += (pw - n) / 2.0;
                    pw = n;
                }
            } else if sx > sy {
                let (c, d) = ((yl.0 + yl.1) / 2.0, sx * ph / 2.0);
                yl = (c - d, c + d);
            } else {
                let (c, d) = ((xl.0 + xl.1) / 2.0, sy * pw / 2.0);
                xl = (c - d, c + d);
            }
        }
        let (xt, yt, ylab) = if a.equal {
            let xt = if a.ticks[0].is_some() { xt } else { auto_axis(xl.0, xl.1, (pw / 40.0).clamp(2.0, 10.0), true, false).1 };
            let yt = if a.ticks[1].is_some() { yt } else { auto_axis(yl.0, yl.1, (ph / 38.0).clamp(2.0, 10.0), true, false).1 };
            let l = tick_labels(a, 1, &yt);
            (xt, yt, l)
        } else {
            (xt, yt, ylab)
        };
        Frame { rect: [px, py, pw, ph], x: xl, y: yl, log: [a.log[0], a.log[1]], rev: a.ydir_rev, xt, yt, ylab, tw }
    }
    fn draw2(&self, a: &Axes, r: [f64; 4], o: &mut Vec<Prim>) {
        let fs = a.font;
        let Frame { rect: [px, py, pw, ph], x: xl, y: yl, xt, yt, ylab, tw, .. } = self.frame_in(a, r);
        if self.color != [255; 3] && !a.off {
            o.push(Prim::Poly { pts: vec![(px, py), (px + pw, py), (px + pw, py + ph), (px, py + ph)], fill: Some(([255; 3], 1.0)), stroke: None });
        }
        let raw = |u: f64, v: f64| {
            let fy = (v - yl.0) / (yl.1 - yl.0);
            (px + (u - xl.0) / (xl.1 - xl.0) * pw, if a.ydir_rev { py + fy * ph } else { py + ph - fy * ph })
        };
        let lg = |v: f64, k: usize| if a.log[k] { if v > 0.0 { v.log10() } else { f64::NAN } } else { v };
        let m = |x: f64, y: f64| raw(lg(x, 0), lg(y, 1));
        let clip = [px, py, px + pw, py + ph];
        if a.grid && !a.off {
            for (k, t) in [(0, &xt), (1, &yt)] {
                for v in t {
                    let (p, q) = if k == 0 { (raw(*v, yl.0), raw(*v, yl.1)) } else { (raw(xl.0, *v), raw(xl.1, *v)) };
                    o.push(Prim::Line { pts: vec![p, q], color: GRID, width: 0.8, dash: Dash::Solid });
                }
                if a.log[k] {
                    let l = if k == 0 { xl } else { yl };
                    let mut d = l.0.floor();
                    while d < l.1 {
                        for j in 2..10 {
                            let v = d + (j as f64).log10();
                            if v > l.0 && v < l.1 {
                                let (p, q) = if k == 0 { (raw(v, yl.0), raw(v, yl.1)) } else { (raw(xl.0, v), raw(xl.1, v)) };
                                o.push(Prim::Line { pts: vec![p, q], color: [238, 238, 238], width: 0.6, dash: Dash::Solid });
                            }
                        }
                        d += 1.0;
                    }
                }
            }
        }
        for it in &a.items {
            match &it.kind {
                Kind::Line(l) => {
                    let pts: Vec<Pt> = l.x.iter().zip(&l.y).map(|(x, y)| m(*x, *y)).collect();
                    if l.dash != Dash::None {
                        let mut run: Vec<Pt> = vec![];
                        let flush = |run: &mut Vec<Pt>, o: &mut Vec<Prim>| {
                            if run.len() > 1 {
                                o.push(Prim::Line { pts: std::mem::take(run), color: l.color, width: l.width, dash: l.dash });
                            }
                            run.clear();
                        };
                        for w in pts.windows(2) {
                            let fin = w.iter().all(|p| p.0.is_finite() && p.1.is_finite());
                            match if fin { clip_seg(w[0], w[1], clip) } else { None } {
                                Some((p, q)) => {
                                    if run.last() != Some(&p) {
                                        flush(&mut run, o);
                                        run.push(p);
                                    }
                                    run.push(q);
                                }
                                None => flush(&mut run, o),
                            }
                        }
                        flush(&mut run, o);
                    }
                    if let Some(mk) = l.marker {
                        for p in &pts {
                            if p.0 >= clip[0] - 0.5 && p.0 <= clip[2] + 0.5 && p.1 >= clip[1] - 0.5 && p.1 <= clip[3] + 0.5 {
                                marker(o, mk, *p, l.msize, l.color, l.mfill);
                            }
                        }
                    }
                }
                Kind::Patch { polys, color, edge, alpha } => {
                    for p in polys {
                        // Zero is off-scale on a log axis; pin it to the lower limit.
                        let q: Vec<Pt> = p.iter().map(|(x, y)| raw(if a.log[0] && *x <= 0.0 { xl.0 } else { lg(*x, 0) }, if a.log[1] && *y <= 0.0 { yl.0 } else { lg(*y, 1) })).collect();
                        let q = clip_poly(&q, clip);
                        if q.len() > 2 {
                            o.push(Prim::Poly { pts: q, fill: Some((*color, *alpha)), stroke: edge.map(|c| (c, 0.7)) });
                        }
                    }
                }
                Kind::Segments { segs, width } => {
                    for (s, c) in segs {
                        if let Some((p, q)) = clip_seg(m(s[0], s[1]), m(s[2], s[3]), clip) {
                            o.push(Prim::Line { pts: vec![p, q], color: *c, width: *width, dash: Dash::Solid });
                        }
                    }
                }
                Kind::Surface { x, y, c, ny, nx, edge, .. } => {
                    let cl = self.clim(a);
                    for j in 0..nx.saturating_sub(1) {
                        for i in 0..ny.saturating_sub(1) {
                            let id = [i + j * ny, i + 1 + j * ny, i + 1 + (j + 1) * ny, i + (j + 1) * ny];
                            let q = clip_poly(&id.map(|k| m(x[k], y[k])), clip);
                            let col = self.map((c[id[0]] - cl.0) / (cl.1 - cl.0));
                            o.push(Prim::Poly { pts: q, fill: Some((col, 1.0)), stroke: Some(if *edge { (INK, 0.4) } else { (col, 0.6) }) });
                        }
                    }
                }
                Kind::Image { c, rgb, ny, nx, x, y } => {
                    let hx = if *nx > 1 { (x.1 - x.0) / (*nx - 1) as f64 / 2.0 } else { 0.5 };
                    let hy = if *ny > 1 { (y.1 - y.0) / (*ny - 1) as f64 / 2.0 } else { 0.5 };
                    // Only the visible cells are emitted so zoomed images stay inside the axes.
                    let vis = |n: usize, lo: f64, h: f64, l: (f64, f64)| {
                        let s = ((l.0 - (lo - h)) / (2.0 * h)).round().clamp(0.0, n as f64) as usize;
                        let e = ((l.1 - (lo - h)) / (2.0 * h)).round().clamp(0.0, n as f64) as usize;
                        (s, e)
                    };
                    let (c0, c1) = vis(*nx, x.0, hx, xl);
                    let (r0, r1) = vis(*ny, y.0, hy, yl);
                    if c1 <= c0 || r1 <= r0 {
                        continue;
                    }
                    let p = raw(x.0 - hx + 2.0 * hx * c0 as f64, y.0 - hy + 2.0 * hy * r0 as f64);
                    let q = raw(x.0 - hx + 2.0 * hx * c1 as f64, y.0 - hy + 2.0 * hy * r1 as f64);
                    let cl = self.clim(a);
                    let mut buf = Vec::with_capacity((c1 - c0) * (r1 - r0));
                    for i in 0..r1 - r0 {
                        let i = if q.1 > p.1 { r0 + i } else { r1 - 1 - i };
                        for j in c0..c1 {
                            buf.push(match rgb {
                                Some(v) => v[i + j * ny],
                                None => self.map((c[i + j * ny] - cl.0) / (cl.1 - cl.0)),
                            });
                        }
                    }
                    o.push(Prim::Image { x: p.0.min(q.0), y: p.1.min(q.1), w: (q.0 - p.0).abs(), h: (q.1 - p.1).abs(), nx: c1 - c0, ny: r1 - r0, rgb: buf });
                }
                Kind::Text { x, y, s, color, size, .. } => {
                    let p = m(*x, *y);
                    o.push(Prim::Text { x: p.0, y: p.1, s: tex(s), size: *size, color: *color, h: -1, v: 0, vertical: false, bold: false });
                }
                Kind::Ref { at, v, color, width, dash, label } => {
                    let u = lg(*at, !*v as usize);
                    let (p, q) = if *v { (raw(u, yl.0), raw(u, yl.1)) } else { (raw(xl.0, u), raw(xl.1, u)) };
                    if let Some((p, q)) = clip_seg(p, q, clip) {
                        o.push(Prim::Line { pts: vec![p, q], color: *color, width: *width, dash: *dash });
                        if !label.is_empty() {
                            let (x, y, h, w) = if *v { (q.0 + 4.0, py + 4.0, -1, -1) } else { (px + pw - 4.0, q.1 - 3.0, 1, 1) };
                            o.push(text(x, y, tex(label), fs, h, w));
                        }
                    }
                }
            }
        }
        if !a.off {
            let c = [(px, py), (px + pw, py), (px + pw, py + ph), (px, py + ph)];
            if a.boxed {
                o.push(Prim::Poly { pts: c.to_vec(), fill: None, stroke: Some((INK, 0.9)) });
            } else {
                o.push(Prim::Line { pts: vec![c[0], c[3], c[2]], color: INK, width: 0.9, dash: Dash::Solid });
            }
            for (v, l) in xt.iter().zip(tick_labels(a, 0, &xt)) {
                let x = raw(*v, 0.0).0;
                o.push(Prim::Line { pts: vec![(x, py + ph), (x, py + ph - 5.0)], color: INK, width: 0.9, dash: Dash::Solid });
                o.push(text(x, py + ph + 5.0, l, fs, 0, -1));
            }
            for (v, l) in yt.iter().zip(&ylab) {
                let y = raw(0.0, *v).1;
                o.push(Prim::Line { pts: vec![(px, y), (px + 5.0, y)], color: INK, width: 0.9, dash: Dash::Solid });
                o.push(text(px - 6.0, y, l.clone(), fs, 1, 0));
            }
            o.push(text(px + pw / 2.0, py + ph + fs * 1.6 + 5.0, tex(&a.labels[0]), fs + 1.0, 0, -1));
            o.push(Prim::Text { x: px - tw - 14.0, y: py + ph / 2.0, s: tex(&a.labels[1]), size: fs + 1.0, color: INK, h: 0, v: 1, vertical: true, bold: false });
        }
        o.push(Prim::Text { x: px + pw / 2.0, y: py - 6.0, s: tex(&a.title), size: fs + 2.0, color: INK, h: 0, v: 1, vertical: false, bold: true });
        if a.colorbar {
            self.draw_colorbar(a, px + pw + 14.0, py, ph, o);
        }
        self.draw_legend(a, clip, o);
    }

    fn draw_legend(&self, a: &Axes, c: [f64; 4], o: &mut Vec<Prim>) {
        let Some((names, loc)) = &a.legend else { return };
        let fs = a.font;
        let its: Vec<(&Item, String)> = a
            .items
            .iter()
            .filter(|i| !matches!(i.kind, Kind::Text { .. }) && !(names.is_empty() && i.name.is_empty() && matches!(i.kind, Kind::Ref { .. })))
            .enumerate()
            .filter_map(|(k, i)| match names.get(k) {
                Some(n) => Some((i, n.clone())),
                None if !names.is_empty() => None,
                None if i.name.is_empty() => Some((i, format!("data{}", k + 1))),
                None => Some((i, i.name.clone())),
            })
            .collect();
        if its.is_empty() {
            return;
        }
        let w = 44.0 + its.iter().map(|i| tex(&i.1).chars().count()).max().unwrap() as f64 * fs * 0.56;
        let h = its.len() as f64 * (fs + 5.0) + 6.0;
        let l = loc.to_lowercase();
        let x = if l.contains("west") { c[0] + 8.0 } else if l.contains("east") || l == "best" { c[2] - w - 8.0 } else { (c[0] + c[2] - w) / 2.0 };
        let y = if l.contains("south") { c[3] - h - 8.0 } else if l.contains("north") || l == "best" { c[1] + 8.0 } else { (c[1] + c[3] - h) / 2.0 };
        o.push(Prim::Poly { pts: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h)], fill: Some(([255, 255, 255], 0.92)), stroke: Some((INK, 0.7)) });
        for (k, (it, n)) in its.iter().enumerate() {
            let cy = y + 3.0 + (k as f64 + 0.5) * (fs + 5.0);
            let mut seg = |color: Rgb, width: f64, dash: Dash| o.push(Prim::Line { pts: vec![(x + 6.0, cy), (x + 34.0, cy)], color, width, dash });
            match &it.kind {
                Kind::Line(l) => {
                    if l.dash != Dash::None {
                        seg(l.color, l.width, l.dash);
                    }
                    if let Some(m) = l.marker {
                        marker(o, m, (x + 20.0, cy), l.msize.min(8.0), l.color, l.mfill);
                    }
                }
                Kind::Patch { color, alpha, .. } => o.push(Prim::Poly { pts: vec![(x + 10.0, cy - 4.0), (x + 30.0, cy - 4.0), (x + 30.0, cy + 4.0), (x + 10.0, cy + 4.0)], fill: Some((*color, *alpha)), stroke: Some((INK, 0.6)) }),
                Kind::Segments { segs, width } => seg(segs.first().map_or(INK, |s| s.1), *width, Dash::Solid),
                Kind::Ref { color, width, dash, .. } => seg(*color, *width, *dash),
                _ => seg(self.map(0.5), 4.0, Dash::Solid),
            }
            o.push(text(x + 40.0, cy, tex(n), fs, -1, 0));
        }
    }

    fn draw3(&self, a: &Axes, r: [f64; 4], o: &mut Vec<Prim>) {
        let fs = a.font;
        let b = bounds(a);
        let ax: Vec<_> = (0..3).map(|k| axis_of(a, k, b[k], 5.0)).collect();
        let lim: Vec<(f64, f64)> = ax.iter().map(|x| x.0).collect();
        let (az, el) = (a.view.0.to_radians(), a.view.1.to_radians());
        let (ca, sa, ce, se) = (az.cos(), az.sin(), el.cos(), el.sin());
        // Axis scaling: data-equal, or a box slightly flatter than a cube.
        let ext: Vec<f64> = if a.equal {
            let m = lim.iter().map(|l| l.1 - l.0).fold(0.0, f64::max);
            lim.iter().map(|l| (l.1 - l.0) / m).collect()
        } else {
            vec![1.0, 1.0, 0.8]
        };
        let proj = |p: [f64; 3]| {
            let u: Vec<f64> = (0..3).map(|k| ((p[k] - lim[k].0) / (lim[k].1 - lim[k].0) - 0.5) * ext[k]).collect();
            (ca * u[0] + sa * u[1], -se * sa * u[0] + se * ca * u[1] + ce * u[2], ce * sa * u[0] - ce * ca * u[1] + se * u[2])
        };
        let corner = |i: usize| [0, 1, 2].map(|k| if i >> k & 1 == 1 { lim[k].1 } else { lim[k].0 });
        let cs: Vec<_> = (0..8).map(|i| proj(corner(i))).collect();
        let f = |g: fn(f64, f64) -> f64, s: f64, k: usize| cs.iter().map(|c| if k == 0 { c.0 } else { c.1 }).fold(s, g);
        let (x0, x1, y0, y1) = (f(f64::min, 9e9, 0), f(f64::max, -9e9, 0), f(f64::min, 9e9, 1), f(f64::max, -9e9, 1));
        let mr = if a.colorbar { 75.0 } else { 0.0 };
        let (bx, by, bw, bh) = if a.inner { (r[0], r[1], (r[2] - mr).max(10.0), r[3].max(10.0)) } else { (r[0] + 55.0, r[1] + 34.0, (r[2] - 90.0 - mr).max(10.0), (r[3] - 34.0 - 55.0).max(10.0)) };
        let s = (bw / (x1 - x0)).min(bh / (y1 - y0));
        let (ox, oy) = (bx + (bw - s * (x1 - x0)) / 2.0, by + (bh - s * (y1 - y0)) / 2.0);
        let scr = |q: (f64, f64, f64)| (ox + (q.0 - x0) * s, oy + (y1 - q.1) * s);
        let lg = |v: f64, k: usize| if a.log[k] { v.max(1e-300).log10() } else { v };
        let pt = |x: f64, y: f64, z: f64| proj([lg(x, 0), lg(y, 1), lg(z, 2)]);
        // For each axis, the face further from the viewer carries the grid.
        let far = |k: usize| {
            let (mut p, mut q) = (corner(0), corner(0));
            p[k] = lim[k].0;
            q[k] = lim[k].1;
            if proj(p).2 <= proj(q).2 { lim[k].0 } else { lim[k].1 }
        };
        let back = [far(0), far(1), far(2)];
        let near = [0, 1, 2].map(|k| if back[k] == lim[k].0 { lim[k].1 } else { lim[k].0 });
        if !a.off {
            for k in 0..3 {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                let q = [(lim[i].0, lim[j].0), (lim[i].1, lim[j].0), (lim[i].1, lim[j].1), (lim[i].0, lim[j].1)].map(|(u, v)| {
                    let mut p = [0.0; 3];
                    p[k] = back[k];
                    p[i] = u;
                    p[j] = v;
                    scr(proj(p))
                });
                o.push(Prim::Poly { pts: q.to_vec(), fill: Some(([255, 255, 255], 1.0)), stroke: Some((INK, 0.7)) });
                for (m, n) in [(i, j), (j, i)] {
                    for t in &ax[m].1 {
                        let mut p = [0.0; 3];
                        p[k] = back[k];
                        p[m] = *t;
                        p[n] = lim[n].0;
                        let mut q = p;
                        q[n] = lim[n].1;
                        if a.grid {
                            o.push(Prim::Line { pts: vec![scr(proj(p)), scr(proj(q))], color: GRID, width: 0.8, dash: Dash::Solid });
                        }
                    }
                }
            }
            // Tick labels along the silhouette edges.
            let zl = lim[2].0;
            let mid = scr(proj([(lim[0].0 + lim[0].1) / 2.0, (lim[1].0 + lim[1].1) / 2.0, zl]));
            for k in 0..2 {
                let n = 1 - k;
                let at = |v: f64| {
                    let mut p = [0.0, 0.0, zl];
                    p[k] = v;
                    p[n] = near[n];
                    scr(proj(p))
                };
                let c = at((lim[k].0 + lim[k].1) / 2.0);
                let d = ((c.0 - mid.0).powi(2) + (c.1 - mid.1).powi(2)).sqrt().max(1e-9);
                let (ux, uy) = ((c.0 - mid.0) / d, ((c.1 - mid.1) / d).max(0.35));
                for (v, l) in ax[k].1.iter().zip(tick_labels(a, k, &ax[k].1)) {
                    let p = at(*v);
                    o.push(text(p.0 + ux * 12.0, p.1 + uy * 12.0, l, fs, 0, 0));
                }
                if se.abs() < 0.999 || k < 2 {
                    o.push(text(c.0 + ux * 34.0, c.1 + uy * 34.0, tex(&a.labels[k]), fs + 1.0, 0, 0));
                }
            }
            if ce.abs() > 0.02 {
                let edge = [(near[0], back[1]), (back[0], near[1])].into_iter().min_by(|p, q| proj([p.0, p.1, zl]).0.total_cmp(&proj([q.0, q.1, zl]).0)).unwrap();
                let mut w = 0;
                for (v, l) in ax[2].1.iter().zip(tick_labels(a, 2, &ax[2].1)) {
                    let p = scr(proj([edge.0, edge.1, *v]));
                    w = w.max(l.chars().count());
                    o.push(text(p.0 - 6.0, p.1, l, fs, 1, 0));
                }
                let c = scr(proj([edge.0, edge.1, (lim[2].0 + lim[2].1) / 2.0]));
                o.push(Prim::Text { x: c.0 - 14.0 - w as f64 * fs * 0.6, y: c.1, s: tex(&a.labels[2]), size: fs + 1.0, color: INK, h: 0, v: 1, vertical: true, bold: false });
            }
        }
        // Painter's algorithm over all faces and segments.
        let mut q: Vec<(f64, Prim)> = vec![];
        let cl = self.clim(a);
        for it in &a.items {
            match &it.kind {
                Kind::Surface { x, y, z, c, ny, nx, fill, edge } => {
                    let p: Vec<_> = (0..z.len()).map(|k| pt(x[k], y[k], z[k])).collect();
                    for j in 0..nx.saturating_sub(1) {
                        for i in 0..ny.saturating_sub(1) {
                            let id = [i + j * ny, i + 1 + j * ny, i + 1 + (j + 1) * ny, i + (j + 1) * ny];
                            if id.iter().any(|k| !z[*k].is_finite()) {
                                continue;
                            }
                            let d = id.iter().map(|k| p[*k].2).sum::<f64>() / 4.0;
                            let col = self.map((id.iter().map(|k| c[*k]).sum::<f64>() / 4.0 - cl.0) / (cl.1 - cl.0));
                            let pts = id.map(|k| scr(p[k])).to_vec();
                            q.push((d, if *fill { Prim::Poly { pts, fill: Some((col, 1.0)), stroke: Some(if *edge { (INK, 0.5) } else { (col, 0.6) }) } } else { Prim::Poly { pts, fill: Some(([255, 255, 255], 1.0)), stroke: Some((col, 1.0)) } }));
                        }
                    }
                }
                Kind::Line(l) => {
                    let zero = vec![0.0; l.x.len()];
                    let z = l.z.as_ref().unwrap_or(&zero);
                    let p: Vec<_> = (0..l.x.len()).map(|k| pt(l.x[k], l.y[k], z[k])).collect();
                    if l.dash == Dash::Solid {
                        for w in p.windows(2) {
                            if w.iter().all(|a| a.0.is_finite() && a.1.is_finite()) {
                                q.push(((w[0].2 + w[1].2) / 2.0, Prim::Line { pts: vec![scr(w[0]), scr(w[1])], color: l.color, width: l.width, dash: l.dash }));
                            }
                        }
                    } else if l.dash != Dash::None {
                        let d = p.iter().map(|x| x.2).sum::<f64>() / p.len().max(1) as f64;
                        q.push((d, Prim::Line { pts: p.iter().map(|x| scr(*x)).collect(), color: l.color, width: l.width, dash: l.dash }));
                    }
                    if let Some(m) = l.marker {
                        for x in &p {
                            let mut v = vec![];
                            marker(&mut v, m, scr(*x), l.msize, l.color, l.mfill);
                            q.extend(v.into_iter().map(|e| (x.2, e)));
                        }
                    }
                }
                Kind::Text { x, y, z, s, color, size } => {
                    let p = pt(*x, *y, *z);
                    let c = scr(p);
                    q.push((f64::MAX, Prim::Text { x: c.0, y: c.1, s: tex(s), size: *size, color: *color, h: -1, v: 0, vertical: false, bold: false }));
                }
                Kind::Segments { segs, width } => {
                    for (g, c) in segs {
                        let (u, v) = (pt(g[0], g[1], lim[2].0), pt(g[2], g[3], lim[2].0));
                        q.push(((u.2 + v.2) / 2.0, Prim::Line { pts: vec![scr(u), scr(v)], color: *c, width: *width, dash: Dash::Solid }));
                    }
                }
                _ => {}
            }
        }
        q.sort_by(|a, b| a.0.total_cmp(&b.0));
        o.extend(q.into_iter().map(|x| x.1));
        o.push(Prim::Text { x: r[0] + (r[2] - mr) / 2.0, y: r[1] + 10.0, s: tex(&a.title), size: fs + 2.0, color: INK, h: 0, v: -1, vertical: false, bold: true });
        if a.colorbar {
            self.draw_colorbar(a, r[0] + r[2] - 65.0, by, bh, o);
        }
        self.draw_legend(a, [r[0] + 10.0, r[1] + 10.0, r[0] + r[2] - 10.0 - mr, r[1] + r[3] - 10.0], o);
    }

    /// Write the figure to a file; the extension picks the format.
    pub fn save(&self, path: &std::path::Path, w: f64, h: f64) -> crate::value::R<()> {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let data = match ext.as_str() {
            "svg" => self.to_svg(w, h).into_bytes(),
            #[cfg(feature = "png")]
            "png" => self.to_png(w, h, 2.0)?,
            _ => return crate::value::err(format!("Unable to save a figure as '.{ext}'. Supported formats: .png, .svg.")),
        };
        std::fs::write(path, data).map_err(|e| crate::MError::new("", format!("Unable to write '{}': {e}", path.display())))
    }
    #[cfg(feature = "png")]
    pub fn to_png(&self, w: f64, h: f64, scale: f32) -> crate::value::R<Vec<u8>> {
        use resvg::{tiny_skia, usvg};
        use std::sync::{Arc, OnceLock};
        static FONTS: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
        let fonts = FONTS.get_or_init(|| {
            let mut d = usvg::fontdb::Database::new();
            d.load_system_fonts();
            Arc::new(d)
        });
        let fail = |e: String| crate::MError::new("", format!("Unable to draw the figure: {e}"));
        let opt = usvg::Options { fontdb: fonts.clone(), ..Default::default() };
        let tree = usvg::Tree::from_str(&self.to_svg(w, h), &opt).map_err(|e| fail(e.to_string()))?;
        let mut p = tiny_skia::Pixmap::new((w as f32 * scale) as u32, (h as f32 * scale) as u32).ok_or_else(|| fail("invalid size".into()))?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut p.as_mut());
        p.encode_png().map_err(|e| fail(e.to_string()))
    }
    pub fn to_svg(&self, w: f64, h: f64) -> String {
        let hex = |c: &Rgb| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
        let list = |p: &[Pt]| p.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect::<Vec<_>>().join(" ");
        let mut o = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" font-family=\"Helvetica, Arial, sans-serif\">\n");
        let mut all = self.render(w, h);
        if !self.controls.is_empty() {
            let (back, front) = self.draw_controls(w, h);
            all.splice(1..1, back);
            all.extend(front);
        }
        for p in all {
            match p {
                Prim::Line { pts, color, width, dash } => {
                    let d = match dash {
                        Dash::Dashed => " stroke-dasharray=\"8 5\"",
                        Dash::Dotted => " stroke-dasharray=\"1.5 4\"",
                        Dash::DashDot => " stroke-dasharray=\"8 4 1.5 4\"",
                        _ => "",
                    };
                    let _ = writeln!(o, "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{width}\" stroke-linejoin=\"round\"{d}/>", list(&pts), hex(&color));
                }
                Prim::Poly { pts, fill, stroke } => {
                    let f = fill.map_or("none".into(), |f| hex(&f.0));
                    let op = fill.map_or(1.0, |f| f.1);
                    let s = stroke.map_or(String::new(), |s| format!(" stroke=\"{}\" stroke-width=\"{}\"", hex(&s.0), s.1));
                    let _ = writeln!(o, "<polygon points=\"{}\" fill=\"{f}\" fill-opacity=\"{op}\"{s}/>", list(&pts));
                }
                Prim::Text { x, y, s, size, color, h, v, vertical, bold } => {
                    if s.is_empty() {
                        continue;
                    }
                    let anchor = ["start", "middle", "end"][(h + 1) as usize];
                    let dy = [0.8, 0.35, -0.15][(v + 1) as usize] * size;
                    let rot = if vertical { format!(" transform=\"rotate(-90 {x:.2} {y:.2})\"") } else { String::new() };
                    let b = if bold { " font-weight=\"bold\"" } else { "" };
                    let _ = writeln!(o, "<text x=\"{x:.2}\" y=\"{:.2}\" font-size=\"{size}\" fill=\"{}\" text-anchor=\"{anchor}\"{b}{rot}>{}</text>", y + dy, hex(&color), esc(&s));
                }
                Prim::Image { x, y, w, h, nx, ny, rgb } => {
                    let (cw, ch) = (w / nx as f64, h / ny as f64);
                    let _ = writeln!(o, "<g shape-rendering=\"crispEdges\">");
                    for i in 0..ny {
                        for j in 0..nx {
                            let _ = writeln!(o, "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>", x + j as f64 * cw, y + i as f64 * ch, cw + 0.05, ch + 0.05, hex(&rgb[i * nx + j]));
                        }
                    }
                    o.push_str("</g>\n");
                }
            }
        }
        o + "</svg>\n"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn measurements() {
        let (x, y) = ([0.0, 1.0, 1.0, 3.0], [0.0, 2.0, 5.0, 5.0]);
        assert_eq!((value_at(&x, &y, 0.5), value_at(&x, &y, 2.0), value_at(&x, &y, 3.5)), (Some(1.0), Some(5.0), None));
        let m = measure(&x, &y, 3.0, 0.0).unwrap();
        assert_eq!((m[0], m[1]), (0.0, 5.0));
        assert!((m[2] - 11.0 / 3.0).abs() < 1e-12 && (m[3] - ((4.0 / 3.0 + 50.0) / 3.0f64).sqrt()).abs() < 1e-12);
        assert!(measure(&x, &y, 2.0, 2.0).is_none());
    }
    #[test]
    fn frames_turn_points_into_data() {
        let mut f = Figure::new(1);
        let mut a = Axes::new(1, [0.0, 0.0, 1.0, 1.0]);
        (a.lim, a.log) = ([Some((1.0, 100.0)), Some((-1.0, 3.0)), None], [true, false, false]);
        f.axes.push(a);
        let q = f.frame(&f.axes[0], 500.0, 400.0).unwrap();
        for (x, y) in [(1.0, -1.0), (10.0, 0.5), (100.0, 3.0)] {
            let p = q.at(x, y);
            let d = q.data(p.0, p.1);
            assert!(q.holds(p.0, p.1) && (d.0 - x).abs() < 1e-9 * x && (d.1 - y).abs() < 1e-9, "{d:?}");
        }
    }
}
