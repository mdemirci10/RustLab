//! Unary and binary operators with implicit expansion.
use crate::ast::BinOp;
use crate::index::to_strings;
use crate::linalg;
use crate::value::*;

pub type C = (f64, f64);
pub fn cmul(a: C, b: C) -> C {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}
pub fn cdiv(a: C, b: C) -> C {
    if b.1 == 0.0 {
        return (a.0 / b.0, a.1 / b.0);
    }
    if b.0.abs() >= b.1.abs() {
        let r = b.1 / b.0;
        let d = b.0 + b.1 * r;
        ((a.0 + a.1 * r) / d, (a.1 - a.0 * r) / d)
    } else {
        let r = b.0 / b.1;
        let d = b.0 * r + b.1;
        ((a.0 * r + a.1) / d, (a.1 * r - a.0) / d)
    }
}
pub fn cexp(a: C) -> C {
    let e = a.0.exp();
    if a.1 == 0.0 { (e, 0.0) } else { (e * a.1.cos(), e * a.1.sin()) }
}
pub fn clog(a: C) -> C {
    (a.0.hypot(a.1).ln(), a.1.atan2(a.0))
}
pub fn csqrt(a: C) -> C {
    if a.1 == 0.0 {
        return if a.0 >= 0.0 { (a.0.sqrt(), 0.0) } else { (0.0, (-a.0).sqrt()) };
    }
    let m = a.0.hypot(a.1);
    let r = ((m + a.0) / 2.0).max(0.0).sqrt();
    let i = ((m - a.0) / 2.0).max(0.0).sqrt();
    (r, if a.1 < 0.0 { -i } else { i })
}
pub fn cpow(a: C, b: C) -> C {
    if b == (0.0, 0.0) {
        return (1.0, 0.0);
    }
    if a == (0.0, 0.0) {
        return (0.0, 0.0);
    }
    if b.1 == 0.0 && b.0.fract() == 0.0 && b.0.abs() <= 1024.0 {
        let mut n = b.0.abs() as u32;
        let (mut base, mut r) = (a, (1.0, 0.0));
        while n > 0 {
            if n & 1 == 1 {
                r = cmul(r, base);
            }
            base = cmul(base, base);
            n >>= 1;
        }
        return if b.0 < 0.0 { cdiv((1.0, 0.0), r) } else { r };
    }
    cexp(cmul(b, clog(a)))
}

pub fn broadcast_dims(a: &[usize], b: &[usize]) -> R<Vec<usize>> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let (x, y) = (a.get(k).copied().unwrap_or(1), b.get(k).copied().unwrap_or(1));
        out.push(if x == y || y == 1 {
            x
        } else if x == 1 {
            y
        } else {
            return err_id("MATLAB:sizeDimensionsMustMatch", "Arrays have incompatible sizes for this operation.");
        });
    }
    Ok(out)
}

/// Apply `f(i, j)` over element index pairs of two implicitly expanded arrays.
pub fn broadcast<T>(ad: &[usize], bd: &[usize], mut f: impl FnMut(usize, usize) -> T) -> R<(Vec<usize>, Vec<T>)> {
    let an: usize = ad.iter().product();
    let bn: usize = bd.iter().product();
    if ad == bd {
        return Ok((ad.to_vec(), (0..an).map(|i| f(i, i)).collect()));
    }
    if bn == 1 {
        return Ok((ad.to_vec(), (0..an).map(|i| f(i, 0)).collect()));
    }
    if an == 1 {
        return Ok((bd.to_vec(), (0..bn).map(|i| f(0, i)).collect()));
    }
    let od = broadcast_dims(ad, bd)?;
    let total: usize = od.iter().product();
    let stride = |d: &[usize]| {
        let mut s = 1;
        (0..od.len())
            .map(|k| {
                let n = d.get(k).copied().unwrap_or(1);
                let r = if n == 1 { 0 } else { s };
                s *= n;
                r
            })
            .collect::<Vec<_>>()
    };
    let (sa, sb) = (stride(ad), stride(bd));
    let mut ctr = vec![0usize; od.len()];
    let mut out = Vec::with_capacity(total);
    let (mut i, mut j) = (0, 0);
    for _ in 0..total {
        out.push(f(i, j));
        for k in 0..od.len() {
            ctr[k] += 1;
            i += sa[k];
            j += sb[k];
            if ctr[k] < od[k] {
                break;
            }
            i -= sa[k] * od[k];
            j -= sb[k] * od[k];
            ctr[k] = 0;
        }
    }
    Ok((od, out))
}

