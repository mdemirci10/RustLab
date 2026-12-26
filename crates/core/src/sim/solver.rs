//! Methods that carry continuous states from one step to the next.
use super::engine::Sim;
use crate::interp::Interp;
use crate::linalg as la;
use crate::value::*;

/// Fixed-step and variable-step methods, in the order dialogs list them.
pub const FIXED: [&str; 8] = ["ode1", "ode2", "ode3", "ode4", "ode5", "ode8", "ode14x", "FixedStepDiscrete"];
/// Methods that look back over several steps grow their steps slowly.
pub fn growth(solver: &str) -> f64 {
    if matches!(solver, "ode113" | "ode15s" | "ode23t") { 2.0 } else { 5.0 }
}
/// Earlier points of the solution since its last jump, for methods that use them.
#[derive(Default)]
pub struct Past {
    /// Time, states and slopes, oldest first.
    p: Vec<(f64, Vec<f64>, Vec<f64>)>,
    order: usize,
    want: usize,
    jac: Option<Tensor>,
    pub rtol: f64,
    pub atol: f64,
    pub most: usize,
    pub depth: usize,
}
impl Past {
    pub fn clear(&mut self) {
        self.p.clear();
        (self.order, self.want, self.jac) = (0, 0, None);
    }
    /// The step from this point was accepted.
    pub fn accept(&mut self, t: f64, x: &[f64], k: &[f64]) {
        if self.p.len() == 14 {
            self.p.remove(0);
        }
        self.p.push((t, x.to_vec(), k.to_vec()));
        self.order = self.want;
    }
    fn size(&self, e: &[f64], a: &[f64], b: &[f64]) -> f64 {
        e.iter().zip(a).zip(b).map(|((e, a), b)| e.abs() / (self.atol + self.rtol * a.abs().max(b.abs()))).fold(0.0, f64::max)
    }
    /// The order whose error allows the longest step; keeping the present one is worth something.
    fn choose(&mut self, now: usize, c: Vec<(usize, f64)>) {
        let reach = |(k, e): &(usize, f64)| e.max(1e-12).powf(-1.0 / (*k as f64 + 1.0)) * if *k == now { 1.1 } else { 1.0 };
        self.want = c.iter().filter(|x| !x.1.is_nan()).max_by(|a, b| reach(a).total_cmp(&reach(b))).map_or(now, |x| x.0);
    }
}
pub type Trial = (Vec<f64>, Vec<f64>, f64);

pub fn combine(x: &[f64], h: f64, a: &[f64], k: &[Vec<f64>]) -> Vec<f64> {
    (0..x.len()).map(|i| x[i] + h * a.iter().zip(k).map(|(a, k)| a * k[i]).sum::<f64>()).collect()
}
/// Integrals over 0..1 of the polynomials that are one at a node and zero at the others.
fn weights(s: &[f64]) -> Vec<f64> {
    // Gauss-Legendre with 8 points is exact here.
    const X: [f64; 4] = [0.183_434_642_495_649_8, 0.525_532_409_916_329, 0.796_666_477_413_626_7, 0.960_289_856_497_536_3];
    const W: [f64; 4] = [0.362_683_783_378_362, 0.313_706_645_877_887_3, 0.222_381_034_453_374_48, 0.101_228_536_290_376_26];
    (0..s.len()).map(|j| {
        let l = |x: f64| s.iter().enumerate().filter(|(m, _)| *m != j).map(|(_, v)| (x - v) / (s[j] - v)).product::<f64>();
        X.iter().zip(W).map(|(x, w)| w / 2.0 * (l(0.5 + x / 2.0) + l(0.5 - x / 2.0))).sum()
    }).collect()
}
/// Weights with which values at the nodes give the value at `x`.
fn lagrange(s: &[f64], x: f64) -> Vec<f64> {
    (0..s.len()).map(|j| s.iter().enumerate().filter(|(m, _)| *m != j).map(|(_, v)| (x - v) / (s[j] - v)).product()).collect()
}
type Table = (&'static [(f64, &'static [f64])], &'static [f64]);
pub(super) const DORMAND: [(f64, &[f64]); 5] = [
    (0.2, &[0.2]),
    (0.3, &[3.0 / 40.0, 9.0 / 40.0]),
    (0.8, &[44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0]),
    (8.0 / 9.0, &[19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0]),
    (1.0, &[9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0]),
];
pub(super) const DORMAND_B: [f64; 6] = [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0];

