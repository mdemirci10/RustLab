//! The equations of one physical network, and their solution.
//!
//! Parts add unknowns, linear rows, nonlinear laws and states (`x' = ...`). The linear rows
//! are eliminated once, before the simulation. A row that is left without an unknown ties
//! states together (capacitors in parallel, inertias on one shaft): one of these states
//! then follows from the others, and the derivative of the row takes its place among the
//! equations. What remains is x' = f(t, x, u), with a small system for the laws inside.
use super::units::Dims;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A value that changes with time from outside the equations.
#[derive(Clone, Debug)]
pub enum Src {
    Sine { amp: f64, w: f64, phase: f64 },
    /// An input of the network; whether it may be taken as constant between steps.
    In { k: usize, steps: bool },
    /// Something the network remembers: whether a thyristor has fired, or a breaker is open.
    Flag { k: usize },
}
pub type Terms = Vec<(usize, f64)>;
/// `sum(terms) + sum(sources) + c = 0`
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub terms: Terms,
    pub src: Vec<(usize, f64)>,
    pub c: f64,
    /// The part the row belongs to.
    pub at: usize,
}
pub struct State {
    pub var: usize,
    /// The derivative, as a sum over unknowns.
    pub rhs: Terms,
    pub init: f64,
    /// Which of several states that depend on each other keep their own initial value.
    pub rank: u8,
}
/// Residual from the values, the segment of a curve in pieces, and room for the partial derivatives.
type Curve = Box<dyn Fn(&[f64], u32, &mut [f64]) -> f64>;
type Choose = Box<dyn Fn(&[f64]) -> u32>;
type Marks = Box<dyn Fn(&[f64], &mut dyn FnMut(f64))>;
/// One nonlinear equation.
pub struct Law {
    pub vars: Vec<usize>,
    pub f: Curve,
    pub piece: Option<Choose>,
    /// Values whose change of sign marks a bend or a jump.
    pub marks: Option<Marks>,
    pub at: usize,
}
type Next = Box<dyn Fn(&[f64], f64, f64) -> f64>;
/// A value that changes only at steps of the simulation, by a rule: the values it looks at,
/// itself and the time give the new one.
pub struct Flag {
    pub vars: Vec<usize>,
    pub init: f64,
    pub next: Next,
    /// Values whose change of sign may change it.
    pub marks: Option<Marks>,
}
pub struct Var {
    pub name: String,
    pub dims: Dims,
    pub at: usize,
}
#[derive(Default)]
pub struct Net {
    pub vars: Vec<Var>,
    pub rows: Vec<Row>,
    pub states: Vec<State>,
    pub laws: Vec<Law>,
    pub srcs: Vec<Src>,
    pub flags: Vec<Flag>,
    /// Names of the parts, for messages.
    pub parts: Vec<String>,
}
/// Why a network has no unique solution, with the parts involved.
#[derive(Debug, PartialEq)]
pub enum Fault {
    /// Equations that contradict or repeat each other.
    Clash(Vec<usize>),
    /// An input whose derivative is needed.
    Slope(usize, Vec<usize>),
    /// Quantities nothing determines.
    Loose(Vec<usize>),
}

