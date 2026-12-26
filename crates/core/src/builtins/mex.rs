//! Functions written in C or C++: `mex` compiles them with the compiler of the
//! computer, and calls carry arrays over and back. The mx and mex functions are
//! compiled into every such file (see mex/glue.c), so nothing else is needed.
use super::*;
use crate::sparse::Csc;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

pub mod block;

/// Extension of compiled files. Not MATLAB's own, whose files need its libraries.
pub const EXT: &str = "mexrl";
pub(crate) const HEADERS: [(&str, &str); 10] = [
    ("mex.h", include_str!("mex/mex.h")),
    ("matrix.h", include_str!("mex/matrix.h")),
    ("tmwtypes.h", include_str!("mex/tmwtypes.h")),
    ("simstruc.h", include_str!("mex/simstruc.h")),
    ("simulink.c", include_str!("mex/simulink.c")),
    ("cg_sfun.h", include_str!("mex/cg_sfun.h")),
    ("mex.hpp", include_str!("mex/mex.hpp")),
    ("mexAdapter.hpp", include_str!("mex/mexAdapter.hpp")),
    ("MatlabDataArray.hpp", include_str!("mex/MatlabDataArray.hpp")),
    ("rl_data.hpp", include_str!("mex/rl_data.hpp")),
];
pub(crate) const GLUE: &str = include_str!("mex/glue.c");

// ---- shared libraries ----

#[cfg(unix)]
pub(crate) mod os {
    use super::*;
    extern "C" {
        fn dlopen(p: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(h: *mut c_void, n: *const c_char) -> *mut c_void;
        fn dlclose(h: *mut c_void) -> c_int;
        fn dlerror() -> *const c_char;
    }
    pub fn open(p: &Path) -> Result<*mut c_void, String> {
        use std::os::unix::ffi::OsStrExt;
        let c = CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
        const NOW: c_int = 2;
        // SAFETY: `c` is a valid string; the result is checked.
        unsafe {
            let h = dlopen(c.as_ptr(), NOW);
            if h.is_null() {
                let e = dlerror();
                return Err(if e.is_null() { "unknown error".into() } else { CStr::from_ptr(e).to_string_lossy().into_owned() });
            }
            Ok(h)
        }
    }
    pub fn symbol(h: *mut c_void, n: &CStr) -> *mut c_void {
        // SAFETY: `h` comes from `open` and is still open.
        unsafe { dlsym(h, n.as_ptr()) }
    }
    pub fn close(h: *mut c_void) {
        // SAFETY: as above, and not used again.
        unsafe { dlclose(h) };
    }
}
#[cfg(windows)]
pub(crate) mod os {
    use super::*;
    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryW(p: *const u16) -> *mut c_void;
        fn GetProcAddress(h: *mut c_void, n: *const c_char) -> *mut c_void;
        fn FreeLibrary(h: *mut c_void) -> c_int;
    }
    pub fn open(p: &Path) -> Result<*mut c_void, String> {
        use std::os::windows::ffi::OsStrExt;
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `w` ends in a zero; the result is checked.
        let h = unsafe { LoadLibraryW(w.as_ptr()) };
        if h.is_null() { Err(std::io::Error::last_os_error().to_string()) } else { Ok(h) }
    }
    pub fn symbol(h: *mut c_void, n: &CStr) -> *mut c_void {
        // SAFETY: `h` comes from `open` and is still open.
        unsafe { GetProcAddress(h, n.as_ptr()) }
    }
    pub fn close(h: *mut c_void) {
        // SAFETY: as above, and not used again.
        unsafe { FreeLibrary(h) };
    }
}

