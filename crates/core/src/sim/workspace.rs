//! The workspace of a model: variables that only its blocks see. They come from a program and from
//! values kept with the model, as a MAT-file written in base 64, so that every kind of model file holds them.
use super::mask::{run, Vars};
use super::Model;
use crate::builtins::objects;
use crate::builtins::Table;
use crate::interp::Interp;
use crate::value::*;

const CODE: &str = "ModelWorkspaceCode";
const DATA: &str = "ModelWorkspaceData";
const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn encode(d: &[u8]) -> String {
    let mut o = String::new();
    for c in d.chunks(3) {
        let v = (0..3).fold(0u32, |v, i| v << 8 | c.get(i).copied().unwrap_or(0) as u32);
        for i in 0..4 {
            o.push(if i <= c.len() { SIGNS[(v >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}
fn decode(s: &str) -> Vec<u8> {
    let v: Vec<u32> = s.bytes().filter_map(|b| SIGNS.iter().position(|c| *c == b)).map(|p| p as u32).collect();
    v.chunks(4).flat_map(|c| {
        let x = (0..4).fold(0u32, |x, i| x << 6 | c.get(i).copied().unwrap_or(0));
        (0..c.len().saturating_sub(1)).map(move |i| (x >> (16 - 8 * i)) as u8)
    }).collect()
}
/// The values kept with the model.
fn kept(it: &mut Interp, m: &Model) -> R<Vec<(String, Value)>> {
    let s = m.get(DATA).unwrap_or("");
    if s.is_empty() { Ok(vec![]) } else { Ok(objects::load(it, &decode(s))?.0) }
}
/// All variables of the workspace; values kept with the model come after its program.
pub fn vars(it: &mut Interp, m: &Model) -> R<Vars> {
    let wrong = |e: MError| if e.id == "RustLab:interrupt" { e } else { MError::new("Simulink:Workspace:Source", format!("Error in the workspace of model '{}': {}", m.name, e.msg)) };
    let code = m.get(CODE).unwrap_or("").to_string();
    let mut v = if code.trim().is_empty() { vec![] } else { run(it, &code, vec![]).map_err(wrong)? };
    for (n, x) in kept(it, m).map_err(wrong)? {
        v.retain(|y| *y.0 != *n);
        v.push((n.as_str().into(), x));
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(v)
}
/// Values a Model block gives for the arguments of its model: a structure, or a list in the order of their names.
pub fn arguments(m: &Model, given: &Value, v: &mut Vars) -> R<()> {
    let names: Vec<String> = m.get("ParameterArgumentNames").unwrap_or("").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    let pairs: Vec<(String, Value)> = match given {
        Value::Struct(s) if s.elems.data.len() == 1 => s.keys.iter().map(|k| k.to_string()).zip(s.elems.data[0].iter().cloned()).collect(),
        Value::Cell(c) => names.iter().cloned().zip(c.data.iter().cloned()).collect(),
        x => names.iter().take(1).cloned().map(|n| (n, x.clone())).collect(),
    };
    for (n, x) in pairs {
        if !names.contains(&n) {
            return err_id("Simulink:modelReference:ParamArg", format!("The model '{}' has no argument named '{n}'.", m.name));
        }
        v.retain(|y| *y.0 != *n);
        v.push((n.as_str().into(), x));
    }
    Ok(())
}
pub fn register(t: &mut Table) {
    // modelws_(model): the variables as a structure, the program, and the names of the values kept.
    t.insert("modelws_", |it, a, _| {
        let n = a[0].str()?;
        let Some(m) = it.sim.models.get(&n).cloned() else { return err_id("Simulink:Commands:InvSimulinkObjectName", format!("There is no open model named '{n}'.")) };
        // modelws_(model, structure): keep these values.
        if let Some(v) = a.get(1) {
            let Value::Struct(s) = v else { return err("A structure is expected.") };
            let list: Vec<(String, Value)> = s.elems.data.first().map_or(vec![], |d| s.keys.iter().map(|k| k.to_string()).zip(d.iter().cloned()).collect());
            let (d, lost) = objects::save(it, &list, false)?;
            if let Some(n) = lost.first() {
                return err_id("Simulink:Workspace:Type", format!("The variable '{n}' has a type that cannot be kept in the workspace of a model."));
            }
            let d = if list.is_empty() { String::new() } else { encode(&d) };
            it.sim.models.get_mut(&n).unwrap().set(DATA, &d);
            it.sim.dirty = true;
            return Ok(vec![]);
        }
        let own = kept(it, &m)?;
        let pack = |v: Vec<(String, Value)>| -> Value {
            let mut s = StructArr::from_pairs(vec![]);
            v.into_iter().for_each(|(k, v)| s.set(&k, v));
            s.into()
        };
        let all = vars(it, &m)?.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        Ok(vec![pack(all), m.get(CODE).unwrap_or("").into(), pack(own)])
    });
    // [out..., structure] = wsrun_(structure, code, number of outputs): run in a workspace of its own.
    t.insert("wsrun_", |it, a, _| {
        let Value::Struct(s) = &a[0] else { return err("A structure is expected.") };
        let v: Vars = s.elems.data.first().map_or(vec![], |d| s.keys.iter().cloned().zip(d.iter().cloned()).collect());
        let (mut o, v) = super::mask::run_for(it, &a[1].str()?, v, a[2].scalar()? as usize)?;
        let mut s = StructArr::from_pairs(vec![]);
        v.into_iter().for_each(|(k, v)| s.set(&k, v));
        o.push(s.into());
        Ok(o)
    });
}
#[test]
fn base64_and_back() {
    for n in 0..9u8 {
        let d: Vec<u8> = (0..n).map(|k| k.wrapping_mul(77) ^ 0xa5).collect();
        assert_eq!(decode(&encode(&d)), d);
    }
    assert_eq!(encode(b"Man y"), "TWFuIHk=");
}
