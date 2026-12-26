//! Text of expressions in MATLAB's notation, as code, as LaTeX and in two dimensions.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Sym,
    /// MATLAB code for arrays: `x.^2.*y`
    Code,
    C,
}
const SUM: u8 = 1;
const PROD: u8 = 2;
const POW: u8 = 3;
const ATOM: u8 = 4;

pub fn text(e: &S) -> String {
    show(e, Style::Sym).0
}
pub fn code(e: &S, st: Style) -> String {
    show(e, st).0
}
fn paren(p: (String, u8), min: u8) -> String {
    if p.1 < min { format!("({})", p.0) } else { p.0 }
}

/// Numeric coefficient, numerator and denominator factors in display order.
pub struct Frac {
    pub neg: bool,
    pub c: Cx,
    pub num: Vec<S>,
    pub den: Vec<S>,
}
fn neg_exp(e: &S) -> bool {
    match &**e {
        Sx::Num(c) => c.is_real() && c.re.is_neg(),
        Sx::Mul(_) => { let c = split(e).0; c.is_real() && c.re.is_neg() }
        Sx::Add(v) => v.iter().all(neg_exp),
        _ => false,
    }
}
fn rank(e: &S) -> u8 {
    match &*e.base_exp().0 {
        Sx::Num(_) => 0,
        Sx::Const(_) => 1,
        Sx::Var(_) => 2,
        Sx::Fun(f, _) if &**f == "exp" => 3,
        Sx::Fun(..) => 4,
        Sx::Mul(_) | Sx::Pow(..) => 5,
        _ => 6,
    }
}
pub fn frac(e: &S) -> Frac {
    let (c, r) = split(e);
    let neg = c.is_neg() && (c.is_real() || c.re.is_zero());
    let c = if neg { c.neg() } else { c };
    let (mut num, mut den) = (vec![], vec![]);
    if !r.is_one() {
        for x in r.factors() {
            match &*x {
                Sx::Pow(b, k) if neg_exp(k) => den.push(pow(b, &-k)),
                _ => num.push(x),
            }
        }
    }
    // `-` before `+`: (x - 1)*(x + 1)
    let key = |x: &S| (rank(x), text(x).replace(" - ", " !"));
    num.sort_by_cached_key(key);
    den.sort_by_cached_key(key);
    Frac { neg, c, num, den }
}
fn re_text(r: &Re, st: Style) -> String {
    match r {
        Q(a) if st == Style::C && a.is_int() => format!("{a}.0"),
        Q(a) if st == Style::C => format!("{}.0/{}.0", a.n, a.d),
        Q(a) => a.to_string(),
        F(a) => a.text(),
    }
}
/// `3i/2` split at the fraction bar.
fn im_parts(r: &Re, st: Style) -> (String, Option<String>) {
    match r {
        Q(a) => (format!("{}i", a.n), (!a.is_int()).then(|| a.d.to_string())),
        F(_) => (format!("{}i", re_text(r, st)), None),
    }
}

