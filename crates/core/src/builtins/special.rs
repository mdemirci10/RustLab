//! Special functions: incomplete gamma and beta functions with their inverses,
//! polygamma, exponential integral and Bessel functions.
use super::math::{gamma, lgamma};
use super::*;
use crate::ops::{cmul, C};
use std::f64::consts::PI;

const TINY: f64 = 1e-300;
const EPS: f64 = 1.2e-16;

/// ln(Γ(a+1) / (sqrt(2πa) (a/e)^a)) for a >= 15.
fn stirling_rest(a: f64) -> f64 {
    let r = 1.0 / (a * a);
    (1.0 / 12.0 - r * (1.0 / 360.0 - r * (1.0 / 1260.0 - r * (1.0 / 1680.0 - r / 1188.0)))) / a
}
/// x^a e^-x / Γ(a) without cancellation for large a.
fn gamma_front(a: f64, x: f64) -> f64 {
    if a < 15.0 {
        return (a * x.ln() - x - lgamma(a)).exp();
    }
    let mu = (x - a) / a;
    let l = if mu.abs() < 0.5 { mu.ln_1p() } else { (x / a).ln() };
    (a / (2.0 * PI)).sqrt() * (-a * (mu - l) - stirling_rest(a)).exp()
}
/// ln B(a, b) without the cancellation of large log-gammas.
fn lbeta(a: f64, b: f64) -> f64 {
    let (a, b) = (a.max(b), a.min(b));
    if a < 15.0 {
        return lgamma(a) + lgamma(b) - lgamma(a + b);
    }
    lgamma(b) - ((a - 0.5) * (b / a).ln_1p() + b * (a + b).ln() - b + stirling_rest(a + b) - stirling_rest(a))
}
/// First terms of J (s = -1) or I (s = 1) for small x.
fn bessel_series(v: f64, x: f64, s: f64) -> f64 {
    let (z, mut t, mut r) = (s * x * x / 4.0, 1.0, 1.0);
    for k in 1..60 {
        t *= z / (k as f64 * (v + k as f64));
        r += t;
    }
    r * if v < 20.0 { (x / 2.0).powf(v) / gamma(v + 1.0) } else { (v * (x / 2.0).ln() - lgamma(v + 1.0)).exp() }
}
/// Regularised incomplete gamma functions (P, Q).
pub fn gamma_pq(a: f64, x: f64) -> (f64, f64) {
    if a.is_nan() || x.is_nan() || a < 0.0 || x < 0.0 {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return if a == 0.0 { (1.0, 0.0) } else { (0.0, 1.0) };
    }
    if a == 0.0 || x.is_infinite() {
        return (1.0, 0.0);
    }
    if a.is_infinite() {
        return (0.0, 1.0);
    }
    let pre = gamma_front(a, x);
    if x < a + 1.0 {
        let (mut s, mut t, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..200_000 {
            n += 1.0;
            t *= x / n;
            s += t;
            if t < s * 1e-17 {
                break;
            }
        }
        let p = (s * pre).min(1.0);
        (p, 1.0 - p)
    } else {
        let mut b = x + 1.0 - a;
        let (mut c, mut d) = (1.0 / TINY, 1.0 / b);
        let mut h = d;
        for i in 1..200_000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            d = 1.0 / if d.abs() < TINY { TINY } else { d };
            c = b + an / c;
            c = if c.abs() < TINY { TINY } else { c };
            h *= d * c;
            if (d * c - 1.0).abs() < EPS {
                break;
            }
        }
        let q = (pre * h).min(1.0);
        (1.0 - q, q)
    }
}
/// Regularised incomplete beta functions (I_x(a, b), 1 - I_x(a, b)); y = 1 - x.
fn beta_pq(a: f64, b: f64, x: f64, y: f64) -> (f64, f64) {
    if a.is_nan() || b.is_nan() || x.is_nan() || !(0.0..=1.0).contains(&x) || a < 0.0 || b < 0.0 {
        return (f64::NAN, f64::NAN);
    }
    if x == 0.0 {
        return if a == 0.0 { (1.0, 0.0) } else { (0.0, 1.0) };
    }
    if y == 0.0 {
        return if b == 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
    }
    if a == 0.0 || b.is_infinite() {
        return (1.0, 0.0);
    }
    if b == 0.0 || a.is_infinite() {
        return (0.0, 1.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        let (q, p) = beta_pq_direct(b, a, y, x);
        return (p, q);
    }
    beta_pq_direct(a, b, x, y)
}
fn beta_pq_direct(a: f64, b: f64, x: f64, y: f64) -> (f64, f64) {
    let front = if a > 15.0 && b > 15.0 {
        // Stirling form: the large logarithms cancel analytically.
        let n = a + b;
        let e = b * x - a * y;
        let part = |k: f64, e: f64, z: f64| k * if (e / k).abs() < 0.5 { (e / k).ln_1p() } else { (n * z / k).ln() };
        let l = part(a, e, x) + part(b, -e, y);
        (a * b / (2.0 * PI * n)).sqrt() * (l + stirling_rest(n) - stirling_rest(a) - stirling_rest(b)).exp()
    } else {
        let lx = if y < 0.5 { (-y).ln_1p() } else { x.ln() };
        let ly = if x < 0.5 { (-x).ln_1p() } else { y.ln() };
        (a * lx + b * ly - lbeta(a, b)).exp()
    };
    let fix = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut c = 1.0;
    let mut d = 1.0 / fix(1.0 - (a + b) * x / (a + 1.0));
    let mut h = d;
    for m in 1..100_000 {
        let m = m as f64;
        let e = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / fix(1.0 + e * d);
        c = fix(1.0 + e / c);
        h *= d * c;
        let e = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / fix(1.0 + e * d);
        c = fix(1.0 + e / c);
        h *= d * c;
        if (d * c - 1.0).abs() < EPS {
            break;
        }
    }
    let p = (front * h / a).min(1.0);
    (p, 1.0 - p)
}
/// Root of an increasing function given as (value, slope), by Newton steps kept inside a bracket.
fn rising_root(mut lo: f64, mut hi: f64, mut t: f64, f: impl Fn(f64) -> (f64, f64)) -> f64 {
    for _ in 0..400 {
        let (v, s) = f(t);
        if v == 0.0 || v.is_nan() {
            return t;
        }
        if v > 0.0 { hi = t } else { lo = t }
        let mut n = t - v / s;
        if !(n > lo && n < hi) {
            n = 0.5 * (lo + hi);
        }
        if (n - t).abs() <= 2e-16 * t.abs().max(1e-3) || hi - lo <= 1e-16 * hi.abs() {
            return n;
        }
        t = n;
    }
    t
}
/// x with P(a, x) = p, or Q(a, x) = p for the upper tail.
fn gamma_inv(p: f64, a: f64, upper: bool) -> f64 {
    if !(0.0..=1.0).contains(&p) || a.is_nan() || a < 0.0 {
        return f64::NAN;
    }
    if a == 0.0 || p == if upper { 1.0 } else { 0.0 } {
        return 0.0;
    }
    if p == if upper { 0.0 } else { 1.0 } || a.is_infinite() {
        return f64::INFINITY;
    }
    // Work with the smaller tail.
    let (p, upper) = if p > 0.5 { (1.0 - p, !upper) } else { (p, upper) };
    let lp = p.ln();
    let z = (-2.0 * lp).sqrt();
    let z = z - (2.30753 + 0.27061 * z) / (1.0 + z * (0.99229 + 0.04481 * z));
    let wh = a * (1.0 - 1.0 / (9.0 * a) + if upper { z } else { -z } / (3.0 * a.sqrt())).powi(3);
    let small = (lp + lgamma(a + 1.0)) / a;
    let t0 = if !upper && (a < 1.0 || wh <= 0.0 || small < -1.0) { small } else if wh > 0.0 { wh.ln() } else { a.ln() };
    let t = rising_root(-750.0, 750.0, t0.clamp(-745.0, 700.0), |t| {
        let x = t.exp();
        if x == 0.0 {
            return (-1.0, 0.0);
        }
        let (l, u) = gamma_pq(a, x);
        let d = gamma_front(a, x);
        if upper { (lp - u.ln(), d / u) } else { (l.ln() - lp, d / l) }
    });
    t.exp()
}
/// x with I_x(a, b) = p (or the upper tail).
fn beta_inv(p: f64, a: f64, b: f64, upper: bool) -> f64 {
    if !(0.0..=1.0).contains(&p) || !(a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()) {
        return f64::NAN;
    }
    if p == 0.0 || p == 1.0 {
        return if (p == 0.0) != upper { 0.0 } else { 1.0 };
    }
    let (p, upper) = if p > 0.5 { (1.0 - p, !upper) } else { (p, upper) };
    let lp = p.ln();
    let lb = lbeta(a, b);
    let small = (lp + a.ln() + lb) / a;
    let t0 = if !upper && small < -2.0 { small } else if upper && (lp + b.ln() + lb) / b < -2.0 { -(lp + b.ln() + lb) / b } else { (a / b).ln() };
    let t = rising_root(-750.0, 750.0, t0.clamp(-745.0, 745.0), |t| {
        let (x, y) = (1.0 / (1.0 + (-t).exp()), 1.0 / (1.0 + t.exp()));
        let (l, u) = beta_pq(a, b, x, y);
        let d = (a * x.ln() + b * y.ln() - lb).exp();
        if upper { if u == 0.0 { (1.0, 0.0) } else { (lp - u.ln(), d / u) } } else if l == 0.0 { (-1.0, 0.0) } else { (l.ln() - lp, d / l) }
    });
    1.0 / (1.0 + (-t).exp())
}

fn erfcx(x: f64) -> f64 {
    if x < 1.0 {
        return (x * x).exp() * math::erfc(x);
    }
    if x > 1e8 {
        return 1.0 / (x * PI.sqrt());
    }
    // Continued fraction evaluated backwards.
    let n = (40.0 + 200.0 / (x * x)) as usize;
    let mut f = x;
    for k in (1..=n).rev() {
        f = x + k as f64 / 2.0 / f;
    }
    1.0 / (f * PI.sqrt())
}
fn erfcinv(y: f64) -> f64 {
    if !(0.0..=2.0).contains(&y) {
        return f64::NAN;
    }
    if y == 0.0 || y == 2.0 {
        return if y == 0.0 { f64::INFINITY } else { f64::NEG_INFINITY };
    }
    if y > 1.0 {
        return -erfcinv(2.0 - y);
    }
    if y > 0.9 {
        return math::erfinv(1.0 - y);
    }
    // Newton on ln erfc.
    let l = y.ln();
    let mut x = (-l).sqrt() * 0.95;
    for _ in 0..60 {
        let e = math::erfc(x).ln() - l;
        let s = -2.0 / PI.sqrt() / erfcx(x);
        let d = e / s;
        x -= d;
        if d.abs() < 1e-16 * x.abs() {
            break;
        }
    }
    x
}

const BERNOULLI: [f64; 10] = [1.0 / 6.0, -1.0 / 30.0, 1.0 / 42.0, -1.0 / 30.0, 5.0 / 66.0, -691.0 / 2730.0, 7.0 / 6.0, -3617.0 / 510.0, 43867.0 / 798.0, -174611.0 / 330.0];
fn polygamma(k: f64, x: f64) -> f64 {
    if x.is_nan() || !(0.0..=100.0).contains(&k) || k.fract() != 0.0 {
        return f64::NAN;
    }
    if k == 0.0 {
        if x <= 0.0 && x.fract() == 0.0 {
            return f64::NEG_INFINITY;
        }
        if x < 0.0 {
            return polygamma(0.0, 1.0 - x) - PI / (PI * x).tan();
        }
        let (mut x, mut s) = (x, 0.0);
        while x < 15.0 {
            s -= 1.0 / x;
            x += 1.0;
        }
        let r = 1.0 / (x * x);
        let mut p = r;
        s += x.ln() - 0.5 / x;
        for (j, b) in BERNOULLI.iter().enumerate() {
            s -= b * p / (2.0 * (j + 1) as f64);
            p *= r;
        }
        return s;
    }
    if x <= 0.0 {
        return if x == 0.0 { f64::INFINITY } else { f64::NAN };
    }
    let fk = gamma(k + 1.0);
    let (mut x, mut s) = (x, 0.0);
    while x < 20.0 + k {
        s += fk * x.powf(-k - 1.0);
        x += 1.0;
    }
    s += gamma(k) * x.powf(-k) + 0.5 * fk * x.powf(-k - 1.0);
    for (j, b) in BERNOULLI.iter().enumerate() {
        let m = 2.0 * (j + 1) as f64;
        s += b * (lgamma(m + k) - lgamma(m + 1.0) - (m + k) * x.ln()).exp();
    }
    if k % 2.0 == 1.0 { s } else { -s }
}
/// E1(x); negative arguments give -Ei(-x) - iπ.
fn expint(x: f64) -> C {
    const G: f64 = 0.577_215_664_901_532_9;
    if x == 0.0 {
        return (f64::INFINITY, 0.0);
    }
    if x.is_nan() {
        return (x, 0.0);
    }
    let im = if x < 0.0 { -PI } else { 0.0 };
    let z = x.abs();
    if x > 1.5 {
        if x > 745.0 {
            return (0.0, 0.0);
        }
        let mut b = x + 1.0;
        let (mut c, mut d) = (1.0 / TINY, 1.0 / b);
        let mut h = d;
        for i in 1..1000 {
            let a = -((i * i) as f64);
            b += 2.0;
            d = 1.0 / (a * d + b);
            c = b + a / c;
            h *= c * d;
            if (c * d - 1.0).abs() < EPS {
                break;
            }
        }
        return (h * (-x).exp(), 0.0);
    }
    if x < -40.0 {
        let (mut s, mut t) = (1.0, 1.0);
        for k in 1..z as usize {
            let n = t * k as f64 / z;
            if n < 1e-17 || n > t {
                break;
            }
            t = n;
            s += t;
        }
        return (-z.exp() / z * s, im);
    }
    let (mut s, mut t) = (0.0, 1.0);
    for k in 1..500 {
        t *= -x / k as f64;
        s -= t / k as f64;
        if t.abs() < 1e-18 * s.abs() {
            break;
        }
    }
    (-G - z.ln() + s, im)
}

/// Γ1, Γ2, 1/Γ(1+m), 1/Γ(1-m) of Temme's method for |m| <= 1/2.
fn temme(m: f64) -> (f64, f64, f64, f64) {
    // Coefficients of the power series of 1/Γ(z).
    const K: [f64; 22] = [
        1.0, 0.577_215_664_901_532_9, -0.655_878_071_520_253_8, -0.042_002_635_034_095_2, 0.166_538_611_382_291_5, -0.042_197_734_555_544_3, -0.009_621_971_527_877, 0.007_218_943_246_663, -0.001_165_167_591_859_1, -0.000_215_241_674_114_9, 0.000_128_050_282_388_2,
        -0.000_020_134_854_780_7, -0.000_001_250_493_482_1, 0.000_001_133_027_232, -0.000_000_205_633_841_7, 6.116_095e-9, 5.002_007_5e-9, -1.181_274_6e-9, 1.043_427e-10, 7.782_3e-12, -3.696_8e-12, 5.1e-13,
    ];
    let (mut even, mut odd, mut p) = (0.0, 0.0, 1.0);
    for k in K.chunks(2) {
        odd += k[0] * p;
        even -= k[1] * p;
        p *= m * m;
    }
    (even, odd, odd - m * even, odd + m * even)
}
/// J and Y of order v >= 0 at x > 0 (Temme's series, Steed's continued fractions, Hankel's expansion).
fn bessel_jy(v: f64, x: f64) -> (f64, f64) {
    if x.is_infinite() {
        return (0.0, 0.0);
    }
    if x > 50.0f64.max(v * v / 3.0) {
        let mu = 4.0 * v * v;
        let (mut p, mut q, mut t) = (1.0, 0.0, 1.0);
        for k in 1..400 {
            let n = t * (mu - ((2 * k - 1) as f64).powi(2)) / (8.0 * x * k as f64);
            if n.abs() > t.abs() && k as f64 > v || n.abs() < 1e-18 {
                break;
            }
            t = n;
            match k % 4 {
                1 => q += t,
                2 => p -= t,
                3 => q -= t,
                _ => p += t,
            }
        }
        // The phase is reduced through angle sums to keep x exact.
        let (s, c) = x.sin_cos();
        let (sp, cp) = ((v / 2.0 + 0.25) % 2.0 * PI).sin_cos();
        let (cc, ss) = (c * cp + s * sp, s * cp - c * sp);
        let f = (2.0 / (PI * x)).sqrt();
        return (f * (p * cc - q * ss), f * (p * ss + q * cc));
    }
    let nl = if x < 2.0 { (v + 0.5).floor() } else { (v - x + 1.5).floor().max(0.0) };
    let m = v - nl;
    let xi = 1.0 / x;
    let xi2 = 2.0 * xi;
    let w = xi2 / PI;
    let mut sign = 1.0;
    let mut h = (v * xi).max(TINY);
    let (mut b, mut d, mut c) = (xi2 * v, 0.0, h);
    for _ in 0..200_000 {
        b += xi2;
        d = b - d;
        d = if d.abs() < TINY { TINY } else { d };
        c = b - 1.0 / c;
        c = if c.abs() < TINY { TINY } else { c };
        d = 1.0 / d;
        h *= c * d;
        if d < 0.0 {
            sign = -sign;
        }
        if (c * d - 1.0).abs() < EPS {
            break;
        }
    }
    let (mut j, mut jp) = (sign * TINY, h * sign * TINY);
    let first = j;
    let mut scale = 1.0f64;
    let mut fact = v * xi;
    for _ in 0..nl as usize {
        let t = fact * j + jp;
        fact -= xi;
        jp = fact * t - j;
        j = t;
        if j.abs() > 1e200 {
            j *= 1e-200;
            jp *= 1e-200;
            scale *= 1e-200;
        }
    }
    if j == 0.0 {
        j = EPS;
    }
    let f = jp / j;
    let (jm, mut ym, mut y1);
    if x < 2.0 {
        let (g1, g2, gp, gm) = temme(m);
        let l = (2.0 / x).ln();
        let e = m * l;
        let pm = PI * m;
        let sc = if pm.abs() < 1e-9 { 1.0 } else { pm / pm.sin() };
        let sh = if e.abs() < 1e-9 { 1.0 } else { e.sinh() / e };
        let mut ff = 2.0 / PI * sc * (g1 * e.cosh() + g2 * sh * l);
        let ex = e.exp();
        let mut p = ex / (gp * PI);
        let mut q = 1.0 / (ex * PI * gm);
        let s2 = if pm.abs() < 1e-9 { 1.0 } else { (pm / 2.0).sin() / (pm / 2.0) };
        let r = PI * (pm / 2.0) * s2 * s2;
        let (mut c, z) = (1.0, -x * x / 4.0);
        let (mut s, mut s1) = (ff + r * q, p);
        for k in 1..500 {
            let k = k as f64;
            ff = (k * ff + p + q) / (k * k - m * m);
            c *= z / k;
            p /= k - m;
            q /= k + m;
            let del = c * (ff + r * q);
            s += del;
            s1 += c * p - k * del;
            if del.abs() < (1.0 + s.abs()) * 1e-17 {
                break;
            }
        }
        ym = -s;
        y1 = -s1 * xi2;
        let yp = m * xi * ym - y1;
        jm = w / (yp - f * ym);
    } else {
        // Continued fraction p + iq, evaluated with complex Lentz steps.
        let a0 = 0.25 - m * m;
        let inv = |z: C| { let d = z.0 * z.0 + z.1 * z.1; (z.0 / d, -z.1 / d) };
        let mut a = a0;
        let mut b = (2.0 * x, 2.0);
        let mut h: C = (1e-100, 0.0);
        let (mut cc, mut dd) = (h, (0.0, 0.0));
        for k in 1..200_000 {
            dd = inv((a * dd.0 + b.0, a * dd.1 + b.1));
            let ic = inv(cc);
            cc = (b.0 + a * ic.0, b.1 + a * ic.1);
            let del = cmul(cc, dd);
            h = cmul(h, del);
            if (del.0 - 1.0).abs() + del.1.abs() < 2e-16 {
                break;
            }
            a += 2.0 * k as f64;
            b.1 += 2.0;
        }
        // p + iq = -1/(2x) + i + (i/x) h
        let p = -0.5 * xi - h.1 * xi;
        let q = 1.0 + h.0 * xi;
        let gam = (p - f) / q;
        let t = (w / ((p - f) * gam + q)).sqrt();
        jm = if j < 0.0 { -t } else { t };
        ym = jm * gam;
        let yp = if gam == 0.0 { jm * q } else { ym * (p + q / gam) };
        y1 = m * xi * ym - yp;
    }
    let jv = if x < 2.0 { bessel_series(v, x, -1.0) } else { first * scale * (jm / j) };
    for i in 1..=nl as usize {
        let t = (m + i as f64) * xi2 * y1 - ym;
        ym = y1;
        y1 = t;
    }
    (jv, ym)
}
/// Scaled I e^-x and K e^x of order v >= 0 at x > 0.
fn bessel_ik(v: f64, x: f64) -> (f64, f64) {
    if x.is_infinite() {
        return (0.0, 0.0);
    }
    if x > 50.0f64.max(v * v / 3.0) {
        let mu = 4.0 * v * v;
        let (mut p, mut q, mut t) = (1.0, 1.0, 1.0);
        for k in 1..400 {
            let n = t * (mu - ((2 * k - 1) as f64).powi(2)) / (8.0 * x * k as f64);
            if n.abs() > t.abs() && k as f64 > v || n.abs() < 1e-18 {
                break;
            }
            t = n;
            p += if k % 2 == 1 { -t } else { t };
            q += t;
        }
        return (p / (2.0 * PI * x).sqrt(), q * (PI / (2.0 * x)).sqrt());
    }
    let nl = (v + 0.5).floor();
    let m = v - nl;
    let xi = 1.0 / x;
    let xi2 = 2.0 * xi;
    let mut h = (v * xi).max(TINY);
    let (mut b, mut d, mut c) = (xi2 * v, 0.0, h);
    for _ in 0..200_000 {
        b += xi2;
        d = 1.0 / (b + d);
        c = b + 1.0 / c;
        h *= c * d;
        if (c * d - 1.0).abs() < EPS {
            break;
        }
    }
    let (mut i0, mut ip) = (TINY, h * TINY);
    let mut scale = 1.0f64;
    let mut fact = v * xi;
    for _ in 0..nl as usize {
        let t = fact * i0 + ip;
        fact -= xi;
        ip = fact * t + i0;
        i0 = t;
        if i0 > 1e200 {
            i0 *= 1e-200;
            ip *= 1e-200;
            scale *= 1e-200;
        }
    }
    let f = ip / i0;
    let (mut km, mut k1);
    if x < 2.0 {
        let (g1, g2, gp, gm) = temme(m);
        let l = (2.0 / x).ln();
        let e = m * l;
        let pm = PI * m;
        let sc = if pm.abs() < 1e-9 { 1.0 } else { pm / pm.sin() };
        let sh = if e.abs() < 1e-9 { 1.0 } else { e.sinh() / e };
        let mut ff = sc * (g1 * e.cosh() + g2 * sh * l);
        let ex = e.exp();
        let (mut p, mut q) = (0.5 * ex / gp, 0.5 / (ex * gm));
        let (mut c, z) = (1.0, x * x / 4.0);
        let (mut s, mut s1) = (ff, p);
        for k in 1..500 {
            let k = k as f64;
            ff = (k * ff + p + q) / (k * k - m * m);
            c *= z / k;
            p /= k - m;
            q /= k + m;
            s += c * ff;
            s1 += c * (p - k * ff);
            if (c * ff).abs() < s.abs() * 1e-17 {
                break;
            }
        }
        km = s * x.exp();
        k1 = s1 * xi2 * x.exp();
    } else {
        let mut b = 2.0 * (1.0 + x);
        let mut d = 1.0 / b;
        let (mut h, mut dh) = (d, d);
        let (mut q1, mut q2) = (0.0, 1.0);
        let a1 = 0.25 - m * m;
        let (mut q, mut c, mut a) = (a1, a1, -a1);
        let mut s = 1.0 + q * dh;
        for i in 2..100_000 {
            a -= 2.0 * (i - 1) as f64;
            c = -a * c / i as f64;
            let n = (q1 - b * q2) / a;
            q1 = q2;
            q2 = n;
            q += c * n;
            b += 2.0;
            d = 1.0 / (b + a * d);
            dh *= b * d - 1.0;
            h += dh;
            let ds = q * dh;
            s += ds;
            if (ds / s).abs() < EPS || !ds.is_finite() {
                break;
            }
        }
        km = (PI / (2.0 * x)).sqrt() / s;
        k1 = km * (m + x + 0.5 - a1 * h) * xi;
    }
    let kp = m * xi * km - k1;
    let iv = if x < 2.0 { bessel_series(v, x, 1.0) * (-x).exp() } else { xi / (f * km - kp) * (TINY / i0) * scale };
    for i in 1..=nl as usize {
        let t = (m + i as f64) * xi2 * k1 + km;
        km = k1;
        k1 = t;
    }
    (iv, km)
}
/// Bessel function of kind `J`, `Y`, `I` or `K` for any real order and argument.
fn bessel(kind: char, v: f64, x: f64, scaled: bool) -> C {
    let nan = (f64::NAN, 0.0);
    if v.is_nan() || x.is_nan() || v.abs() > 1e5 {
        return nan;
    }
    let whole = v.fract() == 0.0;
    // cos and sin of pi v, exact at the zeros
    let (cv, sv) = if whole { (if v % 2.0 == 0.0 { 1.0 } else { -1.0 }, 0.0) } else if (2.0 * v).fract() == 0.0 { (0.0, if (v.abs() - 0.5) % 2.0 == 0.0 { v.signum() } else { -v.signum() }) } else { ((PI * v).cos(), (PI * v).sin()) };
    if x < 0.0 {
        let z = -x;
        let r = |k| bessel(k, v, z, false).0;
        let up = (cv, sv);
        let mul = |a: C, s: f64| (a.0 * s, a.1 * s);
        let mut o = match kind {
            'J' | 'I' => mul(up, r(kind)),
            'Y' => { let a = mul((cv, -sv), r('Y')); (a.0, a.1 + 2.0 * cv * r('J')) }
            _ => { let a = mul((cv, -sv), r('K')); (a.0, a.1 - PI * r('I')) }
        };
        if scaled {
            let s = match kind { 'I' => (-z).exp(), 'K' => (-z).exp(), _ => 1.0 };
            o = mul(o, s);
        }
        return if o.1 == 0.0 { (o.0, 0.0) } else { o };
    }
    let a = v.abs();
    if x == 0.0 {
        return (match kind {
            'J' | 'I' => if v == 0.0 { 1.0 } else if v > 0.0 || whole { 0.0 } else { f64::INFINITY },
            'Y' => f64::NEG_INFINITY,
            _ => f64::INFINITY,
        }, 0.0);
    }
    let r = match kind {
        'J' | 'Y' => {
            let (j, y) = bessel_jy(a, x);
            match (kind, v < 0.0) {
                ('J', false) => j,
                ('Y', false) => y,
                // J_-a = cos J_a - sin Y_a with sin taken at a = -v
                ('J', true) => if whole { cv * j } else { cv * j + sv * y },
                _ => if whole { cv * y } else { cv * y - sv * j },
            }
        }
        _ => {
            let (i, k) = bessel_ik(a, x);
            if kind == 'K' {
                if scaled { k } else { k * (-x).exp() }
            } else {
                let g = if v < 0.0 && !whole { i + 2.0 / PI * -sv * k * (-2.0 * x).exp() } else { i };
                if scaled { g } else { g * x.exp() }
            }
        }
    };
    (if r.is_nan() { match kind { 'Y' => f64::NEG_INFINITY, 'K' => f64::INFINITY, _ => 0.0 } } else { r }, 0.0)
}

/// Apply a function to four broadcast arrays.
fn many(a: &[&Tensor], f: impl Fn(&[f64]) -> f64) -> R<Vec<Value>> {
    let mut d = vec![1, 1];
    for t in a {
        if t.im.is_some() {
            return err("Inputs must be real.");
        }
        d = crate::ops::broadcast_dims(&d, &t.dims)?;
    }
    let ix: Vec<Vec<usize>> = a.iter().map(|t| crate::ops::broadcast(&d, &t.dims, |_, j| j).map(|x| x.1)).collect::<R<_>>()?;
    let n = d.iter().product();
    let mut buf = vec![0.0; a.len()];
    let mut v = Vec::with_capacity(n);
    for i in 0..n {
        for (k, t) in a.iter().enumerate() {
            buf[k] = t.re[ix[k][i]];
        }
        v.push(f(&buf));
    }
    let single = a.iter().any(|t| t.class == Class::Single);
    one(Tensor::new(d, v).fit_class(if single { Class::Single } else { Class::Double }))
}
fn upper(a: &mut Vec<Value>, at: usize) -> R<bool> {
    if a.len() <= at {
        return Ok(false);
    }
    match a.remove(at).str()?.as_str() {
        "upper" => Ok(true),
        "lower" => Ok(false),
        s => err(format!("Unknown tail '{s}'. Use 'lower' or 'upper'.")),
    }
}
fn bessels(a: Vec<Value>, kind: char) -> R<Vec<Value>> {
    let (v, x) = (num(&a[0])?, num(&a[1])?);
    if x.im.is_some() || v.im.is_some() {
        return err("Bessel functions of complex arguments are not supported.");
    }
    let sc = a.get(2).map_or(Ok(0.0), |v| v.scalar())? != 0.0;
    // A row of orders and a column of arguments span a table.
    let (d, r) = crate::ops::broadcast(&v.dims, &x.dims, |i, j| bessel(kind, v.re[i], x.re[j], sc))?;
    let (re, im) = r.into_iter().unzip();
    one(Tensor::complex(d, re, im))
}

pub fn register(t: &mut Table) {
    def!(t, "gammainc", 2, 3, |it, a, n| {
        let up = upper(&mut a, 2)?;
        many(&[num(&a[0])?, num(&a[1])?], |v| { let r = gamma_pq(v[1], v[0]); if up { r.1 } else { r.0 } })
    });
    def!(t, "gammaincinv", 2, 3, |it, a, n| {
        let up = upper(&mut a, 2)?;
        many(&[num(&a[0])?, num(&a[1])?], |v| gamma_inv(v[0], v[1], up))
    });
    def!(t, "betainc", 3, 4, |it, a, n| {
        let up = upper(&mut a, 3)?;
        many(&[num(&a[0])?, num(&a[1])?, num(&a[2])?], |v| { let r = beta_pq(v[1], v[2], v[0], 1.0 - v[0]); if up { r.1 } else { r.0 } })
    });
    def!(t, "betaincinv", 3, 4, |it, a, n| {
        let up = upper(&mut a, 3)?;
        many(&[num(&a[0])?, num(&a[1])?, num(&a[2])?], |v| beta_inv(v[0], v[1], v[2], up))
    });
    def!(t, "psi", 1, 2, |it, a, n| {
        if a.len() == 1 {
            return many(&[num(&a[0])?], |v| polygamma(0.0, v[0]));
        }
        many(&[num(&a[0])?, num(&a[1])?], |v| polygamma(v[0], v[1]))
    });
    def!(t, "expint", 1, 1, |it, a, n| {
        let x = num(&a[0])?;
        if x.im.is_some() {
            return err("Input must be real.");
        }
        let (re, im) = x.re.iter().map(|v| expint(*v)).unzip();
        one(Tensor::complex(x.dims.clone(), re, im))
    });
    def!(t, "erfcinv", 1, 1, |it, a, n| many(&[num(&a[0])?], |v| erfcinv(v[0])));
    def!(t, "erfcx", 1, 1, |it, a, n| many(&[num(&a[0])?], |v| erfcx(v[0])));
    def!(t, "besselj", 2, 3, |it, a, n| bessels(a, 'J'));
    def!(t, "bessely", 2, 3, |it, a, n| bessels(a, 'Y'));
    def!(t, "besseli", 2, 3, |it, a, n| bessels(a, 'I'));
    def!(t, "besselk", 2, 3, |it, a, n| bessels(a, 'K'));
}
