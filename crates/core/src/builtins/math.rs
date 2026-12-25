//! Elementwise mathematics and number theory.
use super::*;
use crate::ops::{self, cdiv, cexp, clog, cmul, csqrt, C};

/// Apply a real function with a complex fallback for complex or out-of-domain input.
fn elem(v: &Value, real: impl Fn(f64) -> f64, domain: impl Fn(f64) -> bool, cplx: Option<fn(C) -> C>) -> R<Vec<Value>> {
    let t = num(v)?;
    let class = if t.class == Class::Single { Class::Single } else { Class::Double };
    let need = t.im.is_some() || t.re.iter().any(|x| !x.is_nan() && !domain(*x));
    let r = match (need, cplx) {
        (true, Some(f)) => {
            let (re, im) = (0..t.re.len()).map(|i| f((t.re[i], t.imag(i)))).unzip();
            Tensor::complex(t.dims.clone(), re, im)
        }
        (true, None) if t.im.is_some() => return err("Function is not defined for complex inputs."),
        _ => Tensor::new(t.dims.clone(), t.re.iter().map(|x| real(*x)).collect()),
    };
    one(if class == Class::Double { r } else { r.fit_class(class) })
}
/// Class-preserving real map (rounding, abs, sign...), also applied to imaginary parts.
fn keep(v: &Value, f: impl Fn(f64) -> f64) -> R<Vec<Value>> {
    let t = num(v)?;
    let mut r = t.map(&f);
    r.im = t.im.as_ref().map(|im| im.iter().map(|x| f(*x)).collect());
    if matches!(t.class, Class::Logical | Class::Char) {
        r.class = Class::Double;
    }
    one(r)
}
const ANY: fn(f64) -> bool = |_| true;
fn cscale(a: C, s: f64) -> C {
    (a.0 * s, a.1 * s)
}
fn csin(z: C) -> C {
    (z.0.sin() * z.1.cosh(), z.0.cos() * z.1.sinh())
}
fn ccos(z: C) -> C {
    (z.0.cos() * z.1.cosh(), -z.0.sin() * z.1.sinh())
}
fn casin(z: C) -> C {
    // -i log(iz + sqrt(1 - z^2))
    let z2 = cmul(z, z);
    let s = csqrt((1.0 - z2.0, -z2.1));
    let l = clog((s.0 - z.1, s.1 + z.0));
    (l.1, -l.0)
}
fn mround(x: f64) -> f64 {
    x.round()
}
pub fn mmod(x: f64, y: f64) -> f64 {
    if y == 0.0 {
        return x;
    }
    if y.is_infinite() && x.is_finite() {
        return if x == 0.0 || (x > 0.0) == (y > 0.0) { x } else { y };
    }
    let q = x / y;
    if q.fract() != 0.0 && (q - q.round()).abs() < f64::EPSILON * q.abs().max(1.0) {
        return 0.0;
    }
    let r = x % y;
    if r != 0.0 && ((r < 0.0) != (y < 0.0)) { r + y } else { r + 0.0 }
}
fn mrem(x: f64, y: f64) -> f64 {
    if y == 0.0 { f64::NAN } else if y.is_infinite() { x } else { x % y }
}
pub fn gcd(a: f64, b: f64) -> f64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b > 0.0 {
        (a, b) = (b, a % b);
    }
    a
}
/// Continued-fraction rational approximation within `tol`.
pub fn rational(x: f64, tol: f64) -> (f64, f64) {
    let (mut n0, mut d0, mut n1, mut d1) = (1.0, 0.0, x.round(), 1.0);
    let mut f = x - x.round();
    for _ in 0..30 {
        if (x - n1 / d1).abs() <= tol || f == 0.0 {
            break;
        }
        f = 1.0 / f;
        let s = f.round();
        f -= s;
        (n0, n1) = (n1, n1 * s + n0);
        (d0, d1) = (d1, d1 * s + d0);
    }
    if d1 < 0.0 { (-n1, -d1) } else { (n1, d1) }
}
/// Lanczos log-gamma for x > 0.
pub fn lgamma(x: f64) -> f64 {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln() - lgamma(1.0 - x);
    }
    let x = x - 1.0;
    let t = x + 7.5;
    let s = G[1..].iter().enumerate().fold(G[0], |s, (i, c)| s + c / (x + i as f64 + 1.0));
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + s.ln()
}
pub fn gamma(x: f64) -> f64 {
    if x.fract() == 0.0 {
        if x <= 0.0 {
            return if x == 0.0 { f64::INFINITY } else { f64::NAN };
        }
        if x <= 171.0 {
            return (2..x as u32).fold(1.0, |p, k| p * k as f64);
        }
        return f64::INFINITY;
    }
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    lgamma(x).exp()
}
/// Regularised lower incomplete gamma function P(a, x).
fn gammainc(x: f64, a: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let pre = (a * x.ln() - x - lgamma(a)).exp();
    if x < a + 1.0 {
        let (mut s, mut t, mut n) = (1.0 / a, 1.0 / a, a);
        for _ in 0..1000 {
            n += 1.0;
            t *= x / n;
            s += t;
            if t.abs() < s.abs() * 1e-17 {
                break;
            }
        }
        s * pre
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1e300;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = 1.0 / (an * d + b);
            c = b + an / c;
            h *= d * c;
            if (d * c - 1.0).abs() < 1e-16 {
                break;
            }
        }
        1.0 - pre * h
    }
}
pub fn erf(x: f64) -> f64 {
    if x.abs() > 6.0 {
        return x.signum();
    }
    if x.is_nan() {
        return x;
    }
    if x.abs() < 0.5 {
        // Maclaurin series
        let (mut s, mut t) = (x, x);
        for n in 1..30 {
            t *= -x * x / n as f64;
            s += t / (2 * n + 1) as f64;
        }
        return s * 2.0 / std::f64::consts::PI.sqrt();
    }
    x.signum() * gammainc(x * x, 0.5)
}
pub fn erfc(x: f64) -> f64 {
    if x < 0.5 {
        return 1.0 - erf(x);
    }
    if x > 27.0 {
        return 0.0;
    }
    // Continued fraction (modified Lentz) for the upper tail.
    let z = x * x;
    let a = 0.5;
    let mut b = z + 1.0 - a;
    let mut c = 1e300;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..2000 {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = 1.0 / (an * d + b);
        c = b + an / c;
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-16 {
            break;
        }
    }
    (a * z.ln() - z).exp() * h / std::f64::consts::PI.sqrt()
}
pub fn erfinv(y: f64) -> f64 {
    if y.abs() >= 1.0 {
        return if y.abs() == 1.0 { y * f64::INFINITY } else { f64::NAN };
    }
    let w = (1.0 - y * y).ln();
    let k = 2.0 / (std::f64::consts::PI * 0.147) + w / 2.0;
    let mut x = y.signum() * ((k * k - w / 0.147).sqrt() - k).max(0.0).sqrt();
    for _ in 0..4 {
        let e = erf(x) - y;
        let d = 2.0 / std::f64::consts::PI.sqrt() * (-x * x).exp();
        x -= e / (d + x * e);
    }
    x
}
pub fn is_prime(n: f64) -> bool {
    if n < 2.0 || n.fract() != 0.0 {
        return false;
    }
    let n = n as u64;
    if n < 4 {
        return true;
    }
    if n % 2 == 0 {
        return false;
    }
    (3..).step_by(2).take_while(|k| k * k <= n).all(|k| n % k != 0)
}
fn choose(n: f64, k: f64) -> f64 {
    let k = k.min(n - k);
    let mut r = 1.0f64;
    for i in 1..=k as u64 {
        r = (r * (n - k + i as f64) / i as f64).round();
    }
    r
}
fn zip(a: &Value, b: &Value, f: impl Fn(f64, f64) -> f64) -> R<Vec<Value>> {
    one(ops::zip_real(num(a)?, num(b)?, f)?)
}
fn bits(a: &Value, b: &Value, f: impl Fn(u64, u64) -> u64) -> R<Vec<Value>> {
    if num(a)?.re.iter().chain(&num(b)?.re).any(|x| *x < 0.0 || x.fract() != 0.0) {
        return err("Double inputs must have integer values in the range of ASSUMEDTYPE.");
    }
    zip(a, b, |x, y| f(x as u64, y as u64) as f64)
}
fn digits_round(a: &[Value]) -> R<Vec<Value>> {
    let d = a[1].scalar()?;
    if a.get(2).and_then(|v| v.str_opt()).as_deref() == Some("significant") {
        return keep(&a[0], |x| {
            if x == 0.0 {
                return 0.0;
            }
            let e = d - 1.0 - x.abs().log10().floor();
            round_dec(x, e)
        });
    }
    keep(&a[0], |x| round_dec(x, d))
}
fn round_dec(x: f64, d: f64) -> f64 {
    let p = 10f64.powf(d.abs());
    let r = if d >= 0.0 { (x * p).round() / p } else { (x / p).round() * p };
    if r.is_finite() { r } else { x }
}

