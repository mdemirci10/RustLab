//! Physical ports and the lines between them, as the editor and commands see them.
use super::super::{plain_name, Block, Model, System};
use super::{part, Dom};
use crate::value::{err, R};
use std::collections::BTreeSet;

/// Block, whether the port is on its right side, and the number there from 0.
pub type Pin = (u32, bool, usize);
/// A line between two physical ports. It has no direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wire {
    pub a: Pin,
    pub b: Pin,
}
impl Wire {
    pub fn has(&self, p: Pin) -> bool {
        self.a == p || self.b == p
    }
}
/// `LConn1`, `RConn2`: the side and the number from 0.
pub fn port_name(s: &str) -> Option<(bool, usize)> {
    let l = s.trim().to_ascii_lowercase();
    let (right, n) = l.strip_prefix("lconn").map(|n| (false, n)).or_else(|| l.strip_prefix("rconn").map(|n| (true, n)))?;
    n.parse::<usize>().ok().filter(|n| *n > 0).map(|n| (right, n - 1))
}
pub fn port_text(right: bool, n: usize) -> String {
    format!("{}Conn{}", if right { 'R' } else { 'L' }, n + 1)
}

impl Block {
    /// Numbers of physical ports on the left and right.
    pub fn conns(&self) -> (usize, usize) {
        if let Some(p) = part(&self.kind) {
            return (p.left.len(), p.right.len());
        }
        match &self.sub {
            Some(s) => (s.sided(false).len(), s.sided(true).len()),
            None => self.given_conns.unwrap_or((0, 0)),
        }
    }
    /// Label, kind and direction of a port, as far as the block itself tells.
    pub fn conn(&self, right: bool, n: usize) -> Option<(String, Dom, bool)> {
        if let Some(p) = part(&self.kind) {
            return if right { p.right } else { p.left }.get(n).map(|p| (p.label.to_string(), p.dom, p.out));
        }
        if let Some(s) = &self.sub {
            return s.sided(right).get(n).map(|i| (plain_name(&s.blocks[i].name), Dom::Any, false));
        }
        let (l, r) = self.conns();
        (n < if right { r } else { l }).then(|| (String::new(), Dom::Any, false))
    }
    /// Where a line meets a physical port.
    pub fn conn_at(&self, right: bool, n: usize) -> (f64, f64) {
        let (w, h) = self.half();
        if self.conns() == (1, 0) && (self.kind.ends_with("Reference") || self.kind.starts_with("AbsoluteReference")) {
            return self.turned(0.0, -h);
        }
        // They come below the signals on the same side.
        let ((i, o), (l, r)) = (self.ports(), self.conns());
        let (before, all) = if right { (o, o + r) } else { (i, i + l) };
        self.turned(if right { w } else { -w }, -h + 2.0 * h * (2 * (before + n) + 1) as f64 / (2 * all.max(1)) as f64)
    }
}
impl System {
    /// Connection Port blocks for one side of the subsystem, in order.
    pub fn sided(&self, right: bool) -> Vec<u32> {
        self.numbered("PMIOPort").into_iter().filter(|i| (self.blocks[i].get("Side") == "Right") == right).collect()
    }
    fn check(&self, p: Pin) -> R<()> {
        match self.blocks.get(&p.0) {
            None => err("The block does not exist."),
            Some(b) if b.conn(p.1, p.2).is_none() => err(format!("Block '{}' has no physical port {}.", b.name, port_text(p.1, p.2))),
            _ => Ok(()),
        }
    }
    /// Everything a port is joined to, itself included.
    pub fn joined(&self, p: Pin) -> BTreeSet<Pin> {
        let (mut seen, mut work) = (BTreeSet::from([p]), vec![p]);
        while let Some(p) = work.pop() {
            for w in self.wires.iter().filter(|w| w.has(p)) {
                let q = if w.a == p { w.b } else { w.a };
                if seen.insert(q) {
                    work.push(q);
                }
            }
        }
        seen
    }
    /// Corners on the way from one port to another along physical lines, if any were laid by hand.
    pub(crate) fn way(&self, from: Pin, to: Pin) -> Vec<[f64; 2]> {
        let (mut back, mut work, mut i) = (std::collections::BTreeMap::from([(from, from)]), vec![from], 0);
        while i < work.len() {
            let p = work[i];
            for w in self.wires.iter().filter(|w| w.has(p)) {
                let q = if w.a == p { w.b } else { w.a };
                if !back.contains_key(&q) {
                    back.insert(q, p);
                    work.push(q);
                }
            }
            i += 1;
        }
        let (mut v, mut q, mut laid) = (vec![], to, false);
        while let Some(p) = back.get(&q).copied().filter(|p| *p != q) {
            if let Some(r) = self.bends.get(&(p, q)) {
                v.extend(r.iter().rev());
                laid = true;
            } else if let Some(r) = self.bends.get(&(q, p)) {
                v.extend(r);
                laid = true;
            }
            if let (true, Some(b)) = (p != from, self.blocks.get(&p.0)) {
                let (x, y) = b.conn_at(p.1, p.2);
                v.push([x, y]);
            }
            q = p;
        }
        v.reverse();
        if laid { v } else { vec![] }
    }
    /// What a port deals in, followed along its lines and into subsystems.
    pub fn domain(&self, p: Pin) -> Dom {
        for q in self.joined(p) {
            let Some(b) = self.blocks.get(&q.0) else { continue };
            let d = match &b.sub {
                Some(s) if part(&b.kind).is_none() => s.sided(q.1).get(q.2).map_or(Dom::Any, |i| s.domain((*i, true, 0))),
                _ => b.conn(q.1, q.2).map_or(Dom::Any, |c| c.1),
            };
            if d != Dom::Any {
                return d;
            }
        }
        Dom::Any
    }
    /// Whether two physical ports can be joined.
    pub fn may_join(&self, w: Wire) -> R<()> {
        self.check(w.a)?;
        self.check(w.b)?;
        if w.a == w.b {
            return err("A port cannot be connected to itself.");
        }
        let (a, b) = (self.domain(w.a), self.domain(w.b));
        if a != b && a != Dom::Any && b != Dom::Any {
            return err(format!("Ports of different kinds cannot be connected: '{}' ({}) and '{}' ({}).", self.blocks[&w.a.0].name, a.name(), self.blocks[&w.b.0].name, b.name()));
        }
        if (a == Dom::Link || b == Dom::Link) && !self.joined(w.a).contains(&w.b) && self.joined(w.a).len() + self.joined(w.b).len() > 2 {
            return err("A two-way connection joins only two blocks.");
        }
        if a == Dom::Signal && b == Dom::Signal {
            let gives = |p: Pin| self.joined(p).iter().any(|q| self.blocks.get(&q.0).and_then(|b| b.conn(q.1, q.2)).is_some_and(|c| c.2));
            if !self.joined(w.a).contains(&w.b) && gives(w.a) && gives(w.b) {
                return err("Two outputs of physical signals cannot be connected.");
            }
        }
        Ok(())
    }
    /// Join two physical ports.
    pub fn join(&mut self, w: Wire) -> R<()> {
        self.may_join(w)?;
        if !self.wires.iter().any(|x| x.has(w.a) && x.has(w.b)) {
            self.wires.push(w);
        }
        Ok(())
    }
    /// Drop physical lines whose ports no longer exist.
    pub(crate) fn tidy_wires(&mut self) {
        let b = &self.blocks;
        self.wires.retain(|w| [w.a, w.b].iter().all(|p| b.get(&p.0).is_some_and(|b| b.conn(p.1, p.2).is_some())));
    }
    /// Lines cut when `ids` move into the subsystem `s`: gives it ports, and returns
    /// what stays outside, with block 0 standing for the subsystem.
    pub(crate) fn cut(&mut self, ids: &[u32], s: &mut System, frame: [f64; 4]) -> Vec<Wire> {
        let mut outer = vec![];
        let mut ports: Vec<(BTreeSet<Pin>, (bool, usize))> = vec![];
        let inside = |p: Pin| ids.contains(&p.0);
        let all = std::mem::take(&mut self.wires);
        s.wires = all.iter().filter(|w| inside(w.a) && inside(w.b)).copied().collect();
        s.bends = self.bends.iter().filter(|b| inside(b.0 .0) && inside(b.0 .1)).map(|(k, v)| (*k, v.clone())).collect();
        for w in all {
            let (i, o) = match (inside(w.a), inside(w.b)) {
                (true, true) => continue,
                (false, false) => {
                    outer.push(w);
                    continue;
                }
                (true, false) => (w.a, w.b),
                (false, true) => (w.b, w.a),
            };
            // Lines to the same point share a port.
            let same = s.joined(i);
            let at = ports.iter().find(|p| p.0.contains(&i)).map(|p| p.1);
            let at = at.unwrap_or_else(|| {
                let (x, y) = s.blocks[&i.0].conn_at(i.1, i.2);
                let right = x > (frame[0] + frame[2]) / 2.0;
                let mut p = Block::new(super::super::spec("PMIOPort").unwrap());
                p.move_to(if right { frame[2] + 60.0 } else { frame[0] - 90.0 }, y - 7.0);
                p.set("Side", if right { "Right" } else { "Left" });
                p.flip = right;
                let id = s.add(p);
                s.wires.push(Wire { a: (id, true, 0), b: i });
                let at = (right, s.sided(right).len() - 1);
                ports.push((same, at));
                at
            });
            outer.push(Wire { a: (0, at.0, at.1), b: o });
        }
        outer
    }
}
impl Model {
    /// What a port deals in, also when only the surroundings of the subsystem tell.
    pub fn domain(&self, at: &[u32], p: Pin) -> Dom {
        let Some(s) = self.system(at) else { return Dom::Any };
        let d = s.domain(p);
        let Some((me, up)) = at.split_last() else { return d };
        if d != Dom::Any {
            return d;
        }
        for q in s.joined(p) {
            for right in [false, true] {
                if let Some(n) = s.sided(right).iter().position(|i| *i == q.0) {
                    let d = self.domain(up, (*me, right, n));
                    if d != Dom::Any {
                        return d;
                    }
                }
            }
        }
        Dom::Any
    }
}
