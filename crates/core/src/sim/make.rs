//! Turns the blocks of a model into nodes the engine can run.
use super::chart_atom::{Around, Server, Shared};
use super::engine::*;
use super::kernel::*;
use super::mask::Vars;
use super::more::{other, table};
use super::*;
use crate::interp::Interp;
use crate::value::*;
use std::collections::HashMap;
use std::rc::Rc;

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


fn invalid<T>(path: &str, n: &str, why: &str) -> R<T> {
    err_id("Simulink:Parameters:InvParamSetting", format!("Invalid setting in '{path}' for parameter '{n}'{}{why}", if why.is_empty() { "." } else { ": " }))
}
/// Reads one block's settings.
pub(super) struct Args<'a> {
    pub it: &'a mut Interp,
    pub b: &'a Block,
    pub path: &'a str,
    pub vars: &'a Vars,
}
impl Args<'_> {
    pub fn value(&mut self, n: &str) -> R<Value> {
        let s = self.b.get(n).to_string();
        eval_in(self.it, self.vars, &s).map_err(|e| if e.id == "RustLab:interrupt" { e } else { MError::new("Simulink:Parameters:InvParamSetting", format!("Error evaluating parameter '{n}' in '{}': {}", self.path, e.msg)) })
    }
    pub fn tensor(&mut self, n: &str) -> R<Tensor> {
        let v = self.value(n)?;
        match v.tensor() {
            Ok(t) => Ok((**t).clone()),
            Err(_) => invalid(self.path, n, "it must be numeric."),
        }
    }
    pub fn vec(&mut self, n: &str) -> R<Vec<f64>> {
        let t = self.tensor(n)?;
        if t.re.is_empty() || t.im.is_some() { invalid(self.path, n, "") } else { Ok(t.re) }
    }
    /// Like `vec`, where nothing stands for zero.
    pub fn maybe(&mut self, n: &str) -> R<Vec<f64>> {
        if self.b.get(n).trim().is_empty() {
            return Ok(vec![0.0]);
        }
        let t = self.tensor(n)?;
        if t.im.is_some() { invalid(self.path, n, "") } else if t.re.is_empty() { Ok(vec![0.0]) } else { Ok(t.re) }
    }
    pub fn num(&mut self, n: &str) -> R<f64> {
        let v = self.vec(n)?;
        if v.len() != 1 || v[0].is_nan() { invalid(self.path, n, "it must be a scalar.") } else { Ok(v[0]) }
    }
    /// A whole number in a range.
    pub fn whole(&mut self, n: &str, lo: f64, hi: f64) -> R<usize> {
        let v = self.num(n)?;
        if v.fract() != 0.0 || v < lo || v > hi { invalid(self.path, n, &format!("it must be a whole number from {lo} to {hi}.")) } else { Ok(v as usize) }
    }
    pub fn limits(&mut self) -> R<Option<(Vec<f64>, Vec<f64>)>> {
        Ok(if self.b.on("LimitOutput") { Some((self.vec("LowerSaturationLimit")?, self.vec("UpperSaturationLimit")?)) } else { None })
    }
    pub fn fail<T>(&self, m: &str) -> R<T> {
        err(format!("Error in '{}': {m}", self.path))
    }
    pub fn linear(&mut self) -> R<Lin> {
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
    pub fn fit(&self, v: Vec<f64>, n: usize) -> R<Vec<f64>> {
        match v.len() {
            1 => Ok(vec![v[0]; n]),
            k if k == n => Ok(v),
            _ => self.fail("the number of initial conditions does not match the number of states."),
        }
    }
    pub fn formula(&mut self, f: &str, extra: Vec<Value>) -> R<Boxed> {
        Ok(Box::new(Calls::formula(self.it, f, extra).map_err(|e| from(self.path, e))?))
    }
    pub fn is(&self, n: &str, v: &str) -> bool {
        self.b.get(n) == v
    }
}

/// One flattened diagram: what lies behind each port.
#[derive(Default)]
struct Ends {
    outs: HashMap<(u32, usize), usize>,
    ins: HashMap<(u32, usize), Vec<(usize, usize)>>,
}
/// Where in the model the blocks being built are.
#[derive(Clone)]
struct Place {
    path: String,
    gate: Option<usize>,
    unit: Option<usize>,
    top: bool,
    vars: Rc<Vars>,
}
struct Builder<'a> {
    it: &'a mut Interp,
    s: Sim,
    /// Tag, diagram, visibility and node of Goto blocks.
    gotos: Vec<(String, String, String, usize)>,
    froms: Vec<(String, String, usize)>,
    scopes: Vec<(String, String)>,
    /// Name, diagram and node of data stores; and blocks that use them.
    stores: Vec<(String, String, usize)>,
    /// Readers and writers of data stores: name, place, node, input, and whether it writes only.
    users: Vec<(String, String, usize, usize, bool)>,
    phys: phys::build::Collect,
    /// Settings of the model, and its Simulink Function blocks.
    like: Model,
    servers: Vec<Shared>,
    /// Models being built, to notice one that contains itself.
    models: Vec<String>,
}
/// Whether `inner` is `outer` or lies below it.
fn within(inner: &str, outer: &str) -> bool {
    inner.strip_prefix(outer).is_some_and(|r| r.is_empty() || r.starts_with('/'))
}

impl Sim {
    /// Prepare a model for running.
    pub fn new(it: &mut Interp, m: &Model) -> R<Sim> {
        Sim::build(it, m, false)
    }
    /// With `keep`, nodes remember the blocks they come from.
    pub(super) fn build(it: &mut Interp, m: &Model, keep: bool) -> R<Sim> {
        Sim::assemble(it, m, keep, None)
    }
    /// A subsystem that runs when it is called with arguments of the types `u`. Also returns the types of its outputs.
    pub(super) fn callable(it: &mut Interp, m: &Model, path: &str, vars: &Vars, u: &[Ty]) -> R<(Sim, Vec<Ty>)> {
        let s = Sim::assemble(it, m, false, Some((path, vars, u)))?;
        let bad = |t: &str| err_id("Simulink:Functions:Server", format!("Error in '{path}': {t}"));
        if s.nx > 0 {
            return bad("a function that is called cannot have continuous states.");
        }
        if !s.rates.is_empty() {
            return bad("blocks in a function that is called must inherit their sample time (-1).");
        }
        if s.outs.len() != m.root.count("Outport") {
            return bad("an output is not connected.");
        }
        let o = s.outs.iter().map(|n| s.ty[*n].clone()).collect();
        Ok((s, o))
    }
    fn assemble(it: &mut Interp, m: &Model, keep: bool, call: Option<(&str, &Vars, &[Ty])>) -> R<Sim> {
        let config: HashMap<String, String> = CONFIG.iter().map(|p| (p.name.to_string(), m.get(p.name).unwrap().to_string())).collect();
        let mut s = Sim::default();
        (s.config, s.model, s.keep) = (config, m.name.clone(), keep);
        let solver = &s.config["Solver"];
        if !commands::SOLVERS.contains(&solver.as_str()) {
            return err_id("Simulink:Commands:SetParamInvArg", format!("Unknown solver '{solver}'. Use one of: {}.", commands::SOLVERS.join(", ")));
        }
        if m.root.blocks.is_empty() {
            return err_id("Simulink:Engine:EmptyModel", format!("Model '{}' has no blocks.", m.name));
        }
        let like = Model { config: m.config.clone(), ..Model::new(&m.name) };
        let mut servers = vec![];
        if call.is_none() {
            serving(&m.root, &m.name, &like, &mut servers)?;
            it.sim.servers = servers.clone();
        } else {
            servers = it.sim.servers.clone();
        }
        let mut b = Builder { it, s, gotos: vec![], froms: vec![], scopes: vec![], stores: vec![], users: vec![], phys: Default::default(), like, servers, models: vec![m.name.clone()] };
        let (path, vars) = match call {
            Some(c) => (c.0, c.1.clone()),
            None => (m.name.as_str(), workspace::vars(b.it, m)?),
        };
        let e = b.system(&m.root, &Place { path: path.into(), gate: None, unit: None, top: true, vars: Rc::new(vars) })?;
        // External inputs are numbered by port, not by the order they were added.
        let ids: Vec<u32> = m.root.numbered("Inport");
        let (old, ty) = (b.s.external.clone(), b.s.external_ty.clone());
        for (k, id) in ids.into_iter().enumerate() {
            if let Some(Op::External { port }) = e.outs.get(&(id, 0)).map(|n| &mut b.s.nodes[*n].op) {
                (b.s.external[k], b.s.external_ty[k]) = (old[*port].clone(), ty[*port].clone());
                *port = k;
            }
        }
        if let Some((_, _, u)) = call {
            b.s.external_ty = u.to_vec();
            b.s.external = u.iter().map(|t| vec![0.0; t.len()]).collect();
        }
        for id in m.root.numbered("Outport") {
            let Some(n) = e.ins.get(&(id, 0)) else { continue };
            b.s.outs.push(n[0].0);
            let name = plain_name(&m.root.blocks[&id].name);
            b.s.names.push((name.clone(), format!("{}/{name}", m.name)));
        }
        for (tag, sys, n) in &b.froms {
            let seen = |g: &&(String, String, String, usize)| g.0 == *tag && match g.2.as_str() {
                "global" => true,
                "scoped" => b.scopes.iter().any(|s| s.0 == *tag && within(sys, &s.1) && within(&g.1, &s.1)),
                _ => g.1 == *sys,
            };
            match b.gotos.iter().filter(|g| g.1 == *sys).find(seen).or_else(|| b.gotos.iter().find(seen)) {
                Some(g) => b.s.nodes[*n].ins[0] = g.3,
                None => return err_id("Simulink:Engine:Goto", format!("No Goto block with the tag '{tag}' is visible from '{}'.", b.s.nodes[*n].path)),
            }
        }
        for (name, sys, n, k, write) in &b.users {
            // The store nearest around the block counts.
            let Some(s) = b.stores.iter().filter(|s| s.0 == *name && within(sys, &s.1)).max_by_key(|s| s.1.len()) else {
                return err_id("Simulink:Engine:DataStore", format!("No Data Store Memory block named '{name}' is visible from '{}'.", b.s.nodes[*n].path));
            };
            if *write { b.s.nodes[*n].op = Op::Write(s.2) } else { b.s.nodes[*n].ins[*k] = s.2 }
        }
        let Builder { mut s, it, phys, servers, .. } = b;
        if call.is_none() {
            s.servers = servers;
        }
        phys.finish(&mut s, it)?;
        s.finish(it)?;
        if it.sim.control.live.load(std::sync::atomic::Ordering::Relaxed) {
            let mut o: std::collections::BTreeMap<String, Vec<PortInfo>> = Default::default();
            let r = s.speeds();
            for (p, k, n) in &s.ports {
                let v = o.entry(p.clone()).or_default();
                v.resize(v.len().max(k + 1), PortInfo::default());
                let t = &s.ty[*n];
                let dims = if t.dims.len() > 1 { t.dims.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("x") } else { t.numel().to_string() };
                let kind = if t.bus.is_some() { "bus".to_string() } else { format!("{}{}", t.fix.map_or(t.class.name().to_string(), |f| f.text()), if t.complex { " (c)" } else { "" }) };
                v[*k] = PortInfo { wide: t.len() > 1, dims, kind, step: r[*n] };
            }
            it.sim.control.ports.lock().unwrap().extend(o);
        }
        Ok(s)
    }
}

