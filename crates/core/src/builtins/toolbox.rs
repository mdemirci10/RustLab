//! Kernels of the toolbox functions that must be fast: filtering, moving windows,
//! image operations, distances, linear and quadratic programs. The functions
//! around them are written in lib/*.m; a trailing underscore marks internal ones.
use super::*;
use crate::linalg as la;
use crate::ops::{cdiv, cmul, C};
use std::collections::{BinaryHeap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

fn cx(t: &Tensor) -> Vec<C> {
    (0..t.re.len()).map(|i| (t.re[i], t.imag(i))).collect()
}
fn opt_str(a: &[Value], i: usize) -> Option<String> {
    a.get(i).and_then(|v| v.str_opt()).map(|s| s.to_lowercase())
}
/// Rows, columns and number of 2-D slices.
fn planes(t: &Tensor) -> (usize, usize, usize) {
    let (r, c) = (t.dims[0], t.dims[1]);
    (r, c, t.dims[2..].iter().product())
}

// --- signals ---
fn filter(b: &[C], a: &[C], x: &[C], z: &mut [C]) -> Vec<C> {
    let n = z.len();
    x.iter()
        .map(|&x| {
            let p = cmul(b[0], x);
            let y = if n > 0 { (p.0 + z[0].0, p.1 + z[0].1) } else { p };
            for i in 0..n {
                let (u, v) = (cmul(b[i + 1], x), cmul(a[i + 1], y));
                let w = if i + 1 < n { z[i + 1] } else { (0.0, 0.0) };
                z[i] = (u.0 - v.0 + w.0, u.1 - v.1 + w.1);
            }
            y
        })
        .collect()
}
fn filter_real(b: &[f64], a: &[f64], x: &[f64], z: &mut [f64]) -> Vec<f64> {
    let n = z.len();
    x.iter()
        .map(|&x| {
            let y = b[0] * x + if n > 0 { z[0] } else { 0.0 };
            for i in 0..n {
                z[i] = b[i + 1] * x - a[i + 1] * y + if i + 1 < n { z[i + 1] } else { 0.0 };
            }
            y
        })
        .collect()
}
/// Statistic of the values in a moving window; `v` may be reordered.
fn window_stat(kind: &str, v: &mut [f64], w: f64) -> f64 {
    let n = v.len() as f64;
    if v.is_empty() {
        return match kind { "sum" => 0.0, "prod" => 1.0, _ => f64::NAN };
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / n;
    let var = |v: &[f64]| {
        let m = mean(v);
        v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / if w == 1.0 || n == 1.0 { n } else { n - 1.0 }
    };
    let ext = |v: &[f64], s: f64| v.iter().fold(f64::NEG_INFINITY, |m, x| m.max(s * x)) * s;
    match kind {
        "sum" => v.iter().sum(),
        "prod" => v.iter().product(),
        "mean" => mean(v),
        "var" => var(v),
        "std" => var(v).sqrt(),
        "max" => ext(v, 1.0),
        "min" => ext(v, -1.0),
        "mad" => {
            let m = median(v);
            v.iter_mut().for_each(|x| *x = (*x - m).abs());
            median(v)
        }
        _ => median(v),
    }
}
fn median(v: &mut [f64]) -> f64 {
    if v.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    let k = v.len() / 2;
    let odd = v.len() % 2 == 1;
    let (l, m, _) = v.select_nth_unstable_by(k, f64::total_cmp);
    let m = *m;
    if odd { m } else { (m + l.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b))) / 2.0 }
}
/// movmean and its relatives.
fn moving(kind: &str, mut a: Vec<Value>) -> R<Vec<Value>> {
    let omit = take_flag(&mut a, "omitnan") || take_flag(&mut a, "omitmissing");
    let _ = take_flag(&mut a, "includenan") || take_flag(&mut a, "includemissing");
    let ends = take_opt(&mut a, "Endpoints");
    if a.len() < 2 {
        return err_id("MATLAB:minrhs", "Not enough input arguments.");
    }
    let k = &num(&a[1])?.re;
    let whole = |x: f64| -> R<usize> { if x >= 0.0 { Ok(x.min(1e9) as usize) } else { err("Window length must be a positive number.") } };
    let (b, f) = match k[..] {
        [k] if k > 0.0 => { let k = whole(k)?.max(1); (k / 2, (k - 1) / 2) }
        [b, f] => (whole(b)?, whole(f)?),
        _ => return err("Window length must be a positive scalar or a 2-element vector of nonnegative numbers."),
    };
    let mut at = 2;
    let mut w = 0.0;
    if matches!(kind, "std" | "var") && a.len() > 2 {
        w = if a[2].is_empty() { 0.0 } else { a[2].scalar()? };
        at = 3;
    }
    let dim = dim_arg(&a, at)?;
    let mode = ends.as_ref().and_then(|v| v.str_opt()).unwrap_or_else(|| "shrink".into());
    let fill = ends.as_ref().filter(|v| v.is_numeric()).map(|v| v.scalar()).transpose()?;
    let t = num(&a[0])?;
    let class = if t.class == Class::Single { Class::Single } else { Class::Double };
    let mut buf = vec![];
    let r = along(t, dim, |v| {
        let n = v.len();
        let mut out = vec![];
        // Sums over long windows run as differences of a running total when that is exact enough.
        for i in 0..n {
            let whole = i >= b && i + f < n;
            if !whole && mode == "discard" {
                continue;
            }
            if !whole && mode == "fill" {
                out.push(f64::NAN);
                continue;
            }
            buf.clear();
            if let (Some(x), false) = (fill, whole) {
                buf.extend((0..(b.saturating_sub(i) + (i + f + 1).saturating_sub(n)).min(1 << 20)).map(|_| x));
            }
            buf.extend(v[i.saturating_sub(b)..(i + f + 1).min(n)].iter().filter(|x| !(omit && x.is_nan())));
            out.push(if !matches!(kind, "sum" | "mean" | "prod" | "var" | "std" | "mad" | "median") && buf.iter().any(|x| x.is_nan()) { f64::NAN } else { window_stat(kind, &mut buf, w) });
        }
        out
    });
    one(r.fit_class(class))
}

