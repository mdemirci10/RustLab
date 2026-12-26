//! Blocks for tables, logic, bits, dimensions and checks.
use super::engine::{from, Op};
use super::kernel::*;
use super::make::Args;
use super::*;
use crate::interp::Interp;
use crate::linalg as la;
use crate::value::*;

/// Second derivatives of the spline through the points, with the outer two pieces joined smoothly.
pub(super) fn bends(x: &[f64], y: &[f64]) -> R<Vec<f64>> {
    let n = x.len();
    if n < 3 {
        return Ok(vec![0.0; n]);
    }
    let (mut a, mut b) = (Tensor::zeros(&[n, n]), vec![0.0; n]);
    let h = |i: usize| x[i + 1] - x[i];
    for i in 1..n - 1 {
        a.re[i + (i - 1) * n] = h(i - 1);
        a.re[i + i * n] = 2.0 * (h(i - 1) + h(i));
        a.re[i + (i + 1) * n] = h(i);
        b[i] = 6.0 * ((y[i + 1] - y[i]) / h(i) - (y[i] - y[i - 1]) / h(i - 1));
    }
    for (row, k) in [(0, 0), (n - 1, n.saturating_sub(4).max(0))] {
        if n == 3 {
            // One parabola: the bend is the same everywhere.
            a.re[row + if row == 0 { 0 } else { (n - 1) * n }] = 1.0;
            a.re[row + n] = -1.0;
        } else {
            let k = if row == 0 { 0 } else { k + 1 };
            a.re[row + k * n] = h(k + 1);
            a.re[row + (k + 1) * n] = -(h(k) + h(k + 1));
            a.re[row + (k + 2) * n] = h(k);
        }
    }
    Ok(la::solve(&a, &Tensor::col(b))?.re)
}
fn cubic(x: &[f64], y: &[f64], m: &[f64], u: f64) -> f64 {
    let i = x.partition_point(|v| *v <= u).clamp(1, x.len() - 1) - 1;
    let h = x[i + 1] - x[i];
    let (a, b) = ((x[i + 1] - u) / h, (u - x[i]) / h);
    a * y[i] + b * y[i + 1] + ((a * a * a - a) * m[i] + (b * b * b - b) * m[i + 1]) * h * h / 6.0
}
/// Interval and position inside it.
fn place(x: &[f64], u: f64, clip: bool) -> (usize, f64) {
    let u = if clip { u.clamp(x[0], x[x.len() - 1]) } else { u };
    let i = x.partition_point(|v| *v <= u).clamp(1, x.len() - 1) - 1;
    (i, (u - x[i]) / (x[i + 1] - x[i]))
}
/// Weighted corners of the cell at `at` in a table stored by columns.
fn corners(dims: &[usize], z: &[f64], at: &[(usize, f64)]) -> f64 {
    (0..1usize << at.len()).map(|c| {
        let (mut w, mut k, mut step) = (1.0, 0, 1);
        for (d, (i, f)) in at.iter().enumerate() {
            let up = c >> d & 1;
            w *= if up == 1 { *f } else { 1.0 - f };
            k += (i + up).min(dims[d] - 1) * step;
            step *= dims[d];
        }
        if w == 0.0 { 0.0 } else { w * z[k] }
    }).sum()
}
/// The blocks that look values up. `ni` is the number of inputs.
pub(super) fn table(a: &mut Args, ni: usize) -> R<Op> {
    let b = a.b;
    let up = |v: &[f64]| v.len() >= 2 && v.windows(2).all(|w| w[1] > w[0]);
    let nd = if b.kind.contains("_n-D") || b.kind == "LookupNDDirect" { a.whole("NumberOfTableDimensions", 1.0, 30.0)? } else { 1 };
    let shape = |a: &Args, t: &Tensor| -> R<Vec<usize>> {
        let mut d = if nd == 1 { vec![t.re.len()] } else { t.dims.clone() };
        d.resize(d.len().max(nd), 1);
        if d.len() > nd || t.im.is_some() || t.re.is_empty() { a.fail("the table does not have the given number of dimensions.") } else { Ok(d) }
    };
    Ok(match b.kind.as_str() {
        "PreLookup" => {
            let (x, clip) = (a.vec("BreakpointsData")?, a.is("ExtrapMethod", "Clip"));
            if !up(&x) {
                return a.fail("the breakpoints must increase.");
            }
            Op::Kernel(Box::new(Fun::new(|u| {
                let t = each(Some(Class::Double))(u)?;
                Ok(Ty::parts(vec![Ty { class: Class::UInt32, ..t.clone() }, t]))
            }, move |_, u, o| {
                let n = o.len() / 2;
                for k in 0..n {
                    let (i, f) = place(&x, u.at(0, k), clip);
                    (o[k], o[n + k]) = (i as f64, f);
                }
            })))
        }
        "LookupTableDynamic" => {
            let how = b.get("LookUpMeth").to_string();
            Op::Kernel(Box::new(Fun::checked(|u| each(Some(Class::Double))(&u[..1]), move |_, u, o| {
                let (x, y) = (u.u(1), u.u(2));
                if x.len() != y.len() || x.len() < 2 || x.windows(2).any(|w| !(w[1] > w[0])) {
                    return err("the breakpoints must increase and match the values.");
                }
                (0..o.len()).for_each(|k| o[k] = super::make::look(x, y, u.at(0, k), &how));
                Ok(())
            })))
        }
        "Interpolation_n-D" => {
            let t = a.tensor("Table")?;
            let (d, flat) = (shape(a, &t)?, a.is("InterpMethod", "Flat"));
            Op::Kernel(Box::new(Fun::new(each(Some(Class::Double)), move |_, u, o| {
                for k in 0..o.len() {
                    let at: Vec<(usize, f64)> = (0..nd).map(|j| ((u.at(2 * j, k).max(0.0) as usize).min(d[j] - 1), if flat { 0.0 } else { u.at(2 * j + 1, k) })).collect();
                    o[k] = corners(&d, &t.re, &at);
                }
            })))
        }
        "LookupNDDirect" => {
            let t = a.tensor("Table")?;
            let d = shape(a, &t)?;
            let free = nd - ni;
            let n: usize = d[..free].iter().product();
            let out = if free == 0 { vec![1] } else { d[..free].to_vec() };
            let class = t.class;
            Op::Kernel(Box::new(Fun::new(move |u| if u.iter().any(|t| t.len() != 1) { err("the indices must be scalars.") } else { Ok(Ty::new(out.clone(), class)) }, move |_, u, o| {
                let (mut k, mut step) = (0, n);
                for j in 0..ni {
                    k += (u.at(j, 0).max(0.0) as usize).min(d[free + j] - 1) * step;
                    step *= d[free + j];
                }
                o.copy_from_slice(&t.re[k..k + n]);
            })))
        }
        _ => {
            let t = a.tensor("Table")?;
            let d = shape(a, &t)?;
            let mut x = vec![];
            for (j, n) in d.iter().enumerate() {
                let v = a.vec(&format!("BreakpointsForDimension{}", j + 1))?;
                if !up(&v) || v.len() != *n {
                    return a.fail(if nd == 1 { "the breakpoints must increase and match the table." } else { "the breakpoints must increase and match the rows and columns of the table." });
                }
                x.push(v);
            }
            let (how, clip) = (b.get("InterpMethod").to_string(), a.is("ExtrapMethod", "Clip"));
            match how.as_str() {
                "Linear" | "Linear point-slope" | "Linear Lagrange" if nd == 1 => Op::Lookup { x: x.remove(0), y: t.re, clip },
                "Cubic spline" | "Akima spline" if nd == 1 => {
                    let (x, m) = (x.remove(0), vec![]);
                    let m = if how.starts_with('C') { bends(&x, &t.re)? } else { m };
                    if m.is_empty() {
                        return a.fail("this interpolation method is not supported. Use Linear or Cubic spline.");
                    }
                    Op::Kernel(Box::new(Fun::new(each(Some(Class::Double)), move |_, u, o| {
                        for k in 0..o.len() {
                            let v = u.at(0, k);
                            o[k] = cubic(&x, &t.re, &m, if clip { v.clamp(x[0], x[x.len() - 1]) } else { v });
                        }
                    })))
                }
                "Cubic spline" | "Akima spline" => return a.fail("splines are supported for tables with one dimension only."),
                _ => {
                    let (flat, near) = (matches!(how.as_str(), "Flat" | "Above"), how == "Nearest");
                    let f = Fun::new(each(Some(Class::Double)), move |_, u, o| {
                        for k in 0..o.len() {
                            let at: Vec<(usize, f64)> = (0..nd).map(|j| {
                                let v = u.at(j, k);
                                let (i, f) = place(&x[j], v, clip || flat || near);
                                (i, if flat { (f >= 1.0) as u8 as f64 } else if near { (f >= 0.5) as u8 as f64 } else { f })
                            }).collect();
                            o[k] = corners(&d, &t.re, &at);
                        }
                    });
                    Op::Kernel(Box::new(if flat || near { f.held(Held::Jumps) } else { f }))
                }
            }
        }
    })
}

