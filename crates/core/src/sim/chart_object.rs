//! Charts for programs: what `Stateflow.State`, `Stateflow.Transition` and the other classes read and change.
//!
//! An object is the path of its block and the number it has in the chart; 0 is the chart itself.
use super::chart::{label, Chart, Data, Form, Kind, Rules, Scope, State, Trans};
use super::store::numbers;
use crate::interp::Interp;
use crate::value::*;

/// A transition made by a program that does not lead anywhere yet.
#[derive(Clone)]
pub struct Loose {
    pub block: String,
    id: u32,
    from: Option<u32>,
    parent: Option<u32>,
    label: String,
    /// Start, middle and end, and the hours the ends were put at.
    pts: [Option<[f64; 2]>; 3],
    hours: [Option<f64>; 2],
}
#[derive(Clone, Copy, PartialEq)]
enum Thing {
    Chart,
    State(usize),
    Trans(usize),
    Data(usize),
    Loose(usize),
}
const SCOPES: [(&str, Scope); 7] = [("Input", Scope::Input), ("Output", Scope::Output), ("Local", Scope::Local), ("Constant", Scope::Constant), ("Parameter", Scope::Parameter), ("Temporary", Scope::Temp), ("Data Store Memory", Scope::Store)];
const EVENTS: [(&str, Scope); 3] = [("Input", Scope::EventIn), ("Output", Scope::EventOut), ("Local", Scope::EventLocal)];
const EDGES: [(&str, &str); 4] = [("Rising", "rising"), ("Falling", "falling"), ("Either", "either"), ("Function call", "call")];

