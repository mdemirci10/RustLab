//! Pictures of blocks.
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind};
use rustlab_core::sim::Block;

struct Ink<'a> {
    p: &'a Painter,
    r: Rect,
    /// Zoom.
    k: f32,
    line: Color32,
    paper: Color32,
}
impl Ink<'_> {
    fn stroke(&self) -> Stroke {
        Stroke::new(self.k.clamp(0.6, 2.0), self.line)
    }
    fn frame(&self) {
        self.p.rect(self.r, 0.0, self.paper, self.stroke(), StrokeKind::Middle);
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        self.p.layout_no_wrap(s.into(), FontId::proportional(size), self.line).size().x
    }
    /// Centred text, made smaller when it does not fit; false when it is still too wide.
    fn text_in(&self, r: Rect, s: &str, size: f32, force: bool) -> bool {
        let mut f = size * self.k;
        let (w, room) = (self.width(s, f), r.width() - 3.0 * self.k);
        if w > room {
            f *= (room / w).max(0.6);
        }
        let mut s = s.to_string();
        if self.width(&s, f) > room + 0.5 {
            if !force {
                return false;
            }
            while s.chars().count() > 1 && self.width(&format!("{s}…"), f) > room {
                s.pop();
            }
            s.push('…');
        }
        self.p.text(r.center(), Align2::CENTER_CENTER, s, FontId::proportional(f), self.line);
        true
    }
    fn text(&self, s: &str) {
        self.text_in(self.r, s, 11.0, true);
    }
    fn fraction(&self, a: &str, b: &str) {
        let c = self.r.center();
        let (top, bot) = (Rect::from_min_max(self.r.min, pos2(self.r.max.x, c.y)), Rect::from_min_max(pos2(self.r.min.x, c.y), self.r.max));
        self.text_in(top, a, 11.0, true);
        self.text_in(bot, b, 11.0, true);
        let w = (self.width(a, 11.0 * self.k).max(self.width(b, 11.0 * self.k)) / 2.0 + 2.0 * self.k).min(self.r.width() / 2.0 - 3.0 * self.k);
        self.p.hline(c.x - w..=c.x + w, c.y, self.stroke());
    }
    /// A curve on a square from 0 to 1, y upwards, with faint axes at `axes`.
    fn curve(&self, axes: Option<(f32, f32)>, v: &[(f32, f32)]) {
        let q = self.r.shrink(self.r.width().min(self.r.height()) * 0.17);
        let at = |(x, y): (f32, f32)| pos2(q.min.x + x * q.width(), q.max.y - y * q.height());
        if let Some((x, y)) = axes {
            let s = Stroke::new((0.7 * self.k).max(0.5), self.line.gamma_multiply(0.35));
            self.p.line_segment([at((0.0, y)), at((1.0, y))], s);
            self.p.line_segment([at((x, 0.0)), at((x, 1.0))], s);
        }
        self.p.add(Shape::line(v.iter().map(|x| at(*x)).collect(), Stroke::new((1.3 * self.k).max(0.8), self.line)));
    }
    fn poly(&self, v: Vec<Pos2>) {
        self.p.add(Shape::convex_polygon(v, self.paper, self.stroke()));
    }
}

/// Coefficients written out as a polynomial, or `name(s)` when they are not plain numbers.
fn polynomial(src: &str, x: &str, name: &str) -> String {
    let c: Option<Vec<f64>> = src.trim().trim_matches(['[', ']']).split([' ', ',']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
    let Some(c) = c.filter(|c| !c.is_empty()) else { return format!("{name}({x})") };
    let n = c.len() - 1;
    let mut o = String::new();
    for (i, v) in c.iter().enumerate().filter(|v| *v.1 != 0.0) {
        o.push_str(if *v < 0.0 { "-" } else if o.is_empty() { "" } else { "+" });
        let e = n - i;
        if v.abs() != 1.0 || e == 0 {
            o.push_str(&v.abs().to_string());
        }
        match e {
            0 => {}
            1 => o.push_str(x),
            2 => o.push_str(&format!("{x}²")),
            3 => o.push_str(&format!("{x}³")),
            e => o.push_str(&format!("{x}^{e}")),
        }
    }
    if o.is_empty() { "0".into() } else { o }
}
pub fn number(v: f64) -> String {
    let s = format!("{v:.4}");
    if v == 0.0 {
        "0".into()
    } else if v.is_finite() && (v.abs() >= 1e6 || v.abs() < 1e-3) {
        format!("{v:.3e}")
    } else if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').into()
    } else {
        s
    }
}

