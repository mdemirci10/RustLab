//! S-functions in C: their source becomes part of the program, together with the headers that
//! `mex` uses. The calls and their order are those of `cfun`.
use super::program::*;
use super::runtime::ctype;
use crate::builtins::mex::{id_of, GLUE, HEADERS};
use crate::sim::cfun::Compiled;
use crate::value::*;
use std::path::{Path, PathBuf};

/// One S-function: its source, and a file of its own that includes it.
pub struct Source {
    name: String,
    path: PathBuf,
    /// Functions that make its blocks.
    text: String,
}
/// Functions of simulink.c that every S-function has for itself.
const OWN: &[&str] = &[
    "ssSetNumInputPorts", "ssSetNumOutputPorts", "rlSetWidth", "rlSetMatrix", "rlSetDims", "rlDim", "ssSetNumSampleTimes", "ssIsContinuousTask", "ssSetNumDWork", "ssGetDataTypeName", "ssGetDataTypeSize", "ssGetDataTypeId",
    "ssRegisterDataType", "rlTypeOf", "ssSetCallSystemOutput", "ssCallSystemWithTid", "ssSetNumRunTimeParams", "ssSetRunTimeParamInfo", "ssUpdateDlgParamAsRunTimeParam", "ssRegDlgParamAsRunTimeParam", "ssRegAllTunableParamsAsRunTimeParams",
    "ssUpdateAllTunableParamsAsRunTimeParams", "ssWriteRTWParameters", "ssWriteRTWParamSettings", "ssWriteRTWWorkVect", "ssWriteRTWStr", "ssWriteRTWScalarParam", "ssWriteRTWStrParam", "rl_dynamic_dims", "rl_sf_offer", "rl_sf_call", "rl_sf_has",
    "rl_sf_new", "rl_sf_param", "rl_sf_free", "rl_sf_error", "rl_sf_get", "rl_sf_put", "rl_sf_data", "mexFunction",
];
/// What stands for RustLab in a program of its own.
const HOST: &str = r#"
/* ---- nothing but the program is here: no interpreter to call ---- */

static void say(void *it, const char *s, size_t n) { (void)it; fwrite(s, 1, n, stderr); }
static void warned(void *it, const char *id, const char *s) { (void)it; (void)id; fprintf(stderr, "Warning: %s\n", s); }
static int no_call(void *it, int nl, mxArray **pl, int nr, mxArray **pr, const char *name) {
    (void)it; (void)nl; (void)pl; (void)nr; (void)pr;
    snprintf(now->msg, sizeof now->msg, "The function '%s' cannot be called from generated code.", name);
    return 1;
}
static int no_eval(void *it, const char *s) { return no_call(it, 0, NULL, 0, NULL, s); }
static int no_get(void *it, const char *space, const char *name, mxArray **a) { (void)space; (void)a; return no_call(it, 0, NULL, 0, NULL, name); }
static int no_put(void *it, const char *space, const char *name, const mxArray *a) { (void)space; (void)a; return no_call(it, 0, NULL, 0, NULL, name); }
static mxArray *no_problem(void *it) { (void)it; return mxCreateString(now->msg); }
static int never(void *it) { (void)it; return 0; }
static Host alone = {NULL, say, warned, no_call, no_eval, no_get, no_put, no_problem, never};
int rl_open(const char *name) { return rl_begin(&alone, name) != NULL; }
void mexFunction(int nl, mxArray *pl[], int nr, const mxArray *pr[]) { (void)nl; (void)pl; (void)nr; (void)pr; }
"#;
/// The part of each S-function's file that is always the same; `NAME` is its name.
const CALLS: &str = r#"
#undef printf
#include <stdio.h>
int rl_open(const char *name);
void rl_end(void);
const char *rl_error(int k);

