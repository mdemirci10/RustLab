//! Integrals. Every antiderivative is checked by differentiation before it is returned.
use super::poly::{coeffs_in, expand, Ctx, Poly};
use super::*;

/// Depth of nested attempts.
const DEEP: u32 = 7;

/// Antiderivative, or None when no method applies.
pub fn integrate(e: &S, x: &S) -> Option<S> {
    let r = whole(e, x)?;
    match calc::agree(&calc::diff(&r, x), e, x) {
        Some(false) => None,
        Some(true) => Some(r),
        // Not computable (unknown functions): trust exact arithmetic only.
        None => simplify::normal(&(calc::diff(&r, x) - e)).is_zero().then_some(r),
    }
}
fn whole(e: &S, x: &S) -> Option<S> {
    if let Sx::Fun(g, a) = &**e {
        if &**g == "piecewise" {
            let mut v = a.clone();
            for i in 0..a.len() {
                if i % 2 == 1 || i + 1 == a.len() {
                    v[i] = go(&a[i], x, DEEP)?;
                }
            }
            return Some(fun("piecewise", v));
        }
    }
    let r = go(e, x, DEEP).or_else(|| {
        let s = simplify::simplify(e);
        if s == *e { None } else { go(&s, x, DEEP) }
    })?;
    Some(tidy(&r, x))
}
/// Collect the pieces of a result the way MATLAB shows them.
fn tidy(r: &S, x: &S) -> S {
    let r = drop_constant(&expand_light(&neater(r, x)), x);
    // exp(x)*x^2 - 2*x*exp(x) + 2*exp(x) = exp(x)*(x^2 - 2*x + 2)
    let c = common_factor(&r);
    if c.size() < r.size() { c } else { r }
}
/// atan(tan(u)) = u up to a constant, exp(x*log(2)) = 2^x, and shorter fractions.
fn neater(e: &S, x: &S) -> S {
    if let Some(u) = e.arg("atan").and_then(|u| u.arg("tan")).filter(|u| linear(u, x).is_some()) {
        return u.clone();
    }
    if let Some(b) = e.arg("exp").and_then(|u| (u / x).arg("log").cloned()) {
        return pow(&b, x);
    }
    let r = e.map(&mut |k| neater(k, x));
    if let Sx::Add(v) = &*r {
        return add(v.iter().map(|t| { let m = if rational_in(t, x) && depends(t, x) { simplify::factored(t, false) } else { t.clone() }; if m.size() <= t.size() + 1 { m } else { t.clone() } }).collect());
    }
    r
}
fn expand_light(r: &S) -> S {
    let e = expand(r);
    if e.size() <= r.size() + 6 { e } else { r.clone() }
}
fn drop_constant(r: &S, x: &S) -> S {
    if let Sx::Add(v) = &**r { add(v.iter().filter(|t| depends(t, x)).cloned().collect()) } else { r.clone() }
}
fn common_factor(e: &S) -> S {
    let Sx::Add(v) = &**e else { return e.clone() };
    let mut g: Option<Vec<(S, S)>> = None;
    for t in v {
        let k: Vec<(S, S)> = split(t).1.factors().iter().map(|x| x.base_exp()).collect();
        g = Some(match g {
            None => k,
            Some(g) => g.into_iter().filter_map(|(b, e)| {
                let m = k.iter().find(|y| y.0 == b)?;
                match (e.int(), m.1.int()) {
                    (Some(p), Some(q)) if (p > 0) == (q > 0) => Some((b, n(if p > 0 { p.min(q) } else { p.max(q) }))),
                    _ => (e == m.1).then_some((b, e)),
                }
            }).collect(),
        });
    }
    let g = mul(g.unwrap().iter().filter(|x| !x.0.is_one()).map(|(b, e)| pow(b, e)).collect());
    if g.is_one() {
        return e.clone();
    }
    let s = n(if v.iter().all(|t| split(t).0.is_neg()) { -1 } else { 1 });
    mul(vec![s.clone(), g.clone(), add(v.iter().map(|t| &s * t / &g).collect())])
}
fn put(e: &S, x: &S, v: &S) -> S {
    subs(e, &[(x.clone(), v.clone())])
}
/// a, b with u = a*x + b.
fn linear(u: &S, x: &S) -> Option<(S, S)> {
    let c = coeffs_in(u, x)?;
    if c.len() == 2 { Some((c[1].clone(), c[0].clone())) } else { None }
}
fn rational_in(e: &S, x: &S) -> bool {
    match &**e {
        _ if e == x || !depends(e, x) => true,
        Sx::Add(v) | Sx::Mul(v) => v.iter().all(|k| rational_in(k, x)),
        Sx::Pow(b, k) => k.int().is_some() && rational_in(b, x),
        _ => false,
    }
}

