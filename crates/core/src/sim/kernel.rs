//! What a block's computation is made of: signal types, and the interface the engine
//! uses for all blocks that it does not evaluate itself.
use super::mask::Vars;
use crate::interp::Interp;
use crate::value::*;
use std::rc::Rc;

/// Edges and levels that act as triggers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge {
    Rising,
    Falling,
    Either,
    Level,
}
impl Edge {
    pub fn new(s: &str) -> Edge {
        match s.to_lowercase().as_str() {
            "falling" => Edge::Falling,
            "either" => Edge::Either,
            "level" => Edge::Level,
            _ => Edge::Rising,
        }
    }
    pub fn hit(self, a: f64, b: f64) -> bool {
        let up = (a <= 0.0 && b > 0.0) || (a < 0.0 && b == 0.0);
        let down = (a >= 0.0 && b < 0.0) || (a > 0.0 && b == 0.0);
        match self {
            Edge::Rising => up,
            Edge::Falling => down,
            Edge::Either => up || down,
            Edge::Level => b != 0.0,
        }
    }
}

/// A fixed-point type. Signals hold the real values, which are multiples of the slope plus the bias.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub signed: bool,
    pub bits: u32,
    pub slope: f64,
    pub bias: f64,
}
impl Fix {
    /// The integers it can store.
    pub fn range(&self) -> (f64, f64) {
        let half = 2f64.powi(self.bits as i32 - 1);
        if self.signed { (-half, half - 1.0) } else { (0.0, 2.0 * half - 1.0) }
    }
    pub fn text(&self) -> String {
        let num = |x: f64| crate::format::g(x, 6).replace('-', "n").replace('.', "p");
        let e = self.slope.log2();
        let mut s = format!("{}fix{}", if self.signed { 's' } else { 'u' }, self.bits);
        if e != 0.0 {
            s += &if e.fract() != 0.0 { format!("_S{}", num(self.slope)) } else if e < 0.0 { format!("_En{}", -e) } else { format!("_E{e}") };
        }
        if self.bias != 0.0 {
            s += &format!("_B{}", num(self.bias));
        }
        s
    }
}
/// Dimensions and class of a signal. Its values are kept in one flat list: complex
/// signals as all real parts, then all imaginary ones; buses as their elements in turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Ty {
    /// One entry for a vector without direction, else rows, columns and so on.
    pub dims: Vec<usize>,
    pub class: Class,
    /// Its class is double then.
    pub fix: Option<Fix>,
    pub complex: bool,
    pub bus: Option<Rc<Vec<(String, Ty)>>>,
}
impl Ty {
    pub fn new(dims: Vec<usize>, class: Class) -> Ty {
        Ty { dims, class, fix: None, complex: false, bus: None }
    }
    pub fn wide(n: usize) -> Ty {
        Ty::new(vec![n], Class::Double)
    }
    pub fn one() -> Ty {
        Ty::wide(1)
    }
    pub fn logical(n: usize) -> Ty {
        Ty::new(vec![n], Class::Logical)
    }
    pub fn bus(v: Vec<(String, Ty)>) -> Ty {
        Ty { bus: Some(Rc::new(v)), ..Ty::one() }
    }
    /// The outputs of a block with several.
    pub fn parts(v: Vec<Ty>) -> Ty {
        Ty::bus(v.into_iter().map(|t| (String::new(), t)).collect())
    }
    pub fn numel(&self) -> usize {
        self.dims.iter().product()
    }
    /// How many numbers represent the signal.
    pub fn len(&self) -> usize {
        match &self.bus {
            Some(b) => b.iter().map(|x| x.1.len()).sum(),
            None => self.numel() * (1 + self.complex as usize),
        }
    }
    pub fn rows(&self) -> usize {
        self.dims[0]
    }
    pub fn cols(&self) -> usize {
        self.dims.get(1).copied().unwrap_or(1)
    }
    pub fn matrix(&self) -> bool {
        self.dims.len() > 1 && !self.dims.iter().skip(1).all(|d| *d == 1)
    }
    pub fn like(&self, dims: Vec<usize>) -> Ty {
        Ty { dims, ..self.clone() }
    }
    pub fn of(v: &Value) -> R<Ty> {
        if let Value::Struct(s) = v {
            if s.elems.data.len() == 1 {
                return Ok(Ty::bus(s.keys.iter().zip(&s.elems.data[0]).map(|(k, v)| Ok((k.to_string(), Ty::of(v)?))).collect::<R<_>>()?));
            }
        }
        let t = v.tensor()?;
        if t.re.is_empty() {
            return err("A signal must not be empty.");
        }
        let dims = if t.dims.len() == 2 && t.dims[1] == 1 { vec![t.dims[0]] } else { t.dims.clone() };
        Ok(Ty { dims, class: if t.class == Class::Char { Class::Double } else { t.class }, fix: None, complex: t.im.is_some(), bus: None })
    }
    /// The signal as a value programs can work with.
    pub fn value(&self, d: &[f64]) -> Value {
        if let Some(b) = &self.bus {
            let mut k = 0;
            let mut s = StructArr::from_pairs(vec![]);
            for (n, t) in b.iter() {
                s.set(n, t.value(&d[k..k + t.len()]));
                k += t.len();
            }
            return s.into();
        }
        let n = self.numel();
        let dims = if self.dims.len() == 1 { vec![n, 1] } else { self.dims.clone() };
        let mut t = Tensor::with_class(dims, d[..n].to_vec(), self.class);
        if self.complex {
            t.im = Some(d[n..].to_vec());
        }
        Value::Num(Rc::new(t))
    }
    /// Numbers of a value that has this type; none if it has another one.
    pub fn store(&self, v: &Value, o: &mut [f64]) -> bool {
        if let (Some(b), Value::Struct(s)) = (&self.bus, v) {
            let mut k = 0;
            return b.iter().all(|(n, t)| {
                let r = s.get(n).is_some_and(|v| t.store(v, &mut o[k..k + t.len()]));
                k += t.len();
                r
            });
        }
        let Ok(t) = v.tensor() else { return false };
        let n = self.numel();
        if t.re.len() != n || t.im.is_some() && !self.complex || self.bus.is_some() {
            return false;
        }
        o[..n].copy_from_slice(&t.re);
        if self.complex {
            (0..n).for_each(|i| o[n + i] = t.imag(i));
        }
        true
    }
    /// The element a dotted path leads to, and where its numbers start.
    pub fn find(&self, path: &str) -> Option<(usize, &Ty)> {
        let (mut at, mut t) = (0, self);
        for p in path.split('.') {
            let b = t.bus.as_ref()?;
            let i = b.iter().position(|x| x.0 == p)?;
            at += b[..i].iter().map(|x| x.1.len()).sum::<usize>();
            t = &b[i].1;
        }
        Some((at, t))
    }
    pub fn text(&self) -> String {
        if self.bus.is_some() {
            return "bus".into();
        }
        let n = match self.fix {
            Some(f) => f.text(),
            None if self.class == Class::Logical => "boolean".into(),
            None => self.class.name().to_string(),
        };
        format!("{n}{}", if self.complex { " (c)" } else { "" })
    }
}
/// The class that arithmetic on these gives.
pub fn joint_class<'a>(v: impl Iterator<Item = &'a Ty>) -> Class {
    let v: Vec<Class> = v.map(|t| t.class).collect();
    if v.contains(&Class::Double) {
        return Class::Double;
    }
    if v.contains(&Class::Single) {
        return Class::Single;
    }
    v.into_iter().filter(|c| c.is_int()).max_by(|a, b| a.int_range().unwrap().1.total_cmp(&b.int_range().unwrap().1)).unwrap_or(Class::Double)
}
/// Dimensions of a result that works element by element.
pub fn joint(v: &[&Ty]) -> R<Vec<usize>> {
    let mut d = vec![1];
    for t in v {
        if t.bus.is_some() {
            return err_id("Simulink:Engine:Dimensions", "this block does not take a bus. Use a Bus Selector.");
        }
        let n: usize = d.iter().product();
        if t.numel() == 1 {
            continue;
        }
        if n == 1 || n == t.numel() && d.len() == 1 {
            d = t.dims.clone();
        } else if n != t.numel() || t.dims.len() > 1 && d.len() > 1 && t.dims != d {
            return err_id("Simulink:Engine:Dimensions", format!("the inputs have different widths or dimensions ({} and {}).", dims_str(&d, "x"), dims_str(&t.dims, "x")));
        }
    }
    Ok(d)
}

