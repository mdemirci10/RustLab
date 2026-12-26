//! The block-diagram editor: one window for each open model.
use crate::blocks;
use crate::icons::Icon;
use crate::panels::{self, skin};
use crate::wires::{corners_of, distance, facing, fork, path_of, path_of_wire, piece, pull, route};
use crate::ribbon::{big, big_menu, group, look, small, stack};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Modifiers, Painter, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use rustlab_core::sim::{self, mdl, store::extent, Block, Control, Dom, Line, Model, Note, Pin, PortInfo, System, Wire, COMMON, CONFIG, GROUPS, LIBRARY, PRESETS};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, OnceLock};

#[path = "chart.rs"]
mod chart;
#[path = "chart_table.rs"]
mod chart_table;
#[path = "forms.rs"]
mod forms;
#[path = "generated.rs"]
mod generated;
use chart::View;
use forms::{Form, MaskForm};

/// What the window asks the program to do.
#[derive(Debug, PartialEq)]
pub enum Act {
    /// The model changed; the interpreter needs the new version.
    Send,
    Run,
    Stop,
    Scope(String),
    New,
    Open,
    /// With `true`, ask for a file name.
    Save(bool),
    /// Close the window, saving first if `true`.
    Close(bool),
    /// Generate C code.
    Generate,
    /// Run a command.
    Command(String),
}
/// A block offered in the library: a kind, or one with settings of its own.
pub struct Entry {
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub block: Block,
}
fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let own = LIBRARY.iter().map(|s| Entry { name: s.name, group: s.group, about: s.about, block: Block::new(s) });
        own.chain(PRESETS.iter().map(|p| Entry { name: p.name, group: p.group, about: sim::spec(p.kind).map_or("", |s| s.about), block: p.block() })).collect()
    })
}
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Library,
    Explorer,
    Nothing,
}
/// What is written next to the lines.
#[derive(Clone, Copy, Default)]
struct Show {
    dims: bool,
    kinds: bool,
    rates: bool,
    grid: bool,
}
/// One end of a wire being drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Out(u32, usize),
    In(u32, usize),
    Phys(Pin),
}
enum Drag {
    None,
    Pan,
    Move { grab: Pos2, start: Vec<(u32, [f64; 4])>, notes: Vec<(usize, [f64; 4])>, bends: Bends, before: Before },
    /// Pieces of lines pulled sideways: each line, its points and the piece.
    Piece { lines: Vec<(Way, Vec<Pos2>, usize)>, before: Before },
    Stretch { note: usize, corner: usize, before: Before },
    Resize { id: u32, corner: usize, before: Before },
    Wire(End),
    Band(Pos2),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Port(End),
    Corner(u32, usize),
    Block(u32),
    Name(u32),
    Line(Line),
    Joint(Wire),
    Note(usize),
    NoteCorner(usize, usize),
    Nothing,
}
type Before = Box<(System, Vec<(String, String)>)>;
/// A line whose corners were laid by hand, known by where a signal ends or by both ports.
#[derive(Clone, Copy)]
enum Way {
    To((u32, usize)),
    Joint(Wire),
}
type Bends = Vec<(Way, Vec<[f64; 2]>)>;
fn lay(s: &mut System, w: Way, r: Vec<[f64; 2]>) {
    match w {
        Way::To(k) => _ = if r.is_empty() { s.routes.remove(&k) } else { s.routes.insert(k, r) },
        Way::Joint(w) => _ = if r.is_empty() { s.bends.remove(&(w.a, w.b)) } else { s.bends.insert((w.a, w.b), r) },
    }
}
pub struct Diagram {
    pub model: Model,
    /// Name under which the interpreter holds the model.
    pub known: String,
    /// Number of the last version sent to it.
    pub sent: u64,
    /// Tells windows apart when names change.
    pub uid: u64,
    /// Subsystems entered, outermost first.
    pub at: Vec<u32>,
    pub picked: BTreeSet<u32>,
    pub wire: Option<Line>,
    /// The chosen physical line.
    pub joint: Option<Wire>,
    pub displays: BTreeMap<String, Vec<f64>>,
    pub error: String,
    pub running: bool,
    pub raise: bool,
    origin: Vec2,
    zoom: f32,
    fit: bool,
    canvas: Rect,
    drag: Drag,
    undo: Vec<Before>,
    redo: Vec<Before>,
    side: Side,
    show: Show,
    search: String,
    find: String,
    find_now: bool,
    placing: Option<&'static Entry>,
    form: Option<Form>,
    mask_form: Option<MaskForm>,
    settings: Option<Vec<String>>,
    /// Generated code that is shown.
    made: Option<generated::Made>,
    /// Its code is being generated.
    pub making: bool,
    page: usize,
    /// The chart being shown instead of the diagram.
    chart: Option<View>,
    /// Chosen notes and areas.
    noted: BTreeSet<usize>,
    /// Text of a note being typed.
    write: Option<(usize, String, bool)>,
    /// Name of a signal being typed.
    label: Option<((u32, usize), String, bool)>,
    /// Lets this window follow and steer a running simulation.
    pub control: Arc<Control>,
    /// Why the last change was not made.
    refused: Option<String>,
    rename: Option<(u32, String, bool)>,
    /// Quick insert: where, and the text typed.
    quick: Option<(Pos2, String, bool)>,
    ask: bool,
    menu: Option<Pos2>,
    acts: Vec<Act>,
}

const GRID: f64 = 5.0;
fn p2(p: (f64, f64)) -> Pos2 {
    pos2(p.0 as f32, p.1 as f32)
}
fn rect(p: [f64; 4]) -> Rect {
    Rect::from_min_max(pos2(p[0] as f32, p[1] as f32), pos2(p[2] as f32, p[3] as f32))
}
fn snap(v: f64) -> f64 {
    (v / GRID).round() * GRID
}
impl Diagram {
    pub fn new(model: Model, uid: u64) -> Self {
        Diagram {
            known: model.name.clone(),
            model,
            sent: 0,
            uid,
            at: vec![],
            picked: BTreeSet::new(),
            wire: None,
            joint: None,
            displays: BTreeMap::new(),
            error: String::new(),
            running: false,
            raise: false,
            origin: Vec2::ZERO,
            zoom: 1.0,
            fit: true,
            canvas: Rect::NOTHING,
            drag: Drag::None,
            undo: vec![],
            redo: vec![],
            side: Side::Library,
            show: Show::default(),
            search: String::new(),
            find: String::new(),
            find_now: false,
            placing: None,
            form: None,
            mask_form: None,
            settings: None,
            made: None,
            making: false,
            page: 0,
            chart: None,
            noted: BTreeSet::new(),
            write: None,
            label: None,
            control: Default::default(),
            refused: None,
            rename: None,
            quick: None,
            ask: false,
            menu: None,
            acts: vec![],
        }
    }
    pub fn title(&self) -> String {
        format!("{}{} - RustLab", self.model.name, if self.model.dirty { "*" } else { "" })
    }
    fn sys(&self) -> &System {
        self.model.system(&self.at).unwrap_or(&self.model.root)
    }
    fn sys_mut(&mut self) -> &mut System {
        if self.model.system(&self.at).is_none() {
            self.at.clear();
        }
        self.model.system_mut(&self.at).unwrap()
    }
    /// Path of the open diagram, as commands write it.
    fn path(&self) -> String {
        let mut p = self.model.name.clone();
        let mut s = &self.model.root;
        for i in &self.at {
            let Some(b) = s.blocks.get(i) else { break };
            p = block_path(&p, b);
            if let Some(q) = &b.sub {
                s = q;
            }
        }
        p
    }
    /// Take over a version changed by commands.
    pub fn update(&mut self, m: &Model) {
        if self.model != *m {
            if (&self.model.root, &self.model.config) != (&m.root, &m.config) {
                self.undo.push(self.snapshot());
                self.redo.clear();
            }
            self.model = m.clone();
            self.settle();
        }
    }
    /// Show the subsystem that a path names.
    pub fn go(&mut self, path: &str) {
        self.at.clear();
        for n in path.replace("//", "\u{1}").split('/').skip(1) {
            match self.sys().find(&n.replace('\u{1}', "/")) {
                Some(i) if self.sys().blocks[&i].sub.is_some() => self.at.push(i),
                _ => break,
            }
        }
        self.enter();
    }
    fn enter(&mut self) {
        self.chart = None;
        self.noted.clear();
        (self.write, self.label) = (None, None);
        self.picked.clear();
        (self.wire, self.joint) = (None, None);
        self.drag = Drag::None;
        self.fit = true;
        self.around();
    }
    /// What lies inside the block of a chart is shown by the chart.
    fn around(&mut self) {
        let Some((id, up)) = self.at.split_last() else { return };
        if self.model.system(up).and_then(|s| s.blocks.get(id)).is_some_and(|b| b.kind == "Chart") {
            let id = *id;
            self.at.pop();
            self.look_inside(id);
        }
    }
    /// Forget anything that no longer exists.
    fn settle(&mut self) {
        if self.model.system(&self.at).is_none() {
            self.at.clear();
            self.fit = true;
        }
        let (keep, w): (BTreeSet<u32>, _) = (self.sys().blocks.keys().copied().collect(), self.wire.filter(|w| self.sys().lines.contains(w)));
        self.picked.retain(|i| keep.contains(i));
        self.wire = w;
        self.joint = self.joint.filter(|w| self.sys().wires.contains(w));
        self.drag = Drag::None;
        self.noted.clear();
        (self.write, self.label) = (None, None);
        if self.form.as_ref().is_some_and(|f| !keep.contains(&f.id)) {
            self.form = None;
        }
        if self.mask_form.as_ref().is_some_and(|f| !keep.contains(&f.id)) {
            self.mask_form = None;
        }
        let text = self.chart.as_ref().and_then(|c| self.sys().blocks.get(&c.id)).filter(|b| b.kind == "Chart").map(|b| b.get("Chart").to_string());
        match (&mut self.chart, text) {
            (Some(c), Some(t)) => c.take(&t),
            (c, _) => *c = None,
        }
        if self.rename.as_ref().is_some_and(|f| !keep.contains(&f.0)) {
            self.rename = None;
        }
    }

    // ---- changes ----