macro_rules! elems {
    ($t:expr, $($name:literal => $real:expr, $dom:expr, $c:expr;)+) => { $( def!($t, $name, 1, 1, |it, a, n| elem(&a[0], $real, $dom, $c)); )+ };
}

pub fn register(t: &mut Table) {
    const NC: Option<fn(C) -> C> = None;
    elems!(t,
        "sin" => f64::sin, ANY, Some(csin);
        "cos" => f64::cos, ANY, Some(ccos);
        "tan" => f64::tan, ANY, Some(|z| cdiv(csin(z), ccos(z)));
        "sec" => |x| 1.0 / x.cos(), ANY, Some(|z| cdiv((1.0, 0.0), ccos(z)));
        "csc" => |x| 1.0 / x.sin(), ANY, Some(|z| cdiv((1.0, 0.0), csin(z)));
        "cot" => |x| 1.0 / x.tan(), ANY, Some(|z| cdiv(ccos(z), csin(z)));
        "asin" => f64::asin, |x| x.abs() <= 1.0, Some(casin);
        "acos" => f64::acos, |x| x.abs() <= 1.0, Some(|z| { let s = casin(z); (std::f64::consts::FRAC_PI_2 - s.0, -s.1) });
        "atan" => f64::atan, ANY, NC;
        "sinh" => f64::sinh, ANY, Some(|z| { let r = csin((-z.1, z.0)); (r.1, -r.0) });
        "cosh" => f64::cosh, ANY, Some(|z| ccos((-z.1, z.0)));
        "tanh" => f64::tanh, ANY, NC;
        "asinh" => f64::asinh, ANY, NC;
        "acosh" => f64::acosh, |x| x >= 1.0, NC;
        "atanh" => f64::atanh, |x| x.abs() <= 1.0, NC;
        "sind" => |x: f64| { let r = x % 360.0; if r % 180.0 == 0.0 { 0.0 } else if r.abs() == 90.0 || r.abs() == 270.0 { r.to_radians().sin().round() } else if r.abs() % 180.0 == 30.0 || r.abs() % 180.0 == 150.0 { 0.5 * r.to_radians().sin().signum() } else { r.to_radians().sin() } }, ANY, NC;
        "cosd" => |x: f64| { let r = (x % 360.0).abs(); if r == 90.0 || r == 270.0 { 0.0 } else if r == 60.0 || r == 300.0 { 0.5 } else if r == 120.0 || r == 240.0 { -0.5 } else { r.to_radians().cos() } }, ANY, NC;
        "tand" => |x: f64| { let r = x % 180.0; if r == 0.0 { 0.0 } else if r.abs() == 45.0 { r.signum() } else if r.abs() == 90.0 { f64::INFINITY * r.signum() } else { r.to_radians().tan() } }, ANY, NC;
        "asind" => |x: f64| x.asin().to_degrees(), ANY, NC;
        "acosd" => |x: f64| x.acos().to_degrees(), ANY, NC;
        "atand" => |x: f64| x.atan().to_degrees(), ANY, NC;
        "exp" => f64::exp, ANY, Some(cexp);
        "expm1" => f64::exp_m1, ANY, NC;
        "log" => f64::ln, |x| x >= 0.0, Some(clog);
        "log2" => f64::log2, |x| x >= 0.0, Some(|z| cscale(clog(z), std::f64::consts::LOG2_E));
        "log10" => f64::log10, |x| x >= 0.0, Some(|z| cscale(clog(z), std::f64::consts::LOG10_E));
        "log1p" => f64::ln_1p, |x| x >= -1.0, NC;
        "sqrt" => f64::sqrt, |x| x >= 0.0, Some(csqrt);
        "cbrt" => f64::cbrt, ANY, NC;
        "gamma" => gamma, ANY, NC;
        "gammaln" => lgamma, ANY, NC;
        "erf" => erf, ANY, NC;
        "erfc" => erfc, ANY, NC;
        "erfinv" => erfinv, ANY, NC;
        "deg2rad" => f64::to_radians, ANY, NC;
        "rad2deg" => f64::to_degrees, ANY, NC;
    );
    def!(t, "floor", 1, 1, |it, a, n| keep(&a[0], f64::floor));
    def!(t, "ceil", 1, 1, |it, a, n| keep(&a[0], f64::ceil));
    def!(t, "fix", 1, 1, |it, a, n| keep(&a[0], f64::trunc));
    def!(t, "round", 1, 3, |it, a, n| if a.len() == 1 { keep(&a[0], mround) } else { digits_round(&a) });
    def!(t, "sign", 1, 1, |it, a, n| keep(&a[0], |x| if x == 0.0 || x.is_nan() { x } else { x.signum() }));
    def!(t, "abs", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        if t.im.is_some() {
            return one(Tensor::new(t.dims.clone(), (0..t.re.len()).map(|i| t.re[i].hypot(t.imag(i))).collect()));
        }
        keep(&a[0], |x| x.abs()).map(|v| v.into_iter().map(|v| match v { Value::Num(t) if t.class.is_int() => (*t).clone().fit_class(t.class).into(), v => v }).collect())
    });
    def!(t, "real", 1, 1, |it, a, n| {
        let mut t = num(&a[0])?.clone();
        t.im = None;
        one(t)
    });
    def!(t, "imag", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        one(Tensor::new(t.dims.clone(), t.im.clone().unwrap_or_else(|| vec![0.0; t.re.len()])))
    });
    def!(t, "conj", 1, 1, |it, a, n| {
        let mut t = num(&a[0])?.clone();
        t.im = t.im.map(|v| v.iter().map(|x| -x).collect());
        one(t)
    });
    def!(t, "angle" | "arg" | "phase", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        one(Tensor::new(t.dims.clone(), (0..t.re.len()).map(|i| t.imag(i).atan2(t.re[i])).collect()))
    });
    def!(t, "complex", 1, 2, |it, a, n| {
        let x = num(&a[0])?;
        if a.len() == 1 && x.im.is_some() { return one(x.clone()) }
        let z = 0.0.into();
        let y = num(a.get(1).unwrap_or(&z))?;
        let (d, v) = ops::broadcast(&x.dims, &y.dims, |i, j| (x.re[i], y.re[j]))?;
        let (re, im) = v.into_iter().unzip();
        one(Tensor { dims: d, re, im: Some(im), class: Class::Double })
    });
    def!(t, "mod", 2, 2, |it, a, n| zip(&a[0], &a[1], mmod));
    def!(t, "rem", 2, 2, |it, a, n| zip(&a[0], &a[1], mrem));
    def!(t, "idivide", 2, 3, |it, a, n| match a.get(2).and_then(|v| v.str_opt()).as_deref() {
        Some("floor") => zip(&a[0], &a[1], |x, y| (x / y).floor()),
        Some("ceil") => zip(&a[0], &a[1], |x, y| (x / y).ceil()),
        Some("round") => zip(&a[0], &a[1], |x, y| (x / y).round()),
        _ => zip(&a[0], &a[1], |x, y| (x / y).trunc()),
    });
    def!(t, "atan2", 2, 2, |it, a, n| zip(&a[0], &a[1], f64::atan2));
    def!(t, "atan2d", 2, 2, |it, a, n| zip(&a[0], &a[1], |y, x| y.atan2(x).to_degrees()));
    def!(t, "hypot", 2, 2, |it, a, n| zip(&a[0], &a[1], f64::hypot));
    def!(t, "nthroot", 2, 2, |it, a, n| {
        if num(&a[0])?.re.iter().any(|x| *x < 0.0) && num(&a[1])?.re.iter().any(|y| y % 2.0 == 0.0) {
            return err("If X is negative, N must be an odd integer.");
        }
        zip(&a[0], &a[1], |x, y| {
            let r = x.abs().powf(1.0 / y);
            // One Newton step cleans up powf rounding.
            let r = if r > 0.0 && r.is_finite() { r - (r.powf(y) - x.abs()) / (y * r.powf(y - 1.0)) } else { r };
            if x < 0.0 { -r } else { r }
        })
    });
    def!(t, "beta", 2, 2, |it, a, n| zip(&a[0], &a[1], |x, y| (lgamma(x) + lgamma(y) - lgamma(x + y)).exp()));
    def!(t, "factorial", 1, 1, |it, a, n| {
        if num(&a[0])?.re.iter().any(|x| *x < 0.0 || x.fract() != 0.0) {
            return err("N must be an array of real non-negative integers.");
        }
        keep(&a[0], |x| gamma(x + 1.0))
    });
    def!(t, "gcd", 2, 2, |it, a, n| zip(&a[0], &a[1], gcd));
    def!(t, "lcm", 2, 2, |it, a, n| zip(&a[0], &a[1], |x, y| if x == 0.0 || y == 0.0 { 0.0 } else { (x / gcd(x, y) * y).abs() }));
    def!(t, "isprime", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        one(Value::logical(t.dims.clone(), t.re.iter().map(|x| is_prime(*x)).collect()))
    });
    def!(t, "primes", 1, 1, |it, a, n| {
        let m = a[0].scalar()?.max(0.0) as usize;
        check_size(&[m])?;
        let mut s = vec![true; m + 1];
        let mut p = vec![];
        for i in 2..=m {
            if s[i] {
                p.push(i as f64);
                (i * i..=m).step_by(i).for_each(|j| s[j] = false);
            }
        }
        one(Tensor::row(p))
    });
    def!(t, "factor", 1, 1, |it, a, n| {
        let mut m = a[0].scalar()?;
        if m < 0.0 || m.fract() != 0.0 {
            return err("N must be a nonnegative integer.");
        }
        let mut f = vec![];
        let mut k = 2.0;
        while k * k <= m {
            while m % k == 0.0 {
                f.push(k);
                m /= k;
            }
            k += 1.0;
        }
        if m > 1.0 || f.is_empty() {
            f.push(m);
        }
        one(Tensor::row(f))
    });
    def!(t, "nchoosek", 2, 2, |it, a, n| {
        let k = a[1].scalar()?;
        if a[0].numel() == 1 {
            let m = a[0].scalar()?;
            if k > m || k < 0.0 || m.fract() != 0.0 || k.fract() != 0.0 {
                return err("K must be an integer between 0 and N.");
            }
            return one(choose(m, k));
        }
        let v = &num(&a[0])?.re;
        if !(0.0..=v.len() as f64).contains(&k) {
            return one(Value::empty());
        }
        let k = k as usize;
        let mut rows: Vec<Vec<f64>> = vec![];
        fn go(v: &[f64], k: usize, cur: &mut Vec<f64>, out: &mut Vec<Vec<f64>>) {
            if k == 0 {
                out.push(cur.clone());
                return;
            }
            for i in 0..v.len() {
                if v.len() - i < k {
                    break;
                }
                cur.push(v[i]);
                go(&v[i + 1..], k - 1, cur, out);
                cur.pop();
            }
        }
        go(v, k, &mut vec![], &mut rows);
        let r = rows.len();
        one(Tensor::new(vec![r, k], (0..k).flat_map(|c| rows.iter().map(move |x| x[c])).collect()))
    });
    def!(t, "perms", 1, 1, |it, a, n| {
        let v = num(&a[0])?.re.clone();
        let m = v.len();
        if m > 11 {
            return err("PERMS supports at most 11 elements.");
        }
        let mut rows = vec![];
        fn go(rest: Vec<usize>, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if rest.is_empty() {
                out.push(cur.clone());
                return;
            }
            for i in (0..rest.len()).rev() {
                let mut r = rest.clone();
                cur.push(r.remove(i));
                go(r, cur, out);
                cur.pop();
            }
        }
        if m > 10 {
            return err("PERMS is limited to 10 elements.");
        }
        go((0..m).collect(), &mut vec![], &mut rows);
        one(Tensor::new(vec![rows.len(), m], (0..m).flat_map(|c| rows.iter().map(|x| v[x[c]]).collect::<Vec<_>>()).collect()))
    });
    def!(t, "bitand", 2, 2, |it, a, n| bits(&a[0], &a[1], |x, y| x & y));
    def!(t, "bitor", 2, 2, |it, a, n| bits(&a[0], &a[1], |x, y| x | y));
    def!(t, "bitxor", 2, 2, |it, a, n| bits(&a[0], &a[1], |x, y| x ^ y));
    def!(t, "bitshift", 2, 2, |it, a, n| zip(&a[0], &a[1], |x, k| (x * 2f64.powf(k)).floor()));
    def!(t, "bitget", 2, 2, |it, a, n| {
        if num(&a[1])?.re.iter().any(|k| !(1.0..=64.0).contains(k)) {
            return err("BIT must be between 1 and 64.");
        }
        zip(&a[0], &a[1], |x, k| ((x as u64) >> (k as u64 - 1) & 1) as f64)
    });
    def!(t, "rat", 1, 2, |it, a, n| {
        let x = a[0].scalar()?;
        let (p, q) = rational(x, a.get(1).map_or(Ok(x.abs() * 1e-6), |v| v.scalar())?);
        if n >= 2 { Ok(vec![p.into(), q.into()]) } else { one(&*format!("{p}/{q}")) }
    });
    def!(t, "rats", 1, 1, |it, a, n| {
        let (p, q) = rational(a[0].scalar()?, a[0].scalar()?.abs() * 1e-6);
        one(&*if q == 1.0 { format!("{p}") } else { format!("{p}/{q}") })
    });

    // Operator function forms
    macro_rules! op { ($($name:literal => $op:ident;)+) => { $( def!(t, $name, 2, 2, |it, a, n| { let r = ops::binary(crate::ast::BinOp::$op, &a[0], &a[1]); it.flush_linalg_warning(); one(r?) }); )+ }; }
    op!("minus" => Sub; "rdivide" => Div; "ldivide" => LDiv; "mrdivide" => MatDiv; "mldivide" => MatLDiv; "power" => Pow; "mpower" => MatPow;
        "eq" => Eq; "ne" => Ne; "lt" => Lt; "le" => Le; "gt" => Gt; "ge" => Ge;);
    macro_rules! opn { ($($name:literal => $op:ident;)+) => { $( def!(t, $name, 2, 999, |it, a, n| { let mut r = a[0].clone(); for x in &a[1..] { r = ops::binary(crate::ast::BinOp::$op, &r, x)?; } one(r) }); )+ }; }
    opn!("plus" => Add; "times" => Mul; "mtimes" => MatMul; "and" => And; "or" => Or;);
    def!(t, "not", 1, 1, |it, a, n| one(ops::not(&a[0])?));
    def!(t, "uminus", 1, 1, |it, a, n| one(ops::negate(&a[0])?));
    def!(t, "uplus", 1, 1, |it, a, n| Ok(a));
    def!(t, "xor", 2, 2, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let (d, v) = ops::broadcast(&x.dims, &y.dims, |i, j| (x.re[i] != 0.0) != (y.re[j] != 0.0))?;
        one(Value::logical(d, v))
    });
    def!(t, "transpose", 1, 1, |it, a, n| one(ops::transpose(&a[0], false)?));
    def!(t, "ctranspose", 1, 1, |it, a, n| one(ops::transpose(&a[0], true)?));
    def!(t, "colon", 2, 3, |it, a, n| {
        let (x, s, y) = if a.len() == 2 { (a[0].scalar()?, 1.0, a[1].scalar()?) } else { (a[0].scalar()?, a[1].scalar()?, a[2].scalar()?) };
        one(ops::range(x, s, y)?)
    });
}
