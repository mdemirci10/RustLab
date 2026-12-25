//! Nested sections with named values: what model files hold, as text (.mdl) or XML (.slx).
use crate::value::{err, R};

const DEPTH: usize = 200;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Elem {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub kids: Vec<Elem>,
    pub text: String,
}
impl Elem {
    pub fn new(name: &str) -> Elem {
        Elem { name: name.into(), ..Default::default() }
    }
    pub fn with(mut self, k: &str, v: &str) -> Elem {
        self.attrs.push((k.into(), v.into()));
        self
    }
    /// A setting: `<P Name="k">v</P>`.
    pub fn value(k: &str, v: &str) -> Elem {
        let mut e = Elem::new("P").with("Name", k);
        e.text = v.into();
        e
    }
    pub fn put(&mut self, k: &str, v: &str) {
        self.kids.push(Elem::value(k, v));
    }
    pub fn attr(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|a| a.0 == k).map(|a| a.1.as_str())
    }
    /// A setting, written either way.
    pub fn get(&self, k: &str) -> Option<&str> {
        self.attr(k).or_else(|| self.kids.iter().find(|e| e.name == "P" && e.attr("Name") == Some(k)).map(|e| e.text.as_str()))
    }
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Elem> + 'a {
        self.kids.iter().filter(move |e| e.name == name)
    }
    pub fn first(&self, name: &str) -> Option<&Elem> {
        self.kids.iter().find(|e| e.name == name)
    }
    /// The settings in `P` children.
    pub fn values(&self) -> impl Iterator<Item = (&str, &str)> {
        self.kids.iter().filter(|e| e.name == "P").filter_map(|e| Some((e.attr("Name")?, e.text.as_str())))
    }
    /// Every element below this one, itself included.
    pub fn walk<'a>(&'a self, f: &mut dyn FnMut(&'a Elem)) {
        f(self);
        self.kids.iter().for_each(|k| k.walk(f));
    }
}

// ---- XML ----

