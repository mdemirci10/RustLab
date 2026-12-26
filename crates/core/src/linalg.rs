//! Dense linear algebra on column-major tensors.
use crate::ops::{cdiv, cmul, cpow, csqrt, transpose_t, C};
use crate::value::*;

const EPS: f64 = f64::EPSILON;

fn out_class(a: &Tensor, b: &Tensor) -> Class {
    if a.class == Class::Single || b.class == Class::Single { Class::Single } else { Class::Double }
}
pub fn need_2d(a: &Tensor) -> R<()> {
    if a.dims.len() > 2 { err("Input must be 2-D.") } else { Ok(()) }
}
pub fn need_square(a: &Tensor) -> R<usize> {
    need_2d(a)?;
    if a.dims[0] != a.dims[1] { err_id("MATLAB:square", "Matrix must be square.") } else { Ok(a.dims[0]) }
}
pub fn eye(n: usize) -> Tensor {
    let mut t = Tensor::zeros(&[n, n]);
    (0..n).for_each(|i| t.re[i * n + i] = 1.0);
    t
}

pub fn matmul(a: &Tensor, b: &Tensor) -> R<Tensor> {
    if a.dims.len() > 2 || b.dims.len() > 2 || a.dims[1] != b.dims[0] {
        return err_id(
            "MATLAB:innerdim",
            "Incorrect dimensions for matrix multiplication. Check that the number of columns in the first matrix matches the number of rows in the second matrix. To operate on each element of the matrix individually, use TIMES (.*) for elementwise multiplication.",
        );
    }
    if (a.class.is_int() || b.class.is_int()) && !(a.is_scalar() || b.is_scalar()) {
        return err("Integer matrix multiplication requires one operand to be a scalar.");
    }
    let (m, k, n) = (a.dims[0], a.dims[1], b.dims[1]);
    let mul = |x: &[f64], y: &[f64]| {
        let mut o = vec![0.0; m * n];
        for j in 0..n {
            let col = &mut o[j * m..(j + 1) * m];
            for p in 0..k {
                let s = y[p + j * k];
                // Skipping zeros would lose NaN/Inf propagation, so always accumulate.
                for (c, v) in col.iter_mut().zip(&x[p * m..(p + 1) * m]) {
                    *c += v * s;
                }
            }
        }
        o
    };
    let mut r = Tensor::new(vec![m, n], vec![0.0; m * n]);
    match (&a.im, &b.im) {
        (None, None) => r.re = mul(&a.re, &b.re),
        _ => {
            let za = vec![0.0; a.re.len()];
            let zb = vec![0.0; b.re.len()];
            let (ai, bi) = (a.im.as_ref().unwrap_or(&za), b.im.as_ref().unwrap_or(&zb));
            let (rr, ii) = (mul(&a.re, &b.re), mul(ai, bi));
            let (ri, ir) = (mul(&a.re, bi), mul(ai, &b.re));
            r.re = rr.iter().zip(&ii).map(|(x, y)| x - y).collect();
            r.im = Some(ri.iter().zip(&ir).map(|(x, y)| x + y).collect());
            r.simplify();
        }
    }
    Ok(r.fit_class(out_class(a, b)))
}

fn to_c(t: &Tensor) -> Vec<C> {
    (0..t.re.len()).map(|i| (t.re[i], t.imag(i))).collect()
}
fn from_c(dims: Vec<usize>, v: Vec<C>) -> Tensor {
    let (re, im) = v.into_iter().unzip();
    Tensor::complex(dims, re, im)
}
fn cabs(a: C) -> f64 {
    a.0.hypot(a.1)
}
fn csub(a: C, b: C) -> C {
    (a.0 - b.0, a.1 - b.1)
}
fn cadd(a: C, b: C) -> C {
    (a.0 + b.0, a.1 + b.1)
}
fn conj(a: C) -> C {
    (a.0, -a.1)
}

