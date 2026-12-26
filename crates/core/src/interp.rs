//! Tree-walking evaluator.
use crate::ast::*;
use crate::builtins::{self, Builtin};
use crate::format::{self, Format};
use crate::index;
use crate::ops;
use crate::parser::parse;
use crate::plot::Graphics;
use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::SystemTime;

/// Connects the interpreter to a front end.
pub trait Host {
    fn write(&mut self, s: &str);
    /// Read one line after showing `prompt`. None when no input is available.
    fn input(&mut self, _prompt: &str) -> Option<String> {
        None
    }
    fn clear_screen(&mut self) {}
    /// Called when figures should be redrawn.
    fn figures(&mut self, _g: &Graphics) {}
    fn edit(&mut self, _path: &Path) {}
    /// An error in a callback, which stops nothing else.
    fn error(&mut self, s: &str) {
        self.write(&format!("{s}\n"));
    }
    /// Whether there are windows the user can work with.
    fn has_ui(&self) -> bool {
        false
    }
    /// Wait up to the given time for something the user does in a window.
    fn ui_event(&mut self, _wait: std::time::Duration) -> Option<crate::controls::UiEvent> {
        None
    }
    /// Let the user choose files; None when they cancel.
    fn ask_file(&mut self, _ask: &crate::controls::FileAsk) -> Option<Vec<PathBuf>> {
        None
    }
    fn open_url(&mut self, _url: &str) {}
    /// Called when block diagrams changed.
    fn models(&mut self, _s: &crate::sim::Space) {}
}

/// Functions defined in one file (or at the prompt), visible to each other.
#[derive(Default)]
pub struct FileCtx {
    pub funcs: RefCell<HashMap<Rc<str>, Rc<UserFunc>>>,
    /// The class defined in the file.
    pub(crate) class: crate::classes::ClassRef,
    /// Persistent variables of nested functions.
    pub(crate) nested: RefCell<HashMap<*const FuncDef, Scope>>,
    /// Part of the program: left out of error messages, and methods of
    /// arguments go before the other functions of the file.
    pub(crate) lib: bool,
    /// The file itself; empty for text typed or run directly.
    pub(crate) path: PathBuf,
}
/// Workspace a function shares with the functions nested in it.
pub struct Env {
    func: Rc<FuncDef>,
    scope: Scope,
    /// Global and persistent variables declared by the function.
    alias: RefCell<HashMap<Rc<str>, Scope>>,
    parent: Option<Rc<Env>>,
    ctx: Rc<FileCtx>,
}
pub(crate) type Scope = Rc<RefCell<HashMap<Rc<str>, Value>>>;
pub struct UserFunc {
    pub def: Rc<FuncDef>,
    pub ctx: Rc<FileCtx>,
    pub persistent: Scope,
    /// Set for nested functions.
    pub env: Option<Rc<Env>>,
}

#[derive(Default)]
pub struct Frame {
    /// Parameters the caller did not supply.
    pub(crate) missing: Vec<Rc<str>>,
    /// Names of the variables passed as arguments, for `inputname`.
    pub(crate) arg_names: Vec<Option<Rc<str>>>,
    pub vars: HashMap<Rc<str>, Value>,
    /// Names bound to global or persistent storage.
    pub(crate) linked: HashMap<Rc<str>, Scope>,
    pub name: String,
    pub(crate) ctx: Option<Rc<FileCtx>>,
    pub(crate) persistent: Option<Scope>,
    pub(crate) env: Option<Rc<Env>>,
    /// Packages named by `import`.
    pub imports: Vec<String>,
    pub line: u32,
}
impl Frame {
    pub fn get(&self, n: &str) -> Option<Value> {
        if !self.linked.is_empty() {
            if let Some(s) = self.linked.get(n) {
                return s.borrow().get(n).cloned();
            }
        }
        self.vars.get(n).cloned()
    }
    pub fn set(&mut self, n: &Rc<str>, v: Value) {
        if !self.linked.is_empty() {
            if let Some(s) = self.linked.get(n) {
                s.borrow_mut().insert(n.clone(), v);
                return;
            }
        }
        if let Some(x) = self.vars.get_mut(n) {
            *x = v;
        } else {
            self.vars.insert(n.clone(), v);
        }
    }
    fn link(&mut self, n: &Rc<str>, s: Scope) {
        if let Some(e) = self.env.as_ref().filter(|e| *e.func.name == *self.name) {
            e.alias.borrow_mut().insert(n.clone(), s.clone());
        }
        self.linked.insert(n.clone(), s);
    }
    pub fn has(&self, n: &str) -> bool {
        self.vars.contains_key(n) || self.linked.contains_key(n)
    }
    pub fn clear(&mut self, n: &str) {
        self.vars.remove(n);
        self.linked.remove(n);
    }
    pub fn clear_all(&mut self) {
        self.vars.clear();
        self.linked.clear();
    }
    pub fn names(&self) -> Vec<Rc<str>> {
        let mut v: Vec<Rc<str>> = self.vars.keys().chain(self.linked.keys()).cloned().collect();
        v.sort();
        v.dedup();
        v
    }
}

#[derive(PartialEq)]
pub enum Flow {
    Next,
    Break,
    Continue,
    Return,
}

/// Index step whose subscripts are already evaluated.
#[derive(Clone)]
pub(crate) enum Step {
    Paren(Vec<Value>),
    Brace(Vec<Value>),
    Field(Rc<str>),
}

enum FileKind {
    Func(Rc<UserFunc>),
    Script(Rc<Program>, Rc<FileCtx>),
    Class(Rc<crate::classes::ClassDef>),
    /// A compiled function.
    Mex,
}
struct CachedFile {
    time: Option<SystemTime>,
    kind: Rc<FileKind>,
}

pub struct Interp {
    pub host: Box<dyn Host>,
    pub frames: Vec<Frame>,
    pub globals: Scope,
    builtins: HashMap<&'static str, Builtin>,
    lib: Library,
    base_ctx: Rc<FileCtx>,
    /// Directories searched for .m files after the current directory.
    pub path: Vec<PathBuf>,
    pub(crate) dir_cache: HashMap<String, PathBuf>,
    pub(crate) classes: HashMap<Rc<str>, Rc<crate::classes::ClassDef>>,
    /// Some loaded class overloads indexing.
    pub(crate) overloads: bool,
    /// Positional arguments left out in the call being set up.
    pub(crate) gap: usize,
    pub(crate) arg_names: Vec<Option<Rc<str>>>,
    file_cache: HashMap<PathBuf, CachedFile>,
    ends: Vec<(Value, usize, usize)>,
    pub fmt: Format,
    pub interrupt: Arc<AtomicBool>,
    pub gfx: Graphics,
    pub mex: builtins::mex::Loaded,
    pub ui: builtins::ui::State,
    pub rng: builtins::Rng,
    pub tic: std::time::Instant,
    pub files: builtins::Files,
    pub last_error: Option<MError>,
    pub last_warning: (String, String),
    pub warnings_off: Vec<String>,
    pub quit: bool,
    pub sim: crate::sim::Space,
    /// Output buffers of active `evalc` calls.
    pub capture: Vec<String>,
    depth: usize,
}

const MAX_DEPTH: usize = 500;

