//! Laplace, Fourier and z transforms, sums and products.
use super::calc::{diff, diff_n};
use super::poly::{coeffs_in, expand};
use super::*;

fn put(e: &S, x: &S, v: &S) -> S {
    subs(e, &[(x.clone(), v.clone())])
}
/// (a, b) with u = a*t + b
fn line(u: &S, t: &S) -> Option<(S, S)> {
    let c = coeffs_in(u, t)?;
    match &c[..] {
        [b, a] => Some((a.clone(), b.clone())),
        [b] => Some((n(0), b.clone())),
        _ => None,
    }
}
/// Remove factor i.
fn without(v: &[S], i: usize) -> S {
    mul(v.iter().enumerate().filter(|x| x.0 != i).map(|x| x.1.clone()).collect())
}

pub fn laplace(e: &S, t: &S, s: &S) -> S {
    let r = lap(&expand(e), t, s, 8).map(|r| { let l = simplify::light(&r); if l.size() + 3 < r.size() { l } else { r } });
    r.unwrap_or_else(|| raw("laplace", vec![e.clone(), t.clone(), s.clone()]))
}
fn lap(e: &S, t: &S, s: &S, d: u32) -> Option<S> {
    if d == 0 || late() {
        return None;
    }
    if let Sx::Add(v) = &**e {
        return Some(add(v.iter().map(|x| lap(x, t, s, d).unwrap_or_else(|| raw("laplace", vec![x.clone(), t.clone(), s.clone()]))).collect()));
    }
    let (c, v): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|x| !depends(x, t));
    if v.is_empty() {
        return Some(e / s);
    }
    if !c.is_empty() {
        return Some(mul(c) * lap(&mul(v), t, s, d)?);
    }
    // Derivatives of an unknown function
    if let [x] = &v[..] {
        if let Sx::Fun(g, a) = &**x {
            if &**g == "diff" && a[1..].iter().all(|x| x == t) {
                let (y, k) = (&a[0], a.len() - 1);
                let at0 = |j: usize| if j == 0 { put(y, t, &n(0)) } else { put(&diff_n(y, t, j), t, &n(0)) };
                return Some(s.powi(k as i64) * laplace(y, t, s) - add((0..k).map(|j| s.powi((k - 1 - j) as i64) * at0(j)).collect()));
            }
        }
    }
    for (i, x) in v.iter().enumerate() {
        let rest = without(&v, i);
        if let Some((a, b)) = x.arg("exp").and_then(|u| line(u, t)) {
            let z = hidden("s");
            return Some(f("exp", &b) * put(&lap(&rest, t, &z, d - 1)?, &z, &(s - a)));
        }
        if let Some((a, b)) = x.arg("dirac").and_then(|u| line(u, t)) {
            let p = -b / &a;
            return match sign_of(&p) {
                Some(-1) => Some(n(0)),
                _ => Some(put(&rest, t, &p) * f("exp", &(-&p * s)) / f("abs", &a)),
            };
        }
        if let Some((a, b)) = x.arg("heaviside").and_then(|u| line(u, t)) {
            if !positive(&a) {
                return None;
            }
            let p = -b / a;
            return if nonneg(&-&p) { lap(&rest, t, s, d - 1) } else { Some(f("exp", &(-&p * s)) * lap(&expand(&simplify::expand_fun(&put(&rest, t, &(t + &p)))), t, s, d - 1)?) };
        }
    }
    for (i, x) in v.iter().enumerate() {
        let (b, k) = x.base_exp();
        if b != *t {
            continue;
        }
        let rest = without(&v, i);
        if rest.is_one() {
            let k1 = &k + n(1);
            return if k.rat().is_some_and(|k| *k <= Rat::int(-1)) { None } else { Some(f("gamma", &k1) / pow(s, &k1)) };
        }
        if let Some(k) = k.int().filter(|k| (1..20).contains(k)) {
            let z = lap(&rest, t, s, d - 1)?;
            return Some(simplify::light(&(diff_n(&z, s, k as usize) * n(if k % 2 == 0 { 1 } else { -1 }))));
        }
        if k.int() == Some(-1) {
            if let Some((a, b)) = rest.arg("sin").and_then(|u| line(u, t)) {
                return b.is_zero().then(|| f("atan", &(a / s)));
            }
        }
        return None;
    }
    let [x] = &v[..] else {
        let w = simplify::trig_sum(e);
        return if w == *e { None } else { lap(&w, t, s, d - 1) };
    };
    if let (b, Some(_)) = (x.base_exp().0, x.base_exp().1.int().filter(|k| *k > 1)) {
        if b.arg("sin").is_some() || b.arg("cos").is_some() {
            return lap(&simplify::trig_sum(e), t, s, d - 1);
        }
        if b.arg("sinh").is_some() || b.arg("cosh").is_some() {
            return lap(&expand(&simplify::rewrite(e, "exp")), t, s, d - 1);
        }
    }
    let Sx::Fun(g, u) = &**x else { return None };
    let (a, b) = line(u.first()?, t)?;
    let q2 = |p: S| s.powi(2) + p;
    Some(match &**g {
        "sin" => (f("cos", &b) * &a + f("sin", &b) * s) / q2(a.powi(2)),
        "cos" => (f("cos", &b) * s - f("sin", &b) * &a) / q2(a.powi(2)),
        "sinh" if b.is_zero() => a.clone() / q2(-a.powi(2)),
        "cosh" if b.is_zero() => s / q2(-a.powi(2)),
        "log" if b.is_zero() => -(f("log", &(s / a)) + mk(Sx::Const(K::Euler))) / s,
        "erf" if b.is_zero() && positive(&a) => f("exp", &(s.powi(2) / (n(4) * a.powi(2)))) * f("erfc", &(s / (n(2) * a))) / s,
        "abs" if b.is_zero() => f("abs", &a) / s.powi(2),
        _ => return None,
    })
}

