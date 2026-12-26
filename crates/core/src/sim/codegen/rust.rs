//! Rust from the C that the generator writes. The C is read by `clang` and printed again with
//! the types of C made explicit: conversions become casts, unsigned arithmetic wraps, global
//! structures become fields of one struct, and pointers become slices and references.
//! What is not understood is refused with an error.
use super::clang::*;
use super::program::{capital, Named, Program};
use crate::value::{err, MError, R};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Text of an expression with its type and how tightly it binds.
#[derive(Clone, Debug)]
struct Ex {
    s: String,
    ty: Ty,
    prec: u8,
    /// A bare number that takes the type its place asks for.
    lit: bool,
}
const ATOM: u8 = 14;
const UNARY: u8 = 12;
const CAST: u8 = 11;
impl Ex {
    fn new(s: impl Into<String>, ty: Ty, prec: u8) -> Ex {
        Ex { s: s.into(), ty, prec, lit: false }
    }
    fn at(&self, prec: u8) -> String {
        if self.prec < prec { format!("({})", self.s) } else { self.s.clone() }
    }
    fn negative(&self) -> bool {
        self.s.starts_with('-')
    }
    /// A number with its type, for places that do not give one.
    fn typed(&self) -> Ex {
        if !self.lit {
            return self.clone();
        }
        Ex { s: format!("{}_{}", self.s, name(&self.ty)), lit: false, ..self.clone() }
    }
    /// Something a method can be called on.
    fn object(&self) -> String {
        self.typed().at(ATOM)
    }
}
fn name(t: &Ty) -> String {
    match t {
        Ty::Bool => "bool".into(),
        Ty::Int(n, s) => format!("{}{n}", if *s { 'i' } else { 'u' }),
        Ty::Size => "usize".into(),
        Ty::Single => "f32".into(),
        Ty::Double => "f64".into(),
        Ty::Text => "&'static str".into(),
        _ => "()".into(),
    }
}
/// Where a pointer points to.
#[derive(Clone, Debug)]
struct Ptr {
    place: String,
    off: Option<Ex>,
    elem: Ty,
    /// One value, not an array.
    single: bool,
    /// A slice that came as an argument: it is a reference already.
    slice: bool,
    root: String,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Value,
    Ref(bool),
    Slice(bool),
}
#[derive(Clone, Copy, PartialEq, PartialOrd, Debug)]
enum Uses {
    Nothing,
    Reads,
    Writes,
}
#[derive(Clone)]
struct Sig {
    name: String,
    ret: Ty,
    params: Vec<(Ty, Mode)>,
    uses: Uses,
    /// The parts of the model it works with, directly or not.
    parts: HashSet<String>,
}
#[derive(Clone)]
struct Local {
    name: String,
    ty: Ty,
    /// For pointers.
    ptr: Option<Ptr>,
    /// The least value of a counter.
    least: Option<i64>,
}
struct Module {
    u: Unit,
    /// Name in C, and field and type in Rust.
    globals: HashMap<String, (String, Ty)>,
    types: HashMap<String, String>,
    sigs: HashMap<String, Sig>,
    /// Tables outside of functions.
    tables: HashMap<String, (String, Ty)>,
    prefix: String,
    words: HashMap<String, String>,
    owner: &'static str,
    /// Functions of the C library that Rust does not have.
    extra: RefCell<BTreeSet<&'static str>>,
}
const WORDS: &str = " as async await become box break const continue crate do dyn else enum extern false final fn for gen if impl in let loop macro match mod move mut override priv pub ref return self Self static struct super trait true try type typeof unsafe unsized use virtual where while yield abstract None Some Ok Err ";

fn root(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(n) => Some(n),
        Expr::At(a, _) | Expr::Field(a, _) | Expr::Un('*' | '&', a) | Expr::Cast(Ty::Ptr(..), a) => root(a),
        Expr::Bin("+" | "-", a, _) => root(a),
        _ => None,
    }
}
/// The first field below a global.
fn part(e: &Expr) -> Option<(String, String)> {
    match e {
        Expr::Field(a, f) => Some(match part(a) {
            Some(p) => p,
            None => (root(a)?.to_string(), f.clone()),
        }),
        Expr::At(a, _) | Expr::Un('*' | '&', a) | Expr::Cast(Ty::Ptr(..), a) | Expr::Bin("+" | "-", a, _) => part(a),
        _ => None,
    }
}
fn all(v: &[Stmt], f: &mut dyn FnMut(&Expr)) {
    v.iter().for_each(|s| exprs(s, f));
}
fn lets(v: &[Stmt], f: &mut dyn FnMut(&Var)) {
    for s in v {
        match &s.kind {
            Kind::Let(v) => f(v),
            Kind::If(_, a, b) => {
                lets(a, f);
                lets(b, f);
            }
            Kind::While(_, b) | Kind::Block(b) => lets(b, f),
            Kind::For(a, _, _, b) => {
                a.iter().for_each(|s| lets(std::slice::from_ref(s), f));
                lets(b, f);
            }
            Kind::Switch(_, v) => v.iter().for_each(|c| lets(&c.1, f)),
            _ => {}
        }
    }
}
fn mentions(v: &[Stmt], n: &str) -> bool {
    let mut y = false;
    all(v, &mut |e| y |= matches!(e, Expr::Var(q) if q == n));
    y
}
fn has(e: &Expr, n: &str) -> bool {
    let mut y = false;
    inside(e, &mut |e| y |= matches!(e, Expr::Var(q) if q == n));
    y
}
/// Is something below `n` changed, or its address given away to be changed?
fn changes(u: &HashMap<String, Sig>, v: &[Stmt], n: &str) -> bool {
    let mut y = false;
    all(v, &mut |e| y |= changed(u, e, n));
    lets(v, &mut |v| y |= matches!(v.ty, Ty::Ptr(_, true)) && v.init.as_ref().is_some_and(|e| root(e) == Some(n)));
    y
}
fn changed(u: &HashMap<String, Sig>, e: &Expr, n: &str) -> bool {
    match e {
        Expr::Set(_, a, _) | Expr::Step(_, _, a) => root(a) == Some(n),
        Expr::Call(f, v) => match f.as_str() {
            "memset" | "memcpy" | "memmove" => root(&v[0]) == Some(n),
            _ => u.get(f).is_some_and(|s| s.params.iter().zip(v).any(|(p, a)| matches!(p.1, Mode::Ref(true) | Mode::Slice(true)) && root(a) == Some(n))),
        },
        _ => false,
    }
}

/// Does a variable need a first value, and may it be given one only once?
struct Flow<'a> {
    u: &'a HashMap<String, Sig>,
    n: &'a str,
    init: bool,
    many: bool,
    hidden: usize,
    ends: Vec<(u8, u8)>,
}
impl Flow<'_> {
    /// `m` has bit 1 if it may be without a value here, and bit 2 if it may have one.
    fn list(&mut self, v: &[Stmt], mut m: u8) -> u8 {
        let hidden = self.hidden;
        for s in v {
            m = self.stmt(s, m);
        }
        self.hidden = hidden;
        m
    }
    fn read(&mut self, m: u8) -> u8 {
        self.init |= self.hidden == 0 && m & 1 != 0;
        m
    }
    fn write(&mut self, m: u8) -> u8 {
        if self.hidden > 0 || m == 0 {
            return m;
        }
        self.many |= m & 2 != 0;
        2
    }
    fn stmt(&mut self, s: &Stmt, m: u8) -> u8 {
        match &s.kind {
            Kind::Let(v) => {
                let m = v.init.as_ref().map_or(m, |e| self.expr(e, m));
                self.hidden += (v.name == self.n) as usize;
                m
            }
            Kind::Do(e) => self.expr(e, m),
            Kind::If(c, a, b) => {
                let m = self.expr(c, m);
                self.list(a, m) | self.list(b, m)
            }
            Kind::While(c, b) => self.turn(Some(c), None, b, m),
            Kind::For(a, c, d, b) => {
                let hidden = self.hidden;
                let m = a.as_ref().map_or(m, |s| self.stmt(s, m));
                let m = self.turn(c.as_ref(), d.as_ref(), b, m);
                self.hidden = hidden;
                m
            }
            Kind::Switch(e, v) => {
                let m = self.expr(e, m);
                let (_, cont) = self.ends.last().copied().unwrap_or_default();
                self.ends.push((0, cont));
                let mut o = if v.iter().any(|c| c.0.contains(&None)) { 0 } else { m };
                for c in v {
                    o |= self.list(&c.1, m);
                }
                let (brk, cont) = self.ends.pop().unwrap();
                if let Some(e) = self.ends.last_mut() {
                    e.1 |= cont;
                }
                o | brk
            }
            Kind::Block(b) => self.list(b, m),
            Kind::Return(e) => {
                e.as_ref().map(|e| self.expr(e, m));
                0
            }
            Kind::Break => {
                if let Some(e) = self.ends.last_mut() {
                    e.0 |= m;
                }
                0
            }
            Kind::Continue => {
                if let Some(e) = self.ends.last_mut() {
                    e.1 |= m;
                }
                0
            }
            Kind::Note => m,
        }
    }
    fn turn(&mut self, c: Option<&Expr>, d: Option<&Expr>, b: &[Stmt], m: u8) -> u8 {
        let c = c.filter(|c| !endless(c));
        let (mut m, mut o) = (m, 0);
        for _ in 0..3 {
            let t = c.map_or(m, |c| self.expr(c, m));
            self.ends.push((0, 0));
            let e = self.list(b, t);
            let (brk, cont) = self.ends.pop().unwrap();
            let e = d.map_or(e | cont, |d| self.expr(d, e | cont));
            o |= brk | if c.is_some() { t } else { 0 };
            m |= e;
        }
        o
    }
    fn expr(&mut self, e: &Expr, m: u8) -> u8 {
        match e {
            Expr::Var(n) if n == self.n => self.read(m),
            Expr::Set(o, a, b) => {
                let m = self.expr(b, m);
                match &**a {
                    Expr::Var(n) if n == self.n => {
                        if !o.is_empty() {
                            self.read(m);
                        }
                        self.write(m)
                    }
                    a => self.expr(a, m),
                }
            }
            Expr::Step(_, _, a) => {
                let m = self.expr(a, m);
                if matches!(&**a, Expr::Var(n) if n == self.n) { self.write(m) } else { m }
            }
            Expr::Call(_, v) => {
                let mut m = m;
                for a in v {
                    m = self.expr(a, m);
                }
                if self.hidden == 0 && changed(self.u, e, self.n) {
                    self.many = true;
                }
                m
            }
            Expr::Bin("&&" | "||", a, b) => {
                let m = self.expr(a, m);
                m | self.expr(b, m)
            }
            Expr::If(c, a, b) => {
                let m = self.expr(c, m);
                self.expr(a, m) | self.expr(b, m)
            }
            Expr::Bin(_, a, b) | Expr::At(a, b) => {
                let m = self.expr(a, m);
                self.expr(b, m)
            }
            Expr::Un(_, a) | Expr::Field(a, _) | Expr::Cast(_, a) => self.expr(a, m),
            Expr::List(v) => v.iter().fold(m, |m, e| self.expr(e, m)),
            _ => m,
        }
    }
}
fn endless(e: &Expr) -> bool {
    matches!(e, Expr::Num(s, _) if s != "0")
}
/// Is it `n = ...` with a value that does not use `n`?
fn first_value(k: &Kind, n: &str) -> bool {
    matches!(k, Kind::Do(Expr::Set("", a, b)) if matches!(&**a, Expr::Var(q) if q == n) && !has(b, n))
}
fn plain(t: &Ty) -> bool {
    matches!(t, Ty::Bool | Ty::Int(..) | Ty::Single | Ty::Double)
}
/// Methods of a number need its type, which a plain `0.0` does not tell.
fn typed(text: String) -> String {
    let mut o = String::new();
    for l in text.split_inclusive('\n') {
        let cut = l.trim_start().strip_prefix("let ").and_then(|r| r.split_once(" = ")).filter(|(_, v)| v.trim_end().strip_suffix(';').is_some_and(|v| v.contains('.') && v.parse::<f64>().is_ok()));
        let n = cut.map(|(n, _)| n.trim_start_matches("mut ")).filter(|n| !n.contains(':'));
        let called = |n: &str| text.match_indices(&format!("{n}.")).any(|(k, w)| !text[..k].ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.')) && text[k + w.len()..].starts_with(|c: char| c.is_ascii_lowercase()));
        match n {
            Some(n) if called(n) => o += &l.replacen(" = ", ": f64 = ", 1),
            _ => o += l,
        }
    }
    o
}
/// Declare variables where they get their first value, and only in the block that needs them.
fn tidy(u: &HashMap<String, Sig>, v: &mut Vec<Stmt>) {
    // From the last one on, so that each is looked at once.
    for i in (0..v.len()).rev() {
        let Kind::Let(d) = &v[i].kind else { continue };
        if d.init.is_some() || d.once || !plain(&d.ty) {
            continue;
        }
        let d = d.clone();
        let n = d.name.clone();
        let Some(j) = (i + 1..v.len()).find(|j| mentions(&v[*j..*j + 1], &n)) else {
            v.remove(i);
            continue;
        };
        let last = !mentions(&v[j + 1..], &n);
        let calm = |b: &[Stmt]| {
            let mut f = Flow { u, n: &n, init: false, many: false, hidden: 0, ends: vec![] };
            f.list(b, 1);
            !f.init
        };
        let put = |b: &mut Vec<Stmt>| {
            if mentions(b, &n) {
                b.insert(0, Stmt::new(Kind::Let(d.clone())));
            }
        };
        let done = match &mut v[j].kind {
            Kind::Do(Expr::Set("", a, b)) if **a == Expr::Var(n.clone()) && !has(b, &n) => {
                let init = Some((**b).clone());
                v[j].kind = Kind::Let(Var { init, ..d.clone() });
                true
            }
            Kind::If(c, a, b) if last && !has(c, &n) => {
                put(a);
                put(b);
                true
            }
            Kind::Block(b) if last => {
                put(b);
                true
            }
            Kind::While(c, b) if last && !has(c, &n) && calm(b) => {
                put(b);
                true
            }
            Kind::For(a, c, s, b) if last => match a.as_deref_mut() {
                Some(Stmt { kind, .. }) if first_value(kind, &n) => {
                    if let Kind::Do(Expr::Set(_, _, b)) = kind {
                        *kind = Kind::Let(Var { init: Some((**b).clone()), ..d.clone() });
                    }
                    true
                }
                a => {
                    let free = !a.is_some_and(|a| mentions(std::slice::from_ref(a), &n)) && !c.iter().chain(s.iter()).any(|e| has(e, &n)) && calm(b);
                    if free {
                        put(b);
                    }
                    free
                }
            },
            Kind::Switch(e, c) if last && !has(e, &n) => {
                c.iter_mut().for_each(|c| put(&mut c.1));
                true
            }
            _ => false,
        };
        if done {
            v.remove(i);
        } else {
            let bare = |s: &Stmt| matches!(&s.kind, Kind::Let(d) if d.init.is_none());
            let mut to = j - 1;
            while to > i && bare(&v[to]) {
                to -= 1;
            }
            let s = v.remove(i);
            v.insert(to, s);
        }
    }
    for s in v {
        match &mut s.kind {
            Kind::If(_, a, b) => {
                tidy(u, a);
                tidy(u, b);
            }
            Kind::While(_, b) | Kind::For(_, _, _, b) | Kind::Block(b) => tidy(u, b),
            Kind::Switch(_, c) => c.iter_mut().for_each(|c| tidy(u, &mut c.1)),
            _ => {}
        }
    }
}

/// The name of a function that every model has.
fn own_name<'a>(f: &'a str, prefix: &str) -> Option<&'a str> {
    f.strip_prefix(prefix).filter(|s| matches!(*s, "initialize" | "step" | "terminate" | "outputs" | "update" | "minor_outputs" | "derivatives" | "integrate"))
}