/* Run one method of a block; gives NULL, or what went wrong. */
const char *NAME_call(void *s, int what)
{
    static char text[4300];
    const char *e = "Out of memory.";
    int r;
    if (s == NULL || !rl_open("NAME")) return e;
    r = rl_sf_call((SimStruct *)s, what);
    e = r ? rl_error(1) : rl_sf_error((SimStruct *)s);
    if (e != NULL) {
        snprintf(text, sizeof text, "S-function 'NAME': %s", e);
        e = text;
    }
    rl_end();
    return e;
}
void *NAME_data(void *s, int what, int port) { return rl_sf_data((SimStruct *)s, what, port); }
double NAME_get(void *s, int what, int i) { return rl_sf_get((SimStruct *)s, what, i, 0); }
void NAME_put(void *s, int what, int i, double v) { rl_sf_put((SimStruct *)s, what, i, v); }
void NAME_free(void *s, int begun)
{
    if (s != NULL) {
        if (begun) NAME_call(s, 11);
        rl_sf_free((SimStruct *)s);
    }
}
static void NAME_offer(SimStruct *S, int what, int port, int nd, int d0, int d1, int type, int cplx)
{
    int d[2];
    d[0] = d0;
    d[1] = d1;
    if (rl_open("NAME")) {
        rl_sf_offer(S, what, port, d, nd, type, cplx);
        rl_end();
    }
}
"#;
fn text(s: &str) -> String {
    let mut o = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' | b'\\' => o += &format!("\\{}", b as char),
            32..=126 if b != b'?' => o.push(b as char),
            b => o += &format!("\\{b:03o}"),
        }
    }
    o + "\""
}
/// C statements that make the value `v` in the variable `a`.
fn value(v: &Value, a: &str, depth: usize) -> R<String> {
    let mut o = String::new();
    let dims = |d: &[usize]| d.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", ");
    match v {
        Value::Num(t) if t.class == Class::Char && t.dims.len() == 2 && t.dims[0] == 1 => o += &format!("{a} = mxCreateString({});\n", text(&t.text())),
        Value::Str(_) => return err("a string cannot be a parameter of an S-function in generated code. Use a character vector."),
        Value::Num(t) if t.class != Class::Char => {
            let c = if t.class == Class::Logical { "mxLogical" } else { ctype(t.class) };
            o += &format!("{{\nstatic const mwSize d[] = {{{}}};\n{a} = mxCreateNumericArray({}, d, (mxClassID){}, {});\n", dims(&t.dims), t.dims.len(), id_of(t.class), if t.im.is_some() { "mxCOMPLEX" } else { "mxREAL" });
            for (im, v) in [(false, Some(&t.re)), (true, t.im.as_ref())] {
                if let Some(v) = v.filter(|v| !v.is_empty()) {
                    o += &format!("{{\nstatic const {c} v[] = {{{}}};\nmemcpy({}({a}), v, sizeof v);\n}}\n", wrapped(&v.iter().map(|v| if matches!(t.class, Class::Double | Class::Single) { num(*v) } else { format!("{v:.0}") }).collect::<Vec<_>>()), if im { "mxGetImagData" } else { "mxGetData" });
                }
            }
            o += "}\n";
        }
        Value::Cell(c) if depth < 8 => {
            o += &format!("{{\nstatic const mwSize d[] = {{{}}};\nmxArray *e{depth};\n{a} = mxCreateCellArray({}, d);\n", dims(&c.dims), c.dims.len());
            for (k, v) in c.data.iter().enumerate() {
                o += &value(v, &format!("e{depth}"), depth + 1)?;
                o += &format!("mxSetCell({a}, {k}, e{depth});\n");
            }
            o += "}\n";
        }
        Value::Struct(s) if s.cls.is_none() && depth < 8 => {
            let names: Vec<String> = s.keys.iter().map(|k| text(k)).collect();
            o += &format!("{{\nstatic const mwSize d[] = {{{}}};\nstatic const char *f[] = {{{}}};\nmxArray *e{depth};\n{a} = mxCreateStructArray({}, d, {}, f);\n", dims(&s.elems.dims), if names.is_empty() { "NULL".into() } else { names.join(", ") }, s.elems.dims.len(), names.len());
            for (j, x) in s.elems.data.iter().enumerate() {
                for (k, v) in x.iter().enumerate() {
                    o += &value(v, &format!("e{depth}"), depth + 1)?;
                    o += &format!("mxSetFieldByNumber({a}, {j}, {k}, e{depth});\n");
                }
            }
            o += "}\n";
        }
        v => return err(format!("a parameter of the class '{}' cannot be handed to an S-function in generated code.", v.class_name())),
    }
    Ok(o)
}
/// Files of the program that come from S-functions, and those of them that are compiled.
pub fn files(v: &[Source], m: &str) -> R<(Vec<(String, String)>, Vec<String>)> {
    if v.is_empty() {
        return Ok((vec![], vec![]));
    }
    let mut o: Vec<(String, String)> = HEADERS.iter().filter(|(n, _)| !n.ends_with(".hpp")).map(|(n, t)| (n.to_string(), t.to_string())).collect();
    let mut list = vec![format!("{m}_mex.c")];
    o.push((list[0].clone(), format!("{GLUE}{HOST}")));
    for q in v {
        let own = |p: &Path| std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).map_err(|e| MError::new("RTW:buildProcess:sfcnSource", format!("Cannot read '{}': {e}", p.display())));
        let source = own(&q.path)?;
        // Headers of its own that lie beside it.
        let mut todo = vec![source.clone()];
        while let Some(t) = todo.pop() {
            for l in t.lines() {
                let Some(f) = l.trim().strip_prefix('#').and_then(|l| l.trim().strip_prefix("include")).and_then(|l| l.trim().strip_prefix('"')).and_then(|l| l.split('"').next()) else { continue };
                let p = q.path.with_file_name(f);
                if f.contains(['/', '\\']) || o.iter().any(|x| x.0 == f) || !p.is_file() {
                    continue;
                }
                let t = own(&p)?;
                o.push((f.into(), t.clone()));
                todo.push(t);
            }
        }
        let file = format!("{}.c", q.name);
        let renamed: String = OWN.iter().map(|n| format!("#define {n} {}_{n}\n", q.name)).collect();
        let wrap = format!("{m}_{}.c", q.name);
        if o.iter().any(|x| x.0 == file) || file == format!("{m}.c") {
            return err_id("RTW:buildProcess:sfcnSource", format!("The S-function '{}' cannot have the name of another file of the program.", q.name));
        }
        o.push((wrap.clone(), format!("/* The S-function '{0}' and the blocks that use it */\n#include \"tmwtypes.h\"\n{renamed}#include \"{file}\"\n{1}\n{2}", q.name, CALLS.replace("NAME", &q.name), pretty(&q.text))));
        o.push((file, source));
        list.push(wrap);
    }
    Ok((o, list))
}

