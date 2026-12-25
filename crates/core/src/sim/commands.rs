//! Functions that build, change and run models.
use super::*;
use crate::builtins::{def, num, one, Table};
use crate::interp::Interp;
use crate::value::*;
use std::sync::Arc;

fn no_model<T>(n: &str) -> R<T> {
    err_id("Simulink:Commands:OpenSystemUnknownSystem", format!("There is no system named '{n}' open."))
}
/// Split at single slashes; a doubled slash belongs to the name.
fn parts(p: &str) -> Vec<String> {
    p.replace("//", "\u{1}").split('/').map(|s| s.replace('\u{1}', "/")).collect()
}
/// The model's name and the blocks leading to `path`.
fn locate(it: &Interp, path: &str) -> R<(String, Vec<u32>)> {
    let v = parts(path);
    let Some(m) = it.sim.models.get(&v[0]) else { return no_model(&v[0]) };
    let (mut at, mut s) = (vec![], Some(&m.root));
    for n in &v[1..] {
        match s.and_then(|s| Some((s, s.find(n)?))) {
            Some((q, id)) => {
                at.push(id);
                s = q.blocks[&id].sub.as_ref();
            }
            None => return err_id("Simulink:Commands:InvSimulinkObjectName", format!("Invalid block name '{path}'.")),
        }
    }
    Ok((v[0].clone(), at))
}
/// The system `path` names, for changing.
fn system<'a>(it: &'a mut Interp, path: &str) -> R<&'a mut System> {
    let (m, at) = locate(it, path)?;
    it.sim.dirty = true;
    let m = it.sim.models.get_mut(&m).unwrap();
    m.dirty = true;
    match m.system_mut(&at) {
        Some(s) => Ok(s),
        None => err(format!("'{path}' is not a system.")),
    }
}
fn split_parent(p: &str) -> R<(String, String)> {
    let v = parts(p);
    if v.len() < 2 {
        return err_id("Simulink:Commands:InvSimulinkObjectName", format!("Invalid block name '{p}'. Use 'model/block'."));
    }
    let up: Vec<String> = v[..v.len() - 1].iter().map(|s| s.replace('/', "//")).collect();
    Ok((up.join("/"), v[v.len() - 1].clone()))
}
fn text(v: &Value) -> R<String> {
    Ok(match v.str_opt() {
        Some(s) => s,
        None => crate::builtins::text_of(v)?,
    })
}
fn boxed(v: &Value) -> R<[f64; 4]> {
    let t = num(v)?;
    match t.re[..] {
        [l, t, r, b] if r > l && b > t => Ok([l, t, r, b]),
        _ => err("A position must be [left top right bottom]."),
    }
}
fn set_block(b: &mut Block, n: &str, v: &Value) -> R<()> {
    match n.to_lowercase().as_str() {
        "position" => b.pos = if v.is_text() { boxed(&Tensor::row(v.str()?.split(|c: char| "[], ;".contains(c)).filter_map(|x| x.parse().ok()).collect()).into())? } else { boxed(v)? },
        "orientation" => b.flip = v.str()? == "left",
        "blockmirror" => b.flip = v.str()? == "on",
        _ => {
            let s = text(v)?;
            if let Some(p) = spec(&b.kind).and_then(|s| s.params.iter().find(|p| p.name.eq_ignore_ascii_case(n))) {
                let hit = p.choices.iter().find(|c| c.eq_ignore_ascii_case(&s));
                if !p.choices.is_empty() && hit.is_none() {
                    return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{s}' for parameter '{}'. Use one of: {}.", p.name, p.choices.join(", ")));
                }
                b.set(n, hit.copied().unwrap_or(&s));
            } else if spec(&b.kind).is_some() {
                return err_id("Simulink:Commands:ParamUnknown", format!("{} block does not have a parameter named '{n}'.", b.kind));
            } else {
                b.set(n, &s);
            }
        }
    }
    Ok(())
}
/// Load `name` or a file path; returns the model's name.
pub fn load(it: &mut Interp, name: &str) -> R<String> {
    let p = PathBuf::from(name);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if p.extension().is_none() && it.sim.models.contains_key(name) {
        return Ok(name.into());
    }
    if p.extension().is_some_and(|e| e == "slx") {
        return err("Files of type .slx cannot be read yet. Save the model as .mdl instead.");
    }
    let file = if p.extension().is_some() { p.clone() } else { PathBuf::from(format!("{name}.mdl")) };
    let found = std::iter::once(file.clone()).chain(it.path.iter().map(|d| d.join(&file))).find(|f| f.is_file());
    let Some(f) = found else {
        return err_id("Simulink:Commands:OpenSystemUnknownSystem", format!("There is no model named '{name}' in the current folder or on the path."));
    };
    let bytes = std::fs::read(&f).map_err(|e| MError::new("", format!("Unable to read '{}': {e}", f.display())))?;
    let (mut m, skipped) = mdl::read(&String::from_utf8_lossy(&bytes))?;
    // The file's name is what other commands use.
    m.name = stem.clone();
    m.path = Some(std::path::absolute(&f).unwrap_or(f));
    if !skipped.is_empty() {
        it.warn("Simulink:Commands:LoadUnsupported", &format!("These blocks are not supported and stop the model from running: {}.", skipped.join(", ")));
    }
    it.sim.models.insert(stem.clone(), m);
    it.sim.current = stem.clone();
    it.sim.dirty = true;
    Ok(stem)
}
/// Write a model to its file, or to `to`.
pub fn save(m: &mut Model, to: Option<PathBuf>) -> R<()> {
    let p = to.or(m.path.clone()).unwrap_or_else(|| PathBuf::from(format!("{}.mdl", m.name)));
    if p.extension().is_some_and(|e| e == "slx") {
        return err("Models are saved as .mdl files; .slx is not supported.");
    }
    let p = if p.extension().is_none() { p.with_extension("mdl") } else { p };
    let mut c = m.clone();
    c.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    std::fs::write(&p, mdl::write(&c)).map_err(|e| MError::new("", format!("Unable to write '{}': {e}", p.display())))?;
    m.path = Some(std::path::absolute(&p).unwrap_or(p));
    m.dirty = false;
    Ok(())
}
fn columns(rows: &[f64], w: usize) -> Tensor {
    let n = if w == 0 { 0 } else { rows.len() / w };
    Tensor::new(vec![n, w], (0..w).flat_map(|j| (0..n).map(move |i| rows[i * w + j])).collect())
}

