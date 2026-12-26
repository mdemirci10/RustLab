//! Functions that build, change and run models.
use super::*;
use crate::builtins::{def, num, one, Table};
use crate::interp::Interp;
use crate::value::*;
use super::engine::{Stored, To};
use super::kernel::Ty;
use std::sync::{atomic::Ordering, Arc};

fn is_file(p: &str) -> bool {
    p.ends_with(".mdl") || p.ends_with(".slx")
}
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
/// Texts of a value: a cell array gives several.
fn texts(v: &Value) -> R<Vec<String>> {
    match v {
        Value::Cell(c) => c.data.iter().map(text).collect(),
        v => Ok(vec![text(v)?]),
    }
}
fn set_block(b: &mut Block, n: &str, v: &Value) -> R<()> {
    let low = n.to_lowercase();
    // Settings of a mask come before those of the block.
    if let Some(p) = b.mask.as_mut().and_then(|m| m.param_mut(n)) {
        let s = text(v)?;
        let o = p.options();
        if !o.is_empty() && !o.contains(&s.as_str()) || p.style.starts_with("checkbox") && s != "on" && s != "off" {
            return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{s}' for parameter '{n}'."));
        }
        p.value = s;
        return Ok(());
    }
    if low.starts_with("mask") {
        if low == "mask" {
            match (v.str()?.as_str(), b.mask.is_some()) {
                ("off", _) => b.mask = None,
                (_, false) => b.mask = Some(Box::new(Mask::new())),
                _ => {}
            }
            return Ok(());
        }
        let t = texts(v)?;
        if b.mask.get_or_insert_with(|| Box::new(Mask::new())).set(n, &t) {
            return Ok(());
        }
    }
    match low.as_str() {
        "position" => b.pos = if v.is_text() { boxed(&Tensor::row(v.str()?.split(|c: char| "[], ;".contains(c)).filter_map(|x| x.parse().ok()).collect()).into())? } else { boxed(v)? },
        "orientation" => (b.flip, b.rot) = match v.str()?.to_lowercase().as_str() {
            "left" => (true, 0),
            "down" => (false, 1),
            "up" => (false, 3),
            "right" => (false, 0),
            o => return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{o}' for parameter 'Orientation'.")),
        },
        "blockrotation" => b.rot = (text(v)?.parse::<f64>().unwrap_or(0.0) / 90.0).round().rem_euclid(4.0) as u8,
        "blockmirror" => b.flip = v.str()? == "on",
        "linkstatus" if ["none", "inactive"].contains(&text(v)?.as_str()) => b.link = None,
        _ => {
            let s = text(v)?;
            if let Some(p) = param(&b.kind, n) {
                let hit = p.choices.iter().find(|c| c.eq_ignore_ascii_case(&s));
                if !p.choices.is_empty() && !p.open() && hit.is_none() {
                    return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{s}' for parameter '{}'. Use one of: {}.", p.name, p.choices.join(", ")));
                }
                b.set(n, hit.copied().unwrap_or(&s));
            } else if spec(&b.kind).is_some() && b.kind != "MATLABSystem" {
                return err_id("Simulink:Commands:ParamUnknown", format!("{} block does not have a parameter named '{n}'.", b.kind));
            } else {
                b.set(n, &s);
            }
        }
    }
    Ok(())
}

// ---- files ----

/// Find a model's file by name; .slx files come first.
fn locate_file(it: &Interp, name: &str) -> Option<PathBuf> {
    let p = PathBuf::from(name);
    let known = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("slx") || e.eq_ignore_ascii_case("mdl"));
    let files = if known { vec![p] } else { vec![PathBuf::from(format!("{name}.slx")), PathBuf::from(format!("{name}.mdl"))] };
    std::iter::once(PathBuf::new()).chain(it.path.iter().cloned()).flat_map(|d| files.iter().map(move |f| d.join(f)).collect::<Vec<_>>()).find(|f| f.is_file())
}
/// Read a model file of either kind.
pub fn read_file(f: &std::path::Path) -> R<(Model, store::Notes)> {
    let bytes = std::fs::read(f).map_err(|e| MError::new("", format!("Unable to read '{}': {e}", f.display())))?;
    // The contents decide, whatever the file is called.
    let (mut m, notes) = if bytes.starts_with(b"PK") { slx::read(&bytes)? } else { mdl::read(&String::from_utf8_lossy(&bytes))? };
    m.name = f.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    m.path = Some(std::path::absolute(f).unwrap_or(f.to_path_buf()));
    Ok((m, notes))
}
/// The library or model `name`: one that is open, or its file next to `near` or on the path.
fn other_model(it: &Interp, name: &str, near: Option<&PathBuf>) -> Option<Model> {
    if let Some(m) = it.sim.models.get(name) {
        return Some(m.clone());
    }
    let beside = near.and_then(|p| p.parent()).and_then(|d| ["slx", "mdl"].iter().map(|e| d.join(format!("{name}.{e}"))).find(|f| f.is_file()));
    read_file(&beside.or_else(|| locate_file(it, name))?).ok().map(|x| x.0)
}
/// Fill in blocks that come from libraries, and learn the ports of referenced models and S-functions.
pub fn settle(it: &mut Interp, m: &mut Model) -> Vec<String> {
    fn walk(it: &mut Interp, s: &mut System, near: Option<&PathBuf>, libs: &mut BTreeMap<String, Option<Model>>, missing: &mut Vec<String>, depth: usize) {
        for b in s.blocks.values_mut() {
            if let (Some(l), true) = (b.link.clone(), b.sub.is_none() && spec(&b.kind).is_none() && depth < 20) {
                let v = parts(&l);
                let lib = libs.entry(v[0].clone()).or_insert_with(|| other_model(it, &v[0], near));
                let source = lib.as_ref().and_then(|m| {
                    let mut s = Some(&m.root);
                    let mut hit = None;
                    for n in &v[1..] {
                        hit = s.and_then(|s| Some(&s.blocks[&s.find(n)?]));
                        s = hit.and_then(|b| b.sub.as_ref());
                    }
                    hit.cloned()
                });
                match source {
                    Some(src) => {
                        let own = std::mem::take(&mut b.params);
                        (b.kind, b.params, b.sub, b.mask, b.given) = (src.kind, src.params, src.sub, src.mask, src.given);
                        for (k, v) in own {
                            match b.mask.as_mut().and_then(|m| m.param_mut(&k)) {
                                Some(p) => p.value = v,
                                None if !["SourceType", "SourceProductName"].contains(&k.as_str()) => b.set(&k, &v),
                                None => {}
                            }
                        }
                    }
                    None => missing.push(l),
                }
            }
            if b.kind == "ModelReference" {
                let n = b.get("ModelName").trim_end_matches(".slx").trim_end_matches(".mdl").to_string();
                if let Some(m) = libs.entry(n.clone()).or_insert_with(|| other_model(it, &n, near)) {
                    b.given = Some((m.root.count("Inport"), m.root.count("Outport")));
                }
            }
            if let Some(x) = &mut b.sub {
                walk(it, x, near, libs, missing, depth + 1);
            }
        }
        s.tidy();
    }
    let (mut missing, near) = (vec![], m.path.clone());
    walk(it, &mut m.root, near.as_ref(), &mut BTreeMap::new(), &mut missing, 0);
    missing
}
/// A model that a Model block refers to, ready to be built.
pub(super) fn referenced(it: &mut Interp, name: &str) -> R<Model> {
    let Some(mut m) = other_model(it, name, None) else {
        return err_id("Simulink:Commands:OpenSystemUnknownSystem", format!("There is no model named '{name}' in the current folder or on the path."));
    };
    settle(it, &mut m);
    Ok(m)
}
/// Run one of the model's own pieces of code in the base workspace.
pub(super) fn callback(it: &mut Interp, m: &Model, n: &str) -> R<()> {
    let code = m.get(n).unwrap_or("").trim().to_string();
    if code.is_empty() {
        return Ok(());
    }
    it.call("evalin", vec!["base".into(), code.as_str().into()], 0).map(|_| ()).map_err(|e| if e.id == "RustLab:interrupt" { e } else { MError::new("Simulink:Commands:Callback", format!("Error in {n} of '{}': {}", m.name, e.msg)) })
}
/// Load `name` or a file path; returns the model's name.
pub fn load(it: &mut Interp, name: &str) -> R<String> {
    if it.sim.models.contains_key(name) {
        return Ok(name.into());
    }
    let Some(f) = locate_file(it, name) else {
        return err_id("Simulink:Commands:OpenSystemUnknownSystem", format!("There is no model named '{name}' in the current folder or on the path."));
    };
    let (mut m, notes) = read_file(&f)?;
    let stem = m.name.clone();
    callback(it, &m, "PreLoadFcn")?;
    let missing = settle(it, &mut m);
    if !notes.unknown.is_empty() {
        it.warn("Simulink:Commands:LoadUnsupported", &format!("These blocks are not supported and stop the model from running: {}.", notes.unknown.join(", ")));
    }
    if !missing.is_empty() {
        it.warn("Simulink:Libraries:MissingBlock", &format!("These library blocks were not found: {}. Put the library files next to the model.", missing.join(", ")));
    }
    let after = m.get("PostLoadFcn").is_some_and(|c| !c.is_empty()).then(|| m.clone());
    it.sim.models.insert(stem.clone(), m);
    it.sim.current = stem.clone();
    it.sim.dirty = true;
    if let Some(m) = after {
        callback(it, &m, "PostLoadFcn")?;
    }
    Ok(stem)
}
/// Write a model to its file, or to `to`.
pub fn save(m: &mut Model, to: Option<PathBuf>) -> R<()> {
    let p = to.or(m.path.clone()).unwrap_or_else(|| PathBuf::from(format!("{}.slx", m.name)));
    // Without an ending, the kind of file stays as it is.
    let p = if p.extension().is_none() { p.with_extension(m.path.as_ref().and_then(|p| p.extension()).unwrap_or("slx".as_ref())) } else { p };
    let mut c = m.clone();
    c.name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let bytes = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mdl")) { mdl::write(&c).into_bytes() } else { slx::write(&c) };
    // A failure half way must not cost the old file.
    let part = p.with_extension("rltmp");
    std::fs::write(&part, bytes).and_then(|_| std::fs::rename(&part, &p)).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        MError::new("", format!("Unable to write '{}': {e}", p.display()))
    })?;
    m.path = Some(std::path::absolute(&p).unwrap_or(p));
    m.dirty = false;
    Ok(())
}
fn columns(rows: &[f64], w: usize) -> Tensor {
    let n = if w == 0 { 0 } else { rows.len() / w };
    Tensor::new(vec![n, w], (0..w).flat_map(|j| (0..n).map(move |i| rows[i * w + j])).collect())
}

