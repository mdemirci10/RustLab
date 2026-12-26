//! Finds the physical networks of a model and hands them to the engine.
use super::super::engine::{from, Node, Op, Rate, Sim, Stored, To};
use super::super::kernel::{Ctx, Held, In, Kernel, Ty};
use super::super::make::Args;
use super::super::{plain_name, Block, System};
use super::net::{Fault, Net, Solver};
use super::parts::{circuits, dims, Asm, Found, Point};
use super::units::{name_of, unit, Dims};
use super::{part, Dom, Pin};
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// Physical blocks and lines, gathered from all levels of a model.
#[derive(Default)]
pub struct Collect {
    pins: HashMap<(String, Pin), usize>,
    up: Vec<usize>,
    found: Vec<Found>,
}
fn root(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}
fn bad<T>(id: &str, m: String) -> R<T> {
    err_id(format!("physmod:Network:{id}").as_str(), m)
}

impl Collect {
    fn pin(&mut self, diagram: &str, p: Pin) -> usize {
        let n = self.up.len();
        let k = *self.pins.entry((diagram.to_string(), p)).or_insert(n);
        if k == n {
            self.up.push(n);
        }
        k
    }
    pub fn join(&mut self, a: (&str, Pin), b: (&str, Pin)) {
        let (a, b) = (self.pin(a.0, a.1), self.pin(b.0, b.1));
        let (a, b) = (root(&mut self.up, a), root(&mut self.up, b));
        self.up[a] = b;
    }
    /// Connect the ports of a subsystem with the Connection Port blocks inside.
    pub fn border(&mut self, id: u32, sub: &System, path: &str) {
        let outer = path.rsplit_once('/').map_or("", |p| p.0).to_string();
        for right in [false, true] {
            for (n, p) in sub.sided(right).into_iter().enumerate() {
                if sub.blocks[&p].get("Commented") == "off" {
                    self.join((&outer, (id, right, n)), (path, (p, true, 0)));
                }
            }
        }
    }
    /// The ports of a variant subsystem lead to the ports of the same name of its choice.
    pub fn variant(&mut self, id: u32, sub: &System, chosen: u32, c: &Block, path: &str) {
        self.border(id, sub, path);
        let Some(s) = &c.sub else { return };
        for right in [false, true] {
            for p in sub.sided(right) {
                for r in [false, true] {
                    if let Some(n) = s.sided(r).iter().position(|q| plain_name(&s.blocks[q].name) == plain_name(&sub.blocks[&p].name)) {
                        self.join((path, (p, true, 0)), (path, (chosen, r, n)));
                    }
                }
            }
        }
    }
    /// Take in a block. `node` is what carries its signal in or out.
    pub fn block(&mut self, a: &mut Args, diagram: &str, id: u32, node: Option<usize>) -> R<()> {
        let p = part(&a.b.kind).unwrap();
        let (mut num, mut text, mut units) = (HashMap::new(), HashMap::new(), HashMap::new());
        for q in super::super::spec(p.kind).unwrap().params {
            let s = a.b.get(q.name).trim().to_string();
            if !q.choices.is_empty() || q.name == "Unit" {
                text.insert(q.name.to_string(), s);
                continue;
            }
            if q.name.ends_with("_unit") {
                continue;
            }
            let un = format!("{}_unit", q.name);
            let mut v = a.vec(q.name)?;
            if let Some(own) = super::super::param(p.kind, &un) {
                let set = a.b.get(&un).trim().to_string();
                let (u, own_u) = (unit(&set).map_err(|e| from(a.path, e))?, unit(own.default)?);
                let hz = |s: &str| s.contains("Hz");
                // These work on whatever comes in.
                let free = p.kind.starts_with("PS") && own.default == "1";
                units.insert(q.name.to_string(), u.dims);
                if !free && u.dims != own_u.dims || own_u.dims[2] == -1 && hz(&set) != hz(own.default) {
                    return a.fail(&format!("the unit '{set}' does not fit the parameter '{}', which is measured in '{}'.", q.name, own.default));
                }
                v.iter_mut().for_each(|x| *x = *x * u.factor + u.offset);
            }
            num.insert(q.name.to_string(), v);
        }
        if let Some(u) = text.get("Unit") {
            let u = unit(u).map_err(|e| from(a.path, e))?;
            num.insert("#factor".into(), vec![u.factor]);
            num.insert("#offset".into(), vec![if text["AffineConversion"] == "off" { 0.0 } else { u.offset }]);
        }
        let pins = (0..p.left.len()).map(|k| (id, false, k)).chain((0..p.right.len()).map(|k| (id, true, k))).map(|p| self.pin(diagram, p)).collect();
        self.found.push(Found { path: a.path.into(), part: p, num, text, units, pins, node });
        Ok(())
    }
    /// Build every network once all blocks are known.
    pub fn finish(mut self, s: &mut Sim) -> R<()> {
        for k in 0..self.found.len() {
            for i in 0..self.found[k].pins.len() {
                self.found[k].pins[i] = root(&mut self.up, self.found[k].pins[i]);
            }
        }
        // Blocks that share a point belong together.
        let mut group: Vec<usize> = (0..self.found.len()).collect();
        let mut first: HashMap<usize, usize> = HashMap::new();
        for (k, f) in self.found.iter().enumerate() {
            for p in &f.pins {
                let o = *first.entry(*p).or_insert(k);
                let (a, b) = (root(&mut group, o), root(&mut group, k));
                group[b] = a;
            }
        }
        let mut nets: BTreeMap<usize, Vec<Found>> = BTreeMap::new();
        for (k, f) in self.found.into_iter().enumerate() {
            nets.entry(root(&mut group, k)).or_default().push(f);
        }
        for (_, n) in nets {
            network(s, n)?;
        }
        Ok(())
    }
}
fn list(names: impl Iterator<Item = String>) -> String {
    let v: Vec<String> = names.collect();
    let more = if v.len() > 6 { format!(" and {} more", v.len() - 6) } else { String::new() };
    format!("{}{more}", v.iter().take(6).map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", "))
}

