//! C and Rust code from block diagrams and functions: `rtwbuild`, `slbuild` and `codegen`.
//!
//! `program` lays out a model's program, `ops`, `blocks` and `more` write the code of single
//! blocks, `matlab` translates functions, `chart` state charts, and `runtime` holds the
//! small helpers the code uses. The result is plain C99 and needs only the C library; `rust`
//! turns it into a Rust package if that is asked for.
pub(super) mod accel;
mod blocks;
mod clang;
pub(super) mod external;
pub(super) mod matlab;
mod more;
mod ops;
pub(super) mod program;
mod rates;
pub(super) mod runtime;
mod object;
mod sfun;
mod rust;

use self::program::*;
use super::commands;
use super::engine::{self, Node, Op, Sim};
use super::kernel::Ty;
use super::Model;
use crate::builtins::{def, one, Table};
use crate::interp::Interp;
use crate::value::*;
use std::path::{Path, PathBuf};

/// What was made.
pub struct Built {
    pub model: String,
    pub folder: PathBuf,
    pub files: Vec<String>,
    /// The finished program, if it was built.
    pub program: Option<PathBuf>,
    /// Why it was not, though it was asked for.
    pub note: String,
}
fn write(folder: &Path, files: &[(String, String)]) -> R<()> {
    let io = |e: std::io::Error| MError::new("RTW:buildProcess:fileError", format!("Unable to write to '{}': {e}", folder.display()));
    files.iter().try_for_each(|(n, s)| {
        let to = folder.join(n);
        std::fs::create_dir_all(to.parent().unwrap()).and_then(|_| std::fs::write(to, s)).map_err(io)
    })
}
/// What programs of external mode need besides on Windows; visual C++ reads it from the source.
const SOCKETS: &[&str] = if cfg!(windows) { &["-lws2_32"] } else { &[] };
/// Compile C files into a program.
fn compile(folder: &Path, files: &[String], to: &str) -> R<PathBuf> {
    let (cc, ms) = crate::builtins::mex::c_compiler()?;
    let out = folder.join(format!("{to}{}", std::env::consts::EXE_SUFFIX));
    let mut c = std::process::Command::new(&cc);
    c.current_dir(folder);
    if ms {
        c.args(["/nologo", "/O2"]).args(files).arg(format!("/Fe{}", out.display()));
    } else {
        // Joined multiplications and additions would round differently from the simulation.
        c.args(["-std=c99", "-O2", "-ffp-contract=off"]).args(files).arg("-o").arg(&out).arg("-lm").args(SOCKETS);
    }
    crate::builtins::mex::quiet(&mut c);
    let o = c.output().map_err(|e| MError::new("RTW:makertw:compile", format!("Unable to run '{cc}': {e}")))?;
    if !o.status.success() {
        let said = String::from_utf8_lossy(if ms { &o.stdout } else { &o.stderr }).trim().to_string();
        return err_id("RTW:makertw:compile", format!("The generated code could not be compiled.\n{said}"));
    }
    Ok(out)
}
/// A tool of Rust, from the path or from where it installs itself.
fn rust_tool(n: &str) -> Option<PathBuf> {
    let file = format!("{n}{}", std::env::consts::EXE_SUFFIX);
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?).join(".cargo")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(home.map(|h| h.join("bin"))).map(|d| d.join(&file)).find(|f| f.is_file())
}
/// Lay out the files of a package with rustfmt, if it is there.
fn format_rust(folder: &Path, files: &[String]) {
    if let Some(t) = rust_tool("rustfmt") {
        let mut c = std::process::Command::new(t);
        c.current_dir(folder).args(["--edition", "2021", "--quiet"]).args(files.iter().filter(|f| f.ends_with(".rs")));
        crate::builtins::mex::quiet(&mut c);
        // Without it the files stay as they were written.
        let _ = c.output();
    }
}
/// Build a Rust package with cargo, or with the compiler alone.
fn compile_rust(folder: &Path, name: &str) -> R<PathBuf> {
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let run = |tool: &Path, args: &[&str]| -> R<()> {
        let mut c = std::process::Command::new(tool);
        c.current_dir(folder).args(args);
        crate::builtins::mex::quiet(&mut c);
        let o = c.output().map_err(|e| MError::new("RTW:makertw:compile", format!("Unable to run '{}': {e}", tool.display())))?;
        if !o.status.success() {
            return err_id("RTW:makertw:compile", format!("The generated code could not be compiled.\n{}", String::from_utf8_lossy(&o.stderr).trim()));
        }
        Ok(())
    };
    if let Some(cargo) = rust_tool("cargo") {
        run(&cargo, &["build", "--release", "--offline", "--quiet", "--target-dir", "target"])?;
        return Ok(folder.join("target").join("release").join(exe));
    }
    let Some(rustc) = rust_tool("rustc") else { return err_id("RTW:makertw:NoCompiler", "No Rust compiler was found. Install Rust from rustup.rs, then run 'cargo build --release' in the folder.") };
    run(&rustc, &["--edition", "2021", "-O", "--crate-type", "lib", "--crate-name", name, "src/lib.rs"])?;
    run(&rustc, &["--edition", "2021", "-O", "--extern", &format!("{name}=lib{name}.rlib"), "src/main.rs", "-o", &exe])?;
    Ok(folder.join(exe))
}
/// The program that runs the model and prints a table of its outputs.
fn main_file(p: &Program, m: &str, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<String> {
    let up = m.to_uppercase();
    let mut o = format!("/*\n * Runs the model and prints a table with its outputs: time, then one column for each signal.\n * An argument gives another stop time. On a device, call {m}_step from a timer instead.\n */\n#include \"{m}.h\"\n#include <math.h>\n#include <stdio.h>\n#include <stdlib.h>\n\n");
    let mut feed = String::new();
    if let (Some((t, y, w)), false) = (input, p.inputs.is_empty()) {
        if y.len() > 2_000_000 {
            return err("The external input is too long to become part of the program.");
        }
        let list = |v: &[f64]| wrapped(&v.iter().map(|v| num(*v)).collect::<Vec<_>>());
        o += &format!("/* The external input: times, and the values for each time */\nstatic const real_T input_time[{}] = {{ {} }};\nstatic const real_T input_data[{}] = {{ {} }};\n\n", t.len(), list(t), y.len(), list(y));
        let n = t.len();
        if n > 1 {
            o += &format!("static real_T input(real_T t, int_T column)\n{{\nint_T k = 1;\nconst real_T *y;\nwhile (k < {} && input_time[k] <= t) {{\nk++;\n}}\ny = input_data + (k - 1) * {w} + column;\nif (input_time[k] == input_time[k - 1]) {{\nreturn y[{w}];\n}}\nreturn y[0] + (y[{w}] - y[0]) * (t - input_time[k - 1]) / (input_time[k] - input_time[k - 1]);\n}}\n\n", n - 1);
        }
        let mut c = 0;
        for (at, len) in &p.inputs {
            for k in 0..*len {
                if c < *w {
                    let v = if n > 1 { format!("input(t, {c})") } else { format!("input_data[{c}]") };
                    feed += &format!("{} = {v};\n", Named { name: at.clone(), n: *len }.at(&k.to_string()));
                }
                c += 1;
            }
        }
    }
    let head: String = p.columns.iter().map(|c| format!(",{}", c.0)).collect();
    let rows: String = p.columns.iter().map(|c| format!("printf(\",%.17g\", {});\n", c.1)).collect();
    let stop = if p.tf.is_finite() { format!("{up}_STOP") } else { "HUGE_VAL".into() };
    o += &format!("int main(int argc, char **argv)\n{{\nconst real_T stop = argc > 1 ? atof(argv[1]) : {stop};\n{m}_initialize();\nputs(\"time{}\");\n", head);
    o += &format!("for (;;) {{\nconst real_T t = {m}_M.t;\nif (t > stop + 1e-9 * {up}_STEP) {{\nbreak;\n}}\n{feed}{m}_step();\nprintf(\"%.17g\", t);\n{rows}putchar('\\n');\nif ({m}_M.error != NULL) {{\nfprintf(stderr, \"%s (time %g)\\n\", {m}_M.error, t);\nreturn 1;\n}}\nif ({m}_M.stop) {{\nbreak;\n}}\n}}\n{m}_terminate();\nreturn 0;\n}}\n");
    Ok(pretty(&o))
}
/// The folder that the code of a model goes to.
pub fn folder(m: &Model) -> String {
    format!("{}_{}_rtw", ident(&m.name), if m.get("TargetLang") == Some("Rust") { "rust" } else if m.get("SystemTargetFile") == Some("ert.tlc") { "ert" } else { "grt" })
}
/// Prepare a model and generate its code: the engine's form, the external input, the code and
/// the prefix of its names.
pub(super) fn prepare(it: &mut Interp, m: &Model) -> R<(Sim, Option<Input>, Program, String)> {
    let mut own = m.clone();
    commands::settle(it, &mut own);
    let m = &own;
    commands::callback(it, m, "InitFcn")?;
    let mut s = Sim::build(it, m, true)?;
    for w in std::mem::take(&mut s.warnings) {
        it.warn("Simulink:Engine:Warning", &w);
    }
    s.settings(it)?;
    let given = |it: &mut Interp, n: &str| super::kernel::eval_in(it, &vec![], m.get(n).unwrap()).map_err(|e| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': {}", e.msg)));
    let mut input = None;
    if m.get("LoadExternalInput") == Some("on") {
        input = engine::time_table(&given(it, "ExternalInput")?);
        if input.is_none() {
            return err("ExternalInput must be [time, values] with increasing times.");
        }
    }
    if m.get("LoadInitialState") == Some("on") {
        s.x0 = Some(given(it, "InitialState")?.tensor()?.re.clone());
    }
    let name = ident(&m.name);
    let p = generate(it, &s, &name, None)?;
    Ok((s, input, p, name))
}
type Input = (Vec<f64>, Vec<f64>, usize);
/// Generate the code of a model into a folder below `dir`, and build the program.
pub fn build(it: &mut Interp, m: &Model, dir: &Path, only: bool) -> R<Built> {
    let (_, input, p, name) = prepare(it, m)?;
    let steps = (p.tf - p.t0) / p.h;
    if steps.is_finite() && (steps - steps.round()).abs() > 1e-6 {
        it.warn("RTW:buildProcess:stopTime", "The stop time is not a multiple of the fixed step; the program ends at the last step before it.");
    }
    let folder = dir.join(folder(m));
    let only = only || m.get("GenCodeOnly") == Some("on");
    let external = m.get("ExtMode") == Some("on");
    if m.get("TargetLang") == Some("Rust") {
        if external || !p.sfuns.is_empty() {
            return err_id("RTW:codegen:Unsupported", format!("Rust code cannot be generated for '{}': {}. Choose the language C.", m.name, if external { "external mode (ExtMode) is there in C only" } else { "it contains S-functions in C" }));
        }
        let files = rust::model(&p, &name, &quiet(&m.name), input.as_ref())?;
        write(&folder, &files)?;
        let files: Vec<String> = files.into_iter().map(|f| f.0).collect();
        format_rust(&folder, &files);
        let program = if only { Ok(None) } else { compile_rust(&folder, &rust::crate_name(&name)).map(Some) };
        return finished(it, m, folder, files, program);
    }
    if external && input.is_some() && !p.inputs.is_empty() {
        it.warn("RTW:buildProcess:ExtModeInput", "The program of external mode does not read ExternalInput; its inputs stay at zero.");
    }
    let (files, list) = sources(&p, &name, m, input.as_ref(), external)?;
    write(&folder, &files)?;
    let program = if only { Ok(None) } else { compile(&folder, &list, &name).map(Some) };
    let files = files.into_iter().map(|f| f.0).collect();
    finished(it, m, folder, files, program)
}
/// The files of a C program, and those of them that are compiled.
pub(super) fn sources(p: &Program, name: &str, m: &Model, input: Option<&Input>, external: bool) -> R<(Vec<(String, String)>, Vec<String>)> {
    let kind = if m.get("SystemTargetFile") == Some("ert.tlc") { "ert" } else { "grt" };
    let main = format!("{kind}_main.c");
    let mut files = vec![(format!("{name}.h"), p.header.clone()), (format!("{name}.c"), p.code.clone())];
    if !p.data.is_empty() {
        files.push((format!("{name}_data.c"), p.data.clone()));
    }
    let text = if external {
        let at = super::external::address(m)?;
        external::main_file(p, name, &external::Place { host: &at.ip().to_string(), port: at.port(), real_time: m.get("ExtModeRealTime") != Some("off") })
    } else {
        main_file(p, name, input)?
    };
    files.push((main, text));
    files.push(("rtwtypes.h".into(), pretty(runtime::TYPES)));
    let mut list: Vec<String> = files.iter().map(|f| f.0.clone()).filter(|f| f.ends_with(".c")).collect();
    let (more, parts) = sfun::files(&p.sfuns, name)?;
    files.extend(more);
    list.extend(parts);
    let src = list.join(" ");
    let objects = src.replace(".c", ".o");
    let (make, cmake) = if external { ("ifeq ($(OS),Windows_NT)\nLDLIBS += -lws2_32\nendif\n", "if(WIN32)\n  target_link_libraries(NAME ws2_32)\nendif()\n") } else { ("", "") };
    let cmake = cmake.replace("NAME", name);
    let libs = if external { " $(LDLIBS)" } else { "" };
    files.push(("Makefile".into(), format!("# Builds the program {name}. -ffp-contract=off keeps the numbers equal to those of the simulation.\nCC ?= cc\nCFLAGS ?= -O2\nCFLAGS += -std=c99 -Wall -Wextra -ffp-contract=off\n{make}\n{name}: {objects}\n\t$(CC) $(CFLAGS) -o $@ {objects} -lm{libs}\n\n{objects}: {name}.h rtwtypes.h\n\nclean:\n\trm -f {name} {objects}\n\n.PHONY: clean\n")));
    files.push(("CMakeLists.txt".into(), format!("cmake_minimum_required(VERSION 3.10)\nproject({name} C)\nset(CMAKE_C_STANDARD 99)\nadd_executable({name} {src})\nif(NOT MSVC)\n  target_compile_options({name} PRIVATE -ffp-contract=off)\n  target_link_libraries({name} m)\nendif()\n{cmake}")));
    Ok((files, list))
}
fn finished(it: &mut Interp, m: &Model, folder: PathBuf, files: Vec<String>, program: R<Option<PathBuf>>) -> R<Built> {
    it.rescan();
    let (program, note) = match program {
        Ok(p) => (p, String::new()),
        Err(e) if e.id.contains("NoCompiler") => (None, e.msg),
        Err(e) => return Err(e),
    };
    Ok(Built { model: m.name.clone(), folder, files, program, note })
}
impl Built {
    pub fn text(&self) -> String {
        let mut o = format!("### Generated code for '{}' in {}\n", self.model, self.folder.display());
        for f in &self.files {
            o += &format!("###   {f}\n");
        }
        if let Some(p) = &self.program {
            o += &format!("### Built the program {}\n", p.display());
        } else if !self.note.is_empty() {
            o += &format!("### The program was not built. {}\n", self.note);
        }
        o
    }
}
/// Source of a plain function for arguments of given types.
fn function(it: &mut Interp, name: &str, args: &[Value], rust: bool) -> R<Vec<(String, String)>> {
    let Some(u) = it.declared(name)? else { return err_id("Coder:builtins:Explicit", format!("The function '{name}' was not found.")) };
    if args.len() != u.def.params.len() {
        return err_id("Coder:common:InvalidArgs", format!("'{name}' has {} inputs, but -args gives {}. Give one example for each input: codegen {name} -args {{...}}", u.def.params.len(), args.len()));
    }
    let mut s = Sim::default();
    s.nodes.push(Node::new(Op::Sink, name, 0));
    s.ty.push(Ty::one());
    let types = args.iter().map(Ty::of).collect::<R<Vec<_>>>()?;
    let n = ident(name);
    let (proto, code) = matlab::function(it, &s, &n, &u, &types)?;
    if rust {
        return rust::function(&code, &n, name);
    }
    let up = n.to_uppercase();
    let header = format!("/*\n * {n}.h\n * Generated by RustLab from the function '{name}'.\n */\n#ifndef {up}_H\n#define {up}_H\n#include \"rtwtypes.h\"\n\n/* What went wrong, or NULL */\nextern const char_T *{n}_error;\n{proto}\n#endif\n");
    Ok(vec![(format!("{n}.h"), pretty(&header)), (format!("{n}.c"), pretty(&code)), ("rtwtypes.h".into(), pretty(runtime::TYPES))])
}

pub(super) fn register(t: &mut Table) {
    def!(t, "rtwbuild" | "slbuild", 1, 99, |it, a, n| {
        let name = a[0].str()?;
        let mut only = false;
        for (k, q) in a[1..].chunks(2).enumerate() {
            match (q[0].str()?.to_lowercase().as_str(), q.get(1)) {
                ("generatecodeonly", Some(v)) => only = v.is_true()?,
                ("forcetoplevelmodelbuild" | "openbuildstatusautomatically" | "obfuscatecode" | "includemodelreferencesimulationtargets", Some(_)) => {}
                // The kinds of targets of slbuild that mean the same here.
                ("standalonecodertarget" | "standalonertwtarget", _) if k == 0 => {}
                (o, _) => return err_id("RTW:buildProcess:InvalidOption", format!("Unknown option '{o}'. Use 'GenerateCodeOnly'.")),
            }
        }
        let name = commands::load(it, name.trim_end_matches(".slx").trim_end_matches(".mdl"))?;
        let m = it.sim.models[&name].clone();
        let b = build(it, &m, &std::env::current_dir().unwrap_or_default(), only)?;
        it.out(&b.text());
        if n == 0 {
            return Ok(vec![]);
        }
        let text = |p: &Path| Value::from(p.to_string_lossy().as_ref());
        one(StructArr::from_pairs(vec![
            ("Model", b.model.as_str().into()),
            ("Folder", text(&b.folder)),
            ("Files", Value::cell_row(b.files.iter().map(|f| f.as_str().into()).collect())),
            ("Program", b.program.as_ref().map_or("".into(), |p| text(p))),
        ]))
    });
    def!(t, "codegen", 1, 99, |it, a, n| {
        let (mut name, mut args, mut dir, mut rust) = (None, vec![], None, false);
        let mut k = 0;
        while k < a.len() {
            let s = a[k].str()?;
            let mut next = || {
                k += 1;
                a.get(k).cloned().ok_or_else(|| MError::new("Coder:common:MissingArgument", format!("A value is missing after '{s}'.")))
            };
            match s.as_str() {
                "-args" => {
                    let v = next()?;
                    // As a command the types come as text.
                    let v = if v.is_text() { it.call("evalin", vec!["caller".into(), v], 1)?.remove(0) } else { v };
                    let Value::Cell(c) = v else { return err_id("Coder:common:InvalidArgs", "The value of -args must be a cell array of examples, such as {0, zeros(3,1)}.") };
                    args = c.data.clone();
                }
                "-d" => dir = Some(next()?.str()?),
                "-c" | "-config:lib" | "-config:dll" | "-config:exe" | "-std:c99" => {}
                s if s.to_lowercase().starts_with("-lang:") => match s[6..].to_lowercase().as_str() {
                    "c" => rust = false,
                    "rust" => rust = true,
                    l => return err_id("Coder:common:InvalidOption", format!("Code cannot be generated in the language '{l}'. Use -lang:c or -lang:rust.")),
                },
                s if s.starts_with('-') => return err_id("Coder:common:InvalidOption", format!("The option '{s}' of codegen is not supported.")),
                s if name.is_none() => name = Some(s.trim_end_matches(".m").to_string()),
                s => return err_id("Coder:common:InvalidOption", format!("Only one function can be translated at a time; '{s}' is one too many.")),
            }
            k += 1;
        }
        let Some(name) = name else { return err_id("Coder:common:MissingArgument", "Specify a function: codegen fun -args {0}") };
        it.rescan();
        let files = function(it, &name, &args, rust)?;
        let folder = std::env::current_dir().unwrap_or_default().join(dir.unwrap_or(format!("codegen/{}/{name}", if rust { "rust" } else { "lib" })));
        write(&folder, &files)?;
        if rust {
            format_rust(&folder, &files.iter().map(|f| f.0.clone()).collect::<Vec<_>>());
        }
        it.rescan();
        it.out(&format!("Code generation successful: {}\n", folder.display()));
        if n == 0 { Ok(vec![]) } else { one(folder.to_string_lossy().as_ref()) }
    });
}