/// Run a model and keep its scope signals.
pub fn simulate(it: &mut Interp, m: &Model, input: Option<Table3>) -> R<engine::Outcome> {
    let c = it.sim.control.clone();
    if c.running.swap(true, Ordering::Relaxed) {
        return err("A simulation is already running.");
    }
    c.stop.store(false, Ordering::Relaxed);
    // Asked to go step by step from the start.
    c.pause.store(c.steps.load(Ordering::Relaxed) > 0, Ordering::Relaxed);
    // Also when something goes badly wrong inside.
    struct End(std::sync::Arc<Control>);
    impl Drop for End {
        fn drop(&mut self) {
            self.0.running.store(false, Ordering::Relaxed);
            self.0.pause.store(false, Ordering::Relaxed);
            self.0.steps.store(0, Ordering::Relaxed);
        }
    }
    let _end = End(c);
    simulate_now(it, m, input)
}
type Table3 = (Vec<f64>, Vec<f64>, usize);
fn simulate_now(it: &mut Interp, m: &Model, mut input: Option<Table3>) -> R<engine::Outcome> {
    if m.get("SimulationMode") == Some("external") {
        return super::external::run(it, m);
    }
    let mut own = m.clone();
    settle(it, &mut own);
    let m = &own;
    callback(it, m, "InitFcn")?;
    let mut s = engine::Sim::build(it, m, m.get("SimulationMode") != Some("normal"))?;
    for w in std::mem::take(&mut s.warnings) {
        it.warn("Simulink:Engine:Warning", &w);
    }
    let given = |it: &mut Interp, n: &str| kernel::eval_in(it, &vec![], m.get(n).unwrap()).map_err(|e| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting for '{n}': {}", e.msg)));
    if input.is_none() && m.get("LoadExternalInput") == Some("on") {
        input = engine::time_table(&given(it, "ExternalInput")?);
        if input.is_none() {
            return err("ExternalInput must be [time, values] with increasing times.");
        }
    }
    if m.get("LoadInitialState") == Some("on") {
        s.x0 = Some(num(&given(it, "InitialState")?)?.re.clone());
    }
    callback(it, m, "StartFcn")?;
    let rapid = m.get("SimulationMode") == Some("rapid-accelerator");
    let ready = if rapid || m.get("SimulationMode") == Some("accelerator") {
        match s.ready(it, rapid) {
            Ok(r) => Some(r),
            // What cannot be compiled still runs.
            Err(e) => {
                it.warn("Simulink:Accelerator:Fallback", &format!("The model '{}' runs in normal mode, because it cannot run in the mode '{}': {}", m.name, m.get("SimulationMode").unwrap_or(""), e.msg));
                None
            }
        }
    } else {
        None
    };
    let r = match &ready {
        Some(r) => s.run_compiled(it, r, input.as_ref()),
        None => s.run(it, input.as_ref()),
    };
    it.flush_linalg_warning();
    for w in std::mem::take(&mut s.warnings) {
        it.warn("Simulink:Engine:Warning", &w);
    }
    let r = r?;
    publish(it, m, &r)?;
    Ok(r)
}
/// Keep the results of a run for scopes and displays.
pub(super) fn publish(it: &mut Interp, m: &Model, r: &engine::Outcome) -> R<()> {
    let own = format!("{}/", m.name);
    it.sim.traces.retain(|k, _| !k.starts_with(&own));
    it.sim.displays.retain(|k, _| !k.starts_with(&own));
    let t = Arc::new(r.t.clone());
    for (p, q) in &r.scopes {
        it.sim.traces.insert(p.clone(), (t.clone(), q.clone()));
    }
    it.sim.displays.extend(r.displays.iter().cloned());
    it.sim.dirty = true;
    for f in &r.stored {
        if let To::File(name) = &f.to {
            to_file(it, name, f, &r.t)?;
        }
    }
    // Redraw scopes that are open, and open those that ask for it.
    let open: Vec<String> = it.sim.scopes.iter().filter(|(p, n)| p.starts_with(&own) && it.gfx.figs.contains_key(n)).map(|x| x.0.clone()).chain(r.open.iter().cloned()).collect();
    for p in open {
        open_scope(it, &p)?;
    }
    callback(it, m, "StopFcn")?;
    Ok(())
}
/// Save one signal as a variable of a MAT-file.
fn to_file(it: &mut Interp, name: &str, f: &Stored, t: &[f64]) -> R<()> {
    let v: Value = if f.format == "Array" {
        // One row for the times and one for each element.
        let w = f.ty.len() + 1;
        Tensor::new(vec![w, t.len()], t.iter().zip(f.data.chunks(w - 1)).flat_map(|(t, r)| std::iter::once(*t).chain(r.iter().copied()).collect::<Vec<_>>()).collect()).into()
    } else {
        series(t, &f.ty, &f.data)
    };
    let mut q = crate::interp::Frame::default();
    q.vars.insert(f.name.as_str().into(), v);
    it.frames.push(q);
    let depth = it.frames.len();
    let r = it.call("save", vec![name.into(), f.name.as_str().into()], 0);
    it.frames.truncate(depth - 1);
    r.map(|_| ())
}
/// Show what has been computed so far, while a simulation runs.
pub(super) fn refresh(it: &mut Interp, model: &str, o: &engine::Outcome) -> R<()> {
    let own = format!("{model}/");
    let wanted = std::mem::take(&mut *it.sim.control.wanted.lock().unwrap());
    let mut shown: Vec<String> = it.sim.scopes.iter().filter(|(p, n)| p.starts_with(&own) && it.gfx.figs.contains_key(n)).map(|x| x.0.clone()).chain(o.open.iter().filter(|p| !it.sim.scopes.contains_key(*p)).cloned()).collect();
    let more: Vec<String> = wanted.into_iter().filter(|p| !shown.contains(p)).collect();
    shown.extend(more);
    let t = Arc::new(o.t.clone());
    for p in shown {
        if let Some((_, q)) = o.scopes.iter().find(|s| s.0 == p) {
            it.sim.traces.insert(p.clone(), (t.clone(), q.clone()));
            open_scope(it, &p)?;
        }
    }
    it.sim.dirty = true;
    it.flush_figures();
    Ok(())
}
/// Show a scope's signals from the last run in a figure.
pub fn open_scope(it: &mut Interp, path: &str) -> R<()> {
    let path = &plain_name(path);
    let (m, at) = locate(it, path)?;
    let model = it.sim.models[&m].clone();
    let block = at.split_last().and_then(|(id, up)| model.system(up)?.blocks.get(id));
    let xy = block.is_some_and(|b| b.kind == "XYGraph");
    // Before the first run the window is empty; the run then fills it.
    let trace = it.sim.traces.get(path).cloned();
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
    let Some((t, tr)) = trace else {
        it.call("axes", vec![], 0)?;
        return Ok(());
    };
    let w: usize = tr.ports.iter().map(|p| p.0).sum();
    let view = match block {
        Some(b) if !xy => scope::view(it, &model, b, &t, &tr, w)?,
        _ => scope::View::default(),
    };
    // Only what the window shows, and one sample more on each side.
    let (from, to) = view.rows.unwrap_or((0, t.len()));
    let t = Arc::new(t[from..to].to_vec());
    let all = columns(&tr.data[from * w..to * w], w);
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
            if let Some((a, b)) = view.span {
                it.call("xlim", vec![Tensor::row(vec![a, b]).into()], 0)?;
            } else if rows > 1 && t[0] < t[rows - 1] {
                it.call("xlim", vec![Tensor::row(vec![t[0], t[rows - 1]]).into()], 0)?;
            }
            if i + 1 == tr.ports.len() {
                it.call("xlabel", vec!["Time (seconds)".into()], 0)?;
            }
            if let Some((c, level, when)) = view.mark.filter(|m| (a..a + k).contains(&m.0)) {
                let _ = c;
                it.call("yline", vec![level.into(), "--".into()], 0)?;
                if let Some(x) = when {
                    it.call("xline", vec![x.into(), "--".into()], 0)?;
                }
            }
            if i == 0 && !view.note.is_empty() {
                it.call("title", vec![view.note.as_str().into()], 0)?;
            }
            a += k;
        }
    }
    if old.is_some() && it.gfx.figs.contains_key(&before) {
        it.gfx.current = before;
    }
    Ok(())
}
/// A recorded signal with time as its last dimension, or its first for vectors.
fn stacked(ty: &Ty, d: &[f64], w: usize) -> Value {
    let n = if w == 0 { 0 } else { d.len() / w };
    let m = ty.numel();
    let part = |at: usize| -> Vec<f64> { if ty.dims.len() < 2 { (0..m).flat_map(|j| (0..n).map(move |i| d[i * w + at + j])).collect() } else { (0..n).flat_map(|i| d[i * w + at..i * w + at + m].to_vec()).collect() } };
    let mut dims = if ty.dims.len() < 2 { vec![n, m] } else { ty.dims.clone() };
    if ty.dims.len() >= 2 {
        dims.push(n);
    }
    let mut t = Tensor::with_class(dims, part(0), ty.class);
    if ty.complex {
        t.im = Some(part(m));
    }
    t.into()
}
/// Times and values of a signal; a bus gives one such structure for each element.
fn series(t: &[f64], ty: &Ty, d: &[f64]) -> Value {
    let w = ty.len();
    let Some(b) = &ty.bus else {
        return StructArr::from_pairs(vec![("Time", Tensor::col(t.to_vec()).into()), ("Data", stacked(ty, d, w))]).into();
    };
    let (mut s, mut at) = (StructArr::from_pairs(vec![]), 0);
    for (n, x) in b.iter() {
        let k = x.len();
        s.set(n, series(t, x, &d.chunks(w).flat_map(|r| r[at..at + k].to_vec()).collect::<Vec<_>>()));
        at += k;
    }
    s.into()
}
fn classed(cls: &'static str, v: Vec<(&str, Value)>) -> Value {
    let mut s = StructArr::from_pairs(v);
    s.cls = Some(cls);
    s.into()
}
const OUTPUT: &str = "Simulink.SimulationOutput";
const DATASET: &str = "Simulink.SimulationData.Dataset";
const INPUT: &str = "Simulink.SimulationInput";
fn dataset(name: &str, v: Vec<Value>) -> Value {
    classed(DATASET, vec![("Name", name.into()), ("Elements", Value::cell_row(v))])
}
fn element(name: &str, path: &str, port: usize, values: Value) -> Value {
    classed("Simulink.SimulationData.Signal", vec![("Name", name.into()), ("BlockPath", path.into()), ("PortType", "outport".into()), ("PortIndex", (port as f64).into()), ("Values", values)])
}
/// Several signals, one after another in each row, in the format a setting asks for.
fn formatted(r: &engine::Outcome, d: &[f64], all: usize, parts: &[(String, String, Ty)], format: &str, name: &str) -> Value {
    if format == "Array" {
        return columns(d, all).into();
    }
    let (mut at, mut o) = (0, vec![]);
    for (n, p, ty) in parts {
        let w = ty.len();
        let own: Vec<f64> = d.chunks(all.max(1)).flat_map(|r| r[at..at + w].to_vec()).collect();
        at += w;
        o.push(if format == "Dataset" {
            element(n, p, 1, series(&r.t, ty, &own))
        } else {
            let dims: Vec<f64> = ty.dims.iter().map(|d| *d as f64).collect();
            StructArr::from_pairs(vec![("values", stacked(ty, &own, w)), ("dimensions", Tensor::row(dims).into()), ("label", n.as_str().into()), ("blockName", p.as_str().into())]).into()
        });
    }
    if format == "Dataset" {
        return dataset(name, o);
    }
    let mut sig = StructArr { keys: ["values", "dimensions", "label", "blockName"].iter().map(|k| (*k).into()).collect(), elems: Arr { dims: vec![1, o.len()], data: vec![] }, cls: None };
    sig.elems.data = o.into_iter().filter_map(|v| if let Value::Struct(s) = v { s.elems.data.first().cloned() } else { None }).collect();
    StructArr::from_pairs(vec![("time", if format == "Structure" { Value::empty() } else { Tensor::col(r.t.clone()).into() }), ("signals", sig.into())]).into()
}
/// The result with tout, yout and stored signals.
pub(super) fn output(m: &Model, r: &engine::Outcome) -> Value {
    let mut s = StructArr::from_pairs(vec![("tout", Tensor::col(r.t.clone()).into())]);
    s.cls = Some(OUTPUT);
    let format = m.get("SaveFormat").unwrap_or("Dataset");
    if r.ny > 0 {
        s.set("yout", formatted(r, &r.y, r.ny, &r.outs, format, "yout"));
    }
    if m.get("SaveState") == Some("on") && r.nx > 0 {
        let v: Vec<(String, String, Ty)> = r.states.iter().map(|(p, n)| (String::new(), p.clone(), Ty::wide(*n))).collect();
        s.set("xout", formatted(r, &r.x, r.nx, &v, format, "xout"));
    }
    let log: Vec<Value> = r.stored.iter().filter(|v| v.to == To::Log).map(|v| element(&v.name, &v.path, v.format.parse().unwrap_or(1), series(&r.t, &v.ty, &v.data))).collect();
    if !log.is_empty() && m.get("SignalLogging") == Some("on") {
        let n = m.get("SignalLoggingName").unwrap_or("logsout");
        s.set(n, dataset(n, log));
    }
    for v in r.stored.iter().filter(|v| v.to == To::Variable) {
        let time: Value = Tensor::col(r.t.clone()).into();
        let x: Value = match v.format.as_str() {
            "Array" => stacked(&v.ty, &v.data, v.ty.len()),
            "Structure" | "Structure With Time" => {
                let dims: Vec<f64> = v.ty.dims.iter().map(|d| *d as f64).collect();
                let sig = StructArr::from_pairs(vec![("values", stacked(&v.ty, &v.data, v.ty.len())), ("dimensions", Tensor::row(dims).into())]);
                StructArr::from_pairs(vec![("time", if v.format == "Structure" { Value::empty() } else { time }), ("signals", sig.into())]).into()
            }
            "Simlog" => phys::build::simlog(&r.t, v),
            _ => series(&r.t, &v.ty, &v.data),
        };
        s.set(&v.name, x);
    }
    s.into()
}
/// Whether values of this class answer to a method, for the interpreter.
pub fn answers(cls: Option<&str>, m: &str) -> bool {
    match cls {
        Some(OUTPUT) => matches!(m, "get" | "who" | "find"),
        Some(DATASET) => matches!(m, "get" | "getElement" | "numElements" | "getElementNames" | "find"),
        Some(INPUT) => matches!(m, "setVariable" | "setModelParameter" | "setBlockParameter" | "setInitialState" | "setExternalInput"),
        _ => false,
    }
}
/// Element `k` of a data set, by number or name.
pub fn pick(s: &StructArr, k: &Value) -> R<Value> {
    let Some(Value::Cell(c)) = s.get("Elements") else { return err("The data set is damaged.") };
    if !k.is_text() {
        let i = k.scalar()?;
        return if i >= 1.0 && i.fract() == 0.0 && i <= c.data.len() as f64 { Ok(c.data[i as usize - 1].clone()) } else { err_id("SimulationData:Objects:InvalidIndex", format!("The data set has {} elements.", c.data.len())) };
    }
    let n = k.str()?;
    let hits: Vec<Value> = c.data.iter().filter(|e| matches!(e, Value::Struct(e) if e.get("Name").and_then(|v| v.str_opt()).as_deref() == Some(n.as_str()))).cloned().collect();
    Ok(match hits.len() {
        0 => Value::empty(),
        1 => hits.into_iter().next().unwrap(),
        // Several signals with the same name stay together.
        _ => dataset(&n, hits),
    })
}
/// `x.method(...)` for the classes above.
pub fn method(it: &mut Interp, m: &str, mut a: Vec<Value>) -> R<Vec<Value>> {
    let Some(Value::Struct(s)) = a.first().cloned() else { return err("This function needs a simulation object.") };
    if !answers(s.cls, m) {
        return err(format!("'{m}' does not work on a value of class {}.", s.cls.unwrap_or("struct")));
    }
    let arg = |k: usize| a.get(k).cloned().ok_or_else(|| MError::new("MATLAB:minrhs", "Not enough input arguments."));
    match (s.cls, m) {
        (Some(OUTPUT), "who") => one(Value::cellstr(&s.keys.iter().map(|k| k.to_string()).collect::<Vec<_>>(), true)),
        (Some(OUTPUT), _) => {
            let n = arg(1)?.str()?;
            one(s.get(&n).cloned().unwrap_or(Value::empty()))
        }
        (Some(DATASET), "numElements" | "getElementNames") => {
            let Some(Value::Cell(c)) = s.get("Elements") else { return err("The data set is damaged.") };
            if m == "numElements" {
                return one(c.data.len() as f64);
            }
            let n: Vec<String> = c.data.iter().map(|e| if let Value::Struct(e) = e { e.get("Name").and_then(|v| v.str_opt()).unwrap_or_default() } else { String::new() }).collect();
            one(Value::cellstr(&n, true))
        }
        (Some(DATASET), _) => one(pick(&s, &arg(1)?)?),
        _ => {
            let mut s = (*s).clone();
            let (list, keys): (&str, &[&str]) = match m {
                "setVariable" => ("Variables", &["Name", "Value"]),
                "setBlockParameter" => ("BlockParameters", &["BlockPath", "Name", "Value"]),
                "setInitialState" | "setExternalInput" => {
                    s.set(&m[3..], arg(1)?);
                    return one(Value::from(s));
                }
                _ => ("ModelParameters", &["Name", "Value"]),
            };
            let w = keys.len();
            if a.len() < 1 + w || (a.len() - 1) % w != 0 && m != "setVariable" {
                return err(format!("{m} needs {}.", keys.join(", ")));
            }
            let Some(Value::Struct(old)) = s.get(list) else { return err("The simulation input is damaged.") };
            let mut old = (**old).clone();
            for g in a.split_off(1).chunks_exact(w) {
                // A later setting replaces an earlier one for the same thing.
                old.elems.data.retain(|e| !e.iter().zip(g).take(w - 1).all(|(a, b)| a.str_opt() == b.str_opt()));
                old.elems.data.push(g.to_vec());
            }
            old.elems.dims = vec![1, old.elems.data.len()];
            s.set(list, old.into());
            let _ = it;
            one(Value::from(s))
        }
    }
}
/// Run from a button: results go to `out` in the base workspace.
pub fn start(it: &mut Interp, name: &str) -> R<()> {
    let Some(m) = it.sim.models.get(name).cloned() else { return no_model(name) };
    // The program runs on its own; its results come in while it does.
    if m.get("SimulationMode") == Some("external") {
        return super::external::start(it, &m);
    }
    let r = simulate(it, &m, None)?;
    let v = output(&m, &r);
    it.frames[0].set(&"out".into(), v);
    Ok(())
}
fn set_config(m: &mut Model, k: &str, v: &Value) -> R<()> {
    // These have only one meaning here: results come back, and nothing is compiled.
    const FIXED: [&str; 6] = ["ReturnWorkspaceOutputs", "SaveOutput", "SaveTime", "CaptureErrors", "FastRestart", "SrcWorkspace"];
    if FIXED.iter().any(|f| f.eq_ignore_ascii_case(k)) {
        return Ok(());
    }
    let s = text(v)?;
    let Some(c) = CONFIG.iter().find(|c| c.name.eq_ignore_ascii_case(k)) else {
        return err_id("Simulink:Commands:ParamUnknown", format!("The model does not have a parameter named '{k}'."));
    };
    let s = match (c.name, s.as_str()) {
        ("ZeroCrossControl", "UseLocalSettings" | "EnableAll") => "on".to_string(),
        ("ZeroCrossControl", "DisableAll") => "off".into(),
        ("Solver", "VariableStepAuto") => "ode45".into(),
        ("Solver", "FixedStepAuto") => "ode3".into(),
        ("SimulationMode", "rapid" | "Rapid") => "rapid-accelerator".into(),
        ("SimulationMode", v) => v.to_lowercase(),
        _ => s,
    };
    if c.name == "Solver" && !SOLVERS.contains(&s.as_str()) {
        return err_id("Simulink:Commands:SetParamInvArg", format!("Unknown solver '{s}'. Use one of: {}.", SOLVERS.join(", ")));
    }
    if !c.choices.is_empty() && !c.choices.contains(&s.as_str()) {
        return err_id("Simulink:Commands:SetParamInvArg", format!("Invalid setting '{s}' for parameter '{}'.", c.name));
    }
    m.set(k, &s);
    Ok(())
}
/// Run a model as a SimulationInput describes.
fn run_input(it: &mut Interp, s: &StructArr, e: &[Value]) -> R<Value> {
    let get = |k: &str| s.key(k).map(|i| e[i].clone());
    let rows = |k: &str| -> Vec<Vec<Value>> { if let Some(Value::Struct(x)) = get(k) { x.elems.data.clone() } else { vec![] } };
    let name = load(it, &get("ModelName").ok_or_else(|| MError::new("", "The simulation input has no model."))?.str()?)?;
    let kept = it.sim.models[&name].clone();
    let mut vars = vec![];
    let mut run = |it: &mut Interp| -> R<Value> {
        let mut m = kept.clone();
        for p in rows("ModelParameters") {
            set_config(&mut m, &p[0].str()?, &p[1])?;
        }
        for p in rows("BlockParameters") {
            let (_, at) = locate(it, &p[0].str()?)?;
            let Some((id, up)) = at.split_last() else { return err("A block parameter needs the path of a block.") };
            set_block(m.system_mut(up).unwrap().blocks.get_mut(id).unwrap(), &p[1].str()?, &p[2])?;
        }
        for p in rows("Variables") {
            let n: std::rc::Rc<str> = p[0].str()?.as_str().into();
            vars.push((n.clone(), it.frames[0].vars.insert(n, p[1].clone())));
        }
        let mut input = None;
        if let Some(v) = get("ExternalInput").filter(|v| v.numel() > 0) {
            input = engine::time_table(&v);
        }
        let r = simulate(it, &m, input)?;
        Ok(output(&m, &r))
    };
    let r = run(it);
    for (n, v) in vars.into_iter().rev() {
        match v {
            Some(v) => it.frames[0].vars.insert(n, v),
            None => it.frames[0].vars.remove(&n),
        };
    }
    r
}

