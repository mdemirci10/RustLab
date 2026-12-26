//! Numerical values of expressions, with any number of digits and quickly in doubles.
use super::*;

fn fl(x: i64, p: u32) -> Cx {
    Cx::flt(Flt::int(x, p), Flt::int(0, p))
}
fn re(x: Flt) -> Cx {
    Cx { re: F(x), im: Q(Rat::zero()) }
}
fn sub(a: &Cx, b: &Cx) -> Cx {
    a.add(&b.neg())
}
fn is_flt(c: &Cx, p: u32) -> Cx {
    Cx { re: F(c.re.flt(p)), im: if c.im.is_zero() { Q(Rat::zero()) } else { F(c.im.flt(p)) } }
}
/// Fewest digits among floating-point numbers, or the current setting.
pub fn precision(v: &[&Cx]) -> u32 {
    v.iter().flat_map(|c| [&c.re, &c.im]).filter_map(|r| if let F(f) = r { Some(f.p) } else { None }).min().unwrap_or(digits())
}
fn abs(z: &Cx, p: u32) -> Flt {
    let (a, b) = (z.re.flt(p), z.im.flt(p));
    if b.is_zero() { a.abs() } else { (&(&a * &a) + &(&b * &b)).sqrt() }
}
fn atan2(y: &Flt, x: &Flt, p: u32) -> Flt {
    let pi = Flt::pi(p);
    if x.is_zero() {
        return if y.is_zero() { Flt::int(0, p) } else if y.is_neg() { -&pi.scale(-1) } else { pi.scale(-1) };
    }
    let a = (y / x).atan();
    if !x.is_neg() { a } else if y.is_neg() { &a - &pi } else { &a + &pi }
}
fn exp(z: &Cx, p: u32) -> Option<Cx> {
    let r = z.re.flt(p).exp()?;
    if z.is_real() {
        return Some(re(r));
    }
    let (s, c) = z.im.flt(p).sin_cos();
    Some(Cx::flt(&r * &c, &r * &s))
}
fn log(z: &Cx, p: u32) -> Option<Cx> {
    if z.is_zero() {
        return None;
    }
    if z.is_real() && !z.re.is_neg() {
        return Some(re(z.re.flt(p).ln()));
    }
    Some(Cx::flt(abs(z, p).ln(), atan2(&z.im.flt(p), &z.re.flt(p), p)))
}
fn sqrt(z: &Cx, p: u32) -> Cx {
    let a = z.re.flt(p);
    if z.is_real() {
        return if a.is_neg() { Cx::flt(Flt::int(0, p), a.abs().sqrt()) } else { re(a.sqrt()) };
    }
    let m = abs(z, p);
    let (u, v) = ((&m + &a).scale(-1).sqrt(), (&m - &a).scale(-1).sqrt());
    Cx::flt(u, if z.im.is_neg() { -&v } else { v })
}
pub fn cpow(x: &Cx, y: &Cx, p: u32) -> Option<Cx> {
    let w = p + 10;
    let (x, y) = (is_flt(x, w), if y.exact() { y.clone() } else { is_flt(y, w) });
    if x.is_zero() {
        return if y.re.is_neg() || y.is_zero() { None } else { Some(re(Flt::int(0, p))) };
    }
    let k = match &y.re { Q(r) if y.is_real() => r.small(), F(f) if y.is_real() => f.rat().small(), _ => None };
    let r = match k {
        Some(k) if k.abs() < 1 << 24 => x.powi(k),
        _ if y.is_real() && matches!(&y.re, Q(r) if *r == Rat::of(1, 2)) => sqrt(&x, w),
        _ => exp(&log(&x, w)?.mul(&is_flt(&y, w)), w)?,
    };
    Some(is_flt(&r, p))
}
fn i_times(z: &Cx) -> Cx {
    Cx { re: z.im.neg(), im: z.re.clone() }
}
fn sin_cos(z: &Cx, p: u32) -> Option<(Cx, Cx)> {
    if z.is_real() {
        let (s, c) = z.re.flt(p).sin_cos();
        return Some((re(s), re(c)));
    }
    let (a, b) = (exp(&i_times(z), p)?, exp(&i_times(z).neg(), p)?);
    let half = Cx::real(Rat::of(1, 2));
    Some((i_times(&sub(&a, &b).mul(&half)).neg(), a.add(&b).mul(&half)))
}
/// Sum t0 + t1 + ... where `next(k, t)` gives the term after `t` and the value to add.
fn series(t0: Cx, s0: Cx, p: u32, mut next: impl FnMut(i64, &Cx) -> (Cx, Cx)) -> Option<Cx> {
    let (mut t, mut s) = (t0, s0);
    for k in 1..20_000 {
        let (n, a) = next(k, &t);
        let m = abs(&a, p).mag().max(abs(&n, p).mag());
        s = s.add(&a);
        t = n;
        if m < -(p as i64 * 10 / 3 + 10) {
            return Some(s);
        }
        if k % 64 == 0 && late() {
            return None;
        }
    }
    None
}
pub fn euler(p: u32) -> Flt {
    thread_local!(static C: RefCell<Option<Flt>> = const { RefCell::new(None) });
    if let Some(f) = C.with_borrow(|c| c.clone()).filter(|f| f.p >= p) {
        return f.with(p);
    }
    // Brent and McMillan
    let w = p + 15;
    let m = w as i64 * 6 / 10 + 5;
    let m2 = Flt::int(m * m, w);
    let (mut t, mut h, mut u, mut v) = (Flt::int(1, w), Flt::int(0, w), Flt::int(0, w), Flt::int(1, w));
    for k in 1..m * 5 {
        t = &(&t * &m2) / &Flt::int(k * k, w);
        h = &h + &(&Flt::int(1, w) / &Flt::int(k, w));
        u = &u + &(&t * &h);
        v = &v + &t;
    }
    let r = &(&u / &v) - &Flt::int(m, w).ln();
    C.with_borrow_mut(|c| *c = Some(r.with(p)));
    r.with(p)
}
fn gamma(z: &Cx, p: u32) -> Option<Cx> {
    let w = p + 25;
    let mut z = is_flt(z, w);
    let mut d = fl(1, w);
    // Move the argument to the right, where the series converges well.
    let mut k = 0;
    while z.re.to_f64() < 2.0 {
        if z.is_zero() || k > 3000 {
            return None;
        }
        d = d.mul(&z);
        z = z.add(&fl(1, w));
        k += 1;
    }
    if z.re.to_f64() > 1e5 {
        return None;
    }
    let big = (w as f64 * 2.4 + 2.0 * abs(&z, 20).to_f64()) as i64 + 10;
    let x = fl(big, w);
    let first = z.inv();
    let (mut t, mut s) = (first.clone(), first);
    for k in 1..big * 20 {
        t = t.mul(&x).mul(&z.add(&fl(k, w)).inv());
        s = s.add(&t);
        if k > big && abs(&t, w).mag() < abs(&s, w).mag() - w as i64 * 10 / 3 {
            break;
        }
    }
    let r = exp(&z.mul(&log(&x, w)?).add(&x.neg()), w)?.mul(&s);
    if d.is_zero() { None } else { Some(r.mul(&d.inv())) }
}
fn erf(z: &Cx, p: u32) -> Option<Cx> {
    let m = abs(z, p).to_f64();
    if z.is_real() && m * m > p as f64 * 2.4 + 5.0 {
        return Some(fl(if z.re.is_neg() { -1 } else { 1 }, p));
    }
    if m > 60.0 {
        return None;
    }
    let w = p + 10 + (m * m) as u32;
    let z = is_flt(z, w);
    let z2 = z.mul(&z).neg();
    let s = series(z.clone(), z, w, |k, t| {
        let t = t.mul(&z2).mul(&Cx::real(Rat::of(1, k)));
        let a = t.mul(&Cx::real(Rat::of(1, 2 * k + 1)));
        (t, a)
    })?;
    Some(s.mul(&re(&Flt::int(2, w) / &Flt::pi(w).sqrt())))
}
/// Digamma function: shifted to the right, then the asymptotic series.
fn psi(z: &Cx, p: u32) -> Option<Cx> {
    let w = p + 10;
    let (mut z, mut d) = (is_flt(z, w), fl(0, w));
    let mut k = 0;
    while z.re.to_f64() < w as f64 {
        if z.is_zero() || k > 5000 {
            return None;
        }
        d = sub(&d, &z.inv());
        z = z.add(&fl(1, w));
        k += 1;
    }
    let mut s = sub(&log(&z, w)?, &z.mul(&fl(2, w)).inv());
    let z2 = z.mul(&z).inv();
    let (mut t, mut b) = (fl(1, w), vec![Rat::one()]);
    for m in 1..w as i64 {
        // Bernoulli numbers
        let (mut c, mut a) = (Rat::one(), Rat::zero());
        for (k, x) in b.iter().enumerate() {
            a = &a + &(&c * x);
            c = &c * &Rat::of(m + 1 - k as i64, k as i64 + 1);
        }
        b.push(&a * &Rat::of(-1, m + 1));
        if m % 2 == 0 {
            t = t.mul(&z2);
            let x = t.mul(&Cx::real(&b[m as usize] * &Rat::of(1, m)));
            s = sub(&s, &x);
            if abs(&x, 20).mag() < -(w as i64) * 10 / 3 {
                break;
            }
        }
    }
    Some(s.add(&d))
}
/// Sum of z^k/(k k!), the common part of the exponential integrals.
fn ein(z: &Cx, w: u32) -> Option<Cx> {
    series(fl(1, w), fl(0, w), w, |k, t| {
        let t = t.mul(z).mul(&Cx::real(Rat::of(1, k)));
        let a = t.mul(&Cx::real(Rat::of(1, k)));
        (t, a)
    })
}

