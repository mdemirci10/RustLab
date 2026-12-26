//! Runs every script in tests/scripts; the scripts check themselves with assert.
mod common;
use std::path::Path;

fn script(name: &str) {
    // Some of them change the folder of the whole process, so they run while no other does.
    static FOLDER: std::sync::RwLock<()> = std::sync::RwLock::new(());
    let alone = ["t_files.m", "t_slx.m", "t_codegen.m", "t_accel.m", "t_external.m", "t_models.m"].contains(&name);
    let _alone = alone.then(|| FOLDER.write().unwrap_or_else(|e| e.into_inner()));
    let _shared = (!alone).then(|| FOLDER.read().unwrap_or_else(|e| e.into_inner()));
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scripts").join(name);
    let name = name.to_string();
    // Recursion tests need the same large stack the programs use.
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(move || {
            let mut s = common::Session::new();
            s.it.path.push(p.parent().unwrap().join("classes"));
            let r = s.it.run_script(&p);
            if alone {
                std::env::set_current_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
            }
            if let Err(e) = r {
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
scripts!(symbolic, symcond);
scripts!(images, matfiles);
scripts!(control, signal, stats, optim, imaging);
scripts!(slx, blocks, types, addons, physics, physics_parts, physics_three, physics_solver, physics_fluids, physics_drive, physics_bodies, physics_lines);
scripts!(charts, charts2, charts3, charts4, vision, excel, objects);
scripts!(control2, signal2, learn, optim2, comm2, deep);
scripts!(ui, mex, sfun, codegen, accel, external);
scripts!(aero, radar);