    fn snapshot(&self) -> Before {
        Box::new((self.model.root.clone(), self.model.config.clone()))
    }
    fn changed(&mut self, before: Before) {
        if (&before.0, &before.1) == (&self.model.root, &self.model.config) {
            return;
        }
        if let (Some(e), true) = (self.locked(), before.0 != self.model.root) {
            self.model.root = before.0;
            self.settle();
            self.error = e.clone();
            self.refused = Some(e);
            return;
        }
        self.undo.push(before);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.model.dirty = true;
        self.acts.push(Act::Send);
    }
    /// The library block that the open diagram belongs to; its copy here is not to be changed.
    fn locked(&self) -> Option<String> {
        let mut s = &self.model.root;
        for i in &self.at {
            let b = s.blocks.get(i)?;
            if let Some(l) = &b.link {
                return Some(format!("'{}' comes from the library ({l}). Break the link to change it.", b.name));
            }
            s = b.sub.as_ref()?;
        }
        None
    }
    /// Change the open diagram as one step that can be undone.
    fn change<T>(&mut self, f: impl FnOnce(&mut System) -> T) -> T {
        let b = self.snapshot();
        let r = f(self.sys_mut());
        self.changed(b);
        r
    }
    fn step(&mut self, back: bool) {
        let now = self.snapshot();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(b) = from.pop() {
            to.push(now);
            (self.model.root, self.model.config) = *b;
            self.model.dirty = true;
            self.settle();
            self.acts.push(Act::Send);
        }
    }
    fn delete(&mut self) {
        let (ids, w, j, notes) = (std::mem::take(&mut self.picked), self.wire.take(), self.joint.take(), std::mem::take(&mut self.noted));
        self.change(|s| {
            ids.iter().for_each(|i| s.remove(*i));
            s.lines.retain(|l| Some(*l) != w);
            s.wires.retain(|l| Some(*l) != j);
            let mut i = 0;
            s.notes.retain(|_| {
                i += 1;
                !notes.contains(&(i - 1))
            });
            s.clean();
        });
    }
    /// Add a block; let go over a line, it goes into the line.
    pub fn insert(&mut self, b: &Block, at: Pos2) -> u32 {
        let mut b = b.clone();
        let (w, h) = (b.pos[2] - b.pos[0], b.pos[3] - b.pos[1]);
        b.move_to(snap(at.x as f64 - w / 2.0), snap(at.y as f64 - h / 2.0));
        let (i, o) = b.ports();
        let hit = self.hit(at);
        let into = if let (Hit::Line(l), true) = (hit, i > 0 && o > 0) { Some(l) } else { None };
        // A physical line is cut in two by a block with a fitting port on each side.
        let between = if let Hit::Joint(w) = hit {
            let dom = self.model.domain(&self.at, w.a);
            let (l, r) = b.conns();
            let find = |right: bool, n: usize| (0..n).rev().find(|n| b.conn(right, *n).is_some_and(|c| c.1 == dom));
            find(false, l).zip(find(true, r)).filter(|_| dom != Dom::Signal).map(|p| (w, p))
        } else {
            None
        };
        // It sits level with the line.
        if let Some((w, (l, _))) = between {
            let s = self.sys();
            if let Some(v) = path_of_wire(s, &w) {
                let i = piece(&v, at);
                if (v[i].y - v[i + 1].y).abs() < 0.5 && b.rot % 2 == 0 {
                    b.move_to(b.pos[0], b.pos[1] + v[i].y as f64 - b.conn_at(false, l).1);
                }
            }
        }
        let id = self.change(|s| {
            let id = s.add(b);
            if let Some(l) = into {
                let _ = s.connect(Line { from: l.from, to: (id, 0) });
                let _ = s.connect(Line { from: (id, 0), to: l.to });
            }
            if let Some((w, (l, r))) = between {
                s.wires.retain(|x| *x != w);
                let _ = s.join(Wire { a: w.a, b: (id, false, l) });
                let _ = s.join(Wire { a: (id, true, r), b: w.b });
            }
            id
        });
        self.picked = [id].into();
        (self.wire, self.joint) = (None, None);
        id
    }
    fn free_spot(&self) -> Pos2 {
        let mut c = self.to_model(self.canvas.center());
        while self.sys().blocks.values().any(|b| rect(b.pos).expand(12.0).contains(c)) {
            c += vec2(40.0, 40.0);
        }
        c
    }
    /// The chosen blocks and the lines between them, as text for the clipboard.
    fn copy(&self) -> Option<String> {
        if self.picked.is_empty() && self.noted.is_empty() {
            return None;
        }
        let s = self.sys();
        let mut m = Model::new("clipboard");
        m.root.blocks = s.blocks.iter().filter(|b| self.picked.contains(b.0)).map(|(i, b)| (*i, b.clone())).collect();
        m.root.lines = s.lines.iter().filter(|l| self.picked.contains(&l.from.0) && self.picked.contains(&l.to.0)).copied().collect();
        (m.root.signals, m.root.routes, m.root.bends) = (s.signals.clone(), s.routes.clone(), s.bends.clone());
        m.root.wires = s.wires.iter().filter(|w| self.picked.contains(&w.a.0) && self.picked.contains(&w.b.0)).copied().collect();
        m.root.notes = self.noted.iter().filter_map(|i| s.notes.get(*i)).cloned().collect();
        m.root.clean();
        Some(mdl::write(&m))
    }
    fn paste(&mut self, text: &str) {
        if !text.trim_start().starts_with("Model") {
            return;
        }
        let Ok((m, _)) = mdl::read(text) else { return };
        let ids = self.change(|s| {
            // Move away until nothing is covered exactly.
            let mut d = 0.0;
            while m.root.blocks.values().any(|b| s.blocks.values().any(|q| (q.pos[0] - b.pos[0] - d).abs() < 2.0 && (q.pos[1] - b.pos[1] - d).abs() < 2.0)) {
                d += 20.0;
            }
            let mut ids = BTreeMap::new();
            for (i, b) in &m.root.blocks {
                let mut b = b.clone();
                b.move_to(b.pos[0] + d, b.pos[1] + d);
                ids.insert(*i, s.add(b));
            }
            for l in &m.root.lines {
                let to = (ids[&l.to.0], l.to.1);
                let _ = s.connect(Line { from: (ids[&l.from.0], l.from.1), to });
                if let Some(r) = m.root.routes.get(&l.to) {
                    s.routes.insert(to, r.iter().map(|q| [q[0] + d, q[1] + d]).collect());
                }
            }
            for w in &m.root.wires {
                let pin = |p: Pin| (ids[&p.0], p.1, p.2);
                if s.join(Wire { a: pin(w.a), b: pin(w.b) }).is_ok() {
                    if let Some(r) = m.root.bends.get(&(w.a, w.b)) {
                        s.bends.insert((pin(w.a), pin(w.b)), r.iter().map(|q| [q[0] + d, q[1] + d]).collect());
                    }
                }
            }
            for ((b, i), g) in &m.root.signals {
                if let Some(b) = ids.get(b) {
                    s.signals.insert((*b, *i), g.clone());
                }
            }
            s.clean();
            for n in &m.root.notes {
                s.notes.push(Note { pos: [n.pos[0] + d + 10.0, n.pos[1] + d + 10.0, n.pos[2] + d + 10.0, n.pos[3] + d + 10.0], ..n.clone() });
            }
            ids
        });
        self.picked = ids.into_values().collect();
        (self.wire, self.joint) = (None, None);
    }
    fn flip(&mut self) {
        let ids = self.picked.clone();
        self.change(|s| ids.iter().filter_map(|i| s.blocks.get_mut(i).map(|b| b.flip = !b.flip)).count());
    }
    /// A quarter turn to the right about the middle of each block.
    fn rotate(&mut self) {
        let ids = self.picked.clone();
        self.change(|s| {
            for i in &ids {
                if let Some(b) = s.blocks.get_mut(i) {
                    b.rot = (b.rot + 1) % 4;
                    let (cx, cy, w, h) = ((b.pos[0] + b.pos[2]) / 2.0, (b.pos[1] + b.pos[3]) / 2.0, b.pos[2] - b.pos[0], b.pos[3] - b.pos[1]);
                    b.pos = [cx - h / 2.0, cy - w / 2.0, cx + h / 2.0, cy + w / 2.0];
                }
            }
            // Corners laid for other sides of the block make no sense any more.
            let own: Vec<(u32, usize)> = s.lines.iter().filter(|l| ids.contains(&l.from.0) || ids.contains(&l.to.0)).map(|l| l.to).collect();
            own.iter().for_each(|k| { s.routes.remove(k); });
            s.bends.retain(|k, _| !ids.contains(&k.0 .0) && !ids.contains(&k.1 .0));
        });
    }
    /// Leave blocks out of the simulation, or pass their input through; again to undo.
    fn comment(&mut self, how: &str) {
        let ids = self.picked.clone();
        let on = ids.iter().filter_map(|i| self.sys().blocks.get(i)).any(|b| b.get("Commented") != how);
        self.change(|s| ids.iter().filter_map(|i| s.blocks.get_mut(i).map(|b| b.set("Commented", if on { how } else { "off" }))).count());
    }
    /// Give the chosen blocks a setting.
    fn set_all(&mut self, n: &str, v: &str) {
        let ids = self.picked.clone();
        self.change(|s| ids.iter().filter_map(|i| s.blocks.get_mut(i).map(|b| b.set(n, v))).count());
    }
    fn add_note(&mut self, text: &str, pos: [f64; 4], area: bool) {
        let i = self.sys().notes.len();
        self.change(|s| s.notes.push(Note { text: text.into(), pos, area }));
        if i < self.sys().notes.len() {
            self.picked.clear();
            self.noted = [i].into();
        }
    }
    /// An area around the chosen blocks, or in the middle of the view.
    fn add_area(&mut self) {
        let r = self.picked.iter().filter_map(|i| self.sys().blocks.get(i)).map(|b| rect(b.pos)).reduce(|a, b| a.union(b));
        let r = r.map_or_else(|| Rect::from_center_size(self.to_model(self.canvas.center()), vec2(200.0, 120.0)), |r| Rect::from_min_max(r.min - vec2(25.0, 35.0), r.max + vec2(25.0, 30.0)));
        self.add_note("Area", [r.min.x, r.min.y, r.max.x, r.max.y].map(|v| snap(v as f64)), true);
    }
    fn subsystem(&mut self) {
        let ids: Vec<u32> = self.picked.iter().copied().collect();
        if let Some(i) = self.change(|s| s.group(&ids)) {
            self.picked = [i].into();
            (self.wire, self.joint) = (None, None);
        }
    }
    fn nudge(&mut self, d: Vec2) {
        let (ids, notes) = (self.picked.clone(), self.noted.clone());
        self.change(|s| {
            for i in &ids {
                if let Some(b) = s.blocks.get_mut(i) {
                    b.move_to(b.pos[0] + d.x as f64, b.pos[1] + d.y as f64);
                }
            }
            for l in s.lines.iter().filter(|l| ids.contains(&l.from.0) && ids.contains(&l.to.0)) {
                s.routes.get_mut(&l.to).into_iter().flatten().for_each(|q| *q = [q[0] + d.x as f64, q[1] + d.y as f64]);
            }
            for (_, r) in s.bends.iter_mut().filter(|b| ids.contains(&b.0 .0 .0) && ids.contains(&b.0 .1 .0)) {
                r.iter_mut().for_each(|q| *q = [q[0] + d.x as f64, q[1] + d.y as f64]);
            }
            for n in s.notes.iter_mut().enumerate().filter(|n| notes.contains(&n.0)) {
                let p = &mut n.1.pos;
                *p = [p[0] + d.x as f64, p[1] + d.y as f64, p[2] + d.x as f64, p[3] + d.y as f64];
            }
        });
    }
    /// Do what a double click on a block means.
    fn open(&mut self, id: u32, busy: bool) {
        let Some(b) = self.sys().blocks.get(&id) else { return };
        let code = b.get("OpenFcn").trim().to_string();
        if !code.is_empty() {
            if !busy {
                self.acts.push(Act::Command(code));
            }
            return;
        }
        match b.kind.as_str() {
            "SubSystem" if b.mask.as_ref().is_none_or(|m| m.params.is_empty()) => self.look_inside(id),
            "Chart" => self.look_inside(id),
            "Scope" | "XYGraph" => {
                let p = block_path(&self.path(), b);
                if !busy {
                    self.acts.push(Act::Scope(p));
                } else if self.running {
                    self.control.wanted.lock().unwrap().push(p);
                }
            }
            "ModelReference" if !b.get("ModelName").is_empty() => {
                if !busy {
                    let n = b.get("ModelName").replace('\'', "''");
                    self.acts.push(Act::Command(format!("open_system('{n}')")));
                }
            }
            "ManualSwitch" => {
                let to = if b.get("sw") == "0" { "1" } else { "0" };
                self.change(|s| s.blocks.get_mut(&id).map(|b| b.set("sw", to)));
            }
            _ => self.parameters(id, false),
        }
    }
    fn look_inside(&mut self, id: u32) {
        let Some(b) = self.sys().blocks.get(&id) else { return };
        if b.kind == "Chart" {
            self.chart = Some(View::new(id, b.get("Chart")));
        } else if b.sub.is_some() {
            self.at.push(id);
            self.enter();
        }
    }
    fn set_name(&mut self, id: u32, name: &str) -> bool {
        let n = name.trim();
        if n.is_empty() || self.sys().find(n).is_some_and(|x| x != id) {
            return false;
        }
        self.change(|s| {
            if let Some(b) = s.blocks.get_mut(&id) {
                b.name = n.into();
            }
        });
        true
    }

