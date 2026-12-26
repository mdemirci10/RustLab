//! Objects in MAT-files: strings, dates, tables, maps, function handles and objects of classes.
//!
//! A variable that is an object holds only numbers. What they stand for is in a list of cells kept
//! elsewhere in the file: the first cell describes classes and objects, the others hold the values
//! of properties. The layout follows the public notes of the matio project.
use super::*;
use crate::classes::{Inst, ObjArr};
use std::rc::Rc;

/// Marks structures that stand for something else while a file is read or written.
pub const OPAQUE: &str = "opaque_";
pub const HANDLE: &str = "function_handle";
/// Whole 64-bit words, which numbers cannot hold exactly, as pairs of 32-bit ones.
pub const WIDE: &str = "wide_";
const MAGIC: f64 = 0xDD000000u32 as f64;
const MISSING: &str = "<missing>";
/// What cannot be stored.
const UNSTORABLE: &str = "RustLab:save:type";
/// Structures of this program that are objects in MATLAB.
/// Classes whose properties have other names here; `matsave_` and `matload_` translate them.
const OWN: [&str; 10] = ["string", "containers.Map", "sym", "datetime", "duration", "calendarDuration", "categorical", "table", "timetable", "function_handle_workspace"];
const STRUCTS: [&str; 2] = ["MException", "Simulink.SimulationOutput"];

pub fn marker(kind: &'static str, v: Vec<(&str, Value)>) -> Value {
    let mut s = StructArr::from_pairs(v);
    s.cls = Some(kind);
    s.into()
}
/// The contents of a marker of one kind.
pub fn marked<'a>(v: &'a Value, kind: &str) -> Option<&'a [Value]> {
    match v {
        Value::Struct(s) if s.cls == Some(kind) => s.elems.data.first().map(|d| &d[..]),
        _ => None,
    }
}
fn u32s(v: Vec<f64>) -> Value {
    Tensor::with_class(vec![v.len(), 1], v, Class::UInt32).into()
}
pub fn wide(dims: &[usize], v: &[u64]) -> Value {
    let half = v.iter().flat_map(|x| [*x as u32 as f64, (*x >> 32) as f64]).collect();
    marker(WIDE, vec![("dims", Tensor::row(dims.iter().map(|d| *d as f64).collect()).into()), ("halves", u32s(half))])
}
fn words(v: &Value) -> Option<Vec<u64>> {
    let t = num(&marked(v, WIDE)?[1]).ok()?;
    Some(t.re.chunks_exact(2).map(|p| p[0] as u64 | (p[1] as u64) << 32).collect())
}
fn bad<T>() -> R<T> {
    err_id("MATLAB:load:unableToReadMatFile", "Unable to read the objects in the MAT-file: the file is damaged.")
}
fn text(s: &str) -> Value {
    if s.is_empty() { Tensor::with_class(vec![0, 0], vec![], Class::Char).into() } else { s.into() }
}

// ---- reading ----

