//! JSON, raw byte conversion and a few functions that inspect the caller.
use super::*;
use crate::index;

fn json(v: &Value, o: &mut String) -> R<()> {
    let quote = |s: &str, o: &mut String| {
        o.push('"');
        for c in s.chars() {
            match c {
                '"' => o.push_str("\\\""),
                '\\' => o.push_str("\\\\"),
                '\n' => o.push_str("\\n"),
                '\r' => o.push_str("\\r"),
                '\t' => o.push_str("\\t"),
                c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
                c => o.push(c),
            }
        }
        o.push('"');
    };
    let list = |n: usize, o: &mut String, f: &mut dyn FnMut(usize, &mut String) -> R<()>| -> R<()> {
        o.push('[');
        for i in 0..n {
            if i > 0 {
                o.push(',');
            }
            f(i, o)?;
        }
        o.push(']');
        Ok(())
    };
    if let Some(s) = v.str_opt() {
        quote(&s, o);
        return Ok(());
    }
    match v {
        Value::Num(t) => {
            let atom = |i: usize, o: &mut String| -> R<()> {
                let x = t.re[i];
                o.push_str(&if t.class == Class::Logical { (x != 0.0).to_string() } else if x.is_finite() { crate::format::g(x, 15) } else { "null".into() });
                Ok(())
            };
            if t.re.len() == 1 {
                atom(0, o)
            } else if t.is_vector() || t.re.is_empty() {
                list(t.re.len(), o, &mut |i, o| atom(i, o))
            } else {
                let (r, c) = (t.rows(), t.cols());
                list(r, o, &mut |i, o| list(c, o, &mut |j, o| atom(i + j * r, o)))
            }
        }
        Value::Cell(c) => list(c.data.len(), o, &mut |i, o| json(&c.data[i], o)),
        Value::Str(_) => {
            let s = v.str_list()?;
            list(s.len(), o, &mut |i, o| {
                quote(&s[i], o);
                Ok(())
            })
        }
        Value::Struct(s) => {
            let one = |i: usize, o: &mut String| -> R<()> {
                o.push('{');
                for (k, n) in s.keys.iter().enumerate() {
                    if k > 0 {
                        o.push(',');
                    }
                    quote(n, o);
                    o.push(':');
                    json(&s.elems.data[i][k], o)?;
                }
                o.push('}');
                Ok(())
            };
            if s.elems.data.len() == 1 { one(0, o) } else { list(s.elems.data.len(), o, &mut |i, o| one(i, o)) }
        }
        _ => err("Unable to encode objects of this class as JSON-formatted text."),
    }
}