struct Xml<'a> {
    s: &'a str,
    i: usize,
}
impl<'a> Xml<'a> {
    fn fail<T>(&self, m: &str) -> R<T> {
        let line = self.s.as_bytes()[..self.i.min(self.s.len())].iter().filter(|c| **c == b'\n').count() + 1;
        err(format!("Invalid XML in the model file, line {line}: {m}"))
    }
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }
    fn space(&mut self) {
        self.i += self.rest().len() - self.rest().trim_start().len();
    }
    /// Skip to just after `end`.
    fn past(&mut self, end: &str) -> R<&'a str> {
        match self.rest().find(end) {
            Some(n) => {
                let t = &self.s[self.i..self.i + n];
                self.i += n + end.len();
                Ok(t)
            }
            None => self.fail(&format!("'{end}' is missing")),
        }
    }
    fn name(&mut self) -> R<&'a str> {
        let n = self.rest().find(|c: char| !(c.is_alphanumeric() || "_:.-".contains(c))).unwrap_or(self.rest().len());
        if n == 0 {
            return self.fail("a name was expected");
        }
        self.i += n;
        Ok(&self.s[self.i - n..self.i])
    }
}
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.into();
    }
    let mut o = String::with_capacity(s.len());
    let mut r = s;
    while let Some(i) = r.find('&') {
        o.push_str(&r[..i]);
        r = &r[i..];
        let end = r.find(';').filter(|e| *e < 12);
        let c = end.and_then(|e| match &r[1..e] {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => {
                let n = n.strip_prefix('#')?;
                let v = n.strip_prefix('x').map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                char::from_u32(v)
            }
        });
        match c {
            Some(c) => {
                o.push(c);
                r = &r[end.unwrap() + 1..];
            }
            None => {
                o.push('&');
                r = &r[1..];
            }
        }
    }
    o + r
}
/// Read an XML document. Damaged input gives an error, never a crash.
pub fn xml(bytes: &[u8]) -> R<Elem> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut x = Xml { s: &text, i: 0 };
    // Open elements, outermost first; the first one stands for the document.
    let mut open = vec![Elem::default()];
    loop {
        let Some(n) = x.rest().find('<') else { break };
        if n > 0 {
            let t = unescape(&x.rest()[..n]);
            open.last_mut().unwrap().text.push_str(&t);
        }
        x.i += n + 1;
        let r = x.rest();
        if r.starts_with("!--") {
            x.past("-->")?;
        } else if r.starts_with("![CDATA[") {
            x.i += 8;
            let t = x.past("]]>")?;
            open.last_mut().unwrap().text.push_str(t);
        } else if r.starts_with('?') {
            x.past("?>")?;
        } else if r.starts_with('!') {
            x.past(">")?;
        } else if r.starts_with('/') {
            x.i += 1;
            let n = x.name()?;
            x.space();
            x.past(">")?;
            if open.len() < 2 || open.last().unwrap().name != n {
                return x.fail(&format!("'</{n}>' does not close anything"));
            }
            let e = close(open.pop().unwrap());
            open.last_mut().unwrap().kids.push(e);
        } else {
            let mut e = Elem::new(x.name()?);
            loop {
                x.space();
                let r = x.rest();
                if r.starts_with("/>") {
                    x.i += 2;
                    open.last_mut().unwrap().kids.push(e);
                    break;
                }
                if r.starts_with('>') {
                    x.i += 1;
                    open.push(e);
                    if open.len() > DEPTH {
                        return x.fail("elements are nested too deeply");
                    }
                    break;
                }
                let k = x.name()?;
                x.space();
                if !x.rest().starts_with('=') {
                    return x.fail("'=' was expected");
                }
                x.i += 1;
                x.space();
                let q = if x.rest().starts_with('"') { "\"" } else if x.rest().starts_with('\'') { "'" } else { return x.fail("a quote was expected") };
                x.i += 1;
                let v = x.past(q)?;
                e.attrs.push((k.into(), unescape(v)));
            }
        }
    }
    if open.len() != 1 {
        return x.fail(&format!("'{}' is not closed", open.last().unwrap().name));
    }
    match open.pop().unwrap().kids.into_iter().next() {
        Some(e) => Ok(e),
        None => x.fail("the document is empty"),
    }
}
fn close(mut e: Elem) -> Elem {
    // Line breaks between elements carry no meaning.
    if !e.kids.is_empty() && e.text.trim().is_empty() {
        e.text.clear();
    }
    e
}
fn escape(s: &str, attr: bool, o: &mut String) {
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' if attr => o.push_str("&quot;"),
            '\n' if attr => o.push_str("&#xA;"),
            '\t' if attr => o.push_str("&#x9;"),
            // XML has no way to write other control characters.
            c if (c as u32) < 32 && c != '\n' && c != '\t' => {}
            c => o.push(c),
        }
    }
}
pub fn to_xml(e: &Elem) -> String {
    fn put(e: &Elem, d: usize, o: &mut String) {
        o.push_str(&"  ".repeat(d));
        o.push('<');
        o.push_str(&e.name);
        for (k, v) in &e.attrs {
            o.push_str(&format!(" {k}=\""));
            escape(v, true, o);
            o.push('"');
        }
        if e.kids.is_empty() && e.text.is_empty() {
            o.push_str(if e.name == "P" { "></P>\n" } else { "/>\n" });
            return;
        }
        o.push('>');
        escape(&e.text, false, o);
        if !e.kids.is_empty() {
            o.push('\n');
            e.kids.iter().for_each(|k| put(k, d + 1, o));
            o.push_str(&"  ".repeat(d));
        }
        o.push_str(&format!("</{}>\n", e.name));
    }
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    put(e, 0, &mut o);
    o
}

// ---- the classic text format: nested `Section { Name value }` ----