/// Elements chosen in one dimension.
pub(super) enum Pick {
    All,
    Fixed(Vec<usize>),
    /// Indices from an input; less this base.
    Port(usize, usize),
    /// So many elements from a start.
    From(usize, usize, usize),
}
impl Pick {
    pub fn len(&self, n: usize, u: &[&Ty]) -> usize {
        match self {
            Pick::All => n,
            Pick::Fixed(v) => v.len(),
            Pick::Port(k, _) => u[*k].len(),
            Pick::From(_, _, n) => *n,
        }
    }
    fn list(&self, n: usize, u: &In) -> R<Vec<usize>> {
        let v = match self {
            Pick::All => (0..n).collect(),
            Pick::Fixed(v) => v.clone(),
            Pick::Port(k, b) => u.u(*k).iter().map(|v| (*v as usize).wrapping_sub(*b)).collect(),
            Pick::From(k, b, m) => (0..*m).map(|i| (u.at(*k, 0) as usize).wrapping_sub(*b).wrapping_add(i)).collect(),
        };
        match v.iter().find(|i: &&usize| **i >= n) {
            Some(_) => err_id("Simulink:Engine:Dimensions", format!("an index exceeds the width of the signal, which is {n}.")),
            None => Ok(v),
        }
    }
}
/// The picks of a Selector or Assignment; `first` is the first index port.
pub(super) fn picks(a: &mut Args, first: usize) -> R<Vec<Pick>> {
    let nd = a.whole("NumberOfDimensions", 1.0, 32.0)?;
    let base = a.is("IndexMode", "One-based") as usize;
    let (how, idx, sizes) = (split_top(a.b.get("IndexOptions")), split_top(a.b.get("Indices")), split_top(a.b.get("OutputSizes")));
    let (mut o, mut port) = (vec![], first);
    for d in 0..nd {
        let h = how.get(d).or(how.first()).map_or("", |s| s.as_str());
        let mut size = || -> R<usize> { sizes.get(d).map_or(Ok(1), |s| Ok(eval_in(a.it, a.vars, s)?.scalar()?.max(1.0) as usize)) };
        o.push(if h.contains("all") {
            Pick::All
        } else if h.contains("port") {
            port += 1;
            if h.starts_with("Start") { Pick::From(port - 1, base, size()?) } else { Pick::Port(port - 1, base) }
        } else {
            let n = if h.starts_with("Start") { size()? } else { 0 };
            let s = idx.get(d).or(idx.first()).map_or("1", |s| s.as_str());
            let v = eval_in(a.it, a.vars, s).and_then(|v| Ok(v.tensor()?.re.clone())).map_err(|e| from(a.path, e))?;
            let v = if n > 0 { (0..n).map(|i| v.first().unwrap_or(&1.0) + i as f64).collect() } else { v };
            if v.is_empty() || v.iter().any(|x| *x < base as f64 || x.fract() != 0.0) {
                return a.fail(if base == 1 { "an index must be a positive whole number." } else { "an index must be a whole number that is not negative." });
            }
            Pick::Fixed(v.iter().map(|x| *x as usize - base).collect())
        });
    }
    Ok(o)
}
/// Dimensions as the picks see them.
pub(super) fn seen(t: &Ty, nd: usize) -> R<Vec<usize>> {
    if t.bus.is_some() {
        return err("the block does not take a bus.");
    }
    if nd == 1 {
        return Ok(vec![t.numel()]);
    }
    let mut d = t.dims.clone();
    d.resize(d.len().max(nd), 1);
    if d.len() > nd { err_id("Simulink:Engine:Dimensions", format!("the signal has {} dimensions, not {nd}.", t.dims.len())) } else { Ok(d) }
}
/// Positions in the flat signal of all chosen elements.
fn chosen(p: &[Pick], d: &[usize], u: &In) -> R<Vec<usize>> {
    let mut o = vec![0];
    let mut step = 1;
    for (p, n) in p.iter().zip(d) {
        let l = p.list(*n, u)?;
        o = l.iter().flat_map(|i| o.iter().map(move |b| b + i * step)).collect();
        step *= n;
    }
    Ok(o)
}

