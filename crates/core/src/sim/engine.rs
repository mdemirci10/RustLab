//! Runs a model. Subsystems are flattened into nodes with one output vector each,
//! sorted by dependence, then stepped with fixed or error-controlled solvers.
//!
//! At each major step every node is evaluated, signals are recorded and discrete
//! states advance. Between major steps only continuous signals are re-evaluated;
//! anything that jumps keeps its value, and zero-crossing search ends the step there.
use super::*;
use crate::interp::Interp;
use crate::linalg as la;
use crate::value::*;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::Ordering;

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Rising,
    Falling,
    Either,
    Level,
}
impl Edge {
    fn hit(self, a: f64, b: f64) -> bool {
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
#[derive(Clone, Copy, PartialEq)]
enum Rel {
    Eq,
    Ne,
    Lt,
    Le,
    Ge,
    Gt,
}
impl Rel {
    fn new(s: &str) -> R<Rel> {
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
    fn test(self, a: f64, b: f64) -> bool {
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
struct Lin {
    a: Tensor,
    b: Tensor,
    c: Tensor,
    d: Tensor,
    x0: Vec<f64>,
}
enum Op {
    Constant(Vec<f64>),
    Step { time: Vec<f64>, before: Vec<f64>, after: Vec<f64> },
    Ramp { slope: Vec<f64>, start: Vec<f64>, y0: Vec<f64> },
    Sine { amp: Vec<f64>, bias: Vec<f64>, freq: Vec<f64>, phase: Vec<f64> },
    Pulse { amp: Vec<f64>, period: f64, width: f64, delay: f64 },
    Square { amp: f64, freq: f64 },
    Sawtooth { amp: f64, freq: f64 },
    Repeat { t: Vec<f64>, y: Vec<f64> },
    Chirp { f1: f64, t: f64, f2: f64 },
    Clock,
    Random { a: Vec<f64>, b: Vec<f64>, normal: bool, seed: u32 },
    Table { t: Vec<f64>, y: Vec<f64>, width: usize, after: u8 },
    /// Input of the whole model.
    External { port: usize },
    /// Passes its input on.
    Wire,
    Out { reset: Option<Vec<f64>> },
    Slice { part: usize, of: usize },
    Integrator { x0: Vec<f64>, reset: Option<Edge>, ic: bool, lim: Option<(Vec<f64>, Vec<f64>)>, state: Option<usize> },
    StatePort(usize),
    Derivative,
    Linear(Lin),
    Pid { p: f64, i: f64, d: f64, n: f64, x0: f64, lim: Option<(f64, f64)>, clamp: bool },
    Transport { delay: f64, y0: f64 },
    Delay { n: usize, x0: Vec<f64> },
    Memory { x0: Vec<f64> },
    Hold,
    DiscreteLinear(Lin),
    Accumulate { k: f64, method: u8, x0: Vec<f64>, lim: Option<(Vec<f64>, Vec<f64>)> },
    Difference { k: f64 },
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
    Total,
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
    Lookup2 { r: Vec<f64>, c: Vec<f64>, z: Vec<f64>, clip: bool },
    Mux,
    Switch { criterion: u8, threshold: Vec<f64> },
    Choose,
    Select(Vec<usize>),
    Call { f: Value, outs: usize, widths: Vec<usize> },
    /// Whether an enabled or triggered subsystem runs.
    Gate { enable: bool, trigger: Option<Edge>, reset: bool },
    Sink,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rate {
    Continuous,
    /// Sample time and offset.
    Every(f64, f64),
    Inherit,
}
struct Node {
    op: Op,
    path: String,
    ins: Vec<usize>,
    gate: Option<usize>,
    rate: Rate,
    /// Continuous states.
    x: Range<usize>,
    /// Discrete memory.
    d: Vec<f64>,
    /// Time of the last major step, for nodes that need it.
    last: f64,
    /// Output cannot change between major steps.
    held: bool,
}

enum Item {
    Node(usize),
    /// An algebraic loop: nodes in order, and those whose outputs are guessed.
    Loop { order: Vec<usize>, tears: Vec<usize> },
}

struct ScopeAt {
    path: String,
    ins: Vec<usize>,
}
pub struct Stored {
    pub name: String,
    pub format: String,
    pub width: usize,
    pub data: Vec<f64>,
}
#[derive(Default)]
pub struct Outcome {
    pub t: Vec<f64>,
    /// One row per time.
    pub y: Vec<f64>,
    pub ny: usize,
    pub x: Vec<f64>,
    pub nx: usize,
    pub scopes: Vec<(String, Trace)>,
    pub stored: Vec<Stored>,
    pub displays: Vec<(String, Vec<f64>)>,
    /// Scopes that should open by themselves.
    pub open: Vec<String>,
}

pub struct Sim {
    nodes: Vec<Node>,
    order: Vec<Item>,
    y: Vec<Vec<f64>>,
    nx: usize,
    rates: Vec<(f64, f64, i64)>,
    scopes: Vec<ScopeAt>,
    stores: Vec<(String, String, usize)>,
    displays: Vec<(String, usize)>,
    stops: Vec<usize>,
    outs: Vec<usize>,
    open: Vec<String>,
    /// Values of the model's own inputs.
    pub external: Vec<Vec<f64>>,
    config: HashMap<String, String>,
    pub warnings: Vec<String>,
    t0: f64,
    free: bool,
}

/// Evaluate text in the base workspace, as block settings are.
pub fn eval_base(it: &mut Interp, src: &str) -> R<Value> {
    let rest = it.frames.split_off(1);
    let r = it.call("eval", vec![src.into()], 1);
    it.frames.truncate(1);
    it.frames.extend(rest);
    r?.into_iter().next().ok_or_else(|| MError::new("", "The expression has no value."))
}
fn poly(roots: &Tensor) -> Vec<f64> {
    let (mut re, mut im) = (vec![1.0], vec![0.0]);
    for k in 0..roots.re.len() {
        let (a, b) = (roots.re[k], roots.imag(k));
        re.push(0.0);
        im.push(0.0);
        for i in (1..re.len()).rev() {
            let (p, q) = (re[i - 1], im[i - 1]);
            re[i] -= a * p - b * q;
            im[i] -= a * q + b * p;
        }
    }
    re
}
/// Controllable canonical form of num/den.
fn realize(num: &[f64], den: &[f64], at: &str) -> R<Lin> {
    let den: Vec<f64> = den.iter().copied().skip_while(|x| *x == 0.0).collect();
    let num: Vec<f64> = num.iter().copied().skip_while(|x| *x == 0.0).collect();
    if den.is_empty() {
        return err(format!("Error in '{at}': the denominator must not be zero."));
    }
    if num.len() > den.len() {
        return err(format!("Error in '{at}': the order of the numerator must not exceed the order of the denominator."));
    }
    let n = den.len() - 1;
    let a0 = den[0];
    let mut b = vec![0.0; den.len() - num.len()];
    b.extend(num.iter().map(|x| x / a0));
    let d = b[0];
    let (mut a, mut c) = (Tensor::zeros(&[n, n]), Tensor::zeros(&[1, n]));
    for j in 0..n {
        a.re[j * n] = -den[j + 1] / a0;
        if j + 1 < n {
            a.re[j * n + j + 1] = 1.0;
        }
        c.re[j] = b[j + 1] - d * den[j + 1] / a0;
    }
    let mut bm = Tensor::zeros(&[n, 1]);
    if n > 0 {
        bm.re[0] = 1.0;
    }
    Ok(Lin { a, b: bm, c, d: Tensor::new(vec![1, 1], vec![d]), x0: vec![0.0; n] })
}

/// Reads one block's settings.
struct Args<'a> {
    it: &'a mut Interp,
    b: &'a Block,
    path: &'a str,
}
impl Args<'_> {
    fn value(&mut self, n: &str) -> R<Value> {
        let s = self.b.get(n).to_string();
        eval_base(self.it, &s).map_err(|e| if e.id == "RustLab:interrupt" { e } else { MError::new("Simulink:Parameters:InvParamSetting", format!("Error evaluating parameter '{n}' in '{}': {}", self.path, e.msg)) })
    }
    fn tensor(&mut self, n: &str) -> R<Tensor> {
        let v = self.value(n)?;
        let t = v.tensor().map_err(|_| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting in '{}' for parameter '{n}': it must be numeric.", self.path)))?;
        Ok((**t).clone())
    }
    fn vec(&mut self, n: &str) -> R<Vec<f64>> {
        let t = self.tensor(n)?;
        if t.re.is_empty() || t.im.is_some() {
            return err_id("Simulink:Parameters:InvParamSetting", format!("Invalid setting in '{}' for parameter '{n}'.", self.path));
        }
        Ok(t.re)
    }
    fn num(&mut self, n: &str) -> R<f64> {
        let v = self.vec(n)?;
        if v.len() != 1 || v[0].is_nan() {
            return err_id("Simulink:Parameters:InvParamSetting", format!("Invalid setting in '{}' for parameter '{n}': it must be a scalar.", self.path));
        }
        Ok(v[0])
    }
    fn limits(&mut self) -> R<Option<(Vec<f64>, Vec<f64>)>> {
        Ok(if self.b.on("LimitOutput") { Some((self.vec("LowerSaturationLimit")?, self.vec("UpperSaturationLimit")?)) } else { None })
    }
    fn fail<T>(&self, m: &str) -> R<T> {
        err(format!("Error in '{}': {m}", self.path))
    }
    fn linear(&mut self) -> R<Lin> {
        let (a, b, c, d) = (self.tensor("A")?, self.tensor("B")?, self.tensor("C")?, self.tensor("D")?);
        let n = a.rows();
        let (nu, ny) = (if n > 0 { b.cols() } else { d.cols() }, if n > 0 { c.rows() } else { d.rows() });
        // A scalar zero stands for a matrix of any size.
        let d = if d.re == [0.0] { Tensor::zeros(&[ny, nu]) } else { d };
        if a.cols() != n || b.rows() != n || c.cols() != n || d.rows() != ny || d.cols() != nu {
            return self.fail("the sizes of A, B, C and D do not match.");
        }
        let x0 = self.vec("InitialCondition")?;
        Ok(Lin { a, b, c, d, x0: self.fit(x0, n)? })
    }
    fn fit(&self, v: Vec<f64>, n: usize) -> R<Vec<f64>> {
        match v.len() {
            1 => Ok(vec![v[0]; n]),
            k if k == n => Ok(v),
            _ => self.fail("the number of initial conditions does not match the number of states."),
        }
    }
}

/// One flattened diagram: what lies behind each port.
#[derive(Default)]
struct Ends {
    outs: HashMap<(u32, usize), usize>,
    ins: HashMap<(u32, usize), Vec<(usize, usize)>>,
}
struct Builder<'a> {
    it: &'a mut Interp,
    s: Sim,
    /// Tag, diagram and node of Goto blocks; the same for From blocks.
    gotos: Vec<(String, String, bool, usize)>,
    froms: Vec<(String, String, usize)>,
}
const OPEN_INPUT: usize = usize::MAX;

impl Builder<'_> {
    fn node(&mut self, op: Op, path: &str, ins: usize, gate: Option<usize>, rate: Rate) -> usize {
        self.s.nodes.push(Node { op, path: path.into(), ins: vec![OPEN_INPUT; ins], gate, rate, x: 0..0, d: vec![], last: 0.0, held: false });
        self.s.nodes.len() - 1
    }
    fn system(&mut self, sys: &System, path: &str, gate: Option<usize>, top: bool) -> R<Ends> {
        let mut e = Ends::default();
        for (id, b) in &sys.blocks {
            let at = format!("{path}/{}", plain_name(&b.name).replace('/', "//"));
            self.block(*id, b, &at, path, gate, top, &mut e)?;
        }
        for l in &sys.lines {
            let Some(&from) = e.outs.get(&l.from) else { continue };
            for (n, k) in e.ins.get(&l.to).into_iter().flatten() {
                self.s.nodes[*n].ins[*k] = from;
            }
        }
        Ok(e)
    }
    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, id: u32, b: &Block, path: &str, parent: &str, gate: Option<usize>, top: bool, e: &mut Ends) -> R<()> {
        let (ni, no) = b.ports();
        let k = b.kind.as_str();
        let map1 = |o: &str| -> Option<fn(f64) -> f64> {
            Some(match o {
                "exp" => f64::exp,
                "log" => f64::ln,
                "10^u" => |x| 10f64.powf(x),
                "log10" => f64::log10,
                "square" => |x| x * x,
                "reciprocal" => |x| 1.0 / x,
                "sin" => f64::sin,
                "cos" => f64::cos,
                "tan" => f64::tan,
                "asin" => f64::asin,
                "acos" => f64::acos,
                "atan" => f64::atan,
                "sinh" => f64::sinh,
                "cosh" => f64::cosh,
                "tanh" => f64::tanh,
                "floor" => f64::floor,
                "ceil" => f64::ceil,
                "round" => f64::round,
                "fix" => f64::trunc,
                _ => return None,
            })
        };
        if k == "SubSystem" {
            let Some(sub) = &b.sub else { return Ok(()) };
            let first = |k: &str| sub.blocks.values().find(|b| b.kind == k);
            let (en, tr) = (first("EnablePort"), first("TriggerPort"));
            let mut inner = gate;
            if en.is_some() || tr.is_some() {
                let trigger = tr.map(|t| match t.get("TriggerType") {
                    "falling" => Edge::Falling,
                    "either" => Edge::Either,
                    _ => Edge::Rising,
                });
                let op = Op::Gate { enable: en.is_some(), trigger, reset: en.is_some_and(|e| e.get("StatesWhenEnabling") == "reset") };
                let g = self.node(op, path, b.controls().len(), gate, Rate::Inherit);
                for i in 0..b.controls().len() {
                    e.ins.insert((id, ni + i), vec![(g, i)]);
                }
                inner = Some(g);
            }
            let x = self.system(sub, path, inner, false)?;
            for (i, p) in sub.numbered("Inport").into_iter().enumerate() {
                e.ins.insert((id, i), vec![(x.outs[&(p, 0)], 0)]);
            }
            for (i, p) in sub.numbered("Outport").into_iter().enumerate() {
                e.outs.insert((id, i), x.ins[&(p, 0)][0].0);
            }
            return Ok(());
        }
        let mut a = Args { it: self.it, b, path };
        let mut rate = Rate::Inherit;
        let op = match k {
            "EnablePort" | "TriggerPort" => return Ok(()),
            "Constant" => Op::Constant(a.vec("Value")?),
            "Ground" => Op::Constant(vec![0.0]),
            "Step" => Op::Step { time: a.vec("Time")?, before: a.vec("Before")?, after: a.vec("After")? },
            "Ramp" => Op::Ramp { slope: a.vec("slope")?, start: a.vec("start")?, y0: a.vec("InitialOutput")? },
            "Sin" => {
                let ts = a.num("SampleTime")?;
                rate = if ts > 0.0 { Rate::Every(ts, 0.0) } else { Rate::Continuous };
                Op::Sine { amp: a.vec("Amplitude")?, bias: a.vec("Bias")?, freq: a.vec("Frequency")?, phase: a.vec("Phase")? }
            }
            "DiscretePulseGenerator" => {
                let (period, w) = (a.num("Period")?, a.num("PulseWidth")?);
                if !(period > 0.0 && period.is_finite() && (0.0..=100.0).contains(&w)) {
                    return a.fail("the period must be positive and the pulse width between 0 and 100.");
                }
                Op::Pulse { amp: a.vec("Amplitude")?, period, width: period * w / 100.0, delay: a.num("PhaseDelay")? }
            }
            "SignalGenerator" => {
                let (amp, f) = (a.num("Amplitude")?, a.num("Frequency")?);
                let freq = if b.get("Units") == "rad/sec" { f / std::f64::consts::TAU } else { f };
                match b.get("WaveForm") {
                    "square" => Op::Square { amp, freq },
                    "sawtooth" => Op::Sawtooth { amp, freq },
                    "random" => {
                        rate = Rate::Every(0.1, 0.0);
                        Op::Random { a: vec![-amp], b: vec![amp], normal: false, seed: 0 }
                    }
                    _ => Op::Sine { amp: vec![amp], bias: vec![0.0], freq: vec![freq * std::f64::consts::TAU], phase: vec![0.0] },
                }
            }
            "RepeatingSequence" => {
                let (t, y) = (a.vec("rep_seq_t")?, a.vec("rep_seq_y")?);
                if t.len() != y.len() || t.len() < 2 || t[0] != 0.0 || t.windows(2).any(|w| !(w[1] > w[0])) {
                    return a.fail("the time values must start at 0, increase, and match the output values.");
                }
                Op::Repeat { t, y }
            }
            "ChirpSignal" => Op::Chirp { f1: a.num("f1")?, t: a.num("T")?, f2: a.num("f2")? },
            "Clock" => {
                rate = Rate::Continuous;
                Op::Clock
            }
            "DigitalClock" => Op::Clock,
            "RandomNumber" => {
                let v = a.vec("Variance")?;
                if v.iter().any(|x| *x < 0.0) {
                    return a.fail("the variance must not be negative.");
                }
                Op::Random { a: a.vec("Mean")?, b: v.iter().map(|x| x.sqrt()).collect(), normal: true, seed: a.num("Seed")? as u32 }
            }
            "UniformRandomNumber" => Op::Random { a: a.vec("Minimum")?, b: a.vec("Maximum")?, normal: false, seed: a.num("Seed")? as u32 },
            "FromWorkspace" => {
                let v = a.value("VariableName")?;
                let after = match b.get("OutputAfterFinalValue") {
                    "Holding final value" => 1,
                    "Setting to zero" => 2,
                    _ => 0,
                };
                let Some((t, y, width)) = time_table(&v) else { return a.fail("the data must be [time, values] with increasing times, or a structure with Time and Data.") };
                Op::Table { t, y, width, after }
            }
            "Inport" if top => Op::External { port: self.s.external.len() },
            "Inport" | "From" | "Goto" => Op::Wire,
            "Outport" => {
                let reset = if gate.is_some() && b.get("OutputWhenDisabled") == "reset" { Some(a.vec("InitialOutput")?) } else { None };
                Op::Out { reset }
            }
            "Scope" | "XYGraph" | "Display" | "ToWorkspace" | "Terminator" | "Stop" => Op::Sink,
            "Integrator" => {
                let reset = match b.get("ExternalReset") {
                    "rising" => Some(Edge::Rising),
                    "falling" => Some(Edge::Falling),
                    "either" => Some(Edge::Either),
                    "level" => Some(Edge::Level),
                    _ => None,
                };
                Op::Integrator { x0: a.vec("InitialCondition")?, reset, ic: b.get("InitialConditionSource") == "external", lim: a.limits()?, state: None }
            }
            "Derivative" => Op::Derivative,
            "TransferFcn" => Op::Linear(realize(&a.vec("Numerator")?, &a.vec("Denominator")?, path)?),
            "ZeroPole" => {
                let (z, q, g) = (a.tensor("Zeros")?, a.tensor("Poles")?, a.num("Gain")?);
                let num: Vec<f64> = poly(&z).iter().map(|x| x * g).collect();
                Op::Linear(realize(&num, &poly(&q), path)?)
            }
            "StateSpace" => Op::Linear(a.linear()?),
            "PIDController" => {
                let l = a.limits()?;
                Op::Pid { p: a.num("P")?, i: a.num("I")?, d: a.num("D")?, n: a.num("N")?, x0: a.num("InitialConditionForIntegrator")?, lim: l.map(|l| (l.0[0], l.1[0])), clamp: b.get("AntiWindupMode") == "clamping" }
            }
            "TransportDelay" => {
                let delay = a.num("DelayTime")?;
                if !(delay >= 0.0) {
                    return a.fail("the time delay must not be negative.");
                }
                Op::Transport { delay, y0: a.num("InitialOutput")? }
            }
            "UnitDelay" => Op::Delay { n: 1, x0: a.vec("InitialCondition")? },
            "Delay" => {
                let n = a.num("DelayLength")?;
                if !(0.0..=1e7).contains(&n) || n.fract() != 0.0 {
                    return a.fail("the delay length must be a whole number that is not negative.");
                }
                Op::Delay { n: n as usize, x0: a.vec("InitialCondition")? }
            }
            "Memory" => Op::Memory { x0: a.vec("InitialCondition")? },
            "ZeroOrderHold" => Op::Hold,
            "DiscreteTransferFcn" => Op::DiscreteLinear(realize(&a.vec("Numerator")?, &a.vec("Denominator")?, path)?),
            "DiscreteStateSpace" => Op::DiscreteLinear(a.linear()?),
            "DiscreteIntegrator" => {
                let m = b.get("IntegratorMethod");
                let method = if m.starts_with("Accum") { 3 } else if m.contains("Backward") { 1 } else if m.contains("Trap") { 2 } else { 0 };
                Op::Accumulate { k: a.num("gainval")?, method, x0: a.vec("InitialCondition")?, lim: a.limits()? }
            }
            "DiscreteDerivative" => Op::Difference { k: a.num("gainval")? },
            "Sum" => Op::Sum(b.signs()),
            "Gain" => {
                let m = b.get("Multiplication").starts_with("Matrix");
                let t = a.tensor("Gain")?;
                if t.re.is_empty() || t.im.is_some() {
                    return a.fail("the gain must be a real number, vector or matrix.");
                }
                Op::Gain(t, m)
            }
            "Product" => Op::Product(b.signs()),
            "Abs" => Op::Map(f64::abs),
            "Sqrt" => Op::Map(f64::sqrt),
            "Signum" => Op::Jump(|x| if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x }),
            "Rounding" => Op::Jump(map1(b.get("Operator")).unwrap_or(f64::floor)),
            "Bias" => Op::Bias(a.vec("Bias")?),
            "Math" | "Trigonometry" => match b.get("Operator") {
                "pow" => Op::Map2(f64::powf),
                "hypot" => Op::Map2(f64::hypot),
                "atan2" => Op::Map2(f64::atan2),
                "rem" => Op::Map2(|a, b| if b == 0.0 { f64::NAN } else { a % b }),
                "mod" => Op::Map2(|a, b| if b == 0.0 { a } else { a - (a / b).floor() * b }),
                o => match map1(o) {
                    Some(f) => Op::Map(f),
                    None => return a.fail(&format!("the function '{o}' is not supported.")),
                },
            },
            "MinMax" => Op::MinMax(b.get("Function") == "max"),
            "DotProduct" => Op::Dot,
            "SumOfElements" => Op::Total,
            "RelationalOperator" => Op::Compare(Rel::new(b.get("Operator"))?, None),
            "CompareToConstant" => Op::Compare(Rel::new(b.get("relop"))?, Some(a.vec("const")?)),
            "CompareToZero" => Op::Compare(Rel::new(b.get("relop"))?, Some(vec![0.0])),
            "Logic" => Op::Logic(b.get("Operator").into()),
            "Saturate" => Op::Saturate(a.vec("LowerLimit")?, a.vec("UpperLimit")?),
            "DeadZone" => Op::DeadZone(a.vec("LowerValue")?, a.vec("UpperValue")?),
            "Relay" => {
                let (on, off) = (a.vec("OnSwitchValue")?, a.vec("OffSwitchValue")?);
                if on.iter().zip(&off).any(|(a, b)| a < b) {
                    return a.fail("the switch on point must not be below the switch off point.");
                }
                Op::Relay { on, off, yon: a.vec("OnOutputValue")?, yoff: a.vec("OffOutputValue")? }
            }
            "Quantizer" => Op::Quantizer(a.vec("QuantizationInterval")?),
            "RateLimiter" => Op::RateLimit { up: a.num("RisingSlewLimit")?, down: a.num("FallingSlewLimit")? },
            "Backlash" => Op::Backlash { width: a.num("BacklashWidth")?, y0: a.vec("InitialOutput")? },
            "Coulomb" => Op::Coulomb { offset: a.vec("offset")?, gain: a.vec("gain")? },
            "Lookup_n-D" => {
                let (x, clip) = (a.vec("BreakpointsForDimension1")?, b.get("ExtrapMethod") == "Clip");
                let up = |v: &[f64]| v.len() >= 2 && v.windows(2).all(|w| w[1] > w[0]);
                let t = a.tensor("Table")?;
                if ni == 2 {
                    let c = a.vec("BreakpointsForDimension2")?;
                    if !up(&x) || !up(&c) || t.rows() != x.len() || t.cols() != c.len() {
                        return a.fail("the breakpoints must increase and match the rows and columns of the table.");
                    }
                    Op::Lookup2 { r: x, c, z: t.re, clip }
                } else {
                    if !up(&x) || t.re.len() != x.len() {
                        return a.fail("the breakpoints must increase and match the table.");
                    }
                    Op::Lookup { x, y: t.re, clip }
                }
            }
            "Mux" => Op::Mux,
            "Demux" => Op::Wire,
            "Switch" => {
                let criterion = if b.get("Criteria").contains(">=") { 0 } else if b.get("Criteria").contains('>') { 1 } else { 2 };
                Op::Switch { criterion, threshold: a.vec("Threshold")? }
            }
            "MultiPortSwitch" => Op::Choose,
            "Selector" => {
                let v = a.vec("Indices")?;
                if v.iter().any(|x| *x < 1.0 || x.fract() != 0.0) {
                    return a.fail("an index must be a positive whole number.");
                }
                Op::Select(v.iter().map(|x| *x as usize - 1).collect())
            }
            "Fcn" | "MATLABFcn" => {
                let s = b.get(if k == "Fcn" { "Expr" } else { "MATLABFcn" }).trim().to_string();
                let name = s.chars().all(|c| c.is_alphanumeric() || c == '_') && k == "MATLABFcn" && s != "u";
                let f = eval_base(a.it, &if name { format!("@{s}") } else { format!("@(u) {s}") }).map_err(|e| MError::new(&e.id, format!("Error in '{path}': {}", e.msg)))?;
                Op::Call { f, outs: 1, widths: vec![] }
            }
            "MATLABFunction" => {
                let f = crate::interp::function_from(b.get("Script")).map_err(|e| MError::new(&e.id, format!("Error in '{path}': {}", e.msg)))?;
                Op::Call { f, outs: no, widths: vec![] }
            }
            _ => return err_id("Simulink:Engine:Unsupported", format!("Block '{path}' of type '{k}' is not supported.")),
        };
        if spec(k).is_some_and(|s| s.params.iter().any(|p| p.name == "SampleTime")) && k != "Sin" {
            let v = a.vec("SampleTime")?;
            rate = match v[0] {
                x if x > 0.0 && x.is_finite() => Rate::Every(x, v.get(1).copied().unwrap_or(0.0)),
                x if x == -1.0 => Rate::Inherit,
                _ => return a.fail("the sample time must be positive, or -1 to inherit it."),
            };
        }
        // Linear systems take several inputs as one vector; keep ports as drawn.
        let n = self.node(op, path, ni, gate, rate);
        for i in 0..ni {
            e.ins.insert((id, i), vec![(n, i)]);
        }
        match k {
            "Inport" if top => self.s.external.push(vec![0.0]),
            // The outside connects to this wire.
            "Inport" => self.s.nodes[n].ins = vec![OPEN_INPUT],
            "Outport" if top => {}
            "Goto" => self.gotos.push((b.get("GotoTag").into(), parent.into(), b.get("TagVisibility") == "global", n)),
            "From" => {
                self.s.nodes[n].ins = vec![OPEN_INPUT];
                self.froms.push((b.get("GotoTag").into(), parent.into(), n));
            }
            "Scope" | "XYGraph" => {
                self.s.scopes.push(ScopeAt { path: path.into(), ins: vec![n] });
                if b.on("OpenAtSimulationStart") {
                    self.s.open.push(path.into());
                }
            }
            "Display" => self.s.displays.push((path.into(), n)),
            "ToWorkspace" => self.s.stores.push((b.get("VariableName").into(), b.get("SaveFormat").into(), n)),
            "Stop" => self.s.stops.push(n),
            _ => {}
        }
        if k == "Demux" || k == "MATLABFunction" && no > 1 {
            for i in 0..no {
                let q = self.node(Op::Slice { part: i, of: no }, path, 1, gate, Rate::Inherit);
                self.s.nodes[q].ins[0] = n;
                e.outs.insert((id, i), q);
            }
            return Ok(());
        }
        if k == "Integrator" && no == 2 {
            let q = self.node(Op::StatePort(n), path, 0, gate, Rate::Continuous);
            if let Op::Integrator { state, .. } = &mut self.s.nodes[n].op {
                *state = Some(q);
            }
            e.outs.insert((id, 1), q);
        }
        if no > 0 {
            e.outs.insert((id, 0), n);
        }
        Ok(())
    }
}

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
fn interp1(x: &[f64], y: &[f64], u: f64, clip: bool) -> f64 {
    let u = if clip { u.clamp(x[0], x[x.len() - 1]) } else { u };
    let i = x.partition_point(|v| *v <= u).clamp(1, x.len() - 1);
    let (a, b) = (x[i - 1], x[i]);
    if a == b { y[i] } else { y[i - 1] + (y[i] - y[i - 1]) * (u - a) / (b - a) }
}
#[inline]
fn at(v: &[f64], i: usize) -> f64 {
    if v.len() == 1 { v[0] } else { v[i] }
}
fn mul_add(m: &Tensor, v: &[f64], o: &mut [f64]) {
    let r = m.rows();
    for (j, x) in v.iter().enumerate() {
        for i in 0..r {
            o[i] += m.re[i + j * r] * x;
        }
    }
}
/// Join widths of inputs that act element by element.
fn joint(ws: &[usize], path: &str) -> R<usize> {
    let mut w = 1;
    for x in ws {
        if *x != 1 {
            if w != 1 && w != *x {
                return err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': the inputs have different widths ({w} and {x})."));
            }
            w = *x;
        }
    }
    Ok(w)
}

impl Sim {
    /// Prepare a model for running.
    pub fn new(it: &mut Interp, m: &Model) -> R<Sim> {
        let config: HashMap<String, String> = CONFIG.iter().map(|p| (p.name.to_string(), m.get(p.name).unwrap().to_string())).collect();
        let s = Sim { nodes: vec![], order: vec![], y: vec![], nx: 0, rates: vec![], scopes: vec![], stores: vec![], displays: vec![], stops: vec![], outs: vec![], open: vec![], external: vec![], config, warnings: vec![], t0: 0.0, free: false };
        let mut s = s;
        let solver = s.config["Solver"].clone();
        let instead = match solver.as_str() {
            "ode5" | "ode8" | "ode14x" => Some("ode4"),
            "ode113" => Some("ode45"),
            n if commands::SOLVERS.contains(&n) => None,
            _ => return err_id("Simulink:Commands:SetParamInvArg", format!("Unknown solver '{solver}'. Use one of: {}.", commands::SOLVERS.join(", "))),
        };
        if let Some(n) = instead {
            s.warnings.push(format!("The solver {solver} is not available; {n} is used instead."));
            s.config.insert("Solver".into(), n.into());
        }
        let mut b = Builder { it, s, gotos: vec![], froms: vec![] };
        if m.root.blocks.is_empty() {
            return err_id("Simulink:Engine:EmptyModel", format!("Model '{}' has no blocks.", m.name));
        }
        let e = b.system(&m.root, &m.name, None, true)?;
        // External inputs are numbered by port, not by the order they were added.
        for (k, id) in m.root.numbered("Inport").into_iter().enumerate() {
            if let Op::External { port } = &mut b.s.nodes[e.outs[&(id, 0)]].op {
                *port = k;
            }
        }
        b.s.outs = m.root.numbered("Outport").into_iter().map(|id| e.ins[&(id, 0)][0].0).collect();
        for (tag, sys, n) in &b.froms {
            let g = b.gotos.iter().find(|g| g.0 == *tag && g.1 == *sys).or_else(|| b.gotos.iter().find(|g| g.0 == *tag && g.2));
            match g {
                Some(g) => b.s.nodes[*n].ins[0] = g.3,
                None => return err_id("Simulink:Engine:Goto", format!("No Goto block with the tag '{tag}' is visible from '{}'.", b.s.nodes[*n].path)),
            }
        }
        let Builder { mut s, .. } = b;
        // Sinks with several inputs read them directly.
        for k in 0..s.scopes.len() {
            let n = s.scopes[k].ins[0];
            s.scopes[k].ins = s.nodes[n].ins.clone();
        }
        let mut open = vec![];
        let ground = s.nodes.len();
        for n in &mut s.nodes {
            for i in &mut n.ins {
                if *i == OPEN_INPUT {
                    *i = ground;
                    open.push(n.path.clone());
                }
            }
        }
        for q in &mut s.scopes {
            q.ins.iter_mut().filter(|i| **i == OPEN_INPUT).for_each(|i| *i = ground);
        }
        s.nodes.push(Node { op: Op::Constant(vec![0.0]), path: String::new(), ins: vec![], gate: None, rate: Rate::Inherit, x: 0..0, d: vec![], last: 0.0, held: true });
        open.dedup();
        for o in open {
            s.complain("UnconnectedInputMsg", format!("An input of '{o}' is not connected."))?;
        }
        s.widths(it)?;
        s.sort()?;
        s.sample_times()?;
        Ok(s)
    }
    fn complain(&mut self, setting: &str, m: String) -> R<()> {
        match self.config[setting].as_str() {
            "none" => {}
            "error" => return err(m),
            _ => self.warnings.push(m),
        }
        Ok(())
    }

