//! Translates functions of the MATLAB language into C.
//!
//! Every value has a size and a class that are known while translating. Elements are
//! computed as `double`, as the interpreter does it, and then brought into their class.
//! Programs for which this does not work are refused: growing arrays, cell arrays,
//! recursion, and variables that change their type inside of loops and branches.
use super::program::*;
use super::runtime::ctype;
use crate::ast::*;
use crate::interp::{FileCtx, Interp, UserFunc};
use crate::sim::engine::Sim;
use crate::ops;
use crate::sim::kernel::{Calls, Ty};
use crate::value::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[path = "functions.rs"]
mod functions;

pub(super) type El = Rc<dyn Fn(&str) -> String>;

/// `mul * var + add`, where `var` counts from 0 to below `count`.
#[derive(Clone, PartialEq)]
struct Affine {
    var: String,
    mul: i64,
    add: i64,
    count: i64,
}
#[derive(Clone)]
pub(in crate::sim) struct Num {
    pub dims: Vec<usize>,
    pub class: Class,
    konst: Option<Rc<Tensor>>,
    /// Text of an element: a condition for logical values, else of type double.
    re: El,
    im: Option<El>,
    /// Cheap to read, any number of times.
    plain: bool,
    /// Known not to be negative.
    pos: bool,
    aff: Option<Affine>,
    /// Where the numbers are, if they are stored one after the other in their own class.
    base: Option<(String, String)>,
}
#[derive(Clone)]
pub(in crate::sim) enum V {
    Num(Num),
    Str(Rc<str>),
    Struct(Vec<(Rc<str>, V)>),
    Fun(Rc<Lambda>),
    /// A cell array: its elements are known one by one and never change.
    Cell(Vec<usize>, Rc<Vec<V>>),
    Colon,
}
pub(in crate::sim) enum Lambda {
    Named(Rc<str>, Option<Rc<UserFunc>>),
    Anon(Vec<Rc<str>>, Rc<Expr>, Vec<(Rc<str>, V)>),
}
/// What a name stands for at a place in the program.
#[derive(Clone)]
struct Slot {
    v: V,
    ty: Ty,
    /// 2 it has a value, 1 it may have none, 0 its type depends on the way taken.
    def: u8,
    /// Its constant value has not been stored.
    lazy: bool,
    /// It lives outside of the function; the flag tells whether it has a value.
    home: Option<(String, String)>,
}
type Env = HashMap<Rc<str>, Slot>;
#[derive(Default)]
struct Frame {
    env: Env,
    /// Statements here can be reached.
    live: bool,
    out: String,
    decls: Vec<(String, String)>,
    names: HashSet<String>,
    vars: HashMap<String, String>,
    breaks: Vec<Vec<Env>>,
    nexts: Vec<Vec<Env>>,
    nest: usize,
    ctx: Option<Rc<FileCtx>>,
    outs: Vec<Rc<str>>,
    /// Types at the first way out.
    result: Option<Vec<Ty>>,
    /// Outputs that are the same constant at every way out.
    same: Vec<Option<Rc<Tensor>>>,
    counts: (usize, usize),
    func: usize,
    name: String,
    /// Not a C function of its own.
    inline: bool,
    line: u32,
    /// Data of a chart, and whether values are converted for them.
    data: HashMap<Rc<str>, Option<bool>>,
}
/// A function that has been translated.
#[derive(Clone)]
pub struct Made {
    pub name: String,
    pub outs: Vec<Ty>,
    same: Vec<Option<Rc<Tensor>>>,
}
pub(in crate::sim) struct Tr<'g, 'a> {
    pub g: &'g mut Gen<'a>,
    i: usize,
    f: Frame,
    stack: Vec<usize>,
    ends: Vec<(Vec<usize>, usize, usize)>,
    /// Persistent variables may be used.
    keeps: bool,
    /// Persistent variables begin anew when the block does.
    own: bool,
    pub reset: String,
    sort_index: String,
    pub host: Option<Rc<dyn Host>>,
}

/// Variables of a chart that a piece of its code sees.
pub(in crate::sim) enum Var {
    /// A place outside of the function. Values are brought into its class (if so, C style or not).
    Data(String, Ty, Option<bool>),
    Fixed(Value),
    Text(String),
}
/// How a piece of a chart becomes a C function.
pub(in crate::sim) struct Piece {
    pub name: String,
    pub note: String,
    pub vars: Vec<(Rc<str>, Var)>,
    /// How many outputs it has itself.
    pub outs: usize,
}
/// The chart that code belongs to.
pub(in crate::sim) trait Host {
    /// Set if the function whose definition has this address is a piece of the chart.
    fn piece(&self, id: usize) -> Option<Piece>;
    /// Answer a call of `chart_`.
    fn ask(&self, t: &mut Tr, args: Vec<V>, nout: usize) -> R<Vec<V>>;
    /// Calls may change data, so values are taken when they are read.
    fn moving(&self) -> bool;
}

/// Whether something must stand in brackets as an operand.
pub(super) fn p(s: &str) -> String {
    let mut d = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => d += 1,
            ')' | ']' => d -= 1,
            ' ' | '-' | '!' if d == 0 => return format!("({s})"),
            _ => {}
        }
    }
    s.into()
}
fn word_at(s: &str, w: &str) -> bool {
    let b = s.as_bytes();
    let part = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    s.match_indices(w).any(|(i, _)| (i == 0 || !part(b[i - 1]) && b[i - 1] != b'.') && b.get(i + w.len()).is_none_or(|c| !part(*c)))
}
fn el(f: impl Fn(&str) -> String + 'static) -> El {
    Rc::new(f)
}
fn lit(k: &str) -> Option<usize> {
    k.parse().ok()
}
/// An index computed from another one.
fn by(k: &str, n: impl Fn(usize) -> usize, t: impl Fn(&str) -> String) -> String {
    match lit(k) {
        Some(v) => n(v).to_string(),
        None => t(&p(k)),
    }
}
fn full(d: &[usize]) -> Vec<usize> {
    let mut d = d.to_vec();
    while d.len() < 2 {
        d.push(1);
    }
    while d.len() > 2 && d[d.len() - 1] == 1 {
        d.pop();
    }
    d
}
fn ty_of(v: &V) -> Ty {
    match v {
        V::Num(n) => Ty { complex: n.im.is_some(), ..Ty::new(n.dims.clone(), n.class) },
        V::Struct(f) => Ty::bus(f.iter().map(|(n, v)| (n.to_string(), ty_of(v))).collect()),
        _ => Ty::new(vec![0, 0], Class::Char),
    }
}
/// A cell array and everything in it, or the value itself.
fn elements(v: &V) -> Vec<&V> {
    let mut o = vec![v];
    if let V::Cell(_, c) = v {
        c.iter().for_each(|v| o.extend(elements(v)));
    }
    o
}
fn ty_text(t: &Ty) -> String {
    if t.bus.is_some() { "struct".into() } else { format!("{}{} {}", dims_str(&t.dims, "x"), if t.complex { " complex" } else { "" }, t.class.name()) }
}
/// Simple parts of a type with the way to them.
fn parts(t: &Ty) -> Vec<(Vec<String>, Ty)> {
    match &t.bus {
        None => vec![(vec![], t.clone())],
        Some(b) => b.iter().flat_map(|(n, t)| parts(t).into_iter().map(move |(mut q, t)| {
            q.insert(0, n.clone());
            (q, t)
        })).collect(),
    }
}
fn leaf<'v>(v: &'v V, path: &[String]) -> Option<&'v Num> {
    match (v, path) {
        (V::Num(n), []) => Some(n),
        (V::Struct(f), [a, rest @ ..]) => leaf(&f.iter().find(|x| *x.0 == **a)?.1, rest),
        _ => None,
    }
}
impl Num {
    fn new(dims: Vec<usize>, class: Class, re: El) -> Num {
        Num { dims: full(&dims), class, konst: None, re, im: None, plain: false, pos: class == Class::Logical, aff: None, base: None }
    }
    fn len(&self) -> usize {
        self.dims.iter().product()
    }
    fn vector(&self) -> bool {
        self.dims.len() == 2 && (self.dims[0] == 1 || self.dims[1] == 1)
    }
    /// Element as a number of type double.
    fn d(&self, k: &str) -> String {
        cast(self.class, (self.re)(k))
    }
    fn dim(&self) -> El {
        let im = self.im.clone();
        Rc::new(move |k| im.as_ref().map_or("0.0".into(), |f| f(k)))
    }
    fn num(&self) -> El {
        let (c, f) = (self.class, self.re.clone());
        if c == Class::Logical { Rc::new(move |k| cast(c, f(k))) } else { f }
    }
    fn value(&self) -> Option<f64> {
        self.konst.as_ref().filter(|t| t.re.len() == 1 && t.im.is_none()).map(|t| t.re[0])
    }
}
fn cast(c: Class, t: String) -> String {
    match (c, t.as_str()) {
        (Class::Logical, "0") => "0.0".into(),
        (Class::Logical, "1") => "1.0".into(),
        (Class::Logical, _) => format!("(real_T){}", p(&t)),
        _ => t,
    }
}
fn small(t: &Tensor) -> bool {
    t.re.len() == 1
}
/// Merge what is known after two ways through the program.
fn merge(a: &Env, b: &Env) -> Env {
    let mut o = Env::new();
    for n in a.keys().chain(b.keys()) {
        if o.contains_key(n) {
            continue;
        }
        let s = match (a.get(n), b.get(n)) {
            (Some(x), Some(y)) => {
                let fun = |v: &V| match v { V::Fun(f) => Rc::as_ptr(f) as *const u8 as usize, V::Str(s) => s.as_ptr() as usize, V::Cell(_, c) => c.as_ptr() as usize, _ => 0 };
                if x.ty != y.ty || x.lazy != y.lazy && x.def > 0 && y.def > 0 || fun(&x.v) != fun(&y.v) || x.home != y.home {
                    Slot { def: 0, ..x.clone() }
                } else {
                    let (mut s, k) = (x.clone(), x.def.min(y.def));
                    s.def = k;
                    if let (V::Num(p), V::Num(q)) = (&mut s.v, &y.v) {
                        let same = match (&p.konst, &q.konst) {
                            (Some(a), Some(b)) => a.re.iter().zip(&b.re).all(|(a, b)| a.to_bits() == b.to_bits()),
                            (None, None) => true,
                            _ => false,
                        };
                        if !same && s.lazy {
                            s.def = 0;
                        }
                        if !same || p.aff != q.aff || p.pos != q.pos {
                            // The stored value stays readable.
                            (p.konst, p.aff, p.pos) = (None, None, p.pos && q.pos);
                        }
                    }
                    s
                }
            }
            (Some(x), None) | (None, Some(x)) => Slot { def: x.def.min(1), ..x.clone() },
            _ => continue,
        };
        o.insert(n.clone(), s);
    }
    o
}
fn alike(a: &Env, b: &Env) -> bool {
    a.len() == b.len() && a.iter().all(|(n, x)| b.get(n).is_some_and(|y| {
        let k = |s: &Slot| if let V::Num(n) = &s.v { (n.konst.is_some(), n.aff.clone(), n.pos) } else { (false, None, false) };
        x.def == y.def && x.ty == y.ty && k(x) == k(y)
    }))
}
/// Names a block of statements assigns.
fn assigned(b: &Block, o: &mut Vec<Rc<str>>) {
    let mut name = |l: &LValue| if let LValue::Var(n, _) | LValue::List(n, _) = l { o.push(n.clone()) };
    for s in b {
        match &s.kind {
            StmtKind::Assign(l, ..) => l.iter().for_each(&mut name),
            StmtKind::For(l, ..) => name(l),
            _ => {}
        }
    }
    for s in b {
        match &s.kind {
            StmtKind::If(v, e) | StmtKind::Switch(_, v, e) => v.iter().map(|x| &x.1).chain(e).for_each(|b| assigned(b, o)),
            StmtKind::While(_, b) | StmtKind::For(_, _, b) => assigned(b, o),
            _ => {}
        }
    }
}
/// Whether elements of cell arrays are used here, and whether a loop is left or cut short.
fn braces(b: &Block) -> (bool, bool) {
    let mut o = (false, false);
    let see = |e: &Expr| e.text().contains('{');
    for s in b {
        match &s.kind {
            StmtKind::Expr(e, _) | StmtKind::While(e, _) | StmtKind::For(_, e, _) | StmtKind::Switch(e, ..) => o.0 |= see(e),
            StmtKind::Assign(l, e, _) => {
                o.0 |= see(e) || l.iter().any(|l| matches!(l, LValue::Var(_, a) if a.iter().any(|a| matches!(a, Accessor::Brace(_)))));
            }
            StmtKind::If(v, _) => o.0 |= v.iter().any(|v| see(&v.0)),
            StmtKind::Break | StmtKind::Continue => o.1 = true,
            _ => {}
        }
        let inner: Vec<&Block> = match &s.kind {
            StmtKind::If(v, e) | StmtKind::Switch(_, v, e) => v.iter().map(|x| &x.1).chain(e).collect(),
            StmtKind::While(_, b) | StmtKind::For(_, _, b) => vec![b],
            _ => vec![],
        };
        for b in inner {
            let (x, y) = braces(b);
            o = (o.0 || x, o.1 || y);
        }
    }
    o
}
/// Functions without side effects that the interpreter can compute from constants.
const PURE: &str = " sin cos tan sec csc cot asin acos atan sinh cosh tanh asinh acosh atanh sind cosd tand asind acosd atand exp expm1 log log2 log10 log1p sqrt cbrt gamma gammaln erf erfc deg2rad rad2deg floor ceil fix round sign abs real imag conj angle complex mod rem idivide atan2 atan2d hypot nthroot factorial gcd lcm nchoosek bitand bitor bitxor bitshift bitget sum prod mean median var std range any all nnz max min cumsum cumprod diff find sort double single int8 int16 int32 int64 uint8 uint16 uint32 uint64 logical cast isnan isinf isfinite xor and or not plus minus times rdivide ldivide mtimes mrdivide mldivide power mpower uminus uplus transpose ctranspose eq ne lt le gt ge zeros ones eye true false pi eps Inf inf NaN nan e i j realmax realmin intmax intmin flintmax linspace logspace colon repmat reshape permute squeeze circshift fliplr flipud flip rot90 diag triu tril kron horzcat vertcat cat size numel length ndims isempty isscalar isvector isrow iscolumn ismatrix issquare isreal isnumeric islogical isfloat isinteger ischar isa isequal strcmp strcmpi class dot cross norm det inv trace rank polyval polyfit interp1 toeplitz hankel magic hilb vander meshgrid ndgrid expm sub2ind ind2sub cumtrapz trapz conv deconv roots poly primes isprime unique ismember fft ifft pinv null orth chol lu qr eig svd numel strlength num2str upper lower bartlett blackman boxcar chebwin hamming hann kaiser triang ";
/// Functions of the library that give something else each time, or that show something.
const IMPURE: &str = " awgn wgn randsrc randerr randseed datetime now date clock today tic toc timeit tempname tempdir getenv pwd ";
/// Those that look only at the size and class of numbers.
const SHAPE: &str = " size numel length ndims isempty isscalar isvector isrow iscolumn ismatrix issquare isreal isnumeric islogical isfloat isinteger ischar isa class isstruct iscell isstring ";
/// Those that only move elements around.
const MOVES: &str = " reshape permute circshift fliplr flipud flip rot90 diag triu tril repmat squeeze ";
/// Names that local variables must not take in C.
const TAKEN: &str = " i j t x dx start slope sin cos tan asin acos atan sinh cosh tanh asinh acosh atanh exp log log2 log10 log1p expm1 sqrt cbrt floor ceil round trunc fabs fmod fmin fmax pow hypot atan2 copysign isnan isinf isfinite erf erfc tgamma lgamma memset memcpy memmove main real_T int_T y0 y1 yn j0 j1 jn gamma index ";