/// The inputs of a block.
pub struct In<'a> {
    pub y: &'a [Vec<f64>],
    pub ty: &'a [Ty],
    pub ins: &'a [usize],
}
impl In<'_> {
    pub fn len(&self) -> usize {
        self.ins.len()
    }
    pub fn u(&self, k: usize) -> &[f64] {
        &self.y[self.ins[k]]
    }
    pub fn ty(&self, k: usize) -> &Ty {
        &self.ty[self.ins[k]]
    }
    /// Element `i` of input `k`; scalars stand for vectors of any length.
    pub fn at(&self, k: usize, i: usize) -> f64 {
        at(self.u(k), i)
    }
    pub fn value(&self, k: usize) -> Value {
        self.ty(k).value(self.u(k))
    }
}
#[inline]
pub fn at(v: &[f64], i: usize) -> f64 {
    if v.len() == 1 { v[0] } else { v[i] }
}
pub struct Ctx<'a> {
    pub it: &'a mut Interp,
    pub t: f64,
    /// A step of the simulation, not a trial of the solver.
    pub major: bool,
    /// It is the block's own sample time.
    pub hit: bool,
    /// Time of the last major step; minus infinity before the first.
    pub last: f64,
    pub ts: Option<f64>,
}
impl Ctx<'_> {
    pub fn first(&self) -> bool {
        self.last == f64::NEG_INFINITY
    }
    /// The sample time, or the time since the last step.
    pub fn step(&self) -> f64 {
        self.ts.unwrap_or(if self.last.is_finite() { self.t - self.last } else { 0.0 })
    }
}
/// How an output moves between major steps.
#[derive(Clone, Copy, PartialEq)]
pub enum Held {
    /// Only at major steps.
    Jumps,
    /// With time or states.
    Smooth,
    /// As the inputs do.
    Inputs,
}
pub trait Kernel {
    /// An S-function in C, for the code generator.
    fn compiled(&self) -> Option<&super::cfun::Compiled> {
        None
    }
    /// The type of the output, once the inputs that decide it are known.
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>>;
    /// All types are settled.
    fn prepare(&mut self, _it: &mut Interp, _out: &Ty, _u: &[&Ty]) -> R<()> {
        Ok(())
    }
    /// Number of continuous states.
    fn states(&self) -> usize {
        0
    }
    /// Back to the initial states.
    fn init(&mut self, _x: &mut [f64]) {}
    /// Whether the output needs the present value of input `k`.
    fn feeds(&self, _k: usize) -> bool {
        true
    }
    fn held(&self) -> Held {
        Held::Inputs
    }
    /// Runs at every major step, though it has a sample time.
    fn always(&self) -> bool {
        false
    }
    /// Works on samples and therefore needs a sample time.
    fn sampled(&self) -> bool {
        false
    }
    /// It takes a sample time from its inputs if there is one, and runs at every step otherwise.
    fn loose(&self) -> bool {
        false
    }
    /// Time between outputs, as a multiple of that between inputs.
    fn pace(&self) -> f64 {
        1.0
    }
    /// Compute the output. May run several times for one step, so it must not change states for good.
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()>;
    /// The step is final.
    fn commit(&mut self, _c: &mut Ctx, _u: &In, _x: &[f64], _o: &[f64]) -> R<()> {
        Ok(())
    }
    /// Whether the block remembers things that change its outputs at once.
    fn recalls(&self) -> bool {
        false
    }
    /// Bring what is remembered, and at the start the states, up to date with the inputs. True asks to compute all outputs again.
    fn settle(&mut self, _c: &mut Ctx, _u: &In, _x: &mut [f64]) -> R<bool> {
        Ok(false)
    }
    fn derivative(&mut self, _c: &mut Ctx, _u: &In, _x: &[f64], _dx: &mut [f64]) -> R<()> {
        Ok(())
    }
    /// Values whose change of sign marks a jump.
    fn crossings(&self, _u: &In, _x: &[f64], _push: &mut dyn FnMut(f64)) {}
    /// The next time at which something happens.
    fn event(&self, _t: f64) -> f64 {
        f64::INFINITY
    }
    fn finish(&mut self, _it: &mut Interp) -> R<()> {
        Ok(())
    }
    /// Active states of a chart.
    fn active(&self) -> Option<Vec<String>> {
        None
    }
    /// For the code generator: the programs it runs, and the chart.
    fn calls(&self) -> Vec<&Calls> {
        vec![]
    }
    /// Names of the data stores it works with. They arrive after its other inputs.
    fn stores(&self) -> Vec<String> {
        vec![]
    }
    /// New contents of these stores after a step, by input.
    fn stored(&self) -> &[(usize, Vec<f64>)] {
        &[]
    }
    fn chart(&self) -> Option<&super::chart::Machine> {
        None
    }
}
pub type Boxed = Box<dyn Kernel>;