/// `struct mxArray_tag` of glue.c.
#[repr(C)]
struct Mx {
    cls: c_int,
    complex: c_int,
    sparse: c_int,
    spare: c_int,
    nd: usize,
    dims: *mut usize,
    re: *mut c_void,
    im: *mut c_void,
    ir: *mut usize,
    jc: *mut usize,
    nzmax: usize,
    nf: usize,
    names: *mut *mut c_char,
    id: usize,
    cname: *mut c_char,
}
#[repr(C)]
struct Host {
    it: *mut c_void,
    print: extern "C" fn(*mut c_void, *const c_char, usize),
    warn: extern "C" fn(*mut c_void, *const c_char, *const c_char),
    call: extern "C" fn(*mut c_void, c_int, *mut *mut Mx, c_int, *mut *mut Mx, *const c_char) -> c_int,
    eval: extern "C" fn(*mut c_void, *const c_char) -> c_int,
    get: extern "C" fn(*mut c_void, *const c_char, *const c_char, *mut *mut Mx) -> c_int,
    put: extern "C" fn(*mut c_void, *const c_char, *const c_char, *const Mx) -> c_int,
    problem: extern "C" fn(*mut c_void) -> *mut Mx,
    stopped: extern "C" fn(*mut c_void) -> c_int,
}
/// Entry points of a compiled file.
pub struct Lib {
    handle: *mut c_void,
    time: Option<std::time::SystemTime>,
    interleaved: bool,
    begin: unsafe extern "C" fn(*mut Host, *const c_char) -> *mut c_void,
    run: unsafe extern "C" fn(c_int, *mut *mut Mx, c_int, *const *mut Mx) -> c_int,
    error: unsafe extern "C" fn(c_int) -> *const c_char,
    end: unsafe extern "C" fn(),
    leave: unsafe extern "C" fn(),
    locked: unsafe extern "C" fn() -> c_int,
    array: unsafe extern "C" fn(usize, *const usize, c_int, c_int) -> *mut Mx,
    sparse: unsafe extern "C" fn(usize, usize, usize, c_int, c_int) -> *mut Mx,
    structure: unsafe extern "C" fn(usize, *const usize, c_int, *const *const c_char) -> *mut Mx,
    other: unsafe extern "C" fn(c_int, usize, *const c_char) -> *mut Mx,
}
impl Drop for Lib {
    fn drop(&mut self) {
        // SAFETY: nothing of the library runs: calls hold a reference to it.
        unsafe { (self.leave)() };
        os::close(self.handle);
    }
}
pub type Loaded = HashMap<PathBuf, Rc<Lib>>;

impl Lib {
    fn open(p: &Path) -> R<Lib> {
        let bad = |m: String| MError::new("MATLAB:invalidMEXFile", format!("Invalid MEX-file '{}': {m}", p.display()));
        let handle = os::open(p).map_err(bad)?;
        macro_rules! find {
            ($n:literal) => {{
                let s = os::symbol(handle, $n);
                if s.is_null() {
                    os::close(handle);
                    return Err(bad("it was not made by the 'mex' command of RustLab.".into()));
                }
                // SAFETY: glue.c defines the function with this type; `rl_size` below guards the layout.
                unsafe { std::mem::transmute::<*mut c_void, _>(s) }
            }};
        }
        let version: unsafe extern "C" fn() -> c_int = find!(c"rl_version");
        let size: unsafe extern "C" fn() -> usize = find!(c"rl_size");
        let interleaved: unsafe extern "C" fn() -> c_int = find!(c"rl_interleaved");
        // SAFETY: plain functions without arguments.
        let (ok, interleaved) = unsafe { (version() == 1 && size() == std::mem::size_of::<Mx>(), interleaved() != 0) };
        if !ok {
            os::close(handle);
            return Err(bad("it was made by another version of RustLab. Compile it again with 'mex'.".into()));
        }
        Ok(Lib {
            handle,
            time: std::fs::metadata(p).and_then(|m| m.modified()).ok(),
            interleaved,
            begin: find!(c"rl_begin"),
            run: find!(c"rl_run"),
            error: find!(c"rl_error"),
            end: find!(c"rl_end"),
            leave: find!(c"rl_leave"),
            locked: find!(c"rl_locked"),
            array: find!(c"rl_array"),
            sparse: find!(c"rl_sparse"),
            structure: find!(c"rl_struct"),
            other: find!(c"rl_other"),
        })
    }
}

// ---- arrays ----

const CELL: c_int = 1;
const STRUCT: c_int = 2;
const LOGICAL: c_int = 3;
const CHAR: c_int = 4;
const FUNCTION: c_int = 16;
const OPAQUE: c_int = 17;
const OBJECT: c_int = 18;
const NUMBERS: [Class; 10] = [Class::Double, Class::Single, Class::Int8, Class::UInt8, Class::Int16, Class::UInt16, Class::Int32, Class::UInt32, Class::Int64, Class::UInt64];

