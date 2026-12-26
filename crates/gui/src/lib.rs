//! RustLab desktop environment: editor, command window, workspace, files and figures.
mod blocks;
mod canvas;
mod controls;
mod diagram;
mod engine;
mod highlight;
mod icons;
mod panels;
mod ribbon;
mod wires;
#[cfg(test)]
mod tests;

use canvas::FigView;
use diagram::{Act, Diagram};
use icons::Icon;
use eframe::egui::{self, text::CCursor, Color32, FontId, Key, KeyboardShortcut, Modifiers, RichText, TextStyle};
use engine::{Engine, Event, Var};
use std::collections::{BTreeMap, BTreeSet};
use rustlab_core::controls::{Action, FileAsk, FileKind, UiEvent};
use rustlab_core::sim::{commands, mdl, Model};
use std::path::{Path, PathBuf};
use std::sync::{atomic::Ordering, Arc};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Out,
    Echo,
    Error,
}
struct Doc {
    id: u64,
    path: Option<PathBuf>,
    text: String,
    saved: String,
}
impl Doc {
    fn dirty(&self) -> bool {
        self.text != self.saved
    }
    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
    }
}
#[derive(Clone, Copy)]
enum Ask {
    CloseTab(usize),
    Quit,
}

/// Panels the user can hide.
struct Show {
    files: bool,
    vars: bool,
    command: bool,
}

pub struct App {
    engine: Engine,
    // Command window
    lines: Vec<(Kind, String)>,
    /// The last line has not been ended by a newline yet.
    open: bool,
    input: String,
    history: Vec<String>,
    hist_at: Option<usize>,
    /// Lines of an unfinished statement.
    pending: String,
    prompt: Option<String>,
    busy: bool,
    /// A callback of a figure window is running.
    callback: bool,
    focus_input: bool,
    caret_end: bool,
    completions: Vec<String>,
    names: Vec<String>,
    // Panels
    vars: Vec<Var>,
    cwd: PathBuf,
    files: Vec<(String, bool)>,
    figs: BTreeMap<u32, FigView>,
    docs: Vec<Doc>,
    cur: usize,
    next_id: u64,
    selection: String,
    /// First and last line touched by the editor's selection.
    caret_lines: (usize, usize),
    /// Lines to select again after a button changed them.
    reselect: Option<(usize, usize)>,
    editing: bool,
    // Toolstrip
    tab: ribbon::Tab,
    ribbon_open: bool,
    folded_before: bool,
    show: Show,
    /// Workspace variables chosen for plotting, in click order.
    picked: Vec<String>,
    picked_file: Option<String>,
    new_figure: bool,
    trail: Vec<PathBuf>,
    trail_at: usize,
    message: Option<String>,
    ask: Option<Ask>,
    quitting: bool,
    help: bool,
    // Block diagrams
    diagrams: Vec<Diagram>,
    /// Every model the interpreter holds, open in a window or not.
    models: BTreeSet<String>,
    /// Counts changes sent to the interpreter.
    stamp: u64,
    /// The model whose run or scope the interpreter is busy with.
    simulating: Option<String>,
}

const MAX_LINES: usize = 20_000;
const SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const NEW: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::N);
const RUN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F5);
const RUN_SEL: KeyboardShortcut = KeyboardShortcut::new(Modifiers::NONE, Key::F9);
const STOP: KeyboardShortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::C);

impl App {
    pub fn new(ctx: &egui::Context, files: Vec<PathBuf>) -> Self {
        ctx.all_styles_mut(|s| {
            s.text_styles.insert(TextStyle::Monospace, FontId::monospace(13.0));
            s.spacing.button_padding = egui::vec2(8.0, 3.0);
        });
        let c = ctx.clone();
        let mut a = App {
            engine: Engine::start(Arc::new(move || c.request_repaint())),
            lines: vec![],
            open: false,
            input: String::new(),
            history: vec![],
            hist_at: None,
            pending: String::new(),
            prompt: None,
            busy: true,
            callback: false,
            focus_input: true,
            caret_end: false,
            completions: vec![],
            names: vec![],
            vars: vec![],
            cwd: PathBuf::new(),
            files: vec![],
            figs: BTreeMap::new(),
            docs: vec![],
            cur: 0,
            next_id: 0,
            selection: String::new(),
            caret_lines: (0, 0),
            reselect: None,
            editing: false,
            tab: ribbon::Tab::Home,
            ribbon_open: true,
            folded_before: true,
            show: Show { files: true, vars: true, command: true },
            picked: vec![],
            picked_file: None,
            new_figure: false,
            trail: vec![],
            trail_at: 0,
            message: None,
            ask: None,
            quitting: false,
            help: false,
            diagrams: vec![],
            models: BTreeSet::new(),
            stamp: 0,
            simulating: None,
        };
        a.print(Kind::Out, &format!("RustLab {} - type 'help' for a list of functions.\n\n", env!("CARGO_PKG_VERSION")));
        for f in files {
            a.open_doc(&f);
        }
        if a.docs.is_empty() {
            a.new_doc();
            a.tab = ribbon::Tab::Home;
        }
        a
    }

    // ---- command window ----