pub fn ilaplace(e: &S, s: &S, t: &S) -> S {
    ilap(e, s, t).unwrap_or_else(|| raw("ilaplace", vec![e.clone(), s.clone(), t.clone()]))
}
fn ilap(e: &S, s: &S, t: &S) -> Option<S> {
    // Terms with a delay exp(-a*s) and unknown transforms have to be taken one by one.
    let special = e.any(&mut |k| matches!(&**k, Sx::Fun(..)) && depends(k, s) || matches!(&**k, Sx::Fun(g, _) if &**g == "laplace") || matches!(&**k, Sx::Pow(_, m) if m.int().is_none() && depends(k, s)));
    if special {
        let x = expand(e);
        if let Sx::Add(v) = &*x {
            // Keep the rational terms together.
            let (r, o): (Vec<S>, Vec<S>) = v.iter().cloned().partition(|t| !t.any(&mut |k| matches!(&**k, Sx::Fun(..))));
            let mut p: Vec<S> = o.iter().map(|x| ilaplace(x, s, t)).collect();
            if !r.is_empty() {
                p.push(ilaplace(&add(r), s, t));
            }
            return Some(add(p));
        }
        let v = x.factors();
        for (i, k) in v.iter().enumerate() {
            let rest = without(&v, i);
            if let Sx::Fun(g, a) = &**k {
                if &**g == "laplace" && !depends(&rest, s) && a[2] == *s {
                    return Some(rest * put(&a[0], &a[1], t));
                }
                if let Some((a, b)) = k.arg("exp").and_then(|u| line(u, s)) {
                    let p = -a;
                    if !nonneg(&p) && sign_of(&p) != Some(1) && split(&p).0.is_neg() {
                        return None;
                    }
                    let u = t - &p;
                    if !depends(&rest, s) {
                        return Some(f("exp", &b) * rest * f("dirac", &u));
                    }
                    return Some(f("exp", &b) * f("heaviside", &u) * put(&ilap(&rest, s, t)?, t, &u));
                }
                if let Some(u) = k.arg("atan") {
                    let c = simplify::normal(&(u * s));
                    return (!depends(&c, s) && !depends(&rest, s)).then(|| rest * f("sin", &(c * t)) / t);
                }
            }
            if let Sx::Pow(b, m) = &**k {
                if m.int().is_none() && !depends(m, s) && !depends(&rest, s) {
                    let (a, c) = line(b, s)?;
                    let m = -m;
                    return Some(rest * t.clone().pow_s(&(&m - n(1))) * f("exp", &(-&c / &a * t)) * pow(&a, &-&m) / f("gamma", &m));
                }
            }
        }
        return None;
    }
    if !depends(e, s) {
        return Some(e * f("dirac", t));
    }
    let (w, v) = int::partial(e, s, true)?;
    let mut o: Vec<S> = coeffs_in(&w, s)?.iter().enumerate().map(|(k, c)| c * if k == 0 { f("dirac", t) } else { raw("dirac", vec![n(k as i64), t.clone()]) }).collect();
    for (a, b, k) in v {
        let (a, b) = (coeffs_in(&a, s)?, coeffs_in(&b, s)?);
        let k = k as i64;
        match b.len() {
            2 => {
                let r = simplify::light(&(-&b[0] / &b[1]));
                o.push(&a[0] / b[1].powi(k) * t.powi(k - 1) * f("exp", &(r * t)) / f("factorial", &n(k - 1)));
            }
            3 => {
                let al = -&b[1] / (n(2) * &b[2]);
                let w2 = simplify::normal(&(&b[0] / &b[2] - al.powi(2)));
                let a1 = a.get(1).cloned().unwrap_or_else(|| n(0));
                let c0 = &a[0] + &a1 * &al;
                let neg = sign_of(&w2) == Some(-1) || sign_of(&w2).is_none() && split(&w2).0.is_neg();
                let w = int::root_any(&if neg { -&w2 } else { w2.clone() });
                let wt = &w * t;
                let (sn, cs) = if neg { ("sinh", "cosh") } else { ("sin", "cos") };
                let (sn, cs) = (f(sn, &wt), f(cs, &wt));
                // g, h: transforms back of 1/q^k and s/q^k for q = s^2 + w^2
                let (mut g, mut h) = (sn / &w, cs);
                for j in 2..=k {
                    let g1 = (n(2 * j - 3) * &g - t * h) / (n(2 * (j - 1)) * &w2);
                    h = t * g * q(1, 2 * (j - 1));
                    g = expand(&g1);
                }
                let r = &a1 * h + c0 * g;
                o.push(expand(&(r / b[2].powi(k))) * f("exp", &(al * t)));
            }
            _ => return None,
        }
    }
    Some(add(o))
}
impl S {
    fn pow_s(self, e: &S) -> S {
        pow(&self, e)
    }
}

