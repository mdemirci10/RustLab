//! Indexing, indexed assignment, deletion and concatenation.
use crate::value::*;
use std::rc::Rc;

pub enum Idx {
    Colon,
    /// Zero-based positions plus the shape of the index array.
    List(Vec<usize>, Vec<usize>),
}
impl Idx {
    fn count(&self, dim: usize) -> usize {
        match self {
            Idx::Colon => dim,
            Idx::List(v, _) => v.len(),
        }
    }
    fn max(&self) -> usize {
        match self {
            Idx::Colon => 0,
            Idx::List(v, _) => v.iter().max().map_or(0, |m| m + 1),
        }
    }
    fn at(&self, k: usize) -> usize {
        match self {
            Idx::Colon => k,
            Idx::List(v, _) => v[k],
        }
    }
}

pub fn to_idx(v: &Value, pos: usize, n: usize) -> R<Idx> {
    let t = match v {
        Value::Num(t) => t,
        Value::Sparse(s) => return to_idx(&s.full()?.into(), pos, n),
        Value::Sym(s) => return to_idx(&crate::sym::subs_index(s)?, pos, n),
        Value::Obj(o) if o.number().is_some() => o.number().unwrap(),
        Value::Str(s) if s.data.len() == 1 && s.data[0] == ":" => return Ok(Idx::Colon),
        v => return err_id("MATLAB:badsubscript", format!("Unable to use a value of type {} as an index.", v.class_name())),
    };
    match t.class {
        Class::Char if t.re.len() == 1 && t.re[0] == 58.0 => Ok(Idx::Colon),
        Class::Logical => {
            let ix: Vec<usize> = t.re.iter().enumerate().filter(|(_, x)| **x != 0.0).map(|(i, _)| i).collect();
            let k = ix.len();
            let d = if t.dims.len() == 2 && t.dims[0] == 1 { vec![1, k] } else { vec![k, 1] };
            Ok(Idx::List(ix, d))
        }
        _ => {
            let mut ix = Vec::with_capacity(t.re.len());
            for &x in &t.re {
                if x < 1.0 || x.fract() != 0.0 || !x.is_finite() || t.im.is_some() {
                    let place = if n > 1 { format!("Index in position {} is invalid. ", pos + 1) } else { String::new() };
                    return err_id("MATLAB:badsubscript", format!("{place}Array indices must be positive integers or logical values."));
                }
                ix.push(x as usize - 1);
            }
            Ok(Idx::List(ix, t.dims.clone()))
        }
    }
}

pub fn to_idxs(args: &[Value]) -> R<Vec<Idx>> {
    args.iter().enumerate().map(|(i, a)| to_idx(a, i, args.len())).collect()
}

/// View `dims` through exactly `n` subscripts, folding trailing dimensions.
fn eff_dims(dims: &[usize], n: usize) -> Vec<usize> {
    let mut d = dims.to_vec();
    while d.len() < n {
        d.push(1);
    }
    if d.len() > n {
        let tail: usize = d[n - 1..].iter().product();
        d.truncate(n);
        d[n - 1] = tail;
    }
    d
}

fn positions(idx: &[Idx], counts: &[usize], eff: &[usize]) -> Vec<usize> {
    let total: usize = counts.iter().product();
    let mut out = Vec::with_capacity(total);
    if total == 0 {
        return out;
    }
    let mut strides = vec![1usize; eff.len()];
    for k in 1..eff.len() {
        strides[k] = strides[k - 1] * eff[k - 1];
    }
    let mut ctr = vec![0usize; idx.len()];
    loop {
        let base: usize = (1..idx.len()).map(|k| idx[k].at(ctr[k]) * strides[k]).sum();
        for i in 0..counts[0] {
            out.push(base + idx[0].at(i));
        }
        let mut k = 1;
        loop {
            if k >= idx.len() {
                return out;
            }
            ctr[k] += 1;
            if ctr[k] < counts[k] {
                break;
            }
            ctr[k] = 0;
            k += 1;
        }
    }
}