    fn print(&mut self, k: Kind, s: &str) {
        for (i, part) in s.split('\n').enumerate() {
            if i > 0 {
                if !self.open {
                    self.lines.push((k, String::new()));
                }
                self.open = false;
            }
            if part.is_empty() {
                continue;
            }
            if !self.open {
                self.lines.push((k, String::new()));
                self.open = true;
            }
            let l = &mut self.lines.last_mut().unwrap().1;
            for c in part.chars() {
                match c {
                    // Progress counters erase with backspaces.
                    '\u{8}' => {
                        l.pop();
                    }
                    '\r' => {}
                    c => l.push(c),
                }
            }
        }
        if self.lines.len() > MAX_LINES {
            let n = self.lines.len() - MAX_LINES;
            self.lines.drain(..n);
        }
    }
    fn end_line(&mut self) {
        if self.open {
            self.open = false;
        }
    }
    fn events(&mut self, ctx: &egui::Context) {
        for e in self.engine.events() {
            match e {
                Event::Text(s) => self.print(Kind::Out, &s),
                Event::Error(s) => {
                    self.end_line();
                    self.print(Kind::Error, &format!("{s}\n\n"));
                    let n = self.simulating.take();
                    if let Some(d) = self.diagrams.iter_mut().find(|d| Some(&d.known) == n.as_ref()) {
                        d.error = s.trim_start_matches("Error: ").trim().into();
                    }
                }
                Event::Clear => {
                    self.lines.clear();
                    self.open = false;
                }
                Event::Input(p) => {
                    // Everything before the last line break is ordinary output.
                    let (head, last) = p.rsplit_once('\n').map_or(("", p.as_str()), |(h, l)| (h, l));
                    if !head.is_empty() {
                        self.print(Kind::Out, &format!("{head}\n"));
                    }
                    self.prompt = Some(last.into());
                    self.focus_input = true;
                }
                Event::Figures(f) => {
                    self.figs.retain(|k, _| f.contains_key(k));
                    for (k, f) in f {
                        match self.figs.get_mut(&k) {
                            Some(v) => v.set(f),
                            None => {
                                self.figs.insert(k, FigView::new(f));
                            }
                        }
                    }
                }
                Event::Choose(a) => {
                    let p = choose(&a, &self.cwd);
                    self.engine.chosen(p);
                }
                Event::Url(u) => ctx.open_url(egui::OpenUrl::new_tab(u)),
                Event::Callback => self.callback = true,
                Event::Ready { vars, names } => {
                    self.callback = false;
                    (self.vars, self.names) = (vars, names);
                }
                Event::Edit(p) => {
                    if p.as_os_str().is_empty() {
                        self.new_doc();
                    } else {
                        self.open_doc(&p);
                    }
                }
                Event::Models { models, displays, show, stamp } => self.sync(models, displays, show, stamp),
                Event::Done { incomplete, vars, names } => {
                    self.busy = false;
                    // An error has taken the name away.
                    let n = self.simulating.take();
                    let dir = std::env::current_dir().unwrap_or_default();
                    for d in self.diagrams.iter_mut() {
                        if std::mem::take(&mut d.making) && Some(&d.known) == n.as_ref() {
                            d.generated(&dir);
                        }
                    }
                    self.diagrams.iter_mut().for_each(|d| d.running = false);
                    self.prompt = None;
                    if !incomplete {
                        self.pending.clear();
                        self.end_line();
                    }
                    (self.vars, self.names) = (vars, names);
                    self.cwd = std::env::current_dir().unwrap_or_default();
                    self.visited();
                    self.list_files();
                }
                Event::Quit => {
                    if self.unsaved() {
                        // The interpreter is gone but unsaved work must not be.
                        let c = ctx.clone();
                        self.engine = Engine::start(Arc::new(move || c.request_repaint()));
                        self.ask = Some(Ask::Quit);
                    } else {
                        self.quitting = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }
    /// Run text as if it had been typed at the prompt.
    fn exec(&mut self, s: &str) {
        self.end_line();
        for (i, l) in s.trim_end().split('\n').enumerate() {
            let p = if i == 0 && self.pending.is_empty() { ">> " } else { "   " };
            self.print(Kind::Echo, &format!("{p}{l}\n"));
        }
        self.pending.push_str(s);
        self.pending.push('\n');
        self.busy = true;
        self.engine.prompt(self.pending.clone());
    }
    fn submit(&mut self) {
        let s = std::mem::take(&mut self.input);
        self.hist_at = None;
        self.completions.clear();
        self.focus_input = true;
        if let Some(p) = self.prompt.take() {
            self.print(Kind::Out, &format!("{p}{s}\n"));
            self.engine.answer(s);
            return;
        }
        if !s.trim().is_empty() && self.history.last() != Some(&s) {
            self.history.push(s.clone());
        }
        self.exec(&s);
    }
    fn recall(&mut self, up: bool) {
        let n = self.history.len();
        let at = self.hist_at.unwrap_or(n);
        let at = if up { at.saturating_sub(1) } else { (at + 1).min(n) };
        self.input = self.history.get(at).cloned().unwrap_or_default();
        self.hist_at = (at < n).then_some(at);
        self.caret_end = true;
    }
    fn complete(&mut self) {
        let start = self.input.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + self.input[i..].chars().next().map_or(1, char::len_utf8));
        let w = self.input[start..].to_string();
        if w.is_empty() {
            return;
        }
        let m: Vec<String> = self.names.iter().filter(|n| n.starts_with(&w)).cloned().collect();
        if let Some(first) = m.first() {
            // Extend to the longest prefix all candidates share.
            let mut k = first.len();
            for x in &m {
                k = first.bytes().zip(x.bytes()).take(k).take_while(|(a, b)| a == b).count();
            }
            self.input.replace_range(start.., &first[..k]);
            self.caret_end = true;
        }
        self.completions = if m.len() > 1 { m } else { vec![] };
    }

    // ---- documents ----

    fn new_doc(&mut self) {
        self.next_id += 1;
        self.docs.push(Doc { id: self.next_id, path: None, text: String::new(), saved: String::new() });
        self.tab = ribbon::Tab::Editor;
        self.cur = self.docs.len() - 1;
    }
    fn open_doc(&mut self, p: &Path) {
        let p = std::path::absolute(p).unwrap_or(p.into());
        if p.extension().is_some_and(|e| e == "mdl" || e == "slx") {
            self.busy = true;
            self.engine.open_model(p);
            return;
        }
        self.tab = ribbon::Tab::Editor;
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.cur = i;
            return;
        }
        // The program of an app opens as a new file, since only App Designer can write the app itself.
        if p.extension().is_some_and(|e| e == "mlapp") {
            match std::fs::read(&p).map_err(|e| e.to_string()).and_then(|b| rustlab_core::interp::app_code(&b).map_err(|e| e.msg)) {
                Ok(t) => {
                    self.new_doc();
                    self.docs[self.cur].text = t;
                }
                Err(e) => self.message = Some(format!("Cannot open {}: {e}", p.display())),
            }
            return;
        }
        let text = match std::fs::read_to_string(&p) {
            Ok(t) => t.replace("\r\n", "\n"),
            // `edit newname` starts a new file.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                self.message = Some(format!("Cannot open {}: {e}", p.display()));
                return;
            }
        };
        // Reuse the pristine tab the program starts with.
        if self.docs.len() == 1 && self.docs[0].path.is_none() && self.docs[0].text.is_empty() {
            self.docs.clear();
        }
        self.next_id += 1;
        self.docs.push(Doc { id: self.next_id, path: Some(p), saved: text.clone(), text });
        self.cur = self.docs.len() - 1;
    }
    fn open_dialog(&mut self) {
        if let Some(v) = rfd::FileDialog::new().set_directory(&self.cwd).add_filter("MATLAB code and models", &["m", "slx", "mdl", "mlapp"]).add_filter("All files", &["*"]).pick_files() {
            for p in v {
                self.open_doc(&p);
            }
        }
    }
    /// Save a document; false when the user cancelled or writing failed.
    fn save(&mut self, i: usize, ask_name: bool) -> bool {
        let Some(d) = self.docs.get(i) else { return false };
        let path = match (&d.path, ask_name) {
            (Some(p), false) => p.clone(),
            _ => match rfd::FileDialog::new().set_directory(&self.cwd).set_file_name(if d.path.is_some() { d.name() } else { "untitled.m".into() }).add_filter("MATLAB code", &["m"]).save_file() {
                Some(p) => p,
                None => return false,
            },
        };
        if let Err(e) = std::fs::write(&path, &d.text) {
            self.message = Some(format!("Cannot save {}: {e}", path.display()));
            return false;
        }
        let d = &mut self.docs[i];
        d.saved = d.text.clone();
        d.path = Some(path);
        self.list_files();
        true
    }
    fn close_doc(&mut self, i: usize) {
        self.docs.remove(i);
        if self.docs.is_empty() {
            self.new_doc();
        } else if self.cur > i || self.cur >= self.docs.len() {
            self.cur -= 1;
        }
    }
    fn run_doc(&mut self) {
        if self.busy {
            return;
        }
        let Some(d) = self.docs.get(self.cur) else { return };
        if d.text.trim().is_empty() {
            return;
        }
        match d.path.clone() {
            // Untitled text runs as is.
            None => {
                let t = d.text.clone();
                self.end_line();
                self.print(Kind::Echo, ">> % Untitled\n");
                self.pending.clear();
                self.busy = true;
                self.engine.run(t);
            }
            Some(p) => {
                if d.dirty() && !self.save(self.cur, false) {
                    return;
                }
                self.end_line();
                self.pending.clear();
                self.print(Kind::Echo, &format!(">> {}\n", p.file_stem().unwrap_or_default().to_string_lossy()));
                self.busy = true;
                self.engine.run_file(p);
            }
        }
    }
    fn run_selection(&mut self) {
        if !self.busy && !self.selection.trim().is_empty() {
            self.pending.clear();
            let s = self.selection.clone();
            self.exec(&s);
        }
    }
    fn list_files(&mut self) {
        let mut v: Vec<(String, bool)> = std::fs::read_dir(&self.cwd)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path().is_dir()))
            .filter(|e| !e.0.starts_with('.'))
            .collect();
        v.sort_by_key(|e| (!e.1, e.0.to_lowercase()));
        self.files = v;
    }
    fn cd(&mut self, p: &Path) {
        if !self.busy {
            let q = p.to_string_lossy().replace('\'', "''");
            self.pending.clear();
            self.exec(&format!("cd '{q}'"));
        }
    }

    // ---- user interface ----

    fn stop(&mut self) {
        self.engine.stop();
        if self.prompt.take().is_some() {
            self.engine.answer(String::new());
        }
    }
    fn files_ui(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if panels::title(ui, "Current Folder", "", true) {
            self.show.files = false;
        }
        panels::header(ui, &[("Name", 28.0)]);
        let (mut go, mut pick) = (None, None);
        egui::ScrollArea::vertical().id_salt("files").auto_shrink(false).show_rows(ui, panels::ROW, self.files.len(), |ui, r| {
            for (n, dir) in &self.files[r] {
                let code = n.ends_with(".m") || n.ends_with(".mlapp");
                let icon = if *dir {
                    Icon::Folder
                } else if code {
                    Icon::File
                } else if n.ends_with(".mdl") || n.ends_with(".slx") {
                    Icon::Model
                } else if n.ends_with(".mat") || n.ends_with(".csv") {
                    Icon::Table
                } else {
                    Icon::Page
                };
                let resp = panels::row(ui, Some(icon), &[(n, 28.0, false)], self.picked_file.as_ref() == Some(n), !*dir && icon == Icon::Page);
                if resp.double_clicked() {
                    go = Some((n.clone(), *dir));
                }
                if resp.on_hover_text(n).clicked() {
                    pick = Some(n.clone());
                }
            }
        });
        if pick.is_some() {
            self.picked_file = pick;
        }
        if let Some((n, dir)) = go {
            let p = self.cwd.join(&n);
            if dir {
                self.cd(&p);
            } else if n.ends_with(".mat") && !self.busy {
                self.pending.clear();
                self.exec(&format!("load('{}')", n.replace('\'', "''")));
            } else {
                self.open_doc(&p);
            }
        }
    }
    fn vars_ui(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        if panels::title(ui, "Workspace", "", true) {
            self.show.vars = false;
        }
        // Columns share the width; the value takes what the others leave.
        let w = ui.available_width();
        let name = self.vars.iter().map(|v| v.name.chars().count()).max().unwrap_or(0).clamp(5, 16) as f32 * 7.6 + 40.0;
        let (class, size) = ((w - 62.0).max(name + 130.0), (w - 128.0).max(name + 64.0));
        panels::header(ui, &[("Name", 28.0), ("Value", name), ("Size", size), ("Class", class)]);
        if self.vars.is_empty() {
            egui::Frame::NONE.inner_margin(8).show(ui, |ui| ui.weak("Variables you create appear here."));
            ui.allocate_space(ui.available_size());
            return;
        }
        let (mut show, mut pick) = (None, None);
        egui::ScrollArea::vertical().id_salt("vars").auto_shrink(false).show_rows(ui, panels::ROW, self.vars.len(), |ui, r| {
            for v in &self.vars[r] {
                let cols = [(v.name.as_str(), 28.0, true), (v.value.as_str(), name, true), (v.size.as_str(), size, false), (v.class.as_str(), class, false)];
                let r = panels::row(ui, Some(Icon::Table), &cols, self.picked.contains(&v.name), false);
                if r.double_clicked() {
                    show = Some(v.name.clone());
                }
                if r.on_hover_text(format!("{} = {}\n{} {}\nClick to select for plotting, double-click to display", v.name, v.value, v.size, v.class)).clicked() {
                    pick = Some(v.name.clone());
                }
            }
        });
        if let Some(n) = pick {
            let add = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            if !add {
                self.picked = vec![n];
            } else if let Some(i) = self.picked.iter().position(|p| *p == n) {
                self.picked.remove(i);
            } else {
                self.picked.push(n);
            }
        }
        if let Some(n) = show.filter(|_| !self.busy) {
            self.pending.clear();
            self.exec(&n);
        }
    }
    fn command_ui(&mut self, ui: &mut egui::Ui) {
        let note = match (self.busy, &self.prompt) {
            (true, Some(_)) => "waiting for input",
            (true, None) => "running…",
            _ => "",
        };
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if panels::title(ui, "Command Window", note, true) {
                self.show.command = false;
            }
        });
        egui::Frame::NONE.inner_margin(egui::Margin { left: 8, right: 4, top: 2, bottom: 2 }).show(ui, |ui| self.console_ui(ui));
    }
    fn console_ui(&mut self, ui: &mut egui::Ui) {
        let dark = ui.visuals().dark_mode;
        let color = |k: Kind| match k {
            Kind::Out => ui.visuals().text_color(),
            Kind::Echo => ui.visuals().strong_text_color(),
            Kind::Error if dark => Color32::from_rgb(0xff, 0x8a, 0x80),
            Kind::Error => Color32::from_rgb(0xb3, 0x1b, 0x1b),
        };
        let colors = [Kind::Out, Kind::Echo, Kind::Error].map(color);
        let row = ui.text_style_height(&TextStyle::Monospace);
        let below = if self.completions.is_empty() { 34.0 } else { 58.0 };
        let id = ui.make_persistent_id("command_input");
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::both().id_salt("output").auto_shrink([false, true]).stick_to_bottom(true).max_height((ui.available_height() - below).max(40.0)).show_rows(ui, row, self.lines.len(), |ui, r| {
                for (k, l) in &self.lines[r] {
                    ui.add(egui::Label::new(RichText::new(if l.is_empty() { " " } else { l }).monospace().color(colors[*k as usize])).extend());
                }
            });
        });
        if !self.completions.is_empty() {
            let mut pick = None;
            egui::ScrollArea::horizontal().id_salt("completions").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for c in self.completions.iter().take(60) {
                        if ui.small_button(c).clicked() {
                            pick = Some(c.clone());
                        }
                    }
                });
            });
            if let Some(c) = pick {
                let start = self.input.rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + self.input[i..].chars().next().map_or(1, char::len_utf8));
                self.input.replace_range(start.., &c);
                self.completions.clear();
                (self.focus_input, self.caret_end) = (true, true);
            }
        }
        ui.horizontal_top(|ui| {
            // Typed text lines up with the echoed lines above.
            ui.spacing_mut().item_spacing.x = 0.0;
            let p = match &self.prompt {
                Some(p) => p.clone(),
                None if self.pending.is_empty() || self.busy => ">> ".into(),
                None => "   ".into(),
            };
            ui.monospace(p);
            let ready = !self.busy || self.prompt.is_some();
            if ready && ui.memory(|m| m.has_focus(id)) {
                let single = !self.input.contains('\n');
                let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
                if key(Key::Enter) {
                    self.submit();
                } else if single && key(Key::ArrowUp) {
                    self.recall(true);
                } else if single && key(Key::ArrowDown) {
                    self.recall(false);
                } else if key(Key::Tab) {
                    self.complete();
                } else if key(Key::Escape) {
                    self.input.clear();
                    self.pending.clear();
                    self.completions.clear();
                }
            }
            if !ready && ui.memory(|m| m.has_focus(id)) {
                self.focus_input = true;
            }
            let keys = egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true };
            let rows = self.input.split('\n').count().min(6);
            let mut out = egui::TextEdit::multiline(&mut self.input).id(id).font(TextStyle::Monospace).desired_rows(rows).desired_width(f32::INFINITY).event_filter(keys).interactive(ready).frame(egui::Frame::NONE).margin(egui::Margin::ZERO).show(ui);
            out.response.response.clone().accessible_name("Command");
            if out.response.changed() {
                self.completions.clear();
            }
            if self.caret_end {
                self.caret_end = false;
                let e = CCursor::new(self.input.chars().count());
                out.state.cursor.set_char_range(Some(egui::text::CCursorRange::one(e)));
                out.state.store(ui.ctx(), id);
            }
            // Submitting disables the field, so wait until it can hold focus again.
            if self.focus_input && (!self.busy || self.prompt.is_some()) {
                self.focus_input = false;
                ui.memory_mut(|m| m.request_focus(id));
            }
        });
        // A panel shrinks to its contents, so claim any remainder. Clicking it goes to the prompt.
        let left = ui.available_size();
        if ui.allocate_response(left, egui::Sense::click()).clicked() {
            self.focus_input = true;
        }
    }
    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let at = self.docs.get(self.cur).and_then(|d| d.path.as_ref()).map_or(String::new(), |p| p.display().to_string());
        panels::title(ui, "Editor", &at, false);
        let docs: Vec<_> = self.docs.iter().map(|d| (d.name(), d.path.as_ref().map_or(String::new(), |p| p.display().to_string()), d.dirty())).collect();
        let mut close = None;
        match panels::doc_tabs(ui, &docs, self.cur) {
            Some(panels::TabAction::Select(i)) => (self.cur, self.tab) = (i, ribbon::Tab::Editor),
            Some(panels::TabAction::Close(i)) => close = Some(i),
            Some(panels::TabAction::New) => self.new_doc(),
            None => {}
        }
        if let Some(i) = close {
            if self.docs[i].dirty() {
                self.ask = Some(Ask::CloseTab(i));
            } else {
                self.close_doc(i);
            }
        }
        ui.add_space(4.0);
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let dark = ui.visuals().dark_mode;
        let font = TextStyle::Monospace.resolve(ui.style());
        let weak = ui.visuals().weak_text_color();
        let (id, selection, caret_lines, reselect, editing) = (d.id, &mut self.selection, &mut self.caret_lines, &mut self.reselect, &mut self.editing);
        egui::ScrollArea::both().id_salt(("editor", id)).auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let n = d.text.split('\n').count();
                let digits = n.to_string().len().max(3);
                let char_w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
                let (gutter, _) = ui.allocate_exact_size(egui::vec2(char_w * (digits + 1) as f32, 1.0), egui::Sense::hover());
                let f2 = font.clone();
                // Re-colouring only happens when the text changed.
                let mut layouter = |ui: &egui::Ui, t: &dyn egui::TextBuffer, _w: f32| {
                    let key = egui::Id::unique(("highlight", id));
                    let h = egui::util::hash((t.as_str(), dark));
                    if let Some((k, j)) = ui.data(|m| m.get_temp::<(u64, Arc<egui::text::LayoutJob>)>(key)) {
                        if k == h {
                            return ui.fonts_mut(|f| f.layout_job((*j).clone()));
                        }
                    }
                    let j = highlight::layout(t.as_str(), f2.clone(), dark);
                    ui.data_mut(|m| m.insert_temp(key, (h, Arc::new(j.clone()))));
                    ui.fonts_mut(|f| f.layout_job(j))
                };
                let size = ui.available_size();
                let mut out = egui::TextEdit::multiline(&mut d.text).id_salt(("doc", id)).code_editor().frame(egui::Frame::NONE).desired_width(size.x).min_size(size).layouter(&mut layouter).show(ui);
                out.response.response.clone().accessible_name("Script text");
                let clip = ui.clip_rect();
                for (i, r) in out.galley.rows.iter().enumerate() {
                    let y = out.galley_pos.y + r.rect().min.y;
                    if y > clip.max.y {
                        break;
                    }
                    if y + r.rect().height() >= clip.min.y {
                        ui.painter().text(egui::pos2(gutter.max.x - char_w * 0.5, y), egui::Align2::RIGHT_TOP, i + 1, font.clone(), weak);
                    }
                }
                if let Some((a, b)) = reselect.take() {
                    let start = |n: usize| d.text.split_inclusive('\n').take(n).map(|l| l.chars().count()).sum::<usize>();
                    let end = start(b) + d.text.split('\n').nth(b).map_or(0, |l| l.chars().count());
                    out.state.cursor.set_char_range(Some(egui::text::CCursorRange::two(CCursor::new(start(a)), CCursor::new(end))));
                    out.state.clone().store(ui.ctx(), out.response.response.id);
                    out.response.response.request_focus();
                }
                *editing = out.response.response.has_focus();
                // The stored range outlives the focus, so buttons can use it.
                let range = out.state.cursor.char_range();
                *selection = range.filter(|r| !r.is_empty()).map(|r| r.slice_str(&d.text).to_string()).unwrap_or_default();
                let line = |c: usize| d.text.chars().take(c).filter(|c| *c == '\n').count();
                *caret_lines = range.map_or((0, 0), |r| {
                    let [a, b] = r.sorted_cursors();
                    (line(a.index.into()), line(b.index.into()))
                });
            });
        });
    }
    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(m) = self.message.clone() {
            egui::Modal::new(egui::Id::unique("message")).show(ctx, |ui| {
                ui.label(m);
                ui.add_space(8.0);
                if ui.button("OK").clicked() {
                    self.message = None;
                }
            });
        }
        if let Some(a) = self.ask {
            egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
                let which: Vec<String> = match a {
                    Ask::CloseTab(i) => vec![self.docs[i].name()],
                    Ask::Quit => self.docs.iter().filter(|d| d.dirty()).map(|d| d.name()).chain(self.diagrams.iter().filter(|d| d.model.dirty).map(|d| d.model.name.clone())).collect(),
                };
                ui.heading("Save changes?");
                ui.label(format!("Unsaved: {}", which.join(", ")));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let save = ui.button("Save").clicked();
                    let drop = ui.button("Don't save").clicked();
                    if ui.button("Cancel").clicked() {
                        self.ask = None;
                    }
                    if !save && !drop {
                        return;
                    }
                    let todo: Vec<usize> = match a {
                        Ask::CloseTab(i) => vec![i],
                        Ask::Quit => (0..self.docs.len()).filter(|i| self.docs[*i].dirty()).collect(),
                    };
                    if save && !todo.into_iter().all(|i| self.save(i, false)) {
                        return;
                    }
                    if save && matches!(a, Ask::Quit) && !(0..self.diagrams.len()).all(|i| !self.diagrams[i].model.dirty || self.save_model(i, false)) {
                        return;
                    }
                    self.ask = None;
                    match a {
                        Ask::CloseTab(i) => self.close_doc(i),
                        Ask::Quit => {
                            self.quitting = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    }
                });
            });
        }
        egui::Window::new("About RustLab").open(&mut self.help).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(format!("RustLab {} — a free, open-source environment for MATLAB-language programs.", env!("CARGO_PKG_VERSION")));
            ui.weak("Not affiliated with or endorsed by The MathWorks, Inc.");
            ui.add_space(8.0);
            egui::Grid::new("keys").num_columns(2).spacing([20.0, 4.0]).show(ui, |ui| {
                for (k, t) in [("F5", "Run the open script"), ("F9", "Run the selected text"), ("Ctrl+C", "Stop the running command"), ("Up / Down", "Previous commands"), ("Tab", "Complete a name"), ("Shift+Enter", "New line in the command window")] {
                    ui.monospace(k);
                    ui.label(t);
                    ui.end_row();
                }
            });
        });
    }
    fn unsaved(&self) -> bool {
        self.docs.iter().any(|d| d.dirty()) || self.diagrams.iter().any(|d| d.model.dirty)
    }

    // ---- block diagrams ----

    /// Take over what commands did to the models.
    fn sync(&mut self, models: BTreeMap<String, Model>, displays: BTreeMap<String, Vec<f64>>, show: Option<String>, stamp: u64) {
        // A window with changes still on their way knows better.
        self.diagrams.retain(|d| d.sent > stamp || models.contains_key(&d.known));
        for d in &mut self.diagrams {
            d.displays = displays.clone();
            if let (true, Some(m)) = (d.sent <= stamp, models.get(&d.known)) {
                d.update(m);
            }
        }
        self.models = models.keys().cloned().chain(self.diagrams.iter().map(|d| d.known.clone())).collect();
        let Some(path) = show else { return };
        let name = path.split('/').next().unwrap_or("");
        if !self.diagrams.iter().any(|d| d.known == name) {
            let Some(m) = models.get(name) else { return };
            self.show_model(m.clone());
            self.diagrams.last_mut().unwrap().displays = displays;
        }
        if let Some(d) = self.diagrams.iter_mut().find(|d| d.known == name) {
            d.go(&path);
            d.raise = true;
        }
    }
    fn show_model(&mut self, m: Model) {
        self.next_id += 1;
        self.diagrams.push(Diagram::new(m, self.next_id));
    }
    fn new_model(&mut self) {
        let n = (0..).map(|i| if i == 0 { "untitled".to_string() } else { format!("untitled{i}") }).find(|n| !self.models.contains(n)).unwrap();
        self.models.insert(n.clone());
        self.show_model(Model::new(&n));
        self.send_model(self.diagrams.len() - 1);
    }
    fn open_model_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new().set_directory(&self.cwd).add_filter("Model", &["slx", "mdl"]).pick_file() {
            self.open_doc(&p);
        }
    }
    /// Bring a model's window to the front, opening one if it has none.
    fn raise_model(&mut self, name: &str) {
        if let Some(d) = self.diagrams.iter_mut().find(|d| d.known == name) {
            d.raise = true;
        } else if !self.busy {
            self.busy = true;
            self.engine.run(format!("open_system('{name}')"));
        }
    }
    /// Open a built-in example as a new model, so saving asks where to put it.
    fn example_model(&mut self, name: &str, text: &str) {
        if self.models.contains(name) {
            return self.raise_model(name);
        }
        match mdl::read(text) {
            Ok((mut m, _)) => {
                m.name = name.into();
                self.models.insert(name.into());
                self.show_model(m);
                self.send_model(self.diagrams.len() - 1);
            }
            Err(e) => self.message = Some(e.msg),
        }
    }
    fn send_model(&mut self, i: usize) {
        self.stamp += 1;
        let d = &mut self.diagrams[i];
        d.sent = self.stamp;
        self.engine.model(self.stamp, &d.known, Some(d.model.clone()));
        d.known = d.model.name.clone();
    }
    /// Save a model; false when the user cancelled or writing failed.
    fn save_model(&mut self, i: usize, ask_name: bool) -> bool {
        let m = &self.diagrams[i].model;
        let path = match (&m.path, ask_name) {
            (Some(p), false) => p.clone(),
            _ => match rfd::FileDialog::new().set_directory(&self.cwd).set_file_name(format!("{}.slx", m.name)).add_filter("Simulink model", &["slx"]).add_filter("Text model", &["mdl"]).save_file() {
                Some(p) => p,
                None => return false,
            },
        };
        self.write_model(i, path)
    }
    fn write_model(&mut self, i: usize, path: PathBuf) -> bool {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let valid = name.starts_with(|c: char| c.is_alphabetic()) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        let m = &mut self.diagrams[i].model;
        let r = if !valid {
            Err(format!("'{name}' is not a valid model name. Use letters, digits and underscores."))
        } else if name != m.name && self.models.contains(&name) {
            Err(format!("Another model named '{name}' is open. Close it first."))
        } else {
            commands::save(m, Some(path)).map_err(|e| e.msg)
        };
        if let Err(e) = r {
            self.diagrams[i].error = e;
            return false;
        }
        self.models.remove(&m.name);
        m.name = name.clone();
        self.models.insert(name);
        self.send_model(i);
        self.list_files();
        true
    }
    fn close_model(&mut self, i: usize) {
        let d = self.diagrams.remove(i);
        self.stamp += 1;
        self.models.remove(&d.known);
        self.engine.model(self.stamp, &d.known, None);
    }
    fn model_windows(&mut self, ctx: &egui::Context) {
        let mut acts = vec![];
        for d in &mut self.diagrams {
            d.control = self.engine.control.clone();
            let id = egui::ViewportId::from_hash_of(("model", d.uid));
            let b = egui::ViewportBuilder::default().with_title(d.title()).with_inner_size([1040.0, 700.0]).with_min_inner_size([480.0, 320.0]);
            let busy = self.busy;
            ctx.show_viewport_immediate(id, b, |ui, class| {
                if class == egui::ViewportClass::EmbeddedWindow {
                    ui.set_min_size(egui::vec2(1000.0, 640.0));
                }
                let uid = d.uid;
                acts.extend(d.ui(ui, busy).into_iter().map(|a| (uid, a)));
            });
            if std::mem::take(&mut d.raise) {
                ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
            }
        }
        for (uid, a) in acts {
            let Some(i) = self.diagrams.iter().position(|d| d.uid == uid) else { continue };
            match a {
                Act::Send => self.send_model(i),
                Act::Run if !self.busy => {
                    let d = &mut self.diagrams[i];
                    d.error.clear();
                    d.running = true;
                    self.busy = true;
                    self.simulating = Some(d.known.clone());
                    self.engine.simulate(d.known.clone());
                }
                Act::Scope(p) => {
                    let d = &mut self.diagrams[i];
                    d.error.clear();
                    self.busy = true;
                    self.simulating = Some(d.known.clone());
                    self.engine.scope(p);
                }
                Act::Run => {}
                Act::Stop => {
                    // The simulation ends at its next step and keeps its results; a second click breaks it off.
                    let c = &self.engine.control;
                    if !c.running.load(Ordering::Relaxed) || c.stop.swap(true, Ordering::Relaxed) {
                        self.stop();
                    }
                }
                Act::Generate if !self.busy => {
                    let d = &mut self.diagrams[i];
                    d.error.clear();
                    d.making = true;
                    self.busy = true;
                    self.simulating = Some(d.known.clone());
                    let s = format!("rtwbuild('{}');", d.known.replace('\'', "''"));
                    self.engine.run(s);
                }
                Act::Generate => {}
                Act::Command(s) if !self.busy => {
                    self.busy = true;
                    self.simulating = Some(self.diagrams[i].known.clone());
                    self.engine.run(s);
                }
                Act::Command(_) => {}
                Act::New => self.new_model(),
                Act::Open => self.open_model_dialog(),
                Act::Save(ask) => {
                    self.save_model(i, ask);
                }
                Act::Close(save) => {
                    if !save || self.save_model(i, false) {
                        self.close_model(i);
                    }
                }
            }
        }
    }
    fn figures(&mut self, ctx: &egui::Context) {
        let mut out = vec![];
        for (n, f) in self.figs.iter_mut().filter(|f| f.1.fig.visible && !f.1.closed) {
            let b = egui::ViewportBuilder::default().with_title(f.title()).with_inner_size(f.window());
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("figure", n)), b, |ui, class| {
                if class == egui::ViewportClass::EmbeddedWindow {
                    // No native windows here: egui already wrapped us in one.
                    out.extend(f.ui(ui, true));
                } else {
                    let p = egui::CentralPanel::default();
                    let p = if f.fig.bare { p.frame(egui::Frame::NONE) } else { p };
                    p.show(ui, |ui| out.extend(f.ui(ui, false)));
                }
                if ui.input(|i| i.viewport().close_requested()) {
                    if f.fig.keep {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    } else {
                        f.closed = true;
                    }
                    out.push(UiEvent { fig: *n, id: 0, what: Action::Close });
                }
            });
        }
        out.into_iter().for_each(|e| self.engine.ui(e));
    }
}
/// Ask the user for files.
fn choose(a: &FileAsk, cwd: &Path) -> Option<Vec<PathBuf>> {
    let mut d = rfd::FileDialog::new().set_title(&a.title);
    let start = cwd.join(&a.start);
    d = if start.is_dir() { d.set_directory(start) } else { d.set_directory(start.parent().filter(|p| p.is_dir()).unwrap_or(cwd)).set_file_name(a.start.file_name().unwrap_or_default().to_string_lossy()) };
    for (n, e) in &a.filters {
        d = d.add_filter(n, e);
    }
    match a.kind {
        FileKind::Open => d.pick_file().map(|p| vec![p]),
        FileKind::OpenMany => d.pick_files(),
        FileKind::Save => d.save_file().map(|p| vec![p]),
        FileKind::Folder => d.pick_folder().map(|p| vec![p]),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.events(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.unsaved() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.ask = Some(Ask::Quit);
        }
        let hit = |s: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(s));
        if self.ask.is_none() && self.message.is_none() {
            if hit(&SAVE) {
                self.save(self.cur, false);
            }
            if hit(&OPEN) {
                self.open_dialog();
            }
            if hit(&NEW) {
                self.new_doc();
            }
            if hit(&RUN) {
                self.run_doc();
            }
            if hit(&RUN_SEL) {
                self.run_selection();
            }
        }
        // On Windows and Linux Ctrl+C reaches us as a copy event.
        if (self.busy || self.callback) && (hit(&STOP) || (!cfg!(target_os = "macos") && (self.selection.is_empty() || !self.editing) && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))))) {
            self.stop();
        }
        egui::Panel::top("top").frame(egui::Frame::NONE).show(ui, |ui| {
            self.ribbon(ui);
        });
        let paper = panels::frame(ui);
        if self.show.files {
            egui::Panel::left("files").frame(paper).default_size(190.0).size_range(100.0..=500.0).show(ui, |ui| self.files_ui(ui));
        }
        if self.show.vars {
            egui::Panel::right("vars").frame(paper).default_size(350.0).size_range(140.0..=700.0).show(ui, |ui| self.vars_ui(ui));
        }
        if self.show.command {
            egui::Panel::bottom("command").frame(paper).resizable(true).default_size(330.0).size_range(120.0..=2000.0).show(ui, |ui| self.command_ui(ui));
        }
        egui::CentralPanel::default().frame(paper).show(ui, |ui| self.editor_ui(ui));
        self.dialogs(&ctx);
        self.model_windows(&ctx);
        self.figures(&ctx);
    }
}