/// Entry type of a factorisation, so that real matrices do not pay for complex arithmetic.
trait Entry: Copy + PartialEq {
    fn load(t: &Tensor) -> Vec<Self>;
    fn store(dims: Vec<usize>, v: Vec<Self>) -> Tensor;
    fn of(re: f64) -> Self;
    fn re(self) -> f64;
    fn im(self) -> f64;
    fn abs(self) -> f64;
    fn conj(self) -> Self;
    fn add(self, o: Self) -> Self;
    fn sub(self, o: Self) -> Self;
    fn mul(self, o: Self) -> Self;
    fn div(self, o: Self) -> Self;
    fn abs2(self) -> f64 {
        self.re() * self.re() + self.im() * self.im()
    }
    fn scale(self, k: f64) -> Self {
        self.mul(Self::of(k))
    }
    /// x / |x|, and 1 for zero.
    fn unit(self) -> Self {
        let a = self.abs();
        if a == 0.0 { Self::of(1.0) } else { self.scale(1.0 / a) }
    }
}
impl Entry for f64 {
    fn load(t: &Tensor) -> Vec<f64> {
        t.re.clone()
    }
    fn store(dims: Vec<usize>, v: Vec<f64>) -> Tensor {
        Tensor::new(dims, v)
    }
    fn of(re: f64) -> f64 {
        re
    }
    fn re(self) -> f64 {
        self
    }
    fn im(self) -> f64 {
        0.0
    }
    fn abs(self) -> f64 {
        f64::abs(self)
    }
    fn conj(self) -> f64 {
        self
    }
    fn add(self, o: f64) -> f64 {
        self + o
    }
    fn sub(self, o: f64) -> f64 {
        self - o
    }
    fn mul(self, o: f64) -> f64 {
        self * o
    }
    fn div(self, o: f64) -> f64 {
        self / o
    }
}
impl Entry for C {
    fn load(t: &Tensor) -> Vec<C> {
        to_c(t)
    }
    fn store(dims: Vec<usize>, v: Vec<C>) -> Tensor {
        from_c(dims, v)
    }
    fn of(re: f64) -> C {
        (re, 0.0)
    }
    fn re(self) -> f64 {
        self.0
    }
    fn im(self) -> f64 {
        self.1
    }
    fn abs(self) -> f64 {
        cabs(self)
    }
    fn conj(self) -> C {
        conj(self)
    }
    fn add(self, o: C) -> C {
        cadd(self, o)
    }
    fn sub(self, o: C) -> C {
        csub(self, o)
    }
    fn mul(self, o: C) -> C {
        cmul(self, o)
    }
    fn div(self, o: C) -> C {
        cdiv(self, o)
    }
    fn scale(self, k: f64) -> C {
        (self.0 * k, self.1 * k)
    }
}
/// Call a generic routine with the entry type that suits the matrix.
macro_rules! typed {
    ($t:expr, $f:ident($($a:expr),*)) => { if $t.im.is_some() { $f::<C>($($a),*) } else { $f::<f64>($($a),*) } };
}
fn dot<T: Entry>(a: &[T], b: &[T]) -> T {
    a.iter().zip(b).fold(T::of(0.0), |s, (x, y)| s.add(x.conj().mul(*y)))
}

/// LU with partial pivoting of an m-by-n matrix (packed), permutation and its sign.
pub fn lu(a: &Tensor) -> (Vec<C>, Vec<usize>, f64) {
    let (m, n) = (a.dims[0], a.cols());
    let mut x = to_c(a);
    let mut p: Vec<usize> = (0..m).collect();
    let mut sign = 1.0;
    for k in 0..m.min(n) {
        let mut piv = k;
        for i in k + 1..m {
            if cabs(x[i + k * m]) > cabs(x[piv + k * m]) {
                piv = i;
            }
        }
        if cabs(x[piv + k * m]) == 0.0 {
            continue;
        }
        if piv != k {
            for j in 0..n {
                x.swap(k + j * m, piv + j * m);
            }
            p.swap(k, piv);
            sign = -sign;
        }
        for i in k + 1..m {
            x[i + k * m] = cdiv(x[i + k * m], x[k + k * m]);
        }
        for j in k + 1..n {
            let u = x[k + j * m];
            if u != (0.0, 0.0) {
                for i in k + 1..m {
                    x[i + j * m] = csub(x[i + j * m], cmul(x[i + k * m], u));
                }
            }
        }
    }
    (x, p, sign)
}
pub fn det(a: &Tensor) -> R<C> {
    let n = need_square(a)?;
    let (x, _, s) = lu(a);
    Ok((0..n).fold((s, 0.0), |d, i| cmul(d, x[i + i * n])))
}
fn norm1(a: &Tensor) -> f64 {
    let m = a.dims[0];
    (0..a.cols()).map(|j| (0..m).map(|i| a.re[i + j * m].hypot(a.imag(i + j * m))).sum::<f64>()).fold(0.0, f64::max)
}
/// Reciprocal condition number in the 1-norm.
pub fn rcond(a: &Tensor) -> R<f64> {
    let n = need_square(a)?;
    if n == 0 {
        return Ok(f64::INFINITY);
    }
    let (x, p, _) = lu(a);
    if (0..n).any(|i| cabs(x[i + i * n]) == 0.0) {
        return Ok(0.0);
    }
    let inv = lu_solve(&x, &p, n, &eye(n));
    Ok(1.0 / (norm1(a) * norm1(&inv)))
}
fn lu_solve(x: &[C], p: &[usize], n: usize, b: &Tensor) -> Tensor {
    let k = b.cols();
    let bc = to_c(b);
    let mut y = vec![(0.0, 0.0); n * k];
    for j in 0..k {
        let c = &mut y[j * n..(j + 1) * n];
        for i in 0..n {
            c[i] = bc[p[i] + j * n];
        }
        for i in 0..n {
            let v = c[i];
            if v != (0.0, 0.0) {
                for r in i + 1..n {
                    c[r] = csub(c[r], cmul(x[r + i * n], v));
                }
            }
        }
        for i in (0..n).rev() {
            c[i] = cdiv(c[i], x[i + i * n]);
            let v = c[i];
            for r in 0..i {
                c[r] = csub(c[r], cmul(x[r + i * n], v));
            }
        }
    }
    from_c(vec![n, k], y)
}