/// Resolve a read access to (linear positions, result dims).
pub fn resolve_get(dims: &[usize], idx: &[Idx]) -> R<(Vec<usize>, Vec<usize>)> {
    let n: usize = dims.iter().product();
    if idx.is_empty() {
        return Ok(((0..n).collect(), dims.to_vec()));
    }
    if idx.len() == 1 {
        return match &idx[0] {
            Idx::Colon => Ok(((0..n).collect(), vec![n, 1])),
            Idx::List(ix, d) => {
                if idx[0].max() > n {
                    return err_id("MATLAB:badsubscript", format!("Index exceeds the number of array elements. Index must not exceed {n}."));
                }
                let shape = if is_vector(dims) && n != 1 && is_vector(d) {
                    if dims[0] == 1 { vec![1, ix.len()] } else { vec![ix.len(), 1] }
                } else {
                    d.clone()
                };
                Ok((ix.clone(), shape))
            }
        };
    }
    let eff = eff_dims(dims, idx.len());
    for (k, i) in idx.iter().enumerate() {
        if i.max() > eff[k] {
            return err_id("MATLAB:badsubscript", format!("Index in position {} exceeds array bounds. Index must not exceed {}.", k + 1, eff[k]));
        }
    }
    let counts: Vec<usize> = idx.iter().zip(&eff).map(|(i, d)| i.count(*d)).collect();
    let pos = positions(idx, &counts, &eff);
    Ok((pos, norm_dims(counts)))
}

fn gather<T: Clone>(d: &[T], pos: &[usize]) -> Vec<T> {
    pos.iter().map(|p| d[*p].clone()).collect()
}

/// `v(args...)` for non-callable values.
pub fn index(v: &Value, args: &[Value]) -> R<Value> {
    // Scalar subscripts into numeric arrays dominate loops.
    if let Value::Num(t) = v {
        if t.im.is_none() {
            if let Some(p) = scalar_pos(&t.dims, args) {
                if p < t.re.len() {
                    return Ok(Tensor::with_class(vec![1, 1], vec![t.re[p]], t.class).into());
                }
            }
        }
    }
    if let Value::Func(_) | Value::Map(_) = v {
        return err(format!("Unable to index a value of type {}.", v.class_name()));
    }
    if let Value::Sparse(s) = v {
        return crate::sparse::index(s, args);
    }
    if let Value::Sym(s) = v {
        if crate::sym::is_fun(s) {
            return crate::sym::index(s, args);
        }
    }
    let idx = to_idxs(args)?;
    let (pos, dims) = resolve_get(&v.dims(), &idx)?;
    Ok(take(v, &pos, dims))
}

/// Linear position for all-scalar in-range subscripts, otherwise None.
fn scalar_pos(dims: &[usize], args: &[Value]) -> Option<usize> {
    let one = |v: &Value| match v {
        Value::Num(t) if t.re.len() == 1 && !matches!(t.class, Class::Logical | Class::Char) => {
            let x = t.re[0];
            (x >= 1.0 && x.fract() == 0.0 && x < 9e15 && t.im.is_none()).then(|| x as usize - 1)
        }
        _ => None,
    };
    match args {
        [a] => one(a),
        [a, b] if dims.len() == 2 => {
            let (i, j) = (one(a)?, one(b)?);
            (i < dims[0] && j < dims[1]).then(|| i + j * dims[0])
        }
        _ => None,
    }
}

/// Gather elements by linear position into an array of shape `dims`.
pub fn take(v: &Value, pos: &[usize], dims: Vec<usize>) -> Value {
    match v {
        Value::Num(t) => {
            let mut r = Tensor { dims, re: gather(&t.re, pos), im: t.im.as_ref().map(|im| gather(im, pos)), class: t.class };
            r.simplify();
            r.into()
        }
        Value::Str(t) => Arr::new(dims, gather(&t.data, pos)).into(),
        Value::Cell(t) => Arr::new(dims, gather(&t.data, pos)).into(),
        Value::Struct(t) => StructArr { keys: t.keys.clone(), elems: Arr::new(dims, gather(&t.elems.data, pos)), cls: t.cls }.into(),
        Value::Sym(t) => Arr::new(dims, gather(&t.data, pos)).into(),
        Value::Obj(o) => o.each(|v| take(v, pos, dims.clone()), |e| Arr::new(dims.clone(), gather(&e.data, pos))).into(),
        Value::Sparse(s) => s.full().map_or_else(|_| Value::empty(), |t| take(&t.into(), pos, dims)),
        v => v.clone(),
    }
}

struct SetPlan {
    new_dims: Vec<usize>,
    pos: Vec<usize>,
}

