//! Derivatives, real and imaginary parts, numerical zero tests.
use super::*;

pub fn diff(e: &S, x: &S) -> S {
    if e == x {
        return n(1);
    }
    if !depends(e, x) {
        return n(0);
    }
    match &**e {
        Sx::Add(v) => add(v.iter().map(|t| diff(t, x)).collect()),
        Sx::Mul(v) => add((0..v.len()).map(|i| {
            let d = diff(&v[i], x);
            if d.is_zero() {
                return d;
            }
            let mut w = v.clone();
            w[i] = d;
            mul(w)
        }).collect()),
        Sx::Pow(b, k) => {
            if !depends(k, x) {
                return k * pow(b, &(k - n(1))) * diff(b, x);
            }
            let l = f("log", b);
            if !depends(b, x) { e * l * diff(k, x) } else { pow(b, k) * diff(k, x) * l + k * pow(b, &(k - n(1))) * diff(b, x) }
        }
        Sx::Rel(o, a, b) => rel(*o, &diff(a, x), &diff(b, x)),
        Sx::Fun(name, a) => diff_fun(e, name, a, x),
        _ => n(0),
    }
}
/// Derivative of a known one-argument function at u.
fn outer(name: &str, u: &S) -> Option<S> {
    let g = |s: &str| f(s, u);
    let sq = || u.powi(2);
    let two_pi = || n(2) / sqrt(&pi());
    Some(match name {
        "exp" => g("exp"),
        "log" => n(1) / u,
        "sin" => g("cos"),
        "cos" => -g("sin"),
        "tan" => g("tan").powi(2) + n(1),
        "cot" => -g("cot").powi(2) - n(1),
        "asin" => n(1) / sqrt(&(n(1) - sq())),
        "acos" => n(-1) / sqrt(&(n(1) - sq())),
        "atan" => n(1) / (sq() + n(1)),
        "sinh" => g("cosh"),
        "cosh" => g("sinh"),
        "tanh" => n(1) - g("tanh").powi(2),
        "coth" => n(1) - g("coth").powi(2),
        "asinh" => n(1) / sqrt(&(sq() + n(1))),
        "acosh" => n(1) / (sqrt(&(u - n(1))) * sqrt(&(u + n(1)))),
        "atanh" => n(-1) / (sq() - n(1)),
        "erf" => two_pi() * f("exp", &-sq()),
        "erfc" => -two_pi() * f("exp", &-sq()),
        "erfi" => two_pi() * f("exp", &sq()),
        "abs" => g("sign"),
        "sign" => n(2) * g("dirac"),
        "heaviside" => g("dirac"),
        "dirac" => fun("dirac", vec![n(1), u.clone()]),
        "sinint" => g("sin") / u,
        "cosint" => g("cos") / u,
        "ei" => g("exp") / u,
        "logint" => n(1) / g("log"),
        "fresnels" => f("sin", &(pi() * sq() * q(1, 2))),
        "fresnelc" => f("cos", &(pi() * sq() * q(1, 2))),
        "gamma" => g("gamma") * g("psi"),
        "factorial" => g("factorial") * f("psi", &(u + n(1))),
        "lambertw" => g("lambertw") / (u * (g("lambertw") + n(1))),
        "floor" | "ceil" | "round" | "fix" => n(0),
        _ => return None,
    })
}
fn diff_fun(e: &S, name: &str, a: &[S], x: &S) -> S {
    if let [u] = a {
        if let Some(d) = outer(name, u) {
            return d * diff(u, x);
        }
    }
    match (name, a) {
        ("atan2", [u, v]) => (v * diff(u, x) - u * diff(v, x)) / (u.powi(2) + v.powi(2)),
        ("dirac", [k, u]) => fun("dirac", vec![k + n(1), u.clone()]) * diff(u, x),
        ("mod" | "rem", [u, v]) if !depends(v, x) => diff(u, x),
        ("lambertw", [k, u]) if !depends(k, x) => e / (u * (e + n(1))) * diff(u, x),
        ("besselj" | "bessely" | "besseli" | "besselk", [k, u]) if !depends(k, x) => {
            let next = fun(name, vec![k + n(1), u.clone()]);
            (k / u * e + if name == "besseli" { next } else { -next }) * diff(u, x)
        }
        // Kinds 1 and 3 are the derivatives of kinds 0 and 2.
        ("airy", [k, u]) if k.int().is_some() => {
            let i = k.int().unwrap();
            (if i % 2 == 0 { fun(name, vec![n(i + 1), u.clone()]) } else { u * fun(name, vec![n(i - 1), u.clone()]) }) * diff(u, x)
        }
        ("piecewise", _) => fun(name, a.iter().enumerate().map(|(i, t)| if i % 2 == 1 || i + 1 == a.len() { diff(t, x) } else { t.clone() }).collect()),
        ("int", [g, v]) if v == x => g.clone(),
        ("int", [g, v]) => raw("int", vec![diff(g, x), v.clone()]),
        ("int", [g, v, p, r]) => {
            let at = |t: &S| subs(g, &[(v.clone(), t.clone())]);
            at(r) * diff(r, x) - at(p) * diff(p, x) + if depends(g, x) && v != x { raw("int", vec![diff(g, x), v.clone(), p.clone(), r.clone()]) } else { n(0) }
        }
        ("symsum", [g, v, p, r]) if !depends(p, x) && !depends(r, x) => fun("symsum", vec![diff(g, x), v.clone(), p.clone(), r.clone()]),
        ("diff", _) => {
            let mut w = a.to_vec();
            w.push(x.clone());
            w[1..].sort();
            raw("diff", w)
        }
        _ => {
            // An unknown function: diff(f(x), x), or the chain rule with D(f).
            if a.iter().filter(|t| depends(t, x)).count() == 1 && a.contains(x) {
                return raw("diff", vec![e.clone(), x.clone()]);
            }
            add(a.iter().enumerate().filter(|(_, t)| depends(t, x)).map(|(i, t)| {
                let d = if a.len() == 1 { format!("D({name})") } else { format!("D([{}], {name})", i + 1) };
                raw(&d, a.to_vec()) * diff(t, x)
            }).collect())
        }
    }
}
pub fn diff_n(e: &S, x: &S, k: usize) -> S {
    (0..k).fold(e.clone(), |d, _| if late() { nan() } else { diff(&d, x) })
}