/// Integral of f(x)*exp(-i*w*x) over the real line.
pub fn fourier(e: &S, x: &S, w: &S) -> S {
    four(&expand(e), x, w, 6).unwrap_or_else(|| raw("fourier", vec![e.clone(), x.clone(), w.clone()]))
}
pub fn ifourier(e: &S, w: &S, x: &S) -> S {
    match four(&expand(e), w, x, 6) {
        Some(r) => simplify::light(&(put(&r, x, &-x) / (n(2) * pi()))),
        None => raw("ifourier", vec![e.clone(), w.clone(), x.clone()]),
    }
}
fn four(e: &S, x: &S, w: &S, d: u32) -> Option<S> {
    if d == 0 {
        return None;
    }
    if let Sx::Add(v) = &**e {
        return v.iter().map(|t| four(t, x, w, d)).collect::<Option<Vec<_>>>().map(add);
    }
    let (c, v): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|t| !depends(t, x));
    if v.is_empty() {
        return Some(e * n(2) * pi() * f("dirac", w));
    }
    if !c.is_empty() {
        return Some(mul(c) * four(&mul(v), x, w, d)?);
    }
    if let [t] = &v[..] {
        if let Sx::Fun(g, a) = &**t {
            if &**g == "diff" && a[1..].iter().all(|y| y == x) {
                return Some((im() * w).powi(a.len() as i64 - 1) * fourier(&a[0], x, w));
            }
        }
    }
    let i = im();
    let shift = |g: &S, by: &S| put(g, w, by);
    for (k, t) in v.iter().enumerate() {
        let rest = without(&v, k);
        if let Some((a, b)) = t.arg("dirac").and_then(|u| line(u, x)) {
            let p = -b / &a;
            return Some(put(&rest, x, &p) * f("exp", &(-&i * w * &p)) / f("abs", &a));
        }
        // Modulation
        if let Some((a, b)) = t.arg("exp").and_then(|u| line(u, x)) {
            let c = split(&a).0;
            if c.re.is_zero() {
                return Some(f("exp", &b) * shift(&four(&rest, x, w, d - 1)?, &(w + &i * a)));
            }
        }
        if let Some((a, b)) = t.arg("cos").or(t.arg("sin")).and_then(|u| line(u, x)) {
            let g = four(&rest, x, w, d - 1)?;
            let (p, m) = (f("exp", &(&i * &b)) * shift(&g, &(w - &a)), f("exp", &(-&i * &b)) * shift(&g, &(w + &a)));
            return Some(if t.arg("cos").is_some() { (p + m) * q(1, 2) } else { (m - p) * &i * q(1, 2) });
        }
        let (b, m) = t.base_exp();
        if b == *x && !rest.is_one() {
            if let Some(m) = m.int().filter(|m| (1..10).contains(m)) {
                return Some(simplify::light(&(i.powi(m) * diff_n(&four(&rest, x, w, d - 1)?, w, m as usize))));
            }
        }
    }
    // exp(-a x) heaviside(x), exp(-a |x|), exp(-a x^2 + b x)
    let mut h = false;
    let mut ex = n(0);
    let mut other = vec![];
    for t in &v {
        if let Some((a, b)) = t.arg("heaviside").and_then(|u| line(u, x)) {
            if !b.is_zero() || !positive(&a) || h {
                return None;
            }
            h = true;
        } else if let Some(u) = t.arg("exp") {
            ex = ex + u;
        } else {
            other.push(t.clone());
        }
    }
    let decays = |a: &S| positive(a) || sign_of(a).is_none() && !split(a).0.is_neg();
    if other.is_empty() {
        if h {
            if ex.is_zero() {
                return Some(pi() * f("dirac", w) - i / w);
            }
            let (a, b) = line(&ex, x)?;
            return decays(&-&a).then(|| f("exp", &b) / (i * w - a));
        }
        let ax = f("abs", x);
        let y = hidden("a");
        let u = subs(&ex, &[(ax, y.clone())]);
        if depends(&u, &y) && !depends(&u, x) {
            let (a, b) = line(&u, &y)?;
            return decays(&-&a).then(|| f("exp", &b) * n(-2) * &a / (w.powi(2) + a.powi(2)));
        }
        let c = coeffs_in(&ex, x)?;
        if c.len() == 3 && decays(&-&c[2]) {
            let a = -&c[2];
            return Some(sqrt(&(pi() / &a)) * f("exp", &expand(&(&c[0] + (&c[1] - i * w).powi(2) / (n(4) * a)))));
        }
        return None;
    }
    if !h && ex.is_zero() {
        // x^m, 1/x, sign, heaviside-free rational functions
        let [t] = &other[..] else { return None };
        if let Some(m) = (t == x).then_some(1).or_else(|| { let (b, m) = t.base_exp(); m.int().filter(|m| b == *x && *m > 0) }) {
            return Some(i.powi(m) * n(2) * pi() * raw("dirac", vec![n(m), w.clone()]));
        }
        if t.arg("sign").is_some_and(|u| u == x) {
            return Some(n(-2) * i / w);
        }
        let (b, m) = t.base_exp();
        if b == *x && m.int() == Some(-1) {
            return Some(-i * pi() * (n(2) * f("heaviside", w) - n(1)));
        }
        if m.int() == Some(-1) {
            let c = coeffs_in(&b, x).filter(|c| c.len() == 3)?;
            let s = simplify::normal(&(&c[1] / (n(2) * &c[2])));
            let a2 = simplify::normal(&(&c[0] / &c[2] - s.powi(2)));
            if sign_of(&a2) == Some(-1) {
                return None;
            }
            let a = int::root_any(&a2);
            return Some(pi() / (&a * &c[2]) * f("exp", &(-&a * f("abs", w))) * f("exp", &(i * w * s)));
        }
    }
    None
}

