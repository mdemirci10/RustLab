//! S-functions written in C or C++: one block's share of a compiled file.
//! `simulink.c`, which such a file includes, defines what is called here; the
//! numbers below are those of its functions.
use super::*;

type Raw = *mut c_void;
/// Methods of an S-function, as `rl_method` numbers them.
#[derive(Clone, Copy, PartialEq)]
pub enum Do {
    Sizes = 0,
    Check = 1,
    SampleTimes = 2,
    WorkWidths = 3,
    Start = 4,
    Conditions = 5,
    Outputs = 6,
    Update = 7,
    Derivatives = 8,
    Crossings = 9,
    NextHit = 10,
    Terminate = 11,
    Projection = 12,
}
/// What an input port is connected to, or an output port should become.
#[derive(Clone, Copy)]
pub enum Offer {
    In = 0,
    Out = 1,
    Defaults = 2,
    InType = 3,
    OutType = 4,
    DefaultTypes = 5,
    InComplex = 6,
    OutComplex = 7,
}
/// Numbers `rl_sf_get` tells.
pub mod get {
    use super::c_int;
    pub const WANTED: c_int = 0;
    pub const INPUTS: c_int = 1;
    pub const OUTPUTS: c_int = 2;
    pub const STATES: c_int = 3;
    pub const CROSSINGS: c_int = 4;
    pub const TASKS: c_int = 5;
    pub const TIME: c_int = 6;
    pub const OFFSET: c_int = 7;
    pub const NEXT: c_int = 8;
    pub const STOP: c_int = 9;
    pub const CALLS: c_int = 10;
    pub const EXPANDS: c_int = 11;
    /// Of input ports; those of output ports are `OUT` higher.
    pub const WIDTH: c_int = 20;
    pub const NDIMS: c_int = 21;
    pub const DIM: c_int = 22;
    pub const TYPE: c_int = 23;
    pub const COMPLEX: c_int = 24;
    pub const FEEDS: c_int = 25;
    pub const OUT: c_int = 20;
}
/// Numbers `rl_sf_put` sets.
pub mod put {
    use super::c_int;
    pub const T: c_int = 0;
    pub const MAJOR: c_int = 1;
    pub const HIT: c_int = 2;
    pub const START: c_int = 3;
    pub const FINAL: c_int = 4;
    pub const FIXED: c_int = 5;
    pub const FIRST: c_int = 6;
    pub const TIME: c_int = 7;
    pub const IN_TYPE: c_int = 8;
    pub const NEXT: c_int = 9;
    pub const STOP: c_int = 10;
}
/// Vectors `rl_sf_data` points to.
#[derive(Clone, Copy)]
pub enum Data {
    States = 0,
    Slopes = 1,
    Crossings = 2,
    In = 3,
    Out = 4,
}
struct Entry {
    call: unsafe extern "C" fn(Raw, c_int) -> c_int,
    offer: unsafe extern "C" fn(Raw, c_int, c_int, *mut c_int, c_int, c_int, c_int) -> c_int,
    has: unsafe extern "C" fn(c_int) -> c_int,
    param: unsafe extern "C" fn(Raw, c_int, *mut Mx),
    free: unsafe extern "C" fn(Raw),
    error: unsafe extern "C" fn(Raw) -> *const c_char,
    get: unsafe extern "C" fn(Raw, c_int, c_int, c_int) -> f64,
    put: unsafe extern "C" fn(Raw, c_int, c_int, f64),
    data: unsafe extern "C" fn(Raw, c_int, c_int) -> Raw,
}
/// One block with its own data.
pub struct Instance {
    lib: Rc<Lib>,
    f: Entry,
    s: Raw,
    name: String,
    others: Vec<Value>,
    /// `mdlStart` ran, so `mdlTerminate` has to.
    started: bool,
}