/// Evaluate text in the base workspace, with the variables of masks in front.
pub fn eval_in(it: &mut Interp, vars: &Vars, src: &str) -> R<Value> {
    if let Ok(v) = src.trim().parse::<f64>() {
        if src.trim().starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') {
            return Ok(v.into());
        }
    }
    let rest = it.frames.split_off(1);
    let mut old = vec![];
    for (n, v) in vars {
        old.push((n.clone(), it.frames[0].vars.insert(n.clone(), v.clone())));
    }
    let r = it.call("eval", vec![src.into()], 1);
    for (n, v) in old.into_iter().rev() {
        match v {
            Some(v) => it.frames[0].vars.insert(n, v),
            None => it.frames[0].vars.remove(&n),
        };
    }
    it.frames.truncate(1);
    it.frames.extend(rest);
    r?.into_iter().next().ok_or_else(|| MError::new("", "The expression has no value."))
}

// ---- general kernels ----

type Out = Box<dyn Fn(&Ctx, &In, &mut [f64]) -> R<()>>;
type Shape = Box<dyn Fn(&[&Ty]) -> R<Ty>>;
type Marks = Box<dyn Fn(&In, &mut dyn FnMut(f64))>;
/// A block without memory.
pub struct Fun {
    shape: Shape,
    f: Out,
    marks: Option<Marks>,
    held: Held,
}
impl Fun {
    pub fn new(shape: impl Fn(&[&Ty]) -> R<Ty> + 'static, f: impl Fn(&Ctx, &In, &mut [f64]) + 'static) -> Fun {
        Fun::checked(shape, move |c, u, o| {
            f(c, u, o);
            Ok(())
        })
    }
    pub fn checked(shape: impl Fn(&[&Ty]) -> R<Ty> + 'static, f: impl Fn(&Ctx, &In, &mut [f64]) -> R<()> + 'static) -> Fun {
        Fun { shape: Box::new(shape), f: Box::new(f), marks: None, held: Held::Inputs }
    }
    pub fn held(mut self, h: Held) -> Fun {
        self.held = h;
        self
    }
    /// Report where the result jumps or bends.
    pub fn marks(mut self, m: impl Fn(&In, &mut dyn FnMut(f64)) + 'static) -> Fun {
        self.marks = Some(Box::new(m));
        self
    }
}
fn known<'a>(u: &[Option<&'a Ty>]) -> Option<Vec<&'a Ty>> {
    u.iter().copied().collect()
}
impl Kernel for Fun {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        known(u).map(|u| (self.shape)(&u)).transpose()
    }
    fn held(&self) -> Held {
        self.held
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        (self.f)(c, u, o)
    }
    fn crossings(&self, u: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        if let Some(m) = &self.marks {
            m(u, push);
        }
    }
}
/// Types of results that work element by element.
pub fn each(class: Option<Class>) -> impl Fn(&[&Ty]) -> R<Ty> {
    move |u| {
        real(u)?;
        Ok(Ty::new(joint(u)?, class.unwrap_or(joint_class(u.iter().copied()))))
    }
}
pub fn real(u: &[&Ty]) -> R<()> {
    if u.iter().any(|t| t.complex) { err("this block does not take complex signals.") } else { Ok(()) }
}