struct Json<'a> {
    s: &'a [u8],
    i: usize,
}
impl Json<'_> {
    fn fail<T>(&self) -> R<T> {
        err_id("MATLAB:json:ExpectedValue", format!("JSON syntax error at character {}.", self.i + 1))
    }
    fn peek(&mut self) -> u8 {
        while self.i < self.s.len() && self.s[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn eat(&mut self, c: u8) -> bool {
        let r = self.peek() == c;
        self.i += r as usize;
        r
    }
    fn hex(&mut self) -> R<u32> {
        let h = self.s.get(self.i..self.i + 4).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u32::from_str_radix(h, 16).ok());
        self.i += 4;
        h.map_or_else(|| self.fail(), Ok)
    }
    fn string(&mut self) -> R<String> {
        if !self.eat(b'"') {
            return self.fail();
        }
        let mut o = vec![];
        loop {
            let Some(&c) = self.s.get(self.i) else { return self.fail() };
            self.i += 1;
            match c {
                b'"' => return Ok(String::from_utf8_lossy(&o).into_owned()),
                b'\\' => {
                    let e = self.s.get(self.i).copied().unwrap_or(0);
                    self.i += 1;
                    match e {
                        b'n' => o.push(b'\n'),
                        b't' => o.push(b'\t'),
                        b'r' => o.push(b'\r'),
                        b'b' => o.push(8),
                        b'f' => o.push(12),
                        b'u' => {
                            let mut u = self.hex()?;
                            if (0xd800..0xdc00).contains(&u) && self.s[self.i.min(self.s.len())..].starts_with(b"\\u") {
                                self.i += 2;
                                let l = self.hex()?;
                                u = 0x10000 + ((u - 0xd800) << 10) + (l.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            o.extend(char::from_u32(u).unwrap_or('\u{fffd}').to_string().bytes());
                        }
                        b'"' | b'\\' | b'/' => o.push(e),
                        _ => return self.fail(),
                    }
                }
                c => o.push(c),
            }
        }
    }
    fn value(&mut self, depth: usize) -> R<Value> {
        if depth > 200 {
            return err("JSON text is nested too deeply.");
        }
        match self.peek() {
            b'"' => Ok(self.string()?.as_str().into()),
            b'{' => {
                self.i += 1;
                let (mut k, mut v): (Vec<std::rc::Rc<str>>, Vec<Value>) = (vec![], vec![]);
                while !self.eat(b'}') {
                    if !k.is_empty() && !self.eat(b',') {
                        return self.fail();
                    }
                    self.peek();
                    let mut n: String = self.string()?.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
                    if !n.starts_with(|c: char| c.is_ascii_alphabetic()) {
                        n.insert(0, 'x');
                    }
                    if !self.eat(b':') {
                        return self.fail();
                    }
                    let x = self.value(depth + 1)?;
                    match k.iter().position(|p| **p == *n) {
                        Some(i) => v[i] = x,
                        None => {
                            k.push(n.as_str().into());
                            v.push(x);
                        }
                    }
                }
                Ok(StructArr { keys: k, elems: Arr::new(vec![1, 1], vec![v]), cls: None }.into())
            }
            b'[' => {
                self.i += 1;
                let mut v = vec![];
                while !self.eat(b']') {
                    if !v.is_empty() && !self.eat(b',') {
                        return self.fail();
                    }
                    v.push(self.value(depth + 1)?);
                }
                Ok(simplify(v)?)
            }
            c if c == b'-' || c.is_ascii_digit() => {
                let s = self.i;
                while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c)) {
                    self.i += 1;
                }
                std::str::from_utf8(&self.s[s..self.i]).unwrap().parse::<f64>().map(Value::from).or_else(|_| self.fail())
            }
            _ => {
                for (w, v) in [("true", Value::from(true)), ("false", false.into()), ("null", Value::empty())] {
                    if self.s[self.i..].starts_with(w.as_bytes()) {
                        self.i += w.len();
                        return Ok(v);
                    }
                }
                self.fail()
            }
        }
    }
}
/// Arrays of numbers, equal rows or like structs become plain arrays.
fn simplify(v: Vec<Value>) -> R<Value> {
    if v.is_empty() {
        return Ok(Value::empty());
    }
    let class = |v: &Value| match v { Value::Num(t) if t.class == Class::Double || t.class == Class::Logical => Some(t.class), _ => None };
    let null = |v: &Value| class(v).is_some() && v.is_empty();
    let kind = v.iter().find(|x| !null(x)).and_then(class);
    if let Some(k) = kind {
        if v.iter().all(|x| x.numel() == 1 && class(x) == Some(k) || k == Class::Double && null(x)) {
            let re = v.iter().map(|x| if null(x) { Ok(f64::NAN) } else { x.scalar() }).collect::<R<Vec<_>>>()?;
            return Ok(Tensor::col(re).fit_class(k).into());
        }
        let n = v[0].numel();
        if n > 1 && v.iter().all(|x| class(x) == Some(k) && x.dims() == [n, 1]) {
            let rows: Vec<Value> = v.iter().map(|x| crate::ops::transpose(x, false)).collect::<R<_>>()?;
            return index::concat(0, rows);
        }
    }
    if let Value::Struct(f) = &v[0] {
        if v.iter().all(|x| matches!(x, Value::Struct(s) if s.keys == f.keys && s.elems.data.len() == 1)) {
            return index::concat(0, v);
        }
    }
    Ok(Arr::new(vec![v.len(), 1], v).into())
}

