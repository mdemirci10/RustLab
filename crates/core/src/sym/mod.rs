//! Symbolic expressions: exact arithmetic with automatic simplification.
//!
//! Expressions are built only through `add`, `mul`, `pow`, `fun` and `rel`, which keep them
//! in a canonical form: flat sorted sums and products with like terms collected.
mod api;
pub mod big;
mod calc;
mod cond;
mod eval;
mod int;
mod limit;
mod matrix;
mod ode;
mod poly;
pub(crate) mod print;
mod simplify;
mod solve;
mod trans;

pub use api::{binary, call, conj, define, display_name, function, has_variables, index, is_fun, not, same, subs_index, to_sym, truth};
use big::{Flt, Int, Rat};
pub use print::text;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct S(Rc<Sx>);

#[derive(PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Sx {
    Num(Cx),
    Const(K),
    Var(Rc<str>),
    Pow(S, S),
    Fun(Rc<str>, Vec<S>),
    Add(Vec<S>),
    Mul(Vec<S>),
    Rel(Rl, S, S),
    /// A symbolic function `f(x)`; only at the top of an expression.
    Lam(Vec<Rc<str>>, S),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum K {
    Pi,
    Euler,
    Inf,
    NaN,
}
/// `a > b` is stored as `b < a`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rl {
    Eq,
    Ne,
    Lt,
    Le,
}
impl std::ops::Deref for S {
    type Target = Sx;
    fn deref(&self) -> &Sx {
        &self.0
    }
}
impl Ord for S {
    fn cmp(&self, o: &S) -> Ordering {
        if Rc::ptr_eq(&self.0, &o.0) { Ordering::Equal } else { self.0.cmp(&o.0) }
    }
}
impl PartialOrd for S {
    fn partial_cmp(&self, o: &S) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// Real number: exact, or floating point made by `vpa`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Re {
    Q(Rat),
    F(Flt),
}
use Re::{F, Q};
impl Re {
    pub fn is_zero(&self) -> bool {
        match self {
            Q(a) => a.is_zero(),
            F(a) => a.is_zero(),
        }
    }
    pub fn is_neg(&self) -> bool {
        match self {
            Q(a) => a.is_neg(),
            F(a) => a.is_neg(),
        }
    }
    pub fn to_f64(&self) -> f64 {
        match self {
            Q(a) => a.to_f64(),
            F(a) => a.to_f64(),
        }
    }
    pub fn flt(&self, p: u32) -> Flt {
        match self {
            Q(a) => Flt::from_rat(a, p),
            F(a) => a.with(p.min(a.p)),
        }
    }
    fn op(&self, o: &Re, q: impl Fn(&Rat, &Rat) -> Rat, f: impl Fn(&Flt, &Flt) -> Flt) -> Re {
        match (self, o) {
            (Q(a), Q(b)) => Q(q(a, b)),
            (F(a), b) => F(f(a, &b.flt(a.p))),
            (a, F(b)) => F(f(&a.flt(b.p), b)),
        }
    }
    fn add(&self, o: &Re) -> Re {
        if o.is_zero() { self.clone() } else if self.is_zero() { o.clone() } else { self.op(o, |a, b| a + b, |a, b| a + b) }
    }
    fn mul(&self, o: &Re) -> Re {
        if matches!(self, Q(a) if a.is_zero()) || matches!(o, Q(a) if a.is_zero()) {
            return Q(Rat::zero());
        }
        self.op(o, |a, b| a * b, |a, b| a * b)
    }
    fn neg(&self) -> Re {
        match self {
            Q(a) => Q(-a),
            F(a) => F(-a),
        }
    }
    fn div(&self, o: &Re) -> Re {
        self.op(o, |a, b| a / b, |a, b| a / b)
    }
}
/// Complex number.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Cx {
    pub re: Re,
    pub im: Re,
}
impl Cx {
    pub fn real(r: Rat) -> Cx {
        Cx { re: Q(r), im: Q(Rat::zero()) }
    }
    pub fn int(n: i64) -> Cx {
        Cx::real(Rat::int(n))
    }
    pub fn flt(re: Flt, im: Flt) -> Cx {
        Cx { re: F(re), im: if im.is_zero() { Q(Rat::zero()) } else { F(im) } }
    }
    pub fn is_real(&self) -> bool {
        self.im.is_zero()
    }
    pub fn is_zero(&self) -> bool {
        self.re.is_zero() && self.im.is_zero()
    }
    pub fn is_one(&self) -> bool {
        self.is_real() && match &self.re { Q(a) => a.is_one(), F(a) => a.rat().is_one() }
    }
    pub fn exact(&self) -> bool {
        matches!((&self.re, &self.im), (Q(_), Q(_)))
    }
    /// Does the first nonzero part have a minus sign?
    pub fn is_neg(&self) -> bool {
        self.re.is_neg() || self.re.is_zero() && self.im.is_neg()
    }
    pub fn add(&self, o: &Cx) -> Cx {
        Cx { re: self.re.add(&o.re), im: self.im.add(&o.im) }
    }
    pub fn mul(&self, o: &Cx) -> Cx {
        if self.is_real() && o.is_real() {
            return Cx { re: self.re.mul(&o.re), im: Q(Rat::zero()) };
        }
        Cx { re: self.re.mul(&o.re).add(&self.im.mul(&o.im).neg()), im: self.re.mul(&o.im).add(&self.im.mul(&o.re)) }
    }
    pub fn neg(&self) -> Cx {
        Cx { re: self.re.neg(), im: self.im.neg() }
    }
    pub fn conj(&self) -> Cx {
        Cx { re: self.re.clone(), im: self.im.neg() }
    }
    /// 1/self for a nonzero number.
    pub fn inv(&self) -> Cx {
        if self.is_real() {
            return Cx { re: Q(Rat::one()).div(&self.re), im: Q(Rat::zero()) };
        }
        let m = self.re.mul(&self.re).add(&self.im.mul(&self.im));
        Cx { re: self.re.div(&m), im: self.im.neg().div(&m) }
    }
    pub fn powi(&self, n: i64) -> Cx {
        if let (Q(r), true) = (&self.re, self.is_real()) {
            return Cx::real(r.pow(n));
        }
        let (mut r, mut b, mut k) = (Cx::int(1), if n < 0 { self.inv() } else { self.clone() }, n.unsigned_abs());
        while k > 0 {
            if k & 1 == 1 {
                r = r.mul(&b);
            }
            b = b.mul(&b);
            k >>= 1;
        }
        r
    }
    pub fn c64(&self) -> (f64, f64) {
        (self.re.to_f64(), self.im.to_f64())
    }
}

// ---- limits on work ----

thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
    static ASSUMED: RefCell<BTreeMap<Rc<str>, Assume>> = const { RefCell::new(BTreeMap::new()) };
    /// Assumed ends other than zero.
    static BOUNDS: RefCell<BTreeMap<Rc<str>, Bounds>> = const { RefCell::new(BTreeMap::new()) };
    static DIGITS: Cell<u32> = const { Cell::new(32) };
}
const BUDGET: Duration = Duration::from_millis(3500);
/// Give the outermost call a limited time; algorithms ask `late` and settle for less.
pub fn timed<T>(f: impl FnOnce() -> T) -> T {
    let old = DEADLINE.get();
    if old.is_none() {
        DEADLINE.set(Some(Instant::now() + BUDGET));
    }
    let r = f();
    DEADLINE.set(old);
    r
}
/// Run `f` with at most `ms` milliseconds of what is left.
pub fn within<T>(ms: u64, f: impl FnOnce() -> T) -> T {
    let old = DEADLINE.get();
    let t = Instant::now() + Duration::from_millis(ms);
    DEADLINE.set(Some(old.map_or(t, |o| o.min(t))));
    let r = f();
    DEADLINE.set(old);
    r
}
pub fn late() -> bool {
    DEADLINE.get().is_some_and(|t| Instant::now() > t)
}
/// A panic must not leave the deadline of its call behind.
pub fn reset_time() {
    DEADLINE.set(None);
}
pub fn digits() -> u32 {
    DIGITS.get()
}