pub(crate) fn id_of(c: Class) -> c_int {
    match c {
        Class::Logical => LOGICAL,
        Class::Char => CHAR,
        c => 6 + NUMBERS.iter().position(|x| *x == c).unwrap() as c_int,
    }
}
fn class_of(k: c_int) -> Option<Class> {
    match k {
        LOGICAL => Some(Class::Logical),
        CHAR => Some(Class::Char),
        k => NUMBERS.get((k as usize).wrapping_sub(6)).copied(),
    }
}
/// Write numbers as elements of the given class, `step` apart.
unsafe fn write(p: *mut c_void, k: c_int, step: usize, at: usize, v: &[f64]) {
    macro_rules! go { ($t:ty) => {{ let p = p as *mut $t; for (i, x) in v.iter().enumerate() { p.add(i * step + at).write(*x as $t); } }}; }
    match k {
        LOGICAL => { let p = p as *mut u8; for (i, x) in v.iter().enumerate() { p.add(i).write((*x != 0.0) as u8); } }
        CHAR | 11 => go!(u16),
        6 => go!(f64),
        7 => go!(f32),
        8 => go!(i8),
        9 => go!(u8),
        10 => go!(i16),
        12 => go!(i32),
        13 => go!(u32),
        14 => go!(i64),
        15 => go!(u64),
        _ => {}
    }
}
unsafe fn read(p: *const c_void, k: c_int, step: usize, at: usize, n: usize) -> Vec<f64> {
    macro_rules! go { ($t:ty) => {{ let p = p as *const $t; (0..n).map(|i| p.add(i * step + at).read() as f64).collect() }}; }
    if p.is_null() {
        return vec![0.0; n];
    }
    match k {
        LOGICAL => { let p = p as *const u8; (0..n).map(|i| (p.add(i).read() != 0) as u8 as f64).collect() }
        CHAR | 11 => go!(u16),
        6 => go!(f64),
        7 => go!(f32),
        8 => go!(i8),
        9 => go!(u8),
        10 => go!(i16),
        12 => go!(i32),
        13 => go!(u32),
        14 => go!(i64),
        15 => go!(u64),
        _ => vec![0.0; n],
    }
}