fn bad<T>(m: String) -> R<T> {
    err_id("Stateflow:object", m)
}
fn on(v: &Value) -> R<bool> {
    match v {
        v if v.is_char() => Ok(["on", "true", "1"].contains(&v.str()?.to_lowercase().as_str())),
        v => v.is_true(),
    }
}
fn point(v: &Value) -> R<[f64; 2]> {
    match v.tensor()?.re[..] {
        [x, y] if x.is_finite() && y.is_finite() => Ok([x, y]),
        _ => bad("A place must be two numbers, [x y].".into()),
    }
}
fn pair(p: [f64; 2]) -> Value {
    Tensor::row(p.to_vec()).into()
}
/// The point of a border at an hour of the clock, seen from the middle.
fn at_hour(r: [f64; 4], round: bool, h: f64) -> [f64; 2] {
    let (s, c) = (h / 12.0 * std::f64::consts::TAU).sin_cos();
    let n = if round { 2.0 } else { 2.0 * s.abs().max(c.abs()) };
    [r[0] + r[2] * (0.5 + s / n), r[1] + r[3] * (0.5 - c / n)]
}
fn hour(r: [f64; 4], p: [f64; 2]) -> f64 {
    let (x, y) = ((p[0] - r[0]) / r[2].max(1e-9) - 0.5, (p[1] - r[1]) / r[3].max(1e-9) - 0.5);
    let h = x.atan2(-y).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU * 12.0;
    (h * 1e6).round() / 1e6 % 12.0
}
/// Give everything a number of its own; tells whether something had none.
fn numbered(c: &mut Chart, more: u32) -> bool {
    let mut used = std::collections::BTreeSet::new();
    let mut all: Vec<&mut u32> = c.states.iter_mut().map(|s| &mut s.id).chain(c.trans.iter_mut().map(|t| &mut t.id)).chain(c.data.iter_mut().map(|d| &mut d.id)).collect();
    let mut top = all.iter().map(|i| **i).fold(more, u32::max);
    let mut new = false;
    for i in &mut all {
        if **i == 0 || !used.insert(**i) {
            top += 1;
            **i = top;
            used.insert(top);
            new = true;
        }
    }
    new
}
fn class_of(c: &Chart, t: Thing) -> &'static str {
    match t {
        Thing::Chart => match c.form { Form::Diagram => "Chart", Form::States => "StateTransitionTableChart", Form::Truth => "TruthTableChart" },
        Thing::State(i) => match (c.states[i].kind, c.states[i].atom) {
            (Kind::State, false) => "State",
            (Kind::State, true) => "AtomicSubchart",
            (Kind::Box, false) => "Box",
            (Kind::Box, true) => "AtomicBox",
            (Kind::Junction | Kind::History, _) => "Junction",
            (Kind::Flow, _) => "Function",
            (Kind::Matlab, _) => "EMFunction",
            (Kind::Table, _) => "TruthTable",
            (Kind::Diagram, _) => "SimulinkFunction",
        },
        Thing::Trans(_) | Thing::Loose(_) => "Transition",
        Thing::Data(i) => if c.data[i].scope.event() { "Event" } else { "Data" },
    }
}
fn free(c: &Chart, stem: &str) -> String {
    (0..).map(|i| if i == 0 { stem.to_string() } else { format!("{stem}{i}") }).find(|n| c.states.iter().all(|s| s.name != *n) && c.data.iter().all(|d| d.name != *n)).unwrap()
}
/// The innermost state around both ends owns a transition.
fn owned(c: &mut Chart, k: usize) {
    let (t, inner) = (c.trans[k].clone(), c.inner(k));
    let up = match t.from {
        None => c.states[t.to].parent,
        Some(f) if inner && c.within(t.to, f) => Some(f),
        Some(f) => {
            let mut up = c.states[f].parent;
            while up.is_some_and(|u| !c.within(t.to, u)) {
                up = c.states[up.unwrap()].parent;
            }
            up
        }
    };
    if up != t.parent {
        let p = t.pts.map(|_| c.curve(k));
        c.trans[k].parent = up;
        let o = c.base(up);
        c.trans[k].pts = p.map(|p| std::array::from_fn(|j| p[j / 2][j % 2] - o[j % 2]));
    }
}
/// A state belongs to the smallest one that it lies in.
fn nest(c: &mut Chart, i: usize) {
    let holds = |a: [f64; 4], b: [f64; 4]| a[0] <= b[0] && a[1] <= b[1] && a[0] + a[2] >= b[0] + b[2] && a[1] + a[3] >= b[1] + b[3] && a != b;
    let sheet = c.sheet(c.states[i].parent);
    for j in 0..c.states.len() {
        // The one that moved, and what may lie inside it now.
        let r = c.rect(j);
        if j != i && !(c.states[j].parent == c.states[i].parent && holds(c.rect(i), r)) {
            continue;
        }
        let round = c.states[j].kind == Kind::Junction;
        let fits = |k: usize| match c.states[k].kind {
            Kind::State | Kind::Box => !c.states[k].sub && !c.states[k].atom,
            Kind::Flow => round,
            _ => false,
        };
        let area = |k: &usize| c.rect(*k)[2] * c.rect(*k)[3];
        let up = (0..c.states.len()).filter(|k| !c.within(*k, j) && fits(*k) && c.sheet(c.states[*k].parent) == sheet && holds(c.rect(*k), r)).min_by(|a, b| area(a).total_cmp(&area(b))).or(sheet);
        if up == c.states[j].parent {
            continue;
        }
        let o = c.base(up);
        c.states[j].parent = up;
        if let Some(p) = &mut c.states[j].pos {
            (p[0], p[1]) = (r[0] - o[0], r[1] - o[1]);
        }
        for k in 0..c.trans.len() {
            let t = &c.trans[k];
            if c.within(t.to, j) || t.from.is_some_and(|f| c.within(f, j)) {
                owned(c, k);
            }
        }
    }
}
/// `{'a','b'; ...}` for a table with rows of texts.
fn grid(rows: Vec<Vec<String>>) -> Value {
    let (m, n) = (rows.len(), rows.iter().map(Vec::len).max().unwrap_or(0));
    let data = (0..n).flat_map(|j| rows.iter().map(move |r| Value::from(r.get(j).map_or("", |s| s)))).collect();
    Arr { dims: vec![m, n].into(), data }.into()
}
fn rows(v: &Value) -> R<Vec<Vec<String>>> {
    let Value::Cell(c) = v else { return bad("A truth table is given as a cell array of texts.".into()) };
    let (m, w) = (c.dims.first().copied().unwrap_or(0), v.str_list()?);
    Ok((0..m).map(|i| w.iter().skip(i).step_by(m).cloned().collect()).collect())
}

