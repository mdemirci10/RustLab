//! Linear algebra front ends, polynomials, interpolation, FFT, quadrature, ODEs, optimisation.
use super::array::mean;
use super::*;
use crate::linalg as la;
use crate::ops::{cdiv, cmul, transpose_t, C};

fn sq(v: &Value) -> R<&Tensor> {
    let t = num(v)?;
    la::need_square(t)?;
    Ok(t)
}
fn col_c(v: Vec<C>) -> Tensor {
    let (re, im) = v.into_iter().unzip::<f64, f64, Vec<_>, Vec<_>>();
    Tensor::complex(vec![re.len(), 1], re, im)
}
fn diag_m(v: &[C], r: usize, c: usize) -> Tensor {
    let (mut re, mut im) = (vec![0.0; r * c], vec![0.0; r * c]);
    for (i, x) in v.iter().enumerate() {
        re[i + i * r] = x.0;
        im[i + i * r] = x.1;
    }
    Tensor::complex(vec![r, c], re, im)
}
/// Columns `from..to` of a matrix.
fn columns(t: &Tensor, from: usize, to: usize) -> Tensor {
    let m = t.dims[0];
    let part = |v: &Vec<f64>| v[from * m..to * m].to_vec();
    Tensor::complex(vec![m, to - from], part(&t.re), t.im.as_ref().map_or(vec![0.0; m * (to - from)], part))
}
fn singular_values(t: &Tensor) -> R<Vec<f64>> {
    Ok(la::svd(t)?.1)
}
fn rank_tol(s: &[f64], d: &[usize]) -> f64 {
    let m = s.first().copied().unwrap_or(0.0);
    d[0].max(d[1]) as f64 * if m == 0.0 { 5e-324 } else { f64::from_bits(m.to_bits() + 1) - m }
}
fn norm(t: &Tensor, p: Option<&Value>) -> R<f64> {
    let mag: Vec<f64> = (0..t.re.len()).map(|i| if t.im.is_some() { t.re[i].hypot(t.imag(i)) } else { t.re[i].abs() }).collect();
    let name = p.and_then(|v| v.str_opt());
    let two = |v: &[f64]| {
        let m = v.iter().fold(0.0f64, |m, x| m.max(*x));
        if m == 0.0 || !m.is_finite() { m } else { m * v.iter().map(|x| (x / m) * (x / m)).sum::<f64>().sqrt() }
    };
    let val = match (&name, p) {
        (Some(s), _) if s == "fro" => return Ok(two(&mag)),
        (Some(s), _) if s.eq_ignore_ascii_case("inf") => f64::INFINITY,
        (Some(_), _) => return err("The only matrix norms available are 1, 2, inf, and 'fro'."),
        (None, Some(v)) => v.scalar()?,
        _ => 2.0,
    };
    if t.is_vector() || t.re.is_empty() {
        return Ok(if val == 2.0 {
            // Direct sum first: exact for small integers such as norm([3 4]).
            let s: f64 = mag.iter().map(|x| x * x).sum();
            if s.is_finite() && s > 1e-290 { s.sqrt() } else { two(&mag) }
        } else if val == f64::INFINITY {
            mag.iter().copied().fold(0.0, f64::max)
        } else if val == f64::NEG_INFINITY {
            mag.iter().copied().fold(f64::INFINITY, f64::min)
        } else if val == 1.0 {
            mag.iter().sum()
        } else {
            mag.iter().map(|x| x.powf(val)).sum::<f64>().powf(1.0 / val)
        });
    }
    la::need_2d(t)?;
    let m = Tensor::new(t.dims.clone(), mag);
    let mx = |d| reduce(&m, Some(d), |v| v.iter().sum()).re.into_iter().fold(0.0, f64::max);
    if val == 1.0 {
        Ok(mx(0))
    } else if val == f64::INFINITY {
        Ok(mx(1))
    } else if val == 2.0 {
        Ok(singular_values(t)?.first().copied().unwrap_or(0.0))
    } else {
        err("The only matrix norms available are 1, 2, inf, and 'fro'.")
    }
}

// --- polynomials ---
pub fn polyval(p: &[f64], x: f64) -> f64 {
    p.iter().fold(0.0, |s, c| s * x + c)
}
fn roots(p: &[f64]) -> R<Vec<C>> {
    let s = p.iter().position(|x| *x != 0.0).unwrap_or(p.len());
    let e = p.iter().rposition(|x| *x != 0.0).map_or(0, |i| i + 1);
    if s >= e {
        return Ok(vec![]);
    }
    let q = &p[s..e];
    let zeros = p.len() - e;
    let m = q.len() - 1;
    let mut r = vec![];
    if m > 0 {
        let mut c = Tensor::zeros(&[m, m]);
        for j in 0..m {
            c.re[j * m] = -q[j + 1] / q[0];
            if j + 1 < m {
                c.re[j + 1 + j * m] = 1.0;
            }
        }
        r = la::eig(&c)?.0;
        // Largest magnitude first, conjugate pairs with the positive imaginary part leading.
        r.sort_by(|a, b| {
            let (x, y) = (a.0.hypot(a.1), b.0.hypot(b.1));
            if (x - y).abs() > 1e-9 * x.max(y) { y.total_cmp(&x) } else { b.0.partial_cmp(&a.0).unwrap().then(b.1.total_cmp(&a.1)) }
        });
        let conj_ok = |r: &mut Vec<C>| {
            let mut i = 0;
            while i + 1 < r.len() {
                if r[i].1 < 0.0 && r[i + 1].1 == -r[i].1 {
                    r.swap(i, i + 1);
                    i += 1;
                }
                i += 1;
            }
        };
        conj_ok(&mut r);
    }
    r.extend(std::iter::repeat((0.0, 0.0)).take(zeros));
    Ok(r)
}
pub fn conv(a: &[f64], b: &[f64]) -> Vec<f64> {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut o = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            o[i + j] += x * y;
        }
    }
    o
}

// --- FFT ---
fn fft_pow2(x: &mut [C], inv: bool) {
    let n = x.len();
    let mut j = 0;
    for i in 1..n {
        let mut b = n >> 1;
        while j & b != 0 {
            j ^= b;
            b >>= 1;
        }
        j |= b;
        if i < j {
            x.swap(i, j);
        }
    }
    let s = if inv { 1.0 } else { -1.0 };
    let mut l = 2;
    while l <= n {
        let tw: Vec<C> = (0..l / 2).map(|k| { let a = s * std::f64::consts::TAU * k as f64 / l as f64; (a.cos(), a.sin()) }).collect();
        for c in x.chunks_mut(l) {
            for k in 0..l / 2 {
                let (u, v) = (c[k], cmul(c[k + l / 2], tw[k]));
                c[k] = (u.0 + v.0, u.1 + v.1);
                c[k + l / 2] = (u.0 - v.0, u.1 - v.1);
            }
        }
        l *= 2;
    }
}
pub fn fft(x: &[C], inv: bool) -> Vec<C> {
    let n = x.len();
    if n <= 1 {
        return x.to_vec();
    }
    let scale = |mut v: Vec<C>| {
        if inv {
            v.iter_mut().for_each(|c| *c = (c.0 / n as f64, c.1 / n as f64));
        }
        v
    };
    if n.is_power_of_two() {
        let mut v = x.to_vec();
        fft_pow2(&mut v, inv);
        return scale(v);
    }
    // Bluestein's algorithm for arbitrary lengths.
    let m = (2 * n - 1).next_power_of_two();
    let s = if inv { 1.0 } else { -1.0 };
    let w: Vec<C> = (0..n).map(|k| { let a = s * std::f64::consts::PI * ((k * k) % (2 * n)) as f64 / n as f64; (a.cos(), a.sin()) }).collect();
    let mut a = vec![(0.0, 0.0); m];
    let mut b = vec![(0.0, 0.0); m];
    for k in 0..n {
        a[k] = cmul(x[k], w[k]);
        b[k] = (w[k].0, -w[k].1);
        if k > 0 {
            b[m - k] = b[k];
        }
    }
    fft_pow2(&mut a, false);
    fft_pow2(&mut b, false);
    let mut c: Vec<C> = a.iter().zip(&b).map(|(p, q)| cmul(*p, *q)).collect();
    fft_pow2(&mut c, true);
    scale((0..n).map(|k| cmul((c[k].0 / m as f64, c[k].1 / m as f64), w[k])).collect())
}
fn fft_dim(t: &Tensor, n: Option<usize>, dim: Option<usize>, inv: bool) -> Tensor {
    let d = dim.unwrap_or_else(|| first_dim(&t.dims));
    let len = t.dims.get(d).copied().unwrap_or(1);
    let m = n.unwrap_or(len);
    let mut nd = t.dims.clone();
    nd.resize(nd.len().max(d + 1), 1);
    nd[d] = m;
    let total: usize = nd.iter().product();
    let (mut re, mut im) = (vec![0.0; total], vec![0.0; total]);
    for ((s, st, l), (s2, st2, _)) in fibers(&t.dims, d).into_iter().zip(fibers(&nd, d)) {
        let x: Vec<C> = (0..m).map(|k| if k < l { (t.re[s + k * st], t.imag(s + k * st)) } else { (0.0, 0.0) }).collect();
        for (k, c) in fft(&x, inv).into_iter().enumerate() {
            re[s2 + k * st2] = c.0;
            im[s2 + k * st2] = c.1;
        }
    }
    if inv && t.im.is_some() {
        // Conjugate-symmetric spectra transform back to real signals.
        let mx = re.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        if im.iter().all(|x| x.abs() <= mx * 1e-14) {
            return Tensor::new(nd, re);
        }
    }
    Tensor::complex(nd, re, im)
}