thread_local! {
    /// Warning raised by the last solve/inverse, picked up by the interpreter.
    pub static WARN: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}
fn warn_singular(rc: f64) {
    let m = if rc == 0.0 {
        "Matrix is singular to working precision.".to_string()
    } else if rc < EPS {
        format!("Matrix is close to singular or badly scaled. Results may be inaccurate. RCOND = {}.", crate::format::sprintf("%13.6e", &[crate::format::Arg::Num(rc)]).trim())
    } else {
        return;
    };
    WARN.with(|w| *w.borrow_mut() = Some(m));
}

/// `a \ b`
pub fn solve(a: &Tensor, b: &Tensor) -> R<Tensor> {
    need_2d(a)?;
    need_2d(b)?;
    if a.dims[0] != b.dims[0] {
        return err_id("MATLAB:dimagree", "Matrix dimensions must agree.");
    }
    let cl = out_class(a, b);
    let (m, n) = (a.dims[0], a.dims[1]);
    if m == 0 || n == 0 {
        return Ok(Tensor::zeros(&[n, b.dims[1]]));
    }
    if m == n {
        let (x, p, _) = lu(a);
        warn_singular(rcond(a)?);
        return Ok(lu_solve(&x, &p, n, b).fit_class(cl));
    }
    // Basic least-squares solution from a column-pivoted QR factorisation.
    let (qtb, r, perm) = if a.im.is_some() || b.im.is_some() { householder::<C>(a, true, 0, Some(b)) } else { householder::<f64>(a, true, 0, Some(b)) };
    let k = m.min(n);
    // The diagonal of R is real.
    let tol = m.max(n) as f64 * EPS * r.at(0, 0).abs();
    let rank = (0..k).take_while(|i| r.at(*i, *i).abs() > tol).count();
    if rank < k {
        let t = crate::format::sprintf("%13.6e", &[crate::format::Arg::Num(tol)]);
        WARN.with(|w| *w.borrow_mut() = Some(format!("Rank deficient, rank = {rank}, tol = {t}.")));
    }
    let mut y = if qtb.im.is_some() || r.im.is_some() { back_solve::<C>(&r, &qtb, rank, &perm) } else { back_solve::<f64>(&r, &qtb, rank, &perm) };
    y.simplify();
    Ok(y.fit_class(cl))
}
/// Solve with the leading `rank` columns of the triangle `r` and undo the column order.
fn back_solve<T: Entry>(r: &Tensor, b: &Tensor, rank: usize, perm: &[usize]) -> Tensor {
    let (m, n, nb) = (r.dims[0], r.dims[1], b.dims[1]);
    let (r, b) = (T::load(r), T::load(b));
    let mut x = vec![T::of(0.0); n * nb];
    for j in 0..nb {
        let mut y = b[j * m..j * m + rank].to_vec();
        for i in (0..rank).rev() {
            y[i] = (i + 1..rank).fold(y[i], |s, c| s.sub(r[i + c * m].mul(y[c]))).div(r[i + i * m]);
            x[perm[i] + j * n] = y[i];
        }
    }
    T::store(vec![n, nb], x)
}

pub fn inv(a: &Tensor) -> R<Tensor> {
    let n = need_square(a)?;
    let rc = rcond(a)?;
    if n > 0 {
        warn_singular(rc);
    }
    if rc == 0.0 {
        return Ok(Tensor::new(vec![n, n], vec![f64::INFINITY; n * n]));
    }
    let (x, p, _) = lu(a);
    Ok(lu_solve(&x, &p, n, &eye(n)).fit_class(if a.class == Class::Single { a.class } else { Class::Double }))
}