// ---- handles ----

/// Handles are numbers that stand for blocks, ports and lines.
fn handle(it: &mut Interp, what: &str) -> f64 {
    let h = &mut it.sim.handles;
    let i = h.iter().position(|x| x == what).unwrap_or_else(|| {
        h.push(what.into());
        h.len() - 1
    });
    i as f64 + 1.0 + 1.0 / 8192.0
}
/// The path that text or a handle stands for; ports carry a mark, `o` or `i`, and their number.
fn target(it: &Interp, v: &Value) -> R<(String, Option<(char, usize)>)> {
    if v.is_text() {
        return Ok((v.str()?, None));
    }
    let h = v.scalar()?;
    let Some(s) = it.sim.handles.get((h.floor() - 1.0).max(-1.0) as usize).filter(|_| h >= 1.0) else { return err_id("Simulink:Commands:InvSimulinkObjHandle", "Invalid Simulink object handle.") };
    Ok(match s.split_once('\u{1}') {
        Some((p, q)) => (p.into(), Some((q.chars().next().unwrap_or('o'), q[1..].parse().unwrap_or(0)))),
        None => (s.clone(), None),
    })
}
/// Handles of all ports of a block, or of the lines at them.
fn port_handles(it: &mut Interp, path: &str, b: &Block, s: &System, id: u32, lines: bool) -> Value {
    let (i, o) = b.ports();
    let c = b.controls();
    let mark = |it: &mut Interp, port: String, there: bool| if there { handle(it, &format!("{path}\u{1}{port}")) } else { -1.0 };
    // The line at an input is known by the output it comes from.
    let feeds = |k: usize| s.lines.iter().find(|l| l.to == (id, k)).map(|l| l.from);
    let up = path.rfind('/').map_or("", |i| &path[..i]);
    let input = |it: &mut Interp, k: usize| match (lines, feeds(k)) {
        (true, Some(f)) => handle(it, &format!("{up}/{}\u{1}o{}", s.blocks[&f.0].name.replace('/', "//"), f.1)),
        (true, None) => -1.0,
        _ => handle(it, &format!("{path}\u{1}i{k}")),
    };
    let ins: Vec<f64> = (0..i).map(|k| input(it, k)).collect();
    let ctl: Vec<(&str, f64)> = c.iter().enumerate().map(|(k, n)| (*n, input(it, i + k))).collect();
    let outs: Vec<f64> = (0..o).map(|k| mark(it, format!("o{k}"), !lines || s.lines.iter().any(|l| l.from == (id, k)))).collect();
    let list = |v: Vec<f64>| if v.is_empty() { Value::empty() } else { Value::from(Tensor::row(v)) };
    let mut r = StructArr::from_pairs(vec![("Inport", list(ins)), ("Outport", list(outs))]);
    for n in ["Enable", "Trigger", "State", "LConn", "RConn", "Ifaction", "Reset"] {
        r.set(n, list(ctl.iter().filter(|x| x.0 == n).map(|x| x.1).collect()));
    }
    for (n, c, right, k) in [("LConn", 'l', false, b.conns().0), ("RConn", 'r', true, b.conns().1)] {
        let v = (0..k).map(|k| if lines { wire_name(s, up, (id, right, k)).map_or(-1.0, |n| handle(it, &n)) } else { mark(it, format!("{c}{k}"), true) }).collect();
        r.set(n, list(v));
    }
    r.into()
}
/// Settings of a port or line: its name and whether it is logged.
fn set_port(it: &mut Interp, path: &str, port: (char, usize), k: &str, v: &Value) -> R<()> {
    if "lr".contains(port.0) {
        return err("Physical ports and lines have no settings.");
    }
    let (_, at) = locate(it, path)?;
    let id = *at.last().ok_or_else(|| MError::new("", "A model has no ports."))?;
    let (up, _) = split_parent(path)?;
    let s = system(it, &up)?;
    let key = if port.0 == 'o' { (id, port.1) } else { s.lines.iter().find(|l| l.to == (id, port.1)).map(|l| l.from).ok_or_else(|| MError::new("", "The port is not connected."))? };
    let g = s.signals.entry(key).or_default();
    match k.to_lowercase().as_str() {
        "datalogging" => g.log = text(v)? == "on",
        "name" | "dataloggingname" | "signalnamefromlabel" => g.name = v.str()?,
        "dataloggingnamemode" => {}
        _ => return err_id("Simulink:Commands:ParamUnknown", format!("A port does not have a parameter named '{k}'.")),
    }
    s.clean();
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
    codegen::register(t);
    workspace::register(t);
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
        let mut m = Model::new(&name);
        m.library = a.get(1).is_some_and(|v| v.str_opt().is_some_and(|k| k.eq_ignore_ascii_case("library")));
        it.sim.models.insert(name.clone(), m);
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
        load(it, if is_file(&p) { &p } else { p.split('/').next().unwrap_or("") }).map(|_| vec![])
    });
    t.insert("open_system", |it, a, _| {
        let Some(p) = a.first().map(|v| v.str()).transpose()? else { return err_id("MATLAB:minrhs", "Not enough input arguments.") };
        if is_file(&p) || !p.contains('/') {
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
            None if m.dirty && !m.library => return err_id("Simulink:Commands:CloseSysDirty", format!("Model '{name}' has unsaved changes. Use close_system('{name}', 0) to discard them, or 1 to save them.")),
            _ => {}
        }
        if let Some(m) = it.sim.models.get(&name).cloned() {
            callback(it, &m, "CloseFcn")?;
        }
        it.sim.models.remove(&name);
        it.sim.loose.retain(|l| parts(&l.block)[0] != name);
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
                let m = &it.sim.models[&m];
                let mut b = m.system(up).unwrap().blocks[id].clone();
                b.sid = None;
                if m.library {
                    b.link = Some(src.clone());
                }
                b
            }
            _ => match from_library(&src) {
                Some(b) => b,
                None => return err_id("Simulink:Commands:AddBlockInvSrcBlock", super::phys::missing(&src).unwrap_or_else(|| format!("There is no block named '{src}' in the library."))),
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
        if ["Inport", "Outport", "PMIOPort"].contains(&b.kind.as_str()) && !a[2..].iter().step_by(2).any(|v| v.str_opt().is_some_and(|k| k.eq_ignore_ascii_case("Port"))) {
            let used = s.count(&b.kind);
            b.set("Port", &(used + 1).to_string());
        }
        let id = s.add(b);
        let name = s.blocks[&id].name.clone();
        ports_of(it, &format!("{up}/{}", name.replace('/', "//")))?;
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
        if a.len() == 1 && !a[0].is_text() {
            for h in a[0].tensor()?.re.clone() {
                let (p, Some((side, k))) = target(it, &h.into())? else { return err("The handle must belong to a line.") };
                let (_, at) = locate(it, &p)?;
                let id = *at.last().unwrap_or(&0);
                let s = system(it, &split_parent(&p)?.0)?;
                if "lr".contains(side) {
                    let all = s.joined((id, side == 'r', k));
                    s.wires.retain(|w| !all.contains(&w.a));
                } else {
                    s.lines.retain(|l| if side == 'o' { l.from != (id, k) } else { l.to != (id, k) });
                }
                s.clean();
            }
            return Ok(vec![]);
        }
        if a.len() < 3 {
            return err_id("MATLAB:minrhs", "Not enough input arguments.");
        }
        line(it, a, false)
    });
    def!(t, "set_param", 1, 99, |it, a, n| {
        let (p, port) = target(it, &a[0])?;
        if a.len() % 2 == 0 {
            return err("Parameters must be given as name and value pairs.");
        }
        if let Some(port) = port {
            for q in a[1..].chunks(2) {
                set_port(it, &p, port, &q[0].str()?, &q[1])?;
            }
            return Ok(vec![]);
        }
        let (m, at) = locate(it, &p)?;
        let mut run = false;
        for q in a[1..].chunks(2) {
            let k = q[0].str()?;
            let Some((id, up)) = at.split_last() else {
                if k.eq_ignore_ascii_case("SimulationCommand") {
                    let c = it.sim.control.clone();
                    match q[1].str()?.as_str() {
                        "connect" => {
                            let x = it.sim.models[&m].clone();
                            super::external::connect(it, &x)?;
                        }
                        "disconnect" => super::external::disconnect(it, &m)?,
                        "stop" if super::external::connected(&m) => super::external::stop(it, &m)?,
                        "pause" | "continue" | "step" if super::external::connected(&m) => return err_id("Simulink:ExtMode:Command", "A program in external mode cannot be paused; stop it instead."),
                        "start" => run = true,
                        "stop" => c.stop.store(true, Ordering::Relaxed),
                        "pause" => c.pause.store(true, Ordering::Relaxed),
                        "continue" => c.pause.store(false, Ordering::Relaxed),
                        "step" => {
                            c.steps.fetch_add(1, Ordering::Relaxed);
                        }
                        // Building the model shows its errors without running it.
                        "update" => {
                            let mut m = it.sim.models[&m].clone();
                            settle(it, &mut m);
                            engine::Sim::new(it, &m)?;
                        }
                        c => return err_id("Simulink:Commands:SetParamInvArg", format!("Unknown simulation command '{c}'.")),
                    }
                    continue;
                }
                set_config(it.sim.models.get_mut(&m).unwrap(), &k, &q[1])?;
                it.sim.dirty = true;
                continue;
            };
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
        if !at.is_empty() && a[1..].iter().step_by(2).any(|k| k.str_opt().is_some_and(|k| ["functionname", "parameters", "modelname", "system"].contains(&k.to_lowercase().as_str()))) {
            ports_of(it, &p)?;
        }
        super::external::poll(it)?;
        if run {
            start(it, &m)?;
        }
        Ok(vec![])
    });
    def!(t, "get_param", 2, 2, |it, a, n| {
        let (p, port) = target(it, &a[0])?;
        let k = a[1].str()?;
        let (m, at) = locate(it, &p)?;
        let unknown = |what: &str| err_id("Simulink:Commands:ParamUnknown", format!("{what} does not have a parameter named '{k}'."));
        let low = k.to_lowercase();
        if low == "handle" {
            return one(if port.is_some() { a[0].clone() } else { handle(it, &p).into() });
        }
        // Where a line begins and ends.
        if let (Some((side, i)), Some((id, up))) = (port, at.split_last()) {
            if ["srcblockhandle", "srcporthandle", "dstblockhandle", "dstporthandle"].contains(&low.as_str()) {
                let s = it.sim.models[&m].system(up).unwrap();
                let from = if side == 'o' { Some((*id, i)) } else { s.lines.iter().find(|l| l.to == (*id, i)).map(|l| l.from) };
                let ends: Vec<(u32, String)> = if low.starts_with("src") { from.iter().map(|f| (f.0, format!("o{}", f.1))).collect() } else { s.lines.iter().filter(|l| Some(l.from) == from).map(|l| (l.to.0, format!("i{}", l.to.1))).collect() };
                let up = split_parent(&p)?.0;
                let names: Vec<String> = ends.iter().map(|(b, q)| format!("{up}/{}{}", s.blocks[b].name.replace('/', "//"), if low.ends_with("porthandle") { format!("\u{1}{q}") } else { String::new() })).collect();
                return one(Tensor::col(names.iter().map(|n| handle(it, n)).collect()));
            }
        }
        if at.is_empty() && low == "simulationstatus" {
            let c = it.sim.control.clone();
            return one(match super::external::status(it, &m)? {
                Some(s) => s,
                None if !c.running.load(Ordering::Relaxed) => "stopped",
                None if c.pause.load(Ordering::Relaxed) => "paused",
                None => "running",
            });
        }
        let model = &it.sim.models[&m];
        let Some((id, up)) = at.split_last() else {
            return match low.as_str() {
                "name" => one(&*m),
                "modelworkspace" => Ok(it.call("Simulink.ModelWorkspace", vec![m.as_str().into()], 1)?),
                "type" => one("block_diagram"),
                "blockdiagramtype" => one(if model.library { "library" } else { "model" }),
                "blocks" => one(Value::cellstr(&model.root.blocks.values().map(|b| b.name.clone()).collect::<Vec<_>>(), true)),
                "dirty" => one(if model.dirty { "on" } else { "off" }),
                "filename" => one(&*model.path.as_ref().map_or(String::new(), |p| p.display().to_string())),
                "simulationstatus" => one(match (it.sim.control.running.load(Ordering::Relaxed), it.sim.control.pause.load(Ordering::Relaxed)) {
                    (false, _) => "stopped",
                    (_, true) => "paused",
                    _ => "running",
                }),
                "simulationtime" => one(f64::from_bits(it.sim.control.time.load(Ordering::Relaxed))),
                "objectparameters" => one(Value::cellstr(&CONFIG.iter().map(|p| p.name).collect::<Vec<_>>(), true)),
                _ => match model.get(&k) {
                    Some(v) => one(v),
                    None => unknown("The model"),
                },
            };
        };
        let s = model.system(up).unwrap();
        let b = &s.blocks[id];
        if let Some((side, i)) = port {
            let from = if side == 'o' { Some((*id, i)) } else { s.lines.iter().find(|l| l.to == (*id, i)).map(|l| l.from) };
            let g = from.and_then(|f| s.signals.get(&f)).cloned().unwrap_or_default();
            return match low.as_str() {
                "name" | "dataloggingname" | "signalnamefromlabel" => one(&*g.name),
                "datalogging" => one(if g.log { "on" } else { "off" }),
                "porttype" => one(if side == 'o' { "outport" } else { "inport" }),
                "portnumber" => one(i as f64 + 1.0),
                "parent" => one(&*p),
                "type" => one("port"),
                "connected" | "line" => one(from.is_some_and(|f| s.lines.iter().any(|l| l.from == f))),
                _ => unknown("A port"),
            };
        }
        if let Some(x) = &b.mask {
            if let Some(v) = x.list(&k) {
                return one(Value::cellstr(&v, true));
            }
            if low == "maskwsvariables" {
                let v = x.clone().workspace(it, &vec![], &p)?;
                let mut s = StructArr { keys: vec!["Name".into(), "Value".into()], elems: Arr { dims: vec![1, v.len()], data: vec![] }, cls: None };
                s.elems.data = v.into_iter().map(|(n, v)| vec![(&*n).into(), v]).collect();
                return one(Value::from(s));
            }
            if let Some(v) = x.get(&k) {
                return one(&*v);
            }
        }
        match low.as_str() {
            "name" => one(&*b.name),
            "type" => one("block"),
            "blocktype" => one(if b.kind == "MATLABFunction" || b.kind == "Chart" { "SubSystem" } else { &b.kind }),
            "sfblocktype" => one(match b.kind.as_str() { "MATLABFunction" => "MATLAB Function", "Chart" => chart::form(b.get("Chart")).block(), _ => "NONE" }),
            "mask" => one("off"),
            "linkstatus" => one(if b.link.is_none() { "none" } else if b.sub.is_none() && spec(&b.kind).is_none() { "unresolved" } else { "resolved" }),
            "referenceblock" => one(b.link.as_deref().unwrap_or("")),
            "parent" => one(&*split_parent(&p)?.0),
            "position" => one(Tensor::row(b.pos.to_vec())),
            "blockmirror" => one(if b.flip { "on" } else { "off" }),
            "blockrotation" => one(b.rot as f64 * 90.0),
            "orientation" => one(match (b.rot, b.flip) { (1, _) => "down", (3, _) => "up", (2, false) | (0, true) => "left", _ => "right" }),
            "blocks" if b.sub.is_some() => one(Value::cellstr(&b.sub.as_ref().unwrap().blocks.values().map(|b| b.name.clone()).collect::<Vec<_>>(), true)),
            "ports" => {
                let (i, o) = b.ports();
                let c = b.controls();
                let has = |n: &str| c.contains(&n) as u8 as f64;
                let mut v = vec![i as f64, o as f64, has("Enable"), has("Trigger"), 0.0, b.conns().0 as f64, b.conns().1 as f64, has("Ifaction"), has("Reset")];
                while v.len() > 2 && v[v.len() - 1] == 0.0 {
                    v.pop();
                }
                one(Tensor::row(v))
            }
            "porthandles" | "linehandles" => {
                let (s, b) = (s.clone(), b.clone());
                one(port_handles(it, &p, &b, &s, *id, low == "linehandles"))
            }
            "dialogparameters" => one(Value::cellstr(&spec(&b.kind).map_or(vec![], |s| s.params.iter().map(|p| p.name).collect::<Vec<_>>()), true)),
            _ => {
                let known = b.params.iter().any(|p| p.0.eq_ignore_ascii_case(&k)) || param(&b.kind, &k).is_some();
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
            if ["LookUnderMasks", "FollowLinks", "FindAll", "CaseSensitive", "RegExp"].iter().any(|x| x.eq_ignore_ascii_case(&k)) {
                continue;
            }
            if k.eq_ignore_ascii_case("SearchDepth") {
                depth = p.get(1).ok_or_else(|| MError::new("MATLAB:minrhs", "Not enough input arguments."))?.scalar()?;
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
                "masktype" => b.mask.as_ref().map_or("", |m| m.kind.as_str()) == v,
                "type" => v == "block",
                "name" => b.name == *v,
                _ => b.get(k) == v,
            }) {
                hits.push(p);
            }
        }
        one(Value::cellstr(&hits, true))
    });
    def!(t, "sim", 1, 99, |it, a, n| {
        if let Some(Value::Struct(s)) = a.first().filter(|v| matches!(v, Value::Struct(s) if s.cls == Some(INPUT))) {
            let r = s.elems.data.iter().map(|e| run_input(it, s, e)).collect::<R<Vec<_>>>()?;
            return if r.len() == 1 { Ok(r) } else { it.call("horzcat", r, 1) };
        }
        let name = load(it, &a[0].str()?)?;
        let mut m = it.sim.models[&name].clone();
        let mut input = None;
        let mut here = false;
        let mut i = 1;
        if let Some(Value::Struct(s)) = a.get(1) {
            for (k, v) in s.keys.iter().zip(s.elems.data.first().into_iter().flatten()) {
                set_config(&mut m, k, v)?;
            }
            i = 2;
        } else if a.get(1).is_some_and(|v| !v.is_text()) {
            // The older form: time span, options, inputs.
            match num(&a[1])?.re[..] {
                [] => {}
                [tf] => set_config(&mut m, "StopTime", &tf.into())?,
                ref v => {
                    set_config(&mut m, "StartTime", &v[0].into())?;
                    set_config(&mut m, "StopTime", &v[v.len() - 1].into())?;
                }
            }
            if let Some(Value::Struct(o)) = a.get(2) {
                // Options made by simset.
                for (k, v) in o.keys.iter().zip(o.elems.data.first().into_iter().flatten()).filter(|x| x.1.numel() > 0) {
                    set_config(&mut m, k, v)?;
                }
            }
            if let Some(u) = a.get(3).filter(|u| u.numel() > 0) {
                input = engine::time_table(u);
                if input.is_none() {
                    return err("The input must be [time, values] with increasing times.");
                }
            }
            i = a.len();
        }
        for p in a[i..].chunks(2) {
            let [k, v] = p else { return err("Parameters must be given as name and value pairs.") };
            let k = k.str()?;
            here |= k.eq_ignore_ascii_case("SrcWorkspace") && v.str()?.eq_ignore_ascii_case("current");
            set_config(&mut m, &k, v)?;
        }
        // Blocks look for variables in the base workspace; lend them the caller's.
        let own = if here && it.frames.len() > 1 {
            let mut f = it.frames[0].vars.clone();
            f.extend(it.frame().vars.iter().filter(|x| !x.0.starts_with('#')).map(|(k, v)| (k.clone(), v.clone())));
            Some(std::mem::replace(&mut it.frames[0].vars, f))
        } else {
            None
        };
        let r = simulate(it, &m, input);
        if let Some(v) = own {
            it.frames[0].vars = v;
        }
        let r = r?;
        if n >= 2 {
            return Ok(vec![Tensor::col(r.t.clone()).into(), columns(&r.x, r.nx).into(), columns(&r.y, r.ny).into()]);
        }
        one(output(&m, &r))
    });
    def!(t, "simset", 0, 99, |it, a, n| {
        let mut s = StructArr::from_pairs(vec![]);
        let mut i = 0;
        if let Some(Value::Struct(o)) = a.first() {
            s = (**o).clone();
            i = 1;
        }
        for p in a[i..].chunks(2) {
            let [k, v] = p else { return err("Parameters must be given as name and value pairs.") };
            s.set(&k.str()?, v.clone());
        }
        one(Value::from(s))
    });
    def!(t, "Simulink.SimulationInput", 0, 1, |it, a, n| {
        let list = |k: &[&str]| -> Value { StructArr { keys: k.iter().map(|k| (*k).into()).collect(), elems: Arr::new(vec![1, 0], vec![]), cls: None }.into() };
        let name = a.first().map_or(Ok(String::new()), |v| v.str())?;
        one(classed(INPUT, vec![("ModelName", name.as_str().into()), ("InitialState", Value::empty()), ("ExternalInput", Value::empty()), ("ModelParameters", list(&["Name", "Value"])), ("BlockParameters", list(&["BlockPath", "Name", "Value"])), ("Variables", list(&["Name", "Value"]))]))
    });
    def!(t, "setVariable", 3, 5, |it, a, n| method(it, "setVariable", a));
    def!(t, "setModelParameter", 3, 99, |it, a, n| method(it, "setModelParameter", a));
    def!(t, "setBlockParameter", 4, 99, |it, a, n| method(it, "setBlockParameter", a));
    def!(t, "numElements", 1, 1, |it, a, n| method(it, "numElements", a));
    def!(t, "getElement", 2, 2, |it, a, n| method(it, "getElement", a));
    def!(t, "getElementNames", 1, 1, |it, a, n| method(it, "getElementNames", a));
    def!(t, "linmod" | "linmod2", 1, 9, |it, a, n| {
        let name = load(it, &a[0].str()?)?;
        let mut m = it.sim.models[&name].clone();
        settle(it, &mut m);
        let mut s = engine::Sim::new(it, &m)?;
        let v = |k: usize| -> R<Option<Vec<f64>>> { a.get(k).map(|v| num(v).map(|t| t.re.clone())).transpose() };
        let r = s.linearize(it, v(1)?, v(2)?)?;
        if n <= 1 {
            let [p, q, r, s] = r;
            return one(StructArr::from_pairs(vec![("a", p.into()), ("b", q.into()), ("c", r.into()), ("d", s.into())]));
        }
        Ok(r.into_iter().map(Value::from).collect())
    });
    def!(t, "linearize", 1, 3, |it, a, n| {
        let r = it.call("linmod", a, 4)?;
        it.call("ss", r, 1)
    });
    def!(t, "trim", 1, 7, |it, a, n| {
        let name = load(it, &a[0].str()?)?;
        let mut m = it.sim.models[&name].clone();
        settle(it, &mut m);
        let mut s = engine::Sim::new(it, &m)?;
        let v = |k: usize| -> R<Vec<f64>> { a.get(k).map_or(Ok(vec![]), |v| num(v).map(|t| t.re.clone())) };
        let r = s.trim(it, [v(1)?, v(2)?, v(3)?], [v(4)?, v(5)?, v(6)?])?;
        Ok(r.into_iter().map(|v| if v.is_empty() { Value::empty() } else { Tensor::col(v).into() }).collect())
    });
    def!(t, "chart_", 1, 99, |it, a, n| super::chart_run::builtin(it, a, n));
    // A new model with one empty chart: sfnew, sfnew('-MATLAB', 'name'), sfnew('-C', 'name').
    def!(t, "sfnew", 0, 2, |it, a, n| {
        let (mut name, mut text) = (String::new(), "");
        for v in a {
            match v.str()?.as_str() {
                "-MATLAB" => text = "",
                "-C" => text = "option C\n",
                "-STT" => text = super::chart_table::STATES,
                "-TT" => text = super::chart_table::TRUTH,
                o if o.starts_with('-') => return err(format!("Unknown option '{o}'. Use -MATLAB, -C, -STT or -TT.")),
                n => name = n.into(),
            }
        }
        if name.is_empty() {
            name = (0..).map(|k| if k == 0 { "untitled".to_string() } else { format!("untitled{k}") }).find(|n| !it.sim.models.contains_key(n)).unwrap();
        }
        it.call("new_system", vec![name.as_str().into()], 0)?;
        it.call("add_block", vec!["built-in/Chart".into(), format!("{name}/{}", chart::form(text).block()).as_str().into(), "Chart".into(), text.into()], 0)?;
        it.call("open_system", vec![name.as_str().into()], 0)?;
        Ok(vec![])
    });
    // The charts of the open models, or of one: sfobject_('charts', model); all else is about one of them.
    def!(t, "sfobject_", 1, 99, |it, a, n| {
        if a[0].str()? == "models" {
            let mut v: Vec<&str> = it.sim.models.keys().map(|m| m.as_str()).collect();
            v.sort();
            return one(Value::from(Arr::col(v.into_iter().map(Value::from).collect::<Vec<_>>())));
        }
        if a[0].str()? == "charts" {
            fn below(s: &System, path: &str, o: &mut Vec<Value>) {
                for b in s.blocks.values() {
                    let p = format!("{path}/{}", b.name.replace('/', "//"));
                    if b.kind == "Chart" {
                        o.push(p.as_str().into());
                    }
                    if let Some(s) = &b.sub {
                        below(s, &p, o);
                    }
                }
            }
            let (mut o, only) = (vec![], a.get(1).map(|v| v.str()).transpose()?);
            let mut names: Vec<&String> = it.sim.models.keys().filter(|m| only.as_ref().is_none_or(|o| o == *m)).collect();
            names.sort();
            names.into_iter().for_each(|m| below(&it.sim.models[m].root, m, &mut o));
            return one(Value::from(Arr::col(o)));
        }
        let path = a.get(1).map_or(Ok(String::new()), |v| v.str())?;
        let (m, at) = locate(it, &path)?;
        let b = at.split_last().and_then(|(id, up)| it.sim.models[&m].system(up)?.blocks.get(id)).filter(|b| b.kind == "Chart");
        let Some(b) = b else { return err(format!("'{path}' is not a Chart block.")) };
        let mut c = chart::Chart::parse(b.get("Chart"))?;
        c.layout();
        let (r, new) = super::chart_object::call(it, &path, &mut c, &a)?;
        if new {
            // Numbers alone are no change that needs to be saved.
            let quiet = !["set", "new", "delete"].contains(&a[0].str()?.as_str());
            let was = (it.sim.models[&m].dirty, it.sim.dirty);
            edit_chart(it, &path, |x| {
                *x = c;
                Ok(())
            })?;
            if quiet {
                (it.sim.models.get_mut(&m).unwrap().dirty, it.sim.dirty) = was;
            }
        }
        Ok(r)
    });
    def!(t, "add_state", 2, 99, |it, a, n| {
        let mut st = chart::State { name: a[1].str()?, ..Default::default() };
        let mut set = |st: &mut chart::State, k: &str, v: &Value| -> R<()> {
            match k.to_lowercase().as_str() {
                "entry" => st.entry = v.str()?,
                "during" => st.during = v.str()?,
                "exit" => st.exit = v.str()?,
                "position" => st.pos = Some(boxed(v)?),
                "junction" => st.kind = if v.is_true()? { chart::Kind::Junction } else { chart::Kind::State },
                "bind" => st.bind = v.str()?,
                // Actions as in a label: `on after(2, sec): y = 1;`.
                "actions" => st.read_actions(&v.str()?),
                "decomposition" => st.parallel = matches!(v.str()?.as_str(), "PARALLEL_AND" | "parallel"),
                "type" => st.kind = match v.str()?.to_lowercase().as_str() {
                    "state" => chart::Kind::State,
                    "junction" | "connective" => chart::Kind::Junction,
                    "history" => chart::Kind::History,
                    "box" => chart::Kind::Box,
                    t => return err(format!("Unknown type '{t}'. Use state, junction, history or box.")),
                },
                "atomic" => st.atom = v.is_true().unwrap_or(false) || v.str().is_ok_and(|s| s == "on"),
                // Name inside and what it is outside, one pair in each row.
                "map" => {
                    let Value::Cell(c) = v else { return err("The map of an atomic subchart is a cell array with two columns.") };
                    let w = v.str_list()?;
                    if c.dims.get(1) != Some(&2) {
                        return err("The map of an atomic subchart is a cell array with two columns.");
                    }
                    let n = w.len() / 2;
                    st.map = (0..n).map(|k| (w[k].clone(), w[n + k].clone())).collect();
                }
                k => return err(format!("A state does not have a setting named '{k}'.")),
            }
            Ok(())
        };
        for p in a[2..].chunks(2) {
            let [k, v] = p else { return err("Settings must be given as name and value pairs.") };
            set(&mut st, &k.str()?, v)?;
        }
        edit_chart(it, &a[0].str()?, |c| {
            // `Parent.Child` puts a state inside another.
            if let Some((up, own)) = st.name.clone().rsplit_once('.') {
                st.parent = Some(c.find(up, None).ok_or_else(|| MError::new("Stateflow:state", format!("The chart has no state named '{up}'.")))?);
                st.name = own.into();
            }
            if c.states.iter().any(|x| x.parent == st.parent && x.name == st.name) {
                return err(format!("The chart already has a state named '{}'.", st.name));
            }
            c.states.push(st);
            Ok(())
        })
    });
    def!(t, "add_transition", 3, 4, |it, a, n| {
        let (from, to, label) = (a[1].str()?, a[2].str()?, a.get(3).map_or(Ok(String::new()), |v| v.str())?);
        edit_chart(it, &a[0].str()?, |c| {
            let find = |n: &str| c.find(n, None).ok_or_else(|| MError::new("Stateflow:state", format!("The chart has no state named '{n}'.")));
            let to = find(&to)?;
            // Without a source it is a default transition of the state around the target.
            let from = if from.is_empty() { None } else { Some(find(&from)?) };
            let parent = if from.is_none() { c.states[to].parent } else { None };
            c.trans.push(chart::Trans { from, to, parent, label, ..Default::default() });
            Ok(())
        })
    });
    def!(t, "Simulink.defineIntEnumType", 3, 99, |it, a, n| {
        super::chart_type::int_enum(it, &a)?;
        Ok(vec![])
    });
    def!(t, "add_chart_data", 3, 4, |it, a, n| {
        let (name, scope) = (a[1].str()?, a[2].str()?);
        let init = a.get(3).map_or(Ok(String::new()), text)?;
        let scope = match scope.to_lowercase().as_str() {
            "input" => chart::Scope::Input,
            "output" => chart::Scope::Output,
            "local" => chart::Scope::Local,
            "event" => chart::Scope::EventIn,
            "call" => chart::Scope::EventOut,
            "local event" => chart::Scope::EventLocal,
            "constant" => chart::Scope::Constant,
            "parameter" => chart::Scope::Parameter,
            "temporary" => chart::Scope::Temp,
            "data store memory" => chart::Scope::Store,
            s => return err(format!("Unknown scope '{s}'. Use Input, Output, Local, Constant, Parameter, Temporary, Data Store Memory, Event, Local event or Call.")),
        };
        edit_chart(it, &a[0].str()?, |c| {
            if c.data.iter().any(|d| d.name == name) {
                return err(format!("The chart already has '{name}'."));
            }
            let init = match scope {
                chart::Scope::EventLocal => "local",
                chart::Scope::EventOut if init.is_empty() => "output",
                _ => &init,
            };
            c.data.push(chart::Data::new(&name, scope, init));
            Ok(())
        })
    });
    // add_chart_function(block, 'y = f(x)', code): MATLAB text, or the lines of a truth table with 'table' behind.
    def!(t, "add_chart_function", 3, 4, |it, a, n| {
        let (head, mut code) = (a[1].str()?, a[2].str()?);
        let Some((name, ..)) = chart::head(&head) else { return err(format!("'{head}' is not the head of a function, such as 'y = f(x)'.")) };
        let kind = match a.get(3).map_or(Ok("matlab".into()), |v| v.str())?.as_str() {
            "matlab" => chart::Kind::Matlab,
            "table" => chart::Kind::Table,
            "simulink" => {
                code.clear();
                chart::Kind::Diagram
            }
            k => return err(format!("Unknown type '{k}'. Use matlab, table or simulink.")),
        };
        if kind != chart::Kind::Diagram && !code.ends_with('\n') {
            code.push('\n');
        }
        edit_chart(it, &a[0].str()?, |c| {
            if c.states.iter().any(|x| x.parent.is_none() && x.name == name) {
                return err(format!("The chart already has '{name}'."));
            }
            c.states.push(chart::State { name, kind, head, code, ..Default::default() });
            c.complete(c.states.len() - 1);
            Ok(())
        })
    });
    def!(t, "add_note", 2, 3, |it, a, n| {
        let text = a[1].str()?;
        let (w, h) = store::extent(&text);
        // Two numbers place the corner; four give a box.
        let p = match a.get(2) {
            Some(Value::Num(t)) if t.re.len() == 2 => Some([t.re[0], t.re[1], t.re[0] + w, t.re[1] + h]),
            p => p.map(boxed).transpose()?,
        };
        let s = system(it, &a[0].str()?)?;
        let y = s.blocks.values().map(|b| b.pos[3]).chain(s.notes.iter().map(|n| n.pos[3])).fold(20.0, f64::max) + 20.0;
        s.notes.push(Note { area: false, pos: p.unwrap_or([60.0, y, 60.0 + w, y + h]), text });
        Ok(vec![])
    });
}
pub const SOLVERS: [&str; 16] = ["ode45", "ode23", "ode113", "ode15s", "ode23s", "ode23t", "ode23tb", "VariableStepDiscrete", "ode1", "ode2", "ode3", "ode4", "ode5", "ode8", "ode14x", "FixedStepDiscrete"];