/// The program in a file of App Designer (.mlapp): a package whose document holds it as text.
pub fn app_code(b: &[u8]) -> R<String> {
    let bad = |m: &str| MError::new("MATLAB:appdesigner:file", format!("the file {m}."));
    let parts = crate::sim::zip::read(b).map_err(|_| bad("is damaged or is not an app"))?;
    let d = parts.iter().find(|p| p.0 == "matlab/document.xml").ok_or_else(|| bad("has no program"))?;
    let e = crate::sim::tree::xml(&d.1).map_err(|_| bad("is damaged"))?;
    let mut o = String::new();
    e.walk(&mut |x| {
        if x.name == "t" || x.name.ends_with(":t") {
            o.push_str(&x.text);
        }
    });
    if o.contains("classdef") { Ok(o.replace("\r\n", "\n")) } else { Err(bad("has no program")) }
}
impl Interp {
    pub fn new(host: Box<dyn Host>) -> Self {
        let mut s = Interp {
            host,
            frames: vec![Frame::default()],
            globals: Default::default(),
            builtins: builtins::table(),
            lib: Library::new(),
            base_ctx: Default::default(),
            path: vec![],
            dir_cache: HashMap::new(),
            classes: HashMap::new(),
            overloads: false,
            gap: 0,
            arg_names: vec![],
            file_cache: HashMap::new(),
            ends: vec![],
            fmt: Format::default(),
            interrupt: Default::default(),
            gfx: Default::default(),
            mex: Default::default(),
            ui: Default::default(),
            rng: builtins::Rng::new(0),
            tic: std::time::Instant::now(),
            files: Default::default(),
            last_error: None,
            last_warning: Default::default(),
            warnings_off: vec![],
            quit: false,
            sim: Default::default(),
            capture: vec![],
            depth: 0,
        };
        s.rescan();
        s
    }
    /// Where the program is, to return there after an error outside of it.
    pub(crate) fn position(&self) -> (usize, usize) {
        (self.frames.len(), self.depth)
    }
    pub(crate) fn go_back(&mut self, frames: usize, depth: usize) {
        self.frames.truncate(frames);
        self.depth = depth;
    }
    pub fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap()
    }
    pub fn out(&mut self, s: &str) {
        match self.capture.last_mut() {
            Some(c) => c.push_str(s),
            None => self.host.write(s),
        }
    }
    pub fn warn(&mut self, id: &str, msg: &str) {
        self.last_warning = (msg.into(), id.into());
        if !self.warnings_off.iter().any(|w| w == "all" || w == id) {
            self.out(&format!("Warning: {msg}\n"));
        }
    }
    /// Report warnings raised inside the linear-algebra routines.
    pub fn flush_linalg_warning(&mut self) {
        if let Some(m) = crate::linalg::WARN.with(|w| w.borrow_mut().take()) {
            let id = if m.contains("Rank") { "MATLAB:rankDeficientMatrix" } else if m.contains("close") { "MATLAB:nearlySingularMatrix" } else if m.contains("assumption") { "symbolic:sym:assume" } else if m.starts_with("Failure at t") { "MATLAB:ode45:IntegrationTolNotMet" } else { "MATLAB:singularMatrix" };
            self.warn(id, &m);
        }
    }
    pub fn builtin_names(&self) -> Vec<&'static str> {
        let mut v: Vec<_> = self.builtins.keys().copied().filter(|n| !n.ends_with('_')).collect();
        v.extend(self.lib.names());
        v.extend(crate::classes::lib_names().filter(|n| !n.contains('.')));
        v.retain(|n| !n.ends_with('_'));
        v.sort_unstable();
        v
    }
    pub fn is_builtin(&self, n: &str) -> bool {
        self.builtins.contains_key(n) || self.lib.index.contains_key(n)
    }

    /// Refresh the index of .m files reachable by name.
    pub fn rescan(&mut self) {
        self.dir_cache.clear();
        let mut dirs = vec![std::env::current_dir().unwrap_or_default()];
        dirs.extend(self.path.iter().cloned());
        for d in dirs.iter().rev() {
            self.scan(d, "");
        }
    }
    /// Collect the functions of a folder, its packages (`+name`) and class folders (`@name`).
    fn scan(&mut self, d: &Path, prefix: &str) {
        let (mut compiled, mut apps) = (vec![], vec![]);
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(s) = p.file_stem().map(|s| s.to_string_lossy().into_owned()) else { continue };
            if p.extension().is_some_and(|x| x == "m") {
                let class = prefix.strip_suffix('.').and_then(|c| c.rsplit_once('@')).is_some_and(|c| c.1 == s);
                let key = if class { prefix.trim_end_matches('.').replacen('@', "", 1) } else { format!("{prefix}{s}") };
                self.dir_cache.insert(key, p);
            } else if p.extension().is_some_and(|x| x == "mlapp") {
                apps.push((format!("{prefix}{s}"), p));
            } else if p.extension().is_some_and(|x| x == builtins::mex::EXT) {
                compiled.push((format!("{prefix}{s}"), p));
            } else if s.starts_with('+') && p.is_dir() {
                self.scan(&p, &format!("{prefix}{}.", &s[1..]));
            } else if s.starts_with('@') && p.is_dir() {
                self.scan(&p, &format!("{prefix}{s}."));
            }
        }
        // A compiled function goes before a program file next to it.
        self.dir_cache.extend(compiled);
        // An app of this folder goes before what other folders have.
        for (k, p) in apps {
            if self.dir_cache.get(&k).is_none_or(|q| q.parent() != p.parent()) {
                self.dir_cache.insert(k, p);
            }
        }
    }
    pub(crate) fn load_class(&mut self, p: &Path) -> R<Option<Rc<crate::classes::ClassDef>>> {
        Ok(match &*self.load(p)? {
            FileKind::Class(c) => Some(c.clone()),
            _ => None,
        })
    }
    pub fn find_file(&self, n: &str) -> Option<PathBuf> {
        self.dir_cache.get(n).cloned()
    }

    /// Run what has been typed at an interactive prompt so far. Fails with
    /// `MATLAB:m_incomplete` while more lines are needed.
    pub fn prompt(&mut self, src: &str) -> R<()> {
        if parse(src).is_ok_and(|p| p.open) {
            return err_id("MATLAB:m_incomplete", "The function definition needs a matching end.");
        }
        self.run(src)
    }
    /// Run program text in the base workspace.
    pub fn run(&mut self, src: &str) -> R<()> {
        self.rescan();
        self.file_cache.retain(|p, c| std::fs::metadata(p).and_then(|m| m.modified()).ok() == c.time);
        let r = self.guard(|s| {
            let p = parse(src)?;
            if let Some(c) = &p.class {
                // A class may be defined at the prompt too.
                let name = c.name.clone();
                return s.define(p, &Default::default(), &name, vec![]).map(|_| ());
            }
            let (funcs, stmts) = split_program(p, &s.base_ctx);
            for f in funcs {
                s.base_ctx.funcs.borrow_mut().insert(f.def.name.clone(), f);
            }
            s.exec_block(&stmts).map(|_| ())
        });
        self.finish(r)
    }
    /// Run a file from the prompt level, cleaning up after errors.
    pub fn run_script(&mut self, path: &Path) -> R<()> {
        self.rescan();
        self.file_cache.retain(|p, c| std::fs::metadata(p).and_then(|m| m.modified()).ok() == c.time);
        let r = self.guard(|s| s.run_file(path));
        self.finish(r)
    }
    /// Run `f` from the prompt level, cleaning up after errors as `run` does.
    pub fn guarded(&mut self, f: impl FnOnce(&mut Self) -> R<()>) -> R<()> {
        self.rescan();
        let r = self.guard(f);
        self.finish(r)
    }
    /// Run `f`, turning a crash outside any built-in into an ordinary error.
    fn guard<T>(&mut self, f: impl FnOnce(&mut Self) -> R<T>) -> R<T> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(self))).unwrap_or_else(|_| err_id("RustLab:internal", "Internal error while running the program."))
    }
    fn finish(&mut self, r: R<()>) -> R<()> {
        // Not cleared at the start: that would lose a stop asked for just before.
        self.interrupt.store(false, Ordering::Relaxed);
        if let Err(e) = &r {
            self.last_error = Some(e.clone());
            self.frames.truncate(1);
            self.frame().ctx = None;
            self.capture.clear();
            self.ends.clear();
            self.depth = 0;
        }
        self.flush_figures();
        r
    }
    pub fn flush_figures(&mut self) {
        if self.sim.dirty {
            self.sim.dirty = false;
            self.host.models(&self.sim);
            self.sim.show = None;
        }
        if self.gfx.dirty {
            self.gfx.dirty = false;
            self.host.figures(&self.gfx);
        }
    }

    fn load(&mut self, path: &Path) -> R<Rc<FileKind>> {
        if let Some(c) = self.file_cache.get(path) {
            return Ok(c.kind.clone());
        }
        if path.extension().is_some_and(|x| x == builtins::mex::EXT) {
            return Ok(Rc::new(FileKind::Mex));
        }
        let bytes = std::fs::read(path).map_err(|e| MError::new("MATLAB:fileread", format!("Unable to read file '{}': {e}", path.display())))?;
        let app = if path.extension().is_some_and(|x| x == "mlapp") { Some(app_code(&bytes).map_err(|e| MError::new(&e.id, format!("Unable to open the app '{}': {}", path.display(), e.msg)))?) } else { None };
        let src = app.map_or_else(|| String::from_utf8_lossy(&bytes), |a| a.into());
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let prog = parse(&src).map_err(|mut e| {
            e.msg = e.msg.replacen("Error: Line:", &format!("Error: File: {} Line:", path.file_name().unwrap_or_default().to_string_lossy()), 1);
            e
        })?;
        let ctx = Rc::new(FileCtx { path: std::path::absolute(path).unwrap_or_else(|_| path.into()), ..Default::default() });
        if prog.class.is_some() {
            return self.load_class_file(path, prog, &ctx);
        }
        let is_func = prog.stmts.is_empty() && !prog.funcs.is_empty();
        let (funcs, stmts) = split_program(prog, &ctx);
        for f in &funcs {
            ctx.funcs.borrow_mut().insert(f.def.name.clone(), f.clone());
        }
        let kind = Rc::new(if is_func {
            // The file name, not the declared name, is what callers use.
            ctx.funcs.borrow_mut().insert(name.as_str().into(), funcs[0].clone());
            FileKind::Func(funcs[0].clone())
        } else {
            FileKind::Script(Rc::new(Program { stmts, funcs: vec![], class: None, open: false }), ctx)
        });
        let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        self.file_cache.insert(path.to_path_buf(), CachedFile { time, kind: kind.clone() });
        Ok(kind)
    }

    fn load_class_file(&mut self, path: &Path, prog: Program, ctx: &Rc<FileCtx>) -> R<Rc<FileKind>> {
        let name = self.dir_cache.iter().find(|x| x.1 == path).map(|x| x.0.clone()).unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        // Methods in files of their own, inside an @ folder.
        let (pk, short) = name.rsplit_once('.').map_or((String::new(), name.as_str()), |(a, b)| (format!("{a}."), b));
        let pre = format!("{pk}@{short}.");
        let files: Vec<PathBuf> = self.dir_cache.iter().filter(|x| x.0.starts_with(&pre)).map(|x| x.1.clone()).collect();
        let mut defs = vec![];
        for f in files {
            let src = std::fs::read(&f).map_err(|e| MError::new("MATLAB:fileread", format!("Unable to read file '{}': {e}", f.display())))?;
            let mut p = parse(&String::from_utf8_lossy(&src))?;
            if !p.funcs.is_empty() {
                defs.push(p.funcs.remove(0));
            }
        }
        let kind = Rc::new(FileKind::Class(self.define(prog, ctx, &name, defs)?));
        let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        self.file_cache.insert(path.to_path_buf(), CachedFile { time, kind: kind.clone() });
        Ok(kind)
    }

    /// Execute a script file in the caller's workspace.
    pub fn run_file(&mut self, path: &Path) -> R<()> {
        self.file_cache.remove(path);
        match &*self.load(path)? {
            FileKind::Func(f) => self.call_user(f, vec![], 0).map(|_| ()),
            FileKind::Script(p, ctx) => self.exec_script(path, p, ctx),
            FileKind::Class(_) | FileKind::Mex => Ok(()),
        }
    }
    fn exec_script(&mut self, path: &Path, p: &Program, ctx: &Rc<FileCtx>) -> R<()> {
        if self.depth >= MAX_DEPTH {
            return self.too_deep();
        }
        let f = self.frame();
        let old = f.ctx.replace(ctx.clone());
        let line = f.line;
        self.depth += 1;
        let r = self.exec_block(&p.stmts);
        self.depth -= 1;
        let f = self.frame();
        let at = f.line;
        f.ctx = old;
        f.line = line;
        r.map(|_| ()).map_err(|mut e| {
            e.stack.push((path.file_stem().unwrap_or_default().to_string_lossy().into_owned(), at));
            e
        })
    }
    fn too_deep<T>(&self) -> R<T> {
        err_id("MATLAB:lang:StackOverflow", format!("Out of memory. The likely cause is an infinite recursion within the program. Maximum recursion limit of {MAX_DEPTH} reached."))
    }

    fn user_func(&mut self, n: &str) -> Option<Rc<UserFunc>> {
        let mut e = self.frames.last().unwrap().env.as_ref();
        while let Some(x) = e {
            if let Some(f) = x.func.nested.iter().find(|f| *f.name == *n) {
                let persistent = x.ctx.nested.borrow_mut().entry(Rc::as_ptr(f)).or_default().clone();
                return Some(Rc::new(UserFunc { def: f.clone(), ctx: x.ctx.clone(), persistent, env: Some(x.clone()) }));
            }
            e = x.parent.as_ref();
        }
        if let Some(c) = &self.frames.last().unwrap().ctx {
            if let Some(f) = c.funcs.borrow().get(n) {
                return Some(f.clone());
            }
        }
        self.base_ctx.funcs.borrow().get(n).cloned()
    }
    /// The definition of a function written in the language: the user's, else the library's.
    pub(crate) fn declared(&mut self, n: &str) -> R<Option<Rc<UserFunc>>> {
        if let Some(f) = self.user_func(n) {
            return Ok(Some(f));
        }
        if let Some(p) = self.dir_cache.get(n).cloned() {
            if let FileKind::Func(f) = &*self.load(&p)? {
                return Ok(Some(f.clone()));
            }
        }
        Ok(self.lib.get(n))
    }
    /// Is `n` something that can be called?
    pub fn callable(&mut self, n: &str) -> bool {
        self.user_func(n).is_some() || self.dir_cache.contains_key(n) || self.is_builtin(n)
    }

    // ---- statements ----

    pub fn exec_block(&mut self, b: &Block) -> R<Flow> {
        for s in b {
            if self.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            self.frame().line = s.line;
            let f = self.exec(s)?;
            if crate::classes::destructors_waiting() {
                self.run_destructors();
            }
            if f != Flow::Next {
                return Ok(f);
            }
        }
        Ok(Flow::Next)
    }
    fn exec(&mut self, s: &Stmt) -> R<Flow> {
        match &s.kind {
            StmtKind::Expr(e, print) => {
                if let Expr::Ident(n) = e {
                    if let Some(v) = self.frame().get(n) {
                        if *print {
                            self.display(n, &v);
                        }
                        return Ok(Flow::Next);
                    }
                }
                let v = self.eval_multi(e, 0)?;
                if let Expr::Index(b, _) = e {
                    // obj@Super(...) sets obj, not ans.
                    if matches!(&**b, Expr::Super(m, _) if self.frame().has(m)) {
                        return Ok(Flow::Next);
                    }
                }
                for v in v {
                    self.frame().set(&"ans".into(), v.clone());
                    if *print {
                        self.display("ans", &v);
                    }
                }
            }
            StmtKind::Assign(l, e, print) if l.iter().any(|x| matches!(x, LValue::List(..))) => {
                let mut to = vec![];
                for x in l {
                    match x {
                        LValue::Ignore => to.push(None),
                        LValue::Var(n, a) => to.push(Some((n, self.steps(n, a)?))),
                        LValue::List(n, a) => {
                            let s = self.steps(n, a)?;
                            to.extend(self.targets(n, s).into_iter().map(|s| Some((n, s))));
                        }
                    }
                }
                let vals = self.eval_multi(e, to.len())?;
                if vals.len() < to.len() {
                    return err_id("MATLAB:needMoreRhsOutputs", "Insufficient number of outputs from right hand side of equal sign to satisfy assignment.");
                }
                for (t, v) in to.into_iter().zip(vals) {
                    if let Some((n, s)) = t {
                        self.store(n, &s, v)?;
                    }
                }
                if *print {
                    for x in l {
                        if let LValue::Var(n, _) | LValue::List(n, _) = x {
                            self.display_var(n);
                        }
                    }
                }
            }
            StmtKind::Assign(l, e, print) => {
                if l.len() == 1 {
                    if let LValue::Var(n, acc) = &l[0] {
                        // x(i) = [] deletes elements.
                        if let (Expr::Matrix(r), Some(Accessor::Paren(_))) = (e, acc.last()) {
                            if r.is_empty() {
                                self.delete(n, acc)?;
                                if *print {
                                    self.display_var(n);
                                }
                                return Ok(Flow::Next);
                            }
                        }
                        let v = self.eval_rhs(e)?;
                        self.assign(n, acc, v)?;
                        if *print {
                            self.display_var(n);
                        }
                    } else {
                        self.eval(e)?;
                    }
                    return Ok(Flow::Next);
                }
                let vals = self.eval_multi(e, l.len())?;
                let needed = l.iter().rposition(|x| matches!(x, LValue::Var(..))).map_or(0, |i| i + 1);
                let have = vals.len();
                for (t, v) in l.iter().zip(vals) {
                    if let LValue::Var(n, acc) = t {
                        self.assign(n, acc, v)?;
                        if *print {
                            self.display_var(n);
                        }
                    }
                }
                if have < needed {
                    return if have == 0 { err_id("MATLAB:maxlhs", "Too many output arguments.") } else { err_id("MATLAB:needMoreRhsOutputs", "Insufficient number of outputs from right hand side of equal sign to satisfy assignment.") };
                }
            }
            StmtKind::If(arms, other) => {
                for (c, b) in arms {
                    if self.cond(c)? {
                        return self.exec_block(b);
                    }
                }
                if let Some(b) = other {
                    return self.exec_block(b);
                }
            }
            StmtKind::While(c, b) => {
                while self.cond(c)? {
                    if self.interrupt.load(Ordering::Relaxed) {
                        return err_id("RustLab:interrupt", "Operation terminated by user");
                    }
                    match self.exec_block(b)? {
                        Flow::Break => break,
                        Flow::Return => return Ok(Flow::Return),
                        _ => {}
                    }
                }
            }
            StmtKind::For(var, e, b) => {
                let LValue::Var(n, acc) = var else { return err("Invalid loop variable.") };
                // Integer-step ranges are iterated without materialising them.
                let lazy = match e {
                    Expr::Range(a, s, z) => {
                        let a = self.eval(a)?;
                        let s = match s {
                            Some(s) => self.eval(s)?,
                            None => 1.0.into(),
                        };
                        let z = self.eval(z)?;
                        let plain = |v: &Value| matches!(v, Value::Num(t) if t.class == Class::Double && t.is_scalar() && t.im.is_none());
                        if plain(&a) && plain(&s) && plain(&z) {
                            let (a, s, z) = (a.scalar()?, s.scalar()?, z.scalar()?);
                            if a.fract() == 0.0 && s.fract() == 0.0 && s != 0.0 && z.is_finite() && a.is_finite() {
                                let cnt = ((z - a) / s).floor();
                                let mut k = 0.0;
                                while k <= cnt {
                                    let v: Value = (a + k * s).into();
                                    if acc.is_empty() {
                                        self.frame().set(n, v);
                                    } else {
                                        self.assign(n, acc, v)?;
                                    }
                                    if self.interrupt.load(Ordering::Relaxed) {
                                        return err_id("RustLab:interrupt", "Operation terminated by user");
                                    }
                                    match self.exec_block(b)? {
                                        Flow::Break => break,
                                        Flow::Return => return Ok(Flow::Return),
                                        _ => {}
                                    }
                                    k += 1.0;
                                }
                                if cnt < 0.0 {
                                    self.assign(n, acc, Tensor::new(vec![1, 0], vec![]).into())?;
                                }
                                return Ok(Flow::Next);
                            }
                        }
                        Some(self.range(&a, &s, &z, matches!(e, Expr::Range(_, Some(_), _)))?)
                    }
                    _ => None,
                };
                let v = match lazy {
                    Some(v) => v,
                    None => self.eval(e)?,
                };
                let d = v.dims();
                let rows = d[0];
                let cols: usize = d[1..].iter().product();
                if rows == 0 {
                    return Ok(Flow::Next);
                }
                for c in 0..cols {
                    let pos: Vec<usize> = (c * rows..(c + 1) * rows).collect();
                    let mut nd = d.clone();
                    nd.truncate(1);
                    nd.push(1);
                    let x = index::take(&v, &pos, nd);
                    self.assign(n, acc, x)?;
                    if self.interrupt.load(Ordering::Relaxed) {
                        return err_id("RustLab:interrupt", "Operation terminated by user");
                    }
                    match self.exec_block(b)? {
                        Flow::Break => break,
                        Flow::Return => return Ok(Flow::Return),
                        _ => {}
                    }
                }
            }
            StmtKind::Switch(e, arms, other) => {
                let v = self.eval(e)?;
                if v.numel() != 1 && !v.is_char() {
                    return err("SWITCH expression must be a scalar or a character vector.");
                }
                for (c, b) in arms {
                    let c = self.eval(c)?;
                    let hit = match &c {
                        Value::Cell(items) => items.data.iter().any(|x| self.case_eq(&v, x)),
                        x => self.case_eq(&v, x),
                    };
                    if hit {
                        return self.exec_block(b);
                    }
                }
                if let Some(b) = other {
                    return self.exec_block(b);
                }
            }
            StmtKind::Try(b, name, h) => {
                let (nf, ne, d) = (self.frames.len(), self.ends.len(), self.depth);
                let ctx = self.frame().ctx.clone();
                match self.exec_block(b) {
                    Ok(f) => return Ok(f),
                    Err(e) if e.id == "RustLab:interrupt" || self.quit => return Err(e),
                    Err(e) => {
                        self.frames.truncate(nf);
                        self.ends.truncate(ne);
                        self.depth = d;
                        self.frame().ctx = ctx;
                        if let Some(n) = name {
                            let v = builtins::exception(&e);
                            self.frame().set(n, v);
                        }
                        self.last_error = Some(e);
                        return self.exec_block(h);
                    }
                }
            }
            StmtKind::Global(ns) => {
                for n in ns {
                    let g = self.globals.clone();
                    g.borrow_mut().entry(n.clone()).or_insert_with(Value::empty);
                    let f = self.frame();
                    f.vars.remove(n);
                    f.link(n, g);
                }
            }
            StmtKind::Persistent(ns) => {
                let Some(p) = self.frame().persistent.clone() else {
                    return err("The PERSISTENT declaration is only allowed in a function.");
                };
                for (n, init) in ns {
                    if !p.borrow().contains_key(n) {
                        let v = match init {
                            Some(e) => self.eval(e)?,
                            None => Value::empty(),
                        };
                        p.borrow_mut().insert(n.clone(), v);
                    }
                    self.frame().link(n, p.clone());
                }
            }
            StmtKind::Command(n, args, print) => {
                if self.frame().has(n) {
                    return err(format!("Invalid expression. '{n}' is a variable; use '=' to assign or an operator between the two terms."));
                }
                let a = args.iter().map(|s| Value::from(s.as_str())).collect();
                for v in self.call(n, a, 0)? {
                    self.frame().set(&"ans".into(), v.clone());
                    if *print {
                        self.display("ans", &v);
                    }
                }
            }
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Return => return Ok(Flow::Return),
        }
        Ok(Flow::Next)
    }
    fn cond(&mut self, e: &Expr) -> R<bool> {
        self.eval(e)?.is_true()
    }
    fn display_var(&mut self, n: &Rc<str>) {
        if let Some(v) = self.frame().get(n) {
            self.display(n, &v);
        }
    }
    pub fn display(&mut self, n: &str, v: &Value) {
        if let Value::Obj(_) = v {
            if let Err(e) = self.display_object(n, v) {
                self.warn("RustLab:display", &format!("The value could not be displayed: {}", e.msg));
            }
            return;
        }
        let s = format::display(n, v, &self.fmt);
        self.out(&s);
    }

    // ---- assignment ----

    /// Evaluate the subscripts of an lvalue, giving `end` its meaning.
    fn steps(&mut self, n: &Rc<str>, acc: &[Accessor]) -> R<Vec<Step>> {
        let uses_end = |a: &Accessor| match a {
            Accessor::Paren(v) | Accessor::Brace(v) => v.iter().any(|e| e.has_end()),
            _ => false,
        };
        let last_end = acc.iter().rposition(uses_end);
        let mut cur = if last_end.is_some() { self.frame().get(n) } else { None };
        let mut out = Vec::with_capacity(acc.len());
        for (i, a) in acc.iter().enumerate() {
            let step = match a {
                Accessor::Paren(v) | Accessor::Brace(v) => {
                    let ctx = if uses_end(a) { Some(cur.clone().unwrap_or_else(Value::empty)) } else { None };
                    let args = self.eval_args(v, ctx.as_ref())?;
                    if matches!(a, Accessor::Paren(_)) { Step::Paren(args) } else { Step::Brace(args) }
                }
                Accessor::Field(f) => Step::Field(f.clone()),
                Accessor::Dyn(e) => Step::Field(self.field_name(e)?.as_str().into()),
            };
            if last_end.is_some_and(|l| i < l) {
                cur = cur.and_then(|c| match &step {
                    s => self.step(&c, s, 1).ok().and_then(|v| v.into_iter().next()),
                });
            }
            out.push(step);
        }
        Ok(out)
    }
    /// The single elements a comma-separated-list target stands for.
    fn targets(&mut self, n: &Rc<str>, mut s: Vec<Step>) -> Vec<Vec<Step>> {
        let last = s.pop().unwrap();
        let at = |k: usize| vec![Value::from(k as f64 + 1.0)];
        // Positions chosen by one subscript, given the number of elements.
        let picks = |a: &[Value], n: usize| match a {
            [v] => match index::to_idx(v, 0, 1) {
                Ok(index::Idx::Colon) => Some((0..n).collect::<Vec<_>>()),
                Ok(index::Idx::List(ix, _)) => Some(ix),
                Err(_) => None,
            },
            _ => None,
        };
        let look = |it: &mut Self, s: &[Step]| {
            s.iter().fold(it.frame().get(n), |c, s| {
                let c = c?;
                match s {
                    Step::Paren(a) => index::index(&c, a).ok(),
                    Step::Brace(a) => brace_index(&c, a).ok()?.into_iter().next(),
                    Step::Field(f) => get_field(&c, f).ok()?.into_iter().next(),
                }
            })
        };
        let make = |s: &[Step], end: &[Step]| s.iter().chain(end).cloned().collect::<Vec<_>>();
        match &last {
            Step::Brace(a) => {
                let count = look(self, &s).map_or(0, |v| v.numel());
                if let Some(ix) = picks(a, count) {
                    return ix.into_iter().map(|k| make(&s, &[Step::Brace(at(k))])).collect();
                }
            }
            Step::Field(_) => {
                if let Some(Step::Paren(a)) = s.last() {
                    let outer = &s[..s.len() - 1];
                    let count = look(self, outer).map_or(0, |v| v.numel());
                    if let Some(ix) = picks(a, count) {
                        return ix.into_iter().map(|k| make(outer, &[Step::Paren(at(k)), last.clone()])).collect();
                    }
                } else if let Some(v @ (Value::Struct(_) | Value::Obj(_))) = look(self, &s) {
                    if v.numel() != 1 && !matches!(&v, Value::Obj(o) if o.cls.overloads || !o.cls.parallel.is_empty()) {
                        return (0..v.numel()).map(|k| make(&s, &[Step::Paren(at(k)), last.clone()])).collect();
                    }
                }
            }
            Step::Paren(_) => {}
        }
        s.push(last);
        vec![s]
    }
    pub fn assign(&mut self, n: &Rc<str>, acc: &[Accessor], v: Value) -> R<()> {
        if acc.is_empty() {
            self.frame().set(n, v);
            return Ok(());
        }
        let steps = self.steps(n, acc)?;
        self.store(n, &steps, v)
    }
    fn store(&mut self, n: &Rc<str>, steps: &[Step], v: Value) -> R<()> {
        use crate::classes::Edit;
        let slow = matches!(v, Value::Obj(_)) && !steps.is_empty() || !steps.is_empty() && self.meets_object(n, steps);
        if slow { self.edit_var(n, steps, Edit::Put(v)) } else { self.with_var(n, |cur| assign_into(cur, steps, v)) }
    }
    /// Does the path to the target lead into an object?
    fn meets_object(&mut self, n: &Rc<str>, steps: &[Step]) -> bool {
        let fr = self.frames.last().unwrap();
        match fr.vars.get(n) {
            Some(Value::Obj(_)) => return true,
            Some(Value::Struct(_) | Value::Cell(_) | Value::Map(_)) if steps.len() > 1 => {}
            None if fr.linked.contains_key(n) => {}
            _ => return false,
        }
        let mut cur = fr.get(n);
        for s in steps {
            match &cur {
                Some(Value::Obj(_)) => return true,
                Some(Value::Struct(_) | Value::Cell(_) | Value::Map(_)) => {}
                _ => return false,
            }
            cur = self.step(cur.as_ref().unwrap(), s, 1).ok().filter(|v| v.len() == 1).and_then(|mut v| v.pop());
        }
        false
    }
    fn edit_var(&mut self, n: &Rc<str>, steps: &[Step], e: crate::classes::Edit) -> R<()> {
        // The variable is taken out so that class code can run meanwhile.
        let had = self.frame().has(n);
        let mut v = self.with_taken(n);
        let r = self.edit(&mut v, steps, e);
        if had || r.is_ok() {
            self.frame().set(n, v);
        }
        r
    }
    fn with_taken(&mut self, n: &Rc<str>) -> Value {
        let fr = self.frame();
        if let Some(s) = fr.linked.get(n) {
            return s.borrow_mut().get_mut(n).map_or_else(Value::empty, |v| std::mem::replace(v, Value::empty()));
        }
        fr.vars.get_mut(n).map_or_else(Value::empty, |v| std::mem::replace(v, Value::empty()))
    }
    fn delete(&mut self, n: &Rc<str>, acc: &[Accessor]) -> R<()> {
        let mut steps = self.steps(n, acc)?;
        let Some(Step::Paren(last)) = steps.pop() else { unreachable!() };
        if !self.frame().has(n) {
            return err_id("MATLAB:UndefinedFunction", format!("Unrecognized function or variable '{n}'."));
        }
        let whole: Vec<Step> = steps.iter().cloned().chain([Step::Paren(last.clone())]).collect();
        if self.meets_object(n, &whole) {
            return self.edit_var(n, &whole, crate::classes::Edit::Delete);
        }
        self.with_var(n, |cur| descend(cur, &steps, &mut |t| index::delete(t, &last)))
    }
    /// Mutate a variable in place, leaving it unchanged (or absent) on error.
    fn with_var(&mut self, n: &Rc<str>, f: impl FnOnce(&mut Value) -> R<()>) -> R<()> {
        let fr = self.frame();
        if let Some(s) = fr.linked.get(n) {
            let s = s.clone();
            let mut s = s.borrow_mut();
            return f(s.entry(n.clone()).or_insert_with(Value::empty));
        }
        match fr.vars.get_mut(n) {
            Some(v) => f(v),
            None => {
                let mut v = Value::empty();
                f(&mut v)?;
                fr.vars.insert(n.clone(), v);
                Ok(())
            }
        }
    }

    // ---- expressions ----

    fn eval_rhs(&mut self, e: &Expr) -> R<Value> {
        let mut v = self.eval_multi(e, 1)?;
        if v.is_empty() {
            return err_id("MATLAB:maxlhs", "Too many output arguments.");
        }
        Ok(v.swap_remove(0))
    }

    pub fn eval(&mut self, e: &Expr) -> R<Value> {
        match e {
            Expr::Num(v, _) | Expr::Str(v, _, _) => Ok(v.clone()),
            Expr::Ident(n) => {
                if let Some(v) = self.frame().get(n) {
                    return Ok(v);
                }
                self.eval_first(e)
            }
            Expr::Paren(a) => self.eval(a),
            Expr::Colon => Ok(Value::from(":")),
            Expr::End => {
                let Some((v, k, n)) = self.ends.last() else {
                    return err("The 'end' operator must be used within an array index expression.");
                };
                if let Value::Obj(o) = v {
                    if let Some(m) = o.cls.methods.get("end").cloned() {
                        let a = vec![v.clone(), (*k as f64 + 1.0).into(), (*n as f64).into()];
                        return Ok(self.call_user(&m.func, a, 1)?.into_iter().next().unwrap_or_else(Value::empty));
                    }
                }
                let d = v.dims();
                let r = if *n == 1 {
                    d.iter().product()
                } else if *k + 1 == *n {
                    d.get(*k..).map_or(1, |x| x.iter().product())
                } else {
                    d.get(*k).copied().unwrap_or(1)
                };
                Ok((r as f64).into())
            }
            Expr::Neg(a) => {
                let v = self.eval(a)?;
                self.unary("uminus", &v)
            }
            Expr::Plus(a) => {
                let v = self.eval(a)?;
                if v.is_logical() || v.is_char() { ops::binary(BinOp::Add, &v, &0.0.into()) } else { Ok(v) }
            }
            Expr::Not(a) => {
                let v = self.eval(a)?;
                self.unary("not", &v)
            }
            Expr::Transpose(a, c) => {
                let v = self.eval(a)?;
                self.unary(if *c { "ctranspose" } else { "transpose" }, &v)
            }
            Expr::Binary(op, a, b) => {
                let x = self.eval(a)?;
                let y = self.eval(b)?;
                let r = self.binary(*op, &x, &y);
                if matches!(op, BinOp::MatLDiv | BinOp::MatDiv | BinOp::MatPow) {
                    self.flush_linalg_warning();
                }
                r
            }
            Expr::AndAnd(a, b) => Ok((self.short(a)? && self.short(b)?).into()),
            Expr::OrOr(a, b) => Ok((self.short(a)? || self.short(b)?).into()),
            Expr::Range(a, s, b) => {
                let a = self.eval(a)?;
                let s = match s {
                    Some(s) => self.eval(s)?,
                    None => 1.0.into(),
                };
                let b = self.eval(b)?;
                self.range(&a, &s, &b, matches!(e, Expr::Range(_, Some(_), _)))
            }
            Expr::Matrix(rows) => {
                let mut rs = Vec::with_capacity(rows.len());
                for r in rows {
                    let items = self.eval_args(r, None)?;
                    rs.push(self.concat(1, items)?);
                }
                self.concat(0, rs)
            }
            Expr::Cell(rows) => {
                let mut rs = vec![];
                for r in rows {
                    let items = self.eval_args(r, None)?;
                    let parts: Vec<Value> = items
                        .into_iter()
                        .map(|v| Arr::new(vec![1, 1], vec![v]).into())
                        .collect();
                    if !parts.is_empty() {
                        rs.push(index::concat(1, parts)?);
                    }
                }
                if rs.is_empty() {
                    return Ok(Arr::<Value>::new(vec![0, 0], vec![]).into());
                }
                index::concat(0, rs)
            }
            Expr::Anon(p, body) => {
                let mut cap: Vec<(Rc<str>, Value)> = vec![];
                let f = self.frames.last().unwrap();
                body.idents(&mut |n| {
                    if !p.contains(n) && !cap.iter().any(|c| c.0 == *n) {
                        if let Some(v) = f.get(n) {
                            cap.push((n.clone(), v));
                        }
                    }
                });
                Ok(Value::Func(Rc::new(FuncValue::Anon { params: p.clone(), body: body.clone(), captured: cap, ctx: f.ctx.clone(), env: f.env.clone() })))
            }
            Expr::Handle(n) => {
                // @obj.method keeps the object.
                if let Some((o, m)) = n.split_once('.') {
                    if let Some(v) = self.frame().get(o) {
                        let o: Rc<str> = o.into();
                        let all = Expr::Brace(Box::new(Expr::Ident("varargin".into())), vec![Expr::Colon]);
                        let f = m.split('.').fold(Expr::Ident(o.clone()), |e, m| Expr::Field(Box::new(e), m.into()));
                        let ctx = self.frame().ctx.clone();
                        let body = Rc::new(Expr::Index(Box::new(f), vec![all]));
                        return Ok(Value::Func(Rc::new(FuncValue::Anon { params: vec!["varargin".into()], body, captured: vec![(o, v)], ctx, env: None })));
                    }
                }
                if self.restricted(n) {
                    // Whoever gets the handle may call the method.
                    let all = Expr::Brace(Box::new(Expr::Ident("varargin".into())), vec![Expr::Colon]);
                    let body = Rc::new(Expr::Index(Box::new(Expr::Ident((&**n).into())), vec![all]));
                    let ctx = self.frame().ctx.clone();
                    return Ok(Value::Func(Rc::new(FuncValue::Anon { params: vec!["varargin".into()], body, captured: vec![], ctx, env: None })));
                }
                Ok(self.handle(n))
            }
            _ => self.eval_first(e),
        }
    }
    pub fn handle(&mut self, n: &str) -> Value {
        let f = self.user_func(n);
        Value::Func(Rc::new(FuncValue::Named(n.into(), f)))
    }
    fn short(&mut self, e: &Expr) -> R<bool> {
        let v = self.eval(e)?;
        match &v {
            Value::Num(t) if t.is_scalar() => {
                if t.re[0].is_nan() {
                    return err("NaN values cannot be converted to logicals.");
                }
                Ok(t.re[0] != 0.0)
            }
            Value::Sparse(s) if s.m * s.n == 1 => Ok(!s.re.is_empty()),
            Value::Sym(s) if s.data.len() == 1 => v.is_true(),
            Value::Obj(o) if o.number().is_some_and(|t| t.is_scalar()) => v.is_true(),
            _ => err_id("MATLAB:nonLogicalConditional", "Operands to the logical AND (&&) and OR (||) operators must be convertible to logical scalar values. Use the ANY or ALL functions to reduce operands to logical scalar values."),
        }
    }
    fn eval_first(&mut self, e: &Expr) -> R<Value> {
        let mut v = self.eval_multi(e, 1)?;
        if v.is_empty() {
            return match e {
                Expr::Brace(..) | Expr::Field(..) => err_id("MATLAB:index:expected_one_output_from_expression", "Expected one output from a curly brace or dot indexing expression, but there were 0 results."),
                _ => err_id("MATLAB:maxlhs", "Too many output arguments."),
            };
        }
        Ok(v.swap_remove(0))
    }
    /// Evaluate call arguments, expanding comma-separated lists.
    fn eval_args(&mut self, args: &[Expr], ctx: Option<&Value>) -> R<Vec<Value>> {
        let mut out = Vec::with_capacity(args.len());
        for (k, a) in args.iter().enumerate() {
            match a {
                Expr::Num(v, _) | Expr::Str(v, _, _) => {
                    out.push(v.clone());
                    continue;
                }
                Expr::Colon => {
                    out.push(Value::from(":"));
                    continue;
                }
                _ => {}
            }
            if let Some(c) = ctx {
                self.ends.push((c.clone(), k, args.len()));
            }
            let r = match a {
                Expr::Brace(..) | Expr::Field(..) | Expr::DynField(..) | Expr::Index(..) => self.eval_multi(a, 1).map(|v| out.extend(v)),
                _ => self.eval(a).map(|v| out.push(v)),
            };
            if ctx.is_some() {
                self.ends.pop();
            }
            r?;
        }
        Ok(out)
    }
    fn field_name(&mut self, e: &Expr) -> R<String> {
        let v = self.eval(e)?;
        match v.str_opt() {
            Some(s) => Ok(s),
            // T.(2) is the second variable of a table.
            None if v.is_numeric() && v.scalar().is_ok_and(|x| x >= 1.0 && x.fract() == 0.0) => Ok(format!("#{}", v.scalar()?)),
            None => err("Dynamic structure field names must be strings."),
        }
    }

    /// Evaluate an expression that may yield any number of values.
    pub fn eval_multi(&mut self, e: &Expr, nargout: usize) -> R<Vec<Value>> {
        if self.overloads {
            if let Some(r) = self.overloaded_chain(e, nargout)? {
                return Ok(r);
            }
        }
        match e {
            Expr::Ident(n) => {
                if let Some(v) = self.frame().get(n) {
                    return Ok(vec![v]);
                }
                self.call(n, vec![], nargout)
            }
            Expr::Index(b, args) => {
                if let Some(n) = self.func_name(b) {
                    let a = self.eval_args(args, None)?;
                    self.arg_names.clear();
                    self.arg_names.extend(args.iter().map(|e| if let Expr::Ident(n) = e { Some(n.clone()) } else { None }));
                    return self.call(&n, a, nargout);
                }
                // Method-style calls: map.keys(), ME.getReport()
                if let Expr::Super(m, c) = &**b {
                    let a = self.eval_args(args, None)?;
                    return self.call_super(m, c, a, nargout);
                }
                if let Expr::Field(o, m) = &**b {
                    if let Some(c) = self.class_expr(o)? {
                        let ctx = self.static_value(&c, m);
                        let a = self.eval_args(args, ctx.as_ref())?;
                        return self.static_member(&c, m, Some(a), nargout);
                    }
                    let obj = self.eval(o)?;
                    if let Value::Obj(x) = &obj {
                        if self.has_method(x, m) && self.overloaded(x, "subsref").is_none() {
                            let stat = x.cls.methods.get(m).is_some_and(|f| f.is_static);
                            let mut a = if stat { vec![] } else { vec![obj.clone()] };
                            a.extend(self.eval_args(args, None)?);
                            if stat {
                                let c = x.cls.clone();
                                return self.static_member(&c, m, Some(a), nargout);
                            }
                            return self.call(m, a, nargout);
                        }
                        let f = self.step(&obj, &Step::Field(m.clone()), 1)?;
                        let [f] = &f[..] else {
                            return err(format!("Expected one output from a curly brace or dot indexing expression, but there were {} results.", f.len()));
                        };
                        return self.apply(f.clone(), args, nargout);
                    }
                    if is_method(&obj, m) {
                        let mut a = vec![obj];
                        a.extend(self.eval_args(args, None)?);
                        if matches!(&a[0], Value::Struct(s) if crate::sim::commands::answers(s.cls, m)) {
                            return crate::sim::commands::method(self, m, a);
                        }
                        return self.call(m, a, nargout);
                    }
                    let f = single_field(&obj, m)?;
                    return self.apply(f, args, nargout);
                }
                let base = self.eval(b)?;
                self.apply(base, args, nargout)
            }
            Expr::Brace(b, args) => {
                let base = self.eval(b)?;
                let a = self.eval_args(args, Some(&base))?;
                self.step(&base, &Step::Brace(a), nargout)
            }
            Expr::Field(b, n) => {
                if let Some(f) = self.func_name(e) {
                    return self.call(&f, vec![], nargout);
                }
                if let Some(c) = self.class_expr(b)? {
                    return self.static_member(&c, n, None, nargout);
                }
                let mut out = vec![];
                for base in self.eval_multi(b, 1)? {
                    if let Value::Obj(o) = &base {
                        if self.has_method(o, n) && self.overloaded(o, "subsref").is_none() {
                            if o.cls.methods.get(n).is_some_and(|f| f.is_static) {
                                let c = o.cls.clone();
                                return self.static_member(&c, n, None, nargout);
                            }
                            return self.call(n, vec![base], nargout);
                        }
                        out.extend(self.step(&base, &Step::Field(n.clone()), nargout.max(1))?);
                        continue;
                    }
                    if is_method(&base, n) {
                        if matches!(&base, Value::Struct(s) if crate::sim::commands::answers(s.cls, n)) {
                            return crate::sim::commands::method(self, n, vec![base]);
                        }
                        return self.call(n, vec![base], nargout);
                    }
                    out.extend(get_field(&base, n)?);
                }
                Ok(out)
            }
            Expr::DynField(b, n) => {
                let base = self.eval(b)?;
                let n = self.field_name(n)?;
                if let Value::Obj(o) = &base {
                    if self.has_method(o, &n) && self.overloaded(o, "subsref").is_none() {
                        return self.call(&n, vec![base], nargout);
                    }
                }
                self.step(&base, &Step::Field(n.as_str().into()), 1)
            }
            Expr::Super(m, c) => self.call_super(m, c, vec![], nargout),
            _ => Ok(vec![self.eval(e)?]),
        }
    }
    fn apply(&mut self, base: Value, args: &[Expr], nargout: usize) -> R<Vec<Value>> {
        match &base {
            Value::Func(_) => {
                let a = self.eval_args(args, None)?;
                self.call_value(&base, a, nargout)
            }
            _ => {
                let a = self.eval_args(args, Some(&base))?;
                self.step(&base, &Step::Paren(a), nargout)
            }
        }
    }
    /// Full name when `e` is a dotted name that does not start at a variable.
    fn dotted_name(&mut self, e: &Expr) -> Option<String> {
        match e {
            Expr::Ident(n) => (!self.frame().has(n)).then(|| n.to_string()),
            Expr::Field(b, n) => self.dotted_name(b).map(|b| format!("{b}.{n}")),
            _ => None,
        }
    }
    /// The class an expression names, as in `Class.member`.
    fn class_expr(&mut self, e: &Expr) -> R<Option<Rc<crate::classes::ClassDef>>> {
        if !matches!(e, Expr::Ident(_) | Expr::Field(..)) {
            return Ok(None);
        }
        let Some(n) = self.dotted_name(e) else { return Ok(None) };
        if let Some(c) = self.class(&n)? {
            return Ok(Some(c));
        }
        for p in self.imported(&n) {
            if let Some(c) = self.class(&p)? {
                return Ok(Some(c));
            }
        }
        Ok(None)
    }
    /// Full names `n` may stand for after `import`.
    fn imported(&mut self, n: &str) -> Vec<String> {
        self.frame()
            .imports
            .iter()
            .filter_map(|i| match i.strip_suffix(".*") {
                Some(p) => Some(format!("{p}.{n}")),
                None => i.ends_with(&format!(".{n}")).then(|| i.clone()),
            })
            .collect()
    }
    /// A constant whose size gives `end` a meaning in `Class.Constant(end)`.
    fn static_value(&mut self, c: &Rc<crate::classes::ClassDef>, m: &str) -> Option<Value> {
        if c.methods.contains_key(m) {
            return None;
        }
        self.static_member(c, m, None, 1).ok()?.pop()
    }
    /// Hand a whole chain of accesses to a class that overloads `subsref`.
    fn overloaded_chain(&mut self, e: &Expr, nargout: usize) -> R<Option<Vec<Value>>> {
        let mut chain = vec![];
        let mut root = e;
        loop {
            match root {
                Expr::Index(b, _) | Expr::Brace(b, _) | Expr::Field(b, _) | Expr::DynField(b, _) => {
                    chain.push(root);
                    root = b;
                }
                _ => break,
            }
        }
        let (Expr::Ident(n), false) = (root, chain.is_empty()) else { return Ok(None) };
        let Some(v @ Value::Obj(_)) = self.frame().get(n) else { return Ok(None) };
        let Value::Obj(o) = &v else { unreachable!() };
        let Some(f) = self.overloaded(o, "subsref") else { return Ok(None) };
        let mut steps = vec![];
        for x in chain.into_iter().rev() {
            steps.push(match x {
                Expr::Index(b, a) | Expr::Brace(b, a) => {
                    let ctx = if a.iter().any(|e| e.has_end()) { Some(self.eval(b)?) } else { None };
                    let a = self.eval_args(a, ctx.as_ref())?;
                    if matches!(x, Expr::Index(..)) { Step::Paren(a) } else { Step::Brace(a) }
                }
                Expr::Field(_, n) => Step::Field(n.clone()),
                Expr::DynField(_, n) => Step::Field(self.field_name(n)?.as_str().into()),
                _ => unreachable!(),
            });
        }
        self.call_user(&f, vec![v, crate::classes::subs_struct(&steps)], nargout).map(Some)
    }
    fn case_eq(&mut self, v: &Value, c: &Value) -> bool {
        if matches!(v, Value::Sym(_)) || matches!(c, Value::Sym(_)) {
            return crate::sym::same(v, c);
        }
        if matches!(v, Value::Obj(_)) || matches!(c, Value::Obj(_)) {
            return self.binary(BinOp::Eq, v, c).and_then(|r| r.is_true()).unwrap_or(false);
        }
        case_eq(v, c)
    }
    pub(crate) fn index_value(&mut self, base: &Value, a: &[Value]) -> R<Value> {
        if let Value::Map(m) = base {
            let m = m.borrow();
            let k = m.key(a.first().ok_or_else(|| MError::new("", "Specify a key to index a containers.Map object."))?)?;
            return m.map.get(&k).cloned().ok_or_else(|| MError::new("MATLAB:Containers:Map:NoKey", "The specified key is not present in this container."));
        }
        index::index(base, a)
    }
    /// If the expression names a function (not a variable), return its full name.
    fn func_name(&mut self, e: &Expr) -> Option<Rc<str>> {
        match e {
            Expr::Ident(n) if !self.frame().has(n) => Some(n.clone()),
            Expr::Field(..) => {
                let full = self.dotted_name(e)?;
                let known = |s: &Self, n: &str| s.builtins.contains_key(n) || s.dir_cache.contains_key(n) || s.classes.contains_key(n) || Self::is_lib_class(n);
                if known(self, &full) {
                    return Some(full.into());
                }
                self.imported(&full).into_iter().find(|n| known(self, n)).map(|n| n.into())
            }
            _ => None,
        }
    }

    // ---- calls ----

    pub fn call(&mut self, n: &str, args: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
        if let Some(f) = self.user_func(n) {
            if f.ctx.lib && args.iter().any(|a| matches!(a, Value::Obj(o) if o.cls.methods.contains_key(n))) {
                if let Some(r) = self.dispatch(n, &args, nargout)? {
                    return Ok(r);
                }
            }
            return self.call_user(&f, args, nargout);
        }
        if args.iter().any(|a| matches!(a, Value::Obj(_))) {
            if let Some(r) = self.dispatch(n, &args, nargout)? {
                return Ok(r);
            }
        }
        if let Some(p) = self.dir_cache.get(n).cloned() {
            return match &*self.load(&p)? {
                FileKind::Func(f) => self.call_user(f, args, nargout),
                FileKind::Script(s, ctx) => {
                    if !args.is_empty() {
                        return err(format!("Attempt to execute SCRIPT {n} as a function."));
                    }
                    self.exec_script(&p, s, ctx).map(|_| vec![])
                }
                FileKind::Class(c) => self.construct(c, args).map(|v| vec![v]),
                FileKind::Mex => builtins::mex::call(self, &p, args, nargout),
            };
        }
        if let Some(c) = self.class(n)? {
            return self.construct(&c, args).map(|v| vec![v]);
        }
        if matches!(n, "methods" | "properties" | "events" | "enumeration" | "metaclass" | "meta.class.fromName") {
            if let Some(c) = args.first().and_then(|v| v.str_opt()) {
                return self.class_function(if n.starts_with("meta") { "metaclass" } else { n }, &c, nargout);
            }
        }
        self.call_builtin(n, args, nargout)
    }
    fn range(&mut self, a: &Value, s: &Value, b: &Value, step: bool) -> R<Value> {
        if [a, s, b].iter().any(|v| matches!(v, Value::Obj(_))) {
            let args = if step { vec![a.clone(), s.clone(), b.clone()] } else { vec![a.clone(), b.clone()] };
            if let Some(r) = self.dispatch("colon", &args, 1)? {
                return Ok(r.into_iter().next().unwrap_or_else(Value::empty));
            }
        }
        make_range(a, s, b)
    }
    /// Call a function of the program itself, passing over the user's own.
    pub fn call_builtin(&mut self, n: &str, args: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
        if args.iter().any(|a| matches!(a, Value::Sym(_))) {
            if let Some(mut r) = crate::sym::function(self, n, &args, nargout)? {
                r.truncate(nargout.max(1));
                self.flush_linalg_warning();
                return Ok(r);
            }
        }
        if let Some(b) = self.builtins.get(n).copied() {
            let mut args = args;
            if args.iter().any(|a| matches!(a, Value::Sparse(_))) {
                if let Some(r) = crate::sparse::function(self, n, &args, nargout)? {
                    self.flush_linalg_warning();
                    return Ok(r);
                }
                if !crate::sparse::aware(n) {
                    args = args.into_iter().map(crate::sparse::to_full).collect::<R<_>>()?;
                }
            }
            if matches!(n, "sprintf" | "fprintf" | "strcat" | "strjoin" | "num2str" | "error" | "warning" | "title" | "xlabel" | "ylabel" | "text" | "compose") {
                for v in &mut args {
                    if matches!(v, Value::Obj(o) if o.cls.methods.contains_key("cellstr")) {
                        *v = self.call("string", vec![v.clone()], 1)?.remove(0);
                    }
                }
            }
            let graphic = args.iter().any(|a| matches!(a, Value::Obj(_))) && builtins::ui::takes_handles(n);
            if graphic {
                builtins::ui::unwrap_args(&mut args);
            }
            // A bug in one function must not take the session and its data down.
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b(self, args, nargout)));
            let mut r = r.unwrap_or_else(|p| {
                let m = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                err_id("RustLab:internal", format!("Internal error in '{n}': {m}"))
            })?;
            r.truncate(nargout.max(1));
            if nargout > 0 && Interp::makes_handles(n) && !r.is_empty() {
                let k = (n.starts_with("contour") as usize).min(r.len() - 1);
                r[k] = self.wrap_handles(std::mem::replace(&mut r[k], Value::empty()))?;
            }
            return Ok(r);
        }
        if let Some(f) = self.lib.get(n) {
            return self.call_user(&f, args, nargout);
        }
        if let Some((c, m)) = n.rsplit_once('.') {
            if let Some(c) = self.class(c)? {
                return self.static_member(&c, m, Some(args), nargout);
            }
        }
        for p in self.imported(n) {
            if self.dir_cache.contains_key(&p) || self.class(&p)?.is_some() {
                return self.call(&p, args, nargout);
            }
        }
        if self.frame().missing.iter().any(|p| **p == *n) {
            return err_id("MATLAB:minrhs", "Not enough input arguments.");
        }
        if let Some(r) = crate::sim::serve(self, n, &args) {
            return r;
        }
        err_id("MATLAB:UndefinedFunction", format!("Unrecognized function or variable '{n}'."))
    }
    /// Call a function handle, or a function given by name.
    pub fn call_value(&mut self, f: &Value, args: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
        let fv = match f {
            Value::Func(f) => f.clone(),
            v => match v.str_opt() {
                Some(s) => return self.call(&s, args, nargout),
                None => return err("Input must be a function handle or function name."),
            },
        };
        match &*fv {
            FuncValue::Named(_, Some(u)) => self.call_user(u, args, nargout),
            FuncValue::Named(n, None) => self.call(n, args, nargout),
            FuncValue::Anon { params, body, captured, ctx, env } => {
                if self.depth >= MAX_DEPTH {
                    return self.too_deep();
                }
                let variadic = params.last().is_some_and(|p| &**p == "varargin");
                if args.len() > params.len() && !variadic {
                    return err_id("MATLAB:TooManyInputs", "Too many input arguments.");
                }
                let mut fr = Frame { name: "anonymous function".into(), ctx: ctx.clone(), env: env.clone(), line: 1, ..Default::default() };
                for (n, v) in captured {
                    fr.vars.insert(n.clone(), v.clone());
                }
                bind(&mut fr, params, args, variadic);
                self.frames.push(fr);
                self.depth += 1;
                let ends = std::mem::take(&mut self.ends);
                let r = self.eval_multi(body, nargout);
                self.ends = ends;
                self.depth -= 1;
                self.frames.pop();
                r
            }
        }
    }
    /// Call and require exactly one result.
    pub fn call1(&mut self, f: &Value, args: Vec<Value>) -> R<Value> {
        let mut r = self.call_value(f, args, 1)?;
        if r.is_empty() {
            return err_id("MATLAB:maxlhs", "Too many output arguments.");
        }
        Ok(r.swap_remove(0))
    }
    pub fn call_user(&mut self, f: &Rc<UserFunc>, args: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
        self.call_with(f, args, nargout, vec![])
    }
    /// Call a function whose workspace already holds the variables `preset`.
    pub(crate) fn call_with(&mut self, f: &Rc<UserFunc>, mut args: Vec<Value>, nargout: usize, preset: Vec<(Rc<str>, Value)>) -> R<Vec<Value>> {
        if self.depth >= MAX_DEPTH {
            return self.too_deep();
        }
        let d = &f.def;
        let (mut count, mut gap) = (args.len(), 0);
        let mut variadic = d.params.last().is_some_and(|p| &**p == "varargin");
        if !d.checks.is_empty() {
            self.gap = 0;
            (args, count) = self.name_values(d, args).map_err(|e| MError { msg: format!("Error using {}\n{}", d.name, e.msg), ..e })?;
            gap = std::mem::take(&mut self.gap);
            variadic |= d.checks.iter().any(|b| b.kind == ArgKind::Repeating);
        }
        let varout = d.outs.last().is_some_and(|p| &**p == "varargout");
        if args.len() > d.params.len() && !variadic {
            return err_id("MATLAB:TooManyInputs", format!("Error using {}\nToo many input arguments.", d.name));
        }
        if nargout > d.outs.len() && !varout {
            return err_id("MATLAB:TooManyOutputs", format!("Error using {}\nToo many output arguments.", d.name));
        }
        let mut fr = Frame { name: d.name.to_string(), ctx: Some(f.ctx.clone()), persistent: Some(f.persistent.clone()), ..Default::default() };
        fr.arg_names = std::mem::take(&mut self.arg_names);
        fr.vars.insert(NARGIN.into(), (count as f64).into());
        fr.vars.insert(NARGOUT.into(), (nargout as f64).into());
        if f.env.is_some() || !d.nested.is_empty() {
            self.share(f, &mut fr);
        }
        if variadic && !d.checks.is_empty() {
            repeat(&mut fr, d, args)?;
        } else {
            bind(&mut fr, &d.params, args, variadic);
        }
        if gap > 0 {
            for p in &d.params[count..count + gap] {
                fr.vars.remove(p);
                fr.missing.push(p.clone());
            }
        }
        for (n, v) in preset {
            fr.set(&n, v);
        }
        self.frames.push(fr);
        self.depth += 1;
        let ends = std::mem::take(&mut self.ends);
        let r = match if d.checks.is_empty() { Ok(()) } else { self.check_arguments(d) } {
            Ok(()) => self.exec_block(&d.body),
            Err(e) => Err(e),
        };
        self.ends = ends;
        self.depth -= 1;
        let fr = self.frames.pop().unwrap();
        if !d.nested.is_empty() {
            // Handles to nested functions keep the workspace alive; cleanup must not wait for them.
            if let Some(e) = &fr.env {
                let done: Vec<Value> = {
                    let mut s = e.scope.borrow_mut();
                    let k: Vec<Rc<str>> = s.iter().filter(|(_, v)| v.class_name() == "onCleanup").map(|x| x.0.clone()).collect();
                    k.iter().filter_map(|k| s.remove(k)).collect()
                };
                drop(done);
            }
        }
        if let Err(mut e) = r {
            if !f.ctx.lib {
                e.stack.push((d.name.to_string(), fr.line));
            }
            return Err(e);
        }
        let mut out = vec![];
        let fixed = d.outs.len() - varout as usize;
        for n in &d.outs[..fixed] {
            if out.len() >= nargout.max(1) {
                break;
            }
            match fr.get(n) {
                Some(v) => out.push(v),
                None if out.len() < nargout => {
                    let mut e = MError::new("MATLAB:unassignedOutputs", format!("Output argument \"{n}\" (and possibly others) not assigned a value in the execution with \"{}\" function.", d.name));
                    if !f.ctx.lib {
                        e.stack.push((d.name.to_string(), fr.line));
                    }
                    return Err(e);
                }
                None => break,
            }
        }
        for x in d.checks.iter().filter(|b| b.kind == ArgKind::Output).flat_map(|b| &b.decls) {
            if let Some(i) = d.outs.iter().position(|o| *o == x.name).filter(|i| *i < out.len()) {
                self.frames.push(Frame { name: d.name.to_string(), ctx: Some(f.ctx.clone()), ..Default::default() });
                let r = self.validate(x, out[i].clone());
                self.frames.pop();
                out[i] = r.map_err(|e| MError { msg: format!("Error using {}\nInvalid output argument '{}'. {}", d.name, x.name, e.msg), ..e })?;
            }
        }
        if varout && out.len() == fixed {
            if let Some(Value::Cell(c)) = fr.get("varargout") {
                out.extend(c.data.iter().take(nargout.max(1).saturating_sub(out.len())).cloned());
            }
        }
        Ok(out)
    }
    /// Link the variables a nested function shares with the functions around it.
    fn share(&mut self, f: &Rc<UserFunc>, fr: &mut Frame) {
        let d = &f.def;
        let mut chain = vec![];
        let mut e = f.env.as_ref();
        while let Some(x) = e {
            chain.push(x.clone());
            e = x.parent.as_ref();
        }
        let own = |n: &Rc<str>| d.params.contains(n) || d.outs.contains(n);
        for x in &chain {
            for n in &x.func.vars {
                if !own(n) {
                    // The outermost function that uses a name holds it.
                    fr.linked.insert(n.clone(), x.scope.clone());
                }
            }
        }
        for x in chain.iter().rev() {
            for (n, s) in x.alias.borrow().iter().filter(|x| !own(x.0)) {
                fr.linked.insert(n.clone(), s.clone());
            }
        }
        if d.nested.is_empty() {
            fr.env = f.env.clone();
            return;
        }
        let scope = Scope::default();
        for n in &d.vars {
            if own(n) || !fr.linked.contains_key(n) {
                fr.linked.insert(n.clone(), scope.clone());
            }
        }
        // Names that live further out must be reached through this function too.
        fr.env = Some(Rc::new(Env { func: d.clone(), scope, alias: Default::default(), parent: f.env.clone(), ctx: f.ctx.clone() }));
    }
}

