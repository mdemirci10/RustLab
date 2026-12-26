//! System objects in generated code. The object is made and set up here; what its step changes
//! goes into a structure that the block keeps, and its methods become functions of that.
use crate::ast::*;
use crate::classes::ClassDef;
use crate::interp::{function_from, FileCtx, Interp, UserFunc};
use crate::value::*;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

fn fail<T>(m: String) -> R<T> {
    err_id("RTW:codegen:Unsupported", m)
}
struct Object<'a> {
    cls: &'a ClassDef,
    /// Properties as they are after the setup.
    values: BTreeMap<Rc<str>, Value>,
    /// Properties that methods change after it.
    moving: BTreeSet<Rc<str>>,
    /// Methods that change the object.
    changing: BTreeSet<Rc<str>>,
}
/// A method being rewritten: the name of its object, and whether it hands the object back.
struct Place<'a> {
    me: Option<&'a str>,
    changes: bool,
}
fn name_of(e: &Expr) -> Option<&Rc<str>> {
    match e {
        Expr::Ident(n) => Some(n),
        Expr::Paren(e) => name_of(e),
        _ => None,
    }
}
fn own(m: &str) -> Rc<str> {
    format!("{m}_").into()
}
impl Object<'_> {
    fn method(&self, n: &str) -> bool {
        self.cls.methods.get(n).is_some_and(|m| !m.func.ctx.lib)
    }
    /// The method that an expression calls on the object, and its other arguments.
    fn called<'e>(&self, e: &'e Expr, me: Option<&str>) -> Option<(&'e Rc<str>, bool, &'e [Expr])> {
        let mine = |e: &Expr| name_of(e).is_some_and(|n| Some(&**n) == me || **n == *self.cls.name);
        let (f, a): (&Expr, &[Expr]) = match e {
            Expr::Paren(e) => return self.called(e, me),
            Expr::Index(f, a) => (f, a),
            f => (f, &[]),
        };
        match f {
            Expr::Field(o, m) if mine(o) && self.method(m) => Some((m, self.cls.methods[m].is_static, a)),
            Expr::Ident(m) if self.method(m) && !self.cls.methods[m].is_static && a.first().and_then(name_of).is_some_and(|n| Some(&**n) == me) => Some((m, false, &a[1..])),
            _ => None,
        }
    }
    /// Go through a method: what it calls, and whether it changes the object.
    fn look(&mut self, m: &Rc<str>, seen: &mut BTreeSet<Rc<str>>) -> bool {
        if !seen.insert(m.clone()) {
            return false;
        }
        let f = self.cls.methods[m].func.clone();
        let me = (!self.cls.methods[m].is_static).then(|| f.def.params.first().cloned()).flatten();
        let mut calls = vec![];
        let mut set = vec![];
        statements(&f.def.body, &mut |e| {
            if let Some(c) = self.called(e, me.as_deref()) {
                calls.push(c.0.clone());
            }
        }, &mut |l| {
            if let LValue::Var(n, a) | LValue::List(n, a) = l {
                if Some(&**n) == me.as_deref() {
                    if let Some(Accessor::Field(p)) = a.first() {
                        set.push(p.clone());
                    }
                }
            }
        });
        let mut change = !set.is_empty();
        self.moving.extend(set);
        for c in calls {
            change |= self.look(&c, seen) || self.changing.contains(&c);
        }
        // Methods that call each other need another round.
        change && self.changing.insert(m.clone()) || change
    }
    fn list(&self, a: &[Expr], p: &Place) -> R<Vec<Expr>> {
        a.iter().map(|e| self.expr(e, p)).collect()
    }
    fn call(&self, (m, fixed, a): (&Rc<str>, bool, &[Expr]), p: &Place) -> R<Expr> {
        let mut a = self.list(a, p)?;
        if let (false, Some(me)) = (fixed, p.me) {
            a.insert(0, Expr::Ident(me.into()));
        }
        Ok(Expr::Index(Box::new(Expr::Ident(own(m))), a))
    }
    fn expr(&self, e: &Expr, p: &Place) -> R<Expr> {
        let b = |e: &Expr| self.expr(e, p).map(Box::new);
        let rows = |r: &[Vec<Expr>]| r.iter().map(|r| self.list(r, p)).collect::<R<Vec<_>>>();
        if let Some(c) = self.called(e, p.me) {
            if self.changing.contains(c.0) {
                return fail(format!("the method '{}' changes the object and is called inside an expression. Call it in a statement of its own.", c.0));
            }
            return self.call(c, p);
        }
        Ok(match e {
            Expr::Num(v, t) => Expr::Num(v.clone(), t.clone()),
            Expr::Str(v, t, q) => Expr::Str(v.clone(), t.clone(), *q),
            Expr::Ident(n) if Some(&**n) == p.me => return fail("the object is used as a whole. Only its properties and methods are supported in generated code.".into()),
            Expr::Ident(n) if &**n == "nargout" && p.changes => Expr::Paren(Box::new(Expr::Binary(BinOp::Sub, Box::new(Expr::Ident(n.clone())), Box::new(Expr::Num(Value::from(1.0), "1".into()))))),
            Expr::Ident(n) => Expr::Ident(n.clone()),
            Expr::Colon => Expr::Colon,
            Expr::End => Expr::End,
            Expr::Neg(e) => Expr::Neg(b(e)?),
            Expr::Plus(e) => Expr::Plus(b(e)?),
            Expr::Not(e) => Expr::Not(b(e)?),
            Expr::Transpose(e, c) => Expr::Transpose(b(e)?, *c),
            Expr::Binary(o, x, y) => Expr::Binary(*o, b(x)?, b(y)?),
            Expr::AndAnd(x, y) => Expr::AndAnd(b(x)?, b(y)?),
            Expr::OrOr(x, y) => Expr::OrOr(b(x)?, b(y)?),
            Expr::Range(x, s, y) => Expr::Range(b(x)?, s.as_ref().map(|s| b(s)).transpose()?, b(y)?),
            Expr::Index(f, a) => Expr::Index(b(f)?, self.list(a, p)?),
            Expr::Brace(f, a) => Expr::Brace(b(f)?, self.list(a, p)?),
            Expr::Field(o, n) => match name_of(o) {
                Some(o) if Some(&**o) == p.me || (**o == *self.cls.name && self.values.contains_key(n)) => {
                    if self.moving.contains(n) {
                        Expr::Field(Box::new(Expr::Ident(o.clone())), n.clone())
                    } else {
                        match self.values.get(n) {
                            Some(v) => Expr::Num(v.clone(), n.to_string()),
                            None => return fail(format!("'{n}' is a dependent property, or none of the class '{}'; this is not supported in generated code.", self.cls.name)),
                        }
                    }
                }
                _ => Expr::Field(b(o)?, n.clone()),
            },
            Expr::DynField(o, n) => Expr::DynField(b(o)?, b(n)?),
            Expr::Matrix(r) => Expr::Matrix(rows(r)?),
            Expr::Cell(r) => Expr::Cell(rows(r)?),
            Expr::Anon(a, e) => Expr::Anon(a.clone(), Rc::new(self.expr(e, p)?)),
            Expr::Handle(n) => Expr::Handle(n.clone()),
            Expr::Paren(e) => Expr::Paren(b(e)?),
            Expr::Super(..) => return fail("calls of methods of a superclass are not supported in generated code.".into()),
        })
    }
    fn target(&self, l: &LValue, p: &Place) -> R<LValue> {
        let steps = |a: &[Accessor]| {
            a.iter().map(|a| Ok(match a {
                Accessor::Paren(v) => Accessor::Paren(self.list(v, p)?),
                Accessor::Brace(v) => Accessor::Brace(self.list(v, p)?),
                Accessor::Field(n) => Accessor::Field(n.clone()),
                Accessor::Dyn(e) => Accessor::Dyn(self.expr(e, p)?),
            })).collect::<R<Vec<_>>>()
        };
        Ok(match l {
            LValue::Ignore => LValue::Ignore,
            LValue::Var(n, a) | LValue::List(n, a) => {
                if Some(&**n) == p.me {
                    match a.first() {
                        Some(Accessor::Field(f)) if !self.values.contains_key(f) => return fail(format!("'{f}' is a dependent property, or none of the class '{}'; this is not supported in generated code.", self.cls.name)),
                        Some(Accessor::Field(_)) => {}
                        _ => return fail("the variable of the object gets another value.".into()),
                    }
                }
                // A property of the object is always one target.
                let one = Some(&**n) == p.me && !a.iter().any(|a| matches!(a, Accessor::Brace(_)));
                if one || matches!(l, LValue::Var(..)) { LValue::Var(n.clone(), steps(a)?) } else { LValue::List(n.clone(), steps(a)?) }
            }
        })
    }
    fn block(&self, s: &[Stmt], p: &Place) -> R<Block> {
        let part = |b: &Block| self.block(b, p);
        // Calls that change the object give it back first.
        let changing = |e: &Expr| match self.called(e, p.me).filter(|c| self.changing.contains(c.0)) {
            Some(c) => self.call(c, p).map(Some),
            None => Ok(None),
        };
        let me = || LValue::Var(p.me.unwrap_or("").into(), vec![]);
        s.iter().map(|s| {
            let kind = match &s.kind {
                StmtKind::Expr(e, q) => match changing(e)? {
                    Some(c) => StmtKind::Assign(vec![me()], c, *q),
                    None => StmtKind::Expr(self.expr(e, p)?, *q),
                },
                StmtKind::Assign(l, e, q) => {
                    let mut l = l.iter().map(|l| self.target(l, p)).collect::<R<Vec<_>>>()?;
                    let e = match changing(e)? {
                        Some(c) => {
                            l.insert(0, me());
                            c
                        }
                        None => self.expr(e, p)?,
                    };
                    StmtKind::Assign(l, e, *q)
                }
                StmtKind::If(a, o) => StmtKind::If(a.iter().map(|(e, b)| Ok((self.expr(e, p)?, part(b)?))).collect::<R<_>>()?, o.as_ref().map(part).transpose()?),
                StmtKind::While(e, b) => StmtKind::While(self.expr(e, p)?, part(b)?),
                StmtKind::For(l, e, b) => StmtKind::For(self.target(l, p)?, self.expr(e, p)?, part(b)?),
                StmtKind::Switch(e, a, o) => StmtKind::Switch(self.expr(e, p)?, a.iter().map(|(e, b)| Ok((self.expr(e, p)?, part(b)?))).collect::<R<_>>()?, o.as_ref().map(part).transpose()?),
                StmtKind::Try(a, n, b) => StmtKind::Try(part(a)?, n.clone(), part(b)?),
                StmtKind::Global(n) => StmtKind::Global(n.clone()),
                StmtKind::Persistent(v) => StmtKind::Persistent(v.iter().map(|(n, e)| Ok((n.clone(), e.as_ref().map(|e| self.expr(e, p)).transpose()?))).collect::<R<_>>()?),
                StmtKind::Command(n, a, q) => StmtKind::Command(n.clone(), a.clone(), *q),
                StmtKind::Break => StmtKind::Break,
                StmtKind::Continue => StmtKind::Continue,
                StmtKind::Return => StmtKind::Return,
            };
            Ok(Stmt { line: s.line, kind })
        }).collect()
    }
}
/// Visit all expressions and targets of a program.
fn statements(b: &[Stmt], f: &mut dyn FnMut(&Expr), t: &mut dyn FnMut(&LValue)) {
    fn inside(l: &LValue, f: &mut dyn FnMut(&Expr)) {
        if let LValue::Var(_, a) | LValue::List(_, a) = l {
            for a in a {
                match a {
                    Accessor::Paren(v) | Accessor::Brace(v) => v.iter().for_each(|e| expressions(e, f)),
                    Accessor::Dyn(e) => expressions(e, f),
                    Accessor::Field(_) => {}
                }
            }
        }
    }
    for s in b {
        match &s.kind {
            StmtKind::Expr(e, _) => expressions(e, f),
            StmtKind::Assign(l, e, _) => {
                expressions(e, f);
                for l in l {
                    inside(l, f);
                    t(l);
                }
            }
            StmtKind::If(a, o) => {
                a.iter().for_each(|(e, b)| {
                    expressions(e, f);
                    statements(b, f, t);
                });
                o.iter().for_each(|b| statements(b, f, t));
            }
            StmtKind::While(e, b) => {
                expressions(e, f);
                statements(b, f, t);
            }
            StmtKind::For(l, e, b) => {
                expressions(e, f);
                inside(l, f);
                t(l);
                statements(b, f, t);
            }
            StmtKind::Switch(e, a, o) => {
                expressions(e, f);
                a.iter().for_each(|(e, b)| {
                    expressions(e, f);
                    statements(b, f, t);
                });
                o.iter().for_each(|b| statements(b, f, t));
            }
            StmtKind::Try(a, _, b) => {
                statements(a, f, t);
                statements(b, f, t);
            }
            StmtKind::Persistent(v) => v.iter().filter_map(|v| v.1.as_ref()).for_each(|e| expressions(e, f)),
            _ => {}
        }
    }
}
fn expressions(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    let mut all = |v: &[&Expr]| v.iter().for_each(|e| expressions(e, f));
    match e {
        Expr::Neg(e) | Expr::Plus(e) | Expr::Not(e) | Expr::Transpose(e, _) | Expr::Field(e, _) | Expr::Paren(e) => all(&[e]),
        Expr::Binary(_, a, b) | Expr::AndAnd(a, b) | Expr::OrOr(a, b) | Expr::DynField(a, b) | Expr::Range(a, None, b) => all(&[a, b]),
        Expr::Range(a, Some(s), b) => all(&[a, s, b]),
        Expr::Index(g, a) | Expr::Brace(g, a) => {
            all(&[g]);
            all(&a.iter().collect::<Vec<_>>());
        }
        Expr::Matrix(r) | Expr::Cell(r) => all(&r.iter().flatten().collect::<Vec<_>>()),
        Expr::Anon(_, e) => all(&[e]),
        _ => {}
    }
}
/// The step of a System object as a function that keeps its state: `[y1, ...] = f(u1, ...)`.
/// It has run once with the inputs `u`, so that the types of what it keeps are known.
pub(super) fn function(it: &mut Interp, class: &str, props: &Value, u: &[Value], outs: usize) -> R<Value> {
    let Some(cls) = it.class(class)? else { return fail(format!("there is no class '{class}'.")) };
    // Set it up, with zeros and with other inputs: only their sizes may matter.
    let make = function_from("function o = make_(c, p, varargin)\no = feval(c); for k = 1:2:numel(p), o.(p{k}) = p{k + 1}; end\nsetup(o, varargin{:});\nend")?;
    let other = u.iter().map(|v| match v {
        Value::Num(t) => {
            let mut t = (**t).clone();
            t.re.iter_mut().for_each(|v| *v = 1.0);
            Value::from(t)
        }
        v => v.clone(),
    });
    let mut kept: Vec<Vec<Value>> = vec![];
    for u in [u.to_vec(), other.collect()] {
        let a = [class.into(), props.clone()].into_iter().chain(u).collect();
        let Value::Obj(o) = it.call_value(&make, a, 1)?.remove(0) else { return fail(format!("'{class}' does not give an object.")) };
        kept.push((0..cls.props.len()).map(|k| o.slot(k)).collect());
    }
    let mut o = Object { cls: &cls, values: BTreeMap::new(), moving: BTreeSet::new(), changing: BTreeSet::new() };
    for (k, p) in cls.props.iter().enumerate().filter(|(_, p)| !p.dependent) {
        let v = if p.constant { it.call_value(&function_from(&format!("function v = constant_()\nv = {}.{};\nend", cls.name, p.name))?, vec![], 1)?.remove(0) } else { kept[0][k].clone() };
        if !p.constant && &*p.name != "Running_" && !it.call("isequaln", vec![kept[0][k].clone(), kept[1][k].clone()], 1)?[0].is_true()? {
            return fail(format!("setupImpl or resetImpl gives '{}' a value that depends on the values of the inputs, or on chance.", p.name));
        }
        o.values.insert(p.name.clone(), v);
    }
    if !o.method("stepImpl") {
        return fail(format!("the class '{class}' has no method stepImpl."));
    }
    let step: Rc<str> = "stepImpl".into();
    let mut seen = BTreeSet::new();
    loop {
        let before = o.changing.len();
        seen.clear();
        o.look(&step, &mut seen);
        if o.changing.len() == before {
            break;
        }
    }
    if let Some(p) = o.moving.iter().find(|p| !o.values.contains_key(*p)) {
        return fail(format!("'{p}' is a dependent property, or none of the class '{class}'; this is not supported in generated code."));
    }
    // The function around the step.
    let list = |p: &str, n: usize| (1..=n).map(|i| format!("{p}{i}")).collect::<Vec<_>>();
    let (args, y) = (list("u", u.len()).join(","), list("y", outs));
    let mut given = y.clone();
    if o.changing.contains(&step) {
        given.insert(0, "o".into());
    }
    let comma = if u.is_empty() { "" } else { "," };
    let head = if given.is_empty() { String::new() } else { format!("[{}] = ", given.join(",")) };
    let first = function_from(&format!("function [{}] = step_({args})\npersistent o\nif isempty(o), o = start_; end\n{head}stepImpl_(o{comma}{args});\nend", y.join(",")))?;
    let Value::Func(first) = first else { unreachable!() };
    let FuncValue::Named(_, Some(first)) = &*first else { unreachable!() };
    let mut state = StructArr::new();
    for p in &o.moving {
        let k = state.add_key(p);
        state.elems.data[0][k] = o.values[p].clone();
    }
    let state = if o.moving.is_empty() { Value::from(0.0) } else { Value::Struct(Rc::new(state)) };
    let ctx = Rc::new(FileCtx::default());
    let add = |def: FuncDef| {
        let f = Rc::new(UserFunc { def: Rc::new(def), ctx: ctx.clone(), persistent: Default::default(), env: None });
        ctx.funcs.borrow_mut().insert(f.def.name.clone(), f.clone());
        f
    };
    // Functions after the class in its file.
    for m in &seen {
        for (n, f) in cls.methods[m].func.ctx.funcs.borrow().iter() {
            ctx.funcs.borrow_mut().entry(n.clone()).or_insert(f.clone());
        }
    }
    for m in &seen {
        let (d, fixed) = (&cls.methods[m].func.def, cls.methods[m].is_static);
        if !d.checks.is_empty() || !d.nested.is_empty() {
            return fail(format!("the method '{m}' has an arguments block or nested functions."));
        }
        let me = if fixed { None } else { d.params.first() };
        let changes = o.changing.contains(m);
        let body = o.block(&d.body, &Place { me: me.map(|m| &**m), changes }).map_err(|e| MError::new(&e.id, format!("In the method '{m}': {}", e.msg)))?;
        let mut outs = d.outs.clone();
        if let (true, Some(me)) = (changes, me) {
            outs.insert(0, me.clone());
        }
        add(FuncDef { name: own(m), params: d.params.clone(), outs, body, ..Default::default() });
    }
    // `start_` stands for the state after the setup.
    let mut body = vec![];
    for s in &first.def.body {
        let kind = match &s.kind {
            StmtKind::Persistent(v) => StmtKind::Persistent(v.iter().map(|v| (v.0.clone(), None)).collect()),
            StmtKind::If(a, _) => {
                let test = Object { cls: &cls, values: BTreeMap::new(), moving: BTreeSet::new(), changing: BTreeSet::new() }.expr(&a[0].0, &Place { me: None, changes: false })?;
                let set = StmtKind::Assign(vec![LValue::Var("o".into(), vec![])], Expr::Num(state.clone(), "start".into()), false);
                StmtKind::If(vec![(test, vec![Stmt { line: s.line, kind: set }])], None)
            }
            StmtKind::Assign(l, _, q) => StmtKind::Assign(l.iter().map(|l| if let LValue::Var(n, _) = l { LValue::Var(n.clone(), vec![]) } else { LValue::Ignore }).collect(), own_call(u.len()), *q),
            _ => StmtKind::Expr(own_call(u.len()), false),
        };
        body.push(Stmt { line: s.line, kind });
    }
    let f = add(FuncDef { name: "step_".into(), params: first.def.params.clone(), outs: first.def.outs.clone(), body, ..Default::default() });
    let f = Value::Func(Rc::new(FuncValue::Named("step_".into(), Some(f))));
    it.call_value(&f, u.to_vec(), outs)?;
    Ok(f)
}
/// `stepImpl_(o, u1, ...)`
fn own_call(n: usize) -> Expr {
    let id = |s: String| Expr::Ident(s.as_str().into());
    Expr::Index(Box::new(id("stepImpl_".into())), std::iter::once(id("o".into())).chain((1..=n).map(|k| id(format!("u{k}")))).collect())
}