/// Householder QR (real diagonal in R). With `pivot`, columns are ordered by decreasing norm.
/// The first result is `cols` columns of Q or, with `b`, the product Q'b, which needs no Q.
fn householder<T: Entry>(a: &Tensor, pivot: bool, cols: usize, b: Option<&Tensor>) -> (Tensor, Tensor, Vec<usize>) {
    let (m, n) = (a.dims[0], a.dims[1]);
    let mut r = T::load(a);
    let mut steps: Vec<(usize, Vec<T>, f64, T)> = vec![];
    let mut perm: Vec<usize> = (0..n).collect();
    for k in 0..m.min(n) {
        if pivot {
            let nrm = |j: usize, r: &[T]| r[k + j * m..(j + 1) * m].iter().map(|x| x.abs2()).sum::<f64>();
            let mut best = k;
            let mut bn = nrm(k, &r);
            for j in k + 1..n {
                let v = nrm(j, &r);
                if v > bn * (1.0 + 1e-14) {
                    best = j;
                    bn = v;
                }
            }
            if best != k {
                for i in 0..m {
                    r.swap(i + k * m, i + best * m);
                }
                perm.swap(k, best);
            }
        }
        let mut v = r[k + k * m..(k + 1) * m].to_vec();
        let x = v[0];
        let norm = v.iter().fold(0.0f64, |s, x| s.hypot(x.abs()));
        if norm == 0.0 || x.im() == 0.0 && v[1..].iter().all(|x| x.abs() == 0.0) {
            continue;
        }
        let alpha = if x.abs() == 0.0 { T::of(norm) } else { x.unit().scale(-norm) };
        v[0] = x.sub(alpha);
        let vv: f64 = v.iter().map(|x| x.abs2()).sum();
        r[k * m..].chunks_mut(m.max(1)).for_each(|c| reflect(&v, vv, &mut c[k..]));
        r[k + 1 + k * m..(k + 1) * m].fill(T::of(0.0));
        // Turn the pivot real, with the sign that LAPACK gives it.
        let beta = if x.re() > 0.0 { -norm } else { norm };
        let turn = T::of(beta).div(alpha).unit();
        if turn != T::of(1.0) {
            (k..n).for_each(|j| r[k + j * m] = r[k + j * m].mul(turn));
        }
        r[k + k * m] = T::of(beta);
        steps.push((k, v, vv, turn));
    }
    let q = if let Some(b) = b {
        let mut y = T::load(b);
        for c in y.chunks_mut(m.max(1)) {
            for (k, v, vv, turn) in &steps {
                reflect(v, *vv, &mut c[*k..]);
                c[*k] = c[*k].mul(*turn);
            }
        }
        T::store(b.dims.clone(), y)
    } else {
        let mut q = vec![T::of(0.0); m * cols];
        for (j, c) in q.chunks_mut(m.max(1)).enumerate() {
            c[j] = T::of(1.0);
            for (k, v, vv, turn) in steps.iter().rev() {
                c[*k] = c[*k].mul(turn.conj());
                reflect(v, *vv, &mut c[*k..]);
            }
        }
        T::store(vec![m, cols], q)
    };
    (q, T::store(vec![m, n], r), perm)
}
fn reflect<T: Entry>(v: &[T], vv: f64, x: &mut [T]) {
    let s = dot(v, x).scale(2.0 / vv);
    x.iter_mut().zip(v).for_each(|(x, v)| *x = x.sub(s.mul(*v)));
}
/// Q with `cols` columns, all of R, and the order of the columns.
pub fn qr(a: &Tensor, pivot: bool, cols: usize) -> (Tensor, Tensor, Vec<usize>) {
    typed!(a, householder(a, pivot, cols, None))
}

/// Upper Cholesky factor, or the 1-based index of the failing pivot.
pub fn chol(a: &Tensor) -> R<Result<Tensor, usize>> {
    need_square(a)?;
    Ok(typed!(a, cholesky(a)))
}
fn cholesky<T: Entry>(a: &Tensor) -> Result<Tensor, usize> {
    let n = a.dims[0];
    let a = T::load(a);
    let mut r = vec![T::of(0.0); n * n];
    for j in 0..n {
        for i in 0..=j {
            let v = a[i + j * n].sub(dot(&r[i * n..i * n + i], &r[j * n..j * n + i]));
            if i == j {
                if v.re() <= 0.0 || v.re().is_nan() || a[j + j * n].im() != 0.0 {
                    return Err(j + 1);
                }
                r[i + j * n] = T::of(v.re().sqrt());
            } else {
                r[i + j * n] = v.div(r[i + i * n]);
            }
        }
    }
    Ok(T::store(vec![n, n], r))
}

