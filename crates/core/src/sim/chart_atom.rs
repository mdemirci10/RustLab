//! Parts of charts that are blocks of their own: atomic subcharts, put in their places
//! before the chart runs, and subsystems that are called like functions.
use super::chart::{word, Chart, Data, Kind, Scope, State, Tells};
use super::kernel::Ty;
use super::mask::Vars;
use super::{engine, Block, Model, System};
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::rc::Rc;

/// A chart in one piece, with the subsystems that its functions call.
pub struct Whole {
    pub c: Chart,
    pub calls: Vec<(usize, Block)>,
}
/// Put the insides of atomic subcharts where they belong. What they share with the chart
/// around them stays in the `map` of their state, where names are looked up.
pub fn whole(c: &Chart, sub: Option<&System>, depth: usize) -> R<Whole> {
    let mut o = Whole { c: c.clone(), calls: vec![] };
    if depth > 20 {
        return err("Atomic subcharts are nested too deeply.");
    }
    let block = |i: usize, what: &str| {
        let n = c.path(i);
        let b = sub.and_then(|s| s.blocks.values().find(|b| b.name == n));
        let b = b.ok_or_else(|| MError::new("Stateflow:atomic", format!("The inside of the {what} '{n}' is missing.")))?;
        match &b.link {
            Some(l) if b.sub.is_none() && b.kind != "Chart" => err_id("Simulink:Libraries:MissingBlock", format!("The {what} '{n}' refers to '{l}', which was not found. Put the library file next to the model.")),
            _ => Ok(b),
        }
    };
    for (i, s) in c.states.iter().enumerate() {
        if s.kind == Kind::Diagram {
            o.calls.push((i, block(i, "Simulink function")?.clone()));
        }
        if !s.atom {
            continue;
        }
        let what = if s.kind == Kind::Box { "atomic box" } else { "atomic subchart" };
        let (n, b) = (c.path(i), block(i, what)?);
        let in_ = |m: String| MError::new("Stateflow:atomic", format!("In the {what} '{n}': {m}"));
        if b.kind != "Chart" {
            return Err(in_("its block is not a chart.".into()));
        }
        let own = Chart::parse(b.get("Chart")).map_err(|e| in_(e.msg))?;
        let w = whole(&own, b.sub.as_ref(), depth + 1).map_err(|e| in_(e.msg))?;
        if own.c != c.c {
            return Err(in_("its action language is not that of the chart around it.".into()));
        }
        if own.continuous && !c.continuous {
            return Err(in_("it runs together with the solver, but the chart around it does not.".into()));
        }
        let at = o.c.states.len();
        let up = |p: Option<usize>| Some(p.map_or(i, |p| p + at));
        o.c.states[i].parallel = own.parallel;
        for d in w.c.data {
            // Those that stand for something outside need no place of their own.
            let shared = d.owner.is_none() && matches!(d.scope, Scope::Input | Scope::Output | Scope::EventIn | Scope::EventOut | Scope::Parameter | Scope::Store) && !d.told();
            if shared {
                let m = &mut o.c.states[i].map;
                if !m.iter().any(|m| m.0 == d.name) {
                    m.push((d.name.clone(), d.name));
                }
                continue;
            }
            if d.told() && d.owner.is_none() {
                return Err(in_(format!("the output '{}' for the active state belongs into the chart around it.", d.name)));
            }
            o.c.data.push(Data { owner: up(d.owner), active: d.active.map(|a| a + at), ..d });
        }
        if let Some(m) = s.map.iter().find(|m| !own.data.iter().any(|d| d.owner.is_none() && d.name == m.0)) {
            return Err(in_(format!("it has no input, output or parameter named '{}'.", m.0)));
        }
        let kinds: Vec<(String, Scope)> = own.data.iter().filter(|d| d.owner.is_none()).map(|d| (d.name.clone(), d.scope)).collect();
        for (a, b) in o.c.states[i].map.clone() {
            let scope = kinds.iter().find(|k| k.0 == a).map(|k| k.1);
            let known = |n: &str| c.data.iter().any(|d| d.name == *n && within(c, i, d.owner));
            if known(&b) || matches!(scope, Some(Scope::Input)) && !word(&b) {
                continue;
            }
            if scope == Some(Scope::Store) && b == a {
                o.c.data.push(Data::new(&a, Scope::Store, ""));
                continue;
            }
            if scope == Some(Scope::Parameter) {
                // A value from the workspace.
                o.c.states[i].map.retain(|m| m.0 != a);
                o.c.data.push(Data { owner: Some(i), tells: Tells::Own, ..Data::new(&a, Scope::Parameter, &b) });
                continue;
            }
            return Err(in_(format!("the {} '{a}' stands for '{b}', which is not in the chart around it. Map it to something else.", scope.map_or("name", |s| s.word()))));
        }
        o.calls.extend(w.calls.into_iter().map(|(k, b)| (k + at, b)));
        o.c.states.extend(w.c.states.into_iter().map(|s| State { parent: up(s.parent), ..s }));
        o.c.trans.extend(w.c.trans.into_iter().map(|t| super::chart::Trans { from: t.from.map(|f| f + at), to: t.to + at, parent: up(t.parent), ..t }));
    }
    Ok(o)
}
/// Whether data of `owner` are seen from around the state `i`.
fn within(c: &Chart, i: usize, owner: Option<usize>) -> bool {
    owner.is_none_or(|o| c.states[i].parent.is_some_and(|p| c.within(p, o)))
}