struct Reader<'a> {
    s: &'a [u8],
    i: usize,
    line: usize,
}
impl Reader<'_> {
    fn fail<T>(&self, m: &str) -> R<T> {
        err(format!("Invalid model file, line {}: {m}", self.line))
    }
    fn peek(&self) -> u8 {
        self.s.get(self.i).copied().unwrap_or(0)
    }
    fn space(&mut self, lines: bool) {
        loop {
            match self.peek() {
                b'\n' if lines => self.line += 1,
                b' ' | b'\t' | b'\r' => {}
                b'#' if lines => {
                    while !matches!(self.peek(), 0 | b'\n') {
                        self.i += 1;
                    }
                    continue;
                }
                _ => return,
            }
            self.i += 1;
        }
    }
    fn quoted(&mut self, o: &mut Vec<u8>) -> R<()> {
        self.i += 1;
        loop {
            match self.peek() {
                b'"' => break,
                0 => return self.fail("text without a closing quote"),
                b'\\' => {
                    self.i += 1;
                    o.push(match self.peek() {
                        b'n' => b'\n',
                        b't' => b'\t',
                        0 => return self.fail("text without a closing quote"),
                        c => c,
                    });
                }
                c => {
                    self.line += (c == b'\n') as usize;
                    o.push(c);
                }
            }
            self.i += 1;
        }
        self.i += 1;
        Ok(())
    }
    fn body(&mut self, name: String, depth: usize) -> R<Elem> {
        if depth > DEPTH {
            return self.fail("sections are nested too deeply");
        }
        let mut s = Elem::new(&name);
        loop {
            self.space(true);
            match self.peek() {
                b'}' if depth > 0 => {
                    self.i += 1;
                    return Ok(s);
                }
                0 if depth == 0 && self.i >= self.s.len() => return Ok(s),
                c if c.is_ascii_alphabetic() || c == b'_' || c == b'$' => {}
                _ => return self.fail("a name was expected"),
            }
            let a = self.i;
            while self.peek().is_ascii_alphanumeric() || b"_$.-".contains(&self.peek()) && self.peek() != 0 {
                self.i += 1;
            }
            let k = String::from_utf8_lossy(&self.s[a..self.i]).into_owned();
            self.space(false);
            match self.peek() {
                b'{' => {
                    self.i += 1;
                    s.kids.push(self.body(k, depth + 1)?);
                }
                b'"' => {
                    let mut v = vec![];
                    self.quoted(&mut v)?;
                    // Long text continues in further quotes on the next lines.
                    loop {
                        let (i, line) = (self.i, self.line);
                        self.space(true);
                        if self.peek() != b'"' {
                            (self.i, self.line) = (i, line);
                            break;
                        }
                        self.quoted(&mut v)?;
                    }
                    s.put(&k, &String::from_utf8_lossy(&v));
                }
                _ => {
                    let a = self.i;
                    let mut open = 0;
                    loop {
                        match self.peek() {
                            0 => break,
                            b'[' => open += 1,
                            b']' => open -= 1,
                            b'\n' if open <= 0 => break,
                            b'\n' => self.line += 1,
                            _ => {}
                        }
                        self.i += 1;
                    }
                    s.put(&k, String::from_utf8_lossy(&self.s[a..self.i]).trim());
                }
            }
        }
    }
}
/// Read the text format; the result holds the file's sections.
pub fn text(s: &str) -> R<Elem> {
    Reader { s: s.as_bytes(), i: 0, line: 1 }.body(String::new(), 0)
}
/// Settings written without quotes.
const BARE: [&str; 12] = ["BlockType", "Position", "Ports", "BlockMirror", "BlockRotation", "SrcPort", "DstPort", "Points", "SID", "ZOrder", "Version", "InitialValue"];
pub fn to_text(e: &Elem) -> String {
    fn put(e: &Elem, d: usize, o: &mut String) {
        let pad = "  ".repeat(d);
        let mut value = |k: &str, v: &str| {
            let bare = BARE.contains(&k) && !v.is_empty() && !v.contains(['"', '\n', '{', '}', '#', '\\']);
            let v = if bare { v.to_string() } else { format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t")) };
            o.push_str(&format!("{pad}  {k:<24}{}{v}\n", if k.len() > 23 { " " } else { "" }));
        };
        e.attrs.iter().for_each(|(k, v)| value(k, v));
        for k in &e.kids {
            if k.name == "P" {
                if let Some(n) = k.attr("Name") {
                    value(n, &k.text);
                }
            }
        }
        for k in e.kids.iter().filter(|k| k.name != "P") {
            o.push_str(&format!("{pad}  {} {{\n", k.name));
            if !k.text.is_empty() {
                let mut t = Elem::default();
                t.put("Text_", &k.text);
                put(&t, d + 1, o);
            }
            put(k, d + 1, o);
            o.push_str(&format!("{pad}  }}\n"));
        }
    }
    let mut o = format!("{} {{\n", e.name);
    put(e, 0, &mut o);
    o + "}\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xml_round_trip() {
        let e = xml(b"\xef\xbb\xbf<?xml version='1.0'?><!DOCTYPE a><a x=\"1 &lt; 2&#10;&#x41;\"><!-- no --><P Name=\"k\"> a&amp;b\n </P><b/><c><![CDATA[<x>]]></c></a>").unwrap();
        assert_eq!(e.attr("x"), Some("1 < 2\nA"));
        assert_eq!(e.get("k"), Some(" a&b\n "));
        assert_eq!(e.first("c").unwrap().text, "<x>");
        assert_eq!(xml(to_xml(&e).as_bytes()).unwrap(), e);
        for bad in ["", "<a", "<a>", "<a></b>", "<a x>", "<a x=1/>", "</a>", "<a><b></a></b>", "&", "<!--"] {
            assert!(xml(bad.as_bytes()).is_err(), "{bad}");
        }
        assert!(xml("<a>".repeat(100_000).as_bytes()).is_err());
    }
    #[test]
    fn text_round_trip() {
        let e = text("Model {\n  Name \"a\\\"b\\nc\"\n  System {\n    Position [1, 2,\n 3, 4]\n  }\n}\n").unwrap();
        let m = e.first("Model").unwrap();
        assert_eq!(m.get("Name"), Some("a\"b\nc"));
        assert_eq!(text(&to_text(m)).unwrap().first("Model"), Some(m));
    }
}