type DOut = Box<dyn Fn(&Ctx, &In, &[f64], &mut [f64])>;
type DNext = Box<dyn Fn(&Ctx, &In, &mut Vec<f64>, &[f64])>;
type DStart = Box<dyn Fn(&Ty, &[&Ty]) -> R<Vec<f64>>>;
/// A block that remembers numbers from one step to the next.
pub struct Disc {
    shape: Shape,
    start: DStart,
    first: Vec<f64>,
    d: Vec<f64>,
    out: DOut,
    next: DNext,
    feeds: bool,
    sampled: bool,
    held: Held,
    marks: Option<Marks>,
    pace: f64,
}
impl Disc {
    pub fn new(shape: impl Fn(&[&Ty]) -> R<Ty> + 'static, start: impl Fn(&Ty, &[&Ty]) -> R<Vec<f64>> + 'static, out: impl Fn(&Ctx, &In, &[f64], &mut [f64]) + 'static, next: impl Fn(&Ctx, &In, &mut Vec<f64>, &[f64]) + 'static) -> Disc {
        Disc { shape: Box::new(shape), start: Box::new(start), first: vec![], d: vec![], out: Box::new(out), next: Box::new(next), feeds: true, sampled: true, held: Held::Jumps, marks: None, pace: 1.0 }
    }
    pub fn feeds(mut self, f: bool) -> Disc {
        self.feeds = f;
        self
    }
    /// Gives outputs faster or slower than inputs come.
    pub fn pace(mut self, r: f64) -> Disc {
        self.pace = r;
        self
    }
    /// Runs at every step rather than on samples.
    pub fn free(mut self, h: Held) -> Disc {
        (self.sampled, self.held) = (false, h);
        self
    }
    pub fn marks(mut self, m: impl Fn(&In, &mut dyn FnMut(f64)) + 'static) -> Disc {
        self.marks = Some(Box::new(m));
        self
    }
}
impl Kernel for Disc {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        known(u).map(|u| (self.shape)(&u)).transpose()
    }
    fn prepare(&mut self, _: &mut Interp, out: &Ty, u: &[&Ty]) -> R<()> {
        self.first = (self.start)(out, u)?;
        Ok(())
    }
    fn init(&mut self, _: &mut [f64]) {
        self.d = self.first.clone();
    }
    fn feeds(&self, _: usize) -> bool {
        self.feeds
    }
    fn held(&self) -> Held {
        self.held
    }
    fn sampled(&self) -> bool {
        self.sampled
    }
    fn pace(&self) -> f64 {
        self.pace
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        (self.out)(c, u, &self.d, o);
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], o: &[f64]) -> R<()> {
        if c.hit || !self.sampled {
            (self.next)(c, u, &mut self.d, o);
        }
        Ok(())
    }
    fn crossings(&self, u: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        if let Some(m) = &self.marks {
            m(u, push);
        }
    }
}
/// `v` spread over `n` elements.
pub fn spread(v: &[f64], n: usize) -> R<Vec<f64>> {
    match v.len() {
        1 => Ok(vec![v[0]; n]),
        k if k == n => Ok(v.to_vec()),
        k => err_id("Simulink:Engine:Dimensions", format!("the initial condition has {k} values, but the signal has width {n}.")),
    }
}