fn network(s: &mut Sim, found: Vec<Found>) -> R<()> {
    let config = found.iter().find(|f| f.part.kind == "SolverConfiguration");
    if found.len() == 1 && config.is_some() {
        return Ok(());
    }
    let port = |f: &Found, k: usize| *f.part.left.iter().chain(f.part.right).nth(k).unwrap();
    let mut points: HashMap<usize, Point> = HashMap::new();
    let mut net = Net::default();
    for (b, f) in found.iter().enumerate() {
        for (k, p) in f.pins.iter().enumerate() {
            let (label, dom, out) = port(f, k);
            let q = points.entry(*p).or_insert(Point { var: 0, dom, flow: vec![], driver: None, count: 0 });
            q.count += 1;
            if q.dom == Dom::Any {
                q.dom = dom;
            } else if dom != Dom::Any && dom != q.dom {
                let (other, l) = found.iter().flat_map(|g| g.pins.iter().enumerate().map(move |(j, x)| (g, j, x))).find(|(g, j, x)| *x == p && port(g, *j).1 == q.dom).map(|(g, j, _)| (&g.path, port(g, j).0)).unwrap();
                return bad("Domains", format!("The {} port '{l}' of '{other}' is connected to the {} port '{label}' of '{}'.", q.dom.name(), dom.name(), f.path));
            }
            if out {
                if let Some(d) = q.driver {
                    return bad("Outputs", format!("Two physical signals meet: the outputs of '{}' and '{}' are connected.", found[d].path, f.path));
                }
                q.driver = Some(b);
            }
        }
    }
    let physical = points.values().any(|p| !matches!(p.dom, Dom::Signal | Dom::Any));
    if physical && config.is_none() {
        return bad("SolverConfiguration", format!("The physical network with {} has no Solver Configuration block. Connect one anywhere to it.", list(found.iter().map(|f| f.path.clone()))));
    }
    // Circuits without a fixed point have no unique solution.
    let mut near: HashMap<usize, usize> = points.keys().map(|k| (*k, *k)).collect();
    fn top(m: &HashMap<usize, usize>, mut k: usize) -> usize {
        while m[&k] != k {
            k = m[&k];
        }
        k
    }
    let mut fixed = vec![];
    for f in &found {
        for (g, held) in circuits(f.part) {
            for k in &g {
                let (a, b) = (top(&near, f.pins[*k]), top(&near, f.pins[g[0]]));
                near.insert(a, b);
            }
            if held {
                fixed.extend(g.first().map(|k| f.pins[*k]));
            }
        }
    }
    let fixed: BTreeSet<usize> = fixed.into_iter().map(|p| top(&near, p)).collect();
    let mut order: Vec<usize> = points.keys().copied().collect();
    order.sort();
    for p in &order {
        let d = points[p].dom;
        if matches!(d, Dom::Signal | Dom::Any) || fixed.contains(&top(&near, *p)) {
            continue;
        }
        let who = found.iter().filter(|f| f.pins.iter().enumerate().any(|(k, q)| top(&near, *q) == top(&near, *p) && port(f, k).1 == d)).map(|f| f.path.clone());
        return bad("NoReference", format!("The {} circuit with {} has no fixed point. Connect a block '{}' to it.", d.name(), list(who), d.reference()));
    }
    // What the signals measure, as far as it is known.
    let known = measures(&found, &points);
    for f in &found {
        for (k, p) in f.pins.iter().enumerate() {
            let (label, dom, out) = port(f, k);
            let want = if dom != Dom::Signal || out { None } else { wants(f, label) };
            let have = known.get(p);
            if let (Some(w), Some(h)) = (want, have) {
                if w != *h {
                    return bad("Units", format!("The physical signal at port '{label}' of '{}' is measured in '{}', but the block needs '{}'.", f.path, name_of(*h), name_of(w)));
                }
            }
        }
    }
    net.parts.push(String::new());
    for p in &order {
        let q = points.get_mut(p).unwrap();
        let d = q.dom.pair();
        q.var = net.var(d.0, known.get(p).copied().unwrap_or(dims(d.1)));
    }
    let mut ins = vec![];
    for f in &found {
        net.parts.push(f.path.clone());
        Asm { net: &mut net, points: &mut points, f, ins: &mut ins }.add()?;
    }
    for p in &order {
        let q = &points[p];
        let owner = found.iter().position(|f| f.pins.contains(p)).unwrap() + 1;
        if q.dom == Dom::Signal && q.driver.is_none() {
            let to = found.iter().filter(|f| f.pins.contains(p)).map(|f| f.path.clone());
            s.complain("UnconnectedInputMsg", format!("The physical signal into {} is not connected; it counts as 0.", list(to)))?;
        }
        if q.dom != Dom::Signal && q.dom != Dom::Any || q.driver.is_none() {
            let terms = if matches!(q.dom, Dom::Signal | Dom::Any) { vec![(q.var, 1.0)] } else { q.flow.clone() };
            net.rows.push(super::net::Row { terms, at: owner, ..Default::default() });
        }
    }
    let path = config.map_or(&found[0].path, |f| &f.path).clone();
    let names = net.parts.clone();
    let states: Vec<(String, f64, u8)> = net.states.iter().map(|s| (format!("{}' of '{}", net.vars[s.var].name, names[net.vars[s.var].at]), s.init, s.rank)).collect();
    let log: Vec<(usize, String, String, Dims)> = net.vars.iter().enumerate().filter(|v| v.1.at > 0).map(|(k, v)| (k, names[v.at].clone(), v.name.clone(), v.dims)).collect();
    let dep: Vec<usize> = net.states.iter().map(|s| s.var).collect();
    let paths = |v: &[usize]| list(v.iter().filter(|i| **i > 0).map(|i| names[*i].clone()));
    let mut solver = match net.reduce() {
        Ok(s) => s,
        Err(Fault::Clash(v)) => return bad("NoSolution", format!("The physical network has no unique solution: the equations of {} contradict or repeat each other. Look for ideal sources, sensors or references that are connected directly in parallel or in series.", paths(&v))),
        Err(Fault::Slope(k, v)) => {
            let who = found.iter().find(|f| f.node == Some(ins[k])).map_or(String::new(), |f| f.path.clone());
            return bad("InputDerivative", format!("The derivative of the signal that enters by '{who}' is needed, because {} tie it to a stored quantity. Set 'FilteringAndDerivatives' of the converter to 'filter', or 'zero' for a signal that changes in steps.", paths(&v)));
        }
        Err(Fault::Loose(v)) => return bad("NoSolution", format!("The physical network does not determine all quantities of {}.", paths(&v))),
    };
    if found.iter().any(|f| f.part.kind == "SolverConfiguration" && f.text["DoDC"] == "on") {
        s.warnings.push(format!("'{path}': starting from steady state is not supported; the initial values of the blocks are used."));
    }
    if found.iter().any(|f| f.part.kind == "SolverConfiguration" && f.text["UseLocalSolver"] == "on") {
        s.warnings.push(format!("'{path}': local solvers are not supported; the solver of the model is used."));
    }
    s.stiff.push((path.clone(), solver.speed(0.0, &vec![0.0; ins.len()])));
    // States that follow from others cannot start where they like.
    let kept: BTreeSet<usize> = solver.kept.iter().copied().collect();
    let free: Vec<(usize, String, f64)> = states.iter().enumerate().filter(|(i, s)| !kept.contains(i) && s.2 == 4).map(|(i, s)| (dep[i], s.0.clone(), s.1)).collect();
    let live = Rc::new(RefCell::new(Live { u: vec![0.0; ins.len()], t: 0.0, x: vec![0.0; solver.nx], solver, names, free }));
    let mut host = Node::new(Op::Kernel(Box::new(Host { live: live.clone(), told: false })), &path, 0);
    host.ins = ins.clone();
    s.nodes.push(host);
    let h = s.nodes.len() - 1;
    let probe = |vars: Vec<usize>, factor: f64, offset: f64| {
        let need: BTreeSet<usize> = vars.iter().flat_map(|v| live.borrow().solver.needs(*v)).collect();
        let need: Vec<usize> = need.into_iter().collect();
        let mut i = vec![h];
        i.extend(need.iter().map(|k| ins[*k]));
        (Op::Kernel(Box::new(Probe { live: live.clone(), vars, need, factor, offset })), i)
    };
    for f in found.iter().filter(|f| f.part.kind == "PSSimulinkConverter") {
        if let (Some(h), Ok(u)) = (known.get(&f.pins[0]), unit(&f.text["Unit"])) {
            if f.text["Unit"] != "1" && u.dims != *h {
                return bad("Units", format!("The signal into '{}' is measured in '{}', which does not convert to '{}'.", f.path, name_of(*h), f.text["Unit"]));
            }
        }
        let n = f.node.unwrap();
        (s.nodes[n].op, s.nodes[n].ins) = probe(vec![points[&f.pins[0]].var], f.v("#factor")?, f.v("#offset")?);
    }
    if s.config["SimscapeLogType"] == "all" {
        let (op, i) = probe(log.iter().map(|l| l.0).collect(), 1.0, 0.0);
        let mut n = Node::new(op, &path, 0);
        n.ins = i;
        s.nodes.push(n);
        let names = log.iter().map(|l| format!("{}\u{1}{}\u{1}{}", l.1, l.2, name_of(l.3))).collect::<Vec<_>>().join("\u{2}");
        s.stores.push((Stored { name: s.config["SimscapeLogName"].clone(), path: names, format: "Simlog".into(), ty: Ty::one(), data: vec![], to: To::Variable }, s.nodes.len() - 1));
    }
    s.nodes[h].rate = Rate::Continuous;
    Ok(())
}
/// What a signal input of a block must measure.
fn wants(f: &Found, label: &str) -> Option<Dims> {
    let of = |d: Dom, flow: bool| Some(dims(if flow { d.pair().3 } else { d.pair().1 }));
    match (f.part.kind, label) {
        ("VariableResistor", _) => Some(dims("Ohm")),
        ("ControlledVoltageSource", _) => of(Dom::Electrical, false),
        ("ControlledCurrentSource", _) => of(Dom::Electrical, true),
        ("IdealForceSource", _) => of(Dom::Translational, true),
        ("IdealTorqueSource", _) => of(Dom::Rotational, true),
        ("IdealTranslationalVelocitySource", _) => of(Dom::Translational, false),
        ("IdealAngularVelocitySource", _) => of(Dom::Rotational, false),
        ("ControlledTemperatureSource", _) => of(Dom::Thermal, false),
        ("ControlledHeatFlowSource", _) => of(Dom::Thermal, true),
        ("HydraulicPressureSource", _) => of(Dom::Hydraulic, false),
        ("HydraulicFlowSource", _) => of(Dom::Hydraulic, true),
        _ => None,
    }
}
/// Dimensions of the physical signals that tell them.
fn measures(found: &[Found], points: &HashMap<usize, Point>) -> HashMap<usize, Dims> {
    let mut o: HashMap<usize, Dims> = HashMap::new();
    let mix = |a: Dims, b: Dims, s: i32| {
        let mut d = a;
        d.iter_mut().zip(b).for_each(|(x, y)| *x += s * y);
        d
    };
    // A plain number may stand for anything.
    let set = |f: &Found, n: &str| f.units.get(n).copied().filter(|d| *d != [0; 5]);
    loop {
        let before = o.len();
        for f in found {
            let at = |k: usize| f.pins.get(k).and_then(|p| o.get(p)).copied();
            let d = match f.part.kind {
                "SimulinkPSConverter" if f.text["Unit"] != "1" => unit(&f.text["Unit"]).ok().map(|u| (0, u.dims)),
                "VoltageSensor" => Some((1, dims("V"))),
                "CurrentSensor" => Some((1, dims("A"))),
                "IdealForceSensor" => Some((1, dims("N"))),
                "IdealTorqueSensor" => Some((1, dims("N*m"))),
                "TemperatureSensor" => Some((1, dims("K"))),
                "HeatFlowSensor" => Some((1, dims("W"))),
                "HydraulicPressureSensor" => Some((1, dims("Pa"))),
                "HydraulicFlowSensor" => Some((1, dims("m^3/s"))),
                "PSConstant" => set(f, "constant").map(|d| (0, d)),
                "PSLookup" => set(f, "f").map(|d| (1, d)),
                "PSGain" => at(0).map(|a| (1, mix(a, set(f, "gain").unwrap_or([0; 5]), 1))),
                "PSSaturation" => at(0).map(|a| (1, a)),
                "PSAdd" | "PSSubtract" => at(0).or(at(1)).map(|a| (2, a)),
                "PSProduct" => at(0).zip(at(1)).map(|(a, b)| (2, mix(a, b, 1))),
                "PSDivide" => at(0).zip(at(1)).map(|(a, b)| (2, mix(a, b, -1))),
                "PSIntegrator" => at(0).map(|a| (1, mix(a, dims("s"), 1))),
                _ => None,
            };
            let put = |o: &mut HashMap<usize, Dims>, k: usize, d: Dims| {
                if points.contains_key(&f.pins[k]) {
                    o.entry(f.pins[k]).or_insert(d);
                }
            };
            if let Some((k, d)) = d {
                put(&mut o, k, d);
            }
            if f.part.kind == "IdealTranslationalMotionSensor" || f.part.kind == "IdealRotationalMotionSensor" {
                let u = if f.part.kind == "IdealTranslationalMotionSensor" { ["m/s", "m"] } else { ["rad/s", "rad"] };
                put(&mut o, 1, dims(u[0]));
                put(&mut o, 2, dims(u[1]));
            }
        }
        if o.len() == before {
            return o;
        }
    }
}