/// Value of a one-argument function.
pub fn fun_num(name: &str, z: &Cx, p: u32) -> Option<Cx> {
    let w = p + 12;
    let one = fl(1, w);
    let two = fl(2, w);
    let zf = is_flt(z, w);
    let real = zf.is_real();
    let small = |lim: f64| abs(&zf, 20).to_f64() < lim;
    let r = match name {
        "exp" => exp(&zf, w)?,
        "log" => log(&zf, w)?,
        "sqrt" => sqrt(&zf, w),
        "sin" => sin_cos(&zf, w)?.0,
        "cos" => sin_cos(&zf, w)?.1,
        "tan" | "cot" => {
            let (s, c) = sin_cos(&zf, w)?;
            let (a, b) = if name == "tan" { (s, c) } else { (c, s) };
            if b.is_zero() {
                return None;
            }
            a.mul(&b.inv())
        }
        "sinh" | "cosh" | "tanh" | "coth" => {
            if real && !small(1e4) && name == "tanh" {
                return Some(fl(if zf.re.is_neg() { -1 } else { 1 }, p));
            }
            let w2 = w + 20;
            let (a, b) = (exp(&is_flt(&zf, w2), w2)?, exp(&is_flt(&zf, w2).neg(), w2)?);
            let (s, c) = (sub(&a, &b), a.add(&b));
            match name {
                "sinh" => s.mul(&two.inv()),
                "cosh" => c.mul(&two.inv()),
                _ if s.is_zero() && name == "coth" => return None,
                "tanh" => s.mul(&c.inv()),
                _ => c.mul(&s.inv()),
            }
        }
        "asin" | "acos" => {
            let s = if real && abs(&zf, w) <= Flt::int(1, w) {
                let x = zf.re.flt(w);
                re(atan2(&x, &(&Flt::int(1, w) - &(&x * &x)).sqrt(), w))
            } else {
                i_times(&log(&i_times(&zf).add(&sqrt(&sub(&one, &zf.mul(&zf)), w)), w)?).neg()
            };
            if name == "asin" { s } else { sub(&re(Flt::pi(w).scale(-1)), &s) }
        }
        "atan" if real => re(zf.re.flt(w).atan()),
        "atan" => i_times(&sub(&log(&sub(&one, &i_times(&zf)), w)?, &log(&one.add(&i_times(&zf)), w)?)).mul(&two.inv()),
        "asinh" => {
            if zf.is_zero() {
                return Some(fl(0, p));
            }
            // Use the odd symmetry to avoid cancellation.
            let neg = zf.re.is_neg();
            let x = if neg { zf.neg() } else { zf.clone() };
            let r = log(&x.add(&sqrt(&x.mul(&x).add(&one), w)), w)?;
            if neg { r.neg() } else { r }
        }
        "acosh" => log(&zf.add(&sqrt(&sub(&zf, &one), w).mul(&sqrt(&zf.add(&one), w))), w)?,
        "atanh" => sub(&log(&one.add(&zf), w)?, &log(&sub(&one, &zf), w)?).mul(&two.inv()),
        "abs" => re(abs(&zf, w)),
        "sign" => if zf.is_zero() { zf } else { zf.mul(&re(abs(&zf, w)).inv()) },
        "real" => Cx { re: zf.re, im: Q(Rat::zero()) },
        "imag" => Cx { re: F(zf.im.flt(w)), im: Q(Rat::zero()) },
        "conj" => zf.conj(),
        "gamma" => gamma(&zf, w)?,
        "factorial" => gamma(&zf.add(&one), w)?,
        "erf" => erf(&zf, w)?,
        "erfc" => {
            let m = abs(&zf, 20).to_f64();
            let more = w + (m * m * 0.44) as u32;
            sub(&fl(1, more), &erf(&is_flt(z, more), more)?)
        }
        "erfi" => i_times(&erf(&i_times(&zf), w)?).neg(),
        "sinint" if small(300.0) => {
            let g = w + (abs(&zf, 20).to_f64() / 2.3) as u32;
            let z = is_flt(&zf, g);
            let z2 = z.mul(&z).neg();
            series(z.clone(), z, g, |k, t| {
                let t = t.mul(&z2).mul(&Cx::real(Rat::of(1, 2 * k * (2 * k + 1))));
                let a = t.mul(&Cx::real(Rat::of(1, 2 * k + 1)));
                (t, a)
            })?
        }
        "cosint" if small(300.0) => {
            let g = w + (abs(&zf, 20).to_f64() / 2.3) as u32;
            let z = is_flt(&zf, g);
            let z2 = z.mul(&z).neg();
            let s = series(fl(1, g), fl(0, g), g, |k, t| {
                let t = t.mul(&z2).mul(&Cx::real(Rat::of(1, 2 * k * (2 * k - 1))));
                let a = t.mul(&Cx::real(Rat::of(1, 2 * k)));
                (t, a)
            })?;
            s.add(&re(euler(g))).add(&log(&z, g)?)
        }
        "ei" if small(300.0) => {
            let g = w + (abs(&zf, 20).to_f64() / 1.1) as u32;
            let z = is_flt(&zf, g);
            let l = if z.is_real() { re(abs(&z, g).ln()) } else { log(&z, g)? };
            ein(&z, g)?.add(&re(euler(g))).add(&l)
        }
        "logint" => fun_num("ei", &log(&zf, w)?, w)?,
        "fresnels" | "fresnelc" if small(20.0) => {
            let m = abs(&zf, 20).to_f64();
            let g = w + (m * m * 0.7) as u32;
            let z = is_flt(&zf, g);
            let h = re(Flt::pi(g).scale(-1)).mul(&z).mul(&z);
            let h2 = h.mul(&h).neg();
            let s = (name == "fresnels") as i64;
            let t0 = if s == 1 { z.mul(&h) } else { z.clone() };
            let s0 = t0.mul(&Cx::real(Rat::of(1, 1 + 2 * s)));
            series(t0, s0, g, |k, t| {
                let j = 2 * k + s;
                let t = t.mul(&h2).mul(&Cx::real(Rat::of(1, j * (j - 1))));
                let a = t.mul(&Cx::real(Rat::of(1, 2 * j + 1)));
                (t, a)
            })?
        }
        "psi" => psi(&zf, w)?,
        "lambertw" => lambert(0, &zf, w)?,
        "zeta" if real && zf.re.to_f64() > 0.0 => {
            // Borwein's alternating series
            let s = zf.re.flt(w);
            let m = w as i64 * 13 / 10 + 5;
            let mut d = vec![Rat::zero()];
            let mut t = Rat::one();
            for i in 0..=m {
                if i > 0 {
                    t = &t * &Rat::of(4 * (m + i - 1) * (m - i + 1), (2 * i) * (2 * i - 1));
                }
                let l = d[d.len() - 1].clone();
                d.push(&l + &t);
            }
            let dn = d[d.len() - 1].clone();
            let mut sum = Flt::int(0, w);
            for k in 0..m {
                let c = Flt::from_rat(&(&d[k as usize + 1] - &dn), w);
                let q = &c / &(&s * &Flt::int(k + 1, w).ln()).exp()?;
                sum = if k % 2 == 0 { &sum + &q } else { &sum - &q };
            }
            let c = &Flt::int(1, w) - &(&(&Flt::int(1, w) - &s) * &Flt::int(2, w).ln()).exp()?;
            if c.is_zero() {
                return None;
            }
            re(-&(&sum / &(&Flt::from_rat(&dn, w) * &c)))
        }
        "heaviside" if real => re(if zf.is_zero() { Flt::from_rat(&Rat::of(1, 2), p) } else { Flt::int(!zf.re.is_neg() as i64, p) }),
        "dirac" if !zf.is_zero() => fl(0, p),
        "floor" | "ceil" | "round" | "fix" if real => {
            let r = zf.re.flt(w).rat();
            let e = fun(name, vec![rat(r)]);
            return Some(is_flt(e.cx()?, p));
        }
        _ => return None,
    };
    Some(is_flt(&r, p))
}
/// The same number carried with more digits.
fn widen(c: &Cx, w: u32) -> Cx {
    let up = |r: &Re| match r { F(f) => F(f.with(w)), Q(_) => F(r.flt(w)) };
    Cx { re: up(&c.re), im: if c.im.is_zero() { Q(Rat::zero()) } else { up(&c.im) } }
}
/// J or I (`up`) of order v from the series, with w digits.
fn bessel_series(v: &Cx, z: &Cx, up: bool, w: u32) -> Option<Cx> {
    let half = z.mul(&fl(2, w).inv());
    let sq = half.mul(&half);
    let sq = if up { sq } else { sq.neg() };
    let one = fl(1, w);
    let g = gamma(&v.add(&one), w)?;
    let s = series(one.clone(), one, w, |k, t| {
        let t = t.mul(&sq).mul(&fl(k, w).mul(&v.add(&fl(k, w))).inv());
        (t.clone(), t)
    })?;
    Some(cpow(&half, v, w)?.mul(&g.inv()).mul(&s))
}
fn bessel(f: &str, v: &Cx, z: &Cx, p: u32) -> Option<Cx> {
    let size = abs(z, 20).to_f64();
    if size > 2000.0 || abs(v, 20).to_f64() > 1000.0 {
        return None;
    }
    let (up, second) = (matches!(f, "besseli" | "besselk"), matches!(f, "bessely" | "besselk"));
    // Digits that cancel: in the series and, for the second kind, between two of them.
    let mut w = p + 20 + (size * if f == "besselk" { 0.9 } else { 0.45 }) as u32;
    let whole = if v.im.is_zero() { let r = v.re.to_f64(); (r.fract().abs() < 1e-12).then_some(r as i64) } else { None };
    if z.is_zero() {
        return match (second, whole) { (false, Some(0)) => Some(fl(1, p)), (false, _) if v.re.to_f64() > 0.0 => Some(fl(0, p)), _ => None };
    }
    if !second {
        // The orders n and -n differ only in the sign.
        return match whole {
            Some(k) if k < 0 => { let r = bessel_series(&fl(-k, w), &widen(z, w), up, w)?; Some(if up || k % 2 == 0 { r } else { r.neg() }) }
            _ => bessel_series(&widen(v, w), &widen(z, w), up, w),
        };
    }
    let mut v = v.clone();
    if let Some(k) = whole {
        // Whole orders are the limit of others: a small step costs its digits twice, near the poles of gamma and in the quotient.
        let step = p + 10;
        w += 2 * step + 5;
        v = fl(k, w).add(&cpow(&fl(10, w), &fl(-(step as i64), w), w)?);
    }
    let (v, z) = (widen(&v, w), widen(z, w));
    let (a, b) = (bessel_series(&v, &z, up, w)?, bessel_series(&v.neg(), &z, up, w)?);
    let pi = re(Flt::pi(w));
    let (s, c) = sin_cos(&v.mul(&pi), w)?;
    let s = s.inv();
    Some(if up { sub(&b, &a).mul(&s).mul(&pi).mul(&fl(2, w).inv()) } else { sub(&a.mul(&c), &b).mul(&s) })
}
/// Airy functions Ai, Ai', Bi and Bi' for kinds 0 to 3.
fn airy(kind: i64, z: &Cx, p: u32) -> Option<Cx> {
    let size = abs(z, 20).to_f64();
    if size > 400.0 {
        return None;
    }
    let w = p + 20 + (size.powf(1.5) * 0.6) as u32;
    let z = widen(z, w);
    let cube = z.mul(&z).mul(&z);
    let slope = kind % 2 == 1;
    // f = 1 + z^3/(2*3) + ..., g = z + z^4/(3*4) + ..., or their derivatives.
    let sum = |first: i64| -> Option<Cx> {
        let start = match (first, slope) { (0, false) | (1, true) => fl(1, w), (0, true) => z.mul(&z).mul(&fl(2, w).inv()), _ => z.clone() };
        let off = if first == 0 && slope { 1 } else { 0 };
        if start.is_zero() {
            return Some(start);
        }
        series(start.clone(), start, w, |k, t| {
            // The power of z in the term of the function itself.
            let m = 3 * (k + off) + first;
            let mut t = t.mul(&cube).mul(&fl((m - 1) * m, w).inv());
            if slope {
                t = t.mul(&fl(m, w)).mul(&fl(m - 3, w).inv());
            }
            (t.clone(), t)
        })
    };
    let third = |k: i64| fl(k, w).mul(&fl(3, w).inv());
    let c1 = cpow(&fl(3, w), &third(2), w)?.mul(&gamma(&third(2), w)?).inv();
    let c2 = cpow(&fl(3, w), &third(1), w)?.mul(&gamma(&third(1), w)?).inv();
    let (a, b) = (sum(0)?.mul(&c1), sum(1)?.mul(&c2));
    Some(if kind < 2 { sub(&a, &b) } else { a.add(&b).mul(&sqrt(&fl(3, w), w)) })
}
fn lambert(branch: i64, z: &Cx, p: u32) -> Option<Cx> {
    if z.is_zero() {
        return (branch == 0).then(|| fl(0, p));
    }
    let x = z.re.to_f64();
    if !z.is_real() || x < -0.36787944117144233 || branch == -1 && x >= 0.0 || !(-1..=0).contains(&branch) {
        return None;
    }
    let mut w = if branch == -1 {
        let l = (-x).ln();
        if x < -0.25 { -1.0 - (2.0 * (1.0 + std::f64::consts::E * x)).max(0.0).sqrt() } else { l - (-l).ln() }
    } else if x < -0.25 {
        -1.0 + (2.0 * (1.0 + std::f64::consts::E * x)).max(0.0).sqrt()
    } else if x < 3.0 {
        x.ln_1p() * 0.8
    } else {
        x.ln() - x.ln().ln()
    };
    for _ in 0..50 {
        let e = w.exp();
        let f = w * e - x;
        w -= f / (e * (w + 1.0) - (w + 2.0) * f / (2.0 * w + 2.0));
    }
    if !w.is_finite() {
        return None;
    }
    let mut w = Flt::from_f64(w, p);
    let x = z.re.flt(p);
    for _ in 0..12 {
        let e = w.exp()?;
        let d = &e * &(&w + &Flt::int(1, p));
        if d.is_zero() {
            break;
        }
        let s = &(&(&w * &e) - &x) / &d;
        w = &w - &s;
        if s.mag() < w.mag() - p as i64 * 10 / 3 {
            break;
        }
    }
    Some(re(w))
}
/// All roots of a polynomial given by its coefficients, lowest first: real ones first.
pub fn poly_roots(c: &[Cx], p: u32) -> Option<Vec<Cx>> {
    let nd = c.len().checked_sub(1).filter(|d| *d > 0)?;
    let lead = c[nd].c64();
    let l2 = lead.0 * lead.0 + lead.1 * lead.1;
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    let a: Vec<(f64, f64)> = c.iter().map(|x| { let v = mul(x.c64(), (lead.0, -lead.1)); (v.0 / l2, v.1 / l2) }).collect();
    if a.iter().any(|x| !x.0.is_finite() || !x.1.is_finite()) {
        return None;
    }
    let r = 1.0 + a[..nd].iter().map(|x| x.0.hypot(x.1)).fold(0.0, f64::max).min(1e6);
    let r = r.min(2.0 * a[..nd].iter().enumerate().map(|(i, x)| x.0.hypot(x.1).powf(1.0 / (nd - i) as f64)).fold(1e-3, f64::max));
    let mut z: Vec<(f64, f64)> = (0..nd).map(|k| { let t = 0.4 + 2.0 * std::f64::consts::PI * k as f64 / nd as f64; (r * t.cos() * 0.7, r * t.sin() * 0.7) }).collect();
    // Durand and Kerner in doubles, then Newton with all digits.
    for _ in 0..2000 {
        let mut change = 0f64;
        for k in 0..nd {
            let v = a.iter().rev().fold((0.0, 0.0), |s, x| { let m = mul(s, z[k]); (m.0 + x.0, m.1 + x.1) });
            let d = (0..nd).filter(|j| *j != k).fold((1.0, 0.0), |d, j| mul(d, (z[k].0 - z[j].0, z[k].1 - z[j].1)));
            let m = d.0 * d.0 + d.1 * d.1;
            if m == 0.0 {
                z[k].0 += 1e-6;
                continue;
            }
            let s = mul(v, (d.0 / m, -d.1 / m));
            z[k] = (z[k].0 - s.0, z[k].1 - s.1);
            change = change.max(s.0.hypot(s.1) / (1e-30 + z[k].0.hypot(z[k].1)).max(1e-10));
        }
        if change < 1e-15 {
            break;
        }
    }
    let w = p + 10;
    let cw: Vec<Cx> = c.iter().map(|x| is_flt(x, w)).collect();
    let real = c.iter().all(|x| x.is_real());
    let mut o = vec![];
    for z in z {
        if !z.0.is_finite() || !z.1.is_finite() {
            return None;
        }
        let mut x = Cx::flt(Flt::from_f64(z.0, w), Flt::from_f64(z.1, w));
        for _ in 0..60 {
            let (mut v, mut d) = (fl(0, w), fl(0, w));
            for k in cw.iter().rev() {
                d = d.mul(&x).add(&v);
                v = v.mul(&x).add(k);
            }
            if d.is_zero() || v.is_zero() {
                break;
            }
            let s = v.mul(&d.inv());
            x = sub(&x, &s);
            if abs(&s, w).mag() < abs(&x, w).mag() - w as i64 * 3 {
                break;
            }
        }
        let (a, b) = (x.re.flt(w).mag(), x.im.flt(w).mag());
        if real && b < a.max(-8) - p as i64 * 5 / 2 {
            x.im = Q(Rat::zero());
        }
        o.push(is_flt(&x, p));
    }
    o.sort_by(|a, b| (!a.is_real()).cmp(&!b.is_real()).then_with(|| {
        let (x, y) = (a.c64(), b.c64());
        if (x.0 - y.0).abs() < 1e-12 * (1.0 + x.0.abs()) { x.1.abs().total_cmp(&y.1.abs()).then(x.1.total_cmp(&y.1)) } else { x.0.total_cmp(&y.0) }
    }));
    Some(o)
}

