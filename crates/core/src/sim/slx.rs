//! Model files of type .slx: a zip archive of XML parts tied together by relationships.
use super::store::{self, Notes, Writing};
use super::tree::{self, Elem};
use super::*;
use std::sync::Arc;

/// Our own part, for charts; other programs skip it.
const CHARTS: &str = "rustlab/charts.xml";
const REL: &str = "http://schemas.mathworks.com/simulink/2010/relationships/";
const ROOT_RELS: &str = "_rels/.rels";
const DIAGRAM_RELS: &str = "simulink/_rels/blockdiagram.xml.rels";

/// The file a relationship of `from` points to.
fn target(from: &str, t: &str) -> String {
    let mut v: Vec<&str> = if t.starts_with('/') { vec![] } else { from.split('/').collect() };
    v.pop();
    for p in t.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                v.pop();
            }
            p => v.push(p),
        }
    }
    v.join("/")
}
fn rels_of(part: &str) -> String {
    let (d, f) = part.rsplit_once('/').unwrap_or(("", part));
    format!("{d}{}_rels/{f}.rels", if d.is_empty() { "" } else { "/" })
}
struct Parts(Vec<(String, Vec<u8>)>);
impl Parts {
    fn get(&self, n: &str) -> Option<&[u8]> {
        self.0.iter().find(|p| p.0.eq_ignore_ascii_case(n)).map(|p| &p.1[..])
    }
    fn tree(&self, n: &str) -> Option<R<Elem>> {
        self.get(n).map(tree::xml)
    }
}

pub fn read(bytes: &[u8]) -> R<(Model, Notes)> {
    let parts = Parts(super::zip::read(bytes)?);
    let main = "simulink/blockdiagram.xml";
    let Some(info) = parts.tree(main) else { return err("The file holds no Simulink model.") };
    let info = info?;
    let m = if info.name == "Model" || info.name == "Library" { Some(&info) } else { info.kids.iter().find(|k| k.name == "Model" || k.name == "Library") };
    let Some(m) = m else { return err("The file does not contain a model.") };
    let rels = parts.tree(&rels_of(main)).transpose()?.unwrap_or_default();
    // Names in `Ref` are relationships, or simply file names.
    let fetch = |r: &str| -> Option<Elem> {
        let p = rels.kids.iter().find(|k| k.attr("Id") == Some(r)).and_then(|k| k.attr("Target")).map(|t| target(main, t));
        let p = p.filter(|p| parts.get(p).is_some()).unwrap_or(format!("simulink/systems/{r}.xml"));
        parts.tree(&p)?.ok()
    };
    let mut config = vec![];
    for (n, d) in &parts.0 {
        if n.starts_with("simulink/configSet") && n.ends_with(".xml") && !n.contains("Info") {
            config.push(tree::xml(d)?);
        }
    }
    let (mut o, notes) = store::model(m, &config.iter().collect::<Vec<_>>(), &fetch)?;
    if let Some(s) = stateflow(&parts, &info) {
        charts(&mut o, &s);
    }
    if let Some(Ok(c)) = parts.tree(CHARTS) {
        for c in c.all("Chart") {
            each(&mut o.root, &mut |b, _| {
                if b.sid.is_some() && b.sid.as_deref() == c.attr("SID") {
                    (b.kind, b.sub, b.params) = ("Chart".into(), None, vec![]);
                    c.values().for_each(|(k, v)| b.set(k, v));
                }
            }, "");
        }
    }
    let ours = |n: &str| n.starts_with("simulink/systems/") || n.starts_with("simulink/configSet") || [main, CHARTS].contains(&n);
    // The three lists are kept to look up types and relationships when saving.
    o.parts = Arc::new(parts.0.into_iter().filter(|p| !ours(&p.0)).collect());
    Ok((o, notes))
}
/// Call `f` for each block with its path inside the model.
fn each(s: &mut System, f: &mut dyn FnMut(&mut Block, &str), path: &str) {
    for b in s.blocks.values_mut() {
        let p = format!("{path}{}", plain_name(&b.name));
        f(b, &p);
        if let Some(s) = &mut b.sub {
            each(s, f, &format!("{p}/"));
        }
    }
}

