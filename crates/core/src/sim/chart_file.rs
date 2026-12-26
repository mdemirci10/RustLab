//! State charts as Simulink files hold them: a tree of numbered states, junctions,
//! transitions, data and events, in XML (.slx) or as a flat list (.mdl).
//!
//! There was no Simulink to compare with: names and values follow what is known of such files.
use super::chart::{label, Form, word, Chart, Data, Kind, Scope, State, Tells, Trans};
use super::chart_code::{tokens, Tok, T};
use super::store::numbers;
use super::tree::Elem;
use std::collections::BTreeMap;

const SCOPES: [(&str, Scope); 12] = [
    ("INPUT_DATA", Scope::Input), ("OUTPUT_DATA", Scope::Output), ("LOCAL_DATA", Scope::Local), ("CONSTANT_DATA", Scope::Constant), ("PARAMETER_DATA", Scope::Parameter), ("TEMPORARY_DATA", Scope::Temp),
    ("FUNCTION_INPUT_DATA", Scope::Input), ("FUNCTION_OUTPUT_DATA", Scope::Output), ("INPUT_EVENT", Scope::EventIn), ("LOCAL_EVENT", Scope::EventLocal), ("OUTPUT_EVENT", Scope::EventOut),
    ("DATA_STORE_MEMORY_DATA", Scope::Store),
];
const EDGES: [(&str, &str); 4] = [("RISING_EDGE_EVENT", "rising"), ("FALLING_EDGE_EVENT", "falling"), ("EITHER_EDGE_EVENT", "either"), ("FUNCTION_CALL_EVENT", "call")];
const TYPES: [(&str, &str); 9] = [("SF_DOUBLE_TYPE", "double"), ("SF_SINGLE_TYPE", "single"), ("SF_INT8_TYPE", "int8"), ("SF_INT16_TYPE", "int16"), ("SF_INT32_TYPE", "int32"), ("SF_UINT8_TYPE", "uint8"), ("SF_UINT16_TYPE", "uint16"), ("SF_UINT32_TYPE", "uint32"), ("SF_BOOLEAN_TYPE", "boolean")];
/// What a chart is made of; other elements in its tree are kept but not understood.
const OWN: [&str; 5] = ["state", "junction", "transition", "data", "event"];

fn yes(e: &Elem, k: &str) -> bool {
    matches!(e.get(k).map(str::trim), Some("1" | "on" | "true"))
}
fn has(e: &Elem, k: &str, v: &str) -> bool {
    e.get(k).is_some_and(|x| x.contains(v))
}
fn number(e: &Elem) -> &str {
    e.get("SSID").or(e.get("id")).unwrap_or("")
}
/// The things inside an element, whether or not `Children` holds them.
fn inside(e: &Elem) -> impl Iterator<Item = &Elem> {
    e.kids.iter().filter(|k| k.name == "Children").flat_map(|k| &k.kids).chain(e.kids.iter().filter(|k| OWN.contains(&k.name.as_str())))
}
fn point(e: Option<&Elem>) -> Option<[f64; 2]> {
    let v = numbers(e?.get("intersection")?);
    (v.len() >= 6 && v[4].is_finite() && v[5].is_finite()).then(|| [v[4], v[5]])
}

