//! C code of blocks that give outputs faster or slower than inputs come, and of filters that
//! adapt. What is written here must follow `addon`.
use super::program::*;
use super::runtime::ctype;
use crate::value::*;

/// The product of two matrices, either of them turned if asked for, plus `add` for each element.
fn product(to: &Named, (a, ta): (&Named, bool), (b, tb): (&Named, bool), [r, m, c]: [usize; 3], add: &str) -> String {
    let at = |x: &Named, t: bool, i: &str, j: &str, rows: usize, cols: usize| x.at(&if t { format!("{j} + {cols} * {i}") } else { format!("{i} + {rows} * {j}") });
    format!(
        "for (int_T j = 0; j < {c}; j++) {{\nfor (int_T i = 0; i < {r}; i++) {{\nreal_T sum = {add};\nfor (int_T k = 0; k < {m}; k++) {{\nsum += {} * {};\n}}\n{} = sum;\n}}\n}}\n",
        at(a, ta, "i", "k", r, m),
        at(b, tb, "k", "j", m, c),
        at(to, false, "i", "j", r, c)
    )
}
fn local(name: &str, n: usize) -> (Named, String) {
    (Named { name: name.into(), n }, if n == 1 { format!("real_T {name};\n") } else { format!("real_T {name}[{n}];\n") })
}

