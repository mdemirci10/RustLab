//! Built-in function library. Each submodule registers its functions in the table.
use crate::interp::{Interp, NARGIN, NARGOUT};
use crate::value::*;
use std::collections::HashMap;

mod array;
mod data;
pub(crate) mod dates;
mod codes;
mod extra;
mod graphics;
mod hdf5;
mod images;
pub mod io;
mod lang;
mod learn;
pub(crate) mod matfile;
mod math;
pub mod mex;
mod numeric;
mod sets;
mod special;
mod strings;
mod symbolic;
mod toolbox;
mod vision;
mod xlsx;
pub(crate) mod objects;
pub mod ui;

pub use io::Files;
pub use lang::exception;
pub use array::same;
pub use math::rational;
pub use strings::str2double;

pub type Builtin = fn(&mut Interp, Vec<Value>, usize) -> R<Vec<Value>>;
pub type Table = HashMap<&'static str, Builtin>;

/// Define builtins as `name(s), min args, max args, |interp, args, nargout| body`.
macro_rules! def {
    ($t:expr, $($name:literal)|+, $min:expr, $max:expr, |$it:ident, $a:ident, $n:ident| $body:expr) => {{
        #[allow(unused_mut, unused_variables, clippy::redundant_closure_call)]
        fn f($it: &mut $crate::interp::Interp, mut $a: Vec<$crate::value::Value>, $n: usize) -> $crate::value::R<Vec<$crate::value::Value>> {
            #[allow(unused_comparisons, clippy::absurd_extreme_comparisons)]
            if $a.len() < $min {
                return $crate::value::err_id("MATLAB:minrhs", "Not enough input arguments.");
            }
            if $a.len() > $max {
                return $crate::value::err_id("MATLAB:maxrhs", "Too many input arguments.");
            }
            $body
        }
        $( $t.insert($name, f as $crate::builtins::Builtin); )+
    }};
}
pub(crate) use def;

/// A value written as code that recreates it.
pub fn text_of(v: &Value) -> R<String> {
    strings::mat2str(v, 15)
}

pub fn table() -> Table {
    let mut t = Table::new();
    lang::register(&mut t);
    math::register(&mut t);
    array::register(&mut t);
    sets::register(&mut t);
    numeric::register(&mut t);
    strings::register(&mut t);
    data::register(&mut t);
    extra::register(&mut t);
    io::register(&mut t);
    graphics::register(&mut t);
    dates::register(&mut t);
    images::register(&mut t);
    hdf5::register(&mut t);
    symbolic::register(&mut t);
    mex::register(&mut t);
    ui::register(&mut t);
    special::register(&mut t);
    toolbox::register(&mut t);
    vision::register(&mut t);
    xlsx::register(&mut t);
    codes::register(&mut t);
    learn::register(&mut t);
    crate::sim::commands::register(&mut t);
    t
}

