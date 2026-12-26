//! Console and file input/output.
use super::*;
use crate::format::{self, flatten_args, sprintf, unescape};
use std::io::Write;
use std::path::{is_separator, Path, PathBuf, MAIN_SEPARATOR};

const PATH_SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };

pub struct OpenFile {
    name: String,
    rd: Vec<u8>,
    pos: usize,
    wr: Option<std::io::BufWriter<std::fs::File>>,
}
#[derive(Default)]
pub struct Files(std::collections::BTreeMap<i32, OpenFile>);
impl Files {
    fn get(&mut self, v: &Value) -> R<&mut OpenFile> {
        let k = v.scalar()? as i32;
        self.0.get_mut(&k).ok_or_else(|| MError::new("MATLAB:FileIO:InvalidFid", "Invalid file identifier. Use fopen to generate a valid file identifier."))
    }
}
/// The full name of an existing file, without the `\\\\?\\` that Windows puts before it.
pub fn full_path(p: impl AsRef<Path>) -> std::io::Result<PathBuf> {
    let f = std::fs::canonicalize(p)?;
    let plain = f.to_str().and_then(|s| s.strip_prefix(r"\\?\")).filter(|s| !s.starts_with("UNC")).map(PathBuf::from);
    Ok(plain.unwrap_or(f))
}
fn io_err(e: std::io::Error, p: &str) -> MError {
    MError::new("MATLAB:FileIO", format!("Unable to access '{p}': {e}"))
}
fn line(f: &mut OpenFile, keep: bool) -> Value {
    if f.pos >= f.rd.len() {
        return (-1.0).into();
    }
    let r = &f.rd[f.pos..];
    let e = r.iter().position(|b| *b == b'\n').map_or(r.len(), |i| i + 1);
    f.pos += e;
    let s = String::from_utf8_lossy(&r[..e]).into_owned();
    if keep { s.as_str().into() } else { s.trim_end_matches('\n').trim_end_matches('\r').into() }
}

/// Read a delimited numeric table; non-numeric leading rows are treated as headers.
fn read_table(p: &str, delim: Option<&str>) -> R<Tensor> {
    let s = std::fs::read_to_string(p).map_err(|e| io_err(e, p))?;
    let d = match delim {
        Some(d) => Some(unescape(d)),
        None => [",", "\t", ";"].iter().find(|d| s.contains(**d)).map(|d| d.to_string()),
    };
    let mut rows: Vec<Vec<f64>> = vec![];
    for l in s.lines().filter(|l| !l.trim().is_empty()) {
        let f: Vec<&str> = match &d {
            Some(d) => l.split(d.as_str()).collect(),
            None => l.split_whitespace().collect(),
        };
        let v: Vec<Option<f64>> = f.iter().map(|x| super::strings::str2double(x).map(|c| c.0)).collect();
        if rows.is_empty() && v.iter().all(|x| x.is_none()) {
            continue;
        }
        rows.push(v.into_iter().map(|x| x.unwrap_or(f64::NAN)).collect());
    }
    let c = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    Ok(Tensor::new(vec![rows.len(), c], (0..c).flat_map(|j| rows.iter().map(move |r| r.get(j).copied().unwrap_or(f64::NAN))).collect()))
}
fn write_table(v: &Value, p: &str, d: &str, append: bool) -> R<()> {
    let r = v.dims()[0];
    let c = v.dims()[1];
    let cell = |i: usize| -> R<String> {
        Ok(match v {
            Value::Num(t) => format::g(t.re[i], 15),
            Value::Str(s) => s.data[i].clone(),
            Value::Cell(x) => match &x.data[i] {
                Value::Num(t) if t.class != Class::Char && t.re.len() == 1 => format::g(t.re[0], 15),
                x => x.str()?,
            },
            _ => return err("Unsupported type for writing."),
        })
    };
    let mut s = String::new();
    for i in 0..r {
        s += &(0..c).map(|j| cell(i + j * r)).collect::<R<Vec<_>>>()?.join(d);
        s.push('\n');
    }
    let mut f = std::fs::OpenOptions::new().create(true).write(true).append(append).truncate(!append).open(p).map_err(|e| io_err(e, p))?;
    f.write_all(s.as_bytes()).map_err(|e| io_err(e, p))
}
/// sscanf/fscanf over text; returns the converted values and whether all were characters.
fn scan(s: &str, f: &str) -> (Vec<f64>, bool) {
    let t: Vec<char> = s.chars().collect();
    let f: Vec<char> = f.chars().collect();
    let (mut p, mut out, mut text) = (0, vec![], true);
    if !f.contains(&'%') {
        return (out, false);
    }
    'outer: while p < t.len() {
        let start = p;
        let mut i = 0;
        while i < f.len() {
            if f[i].is_whitespace() {
                while p < t.len() && t[p].is_whitespace() {
                    p += 1;
                }
                i += 1;
                continue;
            }
            if f[i] != '%' {
                if t.get(p) != Some(&f[i]) {
                    break 'outer;
                }
                p += 1;
                i += 1;
                continue;
            }
            i += 1;
            let skip = f.get(i) == Some(&'*');
            if skip {
                i += 1;
            }
            let w: String = f[i..].iter().take_while(|c| c.is_ascii_digit()).collect();
            i += w.len();
            let mut w: usize = w.parse().unwrap_or(usize::MAX);
            while matches!(f.get(i), Some('l' | 'h')) {
                i += 1;
            }
            let Some(k) = f.get(i) else { break 'outer };
            i += 1;
            if *k != 'c' {
                while p < t.len() && t[p].is_whitespace() {
                    p += 1;
                }
            }
            if p >= t.len() {
                break 'outer;
            }
            let b = p;
            match k {
                'd' | 'i' | 'u' | 'f' | 'g' | 'e' => {
                    // Longest prefix that parses as a number.
                    let lim = t.len().min(b.saturating_add(w));
                    let int = matches!(k, 'd' | 'i' | 'u');
                    let mut e = b;
                    let mut best = None;
                    while e < lim && (t[e].is_ascii_digit() || "+-".contains(t[e]) || (!int && (".eE".contains(t[e]) || t[e].is_ascii_alphabetic()))) {
                        e += 1;
                        let x: String = t[b..e].iter().collect();
                        if let Ok(v) = x.parse::<f64>() {
                            best = Some((v, e));
                        }
                    }
                    let Some((v, e)) = best else { break 'outer };
                    p = e;
                    if !skip {
                        out.push(v);
                        text = false;
                    }
                }
                'x' => {
                    let h: String = t[b..].iter().take_while(|c| c.is_ascii_hexdigit()).collect();
                    let Ok(v) = u64::from_str_radix(&h, 16) else { break 'outer };
                    p += h.len();
                    if !skip {
                        out.push(v as f64);
                        text = false;
                    }
                }
                _ => {
                    if *k == 'c' && w == usize::MAX {
                        w = 1;
                    }
                    while p < t.len() && p - b < w && (*k == 'c' || !t[p].is_whitespace()) {
                        if !skip {
                            out.push(t[p] as u32 as f64);
                        }
                        p += 1;
                    }
                }
            }
        }
        if p == start {
            break;
        }
    }
    (out, text)
}
fn shape_scan((v, text): (Vec<f64>, bool), size: Option<&Value>) -> R<Vec<Value>> {
    if text && !v.is_empty() {
        return one(&*v.iter().map(|c| code_char(*c)).collect::<String>());
    }
    if let Some(s) = size {
        let s = &num(s)?.re;
        if s.len() == 2 {
            let r = s[0] as usize;
            let c = if s[1].is_finite() { s[1] as usize } else { v.len().div_ceil(r.max(1)) };
            let mut v = v;
            v.resize(r * c, 0.0);
            return one(Tensor::new(vec![r, c], v));
        }
        if s[0].is_finite() {
            return one(Tensor::col(v.into_iter().take(s[0] as usize).collect()));
        }
    }
    one(if v.is_empty() { Tensor::empty() } else { Tensor::col(v) })
}
fn mat_path(p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    if p.extension().is_none() { p.with_extension("mat") } else { p }
}

/// The type of numbers in a file, the type for the result, and how many are together: 'uint8', 'uint8=>char', '*single', '2*int16'.
fn precision(v: Option<&Value>) -> R<(Class, Class, usize)> {
    let s = v.map_or(Ok("uint8".to_string()), |v| v.str())?;
    let (mut from, mut to, mut together) = (s.trim(), None, 1);
    if let Some((a, b)) = from.split_once("=>") {
        (from, to) = (a.trim(), Some(b.trim()));
    }
    let mut same = false;
    if let Some((a, b)) = from.split_once('*') {
        if a.is_empty() { same = true } else { together = a.trim().parse::<usize>().unwrap_or(0) }
        from = b.trim();
    }
    let class = |s: &str| Some(match s {
        "uchar" | "unsigned char" | "uint8" => Class::UInt8,
        "schar" | "signed char" | "int8" | "integer*1" => Class::Int8,
        "short" => Class::Int16,
        "ushort" | "unsigned short" => Class::UInt16,
        "int" | "long" => Class::Int32,
        "uint" | "ulong" | "unsigned int" => Class::UInt32,
        "float" | "float32" | "real*4" => Class::Single,
        "float64" | "real*8" => Class::Double,
        "logical" => return None,
        s => return Class::from_name(s),
    });
    match (class(from), to.map_or(Some(Class::Double), class)) {
        (Some(f), Some(t)) if together > 0 => {
            // Characters take one byte in the file.
            let read = if f == Class::Char { Class::UInt8 } else { f };
            Ok((read, if same { f } else { t }, together))
        }
        _ => err_id("MATLAB:badprecision_mx", format!("Invalid precision '{s}'. Use a type such as 'uint8', 'int16', 'single', '*uint8' or 'uint8=>char'.")),
    }
}
fn big_end(v: Option<&Value>) -> R<bool> {
    match v.map(|v| v.str()).transpose()?.as_deref() {
        None | Some("n" | "native" | "l" | "ieee-le" | "a" | "ieee-le.l64") => Ok(false),
        Some("b" | "ieee-be" | "s" | "ieee-be.l64") => Ok(true),
        Some(s) => err_id("MATLAB:FileIO:InvalidMachineFormat", format!("Unknown order of bytes '{s}'. Use 'ieee-le' or 'ieee-be'.")),
    }
}
pub fn register(t: &mut Table) {
    def!(t, "disp", 1, 1, |it, a, n| {
        let s = format::disp(&a[0], &it.fmt);
        it.out(&s);
        Ok(vec![])
    });
    def!(t, "display", 1, 1, |it, a, n| {
        it.display("ans", &a[0]);
        Ok(vec![])
    });
    def!(t, "fprintf" | "printf", 1, 999, |it, a, n| {
        let mut fid = 1;
        if a.len() > 1 && a[0].is_numeric() && a[0].numel() == 1 && a[1].is_text() || (a[0].is_numeric() && a[0].numel() == 1 && a.len() > 1) {
            fid = a.remove(0).scalar()? as i32;
        }
        let s = match a[0].str_opt() {
            Some(f) => sprintf(&unescape(&f), &flatten_args(&a[1..])?),
            None => sprintf("%g\n", &flatten_args(&a)?),
        };
        if fid == 1 || fid == 2 {
            it.out(&s);
        } else {
            let f = it.files.get(&(fid as f64).into())?;
            match &mut f.wr {
                Some(w) => w.write_all(s.as_bytes()).map_err(|e| io_err(e, &f.name))?,
                None => return err("File is not open for writing."),
            }
        }
        Ok(vec![])
    });
    def!(t, "puts" | "fputs" | "fdisp", 1, 2, |it, a, n| {
        let s = a.last().unwrap().str()?;
        it.out(&s);
        Ok(vec![])
    });
    def!(t, "input", 1, 2, |it, a, n| {
        let p = unescape(&a[0].str()?);
        it.flush_figures();
        loop {
            let Some(s) = it.host.input(&p) else { return err("Input is not available in this context.") };
            if a.len() > 1 {
                return one(s.as_str());
            }
            if s.trim().is_empty() {
                return one(Value::empty());
            }
            let r = crate::parser::parse(&s).and_then(|p| match p.stmts.first() {
                Some(crate::ast::Stmt { kind: crate::ast::StmtKind::Expr(e, _), .. }) => it.eval(e),
                _ => err("Invalid input."),
            });
            match r {
                Ok(v) => return one(v),
                Err(e) => it.out(&format!("{}\n", e.msg)),
            }
        }
    });
    def!(t, "keyboard", 0, 1, |it, a, n| err("Interactive debugging is not supported."));

    def!(t, "fopen", 1, 4, |it, a, n| {
        let p = a[0].str()?;
        let m = a.get(1).map_or(Ok("r".to_string()), |v| v.str())?;
        let mut o = OpenFile { name: p.clone(), rd: vec![], pos: 0, wr: None };
        let r = if m.starts_with('r') {
            std::fs::read(&p).map(|d| o.rd = d)
        } else {
            std::fs::OpenOptions::new().create(true).write(true).append(m.starts_with('a')).truncate(m.starts_with('w')).open(&p).map(|f| o.wr = Some(std::io::BufWriter::new(f)))
        };
        if let Err(e) = r {
            return Ok(vec![(-1.0).into(), Value::from(e.to_string().as_str())]);
        }
        let k = (3..).find(|k| !it.files.0.contains_key(k)).unwrap();
        it.files.0.insert(k, o);
        Ok(vec![(k as f64).into(), "".into()])
    });
    def!(t, "fclose", 1, 1, |it, a, n| {
        if a[0].str_opt().as_deref() == Some("all") {
            it.files.0.clear();
        } else {
            it.files.get(&a[0])?;
            it.files.0.remove(&(a[0].scalar()? as i32));
        }
        if n > 0 { one(0.0) } else { Ok(vec![]) }
    });
    def!(t, "fgetl", 1, 1, |it, a, n| one(line(it.files.get(&a[0])?, false)));
    def!(t, "fgets", 1, 1, |it, a, n| one(line(it.files.get(&a[0])?, true)));
    def!(t, "feof", 1, 1, |it, a, n| {
        let f = it.files.get(&a[0])?;
        one(f.pos >= f.rd.len())
    });
    def!(t, "frewind", 1, 1, |it, a, n| {
        it.files.get(&a[0])?.pos = 0;
        Ok(vec![])
    });
    // Position in bytes; from the start (-1, 'bof'), here (0, 'cof') or the end (1, 'eof').
    def!(t, "ftell", 1, 1, |it, a, n| {
        use std::io::Seek;
        let f = it.files.get(&a[0])?;
        one(match &mut f.wr { Some(w) => w.stream_position().map_or(-1.0, |p| p as f64), None => f.pos as f64 })
    });
    def!(t, "fseek", 2, 3, |it, a, n| {
        use std::io::{Seek, SeekFrom};
        let by = a[1].scalar()?;
        let from = match a.get(2).map(|v| v.str_opt().map_or_else(|| v.scalar().map(|x| x.to_string()), Ok)).transpose()?.as_deref() {
            None | Some("bof" | "-1") => -1,
            Some("cof" | "0") => 0,
            Some("eof" | "1") => 1,
            _ => return err_id("MATLAB:FileIO:InvalidOrigin", "The origin must be 'bof', 'cof' or 'eof'."),
        };
        let f = it.files.get(&a[0])?;
        let ok = match &mut f.wr {
            Some(w) => w.seek(match from { -1 => SeekFrom::Start(by.max(0.0) as u64), 0 => SeekFrom::Current(by as i64), _ => SeekFrom::End(by as i64) }).is_ok() && by.fract() == 0.0,
            None => {
                let p = by + match from { -1 => 0, 0 => f.pos, _ => f.rd.len() } as f64;
                let ok = p >= 0.0 && p <= f.rd.len() as f64 && p.fract() == 0.0;
                if ok {
                    f.pos = p as usize;
                }
                ok
            }
        };
        if n > 0 { one(if ok { 0.0 } else { -1.0 }) } else { Ok(vec![]) }
    });
    // [A, count] = fread(file, size, precision, skip, order of bytes)
    def!(t, "fread", 1, 5, |it, a, n| {
        if a.get(1).is_some_and(|v| v.is_text()) {
            a.insert(1, f64::INFINITY.into());
        }
        let p = precision(a.get(2))?;
        let skip = a.get(3).map_or(Ok(0.0), |v| v.scalar())?.max(0.0) as usize;
        let big = big_end(a.get(4))?;
        let size: Vec<f64> = a.get(1).map_or(Ok(vec![f64::INFINITY]), |v| num(v).map(|t| t.re.clone()))?;
        if size.is_empty() || size.len() > 2 || size.iter().any(|x| x.is_nan() || *x < 0.0) || size.len() == 2 && size[0].is_infinite() {
            return err_id("MATLAB:FileIO:InvalidSize", "The size must be a count, Inf, or [rows columns] where only the columns may be Inf.");
        }
        let f = it.files.get(&a[0])?;
        if f.wr.is_some() {
            return err_id("MATLAB:FileIO:NotReadable", "The file was opened for writing. Open it with 'r' to read from it.");
        }
        let (most, w) = (size.iter().product::<f64>(), p.0.bytes());
        let mut v = vec![];
        while (v.len() as f64) < most {
            let Some(b) = f.rd.get(f.pos..f.pos + w) else {
                f.pos = f.rd.len();
                break;
            };
            let x = b.iter().enumerate().fold(0u64, |x, (i, b)| x | (*b as u64) << (8 * if big { w - 1 - i } else { i }));
            v.push(match p.0 {
                Class::Double => f64::from_bits(x),
                Class::Single => f32::from_bits(x as u32) as f64,
                Class::Int8 => x as i8 as f64,
                Class::Int16 => x as i16 as f64,
                Class::Int32 => x as i32 as f64,
                Class::Int64 => x as i64 as f64,
                _ => x as f64,
            });
            // Blocks such as '3*uint8' are read before each skip.
            if v.len() % p.2 == 0 {
                f.pos = (f.pos + w + skip).min(f.rd.len());
            } else {
                f.pos += w;
            }
        }
        let count = v.len();
        let dims = if let [r, _] = size[..] {
            let (r, c) = (r as usize, if r > 0.0 { count.div_ceil(r as usize) } else { 0 });
            v.resize(r * c, 0.0);
            vec![r, c]
        } else {
            vec![count, if count == 0 { 0 } else { 1 }]
        };
        Ok(vec![Tensor::with_class(dims, v, p.1).into(), (count as f64).into()])
    });
    // count = fwrite(file, values, precision, skip, order of bytes)
    def!(t, "fwrite", 2, 5, |it, a, n| {
        let p = precision(a.get(2))?;
        let skip = a.get(3).map_or(Ok(0.0), |v| v.scalar())?.max(0.0) as usize;
        let big = big_end(a.get(4))?;
        let v = if let Some(s) = a[1].str_opt() { Tensor::with_class(vec![1, s.chars().count()], s.chars().map(|c| c as u32 as f64).collect(), Class::Char) } else { num(&a[1])?.clone() };
        let count = v.re.len();
        let v = v.fit_class(p.0);
        let mut b = matfile::pack(&v.re, matfile::NAMES.iter().find(|n| n.0 == if p.0 == Class::Char { Class::UInt8 } else { p.0 }).unwrap().2);
        if big {
            b.chunks_mut(p.0.bytes()).for_each(|c| c.reverse());
        }
        if skip > 0 {
            b = b.chunks(p.0.bytes() * p.2).flat_map(|c| [vec![0; skip], c.to_vec()].concat()).collect();
        }
        if matches!(a[0].scalar(), Ok(x) if x == 1.0) {
            it.out(&String::from_utf8_lossy(&b));
        } else {
            let f = it.files.get(&a[0])?;
            let Some(w) = &mut f.wr else { return err_id("MATLAB:FileIO:NotWritable", "The file was opened for reading. Open it with 'w' or 'a' to write to it.") };
            std::io::Write::write_all(w, &b).map_err(|e| io_err(e, &f.name))?;
        }
        if n > 0 { one(count as f64) } else { Ok(vec![]) }
    });
    def!(t, "fscanf", 2, 3, |it, a, n| {
        let f = it.files.get(&a[0])?;
        let s = String::from_utf8_lossy(&f.rd[f.pos..]).into_owned();
        f.pos = f.rd.len();
        shape_scan(scan(&s, &a[1].str()?), a.get(2))
    });
    def!(t, "sscanf", 2, 3, |it, a, n| shape_scan(scan(&a[0].str()?, &a[1].str()?), a.get(2)));
    def!(t, "fileread", 1, 1, |it, a, n| {
        let p = a[0].str()?;
        one(&*String::from_utf8_lossy(&std::fs::read(&p).map_err(|e| io_err(e, &p))?))
    });
    def!(t, "readlines", 1, 1, |it, a, n| {
        let p = a[0].str()?;
        let s = std::fs::read_to_string(&p).map_err(|e| io_err(e, &p))?;
        one(Arr::col(s.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect::<Vec<String>>()))
    });
    def!(t, "readmatrix" | "csvread" | "dlmread" | "importdata", 1, 99, |it, a, n| {
        if a[0].str().is_ok_and(|p| super::xlsx::named(&p)) {
            return it.call("xlmatrix_", a, 1);
        }
        let d = take_opt(&mut a, "Delimiter").or(a.get(1).cloned().filter(|v| v.is_text())).map(|v| v.str()).transpose()?;
        one(read_table(&a[0].str()?, d.as_deref())?)
    });
    def!(t, "writematrix" | "writecell", 2, 99, |it, a, n| {
        if a[1].str().is_ok_and(|p| super::xlsx::named(&p)) {
            return it.call("xlwrite_", a, 0);
        }
        let ap = take_opt(&mut a, "WriteMode").is_some_and(|v| v.str_opt().as_deref() == Some("append"));
        let d = take_opt(&mut a, "Delimiter").map_or(Ok(",".to_string()), |v| v.str())?;
        write_table(&a[0], &a[1].str()?, &unescape(&d), ap).map(|_| vec![])
    });
    def!(t, "csvwrite", 2, 2, |it, a, n| write_table(&a[1], &a[0].str()?, ",", false).map(|_| vec![]));
    def!(t, "dlmwrite", 2, 3, |it, a, n| write_table(&a[1], &a[0].str()?, &unescape(&a.get(2).map_or(Ok(",".to_string()), |v| v.str())?), false).map(|_| vec![]));

    // --- MAT-files ---
    def!(t, "save", 0, 99, |it, a, n| {
        let mut w: Vec<String> = a.iter().map(|v| v.str()).collect::<R<_>>()?;
        let options: Vec<String> = w.iter().filter(|s| s.starts_with('-')).map(|s| s.to_lowercase()).collect();
        let option = |k: &str| options.iter().any(|o| o == k);
        w.retain(|s| !s.starts_with('-'));
        let p = mat_path(&if w.is_empty() { "matlab.mat".to_string() } else { w.remove(0) });
        let mut vars = vec![];
        for k in it.frame().names() {
            if !k.starts_with('#') && (w.is_empty() || w.iter().any(|x| super::lang::wildcard(x, &k))) {
                if let Some(v) = it.frame().get(&k) {
                    vars.push((k.to_string(), v));
                }
            }
        }
        if let Some(m) = w.iter().take(if option("-struct") { 1 } else { w.len() }).find(|x| !x.contains('*') && !vars.iter().any(|v| v.0 == **x)) {
            return err(format!("Variable '{m}' not found."));
        }
        if option("-struct") {
            let Some((_, Value::Struct(s))) = vars.iter().find(|v| w.first() == Some(&v.0)).cloned() else { return err("Name a scalar struct variable after '-struct'.") };
            if s.elems.data.len() != 1 {
                return err("The variable after '-struct' must be a scalar struct.");
            }
            vars = s.keys.iter().zip(&s.elems.data[0]).map(|(k, v)| (k.to_string(), v.clone())).filter(|v| w.len() < 2 || w[1..].iter().any(|x| super::lang::wildcard(x, &v.0))).collect();
        }
        let mut v73 = option("-v7.3");
        if option("-append") && p.is_file() {
            let b = std::fs::read(&p).map_err(|e| io_err(e, &p.display().to_string()))?;
            v73 |= hdf5::is_hdf5(&b);
            let (mut old, lost, classes) = objects::load(it, &b)?;
            if let Some(k) = lost.first().or(classes.first()) {
                return err(format!("Variable '{k}' in the file has a class that cannot be kept. Save to a new file instead of using '-append'."));
            }
            old.retain(|o| !vars.iter().any(|v| v.0 == o.0));
            old.append(&mut vars);
            vars = old;
        }
        let (bytes, skipped) = if option("-v4") { matfile::write4(&vars) } else { objects::save(it, &vars, v73)? };
        std::fs::write(&p, bytes).map_err(|e| io_err(e, &p.display().to_string()))?;
        for s in skipped {
            it.warn("RustLab:save", &format!("Variable '{s}' has a type that cannot be stored in this kind of MAT-file and was not saved."));
        }
        Ok(vec![])
    });
    def!(t, "load", 0, 99, |it, a, n| {
        let mut w: Vec<String> = a.iter().map(|v| v.str()).collect::<R<_>>()?;
        let mat = w.iter().any(|s| s.eq_ignore_ascii_case("-mat"));
        w.retain(|s| !s.starts_with('-'));
        let name = if w.is_empty() { "matlab.mat".to_string() } else { w.remove(0) };
        let mut p = PathBuf::from(&name);
        if !p.is_file() {
            p = mat_path(&name);
        }
        let b = std::fs::read(&p).map_err(|_| MError::new("MATLAB:load:couldNotReadFile", format!("Unable to find file or directory '{name}'.")))?;
        if !mat && p.extension().is_none_or(|e| e != "mat") && !b.starts_with(b"MATLAB ") && !hdf5::is_hdf5(&b) {
            let t = read_table(&p.display().to_string(), None)?;
            if n > 0 {
                return one(t);
            }
            let k = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            it.frame().set(&k.as_str().into(), t.into());
            return Ok(vec![]);
        }
        let wanted = |k: &str| w.is_empty() || w.iter().any(|x| super::lang::wildcard(x, k));
        let (mut vars, skipped, classes) = objects::load(it, &b)?;
        for c in classes {
            it.warn("MATLAB:load:classNotFound", &format!("The class '{c}' was not found, so its objects were loaded as structures."));
        }
        vars.retain(|v| wanted(&v.0));
        for s in skipped.iter().filter(|s| wanted(s)) {
            it.warn("RustLab:load", &format!("Variable '{s}' was not loaded because its class exists only in MATLAB or its data are damaged. Convert it to numbers, text, cells or structs in MATLAB and save again."));
        }
        if n > 0 {
            let mut s = StructArr::new();
            vars.into_iter().for_each(|(k, v)| s.set(&k, v));
            return one(s);
        }
        for (k, v) in vars {
            it.frame().set(&k.as_str().into(), v);
        }
        Ok(vec![])
    });

    // --- file system ---
    def!(t, "pwd", 0, 0, |it, a, n| one(&*std::env::current_dir().unwrap_or_default().display().to_string()));
    def!(t, "cd" | "chdir", 0, 1, |it, a, n| {
        if let Some(p) = a.first() {
            let s = p.str()?;
            let old = std::env::current_dir().unwrap_or_default().display().to_string();
            let p = if s == "~" || s.starts_with("~/") { std::env::home_dir().unwrap_or_default().join(s[1..].trim_start_matches('/')) } else { PathBuf::from(&s) };
            std::env::set_current_dir(&p).map_err(|_| MError::new("MATLAB:cd:NonExistentFolder", format!("Unable to change current folder to '{s}' (Name is nonexistent or not a folder).")))?;
            it.rescan();
            return if n > 0 { one(&*old) } else { Ok(vec![]) };
        }
        let d = std::env::current_dir().unwrap_or_default().display().to_string();
        if n > 0 {
            return one(&*d);
        }
        it.out(&format!("{d}\n"));
        Ok(vec![])
    });
    def!(t, "ls" | "dir", 0, 1, |it, a, n| {
        let s = a.first().map_or(Ok(".".to_string()), |v| v.str())?;
        let (d, pat) = if s.contains('*') || Path::new(&s).is_file() { let p = Path::new(&s); (p.parent().filter(|x| !x.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf(), p.file_name().unwrap_or_default().to_string_lossy().into_owned()) } else { (PathBuf::from(&s), "*".into()) };
        let mut e: Vec<_> = std::fs::read_dir(&d).map_err(|e| io_err(e, &s))?.flatten().filter(|e| super::lang::wildcard(&pat, &e.file_name().to_string_lossy())).collect();
        e.sort_by_key(|e| e.file_name());
        if n > 0 {
            let folder = full_path(&d).unwrap_or(d).display().to_string();
            let el = e.iter().map(|x| { let m = x.metadata().ok(); vec![Value::from(&*x.file_name().to_string_lossy()), Value::from(folder.as_str()), (m.as_ref().map_or(0.0, |m| m.len() as f64)).into(), m.is_some_and(|m| m.is_dir()).into()] }).collect();
            return one(StructArr { keys: vec!["name".into(), "folder".into(), "bytes".into(), "isdir".into()], elems: Arr::col(el), cls: None });
        }
        let names: Vec<String> = e.iter().map(|x| x.file_name().to_string_lossy().into_owned() + if x.path().is_dir() { "/" } else { "" }).filter(|x| !x.starts_with('.')).collect();
        it.out(&(names.join("\n") + "\n"));
        Ok(vec![])
    });
    def!(t, "mkdir", 1, 1, |it, a, n| {
        let p = a[0].str()?;
        std::fs::create_dir_all(&p).map_err(|e| io_err(e, &p))?;
        if n > 0 { one(true) } else { Ok(vec![]) }
    });
    def!(t, "delete", 1, 99, |it, a, n| {
        if a[0].is_numeric() {
            for x in num(&a[0])?.re.clone() {
                it.delete_graphics(x as u32);
            }
            return Ok(vec![]);
        }
        for v in &a {
            let p = v.str()?;
            if p.contains('*') {
                return err("DELETE accepts explicit file names only; wildcards are not supported.");
            }
            if !Path::new(&p).is_file() {
                it.warn("MATLAB:DELETE:FileNotFound", &format!("File '{p}' not found."));
                continue;
            }
            std::fs::remove_file(&p).map_err(|e| io_err(e, &p))?;
        }
        Ok(vec![])
    });
    def!(t, "copyfile", 2, 3, |it, a, n| {
        let (from, mut to) = (a[0].str()?, PathBuf::from(a[1].str()?));
        if to.is_dir() {
            to.push(Path::new(&from).file_name().unwrap_or_default());
        }
        if !Path::new(&from).is_file() {
            return err(format!("'{from}' is not a file. COPYFILE copies one file at a time."));
        }
        // Copying a file onto itself would empty it.
        if full_path(&from).ok() != full_path(&to).ok() {
            std::fs::copy(&from, &to).map_err(|e| io_err(e, &to.display().to_string()))?;
        }
        if n > 0 { one(true) } else { Ok(vec![]) }
    });
    def!(t, "rmdir", 1, 2, |it, a, n| {
        let p = a[0].str()?;
        // rmdir(folder, 's') also removes what is inside.
        let all = a.get(1).and_then(|v| v.str_opt()).is_some_and(|s| s.eq_ignore_ascii_case("s"));
        if all { std::fs::remove_dir_all(&p) } else { std::fs::remove_dir(&p) }.map_err(|e| io_err(e, &p))?;
        Ok(vec![])
    });
    def!(t, "isfile", 1, 1, |it, a, n| one(Path::new(&a[0].str()?).is_file()));
    def!(t, "isfolder" | "isdir", 1, 1, |it, a, n| one(Path::new(&a[0].str()?).is_dir()));
    def!(t, "tempdir", 0, 0, |it, a, n| one(&*std::env::temp_dir().display().to_string()));
    def!(t, "tempname", 0, 0, |it, a, n| {
        let k = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        one(&*std::env::temp_dir().join(format!("tp{k:x}")).display().to_string())
    });
    def!(t, "filesep", 0, 0, |it, a, n| one(std::path::MAIN_SEPARATOR_STR));
    def!(t, "pathsep", 0, 0, |it, a, n| one(PATH_SEPARATOR));
    def!(t, "fullfile", 1, 99, |it, a, n| {
        let p: Vec<String> = a.iter().map(|v| v.str()).collect::<R<_>>()?;
        let mut o = String::new();
        for x in p.iter().filter(|x| !x.is_empty()) {
            if !o.is_empty() && !o.ends_with(is_separator) {
                o.push(MAIN_SEPARATOR);
            }
            o += if o.is_empty() { x } else { x.trim_start_matches(is_separator) };
        }
        one(o.as_str())
    });
    def!(t, "fileparts", 1, 1, |it, a, n| {
        let s = a[0].str()?;
        // The root keeps its separator: `/` and `C:\`.
        let (d, f) = s.rfind(is_separator).map_or(("", &s[..]), |i| (if i == 0 || cfg!(windows) && s[..i].ends_with(':') { &s[..=i] } else { &s[..i] }, &s[i + 1..]));
        let (b, e) = f.rfind('.').map_or((f, ""), |i| f.split_at(i));
        Ok(vec![d.into(), b.into(), e.into()])
    });
    def!(t, "addpath", 1, 99, |it, a, n| {
        for v in a.iter().rev() {
            for p in v.str()?.rsplit(PATH_SEPARATOR).filter(|p| !p.is_empty() && !p.starts_with('-')) {
                match full_path(p) {
                    Ok(p) => {
                        it.path.retain(|x| *x != p);
                        it.path.insert(0, p);
                    }
                    Err(_) => it.warn("MATLAB:mpath:nameNonexistentOrNotADirectory", &format!("Name is nonexistent or not a directory: {p}")),
                }
            }
        }
        it.rescan();
        Ok(vec![])
    });
    def!(t, "rmpath", 1, 1, |it, a, n| {
        if let Ok(p) = full_path(a[0].str()?) {
            it.path.retain(|x| *x != p);
        }
        it.rescan();
        Ok(vec![])
    });
    def!(t, "genpath", 1, 1, |it, a, n| {
        let mut o = vec![];
        let mut q = vec![PathBuf::from(a[0].str()?)];
        while let Some(d) = q.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                if e.file_type().is_ok_and(|t| t.is_dir()) && !e.file_name().to_string_lossy().starts_with(['.', '@', '+']) {
                    q.push(e.path());
                }
            }
            o.push(d.display().to_string());
        }
        one(&*o.join(PATH_SEPARATOR))
    });
    def!(t, "path", 0, 0, |it, a, n| one(&*it.path.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(PATH_SEPARATOR)));
    def!(t, "type", 1, 1, |it, a, n| {
        let k = a[0].str()?;
        let p = it.find_file(k.trim_end_matches(".m")).unwrap_or_else(|| PathBuf::from(&k));
        let s = std::fs::read_to_string(&p).map_err(|_| MError::new("", format!("'{k}' not found.")))?;
        it.out(&format!("\n{s}\n"));
        Ok(vec![])
    });
    def!(t, "edit" | "open", 0, 1, |it, a, n| {
        if let Some(v) = a.first() {
            let k = v.str()?;
            if k.ends_with(".mdl") || k.ends_with(".slx") {
                return it.call("open_system", a, 0);
            }
            let p = it.find_file(k.trim_end_matches(".m")).unwrap_or_else(|| if k.contains('.') { PathBuf::from(&k) } else { PathBuf::from(format!("{k}.m")) });
            it.host.edit(&p);
        } else {
            it.host.edit(Path::new(""));
        }
        Ok(vec![])
    });
}
