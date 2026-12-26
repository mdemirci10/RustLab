//! The equations of each physical block.
use super::net::{Net, Src};
use super::units::{unit, Dims};
use super::{Dom, Part};
use crate::value::{err_id, R};
use std::collections::HashMap;

/// A physical block found in a model, with its settings in SI units.
pub struct Found {
    pub path: String,
    pub part: &'static Part,
    pub num: HashMap<String, Vec<f64>>,
    /// Settings that are choices.
    pub text: HashMap<String, String>,
    /// What the unit of each setting measures.
    pub units: HashMap<String, Dims>,
    /// Points its ports are connected to: left ones first, then right ones.
    pub pins: Vec<usize>,
    /// The node that leads a signal in or out.
    pub node: Option<usize>,
}
impl Found {
    pub fn fail<T>(&self, m: &str) -> R<T> {
        err_id("physmod:Block", format!("Error in '{}': {m}", self.path))
    }
    pub fn v(&self, n: &str) -> R<f64> {
        match self.num.get(n).map(|v| v.as_slice()) {
            Some([x]) if x.is_finite() => Ok(*x),
            _ => self.fail(&format!("the parameter '{n}' must be a finite scalar.")),
        }
    }
    pub fn pos(&self, n: &str) -> R<f64> {
        let v = self.v(n)?;
        if v > 0.0 { Ok(v) } else { self.fail(&format!("the parameter '{n}' must be positive.")) }
    }
    pub fn nonneg(&self, n: &str) -> R<f64> {
        let v = self.v(n)?;
        if v >= 0.0 { Ok(v) } else { self.fail(&format!("the parameter '{n}' must not be negative.")) }
    }
    pub fn is(&self, n: &str, v: &str) -> bool {
        self.text.get(n).is_some_and(|x| x == v)
    }
    /// Initial value of a state, and how firmly it is meant.
    fn init(&self, n: &str) -> R<(f64, u8)> {
        let used = !self.is(&format!("{n}_specify"), "off");
        let v = self.v(n)?;
        let rank = match self.text.get(&format!("{n}_priority")).map(|s| s.as_str()) {
            _ if !used => 1,
            Some("None") => 1,
            Some("Low") => 2,
            // A value that was set counts more than the zero everything starts with.
            _ if v == 0.0 => 3,
            _ => 4,
        };
        Ok((if used { v } else { 0.0 }, rank))
    }
}
/// One point where ports meet.
pub struct Point {
    pub var: usize,
    pub dom: Dom,
    /// What flows out of it.
    pub flow: Vec<(usize, f64)>,
    /// The block whose signal it carries.
    pub driver: Option<usize>,
    pub count: usize,
}
pub struct Asm<'a> {
    pub net: &'a mut Net,
    pub points: &'a mut HashMap<usize, Point>,
    pub f: &'a Found,
    /// Inputs of the network so far: the nodes they come from.
    pub ins: &'a mut Vec<usize>,
}
/// How the ports of a block share circuits, for finding ones without a reference.
/// Each entry is a group of ports; `true` marks one that has a fixed point of its own.
pub fn circuits(part: &Part) -> Vec<(Vec<usize>, bool)> {
    let doms: Vec<Dom> = part.left.iter().chain(part.right).map(|p| p.1).collect();
    let all: Vec<usize> = (0..doms.len()).filter(|i| !matches!(doms[*i], Dom::Signal | Dom::Any)).collect();
    match part.kind {
        "IdealTransformer" | "MutualInductor" | "Gyrator" => vec![(vec![0, 1], false), (vec![2, 3], false)],
        "OpAmp" => vec![(vec![0, 1], false), (vec![2], true)],
        "RotationalElectromechanicalConverter" | "TranslationalElectromechanicalConverter" => vec![(vec![0, 1], false), (vec![2, 3], false)],
        "HydroMechanicalConverter" => vec![(vec![0], true), (vec![1, 2], false)],
        "WheelAndAxle" => vec![(vec![0, 1], false)],
        "ElectricalReference" | "TranslationalReference" | "RotationalReference" | "ThermalReference" | "HydraulicReference" | "Mass" | "Inertia" | "ThermalMass" | "HydraulicChamber" | "HydraulicTank" => vec![(all, true)],
        _ if all.is_empty() => vec![],
        _ => vec![(all, false)],
    }
}

