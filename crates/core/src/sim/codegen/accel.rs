//! Code for the accelerator modes: the C code of a model with a few functions around it, so that
//! it can run inside of RustLab as a library or beside it as a program.
use super::program::*;
use super::runtime::{ctype, TYPES};
use crate::interp::Interp;
use crate::sim::engine::Sim;
use crate::value::*;
use std::path::{Path, PathBuf};

pub struct Fast {
    /// Files, the first of which is the model, and those that are compiled.
    pub files: Vec<(String, String)>,
    pub parts: Vec<String>,
    /// Values of the parameters, in the order in which the code takes them.
    pub params: Vec<f64>,
    /// Numbers that one step takes and gives.
    pub inputs: usize,
    pub width: usize,
    pub h: f64,
    pub tf: f64,
}
/// Functions around the model. A row holds the signals of one step.
const AROUND: &str = r#"
#ifdef _WIN32
#define RL_EXPORT __declspec(dllexport)
#else
#define RL_EXPORT __attribute__((visibility("default")))
#endif
#include <stdio.h>
#include <stdlib.h>
RL_EXPORT void rl_fast_start(const double *p, double stop)
{
rl_stop_time = stop;
rl_set(p);
M_initialize();
}
/* Up to n steps with inputs from u; gives how many were made. */
RL_EXPORT int64_t rl_fast_run(int64_t n, const double *u, double *row)
{
int64_t k = 0;
while (k < n && M_M.error == NULL && !M_M.stop) {
if (u != NULL) {
rl_feed(u + k * RL_INPUTS);
}
rl_row = row + k * RL_WIDTH;
M_step();
k++;
}
return k;
}
RL_EXPORT const char *rl_fast_error(void) { return M_M.error; }
RL_EXPORT int rl_fast_stopped(void) { return M_M.stop != 0; }
RL_EXPORT void rl_fast_end(void) { M_terminate(); }
#ifdef RL_PROGRAM
/* The first file holds the number of steps, the stop time, the parameters and the inputs of
   every step; the second one gets the rows. All numbers are of type double. */
