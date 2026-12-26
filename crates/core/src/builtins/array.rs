//! Array construction, shape manipulation, reductions and type predicates.
use super::*;
use crate::index;
use crate::ops;

/// Build a constant array from size arguments with an optional class name.
fn filled(a: &mut Vec<Value>, x: f64) -> R<Vec<Value>> {
    let mut class = Class::Double;
    if let Some(v) = take_opt(a, "like") {
        class = num(&v)?.class;
    } else if let Some(s) = a.last().and_then(|v| v.str_opt()) {
        class = Class::from_name(&s).ok_or_else(|| MError::new("", format!("Invalid data type '{s}'.")))?;
        a.pop();
    }
    let d = size_args(a)?;
    let n = checked_numel(&d)?;
    one(Tensor::with_class(d, vec![x; n], class))
}
fn checked_numel(d: &[usize]) -> R<usize> {
    let n = d.iter().try_fold(1usize, |p, x| p.checked_mul(*x)).unwrap_or(usize::MAX);
    if n > 2_000_000_000 {
        return err_id("MATLAB:array:SizeLimitExceeded", format!("Requested {} array exceeds maximum array size preference.", dims_str(d, "x")));
    }
    Ok(n)
}
fn random(a: &mut Vec<Value>, mut f: impl FnMut() -> f64) -> R<Vec<Value>> {
    if a.last().is_some_and(|v| v.is_text()) {
        a.pop();
    }
    let d = size_args(a)?;
    let n = checked_numel(&d)?;
    one(Tensor::new(d, (0..n).map(|_| f()).collect()))
}