impl Module {
    fn new(src: &str, m: &str, owner: &'static str) -> R<Module> {
        let u = read(src)?;
        let mut used = HashSet::new();
        for f in &u.funcs {
            used.insert(f.name.clone());
            used.extend(f.params.iter().map(|p| p.0.clone()));
            lets(&f.body, &mut |v| {
                used.insert(v.name.clone());
            });
        }
        u.structs.iter().for_each(|s| used.extend(s.fields.iter().map(|f| f.0.clone())));
        let words = used
            .iter()
            .filter(|w| WORDS.contains(&format!(" {w} ")))
            .map(|w| {
                let mut n = format!("{w}_");
                while used.contains(&n) {
                    n.push('_');
                }
                (w.clone(), n)
            })
            .collect();
        let mut o = Module { u, globals: HashMap::new(), types: HashMap::new(), sigs: HashMap::new(), tables: HashMap::new(), prefix: format!("{m}_"), words, owner, extra: RefCell::default() };
        for s in &o.u.structs {
            let base = s.name.split('#').next().unwrap();
            let letter = base.split('_').next().unwrap_or_default();
            let mut n = match (letter, base.ends_with("_T")) {
                ("U", true) => "Inputs",
                ("Y", true) => "Outputs",
                ("B", true) => "Signals",
                ("L", true) => "Shown",
                ("X", true) => "States",
                ("P", true) => "Params",
                ("RT", true) => "Run",
                _ => "Memory",
            }
            .to_string();
            for p in s.name.split('#').skip(1) {
                n += &capital(p).replace('_', "");
            }
            while o.types.values().any(|v| *v == n) {
                n.push('X');
            }
            o.types.insert(s.name.clone(), n);
        }
        for g in &o.u.globals {
            if let (Ty::Array(..), true) = (&g.ty, g.fixed) {
                o.tables.insert(g.name.clone(), (g.name.to_uppercase(), g.ty.clone()));
                continue;
            }
            let f = g.name.strip_prefix(&o.prefix).unwrap_or(&g.name);
            let f = if f == "M" { "run".to_string() } else { f.to_lowercase() };
            o.globals.insert(g.name.clone(), (f, g.ty.clone()));
        }
        o.signatures();
        Ok(o)
    }
    fn word(&self, s: &str) -> String {
        self.words.get(s).cloned().unwrap_or_else(|| s.into())
    }
    fn signatures(&mut self) {
        let mut taken: HashSet<String> = ["new", "default"].iter().map(|s| s.to_string()).collect();
        let own = |f: &str| own_name(f, &self.prefix).map(str::to_string);
        taken.extend(self.u.funcs.iter().filter_map(|f| own(&f.name)));
        for f in &self.u.funcs {
            let n = own(&f.name).unwrap_or_else(|| {
                let mut n = self.word(&f.name);
                while taken.contains(&n) {
                    n.push('_');
                }
                n
            });
            taken.insert(n.clone());
            let params = f.params.iter().map(|p| (p.1.clone(), if let Ty::Ptr(_, m) = p.1 { Mode::Ref(m) } else { Mode::Value })).collect();
            // The public ones are methods whatever they do.
            let uses = if matches!(own(&f.name).as_deref(), Some("initialize" | "step" | "terminate")) { Uses::Writes } else { Uses::Nothing };
            self.sigs.insert(f.name.clone(), Sig { name: n, ret: f.ret.clone(), params, uses, parts: HashSet::new() });
        }
        loop {
            let mut again = false;
            for f in &self.u.funcs {
                let mut s = self.sigs[&f.name].clone();
                for (k, (n, _)) in f.params.iter().enumerate() {
                    let Mode::Ref(m) = s.params[k].1 else { continue };
                    let mut many = false;
                    all(&f.body, &mut |e| match e {
                        Expr::At(a, _) | Expr::Bin(_, a, _) | Expr::Cast(Ty::Ptr(..), a) => many |= **a == Expr::Var(n.clone()),
                        Expr::Call(g, v) => {
                            for (j, a) in v.iter().enumerate() {
                                if *a == Expr::Var(n.clone()) {
                                    many |= match self.sigs.get(g) {
                                        Some(q) => matches!(q.params[j].1, Mode::Slice(_)),
                                        None => !matches!(s.params[k].0.inner(), Some(Ty::Struct(_))),
                                    };
                                }
                            }
                        }
                        _ => {}
                    });
                    lets(&f.body, &mut |v| many |= matches!(v.ty, Ty::Ptr(..)) && v.init.as_ref().is_some_and(|e| root(e) == Some(n)));
                    if many && !matches!(s.params[k].0.inner(), Some(Ty::Struct(_))) {
                        s.params[k].1 = Mode::Slice(m);
                        again = true;
                    }
                }
                let mut own = HashSet::new();
                lets(&f.body, &mut |v| {
                    own.insert(v.name.clone());
                });
                own.extend(f.params.iter().map(|p| p.0.clone()));
                let (mut uses, mut parts) = (s.uses, s.parts.clone());
                all(&f.body, &mut |e| {
                    match e {
                        Expr::Var(n) if self.globals.contains_key(n) && !own.contains(n) && uses == Uses::Nothing => uses = Uses::Reads,
                        Expr::Call(g, _) => {
                            if let Some(q) = self.sigs.get(g) {
                                if q.uses > uses {
                                    uses = q.uses;
                                }
                                parts.extend(q.parts.iter().cloned());
                            }
                        }
                        Expr::Field(..) => {
                            if let Some((g, f)) = part(e).filter(|p| self.globals.contains_key(&p.0)) {
                                parts.insert(format!("{}.{}", self.globals[&g].0, self.word(&f)));
                            }
                        }
                        _ => {}
                    }
                });
                if uses < Uses::Writes && self.globals.keys().any(|g| !own.contains(g) && changes(&self.sigs, &f.body, g)) {
                    uses = Uses::Writes;
                }
                again |= uses != s.uses || parts.len() != s.parts.len();
                (s.uses, s.parts) = (uses, parts);
                self.sigs.insert(f.name.clone(), s);
            }
            if !again {
                return;
            }
        }
    }
    fn ty(&self, t: &Ty) -> String {
        match t {
            Ty::Struct(n) => self.types[n].clone(),
            Ty::Array(t, n) => format!("[{}; {n}]", self.ty(t)),
            t => name(t),
        }
    }
    fn zero(&self, t: &Ty) -> String {
        match t {
            Ty::Bool => "false".into(),
            Ty::Single | Ty::Double => "0.0".into(),
            Ty::Text => "None".into(),
            Ty::Struct(n) => format!("{}::default()", self.types[n]),
            Ty::Array(t, n) => format!("[{}; {n}]", self.zero(t)),
            _ => "0".into(),
        }
    }
    fn fields(&self, n: &str) -> R<&Struct> {
        self.u.structs.iter().find(|s| s.name == n).map_or_else(|| err(format!("the structure '{n}' is not known.")), Ok)
    }
    fn structs(&self) -> R<String> {
        let mut o = String::new();
        for s in &self.u.structs {
            let n = &self.types[&s.name];
            let small = |t: &Ty| {
                let mut t = t;
                loop {
                    match t {
                        Ty::Array(_, n) if *n > 32 => return false,
                        Ty::Array(q, _) => t = q,
                        _ => return true,
                    }
                }
            };
            let easy = !s.name.starts_with("P_") && s.fields.iter().all(|f| small(&f.1));
            if !s.note.is_empty() {
                o += &doc(&s.note);
            }
            o += &format!("#[derive(Clone, Copy, Debug{})]\npub struct {n} {{\n", if easy { ", Default" } else { "" });
            for (f, t, note) in &s.fields {
                if !note.is_empty() {
                    o += &doc(&note.replace("NULL", "`None`"));
                }
                let t = if *t == Ty::Text { "Option<&'static str>".into() } else { self.ty(t) };
                o += &format!("pub {}: {t},\n", self.word(f));
            }
            o += "}\n";
            if !easy {
                let init = self.u.globals.iter().find(|g| g.ty == Ty::Struct(s.name.clone())).and_then(|g| g.init.as_ref());
                let body = match init {
                    Some(e) => self.initial(e, &Ty::Struct(s.name.clone()))?,
                    None => format!("Self {{\n{}}}", s.fields.iter().map(|(f, t, _)| format!("{}: {},\n", self.word(f), self.zero(t))).collect::<String>()),
                };
                o += &format!("impl Default for {n} {{\nfn default() -> Self {{\n{body}\n}}\n}}\n");
            }
            o += "\n";
        }
        Ok(o)
    }
    /// A list of values for a structure or an array.
    fn initial(&self, e: &Expr, t: &Ty) -> R<String> {
        match (e, t) {
            (Expr::List(v), Ty::Struct(n)) => {
                let s = self.fields(n)?;
                let mut o = format!("{} {{\n", self.types[n]);
                for (k, (f, t, _)) in s.fields.iter().enumerate() {
                    let v = v.get(k).map_or_else(|| Ok(self.zero(t)), |e| self.initial(e, t))?;
                    o += &format!("{}: {v},\n", self.word(f));
                }
                Ok(o + "}")
            }
            (Expr::List(v), Ty::Array(t, n)) => {
                let mut o = v.iter().map(|e| self.initial(e, t)).collect::<R<Vec<_>>>()?;
                if o.len() == *n && *n > 1 && o.iter().all(|s| *s == o[0]) {
                    return Ok(format!("[{}; {n}]", o[0]));
                }
                o.resize(*n, self.zero(t));
                Ok(format!("[{}]", o.join(", ")))
            }
            (Expr::List(v), t) if v.len() == 1 => self.initial(&v[0], t),
            (e, t) => Fun::new(self, "Self").value(e, t),
        }
    }
    fn functions(&self, public: &dyn Fn(&str) -> bool) -> R<(String, String)> {
        let (mut free, mut own) = (String::new(), String::new());
        for f in &self.u.funcs {
            let s = &self.sigs[&f.name];
            let mut w = Fun::new(self, "self");
            w.ret = f.ret.clone();
            let text = w.function(f, s, public(&f.name)).map_err(|e| {
                let of = f.note.lines().next().unwrap_or_default();
                let of = if of.is_empty() { format!("'{}'", f.name) } else { format!("'{}' ({})", f.name, of.trim_end_matches('.')) };
                MError::new("RTW:rust:unsupported", format!("The function {of} of the generated code cannot be written in Rust: {}", e.msg))
            })?;
            if s.uses == Uses::Nothing { &mut free } else { &mut own }.push_str(&(text + "\n"));
        }
        Ok((free, own))
    }
    fn tables(&self) -> R<String> {
        let mut o = String::new();
        for g in &self.u.globals {
            if let (Some((n, t)), Some(e)) = (self.tables.get(&g.name), &g.init) {
                o += &format!("static {n}: {} = {};\n", self.ty(t), self.initial(e, t)?);
            }
        }
        Ok(if o.is_empty() { o } else { o + "\n" })
    }
    /// Functions that are taken from RustLab itself, so that the numbers are the same.
    fn library(&self) -> String {
        const MATH: &str = include_str!("../../builtins/math.rs");
        let mut need = self.extra.borrow().clone();
        if need.contains("erfc") {
            need.insert("erf");
        }
        if need.contains("erf") {
            need.insert("gammainc");
        }
        if need.contains("gammainc") || need.contains("gamma") {
            need.insert("lgamma");
        }
        let mut o = String::new();
        for n in need {
            let a = MATH.find(&format!("fn {n}(")).unwrap_or(0);
            let b = MATH[a..].find("\n}\n").map_or(a, |b| a + b + 3);
            o += &format!("{}\n", &MATH[a..b]);
        }
        o
    }
}
/// A comment for documentation.
fn doc(s: &str) -> String {
    s.lines().map(|l| format!("/// {l}").trim_end().to_string() + "\n").collect()
}
fn note(s: &str) -> String {
    s.lines().map(|l| format!("// {l}").trim_end().to_string() + "\n").collect()
}

