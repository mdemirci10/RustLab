//! S-functions of level 2 written in C or C++ and compiled with `mex`.
use super::engine::{from, Rate};
use super::kernel::*;
use super::Block;
use crate::builtins::mex::block::{get, put, Data, Do, Instance, Offer};
use crate::interp::Interp;
use crate::value::*;
use std::path::{Path, PathBuf};

/// Data types in the order of `simstruc.h`.
const TYPES: [Class; 9] = [Class::Double, Class::Single, Class::Int8, Class::UInt8, Class::Int16, Class::UInt16, Class::Int32, Class::UInt32, Class::Logical];
const FCN_CALL: i32 = 9;
/// States that nobody has set yet. It is as good as zero, but no real state has it.
fn unset() -> f64 {
    f64::from_bits(1)
}

pub(in crate::sim) struct Compiled {
    b: Instance,
    pub file: PathBuf,
    pub params: Vec<Value>,
    /// What was offered to it, in order: what, port, size, data type, complex.
    pub offers: Vec<(i32, usize, Vec<usize>, i32, bool)>,
    /// It has mdlUpdate.
    pub updates: bool,
    /// Sample time and offset of each task.
    pub tasks: Vec<(f64, f64)>,
    outs: Option<Ty>,
    /// The inputs that decided the sizes, and the class of each port.
    pub seen: Vec<Ty>,
    classes: Vec<Class>,
    pub out_types: Vec<(Class, usize, bool)>,
    pub nx: usize,
    crossings: bool,
    marks: Vec<f64>,
    begun: bool,
    /// The states start anew.
    anew: bool,
    pub calls: bool,
    /// Next hit of a variable sample time.
    next: f64,
    stop: f64,
    pub step: Option<f64>,
}
/// Times of the simulation that S-functions may ask for.
pub struct Span {
    pub stop: f64,
    /// Step of a fixed-step solver, when it is known.
    pub step: Option<f64>,
}
/// The kernel, its rate, and further rates at which it has to run.
pub fn block(it: &mut Interp, file: &Path, params: Vec<Value>, b: &Block, path: &str, span: Span) -> R<(Boxed, Rate, Vec<Rate>)> {
    let e = |e: MError| from(path, e);
    let mut s = Instance::new(it, file, path, params.clone()).map_err(e)?;
    s.run(it, Do::SampleTimes).map_err(e)?;
    let bad = |m: String| err_id("Simulink:SFunctions:SampleTime", format!("Error in '{path}': {m}"));
    let have = (s.num(get::INPUTS, 0) as usize, s.num(get::OUTPUTS, 0) as usize);
    let given = b.ports();
    if have != given {
        return err(format!("Error in '{path}': the S-function has {} inputs and {} outputs, but the block has {} and {}. Set its FunctionName again.", have.0, have.1, given.0, given.1));
    }
    let mut tasks: Vec<(f64, f64)> = (0..s.num(get::TASKS, 0) as usize).map(|k| (s.num(get::TIME, k), s.num(get::OFFSET, k))).collect();
    if tasks.is_empty() {
        tasks.push((-1.0, 0.0));
    }
    let many = tasks.len() > 1;
    for (ts, off) in &tasks {
        if !(*ts >= 0.0 || *ts == -1.0 && !many || *ts == -2.0 && !many) || *ts > 0.0 && ts.is_finite() && !(*off >= 0.0 && off < ts) {
            return bad(format!("the S-function gives the sample time {} with the offset {}, which is not valid{}.", crate::format::g(*ts, 6), crate::format::g(*off, 6), if many { " among several" } else { "" }));
        }
    }
    let every = |t: &(f64, f64)| (t.0 > 0.0 && t.0.is_finite()).then_some(Rate::Every(t.0, t.1));
    let rate = match tasks[0] {
        _ if many => Rate::Continuous,
        t if t.0 == 0.0 || t.0 == -2.0 => Rate::Continuous,
        t => every(&t).unwrap_or(Rate::Inherit),
    };
    let more = if many { tasks.iter().filter_map(every).collect() } else { vec![] };
    let calls = s.num(get::CALLS, 0) != 0.0;
    let crossings = s.has(Do::Crossings);
    let updates = s.has(Do::Update);
    Ok((Box::new(Compiled { b: s, file: file.into(), params, offers: vec![], updates, tasks, outs: None, seen: vec![], classes: vec![], out_types: vec![], nx: 0, crossings, marks: vec![], begun: false, anew: false, calls, next: f64::NEG_INFINITY, stop: span.stop, step: span.step }), rate, more))
}
pub fn ports(it: &mut Interp, file: &Path, params: Vec<Value>, path: &str) -> R<(usize, usize)> {
    let s = Instance::new(it, file, path, params)?;
    Ok((s.num(get::INPUTS, 0) as usize, s.num(get::OUTPUTS, 0) as usize))
}

