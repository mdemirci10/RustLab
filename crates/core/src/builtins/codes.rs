//! Fast loops for error-correcting codes (lib/comm2.m) and for layers of networks (lib/deep.m).
use super::*;

fn whole(v: &Value, what: &str) -> R<usize> {
    let x = v.scalar()?;
    if x.fract() == 0.0 && (0.0..=1e9).contains(&x) { Ok(x as usize) } else { err(format!("{what} must be a nonnegative whole number.")) }
}
/// A trellis: next state and output symbol for every state and input.
struct Trellis<'a> {
    next: &'a Tensor,
    out: &'a Tensor,
    states: usize,
    inputs: usize,
}
impl<'a> Trellis<'a> {
    fn new(next: &'a Tensor, out: &'a Tensor) -> R<Self> {
        let (states, inputs) = (next.rows(), next.cols());
        let whole = |v: &f64, m: f64| v.fract() == 0.0 && (0.0..m).contains(v);
        if states == 0 || inputs == 0 || out.re.len() != states * inputs || !next.re.iter().all(|v| whole(v, states as f64)) || !out.re.iter().all(|v| whole(v, 65536.0)) {
            return err("The trellis is not valid.");
        }
        Ok(Trellis { next, out, states, inputs })
    }
}
/// Viterbi decoding; `d` holds for every coded bit the cost of a 1 minus the cost of a 0.
fn viterbi(t: &Trellis, bits: usize, d: &[f64], depth: usize, mode: usize) -> Vec<f64> {
    let (s, u) = (t.states, t.inputs);
    let len = d.len() / bits;
    let mut m = vec![f64::INFINITY; s];
    m[0] = 0.0;
    let mut from = vec![0u32; len * s];
    let mut y = vec![0.0; len];
    let mut cost = vec![0.0; 1 << bits];
    let best = |m: &[f64]| (0..s).fold(0, |b, i| if m[i] < m[b] { i } else { b });
    for k in 0..len {
        let e = &d[k * bits..(k + 1) * bits];
        for (o, c) in cost.iter_mut().enumerate() {
            *c = (0..bits).filter(|i| o >> (bits - 1 - i) & 1 == 1).map(|i| e[i]).sum();
        }
        let mut z = vec![f64::INFINITY; s];
        for q in 0..s {
            if m[q].is_finite() {
                for i in 0..u {
                    let v = m[q] + cost[t.out.at(q, i) as usize];
                    let to = t.next.at(q, i) as usize;
                    if v < z[to] {
                        z[to] = v;
                        from[k * s + to] = (q * u + i) as u32;
                    }
                }
            }
        }
        let low = z.iter().copied().fold(f64::INFINITY, f64::min);
        z.iter_mut().for_each(|v| *v -= low);
        m = z;
        if k >= depth {
            let mut q = best(&m);
            for j in (k - depth + 1..=k).rev() {
                q = from[j * s + q] as usize / u;
            }
            y[if mode == 2 { k } else { k - depth }] = (from[(k - depth) * s + q] as usize % u) as f64;
        }
    }
    if mode < 2 && len > 0 {
        let mut q = if mode == 1 && m[0].is_finite() { 0 } else { best(&m) };
        for j in (len.saturating_sub(depth)..len).rev() {
            let f = from[j * s + q] as usize;
            y[j] = (f % u) as f64;
            q = f / u;
        }
    }
    y
}

