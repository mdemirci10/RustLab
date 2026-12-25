//! Text functions and regular expressions.
use super::*;
use crate::format::{self, flatten_args, sprintf, unescape};
use crate::index::to_strings;
use crate::regex::Regex;

/// Apply a text function to a char vector, every string element, or every cell.
fn each(v: &Value, f: &dyn Fn(&str) -> String) -> R<Value> {
    Ok(match v {
        Value::Str(s) => Arr::new(s.dims.clone(), s.data.iter().map(|x| f(x)).collect()).into(),
        Value::Cell(c) => Arr::new(c.dims.clone(), c.data.iter().map(|x| each(x, f)).collect::<R<_>>()?).into(),
        Value::Num(t) if t.class == Class::Char && t.dims[0] > 1 => Value::char_matrix(&v.str_list()?.iter().map(|x| f(x)).collect::<Vec<_>>()),
        Value::Num(t) if t.class == Class::Char => f(&t.text()).as_str().into(),
        v => return err(format!("Argument must be text, not '{}'.", v.class_name())),
    })
}
/// Logical test per text element.
fn test(v: &Value, f: &dyn Fn(&str) -> bool) -> R<Vec<Value>> {
    match v {
        Value::Str(s) => one(Value::logical(s.dims.clone(), s.data.iter().map(|x| f(x)).collect())),
        Value::Cell(c) => one(Value::logical(c.dims.clone(), v.str_list()?.iter().map(|x| f(x)).collect::<Vec<_>>())).map(|r| { let _ = c; r }),
        v => one(f(&v.str()?)),
    }
}
fn compare(a: &Value, b: &Value, f: &dyn Fn(&str, &str) -> bool) -> R<Vec<Value>> {
    let multi = |v: &Value| matches!(v, Value::Cell(_)) || matches!(v, Value::Str(s) if s.data.len() != 1);
    let elems = |v: &Value| -> Vec<Option<String>> {
        match v {
            Value::Cell(c) => c.data.iter().map(|x| x.str_opt()).collect(),
            Value::Str(s) => s.data.iter().map(|x| Some(x.clone())).collect(),
            v => vec![v.str_opt()],
        }
    };
    if !multi(a) && !multi(b) {
        // Char matrices are equal only when shape and contents agree.
        if a.is_char() && b.is_char() && (a.dims()[0] > 1 || b.dims()[0] > 1) {
            return one(super::array::equal(a, b));
        }
        return one(matches!((a.str_opt(), b.str_opt()), (Some(x), Some(y)) if f(&x, &y)));
    }
    let (x, y) = (elems(a), elems(b));
    let (dx, dy) = (if multi(a) { a.dims() } else { vec![1, 1] }, if multi(b) { b.dims() } else { vec![1, 1] });
    let (d, r) = crate::ops::broadcast(&dx, &dy, |i, j| matches!((&x[i], &y[j]), (Some(p), Some(q)) if f(p, q)))?;
    one(Value::logical(d, r))
}
/// Keep the text container type of `like` for a derived string.
fn as_like(like: &Value, s: &str) -> Value {
    if let Value::Str(_) = like { Value::string(s) } else { s.into() }
}

/// Parse a complete number the way str2double does.
pub fn str2double(s: &str) -> Option<(f64, f64)> {
    let s: String = s.trim().replace(',', "");
    if s.is_empty() {
        return None;
    }
    let real = |s: &str| -> Option<f64> {
        let t = s.trim();
        let (sg, b) = match t.strip_prefix('-') {
            Some(r) => (-1.0, r),
            None => (1.0, t.strip_prefix('+').unwrap_or(t)),
        };
        match b.to_lowercase().as_str() {
            "inf" => Some(sg * f64::INFINITY),
            "nan" => Some(f64::NAN),
            b if b.starts_with(|c: char| c.is_ascii_digit() || c == '.') => b.replace('d', "e").parse::<f64>().ok().map(|x| sg * x),
            _ => None,
        }
    };
    if let Some(x) = real(&s) {
        return Some((x, 0.0));
    }
    let b = s.strip_suffix(['i', 'j'])?.trim_end_matches('*').to_string();
    let im = |t: &str| match t.trim() { "" | "+" => Some(1.0), "-" => Some(-1.0), t => real(&t.replace(' ', "")) };
    let c: Vec<char> = b.chars().collect();
    for i in (1..c.len()).rev() {
        if (c[i] == '+' || c[i] == '-') && !matches!(c[i - 1], 'e' | 'E') {
            let l: String = c[..i].iter().collect();
            let r: String = c[i..].iter().collect();
            return Some((real(&l)?, im(&r)?));
        }
    }
    im(&b).map(|x| (0.0, x))
}

