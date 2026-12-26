//! Excel workbooks (.xlsx, .xlsm). Files that exist are changed in place: only the cells written
//! are replaced, and everything this program does not know is kept.
use super::*;
use crate::sim::tree::{self, Elem};
use crate::sim::zip;
use std::rc::Rc;

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const ROWS: usize = 1_048_576;
const COLS: usize = 16_384;

/// Name without a namespace prefix.
fn is(e: &Elem, n: &str) -> bool {
    e.name.rsplit(':').next() == Some(n)
}
fn kid<'a>(e: &'a Elem, n: &str) -> Option<&'a Elem> {
    e.kids.iter().find(|k| is(k, n))
}
fn attr<'a>(e: &'a Elem, n: &str) -> Option<&'a str> {
    e.attrs.iter().find(|a| a.0.rsplit(':').next() == Some(n)).map(|a| a.1.as_str())
}
/// The text of a string item, which may be in runs of different fonts; hints for reading aloud are left out.
fn words(e: &Elem) -> String {
    e.kids.iter().map(|k| if is(k, "t") { k.text.clone() } else if is(k, "r") { words(k) } else { String::new() }).collect()
}
/// Whether a file name is that of a workbook.
pub fn named(p: &str) -> bool {
    p.rsplit_once('.').is_some_and(|x| ["xlsx", "xlsm", "xltx", "xltm", "xls", "xlsb"].contains(&x.1.to_lowercase().as_str()))
}
/// "BC12" as row and column from 0; either may be missing.
fn place(s: &str) -> Option<(Option<usize>, Option<usize>)> {
    let s = s.replace('$', "").to_ascii_uppercase();
    let k = s.find(|c: char| !c.is_ascii_uppercase()).unwrap_or(s.len());
    let (a, b) = s.split_at(k);
    if a.len() > 3 || b.len() > 7 || s.is_empty() {
        return None;
    }
    let c = a.bytes().fold(0usize, |v, b| v * 26 + (b - b'A') as usize + 1);
    let r = if b.is_empty() { None } else { Some(b.parse::<usize>().ok().filter(|r| (1..=ROWS).contains(r))? - 1) };
    if c > COLS { None } else { Some((r, c.checked_sub(1))) }
}
pub fn letters(mut c: usize) -> String {
    let mut s = vec![];
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}
struct Sheet {
    name: String,
    path: String,
}
struct Book {
    file: String,
    parts: Vec<(String, Vec<u8>)>,
    sheets: Vec<Sheet>,
    /// Where the workbook is inside the package.
    main: String,
    old_days: bool,
}
type Cells = Vec<(usize, usize, Value, bool)>;
impl Book {
    fn open(file: &str) -> R<Book> {
        let d = io::full_path(file).and_then(std::fs::read).map_err(|_| MError::new("MATLAB:spreadsheet:book:fileOpen", format!("Unable to find or open '{file}'. Check the path and file name or file permissions.")))?;
        if d.starts_with(&[0xd0, 0xcf, 0x11, 0xe0]) {
            return err_id("MATLAB:spreadsheet:book:format", format!("'{file}' is a workbook of the old binary kind (.xls) or is protected by a password. Save it as .xlsx first."));
        }
        let bad = |w: &str| MError::new("MATLAB:spreadsheet:book:format", format!("'{file}' is not an Excel workbook: {w}"));
        let parts = zip::read(&d).map_err(|e| bad(&e.msg))?;
        let mut b = Book { file: file.into(), parts, sheets: vec![], main: String::new(), old_days: false };
        let top = b.xml("_rels/.rels").map_err(|_| bad("it has no table of contents."))?;
        b.main = top.kids.iter().find(|r| attr(r, "Type").is_some_and(|t| t.ends_with("/officeDocument"))).and_then(|r| attr(r, "Target")).ok_or_else(|| bad("it has no workbook."))?.trim_start_matches('/').to_string();
        if b.main.ends_with(".bin") {
            return Err(bad("binary workbooks (.xlsb) are not supported. Save it as .xlsx first."));
        }
        let w = b.xml(&b.main).map_err(|e| bad(&e.msg))?;
        let rels = b.xml(&b.rels()).map_err(|e| bad(&e.msg))?;
        b.old_days = kid(&w, "workbookPr").and_then(|p| attr(p, "date1904")).is_some_and(|v| v == "1" || v == "true");
        for s in kid(&w, "sheets").map_or(&[][..], |s| &s.kids) {
            let id = s.attrs.iter().find(|a| a.0.ends_with(":id")).map(|a| a.1.as_str());
            if let Some(t) = rels.kids.iter().find(|r| attr(r, "Id") == id).filter(|r| attr(r, "Type").is_some_and(|t| t.ends_with("/worksheet"))).and_then(|r| attr(r, "Target")) {
                b.sheets.push(Sheet { name: attr(s, "name").unwrap_or("").into(), path: b.beside(t) });
            }
        }
        Ok(b)
    }
    /// A path given relative to the workbook.
    fn beside(&self, t: &str) -> String {
        if let Some(t) = t.strip_prefix('/') {
            return t.into();
        }
        let mut at: Vec<&str> = self.main.split('/').collect();
        at.pop();
        for p in t.split('/') {
            if p == ".." { at.pop().map_or((), |_| ()) } else if p != "." { at.push(p) }
        }
        at.join("/")
    }
    fn rels(&self) -> String {
        let (d, f) = self.main.rsplit_once('/').unwrap_or(("", &self.main));
        format!("{d}{}_rels/{f}.rels", if d.is_empty() { "" } else { "/" })
    }
    fn xml(&self, p: &str) -> R<Elem> {
        match self.parts.iter().find(|x| x.0.eq_ignore_ascii_case(p)) {
            Some(x) => tree::xml(&x.1),
            None => err(format!("'{p}' is missing.")),
        }
    }
    fn put(&mut self, p: &str, e: &Elem) {
        let d = tree::to_xml(e).into_bytes();
        match self.parts.iter_mut().find(|x| x.0.eq_ignore_ascii_case(p)) {
            Some(x) => x.1 = d,
            None => self.parts.push((p.into(), d)),
        }
    }
    /// Another part of the workbook, by the end of its type.
    fn part(&self, kind: &str) -> Option<String> {
        let r = self.xml(&self.rels()).ok()?;
        let t = r.kids.iter().find(|r| attr(r, "Type").is_some_and(|t| t.ends_with(kind))).and_then(|r| attr(r, "Target"))?;
        Some(self.beside(t))
    }
    fn sheet(&self, v: &Value) -> R<usize> {
        if let Some(n) = v.str_opt().filter(|n| !n.is_empty()) {
            return self.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(&n)).ok_or_else(|| MError::new("MATLAB:spreadsheet:book:openSheetName", format!("Unable to find sheet '{n}' in '{}'. Its sheets are: {}.", self.file, self.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "))));
        }
        let k = if v.tensor().is_ok_and(|t| t.re.is_empty()) || v.is_text() { 1.0 } else { v.scalar()? };
        if k.fract() != 0.0 || k < 1.0 || k > self.sheets.len() as f64 {
            return err_id("MATLAB:spreadsheet:book:openSheetIndex", format!("The workbook has {} sheets; there is no sheet {k}.", self.sheets.len()));
        }
        Ok(k as usize - 1)
    }
    /// For each cell style, whether it shows a date or time.
    fn dates(&self) -> Vec<bool> {
        let Some(s) = self.part("/styles").and_then(|p| self.xml(&p).ok()) else { return vec![] };
        let own: HashMap<&str, &str> = kid(&s, "numFmts").map_or(HashMap::new(), |f| f.kids.iter().filter_map(|f| Some((attr(f, "numFmtId")?, attr(f, "formatCode")?))).collect());
        let shows = |id: &str| match own.get(id) {
            Some(f) => {
                // Quoted words, escaped letters and colors in brackets do not count.
                let (mut o, mut quoted, mut skip) = (String::new(), false, false);
                for c in f.to_lowercase().replace("general", "").chars() {
                    match c {
                        _ if skip => skip = false,
                        '"' => quoted = !quoted,
                        '\\' | '_' | '*' if !quoted => skip = true,
                        c if !quoted => o.push(c),
                        _ => {}
                    }
                }
                let o = o.split(';').next().unwrap_or("").to_string();
                let bare = o.split('[').enumerate().map(|(i, s)| if i == 0 { s } else { s.split_once(']').map_or("", |x| if ["h", "hh", "m", "mm", "s", "ss"].contains(&x.0) { "h" } else { x.1 }) }).collect::<String>();
                bare.contains(['y', 'm', 'd', 'h', 's']) && !bare.contains(['#', '?'])
            }
            None => id.parse::<u32>().is_ok_and(|i| matches!(i, 14..=22 | 27..=36 | 45..=47 | 50..=58)),
        };
        kid(&s, "cellXfs").map_or(vec![], |x| x.kids.iter().map(|x| shows(attr(x, "numFmtId").unwrap_or("0"))).collect())
    }
    fn cells(&self, i: usize) -> R<Cells> {
        let s = self.xml(&self.sheets[i].path)?;
        let shared: Vec<String> = self.part("/sharedStrings").and_then(|p| self.xml(&p).ok()).map_or(vec![], |s| s.kids.iter().filter(|k| is(k, "si")).map(words).collect());
        let dates = self.dates();
        let mut o: Cells = vec![];
        for (r, c, e) in listed(kid(&s, "sheetData")) {
            let v = kid(e, "v").map_or("", |v| v.text.as_str());
            let day = attr(e, "s").and_then(|s| s.parse::<usize>().ok()).is_some_and(|k| dates.get(k) == Some(&true));
            let x: Value = match attr(e, "t").unwrap_or("n") {
                "s" => match v.trim().parse::<usize>().ok().and_then(|k| shared.get(k)) { Some(s) => s.as_str().into(), None => continue },
                "str" => v.into(),
                "inlineStr" => kid(e, "is").map_or(String::new(), words).as_str().into(),
                "b" => (v.trim() == "1").into(),
                "d" => v.into(),
                // An error such as #N/A.
                "e" => f64::NAN.into(),
                _ => match v.trim().parse::<f64>() {
                    Ok(x) => {
                        o.push((r, c, if day && self.old_days { x + 1462.0 } else { x }.into(), day));
                        continue;
                    }
                    Err(_) => continue,
                },
            };
            o.push((r, c, x, false));
        }
        Ok(o)
    }
}
/// The cells of a sheet with their places, which files may leave out when they follow each other.
fn listed(d: Option<&Elem>) -> Vec<(usize, usize, &Elem)> {
    let (mut o, mut r) = (vec![], 0);
    for row in d.map_or(&[][..], |d| &d.kids).iter().filter(|k| is(k, "row")) {
        r = attr(row, "r").and_then(|v| v.parse::<usize>().ok()).filter(|r| (1..=ROWS).contains(r)).map_or(r, |r| r - 1);
        let mut c = 0;
        for e in row.kids.iter().filter(|k| is(k, "c")) {
            c = attr(e, "r").and_then(place).and_then(|p| p.1).unwrap_or(c);
            if c < COLS {
                o.push((r, c, e));
            }
            c += 1;
        }
        r += 1;
    }
    o
}
/// A range such as B2:D9, B2, B:D or 3:7 as first row and column, and last ones where given.
fn range(s: &str) -> R<(usize, usize, Option<usize>, Option<usize>)> {
    let bad = || MError::new("MATLAB:spreadsheet:sheet:range", format!("'{s}' is not a range of cells such as 'B2', 'B2:D9', 'B:D' or '3:7'."));
    let (a, b) = s.trim().split_once(':').map_or((s.trim(), None), |(a, b)| (a, Some(b)));
    let (r, c) = place(a).ok_or_else(bad)?;
    let Some(b) = b else {
        return if r.is_none() || c.is_none() { Err(bad()) } else { Ok((r.unwrap(), c.unwrap(), None, None)) };
    };
    let (q, d) = place(b).ok_or_else(bad)?;
    if r.is_some() != q.is_some() || c.is_some() != d.is_some() || q < r || d < c {
        return Err(bad());
    }
    Ok((r.unwrap_or(0), c.unwrap_or(0), q, d))
}
/// A sheet's place in a file to write, made when it is missing.
fn target(file: &str, sheet: &Value, fresh: bool) -> R<(Book, usize)> {
    let ty = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let mut b = if fresh || !std::path::Path::new(file).is_file() {
        let e = |n: &str, ns: &str| Elem::new(n).with("xmlns", ns);
        let mut b = Book { file: file.into(), parts: vec![], sheets: vec![], main: "xl/workbook.xml".into(), old_days: false };
        let mut t = e("Types", "http://schemas.openxmlformats.org/package/2006/content-types");
        t.kids.push(Elem::new("Default").with("Extension", "rels").with("ContentType", "application/vnd.openxmlformats-package.relationships+xml"));
        t.kids.push(Elem::new("Default").with("Extension", "xml").with("ContentType", "application/xml"));
        t.kids.push(Elem::new("Override").with("PartName", "/xl/workbook.xml").with("ContentType", &format!("{ty}.sheet.main+xml")));
        t.kids.push(Elem::new("Override").with("PartName", "/xl/styles.xml").with("ContentType", &format!("{ty}.styles+xml")));
        b.put("[Content_Types].xml", &t);
        let rel = |id: &str, k: &str, to: &str| Elem::new("Relationship").with("Id", id).with("Type", &format!("{REL}/{k}")).with("Target", to);
        let mut r = e("Relationships", PKG);
        r.kids.push(rel("rId1", "officeDocument", "xl/workbook.xml"));
        b.put("_rels/.rels", &r);
        let mut w = e("workbook", MAIN).with("xmlns:r", REL);
        w.kids.push(Elem::new("sheets"));
        b.put("xl/workbook.xml", &w);
        let mut r = e("Relationships", PKG);
        r.kids.push(rel("rIdStyles", "styles", "styles.xml"));
        b.put("xl/_rels/workbook.xml.rels", &r);
        let one = |n: &str, k: Elem| { let mut e = Elem::new(n).with("count", "1"); e.kids.push(k); e };
        let mut s = e("styleSheet", MAIN);
        s.kids.push(one("fonts", { let mut f = Elem::new("font"); f.kids = vec![Elem::new("sz").with("val", "11"), Elem::new("name").with("val", "Calibri")]; f }));
        let fill = |p: &str| { let mut f = Elem::new("fill"); f.kids.push(Elem::new("patternFill").with("patternType", p)); f };
        s.kids.push({ let mut f = Elem::new("fills").with("count", "2"); f.kids = vec![fill("none"), fill("gray125")]; f });
        s.kids.push(one("borders", { let mut f = Elem::new("border"); f.kids = ["left", "right", "top", "bottom", "diagonal"].map(Elem::new).to_vec(); f }));
        let xf = || Elem::new("xf").with("numFmtId", "0").with("fontId", "0").with("fillId", "0").with("borderId", "0");
        s.kids.push(one("cellStyleXfs", xf()));
        s.kids.push(one("cellXfs", xf().with("xfId", "0")));
        b.put("xl/styles.xml", &s);
        b
    } else {
        Book::open(file)?
    };
    let name = sheet.str_opt().filter(|s| !s.is_empty());
    let number = if name.is_some() || sheet.is_text() || sheet.tensor().is_ok_and(|t| t.re.is_empty()) { 1.0 } else { sheet.scalar()? };
    if number.fract() != 0.0 || !(1.0..=1000.0).contains(&number) {
        return err_id("MATLAB:spreadsheet:book:openSheetIndex", "The number of a sheet must be a positive whole number.");
    }
    if let Some(k) = match &name { Some(n) => b.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(n)), None => (number as usize <= b.sheets.len()).then(|| number as usize - 1) } {
        return Ok((b, k));
    }
    if let Some(n) = name.as_ref().filter(|n| n.chars().count() > 31 || n.contains(['\\', '/', '?', '*', '[', ']', ':'])) {
        return err_id("MATLAB:spreadsheet:book:sheetName", format!("'{n}' is not a name for a sheet: at most 31 characters, without \\ / ? * [ ] :."));
    }
    // New sheets are added until there is one with the wanted number.
    loop {
        let k = b.sheets.len() + 1;
        let label = name.clone().unwrap_or_else(|| (k..).map(|i| format!("Sheet{i}")).find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n))).unwrap());
        let file = (1..).map(|i| format!("worksheets/sheet{i}.xml")).find(|f| { let p = b.beside(f); !b.parts.iter().any(|x| x.0.eq_ignore_ascii_case(&p)) }).unwrap();
        let path = b.beside(&file);
        let (rels, main) = (b.rels(), b.main.clone());
        let mut r = b.xml(&rels)?;
        let id = (1..).map(|i| format!("rId{i}")).find(|n| !r.kids.iter().any(|k| attr(k, "Id") == Some(n))).unwrap();
        r.kids.push(Elem::new("Relationship").with("Id", &id).with("Type", &format!("{REL}/worksheet")).with("Target", &file));
        b.put(&rels, &r);
        let mut w = b.xml(&main)?;
        if !w.attrs.iter().any(|a| a.0 == "xmlns:r") {
            w.attrs.push(("xmlns:r".into(), REL.into()));
        }
        let Some(s) = w.kids.iter_mut().find(|k| is(k, "sheets")) else { return err(format!("'{}' has no list of sheets.", b.file)) };
        let n = s.kids.iter().filter_map(|s| attr(s, "sheetId")?.parse::<u32>().ok()).max().unwrap_or(0) + 1;
        let pre = s.name.strip_suffix("sheets").unwrap_or("").to_string();
        s.kids.push(Elem::new(&format!("{pre}sheet")).with("name", &label).with("sheetId", &n.to_string()).with("r:id", &id));
        b.put(&main, &w);
        let mut t = b.xml("[Content_Types].xml")?;
        t.kids.push(Elem::new("Override").with("PartName", &format!("/{path}")).with("ContentType", &format!("{ty}.worksheet+xml")));
        b.put("[Content_Types].xml", &t);
        let mut e = Elem::new("worksheet").with("xmlns", MAIN);
        e.kids.push(Elem::new("sheetData"));
        b.put(&path, &e);
        b.sheets.push(Sheet { name: label, path });
        if name.is_some() || b.sheets.len() >= number as usize {
            let k = b.sheets.len() - 1;
            return Ok((b, k));
        }
    }
}
/// The style that shows dates, added if there is none.
fn day_style(b: &mut Book) -> R<usize> {
    let Some(p) = b.part("/styles") else { return Ok(0) };
    let mut s = b.xml(&p)?;
    let Some(x) = s.kids.iter_mut().find(|k| is(k, "cellXfs")) else { return Ok(0) };
    if let Some(k) = x.kids.iter().position(|x| attr(x, "numFmtId") == Some("22")) {
        return Ok(k);
    }
    let pre = x.name.strip_suffix("cellXfs").unwrap_or("").to_string();
    x.kids.push(Elem::new(&format!("{pre}xf")).with("numFmtId", "22").with("fontId", "0").with("fillId", "0").with("borderId", "0").with("xfId", "0").with("applyNumberFormat", "1"));
    let n = x.kids.len();
    x.attrs.retain(|a| a.0 != "count");
    x.attrs.push(("count".into(), n.to_string()));
    b.put(&p, &s);
    Ok(n - 1)
}
pub fn register(t: &mut Table) {
    // [cells, dates, first row, first column] = xlsxread_(file, sheet, range)
    def!(t, "xlsxread_", 3, 3, |it, a, n| {
        let b = Book::open(&a[0].str()?)?;
        let k = b.sheet(&a[1])?;
        let mut v = b.cells(k)?;
        let r = a[2].str_opt().filter(|s| !s.is_empty()).map(|s| range(&s)).transpose()?;
        let (r0, c0, r1, c1) = match r {
            Some((r, c, q, d)) => {
                v.retain(|x| x.0 >= r && x.1 >= c && q.is_none_or(|q| x.0 <= q) && d.is_none_or(|d| x.1 <= d));
                (r, c, q.or(v.iter().map(|x| x.0).max()), d.or(v.iter().map(|x| x.1).max()))
            }
            None => (v.iter().map(|x| x.0).min().unwrap_or(0), v.iter().map(|x| x.1).min().unwrap_or(0), v.iter().map(|x| x.0).max(), v.iter().map(|x| x.1).max()),
        };
        let (h, w) = (r1.map_or(0, |r| r + 1 - r0), c1.map_or(0, |c| c + 1 - c0));
        let (h, w) = if h * w == 0 { (0, 0) } else { (h, w) };
        if h * w > 50_000_000 {
            return err_id("MATLAB:spreadsheet:sheet:size", "The used part of the sheet is too large. Give a range.");
        }
        let mut c = vec![Value::empty(); h * w];
        let mut d = Tensor::with_class(vec![h, w], vec![0.0; h * w], Class::Logical);
        for (r, k, x, day) in v {
            let i = (k - c0) * h + r - r0;
            c[i] = x;
            d.re[i] = day as u8 as f64;
        }
        Ok(vec![Value::Cell(Rc::new(Arr { dims: vec![h, w], data: c })), d.into(), (r0 as f64 + 1.0).into(), (c0 as f64 + 1.0).into()])
    });
    def!(t, "sheetnames", 1, 1, |it, a, n| {
        let b = Book::open(&a[0].str()?)?;
        one(Arr::col(b.sheets.into_iter().map(|s| s.name).collect::<Vec<String>>()))
    });
    // xlsxwrite_(file, sheet, cells, dates, range, mode): numbers, logical values and text; the empty matrix clears a cell.
    def!(t, "xlsxwrite_", 6, 6, |it, a, n| {
        let (file, mode) = (a[0].str()?, a[5].str()?);
        let Value::Cell(v) = &a[2] else { return err("A cell array is expected.") };
        let days = num(&a[3])?.clone();
        let (mut b, k) = target(&file, &a[1], mode == "replacefile")?;
        let (mut r0, c0, r1, c1) = a[4].str_opt().filter(|s| !s.is_empty()).map_or(Ok((0, 0, None, None)), |s| range(&s))?;
        let path = b.sheets[k].path.clone();
        let mut s = b.xml(&path)?;
        let pre = s.name.strip_suffix("worksheet").unwrap_or("").to_string();
        let mut map: std::collections::BTreeMap<usize, (Elem, std::collections::BTreeMap<usize, Elem>)> = Default::default();
        let Some(at) = s.kids.iter().position(|k| is(k, "sheetData")) else { return err(format!("Sheet '{}' has no cells.", b.sheets[k].name)) };
        if mode != "overwritesheet" {
            for (r, c, e) in listed(Some(&s.kids[at])) {
                let row = map.entry(r).or_insert_with(|| (Elem::new(&format!("{pre}row")), Default::default()));
                row.1.insert(c, e.clone());
            }
            let mut r = 0;
            for e in s.kids[at].kids.iter().filter(|k| is(k, "row")) {
                r = attr(e, "r").and_then(|v| v.parse::<usize>().ok()).filter(|r| *r > 0).map_or(r, |r| r - 1);
                let head = Elem { kids: vec![], ..e.clone() };
                map.entry(r).or_default().0 = head;
                r += 1;
            }
        }
        if mode == "append" {
            r0 = map.iter().filter(|m| m.1 .1.values().any(|e| !e.kids.is_empty())).map(|m| m.0 + 1).last().unwrap_or(0);
        }
        let (h, w) = (v.dims[0], v.dims[1..].iter().product::<usize>());
        if r0 + h > ROWS || c0 + w > COLS {
            return err_id("MATLAB:spreadsheet:sheet:size", "The data do not fit on a sheet.");
        }
        let style = if days.re.iter().any(|d| *d != 0.0) { day_style(&mut b)? } else { 0 };
        for j in 0..w {
            for i in 0..h {
                let (r, c) = (r0 + i, c0 + j);
                // A range with an end cuts off the rest.
                if r1.is_some_and(|q| r > q) || c1.is_some_and(|q| c > q) {
                    continue;
                }
                let row = map.entry(r).or_insert_with(|| (Elem::new(&format!("{pre}row")), Default::default()));
                let old = row.1.remove(&c).and_then(|e| attr(&e, "s").map(String::from));
                let mut e = Elem::new(&format!("{pre}c")).with("r", &format!("{}{}", letters(c), r + 1));
                let x = &v.data[j * h + i];
                let day = days.re.get(j * h + i).is_some_and(|d| *d != 0.0);
                if day { e = e.with("s", &style.to_string()) } else if let Some(s) = old { e = e.with("s", &s) }
                let mut value = |t: &str, s: String| {
                    if !t.is_empty() {
                        e.attrs.push(("t".into(), t.into()));
                    }
                    let mut v = Elem::new(&format!("{pre}v"));
                    v.text = s;
                    e.kids.push(v);
                };
                if let Some(s) = x.str_opt() {
                    if s.is_empty() {
                        continue;
                    }
                    if s.chars().count() > 32767 {
                        return err_id("MATLAB:spreadsheet:sheet:text", "A cell holds at most 32767 characters.");
                    }
                    let mut t = Elem::new(&format!("{pre}t")).with("xml:space", "preserve");
                    t.text = s;
                    let mut i = Elem::new(&format!("{pre}is"));
                    i.kids.push(t);
                    e.attrs.push(("t".into(), "inlineStr".into()));
                    e.kids.push(i);
                } else {
                    let t = x.tensor()?;
                    if t.re.is_empty() {
                        continue;
                    }
                    if t.re.len() != 1 || t.im.is_some() {
                        return err_id("MATLAB:spreadsheet:sheet:value", "A cell of a sheet holds a text or a single real number.");
                    }
                    let x = t.re[0];
                    if t.class == Class::Logical { value("b", (x as u8).to_string()) } else if x.is_nan() { continue } else if x.is_infinite() { value("e", "#NUM!".into()) } else { value("", if day && b.old_days { x - 1462.0 } else { x }.to_string()) }
                }
                row.1.insert(c, e);
            }
        }
        let mut d = Elem::new(&format!("{pre}sheetData"));
        for (r, (mut row, cells)) in map {
            row.attrs.retain(|a| a.0 != "r" && a.0 != "spans");
            row.attrs.insert(0, ("r".into(), (r + 1).to_string()));
            row.kids = cells.into_iter().map(|(c, mut e)| {
                if attr(&e, "r").is_none() {
                    e.attrs.insert(0, ("r".into(), format!("{}{}", letters(c), r + 1)));
                }
                e
            }).collect();
            if !row.kids.is_empty() || row.attrs.len() > 1 {
                d.kids.push(row);
            }
        }
        s.kids[at] = d;
        s.kids.retain(|k| !is(k, "dimension"));
        b.put(&path, &s);
        // Stored results of formulas may be out of date now: they are computed again when the file is opened.
        if let Some(c) = b.part("/calcChain") {
            b.parts.retain(|p| p.0 != c);
            let p = b.rels();
            let mut r = b.xml(&p)?;
            r.kids.retain(|r| !attr(r, "Type").is_some_and(|t| t.ends_with("/calcChain")));
            b.put(&p, &r);
            let mut t = b.xml("[Content_Types].xml")?;
            t.kids.retain(|k| attr(k, "PartName") != Some(&format!("/{c}")));
            b.put("[Content_Types].xml", &t);
        }
        let main = b.main.clone();
        let mut w = b.xml(&main)?;
        if let Some(c) = w.kids.iter_mut().find(|k| is(k, "calcPr")) {
            c.attrs.retain(|a| a.0 != "fullCalcOnLoad");
            c.attrs.push(("fullCalcOnLoad".into(), "1".into()));
            b.put(&main, &w);
        }
        let part = format!("{file}.rltmp");
        std::fs::write(&part, zip::write(&b.parts)).and_then(|_| std::fs::rename(&part, &file)).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            MError::new("MATLAB:spreadsheet:book:write", format!("Unable to write '{file}': {e}"))
        })?;
        Ok(vec![])
    });
}