struct Reader<'a> {
    o: Chart,
    /// Numbers in the file and what they became.
    ids: Vec<(String, usize)>,
    trans: Vec<(&'a Elem, Option<usize>)>,
    active: Vec<(usize, &'a str)>,
}
impl<'a> Reader<'a> {
    fn free(&self, up: Option<usize>, n: String) -> String {
        let used = |n: &str| self.o.states.iter().any(|s| s.parent == up && s.name == n);
        if used(&n) { (1..).map(|i| format!("{n}_{i}")).find(|n| !used(n)).unwrap() } else { n }
    }
    fn below(&mut self, e: &'a Elem, up: Option<usize>, depth: usize) {
        let mut v: Vec<&Elem> = inside(e).collect();
        if self.o.is_parallel(up) {
            // Without a number, the higher and then the more left state comes first.
            let key = |e: &Elem| {
                let p = numbers(e.get("position").unwrap_or(""));
                (e.get("executionOrder").and_then(|v| v.trim().parse::<f64>().ok()).unwrap_or(1e9), p.get(1).copied().unwrap_or(0.0), p.first().copied().unwrap_or(0.0))
            };
            v.sort_by(|a, b| if a.name == "state" && b.name == "state" { let (a, b) = (key(a), key(b)); a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2)) } else { (a.name != "state").cmp(&(b.name != "state")) });
        }
        for k in v {
            let num = number(k).to_string();
            let id = num.parse().unwrap_or(0);
            match k.name.as_str() {
                // Old files keep notes among the states.
                "state" if depth < 40 && !k.first("noteBox").is_some_and(|n| yes(n, "isNoteBox")) => {
                    let mut s = State { parent: up, id, parallel: has(k, "decomposition", "SET_STATE"), sub: has(k, "superState", "SUBCHART"), ..Default::default() };
                    let l = k.get("labelString").unwrap_or("").trim_start();
                    let eml = k.first("eml").filter(|e| yes(e, "isEML") || e.get("script").is_some());
                    if has(k, "type", "FUNC_STATE") {
                        s.head = l.lines().next().unwrap_or("").trim().trim_end_matches(';').into();
                        s.name = super::chart::head(&s.head).map(|h| h.0).unwrap_or(format!("f{num}"));
                        let table = k.first("truthTable").filter(|t| yes(t, "isTruthTable") || t.get("predicateArray").is_some());
                        if super::chart::head(&s.head).is_none() {
                            s.head = s.name.clone();
                        }
                        s.kind = if table.is_some() { Kind::Table } else if eml.is_some() { Kind::Matlab } else { Kind::Flow };
                        let mut code = table.map(rules).or(eml.map(|e| e.get("script").unwrap_or("").to_string())).unwrap_or_default();
                        if k.first("simulink").is_some_and(|e| yes(e, "isSimulinkFcn")) {
                            s.kind = Kind::Diagram;
                            code.clear();
                        }
                        if !code.is_empty() && !code.ends_with('\n') {
                            code.push('\n');
                        }
                        s.code = code;
                    } else {
                        if has(k, "type", "GROUP_STATE") {
                            s.kind = Kind::Box;
                        }
                        let (n, body) = l.split_once(['\n', '/']).unwrap_or((l, ""));
                        let n = n.trim();
                        s.name = if word(n) { n.into() } else { format!("s{num}") };
                        if s.kind == Kind::State {
                            s.read_actions(body);
                        }
                    }
                    s.atom = !s.kind.func() && k.first("simulink").is_some_and(|e| yes(e, "isComponent"));
                    if s.atom {
                        s.map = k.first("simulink").and_then(|e| e.get("mappingInfo")).map(maps).unwrap_or_default();
                    }
                    if s.kind == Kind::State && !s.atom && k.first("simulink").and_then(|e| e.get("blockName")).is_some_and(|n| !n.trim().is_empty()) {
                        // Refused when it is entered; the file keeps what it has.
                        s.entry = "error('Stateflow:simulinkState', 'States that hold a Simulink diagram are not supported.');".into();
                    }
                    s.name = self.free(up, s.name);
                    if let [x, y, w, h] = numbers(k.get("position").unwrap_or(""))[..] {
                        s.pos = Some([x, y, w.max(10.0), h.max(10.0)]);
                    }
                    let i = self.o.states.len();
                    self.o.states.push(s);
                    self.ids.push((num, i));
                    if !self.o.states[i].atom {
                        self.below(k, Some(i), depth + 1);
                    }
                    self.o.complete(i);
                }
                "junction" => {
                    let p = numbers(k.get("position").unwrap_or(""));
                    let pos = if p.len() >= 2 { Some([p[0] - 7.0, p[1] - 7.0, 14.0, 14.0]) } else { None };
                    self.ids.push((num.clone(), self.o.states.len()));
                    let name = self.free(up, format!("j{num}"));
                    self.o.states.push(State { name, parent: up, kind: if has(k, "type", "HISTORY") { Kind::History } else { Kind::Junction }, pos, id, ..Default::default() });
                }
                "transition" => self.trans.push((k, up)),
                "data" | "event" => {
                    let kind = k.get("scope").unwrap_or("");
                    let scope = SCOPES.iter().find(|s| s.0 == kind).map_or(if k.name == "event" { Scope::EventLocal } else { Scope::Local }, |s| s.1);
                    // Only the chart and functions have ports.
                    let port = matches!(scope, Scope::Input | Scope::Output | Scope::EventIn);
                    let scope = if port && up.is_some_and(|u| scope == Scope::EventIn || !self.o.states[u].kind.func()) { if scope.event() { Scope::EventLocal } else { Scope::Local } } else { scope };
                    let name = k.get("name").unwrap_or("").to_string();
                    if !word(&name) || self.o.data.iter().any(|d| d.owner == up && d.name == name) {
                        continue;
                    }
                    let mut d = Data { owner: up, id, ..Data::new(&name, scope, "") };
                    if scope.event() {
                        let edge = EDGES.iter().find(|e| k.get("trigger") == Some(e.0)).map_or("rising", |e| e.1);
                        d.init = match scope {
                            Scope::EventLocal => "local",
                            Scope::EventOut if edge == "call" => "output",
                            Scope::EventOut => "output either",
                            _ => edge,
                        }.into();
                        self.o.data.push(d);
                        continue;
                    }
                    let mut init = "";
                    k.walk(&mut |e| if init.is_empty() { init = e.get("initialValue").unwrap_or("") });
                    d.init = init.trim().replace('\n', " ");
                    let props = k.first("props");
                    if let Some(a) = props.and_then(|p| p.first("array")) {
                        d.size = a.get("size").unwrap_or("").trim().replace('\n', " ");
                        if d.size == "-1" {
                            d.size.clear();
                        }
                        d.first = a.get("firstIndex").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                    }
                    let old = props.and_then(|p| p.first("type")).filter(|t| !has(t, "method", "INHERIT")).and_then(|t| t.get("primitive"));
                    d.ty = match k.get("dataType") {
                        Some(t) if t.trim_start().starts_with("Inherit") => String::new(),
                        Some(t) => t.trim().replace('\'', ""),
                        None => old.and_then(|o| TYPES.iter().find(|t| t.0 == o)).map_or(String::new(), |t| t.1.into()),
                    };
                    if kind.starts_with("IMPORTED") {
                        // Refused with a clear message when the chart is built.
                        d.ty = kind.to_lowercase().trim_end_matches("_data").replace('_', " ");
                    }
                    d.continuous = has(k, "updateMethod", "CONTINUOUS");
                    if let Some(s) = k.first("outputState") {
                        d.tells = tells(s);
                        if let Some(s) = s.get("SSID").filter(|s| *s != "0") {
                            self.active.push((self.o.data.len(), s));
                        }
                    }
                    self.o.data.push(d);
                }
                _ => {}
            }
        }
    }
    fn end<'e>(&self, e: &'e Elem, k: &str) -> Option<&'e str> {
        // The number 0 stands for no state.
        e.first(k).and_then(|s| s.get("SSID").or(s.get("id"))).filter(|i| !["", "0"].contains(i))
    }
    fn find(&self, n: &str) -> Option<usize> {
        self.ids.iter().find(|x| x.0 == n).map(|x| x.1)
    }
}
/// `a = x; b = y(2)`: what names inside an atomic subchart stand for.
fn maps(s: &str) -> Vec<(String, String)> {
    s.split(';').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).filter(|(a, b)| word(a) && !b.is_empty()).collect()
}
/// What an output for the active state tells.
fn tells(e: &Elem) -> Tells {
    let m = e.get("monitoringMode").unwrap_or("").to_lowercase();
    if m.contains("child") { Tells::Child } else if m.contains("leaf") { Tells::Leaf } else { Tells::Own }
}
/// A chart read from a Simulink file.
pub fn import(c: &Elem) -> Chart {
    let mut r = Reader { o: Chart::default(), ids: vec![], trans: vec![], active: vec![] };
    r.o.parallel = has(c, "decomposition", "SET_CHART");
    r.o.c = c.get("actionLanguage").map(str::trim) != Some("2");
    r.o.initialize = yes(c, "executeAtInitialization");
    r.o.continuous = has(c, "updateMethod", "CONTINUOUS");
    r.below(c, None, 0);
    // Without numbers: labels with more in them first, then clockwise from the top of the source.
    let rank = |e: &Elem| -> (f64, f64, f64) {
        if let Some(n) = e.get("executionOrder").and_then(|v| v.trim().parse::<f64>().ok()).filter(|n| *n > 0.0) {
            return (n, 0.0, 0.0);
        }
        let (ev, cond, ..) = label(e.get("labelString").unwrap_or("").trim_start_matches('?')).unwrap_or_default();
        let kind = match (ev.is_empty(), cond.is_empty()) {
            (false, false) => 0.0,
            (false, true) => 1.0,
            (true, false) => 2.0,
            _ => 3.0,
        };
        let turn = point(e.first("src")).zip(r.end(e, "src").and_then(|i| r.find(i))).map_or(0.0, |(p, s)| {
            let q = r.o.states[s].pos.unwrap_or_default();
            let (x, y) = ((p[0] - q[0]) / q[2].max(1.0) - 0.5, (p[1] - q[1]) / q[3].max(1.0) - 0.5);
            x.atan2(-y).rem_euclid(std::f64::consts::TAU)
        });
        (1e9, kind, turn)
    };
    let mut t: Vec<((f64, f64, f64), &Elem, Option<usize>)> = r.trans.iter().map(|(e, up)| (rank(e), *e, *up)).collect();
    t.sort_by(|a, b| a.0 .0.total_cmp(&b.0 .0).then(a.0 .1.total_cmp(&b.0 .1)).then(a.0 .2.total_cmp(&b.0 .2)));
    for (_, e, parent) in t {
        let Some(to) = r.end(e, "dst").and_then(|i| r.find(i)) else { continue };
        let from = match r.end(e, "src").map(|i| r.find(i)) {
            Some(None) => continue,
            f => f.flatten(),
        };
        let round = |i: usize, k: Kind| r.o.states[i].kind == k;
        if [to].into_iter().chain(from).any(|i| r.o.states[i].kind.func() || round(i, Kind::Box)) || from.is_some_and(|f| round(f, Kind::History)) {
            continue;
        }
        let pts = match (point(e.first("src")), numbers(e.get("midPoint").unwrap_or("")).get(..2), point(e.first("dst"))) {
            (Some(a), Some(m), Some(b)) => Some([a[0], a[1], m[0], m[1], b[0], b[1]]),
            _ => None,
        };
        let l = e.get("labelString").unwrap_or("").trim();
        r.o.trans.push(Trans { from, to, parent, label: if l == "?" { String::new() } else { l.into() }, pts, id: number(e).parse().unwrap_or(0), stop: false });
    }
    for (d, s) in std::mem::take(&mut r.active) {
        r.o.data[d].active = r.find(s);
    }
    // Places in the file are measured from the sheet; ours from the state around.
    let mut o = r.o;
    let raw: Vec<Option<[f64; 4]>> = o.states.iter().map(|s| s.pos).collect();
    let zero = |up: Option<usize>, o: &Chart| up.filter(|u| !o.states[*u].sub).and_then(|u| raw[u]).map_or([0.0; 2], |p| [p[0], p[1]]);
    for i in 0..o.states.len() {
        let z = zero(o.states[i].parent, &o);
        if let Some(p) = &mut o.states[i].pos {
            (p[0], p[1]) = (p[0] - z[0], p[1] - z[1]);
        }
    }
    for k in 0..o.trans.len() {
        let z = zero(o.trans[k].parent, &o);
        if let Some(p) = &mut o.trans[k].pts {
            p.iter_mut().enumerate().for_each(|(i, v)| *v -= z[i % 2]);
        }
    }
    o.form = match c.get("type").unwrap_or("") {
        t if t.contains("TRUTH_TABLE") => Form::Truth,
        t if t.contains("TRANSITION_TABLE") || c.get("tag") == Some(Form::States.block()) => Form::States,
        _ => Form::Diagram,
    };
    if Chart::parse(&o.to_text()).is_err() {
        // What does not fit into a table is shown as a chart.
        o.form = Form::Diagram;
    }
    o
}
/// How a chart looks after it went through the text that blocks hold.
pub fn settled(c: &Chart) -> Chart {
    Chart::parse(&c.to_text()).unwrap_or_else(|_| c.clone())
}

