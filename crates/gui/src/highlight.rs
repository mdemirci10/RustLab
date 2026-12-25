//! Colouring of MATLAB source for the editor.
use eframe::egui::{text::LayoutJob, Color32, FontId, TextFormat};
use rustlab_core::lexer::is_keyword;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tint {
    Plain,
    Keyword,
    Text,
    Comment,
    Number,
}
fn color(t: Tint, dark: bool) -> Color32 {
    let (l, d) = match t {
        Tint::Plain => ((0x1f, 0x23, 0x28), (0xd8, 0xdc, 0xe2)),
        Tint::Keyword => ((0x0b, 0x4f, 0xc4), (0x7a, 0xb4, 0xff)),
        Tint::Text => ((0x9a, 0x2c, 0x8f), (0xe0, 0x9c, 0xe0)),
        Tint::Comment => ((0x2d, 0x7a, 0x3e), (0x7f, 0xc0, 0x8a)),
        Tint::Number => ((0x9a, 0x4a, 0x00), (0xe8, 0xb3, 0x7a)),
    };
    let c = if dark { d } else { l };
    Color32::from_rgb(c.0, c.1, c.2)
}

/// Split source into coloured byte ranges covering all of it.
pub fn spans(src: &str) -> Vec<(usize, usize, Tint)> {
    let mut o: Vec<(usize, usize, Tint)> = vec![];
    let mut at = 0;
    let mut block = 0;
    for line in src.split_inclusive('\n') {
        let t = line.trim();
        if t == "%{" || block > 0 {
            block += (t == "%{") as i32 - (t == "%}") as i32;
            o.push((at, at + line.len(), Tint::Comment));
            at += line.len();
            continue;
        }
        let b = line.as_bytes();
        let mut i = 0;
        // Can a quote here be a transpose?
        let mut value = false;
        let mut depth = 0;
        while i < b.len() {
            let s = i;
            let c = b[i];
            let tint = if c == b'%' || line[i..].starts_with("...") {
                i = b.len();
                Tint::Comment
            } else if c == b'"' || (c == b'\'' && !value) {
                i += 1;
                while i < b.len() && b[i] != b'\n' {
                    if b[i] == c {
                        if b.get(i + 1) == Some(&c) {
                            i += 1;
                        } else {
                            i += 1;
                            break;
                        }
                    }
                    i += 1;
                }
                value = true;
                Tint::Text
            } else if c.is_ascii_digit() || (c == b'.' && !value && b.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || (b[i] == b'.' && !b.get(i + 1).is_some_and(|d| b"*/^'\\".contains(d))) || (b"+-".contains(&b[i]) && matches!(b[i - 1], b'e' | b'E') && !line[s..].starts_with("0x"))) {
                    i += 1;
                }
                value = true;
                Tint::Number
            } else if c.is_ascii_alphabetic() || c == b'_' {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                let w = &line[s..i];
                let field = s > 0 && b[s - 1] == b'.';
                let kw = is_keyword(w) && !field && !(w == "end" && depth > 0);
                value = !kw;
                if kw { Tint::Keyword } else { Tint::Plain }
            } else {
                i += line[i..].chars().next().map_or(1, char::len_utf8);
                match c {
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth -= 1,
                    _ => {}
                }
                // Inside brackets a space separates elements, so a quote opens text.
                value = matches!(c, b')' | b']' | b'}' | b'\'') || (value && c == b'.') || (value && c == b' ' && depth == 0);
                Tint::Plain
            };
            match o.last_mut() {
                Some(l) if l.2 == tint && l.1 == at + s => l.1 = at + i,
                _ => o.push((at + s, at + i, tint)),
            }
        }
        at += line.len();
    }
    o
}

pub fn layout(src: &str, font: FontId, dark: bool) -> LayoutJob {
    let mut j = LayoutJob::default();
    for (a, b, t) in spans(src) {
        j.append(&src[a..b], 0.0, TextFormat::simple(font.clone(), color(t, dark)));
    }
    if src.is_empty() {
        j.append("", 0.0, TextFormat::simple(font, color(Tint::Plain, dark)));
    }
    j.wrap.max_width = f32::INFINITY;
    j
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tints(s: &str) -> Vec<(&str, Tint)> {
        spans(s).into_iter().map(|(a, b, t)| (&s[a..b], t)).filter(|x| x.1 != Tint::Plain).collect()
    }
    #[test]
    fn transpose_is_not_a_string() {
        assert_eq!(tints("a' * b'"), vec![]);
        assert_eq!(tints("x = [a' 'text']"), vec![("'text'", Tint::Text)]);
        assert_eq!(tints("disp('it''s')"), vec![("'it''s'", Tint::Text)]);
    }
    #[test]
    fn keywords_and_comments() {
        assert_eq!(tints("for k=1:x(end) % go"), vec![("for", Tint::Keyword), ("1", Tint::Number), ("% go", Tint::Comment)]);
        assert_eq!(tints("%{\nfor\n%}\nend"), vec![("%{\n", Tint::Comment), ("for\n", Tint::Comment), ("%}\n", Tint::Comment), ("end", Tint::Keyword)]);
        assert_eq!(tints("2.*x"), vec![("2", Tint::Number)]);
    }
    #[test]
    fn covers_all_bytes() {
        let s = "ş = 'çığ'; % ö\n\ty(1,:) = 3e-4;\n";
        let v = spans(s);
        assert_eq!(v[0].0, 0);
        assert!(v.windows(2).all(|w| w[0].1 == w[1].0));
        assert_eq!(v.last().unwrap().1, s.len());
    }
}
