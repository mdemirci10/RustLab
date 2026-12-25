//! Equations and systems of equations.
use super::poly::{coeffs_in, expand, Ctx};
use super::simplify::normal;
use super::*;

/// Order as MATLAB does: real numbers first, then by real and imaginary part.
pub fn sort_numbers(v: &mut [S]) {
    let k: Option<Vec<(f64, f64)>> = v.iter().map(|x| eval::number(x, 20).filter(|_| !has_var(x)).map(|c| c.c64())).collect();
    let Some(k) = k else { return };
    let mut o: Vec<((f64, f64), S)> = k.into_iter().zip(v.iter().cloned()).collect();
    o.sort_by(|(a, _), (b, _)| (a.1 != 0.0).cmp(&(b.1 != 0.0)).then_with(|| if (a.0 - b.0).abs() < 1e-12 * (1.0 + a.0.abs()) { a.1.total_cmp(&b.1) } else { a.0.total_cmp(&b.0) }));
    v.iter_mut().zip(o).for_each(|(a, b)| *a = b.1);
}
/// Distinct solutions of e = 0, if all can be found.
pub fn roots_of(e: &S, x: &S) -> Option<Vec<S>> {
    let mut o: Vec<S> = vec![];
    solve(e, x)?.into_iter().for_each(|r| if !o.contains(&r) { o.push(r) });
    Some(o)
}
/// Solutions of e = 0 for x. Repeated roots of polynomials are repeated.
pub fn solve(e: &S, x: &S) -> Option<Vec<S>> {
    let mut v = general(e, x, 6)?;
    // Assumptions about x and, without parameters, a check by substitution.
    let a = x.as_var().map(|v| assumed(v)).unwrap_or_default();
    v.retain(|r| {
        if a.real && !has_var(r) && eval::number(r, 20).is_some_and(|c| !c.is_real()) {
            return false;
        }
        if a.int && r.rat().is_some_and(|r| !r.is_int()) {
            return false;
        }
        a.sign == 0 || sign_of(r).is_none_or(|s| s == a.sign as i32 || s == 0 && a.zero)
    });
    sort_numbers(&mut v);
    Some(v)
}
/// Does putting r for x satisfy e = 0? True as well when this cannot be computed.
fn holds(e: &S, x: &S, r: &S) -> bool {
    let v = subs(e, &[(x.clone(), r.clone())]);
    if v.is_nan() || v.any(&mut |k| matches!(**k, Sx::Const(K::Inf | K::NaN))) {
        return false;
    }
    if has_var(&v) {
        return true;
    }
    match eval::number(&v, 30) {
        Some(c) => { let c = c.c64(); c.0.hypot(c.1) < 1e-15 }
        None => true,
    }
}
fn general(e: &S, x: &S, d: u32) -> Option<Vec<S>> {
    if !depends(e, x) {
        return if calc::zeroish(e) { Some(vec![x.clone()]) } else { Some(vec![]) };
    }
    if late() || d == 0 {
        return None;
    }
    // Absolute values: try both signs.
    let mut inner = None;
    e.any(&mut |k| { if let Some(u) = k.arg("abs").filter(|u| depends(u, x)) { inner = Some(u.clone()) } false });
    if let Some(u) = inner {
        let a = f("abs", &u);
        let mut o = vec![];
        for s in [n(1), n(-1)] {
            for r in general(&subs(e, &[(a.clone(), &u * s)]), x, d - 1)? {
                if holds(e, x, &r) && !o.contains(&r) {
                    o.push(r);
                }
            }
        }
        return Some(o);
    }
    if let Some(v) = polynomial(e, x) {
        return Some(v);
    }
    let e1 = unify(e, x);
    let c = Ctx::new(&[&e1], &[x.clone()], true)?;
    let (a, b) = c.conv(&e1)?;
    let (a, _) = c.cancel(a, b)?;
    // A product is zero where one of its factors is.
    let (_, fs) = poly::factor(&a);
    let mut o: Vec<S> = vec![];
    for (p, _) in &fs {
        let g = c.back(p);
        if !depends(&g, x) {
            continue;
        }
        for r in factor_zero(&g, x, d)? {
            if holds(e, x, &r) && !o.contains(&r) {
                o.push(r);
            }
        }
    }
    Some(o)
}
/// Bring functions of x to as few different kinds as possible.
fn unify(e: &S, x: &S) -> S {
    let mut trig: Vec<S> = vec![];
    let mut hyp = false;
    e.any(&mut |k| {
        if let Sx::Fun(g, a) = &**k {
            if depends(k, x) {
                if matches!(&**g, "sin" | "cos" | "tan" | "cot") && !trig.contains(&a[0]) {
                    trig.push(a[0].clone());
                }
                hyp |= matches!(&**g, "sinh" | "cosh" | "tanh" | "coth");
            }
        }
        false
    });
    let mut e = bases(e, x);
    if hyp {
        e = simplify::rewrite(&e, "exp");
    }
    if trig.len() > 1 {
        e = simplify::expand_fun(&e);
    }
    e
}
/// 9^x -> 3^(2*x)
fn bases(e: &S, x: &S) -> S {
    let e = e.map(&mut |k| bases(k, x));
    if let Sx::Pow(b, k) = &*e {
        if let Some(Rat { n: m, d }) = b.rat().filter(|r| depends(k, x) && !r.is_neg()) {
            let p: Vec<(Int, i64)> = small_primes(m).into_iter().chain(small_primes(d).into_iter().map(|(p, k)| (p, -k))).collect();
            let g = p.iter().fold(0, |g, x| Int::S(g).gcd(&Int::S(x.1)).small().unwrap_or(1));
            if g > 1 {
                return pow(&rat(p.iter().fold(Rat::one(), |a, (p, k)| &a * &Rat::int(p.clone()).pow(k / g))), &(k * n(g)));
            }
        }
    }
    e
}
/// Solutions of g = 0 where g does not factor any more.
fn factor_zero(g: &S, x: &S, d: u32) -> Option<Vec<S>> {
    if let Some(v) = polynomial(g, x) {
        return Some(v);
    }
    let c = Ctx::new(&[g], &[x.clone()], false)?;
    let pg = c.conv(g)?.0;
    let k: Vec<usize> = (0..c.gens.len()).filter(|i| pg.deg(*i) > 0 && depends(&c.gens[*i], x)).collect();
    if let [i] = k[..] {
        let t = hidden(&format!("k{d}"));
        let u = c.gens[i].clone();
        let h = rename_kernel(g, &c, i, &t)?;
        let mut o = vec![];
        // exp(m*u) alone is one function, not a power.
        if let (Some(a), Some(p)) = (u.arg("exp"), coeffs_in(&h, &t)) {
            let m = p.iter().enumerate().filter(|(_, c)| !c.is_zero()).fold(Int::ZERO, |m, (i, _)| m.gcd(&Int::S(i as i64))).small().unwrap_or(1);
            if m > 1 {
                let h = poly::from_coeffs(&p.iter().step_by(m as usize).cloned().collect::<Vec<_>>(), &t);
                for r in polynomial(&h, &t)? {
                    o.extend(invert(&f("exp", &(n(m) * a)), &r, x, d)?);
                }
                return Some(o);
            }
        }
        for r in polynomial(&h, &t)? {
            o.extend(invert(&u, &r, x, d)?);
        }
        return Some(o);
    }
    let gens: Vec<S> = k.iter().map(|i| c.gens[*i].clone()).collect();
    // sin and cos of the same angle
    if let [a, b] = &gens[..] {
        let u = a.arg("sin").or(a.arg("cos"));
        let v = b.arg("sin").or(b.arg("cos"));
        if let (Some(u), true) = (u, u == v) {
            // p sin + q cos = 0 is an equation for tan
            let t = hidden(&format!("t{d}"));
            let (s, co) = (f("sin", u), f("cos", u));
            let h = normal(&subs(g, &[(s.clone(), &t * &co)]));
            let h = h.factors().into_iter().filter(|k| *k != co && *k.base_exp().0 != *co).collect::<Vec<_>>();
            let h = mul(h);
            if !depends(&h, x) {
                let mut o = vec![];
                for r in polynomial(&h, &t)? {
                    o.extend(general(&(u - f("atan", &r)), x, d - 1)?);
                }
                return Some(o);
            }
            let w = n(1) + t.powi(2);
            let h = subs(g, &[(s, n(2) * &t / &w), (co.clone(), (n(1) - t.powi(2)) / &w)]);
            let mut o = vec![];
            // tan(u/2) misses u = pi
            if holds(&subs(g, &[(x.clone(), n(0) + x)]), x, &pi()) && *u == *x && calc::zeroish(&subs(g, &[(x.clone(), pi())])) {
                o.push(pi());
            }
            for r in polynomial(&poly::numden(&h).0, &t)? {
                let r = n(2) * f("atan", &simplify::simplify(&r));
                o.extend(general(&(u - r), x, d - 1)?);
            }
            return Some(o);
        }
    }
    // Roots: eliminate them one after the other, then sort out false solutions.
    if gens.iter().any(|k| matches!(&**k, Sx::Pow(b, m) if m.rat().is_some() && matches!(**b, Sx::Add(_)))) {
        let (p, _) = c.conv(g)?;
        let mut p = p;
        for i in &k {
            let Sx::Pow(b, m) = &*c.gens[*i] else { continue };
            let Some(l) = m.rat().and_then(|m| m.d.small()) else { continue };
            if l == 1 || p.deg(*i) == 0 {
                continue;
            }
            let (bp, bd) = c.conv(b)?;
            let q = poly::Poly::gen(p.n, *i, l as u32).mul_lim(&bd)?.sub(&bp);
            // sqrt(x) stands for x as well.
            if q.is_zero() {
                continue;
            }
            p = poly::resultant(&p, &q, *i)?;
        }
        let h = c.back(&p);
        return general(&h, x, d - 1);
    }
    // Sums of logarithms
    if gens.iter().filter(|k| k.arg("log").is_some()).count() > 1 && gens.iter().all(|k| k.arg("log").is_some()) {
        let mut p = vec![];
        let mut rest = vec![];
        for t in expand(g).terms() {
            let (k, r) = split(&t);
            match (r.arg("log"), cx(k).int()) {
                (Some(u), Some(k)) => p.push((u.clone(), k)),
                _ if depends(&t, x) => return None,
                _ => rest.push(t),
            }
        }
        // Common factors of the exponents only add false solutions.
        let g = p.iter().fold(0, |g, k| Int::S(g).gcd(&Int::S(k.1)).small().unwrap_or(1)).max(1);
        let p = p.into_iter().map(|(u, k)| u.powi(k / g)).collect();
        return general(&(mul(p) - f("exp", &(add(rest) * q(-1, g)))), x, d - 1);
    }
    lambert(g, x, &gens)
}
/// g as a polynomial in its generator number i, now called t.
fn rename_kernel(g: &S, c: &Ctx, i: usize, t: &S) -> Option<S> {
    let (p, _) = c.conv(g)?;
    Some(add(p.coeffs(i).iter().enumerate().map(|(k, q)| c.back(q) * t.powi(k as i64)).collect()))
}
/// a*x + b + c*exp(k*x) = 0 and (a*x + b)*exp(k*x) + c = 0
fn lambert(g: &S, x: &S, gens: &[S]) -> Option<Vec<S>> {
    let ex = gens.iter().find(|k| k.arg("exp").is_some() || matches!(&***k, Sx::Pow(b, _) if !depends(b, x)))?;
    let lg = match ex.arg("exp") { Some(u) => u.clone(), None => { let (b, k) = ex.base_exp(); k * f("log", &b) } };
    let u = coeffs_in(&lg, x).filter(|u| u.len() == 2 && gens.len() == 2)?;
    let t = hidden("e");
    let c = coeffs_in(&subs(g, &[(ex.clone(), t.clone())]), &t).filter(|c| c.len() == 2)?;
    let (p, r) = (coeffs_in(&c[1], x)?, coeffs_in(&c[0], x)?);
    let k = &u[1];
    let w = |z: S| {
        let z = simplify::simplify(&z);
        let mut v = vec![raw("lambertw", vec![n(0), z.clone()])];
        if let Some(m) = eval::number(&z, 20).filter(|_| !has_var(&z)) {
            if m.is_real() && m.re.is_neg() && m.re.to_f64() > -0.36787944117144233 {
                v.push(raw("lambertw", vec![n(-1), z]));
            }
        }
        v
    };
    let done = |z: S, off: S| w(z).into_iter().map(|v| simplify::light(&(v / k - &off))).collect::<Vec<_>>();
    let e0 = f("exp", &u[0]);
    match (p.len(), r.len()) {
        // (a x + b) e^(k x) = -c: y = k (x + b/a), y e^y = -c k/a e^(k b/a)
        (2, 1) => { let s = &p[0] / &p[1]; Some(done(-&r[0] * k / (&p[1] * &e0) * f("exp", &(k * &s)), s)) }
        // a x + b = -c e^(k x): y = -k (x + b/a), y e^y = c k/a e^(-k b/a)
        (1, 2) => {
            let s = &r[0] / &r[1];
            Some(w(&p[0] * &e0 * k / &r[1] * f("exp", &(-k * &s))).into_iter().map(|v| simplify::light(&(-v / k - &s))).collect())
        }
        _ => None,
    }
}
/// Solve u(x) = c for a function u.
fn invert(u: &S, c: &S, x: &S, d: u32) -> Option<Vec<S>> {
    let one = |a: &S, c: S| general(&(a - c), x, d - 1);
    if u == x {
        return Some(vec![c.clone()]);
    }
    if let Sx::Pow(b, k) = &**u {
        if !depends(b, x) {
            return if c.is_zero() { Some(vec![]) } else { one(k, simplify::light(&(f("log", c) / f("log", b)))) };
        }
        if let Some(m) = k.rat() {
            let r = pow(c, &rat(m.inv()));
            // Only principal roots count.
            let ok = has_var(c) || pow(&r, k) == *c || eval::number(&(pow(&r, k) - c), 30).is_some_and(|z| { let z = z.c64(); z.0.hypot(z.1) < 1e-15 });
            return if ok { one(b, expand(&r)) } else { Some(vec![]) };
        }
        return if !depends(k, x) { one(b, pow(c, &(n(1) / k))) } else { None };
    }
    let Sx::Fun(g, a) = &**u else { return None };
    let [a] = &a[..] else { return None };
    let g1 = |s: &str| f(s, c);
    let mut o = vec![];
    let both = |v: Vec<S>| -> Option<Vec<S>> {
        let mut w: Vec<S> = vec![];
        for c in v {
            one(a, c)?.into_iter().for_each(|r| if !w.contains(&r) { w.push(r) });
        }
        Some(w)
    };
    o.push(match &**g {
        "exp" if c.is_zero() => return Some(vec![]),
        "exp" => g1("log"),
        "log" => g1("exp"),
        "sin" if c.is_zero() => n(0),
        "sin" => { let s = g1("asin"); return both(vec![s.clone(), pi() - s]); }
        "cos" if c.is_zero() => pi() * q(1, 2),
        "cos" => { let s = g1("acos"); return both(vec![-&s, s]); }
        "tan" => g1("atan"),
        "cot" => g1("acot"),
        "sinh" => g1("asinh"),
        "cosh" => { let s = g1("acosh"); return both(vec![-&s, s]); }
        "tanh" => g1("atanh"),
        "asin" => g1("sin"),
        "acos" => g1("cos"),
        "atan" => g1("tan"),
        "asinh" => g1("sinh"),
        "acosh" => g1("cosh"),
        "atanh" => g1("tanh"),
        "lambertw" => c * g1("exp"),
        _ => return None,
    });
    both(o)
}

