//! Tables in place of the drawing of a chart: state transition tables and truth tables.
use crate::panels::skin;
use eframe::egui::{self, vec2, Color32, Key, RichText, Ui};
use rustlab_core::sim::chart::{Chart, Kind, Rules, State, Step};

/// What a table asks its window to do.
#[derive(Default)]
pub struct Said {
    pub changed: bool,
    pub note: Option<String>,
}
impl Said {
    fn take(&mut self, r: Result<(), String>) {
        match r {
            Ok(()) => (self.changed, self.note) = (true, Some(String::new())),
            Err(e) => self.note = Some(e),
        }
    }
}
/// A text that counts when the cursor leaves it.
fn cell(ui: &mut Ui, name: String, now: &str, hint: &str, width: f32, rows: usize) -> Option<String> {
    let id = ui.scope_id().with(&name);
    let mut t = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.to_string());
    let e = if rows > 1 { egui::TextEdit::multiline(&mut t).desired_rows(rows) } else { egui::TextEdit::singleline(&mut t) };
    // Columns of a grid would leave it no more than the width of its letters.
    let r = ui.scope(|ui| {
        ui.set_min_width(width);
        ui.set_max_width(width);
        ui.add(e.id(id.with("text")).code_editor().hint_text(hint).desired_width(width))
    }).inner;
    if !r.has_focus() {
        ui.painter().rect_stroke(r.rect, 3.0, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
    }
    r.clone().accessible_name(name);
    let out = r.lost_focus();
    if r.has_focus() && !out {
        ui.data_mut(|d| d.insert_temp(id, t));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(id));
    (out && t != now && !ui.input(|i| i.key_pressed(Key::Escape))).then_some(t)
}
/// The states of a chart as rows, with the ways out of each beside it.
pub fn states(ui: &mut Ui, c: &mut Chart, active: &[String]) -> Said {
    let mut s = Said::default();
    let k = skin(ui.visuals().dark_mode);
    let rows = c.rows();
    let wide = rows.iter().map(|r| c.steps(r.0).len()).max().unwrap_or(0) + 1;
    let names: Vec<String> = rows.iter().filter(|r| c.states[r.0].kind == Kind::State).map(|r| c.path(r.0)).collect();
    egui::ScrollArea::both().id_salt("state_table").auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("state_table").striped(true).spacing(vec2(10.0, 8.0)).show(ui, |ui| {
            ui.strong("State");
            for n in 0..wide {
                ui.strong(if n == 0 { "If".into() } else { format!("Else if ({n})") });
            }
            ui.end_row();
            for (i, d) in rows {
                if s.changed {
                    break;
                }
                let p = c.path(i);
                ui.horizontal_top(|ui| {
                    ui.add_space(4.0 + 18.0 * d as f32);
                    ui.vertical(|ui| {
                        let first = c.trans.iter().any(|t| t.from.is_none() && t.to == i);
                        ui.horizontal(|ui| {
                            ui.menu_button("Row", |ui| row_menu(ui, c, i, &mut s)).response.on_hover_text(format!("Change the row of {p}"));
                            if first {
                                ui.weak("starts here");
                            }
                            if active.contains(&p) {
                                ui.label(RichText::new("active").color(Color32::from_rgb(0x2f, 0x7d, 0xe1)));
                            }
                        });
                        if s.changed {
                            return;
                        }
                        if c.states[i].kind == Kind::History {
                            ui.colored_label(k.weak, format!("{} (history)", c.states[i].name));
                            return;
                        }
                        let now = super::chart::state_text(&c.states[i]);
                        if let Some(t) = cell(ui, format!("State {p}"), &now, "Name\nentry: y = 1;", 190.0, 3) {
                            s.take(super::chart::rewrite(c, i, &t));
                        }
                    });
                });
                if s.changed || c.states[i].kind != Kind::State {
                    ui.end_row();
                    continue;
                }
                let steps = c.steps(i);
                for (n, q) in steps.iter().copied().enumerate() {
                    if s.changed {
                        break;
                    }
                    let old = c.step(q);
                    ui.vertical(|ui| {
                        let mut new = old.clone();
                        if let Some(t) = cell(ui, format!("Condition {} of {p}", n + 1), &old.cond, "condition", 150.0, 1) {
                            new.cond = t;
                        }
                        if let Some(t) = cell(ui, format!("Action {} of {p}", n + 1), &old.act, "action", 150.0, 1) {
                            new.act = t;
                        }
                        ui.horizontal(|ui| {
                            target(ui, &names, &mut new.to, format!("Destination {} of {p}", n + 1));
                            if n > 0 && ui.small_button("<").on_hover_text("Try earlier").clicked() {
                                c.trans.swap(steps[n - 1], q);
                                s.take(Ok(()));
                            } else if ui.small_button("x").on_hover_text("Remove this transition").clicked() {
                                c.trans.remove(q);
                                s.take(Ok(()));
                            }
                        });
                        if !s.changed && new != old {
                            s.take(c.set_step(i, Some(q), &new).map_err(|e| e.msg));
                        }
                    });
                }
                if !s.changed {
                    let mut to = String::new();
                    target(ui, &names, &mut to, format!("New way out of {p}"));
                    if !to.is_empty() {
                        s.take(c.set_step(i, None, &Step { to, ..Default::default() }).map_err(|e| e.msg));
                    }
                }
                ui.end_row();
            }
        });
    });
    s
}
/// A choice among the states.
fn target(ui: &mut Ui, names: &[String], to: &mut String, name: String) {
    let r = egui::ComboBox::from_id_salt(&name).width(100.0).selected_text(if to.is_empty() { "add…" } else { to.as_str() }).show_ui(ui, |ui| {
        for n in ["$SELF$", "$NEXT$", "$PREV$"].into_iter().chain(names.iter().map(|n| n.as_str())) {
            ui.selectable_value(to, n.to_string(), n);
        }
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
}
fn row_menu(ui: &mut Ui, c: &mut Chart, i: usize, s: &mut Said) {
    let up = c.states[i].parent;
    let state = c.states[i].kind == Kind::State;
    for (n, inside, kind) in [("Add state below", false, Kind::State), ("Add state inside", true, Kind::State), ("Add history inside", true, Kind::History)] {
        if (state || !inside) && ui.button(n).clicked() {
            add(c, if inside { Some(i) } else { up }, kind);
            s.take(Ok(()));
        }
    }
    if s.changed || !state {
        return;
    }
    let v: Vec<usize> = c.kids(up).filter(|j| c.states[*j].kind == Kind::State).collect();
    let at = v.iter().position(|j| *j == i).unwrap();
    for (n, j) in [("Move up", at.checked_sub(1)), ("Move down", Some(at + 1))] {
        if let Some(j) = j.and_then(|j| v.get(j)) {
            if ui.button(n).clicked() {
                c.swap(i, *j);
                s.take(Ok(()));
                return;
            }
        }
    }
    if !c.is_parallel(up) && ui.button("Start here").clicked() {
        c.trans.retain(|t| !(t.from.is_none() && t.parent == up));
        c.trans.push(rustlab_core::sim::chart::Trans { to: i, parent: up, ..Default::default() });
        s.take(Ok(()));
    }
    if ui.checkbox(&mut c.states[i].parallel, "Parallel states inside").changed() {
        s.take(Ok(()));
    }
    if ui.button("Delete").clicked() {
        c.remove(i);
        s.take(Ok(()));
    }
}
/// A new row with a name that is not used yet.
pub fn add(c: &mut Chart, up: Option<usize>, kind: Kind) {
    let stem = if kind == Kind::State { "State" } else { "H" };
    let name = (1..).map(|i| format!("{stem}{i}")).find(|n| c.states.iter().all(|s| s.name != *n)).unwrap();
    c.states.push(State { name, parent: up, kind, ..Default::default() });
    // The places are for the drawing, which is made anew.
    c.states.iter_mut().for_each(|s| s.pos = None);
    c.trans.iter_mut().for_each(|t| t.pts = None);
}

/// The conditions, decisions and actions of a truth table; returns its new code.
pub fn truth(ui: &mut Ui, code: &str) -> Option<String> {
    let mut r = Rules::read(code);
    let old = r.clone();
    let n = r.picks.len();
    egui::ScrollArea::both().id_salt("truth_table").auto_shrink(false).show(ui, |ui| {
        ui.add_space(4.0);
        egui::Grid::new("truth_conditions").striped(true).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            ui.strong("Condition");
            for k in 0..n {
                ui.strong(format!("D{}", k + 1));
            }
            if ui.button("Add decision").clicked() {
                r.conds.iter_mut().for_each(|c| c.1.push('-'));
                r.picks.push("1".into());
            }
            ui.end_row();
            let mut gone = None;
            for (i, c) in r.conds.iter_mut().enumerate() {
                if let Some(t) = cell(ui, format!("Condition {}", i + 1), &old.conds[i].0, "u > 0", 220.0, 1) {
                    c.0 = t;
                }
                for (k, a) in c.1.iter_mut().enumerate().take(n) {
                    let b = ui.button(a.to_string());
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Answer {} of condition {}", k + 1, i + 1)));
                    if b.on_hover_text("True, false or either").clicked() {
                        *a = match *a { 'T' | 't' => 'F', 'F' | 'f' => '-', _ => 'T' };
                    }
                }
                if ui.small_button("x").on_hover_text("Remove this condition").clicked() {
                    gone = Some(i);
                }
                ui.end_row();
            }
            if let Some(i) = gone {
                r.conds.remove(i);
            }
            ui.strong("Actions");
            for (k, p) in r.picks.iter_mut().enumerate().take(n) {
                if let Some(t) = cell(ui, format!("Action of decision {}", k + 1), &old.picks[k], "1", 40.0, 1) {
                    *p = t;
                }
            }
            ui.end_row();
            ui.label("");
            for k in 0..n {
                if ui.small_button("x").on_hover_text("Remove this decision").clicked() && r.picks.len() == n {
                    r.conds.iter_mut().for_each(|c| {
                        c.1.remove(k);
                    });
                    r.picks.remove(k);
                }
            }
            ui.end_row();
        });
        if ui.button("Add condition").clicked() {
            r.conds.push(("true".into(), vec!['-'; r.picks.len()]));
        }
        ui.add_space(10.0);
        egui::Grid::new("truth_actions").striped(true).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
            ui.strong("Name");
            ui.strong("Action");
            ui.end_row();
            let mut gone = None;
            for (i, a) in old.acts.iter().enumerate() {
                if let Some(t) = cell(ui, format!("Name of action {}", i + 1), &a.0, "1", 60.0, 1) {
                    r.acts[i].0 = t.trim().into();
                }
                if let Some(t) = cell(ui, format!("Action {}", i + 1), &a.1, "y = 1;", 320.0, 2) {
                    r.acts[i].1 = t;
                }
                if ui.small_button("x").on_hover_text("Remove this action").clicked() {
                    gone = Some(i);
                }
                ui.end_row();
            }
            if let Some(i) = gone {
                r.acts.remove(i);
            }
        });
        if ui.button("Add action").clicked() {
            let n = (1..).find(|n| r.acts.iter().all(|a| a.0 != n.to_string())).unwrap();
            r.acts.push((n.to_string(), String::new()));
        }
        ui.weak("The first decision whose conditions all hold is taken. Several actions are written as 1+2; INIT and FINAL always run.");
    });
    (r != old).then(|| r.code())
}