// ---- functions and charts ----

/// The machine with all its charts, wherever the file keeps them.
fn stateflow(parts: &Parts, info: &Elem) -> Option<Elem> {
    let single = info.first("Stateflow").cloned().or_else(|| parts.tree("simulink/stateflow.xml")?.ok());
    if let Some(s) = single {
        return Some(s);
    }
    let folder = "simulink/stateflow/";
    let m = parts.tree(&format!("{folder}machine.xml"))?.ok()?;
    let mut o = Elem::new("Stateflow");
    let mut m = if m.name == "machine" { m } else { m.first("machine")?.clone() };
    let mut c = Elem::new("Children");
    for (n, d) in &parts.0 {
        if n.starts_with(folder) && n.contains("chart_") && n.ends_with(".xml") {
            if let Ok(x) = tree::xml(d) {
                c.kids.push(if x.name == "chart" { x } else { x.first("chart")?.clone() });
            }
        }
    }
    m.kids.retain(|k| k.name != "Children");
    m.kids.push(c);
    o.kids.push(m);
    Some(o)
}
/// The text format lists charts, states and data side by side; put each below its parent.
pub fn linked(s: &Elem) -> Elem {
    fn below(id: &str, all: &[&Elem], depth: usize) -> Elem {
        let mut c = Elem::new("Children");
        for x in all.iter().filter(|x| parent(x) == Some(id) && depth < 50) {
            let mut x = (*x).clone();
            if let Some(i) = x.get("id").map(String::from) {
                let k = below(&i, all, depth + 1);
                x.kids.push(k);
                // Here ids play the part of the numbers that ends of transitions name.
                x.attrs.push(("SSID".into(), i));
            }
            for e in x.kids.iter_mut().filter(|e| e.name == "src" || e.name == "dst") {
                if let Some(i) = e.get("id").map(String::from) {
                    e.put("SSID", &i);
                }
            }
            c.kids.push(x);
        }
        c
    }
    fn parent(e: &Elem) -> Option<&str> {
        e.get("treeNode").or(e.get("linkNode"))?.trim_start_matches('[').split([' ', ',']).next()
    }
    let all: Vec<&Elem> = s.kids.iter().filter(|k| k.get("id").is_some()).collect();
    let mut o = Elem::new("Stateflow");
    let mut c = Elem::new("Children");
    for x in all.iter().filter(|x| x.name == "chart") {
        let mut x = (*x).clone();
        let i = x.get("id").unwrap_or("").to_string();
        x.kids.push(below(&i, &all, 0));
        c.kids.push(x);
    }
    o.kids.push(c);
    o.kids.extend(s.all("instance").cloned());
    o
}
/// Texts of the functions and charts in `s`, given to the blocks they belong to.
pub fn charts(m: &mut Model, s: &Elem) {
    let (mut list, mut names) = (vec![], vec![]);
    s.walk(&mut |e| match e.name.as_str() {
        "chart" => list.push(e),
        "instance" => names.push(e),
        _ => {}
    });
    let find = |path: &str| {
        let same = |e: &Elem| e.get("name").is_some_and(|n| plain_name(n) == path);
        list.iter().find(|c| same(c)).or_else(|| {
            let i = names.iter().find(|i| same(i))?.get("chart")?;
            list.iter().find(|c| c.get("id") == Some(i))
        })
    };
    each(&mut m.root, &mut |b, path| {
        if !matches!(b.kind.as_str(), "MATLABFunction" | "Chart") {
            return;
        }
        let Some(c) = find(path) else { return };
        let mut data = vec![];
        c.walk(&mut |e| {
            if e.name == "data" {
                data.push((e.get("name").unwrap_or(""), e.get("scope").unwrap_or("")));
            }
        });
        if b.kind == "Chart" {
            b.set("Chart", &chart::import(c));
            return;
        }
        let mut script = None;
        c.walk(&mut |e| script = script.or(e.get("script")));
        if let Some(s) = script {
            b.set("Script", s);
        }
        let p: Vec<&str> = data.iter().filter(|d| d.1 == "PARAMETER_DATA").map(|d| d.0).collect();
        b.set("ParameterNames", &p.join(","));
    }, "");
}
/// The machine for saving: what the file had, with today's scripts and names.
fn machine(m: &Model, old: Option<Elem>, blocks: &[(String, String, Block)]) -> (Option<Elem>, Vec<(String, Block)>) {
    let mut known = vec![];
    if let Some(o) = &old {
        o.walk(&mut |e| if e.name == "chart" { known.push(e.clone()) });
    }
    let (mut kids, mut own, mut next) = (vec![], vec![], 2);
    let mut names = vec![];
    for (sid, path, b) in blocks {
        let path = plain_name(path.split_once('/').map_or("", |p| p.1)).replace("//", "/");
        let mut e = known.iter().find(|c| c.get("name").is_some_and(|n| plain_name(n) == path)).cloned();
        if b.kind == "Chart" {
            // A chart that came with the file goes back as it was unless its text changed.
            match e.filter(|e| chart::import(e) == b.get("Chart")) {
                Some(e) => kids.push(e),
                None => {
                    own.push((sid.clone(), b.clone()));
                    continue;
                }
            }
        } else {
            let done = e.as_mut().is_some_and(|e| script(e, b.get("Script")));
            kids.push(if done { e.unwrap() } else { function(&path, b, next) });
        }
        names.push((path, kids.last().unwrap().get("id").map_or(next.to_string(), String::from)));
        next += 100;
    }
    if kids.is_empty() {
        return (None, own);
    }
    let mut x = Elem::new("machine").with("id", "1");
    x.put("isLibrary", if m.library { "1" } else { "0" });
    let mut c = Elem::new("Children");
    c.kids.push(Elem::new("target").with("id", "2000001").with("name", "sfun"));
    c.kids.extend(kids);
    x.kids.push(c);
    let mut o = Elem::new("Stateflow");
    o.kids.push(x);
    for (i, (n, c)) in names.iter().enumerate() {
        o.kids.push(Elem::new("instance").with("id", &(2_000_002 + i).to_string()).with("machine", "1").with("name", n).with("chart", c));
    }
    (Some(o), own)
}
fn script(e: &mut Elem, text: &str) -> bool {
    if let Some(p) = e.kids.iter_mut().find(|k| k.name == "P" && k.attr("Name") == Some("script")) {
        p.text = text.into();
        return true;
    }
    e.kids.iter_mut().any(|k| script(k, text))
}
/// The chart that holds a MATLAB Function block's text.
fn function(path: &str, b: &Block, id: usize) -> Elem {
    let mut c = Elem::new("chart").with("id", &id.to_string());
    for (k, v) in [("name", path), ("windowPosition", "[0 0 200 760]"), ("viewLimits", "[0 156.75 0 153.75]"), ("firstTransition", "5"), ("firstJunction", "4"), ("type", "EML_CHART"), ("supportVariableSizing", "1"), ("chartFileNumber", "1"), ("disableImplicitCasting", "1")] {
        c.put(k, v);
    }
    let mut e = Elem::new("eml");
    e.put("name", &header_name(b.get("Script")));
    c.kids.push(e);
    let mut k = Elem::new("Children");
    let mut s = Elem::new("state").with("SSID", "1");
    s.put("labelString", "eML_blk_kernel()");
    s.put("type", "FUNC_STATE");
    s.put("decomposition", "CLUSTER_STATE");
    let mut e = Elem::new("eml");
    e.put("isEML", "1");
    e.put("script", b.get("Script"));
    e.put("editorLayout", "100 M4x1[10 5 700 500]");
    s.kids.push(e);
    k.kids.push(s);
    let (ins, outs) = header(b.get("Script"));
    let params: Vec<&str> = b.get("ParameterNames").split([',', ' ']).filter(|p| !p.is_empty()).collect();
    for (i, (n, scope)) in ins.iter().map(|n| (n, if params.contains(&n.as_str()) { "PARAMETER_DATA" } else { "INPUT_DATA" })).chain(outs.iter().map(|n| (n, "OUTPUT_DATA"))).enumerate() {
        let mut d = Elem::new("data").with("SSID", &(i + 4).to_string()).with("name", n);
        d.put("scope", scope);
        let mut p = Elem::new("props");
        let mut a = Elem::new("array");
        a.put("size", "-1");
        p.kids.push(a);
        let mut t = Elem::new("type");
        t.put("method", "SF_INHERITED_TYPE");
        t.put("primitive", "SF_DOUBLE_TYPE");
        p.kids.push(t);
        p.put("complexity", "SF_COMPLEX_INHERITED");
        d.kids.push(p);
        d.put("dataType", "Inherit: Same as Simulink");
        k.kids.push(d);
    }
    c.kids.push(k);
    c
}
fn header_name(s: &str) -> String {
    let l = s.lines().map(str::trim).find(|l| l.starts_with("function")).unwrap_or("function fcn");
    let l = l.split_once('=').map_or(&l["function".len()..], |x| x.1);
    l.split('(').next().unwrap_or("").trim().into()
}
/// Blocks Simulink expects inside a function or chart block.
fn inside(b: &Block, k: usize) -> System {
    let mut s = System::default();
    let (ins, outs) = if b.kind == "Chart" { chart::names(b.get("Chart")) } else { header(b.get("Script")) };
    let params: Vec<&str> = b.get("ParameterNames").split([',', ' ']).collect();
    let ins: Vec<String> = ins.into_iter().filter(|n| !params.contains(&n.as_str())).collect();
    let mut place = |kind: &str, name: &str, x: f64, y: f64| {
        let mut b = Block::new(spec(kind).unwrap());
        b.name = name.into();
        b.move_to(x, y);
        s.add(b)
    };
    let mut i = vec![];
    for (k, n) in ins.iter().enumerate() {
        i.push(place("Inport", n, 20.0, 100.0 + 40.0 * k as f64));
    }
    let f = (b.kind != "Chart").then(|| (place("Demux", " Demux ", 270.0, 230.0), place("S-Function", " SFunction ", 180.0, 100.0), place("Terminator", " Terminator ", 460.0, 240.0)));
    let mut o = vec![];
    for (k, n) in outs.iter().enumerate() {
        o.push(place("Outport", n, 460.0, 100.0 + 40.0 * k as f64));
    }
    for (k, id) in i.iter().chain(&o).enumerate() {
        let n = if k < i.len() { k } else { k - i.len() } + 1;
        s.blocks.get_mut(id).unwrap().set("Port", &n.to_string());
    }
    if let Some((d, f, t)) = f {
        let x = s.blocks.get_mut(&f).unwrap();
        x.set("FunctionName", "sf_sfun");
        x.set("Tag", &format!("Stateflow S-Function {k}"));
        x.given = Some((i.len(), o.len() + 1));
        s.blocks.get_mut(&d).unwrap().set("Outputs", "1");
        // The first output reports to the outside program and leads nowhere.
        s.lines.push(Line { from: (f, 0), to: (d, 0) });
        s.lines.push(Line { from: (d, 0), to: (t, 0) });
        s.lines.extend(i.iter().enumerate().map(|(k, id)| Line { from: (*id, 0), to: (f, k) }));
        s.lines.extend(o.iter().enumerate().map(|(k, id)| Line { from: (f, k + 1), to: (*id, 0) }));
    }
    s
}

