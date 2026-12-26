//! The toolstrip: tabs of large, grouped buttons, with the folder bar below.
use super::*;
use crate::icons::{self, Icon};
use egui::{pos2, vec2, Align2, Rect, Response, Sense, Stroke, Ui};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Home,
    Plots,
    Editor,
}

const MODELS_TIP: &str = "Simulink: build and simulate block diagrams";
const EXAMPLES: [(&str, &str, &str); 4] = [
    ("Bouncing ball", "bouncing_ball", include_str!("../../../examples/bouncing_ball.mdl")),
    ("PID control", "pid_control", include_str!("../../../examples/pid_control.mdl")),
    ("DC motor", "motor_speed", include_str!("../../../examples/motor_speed.mdl")),
    ("Traffic light", "crossing", include_str!("../../../examples/crossing.mdl")),
];
const BODY: f32 = 68.0;
const PLOTS: [(Icon, &str, Need); 14] = [
    (Icon::Plot, "plot", Need::Any),
    (Icon::Scatter, "scatter", Need::Pair),
    (Icon::Stem, "stem", Need::Any),
    (Icon::Stairs, "stairs", Need::Any),
    (Icon::Bar, "bar", Need::Any),
    (Icon::Area, "area", Need::Any),
    (Icon::Pie, "pie", Need::One),
    (Icon::Histogram, "histogram", Need::One),
    (Icon::SemilogY, "semilogy", Need::Any),
    (Icon::Loglog, "loglog", Need::Any),
    (Icon::Image, "imagesc", Need::Matrix),
    (Icon::Contour, "contour", Need::Matrix),
    (Icon::Surf, "surf", Need::Matrix),
    (Icon::Mesh, "mesh", Need::Matrix),
];
/// Which selections in the workspace a plot can draw.
#[derive(Clone, Copy, PartialEq)]
enum Need {
    One,
    Pair,
    Any,
    Matrix,
}

pub struct Look {
    pub strip: Color32,
    pub strip_text: Color32,
    pub ribbon: Color32,
    pub text: Color32,
    pub group: Color32,
    pub line: Color32,
    pub hover: Color32,
    pub press: Color32,
}
pub fn look(ui: &Ui) -> Look {
    if ui.visuals().dark_mode {
        Look {
            strip: Color32::from_rgb(0x12, 0x26, 0x3a),
            strip_text: Color32::from_rgb(0xc9, 0xd6, 0xe3),
            ribbon: Color32::from_gray(0x2a),
            text: Color32::from_gray(0xe0),
            group: Color32::from_gray(0x9c),
            line: Color32::from_gray(0x48),
            hover: Color32::from_rgb(0x33, 0x47, 0x5b),
            press: Color32::from_rgb(0x3d, 0x58, 0x73),
        }
    } else {
        Look {
            strip: Color32::from_rgb(0x0e, 0x3f, 0x6e),
            strip_text: Color32::WHITE,
            ribbon: Color32::from_gray(0xf4),
            text: Color32::from_gray(0x20),
            group: Color32::from_gray(0x66),
            line: Color32::from_gray(0xcc),
            hover: Color32::from_rgb(0xd6, 0xe8, 0xf8),
            press: Color32::from_rgb(0xb5, 0xd5, 0xf0),
        }
    }
}