/// A condition that must hold while the model runs.
struct Check {
    test: Box<dyn Fn(&In, &[f64]) -> bool>,
    enabled: bool,
    halt: bool,
    code: String,
    old: Vec<f64>,
    failed: bool,
    path: String,
}
impl Kernel for Check {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        Ok(u.iter().all(|t| t.is_some()).then(|| Ty::logical(1)))
    }
    fn init(&mut self, _: &mut [f64]) {
        self.old.clear();
        self.failed = false;
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn output(&mut self, _: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        o[0] = (self.test)(u, &self.old) as u8 as f64;
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], o: &[f64]) -> R<()> {
        self.old = u.u(0).to_vec();
        if !self.enabled || o[0] != 0.0 {
            return Ok(());
        }
        if !self.code.trim().is_empty() {
            c.it.call("evalin", vec!["base".into(), self.code.as_str().into()], 0)?;
        }
        let m = format!("Assertion detected in '{}' at time {}.", self.path, crate::format::g(c.t, 6));
        if self.halt {
            return err_id("Simulink:Blocks:AssertionAssert", m);
        }
        if !std::mem::replace(&mut self.failed, true) && self.code.trim().is_empty() {
            c.it.warn("Simulink:Blocks:AssertionAssert", &m);
        }
        Ok(())
    }
}
/// The value just before the present one decides: rises, falls and changes.
fn detect(f: fn(f64, f64) -> bool, x0: Vec<f64>) -> Boxed {
    Box::new(Disc::new(each(Some(Class::Logical)), move |t, _| spread(&x0, t.len()), move |_, u, d, o| (0..o.len()).for_each(|k| o[k] = f(d[k], u.at(0, k)) as u8 as f64), |_, u, d, _| (0..d.len()).for_each(|k| d[k] = u.at(0, k))).free(Held::Jumps).marks(|u, push| u.u(0).iter().for_each(|v| push(*v))))
}
/// All remaining kinds of blocks; none if the kind is unknown.
pub(super) fn other(a: &mut Args, ni: usize) -> R<Option<Boxed>> {
    let b = a.b;
    let kind = b.kind.as_str();
    fn fun(shape: impl Fn(&[&Ty]) -> R<Ty> + 'static, f: impl Fn(&Ctx, &In, &mut [f64]) + 'static) -> Fun {
        Fun::new(shape, f)
    }
    let copy = |_: &Ctx, u: &In, o: &mut [f64]| o.copy_from_slice(u.u(0));
    Ok(Some(match kind {
        "SampleTimeMath" => {
            let (w, op) = (a.num("weightValue")?, b.get("TsampMathOp").to_string());
            Box::new(fun(each(None), move |c, u, o| (0..o.len()).for_each(|k| {
                let (v, t) = (u.at(0, k), w * c.step());
                o[k] = match op.as_str() { "+" => v + t, "-" => v - t, "*" => v * t, "/" => v / t, "Ts Only" => t, _ => 1.0 / t };
            })).held(Held::Jumps))
        }
        "Polyval" => {
            let p = a.vec("Coefs")?;
            Box::new(fun(each(None), move |_, u, o| (0..o.len()).for_each(|k| o[k] = p.iter().fold(0.0, |s, c| s * u.at(0, k) + c))))
        }
        "Selector" => {
            let p = picks(a, 1)?;
            let nd = p.len();
            let p = std::rc::Rc::new(p);
            let q = p.clone();
            Box::new(Fun::checked(move |u| {
                let d = seen(u[0], nd)?;
                for (p, n) in q.iter().zip(&d) {
                    if let Pick::Fixed(v) = p {
                        if v.iter().any(|i| i >= n) {
                            return err_id("Simulink:Engine:Dimensions", format!("an index exceeds the width of the signal, which is {n}."));
                        }
                    }
                }
                Ok(u[0].like(q.iter().zip(&d).map(|(p, n)| p.len(*n, u)).collect()))
            }, move |_, u, o| {
                let t = u.ty(0);
                let i = chosen(&p, &seen(t, nd)?, u)?;
                let (n, m) = (t.numel(), i.len());
                for (k, i) in i.iter().enumerate() {
                    o[k] = u.u(0)[*i];
                    if t.complex {
                        o[m + k] = u.u(0)[n + i];
                    }
                }
                Ok(())
            }))
        }
        "Assignment" => {
            let p = picks(a, 2)?;
            let nd = p.len();
            Box::new(Fun::checked(|u| if u[1].complex && !u[0].complex { err("complex values cannot go into a real signal.") } else { Ok(u[0].clone()) }, move |_, u, o| {
                o.copy_from_slice(u.u(0));
                let t = u.ty(0);
                let i = chosen(&p, &seen(t, nd)?, u)?;
                let m = u.ty(1).numel();
                if m != 1 && m != i.len() {
                    return err_id("Simulink:Engine:Dimensions", format!("{m} values cannot replace {} elements.", i.len()));
                }
                for (k, i) in i.iter().enumerate() {
                    let k = if m == 1 { 0 } else { k };
                    o[*i] = u.u(1)[k];
                    if t.complex {
                        o[t.numel() + i] = if u.ty(1).complex { u.u(1)[m + k] } else { 0.0 };
                    }
                }
                Ok(())
            }))
        }
        "IndexVector" => {
            let base = b.get("DataPortOrder").starts_with("One") as usize;
            Box::new(Fun::checked(|u| Ok(u[1].like(vec![1])), move |_, u, o| {
                let (i, n) = ((u.at(0, 0) as usize).wrapping_sub(base), u.ty(1).numel());
                if i >= n {
                    return err_id("Simulink:Engine:Dimensions", format!("the index is {}, but the signal has {n} elements.", crate::format::g(u.at(0, 0), 6)));
                }
                o[0] = u.u(1)[i];
                if o.len() > 1 {
                    o[1] = u.u(1)[n + i];
                }
                Ok(())
            }))
        }
        "Find" => {
            let (base, values) = (a.is("IndexMode", "One-based") as u8 as f64, b.on("ShowOutputForNonzeroInputValues"));
            Box::new(fun(move |u| {
                real(u)?;
                let t = Ty::wide(u[0].len());
                Ok(if values { Ty::parts(vec![t.clone(), u[0].like(t.dims)]) } else { t })
            }, move |_, u, o| {
                o.fill(0.0);
                let n = u.u(0).len();
                for (k, (i, v)) in u.u(0).iter().enumerate().filter(|x| *x.1 != 0.0).enumerate() {
                    o[k] = i as f64 + base;
                    if values {
                        o[n + k] = *v;
                    }
                }
            }).held(Held::Jumps))
        }
        "MinMaxRunningResettable" => {
            let (max, x0) = (a.is("Function", "max"), a.vec("vinit")?);
            Box::new(Disc::new(|u| each(None)(&u[..1]), move |t, _| {
                let mut v = spread(&x0, t.len())?;
                v.extend(v.clone());
                Ok(v)
            }, move |_, u, d, o| {
                let n = o.len();
                for k in 0..n {
                    // Reset puts the initial value back.
                    let old = if u.at(1, 0) != 0.0 { d[n + k] } else { d[k] };
                    o[k] = if max { old.max(u.at(0, k)) } else { old.min(u.at(0, k)) };
                }
            }, |_, _, d, o| d[..o.len()].copy_from_slice(o)).free(Held::Inputs))
        }
        "PermuteDimensions" => {
            let p = a.tensor("Order")?;
            Box::new(Calls::formula(a.it, "@(u,p) permute(u,p)", vec![p.into()])?)
        }
        "Reshape" => {
            let how = b.get("OutputDimensionality").to_string();
            let d: Vec<usize> = if how.starts_with("Cust") { a.vec("OutputDimensions")?.iter().map(|v| *v as usize).collect() } else { vec![] };
            Box::new(fun(move |u| {
                let n = u[0].numel();
                let d = match how.chars().next() { Some('C') if !d.is_empty() => d.clone(), Some('C') => vec![n, 1], Some('R') => vec![1, n], _ => vec![n] };
                if d.iter().product::<usize>() != n { err_id("Simulink:Engine:Dimensions", format!("a signal with {n} elements cannot take the given dimensions.")) } else { Ok(u[0].like(d)) }
            }, copy))
        }
        "Squeeze" => Box::new(fun(|u| {
            let d: Vec<usize> = if u[0].dims.len() > 2 { u[0].dims.iter().copied().filter(|d| *d != 1).collect() } else { u[0].dims.clone() };
            Ok(u[0].like(if d.is_empty() { vec![1] } else { d }))
        }, copy)),
        "Concatenate" => {
            let args: Vec<String> = (0..ni).map(|i| format!("u{i}")).collect();
            let args = args.join(",");
            if b.get("Mode").starts_with("Vector") {
                Box::new(Fun::new(|u| {
                    if u.iter().any(|t| t.complex || t.bus.is_some()) {
                        return err("the block joins real signals only.");
                    }
                    let n = u.iter().map(|t| t.len()).sum();
                    // Vectors with a direction keep it.
                    let d = if u.iter().all(|t| t.dims.len() < 2) { vec![n] } else if u.iter().all(|t| t.dims[0] == 1) { vec![1, n] } else { vec![n, 1] };
                    Ok(Ty::new(d, joint_class(u.iter().copied())))
                }, |_, u, o| {
                    let mut k = 0;
                    for i in 0..u.len() {
                        o[k..k + u.u(i).len()].copy_from_slice(u.u(i));
                        k += u.u(i).len();
                    }
                }))
            } else {
                let d = a.whole("ConcatenateDimension", 1.0, 32.0)?;
                Box::new(Calls::formula(a.it, &format!("@({args}) cat({d},{args})"), vec![])?)
            }
        }
        "ComplexToRealImag" | "ComplexToMagnitudeAngle" => {
            let (polar, how) = (kind.ends_with("Angle"), b.get("Output").to_string());
            let both = how.contains(" and ");
            let second = matches!(how.as_str(), "Imag" | "Angle");
            Box::new(fun(move |u| {
                let t = Ty { complex: false, ..u[0].clone() };
                Ok(if both { Ty::parts(vec![t.clone(), t]) } else { t })
            }, move |_, u, o| {
                let n = u.ty(0).numel();
                for k in 0..n {
                    let (re, im) = (u.u(0)[k], if u.ty(0).complex { u.u(0)[n + k] } else { 0.0 });
                    let (p, q) = if polar { (re.hypot(im), im.atan2(re)) } else { (re, im) };
                    if both { (o[k], o[n + k]) = (p, q) } else { o[k] = if second { q } else { p } }
                }
            }))
        }
        "RealImagToComplex" | "MagnitudeAngleToComplex" => {
            let (polar, how, c) = (kind.starts_with("Mag"), b.get("Input").to_string(), a.vec("ConstantPart")?);
            let second = matches!(how.as_str(), "Imag" | "Angle");
            Box::new(fun(|u| Ok(Ty { complex: true, ..each(None)(u)? }), move |_, u, o| {
                let n = o.len() / 2;
                for k in 0..n {
                    let (p, q) = if u.len() > 1 { (u.at(0, k), u.at(1, k)) } else if second { (at(&c, k), u.at(0, k)) } else { (u.at(0, k), at(&c, k)) };
                    (o[k], o[n + k]) = if polar { (p * q.cos(), p * q.sin()) } else { (p, q) };
                }
            }))
        }
        "IntervalTest" | "IntervalTestDynamic" => {
            let (right, left) = (b.on("IntervalClosedRight"), b.on("IntervalClosedLeft"));
            let fixed = if ni == 1 { Some((a.vec("lowlimit")?, a.vec("uplimit")?)) } else { None };
            let lim = std::rc::Rc::new(move |u: &In, k: usize| match &fixed {
                Some((lo, hi)) => (at(lo, k), u.at(0, k), at(hi, k)),
                None => (u.at(2, k), u.at(1, k), u.at(0, k)),
            });
            let l = lim.clone();
            Box::new(fun(each(Some(Class::Logical)), move |_, u, o| (0..o.len()).for_each(|k| {
                let (lo, v, hi) = lim(u, k);
                o[k] = ((v > lo || left && v == lo) && (v < hi || right && v == hi)) as u8 as f64;
            })).held(Held::Jumps).marks(move |u, push| {
                for k in 0..(0..u.len()).map(|i| u.u(i).len()).max().unwrap() {
                    let (lo, v, hi) = l(u, k);
                    push(v - lo);
                    push(v - hi);
                }
            }))
        }
        "CombinatorialLogic" => {
            let t = a.tensor("TruthTable")?;
            let (r, c) = (t.rows(), t.cols());
            Box::new(fun(move |u| if 1usize.checked_shl(u[0].len() as u32) != Some(r) { err(format!("the table needs {} rows for {} inputs.", 1u64 << u[0].len().min(60), u[0].len())) } else { Ok(Ty::logical(c)) }, move |_, u, o| {
                let row = u.u(0).iter().fold(0, |s, v| 2 * s + (*v != 0.0) as usize);
                (0..c).for_each(|k| o[k] = t.at(row, k));
            }).held(Held::Jumps))
        }
        "DetectChange" => detect(|a, b| a != b, a.vec("vinit")?),
        "DetectIncrease" => detect(|a, b| b > a, a.vec("vinit")?),
        "DetectDecrease" => detect(|a, b| b < a, a.vec("vinit")?),
        // Their setting tells whether the condition held before.
        "DetectRisePositive" => detect(|a, b| a <= 0.0 && b > 0.0, a.vec("vinit")?),
        "DetectRiseNonnegative" => detect(|a, b| a < 0.0 && b >= 0.0, a.vec("vinit")?),
        "DetectFallNegative" => detect(|a, b| a >= 0.0 && b < 0.0, a.vec("vinit")?),
        "DetectFallNonpositive" => detect(|a, b| a > 0.0 && b <= 0.0, a.vec("vinit")?),
        "BitwiseOperator" | "ArithShift" | "BitSet" | "BitClear" => {
            let (op, mask) = match kind {
                "BitSet" => ("OR", Some(1u64 << a.whole("iBit", 0.0, 52.0)?)),
                "BitClear" => ("CLEAR", Some(1u64 << a.whole("iBit", 0.0, 52.0)?)),
                "ArithShift" => ("SHIFT", None),
                _ => (b.get("logicop"), if b.on("UseBitMask") && b.get("logicop") != "NOT" { Some(a.num("BitMask")? as i64 as u64) } else { None }),
            };
            let shift = if kind == "ArithShift" { a.vec("BitShiftNumber")? } else { vec![0.0] };
            let left = a.is("BitShiftDirection", "Left") || a.is("BitShiftDirection", "Bidirectional");
            let op = op.to_string();
            Box::new(fun(move |u| {
                let t = each(None)(u)?;
                if op == "NOT" && !t.class.is_int() { err("NOT needs an integer signal. Put a Data Type Conversion block in front.") } else { Ok(t) }
            }, {
                let op = if kind == "BitwiseOperator" { b.get("logicop").to_string() } else { match kind { "BitSet" => "OR", "BitClear" => "CLEAR", _ => "SHIFT" }.to_string() };
                move |_, u, o| {
                    let class = joint_class((0..u.len()).map(|i| u.ty(i)));
                    // Without an integer class, 32 bits.
                    let (lo, hi) = class.int_range().unwrap_or((0.0, 4_294_967_295.0));
                    let all = (hi - lo) as u64;
                    for k in 0..o.len() {
                        if op == "SHIFT" {
                            let s = if left { at(&shift, k) } else { -at(&shift, k) };
                            let v = (u.at(0, k) * 2f64.powi(s as i32)).floor();
                            o[k] = if v > hi || v < lo { (v - lo).rem_euclid(hi - lo + 1.0) + lo } else { v };
                            continue;
                        }
                        let bits = |v: f64| v as i64 as u64 & all;
                        let mut v = bits(u.at(0, k));
                        let more: Vec<u64> = mask.into_iter().chain((1..u.len()).map(|j| bits(u.at(j, k)))).collect();
                        for m in more {
                            v = match op.trim_start_matches('N') { "AND" => v & m, "OR" => v | m, "XOR" => v ^ m, "CLEAR" => v & !m, _ => v };
                        }
                        if matches!(op.as_str(), "NAND" | "NOR" | "NOT") {
                            v = !v & all;
                        }
                        // Back from two's complement.
                        o[k] = if v as f64 > hi { v as f64 - all as f64 - 1.0 } else { v as f64 };
                    }
                }
            }))
        }
        "DeadZoneDynamic" | "SaturationDynamic" => {
            let dead = kind.starts_with('D');
            Box::new(fun(each(None), move |_, u, o| (0..o.len()).for_each(|k| {
                let (hi, v, lo) = (u.at(0, k), u.at(1, k), u.at(2, k));
                o[k] = if !dead { v.min(hi).max(lo) } else if v > hi { v - hi } else if v < lo { v - lo } else { 0.0 };
            })).marks(|u, push| (0..u.u(1).len()).for_each(|k| {
                push(u.at(1, k) - u.at(0, k));
                push(u.at(1, k) - u.at(2, k));
            })))
        }
        "RateLimiterDynamic" => Box::new(Disc::new(|u| each(None)(&[u[1]]), |t, _| Ok(vec![0.0; t.len()]), |c, u, d, o| {
            for k in 0..o.len() {
                let (v, h) = (u.at(1, k), c.t - c.last);
                o[k] = if c.first() { v } else { d[k] + (v - d[k]).min(u.at(0, k) * h).max(u.at(2, k) * h) };
            }
        }, |_, _, d, o| d.copy_from_slice(o)).free(Held::Smooth)),
        "HitCross" => {
            let (x, e) = (a.num("HitCrossingOffset")?, Edge::new(b.get("HitCrossingDirection")));
            Box::new(Hit { x, e, old: vec![], on: false, t: 0.0 })
        }
        "WrapToZero" => {
            let x = a.vec("Threshold")?;
            let y = x.clone();
            Box::new(fun(each(None), move |_, u, o| (0..o.len()).for_each(|k| o[k] = if u.at(0, k) > at(&x, k) { 0.0 } else { u.at(0, k) })).marks(move |u, push| u.u(0).iter().enumerate().for_each(|(k, v)| push(v - at(&y, k)))))
        }
        "SineLookup" => Box::new(fun(each(None), |_, u, o| (0..o.len()).for_each(|k| o[k] = (std::f64::consts::TAU * u.at(0, k)).sin()))),
        "CosineLookup" => Box::new(fun(each(None), |_, u, o| (0..o.len()).for_each(|k| o[k] = (std::f64::consts::TAU * u.at(0, k)).cos()))),
        // The output data type does the work.
        "DataTypeConversion" if b.get("ConvertRealWorld").starts_with("Stored") => Box::new(fun(|u| Ok(Ty { fix: None, ..u[0].clone() }), |_, u, o| match u.ty(0).fix {
            Some(f) => o.iter_mut().zip(u.u(0)).for_each(|(o, v)| *o = ((v - f.bias) / f.slope).round()),
            None => o.copy_from_slice(u.u(0)),
        })),
        "DataTypeConversion" => Box::new(fun(|u| Ok(u[0].clone()), copy)),
        "SignalSpecification" => {
            let d = a.vec("Dimensions")?;
            Box::new(fun(move |u| {
                let n: Vec<f64> = u[0].dims.iter().map(|v| *v as f64).collect();
                if d[0] < 0.0 || d == n || d.len() == 1 && d[0] == u[0].numel() as f64 { Ok(u[0].clone()) } else { err_id("Simulink:Engine:Dimensions", "the signal does not have the demanded dimensions.") }
            }, copy))
        }
        "InitialCondition" => {
            let v = a.vec("Value")?;
            Box::new(Disc::new(|u| Ok(u[0].clone()), |_, _| Ok(vec![1.0]), move |c, u, d, o| (0..o.len()).for_each(|k| o[k] = if d[0] != 0.0 && c.major { at(&v, k) } else { u.at(0, k) }), |_, _, d, _| d[0] = 0.0).free(Held::Inputs))
        }
        "Width" => Box::new(fun(|_| Ok(Ty::one()), |_, u, o| o[0] = u.ty(0).numel() as f64)),
        "Assertion" => Box::new(Check { test: Box::new(|u, _| u.u(0).iter().all(|v| *v != 0.0)), enabled: b.on("Enabled"), halt: b.on("StopWhenAssertionFail"), code: b.get("AssertionFailFcn").into(), old: vec![], failed: false, path: a.path.into() }),
        k if k.starts_with("Check") => {
            let mut p = |n: &str| if spec(k).unwrap().params.iter().any(|p| p.name == n) { a.vec(n) } else { Ok(vec![0.0]) };
            let (lo, hi, g) = (p("min")?, p("max")?, p("gradient")?);
            let how = k.to_string();
            let test = move |u: &In, d: &[f64]| {
                let last = u.len() - 1;
                (0..(0..u.len()).map(|i| u.u(i).len()).max().unwrap()).all(|k| {
                    let v = u.at(last, k);
                    match how.as_str() {
                        "CheckStaticLowerBound" => v >= at(&lo, k),
                        "CheckStaticUpperBound" => v <= at(&hi, k),
                        "CheckStaticRange" => v >= at(&lo, k) && v <= at(&hi, k),
                        "CheckStaticGap" => v <= at(&lo, k) || v >= at(&hi, k),
                        "CheckDynamicLowerBound" => u.at(0, k) < v,
                        "CheckDynamicUpperBound" => u.at(0, k) > v,
                        "CheckDynamicRange" => u.at(1, k) < v && v < u.at(0, k),
                        "CheckDynamicGap" => v < u.at(1, k) || v > u.at(0, k),
                        _ => d.is_empty() || (v - at(d, k)).abs() < at(&g, k),
                    }
                })
            };
            Box::new(Check { test: Box::new(test), enabled: b.on("enabled"), halt: b.on("stopWhenAssertionFail"), code: String::new(), old: vec![], failed: false, path: a.path.into() })
        }
        _ => return super::addon::kernel(a),
    }))
}
/// One at the instant a signal reaches a value.
struct Hit {
    x: f64,
    e: Edge,
    old: Vec<f64>,
    on: bool,
    t: f64,
}
impl Kernel for Hit {
    fn ty(&mut self, _: &mut Interp, u: &[Option<&Ty>]) -> R<Option<Ty>> {
        u[0].map(|t| each(Some(Class::Logical))(&[t])).transpose()
    }
    fn init(&mut self, _: &mut [f64]) {
        self.old.clear();
        self.on = false;
    }
    fn held(&self) -> Held {
        Held::Jumps
    }
    fn output(&mut self, _: &mut Ctx, u: &In, _: &mut [f64], o: &mut [f64]) -> R<()> {
        for k in 0..o.len() {
            let (v, old) = (u.at(0, k) - self.x, self.old.get(k).copied());
            // Resting on the value counts all along; leaving it is no second hit.
            let (up, down) = (self.e != Edge::Falling, self.e != Edge::Rising);
            o[k] = match old {
                None => v == 0.0,
                Some(a) if a == 0.0 => v == 0.0 && (self.on || self.e == Edge::Either),
                Some(a) => up && a < 0.0 && v >= 0.0 || down && a > 0.0 && v <= 0.0,
            } as u8 as f64;
        }
        Ok(())
    }
    fn commit(&mut self, c: &mut Ctx, u: &In, _: &[f64], o: &[f64]) -> R<()> {
        self.old = u.u(0).iter().map(|v| v - self.x).collect();
        (self.on, self.t) = (o.iter().any(|v| *v != 0.0), c.t);
        Ok(())
    }
    fn crossings(&self, u: &In, _: &[f64], push: &mut dyn FnMut(f64)) {
        u.u(0).iter().for_each(|v| push(v - self.x));
    }
    /// The pulse ends as soon as time allows.
    fn event(&self, _: f64) -> f64 {
        if self.on { self.t + 1e-9 * self.t.abs().max(1.0) } else { f64::INFINITY }
    }
}