/// Run a model and keep its scope signals.
pub fn simulate(it: &mut Interp, m: &Model, input: Option<(Vec<f64>, Vec<f64>, usize)>) -> R<engine::Outcome> {
    let mut s = engine::Sim::new(it, m)?;
    for w in std::mem::take(&mut s.warnings) {
        it.warn("Simulink:Engine:Warning", &w);
    }
    let r = s.run(it, input.as_ref());
    it.flush_linalg_warning();
    for w in std::mem::take(&mut s.warnings) {
        it.warn("Simulink:Engine:Warning", &w);
    }
    let r = r?;
    let own = format!("{}/", m.name);
    it.sim.traces.retain(|k, _| !k.starts_with(&own));
    it.sim.displays.retain(|k, _| !k.starts_with(&own));
    let t = Arc::new(r.t.clone());
    for (p, q) in &r.scopes {
        it.sim.traces.insert(p.clone(), (t.clone(), q.clone()));
    }
    it.sim.displays.extend(r.displays.iter().cloned());
    it.sim.dirty = true;
    // Redraw scopes that are open, and open those that ask for it.
    let open: Vec<String> = it.sim.scopes.iter().filter(|(p, n)| p.starts_with(&own) && it.gfx.figs.contains_key(n)).map(|x| x.0.clone()).chain(r.open.iter().cloned()).collect();
    for p in open {
        open_scope(it, &p)?;
    }
    Ok(r)
}
/// Show a scope's signals from the last run in a figure.
pub fn open_scope(it: &mut Interp, path: &str) -> R<()> {
    let path = &plain_name(path);
    let (m, at) = locate(it, path)?;
    let xy = at.split_last().and_then(|(id, up)| it.sim.models[&m].system(up)?.blocks.get(id)).is_some_and(|b| b.kind == "XYGraph");
    let Some((t, tr)) = it.sim.traces.get(path).cloned() else {
        return err_id("Simulink:Commands:NoScopeData", format!("Run the model first: '{path}' has no signals to show."));
    };
    let before = it.gfx.current;
    let old = it.sim.scopes.get(path).copied().filter(|n| it.gfx.figs.contains_key(n));
    match old {
        Some(n) => {
            it.call("figure", vec![(n as f64).into()], 0)?;
            it.call("clf", vec![], 0)?;
        }
        None => {
            it.call("figure", vec![], 0)?;
        }
    }
    let n = it.gfx.current;
    it.gfx.fig().name = parts(path).pop().unwrap_or_default();
    it.sim.scopes.insert(path.into(), n);
    let w: usize = tr.ports.iter().map(|p| p.0).sum();
    let all = columns(&tr.data, w);
    let rows = t.len();
    let col = |a: usize, k: usize| Value::from(Tensor::new(vec![rows, k], all.re[a * rows..(a + k) * rows].to_vec()));
    if xy {
        it.call("plot", vec![col(0, 1), col(tr.ports[0].0, 1)], 0)?;
        for (f, s) in [("xlabel", "X Axis"), ("ylabel", "Y Axis")] {
            it.call(f, vec![s.into()], 0)?;
        }
        it.call("grid", vec!["on".into()], 0)?;
    } else {
        let mut a = 0;
        for (i, (k, jumps)) in tr.ports.iter().enumerate() {
            if tr.ports.len() > 1 {
                it.call("subplot", vec![(tr.ports.len() as f64).into(), 1.0.into(), (i as f64 + 1.0).into()], 0)?;
            }
            it.call(if *jumps { "stairs" } else { "plot" }, vec![Tensor::col(t.to_vec()).into(), col(a, *k)], 0)?;
            it.call("grid", vec!["on".into()], 0)?;
            if rows > 1 && t[0] < t[rows - 1] {
                it.call("xlim", vec![Tensor::row(vec![t[0], t[rows - 1]]).into()], 0)?;
            }
            if i + 1 == tr.ports.len() {
                it.call("xlabel", vec!["Time (seconds)".into()], 0)?;
            }
            a += k;
        }
    }
    if old.is_some() && it.gfx.figs.contains_key(&before) {
        it.gfx.current = before;
    }
    Ok(())
}
/// The result as a structure with tout, yout and stored signals.
fn output(r: &engine::Outcome) -> Value {
    let mut s = StructArr::from_pairs(vec![("tout", Tensor::col(r.t.clone()).into())]);
    if r.ny > 0 {
        s.set("yout", columns(&r.y, r.ny).into());
    }
    for v in &r.stored {
        let d = columns(&v.data, v.width);
        let time: Value = Tensor::col(r.t.clone()).into();
        let x: Value = match v.format.as_str() {
            "Array" => d.into(),
            "Structure" | "Structure With Time" => {
                let sig = StructArr::from_pairs(vec![("values", d.into()), ("dimensions", (v.width as f64).into())]);
                StructArr::from_pairs(vec![("time", if v.format == "Structure" { Value::empty() } else { time }), ("signals", sig.into())]).into()
            }
            _ => StructArr::from_pairs(vec![("Time", time), ("Data", d.into())]).into(),
        };
        s.set(&v.name, x);
    }
    s.into()
}
/// Run from a button: results go to `out` in the base workspace.
pub fn start(it: &mut Interp, name: &str) -> R<()> {
    let Some(m) = it.sim.models.get(name).cloned() else { return no_model(name) };
    let r = simulate(it, &m, None)?;
    let v = output(&r);
    it.frames[0].set(&"out".into(), v);
    Ok(())
}
fn names(it: &Interp, path: &str, s: &System, depth: f64, o: &mut Vec<(String, u32, Vec<u32>)>, at: &[u32]) {
    let _ = it;
    for (id, b) in &s.blocks {
        let p = format!("{path}/{}", b.name.replace('/', "//"));
        o.push((p.clone(), *id, at.to_vec()));
        if let (Some(x), true) = (&b.sub, depth > 1.0) {
            let mut at = at.to_vec();
            at.push(*id);
            names(it, &p, x, depth - 1.0, o, &at);
        }
    }
}