fn result_class(a: Class, b: Class) -> R<Class> {
    if a.is_int() && b.is_int() && a != b {
        return err_id("MATLAB:mixedClasses", "Integers can only be combined with integers of the same class, or scalar doubles.");
    }
    Ok(if a.is_int() {
        a
    } else if b.is_int() {
        b
    } else if a == Class::Single || b == Class::Single {
        Class::Single
    } else {
        Class::Double
    })
}

/// Elementwise real function of two tensors with class rules applied.
pub fn zip_real(a: &Tensor, b: &Tensor, f: impl Fn(f64, f64) -> f64) -> R<Tensor> {
    let class = result_class(a.class, b.class)?;
    let (d, v) = broadcast(&a.dims, &b.dims, |i, j| f(a.re[i], b.re[j]))?;
    let t = Tensor::with_class(d, v, class);
    Ok(if class == Class::Double { t } else { t.fit_class(class) })
}
fn zip_complex(a: &Tensor, b: &Tensor, f: impl Fn(C, C) -> C) -> R<Tensor> {
    let class = result_class(a.class, b.class)?;
    let (d, v) = broadcast(&a.dims, &b.dims, |i, j| f((a.re[i], a.imag(i)), (b.re[j], b.imag(j))))?;
    let (re, im) = v.into_iter().unzip();
    let t = Tensor::complex(d, re, im);
    Ok(if class == Class::Double { t } else { t.fit_class(class) })
}
fn compare(a: &Tensor, b: &Tensor, f: impl Fn(f64, f64) -> bool) -> R<Value> {
    let (d, v) = broadcast(&a.dims, &b.dims, |i, j| f(a.re[i], b.re[j]) as u8 as f64)?;
    Ok(Tensor::with_class(d, v, Class::Logical).into())
}

pub fn binary(op: BinOp, a: &Value, b: &Value) -> R<Value> {
    use BinOp::*;
    match (a, b) {
        (Value::Num(_), Value::Num(_)) => {}
        (Value::Sym(_), _) | (_, Value::Sym(_)) => return crate::sym::binary(op, a, b),
        (Value::Obj(o), _) if o.number().is_some() => return binary(op, &Value::Num(o.number().unwrap().clone()), b),
        (_, Value::Obj(o)) if o.number().is_some() => return binary(op, a, &Value::Num(o.number().unwrap().clone())),
        (Value::Sparse(_), Value::Sparse(_) | Value::Num(_)) | (Value::Num(_), Value::Sparse(_)) => return crate::sparse::binary(op, a, b),
        _ => {}
    }
    if let (Value::Num(x), Value::Num(y)) = (a, b) {
        if x.re.len() == 1 && y.re.len() == 1 && x.class == Class::Double && y.class == Class::Double && x.im.is_none() && y.im.is_none() && x.dims.len() == 2 && y.dims.len() == 2 {
            let (p, q) = (x.re[0], y.re[0]);
            let r = match op {
                Add => p + q,
                Sub => p - q,
                Mul | MatMul => p * q,
                Div | MatDiv => p / q,
                LDiv | MatLDiv => q / p,
                Pow | MatPow if p >= 0.0 || q.fract() == 0.0 => pow(p, q),
                Eq => return Ok((p == q).into()),
                Ne => return Ok((p != q).into()),
                Lt => return Ok((p < q).into()),
                Le => return Ok((p <= q).into()),
                Gt => return Ok((p > q).into()),
                Ge => return Ok((p >= q).into()),
                _ => return tensor_op(op, x, y),
            };
            return Ok(r.into());
        }
        return tensor_op(op, x, y);
    }
    if matches!(a, Value::Str(_)) || matches!(b, Value::Str(_)) {
        let (Value::Str(x), Value::Str(y)) = (str_operand(a)?, str_operand(b)?) else { unreachable!() };
        if op == Add {
            let (d, v) = broadcast(&x.dims, &y.dims, |i, j| format!("{}{}", x.data[i], y.data[j]))?;
            return Ok(Arr::new(d, v).into());
        }
        let f: fn(&str, &str) -> bool = match op {
            Eq => |a, b| a == b,
            Ne => |a, b| a != b,
            Lt => |a, b| a < b,
            Le => |a, b| a <= b,
            Gt => |a, b| a > b,
            Ge => |a, b| a >= b,
            _ => return err_id("MATLAB:UndefinedFunction", format!("Operator '{}' is not supported for operands of type 'string'.", op.symbol())),
        };
        let (d, v) = broadcast(&x.dims, &y.dims, |i, j| f(&x.data[i], &y.data[j]))?;
        return Ok(Value::logical(d, v));
    }
    let bad = if matches!(a, Value::Num(_)) { b } else { a };
    err_id("MATLAB:UndefinedFunction", format!("Operator '{}' is not supported for operands of type '{}'.", op.symbol(), bad.class_name()))
}

