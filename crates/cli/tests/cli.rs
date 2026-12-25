use std::io::Write;
use std::process::{Command, Output, Stdio};

fn lab(args: &[&str], stdin: &str) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rustlab")).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    c.wait_with_output().unwrap()
}
fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

#[test]
fn code_and_status() {
    let o = lab(&["-e", "disp(1+1)"], "");
    assert_eq!((out(&o).as_str(), o.status.code()), ("     2\n", Some(0)));
    let o = lab(&["-e", "disp(1), nope, disp(2)"], "");
    assert_eq!((out(&o).as_str(), o.status.code()), ("     1\n", Some(1)));
    assert!(String::from_utf8_lossy(&o.stderr).contains("Unrecognized function or variable 'nope'."));
    assert_eq!(lab(&["--bad"], "").status.code(), Some(2));
    assert_eq!(lab(&["no_such_file.m"], "").status.code(), Some(1));
    assert_eq!(lab(&["-e", "exit; disp(1)"], "").status.code(), Some(0));
}
#[test]
fn piped_program_and_input() {
    assert_eq!(out(&lab(&[], "x = 3;\nfor k=1:2\n disp(x*k)\nend\n")), "     3\n     6\n");
    let o = lab(&["-e", "n = input('n? '); s = input('s? ', 's'); fprintf('%d %s\\n', n * 2, s)"], "21\nhi there\n");
    assert_eq!(out(&o), "n? s? 42 hi there\n");
}
#[test]
fn script_beside_its_functions() {
    let d = std::env::temp_dir().join(format!("rustlab-cli-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("helper.m"), "function y = helper(x)\ny = x * 2;\n").unwrap();
    std::fs::write(d.join("main.m"), "disp(helper(4))\nplot(1:3)\nx = [1 2];\nx(7)\n").unwrap();
    let f = d.join("figs");
    let o = lab(&["--figures", f.to_str().unwrap(), d.join("main.m").to_str().unwrap()], "");
    assert_eq!(out(&o), "     8\n");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("Index must not exceed 2.") && e.contains("Error in main (line 4)"), "{e}");
    assert!(f.join("figure_1.svg").is_file());
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn bundled_examples_run() {
    for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples")).unwrap() {
        let p = e.unwrap().path();
        if p.extension().is_some_and(|x| x == "m") {
            let o = lab(&[p.to_str().unwrap()], "");
            assert!(o.status.success(), "{}: {}", p.display(), String::from_utf8_lossy(&o.stderr));
        }
    }
}