fn go(e: &S, x: &S, d: u32) -> Option<S> {
    if late() || d == 0 || e.is_nan() {
        return None;
    }
    if !depends(e, x) {
        return Some(e * x);
    }
    // Constant factors
    let (c, r): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|t| !depends(t, x));
    if !c.is_empty() {
        let (c, r) = (mul(c), go(&mul(r), x, d)?);
        return Some(match &*r {
            Sx::Fun(g, v) if &**g == "piecewise" => fun("piecewise", v.iter().enumerate().map(|(i, t)| if i % 2 == 1 || i + 1 == v.len() { &c * t } else { t.clone() }).collect()),
            _ => c * r,
        });
    }
    if let Some(r) = table(e, x) {
        return Some(r);
    }
    if rational_in(e, x) {
        return rational(e, x, d);
    }
    if let Sx::Add(v) = &**e {
        if let Some(r) = sum(v, x, d) {
            return Some(r);
        }
    }
    let m = expand(e);
    if m != *e {
        if let Sx::Add(v) = &*m {
            if v.len() <= 60 {
                if let Some(r) = sum(v, x, d) {
                    return Some(r);
                }
            }
        }
    }
    special(e, x)
        .or_else(|| substitute(e, x, d))
        .or_else(|| exp_poly(e, x))
        .or_else(|| gauss(e, x))
        .or_else(|| waves(e, x, d))
        .or_else(|| roots(e, x, d))
        .or_else(|| parts(e, x, d))
        .or_else(|| functions(e, x, d))
        .or_else(|| by_log(e, x, d))
        .or_else(|| by_sign(e, x, d))
}
/// abs(u) = s*u with the sign s of a linear u; both parts must fit together where u = 0.
fn by_sign(e: &S, x: &S, d: u32) -> Option<S> {
    let mut u = None;
    e.any(&mut |k| { if let Some(a) = k.arg("abs").filter(|a| depends(a, x)) { u = Some(a.clone()) } false });
    let u = u?;
    let (a, b) = linear(&u, x)?;
    let s = hidden(&format!("s{d}"));
    let c = coeffs_in(&subs(e, &[(f("abs", &u), &s * &u)]), &s)?;
    let (mut even, mut odd) = (vec![], vec![]);
    c.into_iter().enumerate().for_each(|(i, c)| if i % 2 == 0 { even.push(c) } else { odd.push(c) });
    let (even, odd) = (go(&add(even), x, d - 1)?, go(&add(odd), x, d - 1)?);
    let odd = simplify::factored(&(&odd - put(&odd, x, &(-b / a))), false);
    Some(even + f("abs", &u) * simplify::light(&(odd / &u)))
}
/// x = exp(t) for functions of log(x)
fn by_log(e: &S, x: &S, d: u32) -> Option<S> {
    let l = f("log", x);
    let t = fresh(&hidden("l"), &[e.clone()]);
    if !e.has(&l) {
        return None;
    }
    let g = subs(&subs(e, &[(l.clone(), t.clone())]), &[(x.clone(), f("exp", &t))]);
    let r = go(&(g * f("exp", &t)), &t, d - 1)?;
    Some(subs(&r, &[(t, l)]))
}
fn sum(v: &[S], x: &S, d: u32) -> Option<S> {
    v.iter().map(|t| go(t, x, d)).collect::<Option<Vec<_>>>().map(add)
}
/// Elementary functions of a linear argument and powers.
fn table(e: &S, x: &S) -> Option<S> {
    if e == x {
        return Some(x.powi(2) * q(1, 2));
    }
    if let Sx::Pow(b, k) = &**e {
        if let Some((a, _)) = linear(b, x).filter(|_| !depends(k, x)) {
            if k.int() == Some(-1) {
                return Some(f("log", b) / a);
            }
            let k1 = k + n(1);
            if matches!(**b, Sx::Add(_)) || k1.rat().is_some() {
                return Some(pow(b, &k1) / (a * k1));
            }
            return Some(raw("piecewise", vec![rel(Rl::Eq, k, &n(-1)), f("log", b) / &a, rel(Rl::Ne, k, &n(-1)), pow(b, &k1) / (a * k1)]));
        }
        if !depends(b, x) {
            let (a, _) = linear(k, x)?;
            return Some(e / (a * f("log", b)));
        }
        // tan^2, 1/cos^2 and the like
        let (g, u) = if let Sx::Fun(g, a) = &**b { (g, a.first()?) } else { return None };
        let (a, _) = linear(u, x)?;
        let r = match (&**g, k.int()?) {
            ("cos", -2) => f("tan", u),
            ("sin", -2) => -f("cot", u),
            ("tan", 2) => f("tan", u) - &a * x,
            ("cosh", -2) => f("tanh", u),
            ("sinh", -2) => -f("coth", u),
            ("tanh", 2) => &a * x - f("tanh", u),
            ("log", -1) => f("logint", u),
            _ => return None,
        };
        return Some(r / a);
    }
    let Sx::Fun(g, v) = &**e else { return None };
    let [u] = &v[..] else { return None };
    let (a, b) = linear(u, x)?;
    let g1 = |s: &str| f(s, u);
    let l1 = |t: S| f("log", &t);
    let r = match &**g {
        "exp" => g1("exp"),
        "sin" => -g1("cos"),
        "cos" => g1("sin"),
        "tan" => -l1(g1("cos")),
        "cot" => l1(g1("sin")),
        "sinh" => g1("cosh"),
        "cosh" => g1("sinh"),
        "tanh" => l1(g1("cosh")),
        "coth" => l1(g1("sinh")),
        "log" => u * (g1("log") - n(1)),
        "atan" => u * g1("atan") - l1(u.powi(2) + n(1)) * q(1, 2),
        "asin" => u * g1("asin") + sqrt(&(n(1) - u.powi(2))),
        "acos" => u * g1("acos") - sqrt(&(n(1) - u.powi(2))),
        "asinh" => u * g1("asinh") - sqrt(&(u.powi(2) + n(1))),
        "acosh" => u * g1("acosh") - sqrt(&(u - n(1))) * sqrt(&(u + n(1))),
        "atanh" => u * g1("atanh") + l1(u.powi(2) - n(1)) * q(1, 2),
        "erf" => u * g1("erf") + f("exp", &-u.powi(2)) / sqrt(&pi()),
        "erfc" => u * g1("erfc") - f("exp", &-u.powi(2)) / sqrt(&pi()),
        "heaviside" => u * g1("heaviside"),
        "dirac" => g1("heaviside"),
        "abs" if is_real(x) || b.is_zero() || is_real(&b) => u * g1("abs") * q(1, 2),
        "sign" => g1("abs"),
        "sinint" => u * g1("sinint") + g1("cos"),
        "cosint" => u * g1("cosint") - g1("sin"),
        "ei" => u * g1("ei") - g1("exp"),
        "logint" => u * g1("logint") - f("ei", &(n(2) * g1("log"))),
        _ => return None,
    };
    Some(r / a)
}
/// Integrands that define special functions.
fn special(e: &S, x: &S) -> Option<S> {
    let v = e.factors();
    // g(a*x + b)/(x + c) with a matching shift
    if v.len() == 2 {
        for (p, k) in [(&v[0], &v[1]), (&v[1], &v[0])] {
            let (b, m) = k.base_exp();
            let Sx::Fun(g, a) = &**p else { continue };
            if m.int() != Some(-1) || a.len() != 1 {
                continue;
            }
            let (Some((a1, b1)), Some((a2, b2))) = (linear(&a[0], x), linear(&b, x)) else { continue };
            let s = simplify::normal(&(&b1 - &b2 * &a1 / &a2));
            let u = &a1 / &a2 * &b;
            let (si, ci) = (|| f("sinint", &u), || f("cosint", &u));
            let r = match &**g {
                "exp" => f("exp", &s) * f("ei", &u),
                "sin" => f("cos", &s) * si() + if s.is_zero() { n(0) } else { f("sin", &s) * ci() },
                "cos" => f("cos", &s) * ci() - if s.is_zero() { n(0) } else { f("sin", &s) * si() },
                _ => continue,
            };
            return Some(r / a2);
        }
    }
    // sin(a*x^2), cos(a*x^2)
    if let Sx::Fun(g, a) = &**e {
        if matches!(&**g, "sin" | "cos") {
            let c = coeffs_in(&a[0], x)?;
            if c.len() == 3 && c[0].is_zero() && c[1].is_zero() && !split(&c[2]).0.is_neg() {
                let k = sqrt(&(n(2) * &c[2] / pi()));
                return Some(f(if &**g == "sin" { "fresnels" } else { "fresnelc" }, &(x * &k)) / k);
            }
        }
    }
    None
}

// ---- rational functions ----

