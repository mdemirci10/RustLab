//! Exact command-window output.
mod common;
use common::{error, run, Session};

#[track_caller]
fn shows(src: &str, want: &str) {
    assert_eq!(run(src), want, "\n{src}");
}

#[test]
fn numbers() {
    shows("x = 5", "\nx =\n\n     5\n\n");
    shows("-0.5", "\nans =\n\n   -0.5000\n\n");
    shows("x = 12.5", "\nx =\n\n   12.5000\n\n");
    shows("1000", "\nans =\n\n        1000\n\n");
    shows("12345.678", "\nans =\n\n   1.2346e+04\n\n");
    shows("[1.5 NaN Inf]", "\nans =\n\n    1.5000       NaN       Inf\n\n");
    shows("[1 -2;3 4]", "\nans =\n\n     1    -2\n     3     4\n\n");
    shows("[1000.5 1]", "\nans =\n\n   1.0e+03 *\n\n    1.0005    0.0010\n\n");
    shows("[]", "\nans =\n\n     []\n\n");
    shows("zeros(0,3)", "\nans =\n\n  0×3 empty double matrix\n\n");
    shows("3+4i", "\nans =\n\n   3.0000 + 4.0000i\n\n");
    shows("int8([1 -20])", "\nans =\n\n  1×2 int8 row vector\n\n     1   -20\n\n");
    shows("true", "\nans =\n\n  logical\n\n   1\n\n");
    shows("single(1.5)", "\nans =\n\n  single\n\n    1.5000\n\n");
    shows("ones(1,2,2)", "\nans(:,:,1) =\n\n     1     1\n\n\nans(:,:,2) =\n\n     1     1\n\n");
}
#[test]
fn formats() {
    shows("format long\npi", "\nans =\n\n   3.141592653589793\n\n");
    shows("format compact\nx = 1", "x =\n     1\n");
    shows("format long g\n0.1", "\nans =\n\n                       0.1\n\n");
    assert_eq!(run("format rat\n0.75").split_whitespace().last(), Some("3/4"));
}
#[test]
fn other_types() {
    shows("'abc'", "\nans =\n\n    'abc'\n\n");
    shows("\"abc\"", "\nans =\n\n    \"abc\"\n\n");
    shows("['ab';'cd']", "\nans =\n\n  2×2 char array\n\n    'ab'\n    'cd'\n\n");
    shows("{1,'a';[1 2],{}}", "\nans =\n\n  2×2 cell array\n\n    {[  1]}    {'a'     }\n    {[1 2]}    {0×0 cell}\n\n");
    shows("s.a = 1; s.bc = 'x'; s", "\ns =\n\n  struct with fields:\n\n     a: 1\n    bc: 'x'\n\n");
    shows("f = @(x) x+1", "\nf =\n\n  function_handle with value:\n\n    @(x)x+1\n\n");
    shows("sprintf('a\\nb')", "\nans =\n\n    'a↵b'\n\n");
}
#[test]
fn disp_and_statements() {
    shows("disp([1 2]), disp('x'), disp(0.1)", "     1     2\n\nx\n    0.1000\n\n".replace("\n\n", "\n").as_str());
    shows("a = 1; b = 2, c = {1,2}; c{:}", "\nb =\n\n     2\n\n\nans =\n\n     1\n\n\nans =\n\n     2\n\n");
    // Extra outputs a function could return are not shown.
    shows("max([1 5 2])", "\nans =\n\n     5\n\n");
    shows("[m, i] = max([1 5 2])", "\nm =\n\n     5\n\n\ni =\n\n     2\n\n");
    shows("inv([1 2;2 4]);", "Warning: Matrix is singular to working precision.\n");
}
#[test]
fn state_after_an_error() {
    let mut s = Session::new();
    s.run("x = 1;");
    let (_, e) = s.try_run("x = 2; y = [1 2] * [3 4]; x = 3;");
    assert!(e.is_some());
    assert_eq!(s.run("disp(x)"), "     2\n");
    // A failed indexed assignment leaves the variable alone.
    s.try_run("x(0) = 5;");
    assert_eq!(s.run("disp(x)"), "     2\n");
}
#[test]
fn incomplete_input_is_recognised() {
    for src in ["for k = 1:3", "x = [1 2", "if true\n x = 1;", "c = {1, ..."] {
        assert_eq!(error(src).id, "MATLAB:m_incomplete", "{src}");
    }
    for src in ["x = )", "end", "1 +* 2", "x = 'abc"] {
        let e = error(src);
        assert_ne!(e.id, "MATLAB:m_incomplete", "{src}: {}", e.msg);
    }
}
#[test]
fn functions_typed_at_the_prompt_need_end() {
    let mut s = Session::new();
    assert_eq!(s.it.prompt("function r = f(x)\nr = x + 1;\n").unwrap_err().id, "MATLAB:m_incomplete");
    s.it.prompt("function r = f(x)\nr = x + 1;\nend\n").unwrap();
    assert_eq!(s.run("disp(f(1))"), "     2\n");
}
#[test]
fn unsupported_features_say_so() {
    let e = error("classdef A\nend");
    assert!(e.msg.contains("not supported"), "{}", e.msg);
}
