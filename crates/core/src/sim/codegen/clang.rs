//! Reads the C that the generator writes: numbers, structures, arrays and pointers to them,
//! and the usual statements. `rust` turns the result into Rust.
use crate::value::{err, R};

#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Void,
    Bool,
    /// Bits and whether it has a sign.
    Int(u8, bool),
    /// An index that is written as `usize`.
    Size,
    Single,
    Double,
    Text,
    Struct(String),
    /// What it points to, and whether that may be changed.
    Ptr(Box<Ty>, bool),
    Array(Box<Ty>, usize),
}
impl Ty {
    pub const INT: Ty = Ty::Int(32, true);
    pub fn float(&self) -> bool {
        matches!(self, Ty::Single | Ty::Double)
    }
    /// The type of the elements.
    pub fn inner(&self) -> Option<&Ty> {
        if let Ty::Ptr(t, _) | Ty::Array(t, _) = self { Some(t) } else { None }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A number as it is written, without its suffix.
    Num(String, Ty),
    Text(String),
    Var(String),
    Un(char, Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `a = b`, or `a += b` with the operator.
    Set(&'static str, Box<Expr>, Box<Expr>),
    /// `++x`, `x--`: before, up, and what.
    Step(bool, bool, Box<Expr>),
    Call(String, Vec<Expr>),
    At(Box<Expr>, Box<Expr>),
    Field(Box<Expr>, String),
    Cast(Ty, Box<Expr>),
    SizeOf(Box<Expr>),
    SizeOfType(Ty),
    List(Vec<Expr>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    pub name: String,
    pub ty: Ty,
    pub init: Option<Expr>,
    pub fixed: bool,
    /// A table that is there once.
    pub once: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Let(Var),
    Do(Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>),
    /// First statement, condition, step, and body.
    For(Option<Box<Stmt>>, Option<Expr>, Option<Expr>, Vec<Stmt>),
    /// Each group of labels with its statements; no label is the default.
    Switch(Expr, Vec<(Vec<Option<Expr>>, Vec<Stmt>)>),
    Block(Vec<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Note,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stmt {
    pub kind: Kind,
    /// Comments in front of it, and one behind it.
    pub notes: Vec<String>,
    pub tail: Option<String>,
}
impl Stmt {
    pub fn new(kind: Kind) -> Stmt {
        Stmt { kind, notes: vec![], tail: None }
    }
}
#[derive(Clone, Debug)]
pub struct Func {
    pub name: String,
    pub ret: Ty,
    pub params: Vec<(String, Ty)>,
    pub body: Vec<Stmt>,
    pub note: String,
}
#[derive(Clone, Debug, Default)]
pub struct Struct {
    pub name: String,
    pub note: String,
    pub fields: Vec<(String, Ty, String)>,
}
#[derive(Default)]
pub struct Unit {
    /// Those inside of others come first.
    pub structs: Vec<Struct>,
    pub globals: Vec<Var>,
    pub funcs: Vec<Func>,
    pub defines: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(String),
    Num(String),
    Text(String),
    Op(&'static str),
    /// A comment, and whether it stands behind something on its line.
    Note(String, bool),
}
const OPS: [&str; 45] = [
    "<<=", ">>=", "->", "++", "--", "<<", ">>", "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "+", "-", "*", "/", "%", "=", "<", ">", "!", "&", "|", "^", "~", "?", ":", ";", ",", ".", "(", ")", "[", "]", "{", "}",
];
fn tokens(s: &str, defines: &mut Vec<(String, String)>) -> R<Vec<Tok>> {
    let c: Vec<char> = s.chars().collect();
    let (mut o, mut i, mut fresh) = (vec![], 0, true);
    while i < c.len() {
        let two = c.get(i + 1).copied().unwrap_or(' ');
        match c[i] {
            '\n' => (i, fresh) = (i + 1, true),
            x if x.is_whitespace() => i += 1,
            '#' => {
                let n = c[i..].iter().position(|x| *x == '\n').unwrap_or(c.len() - i);
                let l: String = c[i..i + n].iter().collect();
                if let Some((k, v)) = l.strip_prefix("#define ").and_then(|l| l.split_once(' ')) {
                    defines.push((k.into(), v.trim().into()));
                }
                i += n;
            }
            '/' if two == '*' => {
                let n = c[i + 2..].windows(2).position(|w| w == ['*', '/']).unwrap_or(c.len() - i - 2);
                let t: String = c[i + 2..i + 2 + n].iter().collect();
                let t = t.lines().map(|l| l.trim().strip_prefix("* ").unwrap_or(l.trim().strip_prefix('*').unwrap_or(l)).trim_end()).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect::<Vec<_>>().join("\n");
                o.push(Tok::Note(t.trim().into(), !fresh));
                i += n + 4;
            }
            '"' => {
                let mut k = i + 1;
                while k < c.len() && c[k] != '"' {
                    k += 1 + (c[k] == '\\') as usize;
                }
                o.push(Tok::Text(c[i + 1..k.min(c.len())].iter().collect()));
                i = k + 1;
                fresh = false;
            }
            x if x.is_alphabetic() || x == '_' => {
                let a = i;
                while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                    i += 1;
                }
                o.push(Tok::Id(c[a..i].iter().collect()));
                fresh = false;
            }
            x if x.is_ascii_digit() || x == '.' && two.is_ascii_digit() => {
                let a = i;
                let hex = x == '0' && matches!(two, 'x' | 'X');
                while i < c.len() && (c[i].is_ascii_alphanumeric() || c[i] == '.' || matches!(c[i], '+' | '-') && !hex && matches!(c[i - 1], 'e' | 'E')) {
                    i += 1;
                }
                o.push(Tok::Num(c[a..i].iter().collect()));
                fresh = false;
            }
            x => match OPS.iter().find(|q| q.chars().enumerate().all(|(k, q)| c.get(i + k) == Some(&q))) {
                Some(q) => {
                    o.push(Tok::Op(q));
                    i += q.len();
                    fresh = false;
                }
                None => return err(format!("the character '{x}' was not expected.")),
            },
        }
    }
    Ok(o)
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
    out: Unit,
}
/// Read the text of one or more files.
pub fn read(src: &str) -> R<Unit> {
    let mut out = Unit::default();
    let t = tokens(src, &mut out.defines)?;
    let mut p = Parser { t, i: 0, out };
    p.file()?;
    Ok(p.out)
}
fn number(name: &str) -> Option<Ty> {
    Some(match name {
        "real_T" | "double" => Ty::Double,
        "real32_T" | "float" => Ty::Single,
        "boolean_T" => Ty::Bool,
        "int_T" | "int32_T" | "int" => Ty::INT,
        "int8_T" => Ty::Int(8, true),
        "int16_T" => Ty::Int(16, true),
        "int64_T" => Ty::Int(64, true),
        "uint8_T" => Ty::Int(8, false),
        "uint16_T" => Ty::Int(16, false),
        "uint32_T" => Ty::Int(32, false),
        "uint64_T" => Ty::Int(64, false),
        "void" => Ty::Void,
        "char_T" | "char" => Ty::Text,
        _ => return None,
    })
}
impl Parser {
    /// Look past comments.
    fn peek(&self) -> Option<&Tok> {
        self.t[self.i..].iter().find(|t| !matches!(t, Tok::Note(..)))
    }
    fn next(&mut self) -> R<Tok> {
        while matches!(self.t.get(self.i), Some(Tok::Note(..))) {
            self.i += 1;
        }
        self.i += 1;
        self.t.get(self.i - 1).cloned().map_or_else(|| err("the code ends too early."), Ok)
    }
    fn is(&self, op: &str) -> bool {
        matches!(self.peek(), Some(Tok::Op(o)) if *o == op)
    }
    fn word(&self, w: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(o)) if o == w)
    }
    fn eat(&mut self, op: &str) -> bool {
        let is = self.is(op) || self.word(op);
        if is {
            let _ = self.next();
        }
        is
    }
    fn need(&mut self, op: &str) -> R<()> {
        if self.eat(op) { Ok(()) } else { err(format!("'{op}' was expected instead of {:?}.", self.peek())) }
    }
    fn id(&mut self) -> R<String> {
        match self.next()? {
            Tok::Id(s) => Ok(s),
            t => err(format!("a name was expected instead of {t:?}.")),
        }
    }
    /// Comments that stand on lines of their own here.
    fn notes(&mut self) -> Vec<String> {
        let mut o = vec![];
        while let Some(Tok::Note(s, _)) = self.t.get(self.i) {
            o.push(s.clone());
            self.i += 1;
        }
        o
    }
    fn tail(&mut self) -> Option<String> {
        let Some(Tok::Note(s, true)) = self.t.get(self.i) else { return None };
        self.i += 1;
        Some(s.clone())
    }
    fn file(&mut self) -> R<()> {
        loop {
            let note = self.notes().pop().unwrap_or_default();
            let Some(t) = self.peek().cloned() else { return Ok(()) };
            if t == Tok::Op("}") {
                // The end of `extern "C"`.
                self.next()?;
                continue;
            }
            if self.eat("extern") {
                if matches!(self.peek(), Some(Tok::Text(_))) {
                    self.next()?;
                    self.need("{")?;
                } else {
                    while !self.eat(";") {
                        self.next()?;
                    }
                }
                continue;
            }
            if self.eat("typedef") {
                self.need("struct")?;
                let mut s = self.fields("")?;
                s.name = self.id()?;
                s.note = note;
                self.need(";")?;
                self.name_parts(&mut s);
                self.out.structs.push(s);
                continue;
            }
            self.eat("static");
            if self.eat("struct") {
                let mut s = self.fields("")?;
                let name = self.id()?;
                (s.name, s.note) = (name.clone(), note);
                self.need(";")?;
                self.name_parts(&mut s);
                self.out.globals.push(Var { name, ty: Ty::Struct(s.name.clone()), init: None, fixed: false, once: true });
                self.out.structs.push(s);
                continue;
            }
            let (ty, fixed) = self.base()?.unwrap();
            let (name, ty) = self.declared(&ty, fixed)?;
            if !self.eat("(") {
                let init = if self.eat("=") { Some(self.value()?) } else { None };
                self.need(";")?;
                self.out.globals.push(Var { name, ty, init, fixed, once: true });
                continue;
            }
            let mut params = vec![];
            if self.eat("void") {
                self.need(")")?;
            } else {
                while !self.eat(")") {
                    let Some((t, c)) = self.base()? else { return err("a type was expected.") };
                    params.push(self.declared(&t, c)?);
                    self.eat(",");
                }
            }
            if self.eat(";") {
                continue;
            }
            let body = self.block()?;
            self.out.funcs.push(Func { name, ret: ty, params, body, note });
        }
    }
    /// Structures without a name are called after the field that holds them.
    fn name_parts(&mut self, s: &mut Struct) {
        for f in &mut s.fields {
            if let Ty::Struct(n) = &mut f.1 {
                if let Some(k) = n.strip_prefix('#').and_then(|k| k.parse::<usize>().ok()) {
                    let name = format!("{}#{}", s.name, f.0);
                    let mut q = self.out.structs[k].clone();
                    q.name = name.clone();
                    self.name_parts(&mut q);
                    self.out.structs[k] = q;
                    *n = name;
                }
            }
        }
    }
    fn fields(&mut self, _: &str) -> R<Struct> {
        self.need("{")?;
        let mut s = Struct::default();
        while !self.is("}") {
            self.notes();
            if self.eat("struct") {
                let q = self.fields("")?;
                let n = self.id()?;
                self.need(";")?;
                self.out.structs.push(q);
                s.fields.push((n, Ty::Struct(format!("#{}", self.out.structs.len() - 1)), String::new()));
                continue;
            }
            let Some((t, c)) = self.base()? else { return err("a type was expected in a structure.") };
            let (n, t) = self.declared(&t, c)?;
            self.need(";")?;
            let note = self.tail().unwrap_or_default();
            s.fields.push((n, t, note));
        }
        self.need("}")?;
        Ok(s)
    }
    /// A type with `const`, if one begins here.
    fn base(&mut self) -> R<Option<(Ty, bool)>> {
        let at = self.i;
        let fixed = self.eat("const");
        if let Some(Tok::Id(n)) = self.peek().cloned() {
            // A variable may be the only one of its structure, and share its name.
            let t = number(&n).or_else(|| (self.out.structs.iter().any(|s| s.name == n) && !self.out.globals.iter().any(|v| v.name == n)).then(|| Ty::Struct(n.clone())));
            if let Some(t) = t {
                self.next()?;
                return Ok(Some((t, fixed)));
            }
        }
        self.i = at;
        if fixed { err("a type was expected after 'const'.") } else { Ok(None) }
    }
    /// Name and type of one thing that is declared.
    fn declared(&mut self, t: &Ty, fixed: bool) -> R<(String, Ty)> {
        let star = self.eat("*");
        let name = self.id()?;
        let mut dims = vec![];
        while self.eat("[") {
            let Tok::Num(n) = self.next()? else { return err("the size of an array must be a number.") };
            dims.push(n.parse::<usize>().unwrap_or(0));
            self.need("]")?;
        }
        let mut t = t.clone();
        if star && t != Ty::Text {
            t = Ty::Ptr(Box::new(t), !fixed);
        }
        for d in dims.into_iter().rev() {
            t = Ty::Array(Box::new(t), d);
        }
        Ok((name, t))
    }
    fn block(&mut self) -> R<Vec<Stmt>> {
        self.need("{")?;
        let mut o = vec![];
        loop {
            let at = self.i;
            let notes = self.notes();
            if self.is("}") {
                self.need("}")?;
                if !notes.is_empty() {
                    o.push(Stmt { notes, ..Stmt::new(Kind::Note) });
                }
                return Ok(o);
            }
            self.i = at;
            self.statement(&mut o)?;
        }
    }
    fn body(&mut self) -> R<Vec<Stmt>> {
        if self.is("{") {
            return self.block();
        }
        let mut o = vec![];
        self.statement(&mut o)?;
        Ok(o)
    }
    fn paren(&mut self) -> R<Expr> {
        self.need("(")?;
        let e = self.expr()?;
        self.need(")")?;
        Ok(e)
    }
    /// One statement; a declaration of several names becomes several.
    fn statement(&mut self, o: &mut Vec<Stmt>) -> R<()> {
        let notes = self.notes();
        let first = o.len();
        let kind = if self.is("{") {
            Kind::Block(self.block()?)
        } else if self.eat("if") {
            let c = self.paren()?;
            let a = self.body()?;
            let b = if self.eat("else") { self.body()? } else { vec![] };
            Kind::If(c, a, b)
        } else if self.eat("while") {
            Kind::While(self.paren()?, self.body()?)
        } else if self.eat("for") {
            self.need("(")?;
            let mut a = vec![];
            if !self.eat(";") {
                self.statement(&mut a)?;
            }
            if a.len() > 1 {
                return err("a loop with several counters is not understood.");
            }
            let c = if self.is(";") { None } else { Some(self.expr()?) };
            self.need(";")?;
            let s = if self.is(")") { None } else { Some(self.expr()?) };
            self.need(")")?;
            Kind::For(a.pop().map(Box::new), c, s, self.body()?)
        } else if self.eat("switch") {
            let e = self.paren()?;
            self.need("{")?;
            let mut v: Vec<(Vec<Option<Expr>>, Vec<Stmt>)> = vec![];
            loop {
                let mut notes = self.notes();
                if self.eat("}") {
                    break;
                }
                let label = if self.eat("case") { Some(Some(self.cond()?)) } else if self.eat("default") { Some(None) } else { None };
                match label {
                    Some(l) => {
                        self.need(":")?;
                        notes.extend(self.tail());
                        match v.last_mut() {
                            Some(q) if q.1.is_empty() => q.0.push(l),
                            _ => v.push((vec![l], vec![])),
                        }
                        if !notes.is_empty() {
                            // Kept inside, where it does no harm.
                            v.last_mut().unwrap().1.push(Stmt { notes, ..Stmt::new(Kind::Note) });
                        }
                    }
                    None => {
                        let Some(q) = v.last_mut() else { return err("a statement stands before the first case.") };
                        let mut b = std::mem::take(&mut q.1);
                        let k = b.len();
                        self.statement(&mut b)?;
                        if let Some(s) = b.get_mut(k) {
                            s.notes.splice(0..0, notes);
                        }
                        v.last_mut().unwrap().1 = b;
                    }
                }
            }
            Kind::Switch(e, v)
        } else if self.eat("return") {
            let e = if self.is(";") { None } else { Some(self.expr()?) };
            self.need(";")?;
            Kind::Return(e)
        } else if self.eat("break") {
            self.need(";")?;
            Kind::Break
        } else if self.eat("continue") {
            self.need(";")?;
            Kind::Continue
        } else {
            let once = self.eat("static");
            if let Some((t, fixed)) = self.base()? {
                loop {
                    let (name, ty) = self.declared(&t, fixed)?;
                    let init = if self.eat("=") { Some(self.value()?) } else { None };
                    let fixed = fixed && !matches!(ty, Ty::Ptr(..));
                    o.push(Stmt::new(Kind::Let(Var { name, ty, init, fixed, once })));
                    if !self.eat(",") {
                        break;
                    }
                }
                self.need(";")?;
                o.last_mut().unwrap().tail = self.tail();
                o[first].notes = notes;
                return Ok(());
            }
            let e = self.expr()?;
            self.need(";")?;
            Kind::Do(e)
        };
        let tail = self.tail();
        o.push(Stmt { kind, notes, tail });
        Ok(())
    }
    /// An expression, or a list in braces.
    fn value(&mut self) -> R<Expr> {
        if !self.eat("{") {
            return self.cond();
        }
        let mut v = vec![];
        while !self.eat("}") {
            v.push(self.value()?);
            self.eat(",");
        }
        Ok(Expr::List(v))
    }
    fn expr(&mut self) -> R<Expr> {
        let a = self.cond()?;
        for (o, b) in [("=", ""), ("+=", "+"), ("-=", "-"), ("*=", "*"), ("/=", "/"), ("%=", "%"), ("&=", "&"), ("|=", "|"), ("^=", "^"), ("<<=", "<<"), (">>=", ">>")] {
            if self.eat(o) {
                return Ok(Expr::Set(b, Box::new(a), Box::new(self.expr()?)));
            }
        }
        Ok(a)
    }
    fn cond(&mut self) -> R<Expr> {
        let c = self.binary(0)?;
        if !self.eat("?") {
            return Ok(c);
        }
        let a = self.expr()?;
        self.need(":")?;
        Ok(Expr::If(Box::new(c), Box::new(a), Box::new(self.cond()?)))
    }
    fn binary(&mut self, level: usize) -> R<Expr> {
        const LEVELS: [&[&str]; 10] = [&["||"], &["&&"], &["|"], &["^"], &["&"], &["==", "!="], &["<", ">", "<=", ">="], &["<<", ">>"], &["+", "-"], &["*", "/", "%"]];
        if level == LEVELS.len() {
            return self.unary();
        }
        let mut a = self.binary(level + 1)?;
        while let Some(o) = LEVELS[level].iter().find(|o| self.is(o)) {
            self.next()?;
            a = Expr::Bin(o, Box::new(a), Box::new(self.binary(level + 1)?));
        }
        Ok(a)
    }
    fn unary(&mut self) -> R<Expr> {
        for (o, c) in [("-", '-'), ("+", '+'), ("!", '!'), ("~", '~'), ("*", '*'), ("&", '&')] {
            if self.eat(o) {
                return Ok(Expr::Un(c, Box::new(self.unary()?)));
            }
        }
        for (o, up) in [("++", true), ("--", false)] {
            if self.eat(o) {
                return Ok(Expr::Step(true, up, Box::new(self.unary()?)));
            }
        }
        if self.eat("sizeof") {
            self.need("(")?;
            let r = match self.base()? {
                Some((t, _)) => Expr::SizeOfType(t),
                None => Expr::SizeOf(Box::new(self.expr()?)),
            };
            self.need(")")?;
            return Ok(r);
        }
        if self.is("(") {
            let at = self.i;
            self.next()?;
            if let Some((t, fixed)) = self.base()? {
                let t = if self.eat("*") { Ty::Ptr(Box::new(t), !fixed) } else { t };
                self.need(")")?;
                return Ok(Expr::Cast(t, Box::new(self.unary()?)));
            }
            self.i = at;
        }
        self.postfix()
    }
    fn postfix(&mut self) -> R<Expr> {
        let mut e = match self.next()? {
            Tok::Op("(") => {
                let e = self.expr()?;
                self.need(")")?;
                e
            }
            Tok::Text(s) => Expr::Text(s),
            Tok::Num(s) => literal(&s)?,
            Tok::Id(n) => {
                if self.eat("(") {
                    let mut v = vec![];
                    while !self.eat(")") {
                        v.push(self.cond()?);
                        self.eat(",");
                    }
                    match (n.as_str(), &v[..]) {
                        ("INT64_C", [Expr::Num(s, _)]) => Expr::Num(s.clone(), Ty::Int(64, true)),
                        ("INT64_C", [Expr::Un('-', a)]) => Expr::Un('-', Box::new(if let Expr::Num(s, _) = &**a { Expr::Num(s.clone(), Ty::Int(64, true)) } else { return err("a number was expected in INT64_C.") })),
                        ("UINT64_C", [Expr::Num(s, _)]) => Expr::Num(s.clone(), Ty::Int(64, false)),
                        _ => Expr::Call(n, v),
                    }
                } else {
                    Expr::Var(n)
                }
            }
            t => return err(format!("an expression was expected instead of {t:?}.")),
        };
        loop {
            e = if self.eat("[") {
                let i = self.expr()?;
                self.need("]")?;
                Expr::At(Box::new(e), Box::new(i))
            } else if self.eat(".") || self.eat("->") {
                Expr::Field(Box::new(e), self.id()?)
            } else if self.eat("++") {
                Expr::Step(false, true, Box::new(e))
            } else if self.eat("--") {
                Expr::Step(false, false, Box::new(e))
            } else {
                return Ok(e);
            };
        }
    }
}
fn literal(s: &str) -> R<Expr> {
    let hex = s.starts_with("0x") || s.starts_with("0X");
    if !hex && (s.contains(['.', 'e', 'E']) || s.ends_with(['f', 'F'])) {
        let t = s.trim_end_matches(['f', 'F']);
        return Ok(Expr::Num(t.into(), if t.len() < s.len() { Ty::Single } else { Ty::Double }));
    }
    let t = s.trim_end_matches(['u', 'U', 'l', 'L']);
    let long = s.contains(['l', 'L']);
    let sign = !s.contains(['u', 'U']);
    Ok(Expr::Num(t.into(), Ty::Int(if long { 64 } else { 32 }, sign)))
}

/// Visit every expression below a statement.
pub fn exprs(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    let all = |v: &[Stmt], f: &mut dyn FnMut(&Expr)| v.iter().for_each(|s| exprs(s, f));
    match &s.kind {
        Kind::Let(v) => v.init.iter().for_each(|e| inside(e, f)),
        Kind::Do(e) | Kind::Return(Some(e)) => inside(e, f),
        Kind::If(e, a, b) => {
            inside(e, f);
            all(a, f);
            all(b, f);
        }
        Kind::While(e, b) => {
            inside(e, f);
            all(b, f);
        }
        Kind::For(a, c, d, b) => {
            a.iter().for_each(|s| exprs(s, f));
            c.iter().chain(d).for_each(|e| inside(e, f));
            all(b, f);
        }
        Kind::Switch(e, v) => {
            inside(e, f);
            v.iter().for_each(|c| all(&c.1, f));
        }
        Kind::Block(b) => all(b, f),
        _ => {}
    }
}
/// An expression and all its parts.
pub fn inside(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match e {
        Expr::Un(_, a) | Expr::Step(_, _, a) | Expr::Field(a, _) | Expr::Cast(_, a) | Expr::SizeOf(a) => inside(a, f),
        Expr::Bin(_, a, b) | Expr::Set(_, a, b) | Expr::At(a, b) => {
            inside(a, f);
            inside(b, f);
        }
        Expr::If(a, b, c) => [a, b, c].into_iter().for_each(|e| inside(e, f)),
        Expr::Call(_, v) | Expr::List(v) => v.iter().for_each(|e| inside(e, f)),
        _ => {}
    }
}
