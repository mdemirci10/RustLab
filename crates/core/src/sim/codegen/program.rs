//! Puts the C program of a model together: where signals and states live, and the
//! functions that make up a step. The code of single blocks comes from `ops` and `blocks`.
//!
//! The generator works on the model as the engine has prepared it, so types, order and
//! sample times are the same, and a step does the same things in the same order:
//! outputs, slopes, update of the memory, then the solver.
use super::matlab;
use super::runtime::ctype;
use crate::interp::Interp;
use crate::sim::engine::*;
use crate::sim::kernel::{Edge, Ty};
use crate::value::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// Numbers with a name in the generated code.
#[derive(Clone)]
pub struct Named {
    pub name: String,
    pub n: usize,
}
impl Named {
    /// Element `k`; a scalar stands for all.
    pub fn at(&self, k: &str) -> String {
        if self.n == 1 { self.name.clone() } else { format!("{}[{k}]", self.name) }
    }
}
/// What one node contributes.
#[derive(Default)]
pub struct Code {
    /// Puts the states back to their initial values.
    pub reset: String,
    pub major: String,
    /// Between major steps, where that differs.
    pub minor: Option<String>,
    pub update: String,
    /// The update happens at every step, not only at the block's own samples.
    pub free: bool,
    pub deriv: String,
    /// The code itself looks at the sample time.
    pub always: bool,
}
/// One element of a bus, or a whole signal that is none.
pub struct Leaf {
    pub path: String,
    pub off: usize,
    pub n: usize,
    pub class: Class,
}
pub struct Gen<'a> {
    pub it: &'a mut Interp,
    pub s: &'a Sim,
    /// Prefix of all names.
    pub m: String,
    used: HashSet<String>,
    /// Where each node's output is kept.
    pub at: Vec<String>,
    pub name: Vec<String>,
    /// Declarations of parameters, their values, and what they are.
    pub p: Vec<(String, String, String)>,
    /// The same as numbers: name, class, values.
    pub tuned: Vec<(String, Class, Vec<f64>)>,
    params: HashMap<(usize, String), Named>,
    pub b: Vec<String>,
    pub u: Vec<String>,
    pub y: Vec<String>,
    pub x: Vec<String>,
    pub dw: Vec<String>,
    pub l: Vec<String>,
    /// Static functions, in order.
    pub fns: Vec<String>,
    /// Memory that is set once, whatever starts anew later.
    pub start: Vec<String>,
    lasts: HashSet<usize>,
    /// S-functions, what the program must know of them, and what is done at its end.
    pub sfuns: Vec<super::sfun::Source>,
    pub outer: Vec<String>,
    pub end: Vec<String>,
    /// Steps between samples of each rate, and the counter to start with.
    pub rates: Vec<(u64, u64)>,
    pub t0: f64,
    pub tf: f64,
    pub h: f64,
    /// Functions already translated: what for, and their names.
    pub done: HashMap<String, matlab::Made>,
    /// Persistent variables: where they are, the flag that they have a value, and their type.
    pub held: HashMap<String, ((String, String), Ty)>,
    /// Their addresses serve as names, so they must stay.
    pub alive: Vec<Rc<crate::ast::FuncDef>>,
    /// Columns of the table the main program writes: name, expression.
    pub columns: Vec<(String, String)>,
}
/// A number as C writes it.
pub fn num(v: f64) -> String {
    if v.is_nan() {
        "(real_T)NAN".into()
    } else if v.is_infinite() {
        if v > 0.0 { "(real_T)INFINITY".into() } else { "(-(real_T)INFINITY)".into() }
    } else if v.is_sign_negative() && v != 0.0 {
        format!("({v:?})")
    } else {
        format!("{:?}", v.abs())
    }
}
/// A constant of a class.
pub fn constant(v: f64, c: Class) -> String {
    match c {
        Class::Logical => ((v != 0.0) as u8).to_string(),
        Class::Single if v.is_finite() => format!("{:?}F", v as f32),
        Class::Single => num(v).replace("real_T", "real32_T"),
        Class::Int64 if v <= i64::MIN as f64 => "INT64_MIN".into(),
        Class::Int64 => format!("INT64_C({})", v as i64),
        Class::UInt64 => format!("UINT64_C({})", v as u64),
        Class::Int32 if v <= i32::MIN as f64 => "INT32_MIN".into(),
        Class::UInt32 => format!("{}U", v as u64),
        c if c.is_int() => format!("{}", v as i64),
        _ => num(v),
    }
}
pub fn looped(n: usize, var: &str, body: &str) -> String {
    if n == 1 { body.to_string() } else { format!("for (int_T {var} = 0; {var} < {n}; {var}++) {{\n{body}}}\n") }
}
const KEYWORDS: &str = " auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while bool true false NULL NAN INFINITY EOF errno stdin stdout stderr unix linux signgam and or not xor class new delete this private public template operator try catch throw using namespace friend virtual ";
/// Text as part of a C name.
pub fn ident(s: &str) -> String {
    let mut o: String = s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    while o.contains("__") {
        o = o.replace("__", "_");
    }
    let o = o.trim_matches('_').to_string();
    let o = if o.is_empty() || o.starts_with(|c: char| c.is_ascii_digit()) { format!("x{o}") } else { o };
    if KEYWORDS.contains(&format!(" {o} ")) { format!("{o}_") } else { o }
}
/// Names for the elements of a bus.
pub fn members(b: &[(String, Ty)]) -> Vec<String> {
    let mut o: Vec<String> = vec![];
    for (i, (n, _)) in b.iter().enumerate() {
        let m = if n.is_empty() { format!("out{}", i + 1) } else { ident(n) };
        o.push(if o.contains(&m) { format!("{m}_{}", i + 1) } else { m });
    }
    o
}
pub fn leaves(ty: &Ty) -> Vec<Leaf> {
    let Some(b) = &ty.bus else { return vec![Leaf { path: String::new(), off: 0, n: ty.len(), class: ty.class }] };
    let (mut o, mut off) = (vec![], 0);
    for ((_, t), m) in b.iter().zip(members(b)) {
        for l in leaves(t) {
            o.push(Leaf { path: format!(".{m}{}", l.path), off: off + l.off, ..l });
        }
        off += t.len();
    }
    o
}
pub fn declare(ty: &Ty, name: &str) -> String {
    match &ty.bus {
        Some(b) => format!("struct {{\n{}\n}} {name};", b.iter().zip(members(b)).map(|((_, t), m)| declare(t, &m)).collect::<Vec<_>>().join("\n")),
        None if ty.len() == 1 => format!("{} {name};", ctype(ty.class)),
        None => format!("{} {name}[{}];", ctype(ty.class), ty.len()),
    }
}
pub fn capital(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}
/// Text that is safe inside a C comment or string.
pub fn quiet(s: &str) -> String {
    s.chars().map(|c| if c.is_control() || c == '"' || c == '\\' { ' ' } else { c }).collect::<String>().replace("*/", "* /").replace("/*", "/ *").replace("??", "? ?")
}
/// Indent by the braces.
pub fn pretty(src: &str) -> String {
    let (mut o, mut d) = (String::new(), 0usize);
    for l in src.lines() {
        let l = l.trim();
        // Neither comments nor linkage are blocks.
        let note = l.starts_with("* ") && !l.contains(" = ") || l.starts_with("*/") || l == "*";
        if note || l == "extern \"C\" {" {
            o += if note { " " } else { "" };
            o += l;
            o.push('\n');
            continue;
        }
        let shut = l.chars().take_while(|c| *c == '}' || *c == ')').filter(|c| *c == '}').count();
        d = d.saturating_sub(shut);
        if !l.is_empty() {
            let extra = (l.starts_with("case ") || l.starts_with("default:")) as usize;
            o += &"  ".repeat(d.saturating_sub(extra));
            o += l;
        }
        o.push('\n');
        // Braces in text do not count.
        let (mut text, mut open, mut close) = (false, 0, 0);
        let c: Vec<char> = l.chars().collect();
        for (i, x) in c.iter().enumerate() {
            match x {
                '"' if i == 0 || c[i - 1] != '\\' => text = !text,
                '{' if !text => open += 1,
                '}' if !text => close += 1,
                _ => {}
            }
        }
        d = (d + open).saturating_sub(close - shut.min(close));
    }
    o
}
/// How a rounding function is written.
fn rounding(f: fn(f64) -> f64) -> &'static str {
    match (f(0.5), f(1.5), f(-0.5), f(0.7)) {
        (a, _, c, d) if a == 0.0 && c == -1.0 && d == 0.0 => "floor",
        (a, _, c, d) if a == 1.0 && c == 0.0 && d == 1.0 && f(0.2) == 1.0 => "ceil",
        (a, _, c, d) if a == 0.0 && c == 0.0 && d == 0.0 => "trunc",
        (a, b, ..) if a == 0.0 && b == 2.0 => "rt_even",
        (a, _, c, _) if a == 1.0 && c == -1.0 => "round",
        _ => "nearest",
    }
}
struct Piece {
    gate: Option<usize>,
    hit: String,
    on: String,
    off: String,
}

