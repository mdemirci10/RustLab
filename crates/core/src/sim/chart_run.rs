//! How state charts run: the order in which states are left and entered, transitions
//! tried, and events passed on follows the semantics Stateflow documents.
use super::chart::{head, label, Chart, Data, Kind, Scope};
use super::chart_code::{class, margins, Code, Compiler};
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
/// Class and dimensions of a data item, where they are fixed.
#[derive(Clone, Default)]
struct Shape {
    class: Option<Class>,
    dims: Option<Vec<usize>>,
}
enum Many {
    /// `after` and `before`.
    Once,
    /// `every`.
    Often,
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
        let (s, name) = (&self.shapes[d], &self.c.data[d].name);
        if matches!(v, Value::Struct(_)) && s.class.is_none() {
            return Ok(v.clone());
        }
        let t = v.tensor().map_err(|_| MError::new("Stateflow:data", format!("Chart data must be numbers; '{name}' is not.")))?;
        if t.im.is_some() || t.re.is_empty() {
            return err(format!("Chart data must be real numbers and not empty; '{name}' is not."));
        }
        let class = s.class.unwrap_or(if t.class == Class::Char { Class::Double } else { t.class });
        let dims = s.dims.clone().unwrap_or(t.dims.clone());
        let n: usize = dims.iter().product();
        if n != t.re.len() && !(self.c.c && t.re.len() == 1) {
            return err(format!("The size of '{name}' changed in the chart: it is {}, not {}.", dims_str(&dims, "x"), dims_str(&t.dims, "x")));
        }
        if class == t.class && dims == t.dims {
            return Ok(v.clone());
        }
        let one = |x: f64| match class {
            Class::Logical => (x != 0.0) as u8 as f64,
            Class::Single => x as f32 as f64,
            // C cuts off the fraction, MATLAB rounds.
            c => c.int_range().map_or(x, |(lo, hi)| if x.is_nan() { 0.0 } else { if self.c.c { x.trunc() } else { x.round() }.clamp(lo, hi) }),
        };
        Ok(Value::Num(Rc::new(Tensor::with_class(dims, (0..n).map(|i| one(super::kernel::at(&t.re, i))).collect(), class))))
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
        let to = c.real(to.or(c.c.data[e].owner));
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
        let path = match self.flow(it, ways, at)? {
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
        }
        if !self.act(it, &c.acts[i].entry, i, Guard::On(i))? {
            return Ok(false);
        }
        if down.is_empty() { self.enter_inside(it, i) } else { self.enter_group(it, i, down) }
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
            for d in (0..c.first.len()).filter(|d| c.c.data[*d].scope == Scope::Temp && c.c.data[*d].owner.is_none()) {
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
        if begun { self.inside(it, c.n)? } else { self.enter_inside(it, c.n).map(|_| ())? }
        self.s.borrow_mut().woke = self.t;
        Ok(())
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
                (Kind::Matlab, Some(k)) => {
                    let r = self.call(it, k, given, Guard::None)?.unwrap_or_default();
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
            if st.kind != Kind::Matlab {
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
        "is" => one(run.event.get() == Some(index(1, c.c.data.len())?)),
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
                _ => Ok(vec![now.into()]),
            }
        }
        _ => err("This function works inside charts only."),
    }
}

