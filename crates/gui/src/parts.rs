//! Pictures of physical blocks, and the colours of what flows between them.
use super::*;
use rustlab_core::sim::phys::part;
use rustlab_core::sim::Dom;

pub fn tint(d: Dom, dark: bool, plain: Color32) -> Color32 {
    let c = |a: (u8, u8, u8), b: (u8, u8, u8)| {
        let v = if dark { b } else { a };
        Color32::from_rgb(v.0, v.1, v.2)
    };
    match d {
        Dom::Electrical => c((30, 90, 200), (110, 165, 255)),
        Dom::Translational => c((25, 125, 60), (95, 205, 130)),
        Dom::Rotational => c((110, 125, 10), (190, 210, 80)),
        Dom::Thermal => c((200, 85, 15), (255, 150, 85)),
        Dom::Hydraulic => c((10, 135, 150), (75, 205, 220)),
        Dom::Signal => c((125, 75, 160), (200, 155, 235)),
        Dom::Three => c((70, 60, 190), (155, 145, 255)),
        Dom::Magnetic => c((165, 40, 110), (240, 125, 185)),
        Dom::Gas => c((120, 100, 70), (210, 185, 145)),
        Dom::Liquid => c((20, 115, 175), (95, 185, 240)),
        Dom::Link => c((150, 60, 150), (225, 140, 225)),
        Dom::Frame => c((90, 90, 95), (185, 185, 190)),
        Dom::Any => plain,
    }
}
type P = (f32, f32);
impl Ink<'_> {
    fn thin(&self) -> Stroke {
        Stroke::new((1.2 * self.k).max(0.8), self.line)
    }
    fn path(&self, v: &[P]) {
        self.p.add(Shape::line(v.iter().map(|q| self.at(q.0, q.1)).collect(), self.thin()));
    }
    /// A circle that stays round whatever the shape of the block; `r` in points.
    fn ring(&self, c: P, r: f32) {
        self.p.circle(self.at(c.0, c.1), r * self.k, self.paper, self.thin());
    }
    fn dot(&self, c: P) {
        self.p.circle_filled(self.at(c.0, c.1), 1.7 * self.k, self.line);
    }
    fn word(&self, c: P, s: &str, size: f32) {
        self.p.text(self.at(c.0, c.1), Align2::CENTER_CENTER, s, FontId::proportional(size * self.k), self.line);
    }
    fn tip(&self, a: P, b: P) {
        let (a, b) = (self.at(a.0, a.1), self.at(b.0, b.1));
        let d = (b - a).normalized() * 3.5 * self.k;
        let n = vec2(-d.y, d.x) * 0.6;
        self.p.line_segment([a, b], self.thin());
        self.p.add(Shape::convex_polygon(vec![b, b - d + n, b - d - n], self.line, Stroke::NONE));
    }
    /// Half turns of a wire from `a` to `b` along a level or upright line, bulging by `h`.
    fn coil(&self, a: P, b: P, n: usize, h: P) {
        let v: Vec<P> = (0..=n * 8).map(|i| {
            let t = i as f32 / (n * 8) as f32;
            let s = (t * n as f32 * std::f32::consts::PI).sin().abs();
            (a.0 + (b.0 - a.0) * t + h.0 * s, a.1 + (b.1 - a.1) * t + h.1 * s)
        }).collect();
        self.path(&v);
    }
    /// Short slanted strokes under a line: something that does not move.
    fn hatch(&self, a: f32, b: f32, y: f32, d: f32) {
        self.path(&[(a, y), (b, y)]);
        for i in 0..5 {
            let x = a + (b - a) * (i as f32 + 0.6) / 5.0;
            self.path(&[(x, y), (x - 0.09, y + d)]);
        }
    }
}

