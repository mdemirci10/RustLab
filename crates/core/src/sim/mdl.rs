//! Model files in the classic text format: nested `Section { Name value }`.
use super::*;

#[derive(Debug, Default)]
struct Section {
    name: String,
    values: Vec<(String, String)>,
    subs: Vec<Section>,
}
impl Section {
    fn get(&self, n: &str) -> Option<&str> {
        self.values.iter().find(|v| v.0 == n).map(|v| v.1.as_str())
    }
}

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
    fn body(&mut self, name: String, depth: usize) -> R<Section> {
        if depth > 200 {
            return self.fail("sections are nested too deeply");
        }
        let mut s = Section { name, ..Default::default() };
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
                    s.subs.push(self.body(k, depth + 1)?);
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
                    s.values.push((k, String::from_utf8_lossy(&v).into_owned()));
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
                    s.values.push((k, String::from_utf8_lossy(&self.s[a..self.i]).trim().to_string()));
                }
            }
        }
    }
}

fn numbers(s: &str) -> Vec<f64> {
    s.split(|c: char| c == '[' || c == ']' || c == ',' || c == ';' || c.is_whitespace()).filter_map(|x| x.parse().ok()).collect()
}
/// Entries that describe looks or belong to the file, not to the block.
const LAYOUT: [&str; 22] = ["BlockType", "Name", "Position", "SID", "ZOrder", "Ports", "SourceBlock", "SourceType", "BlockMirror", "BlockRotation", "Orientation", "NamePlacement", "ShowName", "FontName", "FontSize", "ForegroundColor", "BackgroundColor", "DropShadow", "LibraryVersion", "RTWSystemCode", "MinAlgLoopOccurrences", "Opaque"];

fn read_system(s: &Section, skipped: &mut Vec<String>) -> R<System> {
    let mut o = System::default();
    for b in s.subs.iter().filter(|b| b.name == "Block") {
        let kind = b.get("BlockType").unwrap_or("");
        let name = b.get("Name").unwrap_or(kind).to_string();
        let found = match kind {
            "Reference" => b.get("SourceBlock").and_then(find_spec),
            "SubSystem" => spec(kind),
            k => spec(k).or_else(|| find_spec(k)),
        };
        let sub = b.subs.iter().find(|x| x.name == "System");
        let mut n = match found {
            Some(f) => Block::new(f),
            None => {
                skipped.push(format!("{} ({})", plain_name(&name), b.get("SourceBlock").unwrap_or(kind)));
                Block { name: String::new(), kind: kind.into(), params: vec![], pos: [0.0, 0.0, 40.0, 30.0], flip: false, sub: None }
            }
        };
        n.name = name;
        if let Some(x) = sub {
            n.sub = Some(read_system(x, skipped)?);
        }
        if let [l, t, r, d] = numbers(b.get("Position").unwrap_or(""))[..] {
            n.pos = [l, t, r, d];
        }
        n.flip = b.get("BlockMirror") == Some("on") || b.get("Orientation") == Some("left");
        for (k, v) in b.values.iter().filter(|v| !LAYOUT.contains(&v.0.as_str())) {
            n.set(k, v);
        }
        let id = o.blocks.keys().last().map_or(1, |k| k + 1);
        o.blocks.insert(id, n);
    }
    for l in s.subs.iter().filter(|l| l.name == "Line") {
        let end = |s: &Section, k: &str| Some((o.find(s.get(&format!("{k}Block"))?)?, s.get(&format!("{k}Port"))?.to_string()));
        let Some((from, port)) = end(l, "Src") else { continue };
        let from = (from, if port == "state" { 1 } else { port.parse::<usize>().unwrap_or(1).max(1) - 1 });
        let mut todo = vec![l];
        let mut lines = vec![];
        while let Some(x) = todo.pop() {
            if let Some((to, port)) = end(x, "Dst") {
                let b = &o.blocks[&to];
                let to_port = match port.to_lowercase().as_str() {
                    k @ ("enable" | "trigger") => b.ports().0 + b.controls().iter().position(|c| c.eq_ignore_ascii_case(k)).unwrap_or(0),
                    p => p.parse::<usize>().unwrap_or(1).max(1) - 1,
                };
                lines.push(Line { from, to: (to, to_port) });
            }
            todo.extend(x.subs.iter().filter(|b| b.name == "Branch"));
        }
        o.lines.extend(lines);
    }
    Ok(o)
}

