//! Sparse matrices in compressed-column form.
use crate::value::*;

#[derive(Clone, Debug)]
pub struct Csc {
    pub m: usize,
    pub n: usize,
    /// Start of every column in `row`, `re` and `im`; n + 1 entries.
    pub ptr: Vec<usize>,
    /// Row numbers, ascending within a column.
    pub row: Vec<usize>,
    pub re: Vec<f64>,
    pub im: Option<Vec<f64>>,
    pub logical: bool,
}
impl Csc {
    pub fn zeros(m: usize, n: usize) -> Self {
        Csc { m, n, ptr: vec![0; n + 1], row: vec![], re: vec![], im: None, logical: false }
    }
    pub fn full(&self) -> R<Tensor> {
        check_size(&[self.m, self.n])?;
        let mut re = vec![0.0; self.m * self.n];
        let mut im = self.im.as_ref().map(|_| vec![0.0; self.m * self.n]);
        for j in 0..self.n {
            for k in self.ptr[j]..self.ptr[j + 1] {
                let p = self.row[k] + j * self.m;
                re[p] = self.re[k];
                if let (Some(a), Some(b)) = (&mut im, &self.im) {
                    a[p] = b[k];
                }
            }
        }
        Ok(Tensor { dims: vec![self.m, self.n], re, im, class: if self.logical { Class::Logical } else { Class::Double } })
    }
}

use crate::ast::BinOp;
use crate::index::{to_idxs, Idx};
use crate::interp::Interp;
use crate::ops;
use std::rc::Rc;

type Entry = (usize, usize, f64, f64);