/// A flat button: the picture above its text when `big`, beside it otherwise.
pub fn button(ui: &mut Ui, big: bool, icon: Icon, text: &str, menu: bool, on: bool, tip: &str) -> Response {
    let l = look(ui);
    let font = FontId::proportional(12.0);
    let g = if text.is_empty() { None } else { Some(ui.painter().layout_no_wrap(text.replace('|', "\n"), font, l.text)) };
    let t = g.as_ref().map_or(vec2(0.0, 0.0), |g| g.size());
    let size = if big { vec2((t.x + 12.0).max(46.0), BODY) } else { vec2(22.0 + if g.is_some() { t.x + 8.0 } else { 4.0 } + if menu { 10.0 } else { 0.0 }, 21.0) };
    let (r, resp) = ui.allocate_exact_size(size, if on { Sense::click() } else { Sense::hover() });
    let name = text.replace('|', " ");
    let label = if name.is_empty() { tip.to_string() } else { name };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, on, &label));
    let mut p = ui.painter().clone();
    if !on {
        p.multiply_opacity(0.38);
    } else if resp.is_pointer_button_down_on() {
        p.rect_filled(r, 2.0, l.press);
    } else if resp.hovered() || resp.has_focus() {
        p.rect_filled(r, 2.0, l.hover);
    }
    let dark = ui.visuals().dark_mode;
    let arrow = |c: egui::Pos2| {
        p.add(egui::Shape::convex_polygon(vec![c + vec2(-3.5, -1.5), c + vec2(3.5, -1.5), c + vec2(0.0, 2.5)], l.text, Stroke::NONE));
    };
    if big {
        icons::draw(&p, Rect::from_center_size(pos2(r.center().x, r.min.y + 19.0), vec2(28.0, 28.0)), icon, dark);
        if let Some(g) = g {
            // Centre each line on its own.
            let y = r.min.y + 37.0;
            let rows = g.rows.len();
            for (i, s) in text.split('|').enumerate() {
                p.text(pos2(r.center().x, y + i as f32 * 13.5), Align2::CENTER_TOP, s, FontId::proportional(12.0), l.text);
            }
            if menu {
                arrow(pos2(r.center().x, (y + rows as f32 * 13.5 + 6.0).min(r.max.y - 4.0)));
            }
        }
    } else {
        icons::draw(&p, Rect::from_center_size(pos2(r.min.x + 13.0, r.center().y), vec2(16.0, 16.0)), icon, dark);
        if g.is_some() {
            p.text(pos2(r.min.x + 25.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(12.0), l.text);
        }
        if menu {
            arrow(pos2(r.max.x - 7.0, r.center().y));
        }
    }
    if tip.is_empty() { resp } else { resp.on_hover_text(tip) }
}
pub fn big(ui: &mut Ui, icon: Icon, text: &str, on: bool, tip: &str) -> bool {
    button(ui, true, icon, text, false, on, tip).clicked()
}
pub fn small(ui: &mut Ui, icon: Icon, text: &str, on: bool, tip: &str) -> bool {
    button(ui, false, icon, text, false, on, tip).clicked()
}
pub fn big_menu(ui: &mut Ui, icon: Icon, text: &str, tip: &str, add: impl FnOnce(&mut Ui)) {
    let r = button(ui, true, icon, text, true, true, tip);
    egui::Popup::menu(&r).show(add);
}
/// Up to three small buttons above one another.
pub fn stack(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.add_space(9.0);
        add(ui);
    });
}
/// A captioned section with a line on its right.
pub fn group(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    let l = look(ui);
    ui.add_space(5.0);
    let r = ui
        .vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let caption = ui.painter().layout_no_wrap(name.into(), FontId::proportional(10.0), l.group);
            let w = ui
                .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 1.0;
                    ui.set_min_size(vec2(caption.size().x + 6.0, BODY));
                    add(ui);
                })
                .response
                .rect;
            let (r, _) = ui.allocate_exact_size(vec2(w.width(), 15.0), Sense::hover());
            ui.painter().galley(pos2(r.center().x - caption.size().x / 2.0, r.min.y + 2.0), caption, l.group);
        })
        .response
        .rect;
    ui.add_space(5.0);
    let x = r.max.x + 5.0;
    ui.painter().vline(x, r.min.y + 1.0..=r.max.y - 1.0, Stroke::new(1.0, l.line));
}
fn quote(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}