/// Sort the terms of a sum: polynomials by falling degree, others from simple to complicated.
pub fn sum_order(v: &[S]) -> Vec<S> {
    fn poly_term(t: &S) -> Option<Vec<(Rc<str>, i64)>> {
        let mut o = vec![];
        for x in split(t).1.factors() {
            let (b, e) = x.base_exp();
            match &*b {
                Sx::Num(_) | Sx::Const(_) => {}
                Sx::Var(v) => o.push((v.clone(), e.int().filter(|k| *k > 0)?)),
                _ => return None,
            }
        }
        o.sort();
        Some(o)
    }
    fn weight(t: &S) -> f64 {
        split(t).1.factors().iter().map(|x| match x.base_exp() {
            (b, _) if b.is_one() => 0.0,
            // Derivatives first, the highest in front
            (b, _) if matches!(&*b, Sx::Fun(g, _) if &**g == "diff") => -(b.kids().len() as f64),
            (b, e) => match e.rat() {
                // A root comes after its variable.
                Some(r) if b.cx().is_none() => { let r = r.to_f64().abs(); if r < 1.0 { 1.01 } else { r } }
                _ => 1.0,
            },
        }).sum()
    }
    let mut c: Vec<S> = v.iter().filter(|t| t.cx().is_some()).cloned().collect();
    let rest: Vec<S> = v.iter().filter(|t| t.cx().is_none()).cloned().collect();
    let polys: Option<Vec<_>> = rest.iter().map(poly_term).collect();
    let mut o: Vec<S> = match polys {
        Some(p) => {
            let mut k: Vec<(Vec<(Rc<str>, i64)>, S)> = p.into_iter().zip(rest).collect();
            k.sort_by(|(a, x), (b, y)| {
                let d = |m: &[(Rc<str>, i64)]| m.iter().map(|x| x.1).sum::<i64>();
                d(b).cmp(&d(a)).then_with(|| {
                    for (p, q) in a.iter().zip(b) {
                        let o = p.0.cmp(&q.0).then(q.1.cmp(&p.1));
                        if o.is_ne() {
                            return o;
                        }
                    }
                    x.cmp(y)
                })
            });
            k.into_iter().map(|x| x.1).collect()
        }
        None => {
            let mut k: Vec<(f64, u8, String, S)> = rest.into_iter().map(|t| { let r = split(&t).1; let f = frac(&r); (weight(&t), f.num.first().map_or(9, rank), text(&r), t) }).collect();
            k.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| (a.1, &a.2).cmp(&(b.1, &b.2))));
            k.into_iter().map(|x| x.3).collect()
        }
    };
    let poly = o.len() + c.len() > 2 && o.iter().all(|t| poly_term(t).is_some_and(|p| !p.is_empty()));
    o.append(&mut c);
    let neg = |t: &S| { let c = split(t).0; c.is_neg() };
    // A sum starts with a positive term if it has one; longer polynomials keep their order.
    if neg(&o[0]) && !poly {
        if let Some(i) = o.iter().position(|t| !neg(t)) {
            let t = o.remove(i);
            o.insert(0, t);
        }
    }
    o
}

