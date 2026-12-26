//! Pictures of aerospace and radar blocks: a small drawing in the middle, and the names of the ports.
use super::*;
use rustlab_core::sim::aero;

pub(super) fn picture(d: &Ink, b: &Block, shown: Option<&[f64]>) -> bool {
    let Some(f) = aero::def(&b.kind) else { return false };
    if aero::shows(&b.kind) {
        dial(d, b, shown.unwrap_or(&[]));
        return true;
    }
    d.frame();
    let (i, o) = aero::ports(b).unwrap_or_default();
    // Between the names of the ports.
    let wide = |v: &[&str]| v.iter().map(|s| d.width(s, 9.5 * d.k)).fold(0.0, f32::max) + 6.0 * d.k;
    let few = f.spec.group.ends_with("Conversions") || f.spec.group.ends_with("Quaternions") && i.len() == 1 && o.len() == 1;
    let (l, r) = if few { (0.0, 0.0) } else { (wide(&i), wide(&o)) };
    let (l, r) = if d.flip { (r, l) } else { (l, r) };
    let q = if d.rot % 2 == 0 { Rect::from_min_max(d.r.min + vec2(l, 0.0), d.r.max - vec2(r, 0.0)) } else { d.r.shrink(12.0 * d.k) };
    if q.width() > 8.0 * d.k {
        symbol(&Ink { r: q, ..*d }, b, f);
    }
    if !few && d.k >= 0.5 {
        d.ports(b, &i, &o);
    }
    true
}
fn symbol(d: &Ink, b: &Block, f: &aero::Def) {
    let g = |n: &str| b.get(n);
    // A square in the middle, so that shapes keep their form.
    let side = d.r.width().min(d.r.height()) * 0.62;
    let q = Ink { r: Rect::from_center_size(d.r.center(), vec2(side, side)), flip: false, rot: 0, ..*d };
    let line = |v: &[(f32, f32)]| q.p.add(Shape::line(v.iter().map(|x| q.at(x.0, x.1)).collect(), q.stroke()));
    let arc = |x: f32, y: f32, r: f32, a: f32, z: f32| line(&(0..=20).map(|i| a + (z - a) * i as f32 / 20.0).map(|t| (x + r * t.cos(), y - r * t.sin())).collect::<Vec<_>>());
    let tau = std::f32::consts::TAU;
    match b.kind.as_str() {
        "ThreeDOFBody" | "SixDOFEuler" | "SixDOFQuaternion" | "PointMass4" | "PointMass6" | "AeroForces" => {
            // An aircraft from above.
            line(&[(0.5, 0.0), (0.56, 0.3), (1.0, 0.55), (1.0, 0.63), (0.56, 0.55), (0.54, 0.82), (0.7, 0.93), (0.7, 1.0), (0.5, 0.95), (0.3, 1.0), (0.3, 0.93), (0.46, 0.82), (0.44, 0.55), (0.0, 0.63), (0.0, 0.55), (0.44, 0.3), (0.5, 0.0)]);
        }
        "OrbitPropagator" | "WGS84Gravity" | "ZonalGravity" => {
            q.p.circle_stroke(q.at(0.5, 0.5), side * 0.24, q.stroke());
            line(&(0..=32).map(|i| i as f32 / 32.0 * tau).map(|t| (0.5 + 0.5 * t.cos() * 0.94 + 0.18 * t.sin(), 0.5 - 0.3 * t.sin() + 0.2 * t.cos())).collect::<Vec<_>>());
            q.p.circle_filled(q.at(0.97, 0.7), side * 0.05, q.line);
        }
        "ISAAtmosphere" | "COESAAtmosphere" => {
            line(&[(0.95, 1.0), (0.45, 0.65), (0.45, 0.4), (0.7, 0.0)]);
            line(&[(0.05, 0.0), (0.05, 1.0), (1.0, 1.0)]);
        }
        "DrydenTurbulence" | "WindShear" => [0.2, 0.5, 0.8].into_iter().for_each(|y| {
            line(&(0..=16).map(|i| i as f32 / 16.0).map(|x| (x, y + 0.08 * (x * tau * 1.5).sin())).collect::<Vec<_>>());
        }),
        "DiscreteGust" => {
            line(&(0..=24).map(|i| i as f32 / 24.0).map(|x| (x, 0.9 - 0.4 * (1.0 - ((x * 1.6 - 0.3).clamp(0.0, 1.0) * tau / 2.0).cos()))).collect::<Vec<_>>());
        }
        "LinearActuator" | "NonlinearActuator" => {
            line(&(0..=30).map(|i| i as f32 / 30.0).map(|x| (x, 0.3 + 0.7 * (-5.0 * x).exp() * (9.0 * x).cos())).collect::<Vec<_>>());
        }
        "TurbofanEngine" => {
            line(&[(0.0, 0.2), (0.5, 0.05), (1.0, 0.3), (1.0, 0.7), (0.5, 0.95), (0.0, 0.8), (0.0, 0.2)]);
            line(&[(0.25, 0.14), (0.25, 0.86)]);
        }
        "Accelerometer" | "Gyroscope" | "IMU" => {
            arc(0.5, 0.5, 0.45, 0.0, tau);
            line(&[(0.5, 0.9), (0.5, 0.1)]);
            line(&[(0.1, 0.5), (0.9, 0.5)]);
        }
        "RectangularWaveform" => { line(&[(0.0, 0.8), (0.15, 0.8), (0.15, 0.2), (0.4, 0.2), (0.4, 0.8), (0.7, 0.8), (0.7, 0.2), (0.95, 0.2), (0.95, 0.8)]); }
        "LinearFMWaveform" | "FMCWWaveform" => { line(&(0..=60).map(|i| i as f32 / 60.0).map(|x| (x, 0.5 - 0.35 * (tau * (0.5 * x + 3.0 * x * x)).sin())).collect::<Vec<_>>()); }
        "RadarTransmitter" | "ReceiverPreamp" => { line(&[(0.1, 0.1), (0.95, 0.5), (0.1, 0.9), (0.1, 0.1)]); }
        "RadarRadiator" | "RadarCollector" => {
            line(&[(0.1, 0.1), (0.5, 0.45), (0.9, 0.1)]);
            line(&[(0.5, 0.1), (0.5, 1.0)]);
        }
        "CFARDetector" | "CFARDetector2D" => {
            line(&[(0.0, 0.8), (0.15, 0.65), (0.25, 0.8), (0.4, 0.7), (0.5, 0.1), (0.6, 0.75), (0.75, 0.65), (0.85, 0.8), (1.0, 0.7)]);
            line(&[(0.0, 0.5), (0.35, 0.5), (0.35, 0.35), (0.65, 0.35), (0.65, 0.5), (1.0, 0.5)]);
        }
        "BeamscanEstimator" | "MVDREstimator" | "MUSICEstimator" => {
            line(&(0..=60).map(|i| i as f32 / 60.0).map(|x| (x, 0.9 - 0.8 * (-((x - 0.3) / 0.05).powi(2)).exp() - 0.6 * (-((x - 0.7) / 0.05).powi(2)).exp())).collect::<Vec<_>>());
        }
        k if k.starts_with("Controller") => {
            d.text_in(d.r, &format!("K({})", ["v", "v1,v2", "v1,v2,v3"][(k.as_bytes()[10] - b'1') as usize % 3]), 11.0, true);
        }
        _ if f.spec.group.ends_with("Conversions") => {
            d.two(g("IU"), &format!("to {}", g("OU")));
        }
        _ => {
            let (x, y) = f.spec.name.split_once(' ').unwrap_or((f.spec.name, ""));
            let two = |a: &str, b: &str| {
                d.two(a, b);
            };
            match (aero::ports(b), f.spec.group.ends_with("Quaternions")) {
                (Some((i, o)), true) if i.len() == 1 && o.len() == 1 => two(i[0], &format!("to {}", o[0])),
                _ if y.is_empty() => {
                    d.text(x);
                }
                _ => two(x, y),
            }
        }
    }
}
/// Instruments as in a cockpit.
fn dial(d: &Ink, b: &Block, v: &[f64]) {
    let v = |i: usize| v.get(i).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
    let (c, r) = (d.r.center(), d.r.width().min(d.r.height()) * 0.46);
    let tau = std::f32::consts::TAU;
    d.frame();
    d.p.circle_stroke(c, r, d.stroke());
    let hand = |turn: f64, from: f32, to: f32, w: f32| {
        let (s, k) = (turn.fract() as f32 * tau).sin_cos();
        d.p.line_segment([c + vec2(s, -k) * r * from, c + vec2(s, -k) * r * to], Stroke::new(w * d.k, d.line));
    };
    let label = |turn: f64, s: &str| {
        let (x, y) = (turn.fract() as f32 * tau).sin_cos();
        d.p.text(c + vec2(x, -y) * r * 0.74, Align2::CENTER_CENTER, s, FontId::proportional(7.5 * d.k), d.line);
    };
    match b.kind.as_str() {
        "AltimeterIndicator" => {
            let ft = v(0) / 0.3048;
            for i in 0..10 {
                hand(i as f64 / 10.0, 0.88, 1.0, 1.0);
                label(i as f64 / 10.0, &i.to_string());
            }
            hand((ft / 1e4).rem_euclid(1.0), 0.0, 0.45, 2.2);
            hand((ft / 1e3).rem_euclid(1.0), 0.0, 0.8, 1.2);
        }
        "AirspeedIndicator" => {
            let top = b.get("Limit").trim().parse::<f64>().ok().filter(|v| *v > 0.0).unwrap_or(200.0);
            for i in 0..=8 {
                let t = 0.05 + 0.9 * i as f64 / 8.0;
                hand(t, 0.88, 1.0, 1.0);
                if i % 2 == 0 {
                    label(t, &number(top * i as f64 / 8.0));
                }
            }
            hand(0.05 + 0.9 * (v(0) * 3600.0 / 1852.0 / top).clamp(0.0, 1.0), 0.0, 0.85, 1.6);
        }
        "HeadingIndicator" => {
            // The card turns, the aircraft stays.
            let h = v(0) / 360.0;
            for i in 0..12 {
                let t = (i as f64 / 12.0 - h).rem_euclid(1.0);
                hand(t, 0.88, 1.0, 1.0);
                label(t, ["N", "3", "6", "E", "12", "15", "S", "21", "24", "W", "30", "33"][i]);
            }
            hand(0.0, 0.05, 0.5, 2.0);
            hand(0.5, 0.0, 0.3, 2.0);
        }
        _ => {
            let (s, k) = (-(v(0).to_radians()) as f32).sin_cos();
            let y = (v(1) as f32 / 45.0).clamp(-0.9, 0.9) * r;
            let at = |x: f32, u: f32| c + vec2(x * k - u * s, x * s + u * k);
            let bar = |u: f32, w: f32, t: f32| {
                let w = w.min((r * r - u * u).max(0.0).sqrt());
                d.p.line_segment([at(-w, u), at(w, u)], Stroke::new(t * d.k, d.line));
            };
            bar(y, r, 1.6);
            for i in [-20.0f32, -10.0, 10.0, 20.0] {
                let u = y - i / 45.0 * r;
                if u.abs() < r * 0.9 {
                    bar(u, r * 0.22, 0.8);
                }
            }
            let own = Stroke::new(2.0 * d.k, Color32::from_rgb(235, 150, 40));
            d.p.line_segment([c - vec2(0.5 * r, 0.0), c - vec2(0.15 * r, 0.0)], own);
            d.p.line_segment([c + vec2(0.15 * r, 0.0), c + vec2(0.5 * r, 0.0)], own);
            d.p.circle_filled(c, 1.5 * d.k, own.color);
        }
    }
}
