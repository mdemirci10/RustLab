//! State charts: their parts, and the textual language that holds them.
//!
//! ```text
//! input u                      output y (2,3) int32 = 0     local n = 0     constant c = 5
//! store A                      the Data Store Memory block called A
//! output m childof S           name of the active state inside S, as an enumeration; leafof: of the innermost; . is the chart
//! event E rising               also falling, either, call, local, output, output either
//! option C                     C as action language; also: initialize, continuous, ports,
//!                              table (a state transition table), truth (one truth table that runs at every step)
//! parallel                     the states inside are all active, in the order given
//! state On @ 40 40 200 120 #7  position and number in the file are optional
//!   local k = 0                data of the state
//!   entry: y = 1;              also during:, exit:, bind: and on <event>:
//!   | end                      a further line, whatever it says
//!   state Slow ... end         states nest; one of them is active
//!   history H                  the state that was active last is entered again
//!   -> Slow                    default transition
//!   On -> Slow [u > 1]         inside its own source: an inner transition
//!   break                      the simulation is held when the state is entered; `A -> B !`: when that way is taken
//! end
//! state S                      also box: with the line `atomic` its inside is a chart of its own,
//!   atomic                     found as the block S inside the chart's block; `map` tells what the
//!   map a = x                  inputs, outputs and parameters of that chart are here
//! end
//! simulink y = f(x) ... end    a function that is the subsystem f inside the chart's block
//! junction J
//! On.Slow -> J  E[n > 2]{condition action}/transition action
//! function y = f(x) ... end    a flow chart as a function
//! matlab y = g(x) ... end      its text in lines that start with |
//! table y = h(x) ... end       conditions `u > 0 : T F -`, then `actions : 1 2 3`, then `1 : y = 1;`
//! ```
//! Transitions of one source are tried in the order they are written, or in that of numbers: `A -> B *2 [u > 1]`.
use super::store::numbers;
use super::{Block, System};
use crate::value::*;

pub use super::chart_file::{export, import};
pub use super::chart_run::Machine;
pub use super::chart_table::{form, Form, Rules, Step};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    Input,
    Output,
    Local,
    Constant,
    Parameter,
    /// Lives as long as the function or action that uses it.
    Temp,
    /// The Data Store Memory block with its name.
    Store,
    /// Signal whose edges are events.
    EventIn,
    /// Sent and received inside the chart.
    EventLocal,
    /// Calls function-call subsystems, or changes between 0 and 1.
    EventOut,
}
impl Scope {
    pub fn event(self) -> bool {
        matches!(self, Scope::EventIn | Scope::EventLocal | Scope::EventOut)
    }
    pub fn word(self) -> &'static str {
        match self {
            Scope::Input => "input",
            Scope::Output => "output",
            Scope::Local => "local",
            Scope::Constant => "constant",
            Scope::Parameter => "parameter",
            Scope::Temp => "temporary",
            Scope::Store => "store",
            _ => "event",
        }
    }
}
/// What an output tells about the states.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tells {
    /// Whether one is active.
    #[default]
    Own,
    /// The active state inside it, or in the chart.
    Child,
    /// The innermost active one.
    Leaf,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub name: String,
    pub scope: Scope,
    /// Initial value, or the edge of an event.
    pub init: String,
    /// The state or function it belongs to.
    pub owner: Option<usize>,
    pub size: String,
    pub ty: String,
    /// First index in the C language.
    pub first: i32,
    /// Integrated by the solver, with a derivative called `<name>_dot`.
    pub continuous: bool,
    /// The state whose activity this output tells.
    pub active: Option<usize>,
    pub tells: Tells,
    /// Number in the file; 0 for new things.
    pub id: u32,
}
impl Data {
    pub fn new(name: &str, scope: Scope, init: &str) -> Data {
        Data { name: name.into(), scope, init: init.into(), owner: None, size: String::new(), ty: String::new(), first: 0, continuous: false, active: None, tells: Tells::Own, id: 0 }
    }
    /// Its value follows from the active states.
    pub fn told(&self) -> bool {
        self.active.is_some() || self.tells != Tells::Own
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    State,
    Junction,
    History,
    /// Groups things for the eye; it is never active.
    Box,
    /// A function drawn as a flow chart.
    Flow,
    Matlab,
    Table,
    /// A subsystem that the chart calls. It lies inside the chart's block, under the path of the function.
    Diagram,
}
impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::State => "state",
            Kind::Junction => "junction",
            Kind::History => "history",
            Kind::Box => "box",
            Kind::Flow => "function",
            Kind::Matlab => "matlab",
            Kind::Table => "table",
            Kind::Diagram => "simulink",
        }
    }
    fn new(s: &str) -> Option<Kind> {
        [Kind::State, Kind::Junction, Kind::History, Kind::Box, Kind::Flow, Kind::Matlab, Kind::Table, Kind::Diagram].into_iter().find(|k| k.word() == s)
    }
    pub fn round(self) -> bool {
        matches!(self, Kind::Junction | Kind::History)
    }
    pub fn func(self) -> bool {
        matches!(self, Kind::Flow | Kind::Matlab | Kind::Table | Kind::Diagram)
    }
}
/// A state, or another thing with a place of its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub name: String,
    pub parent: Option<usize>,
    pub kind: Kind,
    /// The states inside are all active together.
    pub parallel: bool,
    /// Its inside is shown in a view of its own.
    pub sub: bool,
    pub entry: String,
    pub during: String,
    pub exit: String,
    pub bind: String,
    /// Actions on events: the event and the code.
    pub on: Vec<(String, String)>,
    /// Head of a function, `y = f(x)`.
    pub head: String,
    /// Text of a MATLAB function or truth table.
    pub code: String,
    /// Atomic: its inside is a chart of its own, a block inside the chart's block under the path of the state.
    pub atom: bool,
    /// What the names of its inputs, outputs and parameters stand for here; the same name if not told.
    pub map: Vec<(String, String)>,
    /// Hold the simulation when it is entered.
    pub stop: bool,
    pub pos: Option<[f64; 4]>,
    pub id: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trans {
    pub from: Option<usize>,
    pub to: usize,
    /// The state (or chart) that holds it: of a default transition the one it leads into.
    pub parent: Option<usize>,
    pub label: String,
    /// Hold the simulation when it is taken.
    pub stop: bool,
    /// Start, middle and end of the curve, measured from the parent.
    pub pts: Option<[f64; 6]>,
    pub id: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    pub data: Vec<Data>,
    pub states: Vec<State>,
    pub trans: Vec<Trans>,
    pub parallel: bool,
    /// Actions are written in the C-like language.
    pub c: bool,
    /// Enter the first states before the first step.
    pub initialize: bool,
    /// Runs together with the solver.
    pub continuous: bool,
    /// Every input event has a port of its own, as files of version 0.2.0 have it.
    pub ports: bool,
    pub form: Form,
}

