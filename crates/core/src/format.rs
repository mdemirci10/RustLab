//! Command-window display, printf-style formatting and number/text conversion.
use crate::value::*;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Style {
    Short,
    Long,
    ShortG,
    LongG,
    ShortE,
    LongE,
    Bank,
    Rat,
}
#[derive(Clone)]
pub struct Format {
    pub style: Style,
    pub compact: bool,
    pub width: usize,
}
impl Default for Format {
    fn default() -> Self {
        Format { style: Style::Short, compact: false, width: 80 }
    }
}

// ---- C-style number formatting ----

fn exp_form(x: f64, prec: usize) -> String {
    if !x.is_finite() {
        return nonfinite(x);
    }
    let s = format!("{x:.prec$e}");
    let (m, e) = s.split_once('e').unwrap();
    let e: i32 = e.parse().unwrap();
    format!("{m}e{}{:02}", if e < 0 { '-' } else { '+' }, e.abs())
}
/// `%.{prec}g`
pub fn g(x: f64, prec: usize) -> String {
    g_alt(x, prec, false)
}
fn g_alt(x: f64, prec: usize, alt: bool) -> String {
    if !x.is_finite() {
        return nonfinite(x);
    }
    if x == 0.0 {
        return "0".into();
    }
    let p = prec.max(1);
    let e: i32 = format!("{:.*e}", p - 1, x).split_once('e').unwrap().1.parse().unwrap();
    let trim = |s: String| if !alt && s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if e < -4 || e >= p as i32 {
        let s = exp_form(x, p - 1);
        let (m, e) = s.split_once('e').unwrap();
        format!("{}e{e}", trim(m.to_string()))
    } else {
        trim(format!("{:.*}", (p as i32 - 1 - e).max(0) as usize, x))
    }
}
fn nonfinite(x: f64) -> String {
    if x.is_nan() { "NaN" } else if x > 0.0 { "Inf" } else { "-Inf" }.into()
}

#[derive(Clone, Debug)]
pub enum Arg {
    Num(f64),
    Text(String),
    /// An element of a string array, which numeric conversions print whole.
    Str(String),
}

/// Flatten call arguments the way sprintf consumes them.
pub fn flatten_args(args: &[Value]) -> R<Vec<Arg>> {
    let mut out = vec![];
    for a in args {
        match a {
            Value::Num(t) if t.class == Class::Char => out.push(Arg::Text(t.text())),
            Value::Num(t) => out.extend(t.re.iter().map(|x| Arg::Num(*x))),
            Value::Str(s) => out.extend(s.data.iter().map(|x| Arg::Str(x.clone()))),
            Value::Cell(_) => return err("Function is not defined for 'cell' inputs."),
            v => return err(format!("Function is not defined for '{}' inputs.", v.class_name())),
        }
    }
    Ok(out)
}

pub fn unescape(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '\\' || i + 1 >= c.len() {
            o.push(c[i]);
            i += 1;
            continue;
        }
        i += 1;
        match c[i] {
            'n' => o.push('\n'),
            't' => o.push('\t'),
            'r' => o.push('\r'),
            'a' => o.push('\x07'),
            'b' => o.push('\x08'),
            'f' => o.push('\x0c'),
            'v' => o.push('\x0b'),
            '\\' => o.push('\\'),
            '\'' => o.push('\''),
            '"' => o.push('"'),
            'x' => {
                let h: String = c[i + 1..].iter().take_while(|x| x.is_ascii_hexdigit()).take(4).collect();
                i += h.len();
                o.push(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).unwrap_or('?'));
            }
            d if d.is_digit(8) => {
                let h: String = c[i..].iter().take_while(|x| x.is_digit(8)).take(3).collect();
                i += h.len() - 1;
                o.push(u32::from_str_radix(&h, 8).ok().and_then(char::from_u32).unwrap_or('?'));
            }
            x => {
                o.push('\\');
                o.push(x);
            }
        }
        i += 1;
    }
    o
}