/// Build from (row, column, real, imaginary); equal positions are added up.
pub fn from_entries(m: usize, n: usize, mut e: Vec<Entry>, logical: bool) -> Csc {
    e.sort_by_key(|x| (x.1, x.0));
    let mut s = Csc { m, n, ptr: vec![0; n + 1], row: vec![], re: vec![], im: None, logical };
    let mut im: Vec<f64> = vec![];
    let mut last = None;
    for (i, j, a, b) in e {
        if last == Some((i, j)) {
            let k = s.re.len() - 1;
            s.re[k] = if logical { 1.0 } else { s.re[k] + a };
            im[k] += b;
        } else {
            s.row.push(i);
            s.re.push(a);
            im.push(b);
            s.ptr[j + 1] += 1;
            last = Some((i, j));
        }
    }
    for j in 0..n {
        s.ptr[j + 1] += s.ptr[j];
    }
    if im.iter().any(|x| *x != 0.0) {
        s.im = Some(im);
    }
    s.compact()
}
impl Csc {
    /// Drop stored zeros.
    fn compact(mut self) -> Csc {
        let zero = |k: usize, s: &Csc| s.re[k] == 0.0 && s.im.as_ref().map_or(true, |v| v[k] == 0.0);
        if (0..self.re.len()).any(|k| zero(k, &self)) {
            let mut ptr = vec![0; self.n + 1];
            let mut keep = vec![];
            for j in 0..self.n {
                keep.extend((self.ptr[j]..self.ptr[j + 1]).filter(|k| !zero(*k, &self)));
                ptr[j + 1] = keep.len();
            }
            self.row = keep.iter().map(|k| self.row[*k]).collect();
            self.re = keep.iter().map(|k| self.re[*k]).collect();
            self.im = self.im.as_ref().map(|v| keep.iter().map(|k| v[*k]).collect());
            self.ptr = ptr;
        }
        if self.im.as_ref().is_some_and(|v| v.iter().all(|x| *x == 0.0)) {
            self.im = None;
        }
        self
    }
    pub fn entries(&self) -> Vec<Entry> {
        (0..self.n).flat_map(|j| (self.ptr[j]..self.ptr[j + 1]).map(move |k| (self.row[k], j, self.re[k], self.im.as_ref().map_or(0.0, |v| v[k])))).collect()
    }
    fn at(&self, i: usize, j: usize) -> (f64, f64) {
        match self.row[self.ptr[j]..self.ptr[j + 1]].binary_search(&i) {
            Ok(k) => {
                let k = k + self.ptr[j];
                (self.re[k], self.im.as_ref().map_or(0.0, |v| v[k]))
            }
            Err(_) => (0.0, 0.0),
        }
    }
    fn from_full(t: &Tensor) -> Csc {
        let (m, n) = (t.rows(), t.cols());
        let mut s = Csc::zeros(m, n);
        s.logical = t.class == Class::Logical;
        let mut im = vec![];
        for j in 0..n {
            for i in 0..m {
                let k = i + j * m;
                if t.re[k] != 0.0 || t.imag(k) != 0.0 {
                    s.row.push(i);
                    s.re.push(t.re[k]);
                    im.push(t.imag(k));
                }
            }
            s.ptr[j + 1] = s.row.len();
        }
        if t.im.is_some() {
            s.im = Some(im);
        }
        s
    }
    fn with_values(&self, re: Vec<f64>, im: Option<Vec<f64>>, logical: bool) -> Csc {
        Csc { re, im, logical, ..self.clone() }.compact()
    }
    /// `self * x` for a real or complex full matrix.
    fn mul_full(&self, x: &Tensor) -> Tensor {
        let (p, q) = (self.m, x.cols());
        let cplx = self.im.is_some() || x.im.is_some();
        let mut re = vec![0.0; p * q];
        let mut im = vec![0.0; if cplx { p * q } else { 0 }];
        for c in 0..q {
            for j in 0..self.n {
                let (a, b) = (x.re[j + c * self.n], x.imag(j + c * self.n));
                if a == 0.0 && b == 0.0 {
                    continue;
                }
                for k in self.ptr[j]..self.ptr[j + 1] {
                    let r = self.row[k] + c * p;
                    if cplx {
                        let (u, v) = (self.re[k], self.im.as_ref().map_or(0.0, |v| v[k]));
                        re[r] += u * a - v * b;
                        im[r] += u * b + v * a;
                    } else {
                        re[r] += self.re[k] * a;
                    }
                }
            }
        }
        if cplx { Tensor::complex(vec![p, q], re, im) } else { Tensor::new(vec![p, q], re) }
    }
    fn mul(&self, b: &Csc) -> Csc {
        let mut e = vec![];
        let (mut re, mut im, mut mark) = (vec![0.0; self.m], vec![0.0; self.m], vec![usize::MAX; self.m]);
        for j in 0..b.n {
            let mut used = vec![];
            for q in b.ptr[j]..b.ptr[j + 1] {
                let (x, y) = (b.re[q], b.im.as_ref().map_or(0.0, |v| v[q]));
                let c = b.row[q];
                for k in self.ptr[c]..self.ptr[c + 1] {
                    let r = self.row[k];
                    if mark[r] != j {
                        mark[r] = j;
                        re[r] = 0.0;
                        im[r] = 0.0;
                        used.push(r);
                    }
                    let (u, v) = (self.re[k], self.im.as_ref().map_or(0.0, |v| v[k]));
                    re[r] += u * x - v * y;
                    im[r] += u * y + v * x;
                }
            }
            e.extend(used.into_iter().map(|r| (r, j, re[r], im[r])));
        }
        from_entries(self.m, b.n, e, false)
    }
    /// Fill-reducing order: reverse Cuthill-McKee on the pattern of A + A'.
    pub fn rcm(&self) -> Vec<usize> {
        let n = self.n;
        let mut adj: Vec<Vec<usize>> = vec![vec![]; n];
        for (i, j, ..) in self.entries() {
            if i != j {
                adj[i].push(j);
                adj[j].push(i);
            }
        }
        adj.iter_mut().for_each(|a| {
            a.sort_unstable();
            a.dedup();
        });
        let deg: Vec<usize> = adj.iter().map(|a| a.len()).collect();
        let mut starts: Vec<usize> = (0..n).collect();
        starts.sort_by_key(|i| deg[*i]);
        let mut seen = vec![false; n];
        let mut out = Vec::with_capacity(n);
        for s in starts {
            if seen[s] {
                continue;
            }
            seen[s] = true;
            let mut head = out.len();
            out.push(s);
            while head < out.len() {
                let mut next: Vec<usize> = adj[out[head]].iter().copied().filter(|x| !seen[*x]).collect();
                next.sort_by_key(|x| deg[*x]);
                next.iter().for_each(|x| seen[*x] = true);
                out.extend(next);
                head += 1;
            }
        }
        out.reverse();
        out
    }
    /// Solve A x = b by a left-looking sparse LU with threshold pivoting.
    /// None when the matrix is singular.
    fn solve(&self, b: &Tensor) -> Option<Tensor> {
        let n = self.n;
        let q = self.rcm();
        // Columns of L (unit diagonal left out) and U, L in original row numbers.
        let mut l: Vec<Vec<(usize, f64)>> = Vec::with_capacity(n);
        let mut u: Vec<Vec<(usize, f64)>> = Vec::with_capacity(n);
        let mut diag = Vec::with_capacity(n);
        let mut pinv = vec![usize::MAX; n];
        let mut p = vec![0; n];
        let mut x = vec![0.0; n];
        let mut mark = vec![usize::MAX; n];
        for k in 0..n {
            let col = q[k];
            // Rows reached from the pattern of the column, in topological order.
            let mut topo = vec![];
            for t in self.ptr[col]..self.ptr[col + 1] {
                let r = self.row[t];
                if mark[r] == k {
                    continue;
                }
                mark[r] = k;
                let mut stack = vec![(r, 0usize)];
                while let Some((r, at)) = stack.pop() {
                    let kids: &[(usize, f64)] = if pinv[r] == usize::MAX { &[] } else { &l[pinv[r]] };
                    let mut at = at;
                    let mut deeper = None;
                    while at < kids.len() {
                        let c = kids[at].0;
                        at += 1;
                        if mark[c] != k {
                            mark[c] = k;
                            deeper = Some(c);
                            break;
                        }
                    }
                    match deeper {
                        Some(c) => {
                            stack.push((r, at));
                            stack.push((c, 0));
                        }
                        None => topo.push(r),
                    }
                }
            }
            topo.iter().for_each(|r| x[*r] = 0.0);
            for t in self.ptr[col]..self.ptr[col + 1] {
                x[self.row[t]] = self.re[t];
            }
            let mut uc = vec![];
            for &r in topo.iter().rev() {
                let c = pinv[r];
                if c == usize::MAX {
                    continue;
                }
                let v = x[r];
                uc.push((c, v));
                if v != 0.0 {
                    for (i, w) in &l[c] {
                        x[*i] -= w * v;
                    }
                }
            }
            let (mut best, mut piv) = (0.0, usize::MAX);
            for &r in &topo {
                if pinv[r] == usize::MAX && x[r].abs() > best {
                    best = x[r].abs();
                    piv = r;
                }
            }
            if piv == usize::MAX || !best.is_finite() {
                return None;
            }
            // Prefer the diagonal when it is large enough: it keeps the band.
            if mark[col] == k && pinv[col] == usize::MAX && x[col].abs() >= 0.1 * best {
                piv = col;
            }
            let d = x[piv];
            pinv[piv] = k;
            p[k] = piv;
            diag.push(d);
            l.push(topo.iter().filter(|r| pinv[**r] == usize::MAX && x[**r] != 0.0).map(|r| (*r, x[*r] / d)).collect());
            u.push(uc);
        }
        let big = diag.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        if diag.iter().any(|d| d.abs() < big * f64::EPSILON * 1e-3) {
            return None;
        }
        let c = b.cols();
        let mut out = vec![0.0; n * c];
        for r in 0..c {
            let mut y = b.re[r * n..(r + 1) * n].to_vec();
            for k in 0..n {
                let v = y[p[k]];
                if v != 0.0 {
                    l[k].iter().for_each(|(i, w)| y[*i] -= w * v);
                }
            }
            let mut z: Vec<f64> = p.iter().map(|i| y[*i]).collect();
            for k in (0..n).rev() {
                z[k] /= diag[k];
                let v = z[k];
                u[k].iter().for_each(|(i, w)| z[*i] -= w * v);
            }
            for k in 0..n {
                out[q[k] + r * n] = z[k];
            }
        }
        Some(Tensor::new(b.dims.clone(), out))
    }
}

