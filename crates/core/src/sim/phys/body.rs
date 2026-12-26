//! Rigid bodies in space. The frames of a mechanism that are fixed to each other form a link;
//! joints lead from link to link, starting at the world. A joint that closes a loop leads to a
//! link without mass, which is then held to the link that is there already. The accelerations and
//! the holding forces are unknowns of laws, next to the other laws of the network.
use super::net::Net;
use super::parts::{dims, Found, Point};
use crate::value::{err_id, R};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type V3 = [f64; 3];
/// Columns are the axes of a frame.
pub type M3 = [V3; 3];
const UNIT: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f64) -> V3 {
    a.map(|v| v * k)
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// A vector given along the axes of `m`.
fn turn(m: &M3, v: V3) -> V3 {
    add(add(mul(m[0], v[0]), mul(m[1], v[1])), mul(m[2], v[2]))
}
fn back(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
fn chain(a: &M3, b: &M3) -> M3 {
    b.map(|c| turn(a, c))
}
fn flip(m: &M3) -> M3 {
    std::array::from_fn(|i| std::array::from_fn(|j| m[j][i]))
}
/// Rotation about a unit vector.
fn about(e: V3, a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    UNIT.map(|x| add(add(mul(x, c), mul(cross(e, x), s)), mul(e, dot(e, x) * (1.0 - c))))
}
fn quat(q: [f64; 4]) -> M3 {
    let n = q.iter().map(|v| v * v).sum::<f64>().max(1e-300);
    let [w, x, y, z] = q.map(|v| v / n.sqrt());
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)], [2.0 * (x * y - w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + w * x)], [2.0 * (x * z + w * y), 2.0 * (y * z - w * x), 1.0 - 2.0 * (x * x + y * y)]]
}
/// Position and axes of one frame seen from another.
#[derive(Clone, Copy)]
struct Pose {
    m: M3,
    p: V3,
}
const HERE: Pose = Pose { m: UNIT, p: [0.0; 3] };
impl Pose {
    fn then(&self, b: &Pose) -> Pose {
        Pose { m: chain(&self.m, &b.m), p: add(self.p, turn(&self.m, b.p)) }
    }
    fn inverse(&self) -> Pose {
        let m = flip(&self.m);
        Pose { m, p: mul(turn(&m, self.p), -1.0) }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Move {
    Turn(usize),
    Slide(usize),
    /// Any rotation: four coordinates, three speeds along the axes of the frame that turns.
    Ball,
}
/// One step of the way from the world to the links.
struct Leg {
    /// The leg before; none for ones that start at the world.
    from: Option<usize>,
    /// Where it starts, seen from the end of the leg before.
    at: Pose,
    how: Move,
    /// Against the direction in which its joint is drawn.
    against: bool,
    /// First coordinate and first speed.
    q: usize,
    u: usize,
}
struct Mass {
    leg: Option<usize>,
    m: f64,
    /// Centre of mass and inertia about it, along the axes of the leg.
    c: V3,
    i: M3,
}
/// Two frames that have to stay together: a leg each, and the frame seen from it.
struct Tie {
    a: (Option<usize>, Pose),
    b: (Option<usize>, Pose),
}
struct Mechanism {
    legs: Vec<Leg>,
    masses: Vec<Mass>,
    ties: Vec<Tie>,
    /// The equations of the ties that are not repeated by others.
    keep: Vec<usize>,
    g: V3,
    nq: usize,
    nu: usize,
}
/// Motion of a leg's end.
#[derive(Clone)]
struct At {
    pose: Pose,
    w: V3,
    v: V3,
    /// Accelerations if no speed changed.
    dw: V3,
    dv: V3,
}
impl At {
    /// The motion of a point fixed to it.
    fn point(&self, r: V3) -> At {
        At { pose: Pose { m: self.pose.m, p: add(self.pose.p, r) }, w: self.w, v: add(self.v, cross(self.w, r)), dw: self.dw, dv: add(self.dv, add(cross(self.dw, r), cross(self.w, cross(self.w, r)))) }
    }
    fn frame(&self, f: &Pose) -> At {
        let mut o = self.point(turn(&self.pose.m, f.p));
        o.pose.m = chain(&self.pose.m, &f.m);
        o
    }
}
/// How a speed moves what comes after it.
#[derive(Clone, Copy)]
struct Axis {
    e: V3,
    /// The point it turns about; none if it slides.
    p: Option<V3>,
}
struct State {
    at: Vec<At>,
    axes: Vec<Axis>,
}
const STILL: At = At { pose: HERE, w: [0.0; 3], v: [0.0; 3], dw: [0.0; 3], dv: [0.0; 3] };

impl Mechanism {
    fn state(&self, q: &[f64], u: &[f64]) -> State {
        let mut s = State { at: vec![], axes: vec![] };
        for l in &self.legs {
            let a = l.from.map_or(STILL, |k| s.at[k].clone()).frame(&l.at);
            let sign = if l.against { -1.0 } else { 1.0 };
            let mut o = a.clone();
            match l.how {
                Move::Turn(k) => {
                    let e = a.pose.m[k];
                    let r = mul(e, sign * u[l.u]);
                    o.pose.m = chain(&a.pose.m, &about(UNIT[k], sign * q[l.q]));
                    o.w = add(a.w, r);
                    o.dw = add(a.dw, cross(a.w, r));
                    s.axes.push(Axis { e: mul(e, sign), p: Some(a.pose.p) });
                }
                Move::Slide(k) => {
                    let e = a.pose.m[k];
                    o = a.point(mul(e, sign * q[l.q]));
                    let r = mul(e, sign * u[l.u]);
                    o.v = add(o.v, r);
                    o.dv = add(o.dv, mul(cross(a.w, r), 2.0));
                    s.axes.push(Axis { e: mul(e, sign), p: None });
                }
                Move::Ball => {
                    let m = quat([q[l.q], q[l.q + 1], q[l.q + 2], q[l.q + 3]]);
                    o.pose.m = chain(&a.pose.m, &if l.against { flip(&m) } else { m });
                    // The speeds are measured along the axes of the follower of the joint.
                    let axes = if l.against { a.pose.m } else { o.pose.m };
                    let r = mul(turn(&axes, [u[l.u], u[l.u + 1], u[l.u + 2]]), sign);
                    o.w = add(a.w, r);
                    o.dw = add(a.dw, cross(a.w, r));
                    axes.iter().for_each(|e| s.axes.push(Axis { e: mul(*e, sign), p: Some(a.pose.p) }));
                }
            }
            s.at.push(o);
        }
        s
    }
    /// The speeds that move a leg.
    fn path(&self, mut leg: Option<usize>) -> Vec<usize> {
        let mut o = vec![];
        while let Some(k) = leg {
            let l = &self.legs[k];
            o.extend(l.u..l.u + if l.how == Move::Ball { 3 } else { 1 });
            leg = l.from;
        }
        o
    }
    fn see(s: &State, leg: Option<usize>, f: &Pose) -> At {
        leg.map_or(STILL, |k| s.at[k].clone()).frame(f)
    }
    /// How speed `k` moves a point `p` and turns it.
    fn part(s: &State, k: usize, p: V3) -> (V3, V3) {
        let a = &s.axes[k];
        a.p.map_or((a.e, [0.0; 3]), |o| (cross(a.e, sub(p, o)), a.e))
    }
    /// Gap, speed of the gap, the part of its acceleration that the speeds make, and its
    /// slope by each speed, for all ties.
    #[allow(clippy::type_complexity)]
    fn gaps(&self, s: &State) -> (Vec<f64>, Vec<f64>, Vec<f64>, Vec<Vec<f64>>) {
        let (mut d, mut v, mut a, mut j) = (vec![], vec![], vec![], vec![]);
        for t in &self.ties {
            let (x, y) = (Self::see(s, t.a.0, &t.a.1), Self::see(s, t.b.0, &t.b.1));
            let n = j.len();
            j.resize(n + 6, vec![0.0; self.nu]);
            // From x to y: position, and the small turn between the axes.
            let r = mul((0..3).fold([0.0; 3], |o, k| add(o, cross(x.pose.m[k], y.pose.m[k]))), 0.5);
            d.extend(sub(y.pose.p, x.pose.p).into_iter().chain(r));
            v.extend(sub(y.v, x.v).into_iter().chain(sub(y.w, x.w)));
            a.extend(sub(y.dv, x.dv).into_iter().chain(sub(y.dw, x.dw)));
            for (z, leg, sign) in [(&x, t.a.0, -1.0), (&y, t.b.0, 1.0)] {
                for k in self.path(leg) {
                    let (l, w) = Self::part(s, k, z.pose.p);
                    for i in 0..3 {
                        j[n + i][k] += sign * l[i];
                        j[n + 3 + i][k] += sign * w[i];
                    }
                }
            }
        }
        (d, v, a, j)
    }
    /// Mass matrix, and the forces that balance weight and turning motion.
    fn inertia(&self, s: &State) -> (Vec<f64>, Vec<f64>) {
        let n = self.nu;
        let (mut m, mut h) = (vec![0.0; n * n], vec![0.0; n]);
        for b in &self.masses {
            let o = Self::see(s, b.leg, &Pose { m: UNIT, p: b.c });
            let i = |v: V3| turn(&o.pose.m, turn(&b.i, back(&o.pose.m, v)));
            let (f, t) = (mul(sub(o.dv, self.g), b.m), add(i(o.dw), cross(o.w, i(o.w))));
            let path = self.path(b.leg);
            let parts: Vec<(V3, V3)> = path.iter().map(|k| Self::part(s, *k, o.pose.p)).collect();
            for (k, (l, w)) in path.iter().zip(&parts) {
                h[*k] += dot(*l, f) + dot(*w, t);
                let iw = i(*w);
                for (r, (p, z)) in path.iter().zip(&parts) {
                    m[k * n + r] += b.m * dot(*l, *p) + dot(iw, *z);
                }
            }
        }
        (m, h)
    }
    /// Rates of the coordinates.
    fn rates(&self, q: &[f64], u: &[f64]) -> Vec<f64> {
        let mut o = vec![0.0; self.nq];
        for l in &self.legs {
            if l.how != Move::Ball {
                o[l.q] = u[l.u];
                continue;
            }
            let (w, v) = (q[l.q], [q[l.q + 1], q[l.q + 2], q[l.q + 3]]);
            let r = [u[l.u], u[l.u + 1], u[l.u + 2]];
            // Keep the length at one.
            let pull = 10.0 * (1.0 - w * w - dot(v, v));
            o[l.q] = -0.5 * dot(v, r) + pull * w;
            let t = add(mul(r, 0.5 * w), mul(cross(v, r), 0.5));
            (0..3).for_each(|k| o[l.q + 1 + k] = t[k] + pull * v[k]);
        }
        o
    }
    /// Move coordinates by a small step of the speeds.
    fn shift(&self, q: &mut [f64], du: &[f64]) {
        let r = self.rates(q, du);
        q.iter_mut().zip(r).for_each(|(q, r)| *q += r);
    }
}
/// The least step that brings `j*x` to `b`, by rows that are made square to each other; also which rows count.
fn least(j: &[Vec<f64>], b: &[f64]) -> (Vec<f64>, Vec<usize>, f64) {
    let n = j.first().map_or(0, |r| r.len());
    let (mut x, mut base, mut keep, mut left) = (vec![0.0; n], Vec::<(Vec<f64>, f64)>::new(), vec![], 0.0f64);
    let size = j.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-300);
    for (i, r) in j.iter().enumerate() {
        let (mut r, mut c) = (r.clone(), b[i]);
        for _ in 0..2 {
            for (e, d) in &base {
                let k: f64 = r.iter().zip(e).map(|(a, b)| a * b).sum();
                r.iter_mut().zip(e).for_each(|(a, b)| *a -= k * b);
                c -= k * d;
            }
        }
        let l = r.iter().map(|v| v * v).sum::<f64>().sqrt();
        if l > 1e-7 * size {
            r.iter_mut().for_each(|v| *v /= l);
            base.push((r, c / l));
            keep.push(i);
        } else {
            left = left.max(c.abs());
        }
    }
    for (e, d) in &base {
        x.iter_mut().zip(e).for_each(|(x, e)| *x += d * e);
    }
    (x, keep, left)
}
fn bad<T>(m: String) -> R<T> {
    err_id("physmod:Multibody", m)
}
fn vector(f: &Found, n: &str) -> R<V3> {
    match f.num.get(n).map(|v| v.as_slice()) {
        Some(&[a, b, c]) if a.is_finite() && b.is_finite() && c.is_finite() => Ok([a, b, c]),
        _ => f.fail(&format!("the parameter '{n}' must be a vector of 3 finite numbers.")),
    }
}
fn axis(f: &Found, n: &str) -> V3 {
    let t = f.text(n).as_bytes();
    let k = t.get(1).map_or(2, |c| (c - b'X') as usize).min(2);
    mul(UNIT[k], if t.first() == Some(&b'-') { -1.0 } else { 1.0 })
}
/// The fixed step of a Rigid Transform from its base to its follower.
fn rigid(f: &Found) -> R<Pose> {
    let m = match f.text("RotationMethod") {
        "StandardAxis" => about(axis(f, "RotationStandardAxis"), f.v("RotationAngle")?),
        "ArbitraryAxis" => {
            let e = vector(f, "RotationArbitraryAxis")?;
            let l = dot(e, e).sqrt();
            if l == 0.0 {
                return f.fail("the axis of rotation must not be zero.");
            }
            about(mul(e, 1.0 / l), f.v("RotationAngle")?)
        }
        _ => UNIT,
    };
    let p = match f.text("TranslationMethod") {
        "Cartesian" => vector(f, "TranslationCartesianOffset")?,
        "StandardAxis" => mul(axis(f, "TranslationStandardAxis"), f.v("TranslationStandardOffset")?),
        _ => [0.0; 3],
    };
    Ok(Pose { m, p })
}
/// Mass, centre and inertia of a solid along the axes of its frame.
fn solid(f: &Found) -> R<Option<(f64, V3, M3)>> {
    use std::f64::consts::PI;
    let by = |volume: f64| if f.is("BasedOnType", "Mass") { f.pos("Mass") } else { Ok(f.pos("Density")? * volume) };
    let diag = |a: f64, b: f64, c: f64| [[a, 0.0, 0.0], [0.0, b, 0.0], [0.0, 0.0, c]];
    Ok(Some(match f.part.kind {
        "BrickSolid" => {
            let d = vector(f, "BrickDimensions")?;
            if d.iter().any(|v| *v <= 0.0) {
                return f.fail("the dimensions must be positive.");
            }
            let m = by(d[0] * d[1] * d[2])?;
            let s = d.map(|v| m * v * v / 12.0);
            (m, [0.0; 3], diag(s[1] + s[2], s[0] + s[2], s[0] + s[1]))
        }
        "CylindricalSolid" => {
            let (r, l) = (f.pos("CylinderRadius")?, f.pos("CylinderLength")?);
            let m = by(PI * r * r * l)?;
            let a = m * (3.0 * r * r + l * l) / 12.0;
            (m, [0.0; 3], diag(a, a, m * r * r / 2.0))
        }
        "SphericalSolid" => {
            let r = f.pos("SphereRadius")?;
            let m = by(4.0 / 3.0 * PI * r.powi(3))?;
            let a = 0.4 * m * r * r;
            (m, [0.0; 3], diag(a, a, a))
        }
        "InertiaBody" => {
            let (m, c, i, p) = (f.nonneg("Mass")?, vector(f, "CenterOfMass")?, vector(f, "MomentsOfInertia")?, vector(f, "ProductsOfInertia")?);
            if i.iter().any(|v| *v < 0.0) || i[0] + i[1] < i[2] || i[1] + i[2] < i[0] || i[0] + i[2] < i[1] {
                return f.fail("no body has these moments of inertia: none may be negative or greater than the sum of the others.");
            }
            (m, c, [[i[0], p[2], p[1]], [p[2], i[1], p[0]], [p[1], p[0], i[2]]])
        }
        _ => return Ok(None),
    }))
}
/// The motions a joint allows from its base to its follower.
fn moves(kind: &str) -> Option<&'static [Move]> {
    use Move::*;
    Some(match kind {
        "WeldJoint" => &[],
        "RevoluteJoint" => &[Turn(2)],
        "PrismaticJoint" => &[Slide(2)],
        "CylindricalJoint" => &[Slide(2), Turn(2)],
        "UniversalJoint" => &[Turn(0), Turn(1)],
        "PlanarJoint" => &[Slide(0), Slide(1), Turn(2)],
        "SphericalJoint" => &[Ball],
        "SixDOFJoint" => &[Slide(0), Slide(1), Slide(2), Ball],
        _ => return None,
    })
}
struct Joint {
    f: usize,
    q: Vec<usize>,
    u: Vec<usize>,
}
/// Equations for the bodies among the blocks of a network.
pub fn mechanisms(net: &mut Net, found: &[Found], points: &mut HashMap<usize, Point>) -> R<()> {
    let of = |k: &str| found.iter().enumerate().filter(|f| f.1.part.kind == k).map(|f| f.0).collect::<Vec<_>>();
    if !found.iter().any(|f| moves(f.part.kind).is_some() || matches!(f.part.kind, "WorldFrame" | "RigidTransform" | "BrickSolid" | "CylindricalSolid" | "SphericalSolid" | "InertiaBody")) {
        return Ok(());
    }
    let world = of("WorldFrame");
    if world.is_empty() {
        return bad("The mechanism has no World Frame block.".into());
    }
    let g = match of("MechanismConfiguration")[..] {
        [] => [0.0, 0.0, -9.80665],
        [k] if found[k].is("UniformGravity", "None") => [0.0; 3],
        [k] => vector(&found[k], "GravityVector")?,
        [_, k, ..] => return found[k].fail("the mechanism already has a Mechanism Configuration block."),
    };
    // Links: walk along rigid connections first, then over one joint, and so on.
    let mut m = Mechanism { legs: vec![], masses: vec![], ties: vec![], keep: vec![], g, nq: 0, nu: 0 };
    let mut place: HashMap<usize, (Option<usize>, Pose)> = world.iter().map(|k| (found[*k].pins[0], (None, HERE))).collect();
    let (mut joints, mut used, mut q0, mut u0) = (Vec::<Joint>::new(), vec![false; found.len()], vec![], vec![]);
    loop {
        let mut next = None;
        for hard in [true, false] {
            next = (0..found.len()).find(|k| !used[*k] && {
                let f = &found[*k];
                let fixed = matches!(f.part.kind, "RigidTransform" | "WeldJoint");
                (fixed == hard) && (fixed || moves(f.part.kind).is_some()) && [frames(f).0, frames(f).1].iter().any(|p| place.contains_key(p))
            });
            if next.is_some() {
                break;
            }
        }
        let Some(k) = next else { break };
        used[k] = true;
        let f = &found[k];
        let (base, tip) = frames(f);
        let against = !place.contains_key(&base);
        let (from, to) = if against { (tip, base) } else { (base, tip) };
        let (mut leg, mut pose) = place[&from];
        if let Some(how) = moves(f.part.kind) {
            let mut j = Joint { f: k, q: vec![], u: vec![] };
            let names = targets(f.part.kind);
            let mut first = vec![];
            for (n, h) in how.iter().enumerate() {
                let (a, b) = if *h == Move::Ball { (4, 3) } else { (1, 1) };
                first.push((q0.len(), u0.len()));
                j.q.extend(q0.len()..q0.len() + a);
                j.u.extend(u0.len()..u0.len() + b);
                if *h == Move::Ball {
                    let e = vector(f, "RotationAxisTarget")?;
                    let l = dot(e, e).sqrt();
                    let (s, c) = (f.v("RotationAngleTarget")? / 2.0).sin_cos();
                    if l == 0.0 && s != 0.0 {
                        return f.fail("the axis of the initial rotation must not be zero.");
                    }
                    q0.push(c);
                    q0.extend(e.map(|v| s * v / l.max(1e-300)));
                    u0.extend(vector(f, "AngularVelocityTarget")?);
                } else {
                    let t = names[n];
                    q0.push(f.v(&format!("{t}PositionTargetValue"))?);
                    u0.push(f.v(&format!("{t}VelocityTargetValue"))?);
                }
            }
            let order: Vec<usize> = if against { (0..how.len()).rev().collect() } else { (0..how.len()).collect() };
            for n in order {
                m.legs.push(Leg { from: leg, at: pose, how: how[n], against, q: first[n].0, u: first[n].1 });
                (leg, pose) = (Some(m.legs.len() - 1), HERE);
            }
            if !how.is_empty() {
                joints.push(j);
            }
        } else {
            let t = rigid(f)?;
            pose = pose.then(&if against { t.inverse() } else { t });
        }
        match place.get(&to) {
            Some(b) => m.ties.push(Tie { a: *b, b: (leg, pose) }),
            None => {
                place.insert(to, (leg, pose));
            }
        }
    }
    (m.nq, m.nu) = (q0.len(), u0.len());
    let sort_legs = |m: &Mechanism| {
        let mut at = vec![0; m.nu];
        let mut n = 0;
        for l in &m.legs {
            for k in 0..if l.how == Move::Ball { 3 } else { 1 } {
                at[l.u + k] = n;
                n += 1;
            }
        }
        at
    };
    // Speeds are numbered in the order of the legs, as `axes` is.
    let at = sort_legs(&m);
    m.legs.iter_mut().for_each(|l| l.u = at[l.u]);
    let mut v = vec![0.0; m.nu];
    (0..m.nu).for_each(|k| v[at[k]] = u0[k]);
    u0 = v;
    joints.iter_mut().flat_map(|j| j.u.iter_mut()).for_each(|u| *u = at[*u]);
    for f in found {
        if let Some((mass, c, i)) = solid(f)? {
            let Some((leg, pose)) = place.get(&f.pins[0]) else { return bad(format!("The body '{}' is not connected to the World Frame by joints or transforms.", f.path)) };
            // Along the axes of the leg.
            let i = chain(&chain(&pose.m, &i), &flip(&pose.m));
            m.masses.push(Mass { leg: *leg, m: mass, c: add(pose.p, turn(&pose.m, c)), i });
        }
    }
    for j in &joints {
        let held = |p: &[usize]| j.u.iter().all(|u| p.contains(u));
        if !m.masses.iter().any(|b| b.m > 0.0 && held(&m.path(b.leg))) && !m.ties.iter().any(|t| held(&m.path(t.a.0)) || held(&m.path(t.b.0))) {
            return found[j.f].fail("nothing with a mass follows this joint. Connect a solid to it.");
        }
    }
    // Put the mechanism together: the loops have to close.
    if !m.ties.is_empty() {
        let mut fine = false;
        for _ in 0..200 {
            let (d, _, _, j) = m.gaps(&m.state(&q0, &u0));
            if d.iter().all(|v| v.abs() < 1e-12) {
                fine = true;
                break;
            }
            let x = least(&j, &d).0;
            let most = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let k = -(0.3 / most.max(0.3));
            m.shift(&mut q0, &x.iter().map(|v| v * k).collect::<Vec<_>>());
            if most * k.abs() < 1e-14 {
                fine = d.iter().all(|v| v.abs() < 1e-9);
                break;
            }
        }
        // The small turn also vanishes half a turn away.
        let s = m.state(&q0, &u0);
        let upright = m.ties.iter().all(|t| {
            let (x, y) = (Mechanism::see(&s, t.a.0, &t.a.1), Mechanism::see(&s, t.b.0, &t.b.1));
            (0..3).all(|k| dot(x.pose.m[k], y.pose.m[k]) > 0.9)
        });
        if !fine || !upright {
            return bad(format!("The loop of joints with '{}' cannot be closed. Check the lengths, or give initial positions of the joints that are closer to a solution.", found[joints[0].f].path));
        }
        let (_, v, _, j) = m.gaps(&s);
        let x = least(&j, &v).0;
        u0.iter_mut().zip(x).for_each(|(u, x)| *u -= x);
        // Rows that repeat others do so in any position; a special one could hide a row that counts.
        let mut q = q0.clone();
        let du: Vec<f64> = (0..m.nu).map(|k| 0.05 * ((k as f64 + 1.0) * 2.3).sin()).collect();
        m.shift(&mut q, &du);
        let j = m.gaps(&m.state(&q, &u0)).3;
        m.keep = least(&j, &vec![0.0; j.len()]).1;
    }
    // Unknowns. They belong to the joints for messages and the log.
    let (mut qs, mut us, mut acc, mut tau) = (vec![0; m.nq], vec![0; m.nu], vec![0; m.nu], vec![0; m.nu]);
    let one = net.var("one", [0; 5]);
    net.row_with(&[(one, 1.0)], &[], -1.0);
    for j in &joints {
        net.parts.push(found[j.f].path.clone());
        let how = moves(found[j.f].part.kind).unwrap();
        let (mut a, mut b) = (0, 0);
        for (n, h) in how.iter().enumerate() {
            let t = targets(found[j.f].part.kind)[n];
            let (x, y, z, w) = match h {
                Move::Slide(_) => ("m", "m/s", "m/s^2", "N"),
                _ => ("rad", "rad/s", "rad/s^2", "N*m"),
            };
            let (nq, nu) = if *h == Move::Ball { (4, 3) } else { (1, 1) };
            let tag = |s: &str, k: usize, n: usize| if n > 1 { format!("{t}{s}{}", k + 1) } else { format!("{t}{s}") };
            for k in 0..nq {
                qs[j.q[a + k]] = net.var(&tag("q", k, nq), dims(if nq > 1 { "1" } else { x }));
            }
            for k in 0..nu {
                us[j.u[b + k]] = net.var(&tag("w", k, nu), dims(y));
                acc[j.u[b + k]] = net.var(&tag("b", k, nu), dims(z));
                tau[j.u[b + k]] = net.var(&tag("t", k, nu), dims(w));
            }
            (a, b) = (a + nq, b + nu);
        }
    }
    let holds: Vec<usize> = m.keep.iter().map(|k| net.var(&format!("hold{k}"), [0; 5])).collect();
    // Coordinates.
    let balls: Vec<(usize, usize)> = m.legs.iter().filter(|l| l.how == Move::Ball).map(|l| (l.q, l.u)).collect();
    for l in m.legs.iter().filter(|l| l.how != Move::Ball) {
        net.state(qs[l.q], &[(us[l.u], 1.0)], q0[l.q], 4);
    }
    (0..m.nu).for_each(|k| net.state(us[k], &[(acc[k], 1.0)], u0[k], 4));
    let m = Rc::new(m);
    for (q, u) in balls {
        for k in 0..4 {
            let d = net.var("dq", dims("1/s"));
            let mut v = vec![d];
            v.extend(&qs[q..q + 4]);
            v.extend(&us[u..u + 3]);
            net.law(&v, move |x, _, g| {
                let one = Mechanism { legs: vec![Leg { from: None, at: HERE, how: Move::Ball, against: false, q: 0, u: 0 }], masses: vec![], ties: vec![], keep: vec![], g: [0.0; 3], nq: 4, nu: 3 };
                let r = one.rates(&x[1..5], &x[5..8]);
                g.fill(0.0);
                (g[0], g[5]) = (1.0, 0.5);
                x[0] - r[k]
            });
            net.state(qs[q + k], &[(d, 1.0)], q0[q + k], 4);
        }
    }
    outputs(net, found, points, &m, &joints, &place, (&qs, &us, &tau, one))?;
    // Motion: M*a + h = tau + J'*hold, and the gaps stay shut.
    type Kept = (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>, Vec<Vec<f64>>);
    let cache: Rc<RefCell<Option<Kept>>> = Rc::default();
    let (nq, nu, nh) = (m.nq, m.nu, holds.len());
    let look = move |m: &Mechanism, c: &mut Option<Kept>, x: &[f64]| {
        if c.as_ref().is_none_or(|k| k.0 != x[..nq + nu]) {
            let (q, u) = (&x[..nq], &x[nq..nq + nu]);
            let s = m.state(q, u);
            let (mass, h) = m.inertia(&s);
            let (d, v, a, j) = m.gaps(&s);
            // Drift out of a tie dies away within a fraction of a second.
            const PULL: f64 = 20.0;
            let r = m.keep.iter().map(|k| a[*k] + 2.0 * PULL * v[*k] + PULL * PULL * d[*k]).collect();
            *c = Some((x[..nq + nu].to_vec(), mass, h, r, m.keep.iter().map(|k| j[*k].clone()).collect()));
        }
    };
    let state: Vec<usize> = qs.iter().chain(&us).copied().collect();
    for k in 0..nu {
        let mut v = state.clone();
        v.extend(&acc);
        v.extend([tau[k], one]);
        v.extend(&holds);
        let (m, c) = (m.clone(), cache.clone());
        net.law(&v, move |x, _, g| {
            let mut c = c.borrow_mut();
            look(&m, &mut c, x);
            let (_, mass, h, _, j) = c.as_ref().unwrap();
            g.fill(0.0);
            let n = nq + nu;
            let mut r = h[k] - x[n + nu];
            g[n + nu] = -1.0;
            // The weight counts for how exact the balance can be.
            g[n + nu + 1] = h[k];
            for i in 0..nu {
                g[n + i] = mass[k * nu + i];
                r += mass[k * nu + i] * x[n + i];
            }
            for i in 0..nh {
                g[n + nu + 2 + i] = -j[i][k];
                r -= j[i][k] * x[n + nu + 2 + i];
            }
            r
        });
    }
    for i in 0..nh {
        let mut v = state.clone();
        v.extend(&acc);
        v.push(one);
        let (m, c) = (m.clone(), cache.clone());
        net.law(&v, move |x, _, g| {
            let mut c = c.borrow_mut();
            look(&m, &mut c, x);
            let (_, _, _, a, j) = c.as_ref().unwrap();
            g.fill(0.0);
            g[nq + 2 * nu] = a[i].abs().max(1e-6);
            (0..nu).fold(a[i], |r, k| {
                g[nq + nu + k] = j[i][k];
                r + j[i][k] * x[nq + nu + k]
            })
        });
    }
    Ok(())
}
/// The points of the base and the follower of a joint or transform.
fn frames(f: &Found) -> (usize, usize) {
    let tip = f.part.left.len();
    (f.pins[0], f.pins[tip])
}
/// Names of the motions of a joint in its settings.
fn targets(kind: &str) -> &'static [&'static str] {
    match kind {
        "RevoluteJoint" | "PrismaticJoint" => &[""],
        "CylindricalJoint" => &["Pz", "Rz"],
        "UniversalJoint" => &["Rx", "Ry"],
        "PlanarJoint" => &["Px", "Py", "Rz"],
        "SphericalJoint" => &["S"],
        "SixDOFJoint" => &["Px", "Py", "Pz", "S"],
        _ => &[],
    }
}
/// The elements of a signal; a scalar stands for all.
fn spread(v: &[usize], n: usize) -> Vec<usize> {
    (0..n).map(|k| v[k.min(v.len() - 1)]).collect()
}
/// Forces that drive the joints, loads from outside, and what sensors tell.
#[allow(clippy::type_complexity)]
fn outputs(net: &mut Net, found: &[Found], points: &mut HashMap<usize, Point>, m: &Rc<Mechanism>, joints: &[Joint], place: &HashMap<usize, (Option<usize>, Pose)>, v: (&[usize], &[usize], &[usize], usize)) -> R<()> {
    let (qs, us, tau, one) = v;
    // What acts on each speed: terms that add up to its force.
    let mut sum: Vec<Vec<(usize, f64)>> = vec![vec![]; m.nu];
    let state: Vec<usize> = qs.iter().chain(us).copied().collect();
    let (nq, nu) = (m.nq, m.nu);
    for j in joints {
        let f = &found[j.f];
        let l = f.part.left.len();
        let put = |k: usize, n: usize| spread(&points[&f.pins[k]].vars, n);
        // Ports: base and drive on the left, then follower, position and speed.
        let (t, q, w) = (put(1, j.u.len()), put(l + 1, j.q.len()), put(l + 2, j.u.len()));
        for (k, n) in targets(f.part.kind).iter().enumerate().filter(|n| *n.1 != "S") {
            let (c, d, x0) = (f.nonneg(&format!("{n}SpringStiffness"))?, f.nonneg(&format!("{n}DampingCoefficient"))?, f.v(&format!("{n}EquilibriumPosition"))?);
            sum[j.u[k]].extend([(qs[j.q[k]], -c), (us[j.u[k]], -d), (one, c * x0)]);
        }
        j.u.iter().zip(&t).for_each(|(u, t)| sum[*u].push((*t, 1.0)));
        q.iter().zip(&j.q).for_each(|(o, k)| net.row(&[(*o, 1.0), (qs[*k], -1.0)]));
        w.iter().zip(&j.u).for_each(|(o, k)| net.row(&[(*o, 1.0), (us[*k], -1.0)]));
    }
    for f in found {
        let see = |k: usize| place.get(&f.pins[k]).copied().map_or_else(|| bad(format!("'{}' is not connected to the World Frame by joints or transforms.", f.path)), Ok);
        match f.part.kind {
            "ExternalForce" => {
                net.parts.push(f.path.clone());
                let (leg, pose) = see(2)?;
                let (fo, mo) = (spread(&points[&f.pins[0]].vars, 3), spread(&points[&f.pins[1]].vars, 3));
                let own = f.is("ForceResolutionFrame", "AttachedFrame");
                for k in m.path(leg) {
                    let e = net.var(&format!("load{}", k + 1), [0; 5]);
                    let mut v = vec![e];
                    v.extend(fo.iter().chain(&mo).chain(&state));
                    let m = m.clone();
                    net.law(&v, move |x, _, g| {
                        let s = m.state(&x[7..7 + nq], &x[7 + nq..]);
                        let a = Mechanism::see(&s, leg, &pose);
                        let (l, w) = Mechanism::part(&s, k, a.pose.p);
                        let (l, w) = if own { (back(&a.pose.m, l), back(&a.pose.m, w)) } else { (l, w) };
                        g.fill(0.0);
                        g[0] = 1.0;
                        (0..3).for_each(|i| (g[1 + i], g[4 + i]) = (-l[i], -w[i]));
                        x[0] - (0..3).map(|i| l[i] * x[1 + i] + w[i] * x[4 + i]).sum::<f64>()
                    });
                    sum[k].push((e, 1.0));
                }
            }
            "TransformSensor" => {
                net.parts.push(f.path.clone());
                let (a, b) = (see(0)?, see(1)?);
                let own = f.is("MeasurementFrame", "Base");
                for (what, port) in [(0, 2), (1, 3), (2, 4)] {
                    for (k, o) in points[&f.pins[port]].vars.clone().into_iter().enumerate() {
                        let mut v = vec![o, one];
                        v.extend(&state);
                        let m = m.clone();
                        net.law(&v, move |x, _, g| {
                            let s = m.state(&x[2..2 + nq], &x[2 + nq..2 + nq + nu]);
                            let (a, b) = (Mechanism::see(&s, a.0, &a.1), Mechanism::see(&s, b.0, &b.1));
                            let r = sub(b.pose.p, a.pose.p);
                            // Seen from the base, or by someone who stands in the world.
                            let y = match (what, own) {
                                (0, _) => r,
                                (1, true) => sub(sub(b.v, a.v), cross(a.w, r)),
                                (1, false) => sub(b.v, a.v),
                                _ => sub(b.w, a.w),
                            };
                            let y = if own { back(&a.pose.m, y) } else { y };
                            g.fill(0.0);
                            (g[0], g[1]) = (1.0, y[k].abs());
                            x[0] - y[k]
                        });
                    }
                }
            }
            _ => {}
        }
    }
    for k in 0..nu {
        let mut row = vec![(tau[k], 1.0)];
        row.extend(sum[k].iter().map(|t| (t.0, -t.1)));
        net.row(&row);
    }
    Ok(())
}