impl Net {
    pub fn var(&mut self, name: &str, dims: Dims) -> usize {
        self.vars.push(Var { name: name.into(), dims, at: self.parts.len().saturating_sub(1) });
        self.vars.len() - 1
    }
    pub fn row(&mut self, terms: &[(usize, f64)]) {
        self.row_with(terms, &[], 0.0);
    }
    pub fn row_with(&mut self, terms: &[(usize, f64)], src: &[(usize, f64)], c: f64) {
        self.rows.push(Row { terms: terms.to_vec(), src: src.to_vec(), c, at: self.parts.len().saturating_sub(1) });
    }
    pub fn state(&mut self, var: usize, rhs: &[(usize, f64)], init: f64, rank: u8) {
        self.states.push(State { var, rhs: rhs.to_vec(), init, rank });
    }
    pub fn law(&mut self, vars: &[usize], f: impl Fn(&[f64], u32, &mut [f64]) -> f64 + 'static) -> &mut Law {
        self.laws.push(Law { vars: vars.to_vec(), f: Box::new(f), piece: None, marks: None, at: self.parts.len().saturating_sub(1) });
        self.laws.last_mut().unwrap()
    }
    /// Remember something. What comes back can be used like any other unknown.
    pub fn flag(&mut self, vars: &[usize], init: f64, next: impl Fn(&[f64], f64, f64) -> f64 + 'static, marks: impl Fn(&[f64], &mut dyn FnMut(f64)) + 'static) -> usize {
        self.flags.push(Flag { vars: vars.to_vec(), init, next: Box::new(next), marks: Some(Box::new(marks)) });
        let (s, v) = (self.source(Src::Flag { k: self.flags.len() - 1 }), self.var("flag", [0; 5]));
        self.row_with(&[(v, 1.0)], &[(s, -1.0)], 0.0);
        v
    }
    pub fn source(&mut self, s: Src) -> usize {
        self.srcs.push(s);
        self.srcs.len() - 1
    }
}
impl Law {
    pub fn pieces(&mut self, f: impl Fn(&[f64]) -> u32 + 'static) -> &mut Law {
        self.piece = Some(Box::new(f));
        self
    }
    pub fn marks(&mut self, f: impl Fn(&[f64], &mut dyn FnMut(f64)) + 'static) -> &mut Law {
        self.marks = Some(Box::new(f));
        self
    }
}

/// A sum over columns, sorted by column.
type Sum = Vec<(usize, f64)>;
/// a + m*b. What cancels but for rounding becomes exactly zero, so that small but
/// genuine coefficients can be told from noise.
fn add(a: &Sum, m: f64, b: &Sum) -> Sum {
    let mut o = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        let (p, q) = (a.get(i).map_or(usize::MAX, |x| x.0), b.get(j).map_or(usize::MAX, |x| x.0));
        if p < q {
            o.push(a[i]);
            i += 1;
        } else if q < p {
            o.push((q, m * b[j].1));
            j += 1;
        } else {
            let (x, y) = (a[i].1, m * b[j].1);
            if (x + y).abs() > 1e-13 * (x.abs() + y.abs()) {
                o.push((p, x + y));
            }
            i += 1;
            j += 1;
        }
    }
    o
}
fn get(s: &Sum, k: usize) -> Option<f64> {
    s.binary_search_by_key(&k, |x| x.0).ok().map(|i| s[i].1)
}
fn dot(s: &Sum, w: &[f64]) -> f64 {
    s.iter().map(|(k, a)| a * w[*k]).sum()
}

/// The network after elimination: everything as sums over
/// `[states, unknowns of the laws, sources and two derivatives of each, 1]`.
#[derive(Clone)]
pub struct Solver {
    pub nx: usize,
    nq: usize,
    srcs: Vec<Src>,
    /// The states kept, as numbers of `Net::states`.
    pub kept: Vec<usize>,
    pub x0: Vec<f64>,
    dx: Vec<Sum>,
    /// Every unknown of the network.
    vars: Vec<Sum>,
    laws: Vec<(Rc<Law>, Vec<Sum>)>,
    /// What the network remembers: rules, what they look at, and the present values.
    flags: Vec<(Rc<Flag>, Vec<Sum>)>,
    held: Vec<f64>,
    /// Inputs that matter for each unknown of the laws.
    reach: Vec<BTreeSet<usize>>,
    /// Sources stand still, as in a steady state.
    still: bool,
    /// The states after an implicit step, if the network takes its own.
    now: Vec<Sum>,
    // The point computed last.
    w: Vec<f64>,
    pieces: Vec<u32>,
    fresh: bool,
}

