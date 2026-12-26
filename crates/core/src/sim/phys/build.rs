//! Finds the physical networks of a model and hands them to the engine.
use super::super::engine::{from, Node, Op, Rate, Sim, Stored, To};
use super::super::kernel::{Ctx, Held, In, Kernel, Ty};
use super::super::make::Args;
use super::super::{plain_name, Block, System};
use super::net::{Fault, Net, Solver, Step};
use super::parts::{circuits, dims, Asm, Found, Point};
use super::units::{name_of, unit, Dims};
use super::{part, Dom, Pin, PortDef};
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
    /// Two-way connections: the pin, the nodes of the signal in and out, and the block.
    links: Vec<(usize, usize, usize, String)>,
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
    pub fn link(&mut self, diagram: &str, id: u32, i: usize, o: usize, path: &str) {
        let p = self.pin(diagram, (id, true, 0));
        self.links.push((p, i, o, path.into()));
    }
    /// Take in a block. `node` is what carries its signal in or out.
    pub fn block(&mut self, a: &mut Args, diagram: &str, id: u32, node: Option<usize>, gate: Option<usize>) -> R<()> {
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
        self.found.push(Found { path: a.path.into(), part: p, num, text, units, pins, node, gate });
        Ok(())
    }
    /// Build every network once all blocks are known.
    pub fn finish(mut self, s: &mut Sim, it: &mut Interp) -> R<()> {
        for k in 0..self.found.len() {
            for i in 0..self.found[k].pins.len() {
                self.found[k].pins[i] = root(&mut self.up, self.found[k].pins[i]);
            }
        }
        for l in &mut self.links {
            l.0 = root(&mut self.up, l.0);
        }
        for (p, _, o, path) in &self.links {
            let others: Vec<_> = self.links.iter().filter(|l| l.0 == *p && l.2 != *o).collect();
            if others.len() > 1 {
                return bad("TwoWay", format!("The two-way connection of '{path}' leads to {} others. It joins only two blocks.", others.len()));
            }
            if self.found.iter().any(|f| f.pins.contains(p)) {
                return bad("TwoWay", format!("The two-way connection of '{path}' leads to a block of another kind."));
            }
            match others.first() {
                Some(l) => s.nodes[*o].ins = vec![l.1],
                None => s.warnings.push(format!("The two-way connection of '{path}' leads nowhere.")),
            }
        }
        if self.found.is_empty() {
            return Ok(());
        }
        // Signals in and out may depend on each other's width.
        let mut wide = widths(&self.found, &HashMap::new())?;
        for _ in 0..5 {
            let out = self.found.iter().filter(|f| f.part.kind == "PSSimulinkConverter").filter_map(|f| Some((f.node?, wide[&f.pins[0]]))).collect();
            let known = s.widths(it, &out);
            let hints = self.found.iter().filter(|f| f.part.kind == "SimulinkPSConverter").filter_map(|f| Some((f.pins[0], known[f.node?]?))).filter(|h| h.1 > 1).collect();
            let new = widths(&self.found, &hints)?;
            if new == wide {
                break;
            }
            wide = new;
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
            network(s, n, &wide)?;
        }
        Ok(())
    }
}
fn list(names: impl Iterator<Item = String>) -> String {
    let v: Vec<String> = names.collect();
    let more = if v.len() > 6 { format!(" and {} more", v.len() - 6) } else { String::new() };
    format!("{}{more}", v.iter().take(6).map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", "))
}

