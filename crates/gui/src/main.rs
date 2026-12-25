#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui;

fn main() -> eframe::Result {
    // The interpreter reports its own failures in the command window.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if std::thread::current().name() != Some("interpreter") {
            hook(p);
        }
    }));
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("RustLab").with_app_id("rustlab").with_inner_size([1280.0, 800.0]).with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };
    let files: Vec<_> = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect();
    eframe::run_native("RustLab", opt, Box::new(|cc| Ok(Box::new(rustlab_gui::App::new(&cc.egui_ctx, files)))))
}
