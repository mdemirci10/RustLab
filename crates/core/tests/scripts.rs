//! Runs every script in tests/scripts; the scripts check themselves with assert.
mod common;
use std::path::Path;

fn script(name: &str) {
    // These change the folder of the whole process, so one at a time.
    static FOLDER: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ["t_files.m", "t_slx.m"].contains(&name).then(|| FOLDER.lock().unwrap_or_else(|e| e.into_inner()));
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts").join(name);
    let name = name.to_string();
    // Recursion tests need the same large stack the programs use.
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || {
            let mut s = common::Session::new();
            s.it.path.push(p.parent().unwrap().join("classes"));
            if let Err(e) = s.it.run_script(&p) {
                panic!("{name}: {}", e.report());
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
macro_rules! scripts { ($($n:ident),+) => { $( #[test] fn $n() { script(concat!("t_", stringify!($n), ".m")); } )+ }; }
scripts!(language, matrices, text, containers, numeric, errors, files, models);
scripts!(classes, sparse, tables, dates);
scripts!(symbolic);
scripts!(images, matfiles);
scripts!(control, signal, stats, optim, imaging);
scripts!(slx, blocks, types, addons, physics);
scripts!(charts);
scripts!(ui, mex);
