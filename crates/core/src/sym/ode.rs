//! Ordinary differential equations: `dsolve`.
use super::calc::{diff, diff_n};
use super::*;
use crate::value::{err, Arr, R};

/// Names of functions with a meaning; anything else applied to arguments is an unknown function.
pub fn known(f: &str) -> bool {
    matches!(
        f,
        "sin" | "cos" | "tan" | "cot" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "coth" | "asinh" | "acosh" | "atanh" | "exp" | "log" | "abs" | "sign" | "real" | "imag" | "conj" | "angle" | "gamma" | "factorial" | "erf" | "erfc" | "erfi"
            | "heaviside" | "dirac" | "floor" | "ceil" | "round" | "fix" | "mod" | "rem" | "atan2" | "sinint" | "cosint" | "ei" | "logint" | "fresnels" | "fresnelc" | "lambertw" | "zeta" | "psi" | "nchoosek" | "piecewise" | "and" | "or" | "not" | "int"
            | "diff" | "limit" | "subs" | "symsum" | "symprod" | "root" | "laplace" | "ilaplace" | "fourier" | "ifourier" | "ztrans" | "iztrans" | "kroneckerDelta" | "besselj" | "bessely" | "besseli" | "besselk" | "airy"
    ) || f.starts_with("D(")
}
/// Unknown functions of one variable, as f(t).
pub fn unknowns(e: &[S]) -> Vec<S> {
    let mut o: Vec<S> = vec![];
    e.iter().for_each(|e| {
        e.any(&mut |k| {
            if let Sx::Fun(g, a) = &**k {
                if !known(g) && a.len() == 1 && a[0].as_var().is_some() && !o.contains(k) {
                    o.push(k.clone());
                }
            }
            false
        });
    });
    o.sort();
    o
}
/// Put the function y = sol(t) into an expression, also at points and in derivatives.
fn plug(e: &S, y: &S, t: &S, sol: &S) -> S {
    let Sx::Fun(name, _) = &**y else { return e.clone() };
    if let Sx::Fun(g, a) = &**e {
        if g == name && a.len() == 1 {
            return subs(sol, &[(t.clone(), a[0].clone())]);
        }
        if &**g == "diff" && a[0] == *y {
            return diff_n(sol, t, a.len() - 1);
        }
        if &**g == "subs" && a.len() == 3 {
            return subs(&plug(&a[0], y, t, sol), &[(a[1].clone(), a[2].clone())]);
        }
    }
    e.map(&mut |k| plug(k, y, t, sol))
}
fn constant(k: usize) -> S {
    var(&format!("C{k}"))
}
fn as_zero(e: &S) -> S {
    if let Sx::Rel(Rl::Eq, a, b) = &**e { a - b } else { e.clone() }
}