pub fn ztrans(e: &S, k: &S, z: &S) -> S {
    zt(&expand(e), k, z, 8).unwrap_or_else(|| raw("ztrans", vec![e.clone(), k.clone(), z.clone()]))
}
fn zt(e: &S, k: &S, z: &S, d: u32) -> Option<S> {
    if d == 0 {
        return None;
    }
    if let Sx::Add(v) = &**e {
        return v.iter().map(|t| zt(t, k, z, d)).collect::<Option<Vec<_>>>().map(add);
    }
    let (c, v): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|t| !depends(t, k));
    if v.is_empty() {
        return Some(e * z / (z - n(1)));
    }
    if !c.is_empty() {
        return Some(mul(c) * zt(&mul(v), k, z, d)?);
    }
    for (i, t) in v.iter().enumerate() {
        let rest = without(&v, i);
        let (b, m) = t.base_exp();
        // a^(p k + r) g(k): z -> z/a^p
        let pw = if !depends(&b, k) { line(&m, k).map(|(p, r)| (pow(&b, &p), pow(&b, &r))) } else { t.arg("exp").and_then(|u| line(u, k)).map(|(p, r)| (f("exp", &p), f("exp", &r))) };
        if let Some((a, c)) = pw {
            let y = hidden("z");
            return Some(c * simplify::light(&put(&zt(&rest, k, &y, d - 1)?, &y, &(z / a))));
        }
        if b == *k {
            let m = m.int().filter(|m| (1..12).contains(m))?;
            let g = zt(&rest, k, z, d - 1)?;
            return Some((0..m).fold(g, |g, _| simplify::factored(&(-z * diff(&g, z)), false)));
        }
    }
    let [t] = &v[..] else { return None };
    match &**t {
        Sx::Fun(g, a) if matches!(&**g, "sin" | "cos") => {
            let (w, b) = line(&a[0], k)?;
            if !b.is_zero() {
                return zt(&expand(&simplify::expand_fun(t)), k, z, d - 1);
            }
            let den = z.powi(2) - n(2) * f("cos", &w) * z + n(1);
            Some(if &**g == "sin" { z * f("sin", &w) / den } else { z * (z - f("cos", &w)) / den })
        }
        Sx::Fun(g, a) if &**g == "kroneckerDelta" => {
            let (p, b) = line(&a[0], k)?;
            let at = (a.get(1).cloned().unwrap_or_else(|| n(0)) - b) / p;
            at.int().map(|m| if m < 0 { n(0) } else { z.powi(-m) })
        }
        Sx::Fun(g, a) if &**g == "factorial" => (a[0] == *k).then(|| raw("ztrans", vec![e.clone(), k.clone(), z.clone()])),
        Sx::Pow(b, m) if m.int() == Some(-1) => (b.arg("factorial") == Some(k)).then(|| f("exp", &(n(1) / z))),
        _ => None,
    }
}
pub fn iztrans(e: &S, z: &S, k: &S) -> S {
    let go = || {
        let (w, v) = int::partial(&(e / z), z, false)?;
        let mut o = vec![];
        if !w.is_zero() {
            return None;
        }
        for (a, b, m) in v {
            let (a, b) = (coeffs_in(&a, z)?, coeffs_in(&b, z)?);
            if b.len() == 2 {
                let r = simplify::light(&(-&b[0] / &b[1]));
                let c = &a[0] / b[1].powi(m as i64);
                if r.is_zero() {
                    o.push(c * raw("kroneckerDelta", if m == 1 { vec![k.clone(), n(0)] } else { vec![k - n(m as i64 - 1), n(0)] }));
                } else {
                    let j = m as i64 - 1;
                    o.push(c * fun("nchoosek", vec![k.clone(), n(j)]) * pow(&r, &(k - n(j))));
                }
            } else if b.len() == 3 && m == 1 {
                // r^k (A cos(k t) + B sin(k t))
                let (p, rr) = (-&b[1] / (n(2) * &b[2]), &b[0] / &b[2]);
                let r = int::root_any(&rr);
                let th = f("acos", &simplify::light(&(&p / &r)));
                let sn = sqrt(&simplify::light(&(&rr - p.powi(2))));
                let a1 = a.get(1).cloned().unwrap_or_else(|| n(0));
                let u = &th * k;
                o.push(pow(&r, k) * (&a1 * f("cos", &u) + (&a[0] + &a1 * &p) / sn * f("sin", &u)) / &b[2]);
            } else {
                return None;
            }
        }
        Some(expand(&add(o)))
    };
    go().unwrap_or_else(|| raw("iztrans", vec![e.clone(), z.clone(), k.clone()]))
}

