//! Drives the real window contents without a display.
//! Set RUSTLAB_SHOTS to a folder to keep pictures of each step.
use super::*;
use egui_kittest::Harness;
use std::time::{Duration, Instant};

type H = Harness<'static, App>;
fn start() -> H {
    let mut h = Harness::builder().with_size([1280.0, 800.0]).with_theme(egui::Theme::Light).with_max_steps(20).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx, vec![]));
    idle(&mut h);
    h
}
fn wait(h: &mut H, what: &str, f: impl Fn(&App) -> bool) {
    let t = Instant::now();
    loop {
        h.run_steps(1);
        if f(h.state()) {
            return;
        }
        assert!(t.elapsed() < Duration::from_secs(5), "timed out waiting for {what}:\n{}", text(h));
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn idle(h: &mut H) {
    wait(h, "idle", |a| !a.busy);
    // The input field needs a frame to take the focus back before keys reach it.
    h.run_steps(2);
}
fn text(h: &H) -> String {
    h.state().lines.iter().map(|l| l.1.as_str()).collect::<Vec<_>>().join("\n")
}
fn enter(h: &mut H, s: &str) {
    h.run_steps(2);
    h.event(egui::Event::Text(s.into()));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(1);
}
fn shot(h: &mut H, name: &str) {
    if let Some(d) = std::env::var_os("RUSTLAB_SHOTS") {
        h.run_steps(3);
        h.render().expect("render").save(Path::new(&d).join(format!("{name}.png"))).expect("save");
    }
}

#[test]
fn commands_history_and_errors() {
    let mut h = start();
    enter(&mut h, "x = magic(4)");
    idle(&mut h);
    assert!(text(&h).contains(">> x = magic(4)\n"), "{}", text(&h));
    assert!(text(&h).contains("    16     2     3    13"));
    assert_eq!(h.state().vars[0].size, "4×4");
    enter(&mut h, "x(9,9)");
    idle(&mut h);
    let e: Vec<_> = h.state().lines.iter().filter(|l| l.0 == Kind::Error && !l.1.is_empty()).collect();
    assert_eq!(e.len(), 1);
    assert!(e[0].1.contains("Index in position 1 exceeds array bounds"), "{}", e[0].1);
    h.key_press(Key::ArrowUp);
    h.key_press(Key::ArrowUp);
    h.run_steps(3);
    assert_eq!(h.state().input, "x = magic(4)");
    h.key_press(Key::Escape);
    // A block typed line by line runs once it is complete.
    for l in ["for k = 1:2", "disp(k*10)", "end"] {
        enter(&mut h, l);
        idle(&mut h);
    }
    assert!(text(&h).ends_with("end\n    10\n\n    20\n") || text(&h).contains("    10\n    20"), "{}", text(&h));
    h.event(egui::Event::Text("linsp".into()));
    h.run_steps(2);
    h.key_press(Key::Tab);
    h.run_steps(3);
    assert_eq!(h.state().input, "linspace");
    shot(&mut h, "commands");
}

#[test]
fn stop_and_input() {
    let mut h = start();
    enter(&mut h, "while true, end");
    wait(&mut h, "busy", |a| a.busy);
    h.state_mut().stop();
    idle(&mut h);
    enter(&mut h, "n = input('How many? ');");
    wait(&mut h, "prompt", |a| a.prompt.is_some());
    enter(&mut h, "7");
    idle(&mut h);
    assert!(text(&h).contains("How many? 7"), "{}", text(&h));
    assert_eq!(h.state().vars[0].value, "7");
}

#[test]
fn script_editor_and_figures() {
    let mut h = start();
    h.state_mut().docs[0].text = include_str!("../../../examples/plots.m").into();
    h.run_steps(2);
    h.key_press(Key::F5);
    h.run_steps(2);
    idle(&mut h);
    assert_eq!(h.state().figs.len(), 3, "{}", text(&h));
    shot(&mut h, "figures");
    // Closing a window removes the figure from the program too.
    enter(&mut h, "close all");
    idle(&mut h);
    h.run_steps(2);
    assert!(h.state().figs.is_empty());
    shot(&mut h, "editor");
    h.ctx.set_theme(egui::Theme::Dark);
    shot(&mut h, "dark");
    h.state_mut().ask = Some(Ask::CloseTab(0));
    shot(&mut h, "unsaved");
}