pub fn from_value(v: &Value) -> R<Value> {
    match v {
        Value::Sparse(_) => Ok(v.clone()),
        Value::Num(t) if t.dims.len() == 2 && matches!(t.class, Class::Double | Class::Logical | Class::Char | Class::Single) => Ok(Csc::from_full(t).into()),
        Value::Num(t) if t.dims.len() == 2 => err(format!("Undefined function 'sparse' for input arguments of type '{}'.", t.class.name())),
        Value::Num(_) => err("Inputs must be 2-D."),
        v => err(format!("Undefined function 'sparse' for input arguments of type '{}'.", v.class_name())),
    }
}
pub fn to_full(v: Value) -> R<Value> {
    Ok(match v {
        Value::Sparse(s) => s.full()?.into(),
        v => v,
    })
}
pub fn transpose(s: &Csc, conj: bool) -> Csc {
    from_entries(s.n, s.m, s.entries().into_iter().map(|(i, j, a, b)| (j, i, a, if conj { -b } else { b })).collect(), s.logical)
}

pub fn index(s: &Csc, args: &[Value]) -> R<Value> {
    let bad = |p: usize, n: usize| err_id("MATLAB:badsubscript", format!("Index in position {p} exceeds array bounds. Index must not exceed {n}."));
    let idx = to_idxs(args)?;
    let list = |i: &Idx, n: usize| match i {
        Idx::Colon => (0..n).collect::<Vec<_>>(),
        Idx::List(v, _) => v.clone(),
    };
    match &idx[..] {
        [] => Ok(s.clone().into()),
        [Idx::Colon] => Ok(from_entries(s.m * s.n, 1, s.entries().into_iter().map(|(i, j, a, b)| (i + j * s.m, 0, a, b)).collect(), s.logical).into()),
        [Idx::List(v, d)] => {
            let n = s.m * s.n;
            if v.iter().any(|x| *x >= n) {
                return err_id("MATLAB:badsubscript", format!("Index exceeds the number of array elements. Index must not exceed {n}."));
            }
            let d = if (s.m == 1 || s.n == 1) && n != 1 && is_vector(d) { if s.m == 1 { vec![1, v.len()] } else { vec![v.len(), 1] } } else { d.clone() };
            let r = d[0].max(1);
            let e = v.iter().enumerate().map(|(k, p)| {
                let (a, b) = s.at(p % s.m, p / s.m);
                (k % r, k / r, a, b)
            });
            Ok(from_entries(d[0], d[1..].iter().product(), e.collect(), s.logical).into())
        }
        [i, j] => {
            let (r, c) = (list(i, s.m), list(j, s.n));
            if r.iter().any(|x| *x >= s.m) {
                return bad(1, s.m);
            }
            if c.iter().any(|x| *x >= s.n) {
                return bad(2, s.n);
            }
            let mut e = vec![];
            if r.len() <= 4 {
                for (q, j) in c.iter().enumerate() {
                    for (p, i) in r.iter().enumerate() {
                        let (a, b) = s.at(*i, *j);
                        e.push((p, q, a, b));
                    }
                }
            } else {
                let mut to: Vec<Vec<usize>> = vec![vec![]; s.m];
                r.iter().enumerate().for_each(|(p, i)| to[*i].push(p));
                for (q, j) in c.iter().enumerate() {
                    for k in s.ptr[*j]..s.ptr[*j + 1] {
                        for p in &to[s.row[k]] {
                            e.push((*p, q, s.re[k], s.im.as_ref().map_or(0.0, |v| v[k])));
                        }
                    }
                }
            }
            Ok(from_entries(r.len(), c.len(), e, s.logical).into())
        }
        _ => err("Sparse matrices have two dimensions."),
    }
}
pub fn assign(s: &Csc, args: &[Value], rhs: &Value) -> R<Csc> {
    let idx = to_idxs(args)?;
    let rhs = to_full(rhs.clone())?;
    let r = rhs.tensor()?;
    let val = |k: usize| if r.re.len() == 1 { (r.re[0], r.imag(0)) } else { (r.re[k], r.imag(k)) };
    let mut e = s.entries();
    let (mut m, mut n) = (s.m, s.n);
    let wrong = || err_id("MATLAB:subsassigndimmismatch", "Unable to perform assignment because the size of the left side and the size of the right side do not match.");
    match &idx[..] {
        [i] => {
            let v: Vec<usize> = match i {
                Idx::Colon => (0..m * n).collect(),
                Idx::List(v, _) => v.clone(),
            };
            if r.re.len() != 1 && r.re.len() != v.len() {
                return wrong();
            }
            let top = v.iter().max().map_or(0, |x| x + 1);
            if top > m * n {
                if m <= 1 {
                    (m, n) = (1, top);
                } else if n == 1 {
                    m = top;
                } else {
                    return err("Attempt to grow array along ambiguous dimension.");
                }
            }
            let set: std::collections::HashMap<usize, usize> = v.iter().enumerate().map(|(k, p)| (*p, k)).collect();
            e.retain(|x| !set.contains_key(&(x.0 + x.1 * m)));
            e.extend(set.iter().map(|(p, k)| (p % m, p / m, val(*k).0, val(*k).1)));
        }
        [i, j] => {
            let list = |i: &Idx, n: usize, want: usize| match i {
                Idx::Colon if n == 0 => (0..want).collect::<Vec<_>>(),
                Idx::Colon => (0..n).collect(),
                Idx::List(v, _) => v.clone(),
            };
            let (rows, cols) = (list(i, m, r.rows()), list(j, n, r.cols()));
            if r.re.len() != 1 && r.re.len() != rows.len() * cols.len() {
                return wrong();
            }
            m = m.max(rows.iter().max().map_or(0, |x| x + 1));
            n = n.max(cols.iter().max().map_or(0, |x| x + 1));
            let (mut a, mut b) = (vec![false; m], vec![false; n]);
            rows.iter().for_each(|i| a[*i] = true);
            cols.iter().for_each(|j| b[*j] = true);
            e.retain(|x| !(a[x.0] && b[x.1]));
            let mut new = std::collections::BTreeMap::new();
            for (q, j) in cols.iter().enumerate() {
                for (p, i) in rows.iter().enumerate() {
                    let v = val(p + q * rows.len());
                    if v != (0.0, 0.0) {
                        new.insert((*j, *i), v);
                    } else {
                        new.remove(&(*j, *i));
                    }
                }
            }
            e.extend(new.into_iter().map(|((j, i), v)| (i, j, v.0, v.1)));
        }
        _ => return err("Sparse matrices have two dimensions."),
    }
    Ok(from_entries(m, n, e, s.logical && rhs.is_logical()))
}
pub fn concat(dim: usize, items: &[Value]) -> R<Value> {
    if dim > 1 {
        return err("Sparse matrices have two dimensions.");
    }
    let parts: Vec<Rc<Csc>> = items.iter().filter(|v| v.dims() != [0, 0]).map(|v| from_value(v).map(|v| if let Value::Sparse(s) = v { s } else { unreachable!() })).collect::<R<_>>()?;
    let Some(f) = parts.first() else { return Ok(Csc::zeros(0, 0).into()) };
    let (mut m, mut n, mut e) = (0, 0, vec![]);
    for p in &parts {
        if if dim == 0 { p.n != f.n } else { p.m != f.m } {
            return err_id("MATLAB:catenate:dimensionMismatch", "Dimensions of arrays being concatenated are not consistent.");
        }
        let (a, b) = if dim == 0 { (m, 0) } else { (0, n) };
        e.extend(p.entries().into_iter().map(|(i, j, x, y)| (i + a, j + b, x, y)));
        if dim == 0 {
            m += p.m;
            n = p.n;
        } else {
            n += p.n;
            m = p.m;
        }
    }
    Ok(from_entries(m, n, e, parts.iter().all(|p| p.logical)).into())
}

