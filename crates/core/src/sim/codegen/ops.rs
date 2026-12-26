//! C code of the blocks the engine computes itself.
use super::gen::*;
use crate::sim::engine::*;
use crate::sim::kernel::Edge;
use crate::value::*;

/// A function of one number, by the names the Math and Trigonometry blocks use.
fn map1(kind: &str, o: &str, u: &str) -> Option<String> {
    Some(match (kind, o) {
        ("Abs", _) => format!("fabs({u})"),
        ("Sqrt", "signedSqrt") => format!("copysign(sqrt(fabs({u})), {u})"),
        ("Sqrt", "rSqrt") => format!("1.0 / sqrt({u})"),
        ("Sqrt", _) => format!("sqrt({u})"),
        (_, "exp" | "log10" | "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "floor" | "ceil" | "round" | "log") => format!("{o}({u})"),
        (_, "fix") => format!("trunc({u})"),
        (_, "10^u") => format!("pow(10.0, {u})"),
        (_, "square" | "magnitude^2") => format!("{u} * {u}"),
        (_, "conj") => u.into(),
        (_, "reciprocal") => format!("1.0 / {u}"),
        _ => return None,
    })
}
pub fn relation(r: Rel) -> &'static str {
    match r {
        Rel::Eq => "==",
        Rel::Ne => "!=",
        Rel::Lt => "<",
        Rel::Le => "<=",
        Rel::Ge => ">=",
        Rel::Gt => ">",
    }
}
pub fn limited(v: &str, lo: &str, hi: &str) -> String {
    format!("fmax(fmin({v}, {hi}), {lo})")
}