#[derive(Default)]
struct Stored {
    class: usize,
    props: Vec<(String, Value)>,
}
/// The objects of a file.
#[derive(Default)]
pub struct Objects {
    names: Vec<String>,
    classes: Vec<String>,
    objs: Vec<Stored>,
}
impl Objects {
    pub fn read(cells: &[Value]) -> R<Objects> {
        let Some(Value::Num(m)) = cells.first() else { return bad() };
        let b: Vec<u8> = m.re.iter().map(|x| *x as u8).collect();
        let w = |p: usize| b.get(p..p + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize);
        let get = |p: usize| w(p).map_or_else(bad, Ok);
        let (version, count) = (get(0)?, get(4)?);
        if !(2..=4).contains(&version) {
            return err_id("MATLAB:load:unableToReadMatFile", format!("The objects in the MAT-file are stored in version {version} of their format, which is not known."));
        }
        let mut at = [0; 6];
        for (k, a) in at.iter_mut().enumerate() {
            *a = get(8 + 4 * k)?;
        }
        if at.iter().any(|a| *a > b.len()) || at.windows(2).any(|a| a[0] > a[1]) {
            return bad();
        }
        // Older versions have fewer offsets before the names.
        let first = if version == 4 { 40 } else if version == 3 { 40 } else { 32 };
        let names: Vec<String> = b.get(first..at[0]).map_or_else(bad, Ok)?.split(|c| *c == 0).take(count).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
        let name = |k: usize| if k == 0 { Ok("") } else { names.get(k - 1).map_or_else(bad, |s| Ok(s.as_str())) };
        let mut classes = vec![];
        for p in (at[0] + 16..at[1]).step_by(16) {
            let (space, n) = (name(get(p)?)?, name(get(p + 4)?)?);
            classes.push(if space.is_empty() { n.to_string() } else { format!("{space}.{n}") });
        }
        // Lists of properties, the first one empty.
        let lists = |from: usize, to: usize| -> R<Vec<Vec<(String, Value)>>> {
            let (mut p, mut o) = (from, vec![]);
            while p + 8 <= to {
                let n = get(p)?;
                if n > (to - p) / 12 {
                    return bad();
                }
                let mut l = vec![];
                for q in (0..n).map(|i| p + 4 + 12 * i) {
                    let (k, kind, x) = (name(get(q)?)?.to_string(), get(q + 4)?, get(q + 8)?);
                    let v = match kind {
                        0 => name(x)?.into(),
                        1 => cells.get(x + 2).cloned().map_or_else(bad, Ok)?,
                        _ => (x != 0).into(),
                    };
                    l.push((k, v));
                }
                p += (4 + 12 * n).div_ceil(8) * 8;
                o.push(l);
            }
            Ok(o)
        };
        let (special, normal) = (lists(at[1], at[2])?, lists(at[3], at[4])?);
        let usual: Vec<Value> = match cells.last() {
            Some(Value::Cell(c)) if cells.len() > 3 => c.data.clone(),
            _ => vec![],
        };
        let mut objs = vec![];
        for p in (at[2] + 24..at[3]).step_by(24) {
            let (class, s, n) = (get(p)?, get(p + 12)?, get(p + 16)?);
            let mut props = if s > 0 { special.get(s) } else { normal.get(n) }.cloned().unwrap_or_default();
            if let (0, Some(Value::Struct(d))) = (s, usual.get(class)) {
                for (k, v) in d.keys.iter().zip(d.elems.data.first().map_or(&[][..], |v| v)) {
                    if !props.iter().any(|x| *x.0 == **k) {
                        props.push((k.to_string(), v.clone()));
                    }
                }
            }
            objs.push(Stored { class, props });
        }
        Ok(Objects { names, classes, objs })
    }
}
/// Turns the markers in the variables of a file into objects.
pub struct Reviver<'a> {
    pub it: &'a mut Interp,
    pub file: &'a Objects,
    pub done: HashMap<usize, Option<Value>>,
    /// Classes that were not found.
    pub lost: Vec<String>,
}
impl Reviver<'_> {
    pub fn revive(&mut self, v: &Value, depth: usize) -> R<Value> {
        if depth > 150 {
            return bad();
        }
        Ok(match v {
            Value::Cell(c) => Arr::new(c.dims.clone(), c.data.iter().map(|x| self.revive(x, depth + 1)).collect::<R<Vec<_>>>()?).into(),
            Value::Struct(_) if marked(v, WIDE).is_some() => {
                let d = marked(v, WIDE).unwrap();
                let w = words(v).unwrap_or_default().into_iter().map(|x| x as f64).collect();
                Tensor::with_class(num(&d[0])?.re.iter().map(|x| *x as usize).collect(), w, Class::UInt64).into()
            }
            Value::Struct(_) if marked(v, HANDLE).is_some() => {
                let d = marked(v, HANDLE).unwrap()[0].clone();
                self.function(&d, depth)?
            }
            Value::Struct(_) if marked(v, OPAQUE).is_some() => {
                let d = marked(v, OPAQUE).unwrap().to_vec();
                self.object(&d[0].str()?, &d[1], depth)?
            }
            Value::Struct(s) => {
                let e = s.elems.data.iter().map(|e| e.iter().map(|x| self.revive(x, depth + 1)).collect()).collect::<R<Vec<Vec<Value>>>>()?;
                StructArr { keys: s.keys.clone(), elems: Arr::new(s.elems.dims.clone(), e), cls: s.cls }.into()
            }
            v => v.clone(),
        })
    }
    fn object(&mut self, class: &str, meta: &Value, depth: usize) -> R<Value> {
        if let Value::Struct(s) = meta {
            return self.member(class, s);
        }
        let m = num(meta)?.re.clone();
        if m.len() < 4 || m[0] != MAGIC || m[1] < 2.0 || m[1] as usize > m.len() - 3 {
            return bad();
        }
        let n = m[1] as usize;
        let dims: Vec<usize> = m[2..2 + n].iter().map(|d| *d as usize).collect();
        let ids = &m[2 + n..m.len() - 1];
        if check_size(&dims).is_err() || dims.iter().product::<usize>() != ids.len() {
            return bad();
        }
        if ids.is_empty() {
            let e = match self.it.class(class)? {
                Some(c) => Value::from(self.it.blank(&c)?.none()),
                None => Value::empty(),
            };
            return Ok(e);
        }
        let parts = ids.iter().map(|i| self.one(*i as usize, depth + 1)).collect::<R<Vec<_>>>()?;
        if let [v] = &parts[..] {
            return Ok(v.clone());
        }
        let v = self.it.call("horzcat", parts, 1)?.remove(0);
        Ok(self.it.call("reshape", vec![v, Tensor::row(dims.iter().map(|d| *d as f64).collect()).into()], 1)?.remove(0))
    }
    fn member(&mut self, class: &str, s: &StructArr) -> R<Value> {
        let part = |k: &str| s.get(k).cloned().map_or_else(bad, Ok);
        let (names, at) = (part("ValueNames")?, part("ValueIndices")?);
        let (names, at) = (num(&names)?, num(&at)?);
        let list = at.re.iter().map(|i| names.re.get(*i as usize).and_then(|k| self.file.names.get((*k as usize).wrapping_sub(1))).map_or_else(bad, |s| Ok(Value::from(s.as_str())))).collect::<R<Vec<_>>>()?;
        match self.it.class(class)? {
            Some(c) => self.it.construct(&c, vec![Arr::new(at.dims.clone(), list).into()]),
            None => {
                self.lost.push(class.into());
                Ok(Arr::new(at.dims.clone(), list).into())
            }
        }
    }
    fn one(&mut self, id: usize, depth: usize) -> R<Value> {
        match self.done.get(&id) {
            Some(Some(v)) => return Ok(v.clone()),
            // An object that contains itself must be a handle, which is known by now.
            Some(None) => return bad(),
            None => {}
        }
        let file = self.file;
        let Some(o) = id.checked_sub(1).and_then(|k| file.objs.get(k)) else { return bad() };
        let Some(class) = o.class.checked_sub(1).and_then(|k| file.classes.get(k)) else { return bad() };
        self.done.insert(id, None);
        let known = if OWN.contains(&&**class) { None } else { self.it.class(class)? };
        // Handles come first and are filled later, since they may refer to each other.
        let base = known.as_ref().filter(|c| c.enums.is_empty()).map(|c| self.it.blank(c)).transpose()?;
        if let Some(b) = base.as_ref().filter(|b| b.cls.handle) {
            self.done.insert(id, Some(b.clone().into()));
        }
        let mut p = vec![];
        for (k, v) in &o.props {
            let v = if class == "string" { v.clone() } else { self.revive(v, depth + 1)? };
            p.push((k.as_str(), v));
        }
        let v = match (&**class, base) {
            ("string", _) => {
                let any = p.iter().find(|x| x.0 == "any").map(|x| &x.1);
                match any.and_then(words) { Some(w) => strings(&w)?, None => return bad() }
            }
            (c, _) if STRUCTS.contains(&c) => marker(STRUCTS.iter().find(|s| **s == c).unwrap(), p),
            (_, Some(mut b)) => {
                let load = b.cls.methods.get("loadobj").filter(|m| m.is_static).map(|m| m.func.clone());
                if let ([("any", x)], Some(f)) = (&p[..], &load) {
                    self.it.call_user(f, vec![x.clone()], 1)?.into_iter().next().unwrap_or(Value::empty())
                } else {
                    for (k, v) in p {
                        if let Some(s) = b.cls.slot(k).filter(|s| !b.cls.props[*s].constant && !b.cls.props[*s].dependent) {
                            b.put(s, v);
                        }
                    }
                    match load { Some(f) => self.it.call_user(&f, vec![b.into()], 1)?.into_iter().next().unwrap_or(Value::empty()), None => b.into() }
                }
            }
            (c, None) => {
                let s = StructArr::from_pairs(p).into();
                let mut o = self.it.call("matload_", vec![c.into(), s], 2)?;
                if o.len() < 2 || o[1].scalar()? == 0.0 {
                    self.lost.push(c.into());
                }
                o.swap_remove(0)
            }
        };
        self.done.insert(id, Some(v.clone()));
        Ok(v)
    }
    fn function(&mut self, d: &Value, depth: usize) -> R<Value> {
        let Value::Struct(s) = d else { return bad() };
        let s = match s.get("function_handle") { Some(Value::Struct(f)) => f.clone(), _ => s.clone() };
        let f = s.get("function").and_then(|v| v.str_opt()).map_or_else(bad, Ok)?;
        let Some(k) = f.find('@') else {
            return Ok(self.it.call("str2func", vec![f.as_str().into()], 1)?.remove(0));
        };
        // The variables: a structure, in a cell or an object.
        let mut w = match s.get("workspace") { Some(w) => self.revive(w, depth + 1)?, None => Value::empty() };
        while let Value::Cell(c) = &w {
            w = c.data.first().cloned().unwrap_or(Value::empty());
        }
        let mut vars = vec![];
        if let Value::Struct(s) = &w {
            if let [e] = &s.elems.data[..] {
                vars = s.keys.iter().cloned().zip(e.iter().cloned()).collect();
            }
        }
        let p = crate::parser::parse(&f[k..]).map_err(|_| MError::new("MATLAB:load:unableToReadMatFile", format!("The function '{f}' in the MAT-file cannot be read.")))?;
        match p.stmts.first().map(|s| &s.kind) {
            Some(crate::ast::StmtKind::Expr(e @ crate::ast::Expr::Anon(..), _)) if p.stmts.len() == 1 => self.it.eval_with(e, vars),
            _ => bad(),
        }
    }
}
/// A string array: version, number of dimensions, dimensions, lengths, and all characters.
fn strings(w: &[u64]) -> R<Value> {
    let n = w.get(1).copied().unwrap_or(0) as usize;
    if w.first() != Some(&1) || !(2..=32).contains(&n) || w.len() < 2 + n {
        return bad();
    }
    let dims: Vec<usize> = w[2..2 + n].iter().map(|d| *d as usize).collect();
    check_size(&dims)?;
    let k: usize = dims.iter().product();
    if k > w.len() {
        return bad();
    }
    let (len, chars) = w[2 + n..].split_at_checked(k).map_or_else(bad, Ok)?;
    let c: Vec<u16> = chars.iter().flat_map(|x| (0..4).map(move |i| (x >> (16 * i)) as u16)).collect();
    let mut at = 0usize;
    let s = len.iter().map(|l| {
        if *l == u64::MAX {
            return Ok(MISSING.into());
        }
        let Some(p) = at.checked_add(*l as usize).and_then(|e| c.get(at..e)) else { return bad() };
        at += p.len();
        Ok(String::from_utf16_lossy(p))
    }).collect::<R<Vec<String>>>()?;
    Ok(Arr::new(dims, s).into())
}

