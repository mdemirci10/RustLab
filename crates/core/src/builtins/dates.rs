//! Calendar arithmetic and text for the datetime and duration classes, which
//! keep milliseconds since 1970, and small helpers of the table class.
use super::lang::{civil, datenum, now_local, offset};
use super::*;

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Runs of the same letter, quoted text and single other characters.
enum Part {
    Field(char, usize),
    Text(String),
}
fn parts(f: &str) -> Vec<Part> {
    let c: Vec<char> = f.chars().collect();
    let (mut v, mut i) = (vec![], 0);
    while i < c.len() {
        if c[i] == '\'' {
            let mut s = String::new();
            i += 1;
            while i < c.len() {
                if c[i] == '\'' {
                    if c.get(i + 1) == Some(&'\'') {
                        i += 1;
                    } else {
                        break;
                    }
                }
                s.push(c[i]);
                i += 1;
            }
            i += 1;
            v.push(Part::Text(if s.is_empty() { "'".into() } else { s }));
        } else if c[i].is_ascii_alphabetic() {
            let n = c[i..].iter().take_while(|x| **x == c[i]).count();
            v.push(Part::Field(c[i], n));
            i += n;
        } else {
            v.push(Part::Text(c[i].to_string()));
            i += 1;
        }
    }
    v
}
/// Year, month, day, hour, minute, second and milliseconds within the second.
fn fields(ms: f64) -> ([f64; 6], f64) {
    let s = (ms / 1000.0).floor();
    (civil(s), ms - s * 1000.0)
}
fn week_day(ms: f64) -> usize {
    ((ms / 86_400_000.0).floor() + 4.0).rem_euclid(7.0) as usize
}
fn date_text(ms: f64, f: &[Part]) -> String {
    if !ms.is_finite() {
        return if ms.is_nan() { "NaT".into() } else if ms > 0.0 { "Inf".into() } else { "-Inf".into() };
    }
    // Rounded to what the format can show, so that 59.9999999 does not print as 60.
    let digits = f.iter().map(|p| if let Part::Field('S', n) = p { *n as i32 } else { 0 }).max().unwrap_or(0);
    let unit = 10f64.powi((3 - digits).min(0));
    let ms = if digits >= 3 { (ms / unit).round() * unit } else { (ms * 1000.0).round() / 1000.0 };
    let (c, frac) = fields(ms);
    let mut o = String::new();
    for p in f {
        let Part::Field(k, n) = p else {
            if let Part::Text(t) = p {
                o += t;
            }
            continue;
        };
        let n = *n;
        let num = |x: f64| format!("{:0n$}", x as i64);
        o += &match k {
            'y' | 'u' if n == 2 => format!("{:02}", c[0] as i64 % 100),
            'y' | 'u' => num(c[0]),
            'Q' | 'q' => num(((c[1] - 1.0) / 3.0).floor() + 1.0),
            'M' | 'L' => match n {
                1 | 2 => num(c[1]),
                3 => MONTHS[c[1] as usize - 1][..3].into(),
                4 => MONTHS[c[1] as usize - 1].into(),
                _ => MONTHS[c[1] as usize - 1][..1].into(),
            },
            'd' => num(c[2]),
            'D' => num((ms / 86_400_000.0).floor() - (datenum(&[c[0], 1.0, 1.0]) - 719529.0) + 1.0),
            'e' | 'E' | 'c' => match n {
                1 | 2 if *k == 'e' => num(week_day(ms) as f64 + 1.0),
                4 => DAYS[week_day(ms)].into(),
                5 => DAYS[week_day(ms)][..1].into(),
                _ => DAYS[week_day(ms)][..3].into(),
            },
            'H' => num(c[3]),
            'k' => num(if c[3] == 0.0 { 24.0 } else { c[3] }),
            'h' | 'K' => num(if *k == 'h' && c[3] % 12.0 == 0.0 { 12.0 } else { c[3] % 12.0 }),
            'm' => num(c[4]),
            's' => num(c[5]),
            'S' => format!("{:0n$}", (frac / 1000.0 * 10f64.powi(n as i32)).floor() as i64),
            'a' => if c[3] < 12.0 { "AM".into() } else { "PM".into() },
            _ => String::new(),
        };
    }
    o
}
/// Milliseconds for text in the given format. None when it does not fit.
fn parse_date(s: &str, f: &[Part]) -> Option<f64> {
    let c: Vec<char> = s.trim().chars().collect();
    let mut i = 0;
    let mut v = [f64::NAN, 1.0, 1.0, 0.0, 0.0, 0.0];
    let (mut ms, mut pm, mut has_date) = (0.0, None, false);
    let word = |i: &mut usize, list: &[&str], n: usize| -> Option<usize> {
        let w: String = c[*i..].iter().take_while(|x| x.is_alphabetic()).collect::<String>().to_lowercase();
        let k = list.iter().position(|m| { let m = m.to_lowercase(); if n == 3 { w == m[..3] || w == m } else { w == m } })?;
        *i += w.chars().count();
        Some(k)
    };
    for (k, p) in f.iter().enumerate() {
        match p {
            Part::Text(t) => {
                for x in t.chars() {
                    if c.get(i) != Some(&x) {
                        return None;
                    }
                    i += 1;
                }
            }
            Part::Field('M', n) if *n >= 3 => {
                v[1] = word(&mut i, &MONTHS, *n)? as f64 + 1.0;
                has_date = true;
            }
            Part::Field('e' | 'E', n) if *n >= 3 => {
                word(&mut i, &DAYS, *n)?;
            }
            Part::Field('a', _) => {
                let w: String = c[i..].iter().take(2).collect::<String>().to_lowercase();
                pm = Some(match &*w { "am" => false, "pm" => true, _ => return None });
                i += 2;
            }
            Part::Field(k2, n) => {
                let neg = *k2 == 'y' && c.get(i) == Some(&'-');
                if neg {
                    i += 1;
                }
                // Fields that touch each other have fixed widths.
                let tight = matches!(f.get(k + 1), Some(Part::Field(..)));
                let max = if tight { *n } else if *k2 == 'S' { 12 } else if matches!(k2, 'y' | 'u') { if *n == 2 { 2 } else { 6 } } else { 2 };
                let d: String = c[i..].iter().take(max).take_while(|x| x.is_ascii_digit()).collect();
                if d.is_empty() || (matches!(k2, 'y' | 'u') && *n == 4 && d.len() != 4) {
                    return None;
                }
                i += d.len();
                let x: f64 = d.parse().ok()?;
                match k2 {
                    'y' | 'u' => {
                        v[0] = if *n == 2 { let now = fields(now_local() * 1000.0).0[0]; let y = (now / 100.0).floor() * 100.0 + x; if y > now + 50.0 { y - 100.0 } else { y } } else if neg { -x } else { x };
                        has_date = true;
                    }
                    'M' => v[1] = x,
                    'd' => v[2] = x,
                    'H' | 'h' | 'k' | 'K' => v[3] = x,
                    'm' => v[4] = x,
                    's' => v[5] = x,
                    'S' => ms = x / 10f64.powi(d.len() as i32) * 1000.0,
                    _ => return None,
                }
            }
        }
    }
    if i != c.len() || v[1] < 1.0 || v[1] > 12.0 || v[2] < 1.0 || v[3] > 24.0 || v[4] > 59.0 || v[5] >= 61.0 {
        return None;
    }
    if let Some(p) = pm {
        v[3] = v[3] % 12.0 + if p { 12.0 } else { 0.0 };
    }
    if v[0].is_nan() {
        let now = fields(now_local() * 1000.0).0;
        v[0] = now[0];
        if !has_date {
            v[1] = now[1];
            v[2] = now[2];
        }
    }
    let days = datenum(&[v[0], v[1] + 1.0, 1.0]) - datenum(&[v[0], v[1], 1.0]);
    if v[2] > days {
        return None;
    }
    Some(stamp(&v) + ms)
}
fn stamp(v: &[f64; 6]) -> f64 {
    (datenum(&v[..3]) - 719529.0) * 86_400_000.0 + v[3] * 3_600_000.0 + v[4] * 60_000.0 + v[5] * 1000.0
}
const GUESSES: &[&str] = &[
    "yyyy-MM-dd HH:mm:ss", "yyyy-MM-dd HH:mm:ss.S", "yyyy-MM-dd'T'HH:mm:ss", "yyyy-MM-dd'T'HH:mm:ss.S", "yyyy-MM-dd'T'HH:mm:ss'Z'", "yyyy-MM-dd'T'HH:mm:ss.S'Z'", "yyyy-MM-dd HH:mm", "yyyy-MM-dd'T'HH:mm", "yyyy-MM-dd", "dd-MMM-yyyy HH:mm:ss",
    "dd-MMM-yyyy HH:mm:ss.S", "dd-MMM-yyyy HH:mm", "dd-MMM-yyyy", "dd MMM yyyy", "MMM d, yyyy", "MMMM d, yyyy", "dd MMMM yyyy", "yyyy/MM/dd HH:mm:ss", "yyyy/MM/dd HH:mm", "yyyy/MM/dd", "MM/dd/yyyy HH:mm:ss", "MM/dd/yyyy hh:mm:ss a", "MM/dd/yyyy hh:mm a",
    "MM/dd/yyyy HH:mm", "MM/dd/yyyy", "dd/MM/yyyy HH:mm:ss", "dd/MM/yyyy HH:mm", "dd/MM/yyyy", "dd.MM.yyyy HH:mm:ss", "dd.MM.yyyy HH:mm", "dd.MM.yyyy", "MMM-yyyy", "HH:mm:ss", "HH:mm",
];