/// A function written in the MATLAB language.
pub struct Calls {
    pub f: Value,
    pub outs: usize,
    /// Arguments after the inputs, or in given places.
    pub fixed: Vec<(usize, Value)>,
    /// Its text, to begin again with fresh persistent variables.
    pub source: Option<String>,
    /// It keeps variables, so it only runs at major steps.
    pub keeps: bool,
    pub ty: Option<Ty>,
}
impl Calls {
    pub fn new(f: Value, outs: usize) -> Calls {
        Calls { f, outs, fixed: vec![], source: None, keeps: false, ty: None }
    }
    /// An expression such as `@(a,b) a*b`.
    pub fn formula(it: &mut Interp, s: &str, extra: Vec<Value>) -> R<Calls> {
        let f = it.call("str2func", vec![s.into()], 1)?.remove(0);
        let mut c = Calls::new(f, 1);
        c.fixed = extra.into_iter().map(|v| (usize::MAX, v)).collect();
        Ok(c)
    }
    fn call(&self, it: &mut Interp, mut a: Vec<Value>) -> R<Vec<Value>> {
        for (i, v) in &self.fixed {
            a.insert((*i).min(a.len()), v.clone());
        }
        let r = it.call_value(&self.f, a, self.outs)?;
        if r.len() < self.outs { err("the function did not return a value.") } else { Ok(r) }
    }
    fn trial(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let Some(u) = known(u) else { return Ok(None) };
        if self.ty.is_none() {
            let r = self.call(it, u.iter().map(|t| t.value(&vec![0.0; t.len()])).collect())?;
            let mut v = r.iter().map(Ty::of).collect::<R<Vec<_>>>()?;
            // Complex inputs may well give real results for zeros only.
            for (t, r) in v.iter_mut().zip(&r) {
                t.complex |= u.iter().any(|t| t.complex) && self.source.is_none() && !matches!(r, Value::Struct(_)) && {
                    let ones = |t: &Ty| t.value(&(0..t.len()).map(|k| 0.3 + 0.1 * k as f64).collect::<Vec<_>>());
                    self.call(it, u.iter().map(|t| ones(t)).collect())?.first().is_some_and(|v| v.tensor().is_ok_and(|t| t.im.is_some()))
                };
            }
            self.ty = Some(match self.outs {
                0 => Ty::one(),
                1 => v.pop().unwrap(),
                _ => Ty::parts(v),
            });
        }
        Ok(self.ty.clone())
    }
}
impl Kernel for Calls {
    fn calls(&self) -> Vec<&Calls> {
        vec![self]
    }
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        // A trial with zeros shows the sizes; its warnings mean nothing.
        it.warnings_off.push("all".into());
        let r = self.trial(it, u);
        it.warnings_off.pop();
        crate::linalg::WARN.with(|w| w.borrow_mut().take());
        r
    }
    fn init(&mut self, _: &mut [f64]) {
        if let Some(Ok(f)) = self.source.as_ref().map(|s| crate::interp::function_from(s)) {
            self.f = f;
        }
    }
    fn held(&self) -> Held {
        if self.keeps { Held::Jumps } else { Held::Inputs }
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        let r = self.call(c.it, (0..u.len()).map(|k| u.value(k)).collect())?;
        let changed = || err("the size of an output changed during the simulation, or it became complex.");
        let t = self.ty.as_ref().unwrap();
        match self.outs {
            0 => {}
            1 => {
                if !t.store(&r[0], o) {
                    return changed();
                }
            }
            _ => {
                let mut k = 0;
                for ((_, t), v) in t.bus.as_ref().unwrap().iter().zip(&r) {
                    if !t.store(v, &mut o[k..k + t.len()]) {
                        return changed();
                    }
                    k += t.len();
                }
            }
        }
        Ok(())
    }
}
/// Values recorded over time, as pairs in a flat list.
pub fn delayed(d: &[f64], t: f64, y0: f64) -> f64 {
    let n = d.len() / 2;
    if n == 0 || t < d[0] {
        return y0;
    }
    let (mut a, mut b) = (0, n);
    while a < b {
        let m = (a + b) / 2;
        if d[2 * m] <= t { a = m + 1 } else { b = m }
    }
    if n == 1 {
        return d[1];
    }
    // Past the end the last two points go on.
    let (p, q) = if a >= n { (n - 2, n - 1) } else { (a - 1, a) };
    if d[2 * q] == d[2 * p] {
        return d[2 * q + 1];
    }
    d[2 * p + 1] + (d[2 * q + 1] - d[2 * p + 1]) * (t - d[2 * p]) / (d[2 * q] - d[2 * p])
}

