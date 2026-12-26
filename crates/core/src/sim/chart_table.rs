//! Charts written as tables: state transition tables, and the rules of truth tables.
//!
//! A state transition table is a chart whose transitions lead from states to states, so it runs,
//! is stored and generates code like any other chart. The line `option table` asks for the look.
use super::chart::{closing, label, word, Chart, Kind, Trans};
use super::chart_code::tokens;
use crate::value::*;

/// How a chart is written and shown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Form {
    #[default]
    Diagram,
    /// A state transition table.
    States,
    /// One truth table that runs at every step.
    Truth,
}
impl Form {
    pub fn word(self) -> &'static str {
        ["", "table", "truth"][self as usize]
    }
    /// The name of such a block in files.
    pub fn block(self) -> &'static str {
        ["Chart", "State Transition Table", "Truth Table"][self as usize]
    }
}
/// The form that a text asks for, without reading all of it.
pub fn form(src: &str) -> Form {
    [Form::States, Form::Truth].into_iter().find(|f| src.lines().any(|l| l.trim().strip_prefix("option").is_some_and(|r| r.trim() == f.word()))).unwrap_or_default()
}
pub const STATES: &str = "option table\ninput u\noutput y = 0\nstate Off\n  entry: y = 0;\nend\nstate On\n  entry: y = 1;\nend\n-> Off\nOff -> On [u > 0]\nOn -> Off [u <= 0]\n";
pub const TRUTH: &str = "option truth\ninput u\noutput y = 0\ntable rules()\n  | u > 0 : T -\n  | actions : 1 2\n  | 1 : y = 1;\n  | 2 : y = 0;\nend\n";

