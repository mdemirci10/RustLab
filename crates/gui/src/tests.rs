//! Drives the real window contents without a display.
//! Set RUSTLAB_SHOTS to a folder to keep pictures of each step.
use super::*;
use egui_kittest::{kittest::{NodeT, Queryable}, Harness};
use std::time::{Duration, Instant};

type H = Harness<'static, App>;
fn start() -> H {
    let mut h = Harness::builder().with_size([1280.0, 800.0]).with_theme(egui::Theme::Light).with_max_steps(20).with_step_dt(1.0 / 60.0).wgpu().build_eframe(|cc| App::new(&cc.egui_ctx, vec![]));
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
        // Long, because shared build machines can be very slow; a test that works does not wait for it.
        assert!(t.elapsed() < Duration::from_secs(60), "timed out waiting for {what}:\n{}", text(h));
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
        std::fs::create_dir_all(&d).expect("folder for pictures");
        // One picture at a time: without a graphics card, several at once outlast the time a picture may take.
        static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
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
    // However early the stop comes, it is not lost, and it does not reach the next command.
    for i in 0..200 {
        let a = h.state_mut();
        a.busy = true;
        a.engine.run("while true, end".into());
        a.stop();
        idle(&mut h);
        if i % 20 == 0 {
            h.state_mut().stop();
            enter(&mut h, "k = 3;");
            idle(&mut h);
            assert_eq!(h.state().vars[0].value, "3", "{}", text(&h));
        }
    }
    enter(&mut h, "clear k, n = input('How many? ');");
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

fn click(h: &mut H, label: &str) {
    h.get_all_by_label(label).next().unwrap_or_else(|| panic!("no '{label}'")).click();
    h.run_steps(3);
}

#[test]
fn toolstrip() {
    let mut h = start();
    enter(&mut h, "x = linspace(0, 6, 50); y = sin(x); A = peaks(20); s = 'text';");
    idle(&mut h);
    shot(&mut h, "home");
    // Plot from the workspace selection.
    click(&mut h, "PLOTS");
    shot(&mut h, "plots-empty");
    assert!(h.query_by_label("surf").unwrap().accesskit_node().is_disabled());
    click(&mut h, "A");
    assert_eq!(h.state().picked, ["A"]);
    shot(&mut h, "plots");
    click(&mut h, "surf");
    idle(&mut h);
    assert!(text(&h).contains(">> surf(A)"), "{}", text(&h));
    assert_eq!(h.state().figs.len(), 1, "{}", text(&h));
    enter(&mut h, "close all");
    idle(&mut h);
    // Text cannot be plotted.
    click(&mut h, "s");
    assert!(h.query_by_label("plot").unwrap().accesskit_node().is_disabled());
    // Editing buttons act on the selected lines and keep them selected.
    click(&mut h, "EDITOR");
    h.state_mut().docs[0].text = "%% One\na = 1;\n%% Two\nb = 2;\nc = 3;".into();
    h.state_mut().reselect = Some((3, 4));
    h.run_steps(2);
    shot(&mut h, "editor-tab");
    click(&mut h, "Comment");
    assert_eq!(h.state().docs[0].text, "%% One\na = 1;\n%% Two\n% b = 2;\n% c = 3;");
    click(&mut h, "Uncomment");
    click(&mut h, "Indent");
    assert_eq!(h.state().docs[0].text, "%% One\na = 1;\n%% Two\n    b = 2;\n    c = 3;");
    click(&mut h, "Outdent");
    assert_eq!(h.state().docs[0].text, "%% One\na = 1;\n%% Two\nb = 2;\nc = 3;");
    assert_eq!(h.state().selection, "b = 2;\nc = 3;");
    // A click on the strip must not lose the selection it is about to run.
    click(&mut h, "Run Selection");
    idle(&mut h);
    assert!(text(&h).contains(">> b = 2;\n   c = 3;"), "{}", text(&h));
    click(&mut h, "Run Section");
    idle(&mut h);
    let has = |h: &H, n: &str| h.state().vars.iter().any(|v| v.name == n);
    assert!(has(&h, "c") && !has(&h, "a"), "{}", text(&h));
    h.ctx.set_theme(egui::Theme::Dark);
    shot(&mut h, "editor-dark");
    click(&mut h, "HOME");
    shot(&mut h, "home-dark");
    click(&mut h, "Layout");
    shot(&mut h, "layout-menu");
    click(&mut h, "Workspace");
    assert!(!h.state().show.vars);
    h.key_press(Key::Escape);
    h.run_steps(2);
    click(&mut h, "Clear Workspace");
    idle(&mut h);
    assert!(h.state().vars.is_empty());
    click(&mut h, "New Function");
    assert!(h.state().docs[1].text.starts_with("function"));
    h.set_size(egui::vec2(700.0, 500.0));
    shot(&mut h, "narrow");
}

/// Held by tests that change the folder of the process.
static FOLDER: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn folder_history() {
    let _turn = FOLDER.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = start();
    let first = h.state().cwd.clone();
    click(&mut h, "Go to the parent folder");
    idle(&mut h);
    assert_eq!(h.state().cwd, first.parent().unwrap());
    click(&mut h, "Previous folder");
    idle(&mut h);
    assert_eq!(h.state().cwd, first);
    click(&mut h, "Next folder");
    idle(&mut h);
    assert_eq!(h.state().cwd, first.parent().unwrap());
    click(&mut h, "Previous folder");
    idle(&mut h);
    assert_eq!((h.state().cwd.clone(), h.state().trail.len()), (first, 2));
}

#[test]
fn panels() {
    let mut h = start();
    enter(&mut h, "x = 1:5; z = 3+4i; name = 'RustLab'; c = {1, 'a'}; result = magic(4) > 5;");
    idle(&mut h);
    h.state_mut().docs[0].text = include_str!("../../../examples/basics.m").into();
    click(&mut h, "New tab");
    assert_eq!((h.state().docs.len(), h.state().cur), (2, 1));
    click(&mut h, "Untitled*");
    assert_eq!(h.state().cur, 0);
    shot(&mut h, "panels");
    h.ctx.set_theme(egui::Theme::Dark);
    shot(&mut h, "panels-dark");
    // An unchanged tab closes at once, a changed one asks first.
    click(&mut h, "Close Untitled");
    assert!(h.state().ask.is_some() && h.state().docs.len() == 2);
    h.state_mut().ask = None;
    h.state_mut().docs[0].text.clear();
    h.run_steps(2);
    click(&mut h, "Close Untitled");
    assert_eq!(h.state().docs.len(), 1);
    for (label, on) in [("Hide Current Folder", |a: &App| a.show.files), ("Hide Workspace", |a: &App| a.show.vars), ("Hide Command Window", |a: &App| a.show.command)] as [(&str, fn(&App) -> bool); 3] {
        click(&mut h, label);
        assert!(!on(h.state()), "{label}");
    }
    shot(&mut h, "panels-hidden");
}

// ---- block diagrams ----

/// A real mouse stays where it is after a click, unlike the harness's own.
fn press(h: &mut H, pos: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
}
fn drag(h: &mut H, a: egui::Pos2, b: egui::Pos2) {
    h.hover_at(a);
    h.run_steps(1);
    press(h, a, true);
    h.run_steps(1);
    for i in 1..=4 {
        h.hover_at(a + (b - a) * i as f32 / 4.0);
        h.run_steps(1);
    }
    press(h, b, false);
    h.run_steps(2);
}
fn spot(h: &H, name: &str, port: Option<(bool, usize)>) -> egui::Pos2 {
    h.state().diagrams[0].spot(name, port)
}
fn click_at(h: &mut H, p: egui::Pos2, times: usize) {
    // Long enough that earlier clicks do not count towards a double click.
    h.hover_at(p);
    h.run_steps(30);
    for _ in 0..times {
        press(h, p, true);
        press(h, p, false);
    }
    h.run_steps(3);
}
/// Type a command although a diagram has the focus; on screen these are separate windows.
fn console(h: &mut H, s: &str) {
    h.state_mut().focus_input = true;
    enter(h, s);
    idle(h);
    h.run_steps(2);
}
const LOOP: &str = "new_system('servo'); add_block('built-in/Step','servo/Step'); add_block('built-in/Sum','servo/Sum','Inputs','|+-'); \
    add_block('built-in/PIDController','servo/PID','P','6','I','4'); add_block('built-in/TransferFcn','servo/Plant','Denominator','[1 2 1]'); \
    add_block('built-in/Scope','servo/Scope','NumInputPorts','2'); add_block('built-in/Display','servo/Display'); \
    add_line('servo',{'Step/1','Sum/1','PID/1','Plant/1','Plant/1','PID/1','Plant/1'},{'Sum/1','PID/1','Plant/1','Sum/2','Scope/1','Scope/2','Display/1'}); open_system('servo');";

#[test]
fn model_run_and_scope() {
    let mut h = start();
    console(&mut h, LOOP);
    assert_eq!(h.state().diagrams.len(), 1, "{}", text(&h));
    h.run_steps(3);
    click(&mut h, "Arrange");
    shot(&mut h, "model");
    assert_eq!(h.state().diagrams[0].model.root.lines.len(), 7);
    // The button next to "Stop Time", not the script's.
    let run = h.get_all_by_label("Run").last().unwrap();
    run.click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    let v = h.state().diagrams[0].displays["servo/Display"][0];
    assert!((v - 1.0).abs() < 0.05, "{v}");
    assert!(h.state().vars.iter().any(|v| v.name == "out"));
    let s = spot(&h, "Scope", None);
    click_at(&mut h, s, 2);
    idle(&mut h);
    h.run_steps(2);
    assert_eq!(h.state().figs.len(), 1, "{}", text(&h));
    shot(&mut h, "model-scope");
    // A bad setting is reported in the window and names the block.
    console(&mut h, "close all; set_param('servo/Plant', 'Numerator', 'nosuch')");
    h.get_all_by_label("Run").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.contains("servo/Plant"), "{}", h.state().diagrams[0].error);
    shot(&mut h, "model-error");
    h.ctx.set_theme(egui::Theme::Dark);
    shot(&mut h, "model-dark");
}

