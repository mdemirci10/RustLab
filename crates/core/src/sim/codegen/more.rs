//! C code of add-on blocks: signal processing, communications and flip-flops.
//! What is written here must follow `addon`.
use super::program::*;
use crate::value::*;

impl Gen<'_> {
    /// Code of an add-on block; none if it is not covered.
    pub fn more(&mut self, i: usize, kind: &str) -> R<Option<Code>> {
        let n = self.len(i);
        let running = self.s.nodes[i].src.as_ref().is_some_and(|s| s.0.on("run"));
        let mut c = Code::default();
        match kind {
            "DFlipFlop" | "DLatch" | "SRFlipFlop" | "JKFlipFlop" => {
                let ic = self.args(i, |a| a.vec("ic"))?;
                let (q, not) = (self.part(i, 0), self.part(i, 1));
                let p = self.par(i, "ic", &ic);
                let d = self.mem(i, "state", q.n, "boolean_T");
                c.reset = looped(q.n, "i", &format!("{} = {} != 0.0;\n", d.at("i"), p.at("i")));
                let on = |g: &Self, j: usize, k: &str| format!("{} != 0", g.raw(g.s.nodes[i].ins[j], k));
                let old = d.at("i");
                let clock = if matches!(kind, "DFlipFlop" | "JKFlipFlop") {
                    let b = self.mem(i, "clock", 1, "real_T").name;
                    c.reset += &format!("{b} = (real_T)NAN;\n");
                    let u = self.u(i, 1, "0");
                    c.update = format!("{b} = {u};\n");
                    if kind == "DFlipFlop" { format!("{b} <= 0.0 && {u} > 0.0") } else { format!("{b} > 0.0 && {u} <= 0.0") }
                } else {
                    String::new()
                };
                let e = match kind {
                    "DFlipFlop" => format!("{} && ({clock} ? {} : {old})", on(self, 2, "0"), on(self, 0, "i")),
                    "DLatch" => format!("{} ? {} : {old}", on(self, 1, "0"), on(self, 0, "i")),
                    "SRFlipFlop" => format!("!({}) && ({} || {old})", on(self, 1, "i"), on(self, 0, "i")),
                    _ => format!("{clock} ? ({old} ? !({}) : {}) : {old}", on(self, 2, "i"), on(self, 0, "i")),
                };
                c.major = looped(q.n, "i", &format!("{0} = {e};\n{1} = !{0};\n", q.at("i"), not.at("i")));
                c.update += &looped(q.n, "i", &format!("{old} = {};\n", q.at("i")));
                c.free = true;
            }
            "ZeroCrossing" => {
                let (m, x) = (self.mem(i, "count", n, "uint32_T"), self.mem(i, "before", n, "real_T"));
                c.reset = looped(n, "i", &format!("{} = 0;\n{} = 0.0;\n", m.at("i"), x.at("i")));
                c.major = self.each(i, |g, k| format!("(real_T){} + ({} * {} < 0.0)", m.at(k), x.at(k), g.u(i, 0, k)));
                let u = self.u(i, 0, "i");
                c.update = looped(n, "i", &format!("{} = {};\nif ({u} != 0.0) {{\n{} = {u};\n}}\n", m.at("i"), self.raw(i, "i"), x.at("i")));
            }
            "DiscreteImpulse" => {
                let at = self.args(i, |a| a.whole("delay", 0.0, 1e15))?;
                let p = self.par(i, "delay", &[at as f64]).name;
                let d = self.mem(i, "count", 1, "real_T").name;
                c.reset = format!("{d} = 0.0;\n");
                c.major = self.truth(i, &format!("{d} == {p}"));
                c.update = format!("{d} += 1.0;\n");
            }
            "BiquadFilter" => {
                let (s, g) = self.args(i, |a| Ok((a.tensor("SOSMatrix")?, a.vec("ScaleValues")?)))?;
                let m = s.rows();
                let co: Vec<f64> = (0..m).flat_map(|r| [0, 1, 2, 4, 5].map(|j| s.at(r, j) / s.at(r, 3))).collect();
                let gain: Vec<f64> = (0..=m).map(|k| if g.len() == 1 && k > 0 { 1.0 } else { g.get(k).copied().unwrap_or(1.0) }).collect();
                let (co, gain) = (self.array(i, "Coefficients", &co), self.array(i, "ScaleValues", &gain));
                let z = self.mem(i, "state", 2 * m * n, "real_T").name;
                c.reset = looped(2 * m * n, "i", &format!("{z}[i] = 0.0;\n"));
                // The same pass gives the output and, in the update, the new states.
                let pass = |g: &mut Self, keep: bool| {
                    let u = g.u(i, 0, "i");
                    let from = if n > 1 { format!("{z} + {} * i", 2 * m) } else { z.clone() };
                    let set = if keep { "z[2 * s] = c[1] * v - c[3] * y + z[2 * s + 1];\nz[2 * s + 1] = c[2] * v - c[4] * y;\n" } else { "" };
                    let end = if keep { String::new() } else { g.put(i, "i", &format!("v * {}", gain.at(&m.to_string()))) };
                    let b = format!("{}real_T *z = {from};\nreal_T v = {u};\nfor (int_T s = 0; s < {m}; s++) {{\nconst real_T *c = {} + 5 * s;\nreal_T y;\nv *= {};\ny = c[0] * v + z[2 * s];\n{set}v = y;\n}}\n{end}", if keep { "" } else { "const " }, co.name, gain.at("s"));
                    if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) }
                };
                c.major = pass(self, false);
                c.update = pass(self, true);
            }
            "Mean" | "Variance" | "StandardDeviation" | "RMS" | "Maximum" | "Minimum" if running => {
                let d = self.mem(i, "state", 5 * n, "real_T").name;
                c.reset = looped(5 * n, "i", &format!("{d}[i] = 0.0;\n"));
                let u = self.u(i, 0, "i");
                let from = if n > 1 { format!("{d} + 5 * i") } else { d.clone() };
                let far = if kind == "Maximum" { "fmax" } else { "fmin" };
                let next = format!("const real_T u = {u}, n = d[0] + 1.0, m = d[1] + (u - d[1]) / n;\n");
                let (var, rms, best) = ("d[2] + (u - d[1]) * (u - m)", "d[3] + u * u", format!("n == 1.0 ? u : {far}(d[4], u)"));
                let e = match kind {
                    "Mean" => "m".to_string(),
                    "Variance" => format!("n > 1.0 ? ({var}) / (n - 1.0) : 0.0"),
                    "StandardDeviation" => format!("n > 1.0 ? sqrt(({var}) / (n - 1.0)) : 0.0"),
                    "RMS" => format!("sqrt(({rms}) / n)"),
                    _ => best.clone(),
                };
                let y = self.put(i, "i", &e);
                let wrap = |b: String| if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
                c.major = wrap(format!("const real_T *d = {from};\n{}{y}", if matches!(kind, "Maximum" | "Minimum" | "RMS") { format!("const real_T u = {u}, n = d[0] + 1.0;\n") } else { next.clone() }));
                c.update = wrap(format!("real_T *d = {from};\n{next}d[2] = {var};\nd[3] = {rms};\nd[4] = {best};\nd[0] = n;\nd[1] = m;\n"));
            }
            "Mean" | "Variance" | "StandardDeviation" | "RMS" | "Maximum" | "Minimum" | "Median" => {
                let r = self.uty(i, 0).rows();
                let u = self.raw(self.s.nodes[i].ins[0], &if n > 1 { format!("{r} * i + k") } else { "k".into() });
                let e = self.stat(kind, "x", &r.to_string());
                let y = self.put(i, "i", "y");
                let b = format!("real_T x[{r}];\n{}{e}{y}", looped(r, "k", &format!("x[k] = {};\n", if r == 1 { self.u(i, 0, "i") } else { u })));
                c.major = if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
            }
            k if k.starts_with("Moving") || k == "MedianFilter" => {
                let w = self.args(i, |a| a.whole("WindowLength", 1.0, 1e5))?;
                let grow = matches!(kind, "MovingMaximum" | "MovingMinimum");
                let d = self.mem(i, "past", w * n, "real_T");
                let at = |j: &str| if w * n == 1 { d.name.clone() } else if n == 1 { format!("{}[{j}]", d.name) } else { format!("{}[{w} * i + {j}]", d.name) };
                c.reset = looped(w * n, "i", &format!("{} = {};\n", d.at("i"), if grow { "(real_T)NAN" } else { "0.0" }));
                let u = self.u(i, 0, "i");
                let y = self.put(i, "i", "y");
                let past = if w == 1 { String::new() } else if grow { format!("for (int_T k = 0; k < {}; k++) {{\nif (!isnan({1})) {{\nx[n] = {1};\nn++;\n}}\n}}\n", w - 1, at("k")) } else { format!("for (int_T k = 0; k < {}; k++) {{\nx[k + 1] = {};\n}}\n", w - 1, at("k")) };
                let e = self.stat(kind, "x", &if grow { "n".to_string() } else { w.to_string() });
                let b = format!("real_T x[{w}];\n{}x[0] = {u};\n{past}{e}{y}", if grow { "int_T n = 1;\n" } else { "" });
                c.major = if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
                let push = if w == 1 { String::new() } else { format!("for (int_T k = {}; k > 0; k--) {{\n{} = {};\n}}\n", w - 1, at("k"), at("k - 1")) };
                c.update = looped(n, "i", &format!("{push}{} = {u};\n", at("0")));
            }
            "BernoulliBinaryGenerator" | "RandomIntegerGenerator" => {
                let binary = kind.starts_with('B');
                let name = if binary { "P" } else { "M" };
                let (p, seed) = self.args(i, |a| Ok((a.vec(name)?, a.vec("seed")?)))?;
                let p = self.par(i, name, &p);
                let seed: Vec<f64> = (0..n).map(|k| if seed.len() == 1 { seed[0] + k as f64 } else { seed[k.min(seed.len() - 1)] }).collect();
                let s = self.par(i, "seed", &seed);
                let d = self.mem(i, "seed", n, "real_T");
                c.reset = looped(n, "i", &format!("{} = {};\n", d.at("i"), s.at("i")));
                let y = self.put(i, "i", &if binary { format!("rt_random(&seed) >= {} ? 1.0 : 0.0", p.at("i")) } else { format!("floor(rt_random(&seed) * {})", p.at("i")) });
                let b = format!("real_T seed = {};\n{y}", d.at("i"));
                c.major = if n == 1 { format!("{{\n{b}}}\n") } else { looped(n, "i", &b) };
                c.update = looped(n, "i", &format!("(void)rt_random(&{});\n", d.at("i")));
            }
            // They only show signals.
            "SpectrumAnalyzer" | "ArrayPlot" => {}
            _ => return self.rates(i, kind),
        }
        Ok(Some(c))
    }
    /// Statements that compute the number `y` from `n` numbers in `x`.
    fn stat(&mut self, kind: &str, x: &str, n: &str) -> String {
        let how = kind.trim_start_matches("Moving").trim_end_matches("Filter");
        let all = |b: &str| format!("for (int_T k = 0; k < {n}; k++) {{\n{b}}}\n");
        let mean = format!("{}m /= {n}.0;\n", all(&format!("m += {x}[k];\n")));
        match how {
            "Average" | "Mean" => format!("real_T y = 0.0;\n{}y /= {n}.0;\n", all(&format!("y += {x}[k];\n"))),
            "Variance" | "StandardDeviation" if n == "1" => format!("const real_T y = 0.0 * {x}[0];\n"),
            "Variance" | "StandardDeviation" => {
                let v = format!("y / ({n}.0 - 1.0)");
                format!("real_T m = 0.0, y = 0.0;\n{mean}{}y = {};\n", all(&format!("y += ({x}[k] - m) * ({x}[k] - m);\n")), if how == "Variance" { v } else { format!("sqrt({v})") })
            }
            "RMS" => format!("real_T y = 0.0;\n{}y = sqrt(y / {n}.0);\n", all(&format!("y += {x}[k] * {x}[k];\n"))),
            "Maximum" => format!("real_T y = -(real_T)INFINITY;\n{}", all(&format!("y = fmax(y, {x}[k]);\n"))),
            "Minimum" => format!("real_T y = (real_T)INFINITY;\n{}", all(&format!("y = fmin(y, {x}[k]);\n"))),
            _ => {
                let k: usize = n.parse().unwrap_or(1);
                let y = if k % 2 == 1 { format!("{x}[{}]", k / 2) } else { format!("({x}[{}] + {x}[{}]) / 2.0", k / 2 - 1, k / 2) };
                format!("real_T y, at[{n}];\nrt_sort({x}, at, {n}, 0);\ny = {y};\n")
            }
        }
    }
}
