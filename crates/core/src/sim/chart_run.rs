//! How state charts run: the order in which states are left and entered, transitions
//! tried, and events passed on follows the semantics Stateflow documents.
use super::chart::{head, label, Chart, Data, Kind, Scope, Tells};
use super::chart_code::{margins, Code, Compiler, Raise, Watch};
use super::chart_atom::{whole, Around, Server, Shared};
use super::chart_type::{declared, define_enum, flat, Shape};
use super::kernel::{eval_in, Ctx, Edge, Held, In, Kernel, Ty};
use super::mask::Vars;
use super::split_top;
use crate::interp::Interp;
use crate::value::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::Ordering;

#[path = "codegen/chart.rs"]
pub(super) mod code;

/// An action stopped because what it belongs to is no longer active.
const EARLY: &str = "Stateflow:earlyReturn";

struct Way {
    test: Option<Rc<Code>>,
    act: Option<Rc<Code>>,
    then: Option<Rc<Code>>,
}
#[derive(Default)]
struct Acts {
    entry: Option<Rc<Code>>,
    during: Option<Rc<Code>>,
    exit: Option<Rc<Code>>,
    on: Vec<(Rc<Code>, Rc<Code>)>,
}
enum Many {
    /// `after` and `before`.
    Once,
    /// `every`.
    Often,
    /// `duration`: counted from when its condition became true.
    Held(usize),
}
/// A time at which a condition changes by itself, counted from when one of the states was entered.
struct Delay {
    from: Vec<usize>,
    n: Rc<Code>,
    many: Many,
}
/// Everything about a chart that does not change while it runs. The chart itself has the number `n`, after its states.
struct Core {
    c: Chart,
    n: usize,
    /// The state around each one, boxes left out.
    up: Vec<Option<usize>>,
    /// States inside each one, in their order.
    kids: Vec<Vec<usize>>,
    /// Transitions that leave a state outwards (or a junction), start at its inside, or are its default ones.
    outer: Vec<Vec<usize>>,
    inner: Vec<Vec<usize>>,
    default: Vec<Vec<usize>>,
    history: Vec<bool>,
    ways: Vec<Way>,
    acts: Vec<Acts>,
    funcs: Vec<Option<Rc<Code>>>,
    shapes: Vec<Shape>,
    first: Vec<Value>,
    changes: bool,
    /// Implicit events in use. Their numbers follow those of the data.
    raises: Vec<(Raise, usize)>,
    watches: Vec<Watched>,
    /// Subsystems that functions call, by the number of the function, and those of Simulink Function blocks.
    calls: Vec<(usize, Shared)>,
    served: Vec<Shared>,
    serves: bool,
}
/// An expression that is looked at whenever the chart wakes up: for `count`, `duration` and edges.
struct Watched {
    kind: Watch,
    code: Rc<Code>,
    /// It counts while one of these is active.
    from: Vec<usize>,
}
#[derive(Clone, Default)]
struct Now {
    data: Vec<Value>,
    on: Vec<bool>,
    /// The state inside each one that was active last.
    child: Vec<Option<usize>>,
    since: Vec<f64>,
    ticks: Vec<f64>,
    counts: Vec<Vec<f64>>,
    begun: bool,
    /// Time of the last wake-up.
    woke: f64,
    /// Last values of event inputs.
    last: Vec<f64>,
    /// Data at the start of the last step and of this one.
    before: Vec<Value>,
    start: Vec<Value>,
    /// How often a condition held in a row and since when; or the last value and the present one.
    watch: Vec<(f64, f64)>,
}
/// What must stay true for an action to go on after it sent an event.
#[derive(Clone, Copy)]
enum Guard {
    None,
    On(usize),
    /// The transition's surroundings are active and nothing in them is.
    Empty(usize),
}
struct Load {
    frame: usize,
    code: Rc<Code>,
    guard: Guard,
    level: usize,
}
/// One wake-up of a chart. Code of the chart comes back here through `chart_`.
struct Run {
    core: Rc<Core>,
    s: RefCell<Now>,
    t: f64,
    /// The event being handled, and the state that times are counted for.
    event: Cell<Option<usize>>,
    at: Cell<usize>,
    level: Cell<usize>,
    calls: Cell<usize>,
    loaded: RefCell<Vec<Load>>,
}
thread_local! { static RUNNING: RefCell<Vec<Rc<Run>>> = const { RefCell::new(vec![]) }; }

