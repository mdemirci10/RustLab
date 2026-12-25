//! User-interface controls placed in figure windows: what they are, where they
//! go, and what the user can do to them. Drawing is left to the desktop program.
use crate::plot::{Figure, Rgb};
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
