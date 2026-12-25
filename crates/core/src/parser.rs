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
            Tok::Kw("if" | "for" | "parfor" | "while" | "switch" | "try" | "function") => openers += 1,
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
        let mut pr = Program { stmts: vec![], funcs: vec![], open: false };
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
                Tok::Kw("classdef") => return self.fail("Class definitions (classdef) are not supported yet."),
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
                name = self.ident()?;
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
        loop {
            self.skip_seps();
            match self.peek() {
                Tok::Eof if self.funcs_have_end => return Err(incomplete(start)),
                Tok::Eof => break,
                Tok::Kw("function") if self.funcs_have_end => return self.fail("Nested functions are not supported yet. Move the function out of the enclosing function."),
                Tok::Kw("function") => break,
                Tok::Kw("end") => {
                    self.p += 1;
                    break;
                }
                Tok::Command(n, _) if &**n == "arguments" => return self.fail("'arguments' blocks are not supported yet."),
                Tok::Ident(n) if &**n == "arguments" && matches!(self.t[self.p + 1].tok, Tok::Newline) => return self.fail("'arguments' blocks are not supported yet."),
                _ => body.push(self.stmt()?),
            }
        }
        Ok(FuncDef { name, params, outs, body })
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