/// Powers and logarithms of the primitive element of GF(2^m).
struct Field {
    exp: Vec<usize>,
    log: Vec<usize>,
    n: usize,
}
impl Field {
    fn new(m: usize, prim: usize) -> R<Self> {
        if !(1..=16).contains(&m) || prim >> m != 1 {
            return err("The primitive polynomial does not fit the field.");
        }
        let n = (1 << m) - 1;
        let (mut exp, mut log, mut x) = (vec![1; 2 * n], vec![usize::MAX; n + 1], 1);
        for i in 0..n {
            if log[x] != usize::MAX {
                return err("The polynomial is not primitive.");
            }
            (exp[i], exp[i + n], log[x]) = (x, x, i);
            x <<= 1;
            if x > n {
                x ^= prim;
            }
        }
        Ok(Field { exp, log, n })
    }
    fn mul(&self, a: usize, b: usize) -> usize {
        if a == 0 || b == 0 { 0 } else { self.exp[self.log[a] + self.log[b]] }
    }
    fn div(&self, a: usize, b: usize) -> usize {
        if a == 0 { 0 } else { self.exp[self.log[a] + self.n - self.log[b]] }
    }
    /// The element to the power -k
    fn back(&self, k: usize) -> usize {
        self.exp[(self.n - k % self.n) % self.n]
    }
    /// The value of a polynomial with ascending coefficients
    fn eval(&self, p: &[usize], x: usize) -> usize {
        p.iter().rev().fold(0, |s, c| self.mul(s, x) ^ c)
    }
    /// Correct a word (highest power first); the number of errors, or None when it cannot be decoded.
    fn correct(&self, r: &mut [usize], checks: usize, b: usize, binary: bool) -> Option<usize> {
        let s: Vec<usize> = (0..checks).map(|j| r.iter().fold(0, |v, c| self.mul(v, self.exp[(b + j) % self.n]) ^ c)).collect();
        if s.iter().all(|v| *v == 0) {
            return Some(0);
        }
        // Berlekamp-Massey
        let (mut c, mut p, mut l, mut gap, mut last) = (vec![1], vec![1], 0, 1, 1);
        for k in 0..checks {
            let d = (0..=l.min(c.len() - 1)).fold(0, |v, i| v ^ self.mul(c[i], s[k - i]));
            if d == 0 {
                gap += 1;
                continue;
            }
            let (old, f) = (c.clone(), self.div(d, last));
            c.resize(c.len().max(p.len() + gap), 0);
            p.iter().enumerate().for_each(|(i, v)| c[i + gap] ^= self.mul(f, *v));
            if 2 * l <= k {
                (l, p, last, gap) = (k + 1 - l, old, d, 1);
            } else {
                gap += 1;
            }
        }
        if 2 * l > checks {
            return None;
        }
        let mut w = vec![0; checks];
        for (i, a) in c.iter().enumerate() {
            (i..checks).for_each(|j| w[j] ^= self.mul(*a, s[j - i]));
        }
        let slope: Vec<usize> = (1..c.len()).map(|i| if i % 2 == 1 { c[i] } else { 0 }).collect();
        let (n, mut found) = (r.len(), vec![]);
        for i in 0..n {
            let (pow, x) = (n - 1 - i, self.back(n - 1 - i));
            if self.eval(&c, x) == 0 {
                let q = self.eval(&slope, x);
                if q == 0 {
                    return None;
                }
                // Forney's formula with the factor X^(1-b)
                let e = self.mul(self.div(self.eval(&w, x), q), self.exp[(pow * (self.n + 1 - b % self.n)) % self.n]);
                if e == 0 || (binary && e != 1) {
                    return None;
                }
                found.push((i, e));
            }
        }
        if found.len() != l {
            return None;
        }
        found.iter().for_each(|(i, e)| r[*i] ^= e);
        Some(l)
    }
}