struct Work<'a> {
    net: &'a Net,
    /// Unknowns already expressed by others.
    done: BTreeMap<usize, (Sum, BTreeSet<usize>)>,
    /// Which done rows mention a column.
    used: Vec<BTreeSet<usize>>,
    /// Follow which parts a row came from; only needed to explain a fault.
    trace: bool,
}
impl Work<'_> {
    fn resolve(&self, mut s: Sum, who: &mut BTreeSet<usize>) -> Sum {
        while let Some((k, a)) = s.iter().find(|(k, _)| self.done.contains_key(k)).copied() {
            let (d, w) = &self.done[&k];
            s.retain(|x| x.0 != k);
            s = add(&s, a, d);
            if self.trace {
                who.extend(w);
            }
        }
        s
    }
    /// Take column `k` of the row as known through the others.
    fn solve(&mut self, k: usize, s: Sum, who: BTreeSet<usize>) {
        let a = get(&s, k).unwrap();
        let s: Sum = s.into_iter().filter(|x| x.0 != k).map(|(c, v)| (c, -v / a)).collect();
        for i in std::mem::take(&mut self.used[k]) {
            let (old, mut from) = self.done.remove(&i).unwrap();
            let Some(m) = get(&old, k) else {
                self.done.insert(i, (old, from));
                continue;
            };
            let rest: Sum = old.into_iter().filter(|x| x.0 != k).collect();
            let new = add(&rest, m, &s);
            if self.trace {
                from.extend(&who);
            }
            new.iter().for_each(|(c, _)| {
                self.used[*c].insert(i);
            });
            self.done.insert(i, (new, from));
        }
        s.iter().for_each(|(c, _)| {
            self.used[*c].insert(k);
        });
        self.done.insert(k, (s, who));
    }
}

