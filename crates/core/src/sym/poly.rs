//! Polynomials with rational coefficients: arithmetic, gcd, factorization, and the
//! conversion of expressions to quotients of polynomials in their irreducible parts.
use super::*;

/// Exponent vector -> coefficient; the first variable is the most significant.
#[derive(Clone, PartialEq, Debug)]
pub struct Poly {
    pub n: usize,
    pub t: BTreeMap<Vec<u32>, Rat>,
}
/// More terms than this are never produced.
const MAX_TERMS: usize = 20_000;

impl Poly {
    pub fn zero(n: usize) -> Poly {
        Poly { n, t: BTreeMap::new() }
    }
    pub fn constant(n: usize, c: Rat) -> Poly {
        let mut p = Poly::zero(n);
        p.put(vec![0; n], c);
        p
    }
    pub fn gen(n: usize, i: usize, k: u32) -> Poly {
        let mut m = vec![0; n];
        m[i] = k;
        let mut p = Poly::zero(n);
        p.put(m, Rat::one());
        p
    }
    fn put(&mut self, m: Vec<u32>, c: Rat) {
        if c.is_zero() {
            return;
        }
        match self.t.entry(m) {
            std::collections::btree_map::Entry::Vacant(e) => drop(e.insert(c)),
            std::collections::btree_map::Entry::Occupied(mut e) => {
                let s = e.get() + &c;
                if s.is_zero() { drop(e.remove()) } else { *e.get_mut() = s }
            }
        }
    }
    pub fn is_zero(&self) -> bool {
        self.t.is_empty()
    }
    pub fn as_const(&self) -> Option<Rat> {
        match self.t.len() {
            0 => Some(Rat::zero()),
            1 => self.t.iter().next().filter(|(m, _)| m.iter().all(|k| *k == 0)).map(|x| x.1.clone()),
            _ => None,
        }
    }
    pub fn is_one(&self) -> bool {
        self.as_const().is_some_and(|c| c.is_one())
    }
    pub fn lead(&self) -> Rat {
        self.t.last_key_value().map_or(Rat::zero(), |x| x.1.clone())
    }
    pub fn add(&self, o: &Poly) -> Poly {
        let (mut a, b) = if self.t.len() < o.t.len() { (o.clone(), self) } else { (self.clone(), o) };
        b.t.iter().for_each(|(m, c)| a.put(m.clone(), c.clone()));
        a
    }
    pub fn scale(&self, c: &Rat) -> Poly {
        if c.is_zero() {
            return Poly::zero(self.n);
        }
        Poly { n: self.n, t: self.t.iter().map(|(m, x)| (m.clone(), x * c)).collect() }
    }
    pub fn sub(&self, o: &Poly) -> Poly {
        let mut a = self.clone();
        o.t.iter().for_each(|(m, c)| a.put(m.clone(), -c));
        a
    }
    pub fn mul(&self, o: &Poly) -> Poly {
        let mut r = Poly::zero(self.n);
        for (a, x) in &self.t {
            for (b, y) in &o.t {
                r.put(a.iter().zip(b).map(|(p, q)| p + q).collect(), x * y);
            }
        }
        r
    }
    /// Product, unless it could become too large.
    pub fn mul_lim(&self, o: &Poly) -> Option<Poly> {
        (self.t.len() * o.t.len() <= 40 * MAX_TERMS && !late()).then(|| self.mul(o)).filter(|p| p.t.len() <= MAX_TERMS)
    }
    pub fn powu(&self, k: u32) -> Option<Poly> {
        let mut r = Poly::constant(self.n, Rat::one());
        for _ in 0..k {
            r = r.mul_lim(self)?;
        }
        Some(r)
    }
    pub fn deg(&self, i: usize) -> u32 {
        self.t.keys().map(|m| m[i]).max().unwrap_or(0)
    }
    /// Coefficients in variable `i`, lowest first.
    pub fn coeffs(&self, i: usize) -> Vec<Poly> {
        let mut v = vec![Poly::zero(self.n); self.deg(i) as usize + 1];
        for (m, c) in &self.t {
            let mut m = m.clone();
            let k = std::mem::take(&mut m[i]) as usize;
            v[k].t.insert(m, c.clone());
        }
        v
    }
    pub fn from_coeffs(n: usize, i: usize, v: &[Poly]) -> Poly {
        let mut r = Poly::zero(n);
        for (k, p) in v.iter().enumerate() {
            for (m, c) in &p.t {
                let mut m = m.clone();
                m[i] += k as u32;
                r.put(m, c.clone());
            }
        }
        r
    }
    pub fn deriv(&self, i: usize) -> Poly {
        let mut r = Poly::zero(self.n);
        for (m, c) in &self.t {
            if m[i] > 0 {
                let mut d = m.clone();
                d[i] -= 1;
                r.put(d, c * &Rat::int(m[i] as i64));
            }
        }
        r
    }
    /// Quotient if the division leaves no remainder.
    pub fn div_exact(&self, o: &Poly) -> Option<Poly> {
        if let Some(c) = o.as_const() {
            return Some(self.scale(&c.inv()));
        }
        let (lm, lc) = o.t.last_key_value()?;
        if (0..self.n).any(|i| o.deg(i) > self.deg(i)) && !self.is_zero() {
            return None;
        }
        let (mut r, mut q) = (self.clone(), Poly::zero(self.n));
        let inv = lc.inv();
        let mut left = 4 * MAX_TERMS;
        while let Some((m, c)) = r.t.last_key_value() {
            if m.iter().zip(lm).any(|(a, b)| a < b) || left == 0 {
                return None;
            }
            left -= 1;
            let d: Vec<u32> = m.iter().zip(lm).map(|(a, b)| a - b).collect();
            let c = c * &inv;
            for (m, x) in &o.t {
                r.put(m.iter().zip(&d).map(|(a, b)| a + b).collect(), -&(x * &c));
            }
            q.put(d, c);
        }
        Some(q)
    }
    /// Rational content with the sign of the leading coefficient, and the primitive integer part.
    pub fn primitive(&self) -> (Rat, Poly) {
        if self.is_zero() {
            return (Rat::one(), self.clone());
        }
        let (mut g, mut l) = (Int::ZERO, Int::ONE);
        for c in self.t.values() {
            g = g.gcd(&c.n);
            l = &l * &c.d.divrem(&l.gcd(&c.d)).0;
        }
        let c = Rat::new(if self.lead().is_neg() { -&g } else { g }, l);
        if c.is_one() { (c, self.clone()) } else { let p = self.scale(&c.inv()); (c, p) }
    }
    /// Greatest common divisor of the coefficients in variable `i`.
    pub fn content(&self, i: usize) -> Poly {
        let mut g = Poly::zero(self.n);
        for c in self.coeffs(i).iter().rev().filter(|c| !c.is_zero()) {
            g = gcd(&g, c);
            if g.is_one() {
                break;
            }
        }
        g
    }
    /// Put the integer `v` for variable `i`.
    fn at_int(&self, i: usize, v: &Int) -> Poly {
        let d = self.deg(i) as usize;
        let mut p = vec![Int::ONE];
        for k in 0..d {
            p.push(&p[k] * v);
        }
        let mut r = Poly::zero(self.n);
        for (m, c) in &self.t {
            let mut m = m.clone();
            let k = std::mem::take(&mut m[i]) as usize;
            r.put(m, c * &Rat::int(p[k].clone()));
        }
        r
    }
    fn max_norm(&self) -> Int {
        self.t.values().map(|c| c.n.abs()).max().unwrap_or(Int::ZERO)
    }
}

