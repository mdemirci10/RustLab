//! Signal lines: where they run and how they are pulled.
use eframe::egui::{pos2, vec2, Pos2, Rect, Vec2};
use rustlab_core::sim::{Block, Line, System, Wire};

fn p2(p: (f64, f64)) -> Pos2 {
    pos2(p.0 as f32, p.1 as f32)
}
fn rect(p: [f64; 4]) -> Rect {
    Rect::from_min_max(pos2(p[0] as f32, p[1] as f32), pos2(p[2] as f32, p[3] as f32))
}
/// Which way a line leaves a port on the edge of its block.
pub fn facing(b: &Block, p: Pos2) -> Vec2 {
    let r = rect(b.pos);
    let d = [(p.x - r.min.x, vec2(-1.0, 0.0)), (r.max.x - p.x, vec2(1.0, 0.0)), (p.y - r.min.y, vec2(0.0, -1.0)), (r.max.y - p.y, vec2(0.0, 1.0))];
    d.into_iter().min_by(|a, b| a.0.abs().total_cmp(&b.0.abs())).unwrap().1
}
/// Corners of a line made of level and upright pieces.
pub fn route(a: Pos2, da: Vec2, b: Pos2, db: Vec2, below: f32, shift: f32) -> Vec<Pos2> {
    const S: f32 = 14.0;
    let (a1, b1) = (a + da * S, b + db * S);
    let mut v = vec![a];
    let level = |d: Vec2| d.y == 0.0;
    if level(da) && level(db) {
        let ahead = (b1.x - a1.x) * da.x;
        if da.x == -db.x && ahead >= -S {
            if (a.y - b.y).abs() > 0.5 {
                let (lo, hi) = (a.x.min(b.x) + 5.0, a.x.max(b.x) - 5.0);
                let x = ((a.x + b.x) / 2.0 + shift).clamp(lo.min(hi), hi.max(lo));
                v.extend([pos2(x, a.y), pos2(x, b.y)]);
            }
        } else if da.x == db.x {
            // Both ports on the same side: go around whichever sticks out.
            let x = if da.x > 0.0 { a1.x.max(b1.x) } else { a1.x.min(b1.x) } + shift;
            v.extend([pos2(x, a.y), pos2(x, b.y)]);
        } else {
            v.extend([a1, pos2(a1.x, below), pos2(b1.x, below), b1]);
        }
    } else if level(da) {
        // Into the top or bottom of a block.
        if (b.x - a.x) * da.x > 4.0 && (a.y - b.y) * db.y > 4.0 {
            v.push(pos2(b.x, a.y));
        } else {
            let y = if db.y > 0.0 { below.max(b1.y) } else { b1.y.min(a.y - S) };
            v.extend([a1, pos2(a1.x, y), pos2(b.x, y)]);
        }
    } else if level(db) {
        if (a.x - b.x) * db.x > 4.0 && (b.y - a.y) * da.y > 4.0 {
            v.push(pos2(a.x, b.y));
        } else {
            v.extend([a1, pos2(b1.x, a1.y), b1]);
        }
    } else if da.y == db.y {
        let y = if da.y > 0.0 { a1.y.max(b1.y) } else { a1.y.min(b1.y) };
        v.extend([pos2(a.x, y), pos2(b.x, y)]);
    } else if (b1.y - a1.y) * da.y >= -S {
        let y = (a.y + b.y) / 2.0;
        v.extend([pos2(a.x, y), pos2(b.x, y)]);
    } else {
        // The ports face away from each other: pass between the blocks, or beside both.
        let x = if (a.x - b.x).abs() > 80.0 { (a.x + b.x) / 2.0 } else { a.x.max(b.x) + 40.0 } + shift;
        v.extend([a1, pos2(x, a1.y), pos2(x, b1.y), b1]);
    }
    v.push(b);
    v.dedup();
    v
}
/// Where two lines that start together part.
pub fn fork(a: &[Pos2], b: &[Pos2]) -> Option<Pos2> {
    let mut at = *a.first()?;
    if b.first() != Some(&at) {
        return None;
    }
    let (mut i, mut j) = (1, 1);
    while i < a.len() && j < b.len() {
        let (u, v) = (a[i] - at, b[j] - at);
        if u.length() < 0.1 {
            i += 1;
        } else if v.length() < 0.1 {
            j += 1;
        } else if u.normalized().dot(v.normalized()) < 0.999 {
            return (at != a[0]).then_some(at);
        } else {
            at += u.normalized() * u.length().min(v.length());
        }
    }
    (at != a[0] && (i < a.len() || j < b.len())).then_some(at)
}
pub fn distance(p: Pos2, v: &[Pos2]) -> f32 {
    v.windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let t = if d.length_sq() > 0.0 { ((p - w[0]).dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (w[0] + d * t).distance(p)
        })
        .fold(f32::INFINITY, f32::min)
}
pub fn path_of(s: &System, l: &Line) -> Option<Vec<Pos2>> {
    let (f, t) = (s.blocks.get(&l.from.0)?, s.blocks.get(&l.to.0)?);
    let (a, b) = (p2(f.out_at(l.from.1)), p2(t.in_at(l.to.1)));
    let (rf, rt) = (rect(f.pos), rect(t.pos));
    // Return lines pass under both blocks, each input a little lower.
    let lane = 7.0 * l.to.1 as f32;
    let n = t.ports().0 as f32;
    let shift = (l.to.1 as f32 - (n - 1.0) / 2.0) * if a.y > b.y { 7.0 } else { -7.0 };
    let (da, db) = (facing(f, a), facing(t, b));
    if let Some(r) = s.routes.get(&l.to).filter(|r| !r.is_empty()) {
        return Some(laid(a, da, b, db, r));
    }
    Some(around(s, [l.from.0, l.to.0], (a, da), (b, db), rf.max.y.max(rt.max.y) + 32.0 + lane, lane, shift))
}
/// Where a physical line runs.
pub fn path_of_wire(s: &System, w: &Wire) -> Option<Vec<Pos2>> {
    let (f, t) = (s.blocks.get(&w.a.0)?, s.blocks.get(&w.b.0)?);
    let (a, b) = (p2(f.conn_at(w.a.1, w.a.2)), p2(t.conn_at(w.b.1, w.b.2)));
    if let Some(r) = s.bends.get(&(w.a, w.b)).filter(|r| !r.is_empty()) {
        return Some(laid(a, facing(f, a), b, facing(t, b), r));
    }
    let below = (f.pos[3].max(t.pos[3])) as f32 + 32.0;
    Some(around(s, [w.a.0, w.b.0], (a, facing(f, a)), (b, facing(t, b)), below, 0.0, 0.0))
}
/// A path between two ports that keeps clear of the other blocks if it can.
fn around(s: &System, own: [u32; 2], (a, da): (Pos2, Vec2), (b, db): (Pos2, Vec2), mut below: f32, lane: f32, shift: f32) -> Vec<Pos2> {
    let first = route(a, da, b, db, below, shift);
    // Blocks in the way, other than the two being connected.
    let hits = |v: &[Pos2]| -> Option<Rect> {
        let others = s.blocks.iter().filter(|b| !own.contains(b.0)).map(|b| rect(b.1.pos));
        others.filter(|r| v.windows(2).any(|w| Rect::from_two_pos(w[0], w[1]).intersects(r.expand(4.0)))).reduce(|a, b| a.union(b))
    };
    let mut v = first.clone();
    let mut above = a.y.min(b.y);
    for i in 0..10 {
        let Some(r) = hits(&v) else { return v };
        // Go under what is in the way, or over it when that fails.
        let y = if i < 5 {
            below = below.max(r.max.y + 24.0 + lane);
            below
        } else {
            above = above.min(r.min.y - 14.0 - lane);
            above
        };
        let below = y;
        v = if da.y == 0.0 && db == -da && (b.x - a.x) * da.x > 40.0 {
            let (x, y) = (a.x + da.x * (14.0 + lane), b.x + db.x * (14.0 + lane));
            vec![a, pos2(x, a.y), pos2(x, below), pos2(y, below), pos2(y, b.y), b]
        } else {
            route(a, da, b, db, below, shift)
        };
    }
    first
}

