//! HDF5 container: version 7.3 MAT-files and the h5read family.
//! Every address and length comes from the file, so all reads are checked and all loops are paid from a budget.
use super::matfile::{inflate, pack, sparse_from, utf16, utf16_join, NAMES, UNKNOWN_CLASS};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

const SIGNATURE: &[u8] = b"\x89HDF\r\n\x1a\n";
const NONE: usize = usize::MAX;
const DEPTH: usize = 200;

fn bad<T>() -> R<T> {
    err_id("MATLAB:load:unableToReadMatFile", "Unable to read the HDF5 data: the file is damaged or incomplete. Use an intact copy of the file.")
}
fn missing<T>(what: &str) -> R<T> {
    err_id("MATLAB:imagesci:hdf5:unsupported", format!("The file uses {what}, which cannot be read. Save the data again with standard types and gzip or no compression."))
}

// --- types and data ---
#[derive(Clone)]
enum Kind {
    Int { signed: bool },
    Float,
    Text { blanks: bool },
    Compound(Vec<(String, usize, Dt)>),
    Ref,
    Enum { base: Box<Dt>, logical: bool },
    Vlen { base: Box<Dt>, text: bool },
    Array(Vec<usize>, Box<Dt>),
    Other,
}
#[derive(Clone)]
struct Dt {
    size: usize,
    big: bool,
    kind: Kind,
}
impl Dt {
    fn class(&self) -> Option<Class> {
        Some(match (&self.kind, self.size) {
            (Kind::Float, 8) => Class::Double,
            (Kind::Float, _) => Class::Single,
            (Kind::Int { signed: true }, 1) => Class::Int8,
            (Kind::Int { signed: true }, 2) => Class::Int16,
            (Kind::Int { signed: true }, 4) => Class::Int32,
            (Kind::Int { signed: true }, _) => Class::Int64,
            (Kind::Int { .. }, 1) => Class::UInt8,
            (Kind::Int { .. }, 2) => Class::UInt16,
            (Kind::Int { .. }, 4) => Class::UInt32,
            (Kind::Int { .. }, _) => Class::UInt64,
            (Kind::Enum { logical: true, .. }, _) => Class::Logical,
            (Kind::Enum { base, .. }, _) => return base.class(),
            _ => return None,
        })
    }
    /// The class and type names shown by h5info.
    fn names(&self) -> (&'static str, String) {
        let end = if self.big { "BE" } else { "LE" };
        match &self.kind {
            Kind::Int { signed } => ("H5T_INTEGER", format!("H5T_STD_{}{}{end}", if *signed { 'I' } else { 'U' }, self.size * 8)),
            Kind::Float => ("H5T_FLOAT", format!("H5T_IEEE_F{}{end}", self.size * 8)),
            Kind::Text { .. } | Kind::Vlen { text: true, .. } => ("H5T_STRING", "H5T_STRING".into()),
            Kind::Compound(_) => ("H5T_COMPOUND", "H5T_COMPOUND".into()),
            Kind::Ref => ("H5T_REFERENCE", "H5T_REFERENCE".into()),
            Kind::Enum { .. } => ("H5T_ENUM", "H5T_ENUM".into()),
            Kind::Vlen { .. } => ("H5T_VLEN", "H5T_VLEN".into()),
            Kind::Array(..) => ("H5T_ARRAY", "H5T_ARRAY".into()),
            Kind::Other => ("H5T_OPAQUE", "H5T_OPAQUE".into()),
        }
    }
    fn numbers(&self, raw: &[u8]) -> R<Vec<f64>> {
        let n = self.size;
        let word = |c: &[u8]| c.iter().enumerate().fold(0u64, |w, (i, b)| w | (*b as u64) << (8 * if self.big { n - 1 - i } else { i }));
        let words = raw.chunks_exact(n.max(1)).map(word);
        Ok(match (&self.kind, n) {
            (Kind::Int { signed: true }, 1 | 2 | 4 | 8) => words.map(|w| ((w << (64 - 8 * n)) as i64 >> (64 - 8 * n)) as f64).collect(),
            (Kind::Int { .. }, 1 | 2 | 4 | 8) => words.map(|w| w as f64).collect(),
            (Kind::Float, 8) => words.map(f64::from_bits).collect(),
            (Kind::Float, 4) => words.map(|w| f32::from_bits(w as u32) as f64).collect(),
            (Kind::Float, 2) => words.map(|w| half(w as u16)).collect(),
            (Kind::Enum { base, .. }, _) => return base.numbers(raw),
            _ => return missing("an unusual number type"),
        })
    }
    /// Offsets of the parts of a complex number.
    fn complex(&self) -> Option<(&(String, usize, Dt), &(String, usize, Dt))> {
        match &self.kind {
            Kind::Compound(m) if m.len() == 2 && matches!((&*m[0].0, &*m[1].0), ("real", "imag") | ("r", "i")) && m.iter().all(|m| m.2.class().is_some()) => Some((&m[0], &m[1])),
            _ => None,
        }
    }
    fn pack(&self, v: &[f64]) -> R<Vec<u8>> {
        let Some(class) = self.class() else { return err("Only numeric datasets can be written.") };
        if class.is_float() && !matches!(self.size, 4 | 8) {
            return err("Half-precision datasets cannot be written. Create the dataset with the type 'single'.");
        }
        let v: Vec<f64> = v.iter().map(|x| class.fit(*x)).collect();
        let mut o = pack(&v, mi_type(if class == Class::Logical { Class::UInt8 } else { class }));
        if self.big {
            o.chunks_mut(self.size).for_each(|c| c.reverse());
        }
        Ok(o)
    }
}
fn half(w: u16) -> f64 {
    let (s, e, m) = (if w >> 15 == 1 { -1.0 } else { 1.0 }, (w >> 10 & 31) as i32, (w & 1023) as f64);
    s * match e {
        0 => m * 2f64.powi(-24),
        31 => if m == 0.0 { f64::INFINITY } else { f64::NAN },
        _ => (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    }
}
fn mi_type(c: Class) -> u32 {
    NAMES.iter().find(|n| n.0 == c).map_or(9, |n| n.2)
}
fn member(raw: &[u8], size: usize, m: &(String, usize, Dt)) -> Vec<u8> {
    raw.chunks_exact(size.max(1)).flat_map(|e| &e[m.1..m.1 + m.2.size]).copied().collect()
}

/// A dataset or attribute.
#[derive(Clone)]
struct Data {
    dt: Dt,
    /// The encoded type, for copying.
    code: Vec<u8>,
    /// Slowest dimension first, the reverse of MATLAB's order.
    dims: Vec<usize>,
    raw: Vec<u8>,
    /// File position of the values when they lie in one piece.
    at: Option<usize>,
}
impl Data {
    fn mdims(&self) -> Vec<usize> {
        match self.dims.len() {
            1 => vec![self.dims[0], 1],
            _ => norm_dims(self.dims.iter().rev().copied().collect()),
        }
    }
}

// --- reader ---
/// (type, position, length)
type Msg = (u16, usize, usize);
struct File<'a> {
    b: &'a [u8],
    base: usize,
    /// Bytes per address and per length.
    so: usize,
    sl: usize,
    root: usize,
    budget: Cell<usize>,
}
fn signature(b: &[u8]) -> Option<usize> {
    std::iter::once(0).chain((9..40).map(|k| 1usize << k)).take_while(|p| *p < b.len()).find(|p| b[*p..].starts_with(SIGNATURE))
}
pub fn is_hdf5(b: &[u8]) -> bool {
    signature(b).is_some()
}
fn pad8(n: usize) -> usize {
    n.saturating_add(7) & !7
}
/// Bytes needed to store numbers up to `n`.
fn enc_size(n: usize) -> usize {
    n.max(1).ilog2() as usize / 8 + 1
}
fn fletcher32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (0u32, 0u32);
    for c in d.chunks(2) {
        a = (a + ((c[0] as u32) << 8 | c.get(1).copied().unwrap_or(0) as u32)) % 65535;
        b = (b + a) % 65535;
    }
    b << 16 | a
}
impl<'a> File<'a> {
    fn open(b: &'a [u8]) -> R<Self> {
        let Some(s) = signature(b) else { return err_id("MATLAB:imagesci:hdf5:notHDF5", "The file is not an HDF5 file.") };
        let mut f = File { b, base: s, so: 8, sl: 8, root: 0, budget: Cell::new((1usize << 29).saturating_add(b.len().saturating_mul(1100))) };
        let v = f.u(s + 8, 1)?;
        let sizes = if v < 2 { s + 13 } else { s + 9 };
        (f.so, f.sl) = (f.u(sizes, 1)?, f.u(sizes + 1, 1)?);
        if !matches!(f.so, 2 | 4 | 8) || !matches!(f.sl, 2 | 4 | 8) {
            return bad();
        }
        f.root = match v {
            0 | 1 => f.addr(s + 24 + 4 * v + 5 * f.so)?,
            2 | 3 => f.addr(s + 12 + 3 * f.so)?,
            _ => return missing("a newer HDF5 superblock"),
        };
        Ok(f)
    }
    fn step(&self, n: usize) -> R<()> {
        match self.budget.get().checked_sub(n) {
            Some(x) => {
                self.budget.set(x);
                Ok(())
            }
            None => err("The HDF5 file describes more data than it can hold. Use an intact copy of the file."),
        }
    }
    fn get(&self, p: usize, n: usize) -> R<&'a [u8]> {
        match p.checked_add(n).and_then(|e| self.b.get(p..e)) {
            Some(x) => Ok(x),
            None => bad(),
        }
    }
    /// Little-endian number of n bytes.
    fn u(&self, p: usize, n: usize) -> R<usize> {
        Ok(self.get(p, n)?.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize))
    }
    fn len(&self, p: usize) -> R<usize> {
        self.u(p, self.sl)
    }
    /// An address as a position in the file; NONE when undefined.
    fn addr(&self, p: usize) -> R<usize> {
        let x = self.get(p, self.so)?;
        Ok(if x.iter().all(|b| *b == 255) { NONE } else { self.base.saturating_add(self.u(p, self.so)?) })
    }
    fn magic(&self, p: usize, m: &[u8]) -> R<()> {
        self.step(256)?;
        if self.get(p, 4)? == m { Ok(()) } else { bad() }
    }

    /// Messages of an object header.
    fn header(&self, p: usize) -> R<Vec<Msg>> {
        // Shared messages live in the header of another object.
        self.messages(p)?.into_iter().map(|(m, shared)| if shared { self.shared(m.1, m.0) } else { Ok(m) }).collect()
    }
    fn messages(&self, p: usize) -> R<Vec<(Msg, bool)>> {
        self.step(256)?;
        let v2 = self.get(p, 4)? == b"OHDR";
        let (mut todo, mut out) = (vec![], vec![]);
        let mut order = 0;
        if v2 {
            let fl = self.u(p + 5, 1)?;
            order = if fl & 4 != 0 { 2 } else { 0 };
            let q = p + 6 + if fl & 32 != 0 { 16 } else { 0 } + if fl & 16 != 0 { 4 } else { 0 };
            let w = 1 << (fl & 3);
            todo.push((q + w, self.u(q, w)?));
        } else {
            if self.u(p, 1)? != 1 {
                return bad();
            }
            todo.push((p + 16, self.u(p + 8, 4)?));
        }
        let head = if v2 { 4 + order } else { 8 };
        while let Some((mut q, n)) = todo.pop() {
            self.step(256)?;
            self.get(q, n)?;
            let end = q + n;
            while q + head <= end {
                let (ty, n, fl) = if v2 { (self.u(q, 1)?, self.u(q + 1, 2)?, self.u(q + 3, 1)?) } else { (self.u(q, 2)?, self.u(q + 2, 2)?, self.u(q + 4, 1)?) };
                q += head;
                if q + n > end {
                    return bad();
                }
                self.step(16)?;
                match ty {
                    0x10 => {
                        let (a, l) = (self.addr(q)?, self.len(q + self.so)?);
                        if v2 {
                            self.magic(a, b"OCHK")?;
                            todo.push((a + 4, l.saturating_sub(8)));
                        } else {
                            todo.push((a, l));
                        }
                    }
                    _ => out.push(((ty as u16, q, n), fl & 2 != 0)),
                }
                q += n;
            }
        }
        Ok(out)
    }
    fn shared(&self, p: usize, ty: u16) -> R<Msg> {
        self.step(1 << 16)?;
        let a = match (self.u(p, 1)?, self.u(p + 1, 1)?) {
            (1, _) => self.addr(p + 8)?,
            (3, 1) => return missing("a table of shared messages"),
            _ => self.addr(p + 2)?,
        };
        // Only unshared messages count there, so that no ring can form.
        match self.messages(a)?.into_iter().find(|(m, shared)| m.0 == ty && !shared) {
            Some((m, _)) => Ok(m),
            None => bad(),
        }
    }

    fn dataspace(&self, p: usize) -> R<(Vec<usize>, Vec<usize>)> {
        let (v, n, fl) = (self.u(p, 1)?, self.u(p + 1, 1)?, self.u(p + 2, 1)?);
        let q = match v {
            1 => p + 8,
            2 if self.u(p + 3, 1)? == 2 => return Ok((vec![0], vec![0])),
            2 => p + 4,
            _ => return bad(),
        };
        if n > 32 {
            return bad();
        }
        let list = |q: usize| (0..n).map(|i| self.len(q + i * self.sl)).collect::<R<Vec<_>>>();
        let d = list(q)?;
        let max = if fl & 1 != 0 { list(q + n * self.sl)? } else { d.clone() };
        check_size(&d)?;
        Ok((d, max))
    }
    /// Decode a type; `p` moves behind it.
    fn datatype(&self, p: &mut usize, depth: usize) -> R<Dt> {
        self.step(16)?;
        if depth > 8 {
            return bad();
        }
        let q = *p;
        let (cv, bits, size) = (self.u(q, 1)?, self.u(q + 1, 3)?, self.u(q + 4, 4)?);
        let (class, ver) = (cv & 15, cv >> 4);
        if size == 0 && class != 3 {
            return bad();
        }
        *p += 8;
        let name = |p: &mut usize, padded: bool| -> R<String> {
            let r = self.get(*p, self.b.len().saturating_sub(*p))?;
            let Some(n) = r.iter().position(|b| *b == 0) else { return bad() };
            self.step(n)?;
            *p += if padded { pad8(n + 1) } else { n + 1 };
            Ok(String::from_utf8_lossy(&r[..n]).into_owned())
        };
        let kind = match class {
            0 | 1 | 4 => {
                let whole = self.u(q + 8, 2)? == 0 && self.u(q + 10, 2)? == size * 8;
                *p += if class == 1 { 12 } else { 4 };
                match class {
                    _ if !whole => Kind::Other,
                    1 if matches!(size, 2 | 4 | 8) => Kind::Float,
                    0 | 4 if matches!(size, 1 | 2 | 4 | 8) => Kind::Int { signed: class == 0 && bits & 8 != 0 },
                    _ => Kind::Other,
                }
            }
            2 => {
                *p += 2;
                Kind::Other
            }
            3 => Kind::Text { blanks: bits & 15 == 2 },
            5 => {
                *p += pad8(bits & 255);
                Kind::Other
            }
            6 => {
                let mut m = vec![];
                for _ in 0..bits & 0xffff {
                    let n = name(p, ver < 3)?;
                    let w = if ver < 3 { 4 } else { enc_size(size) };
                    let at = self.u(*p, w)?;
                    *p += w;
                    let mut many = 1;
                    if ver == 1 {
                        let nd = self.u(*p, 1)?;
                        for i in 0..nd.min(4) {
                            many *= self.u(*p + 12 + 4 * i, 4)?.min(1 << 20);
                        }
                        *p += 28;
                    }
                    let mut t = self.datatype(p, depth + 1)?;
                    if many != 1 {
                        t = Dt { size: t.size.saturating_mul(many), big: false, kind: Kind::Other };
                    }
                    if at.checked_add(t.size).is_none_or(|e| e > size) {
                        return bad();
                    }
                    m.push((n, at, t));
                }
                Kind::Compound(m)
            }
            7 if bits & 15 == 0 && size == self.so => Kind::Ref,
            7 => Kind::Other,
            8 => {
                let base = self.datatype(p, depth + 1)?;
                let n = bits & 0xffff;
                let names = (0..n).map(|_| name(p, ver < 3)).collect::<R<Vec<_>>>()?;
                *p = p.saturating_add(n.saturating_mul(base.size));
                if base.size != size {
                    return bad();
                }
                Kind::Enum { base: Box::new(base), logical: names == ["FALSE", "TRUE"] }
            }
            9 => {
                if size != self.so + 8 {
                    return bad();
                }
                Kind::Vlen { base: Box::new(self.datatype(p, depth + 1)?), text: bits & 15 == 1 }
            }
            10 => {
                let n = self.u(*p, 1)?;
                *p += if ver < 3 { 4 } else { 1 };
                let d = (0..n).map(|i| self.u(*p + 4 * i, 4)).collect::<R<Vec<_>>>()?;
                *p += if ver < 3 { 8 * n } else { 4 * n };
                let base = self.datatype(p, depth + 1)?;
                if d.iter().try_fold(base.size, |s, x| s.checked_mul(*x)) != Some(size) {
                    return bad();
                }
                Kind::Array(d, Box::new(base))
            }
            _ => Kind::Other,
        };
        Ok(Dt { size, big: bits & 1 != 0 && matches!(class, 0 | 1 | 4), kind })
    }
    fn data(&self, at: usize, mut dims: Vec<usize>, raw: impl FnOnce(usize) -> R<(Vec<u8>, Option<usize>)>) -> R<Data> {
        let mut p = at;
        let mut dt = self.datatype(&mut p, 0)?;
        let code = self.get(at, p.saturating_sub(at))?.to_vec();
        let Some(n) = dims.iter().try_fold(dt.size, |s, x| s.checked_mul(*x)) else { return bad() };
        self.step(n)?;
        let (raw, at) = raw(n)?;
        while let Kind::Array(d, base) = dt.kind {
            dims.extend(d);
            dt = *base;
        }
        check_size(&dims)?;
        Ok(Data { dt, code, dims, raw, at })
    }

    fn attributes(&self, m: &[Msg]) -> R<Vec<(String, Data)>> {
        let mut at: Vec<usize> = m.iter().filter(|m| m.0 == 0xc).map(|m| m.1).collect();
        for (_, p, _) in m.iter().filter(|m| m.0 == 0x15) {
            at.extend(self.dense(*p, 2, 8)?);
        }
        at.into_iter()
            .map(|p| {
                let (v, fl) = (self.u(p, 1)?, self.u(p + 1, 1)?);
                let (n, t, s) = (self.u(p + 2, 2)?, self.u(p + 4, 2)?, self.u(p + 6, 2)?);
                let pad = |n: usize| if v == 1 { pad8(n) } else { n };
                let q = p + if v == 3 { 9 } else { 8 };
                let name = String::from_utf8_lossy(self.get(q, n)?).trim_end_matches('\0').to_string();
                let (tp, sp) = (q + pad(n), q + pad(n) + pad(t));
                let ty = if v > 1 && fl & 1 != 0 { self.shared(tp, 3)?.1 } else { tp };
                let sh = if v > 1 && fl & 2 != 0 { self.shared(sp, 1)?.1 } else { sp };
                Ok((name, self.data(ty, self.dataspace(sh)?.0, |len| Ok((self.get(sp + pad(s), len)?.to_vec(), None)))?))
            })
            .collect()
    }
    /// Child names and header positions of a group.
    fn links(&self, m: &[Msg]) -> R<Vec<(String, usize)>> {
        let mut out = vec![];
        let mut at = vec![];
        for (ty, p, _) in m {
            match ty {
                6 => at.push(*p),
                2 => at.extend(self.dense(*p, 8, 5)?),
                0x11 => {
                    let h = self.addr(p + self.so)?;
                    self.magic(h, b"HEAP")?;
                    let (n, names) = (self.len(h + 8)?, self.addr(h + 8 + 2 * self.sl)?);
                    let names = self.get(names, n)?;
                    let mut nodes = vec![];
                    self.btree1(self.addr(*p)?, 0, self.sl, None, &mut |_, a| {
                        nodes.push(a);
                        Ok(())
                    })?;
                    for s in nodes {
                        self.magic(s, b"SNOD")?;
                        for i in 0..self.u(s + 6, 2)? {
                            let e = s + 8 + i * (2 * self.so + 24);
                            let Some(r) = names.get(self.u(e, self.so)?..) else { return bad() };
                            let r = &r[..r.iter().position(|b| *b == 0).unwrap_or(r.len())];
                            self.step(16 + r.len())?;
                            // Kind 2 marks a symbolic link.
                            if self.u(e + 2 * self.so, 4)? != 2 {
                                out.push((String::from_utf8_lossy(r).into_owned(), self.addr(e + self.so)?));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        for p in at {
            let fl = self.u(p + 1, 1)?;
            let mut q = p + 2;
            let hard = fl & 8 == 0 || self.u(q, 1)? == 0;
            q += (fl >> 3 & 1) + if fl & 4 != 0 { 8 } else { 0 } + (fl >> 4 & 1);
            let w = 1 << (fl & 3);
            let n = self.u(q, w)?;
            let name = String::from_utf8_lossy(self.get(q + w, n)?).into_owned();
            self.step(16 + n)?;
            if hard {
                out.push((name, self.addr(q + w + n)?));
            }
        }
        out.sort();
        Ok(out)
    }
    fn is_group(m: &[Msg]) -> bool {
        m.iter().any(|m| matches!(m.0, 2 | 6 | 0x11))
    }
    /// Walk a version 1 B-tree: `f` gets the key position and the child of every leaf entry.
    fn btree1(&self, p: usize, ty: usize, key: usize, level: Option<usize>, f: &mut dyn FnMut(usize, usize) -> R<()>) -> R<()> {
        self.magic(p, b"TREE")?;
        let l = self.u(p + 5, 1)?;
        // Levels must fall on the way down, which also rules out rings.
        if self.u(p + 4, 1)? != ty || level.is_some_and(|x| x != l + 1) {
            return bad();
        }
        for i in 0..self.u(p + 6, 2)? {
            let k = p + 8 + 2 * self.so + i * (key + self.so);
            let c = self.addr(k + key)?;
            if l > 0 { self.btree1(c, ty, key, Some(l), f)? } else { f(k, c)? }
        }
        Ok(())
    }
    /// Records of a version 2 B-tree as (position, length).
    fn btree2(&self, p: usize, ty: usize) -> R<Vec<(usize, usize)>> {
        self.magic(p, b"BTHD")?;
        let (node, rec, depth) = (self.u(p + 6, 4)?, self.u(p + 10, 2)?, self.u(p + 12, 2)?);
        if self.u(p + 5, 1)? != ty || node < 32 || rec == 0 || depth > 16 {
            return bad();
        }
        let most = (node - 10) / rec;
        let w = enc_size(most);
        // Bytes of the total record count below a node of each level.
        let (mut total, mut wide) = (most, vec![0]);
        for _ in 0..depth {
            let ptr = self.so + w + wide.last().unwrap();
            let n = (node - 10).saturating_sub(ptr) / (rec + ptr);
            total = (n + 1).saturating_mul(total).saturating_add(n);
            wide.push(enc_size(total));
        }
        let mut out = vec![];
        let root = self.addr(p + 16)?;
        let mut todo = if root == NONE { vec![] } else { vec![(root, self.u(p + 16 + self.so, 2)?, depth)] };
        while let Some((q, n, d)) = todo.pop() {
            self.magic(q, if d > 0 { b"BTIN" } else { b"BTLF" })?;
            self.get(q, (6usize).saturating_add(n.saturating_mul(rec)))?;
            self.step(n * 16)?;
            out.extend((0..n).map(|i| (q + 6 + i * rec, rec)));
            if d > 0 {
                let ptr = self.so + w + wide[d - 1];
                for i in 0..=n {
                    let c = q + 6 + n * rec + i * ptr;
                    todo.push((self.addr(c)?, self.u(c + self.so, w)?, d - 1));
                }
            }
        }
        Ok(out)
    }
    /// Messages kept in a fractal heap; `p` is the link or attribute info message.
    fn dense(&self, p: usize, order: usize, ty: usize) -> R<Vec<usize>> {
        let q = p + 2 + if self.u(p + 1, 1)? & 1 != 0 { order } else { 0 };
        let (h, tree) = (self.addr(q)?, self.addr(q + self.so)?);
        if h == NONE || tree == NONE {
            return Ok(vec![]);
        }
        self.magic(h, b"FRHP")?;
        let (so, sl) = (self.so, self.sl);
        if self.u(h + 7, 2)? != 0 {
            return missing("compressed groups");
        }
        let t = h + 14 + 10 * sl + 2 * so;
        let max = self.u(h + 10, 4)?;
        let (width, start, direct, bits) = (self.u(t, 2)?, self.len(t + 2)?, self.len(t + 2 + sl)?, self.u(t + 2 + 2 * sl, 2)?);
        let root = self.addr(t + 6 + 2 * sl)?;
        let rows = self.u(t + 6 + 2 * sl + so, 2)?;
        if width == 0 || width > 1024 || !start.is_power_of_two() || !direct.is_power_of_two() || direct < start || bits > 64 {
            return bad();
        }
        let ow = bits.div_ceil(8);
        let lw = (direct.ilog2() as usize).div_ceil(8).min(enc_size(max));
        let direct_rows = (direct.ilog2() - start.ilog2()) as usize + 2;
        let mut out = vec![];
        for (r, _) in self.btree2(tree, ty)? {
            // Link records start with a hash, attribute records with the heap ID.
            let id = if ty == 5 { r + 4 } else { r };
            let fl = self.u(id, 1)?;
            match fl >> 4 & 3 {
                0 => {
                    let (mut off, n) = (self.u(id + 1, ow)?, self.u(id + 1 + ow, lw)?);
                    let (mut block, mut rows) = (root, rows);
                    while rows > 0 {
                        self.magic(block, b"FHIB")?;
                        let (mut e, mut row) = (block + 5 + so + ow, 0);
                        let size = |row: usize| start.checked_shl(row.saturating_sub(1) as u32).unwrap_or(0);
                        while row < rows && off >= size(row).saturating_mul(width) {
                            off -= size(row) * width;
                            e += width * so;
                            row += 1;
                        }
                        if row >= rows || size(row) == 0 {
                            return bad();
                        }
                        block = self.addr(e + off / size(row) * so)?;
                        off %= size(row);
                        rows = if row < direct_rows { 0 } else { ((size(row) / start).max(1).ilog2() as usize).saturating_sub(width.ilog2() as usize) + 1 };
                    }
                    self.magic(block, b"FHDB")?;
                    let p = block.saturating_add(off);
                    self.get(p, n)?;
                    out.push(p);
                }
                2 => out.push(id + 1),
                _ => return missing("very large attributes"),
            }
        }
        Ok(out)
    }

    fn dataset(&self, m: &[Msg]) -> R<Data> {
        let find = |t: u16| m.iter().find(|m| m.0 == t);
        let (Some(ty), Some(sp), Some(lay)) = (find(3), find(1), find(8)) else { return bad() };
        let (dims, max) = self.dataspace(sp.1)?;
        let p = lay.1;
        let v = self.u(p, 1)?;
        let elem = self.u(ty.1 + 4, 4)?;
        let fill = |n: usize| -> R<Vec<u8>> {
            let f = match find(5) {
                Some((_, p, _)) => match self.u(*p, 1)? {
                    1 | 2 if self.u(p + 3, 1)? != 0 => Some(p + 4),
                    3.. if self.u(p + 1, 1)? & 32 != 0 => Some(p + 2),
                    _ => None,
                },
                None => None,
            };
            match f {
                Some(q) if elem > 0 && self.u(q, 4)? == elem => Ok(self.get(q + 4, elem)?.iter().copied().cycle().take(n).collect()),
                _ => Ok(vec![0; n]),
            }
        };
        let contiguous = |a: usize, n: usize| if a == NONE || n == 0 { Ok((fill(n)?, None)) } else { Ok((self.get(a, n)?.to_vec(), Some(a))) };
        // Versions 1 and 2 give the class after the dimension count, later ones before it.
        let class = self.u(p + if v < 3 { 2 } else { 1 }, 1)?;
        self.data(ty.1, dims.clone(), |n| match (v, class) {
            (1 | 2, 0) => contiguous(p + 12 + 4 * self.u(p + 1, 1)?, n),
            (1 | 2, 1) => contiguous(self.addr(p + 8)?, n),
            (3.., 0) => contiguous(p + 4, n),
            (3.., 1) => contiguous(self.addr(p + 2)?, n),
            (_, 2) => Ok((self.chunks(p, v, &dims, &max, elem, find(0xb).map(|m| m.1), fill(n)?)?, None)),
            _ => missing("a virtual dataset"),
        })
    }
    /// Fill `out` from the chunks of a dataset.
    fn chunks(&self, p: usize, v: usize, dims: &[usize], max: &[usize], elem: usize, filters: Option<usize>, mut out: Vec<u8>) -> R<Vec<u8>> {
        let nd = dims.len();
        let (rank, w, q) = match v {
            1 | 2 => (self.u(p + 1, 1)?, 4, p + 8 + self.so),
            3 => (self.u(p + 2, 1)?, 4, p + 3 + self.so),
            _ => (self.u(p + 3, 1)?, self.u(p + 4, 1)?, p + 5),
        };
        if rank != nd + 1 || nd == 0 || w > 8 {
            return bad();
        }
        let c = (0..nd).map(|i| self.u(q + i * w, w)).collect::<R<Vec<_>>>()?;
        let Some(size) = c.iter().try_fold(elem, |s, x| s.checked_mul(*x)).filter(|s| *s > 0) else { return bad() };
        if out.is_empty() {
            return Ok(out);
        }
        let filters = filters.map_or(Ok(vec![]), |p| self.filters(p))?;
        let grid: Vec<usize> = max.iter().zip(dims).zip(&c).map(|((m, d), c)| if *m == NONE { *d } else { *m.max(d) }.div_ceil(*c)).collect();
        // Chunk number to position, last dimension fastest.
        let place = |mut k: usize| -> Vec<usize> {
            let mut o = vec![0; nd];
            for i in (0..nd).rev() {
                o[i] = (k % grid[i]).saturating_mul(c[i]);
                k /= grid[i];
            }
            o
        };
        // (offset, position, stored bytes, skipped filters)
        let mut list: Vec<(Vec<usize>, usize, usize, usize)> = vec![];
        if v < 4 {
            let a = self.addr(if v == 3 { p + 3 } else { p + 8 })?;
            if a != NONE {
                self.btree1(a, 1, 8 + 8 * rank, None, &mut |k, a| {
                    self.step(16)?;
                    list.push(((0..nd).map(|i| self.u(k + 8 + 8 * i, 8)).collect::<R<_>>()?, a, self.u(k, 4)?, self.u(k + 4, 4)?));
                    Ok(())
                })?;
            }
        } else {
            let mut q = q + rank * w;
            let (fl, index) = (self.u(p + 2, 1)?, self.u(q, 1)?);
            q += 1;
            let whole = if filters.is_empty() { Some(size) } else { None };
            // Entries hold an address and, with filters, the stored size and mask.
            let entry = |e: usize, n: usize| -> R<(usize, usize, usize)> {
                match whole {
                    Some(s) => Ok((self.addr(e)?, s, 0)),
                    None => { let l = n.saturating_sub(self.so + 4); Ok((self.addr(e)?, self.u(e + self.so, l.min(8))?, self.u(e + self.so + l, 4)?)) }
                }
            };
            match index {
                1 => {
                    let (n, mask) = if fl & 2 != 0 { let r = (self.len(q)?, self.u(q + self.sl, 4)?); q += self.sl + 4; r } else { (size, 0) };
                    list.push((vec![0; nd], self.addr(q)?, n, mask));
                }
                2 => {
                    let a = self.addr(q)?;
                    let n = grid.iter().try_fold(1usize, |s, x| s.checked_mul(*x)).unwrap_or(NONE);
                    if a != NONE {
                        for k in 0..n {
                            let at = a.saturating_add(k.saturating_mul(size));
                            self.step(16)?;
                            self.get(at, size)?;
                            list.push((place(k), at, size, 0));
                        }
                    }
                }
                3 => {
                    let h = self.addr(q + 1)?;
                    if h != NONE {
                        self.magic(h, b"FAHD")?;
                        let (es, bits, n, d) = (self.u(h + 6, 1)?, self.u(h + 7, 1)?, self.len(h + 8)?, self.addr(h + 8 + self.sl)?);
                        if d != NONE {
                            self.magic(d, b"FADB")?;
                            let page = 1usize.checked_shl(bits as u32).unwrap_or(NONE);
                            let first = d + 6 + self.so;
                            // Long arrays come in pages, each with a checksum behind it and a bit that says it was written.
                            let map = if n > page { n.div_ceil(page).div_ceil(8) + 4 } else { 0 };
                            for k in 0..n {
                                self.step(16)?;
                                let pg = k / page;
                                if map > 0 && self.u(first + pg / 8, 1)? >> (7 - pg % 8) & 1 == 0 {
                                    continue;
                                }
                                let (a, s, mask) = entry(first + map + k * es + pg * 4, es)?;
                                list.push((place(k), a, s, mask));
                            }
                        }
                    }
                }
                5 => {
                    let a = self.addr(q + 6)?;
                    if a != NONE {
                        for (r, n) in self.btree2(a, if whole.is_some() { 10 } else { 11 })? {
                            let l = n.saturating_sub(8 * nd);
                            let (a, s, mask) = entry(r, l)?;
                            list.push(((0..nd).map(|i| Ok(self.u(r + l + 8 * i, 8)?.saturating_mul(c[i]))).collect::<R<_>>()?, a, s, mask));
                        }
                    }
                }
                4 => {
                    let h = self.addr(q + 5)?;
                    if h != NONE {
                        // The dimension that can grow counts slowest.
                        let free = max.iter().position(|m| *m == NONE).unwrap_or(0);
                        let mut order: Vec<usize> = (0..nd).filter(|i| *i != free).collect();
                        order.insert(0, free);
                        self.extensible(h, &mut |k, e, n| {
                            let (a, s, mask) = entry(e, n)?;
                            let (mut k, mut o) = (k, vec![0; nd]);
                            for i in order.iter().rev() {
                                o[*i] = (k % grid[*i]).saturating_mul(c[*i]);
                                k /= grid[*i];
                            }
                            list.push((o, a, s, mask));
                            Ok(())
                        })?;
                    }
                }
                _ => return missing("an unknown chunk index"),
            }
        }
        let row = c[nd - 1] * elem;
        for (o, a, n, mask) in list {
            if a == NONE || o.iter().zip(dims).any(|(o, d)| o >= d) {
                continue;
            }
            // Newer files may leave chunks that stick out of the dataset unfiltered.
            let plain = v > 3 && self.u(p + 2, 1)? & 1 != 0 && (0..nd).any(|i| o[i].saturating_add(c[i]) > dims[i]);
            self.step(size)?;
            let mut d = self.get(a, n)?.to_vec();
            for (i, (id, arg)) in filters.iter().enumerate().rev() {
                if !plain && mask >> i & 1 == 0 {
                    d = self.unfilter(*id, *arg, d)?;
                }
            }
            if d.len() < size {
                return bad();
            }
            let last = (dims[nd - 1] - o[nd - 1]).min(c[nd - 1]) * elem;
            'rows: for (r, src) in d[..size].chunks_exact(row).enumerate() {
                let (mut k, mut at, mut stride) = (r, o[nd - 1], dims[nd - 1]);
                for i in (0..nd - 1).rev() {
                    let x = o[i] + k % c[i];
                    if x >= dims[i] {
                        continue 'rows;
                    }
                    at += x * stride;
                    stride *= dims[i];
                    k /= c[i];
                }
                out[at * elem..at * elem + last].copy_from_slice(&src[..last]);
            }
        }
        Ok(out)
    }
    /// Walk an extensible array; `f` gets the number, position and size of every element.
    fn extensible(&self, h: usize, f: &mut dyn FnMut(usize, usize, usize) -> R<()>) -> R<()> {
        self.magic(h, b"EAHD")?;
        let b = |i: usize| self.u(h + 6 + i, 1);
        let (es, bits, inside, least, ptrs, page) = (b(0)?, b(1)?, b(2)?, b(3)?, b(4)?, b(5)?);
        let count = self.len(h + 12 + 4 * self.sl)?;
        let index = self.addr(h + 12 + 6 * self.sl)?;
        if es == 0 || bits > 63 || page > 63 || !least.is_power_of_two() || !ptrs.is_power_of_two() {
            return bad();
        }
        if index == NONE {
            return Ok(());
        }
        self.magic(index, b"EAIB")?;
        let (page, wide) = (1usize << page, bits.div_ceil(8));
        let mut k = 0;
        let mut run = |k: &mut usize, at: usize, n: usize| -> R<()> {
            for i in 0..n.min(count - *k) {
                self.step(16)?;
                f(*k + i, at + i * es, es)?;
            }
            *k += n.min(count - *k);
            Ok(())
        };
        let mut at = index + 6 + self.so;
        run(&mut k, at, inside)?;
        at += inside * es;
        // The first groups of data blocks hang on the index block, the later ones on blocks of their own.
        let near = 2 * ptrs.ilog2() as usize;
        for g in 0..64usize {
            if k >= count {
                break;
            }
            let (blocks, n) = (1usize << (g / 2), least.saturating_mul(1 << g.div_ceil(2)));
            let paged = n > page;
            let bits = if paged { (n / page).div_ceil(8) } else { 0 };
            let (mut list, mut map) = (at, None);
            if g < near {
                at += blocks * self.so;
            } else {
                let s = self.addr(at)?;
                at += self.so;
                if s == NONE {
                    k = k.saturating_add(blocks.saturating_mul(n)).min(count);
                    continue;
                }
                self.magic(s, b"EASB")?;
                list = s + 6 + self.so + wide;
                map = Some(list).filter(|_| paged);
                list = list.saturating_add(bits.saturating_mul(blocks));
            }
            for i in 0..blocks {
                if k >= count {
                    break;
                }
                let d = self.addr(list + i * self.so)?;
                if d == NONE {
                    k = k.saturating_add(n).min(count);
                    continue;
                }
                self.magic(d, b"EADB")?;
                let first = d + 6 + self.so + wide;
                if !paged {
                    run(&mut k, first, n)?;
                    continue;
                }
                for pg in 0..n / page {
                    self.step(16)?;
                    let set = map.map_or(Ok(1), |m| Ok(self.u(m + i * bits + pg / 8, 1)? >> (7 - pg % 8) & 1))?;
                    if set == 0 { k = k.saturating_add(page).min(count) } else { run(&mut k, first + 4 + pg * (page * es + 4), page)? }
                    if k >= count {
                        break;
                    }
                }
            }
        }
        Ok(())
    }
    /// Filters as (number, first parameter).
    fn filters(&self, p: usize) -> R<Vec<(usize, usize)>> {
        let v = self.u(p, 1)?;
        let mut q = p + if v == 1 { 8 } else { 2 };
        let mut o = vec![];
        for _ in 0..self.u(p + 1, 1)?.min(32) {
            let id = self.u(q, 2)?;
            let named = v == 1 || id >= 256;
            let n = if named { self.u(q + 2, 2)? } else { 0 };
            q += if named { 4 } else { 2 };
            let k = self.u(q + 2, 2)?;
            q += 4 + if v == 1 { pad8(n) } else { n };
            o.push((id, if k > 0 { self.u(q, 4)? } else { 0 }));
            q += 4 * k + if v == 1 && k % 2 == 1 { 4 } else { 0 };
        }
        Ok(o)
    }
    fn unfilter(&self, id: usize, arg: usize, mut d: Vec<u8>) -> R<Vec<u8>> {
        match id {
            1 => match inflate(d.get(2..).unwrap_or(&[])) {
                Some(o) => {
                    self.step(o.len())?;
                    Ok(o)
                }
                None => bad(),
            },
            2 => {
                let n = d.len() / arg.max(1);
                if arg > 1 && n > 1 {
                    let s = d.clone();
                    for i in 0..n {
                        for k in 0..arg {
                            d[i * arg + k] = s[k * n + i];
                        }
                    }
                }
                Ok(d)
            }
            3 => {
                let Some(n) = d.len().checked_sub(4) else { return bad() };
                let sum = u32::from_le_bytes(d[n..].try_into().unwrap());
                d.truncate(n);
                if fletcher32(&d) != sum {
                    return err("A checksum in the HDF5 file does not match: the data is damaged. Use an intact copy of the file.");
                }
                Ok(d)
            }
            4 => missing("szip compression"),
            32000 => missing("LZF compression"),
            _ => missing(&format!("compression filter {id}")),
        }
    }

    /// The bytes behind every element of a variable-length type.
    fn pieces(&self, d: &Data) -> R<Vec<&'a [u8]>> {
        let Kind::Vlen { base, .. } = &d.dt.kind else { return bad() };
        d.raw
            .chunks_exact(self.so + 8)
            .map(|e| {
                let u = |r: &[u8]| r.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize);
                let (n, a, i) = (u(&e[..4]), u(&e[4..4 + self.so]), u(&e[4 + self.so..]));
                let Some(n) = n.checked_mul(base.size) else { return bad() };
                if n == 0 {
                    return Ok(&self.b[..0]);
                }
                let h = self.base.saturating_add(a);
                self.magic(h, b"GCOL")?;
                let end = h.saturating_add(self.len(h + 8)?).min(self.b.len());
                let mut q = h + 8 + self.sl;
                while q < end {
                    self.step(16)?;
                    let (k, l) = (self.u(q, 2)?, self.len(q + 8)?);
                    if k == i {
                        return if l < n { bad() } else { self.get(q + 8 + self.sl, n) };
                    }
                    if k == 0 {
                        break;
                    }
                    q = q.saturating_add(8 + self.sl).saturating_add(pad8(l));
                }
                bad()
            })
            .collect()
    }
    fn texts(&self, d: &Data) -> R<Option<Vec<String>>> {
        let text = |b: &[u8]| String::from_utf8_lossy(b.split(|b| *b == 0).next().unwrap_or(&[])).into_owned();
        Ok(Some(match &d.dt.kind {
            Kind::Text { .. } if d.dt.size == 0 => vec![String::new(); d.dims.iter().product()],
            Kind::Text { blanks } => d.raw.chunks_exact(d.dt.size).map(|b| { let s = text(b); if *blanks { s.trim_end().to_string() } else { s } }).collect(),
            // MATLAB keeps field names as lists of one-byte strings.
            Kind::Vlen { base, text: t } if *t || matches!(base.kind, Kind::Text { .. }) && base.size == 1 => self.pieces(d)?.into_iter().map(text).collect(),
            _ => return Ok(None),
        }))
    }
    fn refs(&self, d: &Data, depth: usize) -> R<Vec<Value>> {
        d.raw
            .chunks_exact(self.so)
            .map(|r| {
                let a = r.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize);
                if a == 0 { Ok(Value::empty()) } else { self.value(self.base.saturating_add(a), depth + 1) }
            })
            .collect()
    }
    /// A dataset without MATLAB's attributes.
    fn plain(&self, d: &Data, depth: usize) -> R<Value> {
        let dims = d.mdims();
        if let Some(s) = self.texts(d)? {
            return Ok(Arr::new(dims, s).into());
        }
        if let Some((re, im)) = d.dt.complex() {
            let class = re.2.class().unwrap();
            let part = |m| re.2.numbers(&member(&d.raw, d.dt.size, m));
            return Ok(Tensor { dims, re: part(re)?, im: Some(im.2.numbers(&member(&d.raw, d.dt.size, im))?), class }.into());
        }
        Ok(match &d.dt.kind {
            Kind::Ref => Arr::new(dims, self.refs(d, depth)?).into(),
            Kind::Vlen { base, .. } => {
                let c = self.pieces(d)?.into_iter().map(|b| self.plain(&Data { dt: (**base).clone(), code: vec![], dims: vec![b.len() / base.size.max(1)], raw: b.to_vec(), at: None }, depth)).collect::<R<Vec<_>>>()?;
                Arr::new(dims, c).into()
            }
            Kind::Compound(m) => {
                let mut s = StructArr::new();
                for m in m {
                    let mut dt = m.2.clone();
                    let mut dims = d.dims.clone();
                    while let Kind::Array(e, base) = dt.kind {
                        dims.extend(e);
                        dt = *base;
                    }
                    let raw = member(&d.raw, d.dt.size, m);
                    self.step(raw.len())?;
                    s.set(&m.0, self.plain(&Data { dt, code: vec![], dims, raw, at: None }, depth)?);
                }
                s.into()
            }
            _ => match d.dt.class() {
                Some(c) => Tensor::with_class(dims, d.dt.numbers(&d.raw)?, c).into(),
                None => return missing("an unusual data type"),
            },
        })
    }
    /// A variable as MATLAB stores it.
    fn value(&self, p: usize, depth: usize) -> R<Value> {
        if depth > DEPTH {
            return bad();
        }
        let m = self.header(p)?;
        let at = self.attributes(&m)?;
        let attr = |k: &str| at.iter().find(|a| a.0 == k).map(|a| &a.1);
        let number = |k: &str| -> R<Option<f64>> { attr(k).map_or(Ok(None), |d| Ok(d.dt.numbers(&d.raw)?.first().copied())) };
        let class = attr("MATLAB_class").map_or(Ok(None), |d| self.texts(d))?.and_then(|v| v.into_iter().next()).unwrap_or_default();
        let fields = attr("MATLAB_fields").map_or(Ok(None), |d| self.texts(d))?.unwrap_or_default();
        let unknown = || err_id(UNKNOWN_CLASS, format!("class '{class}'"));
        if Self::is_group(&m) {
            let mut l = self.links(&m)?;
            if let Some(rows) = number("MATLAB_sparse")? {
                let part = |k: &str| -> R<Option<Tensor>> {
                    match l.iter().find(|x| x.0 == k) {
                        Some((_, p)) => Ok(Some((**self.plain(&self.dataset(&self.header(*p)?)?, depth)?.tensor()?).clone())),
                        None => Ok(None),
                    }
                };
                let Some(jc) = part("jc")? else { return bad() };
                let ir = part("ir")?.unwrap_or_else(Tensor::empty);
                let data = part("data")?.unwrap_or_else(Tensor::empty);
                return sparse_from(rows, &ir.re, &jc.re, data.re, data.im, class == "logical");
            }
            // Function handles and members of enumerations are structures of their own kind.
            let kind = number("MATLAB_object_decode")?;
            if !matches!(&*class, "" | "struct") && !matches!(kind, Some(1.0 | 3.0)) {
                return unknown();
            }
            let named = |v: Value| match kind {
                Some(1.0) => objects::marker(objects::HANDLE, vec![("value", v)]),
                Some(3.0) => objects::marker(objects::OPAQUE, vec![("class", class.as_str().into()), ("meta", v)]),
                _ => v,
            };
            l.sort_by_key(|x| fields.iter().position(|f| *f == x.0).unwrap_or(NONE));
            let keys: Vec<Rc<str>> = l.iter().map(|x| Rc::from(&*x.0)).collect();
            // Struct arrays keep one list of references per field.
            let mut cols = vec![];
            for (_, p) in &l {
                let m = self.header(*p)?;
                if Self::is_group(&m) || self.attributes(&m)?.iter().any(|a| a.0 == "MATLAB_class") {
                    break;
                }
                let d = self.dataset(&m)?;
                if !matches!(d.dt.kind, Kind::Ref) {
                    break;
                }
                cols.push(d);
            }
            if cols.is_empty() || cols.len() < l.len() {
                let v = l.iter().map(|x| self.value(x.1, depth + 1)).collect::<R<Vec<_>>>()?;
                return Ok(named(StructArr { keys, elems: Arr::new(vec![1, 1], vec![v]), cls: None }.into()));
            }
            let dims = cols[0].mdims();
            let mut e: Vec<Vec<Value>> = vec![vec![]; dims.iter().product()];
            for c in &cols {
                if c.mdims() != dims {
                    return bad();
                }
                e.iter_mut().zip(self.refs(c, depth)?).for_each(|(e, v)| e.push(v));
            }
            return Ok(named(StructArr { keys, elems: Arr::new(dims, e), cls: None }.into()));
        }
        if !m.iter().any(|m| m.0 == 8) {
            return unknown();
        }
        let d = self.dataset(&m)?;
        if number("MATLAB_empty")?.is_some_and(|x| x != 0.0) {
            // The values of an empty array are its size.
            let dims = norm_dims(if class == "canonical empty" { vec![0, 0] } else { d.dt.numbers(&d.raw)?.iter().map(|x| *x as usize).collect() });
            if dims.len() > 32 || dims.iter().any(|d| *d > 1 << 31) || !dims.contains(&0) {
                return bad();
            }
            return Ok(match &*class {
                "cell" => Arr::<Value>::new(dims, vec![]).into(),
                "struct" => StructArr { keys: fields.iter().map(|f| Rc::from(&**f)).collect(), elems: Arr::new(dims, vec![]), cls: None }.into(),
                "canonical empty" => Value::empty(),
                c => match Class::from_name(c) {
                    Some(c) => Tensor::with_class(dims, vec![], c).into(),
                    None => return unknown(),
                },
            });
        }
        let v = self.plain(&d, depth)?;
        Ok(match (&*class, v) {
            ("", Value::Str(s)) => if s.data.len() == 1 { s.data[0].as_str().into() } else { Value::Cell(Rc::new(Arr::new(s.dims.clone(), s.data.iter().map(|x| Value::from(x.as_str())).collect()))) },
            ("" | "cell", v) => v,
            (c, Value::Num(t)) if number("MATLAB_object_decode")?.is_none() => match Class::from_name(c) {
                Some(Class::Char) => utf16_join((*t).clone()).into(),
                Some(c) => Tensor { class: c, ..(*t).clone() }.into(),
                None => return unknown(),
            },
            (c, v @ Value::Num(_)) if number("MATLAB_object_decode")? == Some(3.0) => objects::marker(objects::OPAQUE, vec![("class", c.into()), ("meta", v)]),
            _ => return unknown(),
        })
    }
    /// The cells that describe objects.
    fn described(&self, p: usize) -> R<Vec<Value>> {
        let d = self.dataset(&self.header(p)?)?;
        if !matches!(d.dt.kind, Kind::Ref) {
            return bad();
        }
        let at = d.raw.chunks_exact(self.so).map(|r| r.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize));
        at.map(|a| {
            if a == 0 {
                return Ok(Value::empty());
            }
            let p = self.base.saturating_add(a);
            let m = self.header(p)?;
            // Words of 64 bits must stay exact.
            let empty = self.attributes(&m)?.iter().any(|a| a.0 == "MATLAB_empty");
            if !empty && m.iter().any(|m| m.0 == 8) {
                let d = self.dataset(&m)?;
                if d.dt.class() == Some(Class::UInt64) && d.dt.size == 8 {
                    let w: Vec<u64> = d.raw.chunks_exact(8).map(|b| if d.dt.big { u64::from_be_bytes } else { u64::from_le_bytes }(b.try_into().unwrap())).collect();
                    return Ok(objects::wide(&d.mdims(), &w));
                }
            }
            self.value(p, 1)
        }).collect()
    }
    /// Header position of the object at a path such as `/group/data`.
    fn find(&self, path: &str) -> R<usize> {
        let mut p = self.root;
        for k in path.split('/').filter(|k| !k.is_empty()) {
            let m = self.header(p)?;
            match if Self::is_group(&m) { self.links(&m)?.into_iter().find(|l| l.0 == k) } else { None } {
                Some(l) => p = l.1,
                None => return err_id("MATLAB:imagesci:h5read:libraryError", format!("The object '{path}' does not exist in the file. Use h5disp to list the contents.")),
            }
        }
        Ok(p)
    }
    fn find_dataset(&self, path: &str) -> R<(Vec<Msg>, Data)> {
        let m = self.header(self.find(path)?)?;
        if !m.iter().any(|m| m.0 == 8) {
            return err(format!("'{path}' is not a dataset. Give the path of a dataset; h5disp lists them."));
        }
        let d = self.dataset(&m)?;
        Ok((m, d))
    }
}
/// The variables of a MAT-file, and those of classes that have no counterpart here.
pub fn read(b: &[u8]) -> R<super::matfile::Contents> {
    let f = File::open(b)?;
    let (mut vars, mut skipped) = (vec![], vec![]);
    for (k, p) in f.links(&f.header(f.root)?)? {
        if k.starts_with('#') {
            continue;
        }
        match f.value(p, 0) {
            Ok(v) => vars.push((k, v)),
            Err(e) if e.id == UNKNOWN_CLASS => skipped.push(k),
            Err(e) => return Err(e),
        }
    }
    let cells = match f.find("/#subsystem#/MCOS") {
        Ok(p) => f.described(p)?,
        Err(_) => vec![],
    };
    Ok((vars, skipped, cells))
}