fn show(e: &S, st: Style) -> (String, u8) {
    let code = st == Style::Code;
    match &**e {
        Sx::Num(c) => number(c, st),
        Sx::Const(k) => (
            match k {
                K::Pi => if st == Style::C { "3.141592653589793" } else { "pi" },
                K::Euler => if st == Style::Sym { "eulergamma" } else { "0.5772156649015329" },
                K::Inf => if st == Style::C { "INFINITY" } else { "Inf" },
                K::NaN => if st == Style::C { "NAN" } else { "NaN" },
            }
            .into(),
            ATOM,
        ),
        Sx::Var(v) => (v.to_string(), ATOM),
        Sx::Add(v) => {
            let mut s = String::new();
            for (i, t) in sum_order(v).iter().enumerate() {
                let (mut x, p) = show(t, st);
                if p == SUM {
                    x = format!("({x})");
                }
                match (i, x.strip_prefix('-')) {
                    (0, None) => s += &x,
                    // MATLAB sets a leading minus of a sum apart.
                    (0, Some(r)) if st == Style::Sym => s += &format!("- {r}"),
                    (0, Some(_)) => s += &x,
                    (_, None) => s += &format!(" + {x}"),
                    (_, Some(r)) => s += &format!(" - {r}"),
                }
            }
            if st != Style::Sym {
                s = s.replace(" + ", "+").replace(" - ", "-");
            }
            (s, SUM)
        }
        Sx::Mul(_) => product(e, st),
        Sx::Pow(_, k) if neg_exp(k) => product(e, st),
        Sx::Pow(b, k) => {
            if st == Style::C {
                return match k.rat() {
                    Some(r) if *r == Rat::of(1, 2) => (format!("sqrt({})", show(b, st).0), ATOM),
                    _ => (format!("pow({},{})", show(b, st).0, show(k, st).0), ATOM),
                };
            }
            if code && k.rat().is_some_and(|r| *r == Rat::of(1, 2)) {
                return (format!("sqrt({})", show(b, st).0), ATOM);
            }
            let base = show(b, st);
            let base = if base.0.starts_with('-') { format!("({})", base.0) } else { paren(base, ATOM) };
            let x = show(k, st);
            (format!("{base}{}{}", if code { ".^" } else { "^" }, if x.0.starts_with('-') { format!("({})", x.0) } else { paren(x, ATOM) }), POW)
        }
        Sx::Fun(f, a) => function(f, a, st),
        Sx::Rel(o, a, b) => {
            let s = match (o, st) {
                (Rl::Eq, _) => "==",
                (Rl::Ne, Style::C) => "!=",
                (Rl::Ne, _) => "~=",
                (Rl::Lt, _) => "<",
                (Rl::Le, _) => "<=",
            };
            let side = |x: &S| { let p = show(x, st); if p.1 == 0 { format!("({})", p.0) } else { p.0 } };
            (if st == Style::Sym { format!("{} {s} {}", side(a), side(b)) } else { format!("{}{s}{}", side(a), side(b)) }, 0)
        }
        Sx::Lam(_, b) => show(b, st),
    }
}
fn number(c: &Cx, st: Style) -> (String, u8) {
    let level = |s: &str| if s.contains('/') { PROD } else { ATOM };
    if c.is_real() {
        let s = re_text(&c.re, st);
        let l = level(&s);
        return (s, l);
    }
    let (a, b) = im_parts(&c.im, st);
    let i = b.map_or(a.clone(), |b| format!("{a}/{b}"));
    if c.re.is_zero() {
        let l = level(&i);
        return (i, l);
    }
    let r = re_text(&c.re, st);
    (match i.strip_prefix('-') {
        Some(m) => format!("{r} - {m}"),
        None => format!("{r} + {i}"),
    }, SUM)
}
fn product(e: &S, st: Style) -> (String, u8) {
    let f = frac(e);
    let (times, over) = if st == Style::Code { (".*", "./") } else { ("*", "/") };
    let (mut num, mut den): (Vec<String>, Vec<String>) = (vec![], vec![]);
    let mut tail = None;
    if f.c.is_real() {
        match &f.c.re {
            Q(r) => {
                if !r.n.is_one() {
                    num.push(re_text(&Q(Rat::int(r.n.clone())), st));
                }
                if !r.is_int() {
                    den.push(re_text(&Q(Rat::int(r.d.clone())), st));
                }
            }
            r => num.push(re_text(r, st)),
        }
    } else if f.c.re.is_zero() {
        let (a, b) = im_parts(&f.c.im, st);
        tail = Some(a);
        den.extend(b);
    } else {
        tail = Some(format!("({})", number(&f.c, st).0));
    }
    let piece = |x: &S| { let p = show(x, st); if p.0.starts_with('-') { format!("({})", p.0) } else { paren(p, POW) } };
    num.extend(f.num.iter().map(piece));
    den.extend(f.den.iter().map(piece));
    num.extend(tail);
    if num.is_empty() {
        num.push(if st == Style::C { "1.0".into() } else { "1".into() });
    }
    let join = |v: &[String]| if v.len() == 1 { v[0].clone() } else { format!("({})", v.join(times)) };
    let s = if den.is_empty() { num.join(times) } else { format!("{}{over}{}", join(&num), join(&den)) };
    (if f.neg { format!("-{s}") } else { s }, PROD)
}
fn function(f: &str, a: &[S], st: Style) -> (String, u8) {
    let list = |a: &[S], sep: &str| a.iter().map(|x| show(x, st).0).collect::<Vec<_>>().join(sep);
    match f {
        "and" | "or" => {
            let s = if f == "and" { " & " } else { " | " };
            return (a.iter().map(|x| match &**x { Sx::Fun(g, _) if (&**g == "or" || &**g == "and") && &**g != f => format!("({})", show(x, st).0), _ => show(x, st).0 }).collect::<Vec<_>>().join(s), 0);
        }
        "symtrue" | "symfalse" if st == Style::Sym => return (f.into(), ATOM),
        "not" if st == Style::Sym => return (format!("~{}", paren(show(&a[0], st), 1)), ATOM),
        "abs" if st == Style::C => return (format!("fabs({})", list(a, ",")), ATOM),
        "gamma" if st == Style::C => return (format!("tgamma({})", list(a, ",")), ATOM),
        _ => {}
    }
    (format!("{f}({})", list(a, if st == Style::Sym { ", " } else { "," })), ATOM)
}

