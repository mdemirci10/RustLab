//! The functions of the MATLAB language that generated code knows.
use super::*;

/// Functions of one real number: name, C text with # for the argument, and the
/// range outside of which the result would be complex.
const PLAIN: &[(&str, &str, Option<(f64, f64)>)] = &[
    ("sin", "sin(#)", None),
    ("cos", "cos(#)", None),
    ("tan", "tan(#)", None),
    ("sec", "1.0 / cos(#)", None),
    ("csc", "1.0 / sin(#)", None),
    ("cot", "1.0 / tan(#)", None),
    ("asin", "asin(#)", Some((-1.0, 1.0))),
    ("acos", "acos(#)", Some((-1.0, 1.0))),
    ("atan", "atan(#)", None),
    ("sinh", "sinh(#)", None),
    ("cosh", "cosh(#)", None),
    ("tanh", "tanh(#)", None),
    ("asinh", "asinh(#)", None),
    ("acosh", "acosh(#)", Some((1.0, f64::INFINITY))),
    ("atanh", "atanh(#)", Some((-1.0, 1.0))),
    ("sind", "rt_sind(#)", None),
    ("cosd", "rt_cosd(#)", None),
    ("asind", "asin(#) * 57.29577951308232", None),
    ("acosd", "acos(#) * 57.29577951308232", None),
    ("atand", "atan(#) * 57.29577951308232", None),
    ("exp", "exp(#)", None),
    ("expm1", "expm1(#)", None),
    ("log", "log(#)", Some((0.0, f64::INFINITY))),
    ("log2", "log2(#)", Some((0.0, f64::INFINITY))),
    ("log10", "log10(#)", Some((0.0, f64::INFINITY))),
    ("log1p", "log1p(#)", Some((-1.0, f64::INFINITY))),
    ("sqrt", "sqrt(#)", Some((0.0, f64::INFINITY))),
    ("cbrt", "cbrt(#)", None),
    ("erf", "erf(#)", None),
    ("erfc", "erfc(#)", None),
    ("deg2rad", "(#) * 0.017453292519943295", None),
    ("rad2deg", "(#) * 57.29577951308232", None),
];

