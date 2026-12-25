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
        std::fs::create_dir_all(&d).expect("folder for pictures");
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

#[test]
fn folder_history() {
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
    click(&mut h, "Model Settings");
    shot(&mut h, "model-settings");
}

#[test]
fn example_models_open() {
    let mut h = start();
    for n in ["bouncing_ball", "pid_control"] {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../examples/{n}.mdl"));
        h.state_mut().open_doc(&p);
        idle(&mut h);
        h.run_steps(3);
        shot(&mut h, n);
        let d = &h.state().diagrams;
        assert_eq!((d.len(), d[0].model.name.as_str(), d[0].model.dirty), (1, n, false), "{}", text(&h));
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