struct Around {
    switch: bool,
    /// The labelled block inside: leaving it ends a switch, or one turn of a loop.
    block: Option<String>,
    /// The label of the loop itself, once something needs it.
    own: Option<String>,
}
/// Writes one function.
struct Fun<'a> {
    g: &'a Module,
    /// How the model is called here.
    me: &'a str,
    scope: Vec<HashMap<String, Local>>,
    ret: Ty,
    temps: usize,
    /// Loops and switches around the present statement.
    around: Vec<Around>,
    labels: usize,
}
impl<'a> Fun<'a> {
    fn new(g: &'a Module, me: &'a str) -> Fun<'a> {
        Fun { g, me, scope: vec![HashMap::new()], ret: Ty::Void, temps: 0, around: vec![], labels: 0 }
    }
    fn local(&self, n: &str) -> Option<&Local> {
        self.scope.iter().rev().find_map(|s| s.get(n))
    }
    fn add(&mut self, n: &str, l: Local) {
        self.scope.last_mut().unwrap().insert(n.into(), l);
    }
    fn temp(&mut self) -> String {
        self.temps += 1;
        format!("a{}_", self.temps)
    }
    fn function(&mut self, f: &Func, s: &Sig, public: bool) -> R<String> {
        let mut args = match s.uses {
            Uses::Nothing => vec![],
            Uses::Reads => vec!["&self".to_string()],
            Uses::Writes => vec!["&mut self".to_string()],
        };
        for ((n, _), (t, mode)) in f.params.iter().zip(&s.params) {
            let r = self.g.word(n);
            let elem = t.inner().cloned().unwrap_or(Ty::Void);
            let e = self.g.ty(&elem);
            let ptr = |place: String, slice: bool| Some(Ptr { place, off: None, elem: elem.clone(), single: !slice, slice, root: r.clone() });
            let m = |m: bool| if m { "mut " } else { "" };
            let (text, ptr) = match mode {
                Mode::Value => {
                    let again = changes(&self.g.sigs, &f.body, n);
                    (format!("{}{r}: {}", m(again), self.g.ty(t)), None)
                }
                Mode::Ref(q) => (format!("{r}: &{}{e}", m(*q)), ptr(if let Ty::Struct(_) = elem { r.clone() } else { format!("*{r}") }, false)),
                Mode::Slice(q) => (format!("{r}: &{}[{e}]", m(*q)), ptr(r.clone(), true)),
            };
            args.push(text);
            self.add(n, Local { name: r, ty: t.clone(), ptr, least: None });
        }
        let ret = if f.ret == Ty::Void { String::new() } else { format!(" -> {}", self.g.ty(&f.ret)) };
        let mut body = f.body.clone();
        if f.name == format!("{}integrate", self.g.prefix) {
            // The states are one row of numbers for the solver.
            return self.solver(f);
        }
        tidy(&self.g.sigs, &mut body);
        let mut b = typed(self.block(&body)?);
        // The last value needs no `return`.
        if let Some(Stmt { kind: Kind::Return(e), tail: None, .. }) = body.last() {
            let cut = b.trim_end().rfind("return").unwrap_or(0);
            let last = b[cut..].trim_end();
            if e.is_none() {
                b.truncate(cut);
            } else if last.lines().count() == 1 {
                let v = last.trim_start_matches("return ").trim_end_matches(';').to_string();
                b.truncate(cut);
                b += &(v + "\n");
            }
        }
        let said = match own_name(&f.name, &self.g.prefix) {
            Some("initialize") if f.note.is_empty() => "Set everything to its first value.",
            Some("step") if f.note.is_empty() => "Compute the outputs for the present time and go one step on.",
            Some("terminate") if f.note.is_empty() => "Nothing is left to free; call it at the end all the same.",
            _ => &f.note,
        };
        Ok(format!("{}{}fn {}({}){ret} {{\n{b}}}\n", doc(said), if public { "pub " } else { "" }, s.name, args.join(", ")))
    }
    /// Statements of a block, in a scope of their own.
    fn block(&mut self, v: &[Stmt]) -> R<String> {
        self.scope.push(HashMap::new());
        let r = self.list(v);
        self.scope.pop();
        r
    }
    fn list(&mut self, v: &[Stmt]) -> R<String> {
        let mut o = String::new();
        for (k, s) in v.iter().enumerate() {
            s.notes.iter().for_each(|n| o += &note(n));
            let t = self.stmt(s, &v[k + 1..])?;
            o += &t;
            if let Some(n) = &s.tail {
                if t.ends_with('\n') && !n.contains('\n') {
                    o.pop();
                    o += &format!(" // {n}\n");
                }
            }
            if matches!(s.kind, Kind::Return(_) | Kind::Break | Kind::Continue) {
                break;
            }
        }
        Ok(o)
    }
    fn stmt(&mut self, s: &Stmt, rest: &[Stmt]) -> R<String> {
        match &s.kind {
            Kind::Note => Ok(String::new()),
            Kind::Let(v) => self.declare(v, rest),
            Kind::Do(e) => self.act(e),
            Kind::Block(b) => Ok(format!("{{\n{}}}\n", self.block(b)?)),
            Kind::Return(None) => Ok("return;\n".into()),
            Kind::Return(Some(e)) => Ok(format!("return {};\n", self.value(e, &self.ret.clone())?)),
            Kind::If(c, a, b) => {
                let mut o = String::new();
                // `if (++n >= 3)` counts in a statement of its own.
                let mut c = c.clone();
                if let Expr::Bin(_, a, _) = &mut c {
                    if let Expr::Step(true, _, x) = &**a {
                        let x = (**x).clone();
                        o += &self.act(a)?;
                        **a = x;
                    }
                }
                o += &format!("if {} {{\n{}", self.test(&c)?, self.block(a)?);
                match &b[..] {
                    [] => o += "}\n",
                    [Stmt { kind: Kind::If(c, ..), notes, .. }] if notes.is_empty() && !matches!(c, Expr::Bin(_, a, _) if matches!(**a, Expr::Step(true, ..))) => o += &format!("}} else {}", self.stmt(&b[0], &[])?),
                    b => o += &format!("}} else {{\n{}}}\n", self.block(b)?),
                }
                Ok(o)
            }
            Kind::While(c, b) => self.turn(Some(c), None, b),
            Kind::For(a, c, d, b) => self.count(a.as_deref(), c.as_ref(), d.as_ref(), b),
            Kind::Switch(e, v) => self.switch(e, v),
            Kind::Break | Kind::Continue => {
                // Rust's `match` is not left by `break`, and a jump across a labelled block names its goal.
                let brk = s.kind == Kind::Break;
                let Some(k) = self.around.iter().rposition(|a| brk || !a.switch) else { return err("a jump stands outside of a loop.") };
                let a = &self.around[k];
                if let (true, Some(l)) = (a.switch != (s.kind == Kind::Continue), &a.block) {
                    return Ok(format!("break {l};\n"));
                }
                let word = if brk { "break" } else { "continue" };
                if !self.around[k..].iter().any(|a| a.block.is_some()) {
                    return Ok(format!("{word};\n"));
                }
                let l = self.around[k].own.clone().unwrap_or_else(|| self.label());
                self.around[k].own = Some(l.clone());
                Ok(format!("{word} {l};\n"))
            }
        }
    }
    fn label(&mut self) -> String {
        self.labels += 1;
        format!("'l{}", self.labels)
    }
    fn switch(&mut self, e: &Expr, v: &[(Vec<Option<Expr>>, Vec<Stmt>)]) -> R<String> {
        let x = self.expr(e)?;
        let to = self.promoted(&x.ty);
        let head = self.conv(&x, &to);
        let mut v: Vec<_> = v.to_vec();
        let count = v.len();
        for k in 0..count {
            let body = &mut v[k].1;
            let end = body.iter().rposition(|s| s.kind != Kind::Note);
            match end.map(|k| body[k].kind.clone()) {
                Some(Kind::Break) => {
                    body.truncate(end.unwrap());
                }
                Some(Kind::Return(_) | Kind::Continue) => {}
                _ if k + 1 == v.len() => {}
                // `case` falls through into the next one.
                _ => {
                    let next = v[k + 1].1.clone();
                    v[k].1.extend(next);
                    let body = &mut v[k].1;
                    match body.last().map(|s| &s.kind) {
                        Some(Kind::Break) => {
                            body.pop();
                        }
                        Some(Kind::Return(_)) => {}
                        _ if k + 2 == count => {}
                        _ => return err("a case that falls through is not understood."),
                    }
                }
            }
        }
        let l = v.iter().any(|c| leaves(&c.1)).then(|| self.label());
        self.around.push(Around { switch: true, block: l.clone(), own: None });
        v.sort_by_key(|c| c.0.contains(&None));
        let mut o = format!("match {head} {{\n");
        for (labels, body) in &v {
            let l = if labels.contains(&None) { "_".to_string() } else { labels.iter().flatten().map(|e| self.value(e, &to)).collect::<R<Vec<_>>>()?.join(" | ") };
            let b = self.block(body)?;
            o += &if b.is_empty() { format!("{l} => {{}}\n") } else { format!("{l} => {{\n{b}}}\n") };
        }
        self.around.pop();
        if !v.iter().any(|c| c.0.contains(&None)) {
            o += "_ => {}\n";
        }
        o += "}\n";
        Ok(match l {
            Some(l) => format!("{l}: {{\n{o}}}\n"),
            None => o,
        })
    }
    /// A loop with a condition, and what is done after each turn.
    fn turn(&mut self, c: Option<&Expr>, d: Option<&Expr>, b: &[Stmt]) -> R<String> {
        let next = (d.is_some() && continues(b)).then(|| self.label());
        let c = c.filter(|c| !endless(c));
        let head = match c {
            Some(c) => format!("while {}", self.test(c)?),
            None => "loop".into(),
        };
        self.around.push(Around { switch: false, block: next.clone(), own: None });
        let mut body = self.block(b)?;
        let l = self.around.pop().unwrap().own.map(|l| format!("{l}: ")).unwrap_or_default();
        if let Some(next) = next {
            body = format!("{next}: {{\n{body}}}\n");
        }
        if let Some(d) = d {
            body += &self.act(d)?;
        }
        Ok(format!("{l}{head} {{\n{body}}}\n"))
    }
    /// `for`: a range if the counter simply runs through one.
    fn count(&mut self, a: Option<&Stmt>, c: Option<&Expr>, d: Option<&Expr>, b: &[Stmt]) -> R<String> {
        self.scope.push(HashMap::new());
        let r = match self.range(a, c, d, b)? {
            Some(r) => Ok(r),
            None => (|| {
                let first = a.map_or(Ok(String::new()), |a| match &a.kind {
                    Kind::Let(v) => {
                        let mut v = v.clone();
                        v.fixed = false;
                        let o = self.declare(&v, &[Stmt::new(Kind::For(None, c.cloned(), d.cloned(), b.to_vec()))])?;
                        Ok(o)
                    }
                    _ => self.stmt(a, &[]),
                })?;
                let t = self.turn(c, d, b)?;
                Ok(if a.is_some_and(|a| matches!(a.kind, Kind::Let(_))) { format!("{{\n{first}{t}}}\n") } else { first + &t })
            })(),
        };
        self.scope.pop();
        r
    }
    fn range(&mut self, a: Option<&Stmt>, c: Option<&Expr>, d: Option<&Expr>, b: &[Stmt]) -> R<Option<String>> {
        let (Some(Stmt { kind: Kind::Let(v), .. }), Some(Expr::Bin(op, x, end)), Some(Expr::Step(_, up, y))) = (a, c, d) else { return Ok(None) };
        let me = Expr::Var(v.name.clone());
        let Some(from) = &v.init else { return Ok(None) };
        let fits = if *up { matches!(*op, "<" | "<=") } else { matches!(*op, ">" | ">=") };
        if !fits || **x != me || **y != me || changes(&self.g.sigs, b, &v.name) || has(end, &v.name) {
            return Ok(None);
        }
        // The end must stay where it is.
        let mut fixed = true;
        let calls = {
            let mut y = false;
            all(b, &mut |e| y |= matches!(e, Expr::Call(f, _) if self.g.sigs.get(f).is_some_and(|s| s.uses == Uses::Writes)));
            y
        };
        inside(end, &mut |e| match e {
            Expr::Var(n) if self.local(n).is_some() => fixed &= !changes(&self.g.sigs, b, n),
            Expr::Var(n) => fixed &= !self.g.globals.contains_key(n) || !calls && !changes(&self.g.sigs, b, n),
            Expr::Call(..) | Expr::Set(..) | Expr::Step(..) => fixed = false,
            _ => {}
        });
        if !fixed {
            return Ok(None);
        }
        let (s, e) = (self.expr(from)?, self.expr(end)?);
        let size = |e: &Ex| e.ty == Ty::Size || e.lit && !e.negative() && matches!(e.ty, Ty::Int(..));
        let ty = if size(&s) && size(&e) { Ty::Size } else { Ty::INT };
        let (s, e) = (Ex { s: self.conv(&s, &ty), ..s }, Ex { s: self.conv(&e, &ty), ..e });
        // Sums bind tighter than the dots.
        let text = |e: &Ex| if e.prec < 2 { format!("({})", e.s) } else { e.s.clone() };
        let r = match (*op, up) {
            ("<", _) => format!("{}..{}", text(&s), text(&e)),
            ("<=", _) => format!("{}..={}", text(&s), text(&e)),
            (">=", _) => format!("({}..={}).rev()", text(&e), text(&s)),
            _ => format!("({} + 1..={}).rev()", text(&e), text(&s)),
        };
        let lo = if *up { &s } else { &e };
        let least = if lo.lit { lo.s.parse().ok() } else { None };
        let used = mentions(b, &v.name);
        let n = self.g.word(&v.name);
        self.add(&v.name, Local { name: n.clone(), ty, ptr: None, least });
        self.around.push(Around { switch: false, block: None, own: None });
        let body = self.block(b)?;
        let l = self.around.pop().unwrap().own.map(|l| format!("{l}: ")).unwrap_or_default();
        Ok(Some(format!("{l}for {} in {r} {{\n{body}}}\n", if used { &n } else { "_" })))
    }
    fn declare(&mut self, v: &Var, rest: &[Stmt]) -> R<String> {
        let n = self.g.word(&v.name);
        if v.once {
            if !v.fixed {
                return err(format!("the static variable '{}' is not constant.", v.name));
            }
            let Some(e) = &v.init else { return err("a table without values.") };
            let up = n.to_uppercase();
            let t = self.g.initial(e, &v.ty)?;
            self.add(&v.name, Local { name: up.clone(), ty: v.ty.clone(), ptr: None, least: None });
            return Ok(format!("const {up}: {} = {t};\n", self.g.ty(&v.ty)));
        }
        if let Ty::Ptr(..) = v.ty {
            return self.alias(v, rest);
        }
        let (text, many) = if plain(&v.ty) {
            let mut f = Flow { u: &self.g.sigs, n: &v.name, init: false, many: false, hidden: 0, ends: vec![] };
            f.list(rest, if v.init.is_some() { 2 } else { 1 });
            match &v.init {
                Some(e) => {
                    let e = self.expr(e)?;
                    let s = self.conv(&e, &v.ty);
                    let bare = (e.lit || s.parse::<f64>().is_ok()) && !matches!(v.ty, Ty::Double | Ty::INT | Ty::Bool);
                    (if bare { format!(": {} = {s}", name(&v.ty)) } else { format!(" = {s}") }, f.many)
                }
                None if f.init => (if matches!(v.ty, Ty::Double | Ty::INT | Ty::Bool) { format!(" = {}", self.g.zero(&v.ty)) } else { format!(": {} = {}", name(&v.ty), self.g.zero(&v.ty)) }, f.many || mentions(rest, &v.name) && changes(&self.g.sigs, rest, &v.name)),
                None => (format!(": {}", name(&v.ty)), f.many),
            }
        } else {
            let s = match &v.init {
                Some(Expr::List(_)) => self.g.initial(v.init.as_ref().unwrap(), &v.ty)?,
                Some(e) => self.expr(e)?.s,
                None => self.g.zero(&v.ty),
            };
            let mut t = &v.ty;
            while let Ty::Array(q, _) = t {
                t = q;
            }
            let bare = !matches!(*t, Ty::Double | Ty::INT | Ty::Bool | Ty::Struct(_));
            (if bare { format!(": {} = {s}", self.g.ty(&v.ty)) } else { format!(" = {s}") }, changes(&self.g.sigs, rest, &v.name))
        };
        self.add(&v.name, Local { name: n.clone(), ty: v.ty.clone(), ptr: None, least: None });
        Ok(format!("let {}{n}{text};\n", if many { "mut " } else { "" }))
    }
    /// A pointer in a variable becomes a place and, if needed, an offset.
    fn alias(&mut self, v: &Var, rest: &[Stmt]) -> R<String> {
        let init = match &v.init {
            Some(e) => Some(self.pointer(e)?),
            None => {
                // It must point into one array only.
                let mut found = None;
                let mut one = true;
                all(rest, &mut |e| {
                    if let Expr::Set("", a, b) = e {
                        if **a == Expr::Var(v.name.clone()) {
                            let r = part(b).map(|p| p.1).or_else(|| root(b).map(str::to_string));
                            one &= found.as_ref().is_none_or(|(q, _)| *q == r);
                            found = Some((r, b.clone()));
                        }
                    }
                });
                match found {
                    Some((_, b)) if one => {
                        let mut p = self.pointer(&b)?;
                        p.off = None;
                        Some(p)
                    }
                    _ => return err(format!("the pointer '{}' is not understood.", v.name)),
                }
            }
        };
        let mut p = init.unwrap();
        let moves = v.init.is_none() || changes(&self.g.sigs, rest, &v.name) && {
            let mut y = false;
            all(rest, &mut |e| y |= matches!(e, Expr::Set(_, a, _) | Expr::Step(_, _, a) if **a == Expr::Var(v.name.clone())));
            y
        };
        let mut o = String::new();
        let n = self.g.word(&v.name);
        let easy = p.off.as_ref().is_none_or(|e| e.lit);
        if moves || !easy {
            let first = match &p.off {
                Some(e) => self.conv(e, &Ty::Size),
                None => "0".into(),
            };
            o = format!("let {}{n}{} = {first};\n", if moves { "mut " } else { "" }, if p.off.as_ref().is_none_or(|e| e.lit) { ": usize" } else { "" });
            p.off = Some(Ex::new(n.clone(), Ty::Size, ATOM));
        }
        self.add(&v.name, Local { name: n, ty: v.ty.clone(), ptr: Some(p), least: None });
        Ok(o)
    }
    /// What a pointer expression points to.
    fn pointer(&mut self, e: &Expr) -> R<Ptr> {
        match e {
            Expr::Cast(Ty::Ptr(..), a) => self.pointer(a),
            Expr::Un('&', a) => match &**a {
                Expr::At(b, i) => {
                    let p = self.pointer(b)?;
                    let i = self.expr(i)?;
                    self.shifted(p, i)
                }
                a => {
                    let x = self.expr(a)?;
                    if let Ty::Array(..) = x.ty {
                        return self.pointer(a);
                    }
                    Ok(Ptr { root: trunk(&x.s), place: x.s, off: None, elem: x.ty, single: true, slice: false })
                }
            },
            Expr::Bin(o @ ("+" | "-"), a, b) => {
                let mut p = self.pointer(a)?;
                let i = self.expr(b)?;
                if *o == "-" {
                    let Some(at) = p.off.take() else { return err("a pointer in front of an array is not understood.") };
                    p.off = Some(self.arith("-", at, i));
                    return Ok(p);
                }
                self.shifted(p, i)
            }
            Expr::Var(n) if self.local(n).is_some_and(|l| l.ptr.is_some()) => Ok(self.local(n).unwrap().ptr.clone().unwrap()),
            Expr::Var(n) if n == "NULL" => Ok(Ptr { place: String::new(), off: None, elem: Ty::Void, single: false, slice: false, root: String::new() }),
            e => {
                let x = self.expr(e)?;
                let Ty::Array(t, _) = x.ty else { return err(format!("the address '{}' is not understood.", x.s)) };
                Ok(Ptr { root: trunk(&x.s), place: x.s, off: None, elem: *t, single: false, slice: false })
            }
        }
    }
    fn shifted(&mut self, mut p: Ptr, i: Ex) -> R<Ptr> {
        if p.single {
            return err("an offset to a single value is not understood.");
        }
        if i.lit && i.s == "0" {
            return Ok(p);
        }
        p.off = Some(match p.off.take() {
            Some(o) => self.arith("+", o, i),
            None => i,
        });
        Ok(p)
    }
    fn conv(&self, e: &Ex, to: &Ty) -> String {
        self.cast(e, to).s
    }
    fn cast(&self, e: &Ex, to: &Ty) -> Ex {
        if e.ty == *to || *to == Ty::Void {
            return e.clone();
        }
        let s = |s: String, prec: u8| Ex::new(s, to.clone(), prec);
        let whole = matches!(e.ty, Ty::Int(..));
        if e.lit && whole {
            let hex = e.s.starts_with("0x");
            let v = e.s.parse::<i128>().unwrap_or(0);
            match to {
                Ty::Bool => return s((e.s != "0").to_string(), ATOM),
                Ty::Single | Ty::Double if !hex => return Ex { s: format!("{}.0", e.s), ty: to.clone(), ..e.clone() },
                Ty::Int(n, sign) if !hex => {
                    let (lo, hi) = if *sign { (-(1i128 << (n - 1)), (1i128 << (n - 1)) - 1) } else { (0, (1i128 << n) - 1) };
                    if (lo..=hi).contains(&v) {
                        return Ex { ty: to.clone(), ..e.clone() };
                    }
                }
                Ty::Int(64, _) => return Ex { ty: to.clone(), ..e.clone() },
                Ty::Size if v >= 0 && !hex => return Ex { ty: to.clone(), ..e.clone() },
                _ => {}
            }
        }
        let t = e.typed();
        match (&e.ty, to) {
            (Ty::Bool, Ty::Single | Ty::Double) => s(format!("{} as u8 as {}", t.at(CAST), name(to)), CAST),
            (_, Ty::Bool) => s(format!("{} != {}", e.at(5), if e.ty.float() { "0.0" } else { "0" }), 4),
            _ => s(format!("{} as {}", t.at(CAST), name(to)), CAST),
        }
    }
    fn promoted(&self, t: &Ty) -> Ty {
        match t {
            Ty::Bool => Ty::INT,
            Ty::Int(n, _) if *n < 32 => Ty::INT,
            t => t.clone(),
        }
    }
    /// The type that C computes in.
    fn common(&self, a: &Ex, b: &Ex) -> Ty {
        let (p, q) = (self.promoted(&a.ty), self.promoted(&b.ty));
        match (&p, &q) {
            (Ty::Double, _) | (_, Ty::Double) => Ty::Double,
            (Ty::Single, _) | (_, Ty::Single) => Ty::Single,
            (Ty::Size, Ty::Size) => Ty::Size,
            (Ty::Size, _) if b.lit && !b.negative() => Ty::Size,
            (_, Ty::Size) if a.lit && !a.negative() => Ty::Size,
            (Ty::Size, t) | (t, Ty::Size) => t.clone(),
            (Ty::Int(m, s), Ty::Int(n, r)) => match m.cmp(n) {
                std::cmp::Ordering::Greater => p,
                std::cmp::Ordering::Less => q,
                _ => Ty::Int(*m, *s && *r),
            },
            _ => p,
        }
    }
    fn arith(&self, o: &str, a: Ex, b: Ex) -> Ex {
        if matches!(o, "&" | "|" | "^") && a.ty == Ty::Bool && b.ty == Ty::Bool {
            let p = level(o);
            return Ex::new(format!("{} {o} {}", a.at(p), b.at(p + 1)), Ty::Bool, p);
        }
        if matches!(o, "<<" | ">>") {
            let t = self.promoted(&a.ty);
            let a = self.cast(&a, &t);
            let p = level(o);
            return Ex::new(format!("{} {o} {}", guard(&a, o, p), b.at(p + 1)), t, p);
        }
        let mut t = self.common(&a, &b);
        if t == Ty::Size && o == "-" {
            t = Ty::INT;
        }
        let (mut a, b) = (self.cast(&a, &t), self.cast(&b, &t));
        if let (Ty::Int(_, false), "+" | "-" | "*") = (&t, o) {
            let f = match o {
                "+" => "wrapping_add",
                "-" => "wrapping_sub",
                _ => "wrapping_mul",
            };
            return Ex::new(format!("{}.{f}({})", a.object(), b.s), t, ATOM);
        }
        if a.lit && b.lit && !matches!(t, Ty::Double | Ty::INT) {
            a = a.typed();
        }
        let p = level(o);
        let text = format!("{} {o} {}", guard(&a, o, p), if b.negative() && p < 10 && !b.lit { format!("({})", b.s) } else { b.at(p + 1) });
        Ex::new(text, t, p)
    }
    fn compare(&self, o: &str, a: Ex, b: Ex) -> Ex {
        if a.ty == Ty::Bool && b.ty == Ty::Bool || a.ty == Ty::Bool && b.lit && matches!(b.ty, Ty::Int(..)) {
            let b = self.cast(&b, &Ty::Bool);
            return match (o, b.s.as_str()) {
                ("!=", "false") | ("==", "true") => a,
                ("==", "false") | ("!=", "true") => Ex::new(format!("!{}", a.at(UNARY)), Ty::Bool, UNARY),
                _ => Ex::new(format!("{} {o} {}", a.at(5), b.at(5)), Ty::Bool, 4),
            };
        }
        let mut t = self.common(&a, &b);
        // Small numbers compare as they are if the other one fits.
        if a.ty == b.ty {
            t = a.ty.clone();
        }
        let (a, b) = (self.cast(&a, &t), self.cast(&b, &t));
        Ex::new(format!("{} {o} {}", guard(&a, o, 5), b.at(5)), Ty::Bool, 4)
    }
    fn test(&mut self, e: &Expr) -> R<String> {
        let x = self.expr(e)?;
        Ok(self.conv(&x, &Ty::Bool))
    }
    /// An expression converted to a type.
    fn value(&mut self, e: &Expr, to: &Ty) -> R<String> {
        let x = self.expr(e)?;
        Ok(self.conv(&x, to))
    }
    fn expr(&mut self, e: &Expr) -> R<Ex> {
        Ok(match e {
            Expr::Num(s, t) => {
                let mut s = s.clone();
                if t.float() {
                    if s.starts_with('.') {
                        s.insert(0, '0');
                    }
                    if s.ends_with('.') {
                        s.push('0');
                    }
                }
                Ex { s, ty: t.clone(), prec: ATOM, lit: true }
            }
            Expr::Text(s) => Ex::new(format!("\"{s}\""), Ty::Text, ATOM),
            Expr::Var(n) => self.name(n)?,
            Expr::Field(a, f) => {
                let x = self.expr(a)?;
                let t = match &x.ty {
                    Ty::Ptr(t, _) => (**t).clone(),
                    t => t.clone(),
                };
                let Ty::Struct(n) = &t else { return err(format!("'{}' is not a structure.", x.s)) };
                let s = self.g.fields(n)?;
                let Some((_, t, _)) = s.fields.iter().find(|q| q.0 == *f) else { return err(format!("there is no field '{f}'.")) };
                Ex::new(format!("{}.{}", x.at(ATOM), self.g.word(f)), t.clone(), ATOM)
            }
            Expr::At(a, i) => {
                let p = self.pointer(a)?;
                let i = self.expr(i)?;
                let i = match p.off.clone() {
                    Some(o) => self.arith("+", o, i),
                    None => i,
                };
                if p.single {
                    return if i.s == "0" { Ok(Ex::new(p.place, p.elem, UNARY)) } else { err("an index into a single value is not understood.") };
                }
                Ex::new(format!("{}[{}]", p.place, self.conv(&i, &Ty::Size)), p.elem, ATOM)
            }
            Expr::Un('*', a) => {
                let p = self.pointer(a)?;
                if p.single {
                    let prec = if p.place.starts_with('*') { UNARY } else { ATOM };
                    return Ok(Ex::new(p.place, p.elem, prec));
                }
                let i = p.off.map_or("0".into(), |o| self.conv(&o, &Ty::Size));
                Ex::new(format!("{}[{i}]", p.place), p.elem, ATOM)
            }
            Expr::Un('-', a) => {
                let x = self.expr(a)?;
                let t = self.promoted(&x.ty);
                let t = if t == Ty::Size { Ty::INT } else { t };
                let x = self.cast(&x, &t);
                match t {
                    Ty::Int(_, false) => Ex::new(format!("{}.wrapping_neg()", x.object()), t, ATOM),
                    _ if x.negative() => Ex::new(format!("-({})", x.s), t, UNARY),
                    _ => Ex { s: format!("-{}", x.at(UNARY)), ty: t, prec: UNARY, lit: x.lit },
                }
            }
            Expr::Un('+', a) => self.expr(a)?,
            Expr::Un('~', a) => {
                let x = self.expr(a)?;
                let t = self.promoted(&x.ty);
                let x = self.cast(&x, &t).typed();
                Ex::new(format!("!{}", x.at(UNARY)), t, UNARY)
            }
            Expr::Un('!', a) => {
                let x = self.expr(a)?;
                if x.ty != Ty::Bool {
                    return Ok(Ex::new(format!("{} == {}", x.at(5), if x.ty.float() { "0.0" } else { "0" }), Ty::Bool, 4));
                }
                Ex::new(format!("!{}", x.at(UNARY)), Ty::Bool, UNARY)
            }
            Expr::Un(o, _) => return err(format!("the operator '{o}' is not understood here.")),
            Expr::Bin(o @ ("==" | "!="), a, b) if **b == Expr::Var("NULL".into()) => {
                let x = self.expr(a)?;
                Ex::new(format!("{}.is_{}()", x.at(ATOM), if *o == "==" { "none" } else { "some" }), Ty::Bool, ATOM)
            }
            Expr::Bin(o @ ("&&" | "||"), a, b) => {
                let (x, y) = (self.expr(a)?, self.expr(b)?);
                let (x, y) = (self.cast(&x, &Ty::Bool), self.cast(&y, &Ty::Bool));
                let p = level(o);
                Ex::new(format!("{} {o} {}", x.at(p), y.at(p + 1)), Ty::Bool, p)
            }
            Expr::Bin(o @ ("==" | "!=" | "<" | ">" | "<=" | ">="), a, b) => {
                let (x, y) = (self.expr(a)?, self.expr(b)?);
                self.compare(o, x, y)
            }
            Expr::Bin("-", a, b) if self.stays(a, b) => {
                let (x, y) = (self.expr(a)?, self.expr(b)?);
                Ex::new(format!("{} - {}", x.s, y.s), Ty::Size, 9)
            }
            Expr::Bin(o, a, b) => {
                let (x, y) = (self.expr(a)?, self.expr(b)?);
                if !plain(&x.ty) && x.ty != Ty::Size || !plain(&y.ty) && y.ty != Ty::Size {
                    return err(format!("'{} {o} {}' is not understood.", x.s, y.s));
                }
                self.arith(o, x, y)
            }
            Expr::If(c, a, b) => {
                let c = self.test(c)?;
                let (x, y) = (self.expr(a)?, self.expr(b)?);
                let t = if x.ty == y.ty { x.ty.clone() } else { self.common(&x, &y) };
                let text = |x: Ex| if x.s.starts_with("if ") { x.s } else { format!("{{ {} }}", x.s) };
                let (x, y) = (self.cast(&x, &t), self.cast(&y, &t));
                let y = if x.lit && y.lit { y.typed() } else { y };
                Ex::new(format!("if {c} {{ {} }} else {}", x.s, text(y)), t, 0)
            }
            Expr::Cast(t @ Ty::Ptr(..), _) => return err(format!("the cast to {t:?} is not understood.")),
            Expr::Cast(t, a) => {
                let x = self.expr(a)?;
                self.cast(&x, t)
            }
            Expr::Call(f, v) => self.call(f, v)?,
            Expr::Step(before, up, a) => {
                let x = self.expr(a)?;
                let o = if *up { "+=" } else { "-=" };
                let s = if *before {
                    format!("{{ {0} {o} 1; {0} }}", x.s)
                } else {
                    let t = self.temp();
                    format!("{{ let {t} = {0}; {0} {o} 1; {t} }}", x.s)
                };
                Ex::new(s, x.ty, 0)
            }
            Expr::Set(..) => return err("an assignment inside of an expression is not understood."),
            Expr::SizeOf(_) | Expr::SizeOfType(_) => return err("'sizeof' is not understood here."),
            Expr::List(_) => return err("a list is not understood here."),
        })
    }
    /// Is `a - b` never negative, for a counter `a`?
    fn stays(&self, a: &Expr, b: &Expr) -> bool {
        let (Expr::Var(n), Expr::Num(k, Ty::Int(..))) = (a, b) else { return false };
        self.local(n).is_some_and(|l| l.ty == Ty::Size && l.least.zip(k.parse().ok()).is_some_and(|(l, k)| l >= k))
    }
    fn name(&mut self, n: &str) -> R<Ex> {
        if let Some(l) = self.local(n) {
            if let Some(p) = l.ptr.as_ref().filter(|p| matches!(p.elem, Ty::Struct(_))) {
                return Ok(Ex::new(p.place.clone(), l.ty.clone(), ATOM));
            }
            return Ok(Ex::new(l.name.clone(), l.ty.clone(), ATOM));
        }
        if let Some((f, t)) = self.g.globals.get(n) {
            return Ok(Ex::new(format!("{}.{f}", self.me), t.clone(), ATOM));
        }
        if let Some((f, t)) = self.g.tables.get(n) {
            return Ok(Ex::new(f.clone(), t.clone(), ATOM));
        }
        let up = self.g.prefix.to_uppercase();
        if let (Some(k), true) = (n.strip_prefix(&up), self.g.u.defines.iter().any(|d| d.0 == n)) {
            return Ok(Ex::new(format!("{}::{k}", if self.me == "self" { "Self" } else { self.g.owner }), Ty::Double, ATOM));
        }
        let c = |s: &str, t: Ty| Ok(Ex::new(s, t, ATOM));
        let int = |n: &str| -> Option<(Ty, &str)> {
            let (sign, r) = if let Some(r) = n.strip_prefix("UINT") { (false, r) } else { (true, n.strip_prefix("INT")?) };
            let (b, k) = r.split_once('_')?;
            Some((Ty::Int(b.parse().ok()?, sign), if k == "MAX" { "MAX" } else { "MIN" }))
        };
        if let Some((t, k)) = int(n) {
            return c(&format!("{}::{k}", name(&t)), t);
        }
        match n {
            "NAN" => c("f64::NAN", Ty::Double),
            "INFINITY" | "HUGE_VAL" => c("f64::INFINITY", Ty::Double),
            "DBL_EPSILON" => c("f64::EPSILON", Ty::Double),
            "DBL_MAX" => c("f64::MAX", Ty::Double),
            "DBL_MIN" => c("f64::MIN_POSITIVE", Ty::Double),
            "FLT_EPSILON" => c("f32::EPSILON", Ty::Single),
            "FLT_MAX" => c("f32::MAX", Ty::Single),
            "FLT_MIN" => c("f32::MIN_POSITIVE", Ty::Single),
            _ => err(format!("the name '{n}' is not known.")),
        }
    }
    /// An expression whose value is not used.
    fn act(&mut self, e: &Expr) -> R<String> {
        match e {
            Expr::Cast(Ty::Void, a) => match &**a {
                Expr::Call(..) => self.act(a),
                _ => Ok(String::new()),
            },
            Expr::Step(_, up, a) => {
                if let Some(o) = self.moved(a, if *up { "+" } else { "-" }, &Expr::Num("1".into(), Ty::INT))? {
                    return Ok(o);
                }
                Ok(format!("{} {} 1;\n", self.expr(a)?.s, if *up { "+=" } else { "-=" }))
            }
            Expr::Set(o, a, b) => self.set(o, a, b),
            Expr::Call(f, v) if matches!(f.as_str(), "memset" | "memcpy" | "memmove") => self.memory(f, v),
            e => {
                let x = self.expr(e)?;
                Ok(if x.s.starts_with('{') { x.s + "\n" } else { x.s + ";\n" })
            }
        }
    }
    /// A step of a pointer that is an offset here.
    fn moved(&mut self, a: &Expr, o: &str, b: &Expr) -> R<Option<String>> {
        let Expr::Var(n) = a else { return Ok(None) };
        let Some(Local { ptr: Some(p), name, .. }) = self.local(n).cloned() else { return Ok(None) };
        if o.is_empty() {
            let q = self.pointer(b)?;
            if q.place != p.place {
                return err(format!("the pointer '{n}' changes its array."));
            }
            let at = q.off.map_or("0".to_string(), |e| self.conv(&e, &Ty::Size));
            return Ok(Some(format!("{name} = {at};\n")));
        }
        if p.off.is_none() {
            return err(format!("the pointer '{n}' is moved."));
        }
        Ok(Some(format!("{name} {o}= {};\n", self.value(b, &Ty::Size)?)))
    }
    fn set(&mut self, o: &str, a: &Expr, b: &Expr) -> R<String> {
        if let Expr::Set("", c, _) = b {
            let first = self.act(b)?;
            return Ok(first + &self.set(o, a, c)?);
        }
        if let Some(s) = self.moved(a, o, b)? {
            return Ok(s);
        }
        // `v[n++] = x` counts in a statement of its own.
        if let Expr::At(v, i) = a {
            if let Expr::Step(before, up, n) = &**i {
                if let (Expr::Var(q), false) = (&**n, has(b, root(n).unwrap_or_default())) {
                    let step = self.act(&Expr::Step(true, *up, Box::new(Expr::Var(q.clone()))))?;
                    let s = self.set(o, &Expr::At(v.clone(), n.clone()), b)?;
                    return Ok(if *before { step + &s } else { s + &step });
                }
            }
        }
        let x = self.expr(a)?;
        if x.ty == Ty::Text {
            return Ok(match b {
                Expr::Var(n) if n == "NULL" => format!("{} = None;\n", x.s),
                b => format!("{} = Some({});\n", x.s, self.expr(b)?.s),
            });
        }
        let y = self.expr(b)?;
        if o.is_empty() {
            return Ok(format!("{} = {};\n", x.s, self.conv(&y, &x.ty)));
        }
        let whole = self.arith(o, x.clone(), y.clone());
        if whole.ty == x.ty && whole.prec < CAST {
            let y = if matches!(o, "<<" | ">>") { y.s } else { self.conv(&y, &x.ty) };
            return Ok(format!("{} {o}= {y};\n", x.s));
        }
        Ok(format!("{} = {};\n", x.s, self.conv(&whole, &x.ty)))
    }
    /// `memset`, `memcpy` and `memmove`.
    fn memory(&mut self, f: &str, v: &[Expr]) -> R<String> {
        let [a, b, n] = v else { return err(format!("'{f}' is not understood.")) };
        let bare = |e: &Expr| if let Expr::Un('&', a) = e { (**a).clone() } else { e.clone() };
        // The whole thing, or some elements of it.
        let whole = matches!(n, Expr::SizeOf(x) if **x == bare(a) || **x == bare(b) || matches!(&**x, Expr::Un('*', q) if **q == *a));
        if whole {
            let e = bare(a);
            let x = self.expr(&e)?;
            let (at, t) = match &x.ty {
                Ty::Ptr(t, _) => (format!("*{}", x.s), (**t).clone()),
                t => (x.s.clone(), t.clone()),
            };
            return Ok(if f == "memset" { format!("{at} = {};\n", self.g.zero(&t)) } else { format!("{at} = {};\n", self.expr(&bare(b))?.s) });
        }
        let count = match n {
            Expr::Bin("*", n, s) if matches!(**s, Expr::SizeOfType(_) | Expr::SizeOf(_)) => (**n).clone(),
            Expr::Bin("*", s, n) if matches!(**s, Expr::SizeOfType(_) | Expr::SizeOf(_)) => (**n).clone(),
            Expr::SizeOfType(_) => Expr::Num("1".into(), Ty::INT),
            _ => return err(format!("the size given to '{f}' is not understood.")),
        };
        let n = self.expr(&count)?;
        let p = self.pointer(a)?;
        let span = |w: &Self, p: &Ptr| {
            let from = p.off.clone();
            let end = match &from {
                Some(o) => w.arith("+", o.clone(), n.clone()),
                None => n.clone(),
            };
            format!("{}..{}", from.map_or(String::new(), |o| w.conv(&o, &Ty::Size)), w.conv(&end, &Ty::Size))
        };
        if f == "memset" {
            return Ok(format!("{}[{}].fill({});\n", p.place, span(self, &p), self.g.zero(&p.elem)));
        }
        let q = self.pointer(b)?;
        if q.place == p.place {
            return Ok(format!("{}.copy_within({}, {});\n", p.place, span(self, &q), p.off.as_ref().map_or("0".into(), |o| self.conv(o, &Ty::Size))));
        }
        Ok(format!("{}[{}].copy_from_slice(&{}[{}]);\n", p.place, span(self, &p), q.place, span(self, &q)))
    }
    fn call(&mut self, f: &str, v: &[Expr]) -> R<Ex> {
        if let Some(s) = self.g.sigs.get(f).cloned() {
            return self.own(&s, v);
        }
        let mut a = v.iter().map(|e| self.expr(e)).collect::<R<Vec<_>>>()?;
        let test = match f {
            "isnan" => "is_nan",
            "isinf" => "is_infinite",
            "isfinite" => "is_finite",
            _ => "",
        };
        if !test.is_empty() && a.len() == 1 {
            let x = if a[0].ty.float() { a[0].clone() } else { self.cast(&a[0], &Ty::Double) };
            return Ok(Ex::new(format!("{}.{test}()", x.object()), Ty::Bool, ATOM));
        }
        a = a.iter().map(|x| self.cast(x, &Ty::Double)).collect();
        let method = match (f, a.len()) {
            ("sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "exp" | "log2" | "log10" | "sqrt" | "cbrt" | "floor" | "ceil" | "round" | "trunc", 1) | ("hypot" | "atan2" | "copysign", 2) => f,
            ("log", 1) => "ln",
            ("log1p", 1) => "ln_1p",
            ("expm1", 1) => "exp_m1",
            ("fabs", 1) => "abs",
            ("fmin", 2) => "min",
            ("fmax", 2) => "max",
            ("pow", 2) => "powf",
            ("fmod", 2) => {
                let (x, y) = (&a[0], &a[1]);
                return Ok(Ex::new(format!("{} % {}", x.at(10), y.at(CAST)), Ty::Double, 10));
            }
            ("erf" | "erfc" | "lgamma" | "tgamma", 1) => {
                let n = match f {
                    "erf" => "erf",
                    "erfc" => "erfc",
                    "lgamma" => "lgamma",
                    _ => "gamma",
                };
                self.g.extra.borrow_mut().insert(n);
                return Ok(Ex::new(format!("{n}({})", a[0].s), Ty::Double, ATOM));
            }
            _ => return err(format!("the function '{f}' is not supported.")),
        };
        let rest: Vec<String> = a[1..].iter().map(|x| x.s.clone()).collect();
        Ok(Ex::new(format!("{}.{method}({})", a[0].object(), rest.join(", ")), Ty::Double, ATOM))
    }
    /// A call of a function of the program. Rust does not let two arguments change the same
    /// thing, so some of them go through copies.
    fn own(&mut self, s: &Sig, v: &[Expr]) -> R<Ex> {
        if s.params.len() != v.len() {
            return err(format!("the call of '{}' has a wrong number of arguments.", s.name));
        }
        enum Arg {
            Value(Ex, HashSet<String>, bool),
            Ptr(Ptr, Mode),
        }
        let mut a = vec![];
        for (e, (t, mode)) in v.iter().zip(&s.params) {
            a.push(match mode {
                Mode::Value => {
                    let x = self.expr(e)?;
                    let (mut roots, mut calls) = (HashSet::new(), false);
                    inside(e, &mut |e| match e {
                        Expr::Field(..) | Expr::Var(_) => {
                            if let Some(r) = self.trace(e) {
                                roots.insert(r);
                            }
                        }
                        Expr::Call(f, _) => calls |= self.g.sigs.get(f).is_some_and(|s| s.uses == Uses::Writes),
                        _ => {}
                    });
                    Arg::Value(self.cast(&x, t), roots, calls)
                }
                m => Arg::Ptr(self.pointer(e)?, *m),
            });
        }
        let me = s.uses != Uses::Nothing;
        let own = format!("{}.", self.me);
        let mutable = |m: &Mode| matches!(m, Mode::Ref(true) | Mode::Slice(true));
        let changed: Vec<String> = a.iter().filter_map(|x| if let Arg::Ptr(p, m) = x { mutable(m).then(|| p.root.clone()) } else { None }).filter(|r| !r.is_empty()).collect();
        let (mut before, mut after, mut args) = (String::new(), String::new(), vec![]);
        // Copies of parts of the model that the function changes besides the model itself.
        let mut copies: HashMap<String, String> = HashMap::new();
        if me {
            for x in &a {
                let Arg::Ptr(p, m) = x else { continue };
                if !mutable(m) || !p.root.starts_with(&own) || copies.contains_key(&p.place) {
                    continue;
                }
                if s.parts.iter().any(|q| p.root == format!("{own}{q}")) {
                    return err(format!("'{}' changes something that it also gets as an argument.", s.name));
                }
                let t = self.temp();
                before += &format!("let mut {t} = {};\n", p.place);
                after += &format!("{} = {t};\n", p.place);
                copies.insert(p.place.clone(), t);
            }
        }
        // Two places in one array.
        let mut twice: Vec<(usize, String)> = vec![];
        for (k, x) in a.iter().enumerate() {
            let Arg::Ptr(p, m) = x else { continue };
            if !mutable(m) || p.single {
                continue;
            }
            let Some(j) = a[..k].iter().position(|y| matches!(y, Arg::Ptr(q, m) if mutable(m) && !q.single && q.place == p.place)) else { continue };
            let Arg::Ptr(q, mq) = &a[j] else { continue };
            let base = copies.get(&p.place).unwrap_or(&p.place).clone();
            let (t, r) = (self.temp(), self.temp());
            if let (Mode::Ref(_), Mode::Ref(_)) = (m, mq) {
                let at = |p: &Ptr| format!("{base}[{}]", p.off.as_ref().map_or("0".into(), |o| self.conv(o, &Ty::Size)));
                before += &format!("let (mut {t}, mut {r}) = ({}, {});\n", at(q), at(p));
                after = format!("({}, {}) = ({t}, {r});\n", at(q), at(p)) + &after;
                twice.push((j, format!("&mut {t}")));
                twice.push((k, format!("&mut {r}")));
            } else {
                let (None, Some(o), true) = (&q.off, &p.off, twice.is_empty()) else { return err("two overlapping arguments are not understood.") };
                before += &format!("let ({t}, {r}) = {base}.split_at_mut({});\n", self.conv(o, &Ty::Size));
                let one = |n: &str, m: &Mode| if let Mode::Ref(_) = m { format!("&mut {n}[0]") } else { n.to_string() };
                twice.push((j, one(&t, mq)));
                twice.push((k, one(&r, m)));
            }
        }
        for (k, x) in a.iter().enumerate() {
            if let Some((_, s)) = twice.iter().find(|t| t.0 == k) {
                args.push(s.clone());
                continue;
            }
            match x {
                Arg::Value(x, roots, calls) => {
                    if me && *calls || roots.iter().any(|r| changed.contains(r)) {
                        let t = self.temp();
                        before = format!("let {t} = {};\n", x.typed().s) + &before;
                        args.push(t);
                    } else {
                        args.push(x.s.clone());
                    }
                }
                Arg::Ptr(p, m) => {
                    let mut p = p.clone();
                    let mut held = p.slice;
                    if let Some(t) = copies.get(&p.place) {
                        p.place = t.clone();
                    } else if !mutable(m) && changed.contains(&p.root) {
                        let t = self.temp();
                        before = format!("let {t} = {}{};\n", p.place, if p.slice { ".to_vec()" } else { "" }) + &before;
                        p.place = t;
                        held = false;
                    } else if s.uses == Uses::Writes && p.root.starts_with(&own) {
                        p.place = format!("{{ {} }}", p.place);
                    }
                    args.push(self.give(&p, *m, held));
                }
            }
        }
        let list = args.join(", ");
        let call = if me { format!("{own}{}({list})", s.name) } else { format!("{}({list})", s.name) };
        if before.is_empty() {
            return Ok(Ex::new(call, s.ret.clone(), ATOM));
        }
        if s.ret == Ty::Void {
            return Ok(Ex::new(format!("{{\n{before}{call};\n{after}}}"), Ty::Void, 0));
        }
        if after.is_empty() {
            return Ok(Ex::new(format!("{{\n{before}{call}\n}}"), s.ret.clone(), 0));
        }
        let r = self.temp();
        Ok(Ex::new(format!("{{\n{before}let {r} = {call};\n{after}{r}\n}}"), s.ret.clone(), 0))
    }
    /// The variable or part of the model that an expression works with.
    fn trace(&self, e: &Expr) -> Option<String> {
        if let Some((g, f)) = part(e) {
            if self.local(&g).is_none() {
                return Some(format!("{}.{}.{}", self.me, self.g.globals.get(&g)?.0, self.g.word(&f)));
            }
        }
        let l = self.local(root(e)?)?;
        Some(l.ptr.as_ref().map_or_else(|| l.name.clone(), |p| p.root.clone()))
    }
    /// A pointer as an argument.
    fn give(&self, p: &Ptr, m: Mode, held: bool) -> String {
        let q = if matches!(m, Mode::Ref(true) | Mode::Slice(true)) { "&mut " } else { "&" };
        if p.root.is_empty() {
            return format!("{q}[]");
        }
        let off = p.off.as_ref().map(|o| self.conv(o, &Ty::Size));
        match m {
            Mode::Slice(_) if p.single => if q == "&" { format!("&[{}]", p.place) } else { format!("std::slice::from_mut(&mut {})", p.place) },
            Mode::Slice(_) => match off {
                Some(o) => format!("{q}{}[{o}..]", p.place),
                None if held => p.place.clone(),
                None => format!("{q}{}", p.place),
            },
            _ if p.single => match p.place.strip_prefix('*') {
                Some(n) => n.to_string(),
                None if matches!(p.elem, Ty::Struct(_)) && !p.place.contains('.') && self.scope.iter().flat_map(|s| s.values()).any(|l| l.name == p.place && l.ptr.is_some()) => p.place.clone(),
                None => format!("{q}{}", p.place),
            },
            _ => format!("{q}{}[{}]", p.place, off.unwrap_or("0".into())),
        }
    }
    /// The solver works on all states as one row of numbers.
    fn solver(&mut self, f: &Func) -> R<String> {
        let g = self.g;
        let n = format!("X_{}T", g.prefix);
        let count: usize = g.fields(&n)?.fields.iter().map(|f| size(&f.1)).sum();
        let minor = g.sigs.contains_key(&format!("{}minor_outputs", g.prefix));
        let eval = |t: String| format!("self.run.t = {t};\n{}self.derivatives(&mut d);\n", if minor { "self.minor_outputs();\n" } else { "" });
        let mut text = String::new();
        // The steps are read off the C: x[i] = x0[i] + h * (...), then the time and the slopes.
        let mut at = Fun::new(g, "self");
        for (n, r) in [("t", "t"), ("h", "h"), ("q", "q")] {
            at.add(n, Local { name: r.into(), ty: Ty::Double, ptr: None, least: None });
        }
        for k in ["x", "x0", "k1", "k2", "k3", "k4", "k5", "k6", "k7"] {
            at.add(k, Local { name: k.into(), ty: Ty::Array(Box::new(Ty::Double), count), ptr: None, least: None });
        }
        at.add("i", Local { name: "i".into(), ty: Ty::Size, ptr: None, least: Some(0) });
        if f.body.iter().any(|s| matches!(&s.kind, Kind::Let(v) if v.name == "row")) {
            text += &format!("let start = self.x.row();\nlet k1 = slope.row();\nlet mut table = [start; 4];\nlet mut d = *slope;\nfor j in 1..=4 {{\nlet n = 2 * j;\nlet q = h / n as f64;\nlet mut a = start;\nlet mut b: [f64; {count}] = std::array::from_fn(|i| start[i] + q * k1[i]);\nfor s in 1..n {{\nself.x = States::from_row(&b);\n{}let f = d.row();\nfor i in 0..{count} {{\n(a[i], b[i]) = (b[i], a[i] + 2.0 * q * f[i]);\n}}\n}}\ntable[j - 1] = b;\nfor s in (0..j - 1).rev() {{\nlet r = n as f64 / (2.0 * (s + 1) as f64);\nfor i in 0..{count} {{\nlet p = table[s + 1][i];\ntable[s][i] = p + (p - table[s][i]) / (r * r - 1.0);\n}}\n}}\n}}\nlet x = table[0];\n", eval("t + s as f64 * q".into()));
        } else {
            let mut stage = 1;
            let mut lines: Vec<&Stmt> = vec![];
            fn flat<'a>(v: &'a [Stmt], o: &mut Vec<&'a Stmt>) {
                for s in v {
                    match &s.kind {
                        Kind::For(_, _, _, b) | Kind::Block(b) => flat(b, o),
                        _ => o.push(s),
                    }
                }
            }
            flat(&f.body, &mut lines);
            let sums: Vec<&Expr> = lines.iter().filter_map(|s| if let Kind::Do(Expr::Set("", a, b)) = &s.kind { (root(a) == Some("x")).then_some(&**b) } else { None }).collect();
            let times: Vec<&Expr> = lines.iter().filter_map(|s| if let Kind::Do(Expr::Set("", a, b)) = &s.kind { matches!(&**a, Expr::Field(_, f) if f == "t").then_some(&**b) } else { None }).collect();
            if sums.len() != times.len() + 1 {
                return err("the solver is not understood.");
            }
            text += &format!("let {} = self.x.row();\nlet k1 = slope.row();\n", if times.is_empty() { "x" } else { "x0" });
            if !times.is_empty() {
                text += "let mut d = *slope;\n";
            }
            for (k, s) in sums.iter().enumerate() {
                let e = at.expr(s)?.s.replace("[0]", "[i]");
                if k < times.len() {
                    stage += 1;
                    text += &format!("self.x = States::from_row(&std::array::from_fn(|i| {e}));\n{}let k{stage} = d.row();\n", eval(at.expr(times[k])?.s));
                } else {
                    text += &format!("let x: [f64; {count}] = std::array::from_fn(|i| {e});\n");
                }
            }
        }
        text += "self.x = States::from_row(&x);\nif x.iter().any(|v| !v.is_finite()) {\nself.rt_fail(\"A state is no longer finite. Try a smaller fixed step.\");\n}\n";
        Ok(format!("{}fn integrate(&mut self, slope: &States, next: f64) {{\nlet t = self.run.t;\nlet h = next - t;\n{text}}}\n", doc(&f.note)))
    }
}
/// Numbers in a type.
fn size(t: &Ty) -> usize {
    match t {
        Ty::Array(t, n) => n * size(t),
        _ => 1,
    }
}
/// The part of a place that is borrowed as a whole.
fn trunk(s: &str) -> String {
    let s = s.trim_start_matches('*');
    let s = s.split('[').next().unwrap();
    let mut p = s.splitn(4, '.');
    let first = p.next().unwrap_or_default();
    if matches!(first, "self" | "model") { p.take(2).fold(first.to_string(), |a, b| a + "." + b) } else { first.to_string() }
}
fn level(o: &str) -> u8 {
    match o {
        "*" | "/" | "%" => 10,
        "+" | "-" => 9,
        "<<" | ">>" => 8,
        "&" => 7,
        "^" => 6,
        "|" => 5,
        "&&" => 3,
        "||" => 2,
        _ => 4,
    }
}
/// The left side of an operator: `a as T < b` would begin a list of types.
fn guard(a: &Ex, o: &str, p: u8) -> String {
    if o.starts_with('<') && a.prec == CAST { format!("({})", a.s) } else { a.at(p) }
}
/// Does a `break` of the switch around stand deeper inside?
fn leaves(v: &[Stmt]) -> bool {
    v.iter().any(|s| match &s.kind {
        Kind::Break => true,
        Kind::If(_, a, b) => leaves(a) || leaves(b),
        Kind::Block(b) => leaves(b),
        _ => false,
    })
}
fn continues(v: &[Stmt]) -> bool {
    v.iter().any(|s| match &s.kind {
        Kind::Continue => true,
        Kind::If(_, a, b) => continues(a) || continues(b),
        Kind::Block(b) => continues(b),
        Kind::Switch(_, c) => c.iter().any(|c| continues(&c.1)),
        _ => false,
    })
}
/// Indent by the braces, and break long lines.
pub(super) fn layout(src: &str) -> String {
    let (mut o, mut d) = (String::new(), 0i32);
    for l in src.lines() {
        let l = l.trim();
        let mut change = 0;
        let mut least = 0;
        if !l.starts_with("//") {
            let mut text = false;
            let mut skip = false;
            for c in l.chars() {
                if skip {
                    skip = false;
                    continue;
                }
                match c {
                    '\\' if text => skip = true,
                    '"' => text = !text,
                    '{' | '(' | '[' if !text => change += 1,
                    '}' | ')' | ']' if !text => {
                        change -= 1;
                        least = least.min(change);
                    }
                    _ => {}
                }
            }
        }
        let at = (d + least).max(0) as usize * 4;
        if l.is_empty() {
            if !o.ends_with("\n\n") && !o.ends_with("{\n") {
                o.push('\n');
            }
        } else if l.len() + at > 100 && !l.starts_with("//") {
            wrap(&mut o, l, at);
        } else {
            o += &format!("{:at$}{l}\n", "");
        }
        d += change;
    }
    while o.ends_with("\n\n") {
        o.pop();
    }
    o.replace("\n\n}", "\n}")
}
fn wrap(o: &mut String, l: &str, at: usize) {
    // After an operator's left side or behind a comma, outside of texts.
    let (mut line, mut text, mut width) = (String::new(), false, at);
    let words: Vec<&str> = l.split(' ').collect();
    let mut first = true;
    let mut lines = vec![];
    for w in words {
        let wide = width + w.len() + 1;
        let op = matches!(w, "+" | "-" | "*" | "/" | "&&" | "||" | "=" | "==");
        let after = line.ends_with(',') || line.ends_with('=') && !line.ends_with("==") || op && w != "=" && w != "==";
        if !first && !text && after && (wide > 96 || op && wide > 88) {
            lines.push(std::mem::take(&mut line));
        } else if !first {
            line.push(' ');
        }
        first = false;
        line += w;
        width = if lines.is_empty() { at } else { at + 4 } + line.len();
        if w.matches('"').count() % 2 == 1 {
            text = !text;
        }
    }
    lines.push(line);
    for (k, l) in lines.iter().enumerate() {
        let at = if k == 0 { at } else { at + 4 };
        *o += &format!("{:at$}{l}\n", "");
    }
}