/// One way out of a state in a table: when, what is done, and where it leads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Step {
    pub cond: String,
    pub act: String,
    pub to: String,
}
impl Chart {
    /// Whether the chart fits its form; adds what follows from it.
    pub(super) fn formed(&mut self) -> R<()> {
        let bad = |m: String| err_id("Stateflow:table", m);
        match self.form {
            Form::Diagram => {}
            Form::States => {
                if let Some(s) = self.states.iter().find(|s| !matches!(s.kind, Kind::State | Kind::History)) {
                    return bad(format!("A state transition table holds states only, not the {} '{}'.", s.kind.word(), s.name));
                }
                for t in &self.trans {
                    if !label(&t.label)?.3.is_empty() {
                        return bad(format!("A state transition table has no transition actions, as in '{}'; write a condition action in braces.", t.label));
                    }
                }
                // The first row is where a table begins.
                for up in std::iter::once(None).chain((0..self.states.len()).map(Some)) {
                    let first = self.kids(up).find(|i| self.states[*i].kind == Kind::State);
                    if let (Some(to), false, false) = (first, self.is_parallel(up), self.trans.iter().any(|t| t.from.is_none() && t.parent == up)) {
                        self.trans.push(Trans { to, parent: up, ..Default::default() });
                    }
                }
            }
            Form::Truth => {
                let v: Vec<usize> = (0..self.states.len()).filter(|i| self.states[*i].kind == Kind::Table).collect();
                let ([i], true) = (&v[..], self.states.iter().all(|s| matches!(s.kind, Kind::Table | Kind::State))) else { return bad("A Truth Table block holds one truth table and nothing else.".into()) };
                if self.data.iter().any(|d| d.owner == Some(*i)) {
                    return bad("The table of a Truth Table block has no arguments: it uses the inputs and outputs of the block.".into());
                }
                if !self.states.iter().any(|s| s.kind == Kind::State) {
                    // The table is a function; a state calls it at every step.
                    let mut s = super::chart::State { name: "Run".into(), ..Default::default() };
                    s.read_actions(&format!("en, du: {}();", self.states[*i].name));
                    self.trans.push(Trans { to: self.states.len(), ..Default::default() });
                    self.states.push(s);
                }
            }
        }
        Ok(())
    }
    /// Without the state that calls the table of a Truth Table block.
    pub(super) fn bare(mut self) -> Chart {
        if self.form == Form::Truth {
            while let Some(i) = self.states.iter().position(|s| s.kind == Kind::State) {
                self.remove(i);
            }
        }
        self
    }
    /// The rows of a table: states with those inside them behind.
    pub fn rows(&self) -> Vec<(usize, usize)> {
        fn below(c: &Chart, up: Option<usize>, d: usize, o: &mut Vec<(usize, usize)>) {
            for i in c.kids(up) {
                o.push((i, d));
                below(c, Some(i), d + 1, o);
            }
        }
        let mut o = vec![];
        below(self, None, 0, &mut o);
        o
    }
    /// Transitions of a state in the order they are tried.
    pub fn steps(&self, i: usize) -> Vec<usize> {
        (0..self.trans.len()).filter(|k| self.trans[*k].from == Some(i)).collect()
    }
    pub fn step(&self, k: usize) -> Step {
        let t = &self.trans[k];
        let (ev, cond, act, _) = label(&t.label).unwrap_or_default();
        let cond = match (ev.is_empty(), cond.is_empty()) {
            (true, _) => cond,
            (_, true) => ev,
            _ => format!("{ev}[{cond}]"),
        };
        Step { cond, act, to: self.path(t.to) }
    }
    /// Put a way out of state `i` in place of the transition `k`, or behind the others.
    pub fn set_step(&mut self, i: usize, k: Option<usize>, s: &Step) -> R<()> {
        // The neighbours among the states around it, round and round.
        let near = |d: usize| -> usize {
            let v: Vec<usize> = self.kids(self.states[i].parent).filter(|j| self.states[*j].kind == Kind::State).collect();
            v[(v.iter().position(|j| *j == i).unwrap() + v.len() + d - 1) % v.len()]
        };
        let to = match s.to.trim() {
            "$SELF$" => i,
            "$NEXT$" => near(2),
            "$PREV$" => near(0),
            "" => return err(format!("A transition of '{}' has no destination.", self.states[i].name)),
            n => self.find(n, Some(i)).ok_or_else(|| MError::new("Stateflow:table", format!("There is no state '{n}'.")))?,
        };
        let c = s.cond.trim();
        // An event, perhaps with a condition behind it, or a condition alone.
        let head: String = c.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let event = ["after", "before", "at", "every"].contains(&head.as_str()) || self.data.iter().any(|d| d.scope.event() && d.name == head);
        let alone = |e: &str| {
            let v: Vec<char> = e.chars().collect();
            word(e) || v.iter().position(|c| *c == '(').is_some_and(|k| closing(&v, k) == Some(v.len()))
        };
        let mut l = if c.is_empty() || c.starts_with('[') || event && label(c).is_ok_and(|l| alone(&l.0)) { c.to_string() } else { format!("[{c}]") };
        if !s.act.trim().is_empty() {
            l += &format!("{{{}}}", s.act.trim());
        }
        if !label(&l)?.3.is_empty() {
            return err(format!("'{c}' is not a condition."));
        }
        for t in [c, s.act.trim()] {
            // The rest shows when the chart is built.
            let n = |k: &str| tokens(t, self.c).map(|v| v.iter().filter(|t| t.is(k)).count());
            if ["()", "[]", "{}"].iter().any(|p| !matches!((n(&p[..1]), n(&p[1..])), (Ok(a), Ok(b)) if a == b)) {
                return err(format!("The brackets in '{t}' do not match."));
            }
        }
        let mut n = self.clone();
        let mut up = n.states[i].parent;
        while up.is_some_and(|u| !n.within(to, u)) {
            up = n.states[up.unwrap()].parent;
        }
        let t = Trans { from: Some(i), to, parent: up, label: l, ..Default::default() };
        match k {
            Some(k) => n.trans[k] = Trans { id: n.trans[k].id, pts: n.trans[k].pts.filter(|_| n.trans[k].to == to), ..t },
            None => n.trans.push(t),
        }
        Chart::parse(&n.to_text())?;
        *self = n;
        Ok(())
    }
}