fn to_bytes(t: &Tensor) -> Vec<u8> {
    t.re.iter()
        .flat_map(|x| match t.class {
            Class::Double => x.to_le_bytes().to_vec(),
            Class::Single => (*x as f32).to_le_bytes().to_vec(),
            Class::Int64 => (*x as i64).to_le_bytes().to_vec(),
            Class::UInt64 => (*x as u64).to_le_bytes().to_vec(),
            c => (*x as i64).to_le_bytes()[..c.bytes()].to_vec(),
        })
        .collect()
}
fn from_bytes(b: &[u8], c: Class) -> Vec<f64> {
    b.chunks_exact(c.bytes())
        .map(|b| match c {
            Class::Double => f64::from_le_bytes(b.try_into().unwrap()),
            Class::Single => f32::from_le_bytes(b.try_into().unwrap()) as f64,
            _ => {
                let mut w = [0u8; 8];
                w[..b.len()].copy_from_slice(b);
                let u = u64::from_le_bytes(w);
                let signed = matches!(c, Class::Int8 | Class::Int16 | Class::Int32 | Class::Int64);
                if signed { (((u << (64 - 8 * b.len())) as i64) >> (64 - 8 * b.len())) as f64 } else { u as f64 }
            }
        })
        .collect()
}

pub fn register(t: &mut Table) {
    def!(t, "jsonencode", 1, 3, |it, a, n| {
        let mut s = String::new();
        json(&a[0], &mut s)?;
        one(s.as_str())
    });
    def!(t, "jsondecode", 1, 1, |it, a, n| {
        let s = a[0].str()?;
        let mut j = Json { s: s.as_bytes(), i: 0 };
        let v = j.value(0)?;
        if j.peek() != 0 {
            return j.fail();
        }
        one(v)
    });
    def!(t, "typecast", 2, 2, |it, a, n| {
        let x = num(&a[0])?;
        let k = a[1].str()?;
        let c = Class::from_name(&k).filter(|c| !matches!(c, Class::Logical | Class::Char)).ok_or_else(|| MError::new("", "The second argument must be the name of a numeric class."))?;
        let b = to_bytes(x);
        if b.len() % c.bytes() != 0 {
            return err("Too few input values to make output type.");
        }
        let v = from_bytes(&b, c);
        one(if x.rows() == 1 { Tensor::row(v) } else { Tensor::col(v) }.fit_class(c))
    });
    def!(t, "mfilename", 0, 1, |it, a, n| {
        let what = a.first().map(|v| v.str()).transpose()?.unwrap_or_default();
        let f = it.frame();
        let p = f.ctx.as_ref().map(|c| c.path.clone()).unwrap_or_default();
        one(&*match what.as_str() {
            "fullpath" => p.with_extension("").display().to_string(),
            "fullpathext" => p.display().to_string(),
            "class" => String::new(),
            _ if p.as_os_str().is_empty() => f.name.to_string(),
            _ => p.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
        })
    });
    def!(t, "evalin", 2, 2, |it, a, n| {
        // Leave out the frames above the requested workspace while evaluating.
        let base = a[0].str()? == "base";
        let keep = if base { 1 } else { it.frames.len().saturating_sub(1).max(1) };
        let rest = it.frames.split_off(keep);
        let r = it.call("eval", vec![a[1].clone()], n);
        it.frames.truncate(keep);
        it.frames.extend(rest);
        r
    });
    def!(t, "tiledlayout", 1, 9, |it, a, n| {
        let (r, c) = if a.len() >= 2 && !a[1].is_text() { (a[0].index_size()?, a[1].index_size()?) } else { return err("Specify the number of rows and columns: tiledlayout(m, n).") };
        let f = it.gfx.fig();
        f.axes.clear();
        f.tiles = Some((r, c, 0));
        Ok(vec![])
    });
    def!(t, "nexttile", 0, 2, |it, a, n| {
        let f = it.gfx.fig();
        let (r, c, k) = f.tiles.unwrap_or((1, 1, 0));
        let k = a.first().map(|v| v.index_size()).transpose()?.unwrap_or(k + 1);
        if k < 1 || k > r * c {
            return err("There are no more tiles in the layout.");
        }
        f.tiles = Some((r, c, k));
        it.call("subplot", vec![(r as f64).into(), (c as f64).into(), (k as f64).into()], n)
    });
}