enum Path {
    None,
    /// Reached a junction that leads nowhere.
    Ends(Vec<usize>),
    State(Vec<usize>),
    /// What it started from is gone.
    Dead,
}
impl Core {
    /// Whether `i` is `up` or inside it; everything is inside the chart.
    fn within(&self, i: usize, up: usize) -> bool {
        let mut k = Some(i);
        while let Some(x) = k {
            if x == up {
                return true;
            }
            k = self.over(x);
        }
        false
    }
    fn over(&self, i: usize) -> Option<usize> {
        (i < self.n).then(|| self.up[i].unwrap_or(self.n))
    }
    fn parallel(&self, p: usize) -> bool {
        self.c.is_parallel((p < self.n).then_some(p))
    }
    /// The innermost state that a transition runs through without leaving it.
    fn holder(&self, w: usize) -> usize {
        let t = &self.c.trans[w];
        let owner = self.real(t.parent);
        let Some(f) = t.from else { return owner };
        let mut up = if self.c.inner(w) { f } else { self.over(f).unwrap() };
        while up < self.n && !(t.to != up && self.within(t.to, up) || t.to == up && owner == up) {
            up = self.over(up).unwrap();
        }
        up
    }
    /// The state that a parent stands for: boxes do not count.
    fn real(&self, p: Option<usize>) -> usize {
        match p {
            Some(i) if self.c.states[i].kind == Kind::Box => self.over(i).unwrap(),
            Some(i) => i,
            None => self.n,
        }
    }
    fn common(&self, a: usize, b: usize) -> usize {
        let mut a = a;
        while !self.within(b, a) {
            a = self.over(a).unwrap();
        }
        a
    }
    /// The states whose transitions can lead through transition `w`.
    fn origins(&self, w: usize) -> Vec<usize> {
        let (mut o, mut todo, mut seen) = (vec![], vec![w], vec![w]);
        while let Some(w) = todo.pop() {
            let t = &self.c.trans[w];
            match t.from {
                Some(f) if self.c.states[f].kind.round() => {
                    for (k, _) in self.c.trans.iter().enumerate().filter(|x| x.1.to == f) {
                        if !seen.contains(&k) {
                            seen.push(k);
                            todo.push(k);
                        }
                    }
                }
                Some(f) => o.push(f),
                None => o.push(self.real(t.parent)),
            }
        }
        o
    }
    /// Bring a value into the class and size of a data item.
    fn shaped(&self, d: usize, v: &Value) -> R<Value> {
        self.shapes[d].bring(v, self.c.c, &self.c.data[d].name)
    }
    /// The states whose names the output `d` can tell.
    fn told(&self, d: usize) -> Vec<usize> {
        fn below(c: &Core, p: usize, leaf: bool, o: &mut Vec<usize>) {
            for k in &c.kids[p] {
                if !leaf || c.kids[*k].is_empty() {
                    o.push(*k);
                } else {
                    below(c, *k, true, o);
                }
            }
        }
        let mut o = vec![];
        below(self, self.c.data[d].active.unwrap_or(self.n), self.c.data[d].tells == Tells::Leaf, &mut o);
        o
    }
    fn mode(&self, k: usize, all: &[usize]) -> String {
        let n = &self.c.states[k].name;
        if all.iter().filter(|q| self.c.states[**q].name == *n).count() > 1 { self.c.path(k).replace('.', "_") } else { n.clone() }
    }
    /// What the code generator does not know yet.
    fn news(&self) -> Option<&'static str> {
        let (d, s) = (&self.c.data, &self.shapes);
        let w = |k: Watch| self.watches.iter().any(|w| w.kind == k);
        [
            (self.raises.iter().any(|r| r.0 == Raise::Change), "the implicit event 'change'"),
            (!self.raises.is_empty(), "the implicit events 'enter' and 'exit'"),
            (w(Watch::Count) || w(Watch::Duration), "the operators 'count' and 'duration'"),
            (self.serves, "calls of Simulink functions"),
            (!self.watches.is_empty(), "the operators 'rising', 'falling' and 'crossing'"),
            (d.iter().any(|d| d.scope == Scope::Store), "data store memory"),
            (d.iter().any(|d| d.tells != Tells::Own), "the active state as an enumeration"),
            (s.iter().any(|s| s.fix.is_some()), "fixed-point data"),
            (s.iter().any(|s| s.members.is_some()), "enumerated data"),
            (s.iter().any(|s| s.fields.is_some()), "structures"),
        ].into_iter().find(|x| x.0).map(|x| x.1)
    }
}
impl Run {
    fn alive(&self, g: Guard) -> bool {
        let s = self.s.borrow();
        let c = &self.core;
        let on = |i: usize| i == c.n || s.on[i];
        match g {
            Guard::None => true,
            Guard::On(i) => on(i),
            Guard::Empty(i) => on(i) && !c.kids[i].iter().any(|k| s.on[*k]),
        }
    }
    /// Run a piece of code. Returns nothing when it was cut short.
    fn call(&self, it: &mut Interp, k: &Rc<Code>, args: Vec<Value>, guard: Guard) -> R<Option<Vec<Value>>> {
        let mut set: Vec<(Rc<str>, Value)> = {
            let s = self.s.borrow();
            k.data.iter().map(|(n, d)| (n.clone(), s.data[*d].clone())).chain(k.fixed.iter().cloned()).collect()
        };
        if k.time {
            set.push(("rl_t".into(), self.t.into()));
        }
        self.loaded.borrow_mut().push(Load { frame: it.frames.len(), code: k.clone(), guard, level: self.level.get() });
        let r = it.call_with(&k.f, args, if k.value { 1 } else { k.outs + k.sets.len() }, set);
        self.loaded.borrow_mut().pop();
        let mut r = match r {
            Err(e) if e.id == EARLY && !self.alive(guard) => return Ok(None),
            Err(e) if e.stack.is_empty() || k.outs > 0 => return Err(e),
            // An action that this one set off has told where it was.
            Err(e) if e.msg.starts_with("In '") => return Err(e),
            // Line numbers inside an action mean nothing to anybody.
            Err(e) => return Err(MError { stack: vec![], msg: format!("In '{}': {}", k.src, e.msg), ..e }),
            Ok(r) => r,
        };
        if !k.value {
            for ((_, d), v) in k.sets.iter().zip(r.split_off(k.outs)) {
                let v = self.core.shaped(*d, &v)?;
                self.s.borrow_mut().data[*d] = v;
            }
            // Functions in the MATLAB language tell only now what they changed.
            if !self.core.raises.is_empty() && !k.asks.iter().any(|a| a.0 == "wrote") {
                for (_, d) in &k.sets {
                    self.raise(it, Raise::Change, *d)?;
                }
            }
        }
        Ok(Some(r))
    }
    /// An action; false when what it belongs to is no longer active.
    fn act(&self, it: &mut Interp, k: &Option<Rc<Code>>, at: usize, guard: Guard) -> R<bool> {
        if let Some(k) = k {
            self.at.set(at);
            self.call(it, k, vec![], guard)?;
            return Ok(self.alive(guard));
        }
        Ok(true)
    }
    fn holds(&self, it: &mut Interp, k: &Rc<Code>, at: usize) -> R<bool> {
        self.at.set(at);
        self.call(it, k, vec![], Guard::None)?.and_then(|mut v| v.pop()).map_or(Ok(false), |v| v.is_true())
    }
    /// Give what the running code changed to the chart, do `f`, and show the code what `f` changed.
    fn between<T>(&self, it: &mut Interp, f: impl FnOnce(&Self, &mut Interp) -> R<T>) -> R<T> {
        let (frame, code) = {
            let l = self.loaded.borrow();
            let l = l.last().unwrap();
            (l.frame, l.code.clone())
        };
        for (n, d) in &code.sets {
            if let Some(v) = it.frames.get(frame).and_then(|f| f.get(n)) {
                let v = self.core.shaped(*d, &v)?;
                self.s.borrow_mut().data[*d] = v;
            }
        }
        let r = f(self, it)?;
        for (n, d) in &code.data {
            let v = self.s.borrow().data[*d].clone();
            if let Some(f) = it.frames.get_mut(frame) {
                f.set(n, v);
            }
        }
        Ok(r)
    }
    /// Send an event to a state, or to where it belongs.
    fn send(&self, it: &mut Interp, e: usize, to: Option<usize>) -> R<()> {
        let c = &self.core;
        if c.c.data[e].scope == Scope::EventOut {
            let mut s = self.s.borrow_mut();
            let v = s.data[e].scalar()?;
            s.data[e] = if c.c.data[e].init.ends_with("either") { 1.0 - v } else { v + 1.0 }.into();
            return Ok(());
        }
        if self.level.get() >= 60 {
            return err_id("Stateflow:recursion", format!("The event '{}' is sent again and again without end.", c.c.data[e].name));
        }
        self.cast(it, e, c.real(to.or(c.c.data[e].owner)))
    }
    /// An event that comes about by itself, if the chart listens to it.
    fn raise(&self, it: &mut Interp, r: Raise, i: usize) -> R<()> {
        let c = &self.core;
        let Some(k) = c.raises.iter().position(|x| *x == (r, i)) else { return Ok(()) };
        if self.level.get() >= 60 {
            let n = if r == Raise::Change { c.c.data[i].name.clone() } else { c.c.path(i) };
            return err_id("Stateflow:recursion", format!("The implicit event '{}({n})' is raised again and again without end.", r.word()));
        }
        self.cast(it, c.c.data.len() + k, c.n)
    }
    /// Let `to` handle the event `e`.
    fn cast(&self, it: &mut Interp, e: usize, to: usize) -> R<()> {
        let c = &self.core;
        let old = (self.event.replace(Some(e)), self.at.get());
        self.level.set(self.level.get() + 1);
        {
            let mut s = self.s.borrow_mut();
            for i in 0..=c.n {
                if (i == c.n || s.on[i]) && c.within(i, to) {
                    s.counts[i][e] += 1.0;
                }
            }
        }
        let r = if to == c.n {
            self.inside(it, to)
        } else if self.alive(Guard::On(to)) {
            self.state(it, to)
        } else {
            Ok(())
        };
        self.level.set(self.level.get() - 1);
        self.event.set(old.0);
        self.at.set(old.1);
        r
    }
    /// Whether the code that just sent an event has to stop.
    fn cut(&self) -> bool {
        let n = self.level.get();
        self.loaded.borrow().iter().rev().take_while(|l| l.level == n).any(|l| !self.alive(l.guard))
    }
    /// Follow transitions, trying them in order and stepping back from dead ends.
    fn flow(&self, it: &mut Interp, ways: &[usize], at: usize) -> R<Path> {
        let c = self.core.clone();
        let mut open: Vec<(&[usize], usize)> = vec![(ways, 0)];
        let mut path = vec![];
        let guard = if at < c.n && c.c.states[at].kind.func() { Guard::None } else { Guard::On(at) };
        let mut steps = 0u64;
        while let Some((ws, k)) = open.last_mut() {
            let Some(w) = ws.get(*k).copied() else {
                open.pop();
                path.pop();
                continue;
            };
            *k += 1;
            steps += 1;
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            if steps > 5_000_000 {
                return err("Transitions between junctions never end.");
            }
            let x = &c.ways[w];
            if let Some(t) = &x.test {
                if !self.holds(it, t, at)? {
                    continue;
                }
            }
            if !self.act(it, &x.act, at, guard)? {
                return Ok(Path::Dead);
            }
            path.push(w);
            let to = c.c.trans[w].to;
            if c.c.states[to].kind != Kind::Junction {
                return Ok(Path::State(path));
            }
            if c.outer[to].is_empty() {
                return Ok(Path::Ends(path));
            }
            open.push((&c.outer[to], 0));
        }
        Ok(Path::None)
    }
    /// Try a group of transitions. True when a state was left or the source is gone.
    fn take(&self, it: &mut Interp, ways: &[usize], at: usize) -> R<bool> {
        let c = self.core.clone();
        let path = self.flow(it, ways, at)?;
        if let Path::State(p) | Path::Ends(p) = &path {
            if let Some(t) = p.iter().map(|w| &c.c.trans[*w]).find(|t| t.stop) {
                it.sim.halt = Some(format!("The transition {}-> {} was taken.", t.from.map_or(String::new(), |f| c.c.path(f) + " "), c.c.path(t.to)));
            }
        }
        let path = match path {
            Path::None => return Ok(false),
            Path::Dead => return Ok(true),
            Path::Ends(p) => {
                for w in &p {
                    if !self.act(it, &c.ways[*w].then, at, Guard::On(at))? {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
            Path::State(p) => p,
        };
        let within = path.iter().map(|w| c.holder(*w)).reduce(|a, b| c.common(a, b)).unwrap();
        self.leave(it, within)?;
        for w in &path {
            if !self.act(it, &c.ways[*w].then, at, Guard::Empty(within))? {
                return Ok(true);
            }
        }
        if self.alive(Guard::Empty(within)) {
            self.arrive(it, within, c.c.trans[path[path.len() - 1]].to)?;
        }
        Ok(true)
    }
    /// Enter `to`, which lies somewhere inside `from`, whose states are all inactive.
    fn arrive(&self, it: &mut Interp, from: usize, to: usize) -> R<bool> {
        let c = &self.core;
        // A history junction stands for the state it is in.
        let to = if c.c.states[to].kind == Kind::History { c.over(to).unwrap() } else { to };
        let mut down = vec![];
        let mut k = to;
        while k != from {
            down.push(k);
            match c.over(k) {
                Some(p) => k = p,
                None => return err("A transition leads out of the state it belongs to."),
            }
        }
        down.reverse();
        if down.is_empty() { self.enter_inside(it, from) } else { self.enter_group(it, from, &down) }
    }
    fn enter_group(&self, it: &mut Interp, p: usize, down: &[usize]) -> R<bool> {
        if !self.core.parallel(p) {
            return self.enter(it, down[0], &down[1..]);
        }
        for k in self.core.clone().kids[p].iter().copied() {
            if !self.alive(Guard::On(p)) {
                return Ok(false);
            }
            if !self.alive(Guard::On(k)) {
                self.enter(it, k, if k == down[0] { &down[1..] } else { &[] })?;
            }
        }
        Ok(self.alive(Guard::On(p)))
    }
    /// Enter one state, then the states of `down` inside it, or what belongs there.
    fn enter(&self, it: &mut Interp, i: usize, down: &[usize]) -> R<bool> {
        let c = self.core.clone();
        {
            let mut s = self.s.borrow_mut();
            s.on[i] = true;
            (s.since[i], s.ticks[i]) = (self.t, 0.0);
            s.counts[i].fill(0.0);
            s.child[c.over(i).unwrap()] = Some(i);
            for (k, _) in c.watches.iter().enumerate().filter(|w| !w.1.kind.edge() && w.1.from.contains(&i)) {
                s.watch[k] = (0.0, self.t);
            }
        }
        if c.c.states[i].stop {
            it.sim.halt = Some(format!("The state {} was entered.", c.c.path(i)));
        }
        if !self.act(it, &c.acts[i].entry, i, Guard::On(i))? {
            return Ok(false);
        }
        self.look(it, Some(i))?;
        let whole = if down.is_empty() { self.enter_inside(it, i)? } else { self.enter_group(it, i, down)? };
        self.raise(it, Raise::Enter, i)?;
        Ok(whole && self.alive(Guard::On(i)))
    }
    /// Enter what the inside of a state (or the chart) begins with.
    fn enter_inside(&self, it: &mut Interp, p: usize) -> R<bool> {
        let c = self.core.clone();
        let old = self.s.borrow().child[p];
        if let (true, Some(k)) = (c.history[p] && !c.parallel(p), old) {
            return self.enter(it, k, &[]);
        }
        match self.flow(it, &c.default[p], p)? {
            Path::Dead => return Ok(false),
            Path::State(w) => {
                for w in &w {
                    if !self.act(it, &c.ways[*w].then, p, Guard::Empty(p))? {
                        return Ok(false);
                    }
                }
                return self.arrive(it, p, c.c.trans[w[w.len() - 1]].to);
            }
            Path::Ends(w) => {
                for w in &w {
                    if !self.act(it, &c.ways[*w].then, p, Guard::On(p))? {
                        return Ok(false);
                    }
                }
            }
            Path::None => {}
        }
        if c.parallel(p) {
            for k in &c.kids[p] {
                if !self.alive(Guard::On(p)) {
                    return Ok(false);
                }
                if !self.alive(Guard::On(*k)) {
                    self.enter(it, *k, &[])?;
                }
            }
            return Ok(self.alive(Guard::On(p)));
        }
        match c.kids[p][..] {
            [] => Ok(true),
            // The only state needs no transition that says so.
            [k] if c.default[p].is_empty() => self.enter(it, k, &[]),
            _ => err_id("Stateflow:noDefault", format!("No default transition leads into {}.", if p == c.n { "the chart".into() } else { format!("the state '{}'", c.c.path(p)) })),
        }
    }
    /// Leave all states inside `p`, the last one first.
    fn leave(&self, it: &mut Interp, p: usize) -> R<()> {
        for i in self.core.clone().kids[p].iter().rev().copied() {
            if self.alive(Guard::On(i)) {
                self.leave(it, i)?;
                if self.alive(Guard::On(i)) && self.act(it, &self.core.acts[i].exit, i, Guard::On(i))? {
                    self.s.borrow_mut().on[i] = false;
                    self.raise(it, Raise::Exit, i)?;
                }
            }
        }
        Ok(())
    }
    /// Let the active states inside `p` act.
    fn inside(&self, it: &mut Interp, p: usize) -> R<()> {
        let c = self.core.clone();
        if c.kids[p].is_empty() {
            // A chart without states is a flow chart that runs every time.
            return if p == c.n { self.enter_inside(it, p).map(|_| ()) } else { Ok(()) };
        }
        for k in &c.kids[p] {
            if self.alive(Guard::On(p)) && self.alive(Guard::On(*k)) {
                self.state(it, *k)?;
                if !c.parallel(p) {
                    break;
                }
            }
        }
        Ok(())
    }
    /// One round of an active state.
    fn state(&self, it: &mut Interp, i: usize) -> R<()> {
        let c = self.core.clone();
        if self.take(it, &c.outer[i], i)? || !self.act(it, &c.acts[i].during, i, Guard::On(i))? {
            return Ok(());
        }
        for (e, a) in &c.acts[i].on {
            if self.holds(it, e, i)? {
                self.at.set(i);
                self.call(it, a, vec![], Guard::On(i))?;
                if !self.alive(Guard::On(i)) {
                    return Ok(());
                }
            }
        }
        if self.take(it, &c.inner[i], i)? || !self.alive(Guard::On(i)) {
            return Ok(());
        }
        self.inside(it, i)
    }
    /// Wake the chart up, for an event or none.
    fn wake(&self, it: &mut Interp, e: Option<usize>) -> R<()> {
        let c = self.core.clone();
        let begun = {
            let mut s = self.s.borrow_mut();
            for d in (0..c.first.len()).filter(|d| c.c.data[*d].scope == Scope::Temp && c.c.data[*d].owner.is_none_or(|o| !c.c.states[o].kind.func())) {
                s.data[d] = c.first[d].clone();
            }
            for i in 0..=c.n {
                if i == c.n || s.on[i] {
                    s.ticks[i] += 1.0;
                    if let Some(e) = e {
                        s.counts[i][e] += 1.0;
                    }
                }
            }
            std::mem::replace(&mut s.begun, true)
        };
        self.event.set(e);
        self.look(it, None)?;
        if begun { self.inside(it, c.n)? } else { self.enter_inside(it, c.n).map(|_| ())? }
        self.s.borrow_mut().woke = self.t;
        Ok(())
    }
    /// Bring the counts of `count` and `duration` and the values of edges up to date; for a state just entered only its counts.
    fn look(&self, it: &mut Interp, new: Option<usize>) -> R<()> {
        for (k, w) in self.core.clone().watches.iter().enumerate().filter(|w| new.is_none_or(|i| !w.1.kind.edge() && w.1.from.contains(&i))) {
            let on = w.from.iter().copied().find(|i| self.alive(Guard::On(*i)));
            let at = if w.kind.edge() { on.unwrap_or(self.core.n) } else if let Some(i) = on { i } else { continue };
            self.at.set(at);
            let v = self.call(it, &w.code, vec![], Guard::None)?.and_then(|mut v| v.pop()).unwrap_or(Value::empty());
            if w.kind.edge() {
                let v = v.scalar()?;
                let mut s = self.s.borrow_mut();
                let last = s.watch[k].1;
                s.watch[k] = (if last.is_nan() { v } else { last }, v);
            } else {
                self.held(k, v.is_true()?, new.is_none());
            }
        }
        Ok(())
    }
    /// Note whether a condition holds. A new tick counts further.
    fn held(&self, k: usize, on: bool, tick: bool) -> (f64, f64) {
        let mut s = self.s.borrow_mut();
        let w = &mut s.watch[k];
        *w = match (on, w.0 > 0.0) {
            (false, _) => (0.0, self.t),
            (true, false) => (1.0, self.t),
            (true, true) => (w.0 + tick as u8 as f64, w.1),
        };
        *w
    }
    /// Only the during actions, for continuous charts between steps.
    fn during(&self, it: &mut Interp, p: usize) -> R<()> {
        for k in self.core.clone().kids[p].iter().copied() {
            if self.alive(Guard::On(k)) {
                self.act(it, &self.core.acts[k].during, k, Guard::On(k))?;
                self.during(it, k)?;
            }
        }
        Ok(())
    }
    /// Call a function of the chart.
    fn function(&self, it: &mut Interp, f: usize, args: Vec<Value>, nout: usize) -> R<Vec<Value>> {
        let c = self.core.clone();
        let st = &c.c.states[f];
        let (_, ins, outs) = head(&st.head).ok_or_else(|| MError::new("", "The function has no head."))?;
        if args.len() > ins.len() {
            return err_id("MATLAB:TooManyInputs", format!("Error using {}\nToo many input arguments.", st.name));
        }
        if args.len() < ins.len() {
            return err_id("MATLAB:minrhs", format!("Not enough input arguments for the function '{}'.", st.name));
        }
        if nout > outs.len() {
            return err_id("MATLAB:TooManyOutputs", format!("Error using {}\nToo many output arguments.", st.name));
        }
        if self.calls.get() >= 100 {
            return err_id("MATLAB:recursionLimit", format!("The function '{}' calls itself too often.", st.name));
        }
        self.calls.set(self.calls.get() + 1);
        let own: Vec<usize> = (0..c.c.data.len()).filter(|d| c.c.data[*d].owner == Some(f)).collect();
        let place = |n: &String, s: Scope| own.iter().copied().find(|d| c.c.data[*d].name == *n && c.c.data[*d].scope == s);
        let old: Vec<Value> = own.iter().map(|d| self.s.borrow().data[*d].clone()).collect();
        let r = (|| -> R<Vec<Value>> {
            for d in own.iter().filter(|d| matches!(c.c.data[**d].scope, Scope::Temp | Scope::Output)) {
                self.s.borrow_mut().data[*d] = c.first[*d].clone();
            }
            let mut given = vec![];
            for (n, v) in ins.iter().zip(args) {
                let Some(d) = place(n, Scope::Input) else { continue };
                let v = c.shaped(d, &v)?;
                given.push(v.clone());
                self.s.borrow_mut().data[d] = v;
            }
            let at = self.at.get();
            let mut res = vec![];
            match (st.kind, &c.funcs[f]) {
                (Kind::Flow, _) => {
                    match self.flow(it, &c.default[f], f)? {
                        Path::Ends(p) => {
                            for w in p {
                                self.act(it, &c.ways[w].then, f, Guard::None)?;
                            }
                        }
                        Path::State(_) => return err(format!("The function '{}' must not lead to a state.", st.name)),
                        _ => {}
                    }
                }
                (Kind::Matlab | Kind::Diagram, k) => {
                    let r = match k {
                        Some(k) => self.call(it, k, given, Guard::None)?.unwrap_or_default(),
                        None => {
                            let Some((_, s)) = c.calls.iter().find(|x| x.0 == f) else { return err(format!("The function '{}' has no code.", st.name)) };
                            Server::call(s, it, self.t, &given)?
                        }
                    };
                    for (n, v) in outs.iter().zip(r) {
                        res.push(match place(n, Scope::Output) {
                            Some(d) => c.shaped(d, &v)?,
                            None => v,
                        });
                    }
                }
                (_, Some(k)) => {
                    self.call(it, k, vec![], Guard::None)?;
                }
                _ => {}
            }
            self.at.set(at);
            if !matches!(st.kind, Kind::Matlab | Kind::Diagram) {
                res = outs.iter().filter_map(|n| place(n, Scope::Output)).map(|d| self.s.borrow().data[d].clone()).collect();
            }
            res.truncate(nout.max(1));
            Ok(res)
        })();
        self.calls.set(self.calls.get() - 1);
        for (d, v) in own.iter().zip(old).filter(|x| c.c.data[*x.0].scope != Scope::Local) {
            self.s.borrow_mut().data[*d] = v;
        }
        r
    }
    /// How far a count has come since the present state was entered, and before this step.
    fn count(&self, unit: &Value) -> R<(f64, f64, bool)> {
        let s = self.s.borrow();
        let i = self.at.get();
        if let Ok(e) = unit.scalar() {
            if !matches!(unit, Value::Num(t) if t.class == Class::Char) {
                let n = s.counts[i].get(e as usize).copied().unwrap_or(0.0);
                let now = self.event.get() == Some(e as usize);
                return Ok((n, if now { n - 1.0 } else { n }, now));
            }
        }
        let k = match unit.str()?.as_str() {
            "sec" => 1.0,
            "msec" => 1e3,
            "usec" => 1e6,
            _ => return Ok((s.ticks[i], s.ticks[i] - 1.0, true)),
        };
        Ok(((self.t - s.since[i]) * k, (s.woke - s.since[i]) * k, false))
    }
}
/// What compiled code asks of the chart it belongs to.
pub fn builtin(it: &mut Interp, mut a: Vec<Value>, nout: usize) -> R<Vec<Value>> {
    let Some(run) = RUNNING.with(|r| r.borrow().last().cloned()).filter(|r| !r.loaded.borrow().is_empty()) else { return err("This function works inside charts only.") };
    let op = a.first().map_or(Ok(String::new()), |v| v.str())?;
    let c = run.core.clone();
    let index = |k: usize, n: usize| -> R<usize> { a.get(k).map_or(err("Not enough input arguments."), |v| v.scalar()).and_then(|v| if v >= 0.0 && (v as usize) < n { Ok(v as usize) } else { err("Invalid argument.") }) };
    let one = |v: bool| Ok(vec![Value::from(v)]);
    match op.as_str() {
        "set" => {
            let d = index(1, c.c.data.len())?;
            Ok(vec![c.shaped(d, a.get(2).unwrap_or(&Value::empty()))?])
        }
        "is" => one(run.event.get() == Some(index(1, c.c.data.len() + c.raises.len())?)),
        "tick" => one(run.level.get() == 0),
        "wrote" => {
            let d = index(1, c.c.data.len())?;
            if c.raises.contains(&(Raise::Change, d)) {
                run.between(it, |r, it| r.raise(it, Raise::Change, d))?;
                if run.cut() {
                    return err_id(EARLY, "The state is no longer active.");
                }
            }
            Ok(vec![])
        }
        "count" | "duration" => {
            let k = index(1, c.watches.len())?;
            let on = a.get(2).map_or(Ok(false), |v| v.is_true())?;
            let (n, since) = run.held(k, on, false);
            let time = (run.t - since) * a.get(3).map_or(Ok(1.0), |v| v.scalar())?;
            Ok(vec![if op == "count" { n } else { clean(time) }.into()])
        }
        "rising" | "falling" | "crossing" => {
            let (a, b) = run.s.borrow().watch[index(1, c.watches.len())?];
            one(Edge::new(if op == "crossing" { "either" } else { &op }).hit(a, b))
        }
        "in" => one(run.s.borrow().on[index(1, c.n)?]),
        "send" => {
            let (e, to) = (index(1, c.c.data.len())?, if a.len() > 2 { Some(index(2, c.n)?) } else { None });
            run.between(it, |r, it| r.send(it, e, to))?;
            if run.cut() { err_id(EARLY, "The state is no longer active.") } else { Ok(vec![]) }
        }
        "call" => {
            let f = index(1, c.n)?;
            let args = a.split_off(2);
            run.between(it, |r, it| r.function(it, f, args, nout))
        }
        "serve" => {
            let f = index(1, c.served.len())?;
            let args = a.split_off(2);
            let mut r = Server::call(&c.served[f], it, run.t, &args)?;
            if nout > r.len() {
                return err_id("MATLAB:TooManyOutputs", "Too many output arguments.");
            }
            r.truncate(nout.max(1));
            Ok(r)
        }
        "hasChanged" | "hasChangedFrom" | "hasChangedTo" => {
            let d = index(1, c.c.data.len())?;
            let (x, y) = {
                let s = run.s.borrow();
                (s.before.get(d).cloned().unwrap_or(Value::empty()), s.start.get(d).cloned().unwrap_or(Value::empty()))
            };
            let same = |it: &mut Interp, a: &Value, b: &Value| -> R<bool> { it.call("isequal", vec![a.clone(), b.clone()], 1)?[0].is_true() };
            let v = a.get(2).cloned();
            let moved = !same(it, &x, &y)?;
            one(moved && match (op.as_str(), v) {
                ("hasChangedFrom", Some(v)) => same(it, &x, &v)?,
                ("hasChangedTo", Some(v)) => same(it, &y, &v)?,
                _ => true,
            })
        }
        "after" | "before" | "at" | "every" | "temporalCount" | "elapsed" if a.len() == 3 => {
            let n = a[1].scalar()?;
            let (now, last, hit) = run.count(&a[2])?;
            let time = a[2].str().is_ok_and(|s| s.ends_with("sec"));
            // Clock times are compared with some slack: steps end on them only to rounding.
            let near = if time { 1e-9 * (1.0 + n.abs()) } else { 0.0 };
            match op.as_str() {
                "after" => one(now >= n - near),
                "before" => one(now < n - near),
                "at" if time => one(now >= n - near && last < n - near),
                "at" => one(hit && now == n),
                "every" if !(n > 0.0) => err("'every' needs a positive number."),
                "every" if time => one(((now + near) / n).floor() > ((last + near) / n).floor().max(0.0)),
                "every" => one(hit && now > 0.0 && now % n == 0.0),
                _ => Ok(vec![if time { clean(now) } else { now }.into()]),
            }
        }
        _ => err("This function works inside charts only."),
    }
}

/// A time without the noise of its last digits, so that it can be compared.
fn clean(t: f64) -> f64 {
    let r = (t * 1e9).round() / 1e9;
    if (t - r).abs() < 1e-12 * (1.0 + t.abs()) { r } else { t }
}
/// Numbers of times named in `after(n, sec)`, as expressions.
fn delays(s: &str) -> Vec<(String, Many)> {
    let mut o = vec![];
    let c: Vec<char> = s.chars().collect();
    let (mut i, mut held) = (0, 0);
    while i < c.len() {
        if !(c[i].is_ascii_alphabetic() || c[i] == '_') {
            i += 1;
            continue;
        }
        let a = i;
        while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '_') {
            i += 1;
        }
        let w: String = c[a..i].iter().collect();
        let many = match w.as_str() {
            "after" | "before" | "at" => Many::Once,
            "every" => Many::Often,
            "duration" => Many::Held(0),
            _ => continue,
        };
        while c.get(i) == Some(&' ') {
            i += 1;
        }
        let Some(e) = (c.get(i) == Some(&'(')).then(|| super::chart::closing(&c, i)).flatten() else { continue };
        let v = split_top(&c[i + 1..e - 1].iter().collect::<String>());
        if let Many::Held(_) = many {
            // duration(C) >= n
            let rest: String = c[e..].iter().collect();
            let k = held;
            held += 1;
            if let Some(n) = rest.trim_start().strip_prefix('>') {
                let (mut d, mut end) = (0, n.len());
                for (j, x) in n.char_indices() {
                    d += (x == '(') as i32 - (x == ')') as i32;
                    if d < 0 || matches!(x, '&' | '|' | '\n') {
                        end = j;
                        break;
                    }
                }
                let u = match v.get(1).map(|u| u.as_str()) { Some("msec") => "/1e3", Some("usec") => "/1e6", _ => "" };
                o.push((format!("({}){u}", n[..end].trim_start_matches('=')), Many::Held(k)));
            }
            continue;
        }
        if let [n, u] = &v[..] {
            match u.as_str() {
                "sec" => o.push((format!("({n})"), many)),
                "msec" => o.push((format!("({n})/1e3"), many)),
                "usec" => o.push((format!("({n})/1e6"), many)),
                _ => {}
            }
        }
    }
    o
}

pub struct Machine {
    core: Rc<Core>,
    inputs: Vec<usize>,
    events: Vec<usize>,
    outs: Vec<usize>,
    /// Continuous data with the place of their derivatives.
    states: Vec<(usize, usize)>,
    delays: Vec<Delay>,
    /// Conditions whose sign changes matter, with the states they can be left from.
    margins: Vec<(Vec<usize>, Rc<Code>)>,
    marks: Vec<f64>,
    s: Now,
    /// The state after the present step, until it is committed.
    new: Option<Now>,
    /// Continuous states before and after the present step.
    x: (Vec<f64>, Vec<f64>),
    wake: Vec<f64>,
    show: String,
    /// Data in Data Store Memory blocks: the input where they arrive.
    stores: Vec<(usize, usize)>,
    /// What they were at the start of the step, and what the chart leaves there.
    stored: (Vec<Vec<f64>>, Vec<(usize, Vec<f64>)>),
}
impl Machine {
    pub fn new(it: &mut Interp, vars: &Vars, src: &str, path: &str, around: &Around) -> R<Machine> {
        let all = whole(&Chart::parse(src)?, around.sub, 0)?;
        let mut c = all.c;
        let mut calls = vec![];
        for (i, b) in &all.calls {
            calls.push((*i, Server::new(b, &c.states[*i].name, &format!("{path}/{}", c.path(*i)), vars, around.like)?));
        }
        let mut states = vec![];
        for d in (0..c.data.len()).filter(|d| c.data[*d].continuous).collect::<Vec<_>>() {
            let x = c.data[d].clone();
            if !c.continuous || !matches!(x.scope, Scope::Local | Scope::Output) || !matches!(x.ty.as_str(), "" | "double") {
                return err(format!("Continuous data such as '{}' must be local, of type double, and in a chart with the option 'continuous'.", x.name));
            }
            states.push((d, c.data.len()));
            c.data.push(Data { name: format!("{}_dot", x.name), scope: Scope::Local, init: String::new(), continuous: false, active: None, tells: Tells::Own, id: 0, ..x });
        }
        let n = c.states.len();
        let near = |p: Option<usize>| {
            let mut p = p;
            while let Some(i) = p.filter(|i| c.states[*i].kind == Kind::Box) {
                p = c.states[i].parent;
            }
            p
        };
        let up: Vec<Option<usize>> = c.states.iter().map(|s| near(s.parent)).collect();
        let empty = || vec![vec![]; n + 1];
        let (mut kids, mut outer, mut inner, mut default): (Vec<Vec<usize>>, Vec<Vec<usize>>, Vec<Vec<usize>>, Vec<Vec<usize>>) = (empty(), empty(), empty(), empty());
        let mut history = vec![false; n + 1];
        for (i, s) in c.states.iter().enumerate() {
            match s.kind {
                Kind::State => kids[up[i].unwrap_or(n)].push(i),
                Kind::History => history[up[i].unwrap_or(n)] = true,
                _ => {}
            }
        }
        for (k, t) in c.trans.iter().enumerate() {
            match t.from {
                Some(f) if c.inner(k) => inner[f].push(k),
                Some(f) => outer[f].push(k),
                None => default[near(t.parent).unwrap_or(n)].push(k),
            }
        }
        for d in c.data.iter_mut().filter(|d| d.tells != Tells::Own && d.ty.is_empty()) {
            d.ty = format!("Enum: {}ModeType", d.name);
        }
        let mut core = Core { n, up, kids, outer, inner, default, history, ways: vec![], acts: vec![], funcs: vec![], shapes: vec![], first: vec![], changes: false, raises: vec![], watches: vec![], calls, served: around.servers.to_vec(), serves: false, c };
        for d in (0..core.c.data.len()).filter(|d| core.c.data[*d].tells != Tells::Own) {
            core.modes(it, d)?;
        }
        let c = core.c.clone();
        let (mut shapes, mut first) = (vec![], vec![]);
        for d in &c.data {
            let own = d.owner.is_some_and(|o| c.states[o].kind.func());
            let (mut s, base) = declared(it, vars, d)?;
            let plain = s.class.is_none() && base.is_none() && !own && !matches!(d.scope, Scope::Input | Scope::Parameter | Scope::Constant | Scope::Store);
            if d.scope == Scope::Store && d.owner.is_some() {
                return err(format!("The data store '{}' must belong to the chart.", d.name));
            }
            if d.active.is_some() && d.tells == Tells::Own {
                s.class = Some(Class::Logical);
            }
            let size = d.size.trim();
            if base.is_some() && !matches!(size, "" | "-1" | "1") {
                return err(format!("Arrays of the type '{}' are not supported ('{}').", d.ty, d.name));
            }
            if base.is_none() && !size.is_empty() && size != "-1" {
                let v = eval_in(it, vars, &format!("[{size}]")).and_then(|v| v.tensor().cloned()).map_err(|e| MError::new("Stateflow:data", format!("Size of the chart data '{}': {}", d.name, e.msg)))?;
                if v.re.is_empty() || v.re.iter().any(|x| !(*x >= 1.0 && x.fract() == 0.0 && *x < 1e6)) {
                    return err(format!("The size '{size}' of the chart data '{}' is not valid.", d.name));
                }
                let v: Vec<usize> = v.re.iter().map(|x| *x as usize).collect();
                s.dims = Some(if v.len() == 1 { vec![v[0], 1] } else { v });
            }
            let text = match d.scope {
                // A parameter has the value of the variable with its name.
                Scope::Parameter if d.owner.is_none() || d.init.trim().is_empty() => &d.name,
                _ => d.init.trim(),
            };
            let mut v: Value = base.unwrap_or(0.0.into());
            if !d.scope.event() && !matches!(d.scope, Scope::Input | Scope::Store) && !text.is_empty() {
                v = eval_in(it, vars, text).map_err(|e| MError::new("Stateflow:data", format!("{} '{}': {}", if d.scope == Scope::Parameter { "Chart parameter" } else { "Initial value of the chart data" }, d.name, e.msg)))?;
            }
            if plain {
                // A structure as initial value makes the item one.
                if let Value::Struct(_) = v { s = Shape::like(&v, &d.name)? } else { s.class = Some(Class::Double) }
            }
            if d.scope == Scope::Constant && d.init.trim().is_empty() {
                return err(format!("The chart constant '{}' has no value.", d.name));
            }
            if d.scope.event() {
                s = Shape { class: Some(Class::Double), dims: Some(vec![1, 1]), ..Default::default() };
            }
            if let (Some(q), Value::Num(t)) = (&s.dims, &v) {
                // One number fills the whole item.
                if t.re.len() == 1 {
                    v = Value::Num(Rc::new(Tensor::with_class(q.clone(), vec![t.re[0]; q.iter().product()], t.class)));
                }
            }
            if s.dims.is_none() && s.fields.is_none() && !own && !matches!(d.scope, Scope::Input | Scope::Store) {
                s.dims = Some(v.dims());
            }
            shapes.push(s);
            first.push(v);
        }
        for (d, dot) in &states {
            shapes[*dot] = shapes[*d].clone();
            let t = first[*d].tensor()?;
            first[*dot] = Value::Num(Rc::new(Tensor::new(t.dims.clone(), vec![0.0; t.re.len()])));
        }
        (core.shapes, core.first) = (shapes, first);
        for d in 0..core.first.len() {
            if !matches!(core.c.data[d].scope, Scope::Input | Scope::Store) {
                core.first[d] = core.shaped(d, &core.first[d])?;
            }
        }
        for (i, k) in core.c.trans.iter().enumerate().filter(|k| k.1.from.is_none_or(|f| core.c.states[f].kind.round())) {
            if k.parent.is_some_and(|p| core.c.states[p].kind.func()) && core.c.states[k.to].kind != Kind::Junction {
                return err(format!("Transition {} of a function leads to the state '{}'.", i + 1, core.c.path(k.to)));
            }
        }
        let (mut ways, mut acts, mut funcs, mut wait, mut marks) = (vec![], vec![], vec![], vec![], vec![]);
        let mut whose = vec![];
        let mut k = Compiler::new(it, &c, vars);
        k.changing = c.states.iter().flat_map(|s| s.on.iter().flat_map(|(a, b)| [a, b]).chain([&s.entry, &s.during, &s.exit, &s.code])).chain(c.trans.iter().map(|t| &t.label)).any(|s| s.contains("chg") || s.contains("change"));
        k.served = around.servers.iter().map(|s| s.borrow().name.clone()).collect();
        for m in core.shapes.iter().filter_map(|s| s.members.as_ref()) {
            k.members.extend(m.all.iter().map(|(n, _, _)| (n.clone(), format!("{}.{n}", m.class))));
        }
        for (i, t) in c.trans.iter().enumerate() {
            let (ev, cond, ca, ta) = label(&t.label)?;
            // Names are looked up from the state that holds the transition.
            let st = t.parent.or(t.from.filter(|f| !c.states[*f].atom));
            let ev = words(&ev);
            let test = match (ev.is_empty(), cond.is_empty()) {
                (true, _) => cond.clone(),
                (_, true) => format!("({ev})"),
                _ => format!("({ev}) && ({cond})"),
            };
            let from = core.origins(i);
            let seen = k.watch.len();
            let code = k.code(&test, true, st)?;
            let held: Vec<usize> = (seen..k.watch.len()).filter(|w| k.watch[*w].0 == Watch::Duration).collect();
            for (d, many) in delays(&test) {
                let many = if let Many::Held(j) = many { Many::Held(held[j]) } else { many };
                if let Some(n) = k.code(&d, true, st)? {
                    wait.push(Delay { from: from.clone(), n, many });
                }
            }
            if c.continuous {
                for m in margins(&cond, c.c) {
                    if let Some(m) = k.code(&m, true, st)? {
                        marks.push((from.clone(), m));
                    }
                }
            }
            ways.push(Way { test: code, act: k.code(&ca, false, st)?, then: k.code(&ta, false, st)? });
            whose.resize(k.watch.len(), from);
        }
        for (i, s) in c.states.iter().enumerate() {
            // An atomic subchart itself belongs to the chart around it.
            let at = if s.atom { s.parent } else { Some(i) };
            let mut on = vec![];
            for (e, a) in &s.on {
                let e = words(e);
                for (d, many) in delays(&e).into_iter().filter(|d| !matches!(d.1, Many::Held(_))) {
                    if let Some(n) = k.code(&d, true, at)? {
                        wait.push(Delay { from: vec![i], n, many });
                    }
                }
                if let (Some(e), Some(a)) = (k.code(&e, true, at)?, k.code(a, false, at)?) {
                    on.push((e, a));
                }
            }
            acts.push(Acts { entry: k.code(&s.entry, false, at)?, during: k.code(&s.during, false, at)?, exit: k.code(&s.exit, false, at)?, on });
            funcs.push(match s.kind {
                Kind::Matlab => Some(k.function(i)?),
                Kind::Table => k.table(i)?,
                _ => None,
            });
            whose.resize(k.watch.len(), vec![i]);
        }
        let mut j = 0;
        while j < k.watch.len() {
            let (kind, src, st) = k.watch[j].clone();
            let Some(code) = k.code(&src, true, st)? else { return err("A condition is missing.") };
            let from = whose[j].clone();
            whose.resize(k.watch.len(), from.clone());
            core.watches.push(Watched { kind, code, from });
            j += 1;
        }
        let asks = |k: &Option<Rc<Code>>| k.iter().any(|k| k.asks.iter().any(|a| a.0 == "serve" || a.0 == "call" && c.states[a.1].kind == Kind::Diagram));
        core.serves = ways.iter().any(|w: &Way| asks(&w.test) || asks(&w.act) || asks(&w.then)) || funcs.iter().any(asks) || acts.iter().any(|a: &Acts| asks(&a.entry) || asks(&a.during) || asks(&a.exit) || a.on.iter().any(|(a, b)| asks(&Some(a.clone())) || asks(&Some(b.clone()))));
        if core.serves && c.continuous {
            return err("A chart that runs together with the solver cannot call Simulink functions.");
        }
        core.raises = std::mem::take(&mut k.raises);
        core.changes = k.changes;
        (core.ways, core.acts, core.funcs) = (ways, acts, funcs);
        let pick = |s: Scope| (0..c.data.len()).filter(|i| c.data[*i].scope == s && c.data[*i].owner.is_none()).collect::<Vec<_>>();
        let mut outs = pick(Scope::Output);
        outs.extend(pick(Scope::EventOut));
        let (inputs, events) = (pick(Scope::Input), pick(Scope::EventIn));
        let at = inputs.len() + if c.ports { events.len() } else { !events.is_empty() as usize };
        let stores = pick(Scope::Store).into_iter().enumerate().map(|(k, d)| (d, at + k)).collect();
        Ok(Machine { stores, stored: Default::default(), inputs, events, outs, states, delays: wait, margins: marks, marks: vec![], s: Now::default(), new: None, x: Default::default(), wake: vec![], show: path.into(), core: Rc::new(core) })
    }
    /// Let `f` work with a copy of the chart's state; returns the copy.
    fn with(&self, it: &mut Interp, s: Now, t: f64, f: impl FnOnce(&Run, &mut Interp) -> R<()>) -> R<Now> {
        struct Done;
        impl Drop for Done {
            fn drop(&mut self) {
                RUNNING.with(|r| r.borrow_mut().pop());
            }
        }
        let run = Rc::new(Run { core: self.core.clone(), s: RefCell::new(s), t, event: Cell::new(None), at: Cell::new(self.core.n), level: Cell::new(0), calls: Cell::new(0), loaded: Default::default() });
        RUNNING.with(|r| r.borrow_mut().push(run.clone()));
        let done = Done;
        let r = f(&run, it);
        drop(done);
        r?;
        let s = std::mem::take(&mut *run.s.borrow_mut());
        Ok(s)
    }
    fn load(&self, s: &mut Now, u: &In, x: &[f64]) -> R<()> {
        for ((d, k), v) in self.stores.iter().zip(&self.stored.0) {
            s.data[*d] = self.core.shaped(*d, &u.ty(*k).value(v))?;
        }
        for (k, d) in self.inputs.iter().enumerate() {
            let v = u.value(k);
            // A whole number may arrive as double, but nothing is rounded in silence.
            let w = self.core.shaped(*d, &v)?;
            if let (Value::Num(a), Value::Num(b)) = (&v, &w) {
                let near = |f: super::kernel::Fix| a.re.iter().zip(&b.re).all(|(x, y)| (x - y).abs() <= 1e-9 * f.slope);
                if a.re != b.re && (a.class != b.class || self.core.shapes[*d].fix.is_some_and(|f| !near(f))) {
                    return err(format!("The input '{}' has the type {}, but its signal does not fit into it.", self.core.c.data[*d].name, b.class.name()));
                }
            }
            s.data[*d] = w;
        }
        let mut k = 0;
        for (d, dot) in &self.states {
            let t = self.core.first[*d].tensor()?;
            s.data[*d] = Value::Num(Rc::new(Tensor::new(t.dims.clone(), x[k..k + t.re.len()].to_vec())));
            s.data[*dot] = self.core.first[*dot].clone();
            k += t.re.len();
        }
        Ok(())
    }
    fn give(&self, s: &Now, o: &mut [f64]) -> R<()> {
        let mut v = vec![];
        self.outs.iter().try_for_each(|d| flat(&s.data[*d], &mut v))?;
        if v.len() != o.len() {
            return err("The size of an output changed in the chart.");
        }
        o.copy_from_slice(&v);
        Ok(())
    }
    /// Values of the conditions that can become true next.
    fn mark(&mut self, it: &mut Interp, s: Now, t: f64) -> R<Now> {
        let mut o = vec![];
        let s = self.with(it, s, t, |r, it| {
            for (from, k) in &self.margins {
                let on = from.iter().copied().find(|i| r.alive(Guard::On(*i)));
                let v = match on {
                    Some(i) => {
                        r.at.set(i);
                        r.call(it, k, vec![], Guard::None)?.and_then(|mut v| v.pop()).and_then(|v| v.scalar().ok()).unwrap_or(f64::NAN)
                    }
                    None => f64::NAN,
                };
                o.push(v);
            }
            Ok(())
        })?;
        self.marks = o;
        Ok(s)
    }
    fn paths(&self) -> Vec<String> {
        let c = &self.core;
        fn below(c: &Core, s: &Now, p: usize, o: &mut Vec<String>) {
            for k in &c.kids[p] {
                if s.on.get(*k) == Some(&true) {
                    o.push(c.c.path(*k));
                    below(c, s, *k, o);
                }
            }
        }
        let mut o = vec![];
        // While the step is not closed, what it came to.
        below(c, self.new.as_ref().unwrap_or(&self.s), c.n, &mut o);
        o
    }
}
impl Core {
    /// The enumeration of an output that tells the active state.
    fn modes(&self, it: &mut Interp, d: usize) -> R<()> {
        let (x, at) = (&self.c.data[d], self.c.data[d].active.unwrap_or(self.n));
        let mut open = vec![at];
        while let Some(p) = open.pop() {
            if self.parallel(p) && self.kids[p].len() > 1 {
                return err(format!("The output '{}' cannot tell one active state: there are parallel states.", x.name));
            }
            if x.tells == Tells::Leaf {
                open.extend(&self.kids[p]);
            }
        }
        let all = self.told(d);
        let names: Vec<String> = all.iter().map(|k| self.mode(*k, &all)).collect();
        let Some(t) = x.ty.trim().strip_prefix("Enum:").map(str::trim) else { return err(format!("The output '{}' tells a state and needs an enumeration as its type.", x.name)) };
        if it.class(t)?.is_some_and(|c| names.iter().all(|n| c.enums.iter().any(|e| *e.0 == **n))) {
            return Ok(());
        }
        let v: Vec<(String, f64)> = std::iter::once("None".to_string()).chain(names).enumerate().map(|(k, n)| (n, k as f64)).collect();
        define_enum(it, t, &v, "Simulink.IntEnumType", None).map(|_| ())
    }
}
/// Events joined by `or` or `|`.
fn words(e: &str) -> String {
    e.replace('\n', " ").split_whitespace().map(|w| if w == "or" { "|" } else { w }).collect::<Vec<_>>().join(" ").replace("||", "|").replace('|', "||")
}
impl Kernel for Machine {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        let v = self.outs.iter().map(|i| self.core.shapes[*i].ty(&self.core.first[*i])).collect::<R<Vec<_>>>()?;
        Ok(Some(Ty::parts(v)))
    }
    fn held(&self) -> Held {
        if self.core.c.continuous { Held::Smooth } else { Held::Jumps }
    }
    fn states(&self) -> usize {
        self.states.iter().map(|s| self.core.first[s.0].numel()).sum()
    }
    fn init(&mut self, x: &mut [f64]) {
        let c = &self.core;
        let (n, m) = (c.n + 1, c.c.data.len());
        self.s = Now { data: c.first.clone(), on: vec![false; c.n], child: vec![None; n], since: vec![f64::NAN; n], ticks: vec![0.0; n], counts: vec![vec![0.0; m + c.raises.len()]; n], watch: c.watches.iter().map(|w| if w.kind.edge() { (f64::NAN, f64::NAN) } else { (0.0, 0.0) }).collect(), woke: f64::NEG_INFINITY, ..Default::default() };
        self.core.calls.iter().for_each(|s| s.1.borrow_mut().reset());
        self.new = None;
        self.wake.clear();
        self.marks.clear();
        let mut k = 0;
        for (d, _) in &self.states {
            for v in &c.first[*d].tensor().unwrap().re {
                x[k] = *v;
                k += 1;
            }
        }
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        if !c.major {
            if self.core.c.continuous {
                let mut s = self.new.as_ref().unwrap_or(&self.s).clone();
                self.load(&mut s, u, x)?;
                let s = self.with(c.it, s, c.t, |r, it| r.during(it, r.core.n))?;
                self.give(&s, o)?;
                self.mark(c.it, s, c.t)?;
            }
            return Ok(());
        }
        // Asked again within one step, the chart starts from where it was.
        if self.new.is_some() && *x == self.x.1[..] {
            x.copy_from_slice(&self.x.0);
        }
        self.x.0 = x.to_vec();
        if self.core.serves && self.new.is_some() {
            return err("a chart that calls Simulink functions cannot be part of an algebraic loop.");
        }
        if self.new.is_none() {
            self.stored.0 = self.stores.iter().map(|(_, k)| u.u(*k).to_vec()).collect();
        }
        let mut s = self.s.clone();
        let n = self.core.n;
        if s.since[n].is_nan() {
            (s.since[n], s.woke) = (c.t, c.t);
        }
        self.load(&mut s, u, x)?;
        for d in &self.outs {
            let d = &self.core.c.data[*d];
            if d.scope == Scope::EventOut && !d.init.ends_with("either") {
                let k = self.core.c.data.iter().position(|q| std::ptr::eq(q, d)).unwrap();
                s.data[k] = 0.0.into();
            }
        }
        if self.core.changes {
            s.before = std::mem::replace(&mut s.start, s.data.clone());
            if s.before.is_empty() {
                s.before = s.start.clone();
            }
        }
        let separate = self.core.c.ports;
        let mut now = vec![];
        for (k, d) in self.events.iter().enumerate() {
            let port = self.inputs.len() + if separate { k } else { 0 };
            let w = u.u(port).len();
            if !separate && w != 1 && w != self.events.len() {
                return err(format!("The trigger port needs a vector with {} elements, one for each input event; the signal has {w}.", self.events.len()));
            }
            let v = u.at(port, if separate { 0 } else { k });
            let hit = match self.core.c.data[*d].init.as_str() {
                "call" => v != 0.0,
                e => self.s.last.get(k).is_some_and(|b| Edge::new(e).hit(*b, v)),
            };
            if hit {
                now.push(*d);
            }
            s.last.resize(self.events.len(), 0.0);
            s.last[k] = v;
        }
        let (free, calls) = (self.events.is_empty(), self.events.iter().all(|d| self.core.c.data[*d].init == "call"));
        let init = self.core.c.initialize;
        let s = self.with(c.it, s, c.t, |r, it| {
            let begun = r.s.borrow().begun;
            if init && !begun {
                r.wake(it, None)?;
            }
            if free || separate && !begun && !init && now.is_empty() && !calls {
                return r.wake(it, None);
            }
            now.iter().try_for_each(|e| r.wake(it, Some(*e)))
        })?;
        let mut s = s;
        for d in &self.outs {
            let x = &self.core.c.data[*d];
            match (x.tells, x.active) {
                (Tells::Own, None) => {}
                (Tells::Own, Some(a)) => s.data[*d] = s.on[a].into(),
                _ => {
                    let all = self.core.told(*d);
                    let m = self.core.shapes[*d].members.clone().unwrap();
                    let n = all.iter().find(|k| s.on[**k]).map_or("None".into(), |k| self.core.mode(*k, &all));
                    s.data[*d] = m.all.iter().find(|q| q.0 == n).map_or(m.first.clone(), |q| q.2.clone());
                }
            }
        }
        self.stored.1.clear();
        for ((d, k), old) in self.stores.iter().zip(&self.stored.0) {
            let mut v = vec![0.0; old.len()];
            if !u.ty(*k).store(&s.data[*d], &mut v) {
                return err(format!("The size or type of the data store '{}' changed in the chart.", self.core.c.data[*d].name));
            }
            if v != *old {
                self.stored.1.push((*k, v));
            }
        }
        let mut k = 0;
        for (d, _) in &self.states {
            for v in &s.data[*d].tensor()?.re {
                x[k] = *v;
                k += 1;
            }
        }
        self.x.1 = x.to_vec();
        self.give(&s, o)?;
        if !self.margins.is_empty() {
            s = self.mark(c.it, s, c.t)?;
        }
        self.new = Some(s);
        Ok(())
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        let mut s = self.new.as_ref().unwrap_or(&self.s).clone();
        self.load(&mut s, u, x)?;
        let s = self.with(c.it, s, c.t, |r, it| r.during(it, r.core.n))?;
        let mut k = 0;
        for (_, dot) in &self.states {
            for v in &s.data[*dot].tensor()?.re {
                dx[k] = *v;
                k += 1;
            }
        }
        Ok(())
    }
    fn crossings(&self, _: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        self.marks.iter().for_each(|v| push(*v));
    }
    fn commit(&mut self, c: &mut Ctx, _: &In, _: &[f64], _: &[f64]) -> R<()> {
        if let Some(s) = self.new.take() {
            self.s = s;
        }
        let mut wake = vec![];
        if !self.delays.is_empty() {
            self.with(c.it, self.s.clone(), c.t, |r, it| {
                for d in &self.delays {
                    for i in d.from.iter().copied().filter(|i| r.alive(Guard::On(*i))) {
                        r.at.set(i);
                        let since = r.s.borrow().since[i];
                        let Some(n) = r.call(it, &d.n, vec![], Guard::None)?.and_then(|mut v| v.pop()) else { continue };
                        let n = n.scalar()?;
                        if let Many::Held(k) = d.many {
                            let w = r.s.borrow().watch[k];
                            if w.0 > 0.0 {
                                wake.push(w.1 + n);
                            }
                            continue;
                        }
                        wake.push(since + match d.many {
                            Many::Once => n,
                            Many::Often if n > 0.0 => n * (((c.t - since) / n + 1e-9).floor() + 1.0),
                            _ => continue,
                        });
                    }
                }
                Ok(())
            })?;
        }
        self.wake = wake;
        if c.it.sim.control.live.load(Ordering::Relaxed) || self.show.is_empty() {
            c.it.sim.control.values.lock().unwrap().1.insert(self.show.clone(), self.paths());
        }
        Ok(())
    }
    fn event(&self, t: f64) -> f64 {
        self.wake.iter().copied().filter(|w| *w > t + 1e-10 * t.abs().max(1e-3)).fold(f64::INFINITY, f64::min)
    }
    fn stores(&self) -> Vec<String> {
        self.stores.iter().map(|(d, _)| self.core.c.data[*d].name.clone()).collect()
    }
    fn stored(&self) -> &[(usize, Vec<f64>)] {
        &self.stored.1
    }
    fn chart(&self) -> Option<&Machine> {
        Some(self)
    }
    fn active(&self) -> Option<Vec<String>> {
        Some(self.paths())
    }
}