// ---- polynomials ----

/// All roots of an expression that is rational in x; None if it is not, or not solvable.
pub fn polynomial(e: &S, x: &S) -> Option<Vec<S>> {
    let c = Ctx::new(&[e], &[x.clone()], false)?;
    let ix = c.gens.iter().position(|g| g == x)?;
    if c.gens.iter().enumerate().any(|(i, g)| i != ix && depends(g, x)) {
        return None;
    }
    let (a, b) = c.conv(e)?;
    let (a, _) = c.cancel(a, b)?;
    let co: Vec<S> = a.coeffs(ix).iter().map(|k| c.back(k)).collect();
    if let Some(v) = binomial(&co) {
        return Some(v);
    }
    let mut o = vec![];
    let (_, fs) = poly::factor(&a);
    for (p, k) in fs {
        if p.deg(ix) == 0 {
            continue;
        }
        let co: Vec<S> = p.coeffs(ix).iter().map(|k| c.back(k)).collect();
        let r = irreducible(&co);
        (0..k).for_each(|_| o.extend(r.iter().cloned()));
    }
    sort_numbers(&mut o);
    Some(o)
}
/// a*x^n + b with numbers a and b
fn binomial(c: &[S]) -> Option<Vec<S>> {
    let k = c.len() as i64 - 1;
    if !(3..=24).contains(&k) || c[1..k as usize].iter().any(|x| !x.is_zero()) || c[0].is_zero() {
        return None;
    }
    let r = normal(&(-&c[0] / &c[k as usize]));
    let r0 = r.rat()?;
    let m = pow(&rat(r0.abs()), &q(1, k));
    // exp(i pi (2j + s)/k) with s = 1 for negative numbers
    let s = r0.is_neg() as i64;
    let mut v: Vec<S> = (0..k).map(|j| { let t = pi() * q(2 * j + s, k); expand(&(&m * (f("cos", &t) + im() * f("sin", &t)))) }).collect();
    sort_numbers(&mut v);
    Some(v)
}
/// Roots of an irreducible polynomial.
fn irreducible(c: &[S]) -> Vec<S> {
    match c.len() {
        2 => return vec![simplify::light(&(-&c[0] / &c[1]))],
        3 => {
            let d = simplify::light(&expand(&(c[1].powi(2) - n(4) * &c[2] * &c[0])));
            let s = int::root_any(&d);
            let r = |k: i64| { let v = (&c[1] + n(k) * &s) / (n(-2) * &c[2]); if has_var(&c[2]) { v } else { expand(&v) } };
            return vec![r(1), r(-1)];
        }
        _ => {}
    }
    // Powers of x^k only
    let g = c.iter().enumerate().filter(|(_, c)| !c.is_zero()).fold(0, |g, (i, _)| Int::S(g).gcd(&Int::S(i as i64)).small().unwrap());
    if g > 1 {
        let t: Vec<S> = c.iter().step_by(g as usize).cloned().collect();
        if g == 2 || t.len() == 2 && g <= 12 {
            return irreducible(&t).into_iter().flat_map(|r| {
                let m = pow(&simplify::light(&r), &q(1, g));
                (0..g).map(|j| { let a = pi() * q(2 * j, g); &m * (f("cos", &a) + im() * f("sin", &a)) }).collect::<Vec<_>>()
            }).collect();
        }
    }
    let nums: Option<Vec<Rat>> = c.iter().map(|x| x.rat().cloned()).collect();
    if let Some(r) = nums {
        let v = match r.len() {
            4 => cubic(&r),
            5 => quartic(&r),
            _ => None,
        };
        if let Some(v) = v {
            // Rounding would show a wrong choice of a root.
            if v.iter().all(|z| holds(&poly::from_coeffs(c, &hidden("z")), &hidden("z"), z)) {
                return v;
            }
        }
    }
    let z = var("z");
    let z = if c.iter().any(|k| k.has(&z)) { fresh(&z, c) } else { z };
    let p = poly::from_coeffs(c, &z);
    (1..c.len() as i64).map(|k| raw("root", vec![p.clone(), z.clone(), n(k)])).collect()
}
fn cubic(c: &[Rat]) -> Option<Vec<S>> {
    let (a, b, cc, d) = (&c[3], &(&c[2] / &c[3]), &(&c[1] / &c[3]), &c[0] / &c[3]);
    let _ = a;
    // x = y - b/3: y^3 + p y + q
    let third = Rat::of(1, 3);
    let s = b * &third;
    let p = cc - &(&(b * b) * &third);
    let qq = &(&(&(b * b) * b) * &Rat::of(2, 27)) - &(&(&(b * cc) * &third) - &d);
    let dd = &(&(&qq * &qq) * &Rat::of(1, 4)) + &(&p.pow(3) * &Rat::of(1, 27));
    let sh = rat(s);
    if dd.is_neg() {
        // Three real roots: 2 r cos((acos(..) - 2 pi k)/3)
        let r = sqrt(&rat(&-&p * &third));
        let t = f("acos", &expand(&(rat(&qq * &Rat::of(3, 2)) / (rat(p) * &r))));
        return Some((0..3).map(|k| n(2) * &r * f("cos", &(&t * q(1, 3) - pi() * q(2 * k, 3))) - &sh).collect());
    }
    let w = sqrt(&rat(dd));
    let half = rat(&qq * &Rat::of(-1, 2));
    let root = |x: S| if sign_num(&x) == Some(-1) { -pow(&-x, &q(1, 3)) } else { pow(&x, &q(1, 3)) };
    let (u, v) = if p.is_zero() { (root(rat(-&qq)), n(0)) } else {
        // The larger root first; the other follows from u v = -p/3.
        let u = root(if qq.is_neg() { &half + &w } else { &half - &w });
        let v = rat(&p * &Rat::of(-1, 3)) / &u;
        (u, v)
    };
    let m = -(&u + &v) * q(1, 2);
    let i = im() * sqrt(&n(3)) * (&u - &v) * q(1, 2);
    Some(vec![&u + &v - &sh, expand(&(&m - &i - &sh)), expand(&(m + i - sh))])
}
fn quartic(c: &[Rat]) -> Option<Vec<S>> {
    let m: Vec<Rat> = c.iter().map(|x| x / &c[4]).collect();
    let (b, cc, d, e) = (&m[3], &m[2], &m[1], &m[0]);
    let r = |a: i64, b: i64| Rat::of(a, b);
    let b2 = b * b;
    // x = y - b/4: y^4 + p y^2 + q y + s
    let p = cc - &(&b2 * &r(3, 8));
    let qq = &(d - &(&(b * cc) * &r(1, 2))) + &(&(&b2 * b) * &r(1, 8));
    let s = &(&(e - &(&(b * d) * &r(1, 4))) + &(&(&b2 * cc) * &r(1, 16))) - &(&(&b2 * &b2) * &r(3, 256));
    // Resolvent: 8 m^3 + 8 p m^2 + (2 p^2 - 8 s) m - q^2 = 0
    let res = vec![-&(&qq * &qq), &(&(&p * &p) * &r(2, 1)) - &(&s * &r(8, 1)), &p * &r(8, 1), r(8, 1)];
    let z = hidden("m");
    let v = polynomial(&poly::from_coeffs(&res.iter().map(|c| rat(c.clone())).collect::<Vec<_>>(), &z), &z)?;
    let m = v.into_iter().filter(|x| sign_num(x) == Some(1)).min_by_key(|x| x.size())?;
    let w = sqrt(&expand(&(n(2) * &m)));
    let sh = rat(b * &r(1, 4));
    let mut o = vec![];
    for a in [1, -1] {
        let u = expand(&-(n(2) * rat(p.clone()) + n(2) * &m + n(2 * a) * rat(qq.clone()) / &w));
        let u = simplify::light(&u);
        let t = if sign_num(&u) == Some(-1) { im() * sqrt(&-u) } else { sqrt(&u) };
        for k in [1, -1] {
            o.push(expand(&((n(a) * &w + n(k) * &t) * q(1, 2) - &sh)));
        }
    }
    Some(o)
}

