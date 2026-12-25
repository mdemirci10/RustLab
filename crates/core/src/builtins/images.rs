//! Picture files: imread, imwrite and imfinfo.
use super::*;

/// A decoded picture or one to be written; samples run along the rows, channels together.
#[derive(Clone)]
struct Pic {
    w: usize,
    h: usize,
    ch: usize,
    data: Vec<f64>,
    class: Class,
    /// Colours of an indexed picture, in the range 0 to 1.
    map: Option<Vec<[f64; 3]>>,
    alpha: Option<Vec<f64>>,
    /// Bits per pixel in the file.
    bits: usize,
}
/// What imwrite was asked for besides the picture.
struct Options {
    quality: u8,
    /// Seconds per frame.
    delay: f64,
    /// Repetitions of an animation; infinite for ever.
    repeat: Option<f64>,
    compression: String,
}

fn format_of(name: &str) -> Option<&'static str> {
    Some(match name.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "png" => "png",
        "jpg" | "jpeg" => "jpg",
        "gif" => "gif",
        "bmp" => "bmp",
        "tif" | "tiff" => "tif",
        _ => return None,
    })
}
/// The format by the first bytes of a file.
fn detect(b: &[u8]) -> R<&'static str> {
    Ok(match b {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xff, 0xd8, ..] => "jpg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'B', b'M', ..] => "bmp",
        [b'I', b'I', 42 | 43, 0, ..] | [b'M', b'M', 0, 42 | 43, ..] => "tif",
        _ => return err_id("MATLAB:imagesci:imread:fileFormat", "Unable to determine the picture format. Use a PNG, JPEG, GIF, BMP or TIFF file."),
    })
}
fn read_file(name: &str) -> R<Vec<u8>> {
    std::fs::read(name).map_err(|_| MError::new("MATLAB:imagesci:imread:fileDoesNotExist", format!("File \"{name}\" does not exist or cannot be read.")))
}
/// Column-major array from samples that run along the rows.
fn planes(data: &[f64], w: usize, h: usize, ch: usize, class: Class) -> Tensor {
    let mut o = Vec::with_capacity(data.len());
    for c in 0..ch {
        for x in 0..w {
            o.extend((0..h).map(|y| data[(y * w + x) * ch + c]));
        }
    }
    Tensor::with_class(norm_dims(vec![h, w, ch]), o, class)
}
fn map_value(m: &Option<Vec<[f64; 3]>>) -> Value {
    m.as_ref().map_or(Value::empty(), |m| Tensor::new(vec![m.len(), 3], (0..3).flat_map(|k| m.iter().map(move |c| c[k])).collect()).into())
}
/// Which of the frames 1 to `n` are wanted.
fn frames(v: Option<Value>, n: usize) -> R<Vec<usize>> {
    match v {
        None => Ok(vec![0]),
        Some(v) if v.str_opt().is_some_and(|s| s.eq_ignore_ascii_case("all")) => Ok((0..n).collect()),
        Some(v) => num(&v)?.re.iter().map(|x| if *x >= 1.0 && *x <= n as f64 && x.fract() == 0.0 { Ok(*x as usize - 1) } else { err(format!("The file has {n} frame(s); choose a frame between 1 and {n}.")) }).collect(),
    }
}

/// Pictures described by an array and, for indexed ones, a colour map.
fn pictures(t: &Tensor, map: Option<&Tensor>, alpha: Option<&Tensor>, format: &str) -> R<Vec<Pic>> {
    if t.im.is_some() {
        return err("Pictures must be real. Write abs(A) or real(A) instead.");
    }
    if t.re.is_empty() {
        return err("The picture is empty; give at least one pixel.");
    }
    let (h, w) = (t.dims[0], t.dims[1]);
    let (ch, n) = (t.dims.get(2).copied().unwrap_or(1), t.dims.iter().skip(3).product::<usize>());
    if !matches!(ch, 1 | 3) || map.is_some() && ch != 1 || n > 1 && !matches!(format, "gif" | "tif") {
        return err(format!("A picture must be M-by-N or M-by-N-by-3, but the array is {}.", dims_str(&t.dims, "x")));
    }
    let (class, deep) = match t.class {
        Class::UInt16 if matches!(format, "png" | "tif") && map.is_none() => (Class::UInt16, true),
        Class::UInt16 if map.is_none() => return err(format!("{} files hold 8 bits per sample. Convert with uint8(A / 257) or write a PNG or TIFF file.", format.to_uppercase())),
        Class::Logical if map.is_none() => (Class::Logical, false),
        Class::UInt8 | Class::UInt16 | Class::Logical | Class::Double | Class::Single => (Class::UInt8, false),
        c => return err(format!("Pictures of class {} cannot be written. Convert to uint8, uint16 or double first.", c.name())),
    };
    let colors = match map {
        None => None,
        Some(m) => {
            if m.cols() != 3 || m.rows() == 0 || m.rows() > 256 {
                return err("The colour map must have three columns and 1 to 256 rows.");
            }
            Some((0..m.rows()).map(|i| [0, 1, 2].map(|k| m.at(i, k).clamp(0.0, 1.0))).collect::<Vec<_>>())
        }
    };
    let top = colors.as_ref().map_or(255.0, |c| c.len() as f64 - 1.0);
    let sample = |x: f64| match (t.class.is_float(), &colors) {
        // Real numbers count colours from 1, integers from 0.
        (true, Some(_)) => (x - 1.0).round().clamp(0.0, top),
        (false, Some(_)) => x.clamp(0.0, top),
        (true, None) => Class::UInt8.fit(x * 255.0),
        (false, None) => x,
    };
    let full = if deep { 65535.0 } else { 255.0 };
    let alpha = match alpha {
        None => None,
        Some(a) if a.dims != [h, w] => return err("The alpha channel must have as many rows and columns as the picture."),
        Some(a) => {
            let k = match a.class { Class::UInt8 => full / 255.0, Class::UInt16 => full / 65535.0, _ => full };
            Some((0..h).flat_map(|y| (0..w).map(move |x| (a.at(y, x) * k).round().clamp(0.0, full))).collect())
        }
    };
    let size = h * w * ch;
    Ok((0..n)
        .map(|f| {
            let p = &t.re[f * size..(f + 1) * size];
            let data = (0..h).flat_map(|y| (0..w).flat_map(move |x| (0..ch).map(move |c| p[y + x * h + c * h * w]))).map(sample).collect();
            Pic { w, h, ch, data, class, map: colors.clone(), alpha: alpha.clone(), bits: 0 }
        })
        .collect())
}