fn resolve_set(dims: &[usize], idx: &[Idx], rd: &[usize]) -> R<SetPlan> {
    let n: usize = dims.iter().product();
    let rn: usize = rd.iter().product();
    if idx.len() == 1 {
        let (pos, max) = match &idx[0] {
            Idx::Colon => ((0..n).collect::<Vec<_>>(), n),
            Idx::List(ix, _) => (ix.clone(), idx[0].max()),
        };
        if rn != 1 && rn != pos.len() {
            return err_id("MATLAB:matrix:singleSubscriptNumelMismatch", "Unable to perform assignment because the left and right sides have a different number of elements.");
        }
        let new_dims = if max <= n {
            dims.to_vec()
        } else if n == 0 && !(dims.len() == 2 && dims[1] == 1) || (dims.len() == 2 && dims[0] == 1) {
            vec![1, max]
        } else if dims.len() == 2 && dims[1] == 1 {
            vec![max, 1]
        } else {
            return err_id("MATLAB:matrix:singleSubscriptNumelMismatch", "Attempt to grow array along ambiguous dimension.");
        };
        return Ok(SetPlan { new_dims, pos });
    }
    let mut eff = eff_dims(dims, idx.len());
    let fixed: usize = idx.iter().zip(&eff).filter(|(i, d)| !(matches!(i, Idx::Colon) && **d == 0)).map(|(i, d)| i.count(*d)).product();
    let folded = idx.len() < dims.len();
    let mut grew = false;
    for k in 0..idx.len() {
        let need = match &idx[k] {
            Idx::Colon if eff[k] == 0 => {
                if rn == 1 {
                    1
                } else if rd.len() == idx.len() {
                    rd[k]
                } else {
                    rn / fixed.max(1)
                }
            }
            i => i.max(),
        };
        if need > eff[k] {
            if folded && k + 1 == idx.len() {
                return err("Attempt to grow array along ambiguous dimension.");
            }
            eff[k] = need;
            grew = true;
        }
    }
    let counts: Vec<usize> = idx.iter().zip(&eff).map(|(i, d)| i.count(*d)).collect();
    if rn != 1 {
        let a: Vec<usize> = counts.iter().copied().filter(|x| *x != 1).collect();
        let b: Vec<usize> = rd.iter().copied().filter(|x| *x != 1).collect();
        if a != b {
            return err_id(
                "MATLAB:subsassigndimmismatch",
                format!("Unable to perform assignment because the size of the left side is {} and the size of the right side is {}.", dims_str(&counts, "-by-"), dims_str(rd, "-by-")),
            );
        }
    }
    let pos = positions(idx, &counts, &eff);
    let new_dims = if !grew {
        dims.to_vec()
    } else if folded {
        let mut d = dims.to_vec();
        d[..idx.len() - 1].copy_from_slice(&eff[..idx.len() - 1]);
        d
    } else {
        norm_dims(eff)
    };
    Ok(SetPlan { new_dims, pos })
}

fn resize<T: Clone>(data: &mut Vec<T>, old: &[usize], new: &[usize], fill: T) {
    if old == new {
        return;
    }
    let total: usize = new.iter().product();
    let m = old.len().max(new.len());
    let (mut o, mut w) = (old.to_vec(), new.to_vec());
    o.resize(m, 1);
    w.resize(m, 1);
    let last_changed = (0..m).rev().find(|k| o[*k] != w[*k]).unwrap();
    // Growing only the outermost used dimension keeps the existing layout.
    if data.is_empty() || (o[..last_changed] == w[..last_changed] && o[last_changed + 1..].iter().all(|x| *x == 1)) {
        data.resize(total, fill);
        return;
    }
    let mut out = vec![fill; total];
    let mut ctr = vec![0usize; m];
    for x in data.iter() {
        let mut p = 0;
        let mut s = 1;
        for k in 0..m {
            p += ctr[k] * s;
            s *= w[k];
        }
        out[p] = x.clone();
        for k in 0..m {
            ctr[k] += 1;
            if ctr[k] < o[k] {
                break;
            }
            ctr[k] = 0;
        }
    }
    *data = out;
}

fn scatter<T: Clone>(data: &mut [T], pos: &[usize], rhs: &[T]) {
    if rhs.len() == 1 {
        pos.iter().for_each(|p| data[*p] = rhs[0].clone());
    } else {
        pos.iter().zip(rhs).for_each(|(p, x)| data[*p] = x.clone());
    }
}

