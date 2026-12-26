//! State machines: a small textual language, its picture, and how it runs.
//!
//! ```text
//! input u                      output y = 0        local n = 0      event E rising
//! state On @ 40 40 200 120     position is optional
//!   entry: y = 1;              also during:, exit: and on <event>:
//!   state Slow ... end         states nest; one of them is active
//!   -> Slow                    default transition
//! end
//! junction J
//! On.Slow -> J  E[n > 2]{condition action}/transition action
//! ```
use super::kernel::{eval_in, Ctx, Held, In, Kernel};
use super::mask::Vars;
use super::store::numbers;
use super::tree::Elem;
use super::split_top;
use crate::interp::{function_from, Interp};
use crate::lexer::{lex, Tok};
use crate::value::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    Input,
    Output,
    Local,
    /// Signal whose edges are events.
    EventIn,
    /// Calls function-call subsystems.
    EventOut,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub name: String,
    pub scope: Scope,
    /// Initial value, or the edge of an event.
    pub init: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub name: String,
    pub parent: Option<usize>,
    pub junction: bool,
    pub entry: String,
    pub during: String,
    pub exit: String,
    /// Actions on events: the event and the code.
    pub on: Vec<(String, String)>,
    pub pos: Option<[f64; 4]>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trans {
    pub from: Option<usize>,
    pub to: usize,
    /// The state (or chart) whose default transition this is.
    pub parent: Option<usize>,
    pub label: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub data: Vec<Data>,
    pub states: Vec<State>,
    pub trans: Vec<Trans>,
}

fn word(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
/// Event, condition, condition action and transition action of a label.
pub fn label(s: &str) -> R<(String, String, String, String)> {
    let (mut ev, mut cond, mut ca, mut ta) = (String::new(), String::new(), String::new(), String::new());
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            o @ ('[' | '{') => {
                let q = if o == '[' { ']' } else { '}' };
                let (mut d, a, mut text) = (0, i, false);
                loop {
                    match c.get(i) {
                        None => return err(format!("'{q}' is missing in the transition '{s}'.")),
                        Some('\'') => text = !text,
                        Some(x) if *x == o && !text => d += 1,
                        Some(x) if *x == q && !text => d -= 1,
                        _ => {}
                    }
                    i += 1;
                    if d == 0 {
                        break;
                    }
                }
                let t: String = c[a + 1..i - 1].iter().collect();
                if o == '[' { cond = t.trim().into() } else { ca = t.trim().into() }
            }
            '/' => {
                ta = c[i + 1..].iter().collect::<String>().trim().trim_start_matches('{').trim_end_matches('}').trim().into();
                break;
            }
            '(' => {
                // Part of a temporal event such as after(2, sec).
                let mut d = 0;
                while i < c.len() {
                    d += (c[i] == '(') as i32 - (c[i] == ')') as i32;
                    ev.push(c[i]);
                    i += 1;
                    if d == 0 {
                        break;
                    }
                }
            }
            x => {
                ev.push(x);
                i += 1;
            }
        }
    }
    Ok((ev.trim().into(), cond, ca, ta))
}
/// Split at spaces outside brackets: `Off @ 1 2`.
fn placed(s: &str) -> (&str, Vec<f64>) {
    s.split_once('@').map_or((s.trim(), vec![]), |(a, b)| (a.trim(), numbers(b)))
}

