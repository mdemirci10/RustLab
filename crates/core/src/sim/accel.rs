//! Accelerator and rapid accelerator: the model runs as compiled C code. What it gives goes
//! through the same records as in normal mode, so results, scopes and displays are the same.
use super::codegen::accel::{built, fast, Fast, Kind};
use super::codegen::program::ident;
use super::engine::{Outcome, Sim, Watch};
use crate::builtins::mex::os;
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

type Table = (Vec<f64>, Vec<f64>, usize);
thread_local! {
    /// Libraries in use. Their memory is there once, so the same one cannot run within itself.
    static BUSY: RefCell<Vec<PathBuf>> = const { RefCell::new(vec![]) };
}
/// A model that is ready to run.
pub struct Ready {
    f: Fast,
    at: PathBuf,
    seen: Vec<usize>,
    rapid: bool,
}
struct Library {
    h: *mut c_void,
    path: PathBuf,
    start: unsafe extern "C" fn(*const f64, f64),
    run: unsafe extern "C" fn(i64, *const f64, *mut f64) -> i64,
    error: unsafe extern "C" fn() -> *const c_char,
    stopped: unsafe extern "C" fn() -> c_int,
    end: unsafe extern "C" fn(),
}
impl Library {
    fn open(p: &Path) -> R<Library> {
        let bad = |m: String| MError::new("Simulink:Accelerator:Load", format!("Cannot load the compiled model '{}': {m}", p.display()));
        let h = os::open(p).map_err(bad)?;
        macro_rules! find {
            ($n:literal) => {{
                let s = os::symbol(h, $n);
                if s.is_null() {
                    os::close(h);
                    return Err(bad("a function is missing".into()));
                }
                // SAFETY: the generated code defines the function with this type.
                unsafe { std::mem::transmute::<*mut c_void, _>(s) }
            }};
        }
        let l = Library { h, path: p.into(), start: find!(c"rl_fast_start"), run: find!(c"rl_fast_run"), error: find!(c"rl_fast_error"), stopped: find!(c"rl_fast_stopped"), end: find!(c"rl_fast_end") };
        BUSY.with(|b| b.borrow_mut().push(p.into()));
        Ok(l)
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: the library is open, and nothing of it is used afterwards.
        unsafe { (self.end)() };
        os::close(self.h);
        BUSY.with(|b| b.borrow_mut().retain(|p| *p != self.path));
    }
}
/// A program that is stopped if nobody waits for it any more, and its files.
struct Child(std::process::Child, PathBuf);
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
        let _ = std::fs::remove_dir_all(&self.1);
    }
}