// --- images ---
/// Index `i` (may lie outside) mapped into 0..n, or None for a constant border.
fn border(i: isize, n: usize, mode: &str) -> Option<usize> {
    let m = n as isize;
    if i >= 0 && i < m {
        return Some(i as usize);
    }
    match mode {
        "symmetric" => { let k = i.rem_euclid(2 * m); Some(if k < m { k } else { 2 * m - 1 - k } as usize) }
        "replicate" => Some(i.clamp(0, m - 1) as usize),
        "circular" => Some(i.rem_euclid(m) as usize),
        _ => None,
    }
}
/// Every pixel's window, one output column at a time, through `f(values)`.
fn neighbourhood(p: &[f64], r: usize, c: usize, off: &[(isize, isize)], mode: &str, fill: f64, mut f: impl FnMut(&mut Vec<f64>) -> f64) -> Vec<f64> {
    let mut o = Vec::with_capacity(r * c);
    let mut buf = Vec::with_capacity(off.len());
    for j in 0..c as isize {
        for i in 0..r as isize {
            buf.clear();
            for (di, dj) in off {
                let (y, x) = (i + di, j + dj);
                buf.push(if y >= 0 && x >= 0 && (y as usize) < r && (x as usize) < c {
                    p[y as usize + x as usize * r]
                } else {
                    match (border(y, r, mode), border(x, c, mode)) { (Some(y), Some(x)) => p[y + x * r], _ => fill }
                });
            }
            o.push(f(&mut buf));
        }
    }
    o
}
fn offsets(h: &Tensor) -> Vec<(isize, isize)> {
    let (p, q) = (h.rows(), h.cols());
    let (ci, cj) = ((p as isize - 1) / 2, (q as isize - 1) / 2);
    (0..q).flat_map(|j| (0..p).map(move |i| (i, j))).filter(|(i, j)| h.at(*i, *j) != 0.0).map(|(i, j)| (i as isize - ci, j as isize - cj)).collect()
}
fn imfilter(a: &Tensor, h: &Tensor, mode: &str, fill: f64, full: bool, flip: bool) -> Tensor {
    let (r, c, n) = planes(a);
    let (p, q) = (h.rows(), h.cols());
    let w = |i: usize, j: usize| if flip { h.at(p - 1 - i, q - 1 - j) } else { h.at(i, j) };
    let (ci, cj) = if full { (p - 1, q - 1) } else { ((p - 1) / 2, (q - 1) / 2) };
    let (or, oc) = if full { (r + p - 1, c + q - 1) } else { (r, c) };
    // Border-extended copy, so that the inner loop needs no tests.
    let (er, ec) = (or + p - 1, oc + q - 1);
    let mut o = Vec::with_capacity(or * oc * n);
    for k in 0..n {
        let src = &a.re[k * r * c..(k + 1) * r * c];
        let mut e = vec![fill; er * ec];
        let rows: Vec<Option<usize>> = (0..er).map(|i| border(i as isize - ci as isize, r, mode)).collect();
        for j in 0..ec {
            if let Some(x) = border(j as isize - cj as isize, c, mode) {
                for (i, y) in rows.iter().enumerate() {
                    if let Some(y) = y {
                        e[i + j * er] = src[y + x * r];
                    }
                }
            }
        }
        for j in 0..oc {
            let mut col = vec![0.0; or];
            for l in 0..q {
                for m in 0..p {
                    let g = w(m, l);
                    if g != 0.0 {
                        let s = &e[(j + l) * er + m..];
                        col.iter_mut().zip(s).for_each(|(o, x)| *o += g * x);
                    }
                }
            }
            o.extend(col);
        }
    }
    let mut d = a.dims.clone();
    (d[0], d[1]) = (or, oc);
    Tensor::new(d, o)
}
/// Running maximum over [i-b, i+f].
fn sliding_max(v: &[f64], b: isize, f: isize, out: &mut [f64]) {
    let n = v.len() as isize;
    let mut q: VecDeque<isize> = VecDeque::new();
    let mut next = 0;
    for i in 0..n {
        while next < n && next <= i + f {
            while q.back().is_some_and(|k| v[*k as usize] <= v[next as usize]) {
                q.pop_back();
            }
            q.push_back(next);
            next += 1;
        }
        while q.front().is_some_and(|k| *k < i - b) {
            q.pop_front();
        }
        if let Some(k) = q.front() {
            out[i as usize] = out[i as usize].max(v[*k as usize]);
        }
    }
}
/// Dilation by a flat neighbourhood; erosion is the dilation of the negative.
fn dilate(a: &Tensor, h: &Tensor, erode: bool) -> Tensor {
    let (r, c, n) = planes(a);
    let (p, q) = (h.rows() as isize, h.cols() as isize);
    let (ci, cj) = ((p - 1) / 2, (q - 1) / 2);
    let s = if erode { -1.0 } else { 1.0 };
    let src: Vec<f64> = a.re.iter().map(|x| x * s).collect();
    let mut o = vec![f64::NEG_INFINITY; src.len()];
    for l in 0..q {
        let mut m = 0;
        while m < p {
            if h.at(m as usize, l as usize) == 0.0 {
                m += 1;
                continue;
            }
            let m0 = m;
            while m < p && h.at(m as usize, l as usize) != 0.0 {
                m += 1;
            }
            // Offsets m0..m-1 relative to the centre; dilation looks at x - offset.
            let (lo, hi) = (m0 - ci, m - 1 - ci);
            let (b, f, dj) = if erode { (-lo, hi, l - cj) } else { (hi, -lo, cj - l) };
            for k in 0..n {
                for j in 0..c as isize {
                    let x = j + dj;
                    if x < 0 || x >= c as isize {
                        continue;
                    }
                    let (s0, d0) = (k * r * c + x as usize * r, k * r * c + j as usize * r);
                    sliding_max(&src[s0..s0 + r], b, f, &mut o[d0..d0 + r]);
                }
            }
        }
    }
    let class = a.class;
    let (lo, hi) = if class == Class::Logical { (0.0, 1.0) } else { class.int_range().unwrap_or((f64::NEG_INFINITY, f64::INFINITY)) };
    Tensor::with_class(a.dims.clone(), o.into_iter().map(|x| (x * s).clamp(lo, hi) + 0.0).collect(), class)
}
pub(super) fn around(conn: usize) -> &'static [(isize, isize)] {
    const N: [(isize, isize); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
    if conn == 4 { &N[..4] } else { &N }
}
/// Labels of the connected parts, numbered in column order.
fn label(b: &[bool], r: usize, c: usize, conn: usize) -> (Vec<f64>, usize) {
    let mut l = vec![0.0; b.len()];
    let mut n = 0;
    let mut stack = vec![];
    for s in 0..b.len() {
        if !b[s] || l[s] != 0.0 {
            continue;
        }
        n += 1;
        l[s] = n as f64;
        stack.push(s);
        while let Some(k) = stack.pop() {
            let (i, j) = ((k % r) as isize, (k / r) as isize);
            for (di, dj) in around(conn) {
                let (y, x) = (i + di, j + dj);
                if y >= 0 && x >= 0 && (y as usize) < r && (x as usize) < c {
                    let m = y as usize + x as usize * r;
                    if b[m] && l[m] == 0.0 {
                        l[m] = n as f64;
                        stack.push(m);
                    }
                }
            }
        }
    }
    (l, n)
}
#[derive(PartialEq)]
struct Level(f64, usize);
impl Eq for Level {}
impl PartialOrd for Level {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Level {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}
/// Exact squared Euclidean distances: down the columns, then a lower envelope of parabolas along the rows.
fn distance(a: &[f64], r: usize, c: usize) -> (Vec<f64>, Vec<f64>) {
    let mut d = vec![f64::INFINITY; r * c];
    let mut near = vec![0.0; r * c];
    for j in 0..c {
        let on: Vec<usize> = (0..r).filter(|i| a[i + j * r] != 0.0).collect();
        let mut k = 0;
        for i in 0..r {
            while k + 1 < on.len() && on[k + 1].abs_diff(i) < on[k].abs_diff(i) {
                k += 1;
            }
            if let Some(p) = on.get(k) {
                d[i + j * r] = (p.abs_diff(i) as f64).powi(2);
                near[i + j * r] = (p + j * r + 1) as f64;
            }
        }
    }
    let (mut hull, mut from): (Vec<usize>, Vec<f64>) = (vec![], vec![]);
    for i in 0..r {
        (hull.clear(), from.clear());
        let f = |j: usize| d[i + j * r];
        for q in (0..c).filter(|q| f(*q).is_finite()) {
            let mut s = f64::NEG_INFINITY;
            while let (Some(&p), Some(&z)) = (hull.last(), from.last()) {
                s = ((f(q) + (q * q) as f64) - (f(p) + (p * p) as f64)) / (2.0 * (q - p) as f64);
                if s > z {
                    break;
                }
                (hull.pop(), from.pop());
                s = f64::NEG_INFINITY;
            }
            (hull.push(q), from.push(s));
        }
        let mut k = 0;
        let row: Vec<(f64, f64)> = (0..c).map(|j| {
            if hull.is_empty() {
                return (f64::INFINITY, 0.0);
            }
            while k + 1 < hull.len() && from[k + 1] < j as f64 {
                k += 1;
            }
            let p = hull[k];
            ((p.abs_diff(j) as f64).powi(2) + f(p), near[i + p * r])
        }).collect();
        for (j, (v, w)) in row.into_iter().enumerate() {
            (d[i + j * r], near[i + j * r]) = (v, w);
        }
    }
    (d, near)
}
/// Raise every regional minimum that does not reach the border (flooding from the border).
fn fill_holes(a: &[f64], r: usize, c: usize, conn: usize) -> Vec<f64> {
    let mut o = vec![f64::INFINITY; a.len()];
    let mut done = vec![false; a.len()];
    let mut h = BinaryHeap::new();
    for j in 0..c {
        for i in 0..r {
            if i == 0 || j == 0 || i == r - 1 || j == c - 1 {
                let k = i + j * r;
                o[k] = a[k];
                h.push(Level(a[k], k));
            }
        }
    }
    while let Some(Level(v, k)) = h.pop() {
        if std::mem::replace(&mut done[k], true) {
            continue;
        }
        let (i, j) = ((k % r) as isize, (k / r) as isize);
        for (di, dj) in around(conn) {
            let (y, x) = (i + di, j + dj);
            if y >= 0 && x >= 0 && (y as usize) < r && (x as usize) < c {
                let m = y as usize + x as usize * r;
                let u = a[m].max(v);
                if !done[m] && u < o[m] {
                    o[m] = u;
                    h.push(Level(u, m));
                }
            }
        }
    }
    o
}
/// Outer boundary of the region holding `start`, its first pixel in column order (Moore tracing, clockwise).
fn trace(inside: &dyn Fn(isize, isize) -> bool, start: (isize, isize), conn: usize) -> Vec<(isize, isize)> {
    // Clockwise from west, rows growing downwards.
    const D: [(isize, isize); 8] = [(0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1)];
    let step = if conn == 4 { 2 } else { 1 };
    let mut out = vec![start];
    let (mut p, mut back) = (start, 0usize);
    let mut first = None;
    loop {
        let mut next = None;
        for k in 1..=8 / step {
            let d = (back + k * step) % 8;
            if inside(p.0 + D[d].0, p.1 + D[d].1) {
                next = Some(d);
                break;
            }
        }
        let Some(d) = next else { out.push(start); return out };
        if first == Some((p, d)) {
            out.pop();
            if out.last() != Some(&start) {
                out.push(start);
            }
            return out;
        }
        first.get_or_insert((p, d));
        p = (p.0 + D[d].0, p.1 + D[d].1);
        out.push(p);
        // Look on from the last background neighbour.
        back = if conn == 4 { (d + 4) % 8 } else { (d + 4 + if d % 2 == 0 { 1 } else { 0 }) % 8 };
        if conn != 4 && d % 2 == 0 {
            back = (d + 5) % 8;
        }
    }
}
fn kernel(m: &str) -> R<(f64, fn(f64) -> f64)> {
    Ok(match m {
        "nearest" | "box" => (1.0, |x| if (-0.5..0.5).contains(&x) { 1.0 } else { 0.0 }),
        "bilinear" | "triangle" | "linear" => (2.0, |x| (1.0 - x.abs()).max(0.0)),
        "bicubic" | "cubic" => (4.0, cubic),
        "lanczos2" => (4.0, |x| lanczos(x, 2.0)),
        "lanczos3" => (6.0, |x| lanczos(x, 3.0)),
        _ => return err(format!("Unknown interpolation method '{m}'.")),
    })
}
fn cubic(x: f64) -> f64 {
    let x = x.abs();
    if x <= 1.0 { (1.5 * x - 2.5) * x * x + 1.0 } else if x <= 2.0 { ((-0.5 * x + 2.5) * x - 4.0) * x + 2.0 } else { 0.0 }
}
fn lanczos(x: f64, n: f64) -> f64 {
    let s = |x: f64| if x == 0.0 { 1.0 } else { (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x) };
    if x.abs() < n { s(x) * s(x / n) } else { 0.0 }
}
/// Resample along one dimension; the kernel widens when shrinking to avoid aliasing.
fn resize_dim(t: &Tensor, d: usize, len: usize, scale: f64, m: &str, anti: bool) -> R<Tensor> {
    let (w, k) = kernel(m)?;
    let n = t.dims[d];
    let shrink = scale < 1.0 && anti;
    let w = if shrink { w / scale } else { w };
    let plan: Vec<Vec<(usize, f64)>> = (1..=len)
        .map(|i| {
            let u = i as f64 / scale + 0.5 * (1.0 - 1.0 / scale);
            let l = (u - w / 2.0).floor();
            let mut v: Vec<(usize, f64)> = (0..w.ceil() as usize + 2)
                .map(|p| {
                    let x = l + p as f64;
                    let g = if shrink { scale * k(scale * (u - x)) } else { k(u - x) };
                    (border(x as isize - 1, n, "symmetric").unwrap(), g)
                })
                .filter(|p| p.1 != 0.0)
                .collect();
            let s: f64 = v.iter().map(|p| p.1).sum();
            v.iter_mut().for_each(|p| p.1 /= s);
            v
        })
        .collect();
    Ok(along(t, Some(d), |v| plan.iter().map(|p| p.iter().map(|(i, g)| v[*i] * g).sum()).collect()))
}
/// Values of one image plane at (x, y) = (column, row), 1-based.
fn sample(p: &[f64], r: usize, c: usize, x: f64, y: f64, m: &str, fill: f64) -> f64 {
    if m == "nearest" {
        let (x, y) = ((x + 0.5).floor(), (y + 0.5).floor());
        return if x >= 1.0 && y >= 1.0 && x <= c as f64 && y <= r as f64 { p[y as usize - 1 + (x as usize - 1) * r] } else { fill };
    }
    const E: f64 = 1e-9;
    if !(x >= 1.0 - E && y >= 1.0 - E && x <= c as f64 + E && y <= r as f64 + E) {
        return fill;
    }
    let (x, y) = (x.clamp(1.0, c as f64) - 1.0, y.clamp(1.0, r as f64) - 1.0);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let at = |i: isize, j: isize| p[border(y0 as isize + i, r, "replicate").unwrap() + border(x0 as isize + j, c, "replicate").unwrap() * r];
    if m == "bicubic" || m == "cubic" {
        return (-1..3).map(|j| cubic(fx - j as f64) * (-1..3).map(|i| cubic(fy - i as f64) * at(i, j)).sum::<f64>()).sum();
    }
    (1.0 - fx) * ((1.0 - fy) * at(0, 0) + fy * at(1, 0)) + fx * ((1.0 - fy) * at(0, 1) + fy * at(1, 1))
}

// --- distances ---
fn distances(x: &Tensor, y: &Tensor, metric: &str, p: f64) -> R<Tensor> {
    let (m, n, k) = (x.rows(), y.rows(), x.cols());
    if k != y.cols() {
        return err("X and Y must have the same number of columns.");
    }
    let rows = |t: &Tensor| -> Vec<Vec<f64>> {
        (0..t.rows())
            .map(|i| {
                let mut v: Vec<f64> = (0..k).map(|j| t.at(i, j)).collect();
                if metric == "correlation" {
                    let u = v.iter().sum::<f64>() / k as f64;
                    v.iter_mut().for_each(|x| *x -= u);
                }
                if matches!(metric, "correlation" | "cosine") {
                    let s = v.iter().map(|x| x * x).sum::<f64>().sqrt();
                    v.iter_mut().for_each(|x| *x /= s);
                }
                v
            })
            .collect()
    };
    let (a, b) = (rows(x), rows(y));
    let acc = |a: &[f64], b: &[f64], f: &dyn Fn(f64, f64) -> f64| a.iter().zip(b).map(|(x, y)| f(*x, *y)).sum::<f64>();
    let sq = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f64>();
    let f: Box<dyn Fn(&[f64], &[f64]) -> f64> = match metric {
        "euclidean" => Box::new(move |a, b| sq(a, b).sqrt()),
        "squaredeuclidean" | "sqeuclidean" => Box::new(sq),
        "cityblock" => Box::new(move |a, b| acc(a, b, &|x, y| (x - y).abs())),
        "chebychev" => Box::new(|a, b| a.iter().zip(b).fold(0.0, |m, (x, y)| m.max((x - y).abs()))),
        "minkowski" => Box::new(move |a, b| acc(a, b, &|x, y| (x - y).abs().powf(p)).powf(1.0 / p)),
        "cosine" | "correlation" => Box::new(move |a, b| (1.0 - acc(a, b, &|x, y| x * y)).max(0.0)),
        "hamming" => Box::new(move |a, b| acc(a, b, &|x, y| (x != y) as u8 as f64) / k as f64),
        "jaccard" => Box::new(move |a, b| acc(a, b, &|x, y| (x != y && (x != 0.0 || y != 0.0)) as u8 as f64) / acc(a, b, &|x, y| (x != 0.0 || y != 0.0) as u8 as f64)),
        _ => return err(format!("Unknown distance '{metric}'.")),
    };
    Ok(Tensor::new(vec![m, n], b.iter().flat_map(|b| a.iter().map(|a| f(a, b)).collect::<Vec<_>>()).collect()))
}
/// Agglomerative clustering of a condensed distance vector (Lance-Williams updates).
fn linkage(y: &[f64], method: &str) -> R<Tensor> {
    let n = ((1.0 + (1.0 + 8.0 * y.len() as f64).sqrt()) / 2.0).round() as usize;
    if n < 2 || n * (n - 1) / 2 != y.len() {
        return err("Y must be a distance vector as returned by PDIST.");
    }
    let sq = matches!(method, "ward" | "centroid" | "median");
    let mut d = vec![f64::INFINITY; n * n];
    let mut k = 0;
    for j in 0..n {
        for i in j + 1..n {
            let v = if sq { y[k] * y[k] } else { y[k] };
            (d[i + j * n], d[j + i * n]) = (v, v);
            k += 1;
        }
    }
    let mut id: Vec<usize> = (1..=n).collect();
    let mut size = vec![1.0; n];
    let mut live: Vec<usize> = (0..n).collect();
    let mut z = Tensor::zeros(&[n - 1, 3]);
    for s in 0..n - 1 {
        let (mut b, mut p, mut q) = (f64::INFINITY, live[0], live[1]);
        for (u, &j) in live.iter().enumerate() {
            for &i in &live[u + 1..] {
                if d[i + j * n] < b {
                    (b, p, q) = (d[i + j * n], j, i);
                }
            }
        }
        let (a, c) = (id[p].min(id[q]), id[p].max(id[q]));
        z.re[s] = a as f64;
        z.re[s + n - 1] = c as f64;
        z.re[s + 2 * (n - 1)] = if sq { b.max(0.0).sqrt() } else { b };
        let (np, nq) = (size[p], size[q]);
        for &k in &live {
            if k == p || k == q {
                continue;
            }
            let (x, y) = (d[p + k * n], d[q + k * n]);
            let v = match method {
                "single" => x.min(y),
                "complete" => x.max(y),
                "average" => (np * x + nq * y) / (np + nq),
                "weighted" => (x + y) / 2.0,
                "centroid" => (np * x + nq * y) / (np + nq) - np * nq * b / (np + nq).powi(2),
                "median" => (x + y) / 2.0 - b / 4.0,
                "ward" => { let t = np + nq + size[k]; ((np + size[k]) * x + (nq + size[k]) * y - size[k] * b) / t }
                _ => return err(format!("Unknown linkage method '{method}'.")),
            };
            (d[p + k * n], d[k + p * n]) = (v, v);
        }
        size[p] = np + nq;
        id[p] = n + s + 1;
        live.retain(|x| *x != q);
    }
    Ok(z)
}

// --- linear programs ---
/// min c'x subject to rows a x (+ slack) = b and bounds; one slack per row, whose own bounds say `<=` or `=`.
struct Lp<'a> {
    m: usize,
    n: usize,
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    stop: &'a AtomicBool,
}
#[derive(Clone)]
struct Basis {
    head: Vec<usize>,
    /// Nonbasic variables resting at their upper bound.
    high: Vec<bool>,
}
struct LpOut {
    status: f64,
    x: Vec<f64>,
    y: Vec<f64>,
    d: Vec<f64>,
    basis: Basis,
    iters: usize,
}
impl Lp<'_> {
    fn column(&self, j: usize) -> Vec<f64> {
        if j < self.n {
            self.a[j * self.m..(j + 1) * self.m].to_vec()
        } else {
            (0..self.m).map(|i| (i == j - self.n) as u8 as f64).collect()
        }
    }
    fn dot(&self, y: &[f64], j: usize) -> f64 {
        if j < self.n { self.a[j * self.m..(j + 1) * self.m].iter().zip(y).map(|(a, b)| a * b).sum() } else { y[j - self.n] }
    }
    /// Inverse of the basis matrix; dependent columns are replaced by slacks.
    fn invert(&self, bs: &mut Basis) -> Vec<f64> {
        let m = self.m;
        let mut inv = vec![0.0; m * m];
        (0..m).for_each(|i| inv[i + i * m] = 1.0);
        let mut free: Vec<bool> = vec![true; m];
        let old = bs.head.clone();
        let mut head = vec![usize::MAX; m];
        // Slacks first: they cost nothing.
        let mut order = old.clone();
        order.sort_by_key(|j| *j < self.n);
        for j in order {
            let col = self.column(j);
            let v: Vec<f64> = (0..m).map(|i| (0..m).map(|k| inv[i + k * m] * col[k]).sum()).collect();
            let Some(r) = (0..m).filter(|i| free[*i]).max_by(|p, q| v[*p].abs().total_cmp(&v[*q].abs())) else { break };
            if v[r].abs() < 1e-11 {
                continue;
            }
            self.pivot(&mut inv, &v, r);
            free[r] = false;
            head[r] = j;
        }
        for r in 0..m {
            if head[r] == usize::MAX {
                // A slack whose column completes the basis.
                let used: Vec<usize> = head.iter().copied().filter(|h| *h != usize::MAX).collect();
                let best = (0..m).filter(|i| !used.contains(&(self.n + i))).max_by(|p, q| inv[r + p * m].abs().total_cmp(&inv[r + q * m].abs())).unwrap_or(r);
                let v: Vec<f64> = (0..m).map(|i| inv[i + best * m]).collect();
                if v[r] != 0.0 {
                    self.pivot(&mut inv, &v, r);
                }
                head[r] = self.n + best;
            }
        }
        bs.head = head;
        inv
    }
    fn pivot(&self, inv: &mut [f64], v: &[f64], r: usize) {
        let m = self.m;
        for k in 0..m {
            let col = &mut inv[k * m..(k + 1) * m];
            let p = col[r] / v[r];
            if p != 0.0 {
                col.iter_mut().zip(v).for_each(|(x, v)| *x -= v * p);
            }
            col[r] = p;
        }
    }
    /// Primal simplex method with bounded variables. Any basis may be given to start from.
    fn solve(&self, lo: &[f64], hi: &[f64], start: Option<&Basis>, maxit: usize) -> LpOut {
        let (m, n) = (self.m, self.n);
        let t = n + m;
        let mut bs = start.cloned().unwrap_or_else(|| Basis { head: (n..t).collect(), high: vec![false; t] });
        let cs = self.c.iter().fold(1e-300f64, |s, x| s.max(x.abs()));
        let (ptol, dtol) = (1e-9 * self.b.iter().fold(1.0f64, |s, x| s.max(x.abs())).min(1e4), 1e-9 * cs);
        let mut inv = self.invert(&mut bs);
        let mut basic = vec![false; t];
        let mut x = vec![0.0; t];
        let rest = |j: usize, high: bool| if high && hi[j].is_finite() { hi[j] } else if lo[j].is_finite() { lo[j] } else if hi[j].is_finite() { hi[j] } else { 0.0 };
        let place = |bs: &Basis, inv: &[f64], basic: &mut [bool], x: &mut [f64]| {
            basic.fill(false);
            bs.head.iter().for_each(|j| basic[*j] = true);
            let mut r = self.b.clone();
            for j in 0..t {
                if !basic[j] {
                    x[j] = rest(j, bs.high[j]);
                    if x[j] != 0.0 {
                        if j < n { r.iter_mut().zip(&self.a[j * m..(j + 1) * m]).for_each(|(r, a)| *r -= a * x[j]) } else { r[j - n] -= x[j] }
                    }
                }
            }
            for (i, j) in bs.head.iter().enumerate() {
                x[*j] = (0..m).map(|k| inv[i + k * m] * r[k]).sum();
            }
        };
        place(&bs, &inv, &mut basic, &mut x);
        let (mut since, mut flat) = (0, 0);
        let mut status = 0.0;
        let mut iters = 0;
        let mut checked = false;
        let mut phase1 = true;
        while iters < maxit {
            if iters % 64 == 0 && self.stop.load(Ordering::Relaxed) {
                break;
            }
            if since >= 60 {
                inv = self.invert(&mut bs);
                place(&bs, &inv, &mut basic, &mut x);
                since = 0;
            }
            // Costs of the basic variables: infeasibility first, then the objective.
            let off = |j: usize, v: f64| if v < lo[j] - ptol { -1.0 } else if v > hi[j] + ptol { 1.0 } else { 0.0 };
            let w: Vec<f64> = bs.head.iter().map(|j| off(*j, x[*j])).collect();
            phase1 = w.iter().any(|v| *v != 0.0);
            let cb: Vec<f64> = if phase1 { w.clone() } else { bs.head.iter().map(|j| if *j < n { self.c[*j] } else { 0.0 }).collect() };
            let y: Vec<f64> = (0..m).map(|k| (0..m).map(|i| cb[i] * inv[i + k * m]).sum()).collect();
            let tol = if phase1 { 1e-9 } else { dtol };
            let bland = flat > 50;
            let (mut enter, mut best, mut up) = (None, 0.0, true);
            for j in 0..t {
                if basic[j] || lo[j] == hi[j] {
                    continue;
                }
                let d = if phase1 || j >= n { 0.0 } else { self.c[j] } - self.dot(&y, j);
                let can_up = x[j] < hi[j];
                let can_down = x[j] > lo[j];
                let s = if d < -tol && can_up { -d } else if d > tol && can_down { d } else { continue };
                if s > best {
                    (enter, best, up) = (Some(j), s, d < 0.0);
                    if bland {
                        break;
                    }
                }
            }
            let Some(e) = enter else {
                // Confirm with a fresh inverse before the verdict.
                if !checked && since > 0 {
                    checked = true;
                    since = 60;
                    continue;
                }
                status = if phase1 { -2.0 } else { 1.0 };
                break;
            };
            checked = false;
            let col = self.column(e);
            let v: Vec<f64> = (0..m).map(|i| (0..m).map(|k| inv[i + k * m] * col[k]).sum()).collect();
            let s = if up { 1.0 } else { -1.0 };
            let (mut step, mut leave, mut to_high) = (hi[e] - lo[e], None, false);
            let mut size = 0.0;
            for i in 0..m {
                let g = -s * v[i];
                if g.abs() < 1e-9 {
                    continue;
                }
                let j = bs.head[i];
                let (q, high) = if w[i] < 0.0 {
                    // Below its lower bound: blocks when it gets there.
                    if g < 0.0 { continue }
                    (lo[j] - x[j], false)
                } else if w[i] > 0.0 {
                    if g > 0.0 { continue }
                    (x[j] - hi[j], true)
                } else if g > 0.0 {
                    (hi[j] - x[j], true)
                } else {
                    (x[j] - lo[j], false)
                };
                if !q.is_finite() {
                    continue;
                }
                let q = q.max(0.0) / g.abs();
                let tie = 1e-10 * (1.0 + step.abs().min(1e10));
                if q < step - tie || (q <= step + tie && if bland { leave.is_some_and(|l: usize| j < bs.head[l]) } else { g.abs() > size }) {
                    (step, leave, to_high, size) = (q.min(step.max(q)), Some(i), high, g.abs());
                }
            }
            if !step.is_finite() {
                status = if phase1 { -2.0 } else { -3.0 };
                if since > 0 {
                    since = 60;
                    if flat != usize::MAX {
                        (flat, status) = (usize::MAX, 0.0);
                        continue;
                    }
                }
                break;
            }
            flat = if step > 1e-12 { 0 } else { flat.saturating_add(1) };
            for i in 0..m {
                x[bs.head[i]] -= s * v[i] * step;
            }
            x[e] += s * step;
            iters += 1;
            match leave {
                None => bs.high[e] = up,
                Some(r) => {
                    let l = bs.head[r];
                    x[l] = if to_high { hi[l] } else { lo[l] };
                    bs.high[l] = to_high;
                    basic[l] = false;
                    basic[e] = true;
                    bs.head[r] = e;
                    self.pivot(&mut inv, &v, r);
                    since += 1;
                }
            }
        }
        if iters > 0 && status != -2.0 {
            inv = self.invert(&mut bs);
            place(&bs, &inv, &mut basic, &mut x);
        }
        let _ = phase1;
        let y: Vec<f64> = (0..m).map(|k| (0..m).map(|i| if bs.head[i] < n { self.c[bs.head[i]] * inv[i + k * m] } else { 0.0 }).sum()).collect();
        let d = (0..n).map(|j| if basic[j] { 0.0 } else { self.c[j] - self.dot(&y, j) }).collect();
        LpOut { status, x, y, d, basis: bs, iters }
    }
}
/// The rows of [A; Aeq] scaled to unit size, with the slack bounds appended to lb and ub.
fn make_lp<'a>(a: &[Value], stop: &'a AtomicBool) -> R<(Lp<'a>, Vec<f64>, Vec<f64>, Vec<f64>)> {
    let c = num(&a[0])?.re.clone();
    let n = c.len();
    let (ai, bi, ae, be, lb, ub) = (num(&a[1])?, num(&a[2])?, num(&a[3])?, num(&a[4])?, num(&a[5])?, num(&a[6])?);
    let (p, q) = (bi.re.len(), be.re.len());
    if ai.re.len() != p * n || ae.re.len() != q * n || lb.re.len() != n || ub.re.len() != n {
        return err("The sizes of the constraint matrices do not match the number of variables.");
    }
    let m = p + q;
    check_size(&[m + 1, m + n + 1])?;
    let mut x = vec![0.0; m * n];
    for j in 0..n {
        x[j * m..j * m + p].copy_from_slice(&ai.re[j * p..(j + 1) * p]);
        x[j * m + p..(j + 1) * m].copy_from_slice(&ae.re[j * q..(j + 1) * q]);
    }
    let mut b = [&bi.re[..], &be.re[..]].concat();
    if c.iter().chain(&x).any(|v| !v.is_finite()) || b.iter().any(|v| v.is_nan()) {
        return err("The coefficients must be finite numbers.");
    }
    let (mut lo, mut hi) = (lb.re.clone(), ub.re.clone());
    let mut scale = vec![1.0; m];
    for i in 0..m {
        let s = (0..n).fold(0.0f64, |s, j| s.max(x[i + j * m].abs()));
        let free = i < p && b[i] == f64::INFINITY;
        scale[i] = if s > 0.0 { 1.0 / s } else { 1.0 };
        (0..n).for_each(|j| x[i + j * m] *= if free { 0.0 } else { scale[i] });
        b[i] = if free { 0.0 } else { (b[i] * scale[i]).clamp(-1e300, 1e300) };
        lo.push(0.0);
        hi.push(if i < p { f64::INFINITY } else { 0.0 });
    }
    Ok((Lp { m, n, a: x, b, c, stop }, lo, hi, scale))
}
/// Branch and bound over the integer variables, diving towards the nearest integer.
fn milp(lp: &Lp, lo: Vec<f64>, hi: Vec<f64>, ints: &[usize], gap: f64, nodes: usize, secs: f64) -> (f64, Vec<f64>, f64, f64, usize) {
    let n = lp.n;
    let begun = std::time::Instant::now();
    let cost = |x: &[f64]| -> f64 { x.iter().zip(&lp.c).map(|(x, c)| x * c).sum() };
    let mut best: Option<(f64, Vec<f64>)> = None;
    let whole = lp.c.iter().enumerate().all(|(j, c)| *c == 0.0 || c.fract() == 0.0 && ints.contains(&j));
    let mut stack = vec![(f64::NEG_INFINITY, lo, hi, None::<Basis>)];
    let (mut count, mut status, mut root) = (0, 1.0, f64::NEG_INFINITY);
    let mut open = f64::INFINITY;
    while let Some((bound, lo, hi, bs)) = stack.pop() {
        let cut = |f: f64| best.as_ref().is_some_and(|b| f >= b.0 - (gap * b.0.abs()).max(1e-9) || whole && f > b.0 - 1.0 + 1e-6);
        if cut(bound) {
            continue;
        }
        if count >= nodes || begun.elapsed().as_secs_f64() > secs || lp.stop.load(Ordering::Relaxed) {
            status = if best.is_some() { 2.0 } else { 0.0 };
            open = open.min(bound);
            break;
        }
        count += 1;
        let r = lp.solve(&lo, &hi, bs.as_ref(), 50_000);
        if r.status == -3.0 && count == 1 {
            return (-3.0, vec![], 0.0, f64::NEG_INFINITY, count);
        }
        if r.status == -2.0 || r.status == -3.0 {
            continue;
        }
        let f = cost(&r.x[..n]);
        if count == 1 {
            root = f;
        }
        if cut(f) {
            continue;
        }
        let frac = |v: f64| (v - v.round()).abs();
        // The most fractional variable, preferring expensive ones.
        let pick = ints.iter().copied().filter(|j| frac(r.x[*j]) > 1e-6).max_by(|a, b| (frac(r.x[*a]) * (1.0 + lp.c[*a].abs())).total_cmp(&(frac(r.x[*b]) * (1.0 + lp.c[*b].abs()))));
        let Some(j) = pick else {
            let mut x = r.x[..n].to_vec();
            if ints.len() == n {
                x.iter_mut().for_each(|v| *v = v.round());
            } else if ints.iter().any(|j| x[*j] != x[*j].round()) {
                // Settle the other variables with the integers fixed exactly.
                let (mut l, mut h) = (lo.clone(), hi.clone());
                ints.iter().for_each(|j| { l[*j] = x[*j].round(); h[*j] = l[*j]; });
                let s = lp.solve(&l, &h, Some(&r.basis), 50_000);
                if s.status == 1.0 { x = s.x[..n].to_vec() }
                ints.iter().for_each(|j| x[*j] = x[*j].round());
            }
            let f = cost(&x);
            if best.as_ref().map_or(true, |b| f < b.0) {
                best = Some((f, x));
            }
            continue;
        };
        let v = r.x[j];
        let (mut l, mut h) = (lo.clone(), hi.clone());
        h[j] = v.floor();
        l[j] = v.floor() + 1.0;
        let down = (f, lo, h, Some(r.basis.clone()));
        let up = (f, l, hi, Some(r.basis));
        if v - v.floor() < 0.5 { stack.push(up); stack.push(down) } else { stack.push(down); stack.push(up) }
    }
    let low = stack.iter().map(|s| s.0).fold(open, f64::min);
    match best {
        Some((f, x)) => (status, x, f, if status == 1.0 { f } else { low.min(f).max(root) }, count),
        None => (if status == 1.0 { -2.0 } else { status }, vec![], 0.0, root, count),
    }
}