/// Subsystems and charts inside the block of a chart follow its functions and atomic subcharts.
pub fn sync(b: &mut Block) {
    let text = b.get("Chart");
    if b.sub.is_none() && !text.lines().any(|l| l.trim() == "atomic" || l.trim_start().starts_with("simulink ")) {
        return;
    }
    let Ok(c) = Chart::parse(text) else { return };
    let mut s = b.sub.take().unwrap_or_default();
    let kinds = |b: &Block, k: &str| b.link.is_some() || b.kind == k;
    let want: Vec<(String, &str, &State)> = c.states.iter().enumerate().filter(|x| x.1.atom || x.1.kind == Kind::Diagram).map(|(i, x)| (c.path(i), if x.atom { "Chart" } else { "SubSystem" }, x)).collect();
    let fits = |b: &Block, w: &(String, &str, &State)| b.name == w.0 && kinds(b, w.1);
    let lost: Vec<_> = want.iter().filter(|w| !s.blocks.values().any(|b| fits(b, w))).collect();
    let spare: Vec<u32> = s.blocks.iter().filter(|(_, b)| !want.iter().any(|w| fits(b, w))).map(|x| *x.0).collect();
    match (&lost[..], &spare[..]) {
        // One that has gone and one that came is a new name.
        ([w], [k]) if kinds(&s.blocks[k], w.1) => s.blocks.get_mut(k).unwrap().name = w.0.clone(),
        _ => {
            spare.iter().for_each(|k| s.remove(*k));
            for (name, kind, _) in lost {
                let mut b = Block::new(super::spec(kind).unwrap());
                b.name = name.clone();
                if let Some(s) = &mut b.sub { *s = System::default() } else { b.set("Chart", "state A\nend\n") }
                s.add(b);
            }
        }
    }
    // Functions get the ports that their heads name.
    for (name, _, x) in want.iter().filter(|w| w.2.kind == Kind::Diagram) {
        let (_, ins, outs) = head(&x.head).unwrap_or_default();
        let Some(s) = s.blocks.values_mut().find(|b| b.name == *name && b.link.is_none()).and_then(|b| b.sub.as_mut()) else { continue };
        for (names, kind, x) in [(&ins, "Inport", 60.0), (&outs, "Outport", 360.0)] {
            for (i, n) in names.iter().enumerate().filter(|n| n.0 >= s.count(kind)).collect::<Vec<_>>() {
                let mut p = Block::new(super::spec(kind).unwrap());
                p.name = n.clone();
                p.move_to(x, 60.0 + 60.0 * i as f64);
                p.set("Port", &(i + 1).to_string());
                s.add(p);
            }
        }
    }
    b.sub = (!s.blocks.is_empty()).then_some(s);
}
pub fn word(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
/// Whether a quote after `before` begins a text rather than being a transpose.
pub(super) fn opens_text(before: Option<char>) -> bool {
    !before.is_some_and(|c| c.is_alphanumeric() || ")]}'_.".contains(c))
}
/// Position just after the bracket that closes the one at `i`.
pub(super) fn closing(c: &[char], i: usize) -> Option<usize> {
    let (o, mut d, mut j) = (c[i], 0, i);
    let q = match o {
        '(' => ')',
        '[' => ']',
        _ => '}',
    };
    while j < c.len() {
        match c[j] {
            '"' => j += 1 + c[j + 1..].iter().position(|x| *x == '"')?,
            '\'' if opens_text(j.checked_sub(1).map(|k| c[k])) => j += 1 + c[j + 1..].iter().position(|x| *x == '\'')?,
            x if x == o => d += 1,
            x if x == q => d -= 1,
            _ => {}
        }
        j += 1;
        if d == 0 {
            return Some(j);
        }
    }
    None
}
/// Event, condition, condition action and transition action of a label.
pub fn label(s: &str) -> R<(String, String, String, String)> {
    let (mut ev, mut cond, mut ca, mut ta) = (String::new(), String::new(), String::new(), String::new());
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            o @ ('[' | '{') => {
                let Some(j) = closing(&c, i) else { return err(format!("'{}' is missing in the transition '{s}'.", if o == '[' { ']' } else { '}' })) };
                let t: String = c[i + 1..j - 1].iter().collect();
                let (to, sep) = if o == '[' { (&mut cond, " && ") } else { (&mut ca, "\n") };
                if !to.is_empty() && !t.trim().is_empty() {
                    to.push_str(sep);
                }
                to.push_str(t.trim());
                i = j;
            }
            '/' if c.get(i + 1) == Some(&'*') => i += 2 + c[i + 2..].windows(2).position(|w| w == ['*', '/']).map_or(c.len(), |k| k + 2),
            '%' | '/' if c[i] == '%' || c.get(i + 1) == Some(&'/') => i += c[i..].iter().position(|x| *x == '\n').unwrap_or(c.len()),
            '/' => {
                let t: String = c[i + 1..].iter().collect::<String>().trim().into();
                let q: Vec<char> = t.chars().collect();
                // Braces around the whole action are optional.
                ta = if t.starts_with('{') && closing(&q, 0) == Some(q.len()) { t[1..t.len() - 1].trim().into() } else { t };
                break;
            }
            // Part of a temporal event such as after(2, sec).
            '(' => {
                let j = closing(&c, i).unwrap_or(c.len());
                ev.extend(&c[i..j]);
                i = j;
            }
            x => {
                ev.push(x);
                i += 1;
            }
        }
    }
    Ok((ev.trim().into(), cond, ca, ta))
}
/// `Off @ 1 2 #3`: name, numbers after `@`, number in the file.
fn placed(s: &str) -> (&str, Vec<f64>, u32) {
    let (s, id) = match s.rsplit_once('#') {
        Some((a, b)) if b.trim().parse::<u32>().is_ok() => (a, b.trim().parse().unwrap()),
        _ => (s, 0),
    };
    let (a, b) = s.split_once('@').unwrap_or((s, ""));
    (a.trim(), numbers(b).into_iter().filter(|v| v.is_finite()).collect(), id)
}
/// Name, inputs and outputs in the head of a function.
pub fn head(s: &str) -> Option<(String, Vec<String>, Vec<String>)> {
    let s = s.trim().trim_end_matches(';');
    let (out, r) = s.split_once('=').unwrap_or(("", s));
    let (name, ins) = r.split_once('(').map_or((r, ""), |(a, b)| (a, b.trim().trim_end_matches(')')));
    let list = |s: &str| s.split([',', ' ']).filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>();
    let (i, o) = (list(ins), list(out.trim().trim_start_matches('[').trim_end_matches(']')));
    (word(name.trim()) && i.iter().chain(&o).all(|n| word(n))).then(|| (name.trim().into(), i, o))
}
const ENTRY: u8 = 1;
const DURING: u8 = 2;
const EXIT: u8 = 4;
const BIND: u8 = 8;
/// `entry, on E: ` at the start of `s`: the kinds, the events, and what follows.
fn action(s: &str) -> Option<(u8, Vec<String>, &str)> {
    let (mut kinds, mut on, mut r) = (0, vec![], s.trim_start());
    loop {
        let n = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(r.len());
        let (w, rest) = r.split_at(n);
        r = rest.trim_start();
        match w {
            "entry" | "en" => kinds |= ENTRY,
            "during" | "du" => kinds |= DURING,
            "exit" | "ex" => kinds |= EXIT,
            "bind" => kinds |= BIND,
            "on" if rest.starts_with(' ') => {
                let (mut d, mut e) = (0, None);
                for (i, c) in r.char_indices() {
                    d += (c == '(') as i32 - (c == ')') as i32;
                    if d == 0 && (c == ':' || c == ',') {
                        e = Some(i);
                        break;
                    }
                    if ";=\n".contains(c) {
                        return None;
                    }
                }
                let e = e?;
                if !r.starts_with(|c: char| c.is_ascii_alphabetic()) {
                    return None;
                }
                on.push(r[..e].trim().to_string());
                r = &r[e..];
            }
            _ => return None,
        }
        if let Some(q) = r.strip_prefix(',') {
            r = q.trim_start();
        } else {
            return r.strip_prefix(':').filter(|q| !q.starts_with('=')).map(|q| (kinds, on, q));
        }
    }
}
/// Cut a line where a new action begins after a `;` or `,`.
fn pieces(l: &str) -> Vec<&str> {
    let c: Vec<(usize, char)> = l.char_indices().collect();
    let (mut o, mut from, mut i, mut d) = (vec![], 0, 0, 0);
    if action(l).is_some() {
        // The commas in `entry, during:` do not count.
        i = l.find(':').map_or(0, |k| c.iter().position(|x| x.0 == k).unwrap_or(0));
    }
    while i < c.len() {
        match c[i].1 {
            '%' => break,
            '/' if matches!(c.get(i + 1), Some((_, '/'))) => break,
            q @ ('"' | '\'') if q == '"' || opens_text(i.checked_sub(1).map(|k| c[k].1)) => match c[i + 1..].iter().position(|x| x.1 == q) {
                Some(n) => i += n + 1,
                None => break,
            },
            '(' | '[' | '{' => d += 1,
            ')' | ']' | '}' => d -= 1,
            ';' | ',' if d == 0 && action(&l[c[i].0 + 1..]).is_some() => {
                o.push(&l[from..=c[i].0]);
                from = c[i].0 + 1;
                // Go on behind the colon.
                i += l[from..].chars().position(|x| x == ':').unwrap_or(0);
            }
            _ => {}
        }
        i += 1;
    }
    o.push(&l[from..]);
    o
}
/// How many `if`, `for` and the like in `code` still wait for their `end`.
fn unclosed(code: &str) -> i32 {
    super::chart_code::tokens(code, false).map_or(0, |v| {
        let mut d = 0;
        v.iter().map(|t| match t.word() {
            Some("if" | "for" | "while" | "switch" | "try") => 1,
            Some("end") if d == 0 => -1,
            _ => {
                d += t.is("(") as i32 + t.is("{") as i32 + t.is("[") as i32 - t.is(")") as i32 - t.is("}") as i32 - t.is("]") as i32;
                0
            }
        }).sum()
    })
}