// --- interpolation ---
/// Piecewise-cubic slopes: not-a-knot spline or monotone pchip.
fn slopes(x: &[f64], y: &[f64], pchip: bool) -> R<Vec<f64>> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let d: Vec<f64> = (0..n - 1).map(|i| (y[i + 1] - y[i]) / h[i]).collect();
    if n == 2 {
        return Ok(vec![d[0]; 2]);
    }
    if pchip {
        let mut s = vec![0.0; n];
        for i in 1..n - 1 {
            if d[i - 1] * d[i] > 0.0 {
                let (w1, w2) = (2.0 * h[i] + h[i - 1], h[i] + 2.0 * h[i - 1]);
                s[i] = (w1 + w2) / (w1 / d[i - 1] + w2 / d[i]);
            }
        }
        let end = |h0: f64, h1: f64, d0: f64, d1: f64| {
            let v = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
            if v * d0 <= 0.0 { 0.0 } else if d0 * d1 <= 0.0 && v.abs() > 3.0 * d0.abs() { 3.0 * d0 } else { v }
        };
        s[0] = end(h[0], h[1], d[0], d[1]);
        s[n - 1] = end(h[n - 2], h[n - 3], d[n - 2], d[n - 3]);
        return Ok(s);
    }
    if n == 3 {
        // A single parabola through three points.
        let c = (d[1] - d[0]) / (x[2] - x[0]);
        return Ok(vec![d[0] - c * h[0], d[0] + c * h[0], d[1] + c * h[1]]);
    }
    let mut a = Tensor::zeros(&[n, n]);
    let mut b = vec![0.0; n];
    a.re[0] = h[1];
    a.re[n] = x[2] - x[0];
    b[0] = ((h[0] + 2.0 * (x[2] - x[0])) * h[1] * d[0] + h[0] * h[0] * d[1]) / (x[2] - x[0]);
    for i in 1..n - 1 {
        a.re[i + (i - 1) * n] = h[i];
        a.re[i + i * n] = 2.0 * (h[i - 1] + h[i]);
        a.re[i + (i + 1) * n] = h[i - 1];
        b[i] = 3.0 * (h[i] * d[i - 1] + h[i - 1] * d[i]);
    }
    let e = x[n - 1] - x[n - 3];
    a.re[n - 1 + (n - 2) * n] = e;
    a.re[n - 1 + (n - 1) * n] = h[n - 3];
    b[n - 1] = (h[n - 2] * h[n - 2] * d[n - 3] + (2.0 * e + h[n - 2]) * h[n - 3] * d[n - 2]) / e;
    Ok(la::solve(&a, &Tensor::col(b))?.re)
}
pub fn interp1(x: &[f64], y: &[f64], q: &[f64], method: &str, extrap: Option<f64>, extrapolate: bool) -> R<Vec<f64>> {
    let n = x.len();
    if n < 2 || y.len() != n {
        return err("Interpolation requires at least two sample points, and X and V must be of the same length.");
    }
    let mut o: Vec<usize> = (0..n).collect();
    o.sort_by(|a, b| x[*a].total_cmp(&x[*b]));
    let (x, y): (Vec<f64>, Vec<f64>) = o.iter().map(|i| (x[*i], y[*i])).unzip();
    if x.windows(2).any(|w| w[0] == w[1]) {
        return err("Sample points must be unique.");
    }
    let cubic = matches!(method, "spline" | "pchip" | "cubic");
    let s = if cubic { slopes(&x, &y, method != "spline")? } else { vec![] };
    Ok(q.iter()
        .map(|&v| {
            if v.is_nan() || (!extrapolate && (v < x[0] || v > x[n - 1])) {
                return extrap.unwrap_or(f64::NAN);
            }
            let i = x.partition_point(|p| *p <= v).clamp(1, n - 1) - 1;
            let h = x[i + 1] - x[i];
            let t = v - x[i];
            match method {
                "nearest" => if t < h / 2.0 { y[i] } else { y[i + 1] },
                "previous" => if v >= x[i + 1] { y[i + 1] } else { y[i] },
                "next" => if v <= x[i] { y[i] } else { y[i + 1] },
                _ if cubic => {
                    let d = (y[i + 1] - y[i]) / h;
                    let c = (3.0 * d - 2.0 * s[i] - s[i + 1]) / h;
                    let b = (s[i] - 2.0 * d + s[i + 1]) / (h * h);
                    y[i] + t * (s[i] + t * (c + t * b))
                }
                _ => if v == x[i + 1] { y[i + 1] } else { y[i] + (y[i + 1] - y[i]) * t / h },
            }
        })
        .collect())
}

// --- quadrature ---
const GK_X: [f64; 8] = [0.991455371120812639206854697526329, 0.949107912342758524526189684047851, 0.864864423359769072789712788640926, 0.741531185599394439863864773280788, 0.586087235467691130294144691258730, 0.405845151377397166906606412076961, 0.207784955007898467600689403773245, 0.0];
const GK_K: [f64; 8] = [0.022935322010529224963732008058970, 0.063092092629978553290700663189204, 0.104790010322250183839876322541518, 0.140653259715525918745189590510238, 0.169004726639267902826583426598550, 0.190350578064785409913256402421014, 0.204432940075298892414161999234649, 0.209482141084727828012999174891714];
const GK_G: [f64; 4] = [0.129484966168869693270611432679082, 0.279705391489276667901467771423780, 0.381830050505118944950369775488975, 0.417959183673469387755102040816327];

/// Adaptive Gauss-Kronrod over a vectorised integrand.
fn quadgk(f: &mut dyn FnMut(Vec<f64>) -> R<Vec<f64>>, a: f64, b: f64, abs: f64, rel: f64) -> R<f64> {
    if a == b {
        return Ok(0.0);
    }
    if a > b {
        return Ok(-quadgk(f, b, a, abs, rel)?);
    }
    // Infinite limits are mapped onto a finite interval.
    let (ia, ib) = (a.is_infinite(), b.is_infinite());
    let mut g = |t: Vec<f64>| -> R<Vec<f64>> {
        if !ia && !ib {
            return f(t);
        }
        let (x, w): (Vec<f64>, Vec<f64>) = t
            .iter()
            .map(|&t| match (ia, ib) {
                (true, true) => (t / (1.0 - t * t), (1.0 + t * t) / (1.0 - t * t).powi(2)),
                (false, true) => (a + t / (1.0 - t), 1.0 / (1.0 - t).powi(2)),
                _ => (b - (1.0 - t) / t, 1.0 / (t * t)),
            })
            .unzip();
        Ok(f(x)?.iter().zip(w).map(|(y, w)| if y.is_finite() || w.is_finite() && *y != 0.0 { y * w } else { 0.0 }).collect())
    };
    let (lo, hi) = if ia && ib { (-1.0, 1.0) } else if ia || ib { (0.0, 1.0) } else { (a, b) };
    let mut rule = |l: f64, h: f64| -> R<(f64, f64)> {
        let (c, r) = ((l + h) / 2.0, (h - l) / 2.0);
        let mut x = vec![c];
        for k in &GK_X[..7] {
            x.push(c - r * k);
            x.push(c + r * k);
        }
        let y = g(x)?;
        if y.len() != 15 {
            return err("Output of the function must be the same size as the input. If FUN is an array-valued integrand, set the 'ArrayValued' option to true.");
        }
        let mut k = y[0] * GK_K[7];
        let mut gs = y[0] * GK_G[3];
        for i in 0..7 {
            let s = y[1 + 2 * i] + y[2 + 2 * i];
            k += s * GK_K[i];
            if i % 2 == 1 {
                gs += s * GK_G[i / 2];
            }
        }
        Ok((k * r, ((k - gs) * r).abs()))
    };
    let n = 10;
    let mut iv: Vec<(f64, f64, f64, f64)> = vec![];
    for i in 0..n {
        let (l, h) = (lo + (hi - lo) * i as f64 / n as f64, lo + (hi - lo) * (i + 1) as f64 / n as f64);
        let (q, e) = rule(l, h)?;
        iv.push((l, h, q, e));
    }
    for _ in 0..2000 {
        let q: f64 = iv.iter().map(|x| x.2).sum();
        let e: f64 = iv.iter().map(|x| x.3).sum();
        if e <= abs.max(rel * q.abs()) || !e.is_finite() {
            break;
        }
        let k = (0..iv.len()).max_by(|a, b| iv[*a].3.total_cmp(&iv[*b].3)).unwrap();
        let (l, h, ..) = iv.swap_remove(k);
        let m = (l + h) / 2.0;
        if m <= l || m >= h {
            iv.push((l, h, 0.0, 0.0));
            break;
        }
        for (l, h) in [(l, m), (m, h)] {
            let (q, e) = rule(l, h)?;
            iv.push((l, h, q, e));
        }
    }
    iv.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(iv.iter().map(|x| x.2).sum())
}