/// Real and imaginary part where both can be written down.
pub fn re_im(e: &S) -> Option<(S, S)> {
    if is_real(e) {
        return Some((e.clone(), n(0)));
    }
    match &**e {
        Sx::Num(c) => { let part = |r: &Re| cx(Cx { re: r.clone(), im: Q(Rat::zero()) }); Some((part(&c.re), part(&c.im))) }
        Sx::Add(v) => {
            let p: Vec<_> = v.iter().map(re_im).collect::<Option<_>>()?;
            let (a, b): (Vec<S>, Vec<S>) = p.into_iter().unzip();
            Some((add(a), add(b)))
        }
        Sx::Mul(v) => v.iter().try_fold((n(1), n(0)), |(a, b), x| { let (c, d) = re_im(x)?; Some((&a * &c - &b * &d, &a * &d + &b * &c)) }),
        Sx::Pow(b, k) => {
            if let Some(k) = k.int().filter(|k| k.abs() <= 12) {
                let (a, b) = re_im(b)?;
                let mut r = (n(1), n(0));
                for _ in 0..k.abs() {
                    r = (&r.0 * &a - &r.1 * &b, &r.0 * &b + &r.1 * &a);
                }
                let r = (poly::expand(&r.0), poly::expand(&r.1));
                if k > 0 {
                    return Some(r);
                }
                let m = r.0.powi(2) + r.1.powi(2);
                return Some((&r.0 / &m, -&r.1 / &m));
            }
            // A root of a negative number
            if positive(&-b) && *k == q(1, 2) {
                return Some((n(0), sqrt(&-b)));
            }
            if b.int() == Some(-1) && k.rat().is_some() {
                let t = pi() * k;
                return Some((f("cos", &t), f("sin", &t)));
            }
            if positive(b) {
                return re_im(&f("exp", &(k * f("log", b))));
            }
            None
        }
        Sx::Fun(g, a) if a.len() == 1 => {
            let (x, y) = re_im(&a[0])?;
            match &**g {
                "exp" => { let r = f("exp", &x); Some((&r * f("cos", &y), &r * f("sin", &y))) }
                "sin" => Some((f("sin", &x) * f("cosh", &y), f("cos", &x) * f("sinh", &y))),
                "cos" => Some((f("cos", &x) * f("cosh", &y), -f("sin", &x) * f("sinh", &y))),
                "sinh" => Some((f("sinh", &x) * f("cos", &y), f("cosh", &x) * f("sin", &y))),
                "cosh" => Some((f("cosh", &x) * f("cos", &y), f("sinh", &x) * f("sin", &y))),
                "log" if y.is_zero() && positive(&-&x) => Some((f("log", &-x), pi())),
                "log" if !has_var(&x) && !has_var(&y) => Some((f("log", &(x.powi(2) + y.powi(2))) * q(1, 2), fun("atan2", vec![y, x]))),
                "conj" => Some((x, -y)),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Values for free variables that belong to no special case.
pub fn samples(e: &S, k: usize) -> Vec<(S, Cx)> {
    const P: [i64; 7] = [7321, 19134, 4447, 26183, 11717, 33391, 8513];
    vars(e).iter().enumerate().map(|(i, v)| {
        let neg = assumed(v).sign < 0;
        let r = &Rat::of(P[(i + 3 * k) % 7] + 137 * i as i64, 10007) + &Rat::of(k as i64, 3);
        let r = if assumed(v).int { Rat::int(2 + (i + k) as i64) } else { r };
        (mk(Sx::Var(v.clone())), Cx::real(if neg { -&r } else { r }))
    }).collect()
}
/// Is the expression identically zero? Decided numerically where possible.
pub fn zeroish(e: &S) -> bool {
    if e.is_zero() {
        return true;
    }
    if let Sx::Num(c) = &**e {
        return c.is_zero();
    }
    let mut hits = 0;
    for k in 0..4 {
        if let Some(c) = eval::at(e, &samples(e, k), 40) {
            let c = c.c64();
            if !c.0.is_finite() || !c.1.is_finite() {
                continue;
            }
            if c.0.hypot(c.1) > 1e-25 {
                return false;
            }
            hits += 1;
            if hits == 2 {
                return true;
            }
        }
    }
    simplify::normal(e).is_zero()
}
/// Do two functions of x agree at some points where both are defined? None if there are no such points.
pub fn agree(a: &S, b: &S, x: &S) -> Option<bool> {
    let d = a - b;
    let env0 = samples(&(&d + x), 0);
    let mut good = 0;
    for v in [0.37, 1.43, -0.61, 2.71, 0.083, -1.87, 5.3] {
        let env: Vec<(S, Cx)> = env0.iter().map(|(p, c)| (p.clone(), if p == x { Cx::real(Rat::from_f64(v)) } else { c.clone() })).collect();
        let (Some(p), Some(q)) = (eval::at(a, &env, 25), eval::at(b, &env, 25)) else { continue };
        let (p, q) = (p.c64(), q.c64());
        if !(p.0.is_finite() && p.1.is_finite() && q.0.is_finite() && q.1.is_finite()) {
            continue;
        }
        if (p.0 - q.0).hypot(p.1 - q.1) > 1e-9 * (1.0 + p.0.hypot(p.1)) {
            return Some(false);
        }
        good += 1;
    }
    if good == 0 { None } else { Some(true) }
}