/// Class of an array after storing `b` elements into an `a` array.
fn assign_class(a: Class, b: Class) -> Class {
    use Class::*;
    if a == b || a.is_int() {
        a
    } else if b.is_int() {
        b
    } else if a == Single || b == Single {
        Single
    } else {
        match (a, b) {
            (Char, Double) | (Logical, Double) | (Double, _) => Double,
            (Char, _) => Char,
            (Logical, _) => b,
            _ => Double,
        }
    }
}

/// `base(args) = rhs`
pub fn assign(base: &mut Value, args: &[Value], rhs: &Value) -> R<()> {
    if let Value::Map(m) = base {
        let k = m.borrow().key(args.first().unwrap_or(&Value::empty()))?;
        m.borrow_mut().map.insert(k, rhs.clone());
        return Ok(());
    }
    // In-place scalar store.
    if let (Value::Num(t), Value::Num(r)) = (&mut *base, rhs) {
        if r.re.len() == 1 && t.im.is_none() && r.im.is_none() && (t.class == r.class || t.class.is_int() && !r.class.is_int()) {
            if let Some(p) = scalar_pos(&t.dims, args) {
                if p < t.re.len() {
                    let t = Rc::make_mut(t);
                    t.re[p] = t.class.fit(r.re[0]);
                    return Ok(());
                }
            }
        }
    }
    // f(x) = ... with symbolic variables defines a function.
    if crate::sym::has_variables(args) {
        *base = crate::sym::define(args, rhs)?;
        return Ok(());
    }
    let idx = to_idxs(args)?;
    if let Value::Sparse(s) = base {
        *base = crate::sparse::assign(s, args, rhs)?.into();
        return Ok(());
    }
    if let Value::Sparse(s) = rhs {
        return assign(base, args, &s.full()?.into());
    }
    if matches!(rhs, Value::Sym(_)) && matches!(base, Value::Num(_)) {
        *base = crate::sym::to_sym(base)?;
    }
    // Adopt the right-hand container type when the target is still empty.
    let base_empty = base.is_empty() && matches!(base, Value::Num(_));
    match (&*base, rhs) {
        (Value::Num(_), Value::Cell(_)) if base_empty => *base = Arr::<Value>::new(base.dims(), vec![]).into(),
        (Value::Num(_), Value::Struct(s)) if base_empty => *base = StructArr { keys: s.keys.clone(), elems: Arr::new(base.dims(), vec![]), cls: s.cls }.into(),
        (Value::Num(_), Value::Str(_)) if base_empty => *base = Arr::<String>::new(base.dims(), vec![]).into(),
        (Value::Num(t), Value::Str(s)) if t.class != Class::Char => {
            // x(2) = "5" stores the number.
            let v = s.data.iter().map(|x| crate::builtins::str2double(x).map_or(f64::NAN, |x| x.0)).collect();
            return assign(base, args, &Tensor::new(s.dims.clone(), v).into());
        }
        (Value::Num(t), Value::Num(_)) if base_empty && t.class == Class::Double => {
            if let Value::Num(r) = rhs {
                *base = Tensor::with_class(t.dims.clone(), vec![], r.class).into();
            }
        }
        (Value::Num(_), Value::Obj(r)) if base_empty => *base = r.none().into(),
        (Value::Num(_), Value::Func(_) | Value::Map(_)) if base_empty && idx.iter().all(|i| matches!(i, Idx::List(v, _) if v == &[0])) => {
            *base = rhs.clone();
            return Ok(());
        }
        _ => {}
    }
    let plan = resolve_set(&base.dims(), &idx, &rhs.dims())?;
    match base {
        Value::Num(t) => {
            let conv;
            let r = match rhs {
                Value::Num(r) => r,
                Value::Str(_) => {
                    conv = Rc::new(Tensor::with_class(vec![1, 1], vec![0.0], Class::Char));
                    let s = rhs.str()?;
                    if s.chars().count() != 1 {
                        return err("Unable to perform assignment because the left and right sides have a different number of elements.");
                    }
                    let mut c = (*conv).clone();
                    c.re[0] = s.chars().next().unwrap() as u32 as f64;
                    &Rc::new(c)
                }
                _ => {
                    return err(format!("Conversion to {} from {} is not possible.", t.class.name(), rhs.class_name()));
                }
            };
            let t = Rc::make_mut(t);
            let class = assign_class(t.class, r.class);
            if class != t.class {
                *t = std::mem::replace(t, Tensor::empty()).fit_class(class);
            }
            let fill = 0.0;
            let old = t.dims.clone();
            if let Some(ri) = &r.im {
                let n = t.re.len();
                let im = t.im.get_or_insert_with(|| vec![0.0; n]);
                resize(im, &old, &plan.new_dims, 0.0);
                scatter(im, &plan.pos, ri);
            } else if let Some(im) = &mut t.im {
                resize(im, &old, &plan.new_dims, 0.0);
                scatter(im, &plan.pos, &[0.0]);
            }
            resize(&mut t.re, &old, &plan.new_dims, fill);
            if r.class == class || !(class.is_int() || class == Class::Single) {
                scatter(&mut t.re, &plan.pos, &r.re);
            } else {
                let f: Vec<f64> = r.re.iter().map(|x| class.fit(*x)).collect();
                scatter(&mut t.re, &plan.pos, &f);
            }
            t.dims = plan.new_dims;
            t.simplify();
        }
        Value::Str(t) => {
            let r = to_strings(rhs)?;
            let Value::Str(r) = r else { unreachable!() };
            let t = Rc::make_mut(t);
            resize(&mut t.data, &t.dims, &plan.new_dims, "<missing>".to_string());
            scatter(&mut t.data, &plan.pos, &r.data);
            t.dims = plan.new_dims;
        }
        Value::Cell(t) => {
            let t = Rc::make_mut(t);
            resize(&mut t.data, &t.dims, &plan.new_dims, Value::empty());
            match rhs {
                Value::Cell(r) => scatter(&mut t.data, &plan.pos, &r.data),
                // c(i) = x stores x itself when a single element is addressed.
                v => scatter(&mut t.data, &plan.pos, std::slice::from_ref(v)),
            }
            t.dims = plan.new_dims;
        }
        Value::Struct(t) => {
            let Value::Struct(r) = rhs else {
                return err(format!("Conversion to struct from {} is not possible.", rhs.class_name()));
            };
            let t = Rc::make_mut(t);
            if t.keys.is_empty() && t.elems.data.is_empty() {
                t.keys = r.keys.clone();
            }
            if t.keys.len() != r.keys.len() || !r.keys.iter().all(|k| t.key(k).is_some()) {
                return err_id("MATLAB:heterogeneousStrucAssignment", "Subscripted assignment between dissimilar structures.");
            }
            let order: Vec<usize> = t.keys.iter().map(|k| r.key(k).unwrap()).collect();
            let rd: Vec<Vec<Value>> = r.elems.data.iter().map(|e| order.iter().map(|i| e[*i].clone()).collect()).collect();
            let fill = vec![Value::empty(); t.keys.len()];
            resize(&mut t.elems.data, &t.elems.dims, &plan.new_dims, fill);
            scatter(&mut t.elems.data, &plan.pos, &rd);
            t.elems.dims = plan.new_dims;
        }
        Value::Sym(t) => {
            let Value::Sym(r) = crate::sym::to_sym(rhs)? else { unreachable!() };
            let t = Rc::make_mut(t);
            resize(&mut t.data, &t.dims, &plan.new_dims, crate::sym::zero());
            scatter(&mut t.data, &plan.pos, &r.data);
            t.dims = plan.new_dims;
        }
        Value::Obj(t) => {
            let Value::Obj(r) = rhs else {
                return err(format!("Conversion to {} from {} is not possible.", t.cls.name, rhs.class_name()));
            };
            if !Rc::ptr_eq(&t.cls, &r.cls) && !r.cls.is_a(&t.cls.name) {
                return err(format!("Conversion to {} from {} is not possible.", t.cls.name, r.cls.name));
            }
            let t = Rc::make_mut(t);
            if !t.cls.parallel.is_empty() {
                return t.zip_mut(r, |a, b| assign(a, args, b));
            }
            resize(&mut t.elems.data, &t.elems.dims, &plan.new_dims, crate::classes::Inst::Hole);
            scatter(&mut t.elems.data, &plan.pos, &r.elems.data);
            t.elems.dims = plan.new_dims;
        }
        Value::Func(_) => return err("Unable to index into a function handle for assignment."),
        Value::Map(_) | Value::Sparse(_) => unreachable!(),
    }
    Ok(())
}