impl App {
    pub(super) fn ribbon(&mut self, ui: &mut Ui) {
        let l = look(ui);
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::Frame::NONE.fill(l.strip).inner_margin(egui::Margin { left: 6, right: 6, top: 4, bottom: 0 }).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for (t, name) in [(Tab::Home, "HOME"), (Tab::Plots, "PLOTS"), (Tab::Editor, "EDITOR")] {
                    let active = self.tab == t && self.ribbon_open;
                    let g = ui.painter().layout_no_wrap(name.into(), FontId::proportional(12.5), if active { l.text } else { l.strip_text });
                    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 25.0), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, active, name));
                    let round = egui::CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 };
                    if active {
                        ui.painter().rect_filled(r, round, l.ribbon);
                    } else if resp.hovered() || resp.has_focus() {
                        ui.painter().rect_filled(r, round, l.strip_text.gamma_multiply(0.18));
                    }
                    ui.painter().galley(r.center() - g.size() / 2.0, g, l.text);
                    // Double-clicking a tab folds the strip away, any click brings it back.
                    if resp.double_clicked() {
                        self.ribbon_open = !self.folded_before;
                        self.tab = t;
                    } else if resp.clicked() {
                        self.folded_before = self.ribbon_open;
                        self.ribbon_open = true;
                        self.tab = t;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Always at hand, whichever tab is open.
                    for (i, on, tip) in [(Icon::Help, true, "Shortcuts and about"), (Icon::Stop, self.busy, "Stop the running command (Ctrl+C)"), (Icon::Save, true, "Save the open script")] {
                        if small(ui, i, "", on, tip) {
                            match i {
                                Icon::Help => self.help = true,
                                Icon::Stop => self.stop(),
                                _ => {
                                    self.save(self.cur, false);
                                }
                            }
                        }
                    }
                    // The strip is dark in both themes, so the picture needs its light lines.
                    let r = ui
                        .scope(|ui| {
                            ui.visuals_mut().dark_mode = true;
                            button(ui, false, Icon::Model, "", true, true, MODELS_TIP)
                        })
                        .inner;
                    egui::Popup::menu(&r).show(|ui| self.model_menu(ui));
                });
            });
        });
        if self.ribbon_open {
            egui::Frame::NONE.fill(l.ribbon).inner_margin(egui::Margin { left: 2, right: 2, top: 4, bottom: 1 }).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::horizontal().id_salt("ribbon").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        match self.tab {
                            Tab::Home => self.home(ui),
                            Tab::Plots => self.plots(ui),
                            Tab::Editor => self.editor_tab(ui),
                        }
                    });
                });
            });
        }
        self.folder_bar(ui, &l);
    }

    fn home(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let idle = !self.busy;
        group(ui, "FILE", |ui| {
            if big(ui, Icon::Script, "New|Script", true, &format!("New script ({})", c.format_shortcut(&NEW))) {
                self.new_doc();
            }
            if big(ui, Icon::Function, "New|Function", true, "New script holding an empty function") {
                self.new_function();
            }
            if big(ui, Icon::Folder, "Open", true, &format!("Open a script ({})", c.format_shortcut(&OPEN))) {
                self.open_dialog();
            }
            self.save_menu(ui);
        });
        group(ui, "SIMULATION", |ui| {
            big_menu(ui, Icon::Model, "Simulink", MODELS_TIP, |ui| self.model_menu(ui));
        });
        group(ui, "VARIABLE", |ui| {
            if big(ui, Icon::Import, "Import|Data", idle, "Load variables from a MAT, CSV or text file") {
                self.import();
            }
            stack(ui, |ui| {
                if small(ui, Icon::SaveVars, "Save Workspace", idle && !self.vars.is_empty(), "Save every variable to a MAT-file") {
                    if let Some(p) = rfd::FileDialog::new().set_directory(&self.cwd).set_file_name("workspace.mat").add_filter("MAT-file", &["mat"]).save_file() {
                        self.command(&format!("save('{}')", quote(&p)));
                    }
                }
                if small(ui, Icon::ClearVars, "Clear Workspace", idle && !self.vars.is_empty(), "Remove every variable") {
                    self.command("clear");
                }
            });
        });
        group(ui, "CODE", |ui| {
            self.run_buttons(ui);
            if big(ui, Icon::ClearText, "Clear|Commands", true, "Empty the command window") {
                self.lines.clear();
                self.open = false;
            }
        });
        group(ui, "ENVIRONMENT", |ui| {
            big_menu(ui, Icon::Layout, "Layout", "Choose which panels are shown", |ui| {
                ui.checkbox(&mut self.show.files, "Current folder");
                ui.checkbox(&mut self.show.vars, "Workspace");
                ui.checkbox(&mut self.show.command, "Command window");
            });
            big_menu(ui, Icon::Theme, "Theme", "Light or dark colours", |ui| {
                let mut t = c.options(|o| o.theme_preference);
                for (p, n) in [(egui::ThemePreference::System, "Follow system"), (egui::ThemePreference::Light, "Light"), (egui::ThemePreference::Dark, "Dark")] {
                    if ui.radio_value(&mut t, p, n).clicked() {
                        c.set_theme(p);
                    }
                }
            });
        });
        group(ui, "RESOURCES", |ui| {
            if big(ui, Icon::Help, "Help", true, "Shortcuts and about") {
                self.help = true;
            }
        });
    }

    /// Ways into the block-diagram editor.
    fn model_menu(&mut self, ui: &mut Ui) {
        if ui.button("New model").clicked() {
            self.new_model();
        }
        if ui.add_enabled(!self.busy, egui::Button::new("Open model…")).clicked() {
            self.open_model_dialog();
        }
        if !self.models.is_empty() {
            ui.separator();
            ui.weak("Open models");
            for n in self.models.clone() {
                if ui.button(&n).clicked() {
                    self.raise_model(&n);
                }
            }
        }
        ui.separator();
        ui.weak("Examples");
        for (title, name, text) in EXAMPLES {
            if ui.button(title).clicked() {
                self.example_model(name, text);
            }
        }
    }

    fn editor_tab(&mut self, ui: &mut Ui) {
        let c = ui.ctx().clone();
        let idle = !self.busy;
        group(ui, "FILE", |ui| {
            if big(ui, Icon::Script, "New", true, &format!("New script ({})", c.format_shortcut(&NEW))) {
                self.new_doc();
            }
            if big(ui, Icon::Folder, "Open", true, &format!("Open a script ({})", c.format_shortcut(&OPEN))) {
                self.open_dialog();
            }
            self.save_menu(ui);
        });
        group(ui, "CODE", |ui| {
            stack(ui, |ui| {
                if small(ui, Icon::Comment, "Comment", true, "Turn the selected lines into comments") {
                    self.edit_lines(|l| format!("% {l}"));
                }
                if small(ui, Icon::Uncomment, "Uncomment", true, "Turn the selected comments back into code") {
                    self.edit_lines(uncomment);
                }
            });
            stack(ui, |ui| {
                if small(ui, Icon::Indent, "Indent", true, "Move the selected lines right") {
                    self.edit_lines(|l| if l.is_empty() { String::new() } else { format!("    {l}") });
                }
                if small(ui, Icon::Outdent, "Outdent", true, "Move the selected lines left") {
                    self.edit_lines(|l| l[l.bytes().take(4).take_while(|b| *b == b' ').count()..].into());
                }
            });
        });
        group(ui, "SECTION", |ui| {
            if big(ui, Icon::RunSection, "Run|Section", idle, "Run the part between %% lines that holds the cursor") {
                self.run_section();
            }
            let on = idle && !self.selection.trim().is_empty();
            if big(ui, Icon::RunSelection, "Run|Selection", on, "Run the selected text (F9)") {
                self.run_selection();
            }
        });
        group(ui, "RUN", |ui| self.run_buttons(ui));
    }

    fn plots(&mut self, ui: &mut Ui) {
        // Forget names that have since been cleared.
        self.picked.retain(|n| self.vars.iter().any(|v| v.name == *n));
        let l = look(ui);
        group(ui, "SELECTION", |ui| {
            let (r, _) = ui.allocate_exact_size(vec2(150.0, BODY), Sense::hover());
            let (s, c) = if self.picked.is_empty() { ("Click a variable in the\nworkspace to plot it".to_string(), l.group) } else { (self.picked.join(", "), l.text) };
            let g = ui.painter().layout(s, FontId::proportional(12.0), c, r.width() - 12.0);
            ui.painter().with_clip_rect(r).galley(r.center() - g.size() / 2.0, g, c);
        });
        let shapes: Vec<Option<(bool, usize)>> = self.picked.iter().filter_map(|n| self.vars.iter().find(|v| v.name == *n)).map(shape).collect();
        let mut run = None;
        group(ui, "PLOTS", |ui| {
            for (icon, name, need) in PLOTS {
                let fits = match (shapes.as_slice(), need) {
                    ([Some(_)], Need::One | Need::Any) => true,
                    ([Some((vector, _))], Need::Matrix) => !vector,
                    ([Some((true, a)), Some((true, b))], Need::Pair | Need::Any) => a == b,
                    _ => false,
                };
                let what = match need {
                    Need::One => "one variable",
                    Need::Pair => "two vectors of equal length (Ctrl or Cmd adds to the selection)",
                    Need::Any => "one variable, or two vectors of equal length",
                    Need::Matrix => "one matrix",
                };
                if big(ui, icon, name, fits && !self.busy, &format!("{name}: needs {what}")) {
                    run = Some(name);
                }
            }
        });
        group(ui, "OPTIONS", |ui| {
            stack(ui, |ui| {
                ui.radio_value(&mut self.new_figure, false, "Reuse Figure");
                ui.radio_value(&mut self.new_figure, true, "New Figure");
            });
        });
        if let Some(f) = run {
            let new = if self.new_figure { "figure; " } else { "" };
            self.command(&format!("{new}{f}({})", self.picked.join(", ")));
        }
    }

    fn save_menu(&mut self, ui: &mut Ui) {
        big_menu(ui, Icon::Save, "Save", "Save the open script", |ui| {
            let s = ui.ctx().format_shortcut(&SAVE);
            if ui.add(egui::Button::new("Save").shortcut_text(s)).clicked() {
                self.save(self.cur, false);
            }
            if ui.button("Save as…").clicked() {
                self.save(self.cur, true);
            }
        });
    }
    fn run_buttons(&mut self, ui: &mut Ui) {
        if big(ui, Icon::Run, "Run", !self.busy, "Run the open script (F5)") {
            self.run_doc();
        }
        if big(ui, Icon::Stop, "Stop", self.busy, "Stop the running command (Ctrl+C)") {
            self.stop();
        }
    }

    fn folder_bar(&mut self, ui: &mut Ui, l: &Look) {
        let mut go = None;
        egui::Frame::NONE.fill(l.ribbon).inner_margin(egui::Margin { left: 4, right: 6, top: 3, bottom: 3 }).show(ui, |ui| {
            let r = ui.max_rect();
            ui.painter().hline(r.x_range().expand(6.0), r.min.y - 3.0, Stroke::new(1.0, l.line));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                let idle = !self.busy;
                if small(ui, Icon::Back, "", idle && self.trail_at > 0, "Previous folder") {
                    go = self.step(-1);
                }
                if small(ui, Icon::Forward, "", idle && self.trail_at + 1 < self.trail.len(), "Next folder") {
                    go = self.step(1);
                }
                if small(ui, Icon::Up, "", idle && self.cwd.parent().is_some(), "Go to the parent folder") {
                    go = self.cwd.parent().map(PathBuf::from);
                }
                if small(ui, Icon::Folder, "", idle, "Choose the current folder") {
                    go = rfd::FileDialog::new().set_directory(&self.cwd).pick_folder();
                }
                ui.add_space(4.0);
                egui::Frame::NONE.fill(ui.visuals().extreme_bg_color).stroke(Stroke::new(1.0, l.line)).inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::horizontal().id_salt("path").stick_to_right(true).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().button_padding = vec2(3.0, 0.0);
                            // Empty until the interpreter has started.
                            let mut at: Vec<&Path> = self.cwd.ancestors().filter(|p| !p.as_os_str().is_empty()).collect();
                            at.reverse();
                            for (i, p) in at.iter().enumerate() {
                                if i > 0 {
                                    let (r, _) = ui.allocate_exact_size(vec2(8.0, 18.0), Sense::hover());
                                    let c = r.center();
                                    ui.painter().add(egui::Shape::convex_polygon(vec![c + vec2(-1.5, -3.5), c + vec2(2.5, 0.0), c + vec2(-1.5, 3.5)], l.group, Stroke::NONE));
                                }
                                let n = p.file_name().map_or(p.display().to_string(), |n| n.to_string_lossy().into_owned());
                                if ui.add_enabled(idle, egui::Button::selectable(false, RichText::new(n).color(l.text))).clicked() {
                                    go = Some(p.to_path_buf());
                                }
                            }
                        });
                    });
                });
            });
        });
        if let Some(p) = go {
            self.cd(&p);
        }
    }
    fn step(&mut self, by: isize) -> Option<PathBuf> {
        let i = self.trail_at.checked_add_signed(by)?;
        let p = self.trail.get(i)?.clone();
        self.trail_at = i;
        Some(p)
    }
    /// Remember folders visited, however the change was made.
    pub(super) fn visited(&mut self) {
        if self.trail.get(self.trail_at) != Some(&self.cwd) {
            self.trail.truncate(self.trail_at + 1);
            self.trail.push(self.cwd.clone());
            self.trail_at = self.trail.len() - 1;
        }
    }

    // ---- actions ----

    /// Run a command for a button, showing it as if typed.
    fn command(&mut self, s: &str) {
        if !self.busy {
            self.pending.clear();
            self.exec(s);
            self.focus_input = true;
        }
    }
    fn new_function(&mut self) {
        self.new_doc();
        self.docs[self.cur].text = "function y = untitled(x)\n% UNTITLED  Describe the function here.\n    y = x;\nend\n".into();
    }
    fn import(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_directory(&self.cwd).add_filter("Data", &["mat", "csv", "txt", "dat"]).pick_file() else { return };
        if let Some(c) = import_command(&p) {
            self.command(&c);
        }
    }
    /// Change every line touched by the selection, or the cursor's line.
    pub(super) fn edit_lines(&mut self, f: impl Fn(&str) -> String) {
        let (a, b) = self.caret_lines;
        let Some(d) = self.docs.get_mut(self.cur) else { return };
        d.text = d.text.split('\n').enumerate().map(|(i, l)| if (a..=b).contains(&i) { f(l) } else { l.into() }).collect::<Vec<_>>().join("\n");
        self.reselect = Some((a, b));
    }
    pub(super) fn run_section(&mut self) {
        let Some(d) = self.docs.get(self.cur) else { return };
        let t = section(&d.text, self.caret_lines.0);
        if self.busy || t.trim().is_empty() {
            return;
        }
        self.end_line();
        self.pending.clear();
        self.print(Kind::Echo, &format!(">> % Section of {}\n", self.docs[self.cur].name()));
        self.busy = true;
        self.engine.run(t);
    }
}

