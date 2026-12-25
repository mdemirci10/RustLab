//! Set operations, grouping and lookup.
use super::*;
use crate::index;
use std::cmp::Ordering;

/// Sort key of one element (or one row).
#[derive(Clone, PartialEq)]
enum Key {
    Row(Vec<f64>),
    Text(String),
}
impl Key {
    fn cmp(&self, o: &Key) -> Ordering {
        match (self, o) {
            (Key::Row(a), Key::Row(b)) => {
                for (x, y) in a.iter().zip(b) {
                    let c = x.partial_cmp(y).unwrap_or_else(|| x.is_nan().cmp(&y.is_nan()));
                    if c.is_ne() {
                        return c;
                    }
                }
                Ordering::Equal
            }
            (Key::Text(a), Key::Text(b)) => a.cmp(b),
            (Key::Row(_), _) => Ordering::Less,
            _ => Ordering::Greater,
        }
    }
}
fn keys(v: &Value, rows: bool) -> R<Vec<Key>> {
    match v {
        Value::Num(t) if rows => Ok((0..t.rows()).map(|i| Key::Row((0..t.cols()).map(|j| t.at(i, j)).collect())).collect()),
        Value::Num(t) => Ok((0..t.re.len()).map(|i| Key::Row(if t.im.is_some() { vec![t.re[i], t.imag(i)] } else { vec![t.re[i]] })).collect()),
        v => Ok(v.str_list()?.into_iter().map(Key::Text).collect()),
    }
}
/// Extract elements or rows by index; `row` selects a row-vector result.
fn pick(v: &Value, ix: &[usize], rows: bool, row: bool) -> Value {
    if rows {
        let (r, c) = (v.dims()[0], v.dims()[1]);
        let p: Vec<usize> = (0..c).flat_map(|j| ix.iter().map(move |i| i + j * r)).collect();
        return index::take(v, &p, vec![ix.len(), c]);
    }
    index::take(v, ix, if row { vec![1, ix.len()] } else { vec![ix.len(), 1] })
}
fn idx_col(ix: &[usize]) -> Value {
    Tensor::col(ix.iter().map(|x| *x as f64 + 1.0).collect()).into()
}
/// Representatives of each distinct key (first occurrence) and the group of every element.
fn distinct(k: &[Key], stable: bool) -> (Vec<usize>, Vec<usize>) {
    let mut o: Vec<usize> = (0..k.len()).collect();
    o.sort_by(|a, b| k[*a].cmp(&k[*b]));
    let mut first = vec![];
    let mut group = vec![0; k.len()];
    for (p, &i) in o.iter().enumerate() {
        // Plain equality keeps NaNs distinct, as MATLAB does.
        if p == 0 || k[o[p - 1]] != k[i] {
            first.push(i);
        }
        group[i] = first.len() - 1;
    }
    if stable {
        let mut rank: Vec<usize> = (0..first.len()).collect();
        rank.sort_by_key(|r| first[*r]);
        let mut inv = vec![0; rank.len()];
        rank.iter().enumerate().for_each(|(n, r)| inv[*r] = n);
        group.iter_mut().for_each(|g| *g = inv[*g]);
        first.sort_unstable();
    }
    (first, group)
}
/// A char vector acts as one element next to a cellstr.
fn as_set(v: &Value, other: &Value) -> Value {
    if v.is_char() && !other.is_char() { Value::cell_row(vec![v.clone()]) } else { v.clone() }
}
fn find_key(sorted: &[usize], k: &[Key], x: &Key) -> Option<usize> {
    let p = sorted.partition_point(|i| k[*i].cmp(x) == Ordering::Less);
    sorted.get(p).copied().filter(|i| k[*i] == *x)
}
fn is_row(v: &Value) -> bool {
    v.dims()[0] == 1 && v.numel() > 0
}