/// `base(args) = []`
pub fn delete(base: &mut Value, args: &[Value]) -> R<()> {
    let idx = to_idxs(args)?;
    let dims = base.dims();
    let n: usize = dims.iter().product();
    if idx.len() == 1 {
        let (keep, nd): (Vec<usize>, Vec<usize>) = match &idx[0] {
            Idx::Colon => (vec![], vec![0, 0]),
            Idx::List(ix, _) => {
                if idx[0].max() > n {
                    return err_id("MATLAB:subsdeldimmismatch", format!("Index exceeds the number of array elements. Index must not exceed {n}."));
                }
                if ix.is_empty() {
                    return Ok(());
                }
                let mut kill = vec![false; n];
                ix.iter().for_each(|i| kill[*i] = true);
                let keep: Vec<usize> = (0..n).filter(|i| !kill[*i]).collect();
                let l = keep.len();
                (keep, if dims.len() == 2 && dims[1] == 1 && dims[0] != 1 { vec![l, 1] } else { vec![1, l] })
            }
        };
        *base = take(base, &keep, nd);
        return Ok(());
    }
    let eff = eff_dims(&dims, idx.len());
    let full = |k: usize| match &idx[k] {
        Idx::Colon => true,
        Idx::List(v, _) => {
            let mut s = vec![false; eff[k]];
            v.iter().for_each(|i| {
                if *i < eff[k] {
                    s[*i] = true
                }
            });
            s.iter().all(|x| *x)
        }
    };
    let non: Vec<usize> = (0..idx.len()).filter(|k| !matches!(idx[*k], Idx::Colon)).collect();
    let k = match non.len() {
        0 => {
            *base = take(base, &[], { let mut d = eff.clone(); d[0] = 0; d });
            return Ok(());
        }
        1 => non[0],
        _ => {
            let partial: Vec<usize> = non.iter().copied().filter(|k| !full(*k)).collect();
            match partial.len() {
                0 => non[0],
                1 => partial[0],
                _ => return err_id("MATLAB:subsdeldimmismatch", "A null assignment can have only one non-colon index."),
            }
        }
    };
    if idx[k].max() > eff[k] {
        return err_id("MATLAB:subsdeldimmismatch", format!("Index in position {} exceeds array bounds. Index must not exceed {}.", k + 1, eff[k]));
    }
    let mut kill = vec![false; eff[k]];
    if let Idx::List(v, _) = &idx[k] {
        v.iter().for_each(|i| kill[*i] = true);
    }
    let keep: Vec<usize> = (0..eff[k]).filter(|i| !kill[*i]).collect();
    let mut sel: Vec<Idx> = (0..eff.len()).map(|_| Idx::Colon).collect();
    let l = keep.len();
    sel[k] = Idx::List(keep, vec![1, l]);
    let (pos, nd) = resolve_get(&eff, &sel)?;
    *base = take(base, &pos, nd);
    Ok(())
}