/// Greatest common divisor, primitive with a positive leading coefficient.
pub fn gcd(a: &Poly, b: &Poly) -> Poly {
    if a.is_zero() {
        return b.primitive().1;
    }
    if b.is_zero() {
        return a.primitive().1;
    }
    let one = Poly::constant(a.n, Rat::one());
    if a.as_const().is_some() || b.as_const().is_some() {
        return one;
    }
    let (a, b) = (a.primitive().1, b.primitive().1);
    if a == b {
        return a;
    }
    // A variable of only one of them can occur in the gcd of the coefficients only.
    for i in 0..a.n {
        match (a.deg(i), b.deg(i)) {
            (0, 0) => {}
            (0, _) => return gcd(&a, &b.content(i)),
            (_, 0) => return gcd(&a.content(i), &b),
            _ => {}
        }
    }
    if let Some(g) = heuristic(&a, &b) {
        return g.primitive().1;
    }
    let i = (0..a.n).find(|i| a.deg(*i) > 0).unwrap();
    remainders(&a, &b, i).unwrap_or(one)
}
/// Gcd by evaluation at a large integer and reading the result back in that base.
fn heuristic(a: &Poly, b: &Poly) -> Option<Poly> {
    let Some(i) = (0..a.n).find(|i| a.deg(*i) > 0 || b.deg(*i) > 0) else {
        return Some(Poly::constant(a.n, Rat::int(a.lead().n.gcd(&b.lead().n))));
    };
    let ((ca, a), (cb, b)) = (a.primitive(), b.primitive());
    let c = Rat::int(ca.n.gcd(&cb.n));
    let mut x = &(&Int::S(2) * &a.max_norm().min(b.max_norm())) + &Int::S(29);
    for _ in 0..5 {
        if late() || x.bits() * a.deg(i).max(b.deg(i)) as usize > 30_000 {
            return None;
        }
        let (p, q) = (a.at_int(i, &x), b.at_int(i, &x));
        if !p.is_zero() && !q.is_zero() {
            let mut h = heuristic(&p, &q)?;
            let half = x.divrem(&Int::S(2)).0;
            let mut v = vec![];
            while !h.is_zero() {
                let mut r = Poly::zero(a.n);
                for (m, c) in &h.t {
                    let k = c.n.modulo(&x);
                    r.put(m.clone(), Rat::int(if k > half { &k - &x } else { k }));
                }
                h = h.sub(&r).scale(&Rat::new(Int::ONE, x.clone()));
                v.push(r);
            }
            let g = Poly::from_coeffs(a.n, i, &v).primitive().1;
            if a.div_exact(&g).is_some() && b.div_exact(&g).is_some() {
                return Some(g.scale(&c));
            }
        }
        x = (&x * &Int::S(73794)).divrem(&Int::S(27011)).0;
        x = &x * &x.root(4);
    }
    None
}
/// Gcd by primitive pseudo-remainders in variable `i`.
fn remainders(a: &Poly, b: &Poly, i: usize) -> Option<Poly> {
    let (ca, cb) = (a.content(i), b.content(i));
    let c = gcd(&ca, &cb);
    let (mut a, mut b) = (a.div_exact(&ca)?, b.div_exact(&cb)?);
    if a.deg(i) < b.deg(i) {
        std::mem::swap(&mut a, &mut b);
    }
    while !b.is_zero() {
        if late() {
            return None;
        }
        if b.deg(i) == 0 {
            return Some(c);
        }
        let r = prem(&a, &b, i)?;
        let r = if r.is_zero() { r } else { r.div_exact(&r.content(i))?.primitive().1 };
        a = std::mem::replace(&mut b, r);
    }
    Some(c.mul(&a).primitive().1)
}
/// Pseudo-remainder of a by b in variable `i`.
fn prem(a: &Poly, b: &Poly, i: usize) -> Option<Poly> {
    let d = b.deg(i);
    let l = b.coeffs(i).pop().unwrap();
    let mut r = a.clone();
    while !r.is_zero() && r.deg(i) >= d {
        let k = r.deg(i) - d;
        let lr = r.coeffs(i).pop().unwrap();
        r = r.mul_lim(&l)?.sub(&b.mul_lim(&lr)?.mul_lim(&Poly::gen(a.n, i, k))?);
    }
    Some(r)
}
/// Resultant with respect to variable `i`, by the determinant of the Sylvester matrix.
pub fn resultant(a: &Poly, b: &Poly, i: usize) -> Option<Poly> {
    let (da, db) = (a.deg(i) as usize, b.deg(i) as usize);
    let (ca, cb) = (a.coeffs(i), b.coeffs(i));
    let s = da + db;
    if s > 16 {
        return None;
    }
    let z = Poly::zero(a.n);
    let mut m = vec![vec![z.clone(); s]; s];
    for r in 0..db {
        (0..=da).for_each(|k| m[r][r + k] = ca[da - k].clone());
    }
    for r in 0..da {
        (0..=db).for_each(|k| m[db + r][r + k] = cb[db - k].clone());
    }
    // Fraction-free elimination.
    let mut prev = Poly::constant(a.n, Rat::one());
    let mut neg = false;
    for k in 0..s {
        let p = (k..s).filter(|r| !m[*r][k].is_zero()).min_by_key(|r| m[*r][k].t.len());
        let Some(p) = p else { return Some(z) };
        if p != k {
            m.swap(p, k);
            neg = !neg;
        }
        for r in k + 1..s {
            for c in k + 1..s {
                let v = m[r][c].mul_lim(&m[k][k])?.sub(&m[r][k].mul_lim(&m[k][c])?);
                m[r][c] = v.div_exact(&prev)?;
            }
        }
        prev = m[k][k].clone();
    }
    Some(if neg { prev.scale(&Rat::int(-1)) } else { prev })
}