/// Polynomial division in x with coefficients that are expressions: (quotient, remainder).
pub fn divide(a: &[S], b: &[S]) -> (Vec<S>, Vec<S>) {
    let mut r = a.to_vec();
    let nb = b.len();
    if a.len() < nb {
        return (vec![], r);
    }
    let mut o = vec![n(0); a.len() - nb + 1];
    for k in (0..o.len()).rev() {
        let c = simplify::normal(&(&r[k + nb - 1] / &b[nb - 1]));
        for (j, y) in b.iter().enumerate() {
            r[k + j] = simplify::normal(&(&r[k + j] - &c * y));
        }
        o[k] = c;
    }
    r.truncate(nb - 1);
    while r.last().is_some_and(|c| c.is_zero()) {
        r.pop();
    }
    (o, r)
}
/// Polynomial part and terms (numerator, factor, power) of a partial fraction expansion.
pub fn partial(e: &S, x: &S, split_roots: bool) -> Option<(S, Vec<(S, S, u32)>)> {
    let c = Ctx::new(&[e], &[x.clone()], false)?;
    let ix = c.gens.iter().position(|g| g == x)?;
    let (a, b) = c.conv(e)?;
    let (a, b) = c.cancel(a, b)?;
    let list = |p: &Poly| p.coeffs(ix).iter().map(|k| c.back(k)).collect::<Vec<S>>();
    let (lead, fs) = poly::factor(&b);
    let mut fs: Vec<(Vec<S>, u32)> = fs.iter().map(|(f, k)| (list(f), *k)).collect();
    // Factors without x belong to the numerator.
    let mut scale = rat(lead);
    fs.retain(|(f, k)| if f.len() == 1 { scale = &scale * f[0].powi(*k as i64); false } else { true });
    if split_roots {
        fs = fs.into_iter().flat_map(|(f, k)| real_quadratics(&f).into_iter().map(move |g| (g, k))).collect();
    }
    let times = |a: &[S], b: &[S]| {
        let mut o = vec![n(0); (a.len() + b.len()).saturating_sub(1)];
        for (i, p) in a.iter().enumerate() {
            for (j, q) in b.iter().enumerate() {
                o[i + j] = &o[i + j] + p * q;
            }
        }
        o.iter().map(expand).collect::<Vec<S>>()
    };
    let den = fs.iter().fold(vec![n(1)], |a, (f, k)| (0..*k).fold(a, |a, _| times(&a, f)));
    let num: Vec<S> = list(&a).iter().map(|c| c / &scale).collect();
    let (quo, rem) = divide(&num, &den);
    let whole = poly::from_coeffs(&quo, x);
    if rem.is_empty() {
        return Some((whole, vec![]));
    }
    if fs.len() == 1 && fs[0].1 == 1 {
        return Some((whole, vec![(poly::from_coeffs(&rem, x), poly::from_coeffs(&fs[0].0, x), 1)]));
    }
    // Unknown numerators from a linear system.
    let size = den.len() - 1;
    if size > 24 {
        return None;
    }
    let mut cols: Vec<(usize, u32, usize)> = vec![];
    let mut m: Vec<Vec<S>> = vec![vec![]; size];
    for (i, (f, k)) in fs.iter().enumerate() {
        for p in 1..=*k {
            // den / f^p
            let rest = fs.iter().enumerate().fold(vec![n(1)], |a, (j, (g, l))| (0..if i == j { k - p } else { *l }).fold(a, |a, _| times(&a, g)));
            for t in 0..f.len() - 1 {
                cols.push((i, p, t));
                (0..size).for_each(|r| m[r].push(r.checked_sub(t).and_then(|r| rest.get(r).cloned()).unwrap_or_else(|| n(0))));
            }
        }
    }
    let rhs: Vec<S> = (0..size).map(|r| rem.get(r).cloned().unwrap_or_else(|| n(0))).collect();
    let sol = matrix::solve_unique(m, rhs)?;
    let mut o = vec![];
    for (i, (f, k)) in fs.iter().enumerate() {
        for p in 1..=*k {
            let num = add(cols.iter().zip(&sol).filter(|(c, _)| c.0 == i && c.1 == p).map(|(c, s)| s * x.powi(c.2 as i64)).collect());
            if !num.is_zero() {
                o.push((num, poly::from_coeffs(f, x), p));
            }
        }
    }
    Some((whole, o))
}
/// Split an irreducible even quartic into quadratics with square roots.
fn real_quadratics(g: &[S]) -> Vec<Vec<S>> {
    let keep = || vec![g.to_vec()];
    if g.len() != 5 || !g[1].is_zero() || !g[3].is_zero() {
        return keep();
    }
    let (Some(a), Some(p), Some(r)) = (g[4].rat(), g[2].rat(), g[0].rat()) else { return keep() };
    let (p, r) = (p / a, r / a);
    let disc = &(&p * &p) - &(&r * &Rat::int(4));
    let one = n(1);
    if !disc.is_neg() {
        let s = sqrt(&rat(disc));
        let h = q(1, 2);
        let t = |k: i64| (rat(p.clone()) + n(k) * &s) * &h;
        return vec![vec![expand(&(t(1) * rat(a.clone()))), n(0), rat(a.clone())], vec![expand(&t(-1)), n(0), one]];
    }
    // x^4 + p x^2 + r = (x^2 + b x + s)(x^2 - b x + s)
    let s = sqrt(&rat(r));
    let b = sqrt(&(n(2) * &s - rat(p)));
    vec![vec![&s * rat(a.clone()), &b * rat(a.clone()), rat(a.clone())], vec![s, -b, one]]
}
fn rational(e: &S, x: &S, d: u32) -> Option<S> {
    if let Some(c) = coeffs_in(e, x) {
        return Some(add(c.iter().enumerate().map(|(k, c)| c * x.powi(k as i64 + 1) * q(1, k as i64 + 1)).collect()));
    }
    // t = x^k when only such powers occur besides x^(k-1)
    if let Some(r) = power_step(e, x, d) {
        return Some(r);
    }
    let (w, v) = partial(e, x, true)?;
    let mut o = vec![go(&w, x, d)?];
    for (a, b, k) in v {
        o.push(fraction(&coeffs_in(&a, x)?, &coeffs_in(&b, x)?, k, x)?);
    }
    Some(add(o))
}
fn power_step(e: &S, x: &S, d: u32) -> Option<S> {
    let c = Ctx::new(&[e], &[x.clone()], false)?;
    let ix = c.gens.iter().position(|g| g == x)?;
    let (a, b) = c.conv(e)?;
    let (a, b) = c.cancel(a, b)?;
    let ks = |p: &Poly| p.t.keys().map(|m| m[ix]).collect::<Vec<_>>();
    let (na, nb) = (ks(&a), ks(&b));
    // x*f(x^k)*x^(k-1): all exponents of num*x and of den are multiples of k.
    let g = na.iter().map(|k| k + 1).chain(nb.iter().copied()).fold(0u32, |g, k| Int::S(g as i64).gcd(&Int::S(k as i64)).small().unwrap() as u32);
    if g < 2 {
        return None;
    }
    let t = hidden(&format!("p{d}"));
    let drop = |p: &Poly, s: u32| c.back(&Poly { n: p.n, t: p.t.iter().map(|(m, v)| { let mut m = m.clone(); m[ix] = (m[ix] + s) / g; (m, v.clone()) }).collect() });
    let h = put(&(drop(&a, 1) / drop(&b, 0) / x), x, &t);
    Some(put(&go(&h, &t, d - 1)?, &t, &x.powi(g as i64)) * q(1, g as i64))
}
/// Integral of a(x)/b(x)^k for b linear or quadratic.
fn fraction(a: &[S], b: &[S], k: u32, x: &S) -> Option<S> {
    let bx = poly::from_coeffs(b, x);
    if b.len() == 2 {
        let c = &a[0] / &b[1];
        return Some(if k == 1 { c * f("log", &monic_like(&bx)) } else { c * bx.powi(1 - k as i64) * q(1, 1 - k as i64) });
    }
    if b.len() != 3 {
        return None;
    }
    let (p, qq, r) = (&b[2], &b[1], &b[0]);
    let (a0, a1) = (a[0].clone(), a.get(1).cloned().unwrap_or_else(|| n(0)));
    // a1 x + a0 = a1/(2p) b' + s
    let s = simplify::normal(&(&a0 - &a1 * qq / (n(2) * p)));
    let m = &a1 / (n(2) * p);
    let first = if k == 1 { &m * f("log", &bx) } else { &m * bx.powi(1 - k as i64) * q(1, 1 - k as i64) };
    if s.is_zero() {
        return Some(first);
    }
    Some(first + s * inverse_quadratic(p, qq, r, k, x)?)
}
/// The logarithm of x - 1 rather than of 1 - x or 2*x - 2.
fn monic_like(b: &S) -> S {
    let c = match &**b { Sx::Add(v) => v.iter().map(|t| split(t).0).find(|c| c.is_real() && c.exact()), _ => None };
    match c {
        Some(_) if split(&b.terms()[b.terms().len() - 1]).0.is_neg() => -b,
        _ => b.clone(),
    }
}
/// Integral of 1/(p x^2 + q x + r)^k.
fn inverse_quadratic(p: &S, qq: &S, r: &S, k: u32, x: &S) -> Option<S> {
    let dd = simplify::normal(&(n(4) * p * r - qq.powi(2)));
    let lin = n(2) * p * x + qq;
    if dd.is_zero() {
        return Some(n(-2) / lin);
    }
    if k > 1 {
        let b = p * x.powi(2) + qq * x + r;
        let k1 = k as i64 - 1;
        let rest = inverse_quadratic(p, qq, r, k - 1, x)?;
        return Some(&lin / (n(k1) * &dd * b.powi(k1)) + n(2 * (2 * k1 - 1)) * p / (n(k1) * &dd) * rest);
    }
    let neg = sign_of(&dd) == Some(-1) || sign_of(&dd).is_none() && dd.factors().iter().any(|c| c.rat().is_some_and(|c| c.is_neg()));
    if neg {
        // Two real roots: atanh, or logarithms if the root is rational.
        let s = root_any(&-&dd);
        if s.any(&mut |k| matches!(&**k, Sx::Pow(_, e) if e.int().is_none())) {
            return Some(n(-2) / &s * f("atanh", &expand(&(lin / s))));
        }
        let g = |t: S| f("log", &simplify::normal(&(x + (qq + t) / (n(2) * p))));
        return Some((g(-&s) - g(s.clone())) / s);
    }
    let s = root_any(&dd);
    Some(n(2) / &s * f("atan", &expand(&simplify::light(&(lin / s)))))
}
/// A square root, taking perfect squares apart without absolute values.
pub fn root_any(e: &S) -> S {
    let r = sqrt(&simplify::factored(e, false));
    fn open(e: &S) -> S {
        let e = e.map(&mut open);
        if let Sx::Pow(b, k) = &*e {
            if *k == q(1, 2) {
                return mul(b.factors().iter().map(|x| { let (b, m) = x.base_exp(); if let Some(m) = m.int().filter(|m| m % 2 == 0) { b.powi(m / 2) } else { sqrt(x) } }).collect());
            }
        }
        e
    }
    open(&r)
}

