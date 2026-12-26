//! C code of state charts. The functions written here repeat what `chart_run` does, step by
//! step; tables hold the parts of the chart, and each action becomes a function of its own.
//!
//! This is the only place of the code generator that knows the insides of a chart.
use super::*;
use crate::sim::codegen::matlab::{Host, Piece, Tr, Var, V};
use crate::sim::codegen::program::{self, capital, declare, ident, looped, quiet, wrapped, Gen, Named};
use crate::sim::codegen::runtime::ctype;
use std::collections::HashMap;

/// The longest way through junctions that lead back to themselves.
const LONG: usize = 4096;

struct Maker {
    core: Rc<Core>,
    /// Name of the block in C, and where its memory is.
    c: String,
    m: String,
    /// Place and type of each data item; none if nothing is known about it.
    place: RefCell<Vec<Option<(String, Ty)>>>,
    /// Text of names and comments of the pieces, by the address of their function.
    names: RefCell<HashMap<usize, (String, String, Rc<Code>)>>,
    /// Data whose changes are asked for: where the values before and at this step are.
    old: RefCell<Vec<(usize, (String, String), Ty)>>,
    used: RefCell<Vec<usize>>,
    /// Functions of the chart that are written, and those being written.
    done: RefCell<HashMap<usize, String>>,
    doing: RefCell<Vec<usize>>,
    /// Inside of a function of the chart.
    inside: Cell<bool>,
    /// Some code sends events inside of the chart.
    sent: Cell<bool>,
    moving: bool,
}
/// The core of a chart, shared with the code of its pieces.
struct Host_(Rc<Maker>);