fn opt_num(o: Option<&Value>, k: &str, d: f64) -> f64 {
    match o {
        Some(Value::Struct(s)) => s.get(k).filter(|v| !v.is_empty()).and_then(|v| v.scalar().ok()).unwrap_or(d),
        _ => d,
    }
}

/// Dormand-Prince 5(4) with the step-size control and 4x output refinement of ode45.
fn ode45(it: &mut Interp, f: &Value, span: &[f64], y0: &[f64], opts: Option<&Value>) -> R<(Vec<f64>, Vec<Vec<f64>>)> {
    const A: [[f64; 6]; 6] = [
        [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
        [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
        [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
        [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
        [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
    ];
    const CC: [f64; 6] = [0.2, 0.3, 0.8, 8.0 / 9.0, 1.0, 1.0];
    const E: [f64; 7] = [71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0];
    const BI: [[f64; 4]; 7] = [
        [1.0, -183.0 / 64.0, 37.0 / 12.0, -145.0 / 128.0],
        [0.0; 4],
        [0.0, 1500.0 / 371.0, -1000.0 / 159.0, 1000.0 / 371.0],
        [0.0, -125.0 / 32.0, 125.0 / 12.0, -375.0 / 64.0],
        [0.0, 9477.0 / 3392.0, -729.0 / 106.0, 25515.0 / 6784.0],
        [0.0, -11.0 / 7.0, 11.0 / 3.0, -55.0 / 28.0],
        [0.0, 1.5, -4.0, 2.5],
    ];
    let (rtol, atol) = (opt_num(opts, "RelTol", 1e-3), opt_num(opts, "AbsTol", 1e-6));
    let (t0, tf) = (span[0], span[span.len() - 1]);
    let dir = (tf - t0).signum();
    let hmax = opt_num(opts, "MaxStep", 0.1 * (tf - t0).abs());
    let n = y0.len();
    let mut rhs = |t: f64, y: &[f64]| -> R<Vec<f64>> {
        let r = it.call1(f, vec![t.into(), Tensor::col(y.to_vec()).into()])?;
        let r = r.tensor()?.re.clone();
        if r.len() != n {
            return err(format!("Function returns a vector of length {}, but the length of initial conditions vector is {n}. The vector returned by the function and the initial conditions vector must have the same number of elements.", r.len()));
        }
        Ok(r)
    };
    let mut k = vec![rhs(t0, y0)?];
    let thr = atol / rtol;
    let rh = (0..n).map(|i| (k[0][i] / y0[i].abs().max(thr)).abs()).fold(0.0, f64::max) / (0.8 * rtol.powf(0.2));
    let mut h = hmax.min((tf - t0).abs());
    if h * rh > 1.0 {
        h = 1.0 / rh;
    }
    h = opt_num(opts, "InitialStep", h);
    let (mut t, mut y) = (t0, y0.to_vec());
    let (mut ts, mut ys) = (vec![t0], vec![y.clone()]);
    let mut next = 1;
    loop {
        let hmin = 16.0 * f64::EPSILON * t.abs().max(f64::MIN_POSITIVE);
        h = h.clamp(hmin.min(hmax), hmax);
        let mut done = false;
        if 1.1 * h >= (tf - t).abs() {
            h = (tf - t).abs();
            done = true;
        }
        let mut failed = false;
        let (yn, tn) = loop {
            let hs = h * dir;
            k.truncate(1);
            let mut yn = y.clone();
            for s in 0..6 {
                for i in 0..n {
                    yn[i] = y[i] + hs * (0..=s).map(|j| A[s][j] * k[j][i]).sum::<f64>();
                }
                k.push(rhs(t + CC[s] * hs, &yn)?);
            }
            let e = h * (0..n).map(|i| ((0..7).map(|j| E[j] * k[j][i]).sum::<f64>() / y[i].abs().max(yn[i].abs()).max(thr)).abs()).fold(0.0, |m: f64, x| if x.is_nan() { f64::NAN } else { m.max(x) });
            if e <= rtol {
                let tn = if done { tf } else { t + hs };
                if !failed {
                    let g = 1.25 * (e / rtol).powf(0.2);
                    h = if g > 0.2 { h / g } else { 5.0 * h };
                }
                break (yn, tn);
            }
            if h <= hmin || e.is_nan() && h < 1e-12 {
                ode_warn(t);
                return Ok((ts, ys));
            }
            h = if failed || e.is_nan() { 0.5 * h } else { (h * 0.1f64.max(0.8 * (rtol / e).powf(0.2))).max(hmin) };
            failed = true;
            done = false;
        };
        let hs = tn - t;
        let dense = |s: f64| -> Vec<f64> { (0..n).map(|i| y[i] + hs * (0..7).map(|j| k[j][i] * (BI[j][0] * s + BI[j][1] * s * s + BI[j][2] * s * s * s + BI[j][3] * s * s * s * s)).sum::<f64>()).collect() };
        if span.len() > 2 {
            while next < span.len() && (span[next] - tn) * dir <= 0.0 {
                ts.push(span[next]);
                ys.push(if span[next] == tn { yn.clone() } else { dense((span[next] - t) / hs) });
                next += 1;
            }
        } else {
            for r in 1..4 {
                ts.push(t + hs * r as f64 / 4.0);
                ys.push(dense(r as f64 / 4.0));
            }
            ts.push(tn);
            ys.push(yn.clone());
        }
        t = tn;
        y = yn;
        let l = k.pop().unwrap();
        k = vec![l];
        if done {
            return Ok((ts, ys));
        }
    }
}
fn ode_warn(t: f64) {
    la::WARN.with(|w| *w.borrow_mut() = Some(format!("Failure at t={}. Unable to meet integration tolerances without reducing the step size below the smallest value allowed at time t.", crate::format::g(t, 7))));
}

fn fzero(it: &mut Interp, f: &Value, x0: &[f64], tol: f64) -> R<(f64, f64, usize)> {
    let count = std::cell::Cell::new(0);
    let mut g = |x: f64| -> R<f64> { count.set(count.get() + 1); it.call1(f, vec![x.into()])?.scalar() };
    let (mut a, mut b, mut fa, mut fb);
    if x0.len() == 2 {
        (a, b) = (x0[0], x0[1]);
        (fa, fb) = (g(a)?, g(b)?);
        if fa * fb > 0.0 {
            return err_id("MATLAB:fzero:ValuesAtEndPtsSameSign", "Function values at the interval endpoints must differ in sign.");
        }
    } else {
        a = x0[0];
        fa = g(a)?;
        if fa == 0.0 {
            return Ok((a, fa, 1));
        }
        (b, fb) = (a, fa);
        let mut d = if a != 0.0 { a / 50.0 } else { 0.02 };
        while (fa > 0.0) == (fb > 0.0) {
            d *= std::f64::consts::SQRT_2;
            a = x0[0] - d;
            fa = g(a)?;
            if (fa > 0.0) != (fb > 0.0) {
                break;
            }
            b = x0[0] + d;
            fb = g(b)?;
            if !d.is_finite() || !fa.is_finite() || !fb.is_finite() {
                return Ok((f64::NAN, f64::NAN, count.get()));
            }
        }
    }
    // Brent's method
    let (mut c, mut fc, mut d, mut e) = (a, fa, b - a, b - a);
    while fb != 0.0 && a != b {
        if (fb > 0.0) == (fc > 0.0) {
            (c, fc, d) = (a, fa, b - a);
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, b, c) = (b, c, b);
            (fa, fb, fc) = (fb, fc, fb);
        }
        let m = 0.5 * (c - b);
        let tl = 2.0 * tol * b.abs().max(1.0);
        if m.abs() <= tl || fb == 0.0 {
            break;
        }
        if e.abs() < tl || fa.abs() <= fb.abs() {
            d = m;
            e = m;
        } else {
            let s = fb / fa;
            let (mut p, mut q);
            if a == c {
                p = 2.0 * m * s;
                q = 1.0 - s;
            } else {
                let (u, r) = (fa / fc, fb / fc);
                p = s * (2.0 * m * u * (u - r) - (b - a) * (r - 1.0));
                q = (u - 1.0) * (r - 1.0) * (s - 1.0);
            }
            if p > 0.0 { q = -q } else { p = -p }
            if 2.0 * p < 3.0 * m * q - (tl * q).abs() && p < (0.5 * e * q).abs() {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        }
        (a, fa) = (b, fb);
        b += if d.abs() > tl { d } else if b > c { -tl } else { tl };
        fb = g(b)?;
    }
    Ok((b, fb, count.get()))
}
/// Nelder-Mead simplex search with fminsearch's coefficients and stopping rule.
fn fminsearch(it: &mut Interp, f: &Value, x0: &Tensor, opts: Option<&Value>) -> R<(Vec<f64>, f64, bool, usize, usize)> {
    let n = x0.re.len();
    let d = x0.dims.clone();
    let mut g = |x: &[f64]| -> R<f64> { it.call1(f, vec![Tensor::new(d.clone(), x.to_vec()).into()])?.scalar() };
    let (tx, tf) = (opt_num(opts, "TolX", 1e-4), opt_num(opts, "TolFun", 1e-4));
    let maxit = opt_num(opts, "MaxIter", 200.0 * n as f64) as usize;
    let maxf = opt_num(opts, "MaxFunEvals", 200.0 * n as f64) as usize;
    let mut s: Vec<(Vec<f64>, f64)> = vec![(x0.re.clone(), g(&x0.re)?)];
    for i in 0..n {
        let mut x = x0.re.clone();
        x[i] = if x[i] != 0.0 { x[i] * 1.05 } else { 0.00025 };
        let v = g(&x)?;
        s.push((x, v));
    }
    s.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (mut iters, mut evals) = (1, n + 1);
    while iters < maxit && evals < maxf {
        let df = s[1..].iter().map(|v| (v.1 - s[0].1).abs()).fold(0.0, f64::max);
        let dx = s[1..].iter().flat_map(|v| v.0.iter().zip(&s[0].0).map(|(a, b)| (a - b).abs())).fold(0.0, f64::max);
        if df <= tf.max(10.0 * f64::EPSILON * s[0].1.abs()) && dx <= tx.max(10.0 * f64::EPSILON * s[0].0.iter().fold(0.0f64, |m, x| m.max(*x))) {
            return Ok((s[0].0.clone(), s[0].1, true, iters, evals));
        }
        let xb: Vec<f64> = (0..n).map(|i| s[..n].iter().map(|v| v.0[i]).sum::<f64>() / n as f64).collect();
        let at = |c: f64| -> Vec<f64> { (0..n).map(|i| (1.0 + c) * xb[i] - c * s[n].0[i]).collect() };
        let xr = at(1.0);
        let fr = g(&xr)?;
        evals += 1;
        let mut shrink = false;
        if fr < s[0].1 {
            let xe = at(2.0);
            let fe = g(&xe)?;
            evals += 1;
            s[n] = if fe < fr { (xe, fe) } else { (xr, fr) };
        } else if fr < s[n - 1].1 {
            s[n] = (xr, fr);
        } else {
            let c = if fr < s[n].1 { 0.5 } else { -0.5 };
            let xc = at(c);
            let fc = g(&xc)?;
            evals += 1;
            if (c > 0.0 && fc <= fr) || (c < 0.0 && fc < s[n].1) { s[n] = (xc, fc) } else { shrink = true }
        }
        if shrink {
            let b = s[0].0.clone();
            for v in &mut s[1..] {
                v.0.iter_mut().zip(&b).for_each(|(x, b)| *x = b + 0.5 * (*x - b));
                v.1 = g(&v.0)?;
            }
            evals += n;
        }
        s.sort_by(|a, b| a.1.total_cmp(&b.1));
        iters += 1;
    }
    Ok((s[0].0.clone(), s[0].1, false, iters, evals))
}

fn fft2(a: &[Value], inverse: bool) -> R<Vec<Value>> {
    let size = |k: usize| a.get(k).map(|v| v.index_size()).transpose();
    if a.len() == 2 {
        return err("Give both the number of rows and the number of columns.");
    }
    let (r, c) = (size(1)?, size(2)?);
    check_size(&[r.unwrap_or(1), c.unwrap_or(1)])?;
    one(fft_dim(&fft_dim(num(&a[0])?, r, Some(0), inverse), c, Some(1), inverse))
}
pub fn register(t: &mut Table) {
    def!(t, "det", 1, 1, |it, a, n| {
        let d = la::det(num(&a[0])?)?;
        one(Tensor::complex(vec![1, 1], vec![d.0], vec![d.1]))
    });
    def!(t, "inv", 1, 1, |it, a, n| {
        let r = la::inv(num(&a[0])?);
        it.flush_linalg_warning();
        one(r?)
    });
    def!(t, "rcond", 1, 1, |it, a, n| one(la::rcond(num(&a[0])?)?));
    def!(t, "trace", 1, 1, |it, a, n| {
        let t = sq(&a[0])?;
        let d = (0..t.dims[0]).map(|i| i * (t.dims[0] + 1));
        one(Tensor::complex(vec![1, 1], vec![d.clone().map(|i| t.re[i]).sum()], vec![d.map(|i| t.imag(i)).sum()]))
    });
    def!(t, "rank", 1, 2, |it, a, n| {
        let t = num(&a[0])?;
        let s = singular_values(t)?;
        let tol = a.get(1).map_or(Ok(rank_tol(&s, &t.dims)), |v| v.scalar())?;
        one(s.iter().filter(|x| **x > tol).count() as f64)
    });
    def!(t, "norm", 1, 2, |it, a, n| one(norm(num(&a[0])?, a.get(1))?));
    def!(t, "vecnorm", 1, 3, |it, a, n| {
        let p = a.get(1).filter(|v| !v.is_empty()).map_or(Ok(2.0), |v| v.scalar())?;
        let t = num(&a[0])?;
        let mag = Tensor::new(t.dims.clone(), (0..t.re.len()).map(|i| t.re[i].hypot(t.imag(i))).collect());
        one(reduce(&mag, dim_arg(&a, 2)?, |v| if p.is_infinite() { v.iter().fold(0.0, |m, x| m.max(x.abs())) } else { v.iter().map(|x| x.abs().powf(p)).sum::<f64>().powf(1.0 / p) }))
    });
    def!(t, "cond", 1, 2, |it, a, n| {
        if a.len() > 1 {
            let i = la::inv(num(&a[0])?)?;
            return one(norm(num(&a[0])?, a.get(1))? * norm(&i, a.get(1))?);
        }
        let s = singular_values(num(&a[0])?)?;
        one(match (s.first(), s.last()) {
            (Some(x), Some(y)) if *y > 0.0 => x / y,
            (Some(_), _) => f64::INFINITY,
            _ => 0.0,
        })
    });
    def!(t, "lu", 1, 2, |it, a, n| {
        let t = num(&a[0])?;
        la::need_2d(t)?;
        let (m, c) = (t.dims[0], t.dims[1]);
        let k = m.min(c);
        let (x, p, _) = la::lu(t);
        let mk = |r: usize, c: usize, f: &dyn Fn(usize, usize) -> C| {
            let (re, im) = (0..c).flat_map(|j| (0..r).map(move |i| (i, j))).map(|(i, j)| f(i, j)).unzip();
            Tensor::complex(vec![r, c], re, im)
        };
        let u = mk(k, c, &|i, j| if i <= j { x[i + j * m] } else { (0.0, 0.0) });
        let low = |i: usize, j: usize| if i == j { (1.0, 0.0) } else if i > j { x[i + j * m] } else { (0.0, 0.0) };
        if n < 3 {
            let mut inv = vec![0; m];
            p.iter().enumerate().for_each(|(i, q)| inv[*q] = i);
            return Ok(vec![mk(m, k, &|i, j| low(inv[i], j)).into(), u.into()]);
        }
        let pm = if a.get(1).is_some() { Tensor::row(p.iter().map(|x| *x as f64 + 1.0).collect()) } else { mk(m, m, &|i, j| ((p[i] == j) as u8 as f64, 0.0)) };
        Ok(vec![mk(m, k, &low).into(), u.into(), pm.into()])
    });
    def!(t, "qr", 1, 3, |it, a, n| {
        let (vector, matrix) = (take_flag(&mut a, "vector"), take_flag(&mut a, "matrix"));
        let t = num(&a[0])?;
        la::need_2d(t)?;
        let (m, c) = (t.dims[0], t.dims[1]);
        let short = a.len() > 1 && m > c;
        let (q, mut r, p) = la::qr(t, n > 2, if n < 2 { 0 } else if short { c } else { m });
        if short {
            r = transpose_t(&columns(&transpose_t(&r, false), 0, c), false);
        }
        if n < 2 {
            return one(r);
        }
        // The economy form asked for with 0 numbers the columns; "econ" gives a matrix.
        let pm = if vector || !matrix && a.get(1).is_some_and(|v| v.is_numeric()) { Tensor::row(p.iter().map(|x| *x as f64 + 1.0).collect()) } else { let mut z = Tensor::zeros(&[c, c]); p.iter().enumerate().for_each(|(j, i)| z.re[i + j * c] = 1.0); z };
        Ok(vec![q.into(), r.into(), pm.into()])
    });
    def!(t, "chol", 1, 2, |it, a, n| {
        let low = a.get(1).and_then(|v| v.str_opt()).as_deref() == Some("lower");
        match la::chol(num(&a[0])?)? {
            Ok(r) => Ok(vec![if low { transpose_t(&r, true) } else { r }.into(), 0.0.into()]),
            Err(p) if n > 1 => Ok(vec![Value::empty(), (p as f64).into()]),
            Err(_) => err_id("MATLAB:posdef", "Matrix must be positive definite."),
        }
    });
    def!(t, "svd", 1, 2, |it, a, n| {
        let t = num(&a[0])?;
        if n < 2 {
            return one(Tensor::col(singular_values(t)?));
        }
        let (u, s, v) = la::svd(t)?;
        let (m, c, k) = (t.dims[0], t.dims[1], s.len());
        let d: Vec<C> = s.iter().map(|x| (*x, 0.0)).collect();
        // svd(A, 0) shortens tall matrices only.
        if a.get(1).is_some_and(|v| m > c || v.is_text()) {
            return Ok(vec![u.into(), diag_m(&d, k, k).into(), v.into()]);
        }
        Ok(vec![la::full_basis(&u).into(), diag_m(&d, m, c).into(), la::full_basis(&v).into()])
    });
    def!(t, "eig", 1, 2, |it, a, n| {
        let t = if a.len() > 1 { la::solve(num(&a[1])?, num(&a[0])?)? } else { num(&a[0])?.clone() };
        let (d, v) = la::eig(&t)?;
        if n < 2 {
            return one(col_c(d));
        }
        let k = d.len();
        Ok(vec![v.into(), diag_m(&d, k, k).into()])
    });
    def!(t, "pinv", 1, 2, |it, a, n| {
        let t = num(&a[0])?;
        let (u, s, v) = la::svd(t)?;
        let tol = a.get(1).map_or(Ok(rank_tol(&s, &t.dims)), |v| v.scalar())?;
        let mut vs = v;
        let r = vs.dims[0];
        for (j, x) in s.iter().enumerate() {
            let k = if *x > tol { 1.0 / x } else { 0.0 };
            for w in std::iter::once(&mut vs.re).chain(vs.im.as_mut()) {
                w[j * r..(j + 1) * r].iter_mut().for_each(|x| *x *= k);
            }
        }
        one(la::matmul(&vs, &transpose_t(&u, true))?)
    });
    def!(t, "null", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        let (_, s, v) = la::svd(t)?;
        let v = la::full_basis(&v);
        let r = s.iter().filter(|x| **x > rank_tol(&s, &t.dims)).count();
        one(columns(&v, r, v.dims[1]))
    });
    def!(t, "orth", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        let (u, s, _) = la::svd(t)?;
        let r = s.iter().filter(|x| **x > rank_tol(&s, &t.dims)).count();
        one(columns(&u, 0, r))
    });
    def!(t, "rref", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        let tol = t.rows().max(t.cols()) as f64 * f64::EPSILON * norm(t, Some(&f64::INFINITY.into()))?;
        one(la::rref(t, tol))
    });
    def!(t, "expm", 1, 1, |it, a, n| one(la::expm(num(&a[0])?)?));
    def!(t, "logm", 1, 1, |it, a, n| one(la::matfun(num(&a[0])?, crate::ops::clog)?));
    def!(t, "sqrtm", 1, 1, |it, a, n| one(la::matfun(num(&a[0])?, crate::ops::csqrt)?));
    def!(t, "dot", 2, 3, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        if x.is_vector() && y.is_vector() {
            if x.re.len() != y.re.len() {
                return err("A and B must be same size.");
            }
            let s = (0..x.re.len()).fold((0.0, 0.0), |s, i| { let p = cmul((x.re[i], -x.imag(i)), (y.re[i], y.imag(i))); (s.0 + p.0, s.1 + p.1) });
            return one(Tensor::complex(vec![1, 1], vec![s.0], vec![s.1]));
        }
        if x.dims != y.dims {
            return err("A and B must be same size.");
        }
        one(reduce(&crate::ops::zip_real(x, y, |p, q| p * q)?, dim_arg(&a, 2)?, |v| v.iter().sum()))
    });
    def!(t, "cross", 2, 3, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let f = if let (Some(d), true) = (dim_arg(&a, 2)?, x.dims == y.dims) { Some(d).filter(|d| x.dims.get(*d) == Some(&3)) } else if x.dims == y.dims { x.dims.iter().position(|d| *d == 3) } else if x.re.len() == 3 && y.re.len() == 3 { Some(first_dim(&x.dims)) } else { None };
        let Some(d) = f else { return err("A and B must be of length 3 in the dimension in which the cross product is taken.") };
        let mut r = x.clone();
        let mut im = vec![0.0; x.re.len()];
        for (s, st, _) in fibers(&x.dims, d) {
            let g = |t: &Tensor, k: usize| { let p = if x.dims == y.dims { s + k * st } else { k }; (t.re[p], t.imag(p)) };
            for k in 0..3 {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                let (p, q) = (cmul(g(x, i), g(y, j)), cmul(g(x, j), g(y, i)));
                r.re[s + k * st] = p.0 - q.0;
                im[s + k * st] = p.1 - q.1;
            }
        }
        r.im = (x.im.is_some() || y.im.is_some()).then_some(im);
        r.simplify();
        one(r)
    });

    // --- polynomials and filtering ---
    def!(t, "polyval", 2, 2, |it, a, n| {
        let p = num(&a[0])?;
        let x = num(&a[1])?;
        if p.im.is_some() || x.im.is_some() {
            let (re, im) = (0..x.re.len()).map(|i| (0..p.re.len()).fold((0.0, 0.0), |s, k| { let m = cmul(s, (x.re[i], x.imag(i))); (m.0 + p.re[k], m.1 + p.imag(k)) })).unzip();
            return one(Tensor::complex(x.dims.clone(), re, im));
        }
        one(Tensor::new(x.dims.clone(), x.re.iter().map(|v| polyval(&p.re, *v)).collect()))
    });
    def!(t, "polyfit", 3, 3, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let d = a[2].index_size()?;
        let m = x.re.len();
        if m != y.re.len() {
            return err("The first two inputs must have the same number of elements.");
        }
        let v = Tensor::new(vec![m, d + 1], (0..=d).flat_map(|k| x.re.iter().map(move |x| x.powi((d - k) as i32))).collect());
        if m <= d {
            it.warn("MATLAB:polyfit:PolyNotUnique", "Polynomial is not unique; degree >= number of data points.");
        }
        let p = la::solve(&v, &Tensor::col(y.re.clone()));
        it.flush_linalg_warning();
        let p = p?;
        let r = (0..m).map(|i| (y.re[i] - polyval(&p.re, x.re[i])).powi(2)).sum::<f64>().sqrt();
        let s = StructArr::from_pairs(vec![("R", la::qr(&v, false, 0).1.into()), ("df", (m as f64 - d as f64 - 1.0).max(0.0).into()), ("normr", r.into())]);
        Ok(vec![Tensor::row(p.re).into(), s.into()])
    });
    def!(t, "roots", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        if t.im.is_none() {
            return one(col_c(roots(&t.re)?));
        }
        // Complex coefficients: eigenvalues of the companion matrix, and a zero for each trailing zero.
        let p: Vec<C> = (0..t.re.len()).map(|i| (t.re[i], t.imag(i))).skip_while(|c| *c == (0.0, 0.0)).collect();
        let m = p.iter().rposition(|c| *c != (0.0, 0.0)).unwrap_or(0);
        let (mut re, mut im) = (vec![0.0; m * m], vec![0.0; m * m]);
        for j in 0..m {
            let c = cdiv(p[j + 1], p[0]);
            (re[j * m], im[j * m]) = (-c.0, -c.1);
            if j + 1 < m {
                re[j + 1 + j * m] = 1.0;
            }
        }
        let mut r = if m > 0 { la::eig(&Tensor::complex(vec![m, m], re, im))?.0 } else { vec![] };
        r.sort_by(|a, b| b.0.hypot(b.1).total_cmp(&a.0.hypot(a.1)));
        r.resize(p.len().saturating_sub(1), (0.0, 0.0));
        one(col_c(r))
    });
    def!(t, "poly", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        let r: Vec<C> = if t.is_vector() { (0..t.re.len()).map(|i| (t.re[i], t.imag(i))).collect() } else { la::eig(t)?.0 };
        let mut p: Vec<C> = vec![(1.0, 0.0)];
        for x in r {
            p.push((0.0, 0.0));
            for k in (1..p.len()).rev() {
                let m = cmul(p[k - 1], x);
                p[k] = (p[k].0 - m.0, p[k].1 - m.1);
            }
        }
        let mx = p.iter().fold(0.0f64, |m, c| m.max(c.0.abs()));
        if p.iter().all(|c| c.1.abs() <= mx * 1e-13) {
            return one(Tensor::row(p.iter().map(|c| c.0).collect()));
        }
        let (re, im) = p.into_iter().unzip::<f64, f64, Vec<_>, Vec<_>>();
        one(Tensor::complex(vec![1, re.len()], re, im))
    });
    def!(t, "polyder", 1, 1, |it, a, n| {
        let p = num(&a[0])?;
        let m = p.re.len();
        let d = |p: &Vec<f64>| if m < 2 { vec![0.0] } else { (0..m - 1).map(|i| p[i] * (m - 1 - i) as f64).collect() };
        one(p.im.as_ref().map_or(Tensor::row(d(&p.re)), |im| Tensor::complex(vec![1, m.max(2) - 1], d(&p.re), d(im))))
    });
    def!(t, "polyint", 1, 2, |it, a, n| {
        let p = num(&a[0])?;
        let m = p.re.len();
        let d = |p: &Vec<f64>, k: f64| (0..m).map(|i| p[i] / (m - i) as f64).chain([k]).collect::<Vec<f64>>();
        let k = a.get(1).map_or(Ok(0.0), |v| v.scalar())?;
        one(p.im.as_ref().map_or(Tensor::row(d(&p.re, k)), |im| Tensor::complex(vec![1, m + 1], d(&p.re, k), d(im, 0.0))))
    });
    def!(t, "conv2", 2, 4, |it, a, n| {
        // conv2(u, v, A): columns with u, then rows with v
        if a.len() > 2 && !a[2].is_text() {
            let kernel = |v: &Value, row: bool| -> R<Value> { let t = num(v)?; Ok(if row { Tensor::row(t.re.clone()) } else { Tensor::col(t.re.clone()) }.into()) };
            let mut rest = a.split_off(2);
            let (u, v) = (kernel(&a[0], false)?, kernel(&a[1], true)?);
            let shape = rest.split_off(1);
            let first = it.call("conv2", [vec![rest.remove(0), u], shape.clone()].concat(), 1)?.remove(0);
            return it.call("conv2", [vec![first, v], shape].concat(), 1);
        }
        if a.len() > 3 {
            return err("Too many input arguments.");
        }
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let (m, c, p, q) = (x.rows(), x.cols(), y.rows(), y.cols());
        if x.re.is_empty() || y.re.is_empty() {
            return one(Value::empty());
        }
        let (r, s) = (m + p - 1, c + q - 1);
        let mut o = Tensor::zeros(&[r, s]);
        for j in 0..c {
            for i in 0..m {
                let v = x.at(i, j);
                for l in 0..q {
                    for k in 0..p {
                        o.re[i + k + (j + l) * r] += v * y.at(k, l);
                    }
                }
            }
        }
        let (oi, oj, h, w) = match a.get(2).and_then(|v| v.str_opt()).as_deref() {
            Some("same") => (p / 2, q / 2, m, c),
            Some("valid") => (p - 1, q - 1, (m + 1).saturating_sub(p), (c + 1).saturating_sub(q)),
            _ => return one(o),
        };
        one(Tensor::new(vec![h, w], (0..w).flat_map(|j| (0..h).map(move |i| (i, j))).map(|(i, j)| o.at(i + oi, j + oj)).collect()))
    });
    def!(t, "deconv", 2, 2, |it, a, n| {
        let (b, d) = (num(&a[0])?.re.clone(), num(&a[1])?.re.clone());
        if d.first().map_or(true, |x| *x == 0.0) {
            return err("First coefficient of A must be nonzero.");
        }
        if d.len() > b.len() {
            return Ok(vec![0.0.into(), Tensor::row(b).into()]);
        }
        let mut r = b.clone();
        let mut q = vec![];
        for i in 0..=b.len() - d.len() {
            let c = r[i] / d[0];
            q.push(c);
            (0..d.len()).for_each(|k| r[i + k] -= c * d[k]);
        }
        Ok(vec![Tensor::row(q).into(), Tensor::row(r).into()])
    });
    fn dofft(a: &[Value], inv: bool) -> R<Vec<Value>> {
        let n = a.get(1).filter(|v| !v.is_empty()).map(|v| v.index_size()).transpose()?;
        one(fft_dim(num(&a[0])?, n, dim_arg(a, 2)?, inv))
    }
    def!(t, "fft", 1, 3, |it, a, n| dofft(&a, false));
    def!(t, "ifft", 1, 3, |it, a, n| dofft(&a, true));
    def!(t, "fft2", 1, 3, |it, a, n| fft2(&a, false));
    def!(t, "ifft2", 1, 3, |it, a, n| fft2(&a, true));
    fn shift(it: &mut Interp, a: Vec<Value>, up: bool) -> R<Vec<Value>> {
        let mut v = a[0].clone();
        let only = a.get(1).map(|d| d.scalar()).transpose()?;
        if only.is_some_and(|d| !(d >= 1.0 && d.fract() == 0.0)) {
            return err("Dimension argument must be a positive integer scalar.");
        }
        for (k, d) in a[0].dims().iter().enumerate().filter(|x| only.is_none_or(|d| d == x.0 as f64 + 1.0)) {
            let s = if up { d.div_ceil(2) } else { d / 2 };
            v = it.call("circshift", vec![v, (s as f64).into(), (k as f64 + 1.0).into()], 1)?.remove(0);
        }
        one(v)
    }
    def!(t, "fftshift", 1, 2, |it, a, n| shift(it, a, false));
    def!(t, "ifftshift", 1, 2, |it, a, n| shift(it, a, true));

    // --- data analysis ---
    def!(t, "trapz", 1, 2, |it, a, n| {
        if a.len() == 1 {
            return one(reduce(num(&a[0])?, None, |v| v.windows(2).map(|w| (w[0] + w[1]) / 2.0).sum()));
        }
        let x = num(&a[0])?.re.clone();
        let y = num(&a[1])?;
        if y.dims[first_dim(&y.dims)] != x.len() {
            return err("Point spacing must be a vector of length equal to the integration dimension.");
        }
        one(reduce(y, None, |v| (1..v.len()).map(|i| (x[i] - x[i - 1]) * (v[i] + v[i - 1]) / 2.0).sum()))
    });
    def!(t, "cumtrapz", 1, 2, |it, a, n| {
        let x = if a.len() == 2 { Some(num(&a[0])?.re.clone()) } else { None };
        let y = num(a.last().unwrap())?;
        if x.as_ref().is_some_and(|x| x.len() != y.dims.get(first_dim(&y.dims)).copied().unwrap_or(1)) {
            return err("Length of X must equal length of the first non-singleton dimension of Y.");
        }
        one(along(y, None, |v| {
            let mut s = 0.0;
            (0..v.len()).map(|i| {
                if i > 0 {
                    s += x.as_ref().map_or(1.0, |x| x[i] - x[i - 1]) * (v[i] + v[i - 1]) / 2.0;
                }
                s
            }).collect()
        }))
    });
    def!(t, "gradient", 1, 3, |it, a, n| {
        let y = num(&a[0])?.clone();
        let sp = |k: usize| -> R<Vec<f64>> { a.get(k).map_or(Ok(vec![1.0]), |v| num(v).map(|t| t.re.clone())) };
        for (k, s) in a[1..].iter().enumerate() {
            let d = if y.is_vector() { first_dim(&y.dims) } else { 1 - k.min(1) };
            if s.numel() != 1 && s.numel() != y.dims[d] {
                return err("Spacing must be a scalar or match the size of the data.");
            }
        }
        let g = |d: usize, h: Vec<f64>| along(&y, Some(d), |v| {
            let m = v.len();
            if m < 2 {
                return vec![0.0; m];
            }
            let x = |i: usize| if h.len() == 1 { h[0] * i as f64 } else { h[i] };
            (0..m).map(|i| { let (p, q) = (i.saturating_sub(1), (i + 1).min(m - 1)); (v[q] - v[p]) / (x(q) - x(p)) }).collect()
        });
        if y.is_vector() {
            return one(g(first_dim(&y.dims), sp(1)?));
        }
        Ok(vec![g(1, sp(1)?).into(), g(0, sp(if a.len() > 2 { 2 } else { 1 })?).into()])
    });
    def!(t, "del2", 1, 1, |it, a, n| {
        let u = num(&a[0])?;
        let (m, c) = (u.rows(), u.cols());
        if m < 3 || c < 3 {
            return err("DEL2 requires at least a 3-by-3 matrix.");
        }
        let mut r = Tensor::zeros(&[m, c]);
        for j in 1..c - 1 {
            for i in 1..m - 1 {
                r.re[i + j * m] = (u.at(i - 1, j) + u.at(i + 1, j) + u.at(i, j - 1) + u.at(i, j + 1)) / 4.0 - u.at(i, j);
            }
        }
        for j in 1..c - 1 {
            r.re[j * m] = 2.0 * r.at(1, j) - r.at(2.min(m - 2), j);
            r.re[m - 1 + j * m] = 2.0 * r.at(m - 2, j) - r.at(m.saturating_sub(3).max(1), j);
        }
        for i in 0..m {
            r.re[i] = 2.0 * r.at(i, 1) - r.at(i, 2.min(c - 2));
            r.re[i + (c - 1) * m] = 2.0 * r.at(i, c - 2) - r.at(i, c.saturating_sub(3).max(1));
        }
        one(r)
    });
    fn covm(a: &[Value]) -> R<Tensor> {
        let t = if a.len() > 1 && a[1].numel() > 1 {
            let (x, y) = (num(&a[0])?, num(&a[1])?);
            if x.re.len() != y.re.len() {
                return err("The number of elements in x and y must match.");
            }
            Tensor::new(vec![x.re.len(), 2], [x.re.clone(), y.re.clone()].concat())
        } else {
            let t = num(&a[0])?.clone();
            if t.is_vector() { Tensor::col(t.re) } else { t }
        };
        let (m, c) = (t.rows(), t.cols());
        let cols: Vec<Vec<f64>> = (0..c).map(|j| { let v = &t.re[j * m..(j + 1) * m]; let u = mean(v); v.iter().map(|x| x - u).collect() }).collect();
        let d = (m as f64 - 1.0).max(1.0);
        Ok(Tensor::new(vec![c, c], (0..c).flat_map(|j| (0..c).map(move |i| (i, j))).map(|(i, j)| cols[i].iter().zip(&cols[j]).map(|(x, y)| x * y).sum::<f64>() / d).collect()))
    }
    def!(t, "cov", 1, 2, |it, a, n| one(covm(&a)?));
    def!(t, "corrcoef_", 1, 2, |it, a, n| {
        let c = covm(&a)?;
        let k = c.dims[0];
        let mut r = c.clone();
        for j in 0..k {
            for i in 0..k {
                r.re[i + j * k] = if i == j { 1.0 } else { c.at(i, j) / (c.at(i, i) * c.at(j, j)).sqrt() };
            }
        }
        one(r)
    });
    fn quant(a: &[Value], s: f64) -> R<Vec<Value>> {
        let p = num(&a[1])?;
        let t = num(&a[0])?;
        let r = along(t, dim_arg(a, 2)?, |v| {
            let mut v: Vec<f64> = v.iter().copied().filter(|x| !x.is_nan()).collect();
            v.sort_by(f64::total_cmp);
            let m = v.len() as f64;
            p.re.iter().map(|q| {
                if v.is_empty() {
                    return f64::NAN;
                }
                let k = (q / s * m - 0.5).clamp(0.0, m - 1.0);
                let i = k.floor() as usize;
                v[i] + (k - i as f64) * (v[(i + 1).min(v.len() - 1)] - v[i])
            }).collect()
        });
        one(r)
    }
    def!(t, "quantile", 2, 3, |it, a, n| quant(&a, 1.0));
    def!(t, "prctile", 2, 3, |it, a, n| quant(&a, 100.0));
    def!(t, "interp1", 2, 5, |it, a, n| {
        let mut ex = false;
        let mut val = None;
        let mut m = "linear".to_string();
        while a.len() > 2 {
            let Some(s) = a.last().unwrap().str_opt() else {
                if a.len() == 5 || a.len() == 4 && a.last().unwrap().numel() == 1 && a[2].numel() >= 1 && !a[3].is_text() {
                    val = Some(a.pop().unwrap().scalar()?);
                    continue;
                }
                break;
            };
            a.pop();
            if s == "extrap" { ex = true } else { m = s.trim_start_matches('*').to_lowercase() }
        }
        if !matches!(m.as_str(), "linear" | "nearest" | "previous" | "next" | "spline" | "pchip" | "cubic") {
            return err(format!("Invalid interpolation method '{m}'."));
        }
        if a.len() == 2 {
            let k = a[0].numel();
            a.insert(0, Tensor::row((1..=k).map(|x| x as f64).collect()).into());
        }
        let q = num(&a[2])?;
        let y = num(&a[1])?;
        ex |= m == "spline" || m == "pchip";
        if val.is_some() {
            ex = false;
        }
        if !y.is_vector() {
            let r: Vec<Vec<f64>> = (0..y.cols()).map(|j| interp1(&num(&a[0])?.re, &y.re[j * y.rows()..(j + 1) * y.rows()], &q.re, &m, val, ex)).collect::<R<_>>()?;
            return one(Tensor::new(vec![q.re.len(), y.cols()], r.concat()));
        }
        one(Tensor::new(q.dims.clone(), interp1(&num(&a[0])?.re, &y.re, &q.re, &m, val, ex)?))
    });
    // Slopes of the interpolating cubic at its points; the library builds spline and pchip on it.
    def!(t, "slopes_", 3, 3, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        if x.re.len() != y.re.len() || x.re.len() < 2 || !x.re.windows(2).all(|w| w[0] < w[1]) {
            return err("The data sites must be distinct and increasing, one for each value.");
        }
        one(Tensor::new(x.dims.clone(), slopes(&x.re, &y.re, a[2].str()? == "pchip")?))
    });
    // interp2(V), interp2(V, k), interp2(V, xq, yq), interp2(X, Y, V, xq, yq), each with a method and a value outside.
    def!(t, "interp2", 1, 7, |it, a, n| {
        let mut out = f64::NAN;
        let mut how = String::from("linear");
        if let Some(k) = a.iter().position(|v| v.is_text()) {
            how = a[k].str()?.to_lowercase();
            if let Some(v) = a.get(k + 1) {
                out = v.scalar()?;
            }
            a.truncate(k);
        } else if a.len() == 4 || a.len() == 6 {
            out = a.pop().unwrap().scalar()?;
        }
        if !["linear", "nearest", "cubic"].contains(&how.as_str()) {
            return err(format!("INTERP2 does not support the method '{how}'. Use 'linear', 'nearest' or 'cubic'."));
        }
        let z = num(&a[if a.len() == 5 { 2 } else { 0 }])?;
        la::need_2d(z)?;
        let (r, c) = (z.rows(), z.cols());
        let count = |n: usize| (1..=n).map(|i| i as f64).collect::<Vec<_>>();
        let ax = |v: &Tensor, col: bool| -> Vec<f64> { if v.is_vector() { v.re.clone() } else if col { (0..v.cols()).map(|j| v.at(0, j)).collect() } else { (0..v.rows()).map(|i| v.at(i, 0)).collect() } };
        let (x, y) = if a.len() == 5 { (ax(num(&a[0])?, true), ax(num(&a[1])?, false)) } else { (count(c), count(r)) };
        if x.len() != c || y.len() != r || r < 2 || c < 2 {
            return err("Grid vectors must match the size of V.");
        }
        let rising = |v: &[f64]| v.windows(2).all(|w| w[1] > w[0]);
        if !rising(&x) || !rising(&y) {
            return err("The grid vectors must increase.");
        }
        let finer = |n: usize, k: f64| -> Tensor { let m = 2f64.powf(k); Tensor::row((0..=((n - 1) as f64 * m) as usize).map(|i| 1.0 + i as f64 / m).collect()) };
        let (p, q) = match a.len() {
            1 | 2 => {
                let k = a.get(1).map_or(Ok(1.0), |v| v.scalar())?;
                if k.fract() != 0.0 || !(0.0..=12.0).contains(&k) {
                    return err("The number of refinements must be a whole number from 0 to 12.");
                }
                let mut q = finer(r, k);
                q.dims.reverse();
                (finer(c, k), q)
            }
            3 | 5 => (num(&a[a.len() - 2])?.clone(), num(&a[a.len() - 1])?.clone()),
            _ => return err("Not enough input arguments."),
        };
        let even = |v: &[f64]| v.windows(2).all(|w| ((w[1] - w[0]) - (v[1] - v[0])).abs() < 1e-9 * (v[1] - v[0]).abs());
        if how == "cubic" && (r < 3 || c < 3 || !even(&x) || !even(&y)) {
            return err("Cubic interpolation needs evenly spaced points, at least 3 in each direction.");
        }
        // Past the border the values go on as a parabola.
        let past = |i: isize, n: usize, g: &dyn Fn(usize) -> f64| match i {
            -1 => 3.0 * g(0) - 3.0 * g(1) + g(2),
            i if i as usize == n => 3.0 * g(n - 1) - 3.0 * g(n - 2) + g(n - 3),
            i => g(i as usize),
        };
        let keys = |t: f64| [((2.0 - t) * t - 1.0) * t / 2.0, ((3.0 * t - 5.0) * t * t + 2.0) / 2.0, ((4.0 - 3.0 * t) * t + 1.0) * t / 2.0, (t - 1.0) * t * t / 2.0];
        let f = |u: f64, v: f64| {
            if !(u >= x[0] && u <= x[c - 1] && v >= y[0] && v <= y[r - 1]) {
                return out;
            }
            let j = x.partition_point(|t| *t <= u).clamp(1, c - 1) - 1;
            let i = y.partition_point(|t| *t <= v).clamp(1, r - 1) - 1;
            let (s, t) = ((u - x[j]) / (x[j + 1] - x[j]), (v - y[i]) / (y[i + 1] - y[i]));
            match how.as_str() {
                "nearest" => z.at(i + (t >= 0.5) as usize, j + (s >= 0.5) as usize),
                "cubic" => {
                    let (ks, kt) = (keys(s), keys(t));
                    (0..4).map(|b| ks[b] * past(j as isize + b as isize - 1, c, &|j| (0..4).map(|a| kt[a] * past(i as isize + a as isize - 1, r, &|i| z.at(i, j))).sum())).sum()
                }
                _ => (1.0 - t) * ((1.0 - s) * z.at(i, j) + s * z.at(i, j + 1)) + t * ((1.0 - s) * z.at(i + 1, j) + s * z.at(i + 1, j + 1)),
            }
        };
        if p.dims != q.dims && p.is_vector() && q.is_vector() && p.dims[0] != q.dims[0] {
            // Row and column vectors span a query grid.
            return one(Tensor::new(vec![q.re.len(), p.re.len()], p.re.iter().flat_map(|u| q.re.iter().map(move |v| (*u, *v))).map(|(u, v)| f(u, v)).collect()));
        }
        one(crate::ops::zip_real(&p, &q, f)?)
    });

    // --- functions of functions ---
    def!(t, "integral" | "quad" | "quadl" | "quadgk", 3, 99, |it, a, n| {
        let av = take_opt(&mut a, "ArrayValued").map_or(Ok(false), |v| v.is_true())?;
        let abs = take_opt(&mut a, "AbsTol").map_or(Ok(1e-10), |v| v.scalar())?;
        let rel = take_opt(&mut a, "RelTol").map_or(Ok(1e-6), |v| v.scalar())?;
        let f = a[0].clone();
        let mut g = |x: Vec<f64>| -> R<Vec<f64>> {
            if av {
                return x.into_iter().map(|x| it.call1(&f, vec![x.into()])?.scalar()).collect();
            }
            let r = it.call1(&f, vec![Tensor::row(x).into()])?;
            Ok(r.tensor()?.re.clone())
        };
        one(quadgk(&mut g, a[1].scalar()?, a[2].scalar()?, abs, rel)?)
    });
    def!(t, "integral2" | "dblquad" | "quad2d", 5, 99, |it, a, n| {
        let f = a[0].clone();
        let (yl, yh) = (a[3].clone(), a[4].clone());
        let mut outer = |xs: Vec<f64>| -> R<Vec<f64>> {
            xs.into_iter().map(|x| {
                let mut lim = |v: &Value| if let Value::Func(_) = v { it.call1(v, vec![x.into()])?.scalar() } else { v.scalar() };
                let (l, h) = (lim(&yl)?, lim(&yh)?);
                let mut inner = |ys: Vec<f64>| -> R<Vec<f64>> {
                    let xv = Tensor::row(vec![x; ys.len()]);
                    Ok(it.call1(&f, vec![xv.into(), Tensor::row(ys).into()])?.tensor()?.re.clone())
                };
                quadgk(&mut inner, l, h, 1e-10, 1e-7)
            }).collect()
        };
        one(quadgk(&mut outer, a[1].scalar()?, a[2].scalar()?, 1e-10, 1e-6)?)
    });
    def!(t, "ode45_", 3, 4, |it, a, n| {
        let span = num(&a[1])?.re.clone();
        if span.len() < 2 || span[0] == span[span.len() - 1] {
            return err("The last entry in tspan must be different from the first entry.");
        }
        let y0 = num(&a[2])?.re.clone();
        let r = ode45(it, &a[0], &span, &y0, a.get(3));
        it.flush_linalg_warning();
        let (ts, ys) = r?;
        let (m, k) = (ts.len(), y0.len());
        let y = Tensor::new(vec![m, k], (0..k).flat_map(|j| ys.iter().map(move |r| r[j])).collect());
        let t = Tensor::col(ts);
        Ok(vec![t.into(), y.into()])
    });
    def!(t, "odeset" | "optimset" | "optimoptions", 0, 99, |it, a, n| {
        let mut s = match a.first() {
            Some(Value::Struct(s)) => {
                let s = (**s).clone();
                a.remove(0);
                s
            }
            _ => StructArr::new(),
        };
        if a.len() % 2 == 1 {
            a.remove(0);
        }
        for p in a.chunks(2) {
            s.set(&p[0].str()?, p[1].clone());
        }
        one(s)
    });
    def!(t, "fzero_", 2, 3, |it, a, n| {
        if !(1..=2).contains(&a[1].numel()) {
            return err("Second argument must be of length 1 or 2.");
        }
        let (x, f, k) = fzero(it, &a[0], &num(&a[1])?.re, opt_num(a.get(2), "TolX", f64::EPSILON))?;
        Ok(vec![x.into(), f.into(), if x.is_nan() { -3.0 } else { 1.0 }.into(), (k as f64).into()])
    });
    def!(t, "fminsearch_", 2, 3, |it, a, n| {
        let x0 = num(&a[1])?;
        let (x, f, ok, i, k) = fminsearch(it, &a[0], x0, a.get(2))?;
        Ok(vec![Tensor::new(x0.dims.clone(), x).into(), f.into(), (ok as u8 as f64).into(), (i as f64).into(), (k as f64).into()])
    });
    def!(t, "fminbnd_", 3, 4, |it, a, n| {
        let (mut l, mut h) = (a[1].scalar()?, a[2].scalar()?);
        let tol = opt_num(a.get(3), "TolX", 1e-4).min(1e-8);
        let g = (3.0 - 5f64.sqrt()) / 2.0;
        let mut k = 0;
        let mut f = |x: f64| { k += 1; it.call1(&a[0], vec![x.into()])?.scalar() };
        let (mut x1, mut x2) = (l + g * (h - l), h - g * (h - l));
        let (mut f1, mut f2) = (f(x1)?, f(x2)?);
        while h - l > tol {
            if f1 < f2 {
                h = x2;
                (x2, f2) = (x1, f1);
                x1 = l + g * (h - l);
                f1 = f(x1)?;
            } else {
                l = x1;
                (x1, f1) = (x2, f2);
                x2 = h - g * (h - l);
                f2 = f(x2)?;
            }
        }
        let x = (l + h) / 2.0;
        let v = f(x)?;
        Ok(vec![x.into(), v.into(), 1.0.into(), (k as f64).into()])
    });
}