pub fn register(t: &mut Table) {
    def!(t, "unique", 1, 5, |it, a, n| {
        let rows = take_flag(&mut a, "rows");
        let stable = take_flag(&mut a, "stable");
        take_flag(&mut a, "sorted");
        let last = take_flag(&mut a, "last");
        let v = &a[0];
        let k = keys(v, rows)?;
        let (mut f, g) = distinct(&k, stable);
        if last {
            (0..g.len()).for_each(|i| f[g[i]] = i);
        }
        let row = is_row(v) && !matches!(v, Value::Cell(_)) || (matches!(v, Value::Cell(_)) && is_row(v));
        Ok(vec![pick(v, &f, rows, row), idx_col(&f), idx_col(&g)])
    });
    def!(t, "ismember", 2, 3, |it, a, n| {
        let rows = take_flag(&mut a, "rows");
        let single = a[0].is_char() && !a[1].is_char();
        let x = as_set(&a[0], &a[1]);
        let (k, s) = (keys(&x, rows)?, keys(&a[1], rows)?);
        let mut o: Vec<usize> = (0..s.len()).collect();
        o.sort_by(|p, q| s[*p].cmp(&s[*q]));
        let loc: Vec<Option<usize>> = k.iter().map(|x| find_key(&o, &s, x)).collect();
        let d = if single { vec![1, 1] } else if rows { vec![k.len(), 1] } else { x.dims() };
        Ok(vec![Value::logical(d.clone(), loc.iter().map(|l| l.is_some()).collect()), Tensor::new(d, loc.iter().map(|l| l.map_or(0.0, |i| i as f64 + 1.0)).collect()).into()])
    });
    /// keep(in_b) decides membership for intersect/setdiff.
    fn filter(mut a: Vec<Value>, want: bool) -> R<Vec<Value>> {
        let rows = take_flag(&mut a, "rows");
        let stable = take_flag(&mut a, "stable");
        let (x, y) = (as_set(&a[0], &a[1]), as_set(&a[1], &a[0]));
        let (k, s) = (keys(&x, rows)?, keys(&y, rows)?);
        let mut o: Vec<usize> = (0..s.len()).collect();
        o.sort_by(|p, q| s[*p].cmp(&s[*q]));
        let (f, _) = distinct(&k, stable);
        let f: Vec<usize> = f.into_iter().filter(|i| find_key(&o, &s, &k[*i]).is_some() == want).collect();
        let ib: Vec<usize> = if want { f.iter().filter_map(|i| find_key(&o, &s, &k[*i])).collect() } else { vec![] };
        let row = is_row(&x) && (!want || is_row(&y) || y.is_empty()) || x.is_empty() && is_row(&y);
        Ok(vec![pick(&x, &f, rows, row), idx_col(&f), idx_col(&ib)])
    }
    def!(t, "intersect", 2, 4, |it, a, n| filter(a, true));
    def!(t, "setdiff", 2, 4, |it, a, n| filter(a, false));
    fn union(a: &mut Vec<Value>, sym: bool) -> R<Vec<Value>> {
        let rows = take_flag(a, "rows");
        let stable = take_flag(a, "stable");
        let (x, y) = (as_set(&a[0], &a[1]), as_set(&a[1], &a[0]));
        let row = (is_row(&x) || x.is_empty()) && (is_row(&y) || y.is_empty());
        let (x, y) = if sym { (filter(vec![x.clone(), y.clone()], false)?.remove(0), filter(vec![y, x], false)?.remove(0)) } else { (x, y) };
        let c = if rows {
            index::concat(0, vec![x, y])?
        } else {
            let col = |v: &Value| v.reshape(vec![v.numel(), 1]);
            index::concat(0, vec![col(&x), col(&y)])?
        };
        let (f, _) = distinct(&keys(&c, rows)?, stable);
        one(pick(&c, &f, rows, row))
    }
    def!(t, "union", 2, 4, |it, a, n| union(&mut a, false));
    def!(t, "setxor", 2, 4, |it, a, n| union(&mut a, true));
    def!(t, "accumarray", 2, 5, |it, a, n| {
        let s = num(&a[0])?.clone();
        let v = num(&a[1])?.re.clone();
        let (r, c) = if s.rows() == 1 && s.cols() > 1 && v.len() == s.cols() { (s.cols(), 1) } else { (s.rows(), s.cols()) };
        if s.re.iter().any(|x| *x < 1.0 || x.fract() != 0.0) {
            return err("First input SUBS must contain positive integer subscripts.");
        }
        let mut d: Vec<usize> = (0..c).map(|j| (0..r).map(|i| s.re[i + j * r] as usize).max().unwrap_or(0)).collect();
        if let Some(z) = a.get(2).filter(|v| !v.is_empty()) {
            d = num(z)?.re.iter().map(|x| *x as usize).collect();
        }
        if v.len() != r && v.len() != 1 {
            return err("Second input VAL must be a vector with one element for each row in SUBS, or a scalar.");
        }
        check_size(&d)?;
        if d.len() < c {
            return err("Third input SZ must have one element for each column in SUBS.");
        }
        if d.len() == 1 {
            d.push(1);
        }
        let mut b: Vec<Vec<f64>> = vec![vec![]; d.iter().product()];
        for i in 0..r {
            let (mut p, mut st) = (0, 1);
            for j in 0..c {
                p += (s.re[i + j * r] as usize - 1) * st;
                st *= d[j];
            }
            if p >= b.len() {
                return err("First input SUBS and third input SZ must satisfy ALL(MAX(SUBS)<=SZ).");
            }
            b[p].push(v[if v.len() == 1 { 0 } else { i }]);
        }
        let f = a.get(3).filter(|v| !v.is_empty()).cloned();
        let mut o = vec![0.0; b.len()];
        for (x, g) in o.iter_mut().zip(b) {
            if !g.is_empty() {
                *x = match &f {
                    None => g.iter().sum(),
                    Some(f) => it.call1(f, vec![Tensor::col(g).into()])?.scalar()?,
                };
            }
        }
        one(Tensor::new(d, o))
    });
    def!(t, "histcounts", 1, 4, |it, a, n| {
        let e = take_opt(&mut a, "BinEdges");
        let v = num(&a[0])?.re.clone();
        let edges = match e.as_ref().or(a.get(1)) {
            Some(x) if x.numel() > 1 => num(x)?.re.clone(),
            Some(x) => bin_edges(&v, Some(x.index_size()?)),
            None => bin_edges(&v, None),
        };
        Ok(vec![Tensor::row(count(&v, &edges)).into(), Tensor::row(edges).into()])
    });
    def!(t, "histc", 2, 2, |it, a, n| {
        let v = &num(&a[0])?.re;
        let e = num(&a[1])?;
        let mut c = vec![0.0; e.re.len()];
        for x in v {
            let k = e.re.partition_point(|b| b <= x);
            if k > 0 && (k < e.re.len() || *x == e.re[k - 1]) {
                c[k - 1] += 1.0;
            }
        }
        one(Tensor::new(e.dims.clone(), c))
    });
    def!(t, "discretize", 2, 2, |it, a, n| {
        let v = num(&a[0])?;
        let e = &num(&a[1])?.re;
        one(v.map(|x| {
            let k = e.partition_point(|b| *b <= x);
            if k == 0 || x > e[e.len() - 1] || x.is_nan() { f64::NAN } else { k.min(e.len() - 1) as f64 }
        }))
    });
}