enum Piece {
    Lit(String),
    Conv { flags: String, width: Option<Option<usize>>, prec: Option<Option<usize>>, conv: char },
}
fn pieces(f: &str) -> Vec<Piece> {
    let c: Vec<char> = f.chars().collect();
    let mut out = vec![];
    let mut lit = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '%' {
            lit.push(c[i]);
            i += 1;
            continue;
        }
        if c.get(i + 1) == Some(&'%') {
            lit.push('%');
            i += 2;
            continue;
        }
        let mut j = i + 1;
        let mut flags = String::new();
        while j < c.len() && "-+ 0#".contains(c[j]) {
            flags.push(c[j]);
            j += 1;
        }
        let num = |j: &mut usize| -> Option<Option<usize>> {
            if c.get(*j) == Some(&'*') {
                *j += 1;
                return Some(None);
            }
            let s: String = c[*j..].iter().take_while(|x| x.is_ascii_digit()).collect();
            *j += s.len();
            s.parse().ok().map(Some)
        };
        let width = num(&mut j);
        let mut prec = None;
        if c.get(j) == Some(&'.') {
            j += 1;
            prec = Some(num(&mut j).unwrap_or(Some(0)));
        }
        while j < c.len() && matches!(c[j], 'l' | 'h' | 't') {
            j += 1;
        }
        match c.get(j) {
            Some(k) if "diuoxXfFeEgGcs".contains(*k) => {
                if !lit.is_empty() {
                    out.push(Piece::Lit(std::mem::take(&mut lit)));
                }
                out.push(Piece::Conv { flags, width, prec, conv: *k });
                i = j + 1;
            }
            _ => {
                lit.push('%');
                i += 1;
            }
        }
    }
    if !lit.is_empty() {
        out.push(Piece::Lit(lit));
    }
    out
}
fn pad(s: String, w: usize, flags: &str, numeric: bool) -> String {
    let n = s.chars().count();
    if n >= w {
        return s;
    }
    let k = w - n;
    if flags.contains('-') {
        s + &" ".repeat(k)
    } else if flags.contains('0') && numeric {
        let (sign, rest) = if s.starts_with(['-', '+', ' ']) { s.split_at(1) } else { ("", &s[..]) };
        format!("{sign}{}{rest}", "0".repeat(k))
    } else {
        " ".repeat(k) + &s
    }
}
fn conv_num(x: f64, flags: &str, w: usize, prec: Option<usize>, conv: char) -> String {
    if !x.is_finite() {
        let s = nonfinite(x);
        let s = if x > 0.0 && flags.contains('+') { format!("+{s}") } else { s };
        return pad(s, w, &flags.replace('0', ""), false);
    }
    let alt = flags.contains('#');
    let mut s = match conv {
        'd' | 'i' | 'u' => {
            if x.fract() != 0.0 {
                exp_form(x, prec.unwrap_or(6))
            } else {
                let s = format!("{x:.0}");
                if s == "-0" { "0".into() } else { s }
            }
        }
        'x' if x.fract() == 0.0 && x >= 0.0 => format!("{:x}", x as u64),
        'X' if x.fract() == 0.0 && x >= 0.0 => format!("{:X}", x as u64),
        'o' if x.fract() == 0.0 && x >= 0.0 => format!("{:o}", x as u64),
        'e' => exp_form(x, prec.unwrap_or(6)),
        'E' => exp_form(x, prec.unwrap_or(6)).to_uppercase(),
        'g' => g_alt(x, prec.unwrap_or(6), alt),
        'G' => g_alt(x, prec.unwrap_or(6), alt).to_uppercase(),
        'f' | 'F' => format!("{:.*}", prec.unwrap_or(6), x),
        _ => exp_form(x, prec.unwrap_or(6)),
    };
    if !s.starts_with('-') {
        if flags.contains('+') {
            s.insert(0, '+');
        } else if flags.contains(' ') {
            s.insert(0, ' ');
        }
    }
    pad(s, w, flags, true)
}