impl Tr<'_, '_> {
    fn one(&self, a: &[V], k: usize) -> R<Num> {
        match a.get(k) {
            Some(V::Num(n)) => Ok(n.clone()),
            Some(_) => self.fail("a number is needed as argument."),
            None => self.fail("an argument is missing."),
        }
    }
    /// The dimension to work along: given, or the first that is not 1.
    fn along(&self, n: &Num, v: Option<&V>) -> R<usize> {
        match v {
            None => Ok(n.dims.iter().position(|d| *d != 1).unwrap_or(0)),
            Some(V::Num(v)) => match v.value().filter(|v| *v >= 1.0 && v.fract() == 0.0) {
                Some(v) => Ok(v as usize - 1),
                None => self.fail("the dimension must be a constant whole number."),
            },
            _ => self.fail("options of this function are not supported in generated code."),
        }
    }
    /// Combine the elements along a dimension; `step` and `end` give C statements and text.
    fn reduce(&mut self, n: &Num, d: usize, class: Class, begin: &str, step: impl Fn(&str, &str) -> String, end: impl Fn(usize) -> String) -> Num {
        let n = if n.dims.get(d).is_some_and(|c| *c == n.len()) || n.len() == 0 { n.clone() } else { self.once(n) };
        let mut dims = n.dims.clone();
        dims.resize(dims.len().max(d + 1), 1);
        let count = dims[d];
        let s: usize = dims[..d].iter().product();
        dims[d] = 1;
        let outs: usize = dims.iter().product();
        let ty = Ty::new(full(&dims), class);
        let c = self.unique("v1");
        self.f.decls.push((c.clone(), if outs == 1 { format!("{} {c};", ctype(class)) } else { format!("{} {c}[{outs}];", ctype(class)) }));
        let at = |i: &str| match (outs, s) {
            (1, _) => i.to_string(),
            (_, 1) => format!("{i} + j * {count}"),
            (_, s) if s == outs => format!("j + {i} * {s}"),
            _ => format!("j % {s} + {i} * {s} + j / {s} * {}", s * count),
        };
        let r = Num::new(vec![1, 1], class, Rc::new(|_| String::new()));
        let e = end(count);
        let v = if class == Class::Double { e } else if class == Class::Logical { e } else {
            let q = Self::fitted(vec![1, 1], class, Rc::new(move |_| e.clone()));
            self.into_class(&r, class, &(q.re)("0"))
        };
        let v = if class == Class::Logical { v.replace("(real_T)", "") } else { v };
        let to = if outs == 1 { c.clone() } else { format!("{c}[j]") };
        let body = if count == 0 { String::new() } else if count == 1 { step(&at("0"), "0") } else { looped(count, "i", &step(&at("i"), "i")) };
        let t = format!("{begin}{body}{to} = {v};\n");
        let t = if outs == 1 { format!("{{\n{t}}}\n") } else { looped(outs, "j", &t) };
        self.mark(&c.clone(), &t);
        Self::stored(c, String::new(), &ty)
    }
    fn sum(&mut self, n: &Num, d: usize) -> Num {
        let class = if n.class.is_int() || n.class == Class::Single { n.class } else { Class::Double };
        let f = n.num();
        if n.im.is_some() {
            let n = self.once(n);
            let (f, g) = (n.num(), n.dim());
            let a = self.reduce(&n, d, class, "real_T sum = 0.0;\n", |k, _| format!("sum += {};\n", f(k)), |_| "sum".into());
            let b = self.reduce(&n, d, class, "real_T sum = 0.0;\n", |k, _| format!("sum += {};\n", g(k)), |_| "sum".into());
            return Num { im: Some(b.num()), base: None, ..a };
        }
        let r = self.reduce(n, d, class, "real_T sum = 0.0;\n", |k, _| format!("sum += {};\n", f(k)), |_| "sum".into());
        Num { pos: n.pos, ..r }
    }
    /// All or any of the elements are true.
    fn every(&mut self, n: &Num, d: usize, all: bool) -> Num {
        let (f, c) = (n.re.clone(), n.class);
        let test = move |k: &str| match (c, all) {
            (Class::Logical, true) => format!("!{}", p(&f(k))),
            (Class::Logical, _) => f(k),
            (_, true) => format!("{} == 0.0", p(&f(k))),
            _ => format!("fabs({}) > 0.0", f(k)),
        };
        self.reduce(n, d, Class::Logical, &format!("boolean_T on = {};\n", all as u8), move |k, _| format!("if ({}) {{\non = {};\n}}\n", test(k), !all as u8), |_| "on".into())
    }
    /// Smallest or largest elements and where they are.
    fn best(&mut self, n: &Num, d: usize, max: bool, nout: usize) -> Vec<V> {
        let n = self.once(n);
        let f = n.num();
        let o = if max { ">" } else { "<" };
        let mut dims = n.dims.clone();
        dims.resize(dims.len().max(d + 1), 1);
        let (count, s) = (dims[d], dims[..d].iter().product::<usize>());
        let outs = n.len() / count.max(1);
        let at = move |i: &str| match (outs, s) {
            (1, _) => i.to_string(),
            (_, 1) => format!("{i} + j * {count}"),
            (_, s) if s == outs => format!("j + {i} * {s}"),
            _ => format!("j % {s} + {i} * {s} + j / {s} * {}", s * count),
        };
        let g = f.clone();
        let find = move |k: &str, i: &str| format!("if (!isnan({0}) && (best < 0 || {1} {o} {2})) {{\nbest = {i};\n}}\n", g(k), p(&g(k)), p(&g(&at("best"))));
        let class = if n.class == Class::Logical { Class::Double } else { n.class };
        let find = Rc::new(find);
        let (f1, f2) = (find.clone(), find);
        let last = move |_| f(&at("(best < 0 ? 0 : best)"));
        let mut o = vec![V::Num(self.reduce(&n, d, class, "int_T best = -1;\n", move |k, i| f1(k, i), last))];
        if nout > 1 {
            o.push(V::Num(self.reduce(&n, d, Class::Double, "int_T best = -1;\n", move |k, i| f2(k, i), |_| "(best < 0 ? 0 : best) + 1.0".into())));
        }
        o
    }
    fn each(n: &Num, class: Class, f: impl Fn(String) -> String + 'static) -> Num {
        let g = n.num();
        Self::fitted(n.dims.clone(), class, Rc::new(move |k| f(g(k))))
    }
    fn to_class(&mut self, n: &Num, c: Class) -> R<Num> {
        if n.im.is_some() && c != Class::Double {
            return self.fail("complex numbers can only be of class double in generated code.");
        }
        if n.class == c {
            return Ok(n.clone());
        }
        Ok(match c {
            Class::Logical => self.truth(n),
            Class::Double => Num { class: c, base: None, re: n.num(), konst: None, ..n.clone() },
            c => {
                let mut r = Self::each(n, c, |x| x);
                r.pos = n.pos;
                r
            }
        })
    }
    /// Numbers of the positions that a function which moves elements around gives.
    fn order(&mut self, name: &str, n: &Num, rest: &[V]) -> R<Num> {
        let mut a = vec![Value::from(Tensor::new(n.dims.clone(), (1..=n.len()).map(|v| v as f64).collect()))];
        for v in rest {
            match self.known(v) {
                Some(v) => a.push(v),
                None => return self.fail(&format!("the settings of '{name}' must be constants.")),
            }
        }
        let r = self.g.it.call(name, a, 1).or_else(|e| self.fail(&e.msg))?;
        let t = r[0].tensor()?.clone();
        Ok(self.moved(n, t.re.iter().map(|v| *v as i64 - 1).collect(), t.dims.clone()))
    }
    /// The text of an error message; numbers that are not known stay out.
    fn message(&mut self, a: &[V]) -> R<String> {
        let text = |v: &V| if let V::Str(s) = v { Some(s.to_string()) } else { None };
        let id = a.len() > 1 && text(&a[0]).is_some_and(|s| s.contains(':') && !s.contains(' '));
        let a = if id { &a[1..] } else { a };
        let Some(m) = a.first().and_then(text) else { return self.fail("an error needs a constant message.") };
        let known: Option<Vec<Value>> = a.iter().map(|v| self.known(v)).collect();
        if let (Some(v), true) = (known, a.len() > 1 || id) {
            if let Some(s) = self.g.it.call("sprintf", v, 1)?.first().and_then(|v| v.str_opt()) {
                return Ok(s);
            }
        }
        Ok(m)
    }
    fn stop(&mut self, m: &str) {
        self.emit(&format!("rt_fail(\"{}\");\n", quiet(m)));
        if !self.f.inline {
            self.emit("\u{4}");
            self.f.live = false;
        }
    }
    /// The largest singular value of a matrix; with a place to put it, the pseudoinverse.
    fn singular(&mut self, x: &Num, to: Option<&str>) -> R<Num> {
        let (m, n) = (x.dims[0], x.dims[1]);
        let tall = if m < n { self.turn(x) } else { x.clone() };
        let (h, w) = (m.max(n), m.min(n));
        // The matrix is overwritten.
        let (u, v, s) = (self.unique("u1"), self.unique("v1"), self.unique("s1"));
        for (c, n) in [(&u, h * w), (&v, w * w), (&s, w)] {
            self.f.decls.push((c.clone(), format!("real_T {c}[{n}];")));
        }
        let f = tall.num();
        self.emit(&looped(h * w, "i", &format!("{u}[i] = {};\n", f("i"))));
        let top = self.unique("t1");
        self.f.decls.push((top.clone(), format!("real_T {top};")));
        self.emit(&format!("{top} = rt_svd({u}, {h}, {w}, {v}, {s});\n"));
        if let Some(to) = to {
            self.emit(&format!("rt_pinv({u}, {h}, {w}, {v}, {s}, {top}, {}, {to});\n", (m < n) as u8));
        }
        Ok(Self::stored(top, String::new(), &Ty::new(vec![1, 1], Class::Double)))
    }
    /// The discrete Fourier transform of each column or row.
    fn fourier(&mut self, x: &Num, d: usize, len: Option<usize>, back: bool) -> Num {
        let (r, c) = (x.dims[0], x.dims[1]);
        let (had, m) = if d == 0 { (r, c) } else { (c, r) };
        let n = len.unwrap_or(had);
        let class = if x.class == Class::Single { x.class } else { Class::Double };
        // Lines of numbers one after the other, cut or filled with zeros.
        let pos = (0..n * m).map(|k| if k % n >= had { -1 } else if d == 0 { (k % n + r * (k / n)) as i64 } else { (k / n + r * (k % n)) as i64 }).collect();
        let q = Num { class: Class::Double, konst: None, base: None, plain: false, im: Some(x.dim()), re: x.num(), pos: false, aff: None, ..x.clone() };
        let q = self.moved(&q, pos, vec![n, m]);
        let q = self.tmp(&Num { plain: false, ..q });
        let mut y = q.clone();
        if n > 1 {
            let (a, b) = q.base.clone().unwrap();
            let c = self.unique("v1");
            let to = (format!("{c}_re"), format!("{c}_im"));
            for c in [&to.0, &to.1] {
                self.f.decls.push((c.clone(), format!("real_T {c}[{}];", n * m)));
            }
            let at = |s: &str| if m == 1 { s.to_string() } else { format!("{s} + {n} * i") };
            let b = format!("rt_fourier({}, {}, {n}, {}, {}, {});\n", at(&a), at(&b), back as u8, at(&to.0), at(&to.1));
            self.emit(&looped(m, "i", &b));
            y = Self::stored(to.0, to.1, &Ty { complex: true, ..Ty::new(vec![n, m], Class::Double) });
        }
        let y = Num { class, base: if class == Class::Double { y.base.clone() } else { None }, ..y };
        if d == 0 { y } else { self.turn(&y) }
    }
    pub(super) fn builtin(&mut self, name: &str, a: Vec<V>, nout: usize) -> R<Option<Vec<V>>> {
        let listed = |l: &str| l.contains(&format!(" {name} "));
        // Constants are computed right away.
        let known: Option<Vec<Value>> = a.iter().map(|v| self.known(v)).collect();
        if let (Some(v), true) = (&known, listed(PURE)) {
            let r = self.g.it.call(name, v.clone(), nout.max(1)).or_else(|e| self.fail(&e.msg))?;
            return Ok(Some(r.iter().map(|v| self.from_value(v)).collect::<R<_>>()?));
        }
        if listed(SHAPE) {
            let mut v = vec![];
            for x in &a {
                v.push(match x {
                    V::Num(n) if n.konst.is_some() => self.known(x).unwrap(),
                    V::Num(n) => {
                        let mut t = Tensor::with_class(n.dims.clone(), vec![0.0; n.len()], n.class);
                        t.im = n.im.as_ref().map(|_| vec![1.0; n.len()]);
                        t.into()
                    }
                    V::Struct(_) => StructArr::from_pairs(vec![("a", 0.0.into())]).into(),
                    V::Str(s) => (**s).into(),
                    V::Cell(d, c) => Arr::new(d.clone(), vec![Value::empty(); c.len()]).into(),
                    _ => return self.fail(&format!("'{name}' does not work on a function here.")),
                });
            }
            let r = self.g.it.call(name, v, nout.max(1)).or_else(|e| self.fail(&e.msg))?;
            return Ok(Some(r.iter().map(|v| self.from_value(v)).collect::<R<_>>()?));
        }
        let bin = |o: BinOp| Some(o);
        let op = match name {
            "plus" => bin(BinOp::Add),
            "minus" => bin(BinOp::Sub),
            "times" => bin(BinOp::Mul),
            "rdivide" => bin(BinOp::Div),
            "ldivide" => bin(BinOp::LDiv),
            "mtimes" => bin(BinOp::MatMul),
            "mrdivide" => bin(BinOp::MatDiv),
            "mldivide" => bin(BinOp::MatLDiv),
            "power" => bin(BinOp::Pow),
            "mpower" => bin(BinOp::MatPow),
            "eq" => bin(BinOp::Eq),
            "ne" => bin(BinOp::Ne),
            "lt" => bin(BinOp::Lt),
            "le" => bin(BinOp::Le),
            "gt" => bin(BinOp::Gt),
            "ge" => bin(BinOp::Ge),
            "and" => bin(BinOp::And),
            "or" => bin(BinOp::Or),
            _ => None,
        };
        if let (Some(o), [x, y]) = (op, &a[..]) {
            return Ok(Some(vec![self.binary(o, x.clone(), y.clone())?]));
        }
        if let Some(f) = PLAIN.iter().find(|f| f.0 == name) {
            let n = self.one(&a, 0)?;
            if n.im.is_some() {
                if name == "log" {
                    let n = self.once(&n);
                    let (x, y, x2, y2) = (n.num(), n.dim(), n.num(), n.dim());
                    return Ok(Some(vec![V::Num(Num { im: Some(Rc::new(move |k| format!("atan2({}, {})", y(k), x(k)))), ..Num::new(n.dims.clone(), Class::Double, Rc::new(move |k| format!("log(hypot({}, {}))", x2(k), y2(k)))) })]));
                }
                if name != "exp" {
                    return self.fail(&format!("'{name}' of complex numbers is not supported in generated code."));
                }
                let n = self.once(&n);
                let (x, y) = (n.num(), n.dim());
                let go = |c: &'static str| -> El {
                    let (x, y) = (x.clone(), y.clone());
                    Rc::new(move |k| format!("exp({}) * {c}({})", x(k), y(k)))
                };
                return Ok(Some(vec![V::Num(Num { im: Some(go("sin")), ..Num::new(n.dims.clone(), Class::Double, go("cos")) })]));
            }
            let class = if n.class == Class::Single { n.class } else { Class::Double };
            let safe = n.pos && f.2.is_some_and(|r| r.0 <= 0.0 && r.1 == f64::INFINITY);
            let (t, lim) = (f.1, f.2.filter(|_| !safe));
            let mut r = Self::each(&n, class, move |x| {
                let x = match lim {
                    Some((lo, hi)) => format!("rt_real({x}, {}, {})", super::num(lo), super::num(hi)),
                    None => x,
                };
                t.replace('#', &x)
            });
            r.pos = matches!(name, "sqrt" | "exp" | "cosh");
            return Ok(Some(vec![V::Num(r)]));
        }
        let n = if matches!(a.first(), Some(V::Num(_))) { Some(self.one(&a, 0)?) } else { None };
        let same = |n: &Num| if n.class == Class::Logical { Class::Double } else { n.class };
        let r = match (name, n) {
            ("floor" | "ceil" | "fix" | "round", Some(n)) if a.len() == 1 => {
                self.real(&[&n])?;
                if n.class.is_int() {
                    n
                } else {
                    let f = if name == "fix" { "trunc".to_string() } else { name.to_string() };
                    let mut r = Self::each(&n, same(&n), move |x| format!("{f}({x})"));
                    r.pos = n.pos;
                    r
                }
            }
            ("sign", Some(n)) => {
                self.real(&[&n])?;
                Self::each(&n, same(&n), |x| format!("rt_sign({x})"))
            }
            ("abs", Some(n)) => {
                let mut r = if n.im.is_some() {
                    let (x, y) = (n.num(), n.dim());
                    Num::new(n.dims.clone(), Class::Double, Rc::new(move |k| format!("hypot({}, {})", x(k), y(k))))
                } else {
                    Self::each(&n, same(&n), |x| format!("fabs({x})"))
                };
                r.pos = true;
                r
            }
            ("real", Some(n)) => Num { im: None, konst: None, base: None, ..n },
            ("imag", Some(n)) => Num::new(n.dims.clone(), Class::Double, n.dim()),
            ("conj", Some(n)) => self.conj(&n),
            ("angle" | "arg" | "phase", Some(n)) => {
                let (x, y) = (n.num(), n.dim());
                Num::new(n.dims.clone(), Class::Double, Rc::new(move |k| format!("atan2({}, {})", y(k), x(k))))
            }
            ("complex", Some(x)) if a.len() == 1 => {
                if x.im.is_some() { x } else { Num { im: Some(Rc::new(|_| "0.0".into())), base: None, konst: None, plain: false, pos: false, aff: None, ..x } }
            }
            ("complex", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                let (d, p1, p2) = self.spread(&x, &y)?;
                let (f, g) = (x.num(), y.num());
                Num { im: Some(Rc::new(move |k| g(&p2(k)))), ..Num::new(d, Class::Double, Rc::new(move |k| f(&p1(k)))) }
            }
            ("mod" | "rem" | "atan2" | "atan2d" | "hypot", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                let class = self.result_class(x.class, y.class)?;
                let f = match name { "mod" => "rt_mod", "rem" => "rt_rem", "hypot" => "hypot", _ => "atan2" };
                let end = if name == "atan2d" { " * 57.29577951308232" } else { "" };
                let pos = name == "hypot" || name == "mod" && y.pos;
                let mut r = self.zip(&x, &y, class, move |x, y| format!("{f}({x}, {y}){end}"))?;
                r.pos = pos;
                r
            }
            ("idivide", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                let class = self.result_class(x.class, y.class)?;
                self.zip(&x, &y, class, |x, y| format!("trunc({} / {})", p(x), p(y)))?
            }
            ("bitand" | "bitor" | "bitxor", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                let class = self.result_class(x.class, y.class)?;
                let o = match name { "bitand" => "&", "bitor" => "|", _ => "^" };
                self.zip(&x, &y, class, move |x, y| format!("(real_T)(rt_whole({x}) {o} rt_whole({y}))"))?
            }
            ("bitshift", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                let class = self.result_class(x.class, y.class)?;
                self.zip(&x, &y, class, |x, y| format!("floor({} * pow(2.0, {y}))", p(x)))?
            }
            ("bitget", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                let Some(k) = y.value().filter(|k| (1.0..=64.0).contains(k) && k.fract() == 0.0) else { return self.fail("the bit number of 'bitget' must be a constant from 1 to 64.") };
                Self::each(&x, same(&x), move |x| format!("(real_T)((rt_whole({x}) >> {}) & 1U)", k as u32 - 1))
            }
            ("max" | "min", Some(x)) if a.len() == 2 && !matches!(&a[1], V::Num(n) if n.len() == 0) => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                let class = self.result_class(x.class, y.class)?;
                let f = if name == "max" { "fmax" } else { "fmin" };
                let pos = if name == "max" { x.pos || y.pos } else { x.pos && y.pos };
                let mut r = self.zip(&x, &y, class, move |x, y| format!("{f}({x}, {y})"))?;
                r.pos = pos;
                r
            }
            ("max" | "min", Some(x)) if x.len() > 0 => {
                self.real(&[&x])?;
                let (x, d) = if matches!(a.get(2), Some(V::Str(s)) if &**s == "all") { (Num { dims: vec![x.len(), 1], ..x }, 0) } else { let d = self.along(&x, a.get(2))?; (x, d) };
                return Ok(Some(self.best(&x, d, name == "max", nout)));
            }
            ("sum" | "prod" | "mean" | "any" | "all" | "cumsum" | "cumprod" | "median" | "sumsq", Some(x)) => {
                let (x, d) = if matches!(a.get(1), Some(V::Str(s)) if &**s == "all") { (Num { dims: vec![x.len(), 1], ..x }, 0) } else { let d = self.along(&x, a.get(1))?; (x, d) };
                if a.len() > 2 {
                    return self.fail(&format!("options of '{name}' are not supported in generated code."));
                }
                let class = if x.class.is_int() || x.class == Class::Single { x.class } else { Class::Double };
                if name != "sum" {
                    self.real(&[&x])?;
                }
                let f = x.num();
                match name {
                    "sum" => self.sum(&x, d),
                    "sumsq" => {
                        let x = self.once(&x);
                        let f = x.num();
                        self.reduce(&x, d, class, "real_T sum = 0.0;\n", |k, _| format!("sum += {0} * {0};\n", p(&f(k))), |_| "sum".into())
                    }
                    "prod" => self.reduce(&x, d, class, "real_T product = 1.0;\n", |k, _| format!("product *= {};\n", f(k)), |_| "product".into()),
                    "mean" => self.reduce(&x, d, if x.class == Class::Single { x.class } else { Class::Double }, "real_T sum = 0.0;\n", |k, _| format!("sum += {};\n", f(k)), |n| format!("sum / {n}.0")),
                    "any" => self.every(&x, d, false),
                    "all" => self.every(&x, d, true),
                    "median" => {
                        if !x.vector() || x.len() < 2 || d != x.dims.iter().position(|d| *d != 1).unwrap_or(0) {
                            return self.fail("'median' is supported for vectors only.");
                        }
                        let t = self.sorted(&x, false);
                        let g = t.num();
                        let n = x.len();
                        let mid = if n % 2 == 1 { g(&(n / 2).to_string()) } else { format!("({} + {}) / 2.0", g(&(n / 2 - 1).to_string()), g(&(n / 2).to_string())) };
                        // NaN is sorted to the end.
                        let end = g(&(n - 1).to_string());
                        Self::fitted(vec![1, 1], class, Rc::new(move |_| format!("(isnan({end}) ? {end} : {mid})")))
                    }
                    _ => {
                        if !x.vector() || x.dims.get(d).is_none_or(|c| *c != x.len()) {
                            return self.fail(&format!("'{name}' is supported for vectors only."));
                        }
                        let c = self.unique("v1");
                        let n = x.len();
                        if n < 2 {
                            return Ok(Some(vec![V::Num(self.to_class(&x, class)?)]));
                        }
                        self.f.decls.push((c.clone(), format!("{} {c}[{n}];", ctype(class))));
                        let o = if name == "cumsum" { "+" } else { "*" };
                        let ty = Ty::new(x.dims.clone(), Class::Double);
                        if class != Class::Double {
                            return self.fail(&format!("'{name}' is supported for class double only."));
                        }
                        let t = format!("{c}[0] = {};\nfor (int_T i = 1; i < {n}; i++) {{\n{c}[i] = {c}[i - 1] {o} {};\n}}\n", f("0"), p(&f("i")));
                        self.mark(&c.clone(), &t);
                        Self::stored(c, String::new(), &ty)
                    }
                }
            }
            ("conv", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                let zero = |n: &Num| Value::from(Tensor::new(n.dims.clone(), vec![0.0; n.len()]));
                let dims = self.g.it.call("conv", vec![zero(&x), zero(&y)], 1).or_else(|e| self.fail(&e.msg))?[0].dims();
                let (x, y) = (self.once(&x), self.once(&y));
                let (f, g, n, m) = (x.num(), y.num(), x.len(), y.len());
                let c = self.unique("conv_");
                let w = n + m - 1;
                if w == 1 {
                    return Ok(Some(vec![self.binary(BinOp::Mul, V::Num(x), V::Num(y))?]));
                }
                self.f.decls.push((c.clone(), format!("real_T {c}[{w}];")));
                let at = if n == 1 { "j" } else if m == 1 { "i" } else { "i + j" };
                let add = format!("{c}[{at}] += {} * {};\n", p(&f("i")), p(&g("j")));
                self.mark(&c.clone(), &format!("{}{}", looped(w, "i", &format!("{c}[i] = 0.0;\n")), looped(n, "i", &looped(m, "j", &add))));
                Self::stored(c, String::new(), &Ty::new(dims, Class::Double))
            }
            ("var" | "std", Some(x)) if a.len() == 1 && x.vector() => {
                self.real(&[&x])?;
                let n = x.len();
                let x = self.once(&x);
                let f = x.num();
                let d = self.along(&x, None)?;
                let m = self.reduce(&x, d, Class::Double, "real_T sum = 0.0;\n", |k, _| format!("sum += {};\n", f(k)), |n| format!("sum / {n}.0"));
                let g = m.d("0");
                let r = self.reduce(&x, d, Class::Double, "real_T sum = 0.0;\n", |k, _| format!("sum += ({0} - {g}) * ({0} - {g});\n", p(&f(k))), |_| if n == 1 { "0.0 * sum".into() } else { format!("sum / {}.0", n - 1) });
                if name == "std" { Self::each(&r, Class::Double, |x| format!("sqrt({x})")) } else { r }
            }
            ("nnz", Some(x)) => {
                let f = x.re.clone();
                self.reduce(&Num { dims: vec![x.len(), 1], ..x.clone() }, 0, Class::Double, "int_T count = 0;\n", |k, _| format!("if ({} != 0) {{\ncount++;\n}}\n", p(&f(k))), |_| "(real_T)count".into())
            }
            ("dot", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                self.real(&[&x, &y])?;
                if !x.vector() || !y.vector() || x.len() != y.len() {
                    return self.fail("'dot' needs two vectors of the same length.");
                }
                let (x, y) = (Num { dims: vec![x.len(), 1], ..x }, Num { dims: vec![y.len(), 1], ..y });
                let class = self.result_class(x.class, y.class)?;
                if class != Class::Double {
                    return self.fail("'dot' is supported for class double only.");
                }
                let q = self.zip(&x, &y, class, |x, y| format!("{} * {}", p(x), p(y)))?;
                self.sum(&q, 0)
            }
            ("cross", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                if x.len() != 3 || x.dims != y.dims {
                    return self.fail("'cross' needs two vectors with 3 elements of the same direction.");
                }
                let (x, y) = (self.once(&x), self.once(&y));
                let mut t = |n: &Num, q: [i64; 3]| V::Num(self.moved(n, q.to_vec(), n.dims.clone()));
                let (a1, b1, a2, b2) = (t(&x, [1, 2, 0]), t(&y, [2, 0, 1]), t(&x, [2, 0, 1]), t(&y, [1, 2, 0]));
                let u = self.binary(BinOp::Mul, a1, b1)?;
                let v = self.binary(BinOp::Mul, a2, b2)?;
                return Ok(Some(vec![self.binary(BinOp::Sub, u, v)?]));
            }
            ("kron", Some(x)) if a.len() == 2 => {
                let y = self.one(&a, 1)?;
                let (r, c, m, n) = (x.dims[0], x.dims[1], y.dims[0], y.dims[1]);
                let at = |f: &dyn Fn(usize, usize) -> usize| (0..c * n).flat_map(|j| (0..r * m).map(move |i| (i, j))).map(|(i, j)| f(i, j) as i64).collect::<Vec<_>>();
                let (p1, p2) = (at(&|i, j| i / m + j / n * r), at(&|i, j| i % m + j % n * m));
                let (x, y) = (self.moved(&x, p1, vec![r * m, c * n]), self.moved(&y, p2, vec![r * m, c * n]));
                return Ok(Some(vec![self.binary(BinOp::Mul, V::Num(x), V::Num(y))?]));
            }
            ("trace", Some(x)) => {
                if x.dims[0] != x.dims[1] {
                    return self.fail("'trace' needs a square matrix.");
                }
                let n = x.dims[0];
                let d = self.moved(&x, (0..n).map(|i| (i * (n + 1)) as i64).collect(), vec![n, 1]);
                self.sum(&d, 0)
            }
            ("diff", Some(x)) if a.len() == 1 && x.dims.len() == 2 => {
                let d = self.along(&x, None)?;
                let x = self.once(&x);
                let (r, c) = (x.dims[0], x.dims[1]);
                let (pick, dims): (Vec<i64>, _) = if d == 0 { ((0..r * c).filter(|k| k % r + 1 < r).map(|k| k as i64).collect(), vec![r - 1, c]) } else { ((0..r * (c - 1)).map(|k| k as i64).collect(), vec![r, c - 1]) };
                let s = if d == 0 { 1 } else { r as i64 };
                let hi = self.moved(&x, pick.iter().map(|k| k + s).collect(), dims.clone());
                let lo = self.moved(&x, pick, dims);
                return Ok(Some(vec![self.binary(BinOp::Sub, V::Num(hi), V::Num(lo))?]));
            }
            ("norm", Some(x)) => {
                self.real(&[&x])?;
                let kind = match a.get(1) {
                    None => 2.0,
                    Some(V::Str(s)) if &**s == "fro" => 3.0,
                    Some(V::Str(s)) if s.eq_ignore_ascii_case("inf") => f64::INFINITY,
                    Some(V::Num(n)) => n.value().unwrap_or(0.0),
                    _ => 0.0,
                };
                if !x.vector() && kind == 2.0 {
                    let s = self.singular(&x, None)?;
                    return Ok(Some(vec![V::Num(s)]));
                }
                if !x.vector() && kind != 3.0 {
                    return self.fail("only the 2-norm and the 'fro' norm of a matrix are supported in generated code.");
                }
                let x = Num { dims: vec![x.len(), 1], ..self.once(&x) };
                let f = x.num();
                match kind {
                    2.0 | 3.0 => self.reduce(&x, 0, Class::Double, "real_T sum = 0.0;\n", |k, _| format!("sum += {0} * {0};\n", p(&f(k))), |_| "sqrt(sum)".into()),
                    1.0 => self.reduce(&x, 0, Class::Double, "real_T sum = 0.0;\n", |k, _| format!("sum += fabs({});\n", f(k)), |_| "sum".into()),
                    v if v == f64::INFINITY => self.reduce(&x, 0, Class::Double, "real_T most = 0.0;\n", |k, _| format!("most = fmax(most, fabs({}));\n", f(k)), |_| "most".into()),
                    _ => return self.fail("this norm is not supported in generated code."),
                }
            }
            ("pinv", Some(x)) if a.len() == 1 => {
                self.real(&[&x])?;
                if x.dims.len() > 2 || x.len() == 0 {
                    return self.fail("'pinv' needs a matrix.");
                }
                let (m, n) = (x.dims[0], x.dims[1]);
                if m * n == 1 {
                    let x = self.once(&x);
                    let f = x.num();
                    return Ok(Some(vec![V::Num(Num::new(vec![1, 1], Class::Double, Rc::new(move |k| format!("({0} == 0.0 ? 0.0 : 1.0 / {0})", p(&f(k))))))]));
                }
                let c = self.unique("v1");
                self.f.decls.push((c.clone(), format!("real_T {c}[{}];", m * n)));
                self.singular(&x, Some(&c))?;
                Self::stored(c, String::new(), &Ty::new(vec![n, m], Class::Double))
            }
            ("inv" | "det", Some(x)) => {
                self.real(&[&x])?;
                let n = x.dims[0];
                if x.dims.len() > 2 || x.dims[1] != n {
                    return self.fail(&format!("'{name}' needs a square matrix."));
                }
                if name == "inv" {
                    let e = self.konst(Tensor::new(vec![n, n], (0..n * n).map(|k| (k % (n + 1) == 0) as u8 as f64).collect()));
                    let e = Num { konst: None, ..e };
                    if n == 1 { self.arith(BinOp::Div, e, x)? } else { self.solve(&x, &e)? }
                } else if n == 1 {
                    x
                } else {
                    let t = self.tmp(&Num { class: Class::Double, konst: None, base: None, re: x.num(), plain: false, ..x });
                    let c = t.base.clone().unwrap().0;
                    let r = Num::new(vec![1, 1], Class::Double, Rc::new(move |_| format!("rt_det({c}, {n})")));
                    self.tmp(&r)
                }
            }
            ("fft" | "ifft", Some(x)) if a.len() < 4 => {
                let len = match a.get(1) {
                    Some(V::Num(n)) if n.len() == 0 => None,
                    Some(V::Num(n)) => match n.value() {
                        Some(v) if v >= 1.0 && v.fract() == 0.0 => Some(v as usize),
                        _ => return self.fail(&format!("the length of '{name}' must be a constant.")),
                    },
                    Some(_) => return self.fail(&format!("options of '{name}' are not supported in generated code.")),
                    None => None,
                };
                let d = self.along(&x, a.get(2))?;
                if x.dims.len() > 2 || x.len() == 0 {
                    return self.fail(&format!("'{name}' works on vectors and matrices here."));
                }
                self.fourier(&x, d, len, name == "ifft")
            }
            ("accumarray", Some(k)) if a.len() < 4 => {
                // Counts, or sums of values, for one column of positions.
                let v = if a.len() > 1 { self.one(&a, 1)? } else { let V::Num(n) = self.scalar(1.0) else { unreachable!() }; n };
                self.real(&[&k, &v])?;
                let Some(Value::Num(t)) = a.get(2).and_then(|v| self.known(v)) else { return self.fail("'accumarray' needs a constant size as its third argument here.") };
                let n = t.re.first().copied().unwrap_or(0.0) as usize;
                if !k.vector() || t.re.len() != 2 || t.re[1] != 1.0 || n == 0 || v.len() != 1 && v.len() != k.len() {
                    return self.fail("'accumarray' is supported for one column of positions only.");
                }
                let c = self.unique("v1");
                self.f.decls.push((c.clone(), if n == 1 { format!("real_T {c};") } else { format!("real_T {c}[{n}];") }));
                let r = Self::stored(c, String::new(), &Ty::new(vec![n, 1], Class::Double));
                let (f, g) = (k.num(), v.num());
                let at = if n == 1 { format!("(void)rt_index({}, 1);\n{} += {};\n", f("i"), (r.re)("0"), g("i")) } else { format!("{} += {};\n", (r.re)(&format!("rt_index({}, {n})", f("i"))), g("i")) };
                let b = looped(n, "i", &format!("{} = 0.0;\n", (r.re)("i"))) + &looped(k.len(), "i", &at);
                self.emit(&b);
                r
            }
            ("cellfun", None) if a.len() > 1 => {
                let (V::Fun(f), Some(V::Cell(d, c))) = (&a[0], a.get(1)) else { return self.fail("'cellfun' needs a function handle and a cell array here.") };
                let keep = match &a[2..] {
                    [] => false,
                    [V::Str(o), v] if o.eq_ignore_ascii_case("UniformOutput") => self.known(v).is_some_and(|v| !v.is_true().unwrap_or(true)),
                    _ => return self.fail("'cellfun' works on one cell array here."),
                };
                let mut o = vec![];
                for v in c.iter() {
                    let r = self.apply(f, vec![v.clone()], 1)?.into_iter().next();
                    let Some(r) = r else { return self.fail("the function gives no value.") };
                    o.push(self.frozen(r)?);
                }
                if keep {
                    return Ok(Some(vec![V::Cell(d.clone(), Rc::new(o))]));
                }
                let (h, w) = (d[0], d[1]);
                return Ok(Some(vec![self.concat((0..h).map(|i| (0..w).map(|j| o[i + h * j].clone()).collect()).collect())?]));
            }
            ("polyval", Some(c)) if a.len() == 2 => {
                let x = self.one(&a, 1)?;
                self.real(&[&c, &x])?;
                let n = c.len();
                let c = self.tmp(&Num { class: Class::Double, konst: None, base: None, re: c.num(), plain: false, ..c });
                let q = c.base.clone().map_or_else(|| format!("&{}", c.d("0")), |b| b.0);
                Num::new(x.dims.clone(), Class::Double, { let f = x.num(); Rc::new(move |k| format!("rt_polyval({q}, {n}, {})", f(k))) })
            }
            ("interp1", Some(x)) if a.len() == 3 || matches!(a.get(3), Some(V::Str(s)) if &**s == "linear") && a.len() == 4 => {
                let (y, u) = (self.one(&a, 1)?, self.one(&a, 2)?);
                self.real(&[&x, &y, &u])?;
                let ok = x.konst.as_ref().is_some_and(|t| t.re.len() > 1 && t.re.windows(2).all(|w| w[1] > w[0]));
                if !ok || !y.vector() || y.len() != x.len() || [&x, &y, &u].iter().any(|n| n.class != Class::Double) {
                    return self.fail("'interp1' needs constant increasing points, values of the same length, and class double.");
                }
                let t = x.konst.clone().unwrap();
                let mut arr = |n: &Num| self.tmp(&Num { konst: None, base: None, plain: false, ..n.clone() }).base.unwrap().0;
                let (n, lo, hi) = (t.re.len(), super::num(t.re[0]), super::num(t.re[t.re.len() - 1]));
                let (cx, cy) = (arr(&x), arr(&y));
                let u = self.once(&u);
                Self::each(&u, Class::Double, move |u| format!("({0} >= {lo} && {0} <= {hi} ? rt_lookup({cx}, {cy}, {n}, {u}) : (real_T)NAN)", p(&u)))
            }
            ("sort", Some(x)) if x.vector() && a.len() < 3 => {
                self.real(&[&x])?;
                let down = match a.get(1) {
                    None => false,
                    Some(V::Str(s)) if &**s == "descend" => true,
                    Some(V::Str(s)) if &**s == "ascend" => false,
                    _ => return self.fail("this way of sorting is not supported in generated code."),
                };
                if x.len() < 2 {
                    let i = self.scalar(1.0);
                    return Ok(Some(vec![V::Num(x), i]));
                }
                let t = self.sorted(&x, down);
                let class = x.class;
                let r = if class == Class::Double { t.clone() } else { Num { class, base: None, re: if class == Class::Logical { let f = t.num(); Rc::new(move |k| format!("{} != 0.0", f(k))) } else { t.num() }, ..t.clone() } };
                let i = self.sort_index.clone();
                let i = Self::stored(i, String::new(), &Ty::new(x.dims.clone(), Class::Double));
                return Ok(Some(vec![V::Num(r), V::Num(i)]));
            }
            (m, Some(x)) if MOVES.contains(&format!(" {m} ")) => self.order(m, &x, &a[1..])?,
            ("transpose" | "ctranspose", Some(x)) => {
                let r = self.turn(&x);
                if name == "ctranspose" { self.conj(&r) } else { r }
            }
            ("uminus", Some(x)) => return Ok(Some(vec![self.negate(&x)?])),
            ("uplus", Some(x)) => x,
            ("not", Some(x)) => return Ok(Some(vec![self.not(&x)?])),
            ("xor", Some(x)) => {
                let y = self.one(&a, 1)?;
                let bit = |n: &Num| {
                    let (f, c) = (n.re.clone(), n.class);
                    Num::new(n.dims.clone(), Class::Logical, Rc::new(move |k| if c == Class::Logical { format!("({} != 0)", p(&f(k))) } else { format!("({} != 0.0)", p(&f(k))) }))
                };
                let (x, y) = (bit(&x), bit(&y));
                let (d, p1, p2) = self.spread(&x, &y)?;
                Num::new(d, Class::Logical, Rc::new(move |k| format!("{} != {}", (x.re)(&p1(k)), (y.re)(&p2(k)))))
            }
            ("isnan" | "isinf" | "isfinite", Some(x)) => {
                if !x.class.is_float() {
                    let t = Tensor::with_class(x.dims.clone(), vec![(name == "isfinite") as u8 as f64; x.len()], Class::Logical);
                    self.konst(t)
                } else {
                    let (f, g, two, w) = (x.num(), x.dim(), x.im.is_some(), name.to_string());
                    let o = if name == "isfinite" { "&&" } else { "||" };
                    Num::new(x.dims.clone(), Class::Logical, Rc::new(move |k| if two { format!("{w}({}) {o} {w}({})", f(k), g(k)) } else { format!("{w}({}) != 0", f(k)) }))
                }
            }
            ("isequal", Some(x)) if a.len() == 2 => match &a[1] {
                V::Num(y) if x.dims == y.dims => {
                    let V::Num(e) = self.binary(BinOp::Eq, V::Num(x.clone()), V::Num(y.clone()))? else { return Ok(None) };
                    self.every(&Num { dims: vec![e.len(), 1], ..e }, 0, true)
                }
                _ => return Ok(Some(vec![self.known_truth(false)?])),
            },
            ("double" | "single" | "logical", Some(x)) => self.to_class(&x, Class::from_name(name).unwrap())?,
            ("cast", Some(x)) => match a.get(1) {
                Some(V::Str(s)) if Class::from_name(s).is_some_and(|c| c != Class::Char) => self.to_class(&x, Class::from_name(s).unwrap())?,
                _ => return self.fail("'cast' needs the name of a numeric class."),
            },
            (c, Some(x)) if a.len() == 1 && Class::from_name(c).is_some_and(|c| c.is_int()) => self.to_class(&x, Class::from_name(c).unwrap())?,
            ("horzcat", _) => return Ok(Some(vec![self.concat(vec![a])?])),
            ("vertcat", _) => return Ok(Some(vec![self.concat(a.into_iter().map(|v| vec![v]).collect())?])),
            ("cat", Some(d)) => match d.value() {
                Some(1.0) => return Ok(Some(vec![self.concat(a.into_iter().skip(1).map(|v| vec![v]).collect())?])),
                Some(2.0) => return Ok(Some(vec![self.concat(vec![a.into_iter().skip(1).collect()])?])),
                _ => return self.fail("arrays can be joined along the first two dimensions only."),
            },
            ("colon", Some(x)) => {
                let y = self.one(&a, a.len() - 1)?;
                let s = if a.len() == 3 { self.one(&a, 1)? } else { self.konst(Tensor::scalar(1.0)) };
                return Ok(Some(vec![self.range(&x, &s, &y)?]));
            }
            ("linspace", Some(x)) if a.len() == 3 => {
                let (y, k) = (self.one(&a, 1)?, self.one(&a, 2)?);
                let Some(n) = k.value().filter(|n| *n >= 2.0 && n.fract() == 0.0 && *n < 1e6).map(|n| n as usize) else { return self.fail("the number of points of 'linspace' must be a constant.") };
                if x.len() != 1 || y.len() != 1 {
                    return self.fail("'linspace' needs scalars as limits.");
                }
                let (x, y) = (self.once(&x).d("0"), self.once(&y).d("0"));
                Num::new(vec![1, n], Class::Double, Rc::new(move |k| if lit(k) == Some(n - 1) { y.clone() } else { format!("({k} == {} ? {y} : {x} + ({y} - {}) * {k} / {}.0)", n - 1, p(&x), n - 1) }))
            }
            ("feval", _) => {
                let rest = a[1..].to_vec();
                return match &a[0] {
                    V::Fun(f) => self.apply(f, rest, nout).map(Some),
                    V::Str(s) => self.call(s, rest, nout).map(Some),
                    _ => self.fail("'feval' needs a function."),
                };
            }
            ("struct", _) => {
                let mut f: Vec<(Rc<str>, V)> = vec![];
                for q in a.chunks(2) {
                    match q {
                        [V::Str(n), v] => f.push((n.clone(), v.clone())),
                        _ => return self.fail("'struct' needs pairs of names and values."),
                    }
                }
                return Ok(Some(vec![V::Struct(f)]));
            }
            ("isfield", None) => match (&a[0], a.get(1)) {
                (V::Struct(f), Some(V::Str(s))) => {
                    let on = f.iter().any(|x| x.0 == *s);
                    return Ok(Some(vec![self.known_truth(on)?]));
                }
                _ => return self.fail("'isfield' needs a structure and a name."),
            },
            ("error", _) => {
                let m = self.message(&a)?;
                self.stop(&m);
                return Ok(Some(vec![]));
            }
            ("assert", Some(c)) => {
                let m = if a.len() > 1 { self.message(&a[1..])? } else { "Assertion failed.".into() };
                if c.len() != 1 {
                    return self.fail("'assert' needs a scalar condition.");
                }
                let t = if c.class == Class::Logical { (c.re)("0") } else { format!("{} != 0.0", p(&c.d("0"))) };
                self.emit(&format!("if (!({t})) {{\nrt_fail(\"{}\");\n}}\n", quiet(&m)));
                return Ok(Some(vec![]));
            }
            // Warnings change no numbers.
            ("warning", _) => return Ok(Some(vec![])),
            _ => return Ok(None),
        };
        Ok(Some(vec![V::Num(r)]))
    }
    /// A sorted copy as numbers of type double; where they were is in `sort_index`.
    fn sorted(&mut self, x: &Num, down: bool) -> Num {
        let t = self.tmp(&Num { class: Class::Double, konst: None, base: None, re: x.num(), plain: false, ..x.clone() });
        let i = self.unique("at1");
        self.f.decls.push((i.clone(), format!("real_T {i}[{}];", x.len())));
        let c = t.base.clone().unwrap().0;
        self.emit(&format!("rt_sort({c}, {i}, {}, {});\n", x.len(), down as u8));
        self.sort_index = i;
        t
    }
}
