//! The C or Rust code made from a model, shown in the window of the model.
use super::*;
use rustlab_core::sim::codegen;

/// Files of the generated code.
pub(super) struct Made {
    folder: std::path::PathBuf,
    files: Vec<(String, String)>,
    at: usize,
}

impl Diagram {
    /// Ask for the code of this model.
    pub(super) fn generate(&mut self) {
        self.made = None;
        self.acts.push(Act::Generate);
    }
    /// The code has been made in `dir`: show it.
    pub fn generated(&mut self, dir: &std::path::Path) {
        let name = codegen::folder(&self.model);
        // `model_grt_rtw` holds `model.c`, and `model_rust_rtw` a package with `src/lib.rs`.
        let rust = name.ends_with("_rust_rtw");
        let main = if rust { "src/lib.rs".into() } else { format!("{}.c", name.rsplitn(3, '_').last().unwrap_or("")) };
        let folder = dir.join(name);
        let mut files: Vec<(String, String)> = vec![];
        for (at, sub) in [(folder.clone(), ""), (folder.join("src"), "src/")] {
            for f in std::fs::read_dir(&at).into_iter().flatten().flatten() {
                let n = f.file_name().to_string_lossy().into_owned();
                let own = if rust { n.ends_with(".rs") || n == "Cargo.toml" } else { n.ends_with(".c") || n.ends_with(".h") || n == "Makefile" || n == "CMakeLists.txt" };
                if let (true, Ok(t)) = (own, std::fs::read_to_string(f.path())) {
                    files.push((format!("{sub}{n}"), t));
                }
            }
        }
        if files.is_empty() {
            return;
        }
        // The model itself first.
        files.sort_by_key(|f| (f.0 != main, f.0.to_lowercase()));
        self.made = Some(Made { folder, files, at: 0 });
    }
    pub(super) fn made_window(&mut self, ctx: &egui::Context, mut m: Made) -> Option<Made> {
        let mut open = true;
        egui::Window::new(format!("Code: {}", self.model.name)).id(egui::Id::unique(("made", self.uid))).open(&mut open).collapsible(false).default_size([720.0, 460.0]).pivot(Align2::CENTER_CENTER).default_pos(self.canvas.center()).show(ctx, |ui| {
            ui.add(egui::Label::new(RichText::new(m.folder.display().to_string()).weak()).truncate()).on_hover_text("The folder with the code and, if there is a compiler, the program");
            ui.horizontal_wrapped(|ui| {
                let old = self.model.get("TargetLang").unwrap_or("C").to_string();
                for l in ["C", "Rust"] {
                    if ui.selectable_label(old == l, l).on_hover_text(format!("Generate {l} code")).clicked() && old != l {
                        let b = self.snapshot();
                        self.model.set("TargetLang", l);
                        self.changed(b);
                        self.generate();
                    }
                }
                ui.separator();
                for (i, f) in m.files.iter().enumerate() {
                    ui.selectable_value(&mut m.at, i, &f.0);
                }
            });
            ui.separator();
            egui::ScrollArea::both().id_salt(m.at).auto_shrink(false).show(ui, |ui| {
                // A buffer that cannot be changed still lets text be marked and copied.
                let mut t = m.files[m.at].1.as_str();
                ui.add(egui::TextEdit::multiline(&mut t).code_editor().desired_width(f32::INFINITY).frame(egui::Frame::NONE)).accessible_name("Generated code");
            });
        });
        open.then_some(m)
    }
}