/// MATLAB sprintf: the format is reused until all arguments are consumed.
pub fn sprintf(f: &str, args: &[Arg]) -> String {
    let ps = pieces(f);
    let nconv = ps.iter().filter(|p| matches!(p, Piece::Conv { .. })).count();
    let mut q: std::collections::VecDeque<Arg> = args.iter().cloned().collect();
    let had = !q.is_empty();
    let mut out = String::new();
    loop {
        for p in &ps {
            match p {
                Piece::Lit(s) => out.push_str(s),
                Piece::Conv { flags, width, prec, conv } => {
                    let mut flags = flags.clone();
                    let mut star = |q: &mut std::collections::VecDeque<Arg>, v: &Option<Option<usize>>| match v {
                        Some(None) => match q.pop_front() {
                            Some(Arg::Num(x)) => {
                                if x < 0.0 {
                                    flags.push('-');
                                }
                                Some(x.abs() as usize)
                            }
                            _ => None,
                        },
                        Some(v) => *v,
                        None => None,
                    };
                    let w = star(&mut q, width).unwrap_or(0).min(10_000);
                    let pr = star(&mut q, prec).map(|p| p.min(1000));
                    let Some(a) = q.pop_front() else {
                        if had {
                            return out;
                        }
                        out.push_str(&" ".repeat(w));
                        continue;
                    };
                    match (a, conv) {
                        (Arg::Text(s) | Arg::Str(s), 'c') => {
                            let mut it = s.chars();
                            if let Some(ch) = it.next() {
                                out.push_str(&pad(ch.to_string(), w, &flags, false));
                            }
                            let rest: String = it.collect();
                            if !rest.is_empty() {
                                q.push_front(Arg::Text(rest));
                            }
                        }
                        (Arg::Text(s) | Arg::Str(s), 's') => {
                            let s = match pr {
                                Some(p) => s.chars().take(p).collect(),
                                None => s,
                            };
                            out.push_str(&pad(s, w, &flags, false));
                        }
                        (Arg::Str(s), _) => out.push_str(&pad(s, w, &flags, false)),
                        // Characters given to a numeric conversion print their codes.
                        (Arg::Text(s), _) => {
                            let mut it = s.chars();
                            if let Some(ch) = it.next() {
                                out.push_str(&conv_num(ch as u32 as f64, &flags, w, pr, *conv));
                            }
                            for ch in it.rev() {
                                q.push_front(Arg::Num(ch as u32 as f64));
                            }
                        }
                        (Arg::Num(x), 's' | 'c') => {
                            let s = if x.fract() == 0.0 && (0.0..1114112.0).contains(&x) { code_char(x).to_string() } else if x.fract() == 0.0 { format!("{x:.0}") } else { exp_form(x, 6) };
                            out.push_str(&pad(s, w, &flags, false));
                        }
                        (Arg::Num(x), c) => out.push_str(&conv_num(x, &flags, w, pr, *c)),
                    }
                }
            }
        }
        if q.is_empty() || nconv == 0 {
            return out;
        }
    }
}

// ---- conversions ----

