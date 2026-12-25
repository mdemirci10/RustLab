//! Syntax tree and its MATLAB-style textual form (used to print anonymous functions).
use crate::value::Value;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BinOp {
    Add,
    Sub,
    MatMul,
    Mul,
    MatDiv,
    Div,
    MatLDiv,
    LDiv,
    MatPow,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

pub enum Expr {
    Num(Value, String),
    Str(Value, String, bool),
    Ident(Rc<str>),
    Colon,
    End,
    Neg(Box<Expr>),
    Plus(Box<Expr>),
    Not(Box<Expr>),
    /// `.'` or `'` (true = conjugate)
    Transpose(Box<Expr>, bool),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    AndAnd(Box<Expr>, Box<Expr>),
    OrOr(Box<Expr>, Box<Expr>),
    Range(Box<Expr>, Option<Box<Expr>>, Box<Expr>),
    Index(Box<Expr>, Vec<Expr>),
    Brace(Box<Expr>, Vec<Expr>),
    Field(Box<Expr>, Rc<str>),
    DynField(Box<Expr>, Box<Expr>),
    Matrix(Vec<Vec<Expr>>),
    Cell(Vec<Vec<Expr>>),
    Anon(Vec<Rc<str>>, Rc<Expr>),
    Handle(Rc<str>),
    Paren(Box<Expr>),
    /// `method@Class`: the version of a method, or the constructor, of a superclass.
    Super(Rc<str>, Rc<str>),
}

pub enum Accessor {
    Paren(Vec<Expr>),
    Brace(Vec<Expr>),
    Field(Rc<str>),
    Dyn(Expr),
}
pub enum LValue {
    Ignore,
    Var(Rc<str>, Vec<Accessor>),
    /// `c{:}` or `s.f` inside `[...] =`, which may stand for several targets.
    List(Rc<str>, Vec<Accessor>),
}

pub type Block = Vec<Stmt>;
pub struct Stmt {
    pub line: u32,
    pub kind: StmtKind,
}
pub enum StmtKind {
    Expr(Expr, bool),
    Assign(Vec<LValue>, Expr, bool),
    If(Vec<(Expr, Block)>, Option<Block>),
    While(Expr, Block),
    For(LValue, Expr, Block),
    Switch(Expr, Vec<(Expr, Block)>, Option<Block>),
    Try(Block, Option<Rc<str>>, Block),
    Global(Vec<Rc<str>>),
    Persistent(Vec<(Rc<str>, Option<Expr>)>),
    Command(Rc<str>, Vec<String>, bool),
    Break,
    Continue,
    Return,
}

#[derive(Default)]
pub struct FuncDef {
    pub name: Rc<str>,
    pub params: Vec<Rc<str>>,
    pub outs: Vec<Rc<str>>,
    pub body: Block,
    /// `arguments` blocks.
    pub checks: Vec<ArgBlock>,
    pub nested: Vec<Rc<FuncDef>>,
    /// Names assigned in the body. Filled only for functions taking part in nesting.
    pub vars: Vec<Rc<str>>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum ArgKind {
    Input,
    Output,
    Repeating,
}
pub struct ArgBlock {
    pub kind: ArgKind,
    pub decls: Vec<Decl>,
}
/// `name (1,:) class {validators} = default`, as in `arguments` and `properties`.
pub struct Decl {
    pub name: Rc<str>,
    /// `opts.Name` declares a name-value argument.
    pub field: Option<Rc<str>>,
    /// None stands for `:`.
    pub dims: Option<Vec<Option<usize>>>,
    pub class: Option<Rc<str>>,
    pub checks: Vec<Expr>,
    pub default: Option<Expr>,
}
/// `(Name, ~Name, Name = value)` after a class keyword.
pub type Attrs = Vec<(Rc<str>, Option<Expr>)>;
pub struct ClassAst {
    pub name: Rc<str>,
    pub attrs: Attrs,
    pub supers: Vec<Rc<str>>,
    pub props: Vec<(Rc<Attrs>, Decl)>,
    pub methods: Vec<(Rc<Attrs>, FuncDef)>,
    pub events: Vec<Rc<str>>,
    pub enums: Vec<(Rc<str>, Vec<Expr>)>,
}
pub struct Program {
    pub stmts: Block,
    pub funcs: Vec<FuncDef>,
    pub class: Option<ClassAst>,
    /// The last function ran to the end of the text without its own `end`.
    pub open: bool,
}

impl Expr {
    pub fn has_end(&self) -> bool {
        match self {
            Expr::End => true,
            Expr::Neg(a) | Expr::Plus(a) | Expr::Not(a) | Expr::Transpose(a, _) | Expr::Paren(a) | Expr::Field(a, _) => a.has_end(),
            Expr::Binary(_, a, b) | Expr::AndAnd(a, b) | Expr::OrOr(a, b) | Expr::DynField(a, b) => a.has_end() || b.has_end(),
            Expr::Range(a, s, b) => a.has_end() || b.has_end() || s.as_ref().is_some_and(|s| s.has_end()),
            Expr::Index(a, v) | Expr::Brace(a, v) => a.has_end() || v.iter().any(|x| x.has_end()),
            Expr::Matrix(r) | Expr::Cell(r) => r.iter().flatten().any(|x| x.has_end()),
            _ => false,
        }
    }
    /// Visit every identifier that is read by this expression.
    pub fn idents(&self, f: &mut dyn FnMut(&Rc<str>)) {
        match self {
            Expr::Ident(n) => f(n),
            Expr::Neg(a) | Expr::Plus(a) | Expr::Not(a) | Expr::Transpose(a, _) | Expr::Paren(a) | Expr::Field(a, _) => a.idents(f),
            Expr::Binary(_, a, b) | Expr::AndAnd(a, b) | Expr::OrOr(a, b) | Expr::DynField(a, b) => {
                a.idents(f);
                b.idents(f)
            }
            Expr::Range(a, s, b) => {
                a.idents(f);
                if let Some(s) = s {
                    s.idents(f)
                }
                b.idents(f)
            }
            Expr::Index(a, v) | Expr::Brace(a, v) => {
                a.idents(f);
                v.iter().for_each(|x| x.idents(f))
            }
            Expr::Matrix(r) | Expr::Cell(r) => r.iter().flatten().for_each(|x| x.idents(f)),
            Expr::Anon(p, b) => b.idents(&mut |n| {
                if !p.contains(n) {
                    f(n)
                }
            }),
            _ => {}
        }
    }
    pub fn text(&self) -> String {
        let list = |v: &[Expr]| v.iter().map(|e| e.text()).collect::<Vec<_>>().join(",");
        let rows = |r: &[Vec<Expr>]| r.iter().map(|x| list(x)).collect::<Vec<_>>().join(";");
        match self {
            Expr::Num(_, s) => s.clone(),
            Expr::Str(_, s, true) => format!("\"{}\"", s.replace('"', "\"\"")),
            Expr::Str(_, s, false) => format!("'{}'", s.replace('\'', "''")),
            Expr::Ident(n) => n.to_string(),
            Expr::Colon => ":".into(),
            Expr::End => "end".into(),
            Expr::Neg(a) => format!("-{}", a.text()),
            Expr::Plus(a) => format!("+{}", a.text()),
            Expr::Not(a) => format!("~{}", a.text()),
            Expr::Transpose(a, c) => format!("{}{}", a.text(), if *c { "'" } else { ".'" }),
            Expr::Binary(o, a, b) => format!("{}{}{}", a.text(), o.symbol(), b.text()),
            Expr::AndAnd(a, b) => format!("{}&&{}", a.text(), b.text()),
            Expr::OrOr(a, b) => format!("{}||{}", a.text(), b.text()),
            Expr::Range(a, None, b) => format!("{}:{}", a.text(), b.text()),
            Expr::Range(a, Some(s), b) => format!("{}:{}:{}", a.text(), s.text(), b.text()),
            Expr::Index(a, v) => format!("{}({})", a.text(), list(v)),
            Expr::Brace(a, v) => format!("{}{{{}}}", a.text(), list(v)),
            Expr::Field(a, n) => format!("{}.{}", a.text(), n),
            Expr::DynField(a, n) => format!("{}.({})", a.text(), n.text()),
            Expr::Matrix(r) => format!("[{}]", rows(r)),
            Expr::Cell(r) => format!("{{{}}}", rows(r)),
            Expr::Anon(p, b) => format!("@({}){}", p.join(","), b.text()),
            Expr::Handle(n) => format!("@{n}"),
            Expr::Super(m, c) => format!("{m}@{c}"),
            Expr::Paren(a) => format!("({})", a.text()),
        }
    }
}

impl BinOp {
    /// Name of the method that overloads the operator.
    pub fn method(self) -> &'static str {
        use BinOp::*;
        match self {
            Add => "plus",
            Sub => "minus",
            MatMul => "mtimes",
            Mul => "times",
            MatDiv => "mrdivide",
            Div => "rdivide",
            MatLDiv => "mldivide",
            LDiv => "ldivide",
            MatPow => "mpower",
            Pow => "power",
            Eq => "eq",
            Ne => "ne",
            Lt => "lt",
            Le => "le",
            Gt => "gt",
            Ge => "ge",
            And => "and",
            Or => "or",
        }
    }
    pub fn symbol(self) -> &'static str {
        use BinOp::*;
        match self {
            Add => "+",
            Sub => "-",
            MatMul => "*",
            Mul => ".*",
            MatDiv => "/",
            Div => "./",
            MatLDiv => "\\",
            LDiv => ".\\",
            MatPow => "^",
            Pow => ".^",
            Eq => "==",
            Ne => "~=",
            Lt => "<",
            Le => "<=",
            Gt => ">",
            Ge => ">=",
            And => "&",
            Or => "|",
        }
    }
}
