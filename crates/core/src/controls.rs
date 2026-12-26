//! User-interface controls placed in figure windows: what they are, where they
//! go, and what the user can do to them. Drawing is left to the desktop program.
use crate::plot::{Dash, Figure, Prim, Rgb};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Push,
    Toggle,
    Radio,
    Check,
    Edit,
    Label,
    Slider,
    List,
    Popup,
    Panel,
    /// Panel whose radio or toggle buttons exclude each other.
    Buttons,
    Number,
    TextArea,
    Spinner,
    Table,
    Grid,
    Tabs,
    Tab,
    Switch,
    Knob,
    Gauge,
    Lamp,
    Image,
    Link,
    Progress,
    Menu,
    Date,
}
/// Where something goes: a rectangle from the lower left corner of its parent,
/// or cells of a grid.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    /// Figure number or the id of a container.
    pub parent: u32,
    pub pos: [f64; 4],
    /// `pos` holds fractions of the parent rather than pixels.
    pub norm: bool,
    pub row: Option<(usize, usize)>,
    pub col: Option<(usize, usize)>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Size {
    Px(f64),
    /// Share of the room left, as in `1x`.
    Star(f64),
    Fit,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Grid {
    pub rows: Vec<Size>,
    pub cols: Vec<Size>,
    pub pad: [f64; 4],
    pub gap: (f64, f64),
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Table {
    pub heads: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub names: Vec<String>,
    pub editable: Vec<bool>,
    pub widths: Vec<Option<f64>>,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Control {
    pub id: u32,
    pub style: Style,
    pub place: Place,
    /// Made by a function of the `uifigure` family.
    pub modern: bool,
    /// Text on the control, title of a container, or contents of an edit field.
    pub text: String,
    pub items: Vec<String>,
    pub picked: Vec<usize>,
    pub value: f64,
    pub range: (f64, f64),
    pub step: f64,
    pub multi: bool,
    pub enabled: bool,
    pub visible: bool,
    pub editable: bool,
    pub vertical: bool,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub font: f64,
    pub bold: bool,
    pub italic: bool,
    pub align: i8,
    pub tip: String,
    pub hint: String,
    pub table: Table,
    pub grid: Option<Grid>,
    pub image: Option<(usize, usize, Vec<Rgb>)>,
}
impl Control {
    pub fn new(id: u32, style: Style, modern: bool, parent: u32) -> Self {
        use Style::*;
        let (w, h) = match style {
            Table => (302.0, 185.0),
            Panel | Buttons | Tabs => (260.0, 221.0),
            List => (100.0, 74.0),
            TextArea => (150.0, 60.0),
            Slider if modern => (150.0, 38.0),
            Switch => (90.0, 22.0),
            Knob => (80.0, 80.0),
            Gauge => (120.0, 120.0),
            Lamp => (20.0, 20.0),
            Image => (100.0, 100.0),
            Progress => (300.0, 20.0),
            _ if modern => (100.0, 22.0),
            _ => (60.0, 20.0),
        };
        let at = if modern { 100.0 } else { 20.0 };
        let fill = matches!(style, Grid | Tab) || !modern && matches!(style, Panel | Buttons | Tabs);
        Control {
            id,
            style,
            place: Place { parent, pos: if fill { [0.0, 0.0, 1.0, 1.0] } else { [at, at, w, h] }, norm: fill, row: None, col: None },
            modern,
            text: String::new(),
            items: vec![],
            picked: vec![],
            value: 0.0,
            range: if modern && matches!(style, Slider | Knob | Gauge | Progress) { (0.0, 100.0) } else if matches!(style, Number | Spinner) { (f64::NEG_INFINITY, f64::INFINITY) } else { (0.0, 1.0) },
            step: 1.0,
            multi: false,
            enabled: true,
            visible: true,
            editable: true,
            vertical: false,
            fg: None,
            bg: None,
            font: if modern { 12.0 } else { 11.0 },
            bold: false,
            italic: false,
            align: match style {
                Push | Toggle => 0,
                Number | Spinner => 1,
                Label | Edit if !modern => 0,
                _ => -1,
            },
            tip: String::new(),
            hint: String::new(),
            table: Default::default(),
            grid: (style == Grid).then(|| self::Grid { rows: vec![Size::Star(1.0); 2], cols: vec![Size::Star(1.0); 2], pad: [10.0; 4], gap: (10.0, 10.0) }),
            image: None,
        }
    }
    pub fn container(&self) -> bool {
        matches!(self.style, Style::Panel | Style::Buttons | Style::Grid | Style::Tabs | Style::Tab)
    }
    /// Height kept free above the contents of a container.
    pub fn head(&self) -> f64 {
        match self.style {
            Style::Tabs => 28.0,
            Style::Panel | Style::Buttons if !self.text.is_empty() => 22.0,
            _ => 0.0,
        }
    }
    /// Size wanted in a grid row or column marked `fit`.
    fn fit(&self) -> (f64, f64) {
        let lines = self.text.lines().count().max(1) as f64;
        let wide = self.text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        match self.style {
            Style::Label | Style::Push | Style::Check | Style::Radio | Style::Toggle | Style::Link => (wide * self.font * 0.58 + if self.style == Style::Label { 4.0 } else { 26.0 }, (lines * self.font * 1.35).max(22.0)),
            _ if self.place.norm => (100.0, 22.0),
            _ => (self.place.pos[2], self.place.pos[3]),
        }
    }
}

/// Something the user did in a figure window.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Close,
    Resize(f64, f64),
    Key(String),
    /// Click at a position given in fractions of the window, from the top left.
    Press(f64, f64),
    Click,
    Text(String),
    /// Text while it is being typed, or a slider while it is dragged.
    Typing(String),
    Sliding(f64),
    Number(f64),
    Pick(Vec<usize>),
    Cell(usize, usize, String),
    CellPick(usize, usize),
}
#[derive(Clone, PartialEq, Debug)]
pub struct UiEvent {
    pub fig: u32,
    /// The control, or 0 for the window itself.
    pub id: u32,
    pub what: Action,
}

/// What a file dialog is for.
#[derive(Clone, Debug)]
pub struct FileAsk {
    pub kind: FileKind,
    pub title: String,
    /// Name and extensions of each choice.
    pub filters: Vec<(String, Vec<String>)>,
    pub start: std::path::PathBuf,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileKind {
    Open,
    OpenMany,
    Save,
    Folder,
}

fn share(sizes: &[Size], fit: &[f64], room: f64, gap: f64) -> Vec<(f64, f64)> {
    let fixed: f64 = sizes.iter().zip(fit).map(|(s, f)| match s { Size::Px(p) => *p, Size::Fit => *f, Size::Star(_) => 0.0 }).sum();
    let stars: f64 = sizes.iter().map(|s| if let Size::Star(k) = s { *k } else { 0.0 }).sum();
    let left = (room - fixed - gap * sizes.len().saturating_sub(1) as f64).max(0.0);
    let mut at = 0.0;
    sizes
        .iter()
        .zip(fit)
        .map(|(s, f)| {
            let w = match s { Size::Px(p) => *p, Size::Fit => *f, Size::Star(k) => left * k / stars.max(1e-9) };
            let r = (at, w);
            at += w + gap;
            r
        })
        .collect()
}
impl Figure {
    /// Rectangles (x, y from the top, width, height) of the visible controls and
    /// of axes placed among them, in a window of the given size.
    pub fn layout(&self, w: f64, h: f64) -> HashMap<u32, [f64; 4]> {
        let mut out = HashMap::new();
        self.lay(self.num, [0.0, 0.0, w, h], &mut out, 0);
        out
    }
    fn lay(&self, parent: u32, r: [f64; 4], out: &mut HashMap<u32, [f64; 4]>, depth: usize) {
        if depth > 20 {
            return;
        }
        let grid = self.controls.iter().find(|c| c.id == parent).and_then(|c| c.grid.as_ref());
        let kids: Vec<(u32, &Place, Option<&Control>)> = self
            .controls
            .iter()
            .filter(|c| c.style != Style::Menu)
            .map(|c| (c.id, &c.place, Some(c)))
            .chain(self.axes.iter().filter_map(|a| a.place.as_ref().map(|p| (a.id, p, None))))
            .filter(|k| k.1.parent == parent && k.0 != parent)
            .collect();
        let mut cells = vec![];
        if let Some(g) = grid {
            // Children without cells of their own fill the grid row by row.
            let (mut rows, cols) = (g.rows.clone(), g.cols.clone());
            let nc = cols.len().max(1);
            let mut taken = std::collections::HashSet::new();
            let mut next = 0;
            let mut order: Vec<_> = kids.iter().collect();
            order.sort_by_key(|k| k.0);
            for k in order {
                let (rr, cc) = match (k.1.row, k.1.col) {
                    (Some(r), Some(c)) => (r, c),
                    (r, c) => {
                        while taken.contains(&(next / nc, next % nc)) {
                            next += 1;
                        }
                        let p = (next / nc, next % nc);
                        (r.unwrap_or((p.0, p.0)), c.unwrap_or((p.1, p.1)))
                    }
                };
                for i in rr.0..=rr.1.min(rr.0 + 200) {
                    for j in cc.0..=cc.1.min(cc.0 + 200) {
                        taken.insert((i, j));
                    }
                }
                while rows.len() <= rr.1.min(500) {
                    rows.push(Size::Star(1.0));
                }
                cells.push((k.0, rr, cc));
            }
            let mut fit = (vec![22.0; rows.len()], vec![22.0f64; cols.len()]);
            for (id, rr, cc) in &cells {
                if let Some(c) = kids.iter().find(|k| k.0 == *id).and_then(|k| k.2) {
                    let f = c.fit();
                    if rr.0 == rr.1 && rr.0 < fit.0.len() {
                        fit.0[rr.0] = f64::max(fit.0[rr.0], f.1);
                    }
                    if cc.0 == cc.1 && cc.0 < fit.1.len() {
                        fit.1[cc.0] = f64::max(fit.1[cc.0], f.0);
                    }
                }
            }
            let ys = share(&rows, &fit.0, r[3] - g.pad[1] - g.pad[3], g.gap.1);
            let xs = share(&cols, &fit.1, r[2] - g.pad[0] - g.pad[2], g.gap.0);
            for (id, rr, cc) in cells {
                let (Some(a), Some(b)) = (ys.get(rr.0), ys.get(rr.1.min(ys.len() - 1))) else { continue };
                let (Some(c), Some(d)) = (xs.get(cc.0), xs.get(cc.1.min(xs.len().max(1) - 1))) else { continue };
                let q = [r[0] + g.pad[0] + c.0, r[1] + g.pad[3] + a.0, d.0 + d.1 - c.0, b.0 + b.1 - a.0];
                self.place(id, q, out, depth);
            }
            return;
        }
        for (id, p, _) in &kids {
            let q = if p.norm { [p.pos[0] * r[2], p.pos[1] * r[3], p.pos[2] * r[2], p.pos[3] * r[3]] } else { p.pos };
            self.place(*id, [r[0] + q[0], r[1] + r[3] - q[1] - q[3], q[2].max(1.0), q[3].max(1.0)], out, depth);
        }
    }
    fn place(&self, id: u32, q: [f64; 4], out: &mut HashMap<u32, [f64; 4]>, depth: usize) {
        let c = self.controls.iter().find(|c| c.id == id);
        if c.is_some_and(|c| !c.visible) {
            return;
        }
        if let Some(c) = c {
            // Only the selected tab shows.
            if c.style == Style::Tab {
                let tabs: Vec<u32> = self.tabs(c.place.parent);
                let on = self.controls.iter().find(|t| t.id == c.place.parent).and_then(|t| t.picked.first().copied()).unwrap_or(0);
                if tabs.get(on) != Some(&id) {
                    return;
                }
            }
            out.insert(id, q);
            if c.container() {
                let k = c.head();
                self.lay(id, [q[0], q[1] + k, q[2], (q[3] - k).max(1.0)], out, depth + 1);
            }
        } else {
            out.insert(id, q);
        }
    }
    /// The tabs of a tab group in order.
    pub fn tabs(&self, group: u32) -> Vec<u32> {
        self.controls.iter().filter(|c| c.style == Style::Tab && c.place.parent == group).map(|c| c.id).collect()
    }
    pub fn control(&self, id: u32) -> Option<&Control> {
        self.controls.iter().find(|c| c.id == id)
    }
}

// ---- in saved pictures ----

const EDGE: Rgb = [175, 175, 175];
const INK: Rgb = [30, 30, 30];
const BLUE: Rgb = [0, 114, 189];
const WHITE: Rgb = [255, 255, 255];

/// Collects simple shapes.
struct Pen(Vec<Prim>);
impl Pen {
    fn rect(&mut self, r: [f64; 4], fill: Option<Rgb>, stroke: Option<Rgb>) {
        let (x, y, u, v) = (r[0], r[1], r[0] + r[2], r[1] + r[3]);
        self.0.push(Prim::Poly { pts: vec![(x, y), (u, y), (u, v), (x, v)], fill: fill.map(|c| (c, 1.0)), stroke: stroke.map(|c| (c, 1.0)) });
    }
    fn circle(&mut self, x: f64, y: f64, r: f64, fill: Rgb, stroke: Rgb) {
        let pts = (0..36).map(|k| (k as f64 * 10f64).to_radians()).map(|a| (x + r * a.cos(), y + r * a.sin())).collect();
        self.0.push(Prim::Poly { pts, fill: Some((fill, 1.0)), stroke: Some((stroke, 1.0)) });
    }
    fn line(&mut self, pts: Vec<(f64, f64)>, color: Rgb, width: f64) {
        self.0.push(Prim::Line { pts, color, width, dash: Dash::Solid });
    }
    fn triangle(&mut self, x: f64, y: f64, d: f64) {
        self.0.push(Prim::Poly { pts: vec![(x - 3.5, y - d), (x + 3.5, y - d), (x, y + d)], fill: Some(([80, 80, 80], 1.0)), stroke: None });
    }
    /// Text of one line, cut to the room it has; `h` as in `Prim::Text`.
    fn text(&mut self, c: &Control, s: &str, r: [f64; 4], h: i8, v: i8) {
        let most = (r[2] / (c.font * 0.5)).max(1.0) as usize;
        let s = if s.chars().count() > most + 1 { s.chars().take(most.saturating_sub(1)).chain(['\u{2026}']).collect() } else { s.to_string() };
        let color = if c.enabled { c.fg.filter(|_| c.style != Style::Lamp).unwrap_or(INK) } else { [160, 160, 160] };
        let x = match h { -1 => r[0], 0 => r[0] + r[2] / 2.0, _ => r[0] + r[2] };
        let y = match v { -1 => r[1], 0 => r[1] + r[3] / 2.0, _ => r[1] + r[3] };
        self.0.push(Prim::Text { x, y, s, size: c.font, color, h, v, vertical: false, bold: c.bold });
    }
    fn lines<'a>(&mut self, c: &Control, s: impl Iterator<Item = &'a str>, r: [f64; 4], h: i8) {
        let step = c.font * 1.35;
        for (i, l) in s.enumerate().take_while(|(i, _)| *i == 0 || (*i as f64 + 1.0) * step <= r[3] + 2.0) {
            self.text(c, l, [r[0], r[1] + i as f64 * step, r[2], step], h, 0);
        }
    }
}
fn inner(r: [f64; 4], d: f64) -> [f64; 4] {
    [r[0] + d, r[1] + d, (r[2] - 2.0 * d).max(1.0), (r[3] - 2.0 * d).max(1.0)]
}
/// Words put on lines of the given number of characters.
fn wrap(s: &str, most: usize) -> Vec<String> {
    let mut o = vec![];
    for l in s.lines() {
        let mut cur = String::new();
        for w in l.split(' ') {
            if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > most {
                o.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur += w;
        }
        o.push(cur);
    }
    o
}
impl Figure {
    /// The controls as simple shapes: what goes below the axes, and what goes above them.
    pub fn draw_controls(&self, w: f64, h: f64) -> (Vec<Prim>, Vec<Prim>) {
        let at = self.layout(w, h);
        let (mut back, mut front) = (Pen(vec![]), Pen(vec![]));
        for c in &self.controls {
            let Some(&r) = at.get(&c.id) else { continue };
            if c.container() {
                self.draw_container(c, r, &mut back);
            } else {
                draw(c, r, &mut front);
            }
        }
        (back.0, front.0)
    }
    fn draw_container(&self, c: &Control, r: [f64; 4], p: &mut Pen) {
        if c.bg.is_some() {
            p.rect(r, c.bg, None);
        }
        let k = c.head();
        match c.style {
            Style::Tabs => {
                p.rect([r[0], r[1] + k, r[2], r[3] - k], None, Some(EDGE));
                let mut x = r[0] + 2.0;
                for (i, t) in self.tabs(c.id).into_iter().enumerate() {
                    let Some(t) = self.control(t) else { continue };
                    let (on, w) = (i == c.picked.first().copied().unwrap_or(0), t.text.chars().count() as f64 * 6.5 + 24.0);
                    let q = [x, r[1] + 2.0, w, k - 2.0];
                    p.rect(q, Some(if on { WHITE } else { [225, 225, 225] }), Some(EDGE));
                    if on {
                        p.line(vec![(x, q[1] + 1.0), (x + w, q[1] + 1.0)], BLUE, 2.0);
                    }
                    p.text(&Control { font: 12.0, ..t.clone() }, &t.text, q, 0, 0);
                    x += w + 1.0;
                }
            }
            Style::Panel | Style::Buttons => {
                p.rect(r, None, Some(EDGE));
                if k > 0.0 {
                    p.text(c, &c.text, [r[0] + 8.0, r[1], r[2] - 16.0, k], -1, 0);
                    p.line(vec![(r[0], r[1] + k), (r[0] + r[2], r[1] + k)], [215, 215, 215], 1.0);
                }
            }
            _ => {}
        }
    }
}
fn number(x: f64) -> String {
    crate::format::num2str((x * 1e6).round() / 1e6)
}
fn draw(c: &Control, r: [f64; 4], p: &mut Pen) {
    let (x, y, w, h) = (r[0], r[1], r[2], r[3]);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let on = c.picked.first().copied().unwrap_or(0);
    let part = ((c.value - c.range.0) / (c.range.1 - c.range.0)).clamp(0.0, 1.0);
    let part = if part.is_nan() { 0.0 } else { part };
    let picture = |p: &mut Pen| {
        if let Some((cols, rows, v)) = c.image.as_ref().filter(|i| i.0 * i.1 > 0 && i.2.len() == i.0 * i.1) {
            let k = (w / *cols as f64).min(h / *rows as f64);
            let (a, b) = (*cols as f64 * k, *rows as f64 * k);
            p.0.push(Prim::Image { x: cx - a / 2.0, y: cy - b / 2.0, w: a, h: b, nx: *cols, ny: *rows, rgb: v.clone() });
        }
    };
    // Round scales run from the lower left over the top to the lower right.
    let dial = |p: &mut Pen, k: f64, from: f64, to: f64| {
        for i in 0..=10 {
            let a = (-135.0 + 27.0 * i as f64).to_radians();
            let long = if i % 5 == 0 { 7.0 } else { 4.0 };
            p.line(vec![(cx + k * a.sin(), cy - k * a.cos()), (cx + (k - long) * a.sin(), cy - (k - long) * a.cos())], INK, 1.0);
        }
        let a = (-135.0 + 270.0 * part).to_radians();
        p.line(vec![(cx + from * a.sin(), cy - from * a.cos()), (cx + to * a.sin(), cy - to * a.cos())], [217, 83, 25], 2.0);
    };
    if c.bg.is_some() && !matches!(c.style, Style::Push | Style::Toggle | Style::Edit | Style::Number) {
        p.rect(r, c.bg, None);
    }
    match c.style {
        Style::Push | Style::Toggle => {
            let down = c.style == Style::Toggle && c.value == c.range.1;
            p.rect(r, Some(if down { [204, 228, 247] } else { c.bg.unwrap_or([245, 245, 245]) }), Some(EDGE));
            picture(p);
            let l = c.text.lines().count().max(1) as f64 * c.font * 1.35;
            p.lines(c, c.text.lines(), [x, cy - l / 2.0, w, l], 0);
        }
        Style::Radio | Style::Check => {
            let set = c.value == c.range.1;
            if c.style == Style::Radio {
                p.circle(x + 8.0, cy, 6.5, WHITE, [120, 120, 120]);
                if set {
                    p.circle(x + 8.0, cy, 3.5, BLUE, BLUE);
                }
            } else {
                p.rect([x + 1.5, cy - 6.5, 13.0, 13.0], Some(WHITE), Some([120, 120, 120]));
                if set {
                    p.line(vec![(x + 4.0, cy), (x + 7.0, cy + 3.5), (x + 12.5, cy - 4.0)], BLUE, 2.0);
                }
            }
            p.text(c, &c.text, [x + 20.0, y, w - 20.0, h], -1, 0);
        }
        Style::Label | Style::Link => {
            let l = wrap(&c.text, (w / (c.font * 0.5)).max(1.0) as usize);
            let tall = l.len() as f64 * c.font * 1.35;
            let top = if c.modern { cy - tall / 2.0 } else { y };
            let c = &Control { fg: if c.style == Style::Link { Some(c.fg.unwrap_or(BLUE)) } else { c.fg }, ..c.clone() };
            p.lines(c, l.iter().map(|s| s.as_str()), [x, top, w, tall], if c.style == Style::Link { -1 } else { c.align });
        }
        Style::Edit | Style::TextArea | Style::Date | Style::Number | Style::Spinner => {
            p.rect(r, Some(c.bg.unwrap_or(WHITE)), Some(EDGE));
            let many = c.style == Style::TextArea || c.style == Style::Edit && c.multi && !c.modern;
            let t = if matches!(c.style, Style::Number | Style::Spinner) { number(c.value) } else { c.text.clone() };
            let hint = t.is_empty() && !c.hint.is_empty();
            let c = &Control { fg: if hint { Some([160, 160, 160]) } else { c.fg }, ..c.clone() };
            let t = if hint { c.hint.clone() } else { t };
            if c.style == Style::Spinner {
                p.line(vec![(x + w - 18.0, y), (x + w - 18.0, y + h)], EDGE, 1.0);
                p.triangle(x + w - 9.0, y + h * 0.27, -2.0);
                p.triangle(x + w - 9.0, y + h * 0.73, 2.0);
            }
            let q = [x + 4.0, y, w - if c.style == Style::Spinner { 26.0 } else { 8.0 }, h];
            if many {
                p.lines(c, t.lines(), [q[0], y + 3.0, q[2], h - 6.0], c.align.min(1));
            } else {
                p.text(c, &t, q, if c.style == Style::Edit || c.style == Style::TextArea { c.align } else if c.style == Style::Date { -1 } else { 1 }, 0);
            }
        }
        Style::Slider => {
            let up = c.vertical || !c.modern && h > w;
            let (a, b) = if up { ((cx, y + h - 8.0), (cx, y + 8.0)) } else { ((x + 8.0, cy), (x + w - 8.0, cy)) };
            let m = (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
            p.line(vec![a, b], [200, 200, 200], 4.0);
            p.line(vec![a, m], BLUE, 4.0);
            p.circle(m.0, m.1, 6.5, WHITE, [120, 120, 120]);
        }
        Style::Knob if c.items.is_empty() => {
            let k = w.min(h) / 2.0 - 12.0;
            p.circle(cx, cy, k.max(1.0), [235, 235, 235], EDGE);
            dial(p, k + 8.0, k * 0.35, k * 0.9);
        }
        Style::Gauge => {
            let k = w.min(h) / 2.0 - 12.0;
            p.circle(cx, cy, k + 10.0, WHITE, EDGE);
            dial(p, k + 6.0, 0.0, k * 0.85);
            p.circle(cx, cy, 4.0, [80, 80, 80], [80, 80, 80]);
        }
        Style::Lamp => p.circle(cx, cy, (w.min(h) / 2.0 - 1.0).max(1.0), c.fg.unwrap_or([0, 255, 0]), [140, 140, 140]),
        Style::Switch if c.items.len() == 2 => {
            let (a, b) = (cx - 20.0, cx + 20.0);
            let fill = if on == 1 { BLUE } else { [200, 200, 200] };
            p.line(vec![(a + 9.0, cy), (b - 9.0, cy)], fill, 18.0);
            p.circle(a + 9.0, cy, 9.0, fill, fill);
            p.circle(b - 9.0, cy, 9.0, fill, fill);
            p.circle(if on == 1 { b - 9.0 } else { a + 9.0 }, cy, 7.0, WHITE, WHITE);
            p.text(c, &c.items[0], [a - 105.0, y, 100.0, h], 1, 0);
            p.text(c, &c.items[1], [b + 5.0, y, 100.0, h], -1, 0);
        }
        Style::Popup | Style::Switch | Style::Knob => {
            p.rect(r, Some(c.bg.unwrap_or(WHITE)), Some(EDGE));
            p.text(c, c.items.get(on).unwrap_or(&c.text), [x + 6.0, y, w - 24.0, h], -1, 0);
            p.triangle(x + w - 10.0, cy, 2.5);
        }
        Style::List => {
            p.rect(r, Some(c.bg.unwrap_or(WHITE)), Some(EDGE));
            let step = c.font * 1.35 + 3.0;
            for (i, s) in c.items.iter().enumerate().take_while(|(i, _)| (*i as f64 + 1.0) * step <= h - 2.0) {
                let q = [x + 2.0, y + 2.0 + i as f64 * step, w - 4.0, step];
                if c.picked.contains(&i) {
                    p.rect(q, Some([204, 228, 247]), None);
                }
                p.text(c, s, [q[0] + 4.0, q[1], q[2] - 6.0, step], -1, 0);
            }
        }
        Style::Image => picture(p),
        Style::Progress => {
            p.rect(r, Some([228, 228, 228]), Some(EDGE));
            p.rect(inner([x, y, w * part, h], 1.0), Some(c.fg.unwrap_or(BLUE)), None);
        }
        Style::Table => {
            p.rect(r, Some(WHITE), Some(EDGE));
            let t = &c.table;
            let n = t.heads.len().max(t.rows.iter().map(|r| r.len()).max().unwrap_or(0));
            let side = if t.names.is_empty() { 0.0 } else { t.names.iter().map(|s| s.chars().count()).max().unwrap_or(0) as f64 * 7.0 + 12.0 };
            let (step, font) = (20.0, &Control { font: c.font.min(12.0), bold: false, ..c.clone() });
            let mut left = x + side;
            for j in 0..n {
                let wide = t.widths.get(j).copied().flatten().unwrap_or(((w - side) / n as f64).max(60.0)).min(x + w - left);
                if wide < 8.0 {
                    break;
                }
                p.rect([left, y, wide, step], Some([240, 240, 240]), Some([215, 215, 215]));
                p.text(font, t.heads.get(j).map_or("", |s| s), [left + 4.0, y, wide - 8.0, step], 0, 0);
                for (i, row) in t.rows.iter().enumerate().take_while(|(i, _)| (*i as f64 + 2.0) * step <= h + 1.0) {
                    let q = [left, y + (i as f64 + 1.0) * step, wide, step];
                    p.rect(q, None, Some([225, 225, 225]));
                    let s = row.get(j).map_or("", |s| s);
                    p.text(font, s, [q[0] + 4.0, q[1], wide - 8.0, step], if s.parse::<f64>().is_ok() { 1 } else { -1 }, 0);
                }
                left += wide;
            }
            for (i, s) in t.names.iter().enumerate().take_while(|(i, _)| (*i as f64 + 2.0) * step <= h + 1.0) {
                let q = [x, y + (i as f64 + 1.0) * step, side, step];
                p.rect(q, Some([240, 240, 240]), Some([215, 215, 215]));
                p.text(font, s, [q[0] + 4.0, q[1], side - 8.0, step], -1, 0);
            }
        }
        _ => {}
    }
}
