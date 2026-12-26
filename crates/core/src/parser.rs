use crate::ast::*;
use crate::lexer::{lex, Tok, Token};
use crate::value::{MError, Tensor, Value, R};
use std::rc::Rc;

struct Parser {
    t: Vec<Token>,
    p: usize,
    /// Directly inside `[...]` or `{...}`, where whitespace separates elements.
    matrix: bool,
    funcs_have_end: bool,
}

pub fn parse(src: &str) -> R<Program> {
    let t = lex(src)?;
    let mut openers = 0i64;
    let mut ends = 0i64;
    for k in &t {
        match k.tok {
            Tok::Kw("if" | "for" | "parfor" | "while" | "switch" | "try" | "function" | "classdef" | "properties" | "methods" | "events" | "enumeration" | "arguments") => openers += 1,
            Tok::Kw("end") => ends += 1,
            _ => {}
        }
    }
    let mut p = Parser { t, p: 0, matrix: false, funcs_have_end: ends >= openers };
    p.program()
}

fn incomplete(line: u32) -> MError {
    MError::new("MATLAB:m_incomplete", format!("Error: Line: {line}\nAt least one END is missing. The statement beginning here does not have a matching end."))
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.t[self.p].tok
    }
    fn next(&mut self) -> Tok {
        let t = self.t[self.p].tok.clone();
        if self.p + 1 < self.t.len() {
            self.p += 1;
        }
        t
    }
    fn is(&self, op: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if *o == op)
    }
    fn eat(&mut self, op: &str) -> bool {
        let r = self.is(op);
        if r {
            self.p += 1;
        }
        r
    }
    fn line(&self) -> u32 {
        self.t[self.p].line
    }
    fn sp(&self, k: usize) -> bool {
        self.t.get(self.p + k).is_some_and(|t| t.sp)
    }
    fn fail<T>(&self, m: impl AsRef<str>) -> R<T> {
        Err(MError::new("MATLAB:m_syntax", format!("Error: Line: {}\n{}", self.line(), m.as_ref())))
    }
    fn unexpected<T>(&self) -> R<T> {
        let d = match self.peek() {
            Tok::Newline | Tok::Eof => return self.fail("Expression or statement is incomplete or incorrect."),
            Tok::Op(o) => format!("operator '{o}'"),
            Tok::Kw(k) => return self.fail(format!("Illegal use of reserved keyword \"{k}\".")),
            Tok::Ident(n) => format!("identifier '{n}'"),
            Tok::Num(_, s) | Tok::Imag(_, s) => format!("number '{s}'"),
            Tok::Str(s) | Tok::DStr(s) => format!("text '{s}'"),
            Tok::EndIdx => "'end'".into(),
            Tok::Command(n, _) => format!("identifier '{n}'"),
        };
        self.fail(format!("Invalid expression. Unexpected {d}. Check for missing multiplication operator, missing or unbalanced delimiters, or other syntax error."))
    }
    fn expect(&mut self, op: &str) -> R<()> {
        if self.eat(op) { Ok(()) } else { self.unexpected() }
    }

    fn program(&mut self) -> R<Program> {
        let mut pr = Program { stmts: vec![], funcs: vec![], class: None, open: false };
        loop {
            self.skip_seps();
            match self.peek() {
                Tok::Eof => {
                    pr.open = !self.funcs_have_end && !pr.funcs.is_empty();
                    return Ok(pr);
                }
                Tok::Kw("function") => {
                    let f = self.function()?;
                    pr.funcs.push(f);
                }
                Tok::Kw("classdef") => {
                    if pr.class.is_some() || !pr.stmts.is_empty() || !pr.funcs.is_empty() {
                        return self.fail("A class definition must be the first thing in its file.");
                    }
                    pr.class = Some(self.class()?);
                }
                Tok::Kw("end") => return self.fail("Illegal use of reserved keyword \"end\"."),
                _ => {
                    let s = self.stmt()?;
                    pr.stmts.push(s);
                }
            }
        }
    }
    fn skip_seps(&mut self) {
        while matches!(self.peek(), Tok::Newline | Tok::Op(";") | Tok::Op(",")) {
            self.p += 1;
        }
    }
    fn ident(&mut self) -> R<Rc<str>> {
        match self.next() {
            Tok::Ident(n) => Ok(n),
            _ => {
                self.p -= 1;
                self.unexpected()
            }
        }
    }

    fn function(&mut self) -> R<FuncDef> {
        self.p += 1;
        let mut outs = vec![];
        let mut name: Rc<str>;
        // `function out = name` may have been tokenised as a command; rebuild is not needed
        // because command syntax is only recognised at statement start.
        if self.eat("[") {
            while !self.eat("]") {
                if self.eat(",") {
                    continue;
                }
                outs.push(self.ident()?);
            }
            self.expect("=")?;
            name = self.ident()?;
        } else {
            name = self.ident()?;
            if self.eat("=") {
                outs.push(name);
                // A class may say what `end` means in its indices.
                name = if matches!(self.peek(), Tok::Kw("end")) {
                    self.p += 1;
                    "end".into()
                } else {
                    self.ident()?
                };
            }
        }
        while self.eat(".") {
            let n = self.ident()?;
            name = format!("{name}.{n}").into();
        }
        let mut params = vec![];
        if self.eat("(") {
            while !self.eat(")") {
                if self.eat(",") {
                    continue;
                }
                if self.eat("~") {
                    params.push("~".into());
                } else {
                    params.push(self.ident()?);
                }
            }
        }
        let start = self.line();
        let mut body = vec![];
        let (mut checks, mut nested) = (vec![], vec![]);
        loop {
            self.skip_seps();
            match self.peek() {
                Tok::Eof if self.funcs_have_end => return Err(incomplete(start)),
                Tok::Eof => break,
                Tok::Kw("function") if self.funcs_have_end => {
                    let f = self.function()?;
                    nested.push(f);
                }
                Tok::Kw("function") => break,
                Tok::Kw("end") => {
                    self.p += 1;
                    break;
                }
                Tok::Kw("arguments") => {
                    let b = self.arguments()?;
                    checks.push(b);
                }
                _ => body.push(self.stmt()?),
            }
        }
        let mut f = FuncDef { name, params, outs, body, checks, ..Default::default() };
        if !nested.is_empty() {
            f.vars = assigned(&f);
            // Variables set only by nested functions but read here are shared as well.
            let mut inner = vec![];
            nested.iter().for_each(|n| inner.extend(all_vars(n)));
            reads(&f.body, &mut |n| {
                if inner.contains(n) && !f.vars.contains(n) {
                    f.vars.push(n.clone());
                }
            });
        }
        f.nested = nested
            .into_iter()
            .map(|mut n| {
                n.vars = assigned(&n);
                Rc::new(n)
            })
            .collect();
        Ok(f)
    }
    fn arguments(&mut self) -> R<ArgBlock> {
        let start = self.line();
        self.p += 1;
        let mut kind = ArgKind::Input;
        for (n, _) in self.attrs()? {
            kind = match &*n {
                "Input" => kind,
                "Output" => ArgKind::Output,
                "Repeating" => ArgKind::Repeating,
                _ => return self.fail(format!("Unknown attribute '{n}' of an arguments block.")),
            };
        }
        let mut decls = vec![];
        while !self.block_end(start)? {
            decls.push(self.decl()?);
        }
        Ok(ArgBlock { kind, decls })
    }
    /// Skip separators; true once the closing `end` has been consumed.
    fn block_end(&mut self, start: u32) -> R<bool> {
        self.skip_seps();
        match self.peek() {
            Tok::Kw("end") => {
                self.p += 1;
                Ok(true)
            }
            Tok::Eof => Err(incomplete(start)),
            _ => Ok(false),
        }
    }
    fn dotted(&mut self) -> R<Rc<str>> {
        let mut n = self.ident()?;
        while self.eat(".") {
            n = format!("{n}.{}", self.ident()?).into();
        }
        Ok(n)
    }
    fn attrs(&mut self) -> R<Attrs> {
        let mut v = vec![];
        if self.eat("(") {
            while !self.eat(")") {
                if self.eat(",") {
                    continue;
                }
                let off = self.eat("~");
                let n = self.ident()?;
                let e = if self.eat("=") { Some(self.expr()?) } else { off.then(|| Expr::Num(false.into(), "false".into())) };
                v.push((n, e));
            }
        }
        Ok(v)
    }
    fn decl(&mut self) -> R<Decl> {
        let name = self.ident()?;
        let field = if self.eat(".") {
            Some(if self.eat("?") { "?".into() } else { self.ident()? })
        } else {
            None
        };
        let mut d = Decl { name, field, dims: None, class: None, checks: vec![], default: None };
        if self.eat("(") {
            let mut v = vec![];
            for e in self.args(")")? {
                v.push(match e {
                    Expr::Colon => None,
                    Expr::Num(x, _) => Some(x.index_size()?),
                    _ => return self.fail("Sizes must be given as numbers or ':'."),
                });
            }
            d.dims = Some(v);
        }
        if matches!(self.peek(), Tok::Ident(_)) {
            d.class = Some(self.dotted()?);
        }
        if self.eat("{") {
            d.checks = self.args("}")?;
        }
        if self.eat("=") {
            d.default = Some(self.expr()?);
        }
        self.term()?;
        Ok(d)
    }
    fn class(&mut self) -> R<ClassAst> {
        let start = self.line();
        self.p += 1;
        let attrs = self.attrs()?;
        let name = self.ident()?;
        let mut c = ClassAst { name, attrs, supers: vec![], props: vec![], methods: vec![], events: vec![], enums: vec![] };
        if self.eat("<") {
            loop {
                c.supers.push(self.dotted()?);
                if !self.eat("&") {
                    break;
                }
            }
        }
        while !self.block_end(start)? {
            let line = self.line();
            match self.next() {
                Tok::Kw("properties") => {
                    let a = Rc::new(self.attrs()?);
                    while !self.block_end(line)? {
                        let d = self.decl()?;
                        c.props.push((a.clone(), d));
                    }
                }
                Tok::Kw("methods") => {
                    let a = Rc::new(self.attrs()?);
                    while !self.block_end(line)? {
                        if matches!(self.peek(), Tok::Kw("function")) {
                            let f = self.function()?;
                            c.methods.push((a.clone(), f));
                        } else {
                            // A signature: abstract, or defined in a file of its own.
                            let mut f = FuncDef::default();
                            match self.stmt()?.kind {
                                StmtKind::Expr(e, _) | StmtKind::Assign(_, e, _) => match e {
                                    Expr::Index(n, _) => f.name = n.text().into(),
                                    e => f.name = e.text().into(),
                                },
                                _ => return self.fail("Invalid method signature."),
                            }
                            if a.iter().any(|x| &*x.0 == "Abstract") {
                                c.methods.push((a.clone(), f));
                            }
                        }
                    }
                }
                Tok::Kw("events") => {
                    self.attrs()?;
                    while !self.block_end(line)? {
                        c.events.push(self.ident()?);
                    }
                }
                Tok::Kw("enumeration") => {
                    while !self.block_end(line)? {
                        let n = self.ident()?;
                        let a = if self.eat("(") { self.args(")")? } else { vec![] };
                        c.enums.push((n, a));
                    }
                }
                _ => {
                    self.p -= 1;
                    return self.unexpected();
                }
            }
        }
        Ok(c)
    }

    /// Statements up to one of the given keywords (not consumed).
    fn block(&mut self, stop: &[&str], start: u32) -> R<Block> {
        let mut b = vec![];
        loop {
            self.skip_seps();
            match self.peek() {
                Tok::Eof => return Err(incomplete(start)),
                Tok::Kw(k) if stop.contains(k) => return Ok(b),
                Tok::Kw("function") => return Err(incomplete(start)),
                _ => b.push(self.stmt()?),
            }
        }
    }
    /// Consume the statement terminator; true when output should be printed.
    fn term(&mut self) -> R<bool> {
        match self.peek() {
            Tok::Op(";") => {
                self.p += 1;
                Ok(false)
            }
            Tok::Op(",") | Tok::Newline => {
                self.p += 1;
                Ok(true)
            }
            Tok::Eof => Ok(true),
            // `if x, y, end` style one-liners
            Tok::Kw(_) => Ok(true),
            _ => self.unexpected(),
        }
    }

    fn stmt(&mut self) -> R<Stmt> {
        let line = self.line();
        let kind = self.stmt_kind(line)?;
        Ok(Stmt { line, kind })
    }
    fn stmt_kind(&mut self, line: u32) -> R<StmtKind> {
        match self.peek().clone() {
            Tok::Kw(k) => {
                self.p += 1;
                match k {
                    "if" => {
                        let mut arms = vec![];
                        let c = self.expr()?;
                        let b = self.block(&["elseif", "else", "end"], line)?;
                        arms.push((c, b));
                        loop {
                            match self.next() {
                                Tok::Kw("elseif") => {
                                    let c = self.expr()?;
                                    let b = self.block(&["elseif", "else", "end"], line)?;
                                    arms.push((c, b));
                                }
                                Tok::Kw("else") => {
                                    let b = self.block(&["end"], line)?;
                                    self.p += 1;
                                    return Ok(StmtKind::If(arms, Some(b)));
                                }
                                _ => return Ok(StmtKind::If(arms, None)),
                            }
                        }
                    }
                    "while" => {
                        let c = self.expr()?;
                        let b = self.block(&["end"], line)?;
                        self.p += 1;
                        Ok(StmtKind::While(c, b))
                    }
                    "for" | "parfor" => {
                        let paren = self.is("(") && self.for_paren();
                        if paren {
                            self.p += 1;
                        }
                        let v = self.postfix()?;
                        let v = self.lvalue(v)?;
                        self.expect("=")?;
                        let e = self.expr()?;
                        if paren {
                            if self.eat(",") {
                                self.expr()?;
                            }
                            self.expect(")")?;
                        }
                        let b = self.block(&["end"], line)?;
                        self.p += 1;
                        Ok(StmtKind::For(v, e, b))
                    }
                    "switch" => {
                        let c = self.expr()?;
                        let mut arms = vec![];
                        let mut other = None;
                        loop {
                            self.skip_seps();
                            match self.next() {
                                Tok::Kw("case") => {
                                    let c = self.expr()?;
                                    let b = self.block(&["case", "otherwise", "end"], line)?;
                                    arms.push((c, b));
                                }
                                Tok::Kw("otherwise") => other = Some(self.block(&["case", "otherwise", "end"], line)?),
                                Tok::Kw("end") => return Ok(StmtKind::Switch(c, arms, other)),
                                Tok::Eof => return Err(incomplete(line)),
                                _ => {
                                    self.p -= 1;
                                    return self.unexpected();
                                }
                            }
                        }
                    }
                    "try" => {
                        let b = self.block(&["catch", "end"], line)?;
                        if matches!(self.next(), Tok::Kw("end")) {
                            return Ok(StmtKind::Try(b, None, vec![]));
                        }
                        let cl = self.t[self.p - 1].line;
                        let mut name = None;
                        if let Tok::Ident(n) = self.peek().clone() {
                            if self.line() == cl && matches!(self.t[self.p + 1].tok, Tok::Newline | Tok::Op(";" | ",")) {
                                name = Some(n);
                                self.p += 1;
                            }
                        }
                        let h = self.block(&["end"], line)?;
                        self.p += 1;
                        Ok(StmtKind::Try(b, name, h))
                    }
                    "global" => {
                        let mut v = vec![];
                        while let Tok::Ident(n) = self.peek().clone() {
                            v.push(n);
                            self.p += 1;
                        }
                        self.term()?;
                        Ok(StmtKind::Global(v))
                    }
                    "persistent" => {
                        let mut v = vec![];
                        while let Tok::Ident(n) = self.peek().clone() {
                            self.p += 1;
                            let init = if self.eat("=") { Some(self.expr()?) } else { None };
                            v.push((n, init));
                        }
                        self.term()?;
                        Ok(StmtKind::Persistent(v))
                    }
                    "break" => self.term().map(|_| StmtKind::Break),
                    "continue" => self.term().map(|_| StmtKind::Continue),
                    "return" => self.term().map(|_| StmtKind::Return),
                    _ => {
                        self.p -= 1;
                        self.unexpected()
                    }
                }
            }
            Tok::Command(n, args) => {
                self.p += 1;
                let pr = self.term()?;
                Ok(StmtKind::Command(n, args, pr))
            }
            Tok::Op("[") if self.multi_assign() => {
                self.p += 1;
                let mut l = vec![];
                self.matrix = true;
                while !self.eat("]") {
                    if self.eat(",") {
                        continue;
                    }
                    if self.eat("~") {
                        l.push(LValue::Ignore);
                    } else {
                        let e = self.postfix()?;
                        l.push(match self.lvalue(e)? {
                            LValue::Var(n, a) if matches!(a.last(), Some(Accessor::Brace(_) | Accessor::Field(_) | Accessor::Dyn(_))) => LValue::List(n, a),
                            v => v,
                        });
                    }
                }
                self.matrix = false;
                self.expect("=")?;
                let e = self.expr()?;
                let pr = self.term()?;
                Ok(StmtKind::Assign(l, e, pr))
            }
            _ => {
                let e = self.expr()?;
                if self.eat("=") {
                    let l = self.lvalue(e)?;
                    let r = self.expr()?;
                    let pr = self.term()?;
                    return Ok(StmtKind::Assign(vec![l], r, pr));
                }
                let pr = self.term()?;
                Ok(StmtKind::Expr(e, pr))
            }
        }
    }
    /// `for (i = 1:n)` wraps the whole header, unlike `for i = (1:n)`.
    fn for_paren(&self) -> bool {
        matches!(self.t.get(self.p + 2).map(|t| &t.tok), Some(Tok::Op("=")))
    }
    fn multi_assign(&self) -> bool {
        let mut d = 0;
        for k in self.p..self.t.len() {
            match &self.t[k].tok {
                Tok::Op("[" | "(" | "{") => d += 1,
                Tok::Op("]" | ")" | "}") => {
                    d -= 1;
                    if d == 0 {
                        return matches!(self.t[k + 1].tok, Tok::Op("="));
                    }
                }
                Tok::Eof => return false,
                _ => {}
            }
        }
        false
    }
    fn lvalue(&self, e: Expr) -> R<LValue> {
        fn go(e: Expr, acc: &mut Vec<Accessor>) -> Option<Rc<str>> {
            let (b, a) = match e {
                Expr::Ident(n) => return Some(n),
                Expr::Index(b, v) => (b, Accessor::Paren(v)),
                Expr::Brace(b, v) => (b, Accessor::Brace(v)),
                Expr::Field(b, n) => (b, Accessor::Field(n)),
                Expr::DynField(b, n) => (b, Accessor::Dyn(*n)),
                _ => return None,
            };
            let n = go(*b, acc)?;
            acc.push(a);
            Some(n)
        }
        let mut acc = vec![];
        match go(e, &mut acc) {
            Some(n) => Ok(LValue::Var(n, acc)),
            None => self.fail("Incorrect use of '=' operator. Assign a value to a variable using '=' and compare values for equality using '=='."),
        }
    }

    fn expr(&mut self) -> R<Expr> {
        let mut l = self.and_and()?;
        while self.is("||") {
            self.p += 1;
            l = Expr::OrOr(Box::new(l), Box::new(self.and_and()?));
        }
        Ok(l)
    }
    fn and_and(&mut self) -> R<Expr> {
        let mut l = self.binary(0)?;
        while self.is("&&") {
            self.p += 1;
            l = Expr::AndAnd(Box::new(l), Box::new(self.binary(0)?));
        }
        Ok(l)
    }
    fn binary(&mut self, level: usize) -> R<Expr> {
        use BinOp::*;
        const L: [&[(&str, BinOp)]; 5] = [
            &[("|", Or)],
            &[("&", And)],
            &[("==", Eq), ("~=", Ne), ("<", Lt), ("<=", Le), (">", Gt), (">=", Ge)],
            &[("+", Add), ("-", Sub)],
            &[("*", MatMul), ("/", MatDiv), (".*", Mul), ("./", Div), ("\\", MatLDiv), (".\\", LDiv)],
        ];
        if level == 5 {
            return self.unary();
        }
        // The colon operator sits between comparison and addition.
        let sub = |s: &mut Self| if level == 2 { s.range() } else { s.binary(level + 1) };
        let mut l = sub(self)?;
        loop {
            let Tok::Op(o) = self.peek() else { return Ok(l) };
            let Some((_, op)) = L[level].iter().find(|(s, _)| s == o) else { return Ok(l) };
            // `[a -b]` is two elements, `[a - b]` and `[a-b]` are one.
            if self.matrix && level == 3 && self.sp(0) && !self.sp(1) {
                return Ok(l);
            }
            self.p += 1;
            let r = sub(self)?;
            l = Expr::Binary(*op, Box::new(l), Box::new(r));
        }
    }
    fn range(&mut self) -> R<Expr> {
        let a = self.binary(3)?;
        if !self.is(":") || matches!(self.t[self.p + 1].tok, Tok::Op(")" | ",")) {
            return Ok(a);
        }
        self.p += 1;
        let b = self.binary(3)?;
        if self.is(":") && !matches!(self.t[self.p + 1].tok, Tok::Op(")" | ",")) {
            self.p += 1;
            let c = self.binary(3)?;
            return Ok(Expr::Range(Box::new(a), Some(Box::new(b)), Box::new(c)));
        }
        Ok(Expr::Range(Box::new(a), None, Box::new(b)))
    }
    fn unary(&mut self) -> R<Expr> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.unary()?)));
        }
        if self.eat("+") {
            return Ok(Expr::Plus(Box::new(self.unary()?)));
        }
        if self.eat("~") {
            return Ok(Expr::Not(Box::new(self.unary()?)));
        }
        self.power()
    }
    fn power(&mut self) -> R<Expr> {
        let mut l = self.postfix()?;
        loop {
            let op = if self.is("^") {
                BinOp::MatPow
            } else if self.is(".^") {
                BinOp::Pow
            } else {
                return Ok(l);
            };
            self.p += 1;
            let r = self.power_operand()?;
            l = Expr::Binary(op, Box::new(l), Box::new(r));
            while self.is("'") || self.is(".'") {
                l = Expr::Transpose(Box::new(l), self.is("'"));
                self.p += 1;
            }
        }
    }
    /// Exponents accept prefix operators: `2^-1`.
    fn power_operand(&mut self) -> R<Expr> {
        if self.eat("-") {
            return Ok(Expr::Neg(Box::new(self.power_operand()?)));
        }
        if self.eat("+") {
            return self.power_operand();
        }
        if self.eat("~") {
            return Ok(Expr::Not(Box::new(self.power_operand()?)));
        }
        self.postfix()
    }
    fn args(&mut self, close: &str) -> R<Vec<Expr>> {
        let save = std::mem::replace(&mut self.matrix, false);
        let mut v = vec![];
        while matches!(self.peek(), Tok::Newline) {
            self.p += 1;
        }
        if !self.eat(close) {
            loop {
                if self.is(":") && matches!(&self.t[self.p + 1].tok, Tok::Op(o) if *o == "," || *o == close) {
                    self.p += 1;
                    v.push(Expr::Colon);
                } else if let (Tok::Ident(n), Tok::Op("=")) = (self.peek().clone(), &self.t[self.p + 1].tok) {
                    // name=value call syntax
                    self.p += 2;
                    v.push(Expr::Str(Value::from(&*n), n.to_string(), false));
                    v.push(self.expr()?);
                } else {
                    v.push(self.expr()?);
                }
                while matches!(self.peek(), Tok::Newline) {
                    self.p += 1;
                }
                if self.eat(close) {
                    break;
                }
                self.expect(",")?;
                while matches!(self.peek(), Tok::Newline) {
                    self.p += 1;
                }
            }
        }
        self.matrix = save;
        Ok(v)
    }
    fn postfix(&mut self) -> R<Expr> {
        let mut e = self.primary()?;
        loop {
            // In a matrix, `a (1)` and `a {1}` are separate elements.
            let gap = self.matrix && self.sp(0);
            match self.peek() {
                Tok::Op("(") if !gap => {
                    self.p += 1;
                    let a = self.args(")")?;
                    e = Expr::Index(Box::new(e), a);
                }
                Tok::Op("{") if !gap => {
                    self.p += 1;
                    let a = self.args("}")?;
                    e = Expr::Brace(Box::new(e), a);
                }
                Tok::Op(".") if !gap => {
                    self.p += 1;
                    if self.eat("(") {
                        let save = std::mem::replace(&mut self.matrix, false);
                        let n = self.expr()?;
                        self.matrix = save;
                        self.expect(")")?;
                        e = Expr::DynField(Box::new(e), Box::new(n));
                    } else {
                        e = Expr::Field(Box::new(e), self.ident()?);
                    }
                }
                Tok::Op("'") if !gap => {
                    self.p += 1;
                    e = Expr::Transpose(Box::new(e), true);
                }
                Tok::Op(".'") => {
                    self.p += 1;
                    e = Expr::Transpose(Box::new(e), false);
                }
                _ => return Ok(e),
            }
        }
    }
    fn primary(&mut self) -> R<Expr> {
        let t = self.next();
        Ok(match t {
            Tok::Num(v, s) => Expr::Num(v.into(), s),
            Tok::Imag(v, s) => Expr::Num(Tensor::complex(vec![1, 1], vec![0.0], vec![v]).into(), s),
            Tok::Str(s) => Expr::Str(Value::from(s.as_str()), s, false),
            Tok::DStr(s) => Expr::Str(Value::string(s.clone()), s, true),
            Tok::Ident(n) if self.is("@") && !self.sp(0) => {
                self.p += 1;
                Expr::Super(n, self.dotted()?)
            }
            Tok::Ident(n) => Expr::Ident(n),
            Tok::EndIdx => Expr::End,
            Tok::Op("(") => {
                let save = std::mem::replace(&mut self.matrix, false);
                let e = self.expr()?;
                self.matrix = save;
                self.expect(")")?;
                Expr::Paren(Box::new(e))
            }
            Tok::Op("[") => Expr::Matrix(self.rows("]")?),
            Tok::Op("{") => Expr::Cell(self.rows("}")?),
            Tok::Op(":") => Expr::Colon,
            Tok::Op("?") => {
                let n = self.dotted()?;
                Expr::Index(Box::new(Expr::Ident("meta.class.fromName".into())), vec![Expr::Str(Value::from(&*n), n.to_string(), false)])
            }
            Tok::Op("@") => {
                if self.eat("(") {
                    let mut p = vec![];
                    while !self.eat(")") {
                        if self.eat(",") {
                            continue;
                        }
                        if self.eat("~") {
                            p.push("~".into());
                        } else {
                            p.push(self.ident()?);
                        }
                    }
                    let b = self.expr()?;
                    Expr::Anon(p, Rc::new(b))
                } else {
                    let mut n = self.ident()?;
                    while self.is(".") {
                        self.p += 1;
                        n = format!("{n}.{}", self.ident()?).into();
                    }
                    Expr::Handle(n)
                }
            }
            _ => {
                self.p -= 1;
                return self.unexpected();
            }
        })
    }
    fn rows(&mut self, close: &str) -> R<Vec<Vec<Expr>>> {
        let save = std::mem::replace(&mut self.matrix, true);
        let mut rows = vec![];
        let mut row = vec![];
        loop {
            if self.eat(close) {
                break;
            }
            match self.peek() {
                Tok::Op(";") | Tok::Newline => {
                    self.p += 1;
                    if !row.is_empty() {
                        rows.push(std::mem::take(&mut row));
                    }
                }
                Tok::Op(",") => {
                    self.p += 1;
                }
                Tok::Eof => return self.unexpected(),
                _ => row.push(self.expr()?),
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
        self.matrix = save;
        Ok(rows)
    }
}

fn all_vars(f: &FuncDef) -> Vec<Rc<str>> {
    let own = f.params.iter().chain(&f.outs);
    let mut v: Vec<Rc<str>> = assigned(f).into_iter().filter(|n| !own.clone().any(|p| p == n)).collect();
    f.nested.iter().for_each(|n| v.extend(all_vars(n)));
    v
}
/// Visit every identifier read in a block.
fn reads(b: &Block, f: &mut dyn FnMut(&Rc<str>)) {
    fn target(l: &LValue, f: &mut dyn FnMut(&Rc<str>)) {
        if let LValue::Var(_, a) | LValue::List(_, a) = l {
            for x in a {
                match x {
                    Accessor::Paren(v) | Accessor::Brace(v) => v.iter().for_each(|e| e.idents(f)),
                    Accessor::Dyn(e) => e.idents(f),
                    Accessor::Field(_) => {}
                }
            }
        }
    }
    for s in b {
        match &s.kind {
            StmtKind::Expr(e, _) => e.idents(f),
            StmtKind::Assign(l, e, _) => {
                l.iter().for_each(|x| target(x, f));
                e.idents(f);
            }
            StmtKind::If(a, o) => {
                for (c, b) in a {
                    c.idents(f);
                    reads(b, f);
                }
                o.iter().for_each(|b| reads(b, f));
            }
            StmtKind::Switch(e, a, o) => {
                e.idents(f);
                for (c, b) in a {
                    c.idents(f);
                    reads(b, f);
                }
                o.iter().for_each(|b| reads(b, f));
            }
            StmtKind::While(c, b) => {
                c.idents(f);
                reads(b, f);
            }
            StmtKind::For(_, e, b) => {
                e.idents(f);
                reads(b, f);
            }
            StmtKind::Try(a, _, b) => {
                reads(a, f);
                reads(b, f);
            }
            _ => {}
        }
    }
}
/// Variables a function assigns, apart from those of the functions nested in it.
fn assigned(f: &FuncDef) -> Vec<Rc<str>> {
    fn add(v: &mut Vec<Rc<str>>, n: &Rc<str>) {
        if !v.contains(n) {
            v.push(n.clone());
        }
    }
    fn go(b: &Block, v: &mut Vec<Rc<str>>) {
        for s in b {
            match &s.kind {
                StmtKind::Assign(l, ..) => {
                    for x in l {
                        if let LValue::Var(n, _) | LValue::List(n, _) = x {
                            add(v, n);
                        }
                    }
                }
                StmtKind::If(a, o) => {
                    a.iter().for_each(|x| go(&x.1, v));
                    o.iter().for_each(|x| go(x, v));
                }
                StmtKind::Switch(_, a, o) => {
                    a.iter().for_each(|x| go(&x.1, v));
                    o.iter().for_each(|x| go(x, v));
                }
                StmtKind::While(_, b) => go(b, v),
                StmtKind::For(l, _, b) => {
                    if let LValue::Var(n, _) = l {
                        add(v, n);
                    }
                    go(b, v);
                }
                StmtKind::Try(b, n, h) => {
                    go(b, v);
                    n.iter().for_each(|n| add(v, n));
                    go(h, v);
                }
                _ => {}
            }
        }
    }
    let mut v = vec![];
    f.params.iter().chain(&f.outs).filter(|n| &***n != "~").for_each(|n| add(&mut v, n));
    go(&f.body, &mut v);
    v
}
