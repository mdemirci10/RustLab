//! Magnetic circuits, gas and isothermal liquid.
use super::parts::{Asm, Found};
use crate::value::R;

const MU0: f64 = 1.25663706212e-6;

/// What flows in a network, from its properties block or ordinary air and water.
#[derive(Clone, Copy)]
pub struct Fluid {
    /// Gas constant and heat capacity at constant pressure.
    pub r: f64,
    pub cp: f64,
    pub rho: f64,
    pub bulk: f64,
    /// Kinematic viscosity of the liquid.
    pub nu: f64,
}
impl Fluid {
    pub fn of(found: &[Found]) -> R<Fluid> {
        let mut o = Fluid { r: 287.05, cp: 1005.0, rho: 998.2, bulk: 2.1791e9, nu: 1.0034e-6 };
        for kind in ["GasProperties", "LiquidProperties"] {
            let mut all = found.iter().filter(|f| f.part.kind == kind);
            let Some(f) = all.next() else { continue };
            if let Some(g) = all.next() {
                return g.fail(&format!("the network already has the properties of '{}'. Use one such block for each network.", f.path));
            }
            if kind == "GasProperties" {
                (o.r, o.cp) = (f.pos("R")?, f.pos("cp")?);
                if o.cp <= o.r {
                    return f.fail("the specific heat at constant pressure must be greater than the gas constant.");
                }
            } else {
                (o.rho, o.bulk, o.nu) = (f.pos("rho")?, f.pos("bulk")?, f.pos("nu")?);
            }
        }
        Ok(o)
    }
    fn gamma(&self) -> f64 {
        self.cp / (self.cp - self.r)
    }
}
/// Flow function of a nozzle and its slope, by the ratio of the pressures behind and before it.
fn nozzle(q: f64, y: f64, lam: f64) -> (f64, f64) {
    let crit = (2.0 / (y + 1.0)).powf(y / (y - 1.0));
    let c = 2.0 * y / (y - 1.0);
    let h = |q: f64| {
        let s = (c * (q.powf(2.0 / y) - q.powf((y + 1.0) / y))).sqrt();
        (s, c * (2.0 / y * q.powf(2.0 / y - 1.0) - (y + 1.0) / y * q.powf(1.0 / y)) / (2.0 * s))
    };
    if q <= crit {
        (h(crit).0, 0.0)
    } else if q >= lam {
        // Nearly equal pressures: flow in proportion to the difference, not with an endless slope.
        let k = h(lam).0 / (1.0 - lam);
        (k * (1.0 - q), -k)
    } else {
        h(q)
    }
}
/// Darcy friction factor times the Reynolds number, for smooth joins between the regimes.
fn drag(re: f64, rough: f64) -> f64 {
    let turbulent = |re: f64| re / (-1.8 * (6.9 / re + (rough / 3.7).powf(1.11)).log10()).powi(2);
    if re <= 2000.0 {
        64.0
    } else if re >= 4000.0 {
        turbulent(re)
    } else {
        let t = (re - 2000.0) / 2000.0;
        let w = t * t * (3.0 - 2.0 * t);
        64.0 * (1.0 - w) + turbulent(re) * w
    }
}
impl Asm<'_> {
    /// Pressure and temperature, or mass and energy flow, of a gas port.
    fn gas(&mut self, k: usize, tag: &str) -> (usize, usize) {
        let (m, e) = (self.inner(&format!("mdot_{tag}"), "kg/s"), self.inner(&format!("Phi_{tag}"), "W"));
        self.draw_el(k, 0, m, 1.0);
        self.draw_el(k, 1, e, 1.0);
        (m, e)
    }
    /// Gas passes from port `a` to `b` and keeps its energy: gives the mass flow.
    fn pass(&mut self, a: usize, b: usize) -> usize {
        let (m, e) = self.gas(a, "A");
        self.draw_el(b, 0, m, -1.0);
        self.draw_el(b, 1, e, -1.0);
        let cp = self.fluid.cp;
        // It carries the temperature it comes with. A little exchange defines temperatures without flow.
        let g0 = 1e-7 * cp;
        self.net.law(&[e, m, self.el(a, 1), self.el(b, 1)], move |x, _, g| {
            let t = if x[1] >= 0.0 { x[2] } else { x[3] };
            let c = cp * x[1];
            (g[0], g[1], g[2], g[3]) = (1.0, -cp * t, -c.max(0.0) - g0, -c.min(0.0) + g0);
            x[0] - c * t - g0 * (x[2] - x[3])
        });
        m
    }
    /// The narrow place of a gas line, its area a number or a signal.
    fn throat(&mut self, a: usize, b: usize, area: Result<usize, f64>) -> R<()> {
        let (cd, lam) = (self.f.pos("Cd")?, self.f.pos("B_lam")?);
        if lam >= 1.0 || lam <= 0.6 {
            return self.f.fail("the pressure ratio of laminar flow must be between 0.6 and 1.");
        }
        let low = if area.is_ok() { self.f.pos("min_area")? } else { 0.0 };
        let (y, r, m) = (self.fluid.gamma(), self.fluid.r, self.pass(a, b));
        let mut v = vec![m, self.el(a, 0), self.el(b, 0), self.el(a, 1), self.el(b, 1)];
        v.extend(area.ok());
        self.net.law(&v, move |x, _, g| {
            let s = match area {
                Ok(_) => x[5].max(low),
                Err(s) => s,
            };
            // Seen from the side with the higher pressure.
            let (w, i, o, t) = if x[1] >= x[2] { (1.0, 1, 2, 3) } else { (-1.0, 2, 1, 4) };
            if !(x[i] > 0.0 && x[t] > 0.0) {
                return f64::NAN;
            }
            let q = (x[o] / x[i]).max(0.0);
            let (h, dh) = nozzle(q, y, lam);
            let k = w * cd / (r * x[t]).sqrt();
            g.fill(0.0);
            g[0] = 1.0;
            g[i] = -k * s * (h - dh * q);
            g[o] = -k * s * dh;
            g[t] = k * s * x[i] * h / (2.0 * x[t]);
            if x.len() > 5 && x[5] > low {
                g[5] = -k * x[i] * h;
            }
            x[0] - k * s * x[i] * h
        });
        Ok(())
    }
    /// Gas in a volume that a piston may change: `x` is its travel, `v` its speed.
    fn chamber(&mut self, vol: f64, area: f64, piston: Option<(usize, usize)>) -> R<()> {
        let f = self.f;
        let ((m, e), q) = (self.gas(0, "A"), self.flow(1, "Q"));
        let (p, t) = (self.inner("p", "Pa"), self.inner("T", "K"));
        self.net.row(&[(p, 1.0), (self.el(0, 0), -1.0)]);
        self.net.row(&[(t, 1.0), (self.el(0, 1), -1.0)]);
        self.net.row(&[(t, 1.0), (self.at(1), -1.0)]);
        let (r, y) = (self.fluid.r, self.fluid.gamma());
        let dp = self.inner("dp", "Pa/s");
        let dt = self.inner("dT", "K/s");
        // dp*V = (y - 1)*(heat) - y*p*dV, and T = p*V/(m*R)
        let mut a = vec![dp, e, q];
        let mut b = vec![dt, dp, p, t, m];
        if let Some((x, v)) = piston {
            a.extend([p, x, v]);
            b.extend([x, v]);
        }
        let low = 1e-3 * vol;
        self.net.law(&a, move |z, _, g| {
            (g[1], g[2]) = (-(y - 1.0), -(y - 1.0));
            let heat = (y - 1.0) * (z[1] + z[2]);
            if z.len() == 3 {
                g[0] = vol;
                return z[0] * vol - heat;
            }
            let w = (vol + area * z[4]).max(low);
            (g[0], g[3], g[4], g[5]) = (w, y * area * z[5], area * z[0], y * z[3] * area);
            z[0] * w - heat + y * z[3] * area * z[5]
        });
        self.net.law(&b, move |z, _, g| {
            let (w, dv) = if z.len() > 5 { ((vol + area * z[5]).max(low), area * z[6]) } else { (vol, 0.0) };
            let (p, t) = (z[2], z[3]);
            if !(p > 0.0 && t > 0.0) {
                return f64::NAN;
            }
            let k = z[1] / p + dv / w - r * t * z[4] / (p * w);
            g[0] = 1.0;
            g[1] = -t / p;
            g[2] = t * (z[1] / p - r * t * z[4] / (p * w)) / p;
            g[3] = -k + r * t * z[4] / (p * w);
            g[4] = r * t * t / (p * w);
            if z.len() > 5 {
                g[5] = t * area * (dv / w - r * t * z[4] / (p * w)) / w;
                g[6] = -t * area / w;
            }
            z[0] - t * k
        });
        self.net.state(p, &[(dp, 1.0)], f.pos("p0")?, 4);
        self.net.state(t, &[(dt, 1.0)], f.pos("T0")?, 4);
        Ok(())
    }
    /// Turbulent flow through a narrow place, which turns gently around zero.
    fn squeeze(&mut self, area: Result<usize, f64>) -> R<()> {
        let f = self.f;
        let (a, b) = if area.is_ok() { (1, 2) } else { (0, 1) };
        let (v, m) = self.branch(a, b, "");
        let (k, cr) = (f.pos("Cd")? * (2.0 * self.fluid.rho).sqrt(), f.pos("p_cr")?);
        let low = if area.is_ok() { f.pos("min_area")? } else { 0.0 };
        let mut z = vec![v, m];
        z.extend(area.ok());
        self.net.law(&z, move |x, _, g| {
            let s = match area {
                Ok(_) => x[2].max(low),
                Err(s) => s,
            };
            let w = x[0] * x[0] + cr * cr;
            let q = w.powf(-0.25);
            (g[0], g[1]) = (-k * s * q * (1.0 - 0.5 * x[0] * x[0] / w), 1.0);
            if x.len() > 2 {
                g[2] = if x[2] > low { -k * x[0] * q } else { 0.0 };
            }
            x[1] - k * s * x[0] * q
        });
        Ok(())
    }
    /// Which way a piston moves when its chamber grows.
    fn way(&self) -> f64 {
        if self.f.is("orientation", "Negative") { -1.0 } else { 1.0 }
    }
    /// The blocks of this file. False if `k` is none of them.
    pub fn fluids(&mut self, k: &str) -> R<bool> {
        let f = self.f;
        match k {
            // Magnetic circuits: a drop of magnetomotive force drives a flux.
            "MagneticReference" | "AbsoluteReferenceIL" => {
                self.flow(0, "flow");
                self.net.row(&[(self.at(0), 1.0)]);
            }
            "Reluctance" | "FundamentalReluctance" => {
                let (v, i) = self.branch(0, 1, "");
                let r = if k == "Reluctance" { f.pos("g")? / (MU0 * f.pos("mu_r")? * f.pos("area")?) } else { f.pos("reluctance")? };
                self.net.row(&[(v, 1.0), (i, -r)]);
            }
            "VariableReluctance" => {
                let (v, i) = self.branch(1, 2, "");
                let (c, low, s) = (1.0 / (MU0 * f.pos("mu_r")? * f.pos("area")?), f.pos("g_min")?, self.at(0));
                self.net.law(&[v, i, s], move |x, _, g| {
                    let r = c * x[2].max(low);
                    (g[0], g[1], g[2]) = (1.0, -r, if x[2] > low { -c * x[1] } else { 0.0 });
                    x[0] - r * x[1]
                });
            }
            "SaturatingReluctance" => {
                // B = Bsat*tanh(mu*H/Bsat) + mu0*H
                let (v, i) = self.branch(0, 1, "");
                let (l, a, mu, bs) = (f.pos("g")?, f.pos("area")?, MU0 * f.pos("mu_r")?, f.pos("Bsat")?);
                self.net.law(&[v, i], move |x, _, g| {
                    let h = x[0] / l;
                    let t = (mu * h / bs).tanh();
                    (g[0], g[1]) = (-a * (mu * (1.0 - t * t) + MU0) / l, 1.0);
                    x[1] - a * (bs * t + MU0 * h)
                });
            }
            "MMFSource" | "FluxSource" => {
                let (v, i) = self.branch(0, 1, "");
                // A source pushes flux out of N.
                if k == "MMFSource" { self.net.row_with(&[(v, 1.0)], &[], -f.v("mmf")?) } else { self.net.row_with(&[(i, 1.0)], &[], f.v("flux")?) }
            }
            "ControlledMMFSource" | "ControlledFluxSource" => {
                let (v, i) = self.branch(0, 2, "");
                if k == "ControlledMMFSource" { self.net.row(&[(v, 1.0), (self.at(1), -1.0)]) } else { self.net.row(&[(i, 1.0), (self.at(1), 1.0)]) }
            }
            "MMFSensor" | "PressureSensorIL" => self.net.row(&[(self.at(1), 1.0), (self.at(0), -1.0), (self.at(2), 1.0)]),
            "FluxSensor" | "FlowSensorIL" => {
                let (v, i) = self.branch(0, 2, "");
                self.net.row(&[(v, 1.0)]);
                self.net.row(&[(self.at(1), 1.0), (i, -1.0)]);
            }
            "ElectromagneticConverter" => {
                // mmf = N*i, v = N*dPhi/dt, with the flux leaving at N
                let ((v, i), (m, p)) = (self.branch(0, 1, "_e"), self.branch(2, 3, ""));
                let n = f.pos("N")? * if f.is("winding", "Right-hand") { 1.0 } else { -1.0 };
                // Some current passes by the winding, so that a current source may drive it.
                self.net.row(&[(m, 1.0), (i, -n), (v, n * f.nonneg("g")?)]);
                let x = self.inner("flux", "Wb");
                self.net.row(&[(x, 1.0), (p, 1.0)]);
                self.net.state(x, &[(v, 1.0 / n)], f.v("flux0")?, 4);
            }
            "ReluctanceForceActuator" => {
                let ((v, i), (w, t)) = (self.branch(0, 1, ""), self.branch(3, 2, "_m"));
                let (c, low) = (1.0 / (MU0 * f.pos("mu_r")? * f.pos("area")?), f.pos("g_min")?);
                let g0 = f.pos("g0")?;
                if g0 < low {
                    return f.fail("the initial air gap must not be less than the smallest one.");
                }
                let x = self.inner("gap", "m");
                self.net.state(x, &[(w, 1.0)], g0, 4);
                self.net.law(&[v, i, x], move |x, _, g| {
                    let r = c * x[2].max(low);
                    (g[0], g[1], g[2]) = (1.0, -r, if x[2] > low { -c * x[1] } else { 0.0 });
                    x[0] - r * x[1]
                }).marks(move |x, push| push(x[2] - low));
                // The gap closes itself: R is pulled towards C.
                self.net.law(&[t, i], move |x, _, g| {
                    (g[0], g[1]) = (1.0, -c * x[1]);
                    x[0] - 0.5 * c * x[1] * x[1]
                });
            }
            // Gas: an ideal gas with a constant heat capacity.
            "GasProperties" | "LiquidProperties" => {}
            "AbsoluteReferenceG" | "ReservoirG" => {
                let (p, t) = if k == "ReservoirG" { (f.pos("p")?, f.pos("T")?) } else { (0.0, 0.0) };
                self.gas(0, "A");
                self.net.row_with(&[(self.el(0, 0), 1.0)], &[], -p);
                self.net.row_with(&[(self.el(0, 1), 1.0)], &[], -t);
            }
            "ChamberG" => self.chamber(f.pos("volume")?, 0.0, None)?,
            "TranslationalConverterG" => {
                // Ports A and H on the left, C and R on the right.
                let (v, i) = self.branch(3, 2, "");
                let (s, w) = (f.pos("area")?, self.way());
                let x = self.inner("x", "m");
                self.net.state(x, &[(v, w)], f.v("x0")?, 4);
                let u = self.inner("speed", "m/s");
                self.net.row(&[(u, 1.0), (v, -w)]);
                self.chamber(f.pos("dead_volume")?, s, Some((x, u)))?;
                // The pressure pushes R away from C.
                self.net.row_with(&[(i, 1.0), (self.el(0, 0), w * s)], &[], -w * s * f.nonneg("p_env")?);
            }
            "RestrictionG" => self.throat(0, 1, Err(f.pos("area")?))?,
            "VariableRestrictionG" => self.throat(1, 2, Ok(self.at(0)))?,
            "FlowResistanceG" => {
                let m = self.pass(0, 1);
                self.net.row(&[(m, f.pos("dp_nom")? / f.pos("mdot_nom")?), (self.el(0, 0), -1.0), (self.el(1, 0), 1.0)]);
            }
            "FlowSourceG" | "ControlledFlowSourceG" => {
                let s = k == "ControlledFlowSourceG";
                let m = self.pass(if s { 1 } else { 0 }, if s { 2 } else { 1 });
                if s { self.net.row(&[(m, 1.0), (self.at(0), -1.0)]) } else { self.net.row_with(&[(m, 1.0)], &[], -f.v("mdot")?) }
            }
            "PressureSourceG" | "ControlledPressureSourceG" => {
                let s = k == "ControlledPressureSourceG";
                let (a, b) = if s { (1, 2) } else { (0, 1) };
                self.pass(a, b);
                let d = [(self.el(b, 0), 1.0), (self.el(a, 0), -1.0)];
                if s { self.net.row(&[d[0], d[1], (self.at(0), -1.0)]) } else { self.net.row_with(&d, &[], -f.v("dp")?) }
            }
            "PressureTemperatureSensorG" => {
                self.net.row(&[(self.at(1), 1.0), (self.el(0, 0), -1.0), (self.el(3, 0), 1.0)]);
                self.net.row(&[(self.at(2), 1.0), (self.el(0, 1), -1.0), (self.el(3, 1), 1.0)]);
            }
            "FlowSensorG" => {
                let (m, e) = self.gas(0, "A");
                self.draw_el(3, 0, m, -1.0);
                self.draw_el(3, 1, e, -1.0);
                (0..2).for_each(|j| self.net.row(&[(self.el(0, j), 1.0), (self.el(3, j), -1.0)]));
                self.net.row(&[(self.at(1), 1.0), (m, -1.0)]);
                self.net.row(&[(self.at(2), 1.0), (e, -1.0)]);
            }
            // Isothermal liquid.
            "ReservoirIL" => {
                self.flow(0, "mdot");
                self.net.row_with(&[(self.at(0), 1.0)], &[], -f.nonneg("p")?);
            }
            "ChamberIL" => {
                let (x, m) = (self.inner("p", "Pa"), self.flow(0, "mdot"));
                self.net.row(&[(x, 1.0), (self.at(0), -1.0)]);
                self.net.state(x, &[(m, self.fluid.bulk / (self.fluid.rho * f.pos("volume")?))], f.v("p0")?, 4);
            }
            "TankIL" => {
                let (x, m) = (self.inner("level", "m"), self.flow(0, "mdot"));
                self.net.row_with(&[(self.at(0), 1.0), (x, -self.fluid.rho * 9.81)], &[], -f.nonneg("p_top")?);
                self.net.state(x, &[(m, 1.0 / (self.fluid.rho * f.pos("area")?))], f.nonneg("level0")?, 4);
            }
            "RestrictionIL" => self.squeeze(Err(f.pos("area")?))?,
            "OrificeIL" => self.squeeze(Ok(self.at(0)))?,
            "FlowResistanceIL" => {
                let (v, m) = self.branch(0, 1, "");
                self.net.row(&[(v, 1.0), (m, -f.pos("dp_nom")? / f.pos("mdot_nom")?)]);
            }
            "PipeIL" => {
                let (v, m) = self.branch(0, 1, "");
                let (l, d, rough) = (f.pos("length")? + f.nonneg("length_add")?, f.pos("Dh")?, f.nonneg("roughness")? / f.pos("Dh")?);
                let s = std::f64::consts::PI * d * d / 4.0;
                let (nu, rho) = (self.fluid.nu, self.fluid.rho);
                // The drop is f*L/D*rho*w^2/2, and f*Re is smooth through zero.
                let (kr, kp) = (d / (rho * s * nu), l * nu / (2.0 * d * d * s));
                let loss = self.inner("dp_friction", "Pa");
                self.net.law(&[loss, m], move |x, _, g| {
                    let re = x[1].abs() * kr;
                    let (a, h) = (drag(re, rough), 1e-4 * re.max(1.0));
                    let slope = (drag(re + h, rough) - drag((re - h).max(0.0), rough)) / (re + h - (re - h).max(0.0));
                    (g[0], g[1]) = (1.0, -kp * (a + slope * re));
                    x[0] - kp * a * x[1]
                });
                let up = rho * 9.81 * f.v("rise")?;
                if f.is("inertia", "on") {
                    let k = s / f.pos("length")?;
                    let one = self.inner("push", "Pa");
                    self.net.row_with(&[(one, 1.0), (v, -1.0), (loss, 1.0)], &[], up);
                    self.net.state(m, &[(one, k)], f.v("mdot0")?, 3);
                } else {
                    self.net.row_with(&[(v, 1.0), (loss, -1.0)], &[], -up);
                }
            }
            "FlowSourceIL" => {
                let m = self.branch(0, 1, "").1;
                self.net.row_with(&[(m, 1.0)], &[], -f.v("mdot")?);
            }
            "PressureSourceIL" => {
                let v = self.branch(1, 0, "").0;
                self.net.row_with(&[(v, 1.0)], &[], -f.v("dp")?);
            }
            "ControlledFlowSourceIL" => {
                let m = self.branch(1, 2, "").1;
                self.net.row(&[(m, 1.0), (self.at(0), -1.0)]);
            }
            "ControlledPressureSourceIL" => {
                let v = self.branch(2, 1, "").0;
                self.net.row(&[(v, 1.0), (self.at(0), -1.0)]);
            }
            "PumpIL" => {
                // m = rho*D*w, and the torque that drives it is D*(pB - pA)
                let ((v, m), (w, t)) = (self.branch(0, 1, ""), self.branch(2, 3, "_s"));
                let d = f.pos("D")? / std::f64::consts::TAU;
                self.net.row(&[(m, 1.0), (w, -self.fluid.rho * d)]);
                self.net.row(&[(t, 1.0), (v, d)]);
            }
            "TranslationalConverterIL" => {
                let (m, (v, i)) = (self.flow(0, "mdot"), self.branch(2, 1, ""));
                let a = f.pos("area")? * self.way();
                self.net.row(&[(m, 1.0), (v, -a * self.fluid.rho)]);
                self.net.row_with(&[(i, 1.0), (self.at(0), a)], &[], -a * f.nonneg("p_env")?);
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