impl Gen<'_> {
    pub fn rates(&mut self, i: usize, kind: &str) -> R<Option<Code>> {
        let n = self.len(i);
        let mut c = Code::default();
        let class = ctype(self.s.ty[i].class);
        // A first value for every element, of the class of the output.
        let first = |g: &mut Self| -> R<String> {
            let ic = g.args(i, |a| a.vec("ic"))?;
            let p = g.par(i, "ic", &ic);
            Ok(g.convert(g.s.ty[i].class, None, &p.at("i")))
        };
        match kind {
            "Downsample" => {
                let (k, phase) = self.args(i, |a| Ok((a.whole("N", 1.0, 1e6)?, a.whole("phase", 0.0, 1e6)?)))?;
                let ic = first(self)?;
                let count = self.mem(i, "count", 1, "int_T").name;
                let held = self.mem(i, "held", n, class);
                let wait = if phase > 0 { self.mem(i, "wait", n, class) } else { held.clone() };
                c.reset = format!("{count} = 0;\n") + &looped(n, "i", &if phase > 0 { format!("{} = {ic};\n{} = {ic};\n", held.at("i"), wait.at("i")) } else { format!("{} = {ic};\n", held.at("i")) });
                let u = self.raw(self.s.nodes[i].ins[0], "i");
                let new = if phase > 0 { wait.at("i") } else { u.clone() };
                let y = self.raw(i, "i");
                c.major = looped(n, "i", &format!("{y} = {count} == 0 ? {new} : {};\n", held.at("i")));
                c.update = looped(n, "i", &format!("{} = {y};\n", held.at("i")));
                if phase > 0 {
                    c.update += &format!("if ({count} == {phase}) {{\n{}}}\n", looped(n, "i", &format!("{} = {u};\n", wait.at("i"))));
                }
                c.update += &format!("{count} = ({count} + 1) % {k};\n");
            }
            "Upsample" => {
                let (k, phase) = self.args(i, |a| Ok((a.whole("N", 1.0, 1e6)?, a.whole("phase", 0.0, 1e6)?)))?;
                let count = self.mem(i, "count", 1, "int_T").name;
                c.reset = format!("{count} = 0;\n");
                let zero = constant(0.0, self.s.ty[i].class);
                c.major = looped(n, "i", &format!("{} = {count} == {phase} ? {} : {zero};\n", self.raw(i, "i"), self.raw(self.s.nodes[i].ins[0], "i")));
                c.update = format!("{count} = ({count} + 1) % {k};\n");
            }
            "Buffer" => {
                let (rows, over) = self.args(i, |a| Ok((a.whole("N", 1.0, 1e6)?, a.whole("V", 0.0, 1e6)?)))?;
                let ic = first(self)?;
                let count = self.mem(i, "count", 1, "int_T").name;
                let (held, past) = (self.mem(i, "held", n, class), self.mem(i, "past", n, class));
                c.reset = format!("{count} = 0;\n") + &looped(n, "i", &format!("{} = {ic};\n{} = {ic};\n", held.at("i"), past.at("i")));
                let y = self.raw(i, "i");
                c.major = looped(n, "i", &format!("{y} = {count} == 0 ? {} : {};\n", past.at("i"), held.at("i")));
                c.update = looped(n, "i", &format!("{} = {y};\n", held.at("i")));
                let w = n / rows;
                let at = |k: &str| past.at(&if w == 1 { k.to_string() } else { format!("{rows} * i + {k}") });
                let push = if rows == 1 { String::new() } else { format!("for (int_T k = 0; k < {}; k++) {{\n{} = {};\n}}\n", rows - 1, at("k"), at("k + 1")) };
                c.update += &looped(w, "i", &format!("{push}{} = {};\n", at(&(rows - 1).to_string()), self.raw(self.s.nodes[i].ins[0], "i")));
                c.update += &format!("{count} = ({count} + 1) % {};\n", rows - over);
            }
            "Unbuffer" => {
                let rows = self.args(i, |a| a.whole("N", 1.0, 1e6))?;
                let count = self.mem(i, "count", 1, "int_T").name;
                c.reset = format!("{count} = 0;\n");
                let from = if n == 1 { count.clone() } else { format!("{rows} * i + {count}") };
                c.major = looped(n, "i", &format!("{} = {};\n", self.raw(i, "i"), self.raw(self.s.nodes[i].ins[0], &from)));
                c.update = format!("{count} = ({count} + 1) % {rows};\n");
            }
            "FIRDecimation" | "FIRInterpolation" => {
                let up = kind == "FIRInterpolation";
                let (k, h) = self.args(i, |a| Ok((a.whole(if up { "L" } else { "D" }, 1.0, 1e6)?, a.vec("h")?)))?;
                let m = h.len();
                let h = self.par(i, "h", &h);
                let count = self.mem(i, "count", 1, "int_T").name;
                let past = self.mem(i, "past", m * n, "real_T");
                c.reset = format!("{count} = 0;\n") + &looped(m * n, "i", &format!("{} = 0.0;\n", past.at("i")));
                let at = |k: &str| past.at(&if n == 1 { k.to_string() } else { format!("{m} * i + {k}") });
                let u = self.u(i, 0, "i");
                let x = if up { format!("({count} == 0 ? {u} : 0.0)") } else { u };
                let more = if m == 1 { String::new() } else { format!("for (int_T k = 1; k < {m}; k++) {{\nsum += {} * {};\n}}\n", h.at("k"), at("k - 1")) };
                let y = self.put(i, "i", "sum");
                let sum = looped(n, "i", &format!("real_T sum = {} * {x};\n{more}{y}", h.at("0")));
                let sum = if n == 1 { format!("{{\n{sum}}}\n") } else { sum };
                let push = if m == 1 { String::new() } else { format!("for (int_T k = {}; k > 0; k--) {{\n{} = {};\n}}\n", m - 1, at("k"), at("k - 1")) };
                if up {
                    c.major = sum;
                } else {
                    // Between its outputs the last one is held.
                    let held = self.mem(i, "held", n, "real_T");
                    c.reset += &looped(n, "i", &format!("{} = 0.0;\n", held.at("i")));
                    c.major = format!("if ({count} == 0) {{\n{sum}}} else {{\n{}}}\n", looped(n, "i", &format!("{} = {};\n", self.raw(i, "i"), held.at("i"))));
                    c.update = looped(n, "i", &format!("{} = {};\n", held.at("i"), self.raw(i, "i")));
                }
                c.update += &looped(n, "i", &format!("{push}{} = {x};\n", at("0")));
                c.update += &format!("{count} = ({count} + 1) % {k};\n");
            }
            "LMSFilter" => {
                let (m, mu, leak, w0) = self.args(i, |a| Ok((a.whole("L", 1.0, 1e5)?, a.num("mu")?, a.num("leakage")?, a.vec("ic")?)))?;
                let algo = self.setting(i, "Algo");
                let (mu, leak) = (self.par(i, "mu", &[mu]).name, self.par(i, "leakage", &[leak]).name);
                let w0 = self.par(i, "ic", &w0);
                let (y, e, shown) = (self.part(i, 0).name, self.part(i, 1).name, self.part(i, 2));
                let (w, past) = (self.mem(i, "weights", m, "real_T"), self.mem(i, "past", m, "real_T"));
                c.reset = looped(m, "i", &format!("{} = {};\n{} = 0.0;\n", w.at("i"), w0.at("i"), past.at("i")));
                let (u, want) = (self.u(i, 0, "0"), self.u(i, 1, "0"));
                let more = if m == 1 { String::new() } else { format!("for (int_T k = 1; k < {m}; k++) {{\n{y} += {} * {};\n}}\n", w.at("k"), past.at("k - 1")) };
                c.major = format!("{y} = {} * {u};\n{more}{e} = {want} - {y};\n{}", w.at("0"), looped(m, "i", &format!("{} = {};\n", shown.at("i"), w.at("i"))));
                let push = if m == 1 { String::new() } else { format!("for (int_T k = {}; k > 0; k--) {{\n{} = {};\n}}\n", m - 1, past.at("k"), past.at("k - 1")) };
                let x = past.at("i");
                let (sum, step) = match algo.as_str() {
                    "Normalized LMS" => (format!("real_T power = DBL_EPSILON;\n{}", looped(m, "i", &format!("power += {x} * {x};\n"))), format!("{e} * {x} / power")),
                    "Sign-Error LMS" => (String::new(), format!("rt_sign({e}) * {x}")),
                    "Sign-Data LMS" => (String::new(), format!("{e} * rt_sign({x})")),
                    "Sign-Sign LMS" => (String::new(), format!("rt_sign({e}) * rt_sign({x})")),
                    _ => (String::new(), format!("{e} * {x}")),
                };
                let b = format!("{sum}{}", looped(m, "i", &format!("{0} = {leak} * {0} + {mu} * ({step});\n", w.at("i"))));
                c.update = format!("{push}{} = {u};\n", past.at("0")) + &if sum.is_empty() { b } else { format!("{{\n{b}}}\n") };
            }
            "KalmanFilter" => return self.kalman(i).map(Some),
            _ => return Ok(None),
        }
        Ok(Some(c))
    }
    fn kalman(&mut self, i: usize) -> R<Code> {
        let k = self.args(i, crate::sim::addon::kalman)?;
        let (nx, nu, ny) = (k.a.rows(), k.b.cols(), k.c.rows());
        let mut par = |n: &str, t: &Tensor| self.array(i, n, &t.re);
        let (a, b, h, d, q, r, s) = (par("A", &k.a), par("B", &k.b), par("C", &k.c), par("D", &k.d), par("Q", &k.q), par("R", &k.r), par("N", &k.n));
        let (x0, p0) = (par("X0", &Tensor::col(k.x0.clone())), par("P0", &k.p0));
        let (x, p) = (self.mem(i, "x", nx, "real_T"), self.mem(i, "P", nx * nx, "real_T"));
        let mut c = Code { reset: looped(nx, "i", &format!("{} = {};\n", x.at("i"), x0.at("i"))) + &looped(nx * nx, "i", &format!("{} = {};\n", p.at("i"), p0.at("i"))), ..Code::default() };
        // The innovation e, its covariance S, and gains from S' \ (P C')' and S' \ (A P C' + N)'.
        let (e, de) = local("e", ny);
        let (pc, dp) = local("pc", nx * ny);
        let (cov, dc) = local("cov", ny * ny);
        let (g, dg) = local("gain", ny * nx);
        let (ap, da) = local("ap", nx * ny);
        let all = |g: &Named| if g.n == 1 { format!("&{}", g.name) } else { g.name.clone() };
        let (uk, yk) = (self.u(i, 0, "k"), self.u(i, 1, "i"));
        let innovation = format!(
            "for (int_T i = 0; i < {ny}; i++) {{\nreal_T sum = {yk};\nfor (int_T k = 0; k < {nx}; k++) {{\nsum -= {} * {};\n}}\nfor (int_T k = 0; k < {nu}; k++) {{\nsum -= {} * {uk};\n}}\n{} = sum;\n}}\n",
            h.at(&format!("i + {ny} * k")), x.at("k"), d.at(&format!("i + {ny} * k")), e.at("i")
        );
        let start = format!("{de}{dp}{dc}{dg}")
            + &innovation
            + &product(&pc, (&p, false), (&h, true), [nx, nx, ny], "0.0")
            // Turned, as the gain is found from the right.
            + &product(&cov, (&pc, true), (&h, true), [ny, nx, ny], &r.at(&format!("j + {ny} * i")));
        let turn = |from: &Named| format!("for (int_T j = 0; j < {nx}; j++) {{\nfor (int_T i = 0; i < {ny}; i++) {{\n{} = {};\n}}\n}}\nrt_solve({}, {}, {ny}, {nx});\n", g.at(&format!("i + {ny} * j")), from.at(&format!("j + {nx} * i")), all(&cov), all(&g));
        let y = |w: &mut Self, extra: &str| w.put(i, "i", &format!("{}{extra}", x.at("i")));
        c.major = if k.current {
            let y = y(self, " + sum");
            format!("{{\n{start}{}for (int_T i = 0; i < {nx}; i++) {{\nreal_T sum = 0.0;\nfor (int_T k = 0; k < {ny}; k++) {{\nsum += {} * {};\n}}\n{y}}}\n}}\n", turn(&pc), g.at(&format!("k + {ny} * i")), e.at("k"))
        } else {
            let y = y(self, "");
            looped(nx, "i", &y)
        };
        let (next, dn) = local("next", nx);
        let (tmp, dt) = local("tmp", nx * nx);
        let (new, dw) = local("fresh", nx * nx);
        c.update = format!("{{\n{start}{da}{dn}{dt}{dw}")
            + &product(&ap, (&a, false), (&pc, false), [nx, nx, ny], &s.at(&format!("i + {nx} * j")))
            + &turn(&ap)
            // x = A x + B u + L e
            + &format!(
                "for (int_T i = 0; i < {nx}; i++) {{\nreal_T sum = 0.0;\nfor (int_T k = 0; k < {nx}; k++) {{\nsum += {} * {};\n}}\nfor (int_T k = 0; k < {nu}; k++) {{\nsum += {} * {uk};\n}}\nfor (int_T k = 0; k < {ny}; k++) {{\nsum += {} * {};\n}}\n{} = sum;\n}}\n",
                a.at(&format!("i + {nx} * k")), x.at("k"), b.at(&format!("i + {nx} * k")), g.at(&format!("k + {ny} * i")), e.at("k"), next.at("i")
            )
            // P = A P A' + Q - (A P C' + N) L', kept symmetric
            + &product(&tmp, (&a, false), (&p, false), [nx; 3], "0.0")
            + &format!(
                "for (int_T j = 0; j < {nx}; j++) {{\nfor (int_T i = 0; i < {nx}; i++) {{\nreal_T sum = {};\nfor (int_T k = 0; k < {nx}; k++) {{\nsum += {} * {};\n}}\nfor (int_T k = 0; k < {ny}; k++) {{\nsum -= {} * {};\n}}\n{} = sum;\n}}\n}}\n",
                q.at(&format!("i + {nx} * j")), tmp.at(&format!("i + {nx} * k")), a.at(&format!("j + {nx} * k")), ap.at(&format!("i + {nx} * k")), g.at(&format!("k + {ny} * j")), new.at(&format!("i + {nx} * j"))
            )
            + &format!("for (int_T j = 0; j < {nx}; j++) {{\n{} = {};\nfor (int_T i = 0; i < {nx}; i++) {{\n{} = ({} + {}) / 2.0;\n}}\n}}\n}}\n", x.at("j"), next.at("j"), p.at(&format!("i + {nx} * j")), new.at(&format!("i + {nx} * j")), new.at(&format!("j + {nx} * i")));
        Ok(c)
    }
}