#[cfg(feature = "images")]
mod files {
    use super::*;
    use std::io::Cursor;

    fn bad<T>(e: impl std::fmt::Display) -> R<T> {
        err_id("MATLAB:imagesci:imread:libraryError", format!("The picture cannot be decoded ({e}). Use an intact file, or save it again as a plain PNG."))
    }
    fn failed<T>(e: impl std::fmt::Display) -> R<T> {
        err_id("MATLAB:imagesci:imwrite:libraryError", format!("The picture cannot be encoded ({e}). Try another format such as PNG."))
    }
    fn size(w: usize, h: usize, ch: usize) -> R<usize> {
        check_size(&[w, h, ch])?;
        if w * h == 0 {
            return bad("it has no pixels");
        }
        Ok(w * h * ch)
    }
    /// Samples of `bits` bits from rows of `line` bytes, the high bits first.
    fn unpack(b: &[u8], line: usize, n: usize, h: usize, bits: usize) -> Vec<f64> {
        let get = |r: &[u8], i: usize| match bits {
            8 => r[i] as f64,
            16 => (r[2 * i] as u32 * 256 + r[2 * i + 1] as u32) as f64,
            _ => (r[i * bits / 8] >> (8 - bits - i * bits % 8) & ((1 << bits) - 1)) as f64,
        };
        (0..h).flat_map(|y| (0..n).map(move |i| (y, i))).map(|(y, i)| get(&b[y * line..], i)).collect()
    }
    fn colors(p: &[u8]) -> Vec<[f64; 3]> {
        p.chunks_exact(3).map(|c| [0, 1, 2].map(|k| c[k] as f64 / 255.0)).collect()
    }
    fn bytes(p: &Option<Vec<[f64; 3]>>) -> Vec<u8> {
        p.iter().flatten().flatten().map(|x| (x * 255.0).round() as u8).collect()
    }
    /// The class for gray samples of few bits, and the factor that spreads them over it.
    fn gray(bits: usize) -> (Class, f64) {
        match bits {
            1 => (Class::Logical, 1.0),
            16 => (Class::UInt16, 1.0),
            _ => (Class::UInt8, 255.0 / ((1u32 << bits) - 1) as f64),
        }
    }

