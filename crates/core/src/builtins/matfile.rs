//! MAT-files. Version 7.3 is in hdf5.rs, the rest is level 5: writes uncompressed, reads uncompressed and zlib-compressed elements.
use crate::value::*;
use std::rc::Rc;

/// Marks variables whose class has no counterpart here; they are skipped with a warning.
pub const UNKNOWN_CLASS: &str = "RustLab:load:class";
pub const NAMES: [(Class, u8, u32); 11] = [
    (Class::Double, 6, 9),
    (Class::Single, 7, 7),
    (Class::Int8, 8, 1),
    (Class::UInt8, 9, 2),
    (Class::Int16, 10, 3),
    (Class::UInt16, 11, 4),
    (Class::Int32, 12, 5),
    (Class::UInt32, 13, 6),
    (Class::Int64, 14, 12),
    (Class::UInt64, 15, 13),
    (Class::Char, 4, 4),
];

fn tag(o: &mut Vec<u8>, ty: u32, d: &[u8]) {
    o.extend(ty.to_le_bytes());
    o.extend((d.len() as u32).to_le_bytes());
    o.extend(d);
    while o.len() % 8 != 0 {
        o.push(0);
    }
}
pub fn pack(v: &[f64], ty: u32) -> Vec<u8> {
    let mut o = vec![];
    for x in v {
        match ty {
            1 => o.extend((*x as i8).to_le_bytes()),
            2 => o.push(*x as u8),
            3 => o.extend((*x as i16).to_le_bytes()),
            4 => o.extend((*x as u16).to_le_bytes()),
            5 => o.extend((*x as i32).to_le_bytes()),
            6 => o.extend((*x as u32).to_le_bytes()),
            7 => o.extend((*x as f32).to_le_bytes()),
            12 => o.extend((*x as i64).to_le_bytes()),
            13 => o.extend((*x as u64).to_le_bytes()),
            _ => o.extend(x.to_le_bytes()),
        }
    }
    o
}
/// Characters beyond 16 bits, such as emoji, take two places in a MAT-file.
pub fn utf16(t: &Tensor) -> Tensor {
    if t.class != Class::Char || t.dims.len() > 2 || t.dims[0] != 1 || t.re.iter().all(|c| *c < 65536.0) {
        return t.clone();
    }
    let v: Vec<f64> = t.text().encode_utf16().map(|c| c as f64).collect();
    Tensor::with_class(vec![1, v.len()], v, Class::Char)
}
pub fn utf16_join(mut t: Tensor) -> Tensor {
    t.class = Class::Char;
    if t.dims.len() == 2 && t.dims[0] == 1 && t.re.iter().any(|c| (55296.0..57344.0).contains(c)) {
        let v: Vec<u16> = t.re.iter().map(|c| *c as u16).collect();
        t.re = char::decode_utf16(v).map(|c| c.map_or_else(|e| e.unpaired_surrogate() as f64, |c| c as u32 as f64)).collect();
        t.dims[1] = t.re.len();
    }
    t
}
/// A sparse matrix from the row and column lists of a file, which may be damaged.
pub fn sparse_from(rows: f64, ir: &[f64], jc: &[f64], re: Vec<f64>, im: Option<Vec<f64>>, logical: bool) -> R<Value> {
    let n = jc.len().saturating_sub(1);
    let count = jc.last().map_or(0, |x| *x as usize);
    let rising = jc.first() == Some(&0.0) && jc.windows(2).all(|w| w[0] <= w[1]);
    if !rising || !(0.0..=2147483648.0).contains(&rows) || ir.len() < count || re.len() < count || im.as_ref().is_some_and(|v| v.len() < count) || ir[..count].iter().any(|i| *i < 0.0 || *i >= rows) {
        return bad();
    }
    let e = (0..n).flat_map(|j| (jc[j] as usize..jc[j + 1] as usize).map(move |k| (k, j))).map(|(k, j)| (ir[k] as usize, j, re[k], im.as_ref().map_or(0.0, |v| v[k]))).collect();
    Ok(crate::sparse::from_entries(rows as usize, n, e, logical).into())
}
/// Encode one matrix element; None when the type has no MAT representation.
fn matrix(name: &str, v: &Value) -> Option<Vec<u8>> {
    let mut b = vec![];
    let head = |b: &mut Vec<u8>, class: u8, flags: u8, dims: &[usize]| {
        tag(b, 6, &[class, flags, 0, 0, 0, 0, 0, 0]);
        tag(b, 5, &dims.iter().flat_map(|d| (*d as i32).to_le_bytes()).collect::<Vec<_>>());
        tag(b, 1, name.as_bytes());
    };
    match v {
        Value::Num(t) => {
            let t = &utf16(t);
            let logical = t.class == Class::Logical;
            let (_, mx, mi) = if logical { NAMES[3] } else { *NAMES.iter().find(|n| n.0 == t.class)? };
            // Some readers cut "uint16" text to 8 bits, so say that it is UTF-16 where it matters.
            let ty = if t.class == Class::Char && t.re.iter().any(|c| *c > 127.0) { 17 } else { mi };
            head(&mut b, mx, (logical as u8) << 1 | (t.im.is_some() as u8) << 3, &t.dims);
            tag(&mut b, ty, &pack(&t.re, mi));
            if let Some(im) = &t.im {
                tag(&mut b, mi, &pack(im, mi));
            }
        }
        // String scalars are stored as char vectors, string arrays as cellstrs.
        Value::Str(s) if s.data.len() == 1 => return matrix(name, &s.data[0].as_str().into()),
        Value::Str(s) => return matrix(name, &Arr::new(s.dims.clone(), s.data.iter().map(|x| Value::from(x.as_str())).collect()).into()),
        Value::Cell(c) => {
            head(&mut b, 1, 0, &c.dims);
            for x in &c.data {
                b.extend(matrix("", x)?);
            }
        }
        Value::Struct(s) => {
            head(&mut b, 2, 0, &s.elems.dims);
            let w = s.keys.iter().map(|k| k.len() + 1).max().unwrap_or(1).max(32);
            // Small element: length of each field name.
            b.extend((5u32 | 4 << 16).to_le_bytes());
            b.extend((w as i32).to_le_bytes());
            let mut n = vec![];
            for k in &s.keys {
                let mut x = k.as_bytes().to_vec();
                x.resize(w, 0);
                n.extend(x);
            }
            tag(&mut b, 1, &n);
            for x in s.elems.data.iter().flatten() {
                b.extend(matrix("", x)?);
            }
        }
        Value::Sparse(s) => {
            let k = s.re.len();
            let flags = (s.logical as u8) << 1 | (s.im.is_some() as u8) << 3;
            tag(&mut b, 6, &[&[5, flags, 0, 0], &(k.max(1) as u32).to_le_bytes()[..]].concat());
            let ints = |v: &[usize]| v.iter().flat_map(|x| (*x as i32).to_le_bytes()).collect::<Vec<_>>();
            tag(&mut b, 5, &ints(&[s.m, s.n]));
            tag(&mut b, 1, name.as_bytes());
            tag(&mut b, 5, &ints(&s.row));
            tag(&mut b, 5, &ints(&s.ptr));
            for v in std::iter::once(&s.re).chain(&s.im) {
                let mi = if s.logical { 2 } else { 9 };
                tag(&mut b, mi, &pack(v, mi));
            }
        }
        _ => return None,
    }
    let mut o = vec![];
    tag(&mut o, 14, &b);
    Some(o)
}
/// Returns the file contents and the names of variables that could not be stored.
pub fn write(vars: &[(String, Value)]) -> (Vec<u8>, Vec<String>) {
    let mut o = b"MATLAB 5.0 MAT-file, written by RustLab".to_vec();
    o.resize(124, b' ');
    o.extend([0x00, 0x01, b'I', b'M']);
    let mut skipped = vec![];
    for (k, v) in vars {
        match matrix(k, v) {
            Some(b) => o.extend(b),
            None => skipped.push(k.clone()),
        }
    }
    (o, skipped)
}

