//! S-functions written in the MATLAB language, of both levels.
use super::engine::{from, Rate};
use super::kernel::*;
use super::mask::Vars;
use super::Block;
use crate::interp::{function_from, FileCtx, Interp};
use crate::value::*;
use std::rc::Rc;

pub(super) fn params(it: &mut Interp, vars: &Vars, b: &Block, path: &str) -> R<Vec<Value>> {
    match eval_in(it, vars, &format!("{{{}}}", b.get("Parameters"))).map_err(|e| from(path, e))? {
        Value::Cell(c) => Ok(c.data.clone()),
        _ => Ok(vec![]),
    }
}
/// The compiled file the block names, if it is one.
pub(super) fn compiled(it: &Interp, b: &Block) -> Option<std::path::PathBuf> {
    crate::builtins::mex::block::find(it, b.get("FunctionName").trim().trim_matches('\''))
}
fn function(it: &mut Interp, b: &Block, path: &str) -> R<Value> {
    let n = b.get("FunctionName").trim().trim_matches('\'').to_string();
    let bad = |m: String| MError::new("Simulink:SFunctions:NotFound", format!("Error in '{path}': {m}"));
    if n.is_empty() || !n.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return Err(bad(format!("'{n}' is not the name of a function.")));
    }
    let known = it.call("exist", vec![n.as_str().into()], 1)?[0].scalar()?;
    if !(known == 2.0 || known == 5.0 || known == 1.0) {
        return Err(bad(format!("there is no S-function '{n}'. It must be a .m file, or a C or C++ file compiled with mex.")));
    }
    it.call("str2func", vec![n.as_str().into()], 1).map(|mut v| v.remove(0))
}
fn rate(ts: &[f64]) -> Rate {
    match ts.first().copied().unwrap_or(-1.0) {
        t if t > 0.0 => Rate::Every(t, ts.get(1).copied().unwrap_or(0.0)),
        0.0 | -2.0 => Rate::Continuous,
        _ => Rate::Inherit,
    }
}