// --- writer ---
/// Version 0 superblock, version 1 headers and contiguous data, which every HDF5 library reads.
struct Writer {
    o: Vec<u8>,
    base: usize,
    /// Objects that cells and struct arrays point to.
    refs: Vec<(String, usize)>,
    /// Open collection for variable-length data: (position, end, next object, next number).
    heap: (usize, usize, usize, u16),
    /// Class and kind of the object that the next value stands for.
    kind: Option<(String, f64)>,
}
struct Attr {
    name: String,
    code: Vec<u8>,
    dims: Vec<usize>,
    raw: Vec<u8>,
}
fn attr(name: &str, code: Vec<u8>, dims: &[usize], raw: Vec<u8>) -> Attr {
    Attr { name: name.into(), code, dims: dims.to_vec(), raw }
}
fn class_attr(c: &str) -> Attr {
    attr("MATLAB_class", text_code(c.len()), &[], c.into())
}
fn int_attr(name: &str, x: f64, c: Class) -> Attr {
    attr(name, code(c), &[], pack(&[x], mi_type(c)))
}
fn text_code(n: usize) -> Vec<u8> {
    [&[0x13, 0, 0, 0][..], &(n as u32).to_le_bytes()].concat()
}
fn ref_code() -> Vec<u8> {
    vec![0x17, 0, 0, 0, 8, 0, 0, 0]
}
fn code(c: Class) -> Vec<u8> {
    let n = c.bytes() as u8;
    match c {
        Class::Double => vec![0x11, 0x20, 63, 0, 8, 0, 0, 0, 0, 0, 64, 0, 52, 11, 0, 52, 0xff, 3, 0, 0],
        Class::Single => vec![0x11, 0x20, 31, 0, 4, 0, 0, 0, 0, 0, 32, 0, 23, 8, 0, 23, 127, 0, 0, 0],
        _ => vec![0x10, if matches!(c, Class::Int8 | Class::Int16 | Class::Int32 | Class::Int64) { 8 } else { 0 }, 0, 0, n, 0, 0, 0, 0, 0, n * 8, 0],
    }
}
fn complex_code(c: Class) -> Vec<u8> {
    let n = c.bytes() as u8;
    let mut o = vec![0x16, 2, 0, 0, 2 * n, 0, 0, 0];
    for (k, at) in [(b"real\0\0\0\0", 0), (b"imag\0\0\0\0", n)] {
        o.extend(k);
        o.extend([at, 0, 0, 0]);
        o.extend([0; 28]);
        o.extend(code(c));
    }
    o
}
fn numbers_of(t: &Tensor) -> (Vec<u8>, Vec<u8>) {
    let mi = mi_type(if t.class == Class::Logical { Class::UInt8 } else { t.class });
    let re = pack(&t.re, mi);
    match &t.im {
        None => (code(t.class), re),
        Some(im) => {
            let (n, im) = (t.class.bytes(), pack(im, mi));
            (complex_code(t.class), re.chunks(n).zip(im.chunks(n)).flat_map(|(a, b)| [a, b].concat()).collect())
        }
    }
}
fn u64s(v: impl IntoIterator<Item = usize>) -> Vec<u8> {
    v.into_iter().flat_map(|x| (x as u64).to_le_bytes()).collect()
}
fn space(dims: &[usize]) -> Vec<u8> {
    [vec![1, dims.len() as u8, 0, 0, 0, 0, 0, 0], u64s(dims.iter().copied())].concat()
}
impl Writer {
    fn new(user: Vec<u8>) -> Self {
        let base = user.len();
        let mut o = user;
        o.extend([0; 96]);
        Writer { o, base, refs: vec![], heap: (0, 0, 0, 0), kind: None }
    }
    fn here(&mut self) -> usize {
        self.o.resize(pad8(self.o.len()), 0);
        self.o.len() - self.base
    }
    fn finish(mut self, root: usize) -> Vec<u8> {
        self.here();
        let mut s = SIGNATURE.to_vec();
        s.extend([0, 0, 0, 0, 0, 8, 8, 0, 4, 0, 16, 0, 0, 0, 0, 0]);
        s.extend(u64s([self.base, NONE, self.o.len(), NONE, 0, root, 0, 0, 0]));
        self.o[self.base..self.base + 96].copy_from_slice(&s);
        self.o
    }
    fn header(&mut self, mut msgs: Vec<(u16, Vec<u8>)>, attrs: Vec<Attr>) -> usize {
        for a in attrs {
            let mut m = vec![1, 0];
            for n in [a.name.len() + 1, a.code.len(), 8 + 8 * a.dims.len()] {
                m.extend((n as u16).to_le_bytes());
            }
            for part in [[a.name.as_bytes(), &[0]].concat(), a.code, space(&a.dims)] {
                m.extend(part);
                m.resize(pad8(m.len()), 0);
            }
            m.extend(a.raw);
            // A message holds at most 64 KB.
            if m.len() < 65528 {
                msgs.push((0xc, m));
            }
        }
        let at = self.here();
        let size: usize = msgs.iter().map(|m| 8 + pad8(m.1.len())).sum();
        self.o.extend([1, 0]);
        self.o.extend((msgs.len() as u16).to_le_bytes());
        self.o.extend(1u32.to_le_bytes());
        self.o.extend((size as u32).to_le_bytes());
        self.o.extend([0; 4]);
        for (ty, m) in msgs {
            self.o.extend(ty.to_le_bytes());
            self.o.extend((pad8(m.len()) as u16).to_le_bytes());
            self.o.extend([0; 4]);
            self.o.extend(m);
            self.here();
        }
        at
    }
    fn data(&mut self, code: Vec<u8>, dims: &[usize], raw: &[u8], attrs: Vec<Attr>) -> usize {
        let at = if raw.is_empty() { NONE } else { self.here() };
        self.o.extend(raw);
        let layout = [vec![3, 1], u64s([at, raw.len()])].concat();
        self.header(vec![(1, space(dims)), (3, code), (5, vec![2, 2, 2, 1, 0, 0, 0, 0]), (8, layout)], attrs)
    }
    fn group(&mut self, mut links: Vec<(String, usize)>, attrs: Vec<Attr>) -> usize {
        links.sort();
        let mut names = vec![0; 8];
        // Every node as (address, name offset before it, last name offset in it).
        let mut nodes = vec![];
        let mut last = 0;
        for c in links.chunks(8) {
            let at = self.here();
            let before = last;
            self.o.extend(b"SNOD\x01\0");
            self.o.extend((c.len() as u16).to_le_bytes());
            for (k, a) in c {
                last = names.len();
                names.extend(k.as_bytes());
                names.push(0);
                names.resize(pad8(names.len()), 0);
                self.o.extend(u64s([last, *a, 0, 0, 0]));
            }
            self.o.resize(self.base + at + 328, 0);
            nodes.push((at, before, last));
        }
        let mut level = 0;
        while level == 0 || nodes.len() > 1 {
            let first = self.here();
            let count = nodes.len().div_ceil(32).max(1);
            let mut up = vec![];
            for i in 0..count {
                let c = &nodes[(i * 32).min(nodes.len())..((i + 1) * 32).min(nodes.len())];
                let at = first + i * 544;
                self.o.extend(b"TREE\0");
                self.o.push(level);
                self.o.extend((c.len() as u16).to_le_bytes());
                self.o.extend(u64s([if i > 0 { at - 544 } else { NONE }, if i + 1 < count { at + 544 } else { NONE }]));
                let before = c.first().map_or(0, |c| c.1);
                self.o.extend(u64s([before]));
                c.iter().for_each(|c| self.o.extend(u64s([c.0, c.2])));
                self.o.resize(self.base + at + 544, 0);
                up.push((at, before, c.last().map_or(0, |c| c.2)));
            }
            nodes = up;
            level += 1;
        }
        let heap = self.here();
        self.o.extend(b"HEAP\0\0\0\0");
        self.o.extend(u64s([names.len(), 1, heap + 32]));
        self.o.extend(names);
        self.header(vec![(0x11, u64s([nodes[0].0, heap]))], attrs)
    }
    /// Store variable-length data and return the elements that point to it.
    fn vlen(&mut self, items: &[&[u8]], size: usize) -> Vec<u8> {
        let need: usize = items.iter().map(|i| 16 + pad8(i.len())).sum();
        let mut out = vec![];
        if self.heap.2 + need + 16 > self.heap.1 || self.heap.3 as usize + items.len() > 65000 {
            let (at, n) = (self.here(), (need + 32).max(4096));
            self.o.extend(b"GCOL\x01\0\0\0");
            self.o.extend(u64s([n]));
            self.o.resize(self.base + at + n, 0);
            self.heap = (at, at + n, at + 16, 1);
        }
        let (at, end, mut p, mut k) = self.heap;
        let mut put = |p: usize, d: &[u8]| self.o[self.base + p..self.base + p + d.len()].copy_from_slice(d);
        for i in items {
            put(p, &[&k.to_le_bytes()[..], &[1, 0, 0, 0, 0, 0], &u64s([i.len()]), i].concat());
            out.extend(((i.len() / size.max(1)) as u32).to_le_bytes());
            out.extend(u64s([at]));
            out.extend((k as u32).to_le_bytes());
            p += 16 + pad8(i.len());
            k += 1;
        }
        // Object 0 is the free space at the end.
        put(p, &u64s([0, end - p]));
        self.heap = (at, end, p, k);
        out
    }
    fn fields(&mut self, keys: &[Rc<str>]) -> Attr {
        let raw = self.vlen(&keys.iter().map(|k| k.as_bytes()).collect::<Vec<_>>(), 1);
        attr("MATLAB_fields", [&[0x19, 0, 0, 0, 16, 0, 0, 0][..], &text_code(1)].concat(), &[keys.len()], raw)
    }
    fn refer(&mut self, v: &Value) -> Option<usize> {
        let a = self.value(v)?;
        let (mut k, mut name) = (self.refs.len(), String::new());
        loop {
            name.insert(0, (b'a' + (k % 26) as u8) as char);
            if k < 26 {
                break;
            }
            k = k / 26 - 1;
        }
        self.refs.push((name, a));
        Some(a)
    }
    /// Store one variable; None when its type has no MAT representation.
    fn value(&mut self, v: &Value) -> Option<usize> {
        let rev = |d: &[usize]| d.iter().rev().copied().collect::<Vec<_>>();
        let dims = v.dims();
        let empty = |w: &mut Self, class: &str, mut a: Vec<Attr>| {
            a.extend([class_attr(class), int_attr("MATLAB_empty", 1.0, Class::UInt8)]);
            Some(w.data(code(Class::UInt64), &[dims.len()], &u64s(dims.iter().copied()), a))
        };
        // What the value stands for, when it is not itself.
        let kind = if matches!(v, Value::Struct(s) if s.cls.is_some()) { None } else { self.kind.take() };
        let named = |c: &str| match &kind {
            Some((c, k)) => vec![class_attr(c), int_attr("MATLAB_object_decode", *k, Class::Int32)],
            None => vec![class_attr(c)],
        };
        match v {
            Value::Num(t) => {
                let mut at = match t.class {
                    Class::Char => vec![int_attr("MATLAB_int_decode", 2.0, Class::Int32)],
                    Class::Logical => vec![int_attr("MATLAB_int_decode", 1.0, Class::Int32)],
                    _ => vec![],
                };
                if t.re.is_empty() {
                    return empty(self, t.class.name(), at);
                }
                let t = utf16(t);
                let (code, raw) = numbers_of(&t);
                at.extend(named(t.class.name()));
                Some(self.data(code, &rev(&t.dims), &raw, at))
            }
            Value::Cell(c) => {
                if c.data.is_empty() {
                    return empty(self, "cell", vec![]);
                }
                let r = c.data.iter().map(|x| self.refer(x)).collect::<Option<Vec<_>>>()?;
                Some(self.data(ref_code(), &rev(&dims), &u64s(r), named("cell")))
            }
            Value::Struct(s) if s.cls == Some(objects::WIDE) => {
                let d = objects::marked(v, objects::WIDE)?;
                let dims: Vec<usize> = d[0].tensor().ok()?.re.iter().map(|x| *x as usize).collect();
                Some(self.data(code(Class::UInt64), &rev(&dims), &pack(&d[1].tensor().ok()?.re, 6), vec![class_attr("uint64")]))
            }
            Value::Struct(s) if s.cls == Some(objects::HANDLE) => {
                let v = objects::marked(v, objects::HANDLE)?[0].clone();
                self.kind = Some(("function_handle".into(), 1.0));
                self.value(&v)
            }
            Value::Struct(s) if s.cls == Some(objects::OPAQUE) => {
                let d = objects::marked(v, objects::OPAQUE)?;
                self.kind = Some((d[0].str_opt()?, 3.0));
                self.value(&d[1])
            }
            Value::Struct(s) => {
                let mut at = if s.keys.is_empty() { vec![] } else { vec![self.fields(&s.keys)] };
                if s.elems.data.is_empty() {
                    return empty(self, "struct", at);
                }
                let mut l = vec![];
                for (i, k) in s.keys.iter().enumerate() {
                    let a = if let [e] = &s.elems.data[..] {
                        self.value(&e[i])?
                    } else {
                        let r = s.elems.data.iter().map(|e| self.refer(&e[i])).collect::<Option<Vec<_>>>()?;
                        self.data(ref_code(), &rev(&dims), &u64s(r), vec![])
                    };
                    l.push((k.to_string(), a));
                }
                at.extend(named("struct"));
                Some(self.group(l, at))
            }
            Value::Sparse(s) => {
                let class = if s.logical { Class::Logical } else { Class::Double };
                let mut l = vec![("jc".to_string(), self.data(code(Class::UInt64), &[s.n + 1], &u64s(s.ptr.iter().copied()), vec![]))];
                if !s.re.is_empty() {
                    let (c, raw) = numbers_of(&Tensor { dims: vec![s.re.len(), 1], re: s.re.clone(), im: s.im.clone(), class });
                    l.push(("data".into(), self.data(c, &[s.re.len()], &raw, vec![])));
                    l.push(("ir".into(), self.data(code(Class::UInt64), &[s.re.len()], &u64s(s.row.iter().copied()), vec![])));
                }
                let mut a = vec![class_attr(class.name()), int_attr("MATLAB_sparse", s.m as f64, Class::UInt64)];
                if s.logical {
                    a.push(int_attr("MATLAB_int_decode", 1.0, Class::Int32));
                }
                Some(self.group(l, a))
            }
            _ => None,
        }
    }