// ---- writing ----

struct Package {
    parts: Vec<(String, Vec<u8>)>,
    types: Vec<(String, String)>,
}
impl Package {
    fn put(&mut self, name: &str, kind: &str, e: &Elem) {
        self.parts.push((name.into(), tree::to_xml(e).into_bytes()));
        if !kind.is_empty() {
            self.types.push((format!("/{name}"), kind.into()));
        }
    }
}
fn relation(id: &str, kind: &str, target: &str) -> Elem {
    Elem::new("Relationship").with("Id", id).with("Target", target).with("Type", kind)
}
/// Relationships written anew, then those of the old file that still lead somewhere.
fn relations(new: Vec<Elem>, old: Option<&Elem>, from: &str, kept: &dyn Fn(&str) -> bool) -> Elem {
    let mut o = Elem::new("Relationships").with("xmlns", "http://schemas.openxmlformats.org/package/2006/relationships");
    o.kids = new;
    for r in old.into_iter().flat_map(|o| o.all("Relationship")) {
        let outside = r.attr("TargetMode") == Some("External");
        let known = |o: &Elem| o.kids.iter().any(|k| k.attr("Id") == r.attr("Id"));
        if (outside || r.attr("Target").is_some_and(|t| kept(&target(from, t)))) && !known(&o) {
            o.kids.push(r.clone());
        }
    }
    o
}
pub fn write(m: &Model) -> Vec<u8> {
    let old = Parts(m.parts.to_vec());
    let mut w = Writing::new(true);
    let root = w.system(&m.root, &m.name, &m.name);
    let info = Elem::new("ModelInformation");
    let (sf, own) = machine(m, stateflow(&old, &info), &w.charts);
    let mut p = Package { parts: vec![], types: vec![] };
    // Each diagram becomes a part of its own; blocks refer to them.
    let mut rels = vec![];
    let blocks = std::mem::take(&mut w.charts);
    let mut charts = 0;
    let system = "application/vnd.mathworks.simulink.system+xml";
    #[allow(clippy::too_many_arguments)]
    fn split(mut e: Elem, name: String, p: &mut Package, rels: &mut Vec<Elem>, kind: &str, blocks: &[(String, String, Block)], charts: &mut usize, w: &mut Writing) {
        for b in e.kids.iter_mut().filter(|k| k.name == "Block") {
            let sid = b.attr("SID").unwrap_or("").to_string();
            let sub = match b.kids.iter().position(|k| k.name == "System") {
                Some(i) => Some(b.kids.remove(i)),
                None => blocks.iter().find(|c| c.0 == sid).map(|c| {
                    *charts += 1;
                    let mut x = w.system(&inside(&c.2, *charts), "", "");
                    // Numbers inside a function start with the number of its block.
                    x.kids.iter_mut().filter(|k| k.name == "Block").for_each(|k| k.attrs.retain(|a| a.0 != "Name" || !a.1.is_empty()));
                    x
                }),
            };
            if let Some(s) = sub {
                let n = format!("system_{}", sid.replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
                b.kids.push(Elem::new("System").with("Ref", &n));
                split(s, n, p, rels, kind, blocks, charts, w);
            }
        }
        rels.push(relation(&name, &format!("{REL}system"), &format!("systems/{name}.xml")));
        p.put(&format!("simulink/systems/{name}.xml"), kind, &e);
    }
    split(root, "system_root".into(), &mut p, &mut rels, system, &blocks, &mut charts, &mut w);

    let mut body = Elem::new(if m.library { "Library" } else { "Model" });
    body.put("Version", "1.0");
    body.put("SavedCharacterEncoding", "UTF-8");
    body.put("ComputedModelVersion", "1.0");
    for (k, v) in m.config.iter().filter(|(k, _)| k.ends_with("Fcn") || k == "Description") {
        body.put(k, v);
    }
    body.kids.push(Elem::new("System").with("Ref", "system_root"));
    let mut info = info.with("Version", "1.0");
    info.kids.push(body);
    p.put("simulink/blockdiagram.xml", "application/vnd.mathworks.simulink.blockDiagram+xml", &info);

    // Settings, grouped the way Simulink groups them.
    let value = |k: &str| m.get(k).unwrap_or("").to_string();
    let fixed = matches!(m.get("Solver"), Some("ode1" | "ode2" | "ode3" | "ode4" | "ode5" | "ode8" | "ode14x" | "FixedStepDiscrete"));
    let mut id = 1;
    let mut section = |class: &str, name: &str, keys: &[&str]| {
        id += 1;
        let mut e = Elem::new("Object").with("ObjectID", &id.to_string()).with("Version", "1.13.0").with("ClassName", class);
        if !name.is_empty() {
            e.put("Name", name);
        }
        keys.iter().for_each(|k| e.put(k, &value(k)));
        e
    };
    let mut solver = section("Simulink.SolverCC", "", &["StartTime", "StopTime", "AbsTol", "FixedStep", "InitialStep", "MaxStep", "MaxOrder", "ExtrapolationOrder", "RelTol", "Solver"]);
    solver.put("SolverType", if fixed { "Fixed-step" } else { "Variable-step" });
    solver.put("ZeroCrossControl", if value("ZeroCrossControl") == "off" { "DisableAll" } else { "UseLocalSettings" });
    let sections = vec![solver, section("Simulink.DataIOCC", "", &["SaveFormat", "SaveState", "SignalLogging", "SignalLoggingName"]), section("Simulink.DebuggingCC", "", &["AlgebraicLoopMsg", "UnconnectedInputMsg"])];
    let mut list = Elem::new("Array").with("PropName", "Components").with("Type", "Handle").with("Dimension", &format!("1*{}", sections.len()));
    list.kids = sections;
    let mut set = Elem::new("Object").with("Version", "1.13.0").with("ClassName", "Simulink.ConfigSet");
    set.kids.push(list);
    set.put("Name", "Configuration");
    set.put("CurrentDlgPage", "Solver");
    let mut c = Elem::new("ConfigSet");
    c.kids.push(set);
    p.put("simulink/configSet0.xml", "application/vnd.mathworks.simulink.configSet+xml", &c);
    let mut c = Elem::new("ConfigSetInfo");
    c.put("ActiveConfigSet", "configSet0");
    p.put("simulink/configSetInfo.xml", "application/vnd.mathworks.simulink.configSetInfo+xml", &c);
    rels.push(relation("configSet0", &format!("{REL}configSet"), "configSet0.xml"));
    rels.push(relation("configSetInfo", &format!("{REL}configSetInfo"), "configSetInfo.xml"));
    if let Some(s) = &sf {
        p.put("simulink/stateflow.xml", "application/vnd.mathworks.simulink.stateflow+xml", s);
        rels.push(relation("stateflow", &format!("{REL}stateflow"), "stateflow.xml"));
    }

    let mut e = Elem::new("cp:coreProperties").with("xmlns:cp", "http://schemas.openxmlformats.org/package/2006/metadata/core-properties").with("xmlns:dc", "http://purl.org/dc/elements/1.1/").with("xmlns:dcterms", "http://purl.org/dc/terms/").with("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance");
    for (k, v) in [("cp:category", if m.library { "library" } else { "model" }), ("cp:contentStatus", "Draft"), ("cp:version", "1.0"), ("dc:creator", "RustLab")] {
        e.kids.push(Elem { name: k.into(), text: v.into(), ..Default::default() });
    }
    p.put("metadata/coreProperties.xml", "application/vnd.openxmlformats-package.core-properties+xml", &e);
    let mut e = Elem::new("mwcoreProperties").with("xmlns", "http://schemas.mathworks.com/package/2012/coreProperties");
    for (k, v) in [("contentType", "application/vnd.mathworks.simulink.model"), ("contentTypeFriendlyName", "Simulink Model"), ("matlabRelease", "R2020b")] {
        e.kids.push(Elem { name: k.into(), text: v.into(), ..Default::default() });
    }
    p.put("metadata/mwcoreProperties.xml", "application/vnd.mathworks.package.coreProperties+xml", &e);

    let mut top = vec![
        relation("blockDiagram", &format!("{REL}blockDiagram"), "simulink/blockdiagram.xml"),
        relation("rId1", "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties", "metadata/coreProperties.xml"),
        relation("rId2", "http://schemas.mathworks.com/package/2012/relationships/coreProperties", "metadata/mwcoreProperties.xml"),
    ];
    if !own.is_empty() {
        let mut c = Elem::new("Charts");
        for (sid, b) in &own {
            let mut x = Elem::new("Chart").with("SID", sid);
            b.params.iter().for_each(|(k, v)| x.put(k, v));
            if b.params.iter().all(|p| p.0 != "Chart") {
                x.put("Chart", b.get("Chart"));
            }
            c.kids.push(x);
        }
        p.put(CHARTS, "application/xml", &c);
        top.push(relation("rustlabCharts", "urn:rustlab:charts", CHARTS));
    }

    // Everything else the file had stays, with its type and relationships.
    let lists = |n: &str| ["[Content_Types].xml", ROOT_RELS, DIAGRAM_RELS].contains(&n) || n.starts_with("simulink/stateflow");
    let types = old.tree("[Content_Types].xml").and_then(|t| t.ok()).unwrap_or_default();
    let kept: Vec<(String, Vec<u8>)> = old.0.iter().filter(|(n, _)| !lists(n) && !p.parts.iter().any(|q| q.0 == *n)).cloned().collect();
    let stays = |n: &str| kept.iter().any(|k| k.0 == n);
    let tree = |n: &str| old.tree(n).and_then(|t| t.ok());
    let top = relations(top, tree(ROOT_RELS).as_ref(), "", &stays);
    let rels = relations(rels, tree(DIAGRAM_RELS).as_ref(), "simulink/blockdiagram.xml", &stays);
    let mut t = Elem::new("Types").with("xmlns", "http://schemas.openxmlformats.org/package/2006/content-types");
    let default = |x: &str, c: &str| Elem::new("Default").with("Extension", x).with("ContentType", c);
    t.kids.push(default("rels", "application/vnd.openxmlformats-package.relationships+xml"));
    t.kids.push(default("xml", "application/xml"));
    t.kids.extend(types.all("Default").filter(|d| !matches!(d.attr("Extension"), Some("rels" | "xml"))).cloned());
    t.kids.extend(p.types.iter().map(|(n, k)| Elem::new("Override").with("PartName", n).with("ContentType", k)));
    t.kids.extend(types.all("Override").filter(|o| o.attr("PartName").is_some_and(|n| stays(n.trim_start_matches('/')))).cloned());
    let file = |n: &str, e: &Elem| (n.to_string(), tree::to_xml(e).into_bytes());
    let mut files = vec![file("[Content_Types].xml", &t), file(ROOT_RELS, &top), file(DIAGRAM_RELS, &rels)];
    files.extend(p.parts);
    files.extend(kept);
    super::zip::write(&files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets() {
        assert_eq!(target("simulink/blockdiagram.xml", "systems/a.xml"), "simulink/systems/a.xml");
        assert_eq!(target("simulink/blockdiagram.xml", "/x/a.xml"), "x/a.xml");
        assert_eq!(target("simulink/blockdiagram.xml", "../x/a.xml"), "x/a.xml");
        assert_eq!(rels_of("simulink/blockdiagram.xml"), DIAGRAM_RELS);
        assert_eq!(rels_of(""), ROOT_RELS);
    }
}