/// One call of a compiled file.
struct Run<'a> {
    it: *mut Interp,
    lib: &'a Lib,
    name: String,
    /// Values the C side knows only by number.
    others: Vec<Value>,
    error: Option<MError>,
}
impl Run<'_> {
    /// SAFETY of this and the next functions: only called between `begin` and
    /// `end`; arrays made by the library have the layout of `Mx` and room for
    /// all their elements.
    unsafe fn give(&mut self, v: &Value) -> R<*mut Mx> {
        let l = self.lib;
        let other = |s: &mut Self, k: c_int, name: &str| {
            s.others.push(v.clone());
            let c = CString::new(name).unwrap_or_default();
            (l.other)(k, s.others.len() - 1, c.as_ptr())
        };
        Ok(match v {
            Value::Num(t) => {
                let k = id_of(t.class);
                if t.class == Class::Char {
                    // Characters beyond the first plane take two units.
                    let u: Vec<u16> = if t.dims[0] == 1 && t.re.iter().any(|c| *c > 65535.0) { t.text().encode_utf16().collect() } else { t.re.iter().map(|c| *c as u16).collect() };
                    let d = if u.len() != t.re.len() { vec![1, u.len()] } else { t.dims.clone() };
                    let a = (l.array)(d.len(), d.as_ptr(), k, 0);
                    std::ptr::copy_nonoverlapping(u.as_ptr(), (*a).re as *mut u16, u.len());
                    return Ok(a);
                }
                let a = (l.array)(t.dims.len(), t.dims.as_ptr(), k, t.im.is_some() as c_int);
                self.fill(a, k, &t.re, t.im.as_deref());
                a
            }
            Value::Sparse(s) => {
                let a = (l.sparse)(s.m, s.n, s.re.len(), s.logical as c_int, s.im.is_some() as c_int);
                std::ptr::copy_nonoverlapping(s.ptr.as_ptr(), (*a).jc, s.n + 1);
                std::ptr::copy_nonoverlapping(s.row.as_ptr(), (*a).ir, s.row.len());
                self.fill(a, if s.logical { LOGICAL } else { 6 }, &s.re, s.im.as_deref());
                a
            }
            Value::Cell(c) => {
                let a = (l.array)(c.dims.len(), c.dims.as_ptr(), CELL, 0);
                for (i, x) in c.data.iter().enumerate() {
                    let x = self.give(x)?;
                    ((*a).re as *mut *mut Mx).add(i).write(x);
                }
                a
            }
            Value::Struct(s) if s.cls.is_none() => {
                let names: Vec<CString> = s.keys.iter().map(|k| CString::new(&**k).unwrap_or_default()).collect();
                let p: Vec<*const c_char> = names.iter().map(|n| n.as_ptr()).collect();
                let a = (l.structure)(s.elems.dims.len(), s.elems.dims.as_ptr(), p.len() as c_int, p.as_ptr());
                for (i, x) in s.elems.data.iter().flatten().enumerate() {
                    let x = self.give(x)?;
                    ((*a).re as *mut *mut Mx).add(i).write(x);
                }
                a
            }
            Value::Func(_) => other(self, FUNCTION, "function_handle"),
            Value::Obj(_) => other(self, OBJECT, &v.class_name()),
            v => other(self, OPAQUE, &v.class_name()),
        })
    }
    unsafe fn fill(&self, a: *mut Mx, k: c_int, re: &[f64], im: Option<&[f64]>) {
        match im {
            None => write((*a).re, k, 1, 0, re),
            Some(im) if self.lib.interleaved => {
                write((*a).re, k, 2, 0, re);
                write((*a).re, k, 2, 1, im);
            }
            Some(im) => {
                write((*a).re, k, 1, 0, re);
                write((*a).im, k, 1, 0, im);
            }
        }
    }
    unsafe fn numbers(&self, a: &Mx, n: usize) -> (Vec<f64>, Option<Vec<f64>>) {
        if a.complex == 0 {
            return (read(a.re, a.cls, 1, 0, n), None);
        }
        if self.lib.interleaved { (read(a.re, a.cls, 2, 0, n), Some(read(a.re, a.cls, 2, 1, n))) } else { (read(a.re, a.cls, 1, 0, n), Some(read(a.im, a.cls, 1, 0, n))) }
    }
    unsafe fn take(&self, a: *const Mx, depth: usize) -> R<Value> {
        if a.is_null() {
            return Ok(Value::empty());
        }
        if depth > 200 {
            return err("The arrays returned by the MEX-file are nested too deeply.");
        }
        let a = &*a;
        let dims = std::slice::from_raw_parts(a.dims, a.nd).to_vec();
        let n = dims.iter().try_fold(1usize, |p, d| p.checked_mul(*d)).filter(|n| *n < 1 << 40).ok_or_else(|| MError::new("MATLAB:pmaxsize", "The MEX-file returned an array of an impossible size."))?;
        let inner = |i: usize| self.take((a.re as *const *const Mx).add(i).read(), depth + 1);
        Ok(match a.cls {
            CELL => Arr::new(dims, (0..n).map(inner).collect::<R<Vec<Value>>>()?).into(),
            STRUCT => {
                let keys = (0..a.nf).map(|k| Rc::from(CStr::from_ptr(*a.names.add(k)).to_string_lossy())).collect();
                let e = (0..n).map(|i| (0..a.nf).map(|k| inner(i * a.nf + k)).collect::<R<Vec<_>>>()).collect::<R<Vec<_>>>()?;
                StructArr { keys, elems: Arr::new(dims, e), cls: None }.into()
            }
            FUNCTION | OPAQUE | OBJECT => self.others.get(a.id).cloned().unwrap_or_else(Value::empty),
            k => {
                let Some(class) = class_of(k) else { return Ok(Value::empty()) };
                if a.sparse != 0 {
                    let (m, c) = (dims[0], dims[1]);
                    let ptr = std::slice::from_raw_parts(a.jc, c + 1).to_vec();
                    let nz = ptr[c];
                    if ptr[0] != 0 || nz > a.nzmax || ptr.windows(2).any(|w| w[0] > w[1]) {
                        return err("The MEX-file returned a sparse matrix with wrong column pointers.");
                    }
                    let row = std::slice::from_raw_parts(a.ir, nz).to_vec();
                    if row.iter().any(|r| *r >= m) || (0..c).any(|j| row[ptr[j]..ptr[j + 1]].windows(2).any(|w| w[0] >= w[1])) {
                        return err("The MEX-file returned a sparse matrix with wrong row numbers.");
                    }
                    let (re, im) = self.numbers(a, nz);
                    return Ok(Value::Sparse(Rc::new(Csc { m, n: c, ptr, row, re, im, logical: class == Class::Logical })));
                }
                let (re, im) = self.numbers(a, n);
                if class == Class::Char && dims.len() == 2 && dims[0] == 1 && re.iter().any(|c| (55296.0..57344.0).contains(c)) {
                    return Ok(Value::from(&*String::from_utf16_lossy(&re.iter().map(|c| *c as u16).collect::<Vec<_>>())));
                }
                let mut t = Tensor::with_class(dims, re, class);
                t.im = im.filter(|v| v.iter().any(|x| *x != 0.0));
                t.into()
            }
        })
    }
}

