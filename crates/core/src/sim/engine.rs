//! Runs a model. `make` flattens it into nodes with one output vector each; here they
//! are sorted by dependence, given types and rates, and stepped with the methods of `solver`.
//!
//! At each major step every node is evaluated, signals are recorded and discrete
//! states advance. Between major steps only continuous signals are re-evaluated;
//! anything that jumps keeps its value, and zero-crossing search ends the step there.
use super::kernel::*;
use super::*;
use crate::interp::Interp;
use crate::linalg as la;
use crate::value::*;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Rel {
    Eq,
    Ne,
    Lt,
    Le,
    Ge,
    Gt,
}
impl Rel {
    pub fn new(s: &str) -> R<Rel> {
        Ok(match s {
            "==" => Rel::Eq,
            "~=" => Rel::Ne,
            "<" => Rel::Lt,
            "<=" => Rel::Le,
            ">=" => Rel::Ge,
            ">" => Rel::Gt,
            _ => return err(format!("Unknown relational operator '{s}'.")),
        })
    }
    pub fn test(self, a: f64, b: f64) -> bool {
        match self {
            Rel::Eq => a == b,
            Rel::Ne => a != b,
            Rel::Lt => a < b,
            Rel::Le => a <= b,
            Rel::Ge => a >= b,
            Rel::Gt => a > b,
        }
    }
}
/// Matrices of a linear system, stored by columns.
pub(super) struct Lin {
    pub a: Tensor,
    pub b: Tensor,
    pub c: Tensor,
    pub d: Tensor,
    pub x0: Vec<f64>,
}
/// What a node does. Common blocks are computed here; all others are kernels.
pub(super) enum Op {
    Constant(Vec<f64>, Ty),
    Step { time: Vec<f64>, before: Vec<f64>, after: Vec<f64> },
    Ramp { slope: Vec<f64>, start: Vec<f64>, y0: Vec<f64> },
    Sine { amp: Vec<f64>, bias: Vec<f64>, freq: Vec<f64>, phase: Vec<f64> },
    Pulse { amp: Vec<f64>, period: f64, width: f64, delay: f64 },
    Square { amp: f64, freq: f64 },
    Sawtooth { amp: f64, freq: f64 },
    Repeat { t: Vec<f64>, y: Vec<f64> },
    Chirp { f1: f64, t: f64, f2: f64 },
    Clock,
    Random { a: Vec<f64>, b: Vec<f64>, normal: bool, seed: Vec<f64> },
    Table { t: Vec<f64>, y: Vec<f64>, width: usize, after: u8 },
    /// Input of the whole model.
    External { port: usize },
    /// Passes its input on.
    Wire,
    Out { reset: bool, first: Vec<f64> },
    /// One output of a block with several.
    Slice(usize),
    Integrator { x0: Vec<f64>, reset: Option<Edge>, ic: bool, lim: Option<(Vec<f64>, Vec<f64>)>, state: Option<usize> },
    StatePort(usize),
    Derivative,
    Linear(Lin),
    Transport { delay: f64, y0: f64 },
    Delay { n: usize, x0: Vec<f64> },
    Memory { x0: Vec<f64> },
    Hold,
    DiscreteLinear(Lin),
    Accumulate { k: f64, method: u8, x0: Vec<f64>, lim: Option<(Vec<f64>, Vec<f64>)> },
    Sum(Vec<char>),
    Gain(Tensor, bool),
    Product(Vec<char>),
    Map(fn(f64) -> f64),
    /// Like `Map`, but the result jumps.
    Jump(fn(f64) -> f64),
    Map2(fn(f64, f64) -> f64),
    Bias(Vec<f64>),
    MinMax(bool),
    Dot,
    Compare(Rel, Option<Vec<f64>>),
    Logic(String),
    Saturate(Vec<f64>, Vec<f64>),
    DeadZone(Vec<f64>, Vec<f64>),
    Relay { on: Vec<f64>, off: Vec<f64>, yon: Vec<f64>, yoff: Vec<f64> },
    Quantizer(Vec<f64>),
    RateLimit { up: f64, down: f64 },
    Backlash { width: f64, y0: Vec<f64> },
    Coulomb { offset: Vec<f64>, gain: Vec<f64> },
    Lookup { x: Vec<f64>, y: Vec<f64>, clip: bool },
    Mux,
    Switch { criterion: u8, threshold: Vec<f64> },
    /// Whether a conditional subsystem runs: how often, and whether its states start anew.
    Gate { enable: bool, trigger: Option<Edge>, call: bool, action: bool, fresh: bool, reset: Option<Edge> },
    /// The latest of several sources that take turns, with the gates they are behind.
    Merge { first: Vec<f64>, gates: Vec<Option<usize>> },
    /// Memory shared by reads and writes.
    Store(Vec<f64>, Ty),
    Write(usize),
    /// Number of the pass through an iterated subsystem.
    Count,
    /// Finds the output that makes the input zero.
    Constraint(Vec<f64>),
    Sink,
    Kernel(Boxed),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Rate {
    Continuous,
    /// Sample time and offset.
    Every(f64, f64),
    Inherit,
}
/// Rounding and range of an output that is not double.
#[derive(Clone)]
pub(super) struct Fit {
    pub class: Class,
    pub fix: Option<Fix>,
    pub saturate: bool,
    pub round: fn(f64) -> f64,
    /// Take the type of the first input.
    pub same: bool,
    /// The number is the stored integer, not the value it stands for.
    pub stored: bool,
}
impl Fit {
    pub fn apply(&self, v: f64) -> f64 {
        if let Some(f) = self.fix {
            let q = (self.round)(if self.stored { v } else { (v - f.bias) / f.slope });
            return self.within(if q.is_nan() { 0.0 } else { q }, f.range()) * f.slope + f.bias;
        }
        match self.class.int_range() {
            None if self.class == Class::Logical => (v != 0.0) as u8 as f64,
            None if self.class == Class::Single => v as f32 as f64,
            None => v,
            Some(_) if v.is_nan() => 0.0,
            Some(range) => self.within((self.round)(v), range),
        }
    }
    /// Numbers beyond the range saturate or wrap around.
    fn within(&self, r: f64, (lo, hi): (f64, f64)) -> f64 {
        if self.saturate || r.is_infinite() { r.min(hi).max(lo) } else if r >= lo && r <= hi { r } else { (r - lo).rem_euclid(hi - lo + 1.0) + lo }
    }
}
pub(super) struct Node {
    pub op: Op,
    pub path: String,
    pub ins: Vec<usize>,
    pub gate: Option<usize>,
    pub unit: Option<usize>,
    pub rate: Rate,
    /// Continuous states.
    pub x: Range<usize>,
    /// Discrete memory.
    pub d: Vec<f64>,
    /// Time of the last major step, for nodes that need it.
    pub last: f64,
    /// Output cannot change between major steps.
    pub held: bool,
    pub fit: Option<Fit>,
    /// Saturation and rounding asked for, whatever the type.
    pub how: (bool, fn(f64) -> f64),
    /// The same block as a program, for signals the fast path does not know.
    pub formula: Option<(String, Vec<Value>)>,
    /// The block and the variables around it, kept for the code generator.
    pub src: Option<Rc<(Block, super::mask::Vars)>>,
}
/// A subsystem that may run several times within one step.
pub(super) struct Unit {
    pub parent: Option<usize>,
    pub kind: Loop,
    pub path: String,
    /// States start anew at each step.
    pub reset: bool,
    pub gate: Option<usize>,
    /// It did not run at this step.
    pub idle: bool,
}
pub(super) enum Loop {
    /// As often as its gate says.
    Calls,
    For { count: usize, limit: Option<f64>, base: f64 },
    While { count: usize, max: f64, before: bool },
}
pub(super) enum Item {
    Node(usize),
    /// An algebraic loop: nodes in order, and those whose outputs are guessed.
    Loop { order: Vec<usize>, tears: Vec<usize> },
    Repeat { unit: usize, items: Vec<Item>, nodes: Vec<usize> },
}

pub(super) struct ScopeAt {
    pub path: String,
    pub ins: Vec<usize>,
}
/// A signal kept for the caller.
pub struct Stored {
    pub name: String,
    /// The block it comes from.
    pub path: String,
    pub format: String,
    pub ty: Ty,
    pub data: Vec<f64>,
    /// Where to: a variable, the log, or a file.
    pub to: To,
}
#[derive(Clone, PartialEq)]
pub enum To {
    Variable,
    Log,
    File(String),
}
#[derive(Default)]
pub struct Outcome {
    pub t: Vec<f64>,
    /// One row per time.
    pub y: Vec<f64>,
    pub ny: usize,
    /// Name, path and type of each output of the model.
    pub outs: Vec<(String, String, Ty)>,
    pub x: Vec<f64>,
    pub nx: usize,
    /// Block and number of states, in order.
    pub states: Vec<(String, usize)>,
    pub scopes: Vec<(String, Trace)>,
    pub stored: Vec<Stored>,
    pub displays: Vec<(String, Vec<f64>)>,
    /// Scopes that should open by themselves.
    pub open: Vec<String>,
}

pub(super) struct Watch {
    next: Instant,
}
impl Watch {
    pub fn new() -> Watch {
        Watch { next: Instant::now() + Duration::from_millis(100) }
    }
}
#[derive(Default)]
pub struct Sim {
    pub(super) model: String,
    pub(super) nodes: Vec<Node>,
    pub(super) order: Vec<Item>,
    pub(super) ty: Vec<Ty>,
    pub(super) y: Vec<Vec<f64>>,
    pub nx: usize,
    pub(super) units: Vec<Unit>,
    pub(super) rates: Vec<(f64, f64, i64)>,
    pub(super) scopes: Vec<ScopeAt>,
    pub(super) stores: Vec<(Stored, usize)>,
    pub(super) displays: Vec<(String, usize)>,
    pub(super) stops: Vec<usize>,
    pub(super) outs: Vec<usize>,
    pub(super) names: Vec<(String, String)>,
    pub(super) open: Vec<String>,
    /// Values of the model's own inputs.
    pub external: Vec<Vec<f64>>,
    pub(super) external_ty: Vec<Ty>,
    pub(super) config: HashMap<String, String>,
    /// Keep the blocks behind the nodes.
    pub(super) keep: bool,
    pub warnings: Vec<String>,
    /// Physical networks and the fastest rate of change in them.
    pub(super) stiff: Vec<(String, f64)>,
    /// States to start from.
    pub x0: Option<Vec<f64>>,
    t0: f64,
    free: bool,
    /// Step of a fixed-step solver.
    pub(super) step: Option<f64>,
    pub(super) past: super::solver::Past,
    /// Block, output and node of every signal, to tell what flows in the lines.
    pub(super) ports: Vec<(String, usize, usize)>,
    /// Subsystems that run when they are called.
    pub(super) servers: Vec<super::chart_atom::Shared>,
}
impl Node {
    pub fn new(op: Op, path: &str, ins: usize) -> Node {
        Node { op, path: path.into(), ins: vec![OPEN_INPUT; ins], gate: None, unit: None, rate: Rate::Inherit, x: 0..0, d: vec![], last: 0.0, held: false, fit: None, how: (false, f64::floor), formula: None, src: None }
    }
}
pub(super) const OPEN_INPUT: usize = usize::MAX;
/// Times, values by rows, and width of a signal held in a workspace variable.
pub fn time_table(v: &Value) -> Option<(Vec<f64>, Vec<f64>, usize)> {
    let (t, y) = match v {
        Value::Num(m) if m.cols() >= 2 => {
            let r = m.rows();
            (m.re[..r].to_vec(), Tensor::new(vec![r, m.cols() - 1], m.re[r..].to_vec()))
        }
        Value::Struct(s) => {
            let t = s.get("Time").or(s.get("time"))?.tensor().ok()?.re.clone();
            let y = match s.get("Data") {
                Some(d) => d.clone(),
                None => match s.get("signals")? {
                    Value::Struct(g) => g.get("values")?.clone(),
                    _ => return None,
                },
            };
            let y = (**y.tensor().ok()?).clone();
            (t, if y.rows() == 1 { Tensor::col(y.re) } else { y })
        }
        _ => return None,
    };
    let (n, w) = (t.len(), y.cols());
    if n == 0 || y.rows() != n || t.windows(2).any(|p| !(p[1] >= p[0])) {
        return None;
    }
    Some((t, (0..n).flat_map(|i| (0..w).map(|j| y.at(i, j)).collect::<Vec<_>>()).collect(), w))
}
/// Linear interpolation, or extrapolation from the outer pair.
pub(super) fn interp1(x: &[f64], y: &[f64], u: f64, clip: bool) -> f64 {
    let u = if clip { u.clamp(x[0], x[x.len() - 1]) } else { u };
    let i = x.partition_point(|v| *v <= u).clamp(1, x.len() - 1);
    let (a, b) = (x[i - 1], x[i]);
    if a == b { y[i] } else { y[i - 1] + (y[i] - y[i - 1]) * (u - a) / (b - a) }
}

#[inline]
fn mul_add(m: &Tensor, v: &[f64], o: &mut [f64]) {
    let r = m.rows();
    for (j, x) in v.iter().enumerate() {
        for i in 0..r {
            o[i] += m.re[i + j * r] * x;
        }
    }
}
/// Errors tell which block they come from.
pub(super) fn from(path: &str, e: MError) -> MError {
    if e.id == "RustLab:interrupt" || e.msg.starts_with("Error in '") { e } else { MError::new(&e.id, format!("Error in '{path}': {}", e.msg)) }
}

impl Sim {
    /// Settle inputs without a source, then types, order and rates.
    pub(super) fn finish(&mut self, it: &mut Interp) -> R<()> {
        // Sinks with several inputs read them directly.
        for k in 0..self.scopes.len() {
            let n = self.scopes[k].ins[0];
            self.scopes[k].ins = self.nodes[n].ins.clone();
        }
        let mut open = vec![];
        let ground = self.nodes.len();
        for n in &mut self.nodes {
            for i in &mut n.ins {
                if *i == OPEN_INPUT {
                    *i = ground;
                    open.push(n.path.clone());
                }
            }
        }
        for q in &mut self.scopes {
            q.ins.iter_mut().filter(|i| **i == OPEN_INPUT).for_each(|i| *i = ground);
        }
        self.nodes.push(Node::new(Op::Constant(vec![0.0], Ty::one()), "", 0));
        for s in &mut self.stores {
            if let Op::Sink = self.nodes[s.1].op {
                s.1 = self.nodes[s.1].ins[0];
            }
        }
        open.dedup();
        for o in open {
            self.complain("UnconnectedInputMsg", format!("An input of '{o}' is not connected."))?;
        }
        self.gates();
        self.types(it)?;
        let all: Vec<usize> = (0..self.nodes.len()).collect();
        self.order = self.sort(None, &all)?;
        self.sample_times()
    }
    pub(super) fn complain(&mut self, setting: &str, m: String) -> R<()> {
        match self.config[setting].as_str() {
            "none" => {}
            "error" => return err(m),
            _ => self.warnings.push(m),
        }
        Ok(())
    }