// ---- truth tables ----

fn cells(s: &str) -> Vec<Vec<String>> {
    let Ok(v) = tokens(s, false) else { return vec![] };
    let v: Vec<Tok> = v.into_iter().filter(|t| t.t != T::Line).collect();
    let (Some(a), Some(b)) = (v.iter().position(|t| t.is("{")), v.iter().rposition(|t| t.is("}"))) else { return vec![] };
    if a >= b {
        return vec![];
    }
    super::chart_code::split(&v[a + 1..b], |t| t.is(";")).into_iter().map(|r| r.iter().filter_map(|t| if let T::Text(s) = &t.t { Some(s[1..s.len() - 1].replace("''", "'").replace("\\n", "\n")) } else { None }).collect()).filter(|r: &Vec<String>| !r.is_empty()).collect()
}
/// The two arrays of a truth table as the lines our language has for it.
fn rules(t: &Elem) -> String {
    let (p, a) = (cells(t.get("predicateArray").unwrap_or("")), cells(t.get("actionArray").unwrap_or("")));
    let flat = |s: &str| {
        // A label in front of a condition is only a name.
        let s = s.trim();
        let s = s.split_once(':').filter(|x| word(x.0.trim())).map_or(s, |x| x.1);
        s.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut o = String::new();
    let n = p.len();
    for (i, r) in p.iter().enumerate() {
        let v = r.get(2..).unwrap_or(&[]);
        if i + 1 < n {
            o += &format!("{} : {}\n", flat(r.get(1).map_or("", |s| s)), v.iter().map(|s| s.trim()).collect::<Vec<_>>().join(" "));
        } else {
            o += &format!("actions : {}\n", v.iter().map(|s| s.split([',', ';', ' ']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" "));
        }
    }
    for (i, r) in a.iter().enumerate() {
        let s = r.get(1).map_or("", |s| s).trim();
        let (k, code) = s.split_once(':').filter(|x| word(x.0.trim())).map_or(((i + 1).to_string(), s), |x| (x.0.trim().to_string(), x.1.trim()));
        o += &format!("{k} : {code}\n");
    }
    o
}
fn arrays(code: &str) -> (String, String) {
    let q = |s: &str| format!("'{}'", s.trim().replace('\'', "''").replace('\n', "\\n"));
    let (mut p, mut a, mut done) = (vec![], vec![], false);
    for l in code.lines().filter(|l| !l.trim().is_empty()) {
        let cut = if done { l.split_once(':').filter(|x| x.0.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) } else { l.rsplit_once(':') };
        match cut {
            Some((k, v)) if !done && k.trim().eq_ignore_ascii_case("actions") => {
                p.push(format!("{{'','',{}}}", v.split_whitespace().map(|x| q(&x.replace('+', ","))).collect::<Vec<_>>().join(",")));
                done = true;
            }
            Some((k, v)) if !done => p.push(format!("{{'',{},{}}}", q(k), v.chars().filter(|c| !c.is_whitespace()).map(|c| q(&c.to_string())).collect::<Vec<_>>().join(","))),
            Some((k, v)) => a.push(if word(k.trim()) { format!("{}:\n{}", k.trim(), v.trim()) } else { v.trim().to_string() }),
            None => if let Some(x) = a.last_mut() { *x += &format!("\n{}", l.trim()) },
        }
    }
    let rows = |v: Vec<String>| format!("{{{}}}", v.iter().map(|r| r[1..r.len() - 1].to_string()).collect::<Vec<_>>().join(";"));
    (rows(p), rows(a.iter().map(|s| format!("{{'',{}}}", q(s))).collect()))
}

// ---- writing ----

/// Change a setting where it stands, or add it.
fn put(e: &mut Elem, k: &str, v: &str) {
    if let Some(a) = e.attrs.iter_mut().find(|a| a.0 == k) {
        a.1 = v.into();
    } else if let Some(p) = e.kids.iter_mut().find(|p| p.name == "P" && p.attr("Name") == Some(k)) {
        p.text = v.into();
    } else {
        // Settings stand before what is inside.
        let at = e.kids.iter().position(|k| k.name == "Children").unwrap_or(e.kids.len());
        e.kids.insert(at, Elem::value(k, v));
    }
}
fn drop(e: &mut Elem, k: &str) {
    e.attrs.retain(|a| a.0 != k);
    e.kids.retain(|p| !(p.name == "P" && p.attr("Name") == Some(k)));
}
fn part<'a>(e: &'a mut Elem, k: &str) -> &'a mut Elem {
    let i = e.kids.iter().position(|x| x.name == k).unwrap_or_else(|| {
        let at = e.kids.iter().position(|k| k.name == "Children").unwrap_or(e.kids.len());
        e.kids.insert(at, Elem::new(k));
        at
    });
    &mut e.kids[i]
}
fn list(v: &[f64]) -> String {
    let f = |v: &f64| {
        let v = (v * 1e4).round() / 1e4;
        if v == 0.0 { "0".into() } else { v.to_string() }
    };
    format!("[{}]", v.iter().map(f).collect::<Vec<_>>().join(" "))
}
/// The name and actions of a state in one text.
pub(super) fn label_of(s: &State) -> String {
    if s.kind.func() {
        return s.head.clone();
    }
    std::iter::once(s.name.clone()).chain(s.actions().into_iter().map(|(k, c)| format!("{k}: {}", c.trim()))).collect::<Vec<_>>().join("\n")
}
/// How a line meets a box: side (clockwise from the top), its outward normal, how far along, and the point.
fn meets(r: [f64; 4], round: bool, p: [f64; 2]) -> String {
    let (x, y) = ((p[0] - r[0]) / r[2].max(1e-9), (p[1] - r[1]) / r[3].max(1e-9));
    if round {
        let (dx, dy) = (x - 0.5, y - 0.5);
        let n = dx.hypot(dy).max(1e-9);
        return list(&[0.0, dx / n, dy / n, -1.0, p[0], p[1], 0.0, 0.0]);
    }
    let (side, nx, ny, t) = [(1.0, 0.0, -1.0, x, y.abs()), (2.0, 1.0, 0.0, y, (1.0 - x).abs()), (3.0, 0.0, 1.0, 1.0 - x, (1.0 - y).abs()), (4.0, -1.0, 0.0, 1.0 - y, x.abs())].into_iter().min_by(|a, b| a.4.total_cmp(&b.4)).map(|s| (s.0, s.1, s.2, s.3)).unwrap();
    list(&[side, nx, ny, t.clamp(0.0, 1.0), p[0], p[1], 0.0, 0.0])
}
/// The chart as an element for the file. What `old` had and this program does not know stays.
/// `period` is the sample time of the block, where it has one. Also returns the names of
/// junctions by their numbers, for which the file has no place.
pub fn export(c: &Chart, old: Option<&Elem>, name: &str, id: usize, period: Option<&str>) -> (Elem, Vec<(u32, String)>) {
    let mut c = c.clone();
    c.layout();
    let was = old.map(|o| {
        let mut w = settled(&import(o));
        w.layout();
        w
    });
    let (mut c, was) = (c.bare(), was.unwrap_or_default().bare());
    let mut known: BTreeMap<(&str, &str), &Elem> = BTreeMap::new();
    let mut top = 0u32;
    if let Some(o) = old {
        top = o.get("ssIdHighWaterMark").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        o.walk(&mut |e| {
            // Notes and other things not known here have numbers, too.
            top = top.max(e.attr("SSID").and_then(|v| v.parse().ok()).unwrap_or(0));
            if OWN.contains(&e.name.as_str()) {
                top = top.max(number(e).parse().unwrap_or(0));
                known.insert((e.name.as_str(), number(e)), e);
            }
        });
    }
    // Numbers are unique among everything in the chart.
    let mut used = std::collections::BTreeSet::new();
    let all = c.states.iter_mut().map(|s| &mut s.id).chain(c.trans.iter_mut().map(|t| &mut t.id)).chain(c.data.iter_mut().map(|d| &mut d.id));
    let mut all: Vec<&mut u32> = all.collect();
    top = all.iter().map(|i| **i).fold(top, u32::max);
    for i in &mut all {
        if **i == 0 || !used.insert(**i) {
            top = top.saturating_add(1);
            **i = top;
            used.insert(top);
        }
    }
    let mut e = old.cloned().unwrap_or_else(|| {
        let mut e = Elem::new("chart").with("id", &id.to_string());
        for (k, v) in [("name", name), ("windowPosition", "[200 200 700 500]"), ("viewLimits", "[0 700 0 500]"), ("zoomFactor", "1"), ("chartFileNumber", "1"), ("disableImplicitCasting", "1"), ("saturateOnIntegerOverflow", "1"), ("supportVariableSizing", "1")] {
            e.put(k, v);
        }
        e
    });
    put(&mut e, "name", name);
    if old.is_none() || c.parallel != was.parallel {
        put(&mut e, "decomposition", if c.parallel { "SET_CHART" } else { "CLUSTER_CHART" });
    }
    if old.is_none() || c.c != was.c {
        // C is the older language and needs no mark.
        if c.c { drop(&mut e, "actionLanguage") } else { put(&mut e, "actionLanguage", "2") }
    }
    match c.form {
        Form::Truth => put(&mut e, "type", "TRUTH_TABLE_CHART"),
        // To others it is a chart: how files mark such a table is not known.
        Form::States if was.form != c.form => put(&mut e, "tag", c.form.block()),
        Form::Diagram if was.form != c.form => ["type", "tag"].iter().for_each(|k| drop(&mut e, k)),
        _ => {}
    }
    if c.initialize != was.initialize {
        put(&mut e, "executeAtInitialization", if c.initialize { "1" } else { "0" });
    }
    put(&mut e, "userSpecifiedStateTransitionExecutionOrder", "1");
    match (c.continuous, period) {
        (true, _) => put(&mut e, "updateMethod", "CONTINUOUS_UPDATE"),
        (_, Some(p)) => {
            put(&mut e, "updateMethod", "DISCRETE_UPDATE");
            put(&mut e, "sampleTime", p);
        }
        _ if has(&e, "updateMethod", "CONTINUOUS") || has(&e, "updateMethod", "DISCRETE") => {
            put(&mut e, "updateMethod", "INHERITED_UPDATE");
            drop(&mut e, "sampleTime");
        }
        _ => {}
    }
    put(&mut e, "ssIdHighWaterMark", &top.to_string());
    let w = Writer { c: &c, was: &was, known: &known };
    w.children(&mut e, None);
    let names = c.states.iter().filter(|s| s.kind.round() && s.name != format!("j{}", s.id)).map(|s| (s.id, s.name.clone())).collect();
    (e, names)
}
struct Writer<'a> {
    c: &'a Chart,
    was: &'a Chart,
    known: &'a BTreeMap<(&'a str, &'a str), &'a Elem>,
}
impl Writer<'_> {
    fn old(&self, kind: &str, id: u32) -> Option<Elem> {
        self.known.get(&(kind, id.to_string().as_str())).map(|e| (*e).clone())
    }
    fn children(&self, e: &mut Elem, up: Option<usize>) {
        let mut v: Vec<Elem> = self.c.kids(up).map(|i| self.state(i)).collect();
        v.extend((0..self.c.trans.len()).filter(|k| self.c.trans[*k].parent == up).map(|k| self.trans(k)));
        v.extend(self.c.data.iter().filter(|d| d.owner == up).map(|d| self.data(d)));
        // What is not understood stays in its place at the end.
        v.extend(e.kids.iter().filter(|k| k.name == "Children").flat_map(|k| &k.kids).filter(|k| !OWN.contains(&k.name.as_str()) || k.first("noteBox").is_some_and(|n| yes(n, "isNoteBox"))).cloned());
        e.kids.retain(|k| k.name != "Children" && !OWN.contains(&k.name.as_str()));
        if !v.is_empty() {
            let mut k = Elem::new("Children");
            k.kids = v;
            e.kids.push(k);
        }
    }
    fn state(&self, i: usize) -> Elem {
        let s = &self.c.states[i];
        let kind = if s.kind.round() { "junction" } else { "state" };
        let old = self.old(kind, s.id);
        let b = old.as_ref().and_then(|_| self.was.states.iter().position(|x| x.id == s.id && x.kind == s.kind));
        let before = b.map(|b| &self.was.states[b]);
        let mut e = old.unwrap_or_else(|| Elem::new(kind).with("SSID", &s.id.to_string()));
        let r = self.c.rect(i);
        let moved = b.is_none_or(|b| self.was.rect(b).iter().zip(&r).any(|(a, b)| (a - b).abs() > 0.02));
        if s.kind.round() {
            if moved {
                put(&mut e, "position", &list(&[r[0] + 7.0, r[1] + 7.0, 7.0]));
            }
            if before.is_none() {
                put(&mut e, "type", if s.kind == Kind::History { "HISTORY_JUNCTION" } else { "CONNECTIVE_JUNCTION" });
            }
            return e;
        }
        if before.is_none_or(|b| label_of(b) != label_of(s)) {
            put(&mut e, "labelString", &label_of(s));
        }
        if moved {
            put(&mut e, "position", &list(&r));
        }
        if before.is_none() {
            put(&mut e, "fontSize", "12");
        }
        let and = s.kind == Kind::State && self.c.is_parallel(s.parent);
        put(&mut e, "type", match s.kind {
            Kind::Box => "GROUP_STATE",
            k if k.func() => "FUNC_STATE",
            _ if and => "AND_STATE",
            _ => "OR_STATE",
        });
        put(&mut e, "decomposition", if s.parallel { "SET_STATE" } else { "CLUSTER_STATE" });
        if and {
            let n = self.c.kids(s.parent).filter(|k| self.c.states[*k].kind == Kind::State).position(|k| k == i).unwrap() + 1;
            put(&mut e, "executionOrder", &n.to_string());
        } else {
            drop(&mut e, "executionOrder");
        }
        if s.sub != before.is_some_and(|b| b.sub) {
            if s.sub { put(&mut e, "superState", "SUBCHART") } else { drop(&mut e, "superState") }
        }
        if before.is_none_or(|b| b.code != s.code) {
            match s.kind {
                Kind::Matlab => {
                    let x = part(&mut e, "eml");
                    put(x, "isEML", "1");
                    put(x, "script", &s.code);
                }
                Kind::Table => {
                    let (p, a) = arrays(&s.code);
                    let x = part(&mut e, "truthTable");
                    put(x, "isTruthTable", "1");
                    put(x, "predicateArray", &p);
                    put(x, "actionArray", &a);
                }
                _ => {}
            }
        }
        if s.atom || s.kind == Kind::Diagram {
            let x = part(&mut e, "simulink");
            put(x, if s.atom { "isComponent" } else { "isSimulinkFcn" }, "1");
            put(x, "blockName", &self.c.path(i));
            if before.map_or(!s.map.is_empty(), |b| b.map != s.map) {
                put(x, "mappingInfo", &s.map.iter().map(|(a, b)| format!("{a} = {b}")).collect::<Vec<_>>().join("; "));
            }
        }
        self.children(&mut e, Some(i));
        e
    }
    fn trans(&self, k: usize) -> Elem {
        let t = &self.c.trans[k];
        let old = self.old("transition", t.id);
        let b = old.as_ref().and_then(|_| self.was.trans.iter().position(|x| x.id == t.id));
        let mut e = old.unwrap_or_else(|| Elem::new("transition").with("SSID", &t.id.to_string()));
        if b.is_none_or(|b| self.was.trans[b].label.trim() != t.label.trim()) {
            put(&mut e, "labelString", &t.label);
        }
        let p = self.c.curve(k);
        let ends = |c: &Chart, t: &Trans| (t.from.map(|f| c.states[f].id), c.states[t.to].id);
        let moved = b.is_none_or(|b| ends(self.was, &self.was.trans[b]) != ends(self.c, t) || self.was.curve(b).iter().flatten().zip(p.iter().flatten()).any(|(a, b)| (a - b).abs() > 0.02));
        if moved {
            put(&mut e, "labelPosition", &list(&[p[1][0] + 4.0, p[1][1] - 14.0, 8.0 + 6.0 * t.label.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64, 14.0]));
            let src = part(&mut e, "src");
            match t.from {
                Some(f) => {
                    put(src, "SSID", &self.c.states[f].id.to_string());
                    put(src, "intersection", &meets(self.c.rect(f), self.c.states[f].kind.round(), p[0]));
                }
                None => {
                    drop(src, "SSID");
                    put(src, "intersection", &list(&[0.0, 0.0, 1.0, -1.0, p[0][0], p[0][1], 0.0, 0.0]));
                }
            }
            let dst = part(&mut e, "dst");
            put(dst, "SSID", &self.c.states[t.to].id.to_string());
            put(dst, "intersection", &meets(self.c.rect(t.to), self.c.states[t.to].kind.round(), p[2]));
            put(&mut e, "midPoint", &list(&p[1]));
        }
        if b.is_none() {
            put(&mut e, "fontSize", "12");
            put(&mut e, "drawStyle", "SMART");
        }
        put(&mut e, "executionOrder", &(self.c.group(k).iter().position(|x| *x == k).unwrap() + 1).to_string());
        e
    }
    fn data(&self, d: &Data) -> Elem {
        let kind = if d.scope.event() { "event" } else { "data" };
        let old = self.old(kind, d.id);
        let before = old.as_ref().and_then(|_| self.was.data.iter().find(|x| x.id == d.id));
        let mut e = old.unwrap_or_else(|| Elem::new(kind).with("SSID", &d.id.to_string()).with("name", &d.name));
        put(&mut e, "name", &d.name);
        let new = before.is_none();
        let changed = |f: fn(&Data) -> &str| before.is_none_or(|b| f(b) != f(d));
        let func = d.owner.is_some_and(|o| self.c.states[o].kind.func());
        if before.is_none_or(|b| b.scope != d.scope) {
            let v = SCOPES.iter().rev().filter(|s| s.1 == d.scope).find(|s| s.0.starts_with("FUNCTION") == (func && matches!(d.scope, Scope::Input | Scope::Output))).unwrap().0;
            put(&mut e, "scope", v);
        }
        if d.scope.event() {
            if changed(|d| &d.init) && d.scope != Scope::EventLocal {
                let edge = match d.init.as_str() {
                    "output" | "call" => "call",
                    "output either" => "either",
                    "" => "rising",
                    v => v,
                };
                put(&mut e, "trigger", EDGES.iter().find(|x| x.1 == edge).unwrap().0);
            }
            return e;
        }
        if new || changed(|d| &d.size) || changed(|d| &d.ty) || changed(|d| &d.init) || before.is_some_and(|b| b.first != d.first) {
            // Inputs take their size from the signal unless one is given.
            let size = match d.size.as_str() {
                "" if d.scope == Scope::Input => "-1".into(),
                s if s.contains(',') && !s.contains('[') => format!("[{s}]"),
                s => s.to_string(),
            };
            let p = part(&mut e, "props");
            let a = part(p, "array");
            if new || size != a.get("size").unwrap_or("") {
                put(a, "size", &size);
            }
            if d.first != 0 || a.get("firstIndex").is_some() {
                put(a, "firstIndex", &d.first.to_string());
            }
            if new || changed(|d| &d.ty) {
                let t = part(p, "type");
                let known = TYPES.iter().find(|t| t.1 == d.ty);
                put(t, "method", match d.ty.trim() {
                    "" => "SF_INHERITED_TYPE",
                    _ if known.is_some() => "SF_BUILT_IN_TYPE",
                    t if t.starts_with("Enum:") => "SF_ENUM_TYPE",
                    t if t.starts_with("Bus:") => "SF_STRUCT_TYPE",
                    _ => "SF_FIXPT_TYPE",
                });
                put(t, "primitive", known.map_or("SF_DOUBLE_TYPE", |t| t.0));
            }
            if new {
                put(p, "complexity", "SF_COMPLEX_NO");
            }
            if if new { !d.init.is_empty() } else { changed(|d| &d.init) } {
                drop_init(&mut e);
                put(part(&mut e, "props"), "initialValue", &d.init);
            }
            if new || changed(|d| &d.ty) {
                put(&mut e, "dataType", if d.ty.is_empty() { "Inherit: Same as Simulink" } else { &d.ty });
            }
        }
        if d.continuous != before.is_some_and(|b| b.continuous) {
            put(&mut e, "updateMethod", if d.continuous { "CONTINUOUS_UPDATE" } else { "DISCRETE_UPDATE" });
        }
        if d.told() {
            let o = part(&mut e, "outputState");
            put(o, "SSID", &d.active.map_or(0, |a| self.c.states[a].id).to_string());
            if tells(o) != d.tells {
                put(o, "monitoringMode", ["SelfActivity", "ChildActivity", "LeafStateActivity"][d.tells as usize]);
            }
        }
        e
    }
}
/// The initial value may stand at more than one place; only one is written.
fn drop_init(e: &mut Elem) {
    drop(e, "initialValue");
    e.kids.iter_mut().filter(|k| k.name != "P").for_each(drop_init);
}

