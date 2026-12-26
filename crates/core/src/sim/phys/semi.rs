//! Semiconductors, switches with a memory, and the electrical parts beyond the basic ones.
use super::parts::Asm;
use crate::value::R;

/// Conductance that keeps junctions in series solvable.
const GMIN: f64 = 1e-12;
/// Boltzmann's constant over the charge of an electron.
const KQ: f64 = 8.617333262e-5;

impl Asm<'_> {
    /// `i = is*(exp(v/vt) - 1)`. From a microampere on solved for the voltage, which converges
    /// much better; smaller currents at such voltages follow the tangent from there.
    fn junction(&mut self, v: usize, i: usize, is: f64, vt: f64) {
        let low = 1e-6f64.max(150.0 * is);
        let vc = vt * (low / is).ln_1p();
        self.net.law(&[v, i], move |x, _, g| {
            if x[0] <= vc {
                let e = is * (x[0] / vt).exp();
                (g[0], g[1]) = (-e / vt, 1.0);
                return x[1] - (e - is);
            }
            let i = x[1].max(low);
            (g[0], g[1]) = (1.0, -vt / (is + i));
            x[0] - vt * ((i / is).ln_1p() + (x[1] - i) / (is + i))
        });
    }
    /// A diode in straight pieces, with what it conducts beyond `vz` in reverse.
    pub fn straight(&mut self, v: usize, i: usize, vf: f64, r: f64, g: f64, z: Option<(f64, f64)>) {
        let (vz, rz) = z.unwrap_or((f64::INFINITY, 1.0));
        self.net.law(&[v, i], move |x, p, d| match p {
            1 => {
                (d[0], d[1]) = (-1.0, r);
                r * (x[1] - g * vf) - (x[0] - vf)
            }
            2 => {
                (d[0], d[1]) = (-1.0, rz);
                rz * (x[1] + g * vz) - (x[0] + vz)
            }
            _ => {
                (d[0], d[1]) = (-g, 1.0);
                x[1] - g * x[0]
            }
        }).pieces(move |x| if x[0] > vf { 1 } else if x[0] < -vz { 2 } else { 0 }).marks(move |x, push| {
            push(x[0] - vf);
            if vz.is_finite() {
                push(x[0] + vz);
            }
        });
    }
    /// A switch that conducts both ways while `s` is above `t`, with a diode against its direction if wanted.
    pub fn gated(&mut self, v: usize, i: usize, s: usize, t: f64, ron: f64, goff: f64, diode: Option<(f64, f64)>) {
        let (vf, rd) = diode.unwrap_or((f64::INFINITY, 1.0));
        self.net.law(&[v, i, s], move |x, p, d| match p {
            1 => {
                (d[0], d[1]) = (1.0, -ron);
                x[0] - ron * x[1]
            }
            2 => {
                (d[0], d[1]) = (1.0, -rd);
                x[0] + vf - rd * x[1]
            }
            _ => {
                (d[0], d[1]) = (-goff, 1.0);
                x[1] - goff * x[0]
            }
        }).pieces(move |x| if x[2] > t { 1 } else if x[0] < -vf { 2 } else { 0 }).marks(move |x, push| {
            push(x[2] - t);
            push(if x[2] > t || vf.is_infinite() { 1.0 } else { x[0] + vf });
        });
    }
    fn capacitor(&mut self, a: usize, b: usize, c: f64, name: &str) -> usize {
        let i = self.inner(&format!("i_{name}"), "A");
        if c == 0.0 {
            self.net.row(&[(i, 1.0)]);
        } else {
            let v = self.across(a, b, &format!("v_{name}"));
            self.net.state(v, &[(i, 1.0 / c)], 0.0, 1);
        }
        i
    }
    /// A leg of a bridge between `p` and `n`: two switches with diodes, the gates at elements
    /// `j` and `j + 1` of the port `g`. Gives the current drawn at `mid`.
    pub fn leg(&mut self, p: usize, n: usize, mid: usize, g: usize, j: usize, dc: (usize, usize)) -> R<usize> {
        let f = self.f;
        let (t, ron, goff) = (f.v("Vth")?, f.pos("Ron")?, f.nonneg("Goff")?);
        let d = Some((f.nonneg("Vf")?, f.pos("Rond")?));
        let (v1, v2) = (self.across(p, mid, &format!("v{}", j + 1)), self.across(mid, n, &format!("v{}", j + 2)));
        let (i1, i2) = (self.inner(&format!("i{}", j + 1), "A"), self.inner(&format!("i{}", j + 2), "A"));
        let (s1, s2) = (self.el(g, j), self.el(g, j + 1));
        self.gated(v1, i1, s1, t, ron, goff, d);
        self.gated(v2, i2, s2, t, ron, goff, d);
        self.draw(dc.0, i1, 1.0);
        self.draw(dc.1, i2, -1.0);
        let out = self.inner(&format!("i_out{}", j / 2 + 1), "A");
        self.net.row(&[(out, 1.0), (i1, 1.0), (i2, -1.0)]);
        Ok(out)
    }
    fn mosfet(&mut self, s: f64) -> R<()> {
        let f = self.f;
        let (k, vth, l) = (f.pos("K")?, f.v("Vth")?, f.nonneg("lambda")?);
        let (rd, rs, rg) = (f.nonneg("RD")?, f.nonneg("RS")?, f.nonneg("RG")?);
        let (ig, id, is) = (self.flow(0, "i_G"), self.flow(1, "i_D"), self.flow(2, "i_S"));
        let (gg, dd, ss) = (self.inner("v_g", "V"), self.inner("v_d", "V"), self.inner("v_s", "V"));
        for (port, inside, i, r) in [(0, gg, ig, rg), (1, dd, id, rd), (2, ss, is, rs)] {
            self.net.row(&[(self.at(port), 1.0), (inside, -1.0), (i, -r)]);
        }
        let (gs, gd) = (self.capacitor(gg, ss, f.nonneg("Cgs")?, "gs"), self.capacitor(gg, dd, f.nonneg("Cgd")?, "gd"));
        let (vgs, vds) = (self.across(gg, ss, "v_GS"), self.across(dd, ss, "v_DS"));
        let (c, ib, vb) = (self.inner("i_channel", "A"), self.inner("i_body", "A"), self.across(ss, dd, "v_SD"));
        self.net.law(&[vgs, vds, c], move |x, _, g| {
            // Drain and source trade places when the voltage is reversed.
            let (vd, w) = (s * x[1], if s * x[1] < 0.0 { -1.0 } else { 1.0 });
            let (o, v) = (s * x[0] - vth - vd.min(0.0), vd.abs());
            g[2] = -1.0;
            if o <= 0.0 {
                return -x[2];
            }
            let (i, dg, dv) = if v < o { (k * (o * v - v * v / 2.0), k * v, k * (o - v)) } else { (k * o * o / 2.0, k * o, 0.0) };
            let e = 1.0 + l * v;
            g[0] = w * dg * e;
            g[1] = w * ((dv * e + i * l) * w - if vd < 0.0 { dg * e } else { 0.0 });
            s * w * i * e - x[2]
        });
        // The diode between body and drain.
        let (vj, ij) = (self.inner("v_body", "V"), self.inner("i_b", "A"));
        self.net.row(&[(vj, 1.0), (vb, -s)]);
        self.net.row(&[(ij, 1.0), (ib, -s)]);
        self.straight(vj, ij, f.nonneg("Vf")?, f.pos("Ron")?, GMIN, None);
        self.net.row(&[(ig, 1.0), (gs, -1.0), (gd, -1.0)]);
        self.net.row(&[(id, 1.0), (c, -1.0), (ib, 1.0), (gd, 1.0)]);
        self.net.row(&[(is, 1.0), (c, 1.0), (ib, -1.0), (gs, 1.0)]);
        Ok(())
    }
    fn bipolar(&mut self, s: f64) -> R<()> {
        let f = self.f;
        let (is, bf, br, va, vt) = (f.pos("IS")?, f.pos("BF")?, f.pos("BR")?, f.any("VAF")?, KQ * f.pos("T")?);
        let (ib, ic, ie) = (self.flow(0, "i_B"), self.flow(1, "i_C"), self.flow(2, "i_E"));
        let (b, c, e) = (self.inner("v_b", "V"), self.inner("v_c", "V"), self.inner("v_e", "V"));
        for (port, inside, i, r) in [(0, b, ib, f.nonneg("RB")?), (1, c, ic, f.nonneg("RC")?), (2, e, ie, f.nonneg("RE")?)] {
            self.net.row(&[(self.at(port), 1.0), (inside, -1.0), (i, -r)]);
        }
        let (cbe, cbc) = (self.capacitor(b, e, f.nonneg("CJE")?, "BE"), self.capacitor(b, c, f.nonneg("CJC")?, "BC"));
        let (vbe, vbc) = (self.inner("v_BE", "V"), self.inner("v_BC", "V"));
        self.net.row(&[(vbe, 1.0), (b, -s), (e, s)]);
        self.net.row(&[(vbc, 1.0), (b, -s), (c, s)]);
        let (fw, rv, t) = (self.inner("i_F", "A"), self.inner("i_R", "A"), self.inner("i_T", "A"));
        self.junction(vbe, fw, is, vt);
        self.junction(vbc, rv, is, vt);
        if va.is_finite() {
            self.net.law(&[t, fw, rv, vbc], move |x, _, g| {
                let e = 1.0 - x[3] / va;
                (g[0], g[1], g[2], g[3]) = (1.0, -e, e, (x[1] - x[2]) / va);
                x[0] - (x[1] - x[2]) * e
            });
        } else {
            self.net.row(&[(t, 1.0), (fw, -1.0), (rv, 1.0)]);
        }
        self.net.row(&[(ib, 1.0), (fw, -s / bf), (rv, -s / br), (vbe, -s * GMIN), (vbc, -s * GMIN), (cbe, -1.0), (cbc, -1.0)]);
        self.net.row(&[(ic, 1.0), (t, -s), (rv, s / br), (vbc, s * GMIN), (cbc, 1.0)]);
        self.net.row(&[(ib, 1.0), (ic, 1.0), (ie, 1.0)]);
        Ok(())
    }
    /// The blocks of this file. False if `k` is none of them.
    pub fn semi(&mut self, k: &str) -> R<bool> {
        let f = self.f;
        match k {
            "ExponentialDiode" | "LightEmittingDiode" | "SolarCell" => {
                let vt = KQ * f.pos("T")? * f.pos("N")?;
                let r = f.nonneg("RS")?;
                let (a, z) = match k {
                    "SolarCell" => (1, 2),
                    "LightEmittingDiode" => (0, 2),
                    _ => (0, 1),
                };
                let (v, i) = self.branch(a, z, "");
                if k == "SolarCell" {
                    // The current that light sets free flows against the diode; `+` is where it leaves.
                    let cells = f.pos("N_series")?;
                    let (isc, voc, ir0) = (f.pos("Isc")?, f.pos("Voc")?, f.pos("Ir0")?);
                    let is = isc / ((voc / vt).exp_m1());
                    let (vj, ij) = (self.inner("v_cell", "V"), self.inner("i_d", "A"));
                    self.net.row(&[(vj, cells), (v, -1.0), (i, r * cells)]);
                    self.junction(vj, ij, is, vt);
                    self.net.row(&[(i, 1.0), (ij, -1.0), (vj, -1.0 / f.any("Rp")?), (self.at(0), isc / ir0)]);
                    return Ok(true);
                }
                let (vj, ij) = (self.inner("v_j", "V"), self.inner("i_j", "A"));
                self.net.row(&[(vj, 1.0), (v, -1.0), (i, r)]);
                self.junction(vj, ij, f.pos("IS")?, vt);
                let (c, zero) = (f.nonneg("CJ")?, self.inner("zero", "V"));
                self.net.row(&[(zero, 1.0)]);
                let ic = self.capacitor(vj, zero, c, "CJ");
                let bv = f.any("BV")?;
                let mut sum = vec![(i, 1.0), (ij, -1.0), (ic, -1.0), (vj, -GMIN)];
                if bv.is_finite() {
                    let (vr, ir) = (self.inner("v_r", "V"), self.inner("i_r", "A"));
                    self.net.row_with(&[(vr, 1.0), (vj, 1.0)], &[], bv);
                    self.junction(vr, ir, f.pos("IS")?, vt);
                    sum.push((ir, 1.0));
                }
                self.net.row(&sum);
                if k == "LightEmittingDiode" {
                    self.net.row(&[(self.at(1), 1.0), (i, -f.nonneg("efficiency")?)]);
                }
            }
            "ZenerDiode" => {
                let (v, i) = self.branch(0, 1, "");
                self.straight(v, i, f.nonneg("Vf")?, f.pos("Ron")?, f.nonneg("Goff")?, Some((f.pos("Vz")?, f.pos("Rz")?)));
            }
            "NMOS" => self.mosfet(1.0)?,
            "PMOS" => self.mosfet(-1.0)?,
            "NPN" => self.bipolar(1.0)?,
            "PNP" => self.bipolar(-1.0)?,
            "IGBT" => {
                // Conducts one way above its forward voltage while the gate is high.
                let (ig, i) = (self.flow(0, "i_G"), self.branch(1, 2, "").1);
                self.draw(2, ig, -1.0);
                let (vg, v) = (self.across(self.at(0), self.at(2), "v_GE"), self.across(self.at(1), self.at(2), "v_CE"));
                self.net.row(&[(ig, 1.0), (vg, -GMIN)]);
                let (vf, ron, goff, vth) = (f.nonneg("Vf")?, f.pos("Ron")?, f.nonneg("Goff")?, f.v("Vth")?);
                let diode = f.is("diode", "on");
                let (vd, rd) = if diode { (f.nonneg("Vfd")?, f.pos("Rond")?) } else { (f64::INFINITY, 1.0) };
                self.net.law(&[v, i, vg], move |x, p, d| match p {
                    1 => {
                        (d[0], d[1]) = (1.0, -ron);
                        x[0] - vf - ron * (x[1] - goff * vf)
                    }
                    2 => {
                        (d[0], d[1]) = (1.0, -rd);
                        x[0] + vd - rd * (x[1] + goff * vd)
                    }
                    _ => {
                        (d[0], d[1]) = (-goff, 1.0);
                        x[1] - goff * x[0]
                    }
                }).pieces(move |x| if x[2] > vth && x[0] > vf { 1 } else if x[0] < -vd { 2 } else { 0 }).marks(move |x, push| {
                    push(x[2] - vth);
                    push(x[0] - vf);
                    push(if diode { x[0] + vd } else { 1.0 });
                });
            }
            "IdealSemiconductorSwitch" => {
                let (v, i) = self.branch(1, 2, "");
                let d = if f.is("diode", "on") { Some((f.nonneg("Vfd")?, f.pos("Rond")?)) } else { None };
                self.gated(v, i, self.at(0), f.v("Vth")?, f.pos("Ron")?, f.nonneg("Goff")?, d);
            }
            "Thyristor" => {
                let (ig, (v, i)) = (self.flow(0, "i_G"), self.branch(1, 2, ""));
                self.draw(2, ig, -1.0);
                let vg = self.across(self.at(0), self.at(2), "v_GK");
                self.net.row(&[(vg, 1.0), (ig, -f.pos("Rg")?)]);
                let (vf, ron, goff, vt, ih) = (f.nonneg("Vf")?, f.pos("Ron")?, f.nonneg("Goff")?, f.v("Vgt")?, f.nonneg("Ih")?);
                // Fired: conducts until its current falls below the holding current.
                let on = self.net.flag(&[v, i, vg], 0.0, move |x, on, _| if x[2] > vt && x[0] > vf || on > 0.0 && x[1] > ih.max(goff * vf * 1.000001) { 1.0 } else { 0.0 }, move |x, push| {
                    push(x[2] - vt);
                    push(x[0] - vf);
                    push(x[1] - ih);
                });
                self.net.law(&[v, i, on], move |x, p, d| if p == 1 {
                    (d[0], d[1]) = (1.0, -ron);
                    x[0] - vf - ron * (x[1] - goff * vf)
                } else {
                    (d[0], d[1]) = (-goff, 1.0);
                    x[1] - goff * x[0]
                }).pieces(move |x| (x[2] > 0.5 && x[0] > vf) as u32);
            }
            "FiniteGainOpAmp" | "BandLimitedOpAmp" => {
                let (vd, i) = self.branch(0, 1, "_in");
                self.net.row(&[(vd, 1.0), (i, -f.pos("Rin")?)]);
                let (lo, hi, a) = (f.v("Vmin")?, f.v("Vmax")?, f.pos("A")?);
                if lo >= hi {
                    return f.fail("the maximum output must be greater than the minimum output.");
                }
                let (e, o) = (self.inner("v_gain", "V"), self.inner("v_o", "V"));
                if k == "BandLimitedOpAmp" {
                    let w = std::f64::consts::TAU * f.pos("f3")?;
                    self.net.state(e, &[(vd, a * w), (e, -w)], 0.0, 4);
                } else {
                    self.net.row(&[(e, 1.0), (vd, -a)]);
                }
                self.net.law(&[e, o], move |x, p, g| {
                    (g[0], g[1]) = (if p == 1 { -1.0 } else { 0.0 }, 1.0);
                    x[1] - [lo, x[0], hi][p as usize]
                }).pieces(move |x| (x[0] > lo) as u32 + (x[0] > hi) as u32).marks(move |x, push| {
                    push(x[0] - lo);
                    push(x[0] - hi);
                });
                let i = self.flow(2, "i");
                self.net.row(&[(self.at(2), 1.0), (o, -1.0), (i, -f.nonneg("Rout")?)]);
            }
            "ThreeWindingTransformer" | "TappedTransformer" => {
                let n = [f.pos("N1")?, f.pos("N2")?, f.pos("N3")?];
                let tap = k == "TappedTransformer";
                let (v1, i1) = self.branch(0, 1, "1");
                let (v2, i2) = self.branch(2, 3, "2");
                let (v3, i3) = if tap { self.branch(3, 4, "3") } else { self.branch(4, 5, "3") };
                self.net.row(&[(v1, n[1]), (v2, -n[0])]);
                self.net.row(&[(v1, n[2]), (v3, -n[0])]);
                self.net.row(&[(i1, n[0]), (i2, n[1]), (i3, n[2])]);
            }
            "NonidealTransformer" => {
                let ((v1, i1), (v2, i2)) = (self.branch(0, 1, "1"), self.branch(2, 3, "2"));
                let n = f.pos("N1")? / f.pos("N2")?;
                let (e, im) = (self.inner("v_m", "V"), self.inner("i_m", "A"));
                for (j, (v, i, m)) in [(v1, i1, 1.0), (v2, i2, 1.0 / n)].into_iter().enumerate() {
                    let (r, l) = (f.nonneg(&format!("R{}", j + 1))?, f.nonneg(&format!("L{}", j + 1))?);
                    if l > 0.0 {
                        self.net.state(i, &[(v, 1.0 / l), (e, -m / l), (i, -r / l)], 0.0, 2);
                    } else {
                        self.net.row(&[(v, 1.0), (e, -m), (i, -r)]);
                    }
                }
                self.net.state(im, &[(e, 1.0 / f.pos("Lm")?)], 0.0, 2);
                self.net.row(&[(i1, 1.0), (i2, 1.0 / n), (im, -1.0), (e, -1.0 / f.any("Rm")?)]);
            }
            "Potentiometer" => {
                let (r, rmin) = (f.pos("R0")?, f.pos("Rmin")?);
                let (a, z) = (f.v("x_min")?, f.v("x_max")?);
                if a >= z {
                    return f.fail("the upper end of the travel must be greater than the lower end.");
                }
                let ((v1, i1), (v2, i2)) = (self.branch(1, 2, "_LW"), self.branch(2, 3, "_WR"));
                let s = self.at(0);
                for (v, i, up) in [(v1, i1, true), (v2, i2, false)] {
                    self.net.law(&[v, i, s], move |x, _, g| {
                        let p = (x[2] - a) / (z - a);
                        let q = r * if up { p } else { 1.0 - p };
                        let c = q.clamp(rmin, r);
                        (g[0], g[1], g[2]) = (1.0, -c, if c == q { -x[1] * r / (z - a) * if up { 1.0 } else { -1.0 } } else { 0.0 });
                        x[0] - c * x[1]
                    });
                }
            }
            "VariableCapacitor" | "VariableInductor" => {
                // The charge or the flux is the state.
                let (v, i) = self.branch(1, 2, "");
                let cap = k == "VariableCapacitor";
                let (q, u, w) = if cap { (self.inner("q", "C"), v, i) } else { (self.inner("flux", "Wb"), i, v) };
                let low = f.pos(if cap { "Cmin" } else { "Lmin" })?;
                self.net.state(q, &[(w, 1.0)], f.v(if cap { "q0" } else { "flux0" })?, 4);
                let (s, r) = (self.at(0), f.nonneg(if cap { "r" } else { "g" })?);
                self.net.law(&[u, w, q, s], move |x, _, g| {
                    let c = x[3].max(low);
                    (g[0], g[1], g[2], g[3]) = (c, -c * r, -1.0, if x[3] > low { x[0] - r * x[1] } else { 0.0 });
                    c * (x[0] - r * x[1]) - x[2]
                });
            }
            "Thermistor" => {
                // The heat goes out at the thermal port.
                let ((v, i), t) = (self.branch(1, 2, ""), self.at(0));
                let (r0, t0, b) = (f.pos("R0")?, f.pos("T0")?, f.v("B")?);
                self.net.law(&[v, i, t], move |x, _, g| {
                    let r = r0 * (b * (1.0 / x[2].max(1.0) - 1.0 / t0)).exp();
                    (g[0], g[1], g[2]) = (1.0, -r, if x[2] > 1.0 { x[1] * r * b / (x[2] * x[2]) } else { 0.0 });
                    x[0] - r * x[1]
                });
                let q = self.flow(0, "Q");
                self.net.law(&[v, i, q], |x, _, g| {
                    (g[0], g[1], g[2]) = (x[1], x[0], 1.0);
                    x[2] + x[0] * x[1]
                });
            }
            "SPDTSwitch" | "SPDTRelay" => {
                let (ron, goff) = (f.pos("R_closed")?, f.nonneg("G_open")?);
                let (s, c, t) = if k == "SPDTRelay" {
                    let (v, i) = self.branch(0, 1, "_coil");
                    let (r, l) = (f.pos("R_coil")?, f.pos("L_coil")?);
                    self.net.state(i, &[(v, 1.0 / l), (i, -r / l)], 0.0, 3);
                    let (up, down) = (f.pos("I_on")?, f.nonneg("I_off")?);
                    if down >= up {
                        return f.fail("the drop-out current must be less than the pull-in current.");
                    }
                    (self.net.flag(&[i], 0.0, move |x, on, _| (x[0].abs() > if on > 0.0 { down } else { up }) as u8 as f64, move |x, push| {
                        push(x[0].abs() - up);
                        push(x[0].abs() - down);
                    }), 2, 0.5)
                } else {
                    (self.at(0), 1, f.v("Threshold")?)
                };
                let ((v1, i1), (v2, i2)) = (self.branch(c, c + 1, "1"), self.branch(c, c + 2, "2"));
                self.gated(v2, i2, s, t, ron, goff, None);
                // The other contact is closed when the first is open.
                let n = self.inner("not", "1");
                self.net.row(&[(n, 1.0), (s, 1.0)]);
                self.net.law(&[v1, i1, n], move |x, p, d| if p == 1 {
                    (d[0], d[1]) = (1.0, -ron);
                    x[0] - ron * x[1]
                } else {
                    (d[0], d[1]) = (-goff, 1.0);
                    x[1] - goff * x[0]
                }).pieces(move |x| (x[2] >= -t) as u32).marks(move |x, push| push(x[2] + t));
            }
            "Fuse" => {
                let (v, i) = self.branch(0, 1, "");
                let (h, d) = (self.inner("heat", "1"), self.inner("square", "1"));
                let (rate, tau) = (f.pos("I_rated")?, f.pos("tau")?);
                self.net.law(&[d, i], move |x, _, g| {
                    (g[0], g[1]) = (1.0, -2.0 * x[1] / (rate * rate));
                    x[0] - (x[1] / rate).powi(2)
                });
                self.net.state(h, &[(d, 1.0 / tau), (h, -1.0 / tau)], 0.0, 4);
                let whole = self.net.flag(&[h], 1.0, |x, on, _| if x[0] >= 1.0 { 0.0 } else { on }, |x, push| push(x[0] - 1.0));
                self.gated(v, i, whole, 0.5, f.pos("R_closed")?, f.nonneg("G_open")?, None);
            }
            "Supercapacitor" => {
                // Three branches of a resistor and a capacitor; the first grows with its voltage.
                let (v, i) = self.branch(0, 1, "");
                let v0 = f.v("v0")?;
                let mut sum = vec![(i, 1.0), (v, -1.0 / f.any("Rdischarge")?)];
                for j in 1..=3 {
                    let (r, c) = (f.pos(&format!("R{j}"))?, f.pos(&format!("C{j}"))?);
                    let (x, b) = (self.inner(&format!("vc{j}"), "V"), self.inner(&format!("i{j}"), "A"));
                    self.net.row(&[(v, 1.0), (x, -1.0), (b, -r)]);
                    let kv = if j == 1 { f.nonneg("Kv")? } else { 0.0 };
                    if kv > 0.0 {
                        let d = self.inner("dv", "V/s");
                        self.net.law(&[d, x, b], move |x, _, g| {
                            let c = c + kv * x[1].max(0.0);
                            (g[0], g[1], g[2]) = (c, if x[1] > 0.0 { kv * x[0] } else { 0.0 }, -1.0);
                            c * x[0] - x[2]
                        });
                        self.net.state(x, &[(d, 1.0)], v0, 3);
                    } else {
                        self.net.state(x, &[(b, 1.0 / c)], v0, 3);
                    }
                    sum.push((b, -1.0));
                }
                self.net.row(&sum);
            }
            "HalfBridge" | "FullBridge" => {
                for j in 0..if k == "HalfBridge" { 1 } else { 2 } {
                    let i = self.leg(self.at(1), self.at(2), self.at(3 + j), 0, 2 * j, (1, 2))?;
                    self.draw(3 + j, i, 1.0);
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