    // ---- preparation ----

    /// Find out behind which gate each input of a merge lies.
    fn gates(&mut self) {
        for i in 0..self.nodes.len() {
            if !matches!(self.nodes[i].op, Op::Merge { .. }) {
                continue;
            }
            let own = self.nodes[i].gate;
            let found = self.nodes[i].ins.iter().map(|k| {
                let mut k = *k;
                for _ in 0..self.nodes.len() {
                    if self.nodes[k].gate != own || !matches!(self.nodes[k].op, Op::Wire | Op::Out { .. } | Op::Slice(_)) {
                        break;
                    }
                    k = self.nodes[k].ins[0];
                }
                self.nodes[k].gate.filter(|_| self.nodes[k].gate != own)
            }).collect();
            if let Op::Merge { gates, .. } = &mut self.nodes[i].op {
                *gates = found;
            }
        }
    }
    /// Find the type of each signal, and set up states that depend on it.
    fn types(&mut self, it: &mut Interp) -> R<()> {
        let n = self.nodes.len();
        let mut w: Vec<Option<Ty>> = vec![None; n];
        // Those guessed are looked at again once everything is known.
        let mut guessed = false;
        loop {
            let mut moved = false;
            for i in 0..n {
                if w[i].is_none() {
                    w[i] = self.node_ty(it, i, &w)?;
                    moved |= w[i].is_some();
                }
            }
            if moved {
                continue;
            }
            // Only loops are left: assume a scalar somewhere and check afterwards.
            match (0..n).find(|i| w[*i].is_none()) {
                Some(i) => (w[i], guessed) = (Some(Ty::one()), true),
                None => break,
            }
        }
        for _ in 0..if guessed { 3 } else { 0 } {
            for i in 0..n {
                let t = self.node_ty(it, i, &w)?;
                if t.as_ref().is_some_and(|t| t.len() != w[i].as_ref().unwrap().len()) {
                    return err_id("Simulink:Engine:Dimensions", format!("Error in '{}': cannot decide the width of the signal. Give the initial condition its full size.", self.nodes[i].path));
                }
                w[i] = t;
            }
        }
        self.ty = w.into_iter().flatten().collect();
        self.nx = 0;
        for i in 0..n {
            let len = self.ty[i].len();
            let inw = self.nodes[i].ins.first().map_or(1, |k| self.ty[*k].len());
            let numel = self.ty[i].numel();
            let complex = self.ty[i].complex;
            let nd = &mut self.nodes[i];
            let wide = |v: &[f64], k: usize| -> Vec<f64> { (0..k).map(|i| if complex && i >= numel { 0.0 } else { at(v, i) }).collect() };
            let (mut nx, mut d) = (0, vec![]);
            match &mut nd.op {
                Op::Integrator { .. } => (nx, d) = (len, vec![0.0]),
                Op::Linear(l) => nx = l.a.rows(),
                Op::DiscreteLinear(l) => d = l.x0.clone(),
                Op::Derivative => d = vec![0.0; inw],
                Op::Delay { n, x0 } => d = if x0.len() == *n * len { x0.clone() } else { let one = wide(x0, len); (0..*n).flat_map(|_| one.clone()).collect() },
                Op::Memory { x0 } => d = wide(x0, len),
                Op::Accumulate { x0, .. } => {
                    d = wide(x0, len);
                    d.extend(vec![0.0; len]);
                }
                Op::RateLimit { .. } | Op::Relay { .. } => d = vec![0.0; len],
                Op::Backlash { y0, .. } => d = wide(y0, len),
                Op::Random { seed, .. } => d = (0..len).map(|k| if seed.len() == 1 { seed[0] + k as f64 } else { at(seed, k) }).collect(),
                Op::Gate { .. } => d = vec![0.0; 3],
                Op::Merge { .. } => d = vec![f64::NAN],
                Op::Kernel(k) => {
                    let u: Vec<&Ty> = nd.ins.iter().map(|k| &self.ty[*k]).collect();
                    k.prepare(it, &self.ty[i], &u).map_err(|e| from(&nd.path, e))?;
                    nx = k.states();
                }
                _ => {}
            }
            if nx > 0 && nd.unit.is_some() {
                return err_id("Simulink:Engine:Iterated", format!("Error in '{}': a subsystem that is called or iterated cannot hold continuous states. Use a discrete block.", nd.path));
            }
            // Arithmetic on other classes rounds and wraps as they do.
            let class = self.ty[i].class;
            if nd.fit.is_none() && class != Class::Double && self.ty[i].bus.is_none() && !matches!(nd.op, Op::Wire | Op::Out { .. } | Op::Constant(..) | Op::Compare(..) | Op::Logic(_)) && !(class == Class::Logical && matches!(nd.op, Op::Kernel(_) | Op::Slice(_))) {
                nd.fit = Some(Fit { class, fix: None, saturate: nd.how.0, round: nd.how.1, same: false, stored: false });
            }
            // Initial values of a fixed-point signal must be numbers it can hold.
            if let (None, Some(_), Op::Delay { .. } | Op::Memory { .. } | Op::Merge { .. }) = (&nd.fit, self.ty[i].fix, &nd.op) {
                nd.fit = Some(Fit { class, fix: self.ty[i].fix, saturate: true, round: f64::round, same: false, stored: false });
            }
            if let Some(f) = nd.fit.as_mut().filter(|f| f.same) {
                (f.class, f.fix) = (class, self.ty[i].fix);
            }
            nd.x = self.nx..self.nx + nx;
            nd.d = d;
            self.nx += nx;
        }
        self.y = self.ty.iter().map(|k| vec![0.0; k.len()]).collect();
        Ok(())
    }
    /// Widths of the signals that are certain already, given those of some nodes.
    pub(super) fn widths(&mut self, it: &mut Interp, known: &std::collections::HashMap<usize, usize>) -> Vec<Option<usize>> {
        let n = self.nodes.len();
        let mut w: Vec<Option<Ty>> = (0..n).map(|i| known.get(&i).map(|k| Ty::wide(*k))).collect();
        loop {
            let mut moved = false;
            for i in 0..n {
                if w[i].is_none() && self.nodes[i].ins.iter().all(|k| *k < n && w[*k].is_some()) {
                    // What is wrong here is reported later.
                    w[i] = self.node_ty(it, i, &w).unwrap_or(None);
                    moved |= w[i].is_some();
                }
            }
            if !moved {
                return w.into_iter().map(|t| t.map(|t| t.len())).collect();
            }
        }
    }
    fn node_ty(&mut self, it: &mut Interp, i: usize, w: &[Option<Ty>]) -> R<Option<Ty>> {
        let t = self.raw_ty(it, i, w).map_err(|e| from(&self.nodes[i].path, e))?;
        let f = &self.nodes[i].fit;
        Ok(t.map(|t| match f {
            Some(f) if f.same => match self.nodes[i].ins.first().and_then(|k| w[*k].as_ref()) {
                Some(u) if t.bus.is_none() => Ty { class: u.class, fix: u.fix, ..t },
                _ => t,
            },
            Some(f) if t.bus.is_none() => Ty { class: f.class, fix: f.fix, ..t },
            _ => t,
        }))
    }
    fn raw_ty(&mut self, it: &mut Interp, i: usize, w: &[Option<Ty>]) -> R<Option<Ty>> {
        let writer = if let Op::Store(..) = self.nodes[i].op { self.nodes.iter().find(|n| matches!(n.op, Op::Write(s) if s == i)).map(|n| n.ins[0]) } else { None };
        let nd = &mut self.nodes[i];
        let ins: Vec<Option<&Ty>> = nd.ins.iter().map(|k| w[*k].as_ref()).collect();
        if let Op::Kernel(k) = &mut nd.op {
            return k.ty(it, &ins);
        }
        let passes = matches!(nd.op, Op::Wire | Op::Out { .. } | Op::Hold | Op::Memory { .. } | Op::Delay { .. } | Op::Merge { .. } | Op::Switch { .. } | Op::Slice(_) | Op::Sink | Op::Gate { .. } | Op::Write(_) | Op::Constraint(_));
        let odd = ins.iter().flatten().any(|t| t.complex || t.bus.is_some());
        let matrix = matches!(&nd.op, Op::Gain(k, true) if !k.is_scalar()) && ins[0].is_some_and(|t| t.matrix());
        if (odd && !passes || matrix) && ins.iter().all(|t| t.is_some()) {
            let bus = ins.iter().flatten().any(|t| t.bus.is_some());
            let Some((f, extra)) = nd.formula.take().filter(|_| !bus) else {
                return err_id("Simulink:Engine:Dimensions", if bus { "this block does not take a bus. Use a Bus Selector." } else { "this block does not take complex signals." });
            };
            let mut k = Calls::formula(it, &f, extra)?;
            let t = k.ty(it, &ins)?;
            nd.op = Op::Kernel(Box::new(k));
            return Ok(t);
        }
        let all: Option<Vec<&Ty>> = ins.iter().copied().collect();
        let known: Vec<&Ty> = ins.iter().flatten().copied().collect();
        let class = joint_class(known.iter().copied());
        // One wide operand already settles the size.
        let join = |extra: &[usize], class: Class| -> R<Option<Ty>> {
            let more: Vec<Ty> = extra.iter().map(|n| Ty::wide(*n)).collect();
            let v: Vec<&Ty> = known.iter().copied().chain(&more).collect();
            let d = joint(&v)?;
            Ok(if all.is_some() || d.iter().product::<usize>() > 1 { Some(Ty::new(d, class)) } else { None })
        };
        let own = |v: &[&Vec<f64>]| -> R<Option<Ty>> {
            let t: Vec<Ty> = v.iter().map(|x| Ty::wide(x.len())).collect();
            Ok(Some(Ty::new(joint(&t.iter().collect::<Vec<_>>())?, Class::Double)))
        };
        let clash = |m: String| err_id("Simulink:Engine:Dimensions", m);
        // A signal that is passed on keeps its whole type; an initial value may tell its width.
        let same = |t: Option<&Ty>, first: usize| -> R<Option<Ty>> {
            match t {
                Some(t) if first > 1 && first != t.len() && t.len() > 1 => clash(format!("the initial value has {first} elements, but the signal has width {}.", t.len())),
                Some(t) if t.len() >= first => Ok(Some(t.clone())),
                _ if first > 1 => Ok(Some(Ty::wide(first))),
                t => Ok(t.cloned()),
            }
        };
        match &nd.op {
            Op::Constant(_, t) => Ok(Some(t.clone())),
            Op::Store(v, t) => {
                if v.len() > 1 {
                    return Ok(Some(t.clone()));
                }
                // A scalar initial value takes the size of what is written.
                Ok(match writer {
                    None => Some(t.clone()),
                    Some(k) => w[k].clone(),
                })
            }
            Op::Step { time, before, after } => own(&[time, before, after]),
            Op::Ramp { slope, start, y0 } => own(&[slope, start, y0]),
            Op::Sine { amp, bias, freq, phase } => own(&[amp, bias, freq, phase]),
            Op::Pulse { amp, .. } => Ok(Some(Ty::wide(amp.len()))),
            Op::Random { a, b, seed, .. } => own(&[a, b, seed]),
            Op::Table { width, .. } => Ok(Some(Ty::wide(*width))),
            Op::External { port } => Ok(Some(self.external_ty[*port].clone())),
            Op::Square { .. } | Op::Sawtooth { .. } | Op::Repeat { .. } | Op::Chirp { .. } | Op::Clock | Op::Count | Op::Sink | Op::Write(_) => Ok(Some(Ty::one())),
            Op::Gate { .. } => Ok(Some(Ty::wide(2))),
            Op::Wire => Ok(ins[0].cloned()),
            Op::Hold => Ok(ins[0].cloned()),
            Op::Out { first, .. } | Op::Constraint(first) | Op::Memory { x0: first } => same(ins[0], first.len()),
            Op::Merge { first, .. } => {
                let t = known.first().copied();
                if let Some(o) = known.iter().find(|o| o.len() != t.unwrap().len()) {
                    return clash(format!("the inputs have different widths ({} and {}).", t.unwrap().len(), o.len()));
                }
                same(t, first.len())
            }
            Op::Delay { n, x0 } => match ins[0] {
                Some(t) if x0.len() == n * t.len() => Ok(Some(t.clone())),
                t => same(t, if *n == 1 || t.is_some() { x0.len() } else { 1 }),
            },
            Op::Integrator { x0, reset, ic, .. } => {
                let more = Ty::wide(x0.len());
                let mut v: Vec<&Ty> = vec![&more];
                v.extend(ins[0]);
                if *ic {
                    v.extend(ins[1 + reset.is_some() as usize]);
                }
                let d = joint(&v)?;
                Ok(if ins[0].is_some() || d.iter().product::<usize>() > 1 { Some(Ty::new(d, Class::Double)) } else { None })
            }
            Op::StatePort(n) => Ok(w[*n].clone()),
            Op::Linear(l) | Op::DiscreteLinear(l) => {
                let (nu, ny) = (l.d.cols(), l.d.rows());
                match ins[0] {
                    Some(t) if t.len() != nu => clash(format!("the input has width {}, but the system needs {nu}.", t.len())),
                    _ => Ok(Some(Ty::wide(ny))),
                }
            }
            Op::Transport { .. } => match ins[0] {
                Some(t) if t.len() != 1 => clash(format!("the delay needs a scalar input, but the signal has width {}.", t.len())),
                t => Ok(t.map(|_| Ty::one())),
            },
            Op::Accumulate { x0, .. } | Op::Backlash { y0: x0, .. } | Op::Bias(x0) | Op::Quantizer(x0) => join(&[x0.len()], class),
            Op::Saturate(a, b) | Op::DeadZone(a, b) | Op::Coulomb { offset: a, gain: b } => join(&[a.len(), b.len()], class),
            Op::Relay { on, off, yon, yoff } => join(&[on.len(), off.len(), yon.len(), yoff.len()], Class::Double),
            Op::Compare(_, c) => join(&c.iter().map(|c| c.len()).collect::<Vec<_>>(), Class::Logical),
            Op::Sum(s) | Op::Product(s) if s.len() == 1 => {
                let sum = matches!(nd.op, Op::Sum(_)) || s[0] == '*';
                Ok(if sum { Some(Ty::new(vec![1], class)) } else { ins[0].cloned() })
            }
            Op::Gain(k, true) if !k.is_scalar() => match ins[0] {
                Some(t) if t.len() != k.cols() => clash(format!("the gain has {} columns, but the input has width {}.", k.cols(), t.len())),
                _ => Ok(Some(Ty::new(vec![k.rows()], class))),
            },
            Op::Gain(k, _) => {
                let g = Ty::of(&k.clone().into())?;
                let v: Vec<&Ty> = known.iter().copied().chain([&g]).collect();
                let d = joint(&v)?;
                Ok(if all.is_some() || g.len() > 1 { Some(Ty::new(d, class)) } else { None })
            }
            Op::MinMax(_) if ins.len() == 1 => Ok(Some(Ty::new(vec![1], class))),
            Op::Logic(o) if ins.len() == 1 && o != "NOT" => Ok(Some(Ty::logical(1))),
            Op::Logic(_) => join(&[], Class::Logical),
            Op::Dot => {
                if let Some(v) = &all {
                    joint(v)?;
                }
                Ok(Some(Ty::one()))
            }
            Op::Mux => Ok(all.map(|v| Ty::new(vec![v.iter().map(|t| t.len()).sum()], class))),
            Op::Slice(k) => Ok(ins[0].map(|t| t.bus.as_ref().map_or(t.clone(), |b| b[*k].1.clone()))),
            Op::Switch { threshold, .. } => {
                if odd {
                    return Ok(ins[0].or(ins[2]).cloned());
                }
                let class = joint_class([ins[0], ins[2]].into_iter().flatten());
                join(&[threshold.len()], class)
            }
            Op::Map(_) | Op::Map2(_) | Op::Lookup { .. } => join(&[], if class == Class::Single { class } else { Class::Double }),
            _ => join(&[], class),
        }
    }