// ---- LaTeX ----

pub fn latex(e: &S) -> String {
    tex(e).0
}
fn tex_name(v: &str) -> String {
    const GREEK: [&str; 40] = [
        "alpha", "beta", "gamma", "delta", "epsilon", "zeta", "eta", "theta", "iota", "kappa", "lambda", "mu", "nu", "xi", "pi", "rho", "sigma", "tau", "upsilon", "phi", "chi", "psi", "omega", "Gamma", "Delta", "Theta", "Lambda", "Xi", "Pi", "Sigma",
        "Upsilon", "Phi", "Psi", "Omega", "varepsilon", "vartheta", "varphi", "varrho", "varsigma", "hbar",
    ];
    if GREEK.contains(&v) {
        return format!("\\{v}");
    }
    let cut = v.find('_').unwrap_or_else(|| v.trim_end_matches(|c: char| c.is_ascii_digit()).len());
    if cut > 0 && cut < v.len() {
        return format!("{}_{{{}}}", tex_name(&v[..cut]), v[cut..].trim_start_matches('_').replace('_', "\\_"));
    }
    if v.chars().count() > 1 { format!("\\mathrm{{{}}}", v.replace('_', "\\_")) } else { v.into() }
}
fn tex(e: &S) -> (String, u8) {
    let group = |p: (String, u8), min: u8| if p.1 < min { format!("\\left({}\\right)", p.0) } else { p.0 };
    let fraction = |a: &str, b: &str| format!("\\frac{{{a}}}{{{b}}}");
    let real = |r: &Re| match r {
        Q(a) if !a.is_int() => (if a.is_neg() { format!("-{}", fraction(&a.n.abs().to_string(), &a.d.to_string())) } else { fraction(&a.n.to_string(), &a.d.to_string()) }, PROD),
        r => (re_text(r, Style::Sym), ATOM),
    };
    match &**e {
        Sx::Num(c) if c.is_real() => real(&c.re),
        Sx::Num(c) => {
            let i = match &c.im {
                Q(a) if a.abs().is_one() => format!("{}\\mathrm{{i}}", if a.is_neg() { "-" } else { "" }),
                r => format!("{}\\,\\mathrm{{i}}", real(r).0),
            };
            if c.re.is_zero() { (i, PROD) } else { (format!("{}{}{i}", real(&c.re).0, if i.starts_with('-') { "" } else { "+" }), SUM) }
        }
        Sx::Const(k) => (match k { K::Pi => "\\pi ", K::Euler => "\\gamma ", K::Inf => "\\infty ", K::NaN => "\\mathrm{NaN}" }.into(), ATOM),
        Sx::Var(v) => (tex_name(v), ATOM),
        Sx::Add(v) => {
            let mut s = String::new();
            for t in sum_order(v) {
                let x = tex(&t);
                let x = if x.1 == SUM { group(x, PROD) } else { x.0 };
                if !s.is_empty() && !x.starts_with('-') {
                    s.push('+');
                }
                s += &x;
            }
            (s, SUM)
        }
        Sx::Pow(b, k) if !neg_exp(k) => {
            if let Some(r) = k.rat().filter(|r| r.n.is_one() && !r.is_int()) {
                let deg = if r.d == Int::S(2) { String::new() } else { format!("[{}]", r.d) };
                return (format!("\\sqrt{deg}{{{}}}", tex(b).0), ATOM);
            }
            (format!("{{{}}}^{{{}}}", group(tex(b), ATOM), tex(k).0), POW)
        }
        Sx::Mul(_) | Sx::Pow(..) => {
            let f = frac(e);
            let (mut num, mut den): (Vec<String>, Vec<String>) = (vec![], vec![]);
            let mut tail = None;
            match (&f.c.re, f.c.is_real()) {
                (Q(r), true) => {
                    if !r.n.is_one() {
                        num.push(r.n.to_string());
                    }
                    if !r.is_int() {
                        den.push(r.d.to_string());
                    }
                }
                (r, true) => num.push(re_text(r, Style::Sym)),
                _ => tail = Some(group(tex(&cx(f.c.clone())), PROD)),
            }
            let one = f.num.len() + num.len() == 1 && !f.den.is_empty() | !den.is_empty();
            num.extend(f.num.iter().map(|x| if one { tex(x).0 } else { group(tex(x), POW) }));
            num.extend(tail);
            let one = f.den.len() + den.len() == 1;
            den.extend(f.den.iter().map(|x| if one { tex(x).0 } else { group(tex(x), POW) }));
            if num.is_empty() {
                num.push("1".into());
            }
            let s = if den.is_empty() { num.join("\\,") } else { fraction(&num.join("\\,"), &den.join("\\,")) };
            (if f.neg { format!("-{s}") } else { s }, PROD)
        }
        Sx::Rel(o, a, b) => (format!("{}{}{}", tex(a).0, match o { Rl::Eq => "=", Rl::Ne => "\\neq ", Rl::Lt => "<", Rl::Le => "\\leq " }, tex(b).0), 0),
        Sx::Lam(_, b) => tex(b),
        Sx::Fun(f, a) => {
            let l = a.iter().map(|x| tex(x).0).collect::<Vec<_>>();
            let s = match (&**f, &l[..]) {
                ("exp", [x]) => return (format!("{{\\mathrm{{e}}}}^{{{x}}}"), POW),
                ("abs", [x]) => format!("\\left|{x}\\right|"),
                ("factorial", _) => format!("{}!", group(tex(&a[0]), ATOM)),
                ("int", [x, v]) => format!("\\int {x} \\,\\mathrm{{d}}{v}"),
                ("int", [x, v, a, b]) => format!("\\int_{{{a}}}^{{{b}}} {x} \\,\\mathrm{{d}}{v}"),
                ("symsum", [x, v, a, b]) => format!("\\sum_{{{v}={a}}}^{{{b}}} {x}"),
                ("symprod", [x, v, a, b]) => format!("\\prod_{{{v}={a}}}^{{{b}}} {x}"),
                ("limit", [x, v, a, ..]) => format!("\\lim_{{{v}\\to {a}}} {x}"),
                ("diff", [x, v @ ..]) => format!("\\frac{{\\partial{} }}{{{}}} {x}", if v.len() > 1 { format!("^{}", v.len()) } else { String::new() }, v.iter().map(|v| format!("\\partial {v}")).collect::<Vec<_>>().join("\\,")),
                ("and", l) => l.join("\\wedge "),
                ("or", l) => l.join("\\vee "),
                ("piecewise", l) => format!(
                    "\\left\\{{\\begin{{array}}{{cl}} {} \\end{{array}}\\right.",
                    l.chunks(2).map(|c| if c.len() == 2 { format!("{} & \\text{{\\ if\\ \\ }}{}", c[1], c[0]) } else { format!("{} & \\text{{\\ otherwise}}", c[0]) }).collect::<Vec<_>>().join("\\\\ ")
                ),
                (f, l) => {
                    let n = match f {
                        "sin" | "cos" | "tan" | "cot" | "sinh" | "cosh" | "tanh" | "coth" => format!("\\{f}"),
                        "log" => "\\ln".into(),
                        "asin" | "acos" | "atan" => format!("\\arc{}", &f[1..]),
                        "gamma" => "\\Gamma ".into(),
                        "dirac" => "\\delta ".into(),
                        _ if f.len() == 1 => f.into(),
                        _ => format!("\\mathrm{{{}}}", f.replace('_', "\\_")),
                    };
                    format!("{n}\\left({}\\right)", l.join(","))
                }
            };
            (s, ATOM)
        }
    }
}