// ---- controllers and integrators ----

/// P, I and D parts with everything around them.
#[derive(Default)]
pub struct Pid {
    /// Two inputs, reference and measurement, with these weights.
    pub two: Option<(f64, f64)>,
    pub p: f64,
    pub i: f64,
    pub d: f64,
    /// Filter coefficient; none for a plain difference.
    pub n: Option<f64>,
    pub x0: (f64, f64),
    pub reset: Option<Edge>,
    pub lim: Option<(f64, f64)>,
    pub clamp: bool,
    pub kb: f64,
    pub kt: Option<f64>,
    pub discrete: bool,
    /// Share of the present input in the integrators: 0, 1 or 1/2.
    pub im: f64,
    pub fm: f64,
    pub w: usize,
    /// Integral, filter and last weighted input for each element, when discrete.
    pub s: Vec<f64>,
    pub old: f64,
}
impl Pid {
    /// Inputs of the P, I and D parts.
    fn e(&self, u: &In, k: usize) -> (f64, f64, f64) {
        match self.two {
            Some((b, c)) => (b * u.at(0, k) - u.at(1, k), u.at(0, k) - u.at(1, k), c * u.at(0, k) - u.at(1, k)),
            None => (u.at(0, k), u.at(0, k), u.at(0, k)),
        }
    }
    fn data(&self) -> usize {
        1 + self.two.is_some() as usize
    }
    fn limit(&self, v: f64) -> f64 {
        self.lim.map_or(v, |(lo, hi)| v.min(hi).max(lo))
    }
    /// The derivative part, given the states.
    fn slope(&self, ed: f64, xf: f64, last: f64, ts: f64) -> f64 {
        match self.n {
            Some(n) => n * (self.d * ed - xf) / (1.0 + self.fm * n * ts),
            None if ts > 0.0 && !last.is_nan() => (self.d * ed - last) / ts,
            None => 0.0,
        }
    }
    /// Extra input of the integral part from the limits and from tracking.
    fn correction(&self, u: &In, k: usize, v: f64) -> f64 {
        let y = self.limit(v);
        let track = self.kt.map_or(0.0, |g| g * (u.at(u.len() - 1, k) - y));
        self.kb * (y - v) + track
    }
    fn stuck(&self, v: f64, g: f64) -> bool {
        self.clamp && self.lim.is_some_and(|(lo, hi)| v > hi && g > 0.0 || v < lo && g < 0.0)
    }
}
impl Kernel for Pid {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let n = self.data();
        known(&u[..n]).map(|u| each(None)(&u)).transpose()
    }
    fn prepare(&mut self, _: &mut Interp, o: &Ty, _: &[&Ty]) -> R<()> {
        self.w = o.len();
        Ok(())
    }
    fn states(&self) -> usize {
        if self.discrete { 0 } else { 2 * self.w }
    }
    fn init(&mut self, x: &mut [f64]) {
        self.s = (0..self.w).flat_map(|_| [self.x0.0, self.x0.1, f64::NAN]).collect();
        x.iter_mut().enumerate().for_each(|(k, v)| *v = if k % 2 == 0 { self.x0.0 } else { self.x0.1 });
    }
    fn feeds(&self, k: usize) -> bool {
        // Tracking acts on the integral only.
        self.kt.is_none() || k + 1 < self.data() + self.reset.is_some() as usize + 1
    }
    fn held(&self) -> Held {
        if self.discrete { Held::Jumps } else { Held::Smooth }
    }
    fn sampled(&self) -> bool {
        self.discrete
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        if let Some(e) = self.reset.filter(|e| c.major && (*e == Edge::Level || !c.first())) {
            if e.hit(self.old, u.at(self.data(), 0)) {
                self.init(x);
            }
        }
        let ts = c.step();
        for k in 0..o.len() {
            let (ep, ei, ed) = self.e(u, k);
            let (xi, d) = if self.discrete {
                (self.s[3 * k] + self.im * ts * self.i * ei, self.slope(ed, self.s[3 * k + 1], self.s[3 * k + 2], ts))
            } else {
                (x[2 * k], self.slope(ed, x[2 * k + 1], f64::NAN, 0.0))
            };
            o[k] = self.limit(self.p * ep + xi + d);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        // Between its samples a discrete controller rests.
        if !c.hit {
            return Ok(());
        }
        if self.reset.is_some() {
            self.old = u.at(self.data(), 0);
        }
        if !self.discrete {
            return Ok(());
        }
        let ts = c.step();
        for k in 0..self.w {
            let (ep, ei, ed) = self.e(u, k);
            let (g, s) = (self.i * ei, &self.s[3 * k..3 * k + 3]);
            let d = self.slope(ed, s[1], s[2], ts);
            let xi = s[0] + self.im * ts * g;
            let v = self.p * ep + xi + d;
            let part = if self.stuck(v, g) { -self.im * g } else { (1.0 - self.im) * g };
            let new = xi + ts * (part + self.correction(u, k, v));
            self.s[3 * k] = new;
            self.s[3 * k + 1] += ts * d;
            self.s[3 * k + 2] = self.d * ed;
        }
        Ok(())
    }
    fn derivative(&mut self, _: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        let stop = self.reset == Some(Edge::Level) && u.at(self.data(), 0) != 0.0;
        for k in 0..self.w {
            let (ep, ei, ed) = self.e(u, k);
            let d = self.slope(ed, x[2 * k + 1], f64::NAN, 0.0);
            let (v, g) = (self.p * ep + x[2 * k] + d, self.i * ei);
            if !stop {
                dx[2 * k] = if self.stuck(v, g) { 0.0 } else { g } + self.correction(u, k, v);
                dx[2 * k + 1] = d;
            }
        }
        Ok(())
    }
    fn crossings(&self, u: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        if self.reset.is_some() {
            push(u.at(self.data(), 0));
        }
    }
}