impl Gen<'_> {
    /// Setting of the block behind a node.
    pub fn setting(&self, i: usize, n: &str) -> String {
        self.s.nodes[i].src.as_ref().map_or(String::new(), |s| s.0.get(n).to_string())
    }
    pub fn kind(&self, i: usize) -> String {
        self.s.nodes[i].src.as_ref().map_or(String::new(), |s| s.0.kind.clone())
    }
    /// `o = c * x + d * u` for matrices stored by columns; zero elements are left out.
    fn affine(&mut self, i: usize, parts: &[(&Tensor, Arr, Vec<String>)], rows: usize, to: impl Fn(&str) -> String) -> String {
        let mut o = String::new();
        for r in 0..rows {
            let mut t = vec![];
            for (m, p, v) in parts {
                for (c, v) in v.iter().enumerate() {
                    let k = r + c * m.rows();
                    if m.re[k] != 0.0 {
                        t.push(format!("{} * {v}", p.at(&k.to_string())));
                    }
                }
            }
            o += &format!("{} = {};\n", to(&r.to_string()), if t.is_empty() { "0.0".to_string() } else { t.join("\n+ ") });
        }
        let _ = i;
        o
    }
    fn matrix(&mut self, i: usize, n: &str, t: &Tensor) -> Arr {
        if t.re.iter().any(|v| *v != 0.0) {
            // All elements, also when they are equal: they are looked up one by one.
            self.whole(i, n, &t.re)
        } else {
            Arr { name: "0.0".into(), n: 1 }
        }
    }
    /// A parameter that keeps its number of elements.
    pub fn whole(&mut self, i: usize, n: &str, v: &[f64]) -> Arr {
        if v.len() > 1 && v.iter().all(|x| x.to_bits() == v[0].to_bits()) { self.typed(i, n, &v[..1], Class::Double) } else { self.par(i, n, v) }
    }
    /// A list that C code walks through by position.
    pub fn list(&mut self, i: usize, n: &str, v: &[f64]) -> String {
        // `typed` folds equal numbers, which must not happen here.
        let a = self.array(i, n, v);
        if a.n == 1 { format!("&{}", a.name) } else { a.name }
    }
    pub fn node(&mut self, i: usize) -> R<Code> {
        let s = self.s;
        let nd = &s.nodes[i];
        let n = self.len(i);
        let t = self.t();
        let mut c = Code::default();
        if n > 1 << 20 {
            return self.fail(i, "the signal is too large for code generation.");
        }
        match &nd.op {
            Op::Constant(v, ty) => {
                // Those in a disabled subsystem show their value only once it has run.
                if self.at[i].starts_with(&format!("{}_B.", self.m)) {
                    let at = self.at[i].clone();
                    for l in leaves(ty) {
                        let p = self.typed(i, &format!("Value{}", l.path.replace('.', "_")), &v[l.off..l.off + l.n], l.class);
                        c.major += &looped(l.n, "i", &format!("{} = {};\n", Arr { name: format!("{at}{}", l.path), n: l.n }.at("i"), p.at("i")));
                    }
                }
            }
            Op::External { .. } | Op::Slice(_) | Op::Sink | Op::Store(..) | Op::Count => {}
            Op::Wire => {
                if self.at[i] != self.at[nd.ins[0]] {
                    c.major = self.pass(i, 0)?;
                }
            }
            Op::Out { .. } => c.major = self.pass(i, 0)?,
            Op::Step { time, before, after } => {
                let (a, b, d) = (self.par(i, "Time", time), self.par(i, "Before", before), self.par(i, "After", after));
                c.major = self.each(i, |_, k| format!("{t} >= {} ? {} : {}", a.at(k), d.at(k), b.at(k)));
            }
            Op::Ramp { slope, start, y0 } => {
                let (a, b, d) = (self.par(i, "slope", slope), self.par(i, "start", start), self.par(i, "InitialOutput", y0));
                c.major = self.each(i, |_, k| format!("{} + {} * fmax({t} - {}, 0.0)", d.at(k), a.at(k), b.at(k)));
            }
            Op::Sine { amp, bias, freq, phase } => {
                let (a, b, w, p) = (self.par(i, "Amplitude", amp), self.par(i, "Bias", bias), self.par(i, "Frequency", freq), self.par(i, "Phase", phase));
                c.major = self.each(i, |_, k| format!("{} * sin({} * {t} + {}) + {}", a.at(k), w.at(k), p.at(k), b.at(k)));
            }
            Op::Pulse { amp, period, width, delay } => {
                let (a, p, w, d) = (self.par(i, "Amplitude", amp), self.par(i, "Period", &[*period]).name, self.par(i, "Width", &[*width]).name, self.par(i, "PhaseDelay", &[*delay]).name);
                let e = self.each(i, |_, k| format!("on ? {} : 0.0", a.at(k)));
                c.major = format!("{{\nconst real_T p = {t} - {d};\nconst real_T q = p - floor(p / {p} + 1e-9) * {p};\nconst boolean_T on = p >= -1e-9 * {p} && q < {w} - 1e-9 * {p};\n{e}}}\n");
            }
            Op::Square { amp, freq } => {
                let (a, f) = (self.par(i, "Amplitude", &[*amp]).name, self.par(i, "Frequency", &[*freq]).name);
                self.helper("rt_floormod");
                let e = self.put(i, "0", &format!("rt_floormod({t} * {f} + 1e-9, 1.0) < 0.5 ? {a} : -{a}"));
                c.major = e;
            }
            Op::Sawtooth { amp, freq } => {
                let (a, f, l) = (self.par(i, "Amplitude", &[*amp]).name, self.par(i, "Frequency", &[*freq]).name, self.last(i));
                let code = |g: &mut Self, at: &str| g.put(i, "0", &format!("{a} * (2.0 * ({t} * {f} - floor({at} * {f} + 1e-9)) - 1.0)"));
                c.major = code(self, &t);
                c.minor = Some(code(self, &l));
            }
            Op::Repeat { t: ts, y } => {
                let (x, y, l) = (self.list(i, "Times", ts), self.list(i, "Values", y), self.last(i));
                self.helper("rt_lookup");
                self.helper("rt_clamp");
                let (n, end) = (ts.len(), num(ts[ts.len() - 1]));
                let code = |g: &mut Self, at: &str| g.put(i, "0", &format!("rt_lookup({x}, {y}, {n}, rt_clamp(fmax({t} - floor({at} / {end} + 1e-9) * {end}, 0.0), 0.0, {end}))"));
                c.major = code(self, &t);
                c.minor = Some(code(self, &l));
            }
            Op::Chirp { f1, t: tt, f2 } => {
                let (a, d, b) = (self.par(i, "f1", &[*f1]).name, self.par(i, "T", &[*tt]).name, self.par(i, "f2", &[*f2]).name);
                c.major = self.put(i, "0", &format!("sin(6.283185307179586 * ({a} * {t} + ({b} - {a}) / (2.0 * {d}) * {t} * {t}))"));
            }
            Op::Clock => c.major = self.put(i, "0", &t),
            Op::Random { a, b, normal, .. } => {
                let (a, b) = if *normal { (self.par(i, "Mean", a), self.par(i, "Deviation", b)) } else { (self.par(i, "Minimum", a), self.par(i, "Maximum", b)) };
                let seeds = nd.d.clone();
                let p = self.array(i, "Seed", &seeds);
                let d = self.mem(i, "seed", n, "real_T");
                c.reset = String::new();
                c.major = self.random(i, &a, &b, *normal, &d);
                let f = if *normal { "rt_normal" } else { "rt_random" };
                self.helper(f);
                c.update = looped(n, "i", &format!("(void){f}(&{});\n", d.at("i")));
                // Seeds are set once: a reset subsystem goes on with its numbers.
                self.start.push(looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i"))));
            }
            Op::Table { t: ts, y, width, after } => {
                let (x, y) = (self.list(i, "Times", ts), self.list(i, "Values", y));
                self.helper("rt_signal");
                c.major = self.each(i, |_, k| format!("rt_signal({x}, {y}, {}, {width}, {k}, {after}, {t})", ts.len()));
            }
            Op::Integrator { x0, reset, ic, lim, .. } => {
                let (x, dx) = (self.states(i), self.slopes(i));
                let p = self.par(i, "InitialCondition", x0);
                c.reset = looped(n, "i", &format!("{} = {};\n", x.at("i"), p.at("i")));
                let first = if *ic { self.u(i, 1 + reset.is_some() as usize, "i") } else { p.at("i") };
                let set = looped(n, "i", &format!("{} = {first};\n", x.at("i")));
                if let Some(e) = reset {
                    let d = self.mem(i, "trigger", 1, "real_T").name;
                    let u = self.u(i, 1, "0");
                    let l = self.last(i);
                    let h = self.edge(*e, &d, &u);
                    c.major += &format!("if ({}{h}) {{\n{set}}}\n", if *e == Edge::Level { String::new() } else { format!("isfinite({l}) && ") });
                    c.update = format!("{d} = {u};\n");
                    c.free = true;
                }
                if *ic {
                    let l = self.last(i);
                    c.major += &format!("if (!isfinite({l})) {{\n{set}}}\n");
                }
                let u = self.u(i, 0, "i");
                let mut slope = u.clone();
                let mut minor = String::new();
                if let Some((lo, hi)) = lim {
                    let (lo, hi) = (self.par(i, "LowerLimit", lo).at("i"), self.par(i, "UpperLimit", hi).at("i"));
                    c.major += &looped(n, "i", &format!("{0} = {1};\n", x.at("i"), limited(&x.at("i"), &lo, &hi)));
                    minor = self.each(i, |_, _| limited(&x.at("i"), &lo, &hi));
                    slope = format!("({0} >= {hi} && {u} > 0.0) || ({0} <= {lo} && {u} < 0.0) ? 0.0 : {u}", x.at("i"));
                }
                let show = self.each(i, |_, _| x.at("i"));
                c.major += &show;
                c.minor = Some(if minor.is_empty() { show } else { minor });
                c.deriv = looped(n, "i", &format!("{} = {slope};\n", dx.at("i")));
                if *reset == Some(Edge::Level) {
                    c.deriv = format!("if ({} == 0.0) {{\n{}}}\n", self.u(i, 1, "0"), c.deriv);
                }
            }
            Op::StatePort(k) => {
                let x = self.states(*k);
                c.major = self.each(i, |_, k| x.at(k));
            }
            Op::Derivative => {
                let l = self.last(i);
                let w = self.un(i, 0);
                let d = self.mem(i, "before", w, "real_T");
                let e = self.each(i, |g, k| format!("({} - {}) / ({t} - {l})", g.u(i, 0, k), d.at(k)));
                let zero = self.each(i, |_, _| "0.0".into());
                c.major = format!("if (!isfinite({l})) {{\n{zero}}} else if ({t} > {l}) {{\n{e}}}\n");
                c.update = looped(w, "i", &format!("{} = {};\n", d.at("i"), self.u(i, 0, "i")));
                c.free = true;
            }
            Op::Linear(l) | Op::DiscreteLinear(l) => {
                let cont = matches!(nd.op, Op::Linear(_));
                let nx = l.a.rows();
                let x = if nx == 0 { Arr { name: String::new(), n: 0 } } else if cont { self.states(i) } else { self.mem(i, "state", nx, "real_T") };
                let (ma, mb, mc, md) = (self.matrix(i, "A", &l.a), self.matrix(i, "B", &l.b), self.matrix(i, "C", &l.c), self.matrix(i, "D", &l.d));
                let xs: Vec<String> = (0..nx).map(|k| x.at(&k.to_string())).collect();
                let us: Vec<String> = (0..self.un(i, 0)).map(|k| self.u(i, 0, &k.to_string())).collect();
                let at = self.at[i].clone();
                let o = Arr { name: at, n };
                c.major = self.affine(i, &[(&l.c, mc, xs.clone()), (&l.d, md, us.clone())], n, |k| o.at(k));
                if nx > 0 {
                    let p = self.par(i, "InitialCondition", &l.x0);
                    c.reset = looped(nx, "i", &format!("{} = {};\n", x.at("i"), p.at("i")));
                    let parts = [(&l.a, ma, xs), (&l.b, mb, us)];
                    if cont {
                        let dx = self.slopes(i);
                        c.deriv = self.affine(i, &parts, nx, |k| dx.at(k));
                    } else if nx == 1 {
                        c.update = self.affine(i, &parts, nx, |k| x.at(k));
                    } else {
                        let f = self.affine(i, &parts, nx, |k| format!("next[{k}]"));
                        c.update = format!("{{\nreal_T next[{nx}];\n{f}memcpy({}, next, sizeof(next));\n}}\n", x.name);
                    }
                }
            }
            Op::Transport { delay, .. } if *delay == 0.0 => c.major = self.pass(i, 0)?,
            Op::Transport { delay, y0 } => {
                if nd.unit.is_some() {
                    return self.fail(i, "code for a transport delay inside an iterated or called subsystem is not supported.");
                }
                let y0 = self.par(i, "InitialOutput", &[*y0]).name;
                let d = self.par(i, "DelayTime", &[*delay]).name;
                let r = self.ring(i, "", *delay)?;
                c.major = self.put(i, "0", &format!("rt_delayed({}, {t} - {d}, {y0})", r.0));
                c.update = format!("rt_push({}, {t}, {});\n", r.1, self.u(i, 0, "0"));
                c.free = true;
            }
            Op::Delay { n: 0, .. } | Op::Hold => c.major = self.pass(i, 0)?,
            Op::Delay { n: 1, .. } | Op::Memory { .. } => {
                let first: Vec<f64> = self.begin(i);
                let (at, reset) = self.kept(i, "state", &s.ty[i], &first);
                c.reset = reset;
                let k = nd.ins[0];
                c.major = self.copy(&self.at[i].clone(), &s.ty[i], &at, &s.ty[i], None).unwrap();
                c.update = match self.copy(&at, &s.ty[i], &self.at[k].clone(), &s.ty[k], nd.fit.as_ref()) {
                    Some(c) => c,
                    None => return self.fail(i, "the state and the input are buses with different elements."),
                };
                c.free = matches!(nd.op, Op::Memory { .. });
            }
            Op::Delay { n: d, .. } => {
                if s.ty[i].bus.is_some() {
                    return self.fail(i, "code for a bus delayed by several samples is not supported. Delay its elements one by one.");
                }
                let first = self.begin(i);
                let class = s.ty[i].class;
                let q = self.mem(i, "state", d * n, super::runtime::ctype(class));
                let at = self.mem(i, "oldest", 1, "int_T").name;
                let p = self.par(i, "InitialCondition", &first);
                let e = self.convert(class, nd.fit.as_ref(), &p.at("i"));
                c.reset = looped(d * n, "i", &format!("{} = {e};\n", q.at("i"))) + &format!("{at} = 0;\n");
                let place = if n == 1 { at.clone() } else { format!("{at} * {n} + i") };
                let b = self.set(i, "i", &q.at(&place));
                c.major = looped(n, "i", &b);
                let v = self.convert(class, nd.fit.as_ref(), &self.u(i, 0, "i"));
                let v = if self.uty(i, 0).class == class { self.raw(nd.ins[0], "i") } else { v };
                c.update = looped(n, "i", &format!("{} = {v};\n", q.at(&place))) + &format!("{at} = ({at} + 1) % {d};\n");
            }
            Op::Accumulate { k: g, method, x0, lim } => {
                let g = self.par(i, "gainval", &[*g]).name;
                let d = self.mem(i, "state", n, "real_T");
                let p = self.par(i, "InitialCondition", x0);
                c.reset = looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i")));
                let ts = self.step(i);
                let u = self.u(i, 0, "i");
                let add = match method {
                    1 => format!(" + {g} * {ts} * {u}"),
                    2 => format!(" + {g} * {ts} * {u} / 2.0"),
                    _ => String::new(),
                };
                let lim = lim.as_ref().map(|(lo, hi)| (self.par(i, "LowerLimit", lo), self.par(i, "UpperLimit", hi)));
                let bound = |v: String| lim.as_ref().map_or(v.clone(), |(lo, hi)| limited(&v, &lo.at("i"), &hi.at("i")));
                c.major = self.each(i, |_, _| bound(format!("{}{add}", d.at("i"))));
                let y = self.read(i, "i");
                let new = match method {
                    0 => format!("{} + {g} * {ts} * {u}", d.at("i")),
                    1 => y,
                    2 => format!("{y} + {g} * {ts} * {u} / 2.0"),
                    _ => format!("{} + {g} * {u}", d.at("i")),
                };
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), bound(new)));
            }
            Op::Sum(v) if v.len() == 1 => {
                let w = self.un(i, 0);
                let sign = if v[0] == '-' { "-" } else { "" };
                let u = self.u(i, 0, "i");
                c.major = if w == 1 { self.put(i, "0", &format!("{sign}{u}")) } else { format!("{{\nreal_T sum = 0.0;\n{}{}}}\n", looped(w, "i", &format!("sum += {u};\n")), self.put(i, "0", &format!("{sign}sum"))) };
            }
            Op::Sum(v) => c.major = self.each(i, |g, k| v.iter().enumerate().map(|(j, s)| match (j, *s == '-') {
                (0, false) => g.u(i, j, k),
                (0, true) => format!("-{}", g.u(i, j, k)),
                (_, m) => format!(" {} {}", if m { "-" } else { "+" }, g.u(i, j, k)),
            }).collect()),
            Op::Gain(k, true) if !k.is_scalar() => {
                let p = self.matrix(i, "Gain", k);
                let us: Vec<String> = (0..k.cols()).map(|c| self.u(i, 0, &c.to_string())).collect();
                if k.re.len() > 36 {
                    let l = self.list(i, "Matrix", &k.re);
                    let e = self.put(i, "i", "sum");
                    c.major = format!("for (int_T i = 0; i < {n}; i++) {{\nreal_T sum = 0.0;\nfor (int_T j = 0; j < {}; j++) {{\nsum += ({l})[i + j * {}] * {};\n}}\n{e}}}\n", k.cols(), k.rows(), self.u(i, 0, "j"));
                } else if s.ty[i].class == Class::Double {
                    let o = Arr { name: self.at[i].clone(), n };
                    c.major = self.affine(i, &[(k, p, us)], n, |k| o.at(k));
                } else {
                    let f = self.affine(i, &[(k, p, us)], n, |k| format!("y[{k}]"));
                    c.major = format!("{{\nreal_T y[{n}];\n{f}{}}}\n", self.each(i, |_, k| format!("y[{k}]")));
                }
            }
            Op::Gain(k, _) => {
                let p = self.par(i, "Gain", &k.re);
                c.major = self.each(i, |g, k| format!("{} * {}", p.at(k), g.u(i, 0, k)));
            }
            Op::Product(v) if v.len() == 1 && v[0] == '*' => {
                let w = self.un(i, 0);
                c.major = format!("{{\nreal_T product = 1.0;\n{}{}}}\n", looped(w, "i", &format!("product *= {};\n", self.u(i, 0, "i"))), self.put(i, "0", "product"));
            }
            Op::Product(v) => c.major = self.each(i, |g, k| v.iter().enumerate().map(|(j, s)| match (j, *s == '/') {
                (0, false) => g.u(i, j, k),
                (0, true) => format!("1.0 / {}", g.u(i, j, k)),
                (_, d) => format!(" {} {}", if d { "/" } else { "*" }, g.u(i, j, k)),
            }).collect()),
            Op::Map(_) | Op::Jump(_) => {
                let (kind, o) = (self.kind(i), self.setting(i, "Operator"));
                if kind == "Signum" {
                    self.helper("rt_sign");
                    c.major = self.each(i, |g, k| format!("rt_sign({})", g.u(i, 0, k)));
                } else if let Some(_) = map1(&kind, &o, "u") {
                    c.major = self.each(i, |g, k| map1(&kind, &o, &g.u(i, 0, k)).unwrap());
                } else {
                    return self.fail(i, &format!("code for the function '{o}' is not supported."));
                }
            }
            Op::Map2(_) => {
                let o = self.setting(i, "Operator");
                if o == "mod" {
                    self.helper("rt_floormod");
                }
                c.major = self.each(i, |g, k| {
                    let (a, b) = (g.u(i, 0, k), g.u(i, 1, k));
                    match o.as_str() {
                        "rem" => format!("{b} == 0.0 ? (real_T)NAN : fmod({a}, {b})"),
                        "mod" => format!("rt_floormod({a}, {b})"),
                        f => format!("{f}({a}, {b})"),
                    }
                });
            }
            Op::Bias(b) => {
                let p = self.par(i, "Bias", b);
                c.major = self.each(i, |g, k| format!("{} + {}", g.u(i, 0, k), p.at(k)));
            }
            Op::MinMax(max) => {
                let f = if *max { "fmax" } else { "fmin" };
                if nd.ins.len() == 1 {
                    let w = self.un(i, 0);
                    let e = self.put(i, "0", "best");
                    c.major = format!("{{\nreal_T best = {};\n{}{e}}}\n", self.u(i, 0, "0"), if w > 1 { format!("for (int_T i = 1; i < {w}; i++) {{\nbest = {f}(best, {});\n}}\n", self.u(i, 0, "i")) } else { String::new() });
                } else {
                    c.major = self.each(i, |g, k| (1..nd.ins.len()).fold(g.u(i, 0, k), |a, j| format!("{f}({a}, {})", g.u(i, j, k))));
                }
            }
            Op::Dot => {
                let w = self.un(i, 0).max(self.un(i, 1));
                c.major = format!("{{\nreal_T sum = 0.0;\n{}{}}}\n", looped(w, "i", &format!("sum += {} * {};\n", self.u(i, 0, "i"), self.u(i, 1, "i"))), self.put(i, "0", "sum"));
            }
            Op::Compare(r, v) => {
                let p = v.as_ref().map(|v| self.par(i, "const", v));
                let e = format!("{} {} {}", self.u(i, 0, "i"), relation(*r), p.map_or_else(|| self.u(i, 1, "i"), |p| p.at("i")));
                c.major = self.truth(i, &e);
            }
            Op::Logic(f) => {
                let list: Vec<String> = if nd.ins.len() == 1 && f != "NOT" {
                    let w = self.un(i, 0);
                    if w > 1 { (0..w).map(|k| self.raw(nd.ins[0], &k.to_string())).collect() } else { vec![self.raw(nd.ins[0], "i")] }
                } else {
                    nd.ins.iter().map(|k| self.raw(*k, "i")).collect()
                };
                let on: Vec<String> = list.iter().map(|v| format!("({v} != 0)")).collect();
                let e = match f.as_str() {
                    "OR" => on.join(" || "),
                    "NAND" => format!("!({})", on.join(" && ")),
                    "NOR" => format!("!({})", on.join(" || ")),
                    "XOR" => on.join(" ^ "),
                    "NOT" => format!("{} == 0", list[0]),
                    _ => on.join(" && "),
                };
                c.major = self.truth(i, &e);
            }
            Op::Saturate(lo, hi) => {
                let (lo, hi) = (self.par(i, "LowerLimit", lo), self.par(i, "UpperLimit", hi));
                c.major = self.each(i, |g, k| limited(&g.u(i, 0, k), &lo.at(k), &hi.at(k)));
            }
            Op::DeadZone(lo, hi) => {
                let (lo, hi) = (self.par(i, "LowerValue", lo), self.par(i, "UpperValue", hi));
                c.major = self.each(i, |g, k| {
                    let (u, lo, hi) = (g.u(i, 0, k), lo.at(k), hi.at(k));
                    format!("{u} > {hi} ? {u} - {hi} : {u} < {lo} ? {u} - {lo} : 0.0")
                });
            }
            Op::Relay { on, off, yon, yoff } => {
                let (on, off, yon, yoff) = (self.par(i, "OnSwitchValue", on), self.par(i, "OffSwitchValue", off), self.par(i, "OnOutputValue", yon), self.par(i, "OffOutputValue", yoff));
                let d = self.mem(i, "on", n, "boolean_T");
                let test = |g: &Self, k: &str| format!("{0} >= {1} || ({2} && {0} > {3})", g.u(i, 0, k), on.at(k), d.at(k), off.at(k));
                c.major = self.each(i, |g, k| format!("{} ? {} : {}", test(g, k), yon.at(k), yoff.at(k)));
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), test(self, "i")));
                c.free = true;
            }
            Op::Quantizer(q) => {
                let q = self.par(i, "QuantizationInterval", q);
                c.major = self.each(i, |g, k| format!("{0} * round({1} / {0})", q.at(k), g.u(i, 0, k)));
            }
            Op::RateLimit { up, down } => {
                let (up, down, l) = (self.par(i, "RisingSlewLimit", &[*up]).name, self.par(i, "FallingSlewLimit", &[*down]).name, self.last(i));
                let d = self.mem(i, "before", n, "real_T");
                c.major = self.each(i, |g, k| {
                    let (u, d) = (g.u(i, 0, k), d.at(k));
                    format!("!isfinite({l}) ? {u} : {d} + {}", limited(&format!("{u} - {d}"), &format!("{down} * ({t} - {l})"), &format!("{up} * ({t} - {l})")))
                });
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), self.read(i, "i")));
                c.free = true;
            }
            Op::Backlash { width, .. } => {
                let w = self.par(i, "BacklashWidth", &[*width]).name;
                let first = self.begin(i);
                let p = self.par(i, "InitialOutput", &first);
                let d = self.mem(i, "before", n, "real_T");
                self.start.push(looped(n, "i", &format!("{} = {};\n", d.at("i"), p.at("i"))));
                c.major = self.each(i, |g, k| format!("fmin(fmax({0}, {1} - {w} / 2.0), {1} + {w} / 2.0)", d.at(k), g.u(i, 0, k)));
                c.update = looped(n, "i", &format!("{} = {};\n", d.at("i"), self.read(i, "i")));
                c.free = true;
            }
            Op::Coulomb { offset, gain } => {
                let (b, a) = (self.par(i, "offset", offset), self.par(i, "gain", gain));
                c.major = self.each(i, |g, k| {
                    let u = g.u(i, 0, k);
                    format!("{u} == 0.0 ? 0.0 : copysign(1.0, {u}) * ({} * fabs({u}) + {})", a.at(k), b.at(k))
                });
            }
            Op::Lookup { x, y, clip } => {
                let (px, py) = (self.list(i, "Breakpoints", x), self.list(i, "Table", y));
                self.helper("rt_lookup");
                if *clip {
                    self.helper("rt_clamp");
                }
                let (lo, hi) = (num(x[0]), num(x[x.len() - 1]));
                c.major = self.each(i, |g, k| {
                    let u = g.u(i, 0, k);
                    format!("rt_lookup({px}, {py}, {}, {})", x.len(), if *clip { format!("rt_clamp({u}, {lo}, {hi})") } else { u })
                });
            }
            Op::Mux => c.major = self.stack(i),
            Op::Switch { criterion, threshold } => {
                let q = nd.ins[1];
                let w = self.len(q);
                let p = if *criterion == 2 { Arr { name: "0.0".into(), n: 1 } } else { self.par(i, "Threshold", threshold) };
                let op = ["> =", ">", "!="][*criterion as usize].replace("> =", ">=");
                let class = s.ty[q].class;
                let choose = |g: &mut Self, c: &dyn Fn(&str) -> String| -> R<String> {
                    if w == 1 && p.n == 1 {
                        return Ok(format!("if ({} {op} {}) {{\n{}}} else {{\n{}}}\n", c("0"), p.name, g.pass(i, 0)?, g.pass(i, 2)?));
                    }
                    if g.s.ty[i].bus.is_some() {
                        return g.fail(i, "code for a switch that chooses bus elements one by one is not supported.");
                    }
                    Ok(g.each(i, |g, k| format!("{} {op} {} ? {} : {}", c(k), p.at(k), g.u(i, 0, k), g.u(i, 2, k))))
                };
                let now = self.at[q].clone();
                c.major = choose(self, &|k| self_read(&now, w, k, class))?;
                if s.nx > 0 && !nd.held && self.moves(q) {
                    // Between major steps the choice stays as it was.
                    let d = self.mem(i, "control", w, "real_T");
                    c.minor = Some(choose(self, &|k| d.at(k))?);
                    c.update = looped(w, "i", &format!("{} = {};\n", d.at("i"), self.read(q, "i")));
                    c.free = true;
                }
            }
            Op::Gate { enable, trigger, call, action, fresh, reset } => {
                let (run, new) = (self.runs(i), self.anew(i));
                self.dw.push(format!("int_T {}_run; /* how often it runs in this step */", self.name[i]));
                self.dw.push(format!("boolean_T {}_new; /* its states start anew */", self.name[i]));
                let mut k = 0;
                let mut next = || {
                    k += 1;
                    k - 1
                };
                let mut open = vec![];
                if *enable {
                    let j = next();
                    let on: Vec<String> = (0..self.un(i, j)).map(|q| format!("{} > 0.0", self.u(i, j, &q.to_string()))).collect();
                    open.push(if on.len() == 1 { on[0].clone() } else { format!("({})", on.join(" || ")) });
                }
                let mut count = String::from("1");
                let mut all = open.clone();
                let begun = if trigger.is_some_and(|_| !*call) || reset.is_some_and(|e| e != Edge::Level) || *fresh {
                    let b = self.mem(i, "begun", 1, "boolean_T").name;
                    c.update += &format!("{b} = 1;\n");
                    b
                } else {
                    String::new()
                };
                if *call {
                    let u = self.u(i, next(), "0");
                    count = format!("(int_T)floor(fmax({u}, 0.0))");
                } else if let Some(e) = trigger {
                    let u = self.u(i, next(), "0");
                    let d = self.mem(i, "trigger", 1, "real_T").name;
                    let h = self.edge(*e, &d, &u);
                    all.push(format!("{begun} && {h}"));
                    c.update += &format!("{d} = {u};\n");
                }
                if *action {
                    let u = self.u(i, next(), "0");
                    all.push(format!("{u} > 0.0"));
                    open.push(format!("{u} > 0.0"));
                }
                c.major = format!("{run} = {};\n", if all.is_empty() { count } else { format!("{} ? {count} : 0", all.join(" && ")) });
                let mut anew = vec![];
                if let Some(e) = reset {
                    let u = self.u(i, next(), "0");
                    let d = self.mem(i, "reset", 1, "real_T").name;
                    let h = self.edge(*e, &d, &u);
                    anew.push(if *e == Edge::Level { format!("({h})") } else { format!("({begun} && {h})") });
                    c.update += &format!("{d} = {u};\n");
                }
                if *fresh {
                    let d = self.mem(i, "open", 1, "boolean_T").name;
                    anew.push(format!("({begun} && !{d})"));
                    c.update += &format!("{d} = {};\n", if open.is_empty() { "1".to_string() } else { open.join(" && ") });
                }
                if let Some(g) = nd.gate {
                    anew.push(self.anew(g));
                }
                c.major += &format!("{new} = {};\n", if anew.is_empty() { "0".to_string() } else { format!("{run} > 0 && ({})", anew.join(" || ")) });
                c.free = true;
            }
            Op::Merge { gates, .. } => {
                let d = self.mem(i, "source", 1, "int_T").name;
                let mut o = String::new();
                for (k, g) in gates.iter().enumerate().rev() {
                    let p = self.pass(i, k)?;
                    let b = format!("{{\n{p}{d} = {};\n}}", k + 1);
                    o += &if o.is_empty() { String::new() } else { " else ".to_string() };
                    match g {
                        Some(g) => o += &format!("if ({} > 0) {b}", self.runs(*g)),
                        None => {
                            o += &b;
                            break;
                        }
                    }
                }
                c.major = o + "\n";
                let mut m = format!("switch ({d}) {{\n");
                for k in 0..gates.len() {
                    m += &format!("case {}:\n{}break;\n", k + 1, self.pass(i, k)?);
                }
                c.minor = Some(m + "default:\nbreak;\n}\n");
            }
            Op::Write(k) => {
                let (to, from) = (self.at[*k].clone(), nd.ins[0]);
                c.major = match self.copy(&to, &s.ty[*k], &self.at[from].clone(), &s.ty[from], s.nodes[*k].fit.as_ref()) {
                    Some(c) => c,
                    None => return self.fail(i, &format!("the data store has {} elements, but the signal has width {}.", self.len(*k), self.len(from))),
                };
            }
            Op::Constraint(_) => return self.fail(i, "code cannot be generated for an algebraic constraint."),
            Op::Kernel(k) => return self.kernel(i, &**k),
        }
        Ok(c)
    }
    fn random(&mut self, i: usize, a: &Arr, b: &Arr, normal: bool, d: &Arr) -> String {
        // Drawn from a copy of the seed; the update moves the seed itself on.
        let e = if normal { format!("{} + {} * rt_normal(&seed)", a.at("i"), b.at("i")) } else { format!("{0} + ({1} - {0}) * rt_random(&seed)", a.at("i"), b.at("i")) };
        let p = self.put(i, "i", &e);
        let n = self.len(i);
        if n == 1 { format!("{{\nreal_T seed = {};\n{p}}}\n", d.at("i")) } else { looped(n, "i", &format!("real_T seed = {};\n{p}", d.at("i"))) }
    }
    /// A condition as the output.
    pub fn truth(&mut self, i: usize, e: &str) -> String {
        let n = self.len(i);
        let b = if self.s.ty[i].class == Class::Logical { self.set(i, "i", e) } else { self.put(i, "i", &format!("(real_T)({e})")) };
        looped(n, "i", &b)
    }
    /// All inputs one after the other.
    pub fn stack(&mut self, i: usize) -> String {
        let mut o = String::new();
        let mut at = 0;
        for j in 0..self.s.nodes[i].ins.len() {
            let w = self.un(i, j);
            let k = if w == 1 { at.to_string() } else if at == 0 { "i".into() } else { format!("{at} + i") };
            let e = if self.uty(i, j).class == self.s.ty[i].class { self.raw(self.s.nodes[i].ins[j], "i") } else {
                let u = self.u(i, j, "i");
                self.convert(self.s.ty[i].class, self.s.nodes[i].fit.as_ref(), &u)
            };
            let b = self.set(i, &k, &e);
            o += &looped(w, "i", &b);
            at += w;
        }
        o
    }
    /// Initial values as the engine sets them.
    fn begin(&self, i: usize) -> Vec<f64> {
        let d = &self.s.nodes[i].d;
        if d.iter().all(|v| v.to_bits() == d[0].to_bits()) { vec![d[0]] } else { d.clone() }
    }
    /// Whether a signal changes between major steps.
    fn moves(&self, i: usize) -> bool {
        !self.s.nodes[i].held
    }
    /// Memory for the past of a signal: arguments for reading and for writing it.
    pub fn ring(&mut self, i: usize, n: &str, delay: f64) -> R<(String, String)> {
        let size = (delay / self.h).ceil() + 4.0;
        if !(size < 1e7) {
            return self.fail(i, "the delay is too long for the fixed step.");
        }
        let size = size as usize;
        self.helper("rt_push");
        self.helper("rt_delayed");
        let (t, u) = (self.mem(i, &format!("times{n}"), size, "real_T").name, self.mem(i, &format!("values{n}"), size, "real_T").name);
        let (f, c) = (self.mem(i, &format!("first{n}"), 1, "int_T").name, self.mem(i, &format!("count{n}"), 1, "int_T").name);
        Ok((format!("{t}, {u}, {size}, {f}, {c}"), format!("{t}, {u}, {size}, &{f}, &{c}")))
    }
}
fn self_read(at: &str, w: usize, k: &str, class: Class) -> String {
    let r = if w == 1 { at.to_string() } else { format!("{at}[{k}]") };
    if class == Class::Double { r } else { format!("(real_T){r}") }
}