// ---- substitution ----

fn substitute(e: &S, x: &S, d: u32) -> Option<S> {
    let mut c: Vec<S> = vec![];
    fn gather(e: &S, x: &S, c: &mut Vec<S>) {
        if !depends(e, x) || e == x {
            return;
        }
        match &**e {
            Sx::Fun(_, a) => {
                c.push(e.clone());
                c.extend(a.iter().filter(|u| *u != x && depends(u, x)).cloned());
            }
            Sx::Pow(b, k) => {
                if depends(k, x) {
                    c.push(e.clone());
                    c.push(k.clone());
                } else if b != x {
                    c.push(b.clone());
                } else if let Some(k) = k.int() {
                    c.push(x.powi(k.abs()));
                    if k % 2 == 0 {
                        c.push(x.powi(k.abs() / 2));
                    }
                }
            }
            _ => {}
        }
        e.kids().iter().for_each(|k| gather(k, x, c));
    }
    gather(e, x, &mut c);
    // d(x^k)/dx may hide in x^(k-1)
    let mut seen: Vec<S> = vec![];
    for u in c {
        if !seen.contains(&u) && u != *x && linear(&u, x).is_none() {
            seen.push(u);
        }
    }
    seen.sort_by_key(|u| u.size());
    let t = hidden(&format!("u{d}"));
    for u in seen.iter().take(10) {
        let du = calc::diff(u, x);
        if du.is_zero() || du.is_nan() || late() {
            continue;
        }
        let back = |g: &S| swap(g, u, &t);
        let direct = back(&(e / &du));
        let g = if depends(&direct, x) {
            let g = back(&simplify::normal(&(e / &du)));
            // Another chance: express x by u.
            if depends(&g, x) { continue } else { g }
        } else {
            direct
        };
        if let Some(r) = go(&g, &t, d - 1) {
            return Some(put(&r, &t, u));
        }
    }
    None
}
/// Replace u, and its powers and multiples in exponentials, by t.
fn swap(e: &S, u: &S, t: &S) -> S {
    if e == u {
        return t.clone();
    }
    if let (Some(a), Some(b)) = (e.arg("exp"), u.arg("exp")) {
        if let Some(k) = (a / b).int() {
            return t.powi(k);
        }
    }
    if let Sx::Pow(b, k) = &**e {
        if let Sx::Pow(p, m) = &**u {
            if p == b {
                if let (Some(k), Some(m)) = (k.rat(), m.rat()) {
                    let q = k / m;
                    if q.is_int() {
                        return pow(t, &rat(q));
                    }
                }
            }
        }
    }
    if let (Sx::Add(v), Sx::Add(w)) = (&**e, &**u) {
        // x^2 + 3 seen from u = x^2 + 1, or 2*u
        if v.len() == w.len() || v.len() + 1 == w.len() || v.len() == w.len() + 1 {
            let (a, b) = (v.iter().find(|x| x.cx().is_none()), w.iter().find(|x| x.cx().is_none()));
            if let (Some(a), Some(b)) = (a, b) {
                let k = cx(split(a).0) / cx(split(b).0);
                let r = e - &k * u;
                if r.cx().is_some() {
                    return k * t + r;
                }
            }
        }
    }
    e.map(&mut |k| swap(k, u, t))
}