pub fn num2str(v: &Value, a: &[Value]) -> R<Value> {
    if v.is_text() {
        return Ok(if let Value::Str(s) = v { s.data[0].as_str().into() } else { v.clone() });
    }
    let t = num(v)?;
    if let Some(f) = a.first() {
        if let Some(f) = f.str_opt() {
            let f = unescape(&f);
            let rows: Vec<String> = (0..t.rows()).map(|i| sprintf(&f, &(0..t.cols()).map(|j| format::Arg::Num(t.at(i, j))).collect::<Vec<_>>())).collect();
            return Ok(if rows.len() == 1 { rows[0].as_str().into() } else { Value::char_matrix(&rows) });
        }
        let p = f.scalar()?;
        if !(0.0..=1000.0).contains(&p) {
            return err("Precision must be a nonnegative integer.");
        }
        let p = p as usize;
        if t.is_scalar() && t.im.is_none() {
            return Ok(format::g(t.re[0], p).as_str().into());
        }
        let rows: Vec<String> = (0..t.rows()).map(|i| (0..t.cols()).map(|j| format!("{:>w$}", format::g(t.at(i, j), p), w = p + 7)).collect()).collect();
        return Ok(trim_block(rows));
    }
    if t.is_scalar() {
        if t.class == Class::Logical {
            return Ok((if t.re[0] != 0.0 { "1" } else { "0" }).into());
        }
        return Ok(format::num_to_string(t, 0).as_str().into());
    }
    if t.re.is_empty() {
        return Ok("".into());
    }
    if t.im.is_some() {
        let rows = (0..t.rows()).map(|i| (0..t.cols()).map(|j| format::num_to_string(t, i + j * t.rows())).collect::<Vec<_>>().join("  ")).collect();
        return Ok(trim_block(rows));
    }
    let max = t.re.iter().filter(|x| x.is_finite()).fold(0.0f64, |m, x| m.max(x.abs()));
    let ints = t.re.iter().all(|x| !x.is_finite() || x.fract() == 0.0);
    let dig = if max == 0.0 { 1 } else { max.log10().floor() as i32 + 1 };
    let cell = |x: f64| -> String {
        if ints {
            let w = dig.max(1) as usize + 2 + t.re.iter().any(|x| *x < 0.0) as usize;
            format!("{:>w$}", format::num2str(x))
        } else {
            let p = (dig + 4).clamp(5, 16) as usize;
            format!("{:>w$}", format::g(x, p), w = p + 7)
        }
    };
    Ok(trim_block((0..t.rows()).map(|i| (0..t.cols()).map(|j| cell(t.at(i, j))).collect()).collect()))
}
/// Strip the common leading blanks of a block of rows.
fn trim_block(rows: Vec<String>) -> Value {
    let k = rows.iter().map(|r| r.len() - r.trim_start().len()).min().unwrap_or(0);
    let r: Vec<String> = rows.iter().map(|r| r[k..].to_string()).collect();
    if r.len() == 1 { r[0].trim_end().into() } else { Value::char_matrix(&r) }
}
pub fn mat2str(v: &Value, p: usize) -> R<String> {
    let t = num(v)?;
    let e = |i: usize| -> String {
        if t.class == Class::Logical {
            return if t.re[i] != 0.0 { "true" } else { "false" }.into();
        }
        let r = format::g(t.re[i], p);
        if t.im.is_some() {
            let m = t.imag(i);
            return format!("{r}{}{}i", if m < 0.0 { "-" } else { "+" }, format::g(m.abs(), p));
        }
        r
    };
    if t.class == Class::Char {
        let q = |s: String| format!("'{}'", s.replace('\'', "''"));
        return Ok(if t.rows() <= 1 { q(t.text()) } else { format!("[{}]", (0..t.rows()).map(|i| q(t.row_text(i))).collect::<Vec<_>>().join(";")) });
    }
    if t.re.is_empty() {
        return Ok(if t.dims == [0, 0] { "[]".into() } else { format!("zeros({})", dims_str(&t.dims, ",")) });
    }
    let (r, c) = (t.rows(), t.cols());
    if r * c == 1 {
        return Ok(e(0));
    }
    Ok(format!("[{}]", (0..r).map(|i| (0..c).map(|j| e(i + j * r)).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(";")))
}
fn to_base(mut x: u64, b: u64, len: usize) -> String {
    let mut s = vec![];
    while x > 0 || s.is_empty() {
        s.push(std::char::from_digit((x % b) as u32, b as u32).unwrap().to_ascii_uppercase());
        x /= b;
    }
    while s.len() < len {
        s.push('0');
    }
    s.iter().rev().collect()
}
fn dec2(a: &[Value], b: u64, at: usize) -> R<Vec<Value>> {
    let t = num(&a[0])?;
    if t.re.iter().any(|x| *x < 0.0 || x.fract() != 0.0) {
        return err("First argument must be an array of nonnegative integers.");
    }
    let l = a.get(at).map_or(Ok(0), |v| v.index_size())?;
    let s: Vec<String> = t.re.iter().map(|x| to_base(*x as u64, b, l)).collect();
    let w = s.iter().map(|x| x.len()).max().unwrap_or(0);
    let s: Vec<String> = s.into_iter().map(|x| "0".repeat(w - x.len()) + &x).collect();
    one(if s.len() == 1 { s[0].as_str().into() } else { Value::char_matrix(&s) })
}
fn from_base(v: &Value, b: u32) -> R<Vec<Value>> {
    let r: Vec<f64> = v
        .str_list()?
        .iter()
        .map(|s| s.chars().filter(|c| !c.is_whitespace()).try_fold(0.0, |n, c| c.to_digit(b).map(|d| n * b as f64 + d as f64)).ok_or_else(|| MError::new("", format!("Text must contain only base-{b} digits."))))
        .collect::<R<_>>()?;
    one(Tensor::col(r))
}
fn find_text(s: &str, p: &str) -> Vec<usize> {
    let (s, p): (Vec<char>, Vec<char>) = (s.chars().collect(), p.chars().collect());
    if p.is_empty() || p.len() > s.len() {
        return vec![];
    }
    (0..=s.len() - p.len()).filter(|i| s[*i..*i + p.len()] == p[..]).collect()
}
fn row_or_empty(v: Vec<f64>) -> Value {
    if v.is_empty() { Value::empty() } else { Tensor::row(v).into() }
}

struct Match {
    whole: (usize, usize),
    groups: Vec<Option<(usize, usize)>>,
}
fn regexp(a: &mut Vec<Value>, nargout: usize, icase: bool) -> R<Vec<Value>> {
    let once = take_flag(a, "once");
    let icase = take_flag(a, "ignorecase") || icase;
    let mut order: Vec<&str> = vec![];
    while a.len() > 2 {
        let o = a.remove(2).str()?;
        order.push(match o.as_str() {
            "match" => "match",
            "tokens" => "tokens",
            "names" => "names",
            "start" => "start",
            "end" => "end",
            "split" => "split",
            "tokenExtents" => "ext",
            "matchcase" | "lineanchors" | "stringanchors" | "dotall" | "literalspacing" | "warnings" => continue,
            o => return err(format!("Unsupported regexp option '{o}'.")),
        });
    }
    for d in ["start", "end", "ext", "match", "tokens", "names", "split"] {
        if !order.contains(&d) {
            order.push(d);
        }
    }
    if let Value::Cell(c) = &a[0] {
        // Cell input produces one cell per element for every output.
        let mut out: Vec<Vec<Value>> = vec![vec![]; nargout.max(1)];
        for x in &c.data {
            let mut b = vec![x.clone(), a[1].clone()];
            b.extend(order.iter().map(|o| Value::from(if *o == "ext" { "tokenExtents" } else { o })));
            if once {
                b.push("once".into());
            }
            for (o, v) in out.iter_mut().zip(regexp(&mut b, nargout, icase)?) {
                o.push(v);
            }
        }
        return Ok(out.into_iter().map(|v| Arr::new(c.dims.clone(), v).into()).collect());
    }
    let is_str = matches!(a[0], Value::Str(_));
    let s = a[0].str()?;
    let t: Vec<char> = s.chars().collect();
    let re = Regex::new(&a[1].str()?, icase)?;
    let ms: Vec<Match> = re.find_all(&t, once).into_iter().map(|c| Match { whole: c[0].unwrap(), groups: c[1..].to_vec() }).collect();
    let txt = |r: (usize, usize)| -> Value {
        let s: String = t[r.0..r.1].iter().collect();
        if is_str { Value::string(s) } else if s.is_empty() { Tensor::with_class(vec![0, 0], vec![], Class::Char).into() } else { s.as_str().into() }
    };
    let list = |v: Vec<Value>| -> Value {
        if is_str {
            return Arr::row(v.iter().map(|x| x.str_opt().unwrap_or_default()).collect::<Vec<String>>()).into();
        }
        let n = v.len();
        Arr::new(vec![if n == 0 { 0 } else { 1 }, n], v).into()
    };
    // Unmatched groups are dropped unless nothing matched; a pattern without groups yields the match.
    let toks = |m: &Match| list(if m.groups.is_empty() { vec![txt(m.whole)] } else { m.groups.iter().map(|g| txt(g.unwrap_or((0, 0)))).collect() });
    let none = || Tensor::with_class(vec![0, 0], vec![], Class::Char).into();
    let mut out = vec![];
    for o in order.iter().take(nargout.max(1)) {
        out.push(match *o {
            "start" if once => ms.first().map_or(Value::empty(), |m| (m.whole.0 as f64 + 1.0).into()),
            "start" => row_or_empty(ms.iter().map(|m| m.whole.0 as f64 + 1.0).collect()),
            "end" if once => ms.first().map_or(Value::empty(), |m| (m.whole.1 as f64).into()),
            "end" => row_or_empty(ms.iter().map(|m| m.whole.1 as f64).collect()),
            "match" if once => ms.first().map_or_else(none, |m| txt(m.whole)),
            "match" => list(ms.iter().map(|m| txt(m.whole)).collect()),
            "tokens" if once => ms.first().map_or(Arr::<Value>::new(vec![0, 0], vec![]).into(), toks),
            "tokens" => {
                let n = ms.len();
                Arr::new(vec![if n == 0 { 0 } else { 1 }, n], ms.iter().map(toks).collect()).into()
            }
            "ext" => {
                let v: Vec<Value> = ms
                    .iter()
                    .map(|m| {
                        let g: Vec<(usize, usize)> = if m.groups.is_empty() { vec![m.whole] } else { m.groups.iter().map(|g| g.unwrap_or((0, 0))).collect() };
                        Tensor::new(vec![g.len(), 2], g.iter().map(|x| x.0 as f64 + 1.0).chain(g.iter().map(|x| x.1 as f64)).collect()).into()
                    })
                    .collect();
                if once { v.into_iter().next().unwrap_or_else(Value::empty) } else { Value::cell_row(v) }
            }
            "names" => {
                let mut st = StructArr::new();
                for (n, g) in &re.names {
                    let v = ms.first().and_then(|m| m.groups[g - 1]).map_or_else(none, txt);
                    st.set(n, v);
                }
                st.into()
            }
            _ => {
                let mut v = vec![];
                let mut p = 0;
                for m in &ms {
                    v.push(txt((p, m.whole.0)));
                    p = m.whole.1;
                }
                v.push(txt((p, t.len())));
                list(v)
            }
        });
    }
    Ok(out)
}
fn regexprep(s: &str, re: &Regex, rep: &str, once: bool) -> String {
    let t: Vec<char> = s.chars().collect();
    let r: Vec<char> = rep.chars().collect();
    let mut o = String::new();
    let mut p = 0;
    for c in re.find_all(&t, once) {
        let (a, b) = c[0].unwrap();
        o.extend(&t[p..a]);
        let mut i = 0;
        while i < r.len() {
            if r[i] == '$' && i + 1 < r.len() && (r[i + 1].is_ascii_digit() || r[i + 1] == '<') {
                let g = if r[i + 1] == '<' {
                    let n: String = r[i + 2..].iter().take_while(|x| **x != '>').collect();
                    i += n.chars().count() + 3;
                    re.names.iter().find(|x| x.0 == n).map_or(usize::MAX, |x| x.1)
                } else {
                    i += 2;
                    r[i - 1] as usize - 48
                };
                if let Some(Some((x, y))) = c.get(g) {
                    o.extend(&t[*x..*y]);
                }
            } else if r[i] == '\\' && i + 1 < r.len() {
                let e = unescape(&format!("\\{}", r[i + 1]));
                o.push_str(if e.starts_with('\\') && e.len() > 1 { &e[1..] } else { &e });
                i += 2;
            } else {
                o.push(r[i]);
                i += 1;
            }
        }
        p = b;
    }
    o.extend(&t[p..]);
    o
}

pub fn register(t: &mut Table) {
    def!(t, "num2str", 1, 2, |it, a, n| one(num2str(&a[0], &a[1..])?));
    def!(t, "int2str", 1, 1, |it, a, n| one(num2str(&num(&a[0])?.map(f64::round).into(), &[])?));
    def!(t, "mat2str", 1, 2, |it, a, n| one(&*mat2str(&a[0], a.get(1).map_or(Ok(15), |v| v.index_size())?)?));
    def!(t, "str2double", 1, 1, |it, a, n| {
        let f = |s: &str| str2double(s).unwrap_or((f64::NAN, 0.0));
        let (d, v): (Vec<usize>, Vec<(f64, f64)>) = match &a[0] {
            Value::Cell(c) => (c.dims.clone(), c.data.iter().map(|x| x.str_opt().map_or((f64::NAN, 0.0), |s| f(&s))).collect()),
            Value::Str(s) => (s.dims.clone(), s.data.iter().map(|s| f(s)).collect()),
            v => (vec![1, 1], vec![v.str_opt().map_or((f64::NAN, 0.0), |s| f(&s))]),
        };
        let (re, im) = v.into_iter().unzip();
        one(Tensor::complex(d, re, im))
    });
    def!(t, "str2num", 1, 1, |it, a, n| {
        let s = format!("[{}]", a[0].str()?);
        let r = crate::parser::parse(&s).and_then(|p| match p.stmts.first() {
            Some(crate::ast::Stmt { kind: crate::ast::StmtKind::Expr(e, _), .. }) => it.eval(e),
            _ => err(""),
        });
        match r {
            Ok(v) => Ok(vec![v, true.into()]),
            Err(_) => Ok(vec![Value::empty(), false.into()]),
        }
    });
    def!(t, "string", 1, 1, |it, a, n| one(to_strings(&a[0])?));
    def!(t, "strings", 0, 9, |it, a, n| {
        let d = size_args(&a)?;
        let k = d.iter().product();
        one(Arr::new(d, vec![String::new(); k]))
    });
    def!(t, "char", 1, 99, |it, a, n| {
        if a.len() == 1 {
            match &a[0] {
                Value::Num(t) => {
                    let mut t = (**t).clone();
                    t.class = Class::Char;
                    return one(t);
                }
                Value::Str(s) if s.data.len() == 1 => return one(s.data[0].as_str()),
                _ => {}
            }
        }
        let mut l = vec![];
        for v in &a {
            l.extend(if let Value::Num(t) = v { if t.class == Class::Char { v.str_list()? } else { vec![t.text()] } } else { v.str_list()? });
        }
        one(Value::char_matrix(&l))
    });
    def!(t, "cellstr", 1, 1, |it, a, n| match &a[0] {
        Value::Cell(_) => Ok(a),
        Value::Str(s) => one(Arr::new(s.dims.clone(), s.data.iter().map(|x| Value::from(x.as_str())).collect())),
        v => one(Value::cellstr(&v.str_list()?.iter().map(|s| s.trim_end().to_string()).collect::<Vec<_>>(), true)),
    });
    def!(t, "iscellstr", 1, 1, |it, a, n| one(matches!(&a[0], Value::Cell(c) if c.data.iter().all(|x| x.is_char()))));
    def!(t, "blanks", 1, 1, |it, a, n| one(&*" ".repeat(a[0].index_size()?)));
    def!(t, "newline", 0, 0, |it, a, n| one("\n"));
    def!(t, "sprintf", 1, 999, |it, a, n| {
        let s = sprintf(&unescape(&a[0].str()?), &flatten_args(&a[1..])?);
        one(as_like(&a[0], &s))
    });
    def!(t, "compose", 1, 99, |it, a, n| one(as_like(&a[0], &sprintf(&unescape(&a[0].str()?), &flatten_args(&a[1..])?))));
    def!(t, "upper" | "toupper", 1, 1, |it, a, n| one(each(&a[0], &|s| s.to_uppercase())?));
    def!(t, "lower" | "tolower", 1, 1, |it, a, n| one(each(&a[0], &|s| s.to_lowercase())?));
    def!(t, "strtrim" | "strip", 1, 1, |it, a, n| one(each(&a[0], &|s| s.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string())?));
    def!(t, "deblank", 1, 1, |it, a, n| one(each(&a[0], &|s| s.trim_end().to_string())?));
    def!(t, "reverse", 1, 1, |it, a, n| one(each(&a[0], &|s| s.chars().rev().collect())?));
    def!(t, "strlength", 1, 1, |it, a, n| match &a[0] {
        Value::Num(t) if t.class == Class::Char => one(t.re.len() as f64),
        v => one(Tensor::new(v.dims(), v.str_list()?.iter().map(|s| s.chars().count() as f64).collect())),
    });
    def!(t, "strcat", 1, 99, |it, a, n| {
        if a.iter().any(|v| matches!(v, Value::Str(_))) {
            let mut r = to_strings(&a[0])?;
            for x in &a[1..] {
                r = crate::ops::binary(crate::ast::BinOp::Add, &r, x)?;
            }
            return one(r);
        }
        if let Some(d) = a.iter().filter(|v| matches!(v, Value::Cell(_))).map(|v| v.dims()).max_by_key(|d| d.iter().product::<usize>()) {
            let k: usize = d.iter().product();
            let l: Vec<Vec<String>> = a.iter().map(|v| v.str_list()).collect::<R<_>>()?;
            if l.iter().any(|x| x.len() != 1 && x.len() != k) {
                return err("All the inputs must be the same size or scalars.");
            }
            return one(Arr::new(d, (0..k).map(|i| Value::from(l.iter().map(|x| x[if x.len() == 1 { 0 } else { i }].as_str()).collect::<String>().as_str())).collect()));
        }
        one(&*a.iter().map(|v| v.str().map(|s| s.trim_end().to_string())).collect::<R<String>>()?)
    });
    def!(t, "strvcat", 1, 99, |it, a, n| it.call("char", a, 1));
    def!(t, "strcmp", 2, 2, |it, a, n| compare(&a[0], &a[1], &|x, y| x == y));
    def!(t, "strcmpi", 2, 2, |it, a, n| compare(&a[0], &a[1], &|x, y| x.to_lowercase() == y.to_lowercase()));
    def!(t, "strncmp", 3, 3, |it, a, n| {
        let k = a[2].index_size()?;
        compare(&a[0], &a[1], &|x, y| x.chars().count() >= k && y.chars().count() >= k && x.chars().take(k).eq(y.chars().take(k)))
    });
    def!(t, "strncmpi", 3, 3, |it, a, n| {
        let k = a[2].index_size()?;
        compare(&a[0], &a[1], &|x, y| { let (x, y) = (x.to_lowercase(), y.to_lowercase()); x.chars().count() >= k && y.chars().count() >= k && x.chars().take(k).eq(y.chars().take(k)) })
    });
    def!(t, "strfind", 2, 2, |it, a, n| {
        let p = a[1].str()?;
        let f = |s: &str| row_or_empty(find_text(s, &p).iter().map(|x| *x as f64 + 1.0).collect());
        match &a[0] {
            Value::Cell(c) => one(Arr::new(c.dims.clone(), a[0].str_list()?.iter().map(|s| f(s)).collect::<Vec<_>>())),
            v => one(f(&v.str()?)),
        }
    });
    def!(t, "index", 2, 2, |it, a, n| one(find_text(&a[0].str()?, &a[1].str()?).first().map_or(0.0, |x| *x as f64 + 1.0)));
    def!(t, "strrep" | "replace", 3, 3, |it, a, n| {
        let (p, q) = (a[1].str()?, a[2].str()?);
        one(if p.is_empty() { a[0].clone() } else { each(&a[0], &|s| s.replace(&p, &q))? })
    });
    def!(t, "erase", 2, 2, |it, a, n| {
        let p = a[1].str_list()?;
        one(each(&a[0], &|s| p.iter().fold(s.to_string(), |s, p| s.replace(p.as_str(), "")))?)
    });
    fn pat(mut a: Vec<Value>, f: fn(&str, &str) -> bool) -> R<Vec<Value>> {
        let ic = take_opt(&mut a, "IgnoreCase").map_or(Ok(false), |v| v.is_true())?;
        let low = |s: &str| if ic { s.to_lowercase() } else { s.to_string() };
        let p: Vec<String> = a[1].str_list()?.iter().map(|s| low(s)).collect();
        test(&a[0], &|s| p.iter().any(|p| f(&low(s), p)))
    }
    def!(t, "contains", 2, 4, |it, a, n| pat(a, |s, p| s.contains(p)));
    def!(t, "startsWith", 2, 4, |it, a, n| pat(a, |s, p| s.starts_with(p)));
    def!(t, "endsWith", 2, 4, |it, a, n| pat(a, |s, p| s.ends_with(p)));
    def!(t, "matches", 2, 4, |it, a, n| pat(a, |s, p| s == p));
    def!(t, "count", 2, 2, |it, a, n| {
        let p = a[1].str()?;
        let f = |s: &str| if p.is_empty() { 0.0 } else { s.matches(&p).count() as f64 };
        match &a[0] {
            Value::Num(_) => one(f(&a[0].str()?)),
            v => one(Tensor::new(v.dims(), v.str_list()?.iter().map(|s| f(s)).collect())),
        }
    });
    def!(t, "strsplit" | "split", 1, 4, |it, a, n| {
        let is_str = matches!(a[0], Value::Str(_));
        let s = a[0].str()?;
        let d: Vec<String> = a.get(1).map_or(Ok(vec![" ".into()]), |v| v.str_list())?.iter().map(|x| unescape(x)).collect();
        let mut o = vec![];
        let mut cur = String::new();
        let mut r = &s[..];
        // Runs of whitespace collapse when no delimiter is given.
        while let Some(c) = r.chars().next() {
            match d.iter().filter(|d| !d.is_empty() && r.starts_with(d.as_str())).max_by_key(|d| d.len()) {
                Some(d) => {
                    r = &r[d.len()..];
                    if a.len() == 1 {
                        r = r.trim_start_matches(' ');
                    }
                    o.push(std::mem::take(&mut cur));
                }
                None => {
                    cur.push(c);
                    r = &r[c.len_utf8()..];
                }
            }
        }
        o.push(cur);
        if is_str { one(Arr::col(o)) } else { one(Value::cellstr(&o, false)) }
    });
    def!(t, "splitlines", 1, 1, |it, a, n| {
        let s = a[0].str()?;
        let l: Vec<String> = s.split('\n').map(|x| x.trim_end_matches('\r').to_string()).collect();
        if let Value::Str(_) = a[0] { one(Arr::col(l)) } else { one(Value::cellstr(&l, true)) }
    });
    def!(t, "strjoin" | "join", 1, 2, |it, a, n| {
        let d = a.get(1).map_or(Ok(" ".to_string()), |v| v.str())?;
        let s = a[0].str_list()?.join(&unescape(&d));
        one(as_like(&a[0], &s))
    });
    def!(t, "strtok", 1, 2, |it, a, n| {
        let s: Vec<char> = a[0].str()?.chars().collect();
        let d: Vec<char> = a.get(1).map_or(Ok(" \t\n\x0b\x0c\r\0".to_string()), |v| v.str())?.chars().collect();
        let b = s.iter().position(|c| !d.contains(c)).unwrap_or(s.len());
        let e = s[b..].iter().position(|c| d.contains(c)).map_or(s.len(), |k| b + k);
        Ok(vec![as_like(&a[0], &s[b..e].iter().collect::<String>()), as_like(&a[0], &s[e..].iter().collect::<String>())])
    });
    def!(t, "strjust", 1, 2, |it, a, n| {
        let m = a.get(1).map_or(Ok("right".to_string()), |v| v.str())?;
        one(each(&a[0], &|s| {
            let w = s.chars().count();
            let t = s.trim();
            match m.as_str() { "left" => format!("{t:<w$}"), "center" => format!("{t:^w$}"), _ => format!("{t:>w$}") }
        })?)
    });
    def!(t, "pad", 1, 3, |it, a, n| {
        let l = a[0].str_list()?;
        let w = match a.get(1).and_then(|v| v.scalar().ok()).filter(|_| !a[1].is_text()) {
            Some(w) if (0.0..65536.0).contains(&w) => w as usize,
            Some(_) => return err("Invalid pad length."),
            None => l.iter().map(|s| s.chars().count()).max().unwrap_or(0),
        };
        let left = a.last().and_then(|v| v.str_opt()).as_deref() == Some("left");
        one(each(&a[0], &|s| if left { format!("{s:>w$}") } else { format!("{s:<w$}") })?)
    });
    def!(t, "extractBetween", 3, 3, |it, a, n| {
        let (s, p, q) = (a[0].str()?, a[1].str()?, a[2].str()?);
        let r = s.find(&p).and_then(|i| { let r = &s[i + p.len()..]; r.find(&q).map(|j| r[..j].to_string()) });
        one(match (r, &a[0]) { (Some(r), Value::Str(_)) => Value::string(r), (Some(r), _) => Value::cellstr(&[r], true), _ => Arr::<Value>::new(vec![0, 1], vec![]).into() })
    });
    def!(t, "extractAfter", 2, 2, |it, a, n| {
        if let Some(p) = a[1].str_opt() {
            return one(each(&a[0], &|s| s.find(&p).map_or(String::new(), |i| s[i + p.len()..].into()))?);
        }
        let k = a[1].index_size()?;
        one(each(&a[0], &|s| s.chars().skip(k).collect())?)
    });
    def!(t, "extractBefore", 2, 2, |it, a, n| {
        if let Some(p) = a[1].str_opt() {
            return one(each(&a[0], &|s| s.find(&p).map_or(String::new(), |i| s[..i].into()))?);
        }
        let k = a[1].index_size()?;
        one(each(&a[0], &|s| s.chars().take(k.saturating_sub(1)).collect())?)
    });
    fn cls(v: &Value, f: fn(char) -> bool) -> R<Vec<Value>> {
        match v {
            Value::Num(t) => one(Value::logical(t.dims.clone(), t.re.iter().map(|c| t.class == Class::Char && f(code_char(*c))).collect())),
            Value::Str(_) => one(Value::logical(vec![1, v.str()?.chars().count()], v.str()?.chars().map(f).collect())),
            v => one(Value::logical(v.dims(), vec![false; v.numel()])),
        }
    }
    def!(t, "isspace", 1, 1, |it, a, n| cls(&a[0], char::is_whitespace));
    def!(t, "isletter" | "isalpha", 1, 1, |it, a, n| cls(&a[0], char::is_alphabetic));
    def!(t, "isdigit", 1, 1, |it, a, n| cls(&a[0], |c| c.is_ascii_digit()));
    def!(t, "isupper", 1, 1, |it, a, n| cls(&a[0], char::is_uppercase));
    def!(t, "islower", 1, 1, |it, a, n| cls(&a[0], char::is_lowercase));
    def!(t, "isstrprop", 2, 2, |it, a, n| cls(&a[0], match a[1].str()?.as_str() {
        "alpha" => char::is_alphabetic,
        "digit" => |c| c.is_ascii_digit(),
        "alphanum" => char::is_alphanumeric,
        "upper" => char::is_uppercase,
        "lower" => char::is_lowercase,
        "wspace" => char::is_whitespace,
        "punct" => |c| c.is_ascii_punctuation(),
        p => return err(format!("Unknown category '{p}'.")),
    }));
    def!(t, "isStringScalar", 1, 1, |it, a, n| one(matches!(&a[0], Value::Str(s) if s.data.len() == 1)));
    def!(t, "dec2bin", 1, 2, |it, a, n| dec2(&a, 2, 1));
    def!(t, "dec2hex", 1, 2, |it, a, n| dec2(&a, 16, 1));
    def!(t, "dec2base", 2, 3, |it, a, n| {
        let b = a[1].index_size()?;
        if !(2..=36).contains(&b) {
            return err("Base must be an integer between 2 and 36.");
        }
        dec2(&a, b as u64, 2)
    });
    def!(t, "bin2dec", 1, 1, |it, a, n| from_base(&a[0], 2));
    def!(t, "hex2dec", 1, 1, |it, a, n| from_base(&a[0], 16));
    def!(t, "base2dec", 2, 2, |it, a, n| {
        let b = a[1].index_size()?;
        if !(2..=36).contains(&b) {
            return err("Base must be an integer between 2 and 36.");
        }
        from_base(&a[0], b as u32)
    });
    def!(t, "regexp", 2, 12, |it, a, n| regexp(&mut a, n, false));
    def!(t, "regexpi", 2, 12, |it, a, n| regexp(&mut a, n, true));
    def!(t, "regexprep", 3, 6, |it, a, n| {
        let once = take_flag(&mut a, "once");
        let ic = take_flag(&mut a, "ignorecase");
        let (p, r) = (a[1].str_list()?, a[2].str_list()?);
        if r.len() != 1 && r.len() != p.len() {
            return err("The number of replacements must match the number of expressions.");
        }
        let mut v = a[0].clone();
        for (i, p) in p.iter().enumerate() {
            let re = Regex::new(p, ic)?;
            let r = &r[if r.len() == 1 { 0 } else { i }];
            v = each(&v, &|s| regexprep(s, &re, r, once))?;
        }
        one(v)
    });
    def!(t, "regexptranslate", 2, 2, |it, a, n| one(&*a[1].str()?.chars().flat_map(|c| if ".*+?()[]{}^$|\\".contains(c) { vec!['\\', c] } else { vec![c] }).collect::<String>()));
    def!(t, "validatestring", 2, 5, |it, a, n| {
        let s = a[0].str()?.to_lowercase();
        let o = a[1].str_list()?;
        match o.iter().find(|x| x.to_lowercase() == s).or_else(|| o.iter().find(|x| x.to_lowercase().starts_with(&s))) {
            Some(m) => one(m.as_str()),
            None => err_id("MATLAB:unrecognizedStringChoice", format!("Expected input to match one of these values:\n\n'{}'\n\nThe input, '{}', did not match any of the valid values.", o.join("', '"), a[0].str()?)),
        }
    });
}