pub fn register(t: &mut Table) {
    def!(t, "new_system", 0, 2, |it, a, n| {
        let name = match a.first() {
            Some(v) => v.str()?,
            None => (0..).map(|i| if i == 0 { "untitled".to_string() } else { format!("untitled{i}") }).find(|n| !it.sim.models.contains_key(n)).unwrap(),
        };
        if !name.starts_with(|c: char| c.is_alphabetic()) || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return err_id("Simulink:Commands:NewSysInvalidName", format!("'{name}' is not a valid model name."));
        }
        if it.sim.models.contains_key(&name) {
            return err_id("Simulink:Commands:NewSysAlreadyExists", format!("A model named '{name}' already exists."));
        }
        it.sim.models.insert(name.clone(), Model::new(&name));
        it.sim.current = name.clone();
        it.sim.dirty = true;
        if n > 0 { one(&*name) } else { Ok(vec![]) }
    });
    def!(t, "simulink", 0, 0, |it, a, n| {
        let v = it.call("new_system", vec![], 1)?;
        it.call("open_system", v, 0)
    });
    def!(t, "load_system", 1, 1, |it, a, n| {
        let p = a[0].str()?;
        load(it, if p.ends_with(".mdl") { &p } else { p.split('/').next().unwrap_or("") }).map(|_| vec![])
    });
    t.insert("open_system", |it, a, _| {
        let Some(p) = a.first().map(|v| v.str()).transpose()? else { return err_id("MATLAB:minrhs", "Not enough input arguments.") };
        if p.ends_with(".mdl") || !p.contains('/') {
            let m = load(it, &p)?;
            it.sim.show = Some(m);
        } else {
            load(it, p.split('/').next().unwrap())?;
            let (m, at) = locate(it, &p)?;
            let b = at.split_last().and_then(|(id, up)| it.sim.models[&m].system(up)?.blocks.get(id)).map(|b| b.kind.clone()).unwrap_or_default();
            if b == "Scope" || b == "XYGraph" {
                open_scope(it, &p)?;
                return Ok(vec![]);
            }
            it.sim.show = Some(p);
        }
        it.sim.dirty = true;
        Ok(vec![])
    });
    def!(t, "save_system", 0, 2, |it, a, n| {
        let name = a.first().map_or(Ok(it.sim.current.clone()), |v| v.str())?;
        let to = a.get(1).map(|v| v.str()).transpose()?.map(PathBuf::from);
        let Some(m) = it.sim.models.get(&name) else { return no_model(&name) };
        let mut m = m.clone();
        save(&mut m, to)?;
        it.sim.models.remove(&name);
        m.name = m.path.as_ref().and_then(|p| p.file_stem()).map_or(name.clone(), |s| s.to_string_lossy().into_owned());
        if it.sim.current == name {
            it.sim.current = m.name.clone();
        }
        it.sim.models.insert(m.name.clone(), m);
        it.sim.dirty = true;
        Ok(vec![])
    });
    def!(t, "close_system", 0, 2, |it, a, n| {
        let name = a.first().map_or(Ok(it.sim.current.clone()), |v| v.str())?;
        let Some(m) = it.sim.models.get(&name) else { return no_model(&name) };
        match a.get(1).map(|v| v.is_true()).transpose()? {
            Some(true) => {
                it.call("save_system", vec![name.as_str().into()], 0)?;
            }
            None if m.dirty => return err_id("Simulink:Commands:CloseSysDirty", format!("Model '{name}' has unsaved changes. Use close_system('{name}', 0) to discard them, or 1 to save them.")),
            _ => {}
        }
        it.sim.models.remove(&name);
        it.sim.current = it.sim.models.keys().last().cloned().unwrap_or_default();
        it.sim.dirty = true;
        Ok(vec![])
    });
    def!(t, "bdroot" | "gcs", 0, 1, |it, a, n| match a.first() {
        Some(v) => one(&*parts(&v.str()?)[0]),
        None => one(&*it.sim.current.clone()),
    });
    def!(t, "bdIsLoaded", 1, 1, |it, a, n| one(it.sim.models.contains_key(&a[0].str()?)));
    def!(t, "arrangeSystem", 0, 1, |it, a, n| {
        let p = a.first().map_or(Ok(it.sim.current.clone()), |v| v.str())?;
        system(it, &p)?.arrange();
        Ok(vec![])
    });
    def!(t, "add_block", 2, 99, |it, a, n| {
        let (src, dst) = (a[0].str()?, a[1].str()?);
        let mut b = match locate(it, &src) {
            // An existing block is copied with its settings.
            Ok((m, at)) if !at.is_empty() => {
                let (id, up) = at.split_last().unwrap();
                it.sim.models[&m].system(up).unwrap().blocks[id].clone()
            }
            _ => match find_spec(&src) {
                Some(s) => Block::new(s),
                None => return err_id("Simulink:Commands:AddBlockInvSrcBlock", format!("There is no block named '{src}' in the library.")),
            },
        };
        let (up, name) = split_parent(&dst)?;
        b.name = name.clone();
        let mut unique = false;
        let mut placed = false;
        for p in a[2..].chunks(2) {
            let [k, v] = p else { return err("Parameters must be given as name and value pairs.") };
            let k = k.str()?;
            if k.eq_ignore_ascii_case("MakeNameUnique") {
                unique = v.str()? == "on";
                continue;
            }
            placed |= k.eq_ignore_ascii_case("Position");
            set_block(&mut b, &k, v)?;
        }
        let s = system(it, &up)?;
        if s.find(&name).is_some() && !unique {
            return err_id("Simulink:Commands:AddBlockExists", format!("A block named '{name}' already exists in '{up}'."));
        }
        if !placed {
            // Fill rows from the left so blocks do not cover each other.
            let k = s.blocks.len() as f64;
            b.move_to(60.0 + 130.0 * (k % 6.0), 60.0 + 100.0 * (k / 6.0).floor());
        }
        if ["Inport", "Outport"].contains(&b.kind.as_str()) && !a[2..].iter().step_by(2).any(|v| v.str_opt().is_some_and(|k| k.eq_ignore_ascii_case("Port"))) {
            let used = s.count(&b.kind);
            b.set("Port", &(used + 1).to_string());
        }
        let id = s.add(b);
        let name = s.blocks[&id].name.clone();
        if n > 0 { one(&*format!("{up}/{name}")) } else { Ok(vec![]) }
    });
    def!(t, "delete_block", 1, 1, |it, a, n| {
        for p in a[0].str_list()? {
            let (_, at) = locate(it, &p)?;
            let (up, _) = split_parent(&p)?;
            let s = system(it, &up)?;
            s.remove(at[at.len() - 1]);
        }
        Ok(vec![])
    });
    def!(t, "add_line", 2, 5, |it, a, n| line(it, a, true));
    t.insert("delete_line", |it, a, _| {
        if a.len() < 3 {
            return err_id("MATLAB:minrhs", "Not enough input arguments.");
        }
        line(it, a, false)
    });
    def!(t, "set_param", 1, 99, |it, a, n| {
        let p = a[0].str()?;
        let (m, at) = locate(it, &p)?;
        if a.len() % 2 == 0 {
            return err("Parameters must be given as name and value pairs.");
        }
        let start_now = |k: &str, v: &Value| k.eq_ignore_ascii_case("SimulationCommand") && v.str_opt().is_some_and(|s| s == "start");
        let mut run = false;
        for q in a[1..].chunks(2) {
            let k = q[0].str()?;
            if at.is_empty() {
                if start_now(&k, &q[1]) {
                    run = true;
                    continue;
                }
                let s = text(&q[1])?;
                match CONFIG.iter().find(|c| c.name.eq_ignore_ascii_case(&k)) {
                    None => return err_id("Simulink:Commands:ParamUnknown", format!("The model does not have a parameter named '{k}'.")),
                    Some(c) if c.name == "Solver" && !SOLVERS.contains(&s.as_str()) => return err_id("Simulink:Commands:SetParamInvArg", format!("Unknown solver '{s}'. Use one of: {}.", SOLVERS.join(", "))),
                    Some(c) if c.name != "Solver" && !c.choices.is_empty() && !c.choices.contains(&s.as_str()) => return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{s}' for parameter '{}'.", c.name)),
                    _ => {}
                }
                it.sim.models.get_mut(&m).unwrap().set(&k, &s);
                it.sim.dirty = true;
                continue;
            }
            let (id, up) = at.split_last().unwrap();
            let model = it.sim.models.get_mut(&m).unwrap();
            let s = model.system_mut(up).unwrap();
            if k.eq_ignore_ascii_case("Name") {
                let v = q[1].str()?;
                if v.trim().is_empty() || s.find(&v).is_some_and(|x| x != *id) {
                    return err(format!("The name '{v}' is empty or already taken."));
                }
                s.blocks.get_mut(id).unwrap().name = v;
            } else {
                set_block(s.blocks.get_mut(id).unwrap(), &k, &q[1])?;
            }
            // Fewer ports leave lines with nowhere to go.
            s.tidy();
            model.dirty = true;
            it.sim.dirty = true;
        }
        if run {
            start(it, &m)?;
        }
        Ok(vec![])
    });
    def!(t, "get_param", 2, 2, |it, a, n| {
        let (p, k) = (a[0].str()?, a[1].str()?);
        let (m, at) = locate(it, &p)?;
        let model = &it.sim.models[&m];
        let unknown = |what: &str| err_id("Simulink:Commands:ParamUnknown", format!("{what} does not have a parameter named '{k}'."));
        let low = k.to_lowercase();
        if at.is_empty() {
            return match low.as_str() {
                "name" => one(&*m),
                "blocks" => one(Value::cellstr(&model.root.blocks.values().map(|b| b.name.clone()).collect::<Vec<_>>(), true)),
                "dirty" => one(if model.dirty { "on" } else { "off" }),
                "filename" => one(&*model.path.as_ref().map_or(String::new(), |p| p.display().to_string())),
                "simulationstatus" => one("stopped"),
                _ => match model.get(&k) {
                    Some(v) => one(v),
                    None => unknown("The model"),
                },
            };
        }
        let (id, up) = at.split_last().unwrap();
        let b = &model.system(up).unwrap().blocks[id];
        match low.as_str() {
            "name" => one(&*b.name),
            "blocktype" => one(&*b.kind),
            "parent" => one(&*split_parent(&p)?.0),
            "position" => one(Tensor::row(b.pos.to_vec())),
            "orientation" => one(if b.flip { "left" } else { "right" }),
            "blocks" if b.sub.is_some() => one(Value::cellstr(&b.sub.as_ref().unwrap().blocks.values().map(|b| b.name.clone()).collect::<Vec<_>>(), true)),
            "ports" => {
                let (i, o) = b.ports();
                one(Tensor::row(vec![i as f64, o as f64]))
            }
            "dialogparameters" => one(Value::cellstr(&spec(&b.kind).map_or(vec![], |s| s.params.iter().map(|p| p.name).collect::<Vec<_>>()), true)),
            _ => {
                let known = b.params.iter().any(|p| p.0.eq_ignore_ascii_case(&k)) || spec(&b.kind).is_some_and(|s| s.params.iter().any(|p| p.name.eq_ignore_ascii_case(&k)));
                if known { one(b.get(&k)) } else { unknown(&format!("{} block", b.kind)) }
            }
        }
    });
    def!(t, "find_system", 0, 99, |it, a, n| {
        if a.is_empty() {
            return one(Value::cellstr(&it.sim.models.keys().collect::<Vec<_>>(), true));
        }
        let mut rest = &a[..];
        let mut root = it.sim.current.clone();
        if a.len() % 2 == 1 {
            root = a[0].str()?;
            rest = &a[1..];
        }
        let (mut depth, mut want) = (f64::INFINITY, vec![]);
        for p in rest.chunks(2) {
            let k = p[0].str()?;
            if k.eq_ignore_ascii_case("SearchDepth") {
                depth = p[1].scalar()?;
            } else {
                want.push((k, text(&p[1])?));
            }
        }
        let (m, at) = locate(it, &root)?;
        let Some(s) = it.sim.models[&m].system(&at) else { return err(format!("'{root}' is not a system.")) };
        let mut o = vec![];
        if depth >= 1.0 {
            names(it, &root, s, depth, &mut o, &at);
        }
        let mut hits: Vec<String> = if want.is_empty() { vec![root.clone()] } else { vec![] };
        for (p, id, up) in o {
            let b = &it.sim.models[&m].system(&up).unwrap().blocks[&id];
            if want.iter().all(|(k, v)| match k.to_lowercase().as_str() {
                "blocktype" => b.kind.eq_ignore_ascii_case(v),
                "name" => b.name == *v,
                _ => b.get(k) == v,
            }) {
                hits.push(p);
            }
        }
        one(Value::cellstr(&hits, true))
    });
    def!(t, "sim", 1, 99, |it, a, n| {
        let name = load(it, &a[0].str()?)?;
        let mut m = it.sim.models[&name].clone();
        let mut input = None;
        let mut set = |m: &mut Model, k: &str, v: &Value| -> R<()> {
            if m.get(k).is_none() {
                return err_id("Simulink:Commands:ParamUnknown", format!("The model does not have a parameter named '{k}'."));
            }
            m.set(k, &text(v)?);
            Ok(())
        };
        let mut i = 1;
        if let Some(Value::Struct(s)) = a.get(1) {
            for (k, v) in s.keys.iter().zip(&s.elems.data[0]) {
                set(&mut m, k, v)?;
            }
            i = 2;
        } else if a.get(1).is_some_and(|v| !v.is_text()) {
            // The older form: time span, options, inputs.
            match num(&a[1])?.re[..] {
                [] => {}
                [tf] => set(&mut m, "StopTime", &tf.into())?,
                ref v => {
                    set(&mut m, "StartTime", &v[0].into())?;
                    set(&mut m, "StopTime", &v[v.len() - 1].into())?;
                }
            }
            if let Some(u) = a.get(3) {
                input = engine::time_table(u);
                if input.is_none() {
                    return err("The input must be [time, values] with increasing times.");
                }
            }
            i = a.len();
        }
        for p in a[i..].chunks(2) {
            let [k, v] = p else { return err("Parameters must be given as name and value pairs.") };
            set(&mut m, &k.str()?, v)?;
        }
        let r = simulate(it, &m, input)?;
        if n >= 2 {
            return Ok(vec![Tensor::col(r.t.clone()).into(), columns(&r.x, r.nx).into(), columns(&r.y, r.ny).into()]);
        }
        one(output(&r))
    });
    def!(t, "linmod", 1, 3, |it, a, n| {
        let name = load(it, &a[0].str()?)?;
        let m = it.sim.models[&name].clone();
        let mut s = engine::Sim::new(it, &m)?;
        let v = |k: usize| -> R<Option<Vec<f64>>> { a.get(k).map(|v| num(v).map(|t| t.re.clone())).transpose() };
        let r = s.linearize(it, v(1)?, v(2)?)?;
        if n <= 1 {
            let [p, q, r, s] = r;
            return one(StructArr::from_pairs(vec![("a", p.into()), ("b", q.into()), ("c", r.into()), ("d", s.into())]));
        }
        Ok(r.into_iter().map(Value::from).collect())
    });
}
pub const SOLVERS: [&str; 12] = ["ode45", "ode23", "ode23s", "ode15s", "ode23t", "ode23tb", "VariableStepDiscrete", "ode1", "ode2", "ode3", "ode4", "FixedStepDiscrete"];