fn str_operand(v: &Value) -> R<Value> {
    if v.is_char() && v.is_empty() {
        return Ok(Value::string(""));
    }
    to_strings(v)
}

pub fn pow(p: f64, q: f64) -> f64 {
    if q == 2.0 {
        p * p
    } else if q.fract() == 0.0 && q.abs() < 64.0 {
        p.powi(q as i32)
    } else {
        p.powf(q)
    }
}

fn tensor_op(op: BinOp, a: &Tensor, b: &Tensor) -> R<Value> {
    use BinOp::*;
    let cplx = a.im.is_some() || b.im.is_some();
    let scalar = a.is_scalar() || b.is_scalar();
    Ok(match op {
        Add if cplx => zip_complex(a, b, |x, y| (x.0 + y.0, x.1 + y.1))?.into(),
        Add => zip_real(a, b, |x, y| x + y)?.into(),
        Sub if cplx => zip_complex(a, b, |x, y| (x.0 - y.0, x.1 - y.1))?.into(),
        Sub => zip_real(a, b, |x, y| x - y)?.into(),
        Mul if cplx => zip_complex(a, b, cmul)?.into(),
        Mul => zip_real(a, b, |x, y| x * y)?.into(),
        Div if cplx => zip_complex(a, b, cdiv)?.into(),
        Div => zip_real(a, b, |x, y| x / y)?.into(),
        LDiv => tensor_op(Div, b, a)?,
        Pow => {
            let needs_c = cplx || (a.re.iter().any(|x| *x < 0.0) && b.re.iter().any(|y| y.fract() != 0.0 && y.is_finite()));
            if needs_c { zip_complex(a, b, cpow)? } else { zip_real(a, b, pow)? }.into()
        }
        MatMul if scalar => tensor_op(Mul, a, b)?,
        MatMul => linalg::matmul(a, b)?.into(),
        MatDiv if b.is_scalar() => tensor_op(Div, a, b)?,
        MatDiv => {
            let r = linalg::solve(&transpose_t(b, false), &transpose_t(a, false))?;
            transpose_t(&r, false).into()
        }
        MatLDiv if a.is_scalar() => tensor_op(Div, b, a)?,
        MatLDiv => linalg::solve(a, b)?.into(),
        MatPow if a.is_scalar() && b.is_scalar() => tensor_op(Pow, a, b)?,
        MatPow => linalg::mpower(a, b)?.into(),
        Eq | Ne if cplx => {
            let (d, v) = broadcast(&a.dims, &b.dims, |i, j| (a.re[i] == b.re[j] && a.imag(i) == b.imag(j)) == (op == Eq))?;
            Value::logical(d, v)
        }
        Eq => compare(a, b, |x, y| x == y)?,
        Ne => compare(a, b, |x, y| x != y)?,
        Lt => compare(a, b, |x, y| x < y)?,
        Le => compare(a, b, |x, y| x <= y)?,
        Gt => compare(a, b, |x, y| x > y)?,
        Ge => compare(a, b, |x, y| x >= y)?,
        And | Or => {
            if a.re.iter().chain(&b.re).any(|x| x.is_nan()) {
                return err("NaN values cannot be converted to logicals.");
            }
            if op == And { compare(a, b, |x, y| x != 0.0 && y != 0.0)? } else { compare(a, b, |x, y| x != 0.0 || y != 0.0)? }
        }
    })
}

