//! Loops that must be fast for the functions of lib/ident.m, signal2.m, learn.m, comm2.m and deep.m.
use super::*;

fn count(v: &Value, what: &str) -> R<usize> {
    let x = v.scalar()?;
    if x.fract() == 0.0 && (0.0..=1e9).contains(&x) { Ok(x as usize) } else { err(format!("{what} must be a nonnegative whole number.")) }
}
/// The recursion x+ = A x + B u, y = C x + D u; signals have a row for each time.
fn statespace(m: [&Tensor; 5], x0: &Tensor) -> R<(Vec<f64>, Vec<f64>)> {
    let [a, b, c, d, u] = m;
    let (n, k, p, len) = (a.rows(), d.cols(), d.rows(), u.rows());
    if a.re.len() != n * n || b.re.len() != n * k || c.re.len() != p * n || (u.cols() != k && k > 0) || x0.re.len() != n {
        return err("The sizes of the state-space matrices and signals do not agree.");
    }
    let (mut y, mut xs, mut x, mut z) = (vec![0.0; len * p], vec![0.0; len * n], x0.re.clone(), vec![0.0; n]);
    for t in 0..len {
        z.fill(0.0);
        for j in 0..n {
            let v = x[j];
            xs[t + j * len] = v;
            if v != 0.0 {
                (0..p).for_each(|i| y[t + i * len] += c.re[i + j * p] * v);
                (0..n).for_each(|i| z[i] += a.re[i + j * n] * v);
            }
        }
        for j in 0..k {
            let v = u.re[t + j * len];
            if v != 0.0 {
                (0..p).for_each(|i| y[t + i * len] += d.re[i + j * p] * v);
                (0..n).for_each(|i| z[i] += b.re[i + j * n] * v);
            }
        }
        std::mem::swap(&mut x, &mut z);
    }
    Ok((y, xs))
}

/// Running sums from which the cost of any segment follows: mean, rms, std or line.
struct Segments {
    s: Vec<[f64; 3]>,
    kind: usize,
}
impl Segments {
    fn new(x: &[f64], kind: usize) -> Self {
        let mut s = vec![[0.0; 3]];
        for (i, v) in x.iter().enumerate() {
            let p = s[i];
            s.push([p[0] + v, p[1] + v * v, p[2] + v * i as f64]);
        }
        Segments { s, kind }
    }
    fn cost(&self, i: usize, j: usize) -> f64 {
        let (a, b, n) = (self.s[i], self.s[j], (j - i) as f64);
        let (x, xx) = (b[0] - a[0], b[1] - a[1]);
        let v = (xx - x * x / n).max(0.0);
        match self.kind {
            1 => v,
            2 => n * (xx / n).max(f64::MIN_POSITIVE).ln(),
            3 => n * (v / n).max(f64::MIN_POSITIVE).ln(),
            _ => {
                let m = (i + j - 1) as f64 / 2.0;
                let (xt, tt) = (b[2] - a[2] - m * x, n * (n * n - 1.0) / 12.0);
                (v - xt * xt / tt).max(0.0)
            }
        }
    }
}
/// The best places for at most k changes, or with a price for every change.
fn changes(x: &[f64], kind: usize, k: usize, price: f64, m: usize, priced: bool) -> (Vec<usize>, f64) {
    let (n, g) = (x.len(), Segments::new(x, kind));
    let mut cuts = vec![];
    if n < 2 * m {
        return (cuts, if n == 0 { 0.0 } else { g.cost(0, n) });
    }
    if priced {
        let (mut f, mut from) = (vec![f64::INFINITY; n + 1], vec![0; n + 1]);
        f[0] = -price;
        for j in m..=n {
            for i in (0..=j - m).filter(|i| *i == 0 || *i >= m) {
                let c = f[i] + g.cost(i, j) + price;
                if c < f[j] {
                    (f[j], from[j]) = (c, i);
                }
            }
        }
        let mut j = from[n];
        while j > 0 {
            cuts.push(j);
            j = from[j];
        }
    } else {
        let mut f: Vec<f64> = (0..=n).map(|j| if j >= m { g.cost(0, j) } else { f64::INFINITY }).collect();
        let (mut froms, mut best) = (vec![], (0, f[n]));
        for q in 1..=k.min(n / m - 1) {
            let (mut h, mut from) = (vec![f64::INFINITY; n + 1], vec![0; n + 1]);
            for j in (q + 1) * m..=n {
                for i in q * m..=j - m {
                    let c = f[i] + g.cost(i, j);
                    if c < h[j] {
                        (h[j], from[j]) = (c, i);
                    }
                }
            }
            froms.push(from);
            f = h;
            if f[n] < best.1 - 1e-12 * best.1.abs() {
                best = (q, f[n]);
            }
        }
        let mut j = n;
        for q in (0..best.0).rev() {
            j = froms[q][j];
            cuts.push(j);
        }
    }
    cuts.reverse();
    let mut e = cuts.clone();
    e.insert(0, 0);
    e.push(n);
    let r = e.windows(2).map(|w| g.cost(w[0], w[1])).sum();
    (cuts, r)
}