// ---- writing ----

struct Kept {
    class: usize,
    special: bool,
    /// Names and cells of the properties.
    props: Vec<(usize, usize)>,
    last: usize,
}
/// Collects the objects of the variables to be written.
#[derive(Default)]
pub struct Store {
    names: Vec<String>,
    /// Package and name.
    classes: Vec<(usize, usize)>,
    objs: Vec<Kept>,
    cells: Vec<Value>,
    handles: HashMap<usize, usize>,
}
fn no<T>() -> R<T> {
    err_id(UNSTORABLE, "")
}
impl Store {
    fn name(&mut self, s: &str) -> usize {
        if s.is_empty() {
            return 0;
        }
        self.names.iter().position(|n| n == s).unwrap_or_else(|| {
            self.names.push(s.into());
            self.names.len() - 1
        }) + 1
    }
    fn class(&mut self, c: &str) -> usize {
        let (p, n) = c.rsplit_once('.').unwrap_or(("", c));
        let k = (self.name(p), self.name(n));
        self.classes.iter().position(|x| *x == k).unwrap_or_else(|| {
            self.classes.push(k);
            self.classes.len() - 1
        }) + 1
    }
    /// A copy of a variable with markers in place of its objects; None if it cannot be stored.
    pub fn variable(&mut self, it: &mut Interp, v: &Value) -> R<Option<Value>> {
        let n = (self.classes.len(), self.objs.len(), self.cells.len());
        match self.flat(it, v, 0) {
            Err(e) if e.id == UNSTORABLE => {
                self.classes.truncate(n.0);
                self.objs.truncate(n.1);
                self.cells.truncate(n.2);
                self.handles.retain(|_, k| *k <= n.1);
                Ok(None)
            }
            r => r.map(Some),
        }
    }
    fn flat(&mut self, it: &mut Interp, v: &Value, depth: usize) -> R<Value> {
        if depth > 100 {
            return no();
        }
        Ok(match v {
            Value::Num(_) | Value::Sparse(_) => v.clone(),
            Value::Cell(c) => Arr::new(c.dims.clone(), c.data.iter().map(|x| self.flat(it, x, depth + 1)).collect::<R<Vec<_>>>()?).into(),
            Value::Struct(s) => {
                if let (Some(c), [e]) = (s.cls, &s.elems.data[..]) {
                    if !STRUCTS.contains(&c) {
                        return no();
                    }
                    return self.add(it, c, s.keys.iter().map(|k| k.to_string()).zip(e.iter().cloned()).collect(), false, None, depth);
                }
                let e = s.elems.data.iter().map(|e| e.iter().map(|x| self.flat(it, x, depth + 1)).collect()).collect::<R<Vec<Vec<Value>>>>()?;
                StructArr { keys: s.keys.clone(), elems: Arr::new(s.elems.dims.clone(), e), cls: None }.into()
            }
            Value::Str(s) => {
                let mut w = vec![1, s.dims.len() as u64];
                w.extend(s.dims.iter().map(|d| *d as u64));
                let mut c: Vec<u16> = vec![];
                for x in &s.data {
                    if x == MISSING {
                        w.push(u64::MAX);
                    } else {
                        let u: Vec<u16> = x.encode_utf16().collect();
                        w.push(u.len() as u64);
                        c.extend(u);
                    }
                }
                w.extend(c.chunks(4).map(|c| c.iter().enumerate().fold(0u64, |v, (i, x)| v | (*x as u64) << (16 * i))));
                self.add(it, "string", vec![("any".into(), wide(&[1, w.len()], &w))], true, None, depth)?
            }
            Value::Func(f) => self.function(it, f, depth)?,
            Value::Map(m) => {
                let key = Rc::as_ptr(m) as *const u8 as usize;
                if let Some(id) = self.handles.get(&key) {
                    return Ok(self.point("containers.Map", *id));
                }
                let m = m.borrow();
                let keys: Vec<Value> = m.map.keys().map(|k| match k { MapKey::Num(x) => (*x).into(), MapKey::Str(s) => text(s) }).collect();
                let vals: Vec<Value> = m.map.values().cloned().collect();
                let row = |v: Vec<Value>| -> Value { if v.is_empty() { Arr::<Value>::new(vec![0, 0], vec![]).into() } else { Arr::new(vec![1, v.len()], v).into() } };
                let s = StructArr::from_pairs(vec![("keys", row(keys)), ("values", row(vals)), ("uniformity", (m.value_type != "any").into()), ("keyType", m.key_type.as_str().into()), ("valueType", m.value_type.as_str().into())]);
                self.add(it, "containers.Map", vec![("serialization".into(), s.into())], false, Some(key), depth)?
            }
            Value::Sym(s) => {
                let t = Arr::new(s.dims.clone(), s.data.iter().map(|x| text(&crate::sym::print::text(x))).collect::<Vec<Value>>());
                self.add(it, "sym", vec![("s".into(), t.into())], false, None, depth)?
            }
            Value::Obj(o) => self.instance(it, o, depth)?,
        })
    }
    fn point(&mut self, class: &str, id: usize) -> Value {
        let c = self.class(class);
        marker(OPAQUE, vec![("class", class.into()), ("meta", u32s(vec![MAGIC, 2.0, 1.0, 1.0, id as f64, c as f64]))])
    }
    fn add(&mut self, it: &mut Interp, class: &str, props: Vec<(String, Value)>, special: bool, handle: Option<usize>, depth: usize) -> R<Value> {
        let c = self.class(class);
        self.objs.push(Kept { class: c, special, props: vec![], last: 0 });
        let id = self.objs.len();
        if let Some(h) = handle {
            self.handles.insert(h, id);
        }
        let mut p = vec![];
        for (k, v) in props {
            let v = if marked(&v, WIDE).is_some() { v } else { self.flat(it, &v, depth + 1)? };
            p.push((self.name(&k), self.cells.len()));
            self.cells.push(v);
        }
        let last = self.objs.len();
        let o = &mut self.objs[id - 1];
        (o.props, o.last) = (p, last);
        Ok(self.point(class, id))
    }
    fn instance(&mut self, it: &mut Interp, o: &Rc<ObjArr>, depth: usize) -> R<Value> {
        let class = o.cls.name.to_string();
        if let Some(n) = o.enum_names() {
            let mut own: Vec<Rc<str>> = vec![];
            let at: Vec<f64> = n.iter().map(|x| own.iter().position(|y| y == x).unwrap_or_else(|| { own.push(x.clone()); own.len() - 1 }) as f64).collect();
            let c = self.class(&class) as f64;
            let names = own.iter().map(|n| self.name(n) as f64).collect();
            let one = |x: f64| Value::from(Tensor::with_class(vec![1, 1], vec![x], Class::UInt32));
            let s = StructArr::from_pairs(vec![("EnumerationInstanceTag", one(MAGIC)), ("ClassName", one(c)), ("ValueNames", u32s(names)), ("Values", Arr::<Value>::new(vec![0, 0], vec![]).into()), ("ValueIndices", Tensor::with_class(o.dims(), at, Class::UInt32).into()), ("BuiltinClassName", one(0.0))]);
            return Ok(marker(OPAQUE, vec![("class", class.as_str().into()), ("meta", s.into())]));
        }
        if &*class == "matlab.graphics.Graphics" || &*class == "Simulink.ModelWorkspace" {
            return no();
        }
        // Classes that keep an array inside are one object, as in MATLAB.
        let whole = !o.cls.parallel.is_empty() || o.cls.columns.is_some();
        if whole && OWN.contains(&&*class) {
            let r = it.call("matsave_", vec![Value::Obj(o.clone())], 1)?.remove(0);
            if let Value::Struct(s) = &r {
                let p = s.keys.iter().map(|k| k.to_string()).zip(s.elems.data[0].iter().cloned()).collect::<Vec<_>>();
                let special = s.keys.len() == 1 && &*s.keys[0] == "any";
                return self.add(it, &class, p, special, None, depth);
            }
        }
        let mut ids = vec![];
        for (k, e) in o.elems.data.iter().enumerate() {
            let (key, v) = match &e {
                Inst::Ref(h) => (Some(Rc::as_ptr(h) as *const u8 as usize), Value::Obj(Rc::new(ObjArr { cls: o.cls.clone(), elems: Arr::new(vec![1, 1], vec![e.clone()]) }))),
                Inst::Val(_) => (None, if o.elems.data.len() == 1 { Value::Obj(o.clone()) } else { o.at(k) }),
                Inst::Hole => return no(),
            };
            if let Some(id) = key.and_then(|k| self.handles.get(&k)) {
                ids.push(*id as f64);
                continue;
            }
            ids.push(self.objs.len() as f64 + 1.0);
            let Value::Obj(x) = &v else { return no() };
            if let Some(m) = o.cls.methods.get("saveobj") {
                let f = m.func.clone();
                match it.call_user(&f, vec![v.clone()], 1)?.into_iter().next() {
                    Some(Value::Obj(y)) if y.cls.name == o.cls.name => self.add(it, &class, y.stored(), false, key, depth)?,
                    Some(y) => self.add(it, &class, vec![("any".into(), y)], true, key, depth)?,
                    None => return no(),
                };
            } else {
                self.add(it, &x.cls.name, x.stored(), false, key, depth)?;
            }
        }
        let c = self.class(&class) as f64;
        let mut m = vec![MAGIC, o.elems.dims.len() as f64];
        m.extend(o.elems.dims.iter().map(|d| *d as f64));
        m.extend(ids);
        m.push(c);
        Ok(marker(OPAQUE, vec![("class", class.as_str().into()), ("meta", u32s(m))]))
    }
    fn function(&mut self, it: &mut Interp, f: &Rc<FuncValue>, depth: usize) -> R<Value> {
        let mut p: Vec<(&str, Value)> = vec![];
        match &**f {
            FuncValue::Named(n, u) => {
                p.push(("function", (&**n).into()));
                p.push(("type", if u.as_ref().is_some_and(|u| !u.ctx.lib) { "scopedfunction" } else { "simple" }.into()));
                p.push(("file", text("")));
            }
            FuncValue::Anon { captured, .. } => {
                p.push(("function", crate::format::func_text(&Value::Func(f.clone())).as_str().into()));
                p.push(("type", "anonymous".into()));
                p.push(("file", text("")));
                let mut s = StructArr::new();
                for (k, v) in captured {
                    s.set(k, self.flat(it, v, depth + 1)?);
                }
                p.push(("workspace", Arr::new(vec![1, 1], vec![Value::from(s)]).into()));
                p.push(("within_file_path", text("")));
            }
        }
        let s = StructArr::from_pairs(vec![("matlabroot", text("")), ("separator", "/".into()), ("sentinel", "@".into()), ("function_handle", StructArr::from_pairs(p).into())]);
        Ok(marker(HANDLE, vec![("value", s.into())]))
    }
    /// The cells that describe all objects; None when there are none.
    pub fn cells(&self) -> Option<Arr<Value>> {
        if self.classes.is_empty() {
            return None;
        }
        let mut part: Vec<Vec<u32>> = vec![vec![0; 4], vec![0; 2], vec![0; 6], vec![0; 2], vec![0; 2], vec![], vec![0; 2]];
        for (p, n) in &self.classes {
            part[0].extend([*p as u32, *n as u32, 0, 0]);
        }
        let (mut special, mut normal) = (0, 0);
        for (i, o) in self.objs.iter().enumerate() {
            let (k, count) = if o.special { (1, &mut special) } else { (3, &mut normal) };
            *count += 1;
            let at = *count;
            part[k].push(o.props.len() as u32);
            for (n, c) in &o.props {
                part[k].extend([*n as u32, 1, *c as u32]);
            }
            if part[k].len() % 2 == 1 {
                part[k].push(0);
            }
            part[2].extend([o.class as u32, 0, 0, if o.special { at } else { 0 }, if o.special { 0 } else { at }, o.last.max(i + 1) as u32]);
            part[4].extend([0, 0]);
        }
        let mut names: Vec<u8> = self.names.iter().flat_map(|n| n.bytes().chain([0])).collect();
        names.resize(names.len().div_ceil(8) * 8, 0);
        let mut m: Vec<u8> = [4, self.names.len() as u32].iter().flat_map(|x| x.to_le_bytes()).collect();
        let mut at = 40 + names.len();
        for k in 0..8 {
            m.extend((at as u32).to_le_bytes());
            at += part.get(k).map_or(0, |p| 4 * p.len());
        }
        m.extend(names);
        part.iter().flatten().for_each(|x| m.extend(x.to_le_bytes()));
        let n = self.classes.len() + 1;
        let blank = || Value::from(Arr::new(vec![n, 1], vec![Value::from(StructArr { keys: vec![], elems: Arr::new(vec![1, 0], vec![]), cls: None }); n]));
        let mut c = vec![Tensor::with_class(vec![m.len(), 1], m.iter().map(|b| *b as f64).collect(), Class::UInt8).into(), Value::empty()];
        c.extend(self.cells.iter().cloned());
        c.extend([blank(), Tensor::with_class(vec![n, 1], vec![0.0; n], Class::UInt32).into(), blank()]);
        Some(Arr::new(vec![c.len(), 1], c))
    }
}
/// The marker around the cells.
pub fn wrapper(cells: Arr<Value>) -> Value {
    marker(OPAQUE, vec![("class", "FileWrapper__".into()), ("meta", cells.into())])
}
/// The bytes of a MAT-file with these variables, and the names of those that could not be stored.
pub fn save(it: &mut Interp, vars: &[(String, Value)], hdf: bool) -> R<(Vec<u8>, Vec<String>)> {
    let (mut st, mut flat, mut lost) = (Store::default(), vec![], vec![]);
    for (k, v) in vars {
        match st.variable(it, v)? {
            Some(v) => flat.push((k.clone(), v)),
            None => lost.push(k.clone()),
        }
    }
    let (b, more) = if hdf { hdf5::write(&flat, st.cells()) } else { matfile::write(&flat, st.cells()) };
    lost.extend(more);
    Ok((b, lost))
}
/// The variables of a MAT-file, the names of those not readable, and classes that are not known here.
pub fn load(it: &mut Interp, b: &[u8]) -> R<(Vec<(String, Value)>, Vec<String>, Vec<String>)> {
    let (vars, mut skipped, cells) = matfile::read(b)?;
    let file = if cells.is_empty() { Objects::default() } else { Objects::read(&cells).unwrap_or_default() };
    let mut r = Reviver { it, file: &file, done: HashMap::new(), lost: vec![] };
    let mut o = vec![];
    for (k, v) in vars {
        match r.revive(&v, 0) {
            Ok(v) => o.push((k, v)),
            // Other variables are not affected by an object that cannot be read.
            Err(e) if e.id == "MATLAB:load:unableToReadMatFile" => skipped.push(k),
            Err(e) => return Err(e),
        }
    }
    let mut lost = std::mem::take(&mut r.lost);
    lost.sort();
    lost.dedup();
    Ok((o, skipped, lost))
}