// ---- the flat list of .mdl files ----

/// Links between things in the text format, which our tree does not need.
const LINKS: [&str; 17] = ["id", "ssIdNumber", "treeNode", "linkNode", "chart", "machine", "subviewer", "viewObj", "subviewS", "firstTransition", "firstJunction", "firstData", "firstEvent", "firstTarget", "firstInstance", "SSID", "dataLimits"];
/// The text format lists charts, states and data side by side; put each below its parent.
pub fn linked(s: &Elem) -> Elem {
    fn parent(e: &Elem) -> Option<&str> {
        e.get("treeNode").or(e.get("linkNode"))?.trim_start_matches('[').split([' ', ',']).next()
    }
    let all: Vec<&Elem> = s.kids.iter().filter(|k| k.get("id").is_some()).collect();
    // Within a chart, things are known by numbers of their own; old files have none.
    let mut ssid: BTreeMap<&str, String> = BTreeMap::new();
    for x in &all {
        ssid.insert(x.get("id").unwrap(), x.get("ssIdNumber").or(x.get("id")).unwrap().to_string());
    }
    let mut kids: BTreeMap<&str, Vec<&Elem>> = BTreeMap::new();
    for x in &all {
        if let Some(p) = parent(x) {
            kids.entry(p).or_default().push(x);
        }
    }
    fn below(e: &Elem, kids: &BTreeMap<&str, Vec<&Elem>>, ssid: &BTreeMap<&str, String>, depth: usize) -> Elem {
        let mut o = e.clone();
        let id = e.get("id").unwrap_or("");
        let chart = e.name == "chart";
        o.kids.retain(|k| !(k.name == "P" && k.attr("Name").is_some_and(|n| LINKS.contains(&n))));
        o.attrs.insert(0, if chart { ("id".into(), id.into()) } else { ("SSID".into(), ssid.get(id).cloned().unwrap_or_default()) });
        for x in o.kids.iter_mut().filter(|x| ["src", "dst", "outputState"].contains(&x.name.as_str())) {
            if let Some(i) = x.get("id").map(String::from) {
                drop(x, "id");
                if let Some(s) = ssid.get(i.as_str()) {
                    x.kids.insert(0, Elem::value("SSID", s));
                }
            }
        }
        if let Some(v) = kids.get(id).filter(|_| depth < 50) {
            let mut c = Elem::new("Children");
            c.kids = v.iter().filter(|k| k.name != "chart").map(|k| below(k, kids, ssid, depth + 1)).collect();
            o.kids.push(c);
        }
        o
    }
    let mut c = Elem::new("Children");
    c.kids = all.iter().filter(|x| x.name == "chart").map(|x| below(x, &kids, &ssid, 0)).collect();
    let mut m = Elem::new("machine").with("id", all.iter().find(|x| x.name == "machine").and_then(|m| m.get("id")).unwrap_or("1"));
    m.kids.push(c);
    let mut o = Elem::new("Stateflow");
    o.kids.push(m);
    o.kids.extend(s.all("instance").map(|i| {
        let mut e = Elem::new("instance");
        for k in ["id", "machine", "name", "chart"] {
            if let Some(v) = i.get(k) {
                e.attrs.push((k.into(), v.into()));
            }
        }
        e
    }));
    o
}
/// The other way: number everything through and link it as the text format does.
pub fn flat(s: &Elem, model: &str) -> Elem {
    struct Flat {
        next: usize,
        out: Vec<Elem>,
    }
    /// Parent, first child, neighbour before and after.
    fn node(p: usize, child: Option<usize>, prev: usize, next: usize) -> String {
        match child {
            Some(c) => format!("[{p} {c} {prev} {next}]"),
            None => format!("[{p} {prev} {next}]"),
        }
    }
    impl Flat {
        fn number(&mut self, e: &Elem, ids: &mut BTreeMap<String, usize>) {
            for k in inside(e) {
                ids.insert(number(k).into(), self.next);
                self.next += 1;
                self.number(k, ids);
            }
        }
        fn put(&mut self, e: &Elem, me: usize, chart: usize, up: usize, near: (usize, usize), ids: &BTreeMap<String, usize>) {
            let mut o = Elem::new(&e.name);
            o.put("id", &me.to_string());
            if e.name != "chart" {
                o.put("ssIdNumber", number(e));
            }
            let kids: Vec<&Elem> = inside(e).collect();
            let of = |names: &[&str]| -> Vec<usize> { kids.iter().filter(|k| names.contains(&k.name.as_str())).map(|k| ids[number(k)]).collect() };
            let mut own = e.clone();
            own.kids.retain(|k| k.name != "Children" && !OWN.contains(&k.name.as_str()));
            for x in own.kids.iter_mut().filter(|x| ["src", "dst", "outputState"].contains(&x.name.as_str())) {
                let i = x.get("SSID").and_then(|s| ids.get(s)).copied();
                drop(x, "SSID");
                if let Some(i) = i {
                    x.kids.insert(0, Elem::value("id", &i.to_string()));
                }
            }
            for (k, v) in own.attrs.iter().filter(|a| !["id", "SSID"].contains(&a.0.as_str())) {
                o.put(k, v);
            }
            o.kids.extend(own.kids);
            let states = of(&["state"]);
            if e.name == "chart" || e.name == "state" {
                o.put("treeNode", &node(up, Some(states.first().copied().unwrap_or(0)), near.0, near.1));
                for (n, k) in [("firstTransition", "transition"), ("firstJunction", "junction"), ("firstData", "data"), ("firstEvent", "event")] {
                    if let Some(i) = of(&[k]).first() {
                        o.put(n, &i.to_string());
                    }
                }
            } else {
                o.put("linkNode", &node(up, None, near.0, near.1));
            }
            if e.name == "data" || e.name == "event" || e.name == "chart" {
                o.put("machine", "1");
            } else {
                o.put("chart", &chart.to_string());
                o.put("subviewer", &chart.to_string());
            }
            self.out.push(o);
            // Things that are not known here follow the others.
            let mut kinds = OWN.to_vec();
            for k in &kids {
                if !kinds.contains(&k.name.as_str()) {
                    kinds.push(&k.name);
                }
            }
            for kind in kinds {
                let v: Vec<&&Elem> = kids.iter().filter(|k| k.name == kind).collect();
                for (i, k) in v.iter().enumerate() {
                    let id = |j: Option<usize>| j.and_then(|j| v.get(j)).map_or(0, |k| ids[number(k)]);
                    self.put(k, ids[number(k)], chart, me, (id(i.checked_sub(1)), id(Some(i + 1))), ids);
                }
            }
        }
    }
    let mut f = Flat { next: 2, out: vec![] };
    let mut m = Elem::new("machine");
    for (k, v) in [("id", "1"), ("name", model), ("isLibrary", "0"), ("sfVersion", "76014001")] {
        m.put(k, v);
    }
    f.out.push(m);
    let mut charts = vec![];
    s.walk(&mut |e| if e.name == "chart" { charts.push(e) });
    let mut made = vec![];
    for c in charts {
        let me = f.next;
        f.next += 1;
        let mut ids = BTreeMap::new();
        f.number(c, &mut ids);
        f.put(c, me, me, 0, (0, 0), &ids);
        made.push((me, c.get("name").unwrap_or("").to_string()));
    }
    let mut t = Elem::new("target");
    for (k, v) in [("id", f.next.to_string().as_str()), ("name", "sfun"), ("machine", "1"), ("linkNode", "[1 0 0]")] {
        t.put(k, v);
    }
    let first = f.next;
    f.out[0].put("firstTarget", &first.to_string());
    f.out.push(t);
    for (k, (c, n)) in made.iter().enumerate() {
        let mut i = Elem::new("instance");
        for (k, v) in [("id", (first + 1 + k).to_string()), ("name", n.clone()), ("machine", "1".into()), ("chart", c.to_string())] {
            i.put(k, &v);
        }
        f.out.push(i);
    }
    let mut o = Elem::new("Stateflow");
    o.kids = f.out;
    o
}
#[cfg(test)]
mod tests {
    use super::super::{slx, tree, zip};
    use super::*;
    use crate::interp::{Host, Interp};
    const ROOT: &str = include_str!("../../tests/fixtures/charts/root.xml");
    const INNER: &str = include_str!("../../tests/fixtures/charts/system_2.xml");
    const CHART: &str = include_str!("../../tests/fixtures/charts/chart_18.xml");
    const OLD: &str = include_str!("../../tests/fixtures/charts/old.mdl");
    const DIAGRAM: &str = r##"<?xml version="1.0" encoding="utf-8"?><ModelInformation Version="1.0"><Model><P Name="Solver">FixedStepDiscrete</P><P Name="FixedStep">1</P><P Name="StopTime">5</P><System Ref="system_root"/></Model></ModelInformation>"##;

