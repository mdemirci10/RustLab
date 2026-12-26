//! C code of the blocks that are kernels for the engine. Their settings are read again
//! from the block, so what is computed here must follow `make` and `more`.
use super::program::*;
use super::matlab;
use super::ops::*;
use crate::sim::kernel::{Calls, Edge, Kernel, Ty};
use crate::sim::make::{self, Args};
use crate::sim::more::{self, Pick};
use crate::value::*;

/// Position `mul * i + add` in a loop over `w` elements.
fn at(w: usize, mul: usize, add: usize) -> String {
    match (w, mul, add) {
        (1, ..) => add.to_string(),
        (_, 1, 0) => "i".into(),
        (_, 1, _) => format!("i + {add}"),
        (_, _, 0) => format!("{mul} * i"),
        _ => format!("{mul} * i + {add}"),
    }
}
fn ints(name: &str, v: &[usize]) -> String {
    format!("static const int_T {name}[{}] = {{ {} }};\n", v.len(), wrapped(&v.iter().map(|x| x.to_string()).collect::<Vec<_>>()))
}
/// How `look` finds values between points.
fn method(how: &str) -> u8 {
    match how {
        "Interpolation-Extrapolation" => 0,
        "Use Input Below" => 2,
        "Use Input Above" => 3,
        "Use Input Nearest" => 4,
        _ => 1,
    }
}

