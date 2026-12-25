//! Small backtracking regular-expression engine covering MATLAB's syntax:
//! classes, groups (plain, named, non-capturing), alternation, lazy/greedy/possessive
//! quantifiers, anchors, look-around and back-references.
use crate::value::{err, R};

enum Node {
    Char(char),
    Any,
    Set(Vec<Item>, bool),
    Start,
    End,
    WordB(bool),
    WordStart,
    WordEnd,
    Group(Box<Node>, Option<usize>),
    Look(Box<Node>, bool, bool),
    Back(usize),
    Repeat(Box<Node>, usize, usize, bool),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
}
#[derive(Clone)]
enum Item {
    Range(char, char),
    Class(char),
}

pub struct Regex {
    root: Node,
    pub ngroups: usize,
    pub names: Vec<(String, usize)>,
    icase: bool,
}
pub type Caps = Vec<Option<(usize, usize)>>;

fn class(k: char, c: char) -> bool {
    match k {
        'd' => c.is_ascii_digit(),
        'D' => !c.is_ascii_digit(),
        'w' => c.is_alphanumeric() || c == '_',
        'W' => !(c.is_alphanumeric() || c == '_'),
        's' => c.is_whitespace(),
        'S' => !c.is_whitespace(),
        _ => false,
    }
}

struct P {
    c: Vec<char>,
    i: usize,
    n: usize,
    names: Vec<(String, usize)>,
}
impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn alt(&mut self) -> R<Node> {
        let mut v = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.i += 1;
            v.push(self.seq()?);
        }
        Ok(if v.len() == 1 { v.pop().unwrap() } else { Node::Alt(v) })
    }
    fn seq(&mut self) -> R<Node> {
        let mut v = vec![];
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let a = self.atom()?;
            v.push(self.quant(a)?);
        }
        Ok(Node::Seq(v))
    }
    fn quant(&mut self, a: Node) -> R<Node> {
        let (lo, hi) = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let s: String = self.c[self.i + 1..].iter().take_while(|c| **c != '}').collect();
                let mut it = s.splitn(2, ',');
                let Some(Ok(lo)) = it.next().map(|x| x.trim().parse::<usize>()) else { return Ok(a) };
                let hi = match it.next() {
                    None => lo,
                    Some(x) if x.trim().is_empty() => usize::MAX,
                    Some(x) => x.trim().parse().unwrap_or(usize::MAX),
                };
                self.i += s.chars().count() + 1;
                (lo, hi)
            }
            _ => return Ok(a),
        };
        self.i += 1;
        let mut greedy = true;
        match self.peek() {
            Some('?') => {
                greedy = false;
                self.i += 1;
            }
            Some('+') => self.i += 1,
            _ => {}
        }
        Ok(Node::Repeat(Box::new(a), lo, hi, greedy))
    }
    fn escape(&mut self) -> R<Result<char, char>> {
        let Some(c) = self.peek() else { return err("Regular expression ends with a backslash.") };
        self.i += 1;
        Ok(match c {
            'd' | 'D' | 'w' | 'W' | 's' | 'S' => Err(c),
            'n' => Ok('\n'),
            't' => Ok('\t'),
            'r' => Ok('\r'),
            'f' => Ok('\x0c'),
            'v' => Ok('\x0b'),
            'a' => Ok('\x07'),
            'x' => {
                let h: String = self.c[self.i..].iter().take_while(|x| x.is_ascii_hexdigit()).take(2).collect();
                self.i += h.len();
                Ok(u32::from_str_radix(&h, 16).ok().and_then(char::from_u32).unwrap_or('x'))
            }
            c => Ok(c),
        })
    }
    fn atom(&mut self) -> R<Node> {
        let c = self.peek().unwrap();
        self.i += 1;
        Ok(match c {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '\\' => match self.peek() {
                Some('b') => {
                    self.i += 1;
                    Node::WordB(true)
                }
                Some('B') => {
                    self.i += 1;
                    Node::WordB(false)
                }
                Some('<') => {
                    self.i += 1;
                    Node::WordStart
                }
                Some('>') => {
                    self.i += 1;
                    Node::WordEnd
                }
                Some(d) if d.is_ascii_digit() && d != '0' => {
                    self.i += 1;
                    Node::Back(d as usize - '0' as usize)
                }
                _ => match self.escape()? {
                    Ok(c) => Node::Char(c),
                    Err(k) => Node::Set(vec![Item::Class(k)], false),
                },
            },
            '[' => {
                let neg = self.peek() == Some('^');
                if neg {
                    self.i += 1;
                }
                let mut items = vec![];
                let mut first = true;
                loop {
                    let Some(c) = self.peek() else { return err("Regular expression has an unterminated character set.") };
                    self.i += 1;
                    if c == ']' && !first {
                        break;
                    }
                    first = false;
                    let lo = if c == '\\' {
                        match self.escape()? {
                            Ok(c) => c,
                            Err(k) => {
                                items.push(Item::Class(k));
                                continue;
                            }
                        }
                    } else {
                        c
                    };
                    if self.peek() == Some('-') && self.c.get(self.i + 1).is_some_and(|x| *x != ']') {
                        self.i += 1;
                        let mut hi = self.peek().unwrap();
                        self.i += 1;
                        if hi == '\\' {
                            hi = self.escape()?.unwrap_or('-');
                        }
                        items.push(Item::Range(lo, hi));
                    } else {
                        items.push(Item::Range(lo, lo));
                    }
                }
                Node::Set(items, neg)
            }
            '(' => {
                let mut cap = None;
                let mut look = None;
                if self.peek() == Some('?') {
                    let rest: String = self.c[self.i..].iter().take(3).collect();
                    let (n, l) = if rest.starts_with("?:") || rest.starts_with("?>") {
                        (2, None)
                    } else if rest.starts_with("?=") {
                        (2, Some((true, true)))
                    } else if rest.starts_with("?!") {
                        (2, Some((true, false)))
                    } else if rest.starts_with("?<=") {
                        (3, Some((false, true)))
                    } else if rest.starts_with("?<!") {
                        (3, Some((false, false)))
                    } else if rest.starts_with("?<") {
                        let name: String = self.c[self.i + 2..].iter().take_while(|c| **c != '>').collect();
                        self.n += 1;
                        cap = Some(self.n);
                        let l = name.chars().count();
                        self.names.push((name, self.n));
                        (3 + l, None)
                    } else {
                        return err("Unsupported group in regular expression.");
                    };
                    self.i += n;
                    look = l;
                } else {
                    self.n += 1;
                    cap = Some(self.n);
                }
                let a = self.alt()?;
                if self.peek() != Some(')') {
                    return err("Regular expression has unbalanced parentheses.");
                }
                self.i += 1;
                match look {
                    Some((ahead, pos)) => Node::Look(Box::new(a), ahead, pos),
                    None => Node::Group(Box::new(a), cap),
                }
            }
            c => Node::Char(c),
        })
    }
}