// ---- systems ----

/// Every solution as a list of values for `x`; None if no method applies.
pub fn system(eq: &[S], x: &[S]) -> Option<Vec<Vec<S>>> {
    let eq: Vec<S> = eq.iter().filter(|e| !e.is_zero()).cloned().collect();
    if let Some(r) = linear_system(&eq, x) {
        return Some(r);
    }
    let mut v = eliminate(&eq, x, 8)?;
    v.retain(|s| {
        let m: Vec<(S, S)> = x.iter().cloned().zip(s.iter().cloned()).collect();
        eq.iter().all(|e| {
            let r = subs(e, &m);
            !r.is_nan() && (has_var(&r) || eval::number(&r, 30).is_none_or(|c| { let c = c.c64(); c.0.hypot(c.1) < 1e-12 }))
        })
    });
    let mut o: Vec<Vec<S>> = vec![];
    v.into_iter().map(|s| s.iter().map(simplify::light).collect::<Vec<_>>()).for_each(|s| if !o.contains(&s) { o.push(s) });
    // Order by the first unknown, then the second, ...
    let key = |s: &[S]| s.iter().map(|x| eval::number(x, 20).filter(|_| !has_var(x)).map(|c| c.c64())).collect::<Option<Vec<_>>>();
    if o.iter().all(|s| key(s).is_some()) {
        o.sort_by(|a, b| {
            let (a, b) = (key(a).unwrap(), key(b).unwrap());
            a.iter().zip(&b).map(|(a, b)| if (a.0 - b.0).abs() > 1e-12 { a.0.total_cmp(&b.0) } else if (a.1 - b.1).abs() > 1e-12 { a.1.total_cmp(&b.1) } else { Ordering::Equal }).find(|c| c.is_ne()).unwrap_or(Ordering::Equal)
        });
    }
    Some(o)
}
fn linear_system(eq: &[S], x: &[S]) -> Option<Vec<Vec<S>>> {
    let zero: Vec<(S, S)> = x.iter().map(|v| (v.clone(), n(0))).collect();
    let mut m = vec![];
    for e in eq {
        let mut row: Vec<S> = x.iter().map(|v| calc::diff(e, v)).collect();
        if row.iter().any(|c| x.iter().any(|v| depends(c, v))) {
            row = row.iter().map(normal).collect();
            if row.iter().any(|c| x.iter().any(|v| depends(c, v))) {
                return None;
            }
        }
        row.push(-subs(e, &zero));
        m.push(row);
    }
    let (r, k) = (m.len(), x.len());
    if r == 0 {
        return None;
    }
    let a = crate::value::Arr::new(vec![r, k + 1], (0..=k).flat_map(|j| m.iter().map(move |w| w[j].clone())).collect());
    let (e, p) = matrix::rref(&a);
    if p.contains(&k) {
        return Some(vec![]);
    }
    // Unknowns that stay free are set to zero, as MATLAB does.
    Some(vec![(0..k).map(|j| p.iter().position(|c| *c == j).map_or_else(|| n(0), |i| simplify::light(&e.data[i + k * r]))).collect()])
}
fn eliminate(eq: &[S], x: &[S], d: u32) -> Option<Vec<Vec<S>>> {
    if late() || d == 0 {
        return None;
    }
    if x.is_empty() {
        return Some(if eq.iter().all(|e| has_var(e) || calc::zeroish(e) || eval::number(e, 30).is_some_and(|c| { let c = c.c64(); c.0.hypot(c.1) < 1e-15 })) { vec![vec![]] } else { vec![] });
    }
    if eq.is_empty() {
        return Some(vec![vec![n(0); x.len()]]);
    }
    // Pick the equation and unknown that are easiest to separate.
    let mut best: Option<(usize, usize, usize)> = None;
    for (i, e) in eq.iter().enumerate() {
        let used = x.iter().filter(|v| depends(e, v)).count();
        for (j, v) in x.iter().enumerate() {
            if !depends(e, v) {
                continue;
            }
            let cost = match coeffs_in(&poly::numden(e).0, v) {
                Some(_) if used == 1 => 0,
                Some(c) if c.len() == 2 && !x.iter().any(|w| depends(&c[1], w)) => 1 + c[0].size(),
                Some(c) if c.len() == 2 => 40 + c[0].size() + c[1].size(),
                Some(c) if c.len() == 3 && c[1].is_zero() => 200 + c[0].size(),
                Some(c) => 500 * c.len(),
                None if used == 1 => 100,
                None => 2000,
            };
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, i, j));
            }
        }
    }
    let Some((cost, i, j)) = best else {
        return if eq.iter().all(calc::zeroish) { Some(vec![vec![n(0); x.len()]]) } else { Some(vec![]) };
    };
    let (e, v) = (&eq[i], &x[j]);
    let others: Vec<S> = eq.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, e)| e.clone()).collect();
    let left: Vec<S> = x.iter().filter(|w| *w != v).cloned().collect();
    let mut o = vec![];
    // Nonlinear in everything: resultants avoid nested roots.
    if cost >= 200 && !others.is_empty() && !left.is_empty() {
        if let Some(r) = by_resultant(e, &others, v, &left, d) {
            for s in r {
                let m: Vec<(S, S)> = left.iter().cloned().zip(s.iter().cloned()).collect();
                let es: Vec<S> = eq.iter().map(|e| subs(e, &m)).collect();
                let Some(g) = es.iter().filter(|e| depends(e, v)).min_by_key(|e| e.size()) else { continue };
                for y in roots_of(g, v)? {
                    let ok = es.iter().all(|e| holds(e, v, &y));
                    if ok {
                        let mut s = s.clone();
                        s.insert(j, y);
                        o.push(s);
                    }
                }
            }
            return Some(o);
        }
    }
    for r in roots_of(e, v)? {
        let next: Vec<S> = others.iter().map(|e| poly::numden(&subs(e, &[(v.clone(), r.clone())])).0).filter(|e| !e.is_zero()).collect();
        for s in eliminate(&next, &left, d - 1)? {
            let m: Vec<(S, S)> = left.iter().cloned().zip(s.iter().cloned()).collect();
            let y = simplify::light(&subs(&r, &m));
            let mut s = s;
            s.insert(j, y);
            o.push(s);
        }
    }
    Some(o)
}
fn by_resultant(e: &S, others: &[S], v: &S, left: &[S], d: u32) -> Option<Vec<Vec<S>>> {
    let all: Vec<&S> = std::iter::once(e).chain(others).collect();
    let mut first = vec![v.clone()];
    first.extend(left.iter().cloned());
    let c = Ctx::new(&all, &first, false)?;
    let ix = c.gens.iter().position(|g| g == v)?;
    if c.gens.iter().any(|g| !first.contains(g) && first.iter().any(|w| depends(g, w))) {
        return None;
    }
    let p = c.conv(e)?.0;
    let next = others.iter().map(|o| { let q = c.conv(o)?.0; if q.deg(ix) == 0 { Some(c.back(&q)) } else { Some(c.back(&poly::resultant(&p, &q, ix)?)) } }).collect::<Option<Vec<S>>>()?;
    if next.iter().any(|e| e.is_zero()) {
        return None;
    }
    eliminate(&next, left, d - 1)
}