impl Tr<'_, '_> {
    fn fail<T>(&self, m: &str) -> R<T> {
        let at = if self.f.line > 0 && !self.f.inline { format!(" (line {} of '{}')", self.f.line, self.f.name) } else { String::new() };
        self.g.fail(self.i, &format!("{m}{at}"))
    }
    fn emit(&mut self, s: &str) {
        self.f.out += s;
    }
    fn unique(&mut self, s: &str) -> String {
        let base = ident(s);
        let base = if TAKEN.contains(&format!(" {base} ")) || base.starts_with("rt_") { format!("{base}_") } else { base };
        let mut n = base.clone();
        let mut k = 2;
        while !self.f.names.insert(n.clone()) {
            n = format!("{}_{k}", base.trim_end_matches('_'));
            k += 1;
        }
        n
    }
    fn konst(&mut self, t: Tensor) -> Num {
        let dims = full(&t.dims);
        let class = t.class;
        let show = move |v: f64| if class == Class::Logical { ((v != 0.0) as u8).to_string() } else { num(v) };
        let pos = t.im.is_none() && t.re.iter().all(|v| *v >= 0.0);
        let mut make = |v: Vec<f64>, plain: bool| -> El {
            if v.iter().all(|x| x.to_bits() == v[0].to_bits()) {
                let s = v.first().map_or("0.0".into(), |v| if plain { show(*v) } else { num(*v) });
                return Rc::new(move |_| s.clone());
            }
            let n = self.unique("c1");
            let list: Vec<String> = v.iter().map(|x| if plain { show(*x) } else { num(*x) }).collect();
            self.f.decls.push((n.clone(), format!("static const {} {n}[{}] = {{ {} }};", if plain && class == Class::Logical { "boolean_T" } else { "real_T" }, v.len(), wrapped(&list))));
            Rc::new(move |k| match lit(k) {
                Some(k) => list.get(k).cloned().unwrap_or("0.0".into()),
                None => format!("{n}[{k}]"),
            })
        };
        let re = make(t.re.clone(), true);
        let im = t.im.clone().map(|v| make(v, false));
        Num { dims, class, re, im, plain: true, pos, aff: None, base: None, konst: Some(Rc::new(t)) }
    }
    fn scalar(&mut self, v: f64) -> V {
        V::Num(self.konst(Tensor::scalar(v)))
    }
    fn from_value(&mut self, v: &Value) -> R<V> {
        Ok(match v {
            Value::Num(t) if t.class == Class::Char => V::Str(v.str()?.into()),
            Value::Num(t) => V::Num(self.konst((**t).clone())),
            Value::Str(_) => V::Str(v.str()?.into()),
            Value::Struct(s) if s.elems.data.len() == 1 => {
                let mut o = vec![];
                for (k, v) in s.keys.iter().zip(&s.elems.data[0]) {
                    o.push((Rc::from(&**k), self.from_value(v)?));
                }
                V::Struct(o)
            }
            Value::Func(f) => V::Fun(self.lambda(f)?),
            Value::Cell(c) => V::Cell(c.dims.clone(), Rc::new(c.data.iter().map(|v| self.from_value(v)).collect::<R<_>>()?)),
            v => return self.fail(&format!("values of type '{}' are not supported in generated code.", v.class_name())),
        })
    }
    fn lambda(&mut self, f: &crate::value::FuncValue) -> R<Rc<Lambda>> {
        Ok(Rc::new(match f {
            FuncValue::Named(n, u) => Lambda::Named(n.clone(), u.clone()),
            FuncValue::Anon { params, body, captured, .. } => {
                let mut c = vec![];
                for (n, v) in captured {
                    c.push((n.clone(), self.from_value(v)?));
                }
                Lambda::Anon(params.clone(), body.clone(), c)
            }
        }))
    }
    /// A constant as the interpreter sees it.
    fn known(&self, v: &V) -> Option<Value> {
        match v {
            V::Num(n) => n.konst.as_ref().map(|t| Value::Num(t.clone())),
            V::Str(s) => Some((**s).into()),
            V::Cell(d, c) => Some(Arr::new(d.clone(), c.iter().map(|v| self.known(v)).collect::<Option<Vec<_>>>()?).into()),
            _ => None,
        }
    }

    // ---- storage ----