const ALLOW: &str = "#![forbid(unsafe_code)]\n#![allow(non_snake_case, unused_assignments, unused_variables, dead_code)]\n#![allow(clippy::all)]\n";
/// A name for the package: small letters, and none that cargo refuses.
pub(super) fn crate_name(m: &str) -> String {
    let n = m.to_lowercase();
    if WORDS.contains(&format!(" {n} ")) || matches!(n.as_str(), "test" | "core" | "std" | "alloc" | "proc_macro" | "build" | "deps" | "examples" | "incremental") { n + "_model" } else { n }
}
fn cargo(n: &str, what: &str) -> String {
    format!("# {what}\n[package]\nname = \"{n}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n\n[profile.release]\nopt-level = 3\n\n# It stands alone, also inside of another workspace.\n[workspace]\n")
}
/// The package of a model: a library with the model and a program that runs it.
pub(super) fn model(p: &Program, m: &str, title: &str, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<Vec<(String, String)>> {
    let g = Module::new(&format!("{}\n{}\n{}", p.header, p.data, p.code), m, "Model")?;
    let head = |k: &str| g.u.defines.iter().find(|d| d.0 == format!("{}_{k}", m.to_uppercase())).map(|d| d.1.clone());
    let (free, own) = g.functions(&|f| matches!(f.strip_prefix(&g.prefix), Some("initialize" | "step" | "terminate")))?;
    let solver = p.code.lines().find_map(|l| l.trim().strip_prefix("* Solver: ")).unwrap_or_default();
    let mut o = format!("//! Generated by RustLab from the model '{title}'.\n//! Solver: {solver}\n//!\n//! Make a [`Model`], set its inputs `u`, call [`Model::step`] at each step, and read its\n//! outputs `y`.\n{ALLOW}\n");
    o += &g.structs()?;
    o += &g.tables()?;
    if let Some(x) = g.types.iter().find(|t| t.1 == "States") {
        // All states as one row of numbers, for the solver.
        let f = &g.fields(x.0)?.fields;
        let n: usize = f.iter().map(|f| size(&f.1)).sum();
        let (mut to, mut from, mut at) = (String::new(), String::new(), 0);
        for (f, t, _) in f {
            let f = g.word(f);
            match t {
                Ty::Array(_, k) => {
                    to += &format!("r[{at}..{}].copy_from_slice(&self.{f});\n", at + k);
                    from += &format!("s.{f}.copy_from_slice(&r[{at}..{}]);\n", at + k);
                    at += k;
                }
                _ => {
                    to += &format!("r[{at}] = self.{f};\n");
                    from += &format!("s.{f} = r[{at}];\n");
                    at += 1;
                }
            }
        }
        o += &format!("impl States {{\n/// All states in a row.\nfn row(&self) -> [f64; {n}] {{\nlet mut r = [0.0; {n}];\n{to}r\n}}\nfn from_row(r: &[f64; {n}]) -> Self {{\nlet mut s = Self::default();\n{from}s\n}}\n}}\n\n");
    }
    o += "/// The model with everything it needs from step to step\n#[derive(Clone, Debug)]\npub struct Model {\n";
    let mut first = String::new();
    for v in &g.u.globals {
        if let Some((f, t @ Ty::Struct(_))) = g.globals.get(&v.name) {
            o += &format!("pub {f}: {},\n", g.ty(t));
            first += &format!("{f}: {},\n", g.zero(t));
        }
    }
    o += "}\n\nimpl Model {\n";
    for (k, what) in [("STEP", "Seconds between steps"), ("START", "Start time of the simulation"), ("STOP", "Stop time of the simulation")] {
        if let Some(v) = head(k) {
            let e = read(&format!("static const real_T v = {v};"))?;
            let e = e.globals[0].init.as_ref().unwrap();
            o += &format!("/// {what}\npub const {k}: f64 = {};\n", Fun::new(&g, "self").value(e, &Ty::Double)?);
        }
    }
    o += &format!("\n/// A model that is ready for its first step.\npub fn new() -> Self {{\nlet mut model = Self {{\n{first}}};\nmodel.initialize();\nmodel\n}}\n{own}}}\n\nimpl Default for Model {{\nfn default() -> Self {{\nSelf::new()\n}}\n}}\n\n{free}");
    o += &g.library();
    let n = crate_name(m);
    Ok(vec![("Cargo.toml".into(), cargo(&n, &format!("Generated by RustLab from the model '{title}'."))), ("src/lib.rs".into(), layout(&o)), ("src/main.rs".into(), layout(&main(&g, p, &n, input)?))])
}
fn main(g: &Module, p: &Program, n: &str, input: Option<&(Vec<f64>, Vec<f64>, usize)>) -> R<String> {
    let mut o = format!("//! Runs the model and prints a table with its outputs: time, then one column for each signal.\n//! An argument gives another stop time. On a device, call `step` from a timer instead.\n#![allow(clippy::all)]\nuse {n}::Model;\nuse std::io::Write;\n\n");
    let mut w = Fun::new(g, "model");
    // An expression of the C program, seen from outside.
    let mut outside = |e: &str| -> R<String> {
        let u = read(&format!("static const real_T v = {e};"))?;
        w.value(u.globals[0].init.as_ref().unwrap(), &Ty::Double)
    };
    let mut feed = String::new();
    if let (Some((t, y, w)), false) = (input, p.inputs.is_empty()) {
        if y.len() > 2_000_000 {
            return err("The external input is too long to become part of the program.");
        }
        let rust = |v: &f64| if v.is_nan() { "f64::NAN".into() } else if v.is_infinite() { if *v > 0.0 { "f64::INFINITY".to_string() } else { "f64::NEG_INFINITY".into() } } else { format!("{v:?}") };
        let list = |v: &[f64]| v.iter().map(rust).collect::<Vec<_>>().join(", ");
        let k = t.len();
        o += &format!("/// The external input: times, and the values for each time\nstatic INPUT_TIME: [f64; {k}] = [{}];\nstatic INPUT_DATA: [f64; {}] = [{}];\n\n", list(t), y.len(), list(y));
        if k > 1 {
            o += &format!("/// A column of the input at the time `t`.\nfn input(t: f64, column: usize) -> f64 {{\nlet mut k = 1;\nwhile k < {} && INPUT_TIME[k] <= t {{\nk += 1;\n}}\nlet y = &INPUT_DATA[(k - 1) * {w} + column..];\nlet (a, b) = (INPUT_TIME[k - 1], INPUT_TIME[k]);\nif a == b {{\nreturn y[{w}];\n}}\ny[0] + (y[{w}] - y[0]) * (t - a) / (b - a)\n}}\n\n", k - 1);
        }
        let mut c = 0;
        for (at, len) in &p.inputs {
            for i in 0..*len {
                if c < *w {
                    // The place of an input is never converted.
                    let place = outside(&Named { name: at.clone(), n: *len }.at(&i.to_string()))?;
                    feed += &if k > 1 { format!("{place} = input(t, {c});\n") } else { format!("{place} = INPUT_DATA[{c}];\n") };
                }
                c += 1;
            }
        }
    }
    o += "/// A number with as many digits as `%.<digits>g` of C shows.\nfn text(v: f64, digits: usize) -> String {\nif !v.is_finite() {\nreturn if v.is_nan() { \"nan\" } else if v > 0.0 { \"inf\" } else { \"-inf\" }.into();\n}\nlet s = format!(\"{:.*e}\", digits - 1, v);\nlet (m, e) = s.split_once('e').unwrap();\nlet e: i32 = e.parse().unwrap();\nlet trim = |s: &str| if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s.to_string() };\nif e < -4 || e >= digits as i32 {\nreturn format!(\"{}e{}{:02}\", trim(m), if e < 0 { '-' } else { '+' }, e.abs());\n}\ntrim(&format!(\"{:.*}\", (digits as i32 - 1 - e) as usize, v))\n}\n\n";
    let columns = p.columns.iter().map(|c| outside(&c.1)).collect::<R<Vec<_>>>()?;
    let head: String = p.columns.iter().map(|c| format!(",{}", c.0)).collect();
    let head = head.replace('\\', "\\\\").replace('"', "\\\"").replace('{', "{{").replace('}', "}}");
    let stop = if p.tf.is_finite() { "Model::STOP" } else { "f64::INFINITY" };
    let rows: String = columns.iter().map(|c| format!("write!(out, \",{{}}\", text({c}, 17)).ok();\n")).collect();
    let bytes: usize = g.u.structs.iter().flat_map(|s| s.fields.iter().map(|f| size(&f.1) * 8)).sum();
    let run = if bytes > 200_000 { "run" } else { "main" };
    o += &format!("fn {run}() {{\nlet stop = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or({stop});\nlet mut out = std::io::BufWriter::new(std::io::stdout().lock());\nlet mut model = Model::new();\nwriteln!(out, \"time{head}\").ok();\nloop {{\nlet t = model.run.t;\nif t > stop + 1e-9 * Model::STEP {{\nbreak;\n}}\n{feed}model.step();\nwrite!(out, \"{{}}\", text(t, 17)).ok();\n{rows}writeln!(out).ok();\nif let Some(error) = model.run.error {{\nout.flush().ok();\neprintln!(\"{{error}} (time {{}})\", text(t, 6));\nstd::process::exit(1);\n}}\nif model.run.stop {{\nbreak;\n}}\n}}\nmodel.terminate();\n}}\n");
    if run == "run" {
        o += &format!("\nfn main() {{\n// The model is too large for the usual stack.\nstd::thread::Builder::new().stack_size({}).spawn(run).unwrap().join().unwrap();\n}}\n", 16 * bytes + 8_000_000);
    }
    Ok(o)
}
/// The package of a plain function.
pub(super) fn function(src: &str, n: &str, title: &str) -> R<Vec<(String, String)>> {
    let g = Module::new(src, n, "State")?;
    let (free, own) = g.functions(&|f| f == n || f.strip_prefix(&g.prefix) == Some("initialize"))?;
    let mut o = format!("//! Generated by RustLab from the function '{title}'. Arrays are stored by columns.\n{ALLOW}\n");
    if !own.is_empty() {
        o += &g.structs()?;
        o += "/// What the function keeps from call to call\n#[derive(Clone, Debug, Default)]\npub struct State {\n";
        for v in &g.u.globals {
            match g.globals.get(&v.name) {
                Some((f, Ty::Text)) => o += &format!("/// What went wrong, or `None`\npub {f}: Option<&'static str>,\n"),
                Some((f, t)) => o += &format!("{f}: {},\n", g.ty(t)),
                None => {}
            }
        }
        o += &format!("}}\n\nimpl State {{\npub fn new() -> Self {{\nSelf::default()\n}}\n{own}}}\n\n");
    }
    o += &g.tables()?;
    o += &free;
    o += &g.library();
    Ok(vec![("Cargo.toml".into(), cargo(&crate_name(n), &format!("Generated by RustLab from the function '{title}'."))), ("src/lib.rs".into(), layout(&o))])
}