/// x'' = u, with limits on x and x'.
pub struct Second {
    pub x0: Vec<f64>,
    pub v0: Vec<f64>,
    pub lx: Option<(f64, f64)>,
    pub lv: Option<(f64, f64)>,
    pub w: usize,
}
impl Kernel for Second {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let n = self.x0.len().max(self.v0.len()).max(u[0].map_or(1, |t| t.len()));
        if u[0].is_none() && n == 1 {
            return Ok(None);
        }
        let t = u[0].filter(|t| t.len() == n).map_or(Ty::wide(n), |t| t.like(t.dims.clone()));
        Ok(Some(Ty::parts(vec![t.clone(), t])))
    }
    fn prepare(&mut self, _: &mut Interp, o: &Ty, _: &[&Ty]) -> R<()> {
        self.w = o.len() / 2;
        (self.x0, self.v0) = (spread(&self.x0, self.w)?, spread(&self.v0, self.w)?);
        Ok(())
    }
    fn states(&self) -> usize {
        2 * self.w
    }
    fn init(&mut self, x: &mut [f64]) {
        x[..self.w].copy_from_slice(&self.x0);
        x[self.w..].copy_from_slice(&self.v0);
    }
    fn feeds(&self, _: usize) -> bool {
        false
    }
    fn held(&self) -> Held {
        Held::Smooth
    }
    fn output(&mut self, c: &mut Ctx, _: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        for k in 0..self.w {
            let (mut p, mut v) = (x[k], x[self.w + k]);
            if let Some((lo, hi)) = self.lv {
                v = v.min(hi).max(lo);
            }
            if let Some((lo, hi)) = self.lx {
                // The body stops at the wall.
                if p >= hi && v > 0.0 || p <= lo && v < 0.0 {
                    v = 0.0;
                }
                p = p.min(hi).max(lo);
            }
            if c.major {
                (x[k], x[self.w + k]) = (p, v);
            }
            (o[k], o[self.w + k]) = (p, v);
        }
        Ok(())
    }
    fn derivative(&mut self, _: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        for k in 0..self.w {
            let (p, v, a) = (x[k], x[self.w + k], u.at(0, k));
            let out = |l: Option<(f64, f64)>, s: f64, d: f64| l.is_some_and(|(lo, hi)| s >= hi && d > 0.0 || s <= lo && d < 0.0);
            dx[k] = if out(self.lx, p, v) { 0.0 } else { v };
            dx[self.w + k] = if out(self.lv, v, a) || out(self.lx, p, a) && v == 0.0 { 0.0 } else { a };
        }
        Ok(())
    }
    fn crossings(&self, u: &In, x: &[f64], push: &mut dyn FnMut(f64)) {
        for k in 0..self.w {
            for (l, s) in [(self.lx, x[k]), (self.lv, x[self.w + k])] {
                if let Some((lo, hi)) = l {
                    push(s - lo);
                    push(s - hi);
                    push(u.at(0, k));
                }
            }
        }
    }
}
/// A delay given by a signal.
pub struct Moving {
    pub max: f64,
    pub y0: f64,
    pub d: Vec<Vec<f64>>,
}
impl Kernel for Moving {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(u[0].map(|t| t.clone()))
    }
    fn prepare(&mut self, _: &mut Interp, o: &Ty, _: &[&Ty]) -> R<()> {
        self.d = vec![vec![]; o.len()];
        Ok(())
    }
    fn init(&mut self, _: &mut [f64]) {
        self.d.iter_mut().for_each(|d| d.clear());
    }
    fn feeds(&self, k: usize) -> bool {
        k == 1
    }
    fn held(&self) -> Held {
        Held::Smooth
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        for k in 0..o.len() {
            o[k] = delayed(&self.d[k], c.t - u.at(1, k).clamp(0.0, self.max), self.y0);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        for (k, d) in self.d.iter_mut().enumerate() {
            d.extend([c.t, u.at(0, k)]);
            let old = (0..d.len() / 2).take_while(|k| d[2 * k] < c.t - self.max).count();
            if old > 4096 {
                d.drain(..2 * (old - 2));
            }
        }
        Ok(())
    }
}