impl<'a> Gen<'a> {
    pub fn new(it: &'a mut Interp, s: &'a Sim, m: &str) -> Gen<'a> {
        Gen {
            it, s, m: m.into(), used: Default::default(), at: vec![], name: vec![], p: vec![], params: Default::default(), b: vec![], u: vec![], y: vec![], x: vec![], dw: vec![], l: vec![], fns: vec![], start: vec![],
            lasts: Default::default(), tuned: vec![], sfuns: vec![], outer: vec![], end: vec![], rates: vec![], t0: 0.0, tf: 0.0, h: 0.0, done: Default::default(), held: Default::default(), alive: vec![], columns: vec![],
        }
    }
}
impl Gen<'_> {
    pub fn fail<T>(&self, i: usize, m: &str) -> R<T> {
        err_id("RTW:codegen:Unsupported", format!("Error in '{}': {m}", self.s.nodes[i].path))
    }
    /// A name that is not in use yet.
    pub fn unique(&mut self, s: &str) -> String {
        let base = ident(s);
        let mut n = base.clone();
        let mut k = 2;
        while !self.used.insert(n.clone()) {
            n = format!("{base}_{k}");
            k += 1;
        }
        n
    }
    pub fn len(&self, i: usize) -> usize {
        self.s.ty[i].len()
    }
    /// Width of input `j`.
    pub fn un(&self, i: usize, j: usize) -> usize {
        self.len(self.s.nodes[i].ins[j])
    }
    pub fn uty(&self, i: usize, j: usize) -> &Ty {
        &self.s.ty[self.s.nodes[i].ins[j]]
    }
    pub fn raw(&self, i: usize, k: &str) -> String {
        if self.len(i) == 1 { self.at[i].clone() } else { format!("{}[{k}]", self.at[i]) }
    }
    /// Element `k` of a node's output as a number of type double.
    pub fn read(&self, i: usize, k: &str) -> String {
        let r = self.raw(i, k);
        if self.s.ty[i].class == Class::Double { r } else { format!("(real_T){r}") }
    }
    pub fn u(&self, i: usize, j: usize, k: &str) -> String {
        self.read(self.s.nodes[i].ins[j], k)
    }
    pub fn t(&self) -> String {
        format!("{}_M.t", self.m)
    }
    /// A number as an element of a class, rounded and limited as asked for.
    pub fn convert(&self, class: Class, fit: Option<&Fit>, e: &str) -> String {
        let whole = |e: &str, round: &str| match round {
            "nearest" => format!("floor({} + 0.5)", matlab::p(e)),
            r => format!("{r}({e})"),
        };
        // Fixed-point signals hold the real value, a multiple of the slope.
        if let Some((q, f)) = fit.and_then(|q| q.fix.map(|f| (q, f))) {
            let (lo, hi) = f.range();
            let v = match (q.stored, f.bias != 0.0) {
                (true, _) => e.to_string(),
                (_, true) => format!("({} - {}) / {}", matlab::p(e), num(f.bias), num(f.slope)),
                _ => format!("{} / {}", matlab::p(e), num(f.slope)),
            };
            let v = format!("{}({}, {}, {})", if q.saturate { "rt_limit" } else { "rt_wrap" }, whole(&v, rounding(q.round)), num(lo), num(hi));
            return format!("{v} * {}{}", num(f.slope), if f.bias != 0.0 { format!(" + {}", num(f.bias)) } else { String::new() });
        }
        match class {
            Class::Single => format!("(real32_T){}", matlab::p(e)),
            Class::Logical => format!("{} != 0.0", matlab::p(e)),
            c if c.is_int() => {
                let (sat, round) = fit.map_or((false, "floor"), |f| (f.saturate, rounding(f.round)));
                let (e, n) = (whole(e, round), format!("rt_{}", c.name()));
                if sat {
                    return format!("{n}({e})");
                }
                let (lo, hi) = c.int_range().unwrap();
                format!("{n}(rt_wrap({e}, {}, {}))", num(lo), num(hi))
            }
            _ => e.to_string(),
        }
    }
    pub fn put(&mut self, i: usize, k: &str, e: &str) -> String {
        let nd = &self.s.nodes[i];
        let e = self.convert(self.s.ty[i].class, nd.fit.as_ref(), e);
        format!("{} = {e};\n", self.raw(i, k))
    }
    /// The same for a value that is 0 or 1, or already has the class of the output.
    pub fn set(&mut self, i: usize, k: &str, e: &str) -> String {
        format!("{} = {e};\n", self.raw(i, k))
    }
    /// One statement for each element of the output.
    pub fn each(&mut self, i: usize, f: impl Fn(&mut Self, &str) -> String) -> String {
        let n = self.len(i);
        let e = f(self, if n == 1 { "0" } else { "i" });
        let b = self.put(i, "i", &e);
        looped(n, "i", &b)
    }
    /// Copy a signal with all its parts, spreading scalars.
    pub fn copy(&mut self, to: &str, tt: &Ty, from: &str, ft: &Ty, fit: Option<&Fit>) -> Option<String> {
        let (a, b) = (leaves(tt), leaves(ft));
        if a.len() != b.len() || a.iter().zip(&b).any(|(a, b)| a.n != b.n && b.n != 1) {
            return None;
        }
        Some(a.iter().zip(&b).map(|(a, b)| {
            let (x, y) = (Named { name: format!("{to}{}", a.path), n: a.n }, Named { name: format!("{from}{}", b.path), n: b.n });
            let v = if a.class == b.class && (fit.is_none_or(|f| f.fix.is_none()) || tt.fix.is_some() && tt.fix == ft.fix) { y.at("i") } else {
                let r = if b.class == Class::Double { y.at("i") } else { format!("(real_T){}", y.at("i")) };
                self.convert(a.class, fit, &r)
            };
            looped(a.n, "i", &format!("{} = {v};\n", x.at("i")))
        }).collect())
    }
    /// Copy input `j` to the output.
    pub fn pass(&mut self, i: usize, j: usize) -> R<String> {
        let k = self.s.nodes[i].ins[j];
        let (to, from) = (self.at[i].clone(), self.at[k].clone());
        match self.copy(&to, &self.s.ty[i], &from, &self.s.ty[k], self.s.nodes[i].fit.as_ref()) {
            Some(c) => Ok(c),
            None => self.fail(i, "buses with different elements cannot be joined in generated code."),
        }
    }
    /// A parameter of a block.
    pub fn par(&mut self, i: usize, n: &str, v: &[f64]) -> Named {
        self.typed(i, n, v, Class::Double)
    }
    pub fn typed(&mut self, i: usize, n: &str, v: &[f64], c: Class) -> Named {
        let (n, list) = (n.trim_end_matches('#'), n.ends_with('#'));
        let v = if v.len() > 1 && v.iter().all(|x| x.to_bits() == v[0].to_bits()) && c == Class::Double && n != "Value" && !list { &v[..1] } else { v };
        let key = (i, n.to_string());
        if let Some(a) = self.params.get(&key).filter(|a| a.n == v.len()) {
            return a.clone();
        }
        let f = format!("{}_{n}", self.name[i]);
        let f = self.unique(&f);
        let list: Vec<String> = v.iter().map(|x| constant(*x, c)).collect();
        let (d, init) = if v.len() == 1 { (format!("{} {f};", ctype(c)), list[0].clone()) } else { (format!("{} {f}[{}];", ctype(c), v.len()), format!("{{ {} }}", wrapped(&list))) };
        self.tuned.push((f.clone(), c, v.to_vec()));
        self.p.push((d, init, format!("{} of '{}'", n.replace('_', " "), quiet(&self.s.nodes[i].path))));
        let a = Named { name: format!("{}_P.{f}", self.m), n: v.len() };
        self.params.insert(key, a.clone());
        a
    }
    /// A parameter that is read by position.
    pub fn array(&mut self, i: usize, n: &str, v: &[f64]) -> Named {
        // A single number is a list of one; `typed` keeps lists whose name ends like this.
        let a = self.typed(i, &format!("{n}#"), v, Class::Double);
        if v.len() == 1 { Named { n: 1, ..a } } else { a }
    }
    /// A place in the memory of a block.
    pub fn mem(&mut self, i: usize, n: &str, len: usize, t: &str) -> Named {
        let f = format!("{}_{n}", self.name[i]);
        let f = self.unique(&f);
        self.dw.push(if len == 1 { format!("{t} {f};") } else { format!("{t} {f}[{len}];") });
        Named { name: format!("{}_DW.{f}", self.m), n: len }
    }
    /// Memory for a copy of the signal `ty`, and code that sets it to `first`.
    pub fn kept(&mut self, i: usize, n: &str, ty: &Ty, first: &[f64]) -> (String, String) {
        let f = format!("{}_{n}", self.name[i]);
        let f = self.unique(&f);
        self.dw.push(declare(ty, &f));
        let name = format!("{}_DW.{f}", self.m);
        let mut o = String::new();
        for l in leaves(ty) {
            let part = if first.len() == 1 { first } else { &first[l.off..l.off + l.n] };
            let what = if l.path.is_empty() { "InitialCondition".to_string() } else { format!("InitialCondition{}", l.path.replace('.', "_")) };
            let v = self.par(i, &what, part);
            let e = self.convert(l.class, self.s.nodes[i].fit.as_ref(), &v.at("i"));
            o += &looped(l.n, "i", &format!("{} = {e};\n", Named { name: format!("{name}{}", l.path), n: l.n }.at("i")));
        }
        (name, o)
    }
    /// Continuous states of a block.
    pub fn states(&mut self, i: usize) -> Named {
        let n = self.s.nodes[i].x.len();
        let f = &self.name[i];
        let d = if n == 1 { format!("real_T {f};") } else { format!("real_T {f}[{n}];") };
        if !self.x.contains(&d) {
            self.x.push(d);
        }
        Named { name: format!("{}_X.{f}", self.m), n }
    }
    /// The same place in the slopes.
    pub fn slopes(&self, i: usize) -> Named {
        Named { name: format!("dx->{}", self.name[i]), n: self.s.nodes[i].x.len() }
    }
    pub fn rate(&self, i: usize) -> Option<usize> {
        match self.s.nodes[i].rate {
            Rate::Every(a, b) => self.s.rates.iter().position(|r| (r.0, r.1) == (a, b)),
            _ => None,
        }
    }
    /// The condition that it is the block's sample time; empty if it always is.
    pub fn hit(&self, i: usize) -> String {
        match self.rate(i) {
            Some(r) if self.rates[r].0 > 1 => format!("{}_M.hit[{r}]", self.m),
            _ => String::new(),
        }
    }
    /// The time of the block's last step; minus infinity before the first.
    pub fn last(&mut self, i: usize) -> String {
        let nd = &self.s.nodes[i];
        if nd.gate.is_none() && nd.unit.is_none() && self.hit(i).is_empty() {
            return format!("{}_M.last", self.m);
        }
        let f = format!("{}_last", self.name[i]);
        if self.lasts.insert(i) {
            self.dw.push(format!("real_T {f};"));
        }
        format!("{}_DW.{f}", self.m)
    }
    /// The sample time, or the time since the last step.
    pub fn step(&mut self, i: usize) -> String {
        let nd = &self.s.nodes[i];
        match nd.rate {
            Rate::Every(a, _) => num(a),
            _ if nd.gate.is_none() && nd.unit.is_none() => num(self.h),
            _ => {
                let l = self.last(i);
                format!("(isfinite({l}) ? {} - {l} : 0.0)", self.t())
            }
        }
    }
    pub fn edge(&mut self, e: Edge, a: &str, b: &str) -> String {
        match e {
            Edge::Rising => format!("rt_rising({a}, {b})"),
            Edge::Falling => format!("rt_falling({a}, {b})"),
            Edge::Either => format!("(rt_rising({a}, {b}) || rt_falling({a}, {b}))"),
            Edge::Level => format!("{b} != 0.0"),
        }
    }
    pub fn runs(&self, g: usize) -> String {
        format!("{}_DW.{}_run", self.m, self.name[g])
    }
    pub fn anew(&self, g: usize) -> String {
        format!("{}_DW.{}_new", self.m, self.name[g])
    }

    // ---- storage ----

    /// Give every node a name and a place for its output.
    fn places(&mut self) -> R<()> {
        let n = self.s.nodes.len();
        let mut by: HashMap<&str, String> = HashMap::new();
        for i in 0..n {
            let nd = &self.s.nodes[i];
            let part = matches!(nd.op, Op::Slice(_) | Op::StatePort(_));
            let base = match by.get(nd.path.as_str()).filter(|_| part) {
                Some(b) => if let Op::StatePort(_) = nd.op { format!("{b}_state") } else { b.clone() },
                None => {
                    // The block's own name if it is free, else with the subsystem in front.
                    let p: Vec<&str> = nd.path.split('/').filter(|s| !s.is_empty()).skip(1).collect();
                    let own = ident(p.last().unwrap_or(&"Ground"));
                    let long = ident(&p[p.len().saturating_sub(2)..].join("_"));
                    if self.used.contains(&own) && !self.used.contains(&long) { self.unique(&long) } else { self.unique(&own) }
                }
            };
            by.entry(nd.path.as_str()).or_insert(base.clone());
            self.name.push(base);
        }
        // Signals that something looks at from outside of its own subsystem.
        let mut shown = vec![false; n];
        self.s.outs.iter().chain(self.s.scopes.iter().flat_map(|s| &s.ins)).chain(self.s.stores.iter().map(|s| &s.1)).for_each(|i| shown[*i] = true);
        for i in 0..n {
            let nd = &self.s.nodes[i];
            for k in &nd.ins {
                let same = (nd.gate, nd.unit) == (self.s.nodes[*k].gate, self.s.nodes[*k].unit);
                shown[*k] |= !same || matches!(nd.op, Op::Gate { .. } | Op::Merge { .. });
            }
        }
        self.at = vec![String::new(); n];
        // Outputs that are guessed in algebraic loops need a place of their own.
        fn guesses(v: &[Item], o: &mut Vec<usize>) {
            for x in v {
                match x {
                    Item::Loop { tears, .. } => o.extend(tears),
                    Item::Repeat { items, .. } => guesses(items, o),
                    Item::Node(_) => {}
                }
            }
        }
        let mut guessed = vec![];
        guesses(&self.s.order, &mut guessed);
        // Slices and wires come after what they show, except in loops of delays.
        for i in 0..n {
            let nd = &self.s.nodes[i];
            let ty = &self.s.ty[i];
            let name = self.name[i].clone();
            let m = self.m.clone();
            let free = nd.gate.is_none() && nd.unit.is_none();
            self.at[i] = match &nd.op {
                Op::Constant(v, t) if t.bus.is_none() && (free || !shown[i]) && self.rate(i).is_none() => {
                    if nd.src.as_ref().is_none_or(|s| s.0.kind == "Ground") {
                        // An open input, or ground.
                        String::from("0.0")
                    } else {
                        let v: Vec<f64> = v.iter().map(|v| nd.fit.as_ref().map_or(*v, |f| f.apply(*v))).collect();
                        self.typed(i, "Value", &v, t.class).name
                    }
                }
                Op::External { .. } => {
                    self.u.push(declare(ty, &name));
                    format!("{m}_U.{name}")
                }
                Op::Out { .. } if self.s.outs.contains(&i) => {
                    self.y.push(declare(ty, &name));
                    format!("{m}_Y.{name}")
                }
                Op::Slice(_) | Op::Sink | Op::Write(_) | Op::Gate { .. } => String::new(),
                Op::Wire if self.wire(i, shown[i], free) && !guessed.contains(&i) => String::new(),
                Op::Store(..) => {
                    let f = self.unique(&format!("{name}_store"));
                    self.dw.push(declare(ty, &f));
                    format!("{m}_DW.{f}")
                }
                _ => {
                    self.b.push(declare(ty, &name));
                    format!("{m}_B.{name}")
                }
            };
        }
        // Then those that only show another one.
        for _ in 0..n {
            let mut left = false;
            for i in 0..n {
                let nd = &self.s.nodes[i];
                if !self.at[i].is_empty() || !matches!(nd.op, Op::Slice(_) | Op::Wire) {
                    continue;
                }
                let k = nd.ins[0];
                if self.at[k].is_empty() {
                    left = true;
                    continue;
                }
                self.at[i] = match (&nd.op, &self.s.ty[k].bus) {
                    (Op::Slice(p), Some(b)) => format!("{}.{}", self.at[k], members(b)[*p]),
                    _ => self.at[k].clone(),
                };
            }
            if !left {
                break;
            }
        }
        Ok(())
    }
    /// Whether a wire can be left out.
    fn wire(&self, i: usize, shown: bool, free: bool) -> bool {
        let nd = &self.s.nodes[i];
        let k = nd.ins[0];
        self.s.ty[i] == self.s.ty[k] && (free || !shown) && !matches!(self.s.nodes[k].op, Op::Store(..) | Op::Gate { .. } | Op::Sink) && k != i
    }

    // ---- functions ----

    fn join(&self, v: Vec<Piece>) -> String {
        let mut o = String::new();
        let mut k = 0;
        while k < v.len() {
            let g = v[k].gate;
            let e = v[k..].iter().position(|p| p.gate != g).map_or(v.len(), |n| k + n);
            let (mut on, mut off) = (String::new(), String::new());
            let mut j = k;
            while j < e {
                let h = &v[j].hit;
                let q = v[j..e].iter().position(|p| p.hit != *h).map_or(e, |n| j + n);
                let c: String = v[j..q].iter().map(|p| p.on.as_str()).collect();
                on += &if h.is_empty() || c.is_empty() { c } else { format!("if ({h}) {{\n{c}}}\n") };
                j = q;
            }
            off.extend(v[k..e].iter().map(|p| p.off.as_str()));
            o += &match g {
                Some(g) if !on.is_empty() && !off.is_empty() => format!("if ({} > 0) {{\n{on}}} else {{\n{off}}}\n", self.runs(g)),
                Some(g) if !on.is_empty() => format!("if ({} > 0) {{\n{on}}}\n", self.runs(g)),
                Some(g) if !off.is_empty() => format!("if ({} == 0) {{\n{off}}}\n", self.runs(g)),
                Some(_) => String::new(),
                None => on,
            };
            k = e;
        }
        o
    }
    fn note(&self, i: usize, c: &str) -> String {
        if c.is_empty() { String::new() } else { format!("/* {} */\n{c}", quiet(&self.s.nodes[i].path)) }
    }
    /// What happens at a major step, in order.
    fn outputs(&mut self, items: &[Item], codes: &[Code]) -> R<String> {
        let mut v = vec![];
        let mut o = String::new();
        for x in items {
            match x {
                Item::Node(i) => self.pieces(*i, codes, &mut v),
                Item::Loop { order, tears } => {
                    o += &self.join(std::mem::take(&mut v));
                    o += &self.circle(order, tears, codes)?;
                }
                Item::Repeat { unit, items, nodes } => {
                    o += &self.join(std::mem::take(&mut v));
                    o += &self.unit(*unit, items, nodes, codes)?;
                }
            }
        }
        Ok(o + &self.join(v))
    }
    /// The code of one block at a major step.
    fn pieces(&mut self, i: usize, codes: &[Code], v: &mut Vec<Piece>) {
        let c = &codes[i];
        let nd = &self.s.nodes[i];
        let hit = self.hit(i);
        if let Some(g) = nd.gate.filter(|g| !c.reset.is_empty() && nd.unit.is_none_or(|u| self.s.nodes[*g].unit == Some(u))) {
            v.push(Piece { gate: nd.gate, hit: String::new(), on: format!("if ({}) {{\n{}}}\n", self.anew(g), c.reset), off: String::new() });
        }
        let off = match &nd.op {
            Op::Out { reset: true, first } if nd.gate.is_some() => self.first(i, first),
            Op::Gate { .. } => format!("{} = 0;\n{} = 0;\n", self.runs(i), self.anew(i)),
            _ => String::new(),
        };
        let on = self.note(i, &c.major);
        v.push(Piece { gate: nd.gate, hit: if c.always || c.major.is_empty() { String::new() } else { hit }, on, off });
    }
    /// The code of one block between major steps.
    fn between(&self, i: usize, codes: &[Code]) -> Piece {
        let c = &codes[i];
        Piece { gate: self.s.nodes[i].gate, hit: String::new(), on: self.note(i, c.minor.as_ref().unwrap_or(&c.major)), off: String::new() }
    }
    fn circle_name(&self, order: &[usize]) -> String {
        format!("{}_loop{}", self.m, order.iter().min().unwrap_or(&0))
    }
    /// An algebraic loop: Newton's method on some outputs, as in the simulation.
    fn circle(&mut self, order: &[usize], tears: &[usize], codes: &[Code]) -> R<String> {
        let mut p: Vec<String> = order.iter().map(|i| quiet(&self.s.nodes[*i].path)).collect();
        p.dedup();
        let list = p.join("', '");
        let mut place = vec![];
        for i in tears {
            for l in leaves(&self.s.ty[*i]) {
                if l.class != Class::Double || matches!(self.s.nodes[*i].op, Op::Slice(_)) {
                    return err_id("RTW:codegen:AlgLoop", format!("Code cannot be generated for an algebraic loop through a signal that is not of type double, or an element of a bus. It contains '{list}'. Put a Unit Delay or Memory block into the loop."));
                }
                place.push((*i, Named { name: format!("{}{}", self.at[*i], l.path), n: l.n }));
            }
        }
        let n: usize = place.iter().map(|q| q.1.n).sum();
        let name = self.circle_name(order);
        let copy = |only: Option<usize>, f: &dyn Fn(&str, &str) -> String| {
            let (mut o, mut k) = (String::new(), 0);
            for (i, q) in &place {
                if only.is_none_or(|w| w == *i) {
                    o += &if q.n == 1 { f(&q.name, &k.to_string()) } else { looped(q.n, "i", &f(&q.at("i"), &if k == 0 { "i".to_string() } else { format!("i + {k}") })) };
                }
                k += q.n;
            }
            o
        };
        let need = self.followers();
        let (mut major, mut minor) = (vec![], vec![]);
        for i in order {
            self.pieces(*i, codes, &mut major);
            if need[*i] {
                minor.push(self.between(*i, codes));
            }
            if tears.contains(i) {
                let on = copy(Some(*i), &|y, k| format!("r[{k}] = {y} - z[{k}];\n{y} = z[{k}];\n"));
                for v in [&mut major, &mut minor] {
                    v.push(Piece { gate: None, hit: String::new(), on: on.clone(), off: String::new() });
                }
            }
        }
        let (major, minor) = (self.join(major), self.join(minor));
        let body = if self.s.nx == 0 || major == minor { format!("(void)major;\n{major}") } else { format!("if (major != 0) {{\n{major}}} else {{\n{minor}}}\n") };
        let guess = copy(None, &|y, k| format!("{y} = z[{k}];\n"));
        let start = copy(None, &|y, k| format!("z[{k}] = {y};\n"));
        let each = |t: &str| if n == 1 { t.replace("[i]", "[0]").replace("[i + 1 * c]", "[c]") } else { looped(n, "i", t) };
        let near = each("near = near && fabs(r[i]) <= 1e-10 * fmax(fabs(z[i]), 1.0);\n");
        let f = format!(
            "/* Once through the algebraic loop of '{list}': r tells by how much the outputs differ from z */
static void {name}_pass(const real_T *z, real_T *r, int_T major)
{{
{guess}{body}}}

/* Newton's method on the algebraic loop */
static void {name}(int_T major)
{{
real_T z[{n}], q[{n}], r[{n}], v[{n}], s[{n}], a[{size}];
boolean_T odd = 0;
{start}{}if (odd) {{
{}}}
{name}_pass(z, r, major);
for (int_T turn = 0; turn <= 60; turn++) {{
real_T part = 1.0, old = 0.0;
boolean_T near = 1;
{near}if (near) {{
return;
}}
for (int_T c = 0; c < {n}; c++) {{
const real_T h = 1e-7 * fmax(fabs(z[c]), 1.0);
{}q[c] += h;
{name}_pass(q, v, major);
{}}}
{}rt_solve(a, s, {n}, 1);
for (;;) {{
real_T sum = 0.0;
{}{name}_pass(q, v, major);
{}if (sum < old || part < 1e-3) {{
break;
}}
part = part / 2.0;
}}
{}}}
rt_fail(\"The algebraic loop containing '{}' could not be solved.\");
}}

",
            each("odd = odd || !isfinite(z[i]);\n"),
            each("z[i] = 0.0;\n"),
            each("q[i] = z[i];\n"),
            each(&format!("a[i + {n} * c] = (v[i] - r[i]) / h;\n")),
            each("s[i] = -r[i];\nold += r[i] * r[i];\n"),
            each("q[i] = z[i] + part * s[i];\n"),
            each("sum += v[i] * v[i];\n"),
            each("z[i] = q[i];\nr[i] = v[i];\n"),
            quiet(&self.s.nodes[order[0]].path),
            size = n * n,
        );
        self.fns.push(f);
        Ok(format!("{name}(1);\n"))
    }
    /// Set the output to its first value.
    pub fn first(&mut self, i: usize, v: &[f64]) -> String {
        let mut o = String::new();
        let at = self.at[i].clone();
        for l in leaves(&self.s.ty[i]) {
            let part: Vec<f64> = if v.len() == 1 { v.to_vec() } else { (l.off..l.off + l.n).map(|k| v.get(k).copied().unwrap_or(0.0)).collect() };
            let p = self.par(i, &format!("InitialOutput{}", l.path.replace('.', "_")), &part);
            let e = self.convert(l.class, None, &p.at("i"));
            o += &looped(l.n, "i", &format!("{} = {e};\n", Named { name: format!("{at}{}", l.path), n: l.n }.at("i")));
        }
        o
    }
    fn unit_name(&self, u: usize) -> String {
        let nd = self.s.nodes.iter().position(|n| n.unit == Some(u)).unwrap_or(0);
        let p = self.s.units[u].path.split('/').skip(1).collect::<Vec<_>>().join("_");
        format!("{}_{}{nd}", self.m, ident(&p))
    }
    /// A subsystem that runs several times in a step gets functions of its own.
    fn unit(&mut self, u: usize, items: &[Item], nodes: &[usize], codes: &[Code]) -> R<String> {
        let name = self.unit_name(u);
        let idle = format!("{}_DW.{}_idle", self.m, &name[self.m.len() + 1..]);
        self.dw.push(format!("boolean_T {}_idle;", &name[self.m.len() + 1..]));
        let body = self.outputs(items, codes)?;
        let update = self.updates(nodes, codes, Some(u));
        let reset: String = nodes.iter().map(|i| codes[*i].reset.as_str()).collect();
        let q = &self.s.units[u];
        let runs = q.gate.map_or(String::new(), |g| self.runs(g));
        let mut f = format!("/* One pass of '{}' */\nstatic void {name}_outputs(void)\n{{\n{body}}}\n\n", quiet(&q.path));
        if !update.is_empty() {
            f += &format!("/* Update of its states */\nstatic void {name}_update(void)\n{{\n{update}}}\n\n");
        }
        f += &format!("/* All passes of '{}' in one step */\nstatic void {name}(void)\n{{\nint_T pass = 0;\n", quiet(&q.path));
        if !runs.is_empty() {
            f += &format!("{idle} = {runs} == 0;\nif ({idle}) {{\n{name}_outputs();\nreturn;\n}}\n");
        }
        if !reset.is_empty() {
            f += &match q.gate {
                _ if q.reset => reset,
                Some(g) => format!("if ({}) {{\n{reset}}}\n", self.anew(g)),
                None => String::new(),
            };
        }
        let more = if update.is_empty() { String::new() } else { format!("if (pass > 0) {{\n{name}_update();\n}}\n") };
        let (test, before) = match q.kind {
            Loop::Calls => (format!("pass < {runs}"), String::new()),
            Loop::For { count, limit, base } => {
                let n = match limit {
                    Some(v) => self.par(count, "IterationLimit", &[v]).name,
                    None => self.outside(count, 0),
                };
                (format!("pass < floor({n})"), format!("{} = pass + {};\n", self.at[count], num(base)))
            }
            Loop::While { count, max, before } => {
                let on = self.u(count, 0, "0");
                let first = if before { format!("{} != 0.0", self.outside(count, 1)) } else { "1".into() };
                let most = if max < 0.0 { String::new() } else { format!(" && pass < {}", num(max)) };
                (format!("(pass > 0 ? {on} != 0.0 : {first}){most}"), format!("{} = pass + 1.0;\n", self.at[count]))
            }
        };
        f += &format!("for (;;) {{\n{before}if (!({test})) {{\nbreak;\n}}\n{more}{name}_outputs();\nif (++pass > 10000000) {{\nrt_fail(\"The subsystem '{}' does not stop iterating.\");\nbreak;\n}}\n}}\n{idle} = pass == 0;\n}}\n", quiet(&q.path));
        self.fns.push(f);
        Ok(format!("{name}();\n"))
    }
    /// An input that comes from outside the unit.
    fn outside(&self, i: usize, k: usize) -> String {
        let mut n = self.s.nodes[i].ins[k];
        while self.s.nodes[n].unit == self.s.nodes[i].unit && matches!(self.s.nodes[n].op, Op::Wire) {
            n = self.s.nodes[n].ins[0];
        }
        self.read(n, "0")
    }
    /// Memory for the next step. Subsystems with several passes have their own function.
    fn updates(&mut self, set: &[usize], codes: &[Code], within: Option<usize>) -> String {
        let mut v = vec![];
        for i in set.iter().copied().filter(|i| self.s.nodes[*i].unit == within) {
            let (c, nd) = (&codes[i], &self.s.nodes[i]);
            let gate = if matches!(nd.op, Op::Gate { .. }) { None } else { nd.gate };
            let last = if self.lasts.contains(&i) { format!("{}_DW.{}_last = {};\n", self.m, self.name[i], self.t()) } else { String::new() };
            let kernel = matches!(nd.op, Op::Kernel(_));
            let (a, b) = if c.free && !kernel { (c.update.clone() + &last, String::new()) } else if c.free { (c.update.clone(), last) } else { (String::new(), c.update.clone() + &last) };
            for (on, hit) in [(a, String::new()), (b, self.hit(i))] {
                if !on.is_empty() {
                    v.push(Piece { gate, hit, on: self.note(i, &on), off: String::new() });
                }
            }
        }
        let mut o = self.join(v);
        for u in 0..self.s.units.len() {
            if self.s.units[u].parent == within && set.iter().any(|i| self.s.nodes[*i].unit == Some(u)) {
                let n = self.unit_name(u);
                if self.fns.iter().any(|f| f.contains(&format!("static void {n}_update(void)"))) {
                    o += &format!("if (!{}_DW.{}_idle) {{\n{n}_update();\n}}\n", self.m, &n[self.m.len() + 1..]);
                }
            }
        }
        o
    }
    /// Nodes that have to follow the solver between major steps.
    fn followers(&self) -> Vec<bool> {
        let nodes = &self.s.nodes;
        let pulled = |g: Option<usize>| g.is_some_and(|g| matches!(nodes[g].op, Op::Gate { trigger: Some(_), .. }));
        let mut need = vec![false; nodes.len()];
        let mut todo: Vec<usize> = vec![];
        for (i, n) in nodes.iter().enumerate() {
            if !n.x.is_empty() {
                todo.extend(&n.ins);
            }
            // What a disabled subsystem shows later is the last value computed.
            if n.gate.is_some() && !matches!(n.op, Op::Sink | Op::Write(_)) {
                todo.push(i);
            }
        }
        while let Some(i) = todo.pop() {
            if !std::mem::replace(&mut need[i], true) {
                todo.extend(&nodes[i].ins);
            }
        }
        (0..nodes.len()).map(|i| need[i] && !nodes[i].held && !pulled(nodes[i].gate)).collect()
    }
    fn minors(&mut self, codes: &[Code]) -> String {
        let need = self.followers();
        let v: Vec<Piece> = self.s.order.iter().filter_map(|x| match x {
            Item::Node(i) if need[*i] => Some(self.between(*i, codes)),
            Item::Loop { order, .. } if order.iter().any(|i| need[*i]) => Some(Piece { gate: None, hit: String::new(), on: format!("{}(0);\n", self.circle_name(order)), off: String::new() }),
            _ => None,
        }).collect();
        self.join(v)
    }
    /// Copies of the signals that scopes and other sinks show, and the columns of the table.
    fn logs(&mut self) -> String {
        let mut o = String::new();
        let s = self.s;
        for (n, i) in s.names.iter().zip(&s.outs) {
            self.columns_of(&n.0, &self.at[*i].clone(), &s.ty[*i]);
        }
        let mut list: Vec<(String, usize)> = vec![];
        for q in &s.scopes {
            let own = q.path.rsplit('/').next().unwrap_or("Scope").to_string();
            for (k, i) in q.ins.iter().enumerate() {
                list.push((if q.ins.len() > 1 { format!("{own}_{}", k + 1) } else { own.clone() }, *i));
            }
        }
        for (q, i) in &s.stores {
            list.push((if q.name.is_empty() { q.path.rsplit('/').next().unwrap_or("signal").to_string() } else { q.name.clone() }, *i));
        }
        for (p, i) in &s.displays {
            list.push((p.rsplit('/').next().unwrap_or("Display").to_string(), s.nodes[*i].ins[0]));
        }
        for (n, i) in list {
            let f = self.unique(&format!("{n}_log"));
            let f = f.strip_suffix("_log").map_or(f.clone(), |f| f.to_string());
            self.l.push(declare(&s.ty[i], &f));
            let (to, from) = (format!("{}_L.{f}", self.m), self.at[i].clone());
            o += &self.copy(&to, &s.ty[i], &from, &s.ty[i], None).unwrap_or_default();
            self.columns_of(&f, &to, &s.ty[i]);
        }
        o
    }
    fn columns_of(&mut self, n: &str, at: &str, ty: &Ty) {
        for l in leaves(ty) {
            for k in 0..l.n {
                let e = Named { name: format!("{at}{}", l.path), n: l.n }.at(&k.to_string());
                let head = format!("{n}{}{}", l.path, if l.n > 1 { format!("({})", k + 1) } else { String::new() });
                self.columns.push((quiet(&head).replace(',', " "), if l.class == Class::Double { e } else { format!("(real_T){e}") }));
            }
        }
    }
}
/// A long list on several lines.
pub fn wrapped(v: &[String]) -> String {
    v.chunks(8).map(|c| c.join(", ")).collect::<Vec<_>>().join(",\n")
}