fn line(it: &mut Interp, a: Vec<Value>, add: bool) -> R<Vec<Value>> {
    let sys = a[0].str()?;
    let (from, to) = match (a.get(1), a.get(2)) {
        (Some(f), Some(t)) => (f.str_list()?, t.str_list()?),
        _ => return err("Give the ports to connect, such as 'Step/1' and 'Gain/1'."),
    };
    if from.len() != to.len() {
        return err("The lists of ports must have the same length.");
    }
    let s = system(it, &sys)?;
    for (f, t) in from.iter().zip(&to) {
        let port = |p: &str, out: bool| -> R<(u32, usize)> {
            let bad = || MError::new("Simulink:Commands:AddLineInvPort", format!("Invalid port '{p}'. Use 'block/number'."));
            let (b, k) = p.rsplit_once('/').ok_or_else(bad)?;
            let id = s.find(&b.replace("//", "/")).ok_or_else(|| MError::new("Simulink:Commands:InvSimulinkObjectName", format!("Invalid block name '{b}' in '{sys}'.")))?;
            let q = &s.blocks[&id];
            let k = match k.parse::<usize>() {
                Ok(k) if k > 0 => k - 1,
                _ if out && k.eq_ignore_ascii_case("state") => 1,
                _ if !out => q.controls().iter().position(|c| c.eq_ignore_ascii_case(k)).map(|i| i + q.ports().0).ok_or_else(bad)?,
                _ => return Err(bad()),
            };
            Ok((id, k))
        };
        let l = Line { from: port(f, true)?, to: port(t, false)? };
        if add {
            if s.lines.iter().any(|x| x.to == l.to) {
                return err_id("Simulink:Commands:AddLineDstAlreadyConnected", format!("The input '{t}' is already connected."));
            }
            s.connect(l)?;
        } else {
            let n = s.lines.len();
            s.lines.retain(|x| *x != l);
            if n == s.lines.len() {
                return err(format!("There is no line from '{f}' to '{t}'."));
            }
        }
    }
    Ok(vec![])
}