impl Chart {
    /// Look for a state by its name or path, from `at` outwards.
    pub fn find(&self, name: &str, at: Option<usize>) -> Option<usize> {
        let p: Vec<&str> = name.split('.').map(str::trim).collect();
        let child = |up: Option<usize>, n: &str| self.states.iter().position(|s| s.parent == up && s.name == n);
        let mut up = at;
        loop {
            let mut here = up;
            if p.iter().all(|n| {
                let c = child(here, n);
                here = c;
                c.is_some()
            }) {
                return here;
            }
            match up {
                Some(i) => up = self.states[i].parent,
                None => break,
            }
        }
        // A name that is used once needs no path.
        let mut v = (0..self.states.len()).filter(|i| self.path(*i) == name || self.states[*i].name == name);
        v.next().filter(|_| v.next().is_none())
    }
    pub fn path(&self, i: usize) -> String {
        match self.states[i].parent {
            Some(p) => format!("{}.{}", self.path(p), self.states[i].name),
            None => self.states[i].name.clone(),
        }
    }
    pub fn parse(src: &str) -> R<Chart> {
        let mut o = Chart::default();
        let mut open: Vec<usize> = vec![];
        // Transitions may name states that come later.
        let mut later = vec![];
        let mut last: Option<(usize, usize)> = None;
        for (n, raw) in src.lines().enumerate() {
            let l = raw.trim();
            let fail = |m: &str| -> MError { MError::new("Stateflow:parse", format!("Chart, line {}: {m}", n + 1)) };
            if l.is_empty() || l.starts_with('%') || l.starts_with("//") {
                continue;
            }
            let (first, rest) = l.split_once(char::is_whitespace).map_or((l, ""), |x| (x.0, x.1.trim()));
            let up = open.last().copied();
            if let Some((a, b)) = l.split_once("->") {
                let b = b.trim();
                let e = b.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).unwrap_or(b.len());
                later.push((n + 1, a.trim().to_string(), b[..e].to_string(), up, b[e..].trim().to_string()));
                last = None;
                continue;
            }
            // `entry, during: code` starts a list that further lines continue.
            let action = l.split_once(':').filter(|(k, _)| k.split(',').all(|k| matches!(k.trim(), "entry" | "en" | "during" | "du" | "exit" | "ex")) || k.starts_with("on ")).filter(|_| up.is_some());
            if let (Some((k, code)), Some(i)) = (action, up) {
                let kinds = if let Some(e) = k.strip_prefix("on ") {
                    o.states[i].on.push((e.trim().into(), String::new()));
                    8
                } else {
                    k.split(',').map(|k| match k.trim() { "entry" | "en" => 1, "during" | "du" => 2, _ => 4 }).sum()
                };
                o.states[i].code(kinds, code.trim());
                last = Some((i, kinds));
                continue;
            }
            let plain = last.is_none();
            match first {
                "input" | "output" | "local" | "event" if up.is_none() && plain => {
                    let (name, v) = if first == "event" { rest.split_once(' ').unwrap_or((rest, "")) } else { rest.split_once('=').unwrap_or((rest, "")) };
                    if !word(name.trim()) || o.data.iter().any(|d| d.name == name.trim()) {
                        return Err(fail(&format!("'{}' is not a new name.", name.trim())));
                    }
                    let v = v.trim().trim_end_matches(';');
                    let scope = match first {
                        "input" => Scope::Input,
                        "output" => Scope::Output,
                        "local" => Scope::Local,
                        _ if v == "output" => Scope::EventOut,
                        _ if ["", "rising", "falling", "either", "call"].contains(&v) => Scope::EventIn,
                        _ => return Err(fail("an event is rising, falling, either, call or output.")),
                    };
                    o.data.push(Data { name: name.trim().into(), scope, init: v.into() });
                }
                "state" | "junction" if !rest.is_empty() => {
                    let (name, p) = placed(rest);
                    if !word(name) || o.states.iter().any(|s| s.parent == up && s.name == name) {
                        return Err(fail(&format!("'{name}' is not a new name.")));
                    }
                    let j = first == "junction";
                    let pos = match p[..] {
                        [x, y] if j => Some([x, y, 14.0, 14.0]),
                        [x, y, w, h] => Some([x, y, w.max(10.0), h.max(10.0)]),
                        _ => None,
                    };
                    o.states.push(State { name: name.into(), parent: up, junction: j, pos, ..Default::default() });
                    last = None;
                    if !j {
                        if open.len() > 50 {
                            return Err(fail("states are nested too deeply."));
                        }
                        open.push(o.states.len() - 1);
                    }
                }
                "end" if rest.is_empty() && !open.is_empty() => {
                    open.pop();
                    last = None;
                }
                _ => match last {
                    Some((i, k)) => o.states[i].code(k, l),
                    None => return Err(fail(&format!("cannot understand '{l}'."))),
                },
            }
        }
        if let Some(i) = open.pop() {
            return err_id("Stateflow:parse", format!("Chart: 'end' is missing for the state '{}'.", o.states[i].name));
        }
        for (n, a, b, up, text) in later {
            let find = |s: &str| o.find(s, up).ok_or_else(|| MError::new("Stateflow:parse", format!("Chart, line {n}: there is no state '{s}'.")));
            let from = if a.is_empty() || a == "default" { None } else { Some(find(&a)?) };
            let to = find(&b)?;
            label(&text).map_err(|e| MError::new("Stateflow:parse", format!("Chart, line {n}: {}", e.msg)))?;
            o.trans.push(Trans { from, to, parent: up, label: text });
        }
        Ok(o)
    }
    pub fn to_text(&self) -> String {
        let mut o = String::new();
        for d in &self.data {
            let k = match d.scope {
                Scope::Input => "input",
                Scope::Output => "output",
                Scope::Local => "local",
                _ => "event",
            };
            let v = if d.init.is_empty() { String::new() } else if k == "event" { format!(" {}", d.init) } else { format!(" = {}", d.init) };
            o += &format!("{k} {}{v}\n", d.name);
        }
        self.below(None, 0, &mut o);
        o
    }
    fn below(&self, up: Option<usize>, d: usize, o: &mut String) {
        let pad = "  ".repeat(d);
        for (i, s) in self.states.iter().enumerate().filter(|s| s.1.parent == up) {
            let p = match s.pos {
                Some([x, y, _, _]) if s.junction => format!(" @ {} {}", x.round(), y.round()),
                Some(p) => format!(" @ {} {} {} {}", p[0].round(), p[1].round(), p[2].round(), p[3].round()),
                None => String::new(),
            };
            *o += &format!("{pad}{} {}{p}\n", if s.junction { "junction" } else { "state" }, s.name);
            if s.junction {
                continue;
            }
            for (k, c) in [("entry", &s.entry), ("during", &s.during), ("exit", &s.exit)].into_iter().map(|(k, c)| (k.to_string(), c)).chain(s.on.iter().map(|(e, c)| (format!("on {e}"), c))) {
                if !c.is_empty() {
                    *o += &format!("{pad}  {k}: {}\n", c.trim().replace('\n', &format!("\n{pad}    ")));
                }
            }
            self.below(Some(i), d + 1, o);
            *o += &format!("{pad}end\n");
        }
        for t in self.trans.iter().filter(|t| t.parent == up) {
            let from = t.from.map_or(String::new(), |f| format!("{} ", self.path(f)));
            *o += format!("{pad}{from}-> {} {}", self.path(t.to), t.label.replace('\n', " ")).trim_end();
            o.push('\n');
        }
    }
    /// Give a place to states that have none.
    pub fn layout(&mut self) {
        self.place(None);
    }
    fn place(&mut self, up: Option<usize>) -> (f64, f64) {
        let kids: Vec<usize> = (0..self.states.len()).filter(|i| self.states[*i].parent == up).collect();
        let n = (kids.iter().filter(|i| self.states[**i].pos.is_none()).count() as f64).sqrt().ceil().max(1.0) as usize;
        // Below what already has a place, and below the text of the parent.
        let head = up.map_or(30.0, |u| 34.0 + 14.0 * self.lines(u).len() as f64);
        let placed = |s: &Chart| kids.iter().filter_map(|i| s.states[*i].pos).map(|p| p[1] + p[3]).fold(0.0, f64::max);
        let mut y = if placed(self) > 0.0 { placed(self) + 60.0 } else { head };
        let (mut x, mut tall, mut k) = (40.0, 0.0f64, 0);
        for i in &kids {
            let inner = if self.states[*i].junction { (14.0, 14.0) } else { self.place(Some(*i)) };
            if self.states[*i].pos.is_some() {
                continue;
            }
            if k == n {
                (x, y, tall, k) = (40.0, y + tall + 70.0, 0.0, 0);
            }
            self.states[*i].pos = Some([x, y, inner.0, inner.1]);
            x += inner.0 + 110.0;
            tall = tall.max(inner.1);
            k += 1;
        }
        let edge = |f: fn(&[f64; 4]) -> f64| kids.iter().filter_map(|i| self.states[*i].pos).map(|p| f(&p)).fold(0.0, f64::max);
        let text = up.map_or(0.0, |u| self.lines(u).iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * 6.5);
        let own = up.map_or(0.0, |u| self.states[u].name.chars().count() as f64 * 8.0);
        let w = (text.max(own) + 24.0).max(100.0).max(if kids.is_empty() { 0.0 } else { edge(|p| p[0] + p[2]) + 30.0 });
        (w, (head + 12.0).max(56.0).max(if kids.is_empty() { 0.0 } else { edge(|p| p[1] + p[3]) + 24.0 }))
    }
    /// The actions of a state as shown in its box.
    pub fn lines(&self, i: usize) -> Vec<String> {
        let s = &self.states[i];
        let mut o = vec![];
        for (k, c) in [("entry", &s.entry), ("during", &s.during), ("exit", &s.exit)].into_iter().map(|(k, c)| (k.to_string(), c)).chain(s.on.iter().map(|(e, c)| (format!("on {e}"), c))) {
            for (j, l) in c.lines().enumerate() {
                o.push(if j == 0 { format!("{k}: {l}") } else { format!("   {l}") });
            }
        }
        o
    }
    fn list(&self, s: &[Scope]) -> Vec<String> {
        self.data.iter().filter(|d| s.contains(&d.scope)).map(|d| d.name.clone()).collect()
    }
}
impl State {
    fn code(&mut self, kinds: usize, c: &str) {
        let add = |t: &mut String| {
            if !t.is_empty() {
                t.push('\n');
            }
            t.push_str(c);
        };
        if kinds & 1 > 0 {
            add(&mut self.entry);
        }
        if kinds & 2 > 0 {
            add(&mut self.during);
        }
        if kinds & 4 > 0 {
            add(&mut self.exit);
        }
        if let (true, Some(l)) = (kinds & 8 > 0, self.on.last_mut()) {
            add(&mut l.1);
        }
    }
}
/// Names of the input and output ports: data first, then events.
pub fn names(src: &str) -> (Vec<String>, Vec<String>) {
    let c = Chart::parse(src).unwrap_or_else(|_| {
        // While it is being written, the declarations alone tell the ports.
        let d: String = src.lines().filter(|l| ["input ", "output ", "event "].iter().any(|k| l.trim().starts_with(k))).map(|l| format!("{l}\n")).collect();
        Chart::parse(&d).unwrap_or_default()
    });
    let both = |a, b| {
        let mut v = c.list(&[a]);
        v.extend(c.list(&[b]));
        v
    };
    (both(Scope::Input, Scope::EventIn), both(Scope::Output, Scope::EventOut))
}
pub fn ports(src: &str) -> (usize, usize) {
    let (i, o) = names(src);
    (i.len(), o.len())
}