    /// Inputs whose present value the output depends on.
    fn through(&self, i: usize) -> Vec<usize> {
        let nd = &self.nodes[i];
        let mut v = match &nd.op {
            Op::Integrator { state, .. } => nd.ins[1..].iter().copied().chain(*state).collect(),
            Op::Linear(l) if l.d.re.iter().all(|x| *x == 0.0) => vec![],
            Op::DiscreteLinear(l) if l.d.re.iter().all(|x| *x == 0.0) => vec![],
            Op::Transport { delay, .. } if *delay > 0.0 => vec![],
            Op::Delay { n, .. } if *n > 0 => vec![],
            Op::Accumulate { method: 0 | 3, .. } | Op::Memory { .. } => vec![],
            // What was stored before is read before it is replaced.
            Op::Write(s) => nd.ins.iter().copied().chain((0..self.nodes.len()).filter(|k| self.nodes[*k].unit == nd.unit && matches!(self.nodes[*k].op, Op::Hold | Op::Wire) && self.nodes[*k].ins == [*s])).collect(),
            Op::Merge { gates, .. } => nd.ins.iter().copied().chain(gates.iter().flatten().copied()).collect(),
            Op::Constraint(_) => nd.ins.iter().copied().chain([i]).collect(),
            Op::Kernel(k) => (0..nd.ins.len()).filter(|j| k.feeds(*j)).map(|j| nd.ins[j]).collect(),
            _ => nd.ins.clone(),
        };
        v.extend(nd.gate);
        v
    }
    /// The unit just below `level` that holds node `i`, if it is not on the level itself.
    fn below(&self, i: usize, level: Option<usize>) -> Option<usize> {
        let mut u = self.nodes[i].unit;
        while u != level {
            let p = self.units[u?].parent;
            if p == level {
                return u;
            }
            u = p;
        }
        None
    }
    /// Put nodes in an order in which each finds its inputs ready. Iterated subsystems
    /// count as one node here and are sorted for themselves.
    fn sort(&mut self, level: Option<usize>, set: &[usize]) -> R<Vec<Item>> {
        let n = self.nodes.len();
        let key = |s: &Sim, i: usize| s.below(i, level).map_or(i, |u| n + u);
        let mut deps: Vec<Vec<usize>> = vec![vec![]; n + self.units.len()];
        let (mut keys, mut member) = (vec![], vec![false; n]);
        set.iter().for_each(|i| member[*i] = true);
        for i in set {
            let k = key(self, *i);
            if !keys.contains(&k) || k < n {
                keys.push(k);
            }
            for d in self.through(*i).into_iter().filter(|d| member[*d]) {
                let d = key(self, d);
                if d != k || k < n {
                    deps[k].push(d);
                }
            }
        }
        let mut order = vec![];
        for c in components(&keys, &deps, &[]) {
            if c.len() == 1 && !deps[c[0]].contains(&c[0]) {
                if c[0] < n {
                    order.push(Item::Node(c[0]));
                    continue;
                }
                let unit = c[0] - n;
                let nodes: Vec<usize> = set.iter().copied().filter(|i| self.below(*i, level) == Some(unit)).collect();
                order.push(Item::Repeat { unit, items: self.sort(Some(unit), &nodes)?, nodes });
                continue;
            }
            if let Some(u) = c.iter().find(|k| **k >= n) {
                return err_id("Simulink:Engine:AlgLoopTrouble", format!("The subsystem '{}' is part of an algebraic loop. Put a Unit Delay or Memory block into the loop.", self.units[u - n].path));
            }
            // Guess outputs until the rest can be put in order.
            let mut tears: Vec<usize> = c.iter().copied().filter(|i| matches!(self.nodes[*i].op, Op::Constraint(_))).collect();
            if c.len() == 1 && !tears.is_empty() {
                return err(format!("Error in '{}': the input does not depend on the output.", self.nodes[c[0]].path));
            }
            let sorted = loop {
                let parts = components(&c, &deps, &tears);
                match parts.iter().find(|p| p.len() > 1 || deps[p[0]].contains(&p[0]) && !tears.contains(&p[0])) {
                    None => break parts.concat(),
                    Some(p) => {
                        // The node feeding most others in the loop cuts the most paths.
                        let feeds = |x: &usize| p.iter().filter(|q| deps[**q].contains(x)).count();
                        tears.push(*p.iter().max_by_key(|x| (feeds(x), usize::MAX - **x)).unwrap());
                    }
                }
            };
            let asked = c.iter().any(|i| matches!(self.nodes[*i].op, Op::Constraint(_)));
            let mut names: Vec<&str> = c.iter().map(|i| self.nodes[*i].path.as_str()).collect();
            names.dedup();
            let m = format!("Found an algebraic loop containing '{}'.", names.join("', '"));
            order.push(Item::Loop { order: sorted, tears });
            if !asked {
                self.complain("AlgebraicLoopMsg", m)?;
            }
        }
        Ok(order)
    }
    fn sample_times(&mut self) -> R<()> {
        let n = self.nodes.len();
        let fixed = self.fixed();
        let sampled = |o: &Op| match o {
            Op::Kernel(k) => k.sampled(),
            o => matches!(o, Op::Delay { .. } | Op::DiscreteLinear(_) | Op::Accumulate { .. } | Op::Hold),
        };
        let loose = |o: &Op| matches!(o, Op::Hold) || matches!(o, Op::Kernel(k) if k.loose());
        // Signals that follow the solver's own steps, and everything they reach.
        let mut smooth: Vec<bool> = self.nodes.iter().map(|n| match n.rate {
            Rate::Every(..) => false,
            Rate::Continuous => true,
            Rate::Inherit if n.unit.is_some() => false,
            Rate::Inherit => !n.x.is_empty() || n.ins.is_empty() && !matches!(n.op, Op::Constant(..) | Op::Store(..) | Op::Kernel(_)),
        }).collect();
        // The fastest sampled input sets the pace of what inherits.
        let mut pace: Vec<Option<(f64, f64)>> = self.nodes.iter().map(|n| if let Rate::Every(a, b) = n.rate { Some((a, b)) } else { None }).collect();
        let ratio = |o: &Op| if let Op::Kernel(k) = o { k.pace() } else { 1.0 };
        loop {
            let mut moved = false;
            for i in 0..n {
                let nd = &self.nodes[i];
                if nd.rate != Rate::Inherit {
                    continue;
                }
                if !smooth[i] && nd.ins.iter().any(|k| smooth[*k]) {
                    smooth[i] = true;
                    moved = true;
                }
                let r = nd.ins.iter().filter_map(|k| pace[*k]).min_by(|a, b| a.0.total_cmp(&b.0)).map(|r| (r.0 * ratio(&nd.op), r.1));
                if r.is_some() && pace[i].is_none_or(|p| r.unwrap().0 < p.0) {
                    pace[i] = r;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        for i in 0..n {
            if let (true, Rate::Inherit, false, Some((a, b))) = (sampled(&self.nodes[i].op), self.nodes[i].rate, smooth[i], pace[i]) {
                // A slower output still needs every input.
                let a = if ratio(&self.nodes[i].op) > 1.0 { self.nodes[i].ins.iter().filter_map(|k| pace[*k]).map(|r| r.0).fold(f64::INFINITY, f64::min) } else { a };
                self.nodes[i].rate = Rate::Every(a, b);
            }
        }
        let mut rates: Vec<(f64, f64)> = vec![];
        for i in 0..n {
            let nd = &self.nodes[i];
            if let Rate::Every(a, b) = nd.rate {
                if !rates.contains(&(a, b)) {
                    rates.push((a, b));
                }
            } else if sampled(&nd.op) && !loose(&nd.op) && !fixed && nd.unit.is_none() && nd.gate.is_none_or(|g| !matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
                // Without a rate it would depend on the solver's step.
                let only = self.nodes.iter().filter_map(|n| if let Rate::Every(a, b) = n.rate { Some((a, b)) } else { None }).next();
                let pure = self.nx == 0 && only.is_none();
                if !pure {
                    return err_id("Simulink:SampleTime:Continuous", format!("Block '{}' inherits a continuous sample time. Set its sample time, or choose a fixed-step solver.", nd.path));
                }
                self.config.insert("Pure".into(), "1".into());
            }
        }
        if self.config.contains_key("Pure") {
            if let Some(nd) = self.nodes.iter().find(|n| ratio(&n.op) != 1.0) {
                return err_id("Simulink:SampleTime:Inherited", format!("Block '{}' changes the rate of its input, which has no sample time. Set the sample time of the source.", nd.path));
            }
            // Nothing sets a rate: count in steps as a discrete model does.
            let h = self.step_setting("FixedStep")?.unwrap_or(0.2);
            for nd in &mut self.nodes {
                if sampled(&nd.op) && !loose(&nd.op) && nd.rate == Rate::Inherit && nd.unit.is_none() {
                    nd.rate = Rate::Every(h, 0.0);
                }
            }
            rates.push((h, 0.0));
        }
        self.rates = rates.into_iter().map(|r| (r.0, r.1, 0)).collect();
        self.hold(false);
        Ok(())
    }
    /// Sample time of each node for display: 0 when continuous, infinite when constant.
    pub(super) fn speeds(&self) -> Vec<f64> {
        let mut v: Vec<f64> = self.nodes.iter().map(|n| match n.rate {
            Rate::Every(a, _) => a,
            Rate::Continuous => 0.0,
            _ if !n.x.is_empty() || n.ins.is_empty() && !matches!(n.op, Op::Constant(..) | Op::Store(..)) => 0.0,
            _ => f64::INFINITY,
        }).collect();
        loop {
            let mut moved = false;
            for (i, n) in self.nodes.iter().enumerate().filter(|n| !matches!(n.1.rate, Rate::Every(..))) {
                let r = n.ins.iter().chain(&n.gate).filter_map(|k| v.get(*k)).fold(v[i], |a, b| a.min(*b));
                moved |= r < v[i];
                v[i] = r;
            }
            if !moved {
                return v;
            }
        }
    }
    /// Decide what is not evaluated between major steps: signals that change only in jumps.
    /// With `free`, jumps computed from signals happen inside steps too, and error control
    /// has to find them; used when zero crossings are not searched for.
    fn hold(&mut self, free: bool) {
        self.free = free;
        let n = self.nodes.len();
        let mut held = vec![true; n];
        loop {
            let mut moved = false;
            for i in 0..n {
                let nd = &self.nodes[i];
                let own = nd.unit.is_some() || match &nd.op {
                    Op::Kernel(k) => match k.held() {
                        Held::Jumps => true,
                        Held::Smooth => false,
                        Held::Inputs => matches!(nd.rate, Rate::Every(..)) || nd.ins.iter().all(|k| held[*k]),
                    },
                    Op::Compare(..) | Op::Logic(_) | Op::Jump(_) | Op::Relay { .. } | Op::Quantizer(_) if free => nd.ins.iter().all(|k| held[*k]),
                    Op::Constant(..) | Op::Store(..) | Op::Write(_) | Op::Count | Op::Step { .. } | Op::Pulse { .. } | Op::Square { .. } | Op::Hold | Op::Delay { .. } | Op::DiscreteLinear(_) | Op::Accumulate { .. } | Op::Random { .. } | Op::Compare(..) | Op::Logic(_) | Op::Jump(_) | Op::Relay { .. } | Op::Quantizer(_) | Op::Gate { .. } | Op::Memory { .. } | Op::Derivative => true,
                    Op::Sine { .. } | Op::Clock | Op::Table { .. } | Op::Sawtooth { .. } | Op::Ramp { .. } | Op::Repeat { .. } | Op::Chirp { .. } => matches!(nd.rate, Rate::Every(..)),
                    Op::External { .. } | Op::Transport { .. } | Op::Integrator { .. } | Op::StatePort(_) | Op::Linear(_) | Op::RateLimit { .. } => false,
                    _ => nd.ins.iter().all(|k| held[*k]),
                };
                if held[i] && !own {
                    held[i] = false;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        for (n, h) in self.nodes.iter_mut().zip(held) {
            // A slope is not a staircase, though it is only computed at major steps.
            n.held = h && !matches!(n.op, Op::Derivative);
        }
    }
    pub(super) fn fixed(&self) -> bool {
        super::solver::FIXED.contains(&self.config["Solver"].as_str())
    }
    pub(super) fn step_setting(&self, n: &str) -> R<Option<f64>> {
        self.config.get(&format!("={n}")).map_or(Ok(None), |v| v.parse().map(Some).map_err(|_| MError::new("", format!("Invalid setting for '{n}'."))))
    }
    /// Evaluate the numeric settings of the solver.
    pub(super) fn settings(&mut self, it: &mut Interp) -> R<()> {
        for n in ["StartTime", "StopTime", "FixedStep", "MaxStep", "InitialStep", "RelTol", "AbsTol", "MaxOrder", "ExtrapolationOrder"] {
            let s = self.config[n].clone();
            if s.trim() == "auto" {
                continue;
            }
            let v = eval_in(it, &vec![], &s).and_then(|v| v.scalar()).map_err(|e| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': {}", e.msg)))?;
            if v.is_nan() || !n.ends_with("Time") && !(v > 0.0) {
                return err_id("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': it must be positive."));
            }
            self.config.insert(format!("={n}"), v.to_string());
        }
        Ok(())
    }

    // ---- evaluation ----

    /// The first states.
    pub(super) fn begin(&mut self) -> Vec<f64> {
        self.start()
    }
    /// One step of a subsystem that was called.
    pub(super) fn once(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>) -> R<()> {
        self.major(it, t, x, &[])?;
        self.commit(it, t, &[], x)
    }
    fn major(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>, hit: &[bool]) -> R<()> {
        it.sim.now = t;
        let order = std::mem::take(&mut self.order);
        let r = self.evaluate(it, &order, t, x, Some(hit));
        self.order = order;
        r
    }
    /// Let blocks with a memory react to this step before anything is recorded or integrated.
    fn settle(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>, hit: &[bool]) -> R<()> {
        let all: Vec<usize> = (0..self.nodes.len()).filter(|i| matches!(&self.nodes[*i].op, Op::Kernel(k) if k.recalls())).collect();
        // One switch may trip the next; ones that trip each other for ever wait for the next step.
        for _ in 0..50 {
            let mut moved = false;
            for &i in &all {
                let Op::Kernel(mut k) = std::mem::replace(&mut self.nodes[i].op, Op::Sink) else { unreachable!() };
                let nd = &self.nodes[i];
                if nd.gate.is_some_and(|g| self.y[g][0] == 0.0) {
                    self.nodes[i].op = Op::Kernel(k);
                    continue;
                }
                let on = !matches!(nd.rate, Rate::Every(a, b) if !self.rates.iter().zip(hit).any(|(r, h)| *h && (r.0, r.1) == (a, b)));
                let mut c = self.ctx(it, nd, t, true, on);
                let r = k.settle(&mut c, &In { y: &self.y, ty: &self.ty, ins: &nd.ins }, &mut x[nd.x.clone()]).map_err(|e| from(&nd.path, e));
                self.nodes[i].op = Op::Kernel(k);
                moved |= r?;
            }
            if !moved {
                break;
            }
            // Iterated subsystems move on when they run, so they must not run twice.
            if self.units.is_empty() { self.major(it, t, x, hit)? } else { self.minor(it, t, x)? }
        }
        Ok(())
    }
    fn minor(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>) -> R<()> {
        let order = std::mem::take(&mut self.order);
        let r = self.evaluate(it, &order, t, x, None);
        self.order = order;
        r
    }
    fn evaluate(&mut self, it: &mut Interp, order: &[Item], t: f64, x: &mut Vec<f64>, hit: Option<&[bool]>) -> R<()> {
        for o in order {
            match o {
                Item::Node(i) => self.output(it, *i, t, x, hit)?,
                Item::Loop { order, tears } => self.solve_loop(it, order, tears, t, x, hit)?,
                Item::Repeat { unit, items, nodes } => {
                    if let Some(h) = hit {
                        self.repeat(it, *unit, items, nodes, t, x, h)?;
                    }
                }
            }
        }
        Ok(())
    }
    /// Run an iterated subsystem as often as it asks for. All passes but the last are
    /// made final here, so the next one finds the states they left.
    #[allow(clippy::too_many_arguments)]
    fn repeat(&mut self, it: &mut Interp, unit: usize, items: &[Item], nodes: &[usize], t: f64, x: &mut Vec<f64>, hit: &[bool]) -> R<()> {
        let u = &self.units[unit];
        let runs = u.gate.map_or(1.0, |g| self.y[g][0]);
        self.units[unit].idle = runs == 0.0;
        if runs == 0.0 {
            // Outputs that reset still have to.
            return self.evaluate(it, items, t, x, Some(hit));
        }
        if self.units[unit].reset || self.units[unit].gate.is_some_and(|g| self.y[g][1] != 0.0) {
            nodes.iter().for_each(|i| self.reset(*i, x));
        }
        let mut k = 0.0;
        loop {
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            let go = match self.units[unit].kind {
                Loop::Calls => k < runs,
                Loop::For { count, limit, base } => {
                    self.y[count][0] = k + base;
                    // A limit from outside is ready before the first pass.
                    let n = limit.unwrap_or_else(|| self.outside(count, 0));
                    k < n.floor()
                }
                Loop::While { count, max, before } => {
                    self.y[count][0] = k + 1.0;
                    let ins = &self.nodes[count].ins;
                    let on = if k > 0.0 { self.y[ins[0]][0] != 0.0 } else { !before || self.outside(count, 1) != 0.0 };
                    on && (max < 0.0 || k < max)
                }
            };
            if !go {
                break;
            }
            if k > 0.0 {
                self.commit_nodes(it, t, hit, x, nodes)?;
            }
            self.evaluate(it, items, t, x, Some(hit))?;
            k += 1.0;
            if k > 1e7 {
                return err(format!("Error in '{}': the subsystem does not stop iterating.", self.units[unit].path));
            }
        }
        self.units[unit].idle = k == 0.0;
        Ok(())
    }
    /// The value of an input that comes from outside its unit, followed through its ports.
    fn outside(&self, i: usize, k: usize) -> f64 {
        let mut n = self.nodes[i].ins[k];
        while self.nodes[n].unit == self.nodes[i].unit && matches!(self.nodes[n].op, Op::Wire) {
            n = self.nodes[n].ins[0];
        }
        self.y[n][0]
    }
    /// Newton's method on the guessed outputs.
    fn solve_loop(&mut self, it: &mut Interp, order: &[usize], tears: &[usize], t: f64, x: &mut Vec<f64>, hit: Option<&[bool]>) -> R<()> {
        let mut z: Vec<f64> = tears.iter().flat_map(|i| self.y[*i].clone()).collect();
        if z.iter().any(|v| !v.is_finite()) {
            z.iter_mut().for_each(|v| *v = 0.0);
        }
        let mut residual = |s: &mut Sim, x: &mut Vec<f64>, z: &[f64]| -> R<Vec<f64>> {
            let mut k = 0;
            for i in tears {
                let n = s.y[*i].len();
                s.y[*i].copy_from_slice(&z[k..k + n]);
                k += n;
            }
            let mut new: HashMap<usize, Vec<f64>> = HashMap::new();
            for i in order {
                if tears.contains(i) {
                    let old = s.y[*i].clone();
                    s.output(it, *i, t, x, hit)?;
                    new.insert(*i, std::mem::replace(&mut s.y[*i], old));
                } else {
                    s.output(it, *i, t, x, hit)?;
                }
            }
            Ok(tears.iter().flat_map(|i| new.remove(i).unwrap()).zip(z).map(|(a, b)| a - b).collect())
        };
        let n = z.len();
        let small = |r: &[f64], z: &[f64]| r.iter().zip(z).all(|(r, z)| r.abs() <= 1e-10 * z.abs().max(1.0));
        let mut r = residual(self, x, &z)?;
        for _ in 0..60 {
            if small(&r, &z) {
                return Ok(());
            }
            let mut j = Tensor::zeros(&[n, n]);
            for c in 0..n {
                let h = 1e-7 * z[c].abs().max(1.0);
                let mut q = z.clone();
                q[c] += h;
                let v = residual(self, x, &q)?;
                for k in 0..n {
                    j.re[k + c * n] = (v[k] - r[k]) / h;
                }
            }
            let step = la::solve(&j, &Tensor::col(r.iter().map(|v| -v).collect()))?;
            la::WARN.with(|w| w.borrow_mut().take());
            if step.re.iter().any(|v| !v.is_finite()) {
                break;
            }
            // Halve the step until it helps.
            let size = |r: &[f64]| r.iter().map(|v| v * v).sum::<f64>();
            let mut k = 1.0;
            loop {
                let q: Vec<f64> = z.iter().zip(&step.re).map(|(a, b)| a + k * b).collect();
                let v = residual(self, x, &q)?;
                if size(&v) < size(&r) || k < 1e-3 {
                    (z, r) = (q, v);
                    break;
                }
                k /= 2.0;
            }
        }
        if small(&r, &z) {
            return Ok(());
        }
        err_id("Simulink:Engine:AlgLoopTrouble", format!("The algebraic loop containing '{}' could not be solved at time {}.", self.nodes[order[0]].path, crate::format::g(t, 6)))
    }

    fn output(&mut self, it: &mut Interp, i: usize, t: f64, x: &mut Vec<f64>, hit: Option<&[bool]>) -> R<()> {
        let major = hit.is_some();
        let nd = &self.nodes[i];
        if !major && nd.held {
            return Ok(());
        }
        if let Some(g) = nd.gate {
            if self.y[g][0] == 0.0 {
                match &nd.op {
                    Op::Out { reset: true, first } => {
                        let v = first.clone();
                        self.y[i].iter_mut().enumerate().for_each(|(k, o)| *o = at(&v, k));
                    }
                    Op::Gate { .. } => self.y[i].fill(0.0),
                    _ => {}
                }
                return Ok(());
            }
            // A triggered subsystem runs at one instant.
            if !major && matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. }) {
                return Ok(());
            }
            if self.y[g][1] != 0.0 && major && nd.unit.is_none_or(|u| self.nodes[g].unit == Some(u)) {
                self.reset(i, x);
            }
        }
        let nd = &self.nodes[i];
        let mut on = true;
        if let (Some(h), Rate::Every(a, b)) = (hit, nd.rate) {
            // Sampled blocks speak only at their own times.
            on = self.rates.iter().position(|r| (r.0, r.1) == (a, b)).is_some_and(|r| h[r]);
            if !on && !matches!(&nd.op, Op::Kernel(k) if k.always()) {
                return Ok(());
            }
        }
        if let Op::Write(s) = nd.op {
            if major {
                let (v, n) = (self.y[nd.ins[0]].clone(), self.y[s].len());
                if v.len() != 1 && v.len() != n {
                    return err_id("Simulink:Engine:Dimensions", format!("Error in '{}': the data store has {n} elements, but the signal has width {}.", nd.path, v.len()));
                }
                let f = self.nodes[s].fit.clone();
                self.y[s].iter_mut().enumerate().for_each(|(k, o)| *o = f.as_ref().map_or(at(&v, k), |f| f.apply(at(&v, k))));
            }
            return Ok(());
        }
        // A block wired to itself reads its output while writing it.
        let mut o = if nd.ins.contains(&i) { self.y[i].clone() } else { std::mem::take(&mut self.y[i]) };
        let r = if matches!(self.nodes[i].op, Op::Kernel(_)) {
            let Op::Kernel(mut k) = std::mem::replace(&mut self.nodes[i].op, Op::Sink) else { unreachable!() };
            let nd = &self.nodes[i];
            let mut c = self.ctx(it, nd, t, major, on);
            let r = k.output(&mut c, &In { y: &self.y, ty: &self.ty, ins: &nd.ins }, &mut x[nd.x.clone()], &mut o).map_err(|e| from(&nd.path, e));
            if major && r.is_ok() {
                for (n, v) in k.stored() {
                    let s = self.nodes[i].ins[*n];
                    let f = self.nodes[s].fit.clone();
                    self.y[s].iter_mut().zip(v).for_each(|(o, v)| *o = f.as_ref().map_or(*v, |f| f.apply(*v)));
                }
            }
            self.nodes[i].op = Op::Kernel(k);
            r
        } else {
            self.compute(i, t, x, major, &mut o)
        };
        if let Some(f) = &self.nodes[i].fit {
            o.iter_mut().for_each(|v| *v = f.apply(*v));
        }
        self.y[i] = o;
        r
    }
    fn ctx<'a>(&self, it: &'a mut Interp, nd: &Node, t: f64, major: bool, hit: bool) -> Ctx<'a> {
        let ts = match nd.rate {
            Rate::Every(a, _) => Some(a),
            _ if nd.gate.is_none() && nd.unit.is_none() => self.step,
            _ => None,
        };
        Ctx { it, t, major, hit, last: nd.last, ts }
    }
    fn reset(&mut self, i: usize, x: &mut [f64]) {
        let (len, numel, complex) = (self.ty[i].len(), self.ty[i].numel(), self.ty[i].complex);
        let nd = &mut self.nodes[i];
        let r = nd.x.clone();
        match &mut nd.op {
            Op::Integrator { x0, .. } => r.enumerate().for_each(|(k, j)| x[j] = at(x0, k)),
            Op::Linear(l) => x[r].copy_from_slice(&l.x0),
            Op::DiscreteLinear(l) => nd.d = l.x0.clone(),
            Op::Delay { x0, .. } | Op::Memory { x0 } => {
                let full = x0.len() == nd.d.len();
                nd.d.iter_mut().enumerate().for_each(|(k, v)| *v = if full { x0[k] } else if complex && k % len >= numel { 0.0 } else { at(x0, k % len) });
            }
            Op::Accumulate { x0, .. } => (0..nd.d.len() / 2).for_each(|k| nd.d[k] = at(x0, k)),
            Op::Kernel(k) => k.init(&mut x[r]),
            _ => {}
        }
    }
    fn compute(&mut self, i: usize, t: f64, x: &mut [f64], major: bool, o: &mut Vec<f64>) -> R<()> {
        let nd = &self.nodes[i];
        let y = &self.y;
        let u = |k: usize| -> &[f64] { &y[nd.ins[k]] };
        let xs = nd.x.clone();
        macro_rules! each {
            (|$k:ident| $e:expr) => {
                for $k in 0..o.len() {
                    o[$k] = $e;
                }
            };
        }
        match &nd.op {
            Op::Constant(v, _) => o.copy_from_slice(v),
            Op::Step { time, before, after } => each!(|k| if t >= at(time, k) { at(after, k) } else { at(before, k) }),
            Op::Ramp { slope, start, y0 } => each!(|k| at(y0, k) + at(slope, k) * (t - at(start, k)).max(0.0)),
            Op::Sine { amp, bias, freq, phase } => each!(|k| at(amp, k) * (at(freq, k) * t + at(phase, k)).sin() + at(bias, k)),
            Op::Pulse { amp, period, width, delay } => {
                let p = t - delay;
                let q = p - (p / period + 1e-9).floor() * period;
                let on = p >= -1e-9 * period && q < width - 1e-9 * period;
                each!(|k| if on { at(amp, k) } else { 0.0 })
            }
            Op::Square { amp, freq } => {
                let p = (t * freq + 1e-9).rem_euclid(1.0);
                o[0] = if p < 0.5 { *amp } else { -*amp };
            }
            Op::Sawtooth { amp, freq } => {
                // The period is the one the step began in.
                let base = if major { (t * freq + 1e-9).floor() } else { ((nd.last * freq) + 1e-9).floor() };
                o[0] = amp * (2.0 * (t * freq - base) - 1.0);
            }
            Op::Repeat { t: ts, y: ys } => {
                let p = ts[ts.len() - 1];
                let base = ((if major { t } else { nd.last }) / p + 1e-9).floor() * p;
                o[0] = interp1(ts, ys, (t - base).max(0.0), true);
            }
            Op::Chirp { f1, t: tt, f2 } => o[0] = (std::f64::consts::TAU * (f1 * t + (f2 - f1) / (2.0 * tt) * t * t)).sin(),
            Op::Clock => o[0] = t,
            Op::Random { a, b, normal, .. } => {
                if major {
                    // Drawn from the committed seeds, so evaluating twice agrees.
                    for k in 0..o.len() {
                        let mut r = Lehmer(nd.d[k]);
                        o[k] = if *normal { at(a, k) + at(b, k) * r.normal() } else { at(a, k) + (at(b, k) - at(a, k)) * r.next() };
                    }
                }
            }
            Op::Table { t: ts, y: ys, width, after } => {
                let n = ts.len();
                let end = ts[n - 1];
                for k in 0..*width {
                    let v = |i: usize| ys[i * width + k];
                    o[k] = if t < ts[0] {
                        0.0
                    } else if n == 1 || t > end && *after == 1 {
                        v(n - 1)
                    } else if t > end && *after == 2 {
                        0.0
                    } else {
                        let i = ts.partition_point(|q| *q <= t).clamp(1, n - 1);
                        if ts[i] == ts[i - 1] { v(i) } else { v(i - 1) + (v(i) - v(i - 1)) * (t - ts[i - 1]) / (ts[i] - ts[i - 1]) }
                    };
                }
            }
            Op::External { port } => {
                let e = &self.external[*port];
                each!(|k| at(e, k))
            }
            Op::Wire | Op::Out { .. } => {
                let v = u(0);
                each!(|k| at(v, k))
            }
            Op::Integrator { reset, ic, lim, .. } => {
                if major {
                    if let Some(e) = reset {
                        let v = u(1)[0];
                        if nd.last != f64::NEG_INFINITY && e.hit(nd.d[0], v) || *e == Edge::Level && v != 0.0 {
                            for k in 0..o.len() {
                                x[xs.start + k] = if *ic { at(u(2), k) } else if let Op::Integrator { x0, .. } = &nd.op { at(x0, k) } else { 0.0 };
                            }
                        }
                    }
                    if *ic && nd.last == f64::NEG_INFINITY {
                        for k in 0..o.len() {
                            x[xs.start + k] = at(u(1 + reset.is_some() as usize), k);
                        }
                    }
                    if let Some((lo, hi)) = lim {
                        for k in 0..o.len() {
                            x[xs.start + k] = x[xs.start + k].min(at(hi, k)).max(at(lo, k));
                        }
                    }
                }
                match lim {
                    Some((lo, hi)) => each!(|k| x[xs.start + k].min(at(hi, k)).max(at(lo, k))),
                    None => o.copy_from_slice(&x[xs]),
                }
            }
            Op::StatePort(n) => o.copy_from_slice(&x[self.nodes[*n].x.clone()]),
            Op::Derivative => {
                if major {
                    let h = t - nd.last;
                    let v = u(0);
                    // At a repeated instant the last slope still holds.
                    if nd.last == f64::NEG_INFINITY {
                        o.fill(0.0);
                    } else if h > 0.0 {
                        each!(|k| (v[k] - nd.d[k]) / h);
                    }
                }
            }
            Op::Linear(l) => {
                o.fill(0.0);
                mul_add(&l.c, &x[xs], o);
                mul_add(&l.d, u(0), o);
            }
            Op::DiscreteLinear(l) => {
                o.fill(0.0);
                mul_add(&l.c, &nd.d, o);
                mul_add(&l.d, u(0), o);
            }
            Op::Transport { delay, y0 } => {
                let v = if *delay == 0.0 { u(0)[0] } else { delayed(&nd.d, t - delay, *y0) };
                o[0] = v;
            }
            Op::Delay { n, .. } => {
                if *n == 0 {
                    let v = u(0);
                    each!(|k| v[k])
                } else {
                    let n = o.len();
                    o.copy_from_slice(&nd.d[..n]);
                }
            }
            Op::Memory { .. } => o.copy_from_slice(&nd.d),
            Op::Hold => {
                let v = u(0);
                each!(|k| v[k])
            }
            Op::Accumulate { k: g, method, lim, .. } => {
                let ts = if let Rate::Every(a, _) = nd.rate { a } else if nd.last.is_finite() { t - nd.last } else { 0.0 };
                let w = o.len();
                for k in 0..w {
                    let now = if *method == 1 || *method == 2 { at(u(0), k) } else { 0.0 };
                    let v = nd.d[k] + match method {
                        1 => g * ts * now,
                        2 => g * ts * now / 2.0,
                        _ => 0.0,
                    };
                    o[k] = lim.as_ref().map_or(v, |(lo, hi)| v.min(at(hi, k)).max(at(lo, k)));
                }
            }
            Op::Sum(s) => {
                if s.len() == 1 {
                    let v: f64 = u(0).iter().sum();
                    o[0] = if s[0] == '-' { -v } else { v };
                } else {
                    each!(|k| s.iter().enumerate().map(|(j, c)| if *c == '-' { -at(u(j), k) } else { at(u(j), k) }).sum())
                }
            }
            Op::Gain(g, true) if !g.is_scalar() => {
                o.fill(0.0);
                mul_add(g, u(0), o);
            }
            Op::Gain(g, _) => {
                let v = u(0);
                each!(|k| at(&g.re, k) * at(v, k))
            }
            Op::Product(s) => {
                if s.len() == 1 {
                    if s[0] == '*' {
                        o[0] = u(0).iter().product();
                    } else {
                        each!(|k| 1.0 / u(0)[k]);
                    }
                } else {
                    each!(|k| s.iter().enumerate().fold(1.0, |p, (j, c)| if *c == '/' { p / at(u(j), k) } else { p * at(u(j), k) }))
                }
            }
            Op::Map(f) | Op::Jump(f) => {
                let v = u(0);
                each!(|k| f(v[k]))
            }
            Op::Map2(f) => each!(|k| f(at(u(0), k), at(u(1), k))),
            Op::Bias(b) => each!(|k| at(u(0), k) + at(b, k)),
            Op::MinMax(max) => {
                let pick = |a: f64, b: f64| if *max { a.max(b) } else { a.min(b) };
                if nd.ins.len() == 1 {
                    o[0] = u(0).iter().copied().reduce(pick).unwrap_or(0.0);
                } else {
                    each!(|k| (0..nd.ins.len()).map(|j| at(u(j), k)).reduce(pick).unwrap())
                }
            }
            Op::Dot => {
                let (a, b) = (u(0), u(1));
                o[0] = (0..a.len().max(b.len())).map(|k| at(a, k) * at(b, k)).sum();
            }
            Op::Compare(r, c) => each!(|k| r.test(at(u(0), k), c.as_ref().map_or_else(|| at(u(1), k), |c| at(c, k))) as u8 as f64),
            Op::Logic(f) => {
                let w = if nd.ins.len() == 1 && f != "NOT" { u(0).len() } else { 1 };
                for k in 0..o.len() {
                    let v: Vec<bool> = if w > 1 { u(0).iter().map(|x| *x != 0.0).collect() } else { (0..nd.ins.len()).map(|j| at(u(j), k) != 0.0).collect() };
                    let (all, any) = (v.iter().all(|b| *b), v.iter().any(|b| *b));
                    o[k] = match f.as_str() {
                        "OR" => any,
                        "NAND" => !all,
                        "NOR" => !any,
                        "XOR" => v.iter().filter(|b| **b).count() % 2 == 1,
                        "NOT" => !v[0],
                        _ => all,
                    } as u8 as f64;
                }
            }
            Op::Saturate(lo, hi) => each!(|k| at(u(0), k).min(at(hi, k)).max(at(lo, k))),
            Op::DeadZone(lo, hi) => each!(|k| {
                let v = at(u(0), k);
                if v > at(hi, k) { v - at(hi, k) } else if v < at(lo, k) { v - at(lo, k) } else { 0.0 }
            }),
            Op::Relay { on, off, yon, yoff } => each!(|k| {
                let v = at(u(0), k);
                if v >= at(on, k) || nd.d[k] != 0.0 && v > at(off, k) { at(yon, k) } else { at(yoff, k) }
            }),
            Op::Quantizer(q) => each!(|k| at(q, k) * (at(u(0), k) / at(q, k)).round()),
            Op::RateLimit { up, down } => {
                let v = u(0);
                if nd.last == f64::NEG_INFINITY {
                    each!(|k| v[k]);
                } else {
                    let h = t - nd.last;
                    each!(|k| nd.d[k] + (v[k] - nd.d[k]).min(up * h).max(down * h));
                }
            }
            Op::Backlash { width, .. } => each!(|k| nd.d[k].max(at(u(0), k) - width / 2.0).min(at(u(0), k) + width / 2.0)),
            Op::Coulomb { offset, gain } => each!(|k| {
                let v = at(u(0), k);
                if v == 0.0 { 0.0 } else { v.signum() * (at(gain, k) * v.abs() + at(offset, k)) }
            }),
            Op::Lookup { x: xs, y: ys, clip } => each!(|k| interp1(xs, ys, u(0)[k], *clip)),
            Op::Mux => {
                let mut k = 0;
                for j in 0..nd.ins.len() {
                    o[k..k + u(j).len()].copy_from_slice(u(j));
                    k += u(j).len();
                }
            }
            Op::Switch { criterion, threshold } => each!(|k| {
                // Between major steps the choice stays as it was.
                let q = if u(1).len() == 1 { 0 } else { k };
                let c = if major || self.free { u(1)[q] } else { nd.d[q] };
                let first = match criterion {
                    0 => c >= at(threshold, k),
                    1 => c > at(threshold, k),
                    _ => c != 0.0,
                };
                at(u(if first { 0 } else { 2 }), k)
            }),
            Op::Slice(part) => {
                let start = match &self.ty[nd.ins[0]].bus {
                    Some(b) => b[..*part].iter().map(|t| t.1.len()).sum(),
                    None => 0,
                };
                let n = o.len();
                o.copy_from_slice(&u(0)[start..start + n]);
            }
            Op::Gate { enable, trigger, call, action, fresh, reset } if major => {
                let begun = nd.last != f64::NEG_INFINITY;
                let mut k = 0;
                let mut next = || {
                    k += 1;
                    &y[nd.ins[k - 1]]
                };
                let (mut n, mut anew) = (1.0, false);
                if *enable && !next().iter().any(|v| *v > 0.0) {
                    n = 0.0;
                }
                if *call {
                    n *= next()[0].max(0.0).floor();
                } else if let Some(e) = trigger {
                    let v = next()[0];
                    n *= (begun && e.hit(nd.d[1], v)) as u8 as f64;
                }
                if *action && next()[0] <= 0.0 {
                    n = 0.0;
                }
                if let Some(e) = reset {
                    anew = e.hit(nd.d[2], next()[0]) && (begun || *e == Edge::Level);
                }
                anew |= *fresh && nd.d[0] == 0.0 && begun;
                // An inner gate passes on that the outer states start anew.
                anew |= nd.gate.is_some_and(|g| y[g][1] != 0.0);
                (o[0], o[1]) = (n, (anew && n > 0.0) as u8 as f64);
            }
            Op::Merge { gates, .. } => {
                let now = gates.iter().rposition(|g| g.is_none_or(|g| y[g][0] != 0.0));
                let pick = if major { now } else { Some(nd.d[0]).filter(|v| !v.is_nan()).map(|v| v as usize) };
                if let Some(k) = pick {
                    o.copy_from_slice(u(k));
                }
            }
            // The loop solver looks for the output that leaves no difference.
            Op::Constraint(_) => each!(|k| o[k] + at(u(0), k)),
            Op::Gate { .. } | Op::Store(..) | Op::Count | Op::Write(_) | Op::Kernel(_) | Op::Sink => {}
        }
        Ok(())
    }
    /// Remember what the next major step needs.
    fn commit(&mut self, it: &mut Interp, t: f64, hit: &[bool], x: &[f64]) -> R<()> {
        let all: Vec<usize> = (0..self.nodes.len()).collect();
        self.commit_nodes(it, t, hit, x, &all)
    }
    fn commit_nodes(&mut self, it: &mut Interp, t: f64, hit: &[bool], x: &[f64], set: &[usize]) -> R<()> {
        for i in set.iter().copied() {
            let on = self.nodes[i].gate.is_none_or(|g| self.y[g][0] != 0.0) && self.nodes[i].unit.is_none_or(|u| !self.units[u].idle);
            let y = &self.y;
            let nd = &mut self.nodes[i];
            let u0 = nd.ins.first().map(|k| &y[*k]);
            let sampled = match nd.rate {
                Rate::Every(a, b) => self.rates.iter().position(|r| (r.0, r.1) == (a, b)).is_some_and(|r| hit[r]),
                _ => true,
            };
            match &nd.op {
                Op::Gate { enable, trigger, call, action, reset, .. } => {
                    let mut u = nd.ins.iter().map(|k| &y[*k]);
                    let mut open = true;
                    if *enable {
                        open &= u.next().unwrap().iter().any(|v| *v > 0.0);
                    }
                    if trigger.is_some() || *call {
                        nd.d[1] = u.next().unwrap()[0];
                    }
                    if *action {
                        open &= u.next().unwrap()[0] > 0.0;
                    }
                    if reset.is_some() {
                        nd.d[2] = u.next().unwrap()[0];
                    }
                    nd.d[0] = open as u8 as f64;
                }
                _ if !on => continue,
                Op::Kernel(_) => {
                    let Op::Kernel(mut k) = std::mem::replace(&mut nd.op, Op::Sink) else { unreachable!() };
                    let nd = &self.nodes[i];
                    let mut c = self.ctx(it, nd, t, true, sampled);
                    let r = k.commit(&mut c, &In { y: &self.y, ty: &self.ty, ins: &nd.ins }, &x[nd.x.clone()], &self.y[i]).map_err(|e| from(&nd.path, e));
                    self.nodes[i].op = Op::Kernel(k);
                    r?;
                    // A sampled block measures from its own last sample.
                    if sampled {
                        self.nodes[i].last = t;
                    }
                    continue;
                }
                Op::Merge { gates, .. } => {
                    if let Some(k) = gates.iter().rposition(|g| g.is_none_or(|g| y[g][0] != 0.0)) {
                        nd.d[0] = k as f64;
                    }
                }
                Op::Integrator { reset: Some(_), .. } => nd.d[0] = y[nd.ins[1]][0],
                Op::Derivative | Op::Memory { .. } => {
                    let v = u0.unwrap();
                    (0..nd.d.len()).for_each(|k| nd.d[k] = at(v, k));
                }
                Op::Transport { delay, .. } if *delay > 0.0 => {
                    nd.d.extend([t, u0.unwrap()[0]]);
                    // Drop what no step can ask for again.
                    let old = (0..nd.d.len() / 2).take_while(|k| nd.d[2 * k] < t - delay).count();
                    if old > 4096 {
                        nd.d.drain(..2 * (old - 2));
                    }
                }
                Op::Switch { .. } => nd.d = y[nd.ins[1]].clone(),
                Op::Relay { on, off, .. } => {
                    let v = u0.unwrap();
                    (0..nd.d.len()).for_each(|k| nd.d[k] = (at(v, k) >= at(on, k) || nd.d[k] != 0.0 && at(v, k) > at(off, k)) as u8 as f64);
                }
                Op::RateLimit { .. } | Op::Backlash { .. } => nd.d = y[i].clone(),
                _ if !sampled => continue,
                Op::Random { normal, .. } => {
                    for d in &mut nd.d {
                        let mut r = Lehmer(*d);
                        if *normal { r.normal() } else { r.next() };
                        *d = r.0;
                    }
                }
                Op::Delay { n, .. } if *n > 0 => {
                    let (v, w) = (u0.unwrap(), y[i].len());
                    nd.d.drain(..w);
                    nd.d.extend((0..w).map(|k| at(v, k)));
                }
                Op::DiscreteLinear(l) => {
                    let mut x = vec![0.0; nd.d.len()];
                    mul_add(&l.a, &nd.d, &mut x);
                    mul_add(&l.b, u0.unwrap(), &mut x);
                    nd.d = x;
                }
                Op::Accumulate { k: g, method, lim, .. } => {
                    let ts = match nd.rate {
                        Rate::Every(a, _) => a,
                        _ if nd.last.is_finite() => t - nd.last,
                        _ => 0.0,
                    };
                    let (v, w) = (u0.unwrap(), y[i].len());
                    for k in 0..w {
                        let v = at(v, k);
                        let s = match method {
                            0 => nd.d[k] + g * ts * v,
                            1 => y[i][k],
                            2 => y[i][k] + g * ts * v / 2.0,
                            _ => nd.d[k] + g * v,
                        };
                        nd.d[k] = lim.as_ref().map_or(s, |(lo, hi)| s.min(at(hi, k)).max(at(lo, k)));
                    }
                }
                _ => {}
            }
            nd.last = t;
        }
        Ok(())
    }
    pub(super) fn derivative(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>, first: bool) -> R<Vec<f64>> {
        // At the start of a step the major evaluation is still valid.
        if !first {
            self.minor(it, t, x)?;
        }
        let mut dx = vec![0.0; self.nx];
        for i in 0..self.nodes.len() {
            let nd = &self.nodes[i];
            if nd.x.is_empty() || nd.gate.is_some_and(|g| self.y[g][0] == 0.0 || matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
                continue;
            }
            let (s, u) = (nd.x.start, nd.ins.first().map_or(&[][..], |k| &self.y[*k]));
            match &nd.op {
                Op::Integrator { reset, lim, .. } => {
                    let stop = *reset == Some(Edge::Level) && self.y[nd.ins[1]][0] != 0.0;
                    for k in 0..nd.x.len() {
                        let v = at(u, k);
                        let full = lim.as_ref().is_some_and(|(lo, hi)| x[s + k] >= at(hi, k) && v > 0.0 || x[s + k] <= at(lo, k) && v < 0.0);
                        dx[s + k] = if stop || full { 0.0 } else { v };
                    }
                }
                Op::Linear(l) => {
                    let o = &mut dx[nd.x.clone()];
                    mul_add(&l.a, &x[nd.x.clone()], o);
                    mul_add(&l.b, u, o);
                }
                Op::Kernel(_) => {
                    let Op::Kernel(mut k) = std::mem::replace(&mut self.nodes[i].op, Op::Sink) else { unreachable!() };
                    let nd = &self.nodes[i];
                    let mut c = self.ctx(it, nd, t, first, false);
                    let r = k.derivative(&mut c, &In { y: &self.y, ty: &self.ty, ins: &nd.ins }, &x[nd.x.clone()], &mut dx[nd.x.clone()]).map_err(|e| from(&nd.path, e));
                    self.nodes[i].op = Op::Kernel(k);
                    r?;
                }
                _ => {}
            }
        }
        Ok(dx)
    }
    /// Values whose change of sign marks a jump.
    fn crossings(&self, x: &[f64]) -> Vec<f64> {
        let mut o = vec![];
        for nd in &self.nodes {
            let off = nd.gate.is_some_and(|g| self.y[g][0] == 0.0) || nd.unit.is_some();
            let u = |k: usize| self.y[nd.ins[k]].as_slice();
            // Outputs that jump must also notice a signal leaving zero.
            let jumps = nd.held || matches!(nd.op, Op::Switch { .. });
            let mut push = |v: f64| o.push(if off || !v.is_finite() || v == 0.0 && !jumps { f64::NAN } else { v });
            match &nd.op {
                Op::Compare(_, c) => {
                    let n = c.as_ref().map_or_else(|| u(1).len(), |c| c.len()).max(u(0).len());
                    (0..n).for_each(|k| push(at(u(0), k) - c.as_ref().map_or_else(|| at(u(1), k), |c| at(c, k))));
                }
                Op::Jump(f) if f(-3.5) == -1.0 => u(0).iter().for_each(|v| push(*v)),
                Op::Map(f) if f(-2.0) == 2.0 && f(-3.0) == 3.0 => u(0).iter().for_each(|v| push(*v)),
                Op::Coulomb { .. } => u(0).iter().for_each(|v| push(*v)),
                Op::Saturate(a, b) | Op::DeadZone(a, b) => u(0).iter().enumerate().for_each(|(k, v)| {
                    push(v - at(a, k));
                    push(v - at(b, k));
                }),
                Op::Relay { on, off, .. } => u(0).iter().enumerate().for_each(|(k, v)| push(v - if nd.d[k] != 0.0 { at(off, k) } else { at(on, k) })),
                Op::Switch { criterion, threshold } => u(1).iter().enumerate().for_each(|(k, v)| push(if *criterion == 2 { *v } else { v - at(threshold, k) })),
                Op::Gate { call, .. } => (0..nd.ins.len()).filter(|_| !*call).for_each(|k| push(u(k)[0])),
                Op::Kernel(k) => k.crossings(&In { y: &self.y, ty: &self.ty, ins: &nd.ins }, &x[nd.x.clone()], &mut push),
                Op::Integrator { reset, lim, .. } => {
                    if reset.is_some() {
                        push(u(1)[0]);
                    }
                    if let Some((lo, hi)) = lim {
                        for (k, j) in nd.x.clone().enumerate() {
                            // Slack keeps a state resting on its limit from counting.
                            for l in [at(lo, k), at(hi, k)] {
                                push(x[j] - l);
                            }
                            push(at(u(0), k));
                        }
                    }
                }
                _ => {}
            }
        }
        o
    }
    /// The next instant at which a source jumps.
    fn next_event(&self, t: f64, tf: f64) -> f64 {
        let mut n = tf;
        let eps = 1e-10 * t.abs().max(1e-3);
        let mut see = |v: f64| {
            if v > t + eps && v < n {
                n = v;
            }
        };
        for nd in &self.nodes {
            match &nd.op {
                Op::Step { time, .. } => time.iter().for_each(|v| see(*v)),
                Op::Ramp { start, .. } => start.iter().for_each(|v| see(*v)),
                Op::Pulse { period, width, delay, .. } => {
                    let k = ((t - delay) / period + 1e-9).floor().max(0.0);
                    for j in [k, k + 1.0] {
                        see(delay + j * period);
                        see(delay + j * period + width);
                    }
                }
                Op::Square { freq, .. } if *freq > 0.0 => see(((2.0 * t * freq + 1e-9).floor() + 1.0) / (2.0 * freq)),
                Op::Sawtooth { freq, .. } if *freq > 0.0 => see(((t * freq + 1e-9).floor() + 1.0) / freq),
                Op::Repeat { t: ts, .. } => {
                    let p = ts[ts.len() - 1];
                    let base = (t / p + 1e-9).floor() * p;
                    ts.iter().for_each(|v| see(base + v));
                    see(base + p);
                }
                Op::Table { t: ts, .. } => {
                    let i = ts.partition_point(|v| *v <= t + eps);
                    if i < ts.len() {
                        see(ts[i]);
                    }
                }
                Op::Transport { delay, .. } if *delay > 0.0 => see(self.t0 + delay),
                Op::Kernel(k) => see(k.event(t)),
                _ => {}
            }
        }
        n
    }

    // ---- running ----

    fn start(&mut self) -> Vec<f64> {
        let mut x = vec![0.0; self.nx];
        self.servers.iter().for_each(|s| s.borrow_mut().reset());
        for i in 0..self.nodes.len() {
            self.reset(i, &mut x);
            self.nodes[i].last = f64::NEG_INFINITY;
            // What shows before a block first runs.
            let y = &mut self.y[i];
            match &self.nodes[i].op {
                Op::Out { first: v, .. } | Op::Merge { first: v, .. } | Op::Constraint(v) | Op::Store(v, _) => y.iter_mut().enumerate().for_each(|(k, o)| *o = if v.len() == 1 || k < v.len() { at(v, k) } else { 0.0 }),
                _ => y.fill(0.0),
            }
            if let Op::Merge { .. } = self.nodes[i].op {
                self.nodes[i].d[0] = f64::NAN;
            }
        }
        self.past.clear();
        x
    }
    /// Records without any steps yet.
    pub(super) fn blank(&self) -> Outcome {
        let mut o = Outcome { ny: self.outs.iter().map(|i| self.y[*i].len()).sum(), nx: self.nx, ..Default::default() };
        o.scopes = self.scopes.iter().map(|s| (s.path.clone(), Trace { ports: s.ins.iter().map(|i| (self.y[*i].len(), self.nodes[*i].held)).collect(), data: vec![] })).collect();
        o.stored = self.stores.iter().map(|(s, n)| Stored { name: s.name.clone(), path: s.path.clone(), format: s.format.clone(), ty: self.ty[*n].clone(), data: vec![], to: s.to.clone() }).collect();
        o.outs = self.outs.iter().zip(&self.names).map(|(i, n)| (n.0.clone(), n.1.clone(), self.ty[*i].clone())).collect();
        o.states = self.nodes.iter().filter(|n| !n.x.is_empty()).map(|n| (n.path.clone(), n.x.len())).collect();
        o.open = self.open.clone();
        o
    }
    /// Run from the start to the stop time. `input` gives the model's inputs over time.
    pub fn run(&mut self, it: &mut Interp, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<Outcome> {
        it.sim.servers = self.servers.clone();
        let r = self.go(it, input);
        it.sim.servers.clear();
        r
    }
    fn go(&mut self, it: &mut Interp, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<Outcome> {
        self.settings(it)?;
        let get = |s: &Sim, n: &str| s.step_setting(n);
        let (t0, tf) = (get(self, "StartTime")?.unwrap_or(0.0), get(self, "StopTime")?.unwrap_or(10.0));
        if !(tf >= t0) || !t0.is_finite() {
            return err_id("Simulink:Config:StopTime", "The stop time must not be before the start time.");
        }
        self.t0 = t0;
        let fixed = self.fixed();
        let solver = self.config["Solver"].clone();
        let span = if tf.is_finite() { tf - t0 } else { 10.0 };
        let rtol = get(self, "RelTol")?.unwrap_or(1e-3);
        let atol = get(self, "AbsTol")?.unwrap_or(rtol * 1e-3);
        self.past.rtol = rtol;
        self.past.atol = atol;
        self.past.most = get(self, "MaxOrder")?.unwrap_or(5.0) as usize;
        self.past.depth = get(self, "ExtrapolationOrder")?.unwrap_or(4.0) as usize;
        let smooth = self.nodes.iter().any(|n| matches!(n.rate, Rate::Continuous) || matches!(&n.op, Op::Kernel(k) if k.held() == Held::Smooth) || matches!(n.op, Op::Sine { .. } | Op::Ramp { .. } | Op::Chirp { .. } | Op::Repeat { .. } | Op::Sawtooth { .. } | Op::Table { .. } | Op::External { .. }) && !matches!(n.rate, Rate::Every(..)));
        let fastest = self.rates.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
        let hmax = match get(self, "MaxStep")? {
            Some(h) => h,
            None if self.nx > 0 || smooth || self.rates.is_empty() => if span > 0.0 { span / 50.0 } else { 1.0 },
            None => f64::INFINITY,
        };
        // A delayed value must have been recorded before it is needed.
        let short = self.nodes.iter().filter_map(|n| if let Op::Transport { delay, .. } = n.op { Some(delay).filter(|d| *d > 0.0) } else { None }).fold(f64::INFINITY, f64::min);
        let hmax = if short < hmax { short.max(hmax * 1e-3) } else { hmax };
        let hfix = match get(self, "FixedStep")? {
            Some(h) => h,
            None if fastest.is_finite() => fastest,
            None => if span > 0.0 { span / 50.0 } else { 1.0 },
        };
        if fixed && span / hfix > 5e7 {
            return err("The fixed step is too small for the length of the simulation.");
        }
        if solver.contains("Discrete") && self.nx > 0 {
            return err_id("Simulink:Engine:DiscSolver", "A discrete solver cannot run a model with continuous states. Choose a solver such as ode45.");
        }
        self.advise(it, &solver, if fixed { hfix } else { span });
        let detect = !fixed && self.config["ZeroCrossControl"] != "off";
        for r in &mut self.rates {
            r.2 = ((t0 - r.1) / r.0 - 1e-9).ceil() as i64;
        }
        self.step = fixed.then_some(hfix);
        let mut o = self.blank();
        let mut x = self.start();
        if let Some(v) = &self.x0 {
            if v.len() != self.nx {
                return err(format!("The model has {} states, but {} initial values are given.", self.nx, v.len()));
            }
            x = v.clone();
        }
        let (mut t, mut h, mut steps, mut count) = (t0, get(self, "InitialStep")?, 0u64, 0u32);
        let mut quiet = !detect;
        let most = super::solver::growth(&solver);
        let mut shown = Watch::new();
        // Signals just before a jump, and the states.
        let mut before: Option<(Vec<Vec<f64>>, Vec<f64>)> = None;
        if !detect && !fixed {
            self.hold(true);
        }
        loop {
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            if let Some((ts, ys, w)) = input {
                self.feed(t, ts, ys, *w);
            }
            let hit: Vec<bool> = self.rates.iter().map(|r| (r.1 + r.2 as f64 * r.0 - t).abs() <= 1e-9 * r.0 + 1e-13 * t.abs()).collect();
            self.major(it, t, &mut x, &hit)?;
            self.settle(it, t, &mut x, &hit)?;
            if let Some((y, x)) = before.take() {
                // A smooth signal that jumps here gets a point just before, so the jump is upright.
                let jump = self.outs.iter().chain(self.scopes.iter().flat_map(|s| &s.ins)).chain(self.stores.iter().map(|s| &s.1)).any(|i| !self.nodes[*i].held && self.y[*i].iter().zip(&y[*i]).any(|(a, b): (&f64, &f64)| (a - b).abs() > 1e-6 * a.abs().max(b.abs()).max(1e-6)));
                let just = t - 8.0 * f64::EPSILON * t.abs().max(1e-3);
                if jump && o.t.last().is_some_and(|q| *q < just) {
                    self.record(just, &y, &x, &mut o);
                }
            }
            self.record(t, &self.y, &x, &mut o);
            self.watch(it, t, &o, &mut shown)?;
            if t >= tf || it.sim.control.stop.load(Ordering::Relaxed) || self.stops.iter().any(|n| self.y[self.nodes[*n].ins[0]].iter().any(|v| *v != 0.0)) {
                // The last step counts too, for checks and blocks that keep records.
                self.commit(it, t, &hit, &x)?;
                break;
            }
            if o.t.len() * (1 + o.ny + o.nx + o.scopes.iter().map(|s| s.1.ports.iter().map(|p| p.0).sum::<usize>()).sum::<usize>()) > 200_000_000 {
                return err("The simulation has produced too much data. Use a larger step or a shorter time.");
            }
            // Reading inputs again would disturb a loop, so derivatives come first.
            let k1 = if self.nx > 0 { self.derivative(it, t, &mut x, true)? } else { vec![] };
            let zc0 = if quiet { vec![] } else { self.crossings(&x) };
            self.commit(it, t, &hit, &x)?;
            for (r, h) in self.rates.iter_mut().zip(&hit) {
                r.2 += *h as i64;
            }
            // How far the step may go.
            let mut end = if fixed { tf } else { self.next_event(t, tf) };
            let event = end;
            for r in &self.rates {
                end = end.min(r.1 + r.2 as f64 * r.0);
            }
            if fixed {
                let grid = t0 + (((t - t0) / hfix + 1e-9).floor() + 1.0) * hfix;
                // A sample time that falls on the grid must not differ from it by rounding.
                end = if (end - grid).abs() < 1e-9 * hfix { grid } else { end.min(grid) };
                if (end - tf).abs() < 1e-9 * hfix {
                    end = tf;
                }
                if self.nx > 0 {
                    self.fixed_step(it, &solver, t, end - t, &mut x, k1)?;
                }
                t = end;
                continue;
            }
            // Joining a sliver onto this step avoids a tiny one next.
            let reach = |h: f64| if t + h * 1.1 >= end { end } else { t + h };
            let (mut tn, mut xn, mut next);
            if self.nx == 0 {
                tn = reach(hmax);
                (xn, next) = (vec![], hmax);
            } else {
                let mut hh = h.unwrap_or_else(|| {
                    let rate = k1.iter().zip(&x).map(|(d, x)| d.abs() / x.abs().max(atol / rtol)).fold(0.0, f64::max) / (0.8 * rtol.powf(0.2));
                    if rate * hmax > 1.0 { 1.0 / rate } else { hmax }
                });
                let mut tries = 0;
                loop {
                    hh = hh.min(hmax);
                    tn = reach(hh);
                    let (v, e, order) = self.variable_step(it, &solver, t, tn - t, &x, &k1)?;
                    let e = e.iter().zip(&v).zip(&x).map(|((e, a), b)| e.abs() / (atol + rtol * a.abs().max(b.abs()))).fold(0.0, |m: f64, v| if v.is_nan() { f64::INFINITY } else { m.max(v) });
                    if e <= 1.0 {
                        let grow = if e > 0.0 { (0.8 * e.powf(-1.0 / order)).min(most) } else { most };
                        next = if tries > 0 { (tn - t) * grow.min(1.0) } else { ((tn - t) * grow).max(hh) };
                        xn = v;
                        break;
                    }
                    tries += 1;
                    hh = (tn - t) * if e.is_finite() { (0.8 * e.powf(-1.0 / order)).clamp(0.1, 0.5) } else { 0.1 };
                    if hh < 1e-14 * t.abs().max(1e-3) || tries > 100 {
                        return err_id("Simulink:Engine:DerivNotFinite", format!("The simulation cannot go past time {} without a smaller step. There may be a singularity in the solution.", crate::format::g(t, 6)));
                    }
                }
            }
            let mut crossing = false;
            if !quiet && !zc0.is_empty() {
                // Look for a jump inside the step, then stop just after it.
                let crossed = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| a * b < 0.0 || (*a == 0.0) != (*b == 0.0) && !a.is_nan() && !b.is_nan());
                self.minor(it, tn, &mut xn)?;
                if crossed(&zc0, &self.crossings(&xn)) {
                    crossing = true;
                    let (mut a, mut b) = (t, tn);
                    let tol = 1e-13 * tn.abs().max(1e-3);
                    while b - a > tol {
                        let m = a + (b - a) / 2.0;
                        if m <= a || m >= b {
                            break;
                        }
                        let mut v = if self.nx > 0 { self.variable_step(it, &solver, t, m - t, &x, &k1)?.0 } else { vec![] };
                        self.minor(it, m, &mut v)?;
                        if crossed(&zc0, &self.crossings(&v)) {
                            (b, xn) = (m, v);
                        } else {
                            a = m;
                        }
                    }
                    // Chattering: crossings crowd together without end.
                    count = if b - t < 1e-6 * hmax.min(span.max(1e-9)) { count + 1 } else { 0 };
                    if count > 500 {
                        quiet = true;
                        self.hold(true);
                        self.warnings.push(format!("More than 500 zero crossings crowd together near time {}; they are ignored from here on.", crate::format::g(b, 6)));
                    }
                    tn = b;
                    next = next.max(1e-9 * hmax.min(1.0));
                }
            }
            if tn == event || crossing {
                self.minor(it, tn, &mut xn)?;
                // The time up to the jump belongs to the old input.
                for (n, y) in self.nodes.iter_mut().zip(&self.y) {
                    if matches!(n.op, Op::RateLimit { .. }) && n.gate.is_none() {
                        (n.d, n.last) = (y.clone(), tn);
                    }
                }
                before = Some((self.y.clone(), xn.clone()));
            }
            // Slopes jump with sampled signals and events; methods that look back start anew.
            if self.nx > 0 {
                if tn == end || crossing { self.past.clear() } else { self.past.accept(t, &x, &k1) }
            }
            h = Some(next);
            (t, x) = (tn, xn);
            steps += 1;
            if steps > 50_000_000 {
                return err("The simulation took too many steps.");
            }
        }
        for i in 0..self.nodes.len() {
            if let Op::Kernel(k) = &mut self.nodes[i].op {
                k.finish(it).map_err(|e| from(&self.nodes[i].path, e))?;
            }
        }
        o.displays = self.displays.iter().map(|(p, n)| (p.clone(), self.y[self.nodes[*n].ins[0]].clone())).collect();
        Ok(o)
    }
    /// Show progress to whoever watches, and wait while the simulation is paused.
    pub(super) fn watch(&mut self, it: &mut Interp, t: f64, o: &Outcome, w: &mut Watch) -> R<()> {
        let c = it.sim.control.clone();
        let halt = it.sim.halt.take();
        if !c.live.load(Ordering::Relaxed) {
            return Ok(());
        }
        if let Some(h) = halt {
            *c.halted.lock().unwrap() = h;
            c.pause.store(true, Ordering::Relaxed);
        }
        c.time.store(t.to_bits(), Ordering::Relaxed);
        let held = c.pause.load(Ordering::Relaxed);
        let now = Instant::now();
        if now >= w.next || held || !c.wanted.lock().unwrap().is_empty() {
            let mut v = c.values.lock().unwrap();
            for (p, n) in &self.displays {
                v.0.insert(p.clone(), self.y[self.nodes[*n].ins[0]].clone());
            }
            for nd in &self.nodes {
                if let Op::Kernel(k) = &nd.op {
                    if let Some(a) = k.active() {
                        v.1.insert(nd.path.clone(), a);
                    }
                }
            }
            drop(v);
            commands::refresh(it, &self.model, o)?;
            // Drawing must not take more than a small part of the time.
            w.next = now + Duration::from_millis(100).max(now.elapsed() * 8);
        }
        while c.pause.load(Ordering::Relaxed) && !c.stop.load(Ordering::Relaxed) {
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            if !c.wanted.lock().unwrap().is_empty() {
                commands::refresh(it, &self.model, o)?;
            }
            if c.steps.load(Ordering::Relaxed) > 0 {
                c.steps.fetch_sub(1, Ordering::Relaxed);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if held {
            c.halted.lock().unwrap().clear();
        }
        Ok(())
    }
    pub(super) fn feed(&mut self, t: f64, ts: &[f64], ys: &[f64], w: usize) {
        let col = |k: usize| -> Vec<f64> { (0..ts.len()).map(|i| ys[i * w + k]).collect() };
        let mut k = 0;
        for e in &mut self.external {
            for v in e.iter_mut() {
                if k < w {
                    *v = if ts.len() < 2 { ys[k] } else { interp1(ts, &col(k), t, false) };
                }
                k += 1;
            }
        }
    }
    pub(super) fn record(&self, t: f64, y: &[Vec<f64>], x: &[f64], o: &mut Outcome) {
        o.t.push(t);
        self.outs.iter().for_each(|i| o.y.extend(&y[*i]));
        o.x.extend(x);
        for (s, q) in self.scopes.iter().zip(&mut o.scopes) {
            s.ins.iter().for_each(|i| q.1.data.extend(&y[*i]));
        }
        for (s, q) in self.stores.iter().zip(&mut o.stored) {
            q.data.extend(&y[s.1]);
        }
    }
    /// Derivatives of the states, then the outputs, at the given states and inputs.
    fn point(&mut self, it: &mut Interp, x: &[f64], u: &[f64]) -> R<Vec<f64>> {
        let hit = vec![true; self.rates.len()];
        for (e, u) in self.external.iter_mut().flat_map(|e| e.iter_mut()).zip(u) {
            *e = *u;
        }
        let mut x = x.to_vec();
        self.major(it, 0.0, &mut x, &hit)?;
        let mut r = self.derivative(it, 0.0, &mut x, true)?;
        self.outs.iter().for_each(|i| r.extend(&self.y[*i]));
        Ok(r)
    }
    /// The point of rest nearest to the given states, inputs and outputs. `fixed` lists the
    /// numbers of those that must keep their value. Returns states, inputs, outputs, derivatives.
    pub fn trim(&mut self, it: &mut Interp, near: [Vec<f64>; 3], fixed: [Vec<f64>; 3]) -> R<Vec<Vec<f64>>> {
        self.settings(it)?;
        let start = self.start();
        let nu: usize = self.external.iter().map(|e| e.len()).sum();
        let (nx, ny) = (self.nx, self.outs.iter().map(|i| self.y[*i].len()).sum::<usize>());
        let [x0, u0, y0] = near;
        let mut x = if x0.is_empty() { start } else { x0 };
        let mut u = if u0.is_empty() { vec![0.0; nu] } else { u0 };
        let y0 = if y0.is_empty() { vec![0.0; ny] } else { y0 };
        if (x.len(), u.len(), y0.len()) != (nx, nu, ny) {
            return err(format!("The model has {nx} states, {nu} inputs and {ny} outputs."));
        }
        let index = |v: &[f64], n: usize| -> R<Vec<usize>> { v.iter().map(|i| if *i >= 1.0 && *i <= n as f64 && i.fract() == 0.0 { Ok(*i as usize - 1) } else { err("An index of a fixed value is out of range.") }).collect() };
        let (ix, iu, iy) = (index(&fixed[0], nx)?, index(&fixed[1], nu)?, index(&fixed[2], ny)?);
        // Values that stay are taken out of the unknowns.
        let free: Vec<usize> = (0..nx + nu).filter(|k| if *k < nx { !ix.contains(k) } else { !iu.contains(&(k - nx)) }).collect();
        for round in 0..100 {
            let f = self.point(it, &x, &u)?;
            let mut r: Vec<f64> = f[..nx].to_vec();
            r.extend(iy.iter().map(|k| f[nx + k] - y0[*k]));
            let size = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if size < 1e-10 {
                return Ok(vec![x, u, f[nx..].to_vec(), f[..nx].to_vec()]);
            }
            if !size.is_finite() || round == 99 {
                break;
            }
            let [a, b, c, d] = self.linearize(it, Some(x.clone()), Some(u.clone()))?;
            let mut j = Tensor::zeros(&[r.len(), free.len()]);
            for (q, k) in free.iter().enumerate() {
                for p in 0..r.len() {
                    let (row, m) = if p < nx { (p, if *k < nx { &a } else { &b }) } else { (iy[p - nx], if *k < nx { &c } else { &d }) };
                    j.re[p + q * r.len()] = m.at(row, if *k < nx { *k } else { *k - nx });
                }
            }
            // The shortest step that solves the linear problem.
            let inv = it.call("pinv", vec![j.into()], 1)?;
            let step = it.call("mtimes", vec![inv[0].clone(), Tensor::col(r).into()], 1)?;
            for (v, k) in step[0].tensor()?.re.iter().zip(&free) {
                if *k < nx { x[*k] -= v } else { u[*k - nx] -= v }
            }
        }
        err_id("Simulink:Commands:TrimFailed", "No point of rest was found near the given values.")
    }
    /// State-space matrices for small changes around a point.
    pub fn linearize(&mut self, it: &mut Interp, x0: Option<Vec<f64>>, u0: Option<Vec<f64>>) -> R<[Tensor; 4]> {
        self.settings(it)?;
        let mut start = self.start();
        if let Some(v) = x0.filter(|v| !v.is_empty()) {
            if v.len() != self.nx {
                return err(format!("The model has {} states.", self.nx));
            }
            start = v;
        }
        let nu: usize = self.external.iter().map(|e| e.len()).sum();
        let u0 = u0.filter(|v| !v.is_empty()).unwrap_or(vec![0.0; nu]);
        if u0.len() != nu {
            return err(format!("The model has {nu} inputs."));
        }
        let base = self.point(it, &start, &u0)?;
        let (nx, ny) = (self.nx, base.len() - self.nx);
        let mut m = [Tensor::zeros(&[nx, nx]), Tensor::zeros(&[nx, nu]), Tensor::zeros(&[ny, nx]), Tensor::zeros(&[ny, nu])];
        for c in 0..nx + nu {
            let mut both = [vec![], vec![]];
            let v = if c < nx { start[c] } else { u0[c - nx] };
            let h = 1e-5 * v.abs().max(1.0);
            for (k, s) in [h, -h].into_iter().enumerate() {
                let (mut x, mut u) = (start.clone(), u0.clone());
                if c < nx { x[c] += s } else { u[c - nx] += s }
                both[k] = self.point(it, &x, &u)?;
            }
            for r in 0..nx + ny {
                // Rounding hides the noise of taking differences.
                let g = (both[0][r] - both[1][r]) / (2.0 * h);
                let g = if (g - g.round()).abs() < 1e-9 { g.round() } else { g };
                let (row, k) = if r < nx { (r, 0) } else { (r - nx, 2) };
                let (col, k) = if c < nx { (c, k) } else { (c - nx, k + 1) };
                let rows = m[k].dims[0];
                m[k].re[row + col * rows] = g;
            }
        }
        Ok(m)
    }
}

/// The classic multiplicative generator with modulus 2^31 - 1.
pub(super) struct Lehmer(pub f64);
impl Lehmer {
    pub fn next(&mut self) -> f64 {
        let s = if self.0 < 1.0 { 1_144_108_930.0 } else { self.0 % 2_147_483_647.0 };
        self.0 = (s * 16807.0) % 2_147_483_647.0;
        self.0 / 2_147_483_647.0
    }
    pub fn normal(&mut self) -> f64 {
        let (a, b) = (self.next(), self.next());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}
/// Strongly connected parts of `set`, dependencies first. Outputs of `cut` are known.
fn components(set: &[usize], deps: &[Vec<usize>], cut: &[usize]) -> Vec<Vec<usize>> {
    let n = deps.len();
    let mut member = vec![false; n];
    set.iter().for_each(|i| member[*i] = true);
    let (mut index, mut low, mut on) = (vec![0usize; n], vec![0usize; n], vec![false; n]);
    let (mut stack, mut out, mut next) = (vec![], vec![], 1);
    for s in set {
        if index[*s] != 0 {
            continue;
        }
        // An explicit stack: long chains of blocks must not overflow the real one.
        let mut work = vec![(*s, 0usize)];
        while let Some((v, k)) = work.pop() {
            if k == 0 {
                index[v] = next;
                low[v] = next;
                next += 1;
                stack.push(v);
                on[v] = true;
            }
            let mut deeper = false;
            for (j, w) in deps[v].iter().enumerate().skip(k) {
                if !member[*w] || cut.contains(w) {
                    continue;
                }
                if index[*w] == 0 {
                    work.push((v, j + 1));
                    work.push((*w, 0));
                    deeper = true;
                    break;
                }
                if on[*w] {
                    low[v] = low[v].min(low[*w]);
                }
            }
            if deeper {
                continue;
            }
            if low[v] == index[v] {
                let at = stack.iter().rposition(|x| *x == v).unwrap();
                let c = stack.split_off(at);
                c.iter().for_each(|x| on[*x] = false);
                out.push(c);
            }
            if let Some((p, _)) = work.last() {
                low[*p] = low[*p].min(low[v]);
            }
        }
    }
    out
}