/// Class of sums and products: integers and singles are preserved.
fn sum_class(c: Class) -> Class {
    if c.is_int() || c == Class::Single { c } else { Class::Double }
}
/// Shared option parsing of reductions: ('all'), ('omitnan'), dim.
struct RedOpts {
    t: Tensor,
    dim: Option<usize>,
    omit: bool,
}
fn red(a: &mut Vec<Value>, dim_at: usize) -> R<RedOpts> {
    let omit = take_flag(a, "omitnan");
    take_flag(a, "includenan");
    take_flag(a, "default");
    take_flag(a, "double");
    let all = take_flag(a, "all");
    let mut t = num(&a[0])?.clone();
    if all {
        let n = t.re.len();
        t.dims = vec![n, 1];
        return Ok(RedOpts { t, dim: Some(0), omit });
    }
    Ok(RedOpts { dim: dim_arg(a, dim_at)?, t, omit })
}
fn reducer(a: &mut Vec<Value>, dim_at: usize, class: impl Fn(Class) -> Class, f: impl Fn(&[f64]) -> f64) -> R<Vec<Value>> {
    let o = red(a, dim_at)?;
    let g = |v: &[f64]| if o.omit { f(&v.iter().copied().filter(|x| !x.is_nan()).collect::<Vec<_>>()) } else { f(v) };
    one(reduce(&o.t, o.dim, g).fit_class(class(o.t.class)))
}
pub fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}
pub fn variance(v: &[f64], w: f64) -> f64 {
    if v.len() == 1 {
        return 0.0;
    }
    let m = mean(v);
    v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / if w == 1.0 { v.len() as f64 } else { v.len() as f64 - 1.0 }
}
pub fn median(v: &[f64]) -> f64 {
    if v.is_empty() || v.iter().any(|x| x.is_nan()) {
        return f64::NAN;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    if n % 2 == 1 { s[n / 2] } else { (s[n / 2 - 1] + s[n / 2]) / 2.0 }
}

/// max/min in one- and two-argument forms. `better(a, b)` is true when a beats b.
fn extremum(a: &mut Vec<Value>, nargout: usize, better: fn(f64, f64) -> bool) -> R<Vec<Value>> {
    if a.len() >= 2 && !a[1].is_empty() && !a[1].is_text() {
        return one(ops::zip_real(num(&a[0])?, num(&a[1])?, |x, y| if x.is_nan() { y } else if y.is_nan() || !better(y, x) { x } else { y })?);
    }
    let o = red(a, 2)?;
    if o.t.re.is_empty() && o.dim.is_none() && o.t.dims == [0, 0] {
        return Ok(vec![Value::empty(), Value::empty()]);
    }
    let pick = |v: &[f64]| {
        let mut b: Option<usize> = None;
        for (i, x) in v.iter().enumerate() {
            if !x.is_nan() && b.map_or(true, |b| better(*x, v[b])) {
                b = Some(i);
            }
        }
        b.unwrap_or(0)
    };
    if let Some(im) = &o.t.im {
        // Complex arrays compare by magnitude.
        let mag = Tensor::new(o.t.dims.clone(), (0..im.len()).map(|i| o.t.re[i].hypot(im[i])).collect());
        let d = o.dim.unwrap_or_else(|| first_dim(&mag.dims));
        let ix = reduce(&mag, Some(d), |v| pick(v) as f64);
        let pos: Vec<usize> = fibers(&mag.dims, d).iter().zip(&ix.re).map(|((s, st, _), k)| s + *k as usize * st).collect();
        return Ok(vec![index::take(&o.t.clone().into(), &pos, ix.dims.clone()), ix.map(|x| x + 1.0).into()]);
    }
    let mut out = vec![reduce(&o.t, o.dim, |v| v.get(pick(v)).copied().unwrap_or(f64::NAN)).fit_class(sum_class(o.t.class)).into()];
    if nargout > 1 {
        out.push(reduce(&o.t, o.dim, |v| pick(v) as f64 + 1.0).into());
    }
    Ok(out)
}
fn cumulative(a: &[Value], f: fn(f64, f64) -> f64) -> R<Vec<Value>> {
    let t = num(&a[0])?;
    let r = along(t, dim_arg(a, 1)?, |v| {
        let mut o = v.to_vec();
        for i in 1..o.len() {
            o[i] = f(o[i - 1], o[i]);
        }
        o
    });
    one(r.fit_class(sum_class(t.class)))
}

/// Pick a permutation of dimensions.
fn permute(v: &Value, p: &[usize]) -> R<Value> {
    let mut d = v.dims();
    while d.len() < p.len() {
        d.push(1);
    }
    let mut chk = p.to_vec();
    chk.sort_unstable();
    if p.len() < d.len() || chk != (0..p.len()).collect::<Vec<_>>() {
        return err_id("MATLAB:permute:badIndex", "ORDER must contain each dimension of the array exactly once.");
    }
    let nd: Vec<usize> = p.iter().map(|k| d[*k]).collect();
    let mut st = vec![1; d.len()];
    for k in 1..d.len() {
        st[k] = st[k - 1] * d[k - 1];
    }
    let n = v.numel();
    let mut pos = Vec::with_capacity(n);
    let mut c = vec![0usize; nd.len()];
    for _ in 0..n {
        pos.push((0..nd.len()).map(|k| c[k] * st[p[k]]).sum());
        for k in 0..nd.len() {
            c[k] += 1;
            if c[k] < nd[k] {
                break;
            }
            c[k] = 0;
        }
    }
    Ok(index::take(v, &pos, norm_dims(nd)))
}
/// Reorder along a dimension: element k of the result comes from `f(k, len)`.
fn remap(v: &Value, dim: usize, f: impl Fn(usize, usize) -> usize) -> Value {
    let d = v.dims();
    let mut pos: Vec<usize> = (0..v.numel()).collect();
    for (s, st, n) in fibers(&d, dim) {
        for k in 0..n {
            pos[s + k * st] = s + f(k, n) * st;
        }
    }
    index::take(v, &pos, d)
}
pub fn repmat(v: &Value, reps: &[usize]) -> Value {
    let mut d = v.dims();
    let m = d.len().max(reps.len());
    d.resize(m, 1);
    let mut r = reps.to_vec();
    r.resize(m, 1);
    let nd: Vec<usize> = d.iter().zip(&r).map(|(a, b)| a * b).collect();
    let n: usize = nd.iter().product();
    let mut pos = Vec::with_capacity(n);
    let mut c = vec![0usize; m];
    for _ in 0..n {
        let (mut p, mut s) = (0, 1);
        for k in 0..m {
            p += (c[k] % d[k]) * s;
            s *= d[k];
        }
        pos.push(p);
        for k in 0..m {
            c[k] += 1;
            if c[k] < nd[k] {
                break;
            }
            c[k] = 0;
        }
    }
    index::take(v, &pos, norm_dims(nd))
}
fn by_rc(r: usize, c: usize, f: impl Fn(usize, usize) -> f64) -> Tensor {
    Tensor::new(vec![r, c], (0..c).flat_map(|j| (0..r).map(move |i| (i, j))).map(|(i, j)| f(i, j)).collect())
}
fn magic(n: usize) -> Tensor {
    let odd = |n: usize| {
        by_rc(n, n, |i, j| {
            let (i, j) = (i + 1, j + 1);
            let a = (i + j + n - (n + 3) / 2) % n;
            let b = (i + 2 * j + n - 2) % n;
            (n * a + b + 1) as f64
        })
    };
    if n < 3 {
        return if n == 1 { Tensor::scalar(1.0) } else { Tensor::new(vec![n, n], if n == 2 { vec![1.0, 4.0, 3.0, 2.0] } else { vec![] }) };
    }
    if n % 2 == 1 {
        return odd(n);
    }
    if n % 4 == 0 {
        return by_rc(n, n, |i, j| {
            let v = (i * n + j + 1) as f64;
            let k = |x: usize| (x + 1) % 4 / 2;
            if k(i) == k(j) { (n * n + 1) as f64 - v } else { v }
        });
    }
    let p = n / 2;
    let m = odd(p);
    let pp = (p * p) as f64;
    let mut t = by_rc(n, n, |i, j| m.at(i % p, j % p) + pp * match (i < p, j < p) { (true, true) => 0.0, (true, false) => 2.0, (false, true) => 3.0, _ => 1.0 });
    let k = (n - 2) / 4;
    let cols: Vec<usize> = (0..k).chain(n - k + 1..n).collect();
    for i in 0..p {
        for &j in &cols {
            // The middle row shifts its swapped columns by one.
            let j = if i == k && j < k { j + 1 } else { j };
            t.re.swap(i + j * n, i + p + j * n);
        }
    }
    t
}

/// Sort order of a slice; NaN goes last ascending and first descending.
pub fn order(v: &[f64], desc: bool) -> Vec<usize> {
    let mut ix: Vec<usize> = (0..v.len()).collect();
    ix.sort_by(|&i, &j| {
        let (a, b) = if desc { (v[j], v[i]) } else { (v[i], v[j]) };
        a.partial_cmp(&b).unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()))
    });
    ix
}
fn type_is(v: &Value, k: &str) -> bool {
    match k {
        "numeric" => v.is_numeric() || matches!(v, Value::Sparse(s) if !s.logical),
        "float" => matches!(v, Value::Num(t) if t.class.is_float()) || matches!(v, Value::Sparse(s) if !s.logical),
        k if matches!(v, Value::Obj(_)) => matches!(v, Value::Obj(o) if o.cls.is_a(k)),
        "handle" => matches!(v, Value::Map(_)),
        "integer" => matches!(v, Value::Num(t) if t.class.is_int()),
        k => v.class_name() == k,
    }
}
fn predicate(v: &Value, f: impl Fn(f64) -> bool) -> R<Vec<Value>> {
    match v {
        Value::Num(t) => one(Value::logical(t.dims.clone(), (0..t.re.len()).map(|i| f(t.re[i]) || (t.im.is_some() && f(t.imag(i)))).collect())),
        v => one(Value::logical(v.dims(), vec![false; v.numel()])),
    }
}