impl Sim {
    pub(super) fn fixed_step(&mut self, it: &mut Interp, solver: &str, t: f64, h: f64, x: &mut Vec<f64>, k1: Vec<f64>) -> R<()> {
        match solver {
            "ode8" => *x = self.midpoint(it, t, h, x, &k1)?,
            "ode14x" => *x = self.implicit_euler(it, t, h, x)?,
            _ => {
                let (a, b): Table = match solver {
                    "ode1" => (&[], &[1.0]),
                    "ode2" => (&[(1.0, &[1.0])], &[0.5, 0.5]),
                    "ode3" => (&[(0.5, &[0.5]), (0.75, &[0.0, 0.75])], &[2.0 / 9.0, 1.0 / 3.0, 4.0 / 9.0]),
                    "ode5" => (&DORMAND, &DORMAND_B),
                    _ => (&[(0.5, &[0.5]), (0.5, &[0.0, 0.5]), (1.0, &[0.0, 0.0, 1.0])], &[1.0 / 6.0, 1.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0]),
                };
                let mut k = vec![k1];
                for (c, a) in a {
                    let mut v = combine(x, h, a, &k);
                    k.push(self.derivative(it, t + c * h, &mut v, false)?);
                }
                *x = combine(x, h, b, &k);
            }
        }
        if x.iter().any(|v| !v.is_finite()) {
            return err_id("Simulink:Engine:DerivNotFinite", format!("A state is no longer finite at time {}. Try a smaller fixed step.", crate::format::g(t + h, 6)));
        }
        Ok(())
    }
    /// Midpoint rule with 2, 4, 6 and 8 parts, extrapolated to order 8.
    fn midpoint(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Vec<f64>> {
        let mut rows: Vec<Vec<f64>> = vec![];
        for j in 1..=4usize {
            let n = 2 * j;
            let q = h / n as f64;
            let (mut a, mut b) = (x.to_vec(), combine(x, q, &[1.0], &[k1.to_vec()]));
            for m in 1..n {
                let f = self.derivative(it, t + m as f64 * q, &mut b.clone(), false)?;
                let c = combine(&a, 2.0 * q, &[1.0], &[f]);
                (a, b) = (b, c);
            }
            rows.push(b);
            // Errors come in even powers, so each column gains two orders.
            for i in (0..j - 1).rev() {
                let r = (n as f64 / (2.0 * (i + 1) as f64)).powi(2);
                rows[i] = rows[i + 1].iter().zip(&rows[i]).map(|(p, q)| p + (p - q) / (r - 1.0)).collect();
            }
        }
        Ok(rows.swap_remove(0))
    }
    /// Euler's implicit method with one linear solution per part, extrapolated.
    fn implicit_euler(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64]) -> R<Vec<f64>> {
        let n = x.len();
        let j = self.jacobian(it, t, x)?;
        let mut rows: Vec<Vec<f64>> = vec![];
        for m in 1..=self.past.depth.clamp(1, 4) {
            let q = h / m as f64;
            let w = inverse(&j, 1.0 / q, n)?;
            let mut y = x.to_vec();
            for i in 0..m {
                let f = self.derivative(it, t + (i + 1) as f64 * q, &mut y.clone(), false)?;
                times(&w, &f).iter().zip(&mut y).for_each(|(d, y)| *y += d);
            }
            rows.push(y);
            for i in (0..m - 1).rev() {
                let r = m as f64 / (i + 1) as f64;
                rows[i] = rows[i + 1].iter().zip(&rows[i]).map(|(p, q)| p + (p - q) / (r - 1.0)).collect();
            }
        }
        Ok(rows.swap_remove(0))
    }
    /// One trial step: the new states, the error estimate, and the order of the error.
    pub(super) fn variable_step(&mut self, it: &mut Interp, solver: &str, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Trial> {
        match solver {
            "ode23s" => return self.rosenbrock(it, t, h, x, k1),
            // These need a few points before they can begin.
            "ode15s" if self.past.p.len() < 2 => return self.rosenbrock(it, t, h, x, k1),
            "ode15s" => return self.backward(it, t, h, x, k1),
            "ode23t" if !self.past.p.is_empty() => return self.trapezoid(it, t, h, x, k1),
            "ode23t" | "ode23tb" => return self.trapezoid_backward(it, t, h, x, k1),
            "ode113" if self.past.p.len() >= 3 => return self.adams(it, t, h, x, k1),
            _ => {}
        }
        let mut k = vec![k1.to_vec()];
        if solver == "ode23" {
            for (c, a) in [(0.5, &[0.5][..]), (0.75, &[0.0, 0.75])] {
                let mut v = combine(x, h, a, &k);
                k.push(self.derivative(it, t + c * h, &mut v, false)?);
            }
            let mut v = combine(x, h, &[2.0 / 9.0, 1.0 / 3.0, 4.0 / 9.0], &k);
            k.push(self.derivative(it, t + h, &mut v, false)?);
            let e = combine(&vec![0.0; x.len()], h, &[-5.0 / 72.0, 1.0 / 12.0, 1.0 / 9.0, -1.0 / 8.0], &k);
            return Ok((v, e, 3.0));
        }
        for (c, a) in DORMAND {
            let mut v = combine(x, h, a, &k);
            k.push(self.derivative(it, t + c * h, &mut v, false)?);
        }
        let mut v = combine(x, h, &DORMAND_B, &k);
        k.push(self.derivative(it, t + h, &mut v, false)?);
        let e = combine(&vec![0.0; x.len()], h, &[71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0], &k);
        Ok((v, e, 5.0))
    }
    /// Adams formulas on uneven steps: predict from past slopes, then correct once.
    fn adams(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Trial> {
        let have = self.past.p.len() + 1;
        let k = self.past.order.clamp(4, 12).min(have);
        // Slopes, newest first; the first place is for the predicted one.
        let mut f: Vec<Vec<f64>> = vec![vec![], k1.to_vec()];
        let mut s = vec![1.0, 0.0];
        for p in self.past.p.iter().rev().take(k) {
            s.push((p.0 - t) / h);
            f.push(p.2.clone());
        }
        let mut p = combine(x, h, &weights(&s[1..=k]), &f[1..]);
        f[0] = self.derivative(it, t + h, &mut p, false)?;
        let y = |n: usize| combine(x, h, &weights(&s[..n]), &f);
        let (low, new) = (y(k), y(k + 1));
        let diff = |a: &[f64], b: &[f64]| -> Vec<f64> { a.iter().zip(b).map(|(a, b)| a - b).collect() };
        let e = diff(&new, &low);
        let mut c = vec![(k, self.past.size(&e, x, &new))];
        if k > 4 {
            c.push((k - 1, self.past.size(&diff(&low, &y(k - 1)), x, &new)));
        }
        if k < 12 && have > k {
            c.push((k + 1, self.past.size(&diff(&y(k + 2), &new), x, &new)));
        }
        self.past.choose(k, c);
        Ok((new, e, k as f64 + 1.0))
    }
    fn jacobian(&mut self, it: &mut Interp, t: f64, x: &[f64]) -> R<Tensor> {
        let n = x.len();
        let base = self.derivative(it, t, &mut x.to_vec(), false)?;
        let mut j = Tensor::zeros(&[n, n]);
        for c in 0..n {
            let q = f64::EPSILON.sqrt() * x[c].abs().max(1e-3);
            let mut v = x.to_vec();
            v[c] += q;
            let g = self.derivative(it, t, &mut v, false)?;
            for r in 0..n {
                j.re[r + c * n] = (g[r] - base[r]) / q;
            }
        }
        Ok(j)
    }
    /// Solve c*y - f(t, y) = r. None when Newton's method does not settle.
    fn implicit(&mut self, it: &mut Interp, t: f64, c: f64, r: &[f64], guess: &[f64]) -> R<Option<Vec<f64>>> {
        // An old Jacobian often serves; one try with a new one if it does not.
        for fresh in [false, true] {
            if fresh || self.past.jac.is_none() {
                self.past.jac = Some(self.jacobian(it, t, guess)?);
            } else if self.past.jac.as_ref().unwrap().rows() != r.len() {
                continue;
            }
            let Ok(w) = inverse(self.past.jac.as_ref().unwrap(), c, r.len()) else { continue };
            let mut y = guess.to_vec();
            let mut last = f64::INFINITY;
            for _ in 0..8 {
                let f = self.derivative(it, t, &mut y.clone(), false)?;
                let g: Vec<f64> = (0..y.len()).map(|i| r[i] + f[i] - c * y[i]).collect();
                let d = times(&w, &g);
                y.iter_mut().zip(&d).for_each(|(y, d)| *y += d);
                let e = self.past.size(&d, &y, &y);
                if e <= 1e-3 || d.iter().zip(&y).all(|(d, y)| d.abs() <= 4.0 * f64::EPSILON * y.abs()) {
                    return Ok(Some(y));
                }
                if !(e < 0.9 * last) {
                    break;
                }
                last = e;
            }
        }
        Ok(None)
    }
    /// Backward differentiation on uneven steps, orders 1 to 5.
    fn backward(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Trial> {
        let n = x.len();
        let have = self.past.p.len();
        let k = self.past.order.max(2).min(have).min(self.past.most.clamp(1, 5));
        let (mut s, mut v) = (vec![1.0, 0.0], vec![x.to_vec()]);
        for p in self.past.p.iter().rev().take(k + 1) {
            s.push((p.0 - t) / h);
            v.push(p.1.clone());
        }
        let extrapolate = |j: usize| combine(&vec![0.0; n], 1.0, &lagrange(&s[1..j + 2], 1.0), &v);
        // The slope at the new point of the polynomial through all of them.
        let lead: f64 = (1..=k).map(|j| 1.0 / (s[0] - s[j])).sum();
        let mut r = vec![0.0; n];
        for j in 1..=k {
            let num: f64 = (1..=k).filter(|m| *m != j).map(|m| s[0] - s[m]).product();
            let den: f64 = (0..=k).filter(|m| *m != j).map(|m| s[j] - s[m]).product();
            r.iter_mut().zip(&v[j - 1]).for_each(|(r, v)| *r -= num / den * v / h);
        }
        let guess = extrapolate(k);
        let _ = k1;
        let Some(y) = self.implicit(it, t + h, lead / h, &r, &guess)? else { return Ok((guess, vec![f64::NAN; n], 2.0)) };
        let error = |j: usize| -> Vec<f64> {
            let c = 1.0 / (s[0] - s[j + 1]);
            y.iter().zip(extrapolate(j)).map(|(a, b)| c * (a - b)).collect()
        };
        let e = error(k);
        let mut c = vec![(k, self.past.size(&e, x, &y))];
        if k > 1 {
            c.push((k - 1, self.past.size(&error(k - 1), x, &y)));
        }
        if k < self.past.most.min(5) && have > k {
            c.push((k + 1, self.past.size(&error(k + 1), x, &y)));
        }
        self.past.choose(k, c);
        Ok((y, e, k as f64 + 1.0))
    }
    /// The trapezoidal rule. Its error follows from the bend of the slopes.
    fn trapezoid(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Trial> {
        let n = x.len();
        let r: Vec<f64> = (0..n).map(|i| 2.0 / h * x[i] + k1[i]).collect();
        let guess = combine(x, h, &[1.0], &[k1.to_vec()]);
        let Some(y) = self.implicit(it, t + h, 2.0 / h, &r, &guess)? else { return Ok((guess, vec![f64::NAN; n], 3.0)) };
        let p = self.past.p.last().unwrap();
        let q = t - p.0;
        let e = (0..n).map(|i| {
            let f = 2.0 / h * y[i] - r[i];
            h * h * h / 6.0 * ((f - k1[i]) / h - (k1[i] - p.2[i]) / q) / (h + q)
        }).collect();
        Ok((y, e, 3.0))
    }
    /// A trapezoidal part followed by a backward difference.
    fn trapezoid_backward(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], k1: &[f64]) -> R<Trial> {
        let n = x.len();
        let g = 2.0 - 2f64.sqrt();
        let d = g / 2.0;
        let c = 1.0 / (d * h);
        let fail = |x: &[f64]| Ok((x.to_vec(), vec![f64::NAN; n], 3.0));
        let r: Vec<f64> = (0..n).map(|i| c * x[i] + k1[i]).collect();
        let Some(z) = self.implicit(it, t + g * h, c, &r, &combine(x, g * h, &[1.0], &[k1.to_vec()]))? else { return fail(x) };
        let fz: Vec<f64> = (0..n).map(|i| c * z[i] - r[i]).collect();
        let (a, b) = (1.0 / (g * (2.0 - g)), (1.0 - g) * (1.0 - g) / (g * (2.0 - g)));
        let r: Vec<f64> = (0..n).map(|i| c * (a * z[i] - b * x[i])).collect();
        let Some(y) = self.implicit(it, t + h, c, &r, &combine(&z, (1.0 - g) * h, &[1.0], std::slice::from_ref(&fz)))? else { return fail(x) };
        let w = 2f64.sqrt() / 4.0;
        let e: Vec<f64> = (0..n).map(|i| {
            let fy = c * y[i] - r[i];
            h * ((4.0 * w - 1.0) / 3.0 * k1[i] - fz[i] / 3.0 + 2.0 * d / 3.0 * fy)
        }).collect();
        // Fast parts that have died out must not count.
        let m = inverse(self.past.jac.as_ref().unwrap(), c, n)?;
        Ok((y, times(&m, &e).iter().map(|v| v * c).collect(), 3.0))
    }
    /// The modified Rosenbrock pair of order 2 and 3, for stiff models.
    fn rosenbrock(&mut self, it: &mut Interp, t: f64, h: f64, x: &[f64], f0: &[f64]) -> R<Trial> {
        let n = x.len();
        let d = 1.0 / (2.0 + 2f64.sqrt());
        let e32 = 6.0 + 2f64.sqrt();
        // Slopes at the start are taken again so differences are consistent.
        let base = self.derivative(it, t, &mut x.to_vec(), false)?;
        let c = 1.0 / (h * d);
        let w = inverse(&self.jacobian(it, t, x)?, c, n)?;
        let q = (h * 1e-3).min(f64::EPSILON.sqrt() * t.abs().max(1.0));
        let g = self.derivative(it, t + q, &mut x.to_vec(), false)?;
        let ft: Vec<f64> = g.iter().zip(&base).map(|(a, b)| (a - b) / q).collect();
        let solve = |b: Vec<f64>| -> Vec<f64> { times(&w, &b).iter().map(|v| v * c).collect() };
        let k1 = solve((0..n).map(|i| f0[i] + h * d * ft[i]).collect());
        let f1 = self.derivative(it, t + h / 2.0, &mut combine(x, h, &[0.5], std::slice::from_ref(&k1)), false)?;
        let k2: Vec<f64> = solve((0..n).map(|i| f1[i] - k1[i]).collect()).iter().zip(&k1).map(|(a, b)| a + b).collect();
        let mut v = combine(x, h, &[1.0], std::slice::from_ref(&k2));
        let f2 = self.derivative(it, t + h, &mut v, false)?;
        let k3 = solve((0..n).map(|i| f2[i] - e32 * (k2[i] - f1[i]) - 2.0 * (k1[i] - f0[i]) + h * d * ft[i]).collect());
        let e = (0..n).map(|i| h / 6.0 * (k1[i] - 2.0 * k2[i] + k3[i])).collect();
        Ok((v, e, 3.0))
    }
}
/// The inverse of c*I - J.
fn inverse(j: &Tensor, c: f64, n: usize) -> R<Tensor> {
    let mut m = j.map(|v| -v);
    (0..n).for_each(|i| m.re[i * (n + 1)] += c);
    let mut id = Tensor::zeros(&[n, n]);
    (0..n).for_each(|i| id.re[i * (n + 1)] = 1.0);
    let r = la::solve(&m, &id);
    la::WARN.with(|w| w.borrow_mut().take());
    r
}
fn times(m: &Tensor, v: &[f64]) -> Vec<f64> {
    let n = v.len();
    let mut o = vec![0.0; n];
    for (j, x) in v.iter().enumerate() {
        o.iter_mut().zip(&m.re[j * n..]).for_each(|(o, m)| *o += m * x);
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formulas() {
        // Adams-Bashforth and Adams-Moulton of order 2 on even steps.
        let near = |a: Vec<f64>, b: &[f64]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-14), "{a:?}");
        near(weights(&[0.0, -1.0]), &[1.5, -0.5]);
        near(weights(&[1.0, 0.0]), &[0.5, 0.5]);
        near(weights(&[1.0, 0.0, -1.0]), &[5.0 / 12.0, 8.0 / 12.0, -1.0 / 12.0]);
        near(lagrange(&[0.0, -1.0], 1.0), &[2.0, -1.0]);
    }
}