// What the compiled code asks of the interpreter. Nothing may unwind into C.
unsafe fn run<'a>(p: *mut c_void) -> (&'a mut Run<'a>, &'a mut Interp) {
    let r = &mut *(p as *mut Run<'a>);
    let it = &mut *r.it;
    (r, it)
}
fn text(p: *const c_char) -> String {
    // SAFETY: strings passed by C code end in a zero.
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}
/// Do something for the C side; 1 after an error, which is kept.
fn ask(p: *mut c_void, f: impl FnOnce(&mut Run, &mut Interp) -> R<()>) -> c_int {
    // SAFETY: `p` is the `Run` that `call` made, which waits for this to finish.
    let (r, it) = unsafe { run(p) };
    let (frames, depth) = it.position();
    let x = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(r, it))).unwrap_or_else(|_| err_id("RustLab:internal", "Internal error during a call from a MEX-file."));
    match x {
        Ok(()) => 0,
        Err(e) => {
            it.go_back(frames, depth);
            r.error = Some(e);
            1
        }
    }
}
extern "C" fn print(p: *mut c_void, s: *const c_char, n: usize) {
    ask(p, |_, it| {
        // SAFETY: the C side passes the length of its buffer.
        let b = unsafe { std::slice::from_raw_parts(s as *const u8, n) };
        it.out(&String::from_utf8_lossy(b));
        Ok(())
    });
}
extern "C" fn warn(p: *mut c_void, id: *const c_char, s: *const c_char) {
    ask(p, |_, it| {
        it.warn(&text(id), &text(s));
        Ok(())
    });
}
extern "C" fn call_back(p: *mut c_void, nl: c_int, pl: *mut *mut Mx, nr: c_int, pr: *mut *mut Mx, name: *const c_char) -> c_int {
    ask(p, |r, it| {
        let n = text(name);
        // SAFETY: the C side passes arrays of `nr` and `nl` pointers.
        unsafe {
            let a = (0..nr.max(0) as usize).map(|i| r.take(*pr.add(i), 0)).collect::<R<Vec<_>>>()?;
            let want = nl.max(0) as usize;
            let v = if n == "#property" { vec![it.call("subsref", vec![a[0].clone(), StructArr::from_pairs(vec![("type", Value::from(".")), ("subs", a[1].clone())]).into()], 1)?.remove(0)] } else { it.call(&n, a, want)? };
            if v.len() < want {
                return err_id("MATLAB:maxlhs", format!("Too many output arguments from '{n}'."));
            }
            for (i, v) in v.iter().take(want).enumerate() {
                let x = r.give(v)?;
                pl.add(i).write(x);
            }
        }
        Ok(())
    })
}
extern "C" fn eval(p: *mut c_void, s: *const c_char) -> c_int {
    ask(p, |_, it| it.call("eval", vec![Value::from(&*text(s))], 0).map(|_| ()))
}
fn space(it: &mut Interp, s: &str) -> R<usize> {
    match s {
        "base" => Ok(0),
        "caller" => Ok(it.frames.len() - 1),
        "global" => err("Global variables are not available to MEX-files."),
        s => err(format!("Unknown workspace '{s}'.")),
    }
}
extern "C" fn get(p: *mut c_void, s: *const c_char, name: *const c_char, out: *mut *mut Mx) -> c_int {
    ask(p, |r, it| {
        let k = space(it, &text(s))?;
        let v = it.frames[k].get(&text(name)).ok_or_else(|| MError::new("MATLAB:UndefinedFunction", format!("Undefined variable '{}'.", text(name))))?;
        // SAFETY: `out` points to a variable of the C side.
        unsafe { out.write(r.give(&v)?) };
        Ok(())
    })
}
extern "C" fn put(p: *mut c_void, s: *const c_char, name: *const c_char, v: *const Mx) -> c_int {
    ask(p, |r, it| {
        let k = space(it, &text(s))?;
        // SAFETY: `v` is an array of the C side.
        let v = unsafe { r.take(v, 0)? };
        it.frames[k].set(&text(name).as_str().into(), v);
        Ok(())
    })
}
extern "C" fn problem(p: *mut c_void) -> *mut Mx {
    // SAFETY: as in `ask`.
    let (r, _) = unsafe { run(p) };
    let e = r.error.take().unwrap_or_else(|| MError::new("", "Unknown error."));
    let v = StructArr::from_pairs(vec![("identifier", Value::from(&*e.id)), ("message", Value::from(&*e.msg))]).into();
    // SAFETY: called from the running MEX-file.
    unsafe { r.give(&v) }.unwrap_or(std::ptr::null_mut())
}
extern "C" fn stopped(p: *mut c_void) -> c_int {
    // SAFETY: as in `ask`.
    let (_, it) = unsafe { run(p) };
    it.interrupt.load(std::sync::atomic::Ordering::Relaxed) as c_int
}