/// Sizes of a sliding window over images of size h x w x c x n.
struct Window {
    h: usize,
    w: usize,
    c: usize,
    n: usize,
    k: [usize; 2],
    s: [usize; 2],
    p: [usize; 4],
    d: [usize; 2],
}
impl Window {
    /// `o` is [stride(2) padding(top bottom left right) dilation(2)]
    fn new(x: &Tensor, k: [usize; 2], o: &Tensor) -> R<Self> {
        let f = |i: usize| x.dims.get(i).copied().unwrap_or(1);
        if o.re.len() != 8 || o.re.iter().any(|v| v.fract() != 0.0 || !(0.0..1e6).contains(v)) || [0, 1, 6, 7].iter().any(|i| o.re[*i] < 1.0) || x.dims.len() > 4 || k[0] * k[1] == 0 {
            return err("The options of the layer are not valid.");
        }
        let v = |i: usize| o.re[i] as usize;
        let r = Window { h: f(0), w: f(1), c: f(2), n: f(3), k, s: [v(0), v(1)], p: [v(2), v(3), v(4), v(5)], d: [v(6), v(7)] };
        if (r.k[0] - 1) * r.d[0] + 1 > r.h + r.p[0] + r.p[1] || (r.k[1] - 1) * r.d[1] + 1 > r.w + r.p[2] + r.p[3] {
            return err("The window is larger than the padded image.");
        }
        Ok(r)
    }
    fn out(&self) -> (usize, usize) {
        let f = |len: usize, a: usize, b: usize, i: usize| (len + a + b - (self.k[i] - 1) * self.d[i] - 1) / self.s[i] + 1;
        (f(self.h, self.p[0], self.p[1], 0), f(self.w, self.p[2], self.p[3], 1))
    }
    /// Call `f(output offset, input offset, length)` for the runs of rows that element (i, j) of the window sees.
    fn runs(&self, i: usize, j: usize, mut f: impl FnMut(usize, usize, usize)) {
        let (oh, ow) = self.out();
        let (di, dj) = ((i * self.d[0]) as isize - self.p[0] as isize, (j * self.d[1]) as isize - self.p[2] as isize);
        let s = self.s[0] as isize;
        let lo = if di < 0 { (-di + s - 1) / s } else { 0 };
        let hi = ((self.h as isize - 1 - di).div_euclid(s) + 1).min(oh as isize);
        for q in 0..ow {
            let x = (q * self.s[1]) as isize + dj;
            if hi > lo && x >= 0 && x < self.w as isize {
                f(q * oh + lo as usize, x as usize * self.h + (lo * s + di) as usize, (hi - lo) as usize);
            }
        }
    }
}
/// Correlation of images with filters (kh x kw x c x m).
fn convolve(g: &Window, x: &[f64], w: &[f64], m: usize) -> Vec<f64> {
    let (oh, ow) = g.out();
    let (a, b, s) = (oh * ow, g.h * g.w, g.s[0]);
    let mut y = vec![0.0; a * m * g.n];
    for f in 0..m {
        for c in 0..g.c {
            for (j, i) in (0..g.k[1]).flat_map(|j| (0..g.k[0]).map(move |i| (j, i))) {
                let v = w[i + g.k[0] * (j + g.k[1] * (c + g.c * f))];
                g.runs(i, j, |to, at, len| {
                    for q in 0..g.n {
                        let y = &mut y[a * (f + m * q) + to..][..len];
                        let x = &x[b * (c + g.c * q) + at..];
                        if s == 1 { y.iter_mut().zip(x).for_each(|(y, x)| *y += v * x) } else { y.iter_mut().zip(x.iter().step_by(s)).for_each(|(y, x)| *y += v * x) }
                    }
                });
            }
        }
    }
    y
}
/// Gradients of the images and of the filters from the gradient of the result.
fn convolve_back(g: &Window, x: &[f64], w: &[f64], m: usize, dy: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let (oh, ow) = g.out();
    let (a, b, s) = (oh * ow, g.h * g.w, g.s[0]);
    let (mut dx, mut dw) = (vec![0.0; x.len()], vec![0.0; w.len()]);
    for f in 0..m {
        for c in 0..g.c {
            for (j, i) in (0..g.k[1]).flat_map(|j| (0..g.k[0]).map(move |i| (j, i))) {
                let k = i + g.k[0] * (j + g.k[1] * (c + g.c * f));
                let (v, mut sum) = (w[k], 0.0);
                g.runs(i, j, |to, at, len| {
                    for q in 0..g.n {
                        let y = &dy[a * (f + m * q) + to..][..len];
                        let o = b * (c + g.c * q) + at;
                        sum += y.iter().zip(x[o..].iter().step_by(s)).map(|(y, x)| y * x).sum::<f64>();
                        y.iter().zip(dx[o..].iter_mut().step_by(s)).for_each(|(y, d)| *d += v * y);
                    }
                });
                dw[k] = sum;
            }
        }
    }
    (dx, dw)
}
/// Largest value (with its place, from 1) or mean in windows; the mean counts padded zeros.
fn pool(g: &Window, x: &[f64], max: bool) -> (Vec<f64>, Vec<f64>) {
    let (oh, ow) = g.out();
    let (a, b, planes) = (oh * ow, g.h * g.w, g.c * g.n);
    let mut y = vec![if max { f64::NEG_INFINITY } else { 0.0 }; a * planes];
    let mut at = vec![0.0; if max { a * planes } else { 0 }];
    for (j, i) in (0..g.k[1]).flat_map(|j| (0..g.k[0]).map(move |i| (j, i))) {
        g.runs(i, j, |to, from, len| {
            for q in 0..planes {
                for k in 0..len {
                    let (o, p) = (a * q + to + k, b * q + from + k * g.s[0]);
                    if !max {
                        y[o] += x[p] / (g.k[0] * g.k[1]) as f64;
                    } else if x[p] > y[o] || at[o] == 0.0 {
                        (y[o], at[o]) = (x[p], p as f64 + 1.0);
                    }
                }
            }
        });
    }
    (y, at)
}