/// Value of an expression without free variables.
pub fn number(e: &S, p: u32) -> Option<Cx> {
    let r = at(e, &[], p + 10)?;
    // What is left of cancelled parts is not part of the result.
    let (a, b) = (r.re.flt(p).mag(), r.im.flt(p).mag());
    let lim = p as i64 * 3;
    let r = if a - b > lim { Cx { re: r.re, im: Q(Rat::zero()) } } else if b - a > lim { Cx { re: Q(Rat::zero()), im: r.im } } else { r };
    Some(is_flt(&r, p))
}
/// Value with numbers put for variables.
pub fn at(e: &S, env: &[(S, Cx)], p: u32) -> Option<Cx> {
    if let Some(v) = env.iter().find(|v| v.0 == *e) {
        return Some(v.1.clone());
    }
    let fin = |c: Cx| Some(c);
    match &**e {
        Sx::Num(c) => fin(is_flt(c, p)),
        Sx::Const(K::Pi) => fin(re(Flt::pi(p))),
        Sx::Const(K::Euler) => fin(re(euler(p))),
        Sx::Const(_) | Sx::Var(_) | Sx::Lam(..) => None,
        Sx::Add(v) => v.iter().try_fold(fl(0, p), |a, x| Some(a.add(&at(x, env, p)?))),
        Sx::Mul(v) => v.iter().try_fold(fl(1, p), |a, x| Some(a.mul(&at(x, env, p)?))),
        Sx::Pow(b, k) => match k.cx() {
            Some(k) => cpow(&at(b, env, p)?, k, p),
            None => cpow(&at(b, env, p)?, &at(k, env, p)?, p),
        },
        Sx::Rel(o, a, b) => {
            let (x, y) = (at(a, env, p)?, at(b, env, p)?);
            let d = x.re.flt(p).cmp(&y.re.flt(p));
            let same = d.is_eq() && x.im.flt(p) == y.im.flt(p);
            Some(fl(match o { Rl::Eq => same, Rl::Ne => !same, Rl::Lt => d.is_lt(), Rl::Le => d.is_le() } as i64, p))
        }
        Sx::Fun(f, a) => match (&**f, &a[..]) {
            ("piecewise", _) => {
                for c in a.chunks(2) {
                    if c.len() == 1 {
                        return at(&c[0], env, p);
                    }
                    if !at(&c[0], env, p)?.is_zero() {
                        return at(&c[1], env, p);
                    }
                }
                None
            }
            ("and", _) => Some(fl(a.iter().map(|x| at(x, env, p)).collect::<Option<Vec<_>>>()?.iter().all(|c| !c.is_zero()) as i64, p)),
            ("or", _) => Some(fl(a.iter().map(|x| at(x, env, p)).collect::<Option<Vec<_>>>()?.iter().any(|c| !c.is_zero()) as i64, p)),
            ("not", [x]) => Some(fl(at(x, env, p)?.is_zero() as i64, p)),
            ("root", [g, z, k]) => {
                let c = poly::coeffs_in(g, z)?.iter().map(|c| at(c, env, p)).collect::<Option<Vec<_>>>()?;
                poly_roots(&c, p)?.get((k.int()? - 1) as usize).cloned()
            }
            ("symsum" | "symprod", [g, k, a, b]) => {
                let (a, b) = (a.int()?, b.int()?);
                let sum = &**f == "symsum";
                if b - a > 100_000 {
                    return None;
                }
                let mut env = env.to_vec();
                env.insert(0, (k.clone(), fl(0, p)));
                (a..=b).try_fold(fl(!sum as i64, p), |s, i| {
                    env[0].1 = fl(i, p);
                    let x = at(g, &env, p).filter(|_| !late())?;
                    Some(if sum { s.add(&x) } else { s.mul(&x) })
                })
            }
            ("int", [g, x, a, b]) if env.is_empty() => {
                let r = quad(g, x, a, b)?;
                Some(Cx::flt(Flt::from_f64(r.0, p), Flt::from_f64(r.1, p)))
            }
            ("atan2", [y, x]) => {
                let (y, x) = (at(y, env, p)?, at(x, env, p)?);
                Some(re(atan2(&y.re.flt(p), &x.re.flt(p), p)))
            }
            ("mod", [x, y]) => {
                let (x, y) = (at(x, env, p)?, at(y, env, p)?);
                if y.is_zero() {
                    return Some(x);
                }
                let k = fun_num("floor", &x.mul(&y.inv()), p)?;
                Some(sub(&x, &y.mul(&k)))
            }
            ("lambertw", [k, x]) => lambert(k.int()?, &at(x, env, p)?, p),
            (f @ ("besselj" | "bessely" | "besseli" | "besselk"), [k, x]) => bessel(f, &at(k, env, p + 5)?, &at(x, env, p + 5)?, p),
            ("airy", [k, x]) => airy(k.int()?, &at(x, env, p + 5)?, p),
            ("symtrue", []) => Some(fl(1, p)),
            ("symfalse", []) => Some(fl(0, p)),
            (f, [x]) => {
                let x = at(x, env, p)?;
                fun_num(f, &x, p)
            }
            _ => None,
        },
    }
}
/// Replace what has a numeric value by it, as `vpa` does.
pub fn vpa(e: &S, p: u32) -> S {
    if !has_var(e) {
        if let Some(c) = number(e, p) {
            return cx(c);
        }
    }
    match &**e {
        Sx::Num(c) => cx(is_flt(c, p)),
        // Integer exponents stay exact.
        Sx::Pow(b, k) if k.int().is_some() => pow(&vpa(b, p), k),
        Sx::Fun(f, _) if matches!(&**f, "root" | "diff") => e.clone(),
        _ => e.map(&mut |x| vpa(x, p)),
    }
}