pub fn register(t: &mut Table) {
    def!(t, "zeros", 0, 99, |it, a, n| filled(&mut a, 0.0));
    def!(t, "ones", 0, 99, |it, a, n| filled(&mut a, 1.0));
    def!(t, "nan" | "NaN" | "NA", 0, 99, |it, a, n| filled(&mut a, f64::NAN));
    def!(t, "inf" | "Inf", 0, 99, |it, a, n| filled(&mut a, f64::INFINITY));
    def!(t, "pi", 0, 0, |it, a, n| one(std::f64::consts::PI));
    def!(t, "i" | "j" | "I" | "J", 0, 0, |it, a, n| one(Tensor::complex(vec![1, 1], vec![0.0], vec![1.0])));
    def!(t, "eps", 0, 1, |it, a, n| match a.first() {
        None => one(f64::EPSILON),
        Some(v) if v.is_text() => one(if v.str()? == "single" { f32::EPSILON as f64 } else { f64::EPSILON }),
        Some(v) => {
            let t = num(v)?;
            one(Tensor::new(t.dims.clone(), t.re.iter().map(|x| { let x = x.abs(); if x < f64::MIN_POSITIVE { 5e-324 } else { f64::from_bits(x.to_bits() + 1) - x } }).collect()))
        }
    });
    def!(t, "realmax", 0, 1, |it, a, n| one(f64::MAX));
    def!(t, "realmin", 0, 1, |it, a, n| one(f64::MIN_POSITIVE));
    def!(t, "flintmax", 0, 1, |it, a, n| one(9007199254740992.0));
    fn limits(a: &[Value], hi: bool) -> R<Vec<Value>> {
        let c = match a.first() {
            None => Class::Int32,
            Some(v) => Class::from_name(&v.str_opt().unwrap_or(v.class_name().into())).filter(|c| c.is_int()).ok_or_else(|| MError::new("", "Invalid integer class name."))?,
        };
        let r = c.int_range().unwrap();
        one(Tensor::with_class(vec![1, 1], vec![if hi { r.1 } else { r.0 }], c))
    }
    def!(t, "intmax", 0, 1, |it, a, n| limits(&a, true));
    def!(t, "intmin", 0, 1, |it, a, n| limits(&a, false));
    def!(t, "true", 0, 99, |it, a, n| {
        let d = size_args(&a)?;
        let k = checked_numel(&d)?;
        one(Value::logical(d, vec![true; k]))
    });
    def!(t, "false", 0, 99, |it, a, n| {
        let d = size_args(&a)?;
        let k = checked_numel(&d)?;
        one(Value::logical(d, vec![false; k]))
    });
    def!(t, "eye", 0, 3, |it, a, n| {
        if a.last().is_some_and(|v| v.is_text()) {
            a.pop();
        }
        let d = size_args(&a)?;
        one(by_rc(d[0], d[1], |i, j| (i == j) as u8 as f64))
    });
    def!(t, "rand", 0, 99, |it, a, n| random(&mut a, || it.rng.rand()));
    def!(t, "randn", 0, 99, |it, a, n| random(&mut a, || it.rng.randn()));
    def!(t, "randi", 1, 99, |it, a, n| {
        let l = a.remove(0);
        let l = num(&l)?;
        if l.re.is_empty() || l.re.iter().any(|x| !x.is_finite()) {
            return err("First input must be a positive scalar integer value IMAX, or two integer values [IMIN IMAX].");
        }
        let (lo, hi) = if l.re.len() > 1 { (l.re[0], l.re[1]) } else { (1.0, l.re[0]) };
        if hi < lo {
            return err("First input must be a positive scalar integer value IMAX, or two integer values [IMIN IMAX] with IMIN less than or equal to IMAX.");
        }
        random(&mut a, || lo + (it.rng.rand() * (hi - lo + 1.0)).floor())
    });
    def!(t, "randperm", 1, 2, |it, a, n| {
        let m = a[0].index_size()?;
        let k = a.get(1).map_or(Ok(m), |v| v.index_size())?;
        let r: Vec<f64> = (0..m).map(|_| it.rng.rand()).collect();
        one(Tensor::row(order(&r, false).into_iter().take(k).map(|x| x as f64 + 1.0).collect()))
    });
    def!(t, "rng", 0, 2, |it, a, n| {
        let old = it.rng.clone();
        match a.first() {
            None => {}
            Some(Value::Struct(s)) => {
                // A structure that rng returned before
                let (Some(k), Some(v)) = (s.get("Seed"), s.get("State")) else {
                    return err("The settings must come from an earlier call of rng.");
                };
                it.rng = Rng::restore(k.scalar()? as u32, num(v)?).ok_or_else(|| MError::new("MATLAB:rng:badSettings", "The settings must come from an earlier call of rng."))?;
            }
            Some(v) => match v.str_opt().as_deref() {
                Some("shuffle") => {
                    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.subsec_nanos() ^ d.as_secs() as u32);
                    it.rng = Rng::new(s)
                }
                Some(_) => it.rng = Rng::new(0),
                None => it.rng = Rng::new(v.scalar()? as u32),
            },
        }
        if n > 0 || a.is_empty() {
            let mut s = StructArr::from_pairs(vec![("Type", "twister".into()), ("Seed", (old.seed as f64).into()), ("State", old.state().into())]);
            s.cls = None;
            return one(s);
        }
        Ok(vec![])
    });
    def!(t, "linspace", 2, 3, |it, a, n| {
        let (x, y) = (a[0].scalar()?, a[1].scalar()?);
        let k = a.get(2).map_or(Ok(100), |v| v.index_size())?;
        one(Tensor::row((0..k).map(|i| if i + 1 == k { y } else { x + (y - x) * i as f64 / (k - 1) as f64 }).collect()))
    });
    def!(t, "logspace", 2, 3, |it, a, n| {
        let (x, y) = (a[0].scalar()?, a[1].scalar()?);
        let k = a.get(2).map_or(Ok(50), |v| v.index_size())?;
        one(Tensor::row((0..k).map(|i| 10f64.powf(if i + 1 == k { y } else { x + (y - x) * i as f64 / (k - 1) as f64 })).collect()))
    });
    def!(t, "magic", 1, 1, |it, a, n| one(magic(a[0].index_size()?)));
    def!(t, "hilb", 1, 1, |it, a, n| {
        let m = a[0].index_size()?;
        one(by_rc(m, m, |i, j| 1.0 / (i + j + 1) as f64))
    });
    def!(t, "pascal", 1, 1, |it, a, n| {
        let m = a[0].index_size()?;
        one(by_rc(m, m, |i, j| (1..=i).fold(1.0, |r: f64, k| (r * (j + k) as f64 / k as f64).round())))
    });
    def!(t, "vander", 1, 1, |it, a, n| {
        let v = num(&a[0])?.re.clone();
        let m = v.len();
        one(by_rc(m, m, |i, j| ops::pow(v[i], (m - 1 - j) as f64)))
    });
    def!(t, "toeplitz", 1, 2, |it, a, n| {
        let c = num(&a[0])?.re.clone();
        let r = a.get(1).map_or(Ok(c.clone()), |v| num(v).map(|t| t.re.clone()))?;
        one(by_rc(c.len(), r.len(), |i, j| if i >= j { c[i - j] } else { r[j - i] }))
    });
    def!(t, "hankel", 1, 2, |it, a, n| {
        let c = num(&a[0])?.re.clone();
        let r = a.get(1).map_or(Ok(vec![0.0; c.len()]), |v| num(v).map(|t| t.re.clone()))?;
        one(by_rc(c.len(), r.len(), |i, j| if i + j < c.len() { c[i + j] } else { r[i + j + 1 - c.len()] }))
    });

    // --- size and shape ---
    def!(t, "size", 1, 99, |it, a, n| {
        let d = a[0].dims();
        if a.len() > 1 {
            let mut v = vec![];
            for x in &a[1..] {
                for k in &num(x)?.re {
                    if !(*k >= 1.0) {
                        return err("Dimension argument must be a positive integer scalar or a vector of positive integers.");
                    }
                    v.push(d.get(*k as usize - 1).copied().unwrap_or(1) as f64);
                }
            }
            return if n > 1 { Ok(v.into_iter().map(Value::from).collect()) } else { one(Tensor::row(v)) };
        }
        if n <= 1 {
            return one(Tensor::row(d.iter().map(|x| *x as f64).collect()));
        }
        Ok((0..n).map(|k| if k + 1 == n { (d.get(k..).map_or(1, |x| x.iter().product::<usize>()) as f64).into() } else { (d.get(k).copied().unwrap_or(1) as f64).into() }).collect())
    });
    def!(t, "numel", 1, 1, |it, a, n| one(a[0].numel() as f64));
    def!(t, "length", 1, 1, |it, a, n| one(if a[0].is_empty() { 0.0 } else { *a[0].dims().iter().max().unwrap() as f64 }));
    def!(t, "ndims", 1, 1, |it, a, n| one(a[0].dims().len() as f64));
    def!(t, "height" | "rows", 1, 1, |it, a, n| one(a[0].dims()[0] as f64));
    def!(t, "width" | "columns", 1, 1, |it, a, n| one(a[0].dims()[1] as f64));
    def!(t, "isempty", 1, 1, |it, a, n| one(a[0].is_empty()));
    def!(t, "isscalar", 1, 1, |it, a, n| one(a[0].numel() == 1));
    def!(t, "isvector", 1, 1, |it, a, n| one(is_vector(&a[0].dims()) && a[0].numel() > 0));
    def!(t, "isrow", 1, 1, |it, a, n| one(a[0].dims().len() == 2 && a[0].dims()[0] == 1));
    def!(t, "iscolumn", 1, 1, |it, a, n| one(a[0].dims().len() == 2 && a[0].dims()[1] == 1));
    def!(t, "ismatrix", 1, 1, |it, a, n| one(a[0].dims().len() == 2));
    def!(t, "issquare", 1, 1, |it, a, n| one(a[0].dims().len() == 2 && a[0].dims()[0] == a[0].dims()[1]));
    def!(t, "reshape", 2, 99, |it, a, n| {
        let total = a[0].numel();
        let d = if a.len() == 2 {
            num(&a[1])?.re.iter().map(|x| *x as usize).collect()
        } else {
            let known: usize = a[1..].iter().filter(|v| !v.is_empty()).map(|v| v.index_size()).collect::<R<Vec<_>>>()?.iter().product();
            a[1..].iter().map(|v| if v.is_empty() { Ok(total / known.max(1)) } else { v.index_size() }).collect::<R<Vec<_>>>()?
        };
        if d.iter().product::<usize>() != total {
            return err_id("MATLAB:getReshapeDims:notSameNumel", "Number of elements must not change. Use [] as one of the size inputs to automatically calculate the appropriate size for that dimension.");
        }
        one(a[0].reshape(d))
    });
    def!(t, "squeeze", 1, 1, |it, a, n| {
        let d = a[0].dims();
        if d.len() <= 2 {
            return Ok(a);
        }
        let mut k: Vec<usize> = d.into_iter().filter(|x| *x != 1).collect();
        if k.len() == 1 {
            k.push(1);
        }
        one(a[0].reshape(k))
    });
    def!(t, "vec", 1, 1, |it, a, n| one(a[0].reshape(vec![a[0].numel(), 1])));
    def!(t, "horzcat", 0, 999, |it, a, n| one(index::concat(1, a)?));
    def!(t, "vertcat", 0, 999, |it, a, n| one(index::concat(0, a)?));
    def!(t, "cat", 1, 999, |it, a, n| {
        let d = a.remove(0).scalar()?;
        if d < 1.0 || !d.is_finite() || d > 64.0 {
            return err("Dimension for concatenation must be a positive integer.");
        }
        one(index::concat(d as usize - 1, a)?)
    });
    def!(t, "repmat", 2, 99, |it, a, n| {
        let r = size_args(&a[1..])?;
        check_size(&[a[0].numel(), r.iter().product()])?;
        one(repmat(&a[0], &r))
    });
    def!(t, "repelem", 2, 3, |it, a, n| {
        let d = a[0].dims();
        let expand = |len: usize, v: &Value| -> R<Vec<usize>> {
            let r = &num(v)?.re;
            if r.len() != 1 && r.len() != len {
                return err("Replication factors must be a scalar or match the dimension length.");
            }
            check_size(&[len, r.iter().fold(0.0f64, |m, x| m.max(*x)) as usize])?;
            Ok((0..len).flat_map(|i| std::iter::repeat(i).take(r[if r.len() == 1 { 0 } else { i }].max(0.0) as usize)).collect())
        };
        if a.len() == 2 {
            let p = expand(a[0].numel(), &a[1])?;
            let l = p.len();
            return one(index::take(&a[0], &p, if d[0] == 1 { vec![1, l] } else { vec![l, 1] }));
        }
        let (r, c) = (expand(d[0], &a[1])?, expand(d[1], &a[2])?);
        let h = d[0];
        let p: Vec<usize> = c.iter().flat_map(|j| r.iter().map(move |i| i + j * h)).collect();
        one(index::take(&a[0], &p, vec![r.len(), c.len()]))
    });
    def!(t, "permute", 2, 2, |it, a, n| {
        let p: Vec<usize> = num(&a[1])?.re.iter().map(|x| (*x as usize).wrapping_sub(1)).collect();
        one(permute(&a[0], &p)?)
    });
    def!(t, "ipermute", 2, 2, |it, a, n| {
        let p: Vec<usize> = num(&a[1])?.re.iter().map(|x| (*x as usize).wrapping_sub(1)).collect();
        let mut q = vec![0; p.len()];
        for (i, k) in p.iter().enumerate() {
            if *k >= q.len() {
                return err("ORDER must contain each dimension of the array exactly once.");
            }
            q[*k] = i;
        }
        one(permute(&a[0], &q)?)
    });
    def!(t, "fliplr", 1, 1, |it, a, n| one(remap(&a[0], 1, |k, n| n - 1 - k)));
    def!(t, "flipud", 1, 1, |it, a, n| one(remap(&a[0], 0, |k, n| n - 1 - k)));
    def!(t, "flip", 1, 2, |it, a, n| {
        let d = dim_arg(&a, 1)?.unwrap_or_else(|| first_dim(&a[0].dims()));
        one(remap(&a[0], d, |k, n| n - 1 - k))
    });
    def!(t, "rot90", 1, 2, |it, a, n| {
        let k = a.get(1).map_or(Ok(1.0), |v| v.scalar())?.rem_euclid(4.0) as usize;
        let mut v = a[0].clone();
        for _ in 0..k {
            v = remap(&ops::transpose(&v, false)?, 0, |k, n| n - 1 - k);
        }
        one(v)
    });
    def!(t, "circshift", 2, 3, |it, a, n| {
        let k = num(&a[1])?.re.clone();
        let mut v = a[0].clone();
        let d0 = dim_arg(&a, 2)?.unwrap_or_else(|| first_dim(&a[0].dims()));
        for (i, s) in k.iter().enumerate() {
            let d = if k.len() == 1 { d0 } else { i };
            v = remap(&v, d, |p, n| (p as i64 - *s as i64).rem_euclid(n as i64) as usize);
        }
        one(v)
    });
    def!(t, "diag", 1, 2, |it, a, n| {
        let t = num(&a[0])?;
        let k = a.get(1).map_or(Ok(0.0), |v| v.scalar())? as i64;
        let (up, dn) = (k.max(0) as usize, k.saturating_neg().max(0) as usize);
        if t.is_vector() || t.re.is_empty() {
            let m = t.re.len();
            let s = m.saturating_add(up).saturating_add(dn);
            check_size(&[s, s])?;
            let mut r = Tensor::with_class(vec![s, s], vec![0.0; s * s], t.class);
            r.im = t.im.as_ref().map(|_| vec![0.0; s * s]);
            for i in 0..m {
                let p = i + dn + (i + up) * s;
                r.re[p] = t.re[i];
                if let Some(im) = &mut r.im {
                    im[p] = t.imag(i);
                }
            }
            return one(r);
        }
        let (r, c) = (t.rows(), t.cols());
        let p: Vec<usize> = (0..r.max(c)).filter(|i| i + dn < r && i + up < c).map(|i| i + dn + (i + up) * r).collect();
        let l = p.len();
        one(index::take(&a[0], &p, vec![l, 1]))
    });
    fn tri(a: &[Value], keep: fn(i64, i64) -> bool) -> R<Vec<Value>> {
        let mut t = num(&a[0])?.clone();
        let k = a.get(1).map_or(Ok(0.0), |v| v.scalar())? as i64;
        let r = t.rows();
        for p in 0..t.re.len() {
            if !keep((p / r) as i64 - (p % r) as i64, k) {
                t.re[p] = 0.0;
                if let Some(im) = &mut t.im {
                    im[p] = 0.0;
                }
            }
        }
        one(t)
    }
    def!(t, "triu", 1, 2, |it, a, n| tri(&a, |d, k| d >= k));
    def!(t, "tril", 1, 2, |it, a, n| tri(&a, |d, k| d <= k));
    def!(t, "meshgrid", 1, 3, |it, a, n| {
        let v: Vec<Vec<f64>> = a.iter().map(|x| num(x).map(|t| t.re.clone())).collect::<R<_>>()?;
        let (x, y) = (&v[0], v.get(1).unwrap_or(&v[0]));
        let (r, c) = (y.len(), x.len());
        if n <= 2 && a.len() < 3 {
            return Ok(vec![by_rc(r, c, |_, j| x[j]).into(), by_rc(r, c, |i, _| y[i]).into()]);
        }
        let z = v.get(2).unwrap_or(x);
        let mk = |f: &dyn Fn(usize, usize, usize) -> f64| {
            let mut o = Vec::with_capacity(r * c * z.len());
            for k in 0..z.len() {
                for j in 0..c {
                    for i in 0..r {
                        o.push(f(i, j, k));
                    }
                }
            }
            Value::from(Tensor::new(norm_dims(vec![r, c, z.len()]), o))
        };
        Ok(vec![mk(&|_, j, _| x[j]), mk(&|i, _, _| y[i]), mk(&|_, _, k| z[k])])
    });
    def!(t, "ndgrid", 1, 99, |it, a, n| {
        let mut v: Vec<Tensor> = a.iter().map(|x| num(x).map(|t| t.clone())).collect::<R<_>>()?;
        if v.len() == 1 {
            v = vec![v[0].clone(); n.max(2)];
        }
        if n > v.len() {
            return err("Too many output arguments.");
        }
        let d: Vec<usize> = v.iter().map(|t| t.re.len()).collect();
        let all = d.iter().product();
        let mut each = 1;
        let mut o = vec![];
        for t in &v {
            let m = t.re.len();
            let r = Tensor::with_class(norm_dims(d.clone()), (0..all).map(|k| t.re[k / each % m]).collect(), t.class);
            each *= m;
            o.push(r.into());
        }
        Ok(o)
    });
    def!(t, "sub2ind", 2, 99, |it, a, n| {
        let d = num(&a[0])?.re.clone();
        let f = num(&a[1])?;
        let mut r = Tensor::new(f.dims.clone(), vec![1.0; f.re.len()]);
        let mut s = 1.0;
        for (k, v) in a[1..].iter().enumerate() {
            let v = num(v)?;
            if v.re.len() != f.re.len() {
                return err("The subscript vectors must all be of the same size.");
            }
            for (i, x) in v.re.iter().enumerate() {
                if !(*x >= 1.0) || *x > d.get(k).copied().unwrap_or(1.0) {
                    return err_id("MATLAB:sub2ind:IndexOutOfRange", "Out of range subscript.");
                }
                r.re[i] += (x - 1.0) * s;
            }
            s *= d.get(k).copied().unwrap_or(1.0);
        }
        one(r)
    });
    def!(t, "ind2sub", 2, 2, |it, a, n| {
        let d = num(&a[0])?.re.clone();
        let ix = num(&a[1])?;
        if ix.re.iter().any(|x| *x > d.iter().product::<f64>()) {
            return err_id("MATLAB:ind2sub:IndexOutOfRange", "Index out of range.");
        }
        let n = n.max(1);
        let mut out = vec![ix.map(|_| 0.0); n];
        for (i, x) in ix.re.iter().enumerate() {
            let mut r = x - 1.0;
            for (k, o) in out.iter_mut().enumerate() {
                let s = d.get(k).copied().unwrap_or(1.0);
                if k + 1 == n {
                    o.re[i] = r + 1.0;
                } else {
                    o.re[i] = r % s + 1.0;
                    r = (r / s).floor();
                }
            }
        }
        Ok(out.into_iter().map(Value::from).collect())
    });
    def!(t, "kron", 2, 2, |it, a, n| {
        let (x, y) = (num(&a[0])?, num(&a[1])?);
        let (p, q) = (y.rows(), y.cols());
        check_size(&[x.re.len(), y.re.len()])?;
        one(by_rc(x.rows() * p, x.cols() * q, |i, j| x.at(i / p, j / q) * y.at(i % p, j % q)))
    });

    // --- reductions ---
    def!(t, "sum", 1, 5, |it, a, n| {
        let o = red(&mut a, 1)?;
        let s = |v: &[f64]| if o.omit { v.iter().filter(|x| !x.is_nan()).sum() } else { v.iter().sum::<f64>() + 0.0 };
        let mut r = reduce(&o.t, o.dim, s);
        if let Some(im) = &o.t.im {
            r.im = Some(reduce(&Tensor::new(o.t.dims.clone(), im.clone()), o.dim, s).re);
            r.simplify();
        }
        one(r.fit_class(sum_class(o.t.class)))
    });
    def!(t, "prod", 1, 5, |it, a, n| {
        if num(&a[0])?.im.is_some() {
            let t = num(&a[0])?;
            let r = (0..t.re.len()).fold((1.0, 0.0), |p, i| ops::cmul(p, (t.re[i], t.imag(i))));
            return one(Tensor::complex(vec![1, 1], vec![r.0], vec![r.1]));
        }
        reducer(&mut a, 1, sum_class, |v| v.iter().product())
    });
    def!(t, "sumsq", 1, 2, |it, a, n| reducer(&mut a, 1, sum_class, |v| v.iter().map(|x| x * x).sum()));
    def!(t, "mean", 1, 5, |it, a, n| {
        if num(&a[0])?.im.is_some() {
            let t = num(&a[0])?.clone();
            let d = dim_arg(&a, 1)?;
            let mut r = reduce(&t, d, mean);
            r.im = Some(reduce(&Tensor::new(t.dims.clone(), t.im.clone().unwrap()), d, mean).re);
            return one(r);
        }
        reducer(&mut a, 1, |c| if c == Class::Single { c } else { Class::Double }, mean)
    });
    def!(t, "median", 1, 5, |it, a, n| reducer(&mut a, 1, sum_class, median));
    def!(t, "mode", 1, 2, |it, a, n| {
        reducer(&mut a, 1, sum_class, |v| {
            let mut s: Vec<f64> = v.iter().copied().filter(|x| !x.is_nan()).collect();
            s.sort_by(f64::total_cmp);
            let (mut best, mut bc, mut i) = (f64::NAN, 0, 0);
            while i < s.len() {
                let c = s[i..].iter().take_while(|x| **x == s[i]).count();
                if c > bc {
                    (best, bc) = (s[i], c);
                }
                i += c;
            }
            best
        })
    });
    def!(t, "var", 1, 5, |it, a, n| {
        let w = a.get(1).filter(|v| !v.is_empty() && !v.is_text()).map_or(Ok(0.0), |v| v.scalar())?;
        reducer(&mut a, 2, |_| Class::Double, move |v| variance(v, w))
    });
    def!(t, "std", 1, 5, |it, a, n| {
        let w = a.get(1).filter(|v| !v.is_empty() && !v.is_text()).map_or(Ok(0.0), |v| v.scalar())?;
        reducer(&mut a, 2, |_| Class::Double, move |v| variance(v, w).sqrt())
    });
    def!(t, "range", 1, 2, |it, a, n| reducer(&mut a, 1, sum_class, |v| v.iter().fold(f64::NEG_INFINITY, |m, x| m.max(*x)) - v.iter().fold(f64::INFINITY, |m, x| m.min(*x))));
    def!(t, "any", 1, 3, |it, a, n| reducer(&mut a, 1, |_| Class::Logical, |v| v.iter().any(|x| *x != 0.0 && !x.is_nan()) as u8 as f64));
    def!(t, "all", 1, 3, |it, a, n| reducer(&mut a, 1, |_| Class::Logical, |v| v.iter().all(|x| *x != 0.0) as u8 as f64));
    def!(t, "nnz", 1, 1, |it, a, n| one(num(&a[0])?.re.iter().filter(|x| **x != 0.0).count() as f64));
    def!(t, "max", 1, 5, |it, a, n| extremum(&mut a, n, |x, y| x > y));
    def!(t, "min", 1, 5, |it, a, n| extremum(&mut a, n, |x, y| x < y));
    def!(t, "bounds", 1, 2, |it, a, n| Ok(vec![extremum(&mut a.clone(), 1, |x, y| x < y)?.remove(0), extremum(&mut a, 1, |x, y| x > y)?.remove(0)]));
    def!(t, "cumsum", 1, 2, |it, a, n| cumulative(&a, |x, y| x + y));
    def!(t, "cumprod", 1, 2, |it, a, n| cumulative(&a, |x, y| x * y));
    def!(t, "cummax", 1, 2, |it, a, n| cumulative(&a, f64::max));
    def!(t, "cummin", 1, 2, |it, a, n| cumulative(&a, f64::min));
    def!(t, "diff", 1, 3, |it, a, n| {
        let k = a.get(1).filter(|v| !v.is_empty()).map_or(Ok(1), |v| v.index_size())?;
        let d = dim_arg(&a, 2)?;
        let mut t = num(&a[0])?.clone();
        t.class = sum_class(t.class);
        for _ in 0..k {
            let c = t.class;
            t = along(&t, d, |v| v.windows(2).map(|w| w[1] - w[0]).collect()).fit_class(c);
        }
        one(t)
    });
    def!(t, "find", 1, 3, |it, a, n| {
        let t = num(&a[0])?;
        let mut ix: Vec<usize> = (0..t.re.len()).filter(|i| t.re[*i] != 0.0 || t.imag(*i) != 0.0).collect();
        if let Some(k) = a.get(1) {
            let k = k.index_size()?;
            if a.get(2).and_then(|v| v.str_opt()).as_deref() == Some("last") {
                ix = ix.split_off(ix.len().saturating_sub(k));
            } else {
                ix.truncate(k);
            }
        }
        let l = ix.len();
        let shape = if t.dims.len() == 2 && t.dims[0] == 1 && t.dims[1] != 1 { vec![1, l] } else if t.dims == [0, 0] { vec![0, 0] } else { vec![l, 1] };
        let mk = |f: &dyn Fn(usize) -> f64| Value::from(Tensor::new(shape.clone(), ix.iter().map(|i| f(*i)).collect()));
        if n <= 1 {
            return Ok(vec![mk(&|i| i as f64 + 1.0)]);
        }
        let r = t.rows();
        Ok(vec![mk(&|i| (i % r) as f64 + 1.0), mk(&|i| (i / r) as f64 + 1.0), mk(&|i| t.re[i])])
    });
    def!(t, "sort", 1, 4, |it, a, n| {
        let desc = take_flag(&mut a, "descend");
        take_flag(&mut a, "ascend");
        let v = a[0].clone();
        let dim = dim_arg(&a, 1)?;
        if !matches!(v, Value::Num(_)) {
            let s = v.str_list()?;
            let mut ix: Vec<usize> = (0..s.len()).collect();
            ix.sort_by(|i, j| if desc { s[*j].cmp(&s[*i]) } else { s[*i].cmp(&s[*j]) });
            return Ok(vec![index::take(&v, &ix, v.dims()), Tensor::new(v.dims(), ix.iter().map(|x| *x as f64 + 1.0).collect()).into()]);
        }
        let t = num(&v)?;
        let key: Vec<f64> = if t.im.is_some() { (0..t.re.len()).map(|i| t.re[i].hypot(t.imag(i))).collect() } else { t.re.clone() };
        let mut pos: Vec<usize> = (0..key.len()).collect();
        let mut ix = vec![0.0; key.len()];
        for (s, st, m) in fibers(&t.dims, dim.unwrap_or_else(|| first_dim(&t.dims))) {
            let f: Vec<f64> = (0..m).map(|k| key[s + k * st]).collect();
            for (k, o) in order(&f, desc).into_iter().enumerate() {
                pos[s + k * st] = s + o * st;
                ix[s + k * st] = o as f64 + 1.0;
            }
        }
        Ok(vec![index::take(&v, &pos, t.dims.clone()), Tensor::new(t.dims.clone(), ix).into()])
    });
    def!(t, "issorted", 1, 1, |it, a, n| match &a[0] {
        Value::Num(t) => one(t.re.windows(2).all(|w| w[0] <= w[1])),
        v => one(v.str_list()?.windows(2).all(|w| w[0] <= w[1])),
    });
    def!(t, "sortrows", 1, 2, |it, a, n| {
        let v = &a[0];
        let r = v.dims()[0];
        let c: usize = v.dims()[1..].iter().product();
        let cols: Vec<f64> = a.get(1).map_or(Ok((1..=c).map(|x| x as f64).collect()), |v| num(v).map(|t| t.re.clone()))?;
        if cols.iter().any(|k| !(k.abs() >= 1.0) || k.abs() as usize > c) {
            return err("Column sorting vector contains an invalid column index.");
        }
        let mut ix: Vec<usize> = (0..r).collect();
        let txt = if let Value::Num(_) = v { vec![] } else { v.str_list()? };
        ix.sort_by(|&i, &j| {
            for k in &cols {
                let cc = (k.abs() as usize - 1) * r;
                let o = match v {
                    Value::Num(t) => t.re[i + cc].total_cmp(&t.re[j + cc]),
                    _ => txt[i + cc].cmp(&txt[j + cc]),
                };
                if o.is_ne() {
                    return if *k < 0.0 { o.reverse() } else { o };
                }
            }
            std::cmp::Ordering::Equal
        });
        let p: Vec<usize> = (0..c).flat_map(|j| ix.iter().map(move |i| i + j * r)).collect();
        Ok(vec![index::take(v, &p, v.dims()), Tensor::col(ix.iter().map(|x| *x as f64 + 1.0).collect()).into()])
    });

    // --- classes ---
    macro_rules! convert { ($($name:literal => $c:ident;)+) => { $( def!(t, $name, 1, 1, |it, a, n| {
        if let Value::Str(s) = &a[0] {
            if Class::$c == Class::Double || Class::$c == Class::Single {
                return one(Tensor::new(s.dims.clone(), s.data.iter().map(|x| super::strings::str2double(x).map_or(f64::NAN, |c| c.0)).collect()).fit_class(Class::$c));
            }
        }
        match &a[0] { Value::Num(t) => one((**t).clone().fit_class(Class::$c)), v => err(format!("Conversion to {} from {} is not possible.", $name, v.class_name())) }
    }); )+ }; }
    convert!("double" => Double; "single" => Single; "int8" => Int8; "int16" => Int16; "int32" => Int32; "int64" => Int64; "uint8" => UInt8; "uint16" => UInt16; "uint32" => UInt32; "uint64" => UInt64;);
    def!(t, "logical", 1, 1, |it, a, n| {
        let t = num(&a[0])?;
        if t.re.iter().any(|x| x.is_nan()) {
            return err_id("MATLAB:nologicalnan", "NaN values cannot be converted to logicals.");
        }
        one(Value::logical(t.dims.clone(), t.re.iter().map(|x| *x != 0.0).collect()))
    });
    def!(t, "cast", 2, 3, |it, a, n| {
        if a.len() == 3 {
            if !a[1].str()?.eq_ignore_ascii_case("like") {
                return err("Use cast(x, class) or cast(x, 'like', y).");
            }
            let (x, y) = (num(&a[0])?.clone(), num(&a[2])?);
            let mut x = x.fit_class(y.class);
            if y.im.is_some() && x.im.is_none() {
                x.im = Some(vec![0.0; x.re.len()]);
            }
            return one(x);
        }
        let c = Class::from_name(&a[1].str()?).ok_or_else(|| MError::new("", "Unsupported class for conversion."))?;
        one(num(&a[0])?.clone().fit_class(c))
    });
    def!(t, "class", 1, 1, |it, a, n| one(a[0].class_name()));
    def!(t, "isa", 2, 2, |it, a, n| one(type_is(&a[0], &a[1].str()?)));
    def!(t, "isnumeric", 1, 1, |it, a, n| one(type_is(&a[0], "numeric")));
    def!(t, "isreal", 1, 1, |it, a, n| one(matches!(&a[0], Value::Num(t) if t.im.is_none()) || matches!(&a[0], Value::Sparse(s) if s.im.is_none())));
    def!(t, "iscomplex", 1, 1, |it, a, n| one(matches!(&a[0], Value::Num(t) if t.im.is_some()) || matches!(&a[0], Value::Sparse(s) if s.im.is_some())));
    def!(t, "isfloat", 1, 1, |it, a, n| one(type_is(&a[0], "float")));
    def!(t, "isinteger", 1, 1, |it, a, n| one(type_is(&a[0], "integer")));
    def!(t, "islogical" | "isbool", 1, 1, |it, a, n| one(a[0].class_name() == "logical"));
    def!(t, "ischar", 1, 1, |it, a, n| one(a[0].is_char()));
    def!(t, "isstring", 1, 1, |it, a, n| one(matches!(a[0], Value::Str(_))));
    def!(t, "iscell", 1, 1, |it, a, n| one(matches!(a[0], Value::Cell(_))));
    def!(t, "isstruct", 1, 1, |it, a, n| one(matches!(&a[0], Value::Struct(s) if s.cls.is_none())));
    def!(t, "isobject", 1, 1, |it, a, n| one(matches!(a[0], Value::Map(_) | Value::Obj(_))));
    def!(t, "issparse", 1, 1, |it, a, n| one(matches!(a[0], Value::Sparse(_))));
    def!(t, "full", 1, 1, |it, a, n| Ok(vec![crate::sparse::to_full(a.remove(0))?]));
    def!(t, "sparse", 1, 6, |it, a, n| Ok(vec![crate::sparse::build(&a)?]));
    def!(t, "isnan", 1, 1, |it, a, n| predicate(&a[0], f64::is_nan));
    def!(t, "isinf", 1, 1, |it, a, n| predicate(&a[0], f64::is_infinite));
    def!(t, "isfinite", 1, 1, |it, a, n| match &a[0] {
        Value::Num(t) => one(Value::logical(t.dims.clone(), (0..t.re.len()).map(|i| t.re[i].is_finite() && t.imag(i).is_finite()).collect())),
        v => one(Value::logical(v.dims(), vec![false; v.numel()])),
    });
    def!(t, "ismissing", 1, 1, |it, a, n| match &a[0] {
        Value::Str(s) => one(Value::logical(s.dims.clone(), s.data.iter().map(|x| x == "<missing>").collect())),
        v => predicate(v, f64::is_nan),
    });
    def!(t, "isequal", 2, 99, |it, a, n| one(a.windows(2).all(|w| equal(&w[0], &w[1]))));
    def!(t, "isequaln", 2, 99, |it, a, n| one(a.windows(2).all(|w| same(&w[0], &w[1], true))));
}