// Without an interpreter at hand, as when a block is dropped after an error,
// requests of the compiled code come to nothing.
extern "C" fn mute_print(_: Raw, _: *const c_char, _: usize) {}
extern "C" fn mute_warn(_: Raw, _: *const c_char, _: *const c_char) {}
extern "C" fn mute_call(_: Raw, _: c_int, _: *mut *mut Mx, _: c_int, _: *mut *mut Mx, _: *const c_char) -> c_int {
    1
}
extern "C" fn mute_eval(_: Raw, _: *const c_char) -> c_int {
    1
}
extern "C" fn mute_get(_: Raw, _: *const c_char, _: *const c_char, _: *mut *mut Mx) -> c_int {
    1
}
extern "C" fn mute_put(_: Raw, _: *const c_char, _: *const c_char, _: *const Mx) -> c_int {
    1
}
extern "C" fn mute_problem(_: Raw) -> *mut Mx {
    std::ptr::null_mut()
}
extern "C" fn mute_stopped(_: Raw) -> c_int {
    0
}

/// The compiled file a function name stands for.
pub fn find(it: &Interp, name: &str) -> Option<PathBuf> {
    it.find_file(name).filter(|p| p.extension().is_some_and(|e| e == EXT))
}
impl Instance {
    /// Load the file and let the S-function tell its sizes.
    pub fn new(it: &mut Interp, path: &Path, block: &str, params: Vec<Value>) -> R<Instance> {
        let lib = load(it, path)?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        macro_rules! find {
            ($n:literal) => {{
                let s = os::symbol(lib.handle, $n);
                if s.is_null() {
                    return err_id("Simulink:SFunctions:NotSFunction", format!("'{name}' is a MEX-file, but not an S-function of level 2."));
                }
                // SAFETY: simulink.c defines the function with this type.
                unsafe { std::mem::transmute::<Raw, _>(s) }
            }};
        }
        let f = Entry {
            call: find!(c"rl_sf_call"),
            offer: find!(c"rl_sf_offer"),
            has: find!(c"rl_sf_has"),
            param: find!(c"rl_sf_param"),
            free: find!(c"rl_sf_free"),
            error: find!(c"rl_sf_error"),
            get: find!(c"rl_sf_get"),
            put: find!(c"rl_sf_put"),
            data: find!(c"rl_sf_data"),
        };
        let new: unsafe extern "C" fn(*const c_char, c_int) -> Raw = find!(c"rl_sf_new");
        let c = CString::new(block).unwrap_or_default();
        // SAFETY: `c` is a valid string; the result is checked.
        let s = unsafe { new(c.as_ptr(), params.len() as c_int) };
        if s.is_null() {
            return err_id("MATLAB:nomem", "Out of memory.");
        }
        let n = params.len();
        let mut b = Instance { lib, f, s, name, others: vec![], started: false };
        b.enter(Some(it), |r, f, s| {
            for (k, v) in params.iter().enumerate() {
                // SAFETY: between `begin` and `end`, as `give` asks; the array then belongs to the block.
                unsafe {
                    let a = r.give(v)?;
                    (f.param)(s, k as c_int, a);
                }
            }
            Ok(0)
        })?;
        b.run(it, Do::Sizes)?;
        let want = b.num(get::WANTED, 0);
        if want != n as f64 {
            return err_id("Simulink:SFunctions:Parameters", format!("the S-function '{}' expects {want} parameters, but {n} are given.", b.name));
        }
        b.run(it, Do::Check)?;
        if b.has(Do::Projection) {
            return err(format!("the S-function '{}' defines mdlProjection, which is not supported.", b.name));
        }
        Ok(b)
    }
    /// Do something between `rl_begin` and `rl_end`. Errors come back as numbers:
    /// the compiled code never jumps or unwinds over Rust code.
    fn enter(&mut self, it: Option<&mut Interp>, f: impl FnOnce(&mut Run, &Entry, Raw) -> R<c_int>) -> R<()> {
        let lib = self.lib.clone();
        let c = CString::new(self.name.as_str()).unwrap_or_default();
        let mute = it.is_none();
        let it = it.map_or(std::ptr::null_mut(), |it| it as *mut Interp);
        let mut r = Run { it, lib: &lib, name: self.name.clone(), others: std::mem::take(&mut self.others), error: None };
        let p = &mut r as *mut Run;
        let mut h = if mute {
            Host { it: p as Raw, print: mute_print, warn: mute_warn, call: mute_call, eval: mute_eval, get: mute_get, put: mute_put, problem: mute_problem, stopped: mute_stopped }
        } else {
            Host { it: p as Raw, print, warn, call: call_back, eval, get, put, problem, stopped }
        };
        // SAFETY: as in `call`: `r` and `h` outlive the call, and everything
        // between `begin` and `end` returns normally.
        unsafe {
            if (lib.begin)(&mut h, c.as_ptr()).is_null() {
                return err_id("MATLAB:nomem", "Out of memory.");
            }
            let k = f(&mut *p, &self.f, self.s);
            let o = match k {
                Err(e) => Err(e),
                Ok(0) => match (self.f.error)(self.s) {
                    e if e.is_null() => Ok(()),
                    e => err_id("Simulink:SFunctions:Error", format!("Error reported by S-function '{}': {}", self.name, text(e))),
                },
                Ok(2) => Err((*p).error.take().unwrap_or_else(|| MError::new("", "Unknown error."))),
                Ok(_) => err_id(&text((lib.error)(0)), text((lib.error)(1))),
            };
            (lib.end)();
            self.others = std::mem::take(&mut (*p).others);
            o
        }
    }
    pub fn run(&mut self, it: &mut Interp, m: Do) -> R<()> {
        self.started |= m == Do::Start;
        // Nothing to call then.
        if m as c_int >= Do::Update as c_int && m != Do::Terminate && !self.has(m) {
            return Ok(());
        }
        if m == Do::Terminate && !std::mem::take(&mut self.started) {
            return Ok(());
        }
        // SAFETY: `s` lives as long as `self`; `enter` provides what the call needs.
        self.enter(Some(it), |_, f, s| Ok(unsafe { (f.call)(s, m as c_int) }))
    }
    pub fn offer(&mut self, it: &mut Interp, what: Offer, port: usize, dims: &[usize], ty: i32, complex: bool) -> R<()> {
        let mut d: Vec<c_int> = dims.iter().map(|d| *d as c_int).collect();
        // SAFETY: as in `run`; `d` outlives the call.
        self.enter(Some(it), |_, f, s| Ok(unsafe { (f.offer)(s, what as c_int, port as c_int, d.as_mut_ptr(), d.len() as c_int, ty, complex as c_int) }))
    }
    pub fn has(&self, m: Do) -> bool {
        // SAFETY: a plain function.
        unsafe { (self.f.has)(m as c_int) != 0 }
    }
    pub fn num(&self, what: c_int, i: usize) -> f64 {
        self.num2(what, i, 0)
    }
    pub fn num2(&self, what: c_int, i: usize, j: usize) -> f64 {
        // SAFETY: only reads the block's own data; callers stay within the numbers it told.
        unsafe { (self.f.get)(self.s, what, i as c_int, j as c_int) }
    }
    pub fn set(&mut self, what: c_int, i: usize, v: f64) {
        // SAFETY: as in `num`.
        unsafe { (self.f.put)(self.s, what, i as c_int, v) }
    }
    /// Write numbers into a vector of the block, `step` apart. The block allocated
    /// them all when its work widths were set.
    pub fn write(&mut self, d: Data, i: usize, class: Class, step: usize, at: usize, v: &[f64]) {
        // SAFETY: callers pass the class and length the port was allocated for.
        unsafe {
            let p = (self.f.data)(self.s, d as c_int, i as c_int);
            if !p.is_null() {
                write(p, id_of(class), step, at, v);
            }
        }
    }
    pub fn read(&self, d: Data, i: usize, class: Class, step: usize, at: usize, n: usize) -> Vec<f64> {
        // SAFETY: as in `write`.
        unsafe { read((self.f.data)(self.s, d as c_int, i as c_int), id_of(class), step, at, n) }
    }
}
impl Drop for Instance {
    fn drop(&mut self) {
        if std::mem::take(&mut self.started) {
            // SAFETY: as in `run`.
            let _ = self.enter(None, |_, f, s| Ok(unsafe { (f.call)(s, Do::Terminate as c_int) }));
        }
        // SAFETY: made by `rl_sf_new` and not used again.
        unsafe { (self.f.free)(self.s) };
    }
}