pub const NARGIN: &str = "#nargin";
pub const NARGOUT: &str = "#nargout";

/// Library functions written in the language itself.
const LIBS: &[&str] = &[
    include_str!("builtins/lib/base.m"),
    include_str!("sim/lib.m"),
    include_str!("builtins/lib/data.m"),
    include_str!("builtins/lib/vision.m"),
    include_str!("builtins/lib/files.m"),
    include_str!("builtins/lib/sparse.m"),
    include_str!("builtins/lib/control.m"),
    include_str!("builtins/lib/control2.m"),
    include_str!("builtins/lib/ident.m"),
    include_str!("builtins/lib/signal.m"),
    include_str!("builtins/lib/signal2.m"),
    include_str!("builtins/lib/image.m"),
    include_str!("builtins/lib/stats.m"),
    include_str!("builtins/lib/learn.m"),
    include_str!("builtins/lib/optim.m"),
    include_str!("builtins/lib/optim2.m"),
    include_str!("builtins/lib/deep.m"),
    include_str!("builtins/lib/simtypes.m"),
    include_str!("builtins/lib/charts.m"),
    include_str!("builtins/lib/comm.m"),
    include_str!("builtins/lib/aero.m"),
    include_str!("builtins/lib/radar.m"),
    include_str!("builtins/lib/comm2.m"),
    include_str!("builtins/lib/dialogs.m"),
];
/// Functions of every library file. The files are parsed when first used.
pub struct Library {
    index: HashMap<&'static str, usize>,
    files: Vec<Option<Rc<FileCtx>>>,
}
impl Library {
    fn new() -> Self {
        let mut index = HashMap::new();
        for (k, src) in LIBS.iter().enumerate() {
            for l in src.lines().filter_map(|l| l.strip_prefix("function ")) {
                let head = l.split(['%', ';']).next().unwrap();
                // `[a, b] = name(...)`, `a = name(...)` or `name(...)`
                let head = match head.split_once('=') {
                    Some((a, b)) if !a.contains('(') => b,
                    _ => head,
                };
                let n = head.trim();
                index.insert(&n[..n.find(['(', ',', ' ']).unwrap_or(n.len())], k);
            }
        }
        Library { index, files: vec![None; LIBS.len()] }
    }
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        // A trailing underscore marks helpers.
        self.index.keys().copied().filter(|n| !n.ends_with('_'))
    }
    fn get(&mut self, n: &str) -> Option<Rc<UserFunc>> {
        #[cfg(test)]
        LIBS.iter().for_each(|s| drop(parse(s).expect("the library must parse")));
        let k = *self.index.get(n)?;
        let ctx = self.files[k].get_or_insert_with(|| {
            let ctx = Rc::new(FileCtx { lib: true, ..Default::default() });
            let (funcs, _) = split_program(parse(LIBS[k]).unwrap_or_else(|e| panic!("library file {k}: {}", e.msg)), &ctx);
            for f in funcs {
                ctx.funcs.borrow_mut().insert(f.def.name.clone(), f);
            }
            ctx
        });
        let f = ctx.funcs.borrow().get(n).cloned();
        f
    }
}
/// The first function defined in `src`, able to call the others there.
pub fn function_from(src: &str) -> R<Value> {
    let ctx = Rc::new(FileCtx::default());
    let (funcs, _) = split_program(parse(src)?, &ctx);
    for f in &funcs {
        ctx.funcs.borrow_mut().insert(f.def.name.clone(), f.clone());
    }
    match funcs.first() {
        Some(f) => Ok(Value::Func(Rc::new(FuncValue::Named(f.def.name.clone(), Some(f.clone()))))),
        None => err("The text must define a function."),
    }
}
fn split_program(p: Program, ctx: &Rc<FileCtx>) -> (Vec<Rc<UserFunc>>, Block) {
    let funcs = p.funcs.into_iter().map(|def| Rc::new(UserFunc { def: Rc::new(def), ctx: ctx.clone(), persistent: Default::default(), env: None })).collect();
    (funcs, p.stmts)
}

