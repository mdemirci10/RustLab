//! Models as trees of named settings, the common ground of .mdl and .slx files.
use super::tree::Elem;
use super::*;

pub(super) fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| c == '[' || c == ']' || c == ',' || c == ';' || c.is_whitespace()).filter_map(|x| x.parse().ok()).filter(|x: &f64| x.is_finite()).collect()
}
/// Entries that belong to the file, not to the block; they are worked out when saving.
const LAYOUT: [&str; 13] = ["BlockType", "Name", "Position", "SID", "Ports", "SourceBlock", "SourceType", "BlockMirror", "BlockRotation", "Orientation", "LibraryVersion", "SFBlockType", "ContentPreviewEnabled"];
/// Notes on what reading left out.
#[derive(Default)]
pub struct Notes {
    /// Blocks that stay as placeholders.
    pub unknown: Vec<String>,
}
/// Reads the diagram of a subsystem that is kept in another part of the file.
pub(super) type Fetch<'a> = &'a dyn Fn(&str) -> Option<Elem>;

struct Reading<'a> {
    fetch: Fetch<'a>,
    /// Default settings by block type, where the file gives any.
    defaults: BTreeMap<String, Vec<(String, String)>>,
    notes: Notes,
}
impl Reading<'_> {
    fn block(&mut self, b: &Elem, depth: usize) -> R<Block> {
        let kind = b.get("BlockType").unwrap_or("");
        let name = b.get("Name").unwrap_or(kind).to_string();
        let inner = b.first("InstanceData");
        let mut values: Vec<(&str, &str)> = b.values().chain(inner.into_iter().flat_map(|d| d.values())).collect();
        values.extend(b.attrs.iter().map(|a| (a.0.as_str(), a.1.as_str())));
        let get = |k: &str| values.iter().find(|v| v.0 == k).map(|v| v.1);
        let source = get("SourceBlock");
        let own = |s: &str| phys::kind_at(s).is_some() || SOURCES.iter().any(|x| plain_name(x.1) == plain_name(s));
        let builtin = |s: &str| {
            let first = s.split('/').next().unwrap_or("");
            own(s) || ["simulink", "built-in", "slpidlib", "simulink3", "simulink_extras"].contains(&first) || first.starts_with("simulink")
        };
        let func = match get("SFBlockType") {
            Some("MATLAB Function" | "Embedded MATLAB") => Some("MATLABFunction"),
            Some("Chart" | "State Transition Table" | "Truth Table") => Some("Chart"),
            // As older versions mark charts and functions; which one it is, the machine tells.
            _ if kind == "SubSystem" && get("MaskType") == Some("Stateflow") => Some("Chart"),
            _ => None,
        };
        let found = match (kind, func) {
            (_, Some(k)) => spec(k),
            ("Reference", _) => source.filter(|s| builtin(s)).and_then(find_spec),
            ("SimscapeBlock", _) => get("SourceFile").or(get("ComponentPath")).and_then(phys::component).and_then(spec),
            (k, _) => spec(k).or_else(|| LIBRARY.iter().find(|s| plain(s.kind) == plain(k) && !k.is_empty())),
        };
        let nested = b.first("System").map(|s| match s.attr("Ref") {
            Some(r) => (self.fetch)(r).unwrap_or_default(),
            None => s.clone(),
        });
        let mut n = match found {
            Some(f) => {
                let mut n = Block::new(f);
                n.params.clear();
                if let (Some(s), "SubSystem") = (source, f.kind) {
                    // Library subsystems such as "Enabled Subsystem" come with their contents.
                    n = from_library(s).unwrap_or(n);
                }
                n
            }
            None => Block::bare("", if kind.is_empty() { "Unknown" } else { kind }, (40.0, 30.0)),
        };
        if found.is_none() {
            // A block of the user's own library is resolved once the model is loaded.
            match source.filter(|s| kind == "Reference" && s.contains('/')) {
                Some(s) => n.link = Some(plain_name(s)),
                None => self.notes.unknown.push(format!("{} ({})", plain_name(&name), source.unwrap_or(kind))),
            }
        }
        n.name = name;
        if let Some(x) = nested.as_ref().filter(|_| func.is_none()) {
            n.sub = Some(self.system(x, depth + 1)?);
        }
        if let [l, t, r, d] = numbers(get("Position").unwrap_or(""))[..] {
            // A picture needs some size.
            n.pos = [l, t, r.max(l + 2.0), d.max(t + 2.0)];
        }
        n.flip = get("BlockMirror") == Some("on");
        n.rot = match numbers(get("BlockRotation").unwrap_or(""))[..] {
            [a] => (a / 90.0).round().rem_euclid(4.0) as u8,
            _ => 0,
        };
        match get("Orientation") {
            Some("left") => (n.flip, n.rot) = (true, 0),
            Some("down") => n.rot = 1,
            Some("up") => (n.rot, n.flip) = (3, false),
            _ => {}
        }
        // Turning clockwise by the file's reckoning leaves the inputs on top.
        if n.rot == 2 && n.flip {
            (n.flip, n.rot) = (false, 0);
        }
        if let Some(p) = get("Ports") {
            let p = numbers(p);
            n.given = Some((p.first().map_or(0, |x| *x as usize).min(1000), p.get(1).map_or(0, |x| *x as usize).min(1000)));
            let c = |k: usize| p.get(k).map_or(0, |x| *x as usize).min(1000);
            n.given_conns = Some((c(5), c(6)));
        }
        // The newest files count ports in an element of their own.
        if let Some(p) = b.first("PortCounts") {
            let c = |k: &str| p.attr(k).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(1000);
            n.given = Some((c("in"), c("out")));
            n.given_conns = Some((c("lconn"), c("rconn")));
        }
        // Where the settings tell the ports, a second source would only disagree.
        if spec(&n.kind).is_some() && !["S-Function", "M-S-Function", "ModelReference", "MATLABSystem", "Chart"].contains(&n.kind.as_str()) {
            (n.given, n.given_conns) = (None, None);
        }
        n.sid = get("SID").map(String::from);
        if let Some(d) = self.defaults.get(kind) {
            for q in spec(&n.kind).map_or(&[][..], |s| s.params) {
                if let Some(v) = d.iter().find(|v| v.0 == q.name).filter(|v| v.1 != q.default && get(q.name).is_none()) {
                    n.set(q.name, &v.1);
                }
            }
        }
        let mut mask = b.first("Mask").map(Mask::from_xml);
        for (k, v) in values.iter().filter(|v| !LAYOUT.contains(&v.0)) {
            if mask::CLASSIC.contains(k) {
                if *k == "Mask" {
                    mask.get_or_insert_with(Mask::new);
                } else if !matches!(*k, "MaskPrompts" | "MaskValues" | "MaskStyles") {
                    mask.get_or_insert_with(Mask::new).set(k, &[v.to_string()]);
                }
            } else {
                let k = &phys::renamed(&n.kind, k);
                n.set(k, choice(&n.kind, k, v));
            }
        }
        // Values of a masked block's parameters stand among its own.
        if let (Some(m), true) = (&mut mask, n.link.is_none()) {
            let old = std::mem::take(&mut n.params);
            for (k, v) in old {
                match m.param_mut(&k) {
                    Some(p) if inner.is_some_and(|d| d.get(&k).is_some()) => p.value = v,
                    _ => n.params.push((k, v)),
                }
            }
        }
        n.mask = mask.filter(|_| n.kind != "Chart" || get("MaskType") != Some("Stateflow")).map(Box::new);
        n.extra = b.kids.iter().filter(|k| !["P", "InstanceData", "System", "Mask", "PortProperties", "PortCounts"].contains(&k.name.as_str())).cloned().collect();
        if let (Some("Chart"), Some(x)) = (func, &nested) {
            // The blocks inside tell which port belongs to which name.
            let mut v: Vec<(f64, &str)> = x.all("Block").filter(|b| matches!(b.get("BlockType"), Some("Inport" | "Outport"))).map(|b| (b.get("Port").and_then(|p| p.trim().parse().ok()).unwrap_or(1.0), b.get("Name").unwrap_or(""))).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Subsystems that its functions call, and its atomic subcharts.
            let mut s = self.system(x, depth + 1)?;
            (s.lines, s.notes) = (vec![], vec![]);
            s.blocks.retain(|_, b| ["SubSystem", "Chart"].contains(&b.kind.as_str()) || b.link.is_some());
            s.clean();
            n.sub = (!s.blocks.is_empty()).then_some(s);
            n.set(slx::PORTS, &v.iter().map(|v| v.1).collect::<Vec<_>>().join(","));
        }
        // Older files put a function's or chart's text in a part of its own; `slx` and `mdl` fill it in.
        Ok(n)
    }
    fn system(&mut self, s: &Elem, depth: usize) -> R<System> {
        let mut o = System::default();
        if depth > 100 {
            return err("Subsystems are nested too deeply.");
        }
        let mut sids: BTreeMap<&str, u32> = BTreeMap::new();
        let mut names: BTreeMap<String, u32> = BTreeMap::new();
        for (i, b) in s.all("Block").enumerate() {
            let id = i as u32 + 1;
            let n = self.block(b, depth)?;
            if let Some(s) = b.get("SID") {
                sids.insert(s, id);
            }
            names.entry(plain_name(&n.name)).or_insert(id);
            // Logging is set on the block's ports.
            for p in b.all("PortProperties").flat_map(|p| p.all("Port")).chain(b.all("Port")) {
                let k = p.get("PortNumber").or(p.get("Index")).and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).max(1) - 1;
                let g = Signal { name: p.get("Name").unwrap_or("").into(), log: p.get("DataLogging") == Some("on") };
                if g.log || !g.name.is_empty() {
                    o.signals.insert((id, k), g);
                }
            }
            o.blocks.insert(id, n);
        }
        let find = |s: &str| names.get(&plain_name(s)).copied();
        for l in s.all("Line") {
            // `5#out:1`, or a block name and a port number.
            let end = |e: &Elem, k: &str| -> Option<(u32, String)> {
                if let Some(v) = e.get(k) {
                    let (sid, port) = v.rsplit_once('#')?;
                    return Some((*sids.get(sid)?, port.rsplit(':').next()?.to_string()));
                }
                Some((find(e.get(&format!("{k}Block"))?)?, e.get(&format!("{k}Port")).unwrap_or("1").to_string()))
            };
            // Physical lines join ports named `LConn1`, or `5#lconn:1`.
            let pin = |e: &Elem, k: &str| -> Option<Pin> {
                let (id, port) = match e.get(k) {
                    Some(v) => v.rsplit_once('#').and_then(|(s, p)| Some((*sids.get(s)?, p.replace(':', ""))))?,
                    None => (find(e.get(&format!("{k}Block"))?)?, e.get(&format!("{k}Port"))?.to_string()),
                };
                phys::wire::port_name(&port).map(|(right, n)| (id, right, n))
            };
            let mut ends: Vec<Pin> = vec![];
            l.walk(&mut |x| ends.extend(["Src", "Dst"].iter().filter_map(|k| pin(x, k))));
            if let Some((a, rest)) = ends.split_first() {
                o.wires.extend(rest.iter().filter(|b| *b != a).map(|b| Wire { a: *a, b: *b }));
                if pin(l, "Src") == Some(*a) {
                    let start = o.blocks[&a.0].conn_at(a.1, a.2);
                    let mut todo = vec![(l, vec![[start.0, start.1]])];
                    while let Some((x, mut path)) = todo.pop() {
                        follow(x, &mut path);
                        if let Some(b) = pin(x, "Dst") {
                            let r = corners(&path, o.blocks[&b.0].conn_at(b.1, b.2));
                            if !r.is_empty() {
                                o.bends.insert((*a, b), r);
                            }
                        }
                        todo.extend(x.all("Branch").map(|b| (b, path.clone())));
                    }
                }
                continue;
            }
            let Some((from, port)) = end(l, "Src") else { continue };
            let from = (from, if port.eq_ignore_ascii_case("state") { 1 } else { port.parse::<usize>().unwrap_or(1).max(1) - 1 });
            if let Some(n) = l.get("Name").filter(|n| !n.is_empty()) {
                o.signals.entry(from).or_default().name = n.into();
            }
            let start = o.blocks[&from.0].out_at(from.1);
            let mut todo = vec![(l, vec![[start.0, start.1]])];
            while let Some((x, mut path)) = todo.pop() {
                follow(x, &mut path);
                if let Some((to, port)) = end(x, "Dst") {
                    let b = &o.blocks[&to];
                    let to_port = match port.parse::<usize>() {
                        Ok(p) => p.max(1) - 1,
                        // The text of a chart is not there yet.
                        Err(_) if b.kind == "Chart" => b.given.map_or(0, |g| g.0),
                        Err(_) => b.ports().0 + b.controls().iter().position(|c| c.eq_ignore_ascii_case(&port)).unwrap_or(0),
                    };
                    if !o.lines.iter().any(|l| l.to == (to, to_port)) {
                        o.lines.push(Line { from, to: (to, to_port) });
                        let r = corners(&path, b.in_at(to_port));
                        if !r.is_empty() {
                            o.routes.insert((to, to_port), r);
                        }
                    }
                }
                let from = todo.len();
                todo.extend(x.all("Branch").map(|b| (b, path.clone())));
                todo[from..].reverse();
            }
        }
        for a in s.all("Annotation") {
            let p = numbers(a.get("Position").unwrap_or(""));
            let text = a.get("Name").or(a.get("Text")).unwrap_or("");
            let text = if text.trim_start().starts_with("<!DOCTYPE") { strip_tags(text) } else { text.into() };
            let area = a.get("AnnotationType").or(a.get("Type")) == Some("area_annotation");
            let (w, h) = extent(&text);
            let pos = match p[..] {
                [l, t, r, b] => [l, t, r.max(l), b.max(t)],
                [x, y] => [x, y, x + w, y + h],
                _ => continue,
            };
            o.notes.push(Note { text, pos, area });
        }
        o.clean();
        Ok(o)
    }
}
/// Room that text takes on the canvas, roughly.
pub fn extent(t: &str) -> (f64, f64) {
    (t.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * 6.0 + 8.0, t.lines().count().max(1) as f64 * 14.0)
}
/// The text of formatted notes.
fn strip_tags(s: &str) -> String {
    let body = s.find("<body").map_or(s, |i| &s[i..]);
    let mut o = String::new();
    let mut tag = String::new();
    let mut inside = false;
    for c in body.chars() {
        match c {
            '<' => (inside, tag) = (true, String::new()),
            '>' if inside => {
                inside = false;
                if (tag.starts_with("/p") || tag.starts_with("br")) && !o.is_empty() {
                    o.push('\n');
                }
            }
            c if inside => tag.push(c),
            '\n' => {}
            c => o.push(c),
        }
    }
    o.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&nbsp;", " ").replace("&amp;", "&").trim().into()
}
/// Add the points of a line, written as steps.
fn follow(x: &Elem, path: &mut Vec<[f64; 2]>) {
    for d in numbers(x.get("Points").unwrap_or("")).chunks_exact(2) {
        let p = path[path.len() - 1];
        path.push([p[0] + d[0], p[1] + d[1]]);
    }
}
/// Corners between the ends of a line; none when the line is straight or has one plain step.
fn corners(path: &[[f64; 2]], end: (f64, f64)) -> Vec<[f64; 2]> {
    let mut v: Vec<[f64; 2]> = path[1..].to_vec();
    if v.last().is_some_and(|p| (p[0] - end.0).abs() < 1.0 && (p[1] - end.1).abs() < 1.0) {
        v.pop();
    }
    v
}
/// Settings that other versions of the format write in another way.
fn choice<'a>(kind: &str, k: &str, v: &'a str) -> &'a str {
    let Some(p) = param(kind, k).filter(|p| !p.choices.is_empty() && !p.open()) else { return v };
    if let Some(c) = p.choices.iter().find(|c| c.eq_ignore_ascii_case(v)) {
        return c;
    }
    match (k, v) {
        ("Operator", "1/u") => "reciprocal",
        ("Operator", "u^2") => "square",
        ("SaveFormat", "StructureWithTime") => "Structure With Time",
        ("LookUpMeth" | "ExtrapMethod" | "InterpMethod", _) if v.contains("Clip") => "Clip",
        _ => v,
    }
}