/// Small generator (splitmix) for the choice of predictors; seeded from rand.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}
/// What a decision tree is grown from; k is the number of classes, 0 for a regression.
struct Grow<'a> {
    x: &'a Tensor,
    y: &'a [f64],
    w: &'a [f64],
    k: usize,
    leaf: usize,
    parent: usize,
    tries: usize,
    splits: usize,
    entropy: bool,
    merge: bool,
}
/// Sums over the observations of a node: class weights, or weight, sum and squares.
#[derive(Clone)]
struct Tally(Vec<f64>);
impl Grow<'_> {
    fn empty(&self) -> Tally {
        Tally(vec![0.0; if self.k > 0 { self.k } else { 3 }])
    }
    fn add(&self, t: &mut Tally, i: usize, s: f64) {
        let w = s * self.w[i];
        if self.k > 0 {
            t.0[self.y[i] as usize - 1] += w;
        } else {
            t.0[0] += w;
            t.0[1] += w * self.y[i];
            t.0[2] += w * self.y[i] * self.y[i];
        }
    }
    fn weight(&self, t: &Tally) -> f64 {
        if self.k > 0 { t.0.iter().sum() } else { t.0[0] }
    }
    /// Impurity times weight.
    fn impurity(&self, t: &Tally) -> f64 {
        let w = self.weight(t);
        if w <= 0.0 {
            0.0
        } else if self.k == 0 {
            (t.0[2] - t.0[1] * t.0[1] / w).max(0.0)
        } else if self.entropy {
            -t.0.iter().filter(|v| **v > 0.0).map(|v| v * (v / w).log2()).sum::<f64>()
        } else {
            w - t.0.iter().map(|v| v * v).sum::<f64>() / w
        }
    }
    fn risk(&self, t: &Tally) -> f64 {
        if self.k == 0 { self.impurity(t) } else { self.weight(t) - t.0.iter().cloned().fold(0.0, f64::max) }
    }
    fn split(&self, rows: &[usize], all: &Tally, dice: &mut Dice) -> Option<(usize, f64, f64)> {
        let (n, p) = (rows.len(), self.x.cols());
        let whole = self.impurity(all);
        if n < self.parent || n < 2 * self.leaf || whole <= 1e-12 * self.weight(all).max(f64::MIN_POSITIVE) {
            return None;
        }
        let mut vars: Vec<usize> = (0..p).collect();
        if self.tries < p {
            for i in 0..self.tries {
                let j = i + (dice.next() * (p - i) as f64) as usize;
                vars.swap(i, j.min(p - 1));
            }
            vars.truncate(self.tries);
        }
        let mut best: Option<(usize, f64, f64)> = None;
        let mut o = rows.to_vec();
        for v in vars {
            let c = &self.x.re[v * self.x.rows()..];
            o.sort_by(|a, b| c[*a].total_cmp(&c[*b]));
            let (mut l, mut r) = (self.empty(), all.clone());
            for q in 0..n - 1 {
                self.add(&mut l, o[q], 1.0);
                self.add(&mut r, o[q], -1.0);
                let (a, b) = (c[o[q]], c[o[q + 1]]);
                if a < b && q + 1 >= self.leaf && n - q > self.leaf {
                    let g = whole - self.impurity(&l) - self.impurity(&r);
                    if g > 1e-10 * whole && best.is_none_or(|x| g > x.2 * (1.0 + 1e-12)) {
                        let m = a + (b - a) / 2.0;
                        best = Some((v, if m > a { m } else { b }, g));
                    }
                }
            }
        }
        best
    }
    /// Rows [variable, cut, left, right, count, weight, risk, gain, values...], children by number from 1.
    fn grow(&self, seed: u64) -> Tensor {
        let (mut dice, mut queue, mut nodes) = (Dice(seed), std::collections::VecDeque::new(), Vec::<([f64; 8], Tally)>::new());
        let node = |rows: &[usize]| {
            let mut t = self.empty();
            rows.iter().for_each(|i| self.add(&mut t, *i, 1.0));
            ([0.0, 0.0, 0.0, 0.0, rows.len() as f64, self.weight(&t), self.risk(&t), 0.0], t)
        };
        let all: Vec<usize> = (0..self.x.rows()).filter(|i| self.w[*i] > 0.0).collect();
        nodes.push(node(&all));
        queue.push_back((0, all));
        let mut splits = 0;
        while let Some((q, rows)) = queue.pop_front() {
            if splits >= self.splits {
                break;
            }
            let Some((v, cut, gain)) = self.split(&rows, &nodes[q].1, &mut dice) else { continue };
            splits += 1;
            let (l, r): (Vec<usize>, Vec<usize>) = rows.iter().partition(|i| self.x.at(**i, v) < cut);
            let at = nodes.len();
            nodes[q].0[..4].copy_from_slice(&[v as f64 + 1.0, cut, at as f64 + 1.0, at as f64 + 2.0]);
            nodes[q].0[7] = gain;
            nodes.push(node(&l));
            nodes.push(node(&r));
            queue.push_back((at, l));
            queue.push_back((at + 1, r));
        }
        if self.merge {
            for q in (0..nodes.len()).rev() {
                let [v, _, l, r, ..] = nodes[q].0;
                if v > 0.0 {
                    let (l, r) = (l as usize - 1, r as usize - 1);
                    if nodes[l].0[0] == 0.0 && nodes[r].0[0] == 0.0 && nodes[l].0[6] + nodes[r].0[6] >= nodes[q].0[6] * (1.0 - 1e-12) {
                        nodes[q].0[..4].fill(0.0);
                        nodes[q].0[7] = 0.0;
                    }
                }
            }
        }
        // Keep what can be reached, parents first.
        let mut order = vec![0];
        let mut i = 0;
        while i < order.len() {
            let a = nodes[order[i]].0;
            if a[0] > 0.0 {
                nodes[order[i]].0[2] = order.len() as f64 + 1.0;
                nodes[order[i]].0[3] = order.len() as f64 + 2.0;
                order.extend([a[2] as usize - 1, a[3] as usize - 1]);
            }
            i += 1;
        }
        let (m, k) = (order.len(), self.k.max(1));
        let mut o = vec![0.0; m * (8 + k)];
        for (i, q) in order.iter().enumerate() {
            let (a, t) = &nodes[*q];
            (0..8).for_each(|j| o[i + j * m] = a[j]);
            let w = self.weight(t).max(f64::MIN_POSITIVE);
            (0..k).for_each(|j| o[i + (8 + j) * m] = if self.k > 0 { t.0[j] / w } else { t.0[1] / w });
        }
        Tensor::new(vec![m, 8 + k], o)
    }
}
/// min a'Qa/2 + p'a with y'a = 0 and 0 <= a <= c, Q = y y' K (Fan, Chen and Lin). Indices beyond the size of K wrap around.
fn smo(k: &Tensor, p: &[f64], y: &[f64], c: &[f64], tol: f64, most: usize) -> (Vec<f64>, f64, usize, bool) {
    let (n, m) = (p.len(), k.rows());
    let q = |i: usize, j: usize| y[i] * y[j] * k.re[i % m + (j % m) * m];
    let (mut a, mut g) = (vec![0.0; n], p.to_vec());
    let up = |a: &[f64], t: usize| if y[t] > 0.0 { a[t] < c[t] } else { a[t] > 0.0 };
    let low = |a: &[f64], t: usize| if y[t] > 0.0 { a[t] > 0.0 } else { a[t] < c[t] };
    let (mut it, mut done) = (0, false);
    let bounds = |a: &[f64], g: &[f64]| {
        let (mut hi, mut i, mut lo) = (f64::NEG_INFINITY, usize::MAX, f64::INFINITY);
        for t in 0..n {
            let v = -y[t] * g[t];
            if up(a, t) && v > hi {
                (hi, i) = (v, t);
            }
            if low(a, t) {
                lo = lo.min(v);
            }
        }
        (hi, i, lo)
    };
    while it < most {
        let (hi, i, lo) = bounds(&a, &g);
        if i == usize::MAX || hi - lo < tol {
            done = true;
            break;
        }
        let (mut best, mut j) = (f64::INFINITY, usize::MAX);
        for t in 0..n {
            let b = hi + y[t] * g[t];
            if low(&a, t) && b > 0.0 {
                let e = (q(i, i) + q(t, t) - 2.0 * y[i] * y[t] * q(i, t)).max(1e-12);
                if -b * b / e < best {
                    (best, j) = (-b * b / e, t);
                }
            }
        }
        if j == usize::MAX {
            done = true;
            break;
        }
        let e = (q(i, i) + q(j, j) - 2.0 * y[i] * y[j] * q(i, j)).max(1e-12);
        let mut d = (hi + y[j] * g[j]) / e;
        d = d.min(if y[i] > 0.0 { c[i] - a[i] } else { a[i] }).min(if y[j] > 0.0 { a[j] } else { c[j] - a[j] });
        let (di, dj) = (y[i] * d, -y[j] * d);
        let set = |v: f64, c: f64| if v < 1e-14 * c { 0.0 } else if v > c * (1.0 - 1e-14) { c } else { v };
        (a[i], a[j]) = (set(a[i] + di, c[i]), set(a[j] + dj, c[j]));
        (0..n).for_each(|t| g[t] += q(t, i) * di + q(t, j) * dj);
        it += 1;
    }
    let free: Vec<f64> = (0..n).filter(|t| a[*t] > 0.0 && a[*t] < c[*t]).map(|t| -y[t] * g[t]).collect();
    let (hi, _, lo) = bounds(&a, &g);
    let b = if free.is_empty() { if hi.is_finite() && lo.is_finite() { (hi + lo) / 2.0 } else if hi.is_finite() { hi } else { lo } } else { free.iter().sum::<f64>() / free.len() as f64 };
    (a, b, it, done)
}
/// Elastic net by coordinate descent for falling values of lambda; columns of x have mean square 1 or 0.
fn lasso(x: &Tensor, y: &[f64], lambda: &[f64], alpha: f64, tol: f64) -> Vec<f64> {
    let (n, p) = (x.rows(), x.cols());
    let col = |j: usize| &x.re[j * n..(j + 1) * n];
    let s: Vec<f64> = (0..p).map(|j| col(j).iter().map(|v| v * v).sum::<f64>() / n as f64).collect();
    let (mut b, mut r, mut o) = (vec![0.0; p], y.to_vec(), vec![]);
    let size = (y.iter().map(|v| v * v).sum::<f64>() / n as f64).sqrt();
    for l in lambda {
        for _ in 0..100000 {
            let mut big = 0.0f64;
            for j in (0..p).filter(|j| s[*j] > 0.0) {
                let g = col(j).iter().zip(&r).map(|(a, b)| a * b).sum::<f64>() / n as f64 + s[j] * b[j];
                let v = g.signum() * (g.abs() - l * alpha).max(0.0) / (s[j] + l * (1.0 - alpha));
                let d = v - b[j];
                if d != 0.0 {
                    r.iter_mut().zip(col(j)).for_each(|(r, x)| *r -= d * x);
                    b[j] = v;
                    big = big.max(d.abs() * s[j].sqrt());
                }
            }
            if big <= tol * size {
                break;
            }
        }
        o.extend_from_slice(&b);
    }
    o
}
/// Gradient descent of t-SNE with momentum and gains; y has a row for each point.
fn tsne(p: &Tensor, y: &Tensor, rate: f64, more: f64, steps: usize) -> (Vec<f64>, f64) {
    let (n, d) = (y.rows(), y.cols());
    let mut y: Vec<f64> = (0..n).flat_map(|i| (0..d).map(move |j| (i, j))).map(|(i, j)| y.at(i, j)).collect();
    let (mut v, mut gain, mut q) = (vec![0.0; n * d], vec![1.0f64; n * d], vec![0.0; n * n]);
    let mut loss = 0.0;
    for it in 0..=steps {
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..i {
                let s: f64 = (0..d).map(|k| (y[i * d + k] - y[j * d + k]).powi(2)).sum();
                let e = 1.0 / (1.0 + s);
                q[i * n + j] = e;
                sum += 2.0 * e;
            }
        }
        if it == steps {
            for i in 0..n {
                for j in 0..i {
                    let a = p.re[i * n + j];
                    if a > 0.0 {
                        loss += 2.0 * a * (a / (q[i * n + j] / sum).max(f64::MIN_POSITIVE)).ln();
                    }
                }
            }
            break;
        }
        let (e, m) = (if it < 100 { more } else { 1.0 }, if it < 250 { 0.5 } else { 0.8 });
        let mut g = vec![0.0; n * d];
        for i in 0..n {
            for j in 0..i {
                let w = q[i * n + j];
                let f = 4.0 * (e * p.re[i * n + j] - w / sum) * w;
                for k in 0..d {
                    let t = f * (y[i * d + k] - y[j * d + k]);
                    g[i * d + k] += t;
                    g[j * d + k] -= t;
                }
            }
        }
        for k in 0..n * d {
            gain[k] = if g[k] * v[k] > 0.0 { (gain[k] * 0.8).max(0.01) } else { gain[k] + 0.2 };
            v[k] = m * v[k] - rate * gain[k] * g[k];
            y[k] += v[k];
        }
        for k in 0..d {
            let c = (0..n).map(|i| y[i * d + k]).sum::<f64>() / n as f64;
            (0..n).for_each(|i| y[i * d + k] -= c);
        }
    }
    ((0..d).flat_map(|k| (0..n).map(move |i| (i, k))).map(|(i, k)| y[i * d + k]).collect(), loss)
}