/// Bin edges for histograms: `n` equal bins, or automatically chosen round edges.
pub fn bin_edges(v: &[f64], n: Option<usize>) -> Vec<f64> {
    let f: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if f.is_empty() {
        return vec![0.0, 1.0];
    }
    let lo = f.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = f.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if hi == lo {
        return vec![lo - 0.5, lo + 0.5];
    }
    if n.is_none() && f.iter().all(|x| x.fract() == 0.0) && hi - lo <= 50.0 {
        // Integer data gets one bin per value.
        return (0..=(hi - lo) as usize + 1).map(|k| lo - 0.5 + k as f64).collect();
    }
    let raw = match n {
        Some(n) => (hi - lo) / n.max(1) as f64,
        // Scott's rule
        None => 3.5 * super::array::variance(&f, 0.0).sqrt() / (f.len() as f64).cbrt(),
    };
    if let Some(n) = n {
        return (0..=n.max(1)).map(|k| if k == n { hi } else { lo + raw * k as f64 }).collect();
    }
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    let w = p * if m < 1.5 { 1.0 } else if m < 2.5 { 2.0 } else if m < 4.0 { 3.0 } else if m < 7.5 { 5.0 } else { 10.0 };
    let s = (lo / w).floor() * w;
    let k = ((hi - s) / w).ceil().max(1.0) as usize;
    (0..=k).map(|i| s + w * i as f64).collect()
}
pub fn count(v: &[f64], e: &[f64]) -> Vec<f64> {
    let mut c = vec![0.0; e.len().saturating_sub(1)];
    for x in v {
        let k = e.partition_point(|b| b <= x);
        if k > 0 && k < e.len() {
            c[k - 1] += 1.0;
        } else if k == e.len() && k > 1 && *x == e[k - 1] {
            c[k - 2] += 1.0;
        }
    }
    c
}