/// Build a model from its tree. `fetch` finds subsystems kept in other parts of the file.
pub(super) fn model(m: &Elem, config: &[&Elem], fetch: Fetch) -> R<(Model, Notes)> {
    let sys = match m.first("System") {
        Some(s) => match s.attr("Ref") {
            Some(r) => fetch(r).ok_or_else(|| crate::value::MError::new("", format!("The file has no part named '{r}'.")))?,
            None => s.clone(),
        },
        None => return err("The model has no diagram."),
    };
    let mut o = Model::new(m.get("Name").or(sys.get("Name")).unwrap_or("untitled"));
    o.library = m.name == "Library";
    let mut defaults = BTreeMap::new();
    for b in m.first("BlockParameterDefaults").into_iter().flat_map(|d| d.all("Block")) {
        if let Some(k) = b.get("BlockType") {
            defaults.insert(k.to_string(), b.values().filter(|v| v.0 != "BlockType").map(|(k, v)| (k.to_string(), v.to_string())).collect());
        }
    }
    let mut r = Reading { fetch, defaults, notes: Notes::default() };
    o.root = r.system(&sys, 0)?;
    // Newer files keep the settings in nested configuration sections.
    fn settings(s: &Elem, o: &mut Model) {
        for (k, v) in s.values().chain(s.attrs.iter().map(|a| (a.0.as_str(), a.1.as_str()))) {
            if let Some(p) = CONFIG.iter().find(|p| p.name == k) {
                if !(p.name == "Description" && s.name != "Model") {
                    let v = match (k, v) {
                        ("ZeroCrossControl", "DisableAll") => "off",
                        ("ZeroCrossControl", "UseLocalSettings" | "EnableAll") => "on",
                        _ => v,
                    };
                    o.set(k, v);
                }
            }
        }
        for x in s.kids.iter().filter(|x| !["P", "System", "Block"].contains(&x.name.as_str()) && !x.name.ends_with("Defaults")) {
            settings(x, o);
        }
    }
    settings(m, &mut o);
    config.iter().for_each(|c| settings(c, &mut o));
    // What a simulation needs must be something this program knows.
    if o.get("Solver") == Some("FixedStepAuto") {
        o.set("Solver", "ode3");
    }
    if o.get("Solver") == Some("VariableStepAuto") {
        o.set("Solver", "ode45");
    }
    o.config.retain(|(k, v)| CONFIG.iter().any(|p| p.name == k && p.default != v));
    o.dirty = false;
    Ok((o, r.notes))
}