pub fn register(t: &mut Table) {
    // treefit_(X, y, w, classes, [splits leaf parent tries entropy merge seed])
    def!(t, "treefit_", 5, 5, |it, a, n| {
        let (x, y, w, o) = (num(&a[0])?, num(&a[1])?, num(&a[2])?, num(&a[4])?);
        let k = count(&a[3], "The number of classes")?;
        if o.re.len() != 7 || y.re.len() != x.rows() || w.re.len() != x.rows() || x.rows() == 0 || (k > 0 && y.re.iter().any(|v| !(1.0..=k as f64).contains(v))) {
            return err("The data of the tree do not fit together.");
        }
        let g = Grow { x, y: &y.re, w: &w.re, k, splits: o.re[0] as usize, leaf: (o.re[1] as usize).max(1), parent: (o.re[2] as usize).max(2), tries: (o.re[3] as usize).clamp(1, x.cols().max(1)), entropy: o.re[4] != 0.0, merge: o.re[5] != 0.0 };
        one(g.grow(o.re[6] as u64))
    });
    // The leaf in which every row of X ends
    def!(t, "treeleaf_", 2, 2, |it, a, n| {
        let (g, x) = (num(&a[0])?, num(&a[1])?);
        let go = |i: usize| {
            let mut q = 0;
            while g.at(q, 0) > 0.0 {
                q = g.at(q, if x.at(i, g.at(q, 0) as usize - 1) < g.at(q, 1) { 2 } else { 3 }) as usize - 1;
            }
            q as f64 + 1.0
        };
        if (0..g.rows()).any(|q| g.at(q, 0) as usize > x.cols()) {
            return err("The data have too few columns.");
        }
        one(Tensor::col((0..x.rows()).map(go).collect()))
    });
    def!(t, "smo_", 6, 6, |it, a, n| {
        let (k, p, y, c) = (num(&a[0])?, num(&a[1])?, num(&a[2])?, num(&a[3])?);
        if k.rows() == 0 || k.rows() != k.cols() || p.re.len() != y.re.len() || p.re.len() != c.re.len() {
            return err("The data of the support vector machine do not fit together.");
        }
        let (a, b, i, ok) = smo(k, &p.re, &y.re, &c.re, a[4].scalar()?, count(&a[5], "The iteration limit")?);
        Ok(vec![Tensor::col(a).into(), b.into(), (i as f64).into(), ok.into()])
    });
    def!(t, "lasso_", 5, 5, |it, a, n| {
        let (x, y, l) = (num(&a[0])?, num(&a[1])?, num(&a[2])?);
        if x.rows() != y.re.len() {
            return err("X and Y must have the same number of rows.");
        }
        one(Tensor::new(vec![x.cols(), l.re.len()], lasso(x, &y.re, &l.re, a[3].scalar()?, a[4].scalar()?)))
    });
    def!(t, "tsne_", 5, 5, |it, a, n| {
        let (p, y) = (num(&a[0])?, num(&a[1])?);
        if p.rows() != y.rows() || p.cols() != y.rows() {
            return err("The sizes of P and Y do not agree.");
        }
        let (v, l) = tsne(p, y, a[2].scalar()?, a[3].scalar()?, count(&a[4], "The number of iterations")?);
        Ok(vec![Tensor::new(y.dims.clone(), v).into(), l.into()])
    });
    def!(t, "changepts_", 6, 6, |it, a, n| {
        let (c, r) = changes(&num(&a[0])?.re, count(&a[1], "The statistic")?, count(&a[2], "The number of changes")?, a[3].scalar()?, count(&a[4], "The distance")?.max(1), a[5].is_true()?);
        Ok(vec![Tensor::col(c.iter().map(|i| *i as f64 + 1.0).collect()).into(), r.into()])
    });
    def!(t, "ssfilt_", 5, 6, |it, a, n| {
        let m = [num(&a[0])?, num(&a[1])?, num(&a[2])?, num(&a[3])?, num(&a[4])?];
        let zero = Tensor::zeros(&[m[0].rows(), 1]);
        let (y, x) = statespace(m, if a.len() > 5 { num(&a[5])? } else { &zero })?;
        let len = m[4].rows();
        Ok(vec![Tensor::new(vec![len, m[3].rows()], y).into(), Tensor::new(vec![len, m[0].rows()], x).into()])
    });
}