// ---- factorization ----

/// Constant factor and irreducible factors with multiplicities.
pub fn factor(p: &Poly) -> (Rat, Vec<(Poly, u32)>) {
    let (c, mut p) = p.primitive();
    let mut o: Vec<(Poly, u32)> = vec![];
    if p.is_zero() {
        return (Rat::zero(), o);
    }
    for i in 0..p.n {
        let k = p.t.keys().map(|m| m[i]).min().unwrap();
        if k > 0 {
            p = p.div_exact(&Poly::gen(p.n, i, k)).unwrap();
            o.push((Poly::gen(p.n, i, 1), k));
        }
    }
    // Variables of low degree make the easiest main variable.
    let i = (0..p.n).filter(|i| p.deg(*i) > 0).min_by_key(|i| p.deg(*i));
    let Some(i) = i else { return (&c * &p.lead(), o) };
    let cont = p.content(i);
    if cont.as_const().is_none() {
        o.extend(factor(&cont).1);
        p = p.div_exact(&cont).unwrap_or(p);
    }
    for (f, k) in square_free(&p, i) {
        o.extend(split_free(&f, i).into_iter().map(|g| (g.primitive().1, k)));
    }
    // Equal factors may have come from different places.
    let mut r: Vec<(Poly, u32)> = vec![];
    for (f, k) in o {
        match r.iter_mut().find(|x| x.0 == f) {
            Some(x) => x.1 += k,
            None => r.push((f, k)),
        }
    }
    (c, r)
}
/// Yun's algorithm for a polynomial that is primitive in variable `i`.
pub fn square_free(p: &Poly, i: usize) -> Vec<(Poly, u32)> {
    let mut o = vec![];
    let d = p.deriv(i);
    let g = gcd(p, &d);
    let (Some(mut b), Some(c)) = (p.div_exact(&g), d.div_exact(&g)) else { return vec![(p.clone(), 1)] };
    let mut d = c.sub(&b.deriv(i));
    let mut k = 1;
    while b.as_const().is_none() && k < 1000 {
        let a = gcd(&b, &d);
        let (Some(nb), Some(c)) = (b.div_exact(&a), d.div_exact(&a)) else { return vec![(p.clone(), 1)] };
        if a.as_const().is_none() {
            o.push((a, k));
        }
        d = c.sub(&nb.deriv(i));
        b = nb;
        k += 1;
    }
    o
}
/// Irreducible factors of a square-free polynomial, primitive in variable `i`.
fn split_free(p: &Poly, i: usize) -> Vec<Poly> {
    let used: Vec<usize> = (0..p.n).filter(|j| p.deg(*j) > 0).collect();
    // Primitive and linear in some variable: irreducible.
    if p.deg(i) == 1 || used.iter().any(|j| p.deg(*j) == 1 && p.content(*j).as_const().is_some()) || late() {
        return vec![p.clone()];
    }
    if let [j] = used[..] {
        let v: Vec<Int> = p.coeffs(j).iter().map(|c| c.as_const().unwrap().n).collect();
        return zassenhaus(&v).into_iter().map(|f| Poly::from_coeffs(p.n, j, &f.into_iter().map(|c| Poly::constant(p.n, Rat::int(c))).collect::<Vec<_>>())).collect();
    }
    if p.deg(i) == 2 {
        // a x^2 + b x + c splits if its discriminant is a square.
        let c = p.coeffs(i);
        let d = c[1].mul(&c[1]).sub(&c[2].mul(&c[0]).scale(&Rat::int(4)));
        if let Some(r) = root_of(&d, 2) {
            let f = Poly::from_coeffs(p.n, i, &[c[1].add(&r), c[2].scale(&Rat::int(2))]);
            let g = f.div_exact(&f.content(i)).unwrap_or(f).primitive().1;
            if let Some(h) = p.div_exact(&g) {
                return vec![g, h];
            }
        }
        return vec![p.clone()];
    }
    // Kronecker: pack all variables into one, factor, and try the combinations.
    let base = used.iter().map(|j| p.deg(*j)).max().unwrap() as usize + 1;
    let Some(size) = base.checked_pow(used.len() as u32).filter(|s| *s <= 130) else { return vec![p.clone()] };
    let mut v = vec![Int::ZERO; size];
    for (m, c) in &p.t {
        let k = used.iter().rev().fold(0, |a, j| a * base + m[*j] as usize);
        v[k] = c.n.clone();
    }
    while v.last().is_some_and(|c| c.is_zero()) {
        v.pop();
    }
    let low = v.iter().position(|c| !c.is_zero()).unwrap();
    let x = vec![Int::ZERO, Int::ONE];
    let mut parts: Vec<Vec<Int>> = vec![x; low];
    let (_, f) = factor(&Poly::from_coeffs(1, 0, &v[low..].iter().map(|c| Poly::constant(1, Rat::int(c.clone()))).collect::<Vec<_>>()));
    for (g, k) in f {
        let c: Vec<Int> = g.coeffs(0).iter().map(|c| c.as_const().unwrap().n).collect();
        (0..k).for_each(|_| parts.push(c.clone()));
    }
    let unpack = |f: &[Int]| {
        let mut r = Poly::zero(p.n);
        for (k, c) in f.iter().enumerate() {
            let (mut m, mut k) = (vec![0; p.n], k);
            for j in &used {
                m[*j] = (k % base) as u32;
                k /= base;
            }
            r.put(m, Rat::int(c.clone()));
        }
        r
    };
    combine(p.clone(), parts, |s| s.iter().fold(vec![Int::ONE], |a, b| umul(&a, b)), &|f: &Vec<Int>| Some(unpack(f).primitive().1))
}
/// Find true factors of p as products of subsets of `parts`.
fn combine<T: Clone, U>(mut p: Poly, mut parts: Vec<T>, prod: impl Fn(&[T]) -> U, test: &dyn Fn(&U) -> Option<Poly>) -> Vec<Poly> {
    let mut o = vec![];
    let mut size = 1;
    let mut tries = 20_000;
    while 2 * size <= parts.len() && parts.len() <= 40 {
        let mut ix: Vec<usize> = (0..size).collect();
        let mut hit = false;
        loop {
            tries -= 1;
            if tries == 0 || late() {
                o.push(p);
                return o;
            }
            let s: Vec<T> = ix.iter().map(|i| parts[*i].clone()).collect();
            if let Some(g) = test(&prod(&s)).filter(|g| g.as_const().is_none()) {
                if let Some(q) = p.div_exact(&g) {
                    o.push(g);
                    p = q;
                    let mut k = 0;
                    parts.retain(|_| { k += 1; !ix.contains(&(k - 1)) });
                    hit = true;
                    break;
                }
            }
            // Next subset in order.
            let Some(j) = (0..size).rev().find(|j| ix[*j] + size - j < parts.len()) else { break };
            ix[j] += 1;
            (j + 1..size).for_each(|k| ix[k] = ix[k - 1] + 1);
        }
        if !hit {
            size += 1;
        }
    }
    if p.as_const().is_none() {
        o.push(p);
    }
    o
}
/// Exact k-th root of a polynomial.
pub fn root_of(p: &Poly, k: u32) -> Option<Poly> {
    if p.is_zero() {
        return Some(p.clone());
    }
    let iroot = |x: &Int| { let r = x.abs().root(k); (r.pow(k) == x.abs() && (!x.is_neg() || k % 2 == 1)).then(|| if x.is_neg() { -&r } else { r }) };
    if let Some(c) = p.as_const() {
        return Some(Poly::constant(p.n, Rat::new(iroot(&c.n)?, iroot(&c.d)?)));
    }
    let (c, q) = p.primitive();
    let c = Rat::new(iroot(&c.n)?, iroot(&c.d)?);
    let mut r = Poly::constant(p.n, c);
    let i = (0..p.n).find(|i| q.deg(*i) > 0)?;
    let cont = q.content(i);
    let main = q.div_exact(&cont)?;
    if cont.as_const().is_none() {
        r = r.mul(&root_of(&cont, k)?);
    }
    for (f, m) in square_free(&main, i) {
        if m % k != 0 {
            return None;
        }
        r = r.mul(&f.powu(m / k)?);
    }
    (r.powu(k)? == *p).then_some(r)
}