pub fn binary(op: BinOp, a: &Value, b: &Value) -> R<Value> {
    use BinOp::*;
    let scalar = |v: &Value| v.numel() == 1;
    let full = |v: &Value| to_full(v.clone());
    match op {
        MatMul if !scalar(a) && !scalar(b) => {
            let (d, f) = (a.dims(), b.dims());
            if d[1] != f[0] {
                return err_id("MATLAB:innerdim", "Incorrect dimensions for matrix multiplication. Check that the number of columns in the first matrix matches the number of rows in the second matrix. To operate on each element of the matrix individually, use TIMES (.*) for elementwise multiplication.");
            }
            return Ok(match (a, b) {
                (Value::Sparse(x), Value::Sparse(y)) => x.mul(y).into(),
                (Value::Sparse(x), y) => x.mul_full(y.tensor()?).into(),
                (x, Value::Sparse(y)) => {
                    // (y' * x')'
                    let t = transpose(y, false).mul_full(&ops::transpose_t(x.tensor()?, false));
                    ops::transpose_t(&t, false).into()
                }
                _ => unreachable!(),
            });
        }
        MatMul => return binary(Mul, a, b),
        MatDiv if scalar(b) => return binary(Div, a, b),
        MatLDiv if scalar(a) => return binary(Div, b, a),
        LDiv => return binary(Div, b, a),
        MatDiv => {
            let r = binary(MatLDiv, &ops::transpose(b, false)?, &ops::transpose(a, false)?)?;
            return ops::transpose(&r, false);
        }
        MatLDiv => {
            let y = full(b)?;
            let t = y.tensor()?;
            if let Value::Sparse(s) = a {
                if s.m == s.n && t.rows() == s.n && t.im.is_none() && s.im.is_none() {
                    if let Some(x) = s.solve(t) {
                        return if matches!(b, Value::Sparse(_)) { from_value(&x.into()) } else { Ok(x.into()) };
                    }
                    if s.n > 3000 {
                        crate::linalg::WARN.with(|w| *w.borrow_mut() = Some("Matrix is singular to working precision.".into()));
                        return Ok(t.map(|_| f64::INFINITY).into());
                    }
                }
            }
            return ops::binary(MatLDiv, &full(a)?, &y);
        }
        MatPow => {
            let p = b.scalar()?;
            if let (Value::Sparse(s), true) = (a, p >= 1.0 && p.fract() == 0.0 && p < 1e6 && a.dims()[0] == a.dims()[1]) {
                let (mut base, mut r, mut k) = ((**s).clone(), None::<Csc>, p as u64);
                while k > 0 {
                    if k & 1 == 1 {
                        r = Some(r.map_or_else(|| base.clone(), |r| r.mul(&base)));
                    }
                    k >>= 1;
                    if k > 0 {
                        base = base.mul(&base);
                    }
                }
                return Ok(r.unwrap().into());
            }
            return from_value(&ops::binary(MatPow, &full(a)?, &full(b)?)?);
        }
        _ => {}
    }
    // Elementwise with a scalar that keeps zeros where they are.
    let zero: Value = 0.0.into();
    if let (Value::Sparse(s), true) = (a, scalar(b) && !scalar(a)) {
        let c = full(b)?;
        if ops::binary(op, &zero, &c)?.scalar()? == 0.0 {
            return apply(s, |v| ops::binary(op, &v, &c));
        }
    }
    if let (Value::Sparse(s), true) = (b, scalar(a) && !scalar(b)) {
        let c = full(a)?;
        if ops::binary(op, &c, &zero)?.scalar()? == 0.0 {
            return apply(s, |v| ops::binary(op, &c, &v));
        }
    }
    if let (Value::Sparse(x), Value::Sparse(y)) = (a, b) {
        if (x.m, x.n) == (y.m, y.n) && ops::binary(op, &zero, &zero)?.scalar()? == 0.0 {
            // Merge the two patterns and work on the stored values only.
            let (mut at, mut u, mut v) = (vec![], (vec![], vec![]), (vec![], vec![]));
            let (p, q) = (x.entries(), y.entries());
            let (mut i, mut j) = (0, 0);
            while i < p.len() || j < q.len() {
                let kp = p.get(i).map_or((usize::MAX, 0), |e| (e.1, e.0));
                let kq = q.get(j).map_or((usize::MAX, 0), |e| (e.1, e.0));
                let k = kp.min(kq);
                let g = |hit: bool, e: Option<&Entry>| if hit { (e.unwrap().2, e.unwrap().3) } else { (0.0, 0.0) };
                let (c, d) = (g(kp == k, p.get(i)), g(kq == k, q.get(j)));
                at.push(k);
                u.0.push(c.0);
                u.1.push(c.1);
                v.0.push(d.0);
                v.1.push(d.1);
                i += (kp == k) as usize;
                j += (kq == k) as usize;
            }
            let t = |(r, i): (Vec<f64>, Vec<f64>)| Value::from(Tensor::complex(vec![r.len(), 1], r, i));
            let r = ops::binary(op, &t(u), &t(v))?;
            let r = r.tensor()?;
            return Ok(from_entries(x.m, x.n, at.iter().enumerate().map(|(k, c)| (c.1, c.0, r.re[k], r.imag(k))).collect(), r.class == Class::Logical).into());
        }
    }
    if let (Mul, Value::Sparse(s), Value::Num(t)) | (Mul, Value::Num(t), Value::Sparse(s)) = (op, a, b) {
        if t.dims == [s.m, s.n] {
            let w: Vec<usize> = (0..s.n).flat_map(|j| (s.ptr[j]..s.ptr[j + 1]).map(move |k| (j, k))).map(|(j, k)| s.row[k] + j * s.m).collect();
            let o = crate::index::take(&Value::Num(t.clone()), &w, vec![w.len(), 1]);
            return apply(s, |v| ops::binary(Mul, &v, &o));
        }
    }
    let r = ops::binary(op, &full(a)?, &full(b)?)?;
    let keep = matches!((a, b), (Value::Sparse(_), Value::Sparse(_))) || matches!(op, Mul | And | Eq | Ne | Lt | Le | Gt | Ge | Or) || matches!((op, a), (Div, Value::Sparse(_)));
    if keep { from_value(&r) } else { Ok(r) }
}
/// Apply `f` to the stored values, given as a column.
fn apply(s: &Csc, f: impl Fn(Value) -> R<Value>) -> R<Value> {
    let k = s.re.len();
    let v = Tensor { dims: vec![k, 1], re: s.re.clone(), im: s.im.clone(), class: if s.logical { Class::Logical } else { Class::Double } };
    let r = f(v.into())?;
    let r = r.tensor()?;
    Ok(s.with_values(r.re.clone(), r.im.clone(), r.class == Class::Logical).into())
}

