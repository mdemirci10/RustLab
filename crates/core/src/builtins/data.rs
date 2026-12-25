//! Cells, structs, maps and function application over containers.
use super::*;
use crate::index;
use std::cell::RefCell;
use std::rc::Rc;

/// Shared engine of cellfun/arrayfun: call `f` for every element and collect outputs.
fn map_fun(it: &mut Interp, f: &Value, count: usize, dims: Vec<usize>, args: &dyn Fn(usize) -> Vec<Value>, uniform: bool, handler: Option<Value>, nargout: usize) -> R<Vec<Value>> {
    let k = nargout.max(1);
    let mut out: Vec<Vec<Value>> = vec![Vec::with_capacity(count); k];
    for i in 0..count {
        let r = match (it.call_value(f, args(i), nargout), &handler) {
            (Err(e), Some(h)) if e.id != "RustLab:interrupt" => {
                let s = StructArr::from_pairs(vec![("identifier", e.id.as_str().into()), ("message", e.msg.as_str().into()), ("index", (i as f64 + 1.0).into())]);
                let mut a = vec![Value::from(s)];
                a.extend(args(i));
                it.call_value(h, a, nargout)?
            }
            (r, _) => r?,
        };
        if r.len() < nargout {
            return err_id("MATLAB:maxlhs", "Too many output arguments.");
        }
        for (o, v) in out.iter_mut().zip(r) {
            if uniform && (v.numel() != 1 || !matches!(v, Value::Num(_) | Value::Str(_))) {
                return err_id("MATLAB:cellfun:NotAScalarOutput", format!("Non-scalar in Uniform output, at index {}, output 1.\nSet 'UniformOutput' to false.", i + 1));
            }
            o.push(v);
        }
    }
    if nargout == 0 && out[0].len() < count {
        return Ok(vec![]);
    }
    out.into_iter()
        .map(|v| {
            if uniform {
                if v.is_empty() {
                    return Ok(Tensor::new(dims.clone(), vec![]).into());
                }
                let c0 = v[0].class_name().to_string();
                if let Some(b) = v.iter().find(|x| x.class_name() != c0) {
                    return err_id("MATLAB:cellfun:UnimplementedMixedOutput", format!("Mismatch in class of outputs: '{}' and '{}'. Set 'UniformOutput' to false.", c0, b.class_name()));
                }
                if let Some(Value::Num(t)) = v.first() {
                    let re = v.iter().map(|x| x.scalar()).collect::<R<Vec<_>>>()?;
                    let im: Vec<f64> = v.iter().map(|x| x.tensor().map_or(0.0, |t| t.imag(0))).collect();
                    let mut r = Tensor { dims: dims.clone(), re, im: Some(im), class: t.class };
                    r.simplify();
                    return Ok(r.into());
                }
                return Ok(index::concat(0, v)?.reshape(dims.clone()));
            }
            Ok(Arr::new(dims.clone(), v).into())
        })
        .collect()
}
fn elem(v: &Value, i: usize) -> Value {
    index::take(v, &[i], vec![1, 1])
}
fn opts(a: &mut Vec<Value>) -> R<(bool, Option<Value>)> {
    let u = take_opt(a, "UniformOutput").map_or(Ok(true), |v| v.is_true())?;
    Ok((u, take_opt(a, "ErrorHandler")))
}
fn want_struct(v: &Value) -> R<&Rc<StructArr>> {
    match v {
        Value::Struct(s) => Ok(s),
        v => err(format!("Input must be a structure array, not '{}'.", v.class_name())),
    }
}
fn want_cell(v: &Value) -> R<&Rc<Arr<Value>>> {
    match v {
        Value::Cell(s) => Ok(s),
        _ => err("Input must be a cell array."),
    }
}
fn want_map(v: &Value) -> R<Rc<RefCell<MapObj>>> {
    match v {
        Value::Map(m) => Ok(m.clone()),
        v => err_id("MATLAB:UndefinedFunction", format!("Undefined function for input arguments of type '{}'.", v.class_name())),
    }
}