    // ---- preparation ----

    /// Find the width of each signal, and set up states that depend on it.
    fn widths(&mut self, it: &mut Interp) -> R<()> {
        let n = self.nodes.len();
        let mut w: Vec<Option<usize>> = vec![None; n];
        loop {
            let mut moved = false;
            for i in 0..n {
                if w[i].is_none() {
                    w[i] = self.width(it, i, &w)?;
                    moved |= w[i].is_some();
                }
            }
            if moved {
                continue;
            }
            // Only loops are left: assume a scalar somewhere and check afterwards.
            match (0..n).find(|i| w[*i].is_none()) {
                Some(i) => w[i] = Some(1),
                None => break,
            }
        }
        let w: Vec<usize> = w.into_iter().flatten().collect();
        let known: Vec<Option<usize>> = w.iter().map(|x| Some(*x)).collect();
        for i in 0..n {
            if self.width(it, i, &known)?.is_some_and(|x| x != w[i]) {
                return err_id("Simulink:Engine:Dimensions", format!("Error in '{}': cannot decide the width of the signal. Give the initial condition its full size.", self.nodes[i].path));
            }
        }
        for i in 0..n {
            let inw = self.nodes[i].ins.first().map_or(1, |k| w[*k]);
            let wide = |v: &[f64], k: usize| -> Vec<f64> { (0..k).map(|i| at(v, i)).collect() };
            let nd = &mut self.nodes[i];
            let (mut nx, mut d) = (0, vec![]);
            match &nd.op {
                Op::Integrator { .. } => (nx, d) = (w[i], vec![0.0]),
                Op::Linear(l) => nx = l.a.rows(),
                Op::Pid { .. } => nx = 2 * w[i],
                Op::DiscreteLinear(l) => d = l.x0.clone(),
                Op::Derivative => d = vec![0.0; inw],
                Op::Transport { y0, .. } => d = vec![*y0; 0],
                Op::Delay { n, x0 } => d = (0..n * w[i]).map(|k| if x0.len() == n * w[i] { x0[k] } else { at(x0, k % w[i]) }).collect(),
                Op::Memory { x0 } => d = wide(x0, w[i]),
                Op::Accumulate { x0, .. } => {
                    d = wide(x0, w[i]);
                    d.extend(vec![0.0; w[i]]);
                }
                Op::Difference { .. } | Op::RateLimit { .. } => d = vec![0.0; w[i]],
                Op::Backlash { y0, .. } => d = wide(y0, w[i]),
                Op::Relay { .. } => d = vec![0.0; w[i]],
                Op::Random { seed, .. } => d = vec![*seed as f64],
                Op::Gate { trigger, .. } => d = vec![0.0; 1 + trigger.is_some() as usize],
                _ => {}
            }
            nd.x = self.nx..self.nx + nx;
            nd.d = d;
            self.nx += nx;
        }
        self.y = w.iter().map(|k| vec![0.0; *k]).collect();
        Ok(())
    }
    fn width(&mut self, it: &mut Interp, i: usize, w: &[Option<usize>]) -> R<Option<usize>> {
        let nd = &self.nodes[i];
        let path = nd.path.clone();
        let ins: Vec<Option<usize>> = nd.ins.iter().map(|k| w[*k]).collect();
        let all: Option<Vec<usize>> = ins.iter().copied().collect();
        let join = |extra: &[usize]| -> R<Option<usize>> {
            // One wide operand already settles it.
            let mut v: Vec<usize> = ins.iter().flatten().copied().chain(extra.iter().copied()).collect();
            let j = joint(&v, &path)?;
            v.clear();
            Ok(if all.is_some() || j > 1 { Some(j) } else { None })
        };
        let scalar = |what: &str| -> R<Option<usize>> {
            match ins.first() {
                Some(Some(1)) => Ok(Some(1)),
                Some(Some(k)) => err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': {what} needs a scalar input, but the signal has width {k}.")),
                _ => Ok(None),
            }
        };
        let own = |v: &[&Vec<f64>]| joint(&v.iter().map(|x| x.len()).collect::<Vec<_>>(), &path).map(Some);
        match &nd.op {
            Op::Constant(v) => Ok(Some(v.len())),
            Op::Step { time, before, after } => own(&[time, before, after]),
            Op::Ramp { slope, start, y0 } => own(&[slope, start, y0]),
            Op::Sine { amp, bias, freq, phase } => own(&[amp, bias, freq, phase]),
            Op::Pulse { amp, .. } => Ok(Some(amp.len())),
            Op::Random { a, b, .. } => own(&[a, b]),
            Op::Table { width, .. } => Ok(Some(*width)),
            Op::External { port } => Ok(Some(self.external[*port].len())),
            Op::Square { .. } | Op::Sawtooth { .. } | Op::Repeat { .. } | Op::Chirp { .. } | Op::Clock | Op::Gate { .. } => Ok(Some(1)),
            Op::Sink => Ok(Some(1)),
            Op::Out { reset } => join(&reset.iter().map(|r| r.len()).collect::<Vec<_>>()),
            Op::Integrator { x0, reset, ic, .. } => {
                let mut v: Vec<usize> = vec![x0.len()];
                v.extend(ins[0]);
                if *ic {
                    v.extend(ins[1 + reset.is_some() as usize]);
                }
                let j = joint(&v, &path)?;
                Ok(if ins[0].is_some() || j > 1 { Some(j) } else { None })
            }
            Op::StatePort(n) => Ok(w[*n]),
            Op::Linear(l) | Op::DiscreteLinear(l) => {
                let (nu, ny) = (l.d.cols(), l.d.rows());
                match ins[0] {
                    Some(k) if k != nu => err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': the input has width {k}, but the system needs {nu}.")),
                    _ => Ok(Some(ny)),
                }
            }
            Op::Transport { .. } => scalar("the delay"),
            Op::Lookup2 { .. } | Op::Lookup { .. } => join(&[]),
            Op::Delay { n, x0 } => {
                let j = join(&[])?;
                match j {
                    Some(k) if x0.len() != 1 && x0.len() != k && x0.len() != n * k => err(format!("Error in '{path}': the initial condition does not match the width of the signal.")),
                    None if x0.len() > 1 && *n == 1 => Ok(Some(x0.len())),
                    j => Ok(j),
                }
            }
            Op::Memory { x0 } | Op::Accumulate { x0, .. } | Op::Backlash { y0: x0, .. } | Op::Bias(x0) | Op::Quantizer(x0) => join(&[x0.len()]),
            Op::Saturate(a, b) | Op::DeadZone(a, b) | Op::Coulomb { offset: a, gain: b } => join(&[a.len(), b.len()]),
            Op::Relay { on, off, yon, yoff } => join(&[on.len(), off.len(), yon.len(), yoff.len()]),
            Op::Compare(_, c) => join(&c.iter().map(|c| c.len()).collect::<Vec<_>>()),
            Op::Sum(s) | Op::Product(s) if s.len() == 1 => {
                let sum = matches!(nd.op, Op::Sum(_)) || s[0] == '*';
                Ok(if sum { Some(1) } else { ins[0] })
            }
            Op::Gain(k, true) => {
                if k.is_scalar() {
                    return join(&[]);
                }
                match ins[0] {
                    Some(n) if n != k.cols() => err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': the gain has {} columns, but the input has width {n}.", k.cols())),
                    _ => Ok(Some(k.rows())),
                }
            }
            Op::Gain(k, false) => join(&[k.re.len()]),
            Op::MinMax(_) if ins.len() == 1 => Ok(Some(1)),
            Op::Logic(o) if ins.len() == 1 && o != "NOT" => Ok(Some(1)),
            Op::Dot => {
                if let Some(v) = &all {
                    joint(v, &path)?;
                }
                Ok(Some(1))
            }
            Op::Total => Ok(Some(1)),
            Op::Mux => Ok(all.map(|v| v.iter().sum())),
            Op::Slice { part, of } => {
                if let Op::Call { widths, .. } = &self.nodes[nd.ins[0]].op {
                    return Ok(widths.get(*part).copied());
                }
                match ins[0] {
                    Some(k) if k < *of => err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': a signal of width {k} cannot be split into {of} parts.")),
                    // The first outputs take what does not divide evenly.
                    Some(k) => Ok(Some(k / of + (*part < k % of) as usize)),
                    None => Ok(None),
                }
            }
            Op::Switch { threshold, .. } => {
                let mut v: Vec<usize> = [ins[0], ins[2]].into_iter().flatten().collect();
                if let Some(c) = ins[1] {
                    v.push(c);
                }
                v.push(threshold.len());
                let j = joint(&v, &path)?;
                Ok(if all.is_some() || j > 1 { Some(j) } else { None })
            }
            Op::Choose => {
                if ins[0].is_some_and(|k| k != 1) {
                    return scalar("the control port");
                }
                let v: Vec<usize> = ins[1..].iter().flatten().copied().collect();
                let j = joint(&v, &path)?;
                Ok(if all.is_some() || j > 1 { Some(j) } else { None })
            }
            Op::Select(ix) => match ins[0] {
                Some(k) if ix.iter().any(|i| *i >= k) => err_id("Simulink:Engine:Dimensions", format!("Error in '{path}': an index exceeds the width of the signal, which is {k}.")),
                _ => Ok(Some(ix.len())),
            },
            Op::Call { f, outs, widths } => {
                if !widths.is_empty() {
                    return Ok(Some(widths.iter().sum()));
                }
                let Some(v) = all else { return Ok(None) };
                let (f, outs) = (f.clone(), *outs);
                let args: Vec<Value> = v.iter().map(|k| Tensor::zeros(&[*k, 1]).into()).collect();
                let (_, got) = call(it, &f, args, outs, &path)?;
                if let Op::Call { widths, .. } = &mut self.nodes[i].op {
                    *widths = got.clone();
                }
                Ok(Some(got.iter().sum::<usize>().max(1)))
            }
            _ => join(&[]),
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
            _ => nd.ins.clone(),
        };
        v.extend(nd.gate);
        v
    }
    fn sort(&mut self) -> R<()> {
        let n = self.nodes.len();
        let deps: Vec<Vec<usize>> = (0..n).map(|i| self.through(i)).collect();
        let mut order = vec![];
        for c in components(&(0..n).collect::<Vec<_>>(), &deps, &[]) {
            if c.len() == 1 && !deps[c[0]].contains(&c[0]) {
                order.push(Item::Node(c[0]));
                continue;
            }
            // Guess outputs until the rest can be put in order.
            let mut tears = vec![];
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
            let mut names: Vec<&str> = c.iter().map(|i| self.nodes[*i].path.as_str()).collect();
            names.dedup();
            let m = format!("Found an algebraic loop containing '{}'.", names.join("', '"));
            order.push(Item::Loop { order: sorted, tears });
            self.complain("AlgebraicLoopMsg", m)?;
        }
        self.order = order;
        Ok(())
    }
    fn sample_times(&mut self) -> R<()> {
        let n = self.nodes.len();
        let fixed = self.fixed();
        let sampled = |o: &Op| matches!(o, Op::Delay { .. } | Op::DiscreteLinear(_) | Op::Accumulate { .. } | Op::Difference { .. } | Op::Hold);
        // Signals that follow the solver's own steps, and everything they reach.
        let mut smooth: Vec<bool> = self.nodes.iter().map(|n| match n.rate {
            Rate::Every(..) => false,
            Rate::Continuous => true,
            Rate::Inherit => !n.x.is_empty() || n.ins.is_empty() && !matches!(n.op, Op::Constant(_)),
        }).collect();
        // The fastest sampled input sets the pace of what inherits.
        let mut pace: Vec<Option<(f64, f64)>> = self.nodes.iter().map(|n| if let Rate::Every(a, b) = n.rate { Some((a, b)) } else { None }).collect();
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
                let r = nd.ins.iter().filter_map(|k| pace[*k]).min_by(|a, b| a.0.total_cmp(&b.0));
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
            } else if sampled(&nd.op) && !matches!(nd.op, Op::Hold) && !fixed && nd.gate.is_none_or(|g| !matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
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
            // Nothing sets a rate: count in steps as a discrete model does.
            let h = self.step_setting("FixedStep")?.unwrap_or(0.2);
            for nd in &mut self.nodes {
                if matches!(nd.op, Op::Delay { .. } | Op::DiscreteLinear(_) | Op::Accumulate { .. } | Op::Difference { .. }) {
                    nd.rate = Rate::Every(h, 0.0);
                }
            }
            rates.push((h, 0.0));
        }
        self.rates = rates.into_iter().map(|r| (r.0, r.1, 0)).collect();
        self.hold(false);
        Ok(())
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
                let own = match &nd.op {
                    Op::Compare(..) | Op::Logic(_) | Op::Jump(_) | Op::Relay { .. } | Op::Quantizer(_) if free => nd.ins.iter().all(|k| held[*k]),
                    Op::Constant(_) | Op::Step { .. } | Op::Pulse { .. } | Op::Square { .. } | Op::Hold | Op::Delay { .. } | Op::DiscreteLinear(_) | Op::Accumulate { .. } | Op::Difference { .. } | Op::Random { .. } | Op::Compare(..) | Op::Logic(_) | Op::Jump(_) | Op::Relay { .. } | Op::Quantizer(_) | Op::Gate { .. } | Op::Memory { .. } | Op::Derivative => true,
                    Op::Sine { .. } | Op::Clock => matches!(nd.rate, Rate::Every(..)),
                    Op::External { .. } | Op::Ramp { .. } | Op::Sawtooth { .. } | Op::Repeat { .. } | Op::Chirp { .. } | Op::Table { .. } | Op::Transport { .. } | Op::Integrator { .. } | Op::StatePort(_) | Op::Linear(_) | Op::Pid { .. } | Op::RateLimit { .. } => false,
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
    fn fixed(&self) -> bool {
        matches!(self.config["Solver"].as_str(), "ode1" | "ode2" | "ode3" | "ode4" | "ode5" | "ode8" | "ode14x" | "FixedStepDiscrete")
    }
    fn step_setting(&self, n: &str) -> R<Option<f64>> {
        self.config.get(&format!("={n}")).map_or(Ok(None), |v| v.parse().map(Some).map_err(|_| MError::new("", format!("Invalid setting for '{n}'."))))
    }
    /// Evaluate the numeric settings of the solver.
    fn settings(&mut self, it: &mut Interp) -> R<()> {
        for n in ["StartTime", "StopTime", "FixedStep", "MaxStep", "InitialStep", "RelTol", "AbsTol"] {
            let s = self.config[n].clone();
            if s.trim() == "auto" {
                continue;
            }
            let v = eval_base(it, &s).and_then(|v| v.scalar()).map_err(|e| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': {}", e.msg)))?;
            if v.is_nan() || !n.ends_with("Time") && !(v > 0.0) {
                return err_id("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': it must be positive."));
            }
            self.config.insert(format!("={n}"), v.to_string());
        }
        Ok(())
    }

    // ---- evaluation ----

    fn major(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>, hit: &[bool]) -> R<()> {
        let order = std::mem::take(&mut self.order);
        let r = self.evaluate(it, &order, t, x, Some(hit));
        self.order = order;
        r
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
            }
        }
        Ok(())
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
            let on = self.y[g][0];
            if on == 0.0 {
                if let Op::Out { reset: Some(v) } = &nd.op {
                    let v = v.clone();
                    self.y[i].iter_mut().enumerate().for_each(|(k, o)| *o = at(&v, k));
                }
                if let Op::Gate { .. } = nd.op {
                    self.y[i][0] = 0.0;
                }
                return Ok(());
            }
            // A triggered subsystem runs at one instant.
            if !major && matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. }) {
                return Ok(());
            }
            if on == 2.0 && major {
                self.reset(i, x);
            }
        }
        let nd = &self.nodes[i];
        if let (Some(h), Rate::Every(a, b)) = (hit, nd.rate) {
            // Sampled blocks speak only at their own times.
            let r = self.rates.iter().position(|r| (r.0, r.1) == (a, b));
            if !r.is_some_and(|r| h[r]) {
                return Ok(());
            }
        }
        // A block wired to itself reads its output while writing it.
        let mut o = if self.nodes[i].ins.contains(&i) { self.y[i].clone() } else { std::mem::take(&mut self.y[i]) };
        let r = self.compute(it, i, t, x, major, &mut o);
        self.y[i] = o;
        r
    }
    fn reset(&mut self, i: usize, x: &mut [f64]) {
        let nd = &mut self.nodes[i];
        let r = nd.x.clone();
        match &nd.op {
            Op::Integrator { x0, .. } => r.enumerate().for_each(|(k, j)| x[j] = at(x0, k)),
            Op::Linear(l) => x[r].copy_from_slice(&l.x0),
            Op::Pid { x0, .. } => x[r].iter_mut().enumerate().for_each(|(k, v)| *v = if k % 2 == 0 { *x0 } else { 0.0 }),
            Op::DiscreteLinear(l) => nd.d = l.x0.clone(),
            Op::Delay { x0, .. } | Op::Memory { x0 } => nd.d.iter_mut().enumerate().for_each(|(k, v)| *v = if x0.len() == 1 { x0[0] } else { x0[k % x0.len()] }),
            Op::Accumulate { x0, .. } => {
                let w = nd.d.len() / 2;
                (0..w).for_each(|k| nd.d[k] = at(x0, k));
            }
            _ => {}
        }
    }
    fn compute(&mut self, it: &mut Interp, i: usize, t: f64, x: &mut [f64], major: bool, o: &mut Vec<f64>) -> R<()> {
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
            Op::Constant(v) => o.copy_from_slice(v),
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
                    // Drawn from the committed seed, so evaluating twice agrees.
                    let mut r = Lehmer(nd.d[0]);
                    for k in 0..o.len() {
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
            Op::Slice { part, .. } => {
                // Offsets follow from the widths of the parts before.
                let v = u(0);
                let start = if let Op::Call { widths, .. } = &self.nodes[nd.ins[0]].op {
                    widths[..*part].iter().sum()
                } else {
                    let Op::Slice { part, of } = nd.op else { unreachable!() };
                    part * (v.len() / of) + part.min(v.len() % of)
                };
                let n = o.len();
                o.copy_from_slice(&v[start..start + n]);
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
            Op::Pid { p, d, n, lim, .. } => {
                let e = u(0);
                each!(|k| {
                    let v = p * e[k] + x[xs.start + 2 * k] + n * (d * e[k] - x[xs.start + 2 * k + 1]);
                    lim.map_or(v, |(lo, hi)| v.min(hi).max(lo))
                })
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
            Op::Difference { k: g } => {
                let ts = if let Rate::Every(a, _) = nd.rate { a } else { t - nd.last };
                let v = u(0);
                each!(|k| if ts.is_finite() && ts > 0.0 { g * (v[k] - nd.d[k]) / ts } else { 0.0 })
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
            Op::Total => o[0] = u(0).iter().sum(),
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
            Op::Lookup2 { r, c, z, clip } => each!(|k| {
                let col: Vec<f64> = (0..c.len()).map(|j| interp1(r, &z[j * r.len()..(j + 1) * r.len()], at(u(0), k), *clip)).collect();
                interp1(c, &col, at(u(1), k), *clip)
            }),
            Op::Mux => {
                let mut k = 0;
                for j in 0..nd.ins.len() {
                    o[k..k + u(j).len()].copy_from_slice(u(j));
                    k += u(j).len();
                }
            }
            Op::Switch { criterion, threshold } => each!(|k| {
                // Between major steps the choice stays as it was.
                let c = if major || self.free { at(u(1), k) } else { at(&nd.d, k) };
                let first = match criterion {
                    0 => c >= at(threshold, k),
                    1 => c > at(threshold, k),
                    _ => c != 0.0,
                };
                at(u(if first { 0 } else { 2 }), k)
            }),
            Op::Choose => {
                let n = nd.ins.len() - 1;
                let c = u(0)[0].trunc();
                if !(1.0..=n as f64).contains(&c) {
                    return err(format!("Error in '{}': the control input is {}, but there are {n} data ports.", nd.path, crate::format::g(u(0)[0], 6)));
                }
                let v = u(c as usize);
                each!(|k| at(v, k))
            }
            Op::Select(ix) => each!(|k| u(0)[ix[k]]),
            Op::Call { f, outs, widths } => {
                let args: Vec<Value> = nd.ins.iter().map(|k| if y[*k].len() == 1 { y[*k][0].into() } else { Tensor::col(y[*k].clone()).into() }).collect();
                let (v, w) = call(it, f, args, *outs, &nd.path)?;
                if w != *widths {
                    return err(format!("Error in '{}': the size of an output changed during the simulation.", nd.path));
                }
                if *outs > 0 {
                    o.copy_from_slice(&v);
                }
            }
            Op::Gate { enable, trigger, reset } => {
                if major {
                    let en = !*enable || u(0).iter().any(|v| *v > 0.0);
                    let tr = trigger.is_none_or(|e| nd.last != f64::NEG_INFINITY && e.hit(nd.d[1], u(*enable as usize)[0]));
                    let fresh = *reset && nd.d[0] == 0.0 && nd.last != f64::NEG_INFINITY;
                    o[0] = if !(en && tr) { 0.0 } else if fresh { 2.0 } else { 1.0 };
                }
            }
            Op::Sink => {}
        }
        Ok(())
    }
    /// Remember what the next major step needs.
    fn commit(&mut self, t: f64, hit: &[bool]) {
        for i in 0..self.nodes.len() {
            let on = self.nodes[i].gate.is_none_or(|g| self.y[g][0] != 0.0);
            let y = &self.y;
            let nd = &mut self.nodes[i];
            let u0 = nd.ins.first().map(|k| &y[*k]);
            let sampled = match nd.rate {
                Rate::Every(a, b) => self.rates.iter().position(|r| (r.0, r.1) == (a, b)).is_some_and(|r| hit[r]),
                _ => true,
            };
            match &nd.op {
                Op::Gate { enable, trigger, .. } => {
                    nd.d[0] = (!*enable || y[nd.ins[0]].iter().any(|v| *v > 0.0)) as u8 as f64;
                    if trigger.is_some() {
                        nd.d[1] = y[nd.ins[*enable as usize]][0];
                    }
                }
                _ if !on => continue,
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
                    let mut r = Lehmer(nd.d[0]);
                    (0..y[i].len()).for_each(|_| {
                        if *normal { r.normal() } else { r.next() };
                    });
                    nd.d[0] = r.0;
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
                Op::Difference { .. } => nd.d = u0.unwrap().clone(),
                _ => {}
            }
            nd.last = t;
        }
    }
    fn derivative(&mut self, it: &mut Interp, t: f64, x: &mut Vec<f64>, first: bool) -> R<Vec<f64>> {
        // At the start of a step the major evaluation is still valid.
        if !first {
            self.minor(it, t, x)?;
        }
        let mut dx = vec![0.0; self.nx];
        for nd in &self.nodes {
            if nd.x.is_empty() || nd.gate.is_some_and(|g| self.y[g][0] == 0.0 || matches!(self.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
                continue;
            }
            let (s, u) = (nd.x.start, &self.y[nd.ins[0]]);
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
                Op::Pid { p, i, d, n, lim, clamp, .. } => {
                    for k in 0..nd.x.len() / 2 {
                        let (e, xi, xd) = (u[k], x[s + 2 * k], x[s + 2 * k + 1]);
                        let filter = n * (d * e - xd);
                        let out = p * e + xi + filter;
                        let full = *clamp && lim.is_some_and(|(lo, hi)| out > hi && i * e > 0.0 || out < lo && i * e < 0.0);
                        dx[s + 2 * k] = if full { 0.0 } else { i * e };
                        dx[s + 2 * k + 1] = filter;
                    }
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
            let off = nd.gate.is_some_and(|g| self.y[g][0] == 0.0);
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
                Op::Gate { enable, trigger, .. } => {
                    for k in 0..*enable as usize + trigger.is_some() as usize {
                        push(u(k)[0]);
                    }
                }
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
                _ => {}
            }
        }
        n
    }

    // ---- running ----

    fn start(&mut self) -> Vec<f64> {
        let mut x = vec![0.0; self.nx];
        for i in 0..self.nodes.len() {
            self.reset(i, &mut x);
            self.nodes[i].last = f64::NEG_INFINITY;
        }
        x
    }
    /// Run from the start to the stop time. `input` gives the model's inputs over time.
    pub fn run(&mut self, it: &mut Interp, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<Outcome> {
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
        let smooth = self.nodes.iter().any(|n| matches!(n.rate, Rate::Continuous) || matches!(n.op, Op::Sine { .. } | Op::Ramp { .. } | Op::Chirp { .. } | Op::Repeat { .. } | Op::Sawtooth { .. } | Op::Table { .. } | Op::External { .. }) && !matches!(n.rate, Rate::Every(..)));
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
        let detect = !fixed && self.config["ZeroCrossControl"] != "off";
        for r in &mut self.rates {
            r.2 = ((t0 - r.1) / r.0 - 1e-9).ceil() as i64;
        }
        let mut o = Outcome { ny: self.outs.iter().map(|i| self.y[*i].len()).sum(), nx: self.nx, ..Default::default() };
        o.scopes = self.scopes.iter().map(|s| (s.path.clone(), Trace { ports: s.ins.iter().map(|i| (self.y[*i].len(), self.nodes[*i].held)).collect(), data: vec![] })).collect();
        o.stored = self.stores.iter().map(|s| Stored { name: s.0.clone(), format: s.1.clone(), width: self.y[self.nodes[s.2].ins[0]].len(), data: vec![] }).collect();
        o.open = self.open.clone();
        let mut x = self.start();
        let (mut t, mut h, mut steps, mut count) = (t0, get(self, "InitialStep")?, 0u64, 0u32);
        let mut quiet = !detect;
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
            if let Some((y, x)) = before.take() {
                // A smooth signal that jumps here gets a point just before, so the jump is upright.
                let jump = self.outs.iter().chain(self.scopes.iter().flat_map(|s| &s.ins)).chain(self.stores.iter().map(|s| &self.nodes[s.2].ins[0])).any(|i| !self.nodes[*i].held && self.y[*i].iter().zip(&y[*i]).any(|(a, b): (&f64, &f64)| (a - b).abs() > 1e-6 * a.abs().max(b.abs()).max(1e-6)));
                let just = t - 8.0 * f64::EPSILON * t.abs().max(1e-3);
                if jump && o.t.last().is_some_and(|q| *q < just) {
                    self.record(just, &y, &x, &mut o);
                }
            }
            self.record(t, &self.y, &x, &mut o);
            if t >= tf || self.stops.iter().any(|n| self.y[self.nodes[*n].ins[0]].iter().any(|v| *v != 0.0)) {
                break;
            }
            if o.t.len() * (1 + o.ny + o.nx + o.scopes.iter().map(|s| s.1.ports.iter().map(|p| p.0).sum::<usize>()).sum::<usize>()) > 200_000_000 {
                return err("The simulation has produced too much data. Use a larger step or a shorter time.");
            }
            // Reading inputs again would disturb a loop, so derivatives come first.
            let k1 = if self.nx > 0 { self.derivative(it, t, &mut x, true)? } else { vec![] };
            let zc0 = if quiet { vec![] } else { self.crossings(&x) };
            self.commit(t, &hit);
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
                let grid = t0 + ((t - t0) / hfix + 1e-9).floor() * hfix + hfix;
                end = end.min(grid);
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
                        let grow = if e > 0.0 { (0.8 * e.powf(-1.0 / order)).min(5.0) } else { 5.0 };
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
            h = Some(next);
            (t, x) = (tn, xn);
            steps += 1;
            if steps > 50_000_000 {
                return err("The simulation took too many steps.");
            }
        }
        o.displays = self.displays.iter().map(|(p, n)| (p.clone(), self.y[self.nodes[*n].ins[0]].clone())).collect();
        Ok(o)
    }
    fn feed(&mut self, t: f64, ts: &[f64], ys: &[f64], w: usize) {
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
    fn record(&self, t: f64, y: &[Vec<f64>], x: &[f64], o: &mut Outcome) {
        o.t.push(t);
        self.outs.iter().for_each(|i| o.y.extend(&y[*i]));
        o.x.extend(x);
        for (s, q) in self.scopes.iter().zip(&mut o.scopes) {
            s.ins.iter().for_each(|i| q.1.data.extend(&y[*i]));
        }
        for (s, q) in self.stores.iter().zip(&mut o.stored) {
            q.data.extend(&y[self.nodes[s.2].ins[0]]);
        }
    }
    fn fixed_step(&mut self, it: &mut Interp, solver: &str, t: f64, h: f64, x: &mut Vec<f64>, k1: Vec<f64>) -> R<()> {
        // Stage times, the weights of earlier slopes, and the final weights.
        type Table<'a> = (&'a [f64], &'a [&'a [f64]], &'a [f64]);
        let (c, a, b): Table = match solver {
            "ode1" => (&[], &[], &[1.0]),
            "ode2" => (&[1.0], &[&[1.0]], &[0.5, 0.5]),
            "ode3" => (&[0.5, 0.75], &[&[0.5], &[0.0, 0.75]], &[2.0 / 9.0, 1.0 / 3.0, 4.0 / 9.0]),
            _ => (&[0.5, 0.5, 1.0], &[&[0.5], &[0.0, 0.5], &[0.0, 0.0, 1.0]], &[1.0 / 6.0, 1.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0]),
        };
        let mut k = vec![k1];
        for (c, a) in c.iter().zip(a) {
            let mut v = combine(x, h, a, &k);
            k.push(self.derivative(it, t + c * h, &mut v, false)?);
        }
        *x = combine(x, h, b, &k);
        if x.iter().any(|v| !v.is_finite()) {
            return err_id("Simulink:Engine:DerivNotFinite", format!("A state is no longer finite at time {}. Try a smaller fixed step.", crate::format::g(t + h, 6)));
        }
        Ok(())
    }
    /// One trial step: the new states, the error estimate, and the order of the error.
    fn variable_step(&mut self, it: &mut Interp, solver: &str, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<(Vec<f64>, Vec<f64>, f64)> {
        if matches!(solver, "ode23s" | "ode15s" | "ode23t" | "ode23tb") {
            return self.stiff_step(it, t, h, x, k1);
        }
        let mut k = vec![k1.to_vec()];
        if solver == "ode23" {
            for (c, a) in [(0.5, &[0.5][..]), (0.75, &[0.0, 0.75])] {
                let mut v = combine(x, h, a, &k);
                k.push(self.derivative(it, t + c * h, &mut v, false)?);
            }
            let mut v = combine(x, h, &[2.0 / 9.0, 1.0 / 3.0, 4.0 / 9.0], &k);
            k.push(self.derivative(it, t + h, &mut v, false)?);
            let e = combine(&vec![0.0; x.len()], h, &[-5.0 / 72.0, 1.0 / 12.0, 1.0 / 9.0, -1.0 / 8.0], &k);
            return Ok((v, e, 3.0));
        }
        let stages: [(f64, &[f64]); 5] = [
            (0.2, &[0.2]),
            (0.3, &[3.0 / 40.0, 9.0 / 40.0]),
            (0.8, &[44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0]),
            (8.0 / 9.0, &[19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0]),
            (1.0, &[9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0]),
        ];
        for (c, a) in stages {
            let mut v = combine(x, h, a, &k);
            k.push(self.derivative(it, t + c * h, &mut v, false)?);
        }
        let mut v = combine(x, h, &[35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0], &k);
        k.push(self.derivative(it, t + h, &mut v, false)?);
        let e = combine(&vec![0.0; x.len()], h, &[71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0], &k);
        Ok((v, e, 5.0))
    }
    /// The modified Rosenbrock pair of order 2 and 3, for stiff models.
    fn stiff_step(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], f0: &[f64]) -> R<(Vec<f64>, Vec<f64>, f64)> {
        let n = x.len();
        let d = 1.0 / (2.0 + 2f64.sqrt());
        let e32 = 6.0 + 2f64.sqrt();
        // Slopes at the start are taken again so differences are consistent.
        let base = self.derivative(it, t, &mut x.to_vec(), false)?;
        let mut w = Tensor::zeros(&[n, n]);
        for c in 0..n {
            let q = f64::EPSILON.sqrt() * x[c].abs().max(1e-3);
            let mut v = x.to_vec();
            v[c] += q;
            let g = self.derivative(it, t, &mut v, false)?;
            for r in 0..n {
                w.re[r + c * n] = (r == c) as u8 as f64 - h * d * (g[r] - base[r]) / q;
            }
        }
        let q = (h * 1e-3).min(f64::EPSILON.sqrt() * t.abs().max(1.0));
        let g = self.derivative(it, t + q, &mut x.to_vec(), false)?;
        let ft: Vec<f64> = g.iter().zip(&base).map(|(a, b)| (a - b) / q).collect();
        let solve = |b: Vec<f64>| -> R<Vec<f64>> {
            let r = la::solve(&w, &Tensor::col(b));
            la::WARN.with(|w| w.borrow_mut().take());
            r.map(|t| t.re)
        };
        let k1 = solve((0..n).map(|i| f0[i] + h * d * ft[i]).collect())?;
        let f1 = self.derivative(it, t + h / 2.0, &mut combine(x, h, &[0.5], std::slice::from_ref(&k1)), false)?;
        let k2: Vec<f64> = solve((0..n).map(|i| f1[i] - k1[i]).collect())?.iter().zip(&k1).map(|(a, b)| a + b).collect();
        let mut v = combine(x, h, &[1.0], std::slice::from_ref(&k2));
        let f2 = self.derivative(it, t + h, &mut v, false)?;
        let k3 = solve((0..n).map(|i| f2[i] - e32 * (k2[i] - f1[i]) - 2.0 * (k1[i] - f0[i]) + h * d * ft[i]).collect())?;
        let e = (0..n).map(|i| h / 6.0 * (k1[i] - 2.0 * k2[i] + k3[i])).collect();
        Ok((v, e, 3.0))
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
        let hit = vec![true; self.rates.len()];
        let mut f = |s: &mut Sim, x: &[f64], u: &[f64]| -> R<Vec<f64>> {
            let mut k = 0;
            for e in s.external.iter_mut().flat_map(|e| e.iter_mut()) {
                *e = u[k];
                k += 1;
            }
            let mut x = x.to_vec();
            s.major(it, 0.0, &mut x, &hit)?;
            let mut r = s.derivative(it, 0.0, &mut x, true)?;
            s.outs.iter().for_each(|i| r.extend(&s.y[*i]));
            Ok(r)
        };
        let base = f(self, &start, &u0)?;
        let (nx, ny) = (self.nx, base.len() - self.nx);
        let mut m = [Tensor::zeros(&[nx, nx]), Tensor::zeros(&[nx, nu]), Tensor::zeros(&[ny, nx]), Tensor::zeros(&[ny, nu])];
        for c in 0..nx + nu {
            let mut both = [vec![], vec![]];
            let v = if c < nx { start[c] } else { u0[c - nx] };
            let h = 1e-5 * v.abs().max(1.0);
            for (k, s) in [h, -h].into_iter().enumerate() {
                let (mut x, mut u) = (start.clone(), u0.clone());
                if c < nx { x[c] += s } else { u[c - nx] += s }
                both[k] = f(self, &x, &u)?;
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

fn combine(x: &[f64], h: f64, a: &[f64], k: &[Vec<f64>]) -> Vec<f64> {
    (0..x.len()).map(|i| x[i] + h * a.iter().zip(k).map(|(a, k)| a * k[i]).sum::<f64>()).collect()
}
/// Value of a recorded signal, stored as time and value pairs.
fn delayed(d: &[f64], t: f64, y0: f64) -> f64 {
    let n = d.len() / 2;
    if n == 0 || t < d[0] {
        return y0;
    }
    let (mut a, mut b) = (0, n);
    while a < b {
        let m = (a + b) / 2;
        if d[2 * m] <= t { a = m + 1 } else { b = m }
    }
    if a >= n || n == 1 {
        return d[2 * n - 1];
    }
    let (p, q) = (a - 1, a);
    d[2 * p + 1] + (d[2 * q + 1] - d[2 * p + 1]) * (t - d[2 * p]) / (d[2 * q] - d[2 * p])
}
/// Call a user's function; all outputs joined, and the width of each.
fn call(it: &mut Interp, f: &Value, args: Vec<Value>, outs: usize, path: &str) -> R<(Vec<f64>, Vec<usize>)> {
    let named = |e: MError| if e.id == "RustLab:interrupt" { e } else { MError::new(&e.id, format!("Error in '{path}': {}", e.msg)) };
    let r = it.call_value(f, args, outs).map_err(named)?;
    if r.len() < outs {
        return err(format!("Error in '{path}': the function did not return a value."));
    }
    let (mut v, mut w) = (vec![], vec![]);
    for x in &r[..outs] {
        let t = x.tensor().map_err(named)?;
        if t.im.is_some() || t.re.is_empty() {
            return err(format!("Error in '{path}': the function must return real numbers."));
        }
        v.extend(&t.re);
        w.push(t.re.len());
    }
    Ok((v, w))
}
/// The classic multiplicative generator with modulus 2^31 - 1.
struct Lehmer(f64);
impl Lehmer {
    fn next(&mut self) -> f64 {
        let s = if self.0 < 1.0 { 1_144_108_930.0 } else { self.0 % 2_147_483_647.0 };
        self.0 = (s * 16807.0) % 2_147_483_647.0;
        self.0 / 2_147_483_647.0
    }
    fn normal(&mut self) -> f64 {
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