impl Compiled {
    /// Width of an input, and whether it is held as pairs of real and imaginary parts.
    pub fn width(&self, k: usize) -> (usize, bool) {
        (self.b.num(get::WIDTH, k) as usize, self.b.num(get::COMPLEX, k) > 0.0)
    }
    fn offer(&mut self, it: &mut Interp, what: Offer, port: usize, d: &[usize], ty: i32, complex: bool) -> R<()> {
        self.offers.push((what as i32, port, d.to_vec(), ty, complex));
        self.b.offer(it, what, port, d, ty, complex)
    }
    fn variable(&self) -> bool {
        self.tasks[0].0 == -2.0
    }
    fn dims(&self, k: usize, out: usize) -> Vec<usize> {
        let o = if out == 1 { get::OUT } else { 0 };
        (0..self.b.num(get::NDIMS + o, k).max(1.0) as usize).map(|d| self.b.num2(get::DIM + o, k, d).max(0.0) as usize).collect()
    }
    /// Types of the outputs, unless they wait for the inputs.
    fn out_ty(&self) -> R<Option<Ty>> {
        let mut v = vec![];
        for k in 0..self.b.num(get::OUTPUTS, 0) as usize {
            let g = |w| self.b.num(w + get::OUT, k) as i32;
            if g(get::WIDTH) < 0 || g(get::TYPE) < 0 || g(get::COMPLEX) < 0 {
                return Ok(None);
            }
            let class = match TYPES.get(g(get::TYPE) as usize) {
                Some(c) => *c,
                None if g(get::TYPE) == FCN_CALL => Class::Double,
                None => return err(format!("output {} of the S-function has an unknown data type.", k + 1)),
            };
            if g(get::WIDTH) == 0 {
                return err(format!("output {} of the S-function has no elements.", k + 1));
            }
            v.push(Ty { complex: g(get::COMPLEX) > 0, ..Ty::new(self.dims(k, 1), class) });
        }
        Ok(Some(match v.len() {
            0 => Ty::one(),
            1 => v.remove(0),
            _ => Ty::parts(v),
        }))
    }
    /// Agree on sizes and data types, then let the S-function set up its work vectors.
    fn settle(&mut self, it: &mut Interp, u: &[&Ty]) -> R<()> {
        let n = u.len();
        let clash = |m: String| err_id("Simulink:Engine:Dimensions", m);
        let expands = self.b.num(get::EXPANDS, 0) != 0.0;
        let num = |s: &Self, w: i32, k: usize| s.b.num(w, k) as i32;
        let mut widest: Option<Vec<usize>> = None;
        for t in u {
            if t.bus.is_some() {
                return clash("an S-function does not take a bus. Use a Bus Selector.".into());
            }
            if widest.as_ref().is_none_or(|d| d.iter().product::<usize>() < t.numel()) {
                widest = Some(t.dims.clone());
            }
        }
        let widest = widest.unwrap_or(vec![1]);
        let (mut any, mut kind, mut complex) = (None, None, None);
        for (k, t) in u.iter().enumerate() {
            let Some(id) = TYPES.iter().position(|c| *c == t.class) else { return err(format!("an S-function cannot take signals of the class {}.", t.class.name())) };
            if num(self, get::WIDTH, k) < 0 {
                let d = if expands && t.numel() == 1 { widest.clone() } else { t.dims.clone() };
                self.offer(it, Offer::In, k, &d, 0, false)?;
                any = any.or(Some(d));
            }
            let w = num(self, get::WIDTH, k);
            if w != t.numel() as i32 && !(t.numel() == 1 && expands && w > 0) {
                return clash(format!("input {} has width {}, but the S-function needs {w}.", k + 1, t.numel()));
            }
            if num(self, get::TYPE, k) < 0 {
                self.offer(it, Offer::InType, k, &[], id as i32, false)?;
                kind = kind.or(Some(id));
            }
            let want = num(self, get::TYPE, k);
            if want != id as i32 {
                let name = |k: i32| usize::try_from(k).ok().and_then(|k| TYPES.get(k)).map_or("unknown", |c| if *c == Class::Logical { "boolean" } else { c.name() });
                return err_id("Simulink:Engine:DataType", format!("input {} has the data type {}, but the S-function needs {}. Put a Data Type Conversion block in front.", k + 1, name(id as i32), name(want)));
            }
            if num(self, get::COMPLEX, k) < 0 {
                self.offer(it, Offer::InComplex, k, &[], 0, t.complex)?;
                complex = complex.or(Some(t.complex));
            }
            if t.complex && num(self, get::COMPLEX, k) <= 0 {
                return err(format!("input {} is complex, but the S-function takes real signals.", k + 1));
            }
        }
        // Inputs that take what comes must agree, unless the S-function decides for itself.
        let no = self.b.num(get::OUTPUTS, 0) as usize;
        let open = |s: &Self, w: i32| (0..no).any(|k| num(s, w + get::OUT, k) < 0);
        if open(self, get::WIDTH) {
            self.offer(it, Offer::Defaults, 0, &widest, 0, false)?;
        }
        if open(self, get::TYPE) {
            self.offer(it, Offer::DefaultTypes, 0, &[], 0, false)?;
        }
        for k in 0..no {
            if num(self, get::WIDTH + get::OUT, k) < 0 {
                let d = any.clone().unwrap_or(widest.clone());
                self.offer(it, Offer::Out, k, &if expands { widest.clone() } else { d }, 0, false)?;
            }
            if num(self, get::TYPE + get::OUT, k) < 0 {
                self.offer(it, Offer::OutType, k, &[], kind.unwrap_or(0) as i32, false)?;
            }
            if num(self, get::COMPLEX + get::OUT, k) < 0 {
                self.offer(it, Offer::OutComplex, k, &[], 0, complex.unwrap_or(false))?;
            }
        }
        self.outs = self.out_ty()?;
        if self.outs.is_none() {
            return clash("the S-function does not settle the size or data type of its outputs.".into());
        }
        self.classes = u.iter().map(|t| t.class).collect();
        self.seen = u.iter().map(|t| (*t).clone()).collect();
        self.out_types = (0..no).map(|k| {
            let t = num(self, get::TYPE + get::OUT, k) as usize;
            (TYPES.get(t).copied().unwrap_or(Class::Double), num(self, get::WIDTH + get::OUT, k) as usize, num(self, get::COMPLEX + get::OUT, k) > 0)
        }).collect();
        debug_assert_eq!(self.seen.len(), n);
        self.b.run(it, Do::WorkWidths)?;
        self.nx = self.b.num(get::STATES, 0).max(0.0) as usize;
        if self.nx > 0 && !self.b.has(Do::Derivatives) {
            return err("the S-function has continuous states, but no mdlDerivatives.");
        }
        Ok(())
    }
    /// Pass time, inputs and states on. False if no task is due.
    fn enter(&mut self, c: &Ctx, u: &In, x: &[f64]) -> bool {
        let mut due = false;
        for (k, (ts, off)) in self.tasks.iter().enumerate() {
            let hit = match *ts {
                0.0 => c.major || *off == 0.0,
                -2.0 => c.major && c.t >= self.next - 1e-13 * c.t.abs(),
                _ if self.tasks.len() == 1 => c.hit && c.major || *ts == -1.0,
                t if t.is_infinite() => c.major,
                t => {
                    let n = ((c.t - off) / t).round();
                    c.major && n >= 0.0 && (off + n * t - c.t).abs() <= 1e-9 * t + 1e-13 * c.t.abs()
                }
            };
            self.b.set(put::HIT, k, hit as u8 as f64);
            due |= hit;
        }
        self.b.set(put::T, 0, c.t);
        self.b.set(put::MAJOR, 0, c.major as u8 as f64);
        self.b.write(Data::States, 0, Class::Double, 1, 0, x);
        for k in 0..self.classes.len() {
            let (t, v) = (&self.seen[k], u.u(k));
            let (n, w) = (t.numel(), self.b.num(get::WIDTH, k) as usize);
            let wide: Vec<f64>;
            let v = if n == w { v } else {
                wide = v.iter().flat_map(|x| std::iter::repeat_n(*x, w)).collect();
                &wide
            };
            let class = self.classes[k];
            if self.b.num(get::COMPLEX, k) > 0.0 {
                self.b.write(Data::In, k, class, 2, 0, &v[..w]);
                self.b.write(Data::In, k, class, 2, 1, if t.complex { &v[w..] } else { &[] });
            } else {
                self.b.write(Data::In, k, class, 1, 0, v);
            }
        }
        due
    }
    fn states_of(&self) -> Vec<f64> {
        self.b.read(Data::States, 0, Class::Double, 1, 0, self.nx)
    }
    /// The first call happens once a run has begun, when time and inputs are at hand.
    fn begin(&mut self, c: &mut Ctx, u: &In, x: &mut [f64]) -> R<()> {
        if self.begun && !self.anew {
            return Ok(());
        }
        if self.begun && c.first() {
            // Another run with the same block.
            self.b.run(c.it, Do::Terminate)?;
            self.b.run(c.it, Do::WorkWidths)?;
            self.begun = false;
        }
        if self.variable() && c.ts.is_some() {
            return err_id("Simulink:SFunctions:SampleTime", "a variable sample time needs a variable-step solver.");
        }
        self.enter(c, u, &vec![0.0; x.len()]);
        self.b.set(put::FIRST, 0, !self.begun as u8 as f64);
        if !self.begun {
            self.next = f64::NEG_INFINITY;
            self.b.set(put::START, 0, c.t);
            self.b.set(put::FINAL, 0, self.stop);
            self.b.set(put::FIXED, 0, self.step.map_or(0.0, |h| if h > 0.0 { h } else { c.ts.unwrap_or(0.0) }));
            self.b.set(put::STOP, 0, 0.0);
            if self.tasks[0].0 == -1.0 {
                self.b.set(put::TIME, 0, c.ts.unwrap_or(0.0));
            }
            self.b.run(c.it, Do::Start)?;
        }
        self.b.run(c.it, Do::Conditions)?;
        // States given for the whole model go before those of the block.
        if x.iter().all(|v| *v == unset()) {
            x.copy_from_slice(&self.states_of());
        }
        self.b.set(put::FIRST, 0, 0.0);
        (self.begun, self.anew) = (true, false);
        Ok(())
    }
    fn ask_stop(&self, c: &Ctx) {
        if self.b.num(get::STOP, 0) != 0.0 {
            c.it.sim.control.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
impl Kernel for Compiled {
    fn compiled(&self) -> Option<&Compiled> {
        Some(self)
    }
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        if self.outs.is_none() {
            match u.iter().copied().collect::<Option<Vec<_>>>() {
                Some(u) => self.settle(it, &u)?,
                None => return self.out_ty(),
            }
        }
        Ok(self.outs.clone())
    }
    fn prepare(&mut self, it: &mut Interp, _: &Ty, u: &[&Ty]) -> R<()> {
        if self.outs.is_none() {
            self.settle(it, u)?;
        }
        if self.seen.iter().ne(u.iter().copied()) {
            return err_id("Simulink:Engine:Dimensions", "cannot decide the width of an input. Give the initial condition in the loop its full size.");
        }
        Ok(())
    }
    fn states(&self) -> usize {
        self.nx
    }
    fn init(&mut self, x: &mut [f64]) {
        x.fill(unset());
        self.anew = true;
    }
    fn feeds(&self, k: usize) -> bool {
        self.b.num(get::FEEDS, k) != 0.0
    }
    fn held(&self) -> Held {
        if self.nx > 0 || self.tasks.contains(&(0.0, 0.0)) {
            Held::Smooth
        } else if self.tasks[0].0 == -1.0 {
            Held::Inputs
        } else {
            Held::Jumps
        }
    }
    fn always(&self) -> bool {
        self.calls
    }
    fn sampled(&self) -> bool {
        self.tasks[0].0 == -1.0
    }
    fn loose(&self) -> bool {
        true
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        self.begin(c, u, x)?;
        if !self.enter(c, u, x) {
            if self.calls {
                o[..self.out_types[0].1].fill(0.0);
            }
            return Ok(());
        }
        self.b.run(c.it, Do::Outputs)?;
        self.ask_stop(c);
        if c.major && self.nx > 0 {
            x.copy_from_slice(&self.states_of());
        }
        let mut at = 0;
        for (k, (class, n, complex)) in self.out_types.iter().enumerate() {
            let step = 1 + *complex as usize;
            for part in 0..step {
                o[at..at + n].copy_from_slice(&self.b.read(Data::Out, k, *class, step, part, *n));
                at += n;
            }
        }
        if self.crossings {
            let n = self.b.num(get::CROSSINGS, 0).max(0.0) as usize;
            self.b.run(c.it, Do::Crossings)?;
            self.marks = self.b.read(Data::Crossings, 0, Class::Double, 1, 0, n);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, x: &[f64], _: &[f64]) -> R<()> {
        if !self.enter(c, u, x) || !c.hit {
            return Ok(());
        }
        // The next time follows from the states this step began with.
        if self.variable() {
            self.b.run(c.it, Do::NextHit)?;
            self.next = self.b.num(get::NEXT, 0);
            if !(self.next > c.t) {
                return err_id("Simulink:SFunctions:SampleTime", format!("the next sample time {} does not lie after the present time {}.", crate::format::g(self.next, 6), crate::format::g(c.t, 6)));
            }
        }
        self.b.run(c.it, Do::Update)?;
        self.ask_stop(c);
        if self.nx > 0 && self.states_of() != x {
            return err("the S-function changes continuous states in mdlUpdate. Do that in mdlOutputs, at a major step.");
        }
        Ok(())
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        if self.nx > 0 {
            self.enter(c, u, x);
            self.b.write(Data::Slopes, 0, Class::Double, 1, 0, &vec![0.0; self.nx]);
            self.b.run(c.it, Do::Derivatives)?;
            dx.copy_from_slice(&self.b.read(Data::Slopes, 0, Class::Double, 1, 0, self.nx));
        }
        Ok(())
    }
    fn crossings(&self, _: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        self.marks.iter().for_each(|v| push(*v));
    }
    fn event(&self, _: f64) -> f64 {
        if self.variable() && self.begun { self.next } else { f64::INFINITY }
    }
    fn finish(&mut self, it: &mut Interp) -> R<()> {
        self.b.run(it, Do::Terminate)
    }
}