/// The text of the program: header, code, parameters and what the main program needs.
pub struct Program {
    pub header: String,
    pub code: String,
    pub data: String,
    pub columns: Vec<(String, String)>,
    pub inputs: Vec<(String, usize)>,
    pub t0: f64,
    pub tf: f64,
    pub h: f64,
    pub sfuns: Vec<super::sfun::Source>,
    pub tuned: Vec<(String, Class, Vec<f64>)>,
}

/// Generate the code of a model that the engine has prepared. With `seen`, the outputs of
/// these nodes and the states go to `rl_row` at each step.
pub fn generate(it: &mut Interp, s: &Sim, m: &str, seen: Option<&[usize]>) -> R<Program> {
    let get = |n: &str| s.step_setting(n);
    let (t0, tf) = (get("StartTime")?.unwrap_or(0.0), get("StopTime")?.unwrap_or(10.0));
    if !(tf >= t0) || !t0.is_finite() {
        return err_id("Simulink:Config:StopTime", "The stop time must not be before the start time.");
    }
    let solver = s.config["Solver"].clone();
    if !s.fixed() {
        return err_id("RTW:codegen:Solver", format!("Generated code needs a fixed-step solver, but the model uses {solver}. Choose one, for example with set_param('{}', 'Solver', 'ode3', 'FixedStep', '0.01').", s.model));
    }
    if solver == "ode14x" && s.nx > 0 {
        return err_id("RTW:codegen:Solver", "Code generation does not support the solver ode14x. Choose ode1, ode2, ode3, ode4, ode5 or ode8.");
    }
    if solver.contains("Discrete") && s.nx > 0 {
        return err_id("Simulink:Engine:DiscSolver", "A discrete solver cannot run a model with continuous states. Choose a solver such as ode3.");
    }
    let fastest = s.rates.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
    let span = if tf.is_finite() { tf - t0 } else { 10.0 };
    let h = match get("FixedStep")? {
        Some(h) => h,
        None if fastest.is_finite() => fastest,
        None => if span > 0.0 { span / 50.0 } else { 1.0 },
    };
    let mut rates = vec![];
    for r in &s.rates {
        let whole = |v: f64| (v - v.round()).abs() < 1e-6 && v.abs() < 1e15;
        let first = (((t0 - r.1) / r.0 - 1e-9).ceil() * r.0 + r.1 - t0) / h;
        if !whole(r.0 / h) || r.0 / h < 0.5 || !whole(first) {
            let who = s.nodes.iter().find(|n| n.rate == Rate::Every(r.0, r.1)).map_or("", |n| n.path.as_str());
            return err_id("RTW:codegen:SampleTime", format!("The sample time {} of '{who}'{} is not a multiple of the fixed step {}. Set FixedStep to fit all sample times.", crate::format::g(r.0, 6), if r.1 != 0.0 { format!(" with offset {}", crate::format::g(r.1, 6)) } else { String::new() }, crate::format::g(h, 6)));
        }
        let n = (r.0 / h).round() as u64;
        rates.push((n, (n - first.round() as u64 % n) % n));
    }
    let mut g = Gen::new(it, s, m);
    (g.rates, g.t0, g.tf, g.h) = (rates, t0, tf, h);
    g.places()?;
    let mut codes = vec![];
    for i in 0..s.nodes.len() {
        codes.push(g.node(i)?);
    }
    // States are declared in the order the engine numbers them.
    g.x.clear();
    for i in 0..s.nodes.len() {
        if !s.nodes[i].x.is_empty() {
            g.states(i);
        }
    }
    let mut out = g.outputs(&s.order, &codes)?;
    out += &match seen {
        None => g.logs(),
        Some(v) => {
            let (mut o, mut k) = (String::new(), 0);
            for i in v {
                for l in leaves(&s.ty[*i]) {
                    let e = Named { name: format!("{}{}", g.at[*i], l.path), n: l.n }.at("i");
                    let to = if l.n == 1 { k.to_string() } else { format!("i + {k}") };
                    o += &looped(l.n, "i", &format!("rl_row[{to}] = {}{e};\n", if l.class == Class::Double { "" } else { "(real_T)" }));
                    k += l.n;
                }
            }
            for i in (0..s.nodes.len()).filter(|i| !s.nodes[*i].x.is_empty()) {
                let x = g.states(i);
                o += &looped(x.n, "i", &format!("rl_row[{}] = {};\n", if x.n == 1 { k.to_string() } else { format!("i + {k}") }, x.at("i")));
                k += x.n;
            }
            o
        }
    };
    for n in &s.stops {
        let k = s.nodes[*n].ins[0];
        let e = g.read(k, "i");
        out += &looped(s.ty[k].len(), "i", &format!("if ({e} != 0.0) {{\n{m}_M.stop = 1;\n}}\n"));
    }
    let all: Vec<usize> = (0..s.nodes.len()).collect();
    let update = g.updates(&all, &codes, None);
    let minor = if s.nx > 0 { g.minors(&codes) } else { String::new() };
    // First values.
    let mut init = String::new();
    for i in 0..s.nodes.len() {
        init += &codes[i].reset;
        if let Op::Out { first: v, .. } | Op::Merge { first: v, .. } | Op::Constraint(v) | Op::Store(v, _) = &s.nodes[i].op {
            if v.iter().any(|v| *v != 0.0) {
                init += &g.first(i, v);
            }
        }
        if g.lasts.contains(&i) {
            init += &format!("{m}_DW.{}_last = -(real_T)INFINITY;\n", g.name[i]);
        }
    }
    init += &g.start.concat();
    if let Some(x) = &s.x0 {
        if x.len() != s.nx {
            return err(format!("The model has {} states, but {} initial values are given.", s.nx, x.len()));
        }
        if s.nx > 0 {
            init += &format!("{{\nstatic const real_T x[{}] = {{ {} }};\nmemcpy(&{m}_X, x, sizeof(x));\n}}\n", s.nx, wrapped(&x.iter().map(|v| num(*v)).collect::<Vec<_>>()));
        }
    }
    let mut v = vec![];
    for i in (0..s.nodes.len()).filter(|i| !s.nodes[*i].x.is_empty()) {
        let gate = s.nodes[i].gate;
        if gate.is_some_and(|g| matches!(s.nodes[g].op, Op::Gate { trigger: Some(_), .. })) {
            continue;
        }
        v.push(Piece { gate, hit: String::new(), on: g.note(i, &codes[i].deriv), off: String::new() });
    }
    let deriv = g.join(v);
    Ok(g.finish(&solver, &out, &update, &minor, &deriv, &init))
}