impl Gen<'_> {
    pub fn sfunction(&mut self, i: usize, k: &Compiled) -> R<Code> {
        let s = self.s;
        let nd = &s.nodes[i];
        let sf = k.file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let source = k.file.with_extension("c");
        let source = if source.is_file() { Some(source) } else { self.it.find_file(&format!("{sf}.c")).filter(|p| p.is_file()) };
        let Some(source) = source else { return self.fail(i, &format!("the source '{sf}.c' of the S-function was not found beside the MEX-file or on the path, so it cannot become part of the program.")) };
        if k.calls {
            return self.fail(i, "S-functions that call subsystems are not supported in generated code.");
        }
        if k.tasks.iter().any(|t| t.0 == -2.0) {
            return self.fail(i, "a variable sample time needs a variable-step solver.");
        }
        let (m, name) = (self.m.clone(), self.name[i].clone());
        let new = format!("{m}_{name}_new");
        // How the block is made: the same questions and answers as in the simulation.
        let mut t = format!("/* {} */\nvoid *{new}(const char **error)\n{{\nstatic const char path[] = {};\nSimStruct *S = rl_sf_new(path, {});\n*error = NULL;\nif (S == NULL || !rl_open(\"{sf}\")) {{\n*error = \"Out of memory.\";\nreturn S;\n}}\n", quiet(&nd.path), text(&nd.path), k.params.len());
        if !k.params.is_empty() {
            t += "{\nmxArray *a;\n";
            for (j, v) in k.params.iter().enumerate() {
                t += &value(v, "a", 0).or_else(|e| self.fail(i, &e.msg))?;
                t += &format!("rl_sf_param(S, {j}, a);\n");
            }
            t += "}\n";
        }
        t += "rl_end();\n";
        let call = |w: u8| format!("if (*error == NULL) {{\n*error = {sf}_call(S, {w});\n}}\n");
        (0..3).for_each(|w| t += &call(w));
        t += "if (*error != NULL) {\nreturn S;\n}\n";
        for (what, port, d, class, complex) in &k.offers {
            if d.len() > 2 {
                return self.fail(i, "signals of S-functions with more than two dimensions are not supported in generated code.");
            }
            t += &format!("{sf}_offer(S, {what}, {port}, {}, {}, {}, {class}, {});\n", d.len(), d.first().unwrap_or(&1), d.get(1).unwrap_or(&1), *complex as u8);
        }
        t += &format!("{}return S;\n}}\n\n", call(3));
        match self.sfuns.iter_mut().find(|q| q.name == sf) {
            Some(q) => q.text += &t,
            None => self.sfuns.push(Source { name: sf.clone(), path: source, text: t }),
        }
        // The calls in each step.
        let (at, begun, anew) = (format!("{m}_{name}_sfun"), format!("{m}_{name}_begun"), format!("{m}_{name}_anew"));
        let api = format!("/* The S-function '{sf}' */\nconst char *{sf}_call(void *s, int what);\nvoid *{sf}_data(void *s, int what, int port);\ndouble {sf}_get(void *s, int what, int i);\nvoid {sf}_put(void *s, int what, int i, double v);\nvoid {sf}_free(void *s, int begun);\n");
        if !self.outer.contains(&api) {
            self.outer.push(api);
        }
        self.outer.push(format!("/* The block '{}' */\nvoid *{new}(const char **error);\nstatic void *{at};\nstatic boolean_T {begun}, {anew};\n", quiet(&nd.path)));
        self.start.push(format!("{{\nconst char *error = NULL;\n{sf}_free({at}, {begun});\n{begun} = 0;\n{at} = {new}(&error);\nif (error != NULL) {{\nrt_fail(error);\n}}\n}}\n"));
        self.end.push(format!("{sf}_free({at}, {begun});\n{at} = NULL;\n{begun} = 0;\n"));
        // Whether each of its sample times is due.
        let time = self.t();
        let one = k.tasks.len() == 1;
        let hits: Vec<String> = k.tasks.iter().map(|(ts, off)| match *ts {
            0.0 if *off == 0.0 => "1".to_string(),
            0.0 => "major".into(),
            _ if one => if *ts == -1.0 { "1".into() } else { "major".into() },
            t if t.is_infinite() => "major".into(),
            t => {
                format!("(major != 0 && rt_due({time}, {}, {}))", num(t), num(*off))
            }
        }).collect();
        let nx = k.nx;
        let x = if nx > 0 { self.states(i).at("i") } else { String::new() };
        let mut enter = String::new();
        for (j, h) in hits.iter().enumerate() {
            enter += &format!("{sf}_put({at}, 2, {j}, {h});\n");
        }
        enter += &format!("{sf}_put({at}, 0, 0, {time});\n{sf}_put({at}, 1, 0, major);\n");
        if nx > 0 {
            enter += &format!("{{\nreal_T *x = (real_T *){sf}_data({at}, 0, 0);\n{}}}\n", for_each(nx, &format!("x[i] = {x};\n")));
        }
        for (j, t) in k.seen.iter().enumerate() {
            let (w, twice) = k.width(j);
            let wide = t.numel() == 1 && w > 1;
            let c = ctype(t.class);
            let u = |g: &Self, im: bool| g.raw(nd.ins[j], &if im { if t.numel() == 1 { "1".into() } else { format!("i + {}", t.numel()) } } else if wide { "0".into() } else { "i".to_string() });
            let body = if twice {
                format!("u[2 * i] = ({c})({});\nu[2 * i + 1] = ({c})({});\n", u(self, false), if t.complex { u(self, true) } else { "0".into() })
            } else {
                format!("u[i] = ({c})({});\n", u(self, false))
            };
            enter += &format!("{{\n{c} *u = ({c} *){sf}_data({at}, 3, {j});\n{}}}\n", for_each(w, &body));
        }
        self.fns.push(format!("/* Hand time, states and inputs to '{}' */\nstatic void {m}_{name}_enter(int_T major)\n{{\n{}{enter}}}\n", quiet(&nd.path), if enter.contains("major") { "" } else { "(void)major;\n" }));
        let check = |w: u8| format!("rt_check({sf}_call({at}, {w}));\n");
        let copy = |to_model: bool| if nx == 0 { String::new() } else if to_model { format!("{{\nconst real_T *x = (const real_T *){sf}_data({at}, 0, 0);\n{}}}\n", for_each(nx, &format!("{x} = x[i];\n"))) } else { String::new() };
        let span = self.rate(i).map(|k| s.rates[k].0);
        let mut b = format!("if (!{begun} || {anew}) {{\n{m}_{name}_enter(major);\n");
        if nx > 0 {
            b += &format!("memset({sf}_data({at}, 0, 0), 0, {nx} * sizeof(real_T));\n");
        }
        b += &format!("{sf}_put({at}, 6, 0, !{begun});\nif (!{begun}) {{\n{sf}_put({at}, 3, 0, {time});\n{sf}_put({at}, 4, 0, {});\n{sf}_put({at}, 5, 0, {});\n", if self.tf.is_finite() { format!("{}_STOP", m.to_uppercase()) } else { num(self.tf) }, num(k.step.map_or(0.0, |h| if h > 0.0 { h } else { span.unwrap_or(0.0) })));
        if k.tasks[0].0 == -1.0 {
            b += &format!("{sf}_put({at}, 7, 0, {});\n", num(span.unwrap_or(0.0)));
        }
        b += &format!("{}}}\n{}{}{sf}_put({at}, 6, 0, 0.0);\n{begun} = 1;\n{anew} = 0;\n}}\n{m}_{name}_enter(major);\n", check(4), check(5), copy(true));
        let stop = format!("if ({sf}_get({at}, 9, 0) != 0.0) {{\n{m}_M.stop = 1;\n}}\n");
        let mut run = format!("{}{stop}", check(6));
        if nx > 0 {
            run += &format!("if (major != 0) {{\n{}}}\n", copy(true));
        }
        let no = k.out_types.len();
        for (j, (class, n, complex)) in k.out_types.iter().enumerate() {
            let c = ctype(*class);
            let path = if no > 1 { format!(".{}", members(s.ty[i].bus.as_ref().unwrap())[j]) } else { String::new() };
            let to = Named { name: format!("{}{path}", self.at[i]), n: n * (1 + *complex as usize) };
            let body = if *complex { format!("{} = y[2 * i];\n{} = y[2 * i + 1];\n", to.at("i"), to.at(&if *n == 1 { "1".into() } else { format!("i + {n}") })) } else { format!("{} = y[i];\n", to.at("i")) };
            run += &format!("{{\nconst {c} *y = (const {c} *){sf}_data({at}, 4, {j});\n{}}}\n", for_each(*n, &body));
        }
        let due = if hits.iter().any(|h| h == "1") { String::new() } else { hits.join(" || ") };
        b += &if due.is_empty() { run } else { format!("if ({due}) {{\n{run}}}\n") };
        self.fns.push(format!("/* Outputs of '{}' */\nstatic void {m}_{name}_outputs(int_T major)\n{{\n{b}}}\n", quiet(&nd.path)));
        let mut c = Code { reset: format!("{anew} = 1;\n"), major: format!("{m}_{name}_outputs(1);\n"), minor: Some(format!("{m}_{name}_outputs(0);\n")), ..Default::default() };
        if k.updates {
            let run = format!("{m}_{name}_enter(1);\n{}{stop}", check(7));
            c.update = if due.is_empty() { run } else { format!("if ({}) {{\n{run}}}\n", due.replace("major != 0 && ", "").replace("major", "1")) };
        }
        if nx > 0 {
            let dx = self.slopes(i).at("i");
            c.deriv = format!("{m}_{name}_enter(0);\nmemset({sf}_data({at}, 1, 0), 0, {nx} * sizeof(real_T));\n{}{{\nconst real_T *d = (const real_T *){sf}_data({at}, 1, 0);\n{}}}\n", check(8), for_each(nx, &format!("{dx} = d[i];\n")));
        }
        Ok(c)
    }
}
/// A loop even if there is only one element.
fn for_each(n: usize, b: &str) -> String {
    if n == 1 { b.replace("[2 * i + 1]", "[1]").replace("[2 * i]", "[0]").replace("[i]", "[0]") } else { looped(n, "i", b) }
}
