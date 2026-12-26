//! The action languages of charts, turned into ordinary functions.
//!
//! Data of the chart become variables of the function. What needs the chart itself (events,
//! its functions, `in`, times) becomes a call of `chart_`, which `chart_run` answers.
use super::chart::{head, opens_text, Chart, Kind, Scope};
use super::mask::Vars;
use crate::interp::{function_from, Interp, UserFunc};
use crate::value::*;
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    Id(String),
    Num(String),
    /// With its quotes.
    Text(String),
    Op(&'static str),
    Line,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tok {
    pub t: T,
    /// Preceded by a space.
    pub gap: bool,
}
impl Tok {
    pub fn word(&self) -> Option<&str> {
        if let T::Id(s) = &self.t { Some(s) } else { None }
    }
    pub fn is(&self, op: &str) -> bool {
        matches!(&self.t, T::Op(o) if *o == op)
    }
}
const OPS: [&str; 52] = [
    "<<", ">>", "%%", "==", "~=", "!=", "<=", ">=", "<>", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "^=", "|=", "&=", ":=", ".*", "./", ".^", ".\\", ".'", "+", "-", "*", "/", "\\", "^", "=", "<", ">", "&", "|", "~", "!", "(", ")", "[", "]", "{", "}", ",", ";", ":", ".", "'", "@", "?",
];
pub fn tokens(src: &str, c_lang: bool) -> R<Vec<Tok>> {
    let c: Vec<char> = src.chars().collect();
    let (mut o, mut i, mut gap) = (vec![], 0, false);
    let line = |i: usize| i + c[i..].iter().position(|x| *x == '\n').unwrap_or(c.len() - i);
    while i < c.len() {
        let two = c.get(i + 1).copied().unwrap_or(' ');
        let a = i;
        let t = match c[i] {
            '\n' => {
                i += 1;
                T::Line
            }
            x if x.is_whitespace() => {
                (i, gap) = (i + 1, true);
                continue;
            }
            '%' if !(c_lang && two == '%') => {
                i = line(i);
                continue;
            }
            '/' if two == '/' => {
                i = line(i);
                continue;
            }
            '/' if two == '*' => {
                i = c[i + 2..].windows(2).position(|w| w == ['*', '/']).map_or(c.len(), |k| i + k + 4);
                gap = true;
                continue;
            }
            '.' if two == '.' && c.get(i + 2) == Some(&'.') => {
                (i, gap) = ((line(i) + 1).min(c.len()), true);
                continue;
            }
            q @ ('\'' | '"') if q == '"' || opens_text(i.checked_sub(1).map(|k| c[k])) => {
                i += 1;
                loop {
                    match c.get(i) {
                        None | Some('\n') => return err(format!("a quote is missing in '{src}'.")),
                        // A doubled quote stands for one.
                        Some(x) if *x == q && c.get(i + 1) == Some(&q) => i += 2,
                        Some(x) if *x == q => break,
                        _ => i += 1,
                    }
                }
                i += 1;
                T::Text(c[a..i].iter().collect())
            }
            x if x.is_alphabetic() || x == '_' => {
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                T::Id(c[a..i].iter().collect())
            }
            '0' if matches!(two, 'x' | 'X') && c.get(i + 2).is_some_and(|d| d.is_ascii_hexdigit()) => {
                i += 2;
                while i < c.len() && c[i].is_ascii_hexdigit() {
                    i += 1;
                }
                let s: String = c[a + 2..i].iter().collect();
                T::Num(u64::from_str_radix(&s, 16).map_err(|_| MError::new("", format!("the number 0x{s} is too large.")))?.to_string())
            }
            x if x.is_ascii_digit() || x == '.' && two.is_ascii_digit() => {
                let digits = |i: &mut usize| while *i < c.len() && c[*i].is_ascii_digit() { *i += 1 };
                digits(&mut i);
                if c.get(i) == Some(&'.') && !c.get(i + 1).is_some_and(|d| "*/\\^'".contains(*d)) {
                    i += 1;
                    digits(&mut i);
                }
                if matches!(c.get(i), Some('e' | 'E')) {
                    let k = i + 1 + matches!(c.get(i + 1), Some('+' | '-')) as usize;
                    if c.get(k).is_some_and(|d| d.is_ascii_digit()) {
                        i = k;
                        digits(&mut i);
                    }
                }
                let n = c[a..i].iter().collect();
                if c_lang && matches!(c.get(i), Some('f' | 'F')) {
                    i += 1;
                }
                T::Num(n)
            }
            x => match OPS.iter().find(|o| o.chars().enumerate().all(|(k, q)| c.get(i + k) == Some(&q))) {
                Some(op) => {
                    i += op.len();
                    T::Op(op)
                }
                None => return err(format!("'{x}' is not understood.")),
            },
        };
        o.push(Tok { t, gap });
        gap = false;
    }
    Ok(o)
}
/// Position after the bracket that closes the one at `i`.
fn shut(v: &[Tok], i: usize) -> R<usize> {
    let mut d = 0;
    for (k, t) in v.iter().enumerate().skip(i) {
        d += (t.is("(") || t.is("[") || t.is("{")) as i32 - (t.is(")") || t.is("]") || t.is("}")) as i32;
        if d == 0 {
            return Ok(k + 1);
        }
    }
    err("a bracket is not closed.")
}
/// Cut where `at` holds outside brackets.
pub fn split(v: &[Tok], at: impl Fn(&Tok) -> bool) -> Vec<&[Tok]> {
    let (mut o, mut from, mut d) = (vec![], 0, 0);
    for (i, t) in v.iter().enumerate() {
        d += (t.is("(") || t.is("[") || t.is("{")) as i32 - (t.is(")") || t.is("]") || t.is("}")) as i32;
        if d == 0 && at(t) {
            o.push(&v[from..i]);
            from = i + 1;
        }
    }
    o.push(&v[from..]);
    o
}

/// A compiled piece of a chart.
pub struct Code {
    pub f: Rc<UserFunc>,
    /// Variables that hold data of the chart, and those of them that the code may change.
    pub data: Vec<(Rc<str>, usize)>,
    pub sets: Vec<(Rc<str>, usize)>,
    /// Values taken from the workspace.
    pub fixed: Vec<(Rc<str>, Value)>,
    pub time: bool,
    /// Its result is a value.
    pub value: bool,
    /// Outputs of its own, before the data.
    pub outs: usize,
    pub src: String,
    /// What it asks of the chart: operations and the numbers they begin with.
    pub asks: Vec<(String, usize)>,
}
/// Events that come about by themselves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Raise {
    Enter,
    Exit,
    Change,
}
impl Raise {
    fn new(w: &str) -> Option<Raise> {
        Some(match w {
            "enter" | "en" => Raise::Enter,
            "exit" | "ex" => Raise::Exit,
            "change" | "chg" => Raise::Change,
            _ => return None,
        })
    }
    pub fn word(self) -> &'static str {
        ["enter", "exit", "change"][self as usize]
    }
}
/// Operators that remember.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Watch {
    Count,
    Duration,
    Edge,
}
impl Watch {
    pub fn edge(self) -> bool {
        self == Watch::Edge
    }
}
pub struct Compiler<'a> {
    pub it: &'a mut Interp,
    pub c: &'a Chart,
    pub vars: &'a Vars,
    /// Data whose changes are asked for.
    pub changes: bool,
    /// Tell the chart about every write.
    pub changing: bool,
    /// Implicit events asked for: the state or data item.
    pub raises: Vec<(Raise, usize)>,
    /// Expressions to look at whenever the chart wakes up, and the state they are seen from.
    pub watch: Vec<(Watch, String, Option<usize>)>,
    /// Members of enumerations with their full names; in C they may stand alone.
    pub members: Vec<(String, String)>,
    /// Functions that blocks of the model offer.
    pub served: Vec<String>,
    st: Option<usize>,
    used: Vec<usize>,
    set: Vec<usize>,
    made: Vec<String>,
    fixed: Vec<(Rc<str>, Value)>,
    time: bool,
    /// Data of this owner are ordinary variables: a MATLAB function's own.
    own: Option<usize>,
}
const TIME: &str = "rl_t";
type Path<'b> = Vec<&'b str>;
impl<'a> Compiler<'a> {
    pub fn new(it: &'a mut Interp, c: &'a Chart, vars: &'a Vars) -> Compiler<'a> {
        Compiler { it, c, vars, changes: false, changing: false, raises: vec![], watch: vec![], members: vec![], served: vec![], st: None, used: vec![], set: vec![], made: vec![], fixed: vec![], time: false, own: None }
    }
    /// The data item called `n` that is seen from `at`.
    pub fn data(&self, n: &str, at: Option<usize>) -> Option<usize> {
        let (mut up, mut n) = (at, n);
        loop {
            if let Some(i) = self.c.data.iter().position(|d| d.name == n && d.owner == up) {
                return Some(i);
            }
            let s = &self.c.states[up?];
            if s.atom {
                // Names go on only as what they were mapped to.
                n = &s.map.iter().find(|m| m.0 == n)?.1;
            }
            up = s.parent;
        }
    }
    /// The expression that an input of an atomic subchart stands for, and where it is seen from.
    fn mapped(&self, n: &str) -> Option<(String, Option<usize>)> {
        let (mut up, mut n) = (self.st, n);
        while let Some(i) = up {
            let s = &self.c.states[i];
            if self.c.data.iter().any(|d| d.name == n && d.owner == up) {
                return None;
            }
            up = s.parent;
            if s.atom {
                n = &s.map.iter().find(|m| m.0 == n)?.1;
                if !super::chart::word(n) {
                    return Some((n.to_string(), up));
                }
            }
        }
        None
    }
    /// The variable that stands for a data item.
    fn var(&self, d: usize) -> String {
        let x = &self.c.data[d];
        if x.owner.is_some() && self.c.data.iter().filter(|q| q.name == x.name).count() > 1 { format!("{}_{d}", x.name) } else { x.name.clone() }
    }
    fn uses(&mut self, d: usize) -> String {
        if !self.used.contains(&d) {
            self.used.push(d);
        }
        self.var(d)
    }
    /// Names joined by dots from `i` on.
    fn path<'b>(&self, v: &'b [Tok], i: usize) -> Path<'b> {
        let mut o = vec![];
        let mut k = i;
        while let Some(w) = v.get(k).and_then(|t| t.word()) {
            o.push(w);
            if !v.get(k + 1).is_some_and(|t| t.is(".") && !t.gap) {
                break;
            }
            k += 2;
        }
        o
    }
    /// What a dotted name means: a data item or event, the state in front of it, and the tokens it takes.
    fn known(&self, p: &[&str]) -> Option<(usize, Option<usize>, usize)> {
        if let Some(d) = self.data(p[0], self.st) {
            return (self.own.is_none() || self.c.data[d].owner != self.own).then_some((d, None, 1));
        }
        (1..p.len()).rev().find_map(|k| {
            let s = self.c.find(&p[..k].join("."), self.st)?;
            let d = self.data(p[k], Some(s))?;
            // Only events reach states below their owner.
            (self.c.data[d].owner == Some(s) || self.c.data[d].scope.event()).then_some((d, Some(s), 2 * k + 1))
        })
    }
    fn state(&self, v: &[Tok]) -> R<usize> {
        let p = self.path(v, 0);
        let n = p.join(".");
        self.c.find(&n, self.st).filter(|s| p.len() * 2 == v.len() + 1 && self.c.states[*s].kind == Kind::State).ok_or_else(|| MError::new("", format!("there is no state '{n}'.")))
    }
    /// The number of an implicit event such as `enter(S)`.
    fn implicit(&mut self, v: &[Tok]) -> R<Option<usize>> {
        let Some(r) = v.first().and_then(|t| t.word()).and_then(Raise::new) else { return Ok(None) };
        if !v.get(1).is_some_and(|t| t.is("(")) || shut(v, 1)? != v.len() {
            return Ok(None);
        }
        let inner = &v[2..v.len() - 1];
        let i = if r == Raise::Change {
            let p = self.path(inner, 0);
            let d = if p.is_empty() { None } else { self.known(&p).filter(|k| k.2 == inner.len() && !self.c.data[k.0].scope.event()) };
            let d = d.ok_or_else(|| MError::new("", format!("'{}' needs the name of a data item.", v[0].word().unwrap())))?.0;
            if self.c.data[d].scope == Scope::Input {
                return err(format!("'change' does not see the input '{}'; use hasChanged({0}).", self.c.data[d].name));
            }
            d
        } else {
            self.state(inner)?
        };
        let k = self.raises.iter().position(|x| *x == (r, i)).unwrap_or_else(|| {
            self.raises.push((r, i));
            self.raises.len() - 1
        });
        Ok(Some(self.c.data.len() + k))
    }
    /// An expression, or any tokens that are copied as they are.
    fn expr(&mut self, v: &[Tok]) -> R<String> {
        let mut o = String::new();
        let mut i = 0;
        let mut first = 0;
        let mut round = vec![];
        while i < v.len() {
            let t = &v[i];
            if t.gap {
                o.push(' ');
            }
            match &t.t {
                T::Id(w) if i == 0 || !v[i - 1].is(".") || v[i - 1].gap => {
                    let (s, n, base) = self.name(w, v, i)?;
                    o += &s;
                    first = base;
                    i += n;
                    continue;
                }
                T::Id(w) => o += w,
                T::Num(w) | T::Text(w) => o += w,
                // Rows of a matrix may end with the line; elsewhere it means nothing.
                T::Line => o += if round.last() == Some(&"(") { " " } else { "\n" },
                T::Op("[") if self.c.c && !t.gap && i > 0 && (v[i - 1].word().is_some() || v[i - 1].is("]") || v[i - 1].is(")")) => {
                    // x[i][j] counts from 0, or from the first index of the data.
                    let mut ix = vec![];
                    while v.get(i).is_some_and(|t| t.is("[")) {
                        let e = shut(v, i)?;
                        for p in split(&v[i + 1..e - 1], |t| t.is(",")) {
                            ix.push(format!("({})+{}", self.expr(p)?, 1 - first).replace("+-", "-"));
                        }
                        i = e;
                    }
                    o += &format!("({})", ix.join(","));
                    continue;
                }
                T::Op(p) => {
                    match *p {
                        "(" | "[" | "{" => round.push(p),
                        ")" | "]" | "}" => {
                            round.pop();
                        }
                        "<<" | ">>" | "%%" | "?" => return err(format!("the operator '{p}' is not supported.")),
                        _ => {}
                    }
                    o += match *p {
                        "!" => "~",
                        "!=" | "<>" => "~=",
                        p => p,
                    };
                }
            }
            i += 1;
        }
        Ok(o)
    }
    /// The word at `v[i]`: its translation, the tokens it takes, and the first index of its data.
    fn name(&mut self, w: &str, v: &[Tok], i: usize) -> R<(String, usize, i32)> {
        let p = self.path(v, i);
        let call = |k: usize| v.get(k).is_some_and(|t| t.is("("));
        if let Some((d, _, n)) = self.known(&p) {
            if self.c.data[d].scope.event() {
                return Ok((format!("chart_('is',{d})"), n, 0));
            }
            return Ok((self.uses(d), n, self.c.data[d].first));
        }
        if let Some((e, up)) = self.mapped(w) {
            let v = tokens(&e, self.c.c)?;
            let st = std::mem::replace(&mut self.st, up);
            let x = self.expr(&v);
            self.st = st;
            return Ok((format!("({})", x?), 1, 0));
        }
        // Functions of the chart, perhaps with the box or state they are in.
        let after = i + 2 * p.len() - 1;
        if call(after) {
            if let Some(f) = self.c.find(&p.join("."), self.st).filter(|f| self.c.states[*f].kind.func()) {
                let none = v.get(after + 1).is_some_and(|t| t.is(")"));
                return Ok((format!("chart_('call',{f}{}", if none { "" } else { "," }), 2 * p.len(), 0));
            }
            if let Some(f) = self.served.iter().position(|f| p == [f]).filter(|_| self.c.find(w, None).is_none()) {
                let none = v.get(after + 1).is_some_and(|t| t.is(")"));
                return Ok((format!("chart_('serve',{f}{}", if none { "" } else { "," }), 2, 0));
            }
        }
        let plain = |s: &str| Ok((s.to_string(), 1, 0));
        if self.c.c && w == "ml" {
            if p.len() > 1 {
                return Ok((String::new(), 2, 0));
            }
            return err("ml('...') is not supported; call the function by its name.");
        }
        if matches!(w, "tick" | "wakeup") && self.own.is_none() && !call(i + 1) && self.workspace(w).is_none() {
            return plain("chart_('tick',0)");
        }
        if w == "et" && self.own.is_none() && !call(i + 1) && self.workspace(w).is_none() && !self.made.iter().any(|m| m == w) {
            return plain("chart_('elapsed',0,'sec')");
        }
        if let (true, None, 1, Some(m)) = (self.c.c, self.workspace(w), p.len(), self.members.iter().find(|m| m.0 == w)) {
            return Ok((m.1.clone(), 1, 0));
        }
        if !call(i + 1) || self.own.is_some() {
            if w == "t" && self.own.is_none() && !self.made.iter().any(|m| m == "t") {
                self.time = true;
                return plain(TIME);
            }
            if self.own.is_none() && self.c.find(&p.join("."), self.st).is_some_and(|s| self.c.states[s].kind == Kind::State) && self.workspace(w).is_none() {
                return err(format!("'{}' is a state; use in({}) to ask whether it is active.", p.join("."), p.join(".")));
            }
            if !self.made.iter().any(|m| m == w) && !self.fixed.iter().any(|f| &*f.0 == w) {
                if let Some(x) = self.workspace(w) {
                    self.fixed.push((w.into(), x));
                }
            }
            return plain(w);
        }
        let end = shut(v, i + 1)?;
        let inner = &v[i + 2..end - 1];
        let args = split(inner, |t| t.is(","));
        match w {
            "after" | "before" | "at" | "every" | "temporalCount" | "elapsed" => {
                let unit = args[args.len() - 1];
                let u = match unit {
                    [Tok { t: T::Id(u), .. }] if ["sec", "msec", "usec", "tick", "wakeup"].contains(&u.as_str()) => format!("'{}'", if u == "wakeup" { "tick" } else { u }),
                    _ => if let Some(e) = self.implicit(unit)? { e.to_string() } else { match self.known(&self.path(unit, 0)).filter(|k| k.2 == unit.len() && self.c.data[k.0].scope.event()) {
                        Some(k) => k.0.to_string(),
                        None => return err(format!("'{}' is not an event, sec, msec, usec or tick.", text(unit))),
                    } },
                };
                let counts = matches!(w, "temporalCount" | "elapsed");
                if args.len() != 2 - counts as usize {
                    return err(format!("'{w}' needs {}.", if counts { "an event or a unit of time" } else { "a number and an event or a unit of time" }));
                }
                let n = if counts { "0".into() } else { self.expr(args[0])? };
                Ok((format!("chart_('{w}',{n},{u})"), end - i, 0))
            }
            "in" => Ok((format!("chart_('in',{})", self.state(inner)?), end - i, 0)),
            "hasChanged" | "hasChangedFrom" | "hasChangedTo" => {
                let p = self.path(args[0], 0);
                let d = if p.is_empty() { None } else { self.known(&p).filter(|k| k.2 == args[0].len() && !self.c.data[k.0].scope.event()) };
                let Some((d, _, _)) = d else { return err(format!("'{w}' needs the name of a data item.")) };
                if args.len() != 2 - (w == "hasChanged") as usize {
                    return err(format!("'{w}' has the wrong number of arguments."));
                }
                self.changes = true;
                let x = if args.len() > 1 { format!(",{}", self.expr(args[1])?) } else { String::new() };
                Ok((format!("chart_('{w}',{d}{x})"), end - i, 0))
            }
            "send" => err("send works as a statement of its own only."),
            "enter" | "en" | "exit" | "ex" | "change" | "chg" => {
                let e = self.implicit(&v[i..end])?.unwrap();
                Ok((format!("chart_('is',{e})"), end - i, 0))
            }
            "duration" | "count" | "rising" | "falling" | "crossing" if self.workspace(w).is_none() => {
                if self.st.is_some_and(|s| self.c.states[s].kind.func()) {
                    return err(format!("'{w}' works in states and on their transitions, not in functions."));
                }
                let kind = match w {
                    "count" => Watch::Count,
                    "duration" => Watch::Duration,
                    _ => Watch::Edge,
                };
                let scale = match args[1..] {
                    [] => "1",
                    [[Tok { t: T::Id(u), .. }]] if kind == Watch::Duration && u == "sec" => "1",
                    [[Tok { t: T::Id(u), .. }]] if kind == Watch::Duration && u == "msec" => "1e3",
                    [[Tok { t: T::Id(u), .. }]] if kind == Watch::Duration && u == "usec" => "1e6",
                    _ => return err(format!("'{w}' needs {}.", if kind == Watch::Duration { "a condition and perhaps sec, msec or usec" } else { "one argument" })),
                };
                if args[0].is_empty() {
                    return err(format!("'{w}' needs an argument."));
                }
                let k = self.watch.len();
                self.watch.push((kind, spaced(args[0]), self.st));
                let x = if kind.edge() { String::new() } else { format!(",({}),{scale}", self.expr(args[0])?) };
                Ok((format!("chart_('{w}',{k}{x})"), end - i, 0))
            }
            "getSimulationTime" if inner.is_empty() => {
                self.time = true;
                Ok((TIME.into(), end - i, 0))
            }
            "fabs" | "labs" if self.c.c => plain("abs"),
            "pow" if self.c.c => plain("power"),
            "fmod" if self.c.c => plain("rem"),
            _ => plain(w),
        }
    }
    fn workspace(&self, n: &str) -> Option<Value> {
        self.vars.iter().rev().find(|v| *v.0 == *n).map(|v| v.1.clone()).or_else(|| self.it.frames[0].vars.get(n).cloned())
    }
    /// The event that a statement such as `E`, `S.E` or `send(E, S)` sends, and its receiver.
    fn sent(&self, v: &[Tok]) -> R<Option<(usize, Option<usize>)>> {
        let p = self.path(v, 0);
        if p.is_empty() {
            return Ok(None);
        }
        let whole = |v: &[Tok]| -> Option<(usize, Option<usize>)> {
            let p = self.path(v, 0);
            if p.is_empty() { None } else { self.known(&p).filter(|k| k.2 == v.len() && self.c.data[k.0].scope.event()).map(|k| (k.0, k.1)) }
        };
        if p != ["send"] || !v.get(1).is_some_and(|t| t.is("(")) {
            let bare = if v.len() > 2 && v[v.len() - 1].is(")") && v[v.len() - 2].is("(") { &v[..v.len() - 2] } else { v };
            return Ok(whole(bare));
        }
        if shut(v, 1)? != v.len() {
            return err("send works as a statement of its own only.");
        }
        let a = split(&v[2..v.len() - 1], |t| t.is(","));
        let Some((e, s)) = whole(a[0]) else { return err(format!("'{}' is not an event.", text(a[0]))) };
        match a.len() {
            1 => Ok(Some((e, s))),
            2 => Ok(Some((e, Some(self.state(a[1])?)))),
            _ => err("send takes an event and a state."),
        }
    }
    /// Note that a target is written to. Returns the text that brings the data into shape again.
    fn writes(&mut self, v: &[Tok]) -> R<String> {
        let p = self.path(v, 0);
        match self.known(&p) {
            Some((d, _, _)) => {
                let x = &self.c.data[d];
                let fixed = match x.scope {
                    Scope::Input => x.owner.is_none(),
                    Scope::Constant | Scope::Parameter => true,
                    s if s.event() => return err(format!("'{}' is an event and takes no value.", x.name)),
                    _ => x.told(),
                };
                if fixed {
                    return err(format!("the {} '{}' cannot be changed.", if x.told() { "active state output" } else { x.scope.word() }, x.name));
                }
                if !self.set.contains(&d) {
                    self.set.push(d);
                }
                let n = self.uses(d);
                Ok(format!("{n} = chart_('set',{d},{n});\n{}", if self.changing { format!("chart_('wrote',{d});\n") } else { String::new() }))
            }
            None => {
                if self.mapped(p[0]).is_some() {
                    return err(format!("the input '{}' cannot be changed.", p[0]));
                }
                self.made.push(p[0].into());
                Ok(String::new())
            }
        }
    }
    fn statements(&mut self, v: &[Tok]) -> R<String> {
        split(v, |t| t.is(";") || t.is(",") || t.t == T::Line).into_iter().map(|s| self.statement(s)).collect()
    }
    fn statement(&mut self, v: &[Tok]) -> R<String> {
        let Some(t) = v.first() else { return Ok(String::new()) };
        match t.word() {
            Some("if" | "elseif" | "while") if v.get(1).is_some_and(|t| t.is("(")) => {
                // `if (c) x = 1`: the action follows without a comma.
                let e = shut(v, 1)?;
                if v.get(e).is_some_and(|t| t.word().is_some()) {
                    return Ok(format!("{}\n{}", self.expr(&v[..e])?, self.statement(&v[e..])?));
                }
                return Ok(self.expr(v)? + "\n");
            }
            Some("if" | "elseif" | "while" | "switch" | "case" | "catch" | "end" | "break" | "continue" | "return") => return Ok(self.keyword(v)? + "\n"),
            Some("for") => {
                let e = v.iter().position(|t| t.is("=")).unwrap_or(1);
                let fix = if e > 1 { self.writes(&v[1..])? } else { String::new() };
                return Ok(format!("{}\n{fix}", self.keyword(v)?));
            }
            Some("else" | "otherwise" | "try") => return Ok(format!("{}\n{}", t.word().unwrap(), self.statement(&v[1..])?)),
            _ => {}
        }
        if let Some((e, s)) = self.sent(v)? {
            return Ok(format!("chart_('send',{e}{});\n", s.map_or(String::new(), |s| format!(",{s}"))));
        }
        if t.is("++") || t.is("--") {
            let fix = self.writes(&v[1..])?;
            let x = self.expr(&v[1..])?;
            return Ok(format!("{x} = {x} {} 1;\n{fix}", &if t.is("++") { "+" } else { "-" }));
        }
        if t.is("[") {
            let e = shut(v, 0)?;
            if v.get(e).is_some_and(|t| t.is("=")) {
                let mut fix = String::new();
                let mut to = vec![];
                // Outputs may be parted by commas or spaces.
                for p in split(&v[1..e - 1], |t| t.is(",")) {
                    let mut k = 0;
                    while k < p.len() {
                        if p[k].is("~") || p[k].is("!") {
                            to.push("~".to_string());
                            k += 1;
                            continue;
                        }
                        let n = target(&p[k..], self.c.c)?;
                        fix += &self.writes(&p[k..k + n])?;
                        to.push(self.expr(&p[k..k + n])?);
                        k += n;
                    }
                }
                return Ok(format!("[{}] = {};\n{fix}", to.join(","), self.expr(&v[e + 1..])?));
            }
        }
        let n = if t.word().is_some() { target(v, self.c.c)? } else { 0 };
        if let (true, Some(T::Op(op))) = (n > 0, v.get(n).map(|t| &t.t)) {
            let how = match *op {
                "=" | ":=" => "",
                "++" | "--" if v.len() == n + 1 => &op[..1],
                "+=" | "-=" | "*=" | "/=" | "^=" | "|=" | "&=" => &op[..1],
                _ => return Ok(self.expr(v)? + ";\n"),
            };
            let fix = self.writes(&v[..n])?;
            let x = self.expr(&v[..n])?;
            let r = &v[n + 1..];
            if r.is_empty() && !matches!(*op, "++" | "--") {
                return err("a value is missing.");
            }
            let r = if r.is_empty() { "1".into() } else { self.expr(r)? };
            return Ok(match how {
                "" => format!("{x} = {r};\n{fix}"),
                h => format!("{x} = {x} {h} ({r});\n{fix}"),
            });
        }
        Ok(self.expr(v)? + ";\n")
    }
    fn keyword(&mut self, v: &[Tok]) -> R<String> {
        let w = v[0].word().unwrap().to_string();
        Ok(w + " " + &self.expr(&v[1..])?)
    }
    fn begin(&mut self, st: Option<usize>, own: Option<usize>) {
        (self.st, self.own, self.time) = (st, own, false);
        self.used.clear();
        self.set.clear();
        self.made.clear();
        self.fixed.clear();
    }
    /// An action or a value, as seen from the state `st`.
    pub fn code(&mut self, src: &str, value: bool, st: Option<usize>) -> R<Option<Rc<Code>>> {
        let bad = |e: MError| MError::new("Stateflow:code", format!("In '{}': {}", src.trim(), e.msg));
        let v = tokens(src, self.c.c).map_err(bad)?;
        if v.iter().all(|t| t.t == T::Line || t.is(";") || t.is(",")) {
            return Ok(None);
        }
        self.begin(st, None);
        let o = if value { self.expr(&v).map(|x| format!("rl_v = {};\n", x.replace('\n', " "))) } else { self.statements(&v) }.map_err(bad)?;
        self.build(if value { vec!["rl_v".into()] } else { vec![] }, "rl_f()", &format!("\n{o}end"), value, src).map(Some).map_err(bad)
    }
    /// The data that change come back as further outputs.
    fn build(&mut self, mut outs: Vec<String>, name: &str, body: &str, value: bool, src: &str) -> R<Rc<Code>> {
        let own = outs.len();
        outs.extend(self.set.iter().map(|d| self.var(*d)));
        let Value::Func(f) = function_from(&format!("function [{}] = {name}{body}", outs.join(",")))? else { return err("not a function.") };
        let crate::value::FuncValue::Named(_, Some(u)) = &*f else { return err("not a function.") };
        let name = |s: &Self, d: &usize| (Rc::from(s.var(*d)), *d);
        let asks = body.split("chart_('").skip(1).filter_map(|p| p.split_once("',")).filter_map(|(op, n)| Some((op.to_string(), n.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?))).collect();
        let data: Vec<(Rc<str>, usize)> = self.used.iter().map(|d| name(self, d)).collect();
        let sets: Vec<(Rc<str>, usize)> = self.set.iter().map(|d| name(self, d)).collect();
        Ok(Rc::new(Code { f: u.clone(), data, sets, fixed: std::mem::take(&mut self.fixed), time: self.time, value, outs: if value { 0 } else { own }, src: src.trim().into(), asks }))
    }
    /// The text of a MATLAB function; it sees the data of the chart, too.
    pub fn function(&mut self, i: usize) -> R<Rc<Code>> {
        let s = &self.c.states[i];
        let bad = |e: MError| MError::new("Stateflow:code", format!("In the function '{}': {}", s.name, e.msg));
        let v = tokens(&s.code, false).map_err(bad)?;
        self.begin(Some(i), Some(i));
        // Only the first function; those below it have data of their own.
        let mut d = 0;
        let mut from = 0;
        let mut heads = vec![];
        for (k, t) in v.iter().enumerate() {
            if t.word() == Some("function") && (k == 0 || v[k - 1].t == T::Line) {
                heads.push(k);
            }
        }
        let stop = heads.get(1).copied().unwrap_or(v.len());
        if let Some(h) = heads.first() {
            from = h + v[*h..].iter().position(|t| t.t == T::Line).unwrap_or(v.len() - h);
        }
        for t in &v[from..stop] {
            d += t.is("(") as i32 - t.is(")") as i32;
        }
        if d != 0 || heads.is_empty() {
            return Err(bad(MError::new("", "its text must begin with 'function'.")));
        }
        // Everything assigned hides what the workspace has.
        for w in v[from..stop].iter().filter_map(|t| t.word()) {
            self.made.push(w.into());
        }
        let body = self.expr(&v[from..stop]).map_err(bad)?;
        self.set = self.used.iter().copied().filter(|d| !matches!(self.c.data[*d].scope, Scope::Input | Scope::Constant | Scope::Parameter)).collect();
        let raw = |v: &[Tok]| -> String {
            v.iter().map(|t| format!("{}{}", if t.gap { " " } else { "" }, match &t.t {
                T::Id(s) | T::Num(s) | T::Text(s) => s.as_str(),
                T::Op(s) => s,
                T::Line => "\n",
            })).collect()
        };
        let Some((name, ins, outs)) = head(&raw(&v[heads[0] + 1..from])) else { return Err(bad(MError::new("", "its first line is not understood."))) };
        self.build(outs, &format!("{name}({})", ins.join(",")), &format!("{body}{}", raw(&v[stop..])), false, &s.name).map_err(bad)
    }
    /// A truth table as a chain of decisions.
    pub fn table(&mut self, i: usize) -> R<Option<Rc<Code>>> {
        let s = &self.c.states[i];
        let bad = |m: &str| MError::new("Stateflow:code", format!("In the truth table '{}': {m}", s.name));
        let (mut tests, mut picks, mut acts): (Vec<(String, Vec<char>)>, Option<Vec<Vec<String>>>, Vec<(String, String)>) = (vec![], None, vec![]);
        for l in s.code.lines().filter(|l| !l.trim().is_empty()) {
            // The last colon parts a condition from its column of answers.
            let cut = if picks.is_none() { l.rsplit_once(':') } else { l.split_once(':').filter(|(k, _)| k.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.trim().is_empty()) };
            match (cut, &picks) {
                (Some((k, v)), None) if k.trim().eq_ignore_ascii_case("actions") => picks = Some(v.split_whitespace().map(|x| x.split('+').map(String::from).collect()).collect()),
                (Some((k, v)), None) => tests.push((k.trim().into(), v.chars().filter(|c| !c.is_whitespace()).collect())),
                (Some((k, v)), Some(_)) => acts.push((k.trim().into(), v.trim().into())),
                (None, Some(_)) if !acts.is_empty() => {
                    let a = acts.last_mut().unwrap();
                    a.1 += &format!("\n{}", l.trim());
                }
                _ => return Err(bad(&format!("cannot understand '{}'.", l.trim()))),
            }
        }
        let picks = picks.ok_or_else(|| bad("the line 'actions : ...' is missing."))?;
        let one = |a: &str| -> R<String> {
            let k = a.parse::<usize>().ok();
            acts.iter().enumerate().find(|(i, x)| x.0 == a || k == Some(i + 1)).map(|x| x.1 .1.clone()).ok_or_else(|| bad(&format!("there is no action '{a}'.")))
        };
        let named = |n: &str| acts.iter().find(|a| a.0.eq_ignore_ascii_case(n)).map_or(String::new(), |a| a.1.clone() + "\n");
        let mut o = named("INIT");
        let mut other = "error('Stateflow:table', 'No decision of the truth table fits.')\n".to_string();
        let mut any = false;
        for (k, a) in picks.iter().enumerate() {
            let mut t = vec![];
            for (c, v) in &tests {
                match v.get(k) {
                    Some('T' | 't') => t.push(format!("({c})")),
                    Some('F' | 'f') => t.push(format!("{}({c})", if self.c.c { "!" } else { "~" })),
                    Some('-') => {}
                    _ => return Err(bad(&format!("the condition '{c}' needs T, F or - for every decision."))),
                }
            }
            let act = a.iter().map(|a| one(a)).collect::<R<Vec<_>>>()?.join("\n") + "\n";
            if t.is_empty() {
                other = act;
                break;
            }
            o += &format!("{} {}\n{act}", if any { "elseif" } else { "if" }, t.join(" && "));
            any = true;
        }
        o += &if any { format!("else\n{other}end\n") } else { other };
        o += &named("FINAL");
        self.code(&o, false, Some(i)).map_err(|e| bad(&e.msg))
    }
}
fn text(v: &[Tok]) -> String {
    v.iter().map(|t| match &t.t {
        T::Id(s) | T::Num(s) | T::Text(s) => s.as_str(),
        T::Op(s) => s,
        T::Line => " ",
    }).collect()
}
/// Tokens as text that means the same when it is read again.
fn spaced(v: &[Tok]) -> String {
    v.iter().map(|t| format!(" {}", text(std::slice::from_ref(t)))).collect::<String>().replace(" .", ".").replace(". ", ".")
}
/// How many tokens name the place an assignment writes to.
fn target(v: &[Tok], c: bool) -> R<usize> {
    let mut i = 1;
    if v[0].word().is_none() {
        return err("the left side cannot be assigned to.");
    }
    while let Some(t) = v.get(i) {
        if t.is(".") && v.get(i + 1).is_some_and(|t| t.word().is_some()) {
            i += 2;
        } else if t.is("(") || t.is("{") || c && t.is("[") {
            i = shut(v, i)?;
        } else {
            break;
        }
    }
    Ok(i)
}
/// Margins of the comparisons in a condition: their signs change where it may change.
pub fn margins(src: &str, c: bool) -> Vec<String> {
    let Ok(v) = tokens(src, c) else { return vec![] };
    fn dig(v: &[Tok], o: &mut Vec<String>) {
        let parts = split(v, |t| t.is("&&") || t.is("||") || t.is("&") || t.is("|"));
        if parts.len() > 1 {
            return parts.into_iter().for_each(|p| dig(p, o));
        }
        if v.first().is_some_and(|t| t.is("!") || t.is("~")) {
            return dig(&v[1..], o);
        }
        if v.first().is_some_and(|t| t.is("(")) && matches!(shut(v, 0), Ok(n) if n == v.len()) {
            return dig(&v[1..v.len() - 1], o);
        }
        if let [a, b] = split(v, |t| ["<", ">", "<=", ">=", "==", "~=", "!="].iter().any(|k| t.is(k)))[..] {
            o.push(format!("({})-({})", spaced(a), spaced(b)));
        }
    }
    let mut o = vec![];
    dig(&v, &mut o);
    o
}