// Univariate integer polynomials, lowest coefficient first.
fn umul(a: &[Int], b: &[Int]) -> Vec<Int> {
    let mut o = vec![Int::ZERO; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            o[i + j] = &o[i + j] + &(x * y);
        }
    }
    o
}
// Polynomials over the integers mod p.
type Mp = Vec<u64>;
fn mtrim(mut a: Mp) -> Mp {
    while a.last() == Some(&0) {
        a.pop();
    }
    a
}
fn minv(a: u64, p: u64) -> u64 {
    mpow(a, p - 2, p)
}
fn mpow(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1;
    b %= p;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}
fn mmul(a: &Mp, b: &Mp, p: u64) -> Mp {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut o = vec![0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            o[i + j] = (o[i + j] + x * y) % p;
        }
    }
    mtrim(o)
}
fn msub(a: &Mp, b: &Mp, p: u64) -> Mp {
    mtrim((0..a.len().max(b.len())).map(|i| (a.get(i).unwrap_or(&0) + p - b.get(i).unwrap_or(&0)) % p).collect())
}
fn mdivrem(a: &Mp, b: &Mp, p: u64) -> (Mp, Mp) {
    let mut r = a.clone();
    if a.len() < b.len() {
        return (vec![], r);
    }
    let inv = minv(b[b.len() - 1], p);
    let mut q = vec![0; a.len() - b.len() + 1];
    for k in (0..q.len()).rev() {
        let c = r[k + b.len() - 1] * inv % p;
        q[k] = c;
        for (j, y) in b.iter().enumerate() {
            r[k + j] = (r[k + j] + p - c * y % p) % p;
        }
    }
    (mtrim(q), mtrim(r))
}
fn mmonic(a: &Mp, p: u64) -> Mp {
    let i = a.last().map_or(1, |c| minv(*c, p));
    a.iter().map(|x| x * i % p).collect()
}
fn mgcd(a: &Mp, b: &Mp, p: u64) -> Mp {
    let (mut a, mut b) = (a.clone(), b.clone());
    while !b.is_empty() {
        let r = mdivrem(&a, &b, p).1;
        a = std::mem::replace(&mut b, r);
    }
    mmonic(&a, p)
}
/// (s, t) with s*a + t*b = 1.
fn mext(a: &Mp, b: &Mp, p: u64) -> (Mp, Mp) {
    let (mut r0, mut r1, mut s0, mut s1, mut t0, mut t1) = (a.clone(), b.clone(), vec![1], vec![], vec![], vec![1]);
    while !r1.is_empty() {
        let (q, r) = mdivrem(&r0, &r1, p);
        let (s, t) = (msub(&s0, &mmul(&q, &s1, p), p), msub(&t0, &mmul(&q, &t1, p), p));
        (r0, r1, s0, s1, t0, t1) = (r1, r, s1, s, t1, t);
    }
    let i = vec![minv(r0[0], p)];
    (mmul(&s0, &i, p), mmul(&t0, &i, p))
}
/// Monic irreducible factors of a monic square-free polynomial mod p (Cantor-Zassenhaus).
fn mfactor(f: &Mp, p: u64) -> Vec<Mp> {
    let powmod = |b: &Mp, e: u64, m: &Mp| {
        let (mut r, mut b, mut e) = (vec![1], mdivrem(b, m, p).1, e);
        while e > 0 {
            if e & 1 == 1 {
                r = mdivrem(&mmul(&r, &b, p), m, p).1;
            }
            b = mdivrem(&mmul(&b, &b, p), m, p).1;
            e >>= 1;
        }
        r
    };
    let mut o = vec![];
    let (mut f, mut h, mut d) = (f.clone(), vec![0, 1], 0);
    let mut seed = 1u64;
    while f.len() > 1 {
        d += 1;
        if 2 * d >= f.len() {
            o.push(f);
            break;
        }
        h = powmod(&h, p, &f);
        let g = mgcd(&msub(&h, &vec![0, 1], p), &f, p);
        if g.len() < 2 {
            continue;
        }
        f = mdivrem(&f, &g, p).0;
        h = mdivrem(&h, &f, p).1;
        // g is a product of factors of degree d
        let mut todo = vec![g];
        while let Some(g) = todo.pop() {
            if g.len() == d + 1 {
                o.push(g);
                continue;
            }
            let a: Mp = mtrim((0..g.len() - 1).map(|_| { seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (seed >> 33) % p }).collect());
            // a^((p^d-1)/2) = (a^(1+p+...+p^(d-1)))^((p-1)/2)
            let (mut t, mut b) = (mdivrem(&a, &g, p).1, mdivrem(&a, &g, p).1);
            for _ in 1..d {
                b = powmod(&b, p, &g);
                t = mdivrem(&mmul(&t, &b, p), &g, p).1;
            }
            let t = msub(&powmod(&t, (p - 1) / 2, &g), &vec![1], p);
            let u = if t.is_empty() { t } else { mgcd(&t, &g, p) };
            if u.len() > 1 && u.len() < g.len() {
                todo.push(mdivrem(&g, &u, p).0);
                todo.push(u);
            } else {
                todo.push(g);
            }
        }
    }
    o
}
/// Irreducible factors of a primitive square-free integer polynomial.
fn zassenhaus(f: &[Int]) -> Vec<Vec<Int>> {
    let nd = f.len() - 1;
    if nd <= 1 || nd > 130 {
        return vec![f.to_vec()];
    }
    let lc = f[nd].clone();
    let red = |p: u64| -> Mp { mtrim(f.iter().map(|c| c.modulo(&Int::S(p as i64)).small().unwrap() as u64).collect()) };
    let mut best: Option<(u64, Vec<Mp>)> = None;
    let mut tried = 0;
    for p in (13..5000u64).step_by(2).filter(|p| (3..).step_by(2).take_while(|d| d * d <= *p).all(|d| p % d != 0)) {
        let g = red(p);
        if g.len() != nd + 1 {
            continue;
        }
        let g = mmonic(&g, p);
        let d = mtrim((1..g.len()).map(|i| g[i] * (i as u64 % p) % p).collect());
        if d.is_empty() || mgcd(&g, &d, p).len() != 1 {
            continue;
        }
        let v = mfactor(&g, p);
        if v.len() == 1 {
            return vec![f.to_vec()];
        }
        if best.as_ref().is_none_or(|b| v.len() < b.1.len()) {
            best = Some((p, v));
        }
        tried += 1;
        if tried == 4 || late() {
            break;
        }
    }
    let Some((p, v)) = best else { return vec![f.to_vec()] };
    // Any factor has coefficients below this bound.
    let norm = f.iter().map(|c| c.abs()).max().unwrap();
    let bound = &(&norm * &lc.abs()).shl(nd + 2) * &Int::S(nd as i64 + 1);
    let mut k = 1;
    let mut m = Int::S(p as i64);
    while m < bound {
        m = &m * &Int::S(p as i64);
        k += 1;
    }
    let inv = inverse(&lc, &m);
    let monic: Vec<Int> = f.iter().map(|c| (c * &inv).modulo(&m)).collect();
    let lifted = lift(&monic, &v, p, k, &m);
    let half = m.shr(1);
    let whole = Poly::from_coeffs(1, 0, &f.iter().map(|c| Poly::constant(1, Rat::int(c.clone()))).collect::<Vec<_>>());
    let r = combine(whole, lifted, |s| s.iter().fold(vec![lc.modulo(&m)], |a, b| umul(&a, b).iter().map(|c| c.modulo(&m)).collect()), &|g: &Vec<Int>| {
        let c: Vec<Poly> = g.iter().map(|c| Poly::constant(1, Rat::int(if *c > half { c - &m } else { c.clone() }))).collect();
        Some(Poly::from_coeffs(1, 0, &c).primitive().1)
    });
    r.iter().map(|g| g.primitive().1.coeffs(0).iter().map(|c| c.as_const().unwrap().n).collect()).collect()
}
fn inverse(a: &Int, m: &Int) -> Int {
    let (mut r0, mut r1, mut s0, mut s1) = (m.clone(), a.modulo(m), Int::ZERO, Int::ONE);
    while !r1.is_zero() {
        let (q, r) = r0.divrem(&r1);
        let s = &s0 - &(&q * &s1);
        (r0, r1, s0, s1) = (r1, r, s1, s);
    }
    s0.modulo(m)
}
/// Hensel lifting of monic factors from mod p to mod m = p^k.
fn lift(f: &[Int], v: &[Mp], p: u64, k: usize, m: &Int) -> Vec<Vec<Int>> {
    if v.len() == 1 {
        return vec![f.to_vec()];
    }
    let g0 = v[0].clone();
    let h0 = v[1..].iter().fold(vec![1], |a, b| mmul(&a, b, p));
    let (s, t) = mext(&g0, &h0, p);
    let up = |a: &Mp| -> Vec<Int> { a.iter().map(|x| Int::S(*x as i64)).collect() };
    let (mut g, mut h) = (up(&g0), up(&h0));
    let ip = Int::S(p as i64);
    let mut q = ip.clone();
    for _ in 1..k {
        let gh = umul(&g, &h);
        let e: Mp = mtrim((0..f.len()).map(|i| (&f[i] - gh.get(i).unwrap_or(&Int::ZERO)).divrem(&q).0.modulo(&ip).small().unwrap() as u64).collect());
        // f - g h = q e;  g += q (t e mod g), h += q (s e + quotient * h)
        let (c, dg) = mdivrem(&mmul(&t, &e, p), &g0, p);
        let ch = mmul(&c, &h0, p);
        let se = mmul(&s, &e, p);
        let dh = mtrim((0..se.len().max(ch.len())).map(|i| (se.get(i).unwrap_or(&0) + ch.get(i).unwrap_or(&0)) % p).collect());
        let bump = |a: &mut Vec<Int>, d: &Mp| d.iter().enumerate().for_each(|(i, x)| a[i] = &a[i] + &(&q * &Int::S(*x as i64)));
        bump(&mut g, &dg);
        bump(&mut h, &dh);
        q = &q * &ip;
    }
    let norm = |a: Vec<Int>| a.iter().map(|x| x.modulo(m)).collect::<Vec<_>>();
    let mut o = vec![norm(g)];
    o.extend(lift(&norm(h), &v[1..], p, k, m));
    o
}