/// Singular value decomposition A = U S V' by one-sided Jacobi. U is m-by-k, V is n-by-k, k = min(m,n).
pub fn svd(a: &Tensor) -> R<(Tensor, Vec<f64>, Tensor)> {
    need_2d(a)?;
    if a.re.iter().chain(a.im.iter().flatten()).any(|x| !x.is_finite()) {
        return err_id("MATLAB:svd:matrixWithNaNInf", "Input to SVD must not contain NaN or Inf.");
    }
    if a.dims[0] < a.dims[1] {
        let (u, s, v) = svd(&transpose_t(a, true))?;
        return Ok((v, s, u));
    }
    Ok(typed!(a, jacobi_svd(a)))
}
fn jacobi_svd<T: Entry>(a: &Tensor) -> (Tensor, Vec<f64>, Tensor) {
    let (m, n) = (a.dims[0], a.dims[1]);
    let mut u = T::load(a);
    let mut v = T::load(&eye(n));
    for _ in 0..60 {
        let mut off = 0.0f64;
        for p in 0..n {
            for q in p + 1..n {
                let (mut al, mut be, mut ga) = (0.0, 0.0, T::of(0.0));
                for i in 0..m {
                    let (x, y) = (u[i + p * m], u[i + q * m]);
                    al += x.abs2();
                    be += y.abs2();
                    ga = ga.add(x.conj().mul(y));
                }
                let g = ga.abs();
                if g == 0.0 || al == 0.0 || be == 0.0 {
                    continue;
                }
                let rel = g / (al * be).sqrt();
                off = off.max(rel);
                if rel < 1e-16 {
                    continue;
                }
                // Turning column q by the phase of the product makes the rotation real.
                let turn = ga.unit().conj();
                let z = (be - al) / (2.0 * g);
                let t = if z == 0.0 { 1.0 } else { z.signum() / (z.abs() + (1.0 + z * z).sqrt()) };
                let c = 1.0 / (1.0 + t * t).sqrt();
                rotate(&mut u, m, p, q, c, c * t, turn);
                rotate(&mut v, n, p, q, c, c * t, turn);
            }
        }
        if off < 1e-15 {
            break;
        }
    }
    let mut sv: Vec<(f64, usize)> = (0..n).map(|j| (u[j * m..(j + 1) * m].iter().fold(0.0f64, |s, x| s.hypot(x.abs())), j)).collect();
    sv.sort_by(|a, b| b.0.total_cmp(&a.0));
    let smax = sv.first().map_or(0.0, |x| x.0);
    let mut uo: Vec<Vec<T>> = vec![];
    let mut vo = vec![];
    for (s, j) in &sv {
        let c = &u[j * m..(j + 1) * m];
        let keep = *s > smax * 1e-300 && *s > 0.0;
        uo.push(c.iter().map(|x| if keep { x.div(T::of(*s)) } else { T::of(0.0) }).collect());
        vo.extend_from_slice(&v[j * n..(j + 1) * n]);
    }
    // Columns for zero singular values are completed to an orthonormal set.
    for j in 0..n {
        if uo[j].iter().all(|x| x.abs() == 0.0) {
            uo[j] = complete(&uo, m);
        }
    }
    (T::store(vec![m, n], uo.concat()), sv.iter().map(|x| x.0).collect(), T::store(vec![n, n], vo))
}
/// Rotate columns p and q of a matrix with `len` rows, after multiplying column q by `turn`.
fn rotate<T: Entry>(w: &mut [T], len: usize, p: usize, q: usize, c: f64, s: f64, turn: T) {
    for i in 0..len {
        let (x, y) = (w[i + p * len], w[i + q * len].mul(turn));
        w[i + p * len] = x.scale(c).sub(y.scale(s));
        w[i + q * len] = x.scale(s).add(y.scale(c));
    }
}
/// A unit vector orthogonal to all the given ones.
fn complete<T: Entry>(cols: &[Vec<T>], m: usize) -> Vec<T> {
    let mut best = vec![T::of(0.0); m];
    let mut bn = 0.0;
    for k in 0..m {
        let mut e = vec![T::of(0.0); m];
        e[k] = T::of(1.0);
        for _ in 0..2 {
            for c in cols {
                let d = dot(c, &e);
                e.iter_mut().zip(c).for_each(|(x, y)| *x = x.sub(y.mul(d)));
            }
        }
        let n = e.iter().map(|x| x.abs2()).sum::<f64>().sqrt();
        if n > bn {
            bn = n;
            best = e.iter().map(|x| x.div(T::of(n))).collect();
        }
        if n > 0.7 {
            break;
        }
    }
    best
}
/// Extend an m-by-k orthonormal set to a full m-by-m basis.
pub fn full_basis(u: &Tensor) -> Tensor {
    fn extend<T: Entry>(u: &Tensor) -> Tensor {
        let m = u.dims[0];
        let v = T::load(u);
        let mut c: Vec<Vec<T>> = (0..u.dims[1]).map(|j| v[j * m..(j + 1) * m].to_vec()).collect();
        while c.len() < m {
            let n = complete(&c, m);
            c.push(n);
        }
        T::store(vec![m, m], c.concat())
    }
    typed!(u, extend(u))
}

fn is_hermitian(a: &Tensor) -> bool {
    let n = a.dims[0];
    (0..n).all(|j| (0..=j).all(|i| a.at(i, j) == a.at(j, i) && a.imag(i + j * n) == -a.imag(j + i * n)))
}