struct Rd<'a> {
    b: &'a [u8],
    p: usize,
    /// Big-endian, as old Sun, SGI and PowerPC machines wrote.
    big: bool,
}
fn bad<T>() -> R<T> {
    err_id("MATLAB:load:unableToReadMatFile", "Unable to read MAT-file. The file is damaged or is not a MAT-file. Use an intact copy, or give text files another extension than .mat.")
}
impl<'a> Rd<'a> {
    fn u32(&self, p: usize) -> R<u32> {
        match self.b.get(p..p + 4) {
            Some(x) => Ok(if self.big { u32::from_be_bytes } else { u32::from_le_bytes }(x.try_into().unwrap())),
            None => bad(),
        }
    }
    /// Next element as (type, payload).
    fn next(&mut self) -> R<(u32, &'a [u8])> {
        let t = self.u32(self.p)?;
        if t >> 16 != 0 {
            let n = (t >> 16) as usize;
            let Some(d) = self.b.get(self.p + 4..self.p + 4 + n) else { return bad() };
            self.p += 8;
            return Ok((t & 0xffff, d));
        }
        let n = self.u32(self.p + 4)? as usize;
        let Some(d) = self.b.get(self.p + 8..self.p + 8 + n) else { return bad() };
        self.p += 8 + n;
        if t != 15 {
            self.p = self.p.div_ceil(8) * 8;
        }
        Ok((t, d))
    }
}
fn unpack(t: u32, d: &[u8], big: bool) -> R<Vec<f64>> {
    macro_rules! g { ($ty:ty) => { d.chunks_exact(std::mem::size_of::<$ty>()).map(|x| if big { <$ty>::from_be_bytes } else { <$ty>::from_le_bytes }(x.try_into().unwrap()) as f64).collect() }; }
    Ok(match t {
        1 => g!(i8),
        2 => g!(u8),
        3 => g!(i16),
        4 | 17 => g!(u16),
        5 => g!(i32),
        6 => g!(u32),
        7 => g!(f32),
        9 => g!(f64),
        12 => g!(i64),
        13 => g!(u64),
        16 => String::from_utf8_lossy(d).chars().map(|c| c as u32 as f64).collect(),
        _ => return bad(),
    })
}
fn parse_matrix(d: &[u8], depth: usize, big: bool) -> R<(String, Value)> {
    if depth > 200 {
        return bad();
    }
    if d.is_empty() {
        return Ok((String::new(), Value::empty()));
    }
    let mut r = Rd { b: d, p: 0, big };
    let (_, f) = r.next()?;
    let f = Rd { b: f, p: 0, big }.u32(0)?;
    let (class, flags) = (f as u8, (f >> 8) as u8);
    if !matches!(class, 1 | 2 | 4..=15) {
        return err_id(UNKNOWN_CLASS, "");
    }
    let (t, x) = r.next()?;
    let dims: Vec<usize> = unpack(t, x, big)?.iter().map(|x| *x as usize).collect();
    if dims.len() < 2 || dims.len() > 32 || check_size(&dims).is_err() && class != 5 {
        return bad();
    }
    let name = String::from_utf8_lossy(r.next()?.1).into_owned();
    let n: usize = if class == 5 { 0 } else { dims.iter().product() };
    // Every element takes at least 8 bytes.
    let fits = |r: &Rd, n: usize| if n > (d.len() - r.p.min(d.len())) / 8 { bad() } else { Ok(()) };
    let sub = |r: &mut Rd| -> R<Value> {
        let (t, d) = r.next()?;
        if t != 14 { bad() } else { Ok(parse_matrix(d, depth + 1, big)?.1) }
    };
    let v = match class {
        1 => {
            fits(&r, n)?;
            let c = (0..n).map(|_| sub(&mut r)).collect::<R<Vec<_>>>()?;
            Arr::new(dims, c).into()
        }
        2 => {
            let (t, x) = r.next()?;
            let w = unpack(t, x, big)?.first().copied().unwrap_or(32.0) as usize;
            let keys: Vec<Rc<str>> = r.next()?.1.chunks(w.max(1)).map(|k| Rc::from(&*String::from_utf8_lossy(k.split(|b| *b == 0).next().unwrap_or(&[])))).collect();
            if keys.is_empty() && n > 1 << 20 {
                return bad();
            }
            fits(&r, n.saturating_mul(keys.len()))?;
            let e = (0..n).map(|_| keys.iter().map(|_| sub(&mut r)).collect()).collect::<R<Vec<Vec<Value>>>>()?;
            StructArr { keys, elems: Arr::new(dims, e), cls: None }.into()
        }
        4 | 6..=15 => {
            let c = if flags & 2 != 0 { Class::Logical } else { NAMES.iter().find(|x| x.1 == class).unwrap().0 };
            let (t, x) = r.next()?;
            let re = unpack(t, x, big)?;
            if re.len() != n {
                return bad();
            }
            let im = if flags & 8 != 0 {
                let (t, x) = r.next()?;
                Some(unpack(t, x, big)?)
            } else {
                None
            };
            if im.as_ref().is_some_and(|v| v.len() != n) {
                return bad();
            }
            let t = Tensor { dims: norm_dims(dims), re, im, class: c };
            if c == Class::Char { utf16_join(t) } else { t }.into()
        }
        5 => {
            let mut list = || -> R<Vec<f64>> { let (t, x) = r.next()?; unpack(t, x, big) };
            let (ir, jc) = (list()?, list()?);
            // MATLAB labels logical values as double though they take one byte each.
            let (t, x) = r.next()?;
            let re = unpack(if flags & 2 != 0 && t == 9 && x.len() < 8 * jc.last().map_or(0, |n| *n as usize) { 2 } else { t }, x, big)?;
            let mut list = || -> R<Vec<f64>> { let (t, x) = r.next()?; unpack(t, x, big) };
            let im = if flags & 8 != 0 { Some(list()?) } else { None };
            if jc.len() != dims[1] + 1 {
                return bad();
            }
            sparse_from(dims[0] as f64, &ir, &jc, re, im, flags & 2 != 0)?
        }
        _ => unreachable!(),
    };
    Ok((name, v))
}
/// The variables of a MAT-file, and the names of those that have no counterpart here.
pub fn read(b: &[u8]) -> R<(Vec<(String, Value)>, Vec<String>)> {
    if super::hdf5::is_hdf5(b) {
        return super::hdf5::read(b);
    }
    // Version 4 has no text header, but five small integers and then a name.
    let old = |f: fn([u8; 4]) -> u32| b.len() >= 20 && [0, 4, 8, 12, 16].iter().zip([5000, 1 << 28, 1 << 28, 2, 64]).all(|(p, top)| f(b[*p..p + 4].try_into().unwrap()) < top);
    if old(u32::from_le_bytes) || old(u32::from_be_bytes) {
        return err_id("MATLAB:load:unableToReadMatFile", "This is a version 4 MAT-file. Load it in MATLAB or Octave and save it again with '-v7'.");
    }
    let big = b.get(124..128) == Some(b"\x01\x00MI");
    if !big && b.get(124..128) != Some(b"\x00\x01IM") {
        return bad();
    }
    let mut r = Rd { b, p: 128, big };
    let (mut o, mut skipped) = (vec![], vec![]);
    while r.p + 8 <= b.len() {
        let (t, d) = r.next()?;
        let un;
        let (t, d) = if t == 15 {
            un = inflate(d.get(2..).unwrap_or(&[])).ok_or_else(|| MError::new("", "Corrupt compressed data in MAT-file."))?;
            Rd { b: &un, p: 0, big }.next()?
        } else {
            (t, d)
        };
        if t == 14 {
            match parse_matrix(d, 0, big) {
                // Unnamed trailing elements hold MATLAB's internal subsystem data.
                Ok((n, _)) if n.is_empty() => {}
                Ok(v) => o.push(v),
                Err(e) if e.id == UNKNOWN_CLASS => skipped.push(name_of(d, big)),
                Err(e) => return Err(e),
            }
        }
    }
    skipped.retain(|n| !n.is_empty());
    Ok((o, skipped))
}
/// The name of a matrix element, which opaque objects keep in another place than the others.
fn name_of(d: &[u8], big: bool) -> String {
    let mut r = Rd { b: d, p: 0, big };
    let class = r.next().and_then(|f| Rd { b: f.1, p: 0, big }.u32(0)).unwrap_or(0) as u8;
    if class != 17 {
        let _ = r.next();
    }
    r.next().map_or(String::new(), |n| String::from_utf8_lossy(n.1).into_owned())
}