/// Draw `b` in the screen rectangle `r`. `shown` is what a Display last received.
pub fn draw(p: &Painter, r: Rect, b: &Block, k: f32, line: Color32, paper: Color32, shown: Option<&[f64]>) {
    let d = Ink { p, r, k, line, paper };
    let c = r.center();
    let g = |n: &str| b.get(n);
    let wave = |f: &dyn Fn(f32) -> f32| -> Vec<(f32, f32)> { (0..=24).map(|i| i as f32 / 24.0).map(|x| (x, f(x))).collect() };
    let tau = std::f32::consts::TAU;
    match b.kind.as_str() {
        "Gain" => {
            let (a, z) = if b.flip { (r.max.x, r.min.x) } else { (r.min.x, r.max.x) };
            d.poly(vec![pos2(a, r.min.y), pos2(z, c.y), pos2(a, r.max.y)]);
            // The text sits in the wide part of the triangle.
            let q = Rect::from_center_size(pos2(a + (z - a) * 0.36, c.y), vec2(r.width() * 0.66, r.height()));
            if !d.text_in(q, g("Gain"), 11.0, false) {
                d.text_in(q, "-K-", 10.0, true);
            }
            return;
        }
        "Sum" if g("IconShape") == "round" => {
            p.circle(c, r.width() / 2.0, paper, d.stroke());
            for (i, s) in b.signs().iter().enumerate() {
                let (x, y) = b.in_at(i);
                let q = vec2((x - (b.pos[0] + b.pos[2]) / 2.0) as f32, (y - (b.pos[1] + b.pos[3]) / 2.0) as f32) * k * 0.55;
                p.text(c + q, Align2::CENTER_CENTER, if *s == '-' { "−" } else { "+" }, FontId::proportional(10.0 * k), line);
            }
            return;
        }
        "Inport" | "Outport" => {
            p.rect(r, r.height() / 2.0, paper, d.stroke(), StrokeKind::Middle);
            d.text(g("Port"));
            return;
        }
        "Mux" | "Demux" => {
            p.rect_filled(r, 0.0, line);
            return;
        }
        "Goto" | "From" => {
            // The arrow tip is where the signal leaves the page, or comes from.
            let t = r.height() * 0.3;
            let (l, rr) = (r.min.x, r.max.x);
            let v = if (b.kind == "Goto") != b.flip {
                vec![pos2(l, r.min.y), pos2(rr - t, r.min.y), pos2(rr, c.y), pos2(rr - t, r.max.y), pos2(l, r.max.y)]
            } else {
                vec![pos2(l + t, r.min.y), pos2(rr, r.min.y), pos2(rr, r.max.y), pos2(l + t, r.max.y), pos2(l, c.y)]
            };
            d.poly(v);
            d.text(&if g("TagVisibility") == "global" { format!("{{{}}}", g("GotoTag")) } else { format!("[{}]", g("GotoTag")) });
            return;
        }
        "Ground" | "Terminator" => {
            let (x, s) = if (b.kind == "Ground") != b.flip { (r.min.x, 1.0) } else { (r.max.x, -1.0) };
            let w = r.width() * s;
            p.line_segment([pos2(x + w, c.y), pos2(x + w * 0.5, c.y)], d.stroke());
            if b.kind == "Ground" {
                p.line_segment([pos2(x + w * 0.5, c.y), pos2(x + w * 0.5, c.y + r.height() * 0.15)], d.stroke());
                for (i, h) in [0.4, 0.25, 0.1].into_iter().enumerate() {
                    let y = c.y + r.height() * (0.15 + 0.14 * i as f32);
                    p.line_segment([pos2(x + w * (0.5 - h), y), pos2(x + w * (0.5 + h), y)], d.stroke());
                }
            } else {
                p.line_segment([pos2(x + w * 0.5, r.min.y + r.height() * 0.15), pos2(x + w * 0.5, r.max.y - r.height() * 0.15)], d.stroke());
            }
            return;
        }
        "Stop" => {
            let v = (0..8).map(|i| (tau * (i as f32 + 0.5) / 8.0).sin_cos()).map(|(s, q)| c + vec2(q * r.width(), s * r.height()) * 0.52).collect();
            d.poly(v);
            d.text_in(r.shrink(2.0 * k), "STOP", 9.0, true);
            return;
        }
        _ => d.frame(),
    }
    match b.kind.as_str() {
        "Constant" => {
            if !d.text_in(r, g("Value"), 11.0, false) {
                d.text("-C-");
            }
        }
        "Step" => d.curve(None, &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]),
        "Ramp" => d.curve(None, &[(0.0, 0.0), (0.35, 0.0), (1.0, 1.0)]),
        "Sin" => d.curve(Some((0.0, 0.5)), &wave(&|x| 0.5 + 0.5 * (x * tau).sin())),
        "DiscretePulseGenerator" => d.curve(None, &[(0.0, 0.0), (0.15, 0.0), (0.15, 1.0), (0.4, 1.0), (0.4, 0.0), (0.65, 0.0), (0.65, 1.0), (0.9, 1.0), (0.9, 0.0), (1.0, 0.0)]),
        "SignalGenerator" => match g("WaveForm") {
            "square" => d.curve(None, &[(0.0, 0.0), (0.0, 1.0), (0.5, 1.0), (0.5, 0.0), (1.0, 0.0), (1.0, 1.0)]),
            "sawtooth" => d.curve(None, &[(0.0, 0.0), (0.5, 1.0), (0.5, 0.0), (1.0, 1.0), (1.0, 0.0)]),
            _ => d.curve(Some((0.0, 0.5)), &wave(&|x| 0.5 + 0.5 * (x * 2.0 * tau).sin())),
        },
        "RepeatingSequence" => d.curve(None, &[(0.0, 0.0), (0.5, 1.0), (0.5, 0.0), (1.0, 1.0), (1.0, 0.0)]),
        "ChirpSignal" => d.curve(None, &wave(&|x| 0.5 + 0.5 * (x * x * 3.0 * tau).sin())),
        "RandomNumber" | "UniformRandomNumber" => d.curve(Some((0.0, 0.5)), &[(0.0, 0.5), (0.1, 0.8), (0.2, 0.3), (0.3, 0.6), (0.4, 1.0), (0.5, 0.2), (0.6, 0.55), (0.7, 0.0), (0.8, 0.7), (0.9, 0.4), (1.0, 0.6)]),
        "Clock" => {
            let q = r.width().min(r.height()) * 0.36;
            p.circle_stroke(c, q, d.stroke());
            p.line_segment([c, c - vec2(0.0, q * 0.75)], d.stroke());
            p.line_segment([c, c + vec2(q * 0.5, 0.0)], d.stroke());
        }
        "DigitalClock" => d.text("12:34"),
        "FromWorkspace" | "ToWorkspace" => d.text(g("VariableName")),
        "Scope" | "XYGraph" => {
            let q = Rect::from_min_max(r.min + r.size() * vec2(0.16, 0.14), r.max - r.size() * vec2(0.16, 0.34));
            p.rect_stroke(q, 0.0, d.stroke(), StrokeKind::Middle);
            if b.kind == "XYGraph" {
                p.circle_stroke(q.center(), q.height() * 0.3, d.stroke());
            }
        }
        "Display" => {
            let v = shown.unwrap_or(&[]);
            let s: Vec<String> = v.iter().take(4).map(|x| number(*x)).collect();
            let s = if v.is_empty() { "0".into() } else { s.join("  ") + if v.len() > 4 { " …" } else { "" } };
            d.text(&s);
        }
        "Integrator" => d.fraction("1", "s"),
        "Derivative" => d.fraction("du", "dt"),
        "TransferFcn" => d.fraction(&polynomial(g("Numerator"), "s", "num"), &polynomial(g("Denominator"), "s", "den")),
        "DiscreteTransferFcn" => d.fraction(&polynomial(g("Numerator"), "z", "num"), &polynomial(g("Denominator"), "z", "den")),
        "ZeroPole" => {
            let f = |s: &str| {
                let v: Option<Vec<f64>> = s.trim().trim_matches(['[', ']']).split([' ', ',', ';']).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect();
                v.map(|v| v.iter().map(|z| if *z == 0.0 { "s".into() } else if *z > 0.0 { format!("(s-{z})") } else { format!("(s+{})", -z) }).collect::<String>())
            };
            let gain = if g("Gain").trim() == "1" { String::new() } else { g("Gain").to_string() };
            let n = format!("{gain}{}", f(g("Zeros")).unwrap_or("zeros(s)".into()));
            d.fraction(if n.is_empty() { "1" } else { &n }, &f(g("Poles")).map_or("poles(s)".into(), |s| if s.is_empty() { "1".into() } else { s }));
        }
        "StateSpace" | "DiscreteStateSpace" => {
            let [a, z] = if b.kind == "StateSpace" { ["x' = Ax+Bu", "y = Cx+Du"] } else { ["x(n+1)=Ax+Bu", "y(n)=Cx+Du"] };
            d.text_in(Rect::from_min_max(r.min, pos2(r.max.x, c.y)).translate(vec2(0.0, k)), a, 9.5, true);
            d.text_in(Rect::from_min_max(pos2(r.min.x, c.y), r.max).translate(vec2(0.0, -k)), z, 9.5, true);
        }
        "PIDController" => d.text("PID(s)"),
        "TransportDelay" => d.curve(None, &[(0.0, 0.15), (0.2, 0.15), (0.45, 0.85), (0.45, 0.85), (0.6, 0.85), (0.6, 0.85), (0.35, 0.15), (0.75, 0.15), (1.0, 0.85)]),
        "UnitDelay" => d.fraction("1", "z"),
        "Delay" => d.text(&format!("z^-{}", g("DelayLength"))),
        "Memory" => d.curve(None, &[(0.0, 0.1), (0.3, 0.1), (0.3, 0.7), (0.7, 0.7), (0.7, 0.1), (1.0, 0.1)]),
        "ZeroOrderHold" => d.curve(None, &[(0.0, 0.1), (0.2, 0.1), (0.2, 0.6), (0.4, 0.6), (0.4, 0.95), (0.7, 0.95), (0.7, 0.5), (1.0, 0.5)]),
        "DiscreteIntegrator" => match g("IntegratorMethod") {
            m if m.contains("Backward") => d.fraction("K Ts z", "z-1"),
            m if m.contains("Trap") => d.fraction("K Ts (z+1)", "2(z-1)"),
            m if m.starts_with("Accum") => d.fraction("K", "z-1"),
            _ => d.fraction("K Ts", "z-1"),
        },
        "DiscreteDerivative" => d.fraction("K (z-1)", "Ts z"),
        "Sum" | "Product" => {
            let s = b.signs();
            if b.kind == "Product" && s.iter().all(|c| *c == '*') {
                d.text_in(r, "×", 16.0, true);
            } else {
                for (i, q) in s.iter().enumerate() {
                    let y = r.min.y + r.height() * (2 * i + 1) as f32 / (2 * s.len()) as f32;
                    let t = match q {
                        '-' => "−",
                        '/' => "÷",
                        '*' => "×",
                        _ => "+",
                    };
                    let x = if b.flip { r.max.x - 7.0 * k } else { r.min.x + 7.0 * k };
                    p.text(pos2(x, y), Align2::CENTER_CENTER, t, FontId::proportional(11.0 * k), line);
                }
            }
        }
        "Abs" => d.text("|u|"),
        "Signum" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.1), (0.5, 0.1), (0.5, 0.9), (1.0, 0.9)]),
        "Bias" => d.text(&format!("u+{}", g("Bias"))),
        "Math" => d.text(match g("Operator") {
            "exp" => "e^u",
            "square" => "u²",
            "reciprocal" => "1/u",
            "pow" => "u^v",
            o => o,
        }),
        "Sqrt" => d.text("√u"),
        "Trigonometry" | "Rounding" | "Logic" | "RelationalOperator" => d.text(match g("Operator") {
            "<=" => "≤",
            ">=" => "≥",
            "~=" => "≠",
            o => o,
        }),
        "MinMax" => d.text(g("Function")),
        "DotProduct" => {
            d.text_in(r, "•", 18.0, true);
        }
        "SumOfElements" => d.text("Σ"),
        "CompareToConstant" => d.text(&format!("{} {}", g("relop"), g("const"))),
        "CompareToZero" => d.text(&format!("{} 0", g("relop"))),
        "Saturate" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.1), (0.25, 0.1), (0.75, 0.9), (1.0, 0.9)]),
        "DeadZone" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.05), (0.33, 0.5), (0.67, 0.5), (1.0, 0.95)]),
        "Relay" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.1), (0.7, 0.1), (0.7, 0.9), (1.0, 0.9), (0.3, 0.9), (0.3, 0.1)]),
        "Quantizer" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.05), (0.15, 0.05), (0.15, 0.3), (0.4, 0.3), (0.4, 0.5), (0.6, 0.5), (0.6, 0.7), (0.85, 0.7), (0.85, 0.95), (1.0, 0.95)]),
        "RateLimiter" => d.curve(Some((0.5, 0.5)), &[(0.2, 0.0), (0.8, 1.0)]),
        "Backlash" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.1), (0.35, 0.1), (0.8, 0.9), (1.0, 0.9), (0.65, 0.9), (0.2, 0.1)]),
        "Coulomb" => d.curve(Some((0.5, 0.5)), &[(0.0, 0.0), (0.5, 0.25), (0.5, 0.75), (1.0, 1.0)]),
        "Lookup_n-D" => {
            if b.ports().0 == 2 {
                d.text("2-D T(u)");
            } else {
                d.curve(Some((0.5, 0.5)), &wave(&|x| 0.5 + 0.48 * ((x - 0.5) * 6.0).tanh()));
            }
        }
        "Switch" | "MultiPortSwitch" => {
            let n = b.ports().0;
            let y = |i: usize| r.min.y + r.height() * (2 * i + 1) as f32 / (2 * n) as f32;
            let x = |f: f32| if b.flip { r.max.x - r.width() * f } else { r.min.x + r.width() * f };
            for i in 0..n {
                p.line_segment([pos2(x(0.0), y(i)), pos2(x(0.28), y(i))], d.stroke());
                if (b.kind == "Switch") != (i == 1) || b.kind != "Switch" && i > 0 {
                    p.circle_filled(pos2(x(0.28), y(i)), 1.6 * k, line);
                }
            }
            p.line_segment([pos2(x(1.0), c.y), pos2(x(0.72), c.y)], d.stroke());
            let to = if b.kind == "Switch" { 0 } else { 1 };
            p.line_segment([pos2(x(0.72), c.y), pos2(x(0.28), y(to))], d.stroke());
        }
        "Selector" => d.text(&format!("U({})", g("Indices").trim_matches(['[', ']']))),
        "Fcn" => {
            if !d.text_in(r, g("Expr"), 11.0, false) {
                d.text("f(u)");
            }
        }
        "MATLABFcn" => d.text(g("MATLABFcn")),
        "MATLABFunction" => {
            let n = g("Script").lines().find(|l| l.trim_start().starts_with("function")).map_or("fcn", |l| {
                let l = l.trim_start()["function".len()..].trim();
                l.split_once('=').map_or(l, |x| x.1).split('(').next().unwrap_or("fcn").trim()
            });
            d.text(n);
        }
        "SubSystem" => {
            let Some(s) = &b.sub else { return };
            for (kind, left) in [("Inport", !b.flip), ("Outport", b.flip)] {
                for (i, id) in s.numbered(kind).into_iter().enumerate() {
                    let y = if kind == "Inport" { b.in_at(i).1 } else { b.out_at(i).1 };
                    let y = r.min.y + (y - b.pos[1]) as f32 * k;
                    let (x, al) = if left { (r.min.x + 4.0 * k, Align2::LEFT_CENTER) } else { (r.max.x - 4.0 * k, Align2::RIGHT_CENTER) };
                    p.with_clip_rect(r.intersect(p.clip_rect())).text(pos2(x, y), al, &s.blocks[&id].name, FontId::proportional(9.5 * k), line);
                }
            }
            for (i, n) in b.controls().iter().enumerate() {
                let (x, _) = b.in_at(b.ports().0 + i);
                let q = Rect::from_center_size(pos2(r.min.x + (x - b.pos[0]) as f32 * k, r.min.y + 7.0 * k), vec2(9.0, 7.0) * k);
                control(&Ink { r: q, ..d }, *n == "Enable");
            }
        }
        "EnablePort" | "TriggerPort" => control(&d, b.kind == "EnablePort"),
        k => d.text(k),
    }
}
fn control(d: &Ink, enable: bool) {
    if enable {
        d.curve(None, &[(0.0, 0.0), (0.25, 0.0), (0.25, 1.0), (0.75, 1.0), (0.75, 0.0), (1.0, 0.0)]);
    } else {
        d.curve(None, &[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]);
        d.curve(None, &[(0.3, 0.45), (0.5, 0.7), (0.7, 0.45)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captions() {
        assert_eq!(polynomial("[1 2 -3]", "s", "num"), "s²+2s-3");
        assert_eq!(polynomial("[1 0 0 0 0.5]", "s", "num"), "s^4+0.5");
        assert_eq!(polynomial("[1 b]", "s", "den"), "den(s)");
        assert_eq!(polynomial("[-1]", "z", "num"), "-1");
        assert_eq!((number(0.25), number(1234567.0), number(-2.0)), ("0.25".into(), "1.235e6".into(), "-2".into()));
    }
}