fn load(it: &mut Interp, path: &Path) -> R<Rc<Lib>> {
    let time = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    if it.mex.get(path).is_some_and(|l| l.time != time) {
        it.mex.remove(path);
    }
    Ok(match it.mex.get(path) {
        Some(l) => l.clone(),
        None => {
            let l = Rc::new(Lib::open(path)?);
            it.mex.insert(path.into(), l.clone());
            l
        }
    })
}
/// Call the function in a compiled file.
pub fn call(it: &mut Interp, path: &Path, a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    let lib = load(it, path)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let mut r = Run { it, lib: &lib, name: name.clone(), others: vec![], error: None };
    let mut h = Host { it: &mut r as *mut Run as *mut c_void, print, warn, call: call_back, eval, get, put, problem, stopped };
    let c = CString::new(name).unwrap_or_default();
    // SAFETY: `r` and `h` outlive the call. The library reports errors by its
    // return value and never jumps over Rust code: `run` is entered from here
    // and the callbacks above return normally.
    unsafe {
        if (lib.begin)(&mut h, c.as_ptr()).is_null() {
            return err_id("MATLAB:nomem", "Out of memory.");
        }
        let out = (|| {
            let r = &mut *(h.it as *mut Run);
            let args = a.iter().map(|v| r.give(v)).collect::<R<Vec<_>>>()?;
            drop(a);
            let mut out: Vec<*mut Mx> = vec![std::ptr::null_mut(); nargout.max(1)];
            let k = (lib.run)(nargout as c_int, out.as_mut_ptr(), args.len() as c_int, args.as_ptr());
            let r = &mut *(h.it as *mut Run);
            match k {
                0 => {}
                2 => return Err(r.error.take().unwrap_or_else(|| MError::new("", "Unknown error."))),
                _ => return err_id(&text((lib.error)(0)), text((lib.error)(1))),
            }
            let n = out.iter().take_while(|p| !p.is_null()).count();
            if n < nargout {
                return err_id("MATLAB:unassignedOutputs", format!("One or more output arguments not assigned during call to \"{}\".", r.name));
            }
            out[..n].iter().map(|p| r.take(*p, 0)).collect()
        })();
        (lib.end)();
        out
    }
}
/// Unload compiled files, except locked ones.
pub fn unload(it: &mut Interp, which: impl Fn(&Path) -> bool) {
    // SAFETY: a plain function without arguments.
    it.mex.retain(|p, l| !which(p) || unsafe { (l.locked)() } > 0);
}

// ---- compiling ----