pub fn register(t: &mut Table) {
    // [symbols, state] = convenc_(next, out, inputs, state)
    def!(t, "convenc_", 4, 4, |it, a, n| {
        let (g, x) = (Trellis::new(num(&a[0])?, num(&a[1])?)?, num(&a[2])?);
        let mut s = whole(&a[3], "The state")?;
        if s >= g.states || x.re.iter().any(|v| v.fract() != 0.0 || !(0.0..g.inputs as f64).contains(v)) {
            return err("The message or the state does not fit the trellis.");
        }
        let y = x.re.iter().map(|u| {
            let o = g.out.at(s, *u as usize);
            s = g.next.at(s, *u as usize) as usize;
            o
        });
        let y = Tensor::col(y.collect());
        Ok(vec![y.into(), (s as f64).into()])
    });
    def!(t, "viterbi_", 6, 6, |it, a, n| {
        let (g, b, d) = (Trellis::new(num(&a[0])?, num(&a[1])?)?, whole(&a[2], "The number of bits")?, num(&a[3])?);
        if !(1..=16).contains(&b) || d.re.len() % b != 0 || g.out.re.iter().any(|v| *v >= (1u32 << b) as f64) {
            return err("The code does not fit the trellis.");
        }
        one(Tensor::col(viterbi(&g, b, &d.re, whole(&a[4], "The traceback depth")?.max(1), whole(&a[5], "The mode")?)))
    });
    // [words, errors] = gfdecode_(words in columns, checks, m, primitive polynomial, first power, binary)
    def!(t, "gfdecode_", 6, 6, |it, a, n| {
        let (r, checks) = (num(&a[0])?, whole(&a[1], "The number of checks")?);
        let f = Field::new(whole(&a[2], "The order")?, whole(&a[3], "The polynomial")?)?;
        let (b, binary, len) = (whole(&a[4], "The first power")?, a[5].is_true()?, r.rows());
        if len > f.n || checks > f.n || r.re.iter().any(|v| v.fract() != 0.0 || !(0.0..=if binary { 1.0 } else { f.n as f64 }).contains(v)) {
            return err("The words do not fit the field.");
        }
        let (mut y, mut e) = (Vec::with_capacity(r.re.len()), vec![]);
        for w in r.re.chunks(len.max(1)) {
            let mut w: Vec<usize> = w.iter().map(|v| *v as usize).collect();
            e.push(f.correct(&mut w, checks, b, binary).map_or(-1.0, |k| k as f64));
            y.extend(w.iter().map(|v| *v as f64));
        }
        Ok(vec![Tensor::new(r.dims.clone(), y).into(), Tensor::col(e).into()])
    });
    // crc_(bits in columns, polynomial without its first coefficient, initial register, direct)
    def!(t, "crc_", 4, 4, |it, a, n| {
        let (x, p, s) = (num(&a[0])?, num(&a[1])?, num(&a[2])?);
        let (r, direct) = (p.re.len(), a[3].is_true()?);
        if !(1..=63).contains(&r) || s.re.len() != r {
            return err("The polynomial must have a degree from 1 to 63.");
        }
        let pack = |v: &[f64]| v.iter().fold(0u64, |s, b| s << 1 | (*b != 0.0) as u64);
        let (poly, init, mask) = (pack(&p.re), pack(&s.re), (1u64 << r) - 1);
        let mut y = Vec::with_capacity(r * x.cols());
        for c in 0..x.cols() {
            let mut g = init;
            for k in 0..x.rows() + if direct { 0 } else { r } {
                let b = (k < x.rows() && x.at(k, c) != 0.0) as u64;
                let top = g >> (r - 1) & 1 ^ if direct { b } else { 0 };
                g = (g << 1 | if direct { 0 } else { b }) & mask;
                if top == 1 {
                    g ^= poly;
                }
            }
            y.extend((0..r).rev().map(|i| (g >> i & 1) as f64));
        }
        one(Tensor::new(vec![r, x.cols()], y))
    });
    // y = netconv_(x, w, options); [dx, dw] = netconv_(x, w, options, dy)
    def!(t, "netconv_", 3, 4, |it, a, n| {
        let (x, w) = (num(&a[0])?, num(&a[1])?);
        let f = |i: usize| w.dims.get(i).copied().unwrap_or(1);
        let g = Window::new(x, [f(0), f(1)], num(&a[2])?)?;
        let (m, (oh, ow)) = (f(3), g.out());
        if f(2) != g.c || w.dims.len() > 4 {
            return err(format!("The filters expect {} channels, but the data have {}.", f(2), g.c));
        }
        if a.len() == 3 {
            return one(Tensor::new(vec![oh, ow, m, g.n], convolve(&g, &x.re, &w.re, m)));
        }
        let dy = num(&a[3])?;
        if dy.re.len() != oh * ow * m * g.n {
            return err("The gradient has the wrong size.");
        }
        let (dx, dw) = convolve_back(&g, &x.re, &w.re, m, &dy.re);
        Ok(vec![Tensor::new(x.dims.clone(), dx).into(), Tensor::new(w.dims.clone(), dw).into()])
    });
    // [y, places] = netpool_(x, window, options, max)
    def!(t, "netpool_", 4, 4, |it, a, n| {
        let (x, k, max) = (num(&a[0])?, num(&a[1])?, a[3].is_true()?);
        if k.re.len() != 2 || k.re.iter().any(|v| v.fract() != 0.0 || !(1.0..1e6).contains(v)) {
            return err("The size of the window must hold two positive whole numbers.");
        }
        let g = Window::new(x, [k.re[0] as usize, k.re[1] as usize], num(&a[2])?)?;
        let ((oh, ow), (y, at)) = (g.out(), pool(&g, &x.re, max));
        let d = vec![oh, ow, g.c, g.n];
        Ok(vec![Tensor::new(d.clone(), y).into(), if max { Tensor::new(d, at).into() } else { Value::empty() }])
    });
}
