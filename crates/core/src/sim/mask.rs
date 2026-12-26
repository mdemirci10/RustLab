//! Masks: a block's own dialog, workspace and picture.
use super::tree::Elem;
use super::split_top;
use crate::interp::{Frame, Host, Interp};
use crate::lexer::{lex, Tok};
use crate::value::*;
use std::rc::Rc;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaskParam {
    pub name: String,
    pub prompt: String,
    /// `edit`, `checkbox` or `popup(a|b)`.
    pub style: String,
    pub value: String,
    /// The variable holds the value of the text, not the text.
    pub evaluate: bool,
}
impl MaskParam {
    pub fn options(&self) -> Vec<&str> {
        self.style.strip_prefix("popup(").map_or(vec![], |s| s.trim_end_matches(')').split('|').collect())
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mask {
    pub kind: String,
    pub about: String,
    pub help: String,
    pub init: String,
    pub display: String,
    /// Frame around the picture.
    pub frame: bool,
    pub params: Vec<MaskParam>,
}
/// Settings of blocks that describe a mask in the classic way.
pub const CLASSIC: [&str; 14] = ["Mask", "MaskType", "MaskDescription", "MaskHelp", "MaskPrompts", "MaskPromptString", "MaskStyles", "MaskStyleString", "MaskVariables", "MaskValues", "MaskValueString", "MaskInitialization", "MaskDisplay", "MaskIconFrame"];
pub type Vars = Vec<(Rc<str>, Value)>;

impl Mask {
    pub fn new() -> Mask {
        Mask { frame: true, ..Default::default() }
    }
    fn at(&mut self, i: usize) -> &mut MaskParam {
        while self.params.len() <= i {
            let n = self.params.len() + 1;
            self.params.push(MaskParam { name: format!("p{n}"), style: "edit".into(), evaluate: true, ..Default::default() });
        }
        &mut self.params[i]
    }
    /// Change a mask by one of the classic settings; `v` holds one text for each parameter if there are several.
    pub fn set(&mut self, k: &str, v: &[String]) -> bool {
        let one = || v.first().cloned().unwrap_or_default();
        let list = |sep: char| if v.len() > 1 { v.to_vec() } else { v.iter().flat_map(|s| s.split(sep).map(String::from).collect::<Vec<_>>()).collect() };
        match k.to_lowercase().as_str() {
            "masktype" => self.kind = one(),
            "maskdescription" => self.about = one(),
            "maskhelp" => self.help = one(),
            "maskinitialization" => self.init = one(),
            "maskdisplay" => self.display = v.join("\n"),
            "maskiconframe" => self.frame = one() != "off",
            "maskprompts" | "maskpromptstring" => list('|').into_iter().enumerate().for_each(|(i, s)| self.at(i).prompt = s),
            "maskvalues" | "maskvaluestring" => list('|').into_iter().enumerate().for_each(|(i, s)| self.at(i).value = s),
            "maskstyles" | "maskstylestring" => {
                let l = if v.len() > 1 { v.to_vec() } else { split_top(&one()) };
                l.into_iter().enumerate().for_each(|(i, s)| self.at(i).style = s);
            }
            "maskvariables" => {
                for d in one().split(';').filter(|d| !d.trim().is_empty()) {
                    let Some((n, k)) = d.split_once('=') else { continue };
                    let literal = k.trim().starts_with('&');
                    if let Ok(i @ 1..=1000) = k.trim().trim_start_matches(['@', '&']).parse::<usize>() {
                        let p = self.at(i - 1);
                        (p.name, p.evaluate) = (n.trim().into(), !literal);
                    }
                }
            }
            _ => return false,
        }
        true
    }
    /// One of the classic settings as text.
    pub fn get(&self, k: &str) -> Option<String> {
        let join = |f: &dyn Fn(&MaskParam) -> String, s: &str| self.params.iter().map(f).collect::<Vec<_>>().join(s);
        Some(match k.to_lowercase().as_str() {
            "mask" => "on".into(),
            "masktype" => self.kind.clone(),
            "maskdescription" => self.about.clone(),
            "maskhelp" => self.help.clone(),
            "maskinitialization" => self.init.clone(),
            "maskdisplay" => self.display.clone(),
            "maskiconframe" => if self.frame { "on" } else { "off" }.into(),
            "maskpromptstring" => join(&|p| p.prompt.clone(), "|"),
            "maskvaluestring" => join(&|p| p.value.clone(), "|"),
            "maskstylestring" => join(&|p| p.style.clone(), ","),
            "maskvariables" => self.params.iter().enumerate().map(|(i, p)| format!("{}={}{};", p.name, if p.evaluate { '@' } else { '&' }, i + 1)).collect(),
            _ => return self.param(k).map(|p| p.value.clone()),
        })
    }
    /// The settings that hold one text for each parameter.
    pub fn list(&self, k: &str) -> Option<Vec<String>> {
        let f: fn(&MaskParam) -> &String = match k.to_lowercase().as_str() {
            "masknames" => |p| &p.name,
            "maskprompts" => |p| &p.prompt,
            "maskvalues" => |p| &p.value,
            "maskstyles" => |p| &p.style,
            _ => return None,
        };
        Some(self.params.iter().map(|p| f(p).clone()).collect())
    }
    pub fn param(&self, n: &str) -> Option<&MaskParam> {
        self.params.iter().find(|p| p.name.eq_ignore_ascii_case(n))
    }
    pub fn param_mut(&mut self, n: &str) -> Option<&mut MaskParam> {
        self.params.iter_mut().find(|p| p.name.eq_ignore_ascii_case(n))
    }
    pub fn from_xml(e: &Elem) -> Mask {
        let t = |k: &str| e.first(k).map_or(String::new(), |x| x.text.clone());
        let mut m = Mask { kind: t("Type"), about: t("Description"), help: t("Help"), init: t("Initialization"), display: t("Display"), frame: e.first("Display").and_then(|d| d.attr("IconFrame")) != Some("off"), params: vec![] };
        // Parameters may sit inside dialog controls.
        e.walk(&mut |p| {
            if p.name == "MaskParameter" {
                let c = |k: &str| p.first(k).map(|x| x.text.clone()).or_else(|| p.attr(k).map(String::from)).unwrap_or_default();
                let mut style = p.attr("Type").unwrap_or("edit").to_string();
                if let Some(o) = p.first("TypeOptions") {
                    style = format!("popup({})", o.kids.iter().map(|k| k.text.clone()).collect::<Vec<_>>().join("|"));
                }
                m.params.push(MaskParam { name: c("Name"), prompt: c("Prompt"), value: c("Value"), evaluate: p.attr("Evaluate") != Some("off"), style });
            }
        });
        m
    }
    pub fn to_xml(&self) -> Elem {
        let mut e = Elem::new("Mask");
        let leaf = |n: &str, t: &str| Elem { name: n.into(), text: t.into(), ..Default::default() };
        for (k, v) in [("Type", &self.kind), ("Description", &self.about), ("Help", &self.help), ("Initialization", &self.init)] {
            if !v.is_empty() {
                e.kids.push(leaf(k, v));
            }
        }
        if !self.display.is_empty() || !self.frame {
            let d = leaf("Display", &self.display);
            e.kids.push(if self.frame { d } else { d.with("IconFrame", "off") });
        }
        for p in &self.params {
            let o = p.options();
            let mut x = Elem::new("MaskParameter").with("Name", &p.name).with("Type", if o.is_empty() { &p.style } else { "popup" });
            if !p.evaluate {
                x = x.with("Evaluate", "off");
            }
            if !o.is_empty() {
                let mut t = Elem::new("TypeOptions");
                t.kids = o.iter().map(|o| leaf("Option", o)).collect();
                x.kids.push(t);
            }
            x.kids.push(leaf("Prompt", &p.prompt));
            x.kids.push(leaf("Value", &p.value));
            e.kids.push(x);
        }
        e
    }
    /// The variables blocks under the mask see. `outer` holds those around it.
    pub fn workspace(&self, it: &mut Interp, outer: &Vars, path: &str) -> R<Vars> {
        let at = |e: MError, what: &str| if e.id == "RustLab:interrupt" { e } else { MError::new(&e.id, format!("Error in '{path}': {what}: {}", e.msg)) };
        let mut v: Vars = vec![];
        for p in self.params.iter().filter(|p| !p.name.is_empty()) {
            let x = if !p.evaluate {
                p.value.as_str().into()
            } else if p.style.starts_with("checkbox") {
                ((p.value == "on") as u8 as f64).into()
            } else if p.style.starts_with("popup") {
                (p.options().iter().position(|o| *o == p.value).map_or(1.0, |i| i as f64 + 1.0)).into()
            } else if p.value.trim().is_empty() {
                Value::empty()
            } else {
                super::kernel::eval_in(it, outer, &p.value).map_err(|e| at(e, &format!("mask parameter '{}'", p.name)))?
            };
            v.push((p.name.as_str().into(), x));
        }
        if self.init.trim().is_empty() {
            return Ok(v);
        }
        run(it, &self.init, v).map_err(|e| at(e, "mask initialization"))
    }
}
/// Run statements in a workspace of their own, and return what it then holds.
pub(super) fn run(it: &mut Interp, code: &str, v: Vars) -> R<Vars> {
    run_for(it, code, v, 0).map(|r| r.1)
}
/// The same for an expression with `n` results.
pub(super) fn run_for(it: &mut Interp, code: &str, v: Vars, n: usize) -> R<(Vec<Value>, Vars)> {
    let mut f = Frame::default();
    f.vars.extend(v);
    it.frames.push(f);
    let depth = it.frames.len();
    let r = it.call("eval", vec![code.into()], n);
    it.frames.truncate(depth);
    let f = it.frames.pop().unwrap();
    Ok((r?, f.vars.into_iter().filter(|x| !x.0.starts_with('#')).collect()))
}

/// One stroke of a mask's picture. Places are from 0 to 1, upwards.
#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    Center(String),
    At(f64, f64, String),
    Curve(Vec<(f64, f64)>),
    Port { out: bool, i: usize, text: String },
    Fraction(String, String),
    Fill(Vec<(f64, f64)>, [f64; 3]),
}
/// Functions a picture may call. A model file must not be able to run anything else just by being shown.
const PURE: [&str; 52] = ["pi", "eps", "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "exp", "log", "log10", "sqrt", "abs", "floor", "ceil", "round", "fix", "min", "max", "sum", "prod", "numel", "length", "size", "num2str", "sprintf", "int2str", "mat2str", "strcat", "upper", "lower", "tanh", "sinh", "cosh", "sign", "mod", "rem", "true", "false", "strrep", "isempty", "strcmp", "double", "char", "real", "imag", "linspace", "cumsum", "isnan", "num2cell", "end"];

fn pure(src: &str, known: &[Rc<str>]) -> bool {
    let Ok(t) = lex(src) else { return false };
    src.len() < 20_000 && t.iter().enumerate().all(|(i, k)| match &k.tok {
        Tok::Ident(n) => PURE.contains(&&**n) || known.iter().any(|x| **x == **n) || matches!(t.get(i + 1).map(|x| &x.tok), Some(Tok::Op("="))),
        Tok::Kw(k) => matches!(*k, "if" | "else" | "elseif" | "end" | "switch" | "case" | "otherwise"),
        // `delete file` and the like are commands written without brackets.
        Tok::Command(..) | Tok::Newline if matches!(k.tok, Tok::Command(..)) => false,
        _ => true,
    })
}
struct Quiet;
impl Host for Quiet {
    fn write(&mut self, _: &str) {}
}
/// Work out the picture of a mask without the session's interpreter.
pub fn icon(m: &Mask) -> Vec<Draw> {
    if m.display.trim().is_empty() {
        return vec![];
    }
    let mut it = Interp::new(Box::new(Quiet));
    // Files next to the model must not stand in for the functions allowed here.
    it.dir_cache.clear();
    let mut v: Vars = vec![];
    for p in &m.params {
        let names: Vec<Rc<str>> = v.iter().map(|x| x.0.clone()).collect();
        let simple = Mask { params: vec![p.clone()], ..Mask::new() };
        if !p.evaluate || p.style != "edit" || pure(&p.value, &names) {
            if let Ok(x) = simple.workspace(&mut it, &v, "") {
                v.extend(x);
            }
        }
    }
    let names: Vec<Rc<str>> = v.iter().map(|x| x.0.clone()).collect();
    if !m.init.trim().is_empty() && pure(&m.init, &names) {
        v = run(&mut it, &m.init, v.clone()).unwrap_or(v);
    }
    let names: Vec<Rc<str>> = v.iter().map(|x| x.0.clone()).collect();
    let (mut o, mut curves) = (vec![], vec![]);
    for s in statements(&m.display) {
        let Some((f, a)) = s.split_once('(') else { continue };
        let a = a.trim_end().strip_suffix(')').unwrap_or(a);
        if !pure(a, &names) {
            continue;
        }
        let Ok(x) = super::kernel::eval_in(&mut it, &v, &format!("{{{a}}}")) else { continue };
        let Value::Cell(x) = x else { continue };
        let text = |i: usize| x.data.get(i).and_then(|v| v.str_opt()).unwrap_or_default();
        let nums = |i: usize| x.data.get(i).and_then(|v| v.tensor().ok()).map_or(vec![], |t| t.re.clone());
        match f.trim() {
            "disp" => o.push(Draw::Center(match x.data.first() {
                Some(v) if v.is_text() => text(0),
                Some(v) => crate::builtins::text_of(v).unwrap_or_default(),
                None => continue,
            })),
            "fprintf" => {
                if let Ok(r) = it.call("sprintf", x.data.clone(), 1) {
                    o.push(Draw::Center(r[0].str_opt().unwrap_or_default().trim_end().into()));
                }
            }
            "text" => {
                let (Some(px), Some(py)) = (nums(0).first().copied(), nums(1).first().copied()) else { continue };
                o.push(Draw::At(px, py, text(2)));
            }
            "port_label" => o.push(Draw::Port { out: text(0) == "output", i: (nums(1).first().copied().unwrap_or(1.0) as usize).max(1) - 1, text: text(2) }),
            "plot" => {
                for k in (0..x.data.len()).step_by(2) {
                    let (mut px, mut py) = (nums(k), nums(k + 1));
                    if py.is_empty() {
                        (py, px) = (px.clone(), (1..=px.len()).map(|i| i as f64).collect());
                    }
                    curves.push(px.into_iter().zip(py).collect::<Vec<_>>());
                }
            }
            "patch" => {
                let c = nums(2);
                o.push(Draw::Fill(nums(0).into_iter().zip(nums(1)).collect(), if c.len() == 3 { [c[0], c[1], c[2]] } else { [0.6; 3] }));
            }
            "dpoly" | "droots" => {
                let t = |i: usize| crate::builtins::text_of(&x.data[i.min(x.data.len() - 1)]).unwrap_or_default();
                if x.data.len() >= 2 {
                    o.push(Draw::Fraction(t(0), t(1)));
                }
            }
            "image" => o.push(Draw::Center("[image]".into())),
            _ => {}
        }
    }
    // All curves share one scale that fills the block.
    let all: Vec<(f64, f64)> = curves.iter().flatten().copied().filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
    let range = |f: fn(&(f64, f64)) -> f64| {
        let (a, b) = all.iter().map(f).fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
        if b > a { (a, b - a) } else { (a - 0.5, 1.0) }
    };
    let (rx, ry) = (range(|p| p.0), range(|p| p.1));
    o.extend(curves.into_iter().map(|c| Draw::Curve(c.into_iter().filter(|p| p.0.is_finite() && p.1.is_finite()).map(|p| ((p.0 - rx.0) / rx.1, (p.1 - ry.0) / ry.1)).collect())));
    o
}
/// Statements of a display script, without comments.
fn statements(s: &str) -> Vec<String> {
    let (mut o, mut cur, mut quote, mut depth) = (vec![], String::new(), false, 0);
    let mut comment = false;
    for c in s.chars() {
        match c {
            '\n' if comment => comment = false,
            _ if comment => continue,
            '\'' => quote = !quote,
            '%' if !quote => {
                comment = true;
                continue;
            }
            '(' | '[' | '{' if !quote => depth += 1,
            ')' | ']' | '}' if !quote => depth -= 1,
            _ => {}
        }
        if !quote && depth <= 0 && (c == ';' || c == '\n') {
            o.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    o.push(cur);
    o.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures() {
        let mut m = Mask::new();
        m.set("MaskVariables", &["K=@1;name=&2;".into()]);
        m.set("MaskValueString", &["2*pi|gain".into()]);
        m.display = "disp(sprintf('K = %.2f', K)); port_label('input', 1, 'u') % note\nplot([0 1 2], [0 1 0]);text(0.5,0.5,name)\nsystem('touch x'); disp(system('ls'))".into();
        let d = icon(&m);
        assert_eq!(d.len(), 4, "{d:?}");
        assert_eq!(d[0], Draw::Center("K = 6.28".into()));
        assert_eq!(d[2], Draw::At(0.5, 0.5, "gain".into()));
        assert_eq!(d[3], Draw::Curve(vec![(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)]));
        assert_eq!(Mask::from_xml(&m.to_xml()), m);
        assert_eq!(m.get("MaskVariables").unwrap(), "K=@1;name=&2;");
    }
}