fn number(x: f64) -> String {
    crate::format::sprintf("%.5g", &[crate::format::Arg::Num(x)])
}
fn span_text(ms: f64, f: &str) -> String {
    if !ms.is_finite() {
        return if ms.is_nan() { "NaN".into() } else if ms > 0.0 { "Inf".into() } else { "-Inf".into() };
    }
    let unit = |d: f64, one: &str, many: &str| { let x = ms / d; format!("{} {}", number(x), if x == 1.0 { one } else { many }) };
    match f {
        "y" => return unit(365.2425 * 86_400_000.0, "yr", "yrs"),
        "d" => return unit(86_400_000.0, "day", "days"),
        "h" => return unit(3_600_000.0, "hr", "hr"),
        "m" => return unit(60_000.0, "min", "min"),
        "s" => return unit(1000.0, "sec", "sec"),
        _ => {}
    }
    let dec = f.split_once('.').map_or(0, |x| x.1.len()) as i32;
    let base = f.split('.').next().unwrap();
    let step = if base.ends_with("ss") { 1000.0 / 10f64.powi(dec) } else { 60_000.0 };
    let t = (ms.abs() / step).floor() * step + if (ms.abs() / step).fract() > 1.0 - 1e-6 { step } else { 0.0 };
    let (d, h, m, s) = ((t / 86_400_000.0).floor(), (t / 3_600_000.0).floor(), (t / 60_000.0).floor(), t / 1000.0);
    let w = if dec > 0 { 3 + dec as usize } else { 2 };
    let sec = format!("{:0w$.*}", dec as usize, s - m * 60.0);
    let body = match base {
        "dd:hh:mm:ss" => format!("{d:02}:{:02}:{:02}:{sec}", h - d * 24.0, m - h * 60.0),
        "mm:ss" => format!("{m:02}:{sec}"),
        "hh:mm" => format!("{h:02}:{:02}", m - h * 60.0),
        _ => format!("{h:02}:{:02}:{sec}", m - h * 60.0),
    };
    if ms < 0.0 { format!("-{body}") } else { body }
}
fn parse_span(s: &str) -> f64 {
    let (neg, t) = s.trim().strip_prefix('-').map_or((false, s.trim()), |t| (true, t));
    let p: Option<Vec<f64>> = t.split(':').map(|x| x.parse::<f64>().ok().filter(|v| *v >= 0.0)).collect();
    let ms = match p.as_deref() {
        Some([d, h, m, s]) => (((d * 24.0 + h) * 60.0 + m) * 60.0 + s) * 1000.0,
        Some([h, m, s]) => ((h * 60.0 + m) * 60.0 + s) * 1000.0,
        Some([a, b]) => (a * 3600.0 + b * 60.0) * 1000.0,
        _ => f64::NAN,
    };
    if neg { -ms } else { ms }
}
/// Time zones: `UTC`, `local`, offsets such as `+03:00`, and names from the zone
/// files that come with macOS and Linux.
mod zone {
    use super::*;
    use std::collections::HashMap;
    /// Seconds from UTC and the rule of the year after the last listed change.
    pub struct Zone {
        times: Vec<i64>,
        offsets: Vec<i64>,
        first: i64,
        rule: Option<Rule>,
    }
    struct Rule {
        std: i64,
        /// Offset, start and end (month, week, day of the week, second of the day).
        dst: Option<(i64, [i64; 4], [i64; 4])>,
    }
    fn number(s: &mut &str) -> Option<i64> {
        let neg = s.starts_with('-');
        *s = s.trim_start_matches(['+', '-']);
        let n = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let v: i64 = s[..n].parse().ok()?;
        *s = &s[n..];
        Some(if neg { -v } else { v })
    }
    fn clock(s: &mut &str) -> Option<i64> {
        let neg = s.starts_with('-');
        let mut v = number(s)?.abs() * 3600;
        for u in [60, 1] {
            if let Some(r) = s.strip_prefix(':') {
                *s = r;
                v += number(s)? * u;
            }
        }
        Some(if neg { -v } else { v })
    }
    fn word(s: &mut &str) -> Option<()> {
        let n = if s.starts_with('<') { s.find('>')? + 1 } else { s.find(|c: char| !c.is_alphabetic()).unwrap_or(s.len()) };
        *s = &s[n..];
        Some(())
    }
    fn change(s: &mut &str) -> Option<[i64; 4]> {
        *s = s.strip_prefix(",M")?;
        let m = number(s)?;
        *s = s.strip_prefix('.')?;
        let w = number(s)?;
        *s = s.strip_prefix('.')?;
        let d = number(s)?;
        let mut t = 7200;
        if let Some(r) = s.strip_prefix('/') {
            *s = r;
            t = clock(s)?;
        }
        Some([m, w, d, t])
    }
    fn rule(mut s: &str) -> Option<Rule> {
        let s = &mut s;
        word(s)?;
        let std = -clock(s)?;
        if s.is_empty() {
            return Some(Rule { std, dst: None });
        }
        word(s)?;
        let off = if s.starts_with(',') { std + 3600 } else { -clock(s)? };
        Some(Rule { std, dst: Some((off, change(s)?, change(s)?)) })
    }
    impl Rule {
        fn at(&self, t: i64) -> i64 {
            let Some((dst, a, b)) = &self.dst else { return self.std };
            let y = civil((t + self.std) as f64)[0];
            let day = |c: &[i64; 4]| {
                let first = datenum(&[y, c[0] as f64, 1.0]) as i64 - 719529;
                let len = datenum(&[y, c[0] as f64 + 1.0, 1.0]) as i64 - 719529 - first;
                let mut d = (c[2] - (first + 4)).rem_euclid(7) + (c[1] - 1) * 7;
                while d >= len {
                    d -= 7;
                }
                (first + d) * 86400 + c[3]
            };
            let (s, e) = (day(a) - self.std, day(b) - dst);
            let on = if s < e { t >= s && t < e } else { t >= s || t < e };
            if on { *dst } else { self.std }
        }
    }
    impl Zone {
        fn parse(b: &[u8]) -> Option<Zone> {
            let int = |p: usize| b.get(p..p + 4).map(|x| u32::from_be_bytes(x.try_into().unwrap()) as usize);
            let head = |p: usize| -> Option<[usize; 6]> {
                (b.get(p..p + 4)? == b"TZif").then_some(())?;
                Some([int(p + 20)?, int(p + 24)?, int(p + 28)?, int(p + 32)?, int(p + 36)?, int(p + 40)?])
            };
            // The second part has 64-bit times.
            let [ut, sd, leap, times, types, chars] = head(0)?;
            let p = 44 + times * 5 + types * 6 + chars + leap * 8 + sd + ut;
            let [ut, sd, leap, times, types, chars] = head(p)?;
            let (t0, ix) = (p + 44, p + 44 + times * 8);
            let ty = ix + times;
            let off = |k: usize| (k < types).then(|| int(ty + 6 * k)).flatten().map(|v| v as u32 as i32 as i64);
            let mut z = Zone { times: vec![], offsets: vec![], first: off(0)?, rule: None };
            for i in 0..times {
                z.times.push(i64::from_be_bytes(b.get(t0 + 8 * i..t0 + 8 * i + 8)?.try_into().ok()?));
                z.offsets.push(off(*b.get(ix + i)? as usize)?);
            }
            let end = ty + types * 6 + chars + leap * 12 + sd + ut;
            z.rule = std::str::from_utf8(b.get(end + 1..)?).ok().and_then(|s| rule(s.trim_end()));
            Some(z)
        }
        fn at(&self, t: i64) -> i64 {
            match self.times.partition_point(|x| *x <= t) {
                0 => self.first,
                k if k == self.times.len() => self.rule.as_ref().map_or(self.offsets[k - 1], |r| r.at(t)),
                k => self.offsets[k - 1],
            }
        }
    }
    thread_local!(static KNOWN: std::cell::RefCell<HashMap<String, std::rc::Rc<Zone>>> = Default::default());
    /// Seconds to add to UTC times.
    pub fn offsets(name: &str, t: &[f64]) -> R<Vec<f64>> {
        let same = |x: f64| Ok(vec![x; t.len()]);
        match name {
            "" => return same(0.0),
            "UTC" | "GMT" | "Z" | "UTCLeapSeconds" => return same(0.0),
            "local" => return same(offset()),
            _ => {}
        }
        let mut s = name;
        if s.starts_with(['+', '-']) {
            let d: String = s[1..].chars().filter(|c| c.is_ascii_digit()).collect();
            let v = if d.len() == 4 { Some(d[..2].parse::<f64>().unwrap() * 3600.0 + d[2..].parse::<f64>().unwrap() * 60.0) } else { clock(&mut s).filter(|_| s.is_empty()).map(|v| v.abs() as f64) };
            if let Some(v) = v.filter(|v| *v <= 86400.0) {
                return same(if name.starts_with('-') { -v } else { v });
            }
        }
        let z = KNOWN.with(|k| k.borrow().get(name).cloned());
        let z = match z {
            Some(z) => z,
            None => {
                let plain = name.chars().all(|c| c.is_ascii_alphanumeric() || "/_+-".contains(c)) && !name.starts_with('/');
                let file = if plain { std::fs::read(format!("/usr/share/zoneinfo/{name}")).ok() } else { None };
                let Some(z) = file.and_then(|b| Zone::parse(&b)) else {
                    return err_id("MATLAB:datetime:UnknownTimeZone", format!("Unknown time zone '{name}'. Use 'UTC', 'local', an offset such as '+03:00', or on macOS and Linux a name such as 'Europe/Istanbul'."));
                };
                let z = std::rc::Rc::new(z);
                KNOWN.with(|k| k.borrow_mut().insert(name.into(), z.clone()));
                z
            }
        };
        Ok(t.iter().map(|t| if t.is_finite() { z.at(t.floor() as i64) as f64 } else { 0.0 }).collect())
    }
}

