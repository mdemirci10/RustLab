//! Normal forms and the search for a short equivalent expression.
use super::*;

/// Quotient of two expanded polynomials without common factors; identical functions of the
/// same parts (up to sin^2 + cos^2 = 1) give identical results.
pub fn normal(e: &S) -> S {
    match &**e {
        Sx::Num(_) | Sx::Const(_) | Sx::Var(_) => return e.clone(),
        Sx::Rel(..) | Sx::Lam(..) => return e.map(&mut normal),
        _ => {}
    }
    match poly::quotient(e, true) {
        Some((c, a, b)) => c.back(&a) / c.back(&b),
        None => poly::expand(e),
    }
}
/// The shortest of a few cheap forms.
pub fn light(e: &S) -> S {
    if e.size() < 2 || e.size() > 400 || late() {
        return e.clone();
    }
    best(vec![e.clone(), poly::expand(e), normal(e)])
}
fn cost(e: &S) -> (usize, usize) {
    (e.size() + if e.any(&mut |x| matches!(&**x, Sx::Num(c) if !c.is_real())) { 1 } else { 0 }, text(e).len())
}
fn best(v: Vec<S>) -> S {
    v.into_iter().filter(|x| !x.is_nan()).min_by_key(cost).unwrap_or_else(nan)
}