impl Builder<'_> {
    fn node(&mut self, op: Op, path: &str, ins: usize, at: &Place) -> usize {
        let mut n = Node::new(op, path, ins);
        (n.gate, n.unit) = (at.gate, at.unit);
        self.s.nodes.push(n);
        self.s.nodes.len() - 1
    }
    fn ground(&mut self, path: &str, at: &Place) -> usize {
        self.node(Op::Constant(vec![0.0], Ty::one()), path, 0, at)
    }
    fn system(&mut self, sys: &System, at: &Place) -> R<Ends> {
        let mut e = Ends::default();
        for (id, b) in &sys.blocks {
            let path = format!("{}/{}", at.path, plain_name(&b.name).replace('/', "//"));
            match b.get("Commented") {
                "off" | "" => self.block(*id, b, &path, sys, at, &mut e)?,
                how => {
                    let (i, o) = b.ports();
                    for k in 0..b.inputs() {
                        e.ins.insert((*id, k), vec![]);
                    }
                    for k in 0..o {
                        let n = if how == "through" && k < i { self.node(Op::Wire, &path, 1, at) } else { self.ground(&path, at) };
                        if !self.s.nodes[n].ins.is_empty() {
                            e.ins.insert((*id, k), vec![(n, 0)]);
                        }
                        e.outs.insert((*id, k), n);
                    }
                }
            }
        }
        for l in &sys.lines {
            let Some(&from) = e.outs.get(&l.from) else { continue };
            for (n, k) in e.ins.get(&l.to).into_iter().flatten() {
                self.s.nodes[*n].ins[*k] = from;
            }
        }
        for w in &sys.wires {
            self.phys.join((&at.path, w.a), (&at.path, w.b));
        }
        for ((id, k), n) in &e.outs {
            if let Some(b) = sys.blocks.get(id) {
                self.s.ports.push((format!("{}/{}", at.path, plain_name(&b.name).replace('/', "//")), *k, *n));
            }
        }
        for ((id, k), g) in &sys.signals {
            if let (true, Some(n)) = (g.log, e.outs.get(&(*id, *k))) {
                let path = format!("{}/{}", at.path, plain_name(&sys.blocks[id].name));
                self.s.stores.push((Stored { name: g.name.clone(), path, format: format!("{}", k + 1), ty: Ty::one(), data: vec![], to: To::Log }, *n));
            }
        }
        Ok(e)
    }
    /// Build what is inside a subsystem and connect its ports.
    fn inside(&mut self, id: u32, b: &Block, sub: &System, e: &mut Ends, inner: &Place) -> R<()> {
        let x = self.system(sub, inner)?;
        self.phys.border(id, sub, &inner.path);
        let (i, o) = b.ports();
        for (i, p) in sub.numbered("Inport").into_iter().enumerate() {
            // A port that is commented out leads nowhere.
            e.ins.insert((id, i), x.outs.get(&(p, 0)).filter(|n| !self.s.nodes[**n].ins.is_empty()).map_or(vec![], |n| vec![(*n, 0)]));
        }
        for (i, p) in sub.numbered("Outport").into_iter().enumerate() {
            let n = match x.ins.get(&(p, 0)).and_then(|v| v.first()) {
                Some(n) => n.0,
                None => self.ground(&inner.path, inner),
            };
            e.outs.insert((id, i), n);
        }
        let _ = (i, o);
        Ok(())
    }
    fn subsystem(&mut self, id: u32, b: &Block, sub: &System, path: &str, at: &Place, e: &mut Ends) -> R<()> {
        let first = |k: &str| sub.blocks.values().find(|b| b.kind == k && b.get("Commented") == "off");
        let ni = b.ports().0;
        let mut inner = Place { path: path.into(), top: false, ..at.clone() };
        if let Some(m) = &b.mask {
            let mut v = (*at.vars).clone();
            v.extend(m.workspace(self.it, &at.vars, path)?);
            inner.vars = Rc::new(v);
        }
        if b.on("Variant") {
            return self.variant(id, b, sub, e, &inner);
        }
        if b.served().is_some() {
            // It runs when it is called; its variables are known only now.
            if let Some(s) = self.servers.iter().find(|s| s.borrow().path == path) {
                s.borrow_mut().vars = (*inner.vars).clone();
            }
            return Ok(());
        }
        let controls = b.controls();
        let (en, tr, re) = (first("EnablePort"), first("TriggerPort"), first("ResetPort"));
        let action = first("ActionPort");
        let call = tr.is_some_and(|t| t.get("TriggerType") == "function-call");
        if en.is_some() || tr.is_some() || re.is_some() || action.is_some() {
            let op = Op::Gate {
                enable: en.is_some(),
                trigger: tr.map(|t| Edge::new(t.get("TriggerType"))),
                call,
                action: action.is_some(),
                fresh: en.is_some_and(|e| e.get("StatesWhenEnabling") == "reset") || action.is_some_and(|a| a.get("InitializeStates") == "reset"),
                reset: re.map(|r| Edge::new(r.get("ResetTriggerType"))),
            };
            let g = self.node(op, path, controls.len(), at);
            for i in 0..controls.len() {
                e.ins.insert((id, ni + i), vec![(g, i)]);
            }
            inner.gate = Some(g);
        }
        let own = inner.gate.filter(|g| Some(*g) != at.gate);
        if call {
            self.s.units.push(Unit { parent: at.unit, kind: Loop::Calls, path: path.into(), reset: false, gate: own, idle: false });
            inner.unit = Some(self.s.units.len() - 1);
        }
        let (fo, wh) = (first("ForIterator"), first("WhileIterator"));
        if let Some(q) = fo.or(wh) {
            let gate = if call { None } else { own };
            // The counting block fills in the kind once its node exists.
            self.s.units.push(Unit { parent: inner.unit, kind: Loop::Calls, path: path.into(), reset: q.get("ResetStates") == "reset", gate, idle: false });
            inner.unit = Some(self.s.units.len() - 1);
        }
        self.inside(id, b, sub, e, &inner)
    }
    /// Only the chosen subsystem of a variant is built.
    fn variant(&mut self, id: u32, b: &Block, sub: &System, e: &mut Ends, at: &Place) -> R<()> {
        let all: Vec<(&u32, &Block)> = sub.blocks.iter().filter(|x| ["SubSystem", "ModelReference"].contains(&x.1.kind.as_str()) && x.1.get("Commented") == "off").collect();
        let label = b.get("LabelModeActiveChoice");
        let mut pick = all.iter().find(|x| !label.is_empty() && (plain_name(&x.1.name) == plain_name(label) || x.1.get("VariantControl") == label)).copied();
        if pick.is_none() && label.is_empty() {
            for x in &all {
                let c = x.1.get("VariantControl").trim();
                if !c.is_empty() && !c.starts_with("(default") && eval_in(self.it, &at.vars, c).map_err(|e| from(&at.path, e))?.is_true()? {
                    pick = Some(*x);
                    break;
                }
            }
            pick = pick.or_else(|| all.iter().find(|x| x.1.get("VariantControl").starts_with("(default")).copied());
        }
        let Some((k, c)) = pick else { return err_id("Simulink:Variants:NoActive", format!("Error in '{}': no variant is active. Set LabelModeActiveChoice, or conditions of which one holds.", at.path)) };
        let mut x = Ends::default();
        self.block(*k, c, &format!("{}/{}", at.path, plain_name(&c.name)), sub, at, &mut x)?;
        self.phys.variant(id, sub, *k, c, &at.path);
        // Ports pair up by name, else by number.
        let pair = |kind: &str, i: usize, p: u32| -> usize {
            let n = plain_name(&sub.blocks[&p].name);
            let names: Vec<String> = c.sub.as_ref().map_or(vec![], |s| s.numbered(kind).iter().map(|q| plain_name(&s.blocks[q].name)).collect());
            names.iter().position(|q| *q == n).unwrap_or(i)
        };
        for (i, p) in sub.numbered("Inport").into_iter().enumerate() {
            e.ins.insert((id, i), x.ins.get(&(*k, pair("Inport", i, p))).cloned().unwrap_or_default());
        }
        for (i, p) in sub.numbered("Outport").into_iter().enumerate() {
            let n = match x.outs.get(&(*k, pair("Outport", i, p))) {
                Some(n) => *n,
                None => self.ground(&at.path, at),
            };
            e.outs.insert((id, i), n);
        }
        Ok(())
    }
    /// The output data type a block asks for. The best scaling for `v` replaces one left open.
    fn data_type(&mut self, b: &Block, vars: &Vars, path: &str, v: &[f64]) -> R<Option<(Class, Option<Fix>)>> {
        named_type(self.it, vars, b.get("OutDataTypeStr").trim(), path, v)
    }
    fn block(&mut self, id: u32, b: &Block, path: &str, sys: &System, place: &Place, e: &mut Ends) -> R<()> {
        let (mut ni, no) = b.ports();
        let k = b.kind.as_str();
        if k == "Chart" {
            ni = b.inputs();
        }
        let (top, parent) = (place.top, &place.path);
        if let (Some(l), None) = (&b.link, &b.sub) {
            if spec(k).is_none() {
                return err_id("Simulink:Libraries:MissingBlock", format!("Block '{path}' refers to '{l}', which was not found. Put the library file next to the model."));
            }
        }
        if k == "SubSystem" || b.sub.is_some() && spec(k).is_none() {
            let Some(sub) = &b.sub else { return Ok(()) };
            return self.subsystem(id, b, sub, path, place, e);
        }
        if k == "ModelReference" {
            let name = b.get("ModelName").trim_end_matches(".slx").trim_end_matches(".mdl").to_string();
            if self.models.contains(&name) {
                return err(format!("Error in '{path}': the model '{name}' contains itself."));
            }
            let m = commands::referenced(self.it, &name).map_err(|e| from(path, e))?;
            self.models.push(name);
            let mut own = workspace::vars(self.it, &m)?;
            let given = b.get("ParameterArgumentValues");
            if !given.trim().is_empty() {
                let v = eval_in(self.it, &place.vars, given).map_err(|e| from(path, e))?;
                workspace::arguments(&m, &v, &mut own).map_err(|e| from(path, e))?;
            }
            let mut c = Block::bare(&b.name, "SubSystem", (10.0, 10.0));
            c.sub = Some(m.root);
            // A model of its own sees its workspace and the base workspace, not the masks around it.
            let at = Place { vars: Rc::new(own), ..place.clone() };
            self.subsystem(id, &c, c.sub.as_ref().unwrap(), path, &at, e)?;
            self.models.pop();
            return Ok(());
        }
        let vars = place.vars.clone();
        if phys::part(k).is_some() {
            if k == "PMIOPort" {
                return Ok(());
            }
            if k == "TwoWayConnection" {
                let (i, o) = (self.node(Op::Wire, path, 1, place), self.node(Op::Wire, path, 1, place));
                e.ins.insert((id, 0), vec![(i, 0)]);
                e.outs.insert((id, 0), o);
                self.phys.link(parent, id, i, o, path);
                return Ok(());
            }
            if place.unit.is_some() || place.gate.is_some_and(|g| matches!(self.s.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
                return err(format!("Error in '{path}': physical blocks cannot be in a subsystem that is triggered, called or iterated."));
            }
            let n = match k {
                "SimulinkPSConverter" | "PSSimulinkConverter" => Some(self.node(Op::Wire, path, 1, place)),
                _ => None,
            };
            if let Some(n) = n {
                if ni > 0 { e.ins.insert((id, 0), vec![(n, 0)]) .map_or((), |_| ()) } else { e.outs.insert((id, 0), n).map_or((), |_| ()) }
            }
            let mut a = Args { it: self.it, b, path, vars: &vars };
            return self.phys.block(&mut a, parent, id, n, place.gate);
        }
        let mut a = Args { it: self.it, b, path, vars: &vars };
        // A mask on a single block gives its settings names.
        let own;
        if let Some(m) = &b.mask {
            let mut v = (*vars).clone();
            v.extend(m.workspace(a.it, &vars, path)?);
            own = v;
            a.vars = &own;
        }
        let (mut rate, mut made) = (Rate::Inherit, None);
        let mut formula: Option<(String, Vec<Value>)> = None;
        let op = match k {
            "EnablePort" | "TriggerPort" | "ActionPort" | "ResetPort" => return Ok(()),
            "GotoTagVisibility" => {
                self.scopes.push((b.get("GotoTag").into(), parent.clone()));
                return Ok(());
            }
            "Constant" => {
                let v = a.value("Value")?;
                let mut t = Ty::of(&v).map_err(|e| from(path, e))?;
                if b.on("VectorParams1D") && t.bus.is_none() && is_vector(&v.dims()) {
                    t.dims = vec![t.numel()];
                }
                let mut d = vec![0.0; t.len()];
                t.store(&v, &mut d);
                Op::Constant(d, t)
            }
            "Ground" => Op::Constant(vec![0.0], Ty::one()),
            "Step" => Op::Step { time: a.vec("Time")?, before: a.vec("Before")?, after: a.vec("After")? },
            "Ramp" => Op::Ramp { slope: a.vec("slope")?, start: a.vec("start")?, y0: a.vec("InitialOutput")? },
            "Sin" if ni == 1 => {
                let (g, c, w, p) = (a.vec("Amplitude")?, a.vec("Bias")?, a.vec("Frequency")?, a.vec("Phase")?);
                let n = [&g, &c, &w, &p].iter().map(|v| v.len()).max().unwrap();
                Op::Kernel(Box::new(Fun::new(move |u| each(None)(&[u[0], &Ty::wide(n)]), move |_, u, o| (0..o.len()).for_each(|k| o[k] = at(&g, k) * (at(&w, k) * u.at(0, k) + at(&p, k)).sin() + at(&c, k)))))
            }
            "Sin" => {
                Op::Sine { amp: a.vec("Amplitude")?, bias: a.vec("Bias")?, freq: a.vec("Frequency")?, phase: a.vec("Phase")? }
            }
            "DiscretePulseGenerator" if a.is("PulseType", "Time based") => {
                let (period, w) = (a.num("Period")?, a.num("PulseWidth")?);
                if !(period > 0.0 && period.is_finite() && (0.0..=100.0).contains(&w)) {
                    return a.fail("the period must be positive and the pulse width between 0 and 100.");
                }
                Op::Pulse { amp: a.vec("Amplitude")?, period, width: period * w / 100.0, delay: a.num("PhaseDelay")? }
            }
            "DiscretePulseGenerator" => {
                let ts = a.vec("SampleTime")?.first().copied().unwrap_or(0.0);
                if !(ts > 0.0 && ts.is_finite()) {
                    return a.fail("a sample based pulse needs a positive sample time.");
                }
                let (n, w, d) = (a.whole("Period", 1.0, 1e15)? as f64, a.whole("PulseWidth", 0.0, 1e15)? as f64, a.whole("PhaseDelay", 0.0, 1e15)? as f64);
                if w > n {
                    return a.fail("the pulse cannot be wider than the period.");
                }
                // Half a sample early, so that rounding of the time does not matter.
                Op::Pulse { amp: a.vec("Amplitude")?, period: n * ts, width: w * ts, delay: (d - 0.5) * ts }
            }
            "SignalGenerator" => {
                let (amp, f) = (a.num("Amplitude")?, a.num("Frequency")?);
                let freq = if b.get("Units") == "rad/sec" { f / std::f64::consts::TAU } else { f };
                match b.get("WaveForm") {
                    "square" => Op::Square { amp, freq },
                    "sawtooth" => Op::Sawtooth { amp, freq },
                    "random" => {
                        Op::Random { a: vec![-amp], b: vec![amp], normal: false, seed: vec![0.0] }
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
            "Clock" | "DigitalClock" => Op::Clock,
            "RandomNumber" => {
                let v = a.vec("Variance")?;
                if v.iter().any(|x| *x < 0.0) {
                    return a.fail("the variance must not be negative.");
                }
                Op::Random { a: a.vec("Mean")?, b: v.iter().map(|x| x.sqrt()).collect(), normal: true, seed: a.vec("Seed")? }
            }
            "UniformRandomNumber" => Op::Random { a: a.vec("Minimum")?, b: a.vec("Maximum")?, normal: false, seed: a.vec("Seed")? },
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
            "SignalBuilder" => {
                let v = a.value("Signals")?;
                let Value::Cell(c) = &v else { return a.fail("the signals must be a cell array of [times; values].") };
                for i in 0..no {
                    let t = c.data.get(i).and_then(|v| v.tensor().ok()).filter(|t| t.rows() == 2 && t.im.is_none());
                    let Some(t) = t else { return a.fail("each signal must be a matrix [times; values], one for each output.") };
                    let row = |r: usize| (0..t.cols()).map(|c| t.at(r, c)).collect::<Vec<_>>();
                    if row(0).windows(2).any(|w| !(w[1] >= w[0])) {
                        return a.fail("the times must not decrease.");
                    }
                    let mut n = Node::new(Op::Table { t: row(0), y: row(1), width: 1, after: 1 }, path, 0);
                    (n.gate, n.unit) = (place.gate, place.unit);
                    self.s.nodes.push(n);
                    e.outs.insert((id, i), self.s.nodes.len() - 1);
                }
                return Ok(());
            }
            "FromFile" | "FromSpreadsheet" => {
                let f = b.get("FileName").trim_matches('\'').to_string();
                let v = if k == "FromFile" { a.it.call("load", vec![f.as_str().into()], 1) } else { a.it.call("readmatrix", vec![f.as_str().into()], 1) }.map_err(|e| from(path, e))?.remove(0);
                let mut data = match &v {
                    Value::Struct(s) if k == "FromFile" => s.elems.data.first().and_then(|e| e.first()).cloned().unwrap_or(Value::empty()),
                    _ => v,
                };
                // A matrix in a MAT-file holds one signal in each row.
                if let (true, Value::Num(t)) = (k == "FromFile", &data) {
                    let (r, c) = (t.rows(), t.cols());
                    data = Tensor::new(vec![c, r], (0..r).flat_map(|i| (0..c).map(move |j| (i, j))).map(|(i, j)| t.at(i, j)).collect()).into();
                }
                let after = match b.get("ExtrapolationAfterLastDataPoint") {
                    "Hold last value" => 1,
                    "Ground value" => 2,
                    _ => 0,
                };
                let Some((t, y, width)) = time_table(&data) else { return a.fail(&format!("'{f}' does not hold times and values.")) };
                Op::Table { t, y, width, after }
            }
            "RepeatingSequenceInterpolated" => {
                let (t, y) = (a.vec("TimeValues")?, a.vec("OutValues")?);
                if t.len() != y.len() || t.len() < 2 || t.windows(2).any(|w| !(w[1] > w[0])) {
                    return a.fail("the time values must increase and match the output values.");
                }
                let how = b.get("LookUpMeth").to_string();
                let end = t[t.len() - 1];
                Op::Kernel(Box::new(Fun::new(|_| Ok(Ty::one()), move |c, _, o| {
                    let p = c.t - (c.t / end + 1e-9).floor() * end;
                    o[0] = look(&t, &y, p.max(0.0), &how);
                }).held(Held::Jumps)))
            }
            "RepeatingSequenceStair" => {
                let v = a.vec("OutValues")?;
                let n = v.len() as f64;
                Op::Kernel(Box::new(Disc::new(|_| Ok(Ty::one()), |_, _| Ok(vec![0.0]), move |_, _, d, o| o[0] = v[d[0] as usize], move |_, _, d, _| d[0] = (d[0] + 1.0) % n)))
            }
            "CounterFreeRunning" | "CounterLimited" => {
                let end = if k == "CounterLimited" { a.num("uplimit")? } else { 2f64.powi(a.whole("NumBits", 1.0, 52.0)? as i32) - 1.0 };
                let class = [Class::UInt8, Class::UInt16, Class::UInt32].into_iter().find(|c| c.int_range().unwrap().1 >= end).unwrap_or(Class::Double);
                Op::Kernel(Box::new(Disc::new(move |_| Ok(Ty::new(vec![1], class)), |_, _| Ok(vec![0.0]), |_, _, d, o| o[0] = d[0], move |_, _, d, _| d[0] = if d[0] >= end { 0.0 } else { d[0] + 1.0 })))
            }
            "BandLimitedNoise" => {
                let ts = a.num("Ts")?;
                if !(ts > 0.0) {
                    return a.fail("the sample time must be positive.");
                }
                let v = a.vec("Cov")?;
                Op::Random { a: vec![0.0], b: v.iter().map(|c| (c / ts).sqrt()).collect(), normal: true, seed: a.vec("seed")? }
            }
            "Inport" if top => {
                let d = a.vec("PortDimensions")?;
                let d: Vec<usize> = if d[0] < 1.0 { vec![1] } else { d.iter().map(|v| *v as usize).collect() };
                self.s.external.push(vec![0.0; d.iter().product()]);
                self.s.external_ty.push(Ty::new(d, Class::Double));
                Op::External { port: self.s.external.len() - 1 }
            }
            "Inport" | "From" | "Goto" | "SignalConversion" => Op::Wire,
            "DataStoreRead" => Op::Hold,
            "DataStoreWrite" => Op::Sink,
            "DataStoreMemory" => {
                let v = a.value("InitialValue")?;
                let t = Ty::of(&v).map_err(|e| from(path, e))?;
                let mut d = vec![0.0; t.len()];
                t.store(&v, &mut d);
                Op::Store(d, t)
            }
            "Outport" => Op::Out { reset: place.gate.is_some() && b.get("OutputWhenDisabled") == "reset", first: a.maybe("InitialOutput")? },
            "Merge" => Op::Merge { first: a.maybe("InitialOutput")?, gates: vec![] },
            "Scope" | "XYGraph" | "Display" | "ToWorkspace" | "ToFile" | "Terminator" | "Stop" => Op::Sink,
            "Integrator" => {
                let reset = Some(b.get("ExternalReset")).filter(|r| *r != "none").map(Edge::new);
                Op::Integrator { x0: a.vec("InitialCondition")?, reset, ic: b.get("InitialConditionSource") == "external", lim: a.limits()?, state: None }
            }
            "SecondOrderIntegrator" => {
                let mut lim = |on: &str, lo: &str, hi: &str| -> R<Option<(f64, f64)>> { Ok(if b.on(on) { Some((a.num(lo)?, a.num(hi)?)) } else { None }) };
                let (lx, lv) = (lim("LimitX", "LowerLimitX", "UpperLimitX")?, lim("LimitDXDT", "LowerLimitDXDT", "UpperLimitDXDT")?);
                Op::Kernel(Box::new(Second { x0: a.vec("ICX")?, v0: a.vec("ICDXDT")?, lx, lv, w: 1 }))
            }
            "Derivative" => Op::Derivative,
            "TransferFcn" => Op::Linear(realize(&a.vec("Numerator")?, &a.vec("Denominator")?, path)?),
            "ZeroPole" => {
                let (z, q, g) = (a.tensor("Zeros")?, a.tensor("Poles")?, a.num("Gain")?);
                let num: Vec<f64> = poly(&z).iter().map(|x| x * g).collect();
                Op::Linear(realize(&num, &poly(&q), path)?)
            }
            "StateSpace" => Op::Linear(a.linear()?),
            "LTISystem" | "AnalogFilterDesign" => super::addon::linear(&mut a, &mut rate)?,
            "PIDController" | "PIDController2DOF" | "DiscretePIDController" => Op::Kernel(Box::new(pid(&mut a)?)),
            "TransportDelay" => {
                let delay = a.num("DelayTime")?;
                if !(delay >= 0.0) {
                    return a.fail("the time delay must not be negative.");
                }
                Op::Transport { delay, y0: a.num("InitialOutput")? }
            }
            "VariableTransportDelay" => Op::Kernel(Box::new(Moving { max: a.num("MaximumDelay")?, y0: a.num("InitialOutput")?, d: vec![] })),
            "UnitDelay" => Op::Delay { n: 1, x0: a.vec("InitialCondition")? },
            "Delay" => {
                let x0 = a.vec("InitialCondition")?;
                let port = a.is("DelayLengthSource", "Input port");
                let n = if port { a.whole("DelayLengthUpperLimit", 0.0, 1e7)? } else { a.whole("DelayLength", 0.0, 1e7)? };
                match Some(b.get("ExternalReset")).filter(|r| !r.eq_ignore_ascii_case("none")) {
                    None if !port => Op::Delay { n, x0 },
                    r => Op::Kernel(Box::new(delay(n, x0, port, r.map(Edge::new)))),
                }
            }
            "Memory" => Op::Memory { x0: a.vec("InitialCondition")? },
            "ZeroOrderHold" => Op::Hold,
            "FirstOrderHold" => Op::Kernel(Box::new(Line1::default())),
            "RateTransition" => Op::Hold,
            "TappedDelay" => {
                let n = a.whole("NumDelays", 1.0, 1e6)?;
                let (x0, oldest, now) = (a.vec("vinit")?, a.is("DelayOrder", "Oldest"), b.on("includeCurrent"));
                Op::Kernel(Box::new(Disc::new(move |u| {
                    if u[0].len() != 1 { err("the input must be a scalar.") } else { Ok(u[0].like(vec![n + now as usize])) }
                }, move |_, _| spread(&x0, n), move |_, u, d, o| {
                    // The memory runs from oldest to newest.
                    o[..n].copy_from_slice(d);
                    if now {
                        o[n] = u.at(0, 0);
                    }
                    if !oldest {
                        o.reverse();
                    }
                }, |_, u, d, _| {
                    d.remove(0);
                    d.push(u.at(0, 0));
                }).feeds(now)))
            }
            "Difference" => {
                let x0 = a.vec("ICPrevInput")?;
                Op::Kernel(Box::new(Disc::new(each(None), move |t, _| spread(&x0, t.len()), |_, u, d, o| (0..o.len()).for_each(|k| o[k] = u.at(0, k) - d[k]), |_, u, d, _| (0..d.len()).for_each(|k| d[k] = u.at(0, k)))))
            }
            "DiscreteTransferFcn" | "DiscreteFilter" | "DiscreteFir" | "DiscreteZeroPole" => {
                let (l, x0) = filter_of(&mut a)?;
                Op::Kernel(Box::new(filter(l, x0)))
            }
            "DiscreteStateSpace" => Op::DiscreteLinear(a.linear()?),
            "DiscreteIntegrator" => {
                let m = b.get("IntegratorMethod");
                let method = if m.starts_with("Accum") { 3 } else if m.contains("Backward") { 1 } else if m.contains("Trap") { 2 } else { 0 };
                Op::Accumulate { k: a.num("gainval")?, method, x0: a.vec("InitialCondition")?, lim: a.limits()? }
            }
            "DiscreteDerivative" => {
                let (g, x0) = (a.vec("gainval")?, a.vec("ICPrevScaledInput")?);
                let h = g.clone();
                Op::Kernel(Box::new(Disc::new(each(None), move |t, _| spread(&x0, t.len()), move |c, u, d, o| (0..o.len()).for_each(|k| o[k] = at(&g, k) * u.at(0, k) / c.step() - d[k]), move |c, u, d, _| (0..d.len()).for_each(|k| d[k] = at(&h, k) * u.at(0, k) / c.step()))))
            }
            "Sum" => {
                let s = b.signs();
                let names: Vec<String> = (0..s.len()).map(|i| format!("u{i}")).collect();
                let body: String = s.iter().zip(&names).map(|(c, n)| format!("{c}{n}")).collect();
                if s.len() == 1 && a.is("CollapseMode", "Specified dimension") {
                    let d = a.whole("CollapseDim", 1.0, 32.0)?;
                    Op::Kernel(a.formula(&format!("@(u) {}sum(u,{d})", s[0]), vec![])?)
                } else {
                    formula = Some(if s.len() == 1 { (format!("@(u) {}sum(u(:))", s[0]), vec![]) } else { (format!("@({}) {body}", names.join(",")), vec![]) });
                    Op::Sum(s)
                }
            }
            "Gain" | "SliderGain" | "UnaryMinus" => {
                let m = if k == "Gain" { b.get("Multiplication") } else { "" };
                let t = match k {
                    "Gain" => a.tensor("Gain")?,
                    "SliderGain" => a.tensor("gain")?,
                    _ => Tensor::scalar(-1.0),
                };
                if t.re.is_empty() {
                    return a.fail("the gain must not be empty.");
                }
                let v: Value = t.clone().into();
                let f = if m == "Matrix(u*K)" { "@(u,k) u*k" } else if m.starts_with("Matrix") { "@(u,k) k*u" } else { "@(u,k) k.*u" };
                if t.im.is_some() || m == "Matrix(u*K)" {
                    Op::Kernel(a.formula(f, vec![v])?)
                } else {
                    formula = Some((f.into(), vec![v]));
                    Op::Gain(Tensor { class: Class::Double, ..t }, m.starts_with("Matrix"))
                }
            }
            "Product" => {
                let s = b.signs();
                let names: Vec<String> = (0..s.len()).map(|i| format!("u{i}")).collect();
                let matrix = a.is("Multiplication", "Matrix(*)");
                let mut body = String::new();
                for (c, n) in s.iter().zip(&names) {
                    body = match (body.is_empty(), matrix, c) {
                        (true, true, '/') => format!("inv({n})"),
                        (true, false, '/') => format!("1./{n}"),
                        (true, ..) => n.clone(),
                        (_, true, '/') => format!("{body}/{n}"),
                        (_, true, _) => format!("{body}*{n}"),
                        (_, _, '/') => format!("{body}./{n}"),
                        _ => format!("{body}.*{n}"),
                    };
                }
                let args = names.join(",");
                if matrix && s.len() == 1 && s[0] == '*' {
                    Op::Wire
                } else if matrix {
                    Op::Kernel(a.formula(&format!("@({args}) {body}"), vec![])?)
                } else if s.len() == 1 && s[0] == '*' && a.is("CollapseMode", "Specified dimension") {
                    let d = a.whole("CollapseDim", 1.0, 32.0)?;
                    Op::Kernel(a.formula(&format!("@(u) prod(u,{d})"), vec![])?)
                } else {
                    formula = Some((if s == ['*'] { "@(u0) prod(u0(:))".into() } else { format!("@({args}) {body}") }, vec![]));
                    Op::Product(s)
                }
            }
            "Abs" => {
                formula = Some(("@(u) abs(u)".into(), vec![]));
                Op::Map(f64::abs)
            }
            "Sqrt" => match b.get("Operator") {
                "signedSqrt" => Op::Map(|x| x.signum() * x.abs().sqrt()),
                "rSqrt" => Op::Map(|x| 1.0 / x.sqrt()),
                _ => {
                    formula = Some(("@(u) sqrt(u)".into(), vec![]));
                    Op::Map(f64::sqrt)
                }
            },
            "Signum" => Op::Jump(|x| if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { x }),
            "Rounding" => Op::Jump(map1(b.get("Operator")).unwrap_or(f64::floor)),
            "Bias" => {
                formula = Some(("@(u,k) u + k".into(), vec![a.value("Bias")?]));
                Op::Bias(a.vec("Bias")?)
            }
            "Math" | "Trigonometry" => {
                let o = b.get("Operator");
                formula = Some((match o {
                    "10^u" => "@(u) 10.^u".into(),
                    "magnitude^2" => "@(u) abs(u).^2".into(),
                    "square" => "@(u) u.^2".into(),
                    "reciprocal" => "@(u) 1./u".into(),
                    "pow" => "@(a,b) a.^b".into(),
                    "transpose" => "@(u) u.'".into(),
                    "hermitian" => "@(u) u'".into(),
                    _ => format!("@(u) {o}(u)"),
                }, vec![]));
                match o {
                    "pow" => Op::Map2(f64::powf),
                    "hypot" => Op::Map2(f64::hypot),
                    "atan2" => Op::Map2(f64::atan2),
                    "rem" => Op::Map2(|a, b| if b == 0.0 { f64::NAN } else { a % b }),
                    "mod" => Op::Map2(|a, b| if b == 0.0 { a } else { a - (a / b).floor() * b }),
                    "transpose" | "hermitian" => Op::Kernel(a.formula(&formula.take().unwrap().0, vec![])?),
                    "sincos" => Op::Kernel(Box::new(Fun::new(|u| { let t = each(None)(u)?; Ok(Ty::parts(vec![t.clone(), t])) }, |_, u, o| {
                        let n = o.len() / 2;
                        (0..n).for_each(|k| (o[k], o[n + k]) = u.at(0, k).sin_cos());
                    }))),
                    o => match map1(o) {
                        Some(f) => Op::Map(f),
                        None => return a.fail(&format!("the function '{o}' is not supported.")),
                    },
                }
            }
            "MinMax" => Op::MinMax(b.get("Function") == "max"),
            "DotProduct" => {
                formula = Some(("@(a,b) sum(conj(a(:)).*b(:))".into(), vec![]));
                Op::Dot
            }
            "SumOfElements" => {
                formula = Some(("@(u) sum(u(:))".into(), vec![]));
                Op::Sum(vec!['+'])
            }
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
            "Lookup_n-D" | "Interpolation_n-D" | "LookupNDDirect" | "PreLookup" | "LookupTableDynamic" => table(&mut a, ni)?,
            "Mux" => {
                let n: Vec<String> = (0..ni).map(|i| format!("reshape(u{i},[],1)")).collect();
                let args: Vec<String> = (0..ni).map(|i| format!("u{i}")).collect();
                formula = Some((format!("@({}) [{}]", args.join(","), n.join(";")), vec![]));
                Op::Mux
            }
            "Demux" => {
                let s = b.get("Outputs").trim().to_string();
                let want: Option<Vec<f64>> = if s.parse::<usize>().is_ok() { None } else { Some(a.vec("Outputs")?) };
                let p = path.to_string();
                Op::Kernel(Box::new(Fun::new(move |u| {
                    real(u)?;
                    let n = u[0].len();
                    let w: Vec<usize> = match &want {
                        None if n < no => return err_id("Simulink:Engine:Dimensions", format!("Error in '{p}': a signal of width {n} cannot be split into {no} parts.")),
                        // The first outputs take what does not divide evenly.
                        None => (0..no).map(|k| n / no + (k < n % no) as usize).collect(),
                        Some(v) => {
                            // One -1 stands for the rest.
                            let sum: f64 = v.iter().filter(|x| **x > 0.0).sum();
                            let w: Vec<usize> = v.iter().map(|x| if *x > 0.0 { *x as usize } else { n.saturating_sub(sum as usize) }).collect();
                            if w.iter().sum::<usize>() != n || w.contains(&0) {
                                return err_id("Simulink:Engine:Dimensions", format!("Error in '{p}': the widths of the outputs do not add up to {n}."));
                            }
                            w
                        }
                    };
                    Ok(Ty::parts(w.into_iter().map(|n| u[0].like(vec![n])).collect()))
                }, |_, u, o| o.copy_from_slice(u.u(0)))))
            }
            "Switch" => {
                let criterion = if b.get("Criteria").contains(">=") { 0 } else if b.get("Criteria").contains('>') { 1 } else { 2 };
                Op::Switch { criterion, threshold: a.vec("Threshold")? }
            }
            "MultiPortSwitch" => {
                let n = ni - 1 - a.is("DataPortForDefault", "Additional data port") as usize;
                let zero = b.get("DataPortOrder").starts_with("Zero") as usize;
                Op::Kernel(Box::new(Choose { n, zero, extra: ni - 1 > n, strict: a.is("DiagnosticForDefault", "Error") && ni - 1 == n }))
            }
            "ManualSwitch" => {
                let k = (b.get("sw") == "0") as usize;
                Op::Kernel(Box::new(Fun::new(move |u| Ok(u[k].clone()), move |_, u, o| o.copy_from_slice(u.u(k)))))
            }
            "Fcn" | "MATLABFcn" => {
                let s = b.get(if k == "Fcn" { "Expr" } else { "MATLABFcn" }).trim().to_string();
                let name = s.chars().all(|c| c.is_alphanumeric() || c == '_') && k == "MATLABFcn" && s != "u";
                let f = eval_in(a.it, a.vars, &if name { format!("@{s}") } else { format!("@(u) {s}") }).map_err(|e| from(path, e))?;
                Op::Kernel(Box::new(Calls::new(f, 1)))
            }
            "MATLABFunction" => {
                let src = b.get("Script");
                let mut f = Calls::new(crate::interp::function_from(src).map_err(|e| from(path, e))?, no);
                let names: Vec<&str> = b.get("ParameterNames").split([',', ' ']).filter(|n| !n.is_empty()).collect();
                for (i, n) in header(src).0.iter().enumerate().filter(|x| names.contains(&x.1.as_str())) {
                    f.fixed.push((i, eval_in(a.it, a.vars, n).map_err(|e| from(path, e))?));
                }
                f.keeps = src.contains("persistent");
                f.source = Some(src.into());
                Op::Kernel(Box::new(f))
            }
            "S-Function" | "M-S-Function" if sfun::compiled(a.it, b).is_some() => {
                let file = sfun::compiled(a.it, b).unwrap();
                let p = sfun::params(a.it, a.vars, b, path)?;
                let mut num = |n: &str| eval_in(a.it, &vec![], &self.s.config[n]).and_then(|v| v.scalar()).unwrap_or(0.0);
                let span = cfun::Span { stop: num("StopTime"), step: self.s.fixed().then(|| num("FixedStep")) };
                let (f, r, more) = cfun::block(a.it, &file, p, b, path, span)?;
                rate = r;
                // Nodes without an effect make the engine stop at the other rates too.
                for r in more {
                    let mut n = Node::new(Op::Sink, path, 0);
                    (n.gate, n.unit, n.rate) = (place.gate, place.unit, r);
                    self.s.nodes.push(n);
                }
                Op::Kernel(f)
            }
            "MATLABSystem" => {
                let class = b.get("System");
                let Some(c) = a.it.class(class).map_err(|e| from(path, e))?.filter(|c| c.is_a("matlab.System")) else { return a.fail(&format!("'{class}' is not a class derived from matlab.System.")) };
                let list = |p: &str, n: usize| (1..=n).map(|i| format!("{p}{i}")).collect::<Vec<_>>().join(",");
                let (u, y) = (list("u", ni), list("y", no));
                let comma = if ni > 0 { "," } else { "" };
                let src = format!("function [{y}] = step_({u}{comma}c, p)\npersistent o\nif isempty(o), o = feval(c); for k = 1:2:numel(p), o.(p{{k}}) = p{{k + 1}}; end, end\n[{y}] = step(o{comma}{u});\nend");
                let mut props = vec![];
                for (n, v) in b.params.iter().filter(|p| c.props.iter().any(|q| *q.name == *p.0)) {
                    props.push(n.as_str().into());
                    // Text settings of a class are not expressions.
                    props.push(match eval_in(a.it, a.vars, v) {
                        Err(e) if e.id == "RustLab:interrupt" => return Err(e),
                        r => r.unwrap_or(v.as_str().into()),
                    });
                }
                let mut f = Calls::new(crate::interp::function_from(&src).map_err(|e| from(path, e))?, no);
                f.fixed = vec![(usize::MAX, class.into()), (usize::MAX, Value::cell_row(props))];
                (f.keeps, f.source) = (true, Some(src));
                Op::Kernel(Box::new(f))
            }
            "S-Function" => {
                let (f, r) = sfun::level1(a.it, a.vars, b, path)?;
                rate = r;
                Op::Kernel(f)
            }
            "M-S-Function" => {
                let (f, r) = sfun::level2(a.it, a.vars, b, path)?;
                rate = r;
                Op::Kernel(f)
            }
            "Chart" if a.it.sim.loose.iter().any(|l| l.block == path) => return a.fail("a transition of the chart has no destination."),
            "Chart" => Op::Kernel(Box::new(chart::Machine::new(a.it, a.vars, b.get("Chart"), path, &Around { sub: b.sub.as_ref(), like: &self.like, servers: &self.servers }).map_err(|e| from(path, e))?)),
            "BusCreator" => {
                // Elements are named after the lines that lead here.
                let mut names: Vec<String> = vec![];
                for i in 0..ni {
                    let f = sys.lines.iter().find(|l| l.to == (id, i)).map(|l| l.from);
                    let own = f.and_then(|f| sys.signals.get(&f)).map(|g| g.name.clone()).filter(|n| !n.is_empty());
                    let taken = f.and_then(|f| Some((sys.blocks.get(&f.0)?, f.1))).filter(|b| b.0.kind == "BusSelector").and_then(|(b, k)| Some(split_top(b.get("OutputSignals")).get(k)?.rsplit('.').next()?.to_string()));
                    let mut n = own.or(taken).unwrap_or(format!("signal{}", i + 1));
                    if names.contains(&n) {
                        n = format!("signal{}", i + 1);
                    }
                    names.push(n);
                }
                Op::Kernel(Box::new(Fun::new(move |u| Ok(Ty::bus(names.iter().cloned().zip(u.iter().map(|t| (*t).clone())).collect())), |_, u, o| {
                    let mut k = 0;
                    for i in 0..u.len() {
                        o[k..k + u.u(i).len()].copy_from_slice(u.u(i));
                        k += u.u(i).len();
                    }
                })))
            }
            "BusSelector" | "BusAssignment" => {
                let names = split_top(b.get(if k == "BusSelector" { "OutputSignals" } else { "AssignedSignals" }));
                let find = |t: &Ty, n: &str| -> R<(usize, Ty)> {
                    if t.bus.is_none() {
                        return err("the input must be a bus.");
                    }
                    t.find(n).map(|x| (x.0, x.1.clone())).ok_or_else(|| MError::new("Simulink:Bus:Element", format!("the bus has no signal '{n}'. It has: {}.", t.bus.as_ref().unwrap().iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", "))))
                };
                let list = names.clone();
                if k == "BusSelector" {
                    let whole = b.on("OutputAsBus");
                    Op::Kernel(Box::new(Fun::new(move |u| {
                        let v = list.iter().map(|n| Ok((n.rsplit('.').next().unwrap().to_string(), find(u[0], n)?.1))).collect::<R<Vec<_>>>()?;
                        // One output is the signal itself.
                        Ok(if v.len() == 1 && !whole { v[0].1.clone() } else { Ty::bus(v) })
                    }, move |_, u, o| {
                        let mut k = 0;
                        for n in &names {
                            if let Some((at, t)) = u.ty(0).find(n) {
                                o[k..k + t.len()].copy_from_slice(&u.u(0)[at..at + t.len()]);
                                k += t.len();
                            }
                        }
                    })))
                } else {
                    Op::Kernel(Box::new(Fun::new(move |u| {
                        for (n, t) in list.iter().zip(&u[1..]) {
                            if find(u[0], n)?.1.len() != t.len() {
                                return err(format!("the new signal for '{n}' has another width."));
                            }
                        }
                        Ok(u[0].clone())
                    }, move |_, u, o| {
                        o.copy_from_slice(u.u(0));
                        for (i, n) in names.iter().enumerate() {
                            if let Some((at, t)) = u.ty(0).find(n) {
                                o[at..at + t.len()].copy_from_slice(u.u(i + 1));
                            }
                        }
                    })))
                }
            }
            "If" => {
                let mut list = vec![b.get("IfExpression").to_string()];
                list.extend(split_top(b.get("ElseIfExpressions")));
                let names: Vec<String> = (1..=ni).map(|i| format!("u{i}")).collect();
                let mut f = vec![];
                for s in &list {
                    f.push(Calls::formula(a.it, &format!("@({}) logical({s})", names.join(",")), vec![]).map_err(|e| from(path, e))?);
                }
                Op::Kernel(Box::new(Branch { tests: f, cases: vec![], n: no }))
            }
            "SwitchCase" => {
                let Value::Cell(c) = a.value("CaseConditions")? else { return a.fail("the cases must be a cell array such as {1,[2 3]}.") };
                let cases = c.data.iter().map(|v| v.tensor().map(|t| t.re.clone())).collect::<R<Vec<_>>>()?;
                Op::Kernel(Box::new(Branch { tests: vec![], cases, n: no }))
            }
            "ForIterator" | "WhileIterator" => {
                let max = if k == "ForIterator" { a.num("IterationLimit")? } else { a.num("MaxIters")? };
                let Some(u) = place.unit else { return a.fail("this block works inside a subsystem only.") };
                let count = self.s.nodes.len();
                self.s.units[u].kind = if k == "ForIterator" {
                    Loop::For { count, limit: (ni == 0).then_some(max), base: a.is("IndexMode", "One-based") as u8 as f64 }
                } else {
                    Loop::While { count, max, before: a.is("WhileBlockType", "while") }
                };
                Op::Count
            }
            "ArgIn" | "ArgOut" => return a.fail("an argument belongs into a Simulink Function block."),
            "FunctionCaller" => {
                let Some((name, ..)) = chart::head(b.get("FunctionPrototype")) else { return a.fail("the prototype must look like y = f(u).") };
                let Some(s) = self.servers.iter().find(|s| s.borrow().name == name) else { return err_id("Simulink:Functions:Missing", format!("Error in '{path}': there is no Simulink Function block with the function '{name}'.")) };
                Op::Kernel(Box::new(Client { s: s.clone(), n: no, done: false, tys: vec![] }))
            }
            "FunctionCallGenerator" => Op::Kernel(Box::new(Caller(a.num("numberOfIterations")?))),
            "AlgebraicConstraint" => Op::Constraint(a.vec("InitialGuess")?),
            k if aero::shows(k) => Op::Sink,
            k if aero::def(k).is_some() => {
                let m = aero::make(&mut a, aero::def(k).unwrap(), &mut rate)?;
                made = Some((m.late, m.order));
                Op::Kernel(m.main)
            }
            _ => match other(&mut a, ni)? {
                Some(k) => Op::Kernel(k),
                None => return err_id("Simulink:Engine:Unsupported", format!("Block '{path}' of type '{k}' is not supported.")),
            },
        };
        let timed = k == "DiscretePulseGenerator" && b.get("PulseType") == "Time based";
        let period = ["SampleTime", "tsamp", "samptime", "sample_time", "OutPortSampleTime"].into_iter().find(|n| spec(k).is_some_and(|s| s.params.iter().any(|p| p.name == *n)) && !timed).or((["BandLimitedNoise", "FirstOrderHold"].contains(&k)).then_some("Ts"));
        if let Some(n) = period {
            let text = b.get(n).trim().to_string();
            if !text.is_empty() {
                let v = a.vec(n)?;
                rate = match v[0] {
                    x if x > 0.0 && x.is_finite() => Rate::Every(x, v.get(1).copied().unwrap_or(0.0)),
                    x if x == 0.0 && k == "Sin" => Rate::Continuous,
                    x if x == -1.0 => Rate::Inherit,
                    x if x == 0.0 && matches!(k, "MATLABFunction" | "Chart" | "RateTransition" | "Step" | "SignalGenerator" | "FromWorkspace" | "FromFile" | "FromSpreadsheet" | "Constant") => Rate::Inherit,
                    x if x == f64::INFINITY && matches!(k, "Constant" | "ImageFromFile" | "ImageFromWorkspace") => Rate::Inherit,
                    _ => return a.fail("the sample time must be positive, or -1 to inherit it."),
                };
            }
        }
        if k == "Clock" {
            rate = Rate::Continuous;
        }
        if matches!(&op, Op::Random { .. }) && k == "SignalGenerator" && rate == Rate::Inherit {
            rate = Rate::Every(0.1, 0.0);
        }
        let src = self.s.keep.then(|| Rc::new((b.clone(), a.vars.clone())));
        let kind = self.data_type(b, &vars, path, if let Op::Constant(v, _) = &op { v } else { &[] })?;
        let n = self.node(op, path, ni, place);
        let nd = &mut self.s.nodes[n];
        (nd.rate, nd.formula) = (rate, formula);
        nd.src = src;
        let round: fn(f64) -> f64 = match b.get("RndMeth") {
            "Ceiling" => f64::ceil,
            "Convergent" => |x: f64| x.round_ties_even(),
            "Nearest" => |x: f64| (x + 0.5).floor(),
            "Round" => f64::round,
            "Zero" | "Simplest" => f64::trunc,
            _ => f64::floor,
        };
        // Parameters go to the nearest number of the type.
        nd.how = if k == "Constant" { (true, f64::round) } else { (b.on("SaturateOnIntegerOverflow"), round) };
        let same = matches!(b.get("OutDataTypeStr"), "Inherit: Same as input" | "Inherit: Same as first input");
        let stored = k == "DataTypeConversion" && b.get("ConvertRealWorld").starts_with("Stored");
        nd.fit = kind.or(same.then_some((Class::Double, None))).map(|(class, fix)| Fit { class, fix, saturate: nd.how.0, round: nd.how.1, same, stored });
        for i in 0..ni {
            e.ins.insert((id, i), vec![(n, i)]);
        }
        let stored = |name: &str, format: &str, to: To| Stored { name: name.into(), path: path.into(), format: format.into(), ty: Ty::one(), data: vec![], to };
        match k {
            // The outside connects to this wire.
            "Inport" if !top => self.s.nodes[n].ins = vec![OPEN_INPUT],
            "Goto" => self.gotos.push((b.get("GotoTag").into(), parent.clone(), b.get("TagVisibility").into(), n)),
            "From" => {
                self.s.nodes[n].ins = vec![OPEN_INPUT];
                self.froms.push((b.get("GotoTag").into(), parent.clone(), n));
            }
            "DataStoreMemory" => {
                self.stores.push((b.get("DataStoreName").into(), parent.clone(), n));
                (self.s.nodes[n].gate, self.s.nodes[n].unit) = (None, None);
            }
            "DataStoreRead" | "DataStoreWrite" => {
                if k == "DataStoreRead" {
                    self.s.nodes[n].ins = vec![OPEN_INPUT];
                }
                self.users.push((b.get("DataStoreName").into(), parent.clone(), n, 0, k == "DataStoreWrite"));
            }
            "Chart" => {
                let Op::Kernel(m) = &self.s.nodes[n].op else { unreachable!() };
                for name in m.stores() {
                    self.users.push((name, parent.clone(), n, self.s.nodes[n].ins.len(), false));
                    self.s.nodes[n].ins.push(OPEN_INPUT);
                }
            }
            "Scope" | "XYGraph" => {
                self.s.scopes.push(ScopeAt { path: path.into(), ins: vec![n] });
                if b.on("OpenAtSimulationStart") {
                    self.s.open.push(path.into());
                }
            }
            "Display" => self.s.displays.push((path.into(), n)),
            "ToWorkspace" => self.s.stores.push((stored(b.get("VariableName"), b.get("SaveFormat"), To::Variable), n)),
            "ToFile" => self.s.stores.push((stored(b.get("MatrixName"), b.get("SaveFormat"), To::File(b.get("Filename").trim_matches('\'').into())), n)),
            "Stop" => self.s.stops.push(n),
            k if aero::shows(k) => self.s.displays.push((path.into(), n)),
            _ => {}
        }
        if let Some((late, order)) = made.filter(|m| m.1.len() > 1) {
            // Outputs that need the inputs at once come from a node of their own, which also gets the others.
            let mut from = [n; 2];
            if let Some(f) = late {
                from[1] = self.node(Op::Kernel(f), path, ni + 1, place);
                self.s.nodes[from[1]].ins[ni] = n;
                self.s.nodes[from[1]].src = self.s.nodes[n].src.clone();
                for i in 0..ni {
                    e.ins.get_mut(&(id, i)).unwrap().push((from[1], i));
                }
            }
            for (i, (late, part)) in order.into_iter().enumerate() {
                let q = self.node(Op::Slice(part), path, 1, place);
                self.s.nodes[q].ins[0] = from[late as usize];
                e.outs.insert((id, i), q);
            }
            return Ok(());
        }
        if k == "Integrator" && no == 2 {
            let q = self.node(Op::StatePort(n), path, 0, place);
            self.s.nodes[q].rate = Rate::Continuous;
            if let Op::Integrator { state, .. } = &mut self.s.nodes[n].op {
                *state = Some(q);
            }
            e.outs.insert((id, 1), q);
        } else if no > 1 || k == "Chart" || k == "If" || k == "SwitchCase" || k == "Demux" {
            for i in 0..no {
                let q = self.node(Op::Slice(i), path, 1, place);
                self.s.nodes[q].ins[0] = n;
                e.outs.insert((id, i), q);
            }
            return Ok(());
        }
        if no > 0 {
            e.outs.insert((id, 0), n);
        }
        Ok(())
    }
}
/// The type that a name such as `int8` or an expression such as `fixdt(1,16,4)` stands for; none if it is inherited.
pub(super) fn named_type(it: &mut Interp, vars: &Vars, s: &str, path: &str, v: &[f64]) -> R<Option<(Class, Option<Fix>)>> {
    if s.is_empty() || s.starts_with("Inherit") || s.starts_with("Bus:") {
        return Ok(None);
    }
    if s == "boolean" {
        return Ok(Some((Class::Logical, None)));
    }
    if let Some(c) = Class::from_name(s).filter(|c| *c != Class::Char) {
        return Ok(Some((c, None)));
    }
    // An expression, a variable, or the plain name of a type.
    let r = eval_in(it, vars, &format!("typespec_({s})")).or_else(|e| eval_in(it, vars, &format!("typespec_('{}')", s.replace('\'', "''"))).map_err(|_| e));
    let r = match r {
        Ok(r) => r,
        Err(e) if e.id == "RustLab:interrupt" => return Err(e),
        Err(e) => return err_id("Simulink:DataType:Invalid", format!("Error in '{path}': invalid data type '{s}'. {}", e.msg)),
    };
    if r.is_text() {
        return Ok(Class::from_name(&r.str()?).map(|c| (c, None)));
    }
    let q = r.tensor()?.re.clone();
    let mut f = Fix { signed: q[0] != 0.0, bits: q[1] as u32, slope: q[2], bias: q[3] };
    if f.slope == 0.0 {
        let top = v.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        let mut e = if top > 0.0 && top.is_finite() { top.log2().floor() as i32 + 1 + f.signed as i32 - f.bits as i32 } else { 0 };
        // Rounding may carry into one more bit.
        if e != 0 && (top / 2f64.powi(e)).round() > f.range().1 {
            e += 1;
        }
        f.slope = 2f64.powi(e);
    }
    if f.slope == 1.0 && f.bias == 0.0 {
        if let Some(c) = Class::from_name(&format!("{}int{}", if f.signed { "" } else { "u" }, f.bits)) {
            return Ok(Some((c, None)));
        }
    }
    Ok(Some((Class::Double, Some(f))))
}
fn map1(o: &str) -> Option<fn(f64) -> f64> {
    Some(match o {
        "exp" => f64::exp,
        "log" => f64::ln,
        "10^u" => |x| 10f64.powf(x),
        "log10" => f64::log10,
        "square" | "magnitude^2" => |x| x * x,
        "conj" => |x| x,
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
        "asinh" => f64::asinh,
        "acosh" => f64::acosh,
        "atanh" => f64::atanh,
        "floor" => f64::floor,
        "ceil" => f64::ceil,
        "round" => f64::round,
        "fix" => f64::trunc,
        _ => return None,
    })
}
/// Interpolation by the names the lookup blocks use for it.
pub(super) fn look(x: &[f64], y: &[f64], u: f64, how: &str) -> f64 {
    let n = x.len();
    let i = x.partition_point(|v| *v <= u);
    match how {
        "Use Input Below" => y[i.saturating_sub(1)],
        "Use Input Above" => y[if i > 0 && x[i - 1] == u { i - 1 } else { i.min(n - 1) }],
        "Use Input Nearest" => y[if i == 0 { 0 } else if i >= n || u - x[i - 1] < x[i] - u { i - 1 } else { i }],
        h => interp1(x, y, u, h != "Interpolation-Extrapolation"),
    }
}
pub(super) fn pid(a: &mut Args) -> R<Pid> {
    let b = a.b;
    let kind = b.get("Controller");
    let discrete = b.get("TimeDomain").starts_with("Discrete");
    let share = |m: &str| if m.contains("Backward") { 1.0 } else if m.contains("Trap") { 0.5 } else { 0.0 };
    let part = |c: char| kind.contains(c) as u8 as f64;
    let p = a.num("P")?;
    // In the ideal form P multiplies all three parts.
    let all = if b.get("Form") == "Ideal" { p } else { 1.0 };
    let (i, d) = (if part('I') > 0.0 { a.num("I")? * all } else { 0.0 }, if part('D') > 0.0 { a.num("D")? * all } else { 0.0 });
    let n = if b.on("UseFilter") { Some(if d != 0.0 { a.num("N")? } else { 0.0 }) } else { None };
    if n.is_none() && !discrete && d != 0.0 {
        return a.fail("a continuous derivative needs its filter. Turn on UseFilter and choose a large N.");
    }
    let lim = a.limits()?;
    let mode = b.get("AntiWindupMode");
    Ok(Pid {
        two: if b.kind == "PIDController2DOF" { Some((a.num("b")?, a.num("c")?)) } else { None },
        p: if kind == "I" { 0.0 } else { p },
        i,
        d,
        n,
        x0: (a.num("InitialConditionForIntegrator")?, a.num("InitialConditionForFilter")?),
        reset: Some(b.get("ExternalReset")).filter(|r| *r != "none").map(Edge::new),
        lim: lim.map(|l| (l.0[0], l.1[0])),
        clamp: mode == "clamping",
        kb: if mode == "back-calculation" { a.num("Kb")? } else { 0.0 },
        kt: if b.on("TrackingMode") { Some(a.num("Kt")?) } else { None },
        discrete,
        im: if discrete { share(b.get("IntegratorMethod")) } else { 0.0 },
        fm: if discrete { share(b.get("FilterMethod")) } else { 0.0 },
        ..Default::default()
    })
}
/// A delay whose length comes from a port, or that starts anew on a signal.
fn delay(n: usize, x0: Vec<f64>, port: bool, reset: Option<Edge>) -> Disc {
    let at = 1 + port as usize;
    // Memory: samples from oldest to newest, then the initial value, then the last trigger.
    let anew = move |u: &In, d: &[f64]| reset.is_some_and(|e| e.hit(d[d.len() - 1], u.at(at, 0)) && !(d[d.len() - 1].is_nan() && e != Edge::Level));
    Disc::new(|u| Ok(u[0].clone()), move |t, _| {
        let w = t.len();
        let one = spread(&x0, w).or_else(|e| if x0.len() == n * w { Ok(x0[..w].to_vec()) } else { Err(e) })?;
        let mut d: Vec<f64> = if x0.len() == n * w && n > 0 { x0.clone() } else { (0..n).flat_map(|_| one.clone()).collect() };
        d.extend(one);
        d.push(f64::NAN);
        Ok(d)
    }, move |_, u, d, o| {
        let w = o.len();
        let k = if port { u.at(1, 0).max(0.0).min(n as f64) as usize } else { n };
        for j in 0..w {
            o[j] = if k == 0 { u.at(0, j) } else if anew(u, d) { d[n * w + j] } else { d[(n - k) * w + j] };
        }
    }, move |_, u, d, o| {
        let w = o.len();
        if anew(u, d) {
            for k in 0..n * w {
                d[k] = d[n * w + k % w];
            }
        }
        if n > 0 {
            d.drain(..w);
            let new: Vec<f64> = (0..w).map(|j| u.at(0, j)).collect();
            d.splice((n - 1) * w..(n - 1) * w, new);
        }
        if reset.is_some() {
            *d.last_mut().unwrap() = u.at(at, 0);
        }
    })
}
/// Matrices and initial states of a discrete filter block.
pub(super) fn filter_of(a: &mut Args) -> R<(Lin, Vec<f64>)> {
    let (num, den, x0) = match a.b.kind.as_str() {
        "DiscreteTransferFcn" => (a.vec("Numerator")?, a.vec("Denominator")?, vec![0.0]),
        "DiscreteZeroPole" => {
            let g = a.num("Gain")?;
            (poly(&a.tensor("Zeros")?).iter().map(|x| x * g).collect(), poly(&a.tensor("Poles")?), vec![0.0])
        }
        "DiscreteFir" => {
            let c = a.vec("Coefficients")?;
            let mut d = vec![0.0; c.len()];
            d[0] = 1.0;
            (c, d, a.vec("InitialStates")?)
        }
        _ => {
            // Powers of 1/z: fill the shorter one so both start at the same power of z.
            let (mut n, mut d) = (a.vec("Numerator")?, a.vec("Denominator")?);
            let m = n.len().max(d.len());
            n.resize(m, 0.0);
            d.resize(m, 0.0);
            (n, d, a.vec("InitialStates")?)
        }
    };
    Ok((realize(&num, &den, a.path)?, x0))
}
/// A discrete filter that treats each element of its input as a channel.
fn filter(l: Lin, x0: Vec<f64>) -> Disc {
    let n = l.a.rows();
    let l = Rc::new(l);
    let feeds = l.d.re[0] != 0.0;
    let m = l.clone();
    Disc::new(each(None), move |t, _| {
        let w = t.len();
        Ok(if x0.len() == n && n > 0 { (0..w).flat_map(|_| x0.clone()).collect() } else { spread(&x0, n * w)? })
    }, move |_, u, d, o| {
        for (k, o) in o.iter_mut().enumerate() {
            *o = l.d.re[0] * u.at(0, k) + (0..n).map(|j| l.c.re[j] * d[k * n + j]).sum::<f64>();
        }
    }, move |_, u, d, o| {
        for k in 0..o.len() {
            let x = &d[k * n..(k + 1) * n];
            let new: Vec<f64> = (0..n).map(|i| m.b.re[i] * u.at(0, k) + (0..n).map(|j| m.a.re[i + j * n] * x[j]).sum::<f64>()).collect();
            d[k * n..(k + 1) * n].copy_from_slice(&new);
        }
    }).feeds(feeds)
}
/// The line through the last two samples.
#[derive(Default)]
struct Line1 {
    t: f64,
    a: Vec<f64>,
    slope: Vec<f64>,
    begun: bool,
}
impl Kernel for Line1 {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        u[0].map(|t| each(None)(&[t])).transpose()
    }
    fn prepare(&mut self, _: &mut Interp, o: &Ty, _: &[&Ty]) -> R<()> {
        (self.a, self.slope) = (vec![0.0; o.len()], vec![0.0; o.len()]);
        Ok(())
    }
    fn init(&mut self, _: &mut [f64]) {
        self.begun = false;
        self.slope.fill(0.0);
    }
    fn held(&self) -> Held {
        Held::Smooth
    }
    fn always(&self) -> bool {
        true
    }
    fn sampled(&self) -> bool {
        true
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        for k in 0..o.len() {
            o[k] = if c.major && c.hit { u.at(0, k) } else { self.a[k] + self.slope[k] * (c.t - self.t) };
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        if c.hit {
            for k in 0..self.a.len() {
                let v = u.at(0, k);
                self.slope[k] = if self.begun { (v - self.a[k]) / (c.t - self.t) } else { 0.0 };
                self.a[k] = v;
            }
            (self.t, self.begun) = (c.t, true);
        }
        Ok(())
    }
}
/// Collect the Simulink Function blocks below `s`.
fn serving(s: &System, path: &str, like: &Model, o: &mut Vec<Shared>) -> R<()> {
    for b in s.blocks.values().filter(|b| b.get("Commented") == "off" || b.get("Commented").is_empty()) {
        let Some(x) = &b.sub else { continue };
        let p = format!("{path}/{}", plain_name(&b.name).replace('/', "//"));
        let Some(n) = b.served() else {
            serving(x, &p, like, o)?;
            continue;
        };
        if o.iter().any(|s| s.borrow().name == n) {
            return err_id("Simulink:Functions:Twice", format!("Error in '{p}': there is another Simulink Function block with the function '{n}'."));
        }
        o.push(Server::new(b, n, &p, &vec![], like)?);
    }
    Ok(())
}
/// Calls a Simulink Function block.
struct Client {
    s: Shared,
    n: usize,
    /// It was called at this step.
    done: bool,
    tys: Vec<Ty>,
}
impl Kernel for Client {
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let Some(u) = u.iter().copied().collect::<Option<Vec<&Ty>>>() else { return Ok(None) };
        let u = u.iter().map(|t| Ty::of(&t.value(&vec![0.0; t.len()]))).collect::<R<Vec<_>>>()?;
        self.tys = Server::types(&self.s, it, &u)?;
        if self.tys.len() != self.n {
            return err(format!("the function '{}' has {} outputs, but the prototype {}.", self.s.borrow().name, self.tys.len(), self.n));
        }
        Ok(Some(match &self.tys[..] {
            [t] => t.clone(),
            v => Ty::parts(v.to_vec()),
        }))
    }
    fn sampled(&self) -> bool {
        true
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        if !c.major {
            return Ok(());
        }
        if std::mem::replace(&mut self.done, true) {
            return err("a call of a Simulink function cannot be part of an algebraic loop.");
        }
        let args: Vec<Value> = (0..u.len()).map(|k| u.value(k)).collect();
        let mut k = 0;
        for (v, t) in Server::call(&self.s, c.it, c.t, &args)?.iter().zip(&self.tys) {
            t.store(v, &mut o[k..k + t.len()]);
            k += t.len();
        }
        Ok(())
    }
    fn commit(&mut self, _: &mut Ctx, _: &In, _: &[f64], _: &[f64]) -> R<()> {
        self.done = false;
        Ok(())
    }
    fn init(&mut self, _: &mut [f64]) {
        self.done = false;
    }
}
/// Calls function-call subsystems at its sample times.
struct Caller(f64);
impl Kernel for Caller {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(Some(Ty::one()))
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn always(&self) -> bool {
        true
    }
    fn output(&mut self, c: &mut Ctx, _: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        o[0] = if c.hit { self.0 } else { 0.0 };
        Ok(())
    }
}
/// Multiport switch.
struct Choose {
    n: usize,
    zero: usize,
    extra: bool,
    strict: bool,
}
impl Kernel for Choose {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        if u[0].is_some_and(|t| t.len() != 1) {
            return err_id("Simulink:Engine:Dimensions", "the control port needs a scalar input.");
        }
        let v: Vec<&Ty> = u[1..].iter().flatten().copied().collect();
        if v.iter().any(|t| t.bus.is_some() || t.complex) {
            return Ok(v.first().map(|t| (*t).clone()));
        }
        let d = joint(&v)?;
        let done = u.iter().all(|t| t.is_some());
        Ok((done || d.iter().product::<usize>() > 1).then(|| Ty::new(d, joint_class(v.iter().copied()))))
    }
    fn output(&mut self, _: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        let c = u.at(0, 0).trunc() + self.zero as f64;
        let k = if (1.0..=self.n as f64).contains(&c) {
            c as usize
        } else if self.extra {
            self.n + 1
        } else if self.strict {
            return err(format!("the control input is {}, but there are {} data ports.", crate::format::g(u.at(0, 0), 6), self.n));
        } else {
            self.n
        };
        (0..o.len()).for_each(|i| o[i] = u.at(k, i));
        Ok(())
    }
}
/// If and Switch Case: one output is on.
struct Branch {
    tests: Vec<Calls>,
    cases: Vec<Vec<f64>>,
    n: usize,
}
impl Kernel for Branch {
    fn calls(&self) -> Vec<&Calls> {
        self.tests.iter().collect()
    }
    fn ty(&mut self, it: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        for t in &mut self.tests {
            if t.ty(it, u)?.is_none() {
                return Ok(None);
            }
        }
        Ok(Some(Ty::parts(vec![Ty::one(); self.n])))
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        if !c.major {
            return Ok(());
        }
        let mut hit = None;
        for (i, t) in self.tests.iter_mut().enumerate() {
            let mut v = [0.0];
            t.output(c, u, x, &mut v)?;
            if v[0] != 0.0 {
                hit = Some(i);
                break;
            }
        }
        if self.tests.is_empty() {
            let v = u.at(0, 0).trunc();
            hit = self.cases.iter().position(|c| c.contains(&v));
        }
        o.fill(0.0);
        // The output after the listed ones is for everything else.
        let k = hit.unwrap_or(self.tests.len().max(self.cases.len()));
        if k < o.len() {
            o[k] = 1.0;
        }
        Ok(())
    }
}