/// Built-ins that take sparse arguments as they are.
pub fn aware(n: &str) -> bool {
    matches!(
        n,
        "sparse" | "full" | "class" | "isa" | "size" | "numel" | "length" | "ndims" | "isempty" | "issparse" | "isnumeric" | "isfloat" | "islogical" | "isreal" | "isequal" | "isequaln" | "disp" | "display" | "rows" | "columns" | "height" | "width"
            | "ismatrix" | "isvector" | "isscalar" | "issquare" | "isrow" | "iscolumn" | "struct" | "deal" | "feval" | "cellfun" | "arrayfun" | "containers.Map" | "horzcat" | "vertcat" | "cat" | "ischar" | "iscell" | "isstruct" | "isstring" | "isobject"
            | "isa_function" | "is_function_handle" | "setfield" | "isfield" | "assignin" | "tic" | "toc" | "find" | "nnz" | "validateattributes" | "mtimes" | "plus" | "minus" | "times" | "rdivide" | "mldivide" | "mrdivide" | "transpose" | "ctranspose" | "isinteger"
    )
}
/// Sparse versions of ordinary functions.
pub fn function(it: &mut Interp, n: &str, a: &[Value], nargout: usize) -> R<Option<Vec<Value>>> {
    let Some(Value::Sparse(s)) = a.first() else {
        if n == "kron" && a.len() == 2 {
            return function(it, n, &[from_value(&a[0])?, a[1].clone()], nargout);
        }
        return Ok(None);
    };
    let one = |c: Csc| Ok(Some(vec![Value::from(c)]));
    let dim = |i: usize| -> R<usize> { a.get(i).map_or(Ok(if s.m == 1 { 1 } else { 0 }), |v| Ok(v.scalar()? as usize - 1)) };
    match n {
        "abs" | "sqrt" | "sin" | "tan" | "asin" | "atan" | "sinh" | "tanh" | "real" | "imag" | "conj" | "round" | "floor" | "ceil" | "fix" | "sign" | "expm1" | "log1p" | "double" | "logical" if a.len() == 1 => {
            let k = s.re.len();
            let v = Tensor { dims: vec![k, 1], re: s.re.clone(), im: s.im.clone(), class: Class::Double };
            let r = it.call_builtin(n, vec![v.into()], 1)?;
            let r = r[0].tensor()?;
            one(s.with_values(r.re.clone(), r.im.clone(), n == "logical"))
        }
        "sum" if a.len() <= 2 => {
            let d = dim(1)?;
            let e = s.entries().into_iter().map(|(i, j, x, y)| if d == 0 { (0, j, x, y) } else { (i, 0, x, y) }).collect();
            one(if d == 0 { from_entries(1, s.n, e, false) } else { from_entries(s.m, 1, e, false) })
        }
        "any" if a.len() <= 2 => {
            let d = dim(1)?;
            let e = s.entries().into_iter().map(|(i, j, ..)| if d == 0 { (0, j, 1.0, 0.0) } else { (i, 0, 1.0, 0.0) }).collect();
            one(if d == 0 { from_entries(1, s.n, e, true) } else { from_entries(s.m, 1, e, true) })
        }
        "tril" | "triu" => {
            let k = a.get(1).map_or(Ok(0.0), |v| v.scalar())? as i64;
            let low = n == "tril";
            one(from_entries(s.m, s.n, s.entries().into_iter().filter(|(i, j, ..)| { let d = *j as i64 - *i as i64; if low { d <= k } else { d >= k } }).collect(), s.logical))
        }
        "diag" => {
            let k = a.get(1).map_or(Ok(0.0), |v| v.scalar())? as i64;
            let (up, down) = (k.max(0) as usize, (-k).max(0) as usize);
            if s.m == 1 || s.n == 1 {
                let l = s.m.max(s.n) + up + down;
                return one(from_entries(l, l, s.entries().into_iter().map(|(i, j, x, y)| (i + j + down, i + j + up, x, y)).collect(), s.logical));
            }
            let l = s.m.saturating_sub(down).min(s.n.saturating_sub(up));
            one(from_entries(l, 1, s.entries().into_iter().filter(|(i, j, ..)| *j as i64 - *i as i64 == k).map(|(i, j, x, y)| (i.min(j), 0, x, y)).collect(), s.logical))
        }
        "trace" => Ok(Some(vec![s.entries().iter().filter(|e| e.0 == e.1).map(|e| e.2).sum::<f64>().into()])),
        "kron" => {
            let Value::Sparse(b) = from_value(&a[1])? else { unreachable!() };
            let eb = b.entries();
            let e = s.entries().into_iter().flat_map(|(i, j, x, y)| { let b = &b; eb.iter().map(move |(k, l, u, v)| (i * b.m + k, j * b.n + l, x * u - y * v, x * v + y * u)) }).collect();
            one(from_entries(s.m * b.m, s.n * b.n, e, false))
        }
        "norm" if a.get(1).is_some_and(|v| v.scalar().is_ok_and(|x| x == 1.0 || x.is_infinite()) || v.str_opt().is_some()) && s.im.is_none() => {
            let (mut c, mut r) = (vec![0.0; s.n], vec![0.0; s.m]);
            for (i, j, x, _) in s.entries() {
                c[j] += x.abs();
                r[i] += x.abs();
            }
            let max = |v: Vec<f64>| v.into_iter().fold(0.0f64, f64::max);
            Ok(Some(vec![match a[1].str_opt().as_deref() {
                Some("fro") => s.re.iter().map(|x| x * x).sum::<f64>().sqrt(),
                Some(_) => max(r),
                None if a[1].scalar()? == 1.0 => max(c),
                None => max(r),
            }
            .into()]))
        }
        "nnz" => Ok(Some(vec![(s.re.len() as f64).into()])),
        "nzmax" => Ok(Some(vec![(s.re.len().max(1) as f64).into()])),
        "nonzeros" => {
            let k = s.re.len();
            Ok(Some(vec![Tensor { dims: vec![k, 1], re: s.re.clone(), im: s.im.clone(), class: if s.logical { Class::Logical } else { Class::Double } }.into()]))
        }
        "find" if a.len() == 1 => {
            let e = s.entries();
            let col = |v: Vec<f64>| -> Value { if s.m == 1 { Tensor::row(v) } else { Tensor::col(v) }.into() };
            if nargout < 2 {
                return Ok(Some(vec![col(e.iter().map(|e| (e.0 + e.1 * s.m + 1) as f64).collect())]));
            }
            let v = Tensor { dims: vec![e.len(), 1], re: s.re.clone(), im: s.im.clone(), class: if s.logical { Class::Logical } else { Class::Double } };
            let v = if s.m == 1 { v.reshape(vec![1, e.len()]) } else { v };
            Ok(Some(vec![col(e.iter().map(|e| e.0 as f64 + 1.0).collect()), col(e.iter().map(|e| e.1 as f64 + 1.0).collect()), v.into()]))
        }
        "spones" => one(s.with_values(vec![1.0; s.re.len()], None, false)),
        "symrcm" | "colamd" | "symamd" | "amd" | "colperm" => Ok(Some(vec![Tensor::row(s.rcm().iter().map(|x| *x as f64 + 1.0).collect()).into()])),
        "reshape" => {
            let d = crate::builtins::size_args(&a[1..])?;
            if d.len() != 2 || d[0] * d[1] != s.m * s.n {
                return err("Number of elements must not change. Use [] as one of the size inputs to automatically calculate the appropriate size for that dimension.");
            }
            one(from_entries(d[0], d[1], s.entries().into_iter().map(|(i, j, x, y)| { let p = i + j * s.m; (p % d[0], p / d[0], x, y) }).collect(), s.logical))
        }
        // Computed on the full matrix, but the result stays sparse.
        "cumsum" | "prod" | "max" | "min" | "all" | "lu" | "chol" | "qr" | "inv" | "repmat" | "flipud" | "fliplr" | "circshift" | "permute" | "mod" | "rem" => {
            let v = a.iter().cloned().map(to_full).collect::<R<Vec<_>>>()?;
            let r = it.call_builtin(n, v, nargout)?;
            Ok(Some(r.into_iter().enumerate().map(|(i, v)| if i == 1 && matches!(n, "max" | "min" | "chol") { Ok(v) } else { from_value(&v) }).collect::<R<_>>()?))
        }
        _ => Ok(None),
    }
}
/// `sparse(i, j, v, m, n)` and its shorter forms.
pub fn build(a: &[Value]) -> R<Value> {
    match a.len() {
        1 => from_value(&a[0]),
        2 => Ok(Csc::zeros(a[0].index_size()?, a[1].index_size()?).into()),
        _ => {
            let a: Vec<Value> = a.iter().cloned().map(to_full).collect::<R<_>>()?;
            let (i, j, v) = (a[0].tensor()?, a[1].tensor()?, a[2].tensor()?);
            let n = i.re.len().max(j.re.len()).max(v.re.len());
            for t in [i, j, v] {
                if t.re.len() != 1 && t.re.len() != n {
                    return err("Vectors must be the same length.");
                }
            }
            let at = |t: &Tensor, k: usize| t.re[if t.re.len() == 1 { 0 } else { k }];
            let mut e = Vec::with_capacity(n);
            for k in 0..n {
                let (p, q) = (at(i, k), at(j, k));
                if p < 1.0 || q < 1.0 || p.fract() != 0.0 || q.fract() != 0.0 {
                    return err("Index into matrix must be positive.");
                }
                e.push((p as usize - 1, q as usize - 1, at(v, k), v.imag(if v.re.len() == 1 { 0 } else { k })));
            }
            let top = |f: fn(&Entry) -> usize| e.iter().map(f).max().map_or(0, |x| x + 1);
            let (m, w) = (top(|e| e.0), top(|e| e.1));
            let (rows, cols) = (a.get(3).map_or(Ok(m), |v| v.index_size())?, a.get(4).map_or(Ok(w), |v| v.index_size())?);
            if m > rows || w > cols {
                return err("Index exceeds matrix dimensions.");
            }
            Ok(from_entries(rows, cols, e, v.class == Class::Logical).into())
        }
    }
}
pub fn text(s: &Csc) -> String {
    if s.re.is_empty() {
        return format!("   All zero sparse: {}×{}\n", s.m, s.n);
    }
    let e = s.entries();
    let at: Vec<String> = e.iter().map(|e| format!("({},{})", e.0 + 1, e.1 + 1)).collect();
    let w = at.iter().map(|x| x.len()).max().unwrap() + 2;
    let v = Tensor { dims: vec![e.len(), 1], re: s.re.clone(), im: s.im.clone(), class: if s.logical { Class::Logical } else { Class::Double } };
    let body = crate::format::disp(&v.into(), &Default::default());
    let lines: Vec<&str> = body.lines().filter(|l| !l.is_empty()).collect();
    // A common scale factor comes first.
    let head = lines.len() - e.len();
    let mut o: String = lines[..head].iter().map(|l| format!("{l}\n")).collect();
    for (a, l) in at.iter().zip(&lines[head..]) {
        o += &format!("   {a:<w$}{l}\n");
    }
    o
}