/// Convert to a string array.
pub fn to_strings(v: &Value) -> R<Value> {
    Ok(match v {
        Value::Str(_) => v.clone(),
        Value::Num(t) if t.class == Class::Char => {
            let l = v.str_list()?;
            Arr::col(l).into()
        }
        Value::Num(t) => {
            let d = (0..t.re.len()).map(|i| crate::format::num_to_string(t, i)).collect();
            Arr::new(t.dims.clone(), d).into()
        }
        Value::Cell(c) => {
            let mut d = Vec::new();
            for x in &c.data {
                match to_strings(x)? {
                    Value::Str(s) if s.data.len() == 1 => d.push(s.data[0].clone()),
                    _ => return err("Conversion from cell failed. Element must be convertible to a string scalar."),
                }
            }
            Arr::new(c.dims.clone(), d).into()
        }
        Value::Func(_) => Value::string(crate::format::func_text(v)),
        v => return err(format!("Conversion to string from {} is not possible.", v.class_name())),
    })
}

/// Concatenate along `dim` (0-based). `bracket` marks `[...]` semantics.
pub fn concat(dim: usize, items: Vec<Value>) -> R<Value> {
    if items.len() == 1 {
        return Ok(items.into_iter().next().unwrap());
    }
    if items.is_empty() {
        return Ok(Value::empty());
    }
    // `missing` next to numbers is NaN.
    let gone = |v: &Value| matches!(v, Value::Str(s) if s.data.len() == 1 && s.data[0] == "<missing>");
    let number = |v: &Value| matches!(v, Value::Num(t) if t.class != Class::Char && !t.re.is_empty());
    if items.iter().any(gone) && items.iter().any(number) && items.iter().all(|v| gone(v) || number(v)) {
        return concat(dim, items.into_iter().map(|v| if gone(&v) { f64::NAN.into() } else { v }).collect());
    }
    if items.iter().any(|v| matches!(v, Value::Sparse(_))) && items.iter().all(|v| matches!(v, Value::Sparse(_) | Value::Num(_))) {
        return crate::sparse::concat(dim, &items);
    }
    let any_cell = items.iter().any(|v| matches!(v, Value::Cell(_)));
    let any_struct = items.iter().any(|v| matches!(v, Value::Struct(_)));
    let any_str = items.iter().any(|v| matches!(v, Value::Str(_)));
    if items.iter().any(|v| matches!(v, Value::Func(_))) && !any_cell {
        return err_id("MATLAB:catenate:notAllowed", "Nonscalar arrays of function handles are not allowed; use cell arrays instead.");
    }
    if any_cell {
        let mut parts = vec![];
        for v in items {
            match v {
                Value::Cell(c) => parts.push(c),
                v if v.is_empty() && matches!(&v, Value::Num(t) if t.class != Class::Char) => {}
                v => parts.push(Rc::new(Arr::new(vec![1, 1], vec![v]))),
            }
        }
        let p: Vec<(&[usize], &[Value])> = parts.iter().map(|c| (&c.dims[..], &c.data[..])).collect();
        let (d, x) = cat_raw(dim, &p)?;
        return Ok(Arr::new(d, x).into());
    }
    if !any_cell && items.iter().any(|v| matches!(v, Value::Obj(_))) {
        return cat_objects(dim, items);
    }
    if items.iter().any(|v| matches!(v, Value::Sym(_))) {
        let parts = items.iter().map(crate::sym::to_sym).collect::<R<Vec<_>>>()?;
        let p: Vec<(&[usize], &[crate::sym::S])> = parts.iter().filter_map(|v| if let Value::Sym(c) = v { Some((&c.dims[..], &c.data[..])) } else { None }).collect();
        let (d, x) = cat_raw(dim, &p)?;
        return Ok(Arr::new(d, x).into());
    }
    if any_struct {
        let mut parts: Vec<Rc<StructArr>> = vec![];
        for v in items {
            match v {
                Value::Struct(s) => parts.push(s),
                v if v.is_empty() => {}
                v => return err(format!("Unable to concatenate a struct array and a {} array.", v.class_name())),
            }
        }
        let keys = parts[0].keys.clone();
        let mut data: Vec<(Vec<usize>, Vec<Vec<Value>>)> = vec![];
        for s in &parts {
            if s.keys.len() != keys.len() || !keys.iter().all(|k| s.key(k).is_some()) {
                return err_id("MATLAB:catenate:structFieldBad", "Names of fields in structure arrays being concatenated do not match. Concatenation of structure arrays requires that these arrays have the same set of field names.");
            }
            let ord: Vec<usize> = keys.iter().map(|k| s.key(k).unwrap()).collect();
            data.push((s.elems.dims.clone(), s.elems.data.iter().map(|e| ord.iter().map(|i| e[*i].clone()).collect()).collect()));
        }
        let p: Vec<(&[usize], &[Vec<Value>])> = data.iter().map(|(d, x)| (&d[..], &x[..])).collect();
        let (d, x) = cat_raw(dim, &p)?;
        return Ok(StructArr { keys, elems: Arr::new(d, x), cls: None }.into());
    }
    if any_str {
        let mut parts = vec![];
        for v in &items {
            if v.is_empty() && !v.is_char() {
                continue;
            }
            // A char vector joins a string array as one element.
            let s = if v.is_char() && v.is_empty() { Value::string("") } else { to_strings(v)? };
            if let Value::Str(s) = s {
                parts.push(s);
            }
        }
        let p: Vec<(&[usize], &[String])> = parts.iter().map(|c| (&c.dims[..], &c.data[..])).collect();
        let (d, x) = cat_raw(dim, &p)?;
        return Ok(Arr::new(d, x).into());
    }
    let ts: Vec<Rc<Tensor>> = items.iter().map(|v| v.tensor().cloned()).collect::<R<_>>()?;
    let mut class = ts[0].class;
    for t in &ts[1..] {
        class = cat_class(class, t.class);
    }
    if class == Class::Char && dim == 0 {
        let w: Vec<usize> = ts.iter().filter(|t| !t.re.is_empty()).map(|t| t.cols()).collect();
        if w.windows(2).any(|p| p[0] != p[1]) {
            return err_id("MATLAB:catenate:dimensionMismatch", "Dimensions of arrays being concatenated are not consistent.");
        }
    }
    let p: Vec<(&[usize], &[f64])> = ts.iter().map(|c| (&c.dims[..], &c.re[..])).collect();
    let (d, re) = cat_raw(dim, &p)?;
    let im = if ts.iter().any(|t| t.im.is_some()) {
        let ims: Vec<Vec<f64>> = ts.iter().map(|t| t.im.clone().unwrap_or_else(|| vec![0.0; t.re.len()])).collect();
        let p: Vec<(&[usize], &[f64])> = ts.iter().zip(&ims).map(|(c, i)| (&c.dims[..], &i[..])).collect();
        Some(cat_raw(dim, &p)?.1)
    } else {
        None
    };
    let mixed = ts.iter().any(|t| t.class != class);
    let t = Tensor { dims: d, re, im, class };
    Ok(if mixed { t.fit_class(class) } else { t }.into())
}