// ---- sums ----

/// P with P(k + 1) - P(k) = e(k).
pub fn antidifference(e: &S, k: &S) -> Option<S> {
    // p(k)*r^k
    let (mut r, mut p) = (n(1), vec![]);
    for t in e.factors() {
        let (b, m) = t.base_exp();
        if !depends(&b, k) && depends(&m, k) {
            let (a, c) = line(&m, k)?;
            r = r * pow(&b, &a);
            p.push(pow(&b, &c));
        } else if let Some(u) = t.arg("exp").filter(|u| depends(u, k)) {
            let (a, c) = line(u, k)?;
            r = r * f("exp", &a);
            p.push(f("exp", &c));
        } else {
            p.push(t);
        }
    }
    let c = coeffs_in(&mul(p), k)?;
    if c.len() > 60 {
        return None;
    }
    let deg = c.len() - 1;
    let choose = |a: usize, b: usize| fun("nchoosek", vec![n(a as i64), n(b as i64)]);
    if r.is_one() {
        // Highest coefficient first: (k+1)^(j+1) - k^(j+1) = (j+1) k^j + ...
        let mut c = c;
        let mut o = vec![n(0); deg + 2];
        for j in (0..=deg).rev() {
            let a = &c[j] * q(1, j as i64 + 1);
            for (i, ci) in c.iter_mut().enumerate().take(j + 1) {
                *ci = &*ci - &a * choose(j + 1, i);
            }
            o[j + 1] = a;
        }
        return Some(poly::from_coeffs(&o, k));
    }
    // Q(k+1) r - Q(k) = p(k)
    let mut o = vec![n(0); deg + 1];
    for j in (0..=deg).rev() {
        let up = add((j + 1..=deg).map(|i| &o[i] * choose(i, j)).collect());
        o[j] = simplify::normal(&((&c[j] - &r * up) / (&r - n(1))));
    }
    Some(poly::from_coeffs(&o, k) * pow(&r, k))
}
pub fn sum(e: &S, k: &S, a: &S, b: &S) -> S {
    let keep = || raw("symsum", vec![e.clone(), k.clone(), a.clone(), b.clone()]);
    if e.is_zero() {
        return n(0);
    }
    if let (Some(p), Some(r)) = (a.int(), b.int()) {
        if r < p {
            return n(0);
        }
        if r - p < 3000 {
            let mut o = vec![];
            for i in p..=r {
                if late() {
                    return keep();
                }
                o.push(put(e, k, &n(i)));
            }
            let s = add(o);
            return if s.size() < 200 { simplify::light(&s) } else { s };
        }
    }
    let x = expand(e);
    if let Some(s) = b.as_inf() {
        return if s < 0 || a.as_inf().is_some() { keep() } else { infinite(&x, k, a).unwrap_or_else(keep) };
    }
    let closed = x.terms().iter().map(|t| antidifference(t, k)).collect::<Option<Vec<_>>>().map(add);
    match closed {
        Some(g) => {
            let r = put(&g, k, &(b + n(1))) - put(&g, k, a);
            let s = simplify::factored(&r, false);
            if s.size() < r.size() { s } else { r }
        }
        None => match telescope(&x, k) {
            Some(g) => simplify::light(&(put(&g, k, &(b + n(1))) - put(&g, k, a))),
            None => keep(),
        },
    }
}
/// Rational terms A/(k + s) whose numerators add up to zero.
fn telescope(e: &S, k: &S) -> Option<S> {
    let (w, v) = int::partial(e, k, false)?;
    let mut by: Vec<(S, i64, S)> = vec![];
    for (a, b, m) in v {
        let (c, d) = line(&b, k)?;
        if m != 1 {
            return None;
        }
        let s = simplify::light(&(d / &c));
        let (r, base) = match s.terms().iter().find_map(|t| t.rat().cloned()) {
            Some(r) => (r.floor().small()?, &s - rat(Rat::int(r.floor()))),
            None => (0, s),
        };
        by.push((base, r, a / c));
    }
    let base = by.first()?.0.clone();
    if by.iter().any(|x| x.0 != base) || !simplify::normal(&add(by.iter().map(|x| x.2.clone()).collect())).is_zero() {
        return None;
    }
    // sum A_j/(k + s_j) = -(sum over shifts from the smallest)
    let lo = by.iter().map(|x| x.1).min()?;
    let mut o = vec![antidifference(&w, k)?];
    for (_, s, c) in &by {
        if s - lo > 200 {
            return None;
        }
        // 1/(k+s) = 1/(k+lo) + D[ 1/(k+lo) + ... + 1/(k+s-1) ]
        o.extend((lo..*s).map(|j| c / (k + &base + n(j))));
    }
    Some(add(o))
}
fn infinite(e: &S, k: &S, a: &S) -> Option<S> {
    let start = a.int();
    let first = |from: i64, g: &S| -> Option<S> { let s = start?; Some(if s >= from { -add((from..s).map(|i| put(g, k, &n(i))).collect()) } else { add((s..from).map(|i| put(g, k, &n(i))).collect()) }) };
    // Rational terms: telescoping and zeta values
    if let Some(g) = telescope(e, k) {
        return Some(simplify::light(&(limit::limit(&g, k, &inf(), limit::Side::Both)? - put(&g, k, a))));
    }
    if let Sx::Add(v) = &**e {
        return v.iter().map(|t| infinite(t, k, a)).collect::<Option<Vec<_>>>().map(add).filter(|s| !s.is_nan());
    }
    let (c, v): (Vec<S>, Vec<S>) = e.factors().into_iter().partition(|t| !depends(t, k));
    let c = mul(c);
    if v.is_empty() {
        return sign_of(e).map(|s| n(s as i64) * inf());
    }
    let g = mul(v.clone());
    // c*r^k*p(k), with an optional 1/k! or 1/k
    let (mut r, mut p, mut fact, mut inv) = (n(1), vec![], false, None);
    for t in &v {
        let (b, m) = t.base_exp();
        if !depends(&b, k) {
            let (x, y) = line(&m, k)?;
            r = r * pow(&b, &x);
            p.push(pow(&b, &y));
        } else if let Some((x, y)) = t.arg("exp").and_then(|u| line(u, k)) {
            r = r * f("exp", &x);
            p.push(f("exp", &y));
        } else if b.arg("factorial") == Some(k) && m.int() == Some(-1) {
            fact = true;
        } else if b == *k && m.int().is_some_and(|m| m < 0) {
            inv = m.int().map(|m| -m);
        } else {
            p.push(t.clone());
        }
    }
    let p = mul(p);
    if fact {
        if inv.is_some() {
            return None;
        }
        // k^j = sum of Stirling numbers times falling factorials
        let co = coeffs_in(&p, k)?;
        let mut o = vec![];
        for (j, cj) in co.iter().enumerate().take(12) {
            let mut st = vec![Rat::zero(); j + 1];
            st[0] = if j == 0 { Rat::one() } else { Rat::zero() };
            if j > 0 {
                let mut row = vec![Rat::one()];
                for _ in 0..j {
                    let mut nx = vec![Rat::zero(); row.len() + 1];
                    for (i, x) in row.iter().enumerate() {
                        nx[i] = &nx[i] + &(x * &Rat::int(i as i64));
                        nx[i + 1] = &nx[i + 1] + x;
                    }
                    row = nx;
                }
                st = row;
            }
            o.push(cj * add(st.iter().enumerate().map(|(i, s)| rat(s.clone()) * r.powi(i as i64)).collect()));
        }
        return Some(c * (f("exp", &r) * add(o) + first(0, &g)?));
    }
    if let Some(m) = inv {
        if depends(&p, k) {
            return None;
        }
        if r.is_one() {
            return Some(if m == 1 { sign_of(&(&c * &p)).map(|s| n(s as i64) * inf())? } else { c * (p * f("zeta", &n(m)) + first(1, &g)?) });
        }
        if r.int() == Some(-1) {
            // -(1 - 2^(1-m)) zeta(m)
            let s = if m == 1 { -f("log", &n(2)) } else { (rat(Rat::int(2).pow(1 - m)) - n(1)) * f("zeta", &n(m)) };
            return Some(c * (p * s + first(1, &g)?));
        }
        let small = eval::number(&r, 20).is_some_and(|z| { let z = z.c64(); z.0.hypot(z.1) < 1.0 });
        return if m == 1 && small { Some(c * (-p * f("log", &(n(1) - &r)) + first(1, &g)?)) } else { None };
    }
    let h = antidifference(&g, k)?;
    let at = -put(&h, k, a);
    if r.is_one() {
        return sign_of(&limit::limit(&g, k, &inf(), limit::Side::Both)?).filter(|s| *s != 0).and_then(|s| Some(sign_of(&c)? as i64 * s as i64)).map(|s| n(s) * inf());
    }
    let done = c * simplify::light(&at);
    match eval::number(&r, 20) {
        Some(z) => { let z = z.c64(); if z.0.hypot(z.1) < 1.0 { Some(done) } else if z.1 == 0.0 && z.0 > 0.0 { sign_of(&done).map(|_| inf()) } else { None } }
        None => {
            let ok = rel(Rl::Lt, &f("abs", &r), &n(1));
            Some(raw("piecewise", vec![rel(Rl::Le, &n(1), &r), inf(), ok, done]))
        }
    }
}
pub fn product(e: &S, k: &S, a: &S, b: &S) -> S {
    if let (Some(p), Some(r)) = (a.int(), b.int()) {
        if r - p < 2000 {
            return mul((p..=r).map(|i| put(e, k, &n(i))).collect());
        }
    }
    let keep = |e: &S| raw("symprod", vec![e.clone(), k.clone(), a.clone(), b.clone()]);
    if b.as_inf().is_some() {
        return keep(e);
    }
    mul(simplify::factored(e, false).factors().iter().map(|t| {
        let (p, m) = t.base_exp();
        if !depends(t, k) {
            return pow(t, &(b - a + n(1)));
        }
        if !depends(&p, k) {
            return pow(&p, &sum(&m, k, a, b));
        }
        match (line(&p, k), m.int()) {
            (Some((c, d)), Some(m)) if (&d / &c + a - n(1)).int().is_some_and(|k| k >= 0) => {
                let s = d / &c;
                (pow(&c, &(b - a + n(1))) * f("factorial", &(b + &s)) / f("factorial", &(a + s - n(1)))).powi(m)
            }
            _ => keep(t),
        }
    }).collect())
}