#[test]
fn model_editing() {
    let mut h = start();
    click(&mut h, "Simulink");
    click(&mut h, "New model");
    let root = |h: &H| h.state().diagrams[0].model.root.clone();
    shot(&mut h, "model-empty");
    // From the library by dragging, then by double click.
    let from = h.get_all_by_label("Constant").next().unwrap().rect().center();
    let to = h.get_all_by_label("Diagram").next().unwrap().rect().center();
    drag(&mut h, from, to - egui::vec2(150.0, 0.0));
    assert_eq!(root(&h).blocks.len(), 1);
    // Quick insert by name.
    click_at(&mut h, to, 2);
    h.event(egui::Event::Text("gai".into()));
    h.run_steps(2);
    shot(&mut h, "model-quick");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(root(&h).find("Gain").is_some(), "{:?}", root(&h).blocks);
    let from = h.get_all_by_label("Scope").next().unwrap().rect().center();
    drag(&mut h, from, to + egui::vec2(150.0, 0.0));
    // Port to port, then port to block, then a branch pulled from a line.
    let (a, b) = (spot(&h, "Constant", Some((true, 0))), spot(&h, "Gain", Some((false, 0))));
    drag(&mut h, a, b);
    assert_eq!(root(&h).lines.len(), 1);
    let (a, b) = (spot(&h, "Gain", Some((true, 0))), spot(&h, "Scope", None));
    drag(&mut h, a, b);
    assert_eq!(root(&h).lines.len(), 2);
    let a = spot(&h, "Constant", None);
    drag(&mut h, a, a - egui::vec2(20.0, 60.0));
    assert_eq!(root(&h).lines.len(), 2);
    // Parameters.
    let g = spot(&h, "Gain", None);
    click_at(&mut h, g, 2);
    shot(&mut h, "model-form");
    let f = h.get_all_by_label("Gain").filter(|n| n.accesskit_node().is_text_input()).last().unwrap();
    f.focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("2.5".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    let gain = |h: &H| root(h).blocks[&root(h).find("Gain").unwrap()].get("Gain").to_string();
    assert_eq!(gain(&h), "2.5");
    // Undo and redo with the keyboard.
    let empty = to + egui::vec2(0.0, 150.0);
    click_at(&mut h, empty, 1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(2);
    assert_eq!(gain(&h), "1");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Y);
    h.run_steps(2);
    assert_eq!(gain(&h), "2.5");
    // Copy and paste.
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.event(egui::Event::Copy);
    h.run_steps(1);
    let t = h.output().platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).expect("copied");
    h.event(egui::Event::Paste(t));
    h.run_steps(2);
    assert_eq!((root(&h).blocks.len(), root(&h).lines.len()), (6, 4));
    shot(&mut h, "model-paste");
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!((root(&h).blocks.len(), root(&h).lines.len()), (3, 2));
    // Group, enter, come back.
    let g = spot(&h, "Gain", None);
    click_at(&mut h, g, 1);
    click(&mut h, "Create Subsystem");
    assert_eq!((root(&h).blocks.len(), root(&h).lines.len()), (3, 2));
    let s = spot(&h, "Subsystem", None);
    click_at(&mut h, s, 2);
    assert_eq!(h.state().diagrams[0].at.len(), 1);
    shot(&mut h, "model-inside");
    click(&mut h, "Go to the diagram around this one");
    assert!(h.state().diagrams[0].at.is_empty());
    // The interpreter sees the same model.
    console(&mut h, "o = sim('untitled'); n = numel(find_system('untitled'))");
    assert_eq!(h.state().vars.iter().find(|v| v.name == "n").unwrap().value, "7", "{}", text(&h));
    // Save, change, and be asked before closing.
    let dir = std::env::temp_dir().join(format!("rl_gui_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(h.state_mut().write_model(0, dir.join("saved.mdl")));
    assert!(!h.state().diagrams[0].model.dirty);
    console(&mut h, "set_param('saved/Constant', 'Value', '9'); m = get_param('saved', 'Name');");
    assert_eq!(h.state().diagrams[0].model.name, "saved", "{}", text(&h));
    assert!(h.state().unsaved());
    h.state_mut().diagrams[0].close();
    h.run_steps(2);
    shot(&mut h, "model-close");
    click(&mut h, "Save");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Aerospace and radar blocks, with room between them.
#[test]
fn addon_blocks_draw() {
    let mut h = start();
    let mut s = String::from("new_system('air');");
    let n = rustlab_core::sim::LIBRARY.iter().filter(|b| rustlab_core::sim::aero::def(b.kind).is_some()).enumerate().map(|(i, b)| {
        let (x, y) = (40 + 150 * (i % 8), 40 + 175 * (i / 8));
        s += &format!("add_block('built-in/{}', 'air/{}', 'Position', [{x} {y} {} {}]);", b.kind, b.name.replace('/', "//"), x as f64 + b.size.0, y as f64 + b.size.1);
    }).count();
    s += "add_block('built-in/Constant','air/c','Value','1234'); add_line('air','c/1','Altimeter Indicator/1'); add_block('built-in/Constant','air/k','Value','[15;10]'); add_line('air','k/1','Artificial Horizon/1'); open_system('air')";
    console(&mut h, &s);
    assert_eq!(h.state().diagrams[0].model.root.blocks.len(), n + 2, "{}", text(&h));
    click(&mut h, "Hide Library Browser");
    for (i, y) in (0..n.div_ceil(8)).step_by(4).enumerate() {
        for x in [0, 1] {
            h.state_mut().diagrams[0].look_at(egui::pos2(320.0 + 600.0 * x as f32, 300.0 + 175.0 * y as f32), 1.3);
            shot(&mut h, &format!("addons-{i}{x}"));
        }
    }
}

#[test]
fn every_block_draws() {
    let mut h = start();
    let mut s = String::from("new_system('all');");
    for (i, b) in rustlab_core::sim::LIBRARY.iter().enumerate() {
        let (x, y) = (40 + 95 * (i % 12), 40 + 75 * (i / 12));
        let (w, t) = (b.size.0, b.size.1);
        s += &format!("add_block('built-in/{0}', 'all/{1}', 'Position', [{x} {y} {2} {3}]);", b.kind, b.name, x as f64 + w, y as f64 + t);
    }
    console(&mut h, &(s + "open_system('all')"));
    assert_eq!(h.state().diagrams[0].model.root.blocks.len(), rustlab_core::sim::LIBRARY.len(), "{}", text(&h));
    click(&mut h, "Hide Library Browser");
    click(&mut h, "Fit View");
    shot(&mut h, "model-blocks");
    if std::env::var_os("RUSTLAB_SHOTS").is_some() {
        for (i, c) in [(300.0, 200.0), (850.0, 200.0), (300.0, 560.0), (850.0, 560.0), (300.0, 920.0), (850.0, 920.0), (300.0, 1280.0), (850.0, 1280.0), (300.0, 1540.0), (850.0, 1540.0), (300.0, 1800.0), (850.0, 1800.0), (300.0, 2060.0), (850.0, 2060.0), (300.0, 2320.0), (850.0, 2320.0), (300.0, 2580.0), (850.0, 2580.0), (300.0, 2840.0), (850.0, 2840.0)].iter().enumerate() {
            h.state_mut().diagrams[0].look_at(egui::pos2(c.0, c.1), 1.7);
            shot(&mut h, &format!("blocks-{i}"));
        }
    }
    click(&mut h, "Model Settings");
    shot(&mut h, "model-settings");
}

#[test]
fn example_models_open() {
    let mut h = start();
    for n in ["bouncing_ball", "pid_control", "motor_speed", "crossing"] {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/{n}.mdl"));
        h.state_mut().open_doc(&p);
        idle(&mut h);
        h.run_steps(3);
        shot(&mut h, n);
        let d = &h.state().diagrams;
        assert_eq!((d.len(), d[0].model.name.as_str(), d[0].model.dirty), (1, n, false), "{}", text(&h));
        if n == "crossing" {
            let c = spot(&h, "Crossing", None);
            click_at(&mut h, c, 2);
            shot(&mut h, "crossing-chart");
            h.get_all_by_label("Run").last().unwrap().click();
            h.run_steps(2);
            idle(&mut h);
            assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
            shot(&mut h, "crossing-run");
            h.state_mut().figs.clear();
        }
        h.state_mut().close_model(0);
        h.run_steps(2);
    }
}

#[test]
fn models_from_the_toolstrip() {
    let mut h = start();
    click(&mut h, "Simulink");
    shot(&mut h, "models-menu");
    click(&mut h, "Bouncing ball");
    let names = |h: &H| h.state().diagrams.iter().map(|d| (d.model.name.clone(), d.model.path.is_some())).collect::<Vec<_>>();
    assert_eq!(names(&h), [("bouncing_ball".into(), false)]);
    console(&mut h, "o = sim('bouncing_ball', 'StopTime', '1'); new_system('hidden');");
    assert!(text(&h).contains("sim(") && h.state().lines.iter().all(|l| l.0 != Kind::Error), "{}", text(&h));
    h.state_mut().close_model(0);
    // The strip's own button works on every tab, and reaches models without a window.
    h.state_mut().figs.clear();
    h.run_steps(3);
    click(&mut h, "EDITOR");
    click(&mut h, "Simulink: build and simulate block diagrams");
    shot(&mut h, "models-menu-editor");
    click(&mut h, "hidden");
    idle(&mut h);
    assert_eq!(names(&h), [("hidden".into(), false)]);
    h.state_mut().close_model(0);
    h.run_steps(2);
    assert!(h.state().models.is_empty());
}

#[test]
fn zoom_and_cursors() {
    let mut h = start();
    console(&mut h, "t = 0:0.01:10; subplot(2,1,1); plot(t, sin(t), t, 2*t); legend('sine', 'ramp'); subplot(2,1,2); plot(t, cos(t)); grid on");
    h.run_steps(4);
    click(&mut h, "Cursors");
    h.state_mut().figs.get_mut(&1).unwrap().cursors = Some([2.0, 6.0]);
    h.run_steps(3);
    shot(&mut h, "figure-cursors");
    // sine, ramp and cosine at the first cursor, and the mean of the ramp
    for v in ["0.9093", "4", "-0.41615", "8"] {
        assert!(h.query_all_by_label(v).next().is_some(), "{v}");
    }
    click(&mut h, "Zoom");
    let r = h.query_all_by_label("Cursors").next().unwrap().rect();
    let (a, b) = (egui::pos2(r.max.x + 60.0, r.max.y + 200.0), egui::pos2(r.max.x + 160.0, r.max.y + 240.0));
    h.drag_at(a);
    h.run_steps(2);
    h.hover_at(b);
    h.run_steps(2);
    h.drop_at(b);
    h.run_steps(3);
    shot(&mut h, "figure-zoom");
    let l = h.state().figs[&1].fig.axes.iter().map(|a| a.lim[0]).collect::<Vec<_>>();
    assert!(l[0].is_some() && l[0] == l[1], "{l:?}");
    click(&mut h, "Reset View");
    assert!(h.state().figs[&1].fig.axes.iter().all(|a| a.lim[0].is_none()));
}

#[test]
fn windows_with_controls() {
    let mut h = start();
    h.state_mut().docs[0].text = "f = uifigure('Name', 'App', 'Position', [1 1 420 300]);
b = uibutton(f, 'Text', 'Press me', 'Position', [20 250 100 25]); b.ButtonPushedFcn = @(s, e) assignin('base', 'pressed', 1);
c = uicheckbox(f, 'Text', 'Agree', 'Position', [20 220 100 22]);
e = uieditfield(f, 'Position', [20 190 100 22], 'ValueChangedFcn', @(s, e) assignin('base', 'typed', e.Value));
t = uitabgroup(f, 'Position', [150 20 250 250]); t1 = uitab(t, 'Title', 'First'); t2 = uitab(t, 'Title', 'Second');
uibutton(t1, 'Text', 'On first'); uibutton(t2, 'Text', 'On second', 'ButtonPushedFcn', @(s, e) error('Wrong thing'));".into();
    h.run_steps(2);
    h.key_press(Key::F5);
    h.run_steps(2);
    idle(&mut h);
    h.run_steps(5);
    shot(&mut h, "controls");
    let has = |a: &App, n: &str, v: &str| a.vars.iter().any(|x| x.name == n && x.value == v);
    click(&mut h, "Press me");
    wait(&mut h, "callback", |a| has(a, "pressed", "1"));
    click(&mut h, "Agree");
    wait(&mut h, "check box", |a| a.figs[&1].fig.controls[1].value == 1.0);
    // Text reaches the program once the field is left.
    let e = h.get_all_by_role(egui::Role::TextInput).find(|n| n.rect().width() < 110.0).expect("no text field");
    e.click();
    h.run_steps(3);
    h.event(egui::Event::Text("hello".into()));
    h.run_steps(2);
    click(&mut h, "Agree");
    wait(&mut h, "text", |a| has(a, "typed", "'hello'"));
    assert!(h.query_by_label("On second").is_none());
    click(&mut h, "Second");
    wait(&mut h, "tab", |a| a.figs[&1].fig.controls[3].picked == [1]);
    h.run_steps(3);
    // An error in a callback is reported and stops nothing.
    click(&mut h, "On second");
    wait(&mut h, "error", |a| a.lines.iter().any(|l| l.0 == Kind::Error && l.1.contains("Wrong thing")));
    // A program waiting for an answer goes on when it is given.
    h.state_mut().focus_input = true;
    enter(&mut h, "close all; a = questdlg('Go on?', 'Question', 'Sure', 'Never', 'Sure')");
    wait(&mut h, "dialog", |a| a.figs.values().any(|f| f.fig.name == "Question"));
    h.run_steps(5);
    shot(&mut h, "dialog");
    assert!(h.state().busy);
    click(&mut h, "Never");
    idle(&mut h);
    assert!(text(&h).contains("'Never'"), "{}", text(&h));
    wait(&mut h, "closed", |a| a.figs.is_empty());
    // The example program.
    h.state_mut().docs[0].text = include_str!("../../../examples/interface.m").to_string() + "\ninterface\n";
    let text = h.state().docs[0].text.clone();
    let (head, body) = text.split_at(text.find("function").unwrap());
    h.state_mut().docs[0].text = format!("{head}interface\n{}", body.replace("\ninterface\n", "\n"));
    h.run_steps(2);
    h.key_press(Key::F5);
    h.run_steps(2);
    idle(&mut h);
    wait(&mut h, "example", |a| a.figs.len() == 1);
    h.run_steps(5);
    shot(&mut h, "interface");
}
/// Every sign that pictures and labels use has a glyph in the fonts.
#[test]
fn signs_have_glyphs() {
    let h = start();
    let mut bad = std::collections::BTreeSet::new();
    h.ctx.fonts_mut(|f| {
        for c in [include_str!("blocks.rs"), include_str!("diagram.rs"), include_str!("chart.rs"), include_str!("forms.rs")].concat().chars().filter(|c| !c.is_ascii()) {
            if !f.has_glyph(&FontId::proportional(12.0), c) {
                bad.insert(c);
            }
        }
    });
    assert!(bad.is_empty(), "{bad:?}");
}

const TOUR: &str = "new_system('tour'); add_block('built-in/Sin','tour/Wave','Position',[40 60 70 90]); add_block('built-in/Constant','tour/Set','Value','[1 2 3]','Position',[40 140 70 170]); \
    add_block('built-in/Gain','tour/K','Gain','4','Position',[150 60 180 90]); add_block('built-in/ZeroOrderHold','tour/Hold','SampleTime','0.5','Position',[240 60 275 90]); add_block('built-in/BusCreator','tour/Bus','Position',[330 70 335 160]); \
    add_block('built-in/Scope','tour/Scope','Position',[420 100 450 132]); add_block('built-in/SubSystem','tour/Drive','Position',[150 210 250 260]); add_block('built-in/Gain','tour/Drive/g','Gain','r*2'); \
    delete_line('tour/Drive','In1/1','Out1/1'); add_line('tour/Drive',{'In1/1','g/1'},{'g/1','Out1/1'}); set_param('tour/Drive','Mask','on','MaskType','Drive','MaskDescription','A motor','MaskPrompts',{'Resistance','Mode'},'MaskVariables','r=@1;m=&2;','MaskStyles',{'edit','popup(slow|fast)'},'MaskValues',{'2','fast'},'MaskDisplay','plot([0 1 2 3],[0 2 1 3]); port_label(''input'',1,''V'')'); \
    add_block('built-in/Display','tour/Out','Position',[320 220 410 250]); add_line('tour',{'Wave/1','K/1','Hold/1','Set/1','Bus/1','Wave/1','Drive/1'},{'K/1','Hold/1','Bus/1','Bus/2','Scope/1','Drive/1','Out/1'}); \
    h = get_param('tour/Wave','PortHandles'); set_param(h.Outport,'Name','speed','DataLogging','on'); add_note('tour','A few blocks to try',[40 20]); open_system('tour');";

fn root(h: &H) -> rustlab_core::sim::System {
    h.state().diagrams[0].model.root.clone()
}
fn chord(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(2);
}
#[test]
fn model_lines_notes_and_turns() {
    let mut h = start();
    console(&mut h, TOUR);
    h.run_steps(3);
    assert_eq!((root(&h).lines.len(), root(&h).notes.len()), (7, 1), "{}", text(&h));
    shot(&mut h, "tour");
    // Dragging the piece of a line moves it and keeps the ends; undo takes it back.
    let (a, b) = (spot(&h, "Drive", Some((true, 0))), spot(&h, "Out", Some((false, 0))));
    let m = a + (b - a) / 2.0;
    drag(&mut h, m, m + egui::vec2(0.0, 40.0));
    assert_eq!((root(&h).routes.len(), root(&h).lines.len()), (1, 7), "{:?}", root(&h).routes);
    let bends = root(&h).routes.values().next().unwrap().clone();
    assert_eq!(bends.len(), 4);
    shot(&mut h, "tour-pulled");
    // Corners stay when the model goes to a file and back.
    let dir = std::env::temp_dir().join(format!("rl_tour_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(h.state_mut().write_model(0, dir.join("tour.slx")));
    let (m, _) = commands::read_file(&dir.join("tour.slx")).map_err(|e| e.msg).unwrap();
    assert_eq!(m.root.routes.values().next().unwrap(), &bends);
    // Saving numbers the blocks and sorts the lines; the rest is the same.
    let same = |mut s: rustlab_core::sim::System| {
        s.lines.sort_by_key(|l| l.to);
        for b in s.blocks.values_mut() {
            b.sid = None;
            b.sub.iter_mut().flat_map(|q| q.blocks.values_mut()).for_each(|b| b.sid = None);
        }
        s
    };
    assert_eq!(same(m.root), same(root(&h)));
    std::fs::remove_dir_all(&dir).unwrap();
    chord(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(root(&h).routes.is_empty());
    // Turn, comment out and through.
    let k = root(&h).find("K").unwrap();
    let p = spot(&h, "K", None);
    click_at(&mut h, p, 1);
    chord(&mut h, Modifiers::COMMAND, Key::R);
    assert_eq!(root(&h).blocks[&k].rot, 1);
    shot(&mut h, "tour-turned");
    for _ in 0..3 {
        chord(&mut h, Modifiers::COMMAND, Key::R);
    }
    assert_eq!(root(&h).blocks[&k].rot, 0);
    chord(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Y);
    assert_eq!(root(&h).blocks[&k].get("Commented"), "through");
    chord(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::X);
    assert_eq!(root(&h).blocks[&k].get("Commented"), "on");
    shot(&mut h, "tour-out");
    chord(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::X);
    assert_eq!(root(&h).blocks[&k].get("Commented"), "off");
    // Name a signal by double-clicking its line.
    let (a, b) = (spot(&h, "K", Some((true, 0))), spot(&h, "Hold", Some((false, 0))));
    click_at(&mut h, a + (b - a) / 2.0, 2);
    h.event(egui::Event::Text("torque".into()));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(root(&h).signals[&(k, 0)].name, "torque");
    // An area around the chosen blocks takes them along.
    let e = spot(&h, "Out", None) + egui::vec2(0.0, 60.0);
    click_at(&mut h, e, 1);
    chord(&mut h, Modifiers::COMMAND, Key::A);
    let before = root(&h).blocks[&k].pos;
    click(&mut h, "Notes");
    click(&mut h, "Add area");
    assert!(root(&h).notes[1].area);
    click(&mut h, "Fit View");
    shot(&mut h, "tour-area");
    h.get_all_by_label("Diagram").next().unwrap().focus();
    h.run_steps(1);
    h.key_press(Key::ArrowRight);
    h.run_steps(2);
    assert_eq!(root(&h).blocks[&k].pos, before);
    // What the lines carry.
    for t in ["Signal dimensions", "Port data types", "Sample times and their colours", "Grid"] {
        click(&mut h, "Display");
        click(&mut h, t);
        idle(&mut h);
    }
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    let ports = h.state().engine.control.ports.lock().unwrap().clone();
    assert_eq!((ports["tour/Hold"][0].step, ports["tour/Set"][0].dims.as_str(), ports["tour/Bus"][0].kind.as_str()), (0.5, "3", "bus"));
    shot(&mut h, "tour-display");
}
#[test]
fn model_masks_settings_and_explorer() {
    let mut h = start();
    console(&mut h, TOUR);
    h.run_steps(3);
    let d = spot(&h, "Drive", None);
    click_at(&mut h, d, 2);
    shot(&mut h, "mask-dialog");
    let f = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Resistance");
    f.focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("5".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    let drive = root(&h).find("Drive").unwrap();
    assert_eq!(root(&h).blocks[&drive].mask.as_ref().unwrap().param("r").unwrap().value, "5");
    console(&mut h, "o = sim('tour', 'StopTime', '0'); v = get_param('tour/Drive', 'r');");
    assert!(h.state().vars.iter().any(|v| v.name == "v" && v.value == "'5'"), "{}", text(&h));
    click_at(&mut h, d, 1);
    chord(&mut h, Modifiers::COMMAND, Key::M);
    shot(&mut h, "mask-editor");
    click(&mut h, "Cancel");
    chord(&mut h, Modifiers::COMMAND, Key::U);
    // The dialog took the focus; the menu does the same.
    if h.state().diagrams[0].at.is_empty() {
        click_at(&mut h, d, 1);
        chord(&mut h, Modifiers::COMMAND, Key::U);
    }
    assert_eq!(h.state().diagrams[0].at, [drive]);
    click(&mut h, "Model Settings");
    for t in ["Data Import/Export", "Diagnostics", "Callbacks", "Solver"] {
        click(&mut h, t);
    }
    shot(&mut h, "settings-solver");
    click(&mut h, "Cancel");
    click(&mut h, "Model Explorer");
    shot(&mut h, "explorer");
    click(&mut h, "Scope");
    assert!(h.state().diagrams[0].at.is_empty());
    chord(&mut h, Modifiers::COMMAND, Key::F);
    h.event(egui::Event::Text("r*2".into()));
    h.run_steps(3);
    click(&mut h, "tour/Drive/g");
    assert_eq!(h.state().diagrams[0].at, [drive]);
    shot(&mut h, "explorer-find");
}
#[test]
fn model_pause_and_step() {
    let mut h = start();
    console(&mut h, "new_system('long'); add_block('built-in/Clock','long/t'); add_block('built-in/Display','long/d'); add_block('built-in/Scope','long/s'); add_line('long',{'t/1','t/1'},{'d/1','s/1'}); set_param('long','Solver','ode4','FixedStep','1e-4','StopTime','1e3'); open_system('long');");
    let time = |a: &App| f64::from_bits(a.engine.control.time.load(Ordering::Relaxed));
    // The first step of a new run, then a second one.
    click(&mut h, "Step Forward");
    wait(&mut h, "held", |a| a.engine.control.pause.load(Ordering::Relaxed) && time(a) > 0.0);
    assert!((time(h.state()) - 1e-4).abs() < 1e-12, "{}", time(h.state()));
    h.run_steps(3);
    shot(&mut h, "paused");
    click(&mut h, "Step Forward");
    wait(&mut h, "second step", |a| time(a) > 1.5e-4);
    assert!((time(h.state()) - 2e-4).abs() < 1e-12);
    h.run_steps(2);
    click(&mut h, "Continue");
    // Values follow while it runs, and the window answers.
    wait(&mut h, "progress", |a| a.diagrams[0].displays.get("long/d").is_some_and(|v| v[0] > 0.05));
    assert!(h.state().busy);
    h.run_steps(2);
    click(&mut h, "Pause");
    wait(&mut h, "pause", |a| a.engine.control.pause.load(Ordering::Relaxed));
    std::thread::sleep(Duration::from_millis(150));
    let t = time(h.state());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(time(h.state()), t);
    // Stopping keeps what has been computed.
    h.get_all_by_label("Stop").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    assert!(h.state().vars.iter().any(|v| v.name == "out"), "{}", text(&h));
}
#[test]
fn model_charts() {
    let mut h = start();
    console(&mut h, "new_system('lamp'); add_block('built-in/Constant','lamp/u'); add_block('built-in/Chart','lamp/Light','Chart','input u'); add_block('built-in/Display','lamp/d'); open_system('lamp');");
    let c = spot(&h, "Light", None);
    click_at(&mut h, c, 2);
    let to = h.get_by_label("Chart").rect().center();
    // Two states, their code, and transitions drawn from edge to edge.
    click_at(&mut h, to - egui::vec2(170.0, 40.0), 2);
    click_at(&mut h, to + egui::vec2(120.0, 40.0), 2);
    let chart = |h: &H| { let r = root(h); r.blocks[&r.find("Light").unwrap()].get("Chart").to_string() };
    assert_eq!(chart(&h).matches("state ").count(), 2, "{}", chart(&h));
    click(&mut h, "Data…");
    let f = h.get_by_label("Chart data");
    f.focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("input u\noutput y = 0".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    assert!(chart(&h).contains("output y = 0"), "{}", chart(&h));
    let state = |h: &H, n: &str| h.state().diagrams[0].chart_spot(n);
    for (n, t) in [("State1", "Off\nentry: y = 1;"), ("State2", "On\nentry: y = 2;")] {
        let p = state(&h, n).center();
        click_at(&mut h, p, 2);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Text(t.into()));
        h.run_steps(2);
        click(&mut h, "OK");
    }
    let (a, b) = (state(&h, "Off"), state(&h, "On"));
    drag(&mut h, a.right_center(), b.center());
    h.event(egui::Event::Text("after(3,sec)".into()));
    h.run_steps(2);
    shot(&mut h, "chart-edit");
    click(&mut h, "OK");
    assert!(chart(&h).contains("Off -> On after(3,sec)") && chart(&h).contains("-> Off"), "{}", chart(&h));
    click(&mut h, "Fit");
    click(&mut h, "Go to the diagram around this one");
    console(&mut h, "add_line('lamp',{'u/1','Light/1'},{'Light/1','d/1'}); set_param('lamp','StopTime','5');");
    h.get_all_by_label("Run").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert_eq!(h.state().diagrams[0].displays["lamp/d"], [2.0], "{}", h.state().diagrams[0].error);
    shot(&mut h, "chart-block");
    let c = spot(&h, "Light", None);
    click_at(&mut h, c, 2);
    // The state that is active stands out.
    assert_eq!(h.state().engine.control.values.lock().unwrap().1["lamp/Light"], ["On"]);
    shot(&mut h, "chart-active");
    click(&mut h, "As text");
    shot(&mut h, "chart-text");
}
#[test]
fn model_scopes_follow_the_run() {
    let mut h = start();
    console(&mut h, "new_system('live'); add_block('built-in/Clock','live/t'); add_block('built-in/Scope','live/s'); add_line('live','t/1','s/1'); set_param('live','Solver','ode4','FixedStep','1e-3','StopTime','2e3'); open_system('live');");
    // An empty window before the run; closed, it can be opened again while the simulation is held.
    let s = spot(&h, "s", None);
    click_at(&mut h, s, 2);
    idle(&mut h);
    assert_eq!(h.state().figs.len(), 1, "{}", text(&h));
    console(&mut h, "close all");
    assert!(h.state().figs.is_empty());
    click(&mut h, "Step Forward");
    wait(&mut h, "the first step", |a| a.engine.control.pause.load(Ordering::Relaxed) && a.engine.control.time.load(Ordering::Relaxed) > 0);
    click_at(&mut h, s, 2);
    wait(&mut h, "a scope", |a| !a.figs.is_empty());
    // How far the curve reaches.
    let last = |a: &App| a.figs.values().flat_map(|f| &f.fig.axes).flat_map(|x| &x.items).filter_map(|i| if let rustlab_core::plot::Kind::Line(l) = &i.kind { l.x.last().copied() } else { None }).fold(0.0, f64::max);
    let first = last(h.state());
    // The scope's window lies over the button here.
    h.get_by_label("Continue").click_accesskit();
    h.run_steps(2);
    wait(&mut h, "a longer curve", |a| a.busy && last(a) > first + 1.0);
    shot(&mut h, "scope-live");
    h.get_all_by_label("Stop").last().unwrap().click_accesskit();
    h.run_steps(2);
    idle(&mut h);
}
/// The generated program runs on its own: connect, watch its signals, change a parameter, stop.
#[test]
fn model_external_mode() {
    let _turn = FOLDER.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = start();
    let back = h.state().cwd.clone();
    let dir = std::env::temp_dir().join(format!("rl_ext_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    console(&mut h, &format!("cd('{}')", dir.display()));
    console(&mut h, "disp(['cc' num2str(mex('-setup'))])");
    if text(&h).contains("cc1") {
        return;
    }
    console(&mut h, "new_system('ex'); add_block('simulink/Sources/Constant', 'ex/c', 'Value', '2', 'Position', [40 40 70 70]); add_block('simulink/Continuous/Integrator', 'ex/x', 'Position', [120 40 150 70]); add_block('simulink/Sinks/Scope', 'ex/s', 'Position', [200 40 230 70]); add_line('ex', 'c/1', 'x/1'); add_line('ex', 'x/1', 's/1'); set_param('ex', 'Solver', 'ode4', 'FixedStep', '0.01', 'StopTime', 'inf', 'SimulationMode', 'external', 'ExtModePort', '45893'); open_system('ex');");
    // Drawing goes on while the program runs, so there is a limit instead of a fixed number of frames.
    let until = |h: &mut H, what: &str, ok: &dyn Fn(&H) -> bool| {
        let from = std::time::Instant::now();
        while !ok(h) {
            assert!(from.elapsed().as_secs() < 60, "{what}: {}", h.state().diagrams[0].error);
            std::thread::sleep(std::time::Duration::from_millis(20));
            h.run_steps(1);
        }
    };
    let link = |h: &H| h.state().diagrams[0].control.links.lock().unwrap().get("ex").copied();
    click(&mut h, "Connect");
    until(&mut h, "connect", &|h| link(h) == Some(false) && !h.state().busy);
    h.run_steps(3);
    shot(&mut h, "model-external-connected");
    h.get_all_by_label("Run").last().unwrap().click();
    until(&mut h, "run", &|h| link(h) == Some(true));
    let time = |h: &H| f64::from_bits(h.state().diagrams[0].control.time.load(std::sync::atomic::Ordering::Relaxed));
    until(&mut h, "time", &|h| time(h) > 0.5);
    shot(&mut h, "model-external");
    h.get_all_by_label("Stop").last().unwrap().click();
    until(&mut h, "stop", &|h| link(h) != Some(true) && !h.state().busy);
    if link(&h).is_some() {
        click(&mut h, "Disconnect");
        until(&mut h, "disconnect", &|h| link(h).is_none());
    }
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    console(&mut h, &format!("cd('{}')", back.display()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn model_c_code() {
    let _turn = FOLDER.lock().unwrap_or_else(|e| e.into_inner());
    let mut h = start();
    let back = h.state().cwd.clone();
    let dir = std::env::temp_dir().join(format!("rl_code_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    console(&mut h, &format!("cd('{}')", dir.display()));
    console(&mut h, LOOP);
    // A solver with a variable step cannot be used on a device; the window says so.
    click(&mut h, "Code");
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.contains("fixed-step"), "{}", h.state().diagrams[0].error);
    console(&mut h, "set_param('servo', 'Solver', 'ode4', 'FixedStep', '0.01', 'GenCodeOnly', 'on')");
    click(&mut h, "Code");
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    h.run_steps(3);
    let shown = |h: &H| h.get_by_label("Generated code").value().unwrap_or_default();
    assert!(shown(&h).contains("void servo_step(void)"), "{}", shown(&h));
    shot(&mut h, "model-code");
    click(&mut h, "servo.h");
    h.run_steps(2);
    assert!(shown(&h).contains("#ifndef"));
    // The same in Rust, chosen in the window itself.
    click(&mut h, "Rust");
    h.run_steps(2);
    idle(&mut h);
    h.run_steps(3);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    assert!(shown(&h).contains("pub fn step(&mut self)"), "{}", shown(&h));
    assert_eq!(h.state().diagrams[0].model.get("TargetLang"), Some("Rust"));
    shot(&mut h, "model-code-rust");
    click(&mut h, "Cargo.toml");
    h.run_steps(2);
    assert!(shown(&h).contains("edition = \"2021\""));
    console(&mut h, &format!("cd('{}')", back.display()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn model_links_and_files() {
    let mut h = start();
    let dir = std::env::temp_dir().join(format!("rl_links_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.display();
    console(&mut h, &format!("new_system('parts','Library'); add_block('built-in/SubSystem','parts/Twice'); save_system('parts','{d}/parts.slx'); new_system('uses'); add_block('parts/Twice','uses/tw'); add_block('built-in/Constant','uses/c'); add_line('uses','c/1','tw/1'); save_system('uses','{d}/uses.slx'); close_system('uses'); close_system('parts');"));
    assert!(h.state().diagrams.is_empty());
    h.state_mut().open_doc(&dir.join("uses.slx"));
    idle(&mut h);
    assert!(!h.state().diagrams.is_empty(), "{}", text(&h));
    idle(&mut h);
    assert_eq!(root(&h).blocks.len(), 2, "{}", text(&h));
    // What comes from the library can be looked at, not changed.
    let tw = root(&h).find("tw").unwrap();
    let p = spot(&h, "tw", None);
    click_at(&mut h, p, 2);
    assert_eq!(h.state().diagrams[0].at, [tw]);
    let p = spot(&h, "In1", None);
    click_at(&mut h, p, 1);
    let before = root(&h);
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(root(&h), before);
    assert!(h.state().diagrams[0].error.contains("Break the link"), "{}", h.state().diagrams[0].error);
    std::fs::remove_dir_all(&dir).unwrap();
}
#[test]
fn model_example_with_a_chart() {
    let mut h = start();
    h.state_mut().open_doc(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/heating.slx"));
    wait(&mut h, "the model", |a| !a.busy && !a.diagrams.is_empty());
    h.run_steps(3);
    h.get_all_by_label("Run").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    assert_eq!(h.state().figs.len(), 1);
    shot(&mut h, "heating");
    let c = spot(&h, "Controller", None);
    click_at(&mut h, c, 2);
    shot(&mut h, "heating-chart");
}

fn pin(h: &H, name: &str, right: bool, n: usize) -> egui::Pos2 {
    h.state().diagrams[0].pin_spot(name, right, n)
}
#[test]
fn model_physical_lines() {
    let mut h = start();
    console(&mut h, "new_system('c'); \
        b = {'DC Voltage Source','V',[60 60 100 100]; 'Resistor','R',[200 62 250 98]; 'Capacitor','C',[340 62 390 98]; 'Electrical Reference','G',[200 200 230 230]; \
        'Mass','M',[480 60 520 100]; 'PS-Simulink Converter','P',[480 160 510 180]; 'Voltage Sensor','U',[340 160 380 200]; 'PS Constant','K',[60 300 90 320]; 'Gain','A',[560 155 590 185]}; \
        for i = 1:size(b,1), add_block(b{i,1}, ['c/' b{i,2}], 'Position', b{i,3}); end, open_system('c')");
    assert_eq!(root(&h).blocks.len(), 9, "{}", text(&h));
    let join = |h: &mut H, a: (&str, bool, usize), b: (&str, bool, usize)| {
        let (p, q) = (pin(h, a.0, a.1, a.2), pin(h, b.0, b.1, b.2));
        drag(h, p, q);
    };
    // From any port to any other of its kind, in both directions.
    join(&mut h, ("V", true, 0), ("R", false, 0));
    join(&mut h, ("C", false, 0), ("R", true, 0));
    join(&mut h, ("G", false, 0), ("V", false, 0));
    assert_eq!(root(&h).wires.len(), 3, "{}", h.state().diagrams[0].error);
    // Two on the same point, and once more the same line.
    join(&mut h, ("G", false, 0), ("C", true, 0));
    join(&mut h, ("C", true, 0), ("G", false, 0));
    assert_eq!(root(&h).wires.len(), 4);
    // Other kinds are refused and say why.
    join(&mut h, ("C", true, 0), ("M", false, 0));
    assert_eq!(root(&h).wires.len(), 4);
    assert!(h.state().diagrams[0].error.contains("different kinds"), "{}", h.state().diagrams[0].error);
    shot(&mut h, "physical-refused");
    let (a, b) = (pin(&h, "C", true, 0), spot(&h, "A", Some((false, 0))));
    drag(&mut h, a, b);
    drag(&mut h, b, a);
    assert!(h.state().diagrams[0].error.contains("Simulink-PS Converter"), "{}", h.state().diagrams[0].error);
    assert_eq!((root(&h).wires.len(), root(&h).lines.len()), (4, 0));
    // Two outputs cannot be joined; an output let go over a block finds the port that fits.
    join(&mut h, ("K", true, 0), ("U", true, 0));
    assert_eq!(root(&h).wires.len(), 4);
    let (a, b) = (pin(&h, "U", true, 0), spot(&h, "P", None));
    drag(&mut h, a, b);
    assert_eq!(root(&h).wires.len(), 5, "{}", h.state().diagrams[0].error);
    // Signals of the converter go on as before.
    let (a, b) = (spot(&h, "P", Some((true, 0))), spot(&h, "A", Some((false, 0))));
    drag(&mut h, a, b);
    assert_eq!(root(&h).lines.len(), 1);
    shot(&mut h, "physical-lines");
    // A block let go over a line goes into it.
    let mid = pin(&h, "R", true, 0) + (pin(&h, "C", false, 0) - pin(&h, "R", true, 0)) / 2.0;
    h.get_all_by_label("Search blocks").next().unwrap().focus();
    h.run_steps(1);
    h.event(egui::Event::Text("induct".into()));
    h.run_steps(2);
    let from = h.get_all_by_label("Inductor").next().unwrap().rect().center();
    drag(&mut h, from, mid);
    let s = root(&h);
    let l = s.find("Inductor").expect("inductor");
    assert_eq!((s.wires.len(), s.wires.iter().filter(|w| w.a.0 == l || w.b.0 == l).count()), (6, 2));
    // Its dialog shows a value next to its unit.
    let p = spot(&h, "Inductor", None);
    click_at(&mut h, p, 2);
    shot(&mut h, "physical-form");
    click(&mut h, "Cancel");
    // A line is chosen and deleted, and comes back.
    let q = pin(&h, "V", true, 0) + (pin(&h, "R", false, 0) - pin(&h, "V", true, 0)) / 2.0;
    click_at(&mut h, q, 1);
    assert!(h.state().diagrams[0].joint.is_some());
    h.key_press(Key::Delete);
    h.run_steps(2);
    assert_eq!(root(&h).wires.len(), 5);
    chord(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(root(&h).wires.len(), 6);
    // A piece of a line is pulled, stays so in a file, and goes back with undo.
    drag(&mut h, q, q + egui::vec2(0.0, 40.0));
    let bends = root(&h).bends.clone();
    assert_eq!((bends.len(), root(&h).wires.len(), bends.values().next().map(|v| v.len())), (1, 6, Some(4)), "{bends:?}");
    shot(&mut h, "physical-pulled");
    let dir = std::env::temp_dir().join(format!("rl_wires_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for f in ["c.slx", "c.mdl"] {
        assert!(h.state_mut().write_model(0, dir.join(f)));
        let (m, _) = commands::read_file(&dir.join(f)).map_err(|e| e.msg).unwrap();
        let (v, r) = (bends.values().next().unwrap(), m.root.bends.values().next().unwrap());
        assert!(v == r || v.iter().eq(r.iter().rev()), "{f}: {v:?} {r:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
    chord(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(root(&h).bends.is_empty());
    // Copy, paste, group.
    chord(&mut h, Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Copy);
    h.run_steps(1);
    let t = h.output().platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None }).expect("copied");
    h.event(egui::Event::Paste(t));
    h.run_steps(2);
    assert_eq!((root(&h).blocks.len(), root(&h).wires.len(), root(&h).lines.len()), (20, 12, 2));
    chord(&mut h, Modifiers::COMMAND, Key::Z);
    let c = pin(&h, "R", false, 0) + egui::vec2(10.0, 0.0);
    click_at(&mut h, c, 1);
    chord(&mut h, Modifiers::COMMAND, Key::G);
    let s = root(&h);
    let sub = s.blocks.values().find(|b| b.sub.is_some()).expect("subsystem");
    assert_eq!((s.wires.len(), sub.conns()), (6, (1, 1)));
    shot(&mut h, "physical-group");
}
#[test]
fn model_charts_with_parallel_states() {
    let mut h = start();
    console(&mut h, "new_system('par'); add_block('built-in/Chart','par/c','Chart',sprintf('option initialize\\noutput y = 0\\nparallel\\nstate P @ 40 30 200 150\\n state P1 @ 20 40 80 30\\n end\\n state P2 @ 20 100 80 30\\n end\\n history H @ 150 60\\n -> P1\\n P1 -> P2 [y > 5]\\n P1 -> P2 after(2, sec)\\nend\\nstate Q @ 300 30 160 150\\n en: y = f(1);\\n state R @ 20 60 100 40\\n end\\n -> R\\nend\\nmatlab r = f(x) @ 40 220 160 60\\n | function r = f(x)\\n | r = 2*x;\\n | end\\nend\\ntable r = g(x) @ 230 220 160 80\\n | x > 0 : T F\\n | actions : 1 2\\n | 1 : r = 1;\\n | 2 : r = 2;\\nend\\nstate S @ 420 220 100 60\\n subchart\\n state S1 @ 40 40 100 50\\n end\\n -> S1\\nend\\n')); open_system('par');");
    let c = spot(&h, "c", None);
    click_at(&mut h, c, 2);
    let chart = |h: &H| { let r = root(h); r.blocks[&r.find("c").unwrap()].get("Chart").to_string() };
    let state = |h: &H, n: &str| h.state().diagrams[0].chart_spot(n);
    let open = |h: &H| rustlab_core::sim::chart::Chart::parse(&chart(h)).unwrap();
    // The order of parallel states and of transitions.
    let right = |h: &mut H, p: egui::Pos2| {
        h.hover_at(p);
        h.run_steps(30);
        for on in [true, false] {
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: on, modifiers: Modifiers::NONE });
        }
        h.run_steps(3);
    };
    let q = state(&h, "Q").left_bottom() + egui::vec2(30.0, -14.0);
    right(&mut h, q);
    shot(&mut h, "chart-parallel-menu");
    click(&mut h, "Run earlier");
    assert!(chart(&h).find("state Q") < chart(&h).find("state P"), "{}", chart(&h));
    // The middle of a transition can be moved, and its order changed.
    let m = h.state().diagrams[0].chart_middle(1);
    drag(&mut h, m, m + egui::vec2(40.0, 5.0));
    assert!(open(&h).trans.iter().filter(|t| t.pts.is_some()).count() == 1, "{}", chart(&h));
    let first = |h: &H| { let c = open(h); c.trans.iter().find(|t| t.from.is_some()).unwrap().label.clone() };
    assert_eq!(first(&h), "[y > 5]");
    let k = open(&h).trans.iter().position(|t| t.label == "[y > 5]").unwrap();
    let m = h.state().diagrams[0].chart_middle(k);
    right(&mut h, m);
    click(&mut h, "Try later");
    assert_eq!(first(&h), "after(2, sec)", "{}", chart(&h));
    // An arrow from the border of a state to a state inside it starts at the inside.
    let (a, b) = (state(&h, "Q"), state(&h, "Q.R"));
    drag(&mut h, a.right_center() + egui::vec2(-1.0, 20.0), b.center());
    h.event(egui::Event::Text("[y < 0]".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    let c = open(&h);
    assert!(c.trans.iter().enumerate().any(|(k, t)| t.label == "[y < 0]" && c.inner(k)), "{}", chart(&h));
    // A function edited as text, and one more added.
    let f = state(&h, "f").center();
    click_at(&mut h, f, 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("r = f(x)\nfunction r = f(x)\nr = 3*x;\nend".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    assert!(chart(&h).contains("| r = 3*x;"), "{}", chart(&h));
    click(&mut h, "Add Other");
    click(&mut h, "Add history junction");
    assert_eq!(chart(&h).matches("history ").count(), 2, "{}", chart(&h));
    let p = state(&h, "H1").center();
    click_at(&mut h, p, 1);
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert_eq!(chart(&h).matches("history ").count(), 1, "{}", chart(&h));
    // Inside the subchart.
    let s = state(&h, "S").center();
    click_at(&mut h, s, 2);
    shot(&mut h, "chart-subchart");
    let at = h.get_by_label("Chart").rect().center() + egui::vec2(0.0, 120.0);
    click_at(&mut h, at, 2);
    assert!(open(&h).states.iter().any(|x| x.name == "State1" && x.parent.is_some()), "{}", chart(&h));
    click(&mut h, "Go Up");
    // Run it: both sides are active.
    console(&mut h, "set_param('par','StopTime','1');");
    h.get_all_by_label("Run").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    let mut on = h.state().engine.control.values.lock().unwrap().1["par/c"].clone();
    on.sort();
    assert_eq!(on, ["P", "P.P1", "Q", "Q.R", "S", "S.S1"]);
    shot(&mut h, "chart-parallel");
}
#[test]
fn physical_turned_dark() {
    let mut h = start();
    h.ctx.set_theme(egui::Theme::Dark);
    console(&mut h, "new_system('c'); r = {'right','down','left','up'}; \
        for i = 1:4, add_block('Resistor', ['c/R' num2str(i)], 'Position', [80+110*i 60 130+110*i 96], 'Orientation', r{i}); add_block('Voltage Sensor', ['c/U' num2str(i)], 'Position', [80+110*i 160 120+110*i 200], 'Orientation', r{i}); add_line('c', ['R' num2str(i) '/RConn1'], ['U' num2str(i) '/LConn1']); end, open_system('c')");
    h.run_steps(3);
    shot(&mut h, "physical-turned");
    assert_eq!(root(&h).wires.len(), 4, "{}", text(&h));
}
#[test]
fn model_charts_with_blocks_inside() {
    let mut h = start();
    console(&mut h, "new_system('at'); add_block('built-in/Chart','at/c','Chart',sprintf('option initialize\\noutput y = 0\\nstate S @ 40 30 150 80\\nend\\nstate T @ 260 30 100 80\\nend\\n-> S\\n')); open_system('at');");
    let c = spot(&h, "c", None);
    click_at(&mut h, c, 2);
    let state = |h: &H, n: &str| h.state().diagrams[0].chart_spot(n);
    let right = |h: &mut H, p: egui::Pos2| {
        h.hover_at(p);
        h.run_steps(30);
        for on in [true, false] {
            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: on, modifiers: Modifiers::NONE });
        }
        h.run_steps(3);
    };
    let inner = |h: &H, n: &str| { let r = root(h); r.blocks[&r.find("c").unwrap()].sub.as_ref().and_then(|s| s.blocks.values().find(|b| b.name == n).cloned()) };
    let s = state(&h, "S").center();
    right(&mut h, s);
    click(&mut h, "Atomic");
    assert_eq!(inner(&h, "S").unwrap().kind, "Chart");
    // Its inside is a chart; closing it leads back to the one around it.
    click_at(&mut h, s, 2);
    let a = state(&h, "A").center();
    click_at(&mut h, a, 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text("Low\nentry: w = 7;".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    click(&mut h, "Data…");
    h.get_by_label("Chart data").focus();
    h.run_steps(2);
    h.event(egui::Event::Text("output w = 0".into()));
    h.run_steps(2);
    click(&mut h, "OK");
    let t = inner(&h, "S").unwrap().get("Chart").to_string();
    assert!(t.contains("state Low") && t.contains("output w = 0"), "{t}");
    click(&mut h, "Diagram c");
    let s = state(&h, "S").center();
    right(&mut h, s);
    click(&mut h, "Mapping…");
    h.get_by_label("Chart data").focus();
    h.run_steps(2);
    h.event(egui::Event::Text("w = y".into()));
    h.run_steps(2);
    shot(&mut h, "chart-atomic-map");
    click(&mut h, "OK");
    // A subsystem as a function.
    click(&mut h, "Add Other");
    click(&mut h, "Add Simulink function");
    assert_eq!(inner(&h, "f1").unwrap().sub.unwrap().blocks.len(), 2);
    let f = state(&h, "f1").center();
    click_at(&mut h, f, 2);
    assert!(h.query_by_label("Diagram f1").is_some());
    shot(&mut h, "chart-function-inside");
    click(&mut h, "Diagram c");
    let r = root(&h);
    let sub = r.blocks[&r.find("c").unwrap()].get("Chart").to_string();
    assert!(sub.contains("map w = y") && sub.contains("simulink y = f1(u)"), "{sub}");
    console(&mut h, "x = get_param('at/c/f1', 'Handle'); add_line('at/c/f1', 'u/1', 'y/1'); set_param('at','StopTime','1');");
    h.get_all_by_label("Run").last().unwrap().click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
    let s = state(&h, "S").center();
    click_at(&mut h, s, 2);
    shot(&mut h, "chart-atomic-live");
    let mut on = h.state().engine.control.values.lock().unwrap().1["at/c"].clone();
    on.sort();
    assert_eq!(on, ["S", "S.Low"]);
    // Held where a state is entered.
    click(&mut h, "Diagram c");
    console(&mut h, "add_transition('at/c','S','T','after(3,tick)'); set_param('at','StopTime','8','Solver','FixedStepDiscrete','FixedStep','1');");
    let t = state(&h, "T").center();
    right(&mut h, t);
    click(&mut h, "Break on entry");
    h.get_all_by_label("Run").last().unwrap().click();
    wait(&mut h, "a hold", |a| a.engine.control.pause.load(Ordering::Relaxed));
    let c = h.state().engine.control.clone();
    assert_eq!((c.halted.lock().unwrap().as_str(), f64::from_bits(c.time.load(Ordering::Relaxed))), ("The state T was entered.", 2.0));
    shot(&mut h, "chart-break");
    assert!(c.values.lock().unwrap().1["at/c"].contains(&"T".to_string()));
    h.get_by_label("Continue").click();
    h.run_steps(2);
    idle(&mut h);
    assert!(h.state().diagrams[0].error.is_empty(), "{}", h.state().diagrams[0].error);
}
#[test]
fn model_charts_as_tables() {
    let mut h = start();
    console(&mut h, "new_system('tab'); add_block('simulink/User-Defined Functions/State Transition Table', 'tab/s'); add_block('simulink/User-Defined Functions/Truth Table', 'tab/t', 'Position', [300 60 390 120]); open_system('tab');");
    shot(&mut h, "chart-table-blocks");
    let c = spot(&h, "s", None);
    click_at(&mut h, c, 2);
    let text_of = |h: &H, n: &str| { let r = root(h); r.blocks[&r.find(n).unwrap()].get("Chart").to_string() };
    let leave = |h: &mut H, cell: &str, t: &str, other: &str| {
        h.get_by_label(cell).focus();
        h.run_steps(2);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.event(egui::Event::Text(t.into()));
        h.run_steps(2);
        h.get_by_label(other).focus();
        h.run_steps(3);
    };
    leave(&mut h, "Condition 1 of Off", "u > 2", "Action 1 of Off");
    leave(&mut h, "Action 1 of Off", "y = 3;", "Condition 1 of Off");
    assert!(text_of(&h, "s").contains("Off -> On [u > 2]{y = 3;}"), "{}", text_of(&h, "s"));
    // What cannot be read is not taken.
    leave(&mut h, "Condition 1 of Off", "(u", "Action 1 of Off");
    leave(&mut h, "State On", "Up\nentry: y = 5;", "Action 1 of Off");
    assert!(text_of(&h, "s").contains("Off -> Up [u > 2]") && text_of(&h, "s").contains("entry: y = 5;"), "{}", text_of(&h, "s"));
    click(&mut h, "Add State");
    h.get_by_label("New way out of State1").click();
    h.run_steps(3);
    click(&mut h, "$PREV$");
    assert!(text_of(&h, "s").contains("State1 -> Up"), "{}", text_of(&h, "s"));
    shot(&mut h, "chart-state-table");
    click(&mut h, "As chart");
    assert!(h.query_by_label("Condition 1 of Off").is_none());
    click(&mut h, "Diagram tab");
    let c = spot(&h, "t", None);
    click_at(&mut h, c, 2);
    click(&mut h, "Add decision");
    click(&mut h, "Answer 3 of condition 1");
    click(&mut h, "Answer 3 of condition 1");
    leave(&mut h, "Action 2", "y = 8;", "Condition 1");
    let t = text_of(&h, "t");
    assert!(t.contains("u > 0 : T - F") && t.contains("actions : 1 2 1") && t.contains("2 : y = 8;"), "{t}");
    shot(&mut h, "chart-truth-table");
}