fn cat_class(a: Class, b: Class) -> Class {
    use Class::*;
    if a == b || a.is_int() {
        a
    } else if b.is_int() {
        b
    } else if a == Char || b == Char {
        Char
    } else if a == Single || b == Single {
        Single
    } else {
        Double
    }
}

fn cat_raw<T: Clone>(dim: usize, parts: &[(&[usize], &[T])]) -> R<(Vec<usize>, Vec<T>)> {
    // [] and other 0x0 arrays never affect the result shape.
    let useful: Vec<&(&[usize], &[T])> = parts.iter().filter(|(d, _)| *d != [0, 0]).collect();
    if useful.is_empty() {
        return Ok((vec![0, 0], vec![]));
    }
    // 1x0 pieces are also skipped when they would otherwise mismatch.
    let nonempty: Vec<&(&[usize], &[T])> = useful.iter().copied().filter(|(_, x)| !x.is_empty()).collect();
    let useful = if nonempty.is_empty() { useful } else { nonempty };
    let nd = useful.iter().map(|(d, _)| d.len()).max().unwrap().max(dim + 1);
    let pad = |d: &[usize]| {
        let mut d = d.to_vec();
        d.resize(nd, 1);
        d
    };
    let mut out = pad(useful[0].0);
    let mut total = 0;
    for (d, _) in &useful {
        let d = pad(d);
        if (0..nd).any(|k| k != dim && d[k] != out[k]) {
            return err_id("MATLAB:catenate:dimensionMismatch", "Dimensions of arrays being concatenated are not consistent.");
        }
        total += d[dim];
    }
    out[dim] = total;
    let outer: usize = out[dim + 1..].iter().product();
    let inner: usize = out[..dim].iter().product();
    let mut data = Vec::with_capacity(out.iter().product());
    for o in 0..outer {
        for (d, x) in &useful {
            let len = inner * d.get(dim).copied().unwrap_or(1);
            data.extend_from_slice(&x[o * len..(o + 1) * len]);
        }
    }
    Ok((norm_dims(out), data))
}