/// Numbers of times named in `after(n, sec)`, as expressions.
fn delays(s: &str) -> Vec<(String, Many)> {
    let mut o = vec![];
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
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
            _ => continue,
        };
        while c.get(i) == Some(&' ') {
            i += 1;
        }
        let Some(e) = (c.get(i) == Some(&'(')).then(|| super::chart::closing(&c, i)).flatten() else { continue };
        let v = split_top(&c[i + 1..e - 1].iter().collect::<String>());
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
}
impl Machine {
    pub fn new(it: &mut Interp, vars: &Vars, src: &str, path: &str) -> R<Machine> {
        let mut c = Chart::parse(src)?;
        let mut states = vec![];
        for d in (0..c.data.len()).filter(|d| c.data[*d].continuous).collect::<Vec<_>>() {
            let x = c.data[d].clone();
            if !c.continuous || !matches!(x.scope, Scope::Local | Scope::Output) || !matches!(x.ty.as_str(), "" | "double") {
                return err(format!("Continuous data such as '{}' must be local, of type double, and in a chart with the option 'continuous'.", x.name));
            }
            states.push((d, c.data.len()));
            c.data.push(Data { name: format!("{}_dot", x.name), scope: Scope::Local, init: String::new(), continuous: false, active: None, id: 0, ..x });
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
        let (mut shapes, mut first) = (vec![], vec![]);
        for d in &c.data {
            let own = d.owner.is_some_and(|o| c.states[o].kind.func());
            let given = class(d)?;
            let bus = d.ty.trim().starts_with("Bus:");
            let mut s = Shape { class: given.or((!own && !bus && !matches!(d.scope, Scope::Input | Scope::Parameter | Scope::Constant)).then_some(Class::Double)), dims: None };
            if d.active.is_some() {
                s.class = Some(Class::Logical);
            }
            let size = d.size.trim();
            if !size.is_empty() && size != "-1" {
                let v = eval_in(it, vars, &format!("[{size}]")).and_then(|v| v.tensor().cloned()).map_err(|e| MError::new("Stateflow:data", format!("Size of the chart data '{}': {}", d.name, e.msg)))?;
                if v.re.is_empty() || v.re.iter().any(|x| !(*x >= 1.0 && x.fract() == 0.0 && *x < 1e6)) {
                    return err(format!("The size '{size}' of the chart data '{}' is not valid.", d.name));
                }
                let v: Vec<usize> = v.re.iter().map(|x| *x as usize).collect();
                s.dims = Some(if v.len() == 1 { vec![v[0], 1] } else { v });
            }
            let text = match d.scope {
                // A parameter has the value of the variable with its name.
                Scope::Parameter => &d.name,
                _ => d.init.trim(),
            };
            let mut v: Value = 0.0.into();
            if !d.scope.event() && d.scope != Scope::Input && !text.is_empty() {
                v = eval_in(it, vars, text).map_err(|e| MError::new("Stateflow:data", format!("{} '{}': {}", if d.scope == Scope::Parameter { "Chart parameter" } else { "Initial value of the chart data" }, d.name, e.msg)))?;
            }
            if d.scope == Scope::Constant && d.init.trim().is_empty() {
                return err(format!("The chart constant '{}' has no value.", d.name));
            }
            if d.scope.event() {
                s = Shape { class: Some(Class::Double), dims: Some(vec![1, 1]) };
            }
            if let (Some(q), Value::Num(t)) = (&s.dims, &v) {
                // One number fills the whole item.
                if t.re.len() == 1 {
                    v = Value::Num(Rc::new(Tensor::with_class(q.clone(), vec![t.re[0]; q.iter().product()], t.class)));
                }
            }
            if s.dims.is_none() && !own && d.scope != Scope::Input {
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
        let mut core = Core { n, up, kids, outer, inner, default, history, ways: vec![], acts: vec![], funcs: vec![], shapes, first, changes: false, c };
        for d in 0..core.first.len() {
            if core.c.data[d].scope != Scope::Input {
                core.first[d] = core.shaped(d, &core.first[d])?;
            }
        }
        for (i, k) in core.c.trans.iter().enumerate().filter(|k| k.1.from.is_none_or(|f| core.c.states[f].kind.round())) {
            if k.parent.is_some_and(|p| core.c.states[p].kind.func()) && core.c.states[k.to].kind != Kind::Junction {
                return err(format!("Transition {} of a function leads to the state '{}'.", i + 1, core.c.path(k.to)));
            }
        }
        let (mut ways, mut acts, mut funcs, mut wait, mut marks) = (vec![], vec![], vec![], vec![], vec![]);
        let c = core.c.clone();
        let mut k = Compiler::new(it, &c, vars);
        for (i, t) in c.trans.iter().enumerate() {
            let (ev, cond, ca, ta) = label(&t.label)?;
            // Names are looked up from the state that holds the transition.
            let st = t.parent.or(t.from);
            let ev = words(&ev);
            let test = match (ev.is_empty(), cond.is_empty()) {
                (true, _) => cond.clone(),
                (_, true) => format!("({ev})"),
                _ => format!("({ev}) && ({cond})"),
            };
            let from = core.origins(i);
            for (d, many) in delays(&test) {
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
            ways.push(Way { test: k.code(&test, true, st)?, act: k.code(&ca, false, st)?, then: k.code(&ta, false, st)? });
        }
        for (i, s) in c.states.iter().enumerate() {
            let at = Some(i);
            let mut on = vec![];
            for (e, a) in &s.on {
                let e = words(e);
                for (d, many) in delays(&e) {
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
        }
        core.changes = k.changes;
        (core.ways, core.acts, core.funcs) = (ways, acts, funcs);
        let pick = |s: Scope| (0..c.data.len()).filter(|i| c.data[*i].scope == s && c.data[*i].owner.is_none()).collect::<Vec<_>>();
        let mut outs = pick(Scope::Output);
        outs.extend(pick(Scope::EventOut));
        Ok(Machine { inputs: pick(Scope::Input), events: pick(Scope::EventIn), outs, states, delays: wait, margins: marks, marks: vec![], s: Now::default(), new: None, x: Default::default(), wake: vec![], show: path.into(), core: Rc::new(core) })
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
        for (k, d) in self.inputs.iter().enumerate() {
            let v = u.value(k);
            // A whole number may arrive as double, but nothing is rounded in silence.
            let w = self.core.shaped(*d, &v)?;
            if let (Value::Num(a), Value::Num(b)) = (&v, &w) {
                if a.class != b.class && a.re != b.re {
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
        let mut k = 0;
        for d in &self.outs {
            for v in &s.data[*d].tensor()?.re {
                o[k] = *v;
                k += 1;
            }
        }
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
        below(c, &self.s, c.n, &mut o);
        o
    }
}
/// Events joined by `or` or `|`.
fn words(e: &str) -> String {
    e.replace('\n', " ").split_whitespace().map(|w| if w == "or" { "|" } else { w }).collect::<Vec<_>>().join(" ").replace("||", "|").replace('|', "||")
}
impl Kernel for Machine {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        let v = self.outs.iter().map(|i| {
            let t = self.core.first[*i].tensor()?;
            let dims = match t.dims[..] {
                // Without a declared size, a row is a plain vector as well.
                [r, c] if r == 1 || c == 1 => vec![r * c],
                _ => t.dims.clone(),
            };
            Ok(Ty::new(dims, t.class))
        }).collect::<R<Vec<_>>>()?;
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
        self.s = Now { data: c.first.clone(), on: vec![false; c.n], child: vec![None; n], since: vec![f64::NAN; n], ticks: vec![0.0; n], counts: vec![vec![0.0; m]; n], woke: f64::NEG_INFINITY, ..Default::default() };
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
            if let Some(a) = self.core.c.data[*d].active {
                s.data[*d] = s.on[a].into();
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
                        wake.push(since + match d.many {
                            Many::Once => n,
                            Many::Often if n > 0.0 => n * (((c.t - since) / n + 1e-9).floor() + 1.0),
                            Many::Often => continue,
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
    fn chart(&self) -> Option<&Machine> {
        Some(self)
    }
    fn active(&self) -> Option<Vec<String>> {
        Some(self.paths())
    }
}