    pub fn decode(b: &[u8], format: &str, which: &mut dyn FnMut(usize) -> R<Vec<usize>>) -> R<Vec<Pic>> {
        match format {
            "gif" => read_gif(b, which),
            "tif" => read_tiff(b, which),
            _ => {
                let p = match format { "png" => read_png(b)?, "bmp" => read_bmp(b)?, _ => read_jpeg(b)? };
                Ok(which(1)?.iter().map(|_| p.clone()).collect())
            }
        }
    }
    fn read_png(b: &[u8]) -> R<Pic> {
        let mut d = png::Decoder::new(Cursor::new(b));
        d.set_transformations(png::Transformations::IDENTITY);
        let mut r = d.read_info().or_else(bad)?;
        let i = r.info();
        let (w, h, depth) = (i.width as usize, i.height as usize, i.bit_depth as usize);
        let (color, trns, palette) = (i.color_type, i.trns.as_ref().map(|t| t.to_vec()), i.palette.as_ref().map(|p| colors(p)));
        let ch = color.samples();
        size(w, h, ch)?;
        let Some(n) = r.output_buffer_size() else { return bad("too large") };
        let mut buf = vec![0; n];
        let line = r.next_frame(&mut buf).or_else(bad)?.line_size;
        let v = unpack(&buf, line, w * ch, h, depth);
        let bits = depth * ch;
        if color == png::ColorType::Indexed {
            let alpha = trns.map(|t| v.iter().map(|i| t.get(*i as usize).map_or(255.0, |x| *x as f64)).collect());
            return Ok(Pic { w, h, ch, data: v, class: Class::UInt8, map: palette, alpha, bits });
        }
        let (class, k) = if ch == 1 { gray(depth) } else { gray(depth.max(8)) };
        let top = if depth == 16 { 65535.0 } else { 255.0 };
        // An alpha channel, or one colour that is transparent.
        let solid = if matches!(ch, 2 | 4) { ch - 1 } else { ch };
        let alpha = if solid < ch {
            Some(v.chunks_exact(ch).map(|p| p[solid]).collect())
        } else {
            trns.filter(|t| t.len() >= 2 * ch).map(|t| v.chunks_exact(ch).map(|p| if p.iter().enumerate().all(|(i, x)| *x == (t[2 * i] as u32 * 256 + t[2 * i + 1] as u32) as f64) { 0.0 } else { top }).collect())
        };
        let data = v.chunks_exact(ch).flat_map(|p| &p[..solid]).map(|x| x * k).collect();
        Ok(Pic { w, h, ch: solid, data, class, map: None, alpha, bits })
    }
    fn read_jpeg(b: &[u8]) -> R<Pic> {
        let i = image::load_from_memory_with_format(b, image::ImageFormat::Jpeg).or_else(bad)?;
        let (w, h) = (i.width() as usize, i.height() as usize);
        let (ch, v) = match i {
            image::DynamicImage::ImageLuma8(g) => (1, g.into_raw()),
            i => (3, i.into_rgb8().into_raw()),
        };
        Ok(Pic { w, h, ch, data: v.into_iter().map(f64::from).collect(), class: Class::UInt8, map: None, alpha: None, bits: 8 * ch })
    }
    fn read_bmp(b: &[u8]) -> R<Pic> {
        use image::ImageDecoder;
        let d = image::codecs::bmp::BmpDecoder::new(Cursor::new(b)).or_else(bad)?;
        let bits = b.get(28).map_or(0, |x| *x as usize);
        let map = d.get_palette().map(|p| p.iter().map(|c| c.map(|x| x as f64 / 255.0)).collect::<Vec<_>>());
        let (w, h) = d.dimensions();
        let (w, h) = (w as usize, h as usize);
        size(w, h, 4)?;
        let u = |p: usize| b.get(p..p + 4).map_or(0, |x| i32::from_le_bytes(x.try_into().unwrap()));
        let (start, packed) = (u(10) as usize, u(30) != 0);
        // The colour numbers of ordinary files are read here, since the decoder gives colours only.
        if let (Some(_), false, 1 | 2 | 4 | 8) = (&map, packed, bits) {
            let line = (w * bits).div_ceil(32) * 4;
            let Some(rows) = b.get(start..start.saturating_add(line * h)) else { return bad("too few pixels") };
            let mut v = unpack(rows, line, w, h, bits);
            // The decoder fills short maps up to 256 colours.
            let used = if u(46) > 0 { u(46) as usize } else { 1 << bits };
            let map = map.map(|mut m| { m.truncate(used); m });
            // Rows run from the bottom up unless the height is negative.
            if u(22) > 0 {
                v = v.chunks(w).rev().flatten().copied().collect();
            }
            return Ok(Pic { w, h, ch: 1, data: v, class: Class::UInt8, map, alpha: None, bits });
        }
        let v = image::DynamicImage::from_decoder(d).or_else(bad)?.into_rgb8().into_raw();
        if let Some(mut m) = map {
            let data = v.chunks_exact(3).map(|c| number(&mut m, [0, 1, 2].map(|k| c[k] as f64 / 255.0))).collect();
            return Ok(Pic { w, h, ch: 1, data, class: Class::UInt8, map: Some(m), alpha: None, bits });
        }
        Ok(Pic { w, h, ch: 3, data: v.into_iter().map(f64::from).collect(), class: Class::UInt8, map: None, alpha: None, bits })
    }
    fn gif_frames(b: &[u8]) -> R<(gif::Decoder<Cursor<&[u8]>>, Vec<gif::Frame<'static>>)> {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::Indexed);
        let mut d = o.read_info(Cursor::new(b)).or_else(bad)?;
        let mut v = vec![];
        let mut total = 0;
        while let Some(f) = d.read_next_frame().or_else(bad)? {
            total += f.buffer.len();
            check_size(&[total])?;
            v.push(f.clone());
        }
        Ok((d, v))
    }
    fn read_gif(b: &[u8], which: &mut dyn FnMut(usize) -> R<Vec<usize>>) -> R<Vec<Pic>> {
        let (d, all) = gif_frames(b)?;
        if all.is_empty() {
            return bad("it has no frames");
        }
        let (w, h) = (d.width() as usize, d.height() as usize);
        let want = which(all.len())?;
        let mut kept = vec![None; all.len()];
        // Colour maps in use, the global one first, and for every pixel its map and colour number.
        let mut maps = vec![d.global_palette().map_or(vec![], colors)];
        let back = (0, d.bg_color().map_or(0, |c| c as u8));
        // A frame may cover a part of the picture and show the one before through.
        let mut canvas = vec![back; size(w, h, 1)?];
        for (i, f) in all.iter().enumerate() {
            if want.iter().all(|k| *k < i) {
                break;
            }
            let own = match f.palette.as_deref().map(colors) {
                None => 0,
                Some(p) => maps.iter().position(|m| *m == p).unwrap_or_else(|| {
                    maps.push(p);
                    maps.len() - 1
                }),
            };
            if i == 0 {
                canvas.fill((own, back.1));
            }
            let before = canvas.clone();
            let (fw, fh, left, top) = (f.width as usize, f.height as usize, f.left as usize, f.top as usize);
            for y in 0..fh.min(h.saturating_sub(top)) {
                for x in 0..fw.min(w.saturating_sub(left)) {
                    let c = f.buffer[y * fw + x];
                    if f.transparent != Some(c) || i == 0 {
                        canvas[(y + top) * w + x + left] = (own, c);
                    }
                }
            }
            if want.contains(&i) {
                let mut map = maps[own].clone();
                let data = canvas.iter().map(|(m, c)| if *m == own { *c as f64 } else { number(&mut map, maps[*m].get(*c as usize).copied().unwrap_or([0.0; 3])) }).collect();
                let alpha = f.transparent.filter(|_| i == 0).map(|t| canvas.iter().map(|c| if c.1 == t { 0.0 } else { 255.0 }).collect());
                kept[i] = Some(Pic { w, h, ch: 1, data, class: Class::UInt8, map: Some(map), alpha, bits: 8 });
            }
            match f.dispose {
                gif::DisposalMethod::Previous => canvas = before,
                gif::DisposalMethod::Background => canvas.fill(back),
                _ => {}
            }
        }
        Ok(want.iter().filter_map(|k| kept[*k].clone()).collect())
    }
    /// The number of a colour in a map, which grows as long as there is room; then the nearest one.
    pub fn number(map: &mut Vec<[f64; 3]>, c: [f64; 3]) -> f64 {
        if let Some(k) = map.iter().position(|m| *m == c) {
            return k as f64;
        }
        if map.len() < 256 {
            map.push(c);
            return map.len() as f64 - 1.0;
        }
        let far = |m: &[f64; 3]| (0..3).map(|k| (m[k] - c[k]).powi(2)).sum::<f64>();
        (0..map.len()).min_by(|a, b| far(&map[*a]).total_cmp(&far(&map[*b]))).unwrap() as f64
    }
    /// Mark palette pages as gray ones, because the decoder gives indices only for those.
    fn hide_palettes(b: &mut [u8]) {
        let big = b[0] == b'M';
        let u = |b: &[u8], p: usize, n: usize| b.get(p..p.saturating_add(n)).map(|x| x.iter().enumerate().fold(0usize, |v, (i, c)| v | (*c as usize) << (8 * if big { n - 1 - i } else { i })));
        let mut at = if u(b, 2, 2) == Some(42) { u(b, 4, 4).unwrap_or(0) } else { 0 };
        for _ in 0..4096 {
            let Some(n) = u(b, at, 2).filter(|_| at > 0) else { return };
            for e in (0..n).map(|i| at + 2 + 12 * i) {
                if u(b, e, 2) == Some(262) && u(b, e + 8, 2) == Some(3) {
                    b[e + 8..e + 10].copy_from_slice(if big { &[0, 1] } else { &[1, 0] });
                }
            }
            at = u(b, at + 2 + 12 * n, 4).unwrap_or(0);
        }
    }
    fn read_tiff(b: &[u8], which: &mut dyn FnMut(usize) -> R<Vec<usize>>) -> R<Vec<Pic>> {
        use tiff::{decoder::DecodingResult as D, tags::Tag, ColorType as T};
        let mut b = b.to_vec();
        hide_palettes(&mut b);
        let mut d = tiff::decoder::Decoder::new(Cursor::new(&b[..])).or_else(bad)?;
        let mut n = 1;
        while d.more_images() && n < 65536 {
            d.next_image().or_else(bad)?;
            n += 1;
        }
        let mut out = vec![];
        for k in which(n)? {
            d.seek_to_image(k).or_else(bad)?;
            let (w, h) = d.dimensions().or_else(bad)?;
            let (w, h) = (w as usize, h as usize);
            let (ch, bits) = match d.colortype().or_else(bad)? {
                T::Gray(b) | T::Palette(b) => (1, b),
                T::GrayA(b) => (2, b),
                T::RGB(b) | T::YCbCr(b) | T::Lab(b) => (3, b),
                T::RGBA(b) | T::CMYK(b) => (4, b),
                T::CMYKA(b) => (5, b),
                T::Multiband { bit_depth, num_samples } => (num_samples as usize, bit_depth),
                _ => return bad("unknown colour type"),
            };
            let bits = bits as usize;
            let n = size(w, h, ch)?;
            if ch > 1 && d.find_tag_unsigned::<u16>(Tag::PlanarConfiguration).or_else(bad)? == Some(2) {
                return bad("its colours are stored in separate planes");
            }
            let map = d.find_tag(Tag::ColorMap).or_else(bad)?.and_then(|v| v.into_u16_vec().ok()).filter(|_| ch == 1).map(|m| {
                let k = m.len() / 3;
                (0..k).map(|i| [0, 1, 2].map(|c| m[i + c * k] as f64 / 65535.0)).collect::<Vec<_>>()
            });
            macro_rules! g { ($v:expr) => { $v.into_iter().map(|x| x as f64).collect::<Vec<f64>>() }; }
            let (mut class, mut v) = match d.read_image().or_else(bad)? {
                D::U8(v) if bits < 8 => {
                    let line = (w * ch * bits).div_ceil(8);
                    if v.len() < line * h || !matches!(bits, 1 | 2 | 4) {
                        return bad("unusual sample size");
                    }
                    let (c, k) = if map.is_some() || ch > 1 { (Class::UInt8, 1.0) } else { gray(bits) };
                    (c, unpack(&v, line, w * ch, h, bits).into_iter().map(|x| x * k).collect())
                }
                D::U8(v) => (Class::UInt8, g!(v)),
                D::U16(v) => (Class::UInt16, g!(v)),
                D::U32(v) => (Class::UInt32, g!(v)),
                D::U64(v) => (Class::UInt64, g!(v)),
                D::I8(v) => (Class::Int8, g!(v)),
                D::I16(v) => (Class::Int16, g!(v)),
                D::I32(v) => (Class::Int32, g!(v)),
                D::I64(v) => (Class::Int64, g!(v)),
                D::F32(v) => (Class::Single, g!(v)),
                D::F64(v) => (Class::Double, v),
                _ => return bad("unusual sample type"),
            };
            if v.len() < n {
                return bad("too few samples");
            }
            v.truncate(n);
            if map.is_some() && class == Class::Logical {
                class = Class::UInt8;
            }
            out.push(Pic { w, h, ch, data: v, class, map, alpha: None, bits: bits * ch });
        }
        Ok(out)
    }