// ---- assumptions ----

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Assume {
    pub real: bool,
    pub int: bool,
    pub rational: bool,
    /// Known sign: -1 or 1; 0 when unknown.
    pub sign: i8,
    /// The value 0 is allowed besides `sign`.
    pub zero: bool,
}
pub fn assume(v: &str, a: Option<Assume>) {
    ASSUMED.with_borrow_mut(|m| match a {
        Some(a) => drop(m.insert(v.into(), a)),
        None => {
            m.remove(v);
            BOUNDS.with_borrow_mut(|b| b.remove(v));
        }
    })
}
/// Lower and upper end, each with whether the end itself is left out.
pub type Bounds = [Option<(S, bool)>; 2];
pub fn bounds(v: &str) -> Bounds {
    BOUNDS.with_borrow(|m| m.get(v).cloned().unwrap_or_default())
}
pub fn set_bounds(v: &str, b: Bounds) {
    BOUNDS.with_borrow_mut(|m| if b == Bounds::default() { m.remove(v) } else { m.insert(v.into(), b) });
}
/// An end of a sum of variables with known ends (0: the lower one).
fn end_of(e: &S, side: usize) -> Option<(S, bool)> {
    match &**e {
        Sx::Num(c) if c.is_real() => Some((e.clone(), false)),
        Sx::Const(k) if *k != K::NaN && e.as_inf().is_none() => Some((e.clone(), false)),
        Sx::Var(v) => bounds(v)[side].clone().or_else(|| {
            let a = assumed(v);
            (a.sign == if side == 0 { 1 } else { -1 }).then(|| (n(0), !a.zero))
        }),
        Sx::Add(v) => {
            let mut open = false;
            let l = v.iter().map(|x| end_of(x, side).map(|(x, o)| { open |= o; x })).collect::<Option<Vec<S>>>()?;
            Some((add(l), open))
        }
        Sx::Mul(v) if has_var(e) => {
            let (c, x): (Vec<S>, Vec<S>) = v.iter().cloned().partition(|k| !has_var(k));
            let c = mul(c);
            let s = sign_num(&c)?;
            let (b, open) = end_of(&mul(x), if s > 0 { side } else { 1 - side })?;
            (s != 0).then(|| (c * b, open))
        }
        _ => None,
    }
}
fn bounded() -> bool {
    BOUNDS.with_borrow(|m| !m.is_empty())
}
pub fn assumed(v: &str) -> Assume {
    ASSUMED.with_borrow(|m| m.get(v).copied().unwrap_or_default())
}
/// Known to be an integer, also by assumption.
fn is_integer(e: &S) -> bool {
    match &**e {
        Sx::Num(_) => e.int().is_some(),
        Sx::Var(v) => assumed(v).int,
        Sx::Add(v) | Sx::Mul(v) => v.iter().all(is_integer),
        Sx::Pow(b, k) => is_integer(b) && k.int().is_some_and(|k| k > 0),
        _ => false,
    }
}
pub fn all_assumed() -> Vec<(Rc<str>, Assume)> {
    ASSUMED.with_borrow(|m| m.iter().map(|(k, a)| (k.clone(), *a)).collect())
}
/// Run `f` while `v` is known to be positive.
pub fn with_positive<T>(v: &str, f: impl FnOnce() -> T) -> T {
    let old = ASSUMED.with_borrow(|m| m.get(v).copied());
    assume(v, Some(Assume { real: true, sign: 1, ..Default::default() }));
    let r = f();
    assume(v, old);
    r
}
pub fn is_real(e: &S) -> bool {
    match &**e {
        Sx::Num(c) => c.is_real(),
        Sx::Const(k) => *k != K::NaN,
        Sx::Var(v) => assumed(v).real,
        Sx::Add(v) | Sx::Mul(v) => v.iter().all(is_real),
        Sx::Pow(b, x) => is_real(b) && (x.int().is_some() || is_real(x) && nonneg(b)),
        Sx::Fun(n, a) => match &**n {
            "exp" | "sin" | "cos" | "tan" | "cot" | "sinh" | "cosh" | "tanh" | "asinh" | "atan" | "erf" | "erfc" | "sign" | "heaviside" | "floor" | "ceil" | "round" | "gamma" | "dirac" | "sinint" => a.iter().all(is_real),
            "abs" | "real" | "imag" => true,
            "log" | "cosint" | "ei" => nonneg(&a[0]),
            _ => false,
        },
        _ => false,
    }
}
/// Certainly real and not negative.
pub fn nonneg(e: &S) -> bool {
    match &**e {
        Sx::Num(c) => c.is_real() && !c.re.is_neg(),
        Sx::Const(k) => *k != K::NaN,
        Sx::Var(v) => assumed(v).sign == 1,
        Sx::Pow(b, x) => nonneg(b) && is_real(x) || is_real(b) && x.int().is_some_and(|k| k % 2 == 0),
        Sx::Mul(v) => v.iter().all(nonneg) || !has_var(e) && sign_num(e) == Some(1),
        Sx::Add(v) => v.iter().all(nonneg) || !has_var(e) && sign_num(e) == Some(1) || bounded() && has_var(e) && end_of(e, 0).is_some_and(|(b, _)| sign_num(&b).is_some_and(|s| s >= 0)),
        Sx::Fun(n, a) => match &**n {
            "exp" | "cosh" => is_real(&a[0]),
            "abs" => true,
            "asin" | "atan" | "sinh" | "tanh" | "erf" => nonneg(&a[0]),
            _ => !has_var(e) && sign_num(e) == Some(1),
        },
        _ => false,
    }
}
/// Certainly real and greater than zero.
pub fn positive(e: &S) -> bool {
    match &**e {
        Sx::Num(c) => c.is_real() && !c.re.is_neg() && !c.re.is_zero(),
        Sx::Const(k) => *k != K::NaN,
        Sx::Var(v) => { let a = assumed(v); a.sign == 1 && !a.zero }
        Sx::Pow(b, x) => positive(b) && is_real(x),
        Sx::Mul(v) if has_var(e) => v.iter().all(positive),
        Sx::Add(v) if has_var(e) => v.iter().all(nonneg) && v.iter().any(positive) || bounded() && end_of(e, 0).is_some_and(|(b, open)| sign_num(&b).is_some_and(|s| s > 0 || s == 0 && open)),
        Sx::Fun(n, a) if matches!(&**n, "exp" | "cosh") => is_real(&a[0]),
        _ => !has_var(e) && sign_num(e) == Some(1),
    }
}
/// Sign of a real constant found numerically; None if it is not real or too close to zero.
pub fn sign_num(e: &S) -> Option<i32> {
    if let Sx::Num(c) = &**e {
        return if !c.is_real() { None } else if c.re.is_zero() { Some(0) } else if c.re.is_neg() { Some(-1) } else { Some(1) };
    }
    match e.as_inf() {
        Some(s) => return Some(s),
        None if has_var(e) => return None,
        _ => {}
    }
    let c = eval::number(e, 30)?;
    let (r, i) = c.c64();
    if i.abs() > 1e-20 * r.abs() || r.abs() < 1e-24 { None } else { Some(if r < 0.0 { -1 } else { 1 }) }
}
pub fn sign_of(e: &S) -> Option<i32> {
    if e.is_zero() { Some(0) } else if positive(e) { Some(1) } else if positive(&-e) { Some(-1) } else { sign_num(e) }
}

// ---- constructors ----

pub fn mk(e: Sx) -> S {
    S(Rc::new(e))
}
pub fn n(x: i64) -> S {
    mk(Sx::Num(Cx::int(x)))
}
pub fn q(a: i64, b: i64) -> S {
    rat(Rat::of(a, b))
}
pub fn rat(r: Rat) -> S {
    mk(Sx::Num(Cx::real(r)))
}
pub fn cx(c: Cx) -> S {
    mk(Sx::Num(c))
}
pub fn im() -> S {
    cx(Cx { re: Q(Rat::zero()), im: Q(Rat::one()) })
}
pub fn var(v: &str) -> S {
    mk(Sx::Var(v.into()))
}
pub fn pi() -> S {
    mk(Sx::Const(K::Pi))
}
pub fn inf() -> S {
    mk(Sx::Const(K::Inf))
}
pub fn nan() -> S {
    mk(Sx::Const(K::NaN))
}
pub fn zero() -> S {
    n(0)
}
pub fn sqrt(e: &S) -> S {
    pow(e, &q(1, 2))
}
pub fn raw(name: &str, a: Vec<S>) -> S {
    mk(Sx::Fun(name.into(), a))
}
pub fn f(name: &str, x: &S) -> S {
    fun(name, vec![x.clone()])
}

