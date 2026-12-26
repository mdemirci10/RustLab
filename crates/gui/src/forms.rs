//! Dialogs of the block-diagram editor: block parameters, masks, model settings, and the explorer.
use super::*;
use rustlab_core::sim::{mask::MaskParam, Mask, EVERY};

pub struct Form {
    pub id: u32,
    name: String,
    values: Vec<String>,
    /// Settings that every block has.
    every: Vec<String>,
    /// The values belong to the block's mask.
    masked: bool,
    note: String,
}
pub struct MaskForm {
    pub id: u32,
    mask: Mask,
}
/// The pages of the settings dialog, and the settings on each.
const PAGES: [(&str, &[&str]); 6] = [
    ("Solver", &["StartTime", "StopTime", "Solver", "FixedStep", "MaxStep", "InitialStep", "RelTol", "AbsTol", "MaxOrder", "ExtrapolationOrder", "ZeroCrossControl", "SimulationMode"]),
    ("Data Import/Export", &["SimscapeLogType", "SimscapeLogName", "LoadExternalInput", "ExternalInput", "LoadInitialState", "InitialState", "SaveState", "SaveFormat", "SignalLogging", "SignalLoggingName"]),
    ("Diagnostics", &["AlgebraicLoopMsg", "UnconnectedInputMsg"]),
    ("Code Generation", &["TargetLang", "SystemTargetFile", "GenCodeOnly", "ExtMode", "ExtModeHost", "ExtModePort", "ExtModeRealTime"]),
    ("Model Workspace", &["ModelWorkspaceCode", "ParameterArgumentNames"]),
    ("Callbacks", &["PreLoadFcn", "PostLoadFcn", "InitFcn", "StartFcn", "StopFcn", "CloseFcn", "Description"]),
];

/// A unit: chosen from the usual ones, or typed when it is another.
fn unit_field(ui: &mut Ui, id: &str, label: &str, default: &str, v: &mut String) {
    let known = sim::phys::units::offers(default);
    if known.is_empty() {
        if default != "1" || v != "1" {
            ui.add(egui::TextEdit::singleline(v).desired_width(78.0)).accessible_name(label);
        }
        return;
    }
    egui::ComboBox::from_id_salt(id).width(78.0).selected_text(v.as_str()).show_ui(ui, |ui| {
        for c in known {
            ui.selectable_value(v, c.to_string(), *c);
        }
        ui.add(egui::TextEdit::singleline(v).desired_width(90.0)).accessible_name(label);
    });
}
/// A field for one setting: a text, a check box or a list.
fn field(ui: &mut Ui, id: &str, label: &str, choices: &[&str], v: &mut String) {
    let on = choices.len() == 2 && choices.contains(&"on") && choices.contains(&"off");
    if id == "OutDataTypeStr" {
        // Any expression may name a type; the list only suggests some.
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(v).desired_width(190.0)).accessible_name(label);
            ui.menu_button("…", |ui| {
                for c in choices {
                    if ui.button(*c).clicked() {
                        *v = c.to_string();
                        ui.close();
                    }
                }
            });
        });
    } else if choices.is_empty() {
        if v.contains('\n') {
            ui.add(egui::TextEdit::multiline(v).code_editor().desired_rows(3).desired_width(220.0)).accessible_name(label);
        } else {
            ui.add(egui::TextEdit::singleline(v).desired_width(220.0)).accessible_name(label);
        }
    } else if on {
        let mut b = v == "on";
        let r = ui.checkbox(&mut b, "");
        r.clone().accessible_name(label);
        if r.changed() {
            *v = if b { "on" } else { "off" }.into();
        }
    } else {
        egui::ComboBox::from_id_salt(id).width(220.0).selected_text(v.as_str()).show_ui(ui, |ui| {
            for c in choices {
                let note = if id == "Solver" { solver_note(c) } else { "" };
                ui.selectable_value(v, c.to_string(), format!("{c}{note}"));
            }
        });
    }
}