/// False if `b` is not a physical block.
pub(super) fn picture(d: &Ink, b: &Block) -> bool {
    let Some(part) = part(&b.kind) else { return false };
    let g = |n: &str| b.get(n);
    let count = |right: bool| if right { part.right.len() } else { part.left.len() };
    // From port `n` level to `to`, and then up or down to it.
    let lead = |right: bool, n: usize, to: P| {
        let v = (2 * n + 1) as f32 / (2 * count(right).max(1)) as f32;
        d.path(&[(if right { 1.0 } else { 0.0 }, v), (to.0, v), to]);
    };
    // The first and last port, joined to an element in the middle row.
    let ends = |a: f32, z: f32| {
        lead(false, count(false) - 1, (a, 0.5));
        if count(true) > 0 {
            lead(true, count(true) - 1, (z, 0.5));
        }
    };
    let k = b.kind.as_str();
    let round = |inside: &dyn Fn()| {
        ends(0.5, 0.5);
        if count(true) > 1 {
            lead(true, 0, (0.6, 0.35));
        }
        d.ring((0.5, 0.5), 11.0);
        inside();
    };
    let wave: Vec<P> = (0..=16).map(|i| i as f32 / 16.0).map(|t| (0.34 + 0.32 * t, 0.5 - 0.14 * (t * std::f32::consts::TAU).sin())).collect();
    let boxed = |s: &str| {
        d.frame();
        d.text_in(d.r, s, 11.0, true);
    };
    let turned = |a: &str, b: &str| {
        d.frame();
        d.two(a, &format!("to {b}"));
    };
    match k {
        "SolverConfiguration" => {
            d.frame();
            d.two("solve", "network");
        }
        "TwoWayConnection" => {
            d.tip((0.15, 0.5), (0.8, 0.5));
            d.tip((0.8, 0.5), (0.2, 0.5));
        }
        "SimulinkPSConverter" | "PSSimulinkConverter" => {
            d.frame();
            let (a, b) = if k == "SimulinkPSConverter" { ("S", "PS") } else { ("PS", "S") };
            d.word((0.27, 0.5), a, 8.5);
            d.word((0.76, 0.5), b, 8.5);
            d.path(&[(0.46, 0.3), (0.55, 0.5), (0.46, 0.7)]);
        }
        "PMIOPort" => {
            d.poly([(0.0, 0.5), (0.2, 0.0), (0.8, 0.0), (1.0, 0.5), (0.8, 1.0), (0.2, 1.0)].map(|q| d.at(q.0, q.1)).to_vec());
            d.text(g("Port"));
        }
        "Resistor" | "VariableResistor" => {
            ends(0.2, 0.8);
            let mut v = vec![(0.2, 0.5)];
            v.extend((0..6).map(|i| (0.25 + 0.1 * i as f32, if i % 2 == 0 { 0.25 } else { 0.75 })));
            v.push((0.8, 0.5));
            d.path(&v);
            if k == "VariableResistor" {
                d.path(&[(0.0, 0.25), (0.12, 0.25), (0.12, 0.08), (0.35, 0.08)]);
                d.tip((0.35, 0.08), (0.62, 0.9));
            }
        }
        "Capacitor" => {
            ends(0.44, 0.56);
            d.path(&[(0.44, 0.15), (0.44, 0.85)]);
            d.path(&[(0.56, 0.15), (0.56, 0.85)]);
        }
        "Inductor" => {
            ends(0.2, 0.8);
            d.coil((0.2, 0.5), (0.8, 0.5), 4, (0.0, -0.28));
        }
        "IdealTransformer" | "MutualInductor" | "Gyrator" => {
            for (right, x, h) in [(false, 0.32, 0.12), (true, 0.68, -0.12)] {
                lead(right, 0, (x, 0.25));
                lead(right, 1, (x, 0.75));
                d.coil((x, 0.25), (x, 0.75), if k == "Gyrator" { 1 } else { 4 }, (h, 0.0));
            }
            if k == "IdealTransformer" {
                d.path(&[(0.48, 0.2), (0.48, 0.8)]);
                d.path(&[(0.52, 0.2), (0.52, 0.8)]);
            }
            if k != "Gyrator" {
                d.dot((0.38, 0.15));
                d.dot((0.62, 0.15));
            }
        }
        "Diode" => {
            ends(0.35, 0.65);
            d.poly([(0.35, 0.15), (0.65, 0.5), (0.35, 0.85)].map(|q| d.at(q.0, q.1)).to_vec());
            d.path(&[(0.65, 0.15), (0.65, 0.85)]);
        }
        "ExponentialDiode" | "ZenerDiode" | "LightEmittingDiode" => {
            ends(0.35, 0.65);
            d.poly([(0.35, 0.15), (0.65, 0.5), (0.35, 0.85)].map(|q| d.at(q.0, q.1)).to_vec());
            if k == "ZenerDiode" {
                d.path(&[(0.72, 0.05), (0.65, 0.15), (0.65, 0.85), (0.58, 0.95)]);
            } else {
                d.path(&[(0.65, 0.15), (0.65, 0.85)]);
            }
            if k == "LightEmittingDiode" {
                d.tip((0.55, 0.2), (0.7, 0.0));
                lead(true, 0, (0.75, 0.05));
            }
        }
        "SolarCell" => round(&|| {
            lead(false, 0, (0.25, 0.25));
            d.path(&[(0.45, 0.25), (0.45, 0.75)]);
            d.path(&[(0.55, 0.36), (0.55, 0.64)]);
            d.tip((0.15, 0.05), (0.34, 0.26));
        }),
        "NMOS" | "PMOS" | "NPN" | "PNP" | "IGBT" => {
            let mos = k.ends_with("MOS");
            lead(false, 0, (0.38, 0.5));
            d.path(&[(0.38, 0.22), (0.38, 0.78)]);
            let x = if mos || k == "IGBT" { 0.46 } else { 0.38 };
            d.path(&[(x, 0.18), (x, 0.82)]);
            let (a, b) = if mos { ((x, 0.25), (x, 0.75)) } else { ((x, 0.4), (x, 0.6)) };
            lead(true, 0, (0.75, 0.25));
            lead(true, 1, (0.75, 0.75));
            d.path(&[a, (0.75, 0.25)]);
            // The arrow tells the kinds apart.
            if matches!(k, "PMOS" | "PNP") { d.tip((0.75, 0.75), b) } else { d.tip(b, (0.75, 0.75)) }
        }
        "IdealSemiconductorSwitch" | "Thyristor" => {
            let (a, z) = if k == "Thyristor" { ((true, 0), (true, 1)) } else { ((false, 1), (true, 0)) };
            lead(false, 0, (0.3, 0.25));
            if k == "Thyristor" {
                lead(a.0, a.1, (0.65, 0.25));
                lead(z.0, z.1, (0.65, 0.7));
                d.poly([(0.48, 0.3), (0.82, 0.3), (0.65, 0.68)].map(|q| d.at(q.0, q.1)).to_vec());
                d.path(&[(0.48, 0.7), (0.82, 0.7)]);
                d.path(&[(0.0, 0.5), (0.35, 0.5), (0.6, 0.7)]);
            } else {
                lead(a.0, a.1, (0.3, 0.6));
                lead(z.0, z.1, (0.72, 0.6));
                d.path(&[(0.3, 0.6), (0.7, 0.3)]);
                d.dot((0.3, 0.6));
                d.dot((0.72, 0.6));
            }
        }
        "HalfBridge" | "FullBridge" => {
            d.frame();
            for x in if k == "HalfBridge" { vec![0.5] } else { vec![0.4, 0.62] } {
                d.path(&[(x, 0.08), (x, 0.25), (x + 0.1, 0.4)]);
                d.path(&[(x, 0.42), (x, 0.6), (x + 0.1, 0.75)]);
                d.path(&[(x, 0.77), (x, 0.92)]);
                d.dot((x, 0.5));
            }
        }
        "FiniteGainOpAmp" | "BandLimitedOpAmp" => {
            lead(false, 0, (0.2, 0.25));
            lead(false, 1, (0.2, 0.75));
            lead(true, 0, (0.85, 0.5));
            d.poly([(0.2, 0.05), (0.85, 0.5), (0.2, 0.95)].map(|q| d.at(q.0, q.1)).to_vec());
            d.word((0.31, 0.27), "+", 10.0);
            d.word((0.31, 0.71), "−", 10.0);
            // The limits, or the fall of the gain.
            d.path(if k == "FiniteGainOpAmp" { &[(0.42, 0.6), (0.48, 0.6), (0.56, 0.4), (0.62, 0.4)] } else { &[(0.42, 0.42), (0.52, 0.42), (0.62, 0.6)] });
        }
        "ThreeWindingTransformer" | "TappedTransformer" | "NonidealTransformer" => {
            for right in [false, true] {
                let (n, x, h) = (count(right), if right { 0.68 } else { 0.32 }, if right { -0.12 } else { 0.12 });
                let y = |i: usize| (2 * i + 1) as f32 / (2 * n) as f32;
                (0..n).for_each(|i| lead(right, i, (x, y(i))));
                let step = if n == 3 { 1 } else { 2 };
                (0..n - 1).step_by(step).for_each(|i| d.coil((x, y(i)), (x, y(i + 1)), 3, (h, 0.0)));
            }
            d.path(&[(0.48, 0.1), (0.48, 0.9)]);
            d.path(&[(0.52, 0.1), (0.52, 0.9)]);
        }
        "Potentiometer" | "Thermistor" => {
            let y = if k == "Potentiometer" { 0.75 } else { 0.5 };
            lead(false, 1, (0.2, y));
            lead(true, count(true) - 1, (0.8, y));
            let mut v = vec![(0.2, y)];
            v.extend((0..6).map(|i| (0.25 + 0.1 * i as f32, y + if i % 2 == 0 { -0.15 } else { 0.15 })));
            v.push((0.8, y));
            d.path(&v);
            if k == "Potentiometer" {
                lead(false, 0, (0.4, 0.25));
                d.path(&[(1.0, 0.25), (0.5, 0.25)]);
                d.tip((0.5, 0.25), (0.5, 0.6));
            } else {
                lead(false, 0, (0.3, 0.25));
                d.path(&[(0.25, 0.9), (0.35, 0.9), (0.7, 0.1)]);
            }
        }
        "VariableCapacitor" | "VariableInductor" | "Supercapacitor" => {
            if k == "VariableInductor" {
                ends(0.2, 0.8);
                d.coil((0.2, 0.5), (0.8, 0.5), 4, (0.0, -0.28));
            } else {
                ends(0.44, 0.56);
                d.path(&[(0.44, 0.15), (0.44, 0.85)]);
                d.path(&[(0.56, 0.15), (0.56, 0.85)]);
            }
            if k == "Supercapacitor" {
                d.path(&[(0.38, 0.15), (0.38, 0.85)]);
                d.word((0.25, 0.2), "+", 9.0);
            } else {
                d.path(&[(0.0, 0.25), (0.12, 0.25), (0.12, 0.92), (0.3, 0.92)]);
                d.tip((0.3, 0.92), (0.75, 0.08));
            }
        }
        "SPDTSwitch" | "SPDTRelay" => {
            let c = count(false) - 1;
            let y = (2 * c + 1) as f32 / (2 * count(false)) as f32;
            lead(false, c, (0.35, y));
            lead(true, 0, (0.72, 0.25));
            lead(true, 1, (0.72, 0.75));
            d.path(&[(0.35, y), (0.7, 0.3)]);
            [(0.35, y), (0.72, 0.25), (0.72, 0.75)].into_iter().for_each(|q| d.dot(q));
            if k == "SPDTRelay" {
                lead(false, 0, (0.25, 1.0 / 6.0));
                lead(false, 1, (0.25, 0.5));
                d.coil((0.25, 1.0 / 6.0), (0.25, 0.5), 3, (0.12, 0.0));
            } else {
                d.path(&[(0.0, 0.25), (0.5, 0.25)]);
            }
        }
        "PhaseSplitter" => {
            lead(false, 0, (0.45, 0.5));
            d.path(&[(0.45, 0.08), (0.45, 0.92)]);
            for i in 0..3 {
                let y = (2 * i + 1) as f32 / 6.0;
                d.path(&[(0.45, y), (1.0, y)]);
            }
        }
        "GroundedNeutral3" => {
            d.path(&[(0.0, 0.5), (0.5, 0.5), (0.5, 0.62)]);
            d.path(&[(0.2, 0.65), (0.32, 0.35)]);
            for (i, w) in [0.32, 0.2, 0.08].into_iter().enumerate() {
                let y = 0.62 + 0.13 * i as f32;
                d.path(&[(0.5 - w, y), (0.5 + w, y)]);
            }
        }
        "NeutralPort3" => {
            [0.2, 0.5, 0.8].into_iter().for_each(|y| d.path(&[(0.3, y), (0.7, 0.5)]));
            d.path(&[(0.3, 0.2), (0.3, 0.8)]);
            ends(0.3, 0.7);
            d.dot((0.7, 0.5));
        }
        "VoltageSource3" => round(&|| {
            for i in 0..3 {
                d.path(&wave.iter().map(|q| (q.0, q.1 + 0.11 * (i as f32 - 1.0))).collect::<Vec<_>>());
            }
        }),
        "RLC3" => {
            for y in [0.2, 0.5, 0.8] {
                d.path(&[(0.2, y - 0.08), (0.8, y - 0.08), (0.8, y + 0.08), (0.2, y + 0.08), (0.2, y - 0.08)]);
            }
            ends(0.2, 0.8);
        }
        "WyeLoad" => {
            ends(0.25, 0.75);
            [(0.25, 0.2), (0.25, 0.8), (0.75, 0.5)].into_iter().for_each(|q| d.path(&[q, (0.5, 0.5)]));
            d.dot((0.5, 0.5));
        }
        "DeltaLoad" => {
            lead(false, 0, (0.3, 0.5));
            d.path(&[(0.5, 0.15), (0.82, 0.8), (0.18, 0.8), (0.5, 0.15)]);
        }
        "Transformer3" => {
            for (right, x, w) in [(false, 0.38, "winding1"), (true, 0.62, "winding2")] {
                lead(right, 0, (x, 0.3));
                lead(right, 1, (x, 0.7));
                d.ring((x, 0.5), 12.0);
                d.word((x + if right { 0.04 } else { -0.04 }, 0.5), if g(w) == "Wye" { "Y" } else { "Δ" }, 9.0);
            }
        }
        "Breaker3" => {
            lead(false, 1, (0.3, 0.75));
            lead(true, 0, (0.72, 0.5));
            d.path(&[(0.3, 0.75), (0.68, 0.35)]);
            (0..3).map(|i| 0.42 + 0.06 * i as f32).for_each(|x| d.path(&[(x, 0.75), (x + 0.06, 0.4)]));
            d.path(&[(0.0, 0.25), (0.5, 0.25)]);
        }
        "CurrentSensor3" | "PhaseVoltageSensor3" | "LineVoltageSensor3" => {
            ends(0.5, 0.5);
            lead(true, 0, (0.5, 0.4));
            d.ring((0.45, 0.5), 11.0);
            d.word((0.45, 0.5), if k == "CurrentSensor3" { "A" } else { "V" }, 11.0);
        }
        "ParkTransform" => turned("abc", "dq0"),
        "InverseParkTransform" => turned("dq0", "abc"),
        "ClarkeTransform" => turned("abc", "αβ0"),
        "InverseClarkeTransform" => turned("αβ0", "abc"),
        "Rectifier3" | "Converter3" => {
            d.frame();
            d.path(&[(0.05, 0.95), (0.95, 0.05)]);
            let (ac, dc) = if k == "Rectifier3" { ((0.3, 0.3), (0.72, 0.72)) } else { ((0.3, 0.35), (0.72, 0.72)) };
            d.word(ac, "~", 14.0);
            d.word(dc, "=", 14.0);
        }
        "PMSM" | "InductionMachine" => {
            lead(false, 0, (0.3, 0.5));
            lead(true, 0, (0.7, 0.4));
            lead(true, 1, (0.7, 0.6));
            d.ring((0.45, 0.5), 18.0);
            d.word((0.45, 0.42), "M", 12.0);
            d.word((0.45, 0.62), if k == "PMSM" { "PM 3~" } else { "3~" }, 8.0);
        }
        "GasProperties" | "LiquidProperties" => {
            d.frame();
            d.word((0.5, 0.35), if k == "GasProperties" { "gas" } else { "liquid" }, 10.0);
            d.word((0.5, 0.65), if k == "GasProperties" { "R, cp" } else { "ρ, β" }, 10.0);
        }
        "MMFSource" | "ControlledMMFSource" => round(&|| d.word((0.5, 0.5), "F", 11.0)),
        "ElectromagneticConverter" | "ReluctanceForceActuator" => {
            for right in [false, true] {
                lead(right, 0, (if right { 0.7 } else { 0.3 }, 0.25));
                lead(right, 1, (if right { 0.7 } else { 0.3 }, 0.75));
            }
            d.path(&[(0.3, 0.25), (0.7, 0.25)]);
            d.path(&[(0.3, 0.75), (0.7, 0.75)]);
            if k == "ElectromagneticConverter" {
                d.coil((0.3, 0.25), (0.3, 0.75), 4, (0.12, 0.0));
                d.path(&[(0.7, 0.25), (0.7, 0.75)]);
            } else {
                d.tip((0.5, 0.35), (0.5, 0.48));
                d.tip((0.5, 0.65), (0.5, 0.52));
            }
        }
        "ReservoirG" | "ReservoirIL" | "TankIL" => {
            d.path(&[(0.15, 0.15), (0.15, 0.85), (0.85, 0.85), (0.85, 0.15)]);
            if k == "ReservoirG" {
                d.path(&[(0.15, 0.15), (0.85, 0.15)]);
            } else {
                d.path(&[(0.15, 0.4), (0.85, 0.4)]);
            }
            let right = !part.right.is_empty();
            lead(right, 0, (if right { 0.85 } else { 0.15 }, 0.5));
        }
        "ChamberG" | "ChamberIL" => {
            (0..count(false)).for_each(|i| lead(false, i, (0.2, (2 * i + 1) as f32 / (2 * count(false)) as f32)));
            d.p.rect(Rect::from_two_pos(d.at(0.2, 0.12), d.at(0.9, 0.88)), 6.0 * d.k, d.paper, d.thin(), StrokeKind::Middle);
            d.word((0.55, 0.5), "V", 12.0);
        }
        "RestrictionG" | "VariableRestrictionG" | "RestrictionIL" | "OrificeIL" => {
            ends(0.2, 0.8);
            d.path(&[(0.2, 0.5), (0.8, 0.5)]);
            d.path(&[(0.25, 0.12), (0.5, 0.38), (0.75, 0.12)]);
            d.path(&[(0.25, 0.88), (0.5, 0.62), (0.75, 0.88)]);
            if count(false) > 1 {
                d.path(&[(0.0, 0.25), (0.1, 0.25), (0.1, 0.05), (0.5, 0.05)]);
                d.tip((0.5, 0.05), (0.5, 0.33));
            }
        }
        "TranslationalConverterG" | "TranslationalConverterIL" => {
            (0..count(false)).for_each(|i| lead(false, i, (0.15, (2 * i + 1) as f32 / (2 * count(false)) as f32)));
            d.path(&[(0.8, 0.12), (0.15, 0.12), (0.15, 0.88), (0.8, 0.88)]);
            d.path(&[(0.5, 0.12), (0.5, 0.88)]);
            lead(true, 0, (0.8, 0.12));
            lead(true, 1, (0.5, 0.75));
        }
        "PumpIL" => {
            lead(false, 0, (0.4, 0.5));
            lead(true, 0, (0.6, 0.3));
            lead(true, 1, (0.6, 0.5));
            lead(true, 2, (0.6, 0.7));
            d.ring((0.45, 0.5), 16.0);
            d.poly([(0.33, 0.6), (0.45, 0.22), (0.57, 0.6)].map(|q| d.at(q.0, q.1)).to_vec());
        }
        "PlanetaryGear" | "Differential" => {
            lead(false, 0, (0.45, 0.5));
            lead(true, 0, (0.6, 0.25));
            lead(true, 1, (0.6, 0.75));
            d.ring((0.45, 0.5), 18.0);
            d.ring((0.45, 0.5), 5.0);
            if k == "PlanetaryGear" {
                d.ring((0.45, 0.27), 4.5);
                d.ring((0.33, 0.62), 4.5);
                d.ring((0.57, 0.62), 4.5);
            }
        }
        "WormGear" | "BeltDrive" | "SliderCrank" | "Leadscrew" => {
            ends(0.3, 0.72);
            match k {
                "WormGear" => {
                    d.ring((0.62, 0.5), 11.0);
                    d.path(&[(0.2, 0.15), (0.38, 0.3), (0.2, 0.42), (0.38, 0.58), (0.2, 0.7), (0.38, 0.85)]);
                }
                "BeltDrive" => {
                    d.path(&[(0.28, 0.3), (0.72, 0.1)]);
                    d.path(&[(0.28, 0.7), (0.72, 0.9)]);
                    d.ring((0.28, 0.5), 7.0);
                    d.ring((0.72, 0.5), 14.0);
                }
                "SliderCrank" => {
                    d.ring((0.28, 0.5), 9.0);
                    d.path(&[(0.28, 0.25), (0.72, 0.5)]);
                    d.path(&[(0.64, 0.3), (0.82, 0.3), (0.82, 0.7), (0.64, 0.7), (0.64, 0.3)]);
                }
                _ => {
                    d.path(&[(0.2, 0.35), (0.8, 0.35), (0.8, 0.65), (0.2, 0.65), (0.2, 0.35)]);
                    (0..5).map(|i| 0.24 + 0.11 * i as f32).for_each(|x| d.path(&[(x, 0.65), (x + 0.08, 0.35)]));
                }
            }
        }
        "FrictionClutch" | "OneWayClutch" | "DiscBrake" => {
            ends(0.42, 0.58);
            d.path(&[(0.42, 0.15), (0.42, 0.85)]);
            d.path(&[(0.58, 0.15), (0.58, 0.85)]);
            match k {
                "OneWayClutch" => d.tip((0.42, 0.25), (0.58, 0.25)),
                "DiscBrake" => d.hatch(0.6, 0.9, 0.85, 0.12),
                _ => {}
            }
            if k != "OneWayClutch" {
                d.path(&[(0.0, 0.25), (0.36, 0.25)]);
            }
        }
        "TireMagicFormula" => {
            lead(false, 1, (0.45, 0.6));
            lead(true, 0, (0.55, 0.4));
            d.ring((0.5, 0.5), 18.0);
            d.ring((0.5, 0.5), 8.0);
        }
        "VehicleBody" => {
            d.path(&[(0.15, 0.6), (0.15, 0.42), (0.3, 0.4), (0.4, 0.22), (0.68, 0.22), (0.78, 0.4), (0.88, 0.44), (0.88, 0.6), (0.15, 0.6)]);
            d.ring((0.3, 0.62), 7.0);
            d.ring((0.74, 0.62), 7.0);
        }
        "WorldFrame" | "RigidTransform" | "TransformSensor" => {
            // Three axes, and a second set where a frame leads to another.
            let axes = |x: f32, y: f32, s: f32| [(0.0, -1.0), (1.0, 0.0), (-0.6, 0.6)].into_iter().for_each(|q| d.tip((x, y), (x + s * q.0, y + s * q.1)));
            if k == "WorldFrame" {
                axes(0.4, 0.6, 0.4);
            } else {
                axes(0.28, 0.72, 0.24);
                axes(0.68, 0.45, 0.24);
            }
        }
        "BrickSolid" => {
            lead(false, 0, (0.2, 0.5));
            d.path(&[(0.2, 0.35), (0.65, 0.35), (0.65, 0.85), (0.2, 0.85), (0.2, 0.35)]);
            d.path(&[(0.2, 0.35), (0.4, 0.15), (0.85, 0.15), (0.65, 0.35)]);
            d.path(&[(0.85, 0.15), (0.85, 0.65), (0.65, 0.85)]);
        }
        "CylindricalSolid" => {
            lead(false, 0, (0.25, 0.5));
            let oval = |y: f32, a: f32, b: f32| d.path(&(0..=24).map(|i| (a + (b - a) * i as f32 / 24.0).to_radians()).map(|t| (0.55 + 0.3 * t.cos(), y + 0.12 * t.sin())).collect::<Vec<_>>());
            oval(0.22, 0.0, 360.0);
            oval(0.78, 0.0, 180.0);
            d.path(&[(0.25, 0.22), (0.25, 0.78)]);
            d.path(&[(0.85, 0.22), (0.85, 0.78)]);
        }
        "SphericalSolid" | "InertiaBody" => {
            lead(false, 0, (0.3, 0.5));
            d.ring((0.55, 0.5), 13.0);
            if k == "InertiaBody" {
                d.word((0.55, 0.5), "I", 12.0);
            } else {
                d.path(&(0..=16).map(|i| (i as f32 / 16.0) * std::f32::consts::PI).map(|t| (0.55 + 0.32 * t.cos(), 0.5 + 0.1 * t.sin())).collect::<Vec<_>>());
            }
        }
        "Fuse" => {
            d.path(&[(0.2, 0.25), (0.8, 0.25), (0.8, 0.75), (0.2, 0.75), (0.2, 0.25)]);
            ends(0.5, 0.5);
        }
        "ElectricalSwitch" => {
            ends(0.3, 0.72);
            d.path(&[(0.3, 0.5), (0.7, 0.18)]);
            d.path(&[(0.0, 0.25), (0.5, 0.25)]);
            d.dot((0.3, 0.5));
            d.dot((0.72, 0.5));
        }
        "OpAmp" => {
            lead(false, 0, (0.2, 0.25));
            lead(false, 1, (0.2, 0.75));
            lead(true, 0, (0.85, 0.5));
            d.poly([(0.2, 0.05), (0.85, 0.5), (0.2, 0.95)].map(|q| d.at(q.0, q.1)).to_vec());
            d.word((0.31, 0.27), "+", 10.0);
            d.word((0.31, 0.71), "−", 10.0);
        }
        "ElectricalReference" | "MagneticReference" | "AbsoluteReferenceG" | "AbsoluteReferenceIL" => {
            d.path(&[(0.5, 0.0), (0.5, 0.45)]);
            for (i, w) in [0.38, 0.24, 0.1].into_iter().enumerate() {
                let y = 0.45 + 0.18 * i as f32;
                d.path(&[(0.5 - w, y), (0.5 + w, y)]);
            }
        }
        "TranslationalReference" | "RotationalReference" => {
            d.path(&[(0.5, 0.0), (0.5, 0.5)]);
            d.hatch(0.1, 0.9, 0.5, 0.25);
            if k == "RotationalReference" {
                d.ring((0.5, 0.3), 3.5);
            }
        }
        "ThermalReference" => {
            d.path(&[(0.5, 0.0), (0.5, 0.4)]);
            d.path(&[(0.12, 0.4), (0.88, 0.4), (0.88, 0.85), (0.12, 0.85), (0.12, 0.4)]);
            d.word((0.5, 0.64), "0 K", 7.5);
        }
        "HydraulicReference" => {
            d.path(&[(0.5, 0.0), (0.5, 0.75)]);
            d.path(&[(0.15, 0.35), (0.15, 0.85), (0.85, 0.85), (0.85, 0.35)]);
        }
        "DCVoltageSource" => round(&|| {
            d.word((0.36, 0.5), "+", 10.0);
            d.word((0.64, 0.5), "−", 10.0);
        }),
        "ACVoltageSource" => round(&|| d.path(&wave)),
        "DCCurrentSource" | "ControlledCurrentSource" | "HeatFlowSource" | "ControlledHeatFlowSource" | "HydraulicFlowSource" | "FlowSourceG" | "ControlledFlowSourceG" | "FlowSourceIL" | "ControlledFlowSourceIL" | "FluxSource" | "ControlledFluxSource" => round(&|| d.tip((0.3, 0.5), (0.7, 0.5))),
        "ACCurrentSource" => round(&|| {
            d.path(&wave.iter().map(|q| (q.0, q.1 - 0.06)).collect::<Vec<_>>());
            d.tip((0.35, 0.68), (0.65, 0.68));
        }),
        "ControlledVoltageSource" => round(&|| d.word((0.5, 0.5), "V", 11.0)),
        "TemperatureSource" | "ControlledTemperatureSource" => round(&|| d.word((0.5, 0.5), "T", 11.0)),
        "HydraulicPressureSource" | "PressureSourceG" | "ControlledPressureSourceG" | "PressureSourceIL" | "ControlledPressureSourceIL" => round(&|| d.word((0.5, 0.5), "p", 11.0)),
        "IdealForceSource" => round(&|| d.word((0.5, 0.5), "F", 11.0)),
        "IdealTorqueSource" => round(&|| d.word((0.5, 0.5), "M", 11.0)),
        "IdealTranslationalVelocitySource" => round(&|| d.word((0.5, 0.5), "v", 11.0)),
        "IdealAngularVelocitySource" => round(&|| d.word((0.5, 0.5), "ω", 11.0)),
        "VoltageSensor" | "CurrentSensor" | "TemperatureSensor" | "HeatFlowSensor" | "HydraulicPressureSensor" | "HydraulicFlowSensor" | "IdealForceSensor" | "IdealTorqueSensor" | "IdealTranslationalMotionSensor" | "IdealRotationalMotionSensor" | "MMFSensor" | "FluxSensor" | "PressureTemperatureSensorG" | "FlowSensorG" | "PressureSensorIL" | "FlowSensorIL" => {
            ends(0.5, 0.5);
            for i in 0..count(true) - 1 {
                lead(true, i, (0.5, 0.4));
            }
            // A dial with a needle.
            d.ring((0.45, 0.5), 11.0);
            d.tip((0.4, 0.68), (0.55, 0.28));
        }
        "RotationalElectromechanicalConverter" | "TranslationalElectromechanicalConverter" => {
            lead(false, 0, (0.4, 0.3));
            lead(false, 1, (0.4, 0.7));
            lead(true, 0, (0.7, 0.25));
            lead(true, 1, (0.7, 0.75));
            if k.starts_with("Rot") {
                d.ring((0.45, 0.5), 13.0);
                d.word((0.45, 0.5), "M", 12.0);
            } else {
                d.path(&[(0.25, 0.25), (0.7, 0.25), (0.7, 0.75), (0.25, 0.75), (0.25, 0.25)]);
                d.tip((0.32, 0.5), (0.63, 0.5));
            }
        }
        "Mass" | "Inertia" => {
            lead(false, 0, (0.2, 0.5));
            if k == "Mass" {
                d.path(&[(0.2, 0.15), (0.9, 0.15), (0.9, 0.85), (0.2, 0.85), (0.2, 0.15)]);
                d.word((0.55, 0.5), "m", 12.0);
            } else {
                d.path(&[(0.4, 0.08), (0.65, 0.08), (0.65, 0.92), (0.4, 0.92), (0.4, 0.08)]);
                d.path(&[(0.0, 0.5), (0.4, 0.5)]);
                d.path(&[(0.65, 0.5), (0.9, 0.5)]);
                d.word((0.525, 0.5), "J", 10.0);
            }
        }
        "TranslationalSpring" | "RotationalSpring" => {
            ends(0.18, 0.82);
            if k.starts_with("Rot") {
                // A spiral, as in a clock.
                let v: Vec<P> = (0..=60).map(|i| i as f32 / 60.0).map(|t| {
                    let (s, c) = (t * 2.5 * std::f32::consts::TAU).sin_cos();
                    (0.5 + 0.32 * t * c * -1.0, 0.5 + 0.44 * t * s)
                }).collect();
                d.path(&v);
                d.path(&[(0.5, 0.5), (0.82, 0.5)]);
            } else {
                let v: Vec<P> = (0..=80).map(|i| i as f32 / 80.0).map(|t| {
                    let a = t * 5.0 * std::f32::consts::TAU;
                    (0.18 + 0.64 * t + 0.05 * (1.0 - a.cos()) * (1.0 - t), 0.5 - 0.3 * a.sin())
                }).collect();
                d.path(&v);
            }
        }
        "TranslationalDamper" | "RotationalDamper" => {
            ends(0.5, 0.75);
            d.path(&[(0.25, 0.18), (0.75, 0.18), (0.75, 0.82), (0.25, 0.82)]);
            d.path(&[(0.5, 0.27), (0.5, 0.73)]);
            if k.starts_with("Rot") {
                d.ring((0.12, 0.5), 3.5);
            }
        }
        "TranslationalFriction" | "RotationalFriction" => {
            ends(0.3, 0.8);
            d.path(&[(0.3, 0.2), (0.7, 0.2), (0.7, 0.62), (0.3, 0.62), (0.3, 0.2)]);
            d.hatch(0.15, 0.85, 0.66, 0.18);
            if k.starts_with("Rot") {
                d.ring((0.12, 0.5), 3.5);
            }
        }
        "TranslationalHardStop" | "RotationalHardStop" => {
            ends(0.42, 0.85);
            d.path(&[(0.42, 0.3), (0.58, 0.3), (0.58, 0.7), (0.42, 0.7), (0.42, 0.3)]);
            d.path(&[(0.85, 0.15), (0.85, 0.85), (0.15, 0.85), (0.15, 0.62)]);
            d.path(&[(0.15, 0.38), (0.15, 0.15), (0.85, 0.15)]);
            if k.starts_with("Rot") {
                d.ring((0.07, 0.5), 3.5);
            }
        }
        "Lever" => {
            lead(false, 0, (0.4, 0.5));
            lead(true, 0, (0.8, 0.25));
            lead(true, 1, (0.8, 0.75));
            d.path(&[(0.4, 0.95), (0.4, 0.05), (0.8, 0.05), (0.8, 0.25)]);
            d.path(&[(0.4, 0.95), (0.8, 0.95), (0.8, 0.75)]);
            d.dot((0.4, 0.5));
        }
        "GearBox" => {
            lead(false, 0, (0.35, 0.5));
            lead(true, 0, (0.65, 0.5));
            d.path(&[(0.35, 0.05), (0.5, 0.05), (0.5, 0.95), (0.35, 0.95), (0.35, 0.05)]);
            d.path(&[(0.5, 0.28), (0.65, 0.28), (0.65, 0.72), (0.5, 0.72)]);
            for i in 1..6 {
                let y = 0.05 + 0.15 * i as f32;
                d.path(&[(0.35, y), (0.43, y)]);
            }
        }
        "WheelAndAxle" => {
            ends(0.5, 0.5);
            d.ring((0.5, 0.5), 14.0);
            d.ring((0.5, 0.5), 4.0);
        }
        "ThermalMass" => {
            lead(false, 0, (0.2, 0.5));
            d.p.rect(Rect::from_two_pos(d.at(0.2, 0.15), d.at(0.9, 0.85)), 4.0 * d.k, d.paper, d.thin(), StrokeKind::Middle);
            d.word((0.55, 0.5), "m c", 9.5);
        }
        "ConductiveHeatTransfer" | "ConvectiveHeatTransfer" | "RadiativeHeatTransfer" => {
            let wall: f32 = if k.starts_with("Cond") { 0.75 } else { 0.4 };
            ends(0.25, wall.max(0.8));
            d.path(&[(0.25, 0.1), (wall, 0.1), (wall, 0.9), (0.25, 0.9), (0.25, 0.1)]);
            if k.starts_with("Cond") {
                d.tip((0.33, 0.5), (0.68, 0.5));
                d.path(&[(0.75, 0.5), (0.8, 0.5)]);
            } else {
                for y in [0.28, 0.5, 0.72] {
                    let bend = if k.starts_with("Conv") { 0.07 } else { 0.0 };
                    let v: Vec<P> = (0..=12).map(|i| i as f32 / 12.0).map(|t| (0.46 + 0.24 * t, y - bend * (t * std::f32::consts::TAU).sin())).collect();
                    d.path(&v);
                    d.tip((0.7, y), (0.8, y));
                }
            }
        }
        "LinearHydraulicResistance" | "FlowResistanceG" | "FlowResistanceIL" | "PipeIL" | "Reluctance" | "FundamentalReluctance" | "SaturatingReluctance" | "VariableReluctance" => {
            ends(0.15, 0.85);
            d.path(&[(0.15, 0.3), (0.85, 0.3), (0.85, 0.7), (0.15, 0.7), (0.15, 0.3)]);
            d.tip((0.28, 0.5), (0.72, 0.5));
        }
        "HydraulicOrifice" => {
            ends(1.0, 0.0);
            d.coil((0.25, 0.12), (0.75, 0.12), 1, (0.0, 0.26));
            d.coil((0.25, 0.88), (0.75, 0.88), 1, (0.0, -0.26));
        }
        "HydraulicChamber" => {
            lead(false, 0, (0.2, 0.5));
            d.p.rect(Rect::from_two_pos(d.at(0.2, 0.15), d.at(0.9, 0.85)), 10.0 * d.k, d.paper, d.thin(), StrokeKind::Middle);
            d.word((0.55, 0.5), "V", 11.0);
        }
        "HydraulicTank" => {
            lead(false, 0, (0.25, 0.5));
            d.path(&[(0.25, 0.1), (0.25, 0.9), (0.9, 0.9), (0.9, 0.1)]);
            d.path(&[(0.25, 0.35), (0.9, 0.35)]);
        }
        "HydroMechanicalConverter" => {
            lead(false, 0, (0.15, 0.5));
            lead(true, 0, (0.65, 0.2));
            d.path(&[(0.7, 0.2), (0.15, 0.2), (0.15, 0.8), (0.7, 0.8)]);
            d.path(&[(0.45, 0.2), (0.45, 0.8)]);
            d.path(&[(0.45, 0.5), (0.85, 0.5), (0.85, 0.75), (1.0, 0.75)]);
        }
        "PSConstant" => {
            d.frame();
            if !d.text_in(d.r, g("constant"), 11.0, false) {
                d.text("-C-");
            }
        }
        "PSGain" => {
            d.poly(vec![d.at(0.0, 0.0), d.at(1.0, 0.5), d.at(0.0, 1.0)]);
            let q = Rect::from_center_size(d.at(0.36, 0.5), d.r.size() * 0.66);
            if !d.text_in(q, g("gain"), 10.0, false) {
                d.text_in(q, "-K-", 9.0, true);
            }
        }
        "PSAdd" => boxed("+"),
        "PSSubtract" => {
            d.frame();
            d.word((0.25, 0.25), "+", 11.0);
            d.word((0.25, 0.75), "−", 11.0);
        }
        "PSProduct" => boxed("×"),
        "PSDivide" => {
            d.frame();
            d.word((0.25, 0.25), "×", 11.0);
            d.word((0.25, 0.75), "÷", 11.0);
        }
        "PSIntegrator" => {
            d.frame();
            d.fraction("1", "s");
        }
        "PSSaturation" => {
            d.frame();
            d.curve(Some((0.5, 0.5)), &[(0.0, 0.1), (0.25, 0.1), (0.75, 0.9), (1.0, 0.9)]);
        }
        "PSLookup" => {
            d.frame();
            d.curve(Some((0.0, 0.0)), &[(0.0, 0.1), (0.3, 0.6), (0.6, 0.75), (1.0, 0.95)]);
        }
        _ => boxed(rustlab_core::sim::spec(k).map_or(k, |s| s.name)),
    }
    true
}
/// Names of the ports that a picture alone does not tell apart.
pub(super) fn labels(d: &Ink, b: &Block, line: Color32) {
    let quiet = ["OpAmp", "PSAdd", "PSSubtract", "PSProduct", "PSDivide", "PSIntegrator", "PSSaturation", "PSLookup", "PSGain", "PSConstant", "PMIOPort"];
    let (l, r) = b.conns();
    if l + r < 2 || quiet.contains(&b.kind.as_str()) || d.k < 0.5 {
        return;
    }
    for right in [false, true] {
        for n in 0..if right { r } else { l } {
            let Some((t, ..)) = b.conn(right, n).filter(|c| !c.0.is_empty()) else { continue };
            let q = d.place(b, b.conn_at(right, n));
            // A subsystem names its ports inside, a part next to its leads.
            if b.sub.is_some() {
                d.beside(q, &t);
                continue;
            }
            let v = q - d.r.center();
            let level = (d.r.width() / 2.0 - v.x.abs()).abs() < (d.r.height() / 2.0 - v.y.abs()).abs();
            let at = if level { q + vec2(-v.x.signum() * 1.5, -1.0) * d.k } else { q + vec2(1.5, -v.y.signum() * 1.5) * d.k };
            let al = match (level, v.x < 0.0, v.y < 0.0) {
                (true, true, _) => Align2::LEFT_BOTTOM,
                (true, false, _) => Align2::RIGHT_BOTTOM,
                (false, _, true) => Align2::LEFT_TOP,
                (false, _, false) => Align2::LEFT_BOTTOM,
            };
            d.p.text(at, al, t.replace('-', "−"), FontId::proportional(6.5 * d.k), line.gamma_multiply(0.7));
        }
    }
}