/// Text of a chart read from a Simulink file.
pub fn import(c: &Elem) -> String {
    let mut o = Chart::default();
    let mut ids: Vec<(String, usize)> = vec![];
    fn below(e: &Elem, up: Option<usize>, o: &mut Chart, ids: &mut Vec<(String, usize)>, t: &mut Vec<(Elem, Option<usize>)>) {
        let kids = e.kids.iter().filter(|k| k.name == "Children").flat_map(|k| &k.kids).chain(e.kids.iter().filter(|k| k.name != "Children"));
        for k in kids {
            let id = k.get("SSID").or(k.get("id")).unwrap_or("").to_string();
            match k.name.as_str() {
                "state" => {
                    let l = k.get("labelString").unwrap_or("");
                    let (n, body) = l.split_once(['\n', '/']).unwrap_or((l, ""));
                    let n = n.trim();
                    let mut s = State { name: if word(n) { n.into() } else { format!("s{id}") }, parent: up, ..Default::default() };
                    if let [x, y, w, h] = numbers(k.get("position").unwrap_or(""))[..] {
                        // Places in the file are absolute; ours count from the parent.
                        s.pos = Some([x, y, w, h]);
                    }
                    let mut last = 0;
                    for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
                        let kind = line.split_once(':').and_then(|(k, c)| {
                            if let Some(e) = k.strip_prefix("on ") {
                                s.on.push((e.trim().into(), String::new()));
                                return Some((8, c));
                            }
                            let v: Option<Vec<usize>> = k.split(',').map(|k| match k.trim() { "entry" | "en" => Some(1), "during" | "du" => Some(2), "exit" | "ex" => Some(4), _ => None }).collect();
                            Some((v?.iter().sum(), c))
                        });
                        let (k, c) = kind.unwrap_or((if last == 0 { 1 } else { last }, line));
                        last = k;
                        if !c.trim().is_empty() {
                            s.code(k, c.trim());
                        }
                    }
                    let i = o.states.len();
                    o.states.push(s);
                    ids.push((id, i));
                    below(k, Some(i), o, ids, t);
                }
                "junction" => {
                    let p = numbers(k.get("position").unwrap_or(""));
                    let pos = if p.len() >= 2 { Some([p[0] - 7.0, p[1] - 7.0, 14.0, 14.0]) } else { None };
                    ids.push((id.clone(), o.states.len()));
                    o.states.push(State { name: format!("j{id}"), parent: up, junction: true, pos, ..Default::default() });
                }
                "transition" => t.push((k.clone(), up)),
                "data" => {
                    let scope = match k.get("scope") {
                        Some("INPUT_DATA") => Scope::Input,
                        Some("OUTPUT_DATA") => Scope::Output,
                        // Parameters come from the workspace by themselves.
                        Some("PARAMETER_DATA") => continue,
                        _ => Scope::Local,
                    };
                    let mut init = "";
                    k.walk(&mut |e| if init.is_empty() { init = e.get("initialValue").unwrap_or("") });
                    o.data.push(Data { name: k.get("name").unwrap_or("x").into(), scope, init: init.into() });
                }
                "event" => {
                    let scope = if k.get("scope") == Some("OUTPUT_EVENT") { Scope::EventOut } else { Scope::EventIn };
                    let init = match k.get("trigger") {
                        _ if scope == Scope::EventOut => "output",
                        Some("FALLING_EDGE_EVENT") => "falling",
                        Some("EITHER_EDGE_EVENT") => "either",
                        Some("FUNCTION_CALL_EVENT") => "call",
                        _ => "rising",
                    };
                    o.data.push(Data { name: k.get("name").unwrap_or("e").into(), scope, init: init.into() });
                }
                _ => {}
            }
        }
    }
    let mut t = vec![];
    below(c, None, &mut o, &mut ids, &mut t);
    t.sort_by_key(|(e, _)| e.get("executionOrder").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0));
    for (e, up) in t {
        let end = |k: &str| e.first(k).and_then(|s| s.get("SSID")).and_then(|i| ids.iter().find(|x| x.0 == i)).map(|x| x.1);
        if let Some(to) = end("dst") {
            let l = e.get("labelString").unwrap_or("").trim().trim_start_matches('?').replace('\n', " ");
            o.trans.push(Trans { from: end("src"), to, parent: up, label: l });
        }
    }
    let old: Vec<Option<[f64; 4]>> = o.states.iter().map(|s| s.pos).collect();
    for s in &mut o.states {
        if let (Some(p), Some(Some(q))) = (&mut s.pos, s.parent.map(|u| old[u])) {
            p[0] -= q[0];
            p[1] -= q[1];
        }
    }
    o.to_text()
}