impl Maker {
    fn at(&self, n: &str) -> String {
        format!("{}_DW.{}_{n}", self.m, self.c)
    }
    fn data(&self, d: usize) -> Option<(String, Ty)> {
        self.place.borrow()[d].clone()
    }
    /// Write the C function of a piece of code.
    fn piece(&self, t: &mut Tr, k: &Rc<Code>, name: &str, note: &str, args: &[V]) -> R<crate::sim::codegen::matlab::Made> {
        let id = Rc::as_ptr(&k.f.def) as usize;
        self.names.borrow_mut().insert(id, (format!("{}_{}", self.c, ident(name)), note.into(), k.clone()));
        let r = t.made(&k.f, args, 1);
        r.map_err(|e| MError { msg: format!("{} (chart code '{}')", e.msg, k.src.replace('\n', " ")), ..e })
    }
    /// The condition a piece computes.
    fn holds(&self, t: &mut Tr, k: &Rc<Code>, name: &str, note: &str) -> R<String> {
        let m = self.piece(t, k, name, note, &[])?;
        match &m.outs[..] {
            [q] if q.numel() == 1 && q.bus.is_none() && !q.complex => Ok(if q.class == Class::Logical { format!("{}()", m.name) } else { format!("{}() != 0", m.name) }),
            _ => t.error(&format!("the condition '{}' must be a scalar.", k.src)),
        }
    }
    fn function(&self, t: &mut Tr, f: usize, args: Vec<V>) -> R<Vec<V>> {
        let c = &self.core;
        let st = &c.c.states[f];
        let Some((_, ins, outs)) = head(&st.head) else { return t.error(&format!("the function '{}' has no head.", st.name)) };
        if args.len() != ins.len() {
            return t.error(&format!("the function '{}' needs {} input arguments.", st.name, ins.len()));
        }
        if self.doing.borrow().contains(&f) {
            return t.error(&format!("the function '{}' calls itself; recursion is not supported in generated code.", st.name));
        }
        let own: Vec<usize> = (0..c.c.data.len()).filter(|d| c.c.data[*d].owner == Some(f)).collect();
        let find = |n: &String, s: Scope| own.iter().copied().find(|d| c.c.data[*d].name == *n && c.c.data[*d].scope == s);
        let mut given = vec![];
        for (n, v) in ins.iter().zip(args) {
            let Some(d) = find(n, Scope::Input) else {
                given.push(v);
                continue;
            };
            let (at, ty) = match self.data(d) {
                Some(p) => p,
                None => {
                    // Without a declaration the first call decides.
                    let ty = t.type_of(&v);
                    let p = self.keep(t, &format!("{}_{n}", st.name), &ty);
                    self.place.borrow_mut()[d] = Some((p.clone(), ty.clone()));
                    (p, ty)
                }
            };
            let v = t.shape(&v, &ty, c.shapes[d].class.map(|_| c.c.c), n)?;
            let v = t.copied(v);
            if st.kind != Kind::Matlab {
                t.store(&at, &ty, &v)?;
            }
            given.push(v);
        }
        for d in own.iter().filter(|d| matches!(c.c.data[**d].scope, Scope::Temp | Scope::Output)) {
            if st.kind != Kind::Matlab || c.c.data[*d].scope == Scope::Temp {
                let (at, ty) = self.data(*d).unwrap();
                let v = t.fixed(&c.first[*d])?;
                t.store(&at, &ty, &v)?;
            }
        }
        let (at, note) = (self.at("at"), format!("Function {} of the chart", c.c.path(f)));
        if st.kind == Kind::Matlab {
            let Some(k) = &c.funcs[f] else { return Ok(vec![]) };
            self.doing.borrow_mut().push(f);
            let old = self.inside.replace(true);
            let id = Rc::as_ptr(&k.f.def) as usize;
            self.names.borrow_mut().insert(id, (format!("{}_{}", self.c, ident(&st.name)), note, k.clone()));
            let r = t.user(&k.f, given, k.outs, &[]);
            self.inside.set(old);
            self.doing.borrow_mut().pop();
            let mut o = vec![];
            for (n, v) in outs.iter().zip(r?) {
                o.push(match find(n, Scope::Output) {
                    Some(d) => {
                        // Only a declared type is one.
                        let s = &c.shapes[d];
                        let have = t.type_of(&v);
                        let want = Ty { dims: s.dims.clone().unwrap_or(have.dims.clone()), class: s.class.unwrap_or(have.class), ..have };
                        let v = t.shape(&v, &want, s.class.map(|_| c.c.c), n)?;
                        t.copied(v)
                    }
                    None => v,
                });
            }
            return Ok(o);
        }
        let known = self.done.borrow().get(&f).cloned();
        let name = match known {
            Some(n) => n,
            None => {
                self.doing.borrow_mut().push(f);
                let old = self.inside.replace(true);
                let r = match &c.funcs[f] {
                    Some(k) => self.piece(t, k, &st.name, &note, &[]).map(|m| m.name),
                    None => {
                        let name = t.g.unique(&format!("{}_{}", self.c, ident(&st.name)));
                        let size = self.longest();
                        let (then, n) = (self.has(|w| &w.then), c.n);
                        t.g.fns.push(format!("/* {note} */\nstatic void {name}(void)\n{{\nconst int_T at = {at};\nint_T path[{size}], n;\n{}{at} = at;\n}}\n", if then {
                            format!("if ({0}_flow({1}, {f}, path, &n) == 1) {{\nfor (int_T k = 0; k < n; k++) {{\n{at} = {f};\n{0}_then(path[k]);\n}}\n}}\n", self.c, 2 * (n + 1) + f)
                        } else {
                            format!("(void){}_flow({}, {f}, path, &n);\n", self.c, 2 * (n + 1) + f)
                        }));
                        Ok(name)
                    }
                };
                self.inside.set(old);
                self.doing.borrow_mut().pop();
                let n = r?;
                self.done.borrow_mut().insert(f, n.clone());
                n
            }
        };
        t.say(&format!("{name}();\n"));
        let mut o = vec![];
        for d in outs.iter().filter_map(|n| find(n, Scope::Output)) {
            let (at, ty) = self.data(d).unwrap();
            let v = t.outside(&at, &ty);
            o.push(t.copied(v));
        }
        Ok(o)
    }
    /// Memory for a value.
    fn keep(&self, t: &mut Tr, n: &str, ty: &Ty) -> String {
        let f = t.g.unique(&format!("{}_{}", self.c, ident(n)));
        t.g.dw.push(declare(ty, &f));
        format!("{}_DW.{f}", self.m)
    }
    fn has(&self, f: impl Fn(&Way) -> &Option<Rc<Code>>) -> bool {
        self.core.ways.iter().any(|w| f(w).is_some())
    }
    /// Room for the longest way through junctions.
    fn longest(&self) -> usize {
        let c = &self.core;
        // How deep it goes behind each junction; none if in a circle.
        fn deep(c: &Core, j: usize, seen: &mut Vec<usize>, made: &mut HashMap<usize, Option<usize>>) -> Option<usize> {
            if c.c.states[j].kind != Kind::Junction {
                return Some(0);
            }
            if let Some(d) = made.get(&j) {
                return *d;
            }
            if seen.contains(&j) {
                return None;
            }
            seen.push(j);
            let r = c.outer[j].iter().map(|w| deep(c, c.c.trans[*w].to, seen, made).map(|d| d + 1)).try_fold(0, |a, b| b.map(|b| a.max(b)));
            seen.pop();
            made.insert(j, r);
            r
        }
        let mut made = HashMap::new();
        (0..c.c.states.len()).map(|j| deep(c, j, &mut vec![], &mut made)).try_fold(0, |a, b| b.map(|b| a.max(b))).map_or(LONG, |d| d + 1)
    }
}
impl Host for Host_ {
    fn moving(&self) -> bool {
        self.0.moving
    }
    fn piece(&self, id: usize) -> Option<Piece> {
        let s = &self.0;
        let (name, note, k) = s.names.borrow().get(&id).cloned()?;
        let c = &s.core;
        let mut vars = vec![];
        for (n, d) in &k.data {
            let how = if c.shapes[*d].class.is_some() && k.outs == 0 { Some(c.c.c) } else { None };
            if let Some((at, ty)) = s.data(*d) {
                vars.push((n.clone(), Var::Data(at, ty, how)));
            }
        }
        vars.extend(k.fixed.iter().map(|(n, v)| (n.clone(), Var::Fixed(v.clone()))));
        if k.time {
            vars.push(("rl_t".into(), Var::Text(format!("{}_M.t", s.m))));
        }
        Some(Piece { name, note, vars, outs: if k.value { 1 } else { k.outs } })
    }
    fn ask(&self, t: &mut Tr, mut a: Vec<V>, _: usize) -> R<Vec<V>> {
        let s = &self.0;
        let op = a.first().and_then(|v| t.text(v)).unwrap_or_default();
        let id = |t: &Tr, k: usize| a.get(k).and_then(|v| t.whole(v));
        let (i, m) = (s.at("at"), &s.m);
        let one = |v: V| Ok(vec![v]);
        match (op.as_str(), id(t, 1)) {
            ("set", Some(_)) => one(a.swap_remove(2)),
            ("is", Some(d)) => one(t.logical(format!("{} == {d}", s.at("event")))),
            ("in", Some(q)) => one(t.logical(format!("{}[{q}]", s.at("on")))),
            ("send", Some(e)) => {
                let x = &s.core.c.data[e];
                if x.scope == Scope::EventOut {
                    let at = s.data(e).unwrap().0;
                    t.say(&if x.init.ends_with("either") { format!("{at} = 1.0 - {at};\n") } else { format!("{at} += 1.0;\n") });
                    return Ok(vec![]);
                }
                if s.inside.get() {
                    return t.error(&format!("sending the event '{}' inside a function of a chart is not supported in generated code.", x.name));
                }
                s.sent.set(true);
                let to = s.core.real(id(t, 2).or(x.owner));
                t.say(&format!("{0}_send({e}, {to});\nif (!{0}_alive()) {{\n\u{4}}}\n", s.c));
                Ok(vec![])
            }
            ("call", Some(f)) => {
                let args = a.split_off(2);
                s.function(t, f, args)
            }
            ("hasChanged" | "hasChangedFrom" | "hasChangedTo", Some(d)) => {
                let Some((_, ty)) = s.data(d) else { return t.error("the type of this data item is not known.") };
                let old = s.old.borrow().iter().find(|o| o.0 == d).map(|o| o.1.clone());
                let (x, y) = match old {
                    Some(o) => o,
                    None => {
                        let n = s.core.c.data[d].name.clone();
                        let o = (s.keep(t, &format!("{n}_before"), &ty), s.keep(t, &format!("{n}_start"), &ty));
                        s.old.borrow_mut().push((d, o.clone(), ty.clone()));
                        o
                    }
                };
                let (x, y) = (t.outside(&x, &ty), t.outside(&y, &ty));
                let same = t.same(x.clone(), y.clone())?;
                let more = match (op.as_str(), a.pop()) {
                    ("hasChangedFrom", Some(v)) => t.same(x, v)?,
                    ("hasChangedTo", Some(v)) => t.same(y, v)?,
                    _ => "1".into(),
                };
                one(t.logical(format!("!({same}) && ({more})")))
            }
            ("after" | "before" | "at" | "every" | "temporalCount" | "elapsed", _) if a.len() == 3 => {
                let n = t.scalar_text(&a[1])?;
                let unit = t.text(&a[2]).unwrap_or_default();
                let time = unit.ends_with("sec");
                let scale = match unit.as_str() { "msec" => " * 1000.0", "usec" => " * 1000000.0", _ => "" };
                let (now, last, hit) = if let Some(e) = t.whole(&a[2]) {
                    let k = {
                        let mut u = s.used.borrow_mut();
                        u.iter().position(|x| *x == e).unwrap_or_else(|| {
                            u.push(e);
                            u.len() - 1
                        })
                    };
                    (format!("{}_counts[{i}][{k}]", s.at("").trim_end_matches('_')), String::new(), format!("{} == {e} && ", s.at("event")))
                } else if time {
                    (format!("({m}_M.t - {}[{i}]){scale}", s.at("since")), format!("({} - {}[{i}]){scale}", s.at("woke"), s.at("since")), String::new())
                } else {
                    (format!("{}[{i}]", s.at("ticks")), String::new(), String::new())
                };
                let near = if time { format!(" - 1e-9 * (1.0 + fabs({n}))") } else { String::new() };
                if op == "every" {
                    t.say(&format!("if (!({n} > 0.0)) {{\nrt_fail(\"'every' needs a positive number.\");\n}}\n"));
                }
                match op.as_str() {
                    "after" => one(t.logical(format!("{now} >= {n}{near}"))),
                    "before" => one(t.logical(format!("{now} < {n}{near}"))),
                    "at" if time => one(t.logical(format!("{now} >= {n}{near} && {last} < {n}{near}"))),
                    "at" => one(t.logical(format!("{hit}{now} == {n}"))),
                    "every" if time => one(t.logical(format!("floor(({now} + 1e-9 * (1.0 + fabs({n}))) / {n}) > fmax(floor(({last} + 1e-9 * (1.0 + fabs({n}))) / {n}), 0.0)"))),
                    "every" => one(t.logical(format!("{hit}{now} > 0.0 && fmod({now}, {n}) == 0.0"))),
                    _ => one(t.double(now)),
                }
            }
            _ => t.error(&format!("'{op}' is not supported in the code of charts.")),
        }
    }
}
/// A list of whole numbers, never empty.
fn list(name: &str, v: impl IntoIterator<Item = i64>) -> String {
    let mut v: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
    if v.is_empty() {
        v.push("0".into());
    }
    format!("static const int_T {name}[{}] = {{ {} }};\n", v.len(), wrapped(&v))
}
fn flags(name: &str, v: impl IntoIterator<Item = bool>) -> String {
    list(name, v.into_iter().map(|x| x as i64)).replace("const int_T", "const boolean_T")
}
fn uses(k: &Option<Rc<Code>>, all: &mut Vec<Rc<Code>>) {
    all.extend(k.iter().cloned());
}
/// The numbers that `op` is asked with in a piece of code.
fn asked(k: &Code, op: &str) -> Vec<usize> {
    k.asks.iter().filter(|a| a.0 == op).map(|a| a.1).collect()
}