impl Diagram {
    pub(super) fn parameters(&mut self, id: u32, under: bool) {
        let Some(b) = self.sys().blocks.get(&id) else { return };
        let m = b.mask.as_ref().filter(|m| !m.params.is_empty() && !under);
        let values = match m {
            Some(m) => m.params.iter().map(|p| p.value.clone()).collect(),
            None => sim::spec(&b.kind).map_or(vec![], |s| s.params.iter().map(|p| b.get(p.name).to_string()).collect()),
        };
        self.form = Some(Form { id, name: b.name.clone(), values, every: EVERY.iter().map(|p| b.get(p.name).to_string()).collect(), masked: m.is_some(), note: String::new() });
    }
    pub(super) fn edit_mask(&mut self, id: u32) {
        if let Some(b) = self.sys().blocks.get(&id) {
            self.mask_form = Some(MaskForm { id, mask: b.mask.as_deref().cloned().unwrap_or_else(Mask::new) });
        }
    }
    pub(super) fn dialogs(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(f) = self.form.take() {
            self.form = self.block_form(&ctx, f);
        }
        if let Some(f) = self.mask_form.take() {
            self.mask_form = self.mask_editor(&ctx, f);
        }
        if let Some(v) = self.settings.take() {
            self.settings = self.settings_form(&ctx, v);
        }
        if let Some(m) = self.made.take() {
            self.made = self.made_window(&ctx, m);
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
    fn block_form(&mut self, ctx: &egui::Context, mut f: Form) -> Option<Form> {
        let b = self.sys().blocks.get(&f.id)?.clone();
        let (mut keep, mut ok, mut apply) = (true, false, false);
        let spec = sim::spec(&b.kind);
        let mask = b.mask.as_deref().filter(|_| f.masked);
        egui::Window::new(format!("Block Parameters: {}", b.name)).id(egui::Id::unique(("form", self.uid))).collapsible(false).default_width(380.0).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(ctx, |ui| {
            match (mask, spec) {
                (Some(m), _) => {
                    ui.strong(if m.kind.is_empty() { "Subsystem (mask)".to_string() } else { format!("{} (mask)", m.kind) });
                    if !m.about.is_empty() {
                        ui.label(&m.about);
                    }
                }
                (None, Some(s)) => {
                    ui.strong(s.name);
                    ui.label(s.about);
                }
                _ => {
                    ui.strong(&b.kind);
                    ui.label("RustLab does not know this block. Its settings are kept and saved unchanged.");
                }
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height((self.canvas.height() * 0.62).max(160.0)).show(ui, |ui| {
                egui::Grid::new("params").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(220.0)).accessible_name("Name");
                    ui.end_row();
                    if let Some(m) = mask {
                        for (p, v) in m.params.iter().zip(&mut f.values) {
                            ui.label(if p.prompt.is_empty() { &p.name } else { &p.prompt });
                            let c = if p.style == "checkbox" { vec!["off", "on"] } else { p.options() };
                            field(ui, &p.name, if p.prompt.is_empty() { &p.name } else { &p.prompt }, &c, v);
                            ui.end_row();
                        }
                        return;
                    }
                    let params = spec.map_or(&[][..], |s| s.params);
                    let physical = sim::phys::part(&b.kind).is_some();
                    let mut rows = params.iter().zip(&mut f.values).filter(|x| x.0.name != "Script" && x.0.name != "Chart").peekable();
                    while let Some((p, v)) = rows.next() {
                        ui.label(p.label);
                        // A quantity and its unit stand in one row.
                        let unit = rows.next_if(|u| physical && u.0.name.strip_suffix("_unit") == Some(p.name));
                        if let Some((u, w)) = unit {
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(v).desired_width(130.0)).accessible_name(p.label);
                                unit_field(ui, u.name, &format!("Unit of {}", p.label), u.default, w);
                            });
                        } else {
                            field(ui, p.name, p.label, p.choices, v);
                        }
                        ui.end_row();
                    }
                    if spec.is_none() {
                        for (n, v) in &b.params {
                            ui.weak(n);
                            ui.weak(v);
                            ui.end_row();
                        }
                    }
                });
                if let (None, "SliderGain") = (mask, b.kind.as_str()) {
                    let n: Vec<Option<f64>> = f.values.iter().map(|v| v.trim().parse().ok()).collect();
                    if let [Some(lo), Some(mut g), Some(hi)] = n[..] {
                        if ui.add(egui::Slider::new(&mut g, lo..=hi).show_value(false)).changed() {
                            f.values[1] = blocks::number(g);
                            apply = true;
                        }
                    }
                }
                if let Some(i) = spec.filter(|_| mask.is_none()).and_then(|s| s.params.iter().position(|p| p.name == "Script")) {
                    ui.add(egui::TextEdit::multiline(&mut f.values[i]).code_editor().desired_rows(8).desired_width(f32::INFINITY)).accessible_name("Function");
                }
                egui::CollapsingHeader::new("Block properties").show(ui, |ui| {
                    egui::Grid::new("every").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        for (p, v) in EVERY.iter().zip(&mut f.every) {
                            ui.label(p.label);
                            field(ui, p.name, p.label, p.choices, v);
                            ui.end_row();
                        }
                    });
                });
            });
            if !f.note.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &f.note);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                keep = !ui.button("Cancel").clicked();
                apply |= ui.button("Apply").clicked();
            });
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                keep = false;
            }
        });
        if ok || apply {
            f.note = self.accept(&f).err().unwrap_or_default();
            keep = !ok || !f.note.is_empty();
        }
        keep.then_some(f)
    }
    fn accept(&mut self, f: &Form) -> Result<(), String> {
        let n = f.name.trim().to_string();
        if n.is_empty() || self.sys().find(&n).is_some_and(|x| x != f.id) {
            return Err("The name is empty or already taken.".into());
        }
        let Some(b) = self.sys().blocks.get(&f.id) else { return Ok(()) };
        let params = sim::spec(&b.kind).map_or(&[][..], |s| s.params);
        if let Some((p, _)) = params.iter().zip(&f.values).find(|(p, v)| !f.masked && v.trim().is_empty() && !p.default.is_empty()) {
            return Err(format!("{} needs a value.", p.label));
        }
        self.change(|s| {
            if let Some(b) = s.blocks.get_mut(&f.id) {
                b.name = n;
                for (p, v) in EVERY.iter().zip(&f.every).filter(|(p, v)| b.get(p.name) != v.as_str()).collect::<Vec<_>>() {
                    b.set(p.name, v);
                }
                if f.masked {
                    if let Some(m) = &mut b.mask {
                        m.params.iter_mut().zip(&f.values).for_each(|(p, v)| p.value = v.clone());
                    }
                } else {
                    for (p, v) in params.iter().zip(&f.values) {
                        b.set(p.name, v);
                    }
                }
                // More ports need more room.
                let (i, o) = b.ports();
                let round = b.kind == "Sum" && b.get("IconShape") == "round";
                let h = 14.0 * i.max(o) as f64;
                let k = if b.rot % 2 == 0 { 1 } else { 0 };
                if !round && b.pos[k + 2] - b.pos[k] < h {
                    b.pos[k + 2] = b.pos[k] + h;
                }
            }
            s.tidy();
        });
        if let Some(e) = self.refused.take() {
            return Err(e);
        }
        Ok(())
    }
    fn mask_editor(&mut self, ctx: &egui::Context, mut f: MaskForm) -> Option<MaskForm> {
        let name = self.sys().blocks.get(&f.id)?.name.clone();
        let (mut keep, mut ok, mut drop) = (true, false, false);
        egui::Window::new(format!("Mask: {name}")).id(egui::Id::unique(("mask", self.uid))).collapsible(false).default_width(560.0).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height((self.canvas.height() * 0.7).max(200.0)).show(ui, |ui| {
                egui::Grid::new("mask_head").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Type");
                    ui.add(egui::TextEdit::singleline(&mut f.mask.kind).desired_width(380.0)).accessible_name("Mask type");
                    ui.end_row();
                    ui.label("Description");
                    ui.add(egui::TextEdit::singleline(&mut f.mask.about).desired_width(380.0)).accessible_name("Mask description");
                    ui.end_row();
                });
                ui.separator();
                ui.strong("Parameters");
                let mut gone = None;
                egui::Grid::new("mask_params").num_columns(6).spacing([6.0, 4.0]).striped(true).show(ui, |ui| {
                    for t in ["Prompt", "Name", "Value", "Kind", "Evaluate", ""] {
                        ui.weak(t);
                    }
                    ui.end_row();
                    for (i, p) in f.mask.params.iter_mut().enumerate() {
                        ui.add_sized([130.0, 20.0], egui::TextEdit::singleline(&mut p.prompt)).accessible_name(format!("Prompt {}", i + 1));
                        ui.add_sized([80.0, 20.0], egui::TextEdit::singleline(&mut p.name)).accessible_name(format!("Name {}", i + 1));
                        ui.add_sized([90.0, 20.0], egui::TextEdit::singleline(&mut p.value)).accessible_name(format!("Value {}", i + 1));
                        ui.add_sized([110.0, 20.0], egui::TextEdit::singleline(&mut p.style)).on_hover_text("edit, checkbox or popup(first|second)");
                        ui.checkbox(&mut p.evaluate, "");
                        if ui.small_button("Remove").clicked() {
                            gone = Some(i);
                        }
                        ui.end_row();
                    }
                });
                if let Some(i) = gone {
                    f.mask.params.remove(i);
                }
                if ui.button("Add parameter").clicked() {
                    let n = f.mask.params.len() + 1;
                    f.mask.params.push(MaskParam { name: format!("p{n}"), prompt: format!("Parameter {n}"), style: "edit".into(), value: "0".into(), evaluate: true });
                }
                ui.separator();
                ui.label("Initialization: code that sets variables for the blocks inside");
                ui.add(egui::TextEdit::multiline(&mut f.mask.init).code_editor().desired_rows(3).desired_width(f32::INFINITY)).accessible_name("Mask initialization");
                ui.label("Icon: disp, text, plot, patch, port_label, dpoly");
                ui.add(egui::TextEdit::multiline(&mut f.mask.display).code_editor().desired_rows(3).desired_width(f32::INFINITY)).accessible_name("Mask icon");
                ui.checkbox(&mut f.mask.frame, "Frame around the icon");
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ok = ui.button("OK").clicked();
                keep = !ui.button("Cancel").clicked();
                drop = ui.button("Remove mask").clicked();
            });
        });
        if ok || drop {
            let (id, m) = (f.id, f.mask.clone());
            self.change(|s| {
                if let Some(b) = s.blocks.get_mut(&id) {
                    b.mask = ok.then(|| Box::new(m));
                }
            });
            return None;
        }
        keep.then_some(f)
    }
    fn settings_form(&mut self, ctx: &egui::Context, mut v: Vec<String>) -> Option<Vec<String>> {
        let (mut keep, mut ok) = (true, false);
        egui::Window::new(format!("Model Settings: {}", self.model.name)).id(egui::Id::unique(("settings", self.uid))).collapsible(false).resizable(false).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, p) in PAGES.iter().enumerate() {
                    ui.selectable_value(&mut self.page, i, p.0);
                }
            });
            ui.separator();
            egui::Grid::new(("config", self.page)).num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                for n in PAGES[self.page].1 {
                    let i = CONFIG.iter().position(|p| p.name == *n).expect("a setting");
                    ui.label(CONFIG[i].label);
                    field(ui, n, CONFIG[i].label, CONFIG[i].choices, &mut v[i]);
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
            return None;
        }
        keep.then_some(v)
    }

    // ---- the explorer ----

    pub(super) fn explorer(&mut self, ui: &mut Ui) {
        egui::Frame::NONE.inner_margin(6).show(ui, |ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("Find blocks").desired_width(f32::INFINITY));
            if std::mem::take(&mut self.find_now) {
                r.request_focus();
            }
            r.accessible_name("Find blocks");
        });
        let mut go = None;
        egui::ScrollArea::both().id_salt("explorer").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let t = self.find.trim().to_lowercase();
            if t.is_empty() {
                branch(ui, &self.model.name, &self.model.root, &mut vec![], &self.at, &self.picked, &mut go);
            } else {
                let mut n = 0;
                found(ui, &self.model.name, &self.model.root, &mut vec![], &t, &mut n, &mut go);
                if n == 0 {
                    ui.weak("No block matches.");
                }
            }
        });
        if let Some((at, id)) = go {
            if self.at != at || self.chart.is_some() {
                self.at = at;
                self.enter();
            }
            self.picked = id.into_iter().collect();
        }
    }
}
type Go = Option<(Vec<u32>, Option<u32>)>;
/// One diagram and what is in it.
fn branch(ui: &mut Ui, name: &str, s: &System, at: &mut Vec<u32>, open: &[u32], picked: &BTreeSet<u32>, go: &mut Go) {
    let id = ui.make_persistent_id(("branch", at.as_slice()));
    egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, open.starts_with(at)).show_header(ui, |ui| {
        if ui.selectable_label(open == at.as_slice(), name).clicked() {
            *go = Some((at.clone(), None));
        }
    }).body(|ui| {
        for (i, b) in &s.blocks {
            let n = b.name.replace('\n', " ");
            match &b.sub {
                Some(q) => {
                    at.push(*i);
                    branch(ui, &n, q, at, open, picked, go);
                    at.pop();
                }
                None => {
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        if ui.selectable_label(open == at.as_slice() && picked.contains(i), n).on_hover_text(&b.kind).clicked() {
                            *go = Some((at.clone(), Some(*i)));
                        }
                    });
                }
            }
        }
    });
}
/// Blocks whose name, kind or settings hold a text.
fn found(ui: &mut Ui, path: &str, s: &System, at: &mut Vec<u32>, t: &str, n: &mut usize, go: &mut Go) {
    for (i, b) in &s.blocks {
        let p = block_path(path, b);
        if *n < 200 && (b.name.to_lowercase().contains(t) || b.kind.to_lowercase().contains(t) || b.params.iter().any(|x| x.1.to_lowercase().contains(t))) {
            *n += 1;
            if ui.selectable_label(false, &p).on_hover_text(&b.kind).clicked() {
                *go = Some((at.clone(), Some(*i)));
            }
        }
        if let Some(q) = &b.sub {
            at.push(*i);
            found(ui, &p, q, at, t, n, go);
            at.pop();
        }
    }
}
fn solver_note(s: &str) -> &'static str {
    match s {
        "ode45" => "  (variable step, general use)",
        "ode23" => "  (variable step, rough)",
        "ode113" => "  (variable step, high accuracy)",
        "ode15s" => "  (variable step, stiff)",
        "ode23s" | "ode23t" | "ode23tb" => "  (variable step, stiff, rough)",
        "VariableStepDiscrete" => "  (no continuous states)",
        "ode1" => "  (fixed step, Euler)",
        "ode2" => "  (fixed step, Heun)",
        "ode3" => "  (fixed step, Bogacki-Shampine)",
        "ode4" => "  (fixed step, Runge-Kutta)",
        "ode5" => "  (fixed step, Dormand-Prince)",
        "ode8" => "  (fixed step, order 8)",
        "ode14x" => "  (fixed step, implicit)",
        "FixedStepDiscrete" => "  (fixed step, no continuous states)",
        _ => "",
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_setting_is_on_a_page() {
        // The values of the model workspace are set by commands.
        for p in CONFIG.iter().filter(|p| p.name != "ModelWorkspaceData") {
            assert_eq!(PAGES.iter().filter(|g| g.1.contains(&p.name)).count(), 1, "{}", p.name);
        }
    }
}