    pub fn encode(p: &[Pic], format: &str, o: &Options, old: Option<&[u8]>) -> R<Vec<u8>> {
        let f = &p[0];
        let (w, h) = (f.w as u32, f.h as u32);
        // Pictures with a map become true colour where the format has no maps.
        let plain = |f: &Pic| -> (usize, Vec<u8>) {
            let k = if f.class == Class::Logical { 255.0 } else { 1.0 };
            match &f.map {
                Some(m) => (3, f.data.iter().flat_map(|i| m[*i as usize].map(|x| (x * 255.0).round() as u8)).collect()),
                None => (f.ch, f.data.iter().map(|x| (x * k) as u8).collect()),
            }
        };
        let indices = |f: &Pic| f.data.iter().map(|x| *x as u8).collect::<Vec<_>>();
        match format {
            "png" => write_png(f),
            "jpg" => {
                let (ch, v) = plain(f);
                let mut b = vec![];
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut b, o.quality).encode(&v, w, h, if ch == 1 { image::ExtendedColorType::L8 } else { image::ExtendedColorType::Rgb8 }).or_else(failed)?;
                Ok(b)
            }
            "bmp" => {
                let mut b = vec![];
                let mut e = image::codecs::bmp::BmpEncoder::new(&mut b);
                let r = match &f.map {
                    Some(m) => e.encode_with_palette(&indices(f), w, h, image::ExtendedColorType::L8, Some(&m.iter().map(|c| c.map(|x| (x * 255.0).round() as u8)).collect::<Vec<_>>())),
                    None => {
                        let (ch, v) = plain(f);
                        e.encode(&v, w, h, if ch == 1 { image::ExtendedColorType::L8 } else { image::ExtendedColorType::Rgb8 })
                    }
                };
                r.or_else(failed)?;
                Ok(b)
            }
            "gif" => {
                let (Ok(w), Ok(h)) = (u16::try_from(w), u16::try_from(h)) else { return failed("GIF pictures have at most 65535 rows and columns") };
                let (mut all, mut repeat) = (vec![], o.repeat);
                let mut first = vec![];
                if let Some(b) = old {
                    let (d, v) = gif_frames(b)?;
                    if (d.width(), d.height()) != (w, h) {
                        return err(format!("The frame must be {}x{} like those in the file.", d.height(), d.width()));
                    }
                    first = d.global_palette().map_or(vec![], |p| p.to_vec());
                    all = v;
                    repeat = repeat.or(match d.repeat() { gif::Repeat::Infinite => Some(f64::INFINITY), gif::Repeat::Finite(n) => Some(n as f64) });
                }
                for f in p {
                    let mut g = if f.ch == 3 {
                        gif::Frame::from_rgb_speed(w, h, &plain(f).1, 10)
                    } else {
                        let map = if f.map.is_some() { bytes(&f.map) } else if f.class == Class::Logical { vec![0, 0, 0, 255, 255, 255] } else { (0..=255).flat_map(|k| [k; 3]).collect() };
                        gif::Frame::from_palette_pixels(w, h, indices(f), map, None)
                    };
                    g.delay = (o.delay * 100.0).round().clamp(0.0, 65535.0) as u16;
                    all.push(g);
                }
                if first.is_empty() {
                    first = all[0].palette.clone().unwrap_or_default();
                }
                let mut b = vec![];
                let mut e = gif::Encoder::new(&mut b, w, h, &first).or_else(failed)?;
                match repeat {
                    Some(n) if n.is_infinite() => e.set_repeat(gif::Repeat::Infinite).or_else(failed)?,
                    Some(n) if n > 0.0 => e.set_repeat(gif::Repeat::Finite(n.min(65535.0) as u16)).or_else(failed)?,
                    _ => {}
                }
                for f in &mut all {
                    if f.palette.as_ref() == Some(&first) {
                        f.palette = None;
                    }
                    e.write_frame(f).or_else(failed)?;
                }
                drop(e);
                Ok(b)
            }
            _ => {
                use tiff::encoder::{colortype as c, Compression, TiffEncoder};
                let mut all = old.map_or(Ok(vec![]), |b| read_tiff(b, &mut |n| Ok((0..n).collect())))?;
                all.extend_from_slice(p);
                let mut b = Cursor::new(vec![]);
                let kind = match o.compression.as_str() {
                    "none" => Compression::Uncompressed,
                    "lzw" => Compression::Lzw,
                    "deflate" => Compression::Deflate(Default::default()),
                    "packbits" => Compression::Packbits,
                    k => return err(format!("Unknown compression '{k}'. Use 'none', 'packbits', 'lzw' or 'deflate'.")),
                };
                let mut e = TiffEncoder::new(&mut b).or_else(failed)?.with_compression(kind);
                for f in &all {
                    let (w, h) = (f.w as u32, f.h as u32);
                    let deep = || f.data.iter().map(|x| *x as u16).collect::<Vec<_>>();
                    match (&f.map, f.ch, f.class) {
                        (Some(m), ..) => {
                            let mut i = e.new_image::<Indexed>(w, h).or_else(failed)?;
                            let mut m = m.clone();
                            m.resize(256, [0.0; 3]);
                            let m: Vec<u16> = (0..3).flat_map(|k| m.iter().map(move |c| (c[k] * 65535.0).round() as u16)).collect();
                            i.encoder().write_tag(tiff::tags::Tag::ColorMap, &m[..]).or_else(failed)?;
                            i.write_data(&indices(f)).or_else(failed)?;
                        }
                        (_, 1, Class::UInt16) => e.write_image::<c::Gray16>(w, h, &deep()).or_else(failed)?,
                        (_, 3, Class::UInt16) => e.write_image::<c::RGB16>(w, h, &deep()).or_else(failed)?,
                        (_, 1, Class::UInt8 | Class::Logical) => e.write_image::<c::Gray8>(w, h, &plain(f).1).or_else(failed)?,
                        (_, 3, Class::UInt8 | Class::Logical) => e.write_image::<c::RGB8>(w, h, &plain(f).1).or_else(failed)?,
                        _ => return err("The TIFF file has pages of a kind that would be lost by appending. Write to a new file instead."),
                    }
                }
                drop(e);
                Ok(b.into_inner())
            }
        }
    }
    struct Indexed;
    impl tiff::encoder::colortype::ColorType for Indexed {
        type Inner = u8;
        const TIFF_VALUE: tiff::tags::PhotometricInterpretation = tiff::tags::PhotometricInterpretation::RGBPalette;
        const BITS_PER_SAMPLE: &'static [u16] = &[8];
        const SAMPLE_FORMAT: &'static [tiff::tags::SampleFormat] = &[tiff::tags::SampleFormat::Uint];
        fn horizontal_predict(row: &[u8], result: &mut Vec<u8>) {
            tiff::encoder::colortype::Gray8::horizontal_predict(row, result)
        }
    }
    fn write_png(f: &Pic) -> R<Vec<u8>> {
        let mut b = vec![];
        let mut e = png::Encoder::new(&mut b, f.w as u32, f.h as u32);
        let mut data: Vec<u8>;
        if let Some(m) = &f.map {
            e.set_color(png::ColorType::Indexed);
            e.set_palette(bytes(&f.map));
            data = f.data.iter().map(|x| *x as u8).collect();
            if let Some(a) = &f.alpha {
                // Palettes keep one alpha value for every colour.
                let mut t = vec![255; m.len()];
                data.iter().zip(a).for_each(|(i, a)| t[*i as usize] = *a as u8);
                e.set_trns(t);
            }
        } else if f.class == Class::Logical && f.ch == 1 && f.alpha.is_none() {
            e.set_depth(png::BitDepth::One);
            data = f.data.chunks(f.w).flat_map(|r| r.chunks(8).map(|c| c.iter().enumerate().fold(0, |v, (i, x)| v | (*x as u8) << (7 - i))).collect::<Vec<_>>()).collect();
        } else {
            let deep = f.class == Class::UInt16;
            let k = if f.class == Class::Logical { 255.0 } else { 1.0 };
            e.set_color(match (f.ch, f.alpha.is_some()) {
                (1, false) => png::ColorType::Grayscale,
                (1, true) => png::ColorType::GrayscaleAlpha,
                (_, false) => png::ColorType::Rgb,
                _ => png::ColorType::Rgba,
            });
            e.set_depth(if deep { png::BitDepth::Sixteen } else { png::BitDepth::Eight });
            data = vec![];
            let mut put = |x: f64| if deep { data.extend((x as u16).to_be_bytes()) } else { data.push(x as u8) };
            for (i, p) in f.data.chunks_exact(f.ch).enumerate() {
                p.iter().for_each(|x| put(x * k));
                if let Some(a) = &f.alpha {
                    put(a[i]);
                }
            }
        }
        let mut w = e.write_header().or_else(failed)?;
        w.write_image_data(&data).or_else(failed)?;
        w.finish().or_else(failed)?;
        Ok(b)
    }
}
#[cfg(not(feature = "images"))]
mod files {
    use super::*;
    const OFF: &str = "This build has no picture files. Build RustLab with the feature 'images'.";
    pub fn decode(_: &[u8], _: &str, _: &mut dyn FnMut(usize) -> R<Vec<usize>>) -> R<Vec<Pic>> {
        err(OFF)
    }
    pub fn number(_: &mut Vec<[f64; 3]>, _: [f64; 3]) -> f64 {
        0.0
    }
    pub fn encode(_: &[Pic], _: &str, _: &Options, _: Option<&[u8]>) -> R<Vec<u8>> {
        err(OFF)
    }
}