/// DEFLATE decompression (RFC 1951).
pub fn inflate(d: &[u8]) -> Option<Vec<u8>> {
    struct B<'a> {
        d: &'a [u8],
        p: usize,
    }
    impl B<'_> {
        fn bit(&mut self) -> Option<usize> {
            let r = (*self.d.get(self.p >> 3)? >> (self.p & 7)) & 1;
            self.p += 1;
            Some(r as usize)
        }
        fn bits(&mut self, n: usize) -> Option<usize> {
            (0..n).try_fold(0, |v, i| Some(v | self.bit()? << i))
        }
    }
    struct H {
        count: [u16; 16],
        sym: Vec<u16>,
    }
    fn build(l: &[u8]) -> H {
        let mut count = [0u16; 16];
        l.iter().for_each(|x| count[*x as usize] += 1);
        count[0] = 0;
        let mut sym = vec![];
        for n in 1..16 {
            sym.extend(l.iter().enumerate().filter(|(_, x)| **x == n).map(|(i, _)| i as u16));
        }
        H { count, sym }
    }
    fn dec(b: &mut B, h: &H) -> Option<usize> {
        let (mut code, mut first, mut ix) = (0i32, 0i32, 0i32);
        for n in 1..16 {
            code |= b.bit()? as i32;
            let c = h.count[n] as i32;
            if code - c < first {
                return h.sym.get((ix + code - first) as usize).map(|x| *x as usize);
            }
            ix += c;
            first = (first + c) << 1;
            code <<= 1;
        }
        None
    }
    const LB: [usize; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LE: [usize; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [usize; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    let mut b = B { d, p: 0 };
    let mut o: Vec<u8> = vec![];
    loop {
        let last = b.bit()?;
        let (lit, dist) = match b.bits(2)? {
            0 => {
                b.p = b.p.div_ceil(8) * 8;
                let n = b.bits(16)?;
                b.bits(16)?;
                o.extend(d.get(b.p / 8..b.p / 8 + n)?);
                b.p += n * 8;
                if last == 1 {
                    return Some(o);
                }
                continue;
            }
            1 => {
                let l: Vec<u8> = (0..288).map(|i| if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 }).collect();
                (build(&l), build(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.bits(5)? + 257, b.bits(5)? + 1, b.bits(4)? + 4);
                let mut c = [0u8; 19];
                for k in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(nc) {
                    c[*k] = b.bits(3)? as u8;
                }
                let h = build(&c);
                let mut l: Vec<u8> = vec![];
                while l.len() < nl + nd {
                    let (v, n) = match dec(&mut b, &h)? {
                        16 => (*l.last()?, 3 + b.bits(2)?),
                        17 => (0, 3 + b.bits(3)?),
                        18 => (0, 11 + b.bits(7)?),
                        s => (s as u8, 1),
                    };
                    l.resize(l.len() + n, v);
                }
                (build(&l[..nl]), build(&l[nl..nl + nd]))
            }
            _ => return None,
        };
        loop {
            match dec(&mut b, &lit)? {
                256 => break,
                s if s < 256 => o.push(s as u8),
                s => {
                    let s = s - 257;
                    let n = LB.get(s)? + b.bits(LE[s])?;
                    let k = dec(&mut b, &dist)?;
                    let back = DB.get(k)? + b.bits(if k < 4 { 0 } else { k / 2 - 1 })?;
                    let p = o.len().checked_sub(back)?;
                    (0..n).for_each(|i| o.push(o[p + i]));
                }
            }
        }
        if last == 1 {
            return Some(o);
        }
    }
}
