//! Model files of type .slx: a zip archive of XML parts tied together by relationships.
use super::store::{self, Notes, Writing};
use super::tree::{self, Elem};
use super::*;
use std::sync::Arc;

/// Our own part, for charts; other programs skip it.
const CHARTS: &str = "rustlab/charts.xml";
/// Names of the ports of a chart in their order, while a file is being read.
pub const PORTS: &str = "Ports_";
/// The part that holds charts and functions.
pub const MACHINE: &str = "simulink/stateflow.xml";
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
    charts(&mut o, &stateflow(&parts, &info).unwrap_or(Elem::new("Stateflow")));
    if let Some(Ok(c)) = parts.tree(CHARTS) {
        for c in c.all("Chart") {
            each(&mut o.root, &mut |b, _| {
                if b.sid.is_some() && b.sid.as_deref() == c.attr("SID") {
                    if b.kind != "Chart" {
                        (b.kind, b.sub) = ("Chart".into(), None);
                    }
                    b.params.clear();
                    c.values().for_each(|(k, v)| b.set(k, v));
                    // Version 0.2.0 gave every event a port.
                    if chart::triggered(b.get("Chart")) {
                        let t = format!("option ports\n{}", b.get("Chart"));
                        b.set("Chart", &t);
                    }
                }
            }, "");
        }
        // Junctions have names here only.
        for n in c.all("Names") {
            each(&mut o.root, &mut |b, _| {
                if b.kind != "Chart" || b.sid.is_none() || b.sid.as_deref() != n.attr("SID") {
                    return;
                }
                let Ok(mut c) = chart::Chart::parse(b.get("Chart")) else { return };
                for (k, v) in n.values() {
                    if let Some(i) = c.states.iter().position(|s| s.kind.round() && s.id.to_string() == k) {
                        if chart::word(v) && !c.states.iter().any(|s| s.parent == c.states[i].parent && s.name == v) {
                            c.states[i].name = v.into();
                        }
                    }
                }
                b.set("Chart", &c.to_text());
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

/// The machine with all its charts, wherever the file keeps them: in one part, or in a
/// folder with a part for each chart, or in one part that refers to those.
fn stateflow(parts: &Parts, info: &Elem) -> Option<Elem> {
    let folder = "simulink/stateflow/";
    let tree = |n: &str| parts.tree(n)?.ok();
    // `Ref` names a part of the folder, with or without its ending.
    fn fill(e: &mut Elem, tree: &dyn Fn(&str) -> Option<Elem>, folder: &str, depth: usize) {
        for k in &mut e.kids {
            if let Some(r) = k.attr("Ref").or(k.attr("ref")).filter(|_| depth < 20).map(String::from) {
                let n = format!("{folder}{}.xml", r.trim_end_matches(".xml").rsplit('/').next().unwrap_or(""));
                if let Some(x) = tree(&n) {
                    let same = if x.name == k.name { Some(x) } else { x.first(&k.name).cloned() };
                    if let Some(x) = same {
                        *k = x;
                    }
                }
            }
            fill(k, tree, folder, depth + 1);
        }
    }
    let mut o = info.first("Stateflow").cloned().or_else(|| tree(MACHINE));
    if let Some(s) = &mut o {
        fill(s, &tree, folder, 0);
    } else if let Some(m) = tree(&format!("{folder}machine.xml")) {
        let mut s = Elem::new("Stateflow");
        if m.name == "Stateflow" { s = m } else { s.kids.push(m) }
        fill(&mut s, &tree, folder, 0);
        o = Some(s);
    }
    // Charts of the folder that nothing refers to.
    let mut known = vec![];
    if let Some(o) = &o {
        o.walk(&mut |e| if e.name == "chart" && e.attr("Ref").is_none() { known.push(e.get("id").unwrap_or("").to_string()) });
    }
    for (n, d) in &parts.0 {
        if n.starts_with(folder) && n.contains("chart") && n.ends_with(".xml") {
            let Ok(x) = tree::xml(d) else { continue };
            let Some(x) = (if x.name == "chart" { Some(x) } else { x.first("chart").cloned() }) else { continue };
            if !known.iter().any(|k| x.get("id") == Some(k)) {
                o.get_or_insert_with(|| Elem::new("Stateflow")).kids.push(x);
            }
        }
    }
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
        let ports = b.params.iter().position(|p| p.0 == PORTS).map(|i| b.params.remove(i).1).unwrap_or_default();
        let Some(c) = find(path) else { return };
        let mut data = vec![];
        c.walk(&mut |e| {
            if e.name == "data" {
                data.push((e.get("name").unwrap_or(""), e.get("scope").unwrap_or("")));
            }
        });
        // Older versions mark both kinds of blocks in the same way.
        if b.kind == "Chart" && c.get("type").is_some_and(|t| t.starts_with("EML")) {
            (b.kind, b.params, b.given) = ("MATLABFunction".into(), vec![], None);
        }
        if b.kind == "Chart" {
            let mut c2 = chart::import(c);
            c2.sort_ports(&ports.split(',').collect::<Vec<_>>());
            // The blocks of functions and atomic subcharts may go by other names in the file.
            let mut called = vec![];
            c.walk(&mut |e| if let (Some(i), Some(n)) = (e.get("SSID"), e.first("simulink").and_then(|x| x.get("blockName"))) { called.push((i, plain_name(n))) });
            for (i, s) in c2.states.iter().enumerate().filter(|s| s.1.atom || s.1.kind == chart::Kind::Diagram) {
                let Some((_, n)) = called.iter().find(|x| x.0 == s.id.to_string()) else { continue };
                if let Some(x) = b.sub.as_mut().and_then(|x| x.blocks.values_mut().find(|x| plain_name(&x.name) == *n)) {
                    x.name = c2.path(i);
                }
            }
            b.set("Chart", &c2.to_text());
            if let Some(t) = c.get("sampleTime").filter(|t| !t.trim().is_empty() && c.get("updateMethod").is_some_and(|u| u.contains("DISCRETE"))) {
                b.set("SampleTime", t);
            }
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
/// Whether a chart has to be kept in our own way: its text has mistakes, or its events have ports of their own.
pub fn separate(b: &Block) -> bool {
    chart::Chart::parse(b.get("Chart")).map_or(true, |c| c.ports && c.data.iter().any(|d| d.scope == chart::Scope::EventIn))
}
/// What `machine` found: the machine, blocks to be kept in our own way, and names of junctions by block.
type Machine = (Option<Elem>, Vec<(String, Block)>, Vec<(String, Vec<(u32, String)>)>);
/// The machine for saving: what the file had, with today's scripts and names.
pub fn machine(m: &Model, old: Option<Elem>, blocks: &[(String, String, Block)]) -> Machine {
    let mut known = vec![];
    if let Some(o) = &old {
        o.walk(&mut |e| if e.name == "chart" { known.push(e.clone()) });
    }
    let taken: Vec<String> = known.iter().filter_map(|k| k.get("id").map(String::from)).collect();
    let mut ids = (0..).map(|k| 2 + 100 * k).filter(|i: &usize| !taken.contains(&i.to_string()));
    let (mut kids, mut own, mut marks) = (vec![], vec![], vec![]);
    let mut names = vec![];
    for (sid, path, b) in blocks {
        let path = plain_name(path.split_once('/').map_or("", |p| p.1)).replace("//", "/");
        let mut e = known.iter().find(|c| c.get("name").is_some_and(|n| plain_name(n) == path)).cloned();
        if b.kind == "Chart" {
            let Some(c) = chart::Chart::parse(b.get("Chart")).ok().filter(|_| !separate(b)) else {
                own.push((sid.clone(), b.clone()));
                continue;
            };
            let period = Some(b.get("SampleTime").trim()).filter(|t| !["", "-1", "0"].contains(t));
            let was = e.as_ref().filter(|e| e.get("updateMethod").is_some_and(|u| u.contains("DISCRETE"))).and_then(|e| e.get("sampleTime")).map(str::trim).filter(|t| !t.is_empty());
            // A chart that came with the file goes back as it was unless it changed.
            let (e, j) = match e.as_ref().filter(|e| was == period && chart::Chart::parse(&chart::import(e).to_text()).is_ok_and(|mut o| {
                let names: Vec<&str> = c.data.iter().filter(|d| d.owner.is_none()).map(|d| d.name.as_str()).collect();
                o.sort_ports(&names);
                o == c
            })) {
                Some(e) => (e.clone(), vec![]),
                None => chart::export(&c, e.as_ref().filter(|e| !e.get("type").is_some_and(|t| t.starts_with("EML"))), &path, ids.next().unwrap(), period),
            };
            kids.push(e);
            if !j.is_empty() {
                marks.push((sid.clone(), j));
            }
        } else {
            let done = e.as_mut().is_some_and(|e| script(e, b.get("Script")));
            kids.push(if done { e.unwrap() } else { function(&path, b, ids.next().unwrap()) });
        }
        names.push((path, kids.last().unwrap().get("id").unwrap_or("").to_string()));
    }
    if kids.is_empty() {
        return (None, own, marks);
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
    (Some(o), own, marks)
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
pub fn inside(b: &Block, k: usize, sid: &str) -> System {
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
    let whole = b.kind != "Chart" || !separate(b);
    let events = chart::Chart::parse(if b.kind == "Chart" && whole { b.get("Chart") } else { "" }).unwrap_or_default().data;
    let edge = events.iter().find(|d| d.scope == chart::Scope::EventIn).map(|d| if d.init == "call" { "function-call".to_string() } else if d.init.is_empty() { "rising".into() } else { d.init.clone() });
    let calls = events.iter().filter(|d| d.scope == chart::Scope::EventOut).count();
    let f = whole.then(|| (place("Demux", " Demux ", 270.0, 230.0), place("S-Function", " SFunction ", 180.0, 100.0), (calls == 0).then(|| place("Terminator", " Terminator ", 460.0, 240.0)), edge.is_some().then(|| place("TriggerPort", " input events ", 180.0, 40.0))));
    let mut o = vec![];
    for (k, n) in outs.iter().enumerate() {
        o.push(place("Outport", n, 460.0, 100.0 + 40.0 * k as f64));
    }
    for (k, id) in i.iter().chain(&o).enumerate() {
        let n = if k < i.len() { k } else { k - i.len() } + 1;
        s.blocks.get_mut(id).unwrap().set("Port", &n.to_string());
    }
    if let Some((d, f, t, e)) = f {
        if let (Some(e), Some(k)) = (e, edge) {
            let x = s.blocks.get_mut(&e).unwrap();
            x.set("TriggerType", &k);
            x.set("ShowOutputPort", "on");
            s.lines.push(Line { from: (e, 0), to: (f, i.len()) });
        }
        let data = o.len() - calls;
        let x = s.blocks.get_mut(&f).unwrap();
        x.set("FunctionName", "sf_sfun");
        x.set("Tag", &format!("Stateflow S-Function {k}"));
        x.given = Some((i.len() + e.is_some() as usize, data + 1));
        s.blocks.get_mut(&d).unwrap().set("Outputs", &calls.max(1).to_string());
        // The first output holds the events that the chart sends.
        s.lines.push(Line { from: (f, 0), to: (d, 0) });
        match t {
            Some(t) => s.lines.push(Line { from: (d, 0), to: (t, 0) }),
            None => s.lines.extend(o[data..].iter().enumerate().map(|(k, id)| Line { from: (d, k), to: (*id, 0) })),
        }
        s.lines.extend(i.iter().enumerate().map(|(k, id)| Line { from: (*id, 0), to: (f, k) }));
        s.lines.extend(o[..data].iter().enumerate().map(|(k, id)| Line { from: (f, k + 1), to: (*id, 0) }));
    }
    if let Some(x) = b.sub.as_ref().filter(|_| b.kind == "Chart") {
        for (k, b) in x.blocks.values().enumerate() {
            let mut b = b.clone();
            b.move_to(600.0, 100.0 + 90.0 * k as f64);
            s.add(b);
        }
    }
    // Numbers inside start with the number of the block.
    for (k, b) in s.blocks.values_mut().enumerate() {
        b.sid = Some(format!("{sid}::{}", k + 1));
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
    let (sf, own, marks) = machine(m, stateflow(&old, &info), &w.charts);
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
                    let mut x = w.system(&inside(&c.2, *charts, &sid), "", "");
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
    // A chart of ours has no counterpart in the machine: to others it is a plain subsystem.
    let mut root = root;
    fn plain_charts(e: &mut Elem, own: &[(String, Block)]) {
        if e.attr("SID").is_some_and(|s| own.iter().any(|o| o.0 == s)) {
            e.kids.retain(|k| !matches!(k.attr("Name"), Some("SFBlockType" | "ErrorFcn")));
        }
        e.kids.iter_mut().for_each(|k| plain_charts(k, own));
    }
    plain_charts(&mut root, &own);
    split(root, "system_root".into(), &mut p, &mut rels, system, &blocks, &mut charts, &mut w);

    let mut body = Elem::new(if m.library { "Library" } else { "Model" });
    body.put("Version", "1.0");
    body.put("SavedCharacterEncoding", "UTF-8");
    body.put("ComputedModelVersion", "1.0");
    for (k, v) in m.config.iter().filter(|(k, _)| k.ends_with("Fcn") || ["Description", "ModelWorkspaceCode", "ModelWorkspaceData", "ParameterArgumentNames"].contains(&k.as_str())) {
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
    let mut sections = vec![solver, section("Simulink.DataIOCC", "", &["LoadExternalInput", "ExternalInput", "LoadInitialState", "InitialState", "SaveFormat", "SaveState", "SignalLogging", "SignalLoggingName"]), section("Simulink.DebuggingCC", "", &["AlgebraicLoopMsg", "UnconnectedInputMsg"])];
    if value("SimscapeLogType") == "all" || !["", "simlog"].contains(&value("SimscapeLogName").as_str()) {
        sections.push(section("SSC.SimscapeCC", "Simscape", &["SimscapeLogType", "SimscapeLogName"]));
    }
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
        p.put(MACHINE, "application/vnd.mathworks.simulink.stateflow+xml", s);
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
    if !own.is_empty() || !marks.is_empty() {
        let mut c = Elem::new("Charts");
        for (sid, v) in &marks {
            let mut x = Elem::new("Names").with("SID", sid);
            v.iter().for_each(|(i, n)| x.put(&i.to_string(), n));
            c.kids.push(x);
        }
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
    /// A file as Simulink wrote it before R2020: one part holds the whole model.
    const OLD: &str = r##"<?xml version="1.0" encoding="utf-8"?>
<ModelInformation Version="1.0">
  <Model>
    <P Name="Version">8.0</P>
    <Array PropName="ConfigurationSets" Type="Handle" Dimension="1*1">
      <Object ObjectID="1" ClassName="Simulink.ConfigSet"><Array PropName="Components" Type="Handle" Dimension="1*1">
        <Object ObjectID="2" ClassName="Simulink.SolverCC"><P Name="StopTime">4.0</P><P Name="Solver">ode15s</P><P Name="ZeroCrossControl">DisableAll</P></Object>
      </Array></Object>
    </Array>
    <BlockParameterDefaults><Block BlockType="Gain"><P Name="Gain">1</P><P Name="Multiplication">Element-wise(K.*u)</P></Block></BlockParameterDefaults>
    <System>
      <P Name="Location">[2, 82, 1190, 789]</P>
      <Block BlockType="Constant" Name="C&#xA;one" SID="1"><P Name="Position">[20, 20, 50, 50]</P><P Name="Value">[1 2]</P></Block>
      <Block BlockType="Gain" Name="K" SID="5"><P Name="Position">[100, 20, 130, 50]</P><P Name="Gain">2</P></Block>
      <Block BlockType="Reference" Name="Slider" SID="7"><P Name="Ports">[1, 1]</P><P Name="Position">[150, 100, 180, 130]</P><P Name="SourceBlock">simulink/Math
Operations/Slider
Gain</P><P Name="SourceType">Slider Gain</P><P Name="low">0</P><P Name="gain">1.5</P><P Name="high">2</P></Block>
      <Block BlockType="AntennaMagic" Name="Odd" SID="9"><P Name="Ports">[2, 3]</P><P Name="Position">[200, 20, 230, 50]</P><P Name="Secret">a &amp; b</P><Object PropName="Extra"><P Name="Deep">1</P></Object></Block>
      <Block BlockType="Outport" Name="Out" SID="11"><P Name="Position">[300, 28, 330, 42]</P><P Name="IconDisplay">Port number</P></Block>
      <Line><P Name="Name">sig</P><P Name="ZOrder">1</P><P Name="Src">1#out:1</P><P Name="Dst">5#in:1</P></Line>
      <Line><P Name="Src">5#out:1</P><P Name="Points">[10, 0]</P>
        <Branch><P Name="Points">[0, 80]</P><P Name="Dst">7#in:1</P></Branch>
        <Branch><P Name="Dst">9#in:2</P></Branch>
        <Branch><P Name="Dst">11#in:1</P></Branch></Line>
    </System>
  </Model>
</ModelInformation>"##;
    fn old_file() -> Vec<u8> {
        super::super::zip::write(&[
            ("[Content_Types].xml".into(), br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default ContentType="image/png" Extension="png"/><Override PartName="/simulink/odd.bin" ContentType="x/y"/></Types>"#.to_vec()),
            ("_rels/.rels".into(), br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="t" Type="thumb" Target="metadata/thumbnail.png"/></Relationships>"#.to_vec()),
            ("metadata/thumbnail.png".into(), vec![1, 2, 3]),
            ("simulink/odd.bin".into(), vec![9; 3000]),
            ("simulink/blockdiagram.xml".into(), OLD.as_bytes().to_vec()),
        ])
    }
    #[test]
    fn single_part_layout() {
        let (m, notes) = read(&old_file()).unwrap();
        assert_eq!((m.get("StopTime"), m.get("Solver"), m.get("ZeroCrossControl")), (Some("4.0"), Some("ode15s"), Some("off")));
        assert_eq!(notes.unknown, ["Odd (AntennaMagic)"]);
        let at = |m: &Model, n: &str| m.root.blocks[&m.root.find(n).unwrap()].clone();
        assert_eq!((at(&m, "C one").get("Value"), at(&m, "Slider").kind.as_str(), at(&m, "Slider").get("gain")), ("[1 2]", "SliderGain", "1.5"));
        assert_eq!((at(&m, "Odd").ports(), at(&m, "Odd").get("Secret")), ((2, 3), "a & b"));
        assert_eq!(m.root.lines.len(), 4);
        // The line to the slider turns twice.
        assert_eq!(m.root.routes.values().cloned().collect::<Vec<_>>().len(), 3);
        // Written in the split layout, everything is still there.
        let again = write(&m);
        let parts = Parts(super::super::zip::read(&again).unwrap());
        assert_eq!((parts.get("metadata/thumbnail.png"), parts.get("simulink/odd.bin").map(|p| p.len())), (Some(&[1u8, 2, 3][..]), Some(3000)));
        let types = parts.tree("[Content_Types].xml").unwrap().unwrap();
        for (n, _) in &parts.0 {
            // Every part has a type, and every relationship leads to a part.
            let ext = n.rsplit('.').next();
            assert!(types.kids.iter().any(|t| t.attr("PartName") == Some(&format!("/{n}")) || t.attr("Extension") == ext), "{n}");
            if n.ends_with(".rels") {
                let from = n.replace("_rels/", "").trim_end_matches(".rels").to_string();
                for r in parts.tree(n).unwrap().unwrap().all("Relationship") {
                    assert!(parts.get(&target(&from, r.attr("Target").unwrap())).is_some(), "{n}: {r:?}");
                }
            }
        }
        let root = String::from_utf8_lossy(parts.get("simulink/systems/system_root.xml").unwrap()).into_owned();
        assert!(root.contains("AntennaMagic") && root.contains("a &amp; b") && root.contains("Deep"), "{root}");
        let (n, notes) = read(&again).unwrap();
        assert_eq!(notes.unknown.len(), 1);
        assert_eq!((&n.root, &n.config), (&m.root, &m.config));
    }
    /// Damaged files give an error or a model, and never a crash or a long wait.
    #[test]
    fn damaged_files() {
        let mut m = read(&old_file()).unwrap().0;
        for k in ["MATLABFunction", "Chart", "SubSystem"] {
            m.root.add(Block::new(spec(k).unwrap()));
        }
        let files = [old_file(), write(&m)];
        let mut r = 7u64;
        let mut next = |n: usize| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 33) as usize % n.max(1)
        };
        let begin = std::time::Instant::now();
        let mut good = 0;
        for i in 0..3000 {
            let mut b = files[i % 2].clone();
            if i % 3 == 0 {
                // Damage below the compression, so that it reaches the XML reader.
                let mut p = super::super::zip::read(&b).unwrap();
                for _ in 0..1 + next(4) {
                    let k = next(p.len());
                    let d = &mut p[k].1;
                    let at = next(d.len());
                    match next(4) {
                        0 => d.truncate(at),
                        1 if !d.is_empty() => d[at] = next(256) as u8,
                        2 if !d.is_empty() => {
                            let to = (at + next(200)).min(d.len());
                            d.drain(at..to);
                        }
                        _ => {
                            let from = next(d.len());
                            let piece = d[from..(from + next(300)).min(d.len())].to_vec();
                            d.splice(at..at, piece);
                        }
                    }
                }
                b = super::super::zip::write(&p);
            } else {
                for _ in 0..1 + next(5) {
                    let at = next(b.len());
                    match next(3) {
                        0 => b.truncate(at),
                        1 => b[at] = next(256) as u8,
                        _ => b[at] ^= 1 << next(8),
                    }
                    if b.is_empty() {
                        break;
                    }
                }
            }
            if let Ok((m, _)) = read(&b) {
                good += 1;
                read(&write(&m)).unwrap();
            }
        }
        assert!(good > 100, "{good}");
        assert!(begin.elapsed().as_secs() < 60);
    }
    /// A small file must not unpack to more than memory holds.
    #[test]
    fn bombs() {
        let deep = format!("<Model>{}", "<System><Block BlockType=\"SubSystem\" Name=\"x\">".repeat(100_000));
        for d in [vec![b'<'; 1 << 20], deep.into_bytes(), b"<Model><System Ref=\"system_root\"/></Model>".to_vec()] {
            let _ = read(&super::super::zip::write(&[("simulink/blockdiagram.xml".into(), d)]));
        }
        // Two diagrams that contain each other.
        let part = |r: &str| format!("<System><Block BlockType=\"SubSystem\" Name=\"x\" SID=\"1\"><System Ref=\"{r}\"/></Block></System>").into_bytes();
        let f = super::super::zip::write(&[("simulink/blockdiagram.xml".into(), b"<Model><System Ref=\"a\"/></Model>".to_vec()), ("simulink/systems/a.xml".into(), part("b")), ("simulink/systems/b.xml".into(), part("a"))]);
        assert!(read(&f).is_err());
    }
}
