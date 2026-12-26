//! Loops of the image and vision functions that must be fast; the functions around them are in lib/vision.m.
use super::toolbox::around;
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// A value to order by in a queue.
#[derive(PartialEq)]
struct Key(f64);
impl Eq for Key {}
impl PartialOrd for Key {
    fn partial_cmp(&self, o: &Key) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Key {
    fn cmp(&self, o: &Key) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}
/// Flood from the markers, lowest pixels first; pixels where two basins meet become 0.
fn watershed(d: &[f64], l: &mut [f64], r: usize, c: usize, conn: usize) {
    let near = |k: usize| {
        let (i, j) = ((k % r) as isize, (k / r) as isize);
        around(conn).iter().map(move |(a, b)| (i + a, j + b)).filter(move |p| p.0 >= 0 && p.1 >= 0 && p.0 < r as isize && p.1 < c as isize).map(move |p| p.0 as usize + r * p.1 as usize)
    };
    let mut seen: Vec<bool> = l.iter().map(|v| *v > 0.0).collect();
    let (mut q, mut n) = (BinaryHeap::new(), 0u64);
    let mut push = |q: &mut BinaryHeap<_>, seen: &mut [bool], k: usize| {
        for m in near(k) {
            if !seen[m] {
                seen[m] = true;
                n += 1;
                q.push(Reverse((Key(d[m]), n, m)));
            }
        }
    };
    for k in 0..l.len() {
        if l[k] > 0.0 {
            push(&mut q, &mut seen, k);
        }
    }
    while let Some(Reverse((_, _, k))) = q.pop() {
        let mut own = 0.0;
        let mut one = true;
        for m in near(k) {
            if l[m] > 0.0 {
                one &= own == 0.0 || own == l[m];
                own = l[m];
            }
        }
        if one {
            l[k] = own;
            push(&mut q, &mut seen, k);
        }
    }
}
/// The assignment of rows to columns with the least sum (Jonker and Volgenant's shortest paths).
fn hungarian(a: &Tensor) -> Vec<f64> {
    let n = a.rows();
    let (mut u, mut v, mut p, mut way) = (vec![0.0; n + 1], vec![0.0; n + 1], vec![0usize; n + 1], vec![0usize; n + 1]);
    for i in 1..=n {
        p[0] = i;
        let (mut j0, mut least, mut used) = (0, vec![f64::INFINITY; n + 1], vec![false; n + 1]);
        while p[j0] != 0 {
            used[j0] = true;
            let (i0, mut d, mut j1) = (p[j0], f64::INFINITY, 0);
            for j in 1..=n {
                if !used[j] {
                    let cur = a.at(i0 - 1, j - 1) - u[i0] - v[j];
                    if cur < least[j] {
                        (least[j], way[j]) = (cur, j0);
                    }
                    if least[j] < d || j1 == 0 {
                        (d, j1) = (least[j], j);
                    }
                }
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += d;
                    v[j] -= d;
                } else {
                    least[j] -= d;
                }
            }
            j0 = j1;
        }
        while j0 != 0 {
            p[j0] = p[way[j0]];
            j0 = way[j0];
        }
    }
    let mut r = vec![0.0; n];
    (1..=n).for_each(|j| r[p[j] - 1] = j as f64);
    r
}
/// Rows of the letters, five columns each with the lowest bit on top, from the blank to the tilde.
const FONT: &[u8; 475] = b"\
\x00\x00\x00\x00\x00\x00\x00\x5f\x00\x00\x00\x07\x00\x07\x00\x14\x7f\x14\x7f\x14\x24\x2a\x7f\x2a\x12\x23\x13\x08\x64\x62\x36\x49\x55\x22\x50\x00\x05\x03\x00\x00\
\x00\x1c\x22\x41\x00\x00\x41\x22\x1c\x00\x14\x08\x3e\x08\x14\x08\x08\x3e\x08\x08\x00\x50\x30\x00\x00\x08\x08\x08\x08\x08\x00\x60\x60\x00\x00\x20\x10\x08\x04\x02\
\x3e\x51\x49\x45\x3e\x00\x42\x7f\x40\x00\x42\x61\x51\x49\x46\x21\x41\x45\x4b\x31\x18\x14\x12\x7f\x10\x27\x45\x45\x45\x39\x3c\x4a\x49\x49\x30\x01\x71\x09\x05\x03\
\x36\x49\x49\x49\x36\x06\x49\x49\x29\x1e\x00\x36\x36\x00\x00\x00\x56\x36\x00\x00\x08\x14\x22\x41\x00\x14\x14\x14\x14\x14\x00\x41\x22\x14\x08\x02\x01\x51\x09\x06\
\x32\x49\x79\x41\x3e\x7e\x11\x11\x11\x7e\x7f\x49\x49\x49\x36\x3e\x41\x41\x41\x22\x7f\x41\x41\x22\x1c\x7f\x49\x49\x49\x41\x7f\x09\x09\x09\x01\x3e\x41\x49\x49\x7a\
\x7f\x08\x08\x08\x7f\x00\x41\x7f\x41\x00\x20\x40\x41\x3f\x01\x7f\x08\x14\x22\x41\x7f\x40\x40\x40\x40\x7f\x02\x0c\x02\x7f\x7f\x04\x08\x10\x7f\x3e\x41\x41\x41\x3e\
\x7f\x09\x09\x09\x06\x3e\x41\x51\x21\x5e\x7f\x09\x19\x29\x46\x46\x49\x49\x49\x31\x01\x01\x7f\x01\x01\x3f\x40\x40\x40\x3f\x1f\x20\x40\x20\x1f\x3f\x40\x38\x40\x3f\
\x63\x14\x08\x14\x63\x07\x08\x70\x08\x07\x61\x51\x49\x45\x43\x00\x7f\x41\x41\x00\x02\x04\x08\x10\x20\x00\x41\x41\x7f\x00\x04\x02\x01\x02\x04\x40\x40\x40\x40\x40\
\x00\x01\x02\x04\x00\x20\x54\x54\x54\x78\x7f\x48\x44\x44\x38\x38\x44\x44\x44\x20\x38\x44\x44\x48\x7f\x38\x54\x54\x54\x18\x08\x7e\x09\x01\x02\x0c\x52\x52\x52\x3e\
\x7f\x08\x04\x04\x78\x00\x44\x7d\x40\x00\x20\x40\x44\x3d\x00\x7f\x10\x28\x44\x00\x00\x41\x7f\x40\x00\x7c\x04\x18\x04\x78\x7c\x08\x04\x04\x78\x38\x44\x44\x44\x38\
\x7c\x14\x14\x14\x08\x08\x14\x14\x18\x7c\x7c\x08\x04\x04\x08\x48\x54\x54\x54\x20\x04\x3f\x44\x40\x20\x3c\x40\x40\x20\x7c\x1c\x20\x40\x20\x1c\x3c\x40\x30\x40\x3c\
\x44\x28\x10\x28\x44\x0c\x50\x50\x50\x3c\x44\x64\x54\x4c\x44\x00\x08\x36\x41\x00\x00\x00\x7f\x00\x00\x00\x41\x36\x08\x00\x08\x04\x08\x10\x08";