/// Change the chart of a Chart block; the result must still make sense.
fn edit_chart(it: &mut Interp, path: &str, f: impl FnOnce(&mut chart::Chart) -> R<()>) -> R<Vec<Value>> {
    let (m, at) = locate(it, path)?;
    let Some((id, up)) = at.split_last() else { return err(format!("'{path}' is not a Chart block.")) };
    let s = it.sim.models.get_mut(&m).unwrap().system_mut(up).unwrap();
    let b = s.blocks.get_mut(id).unwrap();
    if b.kind != "Chart" {
        return err(format!("'{path}' is not a Chart block."));
    }
    let mut c = chart::Chart::parse(b.get("Chart"))?;
    f(&mut c)?;
    let t = c.to_text();
    chart::Chart::parse(&t)?;
    b.set("Chart", &t);
    s.tidy();
    it.sim.models.get_mut(&m).unwrap().dirty = true;
    it.sim.dirty = true;
    Ok(vec![])
}
/// Learn the ports of a block whose settings name a function or a model.
fn ports_of(it: &mut Interp, path: &str) -> R<()> {
    let (m, at) = locate(it, path)?;
    let Some((id, up)) = at.split_last() else { return Ok(()) };
    let b = it.sim.models[&m].system(up).unwrap().blocks[id].clone();
    let given = match b.kind.as_str() {
        "S-Function" | "M-S-Function" => sfun::ports(it, &b, path),
        "MATLABSystem" => it.class(b.get("System")).ok().flatten().and_then(|c| {
            let f = c.methods.get("stepImpl")?.func.def.clone();
            Some((f.params.len().saturating_sub(1), f.outs.len()))
        }),
        "ModelReference" => other_model(it, b.get("ModelName").trim_end_matches(".slx").trim_end_matches(".mdl"), it.sim.models[&m].path.clone().as_ref()).map(|m| (m.root.count("Inport"), m.root.count("Outport"))),
        _ => return Ok(()),
    };
    if given.is_some() {
        let s = it.sim.models.get_mut(&m).unwrap().system_mut(up).unwrap();
        s.blocks.get_mut(id).unwrap().given = given;
        s.tidy();
        it.sim.dirty = true;
    }
    Ok(())
}