/// Text of one element as produced by `num2str` / `string`.
pub fn num_to_string(t: &Tensor, i: usize) -> String {
    if t.class == Class::Logical {
        return if t.re[i] != 0.0 { "true" } else { "false" }.into();
    }
    let r = num2str(t.re[i]);
    match &t.im {
        Some(im) => format!("{r}{}{}i", if im[i] < 0.0 { "-" } else { "+" }, num2str(im[i].abs())),
        None => r,
    }
}
pub fn num2str(x: f64) -> String {
    if x.fract() == 0.0 {
        return if x == 0.0 { "0".into() } else { format!("{x:.0}") };
    }
    if !x.is_finite() {
        return nonfinite(x);
    }
    let d = (x.abs().log10().floor() + 5.0).clamp(5.0, 16.0) as usize;
    g(x, d)
}
pub fn int_text(x: f64, class: Class) -> String {
    match class {
        Class::Int64 => format!("{}", x as i64),
        Class::UInt64 => format!("{}", x as u64),
        _ => format!("{x:.0}"),
    }
}
pub fn func_text(v: &Value) -> String {
    match v {
        Value::Func(f) => match &**f {
            FuncValue::Named(n, _) => format!("@{n}"),
            FuncValue::Anon { params, body, .. } => format!("@({}){}", params.join(","), body.text()),
        },
        _ => String::new(),
    }
}
fn rat(x: f64) -> String {
    if x.fract() == 0.0 || !x.is_finite() {
        return num2str(x);
    }
    let (n, d) = crate::builtins::rational(x, x.abs().max(1e-300) * 1e-6 * 5.0);
    if d == 1.0 { format!("{n:.0}") } else { format!("{n:.0}/{d:.0}") }
}

// ---- display ----

/// One number outside of any matrix, without padding.
fn scalar_text(x: f64, class: Class, st: Style) -> String {
    if class.is_int() {
        return int_text(x, class);
    }
    if matches!(class, Class::Logical | Class::Char) {
        return format!("{x:.0}");
    }
    if !x.is_finite() {
        return nonfinite(x);
    }
    let (sd, ld) = (4, if class == Class::Single { 7 } else { 15 });
    match st {
        Style::Rat => return rat(x),
        Style::Bank => return format!("{x:.2}"),
        _ => {}
    }
    if x.fract() == 0.0 && x.abs() < 1e9 && !matches!(st, Style::ShortE | Style::LongE) {
        return format!("{:.0}", x + 0.0).replace("-0", if x == 0.0 { "0" } else { "-0" });
    }
    let a = x.abs();
    match st {
        Style::ShortG => g(x, 5),
        Style::LongG => g(x, ld),
        Style::ShortE => exp_form(x, sd),
        Style::LongE => exp_form(x, ld),
        Style::Long if (1e-3..100.0).contains(&a) => {
            // 16 significant digits, as MATLAB prints them.
            let int_digits = if a >= 10.0 { 1 } else { 0 };
            format!("{:.*}", ld - int_digits, x)
        }
        Style::Long => exp_form(x, ld),
        _ if (1e-3..1000.0).contains(&a) => format!("{x:.sd$}"),
        _ => exp_form(x, sd),
    }
}

struct Grid {
    scale: Option<i32>,
    cells: Vec<String>,
    width: usize,
}

fn real_grid(t: &Tensor, st: Style) -> Grid {
    let n = t.re.len();
    let fin = || t.re.iter().copied().filter(|x| x.is_finite());
    let widest = |c: &[String]| c.iter().map(|s| s.chars().count()).max().unwrap_or(0);
    if t.class.is_int() {
        let cells: Vec<String> = t.re.iter().map(|x| int_text(*x, t.class)).collect();
        let w = widest(&cells) + 3;
        return Grid { scale: None, cells, width: w };
    }
    if t.class == Class::Logical || t.class == Class::Char {
        let cells: Vec<String> = t.re.iter().map(|x| format!("{x:.0}")).collect();
        let w = if t.class == Class::Logical { 4 } else { widest(&cells) + 3 };
        return Grid { scale: None, cells, width: w };
    }
    let max = fin().fold(0.0f64, |m, x| m.max(x.abs()));
    let ints = fin().all(|x| x.fract() == 0.0);
    if !matches!(st, Style::Short | Style::Long) || (n == 1 && (!ints || max >= 1e9)) {
        let cells: Vec<String> = t.re.iter().map(|x| scalar_text(*x, t.class, st)).collect();
        let w = match st {
            Style::ShortG | Style::Rat => widest(&cells).max(10) + 3,
            Style::LongG => widest(&cells).max(22) + 4,
            // A minus sign eats into the padding instead of widening the field.
            Style::Short if (1e-3..1000.0).contains(&max) => 10,
            _ => cells.iter().map(|s| s.trim_start_matches('-').len()).max().unwrap_or(0) + 3,
        };
        return Grid { scale: None, cells, width: w };
    }
    if ints && max < 1e9 {
        let cells: Vec<String> = t.re.iter().map(|x| if x.is_finite() { format!("{:.0}", if *x == 0.0 { 0.0 } else { *x }) } else { nonfinite(*x) }).collect();
        return Grid { scale: None, cells, width: if max < 1000.0 { 6 } else { 12 } };
    }
    let dec = if st == Style::Short { 4 } else if t.class == Class::Single { 7 } else { 15 };
    let hi = if st == Style::Short { 1000.0 } else { 100.0 };
    let scale = if max >= hi {
        Some(max.log10().floor() as i32)
    } else if max < 1e-3 && max > 0.0 {
        Some(max.log10().floor() as i32 + 1)
    } else {
        None
    };
    let f = scale.map_or(1.0, |e| 10f64.powi(e));
    let cells: Vec<String> = t.re.iter().map(|x| if *x == 0.0 { "0".into() } else if x.is_finite() { format!("{:.dec$}", x / f) } else { nonfinite(*x) }).collect();
    let w = (if dec == 4 { 10 } else { dec + 5 }).max(widest(&cells) + 1);
    Grid { scale, cells, width: w }
}