    // ---- the window ----

    pub fn ui(&mut self, ui: &mut Ui, busy: bool) -> Vec<Act> {
        let s = skin(ui.visuals().dark_mode);
        let uid = self.uid;
        if self.running || self.link() == Some(true) {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            let v = self.control.values.lock().unwrap();
            self.displays.extend(v.0.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        egui::Panel::top(egui::Id::unique(("model_top", uid))).frame(egui::Frame::NONE).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.ribbon(ui, busy);
            self.trail(ui);
        });
        egui::Panel::bottom(egui::Id::unique(("model_status", uid))).frame(egui::Frame::NONE.fill(s.bar).inner_margin(egui::Margin::symmetric(8, 3))).show(ui, |ui| {
            if !self.error.is_empty() {
                ui.horizontal(|ui| {
                    if ui.small_button("Dismiss").clicked() {
                        self.error.clear();
                    }
                    let red = if ui.visuals().dark_mode { Color32::from_rgb(0xff, 0x8a, 0x80) } else { Color32::from_rgb(0xb3, 0x1b, 0x1b) };
                    ui.add(egui::Label::new(RichText::new(&self.error).color(red)).wrap());
                });
            }
            ui.horizontal(|ui| {
                let why = self.control.halted.lock().unwrap().clone();
                if self.paused() && !why.is_empty() {
                    ui.weak(why);
                }
                ui.weak(if self.paused() { "Paused" } else if self.running { "Running…" } else if self.link() == Some(true) { "The program runs…" } else if self.link().is_some() { "Connected" } else if busy { "Waiting for the command window…" } else { "Ready" });
                if self.running || self.link() == Some(true) {
                    ui.weak(format!("T = {}", blocks::number(f64::from_bits(self.control.time.load(Relaxed)))));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(self.model.get("Solver").unwrap_or("").to_string());
                    ui.weak(format!("{:.0}%", self.zoom * 100.0));
                });
            });
        });
        if self.side != Side::Nothing {
            egui::Panel::left(egui::Id::unique(("model_library", uid))).frame(panels::frame(ui)).default_size(210.0).size_range(130.0..=420.0).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if panels::title(ui, if self.side == Side::Library { "Library Browser" } else { "Model Explorer" }, "", true) {
                    self.side = Side::Nothing;
                } else if self.side == Side::Library {
                    self.library_ui(ui);
                } else {
                    self.explorer(ui);
                }
            });
        }
        egui::CentralPanel::default().frame(panels::frame(ui)).show(ui, |ui| match self.chart.take() {
            Some(c) => self.chart_ui(ui, c, busy),
            None => self.canvas_ui(ui, busy),
        });
        self.dialogs(ui);
        self.place(ui);
        if ui.input(|i| i.viewport().close_requested()) {
            if self.model.dirty {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.ask = true;
            } else {
                self.acts.push(Act::Close(false));
            }
        }
        std::mem::take(&mut self.acts)
    }
    fn paused(&self) -> bool {
        self.running && self.control.running.load(Relaxed) && self.control.pause.load(Relaxed)
    }
    /// Take one step: of the simulation that is held, or the first one of a new one.
    fn forward(&mut self) {
        self.control.steps.fetch_add(1, Relaxed);
        if !self.running {
            self.acts.push(Act::Run);
        }
    }
    fn chart_ui(&mut self, ui: &mut Ui, mut c: View, busy: bool) {
        let Some(b) = self.sys().blocks.get(&c.id) else { return };
        let path = block_path(&self.path(), b);
        // States of an atomic subchart are known to the chart around it.
        let (mut p, mut pre) = (path.as_str(), String::new());
        let active: Vec<String> = {
            let v = self.control.values.lock().unwrap();
            loop {
                if let Some(a) = v.1.get(p) {
                    break a.iter().filter_map(|s| s.strip_prefix(&pre)).map(String::from).collect();
                }
                let Some((a, b)) = p.rsplit_once('/') else { break vec![] };
                (p, pre) = (a, format!("{b}.{pre}"));
            }
        };
        self.keys(ui, None, busy);
        let new = c.ui(ui, &active);
        let (id, enter) = (c.id, c.enter.take());
        self.chart = Some(c);
        if let Some(t) = new {
            self.change(|s| {
                if let Some(b) = s.blocks.get_mut(&id) {
                    b.set("Chart", &t);
                }
                s.tidy();
            });
        }
        let inner = enter.and_then(|n| self.sys().blocks.get(&id)?.sub.as_ref()?.blocks.iter().find(|x| x.1.name == n).map(|x| *x.0));
        if let Some(i) = inner {
            self.at.push(id);
            self.look_inside(i);
        }
    }
    /// Ask before losing changes, or close at once.
    #[cfg(test)]
    pub fn close(&mut self) {
        self.ask = self.model.dirty;
    }

    fn ribbon(&mut self, ui: &mut Ui, busy: bool) {
        let l = look(ui);
        egui::Frame::NONE.fill(l.strip).inner_margin(egui::Margin { left: 6, right: 6, top: 4, bottom: 0 }).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let g = ui.painter().layout_no_wrap("SIMULATION".into(), FontId::proportional(12.5), l.text);
            let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 25.0), Sense::hover());
            ui.painter().rect_filled(r, egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, l.ribbon);
            ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
        });
        egui::Frame::NONE.fill(l.ribbon).inner_margin(egui::Margin { left: 2, right: 2, top: 4, bottom: 1 }).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::ScrollArea::horizontal().id_salt("model_ribbon").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.buttons(ui, busy);
                });
            });
        });
    }
    fn buttons(&mut self, ui: &mut Ui, busy: bool) {
        group(ui, "FILE", |ui| {
            if big(ui, Icon::Model, "New", true, "New model") {
                self.acts.push(Act::New);
            }
            if big(ui, Icon::Folder, "Open", !busy, "Open a model file") {
                self.acts.push(Act::Open);
            }
            big_menu(ui, Icon::Save, "Save", "Save the model", |ui| {
                if ui.button("Save model").clicked() {
                    self.acts.push(Act::Save(false));
                }
                if ui.button("Save model as…").clicked() {
                    self.acts.push(Act::Save(true));
                }
            });
        });
        group(ui, "LIBRARY", |ui| {
            if big(ui, Icon::Library, "Library|Browser", true, "Show or hide the blocks that can be added") {
                self.side = if self.side == Side::Library { Side::Nothing } else { Side::Library };
            }
            if big(ui, Icon::Table, "Model|Explorer", true, "Every diagram and block of the model (Ctrl+F to find one)") {
                self.side = if self.side == Side::Explorer { Side::Nothing } else { Side::Explorer };
            }
        });
        let any = !self.picked.is_empty();
        group(ui, "EDIT", |ui| {
            stack(ui, |ui| {
                if small(ui, Icon::Undo, "Undo", !self.undo.is_empty(), "Take back the last change") {
                    self.step(true);
                }
                if small(ui, Icon::Redo, "Redo", !self.redo.is_empty(), "Repeat the change taken back") {
                    self.step(false);
                }
            });
            if big(ui, Icon::Subsystem, "Create|Subsystem", any, "Put the selected blocks into a subsystem") {
                self.subsystem();
            }
            stack(ui, |ui| {
                if small(ui, Icon::Arrange, "Arrange", !self.sys().blocks.is_empty(), "Line the blocks up from left to right") {
                    self.change(|s| s.arrange());
                    self.fit = true;
                }
                if small(ui, Icon::Fit, "Fit View", true, "Show the whole diagram (Space)") {
                    self.fit = true;
                }
            });
        });
        group(ui, "PREPARE", |ui| {
            if big(ui, Icon::Settings, "Model|Settings", true, "Solver, step size, tolerances, data and callbacks (Ctrl+E)") {
                self.configure();
            }
            big_menu(ui, Icon::Page, "Notes", "Text and areas on the canvas", |ui| {
                if ui.button("Add text").clicked() {
                    let c = self.free_spot();
                    let (w, h) = extent("Text");
                    self.add_note("Text", [c.x as f64, c.y as f64, c.x as f64 + w, c.y as f64 + h], false);
                    self.write = self.noted.first().map(|i| (*i, "Text".into(), true));
                }
                if ui.button("Add area").clicked() {
                    self.add_area();
                }
            });
            big_menu(ui, Icon::Layout, "Display", "What is written next to the lines", |ui| {
                let before = (self.show.dims, self.show.kinds, self.show.rates);
                ui.checkbox(&mut self.show.dims, "Signal dimensions");
                ui.checkbox(&mut self.show.kinds, "Port data types");
                ui.checkbox(&mut self.show.rates, "Sample times and their colours");
                ui.checkbox(&mut self.show.grid, "Grid");
                // Known once the model has been built.
                if before != (self.show.dims, self.show.kinds, self.show.rates) && !busy {
                    self.compile();
                }
            });
        });
        group(ui, "SIMULATE", |ui| {
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Stop Time").size(12.0));
                ui.add_space(3.0);
                let mut t = self.model.get("StopTime").unwrap_or("10").to_string();
                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(64.0));
                r.clone().accessible_name("Stop time");
                if r.changed() {
                    let b = self.snapshot();
                    self.model.set("StopTime", &t);
                    self.changed(b);
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !busy {
                    self.acts.push(Act::Run);
                }
            });
            ui.add_space(6.0);
            if self.paused() {
                if big(ui, Icon::Run, "Continue", true, "Go on with the simulation (Ctrl+T)") {
                    self.control.pause.store(false, Relaxed);
                }
            } else if self.running && self.control.running.load(Relaxed) {
                if big(ui, Icon::RunSection, "Pause", true, "Hold the simulation (Ctrl+T)") {
                    self.control.pause.store(true, Relaxed);
                }
            } else if big(ui, Icon::Run, "Run", !busy && self.link() != Some(true), "Run the simulation (Ctrl+T)") {
                self.acts.push(Act::Run);
            }
            if self.model.get("SimulationMode") == Some("external") {
                let on = self.link().is_some();
                if big(ui, Icon::Import, if on { "Disconnect" } else { "Connect" }, !busy, if on { "End the connection to the program" } else { "Connect to the generated program of the model; without one on this computer it is built and started" }) {
                    self.simulation(if on { "disconnect" } else { "connect" });
                }
            } else if big(ui, Icon::Forward, "Step|Forward", self.paused() || !busy, "Go one step further and hold") {
                self.forward();
            }
            if big(ui, Icon::Stop, "Stop", self.running || self.link() == Some(true), "Stop the simulation") {
                if self.link() == Some(true) && !self.running {
                    self.simulation("stop");
                } else {
                    self.acts.push(Act::Stop);
                }
            }
        });
        let mut scopes = vec![];
        collect_scopes(&self.model.name, &self.model.root, &mut scopes);
        group(ui, "RESULTS", |ui| {
            if big(ui, Icon::Scope, "Open|Scopes", !busy && !scopes.is_empty(), "Show the signals of every scope from the last run") {
                self.acts.extend(scopes.into_iter().map(Act::Scope));
            }
        });
        group(ui, "CODE", |ui| {
            if big(ui, Icon::Code, "Code", !busy, "Generate C or Rust code from the model into the current folder, build it if there is a compiler, and show it") {
                self.generate();
            }
        });
    }
    fn configure(&mut self) {
        self.settings = Some(CONFIG.iter().map(|p| self.model.get(p.name).unwrap_or("").to_string()).collect());
    }
    /// Build the model without running it, to see its errors and what its lines carry.
    fn compile(&mut self) {
        self.simulation("update");
    }
    fn simulation(&mut self, what: &str) {
        self.error.clear();
        self.acts.push(Act::Command(format!("set_param('{}', 'SimulationCommand', '{what}')", self.model.name)));
    }
    /// Whether a program is connected in external mode, and if it runs.
    fn link(&self) -> Option<bool> {
        self.control.links.lock().unwrap().get(&self.model.name).copied()
    }
    /// Names of the diagrams around this one; each can be clicked.
    fn trail(&mut self, ui: &mut Ui) {
        let l = look(ui);
        let mut go = None;
        egui::Frame::NONE.fill(l.ribbon).inner_margin(egui::Margin { left: 4, right: 6, top: 3, bottom: 3 }).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range().expand(6.0), r.min.y - 3.0, Stroke::new(1.0, l.line));
            ui.horizontal(|ui| {
                ui.set_min_width(ui.available_width());
                if small(ui, Icon::Up, "", !self.at.is_empty() || self.chart.is_some(), "Go to the diagram around this one") {
                    go = Some(if self.chart.is_some() { self.at.len() } else { self.at.len() - 1 });
                }
                let mut s = &self.model.root;
                let mut names = vec![self.model.name.clone()];
                for i in &self.at {
                    let Some(b) = s.blocks.get(i) else { break };
                    names.push(b.name.clone());
                    s = b.sub.as_ref().unwrap_or(s);
                }
                if let Some(b) = self.chart.as_ref().and_then(|c| s.blocks.get(&c.id)) {
                    names.push(b.name.clone());
                }
                for (i, n) in names.iter().enumerate() {
                    if i > 0 {
                        ui.weak("›");
                    }
                    let r = ui.selectable_label(i + 1 == names.len(), n);
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Diagram {n}")));
                    if r.clicked() {
                        go = Some(i);
                    }
                }
            });
        });
        if go == Some(self.at.len()) {
            if let Some(c) = self.chart.take() {
                self.picked = [c.id].into();
                self.around();
            }
        } else if let Some(n) = go.filter(|n| *n < self.at.len()) {
            let from = self.at[n];
            self.at.truncate(n);
            self.enter();
            self.picked = [from].into();
        }
    }

    fn library_ui(&mut self, ui: &mut Ui) {
        egui::Frame::NONE.inner_margin(6).show(ui, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search blocks").desired_width(f32::INFINITY));
            r.accessible_name("Search blocks");
        });
        egui::ScrollArea::vertical().id_salt("library").auto_shrink(false).show(ui, |ui| {
            if !self.search.trim().is_empty() {
                let v = search(&self.search);
                if v.is_empty() {
                    ui.weak("  No block matches.");
                }
                for s in v {
                    self.entry(ui, s);
                }
                return;
            }
            for (i, g) in GROUPS.iter().enumerate() {
                egui::CollapsingHeader::new(*g).default_open(i == 0).show_unindented(ui, |ui| {
                    if i == 0 {
                        COMMON.iter().filter_map(|k| entries().iter().find(|e| e.block.kind == *k)).for_each(|s| self.entry(ui, s));
                    } else {
                        entries().iter().filter(|s| s.group == *g).for_each(|s| self.entry(ui, s));
                    }
                });
            }
        });
    }
    fn entry(&mut self, ui: &mut Ui, s: &'static Entry) {
        let k = skin(ui.visuals().dark_mode);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s.name));
        if !ui.is_rect_visible(r) {
            return;
        }
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(r, 0.0, k.hover);
        }
        let size = rect(s.block.pos).size();
        let z = (44.0 / size.x).min(28.0 / size.y).min(1.0);
        blocks::draw(ui.painter(), Rect::from_center_size(pos2(r.min.x + 32.0, r.center().y), size * z), &s.block, z, k.text, k.paper, None);
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.text(pos2(r.min.x + 64.0, r.center().y), Align2::LEFT_CENTER, s.name, FontId::proportional(12.5), k.text);
        if resp.drag_started() {
            self.placing = Some(s);
        }
        if resp.double_clicked() || resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let c = self.free_spot();
            self.insert(&s.block, c);
        }
        resp.on_hover_text(format!("{}\nDrag it into the diagram, or double-click.", s.about));
    }
    /// Follow a block dragged out of the library, and drop it.
    fn place(&mut self, ui: &mut Ui) {
        let Some(e) = self.placing else { return };
        let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        let over = at.filter(|p| self.canvas.contains(*p));
        if down {
            if let Some(p) = at {
                let k = skin(ui.visuals().dark_mode);
                let z = self.zoom;
                let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("placing", self.uid))));
                blocks::draw(&q, Rect::from_center_size(p, rect(e.block.pos).size() * z), &e.block, z, k.accent, k.paper, None);
            }
        } else {
            self.placing = None;
            if let Some(p) = over {
                let p = self.to_model(p);
                self.insert(&e.block, p);
            }
        }
    }

    // ---- the canvas ----

    fn to_model(&self, p: Pos2) -> Pos2 {
        ((p - self.canvas.min) / self.zoom + self.origin).to_pos2()
    }
    fn to_screen(&self, p: Pos2) -> Pos2 {
        self.canvas.min + (p.to_vec2() - self.origin) * self.zoom
    }
    /// Screen position of a block's centre or port, for tests.
    #[cfg(test)]
    pub fn spot(&self, name: &str, port: Option<(bool, usize)>) -> Pos2 {
        let b = &self.sys().blocks[&self.sys().find(name).unwrap_or_else(|| panic!("no block {name}"))];
        self.to_screen(match port {
            None => rect(b.pos).center(),
            Some((true, i)) => p2(b.out_at(i)),
            Some((false, i)) => p2(b.in_at(i)),
        })
    }
    #[cfg(test)]
    pub fn pin_spot(&self, name: &str, right: bool, n: usize) -> Pos2 {
        let b = &self.sys().blocks[&self.sys().find(name).unwrap_or_else(|| panic!("no block {name}"))];
        self.to_screen(p2(b.conn_at(right, n)))
    }
    #[cfg(test)]
    pub fn look_at(&mut self, c: Pos2, zoom: f32) {
        self.zoom = zoom;
        self.origin = c.to_vec2() - self.canvas.size() / 2.0 / zoom;
    }
    #[cfg(test)]
    pub fn chart_spot(&self, state: &str) -> Rect {
        self.chart.as_ref().expect("no chart is open").spot(state)
    }
    #[cfg(test)]
    pub fn chart_middle(&self, k: usize) -> Pos2 {
        self.chart.as_ref().expect("no chart is open").middle(k)
    }
    fn hit(&self, p: Pos2) -> Hit {
        let s = self.sys();
        let tol = 7.0 / self.zoom;
        if let (1, Some(id)) = (self.picked.len(), self.picked.first()) {
            if let Some(b) = s.blocks.get(id) {
                if let Some(c) = corners(rect(b.pos)).iter().position(|c| c.distance(p) < 5.0 / self.zoom) {
                    return Hit::Corner(*id, c);
                }
            }
        }
        // Ports reach further outside the block than inside.
        let near = |b: &Block, q: Pos2| q.distance(p) < if rect(b.pos).contains(p) { tol.min(6.0) } else { tol * 1.4 };
        for (id, b) in s.blocks.iter().rev() {
            if let Some(i) = (0..b.ports().1).find(|i| near(b, p2(b.out_at(*i)))) {
                return Hit::Port(End::Out(*id, i));
            }
            if let Some(i) = (0..b.inputs()).find(|i| near(b, p2(b.in_at(*i))) && !s.lines.iter().any(|l| l.to == (*id, *i))) {
                return Hit::Port(End::In(*id, i));
            }
        }
        for (id, b) in s.blocks.iter().rev() {
            if let Some(p) = pins(*id, b).find(|p| near(b, p2(b.conn_at(p.1, p.2)))) {
                return Hit::Port(End::Phys(p));
            }
        }
        for (id, b) in s.blocks.iter().rev() {
            let r = rect(b.pos);
            // Thin bars need a wider target.
            if r.expand(if r.width() < 12.0 { 4.0 } else { 1.0 }).contains(p) {
                return Hit::Block(*id);
            }
        }
        for (id, b) in s.blocks.iter().rev() {
            let r = rect(b.pos);
            let w = (b.name.chars().count() as f32 * 5.5).max(20.0);
            if Rect::from_center_size(pos2(r.center().x, r.max.y + 9.0), vec2(w, 13.0)).contains(p) {
                return Hit::Name(*id);
            }
        }
        for (i, n) in s.notes.iter().enumerate().rev() {
            if self.noted.len() == 1 && self.noted.contains(&i) && n.area {
                if let Some(c) = corners(rect(n.pos)).iter().position(|c| c.distance(p) < 6.0 / self.zoom) {
                    return Hit::NoteCorner(i, c);
                }
            }
            if !n.area && note_rect(n).contains(p) {
                return Hit::Note(i);
            }
        }
        let l = s.lines.iter().filter_map(|l| Some((distance(p, &path_of(s, l)?), l))).filter(|x| x.0 < tol).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(l) = l {
            return Hit::Line(*l.1);
        }
        let l = s.wires.iter().filter_map(|w| Some((distance(p, &path_of_wire(s, w)?), w))).filter(|x| x.0 < tol).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(l) = l {
            return Hit::Joint(*l.1);
        }
        // An area is taken by its border or its title; inside it other things can be chosen.
        let on = |n: &Note| {
            let r = rect(n.pos);
            r.expand(tol / 2.0).contains(p) && (!r.shrink(tol).contains(p) || Rect::from_min_size(r.min, vec2(extent(&n.text).0 as f32 + 8.0, 18.0)).contains(p))
        };
        s.notes.iter().rposition(|n| n.area && on(n)).map_or(Hit::Nothing, Hit::Note)
    }
    fn fit_view(&mut self) {
        let s = self.sys();
        let all = s.blocks.values().map(|b| rect(b.pos)).chain(s.notes.iter().map(note_rect)).chain(s.routes.values().chain(s.bends.values()).flatten().map(|q| Rect::from_min_size(p2((q[0], q[1])), Vec2::ZERO))).reduce(|a, b| a.union(b));
        let Some(r) = all else {
            (self.zoom, self.origin) = (1.0, Vec2::ZERO);
            return;
        };
        let r = r.expand2(vec2(50.0, 40.0));
        self.zoom = (self.canvas.width() / r.width()).min(self.canvas.height() / r.height()).clamp(0.2, 1.5);
        self.origin = r.center().to_vec2() - self.canvas.size() / self.zoom / 2.0;
    }
    fn canvas_ui(&mut self, ui: &mut Ui, busy: bool) {
        let (r, resp) = ui.allocate_exact_size(ui.available_size().max(Vec2::splat(50.0)), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Diagram"));
        self.canvas = r;
        if self.fit {
            self.fit = false;
            self.fit_view();
        }
        self.pointer(ui, &resp, busy);
        self.keys(ui, Some(&resp), busy);
        let id = resp.id;
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        }
        self.paint(ui, &resp);
        self.name_field(ui);
        self.text_fields(ui);
        self.quick_insert(ui);
        resp.context_menu(|ui| self.context(ui, busy));
    }
    fn pointer(&mut self, ui: &mut Ui, resp: &egui::Response, busy: bool) {
        if resp.contains_pointer() {
            let (scroll, z, at) = ui.input(|i| (i.smooth_scroll_delta(), i.zoom_delta(), i.pointer.hover_pos()));
            self.origin -= scroll / self.zoom;
            if let (true, Some(p)) = (z != 1.0, at) {
                // The point under the pointer stays where it is.
                let m = self.to_model(p);
                self.zoom = (self.zoom * z).clamp(0.2, 5.0);
                self.origin = m.to_vec2() - (p - self.canvas.min) / self.zoom;
            }
        }
        let add = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let press = ui.input(|i| i.pointer.press_origin()).map(|p| self.to_model(p));
        let now = resp.interact_pointer_pos().map(|p| self.to_model(p));
        if resp.drag_started() || resp.clicked() || resp.secondary_clicked() || resp.double_clicked() {
            resp.request_focus();
        }
        if resp.drag_started_by(PointerButton::Middle) || resp.drag_started_by(PointerButton::Secondary) {
            // The right button pulls a branch out of a line.
            self.drag = match press.map(|p| self.hit(p)) {
                Some(Hit::Line(l)) if resp.drag_started_by(PointerButton::Secondary) => Drag::Wire(End::Out(l.from.0, l.from.1)),
                Some(Hit::Joint(w)) if resp.drag_started_by(PointerButton::Secondary) => Drag::Wire(End::Phys(w.a)),
                _ => Drag::Pan,
            };
        } else if let (true, Some(p)) = (resp.drag_started_by(PointerButton::Primary), press) {
            self.begin(p, add);
        }
        if let (true, Some(p)) = (resp.dragged(), now) {
            match &mut self.drag {
                Drag::Pan => self.origin -= resp.drag_delta() / self.zoom,
                Drag::Move { grab, start, notes, bends, .. } => {
                    let d = p - *grab;
                    // Snap the first block; the others keep their distance to it.
                    let (dx, dy) = start.first().map(|s| s.1).or(notes.first().map(|s| s.1)).map_or((0.0, 0.0), |s| (snap(s[0] + d.x as f64) - s[0], snap(s[1] + d.y as f64) - s[1]));
                    let (start, notes, bends) = (start.clone(), notes.clone(), bends.clone());
                    let s = self.sys_mut();
                    for (i, q) in start {
                        if let Some(b) = s.blocks.get_mut(&i) {
                            b.move_to(q[0] + dx, q[1] + dy);
                        }
                    }
                    for (i, q) in notes {
                        if let Some(n) = s.notes.get_mut(i) {
                            n.pos = [q[0] + dx, q[1] + dy, q[2] + dx, q[3] + dy];
                        }
                    }
                    for (k, v) in bends {
                        lay(s, k, v.iter().map(|q| [q[0] + dx, q[1] + dy]).collect());
                    }
                }
                Drag::Piece { lines, .. } => {
                    let to = pos2(snap(p.x as f64) as f32, snap(p.y as f64) as f32);
                    let new: Vec<_> = lines.iter().map(|(l, v, i)| (*l, corners_of(&pull(v, *i, to)))).collect();
                    let s = self.sys_mut();
                    for (k, v) in new {
                        lay(s, k, v[1..v.len().max(2) - 1].iter().map(|q| [q.x as f64, q.y as f64]).collect());
                    }
                }
                Drag::Stretch { note, corner, .. } => {
                    let (i, c) = (*note, *corner);
                    let (x, y) = (snap(p.x as f64), snap(p.y as f64));
                    if let Some(n) = self.sys_mut().notes.get_mut(i) {
                        if c % 2 == 0 { n.pos[0] = x.min(n.pos[2] - 40.0) } else { n.pos[2] = x.max(n.pos[0] + 40.0) }
                        if c < 2 { n.pos[1] = y.min(n.pos[3] - 30.0) } else { n.pos[3] = y.max(n.pos[1] + 30.0) }
                    }
                }
                Drag::Resize { id, corner, .. } => {
                    let (id, c) = (*id, *corner);
                    let (x, y) = (snap(p.x as f64), snap(p.y as f64));
                    if let Some(b) = self.sys_mut().blocks.get_mut(&id) {
                        let min = if b.kind == "Mux" || b.kind == "Demux" { 5.0 } else { 15.0 };
                        if c % 2 == 0 { b.pos[0] = x.min(b.pos[2] - min) } else { b.pos[2] = x.max(b.pos[0] + min) }
                        if c < 2 { b.pos[1] = y.min(b.pos[3] - 10.0) } else { b.pos[3] = y.max(b.pos[1] + 10.0) }
                    }
                }
                _ => {}
            }
        }
        if resp.drag_stopped() {
            match std::mem::replace(&mut self.drag, Drag::None) {
                Drag::Move { before, .. } | Drag::Resize { before, .. } | Drag::Piece { before, .. } | Drag::Stretch { before, .. } => self.changed(before),
                Drag::Wire(e) => {
                    if let Some(p) = now {
                        self.finish_wire(e, p);
                    }
                }
                Drag::Band(a) => {
                    if let Some(p) = now {
                        let r = Rect::from_two_pos(a, p);
                        let ids: Vec<u32> = self.sys().blocks.iter().filter(|b| r.intersects(rect(b.1.pos))).map(|b| *b.0).collect();
                        self.picked.extend(ids);
                        let notes: Vec<usize> = self.sys().notes.iter().enumerate().filter(|n| if n.1.area { r.contains_rect(rect(n.1.pos)) } else { r.intersects(note_rect(n.1)) }).map(|n| n.0).collect();
                        self.noted.extend(notes);
                    }
                }
                _ => {}
            }
        }
        let Some(p) = now else { return };
        if resp.double_clicked() {
            match self.hit(p) {
                Hit::Name(i) => self.start_rename(i),
                Hit::Block(i) | Hit::Corner(i, _) | Hit::Port(End::Out(i, _) | End::In(i, _) | End::Phys((i, ..))) => self.open(i, busy),
                Hit::Line(l) => {
                    let t = self.sys().signals.get(&l.from).map_or(String::new(), |g| g.name.clone());
                    self.label = Some((l.from, t, true));
                }
                Hit::Note(i) | Hit::NoteCorner(i, _) => self.write = self.sys().notes.get(i).map(|n| (i, n.text.clone(), true)),
                Hit::Joint(_) => {}
                Hit::Nothing => self.quick = Some((p, String::new(), true)),
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            let h = self.hit(p);
            let secondary = resp.secondary_clicked();
            if secondary {
                self.menu = Some(p);
            }
            match h {
                Hit::Block(i) | Hit::Name(i) | Hit::Corner(i, _) | Hit::Port(End::Out(i, _) | End::In(i, _) | End::Phys((i, ..))) => {
                    if add && !secondary {
                        if !self.picked.remove(&i) {
                            self.picked.insert(i);
                        }
                    } else if !(secondary && self.picked.contains(&i)) {
                        self.picked = [i].into();
                        self.noted.clear();
                    }
                    (self.wire, self.joint) = (None, None);
                }
                Hit::Note(i) | Hit::NoteCorner(i, _) => {
                    if add && !secondary {
                        if !self.noted.remove(&i) {
                            self.noted.insert(i);
                        }
                    } else if !(secondary && self.noted.contains(&i)) {
                        self.noted = [i].into();
                        self.picked.clear();
                    }
                    (self.wire, self.joint) = (None, None);
                }
                Hit::Line(l) => {
                    self.noted.clear();
                    self.picked.clear();
                    (self.wire, self.joint) = (Some(l), None);
                }
                Hit::Joint(w) => {
                    self.noted.clear();
                    self.picked.clear();
                    (self.wire, self.joint) = (None, Some(w));
                }
                Hit::Nothing => {
                    self.noted.clear();
                    self.picked.clear();
                    (self.wire, self.joint) = (None, None);
                }
            }
        }
    }
    /// Start moving everything chosen, with what lies in chosen areas.
    fn lift(&self, p: Pos2, first: Option<u32>) -> Drag {
        let s = self.sys();
        let (mut ids, mut notes) = (self.picked.clone(), self.noted.clone());
        for n in self.noted.iter().filter_map(|i| s.notes.get(*i)).filter(|n| n.area) {
            let r = rect(n.pos);
            ids.extend(s.blocks.iter().filter(|b| r.contains_rect(rect(b.1.pos))).map(|b| *b.0));
            notes.extend(s.notes.iter().enumerate().filter(|q| r.contains_rect(note_rect(q.1))).map(|q| q.0));
        }
        let mut start: Vec<_> = ids.iter().filter_map(|i| Some((*i, s.blocks.get(i)?.pos))).collect();
        start.sort_by_key(|x| Some(x.0) != first);
        let bends = s.lines.iter().filter(|l| ids.contains(&l.from.0) && ids.contains(&l.to.0)).filter_map(|l| Some((Way::To(l.to), s.routes.get(&l.to)?.clone())))
            .chain(s.bends.iter().filter(|b| ids.contains(&b.0 .0 .0) && ids.contains(&b.0 .1 .0)).map(|b| (Way::Joint(Wire { a: b.0 .0, b: b.0 .1 }), b.1.clone()))).collect();
        Drag::Move { grab: p, start, notes: notes.iter().filter_map(|i| Some((*i, s.notes.get(*i)?.pos))).collect(), bends, before: self.snapshot() }
    }
    fn begin(&mut self, p: Pos2, add: bool) {
        self.drag = match self.hit(p) {
            Hit::Port(e) => Drag::Wire(e),
            // With Ctrl a line is branched; without, the piece under the pointer moves.
            Hit::Line(l) if add => Drag::Wire(End::Out(l.from.0, l.from.1)),
            Hit::Line(l) => {
                self.picked.clear();
                self.noted.clear();
                (self.wire, self.joint) = (Some(l), None);
                let s = self.sys();
                let v = path_of(s, &l).unwrap_or_default();
                let i = piece(&v, p);
                let same = |w: &[Pos2]| (0..w.len().saturating_sub(1)).find(|j| w[*j] == v[i] && w[j + 1] == v[i + 1]);
                // Branches that share the piece move with it.
                let lines = s.lines.iter().filter(|m| m.from == l.from).filter_map(|m| {
                    let w = path_of(s, m)?;
                    let j = same(&w)?;
                    Some((Way::To(m.to), w, j))
                }).collect();
                Drag::Piece { lines, before: self.snapshot() }
            }
            // A branch of a physical line starts at one of its ends.
            Hit::Joint(w) => {
                self.picked.clear();
                self.noted.clear();
                (self.wire, self.joint) = (None, Some(w));
                if add {
                    Drag::Wire(End::Phys(w.a))
                } else {
                    // Lines that share the piece move with it, whichever way they run.
                    let s = self.sys();
                    let v = path_of_wire(s, &w).unwrap_or_default();
                    let i = piece(&v, p);
                    let at = s.joined(w.a);
                    let lines = s.wires.iter().filter(|x| at.contains(&x.a)).filter_map(|x| {
                        let u = path_of_wire(s, x)?;
                        let j = (0..u.len().saturating_sub(1)).find(|j| (u[*j], u[j + 1]) == (v[i], v[i + 1]) || (u[j + 1], u[*j]) == (v[i], v[i + 1]))?;
                        Some((Way::Joint(*x), u, j))
                    }).collect();
                    Drag::Piece { lines, before: self.snapshot() }
                }
            }
            Hit::NoteCorner(note, corner) => Drag::Stretch { note, corner, before: self.snapshot() },
            Hit::Note(i) => {
                if !self.noted.contains(&i) {
                    if !add {
                        self.noted.clear();
                        self.picked.clear();
                    }
                    self.noted.insert(i);
                    (self.wire, self.joint) = (None, None);
                }
                self.lift(p, None)
            }
            Hit::Corner(id, corner) => Drag::Resize { id, corner, before: self.snapshot() },
            Hit::Block(i) | Hit::Name(i) => {
                if !self.picked.contains(&i) {
                    if !add {
                        self.noted.clear();
                        self.picked.clear();
                    }
                    self.picked.insert(i);
                    (self.wire, self.joint) = (None, None);
                }
                self.lift(p, Some(i))
            }
            Hit::Nothing => {
                if !add {
                    self.noted.clear();
                    self.picked.clear();
                    (self.wire, self.joint) = (None, None);
                }
                Drag::Band(p)
            }
        };
    }
    /// The line made by letting go of a wire at `p`.
    fn wire_to(&self, e: End, p: Pos2) -> Option<Line> {
        let s = self.sys();
        let free = |id: u32| (0..s.blocks[&id].inputs()).find(|i| !s.lines.iter().any(|l| l.to == (id, *i)));
        match (e, self.hit(p)) {
            (End::Out(b, i), Hit::Port(End::In(c, j))) | (End::In(c, j), Hit::Port(End::Out(b, i))) => Some(Line { from: (b, i), to: (c, j) }),
            // Anywhere on a block means its first open port.
            (End::Out(b, i), Hit::Block(c) | Hit::Corner(c, _)) => Some(Line { from: (b, i), to: (c, free(c)?) }),
            (End::In(c, j), Hit::Block(b) | Hit::Corner(b, _)) if s.blocks[&b].ports().1 > 0 => Some(Line { from: (b, 0), to: (c, j) }),
            // A line shares its signal.
            (End::In(c, j), Hit::Line(l)) => Some(Line { from: l.from, to: (c, j) }),
            _ => None,
        }
    }
    /// The physical line made by letting go of one at `p`, or why there is none.
    fn joint_to(&self, a: Pin, p: Pos2) -> Result<Option<Wire>, String> {
        let s = self.sys();
        let fits = |b: Pin| {
            let (x, y) = (self.model.domain(&self.at, a), self.model.domain(&self.at, b));
            let w = Wire { a, b };
            s.may_join(w).map_err(|e| e.msg).and_then(|_| if x == y || x == Dom::Any || y == Dom::Any { Ok(w) } else { Err(format!("Ports of different kinds cannot be connected: {} and {}.", x.name(), y.name())) })
        };
        match self.hit(p) {
            Hit::Port(End::Phys(b)) if b == a => Ok(None),
            Hit::Port(End::Phys(b)) => fits(b).map(Some),
            Hit::Joint(w) => fits(if w.a == a { w.b } else { w.a }).map(Some),
            // Anywhere on a block means its first open port of the same kind.
            Hit::Block(c) | Hit::Corner(c, _) if c != a.0 && s.blocks[&c].conns() != (0, 0) => {
                let mut e = None;
                for b in pins(c, &s.blocks[&c]).filter(|b| !s.wires.iter().any(|w| w.has(*b))) {
                    match fits(b) {
                        Ok(w) => return Ok(Some(w)),
                        Err(t) => e = e.or(Some(t)),
                    }
                }
                Err(e.unwrap_or_else(|| "All physical ports of the block are in use.".into()))
            }
            Hit::Port(End::In(..) | End::Out(..)) | Hit::Line(_) => Err(MIXED.into()),
            Hit::Block(c) if c != a.0 => Err(MIXED.into()),
            _ => Ok(None),
        }
    }
    fn finish_wire(&mut self, e: End, p: Pos2) {
        if let End::Phys(a) = e {
            match self.joint_to(a, p) {
                Ok(Some(w)) => {
                    self.error.clear();
                    let _ = self.change(|s| s.join(w));
                }
                Ok(None) => {}
                Err(t) => self.error = t,
            }
            return;
        }
        if matches!(self.hit(p), Hit::Port(End::Phys(_)) | Hit::Joint(_)) {
            self.error = MIXED.into();
        }
        if let Some(l) = self.wire_to(e, p) {
            self.change(|s| {
                let _ = s.connect(l);
            });
        }
    }
    fn keys(&mut self, ui: &mut Ui, resp: Option<&egui::Response>, busy: bool) {
        let c = Modifiers::COMMAND;
        let n = Modifiers::NONE;
        let hit = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        // These work wherever the focus is.
        if hit(c, Key::T) {
            if self.running {
                self.control.pause.fetch_xor(true, Relaxed);
            } else if !busy {
                self.acts.push(Act::Run);
            }
        }
        if hit(c, Key::E) {
            self.configure();
        }
        if hit(c, Key::D) && !busy {
            self.compile();
        }
        if hit(c, Key::F) {
            (self.side, self.find_now) = (Side::Explorer, true);
        }
        if hit(c, Key::S) {
            self.acts.push(Act::Save(false));
        }
        // The chart has its own keys, but shares the list of changes.
        let typing = ui.ctx().egui_wants_keyboard_input();
        if resp.is_none() && !typing {
            if hit(c | Modifiers::SHIFT, Key::Z) || hit(c, Key::Y) {
                self.step(false);
            } else if hit(c, Key::Z) {
                self.step(true);
            }
        }
        if !resp.is_some_and(|r| r.has_focus()) {
            return;
        }
        if hit(c | Modifiers::SHIFT, Key::X) {
            self.comment("on");
        }
        if hit(c | Modifiers::SHIFT, Key::Y) {
            self.comment("through");
        }
        if hit(c, Key::R) {
            self.rotate();
        }
        let one = (self.picked.len() == 1).then(|| *self.picked.first().unwrap());
        if let (true, Some(i)) = (hit(c, Key::U), one) {
            self.look_inside(i);
        }
        if let (true, Some(i)) = (hit(c, Key::M), one) {
            self.edit_mask(i);
        }
        if hit(c | Modifiers::SHIFT, Key::Z) || hit(c, Key::Y) {
            self.step(false);
        } else if hit(c, Key::Z) {
            self.step(true);
        }
        if hit(n, Key::Delete) || hit(n, Key::Backspace) {
            self.delete();
        }
        if hit(c, Key::A) {
            self.picked = self.sys().blocks.keys().copied().collect();
            self.noted = (0..self.sys().notes.len()).collect();
        }
        if hit(c, Key::G) && !self.picked.is_empty() {
            self.subsystem();
        }
        if hit(c, Key::I) {
            self.flip();
        }
        if hit(n, Key::Space) {
            self.fit = true;
        }
        if hit(n, Key::Escape) {
            if self.picked.is_empty() && self.wire.is_none() && self.joint.is_none() && self.noted.is_empty() && !self.at.is_empty() {
                let from = self.at.pop().unwrap();
                self.enter();
                self.picked = [from].into();
            }
            self.picked.clear();
            self.noted.clear();
            (self.wire, self.joint) = (None, None);
        }
        if hit(n, Key::Enter) && self.picked.len() == 1 {
            self.open(*self.picked.first().unwrap(), busy);
        }
        for (k, d) in [(Key::ArrowLeft, vec2(-1.0, 0.0)), (Key::ArrowRight, vec2(1.0, 0.0)), (Key::ArrowUp, vec2(0.0, -1.0)), (Key::ArrowDown, vec2(0.0, 1.0))] {
            if hit(n, k) && !(self.picked.is_empty() && self.noted.is_empty()) {
                self.nudge(d * GRID as f32);
            }
        }
        let ev: Vec<egui::Event> = ui.input(|i| i.events.iter().filter(|e| matches!(e, egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_))).cloned().collect());
        for e in ev {
            match e {
                egui::Event::Paste(t) => self.paste(&t),
                e => {
                    if let Some(t) = self.copy() {
                        ui.ctx().copy_text(t);
                        if e == egui::Event::Cut {
                            self.delete();
                        }
                    }
                }
            }
        }
    }
    fn paint(&self, ui: &Ui, resp: &egui::Response) {
        let k = skin(ui.visuals().dark_mode);
        let p = ui.painter().with_clip_rect(self.canvas.intersect(ui.clip_rect()));
        let (s, z) = (self.sys(), self.zoom);
        if s.blocks.is_empty() {
            p.text(self.canvas.center(), Align2::CENTER_CENTER, "Drag blocks here from the library,\nor double-click to add one by name.", FontId::proportional(14.0), k.weak);
        }
        if self.show.grid && z > 0.4 {
            let d = GRID as f32 * 4.0;
            let (a, b) = (self.to_model(self.canvas.min), self.to_model(self.canvas.max));
            for i in (a.x / d).ceil() as i64..=(b.x / d).floor() as i64 {
                for j in (a.y / d).ceil() as i64..=(b.y / d).floor() as i64 {
                    p.circle_filled(self.to_screen(pos2(i as f32 * d, j as f32 * d)), 0.8, k.weak.gamma_multiply(0.6));
                }
            }
        }
        let to = |r: Rect| Rect::from_min_max(self.to_screen(r.min), self.to_screen(r.max));
        for (i, n) in s.notes.iter().enumerate().filter(|n| n.1.area) {
            let (r, on) = (to(rect(n.pos)), self.noted.contains(&i));
            p.rect(r, 4.0 * z, k.accent.gamma_multiply(0.07), Stroke::new(if on { 1.8 } else { 1.0 }, if on { k.accent } else { k.accent.gamma_multiply(0.5) }), StrokeKind::Middle);
            p.text(r.min + vec2(6.0, 4.0) * z, Align2::LEFT_TOP, &n.text, FontId::proportional(11.5 * z), k.text);
            if on && self.noted.len() == 1 {
                for c in corners(r) {
                    p.rect(Rect::from_center_size(c, Vec2::splat(6.0)), 0.0, k.paper, Stroke::new(1.0, k.accent), StrokeKind::Middle);
                }
            }
        }
        let known = self.control.ports.lock().unwrap();
        let here = self.path();
        let info = |id: u32, i: usize| -> Option<&PortInfo> { known.get(&block_path(&here, s.blocks.get(&id)?))?.get(i) };
        let mut steps: Vec<f64> = if self.show.rates { known.iter().filter(|x| x.0.split('/').next() == Some(&self.model.name)).flat_map(|x| x.1).map(|i| i.step).filter(|t| *t > 0.0 && t.is_finite()).collect() } else { vec![] };
        steps.sort_by(f64::total_cmp);
        steps.dedup();
        let speed = |t: f64| -> Color32 {
            const FAST: [Color32; 6] = [Color32::from_rgb(214, 48, 48), Color32::from_rgb(40, 150, 60), Color32::from_rgb(50, 100, 220), Color32::from_rgb(20, 160, 175), Color32::from_rgb(215, 130, 20), Color32::from_rgb(140, 85, 40)];
            if t == 0.0 { k.text } else if t.is_infinite() { Color32::from_rgb(190, 60, 190) } else { FAST[steps.iter().position(|s| *s == t).unwrap_or(0) % 6] }
        };
        let paths: Vec<(&Line, Vec<Pos2>)> = s.lines.iter().filter_map(|l| Some((l, path_of(s, l)?))).collect();
        let screen = |v: &[Pos2]| -> Vec<Pos2> { v.iter().map(|q| self.to_screen(*q)).collect() };
        let width = (1.1 * z).clamp(0.8, 2.2);
        for (l, v) in &paths {
            let on = self.wire == Some(**l) || self.picked.contains(&l.from.0) && self.picked.contains(&l.to.0);
            let i = info(l.from.0, l.from.1);
            let c = if on { k.accent } else if let (true, Some(i)) = (self.show.rates, i) { speed(i.step) } else { k.text };
            let bus = i.is_some_and(|i| i.kind == "bus");
            // Lines with several elements are thicker, buses hollow.
            let w = width + if on { 1.0 } else { 0.0 } + if bus { 2.2 * z } else if i.is_some_and(|i| i.wide) { 0.9 * z } else { 0.0 };
            line(&p, &screen(v), w, c, z);
            if bus {
                let mut q = screen(v);
                if let [.., a, b] = &mut q[..] {
                    *b -= (*b - *a).normalized() * 7.0 * z;
                }
                p.add(Shape::line(q, Stroke::new((w - 2.0).max(0.6), k.paper)));
            }
        }
        // Physical lines have the colour of what they carry, and no arrow.
        let dark = ui.visuals().dark_mode;
        let mut kinds: BTreeMap<Pin, Dom> = BTreeMap::new();
        for q in s.wires.iter().map(|w| w.a) {
            if !kinds.contains_key(&q) {
                let d = self.model.domain(&self.at, q);
                kinds.extend(s.joined(q).into_iter().map(|q| (q, d)));
            }
        }
        let joints: Vec<(&Wire, Vec<Pos2>)> = s.wires.iter().filter_map(|w| Some((w, path_of_wire(s, w)?))).collect();
        for (w, v) in &joints {
            let on = self.joint == Some(**w) || self.picked.contains(&w.a.0) && self.picked.contains(&w.b.0);
            let c = if on { k.accent } else { blocks::parts::tint(kinds[&w.a], dark, k.text) };
            p.add(Shape::line(screen(v), Stroke::new(width + if on { 1.4 } else { 0.4 }, c)));
        }
        for (i, (a, v)) in joints.iter().enumerate() {
            for (b, w) in &joints[i + 1..] {
                for q in [a.a, a.b].into_iter().filter(|q| b.has(*q)) {
                    let from = |x: &Wire, v: &[Pos2]| -> Vec<Pos2> { if x.a == q { v.to_vec() } else { v.iter().rev().copied().collect() } };
                    if let Some(f) = fork(&from(a, v), &from(b, w)) {
                        p.circle_filled(self.to_screen(f), 2.6 * z.max(0.6), blocks::parts::tint(kinds[&q], dark, k.text));
                    }
                }
            }
        }
        // Names of signals, and what they carry, once for each source.
        let mut told = BTreeSet::new();
        for (l, v) in paths.iter().filter(|_| z > 0.35) {
            if !told.insert(l.from) {
                continue;
            }
            let long = v.windows(2).filter(|w| w[0].y == w[1].y).max_by(|a, b| (a[1] - a[0]).length().total_cmp(&(b[1] - b[0]).length()));
            let mid = long.map_or(v[0], |w| w[0] + (w[1] - w[0]) / 2.0);
            if let Some(g) = s.signals.get(&l.from) {
                if self.label.as_ref().is_none_or(|x| x.0 != l.from) {
                    p.text(self.to_screen(mid + vec2(0.0, 2.0)), Align2::CENTER_TOP, &g.name, FontId::proportional(9.5 * z), k.text);
                }
                if g.log {
                    // Waves above a line that is recorded.
                    let q = self.to_screen(mid - vec2(0.0, 5.0));
                    p.circle_filled(q, 1.6 * z, k.accent);
                    for r in [4.0, 7.0] {
                        for side in [-1.0f32, 1.0] {
                            p.add(Shape::line((-3..=3).map(|j| j as f32 * 0.25).map(|a| q + vec2(side * a.cos(), a.sin()) * r * z).collect(), Stroke::new(z.max(0.7), k.accent)));
                        }
                    }
                }
            }
            if let Some(i) = info(l.from.0, l.from.1) {
                let mut t = vec![];
                if self.show.dims && i.dims != "1" {
                    t.push(i.dims.clone());
                }
                if self.show.kinds {
                    t.push(i.kind.clone());
                }
                if self.show.rates {
                    t.push(if i.step == 0.0 { "cont".into() } else if i.step.is_infinite() { "const".into() } else { blocks::number(i.step) });
                }
                let d = s.blocks.get(&l.from.0).map_or(vec2(1.0, 0.0), |b| facing(b, v[0]));
                let (o, al) = if d.x < 0.0 { (vec2(-3.0, -2.0), Align2::RIGHT_BOTTOM) } else { (vec2(3.0, -2.0), Align2::LEFT_BOTTOM) };
                p.text(self.to_screen(v[0] + o), al, t.join(" "), FontId::proportional(8.5 * z), if self.show.rates { speed(i.step) } else { k.weak });
            }
        }
        for (i, (a, v)) in paths.iter().enumerate() {
            for (_, w) in paths[i + 1..].iter().filter(|b| b.0.from == a.from) {
                if let Some(q) = fork(v, w) {
                    p.circle_filled(self.to_screen(q), 2.6 * z.max(0.6), k.text);
                }
            }
        }
        let red = Color32::from_rgb(0xd6, 0x30, 0x30);
        for (id, b) in &s.blocks {
            let r = to(rect(b.pos));
            if !r.expand(60.0 * z).intersects(self.canvas) {
                continue;
            }
            let bp = block_path(&here, b);
            // A failed run names the block at fault.
            let bad = !self.error.is_empty() && (self.error.contains(&format!("'{bp}'")) || self.error.contains(&format!("'{bp}/")));
            if bad {
                p.rect_filled(r.expand(6.0 * z), 3.0, red.gamma_multiply(0.25));
            }
            // Default names of small round and bar blocks only add clutter.
            let plain = !b.on("ShowName") || ["Sum", "Mux", "Demux", "BusCreator", "BusSelector"].contains(&b.kind.as_str()) && b.name.trim_end_matches(|c: char| c.is_ascii_digit()).replace(' ', "") == b.kind;
            // A block has the colour of its output, or of its input when it has none.
            let own = info(*id, 0).or_else(|| s.lines.iter().find(|l| l.to == (*id, 0)).and_then(|l| info(l.from.0, l.from.1)));
            let ink = own.filter(|_| self.show.rates).map_or(k.text, |i| speed(i.step));
            blocks::draw(&p, r, b, z, if bad { red } else { ink }, k.paper, self.displays.get(&bp).map(|v| v.as_slice()));
            if z > 0.35 && !plain && self.rename.as_ref().is_none_or(|x| x.0 != *id) {
                p.text(pos2(r.center().x, r.max.y + 3.0 * z), Align2::CENTER_TOP, &b.name, FontId::proportional(10.0 * z), k.weak);
            }
            // Arrows mark ports that nothing is connected to.
            let mark = |q: Pos2, d: Vec2| {
                let (c, side) = (self.to_screen(q), vec2(-d.y, d.x));
                p.add(Shape::line(vec![c + (side * 3.5 - d * 2.0) * z, c + d * 2.5 * z, c - (side * 3.5 + d * 2.0) * z], Stroke::new(width, k.weak)));
            };
            for i in (0..b.inputs()).filter(|i| !s.lines.iter().any(|l| l.to == (*id, *i))) {
                let q = p2(b.in_at(i));
                let d = -facing(b, q);
                mark(q - d * 3.0, d);
            }
            for i in (0..b.ports().1).filter(|i| !s.lines.iter().any(|l| l.from == (*id, *i))) {
                let q = p2(b.out_at(i));
                let d = facing(b, q);
                mark(q + d * 3.0, d);
            }
            // Physical ports are small squares, hollow until something is connected.
            for q in pins(*id, b) {
                let d = kinds.get(&q).copied().unwrap_or_else(|| self.model.domain(&self.at, q));
                let c = blocks::parts::tint(d, dark, k.text);
                p.rect(Rect::from_center_size(self.to_screen(p2(b.conn_at(q.1, q.2))), Vec2::splat(5.0 * z)), 0.0, if kinds.contains_key(&q) { c } else { k.paper }, Stroke::new(width, c), StrokeKind::Middle);
            }
            if self.picked.contains(id) {
                p.rect_stroke(r.expand(2.5), 1.0, Stroke::new(1.6, k.accent), StrokeKind::Middle);
                if self.picked.len() == 1 {
                    for c in corners(rect(b.pos)) {
                        p.rect(Rect::from_center_size(self.to_screen(c), Vec2::splat(6.0)), 0.0, k.paper, Stroke::new(1.0, k.accent), StrokeKind::Middle);
                    }
                }
            }
        }
        for (i, n) in s.notes.iter().enumerate().filter(|n| !n.1.area && self.write.as_ref().is_none_or(|w| w.0 != n.0)) {
            let r = to(note_rect(n));
            p.text(r.min + vec2(3.0, 1.0) * z, Align2::LEFT_TOP, &n.text, FontId::proportional(11.0 * z), k.text);
            if self.noted.contains(&i) {
                p.rect_stroke(r, 1.0, Stroke::new(1.4, k.accent), StrokeKind::Middle);
            }
        }
        let now = resp.hover_pos().or(resp.interact_pointer_pos());
        match (&self.drag, now) {
            (Drag::Band(a), Some(q)) => {
                p.rect(Rect::from_two_pos(self.to_screen(*a), q), 0.0, k.accent.gamma_multiply(0.12), Stroke::new(1.0, k.accent), StrokeKind::Middle);
            }
            (Drag::Wire(e), Some(q)) => {
                let m = self.to_model(q);
                let made = match *e {
                    End::Phys(a) => self.joint_to(a, m).ok().flatten().and_then(|w| path_of_wire(s, &w)),
                    e => self.wire_to(e, m).and_then(|l| path_of(s, &l)),
                };
                let c = if made.is_some() { k.accent } else { red };
                let v = made.or_else(|| {
                    Some(match *e {
                        End::Out(b, i) => {
                            let b = s.blocks.get(&b)?;
                            let a = p2(b.out_at(i));
                            route(a, facing(b, a), m, vec2(-1.0, 0.0), rect(b.pos).max.y.max(m.y) + 30.0, 0.0)
                        }
                        End::Phys((b, right, n)) => {
                            let b = s.blocks.get(&b)?;
                            let a = p2(b.conn_at(right, n));
                            route(a, facing(b, a), m, vec2(if m.x < a.x { 1.0 } else { -1.0 }, 0.0), rect(b.pos).max.y.max(m.y) + 30.0, 0.0)
                        }
                        End::In(b, i) => {
                            let b = s.blocks.get(&b)?;
                            let a = p2(b.in_at(i));
                            route(m, vec2(1.0, 0.0), a, facing(b, a), rect(b.pos).max.y.max(m.y) + 30.0, 0.0)
                        }
                    })
                });
                if let Some(v) = v {
                    if let End::Phys(_) = e {
                        p.add(Shape::line(screen(&v), Stroke::new(width + 0.6, c)));
                    } else {
                        line(&p, &screen(&v), width + 0.6, c, z);
                    }
                }
            }
            (Drag::None, Some(q)) if resp.hovered() => {
                let i = match self.hit(self.to_model(q)) {
                    Hit::Port(_) => egui::CursorIcon::Crosshair,
                    Hit::Corner(_, 0 | 3) => egui::CursorIcon::ResizeNwSe,
                    Hit::Corner(..) => egui::CursorIcon::ResizeNeSw,
                    Hit::Name(_) => egui::CursorIcon::Text,
                    Hit::NoteCorner(_, 0 | 3) => egui::CursorIcon::ResizeNwSe,
                    Hit::NoteCorner(..) => egui::CursorIcon::ResizeNeSw,
                    Hit::Note(_) => egui::CursorIcon::Move,
                    Hit::Line(l) => path_of(s, &l).map_or(egui::CursorIcon::Default, |v| {
                        let i = piece(&v, self.to_model(q));
                        if v[i].y == v[i + 1].y { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal }
                    }),
                    _ => egui::CursorIcon::Default,
                };
                ui.ctx().set_cursor_icon(i);
            }
            _ => {}
        }
    }
    /// Fields for the text of a note and the name of a signal, on the canvas.
    fn text_fields(&mut self, ui: &mut Ui) {
        if let Some((i, mut t, first)) = self.write.take() {
            let Some(n) = self.sys().notes.get(i) else { return };
            let r = note_rect(n);
            let q = ui.put(Rect::from_min_size(self.to_screen(r.min), vec2((r.width() * self.zoom + 40.0).max(160.0), 18.0 * (t.lines().count() + 1) as f32)), egui::TextEdit::multiline(&mut t).desired_rows(1));
            q.clone().accessible_name("Note");
            if first {
                q.request_focus();
            }
            if q.lost_focus() || ui.input(|i| i.key_pressed(Key::Escape)) {
                self.change(|s| {
                    let n = &mut s.notes[i];
                    n.text = t.trim_end().into();
                    if !n.area {
                        let (w, h) = extent(&n.text);
                        (n.pos[2], n.pos[3]) = (n.pos[0] + w, n.pos[1] + h);
                    }
                    if s.notes[i].text.is_empty() && !s.notes[i].area {
                        s.notes.remove(i);
                    }
                });
                self.noted.clear();
            } else {
                self.write = Some((i, t, false));
            }
        }
        if let Some((from, mut t, first)) = self.label.take() {
            let Some(v) = self.sys().lines.iter().find(|l| l.from == from).and_then(|l| path_of(self.sys(), l)) else { return };
            let i = piece(&v, v[0] + (v[1] - v[0]) / 2.0);
            let at = self.to_screen(v[i] + (v[i + 1] - v[i]) / 2.0);
            let q = ui.put(Rect::from_min_size(at + vec2(-60.0, 3.0), vec2(120.0, 20.0)), egui::TextEdit::singleline(&mut t).hint_text("Signal name"));
            q.clone().accessible_name("Signal name");
            if first {
                q.request_focus();
            }
            if q.lost_focus() {
                if !ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.change(|s| {
                        s.signals.entry(from).or_default().name = t.trim().into();
                        s.clean();
                    });
                }
            } else {
                self.label = Some((from, t, false));
            }
        }
    }
    fn start_rename(&mut self, id: u32) {
        if let Some(b) = self.sys().blocks.get(&id) {
            self.rename = Some((id, b.name.clone(), true));
        }
    }
    fn name_field(&mut self, ui: &mut Ui) {
        let Some((id, mut name, first)) = self.rename.take() else { return };
        let Some(b) = self.sys().blocks.get(&id) else { return };
        let at = self.to_screen(pos2(rect(b.pos).center().x, rect(b.pos).max.y));
        let w = 130.0;
        let r = ui.put(Rect::from_min_size(at + vec2(-w / 2.0, 2.0), vec2(w, 20.0)), egui::TextEdit::singleline(&mut name).align(egui::Align2::CENTER_CENTER));
        r.clone().accessible_name("Block name");
        if first {
            r.request_focus();
        }
        if r.lost_focus() {
            if !ui.input(|i| i.key_pressed(Key::Escape)) && !self.set_name(id, &name) {
                self.error = format!("The name '{}' is empty or already taken.", name.trim());
            }
        } else {
            self.rename = Some((id, name, false));
        }
    }
    /// Type a name to add a block where the canvas was double-clicked.
    fn quick_insert(&mut self, ui: &mut Ui) {
        let Some((at, mut text, first)) = self.quick.take() else { return };
        let mut pick: Option<&Entry> = None;
        let mut note = false;
        let mut close = ui.input(|i| i.key_pressed(Key::Escape));
        let a = egui::Area::new(egui::Id::unique(("quick", self.uid))).order(egui::Order::Foreground).fixed_pos(self.to_screen(at)).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(200.0);
                let r = ui.add(egui::TextEdit::singleline(&mut text).hint_text("Block name").desired_width(f32::INFINITY));
                r.clone().accessible_name("Add block");
                if first {
                    r.request_focus();
                }
                let v = if text.trim().is_empty() { vec![] } else { search(&text) };
                for s in v.iter().take(8) {
                    if ui.selectable_label(false, s.name).clicked() {
                        pick = Some(s);
                    }
                }
                if !text.trim().is_empty() && ui.selectable_label(false, RichText::new(format!("Add the text \"{}\"", text.trim())).weak()).clicked() {
                    note = true;
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    pick = v.first().copied();
                    note = pick.is_none() && !text.trim().is_empty();
                    close = true;
                }
            });
        });
        if !first && a.response.clicked_elsewhere() {
            close = true;
        }
        if note {
            let (w, h) = extent(text.trim());
            return self.add_note(text.trim(), [at.x as f64, at.y as f64, at.x as f64 + w, at.y as f64 + h], false);
        }
        match pick {
            Some(k) => {
                self.insert(&k.block, at);
            }
            None if !close => self.quick = Some((at, text, false)),
            None => {}
        }
    }
    fn context(&mut self, ui: &mut Ui, busy: bool) {
        let one = (self.picked.len() == 1).then(|| *self.picked.first().unwrap());
        let item = |ui: &mut Ui, on: bool, t: &str, key: Option<(Modifiers, Key)>| {
            let mut b = egui::Button::new(t);
            if let Some((m, k)) = key {
                b = b.shortcut_text(ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(m, k)));
            }
            ui.add_enabled(on, b).clicked()
        };
        if let (Some(l), true) = (self.wire, self.picked.is_empty()) {
            let g = self.sys().signals.get(&l.from).cloned().unwrap_or_default();
            if item(ui, true, "Signal name…", None) {
                self.label = Some((l.from, g.name.clone(), true));
            }
            if item(ui, true, if g.log { "Stop logging" } else { "Log this signal" }, None) {
                self.change(|s| {
                    let q = s.signals.entry(l.from).or_default();
                    q.log = !q.log;
                    s.clean();
                });
            }
            if item(ui, self.sys().routes.contains_key(&l.to), "Lay the line anew", None) {
                self.change(|s| s.routes.remove(&l.to));
            }
            ui.separator();
        }
        if let Some(w) = self.joint.filter(|w| self.sys().bends.contains_key(&(w.a, w.b))) {
            if item(ui, true, "Lay the line anew", None) {
                self.change(|s| s.bends.remove(&(w.a, w.b)));
            }
            ui.separator();
        }
        if let (Some(i), true) = (self.noted.first().copied(), self.picked.is_empty()) {
            if item(ui, true, "Edit text", None) {
                self.write = self.sys().notes.get(i).map(|n| (i, n.text.clone(), true));
            }
        }
        if self.picked.is_empty() && self.wire.is_none() && self.joint.is_none() && self.noted.is_empty() {
            if item(ui, true, "Add area", None) {
                self.add_area();
            }
            if item(ui, true, "Add block…", None) {
                self.quick = self.menu.map(|p| (p, String::new(), true));
            }
            if item(ui, true, "Select all", Some((Modifiers::COMMAND, Key::A))) {
                self.picked = self.sys().blocks.keys().copied().collect();
            }
            if item(ui, true, "Fit view", Some((Modifiers::NONE, Key::Space))) {
                self.fit = true;
            }
            return;
        }
        if let Some(id) = one {
            let (kind, masked, linked) = self.sys().blocks.get(&id).map_or(Default::default(), |b| (b.kind.clone(), b.mask.is_some(), b.link.is_some()));
            if ["SubSystem", "Scope", "XYGraph", "Chart", "ModelReference"].contains(&kind.as_str()) && item(ui, true, "Open", None) {
                self.open(id, busy);
            }
            if masked && kind == "SubSystem" && item(ui, true, "Look under the mask", Some((Modifiers::COMMAND, Key::U))) {
                self.look_inside(id);
            }
            if item(ui, true, "Block parameters…", None) {
                self.parameters(id, false);
            }
            if kind == "SubSystem" && item(ui, true, if masked { "Edit mask…" } else { "Create mask…" }, Some((Modifiers::COMMAND, Key::M))) {
                self.edit_mask(id);
            }
            if linked && item(ui, true, "Break the library link", None) {
                self.change(|s| s.blocks.get_mut(&id).map(|b| b.link = None));
            }
            if item(ui, true, "Rename", None) {
                self.start_rename(id);
            }
            ui.separator();
        }
        if !self.picked.is_empty() {
            if item(ui, true, "Copy", Some((Modifiers::COMMAND, Key::C))) {
                if let Some(t) = self.copy() {
                    ui.ctx().copy_text(t);
                }
            }
            if item(ui, true, "Duplicate", None) {
                if let Some(t) = self.copy() {
                    self.paste(&t);
                }
            }
            if item(ui, true, "Flip", Some((Modifiers::COMMAND, Key::I))) {
                self.flip();
            }
            if item(ui, true, "Rotate", Some((Modifiers::COMMAND, Key::R))) {
                self.rotate();
            }
            let how = |s: &str| self.picked.iter().filter_map(|i| self.sys().blocks.get(i)).all(|b| b.get("Commented") == s);
            let (out, through) = (how("on"), how("through"));
            if item(ui, true, if out { "Uncomment" } else { "Comment out" }, Some((Modifiers::COMMAND | Modifiers::SHIFT, Key::X))) {
                self.comment("on");
            }
            if item(ui, true, if through { "Do not pass through" } else { "Comment through" }, Some((Modifiers::COMMAND | Modifiers::SHIFT, Key::Y))) {
                self.comment("through");
            }
            ui.menu_button("Colour", |ui| {
                for c in ["white", "lightBlue", "cyan", "green", "yellow", "orange", "red", "magenta", "gray"] {
                    if ui.button(c).clicked() {
                        self.set_all("BackgroundColor", c);
                    }
                }
            });
            let shown = self.picked.iter().filter_map(|i| self.sys().blocks.get(i)).any(|b| b.on("ShowName"));
            if item(ui, true, if shown { "Hide name" } else { "Show name" }, None) {
                self.set_all("ShowName", if shown { "off" } else { "on" });
            }
            if item(ui, true, "Put an area around", None) {
                self.add_area();
            }
            if item(ui, true, "Create subsystem", Some((Modifiers::COMMAND, Key::G))) {
                self.subsystem();
            }
        }
        if item(ui, true, "Delete", Some((Modifiers::NONE, Key::Delete))) {
            self.delete();
        }
    }

}
const MIXED: &str = "A signal and a physical line cannot be joined. Put a Simulink-PS Converter or a PS-Simulink Converter between them.";
/// The physical ports of a block.
fn pins(id: u32, b: &Block) -> impl Iterator<Item = Pin> {
    let (l, r) = b.conns();
    (0..l).map(move |n| (id, false, n)).chain((0..r).map(move |n| (id, true, n)))
}
/// The room a note takes; its stored corner may be too small for the text.
fn note_rect(n: &Note) -> Rect {
    let r = rect(n.pos);
    let (w, h) = extent(&n.text);
    if n.area { r } else { Rect::from_min_size(r.min, vec2(w as f32, h as f32)) }
}
/// A block's path as the engine writes it in messages.
fn block_path(system: &str, b: &Block) -> String {
    format!("{system}/{}", b.name.split_whitespace().collect::<Vec<_>>().join(" ").replace('/', "//"))
}
fn collect_scopes(path: &str, s: &System, o: &mut Vec<String>) {
    for b in s.blocks.values() {
        let p = block_path(path, b);
        if b.kind == "Scope" || b.kind == "XYGraph" {
            o.push(p.clone());
        }
        if let Some(q) = &b.sub {
            collect_scopes(&p, q, o);
        }
    }
}
/// Library blocks for a search, best first.
fn search(text: &str) -> Vec<&'static Entry> {
    let t = text.trim().to_lowercase();
    let rank = |s: &Entry| {
        let n = s.name.to_lowercase();
        if n.starts_with(&t) {
            Some(0)
        } else if n.contains(&t) {
            Some(1)
        } else if s.block.kind.to_lowercase().contains(&t) {
            Some(2)
        } else {
            s.about.to_lowercase().contains(&t).then_some(3)
        }
    };
    let mut v: Vec<_> = entries().iter().filter_map(|s| Some((rank(s)?, !COMMON.contains(&s.block.kind.as_str()), s.name.len(), s))).collect();
    v.sort_by_key(|x| (x.0, x.1, x.2));
    v.into_iter().map(|x| x.3).collect()
}
fn corners(r: Rect) -> [Pos2; 4] {
    [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()]
}
/// A signal line with an arrow at its end.
fn line(p: &Painter, v: &[Pos2], w: f32, c: Color32, z: f32) {
    p.add(Shape::line(v.to_vec(), Stroke::new(w, c)));
    if let [.., a, b] = v {
        if a != b {
            let d = (*b - *a).normalized() * 6.5 * z;
            let n = vec2(-d.y, d.x) * 0.42;
            p.add(Shape::convex_polygon(vec![*b, *b - d + n, *b - d - n], c, Stroke::NONE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_ranks_names_first() {
        assert_eq!(search("gain")[0].block.kind, "Gain");
        assert_eq!(search("sine")[0].block.kind, "Sin");
        assert!(search("zzz").is_empty());
    }
}