// ---- products of polynomials, exponentials and waves ----

/// p(x)*exp(a x + b)*{sin, cos}(c x + d) by repeated integration by parts in closed form.
fn exp_poly(e: &S, x: &S) -> Option<S> {
    let mut p = vec![];
    let mut ex = n(0);
    let mut wave: Option<(bool, S)> = None;
    for t in e.factors() {
        if let Some(u) = t.arg("exp") {
            linear(u, x)?;
            ex = ex + u;
        } else if let Some(u) = t.arg("sin").or(t.arg("cos")) {
            linear(u, x)?;
            if wave.is_some() {
                return None;
            }
            wave = Some((t.arg("sin").is_some(), u.clone()));
        } else if let Sx::Pow(b, k) = &*t {
            if !depends(b, x) {
                linear(k, x)?;
                ex = ex + k * f("log", b);
            } else {
                p.push(t.clone());
            }
        } else {
            p.push(t);
        }
    }
    let c = coeffs_in(&mul(p), x)?;
    if c.len() > 40 {
        return None;
    }
    let p = poly::from_coeffs(&c, x);
    let a = calc::diff(&ex, x);
    let Some((sine, u)) = wave else {
        if a.is_zero() {
            return None;
        }
        // sum (-1)^k p^(k) / a^(k+1)
        let (mut d, mut o, mut k) = (p, vec![], 0);
        while !d.is_zero() {
            o.push(&d * n(if k % 2 == 0 { 1 } else { -1 }) / a.powi(k + 1));
            d = calc::diff(&d, x);
            k += 1;
        }
        let e0 = f("exp", &ex);
        return Some(e0 * light_sum(&add(o)));
    };
    // y = exp(ex)*(A cos u + B sin u): solve for the coefficients from the top degree down.
    let w = calc::diff(&u, x);
    let m = simplify::normal(&(a.powi(2) + w.powi(2)));
    if m.is_zero() {
        return None;
    }
    let deg = c.len();
    let (mut ca, mut cb) = (vec![n(0); deg + 1], vec![n(0); deg + 1]);
    for k in (0..deg).rev() {
        // a A + w B + A' = cos part, a B - w A + B' = sin part
        let next = n(k as i64 + 1);
        let r1 = if sine { n(0) } else { c[k].clone() } - &next * &ca[k + 1];
        let r2 = if sine { c[k].clone() } else { n(0) } - &next * &cb[k + 1];
        ca[k] = simplify::normal(&((&a * &r1 - &w * &r2) / &m));
        cb[k] = simplify::normal(&((&w * &r1 + &a * &r2) / &m));
    }
    let r = poly::from_coeffs(&ca, x) * f("cos", &u) + poly::from_coeffs(&cb, x) * f("sin", &u);
    Some(if ex.is_zero() { expand(&r) } else { f("exp", &ex) * light_sum(&expand(&r)) })
}
/// Bring the terms of a sum over a common numeric denominator: (x^2 + 2)/4.
fn light_sum(e: &S) -> S {
    let Sx::Add(v) = &**e else { return e.clone() };
    let mut l = Int::ONE;
    for t in v {
        match split(t).0 {
            Cx { re: Q(r), im } if im.is_zero() => l = &l * &r.d.divrem(&l.gcd(&r.d)).0,
            _ => return e.clone(),
        }
    }
    if l.is_one() {
        return e.clone();
    }
    let s = expand(&(e * rat(Rat::int(l.clone()))));
    mk(Sx::Mul(vec![rat(Rat::new(Int::ONE, l)), s]))
}
/// p(x)*exp(quadratic)
fn gauss(e: &S, x: &S) -> Option<S> {
    let (ex, p): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|t| t.arg("exp").is_some());
    if ex.is_empty() {
        return None;
    }
    let u = coeffs_in(&add(ex.iter().map(|t| t.arg("exp").unwrap().clone()).collect()), x)?;
    let p = coeffs_in(&mul(p), x)?;
    if u.len() != 3 || p.len() > 30 {
        return None;
    }
    let (a, b, c) = (&u[2], &u[1], &u[0]);
    // p = r' + r*(2 a x + b) + s
    let mut p: Vec<S> = p;
    let mut r = vec![n(0); p.len()];
    for k in (1..p.len()).rev() {
        r[k - 1] = simplify::normal(&(&p[k] / (n(2) * a)));
        p[k - 1] = simplify::normal(&(&p[k - 1] - b * &r[k - 1]));
        if k >= 2 {
            p[k - 2] = simplify::normal(&(&p[k - 2] - n(k as i64 - 1) * &r[k - 1]));
        }
    }
    let base = f("exp", &add(ex.iter().map(|t| t.arg("exp").unwrap().clone()).collect()));
    let main = poly::from_coeffs(&r, x) * &base;
    if p[0].is_zero() {
        return Some(main);
    }
    // exp(a x^2 + b x + c) = exp(c - b^2/(4a)) exp(a (x + b/(2a))^2)
    let shift = x + b / (n(2) * a);
    let k = f("exp", &simplify::normal(&(c - b.powi(2) / (n(4) * a))));
    let down = split(a).0.is_neg() || positive(&-a);
    let s = root_any(&if down { -a } else { a.clone() });
    let g = f(if down { "erf" } else { "erfi" }, &expand(&(&s * shift)));
    Some(main + &p[0] * k * sqrt(&pi()) * g / (n(2) * s))
}
/// Products of sines and cosines, with polynomials and exponentials.
fn waves(e: &S, x: &S, d: u32) -> Option<S> {
    let count: i64 = e.factors().iter().filter_map(|t| { let (b, k) = t.base_exp(); (b.arg("sin").or(b.arg("cos")).is_some()).then(|| k.int().filter(|k| *k > 0)).flatten() }).sum();
    if count < 2 {
        return None;
    }
    let s = simplify::trig_sum(e);
    if s == *e { None } else { go(&s, x, d - 1) }
}

// ---- roots ----

