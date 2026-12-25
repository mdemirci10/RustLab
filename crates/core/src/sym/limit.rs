//! Limits by Gruntz's algorithm, and the power series it rests on.
use super::*;

/// Sum of c*w^e for small w > 0; terms from exponent `o` on are unknown (None: exact).
#[derive(Clone, Debug)]
pub struct Ser {
    pub t: Vec<(Rat, S)>,
    pub o: Option<Rat>,
}
const TERMS: usize = 60;

fn tidy(c: &S) -> S {
    let c = poly::expand(c);
    if c.size() > 1 && calc::zeroish(&c) { n(0) } else { c }
}
fn min_o(a: Option<Rat>, b: Option<Rat>) -> Option<Rat> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}
impl Ser {
    fn constant(c: S) -> Ser {
        Ser { t: if c.is_zero() { vec![] } else { vec![(Rat::zero(), c)] }, o: None }
    }
    fn collect(mut v: Vec<(Rat, S)>, o: Option<Rat>) -> Ser {
        if let Some(o) = &o {
            v.retain(|x| x.0 < *o);
        }
        v.sort_by(|a, b| a.0.cmp(&b.0));
        let mut t: Vec<(Rat, Vec<S>)> = vec![];
        for (e, c) in v {
            match t.last_mut() {
                Some(l) if l.0 == e => l.1.push(c),
                _ => t.push((e, vec![c])),
            }
        }
        let t = t.into_iter().map(|(e, c)| (e, if c.len() == 1 { c[0].clone() } else { tidy(&add(c)) })).filter(|x| !x.1.is_zero()).collect();
        Ser { t, o }
    }
    /// Lowest exponent that can occur.
    fn val(&self) -> Option<Rat> {
        self.t.first().map(|x| x.0.clone()).or(self.o.clone())
    }
    fn add(&self, b: &Ser) -> Ser {
        Ser::collect(self.t.iter().chain(&b.t).cloned().collect(), min_o(self.o.clone(), b.o.clone()))
    }
    fn mul(&self, b: &Ser, lim: &Rat) -> Ser {
        let (Some(va), Some(vb)) = (self.val(), b.val()) else { return Ser { t: vec![], o: None } };
        let mut o = min_o(self.o.as_ref().map(|o| o + &vb), b.o.as_ref().map(|o| o + &va));
        if self.t.len() * b.t.len() > 1 {
            o = min_o(o, Some(&(&va + &vb) + lim));
        }
        let mut v = vec![];
        for (e, c) in &self.t {
            for (g, d) in &b.t {
                let k = e + g;
                if o.as_ref().is_none_or(|o| k < *o) {
                    v.push((k, c * d));
                }
            }
        }
        Ser::collect(v, o)
    }
    fn scale(&self, c: &S) -> Ser {
        Ser { t: self.t.iter().map(|(e, d)| (e.clone(), d * c)).collect(), o: self.o.clone() }
    }
    fn shift(&self, k: &Rat) -> Ser {
        Ser { t: self.t.iter().map(|(e, d)| (e + k, d.clone())).collect(), o: self.o.as_ref().map(|o| o + k) }
    }
    /// c0 + c1*u + c2*u^2 + ... for a series u without constant term.
    fn compose(&self, lim: &Rat, mut c: impl FnMut(usize) -> Option<S>) -> Option<Ser> {
        let mut r = Ser::constant(c(0)?);
        let Some(v) = self.val() else { return Some(r) };
        if v <= Rat::zero() {
            return None;
        }
        let mut p = Ser::constant(n(1));
        for k in 1..TERMS {
            if &v * &Rat::int(k as i64) >= *lim {
                r.o = min_o(r.o, Some(&v * &Rat::int(k as i64)));
                return Some(r);
            }
            if late() {
                return None;
            }
            p = p.mul(self, lim);
            r = r.add(&p.scale(&c(k)?));
        }
        None
    }
}
/// Expand `e` for small w > 0; `lw` stands for log(w).
pub fn series(e: &S, w: &S, lw: &S, lim: &Rat) -> Option<Ser> {
    if late() {
        return None;
    }
    if e == w {
        return Some(Ser { t: vec![(Rat::one(), n(1))], o: None });
    }
    if !depends(e, w) {
        return Some(Ser::constant(tidy(e)));
    }
    match &**e {
        Sx::Add(v) => v.iter().try_fold(Ser::constant(n(0)), |a, x| Some(a.add(&series(x, w, lw, lim)?))),
        Sx::Mul(v) => v.iter().try_fold(Ser::constant(n(1)), |a, x| Some(a.mul(&series(x, w, lw, lim)?, lim))),
        Sx::Pow(b, k) if !depends(k, w) => {
            let s = series(b, w, lw, lim)?;
            let (v, c) = s.t.first()?.clone();
            let r = match k.rat() {
                Some(r) => r.clone(),
                None if v.is_zero() => Rat::zero(),
                None => return None,
            };
            let u = Ser { t: s.t[1..].to_vec(), o: s.o.clone() }.shift(&-&v).scale(&(n(1) / &c));
            let mut b = n(1);
            let p = u.compose(lim, |j| {
                if j > 0 {
                    b = tidy(&(&b * (k - n(j as i64 - 1)) * q(1, j as i64)));
                }
                Some(b.clone())
            })?;
            // Series of a whole positive power end.
            let p = if s.o.is_none() && k.int().is_some_and(|k| k > 0 && &Rat::int(k) * &s.t.last().map_or(Rat::zero(), |x| &x.0 - &v) < *lim) { Ser { o: None, ..p } } else { p };
            Some(p.scale(&pow(&c, k)).shift(&(&v * &r)))
        }
        Sx::Pow(b, k) => series(&f_exp(&(k * f("log", b))), w, lw, lim),
        Sx::Fun(name, a) if a.len() == 1 => {
            let s = series(&a[0], w, lw, lim)?;
            let zero = Rat::zero();
            let infinite = s.val().is_some_and(|v| v < zero);
            if &**name == "log" {
                let (v, c) = s.t.first()?.clone();
                let u = Ser { t: s.t[1..].to_vec(), o: s.o.clone() }.shift(&-&v).scale(&(n(1) / &c));
                let r = u.compose(lim, |j| Some(if j == 0 { n(0) } else { q(if j % 2 == 1 { 1 } else { -1 }, j as i64) }))?;
                return Some(r.add(&Ser::constant(f("log", &c) + rat(v) * lw)));
            }
            if infinite {
                // atan(v) = +-pi/2 - atan(1/v)
                if &**name == "atan" {
                    let g = sign_of(&s.t.first()?.1)?;
                    let r = series(&f("atan", &(n(1) / &a[0])), w, lw, lim)?;
                    return Some(Ser::constant(pi() * q(g as i64, 2)).add(&r.scale(&n(-1))));
                }
                return None;
            }
            if s.o.as_ref().is_some_and(|o| *o <= zero) {
                return None;
            }
            let c = s.t.first().filter(|x| x.0.is_zero()).map_or(n(0), |x| x.1.clone());
            let u = Ser { t: s.t.iter().filter(|x| !x.0.is_zero()).cloned().collect(), o: s.o };
            let fact = |j: usize| f("factorial", &n(j as i64));
            if &**name == "exp" {
                return Some(u.compose(lim, |j| Some(n(1) / fact(j)))?.scale(&f_exp(&c)));
            }
            if matches!(&**name, "sin" | "cos") {
                let (sc, cc) = (f("sin", &c), f("cos", &c));
                let (p, r) = if &**name == "sin" { (sc, cc) } else { (cc, -sc) };
                return u.compose(lim, |j| Some(if j % 2 == 0 { &p } else { &r } * n(if j % 4 < 2 { 1 } else { -1 }) / fact(j)));
            }
            // Any smooth function: Taylor's formula with symbolic derivatives.
            let t = hidden("t");
            let mut d = f(name, &t);
            u.compose(lim, |j| {
                if j > 0 {
                    d = calc::diff(&d, &t);
                }
                let v = subs(&d, &[(t.clone(), c.clone())]);
                let bad = v.any(&mut |x| x.is_nan() || matches!(**x, Sx::Const(K::Inf)) || matches!(&**x, Sx::Fun(g, _) if &**g == "diff" || g.starts_with("D(") || &**g == "dirac"));
                (!bad).then(|| v / fact(j))
            })
        }
        _ => None,
    }
}
fn f_exp(x: &S) -> S {
    f("exp", x)
}
/// Taylor polynomial coefficients around x = a, for exponents below `ord`.
pub fn taylor(e: &S, x: &S, a: &S, ord: usize) -> Option<Vec<S>> {
    let w = hidden("w");
    let g = subs(e, &[(x.clone(), a + &w)]);
    let from_series = || {
        let mut lim = Rat::int(ord as i64);
        for _ in 0..4 {
            let s = series(&g, &w, &hidden("l"), &lim)?;
            if s.t.iter().any(|(e, c)| e.is_neg() || !e.is_int() && e.to_f64() < ord as f64 || c.has(&hidden("l"))) {
                return None;
            }
            if s.o.as_ref().is_none_or(|o| *o >= Rat::int(ord as i64)) {
                let mut v = vec![n(0); ord];
                s.t.iter().for_each(|(e, c)| if let Some(k) = e.small().filter(|k| *k < ord as i64) { v[k as usize] = c.clone() });
                return Some(v);
            }
            lim = &lim + &Rat::int(ord as i64);
        }
        None
    };
    from_series().or_else(|| {
        let mut d = e.clone();
        (0..ord).map(|k| {
            if k > 0 {
                d = calc::diff(&d, x);
            }
            let v = subs(&d, &[(x.clone(), a.clone())]);
            let bad = late() || v.any(&mut |x| x.is_nan() || matches!(**x, Sx::Const(K::Inf)));
            (!bad).then(|| tidy(&(v / f("factorial", &n(k as i64)))))
        }).collect()
    })
}