fn bind(fr: &mut Frame, params: &[Rc<str>], args: Vec<Value>, variadic: bool) {
    let fixed = params.len() - variadic as usize;
    fr.missing = params[args.len().min(fixed)..fixed].to_vec();
    let mut it = args.into_iter();
    for p in &params[..fixed] {
        match it.next() {
            Some(v) => {
                if &**p != "~" {
                    fr.set(p, v);
                }
            }
            None => break,
        }
    }
    if variadic {
        let rest: Vec<Value> = it.collect();
        let d = if rest.is_empty() { vec![0, 0] } else { vec![1, rest.len()] };
        fr.vars.insert("varargin".into(), Arr::new(d, rest).into());
    }
}

/// Hand out arguments when some parameters repeat: each of those becomes a cell array.
fn repeat(fr: &mut Frame, d: &FuncDef, args: Vec<Value>) -> R<()> {
    let rep: Vec<&Rc<str>> = d.checks.iter().filter(|b| b.kind == ArgKind::Repeating).flat_map(|b| &b.decls).map(|d| &d.name).collect();
    let named = d.params.iter().filter(|p| d.checks.iter().flat_map(|b| &b.decls).any(|x| x.name == **p && x.field.is_some())).count();
    let fixed = d.params.len() - rep.len().max(if rep.is_empty() { 1 } else { 0 }) - named;
    if rep.is_empty() {
        bind(fr, &d.params, args, true);
        return Ok(());
    }
    let mut args = args;
    let tail = args.split_off(args.len() - named);
    let more = args.split_off(fixed.min(args.len()));
    bind(fr, &d.params[..fixed], args, false);
    if more.len() % rep.len() != 0 {
        return err_id("MATLAB:minrhs", format!("Error using {}\nInvalid argument list. The repeating arguments must be given in groups of {}.", d.name, rep.len()));
    }
    for (k, n) in rep.iter().enumerate() {
        fr.set(n, Value::cell_row(more.iter().skip(k).step_by(rep.len()).cloned().collect()));
    }
    for (p, v) in d.params[d.params.len() - named..].iter().zip(tail) {
        fr.set(p, v);
    }
    Ok(())
}
fn make_range(a: &Value, s: &Value, b: &Value) -> R<Value> {
    if [a, s, b].iter().any(|v| matches!(v, Value::Sym(_))) {
        let num = |v: &Value| if let Value::Sym(m) = v { crate::sym::subs_index(m) } else { Ok(v.clone()) };
        return crate::sym::to_sym(&make_range(&num(a)?, &num(s)?, &num(b)?)?);
    }
    let mut class = Class::Double;
    for v in [a, s, b] {
        let t = v.tensor()?;
        if t.class.is_int() || t.class == Class::Single {
            class = t.class;
        }
        if t.re.is_empty() {
            return Ok(Tensor::new(vec![1, 0], vec![]).into());
        }
    }
    let t = ops::range(a.scalar()?, s.scalar()?, b.scalar()?)?;
    Ok(if class == Class::Double { t } else { t.fit_class(class) }.into())
}