fn complex_grid(t: &Tensor, st: Style) -> Grid {
    let im = t.im.as_ref().unwrap();
    let max = t.re.iter().chain(im).filter(|x| x.is_finite()).fold(0.0f64, |m, x| m.max(x.abs()));
    let dec = if matches!(st, Style::Long | Style::LongE | Style::LongG) { 15 } else { 4 };
    let scale = if max >= 100.0 || (max < 1e-3 && max > 0.0) { Some(max.log10().floor() as i32 + (max < 1e-3) as i32) } else { None };
    let f = scale.map_or(1.0, |e| 10f64.powi(e));
    let one = |x: f64| if x.is_finite() { format!("{:.dec$}", x / f) } else { nonfinite(x) };
    let re: Vec<String> = t.re.iter().map(|x| one(*x)).collect();
    let ims: Vec<String> = im.iter().map(|x| one(x.abs())).collect();
    // Fields are wide enough for two integer digits, as in `0.0000 +10.0000i`.
    let iw = ims.iter().map(|s| s.len()).max().unwrap_or(0).max(dec + 3);
    let rw = re.iter().map(|s| s.len()).max().unwrap_or(0);
    let cells: Vec<String> = (0..re.len()).map(|i| format!("{:>rw$} {}{:>iw$}i", re[i], if im[i] < 0.0 || (im[i] == 0.0 && im[i].is_sign_negative()) { '-' } else { '+' }, ims[i])).collect();
    Grid { scale, cells, width: (rw + 1).max(dec + 5) + iw + 3 }
}

/// Rows of a 2-D page, split into column blocks that fit the window.
fn grid_text(t: &Tensor, f: &Format) -> String {
    let (r, c) = (t.rows(), t.cols());
    let gr = if t.im.is_some() { complex_grid(t, f.style) } else { real_grid(t, f.style) };
    let mut o = String::new();
    let nl = if f.compact { "" } else { "\n" };
    if let Some(e) = gr.scale {
        let _ = write!(o, "   1.0e{}{:02} *\n{nl}", if e < 0 { '-' } else { '+' }, e.abs());
    }
    let per = (f.width / gr.width).max(1);
    let mut s = 0;
    while s < c {
        let e = (s + per).min(c);
        if c > per {
            if e - s == 1 {
                let _ = write!(o, "  Column {}\n{nl}", s + 1);
            } else {
                let _ = write!(o, "  Columns {} through {}\n{nl}", s + 1, e);
            }
        }
        for i in 0..r {
            for j in s..e {
                let x = &gr.cells[i + j * r];
                let _ = write!(o, "{}{x}", " ".repeat(gr.width.saturating_sub(x.chars().count())));
            }
            o.push('\n');
        }
        s = e;
        if s < c {
            o.push_str(nl);
        }
    }
    o
}

