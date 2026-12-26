//! Three-phase parts. A three-phase line carries the voltages of phases a, b and c at once.
//! Machines use two axes that stand still in the stator, with amplitudes kept.
use super::parts::Asm;
use super::net::Src;
use crate::value::R;
use std::f64::consts::TAU;

const THIRD: f64 = TAU / 3.0;
const PHASE: [&str; 3] = ["a", "b", "c"];

/// Weights of phases a, b and c in the axes d, q and 0 at an angle, and their slopes.
fn park(k: usize, j: usize, t: f64, q_first: bool) -> (f64, f64) {
    let u = t - THIRD * j as f64;
    match (k, q_first) {
        (0, false) | (1, true) => (2.0 / 3.0 * u.cos(), -2.0 / 3.0 * u.sin()),
        (1, false) => (-2.0 / 3.0 * u.sin(), -2.0 / 3.0 * u.cos()),
        (0, true) => (2.0 / 3.0 * u.sin(), 2.0 / 3.0 * u.cos()),
        _ => (1.0 / 3.0, 0.0),
    }
}
impl Asm<'_> {
    /// Current into the block at each phase of port `k`.
    fn phases(&mut self, k: usize, tag: &str) -> [usize; 3] {
        std::array::from_fn(|j| {
            let i = self.inner(&format!("i{}{tag}", PHASE[j]), "A");
            self.draw_el(k, j, i, 1.0);
            i
        })
    }
    /// Resistor, inductor and capacitor in the arrangement the block asks for.
    fn rlc(&mut self, v: usize, i: usize, tag: &str) -> R<()> {
        let f = self.f;
        let s = f.text("structure");
        let (kind, parallel) = (s.trim_start_matches("Series ").trim_start_matches("Parallel "), s.starts_with("Parallel"));
        let has = |c: char| kind.contains(c);
        let (r, l, c) = (if has('R') { f.pos("R")? } else { 0.0 }, if has('L') { f.pos("L")? } else { 0.0 }, if has('C') { f.pos("C")? } else { 0.0 });
        if parallel {
            let mut sum = vec![(i, 1.0)];
            if has('R') {
                sum.push((v, -1.0 / r));
            }
            if has('L') {
                let x = self.inner(&format!("iL_{tag}"), "A");
                self.net.state(x, &[(v, 1.0 / l)], 0.0, 2);
                sum.push((x, -1.0));
            }
            if has('C') {
                let x = self.inner(&format!("iC_{tag}"), "A");
                self.net.state(v, &[(x, 1.0 / c)], 0.0, 1);
                sum.push((x, -1.0));
            }
            self.net.row(&sum);
            return Ok(());
        }
        let mut sum = vec![(v, 1.0), (i, -r)];
        if has('C') {
            let x = self.inner(&format!("vC_{tag}"), "V");
            self.net.state(x, &[(i, 1.0 / c)], 0.0, 2);
            sum.push((x, -1.0));
        }
        if has('L') {
            let v: Vec<_> = sum.iter().map(|t| (t.0, t.1 / l)).collect();
            self.net.state(i, &v, 0.0, 2);
        } else {
            self.net.row(&sum);
        }
        Ok(())
    }
    /// Voltages and currents of the three windings behind port `k`, whose neutral is port `n`.
    fn windings(&mut self, k: usize, n: usize, how: &str, tag: &str) -> R<([usize; 3], [usize; 3])> {
        let i: [usize; 3] = std::array::from_fn(|j| self.inner(&format!("i{}{tag}", PHASE[j]), "A"));
        let step = match how {
            "Wye" => 0,
            "Delta 1 o'clock" => 1,
            _ => 2,
        };
        if step > 0 {
            if self.wired(n) {
                return self.f.fail("a delta winding has no neutral, so nothing may be connected to it.");
            }
            self.flow(n, "unused");
            self.net.row(&[(self.at(n), 1.0)]);
        }
        let mut v = [0; 3];
        for j in 0..3 {
            let from = self.el(k, j);
            self.draw_el(k, j, i[j], 1.0);
            let to = if step == 0 {
                self.draw(n, i[j], -1.0);
                self.at(n)
            } else {
                self.draw_el(k, (j + step) % 3, i[j], -1.0);
                self.el(k, (j + step) % 3)
            };
            v[j] = self.across(from, to, &format!("v{}{tag}", PHASE[j]));
        }
        Ok((v, i))
    }
    /// The shaft of a machine between ports `r` and `c`: gives its speed, angle and the
    /// torque it makes, which the caller has to define.
    fn shaft(&mut self, r: usize, c: usize) -> R<(usize, usize, usize)> {
        let f = self.f;
        let (w, t) = self.branch(r, c, "");
        let (te, a) = (self.inner("torque", "N*m"), self.inner("angle", "rad"));
        self.net.state(a, &[(w, 1.0)], f.v("theta0")?, 4);
        let (j, d) = (f.nonneg("J")?, f.nonneg("D")?);
        if j > 0.0 {
            self.net.state(w, &[(t, 1.0 / j), (te, 1.0 / j), (w, -d / j)], f.v("w0")?, 2);
        } else {
            self.net.row(&[(t, 1.0), (te, 1.0), (w, -d)]);
        }
        Ok((w, a, te))
    }
    /// Voltages and currents of a stator with a free star point, in two axes.
    fn stator(&mut self, k: usize) -> R<([usize; 2], [usize; 2])> {
        let g = self.f.nonneg("Gp")?;
        let i = self.phases(k, "");
        let (u, m) = ([self.inner("v_alpha", "V"), self.inner("v_beta", "V")], [self.inner("i_alpha", "A"), self.inner("i_beta", "A")]);
        let (a, b, c) = (self.el(k, 0), self.el(k, 1), self.el(k, 2));
        let h = 1.0 / 3f64.sqrt();
        self.net.row(&[(u[0], 1.0), (a, -2.0 / 3.0), (b, 1.0 / 3.0), (c, 1.0 / 3.0)]);
        self.net.row(&[(u[1], 1.0), (b, -h), (c, h)]);
        // A small conductance lets the machine follow inductors in its supply.
        self.net.row(&[(i[0], 1.0), (m[0], -1.0), (u[0], -g)]);
        self.net.row(&[(i[1], h), (i[2], -h), (m[1], -1.0), (u[1], -g)]);
        self.net.row(&[(i[0], 1.0), (i[1], 1.0), (i[2], 1.0)]);
        Ok((u, m))
    }
    /// `te = 1.5*p*(flux x current)`
    fn torque(&mut self, te: usize, p: f64, x: [usize; 2], i: [usize; 2]) {
        self.net.law(&[te, x[0], x[1], i[0], i[1]], move |v, _, g| {
            let k = 1.5 * p;
            (g[0], g[1], g[2], g[3], g[4]) = (1.0, -k * v[4], k * v[3], k * v[2], -k * v[1]);
            v[0] - k * (v[1] * v[4] - v[2] * v[3])
        });
    }
    /// Whole pairs of poles.
    fn poles(&self) -> R<f64> {
        let p = self.f.pos("nPolePairs")?;
        if p.fract() != 0.0 { self.f.fail("the number of pole pairs must be a whole number.") } else { Ok(p) }
    }
    /// The blocks of this file. False if `k` is none of them.
    pub fn three(&mut self, k: &str) -> R<bool> {
        let f = self.f;
        match k {
            "PhaseSplitter" => {
                for j in 0..3 {
                    self.net.row(&[(self.el(0, j), 1.0), (self.at(j + 1), -1.0)]);
                    let i = self.inner(&format!("i{}", PHASE[j]), "A");
                    self.draw_el(0, j, i, 1.0);
                    self.draw(j + 1, i, -1.0);
                }
            }
            "GroundedNeutral3" => {
                self.phases(0, "");
                (0..3).for_each(|j| self.net.row(&[(self.el(0, j), 1.0)]));
            }
            "NeutralPort3" => {
                let i = self.phases(0, "");
                for j in 0..3 {
                    self.net.row(&[(self.el(0, j), 1.0), (self.at(1), -1.0)]);
                    self.draw(1, i[j], -1.0);
                }
            }
            "VoltageSource3" => {
                let i = self.phases(0, "");
                let (amp, w, phase) = (f.nonneg("vline_rms")? * (2f64 / 3.0).sqrt(), TAU * f.nonneg("freq")?, f.v("shift")?);
                let (r, l) = (f.nonneg("R")?, f.nonneg("L")?);
                for j in 0..3 {
                    let s = self.net.source(Src::Sine { amp, w, phase: phase - THIRD * j as f64 });
                    let e = self.inner(&format!("e{}", PHASE[j]), "V");
                    self.net.row_with(&[(e, 1.0)], &[(s, -1.0)], 0.0);
                    self.draw(1, i[j], -1.0);
                    // The current is counted into the source.
                    let (v, n) = (self.el(0, j), self.at(1));
                    if l > 0.0 {
                        self.net.state(i[j], &[(v, 1.0 / l), (n, -1.0 / l), (e, -1.0 / l), (i[j], -r / l)], 0.0, 2);
                    } else {
                        self.net.row(&[(v, 1.0), (n, -1.0), (e, -1.0), (i[j], -r)]);
                    }
                }
            }
            "RLC3" => {
                for j in 0..3 {
                    let v = self.across(self.el(0, j), self.el(1, j), &format!("v{}", PHASE[j]));
                    let i = self.inner(&format!("i{}", PHASE[j]), "A");
                    self.draw_el(0, j, i, 1.0);
                    self.draw_el(1, j, i, -1.0);
                    self.rlc(v, i, PHASE[j])?;
                }
            }
            "WyeLoad" => {
                let (v, i) = self.windings(0, 1, "Wye", "")?;
                (0..3).try_for_each(|j| self.rlc(v[j], i[j], PHASE[j]))?;
            }
            "DeltaLoad" => {
                for j in 0..3 {
                    let q = (j + 1) % 3;
                    let (v, i) = (self.across(self.el(0, j), self.el(0, q), &format!("v{}{}", PHASE[j], PHASE[q])), self.inner(&format!("i{}{}", PHASE[j], PHASE[q]), "A"));
                    self.draw_el(0, j, i, 1.0);
                    self.draw_el(0, q, i, -1.0);
                    self.rlc(v, i, PHASE[j])?;
                }
            }
            "Transformer3" => {
                let (h1, h2) = (f.text("winding1").to_string(), f.text("winding2").to_string());
                let ((v1, i1), (v2, i2)) = (self.windings(0, 1, &h1, "1")?, self.windings(2, 3, &h2, "2")?);
                let turn = |v: f64, h: &str| if h == "Wye" { v / 3f64.sqrt() } else { v };
                let n = turn(f.pos("V1")?, &h1) / turn(f.pos("V2")?, &h2);
                let (r, l, rm, lm) = (f.pos("R")?, f.nonneg("L")?, f.any("Rm")?, f.any("Lm")?);
                for j in 0..3 {
                    let e = self.inner(&format!("e{}", PHASE[j]), "V");
                    self.net.row(&[(e, 1.0), (v2[j], -n)]);
                    if l > 0.0 {
                        self.net.state(i1[j], &[(v1[j], 1.0 / l), (e, -1.0 / l), (i1[j], -r / l)], 0.0, 2);
                    } else {
                        self.net.row(&[(v1[j], 1.0), (e, -1.0), (i1[j], -r)]);
                    }
                    let mut sum = vec![(i1[j], 1.0), (i2[j], 1.0 / n), (e, -1.0 / rm)];
                    if lm.is_finite() {
                        let im = self.inner(&format!("im{}", PHASE[j]), "A");
                        self.net.state(im, &[(e, 1.0 / lm)], 0.0, 2);
                        sum.push((im, -1.0));
                    }
                    self.net.row(&sum);
                }
            }
            "Breaker3" => {
                let (ron, goff, t) = (f.pos("R_closed")?, f.nonneg("G_open")?, f.v("Threshold")?);
                let s = self.at(0);
                for j in 0..3 {
                    let v = self.across(self.el(1, j), self.el(2, j), &format!("v{}", PHASE[j]));
                    let i = self.inner(&format!("i{}", PHASE[j]), "A");
                    self.draw_el(1, j, i, 1.0);
                    self.draw_el(2, j, i, -1.0);
                    // 1 closed; 2 and 3 told to open, waiting for a positive or negative current to end.
                    let on = self.net.flag(&[s, i], 0.0, move |x, on, _| {
                        if x[0] > t {
                            return 1.0;
                        }
                        match on as u32 {
                            1 => if x[1] > 0.0 { 2.0 } else { 3.0 },
                            2 if x[1] > 0.0 => 2.0,
                            3 if x[1] < 0.0 => 3.0,
                            _ => 0.0,
                        }
                    }, move |x, push| {
                        push(x[0] - t);
                        push(x[1]);
                    });
                    self.gated(v, i, on, 0.5, ron, goff, None);
                }
            }
            "CurrentSensor3" => {
                for j in 0..3 {
                    let i = self.inner(&format!("i{}", PHASE[j]), "A");
                    self.draw_el(0, j, i, 1.0);
                    self.draw_el(2, j, i, -1.0);
                    self.net.row(&[(self.el(0, j), 1.0), (self.el(2, j), -1.0)]);
                    self.net.row(&[(self.el(1, j), 1.0), (i, -1.0)]);
                }
            }
            "PhaseVoltageSensor3" => (0..3).for_each(|j| self.net.row(&[(self.el(1, j), 1.0), (self.el(0, j), -1.0), (self.at(2), 1.0)])),
            "LineVoltageSensor3" => (0..3).for_each(|j| self.net.row(&[(self.el(1, j), 1.0), (self.el(0, j), -1.0), (self.el(0, (j + 1) % 3), 1.0)])),
            "ParkTransform" | "InverseParkTransform" => {
                let (back, q) = (k == "InverseParkTransform", f.is("alignment", "Q-axis"));
                let t = self.at(1);
                for j in 0..3 {
                    let v = [self.el(0, 0), self.el(0, 1), self.el(0, 2), t, self.el(2, j)];
                    self.net.law(&v, move |x, _, g| {
                        (g[3], g[4]) = (0.0, 1.0);
                        let mut s = x[4];
                        for m in 0..3 {
                            // The way back has the same weights without the factors 2/3 and 1/3.
                            let (a, da) = if back { park(m, j, x[3], q) } else { park(j, m, x[3], q) };
                            let c = if !back { 1.0 } else if m == 2 { 3.0 } else { 1.5 };
                            g[m] = -a * c;
                            g[3] -= da * c * x[m];
                            s -= a * c * x[m];
                        }
                        s
                    });
                }
            }
            "ClarkeTransform" | "InverseClarkeTransform" => {
                let back = k == "InverseClarkeTransform";
                for j in 0..3 {
                    let mut row = vec![(self.el(1, j), 1.0)];
                    for m in 0..3 {
                        // Beta leads alpha by a quarter turn.
                        let w = if back { park(m, j, 0.0, false).0 * if m == 2 { 3.0 } else { 1.5 } } else { park(j, m, 0.0, false).0 };
                        row.push((self.el(0, m), -w));
                    }
                    self.net.row(&row);
                }
            }
            "Rectifier3" | "Converter3" => {
                let bridge = k == "Converter3";
                let (ac, p, n) = if bridge { (1, 2, 3) } else { (0, 1, 2) };
                for j in 0..3 {
                    let (vp, vn, mid) = (self.at(p), self.at(n), self.el(ac, j));
                    let i = if bridge {
                        self.leg(vp, vn, mid, 0, 2 * j, (p, n))?
                    } else {
                        let (vf, ron, goff) = (f.nonneg("Vf")?, f.pos("Ron")?, f.pos("Goff")?);
                        let (v1, v2) = (self.across(mid, vp, &format!("v{}", 2 * j + 1)), self.across(vn, mid, &format!("v{}", 2 * j + 2)));
                        let (i1, i2) = (self.inner(&format!("i{}", 2 * j + 1), "A"), self.inner(&format!("i{}", 2 * j + 2), "A"));
                        self.straight(v1, i1, vf, ron, goff, None);
                        self.straight(v2, i2, vf, ron, goff, None);
                        self.draw(p, i1, -1.0);
                        self.draw(n, i2, 1.0);
                        let i = self.inner(&format!("i{}", PHASE[j]), "A");
                        self.net.row(&[(i, 1.0), (i1, -1.0), (i2, 1.0)]);
                        i
                    };
                    self.draw_el(ac, j, i, 1.0);
                }
            }
            "PMSM" => {
                let p = self.poles()?;
                let (rs, ld, lq, psi) = (f.pos("Rs")?, f.pos("Ld")?, f.pos("Lq")?, f.nonneg("flux")?);
                let (u, i) = self.stator(0)?;
                let (_, a, te) = self.shaft(1, 2)?;
                let a0 = f.v("theta0")? * p;
                let x = [self.inner("flux_alpha", "Wb"), self.inner("flux_beta", "Wb")];
                self.net.state(x[0], &[(u[0], 1.0), (i[0], -rs)], psi * a0.cos(), 3);
                self.net.state(x[1], &[(u[1], 1.0), (i[1], -rs)], psi * a0.sin(), 3);
                // Flux along the magnet and across it, turned back to the axes of the stator.
                let (m, h) = ((1.0 / ld + 1.0 / lq) / 2.0, (1.0 / ld - 1.0 / lq) / 2.0);
                for j in 0..2 {
                    self.net.law(&[i[j], x[0], x[1], a], move |v, _, g| {
                        let (s, c) = (p * v[3]).sin_cos();
                        let (s2, c2) = (2.0 * p * v[3]).sin_cos();
                        // i = (m + h*[c2 s2; s2 -c2])*flux - psi/ld*[c; s]
                        let (a, b, da, db, e, de) = if j == 0 { (m + h * c2, h * s2, -h * s2, h * c2, c, -s) } else { (h * s2, m - h * c2, h * c2, h * s2, s, c) };
                        (g[0], g[1], g[2]) = (1.0, -a, -b);
                        g[3] = -2.0 * p * (da * v[1] + db * v[2]) + psi / ld * p * de;
                        v[0] - a * v[1] - b * v[2] + psi / ld * e
                    });
                }
                self.torque(te, p, x, i);
            }
            "InductionMachine" => {
                let p = self.poles()?;
                let (rs, rr, lm) = (f.pos("Rs")?, f.pos("Rr")?, f.pos("Lm")?);
                let (ls, lr) = (f.pos("Lls")? + lm, f.pos("Llr")? + lm);
                let d = ls * lr - lm * lm;
                let (u, i) = self.stator(0)?;
                let (w, _, te) = self.shaft(1, 2)?;
                let x: [usize; 2] = std::array::from_fn(|j| self.inner(["flux_alpha", "flux_beta"][j], "Wb"));
                let y: [usize; 2] = std::array::from_fn(|j| self.inner(["rotor_flux_alpha", "rotor_flux_beta"][j], "Wb"));
                for j in 0..2 {
                    self.net.state(x[j], &[(u[j], 1.0), (i[j], -rs)], 0.0, 3);
                    self.net.row(&[(i[j], 1.0), (x[j], -lr / d), (y[j], lm / d)]);
                    // The rotor sees its own flux turn backwards.
                    let e = self.inner(["e_alpha", "e_beta"][j], "V");
                    let q = if j == 0 { -p } else { p };
                    self.net.law(&[e, w, y[1 - j]], move |v, _, g| {
                        (g[0], g[1], g[2]) = (1.0, -q * v[2], -q * v[1]);
                        v[0] - q * v[1] * v[2]
                    });
                    self.net.state(y[j], &[(e, 1.0), (y[j], -rr * ls / d), (x[j], rr * lm / d)], 0.0, 3);
                }
                self.torque(te, p, x, i);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