pub fn equal(a: &Value, b: &Value) -> bool {
    same(a, b, false)
}
/// Same size and contents; `nan` makes NaN equal to itself.
pub fn same(a: &Value, b: &Value, nan: bool) -> bool {
    let eq = |p: f64, q: f64| p == q || (nan && p.is_nan() && q.is_nan());
    match (a, b) {
        (Value::Num(x), Value::Num(y)) => x.dims == y.dims && (0..x.re.len()).all(|i| eq(x.re[i], y.re[i]) && eq(x.imag(i), y.imag(i))),
        (Value::Str(x), Value::Str(y)) => x.dims == y.dims && x.data == y.data,
        (Value::Str(_), _) | (_, Value::Str(_)) => matches!((a.str_opt(), b.str_opt()), (Some(x), Some(y)) if x == y),
        (Value::Cell(x), Value::Cell(y)) => x.dims == y.dims && x.data.iter().zip(&y.data).all(|(p, q)| same(p, q, nan)),
        (Value::Struct(x), Value::Struct(y)) => {
            x.elems.dims == y.elems.dims
                && x.keys.len() == y.keys.len()
                && x.keys.iter().enumerate().all(|(i, k)| y.key(k).is_some_and(|j| x.elems.data.iter().zip(&y.elems.data).all(|(p, q)| same(&p[i], &q[j], nan))))
        }
        (Value::Func(x), Value::Func(y)) => std::rc::Rc::ptr_eq(x, y) || (matches!((&**x, &**y), (FuncValue::Named(p, _), FuncValue::Named(q, _)) if p == q)),
        (Value::Map(x), Value::Map(y)) => std::rc::Rc::ptr_eq(x, y),
        (Value::Obj(x), Value::Obj(y)) => x.same(y, nan),
        (Value::Sym(_), _) | (_, Value::Sym(_)) => crate::sym::same(a, b),
        (Value::Sparse(_), Value::Sparse(_) | Value::Num(_)) | (Value::Num(_), Value::Sparse(_)) => match (crate::sparse::to_full(a.clone()), crate::sparse::to_full(b.clone())) {
            (Ok(x), Ok(y)) => same(&x, &y, nan),
            _ => false,
        },
        _ => false,
    }
}
