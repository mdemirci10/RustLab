//! Damaged programs must give errors, never panics or hangs.
mod common;
use rustlab_core::{lexer, parser};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[test]
fn damaged_source_never_panics() {
    let mut seeds: Vec<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/scripts")).unwrap().filter_map(|e| std::fs::read_to_string(e.unwrap().path()).ok()).collect();
    seeds.sort();
    let junk = ["(", ")", "[", "]", "{", "}", "'", "\"", "end", "@", "...", "%{", "=", ",", ";", "\n", "~", ".", ":", "é", "function "];
    let mut r = 12345u64;
    let mut next = |n: usize| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (r >> 33) as usize % n
    };
    for _ in 0..4000 {
        let c: Vec<char> = seeds[next(seeds.len())].chars().collect();
        let a = next(c.len());
        let mut s: String = c[a..(a + next(300)).min(c.len())].iter().collect();
        for _ in 0..next(4) {
            let at = (0..=next(s.len() + 1).min(s.len())).rev().find(|i| s.is_char_boundary(*i)).unwrap();
            s.insert_str(at, junk[next(junk.len())]);
        }
        let _ = lexer::lex(&s);
        let _ = parser::parse(&s);
    }
}
#[test]
fn odd_arguments_never_panic() {
    // Every function with every odd combination; only the outcome "no panic" matters.
    let skip = ["input", "keyboard", "pause", "exit", "quit", "system", "shell", "unix", "dos", "delete", "rmdir", "mkdir", "cd", "chdir", "copyfile", "movefile", "save", "saveas", "print", "exportgraphics", "diary", "fopen", "writematrix", "csvwrite", "dlmwrite", "edit", "open", "run", "source", "addpath", "rmpath", "uiwait", "waitfor"];
    let values = ["[]", "0", "-1", "2.5", "NaN", "Inf", "[1 2 3]", "[1 2;3 4]", "zeros(0,3)", "ones(2,2,2)", "'abc'", "''", "\"s\"", "{}", "{1,'a'}", "struct('a',1)", "@(x) x", "true", "int8(5)", "1+2i", "containers.Map()"];
    let names: Vec<&str> = common::Session::new().it.builtin_names().into_iter().filter(|n| !skip.contains(n)).collect();
    // Functions that write files get names like 'abc'; keep those out of the source tree.
    let dir = std::env::temp_dir().join(format!("rustlab-odd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    std::panic::set_hook(Box::new(|_| {}));
    const N: usize = 6;
    let now: Vec<Mutex<(String, Instant)>> = (0..N).map(|_| Mutex::new((String::new(), Instant::now()))).collect();
    let (bad, left) = (Mutex::new(vec![]), AtomicUsize::new(N));
    std::thread::scope(|sc| {
        for k in 0..N {
            let (names, now, bad, left, values) = (&names, &now, &bad, &left, &values);
            std::thread::Builder::new()
                .stack_size(256 << 20)
                .spawn_scoped(sc, move || {
                    for n in names.iter().skip(k).step_by(N) {
                        let mut calls: Vec<String> = values.iter().map(|v| format!("{n}({v});")).collect();
                        calls.push(format!("{n}();"));
                        for (i, a) in values.iter().enumerate() {
                            for b in values.iter().skip(i % 3).step_by(3) {
                                calls.push(format!("[a, b] = {n}({a}, {b});"));
                                calls.push(format!("{n}([1 2 3], {a}, {b});"));
                            }
                        }
                        let mut s = common::Session::new();
                        for c in calls {
                            *now[k].lock().unwrap() = (c.clone(), Instant::now());
                            let r = std::panic::catch_unwind(AssertUnwindSafe(|| s.try_run(&c)));
                            let m = match r {
                                Ok((_, Some(e))) if e.id == "RustLab:internal" => e.msg,
                                Ok(_) => continue,
                                Err(_) => "panic outside a built-in".into(),
                            };
                            bad.lock().unwrap().push(format!("{c}  {m}"));
                            break;
                        }
                    }
                    now[k].lock().unwrap().0.clear();
                    left.fetch_sub(1, Ordering::Relaxed);
                })
                .unwrap();
        }
        while left.load(Ordering::Relaxed) > 0 {
            std::thread::sleep(Duration::from_millis(50));
            for (k, n) in now.iter().enumerate() {
                let n = n.lock().unwrap();
                if n.1.elapsed() > Duration::from_secs(8) && !n.0.is_empty() {
                    eprintln!("thread {k} is stuck in {}\nother failures:\n{}", n.0, bad.lock().unwrap().join("\n"));
                    std::process::abort();
                }
            }
        }
    });
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let _ = std::panic::take_hook();
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{} calls panicked:\n{}", bad.len(), bad.join("\n"));
}
#[test]
fn damaged_data_files_never_panic() {
    let dir = std::env::temp_dir().join(format!("rustlab-damage-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |n: &str| dir.join(n).display().to_string();
    let mut s = common::Session::new();
    s.run(&format!(
        "a = magic(4); b = {{1, 'x', {{2}}}}; c = struct('p', {{1, 'q'}}); d = sparse([1 0; 2 3]); e = 1i; f = uint8(1:9); save('{}'); save('{}', '-v7.3');",
        path("old.mat"),
        path("ours.mat")
    ));
    let fixture = |n: &str| std::fs::read(format!("{}/tests/fixtures/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    s.run(&format!("x = uint8(magic(8)); m = jet(65); for f = {{'png', 'bmp', 'tif', 'gif', 'jpg'}}, imwrite(x, m, ['{}.' f{{1}}]); end, imwrite(cat(3, x, x, x), '{}');", path("p"), path("rgb.png")));
    let mut seeds = vec![std::fs::read(path("old.mat")).unwrap(), std::fs::read(path("ours.mat")).unwrap(), fixture("mat73.mat"), fixture("new.h5"), fixture("moving.gif"), fixture("palette.tif")];
    seeds.extend(["p.png", "p.bmp", "p.tif", "p.gif", "p.jpg", "rgb.png"].map(|n| std::fs::read(path(n)).unwrap()));
    let sets = ["single_chunk", "fixed", "paged", "tree", "grow", "grow2", "filled", "implicit", "compact", "bool", "complex", "texts", "ragged", "table", "committed", "many/item031"];
    let bad = path("bad.mat");
    let rounds: usize = std::env::var("DAMAGE_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(400);
    std::panic::set_hook(Box::new(|_| {}));
    let mut r = 99u64;
    let mut next = |n: usize| {
        r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (r >> 33) as usize % n
    };
    let mut failed = vec![];
    for (k, seed) in seeds.iter().enumerate() {
        for round in 0..rounds {
            let mut b = seed.clone();
            let mut at = vec![];
            for _ in 0..=next(3) {
                let p = next(b.len());
                b[p] = [0, 1, 255, 128, next(256) as u8][next(5)];
                at.push(p);
            }
            if next(8) == 0 {
                b.truncate(next(b.len()));
            }
            std::fs::write(&bad, &b).unwrap();
            let c = if k == 3 && round % 4 > 0 { format!("x = h5read('{bad}', '/{}'); h5info('{bad}');", sets[next(sets.len())]) } else if k > 3 { format!("[x, m, a] = imread('{bad}'); imfinfo('{bad}');") } else { format!("x = load('{bad}');") };
            let start = Instant::now();
            let e = std::panic::catch_unwind(AssertUnwindSafe(|| s.try_run(&c).1));
            match e {
                Ok(Some(e)) if e.id == "RustLab:internal" => failed.push(format!("file {k}, bytes {at:?}: {}", e.msg)),
                Err(_) => failed.push(format!("file {k}, bytes {at:?}: panic")),
                _ if start.elapsed() > Duration::from_secs(8) => failed.push(format!("file {k}, bytes {at:?}: {:?}", start.elapsed())),
                _ => {}
            }
        }
    }
    let _ = std::panic::take_hook();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