/// A line through corners placed by hand. When a block has moved, the first and last corner follow it.
fn laid(a: Pos2, da: Vec2, b: Pos2, db: Vec2, r: &[[f64; 2]]) -> Vec<Pos2> {
    let mut c: Vec<Pos2> = r.iter().map(|q| pos2(q[0] as f32, q[1] as f32)).collect();
    if let Some(q) = c.first_mut() {
        if da.y == 0.0 { q.y = a.y } else { q.x = a.x }
    }
    if let Some(q) = c.last_mut() {
        if db.y == 0.0 { q.y = b.y } else { q.x = b.x }
    }
    c.push(b);
    let mut v = vec![a];
    for q in c {
        let p = v[v.len() - 1];
        if (p.x - q.x).abs() > 0.5 && (p.y - q.y).abs() > 0.5 {
            v.push(pos2(q.x, p.y));
        }
        v.push(q);
    }
    v
}
/// Leave out points that are not corners.
pub fn corners_of(v: &[Pos2]) -> Vec<Pos2> {
    let mut o: Vec<Pos2> = vec![];
    for q in v {
        if o.last().is_some_and(|p| p.distance(*q) < 0.5) {
            continue;
        }
        while let [.., a, b] = o[..] {
            if (a.x - b.x).abs() < 0.5 && (b.x - q.x).abs() < 0.5 || (a.y - b.y).abs() < 0.5 && (b.y - q.y).abs() < 0.5 { o.pop() } else { break };
        }
        o.push(*q);
    }
    o
}
/// The piece of a line nearest to a point.
pub fn piece(v: &[Pos2], p: Pos2) -> usize {
    (0..v.len().saturating_sub(1)).min_by(|a, b| distance(p, &v[*a..*a + 2]).total_cmp(&distance(p, &v[*b..*b + 2]))).unwrap_or(0)
}
/// Move piece `i` of a line sideways to `to`; the ends stay at their ports.
pub fn pull(v: &[Pos2], i: usize, to: Pos2) -> Vec<Pos2> {
    let (mut v, mut i) = (v.to_vec(), i);
    if i + 1 >= v.len() {
        return v;
    }
    let stub = |a: Pos2, b: Pos2| a + (b - a).normalized() * ((b - a).length() / 3.0).min(12.0);
    let upright = (v[i].x - v[i + 1].x).abs() < 0.5;
    let (a, b) = (v[i], v[i + 1]);
    if i + 2 == v.len() {
        let q = stub(b, a);
        v.splice(i + 1..i + 1, [q, q]);
    }
    if i == 0 {
        let q = stub(a, b);
        v.splice(1..1, [q, q]);
        i = 2;
    }
    for q in &mut v[i..i + 2] {
        if upright { q.x = to.x } else { q.y = to.y }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_are_level_or_upright() {
        let dirs = [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)];
        for da in dirs {
            for db in dirs {
                for b in [pos2(100.0, 0.0), pos2(100.0, 60.0), pos2(-80.0, 10.0), pos2(5.0, -70.0), pos2(0.0, 40.0)] {
                    let v = route(Pos2::ZERO, da, b, db, 90.0, 3.0);
                    assert_eq!((v[0], v[v.len() - 1]), (Pos2::ZERO, b));
                    assert!(v.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "{da:?} {db:?} {b:?}: {v:?}");
                }
            }
        }
    }
    #[test]
    fn upright_ports_that_face_away() {
        let (up, down) = (vec2(0.0, -1.0), vec2(0.0, 1.0));
        let v = route(pos2(100.0, 50.0), up, pos2(95.0, 200.0), down, 300.0, 0.0);
        assert!(v[1].y < 50.0 && v[v.len() - 2].y > 200.0 && v[2].x > 120.0, "{v:?}");
        let v = route(pos2(100.0, 50.0), down, pos2(95.0, 200.0), up, 300.0, 0.0);
        assert_eq!(v, [pos2(100.0, 50.0), pos2(100.0, 125.0), pos2(95.0, 125.0), pos2(95.0, 200.0)]);
    }
    #[test]
    fn forks() {
        let p = |v: &[(f32, f32)]| v.iter().map(|q| pos2(q.0, q.1)).collect::<Vec<_>>();
        let a = p(&[(0.0, 0.0), (50.0, 0.0)]);
        assert_eq!(fork(&a, &p(&[(0.0, 0.0), (20.0, 0.0), (20.0, 30.0)])), Some(pos2(20.0, 0.0)));
        assert_eq!(fork(&a, &p(&[(0.0, 0.0), (0.0, 30.0)])), None);
        assert_eq!(fork(&a, &p(&[(1.0, 0.0), (9.0, 0.0)])), None);
    }
    #[test]
    fn pulling_keeps_the_ends() {
        let straight = [pos2(0.0, 0.0), pos2(90.0, 0.0)];
        let v = corners_of(&pull(&straight, 0, pos2(40.0, 30.0)));
        assert_eq!(v, [pos2(0.0, 0.0), pos2(12.0, 0.0), pos2(12.0, 30.0), pos2(78.0, 30.0), pos2(78.0, 0.0), pos2(90.0, 0.0)]);
        // Pulling it back leaves no corners.
        assert_eq!(corners_of(&pull(&v, 2, pos2(40.0, 0.0))), straight);
        let bent = [pos2(0.0, 0.0), pos2(40.0, 0.0), pos2(40.0, 50.0), pos2(90.0, 50.0)];
        assert_eq!(piece(&bent, pos2(43.0, 20.0)), 1);
        assert_eq!(pull(&bent, 1, pos2(60.0, 9.0))[1..3], [pos2(60.0, 0.0), pos2(60.0, 50.0)]);
        // Corners follow blocks that move, and lines stay level or upright.
        let r = [[40.0, 0.0], [40.0, 50.0]];
        for (a, b) in [(pos2(0.0, 5.0), pos2(90.0, 70.0)), (pos2(0.0, 0.0), pos2(90.0, 50.0))] {
            for db in [vec2(-1.0, 0.0), vec2(0.0, -1.0)] {
                let v = laid(a, vec2(1.0, 0.0), b, db, &r);
                assert_eq!((v[0], v[v.len() - 1]), (a, b));
                assert!(v.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "{v:?}");
            }
        }
        assert_eq!(laid(pos2(0.0, 5.0), vec2(1.0, 0.0), pos2(90.0, 70.0), vec2(-1.0, 0.0), &r).len(), 4);
    }
}