fn case_eq(v: &Value, c: &Value) -> bool {
    match (v.str_opt(), c.str_opt()) {
        (Some(a), Some(b)) => a == b,
        (None, None) => match (v, c) {
            (Value::Num(a), Value::Num(b)) => b.re.len() == 1 && a.re.len() == 1 && a.re[0] == b.re[0],
            _ => false,
        },
        _ => false,
    }
}

fn is_method(v: &Value, m: &str) -> bool {
    match v {
        Value::Map(_) => matches!(m, "keys" | "values" | "isKey" | "remove" | "length"),
        Value::Struct(s) => s.cls == Some("MException") && matches!(m, "getReport" | "throw" | "rethrow") || crate::sim::commands::answers(s.cls, m),
        _ => false,
    }
}
pub(crate) fn brace_index(v: &Value, a: &[Value]) -> R<Vec<Value>> {
    match v {
        Value::Cell(c) => {
            let idx = index::to_idxs(a)?;
            let (pos, _) = index::resolve_get(&c.dims, &idx)?;
            Ok(pos.iter().map(|p| c.data[*p].clone()).collect())
        }
        // s{i} on a string array yields a char vector.
        Value::Str(c) => {
            let idx = index::to_idxs(a)?;
            let (pos, _) = index::resolve_get(&c.dims, &idx)?;
            Ok(pos.iter().map(|p| Value::from(c.data[*p].as_str())).collect())
        }
        Value::Struct(s) if crate::sim::commands::answers(s.cls, "getElement") && a.len() == 1 => Ok(vec![crate::sim::commands::pick(s, &a[0])?]),
        _ => err_id("MATLAB:cellRefFromNonCell", "Brace indexing is not supported for variables of this type."),
    }
}
pub fn get_field(v: &Value, n: &str) -> R<Vec<Value>> {
    match v {
        Value::Struct(s) => match s.key(n) {
            Some(i) => Ok(s.elems.data.iter().map(|e| e[i].clone()).collect()),
            None => err_id("MATLAB:nonExistentField", format!("Unrecognized field name \"{n}\".")),
        },
        Value::Map(m) => {
            let m = m.borrow();
            match n {
                "Count" => Ok(vec![(m.map.len() as f64).into()]),
                "KeyType" => Ok(vec![Value::from(m.key_type.as_str())]),
                "ValueType" => Ok(vec![Value::from(m.value_type.as_str())]),
                _ => err(format!("Unrecognized method, property, or field '{n}' for class 'containers.Map'.")),
            }
        }
        _ => err_id("MATLAB:structRefFromNonStruct", "Dot indexing is not supported for variables of this type."),
    }
}
fn single_field(v: &Value, n: &str) -> R<Value> {
    let mut f = get_field(v, n)?;
    match f.len() {
        1 => Ok(f.swap_remove(0)),
        k => err(format!("Expected one output from a curly brace or dot indexing expression, but there were {k} results.")),
    }
}