/// Solutions per unknown function; several solutions of a nonlinear equation are listed together.
pub fn dsolve(eq: &[S], cond: &[S]) -> R<Vec<(S, Vec<S>)>> {
    let eq: Vec<S> = eq.iter().map(as_zero).collect();
    let cond: Vec<S> = cond.iter().map(as_zero).collect();
    let fs = unknowns(&eq);
    let Some(Sx::Fun(_, a)) = fs.first().map(|f| &**f) else { return err("No differential equation with an unknown function was given.") };
    let t = a[0].clone();
    if fs.len() != eq.len() {
        return err("The number of differential equations must match the number of unknown functions.");
    }
    if fs.len() > 1 {
        let v = linear_system(&eq, &cond, &fs, &t)?;
        return Ok(fs.into_iter().zip(v.into_iter().map(|s| vec![s])).collect());
    }
    let y = &fs[0];
    let v = single(&eq[0], &cond, y, &t).ok_or_else(|| crate::value::MError::new("symbolic:dsolve:NoSolution", "Unable to find symbolic solution."))?;
    if v.is_empty() {
        return err("The differential equation has no solution that satisfies the conditions.");
    }
    Ok(vec![(y.clone(), v)])
}
fn single(e: &S, cond: &[S], y: &S, t: &S) -> Option<Vec<S>> {
    let ys: Vec<S> = (0..=6).map(|k| hidden(&format!("y{k}"))).collect();
    let mut order = 0;
    e.any(&mut |k| { if let Sx::Fun(g, a) = &**k { if &**g == "diff" && a[0] == *y { order = order.max(a.len() - 1); } } false });
    if order == 0 || order > 6 {
        return None;
    }
    let mut m: Vec<(S, S)> = (1..=order).map(|k| { let mut a = vec![y.clone()]; a.extend(std::iter::repeat_n(t.clone(), k)); (raw("diff", a), ys[k].clone()) }).collect();
    m.push((y.clone(), ys[0].clone()));
    fn put(e: &S, m: &[(S, S)]) -> S {
        m.iter().find(|(a, _)| a == e).map_or_else(|| e.map(&mut |k| put(k, m)), |(_, b)| b.clone())
    }
    let g = put(e, &m);
    if g.any(&mut |k| matches!(&**k, Sx::Fun(n, _) if !known(n))) {
        return None;
    }
    // Linear?
    let used = &ys[..=order];
    let co: Vec<S> = used.iter().map(|v| simplify::normal(&diff(&g, v))).collect();
    if co.iter().all(|c| !used.iter().any(|v| depends(c, v))) {
        let zero: Vec<(S, S)> = used.iter().map(|v| (v.clone(), n(0))).collect();
        let rhs = -subs(&g, &zero);
        let sol = linear(&co, &rhs, t)?;
        return fit(&sol, order, cond, y, t).map(|s| vec![s]);
    }
    if order != 1 {
        return None;
    }
    // y' = F(t, y)
    let mut o: Vec<S> = vec![];
    for r in solve::roots_of(&g, &ys[1])? {
        for s in first_order(&r, &ys[0], t, cond, y)? {
            if !o.contains(&s) {
                o.push(s);
            }
        }
    }
    Some(o)
}
/// Choose the constants C1, C2, ... so that the conditions hold.
fn fit(sol: &S, order: usize, cond: &[S], y: &S, t: &S) -> Option<S> {
    if cond.is_empty() {
        return Some(neat(sol));
    }
    let c: Vec<S> = (1..=order).map(constant).collect();
    let eq: Vec<S> = cond.iter().map(|e| plug(e, y, t, sol)).collect();
    let mut left = c.clone();
    left.retain(|c| eq.iter().any(|e| depends(e, c)));
    let v = solve::system(&eq, &left)?.into_iter().next()?;
    let m: Vec<(S, S)> = left.into_iter().zip(v).collect();
    Some(neat(&subs(sol, &m)))
}
fn neat(e: &S) -> S {
    // Constants look best in front of their own functions.
    if e.any(&mut |k| k.as_var().is_some_and(|v| v.starts_with('C') && v[1..].parse::<u32>().is_ok())) {
        return e.clone();
    }
    let s = spread(e);
    let z = simplify::simplify(&s);
    if z.size() + 1 < s.size() && !matches!(*s, Sx::Add(_)) { z } else { s }
}
/// Sums of exponentials and waves read best expanded.
fn spread(e: &S) -> S {
    let (s, x) = (simplify::light(e), poly::expand(e));
    if matches!(*x, Sx::Add(_)) && x.size() <= s.size() * 3 / 2 + 4 { x } else { s }
}
/// c0 y + c1 y' + ... = rhs
fn linear(co: &[S], rhs: &S, t: &S) -> Option<S> {
    let k = co.len() - 1;
    let lead = &co[k];
    if k == 1 {
        // Integrating factor
        let p = simplify::normal(&(&co[0] / lead));
        let g = simplify::normal(&(rhs / lead));
        let h = f("exp", &simplify::light(&int::integrate(&p, t)?));
        let part = if g.is_zero() { n(0) } else { int::integrate(&simplify::light(&(&g * &h)), t)? };
        let h1 = simplify::light(&(n(1) / &h));
        return Some(constant(1) * &h1 + simplify::light(&poly::expand(&(part * &h1))));
    }
    let r = hidden("r");
    let basis = if co.iter().all(|c| !depends(c, t)) {
        exponents(&poly::from_coeffs(co, &r), &r)?.into_iter().map(|(a, b, m)| { let p = t.powi(m as i64) * f("exp", &(&a * t)); match b { None => p, Some((b, true)) => p * f("cos", &(b * t)), Some((b, false)) => p * f("sin", &(b * t)) } }).collect::<Vec<S>>()
    } else {
        // Euler's equation: c_k t^k y^(k)
        let e: Vec<S> = co.iter().enumerate().map(|(k, c)| simplify::normal(&(c / t.powi(k as i64)))).collect();
        let scale = e[k].clone();
        let e: Vec<S> = e.iter().map(|c| simplify::normal(&(c / &scale))).collect();
        if e.iter().any(|c| depends(c, t)) {
            return if k == 2 { special(&co[1], &co[0], lead, t).and_then(|b| from_basis(b, rhs, lead, t)) } else { None };
        }
        let ch = add(e.iter().enumerate().map(|(k, c)| c * mul((0..k as i64).map(|j| &r - n(j)).collect())).collect());
        let l = f("log", t);
        exponents(&poly::expand(&ch), &r)?.into_iter().map(|(a, b, m)| { let p = l.powi(m as i64) * pow(t, &a); match b { None => p, Some((b, true)) => p * f("cos", &(b * &l)), Some((b, false)) => p * f("sin", &(b * &l)) } }).collect()
    };
    from_basis(basis, rhs, lead, t)
}
/// Two solutions of c2 y'' + c1 y' + c0 y = 0 made of Airy or Bessel functions.
fn special(c1: &S, c0: &S, c2: &S, t: &S) -> Option<Vec<S>> {
    let p = simplify::normal(&(c1 / c2));
    let q0 = simplify::normal(&(c0 / c2));
    if p.is_zero() {
        // y'' = (a t + b) y
        let a = simplify::normal(&-diff(&q0, t));
        if !a.is_zero() && !depends(&a, t) {
            let b = simplify::normal(&(-&q0 - &a * t));
            let root = if sign_of(&a) == Some(-1) { -pow(&-&a, &q(1, 3)) } else { pow(&a, &q(1, 3)) };
            let u = simplify::light(&(root * (t + b / a)));
            return Some([0, 2].iter().map(|k| fun("airy", vec![n(*k), u.clone()])).collect());
        }
    }
    // y'' + (1-2a)/t y' + (b^2 c^2 t^(2c-2) + (a^2 - v^2 c^2)/t^2) y = 0 has the solutions t^a J_v(b t^c).
    let a = simplify::normal(&((n(1) - p * t) / n(2)));
    if depends(&a, t) {
        return None;
    }
    let w = poly::expand(&simplify::normal(&(q0 * t.powi(2))));
    let (free, with): (Vec<S>, Vec<S>) = w.terms().into_iter().partition(|x| !depends(x, t));
    let with = simplify::normal(&add(with));
    // The exponent of the only power of t.
    let twice = simplify::normal(&(t * diff(&with, t) / &with));
    if depends(&twice, t) || twice.is_zero() {
        return None;
    }
    let m = simplify::normal(&(&with / pow(t, &twice)));
    if depends(&m, t) {
        return None;
    }
    let c = &twice / n(2);
    let size = if sign_of(&c) == Some(-1) { -&c } else { c.clone() };
    let v = simplify::simplify(&(pow(&simplify::normal(&(a.powi(2) - add(free))), &q(1, 2)) / &size));
    let grows = sign_of(&m) == Some(-1);
    let b = simplify::simplify(&(pow(&if grows { -m } else { m }, &q(1, 2)) / &size));
    let u = simplify::light(&(b * pow(t, &c)));
    let names = if grows { ["besseli", "besselk"] } else { ["besselj", "bessely"] };
    Some(names.iter().map(|k| pow(t, &a) * fun(k, vec![v.clone(), u.clone()])).collect())
}
/// All solutions of the equation from those without its right side.
fn from_basis(basis: Vec<S>, rhs: &S, lead: &S, t: &S) -> Option<S> {
    let k = basis.len();
    let mut sol: Vec<S> = basis.iter().enumerate().map(|(i, b)| constant(i + 1) * b).collect();
    if !rhs.is_zero() {
        // Variation of parameters
        let m: Vec<Vec<S>> = (0..k).map(|j| basis.iter().map(|b| diff_n(b, t, j)).collect()).collect();
        let mut b = vec![n(0); k];
        b[k - 1] = rhs / lead;
        let c = matrix::solve_unique(m, b)?;
        let p = add(c.iter().zip(&basis).map(|(c, b)| Some(int::integrate(&simplify::simplify(c), t)? * b)).collect::<Option<Vec<_>>>()?);
        let p = simplify::simplify(&p);
        // What solves the homogeneous equation is part of the constants.
        sol.extend(poly::expand(&p).terms().into_iter().filter(|x| !basis.iter().any(|b| !depends(&(x / b), t))));
    }
    Some(add(sol))
}
/// Roots of the characteristic polynomial: (real part, frequency and cosine/sine, multiplicity index).
#[allow(clippy::type_complexity)]
fn exponents(p: &S, r: &S) -> Option<Vec<(S, Option<(S, bool)>, usize)>> {
    let v = solve::polynomial(p, r)?;
    if v.iter().any(|x| x.any(&mut |k| matches!(&**k, Sx::Fun(g, _) if &**g == "root"))) {
        return None;
    }
    let mut o = vec![];
    let mut seen: Vec<S> = vec![];
    for x in v {
        let m = seen.iter().filter(|y| **y == x).count();
        seen.push(x.clone());
        let (a, b) = parts(&x);
        if b.is_zero() {
            o.push((x, None, m));
        } else if !split(&b.terms()[0]).0.is_neg() && sign_of(&b) != Some(-1) {
            o.push((a.clone(), Some((b.clone(), true)), m));
            o.push((a, Some((b, false)), m));
        }
    }
    (o.len() == seen.len()).then_some(o)
}
/// y' = F(t, y) with separable or homogeneous right side.
fn first_order(rhs: &S, y: &S, t: &S, cond: &[S], fy: &S) -> Option<Vec<S>> {
    let c = constant(1);
    let fac = simplify::factored(rhs, false);
    let (mut g, mut h) = (n(1), n(1));
    let mut sep = true;
    for k in fac.factors() {
        match (depends(&k, t), depends(&k, y)) {
            (true, true) => match k.arg("exp") {
                Some(u) => {
                    let (a, b): (Vec<S>, Vec<S>) = u.terms().into_iter().partition(|x| depends(x, t));
                    if a.iter().any(|x| depends(x, y)) { sep = false } else { g = g * f("exp", &add(a)); h = h * f("exp", &add(b)); }
                }
                None => sep = false,
            },
            (_, true) => h = h * k,
            _ => g = g * k,
        }
    }
    if !sep {
        // Bernoulli: y' = p y + q y^m, with u = y^(1 - m)
        let ex = poly::expand(rhs);
        let m = ex.terms().iter().filter_map(|x| x.factors().iter().find(|k| k.base_exp().0 == *y).and_then(|k| k.base_exp().1.rat().cloned())).find(|m| !m.is_one());
        if let Some(m) = m {
            let k = &Rat::one() - &m;
            let u = hidden("u");
            let r = simplify::normal(&(with_positive("_u", || subs(&(rat(k.clone()) * rhs / pow(y, &rat(m.clone()))), &[(y.clone(), pow(&u, &rat(k.inv())))]))));
            let (a, b) = (diff(&r, &u), subs(&r, &[(u.clone(), n(0))]));
            if !depends(&a, &u) {
                let s = linear(&[-&a, n(1)], &b, t)?;
                let inv = rat(k.inv());
                let sols = if k.d.is_one() && !k.n.is_odd() { vec![pow(&s, &inv), -pow(&s, &inv)] } else { vec![pow(&s, &inv)] };
                return Some(sols.iter().filter_map(|s| fit(s, 1, cond, fy, t)).collect());
            }
        }
        // y = t*u
        let u = hidden("u");
        let r = simplify::normal(&subs(rhs, &[(y.clone(), t * &u)]));
        if depends(&r, t) {
            return None;
        }
        let v = first_order(&((r - &u) / t), &u, t, &[], fy)?;
        return Some(v.iter().filter_map(|s| fit(&(t * s), 1, cond, fy, t)).collect());
    }
    let left = int::integrate(&simplify::normal(&(n(1) / &h)), y)?;
    let right = int::integrate(&g, t)?;
    // The condition fixes the constant before y is isolated.
    let mut k = c.clone();
    if let [e] = cond {
        let mut at = None;
        e.any(&mut |x| { if let (Sx::Fun(p, a), Sx::Fun(q, _)) = (&**x, &**fy) { if p == q { at = Some((x.clone(), a[0].clone())) } } false });
        let (x, t0) = at?;
        let y0 = solve::roots_of(&subs(e, &[(x, hidden("v"))]), &hidden("v"))?.into_iter().next()?;
        if subs(&h, &[(y.clone(), y0.clone())]).is_zero() {
            return Some(vec![y0]);
        }
        k = subs(&left, &[(y.clone(), y0.clone())]) - subs(&right, &[(t.clone(), t0)]);
    }
    let mut o: Vec<S> = solve::roots_of(&(left - right - &k), y)?.iter().map(neat).collect();
    if cond.is_empty() {
        // Constant solutions lost by the division
        if let Some(z) = solve::roots_of(&h, y).filter(|_| depends(&h, y)) {
            o.extend(z);
        }
    } else {
        o.retain(|s| cond.iter().all(|e| { let r = plug(e, fy, t, s); has_var(&r) || calc::zeroish(&r) }));
    }
    Some(o)
}
/// x' = A x + b with constant A, by Putzer's formula for the matrix exponential.
fn linear_system(eq: &[S], cond: &[S], fs: &[S], t: &S) -> R<Vec<S>> {
    let fail = || crate::value::MError::new("symbolic:dsolve:NoSolution", "Unable to find symbolic solution. Only linear systems of first order with constant coefficients are supported.");
    let k = fs.len();
    let d: Vec<S> = (0..k).map(|i| hidden(&format!("d{i}"))).collect();
    let v: Vec<S> = (0..k).map(|i| hidden(&format!("v{i}"))).collect();
    let g: Vec<S> = eq.iter().map(|e| {
        fn put(e: &S, m: &[(S, S)]) -> S {
            m.iter().find(|(a, _)| a == e).map_or_else(|| e.map(&mut |k| put(k, m)), |(_, b)| b.clone())
        }
        let m: Vec<(S, S)> = (0..k).map(|i| (raw("diff", vec![fs[i].clone(), t.clone()]), d[i].clone())).chain((0..k).map(|i| (fs[i].clone(), v[i].clone()))).collect();
        put(e, &m)
    }).collect();
    if !unknowns(&g).is_empty() || g.iter().any(|e| e.any(&mut |k| matches!(&**k, Sx::Fun(f, _) if &**f == "diff"))) {
        return Err(fail());
    }
    let s = solve::system(&g, &d).and_then(|s| s.into_iter().next()).ok_or_else(fail)?;
    let a: Vec<S> = v.iter().flat_map(|x| s.iter().map(|e| simplify::normal(&diff(e, x))).collect::<Vec<_>>()).collect();
    if a.iter().any(|c| depends(c, t) || v.iter().any(|x| depends(c, x))) {
        return Err(fail());
    }
    let zero: Vec<(S, S)> = v.iter().map(|x| (x.clone(), n(0))).collect();
    let b: Vec<S> = s.iter().map(|e| subs(e, &zero)).collect();
    let a = Arr::new(vec![k, k], a);
    let ex = fundamental(&a, t).or_else(|| matrix_exp(&a, t)).ok_or_else(fail)?;
    let mut c: Vec<S> = (1..=k).map(constant).collect();
    if b.iter().any(|x| !x.is_zero()) {
        let m = (0..k).map(|i| (0..k).map(|j| ex.data[i + j * k].clone()).collect()).collect();
        for (c, e) in c.iter_mut().zip(matrix::solve_unique(m, b).ok_or_else(fail)?) {
            *c = &*c + int::integrate(&simplify::simplify(&e), t).ok_or_else(fail)?;
        }
    }
    let sol: Vec<S> = matrix::times(&ex, &Arr::new(vec![k, 1], c))?.data.iter().map(spread).collect();
    if cond.is_empty() {
        return Ok(sol);
    }
    let cs: Vec<S> = (1..=k).map(constant).collect();
    let eq: Vec<S> = cond.iter().map(|e| fs.iter().zip(&sol).fold(e.clone(), |e, (y, s)| plug(&e, y, t, s))).collect();
    let v = solve::system(&eq, &cs).and_then(|s| s.into_iter().next()).ok_or_else(fail)?;
    let m: Vec<(S, S)> = cs.into_iter().zip(v).collect();
    Ok(sol.iter().map(|e| neat(&subs(e, &m))).collect())
}
/// Solutions v*exp(l*t) of x' = A*x as columns, real ones for real A; None without enough eigenvectors.
fn fundamental(a: &matrix::Mat, t: &S) -> Option<matrix::Mat> {
    let k = matrix::square(a).ok()?;
    let (v, d) = matrix::eigenvectors(a).ok()?;
    if d.len() != k {
        return None;
    }
    let mut o = vec![];
    for (j, l) in d.iter().enumerate() {
        let w = &v.data[j * k..(j + 1) * k];
        let (p, r) = parts(l);
        if r.is_zero() {
            let e = f("exp", &(l * t));
            o.extend(w.iter().map(|x| x * &e));
        } else if !split(&r.terms()[0]).0.is_neg() {
            let (e, wt) = (f("exp", &(p * t)), r * t);
            let (cs, sn) = (f("cos", &wt), f("sin", &wt));
            let uv: Vec<(S, S)> = w.iter().map(parts).collect();
            o.extend(uv.iter().map(|(x, y)| poly::expand(&(&e * (x * &cs - y * &sn)))));
            o.extend(uv.iter().map(|(x, y)| poly::expand(&(&e * (x * &sn + y * &cs)))));
        }
    }
    (o.len() == k * k).then(|| Arr::new(vec![k, k], o))
}
/// Real and imaginary part, taking all symbols for real.
fn parts(e: &S) -> (S, S) {
    let part = |g: fn(Cx) -> Re| add(poly::expand(e).terms().iter().map(|t| { let (c, r) = split(t); cx(Cx { re: g(c), im: Re::Q(Rat::zero()) }) * r }).collect());
    (part(|c| c.re), part(|c| c.im))
}
/// exp(A*t)
pub fn matrix_exp(a: &matrix::Mat, t: &S) -> Option<matrix::Mat> {
    let k = matrix::square(a).ok()?;
    // F(t)*F(0)^-1
    if let Some(m) = fundamental(a, t) {
        let zero = [(t.clone(), n(0))];
        let i = matrix::inv(&Arr::new(m.dims.clone(), m.data.iter().map(|e| subs(e, &zero)).collect())).ok()?;
        let r = matrix::times(&m, &i).ok()?;
        return Some(Arr::new(r.dims, r.data.iter().map(|e| simplify::light(&poly::expand(e))).collect()));
    }
    let ev = matrix::eigenvalues(a).ok()?;
    let mut sum = vec![n(0); k * k];
    let mut p = matrix::eye(k);
    let mut r = n(0);
    for (i, l) in ev.iter().enumerate() {
        // r' = l r + (previous r)
        r = if i == 0 { f("exp", &(l * t)) } else {
            let e = simplify::light(&poly::expand(&(&r * f("exp", &(-l * t)))));
            let g = int::integrate(&e, t)?;
            let g = &g - subs(&g, &[(t.clone(), n(0))]);
            simplify::light(&poly::expand(&(g * f("exp", &(l * t)))))
        };
        sum.iter_mut().zip(&p.data).for_each(|(s, x)| *s = &*s + &r * x);
        let mut m = a.clone();
        (0..k).for_each(|j| m.data[j * (k + 1)] = &m.data[j * (k + 1)] - l);
        p = matrix::times(&p, &m).ok()?;
        p.data.iter_mut().for_each(|x| *x = simplify::light(x));
    }
    let real = |e: &S| {
        let e = poly::expand(e);
        if e.any(&mut |k| matches!(&**k, Sx::Num(c) if !c.is_real())) {
            // Conjugate exponentials add up to sines and cosines.
            let s = simplify::rewrite(&simplify::expand_fun(&e), "sincos");
            simplify::light(&poly::expand(&s))
        } else {
            simplify::light(&e)
        }
    };
    Some(Arr::new(vec![k, k], sum.iter().map(real).collect()))
}