fn char_rows(t: &Tensor) -> Vec<String> {
    (0..t.rows()).map(|r| t.row_text(r)).collect()
}

/// Compact text of a value inside a cell array or struct listing.
pub fn brief(v: &Value, in_cell: bool) -> String {
    let size = |v: &Value| format!("{} {}", dims_str(&v.dims(), "×"), v.class_name());
    match v {
        Value::Num(t) if t.class == Class::Char => {
            if t.re.is_empty() && t.dims == [0, 0] {
                return if in_cell { "0×0 char".into() } else { "''".into() };
            }
            if t.dims[0] == 1 && t.dims.len() == 2 { format!("'{}'", t.text()) } else { size(v) }
        }
        Value::Num(t) => {
            if t.re.is_empty() {
                return if !in_cell && t.dims == [0, 0] { "[]".into() } else { size(v) };
            }
            if t.dims.len() == 2 && t.dims[0] == 1 && t.re.len() <= 10 {
                let mut one = (0..t.re.len())
                    .map(|i| match &t.im {
                        None => scalar_text(t.re[i], t.class, Style::Short),
                        Some(im) => format!("{:.4} {} {:.4}i", t.re[i], if im[i] < 0.0 { '-' } else { '+' }, im[i].abs()),
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                if in_cell || t.re.len() > 1 {
                    one = format!("[{one}]");
                }
                return one;
            }
            size(v)
        }
        Value::Str(s) if s.data.len() == 1 => if in_cell { format!("[\"{}\"]", s.data[0]) } else { format!("\"{}\"", s.data[0]) },
        Value::Func(_) => func_text(v),
        Value::Sym(s) if s.data.len() == 1 => crate::sym::text(&s.data[0]),
        Value::Sparse(s) => format!("{}×{} sparse double", s.m, s.n),
        Value::Obj(o) if o.enum_names().is_some_and(|n| n.len() == 1) => o.enum_names().unwrap()[0].to_string(),
        Value::Obj(o) => match crate::builtins::dates::object_brief(o) {
            Some(s) => if in_cell { format!("[{s}]") } else { s },
            None => size(v),
        },
        v => size(v),
    }
}
fn brief_boxed(v: &Value) -> String {
    let s = brief(v, false);
    match v {
        Value::Cell(_) => format!("{{{s}}}"),
        Value::Num(_) | Value::Struct(_) | Value::Str(_) | Value::Map(_) | Value::Obj(_) | Value::Sparse(_) if s.contains('×') && !s.starts_with(['\'', '"']) => format!("[{s}]"),
        _ => s,
    }
}

fn header(v: &Value) -> String {
    let d = v.dims();
    let c = v.class_name();
    let ds = dims_str(&d, "×");
    if v.numel() == 0 {
        return match v {
            Value::Num(_) | Value::Func(_) if d.len() == 2 && c != "char" && c != "logical" => {
                let kind = if d == [0, 0] { "" } else if d[0] == 1 { " row vector" } else if d[1] == 1 { " column vector" } else { " matrix" };
                format!("  {ds} empty {c}{kind}")
            }
            _ => format!("  {ds} empty {c} array"),
        };
    }
    let kind = match v {
        Value::Num(t) if !matches!(t.class, Class::Logical | Class::Char) && d.len() == 2 => {
            if d[0] == 1 { "row vector" } else if d[1] == 1 { "column vector" } else { "matrix" }
        }
        _ => "array",
    };
    format!("  {ds} {c} {kind}")
}

pub fn struct_fields(s: &StructArr) -> String {
    let w = s.keys.iter().map(|k| k.chars().count()).max().unwrap_or(0);
    let mut o = String::new();
    if let Some(e) = s.elems.data.first() {
        for (k, v) in s.keys.iter().zip(e) {
            let _ = writeln!(o, "    {k:>w$}: {}", brief_boxed(v));
        }
    }
    o
}
fn sym_rows(s: &Arr<crate::sym::S>) -> Vec<String> {
    let t: Vec<String> = s.data.iter().map(crate::sym::text).collect();
    if t.len() == 1 {
        return t;
    }
    let (r, c) = (s.dims[0], s.dims[1..].iter().product::<usize>());
    let w: Vec<usize> = (0..c).map(|j| (0..r).map(|i| t[i + j * r].chars().count()).max().unwrap_or(0)).collect();
    if c == 1 {
        return t.iter().map(|t| format!("{t:>0$}", w[0])).collect();
    }
    (0..r).map(|i| format!("[{}]", (0..c).map(|j| format!("{:>1$}", t[i + j * r], w[j])).collect::<Vec<_>>().join(", "))).collect()
}
fn text_table(dims: &[usize], cells: Vec<String>) -> String {
    let (r, c) = (dims[0], dims[1..].iter().product::<usize>());
    let ws: Vec<usize> = (0..c).map(|j| (0..r).map(|i| cells[i + j * r].chars().count()).max().unwrap_or(0)).collect();
    let mut o = String::new();
    for i in 0..r {
        let mut l = String::new();
        for j in 0..c {
            let x = &cells[i + j * r];
            let fill = " ".repeat(ws[j] - x.chars().count());
            // Cell contents are padded inside the braces, numbers inside their brackets.
            let _ = if let Some(t) = x.strip_prefix("{[") {
                write!(l, "    {{[{fill}{t}")
            } else if x.starts_with('{') && x.len() > 1 {
                write!(l, "    {}{fill}}}", &x[..x.len() - 1])
            } else {
                write!(l, "    {x}{fill}")
            };
        }
        o.push_str(l.trim_end());
        o.push('\n');
    }
    o
}

/// Body lines of a value, shared by `disp` and automatic display.
fn body(v: &Value, f: &Format) -> String {
    match v {
        Value::Num(t) if t.class == Class::Char => char_rows(t).iter().map(|l| format!("    '{l}'\n")).collect(),
        Value::Num(t) => grid_text(t, f),
        Value::Str(s) => {
            let q: Vec<String> = s.data.iter().map(|x| if x == "<missing>" { x.clone() } else { format!("\"{x}\"") }).collect();
            text_table(&s.dims, q)
        }
        Value::Cell(c) => text_table(&c.dims, c.data.iter().map(|x| format!("{{{}}}", brief(x, true))).collect()),
        Value::Struct(s) => {
            if s.elems.data.len() == 1 {
                struct_fields(s)
            } else {
                s.keys.iter().map(|k| format!("    {k}\n")).collect()
            }
        }
        Value::Func(_) => format!("    {}\n", func_text(v)),
        Value::Map(m) => {
            let m = m.borrow();
            format!("        Count: {}\n      KeyType: {}\n    ValueType: {}\n", m.map.len(), m.key_type, m.value_type)
        }
        Value::Sparse(s) => crate::sparse::text(s),
        Value::Obj(_) => format!("  {}\n", brief(v, true)),
        Value::Sym(s) => sym_rows(s).iter().map(|l| format!("{l}\n")).collect(),
    }
}

/// Text printed for `name = value` without a trailing semicolon.
pub fn display(name: &str, v: &Value, f: &Format) -> String {
    let nl = if f.compact { "" } else { "\n" };
    let d = v.dims();
    if d.len() > 2 && v.numel() > 0 && matches!(v, Value::Num(_) | Value::Cell(_) | Value::Str(_)) {
        let page: usize = d[0] * d[1];
        let mut o = String::new();
        if !matches!(v, Value::Num(t) if t.class == Class::Double) {
            let _ = write!(o, "{nl}{name} = \n{nl}{}\n", header(v));
        }
        for p in 0..v.numel() / page {
            let mut k = p;
            let ix: Vec<String> = d[2..].iter().map(|n| { let i = k % n; k /= n; (i + 1).to_string() }).collect();
            let sub = crate::index::take(v, &(p * page..(p + 1) * page).collect::<Vec<_>>(), vec![d[0], d[1]]);
            let _ = write!(o, "{nl}{name}(:,:,{}) =\n{nl}{}{nl}", ix.join(","), body(&sub, f));
        }
        return o;
    }
    let head = format!("{nl}{name} =\n{nl}");
    match v {
        _ if v.numel() == 0 && !matches!(v, Value::Map(_)) => match v {
            Value::Num(t) if t.class == Class::Double && t.dims == [0, 0] => format!("{head}     []\n{nl}"),
            Value::Struct(s) => format!("{head}{} with fields:\n{nl}{}{nl}", header(v), body(v, f)).replace(" with fields:", if s.keys.is_empty() { " with no fields." } else { " with fields:" }),
            _ => format!("{head}{}\n{nl}", header(v)),
        },
        Value::Num(t) if t.class == Class::Double => format!("{head}{}{nl}", body(v, f)),
        Value::Num(t) if t.class == Class::Char => {
            if t.rows() == 1 { format!("{head}{}\n{nl}", body(v, f).trim_end_matches('\n').replace('\n', "↵")) } else { format!("{head}{}\n{nl}{}{nl}", header(v), body(v, f)) }
        }
        Value::Num(t) if t.is_scalar() => format!("{head}  {}\n{nl}{}{nl}", t.class.name(), body(v, f)),
        Value::Str(s) if s.data.len() == 1 => format!("{head}{}{nl}", body(v, f)),
        Value::Num(_) | Value::Str(_) | Value::Cell(_) => format!("{head}{}\n{nl}{}{nl}", header(v), body(v, f)),
        Value::Struct(s) if s.elems.data.len() == 1 => {
            let h = match s.cls {
                Some(c) => format!("  {c} with properties:"),
                None if s.keys.is_empty() => "  struct with no fields.".into(),
                None => "  struct with fields:".into(),
            };
            format!("{head}{h}\n{nl}{}{nl}", body(v, f))
        }
        Value::Struct(_) => format!("{head}{} with fields:\n{nl}{}{nl}", header(v), body(v, f)),
        Value::Func(_) => format!("{head}  function_handle with value:\n{nl}{}{nl}", body(v, f)),
        Value::Map(_) => format!("{head}  Map with properties:\n{nl}{}{nl}", body(v, f)),
        Value::Sym(s) => format!("{nl}{} =\n{nl}{}{nl}", crate::sym::display_name(name, s), body(v, f)),
        Value::Sparse(_) | Value::Obj(_) => format!("{head}{}{nl}", body(v, f)),
    }
}

/// Text printed by `disp`.
pub fn disp(v: &Value, f: &Format) -> String {
    match v {
        Value::Num(t) if t.class == Class::Char => {
            if t.re.is_empty() {
                return "\n".into();
            }
            char_rows(t).join("\n") + "\n"
        }
        Value::Str(s) if s.data.len() == 1 => format!("{}\n", s.data[0]),
        Value::Num(t) if t.re.is_empty() => if t.dims == [0, 0] { String::new() } else { format!("{}\n", header(v)) },
        v if v.numel() == 0 && !matches!(v, Value::Map(_)) => format!("{}\n", header(v)),
        Value::Struct(s) if s.elems.data.len() != 1 => format!("{} with fields:\n\n{}", header(v), body(v, f)),
        v => {
            let d = v.dims();
            if d.len() > 2 && matches!(v, Value::Num(_)) {
                return display("", v, f);
            }
            body(v, f)
        }
    }
}

/// One-line summary for the workspace browser.
pub fn summary(v: &Value) -> String {
    let s = brief_boxed(v);
    if s.chars().count() > 60 { s.chars().take(57).collect::<String>() + "..." } else { s }
}