fn network(s: &mut Sim, found: Vec<Found>, wide: &HashMap<usize, usize>) -> R<()> {
    let config = found.iter().find(|f| f.part.kind == "SolverConfiguration");
    if found.len() == 1 && config.is_some() {
        return Ok(());
    }
    if let Some(f) = found.iter().filter(|f| f.part.kind == "SolverConfiguration").nth(1) {
        return bad("SolverConfiguration", format!("The physical network has several Solver Configuration blocks: '{}' and '{}'. Keep one of them.", config.unwrap().path, f.path));
    }
    if let Some(f) = found.iter().find(|f| f.gate != found[0].gate) {
        return bad("Conditional", format!("The physical network with '{}' and '{}' crosses the border of a subsystem that runs only at times. Pass signals through converters instead.", found[0].path, f.path));
    }
    let gate = found[0].gate;
    let port = |f: &Found, k: usize| *f.part.left.iter().chain(f.part.right).nth(k).unwrap();
    let mut points: HashMap<usize, Point> = HashMap::new();
    let mut net = Net::default();
    for (b, f) in found.iter().enumerate() {
        for (k, p) in f.pins.iter().enumerate() {
            let PortDef { label, dom, out, .. } = port(f, k);
            let q = points.entry(*p).or_insert(Point { vars: vec![], dom, flow: vec![], driver: None, count: 0 });
            q.count += 1;
            if q.dom == Dom::Any {
                q.dom = dom;
            } else if dom != Dom::Any && dom != q.dom {
                let (other, l) = found.iter().flat_map(|g| g.pins.iter().enumerate().map(move |(j, x)| (g, j, x))).find(|(g, j, x)| *x == p && port(g, *j).dom == q.dom).map(|(g, j, _)| (&g.path, port(g, j).label)).unwrap();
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
        let who = found.iter().filter(|f| f.pins.iter().enumerate().any(|(k, q)| top(&near, *q) == top(&near, *p) && port(f, k).dom == d)).map(|f| f.path.clone());
        return bad("NoReference", format!("The {} circuit with {} has no fixed point. Connect a block '{}' to it.", d.name(), list(who), d.reference()));
    }
    // What the signals measure, as far as it is known.
    let known = measures(&found, &points);
    for f in &found {
        for (k, p) in f.pins.iter().enumerate() {
            let PortDef { label, out, unit, .. } = port(f, k);
            let want = if out || unit.is_empty() { None } else { Some(dims(unit)) };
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
        if q.dom == Dom::Signal {
            q.vars = (0..wide[p]).map(|_| net.var("s", known.get(p).copied().unwrap_or([0; 5]))).collect();
        } else {
            q.vars = q.dom.pairs().into_iter().map(|d| net.var(d.0, dims(d.1))).collect();
        }
        q.flow = vec![vec![]; q.vars.len()];
    }
    let mut ins: Vec<(usize, usize)> = vec![];
    let fluid = super::fluid::Fluid::of(&found)?;
    for f in &found {
        net.parts.push(f.path.clone());
        Asm { net: &mut net, points: &mut points, f, ins: &mut ins, fluid }.add()?;
    }
    super::body::mechanisms(&mut net, &found, &mut points)?;
    for p in &order {
        let q = &points[p];
        let owner = found.iter().position(|f| f.pins.contains(p)).unwrap() + 1;
        // A joint without a drive just moves freely.
        let joint = found.iter().filter(|f| f.pins.contains(p)).all(|f| f.part.left.first().is_some_and(|q| q.dom == Dom::Frame));
        if q.dom == Dom::Signal && q.driver.is_none() && !joint {
            let to = found.iter().filter(|f| f.pins.contains(p)).map(|f| f.path.clone());
            s.complain("UnconnectedInputMsg", format!("The physical signal into {} is not connected; it counts as 0.", list(to)))?;
        }
        if q.dom != Dom::Signal && q.dom != Dom::Any || q.driver.is_none() {
            for (v, flow) in q.vars.iter().zip(&q.flow) {
                let terms = if matches!(q.dom, Dom::Signal | Dom::Any) { vec![(*v, 1.0)] } else { flow.clone() };
                net.rows.push(super::net::Row { terms, at: owner, ..Default::default() });
            }
        }
    }
    // Which input an element of the inputs belongs to.
    let own = |ins: &[(usize, usize)], e: usize| ins.partition_point(|i| i.1 <= e);
    let total = ins.last().map_or(0, |i| i.1);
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
            let who = found.iter().find(|f| f.node == Some(ins[own(&ins, k)].0)).map_or(String::new(), |f| f.path.clone());
            return bad("InputDerivative", format!("The derivative of the signal that enters by '{who}' is needed, because {} tie it to a stored quantity. Set 'FilteringAndDerivatives' of the converter to 'filter', or 'zero' for a signal that changes in steps.", paths(&v)));
        }
        Err(Fault::Loose(v)) => return bad("NoSolution", format!("The physical network does not determine all quantities of {}.", paths(&v))),
    };
    let dc = config.is_some_and(|f| f.is("DoDC", "on"));
    let local = match config.filter(|f| f.is("UseLocalSolver", "on")) {
        Some(f) => {
            let h = f.pos("LocalSolverSampleTime")?;
            let how = if f.is("LocalSolverChoice", "NE_TRAPEZOIDAL_ADVANCER") { Step::Trapezoid } else { Step::Euler };
            if f.is("LocalSolverChoice", "NE_PARTITIONING_ADVANCER") {
                s.warnings.push(format!("'{path}': the partitioning solver is not supported; backward Euler is used."));
            }
            let Some(next) = solver.stepped(h, how) else { return f.fail("the network cannot be solved with this sample time. Choose a slightly different one.") };
            Some(Local { next: Some(next), h, how })
        }
        None => {
            s.stiff.push((path.clone(), solver.speed(0.0, &vec![0.0; total])));
            None
        }
    };
    // States that follow from others cannot start where they like.
    let kept: BTreeSet<usize> = solver.kept.iter().copied().collect();
    let free: Vec<(usize, String, f64)> = states.iter().enumerate().filter(|(i, s)| !dc && !kept.contains(i) && s.2 == 4).map(|(i, s)| (dep[i], s.0.clone(), s.1)).collect();
    let live = Rc::new(RefCell::new(Live { u: vec![0.0; total], t: 0.0, x: solver.x0.clone(), solver, names, free }));
    // Implicit steps let inputs act on quantities at once that they otherwise only push.
    let after = local.as_ref().and_then(|l| l.next.clone());
    let rate = |s: &mut Sim, n: usize| {
        if let Some(l) = config.filter(|f| f.is("UseLocalSolver", "on")) {
            s.nodes[n].rate = Rate::Every(l.num["LocalSolverSampleTime"][0], 0.0);
        }
    };
    let mut host = Node::new(Op::Kernel(Box::new(Host { live: live.clone(), told: false, dc, tries: 0, local, ends: ins.iter().map(|i| i.1).collect() })), &path, 0);
    host.ins = ins.iter().map(|i| i.0).collect();
    host.gate = gate;
    s.nodes.push(host);
    let h = s.nodes.len() - 1;
    let probe = |vars: Vec<usize>, factor: f64, offset: f64| {
        let need: BTreeSet<usize> = vars.iter().flat_map(|v| live.borrow().solver.needs(*v).into_iter().chain(after.iter().flat_map(|o| o.needs(*v))).collect::<Vec<_>>()).map(|e| own(&ins, e)).collect();
        let mut i = vec![h];
        i.extend(need.iter().map(|k| ins[*k].0));
        let need = need.into_iter().map(|k| if k == 0 { 0..ins[0].1 } else { ins[k - 1].1..ins[k].1 }).collect();
        (Op::Kernel(Box::new(Probe { live: live.clone(), vars, need, factor, offset })), i)
    };
    for f in found.iter().filter(|f| f.part.kind == "PSSimulinkConverter") {
        if let (Some(h), Ok(u)) = (known.get(&f.pins[0]), unit(&f.text["Unit"])) {
            if f.text["Unit"] != "1" && u.dims != *h {
                return bad("Units", format!("The signal into '{}' is measured in '{}', which does not convert to '{}'.", f.path, name_of(*h), f.text["Unit"]));
            }
        }
        let n = f.node.unwrap();
        (s.nodes[n].op, s.nodes[n].ins) = probe(points[&f.pins[0]].vars.clone(), f.v("#factor")?, f.v("#offset")?);
        rate(s, n);
    }
    if s.config["SimscapeLogType"] == "all" {
        let (op, i) = probe(log.iter().map(|l| l.0).collect(), 1.0, 0.0);
        let mut n = Node::new(op, &path, 0);
        n.ins = i;
        n.gate = gate;
        s.nodes.push(n);
        rate(s, s.nodes.len() - 1);
        let names = log.iter().map(|l| format!("{}\u{1}{}\u{1}{}", l.1, l.2, name_of(l.3))).collect::<Vec<_>>().join("\u{2}");
        s.stores.push((Stored { name: s.config["SimscapeLogName"].clone(), path: names, format: "Simlog".into(), ty: Ty::one(), data: vec![], to: To::Variable }, s.nodes.len() - 1));
    }
    s.nodes[h].rate = Rate::Continuous;
    rate(s, h);
    Ok(())
}
/// The number of elements of each physical signal.
fn widths(found: &[Found], hints: &HashMap<usize, usize>) -> R<HashMap<usize, usize>> {
    let mut o: HashMap<usize, usize> = hints.clone();
    loop {
        let before: usize = o.values().sum();
        for f in found {
            let ports = || f.part.left.iter().chain(f.part.right).zip(&f.pins).filter(|p| p.0.dom == Dom::Signal);
            for (d, p) in ports().filter(|p| p.0.width > 0) {
                match o.get(p) {
                    Some(n) if *n != d.width && !(*n == 1 && !d.out) => return f.fail(&format!("the physical signal at port '{}' has {n} elements, but {} are needed.", d.label, d.width)),
                    Some(n) if *n == d.width => {}
                    _ => {
                        o.insert(*p, d.width);
                    }
                }
            }
            // The others are as wide as the widest input or setting.
            let Some((_, p)) = ports().find(|p| p.0.width == 0 && p.0.out) else { continue };
            let n = ports().filter(|p| !p.0.out).map(|p| o.get(p.1).copied().unwrap_or(1)).chain(["constant", "gain"].iter().filter_map(|n| f.num.get(*n)).map(|v| v.len())).max().unwrap_or(1);
            let e = o.entry(*p).or_insert(n);
            *e = n.max(*e);
        }
        if o.values().sum::<usize>() == before {
            break;
        }
    }
    for f in found {
        for (d, p) in f.part.left.iter().chain(f.part.right).zip(&f.pins).filter(|p| p.0.dom == Dom::Signal && !p.0.out && p.0.width == 0) {
            let (n, all) = (o.get(p).copied().unwrap_or(1), f.pins.iter().filter_map(|p| o.get(p)).max().copied().unwrap_or(1));
            if n != 1 && n != all {
                return f.fail(&format!("the physical signal at port '{}' has {n} elements, the others have {all}.", d.label));
            }
        }
    }
    // Connected to nothing that tells.
    for p in found.iter().flat_map(|f| &f.pins) {
        o.entry(*p).or_insert(1);
    }
    Ok(o)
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
            for (k, p) in f.part.left.iter().chain(f.part.right).enumerate().filter(|p| p.1.out && !p.1.unit.is_empty()) {
                put(&mut o, k, dims(p.unit));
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
    /// Where the elements of each input end.
    ends: Vec<usize>,
    /// Start from a steady state, and how often that was tried.
    dc: bool,
    tries: u32,
    local: Option<Local>,
}
/// A network that takes its own steps. The first sample is the start itself.
struct Local {
    next: Option<Solver>,
    h: f64,
    how: Step,
}
impl Host {
    fn read(&self, l: &mut Live, u: &In) {
        let mut a = 0;
        for (k, z) in self.ends.iter().enumerate() {
            (a..*z).for_each(|e| l.u[e] = u.at(k, e - a));
            a = *z;
        }
    }
}
impl Kernel for Host {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(Some(Ty::wide(self.states().max(1))))
    }
    fn prepare(&mut self, _: &mut Interp, _: &Ty, u: &[&Ty]) -> R<()> {
        for (k, t) in u.iter().enumerate() {
            let n = self.ends[k] - if k > 0 { self.ends[k - 1] } else { 0 };
            if t.len() != 1 && t.len() != n {
                return err(format!("the signal into a Simulink-PS Converter has {} elements, but {n} {} needed.", t.len(), if n == 1 { "is" } else { "are" }));
            }
            if t.complex || t.bus.is_some() {
                return err("the signal into a Simulink-PS Converter must be real, and not a bus.");
            }
        }
        Ok(())
    }
    fn states(&self) -> usize {
        if self.local.is_some() {
            return 0;
        }
        self.live.borrow().solver.nx
    }
    fn init(&mut self, x: &mut [f64]) {
        if self.local.is_none() {
            x.copy_from_slice(&self.live.borrow().solver.x0);
        }
    }
    fn feeds(&self, _: usize) -> bool {
        false
    }
    fn held(&self) -> Held {
        if self.local.is_none() && self.live.borrow().solver.moves() { Held::Smooth } else { Held::Jumps }
    }
    fn output(&mut self, c: &mut Ctx, _: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        l.t = c.t;
        if self.local.is_none() {
            l.x.copy_from_slice(x);
            o[..x.len()].copy_from_slice(x);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        self.read(&mut l, u);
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
        if let Some(s) = &mut self.local {
            let l = &mut *l;
            let x = if s.next.is_some() { l.x.clone() } else { l.solver.states() };
            l.x = l.solver.carry(x, s.h, s.how);
            if let Some(mut n) = s.next.take() {
                n.follow(&l.solver);
                l.solver = n;
            }
        }
        Ok(())
    }
    fn recalls(&self) -> bool {
        self.dc || self.live.borrow().solver.recalls()
    }
    fn settle(&mut self, c: &mut Ctx, u: &In, x: &mut [f64]) -> R<bool> {
        if !c.hit {
            return Ok(false);
        }
        let mut l = self.live.borrow_mut();
        l.t = c.t;
        self.read(&mut l, u);
        if self.dc && self.local.as_ref().is_none_or(|s| s.next.is_some()) && c.first() {
            self.tries += 1;
            let Live { solver, t, x: old, u, .. } = &mut *l;
            let Some(new) = solver.steady(*t, old, u) else {
                return bad("NoSteadyState", format!("No steady state was found for the network with {}. Something keeps growing, such as an angle or a charge, or the inputs allow no balance. Turn 'Start simulation from steady state' off.", list(l.names.iter().filter(|n| !n.is_empty()).cloned())));
            };
            let moved = old.iter().zip(&new).any(|(a, b)| (a - b).abs() > 1e-8 * a.abs().max(b.abs()).max(1e-6));
            if moved && self.tries > 45 {
                return bad("NoSteadyState", "No steady state was found: the signals that lead from the physical network back into it do not settle.".into());
            }
            if moved {
                l.x = new;
                if self.local.is_none() {
                    x.copy_from_slice(&l.x);
                }
                return Ok(true);
            }
        }
        if !l.go() {
            return l.stuck();
        }
        Ok(l.solver.remember(c.t))
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        let mut l = self.live.borrow_mut();
        l.t = c.t;
        l.x.copy_from_slice(x);
        self.read(&mut l, u);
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
        if self.local.is_some() {
            return;
        }
        let mut l = self.live.borrow_mut();
        self.read(&mut l, u);
        l.go();
        l.solver.marks(push);
    }
}
/// Reads unknowns of a network.
struct Probe {
    live: Rc<RefCell<Live>>,
    vars: Vec<usize>,
    /// Elements of the inputs of the network that matter at once, for each input after the first.
    need: Vec<std::ops::Range<usize>>,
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
            k.clone().for_each(|e| l.u[e] = u.at(j + 1, e - k.start));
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