/// Tick marks of an axis in days that shows dates or times of day.
pub fn date_ticks(lo: f64, hi: f64, n: f64) -> Vec<f64> {
    let raw = (hi - lo) / n;
    let mut t = vec![];
    if raw > 20.0 {
        // Whole months and years.
        let c = fields((lo - 719529.0) * 86_400_000.0).0;
        let step = [1.0, 2.0, 3.0, 6.0].into_iter().find(|s| s * 30.5 >= raw * 0.9).unwrap_or_else(|| 12.0 * super::super::plot::nice_step(raw / 365.25, 1.0).max(1.0));
        let mut m = ((c[0] * 12.0 + c[1] - 1.0) / step).floor() * step;
        while t.len() < 100 {
            let d = datenum(&[(m / 12.0).floor(), m.rem_euclid(12.0) + 1.0, 1.0]);
            if d > hi + 1e-9 {
                break;
            }
            if d >= lo - 1e-9 {
                t.push(d);
            }
            m += step;
        }
        return t;
    }
    const S: f64 = 1.0 / 86400.0;
    let steps = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0, 900.0, 1800.0, 3600.0, 7200.0, 10800.0, 21600.0, 43200.0, 86400.0, 172800.0, 432000.0, 604800.0, 1209600.0];
    let s = steps.into_iter().map(|s| s * S).find(|s| *s >= raw * 0.9).unwrap_or(20.0);
    let s = if raw < S * 0.5 { super::super::plot::nice_step(raw / S, 1.0) * S } else { s };
    // Sub-day steps count from midnight.
    let base = lo.floor();
    let mut k = ((lo - base) / s - 1e-9).ceil();
    while base + k * s <= hi + s * 1e-9 && t.len() < 1000 {
        t.push(base + k * s);
        k += 1.0;
    }
    t
}
pub fn date_labels(t: &[f64], f: &str) -> Vec<String> {
    if let Some(f) = f.strip_prefix("span:") {
        return t.iter().map(|x| span_text(x * 86_400_000.0, f)).collect();
    }
    let step = t.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
    let f = if !f.is_empty() { f } else if step > 360.0 { "yyyy" } else if step > 27.0 { "MMM yyyy" } else if step >= 0.99 { "MMM dd" } else if step >= 0.99 / 1440.0 { "HH:mm" } else { "HH:mm:ss" };
    let p = parts(f);
    t.iter().map(|x| date_text((x - 719529.0) * 86_400_000.0, &p)).collect()
}
/// One line for a datetime, duration or categorical scalar.
pub fn object_brief(o: &crate::classes::ObjArr) -> Option<String> {
    let get = |n: &str| o.cls.slot(n).map(|s| o.slot(s));
    if o.dims().iter().product::<usize>() != 1 {
        return None;
    }
    if o.cls.is_a("datetime") {
        let mut ms = get("ms")?.scalar().ok()?;
        let (z, f) = (get("TimeZone")?.str_opt()?, get("Format")?.str_opt()?);
        ms += zone::offsets(&z, &[ms / 1000.0]).ok()?[0] * 1000.0;
        let f = if !f.is_empty() { f } else if ms.rem_euclid(86_400_000.0) == 0.0 { "dd-MMM-yyyy".into() } else { "dd-MMM-yyyy HH:mm:ss".into() };
        Some(date_text(ms, &parts(&f)))
    } else if o.cls.is_a("duration") {
        Some(span_text(get("ms")?.scalar().ok()?, &get("Format")?.str_opt()?))
    } else if o.cls.is_a("categorical") {
        let k = get("codes")?.scalar().ok()?;
        Some(if k.is_nan() { "<undefined>".into() } else { get("cats")?.str_list().ok()?.get(k as usize - 1)?.clone() })
    } else {
        None
    }
}
fn pad(s: &str, w: usize, left: bool) -> String {
    let n = w.saturating_sub(s.chars().count());
    if left { format!("{s}{}", " ".repeat(n)) } else { format!("{}{s}", " ".repeat(n)) }
}
/// Text of every element of a table column, one string per row and inner column.
fn column_text(v: &Value) -> Option<(Vec<usize>, Vec<String>, bool)> {
    let two = |d: &[usize]| vec![d[0], d[1..].iter().product()];
    Some(match v {
        Value::Num(t) if t.class == Class::Char => {
            let l = v.str_list().ok()?;
            (vec![l.len(), 1], l, true)
        }
        Value::Num(t) => {
            let f = |i: usize| match &t.im {
                None if t.class == Class::Logical => if t.re[i] != 0.0 { "true".to_string() } else { "false".into() },
                None if !t.class.is_float() => format!("{}", t.re[i]),
                None => number(t.re[i]),
                Some(im) => format!("{}{}{}i", number(t.re[i]), if im[i] < 0.0 { "-" } else { "+" }, number(im[i].abs())),
            };
            (two(&t.dims), (0..t.re.len()).map(f).collect(), false)
        }
        Value::Str(s) => (two(&s.dims), s.data.iter().map(|x| if x == "<missing>" { "<missing>".into() } else { format!("\"{x}\"") }).collect(), true),
        Value::Cell(c) => (two(&c.dims), c.data.iter().map(|x| { let b = crate::format::brief(x, true); format!("{{{b}}}") }).collect(), true),
        Value::Struct(_) => (two(&v.dims()), vec!["1×1 struct".into(); v.numel()], true),
        _ => return None,
    })
}
fn texts(v: &Value) -> R<(Vec<usize>, Vec<String>)> {
    let l = v.str_list()?;
    let d = if v.is_char() { vec![l.len(), 1] } else { v.dims() };
    Ok((d, l))
}