fn roots(e: &S, x: &S, d: u32) -> Option<S> {
    let mut found: Vec<(S, Rat)> = vec![];
    e.any(&mut |k| {
        if let Sx::Pow(b, m) = &**k {
            if let Some(m) = m.rat().filter(|m| !m.is_int()) {
                if depends(b, x) && !found.iter().any(|y| y.0 == *b && y.1.d == m.d) {
                    found.push((b.clone(), m.clone()));
                }
            }
        }
        false
    });
    let (b, _) = found.first()?.clone();
    let t = hidden(&format!("r{d}"));
    // One linear radicand: t = (a x + b)^(1/k)
    if let Some((a, c)) = linear(&b, x).filter(|_| found.iter().all(|y| y.0 == b)) {
        let k = found.iter().fold(Int::ONE, |l, y| &l * &y.1.d.divrem(&l.gcd(&y.1.d)).0).small()?;
        let xt = (t.powi(k) - c) / &a;
        let g = with_positive(t.as_var()?, || {
            let g = e.map(&mut |p| swap_root(p, &b, &t, k));
            put(&swap_root(&g, &b, &t, k), x, &xt)
        }) * t.powi(k - 1) * n(k) / a;
        let g = with_positive(t.as_var()?, || simplify::normal(&g));
        if g.any(&mut |p| matches!(&**p, Sx::Pow(_, m) if m.rat().is_some_and(|m| !m.is_int())) && depends(p, &t)) {
            return None;
        }
        return Some(put(&go(&g, &t, d - 1)?, &t, &pow(&b, &q(1, k))));
    }
    // One quadratic radicand: P(x)/sqrt(b) with a polynomial P
    let c = coeffs_in(&b, x).filter(|c| c.len() == 3 && found.len() == 1 && found[0].1.d == Int::S(2))?;
    let s = sqrt(&b);
    let p = simplify::normal(&expand(&(e * &s)));
    let p = coeffs_in(&p, x);
    let Some(p) = p else { return quadratic_trig(e, x, &c, d) };
    if p.len() > 20 {
        return None;
    }
    // = (r sqrt(b))' + l/sqrt(b), i.e. p = r' b + r b'/2 + l
    let m = p.len().max(2) - 1;
    let (mut p, mut r) = (p, vec![n(0); m]);
    p.resize(m + 2, n(0));
    for k in (0..m).rev() {
        // x^(k+1): r_k (k c2 + c2)
        r[k] = simplify::normal(&(&p[k + 1] / (n(k as i64 + 1) * &c[2])));
        let rk = r[k].clone();
        p[k + 1] = n(0);
        p[k] = simplify::normal(&(&p[k] - &rk * &c[1] * (n(k as i64) + q(1, 2))));
        if k > 0 {
            p[k - 1] = simplify::normal(&(&p[k - 1] - &rk * n(k as i64) * &c[0]));
        }
    }
    let base = arc(&c, x)?;
    Some(poly::from_coeffs(&r, x) * s + &p[0] * base)
}
fn swap_root(e: &S, b: &S, t: &S, k: i64) -> S {
    if let Sx::Pow(p, m) = &**e {
        if let Some(j) = m.rat().filter(|_| p == b).map(|m| m * &Rat::int(k)).filter(|j| j.is_int()) {
            return pow(t, &rat(j));
        }
    }
    e.map(&mut |y| swap_root(y, b, t, k))
}
/// Integral of 1/sqrt(c2 x^2 + c1 x + c0).
fn arc(c: &[S], x: &S) -> Option<S> {
    let lin = n(2) * &c[2] * x + &c[1];
    let dd = simplify::normal(&(c[1].powi(2) - n(4) * &c[2] * &c[0]));
    let neg = split(&c[2]).0.is_neg() || positive(&-&c[2]);
    if neg {
        return Some(-f("asin", &expand(&(lin / root_any(&dd)))) / root_any(&-&c[2]));
    }
    let s = root_any(&c[2]);
    if sign_of(&dd) == Some(-1) {
        return Some(f("asinh", &expand(&(lin / root_any(&-dd)))) / s);
    }
    let b = poly::from_coeffs(c, x);
    Some(f("log", &(expand(&(x + &c[1] / (n(2) * &c[2]))) + sqrt(&(b / &c[2])))) / s)
}
/// Rational functions of x and sqrt(c0 + c2 x^2) by x = tan, sin, or through 1/x.
fn quadratic_trig(e: &S, x: &S, c: &[S], d: u32) -> Option<S> {
    if !c[1].is_zero() {
        // Complete the square.
        let h = &c[1] / (n(2) * &c[2]);
        let t = hidden(&format!("s{d}"));
        let g = put(e, x, &(&t - &h));
        let g = g.map(&mut |p| if let Sx::Pow(b, m) = &**p { pow(&expand(b), m) } else { p.clone() });
        return Some(put(&go(&g, &t, d - 1)?, &t, &(x + h)));
    }
    // t = 1/x: dx/(x sqrt(b)) and relatives
    let t = hidden(&format!("s{d}"));
    let b = poly::from_coeffs(c, x);
    let (k0, k2) = (&c[0], &c[2]);
    // u = sqrt(b): x dx = u du/c2
    let g = simplify::normal(&(e / x));
    let u = expand(&((t.powi(2) - k0) / k2));
    let even = with_positive("_e", || put(&swap_root(&g, &b, &t, 2), x, &sqrt(&hidden("e"))));
    if !even.any(&mut |p| matches!(&**p, Sx::Pow(b, m) if *b == hidden("e") && m.int().is_none())) {
        let h = simplify::normal(&(put(&even, &hidden("e"), &u) * &t / k2));
        if let Some(r) = go(&h, &t, d - 1) {
            return Some(put(&r, &t, &sqrt(&b)));
        }
    }
    // u = x/sqrt(b): dx = c0 (1 - c2 u^2)^(-3/2) du, sqrt(b) = sqrt(c0/(1 - c2 u^2))
    let w = n(1) - k2 * t.powi(2);
    let r0 = root_any(k0);
    let z = hidden("z");
    let g = with_positive("_z", || {
        // z = (1 - c2 u^2)^(-1/2)
        let g = swap_root(e, &b, &(&r0 * &z), 2);
        put(&g, x, &(&t * &r0 * &z)) * &r0 * z.powi(3)
    });
    let g = simplify::normal(&g);
    let (a, bb) = poly::numden(&g);
    let (a, bb) = (coeffs_in(&a, &z)?, coeffs_in(&bb, &z)?);
    let even = |v: &[S], o: usize| v.iter().enumerate().all(|(k, c)| k % 2 == o || c.is_zero());
    let part = |v: &[S], o: usize| add(v.iter().enumerate().filter(|(k, _)| k % 2 == o).map(|(k, c)| c * w.powi(-((k - o) as i64 / 2))).collect());
    let o = (0..2).find(|o| even(&a, *o))?;
    let p = (0..2).find(|p| even(&bb, *p))?;
    if o != p {
        return None;
    }
    let h = simplify::normal(&(part(&a, o) / part(&bb, p)));
    Some(put(&go(&h, &t, d - 1)?, &t, &(x / sqrt(&b))))
}

// ---- by parts, and rational functions of functions ----