// ---- two-dimensional text ----

/// Lines of equal width and the index of the line on which the main sign stands.
#[derive(Clone)]
struct Bx {
    l: Vec<String>,
    b: usize,
    p: u8,
}
impl Bx {
    fn new(s: &str, p: u8) -> Bx {
        Bx { l: vec![s.into()], b: 0, p }
    }
    fn w(&self) -> usize {
        self.l[0].chars().count()
    }
    fn beside(&self, o: &Bx) -> Bx {
        let up = self.b.max(o.b);
        let down = (self.l.len() - self.b).max(o.l.len() - o.b);
        let line = |x: &Bx, i: usize| (i + x.b).checked_sub(up).and_then(|k| x.l.get(k).cloned()).unwrap_or_else(|| " ".repeat(x.w()));
        Bx { l: (0..up + down).map(|i| line(self, i) + &line(o, i)).collect(), b: up, p: self.p.min(o.p) }
    }
    fn wrap(&self, min: u8) -> Bx {
        if self.p >= min {
            return self.clone();
        }
        let h = self.l.len();
        let side = |one: &str, t: &str, m: &str, b: &str| Bx { l: if h == 1 { vec![one.into()] } else { (0..h).map(|i| if i == 0 { t } else if i + 1 == h { b } else { m }.to_string()).collect() }, b: self.b, p: ATOM };
        let mut r = side("(", "/ ", "| ", "\\ ").beside(self).beside(&side(")", " \\", " |", " /"));
        r.p = ATOM;
        r
    }
    fn over(&self, o: &Bx) -> Bx {
        let w = self.w().max(o.w());
        let mid = |x: &Bx| x.l.iter().map(|s| { let k = w - x.w(); format!("{}{s}{}", " ".repeat(k / 2), " ".repeat(k - k / 2)) }).collect::<Vec<_>>();
        let mut l = mid(self);
        let b = l.len();
        l.push("-".repeat(w));
        l.extend(mid(o));
        Bx { l, b, p: PROD }
    }
}
fn boxed(e: &S) -> Bx {
    let row = |v: Vec<Bx>, sep: &str| v.into_iter().reduce(|a, b| a.beside(&Bx::new(sep, ATOM)).beside(&b)).unwrap();
    match &**e {
        Sx::Add(v) => {
            let mut o: Option<Bx> = None;
            for t in sum_order(v) {
                let neg = split(&t).0.is_neg();
                let x = boxed(&if neg { -&t } else { t });
                o = Some(match o {
                    None if neg => Bx::new("- ", ATOM).beside(&x),
                    None => x,
                    Some(o) => o.beside(&Bx::new(if neg { " - " } else { " + " }, ATOM)).beside(&x),
                });
            }
            Bx { p: SUM, ..o.unwrap() }
        }
        Sx::Pow(b, k) if !neg_exp(k) => {
            if k.rat().is_some_and(|r| *r == Rat::of(1, 2)) {
                return Bx { p: ATOM, ..Bx::new("sqrt(", ATOM).beside(&boxed(b)).beside(&Bx::new(")", ATOM)) };
            }
            let (b, x) = (boxed(b).wrap(ATOM), boxed(k));
            let pad = |s: &str, l: usize, r: usize| format!("{}{s}{}", " ".repeat(l), " ".repeat(r));
            let mut l: Vec<String> = x.l.iter().map(|s| pad(s, b.w(), 0)).collect();
            let h = l.len();
            l.extend(b.l.iter().map(|s| pad(s, 0, x.w())));
            Bx { l, b: h + b.b, p: POW }
        }
        Sx::Num(c) if c.rat_parts().is_some() => {
            let r = c.rat_parts().unwrap();
            let x = Bx::new(&r.n.abs().to_string(), ATOM).over(&Bx::new(&r.d.to_string(), ATOM));
            if r.is_neg() { Bx::new("- ", ATOM).beside(&x) } else { x }
        }
        Sx::Mul(_) | Sx::Pow(..) => {
            let f = frac(e);
            let (mut num, mut den) = (vec![], vec![]);
            let c = match &f.c.re {
                Q(r) if f.c.is_real() && !r.is_int() => {
                    den.push(Bx::new(&r.d.to_string(), ATOM));
                    rat(Rat::int(r.n.clone()))
                }
                _ => cx(f.c.clone()),
            };
            if !c.is_one() {
                num.push(Bx::new(&text(&c), if c.rat().is_some() { ATOM } else { show(&c, Style::Sym).1 }).wrap(PROD));
            }
            let alone = |a: usize, b: usize| if a + b == 1 { 0 } else { POW };
            let k = if f.den.is_empty() && den.is_empty() { POW } else { alone(num.len(), f.num.len()) };
            num.extend(f.num.iter().map(|x| boxed(x).wrap(k)));
            let k = alone(den.len(), f.den.len());
            den.extend(f.den.iter().map(|x| boxed(x).wrap(k)));
            if num.is_empty() {
                num.push(Bx::new("1", ATOM));
            }
            let x = if den.is_empty() { row(num, " ") } else { row(num, " ").over(&row(den, " ")) };
            Bx { p: PROD, ..if f.neg { Bx::new("- ", ATOM).beside(&x) } else { x } }
        }
        Sx::Fun(f, a) if !matches!(&**f, "and" | "or" | "not") => {
            let x = Bx { p: 0, ..row(a.iter().map(boxed).collect(), ", ") }.wrap(ATOM);
            Bx::new(f, ATOM).beside(&x)
        }
        Sx::Rel(o, a, b) => boxed(a).beside(&Bx::new(match o { Rl::Eq => " == ", Rl::Ne => " ~= ", Rl::Lt => " < ", Rl::Le => " <= " }, 0)).beside(&boxed(b)),
        Sx::Lam(_, b) => boxed(b),
        _ => { let (s, p) = show(e, Style::Sym); Bx::new(&s, p) }
    }
}
impl Cx {
    fn rat_parts(&self) -> Option<&Rat> {
        match &self.re {
            Q(r) if self.is_real() && !r.is_int() => Some(r),
            _ => None,
        }
    }
}
/// Lines of a matrix in two dimensions.
pub fn pretty(d: &[S], rows: usize) -> Vec<String> {
    if d.len() == 1 {
        return boxed(&d[0]).l.iter().map(|s| s.trim_end().to_string()).collect();
    }
    let cols = d.len() / rows.max(1);
    let b: Vec<Bx> = d.iter().map(boxed).collect();
    let w: Vec<usize> = (0..cols).map(|j| (0..rows).map(|i| b[i + j * rows].w()).max().unwrap_or(0)).collect();
    let mut o: Vec<String> = vec![];
    for i in 0..rows {
        let mut line = Bx::new("", ATOM);
        for j in 0..cols {
            let x = &b[i + j * rows];
            let k = w[j] - x.w();
            let cell = Bx::new(&" ".repeat(k / 2), ATOM).beside(x).beside(&Bx::new(&" ".repeat(k - k / 2), ATOM));
            line = if j == 0 { cell } else { line.beside(&Bx::new(", ", ATOM)).beside(&cell) };
        }
        if i > 0 {
            o.push(" ".repeat(line.w()));
        }
        o.extend(line.l);
    }
    let h = o.len();
    o.iter().enumerate().map(|(i, s)| if h == 1 { format!("[{s}]") } else { let (a, b) = if i == 0 { ('/', '\\') } else if i + 1 == h { ('\\', '/') } else { ('|', '|') }; format!("{a} {s} {b}") }).collect()
}
