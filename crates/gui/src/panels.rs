//! Title bars, document tabs and list rows shared by the panels.
use super::*;
use crate::icons::{self, Icon};
use egui::{pos2, vec2, Align2, Rect, Response, Sense, Stroke, Ui};

pub struct Skin {
    /// Title bars and inactive tabs.
    pub bar: Color32,
    /// Behind text and lists.
    pub paper: Color32,
    pub header: Color32,
    pub line: Color32,
    pub text: Color32,
    pub weak: Color32,
    pub hover: Color32,
    pub pick: Color32,
    pub accent: Color32,
}
pub fn skin(dark: bool) -> Skin {
    let g = Color32::from_gray;
    if dark {
        Skin { bar: g(0x30), paper: g(0x1c), header: g(0x26), line: g(0x48), text: g(0xe0), weak: g(0x9c), hover: Color32::from_rgb(0x2b, 0x38, 0x46), pick: Color32::from_rgb(0x24, 0x4a, 0x6e), accent: Color32::from_rgb(0x4a, 0x9b, 0xe0) }
    } else {
        Skin { bar: Color32::from_rgb(0xe3, 0xe8, 0xee), paper: g(0xff), header: g(0xf4), line: g(0xc6), text: g(0x20), weak: g(0x66), hover: Color32::from_rgb(0xe8, 0xf2, 0xfb), pick: Color32::from_rgb(0xc4, 0xdf, 0xf6), accent: Color32::from_rgb(0x1f, 0x77, 0xc4) }
    }
}
pub fn frame(ui: &Ui) -> egui::Frame {
    egui::Frame::NONE.fill(skin(ui.visuals().dark_mode).paper)
}

fn cross(ui: &Ui, r: Rect, resp: &Response, s: &Skin) {
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 2.0, s.weak.gamma_multiply(0.3));
    }
    let (c, d) = (r.center(), 3.5);
    let k = Stroke::new(1.2, if resp.hovered() { s.text } else { s.weak });
    ui.painter().line_segment([c + vec2(-d, -d), c + vec2(d, d)], k);
    ui.painter().line_segment([c + vec2(-d, d), c + vec2(d, -d)], k);
}
fn close_box(ui: &Ui, r: Rect, id: egui::Id, name: &str, s: &Skin) -> bool {
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    cross(ui, r, &resp, s);
    resp.on_hover_text(name).clicked()
}

/// A panel's title bar. True when its close box was clicked.
pub fn title(ui: &mut Ui, name: &str, note: &str, closable: bool) -> bool {
    let s = skin(ui.visuals().dark_mode);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, s.bar);
    ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, s.line));
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let t = p.text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.5), s.text);
    if !note.is_empty() {
        p.text(pos2(t.max.x + 10.0, r.center().y), Align2::LEFT_CENTER, note, FontId::proportional(11.5), s.weak);
    }
    closable && close_box(ui, Rect::from_center_size(pos2(r.max.x - 13.0, r.center().y), vec2(16.0, 16.0)), ui.scope_id().with(("hide", name)), &format!("Hide {name}"), &s)
}

pub enum TabAction {
    Select(usize),
    Close(usize),
    New,
}
/// Document tabs: name, path, whether unsaved.
pub fn doc_tabs(ui: &mut Ui, docs: &[(String, String, bool)], cur: usize) -> Option<TabAction> {
    let s = skin(ui.visuals().dark_mode);
    let mut act = None;
    let h = 25.0;
    let bar = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
    ui.painter().rect_filled(bar, 0.0, s.bar);
    ui.painter().hline(bar.x_range(), bar.max.y - 0.5, Stroke::new(1.0, s.line));
    egui::ScrollArea::horizontal().id_salt("tabs").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (i, (name, path, dirty)) in docs.iter().enumerate() {
                let on = i == cur;
                let label = if *dirty { format!("{name}*") } else { name.clone() };
                let g = ui.painter().layout_no_wrap(label.clone(), FontId::proportional(12.5), if on { s.text } else { s.weak });
                let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 38.0, h), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
                if on {
                    // Open towards the text below, with a coloured edge on top.
                    ui.painter().rect_filled(r, 0.0, s.paper);
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), 0.0, s.accent);
                } else if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r.with_max_y(r.max.y - 1.0), 0.0, s.hover);
                }
                ui.painter().vline(r.max.x - 0.5, r.y_range(), Stroke::new(1.0, s.line));
                ui.painter().galley(pos2(r.min.x + 10.0, r.center().y - g.size().y / 2.0), g, s.text);
                if resp.clicked() {
                    act = Some(TabAction::Select(i));
                }
                let id = resp.id.with("close");
                if resp.middle_clicked() {
                    act = Some(TabAction::Close(i));
                }
                if !path.is_empty() {
                    resp.on_hover_text(path);
                }
                if close_box(ui, Rect::from_center_size(pos2(r.max.x - 14.0, r.center().y), vec2(16.0, 16.0)), id, &format!("Close {name}"), &s) {
                    act = Some(TabAction::Close(i));
                }
            }
            let (r, resp) = ui.allocate_exact_size(vec2(26.0, h), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "New tab"));
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r.shrink(4.0), 2.0, s.hover);
            }
            let (c, k) = (r.center(), Stroke::new(1.4, s.weak));
            ui.painter().hline(c.x - 4.5..=c.x + 4.5, c.y, k);
            ui.painter().vline(c.x, c.y - 4.5..=c.y + 4.5, k);
            if resp.on_hover_text("New script").clicked() {
                act = Some(TabAction::New);
            }
        });
    });
    act
}

/// Column captions, each at the given distance from the left edge.
pub fn header(ui: &mut Ui, cols: &[(&str, f32)]) {
    let s = skin(ui.visuals().dark_mode);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, s.header);
    ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, s.line));
    for (i, (t, x)) in cols.iter().enumerate() {
        ui.painter().text(pos2(r.min.x + x, r.center().y), Align2::LEFT_CENTER, t, FontId::proportional(11.5), s.weak);
        if i > 0 {
            ui.painter().vline(r.min.x + x - 6.0, r.min.y + 3.0..=r.max.y - 4.0, Stroke::new(1.0, s.line));
        }
    }
}
pub const ROW: f32 = 21.0;
/// A list row: picture, then text in columns (text, left edge, monospace).
pub fn row(ui: &mut Ui, icon: Option<Icon>, cols: &[(&str, f32, bool)], picked: bool, faint: bool) -> Response {
    let dark = ui.visuals().dark_mode;
    let s = skin(dark);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, cols[0].0));
    if picked {
        ui.painter().rect_filled(r, 0.0, s.pick);
    } else if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 0.0, s.hover);
    }
    if let Some(i) = icon {
        icons::draw(ui.painter(), Rect::from_center_size(pos2(r.min.x + 15.0, r.center().y), vec2(15.0, 15.0)), i, dark);
    }
    for (i, (t, x, mono)) in cols.iter().enumerate() {
        let end = cols.get(i + 1).map_or(r.max.x, |c| r.min.x + c.1 - 6.0);
        let cell = Rect::from_min_max(pos2(r.min.x + x, r.min.y), pos2(end, r.max.y));
        let font = if *mono { FontId::monospace(12.5) } else { FontId::proportional(13.0) };
        ui.painter().with_clip_rect(cell.intersect(ui.clip_rect())).text(pos2(cell.min.x, r.center().y), Align2::LEFT_CENTER, t, font, if faint { s.weak } else { s.text });
    }
    resp
}
