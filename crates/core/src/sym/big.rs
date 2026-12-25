//! Exact integers and rationals of any size, and binary floating point of chosen precision.
use std::cmp::Ordering;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// `B` (sign, limbs) is used only for values outside i64, so equality can be derived.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Int {
    S(i64),
    B(bool, Vec<u32>),
}
use Int::*;

fn trim(v: &mut Vec<u32>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}
fn mag(x: u128) -> Vec<u32> {
    let mut v: Vec<u32> = (0..4).map(|k| (x >> (32 * k)) as u32).collect();
    trim(&mut v);
    v
}
fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}
fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (a, b) = if a.len() < b.len() { (b, a) } else { (a, b) };
    let mut o = Vec::with_capacity(a.len() + 1);
    let mut c = 0u64;
    for i in 0..a.len() {
        c += a[i] as u64 + b.get(i).copied().unwrap_or(0) as u64;
        o.push(c as u32);
        c >>= 32;
    }
    if c > 0 {
        o.push(c as u32);
    }
    o
}
/// a - b for a >= b.
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut o = Vec::with_capacity(a.len());
    let mut c = 0i64;
    for i in 0..a.len() {
        c += a[i] as i64 - b.get(i).copied().unwrap_or(0) as i64;
        o.push(c as u32);
        c >>= 32;
    }
    trim(&mut o);
    o
}
fn mul_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut o = vec![0u32; a.len() + b.len()];
    for (i, x) in a.iter().enumerate() {
        let mut c = 0u64;
        for (j, y) in b.iter().enumerate() {
            c += *x as u64 * *y as u64 + o[i + j] as u64;
            o[i + j] = c as u32;
            c >>= 32;
        }
        o[i + b.len()] = c as u32;
    }
    trim(&mut o);
    o
}
fn shl_mag(a: &[u32], n: usize) -> Vec<u32> {
    let (w, s) = (n / 32, n % 32);
    let mut o = vec![0u32; w];
    let mut c = 0u64;
    for x in a {
        c |= (*x as u64) << s;
        o.push(c as u32);
        c >>= 32;
    }
    o.push(c as u32);
    trim(&mut o);
    o
}
fn shr_mag(a: &[u32], n: usize) -> Vec<u32> {
    let (w, s) = (n / 32, n % 32);
    let mut o: Vec<u32> = (w..a.len()).map(|i| ((a[i] as u64 | (a.get(i + 1).copied().unwrap_or(0) as u64) << 32) >> s) as u32).collect();
    trim(&mut o);
    o
}
/// Knuth's algorithm D.
fn divrem_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if cmp_mag(a, b) == Ordering::Less {
        return (vec![], a.to_vec());
    }
    if b.len() == 1 {
        let (d, mut r) = (b[0] as u64, 0u64);
        let mut q = vec![0u32; a.len()];
        for i in (0..a.len()).rev() {
            r = r << 32 | a[i] as u64;
            q[i] = (r / d) as u32;
            r %= d;
        }
        trim(&mut q);
        return (q, mag(r as u128));
    }
    let s = b[b.len() - 1].leading_zeros() as usize;
    let b = shl_mag(b, s);
    let mut a = shl_mag(a, s);
    a.push(0);
    let n = b.len();
    while a.len() < n + 1 {
        a.push(0);
    }
    let m = a.len() - n;
    let mut q = vec![0u32; m];
    let (b1, b2) = (b[n - 1] as u64, b[n - 2] as u64);
    for j in (0..m).rev() {
        let top = (a[j + n] as u64) << 32 | a[j + n - 1] as u64;
        let (mut qh, mut rh) = (top / b1, top % b1);
        while qh >> 32 != 0 || qh * b2 > (rh << 32 | a[j + n - 2] as u64) {
            qh -= 1;
            rh += b1;
            if rh >> 32 != 0 {
                break;
            }
        }
        let (mut c, mut k) = (0i64, 0u64);
        for i in 0..n {
            k += qh * b[i] as u64;
            c += a[i + j] as i64 - (k as u32) as i64;
            a[i + j] = c as u32;
            c >>= 32;
            k >>= 32;
        }
        c += a[j + n] as i64 - k as i64;
        a[j + n] = c as u32;
        if c < 0 {
            qh -= 1;
            let mut k = 0u64;
            for i in 0..n {
                k += a[i + j] as u64 + b[i] as u64;
                a[i + j] = k as u32;
                k >>= 32;
            }
            a[j + n] = a[j + n].wrapping_add(k as u32);
        }
        q[j] = qh as u32;
    }
    trim(&mut q);
    trim(&mut a);
    (q, shr_mag(&a, s))
}

