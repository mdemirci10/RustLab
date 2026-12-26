//! Blocks of the add-on libraries: control, signal processing, communications and flip-flops.
use super::engine::{Lehmer, Lin, Op, Rate};
use super::kernel::*;
use super::make::Args;
use crate::interp::Interp;
use crate::linalg as la;
use crate::value::*;
use std::rc::Rc;

/// Linear systems given as a model object or by the wishes for an analog filter.
pub(super) fn linear(a: &mut Args, rate: &mut Rate) -> R<Op> {
    let c = if a.b.kind == "LTISystem" {
        let g = a.value("sys")?;
        a.it.call("ltiparts_", vec![g], 1)
    } else {
        let t = |a: &Args, n: &str| Value::from(a.b.get(n));
        let v = vec![t(a, "method"), t(a, "filttype"), a.value("N")?, a.value("Rp")?, a.value("Rs")?, a.value("Wlo")?, a.value("Whi")?];
        a.it.call("analogparts_", v, 1)
    }
    .map_err(|e| super::engine::from(a.path, e))?;
    let Value::Cell(c) = &c[0] else { return a.fail("this is not a model.") };
    let m = |k: usize| -> R<Tensor> { Ok((**c.data[k].tensor()?).clone()) };
    let (g, ts) = ([m(0)?, m(1)?, m(2)?, m(3)?], m(4)?.re[0]);
    let n = g[0].rows();
    let x0 = if a.b.kind == "LTISystem" { a.maybe("IC")? } else { vec![0.0] };
    let [aa, b, c, d] = g;
    let l = Lin { a: aa, b, c, d, x0: a.fit(x0, n)? };
    if ts == 0.0 {
        return Ok(Op::Linear(l));
    }
    if ts > 0.0 {
        *rate = Rate::Every(ts, 0.0);
    }
    Ok(Op::DiscreteLinear(l))
}
/// The type of the input, as it is.
fn as_is(u: &[&Ty]) -> R<Ty> {
    if u[0].bus.is_some() { err("this block does not take a bus. Use a Bus Selector.") } else { Ok(u[0].clone()) }
}
fn stats(v: &mut Vec<f64>, how: &str) -> f64 {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = || if n > 1.0 { v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1.0) } else { 0.0 };
    match how {
        "Mean" | "MovingAverage" => mean,
        "Variance" | "MovingVariance" => var(),
        "StandardDeviation" | "MovingStandardDeviation" => var().sqrt(),
        "RMS" | "MovingRMS" => (v.iter().map(|x| x * x).sum::<f64>() / n).sqrt(),
        "Maximum" | "MovingMaximum" => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        "Minimum" | "MovingMinimum" => v.iter().copied().fold(f64::INFINITY, f64::min),
        _ => {
            v.sort_by(|a, b| a.total_cmp(b));
            let k = v.len() / 2;
            if v.len() % 2 == 1 { v[k] } else { (v[k - 1] + v[k]) / 2.0 }
        }
    }
}
/// Statistics over all samples so far. Each element keeps count, mean, sum of squared deviations, sum of squares and extreme.
fn running(how: String) -> Boxed {
    let next = {
        let top = how == "Maximum";
        move |d: &[f64], x: f64| -> [f64; 5] {
            let n = d[0] + 1.0;
            let m = d[1] + (x - d[1]) / n;
            [n, m, d[2] + (x - d[1]) * (x - m), d[3] + x * x, if n == 1.0 { x } else if top { d[4].max(x) } else { d[4].min(x) }]
        }
    };
    Box::new(Disc::new(each(None), |t, _| Ok(vec![0.0; 5 * t.len()]), move |_, u, d, o| (0..o.len()).for_each(|k| {
        let q = next(&d[5 * k..], u.at(0, k));
        let var = if q[0] > 1.0 { q[2] / (q[0] - 1.0) } else { 0.0 };
        o[k] = match how.as_str() {
            "Mean" => q[1],
            "Variance" => var,
            "StandardDeviation" => var.sqrt(),
            "RMS" => (q[3] / q[0]).sqrt(),
            _ => q[4],
        };
    }), move |_, u, d, o| (0..o.len()).for_each(|k| {
        let q = next(&d[5 * k..], u.at(0, k));
        d[5 * k..5 * k + 5].copy_from_slice(&q);
    })))
}
/// Keep the last samples for a picture at the end.
struct View {
    d: Vec<f64>,
    w: usize,
    ts: f64,
    /// The whole course rather than the last vector.
    long: bool,
    name: String,
    on: bool,
}
impl Kernel for View {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        let Some(t) = u[0] else { return Ok(None) };
        real(&[t])?;
        self.w = t.len();
        Ok(Some(Ty::one()))
    }
    fn init(&mut self, _: &mut [f64]) {
        self.d.clear();
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn sampled(&self) -> bool {
        self.long
    }
    fn output(&mut self, _: &mut Ctx, _: &In, _: &mut [f64], _: &mut [f64]) -> R<()> {
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        if !self.long {
            self.d = u.u(0).to_vec();
        } else if c.hit {
            self.ts = c.step();
            self.d.extend_from_slice(u.u(0));
        }
        Ok(())
    }
    fn finish(&mut self, it: &mut Interp) -> R<()> {
        let n = self.d.len() / self.w.max(1);
        if !self.on || n < 2 && self.long || self.d.is_empty() {
            return Ok(());
        }
        if self.long {
            let x: Vec<f64> = (0..self.w).flat_map(|j| (0..n).map(move |i| (i, j))).map(|(i, j)| self.d[i * self.w + j]).collect();
            it.call("spectrumview_", vec![Tensor::new(vec![n, self.w], x).into(), (1.0 / self.ts).into(), self.name.as_str().into()], 0)?;
        } else {
            it.call("arrayview_", vec![Tensor::col(self.d.clone()).into(), self.name.as_str().into()], 0)?;
        }
        Ok(())
    }
}
/// A time-varying Kalman filter for a system in discrete time.
pub(super) struct Kalman {
    pub a: Tensor,
    pub b: Tensor,
    pub c: Tensor,
    pub d: Tensor,
    /// Noise of the states and of the measurements, and what they share.
    pub q: Tensor,
    pub r: Tensor,
    pub n: Tensor,
    pub x0: Vec<f64>,
    pub p0: Tensor,
    x: Tensor,
    p: Tensor,
    pub current: bool,
}
impl Kalman {
    /// The innovation, and gains that correct the state now and for the next step.
    fn gains(&self, u: &In) -> R<(Tensor, Tensor, Tensor)> {
        let (uu, y) = (Tensor::col(u.u(0).to_vec()), Tensor::col(u.u(1).to_vec()));
        let e = minus(&minus(&y, &la::matmul(&self.c, &self.x)?), &la::matmul(&self.d, &uu)?);
        let pc = la::matmul(&self.p, &flip(&self.c))?;
        let s = plus(&la::matmul(&self.c, &pc)?, &self.r);
        // K = X / S, computed as (S' \ X')'.
        let over = |x: &Tensor| -> R<Tensor> { Ok(flip(&la::solve(&flip(&s), &flip(x))?)) };
        Ok((e, over(&pc)?, over(&plus(&la::matmul(&self.a, &pc)?, &self.n))?))
    }
}
fn flip(t: &Tensor) -> Tensor {
    crate::ops::transpose_t(t, false)
}
fn plus(a: &Tensor, b: &Tensor) -> Tensor {
    Tensor::new(a.dims.clone(), a.re.iter().zip(&b.re).map(|(a, b)| a + b).collect())
}
fn minus(a: &Tensor, b: &Tensor) -> Tensor {
    Tensor::new(a.dims.clone(), a.re.iter().zip(&b.re).map(|(a, b)| a - b).collect())
}
impl Kernel for Kalman {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        for (t, (n, w)) in u.iter().zip([("u", self.b.cols()), ("y", self.c.rows())]) {
            if t.is_some_and(|t| t.len() != w) {
                return err_id("Simulink:Engine:Dimensions", format!("the input {n} must have {w} elements."));
            }
        }
        Ok(Some(Ty::wide(self.a.rows())))
    }
    fn init(&mut self, _: &mut [f64]) {
        (self.x, self.p) = (Tensor::col(self.x0.clone()), self.p0.clone());
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn sampled(&self) -> bool {
        true
    }
    fn feeds(&self, _: usize) -> bool {
        self.current
    }
    fn output(&mut self, _: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        o.copy_from_slice(&self.x.re);
        if self.current {
            let (e, m, _) = self.gains(u)?;
            let x = la::matmul(&m, &e)?;
            o.iter_mut().zip(&x.re).for_each(|(o, v)| *o += v);
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], _: &[f64]) -> R<()> {
        if !c.hit {
            return Ok(());
        }
        let (e, _, l) = self.gains(u)?;
        let uu = Tensor::col(u.u(0).to_vec());
        self.x = plus(&plus(&la::matmul(&self.a, &self.x)?, &la::matmul(&self.b, &uu)?), &la::matmul(&l, &e)?);
        // P = A P A' + Q - L S L', with L S = A P C' + N.
        let apc = plus(&la::matmul(&la::matmul(&self.a, &self.p)?, &flip(&self.c))?, &self.n);
        let p = minus(&plus(&la::matmul(&la::matmul(&self.a, &self.p)?, &flip(&self.a))?, &self.q), &la::matmul(&apc, &flip(&l))?);
        let t = flip(&p);
        self.p = Tensor::new(p.dims.clone(), p.re.iter().zip(&t.re).map(|(a, b)| (a + b) / 2.0).collect());
        Ok(())
    }
}
/// A matrix setting with a given size; a scalar stands for that multiple of the unit matrix.
fn sized(a: &mut Args, name: &str, r: usize, c: usize) -> R<Tensor> {
    let t = a.tensor(name)?;
    if t.rows() == r && t.cols() == c && t.dims.len() == 2 {
        return Ok(t);
    }
    if t.re.len() == 1 && (r == c || t.re[0] == 0.0) {
        let mut m = Tensor::zeros(&[r, c]);
        (0..r.min(c)).for_each(|i| m.re[i + i * r] = t.re[0]);
        return Ok(m);
    }
    a.fail(&format!("{name} must be a {r}-by-{c} matrix."))
}
/// The filter that a block describes.
pub(super) fn kalman(a: &mut Args) -> R<Kalman> {
    let b = a.b;
    let (am, cm) = (a.tensor("A")?, a.tensor("C")?);
    let (n, ny) = (am.rows(), cm.rows());
    if am.cols() != n || cm.cols() != n {
        return a.fail("the sizes of A and C do not match.");
    }
    let bm = a.tensor("B")?;
    let nu = bm.cols();
    let (bm, d) = (sized(a, "B", n, nu)?, sized(a, "D", ny, nu)?);
    let g = if b.on("UseG") { a.tensor("G")? } else { eye(n) };
    if g.rows() != n {
        return a.fail("G needs a row for each state.");
    }
    let w = g.cols();
    let (q, r, nn) = (sized(a, "Q", w, w)?, sized(a, "R", ny, ny)?, sized(a, "N", w, ny)?);
    let q = la::matmul(&la::matmul(&g, &q)?, &flip(&g))?;
    let nn = la::matmul(&g, &nn)?;
    let x0 = a.vec("X0")?;
    let (x0, p0) = (a.fit(x0, n)?, sized(a, "P0", n, n)?);
    Ok(Kalman { x: Tensor::col(x0.clone()), p: p0.clone(), a: am, b: bm, c: cm, d, q, r, n: nn, x0, p0, current: b.on("UseCurrentEstimator") })
}
/// The add-on blocks other than linear systems; none if the kind is unknown.
pub(super) fn kernel(a: &mut Args) -> R<Option<Boxed>> {
    let b = a.b;
    let kind = b.kind.as_str();
    let flops = |rule: fn(&In, &[f64], usize) -> f64, q0: Vec<f64>, clock: Option<usize>| -> Boxed {
        // The state and the clock before.
        Box::new(Disc::new(
            |u| {
                let t = Ty::new(joint(u)?, Class::Logical);
                Ok(Ty::parts(vec![t.clone(), t]))
            },
            move |t, _| {
                let n = t.len() / 2;
                let mut d = spread(&q0, n)?.iter().map(|v| (*v != 0.0) as u8 as f64).collect::<Vec<_>>();
                d.push(f64::NAN);
                Ok(d)
            },
            move |_, u, d, o| {
                let n = o.len() / 2;
                (0..n).for_each(|k| {
                    o[k] = rule(u, d, k);
                    o[n + k] = 1.0 - o[k];
                });
            },
            move |_, u, d, o| {
                let n = d.len() - 1;
                d[..n].copy_from_slice(&o[..n]);
                d[n] = clock.map_or(0.0, |c| u.at(c, 0));
            },
        ).free(Held::Jumps).marks(move |u, push| if let Some(c) = clock { push(u.at(c, 0) - 0.5) }))
    };
    Ok(Some(match kind {
        "KalmanFilter" => Box::new(kalman(a)?),
        "Downsample" => {
            let (k, at_, ic) = (a.whole("N", 1.0, 1e6)?, a.whole("phase", 0.0, 1e6)?, a.vec("ic")?);
            if at_ >= k {
                return a.fail("the sample offset must be smaller than the factor.");
            }
            // Count, output and the sample waiting for the next output.
            Box::new(Disc::new(as_is, move |t, _| {
                let x = spread(&ic, t.len())?;
                Ok([vec![0.0], x.clone(), x].concat())
            }, move |_, u, d, o| {
                let n = o.len();
                match (d[0] == 0.0, at_) {
                    (true, 0) => o.copy_from_slice(u.u(0)),
                    (true, _) => o.copy_from_slice(&d[1 + n..]),
                    _ => o.copy_from_slice(&d[1..1 + n]),
                }
            }, move |_, u, d, o| {
                let n = o.len();
                d[1..1 + n].copy_from_slice(o);
                if d[0] == at_ as f64 {
                    d[1 + n..].copy_from_slice(u.u(0));
                }
                d[0] = (d[0] + 1.0) % k as f64;
            }).pace(k as f64))
        }
        "Upsample" => {
            let (k, at_) = (a.whole("N", 1.0, 1e6)?, a.whole("phase", 0.0, 1e6)?);
            if at_ >= k {
                return a.fail("the sample offset must be smaller than the factor.");
            }
            Box::new(Disc::new(as_is, |_, _| Ok(vec![0.0]), move |_, u, d, o| if d[0] == at_ as f64 { o.copy_from_slice(u.u(0)) } else { o.fill(0.0) }, move |_, _, d, _| d[0] = (d[0] + 1.0) % k as f64).pace(1.0 / k as f64))
        }
        "Buffer" => {
            let (n, over, ic) = (a.whole("N", 1.0, 1e6)?, a.whole("V", 0.0, 1e6)?, a.vec("ic")?);
            if over >= n {
                return a.fail("the overlap must be smaller than the buffer.");
            }
            let hop = n - over;
            // Count, the frame shown, and the samples, both element after element.
            Box::new(Disc::new(move |u| {
                let t = as_is(u)?;
                if t.matrix() { err("this block takes scalars or vectors.") } else { Ok(t.like(if t.numel() == 1 { vec![n] } else { vec![n, t.numel()] })) }
            }, move |t, _| {
                let x = spread(&ic, t.len())?;
                Ok([vec![0.0], x.clone(), x].concat())
            }, |_, _, d, o| {
                let m = o.len();
                o.copy_from_slice(if d[0] == 0.0 { &d[1 + m..] } else { &d[1..1 + m] });
            }, move |_, u, d, o| {
                let m = o.len();
                d[1..1 + m].copy_from_slice(o);
                for (c, v) in d[1 + m..].chunks_mut(n).zip(u.u(0)) {
                    c.rotate_left(1);
                    c[n - 1] = *v;
                }
                d[0] = (d[0] + 1.0) % hop as f64;
            }).feeds(false).pace(hop as f64))
        }
        "Unbuffer" => {
            let n = a.whole("N", 1.0, 1e6)?;
            Box::new(Disc::new(move |u| {
                let t = as_is(u)?;
                if t.rows() != n { err(format!("the input must have {n} rows.")) } else { Ok(t.like(vec![t.numel() / n])) }
            }, |_, _| Ok(vec![0.0]), move |_, u, d, o| (0..o.len()).for_each(|k| o[k] = u.u(0)[k * n + d[0] as usize]), move |_, _, d, _| d[0] = (d[0] + 1.0) % n as f64).pace(1.0 / n as f64))
        }
        "FIRDecimation" | "FIRInterpolation" => {
            let (up, k, h) = (kind == "FIRInterpolation", a.whole(if kind == "FIRInterpolation" { "L" } else { "D" }, 1.0, 1e6)?, a.vec("h")?);
            let (g, m) = (h.clone(), h.len());
            // Count, the last output, and the past samples of each element, newest first.
            Box::new(Disc::new(|u| Ok(Ty { class: Class::Double, fix: None, ..as_is(u)? }), move |t, _| Ok(vec![0.0; 1 + t.len() * (1 + m)]), move |_, u, d, o| {
                let n = o.len();
                for (j, o) in o.iter_mut().enumerate() {
                    let past = &d[1 + n + j * m..];
                    let x = if up && d[0] != 0.0 { 0.0 } else { u.u(0)[j] };
                    *o = if up || d[0] == 0.0 { g[0] * x + g[1..].iter().zip(past).map(|(h, x)| h * x).sum::<f64>() } else { d[1 + j] };
                }
            }, move |_, u, d, o| {
                let n = o.len();
                d[1..1 + n].copy_from_slice(o);
                for j in 0..n {
                    let x = if up && d[0] != 0.0 { 0.0 } else { u.u(0)[j] };
                    let past = &mut d[1 + n + j * m..1 + n + (j + 1) * m];
                    past.rotate_right(1);
                    past[0] = x;
                }
                d[0] = (d[0] + 1.0) % k as f64;
            }).pace(if up { 1.0 / k as f64 } else { k as f64 }))
        }
        "BiquadFilter" => {
            let (s, g) = (a.tensor("SOSMatrix")?, a.vec("ScaleValues")?);
            let m = s.rows();
            if s.cols() != 6 || g.len() > m + 1 || (0..m).any(|i| s.at(i, 3) == 0.0) {
                return a.fail("the SOS matrix needs six columns with nonzero a0, and at most one scale value more than sections.");
            }
            let c: Vec<[f64; 5]> = (0..m).map(|i| [0, 1, 2, 4, 5].map(|j| s.at(i, j) / s.at(i, 3))).collect();
            let gain = move |i: usize| if g.len() == 1 { if i == 0 { g[0] } else { 1.0 } } else { g.get(i).copied().unwrap_or(1.0) };
            // One pass through all sections with the states of element `j`, which it renews.
            let run = Rc::new(move |x: f64, z: &mut [f64]| -> f64 {
                let mut v = x;
                for (i, c) in c.iter().enumerate() {
                    v *= gain(i);
                    let y = c[0] * v + z[2 * i];
                    z[2 * i] = c[1] * v - c[3] * y + z[2 * i + 1];
                    z[2 * i + 1] = c[2] * v - c[4] * y;
                    v = y;
                }
                v * gain(m)
            });
            let r = run.clone();
            Box::new(Disc::new(|u| Ok(Ty { class: Class::Double, fix: None, ..as_is(u)? }), move |t, _| Ok(vec![0.0; 2 * m * t.len()]), move |_, u, d, o| (0..o.len()).for_each(|j| o[j] = run(u.u(0)[j], &mut d[2 * m * j..2 * m * (j + 1)].to_vec())), move |_, u, d, o| (0..o.len()).for_each(|j| {
                r(u.u(0)[j], &mut d[2 * m * j..2 * m * (j + 1)]);
            })))
        }
        "LMSFilter" => {
            let (n, mu, leak, w0, algo) = (a.whole("L", 1.0, 1e5)?, a.num("mu")?, a.num("leakage")?, a.vec("ic")?, b.get("Algo").to_string());
            // The weights, then the samples before this one, newest first.
            Box::new(Disc::new(move |u| {
                real(u)?;
                if u.iter().any(|t| t.len() != 1) { err("this block takes scalars.") } else { Ok(Ty::parts(vec![Ty::one(), Ty::one(), Ty::wide(n)])) }
            }, move |_, _| Ok([spread(&w0, n)?, vec![0.0; n]].concat()), move |_, u, d, o| {
                let x = std::iter::once(&u.u(0)[0]).chain(&d[n..]);
                o[0] = d[..n].iter().zip(x).map(|(w, x)| w * x).sum();
                o[1] = u.at(1, 0) - o[0];
                o[2..].copy_from_slice(&d[..n]);
            }, move |_, u, d, o| {
                d[n..].rotate_right(1);
                d[n] = u.at(0, 0);
                let (w, x) = d.split_at_mut(n);
                let sign = |v: f64| if v == 0.0 { 0.0 } else { v.signum() };
                let power = x.iter().map(|x| x * x).sum::<f64>() + f64::EPSILON;
                for (w, x) in w.iter_mut().zip(x) {
                    *w = leak * *w + mu * match algo.as_str() {
                        "Normalized LMS" => o[1] * *x / power,
                        "Sign-Error LMS" => sign(o[1]) * *x,
                        "Sign-Data LMS" => o[1] * sign(*x),
                        "Sign-Sign LMS" => sign(o[1]) * sign(*x),
                        _ => o[1] * *x,
                    };
                }
            }))
        }
        "Mean" | "Variance" | "StandardDeviation" | "RMS" | "Maximum" | "Minimum" if b.on("run") => running(kind.into()),
        "Mean" | "Variance" | "StandardDeviation" | "RMS" | "Maximum" | "Minimum" | "Median" => {
            let how = kind.to_string();
            // Over the columns of a matrix.
            Box::new(Fun::new(|u| {
                real(u)?;
                let t = as_is(u)?;
                Ok(Ty { class: if t.class.is_float() { t.class } else { Class::Double }, fix: None, ..t.like(vec![t.numel() / t.rows()]) })
            }, move |_, u, o| {
                let r = u.ty(0).rows();
                o.iter_mut().zip(u.u(0).chunks(r)).for_each(|(o, c)| *o = stats(&mut c.to_vec(), &how));
            }))
        }
        k if k.starts_with("Moving") || k == "MedianFilter" => {
            let (n, how) = (a.whole("WindowLength", 1.0, 1e5)?, kind.to_string());
            // Extremes look only at samples that there have been.
            let blank = if matches!(kind, "MovingMaximum" | "MovingMinimum") { f64::NAN } else { 0.0 };
            Box::new(Disc::new(|u| Ok(Ty { class: Class::Double, ..each(None)(u)? }), move |t, _| Ok(vec![blank; n * t.len()]), move |_, u, d, o| (0..o.len()).for_each(|k| {
                let mut v: Vec<f64> = std::iter::once(u.at(0, k)).chain(d[k * n..(k + 1) * n - 1].iter().copied()).filter(|v| blank == 0.0 || !v.is_nan()).collect();
                o[k] = stats(&mut v, &how);
            }), move |_, u, d, _| d.chunks_mut(n).enumerate().for_each(|(k, c)| {
                c.rotate_right(1);
                c[0] = u.at(0, k);
            })))
        }
        "ZeroCrossing" => Box::new(Disc::new(|u| {
            real(u)?;
            Ok(Ty::new(joint(u)?, Class::UInt32))
        }, |t, _| Ok(vec![0.0; 2 * t.len()]), |_, u, d, o| (0..o.len()).for_each(|k| o[k] = d[2 * k] + (d[2 * k + 1] * u.at(0, k) < 0.0) as u8 as f64), |_, u, d, o| (0..o.len()).for_each(|k| {
            d[2 * k] = o[k];
            if u.at(0, k) != 0.0 {
                d[2 * k + 1] = u.at(0, k);
            }
        }))),
        "DiscreteImpulse" => {
            let n = a.whole("delay", 0.0, 1e15)?;
            Box::new(Disc::new(|_| Ok(Ty::one()), |_, _| Ok(vec![0.0]), move |_, _, d, o| o[0] = (d[0] == n as f64) as u8 as f64, |_, _, d, _| d[0] += 1.0))
        }
        "BernoulliBinaryGenerator" | "RandomIntegerGenerator" => {
            let binary = kind == "BernoulliBinaryGenerator";
            let (p, seed) = (if binary { a.vec("P")? } else { a.vec("M")? }, a.vec("seed")?);
            let n = p.len().max(seed.len());
            Box::new(Disc::new(move |_| Ok(Ty::wide(n)), move |t, _| Ok((0..t.len()).map(|k| if seed.len() == 1 { seed[0] + k as f64 } else { at(&seed, k) }).collect()), move |_, _, d, o| (0..o.len()).for_each(|k| {
                let x = Lehmer(d[k]).next();
                o[k] = if binary { (x >= at(&p, k)) as u8 as f64 } else { (x * at(&p, k)).floor() };
            }), |_, _, d, _| d.iter_mut().for_each(|s| {
                let mut r = Lehmer(*s);
                r.next();
                *s = r.0;
            })))
        }
        "AWGNChannel" => {
            let (mode, seed) = (b.get("noiseMode").to_string(), a.num("seed")?);
            let var = match mode.as_str() {
                "Variance from mask" => a.num("variance")?,
                m => {
                    let db = 10f64.powf(a.num(if m.contains("Eb/No") { "EbNodB" } else if m.contains("Es/No") { "EsNodB" } else { "SNRdB" })? / 10.0);
                    let per = if m.contains("Eb/No") { a.num("bitsPerSym")? } else { 1.0 };
                    // Es/No counts all samples of a symbol.
                    let k = if m.contains("SNR") { 1.0 } else { a.num("SamplesPerSymbol")? };
                    a.num("Ps")? * k / (db * per)
                }
            };
            let draw = move |s: f64, n: usize| {
                let mut r = Lehmer(s);
                ((0..n).map(|_| r.normal()).collect::<Vec<_>>(), r.0)
            };
            Box::new(Disc::new(|u| Ok(Ty { class: Class::Double, fix: None, ..as_is(u)? }), move |_, _| Ok(vec![seed]), move |_, u, d, o| {
                let s = (if u.ty(0).complex { var / 2.0 } else { var }).sqrt();
                let r = draw(d[0], o.len()).0;
                (0..o.len()).for_each(|k| o[k] = u.u(0)[k] + s * r[k]);
            }, move |_, _, d, o| d[0] = draw(d[0], o.len()).1))
        }
        "ErrorRateCalculation" => {
            let n = a.whole("N", 0.0, 1e6)?;
            // Errors, comparisons, samples skipped, then what was sent and has not come back.
            Box::new(Disc::new(move |u| if u[0].len() != 1 || u[1].len() != 1 { err("this block takes scalars.") } else { Ok(Ty::wide(3)) }, move |_, _| Ok(vec![0.0; 3 + n]), move |_, u, d, o| {
                let sent = if n == 0 { u.at(0, 0) } else { d[3] };
                let on = d[2] >= n as f64;
                (o[1], o[2]) = (d[0] + (on && sent != u.at(1, 0)) as u8 as f64, d[1] + on as u8 as f64);
                o[0] = if o[2] > 0.0 { o[1] / o[2] } else { 0.0 };
            }, move |_, u, d, o| {
                (d[0], d[1], d[2]) = (o[1], o[2], d[2] + 1.0);
                if n > 0 {
                    d[3..].rotate_left(1);
                    let k = d.len() - 1;
                    d[k] = u.at(0, 0);
                }
            }))
        }
        "SpectrumAnalyzer" | "ArrayPlot" => Box::new(View { d: vec![], w: 1, ts: 1.0, long: kind == "SpectrumAnalyzer", name: a.path.rsplit('/').next().unwrap_or("").into(), on: b.on("OpenAtSimulationStart") }),
        "DFlipFlop" => flops(|u, d, k| {
            let c = d.len() - 1;
            if u.at(2, 0) == 0.0 { 0.0 } else if d[c] <= 0.0 && u.at(1, 0) > 0.0 { (u.at(0, k) != 0.0) as u8 as f64 } else { d[k] }
        }, a.vec("ic")?, Some(1)),
        "DLatch" => flops(|u, d, k| if u.at(1, 0) != 0.0 { (u.at(0, k) != 0.0) as u8 as f64 } else { d[k] }, a.vec("ic")?, None),
        "SRFlipFlop" => flops(|u, d, k| match (u.at(0, k) != 0.0, u.at(1, k) != 0.0) {
            (true, false) => 1.0,
            (false, false) => d[k],
            _ => 0.0,
        }, a.vec("ic")?, None),
        "JKFlipFlop" => flops(|u, d, k| {
            let c = d.len() - 1;
            if !(d[c] > 0.0 && u.at(1, 0) <= 0.0) {
                return d[k];
            }
            match (u.at(0, k) != 0.0, u.at(2, k) != 0.0) {
                (true, true) => 1.0 - d[k],
                (true, false) => 1.0,
                (false, true) => 0.0,
                _ => d[k],
            }
        }, a.vec("ic")?, Some(1)),
        _ => return formula(a),
    }))
}
fn eye(n: usize) -> Tensor {
    let mut t = Tensor::zeros(&[n, n]);
    (0..n).for_each(|i| t.re[i + i * n] = 1.0);
    t
}
/// Blocks that one expression of the language describes.
fn formula(a: &mut Args) -> R<Option<Boxed>> {
    let b = a.b;
    let (mut outs, mut extra) = (1, vec![]);
    let bits = |s: &str| b.get(s) == "Bit";
    let f: String = match b.kind.as_str() {
        "FFT" | "IFFT" => {
            let f = b.kind.to_lowercase();
            if b.on("InheritFFTLength") {
                format!("@(u) complex({f}(u))")
            } else {
                extra.push(a.value("FFTLength")?);
                format!("@(u,n) complex({f}(u,n))")
            }
        }
        "MagnitudeFFT" => {
            let p = if a.is("mag_or_magsq", "Magnitude") { "" } else { ".^2" };
            if b.on("fftLenInherit") {
                format!("@(u) abs(fft(u)){p}")
            } else {
                extra.push(a.value("fftlen")?);
                format!("@(u,n) abs(fft(u,n)){p}")
            }
        }
        "DCT" => "@(u) dct(u)".into(),
        "IDCT" => "@(u) idct(u)".into(),
        "Convolution" => "@(u,v) conv(u,v)".into(),
        "Autocorrelation" => {
            extra.push(a.value("maxLag")?);
            "@(u,n) acorr_(u,n)".into()
        }
        "WindowFunction" => {
            extra = vec![b.get("wintype").into(), a.value("beta")?, a.value("Rs")?];
            "@(u,k,b,r) window_(u,k,b,r)".into()
        }
        "dBConversion" => match (a.is("fcn", "dBm"), a.is("dB", "Amplitude")) {
            (m, true) => {
                extra.push(a.value("R")?);
                format!("@(u,r) 10*log10(abs(u).^2/r){}", if m { "+30" } else { "" })
            }
            (m, _) => format!("@(u) 10*log10(u){}", if m { "+30" } else { "" }),
        },
        "dBGain" => {
            extra.push(a.value("gain")?);
            if a.is("sigtype", "Power (10*log10)") { "@(u,g) u.*10.^(g/10)" } else { "@(u,g) u.*10.^(g/20)" }.into()
        }
        "Normalization" => {
            extra.push(a.value("bias")?);
            if b.get("norm").starts_with("Squared") { "@(u,b) u./(sum(abs(u).^2)+b)" } else { "@(u,b) u./(sqrt(sum(abs(u).^2))+b)" }.into()
        }
        "Unwrap" => "@(u) unwrap(u)".into(),
        "CumulativeSum" => "@(u) cumsum(u)".into(),
        "CumulativeProduct" => "@(u) cumprod(u)".into(),
        "Flip" => format!("@(u) flip(u,{})", if a.is("dim", "Rows") { 2 } else { 1 }),
        "Pad" => {
            extra = vec![a.value("numOutRows")?, a.value("padVal")?];
            "@(u,n,v) [u(1:min(end,n),:);v*ones(max(n-size(u,1),0),size(u,2))]".into()
        }
        "Histogram" => {
            extra = vec![a.value("umin")?, a.value("umax")?, a.value("nbins")?];
            if b.on("norm") { "@(u,a,b,n) blockhist_(u,a,b,n)/numel(u)" } else { "@(u,a,b,n) blockhist_(u,a,b,n)" }.into()
        }
        "Sort" => {
            outs = if a.is("sortmode", "Value and index") { 2 } else { 1 };
            format!("@(u) sort(u,'{}')", if a.is("ordmode", "Descending") { "descend" } else { "ascend" })
        }
        "CrossProduct" => "@(u,v) cross(u,v)".into(),
        "CreateDiagonalMatrix" => "@(u) diag(u)".into(),
        "ExtractDiagonal" => "@(u) diag(u)".into(),
        "Determinant" => "@(u) det(u)".into(),
        "Pseudoinverse" => "@(u) pinv(u)".into(),
        "MPSKModulator" | "MPSKDemodulator" => {
            extra = vec![a.value("M")?, a.value("Ph")?];
            let o = if a.is("Dec", "Binary") { "bin" } else { "gray" };
            if b.kind == "MPSKModulator" { format!("@(u,m,p) pskmod(u,m,p,'{o}','InputType','{}')", if bits("InType") { "bit" } else { "integer" }) } else { format!("@(u,m,p) pskdemod(u,m,p,'{o}','OutputType','{}')", if bits("OutType") { "bit" } else { "integer" }) }
        }
        "RectangularQAMModulator" | "RectangularQAMDemodulator" => {
            extra = vec![a.value("M")?, a.value("MinDist")?, a.value("Ph")?];
            let o = if a.is("Dec", "Binary") { "bin" } else { "gray" };
            if b.kind == "RectangularQAMModulator" { format!("@(u,m,d,p) qammod(u,m,'{o}','InputType','{}')*d/2*exp(1i*p)", if bits("InType") { "bit" } else { "integer" }) } else { format!("@(u,m,d,p) qamdemod(u*2/d*exp(-1i*p),m,'{o}','OutputType','{}')", if bits("OutType") { "bit" } else { "integer" }) }
        }
        "IntegerToBit" => {
            extra.push(a.value("nbits")?);
            "@(u,n) int2bit(u,n)".into()
        }
        "BitToInteger" => {
            extra.push(a.value("nbits")?);
            "@(u,n) bit2int(u,n)".into()
        }
        _ => return super::vision::kernel(a),
    };
    let mut c = Calls::formula(a.it, &f, extra).map_err(|e| super::engine::from(a.path, e))?;
    c.outs = outs;
    Ok(Some(Box::new(c)))
}