// --- quadratic programs ---
/// min 1/2 x'Hx + f'x subject to Ax <= b, Aeq x = beq for positive definite H
/// (dual active set method in the coordinates where H is the identity).
/// Returns x, the multipliers of all rows (equalities last), and success.
fn qp(h: &Tensor, f: &[f64], a: &Tensor, b: &[f64], neq: usize) -> R<Option<(Vec<f64>, Vec<f64>, bool)>> {
    let n = f.len();
    let m = b.len();
    let Ok(l) = la::chol(h)? else { return Ok(None) };
    // H = R'R; solve R'z = v and Rz = v.
    let fwd = |v: &mut [f64]| for i in 0..n { let s: f64 = (0..i).map(|k| l.at(k, i) * v[k]).sum(); v[i] = (v[i] - s) / l.at(i, i); };
    let back = |v: &mut [f64]| for i in (0..n).rev() { let s: f64 = (i + 1..n).map(|k| l.at(i, k) * v[k]).sum(); v[i] = (v[i] - s) / l.at(i, i); };
    let mut u: Vec<f64> = f.iter().map(|x| -x).collect();
    fwd(&mut u);
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
    // Rows as v'u >= d, scaled to unit length.
    let mut rows = vec![];
    for i in 0..m {
        let mut v: Vec<f64> = (0..n).map(|j| -a.at(i, j)).collect();
        fwd(&mut v);
        let s = dot(&v, &v).sqrt();
        if s > 0.0 {
            v.iter_mut().for_each(|x| *x /= s);
        }
        rows.push((v, if s > 0.0 { -b[i] / s } else { -b[i] }, s));
    }
    let mut set: Vec<usize> = vec![];
    let mut lam: Vec<f64> = vec![];
    let mut sign = vec![1.0; m];
    let mut ok = true;
    let unit = |u: &[f64]| 1.0 + dot(u, u).sqrt();
    'outer: for _ in 0..50 * (m + n) + 100 {
        let tol = 1e-11 * unit(&u);
        // Equalities first, then the most violated inequality.
        let mut p = None;
        for i in m - neq..m {
            if !set.contains(&i) && rows[i].1.is_finite() {
                let g = dot(&rows[i].0, &u) - rows[i].1;
                if rows[i].2 == 0.0 {
                    if g.abs() > 1e-9 { ok = false; break 'outer }
                    continue;
                }
                if g.abs() > tol {
                    if g > 0.0 {
                        rows[i].0.iter_mut().for_each(|x| *x = -*x);
                        rows[i].1 = -rows[i].1;
                        sign[i] = -sign[i];
                    }
                    p = Some(i);
                    break;
                }
            }
        }
        if p.is_none() {
            let mut worst = -tol;
            for i in 0..m - neq {
                if set.contains(&i) {
                    continue;
                }
                let g = dot(&rows[i].0, &u) - rows[i].1;
                if g < worst {
                    if rows[i].2 == 0.0 { if g < -1e-9 { ok = false; break 'outer } else { continue } }
                    worst = g;
                    p = Some(i);
                }
            }
        }
        let Some(p) = p else { break };
        let mut lp = 0.0;
        loop {
            // Project the new normal onto the span of the active ones (Gram-Schmidt, twice).
            let k = set.len();
            let mut q: Vec<Vec<f64>> = Vec::with_capacity(k);
            let mut r = vec![0.0; k * k];
            for (j, s) in set.iter().enumerate() {
                let mut v = rows[*s].0.clone();
                for _ in 0..2 {
                    for (i, e) in q.iter().enumerate() {
                        let c = dot(e, &v);
                        r[i + j * k] += c;
                        v.iter_mut().zip(e).for_each(|(x, e)| *x -= c * e);
                    }
                }
                let s = dot(&v, &v).sqrt();
                r[j + j * k] = s;
                v.iter_mut().for_each(|x| *x /= s);
                q.push(v);
            }
            let mut z = rows[p].0.clone();
            let mut c = vec![0.0; k];
            for _ in 0..2 {
                for (i, e) in q.iter().enumerate() {
                    let t = dot(e, &z);
                    c[i] += t;
                    z.iter_mut().zip(e).for_each(|(x, e)| *x -= t * e);
                }
            }
            for i in (0..k).rev() {
                c[i] = (c[i] - (i + 1..k).map(|j| r[i + j * k] * c[j]).sum::<f64>()) / r[i + i * k];
            }
            let zz = dot(&z, &z);
            let (mut t1, mut out) = (f64::INFINITY, 0);
            for i in 0..k {
                if set[i] < m - neq && c[i] > 1e-13 && lam[i] / c[i] < t1 {
                    (t1, out) = (lam[i] / c[i], i);
                }
            }
            let g = rows[p].1 - dot(&rows[p].0, &u);
            let t2 = if zz > 1e-18 { g / zz } else { f64::INFINITY };
            if zz <= 1e-18 && g.abs() < 1e-8 * unit(&u) && t1.is_infinite() {
                // A redundant row, satisfied up to rounding.
                rows[p].1 = f64::NEG_INFINITY;
                continue 'outer;
            }
            let t = t1.min(t2);
            if !t.is_finite() {
                ok = false;
                break 'outer;
            }
            lam.iter_mut().zip(&c).for_each(|(l, c)| *l -= t * c);
            lp += t;
            if t2.is_finite() {
                u.iter_mut().zip(&z).for_each(|(u, z)| *u += t * z);
            }
            if t2 <= t1 {
                set.push(p);
                lam.push(lp);
                continue 'outer;
            }
            set.remove(out);
            lam.remove(out);
        }
    }
    back(&mut u);
    let mut y = vec![0.0; m];
    for (i, s) in set.iter().enumerate() {
        y[*s] = lam[i] * sign[*s] / rows[*s].2;
    }
    Ok(Some((u, y, ok)))
}

pub fn register(t: &mut Table) {
    // [y, zf] = filter(b, a, x, zi, dim)
    def!(t, "filter", 3, 5, |it, a, n| {
        let (b, c) = (cx(num(&a[0])?), cx(num(&a[1])?));
        let Some(&c0) = c.first().filter(|c| **c != (0.0, 0.0)) else { return err("First denominator filter coefficient must be non-zero.") };
        let l = b.len().max(c.len()).max(1);
        let norm = |v: Vec<C>| -> Vec<C> { (0..l).map(|i| v.get(i).map_or((0.0, 0.0), |x| cdiv(*x, c0))).collect() };
        let (b, c) = (norm(b), norm(c));
        let x = num(&a[2])?;
        let d = dim_arg(&a, 4)?.unwrap_or_else(|| first_dim(&x.dims));
        let fs = fibers(&x.dims, d);
        let zi = a.get(3).filter(|v| !v.is_empty()).map(num).transpose()?;
        if let Some(z) = zi {
            if z.re.len() != l - 1 && z.re.len() != (l - 1) * fs.len() {
                return err("Initial conditions must be a vector of length max(length(a),length(b))-1, or an array with the leading dimension of size max(length(a),length(b))-1 and with remaining dimensions matching those of x.");
            }
        }
        let real = x.im.is_none() && b.iter().chain(&c).all(|v| v.1 == 0.0) && zi.map_or(true, |z| z.im.is_none());
        let z0 = |k: usize, i: usize| zi.map_or((0.0, 0.0), |z| { let j = if z.re.len() == l - 1 { i } else { i + k * (l - 1) }; (z.re[j], z.imag(j)) });
        let (mut re, mut im) = (vec![0.0; x.re.len()], vec![0.0; if real { 0 } else { x.re.len() }]);
        let (mut zr, mut zm) = (vec![], vec![]);
        let (br, cr): (Vec<f64>, Vec<f64>) = (b.iter().map(|v| v.0).collect(), c.iter().map(|v| v.0).collect());
        for (k, (s, st, len)) in fs.iter().enumerate() {
            if real {
                let mut z: Vec<f64> = (0..l - 1).map(|i| z0(k, i).0).collect();
                let v: Vec<f64> = (0..*len).map(|i| x.re[s + i * st]).collect();
                filter_real(&br, &cr, &v, &mut z).into_iter().enumerate().for_each(|(i, y)| re[s + i * st] = y);
                zr.extend(z);
            } else {
                let mut z: Vec<C> = (0..l - 1).map(|i| z0(k, i)).collect();
                let v: Vec<C> = (0..*len).map(|i| (x.re[s + i * st], x.imag(s + i * st))).collect();
                filter(&b, &c, &v, &mut z).into_iter().enumerate().for_each(|(i, y)| (re[s + i * st], im[s + i * st]) = y);
                zr.extend(z.iter().map(|v| v.0));
                zm.extend(z.iter().map(|v| v.1));
            }
        }
        let class = if x.class == Class::Single { Class::Single } else { Class::Double };
        let mk = |d: Vec<usize>, re: Vec<f64>, im: Vec<f64>| if im.is_empty() { Tensor::new(d, re) } else { Tensor::complex(d, re, im) };
        let zd = vec![l - 1, zr.len() / (l - 1).max(1)];
        let zd = if l == 1 { vec![0, fs.len()] } else { zd };
        Ok(vec![mk(x.dims.clone(), re, im).fit_class(class).into(), mk(zd, zr, zm).into()])
    });
    def!(t, "conv", 2, 3, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        if !(x.is_vector() || x.re.is_empty()) || !(y.is_vector() || y.re.is_empty()) {
            return err("A and B must be vectors.");
        }
        check_size(&[x.re.len(), y.re.len() / 64 + 1])?;
        let part = |p: &[f64], q: &[f64]| numeric::conv(p, q);
        let (mut re, mut im) = (part(&x.re, &y.re), None);
        if x.im.is_some() || y.im.is_some() {
            let z = (vec![0.0; x.re.len()], vec![0.0; y.re.len()]);
            let (xi, yi) = (x.im.as_ref().unwrap_or(&z.0), y.im.as_ref().unwrap_or(&z.1));
            let (p, q, r) = (part(xi, yi), part(&x.re, yi), part(xi, &y.re));
            re.iter_mut().zip(p).for_each(|(a, b)| *a -= b);
            im = Some(q.iter().zip(r).map(|(a, b)| a + b).collect::<Vec<f64>>());
        }
        let cut = |r: Vec<f64>| match opt_str(&a, 2).as_deref() {
            Some("same") if !r.is_empty() => { let s = y.re.len() / 2; r[s..s + x.re.len()].to_vec() }
            Some("valid") => if x.re.len() >= y.re.len() && !y.re.is_empty() { r[y.re.len() - 1..x.re.len()].to_vec() } else { vec![] },
            _ => r,
        };
        let re = cut(re);
        let d = if x.dims[1] == 1 && x.re.len() > 1 || x.re.len() == 1 && y.dims[1] == 1 { vec![re.len(), 1] } else { vec![1, re.len()] };
        let single = x.class == Class::Single || y.class == Class::Single;
        let r = match im { Some(im) => Tensor::complex(d, re, cut(im)), None => Tensor::new(d, re) };
        one(r.fit_class(if single { Class::Single } else { Class::Double }))
    });
    def!(t, "movmean", 2, 9, |it, a, n| moving("mean", a));
    def!(t, "movsum", 2, 9, |it, a, n| moving("sum", a));
    def!(t, "movprod", 2, 9, |it, a, n| moving("prod", a));
    def!(t, "movmedian", 2, 9, |it, a, n| moving("median", a));
    def!(t, "movmax", 2, 9, |it, a, n| moving("max", a));
    def!(t, "movmin", 2, 9, |it, a, n| moving("min", a));
    def!(t, "movstd", 2, 9, |it, a, n| moving("std", a));
    def!(t, "movvar", 2, 9, |it, a, n| moving("var", a));
    def!(t, "movmad", 2, 9, |it, a, n| moving("mad", a));

    // --- images ---
    def!(t, "imfilter", 2, 9, |it, a, n| {
        let full = take_flag(&mut a, "full");
        let flip = take_flag(&mut a, "conv");
        let _ = (take_flag(&mut a, "same"), take_flag(&mut a, "corr"));
        let (mut mode, mut fill) = ("constant".to_string(), 0.0);
        for v in &a[2..] {
            match v.str_opt() {
                Some(s) if matches!(s.as_str(), "symmetric" | "replicate" | "circular") => mode = s,
                Some(s) => return err(format!("Unknown option '{s}'.")),
                None => fill = v.scalar()?,
            }
        }
        let (x, h) = (num(&a[0])?, num(&a[1])?);
        if h.dims.len() > 2 || h.re.is_empty() {
            return err("The filter must be a nonempty matrix.");
        }
        if x.re.is_empty() {
            return one(a[0].clone());
        }
        let r = imfilter(x, h, &mode, fill, full, flip);
        one(if x.class == Class::Logical { let r = r.map(|v| (v >= 0.5) as u8 as f64); r.fit_class(Class::Logical) } else { r.fit_class(x.class) })
    });
    def!(t, "medfilt2", 1, 3, |it, a, n| {
        let mode = if a.len() > 1 { a.last().and_then(|v| v.str_opt()) } else { None };
        if mode.is_some() {
            a.pop();
        }
        let mode = mode.unwrap_or_else(|| "zeros".into());
        let x = num(&a[0])?;
        let d = a.get(1).map_or(Ok(vec![3, 3]), |v| size_args(std::slice::from_ref(v)))?;
        if x.dims.len() > 2 || d.len() > 2 || d.contains(&0) || d[0] * d[1] > 1 << 16 {
            return err("medfilt2 needs a matrix and a window [M N].");
        }
        let off = offsets(&Tensor::new(d.clone(), vec![1.0; d[0] * d[1]]));
        let r = neighbourhood(&x.re, x.rows(), x.cols(), &off, &mode, if mode == "indexed" && x.class.is_float() { 1.0 } else { 0.0 }, |v| median(v));
        one(Tensor::new(x.dims.clone(), r).fit_class(x.class))
    });
    def!(t, "ordfilt2", 3, 4, |it, a, n| {
        let (x, h) = (num(&a[0])?, num(&a[2])?);
        let k = a[1].index_size()?;
        let off = if h.dims.len() > 2 { vec![] } else { offsets(h) };
        if x.dims.len() > 2 || k < 1 || k > off.len() {
            return err("ORDER must lie between 1 and the number of nonzero elements of DOMAIN.");
        }
        let mode = opt_str(&a, 3).unwrap_or_default();
        let r = neighbourhood(&x.re, x.rows(), x.cols(), &off, &mode, 0.0, |v| *v.select_nth_unstable_by(k - 1, f64::total_cmp).1);
        one(Tensor::new(x.dims.clone(), r).fit_class(x.class))
    });
    // morph_(A, nhood, erode)
    def!(t, "morph_", 3, 3, |it, a, n| {
        let (x, h) = (num(&a[0])?, num(&a[1])?);
        if h.dims.len() > 2 {
            return err("The structuring element must be flat.");
        }
        one(dilate(x, h, a[2].is_true()?))
    });
    def!(t, "bwlabel", 1, 2, |it, a, n| {
        let x = num(&a[0])?;
        la::need_2d(x)?;
        let conn = a.get(1).map_or(Ok(8.0), |v| v.scalar())?;
        if conn != 4.0 && conn != 8.0 {
            return err("Connectivity must be 4 or 8.");
        }
        let b: Vec<bool> = x.re.iter().map(|v| *v != 0.0).collect();
        let (l, k) = label(&b, x.rows(), x.cols(), conn as usize);
        Ok(vec![Tensor::new(x.dims.clone(), l).into(), (k as f64).into()])
    });
    def!(t, "fill_", 2, 2, |it, a, n| {
        let x = num(&a[0])?;
        la::need_2d(x)?;
        one(Tensor::with_class(x.dims.clone(), fill_holes(&x.re, x.rows(), x.cols(), a[1].scalar()? as usize), x.class))
    });
    // Grow the marker under the mask until nothing changes: two raster scans, then a queue for the rest.
    def!(t, "imreconstruct", 2, 3, |it, a, n| {
        let (m, k) = (num(&a[0])?, num(&a[1])?);
        la::need_2d(k)?;
        if m.dims != k.dims {
            return err("The marker and the mask must have the same size.");
        }
        let nb = around(a.get(2).map_or(Ok(8.0), |v| v.scalar())? as usize);
        let (r, c) = (k.rows() as isize, k.cols() as isize);
        let mut o: Vec<f64> = m.re.iter().zip(&k.re).map(|(a, b)| a.min(*b)).collect();
        let at = |p: usize, d: &(isize, isize)| {
            let (i, j) = (p as isize % r + d.0, p as isize / r + d.1);
            (i >= 0 && j >= 0 && i < r && j < c).then_some((i + j * r) as usize)
        };
        let mut queue = std::collections::VecDeque::new();
        for back in [false, true] {
            for q in 0..o.len() {
                let p = if back { o.len() - 1 - q } else { q };
                let best = nb.iter().filter_map(|d| at(p, d)).filter(|x| (*x > p) == back).fold(o[p], |v, x| v.max(o[x]));
                o[p] = best.min(k.re[p]);
                if back && nb.iter().filter_map(|d| at(p, d)).any(|x| x > p && o[x] < o[p] && o[x] < k.re[x]) {
                    queue.push_back(p);
                }
            }
        }
        while let Some(p) = queue.pop_front() {
            for x in nb.iter().filter_map(|d| at(p, d)) {
                if o[x] < o[p] && o[x] < k.re[x] {
                    o[x] = o[p].min(k.re[x]);
                    queue.push_back(x);
                }
            }
        }
        one(Tensor::with_class(k.dims.clone(), o, k.class))
    });
    // edt_(BW): squared distance to the nearest nonzero pixel and its index
    def!(t, "edt_", 1, 1, |it, a, n| {
        let x = num(&a[0])?;
        la::need_2d(x)?;
        let (d, i) = distance(&x.re, x.rows(), x.cols());
        Ok(vec![Tensor::new(x.dims.clone(), d).into(), Tensor::new(x.dims.clone(), i).into()])
    });
    // boundaries_(BW, conn): one [row col] list for every region
    def!(t, "boundaries_", 2, 2, |it, a, n| {
        let x = num(&a[0])?;
        la::need_2d(x)?;
        let conn = a[1].scalar()? as usize;
        let (r, c) = (x.rows(), x.cols());
        let (l, k) = label(&x.re.iter().map(|v| *v != 0.0).collect::<Vec<_>>(), r, c, conn);
        let mut out: Vec<Value> = vec![];
        for (s, v) in l.iter().enumerate() {
            if *v as usize != out.len() + 1 {
                continue;
            }
            let inside = |i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < r && (j as usize) < c && l[i as usize + j as usize * r] == *v;
            let b = trace(&inside, ((s % r) as isize, (s / r) as isize), conn);
            out.push(Tensor::new(vec![b.len(), 2], b.iter().map(|p| p.0 as f64 + 1.0).chain(b.iter().map(|p| p.1 as f64 + 1.0)).collect()).into());
        }
        debug_assert_eq!(out.len(), k);
        Ok(vec![Arr::col(out).into(), Tensor::new(x.dims.clone(), l).into()])
    });
    def!(t, "bwlookup" | "applylut", 2, 2, |it, a, n| {
        let (x, l) = (num(&a[0])?, num(&a[1])?);
        la::need_2d(x)?;
        let k: isize = match l.re.len() { 16 => 2, 512 => 3, _ => return err("The lookup table must have 16 or 512 elements.") };
        let (r, c) = (x.rows() as isize, x.cols() as isize);
        let on = |i: isize, j: isize| i >= 0 && j >= 0 && i < r && j < c && x.re[(i + j * r) as usize] != 0.0;
        let mut o = Vec::with_capacity(x.re.len());
        for j in 0..c {
            for i in 0..r {
                let mut ix = 0;
                for q in 0..k {
                    for p in 0..k {
                        ix |= (on(i + p - (k - 1) / 2, j + q - (k - 1) / 2) as usize) << (p + q * k);
                    }
                }
                o.push(l.re[ix]);
            }
        }
        one(Tensor::with_class(x.dims.clone(), o, l.class))
    });
    // resize_(A, [rows cols], [scale scale], method, antialias)
    def!(t, "resize_", 5, 5, |it, a, n| {
        let (x, d, s) = (num(&a[0])?, num(&a[1])?.re.clone(), num(&a[2])?.re.clone());
        let m = a[3].str()?;
        let anti = a[4].is_true()?;
        if d.len() < 2 || s.len() < 2 || x.re.is_empty() || !d.iter().all(|v| *v >= 1.0) || !s.iter().all(|v| *v > 0.0 && v.is_finite()) {
            return err("The output size must be positive.");
        }
        let d = [d[0] as usize, d[1] as usize];
        check_size(&[d[0], d[1], x.dims[2..].iter().product()])?;
        let first = if s[0] <= s[1] { 0 } else { 1 };
        let r = resize_dim(x, first, d[first], s[first], &m, anti)?;
        one(resize_dim(&r, 1 - first, d[1 - first], s[1 - first], &m, anti)?.fit_class(if x.class == Class::Logical { Class::Double } else { x.class }))
    });
    // sample_(A, X, Y, method, fill): every plane at the given columns and rows
    def!(t, "sample_", 5, 5, |it, a, n| {
        let (x, u, v) = (num(&a[0])?, num(&a[1])?, num(&a[2])?);
        let (m, fill) = (a[3].str()?, a[4].scalar()?);
        if u.dims != v.dims {
            return err("X and Y must have the same size.");
        }
        let (r, c, k) = planes(x);
        let mut o = Vec::with_capacity(u.re.len() * k);
        for p in 0..k {
            let s = &x.re[p * r * c..(p + 1) * r * c];
            o.extend(u.re.iter().zip(&v.re).map(|(u, v)| if r * c == 0 { fill } else { sample(s, r, c, *u, *v, &m, fill) }));
        }
        let mut d = u.dims.clone();
        d.extend(&x.dims[2..]);
        one(Tensor::new(norm_dims(d), o).fit_class(x.class))
    });

    // --- statistics ---
    // dist_(X, Y, metric, p)
    def!(t, "dist_", 4, 4, |it, a, n| one(distances(num(&a[0])?, num(&a[1])?, &a[2].str()?.to_lowercase(), a[3].scalar()?)?));
    def!(t, "linkage_", 2, 2, |it, a, n| one(linkage(&num(&a[0])?.re, &a[1].str()?)?));

    // --- optimisation ---
    // [status, x, y, d, iterations] = simplex_(f, A, b, Aeq, beq, lb, ub, maxit)
    def!(t, "simplex_", 8, 8, |it, a, n| {
        let stop = it.interrupt.clone();
        let (lp, lo, hi, scale) = make_lp(&a, &stop)?;
        let r = lp.solve(&lo, &hi, None, a[7].scalar()?.clamp(0.0, 1e9) as usize);
        let y = r.y.iter().zip(&scale).map(|(y, s)| -y * s).collect();
        Ok(vec![r.status.into(), Tensor::col(r.x[..lp.n].to_vec()).into(), Tensor::col(y).into(), Tensor::col(r.d).into(), (r.iters as f64).into()])
    });
    // [status, x, f, bound, nodes] = milp_(f, A, b, Aeq, beq, lb, ub, intcon, gap, nodes, seconds)
    def!(t, "milp_", 11, 11, |it, a, n| {
        let stop = it.interrupt.clone();
        let (lp, lo, hi, _) = make_lp(&a, &stop)?;
        let mut ints = vec![];
        for v in &num(&a[7])?.re {
            if !(*v >= 1.0 && *v <= lp.n as f64 && v.fract() == 0.0) {
                return err("INTCON must hold indices of variables.");
            }
            ints.push(*v as usize - 1);
        }
        let (mut lo, mut hi) = (lo, hi);
        ints.iter().for_each(|j| { lo[*j] = (lo[*j] - 1e-9).ceil(); hi[*j] = (hi[*j] + 1e-9).floor(); });
        if lo.iter().zip(&hi).any(|(l, h)| l > h) {
            return Ok(vec![(-2.0).into(), Value::empty(), Value::empty(), 0.0.into(), 0.0.into()]);
        }
        let (s, x, f, low, k) = milp(&lp, lo, hi, &ints, a[8].scalar()?, a[9].scalar()?.min(1e15) as usize, a[10].scalar()?);
        Ok(vec![s.into(), if x.is_empty() { Value::empty() } else { Tensor::col(x).into() }, f.into(), low.into(), (k as f64).into()])
    });
    // [x, lambda, ok] = qp_(H, f, A, b, number of equalities at the end); ok = -1 when H is not positive definite
    def!(t, "qp_", 5, 5, |it, a, n| {
        let (h, f, m, b) = (num(&a[0])?, num(&a[1])?, num(&a[2])?, num(&a[3])?);
        let neq = a[4].index_size()?;
        let k = f.re.len();
        if la::need_square(h)? != k || m.re.len() != b.re.len() * k || neq > b.re.len() || h.re.iter().chain(&f.re).chain(&m.re).any(|x| !x.is_finite()) {
            return err("The sizes of the matrices do not match, or they are not finite.");
        }
        let m = Tensor::new(vec![b.re.len(), k], m.re.clone());
        Ok(match qp(h, &f.re, &m, &b.re, neq)? {
            Some((x, y, ok)) => vec![Tensor::col(x).into(), Tensor::col(y).into(), (ok as u8 as f64).into()],
            None => vec![Value::empty(), Value::empty(), (-1.0).into()],
        })
    });
}