impl Gen<'_> {
    fn finish(mut self, solver: &str, out: &str, update: &str, minor: &str, deriv: &str, init: &str) -> Program {
        let (m, s) = (self.m.clone(), self.s);
        let up = m.to_uppercase();
        let quoted = quiet(&s.model);
        let mut types = String::new();
        let mut data = vec![];
        let mut kind = |letter: &str, what: &str, v: &[String]| {
            if !v.is_empty() {
                types += &format!("/* {what} */\ntypedef struct {{\n{}\n}} {letter}_{m}_T;\n\n", v.join("\n"));
                data.push(format!("{letter}_{m}_T {m}_{letter};"));
            }
        };
        kind("U", "Inputs of the model: set them before each step", &self.u);
        kind("Y", "Outputs of the model, valid after each step", &self.y);
        kind("B", "Signals", &self.b);
        kind("L", "Signals shown by scopes and other sinks", &self.l);
        kind("X", "Continuous states", &self.x);
        kind("DW", "Memory of blocks", &self.dw);
        let p: Vec<String> = self.p.iter().map(|p| format!("{} /* {} */", p.0, p.2)).collect();
        if !p.is_empty() {
            types += &format!("/* Parameters: they may be changed between steps */\ntypedef struct {{\n{}\n}} P_{m}_T;\n\n", p.join("\n"));
        }
        let nr = self.rates.iter().filter(|r| r.0 > 1).count();
        let slots = if nr > 0 { self.rates.len() } else { 0 };
        let mut rt = String::from("real_T t; /* time of the present step */\nreal_T last; /* time of the step before */\nuint64_T tick; /* steps since the start */\nconst char_T *error; /* what went wrong, or NULL */\nboolean_T stop; /* a Stop block asks to end */\n");
        if slots > 0 {
            rt += &format!("boolean_T hit[{slots}]; /* which sample times are due */\nuint32_T count[{slots}]; /* steps since the last sample */\n");
        }
        types += &format!("/* Time and state of the program */\ntypedef struct {{\n{rt}}} RT_{m}_T;\n\n");
        let mut header = format!("/*\n * {m}.h\n * Generated by RustLab from the model '{quoted}'.\n */\n#ifndef {up}_H\n#define {up}_H\n#include \"rtwtypes.h\"\n\n#ifdef __cplusplus\nextern \"C\" {{\n#endif\n\n/* Seconds between steps */\n#define {up}_STEP {}\n/* Start and stop time of the simulation */\n#define {up}_START {}\n#define {up}_STOP {}\n\n{types}", num(self.h), num(self.t0), num(self.tf));
        for d in &data {
            header += &format!("extern {d}\n");
        }
        if !p.is_empty() {
            header += &format!("extern P_{m}_T {m}_P;\n");
        }
        header += &format!("extern RT_{m}_T {m}_M;\n\n/* Set everything to its first value. */\nvoid {m}_initialize(void);\n/* Compute the outputs for the present time and go one step on. */\nvoid {m}_step(void);\n/* Nothing is left to free; call it at the end all the same. */\nvoid {m}_terminate(void);\n\n#ifdef __cplusplus\n}}\n#endif\n#endif\n");

        // The program.
        let mut c = format!("/*\n * {m}.c\n * Generated by RustLab from the model '{quoted}'.\n * Solver: {solver}, step {}\n */\n#include \"{m}.h\"\n#include <float.h>\n#include <math.h>\n#include <stddef.h>\n#include <string.h>\n\n", num(self.h));
        for d in &data {
            c += &format!("{d}\n");
        }
        c += &format!("RT_{m}_T {m}_M;\n\n");
        c += &self.outer.concat();
        let head = std::mem::take(&mut c);
        let time = format!("{} + (real_T){m}_M.tick * {up}_STEP", if self.t0 == 0.0 { "0.0".to_string() } else { format!("{up}_START") }).replace("0.0 + ", "");
        c += &format!("/* Outputs of all blocks at the present time */\nstatic void {m}_outputs(void)\n{{\n{out}}}\n\n");
        if !update.is_empty() {
            c += &format!("/* Memory for the next step */\nstatic void {m}_update(void)\n{{\n{update}}}\n\n");
        }
        if s.nx > 0 {
            // One stage needs no values between steps.
            let minor = if solver == "ode1" { "" } else { minor };
            if !minor.is_empty() {
                c += &format!("/* Signals that follow the solver between steps */\nstatic void {m}_minor_outputs(void)\n{{\n{minor}}}\n\n");
            }
            c += &format!("/* Slopes of the continuous states */\nstatic void {m}_derivatives(X_{m}_T *dx)\n{{\nmemset(dx, 0, sizeof(*dx));\n{deriv}}}\n\n");
            c += &self.solver(solver, !minor.is_empty());
        }
        c += &format!("void {m}_initialize(void)\n{{\n");
        for (v, l) in [(&self.b, "B"), (&self.y, "Y"), (&self.l, "L"), (&self.x, "X"), (&self.dw, "DW")] {
            if !v.is_empty() {
                c += &format!("memset(&{m}_{l}, 0, sizeof({m}_{l}));\n");
            }
        }
        c += &format!("memset(&{m}_M, 0, sizeof({m}_M));\n{m}_M.t = {};\n{m}_M.last = -(real_T)INFINITY;\n", if self.t0 == 0.0 { "0.0".to_string() } else { format!("{up}_START") });
        if slots > 0 {
            for (k, r) in self.rates.iter().enumerate().filter(|r| r.1.1 > 0) {
                c += &format!("{m}_M.count[{k}] = {}U;\n", r.1);
            }
        }
        c += init;
        c += &format!("}}\n\nvoid {m}_step(void)\n{{\n");
        if s.nx > 0 {
            c += &format!("X_{m}_T slope;\n");
        }
        if slots > 0 {
            for k in 0..slots {
                c += &format!("{m}_M.hit[{k}] = {m}_M.count[{k}] == 0; /* every {} seconds */\n", num(s.rates[k].0));
            }
        }
        c += &format!("{m}_outputs();\n");
        if s.nx > 0 {
            c += &format!("{m}_derivatives(&slope);\n");
        }
        if !update.is_empty() {
            c += &format!("{m}_update();\n");
        }
        c += &format!("{m}_M.last = {m}_M.t;\n{m}_M.tick++;\n");
        if s.nx > 0 {
            c += &format!("{m}_integrate(&slope, {time});\n");
        }
        c += &format!("{m}_M.t = {time};\n");
        for k in 0..slots {
            c += &format!("if (++{m}_M.count[{k}] >= {}U) {{\n{m}_M.count[{k}] = 0;\n}}\n", self.rates[k].0);
        }
        c += &format!("}}\n\nvoid {m}_terminate(void)\n{{\n{}}}\n", self.end.concat());
        let body = self.called(&c) + &c;
        c = head + &super::runtime::parts(&body, &format!("{m}_M.error")) + &body;
        let data = if p.is_empty() { String::new() } else {
            let v: Vec<String> = self.p.iter().map(|p| format!("{}, /* {} */", p.1, p.2)).collect();
            format!("/*\n * {m}_data.c\n * Parameters of the model '{quoted}'.\n */\n#include \"{m}.h\"\n#include <math.h>\n\nP_{m}_T {m}_P = {{\n{}\n}};\n", v.join("\n"))
        };
        let inputs = s.nodes.iter().enumerate().filter_map(|(i, n)| if let Op::External { port } = n.op { Some((port, i)) } else { None }).collect::<std::collections::BTreeMap<_, _>>();
        let inputs = inputs.values().map(|i| (self.at[*i].clone(), self.len(*i))).collect();
        Program { header: pretty(&header), code: pretty(&c), data: pretty(&data), columns: self.columns, inputs, t0: self.t0, tf: self.tf, h: self.h, sfuns: self.sfuns, tuned: self.tuned }
    }
    /// The functions that something calls.
    pub fn called(&mut self, c: &str) -> String {
        let name = |f: &str| f.split_once("*/\nstatic ").and_then(|f| f.1.split_once('(')).map_or(String::new(), |f| f.0.rsplit([' ', '*']).next().unwrap().to_string());
        let mut fns = std::mem::take(&mut self.fns);
        // Announcing a function is no use of it.
        let proto = |l: &str| l.starts_with("static ") && l.ends_with(");\n");
        loop {
            let all = fns.iter().flat_map(|f| f.split_inclusive('\n')).filter(|l| !proto(l)).collect::<String>() + c;
            let old = fns.len();
            fns.retain(|f| f.starts_with("/* One pass") || f.starts_with("/*\n * The chart") || all.matches(&format!("{}(", name(f))).count() > 1);
            if fns.len() == old {
                break;
            }
        }
        let made: Vec<String> = fns.iter().map(|f| name(f)).collect();
        let known = |l: &str| !proto(l) || made.iter().any(|m| l.contains(&format!(" {m}(")));
        fns.iter().map(|f| f.split_inclusive('\n').filter(|l| known(l)).collect::<String>() + "\n").collect()
    }
    /// One step of the solver, from the slopes at its start.
    fn solver(&self, name: &str, minor: bool) -> String {
        let (m, n) = (&self.m, self.s.nx);
        let eval = |t: &str, to: &str| format!("{m}_M.t = {t};\n{}{m}_derivatives({to});\n", if minor { format!("{m}_minor_outputs();\n") } else { String::new() });
        let mut c = format!("/* Carry the states to the time \"next\" with {name}. */\nstatic void {m}_integrate(const X_{m}_T *slope, real_T next)\n{{\nconst real_T t = {m}_M.t, h = next - t;\nreal_T *x = (real_T *)&{m}_X;\nconst real_T *k1 = (const real_T *)slope;\n");
        let each = |b: &str| looped(n, "i", b).replace("for (int_T i = 0; i < 1; i++)", "");
        let k = |b: String| if n == 1 { b.replace("[i]", "[0]") } else { b };
        if name == "ode8" {
            c += &format!("X_{m}_T start = {m}_X, row[4], a, b, f;\nreal_T *x0 = (real_T *)&start, *pa = (real_T *)&a, *pb = (real_T *)&b, *pf = (real_T *)&f;\nfor (int_T j = 1; j <= 4; j++) {{\nconst int_T n = 2 * j;\nconst real_T q = h / n;\na = start;\n");
            c += &each(&k("pb[i] = x0[i] + q * k1[i];\n".into()));
            c += "for (int_T s = 1; s < n; s++) {\n";
            c += &format!("{m}_X = b;\n{}", eval("t + s * q", "&f"));
            c += &each(&k("{\nreal_T v = pa[i] + 2.0 * q * pf[i];\npa[i] = pb[i];\npb[i] = v;\n}\n".into()));
            c += "}\nrow[j - 1] = b;\nfor (int_T s = j - 2; s >= 0; s--) {\nconst real_T r = (real_T)n / (2.0 * (s + 1));\nreal_T *p = (real_T *)&row[s + 1], *o = (real_T *)&row[s];\n";
            c += &each(&k("o[i] = p[i] + (p[i] - o[i]) / (r * r - 1.0);\n".into()));
            c += &format!("}}\n}}\n{m}_X = row[0];\n");
        } else {
            type Table = (Vec<(f64, Vec<f64>)>, Vec<f64>);
            let (a, b): Table = match name {
                "ode1" => (vec![], vec![1.0]),
                "ode2" => (vec![(1.0, vec![1.0])], vec![0.5, 0.5]),
                "ode3" => (vec![(0.5, vec![0.5]), (0.75, vec![0.0, 0.75])], vec![2.0 / 9.0, 1.0 / 3.0, 4.0 / 9.0]),
                "ode5" => (crate::sim::solver::DORMAND.iter().map(|r| (r.0, r.1.to_vec())).collect(), crate::sim::solver::DORMAND_B.to_vec()),
                _ => (vec![(0.5, vec![0.5]), (0.5, vec![0.0, 0.5]), (1.0, vec![0.0, 0.0, 1.0])], vec![1.0 / 6.0, 1.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0]),
            };
            let sum = |v: &[f64]| {
                let t: Vec<String> = v.iter().enumerate().filter(|x| *x.1 != 0.0).map(|(j, a)| if *a == 1.0 { format!("k{}[i]", j + 1) } else { format!("{} * k{}[i]", num(*a), j + 1) }).collect();
                if t.len() == 1 { t[0].clone() } else { format!("({})", t.join(" + ")) }
            };
            if !a.is_empty() {
                c += &format!("X_{m}_T start = {m}_X{};\nconst real_T *x0 = (const real_T *)&start;\n", (0..a.len()).map(|j| format!(", s{}", j + 2)).collect::<String>());
                for j in 0..a.len() {
                    c += &format!("const real_T *k{0} = (const real_T *)&s{0};\n", j + 2);
                }
            }
            for (j, (at, v)) in a.iter().enumerate() {
                c += &each(&k(format!("x[i] = x0[i] + h * {};\n", sum(v))));
                c += &eval(&if *at == 1.0 { "t + h".to_string() } else { format!("t + {} * h", num(*at)) }, &format!("&s{}", j + 2));
            }
            c += &each(&k(format!("x[i] = {} + h * {};\n", if a.is_empty() { "x[i]" } else { "x0[i]" }, sum(&b))));
        }
        c += &each(&k("if (!isfinite(x[i])) {\nrt_fail(\"A state is no longer finite. Try a smaller fixed step.\");\n}\n".into()));
        c + "}\n\n"
    }
}