    /// Numbers stored under a C name.
    fn stored(re: String, im: String, ty: &Ty) -> Num {
        let (n, c) = (ty.dims.iter().product::<usize>(), ty.class);
        let get = move |a: String, c: Class| -> El {
            Rc::new(move |k| {
                let t = if n == 1 { a.clone() } else { match a.strip_prefix('&').and_then(|s| s.strip_suffix(']')).and_then(|s| s.rsplit_once('[')) {
                    // The second half of a complex signal.
                    Some((b, o)) => match lit(k) { Some(k) => format!("{b}[{}]", o.parse::<usize>().unwrap_or(0) + k), None => format!("{b}[{o} + {k}]") },
                    None => format!("{a}[{k}]"),
                } };
                if matches!(c, Class::Double | Class::Logical) { t } else { format!("(real_T){t}") }
            })
        };
        let mut o = Num::new(ty.dims.clone(), c, get(re.clone(), c));
        o.plain = true;
        o.pos |= c.int_range().is_some_and(|r| r.0 == 0.0);
        if ty.complex {
            o.im = Some(get(im.clone(), c));
        }
        if n > 1 {
            o.base = Some((re, im));
        }
        o
    }
    /// The signal of a node.
    pub fn signal(&mut self, k: usize) -> R<V> {
        let ty = self.g.s.ty[k].clone();
        // A constant input may be a literal.
        let at = self.g.at[k].clone();
        Ok(self.outside(&at, &ty))
    }
    pub fn outside(&mut self, at: &str, ty: &Ty) -> V {
        match &ty.bus {
            Some(b) => V::Struct(b.iter().zip(members(b)).map(|((n, t), m)| (Rc::from(n.as_str()), self.outside(&format!("{at}.{m}"), t))).collect()),
            None => {
                let n = ty.numel();
                let im = if n == 1 { format!("{at}[1]") } else { format!("&{at}[{n}]") };
                let re = if ty.complex && n == 1 { format!("{at}[0]") } else { at.to_string() };
                V::Num(Self::stored(re, im, &Ty { dims: full(&ty.dims), fix: None, ..ty.clone() }))
            }
        }
    }
    /// C names of a part of a variable.
    fn place(&mut self, n: &str, home: &Option<(String, String)>, path: &[String], ty: &Ty) -> (String, String) {
        if let Some((h, _)) = home {
            let at = path.iter().fold(h.clone(), |a, m| format!("{a}.{}", ident(m)));
            let k = ty.numel();
            return if !ty.complex { (at, String::new()) } else if k == 1 { (format!("{at}[0]"), format!("{at}[1]")) } else { (at.clone(), format!("&{at}[{k}]")) };
        }
        let key = format!("{n}.{}:{}", path.join("."), ty_text(ty));
        let c = match self.f.vars.get(&key) {
            Some(c) => c.clone(),
            None => {
                let c = self.unique(&std::iter::once(n).chain(path.iter().map(|s| s.as_str())).collect::<Vec<_>>().join("_"));
                self.f.vars.insert(key, c.clone());
                let one = |c: &str| if ty.numel() == 1 { format!("{} {c};", ctype(ty.class)) } else { format!("{} {c}[{}];", ctype(ty.class), ty.numel()) };
                if ty.complex {
                    for c in [format!("{c}_re"), format!("{c}_im")] {
                        let d = one(&c);
                        self.f.decls.push((c, d));
                    }
                } else if ty.numel() > 0 {
                    let d = one(&c);
                    self.f.decls.push((c.clone(), d));
                }
                c
            }
        };
        if ty.complex { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) }
    }
    /// The stored value of a variable.
    fn refer(&mut self, n: &str, home: &Option<(String, String)>, path: &mut Vec<String>, ty: &Ty) -> V {
        match &ty.bus {
            Some(b) => V::Struct(b.iter().map(|(m, t)| {
                path.push(m.clone());
                let v = self.refer(n, home, path, t);
                path.pop();
                (Rc::from(m.as_str()), v)
            }).collect()),
            None => {
                let (a, b) = self.place(n, home, path, ty);
                V::Num(Self::stored(a, b, ty))
            }
        }
    }
    /// Text of an element in the class it is stored in.
    fn into_class(&mut self, n: &Num, c: Class, text: &str) -> String {
        if let (Some(v), true) = (n.value(), n.class == c) {
            return constant(v, c);
        }
        if n.class == c || c == Class::Double {
            if c == Class::Logical {
                return text.into();
            }
            let bare = text.strip_prefix("(real_T)").filter(|s| p(s) == **s && c != Class::Double);
            return match bare {
                Some(s) => s.into(),
                None if c == Class::Double => cast(n.class, text.into()),
                None if c == Class::Single => format!("(real32_T){}", p(text)),
                None => format!("rt_{}({text})", c.name()),
            };
        }
        let t = cast(n.class, text.into());
        match c {
            Class::Single => format!("(real32_T){}", p(&t)),
            Class::Logical => format!("rt_bool({t})"),
            _ if n.class == Class::Logical => format!("({}){}", ctype(c), p(text)),
            _ => format!("rt_{}(round({t}))", c.name()),
        }
    }
    /// Store numbers; the text is dropped again if nothing reads them.
    fn write(&mut self, to: &(String, String), class: Class, n: &Num) {
        let len = n.len();
        if len == 0 {
            return;
        }
        let mut o = String::new();
        let mut one = |s: &mut Self, to: &str, f: &El| {
            let t = f("i");
            let v = s.into_class(n, class, &t);
            let at = if len == 1 { to.to_string() } else { match to.strip_prefix('&').and_then(|s| s.strip_suffix(']')) { Some(s) => format!("{s} + i]"), None => format!("{to}[i]") } };
            if at == v {
                return;
            }
            o += &looped(len, "i", &format!("{at} = {v};\n"));
        };
        let re = n.re.clone();
        one(self, &to.0, &re);
        if !to.1.is_empty() {
            let (im, re) = (n.dim(), Num { class: Class::Double, konst: None, ..n.clone() });
            let t = im("i");
            let v = if class == Class::Double { t } else { self.into_class(&re, class, &t) };
            let at = if len == 1 { to.1.clone() } else { match to.1.strip_prefix('&').and_then(|s| s.strip_suffix(']')) { Some(s) => format!("{s} + i]"), None => format!("{}[i]", to.1) } };
            if at != v {
                o += &looped(len, "i", &format!("{at} = {v};\n"));
            }
        }
        self.mark(&to.0, &o);
    }
    /// Text that only serves to give a variable its value.
    fn mark(&mut self, name: &str, text: &str) {
        let o = format!("\u{1}{name}\u{2}{text}\u{3}");
        self.emit(&o);
    }
    /// Whether computing `n` while writing to `to` would read what is already overwritten.
    fn clash(n: &Num, to: &(String, String)) -> bool {
        let bare = |s: &str| s.trim_start_matches('&').split('[').next().unwrap().to_string();
        let (a, b) = (bare(&to.0), bare(&to.1));
        let t = (n.re)("i") + " " + &(n.dim())("i");
        if n.im.is_some() {
            return t.contains(&a) || !b.is_empty() && t.contains(&b);
        }
        let t = t.replace(&format!("{a}[i]"), "");
        if n.len() == 1 { false } else if a.contains('.') || a.contains("->") { t.contains(&a) } else { word_at(&t, &a) }
    }
    /// Compute a value once and keep it.
    fn tmp(&mut self, n: &Num) -> Num {
        let ty = Ty { complex: n.im.is_some(), ..Ty::new(n.dims.clone(), n.class) };
        let c = self.unique("v1");
        let one = |c: &str| if ty.numel() == 1 { format!("{} {c};", ctype(ty.class)) } else { format!("{} {c}[{}];", ctype(ty.class), ty.numel()) };
        let to = if ty.complex { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) };
        for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty()) {
            self.f.decls.push((c.clone(), one(c)));
        }
        self.write(&to, n.class, n);
        Num { konst: n.konst.clone(), pos: n.pos, aff: n.aff.clone(), ..Self::stored(to.0, to.1, &ty) }
    }
    /// For values that are read several times.
    fn once(&mut self, n: &Num) -> Num {
        if n.plain || n.len() == 0 { n.clone() } else { self.tmp(n) }
    }
    /// For those that must lie in memory in their own class.
    fn array(&mut self, n: &Num) -> Num {
        if n.base.is_some() || n.len() < 2 { self.once(n) } else { self.tmp(n) }
    }

    // ---- variables ----

    fn set(&mut self, n: &Rc<str>, v: V) -> R<()> {
        let ty = ty_of(&v);
        let old = self.f.env.get(n).cloned();
        if let Some(Slot { home: Some(h), ty: want, .. }) = old {
            let v = match self.f.data.get(n).copied() {
                Some(how) => self.shape(&v, &want, how, n)?,
                None => v,
            };
            return self.set_home(n, h, want, v);
        }
        let slot = match &v {
            V::Fun(_) | V::Str(_) | V::Cell(..) => Slot { v, ty, def: 2, lazy: true, home: None },
            V::Colon => return self.fail("':' is no value."),
            V::Num(k) if k.konst.is_some() && self.f.nest == 0 => Slot { v, ty, def: 2, lazy: true, home: None },
            _ => {
                self.save(n, &None, &ty, &v)?;
                let mut r = self.refer(n, &None, &mut vec![], &ty);
                if let (V::Num(r), V::Num(k)) = (&mut r, &v) {
                    (r.konst, r.pos, r.aff) = (k.konst.clone(), k.pos, k.aff.clone());
                }
                Slot { v: r, ty, def: 2, lazy: false, home: None }
            }
        };
        self.f.env.insert(n.clone(), slot);
        Ok(())
    }
    /// Assign a variable that has a fixed place and type.
    fn set_home(&mut self, n: &Rc<str>, h: (String, String), want: Ty, v: V) -> R<()> {
        let ty = ty_of(&v);
        let fits = |a: &Ty, b: &Ty| a.dims == b.dims && (a.complex || !b.complex) && (a.class == b.class || a.class == Class::Double && b.class == Class::Logical) && a.bus.is_none() && b.bus.is_none();
        let (a, b) = (parts(&want), parts(&ty));
        if a.len() != b.len() || !a.iter().zip(&b).all(|(a, b)| a.0 == b.0 && fits(&a.1, &b.1)) {
            return self.fail(&format!("'{n}' is {} and cannot become {}. A stored variable must keep its size and class.", ty_text(&want), ty_text(&ty)));
        }
        let home = Some(h.clone());
        self.save(n, &home, &want, &v)?;
        if !h.1.is_empty() {
            self.emit(&format!("{} = 1;\n", h.1));
        }
        let r = self.refer(n, &home, &mut vec![], &want);
        self.f.env.insert(n.clone(), Slot { v: r, ty: want, def: 2, lazy: false, home });
        Ok(())
    }
    fn save(&mut self, n: &str, home: &Option<(String, String)>, ty: &Ty, v: &V) -> R<()> {
        let all = parts(ty);
        let mut todo = vec![];
        for (path, t) in &all {
            let Some(q) = leaf(v, path) else { return self.fail(&format!("'{n}' holds something that cannot be stored in generated code.")) };
            todo.push((self.place(n, home, path, t), t.clone(), q.clone()));
        }
        // Parts of a structure may refer to each other's old values.
        if todo.iter().any(|a| todo.iter().any(|b| Self::clash(&a.2, &b.0))) {
            for x in &mut todo {
                x.2 = self.tmp(&x.2);
            }
        }
        for (to, t, q) in &todo {
            self.write(to, t.class, q);
        }
        Ok(())
    }
    /// Constants that the following statements may change must be stored first.
    fn flush(&mut self, names: &[Rc<str>]) -> R<()> {
        for n in names {
            if let Some(s) = self.f.env.get(n).cloned().filter(|s| s.lazy && matches!(s.v, V::Num(_) | V::Struct(_))) {
                let ty = s.ty.clone();
                self.save(n, &None, &ty, &s.v)?;
                let mut r = self.refer(n, &None, &mut vec![], &ty);
                if let (V::Num(r), V::Num(k)) = (&mut r, &s.v) {
                    (r.konst, r.pos) = (k.konst.clone(), k.pos);
                }
                self.f.env.insert(n.clone(), Slot { v: r, lazy: false, ..s });
            }
        }
        Ok(())
    }
    fn read(&mut self, n: &Rc<str>) -> R<Option<V>> {
        let Some(s) = self.f.env.get(n).cloned() else { return Ok(None) };
        match (s.def, &s.home) {
            (0, _) => return self.fail(&format!("the size or class of '{n}' depends on the way the program takes.")),
            (1, Some((_, flag))) if !flag.is_empty() => {
                self.emit(&format!("if (!{flag}) {{\nrt_fail(\"'{}' has no value yet.\");\n}}\n", quiet(n)));
                self.f.env.get_mut(n).unwrap().def = 2;
            }
            (1, _) => return self.fail(&format!("'{n}' may be used before it has a value. Set it first.")),
            _ => {}
        }
        if s.ty.dims.is_empty() {
            return self.fail(&format!("the type of the persistent variable '{n}' is not known. Give it a value the first time the function runs."));
        }
        if let (Some(_), true, V::Num(n)) = (&s.home, self.host.as_ref().is_some_and(|h| h.moving()), &s.v) {
            return Ok(Some(V::Num(self.tmp(n))));
        }
        Ok(Some(s.v))
    }

    // ---- charts ----

    /// Bring a value into the size and, if `how` is given, the class of a data item; true cuts off fractions as C does.
    pub(in crate::sim) fn shape(&mut self, v: &V, want: &Ty, how: Option<bool>, name: &str) -> R<V> {
        let V::Num(n) = v else {
            return if ty_of(v) == *want { Ok(v.clone()) } else { self.fail(&format!("'{name}' cannot hold this value in generated code.")) };
        };
        let (len, dims) = (want.numel(), full(&want.dims));
        if want.bus.is_some() || n.im.is_some() || n.len() != len && !(n.len() == 1 && how == Some(true)) {
            return self.fail(&format!("the size of '{name}' changes: it is {}, not {}.", ty_text(want), ty_text(&ty_of(v))));
        }
        let c = want.class;
        if n.class != c && how.is_none() && !(c == Class::Double && n.class == Class::Logical) {
            return self.fail(&format!("'{name}' is {} and would become {}. Declare its type.", ty_text(want), ty_text(&ty_of(v))));
        }
        if n.class == c && n.len() == len {
            return Ok(V::Num(Num { dims, ..n.clone() }));
        }
        let (n, one) = (n.clone(), n.len() == 1);
        let cut = if how == Some(true) { "trunc" } else { "round" };
        let whole = n.class.is_int() || n.class == Class::Logical;
        let same = n.class == c;
        let f = el(move |k| {
            let k = if one { "0" } else { k };
            if same {
                return (n.re)(k);
            }
            let x = n.d(k);
            match c {
                Class::Logical => format!("{} != 0.0", p(&x)),
                Class::Double => x,
                Class::Single => format!("(real_T)(real32_T){}", p(&x)),
                c if whole => format!("(real_T)rt_{}({x})", c.name()),
                c => format!("(real_T)rt_{}({cut}({x}))", c.name()),
            }
        });
        Ok(V::Num(Num::new(dims, c, f)))
    }
    pub(in crate::sim) fn logical(&mut self, t: String) -> V {
        let n = Num::new(vec![1, 1], Class::Logical, el(move |_| t.clone()));
        V::Num(if self.host.as_ref().is_some_and(|h| h.moving()) { self.tmp(&n) } else { n })
    }
    pub(in crate::sim) fn double(&mut self, t: String) -> V {
        let n = Num::new(vec![1, 1], Class::Double, el(move |_| t.clone()));
        V::Num(if self.host.as_ref().is_some_and(|h| h.moving()) { self.tmp(&n) } else { n })
    }
    /// A whole number that is known.
    pub(in crate::sim) fn whole(&self, v: &V) -> Option<usize> {
        if let V::Num(n) = v { n.value().filter(|v| *v >= 0.0).map(|v| v as usize) } else { None }
    }
    pub(in crate::sim) fn text(&self, v: &V) -> Option<String> {
        if let V::Str(s) = v { Some(s.to_string()) } else { None }
    }
    /// Text of a scalar as a number of type double.
    pub(in crate::sim) fn scalar_text(&mut self, v: &V) -> R<String> {
        match v {
            V::Num(n) if n.len() == 1 && n.im.is_none() => Ok(self.once(n).d("0")),
            _ => self.fail("a real scalar is needed here."),
        }
    }
    /// Write a value to a place; it has been shaped for it.
    pub(in crate::sim) fn store(&mut self, at: &str, ty: &Ty, v: &V) -> R<()> {
        self.save("", &Some((at.into(), String::new())), ty, v)
    }
    pub(in crate::sim) fn type_of(&self, v: &V) -> Ty {
        ty_of(v)
    }
    pub(in crate::sim) fn fixed(&mut self, v: &Value) -> R<V> {
        self.from_value(v)
    }
    pub(in crate::sim) fn error<T>(&self, m: &str) -> R<T> {
        self.fail(m)
    }
    pub(in crate::sim) fn say(&mut self, s: &str) {
        self.emit(s);
    }
    pub(in crate::sim) fn copied(&mut self, v: V) -> V {
        if let V::Num(n) = &v { V::Num(self.tmp(n)) } else { v }
    }
    pub(in crate::sim) fn same(&mut self, a: V, b: V) -> R<String> {
        match self.call("isequal", vec![a, b], 1)?.into_iter().next() {
            Some(V::Num(n)) => Ok((n.re)("0")),
            _ => self.fail("these values cannot be compared."),
        }
    }
    /// Make the C function of a piece.
    pub(in crate::sim) fn made(&mut self, u: &Rc<UserFunc>, args: &[V], nout: usize) -> R<Made> {
        self.translate(u, Rc::as_ptr(&u.def) as usize, args, args.len(), nout)
    }

    // ---- expressions ----

    fn num(&mut self, e: &Expr) -> R<Num> {
        let v = self.eval(e)?;
        self.as_num(v)
    }
    fn as_num(&mut self, v: V) -> R<Num> {
        match v {
            V::Num(n) => Ok(n),
            V::Str(s) if s.chars().count() == 1 => {
                let c = s.chars().next().unwrap() as u32 as f64;
                Ok(self.konst(Tensor::scalar(c)))
            }
            _ => self.fail("a number is needed here."),
        }
    }
    /// Results brought into a class.
    fn fitted(dims: Vec<usize>, class: Class, f: El) -> Num {
        let g: El = match class {
            Class::Double | Class::Logical => f,
            Class::Single => Rc::new(move |k| format!("(real_T)(real32_T){}", p(&f(k)))),
            c => Rc::new(move |k| format!("(real_T)rt_{}(round({}))", c.name(), f(k))),
        };
        Num::new(dims, class, g)
    }
    fn result_class(&self, a: Class, b: Class) -> R<Class> {
        if a.is_int() && b.is_int() && a != b {
            return self.fail("integers can only be combined with integers of the same class.");
        }
        Ok(if a.is_int() { a } else if b.is_int() { b } else if a == Class::Single || b == Class::Single { Class::Single } else { Class::Double })
    }
    /// Common size, and how each side is read.
    fn spread(&self, a: &Num, b: &Num) -> R<(Vec<usize>, El, El)> {
        let same: El = Rc::new(|k| k.into());
        if a.dims == b.dims || b.len() == 1 {
            return Ok((a.dims.clone(), same.clone(), same));
        }
        if a.len() == 1 {
            return Ok((b.dims.clone(), same.clone(), same));
        }
        if a.dims.len() > 2 || b.dims.len() > 2 || (0..2).any(|d| a.dims[d] != b.dims[d] && a.dims[d] != 1 && b.dims[d] != 1) {
            return self.fail(&format!("arrays of size {} and {} cannot be combined.", dims_str(&a.dims, "x"), dims_str(&b.dims, "x")));
        }
        let d = vec![a.dims[0].max(b.dims[0]), a.dims[1].max(b.dims[1])];
        let r = d[0];
        let way = |q: &[usize]| -> El {
            match (q[0] == d[0], q[1] == d[1]) {
                (true, true) => Rc::new(|k| k.into()),
                (true, false) => Rc::new(move |k| by(k, |k| k % r, |k| format!("{k} % {r}"))),
                _ => Rc::new(move |k| by(k, |k| k / r, |k| format!("{k} / {r}"))),
            }
        };
        Ok((d.clone(), way(&a.dims), way(&b.dims)))
    }
    /// Real function of two values, element by element.
    fn zip(&mut self, a: &Num, b: &Num, class: Class, f: impl Fn(&str, &str) -> String + 'static) -> R<Num> {
        let (d, p1, p2) = self.spread(a, b)?;
        let (x, y) = (a.num(), b.num());
        Ok(Self::fitted(d, class, Rc::new(move |k| f(&x(&p1(k)), &y(&p2(k))))))
    }
    fn real(&self, n: &[&Num]) -> R<()> {
        if n.iter().any(|n| n.im.is_some()) { self.fail("complex numbers are not supported for this operation in generated code.") } else { Ok(()) }
    }
    fn binary(&mut self, op: BinOp, a: V, b: V) -> R<V> {
        use BinOp::*;
        if let (Some(x), Some(y)) = (self.known(&a), self.known(&b)) {
            let r = ops::binary(op, &x, &y).or_else(|e| self.fail(&e.msg))?;
            return self.from_value(&r);
        }
        let (a, b) = (self.as_num(a)?, self.as_num(b)?);
        let one = a.len() == 1 || b.len() == 1;
        let op = match op {
            MatMul if one => Mul,
            MatDiv if b.len() == 1 => Div,
            MatLDiv if a.len() == 1 => LDiv,
            MatPow if a.len() == 1 && b.len() == 1 => Pow,
            o => o,
        };
        Ok(V::Num(match op {
            LDiv => return self.binary(Div, V::Num(b), V::Num(a)),
            MatMul => self.matmul(&a, &b)?,
            MatLDiv => self.solve(&a, &b)?,
            MatDiv => {
                let (x, y) = (self.turn(&b), self.turn(&a));
                let r = self.solve(&x, &y)?;
                self.turn(&r)
            }
            MatPow => {
                let Some(n) = b.value().filter(|n| *n >= 1.0 && *n <= 16.0 && n.fract() == 0.0) else { return self.fail("a power of a matrix needs a constant whole exponent from 1 to 16.") };
                let a = self.array(&a);
                let mut r = a.clone();
                for _ in 1..n as usize {
                    r = self.matmul(&r, &a)?;
                }
                r
            }
            Eq | Ne | Lt | Le | Gt | Ge => {
                let o = match op { Eq => "==", Ne => "!=", Lt => "<", Le => "<=", Gt => ">", _ => ">=" };
                if a.im.is_some() || b.im.is_some() {
                    if !matches!(op, Eq | Ne) {
                        self.real(&[&a, &b])?;
                    }
                    let (d, p1, p2) = self.spread(&a, &b)?;
                    let (x, y, u, v) = (a.num(), b.num(), a.dim(), b.dim());
                    let not = if op == Ne { "!" } else { "" };
                    return Ok(V::Num(Num::new(d, Class::Logical, Rc::new(move |k| {
                        let (k, q) = (p1(k), p2(k));
                        format!("{not}({} == {} && {} == {})", p(&x(&k)), p(&y(&q)), p(&u(&k)), p(&v(&q)))
                    }))));
                }
                self.zip(&a, &b, Class::Logical, move |x, y| format!("{} {o} {}", p(x), p(y)))?
            }
            And | Or => {
                self.real(&[&a, &b])?;
                let (a, b) = (self.truth(&a), self.truth(&b));
                let (d, p1, p2) = self.spread(&a, &b)?;
                let (x, y) = (a.re.clone(), b.re.clone());
                let o = if op == And { "&&" } else { "||" };
                Num::new(d, Class::Logical, Rc::new(move |k| format!("{} {o} {}", p(&x(&p1(k))), p(&y(&p2(k))))))
            }
            Add | Sub | Mul | Div | Pow => self.arith(op, a, b)?,
        }))
    }
    fn arith(&mut self, op: BinOp, a: Num, b: Num) -> R<Num> {
        use BinOp::*;
        let class = self.result_class(a.class, b.class)?;
        if a.im.is_some() || b.im.is_some() {
            let class = if class == Class::Double { class } else { return self.fail("complex numbers must be of class double in generated code.") };
            let simple = matches!(op, Add | Sub);
            let (a, b) = if simple { (a, b) } else { (self.once(&a), self.once(&b)) };
            let (d, p1, p2) = self.spread(&a, &b)?;
            let (ar, ai, br, bi) = (a.num(), a.dim(), b.num(), b.dim());
            let (cb, ca) = (b.im.is_some(), a.im.is_some());
            if op == Pow {
                if b.value() == Some(2.0) {
                    return self.arith(Mul, a.clone(), a);
                }
                return self.fail("powers of complex numbers other than 2 are not supported in generated code.");
            }
            if op == Div && cb {
                // Both parts come from one call.
                let n: usize = d.iter().product();
                let (r, i) = (self.unique("v1_re"), self.unique("v1_im"));
                for c in [&r, &i] {
                    self.f.decls.push((c.clone(), if n == 1 { format!("real_T {c};") } else { format!("real_T {c}[{n}];") }));
                }
                let at = |c: &str| if n == 1 { format!("&{c}") } else { format!("&{c}[i]") };
                let (k, q) = (p1("i"), p2("i"));
                let t = looped(n, "i", &format!("rt_quotient({}, {}, {}, {}, {}, {});\n", ar(&k), ai(&k), br(&q), bi(&q), at(&r), at(&i)));
                self.mark(&r.clone(), &t);
                return Ok(Self::stored(r, i, &Ty { complex: true, ..Ty::new(d, class) }));
            }
            let part = move |im: bool| -> El {
                let (ar, ai, br, bi, p1, p2) = (ar.clone(), ai.clone(), br.clone(), bi.clone(), p1.clone(), p2.clone());
                Rc::new(move |k| {
                    let (k, q) = (p1(k), p2(k));
                    let (a, b, c, d) = (p(&ar(&k)), p(&ai(&k)), p(&br(&q)), p(&bi(&q)));
                    match (op, im) {
                        (Add, false) => format!("{a} + {c}"),
                        (Add, _) => format!("{b} + {d}"),
                        (Sub, false) => format!("{a} - {c}"),
                        (Sub, _) => format!("{b} - {d}"),
                        (Div, false) => format!("{a} / {c}"),
                        (Div, _) => format!("{b} / {c}"),
                        (_, false) if ca && cb => format!("{a} * {c} - {b} * {d}"),
                        (_, false) => format!("{a} * {c}"),
                        _ if ca && cb => format!("{a} * {d} + {b} * {c}"),
                        _ if ca => format!("{b} * {c}"),
                        _ => format!("{a} * {d}"),
                    }
                })
            };
            return Ok(Num { im: Some(part(true)), ..Num::new(d, class, part(false)) });
        }
        let whole = |n: &Num| n.value().filter(|v| v.fract() == 0.0 && v.abs() < 1e6).map(|v| v as i64);
        let aff = match (op, &a.aff, &b.aff, whole(&a), whole(&b)) {
            _ if class != Class::Double => None,
            (Add, Some(x), _, _, Some(k)) | (Add, _, Some(x), Some(k), _) => Some(Affine { add: x.add + k, ..x.clone() }),
            (Sub, Some(x), _, _, Some(k)) => Some(Affine { add: x.add - k, ..x.clone() }),
            (Sub, _, Some(x), Some(k), _) => Some(Affine { add: k - x.add, mul: -x.mul, ..x.clone() }),
            (Mul, Some(x), _, _, Some(k)) | (Mul, _, Some(x), Some(k), _) if k != 0 => Some(Affine { add: x.add * k, mul: x.mul * k, ..x.clone() }),
            _ => None,
        };
        let pos = a.pos && b.pos && op != Sub;
        let mut r = match op {
            Add => self.zip(&a, &b, class, |x, y| format!("{x} + {}", p(y)))?,
            Sub => self.zip(&a, &b, class, |x, y| format!("{x} - {}", p(y)))?,
            Mul => self.zip(&a, &b, class, |x, y| format!("{} * {}", p(x), p(y)))?,
            Div => self.zip(&a, &b, class, |x, y| format!("{} / {}", p(x), p(y)))?,
            _ => match b.value() {
                Some(v) if v == 2.0 => {
                    let a = self.once(&a);
                    let mut r = self.zip(&a, &b, class, |x, _| format!("{} * {}", p(x), p(x)))?;
                    r.pos = true;
                    return Ok(r);
                }
                Some(v) if v == 0.5 => {
                    let ok = a.pos;
                    self.zip(&a, &b, class, move |x, _| if ok { format!("pow({x}, 0.5)") } else { format!("rt_pow({x}, 0.5)") })?
                }
                Some(v) if v.fract() == 0.0 && v.abs() < 64.0 => {
                    let n = v as i64;
                    self.zip(&a, &b, class, move |x, _| format!("rt_powi({x}, {n})"))?
                }
                _ => self.zip(&a, &b, class, |x, y| format!("rt_pow({x}, {y})"))?,
            },
        };
        (r.aff, r.pos) = (aff, pos);
        Ok(r)
    }
    /// Values as conditions; NaN is neither.
    fn truth(&mut self, n: &Num) -> Num {
        if n.class == Class::Logical {
            return n.clone();
        }
        let (f, float) = (n.num(), n.class.is_float());
        Num::new(n.dims.clone(), Class::Logical, Rc::new(move |k| if float { format!("rt_bool({})", f(k)) } else { format!("{} != 0.0", p(&f(k))) }))
    }
    /// Read the elements in another order; -1 stands for zero.
    fn moved(&mut self, n: &Num, pos: Vec<i64>, dims: Vec<usize>) -> Num {
        if let Some(t) = &n.konst {
            let get = |v: &Vec<f64>| pos.iter().map(|k| if *k < 0 { 0.0 } else { v[*k as usize] }).collect::<Vec<_>>();
            let t = Tensor { dims: full(&dims), re: get(&t.re), im: t.im.as_ref().map(get), class: t.class };
            return self.konst(t);
        }
        if pos.is_empty() {
            return self.konst(Tensor::with_class(dims, vec![], n.class));
        }
        let step = if pos.len() > 1 { pos[1] - pos[0] } else { 0 };
        let line = pos.iter().enumerate().all(|(k, v)| *v >= 0 && *v == pos[0] + step * k as i64);
        let hole = pos.iter().any(|v| *v < 0);
        let at: El = if line {
            let a = pos[0];
            Rc::new(move |k| by(k, |k| (a + step * k as i64) as usize, |k| offset(step, k, a)))
        } else {
            let c = self.unique("at1");
            let list: Vec<String> = pos.iter().map(|v| v.to_string()).collect();
            self.f.decls.push((c.clone(), format!("static const int_T {c}[{}] = {{ {} }};", pos.len(), wrapped(&list))));
            let q = pos.clone();
            Rc::new(move |k| match lit(k) { Some(k) => q[k].to_string(), None => format!("{c}[{k}]") })
        };
        let n = if n.plain || pos.iter().collect::<HashSet<_>>().len() == pos.len() { n.clone() } else { self.once(n) };
        let zero = if n.class == Class::Logical { "0" } else { "0.0" };
        let go = |f: El| -> El {
            let at = at.clone();
            Rc::new(move |k| {
                let i = at(k);
                if i == "-1" { zero.into() } else if hole && lit(&i).is_none() { format!("({i} < 0 ? {zero} : {})", f(&i)) } else { f(&i) }
            })
        };
        Num { im: n.im.clone().map(|f| go(f)), plain: n.plain, pos: n.pos, ..Num::new(dims, n.class, go(n.re.clone())) }
    }
    fn turn(&mut self, n: &Num) -> Num {
        let (r, c) = (n.dims[0], n.dims[1]);
        if n.vector() && n.konst.is_none() {
            return Num { dims: vec![c, r], aff: None, ..n.clone() };
        }
        let pos = (0..r).flat_map(|i| (0..c).map(move |j| (i + j * r) as i64)).collect();
        let n = self.once(n);
        if n.konst.is_some() || r * c < 2 {
            return self.moved(&n, pos, vec![c, r]);
        }
        let at = move |k: &str| by(k, |k| (k % c) * r + k / c, |k| format!("{k} % {c} * {r} + {k} / {c}"));
        let go = |f: El| -> El { Rc::new(move |k| f(&at(k))) };
        Num { im: n.im.clone().map(go), plain: true, pos: n.pos, ..Num::new(vec![c, r], n.class, go(n.re.clone())) }
    }
    fn matmul(&mut self, a: &Num, b: &Num) -> R<Num> {
        if a.dims.len() > 2 || b.dims.len() > 2 || a.dims[1] != b.dims[0] {
            return self.fail(&format!("matrices of size {} and {} cannot be multiplied.", dims_str(&a.dims, "x"), dims_str(&b.dims, "x")));
        }
        if a.class.is_int() || b.class.is_int() {
            return self.fail("products of integer matrices are not supported.");
        }
        let class = self.result_class(a.class, b.class)?;
        let (a, b) = (self.once(a), self.once(b));
        let (m, k, n) = (a.dims[0], a.dims[1], b.dims[1]);
        let cplx = a.im.is_some() || b.im.is_some();
        let ty = Ty { complex: cplx, ..Ty::new(vec![m, n], class) };
        let c = self.unique("v1");
        let to = if cplx { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) };
        for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty()) {
            self.f.decls.push((c.clone(), if m * n == 1 { format!("{} {c};", ctype(class)) } else { format!("{} {c}[{}];", ctype(class), m * n) }));
        }
        let at = |c: &str| if m * n == 1 { c.to_string() } else { format!("{c}[{}]", index2("i", "j", m, n)) };
        let (ia, ib) = (index2("i", "q", m, k), index2("q", "j", k, n));
        let (ar, br) = (p(&a.d(&ia)), p(&b.d(&ib)));
        let mut sum = format!("sum += {ar} * {br};\n");
        let store = |v: &str| if class == Class::Single { format!("(real32_T){v}") } else { v.to_string() };
        let mut done = format!("{} = {};\n", at(&to.0), store("sum"));
        let mut begin = String::from("real_T sum = 0.0;\n");
        if cplx {
            let (ai, bi) = (p(&a.dim()(&ia)), p(&b.dim()(&ib)));
            sum = format!("sum += {ar} * {br} - {ai} * {bi};\nsum_im += {ar} * {bi} + {ai} * {br};\n");
            begin += "real_T sum_im = 0.0;\n";
            done += &format!("{} = {};\n", at(&to.1), store("sum_im"));
        }
        let inner = format!("{begin}{}{done}", looped(k, "q", &sum).replace("q < 1;", "q < 1;"));
        let body = fold(n, "j", &fold(m, "i", &(if k == 1 { begin + &sum.replace("[q", "[0") + &done } else { inner })));
        let body = if m * n == 1 { format!("{{\n{body}}}\n") } else { body };
        self.mark(&to.0.clone(), &body);
        Ok(Self::stored(to.0, to.1, &ty))
    }
    fn solve(&mut self, a: &Num, b: &Num) -> R<Num> {
        self.real(&[a, b])?;
        let n = a.dims[0];
        if a.dims.len() > 2 || a.dims[1] != n || b.dims.len() > 2 || b.dims[0] != n {
            return self.fail("only square systems of equations are supported in generated code.");
        }
        let class = self.result_class(a.class, b.class)?;
        let as_double = |x: &Num| Num { class: Class::Double, konst: None, re: x.num(), base: None, plain: false, ..x.clone() };
        let (x, y) = (self.tmp(&as_double(a)), self.tmp(&as_double(b)));
        let m = b.dims[1];
        let base = |v: &Num| v.base.clone().map_or_else(|| format!("&{}", v.d("0")), |b| b.0);
        let t = format!("rt_solve({}, {}, {n}, {m});\n", base(&x), base(&y));
        self.emit(&t);
        Ok(if class == Class::Double { y } else { Self::fitted(y.dims.clone(), class, y.num()) })
    }
    fn eval(&mut self, e: &Expr) -> R<V> {
        Ok(match e {
            Expr::Num(v, _) => self.from_value(v)?,
            Expr::Str(_, s, _) => V::Str(s.as_str().into()),
            Expr::Colon => V::Colon,
            Expr::Paren(a) | Expr::Plus(a) => self.eval(a)?,
            Expr::Ident(n) => match self.read(n)? {
                Some(v) => v,
                None => self.call(n, vec![], 1)?.into_iter().next().map_or_else(|| self.fail(&format!("'{n}' gives no value.")), Ok)?,
            },
            Expr::End => {
                let Some((d, k, n)) = self.ends.last().cloned() else { return self.fail("'end' is only valid in an index.") };
                let v = if k + 1 == n { d[k.min(d.len())..].iter().product::<usize>() } else { d.get(k).copied().unwrap_or(1) };
                self.scalar(v as f64)
            }
            Expr::Neg(a) => {
                let a = self.num(a)?;
                self.negate(&a)?
            }
            Expr::Not(a) => {
                let a = self.num(a)?;
                self.not(&a)?
            }
            Expr::Transpose(a, conj) => {
                let a = self.num(a)?;
                if a.dims.len() > 2 {
                    return self.fail("an array with more than two dimensions cannot be transposed.");
                }
                let r = self.turn(&a);
                V::Num(if *conj { self.conj(&r) } else { r })
            }
            Expr::Binary(op, a, b) => {
                let (a, b) = (self.eval(a)?, self.eval(b)?);
                self.binary(*op, a, b)?
            }
            Expr::AndAnd(a, b) | Expr::OrOr(a, b) => {
                let and = matches!(e, Expr::AndAnd(..));
                let x = self.cond(a)?;
                if (x == "0") == and && (x == "0" || x == "1") {
                    return self.known_truth(!and);
                }
                let old = std::mem::take(&mut self.f.out);
                let before = self.f.env.clone();
                let y = self.cond(b)?;
                let mut more = std::mem::replace(&mut self.f.out, old);
                if x == "1" || x == "0" {
                    self.emit(&more);
                    if y == "1" || y == "0" {
                        return self.known_truth(y == "1");
                    }
                    return Ok(V::Num(Num::new(vec![1, 1], Class::Logical, Rc::new(move |_| y.clone()))));
                }
                let mut o = Num::new(vec![1, 1], Class::Logical, Rc::new(|_| String::new()));
                if more.is_empty() {
                    if y == "0" || y == "1" {
                        if (y == "1") == and {
                            o.re = Rc::new(move |_| x.clone());
                            return Ok(V::Num(o));
                        }
                    }
                    let c = if and { "&&" } else { "||" };
                    o.re = Rc::new(move |_| format!("{} {c} {}", p(&x), p(&y)));
                    return Ok(V::Num(o));
                }
                // The second part needs statements of its own, which run only if it counts.
                self.f.env = before;
                let c = self.unique("on1");
                self.f.decls.push((c.clone(), format!("boolean_T {c};")));
                more += &format!("{c} = {y};\n");
                self.emit(&format!("{c} = {x};\nif ({}{c}) {{\n{more}}}\n", if and { "" } else { "!" }));
                (o.re, o.plain) = (el(move |_| c.clone()), true);
                V::Num(o)
            }
            Expr::Range(a, s, b) => {
                let a = self.num(a)?;
                let s = match s { Some(s) => self.num(s)?, None => self.konst(Tensor::scalar(1.0)) };
                let b = self.num(b)?;
                self.range(&a, &s, &b)?
            }
            Expr::Matrix(rows) => {
                let mut v = vec![];
                for r in rows {
                    let mut o = vec![];
                    for e in r {
                        o.push(self.eval(e)?);
                    }
                    v.push(o);
                }
                self.concat(v)?
            }
            Expr::Index(a, args) => {
                if let Expr::Ident(n) = &**a {
                    match self.read(n)? {
                        Some(v) => return self.index(v, args),
                        None => {
                            if let ("isempty", [Expr::Ident(q)]) = (&**n, &args[..]) {
                                // A persistent variable is empty until it gets a value.
                                if let Some(Slot { home: Some((_, flag)), def: 1, .. }) = self.f.env.get(q).filter(|s| s.home.as_ref().is_some_and(|h| !h.1.is_empty())) {
                                    let f = flag.clone();
                                    return Ok(V::Num(Num::new(vec![1, 1], Class::Logical, Rc::new(move |_| format!("!{f}")))));
                                }
                            }
                            let args = self.args(args)?;
                            return self.call(n, args, 1)?.into_iter().next().map_or_else(|| self.fail(&format!("'{n}' gives no value.")), Ok);
                        }
                    }
                }
                let v = self.eval(a)?;
                self.index(v, args)?
            }
            Expr::Field(a, n) => match self.eval(a)? {
                V::Struct(f) => match f.into_iter().find(|x| x.0 == *n) {
                    Some(x) => x.1,
                    None => return self.fail(&format!("there is no field '{n}'.")),
                },
                _ => return self.fail(&format!("'{}' has no fields.", a.text())),
            },
            Expr::Anon(params, body) => {
                let mut c: Vec<(Rc<str>, V)> = vec![];
                let mut names = vec![];
                body.idents(&mut |n| if !params.contains(n) && !names.contains(n) { names.push(n.clone()) });
                for n in names {
                    if let Some(v) = self.read(&n)? {
                        // The value at this moment counts.
                        let v = match v { V::Num(n) if n.konst.is_none() => V::Num(self.tmp(&n)), v => v };
                        c.push((n, v));
                    }
                }
                V::Fun(Rc::new(Lambda::Anon(params.clone(), body.clone(), c)))
            }
            Expr::Handle(n) => {
                let u = self.f.ctx.as_ref().and_then(|c| c.funcs.borrow().get(n).cloned());
                V::Fun(Rc::new(Lambda::Named(n.clone(), u)))
            }
            Expr::Cell(rows) => {
                let w = rows.first().map_or(0, |r| r.len());
                if rows.iter().any(|r| r.len() != w) {
                    return self.fail("the rows of a cell array have different lengths.");
                }
                let mut o = vec![];
                for k in 0..w {
                    for r in rows {
                        let v = self.eval(&r[k])?;
                        o.push(self.frozen(v)?);
                    }
                }
                V::Cell(vec![rows.len(), w], Rc::new(o))
            }
            Expr::Brace(a, args) => {
                let v = self.eval(a)?;
                let mut o = self.pick(v, args)?.1;
                if o.len() != 1 {
                    return self.fail("one element of a cell array must be chosen here.");
                }
                o.remove(0)
            }
            Expr::DynField(..) | Expr::Super(..) => return self.fail(&format!("'{}' is not supported in generated code.", e.text())),
        })
    }
    fn known_truth(&mut self, v: bool) -> R<V> {
        Ok(V::Num(self.konst(Tensor::with_class(vec![1, 1], vec![v as u8 as f64], Class::Logical))))
    }
    fn negate(&mut self, a: &Num) -> R<V> {
        if let Some(t) = &a.konst {
            let r = ops::negate(&Value::Num(t.clone()))?;
            return self.from_value(&r);
        }
        let class = if a.class == Class::Logical { Class::Double } else { a.class };
        let go = |f: El| -> El { Rc::new(move |k| format!("-{}", p(&f(k)))) };
        let mut r = if class.is_int() { Self::fitted(a.dims.clone(), class, go(a.num())) } else { Num::new(a.dims.clone(), class, go(a.num())) };
        r.im = a.im.clone().map(go);
        r.aff = a.aff.clone().filter(|_| class == Class::Double).map(|x| Affine { mul: -x.mul, add: -x.add, ..x });
        Ok(V::Num(r))
    }
    fn not(&mut self, a: &Num) -> R<V> {
        if let Some(t) = &a.konst {
            let r = ops::not(&Value::Num(t.clone()))?;
            return self.from_value(&r);
        }
        self.real(&[a])?;
        let f = self.truth(a).re;
        Ok(V::Num(Num::new(a.dims.clone(), Class::Logical, Rc::new(move |k| format!("!{}", p(&f(k)))))))
    }
    fn conj(&mut self, a: &Num) -> Num {
        let im = a.im.clone().map(|f| -> El { Rc::new(move |k| format!("-{}", p(&f(k)))) });
        if im.is_none() { a.clone() } else { Num { im, konst: None, base: None, ..a.clone() } }
    }
    fn range(&mut self, a: &Num, s: &Num, b: &Num) -> R<V> {
        if [a, s, b].iter().any(|n| n.len() != 1 || n.im.is_some()) {
            return self.fail("a range needs real scalars.");
        }
        let class = self.result_class(a.class, b.class)?;
        if let (Some(x), Some(q), Some(y)) = (a.value(), s.value(), b.value()) {
            let t = ops::range(x, q, y)?;
            return Ok(V::Num(self.konst(t.fit_class(class))));
        }
        // Both ends move together, as in x(k:k+2).
        if let (Some(x), Some(q), Some(y)) = (&a.aff, s.value(), &b.aff) {
            if x.var == y.var && x.mul == y.mul && q != 0.0 {
                let n = (((y.add - x.add) as f64 / q).floor() + 1.0).max(0.0) as usize;
                if n == 0 {
                    return Ok(V::Num(self.konst(Tensor::new(vec![1, 0], vec![]))));
                }
                let f = a.num();
                let mut r = Num::new(vec![1, n], class, Rc::new(move |k| match lit(k) { Some(k) => format!("{} + {}", f("0"), num(q * k as f64)), None => format!("{} + {} * {k}", f("0"), num(q)) }));
                r.plain = true;
                // Remember where it begins for use as an index.
                r.aff = Some(Affine { count: x.count, ..x.clone() }).filter(|_| q == 1.0);
                return Ok(V::Num(r));
            }
        }
        self.fail("the length of a range must be known when the code is generated.")
    }
    fn concat(&mut self, rows: Vec<Vec<V>>) -> R<V> {
        if rows.iter().flatten().all(|v| matches!(v, V::Str(_))) && rows.len() == 1 {
            let s: String = rows[0].iter().map(|v| if let V::Str(s) = v { &**s } else { "" }).collect();
            return Ok(V::Str(s.into()));
        }
        if rows.iter().flatten().all(|v| self.known(v).is_some()) {
            let mut r = vec![];
            for row in &rows {
                let v: Vec<Value> = row.iter().map(|v| self.known(v).unwrap()).collect();
                r.push(crate::index::concat(1, v)?);
            }
            let r = crate::index::concat(0, r)?;
            return self.from_value(&r);
        }
        let mut grid: Vec<Vec<Num>> = vec![];
        for r in rows {
            let mut v = vec![];
            for x in r {
                let n = self.as_num(x)?;
                if n.len() > 0 {
                    v.push(n);
                }
            }
            if !v.is_empty() {
                grid.push(v);
            }
        }
        let all: Vec<&Num> = grid.iter().flatten().collect();
        if all.iter().any(|n| n.dims.len() > 2) {
            return self.fail("only matrices can be joined in generated code.");
        }
        let class = all.iter().map(|n| n.class).reduce(|a, b| if a == b || a.is_int() { a } else if b.is_int() { b } else if a == Class::Single || b == Class::Single { Class::Single } else { Class::Double }).unwrap();
        let cols: Vec<usize> = grid.iter().map(|r| r.iter().map(|n| n.dims[1]).sum()).collect();
        let high: Vec<usize> = grid.iter().map(|r| r[0].dims[0]).collect();
        if cols.iter().any(|c| *c != cols[0]) || grid.iter().zip(&high).any(|(r, h)| r.iter().any(|n| n.dims[0] != *h)) {
            return self.fail("the sizes of the parts of a matrix do not fit together.");
        }
        let (r, c) = (high.iter().sum::<usize>(), cols[0]);
        if all.len() == 1 {
            return Ok(V::Num(all[0].clone()));
        }
        let ty = Ty { complex: all.iter().any(|n| n.im.is_some()), ..Ty::new(vec![r, c], class) };
        let n = self.unique("v1");
        let to = if ty.complex { (format!("{n}_re"), format!("{n}_im")) } else { (n, String::new()) };
        for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty()) {
            self.f.decls.push((c.clone(), format!("{} {c}[{}];", ctype(class), ty.numel())));
        }
        let (mut o, mut top) = (String::new(), 0);
        for (row, h) in grid.iter().zip(&high) {
            let mut left = 0;
            for n in row {
                let w = n.dims[1];
                let at = move |k: &str| -> String {
                    let start = top + left * r;
                    if w == 1 || *h == r { by(k, |k| start + k, |k| offset(1, k, start as i64)) } else if *h == 1 { by(k, |k| start + k * r, |k| offset(r as i64, k, start as i64)) } else { by(k, |k| start + k % h + k / h * r, |k| format!("{start} + {k} % {h} + {k} / {h} * {r}")) }
                };
                let v = self.into_class(n, class, &(n.re)("i"));
                let k = if n.len() == 1 { "0" } else { "i" };
                o += &looped(n.len(), "i", &format!("{}[{}] = {v};\n", to.0, at(k)));
                if ty.complex {
                    o += &looped(n.len(), "i", &format!("{}[{}] = {};\n", to.1, at(k), n.dim()("i")));
                }
                left += w;
            }
            top += h;
        }
        self.mark(&to.0.clone(), &o);
        Ok(V::Num(Self::stored(to.0, to.1, &ty)))
    }

    // ---- indexing ----

    /// Position of an element, counted from 0.
    fn pos(&mut self, n: &Num, len: usize) -> String {
        if let Some(v) = n.value().filter(|v| *v >= 1.0 && *v <= len as f64 && v.fract() == 0.0) {
            return (v as usize - 1).to_string();
        }
        if let Some(a) = &n.aff {
            let (x, y) = (a.add - 1, a.mul.saturating_mul(a.count - 1).saturating_add(a.add - 1));
            if x.min(y) >= 0 && x.max(y) < len as i64 {
                return offset(a.mul, &a.var, a.add - 1);
            }
        }
        if n.class == Class::Logical {
            return format!("({} ? 0 : rt_index(0.0, {len}))", p(&(n.re)("0")));
        }
        format!("rt_index({}, {len})", n.d("0"))
    }
    /// Arguments of a call; `c{:}` stands for several.
    fn args(&mut self, args: &[Expr]) -> R<Vec<V>> {
        let mut o = vec![];
        for e in args {
            match e {
                Expr::Brace(a, k) => {
                    let v = self.eval(a)?;
                    o.extend(self.pick(v, k)?.1);
                }
                e => o.push(self.eval(e)?),
            }
        }
        Ok(o)
    }
    /// A value that does not follow later changes of variables.
    fn frozen(&mut self, v: V) -> R<V> {
        Ok(match v {
            V::Num(n) if n.konst.is_none() && n.len() > 0 => V::Num(self.tmp(&n)),
            V::Struct(f) => V::Struct(f.into_iter().map(|(n, v)| Ok((n, self.frozen(v)?))).collect::<R<_>>()?),
            V::Colon => return self.fail("':' cannot be stored in a cell array."),
            v => v,
        })
    }
    /// The places that constant subscripts choose from `n` elements.
    fn places(&mut self, dims: &[usize], args: &[Expr]) -> R<(Vec<usize>, Vec<usize>)> {
        let subs = self.subs(dims, args)?;
        let Some(a) = subs.iter().map(|s| if let V::Colon = s { Some(":".into()) } else { self.known(s) }).collect::<Option<Vec<Value>>>() else {
            return self.fail("elements of a cell array must be chosen by constants in generated code.");
        };
        let all = Value::Num(Rc::new(Tensor::new(dims.to_vec(), (0..dims.iter().product::<usize>()).map(|k| k as f64).collect())));
        let r = self.g.it.index_value(&all, &a).or_else(|e| self.fail(&e.msg))?;
        let t = r.tensor()?;
        Ok((t.dims.clone(), t.re.iter().map(|v| *v as usize).collect()))
    }
    /// Elements of a cell array.
    fn pick(&mut self, v: V, args: &[Expr]) -> R<(Vec<usize>, Vec<V>)> {
        let V::Cell(d, c) = v else { return self.fail("braces are for cell arrays only.") };
        let (d, k) = self.places(&d, args)?;
        Ok((d, k.into_iter().map(|k| c[k].clone()).collect()))
    }
    fn subs(&mut self, dims: &[usize], args: &[Expr]) -> R<Vec<V>> {
        let mut o = vec![];
        for (k, e) in args.iter().enumerate() {
            self.ends.push((dims.to_vec(), k, args.len()));
            let v = self.eval(e);
            self.ends.pop();
            o.push(match v? { V::Str(s) if &*s == ":" => V::Colon, v => v });
        }
        Ok(o)
    }
    /// For each subscript: how many elements it chooses, and their positions.
    fn chosen(&mut self, dims: &[usize], subs: &[V]) -> R<Vec<(usize, El, Option<Vec<usize>>)>> {
        let mut d = dims.to_vec();
        let n = subs.len();
        if n < d.len() {
            let rest: usize = d[n - 1..].iter().product();
            d.truncate(n - 1);
            d.push(rest);
        }
        d.resize(n, 1);
        let mut o: Vec<(usize, El, Option<Vec<usize>>)> = vec![];
        for (s, len) in subs.iter().zip(d) {
            o.push(match s {
                V::Colon => (len, Rc::new(|k| k.into()), Some((0..len).collect())),
                V::Num(s) => {
                    if s.im.is_some() {
                        return self.fail("an index must be real.");
                    }
                    if let Some(t) = &s.konst {
                        let v: Vec<f64> = if t.class == Class::Logical { t.re.iter().enumerate().filter(|x| *x.1 != 0.0).map(|x| x.0 as f64 + 1.0).collect() } else { t.re.clone() };
                        if v.iter().any(|v| *v < 1.0 || *v > len as f64 || v.fract() != 0.0) {
                            if s.len() == 1 {
                                let i = format!("rt_index({}, {len})", num(v.first().copied().unwrap_or(0.0)));
                                o.push((1, Rc::new(move |_| i.clone()), None));
                                continue;
                            }
                            return self.fail(&format!("an index is out of range; there are {len} elements."));
                        }
                        let v: Vec<usize> = v.iter().map(|v| *v as usize - 1).collect();
                        let q: Vec<i64> = v.iter().map(|v| *v as i64).collect();
                        let step = if q.len() > 1 { q[1] - q[0] } else { 0 };
                        let f: El = if q.iter().enumerate().all(|(k, x)| *x == q[0] + step * k as i64) {
                            let a = q.first().copied().unwrap_or(0);
                            Rc::new(move |k| by(k, |k| (a + step * k as i64) as usize, |k| offset(step, k, a)))
                        } else {
                            let c = self.unique("at1");
                            let list: Vec<String> = q.iter().map(|v| v.to_string()).collect();
                            self.f.decls.push((c.clone(), format!("static const int_T {c}[{}] = {{ {} }};", q.len(), wrapped(&list))));
                            Rc::new(move |k| match lit(k) { Some(k) => q[k].to_string(), None => format!("{c}[{k}]") })
                        };
                        (v.len(), f, Some(v))
                    } else if s.class == Class::Logical && s.len() > 1 {
                        return self.fail("the number of elements a condition chooses is not known when the code is generated.");
                    } else if s.len() == 1 {
                        let i = self.pos(s, len);
                        (1, Rc::new(move |_| i.clone()), None)
                    } else {
                        let first = s.aff.as_ref().map(|a| Num { dims: vec![1, 1], aff: Some(a.clone()), ..s.clone() });
                        match first.map(|f| self.pos(&f, len.saturating_sub(s.len() - 1))).filter(|i| !i.contains("rt_index")) {
                            // A window that surely lies inside.
                            Some(i) => (s.len(), el(move |k| match k { "0" => i.clone(), k => format!("{i} + {k}") }), None),
                            None => {
                                let s = self.once(s);
                                let f = s.num();
                                (s.len(), Rc::new(move |k| format!("rt_index({}, {len})", f(k))), None)
                            }
                        }
                    }
                }
                _ => return self.fail("an index must be a number."),
            });
        }
        Ok(o)
    }
    fn index(&mut self, v: V, args: &[Expr]) -> R<V> {
        let n = match v {
            V::Num(n) => n,
            V::Fun(f) => {
                let a = self.args(args)?;
                return self.apply(&f, a, 1)?.into_iter().next().map_or_else(|| self.fail("the function gives no value."), Ok);
            }
            v if args.is_empty() => return Ok(v),
            V::Cell(..) => {
                let (d, c) = self.pick(v, args)?;
                return Ok(V::Cell(d, Rc::new(c)));
            }
            V::Struct(_) => {
                let s = self.subs(&[1, 1], args)?;
                if s.iter().all(|s| matches!(s, V::Num(n) if n.value() == Some(1.0))) {
                    return Ok(v);
                }
                return self.fail("arrays of structures are not supported in generated code.");
            }
            _ => return self.fail("this value cannot be indexed in generated code."),
        };
        if args.is_empty() {
            return Ok(V::Num(n));
        }
        let subs = self.subs(&n.dims.clone(), args)?;
        if let (Some(x), true) = (&n.konst, subs.iter().all(|s| matches!(s, V::Colon) || self.known(s).is_some())) {
            let a: Vec<Value> = subs.iter().map(|s| self.known(s).unwrap_or(":".into())).collect();
            let x = Value::Num(x.clone());
            let r = self.g.it.index_value(&x, &a).or_else(|e| self.fail(&e.msg))?;
            return self.from_value(&r);
        }
        // Size of the result.
        let dims = match &subs[..] {
            [V::Colon] => vec![n.len(), 1],
            [V::Num(s)] => {
                let m = if s.class == Class::Logical { s.konst.as_ref().map_or(s.len(), |t| t.re.iter().filter(|v| **v != 0.0).count()) } else { s.len() };
                if s.vector() && n.vector() && n.len() != 1 { if n.dims[0] == 1 { vec![1, m] } else { vec![m, 1] } } else if s.class == Class::Logical && s.len() > 1 { if s.dims[0] == 1 { vec![1, m] } else { vec![m, 1] } } else { s.dims.clone() }
            }
            _ => vec![],
        };
        let ch = self.chosen(&n.dims.clone(), &subs)?;
        let dims = if dims.is_empty() { ch.iter().map(|c| c.0).collect() } else { dims };
        let total: usize = ch.iter().map(|c| c.0).product();
        if total == 0 {
            return Ok(V::Num(self.konst(Tensor::with_class(full(&dims), vec![], n.class))));
        }
        let mut steps = vec![1usize];
        for k in 1..ch.len() {
            steps.push(steps[k - 1] * n.dims.get(k - 1).copied().unwrap_or(1));
        }
        if ch.iter().all(|c| c.2.is_some()) {
            // All positions are known.
            let mut pos = vec![0i64];
            for (c, s) in ch.iter().zip(&steps) {
                pos = c.2.as_ref().unwrap().iter().flat_map(|i| pos.iter().map(move |b| b + (i * s) as i64)).collect();
            }
            return Ok(V::Num(self.moved(&n, pos, dims)));
        }
        let n = self.once(&n);
        let wide: Vec<usize> = (0..ch.len()).filter(|k| ch[*k].0 > 1).collect();
        let sum = |at: &dyn Fn(usize) -> String| -> String {
            let mut lits = 0;
            let mut t = vec![];
            for (k, s) in steps.iter().enumerate() {
                let i = (ch[k].1)(&at(k));
                match lit(&i) {
                    Some(v) => lits += v * s,
                    None if *s == 1 => t.push(i),
                    None => t.push(format!("{} * {s}", p(&i))),
                }
            }
            if lits > 0 || t.is_empty() {
                t.push(lits.to_string());
            }
            t.join(" + ")
        };
        if wide.len() < 2 {
            let q = wide.first().copied();
            let parts: Vec<(El, usize)> = ch.iter().zip(&steps).map(|(c, s)| (c.1.clone(), *s)).collect();
            let at: El = Rc::new(move |k| {
                let (mut lits, mut t) = (0, vec![]);
                for (j, (f, s)) in parts.iter().enumerate() {
                    let i = f(if q == Some(j) { k } else { "0" });
                    match lit(&i) {
                        Some(v) => lits += v * s,
                        None if *s == 1 => t.push(i),
                        None => t.push(format!("{} * {s}", p(&i))),
                    }
                }
                if lits > 0 || t.is_empty() {
                    t.push(lits.to_string());
                }
                t.join(" + ")
            });
            let costly = at("i").contains("rt_index");
            if costly && n.len() == 1 {
                // One number is read without its index.
                let t = looped(total, "i", &format!("(void)({});\n", at("i")));
                self.emit(&t);
            }
            let go = |f: El| -> El {
                let at = at.clone();
                Rc::new(move |k| f(&at(k)))
            };
            return Ok(V::Num(Num { im: n.im.clone().map(go), plain: !costly, pos: n.pos, ..Num::new(dims, n.class, go(n.re.clone())) }));
        }
        // Several directions: collect the elements one after the other.
        let c = self.unique("v1");
        let ty = Ty { complex: n.im.is_some(), ..Ty::new(full(&dims), n.class) };
        let to = if ty.complex { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) };
        for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty()) {
            self.f.decls.push((c.clone(), format!("{} {c}[{total}];", ctype(ty.class))));
        }
        let i = sum(&|k| if ch[k].0 > 1 { format!("i{k}") } else { "0".into() });
        let v = self.into_class(&n, n.class, &(n.re)(&i));
        let mut b = format!("{}[n] = {v};\n", to.0);
        if ty.complex {
            b += &format!("{}[n] = {};\n", to.1, n.dim()(&i));
        }
        b += "n++;\n";
        for (k, c) in ch.iter().enumerate().filter(|c| c.1.0 > 1) {
            b = looped(c.0, &format!("i{k}"), &b);
        }
        self.mark(&to.0.clone(), &format!("{{\nint_T n = 0;\n{b}}}\n"));
        Ok(V::Num(Self::stored(to.0, to.1, &ty)))
    }
    /// `x(...) = v` where `to` is the place of x.
    fn put(&mut self, name: &str, to: &(String, String), ty: &Ty, args: &[Expr], v: Num) -> R<()> {
        let subs = self.subs(&ty.dims.clone(), args)?;
        let n = ty.numel();
        if v.im.is_some() && !ty.complex {
            return self.fail(&format!("complex numbers cannot go into the real array '{name}'."));
        }
        let keeps = v.class == ty.class || ty.class.is_int() || ty.class == Class::Single && !v.class.is_int() || ty.class == Class::Double && v.class == Class::Logical;
        if !keeps {
            return self.fail(&format!("'{name}' is of class {} and would change it to {}. Convert the value.", ty.class.name(), v.class.name()));
        }
        let v = if v.len() == 1 && v.konst.is_none() || Self::clash(&v, to) || v.im.is_some() { self.tmp(&v) } else { v };
        let set = |s: &mut Self, at: &str, k: &str| -> String {
            let t = s.into_class(&v, ty.class, &(v.re)(k));
            let place = |b: &str| match b.strip_prefix('&').and_then(|s| s.strip_suffix(']')) { Some(b) => format!("{b} + {at}]"), None if n == 1 => b.to_string(), None => format!("{b}[{at}]") };
            let mut o = format!("{} = {t};\n", place(&to.0));
            if ty.complex {
                o += &format!("{} = {};\n", place(&to.1), v.dim()(k));
            }
            o
        };
        if let [V::Num(m)] = &subs[..] {
            if m.class == Class::Logical && m.konst.is_none() {
                if m.len() != n && m.len() != 1 || v.len() != 1 {
                    return self.fail("a condition as index needs the size of the array, and a scalar on the right.");
                }
                let m = if Self::clash(m, to) { self.tmp(m) } else { m.clone() };
                let w = m.len();
                let b = set(self, if w == 1 { "0" } else { "i" }, "0");
                let t = looped(w, "i", &format!("if ({}) {{\n{b}}}\n", (m.re)("i")));
                self.mark(&to.0, &t);
                return Ok(());
            }
        }
        // Indices that read the array itself are taken first.
        let subs: Vec<V> = subs.into_iter().map(|s| match s { V::Num(m) if m.konst.is_none() && m.len() > 1 && Self::clash(&m, to) => V::Num(self.tmp(&m)), s => s }).collect();
        let ch = self.chosen(&ty.dims.clone(), &subs)?;
        let total: usize = ch.iter().map(|c| c.0).product();
        if v.len() != 1 && v.len() != total {
            return self.fail(&format!("{} values cannot replace {total} elements.", v.len()));
        }
        if total == 0 {
            return Ok(());
        }
        let mut step = 1;
        let (mut t, mut lits) = (vec![], 0);
        for (k, c) in ch.iter().enumerate() {
            let i = (c.1)(&if c.0 > 1 { format!("i{k}") } else { "0".into() });
            match lit(&i) {
                Some(v) => lits += v * step,
                None if step == 1 => t.push(i),
                None => t.push(format!("{} * {step}", p(&i))),
            }
            step *= ty.dims.get(k).copied().unwrap_or(1);
        }
        if lits > 0 || t.is_empty() {
            t.push(lits.to_string());
        }
        let count = v.len() > 1;
        let wide: Vec<usize> = (0..ch.len()).filter(|k| ch[*k].0 > 1).collect();
        // With one direction its counter serves for the values as well.
        let k = if !count { "0".to_string() } else if wide.len() == 1 { format!("i{}", wide[0]) } else { "n".into() };
        let at = t.join(" + ");
        let mut b = set(self, &at, &k);
        if n == 1 && at.contains("rt_index") {
            b = format!("(void)({at});\n{b}");
        }
        if k == "n" {
            b += "n++;\n";
        }
        for q in &wide {
            b = looped(ch[*q].0, &format!("i{q}"), &b);
        }
        if k == "n" {
            b = format!("{{\nint_T n = 0;\n{b}}}\n");
        }
        self.mark(&to.0, &b);
        Ok(())
    }

    // ---- functions ----

    fn apply(&mut self, f: &Rc<Lambda>, args: Vec<V>, nout: usize) -> R<Vec<V>> {
        match &**f {
            Lambda::Named(n, None) => self.call(n, args, nout),
            Lambda::Named(_, Some(u)) => self.user(u, args, nout, &[]),
            Lambda::Anon(params, body, captured) => {
                if args.len() > params.len() {
                    return self.fail("too many arguments for a function handle.");
                }
                let mut env = Env::new();
                for (n, v) in captured.iter().cloned().chain(params.iter().cloned().zip(args)) {
                    let v = match v { V::Num(n) => V::Num(self.once(&n)), v => v };
                    env.insert(n, Slot { ty: ty_of(&v), v, def: 2, lazy: false, home: None });
                }
                if self.stack.len() > 40 {
                    return self.fail("functions call each other too deeply.");
                }
                self.stack.push(0);
                let old = std::mem::replace(&mut self.f.env, env);
                let ends = std::mem::take(&mut self.ends);
                let r = match &**body {
                    // A call may give several values, or none.
                    Expr::Index(a, args) if nout > 1 => match &**a {
                        Expr::Ident(n) if !self.f.env.contains_key(n) => self.args(args).and_then(|a| self.call(n, a, nout)),
                        _ => self.eval(body).map(|v| vec![v]),
                    },
                    _ => self.eval(body).map(|v| vec![v]),
                };
                self.ends = ends;
                self.f.env = old;
                self.stack.pop();
                r
            }
        }
    }
    fn call(&mut self, n: &str, args: Vec<V>, nout: usize) -> R<Vec<V>> {
        if let Some(h) = self.host.clone().filter(|_| n == "chart_") {
            return h.ask(self, args, nout);
        }
        if n == "nargin" || n == "nargout" {
            let v = if n == "nargin" { self.f.counts.0 } else { self.f.counts.1 };
            return Ok(vec![self.scalar(v as f64)]);
        }
        let local = self.f.ctx.as_ref().and_then(|c| c.funcs.borrow().get(n).cloned());
        let found = match local {
            Some(u) => Some(u),
            None => self.g.it.declared(n)?,
        };
        if let Some(u) = found.as_ref().filter(|u| !u.ctx.lib) {
            return self.user(&u.clone(), args, nout, &[]);
        }
        if let Some(v) = self.builtin(n, args.clone(), nout)? {
            return Ok(v);
        }
        match found {
            // Constants are computed right away.
            Some(_) if nout > 0 && !IMPURE.contains(&format!(" {n} ")) && args.iter().all(|v| self.known(v).is_some()) => {
                let a = args.iter().map(|v| self.known(v).unwrap()).collect();
                let r = self.g.it.call(n, a, nout).or_else(|e| self.fail(&e.msg))?;
                r.iter().map(|v| self.from_value(v)).collect()
            }
            // Functions of the library that are themselves programs.
            Some(u) => self.user(&u, args, nout, &[]).map_err(|e| MError::new(&e.id, format!("{} It is needed for the function '{n}'.", e.msg))),
            None => self.fail(&format!("the function '{n}' is not supported in generated code.")),
        }
    }
    /// Call a function written in the language, translating it first if that has not been done.
    /// Results of the wanted types go straight to the places in `dst`.
    pub fn user(&mut self, u: &Rc<UserFunc>, args: Vec<V>, nout: usize, dst: &[Option<(String, Ty)>]) -> R<Vec<V>> {
        let d = u.def.clone();
        let count = args.len();
        let mut args = args;
        if d.params.last().is_some_and(|p| &**p == "varargin") {
            // What is too many goes into a cell array.
            let n = d.params.len() - 1;
            if args.len() >= n {
                let rest = args.split_off(n).into_iter().map(|v| self.frozen(v)).collect::<R<Vec<_>>>()?;
                args.push(V::Cell(vec![1, rest.len()], Rc::new(rest)));
            }
        }
        if args.len() > d.params.len() || d.outs.last().is_some_and(|p| &**p == "varargout") {
            return self.fail(&format!("'{}' is called with too many arguments, or gives a variable number of outputs.", d.name));
        }
        if nout > d.outs.len() {
            return self.fail(&format!("'{}' does not have {nout} outputs.", d.name));
        }
        self.memory(u)?;
        if !d.checks.is_empty() || !d.nested.is_empty() {
            return self.fail(&format!("'{}' has an arguments block or nested functions, which generated code does not support.", d.name));
        }
        let id = Rc::as_ptr(&u.def) as usize;
        if self.stack.contains(&id) {
            return self.fail(&format!("'{}' calls itself; recursion is not supported in generated code.", d.name));
        }
        let mut key = format!("{id}:{nout}:{count}");
        for a in args.iter().flat_map(elements) {
            key += &match a {
                V::Cell(d, _) => format!(",{{{d:?}"),
                V::Num(n) if n.konst.as_ref().is_some_and(|t| small(t)) => format!(",={}{:?}", n.class.name(), n.konst.as_ref().map(|t| (t.re[0].to_bits(), t.imag(0).to_bits()))),
                V::Num(_) => format!(",{}", ty_text(&ty_of(a))),
                V::Struct(_) => format!(",{:?}", parts(&ty_of(a))),
                V::Str(s) => format!(",'{s}'"),
                V::Fun(f) => {
                    if let Lambda::Anon(_, _, c) = &**f {
                        if c.iter().any(|(_, v)| self.known(v).is_none()) {
                            return self.fail("a function handle that uses variables cannot be passed to another function in generated code.");
                        }
                    }
                    format!(",{}", self.handle(f))
                }
                V::Colon => return self.fail("':' cannot be an argument."),
            };
        }
        let made = match self.g.done.get(&key) {
            Some(m) => m.clone(),
            None => {
                let m = self.translate(u, id, &args, count, nout)?;
                self.g.done.insert(key, m.clone());
                m
            }
        };
        // The call itself.
        let mut list = vec![];
        for a in args.iter().flat_map(elements).filter(|a| !matches!(a, V::Num(n) if n.konst.as_ref().is_some_and(|t| small(t)))) {
            for (path, t) in parts(&ty_of(a)) {
                let Some(n) = leaf(a, &path) else { continue };
                if n.len() == 0 {
                    continue;
                }
                let n = self.array(&n.clone());
                match (&n.base, n.len()) {
                    (Some((a, b)), 2..) => {
                        list.push(a.clone());
                        if t.complex {
                            list.push(b.clone());
                        }
                    }
                    _ => {
                        let v = self.into_class(&n, n.class, &(n.re)("0"));
                        list.push(v);
                        if t.complex {
                            list.push(n.dim()("0"));
                        }
                    }
                }
            }
        }
        if let [t] = &made.outs[..] {
            if by_value(t) {
                let c = format!("{}({})", made.name, list.join(", "));
                let class = t.class;
                let text = if matches!(class, Class::Double | Class::Logical) { c } else { format!("(real_T){c}") };
                let n = Num::new(vec![1, 1], class, Rc::new(move |_| text.clone()));
                // One call, one evaluation.
                return Ok(vec![V::Num(if dst.is_empty() { self.tmp(&n) } else { n })]);
            }
        }
        let mut r = vec![];
        for (k, t) in made.outs.iter().enumerate() {
            if let Some(Some((at, want))) = dst.get(k) {
                if t.bus.is_none() && !t.complex && !want.complex && want.bus.is_none() && t.numel() > 1 && t.numel() == want.numel() && t.class == want.class {
                    list.push(at.clone());
                    r.push(V::Num(Self::stored(at.clone(), String::new(), t)));
                    continue;
                }
            }
            let mut v = vec![];
            for (path, t) in parts(t) {
                let c = self.unique(&std::iter::once("v1".to_string()).chain(path.iter().cloned()).collect::<Vec<_>>().join("_"));
                let to = if t.complex { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) };
                for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty()) {
                    self.f.decls.push((c.clone(), if t.numel() == 1 { format!("{} {c};", ctype(t.class)) } else { format!("{} {c}[{}];", ctype(t.class), t.numel()) }));
                    list.push(if t.numel() == 1 { format!("&{c}") } else { c.clone() });
                }
                v.push((path, V::Num(Self::stored(to.0, to.1, &t))));
            }
            r.push(gather(t, &mut v.into_iter()));
        }
        self.emit(&format!("{}({});\n", made.name, list.join(", ")));
        for (r, t) in r.iter_mut().zip(&made.same) {
            if let Some(t) = t.as_ref().filter(|t| t.re.len() <= 16) {
                *r = V::Num(self.konst((**t).clone()));
            }
        }
        Ok(r)
    }
    /// Text that tells handles of functions apart.
    fn handle(&self, f: &Lambda) -> String {
        match f {
            Lambda::Named(n, u) => format!("@{n}:{}", u.as_ref().map_or(0, |u| Rc::as_ptr(&u.def) as usize)),
            Lambda::Anon(q, b, c) => format!("@({}){}{:?}", q.join(","), b.text(), c.iter().map(|(n, v)| match v {
                V::Fun(f) => format!("{n}={}", self.handle(f)),
                v => format!("{n}={:?}", self.known(v).and_then(|v| v.tensor().ok().map(|t| (t.class.name(), t.dims.clone(), t.re.iter().chain(t.im.iter().flatten()).map(|v| v.to_bits()).collect::<Vec<_>>())))),
            }).collect::<Vec<_>>()),
        }
    }
    /// Write a C function for these types of arguments.
    fn translate(&mut self, u: &Rc<UserFunc>, id: usize, args: &[V], count: usize, nout: usize) -> R<Made> {
        let d = u.def.clone();
        let piece = self.host.as_ref().and_then(|h| h.piece(id));
        let base = if let Some(p) = &piece { p.name.clone() } else if self.f.name.is_empty() { format!("{}_{}", self.g.name[self.i], d.name) } else { d.name.to_string() };
        let name = self.g.unique(&base);
        let mut f = Frame { live: true, ctx: Some(u.ctx.clone()), counts: (count, nout), func: id, name: d.name.to_string(), ..Default::default() };
        f.outs = d.outs.iter().take(piece.as_ref().map_or(nout.max(1), |p| p.outs)).cloned().collect();
        let old = std::mem::replace(&mut self.f, f);
        let ends = std::mem::take(&mut self.ends);
        self.stack.push(id);
        self.g.alive.push(u.def.clone());
        self.f.names.insert(self.g.m.clone());
        let note = piece.as_ref().map(|p| p.note.clone());
        for (n, v) in piece.map_or(vec![], |p| p.vars) {
            let slot = match v {
                Var::Fixed(v) => {
                    let v = self.from_value(&v)?;
                    Slot { ty: ty_of(&v), v, def: 2, lazy: true, home: None }
                }
                Var::Text(t) => Slot { v: V::Num(Num { plain: true, ..Num::new(vec![1, 1], Class::Double, el(move |_| t.clone())) }), ty: Ty { dims: vec![1, 1], ..Ty::one() }, def: 2, lazy: true, home: None },
                Var::Data(at, ty, how) => {
                    self.f.data.insert(n.clone(), how);
                    let (home, ty) = (Some((at, String::new())), deep(&ty));
                    Slot { v: self.refer(&n, &home, &mut vec![], &ty), ty, def: 2, lazy: false, home }
                }
            };
            self.f.env.insert(n, slot);
        }
        let mut list = vec![];
        let mut given = vec![];
        for (n, a) in d.params.iter().zip(args) {
            let v = self.param(n, a, &mut list, &mut given)?;
            self.f.env.insert(n.clone(), Slot { ty: ty_of(&v), v, def: 2, lazy: true, home: None });
        }
        // Arguments that are changed get a place of their own.
        let r = self.block(&d.body).and_then(|_| if self.f.live { self.exit() } else { Ok(()) });
        self.stack.pop();
        self.ends = ends;
        let f = std::mem::replace(&mut self.f, old);
        r?;
        let outs = f.result.clone().unwrap_or_default();
        let value = matches!(&outs[..], [t] if by_value(t));
        if !value {
            for (n, t) in f.outs.iter().zip(&outs) {
                for (path, t) in parts(t) {
                    for q in if t.complex { vec!["_re", "_im"] } else { vec![""] } {
                        list.push(format!("{} *{}{q}", ctype(t.class), out_name(n, &path)));
                    }
                }
            }
        }
        let (decls, body) = clean(&f.decls, &f.out);
        let body = body.replace("\u{4}", if value { "return 0;\n" } else { "return;\n" });
        let unused: String = given.iter().filter(|n| !word_at(&body, n)).map(|n| format!("(void){n};\n")).collect();
        let body = body.strip_suffix("return;\n").unwrap_or(&body);
        let ret = if value { ctype(outs[0].class) } else { "void" };
        let of = quiet(&self.g.s.nodes[self.i].path);
        let head = note.map_or(format!("Function {} of '{of}'", d.name), |n| quiet(&n));
        let text = format!("/* {head} */\nstatic {ret} {name}({})\n{{\n{decls}{unused}{body}}}\n", if list.is_empty() { "void".to_string() } else { list.join(", ") });
        self.g.fns.push(text);
        Ok(Made { name, outs, same: f.same })
    }
    /// What an argument is called inside of the function.
    fn param(&mut self, n: &str, a: &V, list: &mut Vec<String>, given: &mut Vec<String>) -> R<V> {
        Ok(match a {
            V::Num(k) if k.konst.as_ref().is_some_and(|t| small(t)) => {
                let t = (**k.konst.as_ref().unwrap()).clone();
                V::Num(self.konst(t))
            }
            V::Num(_) | V::Struct(_) => {
                let ty = ty_of(a);
                let mut v = vec![];
                for (path, t) in parts(&ty) {
                    let c = self.unique(&std::iter::once(n.to_string()).chain(path.iter().cloned()).collect::<Vec<_>>().join("_"));
                    let to = if t.complex { (format!("{c}_re"), format!("{c}_im")) } else { (c, String::new()) };
                    for c in [&to.0, &to.1].into_iter().filter(|c| !c.is_empty() && t.numel() > 0) {
                        list.push(if t.numel() == 1 { format!("{} {c}", ctype(t.class)) } else { format!("const {} *{c}", ctype(t.class)) });
                        given.push(c.clone());
                    }
                    v.push((path, V::Num(Self::stored(to.0, to.1, &t))));
                }
                gather(&ty, &mut v.into_iter())
            }
            V::Fun(f) => match &**f {
                // Its constants belong to the calling function.
                Lambda::Anon(q, b, c) => {
                    let mut o = vec![];
                    for (n, v) in c {
                        let k = self.known(v).unwrap_or(Value::empty());
                        o.push((n.clone(), self.from_value(&k)?));
                    }
                    V::Fun(Rc::new(Lambda::Anon(q.clone(), b.clone(), o)))
                }
                _ => a.clone(),
            },
            V::Cell(d, c) => {
                let mut o = vec![];
                for (k, v) in c.iter().enumerate() {
                    o.push(self.param(&format!("{n}_{}", k + 1), v, list, given)?);
                }
                V::Cell(d.clone(), Rc::new(o))
            }
            v => v.clone(),
        })
    }
    /// Hand over the results and leave the function.
    fn exit(&mut self) -> R<()> {
        let outs = self.f.outs.clone();
        let mut v = vec![];
        for n in &outs {
            match self.read(n)? {
                Some(x) => v.push(x),
                None if self.f.counts.1 == 0 => {}
                None => return self.fail(&format!("the output '{n}' is not set.")),
            }
        }
        if v.len() < outs.len() {
            // It was called as a statement and gives nothing.
            v.clear();
        }
        let ty: Vec<Ty> = v.iter().map(ty_of).collect();
        if ty.iter().any(|t| parts(t).iter().any(|t| t.1.class == Class::Char || t.1.numel() == 0)) {
            return self.fail("an output is empty, a text or a function handle, which generated code does not support.");
        }
        if self.f.result.get_or_insert(ty.clone()) != &ty {
            return self.fail("the size or class of an output depends on the way the program takes.");
        }
        let now = v.iter().map(|v| if let V::Num(n) = v { n.konst.clone() } else { None }).collect::<Vec<_>>();
        if self.f.same.is_empty() {
            self.f.same = now;
        } else {
            for (a, b) in self.f.same.iter_mut().zip(now) {
                let alike = matches!((&*a, &b), (Some(a), Some(b)) if a.dims == b.dims && a.im.is_none() && b.im.is_none() && a.re.iter().zip(&b.re).all(|(a, b)| a.to_bits() == b.to_bits()));
                if !alike {
                    *a = None;
                }
            }
        }
        if let ([t], [V::Num(n)]) = (&ty[..], &v[..]) {
            if by_value(t) {
                let x = self.into_class(n, t.class, &(n.re)("0"));
                self.emit(&format!("return {x};\n"));
                self.f.live = false;
                return Ok(());
            }
        }
        for ((n, t), v) in outs.iter().zip(&ty).zip(&v) {
            for (path, t) in parts(t) {
                let q = leaf(v, &path).unwrap().clone();
                let c = out_name(n, &path);
                let star = |c: String| if t.numel() == 1 { format!("*{c}") } else { c };
                let to = if t.complex { (star(format!("{c}_re")), star(format!("{c}_im"))) } else { (star(c), String::new()) };
                let out = std::mem::take(&mut self.f.out);
                self.write(&to, t.class, &q);
                // These writes always count.
                let new = std::mem::replace(&mut self.f.out, out);
                self.emit(&strip(&new));
            }
        }
        self.emit("return;\n");
        self.f.live = false;
        Ok(())
    }

    // ---- statements ----

    pub fn block(&mut self, b: &Block) -> R<()> {
        for s in b {
            if !self.f.live {
                break;
            }
            self.f.line = s.line;
            self.statement(s)?;
        }
        Ok(())
    }
    /// A block inside a loop or branch; gives its text.
    fn inner(&mut self, b: &Block) -> R<String> {
        let old = std::mem::take(&mut self.f.out);
        self.f.nest += 1;
        let r = self.block(b);
        self.f.nest -= 1;
        let t = std::mem::replace(&mut self.f.out, old);
        r.map(|_| t)
    }
    fn cond(&mut self, e: &Expr) -> R<String> {
        let n = self.num(e)?;
        if n.len() == 0 {
            return Ok("0".into());
        }
        if let Some(t) = &n.konst {
            return Ok((Value::Num(t.clone()).is_true()? as u8).to_string());
        }
        self.real(&[&n])?;
        let one = |k: &str| if n.class == Class::Logical { (n.re)(k) } else { format!("{} != 0.0", p(&(n.re)(k))) };
        if n.len() == 1 {
            return Ok(one("0"));
        }
        let c = self.unique("on1");
        self.f.decls.push((c.clone(), format!("boolean_T {c};")));
        let t = format!("{c} = 1;\n{}", looped(n.len(), "i", &format!("if (!({})) {{\n{c} = 0;\n}}\n", one("i"))));
        self.emit(&t);
        Ok(c)
    }
    /// Branches one after the other; `test` gives the condition of each.
    fn branches(&mut self, arms: &[&Block], other: Option<&Block>, mut test: impl FnMut(&mut Self, usize) -> R<String>, empty: &dyn Fn(usize) -> Option<Rc<str>>) -> R<()> {
        let mut names = vec![];
        arms.iter().copied().chain(other).for_each(|b| assigned(b, &mut names));
        self.flush(&names)?;
        let mut ways: Vec<Env> = vec![];
        let mut shut = 0;
        let mut first = true;
        let mut done = false;
        for (k, b) in arms.iter().enumerate() {
            let old = std::mem::take(&mut self.f.out);
            let c = test(self, k)?;
            let before = std::mem::replace(&mut self.f.out, old);
            if c == "0" {
                self.emit(&before);
                continue;
            }
            if !before.is_empty() && !first {
                self.emit(" else {\n");
                shut += 1;
                first = true;
            }
            self.emit(&before);
            if c == "1" {
                // Taken for sure once the program gets here.
                let start = self.f.env.clone();
                if first {
                    let out = std::mem::take(&mut self.f.out);
                    if shut == 0 && ways.is_empty() {
                        self.f.out = out;
                        self.block(b)?;
                        return Ok(());
                    }
                    self.f.out = out;
                    let t = self.inner(b)?;
                    self.emit(&t);
                } else {
                    let t = self.inner(b)?;
                    self.emit(&format!(" else {{\n{t}}}\n"));
                }
                if self.f.live {
                    ways.push(self.f.env.clone());
                }
                self.f.env = start;
                self.f.live = true;
                done = true;
                break;
            }
            self.emit(&format!("{}if ({c}) {{\n", if first { "" } else { " else " }));
            first = false;
            let start = self.f.env.clone();
            let t = self.inner(b)?;
            self.emit(&format!("{t}}}"));
            if self.f.live {
                ways.push(self.f.env.clone());
            }
            self.f.env = start;
            self.f.live = true;
            if let Some(s) = empty(k).and_then(|n| self.f.env.get_mut(&n)) {
                s.def = 2;
            }
        }
        if !done {
            if let Some(b) = other {
                if first && shut == 0 && ways.is_empty() {
                    return self.block(b);
                }
                let t = self.inner(b)?;
                if first {
                    self.emit(&t);
                } else {
                    self.emit(&format!(" else {{\n{t}}}"));
                }
            }
            if self.f.live {
                ways.push(self.f.env.clone());
            }
            self.emit("\n");
        }
        self.emit(&"}\n".repeat(shut));
        match ways.into_iter().reduce(|a, b| merge(&a, &b)) {
            Some(e) => (self.f.env, self.f.live) = (e, true),
            None => self.f.live = false,
        }
        Ok(())
    }
    /// Translate the body of a loop until what is known at its start no longer changes.
    fn looping(&mut self, b: &Block, mut pass: impl FnMut(&mut Self) -> R<String>) -> R<String> {
        let mut names = vec![];
        assigned(b, &mut names);
        self.flush(&names)?;
        for n in &names {
            if let Some(V::Num(k)) = self.f.env.get_mut(n).map(|s| &mut s.v) {
                (k.konst, k.aff, k.pos) = (None, None, k.class == Class::Logical);
            }
        }
        let mut entry = self.f.env.clone();
        for _ in 0..12 {
            (self.f.env, self.f.live) = (entry.clone(), true);
            self.f.breaks.push(vec![]);
            self.f.nexts.push(vec![]);
            let old = std::mem::take(&mut self.f.out);
            self.f.nest += 1;
            let r = pass(self);
            self.f.nest -= 1;
            let body = std::mem::replace(&mut self.f.out, old);
            let (breaks, mut nexts) = (self.f.breaks.pop().unwrap(), self.f.nexts.pop().unwrap());
            let head = r?;
            if self.f.live {
                nexts.push(self.f.env.clone());
            }
            let next = nexts.iter().fold(entry.clone(), |a, b| merge(&a, b));
            if alike(&next, &entry) {
                self.f.breaks.push(breaks);
                self.f.nexts.push(nexts);
                self.f.env = entry;
                return Ok(format!("{head}\u{5}{body}"));
            }
            entry = next;
        }
        self.fail("the types in a loop cannot be worked out.")
    }
    /// After a loop: the ways that lead out of it.
    fn leave(&mut self, ways: Vec<Env>, counter: &str) {
        match ways.into_iter().reduce(|a, b| merge(&a, &b)) {
            Some(e) => (self.f.env, self.f.live) = (e, true),
            None => self.f.live = false,
        }
        for s in self.f.env.values_mut() {
            if let V::Num(n) = &mut s.v {
                if n.aff.as_ref().is_some_and(|a| a.var == counter) {
                    n.aff = None;
                }
            }
        }
    }
    fn statement(&mut self, s: &Stmt) -> R<()> {
        match &s.kind {
            StmtKind::Expr(e, _) => {
                let (n, args): (&Rc<str>, &[Expr]) = match e {
                    Expr::Ident(n) if !self.f.env.contains_key(n) => (n, &[]),
                    Expr::Index(a, args) => match &**a {
                        Expr::Ident(n) if !self.f.env.contains_key(n) => (n, args),
                        _ => return self.eval(e).map(|_| ()),
                    },
                    _ => return self.eval(e).map(|_| ()),
                };
                let args = self.args(args)?;
                self.call(n, args, 0)?;
            }
            StmtKind::Assign(l, e, _) => {
                if let [l] = &l[..] {
                    let v = self.eval(e)?;
                    return self.assign(l, v);
                }
                let (n, args): (&Rc<str>, &[Expr]) = match e {
                    Expr::Ident(n) => (n, &[]),
                    Expr::Index(a, args) => match &**a {
                        Expr::Ident(n) => (n, args),
                        _ => return self.fail("only a function gives several values."),
                    },
                    _ => return self.fail("only a function gives several values."),
                };
                let args = self.args(args)?;
                let v = match self.read(n)? {
                    Some(V::Fun(f)) => self.apply(&f, args, l.len())?,
                    Some(_) => return self.fail("only a function gives several values."),
                    None => self.call(n, args, l.len())?,
                };
                if v.len() < l.len() {
                    return self.fail(&format!("'{n}' does not give {} values.", l.len()));
                }
                // All values count as they are before the first is stored.
                let v: Vec<V> = v.into_iter().map(|v| match v { V::Num(n) if n.konst.is_none() && !n.plain => V::Num(self.tmp(&n)), v => v }).collect();
                for (l, v) in l.iter().zip(v) {
                    self.assign(l, v)?;
                }
            }
            StmtKind::If(arms, other) => {
                let bodies: Vec<&Block> = arms.iter().map(|a| &a.1).collect();
                let empty = |k: usize| match &arms[k].0 {
                    Expr::Index(f, a) => match (&**f, &a[..]) {
                        (Expr::Ident(f), [Expr::Ident(n)]) if &**f == "isempty" => Some(n.clone()),
                        _ => None,
                    },
                    _ => None,
                };
                let homes: Vec<Rc<str>> = self.f.env.iter().filter(|s| s.1.home.is_some()).map(|s| s.0.clone()).collect();
                self.branches(&bodies, other.as_ref(), |s, k| s.cond(&arms[k].0), &|k| empty(k).filter(|n| homes.contains(n)))?;
            }
            StmtKind::Switch(e, arms, other) => {
                let v = self.eval(e)?;
                let v = match v { V::Num(n) => V::Num(self.tmp_unless_plain(&n)), v => v };
                let bodies: Vec<&Block> = arms.iter().map(|a| &a.1).collect();
                self.branches(&bodies, other.as_ref(), |s, k| {
                    let list: Vec<&Expr> = match &arms[k].0 {
                        Expr::Cell(r) => r.iter().flatten().collect(),
                        e => vec![e],
                    };
                    let mut o: Vec<String> = vec![];
                    for e in list {
                        match (&v, s.eval(e)?) {
                            (V::Str(a), V::Str(b)) => o.push(((**a == *b) as u8).to_string()),
                            (V::Num(a), V::Num(b)) if a.len() == 1 && b.len() == 1 => {
                                let r = s.binary(BinOp::Eq, V::Num(a.clone()), V::Num(b))?;
                                let V::Num(r) = r else { continue };
                                o.push((r.re)("0"));
                            }
                            _ => o.push("0".into()),
                        }
                    }
                    if o.iter().any(|x| x == "1") {
                        return Ok("1".into());
                    }
                    o.retain(|x| x != "0");
                    Ok(if o.is_empty() { "0".into() } else { o.join(" || ") })
                }, &|_| None)?;
            }
            StmtKind::While(c, b) => {
                let mut sure = false;
                let t = self.looping(b, |s| {
                    let old = std::mem::take(&mut s.f.out);
                    let c = s.cond(c)?;
                    let before = std::mem::replace(&mut s.f.out, old);
                    sure = c == "1";
                    // The way out when the condition fails.
                    let e = s.f.env.clone();
                    if !sure {
                        s.f.breaks.last_mut().unwrap().push(e);
                    }
                    if c != "0" {
                        s.block(b)?;
                    }
                    Ok(if before.is_empty() && c != "1" { format!("while ({c}) {{\n") } else if c == "1" { format!("for (;;) {{\n{before}") } else { format!("for (;;) {{\n{before}if (!({c})) {{\nbreak;\n}}\n") })
                })?;
                let ways = self.f.breaks.pop().unwrap();
                self.f.nexts.pop();
                self.emit(&format!("{}}}\n", t.replace('\u{5}', "")));
                self.leave(ways, "");
            }
            StmtKind::For(l, e, b) => self.for_loop(l, e, b)?,
            StmtKind::Break | StmtKind::Continue => {
                let e = self.f.env.clone();
                let brk = matches!(s.kind, StmtKind::Break);
                let Some(v) = (if brk { &mut self.f.breaks } else { &mut self.f.nexts }).last_mut() else { return self.fail("'break' and 'continue' are only allowed in loops.") };
                v.push(e);
                self.emit(if brk { "break;\n" } else { "continue;\n" });
                self.f.live = false;
            }
            StmtKind::Return if self.f.inline => return self.fail("'return' is not supported here."),
            StmtKind::Return => self.exit()?,
            StmtKind::Persistent(v) => {
                for (n, init) in v {
                    if init.is_some() {
                        return self.fail("a persistent variable with a value in its declaration is not supported in generated code.");
                    }
                    self.persistent(n)?;
                }
            }
            StmtKind::Command(n, ..) if &**n == "coder" => return self.fail("'coder' commands are not supported."),
            StmtKind::Command(n, ..) => return self.fail(&format!("the command '{n}' is not supported in generated code.")),
            StmtKind::Global(_) => return self.fail("global variables are not supported in generated code."),
            StmtKind::Try(..) => return self.fail("try and catch are not supported in generated code."),
        }
        Ok(())
    }
    fn tmp_unless_plain(&mut self, n: &Num) -> Num {
        // Variables may change in a branch, but the choice has been made by then.
        self.once(n)
    }
    fn assign(&mut self, l: &LValue, v: V) -> R<()> {
        let (n, acc) = match l {
            LValue::Ignore => return Ok(()),
            LValue::Var(n, acc) => (n, acc),
            LValue::List(..) => return self.fail("lists of values are not supported in generated code."),
        };
        if acc.is_empty() {
            // A plain copy of another variable must not follow its later changes.
            return self.set(n, v);
        }
        if let ([Accessor::Brace(k)], Some(V::Cell(d, c))) = (&acc[..], self.read(n)?) {
            let v = self.frozen(v)?;
            let (_, at) = self.places(&d, k)?;
            let mut c = (*c).clone();
            at.into_iter().for_each(|k| c[k] = v.clone());
            return self.set(n, V::Cell(d, Rc::new(c)));
        }
        let mut path = vec![];
        let mut subs = None;
        for (k, a) in acc.iter().enumerate() {
            match a {
                Accessor::Field(f) => path.push(f.to_string()),
                Accessor::Paren(s) if k + 1 == acc.len() => subs = Some(s),
                _ => return self.fail(&format!("this kind of assignment to '{n}' is not supported in generated code.")),
            }
        }
        self.flush(std::slice::from_ref(n))?;
        let old = match self.f.env.get(n) {
            Some(_) => self.read(n)?,
            None => None,
        };
        let slot = self.f.env.get(n).cloned();
        // Arguments and values of other variables get their own storage before they change.
        if let (Some(s), Some(v)) = (&slot, &old) {
            if s.lazy {
                let (ty, v) = (s.ty.clone(), v.clone());
                self.save(n, &None, &ty, &v)?;
                let r = self.refer(n, &None, &mut vec![], &ty);
                self.f.env.insert(n.clone(), Slot { v: r, ty, def: 2, lazy: false, home: None });
            }
        }
        let slot = self.f.env.get(n).cloned();
        if let Some(args) = subs {
            let Some(slot) = slot else { return self.fail(&format!("'{n}' must get its full size before single elements are set, for example with zeros.")) };
            let Some(ty) = parts(&slot.ty).into_iter().find(|t| t.0 == path).map(|t| t.1) else { return self.fail(&format!("'{n}' has no such field.")) };
            let to = self.place(n, &slot.home, &path, &ty);
            let v = self.as_num(v)?;
            if v.len() == 0 {
                return self.fail("removing elements is not supported in generated code.");
            }
            self.put(n, &to, &ty, args, v)?;
            let r = self.refer(n, &slot.home, &mut vec![], &slot.ty);
            self.f.env.insert(n.clone(), Slot { v: r, ..slot });
            return Ok(());
        }
        // A field: the structure keeps its other ones.
        fn with(old: Option<V>, path: &[String], v: V) -> Option<V> {
            let [a, rest @ ..] = path else { return Some(v) };
            let mut f = match old {
                None => vec![],
                Some(V::Struct(f)) => f,
                _ => return None,
            };
            match f.iter_mut().find(|x| *x.0 == **a) {
                Some(x) => x.1 = with(Some(x.1.clone()), rest, v)?,
                None => f.push((a.as_str().into(), with(None, rest, v)?)),
            }
            Some(V::Struct(f))
        }
        match with(old, &path, v) {
            Some(v) => self.set(n, v),
            None => self.fail(&format!("'{n}' is not a structure.")),
        }
    }
    fn for_loop(&mut self, l: &LValue, e: &Expr, b: &Block) -> R<()> {
        let LValue::Var(n, acc) = l else { return self.fail("invalid loop variable.") };
        if !acc.is_empty() {
            return self.fail("the loop variable must be a plain name.");
        }
        // Elements of cell arrays have a type each, so such a loop is written out.
        if braces(b) == (true, false) {
            if let V::Num(Num { konst: Some(t), .. }) = self.eval(e)? {
                let h = t.dims[0].max(1);
                if t.re.len() / h <= 64 {
                    for k in 0..t.re.len() / h {
                        let v = Value::Num(t.clone());
                        let v = self.g.it.index_value(&v, &[":".into(), (k as f64 + 1.0).into()]).or_else(|e| self.fail(&e.msg))?;
                        let v = self.from_value(&v)?;
                        self.set(n, v)?;
                        self.block(b)?;
                        if !self.f.live {
                            break;
                        }
                    }
                    return Ok(());
                }
            }
        }
        let mut names = vec![n.clone()];
        assigned(b, &mut names);
        self.flush(&names)?;
        let c = self.unique(&format!("{n}_k"));
        // What the variable is in pass number c, and how many passes there are.
        let (count, sure, value): (String, bool, Box<dyn Fn(&mut Self) -> Num>) = match e {
            Expr::Range(a, s, z) => {
                let a = self.num(a)?;
                let s = match s { Some(s) => self.num(s)?, None => self.konst(Tensor::scalar(1.0)) };
                let z = self.num(z)?;
                if [&a, &s, &z].iter().any(|n| n.len() != 1 || n.im.is_some()) {
                    return self.fail("a loop needs real scalars as limits.");
                }
                let class = self.result_class(a.class, z.class)?;
                let class = self.result_class(class, s.class)?;
                let whole = |n: &Num| n.value().filter(|v| v.fract() == 0.0 && v.abs() < 1e9).map(|v| v as i64);
                match (whole(&a), whole(&s), z.value()) {
                    (Some(x), Some(q), Some(y)) if q != 0 => {
                        let k = (((y - x as f64) / q as f64).floor() + 1.0).clamp(0.0, 2e9) as i64;
                        let v = c.clone();
                        (k.to_string(), k > 0, Box::new(move |_| counted(&v, q, x, k, class)))
                    }
                    (Some(x), Some(q), None) if q != 0 => {
                        let (v, z) = (c.clone(), self.once(&z));
                        (format!("rt_count({x}.0, {q}.0, {})", z.d("0")), false, Box::new(move |_| counted(&v, q, x, 1 << 40, class)))
                    }
                    _ => {
                        let (a, s, z) = (self.keep(&a), self.keep(&s), self.keep(&z));
                        let (v, x, q, y) = (c.clone(), a.d("0"), s.d("0"), z.d("0"));
                        let k = format!("rt_count({x}, {q}, {y})");
                        (k, false, Box::new(move |_| {
                            let t = format!("rt_step({x}, {q}, {y}, {v})");
                            Self::fitted(vec![1, 1], class, Rc::new(move |_| t.clone()))
                        }))
                    }
                }
            }
            e => {
                let v = self.num(e)?;
                // The loop runs over the values there were at its start.
                let v = if v.konst.is_some() { v } else { self.tmp(&v) };
                let r = v.dims[0];
                let k = if r == 0 { 0 } else { v.len() / r };
                let c2 = c.clone();
                (k.to_string(), k > 0, Box::new(move |_| {
                    let c = c2.clone();
                    let at: El = if r == 1 { Rc::new(move |_| c.clone()) } else { Rc::new(move |k| if k == "0" { format!("{c} * {r}") } else { format!("{c} * {r} + {k}") }) };
                    let go = |f: El| -> El {
                        let at = at.clone();
                        Rc::new(move |k| f(&at(k)))
                    };
                    Num { im: v.im.clone().map(go), pos: v.pos, plain: true, ..Num::new(vec![r, 1], v.class, go(v.re.clone())) }
                }))
            }
        };
        if count == "0" {
            self.f.env.remove(n);
            return Ok(());
        }
        let before = self.f.env.clone();
        let name = n.clone();
        let t = self.looping(b, |s| {
            let v = value(s);
            s.set(&name, V::Num(v))?;
            s.block(b)?;
            Ok(String::new())
        })?;
        let mut ways = self.f.breaks.pop().unwrap();
        ways.extend(self.f.nexts.pop().unwrap());
        if !sure {
            ways.push(before);
        }
        let limit = if lit(&count).is_some() { count.clone() } else {
            let q = self.unique("n1");
            self.f.decls.push((q.clone(), format!("int_T {q};")));
            self.emit(&format!("{q} = {count};\n"));
            q
        };
        self.emit(&format!("for (int_T {c} = 0; {c} < {limit}; {c}++) {{\n{}}}\n", t.replace('\u{5}', "")));
        self.leave(ways, &c);
        Ok(())
    }
    /// A value that later statements cannot change.
    fn keep(&mut self, n: &Num) -> Num {
        if n.konst.is_some() { n.clone() } else { self.tmp(n) }
    }
    fn persistent(&mut self, n: &Rc<str>) -> R<()> {
        if !self.keeps {
            return self.fail(&format!("the persistent variable '{n}' is only supported in MATLAB Function blocks and in blocks that run at sample times."));
        }
        let key = format!("{}:{n}", self.f.func);
        let (home, ty) = match self.g.held.get(&key) {
            Some(x) => x.clone(),
            None => return self.fail(&format!("the type of the persistent variable '{n}' is not known. Give it a value the first time the function runs.")),
        };
        let v = self.refer(n, &Some(home.clone()), &mut vec![], &ty);
        self.f.env.insert(n.clone(), Slot { v, ty, def: 1, lazy: false, home: Some(home) });
        Ok(())
    }
    /// Find out what a function keeps by running it once, and make room for that.
    fn memory(&mut self, u: &Rc<UserFunc>) -> R<()> {
        let mut list = vec![u.clone()];
        list.extend(u.ctx.funcs.borrow().values().cloned());
        list.sort_by_key(|f| f.def.name.clone());
        for f in list {
            let id = Rc::as_ptr(&f.def) as usize;
            let kept: Vec<(Rc<str>, Value)> = f.persistent.borrow().iter().map(|(n, v)| (n.clone(), v.clone())).collect();
            for (n, v) in kept {
                let key = format!("{id}:{n}");
                if self.g.held.contains_key(&key) || v.is_empty() {
                    continue;
                }
                let Ok(ty) = Ty::of(&v) else { return self.fail(&format!("the persistent variable '{n}' holds a value of type '{}', which generated code does not support.", v.class_name())) };
                let ty = deep(&ty);
                let base = format!("{}_{n}", self.g.name[self.i]);
                let c = self.g.unique(&base);
                self.g.dw.push(declare(&ty, &c));
                let flag = self.g.unique(&format!("{c}_set"));
                self.g.dw.push(format!("boolean_T {flag}; /* {n} has a value */"));
                let m = self.g.m.clone();
                if self.own {
                    self.reset += &format!("{m}_DW.{flag} = 0;\n");
                }
                self.g.held.insert(key, ((format!("{m}_DW.{c}"), format!("{m}_DW.{flag}")), ty));
            }
        }
        Ok(())
    }
}
/// A function on its own: its prototypes and the file with its code.
pub(super) fn function(it: &mut Interp, s: &Sim, n: &str, u: &Rc<UserFunc>, types: &[Ty]) -> R<(String, String)> {
    let mut g = Gen::new(it, s, n);
    g.at = vec![String::new()];
    g.name = vec![n.into()];
    g.unique(n);
    let nout = u.def.outs.len();
    let mut a: Vec<Value> = types.iter().map(|t| t.value(&vec![0.0; t.len()])).collect();
    a.truncate(u.def.params.len());
    if a.len() < types.len() || nout == 0 {
        return err_id("Coder:builtins:Explicit", format!("'{}' must have an output, and as many inputs as examples are given.", u.def.name));
    }
    // A call with zeros shows what persistent variables hold.
    let old = u.persistent.borrow().clone();
    u.persistent.borrow_mut().clear();
    g.it.warnings_off.push("all".into());
    let _ = g.it.call_value(&Value::Func(Rc::new(FuncValue::Named(u.def.name.clone(), Some(u.clone())))), a, nout);
    g.it.warnings_off.pop();
    let mut t = Tr::new(&mut g, 0, true, false);
    let mut args = vec![];
    let mut list = vec![];
    for (n, ty) in u.def.params.iter().zip(types) {
        let n = t.unique(n);
        if ty.bus.is_some() || ty.fix.is_some() {
            return t.fail("structures cannot be arguments of a generated function.");
        }
        list.push(if ty.len() == 1 { format!("{} {n}", ctype(ty.class)) } else { format!("const {} *{n}", ctype(ty.class)) });
        args.push(t.outside(&n, ty));
    }
    let r = t.user(u, args, nout, &[]);
    *u.persistent.borrow_mut() = old;
    let r = r?;
    // One number comes back as the value, everything else through pointers.
    let outs: Vec<Ty> = r.iter().map(ty_of).collect();
    if outs.iter().any(|t| t.bus.is_some()) {
        return t.fail("structures cannot be outputs of a generated function.");
    }
    let one = outs.len() == 1 && by_value(&outs[0]);
    for (k, (v, ty)) in r.iter().zip(&outs).enumerate() {
        if one {
            let V::Num(q) = v else { continue };
            let e = t.into_class(q, ty.class, &(q.re)("0"));
            t.emit(&format!("return {e};\n"));
        } else {
            let n = t.unique(&u.def.outs[k]);
            list.push(format!("{} *{n}", ctype(ty.class)));
            let at = if ty.len() == 1 { format!("*{n}") } else { n };
            t.deliver(&at, ty, ty, v)?;
        }
    }
    let body = t.close("");
    let ret = if one { ctype(outs[0].class) } else { "void" };
    let sign = format!("{ret} {n}({})", if list.is_empty() { "void".to_string() } else { list.join(", ") });
    let keeps = !g.dw.is_empty();
    let init = if keeps { format!("/* Forget what earlier calls kept. */\nvoid {n}_initialize(void);\n") } else { String::new() };
    let mut c = format!("{sign}\n{{\n{body}}}\n");
    if keeps {
        c += &format!("\nvoid {n}_initialize(void)\n{{\nmemset(&{n}_DW, 0, sizeof({n}_DW));\n{n}_error = NULL;\n}}\n");
    }
    let body = g.called(&c) + &c;
    let mut o = format!("/*\n * {n}.c\n * Generated by RustLab from the function '{}'.\n */\n#include \"{n}.h\"\n#include <float.h>\n#include <math.h>\n#include <stddef.h>\n#include <string.h>\n\nconst char_T *{n}_error = NULL;\n\n", u.def.name);
    if keeps {
        o += &format!("/* What is kept from call to call */\nstatic struct {{\n{}\n}} {n}_DW;\n\n", g.dw.join("\n"));
    }
    o += &super::runtime::parts(&body, &format!("{n}_error"));
    Ok((format!("{init}/* Arrays are stored by columns. */\n{sign};\n"), o + &body))
}
/// Statements and the condition a function gives, for blocks that decide something.
pub(super) fn test(g: &mut Gen, i: usize, c: &Calls, ins: &[usize]) -> R<(String, String)> {
    let mut t = Tr::new(g, i, false, false);
    let mut args = vec![];
    for k in ins {
        args.push(t.signal(*k)?);
    }
    let Value::Func(f) = &c.f else { return t.fail("it does not hold a function.") };
    let f = t.lambda(f)?;
    let e = match t.apply(&f, args, 1)?.into_iter().next() {
        Some(V::Num(n)) if n.len() == 1 => if n.class == Class::Logical { (n.re)("0") } else { format!("{} != 0.0", p(&n.d("0"))) },
        _ => return t.fail("the condition must be a scalar."),
    };
    let o = t.close(&e);
    Ok((o, e))
}
/// Code of a block that runs a function.
pub(super) fn block(g: &mut Gen, i: usize, c: &Calls) -> R<Code> {
    let nd = &g.s.nodes[i];
    let keeps = c.keeps || nd.held || g.s.nx == 0;
    let ins = nd.ins.clone();
    let mut f = c.f.clone();
    if let Some(src) = c.source.as_ref().filter(|_| c.keeps) {
        // A call with zeros shows what a fresh function keeps.
        f = crate::interp::function_from(src)?;
        let mut a: Vec<Value> = ins.iter().map(|k| g.s.ty[*k].value(&vec![0.0; g.s.ty[*k].len()])).collect();
        c.fixed.iter().for_each(|(k, v)| a.insert((*k).min(a.len()), v.clone()));
        g.it.warnings_off.push("all".into());
        let r = g.it.call_value(&f, a, c.outs);
        g.it.warnings_off.pop();
        r?;
    }
    let mut t = Tr::new(g, i, keeps, c.source.is_some() || g.kind(i) == "MATLABSystem");
    let mut args = vec![];
    for k in &ins {
        args.push(t.signal(*k)?);
    }
    for (k, v) in &c.fixed {
        let v = t.from_value(v)?;
        args.insert((*k).min(args.len()), v);
    }
    let want = c.ty.clone().unwrap_or(Ty::one());
    let (at, ty) = (t.g.at[i].clone(), t.g.s.ty[i].clone());
    let places: Vec<(String, Ty, Ty)> = match (&want.bus, &ty.bus) {
        _ if c.outs == 0 => vec![],
        (Some(a), Some(b)) if c.outs > 1 => a.iter().zip(b.iter()).zip(members(b)).map(|((a, b), m)| (format!("{at}.{m}"), a.1.clone(), b.1.clone())).collect(),
        _ => vec![(at, want, ty)],
    };
    let dst: Vec<Option<(String, Ty)>> = places.iter().map(|p| if p.1.class == p.2.class && p.2.fix.is_none() { Some((p.0.clone(), p.2.clone())) } else { None }).collect();
    let r = match &f {
        Value::Func(f) => match &**f {
            FuncValue::Named(_, Some(u)) => t.user(u, args, c.outs, &dst)?,
            f => {
                if let FuncValue::Anon { ctx, .. } = f {
                    t.f.ctx = ctx.clone();
                }
                let f = t.lambda(f)?;
                t.apply(&f, args, c.outs)?
            }
        },
        v => match v.str_opt() {
            Some(n) => t.call(&n, args, c.outs)?,
            None => return t.fail("it does not hold a function."),
        },
    };
    if r.len() < places.len() {
        return t.fail("the function does not give all outputs.");
    }
    for ((at, want, ty), v) in places.iter().zip(&r) {
        t.deliver(at, want, ty, v)?;
    }
    Ok(Code { reset: std::mem::take(&mut t.reset), major: t.finish(), ..Default::default() })
}
impl<'g, 'a> Tr<'g, 'a> {
    pub fn new(g: &'g mut Gen<'a>, i: usize, keeps: bool, own: bool) -> Tr<'g, 'a> {
        let f = Frame { live: true, inline: true, ..Default::default() };
        Tr { g, i, f, stack: vec![], ends: vec![], keeps, own, reset: String::new(), sort_index: String::new(), host: None }
    }
    /// The statements so far, with the variables they need.
    pub fn finish(&mut self) -> String {
        let (d, t) = clean(&std::mem::take(&mut self.f.decls), &std::mem::take(&mut self.f.out));
        if d.is_empty() { t } else { format!("{{\n{d}{t}}}\n") }
    }
    /// The same where `e` follows them.
    pub fn close(&mut self, e: &str) -> String {
        self.emit(&format!("\u{6}{e}\u{6}"));
        let (d, t) = clean(&std::mem::take(&mut self.f.decls), &std::mem::take(&mut self.f.out));
        d + t.split('\u{6}').next().unwrap()
    }
    /// Put a result into the output of the block; `want` is its type in the simulation.
    fn deliver(&mut self, at: &str, want: &Ty, ty: &Ty, v: &V) -> R<()> {
        if let (Some(a), Some(b), V::Struct(f)) = (&want.bus, &ty.bus, v) {
            for (((n, w), (_, t)), m) in a.iter().zip(b.iter()).zip(members(b)) {
                let Some(x) = f.iter().find(|x| *x.0 == **n) else { return self.fail(&format!("the output has no field '{n}'.")) };
                self.deliver(&format!("{at}.{m}"), w, t, &x.1.clone())?;
            }
            return Ok(());
        }
        let V::Num(n) = v else { return self.fail("the output is not a number.") };
        if n.len() != want.numel() || n.len() != ty.numel() || n.im.is_some() && !ty.complex || n.class != want.class && !(n.class == Class::Logical && want.class == Class::Double) {
            return self.fail(&format!("the output is {} in generated code but {} in the simulation.", ty_text(&ty_of(v)), ty_text(want)));
        }
        let fit = self.g.s.nodes[self.i].fit.clone().filter(|f| f.fix.is_some() || ty.class != want.class);
        let len = n.len();
        let wide = ty.len();
        let mut o = String::new();
        for (k, f) in [Some(n.re.clone()), ty.complex.then(|| n.dim())].into_iter().flatten().enumerate() {
            let t = f("i");
            let e = match &fit {
                Some(q) => {
                    let t = if k == 0 { cast(n.class, t) } else { t };
                    self.g.convert(ty.class, Some(q), &t)
                }
                None if k == 0 => self.into_class(n, ty.class, &t),
                None if ty.class == Class::Double => t,
                None => format!("(real32_T){}", p(&t)),
            };
            let to = if wide == 1 { at.to_string() } else if len == 1 { format!("{at}[{k}]") } else if k == 0 { format!("{at}[i]") } else { format!("{at}[{len} + i]") };
            if to == e {
                continue;
            }
            o += &looped(len, "i", &format!("{to} = {e};\n"));
        }
        self.emit(&o);
        Ok(())
    }
}
fn deep(t: &Ty) -> Ty {
    match &t.bus {
        Some(b) => Ty::bus(b.iter().map(|(n, t)| (n.clone(), deep(t))).collect()),
        None => Ty { dims: full(&t.dims), ..t.clone() },
    }
}
fn counted(v: &str, q: i64, x: i64, k: i64, class: Class) -> Num {
    let t = if q == 1 { format!("{v} + {x}.0") } else { format!("{v} * {}.0 + {x}.0", q).replace("* -", "* -") };
    let mut n = Tr::fitted(vec![1, 1], class, Rc::new(move |_| t.clone()));
    n.aff = Some(Affine { var: v.into(), mul: q, add: x, count: k });
    n.pos = x >= 0 && q > 0;
    n
}
fn by_value(t: &Ty) -> bool {
    t.bus.is_none() && !t.complex && t.numel() == 1
}
fn out_name(n: &str, path: &[String]) -> String {
    format!("{}_out", ident(&std::iter::once(n).chain(path.iter().map(|s| s.as_str())).collect::<Vec<_>>().join("_")))
}
/// Parts put together to a value of type `t`.
fn gather(t: &Ty, v: &mut dyn Iterator<Item = (Vec<String>, V)>) -> V {
    match &t.bus {
        Some(b) => V::Struct(b.iter().map(|(n, t)| (Rc::from(n.as_str()), gather(t, v))).collect()),
        None => v.next().map_or(V::Colon, |v| v.1),
    }
}
/// `step * k + a`
fn offset(step: i64, k: &str, a: i64) -> String {
    let t = match step {
        0 => return a.to_string(),
        1 => k.to_string(),
        -1 => return format!("{a} - {k}"),
        s if s < 0 => return format!("{a} - {} * {k}", -s),
        s => format!("{s} * {k}"),
    };
    match a {
        0 => t,
        a if a < 0 => format!("{t} - {}", -a),
        a => format!("{t} + {a}"),
    }
}
/// Position of row i and column j.
fn index2(i: &str, j: &str, r: usize, c: usize) -> String {
    match (r, c) {
        (1, 1) => "0".into(),
        (1, _) => j.into(),
        (_, 1) => i.into(),
        _ => format!("{i} + {j} * {r}"),
    }
}
fn fold(n: usize, v: &str, b: &str) -> String {
    if n == 1 { b.to_string() } else { looped(n, v, b) }
}
fn strip(s: &str) -> String {
    let mut o = String::new();
    let mut on = true;
    for c in s.chars() {
        match c {
            '\u{1}' => on = false,
            '\u{2}' => on = true,
            '\u{3}' => {}
            c if on => o.push(c),
            _ => {}
        }
    }
    o
}
/// Leave out values nobody reads, and declare the rest.
fn clean(decls: &[(String, String)], body: &str) -> (String, String) {
    enum Piece {
        Text(String),
        Write(String, String),
    }
    let mut v = vec![];
    let mut rest = body;
    while let Some(i) = rest.find('\u{1}') {
        v.push(Piece::Text(rest[..i].into()));
        let r = &rest[i + 1..];
        let (n, r) = r.split_once('\u{2}').unwrap();
        let (t, r) = r.split_once('\u{3}').unwrap();
        v.push(Piece::Write(n.into(), t.into()));
        rest = r;
    }
    v.push(Piece::Text(rest.into()));
    // Checks must stay even if the value is not used.
    let pure = |t: &str| !["rt_fail", "rt_index", "rt_real", "rt_pow(", "rt_bool", "rt_solve"].iter().any(|w| t.contains(w)) && !t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '(')).any(|w| w.ends_with('(') && w.len() > 1 && !w.starts_with("rt_") && !TAKEN.contains(&format!(" {} ", w.split('(').next().unwrap())) && !w.starts_with("for(") && !w.starts_with("if("));
    let local: HashSet<&str> = decls.iter().map(|d| d.0.as_str()).collect();
    loop {
        let mut drop = vec![];
        for (k, x) in v.iter().enumerate() {
            let Piece::Write(n, t) = x else { continue };
            let read = v.iter().any(|y| match y {
                Piece::Text(t) => word_at(t, n),
                Piece::Write(m, t) => m != n && word_at(t, n),
            });
            let twin = n.strip_suffix("_re").map(|s| format!("{s}_im"));
            let read = read || twin.is_some_and(|n| v.iter().any(|y| match y {
                Piece::Text(t) => word_at(t, &n),
                Piece::Write(m, t) => *m != x_name(x) && word_at(t, &n),
            }));
            if !read && local.contains(n.as_str()) && pure(t) {
                drop.push(k);
            }
        }
        if drop.is_empty() {
            break;
        }
        for k in drop.into_iter().rev() {
            v.remove(k);
        }
    }
    fn x_name(p: &Piece) -> String {
        if let Piece::Write(n, _) = p { n.clone() } else { String::new() }
    }
    let text: String = v.iter().map(|x| match x { Piece::Text(t) | Piece::Write(_, t) => t.as_str() }).collect();
    let mut o = String::new();
    let mut idle = String::new();
    // Tables may be named by other declarations only through the text.
    for (n, d) in decls {
        if word_at(&text, n) {
            o += d;
            o.push('\n');
            let reads = v.iter().any(|x| match x { Piece::Text(t) => word_at(t, n), Piece::Write(m, t) => m != n && word_at(t, n) });
            if !reads && !d.starts_with("static") {
                idle += &format!("(void){n};\n");
            }
        }
    }
    (o, text + &idle)
}