/// Walk to the value addressed by `steps`, creating containers on the way, and apply `f`.
pub(crate) fn descend(base: &mut Value, steps: &[Step], f: &mut dyn FnMut(&mut Value) -> R<()>) -> R<()> {
    let Some(s) = steps.first() else { return f(base) };
    let fresh = matches!(base, Value::Num(t) if t.re.is_empty());
    match s {
        Step::Field(n) => {
            if fresh {
                *base = StructArr::new().into();
            }
            let Value::Struct(st) = base else {
                return err_id("MATLAB:structAssToNonStruct", "Unable to perform assignment because dot indexing is not supported for variables of this type.");
            };
            let st = Rc::make_mut(st);
            if st.elems.data.is_empty() {
                st.elems = Arr::new(vec![1, 1], vec![vec![Value::empty(); st.keys.len()]]);
            }
            if st.elems.data.len() != 1 {
                return err("Scalar structure required for this assignment.");
            }
            let existed = st.key(n).is_some();
            let k = st.add_key(n);
            let r = descend(&mut st.elems.data[0][k], &steps[1..], f);
            if r.is_err() && !existed {
                st.keys.pop();
                st.elems.data[0].pop();
            }
            r
        }
        Step::Brace(a) => {
            if fresh {
                *base = Arr::<Value>::new(vec![0, 0], vec![]).into();
            }
            if let Value::Str(_) = base {
                let mut t = Value::from(brace_index(base, a)?[0].str()?.as_str());
                descend(&mut t, &steps[1..], f)?;
                return index::assign(base, a, &Value::string(t.str()?));
            }
            if !matches!(base, Value::Cell(_)) {
                return err_id("MATLAB:cellAssToNonCell", "Unable to perform assignment because brace indexing is not supported for variables of this type.");
            }
            let p = one_pos(base, a, &|b, a| index::assign(b, a, &Arr::new(vec![1, 1], vec![Value::empty()]).into()))?;
            let Value::Cell(c) = base else { unreachable!() };
            descend(&mut Rc::make_mut(c).data[p], &steps[1..], f)
        }
        Step::Paren(a) => {
            if let Value::Map(m) = base {
                let k = m.borrow().key(&a[0])?;
                let mut v = m.borrow().map.get(&k).cloned().unwrap_or_else(Value::empty);
                descend(&mut v, &steps[1..], f)?;
                m.borrow_mut().map.insert(k, v);
                return Ok(());
            }
            if fresh {
                *base = match steps.get(1) {
                    Some(Step::Field(_)) => StructArr { keys: vec![], elems: Arr::new(vec![0, 0], vec![]), cls: None }.into(),
                    _ => Arr::<Value>::new(vec![0, 0], vec![]).into(),
                };
            }
            match (&*base, steps.get(1)) {
                (Value::Struct(_), Some(Step::Field(_))) => {
                    let p = one_pos(base, a, &|b, a| {
                        let Value::Struct(s) = &*b else { unreachable!() };
                        let e = StructArr { keys: s.keys.clone(), elems: Arr::new(vec![1, 1], vec![vec![Value::empty(); s.keys.len()]]), cls: s.cls };
                        index::assign(b, a, &e.into())
                    })?;
                    let Value::Struct(s) = base else { unreachable!() };
                    let s = Rc::make_mut(s);
                    let Some(Step::Field(n)) = steps.get(1) else { unreachable!() };
                    let k = s.add_key(n);
                    descend(&mut s.elems.data[p][k], &steps[2..], f)
                }
                _ => err("()-indexing must appear last in an index expression."),
            }
        }
    }
}
/// Position of a single addressed element, growing the container when needed.
fn one_pos(base: &mut Value, a: &[Value], grow: &dyn Fn(&mut Value, &[Value]) -> R<()>) -> R<usize> {
    let find = |b: &Value| -> R<Option<usize>> {
        let idx = index::to_idxs(a)?;
        Ok(match index::resolve_get(&b.dims(), &idx) {
            Ok((p, _)) if p.len() == 1 => Some(p[0]),
            Ok(_) => return err("Expected one output from a curly brace or dot indexing expression, but the subscript selects several elements."),
            Err(_) => None,
        })
    };
    if let Some(p) = find(base)? {
        return Ok(p);
    }
    grow(base, a)?;
    find(base)?.ok_or_else(|| MError::new("MATLAB:badsubscript", "Invalid subscript."))
}

pub(crate) fn assign_into(base: &mut Value, steps: &[Step], v: Value) -> R<()> {
    // Trailing () is a slice store; everything else addresses exactly one slot.
    if let Some(Step::Paren(a)) = steps.last() {
        return descend(base, &steps[..steps.len() - 1], &mut |t| index::assign(t, a, &v));
    }
    let mut v = Some(v);
    descend(base, steps, &mut |t| {
        *t = v.take().unwrap();
        Ok(())
    })
}