/// The parts of a truth table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rules {
    /// Conditions with an answer for each decision.
    pub conds: Vec<(String, Vec<char>)>,
    /// What each decision does.
    pub picks: Vec<String>,
    pub acts: Vec<(String, String)>,
}
impl Rules {
    pub fn read(code: &str) -> Rules {
        let (mut o, mut done) = (Rules::default(), false);
        for l in code.lines().filter(|l| !l.trim().is_empty()) {
            if !done {
                let (k, v) = l.rsplit_once(':').unwrap_or((l, ""));
                if k.trim().eq_ignore_ascii_case("actions") {
                    (o.picks, done) = (v.split_whitespace().map(String::from).collect(), true);
                } else {
                    o.conds.push((k.trim().into(), v.chars().filter(|c| !c.is_whitespace()).collect()));
                }
                continue;
            }
            match l.split_once(':').filter(|(k, _)| !k.trim().is_empty() && k.trim().chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
                Some((k, v)) => o.acts.push((k.trim().into(), v.trim().into())),
                None => if let Some(a) = o.acts.last_mut() { a.1 += &format!("\n{}", l.trim()) },
            }
        }
        let n = o.picks.len().max(o.conds.iter().map(|c| c.1.len()).max().unwrap_or(0));
        o.picks.resize(n, "1".into());
        o.conds.iter_mut().for_each(|c| c.1.resize(n, '-'));
        o
    }
    pub fn code(&self) -> String {
        let one = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut o = String::new();
        for (c, v) in &self.conds {
            o += &format!("{} : {}\n", one(c), v.iter().map(char::to_string).collect::<Vec<_>>().join(" "));
        }
        o += &format!("actions : {}\n", self.picks.iter().map(|p| if p.trim().is_empty() { "1".into() } else { p.split([',', '+', ' ']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join("+") }).collect::<Vec<_>>().join(" "));
        for (k, a) in &self.acts {
            o += &format!("{k} : {}\n", a.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n"));
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables() {
        let mut c = Chart::parse("option table\ninput u\nevent E\nstate A\n state B\n end\n state C\n end\nend\nstate D\nend\nA.B -> A.C E[u > 1]{u;}\n").unwrap();
        // Where nothing is said, each level begins with its first row.
        assert_eq!(c.trans.iter().filter(|t| t.from.is_none()).count(), 2);
        assert_eq!(c.rows().iter().map(|r| (c.path(r.0), r.1)).collect::<Vec<_>>(), [("A".into(), 0), ("A.B".into(), 1), ("A.C".into(), 1), ("D".to_string(), 0)]);
        let b = c.find("A.B", None).unwrap();
        let k = c.steps(b)[0];
        assert_eq!(c.step(k), Step { cond: "E[u > 1]".into(), act: "u;".into(), to: "A.C".into() });
        for (cond, to, l, t) in [("u > 2", "$NEXT$", "[u > 2]", "A.C"), ("after(2, sec)", "$PREV$", "after(2, sec)", "A.C"), ("E", "D", "E", "D"), ("E[u]", "$SELF$", "E[u]", "A.B"), ("after(1, sec) && u", "D", "[after(1, sec) && u]", "D"), ("", "C", "", "A.C")] {
            c.set_step(b, Some(k), &Step { cond: cond.into(), to: to.into(), ..Default::default() }).unwrap();
            assert_eq!((c.trans[k].label.as_str(), c.path(c.trans[k].to).as_str()), (l, t), "{cond}");
        }
        for (cond, to, m) in [("u", "Z", "no state 'Z'"), ("u", "", "no destination"), ("(u", "D", "do not match")] {
            assert!(c.set_step(b, None, &Step { cond: cond.into(), to: to.into(), ..Default::default() }).is_err_and(|e| e.msg.contains(m)));
        }
        for (t, m) in [("option table\njunction J", "holds states only"), ("option table\nstate A\nend\nstate B\nend\nA -> B /x", "no transition actions"), ("option truth\nstate A\nend", "one truth table"), ("option truth\ntable y = f(u)\n | actions : 1\n | 1 : y = u;\nend", "no arguments")] {
            assert!(Chart::parse(t).is_err_and(|e| e.msg.contains(m)), "{t}");
        }
        let c = Chart::parse(TRUTH).unwrap();
        assert_eq!((c.states.len(), c.clone().bare().states.len(), form(&c.to_text()), form("input u")), (2, 1, Form::Truth, Form::Diagram));
        let r = Rules::read(&c.states[0].code);
        assert_eq!((r.conds.clone(), r.picks.len(), Rules::read(&r.code())), (vec![("u > 0".into(), vec!['T', '-'])], 2, r));
    }
}