impl Net {
    /// Eliminate the linear equations.
    pub fn reduce(self) -> Result<Solver, Fault> {
        match self.eliminate(false) {
            Ok(done) => self.pack(done),
            Err(f) => Err(self.eliminate(true).err().unwrap_or(f)),
        }
    }
    fn eliminate(&self, trace: bool) -> Result<BTreeMap<usize, Sum>, Fault> {
        let (nz, ns) = (self.vars.len(), self.srcs.len());
        let one = nz + 3 * ns;
        let state: BTreeMap<usize, usize> = self.states.iter().enumerate().map(|(i, s)| (s.var, i)).collect();
        let mut w = Work { net: self, done: BTreeMap::new(), used: vec![BTreeSet::new(); one + 1], trace };
        let sum = |t: &mut dyn Iterator<Item = (usize, f64)>| t.fold(vec![], |s: Sum, (k, a)| if a == 0.0 { s } else { add(&s, 1.0, &vec![(k, a)]) });
        let mut todo: Vec<(Sum, BTreeSet<usize>)> = self.rows.iter().map(|r| {
            let mut t = r.terms.iter().copied().chain(r.src.iter().map(|(k, a)| (nz + k, *a))).chain((r.c != 0.0).then_some((one, r.c)));
            (sum(&mut t), BTreeSet::from([r.at]))
        }).collect();
        // Short rows first keep the sums short.
        todo.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
        while let Some((s, mut who)) = todo.pop() {
            let s = w.resolve(s, &mut who);
            let best = |keep: &dyn Fn(usize) -> Option<i32>| s.iter().filter(|x| x.0 < nz).filter_map(|x| keep(x.0).map(|r| (r, x.1.abs(), x.0))).max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            if let Some((_, _, k)) = best(&|k| (!state.contains_key(&k)).then_some(0)) {
                w.solve(k, s, who);
                continue;
            }
            // Only states are left: one of them depends on the others.
            let Some((_, _, k)) = best(&|k| state.get(&k).map(|i| -(self.states[*i].rank as i32))) else {
                return Err(Fault::Clash(who.into_iter().collect()));
            };
            let mut d: Sum = vec![];
            for (k, a) in &s {
                if *k < nz {
                    d = add(&d, *a, &sum(&mut self.states[state[k]].rhs.iter().copied()));
                } else if *k < nz + 2 * ns {
                    let j = (k - nz) % ns;
                    match &w.net.srcs[j] {
                        Src::Sine { .. } | Src::Flag { .. } | Src::In { steps: true, .. } => d = add(&d, 1.0, &vec![(k + ns, *a)]),
                        Src::In { k, .. } => return Err(Fault::Slope(*k, who.into_iter().collect())),
                    }
                } else if *k < one {
                    return Err(Fault::Clash(who.into_iter().collect()));
                }
            }
            w.solve(k, s, who.clone());
            todo.push((d, who));
        }
        Ok(w.done.into_iter().map(|(k, v)| (k, v.0)).collect())
    }
    fn pack(self, done: BTreeMap<usize, Sum>) -> Result<Solver, Fault> {
        let (nz, ns) = (self.vars.len(), self.srcs.len());
        let states: BTreeSet<usize> = self.states.iter().map(|s| s.var).collect();
        let kept: Vec<usize> = (0..self.states.len()).filter(|i| !done.contains_key(&self.states[*i].var)).collect();
        let free: Vec<usize> = (0..nz).filter(|k| !done.contains_key(k) && !states.contains(k)).collect();
        let (nx, nq) = (kept.len(), free.len());
        if nq != self.laws.len() {
            return Err(if nq > self.laws.len() { Fault::Loose(parts_of(&self, &free)) } else { Fault::Clash(self.laws.iter().map(|l| l.at).collect()) });
        }
        // New numbers for the columns.
        let mut col = vec![0; nz + 3 * ns + 1];
        kept.iter().enumerate().for_each(|(i, s)| col[self.states[*s].var] = i);
        free.iter().enumerate().for_each(|(i, k)| col[*k] = nx + i);
        (0..=3 * ns).for_each(|i| col[nz + i] = nx + nq + i);
        let map = |s: &Sum| {
            let mut v: Sum = s.iter().map(|(k, a)| (col[*k], *a)).collect();
            v.sort_by_key(|x| x.0);
            v
        };
        let vars: Vec<Sum> = (0..nz).map(|k| done.get(&k).map_or_else(|| vec![(col[k], 1.0)], &map)).collect();
        let dx = kept.iter().map(|i| self.states[*i].rhs.iter().fold(vec![], |s, (k, a)| add(&s, *a, &vars[*k]))).collect();
        let x0: Vec<f64> = kept.iter().map(|i| self.states[*i].init).collect();
        let laws: Vec<(Rc<Law>, Vec<Sum>)> = self.laws.into_iter().map(|l| {
            let v = l.vars.iter().map(|k| vars[*k].clone()).collect();
            (Rc::new(l), v)
        }).collect();
        let flags: Vec<(Rc<Flag>, Vec<Sum>)> = self.flags.into_iter().map(|f| {
            let v = f.vars.iter().map(|k| vars[*k].clone()).collect();
            (Rc::new(f), v)
        }).collect();
        let held = flags.iter().map(|f| f.0.init).collect();
        let mut s = Solver { nx, nq, flags, held, srcs: self.srcs, kept, x0, dx, vars, laws, reach: vec![], still: false, now: vec![], w: vec![0.0; nx + nq + 3 * ns + 1], pieces: vec![], fresh: false };
        *s.w.last_mut().unwrap() = 1.0;
        s.pieces = vec![0; nq];
        s.reach = s.coupling();
        Ok(s)
    }
}
fn parts_of(n: &Net, vars: &[usize]) -> Vec<usize> {
    vars.iter().map(|k| n.vars[*k].at).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Solve a*x = b in place, after bringing rows and columns to one scale.
fn lu(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for r in 0..n {
        let m = a[r * n..r * n + n].iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if !(m > 0.0 && m.is_finite()) {
            return false;
        }
        a[r * n..r * n + n].iter_mut().for_each(|v| *v /= m);
        b[r] /= m;
    }
    let mut size = vec![0.0f64; n];
    for c in 0..n {
        size[c] = (0..n).fold(0.0f64, |m, r| m.max(a[r * n + c].abs()));
        if size[c] == 0.0 {
            return false;
        }
        (0..n).for_each(|r| a[r * n + c] /= size[c]);
    }
    for c in 0..n {
        let p = (c..n).max_by(|i, j| a[i * n + c].abs().total_cmp(&a[j * n + c].abs())).unwrap();
        if !(a[p * n + c].abs() > 1e-15) {
            return false;
        }
        if p != c {
            (0..n).for_each(|k| a.swap(p * n + k, c * n + k));
            b.swap(p, c);
        }
        for r in c + 1..n {
            let m = a[r * n + c] / a[c * n + c];
            if m != 0.0 {
                (c..n).for_each(|k| a[r * n + k] -= m * a[c * n + k]);
                b[r] -= m * b[c];
            }
        }
    }
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|k| a[r * n + k] * b[k]).sum();
        b[r] = (b[r] - s) / a[r * n + r];
    }
    (0..n).for_each(|c| b[c] /= size[c]);
    b.iter().all(|v| v.is_finite())
}

