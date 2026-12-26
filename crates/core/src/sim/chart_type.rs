//! Types of the data in charts: classes, fixed-point numbers, enumerations and structures.
use super::chart::Data;
use super::kernel::{at, eval_in, Fix, Ty};
use super::mask::Vars;
use crate::classes::ClassDef;
use crate::interp::Interp;
use crate::value::*;
use std::rc::Rc;

/// Name, number and value of every member.
pub struct Members {
    pub class: String,
    pub all: Vec<(String, f64, Value)>,
    pub first: Value,
}
/// Class and dimensions of a data item, where they are fixed.
#[derive(Clone, Default)]
pub struct Shape {
    pub class: Option<Class>,
    pub dims: Option<Vec<usize>>,
    pub fix: Option<Fix>,
    pub members: Option<Rc<Members>>,
    pub fields: Option<Rc<Vec<(Rc<str>, Shape)>>>,
}
impl Shape {
    /// The shape of a structure with these fields.
    pub fn like(v: &Value, name: &str) -> R<Shape> {
        let Value::Struct(s) = v else {
            let t = v.tensor().map_err(|_| MError::new("Stateflow:data", format!("The structure '{name}' may hold numbers and structures only.")))?;
            return Ok(Shape { class: Some(t.class), dims: Some(t.dims.clone()), ..Default::default() });
        };
        if s.elems.data.len() != 1 {
            return err(format!("The chart data '{name}' must be one structure, not an array of them."));
        }
        let f = s.keys.iter().zip(&s.elems.data[0]).map(|(k, v)| Ok((k.clone(), Shape::like(v, &format!("{name}.{k}"))?))).collect::<R<Vec<_>>>()?;
        Ok(Shape { fields: Some(Rc::new(f)), ..Default::default() })
    }
    /// Bring a value into this class and size. C cuts off fractions, MATLAB rounds.
    pub fn bring(&self, v: &Value, c: bool, name: &str) -> R<Value> {
        if let Some(f) = &self.fields {
            let Value::Struct(s) = v else { return err(format!("'{name}' is a structure and takes nothing else.")) };
            if s.elems.data.len() != 1 || s.keys.len() != f.len() {
                return err(format!("The fields of '{name}' must be: {}.", f.iter().map(|f| &*f.0).collect::<Vec<_>>().join(", ")));
            }
            let mut o = vec![];
            for (n, k) in f.iter() {
                let Some(v) = s.get(n) else { return err(format!("The structure for '{name}' has no field '{n}'.")) };
                o.push((n.to_string(), k.bring(v, c, &format!("{name}.{n}"))?));
            }
            let mut r = StructArr::from_pairs(vec![]);
            o.into_iter().for_each(|(n, v)| r.set(&n, v));
            return Ok(r.into());
        }
        if let Some(m) = &self.members {
            if matches!(v, Value::Obj(o) if *o.cls.name == *m.class && o.elems.data.len() == 1) {
                return Ok(v.clone());
            }
            let x = v.tensor().ok().filter(|t| t.re.len() == 1 && !matches!(v, Value::Obj(_))).map(|t| t.re[0]);
            let Some(x) = x else { return err(format!("'{name}' takes a member of the enumeration '{}'.", m.class)) };
            return m.all.iter().find(|q| q.1 == x).map(|q| q.2.clone()).ok_or_else(|| MError::new("Stateflow:data", format!("The enumeration '{}' of '{name}' has no member with the value {x}.", m.class)));
        }
        if matches!(v, Value::Struct(_)) && self.class.is_none() {
            return Ok(v.clone());
        }
        let t = v.tensor().map_err(|_| MError::new("Stateflow:data", format!("Chart data must be numbers; '{name}' is not.")))?;
        if t.im.is_some() || t.re.is_empty() {
            return err(format!("Chart data must be real numbers and not empty; '{name}' is not."));
        }
        let class = self.class.unwrap_or(if t.class == Class::Char { Class::Double } else { t.class });
        let dims = self.dims.clone().unwrap_or(t.dims.clone());
        let n: usize = dims.iter().product();
        if n != t.re.len() && !(c && t.re.len() == 1) {
            return err(format!("The size of '{name}' changed in the chart: it is {}, not {}.", dims_str(&dims, "x"), dims_str(&t.dims, "x")));
        }
        if class == t.class && dims == t.dims && self.fix.is_none() && matches!(v, Value::Num(_)) {
            return Ok(v.clone());
        }
        let whole = |x: f64, (lo, hi): (f64, f64)| if x.is_nan() { 0.0 } else { x.clamp(lo, hi) };
        let one = |x: f64| match (class, self.fix) {
            (_, Some(f)) => {
                let q = (x - f.bias) / f.slope;
                whole(if c { q.floor() } else { q.round() }, f.range()) * f.slope + f.bias
            }
            (Class::Logical, _) => (x != 0.0) as u8 as f64,
            (Class::Single, _) => x as f32 as f64,
            (k, _) => k.int_range().map_or(x, |r| whole(if c { x.trunc() } else { x.round() }, r)),
        };
        Ok(Value::Num(Rc::new(Tensor::with_class(dims, (0..n).map(|i| one(at(&t.re, i))).collect(), class))))
    }
    /// The type of the signal that carries `v`.
    pub fn ty(&self, v: &Value) -> R<Ty> {
        if let (Some(f), Value::Struct(s)) = (&self.fields, v) {
            return Ok(Ty::bus(f.iter().map(|(n, k)| Ok((n.to_string(), k.ty(s.get(n).unwrap_or(&Value::empty()))?))).collect::<R<_>>()?));
        }
        if self.members.is_some() {
            return Ok(Ty::new(vec![1], Class::Int32));
        }
        let t = v.tensor()?;
        let dims = match t.dims[..] {
            // Without a declared size, a row is a plain vector as well.
            [r, c] if r == 1 || c == 1 => vec![r * c],
            _ => t.dims.clone(),
        };
        Ok(Ty { fix: self.fix, ..Ty::new(dims, t.class) })
    }
}
/// The numbers of a value, those of structures in turn.
pub fn flat(v: &Value, o: &mut Vec<f64>) -> R<()> {
    match v {
        Value::Struct(s) if s.elems.data.len() == 1 => s.elems.data[0].iter().try_for_each(|v| flat(v, o)),
        v => {
            o.extend(&v.tensor()?.re);
            Ok(())
        }
    }
}
/// The members of an enumeration. They need numbers, as signals have.
fn members(it: &mut Interp, c: &Rc<ClassDef>) -> R<Rc<Members>> {
    let mut all = vec![];
    for (n, _) in &c.enums {
        let v = it.static_member(c, n, None, 1)?.remove(0);
        let x = v.scalar().map_err(|_| MError::new("Stateflow:data", format!("The enumeration '{}' must derive from Simulink.IntEnumType or an integer class.", c.name)))?;
        all.push((n.to_string(), x, v));
    }
    let Some(mut first) = all.first().map(|m| m.2.clone()) else { return err(format!("'{}' is not an enumeration.", c.name)) };
    if c.methods.get("getDefaultValue").is_some_and(|m| m.is_static) {
        first = it.static_member(c, "getDefaultValue", Some(vec![]), 1)?.remove(0);
    }
    Ok(Rc::new(Members { class: c.name.to_string(), all, first }))
}
/// Make an enumeration without a file.
pub fn define_enum(it: &mut Interp, name: &str, all: &[(String, f64)], base: &str, default: Option<&str>) -> R<Rc<ClassDef>> {
    let word = |s: &str| super::chart::word(s) && !s.contains('.');
    if let Some(n) = std::iter::once(name).chain(all.iter().map(|m| m.0.as_str())).find(|n| !word(n)) {
        return err_id("Simulink:DataType:Enum", format!("'{n}' is not a valid name for an enumeration or its member."));
    }
    let list: String = all.iter().map(|(n, x)| format!("{n}({x})\n")).collect();
    let more = default.map_or(String::new(), |d| format!("methods (Static)\nfunction v = getDefaultValue(), v = {name}.{d}; end\nend\n"));
    let src = format!("classdef {name} < {base}\nenumeration\n{list}end\n{more}end\n");
    it.define(crate::parser::parse(&src)?, &Default::default(), name, vec![])
}
/// The type a data item is declared with, and the value it begins with if it has none of its own.
pub fn declared(it: &mut Interp, vars: &Vars, d: &Data) -> R<(Shape, Option<Value>)> {
    let t = d.ty.trim();
    if let Some(n) = t.strip_prefix("Enum:").map(str::trim) {
        let c = it.class(n)?.filter(|c| !c.enums.is_empty()).ok_or_else(|| MError::new("Stateflow:data", format!("There is no enumeration '{n}' for the chart data '{}'.", d.name)))?;
        let m = members(it, &c)?;
        let v = m.first.clone();
        return Ok((Shape { members: Some(m), dims: Some(vec![1, 1]), ..Default::default() }, Some(v)));
    }
    if let Some(n) = t.strip_prefix("Bus:").map(str::trim) {
        let v = eval_in(it, vars, &format!("busvalue_('{}')", n.replace('\'', ""))).map_err(|e| MError::new("Stateflow:data", format!("Type of the chart data '{}': {}", d.name, e.msg)))?;
        return Ok((Shape::like(&v, &d.name)?, Some(v)));
    }
    let k = super::make::named_type(it, vars, t, &d.name, &[]).map_err(|e| if e.id == "Simulink:DataType:Invalid" { MError::new("Stateflow:data", format!("The data type '{t}' of the chart data '{}' is not valid.", d.name)) } else { e })?;
    Ok((Shape { class: k.map(|k| k.0), fix: k.and_then(|k| k.1), ..Default::default() }, None))
}
/// `Simulink.defineIntEnumType(name, members, numbers, 'DefaultValue', member, ...)`
pub fn int_enum(it: &mut Interp, a: &[Value]) -> R<()> {
    let bad = |m: &str| err_id("Simulink:DataType:Enum", m);
    let (name, words, x) = (a[0].str()?, a[1].str_list()?, a[2].tensor()?.re.clone());
    if words.is_empty() || x.len() != words.len() {
        return bad("The number of values must be that of the names.");
    }
    if x.iter().any(|v| v.fract() != 0.0 || v.abs() > 2147483647.0) {
        return bad("The values of an enumeration must be whole numbers.");
    }
    let mut first = None;
    for p in a[3..].chunks(2) {
        let [k, v] = p else { return bad("Options must be given as name and value pairs.") };
        match k.str()?.to_lowercase().as_str() {
            "defaultvalue" => first = Some(v.str()?),
            "description" | "headerfile" | "datascope" | "addclassnametoenumnames" | "storagetype" => {}
            k => return bad(&format!("Unknown option '{k}'.")),
        }
    }
    if let Some(f) = first.as_ref().filter(|f| !words.contains(f)) {
        return bad(&format!("The default value '{f}' is not one of the names."));
    }
    if (1..words.len()).any(|i| words[..i].contains(&words[i])) {
        return bad("The names of an enumeration must differ.");
    }
    let all: Vec<(String, f64)> = words.into_iter().zip(x).collect();
    define_enum(it, &name, &all, "Simulink.IntEnumType", first.as_deref()).map(|_| ())
}