/// Eigenvalues and (unit-norm) eigenvectors.
pub fn eig(a: &Tensor) -> R<(Vec<C>, Tensor)> {
    let n = need_square(a)?;
    if a.re.iter().chain(a.im.iter().flatten()).any(|x| !x.is_finite()) {
        return err_id("MATLAB:eig:matrixWithNaNInf", "Input matrix contains NaN or Inf.");
    }
    if is_hermitian(a) {
        return Ok(typed!(a, eig_sym(a)));
    }
    let (t, q) = schur_c(a)?;
    let mut vals: Vec<C> = (0..n).map(|i| t[i + i * n]).collect();
    // Back-substitute for the eigenvectors of the triangular factor.
    let scale = t.iter().map(|x| cabs(*x)).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let mut vecs = vec![(0.0, 0.0); n * n];
    for k in 0..n {
        let mut y = vec![(0.0, 0.0); n];
        y[k] = (1.0, 0.0);
        for i in (0..k).rev() {
            let s = (i + 1..=k).fold((0.0, 0.0), |s, j| cadd(s, cmul(t[i + j * n], y[j])));
            let mut d = csub(vals[k], t[i + i * n]);
            if cabs(d) < EPS * scale {
                d = (EPS * scale, 0.0);
            }
            y[i] = cdiv(s, d);
        }
        let mut v = vec![(0.0, 0.0); n];
        for (j, yj) in y.iter().enumerate().take(k + 1) {
            for i in 0..n {
                v[i] = cadd(v[i], cmul(q[i + j * n], *yj));
            }
        }
        let nr = v.iter().map(|x| x.0 * x.0 + x.1 * x.1).sum::<f64>().sqrt();
        // Fix the phase so that the largest component is real.
        let big = v.iter().copied().fold((0.0, 0.0), |m, x| if cabs(x) > cabs(m) * (1.0 + 1e-12) { x } else { m });
        let ph = cdiv(conj(big), (cabs(big) * nr, 0.0));
        for i in 0..n {
            vecs[i + k * n] = cmul(v[i], ph);
        }
    }
    if a.im.is_none() {
        // Remove rounding noise: real matrices have real or conjugate-paired eigenvalues.
        let tol = EPS * scale * 10.0 * n as f64;
        for k in 0..n {
            if vals[k].1.abs() <= tol {
                vals[k].1 = 0.0;
                (0..n).for_each(|i| vecs[i + k * n].1 = 0.0);
            }
        }
        let mut k = 0;
        while k + 1 < n {
            if vals[k].1 != 0.0 && cabs(csub(vals[k], conj(vals[k + 1]))) < 1e-6 * scale {
                let (re, im) = ((vals[k].0 + vals[k + 1].0) / 2.0, (vals[k].1.abs() + vals[k + 1].1.abs()) / 2.0);
                let src = if vals[k].1 > 0.0 { k } else { k + 1 };
                let col: Vec<C> = vecs[src * n..(src + 1) * n].to_vec();
                vals[k] = (re, im);
                vals[k + 1] = (re, -im);
                for i in 0..n {
                    vecs[i + k * n] = col[i];
                    vecs[i + (k + 1) * n] = conj(col[i]);
                }
                k += 2;
            } else {
                k += 1;
            }
        }
    }
    Ok((vals, from_c(vec![n, n], vecs)))
}

/// Symmetric or Hermitian eigenproblem by cyclic Jacobi, ascending eigenvalues.
fn eig_sym<T: Entry>(a: &Tensor) -> (Vec<C>, Tensor) {
    let n = a.dims[0];
    let mut m = T::load(a);
    let mut v = T::load(&eye(n));
    let total: f64 = m.iter().map(|x| x.abs2()).sum::<f64>().sqrt();
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|j| (0..j).map(move |i| (i, j))).map(|(i, j)| m[i + j * n].abs2()).sum::<f64>().sqrt();
        if off <= 1e-17 * total {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let g = m[p + q * n];
                if g.abs() == 0.0 {
                    continue;
                }
                let turn = g.unit();
                let th = (m[q + q * n].re() - m[p + p * n].re()) / (2.0 * g.abs());
                let t = if th == 0.0 { 1.0 } else { th.signum() / (th.abs() + (th * th + 1.0).sqrt()) };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                rotate(&mut m, n, p, q, c, s, turn.conj());
                for k in 0..n {
                    let (x, y) = (m[p + k * n], m[q + k * n].mul(turn));
                    m[p + k * n] = x.scale(c).sub(y.scale(s));
                    m[q + k * n] = x.scale(s).add(y.scale(c));
                }
                m[p + q * n] = T::of(0.0);
                m[q + p * n] = T::of(0.0);
                rotate(&mut v, n, p, q, c, s, turn.conj());
            }
        }
    }
    let mut ord: Vec<usize> = (0..n).collect();
    ord.sort_by(|x, y| m[x + x * n].re().total_cmp(&m[y + y * n].re()));
    let mut vo = Vec::with_capacity(n * n);
    for j in &ord {
        let c = &v[j * n..(j + 1) * n];
        // Sign convention: last component non-negative, which matches LAPACK for common cases.
        let s = c[n - 1].unit().conj();
        vo.extend(c.iter().map(|x| x.mul(s)));
    }
    (ord.iter().map(|j| (m[j + j * n].re(), 0.0)).collect(), T::store(vec![n, n], vo))
}

