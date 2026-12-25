//! The block-diagram editor: one window for each open model.
use crate::blocks;
use crate::icons::Icon;
use crate::panels::{self, skin};
use crate::ribbon::{big, big_menu, group, look, small, stack};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Key, Modifiers, Painter, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};
use rustlab_core::sim::{self, mdl, Block, Line, Model, System, COMMON, CONFIG, GROUPS, LIBRARY};
use std::collections::{BTreeMap, BTreeSet};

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
}
/// One end of a wire being drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
enum End {
    Out(u32, usize),
    In(u32, usize),
}
enum Drag {
    None,
    Pan,
    Move { grab: Pos2, start: Vec<(u32, [f64; 4])>, before: Before },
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
    Nothing,
}
type Before = Box<(System, Vec<(String, String)>)>;
struct Form {
    id: u32,
    name: String,
    values: Vec<String>,
    note: String,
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
    library: bool,
    search: String,
    placing: Option<&'static str>,
    form: Option<Form>,
    settings: Option<Vec<String>>,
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
/// Which way a line leaves a port on the edge of its block.
fn facing(b: &Block, p: Pos2) -> Vec2 {
    let r = rect(b.pos);
    let d = [(p.x - r.min.x, vec2(-1.0, 0.0)), (r.max.x - p.x, vec2(1.0, 0.0)), (p.y - r.min.y, vec2(0.0, -1.0)), (r.max.y - p.y, vec2(0.0, 1.0))];
    d.into_iter().min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap().1
}
/// Corners of a line made of level and upright pieces.
fn route(a: Pos2, da: Vec2, b: Pos2, db: Vec2, below: f32, shift: f32) -> Vec<Pos2> {
    const S: f32 = 14.0;
    let (a1, b1) = (a + da * S, b + db * S);
    let mut v = vec![a];
    let level = |d: Vec2| d.y == 0.0;
    if level(da) && level(db) {
        let ahead = (b1.x - a1.x) * da.x;
        if da.x == -db.x && ahead >= -S {
            if (a.y - b.y).abs() > 0.5 {
                let (lo, hi) = (a.x.min(b.x) + 5.0, a.x.max(b.x) - 5.0);
                let x = ((a.x + b.x) / 2.0 + shift).clamp(lo.min(hi), hi.max(lo));
                v.extend([pos2(x, a.y), pos2(x, b.y)]);
            }
        } else if da.x == db.x {
            // Both ports on the same side: go around whichever sticks out.
            let x = if da.x > 0.0 { a1.x.max(b1.x) } else { a1.x.min(b1.x) } + shift;
            v.extend([pos2(x, a.y), pos2(x, b.y)]);
        } else {
            v.extend([a1, pos2(a1.x, below), pos2(b1.x, below), b1]);
        }
    } else if level(da) {
        // Into the top or bottom of a block.
        if (b.x - a.x) * da.x > 4.0 && (a.y - b.y) * db.y > 4.0 {
            v.push(pos2(b.x, a.y));
        } else {
            let y = if db.y > 0.0 { below.max(b1.y) } else { b1.y.min(a.y - S) };
            v.extend([a1, pos2(a1.x, y), pos2(b.x, y)]);
        }
    } else if level(db) {
        if (a.x - b.x) * db.x > 4.0 && (b.y - a.y) * da.y > 4.0 {
            v.push(pos2(a.x, b.y));
        } else {
            v.extend([a1, pos2(b1.x, a1.y), b1]);
        }
    } else {
        let y = if da.y > 0.0 { a1.y.max(b1.y) } else { a1.y.min(b1.y) };
        v.extend([pos2(a.x, y), pos2(b.x, y)]);
    }
    v.push(b);
    v.dedup();
    v
}
/// Where two lines that start together part.
fn fork(a: &[Pos2], b: &[Pos2]) -> Option<Pos2> {
    let mut at = *a.first()?;
    if b.first() != Some(&at) {
        return None;
    }
    let (mut i, mut j) = (1, 1);
    while i < a.len() && j < b.len() {
        let (u, v) = (a[i] - at, b[j] - at);
        if u.length() < 0.1 {
            i += 1;
        } else if v.length() < 0.1 {
            j += 1;
        } else if u.normalized().dot(v.normalized()) < 0.999 {
            return (at != a[0]).then_some(at);
        } else {
            at += u.normalized() * u.length().min(v.length());
        }
    }
    (at != a[0] && (i < a.len() || j < b.len())).then_some(at)
}
fn distance(p: Pos2, v: &[Pos2]) -> f32 {
    v.windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let t = if d.length_sq() > 0.0 { ((p - w[0]).dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (w[0] + d * t).distance(p)
        })
        .fold(f32::INFINITY, f32::min)
}
fn path_of(s: &System, l: &Line) -> Option<Vec<Pos2>> {
    let (f, t) = (s.blocks.get(&l.from.0)?, s.blocks.get(&l.to.0)?);
    let (a, b) = (p2(f.out_at(l.from.1)), p2(t.in_at(l.to.1)));
    let (rf, rt) = (rect(f.pos), rect(t.pos));
    // Return lines pass under both blocks, each input a little lower.
    let lane = 7.0 * l.to.1 as f32;
    let mut below = rf.max.y.max(rt.max.y) + 32.0 + lane;
    let n = t.ports().0 as f32;
    let shift = (l.to.1 as f32 - (n - 1.0) / 2.0) * if a.y > b.y { 7.0 } else { -7.0 };
    let (da, db) = (facing(f, a), facing(t, b));
    let first = route(a, da, b, db, below, shift);
    // Blocks in the way, other than the two being connected.
    let hits = |v: &[Pos2]| -> Option<Rect> {
        let others = s.blocks.iter().filter(|b| *b.0 != l.from.0 && *b.0 != l.to.0).map(|b| rect(b.1.pos));
        others.filter(|r| v.windows(2).any(|w| Rect::from_two_pos(w[0], w[1]).intersects(r.expand(4.0)))).reduce(|a, b| a.union(b))
    };
    let mut v = first.clone();
    let mut above = a.y.min(b.y);
    for i in 0..10 {
        let Some(r) = hits(&v) else { return Some(v) };
        // Go under what is in the way, or over it when that fails.
        let y = if i < 5 {
            below = below.max(r.max.y + 24.0 + lane);
            below
        } else {
            above = above.min(r.min.y - 14.0 - lane);
            above
        };
        let below = y;
        v = if da.y == 0.0 && db == -da && (b.x - a.x) * da.x > 40.0 {
            let (x, y) = (a.x + da.x * (14.0 + lane), b.x + db.x * (14.0 + lane));
            vec![a, pos2(x, a.y), pos2(x, below), pos2(y, below), pos2(y, b.y), b]
        } else {
            route(a, da, b, db, below, shift)
        };
    }
    Some(first)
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
            library: true,
            search: String::new(),
            placing: None,
            form: None,
            settings: None,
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
        self.picked.clear();
        self.wire = None;
        self.drag = Drag::None;
        self.fit = true;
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
        self.drag = Drag::None;
        if self.form.as_ref().is_some_and(|f| !keep.contains(&f.id)) {
            self.form = None;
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
        self.undo.push(before);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.model.dirty = true;
        self.acts.push(Act::Send);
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
        let (ids, w) = (std::mem::take(&mut self.picked), self.wire.take());
        self.change(|s| {
            ids.iter().for_each(|i| s.remove(*i));
            s.lines.retain(|l| Some(*l) != w);
        });
    }
    pub fn insert(&mut self, kind: &str, at: Pos2) -> u32 {
        let mut b = Block::new(sim::spec(kind).expect("library block"));
        let (w, h) = (b.pos[2], b.pos[3]);
        b.move_to(snap(at.x as f64 - w / 2.0), snap(at.y as f64 - h / 2.0));
        let id = self.change(|s| s.add(b));
        self.picked = [id].into();
        self.wire = None;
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
        if self.picked.is_empty() {
            return None;
        }
        let s = self.sys();
        let mut m = Model::new("clipboard");
        m.root.blocks = s.blocks.iter().filter(|b| self.picked.contains(b.0)).map(|(i, b)| (*i, b.clone())).collect();
        m.root.lines = s.lines.iter().filter(|l| self.picked.contains(&l.from.0) && self.picked.contains(&l.to.0)).copied().collect();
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
                let _ = s.connect(Line { from: (ids[&l.from.0], l.from.1), to: (ids[&l.to.0], l.to.1) });
            }
            ids
        });
        self.picked = ids.into_values().collect();
        self.wire = None;
    }
    fn flip(&mut self) {
        let ids = self.picked.clone();
        self.change(|s| ids.iter().filter_map(|i| s.blocks.get_mut(i).map(|b| b.flip = !b.flip)).count());
    }
    fn subsystem(&mut self) {
        let ids: Vec<u32> = self.picked.iter().copied().collect();
        if let Some(i) = self.change(|s| s.group(&ids)) {
            self.picked = [i].into();
            self.wire = None;
        }
    }
    fn nudge(&mut self, d: Vec2) {
        let ids = self.picked.clone();
        self.change(|s| {
            for i in &ids {
                if let Some(b) = s.blocks.get_mut(i) {
                    b.move_to(b.pos[0] + d.x as f64, b.pos[1] + d.y as f64);
                }
            }
        });
    }
    /// Do what a double click on a block means.
    fn open(&mut self, id: u32, busy: bool) {
        let Some(b) = self.sys().blocks.get(&id) else { return };
        match b.kind.as_str() {
            "SubSystem" => {
                self.at.push(id);
                self.enter();
            }
            "Scope" | "XYGraph" => {
                if !busy {
                    self.acts.push(Act::Scope(block_path(&self.path(), b)));
                }
            }
            _ => self.parameters(id),
        }
    }
    fn parameters(&mut self, id: u32) {
        let Some(b) = self.sys().blocks.get(&id) else { return };
        let values = sim::spec(&b.kind).map_or(vec![], |s| s.params.iter().map(|p| b.get(p.name).to_string()).collect());
        self.form = Some(Form { id, name: b.name.clone(), values, note: String::new() });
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
                ui.weak(if self.running { "Running…" } else if busy { "Waiting for the command window…" } else { "Ready" });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(self.model.get("Solver").unwrap_or("").to_string());
                    ui.weak(format!("{:.0}%", self.zoom * 100.0));
                });
            });
        });
        if self.library {
            egui::Panel::left(egui::Id::unique(("model_library", uid))).frame(panels::frame(ui)).default_size(210.0).size_range(130.0..=420.0).show(ui, |ui| self.library_ui(ui));
        }
        egui::CentralPanel::default().frame(panels::frame(ui)).show(ui, |ui| self.canvas_ui(ui, busy));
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
                self.library = !self.library;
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
            if big(ui, Icon::Settings, "Model|Settings", true, "Solver, step size and tolerances") {
                self.settings = Some(CONFIG.iter().map(|p| self.model.get(p.name).unwrap_or("").to_string()).collect());
            }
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
            if big(ui, Icon::Run, "Run", !busy, "Run the simulation (Ctrl+T)") {
                self.acts.push(Act::Run);
            }
            if big(ui, Icon::Stop, "Stop", self.running, "Stop the simulation") {
                self.acts.push(Act::Stop);
            }
        });
        let mut scopes = vec![];
        collect_scopes(&self.model.name, &self.model.root, &mut scopes);
        group(ui, "REVIEW RESULTS", |ui| {
            if big(ui, Icon::Scope, "Open|Scopes", !busy && !scopes.is_empty(), "Show the signals of every scope from the last run") {
                self.acts.extend(scopes.into_iter().map(Act::Scope));
            }
        });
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
                if small(ui, Icon::Up, "", !self.at.is_empty(), "Go to the diagram around this one") {
                    go = Some(self.at.len() - 1);
                }
                let mut s = &self.model.root;
                let mut names = vec![self.model.name.clone()];
                for i in &self.at {
                    let Some(b) = s.blocks.get(i) else { break };
                    names.push(b.name.clone());
                    s = b.sub.as_ref().unwrap_or(s);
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
        if let Some(n) = go.filter(|n| *n < self.at.len()) {
            let from = self.at[n];
            self.at.truncate(n);
            self.enter();
            self.picked = [from].into();
        }
    }

    fn library_ui(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if panels::title(ui, "Library Browser", "", true) {
            self.library = false;
        }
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
                        COMMON.iter().filter_map(|k| sim::spec(k)).for_each(|s| self.entry(ui, s));
                    } else {
                        LIBRARY.iter().filter(|s| s.group == *g).for_each(|s| self.entry(ui, s));
                    }
                });
            }
        });
    }
    fn entry(&mut self, ui: &mut Ui, s: &'static sim::Spec) {
        let k = skin(ui.visuals().dark_mode);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s.name));
        if !ui.is_rect_visible(r) {
            return;
        }
        if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(r, 0.0, k.hover);
        }
        let b = Block::new(s);
        let size = vec2(s.size.0 as f32, s.size.1 as f32);
        let z = (44.0 / size.x).min(28.0 / size.y).min(1.0);
        blocks::draw(ui.painter(), Rect::from_center_size(pos2(r.min.x + 32.0, r.center().y), size * z), &b, z, k.text, k.paper, None);
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.text(pos2(r.min.x + 64.0, r.center().y), Align2::LEFT_CENTER, s.name, FontId::proportional(12.5), k.text);
        if resp.drag_started() {
            self.placing = Some(s.kind);
        }
        if resp.double_clicked() || resp.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            let c = self.free_spot();
            self.insert(s.kind, c);
        }
        resp.on_hover_text(format!("{}\nDrag it into the diagram, or double-click.", s.about));
    }
    /// Follow a block dragged out of the library, and drop it.
    fn place(&mut self, ui: &mut Ui) {
        let Some(kind) = self.placing else { return };
        let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        let over = at.filter(|p| self.canvas.contains(*p));
        if down {
            if let (Some(p), Some(s)) = (at, sim::spec(kind)) {
                let k = skin(ui.visuals().dark_mode);
                let z = self.zoom;
                let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique(("placing", self.uid))));
                blocks::draw(&q, Rect::from_center_size(p, vec2(s.size.0 as f32, s.size.1 as f32) * z), &Block::new(s), z, k.accent, k.paper, None);
            }
        } else {
            self.placing = None;
            if let Some(p) = over {
                let p = self.to_model(p);
                self.insert(kind, p);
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
        let l = s.lines.iter().filter_map(|l| Some((distance(p, &path_of(s, l)?), l))).filter(|x| x.0 < tol).min_by(|a, b| a.0.total_cmp(&b.0));
        l.map_or(Hit::Nothing, |l| Hit::Line(*l.1))
    }
    fn fit_view(&mut self) {
        let all = self.sys().blocks.values().map(|b| rect(b.pos)).reduce(|a, b| a.union(b));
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
        self.keys(ui, &resp, busy);
        let id = resp.id;
        if resp.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(id, egui::EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true }));
        }
        self.paint(ui, &resp);
        self.name_field(ui);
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
            self.drag = Drag::Pan;
        } else if let (true, Some(p)) = (resp.drag_started_by(PointerButton::Primary), press) {
            self.begin(p, add);
        }
        if let (true, Some(p)) = (resp.dragged(), now) {
            match &mut self.drag {
                Drag::Pan => self.origin -= resp.drag_delta() / self.zoom,
                Drag::Move { grab, start, .. } => {
                    let d = p - *grab;
                    // Snap the first block; the others keep their distance to it.
                    let (dx, dy) = start.first().map_or((0.0, 0.0), |s| (snap(s.1[0] + d.x as f64) - s.1[0], snap(s.1[1] + d.y as f64) - s.1[1]));
                    let start = start.clone();
                    let s = self.sys_mut();
                    for (i, q) in start {
                        if let Some(b) = s.blocks.get_mut(&i) {
                            b.move_to(q[0] + dx, q[1] + dy);
                        }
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
                Drag::Move { before, .. } | Drag::Resize { before, .. } => self.changed(before),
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
                    }
                }
                _ => {}
            }
        }
        let Some(p) = now else { return };
        if resp.double_clicked() {
            match self.hit(p) {
                Hit::Name(i) => self.start_rename(i),
                Hit::Block(i) | Hit::Corner(i, _) | Hit::Port(End::Out(i, _) | End::In(i, _)) => self.open(i, busy),
                Hit::Line(_) => {}
                Hit::Nothing => self.quick = Some((p, String::new(), true)),
            }
        } else if resp.clicked() || resp.secondary_clicked() {
            let h = self.hit(p);
            let secondary = resp.secondary_clicked();
            if secondary {
                self.menu = Some(p);
            }
            match h {
                Hit::Block(i) | Hit::Name(i) | Hit::Corner(i, _) | Hit::Port(End::Out(i, _) | End::In(i, _)) => {
                    if add && !secondary {
                        if !self.picked.remove(&i) {
                            self.picked.insert(i);
                        }
                    } else if !(secondary && self.picked.contains(&i)) {
                        self.picked = [i].into();
                    }
                    self.wire = None;
                }
                Hit::Line(l) => {
                    self.picked.clear();
                    self.wire = Some(l);
                }
                Hit::Nothing => {
                    self.picked.clear();
                    self.wire = None;
                }
            }
        }
    }
    fn begin(&mut self, p: Pos2, add: bool) {
        self.drag = match self.hit(p) {
            Hit::Port(e) => Drag::Wire(e),
            // Pulling on a line branches it.
            Hit::Line(l) => Drag::Wire(End::Out(l.from.0, l.from.1)),
            Hit::Corner(id, corner) => Drag::Resize { id, corner, before: self.snapshot() },
            Hit::Block(i) | Hit::Name(i) => {
                if !self.picked.contains(&i) {
                    if !add {
                        self.picked.clear();
                    }
                    self.picked.insert(i);
                    self.wire = None;
                }
                let s = self.sys();
                let mut start: Vec<_> = self.picked.iter().filter_map(|i| Some((*i, s.blocks.get(i)?.pos))).collect();
                start.sort_by_key(|x| x.0 != i);
                Drag::Move { grab: p, start, before: self.snapshot() }
            }
            Hit::Nothing => {
                if !add {
                    self.picked.clear();
                    self.wire = None;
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
    fn finish_wire(&mut self, e: End, p: Pos2) {
        if let Some(l) = self.wire_to(e, p) {
            self.change(|s| {
                let _ = s.connect(l);
            });
        }
    }
    fn keys(&mut self, ui: &mut Ui, resp: &egui::Response, busy: bool) {
        let c = Modifiers::COMMAND;
        let n = Modifiers::NONE;
        let hit = |m: Modifiers, k: Key| ui.input_mut(|i| i.consume_key(m, k));
        // These work wherever the focus is.
        if hit(c, Key::T) && !busy {
            self.acts.push(Act::Run);
        }
        if hit(c, Key::S) {
            self.acts.push(Act::Save(false));
        }
        if !resp.has_focus() {
            return;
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
            if self.picked.is_empty() && self.wire.is_none() && !self.at.is_empty() {
                let from = self.at.pop().unwrap();
                self.enter();
                self.picked = [from].into();
            }
            self.picked.clear();
            self.wire = None;
        }
        if hit(n, Key::Enter) && self.picked.len() == 1 {
            self.open(*self.picked.first().unwrap(), busy);
        }
        for (k, d) in [(Key::ArrowLeft, vec2(-1.0, 0.0)), (Key::ArrowRight, vec2(1.0, 0.0)), (Key::ArrowUp, vec2(0.0, -1.0)), (Key::ArrowDown, vec2(0.0, 1.0))] {
            if hit(n, k) && !self.picked.is_empty() {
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
        let paths: Vec<(&Line, Vec<Pos2>)> = s.lines.iter().filter_map(|l| Some((l, path_of(s, l)?))).collect();
        let screen = |v: &[Pos2]| -> Vec<Pos2> { v.iter().map(|q| self.to_screen(*q)).collect() };
        let width = (1.1 * z).clamp(0.8, 2.2);
        for (l, v) in &paths {
            let on = self.wire == Some(**l) || self.picked.contains(&l.from.0) && self.picked.contains(&l.to.0);
            let c = if on { k.accent } else { k.text };
            line(&p, &screen(v), if on { width + 1.0 } else { width }, c, z);
        }
        for (i, (a, v)) in paths.iter().enumerate() {
            for (_, w) in paths[i + 1..].iter().filter(|b| b.0.from == a.from) {
                if let Some(q) = fork(v, w) {
                    p.circle_filled(self.to_screen(q), 2.6 * z.max(0.6), k.text);
                }
            }
        }
        let here = self.path();
        let red = Color32::from_rgb(0xd6, 0x30, 0x30);
        for (id, b) in &s.blocks {
            let r = Rect::from_min_max(self.to_screen(rect(b.pos).min), self.to_screen(rect(b.pos).max));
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
            let plain = ["Sum", "Mux", "Demux"].contains(&b.kind.as_str()) && b.name.trim_end_matches(|c: char| c.is_ascii_digit()) == b.kind;
            blocks::draw(&p, r, b, z, if bad { red } else { k.text }, k.paper, self.displays.get(&bp).map(|v| v.as_slice()));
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
            if self.picked.contains(id) {
                p.rect_stroke(r.expand(2.5), 1.0, Stroke::new(1.6, k.accent), StrokeKind::Middle);
                if self.picked.len() == 1 {
                    for c in corners(rect(b.pos)) {
                        p.rect(Rect::from_center_size(self.to_screen(c), Vec2::splat(6.0)), 0.0, k.paper, Stroke::new(1.0, k.accent), StrokeKind::Middle);
                    }
                }
            }
        }
        let now = resp.hover_pos().or(resp.interact_pointer_pos());
        match (&self.drag, now) {
            (Drag::Band(a), Some(q)) => {
                p.rect(Rect::from_two_pos(self.to_screen(*a), q), 0.0, k.accent.gamma_multiply(0.12), Stroke::new(1.0, k.accent), StrokeKind::Middle);
            }
            (Drag::Wire(e), Some(q)) => {
                let m = self.to_model(q);
                let made = self.wire_to(*e, m).and_then(|l| path_of(s, &l));
                let c = if made.is_some() { k.accent } else { red };
                let v = made.or_else(|| {
                    Some(match *e {
                        End::Out(b, i) => {
                            let b = s.blocks.get(&b)?;
                            let a = p2(b.out_at(i));
                            route(a, facing(b, a), m, vec2(-1.0, 0.0), rect(b.pos).max.y.max(m.y) + 30.0, 0.0)
                        }
                        End::In(b, i) => {
                            let b = s.blocks.get(&b)?;
                            let a = p2(b.in_at(i));
                            route(m, vec2(1.0, 0.0), a, facing(b, a), rect(b.pos).max.y.max(m.y) + 30.0, 0.0)
                        }
                    })
                });
                if let Some(v) = v {
                    line(&p, &screen(&v), width + 0.6, c, z);
                }
            }
            (Drag::None, Some(q)) if resp.hovered() => {
                let i = match self.hit(self.to_model(q)) {
                    Hit::Port(_) => egui::CursorIcon::Crosshair,
                    Hit::Corner(_, 0 | 3) => egui::CursorIcon::ResizeNwSe,
                    Hit::Corner(..) => egui::CursorIcon::ResizeNeSw,
                    Hit::Name(_) => egui::CursorIcon::Text,
                    _ => egui::CursorIcon::Default,
                };
                ui.ctx().set_cursor_icon(i);
            }
            _ => {}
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
        let mut pick = None;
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
                        pick = Some(s.kind);
                    }
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    pick = v.first().map(|s| s.kind);
                    close = true;
                }
            });
        });
        if !first && a.response.clicked_elsewhere() {
            close = true;
        }
        match pick {
            Some(k) => {
                self.insert(k, at);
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
        if self.picked.is_empty() && self.wire.is_none() {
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
            let kind = self.sys().blocks.get(&id).map_or(String::new(), |b| b.kind.clone());
            if (kind == "SubSystem" || kind == "Scope" || kind == "XYGraph") && item(ui, true, "Open", None) {
                self.open(id, busy);
            }
            if item(ui, true, "Block parameters…", None) {
                self.parameters(id);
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
            if item(ui, true, "Create subsystem", Some((Modifiers::COMMAND, Key::G))) {
                self.subsystem();
            }
        }
        if item(ui, true, "Delete", Some((Modifiers::NONE, Key::Delete))) {
            self.delete();
        }
    }

    // ---- dialogs ----

    fn dialogs(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(mut f) = self.form.take() {
            let kind = self.sys().blocks.get(&f.id).map_or(String::new(), |b| b.kind.clone());
            let (mut keep, mut ok, mut apply) = (true, false, false);
            let spec = sim::spec(&kind);
            egui::Window::new(format!("Block Parameters: {}", self.sys().blocks.get(&f.id).map_or("", |b| &b.name))).id(egui::Id::unique(("form", self.uid))).collapsible(false).default_width(380.0).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(&ctx, |ui| {
                if let Some(s) = spec {
                    ui.strong(s.name);
                    ui.label(s.about);
                    ui.separator();
                }
                egui::Grid::new("params").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(220.0)).accessible_name("Name");
                    ui.end_row();
                    for (p, v) in spec.map_or(&[][..], |s| s.params).iter().zip(&mut f.values).filter(|x| x.0.name != "Script") {
                        ui.label(p.label);
                        if p.choices.is_empty() {
                            ui.add(egui::TextEdit::singleline(v).desired_width(220.0)).accessible_name(p.label);
                        } else if p.choices == ["off", "on"] {
                            let mut on = v == "on";
                            if ui.checkbox(&mut on, "").changed() {
                                *v = if on { "on" } else { "off" }.into();
                            }
                        } else {
                            egui::ComboBox::from_id_salt(p.name).width(220.0).selected_text(v.as_str()).show_ui(ui, |ui| {
                                for c in p.choices {
                                    ui.selectable_value(v, c.to_string(), *c);
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = spec.and_then(|s| s.params.iter().position(|p| p.name == "Script")) {
                    ui.add(egui::TextEdit::multiline(&mut f.values[i]).code_editor().desired_rows(8).desired_width(f32::INFINITY)).accessible_name("Function");
                }
                if !f.note.is_empty() {
                    ui.colored_label(ui.visuals().error_fg_color, &f.note);
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    keep = !ui.button("Cancel").clicked();
                    apply = ui.button("Apply").clicked();
                });
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    keep = false;
                }
            });
            if ok || apply {
                f.note = self.accept(&f).err().unwrap_or_default();
                keep = !ok || !f.note.is_empty();
            }
            if keep {
                self.form = Some(f);
            }
        }
        if let Some(mut v) = self.settings.take() {
            let (mut keep, mut ok) = (true, false);
            egui::Window::new(format!("Model Settings: {}", self.model.name)).id(egui::Id::unique(("settings", self.uid))).collapsible(false).resizable(false).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(&ctx, |ui| {
                egui::Grid::new("config").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    for (p, v) in CONFIG.iter().zip(&mut v) {
                        ui.label(p.label);
                        if p.choices.is_empty() {
                            ui.add(egui::TextEdit::singleline(v).desired_width(180.0)).accessible_name(p.label);
                        } else {
                            egui::ComboBox::from_id_salt(p.name).width(180.0).selected_text(v.as_str()).show_ui(ui, |ui| {
                                for c in p.choices {
                                    let note = if p.name == "Solver" { solver_note(c) } else { "" };
                                    ui.selectable_value(v, c.to_string(), format!("{c}{note}"));
                                }
                            });
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ok = ui.button("OK").clicked();
                    keep = !ui.button("Cancel").clicked();
                });
                if ui.input(|i| i.key_pressed(Key::Escape)) {
                    keep = false;
                }
            });
            if ok {
                let b = self.snapshot();
                for (p, v) in CONFIG.iter().zip(&v) {
                    if self.model.get(p.name) != Some(v) {
                        self.model.set(p.name, v);
                    }
                }
                self.changed(b);
            } else if keep {
                self.settings = Some(v);
            }
        }
        if self.ask {
            egui::Modal::new(egui::Id::unique(("model_unsaved", self.uid))).show(&ctx, |ui| {
                ui.heading("Save changes?");
                ui.label(format!("The model '{}' has unsaved changes.", self.model.name));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    for (t, act) in [("Save", Some(Act::Close(true))), ("Don't save", Some(Act::Close(false))), ("Cancel", None)] {
                        if ui.button(t).clicked() {
                            self.ask = false;
                            self.acts.extend(act);
                        }
                    }
                });
            });
        }
    }
    fn accept(&mut self, f: &Form) -> Result<(), String> {
        let n = f.name.trim().to_string();
        if n.is_empty() || self.sys().find(&n).is_some_and(|x| x != f.id) {
            return Err("The name is empty or already taken.".into());
        }
        let Some(b) = self.sys().blocks.get(&f.id) else { return Ok(()) };
        let params = sim::spec(&b.kind).map_or(&[][..], |s| s.params);
        if let Some((p, _)) = params.iter().zip(&f.values).find(|(_, v)| v.trim().is_empty()) {
            return Err(format!("{} needs a value.", p.label));
        }
        self.change(|s| {
            if let Some(b) = s.blocks.get_mut(&f.id) {
                b.name = n;
                for (p, v) in params.iter().zip(&f.values) {
                    b.set(p.name, v);
                }
                // More ports need more room.
                let (i, o) = b.ports();
                let round = b.kind == "Sum" && b.get("IconShape") == "round";
                let h = 14.0 * i.max(o) as f64;
                if !round && b.pos[3] - b.pos[1] < h {
                    b.pos[3] = b.pos[1] + h;
                }
            }
            s.tidy();
        });
        Ok(())
    }
}

fn solver_note(s: &str) -> &'static str {
    match s {
        "ode45" => "  (variable step, general use)",
        "ode23" => "  (variable step, rough)",
        "ode23s" | "ode15s" => "  (variable step, stiff)",
        "VariableStepDiscrete" => "  (no continuous states)",
        "ode1" => "  (fixed step, Euler)",
        "ode2" => "  (fixed step, Heun)",
        "ode3" => "  (fixed step, Bogacki-Shampine)",
        "ode4" => "  (fixed step, Runge-Kutta)",
        "FixedStepDiscrete" => "  (fixed step, no continuous states)",
        _ => "",
    }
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
fn search(text: &str) -> Vec<&'static sim::Spec> {
    let t = text.trim().to_lowercase();
    let rank = |s: &sim::Spec| {
        let n = s.name.to_lowercase();
        if n.starts_with(&t) {
            Some(0)
        } else if n.contains(&t) {
            Some(1)
        } else if s.kind.to_lowercase().contains(&t) {
            Some(2)
        } else {
            s.about.to_lowercase().contains(&t).then_some(3)
        }
    };
    let mut v: Vec<_> = LIBRARY.iter().filter_map(|s| Some((rank(s)?, !COMMON.contains(&s.kind), s.name.len(), s))).collect();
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
    fn lines_are_level_or_upright() {
        let dirs = [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)];
        for da in dirs {
            for db in dirs {
                for b in [pos2(100.0, 0.0), pos2(100.0, 60.0), pos2(-80.0, 10.0), pos2(5.0, -70.0), pos2(0.0, 40.0)] {
                    let v = route(Pos2::ZERO, da, b, db, 90.0, 3.0);
                    assert_eq!((v[0], v[v.len() - 1]), (Pos2::ZERO, b));
                    assert!(v.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "{da:?} {db:?} {b:?}: {v:?}");
                }
            }
        }
    }
    #[test]
    fn forks() {
        let p = |v: &[(f32, f32)]| v.iter().map(|q| pos2(q.0, q.1)).collect::<Vec<_>>();
        let a = p(&[(0.0, 0.0), (50.0, 0.0)]);
        assert_eq!(fork(&a, &p(&[(0.0, 0.0), (20.0, 0.0), (20.0, 30.0)])), Some(pos2(20.0, 0.0)));
        assert_eq!(fork(&a, &p(&[(0.0, 0.0), (0.0, 30.0)])), None);
        assert_eq!(fork(&a, &p(&[(1.0, 0.0), (9.0, 0.0)])), None);
    }
    #[test]
    fn search_ranks_names_first() {
        assert_eq!(search("gain")[0].kind, "Gain");
        assert_eq!(search("sine")[0].kind, "Sin");
        assert!(search("zzz").is_empty());
    }
}
