//! Model files in the classic text format.
use super::store::{self, Notes, Writing};
use super::tree::{self, Elem};
use super::*;

/// Read a model. Also returns blocks that this version cannot simulate.
pub fn read(text: &str) -> R<(Model, Notes)> {
    let top = tree::text(text)?;
    let Some(m) = top.kids.iter().find(|s| s.name == "Model" || s.name == "Library") else { return err("The file does not contain a model.") };
    let (mut o, notes) = store::model(m, &[], &|_| None)?;
    if let Some(s) = top.first("Stateflow") {
        slx::charts(&mut o, &slx::linked(s));
    }
    Ok((o, notes))
}
pub fn write(m: &Model) -> String {
    let mut o = Elem::new(if m.library { "Library" } else { "Model" });
    o.put("Name", &m.name);
    for (k, v) in &m.config {
        o.put(k, v);
    }
    o.kids.push(Writing::new(false).system(&m.root, &m.name, &m.name));
    tree::to_text(&o)
}