fn cat_objects(dim: usize, items: Vec<Value>) -> R<Value> {
    let mut parts = vec![];
    for v in items {
        match v {
            Value::Obj(o) => parts.push(o),
            v if v.is_empty() => {}
            v => {
                let Some(o) = parts.first() else { return err(format!("Unable to concatenate a {} array and an object array.", v.class_name())) };
                return err(format!("Unable to concatenate a {} array and a {} array.", o.cls.name, v.class_name()));
            }
        }
    }
    let first = parts[0].clone();
    if let Some(o) = parts.iter().find(|o| o.cls.name != first.cls.name) {
        return err(format!("Unable to concatenate a {} array and a {} array.", first.cls.name, o.cls.name));
    }
    if !first.cls.parallel.is_empty() {
        let mut r = (*first).clone();
        for &s in &first.cls.parallel {
            let v = concat(dim, parts.iter().map(|p| p.slot(s)).collect())?;
            r.put(s, v);
        }
        return Ok(r.into());
    }
    let p: Vec<(&[usize], &[crate::classes::Inst])> = parts.iter().map(|c| (&c.elems.dims[..], &c.elems.data[..])).collect();
    let (d, x) = cat_raw(dim, &p)?;
    Ok(crate::classes::ObjArr { cls: first.cls.clone(), elems: Arr::new(d, x) }.into())
}