// ---- Gruntz ----

/// Rewrite functions for a variable that goes to +infinity.
fn tame(e: &S, x: &S, d: u32) -> Option<S> {
    if !depends(e, x) || e == x {
        return Some(e.clone());
    }
    let mut bad = false;
    let e = e.map(&mut |k| tame(k, x, d).unwrap_or_else(|| { bad = true; k.clone() }));
    if bad {
        return None;
    }
    let up = |a: &S| f_exp(a);
    Some(match &*e {
        Sx::Pow(b, k) if depends(k, x) => up(&(k * f("log", b))),
        Sx::Fun(name, a) if a.len() == 1 => {
            let u = &a[0];
            match &**name {
                "sinh" => (up(u) - up(&-u)) * q(1, 2),
                "cosh" => (up(u) + up(&-u)) * q(1, 2),
                "tanh" => (up(u) - up(&-u)) / (up(u) + up(&-u)),
                "coth" => (up(u) + up(&-u)) / (up(u) - up(&-u)),
                "abs" => u * n(sign(u, x, d)? as i64),
                "sign" => n(sign(u, x, d)? as i64),
                "heaviside" => q(sign(u, x, d)? as i64 + 1, 2),
                "asinh" => f("log", &(u + sqrt(&(u.powi(2) + n(1))))),
                "acosh" => f("log", &(u + sqrt(&(u.powi(2) - n(1))))),
                "sin" | "cos" | "tan" | "cot" | "erf" | "erfc" | "gamma" | "factorial" | "sinint" | "ei" | "floor" | "ceil" | "round" | "fresnels" | "fresnelc" | "cosint" | "psi" => {
                    let l = limit_inf(u, x, d + 1)?;
                    let Some(s) = l.as_inf() else { return finite(name, u, &l, x, d, &e) };
                    let one = |g: &str| {
                        // Leading behaviour far away from zero
                        let r = f_exp(&-u.powi(2)) / (sqrt(&pi()) * u) * (n(1) - n(1) / (n(2) * u.powi(2)));
                        if g == "erf" { n(s as i64) - r } else { n(1 - s as i64) + r }
                    };
                    match &**name {
                        // Bounded, without a limit
                        "sin" | "cos" => hidden(&format!("osc{}", text(u))),
                        "erf" | "erfc" => one(name),
                        "gamma" if s > 0 => sqrt(&(n(2) * pi())) * f_exp(&((u - q(1, 2)) * f("log", u) - u)) * (n(1) + n(1) / (n(12) * u) + n(1) / (n(288) * u.powi(2))),
                        "factorial" if s > 0 => sqrt(&(n(2) * pi())) * f_exp(&((u + q(1, 2)) * f("log", u) - u)) * (n(1) + n(1) / (n(12) * u) + n(1) / (n(288) * u.powi(2))),
                        "sinint" => pi() * q(s as i64, 2) + hidden("osc") / u,
                        "cosint" if s > 0 => hidden("osc") / u,
                        "fresnels" | "fresnelc" => q(s as i64, 2) + hidden("osc") / u,
                        "ei" => f_exp(u) / u * (n(1) + n(1) / u),
                        "psi" if s > 0 => f("log", u) - n(1) / (n(2) * u),
                        "floor" | "ceil" | "round" => u + hidden("osc"),
                        _ => return None,
                    }
                }
                _ => e,
            }
        }
        Sx::Fun(..) | Sx::Rel(..) => return None,
        _ => e,
    })
}
/// f(u) where u has the finite limit l
fn finite(name: &str, u: &S, l: &S, x: &S, d: u32, e: &S) -> Option<S> {
    Some(match name {
        "tan" => f("sin", u) / f("cos", u),
        "cot" => f("cos", u) / f("sin", u),
        "floor" | "ceil" | "round" => {
            let at = if name == "round" { l + q(1, 2) } else { l.clone() };
            let v = f(name, l);
            if at.int().is_none() {
                return v.cx().map(|_| v.clone());
            }
            match (name, sign(&(u - l), x, d + 1)?) {
                ("floor", -1) => v - n(1),
                ("ceil", 1) => v + n(1),
                // Halves round away from zero.
                ("round", s) if s as i64 * sign_of(l)? as i64 == -1 => v - n(sign_of(l)? as i64),
                _ => v,
            }
        }
        "gamma" | "factorial" => {
            let (u, l) = if name == "gamma" { (u.clone(), l.clone()) } else { (u + n(1), l + n(1)) };
            match l.int() {
                Some(k) if (-50..=0).contains(&k) => f("gamma", &(&u + n(1 - k))) / mul((0..=-k).map(|j| &u + n(j)).collect()),
                _ => e.clone(),
            }
        }
        _ => e.clone(),
    })
}
fn has_osc(e: &S) -> bool {
    e.any(&mut |x| x.as_var().is_some_and(|v| v.starts_with("_osc")))
}
/// Most rapidly varying subexpressions.
fn mrv(e: &S, x: &S, d: u32) -> Option<Vec<S>> {
    if !depends(e, x) {
        return Some(vec![]);
    }
    if e == x {
        return Some(vec![x.clone()]);
    }
    let kids = |v: &[S]| v.iter().try_fold(vec![], |a, k| larger(a, mrv(k, x, d)?, x, d));
    match &**e {
        Sx::Pow(b, k) if !depends(k, x) => mrv(b, x, d),
        Sx::Fun(g, a) if &**g == "exp" => {
            let inner = mrv(&a[0], x, d)?;
            if limit_inf(&a[0], x, d + 1)?.as_inf().is_some() { larger(vec![e.clone()], inner, x, d) } else { Some(inner) }
        }
        Sx::Add(v) | Sx::Mul(v) | Sx::Fun(_, v) => kids(v),
        _ => None,
    }
}
fn larger(a: Vec<S>, b: Vec<S>, x: &S, d: u32) -> Option<Vec<S>> {
    let join = |mut a: Vec<S>, b: Vec<S>| { b.into_iter().for_each(|k| if !a.contains(&k) { a.push(k) }); a };
    if a.is_empty() || b.iter().any(|k| a.contains(k)) {
        return Some(join(a, b));
    }
    if b.is_empty() {
        return Some(a);
    }
    let log = |e: &S| e.arg("exp").cloned().unwrap_or_else(|| f("log", e));
    let l = limit_inf(&(log(&a[0]) / log(&b[0])), x, d + 1)?;
    Some(if l.is_zero() { b } else if l.as_inf().is_some() { a } else { join(a, b) })
}
/// Leading term c*w^k, where w is the most rapidly vanishing part of e.
fn lead(e: &S, x: &S, d: u32) -> Option<(S, Rat)> {
    let mut set = mrv(e, x, d)?;
    let mut e = e.clone();
    if set.is_empty() {
        return Some((e, Rat::zero()));
    }
    if set.contains(x) {
        // Go one level up: x -> exp(x)
        let up = [(x.clone(), f_exp(x))];
        e = subs(&e, &up);
        set = set.iter().map(|s| subs(s, &up)).collect();
    }
    set.sort_by_key(|s| s.size());
    let g = set[0].arg("exp")?.clone();
    let s = limit_inf(&g, x, d + 1)?.as_inf()?;
    let w = hidden("w");
    // g = exp(t); w = exp(t) or exp(-t), whichever goes to zero.
    let t = &g * n(-s as i64);
    let mut put: Vec<(S, S)> = vec![];
    for m in set.iter().rev() {
        let u = m.arg("exp")?;
        let c = limit_inf(&(u / &t), x, d + 1)?;
        c.rat()?;
        put.push((m.clone(), f_exp(&poly::expand(&(u - &c * &t))) * pow(&w, &c)));
    }
    // Replace the largest first: they may contain the others.
    for p in &put {
        e = sub_exp(&e, &p.0, &p.1);
    }
    let mut lim = Rat::int(3);
    for _ in 0..5 {
        let s = with_positive("_w", || series(&e, &w, &t, &lim))?;
        if let Some((k, c)) = s.t.first() {
            return Some((c.clone(), k.clone()));
        }
        s.o.as_ref()?;
        lim = &lim * &Rat::int(2);
    }
    None
}
/// Replace an exponential, also where products merged it with its own powers.
fn sub_exp(e: &S, p: &S, r: &S) -> S {
    if e == p {
        return r.clone();
    }
    if let (Some(a), Some(b)) = (e.arg("exp"), p.arg("exp")) {
        if let Some(k) = (a / b).rat() {
            return pow(r, &rat(k.clone()));
        }
    }
    e.map(&mut |x| sub_exp(x, p, r))
}
/// Sign of e for large x.
fn sign(e: &S, x: &S, d: u32) -> Option<i32> {
    if !depends(e, x) {
        return if has_osc(e) { None } else { sign_of(e) };
    }
    if e == x || e.arg("exp").is_some_and(is_real) {
        return Some(1);
    }
    match &**e {
        Sx::Mul(v) => v.iter().try_fold(1, |a, k| Some(a * sign(k, x, d)?)),
        Sx::Pow(b, k) if k.int().is_some() => { let s = sign(b, x, d)?; Some(if k.int()? % 2 == 0 { s * s } else { s }) }
        _ => {
            if d > 25 {
                return None;
            }
            let (c, _) = lead(&tame(e, x, d + 1)?, x, d + 1)?;
            if c == *e { None } else { sign(&c, x, d + 1) }
        }
    }
}
fn limit_inf(e: &S, x: &S, d: u32) -> Option<S> {
    if d > 25 || late() {
        return None;
    }
    if !depends(e, x) {
        return Some(e.clone());
    }
    if e == x {
        return Some(inf());
    }
    let e = tame(e, x, d)?;
    if !depends(&e, x) {
        return Some(e);
    }
    let (c, k) = lead(&e, x, d)?;
    if k.is_zero() {
        return if c == e { None } else { limit_inf(&c, x, d + 1) };
    }
    if !k.is_neg() {
        return Some(n(0));
    }
    Some(n(sign(&c, x, d)? as i64) * inf())
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Both,
    Left,
    Right,
}
/// None when no method decides; NaN when the limit does not exist.
pub fn limit(e: &S, x: &S, a: &S, side: Side) -> Option<S> {
    if e.is_nan() || !depends(e, x) {
        return Some(e.clone());
    }
    if let Sx::Rel(..) = &**e {
        return None;
    }
    if a.as_inf().is_none() {
        // Continuous there: just put the value in.
        let v = subs(e, &[(x.clone(), a.clone())]);
        let jumps = e.any(&mut |k| matches!(&**k, Sx::Fun(g, _) if matches!(&**g, "sign" | "heaviside" | "floor" | "ceil" | "round" | "fix" | "piecewise" | "dirac" | "gamma" | "mod" | "tan" | "atan2" | "cot")));
        if !jumps && !v.any(&mut |k| k.is_nan() || matches!(**k, Sx::Const(K::Inf))) {
            return Some(simplify::light(&v));
        }
    }
    let big = hidden("x");
    let go = |s: i64| {
        let at = if a.as_inf().is_some() { &big * n(s) } else { a + n(s) / &big };
        with_positive("_x", || {
            let g = subs(e, &[(x.clone(), at)]);
            let r = limit_inf(&g, &big, 0).or_else(|| limit_inf(&simplify::normal(&g), &big, 0))?;
            Some(if has_osc(&r) { nan() } else { simplify::light(&r) })
        })
    };
    match (a.as_inf(), side) {
        (Some(s), _) => go(s as i64),
        (_, Side::Left) => go(-1),
        (_, Side::Right) => go(1),
        _ => {
            let (l, r) = (go(-1)?, go(1)?);
            Some(if l == r || l.as_inf().is_none() && r.as_inf().is_none() && calc::zeroish(&(&l - &r)) { l } else { nan() })
        }
    }
}
