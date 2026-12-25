//! RustLab desktop environment: editor, command window, workspace, files and figures.
mod canvas;
mod engine;
mod highlight;
#[cfg(test)]
mod tests;

use canvas::FigView;
use eframe::egui::{self, text::CCursor, Color32, FontId, Key, KeyboardShortcut, Modifiers, RichText, TextStyle};
use engine::{Engine, Event, Var};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    message: Option<String>,
    ask: Option<Ask>,
    quitting: bool,
    help: bool,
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
            message: None,
            ask: None,
            quitting: false,
            help: false,
        };
        a.print(Kind::Out, &format!("RustLab {} - type 'help' for a list of functions.\n\n", env!("CARGO_PKG_VERSION")));
        for f in files {
            a.open_doc(&f);
        }
        if a.docs.is_empty() {
            a.new_doc();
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
                Event::Edit(p) => {
                    if p.as_os_str().is_empty() {
                        self.new_doc();
                    } else {
                        self.open_doc(&p);
                    }
                }
                Event::Done { incomplete, vars, names } => {
                    self.busy = false;
                    self.prompt = None;
                    if !incomplete {
                        self.pending.clear();
                        self.end_line();
                    }
                    (self.vars, self.names) = (vars, names);
                    self.cwd = std::env::current_dir().unwrap_or_default();
                    self.list_files();
                }
                Event::Quit => {
                    if self.docs.iter().any(|d| d.dirty()) {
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
        self.cur = self.docs.len() - 1;
    }
    fn open_doc(&mut self, p: &Path) {
        let p = std::path::absolute(p).unwrap_or(p.into());
        if let Some(i) = self.docs.iter().position(|d| d.path.as_ref() == Some(&p)) {
            self.cur = i;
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
        if let Some(v) = rfd::FileDialog::new().set_directory(&self.cwd).add_filter("MATLAB code", &["m"]).add_filter("All files", &["*"]).pick_files() {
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

    fn menu(&mut self, ui: &mut egui::Ui) {
        let sc = |c: &egui::Context, s: &KeyboardShortcut| c.format_shortcut(s);
        egui::MenuBar::new().ui(ui, |ui| {
            let c = ui.ctx().clone();
            ui.menu_button("File", |ui| {
                if ui.add(egui::Button::new("New script").shortcut_text(sc(&c, &NEW))).clicked() {
                    self.new_doc();
                }
                if ui.add(egui::Button::new("Open…").shortcut_text(sc(&c, &OPEN))).clicked() {
                    self.open_dialog();
                }
                ui.separator();
                if ui.add(egui::Button::new("Save").shortcut_text(sc(&c, &SAVE))).clicked() {
                    self.save(self.cur, false);
                }
                if ui.button("Save as…").clicked() {
                    self.save(self.cur, true);
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    c.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Run", |ui| {
                if ui.add_enabled(!self.busy, egui::Button::new("Run script").shortcut_text(sc(&c, &RUN))).clicked() {
                    self.run_doc();
                }
                if ui.add_enabled(!self.busy && !self.selection.is_empty(), egui::Button::new("Run selection").shortcut_text(sc(&c, &RUN_SEL))).clicked() {
                    self.run_selection();
                }
                if ui.add_enabled(self.busy, egui::Button::new("Stop").shortcut_text(sc(&c, &STOP))).clicked() {
                    self.stop();
                }
            });
            ui.menu_button("View", |ui| {
                let mut t = c.options(|o| o.theme_preference);
                for (p, n) in [(egui::ThemePreference::System, "Follow system"), (egui::ThemePreference::Light, "Light"), (egui::ThemePreference::Dark, "Dark")] {
                    if ui.radio_value(&mut t, p, n).clicked() {
                        c.set_theme(p);
                    }
                }
                ui.separator();
                if ui.button("Clear command window").clicked() {
                    self.lines.clear();
                    self.open = false;
                }
                if ui.add_enabled(!self.busy, egui::Button::new("Clear workspace")).clicked() {
                    self.pending.clear();
                    self.exec("clear");
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Shortcuts and about").clicked() {
                    self.help = true;
                }
            });
        });
    }
    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("New").clicked() {
                self.new_doc();
            }
            if ui.button("Open…").clicked() {
                self.open_dialog();
            }
            if ui.button("Save").clicked() {
                self.save(self.cur, false);
            }
            ui.separator();
            if ui.add_enabled(!self.busy, egui::Button::new("Run")).on_hover_text("Run the open script (F5)").clicked() {
                self.run_doc();
            }
            if ui.add_enabled(self.busy, egui::Button::new("Stop")).on_hover_text("Stop the running command (Ctrl+C)").clicked() {
                self.stop();
            }
            ui.separator();
            if ui.add_enabled(!self.busy, egui::Button::new("Up")).on_hover_text("Go to the parent folder").clicked() {
                if let Some(p) = self.cwd.parent().map(PathBuf::from) {
                    self.cd(&p);
                }
            }
            if ui.add_enabled(!self.busy, egui::Button::new("Folder…")).on_hover_text("Choose the current folder").clicked() {
                if let Some(p) = rfd::FileDialog::new().set_directory(&self.cwd).pick_folder() {
                    self.cd(&p);
                }
            }
            ui.add(egui::Label::new(self.cwd.display().to_string()).truncate());
        });
    }
    fn stop(&mut self) {
        self.engine.stop();
        if self.prompt.take().is_some() {
            self.engine.answer(String::new());
        }
    }
    fn files_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Current folder");
        ui.separator();
        let mut go = None;
        let h = ui.spacing().interact_size.y;
        egui::ScrollArea::both().id_salt("files").auto_shrink(false).show_rows(ui, h, self.files.len(), |ui, r| {
            for (n, dir) in &self.files[r] {
                let t = if *dir { format!("{n}/") } else { n.clone() };
                let m = *dir || n.ends_with(".m");
                if ui.add(egui::Button::selectable(false, if m { RichText::new(t) } else { RichText::new(t).weak() })).double_clicked() {
                    go = Some((n.clone(), *dir));
                }
            }
        });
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
        ui.strong("Workspace");
        ui.separator();
        if self.vars.is_empty() {
            ui.weak("Variables you create appear here.");
            return;
        }
        let mut show = None;
        egui::ScrollArea::both().id_salt("vars").auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("vars").num_columns(4).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Name", "Value", "Size", "Class"] {
                    ui.weak(h);
                }
                ui.end_row();
                for v in &self.vars {
                    if ui.add(egui::Button::selectable(false, RichText::new(&v.name).monospace())).on_hover_text("Double-click to display").double_clicked() {
                        show = Some(v.name.clone());
                    }
                    let s: String = v.value.chars().take(32).collect();
                    ui.monospace(if s.len() < v.value.len() { s + "…" } else { s });
                    ui.label(&v.size);
                    ui.label(&v.class);
                    ui.end_row();
                }
            });
        });
        if let Some(n) = show.filter(|_| !self.busy) {
            self.pending.clear();
            self.exec(&n);
        }
    }
    fn command_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.strong("Command window");
            if self.busy {
                ui.weak(if self.prompt.is_some() { "waiting for input" } else { "running…" });
            }
        });
        ui.separator();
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
            egui::ScrollArea::both().id_salt("output").auto_shrink(false).stick_to_bottom(true).max_height((ui.available_height() - below).max(40.0)).show_rows(ui, row, self.lines.len(), |ui, r| {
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
        ui.horizontal(|ui| {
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
            let mut out = egui::TextEdit::multiline(&mut self.input).id(id).font(TextStyle::Monospace).desired_rows(rows).desired_width(f32::INFINITY).event_filter(keys).interactive(ready).show(ui);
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
        // A panel shrinks to its contents, so claim any remainder.
        ui.allocate_space(ui.available_size());
    }
    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let mut close = None;
        egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, d) in self.docs.iter().enumerate() {
                    let n = if d.dirty() { format!("{} •", d.name()) } else { d.name() };
                    let r = ui.selectable_label(i == self.cur, n);
                    if r.clicked() {
                        self.cur = i;
                    }
                    if let Some(p) = &d.path {
                        r.on_hover_text(p.display().to_string());
                    }
                    if ui.add(egui::Button::new("×").small().frame(false)).on_hover_text("Close").clicked() {
                        close = Some(i);
                    }
                    ui.add_space(6.0);
                }
            });
        });
        if let Some(i) = close {
            if self.docs[i].dirty() {
                self.ask = Some(Ask::CloseTab(i));
            } else {
                self.close_doc(i);
            }
        }
        ui.separator();
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        let dark = ui.visuals().dark_mode;
        let font = TextStyle::Monospace.resolve(ui.style());
        let weak = ui.visuals().weak_text_color();
        let (id, selection) = (d.id, &mut self.selection);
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
                let out = egui::TextEdit::multiline(&mut d.text).id_salt(("doc", id)).code_editor().frame(egui::Frame::NONE).desired_width(size.x).min_size(size).layouter(&mut layouter).show(ui);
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
                *selection = out.cursor_range.filter(|r| !r.is_empty()).map(|r| r.slice_str(&d.text).to_string()).unwrap_or_default();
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
                    Ask::Quit => self.docs.iter().filter(|d| d.dirty()).map(|d| d.name()).collect(),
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
    fn figures(&mut self, ctx: &egui::Context) {
        let mut closed = vec![];
        for (n, f) in &mut self.figs {
            let b = egui::ViewportBuilder::default().with_title(f.title()).with_inner_size([640.0, 520.0]);
            ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(("figure", n)), b, |ui, class| {
                if class == egui::ViewportClass::EmbeddedWindow {
                    // No native windows here: egui already wrapped us in one.
                    ui.set_min_size(egui::vec2(480.0, 380.0));
                    f.ui(ui);
                } else {
                    egui::CentralPanel::default().show(ui, |ui| f.ui(ui));
                }
                if ui.input(|i| i.viewport().close_requested()) {
                    closed.push(*n);
                }
            });
        }
        for n in closed {
            self.figs.remove(&n);
            self.engine.close(n);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.events(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting && self.docs.iter().any(|d| d.dirty()) {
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
        if self.busy && (hit(&STOP) || (!cfg!(target_os = "macos") && self.selection.is_empty() && ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))))) {
            self.stop();
        }
        egui::Panel::top("top").show(ui, |ui| {
            self.menu(ui);
            self.toolbar(ui);
            ui.add_space(2.0);
        });
        egui::Panel::left("files").default_size(190.0).size_range(100.0..=500.0).show(ui, |ui| self.files_ui(ui));
        egui::Panel::right("vars").default_size(300.0).size_range(140.0..=700.0).show(ui, |ui| self.vars_ui(ui));
        egui::Panel::bottom("command").resizable(true).default_size(330.0).size_range(120.0..=2000.0).show(ui, |ui| self.command_ui(ui));
        egui::CentralPanel::default().show(ui, |ui| self.editor_ui(ui));
        self.dialogs(&ctx);
        self.figures(&ctx);
    }
}