impl Sim {
    /// Warn when an explicit solver would take forever, or fail. `h` is the fixed step, or the whole time.
    pub(in super::super) fn advise(&self, it: &mut Interp, solver: &str, h: f64) {
        if !["ode45", "ode23", "ode113", "ode1", "ode2", "ode3", "ode4", "ode5", "ode8"].contains(&solver) {
            return;
        }
        for (path, speed) in &self.stiff {
            let why = match self.fixed() {
                true if speed * h > 2.5 => format!("needs a fixed step below {:.1e} with this solver", 2.0 / speed),
                false if speed * h > 1e5 => "changes on very different time scales, which makes this solver slow".to_string(),
                _ => continue,
            };
            it.warn("physmod:Stiff", &format!("The physical network at '{path}' {why}. Use a solver for stiff systems, such as ode15s, ode23t or ode23s (ode14x with a fixed step)."));
        }
    }
}
/// A network while the simulation runs.
struct Live {
    solver: Solver,
    t: f64,
    x: Vec<f64>,
    u: Vec<f64>,
    names: Vec<String>,
    /// Dependent states with an initial value of their own: unknown, name and value.
    free: Vec<(usize, String, f64)>,
}
impl Live {
    /// Solve for the present time, states and inputs.
    fn go(&mut self) -> bool {
        self.solver.at(self.t, &self.x, &self.u)
    }
    fn stuck<T>(&self) -> R<T> {
        bad("NoConvergence", format!("The equations of the physical network could not be solved at time {}. Blocks involved: {}. Look for a switch or controlled source that contradicts what controls it, or connects ideal sources.", self.t, list(self.solver.stuck().into_iter().map(|i| self.names[i].clone()))))
    }
}
/// Holds the states of a network.
struct Host {
    live: Rc<RefCell<Live>>,
    told: bool,
}
impl Kernel for Host {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(Some(Ty::wide(self.states().max(1))))
    }
    fn prepare(&mut self, _: &mut Interp, _: &Ty, u: &[&Ty]) -> R<()> {
        if u.iter().any(|t| t.len() != 1) {
            return err("the signal into a Simulink-PS Converter must be a real scalar.");
        }
        Ok(())
    }
    fn states(&self) -> usize {
        self.live.borrow().solver.nx
    }
    fn init(&mut self, x: &mut [f64]) {
        x.copy_from_slice(&self.live.borrow().solver.x0);
    }
    fn feeds(&self, _: usize) -> bool {
        false
    }
    fn held(&self) -> Held {
        if self.live.borrow().solver.moves() { Held::Smooth } else { Held::Jumps }
    }
    fn output(&mut self, c: &mut Ctx, _: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        l.t = c.t;
        l.x.copy_from_slice(x);
        o[..x.len()].copy_from_slice(x);
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        (0..u.len()).for_each(|k| l.u[k] = u.u(k)[0]);
        if !l.go() {
            return l.stuck();
        }
        if !std::mem::replace(&mut self.told, true) {
            for (v, name, want) in &l.free {
                let have = l.solver.value(*v);
                if (have - want).abs() > 1e-6 * want.abs().max(have.abs()) {
                    c.it.warn("physmod:Initial", &format!("The initial value {want} of '{name}' is not used: connected parts make it {have}."));
                }
            }
        }
        Ok(())
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        l.t = c.t;
        l.x.copy_from_slice(x);
        (0..u.len()).for_each(|k| l.u[k] = u.u(k)[0]);
        if l.go() {
            l.solver.slopes(dx);
        } else if c.major {
            return l.stuck();
        } else {
            // A trial of the solver went too far; a shorter step follows.
            dx.fill(f64::NAN);
        }
        Ok(())
    }
    fn crossings(&self, u: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        let mut l = self.live.borrow_mut();
        (0..u.len()).for_each(|k| l.u[k] = u.u(k)[0]);
        l.go();
        l.solver.marks(push);
    }
}
/// Reads unknowns of a network.
struct Probe {
    live: Rc<RefCell<Live>>,
    vars: Vec<usize>,
    /// Inputs of the network that matter at once, in the order of the inputs after the first.
    need: Vec<usize>,
    factor: f64,
    offset: f64,
}
impl Kernel for Probe {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(Some(Ty::wide(self.vars.len())))
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        for (j, k) in self.need.iter().enumerate() {
            l.u[*k] = u.u(j + 1).first().copied().unwrap_or(0.0);
        }
        if !l.go() {
            if c.major {
                return l.stuck();
            }
            o.fill(f64::NAN);
            return Ok(());
        }
        for (v, o) in self.vars.iter().zip(o) {
            *o = (l.solver.value(*v) - self.offset) / self.factor;
        }
        Ok(())
    }
}