/// Read a model. Also returns blocks that this version cannot simulate.
pub fn read(text: &str) -> R<(Model, Vec<String>)> {
    let top = Reader { s: text.as_bytes(), i: 0, line: 1 }.body(String::new(), 0)?;
    let Some(m) = top.subs.iter().find(|s| s.name == "Model" || s.name == "Library") else { return err("The file does not contain a model.") };
    let Some(sys) = m.subs.iter().find(|s| s.name == "System") else { return err("The model has no diagram.") };
    let mut o = Model::new(m.get("Name").or(sys.get("Name")).unwrap_or("untitled"));
    let mut skipped = vec![];
    o.root = read_system(sys, &mut skipped)?;
    // Newer files keep the settings in nested configuration sections.
    fn config(s: &Section, o: &mut Model) {
        for (k, v) in &s.values {
            if CONFIG.iter().any(|p| p.name == k) {
                o.set(k, v);
            }
        }
        for x in s.subs.iter().filter(|x| x.name != "System" && !x.name.ends_with("Defaults")) {
            config(x, o);
        }
    }
    config(m, &mut o);
    o.dirty = false;
    Ok((o, skipped))
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\t', "\\t"))
}
fn write_system(s: &System, name: &str, d: usize, o: &mut String) {
    let base = d;
    let mut put = |d: usize, k: &str, v: &str| o.push_str(&format!("{}{k:<24}{v}\n", "  ".repeat(base + d)));
    put(0, "System {", "");
    put(1, "Name", &quote(name));
    for b in s.blocks.values() {
        put(1, "Block {", "");
        put(2, "BlockType", &b.kind);
        put(2, "Name", &quote(&b.name));
        put(2, "Position", &format!("[{}]", b.pos.map(|x| x.round().to_string()).join(", ")));
        if b.flip {
            put(2, "BlockMirror", "on");
        }
        for (k, v) in &b.params {
            put(2, k, &quote(v));
        }
        if let Some(x) = &b.sub {
            let mut t = String::new();
            write_system(x, &b.name, base + 2, &mut t);
            for l in t.lines() {
                put(0, &l[2 * base..], "");
            }
        }
        put(1, "}", "");
    }
    for l in &s.lines {
        let (Some(a), Some(b)) = (s.blocks.get(&l.from.0), s.blocks.get(&l.to.0)) else { continue };
        put(1, "Line {", "");
        put(2, "SrcBlock", &quote(&a.name));
        put(2, "SrcPort", &if a.kind == "Integrator" && l.from.1 == 1 { "state".into() } else { (l.from.1 + 1).to_string() });
        put(2, "DstBlock", &quote(&b.name));
        put(2, "DstPort", &l.to.1.checked_sub(b.ports().0).and_then(|i| b.controls().get(i).map(|c| c.to_lowercase())).unwrap_or((l.to.1 + 1).to_string()));
        put(1, "}", "");
    }
    put(0, "}", "");
}
pub fn write(m: &Model) -> String {
    let mut o = String::from("Model {\n");
    o.push_str(&format!("  {:<24}{}\n", "Name", quote(&m.name)));
    for (k, v) in &m.config {
        o.push_str(&format!("  {k:<24}{}\n", quote(v)));
    }
    write_system(&m.root, &m.name, 1, &mut o);
    o.push_str("}\n");
    o.lines().map(|l| l.trim_end().to_string() + "\n").collect()
}