impl Sim {
    /// Translate and compile the model. An error says why it cannot run in this mode.
    pub fn ready(&mut self, it: &mut Interp, rapid: bool) -> R<Ready> {
        self.settings(it)?;
        let mut seen: Vec<usize> = self.outs.iter().chain(self.scopes.iter().flat_map(|s| &s.ins)).chain(self.stores.iter().map(|s| &s.1)).copied().collect();
        seen.extend(self.displays.iter().map(|d| self.nodes[d.1].ins[0]));
        seen.sort();
        seen.dedup();
        let m = ident(&self.model);
        let f = fast(it, self, &m, &seen)?;
        let steps = (f.tf - self.step_setting("StartTime")?.unwrap_or(0.0)) / f.h;
        if steps.is_finite() && (steps - steps.round()).abs() > 1e-6 {
            return err("the stop time is not a multiple of the fixed step");
        }
        let at = built(&f.files, &f.parts, &m, if rapid { Kind::Program } else { Kind::Library })?;
        if BUSY.with(|b| b.borrow().contains(&at)) {
            return err("the same model is already running");
        }
        Ok(Ready { f, at, seen, rapid })
    }
    /// Run the compiled model.
    pub fn run_compiled(&mut self, it: &mut Interp, r: &Ready, input: Option<&Table>) -> R<Outcome> {
        let t0 = self.step_setting("StartTime")?.unwrap_or(0.0);
        let (h, tf) = (r.f.h, r.f.tf);
        let steps = ((tf - t0) / h).round() + 1.0;
        if steps.is_finite() && steps > 5e7 {
            return err("The fixed step is too small for the length of the simulation.");
        }
        let time = |k: u64| {
            let t = t0 + k as f64 * h;
            if (t - tf).abs() < 1e-9 * h { tf } else { t }
        };
        let mut o = self.blank();
        let input = input.filter(|_| r.f.inputs > 0);
        let w = r.f.width.max(1);
        let feed = |s: &mut Sim, from: u64, n: u64| -> Vec<f64> {
            let Some((ts, ys, c)) = input else { return vec![] };
            (from..from + n).flat_map(|k| {
                s.feed(time(k), ts, ys, *c);
                s.external.iter().flatten().copied().collect::<Vec<_>>()
            }).collect()
        };
        let mut x = vec![0.0; self.nx];
        let mut watch = Watch::new();
        let mut done = 0u64;
        // Put the rows of some steps where the engine would leave them.
        let mut take = |s: &mut Sim, it: &mut Interp, rows: &[f64], o: &mut Outcome, done: &mut u64| -> R<()> {
            for row in rows.chunks_exact(w) {
                let mut k = 0;
                for i in &r.seen {
                    let n = s.y[*i].len();
                    s.y[*i].copy_from_slice(&row[k..k + n]);
                    k += n;
                }
                x.copy_from_slice(&row[k..k + s.nx]);
                s.record(time(*done), &s.y, &x, o);
                *done += 1;
            }
            if *done > 0 {
                s.watch(it, time(*done - 1), o, &mut watch)?;
            }
            if o.t.len() * w > 200_000_000 {
                return err("The simulation has produced too much data. Use a larger step or a shorter time.");
            }
            Ok(())
        };
        let halt = |it: &Interp| -> R<bool> {
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            Ok(it.sim.control.stop.load(Ordering::Relaxed))
        };
        if r.rapid {
            let bad = |e: std::io::Error| MError::new("Simulink:Accelerator:Run", format!("The compiled model could not run: {e}"));
            let dir = r.at.with_extension(format!("{}_{}", std::process::id(), it.sim.control.runs.fetch_add(1, Ordering::Relaxed)));
            std::fs::create_dir_all(&dir).map_err(bad)?;
            let (a, b) = (dir.join("in"), dir.join("out"));
            let mut v = vec![steps, tf, input.is_some() as u8 as f64];
            v.extend(&r.f.params);
            if input.is_some() {
                if !steps.is_finite() {
                    let _ = std::fs::remove_dir_all(&dir);
                    return err("A run without end cannot read external inputs in this mode.");
                }
                v.extend(feed(self, 0, steps as u64));
            }
            std::fs::write(&a, v.iter().flat_map(|v| v.to_ne_bytes()).collect::<Vec<u8>>()).map_err(bad)?;
            let mut c = std::process::Command::new(&r.at);
            c.arg(&a).arg(&b).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
            crate::builtins::mex::quiet(&mut c);
            let child = c.spawn();
            if child.is_err() {
                let _ = std::fs::remove_dir_all(&dir);
            }
            let mut c = Child(child.map_err(bad)?, dir);
            let mut wait = 1;
            let status = loop {
                if let Some(s) = c.0.try_wait().map_err(bad)? {
                    break Some(s);
                }
                if halt(it)? {
                    break None;
                }
                let made = std::fs::metadata(&b).map_or(0, |m| m.len()) / 8 / w as u64;
                it.sim.control.time.store(time(made).to_bits(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(wait));
                wait = (wait * 2).min(20);
            };
            let mut said = String::new();
            if status.is_some() {
                use std::io::Read;
                let _ = c.0.stderr.take().unwrap().take(10_000).read_to_string(&mut said);
            } else {
                // What it wrote before it was stopped still counts.
                let _ = c.0.kill();
                let _ = c.0.wait();
            }
            let rows: Vec<f64> = std::fs::read(&b).map_err(bad)?.chunks_exact(8).map(|b| f64::from_ne_bytes(b.try_into().unwrap())).collect();
            drop(c);
            if status.is_some_and(|s| !s.success()) {
                return err_id("Simulink:Engine:Error", format!("Error in '{}' at time {}: {}", self.model, crate::format::g(time((rows.len() / w).max(1) as u64 - 1), 6), if said.is_empty() { "the program ended unexpectedly." } else { said.trim() }));
            }
            take(self, it, &rows, &mut o, &mut done)?;
        } else {
            let l = Library::open(&r.at)?;
            // SAFETY: the generated code reads as many parameters as were counted for it.
            unsafe { (l.start)(r.f.params.as_ptr(), tf) };
            let mut rows = vec![0.0; 256 * w];
            loop {
                let c = &it.sim.control;
                let single = c.pause.load(Ordering::Relaxed) || c.steps.load(Ordering::Relaxed) > 0;
                let n = (steps - done as f64).min(if single { 1.0 } else { 256.0 }) as u64;
                let u = feed(self, done, n);
                // SAFETY: there is room for `n` rows, and there are inputs for `n` steps.
                let k = unsafe { (l.run)(n as i64, if u.is_empty() { std::ptr::null() } else { u.as_ptr() }, rows.as_mut_ptr()) } as u64;
                let e = unsafe { (l.error)() };
                if !e.is_null() {
                    // SAFETY: the code keeps its message as text that ends in a zero.
                    let e = unsafe { CStr::from_ptr(e) }.to_string_lossy().into_owned();
                    return err_id("Simulink:Engine:Error", format!("Error in '{}' at time {}: {e}", self.model, crate::format::g(time(done + k.max(1) - 1), 6)));
                }
                take(self, it, &rows[..k as usize * w], &mut o, &mut done)?;
                if k < n || done as f64 >= steps || halt(it)? || unsafe { (l.stopped)() } != 0 {
                    break;
                }
            }
        }
        o.displays = self.displays.iter().map(|(p, n)| (p.clone(), self.y[self.nodes[*n].ins[0]].clone())).collect();
        Ok(o)
    }
}