/// Reduced row echelon form; entries up to `tol` count as zero.
pub fn rref(a: &Tensor, tol: f64) -> Tensor {
    typed!(a, echelon(a, tol))
}
fn echelon<T: Entry>(a: &Tensor, tol: f64) -> Tensor {
    let (m, c) = (a.dims[0], a.cols());
    let mut t = T::load(a);
    let mut r = 0;
    for j in 0..c {
        if r >= m {
            break;
        }
        let p = (r..m).max_by(|x, y| t[x + j * m].abs().total_cmp(&t[y + j * m].abs())).unwrap();
        if t[p + j * m].abs() <= tol {
            (r..m).for_each(|i| t[i + j * m] = T::of(0.0));
            continue;
        }
        (0..c).for_each(|k| t.swap(r + k * m, p + k * m));
        let d = t[r + j * m];
        (0..c).for_each(|k| t[r + k * m] = t[r + k * m].div(d));
        for i in 0..m {
            let f = t[i + j * m];
            if i != r && f.abs() != 0.0 {
                (0..c).for_each(|k| t[i + k * m] = t[i + k * m].sub(f.mul(t[r + k * m])));
            }
        }
        r += 1;
    }
    // Adding zero turns -0 into 0.
    T::store(a.dims.clone(), t.into_iter().map(|x| x.add(T::of(0.0))).collect())
}

/// Complex Schur form A = Q T Q' (Hessenberg reduction, then shifted QR).
fn schur_c(a: &Tensor) -> R<(Vec<C>, Vec<C>)> {
    let n = a.dims[0];
    let mut h = to_c(a);
    let mut q: Vec<C> = eye(n).re.into_iter().map(|x| (x, 0.0)).collect();
    // Givens rotation acting on rows/columns (i, i+1..) that zeroes b against a.
    let givens = |x: C, y: C| -> (f64, C) {
        let r = cabs(x).hypot(cabs(y));
        if cabs(y) == 0.0 {
            return (1.0, (0.0, 0.0));
        }
        if cabs(x) == 0.0 {
            return (0.0, cdiv(conj(y), (cabs(y), 0.0)));
        }
        let c = cabs(x) / r;
        let ph = cdiv(x, (cabs(x), 0.0));
        (c, cdiv(cmul(ph, conj(y)), (r, 0.0)))
    };
    let rows = |m: &mut [C], i: usize, k: usize, c: f64, s: C, from: usize| {
        for j in from..n {
            let (x, y) = (m[i + j * n], m[k + j * n]);
            m[i + j * n] = cadd((c * x.0, c * x.1), cmul(s, y));
            m[k + j * n] = csub((c * y.0, c * y.1), cmul(conj(s), x));
        }
    };
    let cols = |m: &mut [C], i: usize, k: usize, c: f64, s: C, to: usize| {
        for j in 0..to {
            let (x, y) = (m[j + i * n], m[j + k * n]);
            m[j + i * n] = cadd((c * x.0, c * x.1), cmul(conj(s), y));
            m[j + k * n] = csub((c * y.0, c * y.1), cmul(s, x));
        }
    };
    for k in 0..n.saturating_sub(2) {
        for i in (k + 2..n).rev() {
            if h[i + k * n] == (0.0, 0.0) {
                continue;
            }
            let (c, s) = givens(h[i - 1 + k * n], h[i + k * n]);
            rows(&mut h, i - 1, i, c, s, k);
            cols(&mut h, i - 1, i, c, s, n);
            cols(&mut q, i - 1, i, c, s, n);
            h[i + k * n] = (0.0, 0.0);
        }
    }
    let mut hi = n;
    let mut iter = 0;
    while hi > 1 {
        let mut l = hi - 1;
        while l > 0 {
            let s = cabs(h[l - 1 + (l - 1) * n]) + cabs(h[l + l * n]);
            let s = if s == 0.0 { 1.0 } else { s };
            if cabs(h[l + (l - 1) * n]) < EPS * s {
                h[l + (l - 1) * n] = (0.0, 0.0);
                break;
            }
            l -= 1;
        }
        if l == hi - 1 {
            hi -= 1;
            iter = 0;
            continue;
        }
        iter += 1;
        if iter > 300 {
            return err("EIG did not converge.");
        }
        // Wilkinson shift, with an occasional exceptional shift.
        let e = hi - 1;
        let mu = if iter % 11 == 10 {
            (cabs(h[e + (e - 1) * n]) + h[e + e * n].0, 0.0)
        } else {
            let (a, b, c, d) = (h[e - 1 + (e - 1) * n], h[e - 1 + e * n], h[e + (e - 1) * n], h[e + e * n]);
            let tr = cadd(a, d);
            let dt = csub(cmul(a, d), cmul(b, c));
            let half = (tr.0 / 2.0, tr.1 / 2.0);
            let disc = csqrt(csub(cmul(half, half), dt));
            let (r1, r2) = (cadd(half, disc), csub(half, disc));
            if cabs(csub(r1, d)) < cabs(csub(r2, d)) { r1 } else { r2 }
        };
        for i in l..hi {
            h[i + i * n] = csub(h[i + i * n], mu);
        }
        let mut rot = vec![];
        for i in l..hi - 1 {
            let (c, s) = givens(h[i + i * n], h[i + 1 + i * n]);
            rows(&mut h, i, i + 1, c, s, i);
            rot.push((c, s));
        }
        for (k, (c, s)) in rot.into_iter().enumerate() {
            let i = l + k;
            cols(&mut h, i, i + 1, c, s, (i + 2).min(hi));
            cols(&mut q, i, i + 1, c, s, n);
        }
        for i in l..hi {
            h[i + i * n] = cadd(h[i + i * n], mu);
        }
    }
    for j in 0..n {
        for i in j + 1..n {
            h[i + j * n] = (0.0, 0.0);
        }
    }
    Ok((h, q))
}