/// Write products and powers of sines and cosines as sums of sines and cosines.
pub fn trig_sum(e: &S) -> S {
    let e = poly::expand(e);
    add(e.terms().iter().map(|t| {
        let mut rest = vec![];
        let mut wave: Option<S> = None;
        for x in t.factors() {
            let (b, k) = x.base_exp();
            let is_trig = b.arg("sin").is_some() || b.arg("cos").is_some();
            match k.int().filter(|k| is_trig && (1..=12).contains(k)) {
                Some(k) => {
                    for _ in 0..k {
                        wave = Some(match wave {
                            None => b.clone(),
                            Some(w) => add(w.terms().iter().map(|t| times_wave(t, &b)).collect()),
                        });
                    }
                }
                None => rest.push(x),
            }
        }
        match wave {
            Some(w) => add(w.terms().iter().map(|x| { let mut v = rest.clone(); v.push(x.clone()); mul(v) }).collect()),
            None => t.clone(),
        }
    }).collect())
}
fn times_wave(t: &S, b: &S) -> S {
    let (c, w) = split(t);
    let h = q(1, 2);
    let (cs, sn) = (|u: S| f("cos", &poly::expand(&u)), |u: S| f("sin", &poly::expand(&u)));
    let r = match (w.arg("sin"), w.arg("cos"), b.arg("sin"), b.arg("cos")) {
        (Some(p), _, Some(q), _) => cs(p - q) - cs(p + q),
        (Some(p), _, _, Some(q)) => sn(p + q) + sn(p - q),
        (_, Some(p), Some(q), _) => sn(q + p) + sn(q - p),
        (_, Some(p), _, Some(q)) => cs(p - q) + cs(p + q),
        _ => return t * b,
    };
    poly::expand(&(cx(c) * h * r))
}
/// Expand functions of sums and multiples: sin(a + b), exp(a + b), log(a*b), ...
pub fn expand_fun(e: &S) -> S {
    let e = e.map(&mut expand_fun);
    let Sx::Fun(name, a) = &*e else {
        if let Sx::Pow(b, k) = &*e {
            // x^(a + b) = x^a*x^b is joined again at once, so only sums below matter.
            return if matches!(**b, Sx::Add(_)) && k.int().is_some() { poly::expand(&e) } else { e };
        }
        return if e.size() < 2000 { poly::expand(&e) } else { e };
    };
    let [u] = &a[..] else { return e.clone() };
    let u = &poly::expand(u);
    match &**name {
        "sin" | "cos" | "tan" | "sinh" | "cosh" | "tanh" => {
            let hyp = name.ends_with('h');
            let (sn, cs) = if hyp { ("sinh", "cosh") } else { ("sin", "cos") };
            if name.starts_with("tan") {
                let is_sum = matches!(**u, Sx::Add(_)) || split(u).0.re.to_f64().abs() > 1.0;
                if !is_sum || pi_mult(u).is_some() {
                    return e.clone();
                }
                let (s, c) = angle(u, hyp, sn, cs);
                // In terms of tan of the parts
                let r = normal(&(s / c));
                return r;
            }
            let (s, c) = angle(u, hyp, sn, cs);
            poly::expand(&if name.starts_with('s') { s } else { c })
        }
        // factorial(n + 2) = factorial(n)*(n + 1)*(n + 2)
        "factorial" | "gamma" if has_var(u) => {
            let k = u.terms().iter().find_map(|t| t.int()).unwrap_or(0);
            if k == 0 || k.abs() > 20 {
                return e.clone();
            }
            let w = u - n(k);
            let s = if &**name == "gamma" { 0 } else { 1 };
            let p = |a: i64, b: i64| mul((a..b).map(|j| &w + n(j + s)).collect());
            f(name, &w) * if k > 0 { p(0, k) } else { n(1) / p(k, 0) }
        }
        "exp" => mul(u.terms().iter().map(|t| f("exp", t)).collect()),
        "log" => {
            if let Some(r) = u.rat().filter(|r| !r.is_neg()) {
                let part = |m: &Int, s: i64| small_primes(m).into_iter().map(|(p, k)| f("log", &rat(Rat::int(p))) * n(k * s)).collect::<Vec<_>>();
                return add([part(&r.n, 1), part(&r.d, -1)].concat());
            }
            let fs = u.factors();
            let (p, r): (Vec<S>, Vec<S>) = fs.into_iter().partition(positive);
            if p.is_empty() || p.len() == 1 && r.is_empty() {
                return e.clone();
            }
            let mut o: Vec<S> = p.iter().map(|x| f("log", x)).collect();
            if !r.is_empty() {
                o.push(f("log", &mul(r)));
            }
            add(o)
        }
        _ => e.clone(),
    }
}
/// sin and cos of a sum or a whole multiple.
fn angle(u: &S, hyp: bool, sn: &str, cs: &str) -> (S, S) {
    let sg = n(if hyp { 1 } else { -1 });
    let join = |(s1, c1): (S, S), (s2, c2): (S, S)| (poly::expand(&(&s1 * &c2 + &c1 * &s2)), poly::expand(&(&c1 * &c2 + &sg * &s1 * &s2)));
    let t = u.terms();
    if t.len() > 1 && t.len() < 8 {
        return t.iter().map(|x| angle(x, hyp, sn, cs)).reduce(join).unwrap();
    }
    let (c, r) = split(u);
    if let Some(k) = cx(c).int().filter(|k| k.abs() > 1 && k.abs() <= 12 && !r.is_one() && pi_mult(&r).is_none()) {
        let one = (f(sn, &r), f(cs, &r));
        let v = (1..k.abs()).fold(one.clone(), |a, _| join(a, one.clone()));
        return if k < 0 { (-v.0, v.1) } else { v };
    }
    (f(sn, u), f(cs, u))
}
/// Join exponentials, logarithms of numbers and quotients of sine and cosine.
pub fn combine(e: &S) -> S {
    let e = e.map(&mut combine);
    match &*e {
        Sx::Mul(v) => {
            let (ex, mut o): (Vec<S>, Vec<S>) = v.iter().cloned().partition(|x| x.arg("exp").is_some());
            if ex.len() > 1 {
                o.push(f("exp", &add(ex.iter().map(|x| x.arg("exp").unwrap().clone()).collect())));
            } else {
                o.extend(ex);
            }
            for (sn, cs, tn) in [("sin", "cos", "tan"), ("sinh", "cosh", "tanh")] {
                for i in 0..o.len() {
                    let (b, k) = o[i].base_exp();
                    let (Some(u), Some(k)) = (b.arg(sn).cloned(), k.int()) else { continue };
                    let c = f(cs, &u);
                    let Some(j) = o.iter().position(|x| { let (b, m) = x.base_exp(); b == c && m.int().is_some_and(|m| m * k < 0) }) else { continue };
                    let m = o[j].base_exp().1.int().unwrap();
                    let t = if k.abs() < m.abs() { k } else { -m };
                    o[i] = f(sn, &u).powi(k - t);
                    o[j] = c.powi(m + t);
                    o.push(f(tn, &u).powi(t));
                }
            }
            // sin(x)*cos(x) = sin(2*x)/2
            for i in 0..o.len() {
                let (b, k) = o[i].base_exp();
                let (Some(u), Some(k)) = (b.arg("sin").cloned(), k.int()) else { continue };
                if let Some(j) = o.iter().position(|x| *x == f("cos", &u).powi(k)) {
                    o[j] = n(1);
                    o[i] = (f("sin", &(n(2) * u)) * q(1, 2)).powi(k);
                }
            }
            mul(o)
        }
        Sx::Add(v) => {
            // log(a) + log(b) = log(a*b) for positive a, b
            let (l, r): (Vec<S>, Vec<S>) = v.iter().cloned().partition(|t| { let (c, r) = split(t); cx(c).int().is_some() && r.arg("log").is_some_and(positive) });
            if l.len() < 2 {
                return e.clone();
            }
            let p = mul(l.iter().map(|t| { let (c, r) = split(t); pow(r.arg("log").unwrap(), &cx(c)) }).collect());
            add([r, vec![f("log", &p)]].concat())
        }
        _ => e,
    }
}
/// sqrt(a + b*sqrt(c)) = sqrt(p) + sqrt(q) where p and q are rational.
fn denest(e: &S) -> S {
    let e = e.map(&mut denest);
    let Sx::Pow(b, k) = &*e else { return e };
    let Sx::Add(v) = &**b else { return e };
    let (Some(kr), [x, y]) = (k.rat(), &v[..]) else { return e };
    if kr.d != Int::S(2) || has_var(b) {
        return e;
    }
    let (a, r) = if x.rat().is_some() { (x, y) } else { (y, x) };
    let (Some(a), Some(r2)) = (a.rat(), r.powi(2).rat().cloned()) else { return e };
    let d = sqrt(&rat(&(a * a) - &r2));
    let Some(d) = d.rat() else { return e };
    let h = Rat::of(1, 2);
    let (p, m) = (&(a + d) * &h, &(a - d) * &h);
    if p.is_neg() || m.is_neg() {
        return e;
    }
    let s = if split(r).0.is_neg() { -1 } else { 1 };
    poly::expand(&pow(&(sqrt(&rat(p)) + n(s) * sqrt(&rat(m))), &rat(Rat::int(kr.n.clone()))))
}
/// Product of irreducible factors over a product of irreducible factors.
pub fn factored(e: &S, trig: bool) -> S {
    match poly::quotient(e, trig) {
        Some((c, a, b)) => c.back_factored(&a) / c.back_factored(&b),
        None => e.clone(),
    }
}
/// Pull factors shared by all terms out of a sum.
fn common(e: &S) -> S {
    let Sx::Add(v) = &**e else { return e.clone() };
    let mut g: Vec<S> = split(&v[0]).1.factors();
    for t in &v[1..] {
        let k = split(t).1.factors();
        g.retain(|x| k.contains(x));
    }
    g.retain(|x| !x.is_one());
    if g.is_empty() {
        return e.clone();
    }
    let g = mul(g);
    &g * add(v.iter().map(|t| t / &g).collect())
}
fn candidates(e: &S) -> Vec<S> {
    let mut v = vec![e.clone(), denest(e)];
    let x = poly::expand(e);
    let mut push = |s: S| if !s.is_nan() { v.push(s) };
    push(normal(e));
    push(factored(e, true));
    push(factored(e, false));
    push(common(&x));
    let has = |g: &[&str]| e.any(&mut |k| matches!(&**k, Sx::Fun(f, _) if g.contains(&&**f)));
    if has(&["sin", "cos", "tan", "cot"]) {
        let t = trig_sum(e);
        push(common(&t));
        push(t);
        let sc = to_sincos(&expand_fun(e));
        push(factored(&sc, true));
        // The same with cosines expressed by sines
        let s = squares(&normal(&sc), "cos", "sin");
        push(s.clone());
        push(squares(&normal(&sc), "sin", "cos"));
        push(factored(&s, false));
        push(trig_sum(&normal(&sc)));
    }
    if has(&["exp", "sinh", "cosh", "tanh"]) {
        push(normal(&expand_fun(e)));
        push(factored(&expand_fun(e), true));
        push(poly::expand(&hyperbolic(e)));
        if has(&["sinh", "cosh", "tanh"]) {
            push(normal(&rewrite(e, "exp")));
        }
    }
    if has(&["factorial", "gamma", "log"]) {
        push(normal(&expand_fun(e)));
    }
    if e.any(&mut |k| matches!(&**k, Sx::Num(c) if !c.is_real())) {
        if let Some((a, b)) = calc::re_im(e) {
            push(a + im() * b);
        }
        if has(&["exp"]) && has(&["sin", "cos"]) {
            push(poly::expand(&rewrite(e, "exp")));
        }
    }
    push(x);
    let c: Vec<S> = v.iter().map(combine).collect();
    v.extend(c);
    v
}
fn to_sincos(e: &S) -> S {
    let e = e.map(&mut to_sincos);
    if let Some(u) = e.arg("tan") {
        return f("sin", u) / f("cos", u);
    }
    if let Some(u) = e.arg("cot") {
        return f("cos", u) / f("sin", u);
    }
    e
}
/// cos^2 -> 1 - sin^2, or the other way round
fn squares(e: &S, from: &str, to: &str) -> S {
    let g = e.map(&mut |k| squares(k, from, to));
    if let Sx::Pow(b, k) = &*g {
        if let (Some(u), Some(k)) = (b.arg(from), k.int().filter(|k| *k > 1)) {
            return (n(1) - f(to, u).powi(2)).powi(k / 2) * f(from, u).powi(k % 2);
        }
    }
    g
}
/// exp(u) = cosh(u) + sinh(u)
fn hyperbolic(e: &S) -> S {
    let g = e.map(&mut hyperbolic);
    match g.arg("exp") {
        Some(u) if has_var(u) => f("cosh", u) + f("sinh", u),
        _ => g,
    }
}
pub fn simplify(e: &S) -> S {
    match &**e {
        Sx::Num(_) | Sx::Const(_) | Sx::Var(_) => return e.clone(),
        Sx::Rel(..) | Sx::Lam(..) => return e.map(&mut simplify),
        Sx::Fun(f, _) if matches!(&**f, "piecewise" | "and" | "or") => return e.map(&mut simplify),
        Sx::Fun(f, _) if matches!(&**f, "root" | "diff" | "int" | "subs" | "limit") => return e.clone(),
        _ => {}
    }
    // Arguments first
    fn inner(e: &S) -> S {
        match &**e {
            Sx::Fun(..) => simplify(e),
            Sx::Pow(b, k) if k.int().is_none() => pow(&simplify(b), &simplify(k)),
            _ => e.map(&mut inner),
        }
    }
    let mut e = if let Sx::Fun(..) = &**e { e.map(&mut simplify) } else { inner(e) };
    if let Sx::Fun(g, _) = &*e {
        if !matches!(&**g, "exp" | "log" | "tan") && g.len() > 3 {
            return e;
        }
    }
    for _ in 0..4 {
        if late() || e.size() > 1500 {
            break;
        }
        let b = best(candidates(&e));
        if cost(&b) >= cost(&e) {
            break;
        }
        e = b;
    }
    e
}
/// `rewrite(f, target)`
pub fn rewrite(e: &S, to: &str) -> S {
    let e = e.map(&mut |x| rewrite(x, to));
    let Sx::Fun(name, a) = &*e else { return e };
    let [u] = &a[..] else { return e };
    let (i, h) = (im(), q(1, 2));
    let ex = |u: S| f("exp", &u);
    let iu = &i * u;
    match (to, &**name) {
        ("exp", "sin") => (ex(-&iu) - ex(iu.clone())) * &i * h,
        ("exp", "cos") => (ex(-&iu) + ex(iu.clone())) * h,
        ("exp", "tan") => { let z = ex(n(2) * &iu); -((&z - n(1)) * &i) / (z + n(1)) }
        ("exp", "sinh") => (ex(u.clone()) - ex(-u)) * h,
        ("exp", "cosh") => (ex(u.clone()) + ex(-u)) * h,
        ("exp", "tanh") => { let z = ex(n(2) * u); (&z - n(1)) / (z + n(1)) }
        ("sincos", "tan") => f("sin", u) / f("cos", u),
        ("sincos", "cot") => f("cos", u) / f("sin", u),
        ("sincos", "exp") => {
            let (c, r) = split(u);
            if !c.re.is_zero() { return e.clone(); }
            let w = cx(Cx { re: c.im, im: Q(Rat::zero()) }) * r;
            f("cos", &w) + i * f("sin", &w)
        }
        ("sinhcosh", "exp") => f("sinh", u) + f("cosh", u),
        ("sinhcosh", "tanh") => f("sinh", u) / f("cosh", u),
        ("tan", "sin" | "cos") => {
            let t = f("tan", &(u * h));
            if &**name == "sin" { n(2) * &t / (t.powi(2) + n(1)) } else { (n(1) - t.powi(2)) / (t.powi(2) + n(1)) }
        }
        ("sin", "cos") => n(1) - n(2) * f("sin", &(u * h)).powi(2),
        ("cos", "sin") => f("cos", &(u - pi() * h)),
        ("log", "asinh") => f("log", &(u + sqrt(&(u.powi(2) + n(1))))),
        ("log", "acosh") => f("log", &(u + sqrt(&(u - n(1))) * sqrt(&(u + n(1))))),
        ("log", "atanh") => (f("log", &(u + n(1))) - f("log", &(n(1) - u))) * h,
        ("log", "asin") => -&i * f("log", &(sqrt(&(n(1) - u.powi(2))) + iu)),
        ("log", "atan") => (f("log", &(n(1) - &iu)) - f("log", &(n(1) + &iu))) * i * h,
        ("heaviside", "sign") => n(2) * f("heaviside", u) - n(1),
        ("gamma", "factorial") => f("gamma", &(u + n(1))),
        ("factorial", "gamma") => f("factorial", &(u - n(1))),
        _ => e.clone(),
    }
}
/// Order by powers of x.
pub fn collect(e: &S, x: &S) -> S {
    match poly::coeffs_in(e, x) {
        Some(c) => add(c.iter().enumerate().map(|(k, c)| {
            // A sum as the coefficient of x^0 joins the other terms.
            mul(vec![c.clone(), x.powi(k as i64)])
        }).collect()),
        None => {
            let (a, b) = poly::numden(e);
            if depends(&b, x) || b.is_one() { e.clone() } else { collect(&poly::expand(&(a / b)), x) }
        }
    }
}