    struct Quiet;
    impl Host for Quiet {
        fn write(&mut self, _: &str) {}
    }
    /// The parts of a file whose charts stand in one part, in a folder that a part refers to, or in the folder alone.
    fn file(layout: usize) -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<(String, String)> = [
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default ContentType="application/vnd.openxmlformats-package.relationships+xml" Extension="rels"/><Default ContentType="application/vnd.mathworks.simulink.mdl+xml" Extension="xml"/></Types>"#),
            ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="b" Type="http://schemas.mathworks.com/simulink/2010/relationships/blockDiagram" Target="simulink/blockdiagram.xml"/></Relationships>"#),
            ("simulink/blockdiagram.xml", DIAGRAM),
            ("simulink/systems/system_root.xml", ROOT),
            ("simulink/systems/system_2.xml", INNER),
        ].into_iter().map(|(n, d)| (n.to_string(), d.to_string())).collect();
        let body = CHART.split_once("?>").unwrap().1;
        let machine = |c: &str| format!(r#"<machine id="17"><P Name="isLibrary">0</P><Children><target id="90" name="sfun"/>{c}</Children></machine>"#);
        let whole = |m: &str| format!(r#"<?xml version="1.0" encoding="utf-8"?><Stateflow>{m}<instance id="91"><P Name="machine">17</P><P Name="name">Con&#xA;troller</P><P Name="chart">18</P></instance></Stateflow>"#);
        match layout {
            0 => v.push(("simulink/stateflow.xml".into(), whole(&machine(body)))),
            1 => {
                v.push(("simulink/stateflow.xml".into(), whole(r#"<machine Ref="machine"/>"#)));
                v.push(("simulink/stateflow/machine.xml".into(), machine(r#"<chart Ref="chart_18"/>"#)));
                v.push(("simulink/stateflow/chart_18.xml".into(), CHART.into()));
            }
            _ => v.push(("simulink/stateflow/chart_18.xml".into(), CHART.into())),
        }
        v.into_iter().map(|(n, d)| (n, d.into_bytes())).collect()
    }
    fn chart_of(d: &[u8]) -> Elem {
        let p = zip::read(d).unwrap();
        let mut o = None;
        tree::xml(&p.iter().find(|p| p.0 == slx::MACHINE).unwrap().1).unwrap().walk(&mut |e| if e.name == "chart" { o = Some(e.clone()) });
        o.unwrap()
    }
    fn part_of(e: &Elem, id: &str) -> Elem {
        let mut o = None;
        e.walk(&mut |e| if e.get("SSID") == Some(id) && OWN.contains(&e.name.as_str()) { o = Some(e.clone()) });
        o.unwrap_or_else(|| panic!("no {id}"))
    }
    /// Run the model `m` from file `f` with the signal `u`, after some commands.
    fn run(it: &mut Interp, f: &std::path::Path, more: &str, u: &str, y: &str) {
        let src = format!("uu = [0:5; {u}]'; load_system('{}'); m = bdroot; {more}; set_param(m, 'SaveFormat', 'Array'); o = sim(m); assert(isequal(o.yout', {y}), mat2str(o.yout'));", f.display());
        it.run(&src).unwrap_or_else(|e| panic!("{more}: {}", e.report()));
    }
    const U: &str = "0 1 1 1 -1 0";
    /// By hand: 3n + 10n + 100 or 200, with n counting the times that On was entered.
    const Y: &str = "[0 113 113 113 213 213]";
    #[test]
    fn states_with_diagrams_are_refused() {
        let x = r#"<chart id="1"><Children><state SSID="1"><P Name="labelString">A</P><P Name="type">OR_STATE</P><simulink><P Name="blockName">A</P><P Name="other">7</P></simulink></state></Children></chart>"#;
        let e = tree::xml(x.as_bytes()).unwrap();
        let c = import(&e);
        assert!(c.states[0].entry.contains("not supported"));
        // Written again, it is what it was.
        let o = part_of(&export(&c, Some(&e), "c", 1, None).0, "1");
        assert_eq!((o.get("labelString"), o.first("simulink").and_then(|s| s.get("other"))), (Some("A"), Some("7")));
    }
    #[test]
    fn charts_of_slx_files() {
        let dir = std::env::temp_dir().join(format!("rustlab_charts_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for layout in 0..3 {
            let mut it = Interp::new(Box::new(Quiet));
            let f = dir.join(format!("c{layout}.slx"));
            std::fs::write(&f, zip::write(&file(layout))).unwrap();
            let m = slx::read(&std::fs::read(&f).unwrap()).unwrap().0;
            let b = &m.root.blocks[&m.root.find("Con troller").unwrap()];
            let c = Chart::parse(b.get("Chart")).unwrap();
            assert_eq!((b.kind.as_str(), b.ports(), c.states.len(), c.trans.len(), c.data.len()), ("Chart", (1, 1), 10, 5, 11), "{}", b.get("Chart"));
            // Where the file says, measured from the state around.
            assert_eq!((c.parallel, c.states[0].name.as_str(), c.states[1].pos), (true, "Main", Some([30.0, 40.0, 90.0, 60.0])));
            run(&mut it, &f, "", U, Y);
            // Untouched, the chart goes back as it was.
            assert_eq!(chart_of(&slx::write(&m)), tree::xml(CHART.as_bytes()).unwrap());
            // A change touches only what it is about.
            let g = dir.join(format!("d{layout}.slx"));
            run(&mut it, &f, &format!("add_state([m '/Con troller'], 'Extra', 'Entry', 'n = 1;'); add_chart_data([m '/Con troller'], 'q', 'Local', 2); save_system(m, '{}'); m = bdroot", g.display()), U, "[0 126 126 126 226 226]");
            let e = chart_of(&std::fs::read(&g).unwrap());
            let was = tree::xml(CHART.as_bytes()).unwrap();
            for id in ["2", "3", "5", "6", "7", "8", "9", "10", "20", "21", "22", "23", "24", "30", "41", "42", "43", "44", "45", "50"] {
                assert_eq!(part_of(&e, id), part_of(&was, id));
            }
            assert_eq!((e.get("plantModelingInfo"), e.get("ssIdHighWaterMark"), part_of(&e, "61").get("labelString"), part_of(&e, "62").get("name")), (Some("kept"), Some("62"), Some("Extra\nentry: n = 1;"), Some("q")));
            let mut notes = 0;
            e.walk(&mut |e| notes += (e.name == "annotation" || e.name == "subviewS" || e.name == "activeStateOutput") as usize);
            assert_eq!(notes, 3);
            it.run("close_system(m, 0)").unwrap();
            run(&mut it, &g, "", U, "[0 126 126 126 226 226]");
            // The other format holds the same.
            let t = dir.join(format!("e{layout}.mdl"));
            run(&mut it, &g, &format!("save_system(m, '{}'); close_system(bdroot); load_system('{}'); m = bdroot", t.display(), t.display()), U, "[0 126 126 126 226 226]");
            let text = std::fs::read_to_string(&t).unwrap();
            let last = text.split_once("Stateflow {").unwrap().1;
            assert!(last.contains("plantModelingInfo") && last.contains("Read me first"), "{last}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn charts_of_old_mdl_files() {
        let dir = std::env::temp_dir().join(format!("rustlab_oldcharts_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut it = Interp::new(Box::new(Quiet));
        let f = dir.join("old.mdl");
        std::fs::write(&f, OLD).unwrap();
        // On adds 2k at every step and is entered no more than twice.
        let (u, y) = ("1 1 1 -1 1 1", "[0 1 3 0 1 5]");
        run(&mut it, &f, "", u, y);
        for ext in ["mdl", "slx"] {
            let g = dir.join(format!("new.{ext}"));
            run(&mut it, &g.with_file_name("old.mdl"), &format!("save_system(m, '{}'); close_system(bdroot); load_system('{}'); m = bdroot", g.display(), g.display()), u, y);
            it.run("close_system(m, 0)").unwrap();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// The blocks inside tell the order of the ports, whatever that of the data is.
    #[test]
    fn order_of_ports() {
        let dir = std::env::temp_dir().join(format!("rustlab_ports_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("p.slx");
        let mut it = Interp::new(Box::new(Quiet));
        it.run(&format!("new_system('p'); add_block('built-in/Chart', 'p/c', 'Chart', sprintf('input a\\ninput b\\noutput y = 0\\nstate A\\n en, du: y = a - 2*b;\\nend\\n-> A\\n')); add_block('built-in/Constant', 'p/one'); add_block('built-in/Constant', 'p/ten', 'Value', '10'); add_block('built-in/Outport', 'p/y'); add_line('p', {{'one/1', 'ten/1', 'c/1'}}, {{'c/1', 'c/2', 'y/1'}}); save_system('p', '{}'); close_system('p');", f.display())).unwrap();
        let mut v = zip::read(&std::fs::read(&f).unwrap()).unwrap();
        let x = &mut v.iter_mut().find(|p| p.0 == slx::MACHINE).unwrap().1;
        *x = String::from_utf8(x.clone()).unwrap().replace("name=\"a\"", "name=\"_\"").replace("name=\"b\"", "name=\"a\"").replace("name=\"_\"", "name=\"b\"").into_bytes();
        std::fs::write(&f, zip::write(&v)).unwrap();
        run(&mut it, &f, "", "0 0 0 0 0 0", "-19*ones(size(o.yout'))");
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Damaged trees give a chart or an error, and what can be read can be written.
    #[test]
    fn damaged_charts() {
        let mut r = 11u64;
        let mut next = |n: usize| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (r >> 33) as usize % n.max(1)
        };
        let old = OLD.split_once("Stateflow {").unwrap().1;
        let old = format!("Stateflow {{{old}");
        let mut good = 0;
        for i in 0..4000 {
            let src = if i % 2 == 0 { CHART } else { old.as_str() };
            let mut b = src.as_bytes().to_vec();
            for _ in 0..1 + next(6) {
                let (at, from) = (next(b.len()), next(b.len()));
                match next(3) {
                    0 => b[at] = src.as_bytes()[from.min(src.len() - 1)],
                    1 => drop_bytes(&mut b, at, next(40)),
                    _ => {
                        let piece = b[from..(from + next(300)).min(b.len())].to_vec();
                        b.splice(at..at, piece);
                    }
                }
            }
            let s = String::from_utf8_lossy(&b).into_owned();
            let e = if i % 2 == 0 { tree::xml(s.as_bytes()) } else { tree::text(&s).map(|t| linked(&t)) };
            let Ok(e) = e else { continue };
            let c = import(&e);
            // What comes from a file can be read again.
            let c = match Chart::parse(&c.to_text()) {
                Ok(c) => c,
                // Labels are taken as they are.
                Err(e) => {
                    assert!(e.msg.contains("transition"), "{}", e.msg);
                    continue;
                }
            };
            good += 1;
            let mut all = Elem::new("Stateflow");
            all.kids.push(export(&c, Some(&e), "x", 5, None).0);
            all.kids.push(export(&c, None, "y", 6, Some("0.1")).0);
            let _ = linked(&flat(&all, "m"));
        }
        assert!(good > 500, "{good}");
    }
    fn drop_bytes(b: &mut Vec<u8>, at: usize, n: usize) {
        let to = (at + n).min(b.len());
        b.drain(at..to);
    }
}