/// A function of the chart that leads back to itself.
fn circle(core: &Core, owner: &dyn Fn(usize) -> Option<usize>) -> Option<usize> {
    let n = core.n;
    let mut to = vec![vec![]; n];
    for (w, x) in core.ways.iter().enumerate() {
        if let Some(f) = owner(w) {
            [&x.test, &x.act, &x.then].into_iter().flatten().for_each(|k| to[f].extend(asked(k, "call")));
        }
    }
    core.funcs.iter().enumerate().filter_map(|(f, k)| Some((f, k.as_ref()?))).for_each(|(f, k)| to[f].extend(asked(k, "call")));
    (0..n).find(|f| {
        let (mut seen, mut next) = (vec![false; n], to[*f].clone());
        while let Some(q) = next.pop() {
            if !std::mem::replace(&mut seen[q], true) {
                next.extend(&to[q]);
            }
        }
        seen[*f]
    })
}

pub fn block(g: &mut Gen, i: usize, k: &Machine) -> R<program::Code> {
    let core = k.core.clone();
    let c = &core.c;
    let n = core.n;
    if c.continuous {
        return g.fail(i, "charts that run together with the solver (option 'continuous') are not supported in generated code.");
    }
    if let Some(w) = core.news() {
        return g.fail(i, &format!("{w} in charts: this is not supported in generated code."));
    }
    // Everything that is code, and what it asks for.
    let mut all = vec![];
    for w in &core.ways {
        [&w.test, &w.act, &w.then].into_iter().for_each(|k| uses(k, &mut all));
    }
    for a in &core.acts {
        [&a.entry, &a.during, &a.exit].into_iter().for_each(|k| uses(k, &mut all));
        a.on.iter().for_each(|(a, b)| all.extend([a.clone(), b.clone()]));
    }
    core.funcs.iter().for_each(|k| uses(k, &mut all));
    let sends = all.iter().any(|k| asked(k, "send").iter().any(|e| c.data[*e].scope != Scope::EventOut));
    let moving = all.iter().any(|k| !asked(k, "call").is_empty());
    let name = g.name[i].clone();
    let s = Rc::new(Maker { core: core.clone(), c: name.clone(), m: g.m.clone(), place: RefCell::new(vec![None; c.data.len()]), names: Default::default(), old: Default::default(), used: Default::default(), done: Default::default(), doing: Default::default(), inside: Cell::new(false), sent: Cell::new(false), moving });
    let ins = g.s.nodes[i].ins.clone();
    let mut t = Tr::new(g, i, true, false);
    t.host = Some(Rc::new(Host_(s.clone())));

    // Data: inputs are read where they are if they have the right type.
    let (mut reset, mut load, mut wakes) = (String::new(), String::new(), String::new());
    for (d, x) in c.data.iter().enumerate() {
        let func = x.owner.is_some_and(|o| c.states[o].kind.func());
        if x.scope == Scope::Input && !func {
            let Some(j) = k.inputs.iter().position(|q| *q == d) else { return t.error(&format!("the input '{}' is not one of the chart.", x.name)) };
            let ty = t.g.s.ty[ins[j]].clone();
            let sh = &core.shapes[d];
            let want = Ty { dims: sh.dims.clone().unwrap_or(ty.dims.clone()), class: sh.class.unwrap_or(ty.class), fix: None, ..ty.clone() };
            if want.numel() == ty.numel() && want.class == ty.class {
                s.place.borrow_mut()[d] = Some((t.g.at[ins[j]].clone(), want));
                continue;
            }
            let at = s.keep(&mut t, &x.name, &want);
            let v = t.signal(ins[j])?;
            let v = t.shape(&v, &want, Some(c.c), &x.name)?;
            t.store(&at, &want, &v)?;
            // Nothing is rounded in silence.
            let q = want.numel();
            if ty.numel() == q && !(ty.class == Class::Single && want.class == Class::Double) {
                let (a, b) = (t.g.read(ins[j], "i"), Named { name: at.clone(), n: q }.at("i"));
                t.say(&looped(q, "i", &format!("if ({a} != (real_T){b}) {{\nrt_fail(\"The input '{}' has the type {}, but its signal does not fit into it.\");\n}}\n", quiet(&x.name), want.class.name())));
            }
            s.place.borrow_mut()[d] = Some((at, want));
            continue;
        }
        if x.scope == Scope::Input && core.shapes[d].class.is_none() {
            continue;
        }
        let ty = Ty::of(&core.first[d])?;
        let ty = match &core.shapes[d].dims { Some(q) if ty.bus.is_none() => Ty { dims: q.clone(), ..ty }, _ => ty };
        // Two states may have data of the same name.
        let own = x.owner.map_or(x.name.clone(), |o| format!("{}_{}", c.states[o].name, x.name));
        let at = s.keep(&mut t, &own, &ty);
        if ty.bus.is_some() {
            return t.error(&format!("the structure '{}' in a chart is not supported in generated code.", x.name));
        }
        let v = core.first[d].tensor()?;
        if v.im.is_some() {
            return t.error(&format!("the chart data '{}' are complex.", x.name));
        }
        let p = if x.scope.event() { Named { name: "0.0".into(), n: 1 } } else { t.g.typed(i, &own, &v.re, ty.class) };
        let set = looped(ty.numel(), "i", &format!("{} = {};\n", Named { name: at.clone(), n: ty.numel() }.at("i"), p.at("i")));
        if x.scope == Scope::Temp && !func {
            wakes += &set;
        }
        reset += &set;
        s.place.borrow_mut()[d] = Some((at, ty));
    }
    load += &t.finish();

    // The pieces, and functions that find them by number.
    let path = |k: usize| c.path(k);
    let title = quiet(&t.g.s.nodes[i].path);
    let of = |k: Option<usize>| k.map_or("start".into(), path);
    let mut switches: Vec<String> = vec![];
    let mut case: [Vec<String>; 7] = Default::default();
    // What belongs to functions waits until calls have told the types of their inputs.
    let owner = |w: usize| {
        let tr = &c.trans[w];
        [tr.parent, tr.from.and_then(|f| c.states[f].parent), c.states[tr.to].parent].into_iter().flatten().find(|p| c.states[*p].kind.func())
    };
    circle(&core, &owner).map_or(Ok(()), |f| t.error(&format!("the function '{}' calls itself; recursion is not supported in generated code.", c.states[f].name)))?;
    let mut left: Vec<usize> = (0..core.ways.len()).filter(|w| owner(*w).is_some()).collect();
    let mut ready: Vec<usize> = (0..core.ways.len()).filter(|w| owner(*w).is_none()).collect();
    for (q, a) in core.acts.iter().enumerate() {
        let p = path(q);
        for (j, k, what) in [(3, &a.entry, "entry"), (4, &a.during, "during"), (5, &a.exit, "exit")] {
            if let Some(k) = k {
                let f = s.piece(&mut t, k, &format!("{what}_{p}"), &format!("{} action of the state {p} in '{title}'", capital(what)), &[])?.name;
                case[j].push(format!("case {q}: /* {} */\n{f}();\nbreak;\n", quiet(&p)));
            }
        }
        if !a.on.is_empty() {
            let mut b = String::new();
            for (z, (e, f)) in a.on.iter().enumerate() {
                let e = s.holds(&mut t, e, &format!("on_{p}_{}", z + 1), &format!("An event of the state {p} in '{title}'"))?;
                let f = s.piece(&mut t, f, &format!("do_{p}_{}", z + 1), &format!("What the state {p} in '{title}' does then"), &[])?.name;
                let last = z + 1 == a.on.len();
                b += &format!("{at} = state;\nif ({e}) {{\n{at} = state;\n{f}();\n{}}}\n", if sends && !last { format!("if (!{on}[state]) {{\nreturn;\n}}\n", on = s.at("on")) } else { String::new() }, at = s.at("at"));
            }
            case[6].push(format!("case {q}: /* {} */\n{b}break;\n", quiet(&p)));
        }
    }
    loop {
        for w in ready {
            let (tr, x) = (&c.trans[w], &core.ways[w]);
            let line = format!("{} -> {}", of(tr.from), path(tr.to));
            s.inside.set(owner(w).is_some());
            if let Some(k) = &x.test {
                let e = s.holds(&mut t, k, &format!("test_{}", w + 1), &format!("Condition of {line} in '{title}'"))?;
                case[0].push(format!("case {w}: /* {} */\nreturn {e};\n", quiet(&line)));
            }
            for (j, k, what) in [(1, &x.act, "act"), (2, &x.then, "then")] {
                if let Some(k) = k {
                    let f = s.piece(&mut t, k, &format!("{what}_{}", w + 1), &format!("{} of {line} in '{title}'", if j == 1 { "Condition action" } else { "Transition action" }), &[])?.name;
                    case[j].push(format!("case {w}: /* {} */\n{f}();\nbreak;\n", quiet(&line)));
                }
            }
        }
        // Functions that nothing calls are left out.
        (ready, left) = left.into_iter().partition(|w| s.done.borrow().contains_key(&owner(*w).unwrap()));
        if ready.is_empty() {
            break;
        }
    }
    s.inside.set(false);
    // Code that is never reached is left out, and what it sends.
    let sends = s.sent.get();
    let has: Vec<bool> = case.iter().map(|c| !c.is_empty()).collect();
    for (j, (f, note, arg)) in [("test", "Whether a transition may be taken", "way"), ("act", "Condition actions", "way"), ("then", "Transition actions", "way"), ("entry", "Entry actions", "state"), ("during", "During actions", "state"), ("exit", "Exit actions", "state"), ("on", "Actions on events", "state")].iter().enumerate() {
        if has[j] {
            let b = case[j].concat();
            // With events, an action tells whether its place is still active.
            let tells = sends && j < 6;
            let b = if tells { b.replace("();\nbreak;\n", &format!("();\nreturn {name}_alive();\n")) } else { b };
            let note = if tells && j > 0 { format!("{note}. Returns 0 if what they belong to is no longer active.") } else { note.to_string() };
            switches.push(if j == 0 || tells { format!("/* {note} */\nstatic boolean_T {name}_{f}(int_T {arg})\n{{\nswitch ({arg}) {{\n{b}default:\nreturn 1;\n}}\n}}\n") } else { format!("/* {note} */\nstatic void {name}_{f}(int_T {arg})\n{{\nswitch ({arg}) {{\n{b}default:\nbreak;\n}}\n}}\n") });
        }
    }
    t.reset.clear();
    let size = s.longest();
    let old = s.old.borrow().clone();
    let used = s.used.borrow().clone();
    let events = !used.is_empty();
    drop(t);

    // Tables. Groups of transitions: those leaving each state, those from its inside, and the default ones.
    let groups: Vec<&Vec<usize>> = core.outer.iter().chain(&core.inner).chain(&core.default).collect();
    let mut start = vec![0i64];
    groups.iter().for_each(|v| start.push(start[start.len() - 1] + v.len() as i64));
    let states = core.kids.iter().any(|k| !k.is_empty());
    let up = list("up", (0..n).map(|q| core.up[q].unwrap_or(n) as i64));
    let mut kid = vec![0i64];
    core.kids.iter().for_each(|v| kid.push(kid[kid.len() - 1] + v.len() as i64));
    let kids = list("kids", core.kids.iter().flatten().map(|v| *v as i64)) + &list("first", kid);
    let parallel: Vec<bool> = (0..=n).map(|p| core.parallel(p)).collect();
    let both = parallel.iter().zip(&core.kids).any(|(p, k)| *p && !k.is_empty());
    let history = states && core.history.iter().zip(&parallel).any(|(h, p)| *h && !p);
    let target = |w: usize| {
        let to = c.trans[w].to;
        if c.states[to].kind == Kind::History { core.over(to).unwrap() } else { to }
    };
    let m = g.m.clone();
    let dw = |s: &str| format!("{m}_DW.{name}_{s}");
    let (at, on, now) = (dw("at"), dw("on"), format!("{m}_M.t"));
    let guard = |k: u8, w: &str| if sends { format!("{} = {k};\n{} = {w};\n", dw("guard"), dw("guard_at")) } else { String::new() };
    let alive = |then: &str| if sends { format!("if (!{name}_alive()) {{\n{then}}}\n") } else { String::new() };
    // An action, for the place `w`, guarded by `k` and `h`.
    let call = |j: usize, f: &str, arg: &str, w: &str, k: u8, h: &str, stop: &str| if has[j] { format!("{at} = {w};\n{}{}", guard(k, h), if sends { format!("if (!{name}_{f}({arg})) {{\n{stop}}}\n") } else { format!("{name}_{f}({arg});\n") }) } else { String::new() };
    let mut head = format!("/*\n * The chart '{title}'. Its parts have numbers:\n");
    for q in 0..n {
        head += &format!(" *   {q} {}{}\n", quiet(&path(q)), match c.states[q].kind { Kind::State => "", Kind::Junction => " (junction)", Kind::History => " (history)", Kind::Box => " (box)", _ => " (function)" });
    }
    head += &format!(" *   {n} the chart itself\n * Transitions leaving a state k are group k, those starting at its inside group k + {}, and its default ones group k + {}.\n */\n", n + 1, 2 * (n + 1));
    let mut protos = String::new();
    let mut fns: Vec<String> = vec![];
    let flows = !c.trans.is_empty();
    if flows {
        protos += &format!("static int_T {name}_flow(int_T group, int_T at, int_T *path, int_T *n);\n");
    }
    if has[2] && c.states.iter().any(|q| q.kind.func()) {
        protos += &format!("static {} {name}_then(int_T way);\n", if sends { "boolean_T" } else { "void" });
    }
    if states {
        protos += &format!("static void {name}_enter_inside(int_T p);\n");
    }
    if sends {
        protos += &format!("static void {name}_send(int_T event, int_T to);\nstatic boolean_T {name}_alive(void);\n");
        fns.push(format!("/* Whether the action that runs may go on after it sent an event */\nstatic boolean_T {name}_alive(void)\n{{\n{}const int_T i = {ga};\nif ({gd} == 0) {{\nreturn 1;\n}}\nif (i != {n} && !{on}[i]) {{\nreturn 0;\n}}\nif ({gd} == 2) {{\nfor (int_T k = first[i]; k < first[i + 1]; k++) {{\nif ({on}[kids[k]]) {{\nreturn 0;\n}}\n}}\n}}\nreturn 1;\n}}\n", kids, gd = dw("guard"), ga = dw("guard_at")));
    }
    if flows {
        let ways = list("ways", groups.iter().flat_map(|v| v.iter().map(|w| *w as i64)));
        let next = list("next", c.trans.iter().map(|t| if c.states[t.to].kind == Kind::Junction { t.to as i64 } else { -1 }));
        let funcs = c.states.iter().any(|s| s.kind.func());
        let test = if has[0] { format!("{at} = at;\nif (!{name}_test(w)) {{\ncontinue;\n}}\n") } else { String::new() };
        let kind = if sends && funcs && has[1] { flags("function", (0..=n).map(|q| q < n && c.states[q].kind.func())) } else { String::new() };
        let mut act = call(1, "act", "w", "at", 1, "at", "return 3;\n");
        if !kind.is_empty() {
            act = act.replace(&format!("{} = 1;", dw("guard")), &format!("{} = !function[at];", dw("guard")));
        }
        let looping = size == LONG;
        // The circle ends with an error, never with a wrong result.
        fns.push(format!("/*\n * Follow a group of transitions through junctions, stepping back from dead ends. Returns 0 if none can be taken,\n * 1 at a junction that leads nowhere, 2 at a state, and 3 if what it started from is gone.\n */\nstatic int_T {name}_flow(int_T group, int_T at, int_T *path, int_T *n)\n{{\n{ways}{}{next}{kind}int_T open[{size}], end[{size}], d = 0;\n{}open[0] = first[group];\nend[0] = first[group + 1];\n*n = 0;\n{}for (;;) {{\nint_T w;\nif (open[d] >= end[d]) {{\nif (d == 0) {{\nreturn 0;\n}}\nd--;\n(*n)--;\ncontinue;\n}}\nw = ways[open[d]++];\n{}{test}{act}path[(*n)++] = w;\nif (next[w] < 0) {{\nreturn 2;\n}}\nif (first[next[w]] == first[next[w] + 1]) {{\nreturn 1;\n}}\n{}d++;\nopen[d] = first[next[w]];\nend[d] = first[next[w] + 1];\n}}\n}}\n",
            list("first", start.iter().copied()),
            if looping { "uint32_T steps = 0;\n" } else { "" },
            if has[0] || has[1] { "" } else { "(void)at;\n" },
            if looping { "if (++steps > 5000000U) {\nrt_fail(\"Transitions between junctions never end.\");\nreturn 0;\n}\n" } else { "" },
            if looping { format!("if (d + 1 >= {size}) {{\nrt_fail(\"A way through junctions is too long for the generated code.\");\nreturn 0;\n}}\n") } else { String::new() }));
    }
    let then = |w: &str, k: u8, h: &str, stop: &str| if has[2] { format!("for (int_T k = 0; k < n; k++) {{\n{}}}\n", call(2, "then", "path[k]", w, k, h, stop)) } else { String::new() };
    if states {
        let depth = (0..n).map(|q| { let mut d = 1; let mut k = q; while let Some(p) = core.up[k] { k = p; d += 1; } d }).max().unwrap_or(1);
        let none = |p: usize| if p == n { "the chart".to_string() } else { format!("the state '{}'", path(p)) };
        // Entering.
        let entry = call(3, "entry", "i", "i", 1, "i", "return;\n");
        let count = if events { format!("memset({0}[i], 0, sizeof({0}[i]));\n", dw("counts")) } else { String::new() };
        let on_p = if sends { format!("if (p != {n} && !{on}[p]) {{\nreturn;\n}}\n") } else { String::new() };
        let par = flags("parallel", parallel.iter().copied());
        fns.push(format!("/* Enter the state i, then the n states of the list inside it, or what belongs there. */\nstatic void {name}_enter(int_T i, const int_T *down, int_T n)\n{{\n{up}{}{on}[i] = 1;\n{since}[i] = {now};\n{ticks}[i] = 0.0;\n{count}{child}[up[i]] = i;\n{entry}if (n == 0) {{\n{name}_enter_inside(i);\n}} else {}{{\n{name}_enter(down[0], down + 1, n - 1);\n}}\n}}\n",
            if both { format!("{kids}{par}") } else { String::new() },
            if both { format!("if (parallel[i]) {{\n{}}} else ", format!("const int_T p = i;\nfor (int_T k = first[p]; k < first[p + 1]; k++) {{\n{on_p}if (!{on}[kids[k]]) {{\n{name}_enter(kids[k], down + 1, kids[k] == down[0] ? n - 1 : 0);\n}}\n}}\n")) } else { String::new() },
            since = dw("since"), ticks = dw("ticks"), child = dw("child")));
        fns.push(format!("/* Enter the state \"to\", which lies inside of \"from\", with all states between them. */\nstatic void {name}_arrive(int_T from, int_T to)\n{{\n{up}{}int_T down[{depth}], n = 0;\nwhile (to != from) {{\nif (to == {n} || n == {depth}) {{\nrt_fail(\"A transition leads out of the state it belongs to.\");\nreturn;\n}}\nn++;\ndown[{depth} - n] = to;\nto = up[to];\n}}\nif (n == 0) {{\n{name}_enter_inside(from);\n}} else {}{{\n{name}_enter(down[{depth} - n], down + {depth} - n + 1, n - 1);\n}}\n}}\n",
            if both { format!("{kids}{par}") } else { String::new() },
            if both { format!("if (parallel[from]) {{\nconst int_T p = from, *next = down + {depth} - n;\nfor (int_T k = first[p]; k < first[p + 1]; k++) {{\n{on_p}if (!{on}[kids[k]]) {{\n{name}_enter(kids[k], next + 1, kids[k] == next[0] ? n - 1 : 0);\n}}\n}}\n}} else ") } else { String::new() }));
        let mut b = String::new();
        if history {
            b += &format!("if (history[p] && {0}[p] >= 0) {{\n{name}_enter({0}[p], NULL, 0);\nreturn;\n}}\n", dw("child"));
        }
        let starts = core.default[..].iter().any(|v| !v.is_empty());
        if starts {
            b += &format!("switch ({name}_flow(p + {}, p, path, &n)) {{\ncase 3:\nreturn;\ncase 2:\n{}{name}_arrive(p, target[path[n - 1]]);\nreturn;\ncase 1:\n{}break;\ndefault:\nbreak;\n}}\n", 2 * (n + 1), then("p", 2, "p", "return;\n"), then("p", 1, "p", "return;\n"));
        }
        if both {
            b += &format!("if (parallel[p]) {{\nfor (int_T k = first[p]; k < first[p + 1]; k++) {{\n{on_p}if (!{on}[kids[k]]) {{\n{name}_enter(kids[k], NULL, 0);\n}}\n}}\nreturn;\n}}\n");
        }
        let mut arms = String::new();
        for p in (0..=n).filter(|p| !parallel[*p]) {
            arms += &match core.kids[p][..] {
                [] => continue,
                [q] if core.default[p].is_empty() => format!("case {p}:\n{name}_enter({q}, NULL, 0);\nbreak;\n"),
                _ => format!("case {p}:\nrt_fail(\"No default transition leads into {}.\");\nbreak;\n", quiet(&none(p))),
            };
        }
        if !arms.is_empty() {
            b += &format!("switch (p) {{\n{arms}default:\nbreak;\n}}\n");
        }
        let mut tables = String::new();
        if both {
            tables += &format!("{kids}{par}");
        }
        if history {
            tables += &flags("history", (0..=n).map(|p| core.history[p] && !parallel[p]));
        }
        if starts {
            tables += &(list("target", (0..c.trans.len()).map(|w| target(w) as i64)) + &format!("int_T path[{size}], n;\n"));
        }
        fns.push(format!("/* Enter what the inside of a state, or the chart, begins with. */\nstatic void {name}_enter_inside(int_T p)\n{{\n{tables}{b}}}\n"));
        // Leaving.
        let off = match (has[5], sends) {
            (true, true) => format!("if ({on}[i]) {{\n{at} = i;\n{}if ({name}_exit(i)) {{\n{on}[i] = 0;\n}}\n}}\n", guard(1, "i")),
            (true, false) => format!("{at} = i;\n{name}_exit(i);\n{on}[i] = 0;\n"),
            _ => format!("{on}[i] = 0;\n"),
        };
        let moves = c.trans.iter().any(|t| t.from.is_some_and(|f| c.states[f].kind == Kind::State));
        if moves {
            fns.push(format!("/* Leave all states inside p, the last one first. */\nstatic void {name}_leave(int_T p)\n{{\n{kids}for (int_T k = first[p + 1] - 1; k >= first[p]; k--) {{\nconst int_T i = kids[k];\nif ({on}[i]) {{\n{name}_leave(i);\n{off}}}\n}}\n}}\n"));
            let holder = list("holder", (0..c.trans.len()).map(|w| if owner(w).is_some() { n } else { core.holder(w) } as i64));
            let many = size > 1;
            if many {
                fns.push(format!("/* The innermost state around both a and b */\nstatic int_T {name}_common(int_T a, int_T b)\n{{\n{up}for (;;) {{\nint_T i = b;\nwhile (i != a && i != {n}) {{\ni = up[i];\n}}\nif (i == a) {{\nreturn a;\n}}\na = up[a];\n}}\n}}\n"));
            }
            fns.push(format!("/* Try a group of transitions. Returns 1 if a state was left or the source is gone. */\nstatic boolean_T {name}_take(int_T group, int_T at)\n{{\n{holder}{}int_T path[{size}], n, within;\nswitch ({name}_flow(group, at, path, &n)) {{\ncase 0:\nreturn 0;\ncase 1:\n{}return 0;\ncase 3:\nreturn 1;\ndefault:\nbreak;\n}}\nwithin = holder[path[0]];\n{}{name}_leave(within);\n{}{}{name}_arrive(within, target[path[n - 1]]);\nreturn 1;\n}}\n",
                list("target", (0..c.trans.len()).map(|w| target(w) as i64)),
                then("at", 1, "at", "return 1;\n"),
                if many { format!("for (int_T k = 1; k < n; k++) {{\nwithin = {name}_common(within, holder[path[k]]);\n}}\n") } else { String::new() },
                then("at", 2, "within", "return 1;\n"),
                if sends { format!("{}{}", guard(2, "within"), alive("return 1;\n")) } else { String::new() }));
        }
        // One round of the active states.
        let take = |g: usize, any: bool, stop: &str| if any { format!("if ({name}_take(i{}, i){stop}) {{\nreturn;\n}}\n", if g > 0 { format!(" + {g}") } else { String::new() }) } else { String::new() };
        let gone = if sends { format!(" || !{on}[i]") } else { String::new() };
        let inner = core.inner.iter().any(|v| !v.is_empty());
        let onx = if has[6] { format!("{}{name}_on(i);\n{}", guard(1, "i"), if sends { format!("if (!{on}[i]) {{\nreturn;\n}}\n") } else { String::new() }) } else { String::new() };
        let up_on = if sends { format!("p != {n} && !{on}[p]") } else { String::new() };
        protos += &format!("static void {name}_inside(int_T p);\n");
        fns.push(format!("/* One round of an active state */\nstatic void {name}_state(int_T i)\n{{\n{}{}{onx}{}{name}_inside(i);\n}}\n", take(0, moves, ""), call(4, "during", "i", "i", 1, "i", "return;\n"), take(n + 1, inner, &gone)));
        fns.push(format!("/* Let the active states inside p act. */\nstatic void {name}_inside(int_T p)\n{{\n{kids}{}for (int_T k = first[p]; k < first[p + 1]; k++) {{\n{}if ({on}[kids[k]]) {{\n{name}_state(kids[k]);\n{}}}\n}}\n}}\n", if both { par.clone() } else { String::new() }, if sends { format!("if ({up_on}) {{\nreturn;\n}}\n") } else { String::new() }, if both { "if (!parallel[p]) {\nbreak;\n}\n" } else { "break;\n" }));
    }
    // A chart without states is a flow chart that runs every time.
    let whole = if states { String::new() } else {
        let e = if core.default[n].is_empty() { String::new() } else if has[2] {
            format!("int_T path[{size}], n;\nif ({name}_flow({}, {n}, path, &n) == 1) {{\n{}}}\n", 3 * n + 2, then(&n.to_string(), 0, "0", ""))
        } else { format!("int_T path[{size}], n;\n(void){name}_flow({}, {n}, path, &n);\n", 3 * n + 2) };
        if sends { return g.fail(i, "events inside of a chart without states are not supported in generated code."); }
        e
    };
    let tally = |on_: &str| used.iter().enumerate().map(|(k, e)| format!("if (event == {e}) {{\n{}[i][{k}] += 1.0;\n}}\n", dw("counts"))).collect::<String>().replace("[i]", on_);
    if sends {
        let within = if events { format!("for (int_T i = 0; i <= {n}; i++) {{\nif (i == {n} || {on}[i]) {{\nint_T k = i;\nwhile (k != to && k != {n}) {{\nk = up[k];\n}}\nif (k == to) {{\n{}}}\n}}\n}}\n", tally("[i]")) } else { String::new() };
        let keep = [("event", dw("event")), ("at", at.clone()), ("guard", dw("guard")), ("guard_at", dw("guard_at"))];
        fns.push(format!("/* Send an event to a state, or to the whole chart; it is handled at once. */\nstatic void {name}_send(int_T event, int_T to)\n{{\n{}{}if ({level} >= 60) {{\nrt_fail(\"An event is sent again and again without end.\");\nreturn;\n}}\n{level}++;\n{} = event;\n{within}if (to == {n}) {{\n{name}_inside(to);\n}} else if ({on}[to]) {{\n{name}_state(to);\n}}\n{level}--;\n{}}}\n",
            if events { up.clone() } else { String::new() },
            keep.iter().map(|(a, b)| format!("const int_T old_{a} = {b};\n")).collect::<String>(),
            dw("event"),
            keep.iter().map(|(a, b)| format!("{b} = old_{a};\n")).collect::<String>(), level = dw("level")));
    }
    let tick = format!("for (int_T i = 0; i <= {n}; i++) {{\nif (i == {n} || {on}[i]) {{\n{}[i] += 1.0;\n{}}}\n}}\n", dw("ticks"), tally("[i]"));
    let go = if states { format!("if ({0}) {{\n{name}_inside({n});\n}} else {{\n{0} = 1;\n{name}_enter_inside({n});\n}}\n", dw("begun")) } else { format!("{} = 1;\n", dw("begun")) };
    fns.push(format!("/* Wake the chart up, for an event or, with -1, for none. */\nstatic void {name}_wake(int_T event)\n{{\n{}{tick}{} = event;\n{go}{}{} = {now};\n}}\n", if whole.is_empty() { wakes.clone() } else { whole.split_once(";\n").unwrap().0.to_string() + ";\n" + &wakes }, dw("event"), if whole.is_empty() { "" } else { whole.split_once(";\n").unwrap().1 }, dw("woke")));

    // Memory.
    let mut add = |n: &str, d: String| {
        g.unique(&format!("{name}_{n}"));
        g.dw.push(d);
    };
    let wide = n.max(2);
    add("on", format!("boolean_T {name}_on[{wide}]; /* which states are active */"));
    add("child", format!("int_T {name}_child[{}]; /* the state inside each one that was active last */", n + 2));
    add("since", format!("real_T {name}_since[{}]; /* when each one was entered */", n + 2));
    add("ticks", format!("real_T {name}_ticks[{}]; /* wake-ups since then */", n + 2));
    if events {
        add("counts", format!("real_T {name}_counts[{}][{}]; /* events since then */", n + 1, used.len()));
    }
    add("woke", format!("real_T {name}_woke; /* time of the last wake-up */"));
    add("begun", format!("boolean_T {name}_begun;"));
    add("event", format!("int_T {name}_event; /* the event being handled, or -1 */"));
    add("at", format!("int_T {name}_at; /* the state that times are counted for */"));
    if sends {
        add("level", format!("int_T {name}_level; /* events sent while handling others */"));
        add("guard", format!("int_T {name}_guard; /* what must stay active for the action to go on */"));
        add("guard_at", format!("int_T {name}_guard_at;"));
    }
    reset += &format!("memset({on}, 0, sizeof({on}));\nmemset({0}, 0, sizeof({0}));\n", dw("ticks"));
    reset += &format!("for (int_T i = 0; i <= {n}; i++) {{\n{}[i] = -1;\n{}[i] = (real_T)NAN;\n}}\n", dw("child"), dw("since"));
    if events {
        reset += &format!("memset({0}, 0, sizeof({0}));\n", dw("counts"));
    }
    reset += &format!("{} = -(real_T)INFINITY;\n{} = 0;\n{} = -1;\n", dw("woke"), dw("begun"), dw("event"));
    if sends {
        reset += &format!("{} = 0;\n", dw("level"));
    }

    // The step.
    let mut o = format!("if (isnan({0}[{n}])) {{\n{0}[{n}] = {now};\n{1} = {now};\n}}\n{load}", dw("since"), dw("woke"));
    for d in &k.outs {
        let x = &c.data[*d];
        if x.scope == Scope::EventOut && !x.init.ends_with("either") {
            o += &format!("{} = 0.0;\n", s.data(*d).unwrap().0);
        }
    }
    if !old.is_empty() {
        let first = g.mem(i, "seen", 1, "boolean_T").name;
        reset += &format!("{first} = 0;\n");
        let (mut a, mut b, mut z) = (String::new(), String::new(), String::new());
        for (d, (x, y), ty) in &old {
            let q = ty.numel();
            let e = |n: &str| Named { name: n.into(), n: q }.at("i");
            let from = s.data(*d).unwrap().0;
            a += &looped(q, "i", &format!("{} = {};\n", e(x), e(y)));
            b += &looped(q, "i", &format!("{} = {};\n", e(y), e(&from)));
            z += &looped(q, "i", &format!("{} = {};\n", e(x), e(y)));
        }
        o += &format!("{a}{b}if (!{first}) {{\n{z}{first} = 1;\n}}\n");
    }
    let wake = |e: &str| format!("{name}_wake({e});\n");
    let start = if c.initialize { format!("if (!{}) {{\n{}}}\n", dw("begun"), wake("-1")) } else { String::new() };
    if k.events.is_empty() {
        o += &(start + &wake("-1"));
    } else {
        let m = k.events.len();
        let last = g.mem(i, "last", m.max(2), "real_T").name;
        let known = g.mem(i, "known", 1, "boolean_T").name;
        reset += &format!("{known} = 0;\n");
        let port = k.inputs.len();
        if !c.ports && g.un(i, port) != 1 && g.un(i, port) != m {
            return g.fail(i, &format!("the trigger port needs a vector with {m} elements, one for each input event."));
        }
        let mut b = format!("boolean_T hit[{m}];\n");
        for (q, d) in k.events.iter().enumerate() {
            let v = if c.ports { g.u(i, port + q, "0") } else { g.u(i, port, &q.to_string()) };
            let e = match c.data[*d].init.as_str() {
                "call" => format!("{v} != 0.0"),
                e => {
                    let e = g.edge(Edge::new(e), &format!("{last}[{q}]"), &v);
                    format!("{known} && {e}")
                }
            };
            b += &format!("hit[{q}] = {e}; /* {} */\n{last}[{q}] = {v};\n", quiet(&c.data[*d].name));
        }
        b += &format!("{known} = 1;\n");
        let calls = k.events.iter().all(|d| c.data[*d].init == "call");
        let each: String = k.events.iter().enumerate().map(|(q, d)| format!("if (hit[{q}]) {{\n{}}}\n", wake(&d.to_string()))).collect();
        if c.ports && !c.initialize && !calls {
            let any: Vec<String> = (0..m).map(|q| format!("hit[{q}]")).collect();
            b += &format!("if (!{} && !({})) {{\n{}}} else {{\n{each}}}\n", dw("begun"), any.join(" || "), wake("-1"));
        } else {
            b += &(start + &each);
        }
        o += &format!("{{\n{b}}}\n");
    }
    for (q, d) in k.outs.iter().enumerate() {
        let x = &c.data[*d];
        let (from, ty) = s.data(*d).unwrap();
        if let Some(a) = x.active {
            o += &format!("{from} = {on}[{a}];\n");
        }
        let to = if g.s.ty[i].bus.is_some() { g.part(i, q) } else { Named { name: g.at[i].clone(), n: g.len(i) } };
        let want = match &g.s.ty[i].bus { Some(b) => b[q].1.class, None => g.s.ty[i].class };
        if want != ty.class || to.n != ty.numel() || g.s.nodes[i].fit.as_ref().is_some_and(|f| f.fix.is_some()) {
            return g.fail(i, &format!("the output '{}' has another type in the diagram than in the chart ({} and {}).", x.name, want.name(), ctype(ty.class)));
        }
        o += &looped(to.n, "i", &format!("{} = {};\n", to.at("i"), Named { name: from, n: to.n }.at("i")));
    }
    // Prototypes come before the pieces, everything else behind them.
    let pieces: Vec<String> = switches.into_iter().chain(fns).collect();
    let from = g.fns.iter().position(|f| f.contains(&format!("{name}_"))).unwrap_or(g.fns.len());
    g.fns.insert(from, head + &protos);
    g.fns.extend(pieces);
    Ok(program::Code { reset, major: o, ..Default::default() })
}