impl Gen<'_> {
    pub fn args<T>(&mut self, i: usize, f: impl FnOnce(&mut Args) -> R<T>) -> R<T> {
        let nd = &self.s.nodes[i];
        let Some(src) = nd.src.clone() else { return self.fail(i, "the block is not known to the code generator.") };
        f(&mut Args { it: self.it, b: &src.0, path: &nd.path, vars: &src.1 })
    }
    /// Output number `p` of a block with several.
    pub fn part(&self, i: usize, p: usize) -> Named {
        let b = self.s.ty[i].bus.as_ref().unwrap();
        Named { name: format!("{}.{}", self.at[i], members(b)[p]), n: b[p].1.len() }
    }
    /// The element of a bus a dotted path leads to.
    fn element(&self, k: usize, path: &str) -> Option<(String, Ty)> {
        let (mut at, mut t) = (self.at[k].clone(), self.s.ty[k].clone());
        for p in path.split('.') {
            let b = t.bus.clone()?;
            let i = b.iter().position(|x| x.0 == p)?;
            at += &format!(".{}", members(&b)[i]);
            t = b[i].1.clone();
        }
        Some((at, t))
    }
    fn carry(&mut self, i: usize, to: &str, tt: &Ty, from: &str, ft: &Ty) -> R<String> {
        match self.copy(to, tt, from, ft, None) {
            Some(c) => Ok(c),
            None => self.fail(i, "buses with different elements cannot be joined in generated code."),
        }
    }
    pub fn kernel(&mut self, i: usize, k: &dyn Kernel) -> R<Code> {
        let s = self.s;
        let nd = &s.nodes[i];
        let kind = self.kind(i);
        let kind = kind.as_str();
        let ni = nd.ins.len();
        if let Some(k) = k.compiled() {
            return self.sfunction(i, k);
        }
        if ["S-Function", "M-S-Function"].contains(&kind) {
            return self.fail(i, "S-functions in the MATLAB language are not supported in generated code. Use a MATLAB Function block or blocks of the library.");
        }
        if nd.src.is_none() {
            return self.fail(i, "physical networks are not supported in generated code. The block belongs to one; build the model from ordinary blocks instead.");
        }
        if crate::sim::aero::def(kind).is_some() {
            return self.fail(i, &format!("a block of type '{kind}' is not supported in generated code."));
        }
        if kind == "MATLABSystem" {
            let c = k.calls()[0];
            let u: Vec<Value> = nd.ins.iter().map(|k| s.ty[*k].value(&vec![0.0; s.ty[*k].len()])).collect();
            let f = super::object::function(self.it, &c.fixed[0].1.str()?, &c.fixed[1].1, &u, c.outs).or_else(|e| self.fail(i, &e.msg))?;
            let mut step = Calls::new(f, c.outs);
            (step.keeps, step.ty) = (true, c.ty.clone());
            return matlab::block(self, i, &step);
        }
        if let Some(m) = k.chart() {
            return crate::sim::chart_run::code::block(self, i, m);
        }
        if nd.fit.is_some() && s.ty[i].bus.is_some() {
            return self.fail(i, "an output data type for several outputs is not supported in generated code.");
        }
        if kind == "If" {
            return self.branches(i, &k.calls());
        }
        if let Some(c) = k.calls().first() {
            return matlab::block(self, i, c);
        }
        let n = self.len(i);
        let t = self.t();
        let mut c = Code::default();
        match kind {
            "PIDController" | "PIDController2DOF" | "DiscretePIDController" => return self.pid(i),
            "SecondOrderIntegrator" => return self.second(i),
            "Sin" => {
                let (g, b, w, p) = self.args(i, |a| Ok((a.vec("Amplitude")?, a.vec("Bias")?, a.vec("Frequency")?, a.vec("Phase")?)))?;
                let (g, b, w, p) = (self.par(i, "Amplitude", &g), self.par(i, "Bias", &b), self.par(i, "Frequency", &w), self.par(i, "Phase", &p));
                c.major = self.each(i, |q, k| format!("{} * sin({} * {} + {}) + {}", g.at(k), w.at(k), q.u(i, 0, k), p.at(k), b.at(k)));
            }
            "RepeatingSequenceInterpolated" => {
                let (x, y) = self.args(i, |a| Ok((a.vec("TimeValues")?, a.vec("OutValues")?)))?;
                let how = method(&self.setting(i, "LookUpMeth"));
                let (m, end) = (x.len(), num(x[x.len() - 1]));
                let (x, y) = (self.list(i, "TimeValues", &x), self.list(i, "OutValues", &y));
                c.major = self.put(i, "0", &format!("rt_look({x}, {y}, {m}, fmax({t} - floor({t} / {end} + 1e-9) * {end}, 0.0), {how})"));
            }
            "RepeatingSequenceStair" => {
                let v = self.args(i, |a| a.vec("OutValues"))?;
                let m = v.len();
                let v = self.array(i, "OutValues", &v);
                let d = self.mem(i, "index", 1, "int_T").name;
                c.reset = format!("{d} = 0;\n");
                c.major = self.put(i, "0", &v.at(&d));
                c.update = format!("{d} = ({d} + 1) % {m};\n");
            }
            "CounterFreeRunning" | "CounterLimited" => {
                let free = kind == "CounterFreeRunning";
                let end = self.args(i, |a| if free { Ok(2f64.powi(a.whole("NumBits", 1.0, 52.0)? as i32) - 1.0) } else { a.num("uplimit") })?;
                let end = self.par(i, "uplimit", &[end]).name;
                let d = self.mem(i, "count", 1, "real_T").name;
                c.reset = format!("{d} = 0.0;\n");
                c.major = self.put(i, "0", &d);
                c.update = format!("{d} = {d} >= {end} ? 0.0 : {d} + 1.0;\n");
            }
            "VariableTransportDelay" => {
                if nd.unit.is_some() {
                    return self.fail(i, "code for a transport delay inside an iterated or called subsystem is not supported.");
                }
                let (max, y0) = self.args(i, |a| Ok((a.num("MaximumDelay")?, a.num("InitialOutput")?)))?;
                let (top, y0) = (self.par(i, "MaximumDelay", &[max]).name, self.par(i, "InitialOutput", &[y0]).name);
                for k in 0..n {
                    let r = self.ring(i, &if n > 1 { format!("_{}", k + 1) } else { String::new() }, max)?;
                    let q = k.to_string();
                    c.major += &self.put(i, &q, &format!("rt_delayed({}, {t} - fmin(fmax({}, 0.0), {top}), {y0})", r.0, self.u(i, 1, &q)));
                    c.update += &format!("rt_push({}, {t}, {});\n", r.1, self.u(i, 0, &q));
                    c.reset += &r.2;
                }
                c.free = true;
            }
            "Delay" => return self.delay(i),
            "FirstOrderHold" => {
                let (a, b) = (self.mem(i, "value", n, "real_T"), self.mem(i, "slope", n, "real_T"));
                let (at, on) = (self.mem(i, "time", 1, "real_T").name, self.mem(i, "begun", 1, "boolean_T").name);
                c.reset = format!("{on} = 0;\n{}", looped(n, "i", &format!("{} = 0.0;\n", b.at("i"))));
                let line = self.each(i, |_, k| format!("{} + {} * ({t} - {at})", a.at(k), b.at(k)));
                let now = self.each(i, |g, k| g.u(i, 0, k));
                let hit = self.hit(i);
                c.major = if hit.is_empty() { now } else { format!("if ({hit}) {{\n{now}}} else {{\n{line}}}\n") };
                c.minor = Some(line);
                c.always = true;
                let u = self.u(i, 0, "i");
                c.update = looped(n, "i", &format!("{1} = {on} ? ({u} - {0}) / ({t} - {at}) : 0.0;\n{0} = {u};\n", a.at("i"), b.at("i"))) + &format!("{at} = {t};\n{on} = 1;\n");
            }
            "TappedDelay" => {
                let (m, x0, oldest) = self.args(i, |a| Ok((a.whole("NumDelays", 1.0, 1e6)?, a.vec("vinit")?, a.is("DelayOrder", "Oldest"))))?;
                let now = self.setting(i, "includeCurrent") == "on";
                let p = self.par(i, "vinit", &x0);
                let d = self.mem(i, "state", m, "real_T");
                c.reset = looped(m, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                let place = |k: &str| if oldest { k.to_string() } else { format!("{} - {k}", n - 1) };
                let to = if m == 1 { place("0").replace(" - 0", "") } else { place("i") };
                let b = self.put(i, &to, &d.at("i"));
                c.major = looped(m, "i", &b);
                let u = self.u(i, 0, "0");
                if now {
                    c.major += &self.put(i, &if oldest { m.to_string() } else { "0".into() }, &u);
                }
                c.update = if m == 1 { format!("{} = {u};\n", d.name) } else { format!("memmove({0}, {0} + 1, {1} * sizeof(real_T));\n{0}[{1}] = {u};\n", d.name, m - 1) };
            }
            "Difference" | "DetectChange" | "DetectIncrease" | "DetectDecrease" | "DetectRisePositive" | "DetectRiseNonnegative" | "DetectFallNegative" | "DetectFallNonpositive" => {
                let name = if kind == "Difference" { "ICPrevInput" } else { "vinit" };
                let x0 = self.args(i, |a| a.vec(name))?;
                let p = self.par(i, name, &x0);
                let d = self.mem(i, "before", n, "real_T");
                c.reset = looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                let (a, b) = (d.at("i"), self.u(i, 0, "i"));
                c.major = match kind {
                    "Difference" => self.each(i, |g, k| format!("{} - {}", g.u(i, 0, k), d.at(k))),
                    k => {
                        let e = match k {
                            "DetectChange" => format!("{a} != {b}"),
                            "DetectIncrease" => format!("{b} > {a}"),
                            "DetectDecrease" => format!("{b} < {a}"),
                            "DetectRisePositive" => format!("{a} <= 0.0 && {b} > 0.0"),
                            "DetectRiseNonnegative" => format!("{a} < 0.0 && {b} >= 0.0"),
                            "DetectFallNegative" => format!("{a} >= 0.0 && {b} < 0.0"),
                            _ => format!("{a} > 0.0 && {b} <= 0.0"),
                        };
                        self.truth(i, &e)
                    }
                };
                c.update = looped(n, "i", &format!("{a} = {b};\n"));
                c.free = kind != "Difference";
            }
            "DiscreteTransferFcn" | "DiscreteFilter" | "DiscreteFir" | "DiscreteZeroPole" => {
                let (l, x0) = self.args(i, |a| make::filter_of(a))?;
                let m = l.a.rows();
                let d = self.mem(i, "state", (m * n).max(1), "real_T");
                let state = |j: usize| if m * n == 1 { d.name.clone() } else { format!("{}[{}]", d.name, at(n, m, j)) };
                let row = |g: &mut Self, name: &str, v: Vec<f64>, u: f64| -> String {
                    let v: Vec<f64> = std::iter::once(u).chain(v).collect();
                    let p = g.array(i, name, &v);
                    let e: Vec<String> = v.iter().enumerate().filter(|x| *x.1 != 0.0).map(|(k, _)| format!("{} * {}", p.at(&k.to_string()), if k == 0 { g.u(i, 0, "i") } else { state(k - 1) })).collect();
                    if e.is_empty() { "0.0".into() } else { e.join("\n+ ") }
                };
                let e = row(self, "Output", l.c.re.clone(), l.d.re[0]);
                let b = self.put(i, "i", &e);
                c.major = looped(n, "i", &b);
                if m > 0 {
                    let mut o = format!("real_T next[{m}];\n");
                    for r in 0..m {
                        o += &format!("next[{r}] = {};\n", row(self, &format!("State{}", r + 1), (0..m).map(|j| l.a.re[r + j * m]).collect(), l.b.re[r]));
                    }
                    for r in 0..m {
                        o += &format!("{} = next[{r}];\n", state(r));
                    }
                    c.update = if n == 1 { format!("{{\n{o}}}\n") } else { looped(n, "i", &o) };
                    let full: Vec<f64> = if x0.len() == m && n > 1 { (0..n).flat_map(|_| x0.clone()).collect() } else { x0 };
                    let p = self.par(i, "InitialStates", &full);
                    c.reset = looped(m * n, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                }
            }
            "DiscreteDerivative" => {
                let (g, x0) = self.args(i, |a| Ok((a.vec("gainval")?, a.vec("ICPrevScaledInput")?)))?;
                let (g, p) = (self.par(i, "gainval", &g), self.par(i, "ICPrevScaledInput", &x0));
                let d = self.mem(i, "before", n, "real_T");
                let ts = self.step(i);
                c.reset = looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                c.major = self.each(i, |q, k| format!("{} * {} / {ts} - {}", g.at(k), q.u(i, 0, k), d.at(k)));
                c.update = looped(n, "i", &format!("{} = {} * {} / {ts};\n", d.at("i"), g.at("i"), self.u(i, 0, "i")));
            }
            "Trigonometry" => {
                let (a, b) = (self.part(i, 0), self.part(i, 1));
                let u = self.u(i, 0, "i");
                let class = s.ty[i].bus.as_ref().unwrap()[0].1.class;
                let (x, y) = (self.convert(class, None, &format!("sin({u})")), self.convert(class, None, &format!("cos({u})")));
                c.major = looped(a.n, "i", &format!("{} = {x};\n{} = {y};\n", a.at("i"), b.at("i")));
            }
            "Demux" => {
                let b = s.ty[i].bus.clone().unwrap();
                let mut off = 0;
                for p in 0..b.len() {
                    let o = self.part(i, p);
                    let from = if o.n == 1 { off.to_string() } else if off == 0 { "i".into() } else { format!("{off} + i") };
                    c.major += &looped(o.n, "i", &format!("{} = {};\n", o.at("i"), self.raw(nd.ins[0], &from)));
                    off += o.n;
                }
            }
            "MultiPortSwitch" => {
                let extra = self.setting(i, "DataPortForDefault") == "Additional data port";
                let m = ni - 1 - extra as usize;
                let zero = self.setting(i, "DataPortOrder").starts_with("Zero") as usize;
                let strict = self.setting(i, "DiagnosticForDefault") == "Error" && !extra;
                let u = self.u(i, 0, "0");
                let mut o = format!("switch ((int_T)fmin(fmax(trunc({u}), -1.0), 1000000.0)) {{\n");
                for k in 1..=m {
                    let last = k == m && !extra && !strict;
                    o += &format!("case {}:\n", k - zero);
                    if last {
                        o += "default:\n";
                    }
                    o += &format!("{}break;\n", self.pass(i, k)?);
                }
                if extra {
                    o += &format!("default:\n{}break;\n", self.pass(i, m + 1)?);
                } else if strict {
                    o += &format!("default:\nrt_fail(\"The control input of '{}' chooses no data port.\");\nbreak;\n", quiet(&nd.path));
                }
                c.major = o + "}\n";
            }
            "ManualSwitch" => c.major = self.pass(i, (self.setting(i, "sw") == "0") as usize)?,
            "BusCreator" => {
                let b = s.ty[i].bus.clone().unwrap();
                for (j, k) in nd.ins.iter().enumerate() {
                    let to = format!("{}.{}", self.at[i], members(&b)[j]);
                    c.major += &self.carry(i, &to, &b[j].1, &self.at[*k].clone(), &s.ty[*k])?;
                }
            }
            "BusSelector" | "BusAssignment" => {
                let pick = kind == "BusSelector";
                let names = crate::sim::split_top(&self.setting(i, if pick { "OutputSignals" } else { "AssignedSignals" }));
                if !pick {
                    c.major = self.pass(i, 0)?;
                }
                for (j, q) in names.iter().enumerate() {
                    let Some((at, ty)) = self.element(if pick { nd.ins[0] } else { i }, q) else { return self.fail(i, &format!("the bus has no signal '{q}'.")) };
                    c.major += &match &s.ty[i].bus {
                        _ if !pick => self.carry(i, &at, &ty, &self.at[nd.ins[j + 1]].clone(), &s.ty[nd.ins[j + 1]])?,
                        Some(b) if names.len() > 1 || self.setting(i, "OutputAsBus") == "on" => self.carry(i, &format!("{}.{}", self.at[i], members(b)[j]), &b[j].1, &at, &ty)?,
                        _ => self.carry(i, &self.at[i].clone(), &s.ty[i], &at, &ty)?,
                    };
                }
            }
            "SwitchCase" => {
                let v = self.args(i, |a| a.value("CaseConditions"))?;
                let Value::Cell(v) = v else { return self.fail(i, "the cases must be a cell array.") };
                let mut o = format!("{{\nconst real_T u = trunc({});\n", self.u(i, 0, "0"));
                let outs = s.ty[i].bus.as_ref().map_or(0, |b| b.len());
                let mut e = String::new();
                for (k, x) in v.data.iter().enumerate() {
                    let on: Vec<String> = x.tensor()?.re.iter().filter(|x| !x.is_nan()).map(|x| format!("u == {}", num(*x))).collect();
                    e += &format!("{} ? {k} : ", if on.is_empty() { "0".to_string() } else { on.join(" || ") });
                }
                o += &format!("const int_T k = {e}{};\n", v.data.len());
                for p in 0..outs {
                    o += &format!("{} = k == {p};\n", self.part(i, p).name);
                }
                c.major = o + "}\n";
            }
            "FunctionCallGenerator" => {
                let m = self.args(i, |a| a.num("numberOfIterations"))?;
                let p = self.par(i, "numberOfIterations", &[m]).name;
                let hit = self.hit(i);
                c.major = self.put(i, "0", &if hit.is_empty() { p } else { format!("{hit} ? {p} : 0.0") });
                c.always = true;
            }
            "PreLookup" => {
                let (x, clip) = self.args(i, |a| Ok((a.vec("BreakpointsData")?, a.is("ExtrapMethod", "Clip"))))?;
                let (m, lo, hi) = (x.len(), num(x[0]), num(x[x.len() - 1]));
                let x = self.list(i, "BreakpointsData", &x);
                let (a, b) = (self.part(i, 0), self.part(i, 1));
                let u = self.u(i, 0, "i");
                let u = if clip { format!("rt_clamp({u}, {lo}, {hi})") } else { u };
                let e = format!("const real_T u = {u};\nconst int_T k = rt_place({x}, {m}, u);\n{} = (uint32_T)k;\n{} = (u - ({x})[k]) / (({x})[k + 1] - ({x})[k]);\n", a.at("i"), b.at("i"));
                c.major = if a.n == 1 { format!("{{\n{e}}}\n") } else { looped(a.n, "i", &e) };
            }
            "LookupTableDynamic" => {
                let how = method(&self.setting(i, "LookUpMeth"));
                let m = self.un(i, 1);
                if [1, 2].iter().any(|j| self.uty(i, *j).class != Class::Double || self.un(i, *j) != m) || m < 2 {
                    return self.fail(i, "the breakpoints and the values must be of class double and have the same number of elements in generated code.");
                }
                let (x, y) = (self.at[nd.ins[1]].clone(), self.at[nd.ins[2]].clone());
                let e = self.each(i, |g, k| format!("rt_look({x}, {y}, {m}, {}, {how})", g.u(i, 0, k)));
                c.major = format!("for (int_T k = 1; k < {m}; k++) {{\nif (!({x}[k] > {x}[k - 1])) {{\nrt_fail(\"The breakpoints of '{}' must increase.\");\n}}\n}}\n{e}", quiet(&nd.path));
            }
            "Lookup_n-D" | "Interpolation_n-D" | "LookupNDDirect" => return self.table(i),
            "SampleTimeMath" => {
                let w = self.args(i, |a| a.num("weightValue"))?;
                let w = self.par(i, "weightValue", &[w]).name;
                let (o, ts) = (self.setting(i, "TsampMathOp"), self.step(i));
                c.major = self.each(i, |g, k| {
                    let u = g.u(i, 0, k);
                    match o.as_str() { "+" | "-" | "*" | "/" => format!("{u} {o} ({w} * {ts})"), "Ts Only" => format!("{w} * {ts}"), _ => format!("1.0 / ({w} * {ts})") }
                });
            }
            "Polyval" => {
                let p = self.args(i, |a| a.vec("Coefs"))?;
                let m = p.len();
                let p = self.list(i, "Coefs", &p);
                c.major = self.each(i, |g, k| format!("rt_polyval({p}, {m}, {})", g.u(i, 0, k)));
            }
            "Selector" | "Assignment" => return self.choose(i),
            "IndexVector" => {
                let base = self.setting(i, "DataPortOrder").starts_with("One") as u8;
                let m = self.uty(i, 1).numel();
                let e = format!("k{}", if n > 1 { format!(" + i * {m}") } else { String::new() });
                let v = self.raw(nd.ins[1], &e);
                let b = self.set(i, "i", &v);
                c.major = format!("{{\nconst int_T k = rt_pick({}, {base}, {m});\n{}{}}}\n", self.u(i, 0, "0"), if m == 1 { "(void)k;\n" } else { "" }, looped(n, "i", &b));
            }
            "Find" => {
                let base = (self.setting(i, "IndexMode") == "One-based") as u8;
                let m = self.un(i, 0);
                let u = self.raw(nd.ins[0], "i");
                let (a, b) = if s.ty[i].bus.is_some() { (self.part(i, 0), Some(self.part(i, 1))) } else { (Named { name: self.at[i].clone(), n: m }, None) };
                let list = |f: &dyn Fn(&Named) -> String| std::iter::once(&a).chain(&b).map(f).collect::<String>();
                let zero = looped(m, "i", &list(&|x| format!("{} = 0;\n", x.at("i"))));
                let mut set = format!("{} = i + {base}.0;\n", a.at("n"));
                if let Some(b) = &b {
                    set += &format!("{} = {u};\n", b.at("n"));
                }
                let one = format!("if ({u} != 0) {{\n{set}n++;\n}}\n");
                c.major = if m == 1 { format!("{zero}if ({u} != 0) {{\n{}}}\n", set.replace("i + ", "")) } else { format!("{{\nint_T n = 0;\n{zero}{}}}\n", looped(m, "i", &one)) };
            }
            "MinMaxRunningResettable" => {
                let f = if self.setting(i, "Function") == "max" { "fmax" } else { "fmin" };
                let x0 = self.args(i, |a| a.vec("vinit"))?;
                let p = self.par(i, "vinit", &x0);
                let d = self.mem(i, "best", n, "real_T");
                c.reset = looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                c.major = self.each(i, |g, k| format!("{f}({} != 0.0 ? {} : {}, {})", g.u(i, 1, "0"), p.at(k), d.at(k), g.u(i, 0, k)));
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), self.read(i, "i")));
                c.free = true;
            }
            "Reshape" | "Squeeze" | "SignalSpecification" => c.major = self.pass(i, 0)?,
            "Concatenate" => c.major = self.stack(i),
            "DataTypeConversion" => {
                c.major = match s.ty[nd.ins[0]].fix {
                    Some(f) if self.setting(i, "ConvertRealWorld").starts_with("Stored") => self.each(i, |g, k| {
                        let u = g.u(i, 0, k);
                        format!("round({} / {})", if f.bias == 0.0 { u } else { format!("({u} - {})", num(f.bias)) }, num(f.slope))
                    }),
                    _ if s.ty[i].bus.is_none() && nd.fit.as_ref().is_some_and(|f| f.stored) => self.each(i, |g, k| g.u(i, 0, k)),
                    _ => self.pass(i, 0)?,
                };
            }
            "ComplexToRealImag" | "ComplexToMagnitudeAngle" => {
                let polar = kind.ends_with("Angle");
                let how = self.setting(i, "Output");
                let m = self.uty(i, 0).numel();
                let re = self.u(i, 0, &at(m, 1, 0));
                let im = if self.uty(i, 0).complex { self.u(i, 0, &at(m, 1, m)) } else { "0.0".into() };
                let (p, q) = if polar { (format!("hypot({re}, {im})"), format!("atan2({im}, {re})")) } else { (re, im) };
                c.major = if how.contains(" and ") {
                    let class = s.ty[i].bus.as_ref().unwrap()[0].1.class;
                    let (a, b) = (self.part(i, 0), self.part(i, 1));
                    let (p, q) = (self.convert(class, None, &p), self.convert(class, None, &q));
                    looped(m, "i", &format!("{} = {p};\n{} = {q};\n", a.at("i"), b.at("i")))
                } else {
                    let b = self.put(i, "i", if matches!(how.as_str(), "Imag" | "Angle") { &q } else { &p });
                    looped(m, "i", &b)
                };
            }
            "RealImagToComplex" | "MagnitudeAngleToComplex" => {
                let polar = kind.starts_with("Mag");
                let second = matches!(self.setting(i, "Input").as_str(), "Imag" | "Angle");
                let v = self.args(i, |a| a.vec("ConstantPart"))?;
                let m = n / 2;
                let (p, q) = if ni > 1 { (self.u(i, 0, "i"), self.u(i, 1, "i")) } else {
                    let v = self.par(i, "ConstantPart", &v).at("i");
                    if second { (v, self.u(i, 0, "i")) } else { (self.u(i, 0, "i"), v) }
                };
                let (p, q) = if polar { (format!("{p} * cos({q})"), format!("{p} * sin({q})")) } else { (p, q) };
                let b = self.put(i, &at(m, 1, 0), &p) + &self.put(i, &at(m, 1, m), &q);
                c.major = looped(m, "i", &b);
            }
            "IntervalTest" | "IntervalTestDynamic" => {
                let on = |g: &Self, n: &str| g.setting(i, n) == "on";
                let (right, left) = (on(self, "IntervalClosedRight"), on(self, "IntervalClosedLeft"));
                let (lo, v, hi) = if ni == 1 {
                    let (lo, hi) = self.args(i, |a| Ok((a.vec("lowlimit")?, a.vec("uplimit")?)))?;
                    (self.par(i, "lowlimit", &lo).at("i"), self.u(i, 0, "i"), self.par(i, "uplimit", &hi).at("i"))
                } else {
                    (self.u(i, 2, "i"), self.u(i, 1, "i"), self.u(i, 0, "i"))
                };
                c.major = self.truth(i, &format!("{v} {} {lo} && {v} {} {hi}", if left { ">=" } else { ">" }, if right { "<=" } else { "<" }));
            }
            "CombinatorialLogic" => {
                let v = self.args(i, |a| a.tensor("TruthTable"))?;
                let r = v.rows();
                let m = self.un(i, 0);
                let p = self.list(i, "TruthTable", &v.re);
                let row = (0..m).map(|k| format!("({} != 0) * {}", self.raw(nd.ins[0], &k.to_string()), 1usize << (m - 1 - k))).collect::<Vec<_>>().join(" + ");
                let b = self.set(i, "i", &format!("({p})[row{}] != 0.0", if n > 1 { format!(" + i * {r}") } else { String::new() }));
                c.major = format!("{{\nconst int_T row = {row};\n{}}}\n", looped(n, "i", &b));
            }
            "BitwiseOperator" | "ArithShift" | "BitSet" | "BitClear" => {
                let op = match kind { "BitSet" => "OR".into(), "BitClear" => "CLEAR".into(), "ArithShift" => "SHIFT".into(), _ => self.setting(i, "logicop") };
                let class = crate::sim::kernel::joint_class(nd.ins.iter().map(|k| &s.ty[*k]));
                let (lo, hi) = class.int_range().unwrap_or((0.0, 4_294_967_295.0));
                if op == "SHIFT" {
                    let v = self.args(i, |a| a.vec("BitShiftNumber"))?;
                    let left = self.setting(i, "BitShiftDirection") == "Left" || self.setting(i, "BitShiftDirection") == "Bidirectional";
                    let v: Vec<f64> = v.iter().map(|v| 2f64.powi(if left { *v } else { -v } as i32)).collect();
                    let v = self.par(i, "Factor", &v);
                    c.major = self.each(i, |g, k| format!("rt_wrap(floor({} * {}), {}, {})", g.u(i, 0, k), v.at(k), num(lo), num(hi)));
                    return Ok(c);
                }
                let all = (hi - lo) as u64;
                let mask = match kind {
                    "BitwiseOperator" if self.setting(i, "UseBitMask") == "on" && op != "NOT" => Some(self.args(i, |a| a.num("BitMask"))? as i64 as u64),
                    "BitwiseOperator" => None,
                    _ => Some(1u64 << self.args(i, |a| a.whole("iBit", 0.0, 52.0))?),
                };
                let mut e = format!("rt_bits({})", self.u(i, 0, "i"));
                let more: Vec<String> = mask.into_iter().map(|m| format!("UINT64_C({m:#x})")).chain((1..ni).map(|j| format!("rt_bits({})", self.u(i, j, "i")))).collect();
                for m in more {
                    e = match op.trim_start_matches('N') { "AND" => format!("({e} & {m})"), "OR" => format!("({e} | {m})"), "XOR" => format!("({e} ^ {m})"), "CLEAR" => format!("({e} & ~{m})"), _ => e };
                }
                if matches!(op.as_str(), "NAND" | "NOR" | "NOT") {
                    e = format!("~{e}");
                }
                let v = if lo < 0.0 { format!("(real_T)bits > {} ? (real_T)bits - {} - 1.0 : (real_T)bits", num(hi), num(all as f64)) } else { "(real_T)bits".into() };
                let b = format!("const uint64_T bits = {e} & UINT64_C({all:#x});\n{}", self.put(i, "i", &v));
                c.major = if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
            }
            "DeadZoneDynamic" | "SaturationDynamic" => {
                c.major = self.each(i, |g, k| {
                    let (hi, v, lo) = (g.u(i, 0, k), g.u(i, 1, k), g.u(i, 2, k));
                    if kind.starts_with('S') { limited(&v, &lo, &hi) } else { format!("{v} > {hi} ? {v} - {hi} : {v} < {lo} ? {v} - {lo} : 0.0") }
                });
            }
            "RateLimiterDynamic" => {
                let l = self.last(i);
                let d = self.mem(i, "before", n, "real_T");
                c.reset = looped(n, "i", &format!("{} = 0.0;\n", d.at("i")));
                c.major = self.each(i, |g, k| {
                    let (u, d) = (g.u(i, 1, k), d.at(k));
                    let h = format!("({t} - {l})");
                    format!("!isfinite({l}) ? {u} : {d} + {}", limited(&format!("{u} - {d}"), &format!("{} * {h}", g.u(i, 2, k)), &format!("{} * {h}", g.u(i, 0, k))))
                });
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), self.read(i, "i")));
                c.free = true;
            }
            "HitCross" => {
                let x = self.args(i, |a| a.num("HitCrossingOffset"))?;
                let x = self.par(i, "HitCrossingOffset", &[x]).name;
                let e = Edge::new(&self.setting(i, "HitCrossingDirection"));
                let d = self.mem(i, "before", n, "real_T");
                let (on, begun) = (self.mem(i, "on", 1, "boolean_T").name, self.mem(i, "begun", 1, "boolean_T").name);
                c.reset = format!("{on} = 0;\n{begun} = 0;\n");
                let (v, a) = (format!("({} - {x})", self.u(i, 0, "i")), d.at("i"));
                let mut pass = vec![];
                if e != Edge::Falling {
                    pass.push(format!("({a} < 0.0 && {v} >= 0.0)"));
                }
                if e != Edge::Rising {
                    pass.push(format!("({a} > 0.0 && {v} <= 0.0)"));
                }
                let rest = if e == Edge::Either { format!("{v} == 0.0") } else { format!("({v} == 0.0 && {on})") };
                c.major = self.truth(i, &format!("!{begun} ? {v} == 0.0 : {a} == 0.0 ? {rest} : ({})", pass.join(" || ")));
                let y = self.raw(i, "i");
                c.update = format!("{on} = 0;\n{}{begun} = 1;\n", looped(n, "i", &format!("{a} = {v};\nif ({y} != 0) {{\n{on} = 1;\n}}\n")));
                c.free = true;
            }
            "WrapToZero" => {
                let x = self.args(i, |a| a.vec("Threshold"))?;
                let x = self.par(i, "Threshold", &x);
                c.major = self.each(i, |g, k| format!("{0} > {1} ? 0.0 : {0}", g.u(i, 0, k), x.at(k)));
            }
            "SineLookup" | "CosineLookup" => {
                let f = if kind.starts_with('S') { "sin" } else { "cos" };
                c.major = self.each(i, |g, k| format!("{f}(6.283185307179586 * {})", g.u(i, 0, k)));
            }
            "InitialCondition" => {
                if s.ty[i].bus.is_some() {
                    return self.fail(i, "initial conditions of buses are not supported in generated code.");
                }
                let v = self.args(i, |a| a.vec("Value"))?;
                let v = self.par(i, "Value", &v);
                let d = self.mem(i, "first", 1, "boolean_T").name;
                c.reset = format!("{d} = 1;\n");
                let u = self.each(i, |g, k| g.u(i, 0, k));
                let e = self.each(i, |_, k| v.at(k));
                c.major = format!("if ({d}) {{\n{e}}} else {{\n{u}}}\n");
                c.minor = Some(u);
                c.update = format!("{d} = 0;\n");
                c.free = true;
            }
            "Width" => c.major = self.put(i, "0", &format!("{}.0", self.uty(i, 0).numel())),
            k if k == "Assertion" || k.starts_with("Check") => return self.check(i),
            _ => match self.more(i, kind)? {
                Some(m) => return Ok(m),
                None => return self.fail(i, &format!("blocks of type '{kind}' are not supported in generated code.")),
            },
        }
        Ok(c)
    }
    /// If: the first condition that holds turns its output on.
    fn branches(&mut self, i: usize, tests: &[&crate::sim::kernel::Calls]) -> R<Code> {
        let ins = self.s.nodes[i].ins.clone();
        let outs = self.s.ty[i].bus.as_ref().map_or(0, |b| b.len());
        let mut o = format!("{{\nint_T k = {};\n", tests.len());
        for (k, q) in tests.iter().enumerate() {
            let (before, e) = matlab::test(self, i, q, &ins)?;
            o += &format!("{before}if ({e}) {{\nk = {k};\n}} else {{\n");
        }
        o += &"}\n".repeat(tests.len());
        for p in 0..outs {
            o += &format!("{} = k == {p};\n", self.part(i, p).name);
        }
        Ok(Code { major: (o + "}\n").replace(" else {\n}", ""), ..Default::default() })
    }
    fn pid(&mut self, i: usize) -> R<Code> {
        let p = self.args(i, make::pid)?;
        let w = self.len(i);
        let mut c = Code::default();
        let par = |g: &mut Self, n: &str, v: f64| g.par(i, n, &[v]).name;
        let (kp, ki, kd) = (par(self, "P", p.p), par(self, "I", p.i), par(self, "D", p.d));
        let data = 1 + p.two.is_some() as usize;
        let (ep, ei, ed) = match p.two {
            Some((b, d)) => {
                let (b, d, r, y) = (par(self, "b", b), par(self, "c", d), self.u(i, 0, "i"), self.u(i, 1, "i"));
                (format!("({b} * {r} - {y})"), format!("({r} - {y})"), format!("({d} * {r} - {y})"))
            }
            None => (self.u(i, 0, "i"), self.u(i, 0, "i"), self.u(i, 0, "i")),
        };
        let lim = p.lim.map(|(lo, hi)| (par(self, "LowerSaturationLimit", lo), par(self, "UpperSaturationLimit", hi)));
        let (x0, f0) = (par(self, "InitialConditionForIntegrator", p.x0.0), par(self, "InitialConditionForFilter", p.x0.1));
        let ts = if p.discrete { self.step(i) } else { "0.0".into() };
        let each = |b: String| if w == 1 { format!("{{\n{b}}}\n") } else { looped(w, "i", &b) };
        // Integral, filter, and the last weighted input.
        let (xi, xf, old) = if p.discrete {
            let x = self.mem(i, "state", 3 * w, "real_T").name;
            c.reset = looped(w, "i", &format!("{x}[{}] = {x0};\n{x}[{}] = {f0};\n{x}[{}] = (real_T)NAN;\n", at(w, 3, 0), at(w, 3, 1), at(w, 3, 2)));
            (format!("{x}[{}]", at(w, 3, 0)), format!("{x}[{}]", at(w, 3, 1)), format!("{x}[{}]", at(w, 3, 2)))
        } else {
            let x = self.states(i).name;
            c.reset = looped(w, "i", &format!("{x}[{}] = {x0};\n{x}[{}] = {f0};\n", at(w, 2, 0), at(w, 2, 1)));
            (format!("{x}[{}]", at(w, 2, 0)), format!("{x}[{}]", at(w, 2, 1)), String::new())
        };
        let slope = match p.n {
            Some(n) => {
                let n = par(self, "N", n);
                let e = format!("{n} * ({kd} * {ed} - {xf})");
                if p.discrete && p.fm != 0.0 { format!("{e} / (1.0 + {} * {n} * {ts})", num(p.fm)) } else { e }
            }
            None if p.discrete => format!("{ts} > 0.0 && !isnan({old}) ? ({kd} * {ed} - {old}) / {ts} : 0.0"),
            None => "0.0".into(),
        };
        let now = if p.im != 0.0 { format!("{xi} + {} * {ts} * {ki} * {ei}", num(p.im)) } else { xi.clone() };
        let bound = |v: &str| lim.as_ref().map_or(v.to_string(), |(lo, hi)| limited(v, lo, hi));
        let show = each(format!("const real_T d = {slope};\n{}", self.put(i, "i", &bound(&format!("({kp} * {ep} + {now} + d)")))));
        if let Some(e) = p.reset {
            let d = self.mem(i, "trigger", 1, "real_T").name;
            let u = self.u(i, data, "0");
            let l = self.last(i);
            let h = self.edge(e, &d, &u);
            c.major = format!("if ({}{h}) {{\n{}}}\n", if e == Edge::Level { String::new() } else { format!("isfinite({l}) && ") }, c.reset);
            c.update = format!("{d} = {u};\n");
        }
        c.major += &show;
        c.minor = Some(show);
        // What the limits and tracking add to the integral.
        let stuck = lim.as_ref().filter(|_| p.clamp).map(|(lo, hi)| format!("(v > {hi} && g > 0.0) || (v < {lo} && g < 0.0)"));
        let mut more = String::new();
        if p.kb != 0.0 && lim.is_some() {
            let kb = par(self, "Kb", p.kb);
            more += &format!(" + {kb} * ({} - v)", bound("v"));
        }
        if let Some(k) = p.kt {
            let k = par(self, "Kt", k);
            let j = self.s.nodes[i].ins.len() - 1;
            more += &format!(" + {k} * ({} - {})", self.u(i, j, "i"), bound("v"));
        }
        let uses = stuck.is_some() || !more.is_empty();
        if p.discrete {
            let im = num(p.im);
            let rest = num(1.0 - p.im);
            let g = match &stuck {
                Some(s) => format!("({s} ? {} : {rest} * g)", if p.im == 0.0 { "0.0".to_string() } else { format!("-{im} * g") }),
                None => format!("{rest} * g"),
            };
            let v = if uses { format!("const real_T v = {kp} * {ep} + x + d;\n") } else { String::new() };
            c.update += &each(format!("const real_T g = {ki} * {ei};\nconst real_T d = {slope};\nconst real_T x = {xi} + {im} * {ts} * g;\n{v}{xi} = x + {ts} * ({g}{more});\n{xf} += {ts} * d;\n{old} = {kd} * {ed};\n"));
        } else {
            let dx = self.slopes(i).name;
            let v = if uses { format!("const real_T v = {kp} * {ep} + {xi} + d;\n") } else { String::new() };
            let g = stuck.map_or("g".into(), |s| format!("({s} ? 0.0 : g)"));
            let b = each(format!("const real_T g = {ki} * {ei};\nconst real_T d = {slope};\n{v}{dx}[{}] = {g}{more};\n{dx}[{}] = d;\n", at(w, 2, 0), at(w, 2, 1)));
            c.deriv = if p.reset == Some(Edge::Level) { format!("if ({} == 0.0) {{\n{b}}}\n", self.u(i, data, "0")) } else { b };
        }
        Ok(c)
    }
    fn second(&mut self, i: usize) -> R<Code> {
        let on = |g: &Self, n: &str| g.setting(i, n) == "on";
        let (lx, lv) = (on(self, "LimitX"), on(self, "LimitDXDT"));
        let (x0, v0, lx, lv) = self.args(i, |a| Ok((a.vec("ICX")?, a.vec("ICDXDT")?, if lx { Some((a.num("LowerLimitX")?, a.num("UpperLimitX")?)) } else { None }, if lv { Some((a.num("LowerLimitDXDT")?, a.num("UpperLimitDXDT")?)) } else { None })))?;
        let w = self.len(i) / 2;
        let (x0, v0) = (self.par(i, "ICX", &x0), self.par(i, "ICDXDT", &v0));
        let names = |g: &mut Self, n: &str, l: Option<(f64, f64)>| l.map(|(lo, hi)| (g.par(i, &format!("LowerLimit{n}"), &[lo]).name, g.par(i, &format!("UpperLimit{n}"), &[hi]).name));
        let (lx, lv) = (names(self, "X", lx), names(self, "DXDT", lv));
        let x = self.states(i).name;
        let (p, v) = (format!("{x}[{}]", at(w, 1, 0)), format!("{x}[{}]", at(w, 1, w)));
        let dx = self.slopes(i).name;
        let mut c = Code { reset: looped(w, "i", &format!("{p} = {};\n{v} = {};\n", x0.at("i"), v0.at("i"))), ..Default::default() };
        let each = |b: String| if w == 1 { format!("{{\n{b}}}\n") } else { looped(w, "i", &b) };
        let mut b = format!("real_T p = {p}, v = {v};\n");
        if let Some((lo, hi)) = &lv {
            b += &format!("v = {};\n", limited("v", lo, hi));
        }
        if let Some((lo, hi)) = &lx {
            b += &format!("if ((p >= {hi} && v > 0.0) || (p <= {lo} && v < 0.0)) {{\nv = 0.0;\n}}\np = {};\n", limited("p", lo, hi));
        }
        let class = self.s.ty[i].bus.as_ref().unwrap()[0].1.class;
        let (e1, e2) = (self.convert(class, None, "p"), self.convert(class, None, "v"));
        let show = format!("{} = {e1};\n{} = {e2};\n", self.part(i, 0).at("i"), self.part(i, 1).at("i"));
        c.major = each(format!("{b}{p} = p;\n{v} = v;\n{show}"));
        c.minor = Some(each(b + &show));
        let out = |l: &Option<(String, String)>, s: &str, d: &str| l.as_ref().map(|(lo, hi)| format!("({s} >= {hi} && {d} > 0.0) || ({s} <= {lo} && {d} < 0.0)"));
        let u = self.u(i, 0, "i");
        let speed = out(&lx, &p, &v).map_or(v.clone(), |o| format!("{o} ? 0.0 : {v}"));
        let wall: Vec<String> = out(&lv, &v, &u).into_iter().chain(out(&lx, &p, &u).map(|o| format!("(({o}) && {v} == 0.0)"))).collect();
        let push = if wall.is_empty() { u } else { format!("{} ? 0.0 : {u}", wall.join(" || ")) };
        c.deriv = looped(w, "i", &format!("{dx}[{}] = {speed};\n{dx}[{}] = {push};\n", at(w, 1, 0), at(w, 1, w)));
        Ok(c)
    }
    /// A delay whose length comes from a port, or that starts anew on a signal.
    fn delay(&mut self, i: usize) -> R<Code> {
        let port = self.setting(i, "DelayLengthSource") == "Input port";
        let (x0, m) = self.args(i, |a| Ok((a.vec("InitialCondition")?, a.whole(if port { "DelayLengthUpperLimit" } else { "DelayLength" }, 0.0, 1e7)?)))?;
        let reset = Some(self.setting(i, "ExternalReset")).filter(|r| !r.eq_ignore_ascii_case("none")).map(|r| Edge::new(&r));
        let (w, class) = (self.len(i), self.s.ty[i].class);
        let mut c = Code::default();
        if self.s.ty[i].bus.is_some() {
            return self.fail(i, "code for a bus delayed by several samples is not supported. Delay its elements one by one.");
        }
        if m == 0 {
            c.major = self.pass(i, 0)?;
            return Ok(c);
        }
        let ct = super::runtime::ctype(class);
        let (d, first) = (self.mem(i, "state", m * w, ct), self.mem(i, "oldest", 1, "int_T").name);
        let full = x0.len() == m * w;
        let p = self.par(i, "InitialCondition", if full && x0.len() > w { &x0[..w] } else { &x0 });
        let one = self.convert(class, None, &p.at("i"));
        let place = |k: &str| if w == 1 { d.at(k) } else { d.at(&format!("({k}) * {w} + i")) };
        let fill = |v: &str| looped(m, "k", &looped(w, "i", &format!("{} = {v};\n", place(if m == 1 { "0" } else { "k" }))));
        c.reset = if full && m * w > 1 {
            let q = self.array(i, "InitialStates", &x0);
            let e = self.convert(class, None, &q.at("i"));
            looped(m * w, "i", &format!("{} = {e};\n", d.at("i")))
        } else {
            fill(&one)
        } + &format!("{first} = 0;\n");
        let mut old = place(&if port { format!("({first} + {m} - k) % {m}") } else { first.clone() });
        let mut anew = String::new();
        if let Some(e) = reset {
            let t = self.mem(i, "trigger", 1, "real_T").name;
            let u = self.u(i, 1 + port as usize, "0");
            anew = self.edge(e, &t, &u);
            c.reset += &format!("{t} = (real_T)NAN;\n");
            c.update = format!("if ({anew}) {{\n{}}}\n{t} = {u};\n", fill(&one));
            old = format!("({anew}) ? {one} : {old}");
        }
        let _ = anew;
        let pass = self.pass(i, 0)?;
        let b = self.set(i, "i", &old);
        let show = looped(w, "i", &b);
        c.major = if port { format!("{{\nconst int_T k = (int_T)fmin(fmax({}, 0.0), {m}.0);\nif (k == 0) {{\n{pass}}} else {{\n{show}}}\n}}\n", self.u(i, 1, "0")) } else { show };
        let v = if self.uty(i, 0).class == class { self.raw(self.s.nodes[i].ins[0], "i") } else { self.u(i, 0, "i") };
        c.update += &(looped(w, "i", &format!("{} = {v};\n", place(&first))) + &format!("{first} = ({first} + 1) % {m};\n"));
        Ok(c)
    }
    fn table(&mut self, i: usize) -> R<Code> {
        let kind = self.kind(i);
        let ni = self.s.nodes[i].ins.len();
        let n = self.len(i);
        let mut c = Code::default();
        let (t, nd) = self.args(i, |a| Ok((a.tensor("Table")?, a.whole("NumberOfTableDimensions", 1.0, 30.0)?)))?;
        let mut d = if nd == 1 { vec![t.re.len()] } else { t.dims.clone() };
        d.resize(d.len().max(nd), 1);
        if kind == "LookupNDDirect" {
            let free = nd - ni;
            let m: usize = d[..free].iter().product();
            let p = self.array(i, "Table", &t.re);
            let mut e = vec![];
            let mut step = m;
            for j in 0..ni {
                e.push(format!("(int_T)fmin(fmax({}, 0.0), {}.0){}", self.u(i, j, "0"), d[free + j] - 1, if step == 1 { String::new() } else { format!(" * {step}") }));
                step *= d[free + j];
            }
            let b = self.put(i, "i", &p.at(if n == 1 { "k" } else { "k + i" }));
            c.major = format!("{{\nconst int_T k = {};\n{}{}}}\n", e.join(" + "), if p.n == 1 { "(void)k;\n" } else { "" }, looped(n, "i", &b));
            return Ok(c);
        }
        let z = self.list(i, "Table", &t.re);
        let how = self.setting(i, "InterpMethod");
        let mut b = ints("dims", &d) + &format!("int_T at[{nd}];\nreal_T part[{nd}];\n");
        if kind == "Interpolation_n-D" {
            for j in 0..nd {
                b += &format!("at[{j}] = (int_T)fmin(fmax({}, 0.0), {}.0);\npart[{j}] = {};\n", self.u(i, 2 * j, "i"), d[j] - 1, if how == "Flat" { "0.0".into() } else { self.u(i, 2 * j + 1, "i") });
            }
        } else {
            let mut x = vec![];
            for j in 0..nd {
                x.push(self.args(i, |a| a.vec(&format!("BreakpointsForDimension{}", j + 1)))?);
            }
            let clip = self.setting(i, "ExtrapMethod") == "Clip";
            if how == "Cubic spline" && nd == 1 {
                let m = more::bends(&x[0], &t.re)?;
                let (k, lo, hi) = (m.len(), num(x[0][0]), num(x[0][m.len() - 1]));
                let (x, m) = (self.list(i, "Breakpoints", &x[0]), self.list(i, "Bends", &m));
                c.major = self.each(i, |g, q| {
                    let u = g.u(i, 0, q);
                    format!("rt_spline({x}, {z}, {m}, {k}, {})", if clip { format!("rt_clamp({u}, {lo}, {hi})") } else { u })
                });
                return Ok(c);
            }
            let (flat, near) = (matches!(how.as_str(), "Flat" | "Above"), how == "Nearest");
            if !flat && !near && !how.starts_with("Linear") {
                return self.fail(i, &format!("the interpolation method '{how}' is not supported in generated code."));
            }
            for (j, x) in x.iter().enumerate() {
                let (m, lo, hi) = (x.len(), num(x[0]), num(x[x.len() - 1]));
                let l = self.list(i, &format!("Breakpoints{}", j + 1), x);
                let u = self.u(i, j, "i");
                let u = if clip || flat || near { format!("rt_clamp({u}, {lo}, {hi})") } else { u };
                b += &format!("part[{j}] = {u};\nat[{j}] = rt_place({l}, {m}, part[{j}]);\npart[{j}] = (part[{j}] - ({l})[at[{j}]]) / (({l})[at[{j}] + 1] - ({l})[at[{j}]]);\n");
                if flat || near {
                    b += &format!("part[{j}] = part[{j}] >= {} ? 1.0 : 0.0;\n", if flat { "1.0" } else { "0.5" });
                }
            }
        }
        b += &self.put(i, "i", &format!("rt_corners({z}, dims, {nd}, at, part)"));
        c.major = if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
        Ok(c)
    }
    /// Selector and Assignment.
    fn choose(&mut self, i: usize) -> R<Code> {
        let write = self.kind(i) == "Assignment";
        let p = self.args(i, |a| more::picks(a, 1 + write as usize))?;
        let nd = &self.s.nodes[i];
        let whole = self.uty(i, 0).clone();
        let dims = more::seen(&whole, p.len())?;
        let u: Vec<&Ty> = nd.ins.iter().map(|k| &self.s.ty[*k]).collect();
        let sizes: Vec<usize> = p.iter().zip(&dims).map(|(p, n)| p.len(*n, &u)).collect();
        let total: usize = sizes.iter().product();
        let wide = sizes.iter().filter(|n| **n > 1).count();
        let (mut tables, mut e, mut step) = (String::new(), vec![], 1);
        for (d, (p, n)) in p.iter().zip(&dims).enumerate() {
            let k = if sizes[d] == 1 { "0".to_string() } else if wide == 1 { "i".into() } else { format!("i{}", d + 1) };
            let x = match p {
                Pick::All => k,
                Pick::Fixed(v) => {
                    if v.iter().any(|x| x >= n) {
                        return self.fail(i, &format!("an index exceeds the width of the signal, which is {n}."));
                    }
                    if v.len() == 1 { v[0].to_string() } else if v.windows(2).all(|w| w[1] == w[0] + 1) { if v[0] == 0 { k } else { format!("{} + {k}", v[0]) } } else {
                        tables += &ints(&format!("at{}", d + 1), v);
                        format!("at{}[{k}]", d + 1)
                    }
                }
                Pick::Port(j, b) => format!("rt_pick({}, {b}, {n})", self.u(i, *j, &k)),
                Pick::From(j, b, m) => {
                    if m > n {
                        return self.fail(i, &format!("{m} elements cannot be taken from a signal with {n}."));
                    }
                    let s = format!("rt_pick({}, {b}, {})", self.u(i, *j, "0"), n - m + 1);
                    if k == "0" { s } else { format!("{s} + {k}") }
                }
            };
            if x != "0" {
                e.push(match step { 1 => x, _ if x.contains(' ') && !x.starts_with("rt_pick") || x.contains(") + ") => format!("({x}) * {step}"), _ => format!("{x} * {step}") });
            }
            step *= n;
        }
        let from = if e.is_empty() { "0".to_string() } else { e.join(" + ") };
        let k = if total == 1 { "0" } else if wide == 1 { "i" } else { "n" };
        let more = |a: &str, o: usize| if a == "0" { o.to_string() } else { format!("{a} + {o}") };
        let mut b;
        let mut c = Code::default();
        if write {
            c.major = self.pass(i, 0)?;
            let src = nd.ins[1];
            let (m, class) = (self.uty(i, 1).numel(), self.s.ty[i].class);
            if m != 1 && m != total {
                return self.fail(i, &format!("{m} values cannot replace {total} elements."));
            }
            let get = |g: &mut Self, k: &str| if g.s.ty[src].class == class && g.s.nodes[i].fit.as_ref().is_none_or(|f| f.fix.is_none()) { g.raw(src, k) } else {
                let u = g.read(src, k);
                g.convert(class, g.s.nodes[i].fit.as_ref(), &u)
            };
            let q = if m == 1 { "0" } else { k };
            let v = get(self, q);
            b = self.set(i, &from, &v);
            if whole.complex {
                let v = if self.uty(i, 1).complex { get(self, &more(q, m)) } else { "0.0".into() };
                b += &self.set(i, &more(&from, whole.numel()), &v);
            }
        } else {
            b = self.set(i, k, &self.raw(nd.ins[0], &from));
            if whole.complex {
                b += &self.set(i, &more(k, total), &self.raw(nd.ins[0], &more(&from, whole.numel())));
            }
        }
        if k == "n" {
            b += "n++;\n";
        }
        for (d, n) in sizes.iter().enumerate().filter(|x| *x.1 > 1) {
            b = looped(*n, &if wide == 1 { "i".to_string() } else { format!("i{}", d + 1) }, &b);
        }
        if k == "n" {
            b = format!("int_T n = 0;\n{b}");
        }
        c.major += &if k == "n" || !tables.is_empty() { format!("{{\n{tables}{b}}}\n") } else { b };
        Ok(c)
    }
    /// Blocks that watch a condition.
    fn check(&mut self, i: usize) -> R<Code> {
        let kind = self.kind(i);
        let ins = self.s.nodes[i].ins.clone();
        let own = kind == "Assertion";
        let on = |g: &Self, n: &str| g.setting(i, n) == "on";
        let (enabled, halt) = if own { (on(self, "Enabled"), on(self, "StopWhenAssertionFail")) } else { (on(self, "enabled"), on(self, "stopWhenAssertionFail")) };
        if own && enabled && !self.setting(i, "AssertionFailFcn").trim().is_empty() {
            return self.fail(i, "a program to run when an assertion fails is not supported in generated code.");
        }
        let n = ins.iter().map(|k| self.len(*k)).max().unwrap_or(1);
        let mut c = Code::default();
        let limit = |g: &mut Self, p: &str| -> R<String> {
            let v = g.args(i, |a| a.vec(p))?;
            Ok(g.par(i, p, &v).at("i"))
        };
        let v = self.u(i, ins.len() - 1, "i");
        let ok = match kind.as_str() {
            "Assertion" => format!("{v} != 0.0"),
            "CheckStaticLowerBound" => format!("{v} >= {}", limit(self, "min")?),
            "CheckStaticUpperBound" => format!("{v} <= {}", limit(self, "max")?),
            "CheckStaticRange" => format!("{v} >= {} && {v} <= {}", limit(self, "min")?, limit(self, "max")?),
            "CheckStaticGap" => format!("{v} <= {} || {v} >= {}", limit(self, "min")?, limit(self, "max")?),
            "CheckDynamicLowerBound" => format!("{} < {v}", self.u(i, 0, "i")),
            "CheckDynamicUpperBound" => format!("{} > {v}", self.u(i, 0, "i")),
            "CheckDynamicRange" => format!("{} < {v} && {v} < {}", self.u(i, 1, "i"), self.u(i, 0, "i")),
            "CheckDynamicGap" => format!("{v} < {} || {v} > {}", self.u(i, 1, "i"), self.u(i, 0, "i")),
            "CheckDiscreteGradient" => {
                let g = limit(self, "gradient")?;
                let (d, b) = (self.mem(i, "before", n, "real_T"), self.mem(i, "begun", 1, "boolean_T").name);
                c.reset = format!("{b} = 0;\n");
                c.update = looped(n, "i", &format!("{} = {v};\n", d.at("i"))) + &format!("{b} = 1;\n");
                format!("!{b} || fabs({v} - {}) < {g}", d.at("i"))
            }
            k => return self.fail(i, &format!("blocks of type '{k}' are not supported in generated code.")),
        };
        let y = self.at[i].clone();
        c.major = format!("{y} = 1;\n{}", looped(n, "i", &format!("if (!({ok})) {{\n{y} = 0;\n}}\n")));
        if enabled && halt {
            c.update += &format!("if (!{y}) {{\nrt_fail(\"Assertion detected in '{}'.\");\n}}\n", quiet(&self.s.nodes[i].path));
        }
        c.free = true;
        Ok(c)
    }
}