int main(int argc, char **argv)
{
static double p[RL_PARAMS + 1], row[256 * RL_WIDTH + 1], u[256 * RL_INPUTS + 1], head[3];
double done = 0.0;
int r = 1;
FILE *in = argc > 2 ? fopen(argv[1], "rb") : NULL, *out = argc > 2 ? fopen(argv[2], "wb") : NULL;
if (in == NULL || out == NULL || fread(head, sizeof(double), 3, in) != 3 || fread(p, sizeof(double), RL_PARAMS, in) != RL_PARAMS) {
fprintf(stderr, "Cannot read or write the files of the simulation.");
return 2;
}
rl_fast_start(p, head[1]);
while (done < head[0]) {
int64_t n = head[0] - done < 256.0 ? (int64_t)(head[0] - done) : 256, k;
if (head[2] != 0.0 && fread(u, sizeof(double), (size_t)n * RL_INPUTS, in) != (size_t)n * RL_INPUTS) {
fprintf(stderr, "The inputs are too short.");
return 2;
}
k = rl_fast_run(n, head[2] != 0.0 ? u : NULL, row);
if (fwrite(row, sizeof(double), (size_t)k * RL_WIDTH, out) != (size_t)k * RL_WIDTH) {
fprintf(stderr, "Cannot write the results.");
return 2;
}
done += (double)k;
if (k < n || M_M.error != NULL || M_M.stop) {
break;
}
}
r = 0;
if (M_M.error != NULL) {
fprintf(stderr, "%s", M_M.error);
r = 1;
}
rl_fast_end();
fclose(in);
return fclose(out) == 0 ? r : 2;
}
#endif
"#;
/// C statements that take the parameters from a list, and what is in it.
pub fn setter(p: &Program, m: &str, from: &str) -> (String, Vec<f64>) {
    let (mut o, mut v) = (String::new(), vec![]);
    for (n, class, x) in &p.tuned {
        let k = v.len();
        let at = |i: &str| if k == 0 { format!("{from}[{i}]") } else { format!("{from}[{i} + {k}]") };
        o += &if x.len() == 1 { format!("{m}_P.{n} = ({}){from}[{k}];\n", ctype(*class)) } else { looped(x.len(), "i", &format!("{m}_P.{n}[i] = ({}){};\n", ctype(*class), at("i"))) };
        v.extend(x);
    }
    (o, v)
}
pub fn fast(it: &mut Interp, s: &Sim, m: &str, seen: &[usize]) -> R<Fast> {
    let p = generate(it, s, m, Some(seen))?;
    let up = m.to_uppercase();
    let (set, params) = setter(&p, m, "p");
    let (mut feed, mut inputs) = (String::new(), 0);
    for (at, n) in &p.inputs {
        feed += &if *n == 1 { format!("{at} = u[{inputs}];\n") } else { looped(*n, "i", &format!("{at}[i] = u[i + {inputs}];\n")) };
        inputs += n;
    }
    let width = seen.iter().map(|i| s.ty[*i].len()).sum::<usize>() + s.nx;
    // The stop time comes from outside, so another one needs no new code.
    let header: String = p.header.lines().map(|l| if l.starts_with(&format!("#define {up}_STOP ")) { format!("static double rl_stop_time;\n#define {up}_STOP rl_stop_time\n") } else { format!("{l}\n") }).collect();
    let own = |t: &str| t.replace("#include \"rtwtypes.h\"\n", "").replace(&format!("#include \"{m}.h\"\n"), "");
    let mut t = format!("{TYPES}{}static double *rl_row;\n{}", own(&header), own(&p.code));
    if !params.is_empty() {
        t += &format!("P_{m}_T {m}_P;\n");
    }
    t += &format!("#define RL_INPUTS {inputs}\n#define RL_WIDTH {width}\n#define RL_PARAMS {}\n", params.len());
    t += &pretty(&format!("static void rl_set(const double *p)\n{{\n(void)p;\n{set}}}\nstatic void rl_feed(const double *u)\n{{\n(void)u;\n{feed}}}\n"));
    t += &AROUND.replace("M_M", &format!("{m}_M")).replace("M_step", &format!("{m}_step")).replace("M_initialize", &format!("{m}_initialize")).replace("M_terminate", &format!("{m}_terminate"));
    let main = format!("{m}.c");
    let (more, list) = super::sfun::files(&p.sfuns, m)?;
    let mut files = vec![(main.clone(), t)];
    files.extend(more);
    let mut parts = vec![main];
    parts.extend(list);
    Ok(Fast { files, parts, params, inputs, width, h: p.h, tf: p.tf })
}
#[derive(Clone, Copy, PartialEq, Hash)]
pub enum Kind {
    /// This program loads it.
    Library,
    /// The program of the rapid accelerator.
    Program,
    /// The program of external mode.
    Server,
}
/// Compile files in their folder.
fn compile(folder: &Path, files: &[String], to: &Path, kind: Kind) -> R<()> {
    let (cc, ms) = crate::builtins::mex::c_compiler()?;
    let mut c = std::process::Command::new(&cc);
    c.current_dir(folder);
    if ms {
        c.args(["/nologo", "/O2"]).args(match kind { Kind::Library => &["/LD"][..], Kind::Program => &["/DRL_PROGRAM"], Kind::Server => &[] }).args(files).arg(format!("/Fe{}", to.display()));
    } else {
        c.args(["-std=c99", "-O2", "-ffp-contract=off", "-w"]).args(match kind { Kind::Library => &["-shared", "-fPIC"][..], Kind::Program => &["-DRL_PROGRAM"], Kind::Server => &[] }).args(files).arg("-o").arg(to).arg("-lm").args(super::SOCKETS);
    }
    crate::builtins::mex::quiet(&mut c);
    let o = c.output().map_err(|e| MError::new("RTW:makertw:compile", format!("Unable to run '{cc}': {e}")))?;
    if !o.status.success() {
        let said = String::from_utf8_lossy(if ms { &o.stdout } else { &o.stderr }).trim().to_string();
        return err_id("RTW:makertw:compile", format!("The generated code could not be compiled.\n{said}"));
    }
    Ok(())
}
/// Where compiled models are kept: a folder of the user that nobody else can write to.
pub fn cache() -> R<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if let Some(d) = var("RUSTLAB_CACHE") {
        d
    } else if cfg!(windows) {
        var("LOCALAPPDATA").map(|d| d.join("RustLab")).unwrap_or_else(std::env::temp_dir)
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|d| d.join("Library/Caches/RustLab")).unwrap_or_else(std::env::temp_dir)
    } else {
        var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|d| d.join(".cache"))).map(|d| d.join("rustlab")).unwrap_or_else(std::env::temp_dir)
    };
    let d = base.join("models");
    let bad = |e: std::io::Error| MError::new("Simulink:Accelerator:Cache", format!("Cannot use the folder '{}': {e}", d.display()));
    std::fs::create_dir_all(&d).map_err(bad)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700)).map_err(bad)?;
    }
    Ok(d)
}
/// The compiled form of a model: from the cache, or made now. The name tells the content.
pub fn built(files: &[(String, String)], parts: &[String], m: &str, kind: Kind) -> R<PathBuf> {
    use std::hash::{Hash, Hasher};
    let dir = cache()?;
    let mut name = format!("{m}_");
    for round in 0..2u8 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (round, files, kind, env!("CARGO_PKG_VERSION")).hash(&mut h);
        name += &format!("{:016x}", h.finish());
    }
    let to = dir.join(format!("{name}{}", if kind == Kind::Library { std::env::consts::DLL_SUFFIX } else if cfg!(windows) { ".exe" } else { ".run" }));
    if to.is_file() {
        return Ok(to);
    }
    // Only the newest are kept.
    let mut old: Vec<_> = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok().filter(|m| m.is_file())?.modified().ok()?, e.path()))).collect();
    old.sort();
    for (_, p) in old.iter().take(old.len().saturating_sub(60)) {
        let _ = std::fs::remove_file(p);
    }
    let work = dir.join(format!("{name}_{}", std::process::id()));
    let r = (|| {
        super::write(&work, files)?;
        let made = work.join(to.file_name().unwrap());
        compile(&work, parts, &made, kind)?;
        std::fs::rename(&made, &to).map_err(|e| MError::new("Simulink:Accelerator:Cache", format!("Cannot write '{}': {e}", to.display())))
    })();
    let _ = std::fs::remove_dir_all(&work);
    r.map(|_| to)
}
