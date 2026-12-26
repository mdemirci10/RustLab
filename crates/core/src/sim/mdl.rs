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
        let s = chart_file::linked(s);
        slx::charts(&mut o, &s);
        // Kept for saving, as if it came from the other format.
        o.parts = std::sync::Arc::new(vec![(slx::MACHINE.into(), tree::to_xml(&s).into_bytes())]);
    } else {
        slx::charts(&mut o, &Elem::new("Stateflow"));
    }
    Ok((o, notes))
}
pub fn write(m: &Model) -> String {
    let mut o = Elem::new(if m.library { "Library" } else { "Model" });
    o.put("Name", &m.name);
    for (k, v) in &m.config {
        o.put(k, v);
    }
    let mut w = Writing::new(false);
    o.kids.push(w.system(&m.root, &m.name, &m.name));
    let old = m.parts.iter().find(|p| p.0 == slx::MACHINE).and_then(|p| tree::xml(&p.1).ok());
    let charts = slx::machine(m, old, &w.charts).0;
    tree::to_text(&o) + &charts.map_or(String::new(), |s| tree::to_text(&chart_file::flat(&s, &m.name)))
}