pub fn register(t: &mut Table) {
    def!(t, "imread", 1, 9, |it, a, n| {
        let back = take_opt(&mut a, "BackgroundColor");
        let mut which = take_opt(&mut a, "Frames").or_else(|| take_opt(&mut a, "Index"));
        let b = read_file(&a[0].str()?)?;
        for v in a.drain(1..) {
            match v.str_opt() {
                Some(s) if format_of(&s).is_none() => return err(format!("Unknown option '{s}'. Use 'Frames', 'Index', 'BackgroundColor' or a format such as 'png'.")),
                Some(_) => {}
                None => which = Some(v),
            }
        }
        let mut p = files::decode(&b, detect(&b)?, &mut |n| frames(which.clone(), n))?;
        // Frames with maps of their own are brought to the first one, because there is one map to return.
        if let Some(mut map) = p.first().and_then(|f| f.map.clone()) {
            for f in &mut p {
                let Some(own) = f.map.take().filter(|m| *m != map) else { continue };
                let to: Vec<f64> = own.iter().map(|c| files::number(&mut map, *c)).collect();
                f.data.iter_mut().for_each(|x| *x = to.get(*x as usize).copied().unwrap_or(0.0));
            }
            p.iter_mut().for_each(|f| f.map = Some(map.clone()));
        }
        let Some(f) = p.first() else { return err("The file holds no picture.") };
        let top = if f.class == Class::UInt16 { 65535.0 } else { 255.0 };
        let mut all = vec![];
        for p in &p {
            if (p.w, p.h, p.ch, p.class) != (f.w, f.h, f.ch, f.class) {
                return err("The frames differ in size or type. Read them one at a time.");
            }
            let mut data = p.data.clone();
            // Without a place for the alpha channel the picture is laid on a background, black unless given.
            if let (Some(al), None, true) = (&p.alpha, &p.map, n < 3 && back.as_ref().is_none_or(|v| !v.is_text())) {
                let color = back.as_ref().map_or(Ok(vec![0.0]), |v| num(v).map(|t| t.re.clone()))?;
                if color.is_empty() {
                    return err("The background colour needs one value, or three for a colour picture.");
                }
                for (i, x) in data.iter_mut().enumerate() {
                    let w = al[i / p.ch] / top;
                    let back = color[(i % p.ch).min(color.len() - 1)] * if p.class == Class::Logical { 1.0 } else { top };
                    *x = (*x * w + back * (1.0 - w)).round();
                }
            }
            all.extend(planes(&data, p.w, p.h, p.ch, p.class).re);
        }
        let x = Tensor::with_class(norm_dims(vec![f.h, f.w, f.ch, p.len()]), all, f.class);
        let alpha = f.alpha.as_ref().map_or(Value::empty(), |v| planes(v, f.w, f.h, 1, if f.class == Class::UInt16 { f.class } else { Class::UInt8 }).into());
        Ok(vec![x.into(), map_value(&f.map), alpha])
    });
    def!(t, "imwrite", 2, 99, |it, a, n| {
        let x = num(&a[0])?.clone();
        let mut rest = a.split_off(1).into_iter().peekable();
        let map = if rest.peek().is_some_and(|v| !v.is_text()) { rest.next() } else { None };
        let Some(name) = rest.next() else { return err("Give the name of the file, such as 'picture.png'.") };
        let name = name.str()?;
        let mut rest: Vec<Value> = rest.collect();
        let mut format = std::path::Path::new(&name).extension().and_then(|e| format_of(&e.to_string_lossy()));
        if rest.len() % 2 == 1 {
            let f = rest.remove(0).str()?;
            format = format_of(&f);
            if format.is_none() {
                return err(format!("Unknown picture format '{f}'. Use png, jpg, gif, bmp or tif."));
            }
        }
        let Some(format) = format else { return err_id("MATLAB:imagesci:imwrite:fileFormat", "Unable to determine the picture format from the file name. Use the extension png, jpg, gif, bmp or tif, or name the format.") };
        let mut o = Options { quality: 75, delay: 0.5, repeat: None, compression: "packbits".into() };
        let (mut alpha, mut append) = (None, false);
        for p in rest.chunks(2) {
            let k = p[0].str()?;
            match k.to_ascii_lowercase().as_str() {
                "quality" => {
                    let q = p[1].scalar()?;
                    if !(0.0..=100.0).contains(&q) {
                        return err("The quality must lie between 0 and 100.");
                    }
                    o.quality = q.round().max(1.0) as u8;
                }
                "alpha" if format == "png" => alpha = Some(num(&p[1])?.clone()),
                "alpha" => return err("Only PNG files take an alpha channel. Use the extension png."),
                "delaytime" => o.delay = p[1].scalar()?,
                "loopcount" => o.repeat = Some(p[1].scalar()?),
                "compression" => o.compression = p[1].str()?.to_ascii_lowercase(),
                "writemode" => append = p[1].str()?.eq_ignore_ascii_case("append"),
                "comment" | "author" | "description" | "software" | "copyright" | "title" | "source" | "disclaimer" | "warning" => {}
                _ => return err(format!("Unknown option '{k}'. Use 'Quality', 'Alpha', 'Compression', 'WriteMode', 'DelayTime' or 'LoopCount'.")),
            }
        }
        if append && !matches!(format, "gif" | "tif") {
            return err("Only GIF and TIFF files hold several pictures. Leave out 'WriteMode' or change the format.");
        }
        let map = map.as_ref().map(num).transpose()?;
        let p = pictures(&x, map, alpha.as_ref(), format)?;
        let old = if append && std::path::Path::new(&name).is_file() { Some(read_file(&name)?) } else { None };
        let b = files::encode(&p, format, &o, old.as_deref())?;
        std::fs::write(&name, b).map_err(|e| MError::new("MATLAB:imagesci:imwrite:fileOpen", format!("Unable to write '{name}': {e}")))?;
        Ok(vec![])
    });
    def!(t, "imfinfo", 1, 2, |it, a, n| {
        let name = a[0].str()?;
        let b = read_file(&name)?;
        let format = detect(&b)?;
        let full = io::full_path(&name).map_or(name, |p| p.display().to_string());
        let p = files::decode(&b, format, &mut |n| Ok((0..n).collect()))?;
        let keys = ["Filename", "FileSize", "Format", "Width", "Height", "BitDepth", "ColorType", "Colormap", "Transparency"];
        let rows = p
            .iter()
            .map(|p| {
                let color = if p.map.is_some() { "indexed" } else if p.ch < 3 { "grayscale" } else if p.ch == 3 { "truecolor" } else { "CMYK" };
                let clear = if p.alpha.is_none() { "none" } else if p.map.is_some() || p.bits != (p.ch + 1) * if p.class == Class::UInt16 { 16 } else { 8 } { "simple" } else { "alpha" };
                vec![full.as_str().into(), (b.len() as f64).into(), format.into(), (p.w as f64).into(), (p.h as f64).into(), (p.bits as f64).into(), color.into(), map_value(&p.map), clear.into()]
            })
            .collect::<Vec<Vec<Value>>>();
        one(StructArr { keys: keys.iter().map(|k| std::rc::Rc::from(*k)).collect(), elems: Arr::col(rows), cls: None })
    });
}