// ---- doubles ----

type C = (f64, f64);
fn cmul(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
fn cdiv(a: C, b: C) -> C {
    let m = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / m, (a.1 * b.0 - a.0 * b.1) / m)
}
fn cexp(z: C) -> C {
    let r = z.0.exp();
    if z.1 == 0.0 { (r, 0.0) } else { (r * z.1.cos(), r * z.1.sin()) }
}
fn clog(z: C) -> C {
    (z.0.hypot(z.1).ln(), if z.1 == 0.0 { if z.0 < 0.0 { std::f64::consts::PI } else { 0.0 } } else { z.1.atan2(z.0) })
}
/// Value in double precision with `x` = `v`; None where a function has no fast version.
pub fn fast(e: &S, x: &S, v: C) -> Option<C> {
    if e == x {
        return Some(v);
    }
    match &**e {
        Sx::Num(c) => Some(c.c64()),
        Sx::Const(K::Pi) => Some((std::f64::consts::PI, 0.0)),
        Sx::Add(w) => w.iter().try_fold((0.0, 0.0), |a, t| { let b = fast(t, x, v)?; Some((a.0 + b.0, a.1 + b.1)) }),
        Sx::Mul(w) => w.iter().try_fold((1.0, 0.0), |a, t| Some(cmul(a, fast(t, x, v)?))),
        Sx::Pow(b, k) => {
            let b = fast(b, x, v)?;
            if let Some(k) = k.int().filter(|k| k.abs() < 1000) {
                let mut r = (1.0, 0.0);
                if b.1 == 0.0 {
                    return Some((b.0.powi(k as i32), 0.0));
                }
                (0..k.abs()).for_each(|_| r = cmul(r, b));
                return Some(if k < 0 { cdiv((1.0, 0.0), r) } else { r });
            }
            let k = fast(k, x, v)?;
            if b.1 == 0.0 && k.1 == 0.0 && b.0 >= 0.0 {
                return Some((b.0.powf(k.0), 0.0));
            }
            if b == (0.0, 0.0) {
                return Some(b);
            }
            Some(cexp(cmul(clog(b), k)))
        }
        Sx::Fun(f, a) if a.len() == 1 => {
            let z = fast(&a[0], x, v)?;
            if z.1 == 0.0 {
                let r = z.0;
                let y = match &**f {
                    "exp" => r.exp(),
                    "sin" => r.sin(),
                    "cos" => r.cos(),
                    "tan" => r.tan(),
                    "sinh" => r.sinh(),
                    "cosh" => r.cosh(),
                    "tanh" => r.tanh(),
                    "atan" => r.atan(),
                    "asinh" => r.asinh(),
                    "asin" if r.abs() <= 1.0 => r.asin(),
                    "acos" if r.abs() <= 1.0 => r.acos(),
                    "acosh" if r >= 1.0 => r.acosh(),
                    "atanh" if r.abs() < 1.0 => r.atanh(),
                    "log" => return Some(clog(z)),
                    "abs" => r.abs(),
                    "sign" => if r == 0.0 { 0.0 } else { r.signum() },
                    "heaviside" => if r == 0.0 { 0.5 } else { (r > 0.0) as u8 as f64 },
                    "floor" => r.floor(),
                    _ => f64::NAN,
                };
                if !y.is_nan() {
                    return Some((y, 0.0));
                }
            } else if &**f == "exp" {
                return Some(cexp(z));
            } else if &**f == "log" {
                return Some(clog(z));
            }
            if !z.0.is_finite() || !z.1.is_finite() {
                return None;
            }
            let c = Cx::flt(Flt::from_f64(z.0, 18), Flt::from_f64(z.1, 18));
            fun_num(f, &c, 18).map(|c| c.c64())
        }
        _ => {
            if !v.0.is_finite() || !v.1.is_finite() {
                return None;
            }
            at(e, &[(x.clone(), Cx::flt(Flt::from_f64(v.0, 18), Flt::from_f64(v.1, 18)))], 18).map(|c| c.c64())
        }
    }
}
/// Numerical integral by the tanh-sinh rule; None when it does not settle.
pub fn quad(f: &S, x: &S, a: &S, b: &S) -> Option<C> {
    let lim = |e: &S| match e.as_inf() {
        Some(s) => Some(s as f64 * f64::INFINITY),
        None => number(e, 20).map(|c| c.c64()).filter(|c| c.1 == 0.0).map(|c| c.0),
    };
    let (a, b) = (lim(a)?, lim(b)?);
    if a == b {
        return Some((0.0, 0.0));
    }
    if a > b {
        return quad_f(&|v| fast(f, x, (v, 0.0)), b, a).map(|r| (-r.0, -r.1));
    }
    quad_f(&|v| fast(f, x, (v, 0.0)), a, b)
}
pub fn quad_f(f: &dyn Fn(f64) -> Option<C>, a: f64, b: f64) -> Option<C> {
    if a.is_infinite() && b.is_infinite() {
        let (p, q) = (quad_f(f, a, 0.3)?, quad_f(f, 0.3, b)?);
        return Some((p.0 + q.0, p.1 + q.1));
    }
    let h2 = std::f64::consts::FRAC_PI_2;
    // Abscissa and weight for the parameter t.
    let node = |t: f64| -> (f64, f64) {
        let s = h2 * t.sinh();
        if b.is_infinite() || a.is_infinite() {
            // exp-sinh for half-lines
            let e = s.exp();
            let w = h2 * t.cosh() * e;
            if b.is_infinite() { (a + e, w) } else { (b - e, w) }
        } else {
            let r = (b - a) / 2.0;
            // Distance from the nearer end keeps its digits.
            let d = r * (-s.abs()).exp() / s.cosh();
            (if s < 0.0 { a + d } else { b - d }, r * h2 * t.cosh() / (s.cosh() * s.cosh()))
        }
    };
    let eval = |t: f64| -> Option<C> {
        let (x, w) = node(t);
        if w == 0.0 || !w.is_finite() || x == a || x == b || !x.is_finite() {
            return Some((0.0, 0.0));
        }
        let v = f(x)?;
        if !v.0.is_finite() || !v.1.is_finite() {
            return Some((0.0, 0.0));
        }
        Some((v.0 * w, v.1 * w))
    };
    let lim = if a.is_infinite() || b.is_infinite() { 5.0 } else { 3.8 };
    let mut h = 0.5;
    let mut s = eval(0.0)?;
    let mut k = 1;
    while k as f64 * h <= lim {
        for t in [k as f64 * h, -(k as f64) * h] {
            let v = eval(t)?;
            s = (s.0 + v.0, s.1 + v.1);
        }
        k += 1;
    }
    let mut old = (s.0 * h, s.1 * h);
    let mut last = f64::INFINITY;
    for _ in 0..8 {
        if late() {
            return None;
        }
        h /= 2.0;
        let mut k = 1;
        while k as f64 * h <= lim {
            for t in [k as f64 * h, -(k as f64) * h] {
                let v = eval(t)?;
                s = (s.0 + v.0, s.1 + v.1);
            }
            k += 2;
        }
        let new = (s.0 * h, s.1 * h);
        let d = (new.0 - old.0).hypot(new.1 - old.1);
        let m = new.0.hypot(new.1);
        if d <= 1e-13 * m.max(1e-3) || d < 1e-9 * m && d >= last {
            return Some(new);
        }
        last = d;
        old = new;
    }
    (last < 1e-8 * (1e-3 + old.0.hypot(old.1))).then_some(old)
}