/// `[sys, x0, str, ts] = f(t, x, u, flag, p1, ...)`
struct Level1 {
    f: Value,
    p: Vec<Value>,
    nc: usize,
    nd: usize,
    ny: usize,
    nu: f64,
    feeds: bool,
    first: Vec<f64>,
    d: Vec<f64>,
    variable: bool,
    next: f64,
    smooth: bool,
}
impl Level1 {
    fn call(&self, it: &mut Interp, t: Value, x: Value, u: Value, flag: f64, n: usize) -> R<Vec<Value>> {
        let mut a = vec![t, x, u, flag.into()];
        a.extend(self.p.iter().cloned());
        it.call_value(&self.f, a, n)
    }
    fn state(&self, x: &[f64]) -> Value {
        let v: Vec<f64> = x.iter().chain(&self.d).copied().collect();
        if v.is_empty() { Value::empty() } else { Tensor::col(v).into() }
    }
    fn ask(&self, c: &mut Ctx, u: &In, x: &[f64], flag: f64, n: usize, what: &str) -> R<Vec<f64>> {
        let v: Vec<f64> = (0..u.len()).flat_map(|k| u.u(k).to_vec()).collect();
        let v = if self.nu == 0.0 { Value::empty() } else { Tensor::col(v).into() };
        let r = self.call(c.it, c.t.into(), self.state(x), v, flag, 1)?;
        let r = r.first().map_or(Ok(vec![]), |v| v.tensor().map(|t| t.re.clone()))?;
        if r.len() == n { Ok(r) } else { err(format!("the S-function returned {} {what} instead of {n}.", r.len())) }
    }
}
pub fn level1(it: &mut Interp, vars: &Vars, b: &Block, path: &str) -> R<(Boxed, Rate)> {
    let mut s = Level1 { f: function(it, b, path)?, p: params(it, vars, b, path)?, nc: 0, nd: 0, ny: 0, nu: 0.0, feeds: false, first: vec![], d: vec![], variable: false, next: f64::INFINITY, smooth: false };
    let r = s.call(it, Value::empty(), Value::empty(), Value::empty(), 0.0, 4).map_err(|e| from(path, e))?;
    let nums = |k: usize| r.get(k).and_then(|v| v.tensor().ok()).map_or(vec![], |t| t.re.clone());
    let z = nums(0);
    if z.len() < 6 || z[..6].iter().any(|v| v.fract() != 0.0 || *v < -1.0) {
        return err(format!("Error in '{path}': the S-function must return its sizes when flag is 0."));
    }
    (s.nc, s.nd, s.nu, s.feeds) = (z[0].max(0.0) as usize, z[1].max(0.0) as usize, z[3], z[5] != 0.0);
    // -1 outputs: as many as inputs.
    s.ny = if z[2] < 0.0 { usize::MAX } else { z[2] as usize };
    s.first = nums(1);
    if s.first.len() != s.nc + s.nd {
        return err(format!("Error in '{path}': the S-function has {} states but {} initial values.", s.nc + s.nd, s.first.len()));
    }
    let ts = r.get(3).and_then(|v| v.tensor().ok()).filter(|t| !t.re.is_empty()).map_or(vec![0.0, 0.0], |t| (0..t.cols()).map(|c| t.at(0, c)).collect());
    s.variable = ts[0] == -2.0;
    let r = rate(&ts);
    s.smooth = r == Rate::Continuous && !s.variable;
    Ok((Box::new(s), r))
}
impl Kernel for Level1 {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let n: Option<usize> = u.iter().map(|t| t.map(|t| t.len())).sum();
        match n {
            Some(n) if self.nu > 0.0 && n as f64 != self.nu => err_id("Simulink:Engine:Dimensions", format!("the input has width {n}, but the S-function needs {}.", self.nu)),
            None if self.ny == usize::MAX => Ok(None),
            n => {
                if self.ny == usize::MAX {
                    self.ny = n.unwrap();
                }
                Ok(Some(Ty::wide(self.ny.max(1))))
            }
        }
    }
    fn states(&self) -> usize {
        self.nc
    }
    fn init(&mut self, x: &mut [f64]) {
        x.copy_from_slice(&self.first[..self.nc]);
        self.d = self.first[self.nc..].to_vec();
        self.next = f64::INFINITY;
    }
    fn feeds(&self, _: usize) -> bool {
        self.feeds
    }
    fn held(&self) -> Held {
        if self.smooth || self.nc > 0 { Held::Smooth } else { Held::Inputs }
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        if self.ny > 0 {
            o.copy_from_slice(&self.ask(c, u, x, 3.0, self.ny, "outputs")?);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, x: &[f64], _: &[f64]) -> R<()> {
        if self.nd > 0 && c.hit && (!self.variable || c.t >= self.next || c.first()) {
            // Only the discrete part comes back.
            let r = self.ask(c, u, x, 2.0, self.nd, "discrete states")?;
            self.d = r;
        }
        if self.variable {
            self.next = self.ask(c, u, x, 4.0, 1, "times")?[0];
        }
        Ok(())
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        if self.nc > 0 {
            dx.copy_from_slice(&self.ask(c, u, x, 1.0, self.nc, "derivatives")?);
        }
        Ok(())
    }
    fn event(&self, _: f64) -> f64 {
        self.next
    }
    fn finish(&mut self, it: &mut Interp) -> R<()> {
        self.call(it, 0.0.into(), self.state(&vec![0.0; self.nc]), Value::empty(), 9.0, 1).map(|_| ())
    }
}

/// Calls a method of the block with everything it may look at, and collects what it wrote.
const CALL: &str = "function [x, dx, next, y] = rl_call(b, name, t, major, x, u)
b.CurrentTime = t; b.IsMajorTimeStep = major;
if ~isempty(x), b.ContStates.Data = x; end
for k = 1:numel(u), b.InputPort(k).Data = u{k}; end
if isfield(b.Methods, name), f = b.Methods.(name); f(b); end
dx = [];
if ~isempty(x), x = b.ContStates.Data; dx = b.Derivatives.Data; end
next = b.NextTimeHit;
y = cell(1, b.NumOutputPorts);
for k = 1:numel(y), y{k} = b.OutputPort(k).Data; end
end";
/// Runs the setup function and settles dimensions, for given widths of the inputs.
const SETUP: &str = "function [b, info] = rl_setup(f, p, path)
b = Simulink.MSFcnRunTimeBlock();
b.BlockHandle = path; b.NumContStates = 0;
q = Simulink.RunTimePort.many(numel(p));
for k = 1:numel(p), q(k).Data = p{k}; end
b.DialogPrm = q;
f(b);
if b.NumDialogPrms >= 0 && b.NumDialogPrms ~= numel(p)
  error('Simulink:SFunctions:Parameters', 'the S-function expects %d parameters, but %d are given.', b.NumDialogPrms, numel(p));