struct Desk<'a> {
    c: &'a mut Chart,
    loose: &'a mut Vec<Loose>,
    block: &'a str,
}
impl Desk<'_> {
    fn thing(&self, id: u32) -> R<Thing> {
        if id == 0 {
            return Ok(Thing::Chart);
        }
        let c = &self.c;
        c.states.iter().position(|s| s.id == id).map(Thing::State)
            .or(c.trans.iter().position(|t| t.id == id).map(Thing::Trans))
            .or(c.data.iter().position(|d| d.id == id).map(Thing::Data))
            .or(self.loose.iter().position(|l| l.block == self.block && l.id == id).map(Thing::Loose))
            .ok_or_else(|| MError::new("MATLAB:class:InvalidHandle", "Invalid or deleted object."))
    }
    fn id(&self, i: Option<usize>) -> f64 {
        i.map_or(0.0, |i| self.c.states[i].id as f64)
    }
    fn up(&self, t: Thing) -> Option<f64> {
        match t {
            Thing::Chart => None,
            Thing::State(i) => Some(self.id(self.c.states[i].parent)),
            Thing::Trans(k) => Some(self.id(self.c.trans[k].parent)),
            Thing::Data(i) => Some(self.id(self.c.data[i].owner)),
            Thing::Loose(i) => Some(self.loose[i].parent.unwrap_or(0) as f64),
        }
    }
    fn state(&self, v: &Value) -> R<Option<usize>> {
        let n = if v.is_empty() { 0.0 } else { v.scalar()? };
        if n == 0.0 {
            return Ok(None);
        }
        match self.thing(n as u32)? {
            Thing::State(i) if !self.c.states[i].kind.func() && self.c.states[i].kind != Kind::Box => Ok(Some(i)),
            _ => bad("A transition connects states and junctions.".into()),
        }
    }
    fn get(&self, t: Thing, p: &str) -> R<Option<Value>> {
        let c = &*self.c;
        let onoff = |b: bool| Value::from(b);
        let and = |b: bool| Value::from(if b { "PARALLEL_AND" } else { "EXCLUSIVE_OR" });
        Ok(Some(match (t, p) {
            (Thing::Chart, "Name") => super::plain_name(self.block.rsplit('/').next().unwrap_or("")).as_str().into(),
            (Thing::Chart, "Path") => self.block.into(),
            (Thing::Chart, "Decomposition") => and(c.parallel),
            (Thing::Chart, "ActionLanguage") => if c.c { "C" } else { "MATLAB" }.into(),
            (Thing::Chart, "ExecuteAtInitialization") => onoff(c.initialize),
            (Thing::Chart, "ChartUpdate" | "UpdateMethod") => if c.continuous { "CONTINUOUS" } else { "INHERITED" }.into(),
            (Thing::Chart, "StateMachineType") => "Classic".into(),
            (Thing::State(i), _) => {
                let s = &c.states[i];
                let r = c.rect(i);
                match (s.kind, p) {
                    (Kind::Junction | Kind::History, "Position") => StructArr::from_pairs(vec![("Center", pair([r[0] + 7.0, r[1] + 7.0])), ("Radius", 7.0.into())]).into(),
                    (Kind::Junction | Kind::History, "Type") => if s.kind == Kind::History { "HISTORY" } else { "CONNECTIVE" }.into(),
                    (_, "Position") => Tensor::row(r.to_vec()).into(),
                    (_, "Name") => s.name.as_str().into(),
                    (k, "LabelString") if !k.round() => super::chart_file::label_of(s).as_str().into(),
                    (Kind::Matlab, "Script") => s.code.as_str().into(),
                    (Kind::Table, "ConditionTable") => {
                        let r = Rules::read(&s.code);
                        let mut v: Vec<Vec<String>> = r.conds.iter().map(|(c, a)| [String::new(), c.clone()].into_iter().chain(a.iter().map(char::to_string)).collect()).collect();
                        v.push(["", ""].map(String::from).into_iter().chain(r.picks.iter().map(|p| p.replace('+', ","))).collect());
                        grid(v)
                    }
                    (Kind::Table, "ActionTable") => grid(Rules::read(&s.code).acts.into_iter().map(|(k, a)| vec![String::new(), format!("{k}: {a}")]).collect()),
                    (Kind::State, "Decomposition") => and(s.parallel),
                    (Kind::State, "Type") => if c.is_parallel(s.parent) { "AND" } else { "OR" }.into(),
                    (Kind::State, "ExecutionOrder") => if c.is_parallel(s.parent) { c.kids(s.parent).filter(|j| c.states[*j].kind == Kind::State).position(|j| j == i).unwrap() as f64 + 1.0 } else { 0.0 }.into(),
                    (Kind::State, "EntryAction") => s.entry.as_str().into(),
                    (Kind::State, "DuringAction") => s.during.as_str().into(),
                    (Kind::State, "ExitAction") => s.exit.as_str().into(),
                    (k, "IsSubchart") if !k.round() => onoff(s.sub),
                    _ => return Ok(None),
                }
            }
            (Thing::Trans(k), _) => {
                let t = &c.trans[k];
                let v = c.curve(k);
                let (ev, cond, ca, ta) = label(&t.label)?;
                match p {
                    "LabelString" => t.label.as_str().into(),
                    "Source" => self.id(t.from).into(),
                    "Destination" => self.id(Some(t.to)).into(),
                    "SourceOClock" => t.from.map_or(0.0, |f| hour(c.rect(f), v[0])).into(),
                    "DestinationOClock" => hour(c.rect(t.to), v[2]).into(),
                    "SourceEndpoint" | "SourceEndPoint" => pair(v[0]),
                    "MidPoint" => pair(v[1]),
                    "DestinationEndpoint" | "DestinationEndPoint" => pair(v[2]),
                    "ExecutionOrder" => (c.group(k).iter().position(|j| *j == k).unwrap() as f64 + 1.0).into(),
                    "Trigger" => ev.as_str().into(),
                    "Condition" => cond.as_str().into(),
                    "ConditionAction" => ca.as_str().into(),
                    "TransitionAction" => ta.as_str().into(),
                    _ => return Ok(None),
                }
            }
            (Thing::Loose(i), _) => {
                let l = &self.loose[i];
                match p {
                    "LabelString" => l.label.as_str().into(),
                    "Source" => (l.from.unwrap_or(0) as f64).into(),
                    "Destination" => 0.0.into(),
                    "SourceOClock" => l.hours[0].unwrap_or(0.0).into(),
                    "DestinationOClock" => l.hours[1].unwrap_or(0.0).into(),
                    "SourceEndpoint" | "SourceEndPoint" => pair(l.pts[0].unwrap_or_default()),
                    "MidPoint" => pair(l.pts[1].unwrap_or_default()),
                    "DestinationEndpoint" | "DestinationEndPoint" => pair(l.pts[2].unwrap_or_default()),
                    _ => return Ok(None),
                }
            }
            (Thing::Data(i), _) => {
                let d = &c.data[i];
                let port = || (c.data.iter().filter(|x| x.owner == d.owner && x.scope == d.scope).position(|x| x.id == d.id).unwrap() as f64 + 1.0).into();
                match p {
                    "Name" => d.name.as_str().into(),
                    "Scope" => SCOPES.iter().chain(&EVENTS).find(|s| s.1 == d.scope).unwrap().0.into(),
                    "Port" => if matches!(d.scope, Scope::Input | Scope::Output | Scope::EventIn | Scope::EventOut) { port() } else { Value::from(0.0) },
                    "Trigger" if d.scope.event() => match d.init.as_str() {
                        "output" | "call" => "Function call",
                        "output either" => "Either",
                        "local" => "",
                        e => EDGES.iter().find(|x| x.1 == e).map_or("Rising", |x| x.0),
                    }.into(),
                    _ if d.scope.event() => return Ok(None),
                    "DataType" => if d.ty.is_empty() { "Inherit: Same as Simulink" } else { &d.ty }.into(),
                    "UpdateMethod" => if d.continuous { "Continuous" } else { "Discrete" }.into(),
                    "Props" => StructArr::from_pairs(vec![
                        ("InitialValue", d.init.as_str().into()),
                        ("Array", StructArr::from_pairs(vec![("Size", d.size.as_str().into()), ("FirstIndex", d.first.to_string().as_str().into())]).into()),
                    ]).into(),
                    _ => return Ok(None),
                }
            }
            _ => return Ok(None),
        }))
    }
    /// Change a setting; false if there is none of this name.
    fn set(&mut self, t: Thing, p: &str, v: &Value) -> R<bool> {
        let parallel = |v: &Value| -> R<bool> {
            match v.str()?.as_str() {
                "PARALLEL_AND" => Ok(true),
                "EXCLUSIVE_OR" => Ok(false),
                s => bad(format!("The decomposition is EXCLUSIVE_OR or PARALLEL_AND, not '{s}'.")),
            }
        };
        match (t, p) {
            (Thing::Chart, "Decomposition") => self.c.parallel = parallel(v)?,
            (Thing::Chart, "ActionLanguage") => self.c.c = match v.str()?.as_str() { "C" => true, "MATLAB" => false, s => return bad(format!("The action language is MATLAB or C, not '{s}'.")) },
            (Thing::Chart, "ExecuteAtInitialization") => self.c.initialize = on(v)?,
            (Thing::Chart, "ChartUpdate" | "UpdateMethod") => self.c.continuous = match v.str()?.to_uppercase().as_str() { "CONTINUOUS" => true, "INHERITED" => false, s => return bad(format!("The update method '{s}' is not supported here; set the sample time of the block instead.")) },
            (Thing::State(i), _) => return self.set_state(i, p, v),
            (Thing::Trans(k), "LabelString") => {
                let l = v.str()?;
                label(&l)?;
                self.c.trans[k].label = if l.trim() == "?" { String::new() } else { l.trim().into() };
            }
            (Thing::Trans(k), "Source") => {
                self.c.trans[k].from = self.state(v)?;
                self.c.trans[k].pts = None;
                owned(self.c, k);
            }
            (Thing::Trans(k), "Destination") => {
                self.c.trans[k].to = match self.state(v)? { Some(s) => s, None => return bad("A transition needs a destination; delete it instead.".into()) };
                self.c.trans[k].pts = None;
                owned(self.c, k);
            }
            (Thing::Trans(k), "ExecutionOrder") => {
                let g = self.c.group(k);
                let (n, at) = (v.scalar()?, g.iter().position(|j| *j == k).unwrap());
                if n < 1.0 || n > g.len() as f64 || n.fract() != 0.0 {
                    return bad(format!("The execution order must be from 1 to {}.", g.len()));
                }
                let mut o: Vec<Trans> = g.iter().map(|j| self.c.trans[*j].clone()).collect();
                let x = o.remove(at);
                o.insert(n as usize - 1, x);
                g.into_iter().zip(o).for_each(|(j, t)| self.c.trans[j] = t);
            }
            (Thing::Trans(k), _) => {
                let Some(at) = end(p) else { return Ok(false) };
                let mut q = self.c.curve(k);
                let t = &self.c.trans[k];
                let s = if at == 0 { t.from } else { Some(t.to) };
                q[at] = if p.ends_with("Clock") {
                    let Some(s) = s else { return bad("A default transition has no source.".into()) };
                    at_hour(self.c.rect(s), self.c.states[s].kind.round(), v.scalar()?)
                } else {
                    point(v)?
                };
                if at != 1 {
                    q[1] = [(q[0][0] + q[2][0]) / 2.0, (q[0][1] + q[2][1]) / 2.0];
                }
                let o = self.c.base(t.parent);
                self.c.trans[k].pts = Some(std::array::from_fn(|j| q[j / 2][j % 2] - o[j % 2]));
            }
            (Thing::Loose(i), _) => {
                let to = if p == "Destination" { self.state(v)? } else { None };
                let from = if p == "Source" { self.state(v)?.map(|s| self.c.states[s].id) } else { None };
                let l = &mut self.loose[i];
                match p {
                    "LabelString" => {
                        l.label = v.str()?;
                        label(&l.label)?;
                    }
                    "Source" => l.from = from,
                    "Destination" => if let Some(to) = to {
                        let l = self.loose.remove(i);
                        return self.land(l, to).map(|_| true);
                    },
                    _ => match end(p) {
                        Some(at) if p.ends_with("Clock") => l.hours[at / 2] = Some(v.scalar()?),
                        Some(at) => l.pts[at] = Some(point(v)?),
                        None => return Ok(false),
                    },
                }
            }
            (Thing::Data(i), _) => return self.set_data(i, p, v),
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// A transition that got its destination.
    fn land(&mut self, l: Loose, to: usize) -> R<()> {
        let from = match l.from {
            Some(f) => Some(self.c.states.iter().position(|s| s.id == f).ok_or_else(|| MError::new("Stateflow:object", "The source of the transition was deleted."))?),
            None => None,
        };
        let k = self.c.trans.len();
        self.c.trans.push(Trans { from, to, label: l.label, id: l.id, parent: self.c.states[to].parent, ..Default::default() });
        owned(self.c, k);
        for (at, n) in [(0, "SourceEndpoint"), (2, "DestinationEndpoint"), (1, "MidPoint")] {
            // The ends of a transition lie on its states, whatever was said before.
            if let Some(p) = l.pts[at].filter(|_| at == 1 || at == 0 && from.is_none()) {
                self.set(Thing::Trans(k), n, &pair(p))?;
            }
        }
        for (h, n) in l.hours.iter().zip(["SourceOClock", "DestinationOClock"]) {
            if let Some(h) = h.filter(|_| from.is_some() || n.starts_with('D')) {
                self.set(Thing::Trans(k), n, &h.into())?;
            }
        }
        Ok(())
    }
    fn set_state(&mut self, i: usize, p: &str, v: &Value) -> R<bool> {
        let kind = self.c.states[i].kind;
        match (kind, p) {
            (Kind::Junction | Kind::History, "Position") => {
                let Value::Struct(s) = v else { return bad("The position of a junction has the fields Center and Radius.".into()) };
                let q = point(s.get("Center").unwrap_or(&Value::empty()))?;
                let o = self.c.base(self.c.states[i].parent);
                self.c.states[i].pos = Some([q[0] - 7.0 - o[0], q[1] - 7.0 - o[1], 14.0, 14.0]);
                nest(self.c, i);
            }
            (Kind::Junction | Kind::History, "Type") => self.c.states[i].kind = match v.str()?.as_str() { "HISTORY" => Kind::History, "CONNECTIVE" => Kind::Junction, s => return bad(format!("A junction is CONNECTIVE or HISTORY, not '{s}'.")) },
            (_, "Position") => {
                let [x, y, w, h] = v.tensor()?.re[..] else { return bad("A position must be [left top width height].".into()) };
                if !(w > 0.0 && h > 0.0 && x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite()) {
                    return bad("A position must be [left top width height].".into());
                }
                let o = self.c.base(self.c.states[i].parent);
                self.c.states[i].pos = Some([x - o[0], y - o[1], w, h]);
                // Lines at its border run elsewhere now.
                self.c.trans.iter_mut().filter(|t| t.from == Some(i) || t.to == i).for_each(|t| t.pts = None);
                nest(self.c, i);
            }
            (k, "Name") if !k.func() => self.c.states[i].name = v.str()?,
            (k, "Name" | "LabelString") if k.func() => {
                let t = v.str()?;
                let h = if p == "Name" { self.c.states[i].head.replacen(&self.c.states[i].name, &t, 1) } else { t.trim().to_string() };
                let Some((name, ..)) = super::chart::head(&h) else { return bad(format!("'{h}' is not the head of a function, such as y = f(x).")) };
                let s = &mut self.c.states[i];
                if k == Kind::Matlab {
                    s.code = s.code.replacen(&s.head, &h, 1);
                }
                (s.name, s.head) = (name, h);
                self.c.complete(i);
            }
            (Kind::State | Kind::Box, "LabelString") => {
                let t = v.str()?;
                let (n, body) = t.trim_start().split_once(['\n', '/']).unwrap_or((t.trim(), ""));
                let s = &mut self.c.states[i];
                s.name = n.trim().into();
                if kind == Kind::State {
                    (s.entry, s.during, s.exit, s.bind, s.on) = Default::default();
                    s.read_actions(body);
                }
            }
            (Kind::Matlab, "Script") => {
                let s = &mut self.c.states[i];
                s.code = v.str()?.trim_end().to_string() + "\n";
                // The first line of the text is the head.
                if let Some(h) = s.code.lines().find_map(|l| l.trim().strip_prefix("function ")).map(|h| h.trim().to_string()) {
                    if let Some((n, ..)) = super::chart::head(&h) {
                        (s.name, s.head) = (n, h);
                    }
                }
                self.c.complete(i);
            }
            (Kind::Table, "ConditionTable") => {
                let mut r = Rules::read(&self.c.states[i].code);
                let mut v = rows(v)?;
                let last = v.pop().unwrap_or_default();
                r.conds = v.into_iter().map(|w| (w.get(1).cloned().unwrap_or_default(), w.iter().skip(2).map(|s| s.trim().chars().next().unwrap_or('-')).collect())).collect();
                r.picks = last.into_iter().skip(2).collect();
                self.c.states[i].code = r.code();
            }
            (Kind::Table, "ActionTable") => {
                let mut r = Rules::read(&self.c.states[i].code);
                r.acts = rows(v)?.into_iter().enumerate().map(|(n, w)| {
                    let s = w.get(1).cloned().unwrap_or_default();
                    match s.split_once(':').filter(|x| super::chart::word(x.0.trim()) || x.0.trim().parse::<u32>().is_ok()) {
                        Some((k, a)) => (k.trim().to_string(), a.trim().to_string()),
                        None => ((n + 1).to_string(), s.trim().to_string()),
                    }
                }).collect();
                self.c.states[i].code = r.code();
            }
            (Kind::State, "Decomposition") => return self.whole_parallel(i, v),
            (Kind::State, "ExecutionOrder") => {
                let up = self.c.states[i].parent;
                let g: Vec<usize> = self.c.kids(up).filter(|j| self.c.states[*j].kind == Kind::State).collect();
                let n = v.scalar()?;
                if !self.c.is_parallel(up) || n < 1.0 || n > g.len() as f64 || n.fract() != 0.0 {
                    return bad(format!("Only parallel states have an execution order, from 1 to {}.", g.len()));
                }
                let (mut at, to) = (g.iter().position(|j| *j == i).unwrap(), n as usize - 1);
                while at != to {
                    let next = if at < to { at + 1 } else { at - 1 };
                    self.c.swap(g[at], g[next]);
                    at = next;
                }
            }
            (k, "IsSubchart") if !k.round() => {
                let b = on(v)?;
                if b != self.c.states[i].sub {
                    self.c.states[i].sub = b;
                    self.c.trans.iter_mut().for_each(|t| t.pts = None);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    fn whole_parallel(&mut self, i: usize, v: &Value) -> R<bool> {
        self.c.states[i].parallel = match v.str()?.as_str() {
            "PARALLEL_AND" => true,
            "EXCLUSIVE_OR" => false,
            s => return bad(format!("The decomposition is EXCLUSIVE_OR or PARALLEL_AND, not '{s}'.")),
        };
        Ok(true)
    }
    fn set_data(&mut self, i: usize, p: &str, v: &Value) -> R<bool> {
        let d = &mut self.c.data[i];
        let event = d.scope.event();
        match p {
            "Name" => d.name = v.str()?,
            "Scope" => {
                let s = v.str()?;
                let of = if event { &EVENTS[..] } else { &SCOPES[..] };
                let Some(x) = of.iter().find(|x| x.0 == s) else { return bad(format!("The scope is one of {}, not '{s}'.", of.iter().map(|x| x.0).collect::<Vec<_>>().join(", "))) };
                d.scope = x.1;
                if event {
                    d.init = match x.1 { Scope::EventLocal => "local", Scope::EventOut => "output either", _ => "rising" }.into();
                }
            }
            "Trigger" if event => {
                let s = v.str()?;
                let Some(x) = EDGES.iter().find(|x| x.0 == s) else { return bad(format!("The trigger is Rising, Falling, Either or Function call, not '{s}'.")) };
                d.init = match (d.scope, x.1) {
                    (Scope::EventOut, "call") => "output",
                    (Scope::EventOut, "either") => "output either",
                    (Scope::EventIn, e) => e,
                    _ => return bad("This event has no such trigger.".into()),
                }.into();
            }
            _ if event => return Ok(false),
            "DataType" => {
                let s = v.str()?;
                d.ty = if s.starts_with("Inherit") { String::new() } else { s };
            }
            "UpdateMethod" => d.continuous = v.str()?.eq_ignore_ascii_case("continuous"),
            "Props" => {
                let Value::Struct(s) = v else { return bad("Props is a structure.".into()) };
                let text = |v: Option<&Value>| -> R<String> {
                    match v {
                        None => Ok(String::new()),
                        Some(v) if v.is_char() || v.is_empty() => v.str().or(Ok(String::new())),
                        Some(v) => Ok(v.tensor()?.re.iter().map(f64::to_string).collect::<Vec<_>>().join(",")),
                    }
                };
                d.init = text(s.get("InitialValue"))?;
                if let Some(Value::Struct(a)) = s.get("Array") {
                    let n = text(a.get("Size"))?;
                    d.size = if n.trim() == "-1" { String::new() } else { n.trim().trim_matches(['[', ']']).split([' ', ',']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(",") };
                    d.first = numbers(&text(a.get("FirstIndex"))?).first().copied().unwrap_or(0.0) as i32;
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    /// A new thing inside the state with the number `up`.
    fn make(&mut self, class: &str, up: u32, top: u32) -> R<u32> {
        let parent = match self.thing(up)? {
            Thing::Chart => None,
            Thing::State(i) if !self.c.states[i].kind.round() && !self.c.states[i].atom => Some(i),
            _ => return bad(format!("A new {class} belongs into a chart or a state.")),
        };
        let kind = match class {
            "State" => Kind::State,
            "Junction" => Kind::Junction,
            "Box" => Kind::Box,
            "Function" => Kind::Flow,
            "EMFunction" => Kind::Matlab,
            "TruthTable" => Kind::Table,
            "SimulinkFunction" => Kind::Diagram,
            "AtomicSubchart" => Kind::State,
            "AtomicBox" => Kind::Box,
            "Transition" => {
                self.loose.push(Loose { block: self.block.into(), id: top, from: None, parent: (up != 0).then_some(up), label: String::new(), pts: [None; 3], hours: [None; 2] });
                return Ok(top);
            }
            "Data" | "Event" => {
                let event = class == "Event";
                let name = free(self.c, if event { "event" } else { "data" });
                self.c.data.push(Data { owner: parent, id: top, ..Data::new(&name, if event { Scope::EventLocal } else { Scope::Local }, if event { "local" } else { "" }) });
                return Ok(top);
            }
            c => return bad(format!("Objects of the class Stateflow.{c} cannot be made.")),
        };
        let name = free(self.c, if kind.func() { "f" } else if kind.round() { "j" } else if kind == Kind::Box { "box" } else { "state" });
        let (head, code) = match kind {
            Kind::Matlab => (name.clone(), format!("function {name}\nend\n")),
            Kind::Table => (name.clone(), "actions : 1\n1 :\n".into()),
            k if k.func() => (name.clone(), String::new()),
            _ => Default::default(),
        };
        let pos = if kind.round() { [20.0, 20.0, 14.0, 14.0] } else { [10.0, 10.0, 90.0, 60.0] };
        self.c.states.push(State { name, parent, kind, head, code, id: top, atom: class.starts_with("Atomic"), pos: Some(pos), ..Default::default() });
        Ok(top)
    }
    fn delete(&mut self, t: Thing) -> R<()> {
        match t {
            Thing::Chart => return bad("A chart is deleted with its block: delete_block.".into()),
            Thing::State(i) => self.c.remove(i),
            Thing::Trans(k) => drop(self.c.trans.remove(k)),
            Thing::Data(i) => drop(self.c.data.remove(i)),
            Thing::Loose(i) => drop(self.loose.remove(i)),
        }
        Ok(())
    }
}
fn end(p: &str) -> Option<usize> {
    ["SourceOClock", "SourceEndpoint", "SourceEndPoint"].contains(&p).then_some(0).or((p == "MidPoint").then_some(1)).or(["DestinationOClock", "DestinationEndpoint", "DestinationEndPoint"].contains(&p).then_some(2))
}
/// `sfobject_(op, block, number, ...)`.
pub fn call(it: &mut Interp, block: &str, c: &mut Chart, a: &[Value]) -> R<(Vec<Value>, bool)> {
    let (op, id) = (a[0].str()?, a.get(2).map_or(Ok(0.0), |v| v.scalar())? as u32);
    let mut loose = std::mem::take(&mut it.sim.loose);
    let high = loose.iter().filter(|l| l.block == block).map(|l| l.id).max().unwrap_or(0);
    let mut new = numbered(c, high);
    let top = c.states.iter().map(|s| s.id).chain(c.trans.iter().map(|t| t.id)).chain(c.data.iter().map(|d| d.id)).fold(high, u32::max) + 1;
    let mut d = Desk { c, loose: &mut loose, block };
    let mut go = || -> R<Vec<Value>> {
        let t = d.thing(id)?;
        let name = |k: usize| a.get(k).map_or(Ok(String::new()), |v| v.str());
        Ok(match op.as_str() {
            // The numbers of everything inside, how deep each lies, and the classes.
            "list" => {
                let mut v = vec![];
                let mut all: Vec<Thing> = (0..d.c.states.len()).map(Thing::State).chain((0..d.c.trans.len()).map(Thing::Trans)).chain((0..d.c.data.len()).map(Thing::Data)).collect();
                all.extend((0..d.loose.len()).filter(|i| d.loose[*i].block == block).map(Thing::Loose));
                for x in all {
                    let (mut depth, mut up) = (1.0, d.up(x));
                    while let Some(u) = up.filter(|u| *u != id as f64) {
                        up = d.up(d.thing(u as u32)?);
                        depth += 1.0;
                    }
                    if up.is_some() {
                        let n = match x { Thing::State(i) => d.c.states[i].id, Thing::Trans(i) => d.c.trans[i].id, Thing::Data(i) => d.c.data[i].id, Thing::Loose(i) => d.loose[i].id, Thing::Chart => 0 };
                        v.push((n as f64, depth, class_of(d.c, x)));
                    }
                }
                let n = v.len();
                vec![Tensor::col(v.iter().map(|x| x.0).collect()).into(), Tensor::col(v.iter().map(|x| x.1).collect()).into(), Arr { dims: vec![n, 1].into(), data: v.iter().map(|x| Value::from(x.2)).collect() }.into()]
            }
            "class" => vec![class_of(d.c, t).into()],
            "up" => vec![d.up(t).map_or_else(Value::empty, Value::from)],
            "get" => {
                let p = name(3)?;
                match p.as_str() {
                    "Id" | "SSIdNumber" => vec![(id as f64).into()],
                    _ => match d.get(t, &p)? {
                        Some(v) => vec![v],
                        None => return err_id("MATLAB:noSuchMethodOrField", format!("Unrecognized method, property, or field '{p}' for class 'Stateflow.{}'.", class_of(d.c, t))),
                    },
                }
            }
            "has" => vec![d.get(t, &name(3)?)?.is_some().into()],
            "set" => {
                let p = name(3)?;
                new = true;
                if !d.set(t, &p, a.get(4).unwrap_or(&Value::empty()))? {
                    return err_id("MATLAB:class:SetProhibited", format!("'{p}' is not a property of Stateflow.{} that can be set.", class_of(d.c, t)));
                }
                vec![]
            }
            "new" => {
                new = true;
                vec![(d.make(&name(3)?, id, top)? as f64).into()]
            }
            "delete" => {
                new = true;
                d.delete(t)?;
                vec![]
            }
            o => return bad(format!("Unknown request '{o}'.")),
        })
    };
    let r = go();
    it.sim.loose = loose;
    Ok((r?, new))
}