    /// Copy an object of another file, with a change at `path` below it.
    fn copy(&mut self, f: &File, p: usize, path: &[&str], new: &mut Option<Change>, depth: usize) -> R<usize> {
        if depth > DEPTH {
            return bad();
        }
        let m = f.header(p)?;
        let mut attrs = vec![];
        for (name, d) in f.attributes(&m)? {
            if path.is_empty() && matches!(new, Some(Change::Attribute(a)) if a.name == name) {
                continue;
            }
            let raw = self.portable(f, &d)?;
            attrs.push(Attr { name, dims: d.stored_dims(), code: d.code, raw });
        }
        if path.is_empty() {
            match new.take() {
                Some(Change::Attribute(a)) => attrs.push(a),
                Some(Change::Data(c, dims, raw)) => return Ok(self.data(c, &dims, &raw, attrs)),
                None => {}
            }
        }
        if !File::is_group(&m) {
            if !path.is_empty() {
                return err("A dataset cannot contain other objects. Choose a path whose parents are groups.");
            }
            if let (Some(t), false) = (m.iter().find(|m| m.0 == 3), m.iter().any(|m| m.0 == 8)) {
                // A named type.
                let mut p = t.1;
                f.datatype(&mut p, 0)?;
                return Ok(self.header(vec![(3, f.get(t.1, p - t.1)?.to_vec())], attrs));
            }
            let d = f.dataset(&m)?;
            let raw = self.portable(f, &d)?;
            return Ok(self.data(d.code.clone(), &d.stored_dims(), &raw, attrs));
        }
        let mut l = vec![];
        for (k, p) in f.links(&m)? {
            let here = path.first() == Some(&&*k);
            let a = if here { self.copy(f, p, &path[1..], new, depth + 1)? } else { self.copy(f, p, &[], &mut None, depth + 1)? };
            l.push((k, a));
        }
        if let (Some((k, rest)), Some(Change::Data(c, dims, raw))) = (path.split_first(), new.take()) {
            let mut a = self.data(c, &dims, &raw, vec![]);
            for g in rest.iter().rev() {
                a = self.group(vec![(g.to_string(), a)], vec![]);
            }
            l.push((k.to_string(), a));
        }
        Ok(self.group(l, attrs))
    }
    /// The bytes of `d` with pointers that are valid in this file.
    fn portable(&mut self, f: &File, d: &Data) -> R<Vec<u8>> {
        fn points(d: &Dt) -> bool {
            match &d.kind {
                Kind::Ref | Kind::Vlen { .. } | Kind::Other => true,
                Kind::Compound(m) => m.iter().any(|m| points(&m.2)),
                Kind::Array(_, b) => points(b),
                _ => false,
            }
        }
        match &d.dt.kind {
            Kind::Vlen { base, .. } if !points(base) && f.so == 8 => Ok(self.vlen(&f.pieces(d)?, base.size)),
            _ if points(&d.dt) => err("The file holds references or special types that would be lost by changing it. Write to a new file instead."),
            _ => Ok(d.raw.clone()),
        }
    }
}
enum Change {
    Data(Vec<u8>, Vec<usize>, Vec<u8>),
    Attribute(Attr),
}
impl Data {
    /// Dimensions without those that belong to an array type.
    fn stored_dims(&self) -> Vec<usize> {
        // Array types put their dimension count after the 8 bytes every type starts with.
        let inner = if self.code[0] & 15 == 10 { self.code[8] as usize } else { 0 };
        self.dims[..self.dims.len().saturating_sub(inner)].to_vec()
    }
}
/// The bytes of a version 7.3 MAT-file and the names of variables that could not be stored.
pub fn write(vars: &[(String, Value)], cells: Option<Arr<Value>>) -> (Vec<u8>, Vec<String>) {
    let mut user = b"MATLAB 7.3 MAT-file, written by RustLab, HDF5 schema 1.00 .".to_vec();
    user.resize(116, b' ');
    user.extend([0, 0, 0, 0, 0, 0, 0, 0, 0, 2, b'I', b'M']);
    user.resize(512, 0);
    let mut w = Writer::new(user);
    let (mut links, mut skipped) = (vec![], vec![]);
    for (k, v) in vars {
        let start = (w.o.len(), w.refs.len());
        match w.value(v) {
            Some(a) => links.push((k.clone(), a)),
            None => {
                w.o.truncate(start.0);
                w.refs.truncate(start.1);
                w.heap = (0, 0, 0, 0);
                w.kind = None;
                skipped.push(k.clone());
            }
        }
    }
    if let Some(a) = cells.and_then(|c| w.value(&objects::wrapper(c))) {
        links.push(("#subsystem#".into(), w.group(vec![("MCOS".into(), a)], vec![])));
    }
    if !w.refs.is_empty() {
        let r = std::mem::take(&mut w.refs);
        links.push(("#refs#".into(), w.group(r, vec![])));
    }
    let root = w.group(links, vec![]);
    (w.finish(root), skipped)
}

