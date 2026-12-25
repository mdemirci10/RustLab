//! Linear algebra on matrices of expressions.
use super::simplify::normal;
use super::*;
use crate::value::{err, Arr, R};

pub type Mat = Arr<S>;

fn rows(a: &Mat) -> Vec<Vec<S>> {
    let (r, c) = (a.dims[0], a.dims[1]);
    (0..r).map(|i| (0..c).map(|j| a.data[i + j * r].clone()).collect()).collect()
}
fn from_rows(v: Vec<Vec<S>>, c: usize) -> Mat {
    let r = v.len();
    Arr::new(vec![r, c], (0..c).flat_map(|j| v.iter().map(move |w| w[j].clone())).collect())
}
pub fn eye(k: usize) -> Mat {
    Arr::new(vec![k, k], (0..k * k).map(|i| n((i % (k + 1) == 0) as i64)).collect())
}
pub fn square(a: &Mat) -> R<usize> {
    if a.dims.len() != 2 || a.dims[0] != a.dims[1] {
        return err("Matrix must be square.");
    }
    if a.dims[0] > 60 {
        return err("The symbolic matrix is too large.");
    }
    Ok(a.dims[0])
}
pub fn times(a: &Mat, b: &Mat) -> R<Mat> {
    if a.dims.len() != 2 || b.dims.len() != 2 || a.dims[1] != b.dims[0] {
        return err("Incorrect dimensions for matrix multiplication. Check that the number of columns in the first matrix matches the number of rows in the second matrix.");
    }
    let (r, m, c) = (a.dims[0], a.dims[1], b.dims[1]);
    Ok(Arr::new(vec![r, c], (0..c).flat_map(|j| (0..r).map(move |i| (i, j))).map(|(i, j)| add((0..m).map(|k| &a.data[i + k * r] * &b.data[k + j * m]).collect())).collect()))
}
/// Reduced row echelon form and the pivot columns.
pub fn rref(a: &Mat) -> (Mat, Vec<usize>) {
    let (v, p) = reduce(rows(a), a.dims[1]);
    (from_rows(v, a.dims[1]), p)
}
fn reduce(mut m: Vec<Vec<S>>, cols: usize) -> (Vec<Vec<S>>, Vec<usize>) {
    let mut piv = vec![];
    m.iter_mut().flatten().for_each(|x| *x = normal(x));
    for c in 0..cols {
        let r = piv.len();
        // The simplest nonzero entry makes the smallest intermediate results.
        let Some(p) = (r..m.len()).filter(|i| !m[*i][c].is_zero()).min_by_key(|i| (has_var(&m[*i][c]), m[*i][c].size())) else { continue };
        m.swap(r, p);
        let d = m[r][c].clone();
        for x in &mut m[r] {
            *x = normal(&(&*x / &d));
        }
        for i in 0..m.len() {
            if i != r && !m[i][c].is_zero() && !late() {
                let k = m[i][c].clone();
                for j in 0..m[i].len() {
                    if !m[r][j].is_zero() {
                        m[i][j] = normal(&(&m[i][j] - &k * &m[r][j]));
                    }
                }
            }
        }
        piv.push(c);
    }
    (m, piv)
}
/// Solution of a square system given by rows; None if it is singular.
pub fn solve_unique(mut m: Vec<Vec<S>>, rhs: Vec<S>) -> Option<Vec<S>> {
    let k = rhs.len();
    m.iter_mut().zip(rhs).for_each(|(r, b)| r.push(b));
    let (m, p) = reduce(m, k);
    (p.len() == k && !late()).then(|| m.into_iter().map(|mut r| r.pop().unwrap()).collect())
}
pub fn det(a: &Mat) -> R<S> {
    let k = square(a)?;
    fn minor(a: &[Vec<S>], r: usize, cols: &[usize]) -> S {
        if cols.is_empty() {
            return n(1);
        }
        add(cols.iter().enumerate().filter(|(_, c)| !a[r][**c].is_zero()).map(|(i, c)| {
            let rest: Vec<usize> = cols.iter().copied().filter(|x| x != c).collect();
            n(if i % 2 == 0 { 1 } else { -1 }) * &a[r][*c] * minor(a, r + 1, &rest)
        }).collect())
    }
    let mut m = rows(a);
    if k <= 4 {
        return Ok(simplify::light(&poly::expand(&minor(&m, 0, &(0..k).collect::<Vec<_>>()))));
    }
    let mut d = n(1);
    for c in 0..k {
        let Some(p) = (c..k).filter(|i| !m[*i][c].is_zero()).min_by_key(|i| (has_var(&m[*i][c]), m[*i][c].size())) else { return Ok(n(0)) };
        if p != c {
            m.swap(p, c);
            d = -d;
        }
        let v = m[c][c].clone();
        d = normal(&(d * &v));
        for i in c + 1..k {
            if m[i][c].is_zero() {
                continue;
            }
            if late() {
                return err("The determinant is too complicated.");
            }
            let q = normal(&(&m[i][c] / &v));
            for j in c..k {
                m[i][j] = normal(&(&m[i][j] - &q * &m[c][j]));
            }
        }
    }
    Ok(d)
}
pub fn inv(a: &Mat) -> R<Mat> {
    let k = square(a)?;
    let mut m = rows(a);
    if k <= 3 {
        let d = det(a)?;
        if calc::zeroish(&d) {
            return Ok(Arr::new(vec![k, k], vec![inf(); k * k]));
        }
        let mut o = Vec::with_capacity(k * k);
        for i in 0..k {
            for j in 0..k {
                // Cofactor of (j, i)... stored by columns
                let sub: Vec<S> = (0..k).filter(|c| *c != j).flat_map(|c| (0..k).filter(|r| *r != i).map(|r| m[r][c].clone()).collect::<Vec<_>>()).collect();
                let s = n(if (i + j) % 2 == 0 { 1 } else { -1 });
                o.push(simplify::light(&(s * det(&Arr::new(vec![k - 1, k - 1], sub))? / &d)));
            }
        }
        return Ok(Arr::new(vec![k, k], o));
    }
    for (i, r) in m.iter_mut().enumerate() {
        r.extend((0..k).map(|j| n((i == j) as i64)));
    }
    let (m, p) = reduce(m, k);
    if late() {
        return err("The inverse is too complicated.");
    }
    if p.len() < k {
        return Ok(Arr::new(vec![k, k], vec![inf(); k * k]));
    }
    Ok(from_rows(m.into_iter().map(|r| r[k..].to_vec()).collect(), k))
}
/// Solve a*x = b; free unknowns are set to zero.
pub fn solve(a: &Mat, b: &Mat) -> R<Mat> {
    if a.dims[0] != b.dims[0] {
        return err("Matrix dimensions must agree.");
    }
    let (k, c) = (a.dims[1], b.dims[1]);
    let m: Vec<Vec<S>> = rows(a).into_iter().zip(rows(b)).map(|(mut x, y)| { x.extend(y); x }).collect();
    let (m, p) = reduce(m, k);
    if late() {
        return err("The linear system is too complicated.");
    }
    if m[p.len()..].iter().any(|r| r[k..].iter().any(|x| !x.is_zero())) {
        // No exact solution: least squares for tall numeric systems, as in MATLAB Inf otherwise.
        return Ok(Arr::new(vec![k, c], vec![inf(); k * c]));
    }
    let mut o = vec![vec![n(0); c]; k];
    for (r, i) in p.iter().enumerate() {
        o[*i] = m[r][k..].to_vec();
    }
    Ok(from_rows(o, c))
}
pub fn power(a: &Mat, k: i64) -> R<Mat> {
    let s = square(a)?;
    if k.abs() > 200 {
        return err("The exponent of a symbolic matrix is too large.");
    }
    let b = if k < 0 { inv(a)? } else { a.clone() };
    let mut r = eye(s);
    for _ in 0..k.abs() {
        r = times(&r, &b)?;
        if r.data.iter().map(|x| x.size()).sum::<usize>() > 2000 {
            r.data.iter_mut().for_each(|x| *x = normal(x));
        }
        if late() {
            return err("The matrix power is too complicated.");
        }
    }
    Ok(r)
}
pub fn rank(a: &Mat) -> usize {
    rref(a).1.len()
}
/// Basis of the null space as columns.
pub fn null(a: &Mat) -> Mat {
    let (r, p) = rref(a);
    let c = a.dims[1];
    let free: Vec<usize> = (0..c).filter(|j| !p.contains(j)).collect();
    let data = free.iter().flat_map(|f| (0..c).map(|i| match p.iter().position(|x| *x == i) {
        Some(k) => -&r.data[k + f * r.dims[0]],
        None => n((i == *f) as i64),
    }).collect::<Vec<_>>()).collect();
    Arr::new(vec![c, free.len()], data)
}
/// Coefficients of det(x*I - A), highest first (Faddeev and LeVerrier).
pub fn charpoly(a: &Mat) -> R<Vec<S>> {
    let k = square(a)?;
    let mut c = vec![n(1)];
    let mut m = eye(k);
    for i in 1..=k {
        let am = times(a, &m)?;
        let t = add((0..k).map(|j| am.data[j * (k + 1)].clone()).collect());
        let ci = normal(&(t * q(-1, i as i64)));
        m = am;
        for j in 0..k {
            m.data[j * (k + 1)] = &m.data[j * (k + 1)] + &ci;
        }
        m.data.iter_mut().for_each(|x| *x = normal(x));
        c.push(ci);
        if late() {
            return err("The characteristic polynomial is too complicated.");
        }
    }
    Ok(c)
}
/// Eigenvalues with multiplicity.
pub fn eigenvalues(a: &Mat) -> R<Vec<S>> {
    let k = square(a)?;
    let r = rows(a);
    // Triangular matrices show their eigenvalues.
    if (0..k).all(|i| (0..i).all(|j| r[i][j].is_zero())) || (0..k).all(|i| (i + 1..k).all(|j| r[i][j].is_zero())) {
        let mut v: Vec<S> = (0..k).map(|i| r[i][i].clone()).collect();
        solve::sort_numbers(&mut v);
        return Ok(v);
    }
    let mut c = charpoly(a)?;
    c.reverse();
    let x = hidden("x");
    match solve::polynomial(&poly::from_coeffs(&c, &x), &x) {
        Some(v) if v.len() == k => Ok(v),
        _ => err("Unable to find explicit eigenvalues."),
    }
}
/// Eigenvectors as columns and the matching eigenvalues.
pub fn eigenvectors(a: &Mat) -> R<(Mat, Vec<S>)> {
    let k = square(a)?;
    let mut ev = eigenvalues(a)?;
    let mut seen: Vec<S> = vec![];
    ev.retain(|l| { let new = !seen.contains(l); if new { seen.push(l.clone()) } new });
    let (mut v, mut d) = (vec![], vec![]);
    for l in ev {
        let mut m = a.clone();
        (0..k).for_each(|i| m.data[i * (k + 1)] = &m.data[i * (k + 1)] - &l);
        let b = null(&m);
        if b.dims[1] == 0 {
            return err("Unable to find explicit eigenvectors.");
        }
        d.extend(std::iter::repeat_n(l, b.dims[1]));
        v.extend(b.data.iter().map(simplify::light));
    }
    Ok((Arr::new(vec![k, d.len()], v), d))
}