pub fn register(t: &mut Table) {
    def!(t, "date_now_", 0, 1, |it, a, n| one(if a.is_empty() { (now_local() * 1000.0).floor() } else { offset() * 1000.0 }));
    def!(t, "date_fields_", 1, 1, |it, a, n| {
        let v = num(&a[0])?;
        let k = v.re.len();
        let mut o = vec![f64::NAN; 6 * k];
        for (i, x) in v.re.iter().enumerate().filter(|x| x.1.is_finite()) {
            let (c, f) = fields(*x);
            (0..6).for_each(|j| o[i + j * k] = c[j]);
            o[i + 5 * k] += f / 1000.0;
        }
        one(Tensor::new(vec![k, 6], o))
    });
    // Months beyond 1..12 and days beyond the month carry over.
    def!(t, "date_stamp_", 6, 6, |it, a, n| {
        let v = a.iter().map(num).collect::<R<Vec<_>>>()?;
        let d = v.iter().find(|t| t.re.len() != 1).map_or(vec![1, 1], |t| t.dims.clone());
        let k: usize = d.iter().product();
        if v.iter().any(|t| t.re.len() != 1 && t.dims != d) {
            return err("Year, month, day, hour, minute and second must have the same size, or any of them can be a scalar.");
        }
        let r = (0..k).map(|i| {
            let c: [f64; 6] = std::array::from_fn(|j| v[j].re[if v[j].re.len() == 1 { 0 } else { i }]);
            if c[0].is_infinite() { return c[0]; }
            if c.iter().any(|x| !x.is_finite()) || c[0].abs() > 1e9 { return f64::NAN; }
            stamp(&c)
        });
        one(Tensor::new(d, r.collect()))
    });
    def!(t, "date_text_", 2, 2, |it, a, n| {
        let v = num(&a[0])?;
        let mut f = a[1].str()?;
        if f.is_empty() {
            f = if v.re.iter().all(|x| !x.is_finite() || x.rem_euclid(86_400_000.0) == 0.0) && v.re.iter().any(|x| x.is_finite()) { "dd-MMM-yyyy" } else { "dd-MMM-yyyy HH:mm:ss" }.into();
        }
        let p = parts(&f);
        one(Arr::new(v.dims.clone(), v.re.iter().map(|x| Value::from(&*date_text(*x, &p))).collect()))
    });
    def!(t, "date_parse_", 2, 2, |it, a, n| {
        let (d, l) = texts(&a[0])?;
        let f = a[1].str()?;
        let nat = |s: &str| matches!(s.trim(), "" | "NaT" | "<missing>");
        if !f.is_empty() {
            let p = parts(&f);
            let r: Vec<f64> = l.iter().map(|s| if nat(s) { f64::NAN } else { parse_date(s, &p).unwrap_or(f64::NAN) }).collect();
            if r.iter().zip(&l).all(|(x, s)| x.is_nan() && !nat(s)) && !l.is_empty() {
                return err_id("MATLAB:datetime:ParseErr", format!("Unable to convert '{}' to datetime using the format '{f}'.", l[0]));
            }
            return Ok(vec![Tensor::new(d, r).into(), Value::from(&*f)]);
        }
        let Some(first) = l.iter().find(|s| !nat(s)) else { return Ok(vec![Tensor::new(d.clone(), vec![f64::NAN; l.len()]).into(), Value::from("")]) };
        // The first format that fits every element.
        let mut best = None;
        for g in GUESSES {
            let p = parts(g);
            if parse_date(first, &p).is_none() {
                continue;
            }
            let r: Vec<Option<f64>> = l.iter().map(|s| if nat(s) { Some(f64::NAN) } else { parse_date(s, &p) }).collect();
            let bad = r.iter().filter(|x| x.is_none()).count();
            if best.as_ref().map_or(true, |b: &(usize, Vec<Option<f64>>)| bad < b.0) {
                best = Some((bad, r));
            }
            if bad == 0 {
                break;
            }
        }
        match best {
            Some((_, r)) => Ok(vec![Tensor::new(d, r.into_iter().map(|x| x.unwrap_or(f64::NAN)).collect()).into(), Value::from("")]),
            None => err_id("MATLAB:datetime:UnrecognizedDateStringSuggestLocale", format!("Could not recognize the date/time format of '{first}'. You can specify a format using the 'InputFormat' parameter.")),
        }
    });
    def!(t, "span_text_", 2, 2, |it, a, n| {
        let (v, f) = (num(&a[0])?, a[1].str()?);
        one(Arr::new(v.dims.clone(), v.re.iter().map(|x| Value::from(&*span_text(*x, &f))).collect()))
    });
    def!(t, "span_parse_", 1, 1, |it, a, n| {
        let (d, l) = texts(&a[0])?;
        one(Tensor::new(d, l.iter().map(|s| parse_span(s)).collect()))
    });
    // --- tables ---
    def!(t, "column_text_", 1, 1, |it, a, n| match column_text(&a[0]) {
        Some((d, l, left)) => Ok(vec![Arr::new(d, l.iter().map(|s| Value::from(&**s)).collect()).into(), left.into()]),
        None => Ok(vec![Value::empty(), true.into()]),
    });
    // Column headings, cell texts, left alignment of each column, first column of row names.
    def!(t, "table_text_", 4, 4, |it, a, n| {
        let (Value::Cell(c), heads) = (&a[1], a[0].str_list()?) else { return err("Invalid table.") };
        let left = num(&a[2])?.re.clone();
        let rows = a[3].scalar()? != 0.0;
        let mut blocks: Vec<Vec<String>> = vec![];
        for (k, v) in c.data.iter().enumerate() {
            let (d, l) = (v.dims(), v.str_list()?);
            let left = left[k] != 0.0;
            let mut b = vec![String::new(); d[0]];
            for j in 0..d[1] {
                let col = &l[j * d[0]..(j + 1) * d[0]];
                let w = col.iter().map(|s| s.chars().count()).max().unwrap_or(0);
                for (o, s) in b.iter_mut().zip(col) {
                    if j > 0 {
                        o.push_str("    ");
                    }
                    *o += &pad(s, w, left);
                }
            }
            let (w, h) = (b.first().map_or(0, |s| s.chars().count()), heads[k].chars().count());
            let total = w.max(h);
            let centre = |s: &str, w: usize| { let l = (total - w) / 2; format!("{}{s}{}", " ".repeat(l), " ".repeat(total - w - l)) };
            let names = rows && k == 0;
            let mut out = vec![centre(&heads[k], h), if names { " ".repeat(total) } else { "_".repeat(total) }, " ".repeat(total)];
            out.extend(b.iter().map(|s| if names { s.clone() } else { centre(s, w) }));
            blocks.push(out);
        }
        // Columns that do not fit go below, as for matrices.
        let mut s = String::new();
        let widths: Vec<usize> = blocks.iter().map(|b| b[0].chars().count() + 4).collect();
        let first = rows as usize;
        let mut k = first;
        while k < blocks.len() || (k == first && blocks.len() == first && first == 1) {
            let mut e = k;
            let mut w = if rows { widths[0] } else { 0 };
            while e < blocks.len() && (e == k || w + widths[e] <= 160) {
                w += widths[e];
                e += 1;
            }
            if k > first {
                s.push('\n');
            }
            let show: Vec<usize> = (0..first).chain(k..e).collect();
            for i in 0..blocks[0].len() {
                let l: String = show.iter().map(|b| format!("    {}", blocks[*b][i])).collect();
                s += l.trim_end();
                s.push('\n');
            }
            k = e.max(k + 1);
        }
        one(&*s)
    });
    // Cell array of texts laid out as a matrix.
    def!(t, "grid_text_", 1, 1, |it, a, n| {
        let (d, l) = texts(&a[0])?;
        let (r, c) = (d[0], d[1..].iter().product::<usize>());
        let w: Vec<usize> = (0..c).map(|j| l[j * r..(j + 1) * r].iter().map(|s| s.chars().count()).max().unwrap_or(0)).collect();
        let mut s = String::new();
        let mut j = 0;
        while j < c && r > 0 {
            let mut e = j;
            let mut t = 0;
            while e < c && (e == j || t + w[e] + 3 <= 100) {
                t += w[e] + 3;
                e += 1;
            }
            if e - j < c {
                s += &if e - j == 1 { format!("  Column {}\n\n", j + 1) } else { format!("  Columns {} through {e}\n\n", j + 1) };
            }
            for i in 0..r {
                let row: String = (j..e).map(|j| format!("   {}", pad(&l[i + j * r], w[j], true))).collect();
                s += row.trim_end();
                s.push('\n');
            }
            if e < c {
                s.push('\n');
            }
            j = e;
        }
        one(&*s)
    });
    def!(t, "dims_text_", 1, 1, |it, a, n| one(&*crate::value::dims_str(&a[0].dims(), "×")));
    def!(t, "zone_offset_", 2, 2, |it, a, n| {
        let v = num(&a[0])?;
        let s: Vec<f64> = v.re.iter().map(|x| x / 1000.0).collect();
        one(Tensor::new(v.dims.clone(), zone::offsets(&a[1].str()?, &s)?.iter().map(|x| x * 1000.0).collect()))
    });
    // Show an axis (1 or 2) as dates.
    def!(t, "axis_dates_", 2, 2, |it, a, n| {
        let k = a[0].index_size()?;
        it.gfx.ax().dates[(k - 1).min(2)] = Some(a[1].str()?);
        Ok(vec![])
    });
    // Names of the variables given as arguments to the function being run.
    def!(t, "inputname", 1, 1, |it, a, n| {
        let k = a[0].index_size()?;
        let s = it.frame().arg_names.get(k.wrapping_sub(1)).cloned().flatten();
        one(s.as_deref().unwrap_or(""))
    });
    def!(t, "arg_names_", 0, 0, |it, a, n| {
        let v: Vec<String> = it.frame().arg_names.iter().map(|x| x.as_deref().unwrap_or("").to_string()).collect();
        one(Value::cellstr(&v, false))
    });
    // Cells of a delimited text file, quotes removed.
    def!(t, "read_text_table_", 2, 2, |it, a, n| {
        let f = a[0].str()?;
        let b = io::full_path(&f).and_then(std::fs::read).map_err(|_| MError::new("MATLAB:readtable:OpenFailed", format!("Unable to find or open '{f}'. Check the path and filename or file permissions.")))?;
        let s = String::from_utf8_lossy(&b);
        let s = s.trim_start_matches('\u{feff}');
        let mut d = crate::format::unescape(&a[1].str()?);
        if d.is_empty() {
            let first = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
            let count = |c: char| first.matches(c).count();
            d = [',', ';', '\t', '|'].into_iter().max_by_key(|c| (count(*c), *c == ',')).filter(|c| count(*c) > 0).map_or(if first.trim().contains(' ') { " ".into() } else { ",".to_string() }, |c| c.to_string());
        }
        let sep = d.chars().next().unwrap_or(',');
        let mut rows: Vec<Vec<String>> = vec![];
        let (mut row, mut cur, mut quoted, mut any) = (vec![], String::new(), false, false);
        let mut it2 = s.chars().peekable();
        while let Some(c) = it2.next() {
            if quoted {
                if c == '"' {
                    if it2.peek() == Some(&'"') {
                        cur.push('"');
                        it2.next();
                    } else {
                        quoted = false;
                    }
                } else {
                    cur.push(c);
                }
                continue;
            }
            match c {
                '"' if cur.trim().is_empty() => {
                    quoted = true;
                    any = true;
                    cur.clear();
                }
                '\r' => {}
                '\n' => {
                    if any || !cur.trim().is_empty() || !row.is_empty() {
                        row.push(std::mem::take(&mut cur));
                        rows.push(std::mem::take(&mut row));
                    }
                    cur.clear();
                    any = false;
                }
                c if c == sep => {
                    // Blanks in a row separate once.
                    if sep == ' ' && cur.is_empty() && !any {
                        continue;
                    }
                    row.push(std::mem::take(&mut cur));
                    any = sep != ' ';
                }
                c => cur.push(c),
            }
        }
        if any || !cur.trim().is_empty() || !row.is_empty() {
            row.push(cur);
            rows.push(row);
        }
        let (m, w) = (rows.len(), rows.iter().map(|r| r.len()).max().unwrap_or(0));
        let mut out = vec![Value::from(""); m * w];
        for (i, r) in rows.iter().enumerate() {
            for (j, x) in r.iter().enumerate() {
                out[i + j * m] = Value::from(x.trim());
            }
        }
        one(Arr::new(vec![m, w], out))
    });
}