pub fn register(t: &mut Table) {
    def!(t, "watershed_", 3, 3, |it, a, n| {
        let d = num(&a[0])?;
        let mut l = num(&a[1])?.clone();
        watershed(&d.re, &mut l.re, d.rows(), d.cols(), a[2].scalar()? as usize);
        one(Tensor::new(d.dims.clone(), l.re))
    });
    def!(t, "hungarian_", 1, 1, |it, a, n| one(Tensor::row(hungarian(num(&a[0])?))));
    // A text as an image of 7 rows with 6 columns for a letter; letters outside ASCII become a box.
    def!(t, "glyphs_", 1, 1, |it, a, n| {
        let s: Vec<char> = a[0].str()?.chars().collect();
        let w = (6 * s.len()).max(1) - !s.is_empty() as usize;
        let mut x = vec![0.0; 7 * w];
        for (k, c) in s.iter().enumerate() {
            let i = (*c as usize).wrapping_sub(32);
            for j in 0..5 {
                let b = if i < 95 { FONT[5 * i + j] } else { [0x7f, 0x41, 0x41, 0x41, 0x7f][j] };
                (0..7).for_each(|r| x[(6 * k + j) * 7 + r] = (b >> r & 1) as f64);
            }
        }
        one(Tensor::new(vec![7, w], x))
    });
    // Corners by Rosten's test: nine of the sixteen pixels on a circle brighter or darker by t.
    def!(t, "fast_", 2, 2, |it, a, n| {
        let x = num(&a[0])?;
        let (r, c, t) = (x.rows(), x.cols(), a[1].scalar()?);
        const RING: [(isize, isize); 16] = [(0, -3), (1, -3), (2, -2), (3, -1), (3, 0), (3, 1), (2, 2), (1, 3), (0, 3), (-1, 3), (-2, 2), (-3, 1), (-3, 0), (-3, -1), (-2, -2), (-1, -3)];
        let mut o = vec![0.0; x.re.len()];
        for j in 3..c.saturating_sub(3) {
            for i in 3..r.saturating_sub(3) {
                let p = x.at(i, j);
                let v = RING.map(|(u, w)| x.at((i as isize + w) as usize, (j as isize + u) as usize) - p);
                for s in [1.0, -1.0] {
                    let (mut run, mut best) = (0, 0);
                    for k in 0..25 {
                        run = if s * v[k % 16] > t { run + 1 } else { 0 };
                        best = best.max(run);
                    }
                    if best >= 9 {
                        o[j * r + i] = v.iter().map(|v| (s * v - t).max(0.0)).sum();
                    }
                }
            }
        }
        one(Tensor::new(x.dims.clone(), o))
    });
    // Motion of blocks: a full search around the same place; the smallest move wins a tie.
    def!(t, "blockmatch_", 7, 7, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        if x.dims != y.dims || x.dims.len() > 2 {
            return err("Both images must be matrices of the same size.");
        }
        let g = |k: usize| -> R<usize> { let v = a[k].scalar()?; if v.fract() == 0.0 && (0.0..=4096.0).contains(&v) { Ok(v as usize) } else { err("Block sizes and search ranges must be whole numbers.") } };
        let (h, w, dy, dx, mad) = (g(2)?, g(3)?, g(4)? as isize, g(5)? as isize, a[6].is_true()?);
        if h == 0 || w == 0 {
            return err("Blocks must not be empty.");
        }
        let (r, c) = (x.rows(), x.cols());
        let (m, k) = (r / h, c / w);
        let mut o = vec![0.0; 2 * m * k];
        for bj in 0..k {
            for bi in 0..m {
                let (i0, j0) = (bi * h, bj * w);
                let mut best = (f64::INFINITY, isize::MAX, 0, 0);
                for v in -dy..=dy {
                    for u in -dx..=dx {
                        let (i, j) = (i0 as isize + v, j0 as isize + u);
                        if i < 0 || j < 0 || i as usize + h > r || j as usize + w > c {
                            continue;
                        }
                        let mut e = 0.0;
                        for q in 0..w {
                            for p in 0..h {
                                let d = x.at(i0 + p, j0 + q) - y.at(i as usize + p, j as usize + q);
                                e += if mad { d.abs() } else { d * d };
                            }
                        }
                        if (e, u * u + v * v) < (best.0, best.1) {
                            best = (e, u * u + v * v, u, v);
                        }
                    }
                }
                (o[bj * m + bi], o[(k + bj) * m + bi]) = (best.2 as f64, best.3 as f64);
            }
        }
        one(Tensor::new(vec![m, k, 2], o))
    });
    // Shift of the right image against the left one by sums of absolute differences; NaN where it is not clear.
    def!(t, "disparity_", 6, 6, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let (r, c) = (x.rows(), x.cols());
        let (lo, hi, b, unique) = (a[2].scalar()? as isize, a[3].scalar()? as isize, a[4].scalar()? as usize, a[5].scalar()?);
        let m = (hi - lo) as usize;
        let h = b / 2;
        let mut o = vec![f64::NAN; r * c];
        if r < b || c < b || m > 4096 {
            return one(Tensor::new(vec![r, c], o));
        }
        // For every shift, sums over the window by running totals.
        let mut cost = vec![f32::INFINITY; m * r * c];
        for s in 0..m {
            let d = lo + s as isize;
            let mut sum = vec![0.0f64; (r + 1) * (c + 1)];
            for j in 0..c {
                let q = j as isize - d;
                let mut col = 0.0;
                for i in 0..r {
                    col += if q >= 0 && (q as usize) < c { (x.at(i, j) - y.at(i, q as usize)).abs() } else { 1e6 };
                    sum[(j + 1) * (r + 1) + i + 1] = sum[j * (r + 1) + i + 1] + col;
                }
            }
            for j in h..c - h {
                for i in h..r - h {
                    let at = |i: usize, j: usize| sum[j * (r + 1) + i];
                    let v = at(i + h + 1, j + h + 1) - at(i - h, j + h + 1) - at(i + h + 1, j - h) + at(i - h, j - h);
                    if v < 1e6 - 1.0 {
                        cost[(j * r + i) * m + s] = v as f32;
                    }
                }
            }
        }
        for k in 0..r * c {
            let v = &cost[k * m..(k + 1) * m];
            let s = (0..m).min_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(0);
            let e = v[s] as f64;
            if !e.is_finite() || v.iter().enumerate().any(|(q, w)| q.abs_diff(s) > 1 && (*w as f64) < e * (1.0 + unique / 100.0) && w.is_finite()) {
                continue;
            }
            let mut d = (lo + s as isize) as f64;
            if s > 0 && s + 1 < m && v[s - 1].is_finite() && v[s + 1].is_finite() {
                let (p, q) = (v[s - 1] as f64, v[s + 1] as f64);
                if p + q - 2.0 * e > 0.0 {
                    d += 0.5 * (p - q) / (p + q - 2.0 * e);
                }
            }
            o[k] = d;
        }
        one(Tensor::new(vec![r, c], o))
    });
}
