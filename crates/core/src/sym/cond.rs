//! Inequalities in one unknown, and all solutions of periodic equations.
use super::*;

/// A stretch of the number line: ends, None when it goes on for ever, and whether they belong to it.
#[derive(Clone, Debug)]
pub struct Range {
    pub lo: Option<S>,
    pub hi: Option<S>,
    pub with: (bool, bool),
}
impl Range {
    pub fn point(&self) -> Option<&S> {
        self.lo.as_ref().filter(|a| Some(*a) == self.hi.as_ref())
    }
    pub fn text(&self, x: &S) -> S {
        let side = |a: &S, b: &S, with: bool| rel(if with { Rl::Le } else { Rl::Lt }, a, b);
        match (&self.lo, &self.hi) {
            (Some(a), Some(b)) => fun("and", vec![side(a, x, self.with.0), side(x, b, self.with.1)]),
            (Some(a), None) => side(a, x, self.with.0),
            (None, Some(b)) => side(x, b, self.with.1),
            (None, None) => set_in(x),
        }
    }
    /// A simple number inside.
    pub fn inside(&self) -> S {
        match (&self.lo, &self.hi) {
            (Some(a), Some(b)) => simplify::simplify(&((a + b) / n(2))),
            (Some(a), None) => a + n(1),
            (None, Some(b)) => b - n(1),
            _ => n(0),
        }
    }
}
fn set_in(x: &S) -> S {
    raw("in", vec![x.clone(), var("real")])
}
/// Where the truth of a relation can change: zeros, poles and ends of domains. None if they cannot all be found.
fn corners(g: &S, x: &S) -> Option<Vec<S>> {
    let mut at: Vec<S> = vec![];
    let mut zeros = |e: &S| -> Option<()> {
        if depends(e, x) {
            at.extend(solve::solve(e, x)?);
        }
        Some(())
    };
    let (p, q) = poly::numden(g);
    zeros(&p)?;
    zeros(&q)?;
    let mut parts = vec![];
    let mut fine = true;
    g.any(&mut |k| {
        match &**k {
            Sx::Fun(f, a) if depends(k, x) => match (&**f, &a[..]) {
                ("exp", [_]) => {}
                ("abs" | "log" | "sign", [u]) => parts.push(u.clone()),
                // Other functions may have any number of zeros.
                _ => fine = false,
            },
            Sx::Pow(b, e) if depends(b, x) && e.int().is_none() => parts.push(b.clone()),
            _ => {}
        }
        false
    });
    if !fine {
        return None;
    }
    parts.iter().try_for_each(zeros)?;
    let mut o: Vec<S> = vec![];
    for r in at {
        if depends(&r, x) || has_var(&r) {
            return None;
        }
        if eval::number(&r, 30)?.is_real() && !o.iter().any(|y| *y == r || sign_of(&(y - &r)) == Some(0)) {
            o.push(r);
        }
    }
    o.sort_by(|a, b| sign_of(&(a - b)).unwrap_or(0).cmp(&0));
    Some(o)
}
fn holds(e: &S, x: &S, at: &S) -> bool {
    let v = |e: &S| eval::number(&subs(e, &[(x.clone(), at.clone())]), 30);
    match &**e {
        Sx::Rel(r, p, q) => {
            let (Some(a), Some(b)) = (v(p), v(q)) else { return false };
            if !a.is_real() || !b.is_real() {
                return *r == Rl::Ne;
            }
            match r {
                Rl::Eq => sign_of(&subs(&(p - q), &[(x.clone(), at.clone())])) == Some(0),
                Rl::Ne => sign_of(&subs(&(p - q), &[(x.clone(), at.clone())])) != Some(0),
                Rl::Lt => sign_of(&subs(&(p - q), &[(x.clone(), at.clone())])) == Some(-1),
                Rl::Le => sign_of(&subs(&(p - q), &[(x.clone(), at.clone())])).is_some_and(|s| s <= 0),
            }
        }
        Sx::Fun(f, a) if &**f == "and" => a.iter().all(|e| holds(e, x, at)),
        Sx::Fun(f, a) if &**f == "or" => a.iter().any(|e| holds(e, x, at)),
        Sx::Fun(f, a) if &**f == "not" => !holds(&a[0], x, at),
        _ => false,
    }
}
/// The real numbers for which all relations hold.
pub fn ranges(eq: &[S], x: &S) -> Option<Vec<Range>> {
    let mut at: Vec<S> = vec![];
    let mut rels = vec![];
    for e in eq {
        e.any(&mut |k| {
            if let Sx::Rel(_, p, q) = &**k {
                rels.push(p - q);
            }
            false
        });
    }
    for g in &rels {
        for r in corners(g, x)? {
            if !at.iter().any(|y| *y == r || sign_of(&(y - &r)) == Some(0)) {
                at.push(r);
            }
        }
    }
    at.sort_by(|a, b| sign_of(&(a - b)).unwrap_or(0).cmp(&0));
    let ok = |p: &S| eq.iter().all(|e| holds(e, x, p));
    let gap = |i: usize| Range { lo: i.checked_sub(1).map(|i| at[i].clone()), hi: at.get(i).cloned(), with: (false, false) };
    let mut o: Vec<Range> = vec![];
    let mut open = false;
    for i in 0..=at.len() {
        let g = gap(i);
        let on = ok(&g.inside());
        // The corner between the last stretch and this one.
        let here = i > 0 && ok(&at[i - 1]);
        match (open, here, on) {
            (true, true, true) => o.last_mut()?.hi = g.hi.clone(),
            (true, _, _) => {
                o.last_mut()?.with.1 = here;
                if on { o.push(g.clone()) }
            }
            (false, _, true) => o.push(Range { with: (here, false), ..g.clone() }),
            (false, true, false) => o.push(Range { lo: Some(at[i - 1].clone()), hi: Some(at[i - 1].clone()), with: (true, true) }),
            _ => {}
        }
        open = on;
    }
    Some(o)
}
/// All solutions of an equation in sines and cosines of multiples of x: first values and the period.
pub fn periodic(e: &S, x: &S) -> Option<(Vec<S>, S)> {
    let mut freq: Vec<Rat> = vec![];
    let mut fine = true;
    fn look(e: &S, x: &S, freq: &mut Vec<Rat>, fine: &mut bool, unit: &mut Option<S>) {
        if !depends(e, x) || !*fine {
            return;
        }
        match &**e {
            Sx::Fun(f, a) if matches!(&**f, "sin" | "cos" | "tan") => {
                let w = simplify::simplify(&(&a[0] / x));
                if depends(&w, x) || has_var(&w) {
                    *fine = false;
                    return;
                }
                let u = unit.get_or_insert_with(|| if w.rat().is_some() { n(1) } else { w.clone() }).clone();
                match simplify::simplify(&(&w / &u)).rat() { Some(r) => freq.push(r.clone()), None => *fine = false }
            }
            Sx::Var(_) => *fine = false,
            _ => {
                e.map(&mut |k| {
                    look(k, x, freq, fine, unit);
                    k.clone()
                });
            }
        }
    }
    let mut unit = None;
    look(e, x, &mut freq, &mut fine, &mut unit);
    if !fine || freq.is_empty() {
        return None;
    }
    // The greatest number that all frequencies are multiples of.
    let as_f = |r: &Rat| rat(r.clone());
    let mut w = as_f(&freq[0]);
    for f in &freq[1..] {
        let (mut a, mut b) = (w.clone(), as_f(f));
        for _ in 0..200 {
            if b.is_zero() {
                break;
            }
            let k = eval::number(&(&a / &b), 30)?;
            let q = n(k.c64().0.trunc() as i64);
            (a, b) = (b.clone(), &a - q * &b);
        }
        w = a;
    }
    if sign_of(&w) == Some(-1) {
        w = -&w;
    }
    let base = &w * unit.as_ref()?;
    let (c, s) = (hidden("c"), hidden("s"));
    // cos(m t) + i sin(m t) = (c + i s)^m
    fn turn(m: i64, c: &S, s: &S) -> (S, S) {
        let (mut a, mut b) = (n(1), n(0));
        for _ in 0..m.abs() {
            (a, b) = (poly::expand(&(&a * c - &b * s)), poly::expand(&(&a * s + &b * c)));
        }
        (a, if m < 0 { -b } else { b })
    }
    fn put(e: &S, x: &S, w: &S, c: &S, s: &S) -> Option<S> {
        if !depends(e, x) {
            return Some(e.clone());
        }
        if let Sx::Fun(f, a) = &**e {
            let m = simplify::simplify(&(&a[0] / (w * x))).int()?;
            if m.abs() > 12 {
                return None;
            }
            let (p, q) = turn(m, c, s);
            return Some(match &**f { "sin" => q, "cos" => p, _ => q / p });
        }
        let mut ok = true;
        let r = e.map(&mut |k| put(k, x, w, c, s).unwrap_or_else(|| { ok = false; k.clone() }));
        ok.then_some(r)
    }
    let g = poly::numden(&put(e, x, &base, &c, &s)?).0;
    let circle = c.powi(2) + s.powi(2) - n(1);
    let mut first: Vec<S> = vec![];
    for v in solve::system(&[g, circle], &[c, s])? {
        let (p, q) = (simplify::simplify(&v[0]), simplify::simplify(&v[1]));
        if has_var(&p) || has_var(&q) || !eval::number(&p, 30)?.is_real() || !eval::number(&q, 30)?.is_real() {
            return None;
        }
        let a = f("acos", &p);
        let a = simplify::simplify(&if sign_of(&q) == Some(-1) { -a } else { a });
        // The denominator of a tangent must not vanish.
        let r = simplify::simplify(&(&a / &base));
        let there = eval::number(&subs(e, &[(x.clone(), r.clone())]), 30).is_some_and(|z| { let (a, b) = z.c64(); a.hypot(b) < 1e-9 });
        if there && !first.iter().any(|y| sign_of(&(y - &r)) == Some(0)) {
            first.push(r);
        }
    }
    first.sort_by(|a, b| sign_of(&(a - b)).unwrap_or(0).cmp(&0));
    let mut period = simplify::simplify(&(n(2) * pi() / &base));
    // Solutions half a period apart are one family.
    let half = simplify::simplify(&(&period / n(2)));
    let k = first.len() / 2;
    if k > 0 && first.len() % 2 == 0 && (0..k).all(|i| sign_of(&simplify::simplify(&(&first[i + k] - &first[i] - &half))) == Some(0)) {
        first.drain(..k);
        // Keep the values nearest to zero.
        let shift: Vec<S> = first.iter().map(|v| simplify::simplify(&(v - &half))).collect();
        first = first.into_iter().zip(shift).map(|(a, b)| if eval::number(&a, 20).zip(eval::number(&b, 20)).is_some_and(|(p, q)| q.c64().0.abs() < p.c64().0.abs()) { b } else { a }).collect();
        period = half;
    }
    Some((first, period))
}