end
d = zeros(1, b.NumInputPorts);
for k = 1:numel(d), d(k) = b.InputPort(k).DirectFeedthrough; end
info = {b.NumInputPorts, b.NumOutputPorts, b.NumContStates, b.SampleTimes(1, :), d};
end";
const SIZES: &str = "function y = rl_sizes(b, d)
for k = 1:numel(d)
  p = b.InputPort(k);
  if p.Dimensions(1) < 0
    if isfield(b.Methods, 'SetInputPortDimensions'), f = b.Methods.SetInputPortDimensions; f(b, k, d{k}); else, p.Dimensions = d{k}; end
  end
  if prod(p.Dimensions) ~= prod(d{k})
    error('Simulink:Engine:Dimensions', 'input %d has width %d, but the S-function needs %d.', k, prod(d{k}), prod(p.Dimensions));
  end
  p.Data = zeros([p.Dimensions 1]);
end
y = cell(1, b.NumOutputPorts);
for k = 1:numel(y)
  p = b.OutputPort(k);
  if p.Dimensions(1) < 0
    if numel(d) == 0, p.Dimensions = 1; else, p.Dimensions = b.InputPort(1).Dimensions; end
  end
  p.Data = zeros([p.Dimensions 1]); y{k} = p.Dimensions;
end
if isfield(b.Methods, 'PostPropagationSetup'), f = b.Methods.PostPropagationSetup; f(b); end
for k = 1:b.NumDworks, b.Dwork(k).Data = zeros([b.Dwork(k).Dimensions 1]); end
end";
struct Level2 {
    b: Value,
    call: Value,
    nx: usize,
    outs: Option<Ty>,
    feeds: Vec<bool>,
    begun: bool,
    variable: bool,
    next: f64,
    smooth: bool,
}
pub fn level2(it: &mut Interp, vars: &Vars, b: &Block, path: &str) -> R<(Boxed, Rate)> {
    library(it)?;
    let (f, p) = (function(it, b, path)?, params(it, vars, b, path)?);
    let setup = function_from(SETUP)?;
    let mut r = it.call_value(&setup, vec![f, Value::cell_row(p), path.into()], 2).map_err(|e| from(path, e))?;
    let Value::Cell(info) = r.pop().unwrap() else { return err("The S-function could not be set up.") };
    let num = |k: usize| info.data[k].scalar();
    let given = b.ports();
    if (num(0)? as usize, num(1)? as usize) != given {
        return err(format!("Error in '{path}': the S-function has {} inputs and {} outputs, but the block has {} and {}. Set its Ports.", num(0)?, num(1)?, given.0, given.1));
    }
    let ts = info.data[3].tensor()?.re.clone();
    let rate = rate(&ts);
    let feeds = info.data[4].tensor()?.re.iter().map(|v| *v != 0.0).collect();
    let nx = num(2)?.max(0.0) as usize;
    Ok((Box::new(Level2 { b: r.pop().unwrap(), call: function_from(CALL)?, nx, outs: None, feeds, begun: false, variable: ts[0] == -2.0, next: f64::INFINITY, smooth: rate == Rate::Continuous }), rate))
}
impl Level2 {
    fn run(&mut self, it: &mut Interp, name: &str, t: f64, major: bool, x: &[f64], u: Vec<Value>) -> R<Vec<Value>> {
        let x = if x.is_empty() { Value::empty() } else { Tensor::col(x.to_vec()).into() };
        it.call_value(&self.call, vec![self.b.clone(), name.into(), t.into(), major.into(), x, Value::cell_row(u)], 4)
    }
    /// The first call happens once a run has begun, when values are at hand.
    fn begin(&mut self, c: &mut Ctx, u: &In, x: &mut [f64]) -> R<()> {
        if self.begun {
            return Ok(());
        }
        self.begun = true;
        let v: Vec<Value> = (0..u.len()).map(|k| u.value(k)).collect();
        for n in ["InitializeConditions", "Start"] {
            let r = self.run(c.it, n, c.t, true, x, v.clone())?;
            if !x.is_empty() {
                x.copy_from_slice(&r[0].tensor()?.re);
            }
        }
        Ok(())
    }
}
impl Kernel for Level2 {
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        if self.outs.is_none() {
            let Some(d) = u.iter().map(|t| t.map(|t| Value::from(Tensor::row(t.dims.iter().map(|v| *v as f64).collect())))).collect::<Option<Vec<_>>>() else { return Ok(None) };
            let f = function_from(SIZES)?;
            let r = it.call_value(&f, vec![self.b.clone(), Value::cell_row(d)], 1)?;
            let Value::Cell(c) = &r[0] else { return err("The S-function could not be set up.") };
            let t = c.data.iter().map(|v| Ok(Ty::new(v.tensor()?.re.iter().map(|x| *x as usize).collect(), Class::Double))).collect::<R<Vec<_>>>()?;
            self.outs = Some(match t.len() {
                0 => Ty::one(),
                1 => t.into_iter().next().unwrap(),
                _ => Ty::parts(t),
            });
        }
        Ok(self.outs.clone())
    }
    fn states(&self) -> usize {
        self.nx
    }
    fn init(&mut self, x: &mut [f64]) {
        x.fill(0.0);
        (self.begun, self.next) = (false, f64::INFINITY);
    }
    fn feeds(&self, k: usize) -> bool {
        self.feeds.get(k).copied().unwrap_or(true)
    }
    fn held(&self) -> Held {
        if self.nx > 0 || self.smooth && !self.variable { Held::Smooth } else { Held::Inputs }
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        self.begin(c, u, x)?;
        let r = self.run(c.it, "Outputs", c.t, c.major, x, (0..u.len()).map(|k| u.value(k)).collect())?;
        self.next = r[2].scalar()?;
        let Value::Cell(y) = &r[3] else { return Ok(()) };
        let mut k = 0;
        for v in &y.data {
            let v = &v.tensor()?.re;
            if k + v.len() > o.len() {
                return err("the S-function wrote more output values than it has.");
            }
            o[k..k + v.len()].copy_from_slice(v);
            k += v.len();
        }
        if k != o.len() && !y.data.is_empty() { err("the S-function wrote fewer output values than it has.") } else { Ok(()) }
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, x: &[f64], _: &[f64]) -> R<()> {
        if c.hit {
            let r = self.run(c.it, "Update", c.t, true, x, (0..u.len()).map(|k| u.value(k)).collect())?;
            self.next = r[2].scalar()?;
        }
        Ok(())
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        if self.nx > 0 {
            let r = self.run(c.it, "Derivatives", c.t, false, x, (0..u.len()).map(|k| u.value(k)).collect())?;
            let d = &r[1].tensor()?.re;
            if d.len() != self.nx {
                return err(format!("the S-function returned {} derivatives instead of {}.", d.len(), self.nx));
            }
            dx.copy_from_slice(d);
        }
        Ok(())
    }
    fn event(&self, _: f64) -> f64 {
        if self.variable { self.next } else { f64::INFINITY }
    }
    fn finish(&mut self, it: &mut Interp) -> R<()> {
        self.run(it, "Terminate", 0.0, true, &[], vec![]).map(|_| ())
    }
}
/// Numbers of inputs and outputs, as the function tells them.
pub fn ports(it: &mut Interp, b: &Block, path: &str) -> Option<(usize, usize)> {
    let vars = vec![];
    if let Some(c) = compiled(it, b) {
        let p = params(it, &vars, b, path).ok()?;
        return super::cfun::ports(it, &c, p, path).ok();
    }
    let (f, p) = (function(it, b, path).ok()?, params(it, &vars, b, path).ok()?);
    if b.kind == "S-Function" {
        let mut a = vec![Value::empty(), Value::empty(), Value::empty(), 0.0.into()];
        a.extend(p);
        let z = it.call_value(&f, a, 4).ok()?.first()?.tensor().ok()?.re.clone();
        return Some(((*z.get(3)? != 0.0) as usize, (z[2] != 0.0) as usize));
    }
    library(it).ok()?;
    let r = it.call_value(&function_from(SETUP).ok()?, vec![f, Value::cell_row(p), path.into()], 2).ok()?;
    let Value::Cell(c) = r.get(1)? else { return None };
    Some((c.data[0].scalar().ok()?.clamp(0.0, 1000.0) as usize, c.data[1].scalar().ok()?.clamp(0.0, 1000.0) as usize))
}
/// The classes a level 2 S-function works with.
fn library(it: &mut Interp) -> R<()> {
    for (n, src) in [("Simulink.RunTimePort", include_str!("sport.m")), ("Simulink.MSFcnRunTimeBlock", include_str!("sfun.m"))] {
        if !it.classes.contains_key(n) {
            it.define(crate::parser::parse(src)?, &Rc::new(FileCtx::default()), n, vec![])?;
        }
    }
    Ok(())
}