// --- h5read and its relatives ---
fn load(p: &str) -> R<Vec<u8>> {
    std::fs::read(p).map_err(|e| MError::new("MATLAB:imagesci:h5read:fileOpenErr", format!("Unable to open '{p}': {e}")))
}
fn store(p: &str, b: Vec<u8>) -> R<()> {
    std::fs::write(p, b).map_err(|e| MError::new("MATLAB:FileIO", format!("Unable to write '{p}': {e}")))
}
fn sizes(v: &Value) -> R<Vec<usize>> {
    num(v)?.re.iter().map(|x| if *x >= 0.0 && x.fract() == 0.0 && *x < 2f64.powi(48) { Ok(*x as usize) } else { err("Sizes and positions must be nonnegative whole numbers. Unlimited dimensions are not available; give the full size.") }).collect()
}
/// Linear positions of the block that start, count and stride select, and its size.
fn block(dims: &[usize], a: &[Value]) -> R<Option<(Vec<usize>, Vec<usize>)>> {
    let Some(start) = a.first() else { return Ok(None) };
    let start = sizes(start)?;
    let stride = a.get(2).map_or(Ok(vec![1; start.len()]), sizes)?;
    let Some(count) = a.get(1) else { return err("Give the count along with the start position.") };
    let count: Vec<f64> = num(count)?.re.clone();
    let mut d = dims.to_vec();
    // A column may be addressed with one number.
    if start.len() == 1 && d.len() == 2 && d[1] == 1 {
        d.pop();
    }
    d.resize(d.len().max(start.len()), 1);
    if start.len() != d.len() || count.len() != d.len() || stride.len() != d.len() || start.contains(&0) || stride.contains(&0) {
        return err(format!("Start, count and stride need {} positive elements, one for each dimension of the dataset.", d.len()));
    }
    let mut n = vec![];
    for i in 0..d.len() {
        let c = if count[i].is_infinite() { (d[i] + 1).saturating_sub(start[i]).div_ceil(stride[i]) } else { count[i].max(0.0) as usize };
        if c > 0 && (c - 1).checked_mul(stride[i]).and_then(|x| x.checked_add(start[i])).is_none_or(|e| e > d[i]) {
            return err_id("MATLAB:imagesci:h5read:libraryError", "The selected block lies outside the dataset. Compare start, count and stride with its size.");
        }
        n.push(c);
    }
    let mut ix = vec![0];
    let mut step = 1;
    for i in 0..d.len() {
        ix = (0..n[i]).flat_map(|k| { let o = (start[i] - 1 + k * stride[i]) * step; ix.iter().map(move |x| x + o) }).collect();
        step *= d[i];
    }
    Ok(Some((ix, norm_dims(n))))
}
fn structs(keys: &[&str], rows: Vec<Vec<Value>>) -> Value {
    if rows.is_empty() {
        return Value::empty();
    }
    StructArr { keys: keys.iter().map(|k| Rc::from(*k)).collect(), elems: Arr::col(rows), cls: None }.into()
}
fn row(v: &[usize]) -> Value {
    Tensor::row(v.iter().map(|x| *x as f64).collect()).into()
}
fn simple(v: Value) -> Value {
    match v {
        Value::Str(s) if s.data.len() == 1 => s.data[0].as_str().into(),
        v => v,
    }
}
fn info(f: &File, file: &str, name: &str, p: usize, depth: usize) -> R<StructArr> {
    if depth > DEPTH {
        return bad();
    }
    let m = f.header(p)?;
    let attrs = |m: &[Msg]| -> R<Value> { Ok(structs(&["Name", "Value"], f.attributes(m)?.iter().map(|(k, d)| Ok(vec![k.as_str().into(), simple(f.plain(d, DEPTH)?)])).collect::<R<_>>()?)) };
    let (mut groups, mut sets) = (vec![], vec![]);
    let mut set = |k: &str, m: &[Msg]| -> R<()> {
        let find = |t: u16| m.iter().find(|m| m.0 == t).map(|m| m.1);
        let (Some(ty), Some(sp)) = (find(3), find(1)) else { return bad() };
        let dt = f.datatype(&mut { ty }, 0)?;
        let mut dims = f.dataspace(sp)?.0;
        dims.reverse();
        let (class, ty) = dt.names();
        let ty = StructArr::from_pairs(vec![("Class", class.into()), ("Type", ty.as_str().into()), ("Size", (dt.size as f64).into())]);
        let sp = StructArr::from_pairs(vec![("Size", row(&dims)), ("Type", if dims.is_empty() { "scalar" } else { "simple" }.into())]);
        sets.push(vec![k.into(), ty.into(), sp.into(), attrs(m)?]);
        Ok(())
    };
    if File::is_group(&m) {
        for (k, p) in f.links(&m)? {
            let c = f.header(p)?;
            if File::is_group(&c) {
                groups.push(info(f, file, &format!("{}/{k}", name.trim_end_matches('/')), p, depth + 1)?.elems.data.remove(0));
            } else if c.iter().any(|m| m.0 == 8) {
                set(&k, &c)?;
            }
        }
    } else {
        set(name.rsplit('/').next().unwrap_or(name), &m)?;
        return Ok(StructArr { keys: ["Name", "Datatype", "Dataspace", "Attributes"].map(Rc::from).to_vec(), elems: Arr::new(vec![1, 1], sets), cls: None });
    }
    Ok(StructArr::from_pairs(vec![
        ("Filename", file.into()),
        ("Name", name.into()),
        ("Groups", structs(&["Filename", "Name", "Groups", "Datasets", "Attributes"], groups)),
        ("Datasets", structs(&["Name", "Datatype", "Dataspace", "Attributes"], sets)),
        ("Attributes", attrs(&m)?),
    ]))
}
/// The listing of h5disp from what `info` found.
fn listing(s: &StructArr, pad: usize, o: &mut String) {
    let ind = " ".repeat(pad);
    let each = |v: Option<&Value>, f: &mut dyn FnMut(StructArr)| {
        if let Some(Value::Struct(s)) = v {
            s.elems.data.iter().for_each(|e| f(StructArr { keys: s.keys.clone(), elems: Arr::new(vec![1, 1], vec![e.clone()]), cls: None }));
        }
    };
    let name = |s: &StructArr| s.get("Name").and_then(|v| v.str_opt()).unwrap_or_default();
    let set = s.get("Datatype").is_some();
    *o += &format!("{ind}{} '{}'\n", if set { "Dataset" } else { "Group" }, name(s));
    if let (Some(Value::Struct(t)), Some(Value::Struct(d))) = (s.get("Datatype"), s.get("Dataspace")) {
        let size = d.get("Size").and_then(|v| v.tensor().ok()).map_or(vec![], |t| t.re.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        *o += &format!("{ind}    Size:      {}\n", if size.is_empty() { "scalar".into() } else { size.join("x") });
        *o += &format!("{ind}    Datatype:  {}\n", t.get("Type").and_then(|v| v.str_opt()).unwrap_or_default());
    }
    if s.get("Attributes").is_some_and(|v| !v.is_empty()) {
        *o += &format!("{ind}    Attributes:\n");
    }
    each(s.get("Attributes"), &mut |a| {
        let v = a.get("Value").map_or(String::new(), |v| if v.numel() > 20 { format!("{} {}", dims_str(&v.dims(), "x"), v.class_name()) } else { text_of(v).unwrap_or_else(|_| v.class_name().into()) });
        *o += &format!("{ind}        '{}':  {v}\n", name(&a));
    });
    each(s.get("Datasets"), &mut |d| listing(&d, pad + 4, o));
    each(s.get("Groups"), &mut |g| listing(&g, pad + 4, o));
}

pub fn register(t: &mut Table) {
    def!(t, "h5read", 2, 5, |it, a, n| {
        let b = load(&a[0].str()?)?;
        let f = File::open(&b)?;
        let v = f.plain(&f.find_dataset(&a[1].str()?)?.1, 0)?;
        let Some((ix, d)) = block(&v.dims(), &a[2..])? else { return one(v) };
        one(crate::index::take(&v, &ix, d))
    });
    def!(t, "h5readatt", 3, 3, |it, a, n| {
        let b = load(&a[0].str()?)?;
        let f = File::open(&b)?;
        let (path, k) = (a[1].str()?, a[2].str()?);
        match f.attributes(&f.header(f.find(&path)?)?)?.iter().find(|x| x.0 == k) {
            Some((_, d)) => one(simple(f.plain(d, 0)?)),
            None => err(format!("'{path}' has no attribute '{k}'. Use h5disp to list the contents.")),
        }
    });
    def!(t, "h5create", 3, 99, |it, a, n| {
        let class = take_opt(&mut a, "Datatype").map_or(Ok("double".into()), |v| v.str())?;
        let fill = take_opt(&mut a, "FillValue").map_or(Ok(0.0), |v| v.scalar())?;
        let Some(class) = Class::from_name(&class).filter(|c| c.is_float() || c.is_int()) else { return err(format!("'{class}' is not a type for datasets. Use a numeric class such as 'double' or 'int32'.")) };
        let (p, path) = (a[0].str()?, a[1].str()?);
        let mut dims = sizes(&a[2])?;
        check_size(&dims)?;
        dims.reverse();
        let raw = pack(&vec![class.fit(fill); dims.iter().product()], mi_type(class));
        let keys: Vec<&str> = path.split('/').filter(|k| !k.is_empty()).collect();
        if keys.is_empty() || dims.is_empty() || dims.len() > 32 {
            return err("Give a dataset path such as '/data' and a size such as [3 4].");
        }
        change(&p, &keys, Change::Data(code(class), dims, raw), true)?;
        Ok(vec![])
    });
    def!(t, "h5write", 3, 6, |it, a, n| {
        let (p, path) = (a[0].str()?, a[1].str()?);
        let mut b = load(&p)?;
        let v = num(&a[2])?;
        if v.im.is_some() {
            return err("Complex values cannot be written. Write the real and imaginary parts to two datasets.");
        }
        let d = File::open(&b)?.find_dataset(&path)?.1;
        let new = d.dt.pack(&v.re)?;
        let size = d.dt.size;
        let mut raw = d.raw.clone();
        match block(&d.mdims(), &a[3..])? {
            None if new.len() == raw.len() && norm_dims(v.dims.clone()) == d.mdims() => raw = new,
            Some((ix, _)) if ix.len() == v.re.len() => ix.iter().zip(new.chunks(size)).for_each(|(i, x)| raw[i * size..(i + 1) * size].copy_from_slice(x)),
            _ => return err(format!("The size of the data must match the dataset, which is {}, or the count given.", dims_str(&d.mdims(), "x"))),
        }
        match d.at {
            Some(at) => {
                b[at..at + raw.len()].copy_from_slice(&raw);
                store(&p, b)?;
            }
            None => change(&p, &path.split('/').filter(|k| !k.is_empty()).collect::<Vec<_>>(), Change::Data(d.code.clone(), d.stored_dims(), raw), false)?,
        }
        Ok(vec![])
    });
    def!(t, "h5writeatt", 4, 4, |it, a, n| {
        let (path, name) = (a[1].str()?, a[2].str()?);
        let new = match a[3].str_opt() {
            Some(s) => attr(&name, text_code(s.len().max(1)), &[], if s.is_empty() { vec![0] } else { s.into_bytes() }),
            None => {
                let t = num(&a[3])?;
                let (c, raw) = numbers_of(t);
                let dims: Vec<usize> = if t.is_scalar() { vec![] } else if t.is_vector() { vec![t.re.len()] } else { t.dims.iter().rev().copied().collect() };
                attr(&name, c, &dims, raw)
            }
        };
        if new.raw.len() > 60000 {
            return err("Attributes hold at most 60000 bytes. Store larger values as a dataset with h5create and h5write.");
        }
        change(&a[0].str()?, &path.split('/').filter(|k| !k.is_empty()).collect::<Vec<_>>(), Change::Attribute(new), false)?;
        Ok(vec![])
    });
    def!(t, "h5info", 1, 2, |it, a, n| {
        let p = a[0].str()?;
        let b = load(&p)?;
        let f = File::open(&b)?;
        let path = a.get(1).map_or(Ok("/".into()), |v| v.str())?;
        one(info(&f, &p, &path, f.find(&path)?, 0)?)
    });
    def!(t, "h5disp", 1, 2, |it, a, n| {
        let p = a[0].str()?;
        let b = load(&p)?;
        let f = File::open(&b)?;
        let path = a.get(1).map_or(Ok("/".into()), |v| v.str())?;
        let mut o = format!("HDF5 {p}\n");
        listing(&info(&f, &p, &path, f.find(&path)?, 0)?, 0, &mut o);
        it.out(&o);
        Ok(vec![])
    });
}
/// Rewrite a file with one object changed or, with `create`, added.
fn change(p: &str, path: &[&str], new: Change, create: bool) -> R<()> {
    let old = if std::path::Path::new(p).exists() { Some(load(p)?) } else { None };
    let mut new = Some(new);
    let (w, root) = match &old {
        Some(b) => {
            let f = File::open(b)?;
            let found = f.find(&path.join("/"));
            if create && found.is_ok() {
                return err(format!("The dataset '/{}' already exists. Write to it with h5write or choose another path.", path.join("/")));
            }
            if !create {
                found?;
            }
            let mut w = Writer::new(b[..f.base].to_vec());
            let r = w.copy(&f, f.root, path, &mut new, 0)?;
            (w, r)
        }
        None if create => {
            let mut w = Writer::new(vec![]);
            let Some(Change::Data(c, dims, raw)) = new else { return bad() };
            let mut a = w.data(c, &dims, &raw, vec![]);
            for k in path.iter().rev() {
                a = w.group(vec![(k.to_string(), a)], vec![]);
            }
            (w, a)
        }
        None => return err(format!("The file '{p}' does not exist. Create it with h5create first.")),
    };
    store(p, w.finish(root))
}