impl S {
    pub fn cx(&self) -> Option<&Cx> {
        if let Sx::Num(c) = &**self { Some(c) } else { None }
    }
    /// Exact real rational value.
    pub fn rat(&self) -> Option<&Rat> {
        match &**self {
            Sx::Num(Cx { re: Q(r), im }) if im.is_zero() => Some(r),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        self.rat().and_then(|r| r.small())
    }
    pub fn is_zero(&self) -> bool {
        self.cx().is_some_and(|c| c.is_zero())
    }
    pub fn is_one(&self) -> bool {
        self.cx().is_some_and(|c| c.is_one())
    }
    pub fn is_nan(&self) -> bool {
        matches!(**self, Sx::Const(K::NaN))
    }
    /// Sign of an infinity.
    pub fn as_inf(&self) -> Option<i32> {
        match &**self {
            Sx::Const(K::Inf) => Some(1),
            Sx::Mul(v) if v.len() == 2 && matches!(*v[1], Sx::Const(K::Inf)) => v[0].cx().filter(|c| c.is_real()).map(|c| if c.is_neg() { -1 } else { 1 }),
            _ => None,
        }
    }
    pub fn as_var(&self) -> Option<&Rc<str>> {
        if let Sx::Var(v) = &**self { Some(v) } else { None }
    }
    /// Argument of the one-argument function `name`.
    pub fn arg(&self, name: &str) -> Option<&S> {
        match &**self {
            Sx::Fun(n, a) if &**n == name && a.len() == 1 => Some(&a[0]),
            _ => None,
        }
    }
    pub fn powi(&self, k: i64) -> S {
        pow(self, &n(k))
    }
    pub fn terms(&self) -> Vec<S> {
        if let Sx::Add(v) = &**self { v.clone() } else { vec![self.clone()] }
    }
    pub fn factors(&self) -> Vec<S> {
        if let Sx::Mul(v) = &**self { v.clone() } else { vec![self.clone()] }
    }
    /// Base and exponent; the exponent is 1 for anything but powers.
    pub fn base_exp(&self) -> (S, S) {
        if let Sx::Pow(b, e) = &**self { (b.clone(), e.clone()) } else { (self.clone(), n(1)) }
    }
    /// Direct subexpressions.
    pub fn kids(&self) -> Vec<S> {
        match &**self {
            Sx::Add(v) | Sx::Mul(v) | Sx::Fun(_, v) => v.clone(),
            Sx::Pow(a, b) | Sx::Rel(_, a, b) => vec![a.clone(), b.clone()],
            Sx::Lam(_, b) => vec![b.clone()],
            _ => vec![],
        }
    }
    /// The same operation on other operands.
    pub fn map(&self, g: &mut dyn FnMut(&S) -> S) -> S {
        match &**self {
            Sx::Add(v) => add(v.iter().map(g).collect()),
            Sx::Mul(v) => mul(v.iter().map(g).collect()),
            Sx::Pow(a, b) => pow(&g(a), &g(b)),
            Sx::Fun(n, v) => fun(n, v.iter().map(g).collect()),
            Sx::Rel(o, a, b) => rel(*o, &g(a), &g(b)),
            Sx::Lam(p, b) => mk(Sx::Lam(p.clone(), g(b))),
            _ => self.clone(),
        }
    }
    /// Number of nodes.
    pub fn size(&self) -> usize {
        1 + match &**self {
            Sx::Add(v) | Sx::Mul(v) | Sx::Fun(_, v) => v.iter().map(|x| x.size()).sum(),
            Sx::Pow(a, b) | Sx::Rel(_, a, b) => a.size() + b.size(),
            Sx::Lam(_, b) => b.size(),
            _ => 0,
        }
    }
    pub fn any(&self, g: &mut dyn FnMut(&S) -> bool) -> bool {
        g(self) || match &**self {
            Sx::Add(v) | Sx::Mul(v) | Sx::Fun(_, v) => v.iter().any(|x| x.any(g)),
            Sx::Pow(a, b) | Sx::Rel(_, a, b) => a.any(g) || b.any(g),
            Sx::Lam(_, b) => b.any(g),
            _ => false,
        }
    }
    pub fn has(&self, x: &S) -> bool {
        self.any(&mut |e| e == x)
    }
}
macro_rules! op {
    ($t:ident, $m:ident, |$a:ident, $b:ident| $e:expr) => {
        impl $t<&S> for &S {
            type Output = S;
            fn $m(self, o: &S) -> S {
                let ($a, $b) = (self, o);
                $e
            }
        }
        impl $t<S> for &S {
            type Output = S;
            fn $m(self, o: S) -> S {
                $t::$m(self, &o)
            }
        }
        impl $t<&S> for S {
            type Output = S;
            fn $m(self, o: &S) -> S {
                $t::$m(&self, o)
            }
        }
        impl $t<S> for S {
            type Output = S;
            fn $m(self, o: S) -> S {
                $t::$m(&self, &o)
            }
        }
    };
}
op!(Add, add, |a, b| add(vec![a.clone(), b.clone()]));
op!(Sub, sub, |a, b| add(vec![a.clone(), -b]));
op!(Mul, mul, |a, b| mul(vec![a.clone(), b.clone()]));
op!(Div, div, |a, b| mul(vec![a.clone(), pow(b, &n(-1))]));
impl Neg for &S {
    type Output = S;
    fn neg(self) -> S {
        mul(vec![n(-1), self.clone()])
    }
}
impl Neg for S {
    type Output = S;
    fn neg(self) -> S {
        -&self
    }
}

/// Numeric coefficient and the rest of a term.
pub fn split(e: &S) -> (Cx, S) {
    match &**e {
        Sx::Num(c) => (c.clone(), n(1)),
        Sx::Mul(v) => match v[0].cx() {
            Some(c) => (c.clone(), if v.len() == 2 { v[1].clone() } else { mk(Sx::Mul(v[1..].to_vec())) }),
            None => (Cx::int(1), e.clone()),
        },
        _ => (Cx::int(1), e.clone()),
    }
}
/// `c * t` for a term without its own coefficient.
fn scaled(c: Cx, t: &S) -> S {
    if c.is_zero() {
        return n(0);
    }
    if c.is_one() {
        return t.clone();
    }
    match &**t {
        Sx::Num(d) => cx(c.mul(d)),
        Sx::Mul(v) => {
            let mut w = Vec::with_capacity(v.len() + 1);
            w.push(cx(c));
            w.extend(v.iter().cloned());
            mk(Sx::Mul(w))
        }
        Sx::Add(v) => add(v.iter().map(|x| { let (d, r) = split(x); scaled(c.mul(&d), &r) }).collect()),
        _ => mk(Sx::Mul(vec![cx(c), t.clone()])),
    }
}

pub fn add(v: Vec<S>) -> S {
    let mut c = Cx::int(0);
    let mut t: Vec<(S, Cx)> = Vec::with_capacity(v.len());
    let mut infs = vec![];
    for e in &v {
        let one = std::slice::from_ref(e);
        for x in if let Sx::Add(w) = &**e { w } else { one } {
            match &**x {
                Sx::Num(d) => c = c.add(d),
                Sx::Const(K::NaN) => return nan(),
                _ => match x.as_inf() {
                    Some(s) => infs.push(s),
                    None => {
                        let (d, r) = split(x);
                        t.push((r, d));
                    }
                },
            }
        }
    }
    if let Some(s) = infs.first() {
        return if infs.iter().any(|x| x != s) { nan() } else { mul(vec![n(*s as i64), inf()]) };
    }
    t.sort_by(|a, b| a.0.cmp(&b.0));
    let mut o: Vec<S> = Vec::with_capacity(t.len() + 1);
    if !c.is_zero() {
        o.push(cx(c));
    }
    let mut i = 0;
    while i < t.len() {
        let mut d = t[i].1.clone();
        let mut j = i + 1;
        while j < t.len() && t[j].0 == t[i].0 {
            d = d.add(&t[j].1);
            j += 1;
        }
        if !d.is_zero() {
            o.push(scaled(d, &t[i].0));
        }
        i = j;
    }
    match o.len() {
        0 => n(0),
        1 => o.pop().unwrap(),
        _ => mk(Sx::Add(o)),
    }
}

/// Argument of an exponential as coefficient and primitive part.
fn exp_key(u: &S) -> (S, Cx) {
    let lead = |c: &Cx| c.exact() && (c.is_real() || c.re.is_zero());
    match &**u {
        Sx::Num(c) if lead(c) => (if c.is_real() { n(1) } else { im() }, if c.is_real() { c.clone() } else { Cx { re: c.im.clone(), im: Q(Rat::zero()) } }),
        Sx::Add(v) => {
            let c = split(&v[v.len() - 1]).0;
            if lead(&c) && c.is_real() { (scaled(c.inv(), u), c) } else { (u.clone(), Cx::int(1)) }
        }
        _ => {
            let (c, r) = split(u);
            if !lead(&c) {
                (u.clone(), Cx::int(1))
            } else if c.is_real() {
                (r, c)
            } else {
                (scaled(Cx { re: Q(Rat::zero()), im: Q(Rat::one()) }, &r), Cx { re: c.im, im: Q(Rat::zero()) })
            }
        }
    }
}
/// Prime factors found by trial division; what is left counts as prime.
fn small_primes(m: &Int) -> Vec<(Int, i64)> {
    let (mut m, mut v) = (m.clone(), vec![]);
    let mut p = 2i64;
    while p < 5000 && !m.is_one() {
        let d = Int::S(p);
        if &d * &d > m {
            break;
        }
        let mut k = 0;
        loop {
            let (a, r) = m.divrem(&d);
            if !r.is_zero() {
                break;
            }
            m = a;
            k += 1;
        }
        if k > 0 {
            v.push((d, k));
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if !m.is_one() {
        for k in [2, 3, 5] {
            let r = m.root(k);
            if r.pow(k) == m {
                v.push((r, k as i64));
                return v;
            }
        }
        v.push((m, 1));
    }
    v
}
/// Numbers under fractional powers, as prime -> exponent; the key -1 stands for (-1)^e.
type Radicals = BTreeMap<Int, Rat>;
fn add_radical(m: &mut Radicals, r: &Rat, e: &Rat) {
    let mut put = |p: Int, x: Rat| {
        let s = m.get(&p).map_or(x.clone(), |y| y + &x);
        m.insert(p, s);
    };
    if r.is_neg() {
        put(Int::S(-1), e.clone());
    }
    for (p, k) in small_primes(&r.n.abs()) {
        put(p, e * &Rat::int(k));
    }
    for (p, k) in small_primes(&r.d) {
        put(p, e * &Rat::int(-k));
    }
}
/// Write the radicals in normal form: exponents in (0,1), equal exponents under one root.
fn radical_factors(m: Radicals) -> (Cx, Vec<S>) {
    let mut c = Cx::int(1);
    let mut by: BTreeMap<Rat, Int> = BTreeMap::new();
    let mut o = vec![];
    for (p, e) in m {
        let k = e.floor();
        let fr = &e - &Rat::int(k.clone());
        let k = k.small().unwrap_or(0).clamp(-100_000, 100_000);
        c = c.mul(&Cx::real(Rat::int(p.clone()).pow(k)));
        if fr.is_zero() {
            continue;
        }
        if p == Int::S(-1) {
            if fr == Rat::of(1, 2) {
                c = c.mul(&Cx { re: Q(Rat::zero()), im: Q(Rat::one()) });
            } else {
                o.push(mk(Sx::Pow(n(-1), rat(fr))));
            }
            continue;
        }
        let b = by.remove(&fr).unwrap_or(Int::ONE);
        by.insert(fr, &b * &p);
    }
    o.extend(by.into_iter().map(|(e, b)| mk(Sx::Pow(rat(Rat::int(b)), rat(e)))));
    (c, o)
}

pub fn mul(v: Vec<S>) -> S {
    let mut c = Cx::int(1);
    let mut b: Vec<(S, S)> = vec![];
    let mut ex: Vec<(S, Cx)> = vec![];
    let mut rad = Radicals::new();
    let mut infinite = false;
    let mut todo = v;
    todo.reverse();
    while let Some(x) = todo.pop() {
        match &*x {
            Sx::Num(d) => c = c.mul(d),
            Sx::Const(K::NaN) => return nan(),
            Sx::Const(K::Inf) => infinite = true,
            Sx::Mul(w) => todo.extend(w.iter().rev().cloned()),
            Sx::Pow(p, e) => match (p.rat(), e.rat()) {
                (Some(r), Some(e)) => add_radical(&mut rad, r, e),
                _ => b.push((p.clone(), e.clone())),
            },
            Sx::Fun(f, a) if &**f == "exp" => ex.push(exp_key(&a[0])),
            _ => b.push((x.clone(), n(1))),
        }
        if todo.is_empty() {
            // Merge equal bases; a merged power may fall apart into new factors.
            b.sort_by(|x, y| x.0.cmp(&y.0));
            let mut o: Vec<(S, S)> = Vec::with_capacity(b.len());
            let mut i = 0;
            while i < b.len() {
                let mut j = i + 1;
                while j < b.len() && b[j].0 == b[i].0 {
                    j += 1;
                }
                if j == i + 1 {
                    o.push(b[i].clone());
                } else {
                    let e = add(b[i..j].iter().map(|x| x.1.clone()).collect());
                    match pow(&b[i].0, &e) {
                        r if matches!(&*r, Sx::Pow(p, _) if *p == b[i].0) || r == b[i].0 => o.push((b[i].0.clone(), e)),
                        r => todo.push(r),
                    }
                }
                i = j;
            }
            b = o;
            ex.sort_by(|x, y| x.0.cmp(&y.0));
            let mut o: Vec<(S, Cx)> = Vec::with_capacity(ex.len());
            for (u, k) in ex.drain(..) {
                match o.last_mut() {
                    Some(l) if l.0 == u => l.1 = l.1.add(&k),
                    _ => o.push((u, k)),
                }
            }
            ex = o;
        }
    }
    if infinite {
        let rest: Vec<S> = b.iter().map(|(p, e)| pow(p, e)).collect();
        let r = if rest.is_empty() && ex.is_empty() { Some(1) } else { rest.iter().chain(&ex.iter().map(|x| f("exp", &scaled(x.1.clone(), &x.0))).collect::<Vec<_>>()).map(sign_of).try_fold(1, |a, s| s.map(|s| a * s)) };
        return match r {
            _ if c.is_zero() => nan(),
            Some(0) => nan(),
            Some(s) if c.is_real() => {
                if (s < 0) != c.is_neg() { mk(Sx::Mul(vec![n(-1), inf()])) } else { inf() }
            }
            _ => {
                let mut w: Vec<S> = vec![cx(c), inf()];
                w.extend(rest);
                if w[0].is_one() {
                    w.remove(0);
                }
                mk(Sx::Mul(w))
            }
        };
    }
    if c.is_zero() {
        return n(0);
    }
    let mut o: Vec<S> = vec![];
    if !rad.is_empty() {
        let (d, r) = radical_factors(rad);
        c = c.mul(&d);
        o.extend(r);
    }
    for (u, k) in ex {
        let e = f("exp", &scaled(k, &u));
        match &*e {
            Sx::Num(d) => c = c.mul(d),
            Sx::Fun(..) => o.push(e),
            // exp of a logarithm or of a multiple of pi: start again with the plain factors.
            _ => {
                o.push(e);
                o.extend(b.into_iter().map(|(p, e)| pow(&p, &e)));
                o.push(cx(c));
                return mul(o);
            }
        }
    }
    o.extend(b.into_iter().map(|(p, e)| if e.is_one() { p } else { mk(Sx::Pow(p, e)) }));
    o.sort();
    match o.len() {
        0 => cx(c),
        1 => scaled(c, &o[0]),
        _ => {
            if !c.is_one() {
                o.insert(0, cx(c));
            }
            mk(Sx::Mul(o))
        }
    }
}

pub fn pow(b: &S, e: &S) -> S {
    if b.int() == Some(-1) && e.cx().is_none() && is_integer(&(e * q(1, 2))) {
        return n(1);
    }
    if b.is_nan() || e.is_nan() {
        return nan();
    }
    if e.is_zero() || b.is_one() {
        return n(1);
    }
    if e.is_one() {
        return b.clone();
    }
    if let Some(s) = e.as_inf() {
        return match eval::number(b, 20).filter(|_| !has_var(b)).map(|c| c.c64()) {
            Some((r, i)) if i == 0.0 && r >= 0.0 && r != 1.0 => if (r > 1.0) == (s > 0) { inf() } else { n(0) },
            _ => mk(Sx::Pow(b.clone(), e.clone())),
        };
    }
    if let Some(s) = b.as_inf() {
        if let Some(t) = sign_num(e) {
            if t < 0 {
                return n(0);
            }
            if s > 0 {
                return inf();
            }
            if let Some(k) = e.int() {
                return if k % 2 == 0 { inf() } else { b.clone() };
            }
        }
        return mk(Sx::Pow(b.clone(), e.clone()));
    }
    if b.is_zero() {
        return match sign_of(e) {
            Some(1) => n(0),
            Some(_) => nan(),
            None => mk(Sx::Pow(b.clone(), e.clone())),
        };
    }
    if let (Sx::Num(x), Sx::Num(y)) = (&**b, &**e) {
        if let Some(r) = num_pow(x, y) {
            return r;
        }
        return mk(Sx::Pow(b.clone(), e.clone()));
    }
    let k = e.int();
    match &**b {
        Sx::Pow(p, x) => {
            let shrinks = x.rat().is_some_and(|r| *r > Rat::int(-1) && *r <= Rat::one());
            if k.is_some() || shrinks || positive(p) && is_real(x) || nonneg(p) && positive(x) {
                return pow(p, &(x * e));
            }
            // (x^2)^(1/2) of something known to be negative or real
            if let (Some(m), Some(_)) = (x.int(), e.rat()) {
                if m % 2 == 0 && is_real(p) {
                    return if nonneg(&-p) { pow(&-p, &(x * e)) } else if (x * e).int().is_some_and(|k| k % 2 != 0) { pow(&f("abs", p), &(x * e)) } else { mk(Sx::Pow(b.clone(), e.clone())) };
                }
            }
        }
        Sx::Mul(v) => {
            if k.is_some() {
                return mul(v.iter().map(|x| pow(x, e)).collect());
            }
            // Positive factors may leave any power.
            let (mut out, mut stay) = (vec![], vec![]);
            for x in v {
                match &**x {
                    Sx::Num(c) if c.is_real() && c.exact() => {
                        let a = if c.is_neg() { c.neg() } else { c.clone() };
                        out.push(pow(&cx(a), e));
                        if c.is_neg() {
                            stay.push(n(-1));
                        }
                    }
                    _ if nonneg(x) => out.push(pow(x, e)),
                    _ => stay.push(x.clone()),
                }
            }
            if stay.len() < v.len() && !(out.len() == 1 && out[0].is_one()) {
                out.push(pow(&mul(stay), e));
                return mul(out);
            }
        }
        Sx::Fun(name, a) if &**name == "exp" && (k.is_some() || is_real(&a[0]) && is_real(e) || a[0].is_one()) => return f("exp", &(&a[0] * e)),
        Sx::Fun(name, a) if &**name == "abs" && k.is_some_and(|k| k % 2 == 0) && is_real(&a[0]) => return pow(&a[0], e),
        _ => {}
    }
    mk(Sx::Pow(b.clone(), e.clone()))
}
fn num_pow(x: &Cx, y: &Cx) -> Option<S> {
    if !x.exact() || !y.exact() {
        let p = eval::precision(&[x, y]);
        return eval::cpow(x, y, p).map(cx);
    }
    let (Q(e), true) = (&y.re, y.is_real()) else { return None };
    if let Some(k) = e.small() {
        let size = |r: &Re| if let Q(r) = r { r.n.bits() + r.d.bits() } else { 0 };
        // Leave numbers with too many digits as powers.
        if k.unsigned_abs() as usize * (size(&x.re) + size(&x.im) + if x.is_real() { 0 } else { 2 }) > 400_000 && !(x.is_real() && size(&x.re) <= 2) {
            return None;
        }
        return Some(cx(if x.is_real() && size(&x.re) <= 2 { x.powi(if k % 2 == 0 { 2 } else { 1 }) } else { x.powi(k) }));
    }
    if e.is_int() || e.d.bits() > 20 || e.n.bits() > 20 {
        return None;
    }
    let mut m = Radicals::new();
    if let (Q(r), true) = (&x.re, x.is_real()) {
        if r.n.bits().max(r.d.bits()) as i64 * (&e.abs()).floor().small()?.max(1) > 200_000 {
            return None;
        }
        add_radical(&mut m, r, e);
    } else if let (Q(i), true) = (&x.im, x.re.is_zero()) {
        // i = (-1)^(1/2)
        add_radical(&mut m, &i.abs(), e);
        let h = e * &Rat::of(if i.is_neg() { -1 } else { 1 }, 2);
        add_radical(&mut m, &Rat::int(-1), &h);
    } else if let (Q(a), Q(b), Some(1), 2) = (&x.re, &x.im, e.n.small(), e.d.small()?) {
        // sqrt(a + bi) when |a + bi| is rational
        let root = |r: &Rat| { let (p, q) = (r.n.root(2), r.d.root(2)); (p.pow(2) == r.n && q.pow(2) == r.d).then(|| Rat::new(p, q)) };
        let l = root(&(&(a * a) + &(b * b)))?;
        let h = Rat::of(1, 2);
        let (p, r) = (root(&(&(&l + a) * &h))?, root(&(&(&l - a) * &h))?);
        return Some(cx(Cx { re: Q(p), im: Q(if b.is_neg() { -&r } else { r }) }));
    } else {
        return None;
    }
    let (c, mut o) = radical_factors(m);
    Some(match o.len() {
        0 => cx(c),
        1 => scaled(c, &o[0]),
        _ => {
            o.sort();
            if !c.is_one() {
                o.insert(0, cx(c));
            }
            mk(Sx::Mul(o))
        }
    })
}

pub fn rel(o: Rl, a: &S, b: &S) -> S {
    mk(Sx::Rel(o, a.clone(), b.clone()))
}
/// Truth of a relation between numbers.
pub fn decide(e: &S) -> Option<bool> {
    match &**e {
        Sx::Num(c) => Some(!c.is_zero()),
        Sx::Rel(o, a, b) => {
            if a == b && !a.is_nan() {
                return Some(matches!(o, Rl::Eq | Rl::Le));
            }
            let d = if a.as_inf().is_some() || b.as_inf().is_some() { a - b } else { simplify::normal(&(a - b)) };
            let zero = d.is_zero();
            match o {
                Rl::Eq | Rl::Ne if zero => Some(*o == Rl::Eq),
                Rl::Eq | Rl::Ne if d.is_nan() => Some(*o == Rl::Ne),
                Rl::Eq | Rl::Ne if !has_var(&d) => match eval::number(&d, 40) {
                    Some(c) => { let (r, i) = c.c64(); Some((r.abs().max(i.abs()) < 1e-30) == (*o == Rl::Eq)) }
                    None => d.as_inf().map(|_| *o == Rl::Ne),
                },
                Rl::Eq | Rl::Ne => sign_of(&d).filter(|s| *s != 0).map(|_| *o == Rl::Ne),
                Rl::Lt | Rl::Le => match sign_of(&d) {
                    Some(s) => Some(s < 0 || s == 0 && *o == Rl::Le),
                    None if nonneg(&d) && *o == Rl::Lt => Some(false),
                    None if nonneg(&-&d) && *o == Rl::Le => Some(true),
                    None => None,
                },
            }
        }
        Sx::Fun(f, a) => match &**f {
            "and" => { let v: Vec<_> = a.iter().map(decide).collect(); if v.contains(&Some(false)) { Some(false) } else if v.iter().all(|x| *x == Some(true)) { Some(true) } else { None } }
            "or" => { let v: Vec<_> = a.iter().map(decide).collect(); if v.contains(&Some(true)) { Some(true) } else if v.iter().all(|x| *x == Some(false)) { Some(false) } else { None } }
            "not" => decide(&a[0]).map(|b| !b),
            "symtrue" => Some(true),
            "symfalse" => Some(false),
            "in" => { let v = &a[0]; let w = v.rat(); match (a[1].as_var().map_or("", |v| &**v), w) { ("integer", Some(r)) => Some(r.d.is_one()), ("rational", Some(_)) => Some(true), ("real", _) if is_real(v) => Some(true), ("integer", _) if is_integer(v) => Some(true), _ => None } }
            _ => None,
        },
        _ => None,
    }
}

// ---- functions ----

/// Rational q when `e` is q*pi.
pub fn pi_mult(e: &S) -> Option<Rat> {
    match &**e {
        Sx::Const(K::Pi) => Some(Rat::one()),
        Sx::Num(c) if c.is_zero() => Some(Rat::zero()),
        Sx::Mul(v) if v.len() == 2 && matches!(*v[1], Sx::Const(K::Pi)) => v[0].rat().cloned(),
        _ => None,
    }
}
fn pi_times(r: Rat) -> S {
    rat(r) * pi()
}
/// sin(q*pi) for 0 <= q <= 1/2 where a short closed form exists.
fn sin_table(q: &Rat) -> Option<S> {
    let (a, b) = (q.n.small()?, q.d.small()?);
    let r = |k: i64| sqrt(&n(k));
    let h = |k: i64, l: i64| self::q(k, l);
    Some(match (a, b) {
        (0, _) => n(0),
        (1, 2) => n(1),
        (1, 6) => h(1, 2),
        (1, 4) => r(2) * h(1, 2),
        (1, 3) => r(3) * h(1, 2),
        (1, 12) => (r(6) - r(2)) * h(1, 4),
        (5, 12) => (r(6) + r(2)) * h(1, 4),
        (1, 10) => (r(5) - n(1)) * h(1, 4),
        (3, 10) => (r(5) + n(1)) * h(1, 4),
        (1, 5) => r(2) * sqrt(&(n(5) - r(5))) * h(1, 4),
        (2, 5) => r(2) * sqrt(&(n(5) + r(5))) * h(1, 4),
        (1, 8) => sqrt(&(n(2) - r(2))) * h(1, 2),
        (3, 8) => sqrt(&(n(2) + r(2))) * h(1, 2),
        _ => return None,
    })
}
/// sin or cos of q*pi, reduced to the first quadrant.
fn sin_pi(q: &Rat, cos: bool) -> S {
    let half = Rat::of(1, 2);
    let q = if cos { q + &half } else { q.clone() };
    let two = Rat::int(2);
    let mut q = &q - &(&Rat::int((&q / &two).floor()) * &two);
    let mut s = 1;
    if q >= Rat::one() {
        q = &q - &Rat::one();
        s = -1;
    }
    if q > half {
        q = &Rat::one() - &q;
    }
    let r = sin_table(&q).unwrap_or_else(|| if cos { raw("cos", vec![pi_times(&half - &q)]) } else { raw("sin", vec![pi_times(q)]) });
    n(s) * r
}
fn tan_pi(q: &Rat) -> S {
    let mut q = q - &Rat::int(q.floor());
    let mut s = 1;
    if q > Rat::of(1, 2) {
        q = &Rat::one() - &q;
        s = -1;
    }
    let r = |k: i64| sqrt(&n(k));
    let t = match (q.n.small(), q.d.small()) {
        (Some(0), _) => n(0),
        (Some(1), Some(2)) => return inf(),
        (Some(1), Some(4)) => n(1),
        (Some(1), Some(6)) => r(3) * self::q(1, 3),
        (Some(1), Some(3)) => r(3),
        (Some(1), Some(12)) => n(2) - r(3),
        (Some(5), Some(12)) => n(2) + r(3),
        (Some(1), Some(8)) => r(2) - n(1),
        (Some(3), Some(8)) => r(2) + n(1),
        _ => raw("tan", vec![pi_times(q)]),
    };
    n(s) * t
}
/// q with g(q*pi) = v, where g has the closed forms above.
fn angle_of(v: &S, name: &str) -> Option<Rat> {
    if has_var(v) || v.size() > 40 {
        return None;
    }
    let (x, i) = eval::number(v, 20)?.c64();
    if i.abs() > 1e-15 {
        return None;
    }
    let t = match name {
        "asin" => x.asin(),
        "acos" => x.acos(),
        _ => x.atan(),
    } / std::f64::consts::PI * 120.0;
    if t.is_nan() || (t - t.round()).abs() > 1e-9 {
        return None;
    }
    let q = Rat::of(t.round() as i64, 120);
    let w = match name {
        "asin" => sin_pi(&q, false),
        "acos" => sin_pi(&q, true),
        _ => tan_pi(&q),
    };
    (w == *v || poly::expand(&(&w - v)).is_zero()).then_some(q)
}
/// -u when u starts with a minus sign, so that odd and even functions get one form.
fn flip(u: &S) -> Option<S> {
    let neg = match &**u {
        Sx::Num(c) => c.is_neg(),
        Sx::Mul(_) => split(u).0.is_neg(),
        Sx::Add(v) => {
            let i = v.iter().position(|x| x.cx().is_none())?;
            split(&v[i]).0.is_neg()
        }
        _ => false,
    };
    neg.then(|| -u)
}

/// Apply a function, evaluating what is known exactly. Unknown names stay as they are.
pub fn fun(name: &str, a: Vec<S>) -> S {
    if a.iter().any(|x| x.is_nan()) && !matches!(name, "piecewise" | "int" | "limit") {
        return nan();
    }
    if a.len() == 1 {
        if let Some(r) = fun1(name, &a[0]) {
            return r;
        }
    } else if let Some(r) = funn(name, &a) {
        return r;
    }
    raw(name, a)
}
fn fun1(name: &str, u: &S) -> Option<S> {
    let odd = || flip(u).map(|m| -f(name, &m));
    let even = || flip(u).map(|m| f(name, &m));
    if let Sx::Num(c) = &**u {
        if !c.exact() {
            let p = eval::precision(&[c]);
            if let Some(r) = eval::fun_num(name, c, p) {
                return Some(cx(r));
            }
        }
    }
    let half_pi = || pi() * q(1, 2);
    match name {
        "sin" | "cos" | "tan" | "cot" => {
            if u.as_inf().is_some() {
                return Some(nan());
            }
            if let Some(k) = pi_mult(u) {
                return Some(match name {
                    "sin" => sin_pi(&k, false),
                    "cos" => sin_pi(&k, true),
                    "tan" => tan_pi(&k),
                    _ if k.is_int() => inf(),
                    _ => { let r = sin_pi(&k, true) / sin_pi(&k, false); if r.any(&mut |e| e.arg("sin").is_some()) { raw("cot", vec![u.clone()]) } else { poly::expand(&r) } }
                });
            }
            // sin(n*pi) for integers n
            if u.any(&mut |k| matches!(**k, Sx::Const(K::Pi))) {
                let k = u / pi();
                if is_integer(&k) {
                    return Some(match name { "cos" => pow(&n(-1), &k), "cot" => inf(), _ => n(0) });
                }
            }
            // Take whole quarter turns out of a sum.
            if let Sx::Add(v) = &**u {
                for (i, t) in v.iter().enumerate() {
                    if let Some(k) = pi_mult(t).filter(|k| (k * &Rat::int(2)).is_int()) {
                        let mut w = v.clone();
                        w.remove(i);
                        let r = add(w);
                        let m = (&k * &Rat::int(2)).n.modulo(&Int::S(4)).small()?;
                        return Some(match (name, m) {
                            ("sin", 0) | ("cos", 0) | ("tan", 0 | 2) | ("cot", 0 | 2) => f(name, &r),
                            ("sin", 1) => f("cos", &r),
                            ("sin", 2) | ("cos", 2) => -f(name, &r),
                            ("sin", _) => -f("cos", &r),
                            ("cos", 1) => -f("sin", &r),
                            ("cos", _) => f("sin", &r),
                            ("tan", _) => -f("cot", &r),
                            _ => -f("tan", &r),
                        });
                    }
                }
            }
            if let Some(x) = u.arg(&format!("a{name}")) {
                return Some(x.clone());
            }
            if let Some(x) = u.arg("atan") {
                let r = sqrt(&(x.powi(2) + n(1)));
                return match name {
                    "sin" => Some(x / r),
                    "cos" => Some(n(1) / r),
                    _ => Some(n(1) / x),
                };
            }
            if let (Some(x), "cos") | (Some(x), "tan") = (u.arg("asin"), name) {
                let r = sqrt(&(n(1) - x.powi(2)));
                return Some(if name == "cos" { r } else { x / r });
            }
            if let (Some(x), "sin") | (Some(x), "tan") = (u.arg("acos"), name) {
                let r = sqrt(&(n(1) - x.powi(2)));
                return Some(if name == "sin" { r } else { r / x });
            }
            // Imaginary arguments turn into hyperbolic functions.
            let (c, r) = split(u);
            if c.exact() && c.re.is_zero() && !c.im.is_zero() {
                let w = scaled(Cx { re: c.im, im: Q(Rat::zero()) }, &r);
                return Some(match name {
                    "sin" => im() * f("sinh", &w),
                    "cos" => f("cosh", &w),
                    "tan" => im() * f("tanh", &w),
                    _ => -im() * f("coth", &w),
                });
            }
            if name == "cos" { even() } else { odd() }
        }
        "sec" => Some(n(1) / f("cos", u)),
        "csc" => Some(n(1) / f("sin", u)),
        "sech" => Some(n(1) / f("cosh", u)),
        "csch" => Some(n(1) / f("sinh", u)),
        "asec" => Some(f("acos", &(n(1) / u))),
        "acsc" => Some(f("asin", &(n(1) / u))),
        "acot" => if u.is_zero() { Some(half_pi()) } else { Some(f("atan", &(n(1) / u))) },
        "asech" => Some(f("acosh", &(n(1) / u))),
        "acsch" => Some(f("asinh", &(n(1) / u))),
        "acoth" => Some(f("atanh", &(n(1) / u))),
        "asin" | "acos" | "atan" => {
            if let Some(s) = u.as_inf().filter(|_| name == "atan") {
                return Some(half_pi() * n(s as i64));
            }
            if let Some(k) = angle_of(u, name) {
                return Some(pi_times(k));
            }
            if name == "acos" { flip(u).map(|m| pi() - f("acos", &m)) } else { odd() }
        }
        "sinh" | "cosh" | "tanh" | "coth" => {
            if let Some(s) = u.as_inf() {
                return Some(match name {
                    "sinh" => u.clone(),
                    "cosh" => inf(),
                    _ => n(s as i64),
                });
            }
            if u.is_zero() {
                return match name {
                    "cosh" => Some(n(1)),
                    "coth" => Some(inf()),
                    _ => Some(n(0)),
                };
            }
            if let Some(x) = u.arg(&format!("a{name}")) {
                return Some(x.clone());
            }
            let (c, r) = split(u);
            if c.exact() && c.re.is_zero() && name != "coth" {
                let w = scaled(Cx { re: c.im, im: Q(Rat::zero()) }, &r);
                return Some(match name {
                    "sinh" => im() * f("sin", &w),
                    "cosh" => f("cos", &w),
                    _ => im() * f("tan", &w),
                });
            }
            if name == "cosh" { even() } else { odd() }
        }
        "asinh" | "atanh" => {
            if u.is_zero() {
                return Some(n(0));
            }
            if name == "asinh" && u.as_inf().is_some() {
                return Some(u.clone());
            }
            if name == "atanh" && (u.is_one() || (-u).is_one()) {
                return Some(u * inf());
            }
            odd()
        }
        "acosh" => if u.is_one() { Some(n(0)) } else if u.is_zero() { Some(pi() * im() * q(1, 2)) } else { u.as_inf().map(|_| inf()) },
        "exp" => {
            if u.is_zero() {
                return Some(n(1));
            }
            if let Some(s) = u.as_inf() {
                return Some(if s > 0 { inf() } else { n(0) });
            }
            if let Some(x) = u.arg("log") {
                return Some(x.clone());
            }
            let (c, r) = split(u);
            if let (Some(x), true, true) = (r.arg("log"), c.is_real(), c.exact()) {
                return Some(pow(x, &cx(c)));
            }
            if matches!(*r, Sx::Const(K::Pi)) && c.exact() && c.re.is_zero() {
                let Q(k) = &c.im else { return None };
                if k.d.small().is_some_and(|d| matches!(d, 1 | 2 | 3 | 4 | 6)) {
                    return Some(sin_pi(k, true) + im() * sin_pi(k, false));
                }
                // Keep the angle within one turn.
                let two = Rat::int(2);
                let w = k - &(&Rat::int((&(k + &Rat::one()) / &two).floor()) * &two);
                return (w != *k).then(|| f("exp", &(im() * pi_times(w))));
            }
            // exp(a + log(b)) = b*exp(a)
            if let Sx::Add(v) = &**u {
                let is_log = |t: &S| { let (c, r) = split(t); r.arg("log").is_some() && c.exact() && c.is_real() };
                if v.iter().any(is_log) {
                    let (l, r): (Vec<S>, Vec<S>) = v.iter().cloned().partition(is_log);
                    let mut o: Vec<S> = l.iter().map(|t| f("exp", t)).collect();
                    o.push(f("exp", &add(r)));
                    return Some(mul(o));
                }
            }
            None
        }
        "log" => {
            if u.is_one() {
                return Some(n(0));
            }
            if u.is_zero() {
                return Some(-inf());
            }
            if let Some(s) = u.as_inf() {
                return Some(if s > 0 { inf() } else { inf() + pi() * im() });
            }
            if let Some(x) = u.arg("exp").filter(|x| is_real(x)) {
                return Some(x.clone());
            }
            if let Some(r) = u.rat() {
                if r.is_neg() {
                    return Some(f("log", &-u) + pi() * im());
                }
                if r.n.is_one() {
                    return Some(-f("log", &rat(r.inv())));
                }
                // log(8) = 3*log(2)
                let mut p = small_primes(&r.n);
                p.extend(small_primes(&r.d).into_iter().map(|(p, k)| (p, -k)));
                let g = p.iter().fold(0i64, |g, x| Int::S(g).gcd(&Int::S(x.1)).small().unwrap());
                if g > 1 {
                    let b = p.iter().fold(Rat::one(), |a, (p, k)| &a * &Rat::int(p.clone()).pow(k / g));
                    return Some(n(g) * f("log", &rat(b)));
                }
                return None;
            }
            if let Some(c) = u.cx().filter(|c| c.exact() && c.re.is_zero()) {
                let i = cx(Cx { re: c.im.clone(), im: Q(Rat::zero()) });
                let s = if c.im.is_neg() { -1 } else { 1 };
                return Some(f("log", &(&n(s) * &i)) + pi() * im() * q(s, 2));
            }
            match &**u {
                Sx::Pow(b, e) if positive(b) && is_real(e) => Some(e * f("log", b)),
                // log(2^(1/2)/2) = -log(2)/2
                Sx::Mul(v) if v.iter().all(|k| matches!(&**k, Sx::Num(c) if c.exact()) || matches!(&**k, Sx::Pow(b, e) if b.rat().is_some() && e.rat().is_some())) => {
                    let l = v.iter().filter_map(|k| k.base_exp().1.rat().and_then(|e| e.d.small())).fold(1, |a: i64, b| if a % b == 0 { a } else { a * b });
                    (2..=12).contains(&l).then(|| pow(u, &n(l))).filter(|p| p.rat().is_some_and(|r| !r.is_neg())).map(|p| f("log", &p) * q(1, l))
                }
                Sx::Mul(v) if !has_var(u) && v[0].rat().is_some_and(|r| r.is_neg()) && positive(&-u) => Some(f("log", &-u) + pi() * im()),
                _ => None,
            }
        }
        "log2" => Some(f("log", u) / f("log", &n(2))),
        "log10" => Some(f("log", u) / f("log", &n(10))),
        "log1p" => Some(f("log", &(u + n(1)))),
        "expm1" => Some(f("exp", u) - n(1)),
        "sqrt" => Some(sqrt(u)),
        "abs" => {
            if nonneg(u) || u.as_inf().is_some() {
                return Some(if u.as_inf().is_some() { inf() } else { u.clone() });
            }
            if nonneg(&-u) {
                return Some(-u);
            }
            if let Sx::Num(c) = &**u {
                return Some(sqrt(&cx(Cx { re: c.re.mul(&c.re).add(&c.im.mul(&c.im)), im: Q(Rat::zero()) })));
            }
            if !has_var(u) {
                if let Some((a, b)) = calc::re_im(u).filter(|(_, b)| !b.is_zero()) {
                    return Some(sqrt(&poly::expand(&(a.powi(2) + b.powi(2)))));
                }
            }
            match &**u {
                Sx::Mul(v) => {
                    let (o, s): (Vec<S>, Vec<S>) = v.iter().cloned().partition(|x| x.cx().is_some() || nonneg(x));
                    if o.is_empty() {
                        return even();
                    }
                    let mut o: Vec<S> = o.iter().map(|x| f("abs", x)).collect();
                    o.push(f("abs", &mul(s)));
                    Some(mul(o))
                }
                Sx::Fun(g, a) if &**g == "exp" => calc::re_im(&a[0]).map(|(r, _)| f("exp", &r)),
                Sx::Pow(b, e) if is_real(e) && (e.int().is_some() || is_real(b)) => Some(pow(&f("abs", b), e)),
                _ => even(),
            }
        }
        "sign" => {
            if let Some(s) = sign_of(u) {
                return Some(n(s as i64));
            }
            if let Some(c) = u.cx() {
                return (!c.is_real()).then(|| u / f("abs", u));
            }
            let (c, r) = split(u);
            if c.is_real() && c.exact() && !c.is_one() { Some(n(if c.is_neg() { -1 } else { 1 }) * f("sign", &r)) } else { odd() }
        }
        "real" | "imag" | "conj" => {
            let (a, b) = match calc::re_im(u) {
                Some(p) => p,
                None => {
                    // Linear functions: do what can be done termwise.
                    if let Sx::Add(v) = &**u {
                        return Some(add(v.iter().map(|x| f(name, x)).collect()));
                    }
                    let (c, r) = split(u);
                    if c.is_one() {
                        return None;
                    }
                    if name == "conj" {
                        return Some(cx(c.conj()) * f("conj", &r));
                    }
                    let (a, b) = (cx(Cx { re: c.re, im: Q(Rat::zero()) }), cx(Cx { re: c.im, im: Q(Rat::zero()) }));
                    let (x, y) = (f("real", &r), f("imag", &r));
                    return Some(if name == "real" { a * x - b * y } else { a * y + b * x });
                }
            };
            Some(match name {
                "real" => a,
                "imag" => b,
                _ => a - im() * b,
            })
        }
        "angle" | "arg" => match sign_of(u) {
            Some(1) | Some(0) => Some(n(0)),
            Some(_) => Some(pi()),
            None => calc::re_im(u).filter(|_| !has_var(u)).map(|(a, b)| fun("atan2", vec![b, a])),
        },
        "factorial" => match u.int() {
            Some(k) if (0..=2000).contains(&k) => Some(rat(Rat::int((2..=k).fold(Int::ONE, |a, b| &a * &Int::S(b))))),
            _ => u.as_inf().filter(|s| *s > 0).map(|_| inf()),
        },
        "gamma" => {
            if u.as_inf() == Some(1) {
                return Some(inf());
            }
            let r = u.rat()?;
            if let Some(k) = r.small() {
                return if k <= 0 { Some(inf()) } else if k <= 2000 { Some(f("factorial", &n(k - 1))) } else { None };
            }
            // Bring half-integers to gamma(1/2) = sqrt(pi).
            if r.d == Int::S(2) && r.n.bits() < 10 {
                let mut x = r.clone();
                let mut c = Rat::one();
                while x > Rat::one() {
                    x = &x - &Rat::one();
                    c = &c * &x;
                }
                while x.is_neg() {
                    c = &c / &x;
                    x = &x + &Rat::one();
                }
                return Some(rat(c) * sqrt(&pi()));
            }
            None
        }
        "erf" => if u.is_zero() { Some(n(0)) } else if let Some(s) = u.as_inf() { Some(n(s as i64)) } else { odd() },
        "erfc" => if u.is_zero() { Some(n(1)) } else { u.as_inf().map(|s| n(1 - s as i64)) },
        "erfi" => if u.is_zero() { Some(n(0)) } else if u.as_inf().is_some() { Some(u.clone()) } else { odd() },
        "sinint" => if u.is_zero() { Some(n(0)) } else if let Some(s) = u.as_inf() { Some(pi() * q(s as i64, 2)) } else { odd() },
        "cosint" => if u.is_zero() { Some(-inf()) } else { u.as_inf().filter(|s| *s > 0).map(|_| n(0)) },
        "ei" => if u.is_zero() { Some(-inf()) } else { u.as_inf().map(|s| if s > 0 { inf() } else { n(0) }) },
        "logint" => if u.is_zero() { Some(n(0)) } else if u.is_one() { Some(-inf()) } else { None },
        "fresnels" | "fresnelc" => if u.is_zero() { Some(n(0)) } else if let Some(s) = u.as_inf() { Some(q(s as i64, 2)) } else { odd() },
        "heaviside" => match sign_of(u) {
            Some(0) => Some(q(1, 2)),
            Some(s) => Some(n((s > 0) as i64)),
            None => None,
        },
        "dirac" => match sign_of(u) {
            Some(0) => Some(inf()),
            Some(_) => Some(n(0)),
            None => even(),
        },
        "floor" | "ceil" | "round" | "fix" => {
            if u.as_inf().is_some() {
                return Some(u.clone());
            }
            let r = match u.rat() {
                Some(r) => r.clone(),
                None if !has_var(u) => {
                    let c = eval::number(u, 40)?;
                    if !c.is_real() {
                        return None;
                    }
                    c.re.flt(40).rat()
                }
                None => return None,
            };
            let h = Rat::of(1, 2);
            Some(rat(Rat::int(match name {
                "floor" => r.floor(),
                "ceil" => -&(-&r).floor(),
                "fix" => if r.is_neg() { -&(-&r).floor() } else { r.floor() },
                _ => if r.is_neg() { -&(&-&r + &h).floor() } else { (&r + &h).floor() },
            })))
        }
        "frac" => Some(u - f("fix", u)),
        "psi" => u.is_one().then(|| -mk(Sx::Const(K::Euler))),
        "zeta" => match u.int() {
            Some(0) => Some(q(-1, 2)),
            Some(1) => Some(inf()),
            Some(2) => Some(pi().powi(2) * q(1, 6)),
            Some(4) => Some(pi().powi(4) * q(1, 90)),
            Some(6) => Some(pi().powi(6) * q(1, 945)),
            Some(-1) => Some(q(-1, 12)),
            _ => None,
        },
        "lambertw" => if u.is_zero() { Some(n(0)) } else if *u == f("exp", &n(1)) { Some(n(1)) } else { None },
        "not" => match &**u {
            Sx::Rel(o, a, b) => Some(match o {
                Rl::Eq => rel(Rl::Ne, a, b),
                Rl::Ne => rel(Rl::Eq, a, b),
                Rl::Lt => rel(Rl::Le, b, a),
                Rl::Le => rel(Rl::Lt, b, a),
            }),
            _ => None,
        },
        _ => None,
    }
}
fn funn(name: &str, a: &[S]) -> Option<S> {
    match (name, a) {
        ("besselj" | "bessely" | "besseli" | "besselk" | "airy", [k, u]) => {
            let l: Vec<&Cx> = [k, u].into_iter().filter_map(|x| x.cx()).filter(|c| !c.exact()).collect();
            if !l.is_empty() {
                return eval::at(&raw(name, a.to_vec()), &[], eval::precision(&l)).map(cx);
            }
            if u.is_zero() && name != "airy" {
                let r = k.rat()?;
                return match name { "bessely" => Some(-inf()), "besselk" => Some(inf()), _ if r.is_zero() => Some(n(1)), _ if !r.is_neg() || k.int().is_some() => Some(n(0)), _ => None };
            }
            // Order one half gives waves and exponentials.
            if name != "airy" && k.rat().is_some_and(|r| *r == Rat::of(1, 2) || *r == Rat::of(-1, 2)) {
                let plus = !k.rat().unwrap().is_neg();
                let c = sqrt(&(n(2) / (pi() * u)));
                return Some(match (name, plus) {
                    ("besselj", true) => c * f("sin", u),
                    ("besselj", false) => c * f("cos", u),
                    ("bessely", true) => -(c * f("cos", u)),
                    ("bessely", false) => c * f("sin", u),
                    ("besseli", true) => c * f("sinh", u),
                    ("besseli", false) => c * f("cosh", u),
                    _ => sqrt(&(pi() / (n(2) * u))) * f("exp", &-u),
                });
            }
            None
        }
        ("atan2", [y, x]) => {
            let (sy, sx) = (sign_of(y), sign_of(x));
            match (sy, sx) {
                (Some(0), Some(1) | Some(0)) => Some(n(0)),
                (Some(0), Some(_)) => Some(pi()),
                (Some(s), Some(0)) => Some(pi() * q(s as i64, 2)),
                (_, Some(1)) => Some(f("atan", &(y / x))),
                (Some(s), Some(_)) => Some(f("atan", &(y / x)) + pi() * n(s as i64)),
                _ => None,
            }
        }
        ("dirac", [k, x]) => sign_of(x).filter(|s| *s != 0).map(|_| n(0)).or_else(|| k.is_zero().then(|| f("dirac", x))),
        ("mod", [x, y]) => {
            let (r, m) = (x.rat()?, y.rat()?);
            Some(if m.is_zero() { x.clone() } else { rat(r - &(&Rat::int((r / m).floor()) * m)) })
        }
        ("rem", [x, y]) => {
            let m = y.rat().filter(|_| x.rat().is_some())?;
            (!m.is_zero()).then(|| x - y * f("fix", &(x / y)))
        }
        ("nchoosek", [x, k]) => {
            let k = k.int().filter(|k| *k <= 1000)?;
            if k < 0 {
                return Some(n(0));
            }
            if let Some(m) = x.rat() {
                return Some(rat((0..k).fold(Rat::one(), |a, i| &(&a * &(m - &Rat::int(i))) / &Rat::int(i + 1))));
            }
            (k <= 6).then(|| mul((0..k).map(|i| x - n(i)).collect()) / f("factorial", &n(k)))
        }
        ("piecewise", _) => {
            let mut o = vec![];
            let mut i = 0;
            while i + 1 < a.len() {
                match decide(&a[i]) {
                    Some(true) => {
                        o.push(a[i + 1].clone());
                        return Some(if o.len() == 1 { o.pop().unwrap() } else { raw("piecewise", o) });
                    }
                    Some(false) => {}
                    None => o.extend([a[i].clone(), a[i + 1].clone()]),
                }
                i += 2;
            }
            if i < a.len() {
                o.push(a[i].clone());
            }
            match o.len() {
                0 => Some(nan()),
                1 => Some(o.pop().unwrap()),
                k if k == a.len() => None,
                _ => Some(raw("piecewise", o)),
            }
        }
        ("and" | "or", _) => {
            // Flatten and drop what is decided.
            let stop = name == "or";
            let mut o: Vec<S> = vec![];
            for x in a {
                match decide(x) {
                    Some(b) if b == stop => return Some(n(b as i64)),
                    Some(_) => {}
                    None => o.extend(match &**x {
                        Sx::Fun(g, w) if &**g == name => w.clone(),
                        _ => vec![x.clone()],
                    }),
                }
            }
            match o.len() {
                0 => Some(n(!stop as i64)),
                1 => o.pop(),
                _ if o == a => None,
                _ => Some(raw(name, o)),
            }
        }
        _ => None,
    }
}

// ---- variables and substitution ----

pub fn has_var(e: &S) -> bool {
    match &**e {
        Sx::Num(_) | Sx::Const(_) => false,
        Sx::Var(_) => true,
        Sx::Add(v) | Sx::Mul(v) => v.iter().any(has_var),
        Sx::Fun(..) => !vars(e).is_empty(),
        Sx::Pow(a, b) | Sx::Rel(_, a, b) => has_var(a) || has_var(b),
        Sx::Lam(..) => true,
    }
}
/// Free variables in alphabetical order.
pub fn vars(e: &S) -> Vec<Rc<str>> {
    fn go(e: &S, o: &mut Vec<Rc<str>>) {
        match &**e {
            Sx::Var(v) => {
                if let Err(i) = o.binary_search(v) {
                    o.insert(i, v.clone());
                }
            }
            // The variable of a sum, integral or root is bound.
            Sx::Fun(f, a) if bound(f, a) => {
                let mut w = vec![];
                go(&a[0], &mut w);
                w.retain(|v| Some(v) != a[1].as_var());
                a[2..].iter().for_each(|x| go(x, &mut w));
                for v in w {
                    if let Err(k) = o.binary_search(&v) {
                        o.insert(k, v);
                    }
                }
            }
            _ => e.kids().iter().for_each(|x| go(x, o)),
        }
    }
    let mut o = vec![];
    go(e, &mut o);
    o
}
/// Is the second argument of `f` a variable that has a meaning only inside?
fn bound(f: &str, a: &[S]) -> bool {
    (match f {
        "root" => a.len() == 3,
        "int" | "symsum" | "symprod" => a.len() == 4,
        "limit" | "subs" => a.len() >= 3,
        _ => false,
    }) && a[1].as_var().is_some()
}
pub fn depends(e: &S, x: &S) -> bool {
    match x.as_var() {
        Some(v) => vars(e).contains(v),
        None => e.has(x),
    }
}
/// Replace expressions simultaneously.
pub fn subs(e: &S, m: &[(S, S)]) -> S {
    for (a, b) in m {
        if e == a {
            return b.clone();
        }
    }
    match &**e {
        Sx::Num(_) | Sx::Const(_) | Sx::Var(_) => return e.clone(),
        Sx::Pow(b, x) => {
            // x^4 with x^2 -> y
            for (a, r) in m {
                if let Sx::Pow(p, k) = &**a {
                    if p == b {
                        if let Some(t) = (x / k).int().filter(|_| k.rat().is_some_and(|k| k.is_int() && !k.is_one())) {
                            return pow(r, &n(t));
                        }
                    }
                }
            }
        }
        Sx::Add(v) | Sx::Mul(v) => {
            let sum = matches!(**e, Sx::Add(_));
            for (a, r) in m {
                let part = match &**a {
                    Sx::Add(w) if sum => w,
                    Sx::Mul(w) if !sum => w,
                    _ => continue,
                };
                if part.len() < v.len() && part.iter().all(|t| v.contains(t)) {
                    let mut rest: Vec<S> = v.iter().filter(|t| !part.contains(t)).map(|t| subs(t, m)).collect();
                    rest.push(r.clone());
                    return if sum { add(rest) } else { mul(rest) };
                }
            }
        }
        Sx::Fun(f, a) => match &**f {
            // Derivatives of unknown functions: replace the function, then differentiate.
            "diff" if m.iter().any(|(p, _)| e.has(p)) => {
                let at: Vec<&(S, S)> = m.iter().filter(|(p, r)| p.as_var().is_some() && r != p && a[1..].contains(p)).collect();
                let rest: Vec<(S, S)> = m.iter().filter(|(p, r)| !(p.as_var().is_some() && r != p && a[1..].contains(p))).cloned().collect();
                let inner = subs(&a[0], &rest);
                let d = a[1..].iter().fold(inner, |d, x| calc::diff(&d, x));
                if at.is_empty() {
                    return d;
                }
                if matches!(&*d, Sx::Fun(g, _) if &**g == "diff") {
                    return at.iter().fold(d, |d, (p, r)| if r.as_var().is_some() && !d.has(r) { rename(&d, p, r) } else { raw("subs", vec![d, p.clone(), r.clone()]) });
                }
                let at: Vec<(S, S)> = at.into_iter().cloned().collect();
                return subs(&d, &at);
            }
            _ if bound(f, a) => {
                let w: Vec<(S, S)> = m.iter().filter(|(p, _)| *p != a[1]).cloned().collect();
                let mut b: Vec<S> = a.iter().map(|x| subs(x, &w)).collect();
                b[1] = a[1].clone();
                // The bound variable must not capture a new one.
                if w.iter().any(|(p, r)| r.has(&a[1]) && depends(&a[0], p)) {
                    let t = fresh(&a[1], &[e.clone()]);
                    b[0] = subs(&rename(&a[0], &a[1], &t), &w);
                    b[1] = t;
                }
                return fun(f, b);
            }
            _ => {}
        },
        _ => {}
    }
    e.map(&mut |x| subs(x, m))
}
/// Replace a variable everywhere, bound occurrences too.
fn rename(e: &S, a: &S, b: &S) -> S {
    if e == a { b.clone() } else { e.map(&mut |x| rename(x, a, b)) }
}
/// A variable whose name does not occur in `e`.
pub fn fresh(like: &S, e: &[S]) -> S {
    let name = like.as_var().map_or("t".to_string(), |v| v.to_string());
    (1..).map(|k| var(&format!("{name}{k}"))).find(|v| !e.iter().any(|x| x.has(v))).unwrap()
}
/// A variable no user can have written.
pub fn hidden(k: &str) -> S {
    var(&format!("_{k}"))
}