// ---- writing ----

pub(super) struct Writing {
    pub next: u32,
    pub used: std::collections::BTreeSet<String>,
    /// Write what Simulink itself expects: references with instance data, and numbered lines.
    pub slx: bool,
    /// Functions and charts met on the way: number, path, block.
    pub charts: Vec<(String, String, Block)>,
}
fn round(v: f64) -> String {
    v.round().to_string()
}
impl Writing {
    pub fn new(slx: bool) -> Writing {
        Writing { next: 1, used: Default::default(), slx, charts: vec![] }
    }
    fn sid(&mut self, b: &Block) -> String {
        if let Some(s) = &b.sid {
            if self.used.insert(s.clone()) {
                return s.clone();
            }
        }
        loop {
            let s = self.next.to_string();
            self.next += 1;
            if self.used.insert(s.clone()) {
                return s;
            }
        }
    }
    fn block(&mut self, b: &Block, path: &str, signals: &[(usize, &Signal)], sid: &str) -> Elem {
        let source = SOURCES.iter().find(|s| s.0 == b.kind);
        let part = phys::part(&b.kind).filter(|p| p.kind != "PMIOPort");
        let reference = b.link.as_deref().or(source.filter(|_| b.link.is_none()).map(|s| s.1)).or(part.map(|p| p.lib));
        // The text format keeps functions in a way of our own.
        let func = self.slx && b.kind == "MATLABFunction" || b.kind == "Chart" && !slx::separate(b);
        let kind = if reference.is_some() { "Reference" } else if func || self.slx && b.kind == "Chart" { "SubSystem" } else { &b.kind };
        let mut e = Elem::new("Block").with("BlockType", kind).with("Name", &b.name).with("SID", sid);
        let (i, o) = b.ports();
        let c = b.controls();
        // Inputs, outputs, enable, trigger, state, left and right connections, action, reset.
        let has = |k: &str| c.contains(&k) as u8;
        let ports = [i, o, has("Enable") as usize, has("Trigger") as usize, 0, b.conns().0, b.conns().1, has("Ifaction") as usize, has("Reset") as usize];
        let last = ports.iter().rposition(|p| *p > 0).map_or(0, |p| p + 1).max(2);
        if !(b.kind == "Integrator" || b.kind == "Inport" || b.kind == "Outport") {
            e.put("Ports", &format!("[{}]", ports[..last].iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ")));
        } else if b.kind == "Integrator" {
            e.put("Ports", &if o == 2 { format!("[{i}, 1, 0, 0, 1]") } else { format!("[{i}, 1]") });
        }
        e.put("Position", &format!("[{}]", b.pos.map(round).join(", ")));
        if b.rot > 0 {
            e.put("BlockRotation", &(b.rot as u32 * 90).to_string());
        }
        if b.flip {
            e.put("BlockMirror", "on");
        }
        if let Some(s) = reference {
            e.put("SourceBlock", s);
            e.put("SourceType", source.map(|s| s.2).or(part.and_then(|p| p.lib.rsplit('/').next())).map_or(b.get("SourceType").to_string(), |s| s.replace("\n", " ")).as_str());
        }
        let own = spec(&b.kind).map_or(&[][..], |s| s.params);
        let mine = |k: &str| own.iter().any(|p| p.name == k);
        let mut data = Elem::new("InstanceData");
        if func || self.slx && b.kind == "Chart" {
            for (k, v) in [("ErrorFcn", "Stateflow.Translate.translate"), ("PermitHierarchicalResolution", "ExplicitOnly"), ("TreatAsAtomicUnit", "on"), ("RTWSystemCode", "Auto"), ("SFBlockType", if b.kind == "Chart" { super::chart::form(b.get("Chart")).block() } else { "MATLAB Function" })] {
                e.put(k, v);
            }
            self.charts.push((sid.into(), path.into(), b.clone()));
        } else {
            for (k, v) in b.params.iter().filter(|(k, _)| !mine(k)) {
                e.put(k, v);
            }
            // Every setting is written: defaults differ between versions.
            for q in own {
                let v = b.get(q.name);
                let hidden = q.name.starts_with("Breakpoints") && q.name.ends_with(|c: char| c.is_ascii_digit()) && q.name.ends_with(|c: char| c.to_digit(10).unwrap_or(0) as usize > i);
                if hidden || v == q.default && (!self.slx || v.is_empty()) && phys::part(&b.kind).is_none() {
                    continue;
                }
                if reference.is_some() && self.slx { &mut data } else { &mut e }.put(q.name, v);
            }
        }
        if let Some(m) = &b.mask {
            if self.slx {
                if b.link.is_some() {
                    m.params.iter().for_each(|p| data.put(&p.name, &p.value));
                } else {
                    e.kids.push(m.to_xml());
                }
            } else {
                for k in ["MaskType", "MaskDescription", "MaskHelp", "MaskPromptString", "MaskStyleString", "MaskVariables", "MaskValueString", "MaskInitialization", "MaskDisplay"] {
                    if let Some(v) = m.get(k).filter(|v| !v.is_empty()) {
                        e.put(k, &v);
                    }
                }
                e.put("Mask", "on");
                if !m.frame {
                    e.put("MaskIconFrame", "off");
                }
            }
        }
        if !data.kids.is_empty() {
            e.kids.push(data);
        }
        if !signals.is_empty() {
            let mut p = Elem::new("PortProperties");
            for (k, g) in signals {
                let mut x = Elem::new("Port").with("Type", "out").with("Index", &(k + 1).to_string());
                if !self.slx {
                    x = Elem::new("Port");
                    x.put("PortNumber", &(k + 1).to_string());
                }
                if !g.name.is_empty() {
                    x.put("Name", &g.name);
                }
                if g.log {
                    x.put("DataLogging", "on");
                }
                p.kids.push(x);
            }
            if self.slx { e.kids.push(p) } else { e.kids.extend(p.kids) }
        }
        e.kids.extend(b.extra.iter().filter(|x| self.slx || x.name != "Port").cloned());
        if let Some(s) = b.sub.as_ref().filter(|_| b.link.is_none() && b.kind != "Chart") {
            e.kids.push(self.system(s, &b.name, path));
        } else if func && !self.slx || b.kind == "Chart" && b.sub.is_some() && b.link.is_none() {
            let n = self.charts.len();
            e.kids.push(self.system(&slx::inside(b, n, sid), &b.name, path));
        }
        e
    }
    pub fn system(&mut self, s: &System, name: &str, path: &str) -> Elem {
        let mut e = Elem::new("System");
        if !self.slx {
            e.put("Name", name);
        }
        let mut sids = BTreeMap::new();
        for (id, b) in &s.blocks {
            let sid = self.sid(b);
            let g: Vec<(usize, &Signal)> = s.signals.iter().filter(|g| g.0 .0 == *id && g.1.log).map(|g| (g.0 .1, g.1)).collect();
            let x = self.block(b, &format!("{path}/{}", b.name.replace('/', "//")), &g, &sid);
            e.kids.push(x);
            sids.insert(*id, sid);
        }
        // One entry for each output, with a branch for each input it feeds.
        let mut from: Vec<(u32, usize)> = s.lines.iter().map(|l| l.from).collect();
        from.sort();
        from.dedup();
        for f in from {
            let Some(a) = s.blocks.get(&f.0) else { continue };
            let mut l = Elem::new("Line");
            if let Some(n) = s.signals.get(&f).map(|g| &g.name).filter(|n| !n.is_empty()) {
                l.put("Name", n);
            }
            let port = if a.kind == "Integrator" && f.1 == 1 { "state".into() } else { (f.1 + 1).to_string() };
            if self.slx {
                l.put("Src", &format!("{}#out:{port}", sids[&f.0]));
            } else {
                l.put("SrcBlock", &a.name);
                l.put("SrcPort", &port);
            }
            let start = a.out_at(f.1);
            let ends: Vec<Elem> = s.lines.iter().filter(|l| l.from == f).filter_map(|l| {
                let b = s.blocks.get(&l.to.0)?;
                let mut x = Elem::new("Branch");
                if let Some(r) = s.routes.get(&l.to) {
                    x.put("Points", &points(start, r));
                }
                let port = l.to.1.checked_sub(b.ports().0).and_then(|i| b.controls().get(i).map(|c| c.to_lowercase()));
                if self.slx {
                    x.put("Dst", &format!("{}#{}", sids[&l.to.0], port.unwrap_or(format!("in:{}", l.to.1 + 1))));
                } else {
                    x.put("DstBlock", &b.name);
                    x.put("DstPort", &port.unwrap_or((l.to.1 + 1).to_string()));
                }
                Some(x)
            }).collect();
            if ends.len() == 1 {
                l.kids.extend(ends.into_iter().next().unwrap().kids);
            } else {
                l.kids.extend(ends);
            }
            e.kids.push(l);
        }
        // Every point where physical lines meet becomes one line with branches.
        let mut done = std::collections::BTreeSet::new();
        for w in &s.wires {
            let all = s.joined(w.a);
            if all.iter().any(|p| !s.blocks.contains_key(&p.0)) || !done.insert(*all.first().unwrap()) {
                continue;
            }
            let hub = *all.iter().max_by_key(|p| s.wires.iter().filter(|w| w.has(**p)).count()).unwrap();
            let put = |x: &mut Elem, k: &str, p: Pin| {
                if self.slx {
                    x.put(k, &format!("{}#{}conn:{}", sids[&p.0], if p.1 { 'r' } else { 'l' }, p.2 + 1));
                } else {
                    x.put(&format!("{k}Block"), &s.blocks[&p.0].name);
                    x.put(&format!("{k}Port"), &phys::wire::port_text(p.1, p.2));
                }
            };
            let mut l = Elem::new("Line");
            l.put("LineType", "Connection");
            put(&mut l, "Src", hub);
            let rest: Vec<Pin> = all.into_iter().filter(|p| *p != hub).collect();
            // Lines that ran by way of another port still pass there.
            let start = s.blocks[&hub.0].conn_at(hub.1, hub.2);
            let bent = |x: &mut Elem, p: Pin| {
                let r = s.way(hub, p);
                if !r.is_empty() {
                    x.put("Points", &points(start, &r));
                }
            };
            if let [p] = rest[..] {
                bent(&mut l, p);
                put(&mut l, "Dst", p);
            } else {
                for p in rest {
                    let mut x = Elem::new("Branch");
                    bent(&mut x, p);
                    put(&mut x, "Dst", p);
                    l.kids.push(x);
                }
            }
            e.kids.push(l);
        }
        for n in &s.notes {
            let mut a = Elem::new("Annotation");
            a.put("Name", &n.text);
            a.put("Position", &format!("[{}]", n.pos.map(round).join(", ")));
            if n.area {
                a.put("AnnotationType", "area_annotation");
            }
            e.kids.push(a);
        }
        e
    }
}
/// Corners as steps from where a line starts.
fn points(start: (f64, f64), r: &[[f64; 2]]) -> String {
    let mut p = [start.0, start.1];
    let d: Vec<String> = r.iter().map(|q| {
        let t = format!("{}, {}", tidy(q[0] - p[0]), tidy(q[1] - p[1]));
        p = *q;
        t
    }).collect();
    format!("[{}]", d.join("; "))
}
/// A difference without the noise of floating point.
fn tidy(v: f64) -> f64 {
    let v = (v * 1000.0).round() / 1000.0;
    if v == 0.0 { 0.0 } else { v }
}