fn parts(e: &S, x: &S, d: u32) -> Option<S> {
    let v = e.factors();
    // Differentiate logarithms and inverse functions, integrate the rest.
    let hard = |t: &S| matches!(&*t.base_exp().0, Sx::Fun(g, _) if matches!(&**g, "log" | "atan" | "asin" | "acos" | "asinh" | "acosh" | "atanh" | "erf" | "erfc" | "ei" | "sinint" | "cosint" | "logint")) && t.base_exp().1.int().is_some_and(|k| k > 0);
    let pick: Vec<usize> = (0..v.len()).filter(|i| hard(&v[*i])).chain((0..v.len()).filter(|i| !hard(&v[*i]) && coeffs_in(&v[*i], x).is_some())).collect();
    for i in pick.into_iter().take(3) {
        let mut w = v.clone();
        let u = w.remove(i);
        let dv = mul(w);
        let Some(g) = (if dv.is_one() { Some(x.clone()) } else { go(&dv, x, d.min(4) - 1) }) else { continue };
        let g = if hard(&u) { g } else { expand_light(&g) };
        let r = &g * calc::diff(&u, x);
        let r = if hard(&u) { simplify::light(&r) } else { r };
        if r.size() > 4 * e.size() + 60 {
            continue;
        }
        if let Some(h) = go(&r, x, d - 1) {
            return Some(u * g - h);
        }
    }
    None
}
/// Rational functions of exp(a x), or of sin and cos of a common argument.
fn functions(e: &S, x: &S, d: u32) -> Option<S> {
    let t = hidden(&format!("f{d}"));
    let e2 = if e.any(&mut |k| matches!(&**k, Sx::Fun(g, _) if matches!(&**g, "sinh" | "cosh" | "tanh" | "coth"))) { simplify::rewrite(e, "exp") } else { e.clone() };
    let mut args: Vec<(bool, S)> = vec![];
    e2.any(&mut |k| {
        if let Sx::Fun(g, a) = &**k {
            if a.len() == 1 && depends(k, x) {
                args.push((&**g == "exp", a[0].clone()));
            }
        }
        false
    });
    let first = args.first()?.clone();
    let (a, b) = linear(&first.1, x)?;
    if args.iter().any(|k| k.0 != first.0) {
        return None;
    }
    // Common unit of all arguments
    let mut g = Rat::one();
    for (_, u) in &args {
        let r = (calc::diff(u, x) / &a).rat()?.clone();
        g = Rat::new(g.n.gcd(&r.n), &g.d * &r.d.divrem(&g.d.gcd(&r.d)).0);
    }
    if first.0 {
        let k = &a * rat(g);
        let ex = f("exp", &(&k * x));
        let split_exp = simplify::expand_fun(&e2);
        let h = swap(&split_exp, &ex, &t);
        if depends(&h, x) {
            return None;
        }
        return Some(put(&go(&simplify::normal(&(h / (&t * &k))), &t, d - 1)?, &t, &ex));
    }
    if !b.is_zero() {
        // Move the origin.
        let y = hidden(&format!("y{d}"));
        let s = &b / &a;
        let h = put(&e2, x, &(&y - &s)).map(&mut |p| p.map(&mut expand));
        if linear(&first.1, x)?.1 == b && h.any(&mut |p| depends(p, x)) {
            return None;
        }
        return Some(put(&go(&h, &y, d - 1)?, &y, &(x + s)));
    }
    let u = &a * rat(g) * x;
    let h = simplify::normal(&to_basic(&simplify::expand_fun(&e2)));
    let (sn, cs) = (f("sin", &u), f("cos", &u));
    let du = calc::diff(&u, x);
    // tan, if only even powers occur; else the half angle.
    let c2 = n(1) / (t.powi(2) + n(1));
    let as_tan = simplify::normal(&subs(&h, &[(sn.clone(), &t * &cs)]));
    if let Some((a, b)) = Some(poly::numden(&as_tan)) {
        if let (Some(a), Some(b)) = (coeffs_in(&a, &cs), coeffs_in(&b, &cs)) {
            let ev = |v: &[S], o: usize| v.iter().enumerate().all(|(k, c)| k % 2 == o || c.is_zero());
            if let Some(o) = (0..2).find(|o| ev(&a, *o) && ev(&b, *o)) {
                let p = |v: &[S]| add(v.iter().enumerate().filter(|(k, _)| k % 2 == o).map(|(k, c)| c * c2.powi((k - o) as i64 / 2)).collect());
                let g = simplify::normal(&(p(&a) / p(&b) * &c2 / &du));
                if !depends(&g, x) {
                    return Some(put(&go(&g, &t, d - 1)?, &t, &f("tan", &u)));
                }
            }
        }
    }
    let m = [(sn, n(2) * &t * &c2), (cs, (n(1) - t.powi(2)) * &c2)];
    let g = simplify::normal(&(subs(&h, &m) * n(2) * &c2 / du));
    if depends(&g, x) {
        return None;
    }
    Some(put(&go(&g, &t, d - 1)?, &t, &f("tan", &(u * q(1, 2)))))
}
fn to_basic(e: &S) -> S {
    let e = e.map(&mut to_basic);
    if let Some(u) = e.arg("tan") {
        return f("sin", u) / f("cos", u);
    }
    if let Some(u) = e.arg("cot") {
        return f("cos", u) / f("sin", u);
    }
    e
}

// ---- definite integrals ----