/// The logged unknowns as nested structures: blocks, then their variables.
pub fn simlog(t: &[f64], v: &Stored) -> Value {
    #[derive(Default)]
    struct Tree(Vec<(String, Tree)>, Option<Value>);
    fn put(t: &mut Tree, path: &[String], v: Value) {
        let Some((p, rest)) = path.split_first() else {
            t.1 = Some(v);
            return;
        };
        let k = t.0.iter().position(|x| x.0 == *p).unwrap_or_else(|| {
            t.0.push((p.clone(), Tree::default()));
            t.0.len() - 1
        });
        put(&mut t.0[k].1, rest, v);
    }
    fn value(t: Tree) -> Value {
        match t.1 {
            Some(v) if t.0.is_empty() => v,
            _ => {
                let mut s = StructArr::from_pairs(vec![]);
                t.0.into_iter().for_each(|(n, t)| s.set(&n, value(t)));
                s.into()
            }
        }
    }
    let field = |s: &str| {
        let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        if s.starts_with(|c: char| c.is_ascii_alphabetic()) { s } else { format!("x{s}") }
    };
    let mut tree = Tree::default();
    let n = v.ty.len();
    for (k, e) in v.path.split('\u{2}').enumerate() {
        let p: Vec<&str> = e.split('\u{1}').collect();
        let [path, name, unit] = p[..] else { continue };
        let mut at: Vec<String> = path.replace("//", "\u{3}").split('/').skip(1).map(field).collect();
        at.push(field(name));
        let data: Vec<f64> = v.data.iter().skip(k).step_by(n).copied().collect();
        let s = StructArr::from_pairs(vec![("time", Tensor::col(t.to_vec()).into()), ("values", Tensor::col(data).into()), ("unit", unit.into())]);
        put(&mut tree, &at, StructArr::from_pairs(vec![("series", s.into())]).into());
    }
    value(tree)
}