// ---- numerical solutions ----

/// All roots of a polynomial with numeric coefficients.
pub fn numeric_roots(e: &S, x: &S, p: u32) -> Option<Vec<S>> {
    let (a, _) = poly::numden(e);
    let c = coeffs_in(&a, x)?.iter().map(|c| eval::number(c, p + 20)).collect::<Option<Vec<_>>>()?;
    if c.len() < 2 || c.len() > 80 {
        return None;
    }
    // Repeated roots converge badly: take the factors one by one.
    let ctx = Ctx::new(&[&a], &[x.clone()], false);
    if let Some(ix) = ctx.as_ref().filter(|c| c.gens.len() == 1).and_then(|c| c.gens.iter().position(|g| g == x)) {
        let ctx = ctx.unwrap();
        let (pa, _) = ctx.conv(&a)?;
        let mut o = vec![];
        for (g, k) in poly::square_free(&pa.primitive().1, ix) {
            let c: Vec<Cx> = g.coeffs(ix).iter().map(|c| Cx::real(c.as_const().unwrap())).collect();
            let r = eval::poly_roots(&c, p)?;
            (0..k).for_each(|_| o.extend(r.iter().cloned().map(cx)));
        }
        sort_numbers(&mut o);
        return Some(o);
    }
    let mut o: Vec<S> = eval::poly_roots(&c, p)?.into_iter().map(cx).collect();
    sort_numbers(&mut o);
    Some(o)
}
/// Newton's method for a system, from the given start.
pub fn newton(eq: &[S], x: &[S], start: &[Cx], p: u32) -> Option<Vec<Cx>> {
    let w = p + 10;
    let jac: Vec<Vec<S>> = eq.iter().map(|e| x.iter().map(|v| calc::diff(e, v)).collect()).collect();
    let mut z: Vec<Cx> = start.to_vec();
    let mut old = f64::INFINITY;
    for step in 0..150 {
        if late() {
            return None;
        }
        let env: Vec<(S, Cx)> = x.iter().cloned().zip(z.iter().cloned()).collect();
        let v = eq.iter().map(|e| eval::at(e, &env, w)).collect::<Option<Vec<_>>>()?;
        let size = v.iter().map(|c| { let c = c.c64(); c.0.hypot(c.1) }).fold(0.0, f64::max);
        if !size.is_finite() {
            return None;
        }
        let mut m = jac.iter().map(|r| r.iter().map(|e| eval::at(e, &env, w)).collect::<Option<Vec<_>>>()).collect::<Option<Vec<_>>>()?;
        // Gaussian elimination
        let k = x.len();
        let mut b: Vec<Cx> = v.iter().map(|c| c.neg()).collect();
        let abs = |c: &Cx| { let c = c.c64(); c.0.hypot(c.1) };
        for c in 0..k {
            let r = (c..k).max_by(|i, j| abs(&m[*i][c]).total_cmp(&abs(&m[*j][c])))?;
            if m[r][c].is_zero() {
                return None;
            }
            m.swap(r, c);
            b.swap(r, c);
            let inv = m[c][c].inv();
            for r in 0..k {
                if r != c {
                    let q = m[r][c].mul(&inv).neg();
                    for j in c..k {
                        m[r][j] = m[r][j].add(&q.mul(&m[c][j]));
                    }
                    b[r] = b[r].add(&q.mul(&b[c]));
                }
            }
        }
        let dx: Vec<Cx> = (0..k).map(|i| b[i].mul(&m[i][i].inv())).collect();
        let move_ = dx.iter().map(abs).fold(0.0, f64::max);
        let scale = 1.0 + z.iter().map(abs).fold(0.0, f64::max);
        // Shorten steps that run away.
        let t = if move_ > 5.0 * scale { Rat::from_f64(5.0 * scale / move_) } else { Rat::one() };
        z = z.iter().zip(&dx).map(|(a, d)| a.add(&d.mul(&Cx::real(t.clone())))).collect();
        if move_ < scale * 10f64.powi(-(p as i32).min(280)) {
            let env: Vec<(S, Cx)> = x.iter().cloned().zip(z.iter().cloned()).collect();
            let ok = eq.iter().all(|e| eval::at(e, &env, w).is_some_and(|c| abs(&c) < 1e-6 * scale));
            return ok.then_some(z);
        }
        if step > 60 && size > old {
            return None;
        }
        old = size;
    }
    None
}