/// What a chart finds around it when it is built.
pub struct Around<'a> {
    /// The insides of its own block.
    pub sub: Option<&'a System>,
    /// Settings for the subsystems it calls.
    pub like: &'a Model,
    /// Simulink Function blocks of the model.
    pub servers: &'a [Shared],
}
/// A subsystem that runs when it is called.
pub struct Server {
    pub name: String,
    pub path: String,
    m: Model,
    pub vars: Vars,
    pub ins: Vec<String>,
    pub outs: Vec<String>,
    sim: Option<(engine::Sim, Vec<Ty>, Vec<Ty>)>,
    x: Vec<f64>,
    busy: bool,
    building: bool,
}
pub type Shared = Rc<RefCell<Server>>;
impl Server {
    pub fn new(b: &Block, name: &str, path: &str, vars: &Vars, like: &Model) -> R<Shared> {
        let mut m = Model { root: b.sub.clone().unwrap_or_default(), ..like.clone() };
        let bad = |t: &str| err_id("Simulink:Functions:Server", format!("Error in '{path}': {t}"));
        // Arguments of Simulink Function blocks are ports to us.
        let args = m.root.blocks.values().any(|b| b.kind.starts_with("Arg"));
        if args && m.root.count("Inport") + m.root.count("Outport") > 0 {
            return bad("a Simulink function with ports besides its arguments is not supported.");
        }
        for k in m.root.blocks.iter().filter(|b| b.1.kind == "TriggerPort").map(|b| *b.0).collect::<Vec<_>>() {
            m.root.remove(k);
        }
        for b in m.root.blocks.values_mut() {
            let (n, k) = match b.kind.as_str() {
                "ArgIn" => (b.get("ArgumentName").to_string(), "Inport"),
                "ArgOut" => (b.get("ArgumentName").to_string(), "Outport"),
                _ => continue,
            };
            let port = b.get("Port").to_string();
            (b.kind, b.name, b.params) = (k.into(), n, vec![("Port".into(), port)]);
        }
        let names = |k: &str| m.root.numbered(k).iter().map(|i| super::plain_name(&m.root.blocks[i].name)).collect::<Vec<_>>();
        let (ins, outs) = (names("Inport"), names("Outport"));
        Ok(Rc::new(RefCell::new(Server { name: name.into(), path: path.into(), vars: vars.clone(), ins, outs, m, sim: None, x: vec![], busy: false, building: false })))
    }
    /// Back to its first states.
    pub fn reset(&mut self) {
        if let Some((s, ..)) = &mut self.sim {
            self.x = s.begin();
        }
    }
    /// Get ready for arguments of these types; tells those of the outputs.
    pub fn types(me: &Shared, it: &mut Interp, u: &[Ty]) -> R<Vec<Ty>> {
        let (m, path, vars) = {
            let mut s = me.borrow_mut();
            let s = &mut *s;
            if let Some((_, i, o)) = &s.sim {
                if i[..] == *u {
                    return Ok(o.clone());
                }
                return err_id("Simulink:Functions:Types", format!("The Simulink function '{}' is called with arguments of different sizes or types.", s.name));
            }
            if u.len() != s.ins.len() {
                return err_id("Simulink:Functions:Arguments", format!("The Simulink function '{}' takes {} arguments, not {}.", s.name, s.ins.len(), u.len()));
            }
            if std::mem::replace(&mut s.building, true) {
                return err_id("Simulink:Functions:Recursion", format!("The Simulink function '{}' must not call itself.", s.name));
            }
            (s.m.clone(), s.path.clone(), s.vars.clone())
        };
        // Others may be asked for their types meanwhile, so nothing is borrowed.
        let r = engine::Sim::callable(it, &m, &path, &vars, u);
        let mut s = me.borrow_mut();
        s.building = false;
        let (sim, out) = r?;
        s.sim = Some((sim, u.to_vec(), out.clone()));
        s.reset();
        Ok(out)
    }
    pub fn call(me: &Shared, it: &mut Interp, t: f64, args: &[Value]) -> R<Vec<Value>> {
        let Ok(mut s) = me.try_borrow_mut() else { return err_id("Simulink:Functions:Recursion", "A Simulink function must not call itself.") };
        if std::mem::replace(&mut s.busy, true) {
            return err_id("Simulink:Functions:Recursion", format!("The Simulink function '{}' must not call itself.", s.name));
        }
        drop(s);
        let r = Server::work(me, it, t, args);
        me.borrow_mut().busy = false;
        r
    }
    fn work(me: &Shared, it: &mut Interp, t: f64, args: &[Value]) -> R<Vec<Value>> {
        let tys = args.iter().map(Ty::of).collect::<R<Vec<_>>>()?;
        Server::types(me, it, &tys)?;
        // It may call others, but nobody calls it meanwhile.
        let (mut sim, mut x) = {
            let mut s = me.borrow_mut();
            (s.sim.take().unwrap(), std::mem::take(&mut s.x))
        };
        for ((a, t), u) in args.iter().zip(&tys).zip(&mut sim.0.external) {
            t.store(a, u);
        }
        let r = sim.0.once(it, t, &mut x);
        let out = sim.0.outs.iter().zip(&sim.2).map(|(n, t)| t.value(&sim.0.y[*n])).collect();
        let mut s = me.borrow_mut();
        (s.sim, s.x) = (Some(sim), x);
        r.map(|_| out)
    }
}