/// Whether a numeric variable is a vector, and its length; None if it cannot be plotted.
fn shape(v: &Var) -> Option<(bool, usize)> {
    let numeric = ["double", "single", "logical"].contains(&v.class.as_str()) || v.class.starts_with("int") || v.class.starts_with("uint");
    let d: Vec<usize> = v.size.split('×').map(|s| s.parse().ok()).collect::<Option<_>>()?;
    let n = d.iter().product();
    (numeric && d.len() == 2 && n > 0).then_some((d.contains(&1), n))
}
fn uncomment(l: &str) -> String {
    let body = l.trim_start();
    match body.strip_prefix('%') {
        Some(r) => format!("{}{}", &l[..l.len() - body.len()], r.strip_prefix(' ').unwrap_or(r)),
        None => l.into(),
    }
}
/// The lines around `at` up to the nearest `%%` headings.
fn section(t: &str, at: usize) -> String {
    let l: Vec<&str> = t.split('\n').collect();
    let head = |s: &&str| s.trim_start().starts_with("%%");
    let at = at.min(l.len() - 1);
    let a = (0..=at).rev().find(|i| head(&l[*i])).unwrap_or(0);
    let b = (at + 1..l.len()).find(|i| head(&l[*i])).unwrap_or(l.len());
    l[a..b].join("\n")
}
fn import_command(p: &Path) -> Option<String> {
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mat")) {
        return Some(format!("load('{}')", quote(p)));
    }
    let mut n: String = p.file_stem()?.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if !n.starts_with(|c: char| c.is_ascii_alphabetic()) {
        n.insert_str(0, "data_");
    }
    Some(format!("{n} = readmatrix('{}');", quote(p)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn helpers() {
        let t = "a=1;\n%% One\nb=2;\n%% Two\nc=3;";
        assert_eq!(section(t, 0), "a=1;");
        assert_eq!(section(t, 1), "%% One\nb=2;");
        assert_eq!(section(t, 2), "%% One\nb=2;");
        assert_eq!(section(t, 99), "%% Two\nc=3;");
        assert_eq!(uncomment("  % x = 1;"), "  x = 1;");
        assert_eq!(uncomment("x = 5 % y"), "x = 5 % y");
        assert_eq!(import_command(Path::new("/a/2024 it's.csv")).unwrap(), "data_2024_it_s = readmatrix('/a/2024 it''s.csv');");
        assert_eq!(import_command(Path::new("/a/b.MAT")).unwrap(), "load('/a/b.MAT')");
    }
}