pub fn definite(e: &S, x: &S, a: &S, b: &S) -> Option<S> {
    if a == b || e.is_zero() {
        return Some(n(0));
    }
    // Pieces, jumps and absolute values: split the range.
    let cuts = breaks(e, x, a, b);
    if !cuts.is_empty() {
        let mut p = vec![a.clone()];
        p.extend(cuts);
        p.push(b.clone());
        return p.windows(2).map(|w| {
            let mid = middle(&w[0], &w[1])?;
            definite(&resolve(e, x, &mid), x, &w[0], &w[1])
        }).collect::<Option<Vec<_>>>().map(add);
    }
    if let Some(r) = known(e, x, a, b) {
        return Some(r);
    }
    let free = has_var(&subs(e, &[(x.clone(), n(1))])) || has_var(a) || has_var(b);
    let check = |r: &S| -> bool {
        if free {
            return true;
        }
        // Slowly converging integrals over an infinite range cannot be checked this way.
        let Some(v) = eval::quad(e, x, a, b) else { return a.as_inf().or(b.as_inf()).is_some() || r.as_inf().is_some() };
        match eval::number(r, 20) {
            Some(c) => { let c = c.c64(); (c.0 - v.0).hypot(c.1 - v.1) < 1e-6 * (1.0 + v.0.hypot(v.1)) }
            None => false,
        }
    };
    let g = integrate(e, x)?;
    // An even power at an inner pole would be missed by the end points.
    if !free && pole_inside(e, x, a, b) {
        return match limit::limit(&(value(&g, x, b, limit::Side::Left)? - value(&g, x, a, limit::Side::Right)?), x, a, limit::Side::Both) {
            _ if eval::quad(e, x, a, b).is_none() => one_signed(e, x, a, b),
            _ => None,
        };
    }
    let r = value(&g, x, b, limit::Side::Left)? - value(&g, x, a, limit::Side::Right)?;
    if r.is_nan() {
        return None;
    }
    let r = simplify::light(&r);
    let r = if r.size() > 12 { simplify::simplify(&r) } else { r };
    if check(&r) {
        return Some(r);
    }
    // The antiderivative jumps inside, as after a half-angle substitution: move by whole periods.
    let tans: Vec<S> = { let mut v = vec![]; g.any(&mut |k| { if let Some(u) = k.arg("tan") { v.push(u.clone()) } false }); v };
    let u = tans.first()?;
    let (k, c) = linear(u, x)?;
    let (k, c) = (k.rat()?.clone(), pi_mult(&c)?);
    let (pa, pb) = (pi_mult(a)?, pi_mult(b)?);
    // Poles at (1/2 + m - c)/k in units of pi
    let mut p = vec![a.clone()];
    let at = |m: i64| &(&(&Rat::of(1, 2) + &Rat::int(m)) - &c) / &k;
    (-50..50).map(at).filter(|t| *t > pa && *t < pb).for_each(|t| p.push(rat(t) * pi()));
    p.push(b.clone());
    p.sort_by(|a, b| pi_mult(a).cmp(&pi_mult(b)));
    let r = add(p.windows(2).map(|w| Some(value(&g, x, &w[1], limit::Side::Left)? - value(&g, x, &w[0], limit::Side::Right)?)).collect::<Option<Vec<_>>>()?);
    let r = simplify::light(&r);
    (!r.is_nan() && check(&r)).then_some(r)
}
fn value(g: &S, x: &S, a: &S, s: limit::Side) -> Option<S> {
    if a.as_inf().is_none() {
        let v = put(g, x, a);
        let jumps = g.any(&mut |k| k.arg("tan").is_some() || k.arg("cot").is_some() || matches!(&**k, Sx::Fun(g, _) if &**g == "piecewise"));
        if !jumps && !v.any(&mut |k| k.is_nan() || matches!(**k, Sx::Const(K::Inf))) {
            return Some(v);
        }
    }
    limit::limit(g, x, a, if a.as_inf().is_some() { limit::Side::Both } else { s })
}
/// Points inside (a, b) where a piece of e changes its formula.
fn breaks(e: &S, x: &S, a: &S, b: &S) -> Vec<S> {
    let mut o: Vec<S> = vec![];
    let mut take = |u: &S| {
        if let Some(v) = solve::roots_of(u, x) {
            for r in v {
                if inside(&r, a, b) && !o.contains(&r) {
                    o.push(r);
                }
            }
        }
    };
    e.any(&mut |k| {
        if let Sx::Fun(g, v) = &**k {
            if depends(k, x) {
                match &**g {
                    "abs" | "sign" | "heaviside" => take(&v[0]),
                    "piecewise" => for c in v.iter().step_by(2) {
                        c.any(&mut |r| { if let Sx::Rel(_, p, q) = &**r { take(&(p - q)) } false });
                    },
                    _ => {}
                }
            }
        }
        false
    });
    o.sort_by(|p, r| if decide(&rel(Rl::Lt, p, r)) == Some(true) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater });
    o
}
fn middle(a: &S, b: &S) -> Option<S> {
    Some(match (a.as_inf(), b.as_inf()) {
        (None, None) => (a + b) * q(1, 2),
        (Some(_), None) => b - n(1),
        (None, Some(_)) => a + n(1),
        _ => n(0),
    })
}
/// The formula valid around the point m.
fn resolve(e: &S, x: &S, m: &S) -> S {
    let e = e.map(&mut |k| resolve(k, x, m));
    let Sx::Fun(g, a) = &*e else { return e };
    let at = |u: &S| sign_of(&put(u, x, m));
    match &**g {
        "abs" => match at(&a[0]) { Some(s) if s != 0 => &a[0] * n(s as i64), _ => e.clone() },
        "sign" => match at(&a[0]) { Some(s) if s != 0 => n(s as i64), _ => e.clone() },
        "heaviside" => match at(&a[0]) { Some(s) if s != 0 => n((s > 0) as i64), _ => e.clone() },
        "piecewise" => {
            for c in a.chunks(2) {
                if c.len() == 1 {
                    return c[0].clone();
                }
                match decide(&put(&c[0], x, m)) {
                    Some(true) => return c[1].clone(),
                    Some(false) => {}
                    None => return e.clone(),
                }
            }
            nan()
        }
        _ => e.clone(),
    }
}
fn inside(r: &S, a: &S, b: &S) -> bool {
    (is_real(r) || eval::number(r, 20).is_some_and(|c| c.is_real())) && decide(&rel(Rl::Lt, a, r)) == Some(true) && decide(&rel(Rl::Lt, r, b)) == Some(true)
}
fn pole_inside(e: &S, x: &S, a: &S, b: &S) -> bool {
    let (_, d) = poly::numden(&simplify::rewrite(e, "sincos"));
    depends(&d, x) && solve::roots_of(&d, x).is_some_and(|v| v.iter().any(|r| inside(r, a, b)))
}
/// A divergent integral is infinite if the integrand keeps its sign.
fn one_signed(e: &S, x: &S, a: &S, b: &S) -> Option<S> {
    let (lo, hi) = (eval::number(a, 20)?.c64().0, eval::number(b, 20)?.c64().0);
    let mut s = 0.0;
    for k in 1..200 {
        let v = eval::fast(e, x, (lo + (hi - lo) * (k as f64 + 0.123) / 200.0, 0.0))?.0;
        if v * s < 0.0 {
            return None;
        }
        if v != 0.0 {
            s = v;
        }
    }
    Some(if s > 0.0 { inf() } else { -inf() })
}
/// Definite integrals whose antiderivative does not help.
fn known(e: &S, x: &S, a: &S, b: &S) -> Option<S> {
    let v = e.factors();
    // dirac(k*x + c)*g(x)
    if let Some(i) = v.iter().position(|t| t.arg("dirac").is_some()) {
        let (k, c) = linear(v[i].arg("dirac")?, x)?;
        let r = -&c / &k;
        let mut w = v.clone();
        w.remove(i);
        let inside = [decide(&rel(Rl::Lt, a, &r)), decide(&rel(Rl::Lt, &r, b))];
        if inside.contains(&Some(false)) && !(r == *a || r == *b) {
            return Some(n(0));
        }
        return (inside == [Some(true); 2] || a.as_inf().is_some() && b.as_inf().is_some()).then(|| put(&mul(w), x, &r) / f("abs", &k));
    }
    // x^s*exp(-k x) over (0, inf)
    if a.is_zero() && b.as_inf() == Some(1) {
        let (mut s, mut k, mut c) = (n(0), None, n(1));
        for t in &v {
            let (p, m) = t.base_exp();
            if !depends(t, x) {
                c = c * t;
            } else if p == *x && !depends(&m, x) {
                s = s + m;
            } else if let Some(u) = t.arg("exp") {
                let (g, h) = linear(u, x)?;
                k = Some(-g);
                c = c * f("exp", &h);
            } else {
                return None;
            }
        }
        let k = k?;
        if positive(&k) && s.int().is_none() && positive(&(&s + n(1))) {
            return Some(c * f("gamma", &(&s + n(1))) / pow(&k, &(s + n(1))));
        }
    }
    None
}