pub fn negate(v: &Value) -> R<Value> {
    match v {
        Value::Sym(_) => return crate::sym::binary(BinOp::Mul, &(-1.0).into(), v),
        Value::Sparse(_) => return crate::sparse::binary(BinOp::Mul, &(-1.0).into(), v),
        _ => {}
    }
    let t = v.tensor()?;
    let class = if matches!(t.class, Class::Logical | Class::Char) { Class::Double } else { t.class };
    let mut r = t.map(|x| -x);
    r.im = t.im.as_ref().map(|v| v.iter().map(|x| -x).collect());
    Ok(r.fit_class(class).into())
}
pub fn not(v: &Value) -> R<Value> {
    if let Value::Sym(s) = v {
        return Ok(crate::sym::not(s));
    }
    if let Value::Sparse(s) = v {
        return crate::sparse::from_value(&not(&s.full()?.into())?);
    }
    let t = v.tensor()?;
    if t.re.iter().any(|x| x.is_nan()) {
        return err("NaN values cannot be converted to logicals.");
    }
    Ok(Value::logical(t.dims.clone(), t.re.iter().map(|x| *x == 0.0).collect()))
}

fn tr<T: Clone>(r: usize, c: usize, d: &[T]) -> Vec<T> {
    let mut o = Vec::with_capacity(d.len());
    for i in 0..r {
        for j in 0..c {
            o.push(d[i + j * r].clone());
        }
    }
    o
}
pub fn transpose_t(t: &Tensor, conj: bool) -> Tensor {
    let (r, c) = (t.rows(), t.cols());
    Tensor {
        dims: vec![c, r],
        re: tr(r, c, &t.re),
        im: t.im.as_ref().map(|im| {
            let mut v = tr(r, c, im);
            if conj {
                v.iter_mut().for_each(|x| *x = -*x);
            }
            v
        }),
        class: t.class,
    }
}
pub fn transpose(v: &Value, conj: bool) -> R<Value> {
    let d = v.dims();
    if d.len() > 2 {
        return err_id("MATLAB:transposeND", "TRANSPOSE does not support N-D arrays. Use PAGETRANSPOSE/PAGECTRANSPOSE to transpose pages or PERMUTE to reorder dimensions of N-D arrays.");
    }
    let (r, c) = (d[0], d[1]);
    Ok(match v {
        Value::Num(t) => transpose_t(t, conj).into(),
        Value::Str(t) => Arr::new(vec![c, r], tr(r, c, &t.data)).into(),
        Value::Cell(t) => Arr::new(vec![c, r], tr(r, c, &t.data)).into(),
        Value::Struct(s) => StructArr { keys: s.keys.clone(), elems: Arr::new(vec![c, r], tr(r, c, &s.elems.data)), cls: s.cls }.into(),
        Value::Sym(t) => {
            let t = Arr::new(vec![c, r], tr(r, c, &t.data));
            if conj { crate::sym::conj(&t) } else { t.into() }
        }
        Value::Sparse(s) => crate::sparse::transpose(s, conj).into(),
        Value::Obj(o) if !o.cls.parallel.is_empty() || r * c > 1 => o.each(|v| transpose(v, false).unwrap_or_else(|_| v.clone()), |e| Arr::new(vec![c, r], tr(r, c, &e.data))).into(),
        v => v.clone(),
    })
}

/// `a:s:b`
pub fn range(a: f64, s: f64, b: f64) -> R<Tensor> {
    if s == 0.0 || a.is_nan() || b.is_nan() || s.is_nan() || (s > 0.0 && a > b) || (s < 0.0 && a < b) {
        return Ok(Tensor::new(vec![1, 0], vec![]));
    }
    check_size(&[((b - a) / s).min(1e18) as usize])?;
    let n = ((b - a) / s * (1.0 + 1e-15) + 1e-10).floor() as usize + 1;
    let mut v: Vec<f64> = (0..n).map(|i| a + i as f64 * s).collect();
    // Hit the end point exactly when it is within rounding error.
    if let Some(l) = v.last_mut() {
        if (*l - b).abs() <= 1e-10 * s.abs() {
            *l = b;
        }
    }
    Ok(Tensor::row(v))
}