const GRAVITY: f64 = 9.81;
pub fn dims(u: &str) -> Dims {
    unit(u).unwrap().dims
}
impl Asm<'_> {
    /// The value at port `k`.
    fn at(&self, k: usize) -> usize {
        self.points[&self.f.pins[k]].var
    }
    fn wired(&self, k: usize) -> bool {
        self.points[&self.f.pins[k]].count > 1
    }
    /// `i` flows into the block at port `k`.
    fn draw(&mut self, k: usize, i: usize, sign: f64) {
        self.points.get_mut(&self.f.pins[k]).unwrap().flow.push((i, sign));
    }
    fn flow(&mut self, k: usize, name: &str) -> usize {
        let d = self.points[&self.f.pins[k]].dom.pair().3;
        let i = self.net.var(name, dims(d));
        self.draw(k, i, 1.0);
        i
    }
    /// Difference between ports `a` and `b`, and the flow from `a` to `b` through the block.
    fn branch(&mut self, a: usize, b: usize, tag: &str) -> (usize, usize) {
        let p = self.points[&self.f.pins[a]].dom.pair();
        let v = self.net.var(&format!("{}{tag}", p.0), dims(p.1));
        self.net.row(&[(v, 1.0), (self.at(a), -1.0), (self.at(b), 1.0)]);
        let i = self.flow(a, &format!("{}{tag}", p.2));
        self.draw(b, i, -1.0);
        (v, i)
    }
    /// Smooth friction with a peak at low speed.
    fn friction(&mut self, q: &str) -> R<()> {
        let (v, f) = self.branch(0, 1, "");
        let (brk, col, visc, vb) = (self.f.nonneg(&format!("brkwy_{q}"))?, self.f.nonneg(&format!("Col_{q}"))?, self.f.nonneg("visc_coef")?, self.f.pos("brkwy_vel")?);
        if brk < col {
            return self.f.fail("the breakaway friction must not be less than the Coulomb friction.");
        }
        let (vs, vc) = (vb * 2f64.sqrt(), vb / 10.0);
        let a = (2.0 * std::f64::consts::E).sqrt() * (brk - col);
        self.net.law(&[v, f], move |x, _, g| {
            let (s, h) = (x[0] / vs, (x[0] / vc).tanh());
            let e = (-s * s).exp();
            g[0] = a * e * (1.0 - 2.0 * s * s) / vs + col * (1.0 - h * h) / vc + visc;
            g[1] = -1.0;
            a * e * s + col * h + visc * x[0] - x[1]
        });
        Ok(())
    }
    fn hard_stop(&mut self, x: &str, vu: &str) -> R<()> {
        let (v, f) = self.branch(0, 1, "");
        let q = self.f;
        let (up, low) = (q.v("upper_bnd")?, q.v("lower_bnd")?);
        if up <= low {
            return q.fail("the upper bound must be greater than the lower bound.");
        }
        let (ku, kl, du, dl) = (q.pos("stiff_up")?, q.pos("stiff_low")?, q.nonneg("D_up")?, q.nonneg("D_low")?);
        let damped = q.is("rebound", "Damped rebound");
        let (x0, rank) = q.init(x)?;
        let s = self.net.var(x, dims(vu));
        self.net.state(s, &[(v, 1.0)], x0, rank);
        self.net.law(&[s, v, f], move |x, _, g| {
            // Seen from the bound that is touched: how deep, how fast, and which way.
            let (d, k, c, w) = if x[0] > up { (x[0] - up, ku, du, 1.0) } else if x[0] < low { (low - x[0], kl, dl, -1.0) } else { (0.0, 0.0, 0.0, 1.0) };
            let c = if damped || x[1] * w > 0.0 { c } else { 0.0 };
            let push = k * d + c * x[1] * w;
            g[2] = -1.0;
            // A stop never pulls.
            if push <= 0.0 {
                return -x[2];
            }
            (g[0], g[1]) = (k, c);
            push * w - x[2]
        }).marks(move |x, push| {
            push(x[0] - up);
            push(x[0] - low);
        });
        Ok(())
    }
    /// The derivatives an incoming signal can offer depend on how it is handled.
    fn input(&mut self) -> R<()> {
        let s = self.at(0);
        let (a, b) = (self.f.v("#factor")?, self.f.v("#offset")?);
        let k = self.ins.len();
        self.ins.push(self.f.node.unwrap());
        let steps = self.f.is("FilteringAndDerivatives", "zero");
        let src = self.net.source(Src::In { k, steps });
        if !self.f.is("FilteringAndDerivatives", "filter") {
            self.net.row_with(&[(s, 1.0)], &[(src, -a)], -b);
            return Ok(());
        }
        let tau = self.f.pos("InputFilterTimeConstant")?;
        let mut from = self.net.var("u", [0; 5]);
        self.net.row_with(&[(from, 1.0)], &[(src, -a)], -b);
        for i in 0..if self.f.is("SimscapeFilterOrder", "2") { 2 } else { 1 } {
            let x = self.net.var(&format!("filter{}", i + 1), [0; 5]);
            self.net.state(x, &[(from, 1.0 / tau), (x, -1.0 / tau)], 0.0, 4);
            from = x;
        }
        self.net.row(&[(s, 1.0), (from, -1.0)]);
        Ok(())
    }
    pub fn add(&mut self) -> R<()> {
        let f = self.f;
        let n = f.part.left.len();
        match f.part.kind {
            "SolverConfiguration" | "PSSimulinkConverter" => {}
            "SimulinkPSConverter" => self.input()?,
            "Resistor" => {
                let (v, i) = self.branch(0, 1, "");
                self.net.row(&[(v, 1.0), (i, -f.nonneg("R")?)]);
            }
            "VariableResistor" => {
                let (v, i) = self.branch(1, 2, "");
                let (s, low) = (self.at(0), f.nonneg("Rmin")?);
                self.net.law(&[v, i, s], move |x, _, g| {
                    (g[0], g[1], g[2]) = (1.0, -x[2].max(low), if x[2] > low { -x[1] } else { 0.0 });
                    x[0] - x[2].max(low) * x[1]
                });
            }
            "Capacitor" => {
                let (v, i) = self.branch(0, 1, "");
                let (c, r, g) = (f.pos("C")?, f.nonneg("r")?, f.nonneg("g")?);
                let (x0, rank) = f.init("vc")?;
                let x = self.net.var("vc", dims("V"));
                self.net.row(&[(v, 1.0), (x, -1.0), (i, -r)]);
                self.net.state(x, &[(i, 1.0 / c), (x, -g / c)], x0, rank);
            }
            "Inductor" => {
                let (v, i) = self.branch(0, 1, "");
                let (l, r, g) = (f.pos("L")?, f.nonneg("r")?, f.nonneg("g")?);
                let (x0, rank) = f.init("i_L")?;
                let x = self.net.var("i_L", dims("A"));
                self.net.row(&[(i, 1.0), (x, -1.0), (v, -g)]);
                self.net.state(x, &[(v, 1.0 / l), (x, -r / l)], x0, rank);
            }
            "IdealTransformer" => {
                let n = f.v("n")?;
                if n == 0.0 {
                    return f.fail("the winding ratio must not be zero.");
                }
                let ((v1, i1), (v2, i2)) = (self.branch(0, 1, "1"), self.branch(2, 3, "2"));
                self.net.row(&[(v1, 1.0), (v2, -n)]);
                self.net.row(&[(i2, 1.0), (i1, n)]);
            }
            "MutualInductor" => {
                let ((v1, i1), (v2, i2)) = (self.branch(0, 1, "1"), self.branch(2, 3, "2"));
                let (l1, l2, k) = (f.pos("L1")?, f.pos("L2")?, f.nonneg("k")?);
                if k >= 1.0 {
                    return f.fail("the coefficient of coupling must be less than 1.");
                }
                let (m, d) = (k * (l1 * l2).sqrt(), l1 * l2 * (1.0 - k * k));
                let ((a, ra), (b, rb)) = (f.init("i1")?, f.init("i2")?);
                self.net.state(i1, &[(v1, l2 / d), (v2, -m / d)], a, ra);
                self.net.state(i2, &[(v2, l1 / d), (v1, -m / d)], b, rb);
            }
            "Gyrator" => {
                let ((v1, i1), (v2, i2)) = (self.branch(0, 1, "1"), self.branch(2, 3, "2"));
                let g = f.v("G")?;
                self.net.row(&[(i1, 1.0), (v2, -g)]);
                self.net.row(&[(i2, 1.0), (v1, g)]);
            }
            "Diode" => {
                let (v, i) = self.branch(0, 1, "");
                let (vf, r, g) = (f.nonneg("Vf")?, f.pos("Ron")?, f.nonneg("Goff")?);
                self.net.law(&[v, i], move |x, on, d| {
                    if on == 1 {
                        (d[0], d[1]) = (-1.0, r);
                        r * (x[1] - g * vf) - (x[0] - vf)
                    } else {
                        (d[0], d[1]) = (-g, 1.0);
                        x[1] - g * x[0]
                    }
                }).pieces(move |x| (x[0] > vf) as u32).marks(move |x, push| push(x[0] - vf));
            }
            "ElectricalSwitch" => {
                let (v, i) = self.branch(1, 2, "");
                let (s, r, g, t) = (self.at(0), f.nonneg("R_closed")?, f.nonneg("G_open")?, f.v("Threshold")?);
                self.net.law(&[v, i, s], move |x, on, d| {
                    if on == 1 {
                        (d[0], d[1]) = (1.0, -r);
                        x[0] - r * x[1]
                    } else {
                        (d[0], d[1]) = (-g, 1.0);
                        x[1] - g * x[0]
                    }
                }).pieces(move |x| (x[2] > t) as u32).marks(move |x, push| push(x[2] - t));
            }
            "OpAmp" => {
                self.net.row(&[(self.at(0), 1.0), (self.at(1), -1.0)]);
                self.flow(2, "i");
            }
            "ElectricalReference" | "TranslationalReference" | "RotationalReference" | "ThermalReference" | "HydraulicReference" => {
                let d = self.points[&f.pins[0]].dom.pair().2;
                self.flow(0, d);
                self.net.row(&[(self.at(0), 1.0)]);
            }
            "DCVoltageSource" => {
                let v = self.branch(0, 1, "").0;
                self.net.row_with(&[(v, 1.0)], &[], -f.v("v0")?);
            }
            "DCCurrentSource" => {
                let i = self.branch(0, 1, "").1;
                self.net.row_with(&[(i, 1.0)], &[], -f.v("i0")?);
            }
            k @ ("ACVoltageSource" | "ACCurrentSource") => {
                let (v, i) = self.branch(0, 1, "");
                let s = self.net.source(Src::Sine { amp: f.v("amp")?, w: std::f64::consts::TAU * f.nonneg("frequency")?, phase: f.v("shift")? });
                self.net.row_with(&[(if k == "ACVoltageSource" { v } else { i }, 1.0)], &[(s, -1.0)], 0.0);
            }
            "ControlledVoltageSource" => {
                let v = self.branch(0, 2, "").0;
                self.net.row(&[(v, 1.0), (self.at(1), -1.0)]);
            }
            "ControlledCurrentSource" | "HydraulicFlowSource" | "ControlledHeatFlowSource" => {
                let i = self.branch(0, 2, "").1;
                self.net.row(&[(i, 1.0), (self.at(1), -1.0)]);
            }
            "ControlledTemperatureSource" => {
                let v = self.branch(0, 2, "").0;
                self.net.row(&[(v, 1.0), (self.at(1), 1.0)]);
            }
            "HydraulicPressureSource" => {
                let v = self.branch(0, 2, "").0;
                self.net.row(&[(v, 1.0), (self.at(1), -1.0)]);
            }
            "HeatFlowSource" => {
                let i = self.branch(0, 1, "").1;
                self.net.row_with(&[(i, 1.0)], &[], -f.v("heat_flow")?);
            }
            "TemperatureSource" => {
                let v = self.branch(0, 1, "").0;
                self.net.row_with(&[(v, 1.0)], &[], f.v("temperature_difference")?);
            }
            "VoltageSensor" | "TemperatureSensor" | "HydraulicPressureSensor" => self.net.row(&[(self.at(1), 1.0), (self.at(0), -1.0), (self.at(2), 1.0)]),
            "CurrentSensor" | "HeatFlowSensor" | "HydraulicFlowSensor" | "IdealForceSensor" | "IdealTorqueSensor" => {
                let (v, i) = self.branch(0, 2, "");
                self.net.row(&[(v, 1.0)]);
                self.net.row(&[(self.at(1), 1.0), (i, -1.0)]);
            }
            "IdealTranslationalMotionSensor" | "IdealRotationalMotionSensor" => {
                let (v, p) = (self.at(1), self.at(2));
                self.net.row(&[(v, 1.0), (self.at(0), -1.0), (self.at(3), 1.0)]);
                if self.wired(2) {
                    let x = self.net.var("x", dims("m"));
                    self.net.state(x, &[(v, 1.0)], f.v("offset")?, 4);
                    self.net.row(&[(p, 1.0), (x, -1.0)]);
                } else {
                    self.net.row(&[(p, 1.0)]);
                }
            }
            k @ ("RotationalElectromechanicalConverter" | "TranslationalElectromechanicalConverter") => {
                let c = f.v("K")?;
                if c == 0.0 {
                    return f.fail("the constant of proportionality must not be zero.");
                }
                let ((v, i), (w, t)) = (self.branch(0, 1, if k.starts_with('T') { "_e" } else { "" }), self.branch(3, 2, ""));
                self.net.row(&[(v, 1.0), (w, -c)]);
                self.net.row(&[(t, 1.0), (i, c)]);
            }
            k @ ("Mass" | "Inertia") => {
                let (n, name) = if k == "Mass" { ("mass", "v") } else { ("inertia", "w") };
                let (x0, rank) = f.init(name)?;
                let x = self.net.var(name, dims(if k == "Mass" { "m/s" } else { "rad/s" }));
                let i = self.flow(0, if k == "Mass" { "f" } else { "t" });
                self.net.row(&[(x, 1.0), (self.at(0), -1.0)]);
                self.net.state(x, &[(i, 1.0 / f.pos(n)?)], x0, rank);
            }
            k @ ("TranslationalSpring" | "RotationalSpring") => {
                let (v, i) = self.branch(0, 1, "");
                let name = if k == "TranslationalSpring" { "x" } else { "phi" };
                let (x0, rank) = f.init(name)?;
                let x = self.net.var(name, dims(if name == "x" { "m" } else { "rad" }));
                self.net.row(&[(i, 1.0), (x, -f.pos("spr_rate")?)]);
                self.net.state(x, &[(v, 1.0)], x0, rank);
            }
            "TranslationalDamper" | "RotationalDamper" => {
                let (v, i) = self.branch(0, 1, "");
                self.net.row(&[(i, 1.0), (v, -f.nonneg("D")?)]);
            }
            "TranslationalFriction" => self.friction("frc")?,
            "RotationalFriction" => self.friction("trq")?,
            "TranslationalHardStop" => self.hard_stop("x", "m")?,
            "RotationalHardStop" => self.hard_stop("phi", "rad")?,
            "IdealForceSource" | "IdealTorqueSource" => {
                // The flow through the source runs from R to C, against the push.
                let i = self.branch(2, 0, "").1;
                self.net.row(&[(i, 1.0), (self.at(1), 1.0)]);
            }
            "IdealTranslationalVelocitySource" | "IdealAngularVelocitySource" => {
                let v = self.branch(2, 0, "").0;
                self.net.row(&[(v, 1.0), (self.at(1), -1.0)]);
            }
            "GearBox" => {
                let r = f.v("ratio")?;
                if r == 0.0 {
                    return f.fail("the gear ratio must not be zero.");
                }
                let (a, b) = (self.flow(0, "t_S"), self.flow(1, "t_O"));
                self.net.row(&[(self.at(0), 1.0), (self.at(1), -r)]);
                self.net.row(&[(b, 1.0), (a, r)]);
            }
            "Lever" => {
                let (a, b) = (f.pos("AC")?, f.pos("BC")?);
                let (ka, kb) = (b / (a + b), a / (a + b));
                let (c, p, q) = (self.flow(0, "f_C"), self.flow(1, "f_A"), self.flow(2, "f_B"));
                self.net.row(&[(self.at(0), 1.0), (self.at(1), -ka), (self.at(2), -kb)]);
                self.net.row(&[(p, 1.0), (c, ka)]);
                self.net.row(&[(q, 1.0), (c, kb)]);
            }
            "WheelAndAxle" => {
                let r = f.pos("radius")? * if f.is("orientation", "Drives in negative direction") { -1.0 } else { 1.0 };
                let (t, p) = (self.flow(0, "t"), self.flow(1, "f"));
                self.net.row(&[(self.at(1), 1.0), (self.at(0), -r)]);
                self.net.row(&[(t, 1.0), (p, r)]);
            }
            "ThermalMass" => {
                let (x0, rank) = f.init("T")?;
                let x = self.net.var("T", dims("K"));
                let q = self.flow(0, "Q");
                self.net.row(&[(x, 1.0), (self.at(0), -1.0)]);
                self.net.state(x, &[(q, 1.0 / (f.pos("mass")? * f.pos("sp_heat")?))], x0, rank);
            }
            "ConductiveHeatTransfer" => {
                let (v, i) = self.branch(0, 1, "");
                self.net.row(&[(i, 1.0), (v, -f.nonneg("th_cond")? * f.nonneg("area")? / f.pos("thickness")?)]);
            }
            "ConvectiveHeatTransfer" => {
                let (v, i) = self.branch(0, 1, "");
                self.net.row(&[(i, 1.0), (v, -f.nonneg("heat_tr_coeff")? * f.nonneg("area")?)]);
            }
            "RadiativeHeatTransfer" => {
                let i = self.branch(0, 1, "").1;
                let k = f.nonneg("rad_tr_coeff")? * f.nonneg("area")?;
                self.net.law(&[self.points[&f.pins[0]].var, self.points[&f.pins[1]].var, i], move |x, _, g| {
                    (g[0], g[1], g[2]) = (-4.0 * k * x[0].powi(3), 4.0 * k * x[1].powi(3), 1.0);
                    x[2] - k * (x[0].powi(4) - x[1].powi(4))
                });
            }
            "LinearHydraulicResistance" => {
                let (v, i) = self.branch(0, 1, "");
                self.net.row(&[(v, 1.0), (i, -f.nonneg("resistance")?)]);
            }
            "HydraulicOrifice" => {
                let (v, i) = self.branch(0, 1, "");
                let k = f.pos("C_d")? * f.nonneg("area")? * (2.0 / f.pos("density")?).sqrt();
                let cr = f.pos("p_cr")?;
                self.net.law(&[v, i], move |x, _, g| {
                    let s = x[0] * x[0] + cr * cr;
                    let q = s.powf(-0.25);
                    (g[0], g[1]) = (-k * q * (1.0 - 0.5 * x[0] * x[0] / s), 1.0);
                    x[1] - k * x[0] * q
                });
            }
            "HydraulicChamber" => {
                let (x0, rank) = f.init("p")?;
                let x = self.net.var("p", dims("Pa"));
                let q = self.flow(0, "q");
                self.net.row(&[(x, 1.0), (self.at(0), -1.0)]);
                self.net.state(x, &[(q, f.pos("bulk")? / f.pos("volume")?)], x0, rank);
            }
            "HydraulicTank" => {
                let (x0, rank) = f.init("level")?;
                let x = self.net.var("level", dims("m"));
                let q = self.flow(0, "q");
                self.net.row(&[(self.at(0), 1.0), (x, -f.pos("density")? * GRAVITY)]);
                self.net.state(x, &[(q, 1.0 / f.pos("tank_area")?)], x0, rank);
            }
            "HydroMechanicalConverter" => {
                let a = f.pos("area")? * if f.is("or", "Acts in negative direction") { -1.0 } else { 1.0 };
                let q = self.flow(0, "q");
                let (v, i) = self.branch(2, 1, "");
                self.net.row(&[(q, 1.0), (v, -a)]);
                self.net.row(&[(i, 1.0), (self.at(0), a)]);
            }
            "PSConstant" => self.net.row_with(&[(self.at(n), 1.0)], &[], -f.v("constant")?),
            "PSGain" => self.net.row(&[(self.at(1), 1.0), (self.at(0), -f.v("gain")?)]),
            "PSAdd" => self.net.row(&[(self.at(2), 1.0), (self.at(0), -1.0), (self.at(1), -1.0)]),
            "PSSubtract" => self.net.row(&[(self.at(2), 1.0), (self.at(0), -1.0), (self.at(1), 1.0)]),
            "PSProduct" => {
                self.net.law(&[self.points[&f.pins[0]].var, self.points[&f.pins[1]].var, self.points[&f.pins[2]].var], |x, _, g| {
                    (g[0], g[1], g[2]) = (-x[1], -x[0], 1.0);
                    x[2] - x[0] * x[1]
                });
            }
            "PSDivide" => {
                self.net.law(&[self.points[&f.pins[0]].var, self.points[&f.pins[1]].var, self.points[&f.pins[2]].var], |x, _, g| {
                    (g[0], g[1], g[2]) = (-1.0 / x[1], x[0] / (x[1] * x[1]), 1.0);
                    x[2] - x[0] / x[1]
                });
            }
            "PSSaturation" => {
                let (lo, hi) = (f.v("lower_limit")?, f.v("upper_limit")?);
                if lo > hi {
                    return f.fail("the lower limit must not exceed the upper limit.");
                }
                self.net.law(&[self.points[&f.pins[0]].var, self.points[&f.pins[1]].var], move |x, p, g| {
                    (g[0], g[1]) = (if p == 1 { -1.0 } else { 0.0 }, 1.0);
                    x[1] - match p {
                        0 => lo,
                        1 => x[0],
                        _ => hi,
                    }
                }).pieces(move |x| (x[0] > lo) as u32 + (x[0] > hi) as u32).marks(move |x, push| {
                    push(x[0] - lo);
                    push(x[0] - hi);
                });
            }
            "PSLookup" => {
                let (x, y) = (f.num["x"].clone(), f.num["f"].clone());
                if x.len() != y.len() || x.len() < 2 || x.windows(2).any(|w| !(w[1] > w[0])) || y.iter().any(|v| !v.is_finite()) {
                    return f.fail("the input vector must increase and match the table of outputs.");
                }
                let far = f.is("extrap_method", "Linear");
                self.net.law(&[self.points[&f.pins[0]].var, self.points[&f.pins[1]].var], move |u, _, g| {
                    let i = x.partition_point(|v| *v <= u[0]).clamp(1, x.len() - 1);
                    let k = (y[i] - y[i - 1]) / (x[i] - x[i - 1]);
                    let c = if far { u[0] } else { u[0].clamp(x[0], x[x.len() - 1]) };
                    (g[0], g[1]) = (if c == u[0] { -k } else { 0.0 }, 1.0);
                    u[1] - (y[i - 1] + k * (c - x[i - 1]))
                });
            }
            "PSIntegrator" => {
                let x = self.net.var("x", [0; 5]);
                self.net.state(x, &[(self.points[&f.pins[0]].var, 1.0)], f.v("x0")?, 4);
                self.net.row(&[(self.at(1), 1.0), (x, -1.0)]);
            }
            k => return f.fail(&format!("blocks of type '{k}' are not supported.")),
        }
        Ok(())
    }
}
