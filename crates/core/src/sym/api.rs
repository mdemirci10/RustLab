//! The bridge between the interpreter and the algebra: conversions, operators and functions.
use super::poly::expand;
use super::print::Style;
use super::*;
use crate::ast::{BinOp, Expr, StmtKind};
use crate::builtins::{dim_arg, fibers, take_flag, take_opt};
use crate::interp::Interp;
use crate::value::*;

type Mat = Arr<S>;

// ---- conversions ----

/// The exact number a double most likely stands for: p/q, p*pi/q, sqrt(p/q), or its binary value.
fn from_double(x: f64) -> S {
    if x.is_nan() {
        return nan();
    }
    if x.is_infinite() {
        return if x > 0.0 { inf() } else { -inf() };
    }
    if x.fract() == 0.0 && x.abs() < 1e15 {
        return n(x as i64);
    }
    let near = |x: f64, max: f64| -> Option<Rat> {
        let (mut a, mut p0, mut q0, mut p1, mut q1) = (x.abs(), 0.0, 1.0, 1.0, 0.0);
        for _ in 0..40 {
            let k = a.floor();
            let (p, q) = (k * p1 + p0, k * q1 + q0);
            if q > max || p > 1e15 {
                return None;
            }
            if (p / q - x.abs()).abs() <= 2.0 * f64::EPSILON * x.abs() {
                return Some(Rat::of(p as i64 * if x < 0.0 { -1 } else { 1 }, q as i64));
            }
            (p0, q0, p1, q1) = (p1, q1, p, q);
            a = 1.0 / (a - k);
            if !a.is_finite() {
                return None;
            }
        }
        None
    };
    if let Some(r) = near(x, 1e6) {
        return rat(r);
    }
    if let Some(r) = near(x / std::f64::consts::PI, 1e4) {
        return rat(r) * pi();
    }
    if let Some(r) = near(x * x, 1e4).filter(|r| r.n.bits() < 24) {
        return sqrt(&rat(r)) * n(if x < 0.0 { -1 } else { 1 });
    }
    // Decimal numbers with up to 10 digits
    if let Some(r) = Rat::parse(&format!("{x:e}")).filter(|r| r.n.bits() < 34) {
        return rat(r);
    }
    rat(Rat::from_f64(x))
}
fn number_of(re: f64, im_: f64) -> S {
    if im_ == 0.0 { from_double(re) } else { from_double(re) + im() * from_double(im_) }
}
pub fn to_sym(v: &Value) -> R<Value> {
    Ok(match v {
        Value::Sym(_) => v.clone(),
        Value::Num(t) if t.class == Class::Char => scalar(parse_text(&t.text())?),
        Value::Num(t) => Arr::new(t.dims.clone(), (0..t.re.len()).map(|i| number_of(t.re[i], t.imag(i))).collect()).into(),
        Value::Str(s) => Arr::new(s.dims.clone(), s.data.iter().map(|s| parse_text(s)).collect::<R<_>>()?).into(),
        Value::Sparse(s) => return to_sym(&s.full()?.into()),
        Value::Cell(c) => {
            let v = c.data.iter().map(|x| Ok(one_of(&mat(x)?)?.clone())).collect::<R<Vec<_>>>()?;
            Arr::new(c.dims.clone(), v).into()
        }
        _ => return err_id("symbolic:sym:sym:UnsupportedClass", format!("Conversion to 'sym' from '{}' is not possible.", v.class_name())),
    })
}
fn scalar(e: S) -> Value {
    Arr::new(vec![1, 1], vec![e]).into()
}
fn mat(v: &Value) -> R<Mat> {
    match to_sym(v)? {
        Value::Sym(s) => Ok((*s).clone()),
        _ => unreachable!(),
    }
}
fn one_of(m: &Mat) -> R<&S> {
    if m.data.len() == 1 { Ok(&m.data[0]) } else { err("Expected a scalar symbolic expression.") }
}
fn expr(v: &Value) -> R<S> {
    Ok(one_of(&mat(v)?)?.clone())
}
fn row(v: Vec<S>) -> Value {
    Arr::row(v).into()
}
fn col(v: Vec<S>) -> Value {
    Arr::col(v).into()
}
fn each(m: &Mat, g: impl FnMut(&S) -> S) -> Value {
    Arr::new(m.dims.clone(), m.data.iter().map(g).collect()).into()
}
fn variable(v: &Value) -> R<S> {
    match v.str_opt() {
        Some(s) if valid(&s) => Ok(var(&s)),
        Some(s) => err(format!("Invalid variable name '{s}'.")),
        None => {
            let e = expr(v)?;
            let ok = e.as_var().is_some() || matches!(&*e, Sx::Fun(f, _) if !ode::known(f));
            if ok { Ok(e) } else { err_id("symbolic:sym:InvalidVariable", "Second argument must be a variable or a symbolic function call.") }
        }
    }
}
fn valid(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `str2sym`: text in MATLAB's notation.
pub fn parse_text(s: &str) -> R<S> {
    let bad = || MError::new("symbolic:str2sym:InvalidText", format!("Unable to convert '{s}' to a symbolic expression."));
    if s.trim().is_empty() || s.len() > 100_000 {
        return Err(bad());
    }
    let p = crate::parser::parse(&format!("({s})")).map_err(|_| bad())?;
    match &p.stmts[..] {
        [st] => match &st.kind {
            StmtKind::Expr(e, _) => from_ast(e),
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}
fn from_ast(e: &Expr) -> R<S> {
    let bin = |o: BinOp, a: &Expr, b: &Expr| apply_op(o, &from_ast(a)?, &from_ast(b)?);
    Ok(match e {
        Expr::Num(v, s) => {
            let t = s.trim_end_matches(['i', 'j']);
            let r = match Rat::parse(t) { Some(r) => rat(r), None => expr(v)? };
            if t.len() < s.len() { r * im() } else { r }
        }
        Expr::Ident(v) => match &**v {
            "pi" => pi(),
            "Inf" | "inf" => inf(),
            "NaN" | "nan" => nan(),
            "i" | "j" => im(),
            "eulergamma" => mk(Sx::Const(K::Euler)),
            v => var(v),
        },
        Expr::Paren(a) | Expr::Plus(a) => from_ast(a)?,
        Expr::Neg(a) => -from_ast(a)?,
        Expr::Not(a) => f("not", &from_ast(a)?),
        Expr::Binary(o, a, b) => bin(*o, a, b)?,
        Expr::AndAnd(a, b) => bin(BinOp::And, a, b)?,
        Expr::OrOr(a, b) => bin(BinOp::Or, a, b)?,
        Expr::Index(g, a) => {
            let Expr::Ident(g) = &**g else { return err("Unable to convert the text to a symbolic expression.") };
            let a = a.iter().map(from_ast).collect::<R<Vec<_>>>()?;
            match (&**g, &a[..]) {
                ("diff", [y, r @ ..]) if !r.is_empty() => r.iter().fold(y.clone(), |y, x| calc::diff(&y, x)),
                ("int", [y, x]) => int::integrate(y, x).unwrap_or_else(|| raw("int", a.clone())),
                ("log", [_]) | (_, []) | (_, [_]) if a.is_empty() => return err("A function needs arguments."),
                _ => fun(g, a),
            }
        }
        _ => return err("Unable to convert the text to a symbolic expression."),
    })
}

/// A double (complex if needed) from expressions without variables.
fn to_double(m: &Mat) -> R<Tensor> {
    let mut re = Vec::with_capacity(m.data.len());
    let mut im = Vec::with_capacity(m.data.len());
    for e in &m.data {
        let c = double(e)?;
        re.push(c.0);
        im.push(c.1);
    }
    Ok(Tensor::complex(m.dims.clone(), re, im))
}
fn double(e: &S) -> R<(f64, f64)> {
    if let Some(s) = e.as_inf() {
        return Ok((s as f64 * f64::INFINITY, 0.0));
    }
    if e.is_nan() {
        return Ok((f64::NAN, 0.0));
    }
    if let Some(r) = e.rat() {
        return Ok((r.to_f64(), 0.0));
    }
    if has_var(e) {
        return err_id("symbolic:double:cantconvert", "Unable to convert expression containing symbolic variables into double array. Apply 'subs' function first to substitute values for variables.");
    }
    if let Some(b) = decide(e).filter(|_| matches!(&**e, Sx::Rel(..)) || matches!(&**e, Sx::Fun(g, _) if matches!(&**g, "and" | "or" | "not"))) {
        return Ok((b as u8 as f64, 0.0));
    }
    match timed(|| eval::number(e, 20)) {
        Some(c) => Ok(c.c64()),
        None => err_id("symbolic:double:cantconvert", format!("Unable to convert '{}' to a double.", text(e))),
    }
}
/// Condition of `if` and `while`.
pub fn truth(m: &Arr<S>) -> R<bool> {
    for e in &m.data {
        if !literal(e)? {
            return Ok(false);
        }
    }
    Ok(!m.data.is_empty())
}
/// Truth as `logical` sees it: equations hold only if both sides are the same expression.
fn literal(e: &S) -> R<bool> {
    if let Some(b) = timed(|| decide(e)) {
        return Ok(b);
    }
    match &**e {
        Sx::Rel(Rl::Eq, ..) => Ok(false),
        Sx::Rel(Rl::Ne, ..) => Ok(true),
        Sx::Fun(g, a) if &**g == "and" => { for x in a { if !literal(x)? { return Ok(false); } } Ok(true) }
        Sx::Fun(g, a) if &**g == "or" => { for x in a { if literal(x)? { return Ok(true); } } Ok(false) }
        Sx::Fun(g, a) if &**g == "not" => Ok(!literal(&a[0])?),
        _ => unproven(e),
    }
}
fn unproven<T>(e: &S) -> R<T> {
    err_id("symbolic:sym:isAlways:TruthUnknown", format!("Unable to prove '{}' literally. Use 'isAlways' to test the statement mathematically.", text(e)))
}

// ---- symbolic functions f(x) ----

pub fn is_fun(m: &Arr<S>) -> bool {
    m.data.first().is_some_and(|e| matches!(**e, Sx::Lam(..)))
}
fn params(m: &Mat) -> Option<Vec<Rc<str>>> {
    if let Some(Sx::Lam(p, _)) = m.data.first().map(|e| &**e) { Some(p.clone()) } else { None }
}
fn body(m: &Mat) -> Mat {
    Arr::new(m.dims.clone(), m.data.iter().map(|e| if let Sx::Lam(_, b) = &**e { b.clone() } else { e.clone() }).collect())
}
fn wrap(p: &[Rc<str>], m: Mat) -> Mat {
    Arr::new(m.dims, m.data.into_iter().map(|e| if matches!(*e, Sx::Lam(..)) { e } else { mk(Sx::Lam(p.to_vec(), e)) }).collect())
}
/// Name shown for a symbolic function: `f(x)`.
pub fn display_name(name: &str, m: &Arr<S>) -> String {
    match params(m) {
        Some(p) => format!("{name}({})", p.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")),
        None => name.into(),
    }
}
/// `f(args)`: put the arguments for the parameters.
pub fn index(m: &Arr<S>, a: &[Value]) -> R<Value> {
    let p = params(m).unwrap_or_default();
    if a.len() != p.len() {
        return err_id("symbolic:symfun:subsref:WrongInputs", format!("Symbolic function expected {} input arguments but received {}.", p.len(), a.len()));
    }
    let v = a.iter().map(mat).collect::<R<Vec<_>>>()?;
    let d = v.iter().find(|x| x.data.len() != 1).map_or(vec![1, 1], |x| x.dims.clone());
    if v.iter().any(|x| x.data.len() != 1 && x.dims != d) {
        return err("The arguments of a symbolic function must have the same size.");
    }
    let b = body(m);
    let k: usize = d.iter().product();
    let at = |i: usize| -> Vec<(S, S)> { p.iter().zip(&v).map(|(p, x)| (mk(Sx::Var(p.clone())), x.data[if x.data.len() == 1 { 0 } else { i }].clone())).collect() };
    timed(|| match (b.data.len(), k) {
        (_, 1) => Ok(each(&b, |e| subs(e, &at(0)))),
        (1, _) => Ok(Arr::new(d.clone(), (0..k).map(|i| subs(&b.data[0], &at(i))).collect()).into()),
        _ => err("A matrix function accepts only scalar arguments."),
    })
}
pub fn has_variables(a: &[Value]) -> bool {
    a.iter().any(|v| matches!(v, Value::Sym(m) if m.data.len() == 1 && m.data[0].as_var().is_some()))
}
/// `f(x, y) = rhs`
pub fn define(a: &[Value], rhs: &Value) -> R<Value> {
    let mut p: Vec<Rc<str>> = vec![];
    for v in a {
        match expr(v).ok().and_then(|e| e.as_var().cloned()) {
            Some(v) if !p.contains(&v) => p.push(v),
            _ => return err_id("symbolic:sym:subsasgn:InvalidArguments", "Invalid indexing assignment. The arguments of a symbolic function must be different symbolic variables."),
        }
    }
    Ok(wrap(&p, body(&mat(rhs)?)).into())
}
/// Subscripts given as symbolic numbers.
pub fn subs_index(m: &Arr<S>) -> R<Value> {
    match to_double(m) {
        Ok(t) if m.data.iter().all(|e| decide(e).is_some() && matches!(**e, Sx::Rel(..))) => Ok(t.fit_class(Class::Logical).into()),
        Ok(t) => Ok(t.into()),
        Err(_) => err_id("MATLAB:badsubscript", "Invalid indexing or function definition. Indexing must follow MATLAB indexing. Function arguments must be symbolic variables, and function body must be sym expression."),
    }
}

// ---- operators ----

fn apply_op(o: BinOp, a: &S, b: &S) -> R<S> {
    use BinOp::*;
    Ok(match o {
        // The same operation on both sides of an equation
        Add | Sub | Mul | MatMul | Div | MatDiv if matches!(**a, Sx::Rel(..)) || matches!(**b, Sx::Rel(..)) => {
            let sides = |e: &S| if let Sx::Rel(r, p, q) = &**e { (Some(*r), p.clone(), q.clone()) } else { (None, e.clone(), e.clone()) };
            let ((r1, a1, a2), (r2, b1, b2)) = (sides(a), sides(b));
            if !matches!(o, Add | Sub) && r1.or(r2) != Some(Rl::Eq) {
                return err("Only equations can be multiplied or divided.");
            }
            rel(r1.or(r2).unwrap(), &apply_op(o, &a1, &b1)?, &apply_op(o, &a2, &b2)?)
        }
        Add => a + b,
        Sub => a - b,
        Mul | MatMul => a * b,
        Div | MatDiv | LDiv | MatLDiv => {
            let (a, b) = if matches!(o, Div | MatDiv) { (a, b) } else { (b, a) };
            if b.is_zero() {
                return err_id("symbolic:kernel:DivisionByZero", "Division by zero.");
            }
            a / b
        }
        Pow | MatPow => {
            if a.is_zero() && sign_of(b) == Some(-1) {
                return err_id("symbolic:kernel:DivisionByZero", "Division by zero.");
            }
            pow(a, b)
        }
        Eq => rel(Rl::Eq, a, b),
        Ne => rel(Rl::Ne, a, b),
        Lt => rel(Rl::Lt, a, b),
        Le => rel(Rl::Le, a, b),
        Gt => rel(Rl::Lt, b, a),
        Ge => rel(Rl::Le, b, a),
        And => fun("and", vec![a.clone(), b.clone()]),
        Or => fun("or", vec![a.clone(), b.clone()]),
    })
}
pub fn binary(o: BinOp, a: &Value, b: &Value) -> R<Value> {
    let (a, b) = (mat(a)?, mat(b)?);
    if let Some(p) = params(&a).or_else(|| params(&b)) {
        let r = binary(o, &body(&a).into(), &body(&b).into())?;
        return Ok(wrap(&p, mat(&r)?).into());
    }
    timed(|| {
        let scalar = a.data.len() == 1 || b.data.len() == 1;
        match o {
            BinOp::MatMul if !scalar => return Ok(matrix::times(&a, &b)?.into()),
            BinOp::MatPow if a.data.len() != 1 || b.data.len() != 1 => {
                let k = b.data.first().filter(|_| b.data.len() == 1).and_then(|k| k.int());
                return match k {
                    Some(k) => Ok(matrix::power(&a, k)?.into()),
                    None => err("The exponent of a symbolic matrix must be an integer."),
                };
            }
            BinOp::MatLDiv if a.data.len() != 1 => return Ok(matrix::solve(&a, &b)?.into()),
            BinOp::MatDiv if b.data.len() != 1 => {
                let r = matrix::solve(&transpose(&b), &transpose(&a))?;
                return Ok(transpose(&r).into());
            }
            _ => {}
        }
        let mut bad = None;
        let (d, v) = crate::ops::broadcast(&a.dims, &b.dims, |i, j| apply_op(o, &a.data[i], &b.data[j]).unwrap_or_else(|e| { bad = Some(e); nan() }))?;
        match bad {
            Some(e) => Err(e),
            None => Ok(Arr::new(d, v).into()),
        }
    })
}
fn elements(m: &Mat, name: &str) -> Value {
    let r = Arr::new(m.dims.clone(), body(m).data.iter().map(|e| f(name, e)).collect());
    match params(m) { Some(p) => wrap(&p, r).into(), None => r.into() }
}
pub fn not(m: &Arr<S>) -> Value {
    elements(m, "not")
}
pub fn conj(m: &Arr<S>) -> Value {
    elements(m, "conj")
}
/// Equal sizes and expressions; numbers compare with symbolic numbers.
pub fn same(a: &Value, b: &Value) -> bool {
    let (Ok(x), Ok(y)) = (mat(a), mat(b)) else { return false };
    x.dims == y.dims && body(&x).data.iter().zip(&body(&y).data).all(|(x, y)| x == y || matches!((x.cx(), y.cx()), (Some(_), Some(_))) && (x - y).is_zero())
}
fn transpose(m: &Mat) -> Mat {
    let (r, c) = (m.dims[0], m.dims[1]);
    Arr::new(vec![c, r], (0..r).flat_map(|i| (0..c).map(move |j| i + j * r)).map(|k| m.data[k].clone()).collect())
}

// ---- functions ----

/// Built-ins for arguments of class sym; None leaves the call to the ordinary version.
pub fn function(it: &mut Interp, name: &str, a: &[Value], nargout: usize) -> R<Option<Vec<Value>>> {
    let p = a.iter().find_map(|v| if let Value::Sym(m) = v { params(m) } else { None });
    let r = guarded(|| run(it, name, a.to_vec(), nargout, p.as_deref()));
    let r = r?;
    // The derivative of f(x) is again a function of x.
    let keeps = ONE.contains(&name) || matches!(name, "diff" | "int" | "simplify" | "expand" | "collect" | "taylor" | "simplifyFraction" | "rewrite" | "combine" | "gradient" | "jacobian" | "hessian" | "subs" | "real" | "sum" | "prod" | "vpa" | "horner" | "partfrac" | "uminus" | "det" | "inv" | "laplacian" | "divergence" | "curl");
    Ok(match (r, p) {
        (Some(v), Some(p)) if keeps => Some(v.into_iter().map(|v| if let Value::Sym(m) = &v { wrap(&p, (**m).clone()).into() } else { v }).collect()),
        (r, _) => r,
    })
}
/// Entry of the functions that exist only for symbolic arguments.
pub fn call(it: &mut Interp, name: &str, a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    match guarded(|| run(it, name, a, nargout, None))? {
        Some(v) => Ok(v),
        None => err(format!("Invalid arguments for '{name}'.")),
    }
}
fn guarded<T>(g: impl FnOnce() -> R<T>) -> R<T> {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| timed(g)));
    r.unwrap_or_else(|p| {
        reset_time();
        let m = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
        err_id("RustLab:internal", format!("Internal error in the symbolic engine: {m}"))
    })
}
/// Functions applied to each element.
const ONE: [&str; 63] = [
    "sin", "cos", "tan", "sec", "csc", "cot", "asin", "acos", "atan", "asec", "acsc", "acot", "sinh", "cosh", "tanh", "sech", "csch", "coth", "asinh", "acosh", "atanh", "asech", "acsch", "acoth", "exp", "log", "log2", "log10", "log1p", "expm1", "sqrt", "abs", "sign", "real",
    "imag", "conj", "angle", "gamma", "factorial", "erf", "erfc", "erfi", "heaviside", "dirac", "floor", "ceil", "round", "fix", "sinint", "cosint", "ei", "logint", "fresnels", "fresnelc", "lambertw", "zeta", "psi", "frac", "expint", "sinc", "not", "logical", "kroneckerDelta",
];
fn default_var(e: &[S], p: Option<&[Rc<str>]>) -> S {
    if let Some(v) = p.and_then(|p| p.first()) {
        return mk(Sx::Var(v.clone()));
    }
    symvar(e).into_iter().min_by_key(distance).unwrap_or_else(|| var("x"))
}
/// Distance of a variable name from x, as `symvar(e, 1)` counts it.
fn distance(v: &S) -> (i32, i32, String) {
    let s = v.as_var().map_or(String::new(), |v| v.to_string());
    let c = s.chars().next().unwrap_or('x') as i32;
    let d = if c < 97 { 100 + (c - 'X' as i32).abs() } else { (c - 'x' as i32).abs() };
    (d, -c, s)
}
fn symvar(e: &[S]) -> Vec<S> {
    let mut v: Vec<Rc<str>> = e.iter().flat_map(vars).collect();
    v.sort();
    v.dedup();
    v.into_iter().map(|v| mk(Sx::Var(v))).collect()
}
/// Replace floating-point numbers by exact ones; the precision tells how to go back.
fn exact(e: &S) -> (S, Option<u32>) {
    let mut p: Option<u32> = None;
    fn go(e: &S, p: &mut Option<u32>) -> S {
        match &**e {
            Sx::Num(c) if !c.exact() => {
                *p = Some(eval::precision(&[c]).min(p.unwrap_or(u32::MAX)));
                let r = |r: &Re| match r { F(f) => Q(f.rat()), r => r.clone() };
                cx(Cx { re: r(&c.re), im: r(&c.im) })
            }
            Sx::Num(_) | Sx::Const(_) | Sx::Var(_) => e.clone(),
            _ => e.map(&mut |k| go(k, p)),
        }
    }
    let r = go(e, &mut p);
    (r, p)
}
/// Do exact algebra on an expression that may contain decimals.
fn algebra(e: &S, g: impl FnOnce(&S) -> S) -> S {
    let (x, p) = exact(e);
    let r = g(&x);
    match p { Some(p) => eval::vpa(&r, p), None => r }
}
fn eq_zero(e: &S) -> R<S> {
    match &**e {
        Sx::Rel(Rl::Eq, a, b) => Ok(a - b),
        Sx::Rel(..) => err_id("symbolic:solve:Inequality", "Inequalities are not supported by solve in RustLab. Solve the corresponding equation instead."),
        _ => Ok(e.clone()),
    }
}
/// A function handle from code.
fn handle(it: &mut Interp, src: &str) -> R<Value> {
    let p = crate::parser::parse(src)?;
    match p.stmts.first().map(|s| &s.kind) {
        Some(StmtKind::Expr(e, _)) => it.eval(e),
        _ => err("Unable to create a function handle."),
    }
}
/// MATLAB code of a matrix.
fn matrix_code(m: &Mat) -> String {
    let c = |e: &S| {
        let s = print::code(e, Style::Code);
        if e.any(&mut |k| matches!(&**k, Sx::Num(c) if !c.exact())) { s.replace("e+", "e") } else { s }
    };
    if m.data.len() == 1 {
        return c(&m.data[0]);
    }
    if m.data.is_empty() {
        return format!("zeros({})", dims_str(&m.dims, ","));
    }
    let l = m.data.iter().map(c).collect::<Vec<_>>().join(",");
    if m.dims[0] == 1 { format!("[{l}]") } else { format!("reshape([{l}],{})", dims_str(&m.dims, ",")) }
}
fn matlab_function(it: &mut Interp, mut a: Vec<Value>) -> R<Value> {
    let vars = take_opt(&mut a, "Vars");
    let file = take_opt(&mut a, "File");
    for o in ["Outputs", "Optimize", "Sparse", "Comments"] {
        take_opt(&mut a, o);
    }
    let p = a.iter().find_map(|v| if let Value::Sym(m) = v { params(m) } else { None });
    let m = a.iter().map(|v| Ok(body(&mat(v)?))).collect::<R<Vec<_>>>()?;
    if m.is_empty() {
        return err("Not enough input arguments.");
    }
    let all: Vec<S> = m.iter().flat_map(|m| m.data.clone()).collect();
    let bad = |g: &str| !ode::known(g) || matches!(g, "diff" | "int" | "limit" | "root" | "symsum" | "symprod" | "subs" | "laplace" | "ilaplace" | "fourier" | "ifourier" | "ztrans" | "iztrans");
    let mut unknown = None;
    for e in &all {
        e.any(&mut |k| { if let Sx::Fun(g, _) = &**k { if bad(g) && (has_var(k) || eval::number(k, 20).is_none()) { unknown = Some(g.to_string()) } } false });
    }
    if let Some(g) = unknown {
        return err(format!("The expression contains '{g}', which has no equivalent as a numeric function."));
    }
    // Numbers without a closed form, such as root(...), go in as decimals.
    let m: Vec<Mat> = m.into_iter().map(|m| Arr::new(m.dims.clone(), m.data.iter().map(|e| {
        fn go(e: &S) -> S {
            if let Sx::Fun(g, _) = &**e { if matches!(&**g, "root" | "int" | "symsum") { return eval::vpa(e, 17); } }
            e.map(&mut go)
        }
        go(e)
    }).collect())).collect();
    let (mut names, mut put): (Vec<String>, Vec<(S, S)>) = (vec![], vec![]);
    let name = |e: &S| e.as_var().map(|v| v.to_string()).ok_or_else(|| MError::new("", "'Vars' must be symbolic variables."));
    match vars {
        Some(Value::Cell(c)) => {
            for (i, v) in c.data.iter().enumerate() {
                let g = if let Some(s) = v.str_opt() { Arr::row(vec![variable(&Value::from(s.as_str()))?]) } else { mat(v)? };
                if g.data.len() == 1 {
                    names.push(name(&g.data[0])?);
                } else {
                    // A vector of variables becomes one argument.
                    let arg = format!("in{}", i + 1);
                    for (j, e) in g.data.iter().enumerate() {
                        put.push((e.clone(), var(&format!("{arg}(:,{})", j + 1))));
                        if g.dims[1] == 1 {
                            put.last_mut().unwrap().1 = var(&format!("{arg}({},:)", j + 1));
                        }
                    }
                    names.push(arg);
                }
            }
        }
        Some(v) if v.is_text() => names = v.str_list()?,
        Some(v) => names = mat(&v)?.data.iter().map(name).collect::<R<_>>()?,
        None => names = match p { Some(p) => p.iter().map(|v| v.to_string()).collect(), None => symvar(&all).iter().map(name).collect::<R<_>>()? },
    }
    let m: Vec<Mat> = m.into_iter().map(|m| Arr::new(m.dims.clone(), m.data.iter().map(|e| subs(e, &put)).collect())).collect();
    let left: Vec<String> = symvar(&m.iter().flat_map(|m| m.data.clone()).collect::<Vec<_>>()).iter().filter_map(|v| v.as_var().map(|v| v.to_string())).filter(|v| !names.contains(v) && !v.contains('(')).collect();
    if !left.is_empty() {
        return err(format!("Free variables '{}' must be included in 'Vars' value.", left.join(",")));
    }
    let code: Vec<String> = m.iter().map(matrix_code).collect();
    if let Some(file) = file {
        let file = file.str()?;
        let path = std::path::PathBuf::from(if file.ends_with(".m") { file.clone() } else { format!("{file}.m") });
        let fname = path.file_stem().map_or("f".into(), |s| s.to_string_lossy().to_string());
        let outs: Vec<String> = (1..=code.len()).map(|i| format!("out{i}")).collect();
        let lines: String = outs.iter().zip(&code).map(|(o, c)| format!("{o} = {c};\n")).collect();
        std::fs::write(&path, format!("function [{}] = {fname}({})\n{lines}end\n", outs.join(","), names.join(","))).map_err(|e| MError::new("", format!("Unable to write '{}': {e}", path.display())))?;
        it.rescan();
        return Ok(it.handle(&fname));
    }
    let b = if code.len() == 1 { code[0].clone() } else { format!("deal({})", code.join(",")) };
    handle(it, &format!("@({}){b}", names.join(",")))
}

fn syms(it: &mut Interp, a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    let words = a.iter().map(|v| v.str()).collect::<R<Vec<_>>>()?;
    if words.is_empty() {
        let mut v: Vec<String> = it.frame().names().iter().map(|n| n.to_string()).collect();
        v.retain(|n| matches!(it.frame().get(n), Some(Value::Sym(_))));
        v.sort();
        if nargout == 0 {
            let l = v.iter().map(|s| format!("{s}  ")).collect::<String>();
            it.out(&format!("\nYour symbolic variables are:\n\n{}\n\n", l.trim_end()));
            return Ok(vec![]);
        }
        return Ok(vec![Value::cellstr(&v, true)]);
    }
    // Words that belong together: f(x, y) and [2 3]
    let mut w: Vec<String> = vec![];
    let mut open = 0i32;
    for s in &words {
        if open > 0 { let l = w.last_mut().unwrap(); l.push(' '); l.push_str(s) } else { w.push(s.clone()) }
        open += s.chars().map(|c| match c { '(' | '[' => 1, ')' | ']' => -1, _ => 0 }).sum::<i32>();
    }
    let mut set = Assume::default();
    let mut known = false;
    while w.len() > 1 {
        if !assumption(&w[w.len() - 1], &mut set) {
            break;
        }
        known = true;
        w.pop();
    }
    // A size at the end holds for all variables.
    let size = if w.last().is_some_and(|t| t.starts_with('[') || t.chars().all(|c| c.is_ascii_digit())) { w.pop() } else { None };
    for s in &w {
        let s = s.trim_matches(',').to_string();
        if let Some((name, args)) = s.split_once('(') {
            let Some(args) = args.strip_suffix(')').filter(|_| valid(name)) else { return err(format!("Invalid function definition '{s}'.")) };
            let p: Vec<&str> = args.split([',', ' ']).filter(|s| !s.is_empty()).collect();
            if p.is_empty() || !p.iter().all(|p| valid(p)) {
                return err(format!("Invalid function definition '{s}'."));
            }
            for v in &p {
                it.frame().set(&(*v).into(), scalar(var(v)));
            }
            let b = raw(name, p.iter().map(|v| var(v)).collect());
            let p: Vec<Rc<str>> = p.iter().map(|v| (*v).into()).collect();
            it.frame().set(&name.into(), wrap(&p, Arr::new(vec![1, 1], vec![b])).into());
            continue;
        }
        if !valid(&s) {
            return err_id("symbolic:syms:InvalidName", format!("Not a valid variable name: '{s}'."));
        }
        let m = match &size {
            Some(t) => {
                let d: Vec<usize> = t.trim_matches(['[', ']']).split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse().map_err(|_| MError::new("", "The size of a symbolic array must be given by integers."))).collect::<R<_>>()?;
                let m = named(&s, &d)?;
                for e in &m.data {
                    let v = e.as_var().unwrap().clone();
                    assume(&v, known.then_some(set));
                    it.frame().set(&v, scalar(e.clone()));
                }
                m
            }
            None => {
                assume(&s, known.then_some(set));
                Arr::new(vec![1, 1], vec![var(&s)])
            }
        };
        it.frame().set(&s.as_str().into(), m.into());
    }
    Ok(vec![])
}
/// Array of variables a1, a2, ... or a1_1, ...
fn named(s: &str, d: &[usize]) -> R<Mat> {
    let d = if d.len() == 1 { vec![d[0], d[0]] } else { norm_dims(d.to_vec()) };
    if d.iter().product::<usize>() > 100_000 {
        return err("The symbolic array is too large.");
    }
    let vector = d.len() == 2 && (d[0] == 1 || d[1] == 1);
    let v = (0..d.iter().product()).map(|mut k: usize| {
        let ix: Vec<String> = d.iter().map(|m| { let i = k % m; k /= m; (i + 1).to_string() }).collect();
        let ix = if vector { vec![ix.iter().map(|s| s.parse::<usize>().unwrap()).max().unwrap().to_string()] } else { ix };
        if s.contains("%d") {
            var(&ix.iter().fold(s.to_string(), |s, i| s.replacen("%d", i, 1)))
        } else {
            var(&format!("{s}{}", ix.join("_")))
        }
    }).collect();
    Ok(Arr::new(d, v))
}
/// Add a named set such as 'positive'; false if the word is something else.
fn assumption(w: &str, a: &mut Assume) -> bool {
    a.real |= matches!(w, "real" | "positive" | "integer" | "rational");
    match w {
        "real" | "clear" => {}
        "positive" => { a.sign = 1; a.zero = false; }
        "integer" => { a.int = true; a.rational = true; }
        "rational" => a.rational = true,
        _ => return false,
    }
    true
}
/// Assumptions from a condition such as x > 0.
fn assume_cond(e: &S, clear: bool) -> R<()> {
    let fail = || err("Only assumptions about one variable, such as x > 0 or in(x, 'integer'), are supported.");
    match &**e {
        Sx::Fun(g, a) if &**g == "and" => return a.iter().enumerate().try_for_each(|(i, x)| assume_cond(x, clear && i == 0)),
        Sx::Rel(o, a, b) => {
            let (v, c, less) = match (a.as_var(), b.as_var()) {
                (Some(v), _) => (v, b, true),
                (_, Some(v)) => (v, a, false),
                _ => return fail(),
            };
            let mut s = if clear { Assume::default() } else { assumed(v) };
            let mut ends = if clear { Bounds::default() } else { bounds(v) };
            if has_var(c) {
                return fail();
            }
            let at = c.clone();
            let c = sign_of(c);
            match (o, less, c) {
                (Rl::Ne, _, Some(0)) => s.zero = false,
                (Rl::Lt | Rl::Le, _, Some(c)) => {
                    s.real = true;
                    let open = *o == Rl::Lt;
                    if less && c <= 0 {
                        s.sign = -1;
                        s.zero = c == 0 && !open;
                    } else if !less && c >= 0 {
                        s.sign = 1;
                        s.zero = c == 0 && !open;
                    }
                    let end = &mut ends[less as usize];
                    // The tighter of two ends counts.
                    let tighter = end.as_ref().is_none_or(|(old, was)| match sign_of(&(&at - old)) { Some(0) => open || !was, Some(k) => (k > 0) != less, None => true });
                    if tighter {
                        *end = (c != 0).then_some((at, open));
                    }
                }
                _ => return fail(),
            }
            assume(v, Some(s));
            set_bounds(v, ends);
        }
        Sx::Fun(g, a) if &**g == "in" => {
            let Some(v) = a[0].as_var() else { return fail() };
            let mut s = if clear { Assume::default() } else { assumed(v) };
            assumption(&text(&a[1]), &mut s);
            if clear {
                assume(v, None);
            }
            assume(v, Some(s));
        }
        _ => return fail(),
    }
    Ok(())
}
fn assumptions(only: Option<&S>) -> Vec<S> {
    let set = |v: &S, s: &str| raw("in", vec![v.clone(), var(s)]);
    all_assumed().into_iter().filter(|(v, _)| only.is_none_or(|e| vars(e).contains(v))).flat_map(|(v, a)| {
        let [lo, hi] = bounds(&v);
        let v = mk(Sx::Var(v));
        let mut o = vec![];
        if a.int {
            o.push(set(&v, "integer"));
        } else if a.rational {
            o.push(set(&v, "rational"));
        } else if a.real && a.sign == 0 && lo.is_none() && hi.is_none() {
            o.push(set(&v, "real"));
        }
        let r = if a.zero { Rl::Le } else { Rl::Lt };
        let of = |open: bool| if open { Rl::Lt } else { Rl::Le };
        match (lo, a.sign) {
            (Some((b, open)), _) => o.push(rel(of(open), &b, &v)),
            (None, 1) => o.push(rel(r, &n(0), &v)),
            _ => {}
        }
        match (hi, a.sign) {
            (Some((b, open)), _) => o.push(rel(of(open), &v, &b)),
            (None, -1) => o.push(rel(r, &v, &n(0))),
            _ => {}
        }
        o
    }).collect()
}

fn solve_call(it: &mut Interp, mut a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    let conditions = match take_opt(&mut a, "ReturnConditions") { Some(v) => v.is_true()?, None => false };
    let real = match take_opt(&mut a, "Real") { Some(v) => v.is_true()?, None => false };
    let principal = match take_opt(&mut a, "PrincipalValue") { Some(v) => v.is_true()?, None => false };
    for o in ["MaxDegree", "IgnoreAnalyticConstraints", "IgnoreProperties"] {
        take_opt(&mut a, o);
    }
    let (eq, x) = equations(&a)?;
    if eq.is_empty() {
        return err("Not enough input arguments.");
    }
    if eq.iter().any(|e| e.any(&mut |k| matches!(&**k, Sx::Rel(Rl::Lt | Rl::Le | Rl::Ne, ..)))) {
        return inequalities(it, &eq, &x, conditions, nargout);
    }
    let (ex, p): (Vec<S>, Vec<Option<u32>>) = eq.iter().map(|e| eq_zero(e).map(|e| exact(&e))).collect::<R<Vec<_>>>()?.into_iter().unzip();
    let prec = p.into_iter().flatten().min();
    let x = if x.is_empty() { if ex.len() == 1 { vec![default_var(&ex, None)] } else { let mut v = symvar(&ex); if v.len() > ex.len() { v.sort_by_key(distance); v.truncate(ex.len()); v.sort(); } v } } else { x };
    // Unknown functions such as y(t) act as variables.
    let hid: Vec<(S, S)> = x.iter().enumerate().filter(|(_, v)| v.as_var().is_none()).map(|(i, v)| (v.clone(), hidden(&format!("f{i}")))).collect();
    let ex: Vec<S> = ex.iter().map(|e| subs(e, &hid)).collect();
    let xs: Vec<S> = x.iter().map(|v| hid.iter().find(|h| h.0 == *v).map_or(v.clone(), |h| h.1.clone())).collect();
    if conditions && ex.len() == 1 && xs.len() == 1 && !real {
        // Waves have solutions without end: all of them are given with a parameter.
        if let Some((first, period)) = cond::periodic(&ex[0], &xs[0]).filter(|(v, _)| !v.is_empty()) {
            let k = var(if has_named(&ex, "k") { "l" } else { "k" });
            let v = first.iter().map(|a| vec![a + &period * &k]).collect::<Vec<_>>();
            let c = vec![raw("in", vec![k.clone(), var("integer")]); v.len()];
            return with_conditions(&x, v, vec![k], c, nargout);
        }
    }
    let mut every = false;
    let mut sols: Option<Vec<Vec<S>>> = if ex.len() == 1 && xs.len() == 1 { solve::solve(&ex[0], &xs[0]).map(|v| v.into_iter().map(|r| vec![r]).collect()) } else { solve::system(&ex, &xs) };
    if ex.len() == 1 && xs.len() == 1 && sols.as_ref().is_some_and(|s| s.iter().any(|s| s[0] == xs[0])) {
        // Every number solves the equation.
        every = true;
        sols = Some(vec![vec![n(0)]]);
    }
    if let Some(v) = &mut sols {
        let is_re = |r: &S| has_var(r) || r.rat().is_some() || eval::number(r, 20).is_none_or(|c| c.is_real());
        v.retain(|s| (!real || s.iter().all(is_re)) && s.iter().zip(&xs).all(|(r, x)| { let a = x.as_var().map(|v| assumed(v)).unwrap_or_default(); (!a.real || is_re(r)) && (a.sign == 0 || sign_of(r).is_none_or(|s| s == a.sign as i32 || s == 0 && a.zero)) && x.as_var().is_none_or(|v| { let [lo, hi] = bounds(v); let ok = |e: Option<(S, bool)>, k: i32| e.is_none_or(|(b, open)| sign_of(&(r - b)).is_none_or(|s| s == k || s == 0 && !open)); ok(lo, 1) && ok(hi, -1) }) }));
        if principal {
            v.truncate(1);
        }
    }
    let sols = match sols {
        Some(v) => v,
        None => {
            // As MATLAB: fall back to a numeric solution if there are no parameters.
            let free = symvar(&ex).iter().any(|v| !xs.contains(v));
            let v = if free { None } else { numeric(it, &ex, &xs, None, digits()) };
            match v {
                Some(v) if !v.is_empty() => {
                    it.warn("symbolic:solve:FallbackToNumerical", "Unable to solve symbolically. Returning a numeric solution using vpasolve.");
                    v
                }
                _ => {
                    it.warn("symbolic:solve:warnmsg3", "Unable to find explicit solution. For options, see help.");
                    vec![]
                }
            }
        }
    };
    if conditions {
        if every {
            return with_conditions(&x, vec![vec![x[0].clone()]], vec![x[0].clone()], vec![raw("symtrue", vec![])], nargout);
        }
        // Denominators of a solution must not vanish.
        let c = sols.iter().map(|s| {
            let mut l: Vec<S> = vec![];
            for e in s {
                for d in poly::numden(e).1.factors() {
                    let d = if let Sx::Pow(b, _) = &*d { b.clone() } else { d };
                    let r = rel(Rl::Ne, &d, &n(0));
                    if has_var(&d) && !positive(&d) && !l.contains(&r) {
                        l.push(r);
                    }
                }
            }
            match l.len() { 0 => raw("symtrue", vec![]), 1 => l.remove(0), _ => fun("and", l) }
        }).collect();
        return with_conditions(&x, sols, vec![], c, nargout);
    }
    let fin = |e: &S| match prec { Some(p) => eval::vpa(e, p), None => e.clone() };
    let cols: Vec<Value> = (0..x.len()).map(|j| col(sols.iter().map(|s| fin(&s[j])).collect())).collect();
    outputs(&x, cols, nargout)
}
fn has_named(e: &[S], k: &str) -> bool {
    e.iter().any(|e| vars(e).iter().any(|v| &**v == k))
}
/// The unknowns, then the parameters of the solutions and what must hold for each.
fn with_conditions(x: &[S], sols: Vec<Vec<S>>, par: Vec<S>, c: Vec<S>, nargout: usize) -> R<Vec<Value>> {
    let mut o: Vec<Value> = (0..x.len()).map(|j| col(sols.iter().map(|s| s[j].clone()).collect())).collect();
    o.extend([row(par), col(c)]);
    if nargout > 1 {
        if nargout > o.len() {
            return err("Too many output arguments.");
        }
        return Ok(o);
    }
    let names = x.iter().map(|v| match &**v { Sx::Fun(g, _) => g.to_string(), _ => text(v) }).chain(["parameters".into(), "conditions".into()]).collect::<Vec<String>>();
    Ok(vec![StructArr::from_pairs(names.iter().map(|s| s.as_str()).zip(o).collect()).into()])
}
fn inequalities(it: &mut Interp, eq: &[S], x: &[S], conditions: bool, nargout: usize) -> R<Vec<Value>> {
    let eq: Vec<S> = eq.iter().map(|e| if matches!(&**e, Sx::Rel(..) | Sx::Fun(..)) { exact(e).0 } else { rel(Rl::Eq, e, &n(0)) }).collect();
    let x = if x.is_empty() { vec![default_var(&eq, None)] } else { x.to_vec() };
    let found = if x.len() == 1 && symvar(&eq).iter().all(|v| *v == x[0]) { cond::ranges(&eq, &x[0]) } else { None };
    let Some(mut r) = found else {
        it.warn("symbolic:solve:warnmsg3", "Unable to find explicit solution. For options, see help.");
        let none = vec![vec![]; 0];
        return if conditions { with_conditions(&x, none, vec![], vec![], nargout) } else { outputs(&x, x.iter().map(|_| col(vec![])).collect(), nargout) };
    };
    // Assumptions about the unknown cut the ranges.
    if let Some(v) = x[0].as_var() {
        let (a, [lo, hi]) = (assumed(v), bounds(v));
        let mut more = eq.clone();
        more.extend(lo.map(|(b, open)| rel(if open { Rl::Lt } else { Rl::Le }, &b, &x[0])));
        more.extend(hi.map(|(b, open)| rel(if open { Rl::Lt } else { Rl::Le }, &x[0], &b)));
        if a.sign != 0 {
            let o = if a.zero { Rl::Le } else { Rl::Lt };
            more.push(if a.sign > 0 { rel(o, &n(0), &x[0]) } else { rel(o, &x[0], &n(0)) });
        }
        if more.len() > eq.len() {
            if let Some(q) = cond::ranges(&more, &x[0]) {
                r = q;
            }
        }
    }
    if conditions {
        let free = r.iter().any(|r| r.point().is_none());
        let s = r.iter().map(|r| vec![r.point().unwrap_or(&x[0]).clone()]).collect();
        let c = r.iter().map(|r| if r.point().is_some() { raw("symtrue", vec![]) } else { r.text(&x[0]) }).collect();
        return with_conditions(&x, s, if free { x.clone() } else { vec![] }, c, nargout);
    }
    if r.iter().any(|r| r.point().is_none()) {
        it.warn("symbolic:solve:ParametrizedInequalities", &format!("Only one number from each range is returned. To get the ranges, set 'ReturnConditions' to true. The unknown is '{}'.", text(&x[0])));
    }
    outputs(&x, vec![col(r.iter().map(|r| r.point().cloned().unwrap_or_else(|| r.inside())).collect())], nargout)
}
/// Several unknowns: one struct, or one output for each.
fn outputs(x: &[S], cols: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    if x.len() == 1 {
        return Ok(cols);
    }
    if nargout <= 1 {
        let names: Vec<String> = x.iter().map(|v| match &**v { Sx::Fun(g, _) => g.to_string(), _ => text(v) }).collect();
        return Ok(vec![StructArr::from_pairs(names.iter().map(|s| s.as_str()).zip(cols).collect()).into()]);
    }
    if nargout > x.len() {
        return err("The number of outputs must not exceed the number of unknowns.");
    }
    Ok(cols)
}
/// Split arguments into equations and the variables that follow them.
fn equations(a: &[Value]) -> R<(Vec<S>, Vec<S>)> {
    let m = a.iter().map(|v| Ok(body(&mat(v)?))).collect::<R<Vec<_>>>()?;
    let is_var = |m: &Mat| !m.data.is_empty() && m.data.iter().all(|e| e.as_var().is_some() || matches!(&**e, Sx::Fun(f, _) if !ode::known(f)));
    let k = m.iter().rposition(|m| !is_var(m)).map_or(1, |i| i + 1).min(m.len());
    let flat = |m: &[Mat]| m.iter().flat_map(|m| m.data.clone()).collect::<Vec<S>>();
    Ok((flat(&m[..k]), flat(&m[k..])))
}
fn numeric(it: &mut Interp, eq: &[S], x: &[S], start: Option<&Value>, p: u32) -> Option<Vec<Vec<S>>> {
    // All roots of a polynomial
    if eq.len() == 1 && x.len() == 1 && start.is_none() {
        if let Some(v) = solve::numeric_roots(&eq[0], &x[0], p) {
            return Some(v.into_iter().map(|r| vec![r]).collect());
        }
    }
    if eq.len() < x.len() {
        return None;
    }
    let mut starts: Vec<Vec<f64>> = vec![];
    let mut range: Option<(f64, f64)> = None;
    let mut one = |v: &Value| -> Option<Vec<f64>> {
        let t = to_double(&mat(v).ok()?).ok()?;
        if t.re.len() == 2 * x.len() && x.len() == 1 {
            range = Some((t.re[0], t.re[1]));
            return None;
        }
        (t.re.len() == x.len()).then_some(t.re)
    };
    if let Some(v) = start {
        starts.extend(one(v));
    }
    let seeds = [0.7, -0.6, 1.9, -2.3, 0.05, 4.1, -5.2, 9.7, -13.0, 27.0, -40.0, 110.0];
    if let Some((a, b)) = range {
        starts.extend((0..12).map(|k| vec![a + (b - a) * (k as f64 + 0.5) / 12.0]));
    } else if starts.is_empty() {
        starts.push(vec![0.0; x.len()]);
        for k in 0..30 {
            starts.push((0..x.len()).map(|i| if k < 12 { seeds[(k + 5 * i) % 12] } else { 10.0 * (it.rng.rand() - 0.5) }).collect());
        }
    }
    let ok = |z: &[Cx]| range.is_none_or(|(a, b)| z[0].is_real() && (a..=b).contains(&z[0].c64().0));
    for s in starts {
        let z: Vec<Cx> = s.iter().map(|v| Cx::flt(Flt::from_f64(*v, p + 10), Flt::int(0, p + 10))).collect();
        if let Some(z) = solve::newton(&eq[..x.len()], x, &z, p).filter(|z| ok(z)) {
            let env: Vec<(S, Cx)> = x.iter().cloned().zip(z.iter().cloned()).collect();
            if eq[x.len()..].iter().all(|e| eval::at(e, &env, p).is_some_and(|c| { let c = c.c64(); c.0.hypot(c.1) < 1e-10 })) {
                let v = z.iter().map(|c| eval::vpa(&cx(c.clone()), p)).collect();
                return Some(vec![v]);
            }
        }
    }
    None
}
fn dsolve_call(mut a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    for o in ["IgnoreAnalyticConstraints", "MaxDegree", "Implicit", "ExpansionPoint", "Order"] {
        take_opt(&mut a, o);
    }
    if a.iter().any(|v| v.is_text()) {
        return err_id("symbolic:dsolve:CharacterInput", "Support of character vectors and strings has been removed. Use sym objects to define differential equations instead.");
    }
    let all: Vec<S> = a.iter().map(|v| Ok(body(&mat(v)?).data)).collect::<R<Vec<_>>>()?.concat();
    // Conditions hold at points, equations for the variable.
    let (eq, cond): (Vec<S>, Vec<S>) = all.into_iter().partition(|e| !ode::unknowns(std::slice::from_ref(e)).is_empty() && !e.any(&mut |k| matches!(&**k, Sx::Fun(g, _) if &**g == "subs")));
    if eq.is_empty() {
        return err("No differential equation was given.");
    }
    for e in eq.iter().chain(&cond) {
        if !matches!(**e, Sx::Rel(Rl::Eq, ..)) && matches!(**e, Sx::Rel(..)) {
            return err("Only equations are allowed.");
        }
    }
    let v = ode::dsolve(&eq, &cond)?;
    let (f, s): (Vec<S>, Vec<Vec<S>>) = v.into_iter().unzip();
    outputs(&f, s.into_iter().map(col).collect(), nargout)
}
fn subs_call(it: &mut Interp, a: &[Value]) -> R<Value> {
    let g = body(&mat(&a[0])?);
    let mut m: Vec<(S, Mat)> = vec![];
    let list = |v: &Value| -> Vec<Value> {
        match v {
            Value::Cell(c) => c.data.clone(),
            v => vec![v.clone()],
        }
    };
    let old = |v: &Value| -> R<Mat> { match v.str_opt() { Some(s) if valid(&s) => Ok(Arr::new(vec![1, 1], vec![var(&s)])), _ => Ok(body(&mat(v)?)) } };
    match a {
        [_] => {
            for v in symvar(&g.data) {
                let name = v.as_var().unwrap().clone();
                if let Some(x) = it.frame().get(&name).filter(|x| matches!(x, Value::Num(_) | Value::Sym(_))) {
                    let x = body(&mat(&x)?);
                    if !(x.data.len() == 1 && x.data[0] == v) {
                        m.push((v, x));
                    }
                }
            }
        }
        [_, Value::Struct(s)] => {
            for k in &s.keys {
                m.push((var(k), body(&mat(s.get(k).unwrap_or(&Value::empty()))?)));
            }
        }
        [_, new] => {
            let v = params(&mat(&a[0])?).map(|p| mk(Sx::Var(p[0].clone()))).unwrap_or_else(|| default_var(&g.data, None));
            m.push((v, body(&mat(new)?)));
        }
        [_, o, nw] => {
            let (o, nw) = (list(o), list(nw));
            let olds: Vec<Mat> = o.iter().map(old).collect::<R<_>>()?;
            if olds.len() == 1 && olds[0].data.len() > 1 {
                // subs(f, [x y], [1 2])
                let v: Vec<Mat> = if nw.len() == 1 { mat(&nw[0])?.data.into_iter().map(|e| Arr::new(vec![1, 1], vec![e])).collect() } else { nw.iter().map(mat).collect::<R<_>>()? };
                if v.len() != olds[0].data.len() && v.len() != 1 {
                    return err_id("symbolic:sym:subs:InconsistentSize", "Inconsistent size of the third argument.");
                }
                for (i, e) in olds[0].data.iter().enumerate() {
                    m.push((e.clone(), body(&v[if v.len() == 1 { 0 } else { i }])));
                }
            } else {
                if nw.len() != olds.len() && nw.len() != 1 {
                    if olds.len() == 1 {
                        return err("Inconsistent size of the third argument.");
                    }
                    return err_id("symbolic:sym:subs:InconsistentSize", "Inconsistent size of the third argument.");
                }
                for (i, o) in olds.iter().enumerate() {
                    m.push((one_of(o)?.clone(), body(&mat(&nw[if nw.len() == 1 { 0 } else { i }])?)));
                }
            }
        }
        _ => return err_id("MATLAB:maxrhs", "Too many input arguments."),
    }
    let shape = m.iter().find(|x| x.1.data.len() != 1).map(|x| x.1.dims.clone());
    if let Some(d) = &shape {
        if m.iter().any(|x| x.1.data.len() != 1 && x.1.dims != *d) {
            return err("The arrays of new values must have the same size.");
        }
        if g.data.len() != 1 {
            return err("Arrays can only replace the variables of a scalar expression.");
        }
    }
    let at = |i: usize| m.iter().map(|(v, x)| (v.clone(), x.data[if x.data.len() == 1 { 0 } else { i }].clone())).collect::<Vec<_>>();
    // Substitute at once; a name that is both old and new does not chain.
    Ok(match shape {
        None => { let w = at(0); each(&g, |e| subs(e, &w)) }
        Some(d) => Arr::new(d.clone(), (0..d.iter().product()).map(|i| subs(&g.data[0], &at(i))).collect()).into(),
    })
}
/// Terms of a polynomial in several variables: exponents and coefficients, lowest first.
fn monomials(e: &S, v: &[S]) -> R<Vec<(Vec<i64>, S)>> {
    let mut m: BTreeMap<Vec<i64>, Vec<S>> = BTreeMap::new();
    for t in expand(e).terms() {
        let mut k = vec![0; v.len()];
        let mut c = vec![];
        for x in t.factors() {
            let (b, p) = x.base_exp();
            match (v.iter().position(|v| *v == b), p.int().filter(|p| *p >= 0)) {
                (Some(i), Some(p)) => k[i] = p,
                _ if v.iter().any(|v| depends(&x, v)) => return err_id("symbolic:coeffs:NotPolynomial", "First argument must be a polynomial in the given variables."),
                _ => c.push(x),
            }
        }
        m.entry(k).or_default().push(mul(c));
    }
    Ok(m.into_iter().map(|(k, c)| (k, add(c))).filter(|x| !x.1.is_zero()).collect())
}
fn factor_list(e: &S) -> Vec<S> {
    if let Some(r) = e.rat() {
        if r.is_zero() || r.abs().is_one() {
            return vec![e.clone()];
        }
        let mut o = if r.is_neg() { vec![n(-1)] } else { vec![] };
        for (p, k) in small_primes(&r.n.abs()) {
            o.extend((0..k).map(|_| rat(Rat::int(p.clone()))));
        }
        for (p, k) in small_primes(&r.d) {
            o.extend((0..k).map(|_| rat(Rat::int(p.clone()).inv())));
        }
        return o;
    }
    let g = simplify::factored(e, false);
    let mut o = vec![];
    for x in frac_order(&g) {
        match (&*x, x.base_exp().1.int()) {
            (Sx::Pow(b, _), Some(k)) if !matches!(**b, Sx::Num(_)) => (0..k.abs()).for_each(|_| o.push(if k > 0 { b.clone() } else { n(1) / b })),
            _ => o.push(x),
        }
    }
    o
}
/// Factors in the order in which they are displayed.
fn frac_order(e: &S) -> Vec<S> {
    let f = print::frac(e);
    let c = if f.neg { f.c.neg() } else { f.c };
    let mut o = if c.is_one() { vec![] } else { vec![cx(c)] };
    let mut num = f.num;
    num.sort_by_cached_key(|x| { let (b, _) = x.base_exp(); let k = if let Sx::Add(v) = &*b { v.len() } else { 0 }; let d = poly::coeffs_in(&b, &default_var(std::slice::from_ref(&b), None)).map_or(0, |c| c.len()); (k > 0, d, k) });
    o.extend(num);
    o.extend(f.den.iter().map(|x| n(1) / x));
    if o.is_empty() { vec![n(1)] } else { o }
}
fn is_const_name(name: &str) -> bool {
    matches!(name, "heaviside" | "dirac" | "sinint" | "cosint" | "ei" | "logint" | "fresnels" | "fresnelc" | "lambertw" | "zeta" | "psi" | "erfi" | "kroneckerDelta" | "piecewise" | "sinc")
}
/// Numeric version of functions that exist only here: heaviside(2), sinint([1 2]), ...
fn on_numbers(name: &str, a: &[Value]) -> R<Value> {
    if name == "piecewise" {
        // Called by the code matlabFunction writes.
        let t = a.iter().map(|v| v.tensor().cloned()).collect::<R<Vec<_>>>()?;
        let d = t.iter().find(|t| t.re.len() != 1).map_or(vec![1, 1], |t| t.dims.clone());
        if t.iter().any(|x| x.re.len() != 1 && x.dims != d) {
            return err("The arguments of piecewise must have the same size.");
        }
        let at = |t: &Tensor, i: usize| t.re[if t.re.len() == 1 { 0 } else { i }];
        return Ok(Tensor::new(d.clone(), (0..d.iter().product()).map(|i| {
            for c in t.chunks(2) {
                if c.len() == 1 { return at(&c[0], i); }
                if at(&c[0], i) != 0.0 { return at(&c[1], i); }
            }
            f64::NAN
        }).collect()).into());
    }
    let m = a.iter().map(mat).collect::<R<Vec<_>>>()?;
    let x = &m[m.len() - 1];
    let g = |e: &S| -> R<(f64, f64)> {
        if name == "sinc" {
            let v = double(e)?.0 * std::f64::consts::PI;
            return Ok((if v == 0.0 { 1.0 } else { v.sin() / v }, 0.0));
        }
        let mut w: Vec<S> = m[..m.len() - 1].iter().map(|m| one_of(m).cloned()).collect::<R<_>>()?;
        w.push(e.clone());
        double(&fun(name, w)).or(Ok((f64::NAN, 0.0)))
    };
    let (re, im) = x.data.iter().map(g).collect::<R<Vec<_>>>()?.into_iter().unzip();
    Ok(Tensor::complex(x.dims.clone(), re, im).into())
}
fn vector(v: Option<&Value>, e: &[S], p: Option<&[Rc<str>]>) -> R<Vec<S>> {
    match v {
        Some(v) => mat(v)?.data.iter().map(|x| variable(&scalar(x.clone()))).collect(),
        None => Ok(match p { Some(p) => p.iter().map(|v| mk(Sx::Var(v.clone()))).collect(), None => symvar(e) }),
    }
}

#[allow(clippy::cognitive_complexity)]
fn run(it: &mut Interp, name: &str, mut a: Vec<Value>, nargout: usize, fp: Option<&[Rc<str>]>) -> R<Option<Vec<Value>>> {
    let has_sym = a.iter().any(|v| matches!(v, Value::Sym(_)));
    if name == "syms" {
        return syms(it, a, nargout).map(Some);
    }
    if is_const_name(name) && !has_sym && !a.is_empty() && a.iter().all(|v| matches!(v, Value::Num(t) if t.class != Class::Char)) {
        return on_numbers(name, &a).map(|v| Some(vec![v]));
    }
    // Work on the bodies of symbolic functions, except where the function itself matters.
    let whole = matches!(name, "class" | "isa" | "argnames" | "formula" | "matlabFunction" | "subs" | "dsolve" | "isempty" | "size" | "numel" | "length" | "fplot" | "ezplot" | "disp" | "display" | "deal" | "cellfun" | "arrayfun" | "struct" | "isequal" | "compose" | "finverse");
    if !whole {
        for v in &mut a {
            if let Value::Sym(m) = v {
                if is_fun(m) {
                    *v = body(m).into();
                }
            }
        }
    }
    let ok = |v: Value| -> R<Option<Vec<Value>>> { Ok(Some(vec![v])) };
    let need = |k: usize| -> R<()> { if a.len() < k { err_id("MATLAB:minrhs", "Not enough input arguments.") } else { Ok(()) } };
    let extra = |k: usize| -> R<()> { if a.len() > k { err_id("MATLAB:maxrhs", "Too many input arguments.") } else { Ok(()) } };
    if ONE.contains(&name) {
        if name == "logical" {
            need(1)?;
            let m = mat(&a[0])?;
            let v = m.data.iter().map(literal).collect::<R<Vec<_>>>()?;
            return ok(Value::logical(m.dims, v));
        }
        need(1)?;
        if name == "kroneckerDelta" || name == "lambertw" && a.len() == 2 || name == "dirac" && a.len() == 2 {
            let m = a.iter().map(mat).collect::<R<Vec<_>>>()?;
            let w: Vec<S> = m.iter().map(|m| one_of(m).cloned()).collect::<R<_>>()?;
            if name == "kroneckerDelta" {
                let y = w.get(1).cloned().unwrap_or_else(|| n(0));
                let r = decide(&rel(Rl::Eq, &w[0], &y)).map_or_else(|| raw(name, vec![w[0].clone(), y.clone()]), |b| n(b as i64));
                return ok(scalar(r));
            }
            return ok(scalar(fun(name, w)));
        }
        if name == "round" && a.len() == 2 {
            let k = expr(&a[1])?.int().filter(|k| k.abs() < 400).ok_or_else(|| MError::new("", "The number of digits must be an integer."))?;
            let s = n(10).powi(k);
            return ok(each(&mat(&a[0])?, |e| f("round", &(e * &s)) / &s));
        }
        let m = mat(&a[0])?;
        if name == "log" || name == "log2" || name == "log10" {
            extra(1)?;
        }
        return ok(each(&m, |e| match name {
            "expint" => f("ei", &-e) * n(-1),
            "sinc" => if e.is_zero() { n(1) } else { f("sin", &(pi() * e)) / (pi() * e) },
            "sec" | "csc" | "cot" | "tan" | "coth" | "csch" | "atanh" | "gamma" | "factorial" => { let r = f(name, e); if r.is_nan() && !e.is_nan() { inf() } else { r } }
            _ => f(name, e),
        }));
    }
    let first = |a: &[Value]| -> R<Mat> { mat(a.first().ok_or_else(|| MError::new("MATLAB:minrhs", "Not enough input arguments."))?) };
    let boolean = |b: bool| -> R<Option<Vec<Value>>> { Ok(Some(vec![b.into()])) };
    match name {
        // ---- creation and conversion ----
        "sym" => {
            need(1)?;
            let set = a.last().and_then(|v| v.str_opt()).filter(|_| a.len() > 1);
            if let Some(s) = a[0].str_opt() {
                if valid(&s) || s.contains("%d") {
                    let mut k = Assume::default();
                    if let Some(w) = &set {
                        if !assumption(w, &mut k) {
                            return err(format!("Unknown set '{w}'. Use 'real', 'positive', 'integer', 'rational' or 'clear'."));
                        }
                        a.pop();
                    }
                    let m = if a.len() > 1 {
                        let d = a[1..].iter().map(|v| Ok(v.tensor()?.re.clone())).collect::<R<Vec<_>>>()?.concat();
                        if d.iter().any(|x| *x < 0.0 || x.fract() != 0.0) || d.is_empty() {
                            return err("The size of a symbolic array must be given by nonnegative integers.");
                        }
                        named(&s, &d.iter().map(|x| *x as usize).collect::<Vec<_>>())?
                    } else {
                        Arr::new(vec![1, 1], vec![match &*s { "pi" => pi(), "inf" | "Inf" => inf(), "NaN" => nan(), "i" if a.len() == 1 => im(), "eulergamma" => mk(Sx::Const(K::Euler)), _ => var(&s) }])
                    };
                    if set.is_some() {
                        m.data.iter().filter_map(|e| e.as_var()).for_each(|v| assume(v, (k != Assume::default()).then_some(k)));
                    }
                    return ok(m.into());
                }
                return match Rat::parse(s.trim()) {
                    Some(r) => ok(scalar(rat(r))),
                    None if s.trim().starts_with(|c: char| c.is_ascii_digit() || c == '-') => ok(scalar(parse_text(&s)?)),
                    None => err_id("symbolic:sym:sym:InvalidText", format!("Character vectors and strings in the first argument can only specify a variable or number. To evaluate character vectors and strings representing symbolic expressions, use 'str2sym'.\nGiven: {s}")),
                };
            }
            if let Value::Func(g) = &a[0] {
                let FuncValue::Anon { params: p, .. } = &**g else {
                    let v = var("x");
                    let r = it.call1(&a[0], vec![scalar(v)])?;
                    return ok(to_sym(&r)?);
                };
                let p = p.clone();
                let r = it.call1(&a[0], p.iter().map(|v| scalar(mk(Sx::Var(v.clone())))).collect())?;
                return ok(mat(&r)?.into());
            }
            match (set.as_deref(), &a[0]) {
                (Some("f"), Value::Num(t)) => ok(Arr::new(t.dims.clone(), t.re.iter().map(|x| if x.is_finite() { rat(Rat::from_f64(*x)) } else { from_double(*x) }).collect()).into()),
                (Some("d"), Value::Num(t)) => ok(Arr::new(t.dims.clone(), t.re.iter().map(|x| if x.is_finite() { cx(Cx::flt(Flt::from_f64(*x, digits()), Flt::int(0, 32))) } else { from_double(*x) }).collect()).into()),
                (Some(w), _) if !matches!(w, "r" | "e") => {
                    let m = mat(&a[0])?;
                    let mut k = Assume::default();
                    if !assumption(w, &mut k) {
                        return err(format!("Unknown option '{w}'."));
                    }
                    m.data.iter().filter_map(|e| e.as_var()).for_each(|v| assume(v, (k != Assume::default()).then_some(k)));
                    ok(m.into())
                }
                _ => ok(to_sym(&a[0])?),
            }
        }
        "str2sym" => {
            need(1)?;
            let v = a[0].str_list()?.iter().map(|s| parse_text(s)).collect::<R<Vec<_>>>()?;
            let d = if v.len() == 1 { vec![1, 1] } else { a[0].dims() };
            ok(Arr::new(d, v).into())
        }
        "symfun" => {
            need(2)?;
            let v: Vec<Value> = mat(&a[1])?.data.into_iter().map(scalar).collect();
            ok(define(&v, &a[0])?)
        }
        "formula" => ok(body(&first(&a)?).into()),
        "argnames" => ok(row(params(&first(&a)?).unwrap_or_default().into_iter().map(|v| mk(Sx::Var(v))).collect())),
        "double" | "single" | "int8" | "int16" | "int32" | "int64" | "uint8" | "uint16" | "uint32" | "uint64" => {
            let t = to_double(&first(&a)?)?;
            ok(t.fit_class(Class::from_name(name).unwrap()).into())
        }
        "char" => {
            let m = first(&a)?;
            let t: Vec<String> = m.data.iter().map(text).collect();
            if t.len() == 1 {
                return ok(Value::from(t[0].as_str()));
            }
            let (r, c) = (m.dims[0], m.dims[1..].iter().product::<usize>());
            let rows: Vec<String> = (0..r).map(|i| (0..c).map(|j| t[i + j * r].clone()).collect::<Vec<_>>().join(", ")).collect();
            ok(Value::from(format!("[{}]", rows.join("; ")).as_str()))
        }
        "string" => { let m = first(&a)?; ok(Arr::new(m.dims.clone(), m.data.iter().map(text).collect::<Vec<String>>()).into()) }
        "num2str" | "int2str" | "sprintf" | "fprintf" | "disp" | "strcat" | "mat2str" | "error" | "warning" if name != "disp" => {
            let v = a.iter().map(|v| if let Value::Sym(m) = v {
                Ok(match to_double(m) { Ok(t) if name != "num2str" || m.data.iter().all(|e| e.rat().is_none()) || m.data.len() > 1 => t.into(), _ => Value::from(text(one_of(m)?).as_str()) })
            } else { Ok(v.clone()) }).collect::<R<Vec<_>>>()?;
            plain(it, name, v, nargout).map(Some)
        }
        "vpa" => {
            need(1)?;
            extra(2)?;
            let d = match a.get(1) { Some(v) => precision_arg(v)?, None => digits() };
            let m = mat(&a[0])?;
            ok(each(&m, |e| eval::vpa(e, d)))
        }
        "digits" => {
            let old = digits();
            if let Some(v) = a.first() {
                DIGITS.set(precision_arg(v)?);
                if nargout == 0 {
                    return Ok(Some(vec![]));
                }
            } else if nargout == 0 {
                it.out(&format!("\nDigits = {old}\n\n"));
                return Ok(Some(vec![]));
            }
            ok((old as f64).into())
        }
        "matlabFunction" => ok(matlab_function(it, a)?),
        "fplot" | "ezplot" | "fplot3" | "fsurf" | "fmesh" | "fcontour" | "fimplicit" | "ezsurf" | "ezmesh" | "ezcontour" => {
            let mut v = vec![];
            for x in a {
                if matches!(&x, Value::Sym(m) if m.data.is_empty()) {
                    return err("Nothing to plot.");
                }
                v.push(match &x {
                    Value::Sym(m) if body(m).data.iter().any(has_var) || is_fun(m) => {
                        if m.data.len() > 1 {
                            return err("Plot one symbolic expression at a time.");
                        }
                        let e = if let Sx::Rel(_, p, q) = &*body(m).data[0] { p - q } else { m.data[0].clone() };
                        matlab_function(it, vec![scalar(e)])?
                    }
                    Value::Sym(m) if v.is_empty() => { let c = to_double(&body(m))?.re[0]; handle(it, &format!("@(x)x*0+({c:?})"))? }
                    Value::Sym(m) => to_double(m)?.into(),
                    _ => x,
                });
            }
            plain(it, name, v, nargout).map(Some)
        }
        "plot" | "plot3" | "bar" | "stem" | "area" | "scatter" | "surf" | "mesh" | "contour" | "semilogx" | "semilogy" | "loglog" | "linspace" | "zeros" | "ones" | "eye" | "interp1" | "polyfit" | "histogram" | "nnz" | "isfinite" | "isinf" | "isnan" | "quiver" | "stairs" | "axis" | "xlim" | "ylim" if name != "isnan" && name != "isinf" && name != "isfinite" => {
            let v = a.iter().map(|v| if let Value::Sym(m) = v { Ok(to_double(m)?.into()) } else { Ok(v.clone()) }).collect::<R<Vec<_>>>()?;
            plain(it, name, v, nargout).map(Some)
        }
        "isnan" | "isinf" | "isfinite" => {
            let m = first(&a)?;
            let v = m.data.iter().map(|e| match name { "isnan" => e.is_nan(), "isinf" => e.as_inf().is_some(), _ => !e.is_nan() && e.as_inf().is_none() }).collect();
            ok(Value::logical(m.dims, v))
        }
        "isreal" => boolean(first(&a)?.data.iter().all(is_real)),
        "latex" => {
            let m = first(&a)?;
            let t: Vec<String> = m.data.iter().map(print::latex).collect();
            if t.len() == 1 {
                return ok(Value::from(t[0].as_str()));
            }
            let (r, c) = (m.dims[0], m.dims[1..].iter().product::<usize>());
            let rows: Vec<String> = (0..r).map(|i| (0..c).map(|j| t[i + j * r].clone()).collect::<Vec<_>>().join(" & ")).collect();
            ok(Value::from(format!("\\left(\\begin{{array}}{{{}}} {} \\end{{array}}\\right)", "c".repeat(c), rows.join("\\\\ ")).as_str()))
        }
        "pretty" => {
            let m = first(&a)?;
            let l = print::pretty(&m.data, m.dims[0]);
            it.out(&(l.iter().map(|l| format!("{l}\n")).collect::<String>() + "\n"));
            Ok(Some(vec![]))
        }
        "ccode" | "fortran" => {
            let m = first(&a)?;
            let t = if m.data.len() == 1 { format!("  t0 = {};", print::code(&m.data[0], Style::C)) } else { let r = m.dims[0]; m.data.iter().enumerate().map(|(k, e)| format!("  A0[{}][{}] = {};", k % r, k / r, print::code(e, Style::C))).collect::<Vec<_>>().join("\n") };
            ok(Value::from(t.as_str()))
        }

        // ---- calculus ----
        "diff" => {
            let m = first(&a)?;
            let mut x: Vec<S> = vec![];
            for v in &a[1..] {
                let e = expr(v)?;
                match e.int() {
                    Some(k) if (0..=200).contains(&k) => {
                        let last = x.last().cloned().unwrap_or_else(|| default_var(&m.data, fp));
                        if x.is_empty() { x = vec![last; k as usize] } else { (1..k).for_each(|_| x.push(last.clone())) }
                        if k == 0 { x.pop(); }
                    }
                    Some(_) => return err("The order of a derivative must be a nonnegative integer."),
                    None => x.push(variable(v)?),
                }
            }
            if a.len() == 1 {
                x.push(default_var(&m.data, fp));
            }
            ok(each(&m, |e| { let d = x.iter().fold(e.clone(), |e, x| if late() { nan() } else { calc::diff(&e, x) }); if x.len() > 1 { simplify::light(&d) } else { d } }))
        }
        "int" => {
            for o in ["IgnoreAnalyticConstraints", "IgnoreSpecialCases", "PrincipalValue", "Hold"] {
                take_opt(&mut a, o);
            }
            let m = first(&a)?;
            let (x, lim) = match &a[1..] {
                [] => (None, None),
                [x] if x.numel() == 2 => { let l = mat(x)?; (None, Some((l.data[0].clone(), l.data[1].clone()))) }
                [x] => (Some(variable(x)?), None),
                [x, l] if l.numel() == 2 => { let l = mat(l)?; (Some(variable(x)?), Some((l.data[0].clone(), l.data[1].clone()))) }
                [p, q] => (None, Some((expr(p)?, expr(q)?))),
                [x, p, q] => (Some(variable(x)?), Some((expr(p)?, expr(q)?))),
                _ => return err_id("MATLAB:maxrhs", "Too many input arguments."),
            };
            let x = x.unwrap_or_else(|| default_var(&m.data, fp));
            if m.data.iter().any(|e| matches!(**e, Sx::Rel(..))) {
                return err("Integrate both sides of an equation separately.");
            }
            ok(each(&m, |e| algebra(e, |e| match &lim {
                None => int::integrate(e, &x).unwrap_or_else(|| raw("int", vec![e.clone(), x.clone()])),
                Some((p, q)) => int::definite(e, &x, p, q).unwrap_or_else(|| raw("int", vec![e.clone(), x.clone(), p.clone(), q.clone()])),
            })))
        }
        "limit" => {
            need(1)?;
            let side = match a.last().and_then(|v| v.str_opt()).as_deref() {
                Some("left") => limit::Side::Left,
                Some("right") => limit::Side::Right,
                _ => limit::Side::Both,
            };
            if side != limit::Side::Both {
                a.pop();
            }
            let m = first(&a)?;
            let (x, p) = match &a[1..] {
                [] => (default_var(&m.data, fp), n(0)),
                [p] => (default_var(&m.data, fp), expr(p)?),
                [x, p] => (variable(x)?, expr(p)?),
                _ => return err_id("MATLAB:maxrhs", "Too many input arguments."),
            };
            ok(each(&m, |e| algebra(e, |e| limit::limit(e, &x, &p, side).unwrap_or_else(|| raw("limit", vec![e.clone(), x.clone(), p.clone()])))))
        }
        "taylor" => {
            let ord = match take_opt(&mut a, "Order") { Some(v) => expr(&v)?.int().filter(|k| (1..=200).contains(k)).ok_or_else(|| MError::new("", "'Order' must be a positive integer."))?, None => 6 };
            let at = take_opt(&mut a, "ExpansionPoint");
            take_opt(&mut a, "OrderMode");
            let m = first(&a)?;
            let x = match a.get(1) { Some(v) => vector(Some(v), &[], None)?, None => vec![default_var(&m.data, fp)] };
            let p = match at.as_ref().or(a.get(2)) { Some(v) => mat(v)?.data, None => vec![n(0); x.len()] };
            if p.len() != x.len() {
                return err("The expansion point must have one coordinate for each variable.");
            }
            let fail = || MError::new("symbolic:taylor:NoTaylorExpansion", "Cannot compute a Taylor expansion of the input. Try 'series' with the additional 'Direction' option.");
            let mut o = vec![];
            for e in &m.data {
                if let ([x], [p]) = (&x[..], &p[..]) {
                    let c = limit::taylor(e, x, p, ord as usize).ok_or_else(fail)?;
                    let u = x - p;
                    o.push(add(c.iter().enumerate().map(|(k, c)| c * u.powi(k as i64)).collect()));
                } else {
                    // Along a line through the point
                    let t = hidden("t");
                    let l: Vec<(S, S)> = x.iter().zip(&p).map(|(x, p)| (x.clone(), p + &t * (x - p))).collect();
                    let c = limit::taylor(&subs(e, &l), &t, &n(0), ord as usize).ok_or_else(fail)?;
                    o.push(add(c.iter().map(simplify::light).collect()));
                }
            }
            ok(Arr::new(m.dims, o).into())
        }
        "gradient" | "hessian" | "laplacian" => {
            let e = first(&a)?;
            let e = one_of(&e)?.clone();
            let x = vector(a.get(1), std::slice::from_ref(&e), fp)?;
            let g: Vec<S> = x.iter().map(|x| calc::diff(&e, x)).collect();
            match name {
                "gradient" => ok(col(g)),
                "laplacian" => ok(scalar(add(g.iter().zip(&x).map(|(g, x)| calc::diff(g, x)).collect()))),
                _ => ok(Arr::new(vec![x.len(), x.len()], x.iter().flat_map(|x| g.iter().map(|g| calc::diff(g, x)).collect::<Vec<_>>()).collect()).into()),
            }
        }
        "jacobian" => {
            let m = first(&a)?;
            let x = vector(a.get(1), &m.data, fp)?;
            ok(Arr::new(vec![m.data.len(), x.len()], x.iter().flat_map(|x| m.data.iter().map(|e| calc::diff(e, x)).collect::<Vec<_>>()).collect()).into())
        }
        "divergence" | "curl" => {
            let m = first(&a)?;
            let x = vector(a.get(1), &m.data, fp)?;
            if x.len() != m.data.len() || name == "curl" && x.len() != 3 {
                return err("The vector field and the list of variables must have the same length.");
            }
            let v = &m.data;
            if name == "divergence" {
                return ok(scalar(add(v.iter().zip(&x).map(|(e, x)| calc::diff(e, x)).collect())));
            }
            let d = |i: usize, j: usize| calc::diff(&v[i], &x[j]);
            ok(col(vec![d(2, 1) - d(1, 2), d(0, 2) - d(2, 0), d(1, 0) - d(0, 1)]))
        }
        "laplace" | "ilaplace" | "fourier" | "ifourier" | "ztrans" | "iztrans" => {
            let m = first(&a)?;
            let (from, to) = match name { "laplace" => ("t", "s"), "ilaplace" => ("s", "t"), "fourier" => ("x", "w"), "ifourier" => ("w", "x"), "ztrans" => ("n", "z"), _ => ("z", "n") };
            let all = symvar(&m.data);
            let from = if let [_, v, _] = &a[..] { variable(v)? } else if all.contains(&var(from)) || all.is_empty() { var(from) } else { default_var(&m.data, fp) };
            let to = match a.last().filter(|_| a.len() > 1) { Some(v) => expr(v)?, None if from == var(to) => var(match name { "laplace" => "z", "ilaplace" => "x", "fourier" => "v", "ifourier" => "t", "ztrans" => "w", _ => "k" }), None => var(to) };
            extra(3)?;
            ok(each(&m, |e| algebra(e, |e| match name {
                "laplace" => trans::laplace(e, &from, &to),
                "ilaplace" => trans::ilaplace(e, &from, &to),
                "fourier" => trans::fourier(e, &from, &to),
                "ifourier" => trans::ifourier(e, &from, &to),
                "ztrans" => trans::ztrans(e, &from, &to),
                _ => trans::iztrans(e, &from, &to),
            })))
        }
        "symsum" | "symprod" => {
            let m = first(&a)?;
            let (k, lim) = match &a[1..] {
                [] => (default_var(&m.data, fp), None),
                [v] if v.numel() == 2 => { let l = mat(v)?; (default_var(&m.data, fp), Some((l.data[0].clone(), l.data[1].clone()))) }
                [k] => (variable(k)?, None),
                [k, v] if v.numel() == 2 => { let l = mat(v)?; (variable(k)?, Some((l.data[0].clone(), l.data[1].clone()))) }
                [p, q] => (default_var(&m.data, fp), Some((expr(p)?, expr(q)?))),
                [k, p, q] => (variable(k)?, Some((expr(p)?, expr(q)?))),
                _ => return err_id("MATLAB:maxrhs", "Too many input arguments."),
            };
            ok(each(&m, |e| match (&lim, name) {
                (Some((p, q)), "symsum") => trans::sum(e, &k, p, q),
                (Some((p, q)), _) => trans::product(e, &k, p, q),
                (None, "symsum") => trans::antidifference(&expand(e), &k).unwrap_or_else(|| raw("symsum", vec![e.clone(), k.clone()])),
                _ => trans::product(e, &k, &n(1), &(&k - n(1))),
            }))
        }

        // ---- equations ----
        "solve" => { need(1)?; solve_call(it, a, nargout).map(Some) }
        "vpasolve" => {
            need(1)?;
            take_opt(&mut a, "Random");
            let start = if a.len() > 1 && a.last().is_some_and(|v| matches!(v, Value::Num(_)) || matches!(v, Value::Sym(m) if !m.data.iter().any(has_var))) { a.pop() } else { None };
            let (eq, x) = equations(&a)?;
            let eq = eq.iter().map(|e| eq_zero(e).map(|e| exact(&e).0)).collect::<R<Vec<_>>>()?;
            let x = if x.is_empty() { symvar(&eq) } else { x };
            if x.is_empty() || symvar(&eq).iter().any(|v| !x.contains(v)) {
                return err_id("symbolic:vpasolve:Parameters", "Symbolic parameters are not supported in nonpolynomial equations.");
            }
            let mut s = numeric(it, &eq, &x, start.as_ref(), digits()).unwrap_or_default();
            if let Some(a) = x[0].as_var().filter(|_| x.len() == 1).map(|v| assumed(v)) {
                s.retain(|r| (!a.real || r[0].cx().is_none_or(|c| c.is_real())) && (a.sign == 0 || sign_of(&r[0]) == Some(a.sign as i32)));
            }
            outputs(&x, (0..x.len()).map(|j| col(s.iter().map(|s| s[j].clone()).collect())).collect(), nargout).map(Some)
        }
        "dsolve" => dsolve_call(a, nargout).map(Some),
        "roots" => {
            let m = first(&a)?;
            let x = hidden("x");
            let mut c = m.data.clone();
            c.reverse();
            match solve::polynomial(&poly::from_coeffs(&c, &x), &x) {
                Some(v) => ok(col(v)),
                None => ok(col(vec![])),
            }
        }
        "isAlways" => {
            let m = first(&a)?;
            let v = m.data.iter().map(|e| {
                let s = decide(e).or_else(|| match &**e {
                    Sx::Rel(Rl::Eq, p, q) => Some(calc::zeroish(&(p - q)) || calc::zeroish(&simplify::simplify(&(p - q)))),
                    _ => decide(&simplify::simplify(e)),
                });
                s.unwrap_or(false)
            }).collect();
            ok(Value::logical(m.dims, v))
        }
        "isequal" | "isequaln" if a.len() > 1 => {
            boolean(a[1..].iter().all(|v| same(&a[0], v)))
        }
        "assume" | "assumeAlso" => {
            need(1)?;
            let clear = name == "assume";
            if let Some(w) = a.get(1).and_then(|v| v.str_opt()) {
                for e in &mat(&a[0])?.data {
                    let Some(v) = e.as_var() else { return err("Assumptions can be set only for variables.") };
                    let mut s = if clear { Assume::default() } else { assumed(v) };
                    if !assumption(&w, &mut s) {
                        return err(format!("Unknown set '{w}'."));
                    }
                    if clear {
                        assume(v, None);
                    }
                    assume(v, (s != Assume::default()).then_some(s));
                }
            } else {
                mat(&a[0])?.data.iter().try_for_each(|e| assume_cond(e, clear))?;
            }
            Ok(Some(vec![]))
        }
        "assumptions" => {
            let v = match a.first() { Some(v) => mat(v)?.data.iter().flat_map(|e| assumptions(Some(e))).collect(), None => assumptions(None) };
            ok(row(v))
        }
        "in" => { need(2)?; ok(scalar(raw("in", vec![expr(&a[0])?, var(&a[1].str()?)]))) }

        // ---- rewriting ----
        "simplify" => {
            for o in ["Steps", "Seconds", "IgnoreAnalyticConstraints", "Criterion", "All"] {
                take_opt(&mut a, o);
            }
            ok(each(&first(&a)?, |e| algebra(e, simplify::simplify)))
        }
        "expand" => {
            let arith = take_opt(&mut a, "ArithmeticOnly");
            let m = first(&a)?;
            if arith.is_some_and(|v| v.is_true().unwrap_or(false)) { ok(each(&m, expand)) } else { ok(each(&m, simplify::expand_fun)) }
        }
        "simplifyFraction" | "normal" => {
            let ex = take_opt(&mut a, "Expand").is_some();
            ok(each(&first(&a)?, |e| algebra(e, |e| { let (p, q) = poly::numden(e); let r = p / q; if ex { r } else { let g = simplify::factored(e, false); if g.size() < r.size() { g } else { r } } })))
        }
        "combine" => ok(each(&first(&a)?, |e| match a.get(1).and_then(|v| v.str_opt()).as_deref() { Some("sincos") => simplify::trig_sum(e), _ => simplify::combine(e) })),
        "rewrite" => { need(2)?; let to = a[1].str()?; ok(each(&first(&a)?, |e| simplify::rewrite(e, &to))) }
        "factor" => {
            let m = first(&a)?;
            let e = one_of(&m)?;
            let (x, p) = exact(e);
            let v = factor_list(&x);
            ok(row(match p { Some(p) => v.iter().map(|e| eval::vpa(e, p)).collect(), None => v }))
        }
        "collect" => {
            let m = first(&a)?;
            let x = match a.get(1) { Some(v) => mat(v)?.data, None => vec![default_var(&m.data, fp)] };
            ok(each(&m, |e| x.iter().rev().fold(e.clone(), |e, x| simplify::collect(&e, x))))
        }
        "horner" => {
            let m = first(&a)?;
            let x = match a.get(1) { Some(v) => variable(v)?, None => default_var(&m.data, fp) };
            ok(each(&m, |e| match poly::coeffs_in(e, &x) { Some(c) => c.iter().rev().fold(n(0), |s, c| mul(vec![x.clone(), s]) + c), None => e.clone() }))
        }
        "subs" => { need(1)?; let v = timed(|| subs_call(it, &a))?; ok(v) }
        "numden" => {
            let m = first(&a)?;
            let (p, q): (Vec<S>, Vec<S>) = m.data.iter().map(poly::numden).unzip();
            Ok(Some(vec![Arr::new(m.dims.clone(), p).into(), Arr::new(m.dims, q).into()]))
        }
        "partfrac" => {
            take_opt(&mut a, "FactorMode");
            let m = first(&a)?;
            let x = match a.get(1) { Some(v) => variable(v)?, None => default_var(&m.data, fp) };
            ok(each(&m, |e| match int::partial(e, &x, false) { Some((w, v)) => w + add(v.into_iter().map(|(p, q, k)| simplify::light(&p) / q.powi(k as i64)).collect()), None => e.clone() }))
        }
        "coeffs" => {
            let all = take_flag(&mut a, "All");
            let m = first(&a)?;
            let e = one_of(&m)?.clone();
            let x = vector(a.get(1), std::slice::from_ref(&e), fp)?;
            let mut t = monomials(&e, &x)?;
            if t.is_empty() {
                t.push((vec![0; x.len()], n(0)));
            }
            if all && x.len() == 1 {
                let d = t.last().unwrap().0[0];
                if d > 100_000 {
                    return err("The degree of the polynomial is too large.");
                }
                t = (0..=d).map(|k| t.iter().find(|x| x.0[0] == k).cloned().unwrap_or((vec![k], n(0)))).collect();
            }
            if nargout > 1 || all {
                t.reverse();
            }
            let mono = t.iter().map(|(k, _)| mul(k.iter().zip(&x).map(|(k, x)| x.powi(*k)).collect())).collect();
            Ok(Some(vec![row(t.into_iter().map(|x| x.1).collect()), row(mono)]))
        }
        "sym2poly" => {
            let m = first(&a)?;
            let e = one_of(&m)?;
            let v = symvar(std::slice::from_ref(e));
            let c = if v.len() > 1 { None } else { poly::coeffs_in(e, &v.first().cloned().unwrap_or_else(|| var("x"))) };
            let Some(mut c) = c else { return err_id("symbolic:sym2poly:errmsg1", "The input must be a polynomial in one variable with numeric coefficients.") };
            c.reverse();
            ok(to_double(&Arr::row(c))?.into())
        }
        "poly2sym" => {
            let mut c = first(&a)?.data;
            let x = match a.get(1) { Some(v) => expr(v)?, None => var("x") };
            c.reverse();
            ok(scalar(poly::from_coeffs(&c, &x)))
        }
        "polynomialDegree" => {
            let m = first(&a)?;
            let x = vector(a.get(1), &m.data, fp)?;
            let v = m.data.iter().map(|e| Ok(monomials(e, &x)?.iter().map(|t| t.0.iter().sum::<i64>()).max().unwrap_or(0) as f64)).collect::<R<Vec<_>>>()?;
            ok(Tensor::new(m.dims, v).into())
        }
        "symvar" => {
            let m = first(&a)?;
            let v = symvar(&m.data);
            match a.get(1) {
                Some(k) => {
                    let k = k.scalar()?.max(0.0) as usize;
                    let mut v = v;
                    v.sort_by_key(distance);
                    v.truncate(k);
                    ok(row(v))
                }
                None => ok(row(v)),
            }
        }
        "root" => {
            need(2)?;
            let (e, x) = (expr(&a[0])?, variable(&a[1])?);
            let k = poly::coeffs_in(&e, &x).filter(|c| (2..=100).contains(&c.len())).ok_or_else(|| MError::new("", "The first argument of root must be a polynomial."))?.len() as i64 - 1;
            match a.get(2) {
                Some(v) => {
                    let i = expr(v)?.int().filter(|i| (1..=k).contains(i)).ok_or_else(|| MError::new("", "The number of the root must be an integer from 1 to the degree."))?;
                    ok(scalar(raw("root", vec![e, x, n(i)])))
                }
                None => ok(col((1..=k).map(|i| raw("root", vec![e.clone(), x.clone(), n(i)])).collect())),
            }
        }
        "children" => {
            let m = first(&a)?;
            let k = |e: &S| -> Value {
                let v = match &**e {
                    Sx::Add(v) => print::sum_order(v),
                    Sx::Mul(_) => frac_order(e),
                    _ => { let k = e.kids(); if k.is_empty() { vec![e.clone()] } else { k } }
                };
                Value::cell_row(v.into_iter().map(scalar).collect())
            };
            if m.data.len() == 1 { ok(k(&m.data[0])) } else { ok(Arr::new(m.dims.clone(), m.data.iter().map(k).collect::<Vec<Value>>()).into()) }
        }
        "lhs" | "rhs" => {
            let m = first(&a)?;
            let v = m.data.iter().map(|e| if let Sx::Rel(_, p, q) = &**e { Ok(if name == "lhs" { p.clone() } else { q.clone() }) } else { err("The input must be a symbolic equation, inequality or relation.") }).collect::<R<Vec<_>>>()?;
            ok(Arr::new(m.dims, v).into())
        }
        "has" => {
            need(2)?;
            let k = mat(&a[1])?;
            let m = first(&a)?;
            ok(Value::logical(m.dims.clone(), m.data.iter().map(|e| k.data.iter().any(|x| e.has(x))).collect()))
        }
        "piecewise" => {
            need(2)?;
            let v = a.iter().map(expr).collect::<R<Vec<_>>>()?;
            if v.chunks(2).any(|c| c.len() == 2 && !matches!(&*c[0], Sx::Rel(..) | Sx::Fun(..) | Sx::Num(_))) {
                return err("The arguments of piecewise must be conditions followed by values.");
            }
            ok(scalar(fun("piecewise", v)))
        }
        "compose" => {
            need(2)?;
            let (p, g) = (first(&a)?, mat(&a[1])?);
            let x = default_var(&body(&p).data, params(&p).as_deref());
            let y = one_of(&body(&g))?.clone();
            ok(each(&body(&p), |e| subs(e, &[(x.clone(), y.clone())])))
        }
        "finverse" => {
            let m = first(&a)?;
            let e = one_of(&body(&m))?.clone();
            let x = match a.get(1) { Some(v) => variable(v)?, None => default_var(std::slice::from_ref(&e), params(&m).as_deref()) };
            let y = hidden("y");
            match solve::roots_of(&(e - &y), &x).as_deref() {
                Some([r, ..]) => ok(scalar(subs(r, &[(y, x)]))),
                _ => err("Unable to find the inverse function."),
            }
        }
        "resultant" => {
            need(2)?;
            let (p, g) = (expr(&a[0])?, expr(&a[1])?);
            let x = match a.get(2) { Some(v) => variable(v)?, None => default_var(&[p.clone(), g.clone()], None) };
            let r = poly::Ctx::new(&[&p, &g], &[x.clone()], false).and_then(|c| { let i = c.gens.iter().position(|g| *g == x)?; Some(c.back(&poly::resultant(&c.conv(&p)?.0, &c.conv(&g)?.0, i)?)) });
            match r { Some(r) => ok(scalar(r)), None => err("The arguments must be polynomials.") }
        }
        "gcd" | "lcm" => {
            let m = if a.len() == 1 { first(&a)? } else { Arr::row(a.iter().map(expr).collect::<R<_>>()?) };
            let two = |p: &S, r: &S| -> R<S> {
                if let (Some(a), Some(b)) = (p.rat(), r.rat()) {
                    let g = Rat::new(a.n.gcd(&b.n), &a.d * &b.d.divrem(&a.d.gcd(&b.d)).0);
                    return Ok(if name == "gcd" { rat(g) } else if g.is_zero() { n(0) } else { rat((&(a * b) / &g).abs()) });
                }
                let c = poly::Ctx::new(&[p, r], &[], false).ok_or_else(|| MError::new("", "The arguments must be polynomials."))?;
                let (Some(a), Some(b)) = (c.conv(p), c.conv(r)) else { return err("The arguments must be polynomials.") };
                let g = c.back(&poly::gcd(&a.0, &b.0));
                Ok(if name == "gcd" { g } else { simplify::factored(&(p * r / g), false) })
            };
            let Some(s) = m.data.first() else { return err("Not enough input arguments.") };
            ok(scalar(m.data[1..].iter().try_fold(s.clone(), |s, x| two(&s, x))?))
        }

        // ---- arrays and linear algebra ----
        "besselj" | "bessely" | "besseli" | "besselk" | "airy" => {
            need(if name == "airy" { 1 } else { 2 })?;
            extra(2)?;
            let (k, x) = if a.len() == 1 { (Arr::new(vec![1, 1], vec![n(0)]), mat(&a[0])?) } else { (mat(&a[0])?, mat(&a[1])?) };
            if name == "airy" && k.data.iter().any(|k| !k.int().is_some_and(|k| (0..4).contains(&k))) {
                return err_id("MATLAB:airy:kind", "K must be 0, 1, 2 or 3.");
            }
            let (d, v) = crate::ops::broadcast(&k.dims, &x.dims, |i, j| fun(name, vec![k.data[i].clone(), x.data[j].clone()]))?;
            ok(Arr::new(d, v).into())
        }
        "symtrue" | "symfalse" => ok(scalar(raw(name, vec![]))),
        "mod" | "rem" | "atan2" | "nchoosek" | "hypot" | "power" => {
            need(2)?;
            let (p, r) = (mat(&a[0])?, mat(&a[1])?);
            let (d, v) = crate::ops::broadcast(&p.dims, &r.dims, |i, j| {
                let (x, y) = (&p.data[i], &r.data[j]);
                match name { "power" => pow(x, y), "hypot" => sqrt(&(f("abs", x).powi(2) + f("abs", y).powi(2))), _ => fun(name, vec![x.clone(), y.clone()]) }
            })?;
            ok(Arr::new(d, v).into())
        }
        "transpose" | "ctranspose" => {
            let m = first(&a)?;
            let v: Value = m.into();
            let t = crate::ops::transpose(&v, false)?;
            if name == "ctranspose" { ok(each(&mat(&t)?, |e| f("conj", e))) } else { ok(t) }
        }
        "uplus" => ok(a.remove(0)),
        "sum" | "prod" | "mean" | "cumsum" | "cumprod" | "any" | "all" | "max" | "min" => {
            let m = first(&a)?;
            if name == "max" || name == "min" {
                let less = |x: &S, y: &S| -> R<bool> { decide(&rel(Rl::Lt, x, y)).map_or_else(|| unproven(&rel(Rl::Lt, x, y)), Ok) };
                if a.len() == 2 {
                    let r = mat(&a[1])?;
                    let mut bad = None;
                    let (d, v) = crate::ops::broadcast(&m.dims, &r.dims, |i, j| { let (x, y) = (&m.data[i], &r.data[j]); match less(x, y) { Ok(b) => if b == (name == "min") { x.clone() } else { y.clone() }, Err(e) => { bad = Some(e); nan() } } })?;
                    return bad.map_or_else(|| ok(Arr::new(d, v).into()), Err);
                }
                if m.data.is_empty() {
                    return ok(m.into());
                }
            }
            if a.get(1).and_then(|v| v.str_opt()).is_some_and(|s| s == "all") {
                let v = m.data;
                a = vec![col(v)];
                return run(it, name, a, nargout, fp);
            }
            let d = dim_arg(&a, if matches!(name, "max" | "min") { 2 } else { 1 })?.unwrap_or_else(|| first_dim(&m.dims));
            let fs = fibers(&m.dims, d);
            let get = |(s, st, k): &(usize, usize, usize)| (0..*k).map(|i| m.data[s + i * st].clone()).collect::<Vec<S>>();
            if name.starts_with("cum") {
                let mut o = m.data.clone();
                for (s, st, k) in &fs {
                    for i in 1..*k {
                        let (p, x) = (o[s + (i - 1) * st].clone(), &o[s + i * st]);
                        o[s + i * st] = if name == "cumsum" { p + x } else { p * x };
                    }
                }
                return ok(Arr::new(m.dims, o).into());
            }
            let mut nd = m.dims.clone();
            if d < nd.len() {
                nd[d] = 1;
            }
            if name == "any" || name == "all" {
                let v = fs.iter().map(|x| { let b = get(x).iter().map(literal).collect::<R<Vec<_>>>()?; Ok(if name == "any" { b.contains(&true) } else { !b.contains(&false) }) }).collect::<R<Vec<_>>>()?;
                return ok(Value::logical(nd, v));
            }
            let mut at = vec![];
            let mut v = vec![];
            for x in &fs {
                let w = get(x);
                v.push(match name {
                    "sum" => add(w),
                    "prod" => mul(w),
                    "mean" => { let k = w.len() as i64; if k == 0 { nan() } else { add(w) / n(k) } }
                    _ => {
                        let mut b = 0;
                        for i in 1..w.len() {
                            let r = if name == "min" { rel(Rl::Lt, &w[i], &w[b]) } else { rel(Rl::Lt, &w[b], &w[i]) };
                            if decide(&r).map_or_else(|| unproven(&r), Ok)? { b = i; }
                        }
                        at.push(b as f64 + 1.0);
                        w[b].clone()
                    }
                });
            }
            let mut o = vec![Arr::new(nd.clone(), v).into()];
            if !at.is_empty() {
                o.push(Tensor::new(nd, at).into());
            }
            Ok(Some(o))
        }
        "dot" | "cross" => {
            need(2)?;
            let (p, r) = (mat(&a[0])?, mat(&a[1])?);
            if p.data.len() != r.data.len() || name == "cross" && p.data.len() != 3 {
                return err("The vectors must have the same length (3 for the cross product).");
            }
            let (x, y) = (&p.data, &r.data);
            if name == "dot" {
                return ok(scalar(add(x.iter().zip(y).map(|(x, y)| f("conj", x) * y).collect())));
            }
            let c = |i: usize, j: usize| &x[i] * &y[j] - &x[j] * &y[i];
            ok(Arr::new(p.dims.clone(), vec![c(1, 2), c(2, 0), c(0, 1)]).into())
        }
        "kron" => {
            need(2)?;
            let (p, r) = (mat(&a[0])?, mat(&a[1])?);
            let (r1, c1, r2, c2) = (p.dims[0], p.dims[1], r.dims[0], r.dims[1]);
            ok(Arr::new(vec![r1 * r2, c1 * c2], (0..c1 * c2).flat_map(|j| (0..r1 * r2).map(move |i| (i, j))).map(|(i, j)| &p.data[i / r2 + j / c2 * r1] * &r.data[i % r2 + j % c2 * r2]).collect()).into())
        }
        "norm" => {
            let m = first(&a)?;
            let sq = |v: &[S]| add(v.iter().map(|x| f("abs", x).powi(2)).collect());
            let vector = is_vector(&m.dims);
            let kind = a.get(1).map(|v| v.str_opt().unwrap_or_else(|| expr(v).map_or(String::new(), |e| text(&e)))).unwrap_or("2".into());
            let list = match &*kind { "1" if vector => return ok(scalar(add(m.data.iter().map(|x| f("abs", x)).collect()))), "2" if vector => return ok(scalar(sqrt(&sq(&m.data)))), "fro" => return ok(scalar(sqrt(&sq(&m.data)))), _ => m };
            plain(it, "norm", { let mut v = a.clone(); v[0] = to_double(&list)?.into(); v }, nargout).map(Some)
        }
        "det" => ok(scalar(matrix::det(&first(&a)?)?)),
        "inv" | "pinv" => {
            let r = matrix::inv(&first(&a)?)?;
            if r.data.first().is_some_and(|e| e.as_inf().is_some()) {
                it.warn("symbolic:mldivide:InconsistentSystem", "Matrix is singular.");
            }
            ok(r.into())
        }
        "trace" => { let m = first(&a)?; let k = matrix::square(&m)?; ok(scalar(add((0..k).map(|i| m.data[i * (k + 1)].clone()).collect()))) }
        "rank" => ok((matrix::rank(&first(&a)?) as f64).into()),
        "rref" => ok(matrix::rref(&two_d(first(&a)?)?).0.into()),
        "null" => { let m = matrix::null(&two_d(first(&a)?)?); ok(m.into()) }
        "adjoint" => { let m = first(&a)?; let d = matrix::det(&m)?; let i = matrix::inv(&m)?; ok(each(&i, |e| simplify::light(&(e * &d)))) }
        "expm" => {
            let m = first(&a)?;
            let t = hidden("t");
            match ode::matrix_exp(&m, &t) {
                Some(r) => ok(each(&r, |e| simplify::light(&subs(e, &[(t.clone(), n(1))])))),
                None => err("Unable to compute the matrix exponential."),
            }
        }
        "charpoly" | "poly" => {
            let m = first(&a)?;
            let c = matrix::charpoly(&m)?;
            match a.get(1) { Some(v) => { let x = expr(v)?; let mut c = c; c.reverse(); ok(scalar(poly::from_coeffs(&c, &x))) } None => ok(row(c)) }
        }
        "eig" => {
            let m = first(&a)?;
            if m.data.iter().any(|e| e.any(&mut |k| matches!(&**k, Sx::Num(c) if !c.exact()))) {
                return plain(it, name, vec![to_double(&m)?.into()], nargout).map(|v| Some(v.iter().map(|v| to_sym(v).unwrap_or_else(|_| v.clone())).collect()));
            }
            if nargout < 2 {
                return ok(col(matrix::eigenvalues(&m)?));
            }
            let (v, d) = matrix::eigenvectors(&m)?;
            let k = d.len();
            ok(v.into()).map(|r| r.map(|mut r| { r.push(Arr::new(vec![k, k], (0..k * k).map(|i| if i % (k + 1) == 0 { d[i / (k + 1)].clone() } else { n(0) }).collect()).into()); r }))
        }
        "polyval" => {
            need(2)?;
            let c = first(&a)?.data;
            ok(each(&mat(&a[1])?, |x| c.iter().fold(n(0), |s, c| s * x + c)))
        }
        "sort" | "unique" if a.len() == 1 => {
            let m = first(&a)?;
            let mut v: Vec<(usize, S)> = m.data.iter().cloned().enumerate().collect();
            if v.iter().all(|x| !has_var(&x.1)) {
                let k = v.iter().map(|x| double(&x.1)).collect::<R<Vec<_>>>()?;
                v.sort_by(|a, b| k[a.0].0.total_cmp(&k[b.0].0));
            } else {
                v.sort_by(|a, b| a.1.cmp(&b.1));
            }
            if name == "unique" {
                v.dedup_by(|a, b| a.1 == b.1);
            } else if !is_vector(&m.dims) {
                return err("Only vectors of symbolic expressions can be sorted.");
            }
            let d = if m.dims[0] == 1 && !m.data.is_empty() { vec![1, v.len()] } else { vec![v.len(), 1] };
            let (i, e): (Vec<usize>, Vec<S>) = v.into_iter().unzip();
            Ok(Some(vec![Arr::new(d.clone(), e).into(), Tensor::new(d, i.iter().map(|i| *i as f64 + 1.0).collect()).into()]))
        }
        "ismember" => {
            need(2)?;
            let (p, r) = (mat(&a[0])?, mat(&a[1])?);
            ok(Value::logical(p.dims.clone(), p.data.iter().map(|e| r.data.contains(e)).collect()))
        }
        // Functions that only move elements work on positions.
        "diag" | "tril" | "triu" | "repmat" | "fliplr" | "flipud" | "flip" | "circshift" | "permute" | "squeeze" | "rot90" | "nonzeros" | "find" | "reshape" => {
            let m = first(&a)?;
            let mut v = a.clone();
            for x in &mut v[1..] {
                if let Value::Sym(m) = x {
                    *x = to_double(m)?.into();
                }
            }
            if name == "find" || name == "nonzeros" {
                v[0] = Tensor::new(m.dims.clone(), m.data.iter().map(|e| (!e.is_zero()) as u8 as f64).collect()).into();
                let r = plain(it, "find", v, if name == "find" { nargout } else { 1 })?;
                if name == "find" {
                    return Ok(Some(r));
                }
                let t = r[0].tensor()?;
                return ok(col(t.re.iter().map(|i| m.data[*i as usize - 1].clone()).collect()));
            }
            v[0] = Tensor::new(m.dims.clone(), (1..=m.data.len()).map(|i| i as f64).collect()).into();
            let r = plain(it, name, v, 1)?;
            let t = r[0].tensor()?;
            ok(Arr::new(t.dims.clone(), t.re.iter().map(|i| if *i == 0.0 { n(0) } else { m.data[*i as usize - 1].clone() }).collect()).into())
        }
        _ => Ok(None),
    }
}
/// The ordinary version of a function; symbolic numbers left among the arguments become doubles.
fn plain(it: &mut Interp, name: &str, a: Vec<Value>, nargout: usize) -> R<Vec<Value>> {
    let a = a.into_iter().map(|v| if let Value::Sym(m) = &v { Ok(to_double(&body(m))?.into()) } else { Ok(v) }).collect::<R<Vec<_>>>()?;
    it.call_builtin(name, a, nargout)
}
fn two_d(m: Mat) -> R<Mat> {
    if m.dims.len() == 2 { Ok(m) } else { err("The input must be a matrix.") }
}
fn precision_arg(v: &Value) -> R<u32> {
    let d = match v.str_opt() { Some(s) => s.trim().parse().unwrap_or(f64::NAN), None => if let Value::Sym(m) = v { double(one_of(m)?)?.0 } else { v.scalar()? } };
    if d.is_nan() || !(1.0..=5000.0).contains(&d) || d.fract() != 0.0 {
        return err("The number of digits must be an integer between 1 and 5000.");
    }
    Ok(d as u32)
}