struct Compiler {
    program: String,
    /// Microsoft's compiler, with options of its own.
    ms: bool,
}
const ADVICE: &str = if cfg!(target_os = "macos") {
    "Install Apple's command line tools: xcode-select --install"
} else if cfg!(windows) {
    "Install MinGW-w64 and add its bin folder to PATH, or start RustLab from a 'Developer Command Prompt' of Visual Studio."
} else {
    "Install one from the package manager, for example: sudo apt install build-essential"
};
fn works(p: &str) -> bool {
    let ms = p == "cl";
    let mut c = Command::new(p);
    if !ms {
        c.arg("--version");
    }
    quiet(&mut c).output().is_ok_and(|o| ms || o.status.success())
}
pub(crate) fn quiet(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window.
        c.creation_flags(0x0800_0000);
    }
    c
}
fn compiler(plus: bool) -> R<Compiler> {
    // On a Mac without the tools the usual names only open an installer.
    let missing = cfg!(target_os = "macos") && !Command::new("xcode-select").arg("-p").output().is_ok_and(|o| o.status.success());
    let given = std::env::var(if plus { "CXX" } else { "CC" }).ok().filter(|s| !s.trim().is_empty());
    let names: &[&str] = match (plus, cfg!(windows)) {
        (false, false) => &["cc", "clang", "gcc"],
        (true, false) => &["c++", "clang++", "g++"],
        (false, true) => &["gcc", "clang", "cl"],
        (true, true) => &["g++", "clang++", "cl"],
    };
    let found = given.or_else(|| names.iter().filter(|_| !missing).find(|n| works(n)).map(|s| s.to_string()));
    match found {
        Some(program) => Ok(Compiler { ms: program == "cl" || program.ends_with("cl.exe"), program }),
        None => err_id("MATLAB:mex:NoCompilerFound_link", format!("No C compiler was found. {ADVICE}")),
    }
}
/// The C compiler, and whether it is the one of Visual Studio.
pub(crate) fn c_compiler() -> R<(String, bool)> {
    compiler(false).map(|c| (c.program, c.ms))
}
fn build(it: &mut Interp, args: &[String]) -> R<()> {
    let (mut files, mut flags, mut link) = (vec![], vec![], vec![]);
    let (mut name, mut dir) = (None, None);
    let (mut verbose, mut debug, mut dry) = (false, false, false);
    let mut k = 0;
    let next = |k: &mut usize| -> R<String> {
        *k += 1;
        args.get(*k).cloned().ok_or_else(|| MError::new("MATLAB:mex:Error", format!("An argument is missing after '{}'.", args[*k - 1])))
    };
    while k < args.len() {
        let a = args[k].trim();
        match a {
            "-output" => name = Some(next(&mut k)?),
            "-outdir" => dir = Some(next(&mut k)?),
            "-v" => verbose = true,
            "-n" => dry = true,
            "-g" => debug = true,
            "-O" | "-largeArrayDims" | "-R2017b" | "-silent" | "-lut" | "-lmx" | "-lmex" | "-lm" | "" => {}
            "-R2018a" => flags.push("-DMX_HAS_INTERLEAVED_COMPLEX=1".into()),
            "-setup" => {
                let c = compiler(false)?;
                it.out(&format!("MEX uses '{}' for C language compilation.\n", c.program));
                return Ok(());
            }
            "-compatibleArrayDims" | "-c" | "-client" | "-lmwblas" | "-lmwlapack" => return err_id("MATLAB:mex:Error", format!("The option '{a}' of mex is not supported.")),
            a if a.starts_with("-l") || a.starts_with("-L") => link.push(a.to_string()),
            a if a.starts_with("-I") || a.starts_with("-D") || a.starts_with("-U") => flags.push(a.to_string()),
            a if a.starts_with('-') => return err_id("MATLAB:mex:Error", format!("Unknown option '{a}' of mex.")),
            a if a.split_once('=').is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_uppercase() || c == '_')) => {
                // CFLAGS='$CFLAGS -O3' adds to the usual options.
                let (n, v) = a.split_once('=').unwrap();
                let v = v.trim_matches(['"', '\'']).split_whitespace().filter(|w| !w.starts_with('$')).map(String::from);
                if n.contains("LD") || n.contains("LINK") { link.extend(v) } else { flags.extend(v) }
            }
            a => {
                let p = PathBuf::from(a);
                let p = if p.extension().is_none() { p.with_extension("c") } else { p };
                if !p.is_file() {
                    return err_id("MATLAB:mex:Error", format!("The file '{}' does not exist.", p.display()));
                }
                files.push(std::path::absolute(&p).unwrap_or(p));
            }
        }
        k += 1;
    }
    let Some(first) = files.first() else { return err_id("MATLAB:mex:Error", "Specify a source file: mex file.c") };
    let plus = |p: &Path| p.extension().is_some_and(|e| matches!(&*e.to_string_lossy(), "cpp" | "cc" | "cxx" | "C"));
    if let Some(f) = files.iter().find(|p| p.extension().is_some_and(|e| matches!(&*e.to_string_lossy().to_lowercase(), "f" | "f90" | "for"))) {
        return err_id("MATLAB:mex:Error", format!("Fortran files such as '{}' are not supported.", f.display()));
    }
    let out = PathBuf::from(name.unwrap_or_else(|| first.file_stem().unwrap_or_default().to_string_lossy().into_owned()));
    let mut out = PathBuf::from(dir.unwrap_or_default()).join(out);
    if out.extension().is_none_or(|e| e != EXT) {
        out.as_mut_os_string().push(format!(".{EXT}"));
    }
    let out = std::path::absolute(&out).unwrap_or(out);
    let any = files.iter().any(|f| plus(f));
    let (c, cc) = (compiler(any)?, compiler(false)?);
    // The C++ interface keeps both parts of complex numbers together, as `-R2018a` does.
    let modern = files.iter().filter(|f| plus(f)).any(|f| std::fs::read(f).is_ok_and(|b| { let s = String::from_utf8_lossy(&b); ["mex.hpp", "mexAdapter.hpp", "MatlabDataArray.hpp"].iter().any(|h| s.contains(h)) }));
    if modern && !flags.iter().any(|f| f.contains("MX_HAS_INTERLEAVED_COMPLEX")) {
        flags.push("-DMX_HAS_INTERLEAVED_COMPLEX=1".into());
    }

    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let tmp = std::env::temp_dir().join(format!("rustlab-mex-{}-{}", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let io = |e: std::io::Error| MError::new("MATLAB:mex:Error", format!("Unable to write temporary files: {e}"));
    std::fs::create_dir_all(&tmp).map_err(io)?;
    let r = (|| {
        for (n, s) in HEADERS.iter().chain([("rl_glue.c", GLUE)].iter()) {
            std::fs::write(tmp.join(n), s).map_err(io)?;
        }
        let made = tmp.join(if cfg!(windows) { "out.dll" } else { "out.so" });
        let mut steps: Vec<Command> = vec![];
        let mut objects = vec![];
        let glue = tmp.join("rl_glue.c");
        for (i, f) in files.iter().chain([&glue]).enumerate() {
            let ext = f.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if matches!(&*ext, "o" | "obj" | "a" | "lib" | "so" | "dylib") {
                objects.push(f.clone());
                continue;
            }
            let who = if plus(f) { &c } else { &cc };
            let o = tmp.join(format!("{i}.{}", if who.ms { "obj" } else { "o" }));
            let mut s = Command::new(&who.program);
            if who.ms {
                s.args(["/nologo", "/c", "/MD", "/EHsc", "/Zc:__cplusplus", "/DMATLAB_MEX_FILE=1"]).arg(if debug { "/Zi" } else { "/O2" }).arg(format!("/I{}", tmp.display())).args(flags.iter().map(|f| f.replacen('-', "/", 1))).arg(format!("/Fo{}", o.display())).arg(f);
            } else {
                s.arg("-c").arg("-DMATLAB_MEX_FILE=1").arg(if debug { "-g" } else { "-O2" });
                if !cfg!(windows) {
                    s.arg("-fPIC");
                }
                if modern && plus(f) && !flags.iter().any(|f| f.starts_with("-std")) {
                    s.arg("-std=c++14");
                }
                s.arg("-I").arg(&tmp).args(&flags).arg(f).arg("-o").arg(&o);
            }
            s.current_dir(first.parent().unwrap_or(Path::new(".")));
            objects.push(o);
            steps.push(s);
        }
        let mut s = Command::new(&c.program);
        if c.ms {
            s.args(["/nologo", "/LD", "/MD"]).args(&objects).arg(format!("/Fe{}", made.display())).args(link.iter().filter_map(|l| l.strip_prefix("-l")).map(|l| format!("{l}.lib"))).arg("/link").args(link.iter().filter_map(|l| l.strip_prefix("-L")).map(|l| format!("/LIBPATH:{l}")));
        } else {
            s.arg("-shared").args(&objects).arg("-o").arg(&made).args(&link);
            if cfg!(windows) {
                // Without this the file needs libraries of the compiler at run time.
                s.arg("-static-libgcc");
                if any {
                    s.args(["-static-libstdc++", "-static"]);
                }
            } else {
                s.arg("-lm");
            }
        }
        steps.push(s);
        for mut s in steps {
            if verbose || dry {
                it.out(&format!("{} {}\n", s.get_program().to_string_lossy(), s.get_args().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ")));
            }
            if dry {
                continue;
            }
            let o = quiet(&mut s).output().map_err(|e| MError::new("MATLAB:mex:Error", format!("Unable to run '{}': {e}", s.get_program().to_string_lossy())))?;
            let said = [o.stdout, o.stderr].iter().map(|b| String::from_utf8_lossy(b).trim().to_string()).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
            if !o.status.success() {
                return err_id("MATLAB:mex:Error", format!("Error using mex\n{said}"));
            }
            if !said.is_empty() && !(c.ms || cc.ms) {
                it.out(&format!("{said}\n"));
            }
        }
        if !dry {
            // A loaded file cannot be replaced everywhere, and never while it runs.
            // The same file can go by several names, such as short ones on Windows.
            let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.into());
            let goal = real(&out);
            unload(it, |p| real(p) == goal);
            if it.mex.keys().any(|p| real(p) == goal) {
                return err_id("MATLAB:mex:Error", format!("'{}' is locked by the program.", out.display()));
            }
            let _ = std::fs::remove_file(&out);
            std::fs::copy(&made, &out).map_err(|e| MError::new("MATLAB:mex:Error", format!("Unable to write '{}': {e}", out.display())))?;
            it.rescan();
            it.out("MEX completed successfully.\n");
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    r
}

pub fn register(t: &mut Table) {
    def!(t, "mex", 1, 999, |it, a, n| {
        let l = a.iter().map(|v| v.str()).collect::<R<Vec<_>>>()?;
        let r = build(it, &l);
        if n > 0 {
            // With an output the outcome is a number instead of an error.
            return one(r.is_err());
        }
        r.map(|_| vec![])
    });
    def!(t, "mexext", 0, 0, |it, a, n| one(EXT));
    def!(t, "mislocked", 1, 1, |it, a, n| {
        let k = a[0].str()?;
        // SAFETY: a plain function without arguments.
        one(it.mex.iter().any(|(p, l)| p.file_stem().is_some_and(|s| *s == *k) && unsafe { (l.locked)() } > 0))
    });
}