// ---- running ----

#[path = "codegen/chart.rs"]
pub(super) mod code;

/// Compiled code: the function, its arguments, and the data it may change.
struct Code {
    f: Value,
    args: Vec<Arg>,
    outs: Vec<usize>,
    /// An expression, not an action.
    value: bool,
}
#[derive(Clone, PartialEq)]
enum Arg {
    Data(usize),
    /// Seconds and wake-ups since a state was entered.
    Seconds(Option<usize>),
    Ticks(Option<usize>),
    /// Occurrences of an event since then.
    Count(Option<usize>, usize),
    Active(usize),
    Event(usize),
    Time,
    Param(usize),
}
struct Way {
    from: Option<usize>,
    to: usize,
    parent: Option<usize>,
    test: Option<Code>,
    act: Option<Code>,
    then: Option<Code>,
    /// Delays in seconds after which it may be ready.
    delay: Vec<Code>,
}
struct Acts {
    entry: Option<Code>,
    during: Option<Code>,
    exit: Option<Code>,
    on: Vec<(Code, Code)>,
}
#[derive(Clone, Default)]
struct Now {
    data: Vec<Value>,
    /// The active state and those around it, outermost first.
    active: Vec<usize>,
    since: Vec<f64>,
    ticks: Vec<f64>,
    counts: Vec<Vec<f64>>,
    begun: bool,
    /// Last values of event inputs.
    last: Vec<f64>,
}
pub struct Machine {
    c: Chart,
    ways: Vec<Way>,
    acts: Vec<Acts>,
    params: Vec<Value>,
    inputs: Vec<usize>,
    events: Vec<usize>,
    outs: Vec<usize>,
    first: Vec<Value>,
    s: Now,
    /// The state after the present step, until it is committed.
    new: Option<Now>,
    wake: Vec<f64>,
    show: String,
}
struct Compiler<'a> {
    it: &'a mut Interp,
    c: &'a Chart,
    vars: &'a Vars,
    params: Vec<Value>,
    names: Vec<String>,
}
impl Compiler<'_> {
    /// Rewrite C-like shorthands and temporal operators into plain code.
    fn code(&mut self, src: &str, value: bool, st: Option<usize>) -> R<Option<Code>> {
        if src.trim().is_empty() {
            return Ok(None);
        }
        let bad = |m: String| MError::new("Stateflow:code", format!("In '{src}': {m}"));
        let mut args: Vec<(String, Arg)> = vec![];
        let mut arg = |n: String, a: Arg| -> String {
            if !args.iter().any(|x| x.0 == n) {
                args.push((n.clone(), a));
            }
            n
        };
        let events: Vec<usize> = (0..self.c.data.len()).filter(|i| self.c.data[*i].scope == Scope::EventIn).collect();
        let out_event = |n: &str| self.c.data.iter().position(|d| d.name == n && d.scope == Scope::EventOut);
        let chars: Vec<char> = src.chars().collect();
        let (mut o, mut i, mut quote) = (String::new(), 0, false);
        let tag = st.map_or("c".to_string(), |s| s.to_string());
        while i < chars.len() {
            let c = chars[i];
            if c == '\'' && (quote || !o.ends_with(|c: char| c.is_alphanumeric() || ")]'_".contains(c))) {
                quote = !quote;
            }
            if quote || !(c.is_ascii_alphabetic() || c == '_') || o.ends_with(|c: char| c.is_alphanumeric() || c == '.' || c == '_') {
                // `x++` and `x += v`
                o.push(c);
                i += 1;
                continue;
            }
            let a = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let w: String = chars[a..i].iter().collect();
            let rest: String = chars[i..].iter().collect();
            let next = rest.trim_start();
            if let Some(r) = next.strip_prefix("++").or(next.strip_prefix("--")).filter(|r| !value && r.trim_start().starts_with([';', '\n', ',']) || r.trim().is_empty()) {
                o += &format!("{w} = {w} {} 1", &next[..1]);
                i = chars.len() - r.chars().count();
                continue;
            }
            if let Some(r) = ["+=", "-=", "*=", "/="].iter().find_map(|k| next.strip_prefix(k)) {
                let e = r.find([';', '\n']).unwrap_or(r.len());
                o += &format!("{w} = {w} {} ({})", &next[..1], r[..e].trim());
                i = chars.len() - r[e..].chars().count();
                continue;
            }
            let call = next.starts_with('(');
            if call && ["after", "before", "at", "every", "temporalCount", "elapsed", "in", "send"].contains(&w.as_str()) {
                let mut d = 0;
                let len = next.char_indices().find(|(_, c)| {
                    d += (*c == '(') as i32 - (*c == ')') as i32;
                    d == 0
                });
                let Some((len, _)) = len else { return Err(bad("')' is missing.".into())) };
                let inner = &next[1..len];
                i = chars.len() - next[len + 1..].chars().count();
                let v = split_top(inner);
                if w == "in" {
                    let s = self.c.find(inner, st).ok_or_else(|| bad(format!("there is no state '{inner}'.")))?;
                    o += &arg(format!("rl_in{s}"), Arg::Active(s));
                    continue;
                }
                if w == "send" {
                    let e = out_event(v[0].as_str()).ok_or_else(|| bad(format!("'{}' is not an output event; only those can be sent.", v[0])))?;
                    let n = arg(self.c.data[e].name.clone(), Arg::Data(e));
                    o += &format!("{n} = {n} + 1");
                    continue;
                }
                let unit = v.last().map_or("", |s| s.as_str());
                let (x, scale) = match unit {
                    "sec" => (arg(format!("rl_s{tag}"), Arg::Seconds(st)), 1.0),
                    "msec" => (arg(format!("rl_s{tag}"), Arg::Seconds(st)), 1e3),
                    "usec" => (arg(format!("rl_s{tag}"), Arg::Seconds(st)), 1e6),
                    "tick" => (arg(format!("rl_k{tag}"), Arg::Ticks(st)), 1.0),
                    e => match events.iter().find(|i| self.c.data[**i].name == e) {
                        Some(e) => (arg(format!("rl_n{e}_{tag}"), Arg::Count(st, *e)), 1.0),
                        None => return Err(bad(format!("'{e}' is not an event, sec, msec, usec or tick."))),
                    },
                };
                let sec = unit.ends_with("sec");
                let n = if v.len() > 1 { format!("({})", v[0]) } else { "0".into() };
                let x = if scale == 1.0 { x } else { format!("({x}*{scale})") };
                // Clock times are compared with some slack: steps end on them only to rounding.
                let near = format!("{n} - 1e-9*(1 + abs{n})");
                o += &match w.as_str() {
                    "after" if sec => format!("({x} >= {near})"),
                    "after" => format!("({x} >= {n})"),
                    "before" if sec => format!("({x} < {near})"),
                    "before" => format!("({x} < {n})"),
                    "at" => format!("({x} == {n})"),
                    "every" if sec => return Err(bad("every(n, sec) is not supported; use after and return to the state.".into())),
                    "every" => format!("(mod({x}, {n}) == 0)"),
                    _ => x,
                };
                continue;
            }
            if let Some(d) = self.c.data.iter().position(|d| d.name == w) {
                match self.c.data[d].scope {
                    Scope::EventIn => o += &arg(format!("rl_e{d}"), Arg::Event(d)),
                    Scope::EventOut if !value => {
                        arg(w.clone(), Arg::Data(d));
                        o += &format!("{w} = {w} + 1");
                    }
                    _ => o += &arg(w, Arg::Data(d)),
                }
                continue;
            }
            if w == "t" && !call {
                o += &arg(w, Arg::Time);
                continue;
            }
            o += &w;
        }
        // Workspace variables come in as arguments; functions stay as they are.
        let toks = lex(&o).map_err(|e| bad(e.msg))?;
        let mut made: Vec<String> = vec![];
        for (k, x) in toks.iter().enumerate() {
            let Tok::Ident(n) = &x.tok else { continue };
            if args.iter().any(|a| a.0 == **n) || made.iter().any(|m| m == &**n) || k > 0 && toks[k - 1].tok == Tok::Op(".") {
                continue;
            }
            if matches!(toks.get(k + 1).map(|t| &t.tok), Some(Tok::Op("="))) {
                made.push(n.to_string());
                continue;
            }
            let i = match self.names.iter().position(|q| q == &**n) {
                Some(i) => i,
                None => {
                    let v = self.vars.iter().rev().find(|v| *v.0 == **n).map(|v| v.1.clone()).or_else(|| self.it.frames[0].vars.get(n).cloned());
                    let Some(v) = v else { continue };
                    self.names.push(n.to_string());
                    self.params.push(v);
                    self.names.len() - 1
                }
            };
            args.push((n.to_string(), Arg::Param(i)));
        }
        let ins: Vec<&str> = args.iter().map(|a| a.0.as_str()).collect();
        let outs: Vec<usize> = if value { vec![] } else {
            args.iter().filter_map(|a| if let Arg::Data(d) = a.1 { Some(d) } else { None }).filter(|d| self.c.data[*d].scope != Scope::Input).collect()
        };
        let names: Vec<&str> = outs.iter().map(|d| self.c.data[*d].name.as_str()).collect();
        let text = if value {
            format!("function rl_v = rl_f({})\nrl_v = {o};\nend", ins.join(","))
        } else {
            format!("function [{}] = rl_f({})\n{o};\nend", names.join(","), ins.join(","))
        };
        Ok(Some(Code { f: function_from(&text).map_err(|e| bad(e.msg))?, args: args.into_iter().map(|a| a.1).collect(), outs, value }))
    }
}
/// Seconds named in `after(n, sec)`, as expressions.
fn delays(s: &str) -> Vec<String> {
    let mut o = vec![];
    let mut r = s;
    while let Some(i) = r.find("after") {
        r = &r[i + 5..];
        let Some(q) = r.trim_start().strip_prefix('(') else { continue };
        let mut d = 1;
        let Some((e, _)) = q.char_indices().find(|(_, c)| {
            d += (*c == '(') as i32 - (*c == ')') as i32;
            d == 0
        }) else { continue };
        let v = split_top(&q[..e]);
        if let [n, u] = &v[..] {
            match u.as_str() {
                "sec" => o.push(format!("({n})")),
                "msec" => o.push(format!("({n})/1e3")),
                "usec" => o.push(format!("({n})/1e6")),
                _ => {}
            }
        }
    }
    o
}
impl Machine {
    pub fn new(it: &mut Interp, vars: &Vars, src: &str, path: &str) -> R<Machine> {
        let c = Chart::parse(src)?;
        let mut first = vec![];
        for d in &c.data {
            first.push(match d.scope {
                Scope::Input | Scope::EventIn | Scope::EventOut => 0.0.into(),
                _ if d.init.is_empty() => 0.0.into(),
                _ => eval_in(it, vars, &d.init)?,
            });
        }
        let mut k = Compiler { it, c: &c, vars, params: vec![], names: vec![] };
        let (mut ways, mut acts) = (vec![], vec![]);
        for t in &c.trans {
            let (ev, cond, ca, ta) = label(&t.label)?;
            // Time counts from when the state the path starts in was entered.
            let st = t.from.filter(|f| !c.states[*f].junction).or(t.parent);
            let ev = ev.replace(" or ", "|").replace("||", "|");
            let test = match (ev.is_empty(), cond.is_empty()) {
                (true, _) => cond.clone(),
                (_, true) => format!("({ev})"),
                _ => format!("({ev}) && ({cond})"),
            };
            let delay = delays(&test).iter().map(|d| k.code(d, true, st)).collect::<R<Vec<_>>>()?.into_iter().flatten().collect();
            ways.push(Way { from: t.from, to: t.to, parent: t.parent, test: k.code(&test, true, st)?, act: k.code(&ca, false, st)?, then: k.code(&ta, false, st)?, delay });
        }
        for (i, s) in c.states.iter().enumerate() {
            let i = Some(i);
            let mut on = vec![];
            for (e, a) in &s.on {
                if let (Some(e), Some(a)) = (k.code(e, true, i)?, k.code(a, false, i)?) {
                    on.push((e, a));
                }
            }
            acts.push(Acts { entry: k.code(&s.entry, false, i)?, during: k.code(&s.during, false, i)?, exit: k.code(&s.exit, false, i)?, on });
        }
        let params = k.params;
        let pick = |s: Scope| (0..c.data.len()).filter(|i| c.data[*i].scope == s).collect::<Vec<_>>();
        let mut outs = pick(Scope::Output);
        outs.extend(pick(Scope::EventOut));
        Ok(Machine { ways, acts, params, inputs: pick(Scope::Input), events: pick(Scope::EventIn), outs, first, s: Now::default(), new: None, wake: vec![], show: path.into(), c })
    }
    fn run(&self, it: &mut Interp, s: &mut Now, k: &Option<Code>, t: f64, event: Option<usize>) -> R<Option<Value>> {
        let Some(k) = k else { return Ok(None) };
        self.call(it, s, k, t, event)
    }
    fn call(&self, it: &mut Interp, s: &mut Now, k: &Code, t: f64, event: Option<usize>) -> R<Option<Value>> {
        // A place of its own keeps the time of the chart itself.
        let at = |st: &Option<usize>| st.unwrap_or(self.c.states.len());
        let args = k.args.iter().map(|a| match a {
            Arg::Data(d) => s.data[*d].clone(),
            Arg::Seconds(q) => (t - s.since[at(q)]).into(),
            Arg::Ticks(q) => s.ticks[at(q)].into(),
            Arg::Count(q, e) => s.counts[at(q)][*e].into(),
            Arg::Active(i) => Value::from(s.active.contains(i)),
            Arg::Event(e) => Value::from(event == Some(*e)),
            Arg::Time => t.into(),
            Arg::Param(i) => self.params[*i].clone(),
        }).collect();
        let mut r = it.call_value(&k.f, args, if k.value { 1 } else { k.outs.len() })?;
        if k.value {
            return Ok(r.pop());
        }
        for (d, v) in k.outs.iter().zip(r) {
            // Assignment keeps the size a signal has.
            if s.data[*d].numel() != v.numel() {
                return err(format!("The size of '{}' changed in the chart.", self.c.data[*d].name));
            }
            s.data[*d] = v;
        }
        Ok(None)
    }
    /// Follow transitions through junctions until one reaches a state.
    fn follow(&self, it: &mut Interp, s: &mut Now, from: Option<usize>, parent: Option<usize>, t: f64, ev: Option<usize>, path: &mut Vec<usize>) -> R<bool> {
        for (i, w) in self.ways.iter().enumerate() {
            let mine = match from {
                Some(_) => w.from == from,
                None => w.from.is_none() && w.parent == parent,
            };
            if !mine {
                continue;
            }
            if w.test.is_some() && !self.run(it, s, &w.test, t, ev)?.is_some_and(|v| v.is_true().unwrap_or(false)) {
                continue;
            }
            self.run(it, s, &w.act, t, ev)?;
            path.push(i);
            if path.len() > 200 {
                return err("Transitions between junctions never end.");
            }
            if !self.c.states[w.to].junction || self.follow(it, s, Some(w.to), None, t, ev, path)? {
                return Ok(true);
            }
            path.pop();
        }
        Ok(false)
    }
    fn up(&self, i: usize) -> Vec<usize> {
        let mut v = vec![i];
        while let Some(p) = self.c.states[v[v.len() - 1]].parent {
            v.push(p);
        }
        v.reverse();
        v
    }
    fn enter(&self, it: &mut Interp, s: &mut Now, to: usize, t: f64, ev: Option<usize>) -> R<()> {
        for i in self.up(to) {
            if !s.active.contains(&i) {
                s.active.push(i);
                (s.since[i], s.ticks[i]) = (t, 0.0);
                s.counts[i].fill(0.0);
                self.run(it, s, &self.acts[i].entry, t, ev)?;
            }
        }
        if s.active.len() > 200 {
            return err("States are nested too deeply.");
        }
        self.settle(it, s, Some(to), t, ev)
    }
    /// Take the default transition into a state's inside.
    fn settle(&self, it: &mut Interp, s: &mut Now, up: Option<usize>, t: f64, ev: Option<usize>) -> R<()> {
        if !self.c.states.iter().any(|x| x.parent == up && !x.junction) {
            return Ok(());
        }
        let mut p = vec![];
        if !self.follow(it, s, None, up, t, ev, &mut p)? {
            let only: Vec<usize> = (0..self.c.states.len()).filter(|i| self.c.states[*i].parent == up && !self.c.states[*i].junction).collect();
            return match only[..] {
                [i] => self.enter(it, s, i, t, ev),
                _ => err(format!("No default transition leads into {}.", up.map_or("the chart".into(), |u| format!("the state '{}'", self.c.path(u))))),
            };
        }
        for w in &p {
            self.run(it, s, &self.ways[*w].then, t, ev)?;
        }
        self.enter(it, s, self.ways[p[p.len() - 1]].to, t, ev)
    }
    fn awake(&self, it: &mut Interp, s: &mut Now, t: f64, ev: Option<usize>) -> R<()> {
        if !s.begun {
            s.begun = true;
            return self.settle(it, s, None, t, ev);
        }
        for k in s.active.clone().into_iter().chain([self.c.states.len()]) {
            s.ticks[k] += 1.0;
            if let Some(e) = ev {
                s.counts[k][e] += 1.0;
            }
        }
        // Outer states act first; a transition ends the round.
        for (d, i) in s.active.clone().into_iter().enumerate() {
            let mut p = vec![];
            if self.follow(it, s, Some(i), None, t, ev, &mut p)? {
                let to = self.ways[p[p.len() - 1]].to;
                let (a, b) = (self.up(i), self.up(to));
                // Leave up to the innermost state around both ends.
                let mut keep = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
                keep = keep.min(d).min(b.len() - 1);
                while s.active.len() > keep {
                    let x = *s.active.last().unwrap();
                    self.run(it, s, &self.acts[x].exit, t, ev)?;
                    s.active.pop();
                }
                for w in &p {
                    self.run(it, s, &self.ways[*w].then, t, ev)?;
                }
                return self.enter(it, s, to, t, ev);
            }
            self.run(it, s, &self.acts[i].during, t, ev)?;
            for (e, a) in &self.acts[i].on {
                if self.call(it, s, e, t, ev)?.is_some_and(|v| v.is_true().unwrap_or(false)) {
                    self.call(it, s, a, t, ev)?;
                }
            }
        }
        Ok(())
    }
}
fn flat(v: &Value) -> R<Vec<f64>> {
    let t = v.tensor()?;
    if t.im.is_some() || t.re.is_empty() {
        return err("Chart data must be real numbers.");
    }
    Ok(t.re.clone())
}
impl Kernel for Machine {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&super::kernel::Ty>]) -> R<Option<super::kernel::Ty>> {
        let v = self.outs.iter().map(|i| Ok(super::kernel::Ty::wide(flat(&self.first[*i])?.len()))).collect::<R<Vec<_>>>()?;
        Ok(Some(super::kernel::Ty::parts(v)))
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn init(&mut self, _: &mut [f64]) {
        let n = self.c.states.len() + 1;
        self.s = Now { data: self.first.clone(), active: vec![], since: vec![0.0; n], ticks: vec![0.0; n], counts: vec![vec![0.0; self.c.data.len()]; n], begun: false, last: vec![] };
        self.new = None;
        self.wake.clear();
    }
    fn output(&mut self, c: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        if !c.major {
            return Ok(());
        }
        let mut s = self.s.clone();
        if !s.begun {
            s.since.fill(c.t);
        }
        for (k, d) in self.inputs.iter().enumerate() {
            s.data[*d] = u.value(k);
        }
        for d in &self.outs {
            if self.c.data[*d].scope == Scope::EventOut {
                s.data[*d] = 0.0.into();
            }
        }
        let mut now = vec![];
        for (k, d) in self.events.iter().enumerate() {
            let v = u.at(self.inputs.len() + k, 0);
            let before = self.s.last.get(k).copied();
            let hit = match self.c.data[*d].init.as_str() {
                "call" => v != 0.0,
                e => before.is_some_and(|b| super::kernel::Edge::new(e).hit(b, v)),
            };
            if hit {
                now.push(*d);
            }
            s.last.resize(self.events.len(), 0.0);
            s.last[k] = v;
        }
        let r = (|| -> R<()> {
            if self.events.is_empty() || !s.begun && now.is_empty() && !self.events.iter().all(|d| self.c.data[*d].init == "call") {
                return self.awake(c.it, &mut s, c.t, None);
            }
            now.into_iter().try_for_each(|e| self.awake(c.it, &mut s, c.t, Some(e)))
        })();
        r?;
        let mut k = 0;
        for d in &self.outs {
            for v in flat(&s.data[*d])? {
                o[k] = v;
                k += 1;
            }
        }
        self.new = Some(s);
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, _: &In, _: &[f64], _: &[f64]) -> R<()> {
        if let Some(s) = self.new.take() {
            self.s = s;
        }
        self.wake.clear();
        let mut s = self.s.clone();
        for w in &self.ways {
            if w.from.or(w.parent).is_none_or(|f| s.active.contains(&f)) || w.from.is_some_and(|f| self.c.states[f].junction) {
                let i = w.from.filter(|f| !self.c.states[*f].junction).or(w.parent).unwrap_or(self.c.states.len());
                for d in &w.delay {
                    if let Some(v) = self.call(c.it, &mut s, d, c.t, None)? {
                        self.wake.push(self.s.since[i] + v.scalar()?);
                    }
                }
            }
        }
        if c.it.sim.control.live.load(std::sync::atomic::Ordering::Relaxed) || self.show.is_empty() {
            let v = self.s.active.iter().map(|i| self.c.path(*i)).collect();
            c.it.sim.control.values.lock().unwrap().1.insert(self.show.clone(), v);
        }
        Ok(())
    }
    fn event(&self, t: f64) -> f64 {
        self.wake.iter().copied().filter(|w| *w > t + 1e-10 * t.abs().max(1e-3)).fold(f64::INFINITY, f64::min)
    }
    fn chart(&self) -> Option<&Machine> {
        Some(self)
    }
    fn active(&self) -> Option<Vec<String>> {
        Some(self.s.active.iter().map(|i| self.c.path(*i)).collect())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language() {
        let src = "input u\noutput y = 0\nstate A @ 10 20 100 60\n  entry: y = 1;\n    y = 2;\n  state B\n  end\n  -> B\nend\njunction J\n-> A\nA -> J after(2, sec)[u > 0]{y = 3}/y = 4\nJ -> A.B\n";
        let c = Chart::parse(src).unwrap();
        assert_eq!(c.states[0].entry, "y = 1;\ny = 2;");
        assert_eq!((c.states.len(), c.trans.len()), (3, 4));
        assert_eq!(Chart::parse(&c.to_text()).unwrap(), c);
        assert_eq!(label(&c.trans[2].label).unwrap(), ("after(2, sec)".into(), "u > 0".into(), "y = 3".into(), "y = 4".into()));
        assert_eq!(ports(src), (1, 1));
        assert!(Chart::parse("state A\n").is_err() && Chart::parse("A -> B").is_err() && Chart::parse("nonsense").is_err());
        let mut l = c.clone();
        l.layout();
        assert!(l.states.iter().all(|s| s.pos.is_some()));
    }
}