/// What a line starting with `|` continues.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    None,
    /// State, kinds, number of `on` actions at the end of its list.
    Act(usize, u8, usize),
    Trans(usize),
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
                // The inside of an atomic subchart does not see what is around it.
                Some(i) if self.states[i].atom => return None,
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
    /// Whether `i` is `up` or lies inside it.
    pub fn within(&self, i: usize, up: usize) -> bool {
        i == up || self.states[i].parent.is_some_and(|p| self.within(p, up))
    }
    pub fn kids(&self, up: Option<usize>) -> impl Iterator<Item = usize> + '_ {
        (0..self.states.len()).filter(move |i| self.states[*i].parent == up)
    }
    pub fn is_parallel(&self, up: Option<usize>) -> bool {
        up.map_or(self.parallel, |u| self.states[u].parallel)
    }
    /// Whether transition `k` starts at the inside of its source.
    pub fn inner(&self, k: usize) -> bool {
        let t = &self.trans[k];
        matches!((t.from, t.parent), (Some(f), Some(p)) if self.within(p, f)) && !self.states[t.from.unwrap()].kind.round()
    }
    /// The transitions that are tried together with `k`, in order.
    pub fn group(&self, k: usize) -> Vec<usize> {
        let t = &self.trans[k];
        (0..self.trans.len()).filter(|j| {
            let u = &self.trans[*j];
            u.from == t.from && if t.from.is_none() { u.parent == t.parent } else { self.inner(*j) == self.inner(k) }
        }).collect()
    }
    /// Give a function the data its head names.
    pub fn complete(&mut self, i: usize) {
        let Some((_, ins, outs)) = head(&self.states[i].head) else { return };
        for (n, scope) in ins.iter().map(|n| (n, Scope::Input)).chain(outs.iter().map(|n| (n, Scope::Output))) {
            match self.data.iter_mut().find(|d| d.owner == Some(i) && d.name == *n) {
                Some(d) => d.scope = scope,
                None => self.data.push(Data { owner: Some(i), ..Data::new(n, scope, "") }),
            }
        }
        self.data.retain(|d| d.owner != Some(i) || !matches!(d.scope, Scope::Input | Scope::Output) || ins.contains(&d.name) || outs.contains(&d.name));
    }
    pub fn parse(src: &str) -> R<Chart> {
        let mut o = Chart::default();
        let mut open: Vec<usize> = vec![];
        // Transitions may name states that come later.
        let mut later: Vec<(usize, String, String, Option<usize>, Trans)> = vec![];
        let mut watch: Vec<(usize, usize, String)> = vec![];
        let mut ranks: Vec<(usize, usize)> = vec![];
        let mut last = Last::None;
        for (n, raw) in src.lines().enumerate() {
            let l = raw.trim();
            let fail = |m: &str| -> MError { MError::new("Stateflow:parse", format!("Chart, line {}: {m}", n + 1)) };
            let up = open.last().copied();
            if let Some(t) = l.strip_prefix('|') {
                let t = t.strip_prefix(' ').unwrap_or(t);
                match (last, up) {
                    (Last::Act(i, k, m), _) => o.states[i].add(k, m, t),
                    (Last::Trans(k), _) => later[k].4.label += &format!("\n{t}"),
                    (_, Some(i)) if matches!(o.states[i].kind, Kind::Matlab | Kind::Table) => {
                        let c = &mut o.states[i].code;
                        *c += t;
                        c.push('\n');
                    }
                    _ => return Err(fail("there is nothing that this line continues.")),
                }
                continue;
            }
            if l.is_empty() {
                continue;
            }
            if let Last::Act(i, k, m) = last {
                // Comments between actions, and the insides of `if` and the like.
                if l.starts_with('%') || l.starts_with("//") || unclosed(o.states[i].part(k)) > 0 {
                    o.states[i].add(k, m, l);
                    continue;
                }
            }
            if l.starts_with('%') || l.starts_with("//") {
                continue;
            }
            let (first, rest) = l.split_once(char::is_whitespace).map_or((l, ""), |x| (x.0, x.1.trim()));
            if let Some((a, b)) = l.split_once("->").filter(|(a, _)| a.trim().chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')) {
                let b = b.trim();
                let e = b.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).unwrap_or(b.len());
                let mut t = Trans::default();
                let mut r = b[e..].trim();
                if let Some(q) = r.strip_prefix('@') {
                    let e = q.find(|c: char| !(c.is_ascii_digit() || " .-+".contains(c))).unwrap_or(q.len());
                    t.pts = numbers(&q[..e]).try_into().ok();
                    r = q[e..].trim();
                }
                if let Some(q) = r.strip_prefix('#') {
                    let e = q.find(|c: char| !c.is_ascii_digit()).unwrap_or(q.len());
                    t.id = q[..e].parse().unwrap_or(0);
                    r = q[e..].trim();
                }
                if let Some(q) = r.strip_prefix('*') {
                    let e = q.find(|c: char| !c.is_ascii_digit()).unwrap_or(q.len());
                    ranks.push((later.len(), q[..e].parse::<usize>().unwrap_or(0)));
                    r = q[e..].trim();
                }
                if let Some(q) = r.strip_prefix('!') {
                    (t.stop, r) = (true, q.trim());
                }
                t.label = r.into();
                last = Last::Trans(later.len());
                later.push((n + 1, a.trim().to_string(), b[..e].to_string(), up, t));
                continue;
            }
            // `entry, during: code` starts a list that further lines continue.
            if let Some(i) = up.filter(|i| o.states[*i].kind == Kind::State) {
                let v = pieces(l);
                let first = action(v[0]).is_some();
                if first || v.len() > 1 && last != Last::None {
                    for p in v {
                        match action(p) {
                            Some((kinds, on, code)) => {
                                let m = on.len();
                                o.states[i].on.extend(on.into_iter().map(|e| (e, String::new())));
                                last = Last::Act(i, kinds, m);
                                if !code.trim().is_empty() {
                                    o.states[i].add(kinds, m, code.trim());
                                }
                            }
                            None => if let Last::Act(i, k, m) = last { o.states[i].add(k, m, p.trim()) },
                        }
                    }
                    continue;
                }
            }
            let plain = !matches!(last, Last::Act(..));
            let inside = up.map(|i| o.states[i].kind);
            match first {
                "input" | "output" | "local" | "constant" | "parameter" | "temporary" | "store" | "event" if plain => {
                    let mut d = declare(first, rest).map_err(|m| fail(&m))?;
                    if matches!(d.0.scope, Scope::Input | Scope::Output) && inside.is_some_and(|k| !k.func()) || d.0.scope == Scope::EventIn && up.is_some() {
                        return Err(fail("inputs and outputs belong to the chart or to a function."));
                    }
                    d.0.owner = up;
                    if o.data.iter().any(|x| x.name == d.0.name && x.owner == up) {
                        return Err(fail(&format!("'{}' is not a new name.", d.0.name)));
                    }
                    if !d.1.is_empty() {
                        watch.push((n + 1, o.data.len(), d.1));
                    }
                    o.data.push(d.0);
                }
                "option" if up.is_none() && plain => match rest {
                    "C" | "c" => o.c = true,
                    "initialize" => o.initialize = true,
                    "continuous" => o.continuous = true,
                    "ports" => o.ports = true,
                    "table" => o.form = Form::States,
                    "truth" => o.form = Form::Truth,
                    _ => return Err(fail("an option is C, initialize, continuous, ports, table or truth.")),
                },
                "parallel" if rest.is_empty() && plain && inside.is_none_or(|k| k == Kind::State) => match up {
                    Some(i) => o.states[i].parallel = true,
                    None => o.parallel = true,
                },
                "atomic" if rest.is_empty() && plain && inside.is_some_and(|k| matches!(k, Kind::State | Kind::Box)) => o.states[up.unwrap()].atom = true,
                "map" if plain && up.is_some_and(|i| o.states[i].atom) => {
                    let (a, b) = rest.split_once('=').map_or((rest, ""), |(a, b)| (a.trim(), b.trim()));
                    let m = &mut o.states[up.unwrap()].map;
                    if !word(a) || b.is_empty() || m.iter().any(|m| m.0 == a) {
                        return Err(fail("a line such as 'map a = x' gives each name of the atomic subchart one meaning."));
                    }
                    m.push((a.into(), b.into()));
                }
                "break" if rest.is_empty() && plain && inside == Some(Kind::State) => o.states[up.unwrap()].stop = true,
                "subchart" if rest.is_empty() && plain && up.is_some() => o.states[up.unwrap()].sub = true,
                "state" | "junction" | "history" | "box" | "function" | "matlab" | "table" | "simulink" if !rest.is_empty() && (plain || word(placed(rest).0)) => {
                    let kind = Kind::new(first).unwrap();
                    let (name, p, id) = placed(rest);
                    let h = if kind.func() { name.to_string() } else { String::new() };
                    let name = if kind.func() { head(name).map(|h| h.0).unwrap_or_default() } else { name.to_string() };
                    if !word(&name) || o.states.iter().any(|s| s.parent == up && s.name == name) {
                        return Err(fail(&format!("'{}' is not a new name.", if name.is_empty() { &h } else { &name })));
                    }
                    if inside.is_some_and(|k| k.func() && !(k == Kind::Flow && kind == Kind::Junction)) {
                        return Err(fail("a function holds junctions and transitions only."));
                    }
                    let pos = match p[..] {
                        [x, y] if kind.round() => Some([x, y, 14.0, 14.0]),
                        [x, y, w, h] => Some([x, y, w.max(10.0), h.max(10.0)]),
                        _ => None,
                    };
                    o.states.push(State { name, parent: up, kind, pos, head: h, id, ..Default::default() });
                    last = Last::None;
                    if !kind.round() {
                        if open.len() > 50 {
                            return Err(fail("states are nested too deeply."));
                        }
                        open.push(o.states.len() - 1);
                    }
                }
                "end" if rest.is_empty() && !open.is_empty() => {
                    let i = up.unwrap();
                    if o.states[i].atom && (o.kids(up).next().is_some() || later.iter().any(|t| t.3 == up) || o.data.iter().any(|d| d.owner == up)) {
                        return Err(fail(&format!("the atomic '{}' holds nothing here; its inside is a chart of its own.", o.states[i].name)));
                    }
                    o.complete(open.pop().unwrap());
                    last = Last::None;
                }
                _ => match last {
                    Last::Act(i, k, m) => o.states[i].add(k, m, l),
                    _ => return Err(fail(&format!("cannot understand '{l}'."))),
                },
            }
        }
        if let Some(i) = open.pop() {
            return err_id("Stateflow:parse", format!("Chart: 'end' is missing for the {} '{}'.", o.states[i].kind.word(), o.states[i].name));
        }
        for (n, a, b, up, mut t) in later {
            let find = |s: &str| o.find(s, up).ok_or_else(|| MError::new("Stateflow:parse", format!("Chart, line {n}: there is no state '{s}'.")));
            t.from = if a.is_empty() || a == "default" { None } else { Some(find(&a)?) };
            t.to = find(&b)?;
            t.parent = up;
            for i in t.from.iter().chain([&t.to]) {
                let k = o.states[*i].kind;
                if k.func() || k == Kind::Box || k == Kind::History && t.from == Some(*i) {
                    return err_id("Stateflow:parse", format!("Chart, line {n}: a transition cannot {} the {} '{}'.", if t.from == Some(*i) { "leave" } else { "lead to" }, k.word(), o.states[*i].name));
                }
            }
            label(&t.label).map_err(|e| MError::new("Stateflow:parse", format!("Chart, line {n}: {}", e.msg)))?;
            o.trans.push(t);
        }
        // Those with numbers change places among themselves.
        for (k, _) in &ranks {
            let at: Vec<usize> = o.group(*k).into_iter().filter(|j| ranks.iter().any(|r| r.0 == *j)).collect();
            if at[0] == *k {
                let mut v = at.clone();
                v.sort_by_key(|j| ranks.iter().find(|r| r.0 == *j).unwrap().1);
                let v: Vec<Trans> = v.into_iter().map(|j| o.trans[j].clone()).collect();
                at.into_iter().zip(v).for_each(|(j, t)| o.trans[j] = t);
            }
        }
        for (n, d, s) in watch.into_iter().filter(|w| w.2 != ".") {
            o.data[d].active = Some(o.find(&s, None).ok_or_else(|| MError::new("Stateflow:parse", format!("Chart, line {n}: there is no state '{s}'.")))?);
        }
        o.formed()?;
        Ok(o)
    }
    pub fn to_text(&self) -> String {
        let mut o = String::new();
        for (on, w) in [(self.c, "C"), (self.initialize, "initialize"), (self.continuous, "continuous"), (self.ports, "ports"), (self.form != Form::Diagram, self.form.word())] {
            if on {
                o += &format!("option {w}\n");
            }
        }
        if self.parallel {
            o += "parallel\n";
        }
        // Where the places of transitions in the text do not tell their order, numbers do.
        let mut v = vec![];
        self.written(None, &mut v);
        let ranks: Vec<usize> = (0..self.trans.len()).map(|k| {
            let g = self.group(k);
            let at = |j: &usize| v.iter().position(|x| x == j);
            if g.is_sorted_by_key(at) { 0 } else { g.iter().position(|j| *j == k).unwrap() + 1 }
        }).collect();
        self.below(None, 0, &ranks, &mut o);
        o
    }
    fn written(&self, up: Option<usize>, o: &mut Vec<usize>) {
        self.kids(up).for_each(|i| self.written(Some(i), o));
        o.extend((0..self.trans.len()).filter(|k| self.trans[*k].parent == up));
    }
    /// Let two states of the same parent change places in the order.
    pub fn swap(&mut self, a: usize, b: usize) {
        self.states.swap(a, b);
        let new = |i: &mut usize| *i = if *i == a { b } else if *i == b { a } else { *i };
        self.states.iter_mut().filter_map(|s| s.parent.as_mut()).for_each(new);
        self.data.iter_mut().flat_map(|d| [&mut d.owner, &mut d.active]).flatten().for_each(new);
        for t in &mut self.trans {
            new(&mut t.to);
            t.from.iter_mut().chain(&mut t.parent).for_each(new);
        }
    }
    /// Take a state away with everything inside it.
    pub fn remove(&mut self, i: usize) {
        let gone: Vec<bool> = (0..self.states.len()).map(|j| self.within(j, i)).collect();
        let new: Vec<usize> = gone.iter().scan(0, |n, g| { let k = *n; *n += !*g as usize; Some(k) }).collect();
        let lost = |x: Option<usize>| x.is_some_and(|x| gone[x]);
        self.trans.retain(|t| !gone[t.to] && !lost(t.from) && !lost(t.parent));
        self.data.retain(|d| !lost(d.owner));
        for d in self.data.iter_mut().filter(|d| lost(d.active)) {
            (d.active, d.tells) = (None, Tells::Own);
        }
        let mut j = 0;
        self.states.retain(|_| { j += 1; !gone[j - 1] });
        self.states.iter_mut().filter_map(|s| s.parent.as_mut()).for_each(|x| *x = new[*x]);
        self.data.iter_mut().flat_map(|d| [&mut d.owner, &mut d.active]).flatten().for_each(|x| *x = new[*x]);
        for t in &mut self.trans {
            t.to = new[t.to];
            t.from.iter_mut().chain(&mut t.parent).for_each(|x| *x = new[*x]);
        }
    }
    /// The declarations of a state or of the chart, one on each line. What the head of a function names is left out.
    pub fn declarations(&self, up: Option<usize>) -> String {
        self.data.iter().filter(|d| d.owner == up && !self.named(d)).map(|d| self.declared(d) + "\n").collect()
    }
    fn named(&self, d: &Data) -> bool {
        d.owner.is_some() && matches!(d.scope, Scope::Input | Scope::Output)
    }
    /// Replace those declarations.
    pub fn declare(&mut self, up: Option<usize>, text: &str) -> R<()> {
        let mut new: Vec<Data> = self.data.iter().filter(|d| d.owner == up && self.named(d)).cloned().collect();
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let bad = |m: &str| MError::new("Stateflow:parse", format!("'{l}': {m}"));
            let (k, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
            if !["input", "output", "local", "constant", "parameter", "temporary", "store", "event"].contains(&k) {
                return Err(bad("a line starts with input, output, local, constant, parameter, temporary, store or event."));
            }
            let (mut d, a) = declare(k, rest.trim()).map_err(|m| bad(&m))?;
            if up.is_some() && matches!(d.scope, Scope::Input | Scope::Output | Scope::EventIn) {
                return Err(bad("inputs and outputs belong to the chart or to the head of a function."));
            }
            if new.iter().any(|x| x.name == d.name) {
                return Err(bad("the name is used twice."));
            }
            if !a.is_empty() && a != "." {
                d.active = Some(self.find(&a, None).ok_or_else(|| bad("there is no such state."))?);
            }
            d.owner = up;
            new.push(d);
        }
        self.data.retain(|d| d.owner != up);
        self.data.extend(new);
        Ok(())
    }
    /// Take what the names inside an atomic state stand for, `a = x` on each line.
    pub fn mapped(&mut self, i: usize, text: &str) -> R<()> {
        let mut v = vec![];
        for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            match l.split_once('=').map(|(a, b)| (a.trim(), b.trim())) {
                Some((a, b)) if word(a) && !b.is_empty() => v.push((a.to_string(), b.to_string())),
                _ => return err(format!("'{l}' must look like name = value.")),
            }
        }
        self.states[i].map = v;
        Ok(())
    }
    /// Put inputs, outputs and output events in the order of `names`.
    pub fn sort_ports(&mut self, names: &[&str]) {
        for scope in [Scope::Input, Scope::Output, Scope::EventOut] {
            let at: Vec<usize> = (0..self.data.len()).filter(|i| self.data[*i].owner.is_none() && self.data[*i].scope == scope).collect();
            let mut v: Vec<Data> = at.iter().map(|i| self.data[*i].clone()).collect();
            v.sort_by_key(|d| names.iter().position(|n| *n == d.name).unwrap_or(names.len()));
            at.into_iter().zip(v).for_each(|(i, d)| self.data[i] = d);
        }
    }
    /// The subchart whose sheet shows what lies in `up`.
    pub fn sheet(&self, up: Option<usize>) -> Option<usize> {
        let i = up?;
        if self.states[i].sub { up } else { self.sheet(self.states[i].parent) }
    }
    fn below(&self, up: Option<usize>, d: usize, ranks: &[usize], o: &mut String) {
        let pad = "  ".repeat(d);
        let number = |id: u32| if id > 0 { format!(" #{id}") } else { String::new() };
        for x in self.data.iter().filter(|x| x.owner == up) {
            *o += &format!("{pad}{}\n", self.declared(x));
        }
        for i in self.kids(up) {
            let s = &self.states[i];
            let p = match s.pos {
                Some([x, y, _, _]) if s.kind.round() => format!(" @ {} {}", short(x), short(y)),
                Some(p) => format!(" @ {} {} {} {}", short(p[0]), short(p[1]), short(p[2]), short(p[3])),
                None => String::new(),
            };
            *o += &format!("{pad}{} {}{p}{}\n", s.kind.word(), if s.kind.func() { &s.head } else { &s.name }, number(s.id));
            if s.kind.round() {
                continue;
            }
            for (on, w) in [(s.parallel, "parallel"), (s.sub, "subchart"), (s.atom, "atomic"), (s.stop, "break")] {
                if on {
                    *o += &format!("{pad}  {w}\n");
                }
            }
            for (a, b) in &s.map {
                *o += &format!("{pad}  map {a} = {b}\n");
            }
            for l in s.code.lines() {
                *o += format!("{pad}  | {l}").trim_end();
                o.push('\n');
            }
            // Data come first: later lines would continue an action.
            for x in self.data.iter().filter(|x| x.owner == Some(i)) {
                *o += &format!("{pad}  {}\n", self.declared(x));
            }
            for (k, c) in s.actions() {
                let mut open = String::new();
                for (j, l) in c.trim().lines().enumerate() {
                    if j == 0 {
                        *o += format!("{pad}  {k}: {}", l.trim()).trim_end();
                    } else {
                        *o += &format!("{pad}    {}{}", if unclosed(&open) > 0 && l.trim() != "" && !l.trim().starts_with('|') || !clash(l.trim()) { "" } else { "| " }, l.trim());
                    }
                    open += l;
                    open.push('\n');
                    o.push('\n');
                }
            }
            let mut t = String::new();
            self.below(Some(i), d + 1, ranks, &mut t);
            // The data are there already.
            let n = self.data.iter().filter(|x| x.owner == Some(i)).count();
            t.lines().skip(n).for_each(|l| {
                *o += l;
                o.push('\n');
            });
            *o += &format!("{pad}end\n");
        }
        for (k, t) in self.trans.iter().enumerate().filter(|t| t.1.parent == up) {
            let from = t.from.map_or(String::new(), |f| format!("{} ", self.path(f)));
            let p = t.pts.map_or(String::new(), |p| format!(" @ {}", p.map(short).join(" ")));
            let n = if ranks[k] > 0 { format!(" *{}", ranks[k]) } else { String::new() };
            *o += format!("{pad}{from}-> {}{p}{}{n}{} {}", self.path(t.to), number(t.id), if t.stop { " !" } else { "" }, t.label.trim().replace('\n', &format!("\n{pad}  | "))).trim_end();
            o.push('\n');
        }
    }
    fn declared(&self, d: &Data) -> String {
        let mut o = format!("{} {}", d.scope.word(), d.name);
        if d.scope.event() {
            o += &if d.init.is_empty() { String::new() } else { format!(" {}", d.init) };
        }
        if !d.size.is_empty() {
            o += &format!(" ({})", d.size);
        }
        if !d.ty.is_empty() {
            o += &if word(&d.ty) { format!(" {}", d.ty) } else { format!(" '{}'", d.ty) };
        }
        if d.first != 0 {
            o += &format!(" first {}", d.first);
        }
        if d.continuous {
            o += " continuous";
        }
        if d.told() {
            o += &format!(" {} {}", ["active", "childof", "leafof"][d.tells as usize], d.active.map_or(".".into(), |a| self.path(a)));
        }
        if d.id > 0 {
            o += &format!(" #{}", d.id);
        }
        if !d.scope.event() && !d.init.is_empty() {
            o += &format!(" = {}", d.init.replace('\n', " "));
        }
        o
    }
    /// Where the places of things inside `up` are measured from. A subchart has a sheet of its own.
    pub fn base(&self, up: Option<usize>) -> [f64; 2] {
        match up {
            Some(i) if !self.states[i].sub => {
                let (o, p) = (self.base(self.states[i].parent), self.states[i].pos.unwrap_or_default());
                [o[0] + p[0], o[1] + p[1]]
            }
            _ => [0.0; 2],
        }
    }
    /// Left, top, width and height on its sheet.
    pub fn rect(&self, i: usize) -> [f64; 4] {
        let s = &self.states[i];
        let (o, p) = (self.base(s.parent), s.pos.unwrap_or([0.0, 0.0, 14.0, 14.0]));
        [o[0] + p[0], o[1] + p[1], if s.kind.round() { 14.0 } else { p[2] }, if s.kind.round() { 14.0 } else { p[3] }]
    }
    /// Start, middle and end of a transition.
    pub fn curve(&self, k: usize) -> [[f64; 2]; 3] {
        let t = &self.trans[k];
        if let Some(p) = t.pts {
            let o = self.base(t.parent);
            return [[o[0] + p[0], o[1] + p[1]], [o[0] + p[2], o[1] + p[3]], [o[0] + p[4], o[1] + p[5]]];
        }
        // What a subchart hides is drawn at its border.
        let sheet = self.sheet(t.parent);
        let seen = |i: usize| std::iter::successors(Some(i), |i| self.states[*i].parent).find(|i| self.sheet(self.states[*i].parent) == sheet);
        let b = self.rect(seen(t.to).unwrap_or(t.to));
        let straight = |p: [f64; 2], q: [f64; 2]| [p, [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0], q];
        let Some(f) = t.from else {
            let q = [b[0] + b[2].min(60.0) * 0.4, b[1]];
            return [[q[0] - 16.0, q[1] - 20.0], [q[0] - 3.0, q[1] - 14.0], q];
        };
        let Some(g) = seen(f) else {
            // From the subchart itself, around the sheet.
            let y = b[1] + b[3] / 2.0;
            return straight([b[0] - 40.0, y], [b[0], y]);
        };
        let a = self.rect(g);
        if f == t.to {
            let q = [a[0] + a[2], a[1]];
            return if self.inner(k) { [[q[0], q[1] + 14.0], [q[0] - 30.0, q[1] + 24.0], [q[0] - 18.0, q[1]]] } else { [[q[0] - 18.0, q[1]], [q[0] + 12.0, q[1] - 16.0], [q[0], q[1] + 14.0]] };
        }
        if self.within(t.to, f) {
            let y = b[1] + b[3] / 2.0;
            return if self.inner(k) { straight([a[0], y], [b[0], y]) } else { [[a[0], y - 14.0], [a[0] - 26.0, y - 4.0], [b[0], y]] };
        }
        if self.within(f, t.to) {
            let y = a[1] + a[3] / 2.0;
            return if t.parent == Some(t.to) { straight([a[0] + a[2], y], [b[0] + b[2], y]) } else { [[a[0] + a[2], y], [b[0] + b[2] + 26.0, y - 4.0], [b[0] + b[2], y - 14.0]] };
        }
        // Several transitions between two states run side by side.
        let same: Vec<usize> = (0..self.trans.len()).filter(|j| self.trans[*j].from.is_some_and(|g| (g, self.trans[*j].to) == (f, t.to) || (self.trans[*j].to, g) == (f, t.to))).collect();
        let mid = |r: [f64; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        let (p, q) = (mid(a), mid(b));
        let n = (q[0] - p[0]).hypot(q[1] - p[1]).max(1e-9);
        let lane = (same.iter().position(|j| *j == k).unwrap_or(0) as f64 - (same.len() as f64 - 1.0) / 2.0) * if f < t.to { 22.0 } else { -22.0 };
        let side = [-(q[1] - p[1]) / n * lane, (q[0] - p[0]) / n * lane];
        let (p, q) = ([p[0] + side[0], p[1] + side[1]], [q[0] + side[0], q[1] + side[1]]);
        straight(border(a, p, q), border(b, q, p))
    }
    /// Give a place to states that have none.
    pub fn layout(&mut self) {
        self.place(None);
    }
    fn place(&mut self, up: Option<usize>) -> (f64, f64) {
        let kids: Vec<usize> = self.kids(up).collect();
        let n = (kids.iter().filter(|i| self.states[**i].pos.is_none()).count() as f64).sqrt().ceil().max(1.0) as usize;
        // Below what already has a place, and below the text of the parent.
        let head = up.map_or(30.0, |u| 34.0 + 14.0 * self.lines(u).len() as f64);
        let placed = |s: &Chart| kids.iter().filter_map(|i| s.states[*i].pos).map(|p| p[1] + p[3]).fold(0.0, f64::max);
        let mut y = if placed(self) > 0.0 { placed(self) + 60.0 } else { head };
        let (mut x, mut tall, mut k) = (40.0, 0.0f64, 0);
        for i in &kids {
            let inner = if self.states[*i].kind.round() { (14.0, 14.0) } else { self.place(Some(*i)) };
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
        let own = up.map_or(0.0, |u| self.states[u].name.len().max(self.states[u].head.len() + 4) as f64 * 8.0);
        let w = (text.max(own) + 24.0).max(100.0).max(if kids.is_empty() { 0.0 } else { edge(|p| p[0] + p[2]) + 30.0 });
        (w, (head + 12.0).max(56.0).max(if kids.is_empty() { 0.0 } else { edge(|p| p[1] + p[3]) + 24.0 }))
    }
    /// The actions of a state as shown in its box.
    pub fn lines(&self, i: usize) -> Vec<String> {
        let s = &self.states[i];
        if s.kind.func() {
            return s.code.lines().map(String::from).collect();
        }
        s.actions().into_iter().flat_map(|(k, c)| c.lines().enumerate().map(|(j, l)| if j == 0 { format!("{k}: {l}") } else { format!("   {l}") }).collect::<Vec<_>>()).collect()
    }
    fn list(&self, s: Scope) -> Vec<String> {
        self.data.iter().filter(|d| d.scope == s && d.owner.is_none()).map(|d| d.name.clone()).collect()
    }
}
/// Where the way from a point in a box to another point crosses its border.
fn border(r: [f64; 4], from: [f64; 2], to: [f64; 2]) -> [f64; 2] {
    let d = [to[0] - from[0], to[1] - from[1]];
    let t = |k: usize| if d[k] > 0.0 { (r[k] + r[k + 2] - from[k]) / d[k] } else if d[k] < 0.0 { (r[k] - from[k]) / d[k] } else { f64::INFINITY };
    let k = t(0).min(t(1));
    if k.is_finite() { [from[0] + d[0] * k.clamp(0.0, 1.0), from[1] + d[1] * k.clamp(0.0, 1.0)] } else { from }
}
/// A coordinate without needless digits.
fn short(v: f64) -> String {
    let v = (v * 100.0).round() / 100.0;
    if v == 0.0 { "0".into() } else { v.to_string() }
}
/// Whether a line of code would be read as something else.
fn clash(l: &str) -> bool {
    let first = l.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or("");
    l.is_empty() || l.starts_with('|') || l.contains("->") || first == "end" || Kind::new(first).is_some() || action(l).is_some() || pieces(l).len() > 1
}
/// A declaration after its first word. Also returns the state whose activity it tells.
fn declare(kind: &str, s: &str) -> Result<(Data, String), String> {
    if kind == "event" {
        let (s, _, id) = placed(s);
        let (name, v) = s.split_once(' ').unwrap_or((s, ""));
        let v = v.trim().trim_end_matches(';').trim();
        let scope = match v {
            "" | "rising" | "falling" | "either" | "call" => Scope::EventIn,
            "output" | "output either" => Scope::EventOut,
            "local" => Scope::EventLocal,
            _ => return Err("an event is rising, falling, either, call, local or output.".into()),
        };
        if !word(name) {
            return Err(format!("'{name}' is not a new name."));
        }
        return Ok((Data { id, ..Data::new(name, scope, v) }, String::new()));
    }
    let scope = [Scope::Input, Scope::Output, Scope::Local, Scope::Constant, Scope::Parameter, Scope::Temp, Scope::Store].into_iter().find(|s| s.word() == kind).unwrap();
    // The value begins at the first `=` outside brackets and quotes.
    let (mut depth, mut quote, mut eq) = (0, false, None);
    for (i, c) in s.char_indices() {
        match c {
            '\'' => quote = !quote,
            '(' | '[' if !quote => depth += 1,
            ')' | ']' if !quote => depth -= 1,
            '=' if depth == 0 && !quote => {
                eq = Some(i);
                break;
            }
            _ => {}
        }
    }
    let (l, init) = eq.map_or((s, ""), |i| (&s[..i], &s[i + 1..]));
    let l = l.trim().trim_end_matches(';');
    let n = l.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(l.len());
    let mut d = Data::new(&l[..n], scope, init.trim().trim_end_matches(';').trim());
    if !word(&d.name) {
        return Err(format!("'{}' is not a new name.", l.trim()));
    }
    let (mut r, mut active) = (l[n..].trim(), String::new());
    while !r.is_empty() {
        let c: Vec<char> = r.chars().collect();
        let (t, rest): (String, String) = match c[0] {
            '(' => {
                let e = closing(&c, 0).ok_or("')' is missing.")?;
                (c[..e].iter().collect(), c[e..].iter().collect())
            }
            '\'' => {
                let e = c[1..].iter().position(|x| *x == '\'').ok_or("a quote is missing.")? + 2;
                (c[..e].iter().collect(), c[e..].iter().collect())
            }
            _ => {
                let e = c.iter().position(|x| x.is_whitespace() || *x == '(').unwrap_or(c.len());
                (c[..e].iter().collect(), c[e..].iter().collect())
            }
        };
        let mut skip = 0;
        let next = rest.trim().split_whitespace().next().unwrap_or("").to_string();
        match t.as_str() {
            "continuous" => d.continuous = true,
            "first" => {
                d.first = next.parse().map_err(|_| "'first' needs a whole number.")?;
                skip = next.len();
            }
            "active" | "childof" | "leafof" => {
                if next.is_empty() {
                    return Err(format!("'{t}' needs the name of a state{}.", if t == "active" { "" } else { ", or a dot for the chart" }));
                }
                d.tells = match t.as_str() {
                    "active" => Tells::Own,
                    "childof" => Tells::Child,
                    _ => Tells::Leaf,
                };
                skip = next.len();
                active = next;
            }
            t if t.starts_with('(') => d.size = t[1..t.len() - 1].trim().into(),
            t if t.starts_with('\'') => d.ty = t.trim_matches('\'').into(),
            t if t.starts_with('#') && t[1..].parse::<u32>().is_ok() => d.id = t[1..].parse().unwrap(),
            t if word(t) && d.ty.is_empty() => d.ty = t.into(),
            t => return Err(format!("cannot understand '{t}'.")),
        }
        let left = rest.trim()[skip..].trim().to_string();
        r = &l[l.len() - left.len()..];
    }
    Ok((d, active))
}
impl State {
    /// The actions with their names, empty ones left out.
    pub fn actions(&self) -> Vec<(String, &str)> {
        let v = [("bind", &self.bind), ("entry", &self.entry), ("during", &self.during), ("exit", &self.exit)];
        v.into_iter().map(|(k, c)| (k.to_string(), c.as_str())).chain(self.on.iter().map(|(e, c)| (format!("on {e}"), c.as_str()))).filter(|x| !x.1.is_empty()).collect()
    }
    fn part(&self, kinds: u8) -> &str {
        match kinds {
            k if k & ENTRY > 0 => &self.entry,
            k if k & DURING > 0 => &self.during,
            k if k & EXIT > 0 => &self.exit,
            k if k & BIND > 0 => &self.bind,
            _ => self.on.last().map_or("", |x| &x.1),
        }
    }
    fn add(&mut self, kinds: u8, on: usize, c: &str) {
        let n = self.on.len() - on;
        let own = [(ENTRY, &mut self.entry), (DURING, &mut self.during), (EXIT, &mut self.exit), (BIND, &mut self.bind)];
        for t in own.into_iter().filter(|x| kinds & x.0 > 0).map(|x| x.1).chain(self.on[n..].iter_mut().map(|x| &mut x.1)) {
            if !t.is_empty() {
                t.push('\n');
            }
            t.push_str(c);
        }
    }
    /// Take the actions from the lines below the name in a label.
    pub fn read_actions(&mut self, body: &str) {
        // Actions before any key word are entry actions.
        let (mut kinds, mut on) = (ENTRY, 0);
        for l in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if unclosed(if kinds + on as u8 > 0 { self.part(kinds) } else { "" }) > 0 {
                self.add(kinds, on, l);
                continue;
            }
            for p in pieces(l) {
                let code = match action(p) {
                    Some((k, e, code)) => {
                        (kinds, on) = (k, e.len());
                        self.on.extend(e.into_iter().map(|e| (e, String::new())));
                        code
                    }
                    None => p,
                };
                if !code.trim().is_empty() {
                    self.add(kinds, on, code.trim());
                }
            }
        }
    }
}
fn read(src: &str) -> Chart {
    Chart::parse(src).unwrap_or_else(|_| {
        // While it is being written, the declarations alone tell the ports.
        let d: String = src.lines().filter(|l| ["input ", "output ", "event ", "option "].iter().any(|k| l.starts_with(k))).map(|l| format!("{l}\n")).collect();
        Chart::parse(&d).unwrap_or_default()
    })
}
/// Names of the input and output ports: data first, then events.
pub fn names(src: &str) -> (Vec<String>, Vec<String>) {
    let c = read(src);
    let (mut i, mut o) = (c.list(Scope::Input), c.list(Scope::Output));
    if c.ports {
        i.extend(c.list(Scope::EventIn));
    }
    o.extend(c.list(Scope::EventOut));
    (i, o)
}
pub fn ports(src: &str) -> (usize, usize) {
    let (i, o) = names(src);
    (i.len(), o.len())
}
/// Whether input events arrive together at a trigger port.
pub fn triggered(src: &str) -> bool {
    let c = read(src);
    !c.ports && c.data.iter().any(|d| d.scope == Scope::EventIn)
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
    #[test]
    fn order_of_transitions() {
        let src = "state A\n  state A1\n  end\n  state A2\n  end\n  A1 -> A2 *2 [x]\n  -> A1\nend\nstate B\nend\nA.A1 -> B *1\n-> A\n";
        let mut c = Chart::parse(src).unwrap();
        let first = |c: &Chart| { let k = c.trans.iter().position(|t| t.label == "[x]").unwrap(); c.path(c.trans[c.group(k)[0]].to) };
        assert_eq!(first(&c), "B");
        assert!(c.to_text().contains("A.A1 -> A.A2 *2 [x]") && c.to_text().contains("A.A1 -> B *1\n"));
        assert_eq!(first(&Chart::parse(&c.to_text()).unwrap()), "B");
        assert_eq!(first(&Chart::parse(&src.replace(" *1", "").replace(" *2", "")).unwrap()), "A.A2");
        let (a, b) = (c.find("A", None).unwrap(), c.find("B", None).unwrap());
        c.swap(a, b);
        assert!(c.to_text().starts_with("state B\nend\nstate A\n  state A1\n") && first(&c) == "B");
    }
    #[test]
    fn richer_language() {
        let src = "option C\noption initialize\nparallel\nlocal m (2,3) int32 first 1 #4 = [1 2 3; 4 5 6]\nlocal q 'fixdt(1,16)' = 'a=b'\noutput on boolean active A.B\nevent E local #9\nstate A @ 1.5 2 100 60 #7\n  parallel\n  local k = 0\n  entry: if k > 0\n  y = 1;\n  end\n  | end = 3;\n  en, on after(3, sec): z = 1; ex: q = 2;\n  state B\n  end\n  history H @ 3 4\n  A -> A.B @ 1 2 3 4 5 6 #8 [x > 0\n  | && y]{a = 1;}\nend\nfunction [a, b] = f(x, y)\n  temporary t = 0\n  junction J1\n  -> J1 {a = x}\nend\nmatlab y = g(x)\n  | function y = g(x)\n  | \n  |   y = x;\n  | end\nend\n";
        let c = Chart::parse(src).unwrap();
        let a = &c.states[0];
        assert_eq!((a.entry.as_str(), a.exit.as_str(), a.id, a.parallel), ("if k > 0\ny = 1;\nend\nend = 3;\nz = 1;", "q = 2;", 7, true));
        assert_eq!(a.on, [("after(3, sec)".to_string(), "z = 1;".to_string())]);
        assert_eq!((c.data[0].size.as_str(), c.data[0].ty.as_str(), c.data[0].first, c.data[0].init.as_str()), ("2,3", "int32", 1, "[1 2 3; 4 5 6]"));
        assert_eq!((c.data[1].ty.as_str(), c.data[1].init.as_str(), c.data[2].active), ("fixdt(1,16)", "'a=b'", Some(1)));
        assert_eq!(c.trans[0].label, "[x > 0\n&& y]{a = 1;}");
        assert!(c.inner(0));
        assert_eq!(c.data.iter().filter(|d| d.owner == c.find("f", None)).count(), 5);
        assert_eq!(c.states.last().unwrap().code, "function y = g(x)\n\n  y = x;\nend\n");
        assert_eq!(Chart::parse(&c.to_text()).unwrap(), c, "{}", c.to_text());
        let mut s = State::default();
        s.read_actions("a = 1;\ndu, ex: b = 2; on E: c = 3;\nd = 4; /* x */");
        assert_eq!((s.entry.as_str(), s.during.as_str(), s.exit.as_str(), s.on[0].1.as_str()), ("a = 1;", "b = 2;", "b = 2;", "c = 3;\nd = 4; /* x */"));
        for l in ["E", "[a']{b}", "/* no */[x[1] > 2]{y = '}'}/{z}", "%c\nE|F[x]"] {
            label(l).unwrap();
        }
        assert_eq!(label("/* no */[x[1] > 2]{y = '}'}/{z}").unwrap(), ("".into(), "x[1] > 2".into(), "y = '}'".into(), "z".into()));
    }
}