pub fn mpower(a: &Tensor, b: &Tensor) -> R<Tensor> {
    if !b.is_scalar() || a.is_scalar() {
        if a.is_scalar() {
            // s^A through the eigen-decomposition.
            let s = (a.re[0], a.imag(0));
            return matfun(b, |l| cpow(s, l));
        }
        return err("Incorrect dimensions for raising a matrix to a power. Check that the matrix is square and the power is a scalar. To operate on each element of the matrix individually, use POWER (.^) for elementwise power.");
    }
    if a.dims.len() > 2 || a.dims[0] != a.dims[1] {
        return err("Incorrect dimensions for raising a matrix to a power. Check that the matrix is square and the power is a scalar. To operate on each element of the matrix individually, use POWER (.^) for elementwise power.");
    }
    let p = b.re[0];
    if p.fract() != 0.0 || b.im.is_some() {
        let e = (p, b.imag(0));
        return matfun(a, |l| cpow(l, e));
    }
    let mut base = if p < 0.0 { inv(a)? } else { a.clone() };
    let mut n = p.abs() as u64;
    let mut r = eye(a.dims[0]);
    while n > 0 {
        if n & 1 == 1 {
            r = matmul(&r, &base)?;
        }
        n >>= 1;
        if n > 0 {
            base = matmul(&base, &base)?;
        }
    }
    Ok(r)
}
/// f(A) = V f(D) / V for diagonalisable A.
pub fn matfun(a: &Tensor, f: impl Fn(C) -> C) -> R<Tensor> {
    let n = need_square(a)?;
    let (d, v) = eig(a)?;
    let mut vd = to_c(&v);
    for j in 0..n {
        let l = f(d[j]);
        for i in 0..n {
            vd[i + j * n] = cmul(vd[i + j * n], l);
        }
    }
    let vd = from_c(vec![n, n], vd);
    let r = solve(&transpose_t(&v, false), &transpose_t(&vd, false))?;
    let mut r = transpose_t(&r, false);
    if let Some(im) = &r.im {
        let s = r.re.iter().chain(im).fold(0.0f64, |m, x| m.max(x.abs()));
        if a.im.is_none() && im.iter().all(|x| x.abs() <= s * 1e-14 * n as f64) {
            r.im = None;
        }
    }
    Ok(r)
}

/// Matrix exponential: scaling and squaring with a [6/6] Pade approximant.
pub fn expm(a: &Tensor) -> R<Tensor> {
    let n = need_square(a)?;
    let nm = norm1(a);
    if !nm.is_finite() {
        return Ok(a.map(|_| f64::NAN));
    }
    let s = if nm > 0.5 { (nm.log2().ceil() as i32 + 1).max(0) } else { 0 };
    let f = 2f64.powi(-s);
    let scale = |t: &Tensor, k: f64| {
        let mut r = t.map(|x| x * k);
        r.im = t.im.as_ref().map(|v| v.iter().map(|x| x * k).collect());
        r
    };
    let add = |x: &Tensor, y: &Tensor| {
        let mut r = x.clone();
        r.re.iter_mut().zip(&y.re).for_each(|(a, b)| *a += b);
        if x.im.is_some() || y.im.is_some() {
            r.im = Some((0..x.re.len()).map(|i| x.imag(i) + y.imag(i)).collect());
        }
        r
    };
    let a = scale(a, f);
    let q = 6;
    let mut c = 0.5;
    let mut x = a.clone();
    let mut e = add(&eye(n), &scale(&a, c));
    let mut d = add(&eye(n), &scale(&a, -c));
    let mut p = true;
    for k in 2..=q {
        c = c * (q - k + 1) as f64 / (k * (2 * q - k + 1)) as f64;
        x = matmul(&a, &x)?;
        let cx = scale(&x, c);
        e = add(&e, &cx);
        d = if p { add(&d, &cx) } else { add(&d, &scale(&cx, -1.0)) };
        p = !p;
    }
    let mut e = solve(&d, &e)?;
    for _ in 0..s {
        e = matmul(&e, &e)?;
    }
    Ok(e)
}