// ---- expressions as quotients of polynomials ----

/// The irreducible parts of some expressions, used as variables of polynomials.
pub struct Ctx {
    pub gens: Vec<S>,
    /// (base, unit of the exponent) -> position and the denominator taken out of the exponent.
    fam: BTreeMap<(S, S), (usize, Int)>,
    /// g^k = polynomial, for roots.
    rel: Vec<Option<(u32, Poly)>>,
}
/// A power or exponential as (base, unit) with rational multiples, and what is left.
fn family(e: &S) -> Option<Vec<((S, S), Rat)>> {
    let one = n(1);
    let real = |c: &Cx| match &c.re { Q(r) if c.is_real() => Some(r.clone()), _ => None };
    match &**e {
        Sx::Num(_) | Sx::Add(_) | Sx::Mul(_) => None,
        Sx::Fun(f, a) if &**f == "exp" => Some(
            a[0].terms().iter().map(|t| {
                let (c, r) = split(t);
                match (real(&c), &c.im) {
                    (Some(q), _) => ((self::f("exp", &one), r), q),
                    (None, Q(i)) if c.re.is_zero() => ((self::f("exp", &one), im() * r), i.clone()),
                    _ => ((self::f("exp", &one), t.clone()), Rat::one()),
                }
            }).collect(),
        ),
        Sx::Pow(b, x) => {
            if x.int().is_some() {
                return if matches!(**b, Sx::Num(_) | Sx::Add(_) | Sx::Mul(_)) { None } else { Some(vec![((b.clone(), one), x.rat().unwrap().clone())]) };
            }
            if let (Some(r), Some(k)) = (b.rat(), x.rat()) {
                let mut m = Radicals::new();
                add_radical(&mut m, r, k);
                return Some(m.into_iter().map(|(p, k)| ((rat(Rat::int(p)), one.clone()), k)).collect());
            }
            Some(x.terms().iter().map(|t| { let (c, r) = split(t); match real(&c) { Some(q) => ((b.clone(), r), q), None => ((b.clone(), t.clone()), Rat::one()) } }).collect())
        }
        _ => Some(vec![((e.clone(), one), Rat::one())]),
    }
}
impl Ctx {
    /// Collect the parts of `es`; those in `first` get the leading positions.
    pub fn new(es: &[&S], first: &[S], trig: bool) -> Option<Ctx> {
        fn walk(e: &S, m: &mut BTreeMap<(S, S), Int>, i: &mut bool) -> Option<()> {
            if let Sx::Num(c) = &**e {
                *i |= !c.is_real();
                return c.exact().then_some(());
            }
            match family(e) {
                Some(v) => {
                    for (k, r) in v {
                        let l = m.entry(k.clone()).or_insert(Int::ONE);
                        *l = &*l * &r.d.divrem(&l.gcd(&r.d)).0;
                        // The base of a root takes part in the arithmetic too.
                        if !r.is_int() && matches!(*k.0, Sx::Add(_)) {
                            walk(&k.0, m, i)?;
                        }
                    }
                }
                None => match &**e {
                    Sx::Pow(b, _) => walk(b, m, i)?,
                    _ => e.kids().iter().try_for_each(|x| walk(x, m, i))?,
                },
            }
            (m.len() <= 40).then_some(())
        }
        let mut m = BTreeMap::new();
        let mut i = false;
        first.iter().chain(es.iter().copied()).try_for_each(|e| walk(e, &mut m, &mut i))?;
        let mut c = Ctx { gens: vec![], fam: BTreeMap::new(), rel: vec![] };
        let rank = |k: &(S, S)| first.iter().position(|x| *x == k.0).unwrap_or(if k.0.cx().is_some() { usize::MAX } else { first.len() });
        let mut keys: Vec<((S, S), Int)> = m.into_iter().collect();
        keys.sort_by_key(|(k, _)| rank(k));
        for (k, l) in keys {
            let x = &k.1 * rat(Rat::new(Int::ONE, l.clone()));
            c.gens.push(if k.0.arg("exp").is_some() { f("exp", &x) } else { pow(&k.0, &x) });
            c.fam.insert(k, (c.gens.len() - 1, l));
        }
        if i {
            c.gens.push(im());
            c.fam.insert((im(), n(1)), (c.gens.len() - 1, Int::ONE));
        }
        let len = c.gens.len();
        c.rel = vec![None; len];
        if i {
            c.rel[len - 1] = Some((2, Poly::constant(len, Rat::int(-1))));
        }
        let fam: Vec<_> = c.fam.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for ((b, u), (g, l)) in fam {
            if u.is_one() && b.rat().is_some() {
                c.rel[g] = Some((l.small()? as u32, Poly::constant(len, b.rat()?.clone())));
            } else if u.is_one() && !l.is_one() && matches!(*b, Sx::Add(_)) {
                if let Some((p, d)) = c.conv(&b) {
                    c.rel[g] = d.as_const().map(|d| (l.small().unwrap_or(1) as u32, p.scale(&d.inv())));
                }
            } else if trig {
                // sin^2 = 1 - cos^2
                let pair = [("sin", "cos", -1), ("cosh", "sinh", 1)].into_iter().find_map(|(a, o, s)| Some((c.fam.get(&(f(o, b.arg(a)?), n(1)))?.0, s)));
                if let Some((o, s)) = pair {
                    c.rel[g] = Some((2, Poly::constant(len, Rat::one()).add(&Poly::gen(len, o, 2).scale(&Rat::int(s)))));
                }
            }
        }
        Some(c)
    }
    fn constant(&self, r: Rat) -> Poly {
        Poly::constant(self.gens.len(), r)
    }
    /// Numerator and denominator, not reduced.
    pub fn conv(&self, e: &S) -> Option<(Poly, Poly)> {
        let one = || self.constant(Rat::one());
        if let Sx::Num(c) = &**e {
            let (Q(a), Q(b)) = (&c.re, &c.im) else { return None };
            let p = self.constant(a.clone());
            return Some((if b.is_zero() { p } else { p.add(&Poly::gen(self.gens.len(), self.fam[&(im(), n(1))].0, 1).scale(b)) }, one()));
        }
        if let Some(v) = family(e) {
            let mut o = (one(), one());
            for (k, r) in v {
                let (g, l) = self.fam.get(&k)?;
                let m = (&r * &Rat::int(l.clone())).small()?;
                if m.abs() > 500 {
                    return None;
                }
                let p = Poly::gen(self.gens.len(), *g, m.unsigned_abs() as u32);
                if m > 0 { o.0 = o.0.mul(&p) } else { o.1 = o.1.mul(&p) }
            }
            return Some((self.reduce(&o.0)?, self.reduce(&o.1)?));
        }
        match &**e {
            Sx::Add(v) => {
                let mut o = (Poly::zero(self.gens.len()), one());
                for x in v {
                    let (a, b) = self.conv(x)?;
                    if b == o.1 {
                        o.0 = o.0.add(&a);
                        continue;
                    }
                    let g = gcd(&o.1, &b);
                    let (p, q) = (o.1.div_exact(&g)?, b.div_exact(&g)?);
                    o = (self.times(&o.0, &q)?.add(&self.times(&a, &p)?), self.times(&o.1, &q)?);
                }
                Some(o)
            }
            Sx::Mul(v) => v.iter().try_fold((one(), one()), |o, x| {
                let (a, b) = self.conv(x)?;
                Some((self.times(&o.0, &a)?, self.times(&o.1, &b)?))
            }),
            Sx::Pow(b, k) => {
                let k = k.int().filter(|k| k.abs() <= 200)?;
                let (mut a, mut b) = self.conv(b)?;
                if k < 0 {
                    (a, b) = (b, a);
                }
                let up = |p: &Poly| (0..k.unsigned_abs()).try_fold(one(), |r, _| self.times(&r, p));
                Some((up(&a)?, up(&b)?)).filter(|r| !r.1.is_zero())
            }
            _ => None,
        }
    }
    pub fn times(&self, a: &Poly, b: &Poly) -> Option<Poly> {
        self.reduce(&a.mul_lim(b)?)
    }
    /// Apply the relations of the roots.
    pub fn reduce(&self, p: &Poly) -> Option<Poly> {
        let mut p = p.clone();
        for _ in 0..50 {
            let Some((i, (k, r))) = self.rel.iter().enumerate().filter_map(|(i, r)| r.as_ref().map(|r| (i, r))).find(|(i, r)| p.deg(*i) >= r.0) else { return Some(p) };
            let c = p.coeffs(i);
            let mut o = Poly::zero(p.n);
            let mut pw = Poly::constant(p.n, Rat::one());
            for (j, part) in c.chunks(*k as usize).enumerate() {
                if j > 0 {
                    pw = pw.mul_lim(r)?;
                }
                o = o.add(&Poly::from_coeffs(p.n, i, part).mul_lim(&pw)?);
            }
            p = o;
        }
        None
    }
    /// Cancel common factors and make the denominator free of numeric square roots.
    pub fn cancel(&self, a: Poly, b: Poly) -> Option<(Poly, Poly)> {
        let (mut a, mut b) = (a, b);
        if b.is_zero() {
            return None;
        }
        for i in 0..self.gens.len() {
            if self.gens[i].base_exp().0.cx().is_none() || !matches!(self.rel[i], Some((2, _))) || b.deg(i) == 0 {
                continue;
            }
            let c = b.coeffs(i);
            let m = Poly::from_coeffs(b.n, i, &[c[0].clone(), c[1].scale(&Rat::int(-1))]);
            a = self.times(&a, &m)?;
            b = self.times(&b, &m)?;
            if b.is_zero() {
                return None;
            }
        }
        let g = gcd(&a, &b);
        let (a, b) = (a.div_exact(&g)?, b.div_exact(&g)?);
        let (c, b) = b.primitive();
        let (d, a) = a.primitive();
        let c = &d / &c;
        Some((a.scale(&Rat::int(c.n)), b.scale(&Rat::int(c.d))))
    }
    pub fn back(&self, p: &Poly) -> S {
        add(p.t.iter().map(|(m, c)| {
            let mut v = vec![rat(c.clone())];
            v.extend(m.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, k)| self.gens[i].powi(*k as i64)));
            mul(v)
        }).collect())
    }
    /// Product of powers of irreducible factors.
    pub fn back_factored(&self, p: &Poly) -> S {
        let (c, v) = factor(p);
        let mut o = vec![rat(c)];
        o.extend(v.iter().map(|(f, k)| self.back(f).powi(*k as i64)));
        mul(o)
    }
}
/// Numerator and denominator without common factors.
pub fn quotient(e: &S, trig: bool) -> Option<(Ctx, Poly, Poly)> {
    let c = Ctx::new(&[e], &[], trig)?;
    let (a, b) = c.conv(e)?;
    let (a, b) = c.cancel(a, b)?;
    Some((c, a, b))
}
pub fn numden(e: &S) -> (S, S) {
    quotient(e, false).map_or_else(|| (e.clone(), n(1)), |(c, a, b)| (c.back(&a), c.back(&b)))
}