pub fn one(v: impl Into<Value>) -> R<Vec<Value>> {
    Ok(vec![v.into()])
}
pub fn num(v: &Value) -> R<&Tensor> {
    v.tensor().map(|t| &**t)
}
/// Remove a trailing/embedded option string (case-insensitive) and report whether it was there.
pub fn take_flag(a: &mut Vec<Value>, name: &str) -> bool {
    match a.iter().position(|v| v.str_opt().is_some_and(|s| s.eq_ignore_ascii_case(name))) {
        Some(i) => {
            a.remove(i);
            true
        }
        None => false,
    }
}
/// Remove a `'Name', value` pair.
pub fn take_opt(a: &mut Vec<Value>, name: &str) -> Option<Value> {
    let i = a.iter().position(|v| v.str_opt().is_some_and(|s| s.eq_ignore_ascii_case(name)))?;
    if i + 1 >= a.len() {
        return None;
    }
    a.remove(i);
    Some(a.remove(i))
}
/// Dimension argument (1-based in MATLAB) at position `i`, if given.
pub fn dim_arg(a: &[Value], i: usize) -> R<Option<usize>> {
    match a.get(i) {
        None => Ok(None),
        Some(v) if v.is_empty() => Ok(None),
        Some(v) => {
            let d = v.scalar()?;
            if d < 1.0 || d.fract() != 0.0 {
                return err_id("MATLAB:getdimarg:dimensionMustBePositiveInteger", "Dimension argument must be a positive integer scalar within indexing range.");
            }
            Ok(Some(d as usize - 1))
        }
    }
}
/// Size from `(n)`, `(m,n,...)` or `([m n ...])`; a single n means n-by-n.
pub fn size_args(a: &[Value]) -> R<Vec<usize>> {
    match a.len() {
        0 => Ok(vec![1, 1]),
        1 => {
            let t = num(&a[0])?;
            if t.re.len() == 1 {
                let n = a[0].index_size()?;
                check_size(&[n, n])?;
                return Ok(vec![n, n]);
            }
            let d = norm_dims(t.re.iter().map(|x| x.max(0.0) as usize).collect());
            check_size(&d)?;
            Ok(d)
        }
        _ => {
            let d = norm_dims(a.iter().map(|v| v.index_size()).collect::<R<_>>()?);
            check_size(&d)?;
            Ok(d)
        }
    }
}
/// Visit every 1-D fibre along `dim` as (start, stride, len).
pub fn fibers(dims: &[usize], dim: usize) -> Vec<(usize, usize, usize)> {
    let len = dims.get(dim).copied().unwrap_or(1);
    let stride: usize = dims[..dim.min(dims.len())].iter().product();
    let outer: usize = dims.get(dim + 1..).map_or(1, |d| d.iter().product());
    let mut v = Vec::with_capacity(stride * outer);
    for o in 0..outer {
        for s in 0..stride {
            v.push((o * stride * len + s, stride, len));
        }
    }
    v
}
/// Reduce along a dimension; 0x0 inputs collapse to a scalar like MATLAB's sum([]).
pub fn reduce(t: &Tensor, dim: Option<usize>, f: impl Fn(&[f64]) -> f64) -> Tensor {
    if dim.is_none() && t.dims == [0, 0] {
        return Tensor::scalar(f(&[]));
    }
    let d = dim.unwrap_or_else(|| first_dim(&t.dims));
    let mut nd = t.dims.clone();
    if d < nd.len() {
        nd[d] = 1;
    }
    let mut buf = vec![];
    let v = fibers(&t.dims, d)
        .into_iter()
        .map(|(s, st, n)| {
            buf.clear();
            buf.extend((0..n).map(|k| t.re[s + k * st]));
            f(&buf)
        })
        .collect();
    Tensor::new(norm_dims(nd), v)
}
/// Replace each fibre along `dim` with `f(fibre)`, which may change its length.
pub fn along(t: &Tensor, dim: Option<usize>, mut f: impl FnMut(&[f64]) -> Vec<f64>) -> Tensor {
    let d = dim.unwrap_or_else(|| first_dim(&t.dims));
    let fs = fibers(&t.dims, d);
    let res: Vec<Vec<f64>> = fs.iter().map(|(s, st, n)| f(&(0..*n).map(|k| t.re[s + k * st]).collect::<Vec<_>>())).collect();
    let len = res.first().map_or(0, |r| r.len());
    let mut nd = t.dims.clone();
    while nd.len() <= d {
        nd.push(1);
    }
    nd[d] = len;
    let mut out = vec![0.0; nd.iter().product()];
    for ((s, st, n), r) in fibers(&nd, d).into_iter().zip(&res) {
        (0..n).for_each(|k| out[s + k * st] = r[k]);
    }
    Tensor::new(norm_dims(nd), out)
}

pub fn nargin(it: &mut Interp) -> Option<Value> {
    it.frame().get(NARGIN)
}
pub fn nargout(it: &mut Interp) -> Option<Value> {
    it.frame().get(NARGOUT)
}

/// Mersenne Twister (mt19937ar); `rand` streams match MATLAB's default generator.
#[derive(Clone)]
pub struct Rng {
    mt: [u32; 624],
    i: usize,
    pub seed: u32,
    spare: Option<f64>,
}
impl Rng {
    pub fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = if seed == 0 { 5489 } else { seed };
        for i in 1..624 {
            mt[i] = 1812433253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Rng { mt, i: 624, seed, spare: None }
    }
    /// Everything needed to continue later from here.
    pub fn state(&self) -> Tensor {
        let more = [self.i as f64, self.spare.is_some() as u8 as f64, self.spare.unwrap_or(0.0)];
        Tensor::col(self.mt.iter().map(|v| *v as f64).chain(more).collect())
    }
    pub fn restore(seed: u32, s: &Tensor) -> Option<Self> {
        let mut r = Rng::new(seed);
        if s.re.len() != 627 {
            return None;
        }
        r.mt.iter_mut().zip(&s.re).for_each(|(m, v)| *m = *v as u32);
        r.i = (s.re[624] as usize).min(624);
        r.spare = (s.re[625] != 0.0).then_some(s.re[626]);
        Some(r)
    }
    fn next(&mut self) -> u32 {
        if self.i >= 624 {
            for k in 0..624 {
                let y = (self.mt[k] & 0x8000_0000) | (self.mt[(k + 1) % 624] & 0x7fff_ffff);
                self.mt[k] = self.mt[(k + 397) % 624] ^ (y >> 1) ^ if y & 1 == 1 { 0x9908_b0df } else { 0 };
            }
            self.i = 0;
        }
        let mut y = self.mt[self.i];
        self.i += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }
    pub fn rand(&mut self) -> f64 {
        loop {
            let a = (self.next() >> 5) as f64;
            let b = (self.next() >> 6) as f64;
            let r = (a * 67108864.0 + b) / 9007199254740992.0;
            if r > 0.0 {
                return r;
            }
        }
    }
    pub fn randn(&mut self) -> f64 {
        if let Some(s) = self.spare.take() {
            return s;
        }
        loop {
            let (u, v) = (2.0 * self.rand() - 1.0, 2.0 * self.rand() - 1.0);
            let s = u * u + v * v;
            if s > 0.0 && s < 1.0 {
                let m = (-2.0 * s.ln() / s).sqrt();
                self.spare = Some(v * m);
                return u * m;
            }
        }
    }
}