/// Connect or part two physical ports, given as `block/LConn1`.
fn wire(s: &mut System, sys: &str, f: &str, t: &str, add: bool) -> R<()> {
    let pin = |p: &str| -> R<Pin> {
        let (b, k) = p.rsplit_once('/').unwrap_or((p, ""));
        let id = s.find(&b.replace("//", "/")).ok_or_else(|| MError::new("Simulink:Commands:InvSimulinkObjectName", format!("Invalid block name '{b}' in '{sys}'.")))?;
        let Some((right, n)) = phys::wire::port_name(k) else {
            return err_id("Simulink:Commands:AddLineInvPort", format!("'{p}' is not a physical port. A physical port, such as 'Resistor/LConn1', can only be connected to another one."));
        };
        Ok((id, right, n))
    };
    let w = Wire { a: pin(f)?, b: pin(t)? };
    if add {
        return s.join(w).map_err(|e| MError::new("Simulink:Commands:AddLineInvPort", e.msg));
    }
    let n = s.wires.len();
    s.wires.retain(|x| !(x.has(w.a) && x.has(w.b)));
    if n == s.wires.len() { err(format!("There is no line from '{f}' to '{t}'.")) } else { Ok(()) }
}
/// What the handle of a physical line stands for: the first of the ports it joins.
fn wire_name(s: &System, sys: &str, p: Pin) -> Option<String> {
    let all = s.joined(p);
    let q = all.first().filter(|_| all.len() > 1)?;
    Some(format!("{sys}/{}\u{1}{}{}", s.blocks[&q.0].name.replace('/', "//"), if q.1 { 'r' } else { 'l' }, q.2))
}
fn line(it: &mut Interp, mut a: Vec<Value>, add: bool) -> R<Vec<Value>> {
    let sys = a[0].str()?;
    // Port handles stand for `block/number`.
    for v in a.iter_mut().skip(1).take(2).filter(|v| matches!(v, Value::Num(t) if t.class != Class::Char)) {
        let t = num(v)?;
        let mut o = vec![];
        for h in &t.re {
            let (p, Some((c, k))) = target(it, &(*h).into())? else { return err("The handle must belong to a port.") };
            let k = if "lr".contains(c) { phys::wire::port_text(c == 'r', k) } else { (k + 1).to_string() };
            o.push(format!("{}/{k}", split_parent(&p)?.1.replace('/', "//")));
        }
        *v = Value::cellstr(&o, false);
    }
    let (from, to) = match (a.get(1), a.get(2)) {
        (Some(f), Some(t)) => (f.str_list()?, t.str_list()?),
        _ => return err("Give the ports to connect, such as 'Step/1' and 'Gain/1'."),
    };
    if from.len() != to.len() {
        return err("The lists of ports must have the same length.");
    }
    let s = system(it, &sys)?;
    let mut made = vec![];
    for (f, t) in from.iter().zip(&to) {
        let conn = |p: &str| p.rsplit_once('/').and_then(|(_, k)| phys::wire::port_name(k)).is_some();
        if conn(f) || conn(t) {
            wire(s, &sys, f, t, add)?;
            let p = f.rsplit_once('/').and_then(|(b, k)| s.find(&b.replace("//", "/")).zip(phys::wire::port_name(k)));
            made.extend(p.and_then(|(id, (right, n))| wire_name(s, &sys, (id, right, n))));
            continue;
        }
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
            // A line is known by the output it comes from.
            made.push(format!("{sys}/{}\u{1}o{}", s.blocks[&l.from.0].name.replace('/', "//"), l.from.1));
            s.connect(l)?;
        } else {
            let n = s.lines.len();
            s.lines.retain(|x| *x != l);
            if n == s.lines.len() {
                return err(format!("There is no line from '{f}' to '{t}'."));
            }
        }
    }
    if add {
        let v: Vec<f64> = made.iter().map(|p| handle(it, p)).collect();
        return one(Tensor::row(v));
    }
    Ok(vec![])
}