/// Multiply out products and powers of sums.
pub fn expand(e: &S) -> S {
    let e = match &**e {
        Sx::Num(_) | Sx::Const(_) | Sx::Var(_) => return e.clone(),
        Sx::Fun(f, _) if matches!(&**f, "root" | "int" | "diff" | "subs" | "limit") => return e.clone(),
        _ => e.map(&mut expand),
    };
    match &*e {
        Sx::Mul(v) if v.iter().any(|x| matches!(**x, Sx::Add(_)) || matches!(&**x, Sx::Pow(b, k) if matches!(**b, Sx::Add(_)) && k.int().is_some())) => {
            let mut o = vec![n(1)];
            for x in v {
                let t = expand_pow(x).terms();
                if o.len() * t.len() > MAX_TERMS || late() {
                    return e.clone();
                }
                o = if t.len() == 1 { o.iter().map(|a| a * &t[0]).collect() } else { add(o.iter().flat_map(|a| t.iter().map(move |b| a * b)).collect()).terms() };
            }
            // Products of roots may have produced new sums.
            add(o)
        }
        Sx::Pow(..) => expand_pow(&e),
        _ => e,
    }
}
fn expand_pow(e: &S) -> S {
    let Sx::Pow(b, k) = &**e else { return e.clone() };
    let (Sx::Add(v), Some(m)) = (&**b, k.int()) else { return e.clone() };
    if m < 0 {
        let d = expand_pow(&pow(b, &n(-m)));
        return pow(&d, &n(-1));
    }
    // Number of terms of the result, at most.
    let count = (0..v.len() as i64 - 1).fold(1f64, |a, i| a * (m + i + 1) as f64 / (i + 1) as f64);
    if count > 5000.0 || m > 1000 {
        return e.clone();
    }
    let times = |a: &S, b: &S| add(a.terms().iter().flat_map(|x| b.terms().into_iter().map(move |y| x * y)).collect());
    let mut r = n(1);
    for _ in 0..m {
        if late() {
            return e.clone();
        }
        r = times(&r, b);
    }
    r
}
/// Coefficients of a polynomial in x, lowest first; they may contain anything without x.
pub fn coeffs_in(e: &S, x: &S) -> Option<Vec<S>> {
    if !depends(e, x) {
        return Some(vec![e.clone()]);
    }
    let mut c: Vec<Vec<S>> = vec![];
    for t in expand(e).terms() {
        let (mut k, mut r) = (0, vec![]);
        for y in t.factors() {
            let (b, p) = y.base_exp();
            if b == *x {
                k = p.int().filter(|k| (0..=2000).contains(k))? as usize;
            } else if depends(&y, x) {
                return None;
            } else {
                r.push(y);
            }
        }
        if c.len() <= k {
            c.resize(k + 1, vec![]);
        }
        c[k].push(mul(r));
    }
    let mut c: Vec<S> = c.into_iter().map(add).collect();
    while c.len() > 1 && c[c.len() - 1].is_zero() {
        c.pop();
    }
    Some(c)
}
pub fn from_coeffs(c: &[S], x: &S) -> S {
    add(c.iter().enumerate().map(|(k, c)| c * x.powi(k as i64)).collect())
}