type K<'a> = &'a mut dyn FnMut(usize, &mut Caps) -> bool;

impl Regex {
    pub fn new(p: &str, icase: bool) -> R<Regex> {
        let (p, icase) = match p.strip_prefix("(?i)") {
            Some(r) => (r, true),
            None => (p, icase),
        };
        let mut s = P { c: p.chars().collect(), i: 0, n: 0, names: vec![] };
        let root = s.alt()?;
        if s.i < s.c.len() {
            return err("Regular expression has unbalanced parentheses.");
        }
        Ok(Regex { root, ngroups: s.n, names: s.names, icase })
    }
    fn same(&self, a: char, b: char) -> bool {
        a == b || (self.icase && a.to_lowercase().eq(b.to_lowercase()))
    }
    fn m(&self, n: &Node, t: &[char], i: usize, caps: &mut Caps, k: K) -> bool {
        let word = |j: usize| t.get(j).is_some_and(|c| class('w', *c));
        let before = i > 0 && word(i - 1);
        match n {
            Node::Char(c) => i < t.len() && self.same(t[i], *c) && k(i + 1, caps),
            Node::Any => i < t.len() && k(i + 1, caps),
            Node::Set(items, neg) => {
                if i >= t.len() {
                    return false;
                }
                let hit = |c: char| {
                    items.iter().any(|x| match x {
                        Item::Range(a, b) => *a <= c && c <= *b,
                        Item::Class(q) => class(*q, c),
                    })
                };
                let c = t[i];
                let h = hit(c) || (self.icase && (c.to_lowercase().any(hit) || c.to_uppercase().any(hit)));
                h != *neg && k(i + 1, caps)
            }
            Node::Start => i == 0 && k(i, caps),
            Node::End => i == t.len() && k(i, caps),
            Node::WordB(w) => ((before != word(i)) == *w) && k(i, caps),
            Node::WordStart => !before && word(i) && k(i, caps),
            Node::WordEnd => before && !word(i) && k(i, caps),
            Node::Group(a, None) => self.m(a, t, i, caps, k),
            Node::Group(a, Some(g)) => {
                let old = caps[*g];
                let r = self.m(a, t, i, caps, &mut |j, c| {
                    let prev = c[*g];
                    c[*g] = Some((i, j));
                    k(j, c) || {
                        c[*g] = prev;
                        false
                    }
                });
                if !r {
                    caps[*g] = old;
                }
                r
            }
            Node::Look(a, ahead, pos) => {
                let mut c2 = caps.clone();
                let hit = if *ahead {
                    self.m(a, t, i, &mut c2, &mut |_, _| true)
                } else {
                    (0..=i).rev().any(|s| self.m(a, t, s, &mut c2, &mut |e, _| e == i))
                };
                if hit != *pos {
                    return false;
                }
                if hit {
                    *caps = c2;
                }
                k(i, caps)
            }
            Node::Back(g) => match caps.get(*g).copied().flatten() {
                Some((a, b)) => {
                    let l = b - a;
                    i + l <= t.len() && (0..l).all(|x| self.same(t[a + x], t[i + x])) && k(i + l, caps)
                }
                None => k(i, caps),
            },
            Node::Seq(v) => self.seq(v, t, i, caps, k),
            Node::Alt(v) => v.iter().any(|a| self.m(a, t, i, caps, k)),
            Node::Repeat(a, lo, hi, greedy) => {
                // Single-character bodies are iterated to keep recursion shallow.
                if matches!(**a, Node::Char(_) | Node::Any | Node::Set(..)) {
                    let step = |j: usize| self.m(a, t, j, &mut vec![], &mut |_, _| true);
                    let mut n = 0;
                    if *greedy {
                        while n < *hi && step(i + n) {
                            n += 1;
                        }
                        while n >= *lo {
                            if k(i + n, caps) {
                                return true;
                            }
                            if n == 0 {
                                break;
                            }
                            n -= 1;
                        }
                        return false;
                    }
                    loop {
                        if n >= *lo && k(i + n, caps) {
                            return true;
                        }
                        if n >= *hi || !step(i + n) {
                            return false;
                        }
                        n += 1;
                    }
                }
                self.rep(a, *lo, *hi, *greedy, 0, t, i, caps, k)
            }
        }
    }
    fn seq(&self, v: &[Node], t: &[char], i: usize, caps: &mut Caps, k: K) -> bool {
        match v.split_first() {
            None => k(i, caps),
            Some((a, rest)) => self.m(a, t, i, caps, &mut |j, c| self.seq(rest, t, j, c, k)),
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn rep(&self, a: &Node, lo: usize, hi: usize, greedy: bool, n: usize, t: &[char], i: usize, caps: &mut Caps, k: K) -> bool {
        if n >= lo && !greedy && k(i, caps) {
            return true;
        }
        if n < hi && self.m(a, t, i, caps, &mut |j, c| (j != i || n < lo) && self.rep(a, lo, hi, greedy, n + 1, t, j, c, k)) {
            return true;
        }
        n >= lo && greedy && k(i, caps)
    }
    /// First match at or after `from`; element 0 is the whole match.
    pub fn find(&self, t: &[char], from: usize) -> Option<Caps> {
        for s in from..=t.len() {
            let mut caps: Caps = vec![None; self.ngroups + 1];
            let mut end = 0;
            let mut got = vec![];
            if self.m(&self.root, t, s, &mut caps, &mut |e, c| {
                end = e;
                got = c.clone();
                true
            }) {
                got[0] = Some((s, end));
                return Some(got);
            }
        }
        None
    }
    pub fn find_all(&self, t: &[char], once: bool) -> Vec<Caps> {
        let mut v = vec![];
        let mut p = 0;
        while let Some(c) = self.find(t, p) {
            let (s, e) = c[0].unwrap();
            p = if e == s { e + 1 } else { e };
            // Empty matches are ignored, as MATLAB does by default.
            if e > s {
                v.push(c);
                if once {
                    break;
                }
            }
            if p > t.len() {
                break;
            }
        }
        v
    }
}
