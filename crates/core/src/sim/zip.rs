//! Zip archives, as far as .slx files need them.
use crate::value::{err, R};
use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec_with_limit};

/// Unpacked size at which a file counts as damaged or hostile.
const LIMIT: usize = 512 << 20;

fn crc(d: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let t = TABLE.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 })));
    !d.iter().fold(!0u32, |c, b| t[((c ^ *b as u32) & 255) as usize] ^ c >> 8)
}
fn at(d: &[u8], i: usize, n: usize) -> Option<usize> {
    Some(d.get(i..i.checked_add(n)?)?.iter().rev().fold(0, |v, b| v << 8 | *b as usize))
}
/// Names and contents of all files in the archive.
pub fn read(d: &[u8]) -> R<Vec<(String, Vec<u8>)>> {
    let damaged = || crate::value::MError::new("", "The file is damaged or is not an .slx file.");
    // The directory is found from its end record, which a comment may follow.
    let end = (d.len().saturating_sub(65_557)..d.len().saturating_sub(21)).rev().find(|i| d[*i..].starts_with(b"PK\x05\x06")).ok_or_else(damaged)?;
    let (n, mut p) = (at(d, end + 10, 2).ok_or_else(damaged)?, at(d, end + 16, 4).ok_or_else(damaged)?);
    let mut o = vec![];
    let mut total = 0;
    for _ in 0..n {
        let one = || -> Option<(String, Vec<u8>, usize)> {
            if !d.get(p..)?.starts_with(b"PK\x01\x02") {
                return None;
            }
            let (method, sum) = (at(d, p + 10, 2)?, at(d, p + 16, 4)? as u32);
            let (packed, size) = (at(d, p + 20, 4)?, at(d, p + 24, 4)?);
            let (name, extra, note, head) = (at(d, p + 28, 2)?, at(d, p + 30, 2)?, at(d, p + 32, 2)?, at(d, p + 42, 4)?);
            let name = String::from_utf8_lossy(d.get(p + 46..p + 46 + name)?).replace('\\', "/");
            let start = head + 30 + at(d, head + 26, 2)? + at(d, head + 28, 2)?;
            let raw = d.get(start..start.checked_add(packed)?)?;
            if size > LIMIT - total {
                return None;
            }
            let data = match method {
                0 => raw.to_vec(),
                8 => decompress_to_vec_with_limit(raw, size).ok()?,
                _ => return None,
            };
            (data.len() == size && crc(&data) == sum).then_some((name.clone(), data, p + 46 + at(d, p + 28, 2)? + extra + note))
        };
        let (name, data, next) = one().ok_or_else(damaged)?;
        p = next;
        total += data.len();
        if !name.ends_with('/') {
            o.push((name.trim_start_matches('/').to_string(), data));
        }
    }
    if o.is_empty() { err("The file is empty.") } else { Ok(o) }
}
pub fn write(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let (mut o, mut dir) = (vec![], vec![]);
    for (name, data) in files {
        let z = compress_to_vec(data, 6);
        let (method, body) = if z.len() < data.len() { (8u16, &z) } else { (0, data) };
        let mut head = vec![];
        // Version, flags (names are UTF-8), method, and 1 January 1980 as the time.
        for v in [20u16, 0x800, method, 0, 0x21] {
            head.extend(v.to_le_bytes());
        }
        for v in [crc(data), body.len() as u32, data.len() as u32] {
            head.extend(v.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend([0, 0]);
        let start = o.len() as u32;
        o.extend(b"PK\x03\x04");
        o.extend(&head);
        o.extend(name.as_bytes());
        o.extend(body);
        dir.extend(b"PK\x01\x02\x14\x00");
        dir.extend(&head);
        dir.extend([0; 10]);
        dir.extend(start.to_le_bytes());
        dir.extend(name.as_bytes());
    }
    let (at, n) = (o.len() as u32, files.len() as u16);
    o.extend(&dir);
    o.extend(b"PK\x05\x06\0\0\0\0");
    o.extend(n.to_le_bytes());
    o.extend(n.to_le_bytes());
    o.extend((dir.len() as u32).to_le_bytes());
    o.extend(at.to_le_bytes());
    o.extend([0, 0]);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let v = vec![("a/b.xml".to_string(), b"hello ".repeat(100)), ("é".into(), vec![1, 2, 3])];
        assert_eq!(read(&write(&v)).unwrap(), v);
        assert_eq!(crc(b"123456789"), 0xcbf4_3926);
        let mut z = write(&v);
        z[40] ^= 1;
        assert!(read(&z).is_err() && read(&z[..50]).is_err() && read(b"").is_err());
    }
}