pub fn register(t: &mut Table) {
    // --- cells ---
    def!(t, "cell", 0, 9, |it, a, n| {
        let d = if a.is_empty() { vec![0, 0] } else { size_args(&a)? };
        let k = d.iter().product();
        one(Arr::new(d, vec![Value::empty(); k]))
    });
    def!(t, "num2cell", 1, 2, |it, a, n| {
        let Some(keep) = a.get(1) else { return one(Arr::new(a[0].dims(), (0..a[0].numel()).map(|i| elem(&a[0], i)).collect())) };
        // Cells holding whole rows, columns or pages
        let keep: Vec<f64> = num(keep)?.re.clone();
        let mut dims = a[0].dims();
        (0..dims.len()).filter(|d| keep.contains(&(*d as f64 + 1.0))).for_each(|d| dims[d] = 1);
        let cells = (0..dims.iter().product::<usize>()).map(|mut i| {
            let at: Vec<Value> = dims.iter().enumerate().map(|(d, &k)| {
                if keep.contains(&(d as f64 + 1.0)) { return Value::from(":"); }
                let j = i % k;
                i /= k;
                (j as f64 + 1.0).into()
            }).collect();
            index::index(&a[0], &at)
        }).collect::<R<Vec<_>>>()?;
        one(Arr::new(dims, cells))
    });
    def!(t, "cell2mat", 1, 1, |it, a, n| {
        let c = want_cell(&a[0])?;
        if c.data.is_empty() {
            return one(Value::empty());
        }
        let (r, k) = (c.dims[0], c.dims[1]);
        let rows = (0..r).map(|i| index::concat(1, (0..k).map(|j| c.data[i + j * r].clone()).collect())).collect::<R<Vec<_>>>()?;
        one(index::concat(0, rows)?)
    });
    def!(t, "mat2cell", 2, 3, |it, a, n| {
        let d = a[0].dims();
        let r: Vec<usize> = num(&a[1])?.re.iter().map(|x| *x as usize).collect();
        let c: Vec<usize> = a.get(2).map_or(Ok(vec![d[1]]), |v| num(v).map(|t| t.re.iter().map(|x| *x as usize).collect()))?;
        if r.iter().sum::<usize>() != d[0] || c.iter().sum::<usize>() != d[1] {
            return err("Input arguments, D1 through D2, must sum to each dimension of the input matrix size.");
        }
        let mut o = vec![];
        let mut cs = 0;
        for w in &c {
            let mut rs = 0;
            for h in &r {
                let p: Vec<usize> = (cs..cs + w).flat_map(|j| (rs..rs + h).map(move |i| (i, j))).map(|(i, j)| i + j * d[0]).collect();
                o.push(index::take(&a[0], &p, vec![*h, *w]));
                rs += h;
            }
            cs += w;
        }
        one(Arr::new(vec![r.len(), c.len()], o))
    });
    def!(t, "cellfun", 2, 99, |it, a, n| {
        let (u, h) = opts(&mut a)?;
        let mut f = a.remove(0);
        if let Some(s) = f.str_opt() {
            f = it.handle(if s == "isclass" { "isa" } else { &s });
        }
        let c: Vec<Rc<Arr<Value>>> = a.iter().map(|v| want_cell(v).cloned()).collect::<R<_>>()?;
        let d = c.first().map_or(vec![0, 0], |c| c.dims.clone());
        if c.iter().any(|x| x.dims != d) {
            return err_id("MATLAB:cellfun:InvalidInput", "All of the input arguments must be of the same size and shape.");
        }
        map_fun(it, &f, d.iter().product(), d, &|i| c.iter().map(|x| x.data[i].clone()).collect(), u, h, n)
    });
    def!(t, "arrayfun", 2, 99, |it, a, n| {
        let (u, h) = opts(&mut a)?;
        let f = a.remove(0);
        let d = a.first().map_or(vec![0, 0], |c| c.dims());
        if a.iter().any(|x| x.dims() != d) {
            return err_id("MATLAB:arrayfun:InvalidInput", "All of the input arguments must be of the same size and shape.");
        }
        map_fun(it, &f, d.iter().product(), d, &|i| a.iter().map(|x| elem(x, i)).collect(), u, h, n)
    });
    def!(t, "structfun", 2, 99, |it, a, n| {
        let (u, h) = opts(&mut a)?;
        let s = want_struct(&a[1])?.clone();
        if s.elems.data.len() != 1 {
            return err("Input must be a scalar structure.");
        }
        let e = &s.elems.data[0];
        let r = map_fun(it, &a[0], e.len(), vec![e.len(), 1], &|i| vec![e[i].clone()], u, h, n)?;
        if u {
            return Ok(r);
        }
        r.into_iter().map(|v| {
            let c = want_cell(&v)?;
            Ok(StructArr { keys: s.keys.clone(), elems: Arr::new(vec![1, 1], vec![c.data.clone()]), cls: None }.into())
        }).collect()
    });
    def!(t, "deal", 1, 99, |it, a, n| {
        if a.len() == 1 {
            return Ok(vec![a[0].clone(); n.max(1)]);
        }
        if a.len() != n.max(1) {
            return err("The number of outputs should match the number of inputs.");
        }
        Ok(a)
    });

    // --- structs ---
    def!(t, "struct", 0, 999, |it, a, n| {
        if a.len() == 1 {
            if let Value::Struct(_) = a[0] {
                return Ok(a);
            }
        }
        if a.len() % 2 == 1 {
            return err("Incorrect number of input arguments. Specify pairs of field names and values.");
        }
        // Cell values spread over a struct array.
        let d = a.chunks(2).filter_map(|p| match &p[1] { Value::Cell(c) if c.data.len() != 1 => Some(c.dims.clone()), _ => None }).next().unwrap_or(vec![1, 1]);
        let k: usize = d.iter().product();
        let mut s = StructArr { keys: vec![], elems: Arr::new(d, vec![vec![]; k]), cls: None };
        for p in a.chunks(2) {
            let name = p[0].str()?;
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit() || c == '_') {
                return err_id("MATLAB:AddField:InvalidFieldName", format!("Invalid field name \"{name}\"."));
            }
            let i = s.add_key(&name);
            for (j, e) in s.elems.data.iter_mut().enumerate() {
                e[i] = match &p[1] {
                    Value::Cell(c) if c.data.len() == 1 => c.data[0].clone(),
                    Value::Cell(c) if c.data.len() == k => c.data[j].clone(),
                    Value::Cell(_) => return err("Array dimensions of input must match those of the other inputs or be scalar."),
                    v => v.clone(),
                };
            }
        }
        one(s)
    });
    def!(t, "fieldnames", 1, 1, |it, a, n| one(Value::cellstr(&want_struct(&a[0])?.keys, true)));
    def!(t, "numfields", 1, 1, |it, a, n| one(want_struct(&a[0]).map_or(0.0, |s| s.keys.len() as f64)));
    def!(t, "isfield", 2, 2, |it, a, n| {
        let has = |k: Option<String>| matches!((&a[0], k), (Value::Struct(s), Some(k)) if s.key(&k).is_some());
        match &a[1] {
            Value::Cell(c) => one(Value::logical(c.dims.clone(), c.data.iter().map(|x| has(x.str_opt())).collect())),
            v => one(has(v.str_opt())),
        }
    });
    def!(t, "isprop", 2, 2, |it, a, n| one(crate::interp::get_field(&a[0], &a[1].str()?).is_ok()));
    def!(t, "getfield", 2, 2, |it, a, n| crate::interp::get_field(&a[0], &a[1].str()?));
    def!(t, "setfield", 3, 3, |it, a, n| {
        let mut s = if a[0].is_empty() { StructArr::new() } else { (**want_struct(&a[0])?).clone() };
        s.set(&a[1].str()?, a[2].clone());
        one(s)
    });
    def!(t, "rmfield", 2, 2, |it, a, n| {
        let mut s = (**want_struct(&a[0])?).clone();
        for k in a[1].str_list()? {
            let Some(i) = s.key(&k) else {
                return err_id("MATLAB:rmfield:InvalidFieldname", format!("A field named '{k}' doesn't exist."));
            };
            s.keys.remove(i);
            s.elems.data.iter_mut().for_each(|e| {
                e.remove(i);
            });
        }
        one(s)
    });
    def!(t, "orderfields", 1, 1, |it, a, n| {
        let s = want_struct(&a[0])?;
        let mut o: Vec<usize> = (0..s.keys.len()).collect();
        o.sort_by(|x, y| s.keys[*x].cmp(&s.keys[*y]));
        one(StructArr { keys: o.iter().map(|i| s.keys[*i].clone()).collect(), elems: Arr::new(s.elems.dims.clone(), s.elems.data.iter().map(|e| o.iter().map(|i| e[*i].clone()).collect()).collect()), cls: None })
    });
    def!(t, "struct2cell", 1, 1, |it, a, n| {
        let s = want_struct(&a[0])?;
        let mut d = vec![s.keys.len()];
        d.extend(&s.elems.dims);
        one(Arr::new(norm_dims(d), s.elems.data.concat()))
    });
    def!(t, "cell2struct", 2, 3, |it, a, n| {
        let c = want_cell(&a[0])?;
        let k = a[1].str_list()?;
        let dim = dim_arg(&a, 2)?.unwrap_or(0);
        if c.dims.get(dim).copied().unwrap_or(1) != k.len() {
            return err("Number of field names must match number of fields in new structure.");
        }
        let e: Vec<Vec<Value>> = fibers(&c.dims, dim).into_iter().map(|(s, st, m)| (0..m).map(|i| c.data[s + i * st].clone()).collect()).collect();
        one(StructArr { keys: k.iter().map(|x| x.as_str().into()).collect(), elems: Arr::col(e), cls: None })
    });

    // --- containers.Map ---
    def!(t, "containers.Map", 0, 99, |it, a, n| {
        let kt = take_opt(&mut a, "KeyType").map(|v| v.str()).transpose()?;
        let vt = take_opt(&mut a, "ValueType").map(|v| v.str()).transpose()?;
        let uniform = take_opt(&mut a, "UniformValues").map_or(Ok(true), |v| v.is_true())?;
        let mut m = MapObj { key_type: kt.unwrap_or("char".into()), value_type: vt.unwrap_or("any".into()), map: Default::default() };
        if let Some(k) = a.first() {
            let ks: Vec<Value> = match k {
                Value::Cell(c) => c.data.clone(),
                Value::Str(s) => s.data.iter().map(|x| Value::from(x.as_str())).collect(),
                v if v.is_char() => vec![v.clone()],
                v => (0..v.numel()).map(|i| elem(v, i)).collect(),
            };
            m.key_type = if ks.first().map_or(true, |k| k.is_text()) { "char" } else { "double" }.into();
            let vs: Vec<Value> = match a.get(1) {
                None => return err("The number of keys and values must match."),
                Some(Value::Cell(c)) if matches!(k, Value::Cell(_)) && uniform || matches!(k, Value::Cell(_)) => c.data.clone(),
                Some(v) if ks.len() == 1 => vec![v.clone()],
                Some(v) => (0..v.numel()).map(|i| elem(v, i)).collect(),
            };
            if ks.len() != vs.len() {
                return err_id("MATLAB:Containers:Map:KeyValueNumMismatch", "The number of keys and values must match.");
            }
            for (k, v) in ks.iter().zip(vs) {
                let k = m.key(k)?;
                m.map.insert(k, v);
            }
        }
        Ok(vec![Value::Map(Rc::new(RefCell::new(m)))])
    });
    def!(t, "isKey", 2, 2, |it, a, n| {
        let m = want_map(&a[0])?;
        let m = m.borrow();
        let has = |v: &Value| m.key(v).is_ok_and(|k| m.map.contains_key(&k));
        match &a[1] {
            Value::Cell(c) => one(Value::logical(c.dims.clone(), c.data.iter().map(has).collect())),
            v => one(has(v)),
        }
    });
    def!(t, "keys", 1, 1, |it, a, n| {
        let m = want_map(&a[0])?;
        let r = m.borrow().map.keys().map(|k| match k { MapKey::Num(x) => (*x).into(), MapKey::Str(s) => Value::from(s.as_str()) }).collect();
        one(Value::cell_row(r))
    });
    def!(t, "values", 1, 2, |it, a, n| {
        let m = want_map(&a[0])?;
        let m = m.borrow();
        if let Some(k) = a.get(1) {
            let c = want_cell(k)?;
            let v = c.data.iter().map(|k| m.map.get(&m.key(k)?).cloned().ok_or_else(|| MError::new("MATLAB:Containers:Map:NoKey", "The specified key is not present in this container."))).collect::<R<Vec<_>>>()?;
            return one(Value::cell_row(v));
        }
        one(Value::cell_row(m.map.values().cloned().collect()))
    });
    def!(t, "remove", 2, 2, |it, a, n| {
        let m = want_map(&a[0])?;
        let ks: Vec<Value> = if let Value::Cell(c) = &a[1] { c.data.clone() } else { vec![a[1].clone()] };
        for k in ks {
            let k = m.borrow().key(&k)?;
            if m.borrow_mut().map.remove(&k).is_none() {
                return err_id("MATLAB:Containers:Map:NoKey", "The specified key is not present in this container.");
            }
        }
        Ok(vec![a[0].clone()])
    });
}