impl Int {
    pub const ZERO: Int = S(0);
    pub const ONE: Int = S(1);
    fn from_mag(neg: bool, m: Vec<u32>) -> Int {
        if m.len() <= 2 {
            let v = m.first().copied().unwrap_or(0) as i128 | (m.get(1).copied().unwrap_or(0) as i128) << 32;
            let v = if neg { -v } else { v };
            if let Ok(x) = i64::try_from(v) {
                return S(x);
            }
        }
        B(neg, m)
    }
    pub fn from_i128(x: i128) -> Int {
        i64::try_from(x).map_or_else(|_| Int::from_mag(x < 0, mag(x.unsigned_abs())), S)
    }
    fn parts(&self) -> (bool, std::borrow::Cow<'_, [u32]>) {
        match self {
            S(x) => (*x < 0, mag(x.unsigned_abs() as u128).into()),
            B(n, m) => (*n, m.as_slice().into()),
        }
    }
    pub fn is_zero(&self) -> bool {
        *self == S(0)
    }
    pub fn is_one(&self) -> bool {
        *self == S(1)
    }
    pub fn is_neg(&self) -> bool {
        match self {
            S(x) => *x < 0,
            B(n, _) => *n,
        }
    }
    pub fn is_odd(&self) -> bool {
        match self {
            S(x) => x & 1 == 1,
            B(_, m) => m[0] & 1 == 1,
        }
    }
    pub fn abs(&self) -> Int {
        if self.is_neg() { -self } else { self.clone() }
    }
    pub fn small(&self) -> Option<i64> {
        if let S(x) = self { Some(*x) } else { None }
    }
    /// Number of bits of the absolute value.
    pub fn bits(&self) -> usize {
        match self {
            S(x) => 64 - x.unsigned_abs().leading_zeros() as usize,
            B(_, m) => m.len() * 32 - m[m.len() - 1].leading_zeros() as usize,
        }
    }
    pub fn shl(&self, n: usize) -> Int {
        let (s, m) = self.parts();
        Int::from_mag(s, shl_mag(&m, n))
    }
    /// Shift right, rounding toward zero.
    pub fn shr(&self, n: usize) -> Int {
        let (s, m) = self.parts();
        Int::from_mag(s, shr_mag(&m, n))
    }
    /// Quotient toward zero, and remainder with the sign of `self`. The divisor must not be zero.
    pub fn divrem(&self, o: &Int) -> (Int, Int) {
        if let (S(a), S(b)) = (self, o) {
            return (Int::from_i128(*a as i128 / *b as i128), Int::from_i128(*a as i128 % *b as i128));
        }
        let ((sa, a), (sb, b)) = (self.parts(), o.parts());
        let (q, r) = divrem_mag(&a, &b);
        (Int::from_mag(sa != sb, q), Int::from_mag(sa, r))
    }
    /// Non-negative remainder.
    pub fn modulo(&self, o: &Int) -> Int {
        let r = self.divrem(o).1;
        if r.is_neg() { &r + &o.abs() } else { r }
    }
    pub fn gcd(&self, o: &Int) -> Int {
        let (mut a, mut b) = (self.abs(), o.abs());
        loop {
            if let (S(x), S(y)) = (&a, &b) {
                let (mut x, mut y) = (*x, *y);
                while y != 0 {
                    (x, y) = (y, x % y);
                }
                return S(x);
            }
            if b.is_zero() {
                return a;
            }
            let r = a.divrem(&b).1;
            a = std::mem::replace(&mut b, r);
        }
    }
    pub fn pow(&self, mut n: u32) -> Int {
        let (mut r, mut b) = (S(1), self.clone());
        while n > 0 {
            if n & 1 == 1 {
                r = &r * &b;
            }
            n >>= 1;
            if n > 0 {
                b = &b * &b;
            }
        }
        r
    }
    /// Largest integer whose k-th power does not exceed `self` (which is not negative).
    pub fn root(&self, k: u32) -> Int {
        if self.is_zero() || k == 1 {
            return self.clone();
        }
        let mut x = S(1).shl(self.bits() / k as usize + 1);
        loop {
            // Newton's iteration from above.
            let y = &(&(&S(k as i64 - 1) * &x) + &self.divrem(&x.pow(k - 1)).0).divrem(&S(k as i64)).0;
            if *y >= x {
                return x;
            }
            x = y.clone();
        }
    }
    pub fn to_f64(&self) -> f64 {
        match self {
            S(x) => *x as f64,
            B(..) => {
                // Keep a sticky bit so that rounding stays correct.
                let k = self.bits() - 64;
                let top = self.abs().shr(k);
                let sticky = top.shl(k) != self.abs();
                let (_, m) = top.parts();
                let v = m[0] as u64 | (m[1] as u64) << 32 | sticky as u64;
                let r = v as f64 * 2f64.powi(k.min(2000) as i32);
                if self.is_neg() { -r } else { r }
            }
        }
    }
    pub fn parse(s: &str) -> Option<Int> {
        let (n, d) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
        if d.is_empty() || !d.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mut r = S(0);
        for c in d.as_bytes().chunks(9) {
            let v: i64 = std::str::from_utf8(c).ok()?.parse().ok()?;
            r = &(&r * &S(10i64.pow(c.len() as u32))) + &S(v);
        }
        Some(if n { -&r } else { r })
    }
}
impl std::fmt::Display for Int {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let B(neg, m) = self else {
            let S(x) = self else { unreachable!() };
            return write!(f, "{x}");
        };
        let (mut m, mut p) = (m.clone(), vec![]);
        while !m.is_empty() {
            let (q, r) = divrem_mag(&m, &[1_000_000_000]);
            p.push(r.first().copied().unwrap_or(0));
            m = q;
        }
        if *neg {
            write!(f, "-")?;
        }
        write!(f, "{}", p.pop().unwrap_or(0))?;
        p.iter().rev().try_for_each(|x| write!(f, "{x:09}"))
    }
}
impl From<i64> for Int {
    fn from(x: i64) -> Int {
        S(x)
    }
}
impl Ord for Int {
    fn cmp(&self, o: &Int) -> Ordering {
        if let (S(a), S(b)) = (self, o) {
            return a.cmp(b);
        }
        match (self.is_neg(), o.is_neg()) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (n, _) => {
                let c = cmp_mag(&self.parts().1, &o.parts().1);
                if n { c.reverse() } else { c }
            }
        }
    }
}
impl PartialOrd for Int {
    fn partial_cmp(&self, o: &Int) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Neg for &Int {
    type Output = Int;
    fn neg(self) -> Int {
        match self {
            S(x) => Int::from_i128(-(*x as i128)),
            B(n, m) => Int::from_mag(!n, m.clone()),
        }
    }
}
impl Add for &Int {
    type Output = Int;
    fn add(self, o: &Int) -> Int {
        if let (S(a), S(b)) = (self, o) {
            return Int::from_i128(*a as i128 + *b as i128);
        }
        let ((sa, a), (sb, b)) = (self.parts(), o.parts());
        if sa == sb {
            return Int::from_mag(sa, add_mag(&a, &b));
        }
        match cmp_mag(&a, &b) {
            Ordering::Less => Int::from_mag(sb, sub_mag(&b, &a)),
            _ => Int::from_mag(sa, sub_mag(&a, &b)),
        }
    }
}
impl Sub for &Int {
    type Output = Int;
    fn sub(self, o: &Int) -> Int {
        self + &-o
    }
}
impl Mul for &Int {
    type Output = Int;
    fn mul(self, o: &Int) -> Int {
        if let (S(a), S(b)) = (self, o) {
            return Int::from_i128(*a as i128 * *b as i128);
        }
        let ((sa, a), (sb, b)) = (self.parts(), o.parts());
        Int::from_mag(sa != sb, mul_mag(&a, &b))
    }
}

/// Rational number in lowest terms with a positive denominator.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rat {
    pub n: Int,
    pub d: Int,
}
impl Rat {
    pub fn new(n: Int, d: Int) -> Rat {
        if d.is_one() {
            return Rat { n, d };
        }
        let g = n.gcd(&d);
        let (mut n, mut d) = if g.is_one() { (n, d) } else { (n.divrem(&g).0, d.divrem(&g).0) };
        if d.is_neg() {
            (n, d) = (-&n, -&d);
        }
        Rat { n, d }
    }
    pub fn int(n: impl Into<Int>) -> Rat {
        Rat { n: n.into(), d: S(1) }
    }
    pub fn of(n: i64, d: i64) -> Rat {
        Rat::new(S(n), S(d))
    }
    pub fn zero() -> Rat {
        Rat::int(0)
    }
    pub fn one() -> Rat {
        Rat::int(1)
    }
    pub fn is_zero(&self) -> bool {
        self.n.is_zero()
    }
    pub fn is_one(&self) -> bool {
        self.n.is_one() && self.d.is_one()
    }
    pub fn is_neg(&self) -> bool {
        self.n.is_neg()
    }
    pub fn is_int(&self) -> bool {
        self.d.is_one()
    }
    pub fn small(&self) -> Option<i64> {
        if self.is_int() { self.n.small() } else { None }
    }
    pub fn abs(&self) -> Rat {
        Rat { n: self.n.abs(), d: self.d.clone() }
    }
    pub fn inv(&self) -> Rat {
        if self.n.is_neg() { Rat { n: -&self.d, d: -&self.n } } else { Rat { n: self.d.clone(), d: self.n.clone() } }
    }
    pub fn floor(&self) -> Int {
        let (q, r) = self.n.divrem(&self.d);
        if r.is_neg() { &q - &S(1) } else { q }
    }
    pub fn pow(&self, k: i64) -> Rat {
        let m = k.unsigned_abs() as u32;
        let r = Rat { n: self.n.pow(m), d: self.d.pow(m) };
        if k < 0 { r.inv() } else { r }
    }
    pub fn to_f64(&self) -> f64 {
        if let (S(a), S(b)) = (&self.n, &self.d) {
            if a.unsigned_abs() < 1 << 53 && *b < 1 << 53 {
                return *a as f64 / *b as f64;
            }
        }
        let k = 66 + self.d.bits() as i64 - self.n.bits() as i64;
        let (n, d) = if k > 0 { (self.n.shl(k as usize), self.d.clone()) } else { (self.n.clone(), self.d.shl(-k as usize)) };
        let (q, r) = n.divrem(&d);
        // The lowest bit records whether anything was cut off.
        let q = &q.shl(1) + &S(if r.is_zero() { 0 } else if n.is_neg() { -1 } else { 1 });
        let (a, b) = ((-k - 1).clamp(-2200, 2200) as i32, q.to_f64());
        b * 2f64.powi(a / 2) * 2f64.powi(a - a / 2)
    }
    /// Exact value of a finite double.
    pub fn from_f64(x: f64) -> Rat {
        let b = x.abs().to_bits();
        let e = (b >> 52) as i64;
        let m = (b & ((1 << 52) - 1)) as i64 | if e > 0 { 1 << 52 } else { 0 };
        let k = e.max(1) - 1075;
        let m = S(if x < 0.0 { -m } else { m });
        if k >= 0 { Rat::int(m.shl(k as usize)) } else { Rat::new(m, S(1).shl(-k as usize)) }
    }
    /// `1.25e-3`
    pub fn parse(s: &str) -> Option<Rat> {
        let (m, e) = match s.find(['e', 'E', 'd', 'D']) {
            Some(i) => (&s[..i], s[i + 1..].trim_start_matches('+').parse::<i64>().ok()?),
            None => (s, 0),
        };
        let (a, b) = m.split_once('.').unwrap_or((m, ""));
        let e = e - b.len() as i64;
        if e.abs() > 5000 {
            return None;
        }
        let n = Int::parse(&format!("{a}{b}"))?;
        Some(if e >= 0 { Rat::int(&n * &S(10).pow(e as u32)) } else { Rat::new(n, S(10).pow(-e as u32)) })
    }
}
impl From<i64> for Rat {
    fn from(x: i64) -> Rat {
        Rat::int(x)
    }
}
impl std::fmt::Display for Rat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_int() { write!(f, "{}", self.n) } else { write!(f, "{}/{}", self.n, self.d) }
    }
}
impl Ord for Rat {
    fn cmp(&self, o: &Rat) -> Ordering {
        if self.d == o.d { self.n.cmp(&o.n) } else { (&self.n * &o.d).cmp(&(&o.n * &self.d)) }
    }
}
impl PartialOrd for Rat {
    fn partial_cmp(&self, o: &Rat) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Neg for &Rat {
    type Output = Rat;
    fn neg(self) -> Rat {
        Rat { n: -&self.n, d: self.d.clone() }
    }
}
impl Add for &Rat {
    type Output = Rat;
    fn add(self, o: &Rat) -> Rat {
        if self.d == o.d {
            return if self.d.is_one() { Rat::int(&self.n + &o.n) } else { Rat::new(&self.n + &o.n, self.d.clone()) };
        }
        Rat::new(&(&self.n * &o.d) + &(&o.n * &self.d), &self.d * &o.d)
    }
}
impl Sub for &Rat {
    type Output = Rat;
    fn sub(self, o: &Rat) -> Rat {
        self + &-o
    }
}
impl Mul for &Rat {
    type Output = Rat;
    fn mul(self, o: &Rat) -> Rat {
        Rat::new(&self.n * &o.n, &self.d * &o.d)
    }
}
impl Div for &Rat {
    type Output = Rat;
    fn div(self, o: &Rat) -> Rat {
        self * &o.inv()
    }
}

/// `m * 2^e`, shown with `p` decimal digits and computed with some more.
#[derive(Clone, Debug)]
pub struct Flt {
    pub m: Int,
    pub e: i64,
    pub p: u32,
}
/// Bits kept for `p` digits.
fn bits(p: u32) -> usize {
    p as usize * 3322 / 1000 + 40
}
impl Flt {
    fn make(m: Int, e: i64, p: u32) -> Flt {
        let k = m.bits();
        if m.is_zero() {
            return Flt { m, e: 0, p };
        }
        if k <= bits(p) {
            return Flt { m, e, p };
        }
        let s = k - bits(p);
        let half = S(if m.is_neg() { -1 } else { 1 }).shl(s - 1);
        Flt { m: (&m + &half).shr(s), e: e + s as i64, p }
    }
    pub fn from_rat(r: &Rat, p: u32) -> Flt {
        let k = bits(p) as i64 + 2 + r.d.bits() as i64 - r.n.bits() as i64;
        let k = k.max(0);
        if r.is_int() {
            return Flt::make(r.n.clone(), 0, p);
        }
        Flt::make(r.n.shl(k as usize).divrem(&r.d).0, -k, p)
    }
    pub fn from_f64(x: f64, p: u32) -> Flt {
        Flt::from_rat(&Rat::from_f64(x), p)
    }
    pub fn int(x: i64, p: u32) -> Flt {
        Flt { m: S(x), e: 0, p }
    }
    pub fn with(&self, p: u32) -> Flt {
        Flt::make(self.m.clone(), self.e, p)
    }
    /// Exact value.
    pub fn rat(&self) -> Rat {
        if self.e >= 0 { Rat::int(self.m.shl(self.e as usize)) } else { Rat::new(self.m.clone(), S(1).shl(-self.e as usize)) }
    }
    pub fn to_f64(&self) -> f64 {
        let x = self.m.to_f64();
        let e = self.e.clamp(-20000, 20000) as i32;
        x * 2f64.powi(e / 2) * 2f64.powi(e - e / 2)
    }
    pub fn is_zero(&self) -> bool {
        self.m.is_zero()
    }
    pub fn is_neg(&self) -> bool {
        self.m.is_neg()
    }
    /// Binary exponent: the value lies in [2^(k-1), 2^k).
    pub fn mag(&self) -> i64 {
        if self.is_zero() { i64::MIN / 4 } else { self.e + self.m.bits() as i64 }
    }
    pub fn abs(&self) -> Flt {
        Flt { m: self.m.abs(), ..*self }
    }
    pub fn scale(&self, k: i64) -> Flt {
        Flt { e: if self.is_zero() { 0 } else { self.e + k }, ..self.clone() }
    }
    /// Integer nearest to `self * 2^w`.
    fn fix(&self, w: usize) -> Int {
        let s = self.e + w as i64;
        if s >= 0 { self.m.shl(s as usize) } else { self.m.shr((-s) as usize) }
    }
    fn unfix(m: Int, w: usize, p: u32) -> Flt {
        Flt::make(m, -(w as i64), p)
    }
    pub fn sqrt(&self) -> Flt {
        let mut k = (2 * bits(self.p) as i64 + 4 - self.m.bits() as i64).max(0);
        if (self.e - k) % 2 != 0 {
            k += 1;
        }
        Flt::make(self.m.shl(k as usize).root(2), (self.e - k) / 2, self.p)
    }
    pub fn pi(p: u32) -> Flt {
        let w = bits(p) + 16;
        Flt::unfix(pi_fix(w), w, p)
    }
    /// None when the exponent is out of reach.
    pub fn exp(&self) -> Option<Flt> {
        if self.mag() > 24 {
            return if self.is_neg() { Some(Flt::int(0, self.p)) } else { None };
        }
        let w = bits(self.p) + 40;
        let l = ln2_fix(w);
        let x = self.fix(w);
        let k = x.divrem(&l).0;
        // Halve the argument, sum the series, square back.
        let h = 8;
        let r = (&x - &(&k * &l)).shr(h);
        let one = S(1).shl(w);
        let (mut t, mut s, mut n) = (one.clone(), one, 1);
        while !t.is_zero() {
            t = (&t * &r).shr(w).divrem(&S(n)).0;
            s = &s + &t;
            n += 1;
        }
        for _ in 0..h {
            s = (&s * &s).shr(w);
        }
        Some(Flt::unfix(s, w, self.p).scale(k.small()?))
    }
    /// Logarithm of a positive number.
    pub fn ln(&self) -> Flt {
        if *self == Flt::int(1, self.p) {
            return Flt::int(0, self.p);
        }
        let w = bits(self.p) + 40;
        let k = self.mag();
        let mut y = Flt { e: self.e - k, ..self.clone() }.fix(w);
        let one = S(1).shl(w);
        let h = 6;
        for _ in 0..h {
            y = y.shl(w).root(2);
        }
        let z = (&y - &one).shl(w).divrem(&(&y + &one)).0;
        let z2 = (&z * &z).shr(w);
        let (mut t, mut s, mut n) = (z.clone(), z, 3);
        while !t.is_zero() {
            t = (&t * &z2).shr(w);
            s = &s + &t.divrem(&S(n)).0;
            n += 2;
        }
        let r = &s.shl(h + 1) + &(&S(k) * &ln2_fix(w));
        // Near 1 the leading digits cancel: use more of them.
        if !r.is_zero() && r.bits() + bits(self.p) < w + 8 && self.p < 4000 {
            return self.with(self.p * 2 + 20).ln().with(self.p);
        }
        Flt::unfix(r, w, self.p)
    }
    pub fn sin_cos(&self) -> (Flt, Flt) {
        let w = bits(self.p) + 40 + self.mag().max(0) as usize;
        let x = self.fix(w);
        let q = pi_fix(w).shr(1);
        // Nearest multiple of pi/2.
        let k = Rat::new(&x.shl(1) + &q, q.shl(1)).floor();
        let r = &x - &(&k * &q);
        let r2 = (&r * &r).shr(w);
        let series = |first: Int, start: i64| {
            let (mut t, mut s, mut n) = (first.clone(), first, start);
            while !t.is_zero() {
                t = -&(&t * &r2).shr(w).divrem(&S(n * (n + 1))).0;
                s = &s + &t;
                n += 2;
            }
            s
        };
        let (s, c) = (series(r.clone(), 2), series(S(1).shl(w), 1));
        let (s, c) = match k.modulo(&S(4)).small() {
            Some(0) => (s, c),
            Some(1) => (c, -&s),
            Some(2) => (-&s, -&c),
            _ => (-&c, s),
        };
        // A result close to zero needs more digits of the argument.
        if self.p < 400 && (s.bits() + bits(self.p) < w || c.bits() + bits(self.p) < w) && !self.is_zero() && self.mag() > -20 {
            let (s, c) = self.with(self.p * 2 + 20).sin_cos();
            return (s.with(self.p), c.with(self.p));
        }
        let small = if self.mag() <= -(bits(self.p) as i64) { self.clone() } else { Flt::unfix(s, w, self.p) };
        (small, Flt::unfix(c, w, self.p))
    }
    pub fn atan(&self) -> Flt {
        if self.mag() < -(bits(self.p) as i64) {
            return self.clone();
        }
        let p = self.p + 10 + (-self.mag()).max(0) as u32 / 3;
        let one = Flt::int(1, p);
        let mut x = self.with(p);
        let big = x.abs() > one;
        if big {
            x = &one / &x;
        }
        for _ in 0..4 {
            x = &x / &(&one + &(&one + &(&x * &x)).sqrt());
        }
        let w = bits(p) + 20;
        let z = x.fix(w);
        let z2 = (&z * &z).shr(w);
        let (mut t, mut s, mut n) = (z.clone(), z, 3);
        while !t.is_zero() {
            t = -&(&t * &z2).shr(w);
            s = &s + &t.divrem(&S(n)).0;
            n += 2;
        }
        let r = Flt::unfix(s, w, p).scale(4);
        let r = if !big {
            r
        } else {
            let h = Flt::pi(p).scale(-1);
            &(if self.is_neg() { -&h } else { h }) - &r
        };
        r.with(self.p)
    }
    /// Digits as MATLAB shows them.
    pub fn text(&self) -> String {
        if self.is_zero() {
            return "0.0".into();
        }
        let p = self.p.max(1) as i64;
        let r = self.rat().abs();
        // Decimal exponent of the leading digit.
        let mut e = ((self.mag() - 1) as f64 * std::f64::consts::LOG10_2).floor() as i64;
        let ten = |k: i64| if k >= 0 { Rat::int(S(10).pow(k as u32)) } else { Rat::int(S(10).pow(-k as u32)).inv() };
        if r >= ten(e + 1) {
            e += 1;
        }
        let round = |e: i64| (&(&r * &ten(p - 1 - e)) + &Rat::of(1, 2)).floor();
        let mut d = round(e).to_string();
        if d.len() as i64 > p {
            e += 1;
            d = round(e).to_string();
        }
        let d = d.trim_end_matches('0');
        let sign = if self.is_neg() { "-" } else { "" };
        let n = d.len() as i64;
        if e < -p || e >= p {
            let rest = if n > 1 { &d[1..] } else { "0" };
            return format!("{sign}{}.{rest}e{}{}", &d[..1], if e < 0 { '-' } else { '+' }, e.abs());
        }
        if e < 0 {
            format!("{sign}0.{}{d}", "0".repeat((-e - 1) as usize))
        } else if n <= e + 1 {
            format!("{sign}{d}{}.0", "0".repeat((e + 1 - n) as usize))
        } else {
            format!("{sign}{}.{}", &d[..e as usize + 1], &d[e as usize + 1..])
        }
    }
}
fn pi_fix(w: usize) -> Int {
    thread_local!(static C: std::cell::RefCell<(usize, Int)> = const { std::cell::RefCell::new((0, S(0))) });
    C.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 < w + 10 {
            // Machin: pi/4 = 4 atan(1/5) - atan(1/239)
            let g = w + 74;
            let at = |x: i64| {
                let mut t = S(1).shl(g).divrem(&S(x)).0;
                let (mut s, mut n) = (t.clone(), 3);
                while !t.is_zero() {
                    t = -&t.divrem(&S(x * x)).0;
                    s = &s + &t.divrem(&S(n)).0;
                    n += 2;
                }
                s
            };
            *c = (g, (&at(5).shl(2) - &at(239)).shl(2));
        }
        c.1.shr(c.0 - w)
    })
}
fn ln2_fix(w: usize) -> Int {
    thread_local!(static C: std::cell::RefCell<(usize, Int)> = const { std::cell::RefCell::new((0, S(0))) });
    C.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 < w + 10 {
            // ln 2 = 2 atanh(1/3)
            let g = w + 74;
            let mut t = S(1).shl(g).divrem(&S(3)).0;
            let (mut s, mut n) = (t.clone(), 3);
            while !t.is_zero() {
                t = t.divrem(&S(9)).0;
                s = &s + &t.divrem(&S(n)).0;
                n += 2;
            }
            *c = (g, s.shl(1));
        }
        c.1.shr(c.0 - w)
    })
}
impl Neg for &Flt {
    type Output = Flt;
    fn neg(self) -> Flt {
        Flt { m: -&self.m, e: self.e, p: self.p }
    }
}
impl Add for &Flt {
    type Output = Flt;
    fn add(self, o: &Flt) -> Flt {
        let p = self.p.min(o.p);
        if self.is_zero() {
            return o.with(p);
        }
        if o.is_zero() {
            return self.with(p);
        }
        let lim = bits(p) as i64 + 4;
        if self.mag() - o.mag() > lim {
            return self.with(p);
        }
        if o.mag() - self.mag() > lim {
            return o.with(p);
        }
        let e = self.e.min(o.e);
        Flt::make(&self.m.shl((self.e - e) as usize) + &o.m.shl((o.e - e) as usize), e, p)
    }
}
impl Sub for &Flt {
    type Output = Flt;
    fn sub(self, o: &Flt) -> Flt {
        self + &-o
    }
}
impl Mul for &Flt {
    type Output = Flt;
    fn mul(self, o: &Flt) -> Flt {
        Flt::make(&self.m * &o.m, self.e + o.e, self.p.min(o.p))
    }
}
/// The divisor must not be zero.
impl Div for &Flt {
    type Output = Flt;
    fn div(self, o: &Flt) -> Flt {
        let p = self.p.min(o.p);
        let k = (bits(p) as i64 + 4 + o.m.bits() as i64 - self.m.bits() as i64).max(0);
        Flt::make(self.m.shl(k as usize).divrem(&o.m).0, self.e - o.e - k, p)
    }
}
impl PartialEq for Flt {
    fn eq(&self, o: &Flt) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Flt {}
impl Ord for Flt {
    fn cmp(&self, o: &Flt) -> Ordering {
        let s = |x: &Flt| if x.is_zero() { 0 } else if x.is_neg() { -1 } else { 1 };
        if s(self) != s(o) || s(self) == 0 {
            return s(self).cmp(&s(o));
        }
        if self.mag() != o.mag() {
            let c = self.mag().cmp(&o.mag());
            return if self.is_neg() { c.reverse() } else { c };
        }
        let e = self.e.min(o.e);
        self.m.shl((self.e - e) as usize).cmp(&o.m.shl((o.e - e) as usize))
    }
}
impl PartialOrd for Flt {
    fn partial_cmp(&self, o: &Flt) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_integers() {
        let a = S(3).pow(200);
        let b = &S(7).pow(90) + &S(12345);
        let (q, r) = a.divrem(&b);
        assert_eq!(&(&q * &b) + &r, a);
        assert!(r < b);
        assert_eq!(S(2).pow(100).to_string(), "1267650600228229401496703205376");
        assert_eq!(Int::parse("-1267650600228229401496703205376").unwrap(), -&S(2).pow(100));
        assert_eq!((&a * &b).gcd(&(&b * &S(2).pow(77))), b.abs());
        assert_eq!(a.root(2), S(3).pow(100));
        assert_eq!((&a + &S(1)).root(5), S(3).pow(40));
        assert_eq!(S(i64::MIN).divrem(&S(-1)).0, -&S(i64::MIN));
        assert_eq!(&-&S(i64::MIN) + &S(i64::MIN), S(0));
        // Quotient digits that need the correction step.
        let mut x = 88172645463325252u64;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        for _ in 0..3000 {
            let mut m = |n: usize| Int::from_mag(false, { let mut v: Vec<u32> = (0..n).map(|_| match next() % 4 { 0 => 0, 1 => u32::MAX, _ => next() as u32 }).collect(); trim(&mut v); v });
            let (a, b) = (m(7), m(3));
            if !b.is_zero() {
                let (q, r) = a.divrem(&b);
                assert_eq!(&(&q * &b) + &r, a);
                assert!(r < b && !r.is_neg());
            }
        }
    }
    #[test]
    fn floats() {
        let one = Flt::int(1, 50);
        assert_eq!(Flt::pi(50).text(), "3.1415926535897932384626433832795028841971693993751");
        assert_eq!(one.exp().unwrap().text(), "2.7182818284590452353602874713526624977572470937");
        assert_eq!(Flt::int(2, 32).ln().text(), "0.69314718055994530941723212145818");
        assert_eq!(Flt::int(2, 32).sqrt().text(), "1.4142135623730950488016887242097");
        assert_eq!(Flt::int(1, 32).sin_cos().0.text(), "0.8414709848078965066525023216303");
        assert_eq!(Flt::int(100, 32).sin_cos().1.text(), "0.86231887228768393410193851395084");
        assert_eq!(Flt::int(3, 32).atan().text(), "1.2490457723982544258299170772811");
        assert_eq!(Flt::from_rat(&Rat::of(1, 3), 5).text(), "0.33333");
        assert_eq!(Flt::int(1000, 5).text(), "1000.0");
        assert_eq!(Flt::from_f64(1e-40, 32).with(4).text(), "1.0e-40");
        assert_eq!(Rat::from_f64(0.1).to_f64(), 0.1);
        assert_eq!(Rat::new(S(10).pow(40), &S(10).pow(41) + &S(7)).to_f64(), 0.1);
        assert_eq!(Rat::parse("1.25e-3").unwrap(), Rat::of(1, 800));
    }
}