/// How a step in time is taken by the network itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    /// Backward Euler.
    Euler,
    Trapezoid,
}
impl Solver {
    /// The same network after one implicit step of size `h`: what were states are now what
    /// is known from the step before (see `carry`), and `now` gives the new states.
    pub fn stepped(&self, h: f64, how: Step) -> Option<Solver> {
        let (n, g) = (self.nx, if how == Step::Euler { h } else { h / 2.0 });
        // x = p + g*(A*x + rest), so x = inv(1 - g*A)*(p + g*rest)
        let mut m = vec![0.0; n * n];
        let rest: Vec<Sum> = self.dx.iter().enumerate().map(|(i, d)| {
            m[i * n + i] += 1.0;
            d.iter().filter(|x| x.0 < n).for_each(|x| m[i * n + x.0] -= g * x.1);
            let mut r: Sum = vec![(i, 1.0)];
            r.extend(d.iter().filter(|x| x.0 >= n).map(|x| (x.0, x.1 * g)));
            r
        }).collect();
        let mut now: Vec<Sum> = vec![vec![]; n];
        for j in 0..n {
            let mut e = vec![0.0; n];
            e[j] = 1.0;
            if !lu(&mut m.clone(), &mut e, n) {
                return None;
            }
            (0..n).filter(|i| e[*i] != 0.0).for_each(|i| now[i] = add(&now[i], e[i], &rest[j]));
        }
        let put = |s: &Sum| s.iter().filter(|x| x.0 < n).fold(s.iter().filter(|x| x.0 >= n).copied().collect(), |o: Sum, (k, a)| add(&o, *a, &now[*k]));
        let all = |v: &[Sum]| v.iter().map(put).collect::<Vec<_>>();
        let mut s = self.clone();
        s.vars = all(&self.vars);
        s.dx = all(&self.dx);
        s.laws = self.laws.iter().map(|(l, v)| (l.clone(), all(v))).collect();
        s.flags = self.flags.iter().map(|(f, v)| (f.clone(), all(v))).collect();
        s.now = now;
        s.fresh = false;
        s.reach = s.coupling();
        Some(s)
    }
    /// The states after the step.
    pub fn states(&self) -> Vec<f64> {
        self.now.iter().map(|s| dot(s, &self.w)).collect()
    }
    /// What the next step has to know, from the states `x` at the present point.
    pub fn carry(&self, x: Vec<f64>, h: f64, how: Step) -> Vec<f64> {
        if how == Step::Euler { x } else { x.iter().zip(&self.dx).map(|(x, d)| x + h / 2.0 * dot(d, &self.w)).collect() }
    }
    /// Take over what `o` remembers and where its laws were.
    pub fn follow(&mut self, o: &Solver) {
        self.held = o.held.clone();
        self.pieces = o.pieces.clone();
        self.w[self.nx..self.nx + self.nq].copy_from_slice(&o.w[o.nx..o.nx + o.nq]);
        self.fresh = false;
    }
    /// States at which nothing changes any more, with inputs and sources as they are at `t`.
    /// Integrators whose input is zero keep their value. None if there are none.
    pub fn steady(&mut self, t: f64, x: &[f64], u: &[f64]) -> Option<Vec<f64>> {
        let (mut x, mut h) = (x.to_vec(), 1e-6);
        self.still = true;
        let mut found = None;
        // Longer and longer steps of backward Euler; the last ones are Newton steps in effect.
        let mut calm = 0;
        for _ in 0..400 {
            let mut s = self.stepped(h, Step::Euler)?;
            s.follow(self);
            let mut good = s.at(t, &x, u);
            for _ in 0..50 {
                if !good || !s.remember(t) {
                    break;
                }
                s.fresh = false;
                good = s.at(t, &x, u);
            }
            let new = if good { s.states() } else { vec![f64::NAN] };
            if new.iter().any(|v| !v.is_finite()) {
                h /= 8.0;
                if h < 1e-15 {
                    break;
                }
                continue;
            }
            let near = x.iter().zip(&new).all(|(a, b)| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-6));
            self.follow(&s);
            x = new;
            calm = if near && h >= 1e8 { calm + 1 } else { 0 };
            if calm == 2 {
                found = Some(x);
                break;
            }
            h = (h * 8.0).min(1e8);
        }
        self.still = false;
        self.fresh = false;
        found
    }
    /// Inputs behind each unknown of the laws; laws that share an unknown share them.
    fn coupling(&self) -> Vec<BTreeSet<usize>> {
        let mut group: Vec<usize> = (0..self.nq).collect();
        fn root(g: &[usize], mut i: usize) -> usize {
            while g[i] != i {
                i = g[i];
            }
            i
        }
        let mut ins: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); self.nq];
        let of = |v: &[Sum]| v.iter().flatten().map(|x| x.0).filter(|k| (self.nx..self.nx + self.nq).contains(k)).map(|k| k - self.nx).collect::<Vec<_>>();
        for (_, v) in &self.laws {
            let q = of(v);
            for k in &q {
                let (a, b) = (root(&group, q[0]), root(&group, *k));
                group[a] = b;
            }
        }
        for (_, v) in &self.laws {
            if let Some(q) = of(v).first() {
                let g = root(&group, *q);
                v.iter().for_each(|s| self.inputs(s, &mut ins[g]));
            }
        }
        (0..self.nq).map(|q| ins[root(&group, q)].clone()).collect()
    }
    fn inputs(&self, s: &Sum, o: &mut BTreeSet<usize>) {
        let (from, ns) = (self.nx + self.nq, self.srcs.len());
        for (k, _) in s.iter().filter(|x| x.0 >= from && x.0 < from + 3 * ns) {
            if let Src::In { k, .. } = &self.srcs[(k - from) % ns] {
                o.insert(*k);
            }
        }
    }
    /// The inputs on which an unknown depends directly.
    pub fn needs(&self, var: usize) -> BTreeSet<usize> {
        let mut o = BTreeSet::new();
        self.inputs(&self.vars[var], &mut o);
        self.vars[var].iter().filter(|x| x.0 >= self.nx && x.0 < self.nx + self.nq).for_each(|x| o.extend(&self.reach[x.0 - self.nx]));
        o
    }
    /// Whether anything but inputs moves it.
    pub fn moves(&self) -> bool {
        self.nx > 0 || !self.flags.is_empty() || self.srcs.iter().any(|s| matches!(s, Src::Sine { .. }))
    }
    /// Move to a point. False if the laws have no solution that could be found.
    pub fn at(&mut self, t: f64, x: &[f64], u: &[f64]) -> bool {
        let (nx, nq, ns) = (self.nx, self.nq, self.srcs.len());
        let mut same = self.fresh;
        let mut set = |w: &mut f64, v: f64| {
            same &= *w == v;
            *w = v;
        };
        (0..nx).for_each(|i| set(&mut self.w[i], x[i]));
        for (i, s) in self.srcs.iter().enumerate() {
            let v = match s {
                Src::Sine { amp, w, phase } => {
                    let (s, c) = (w * t + phase).sin_cos();
                    if self.still { [amp * s, 0.0, 0.0] } else { [amp * s, amp * w * c, -amp * w * w * s] }
                }
                Src::In { k, .. } => [u[*k], 0.0, 0.0],
                Src::Flag { k } => [self.held[*k], 0.0, 0.0],
            };
            (0..3).for_each(|d| set(&mut self.w[nx + nq + d * ns + i], v[d]));
        }
        if same {
            return true;
        }
        self.fresh = self.w.iter().all(|v| v.is_finite()) && self.settle();
        self.fresh
    }
    /// Solve the laws, starting from the last solution.
    fn settle(&mut self) -> bool {
        if self.nq == 0 {
            return true;
        }
        let r = self.nx..self.nx + self.nq;
        let old = self.w[r.clone()].to_vec();
        if self.newton(false, 40) {
            return true;
        }
        // Change one piece at a time, always the first that does not fit: this cannot go round in circles.
        self.w[r.clone()].copy_from_slice(&old);
        for _ in 0..50 + 20 * self.nq {
            if !self.newton(true, 60) {
                break;
            }
            let off = (0..self.nq).find(|i| self.piece(*i).is_some_and(|p| p != self.pieces[*i]));
            let Some(i) = off else { return true };
            self.pieces[i] = self.piece(i).unwrap();
        }
        self.w[r.clone()].fill(0.0);
        if self.newton(false, 200) {
            return true;
        }
        self.w[r].copy_from_slice(&old);
        false
    }
    fn piece(&self, i: usize) -> Option<u32> {
        let (l, v) = &self.laws[i];
        l.piece.as_ref().map(|p| p(&v.iter().map(|s| dot(s, &self.w)).collect::<Vec<_>>()))
    }
    /// Residuals, the matrix of their derivatives, and how large rounding makes a residual.
    fn residual(&self, j: &mut [f64], r: &mut [f64], noise: &mut [f64]) {
        let n = self.nq;
        j.fill(0.0);
        for (i, (l, s)) in self.laws.iter().enumerate() {
            let v: Vec<f64> = s.iter().map(|s| dot(s, &self.w)).collect();
            let mut g = vec![0.0; v.len()];
            r[i] = (l.f)(&v, self.pieces[i], &mut g);
            noise[i] = 0.0;
            for (k, s) in s.iter().enumerate() {
                for (c, a) in s {
                    noise[i] += (g[k] * a * self.w[*c]).abs();
                    if *c >= self.nx && *c < self.nx + n {
                        j[i * n + c - self.nx] += g[k] * a;
                    }
                }
            }
        }
    }
    fn newton(&mut self, hold: bool, most: usize) -> bool {
        let n = self.nq;
        let (mut j, mut r, mut noise) = (vec![0.0; n * n], vec![0.0; n], vec![0.0; n]);
        for step in 0..most {
            let mut moved = false;
            if !hold {
                for i in 0..n {
                    if let Some(p) = self.piece(i) {
                        moved |= p != self.pieces[i];
                        self.pieces[i] = p;
                    }
                }
            }
            self.residual(&mut j, &mut r, &mut noise);
            if !r.iter().all(|v| v.is_finite()) {
                return false;
            }
            // Exactly at a bend rounding can make the pieces alternate for ever.
            let slack = if step < 8 { 1e-14 } else { 1e-11 };
            if (step > 0 || !moved) && r.iter().zip(&noise).all(|(r, n)| r.abs() <= slack * n) {
                return true;
            }
            // How each residual counts in the search along the step.
            let size: Vec<f64> = (0..n).map(|i| j[i * n..i * n + n].iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300)).collect();
            let worst = |r: &[f64]| r.iter().zip(&size).fold(0.0f64, |m, (r, s)| m.max(r.abs() / s));
            let before = worst(&r);
            let mut d = r.clone();
            if !lu(&mut j, &mut d, n) {
                return false;
            }
            let old = self.w[self.nx..self.nx + n].to_vec();
            let mut k = 1.0;
            loop {
                (0..n).for_each(|i| self.w[self.nx + i] = old[i] - k * d[i]);
                if step < 12 || k < 1e-4 {
                    break;
                }
                self.residual(&mut j, &mut r, &mut noise);
                if worst(&r) < before {
                    break;
                }
                k /= 2.0;
            }
            let small = (0..n).all(|i| d[i].abs() * k <= 1e-11 * self.w[self.nx + i].abs());
            let fits = hold || (0..n).all(|i| self.piece(i).is_none_or(|p| p == self.pieces[i]));
            if small && fits {
                return true;
            }
        }
        // Rounding may keep the last digits moving.
        self.residual(&mut j, &mut r, &mut noise);
        let fits = hold || (0..n).all(|i| self.piece(i).is_none_or(|p| p == self.pieces[i]));
        fits && r.iter().zip(&noise).all(|(r, n)| r.abs() <= 1e-10 * n)
    }
    /// Value of an unknown at the present point.
    pub fn value(&self, var: usize) -> f64 {
        dot(&self.vars[var], &self.w)
    }
    pub fn slopes(&self, dx: &mut [f64]) {
        self.dx.iter().zip(dx).for_each(|(s, d)| *d = dot(s, &self.w));
    }
    pub fn marks(&self, push: &mut dyn FnMut(f64)) {
        for (l, v) in &self.laws {
            if let Some(m) = &l.marks {
                m(&v.iter().map(|s| dot(s, &self.w)).collect::<Vec<_>>(), push);
            }
        }
        for (f, v) in &self.flags {
            if let Some(m) = &f.marks {
                m(&v.iter().map(|s| dot(s, &self.w)).collect::<Vec<_>>(), push);
            }
        }
    }
    pub fn recalls(&self) -> bool {
        !self.flags.is_empty()
    }
    /// Apply the rules of what is remembered at the present point. True if anything changed.
    pub fn remember(&mut self, t: f64) -> bool {
        let mut moved = false;
        for (k, (f, v)) in self.flags.iter().enumerate() {
            let new = (f.next)(&v.iter().map(|s| dot(s, &self.w)).collect::<Vec<_>>(), self.held[k], t);
            moved |= new != self.held[k];
            self.held[k] = new;
        }
        moved
    }
    /// The parts whose laws cannot be solved for their unknowns at the present point.
    pub fn stuck(&self) -> Vec<usize> {
        self.laws.iter().map(|l| l.0.at).collect::<BTreeSet<_>>().into_iter().collect()
    }
    /// The largest slope of `slopes` by the states: how stiff the network is.
    pub fn speed(&mut self, t: f64, u: &[f64]) -> f64 {
        let x = self.x0.clone();
        let mut a = vec![vec![0.0; self.nx]; self.nx];
        let mut base = vec![0.0; self.nx];
        if !self.at(t, &x, u) {
            return 0.0;
        }
        self.slopes(&mut base);
        for j in 0..self.nx {
            let mut y = x.clone();
            let h = 1e-6 * y[j].abs().max(1e-3);
            y[j] += h;
            if !self.at(t, &y, u) {
                return 0.0;
            }
            let mut d = vec![0.0; self.nx];
            self.slopes(&mut d);
            (0..self.nx).for_each(|i| a[i][j] = (d[i] - base[i]) / h);
        }
        // Power iteration on the squared matrix copes with pairs of complex values.
        let mut v = vec![1.0; self.nx];
        let mut grow = 0.0;
        for k in 0..60 {
            let w: Vec<f64> = a.iter().map(|r| r.iter().zip(&v).map(|(a, b)| a * b).sum()).collect();
            let n = w.iter().fold(0.0f64, |m, x| m.max(x.abs()));
            if n == 0.0 || !n.is_finite() {
                return 0.0;
            }
            if k >= 20 {
                grow += n.ln() / 40.0;
            }
            v = w.into_iter().map(|x| x / n).collect();
        }
        grow.exp()
    }
}
