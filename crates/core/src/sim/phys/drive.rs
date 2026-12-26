//! Gears, clutches, tyres, engines and vehicles that move along a line.
use super::parts::{along, Asm};
use crate::value::R;
use std::f64::consts::TAU;

impl Asm<'_> {
    /// Speeds that add up to zero with weights `k`; the torques share one unknown.
    fn mesh(&mut self, k: &[(usize, f64)]) {
        let l = self.inner("t_mesh", "N*m");
        let terms: Vec<_> = k.iter().map(|(p, a)| (self.at(*p), *a)).collect();
        self.net.row(&terms);
        k.iter().for_each(|(p, a)| self.draw(*p, l, *a));
    }
    /// Friction between two sides up to a limit that a signal may set: `f = most*tanh(v/tol)`.
    fn slip(&mut self, v: usize, f: usize, load: usize, k: f64, tol: f64) {
        self.net.law(&[f, v, load], move |x, _, g| {
            let (n, t) = (x[2].max(0.0), (x[1] / tol).tanh());
            (g[0], g[1], g[2]) = (1.0, -k * n * (1.0 - t * t) / tol, if x[2] > 0.0 { -k * t } else { 0.0 });
            x[0] - k * n * t
        });
    }
    /// The blocks of this file. False if `k` is none of them.
    pub fn driveline(&mut self, k: &str) -> R<bool> {
        let f = self.f;
        match k {
            "PlanetaryGear" => {
                // (1 + g)*wC = wS + g*wR
                let g = f.pos("ratio")?;
                if g <= 1.0 {
                    return f.fail("the ring must have more teeth than the sun, so the ratio must be greater than 1.");
                }
                self.mesh(&[(0, -1.0 - g), (1, g), (2, 1.0)]);
            }
            "Differential" => self.mesh(&[(0, 1.0), (1, -f.pos("ratio")? / 2.0), (2, -f.pos("ratio")? / 2.0)]),
            "WormGear" => {
                let r = f.v("ratio")?;
                if r == 0.0 {
                    return f.fail("the gear ratio must not be zero.");
                }
                let (e1, e2, p0) = (f.pos("eff_WG")?, f.pos("eff_GW")?, f.pos("P_th")?);
                if e1 > 1.0 || e2 > 1.0 {
                    return f.fail("an efficiency must not be greater than 1.");
                }
                self.net.row(&[(self.at(0), 1.0), (self.at(1), -r)]);
                let (a, b) = (self.flow(0, "t_W"), self.flow(1, "t_G"));
                // Which side drives decides which efficiency counts; the change is gradual around no power.
                let w = self.at(0);
                self.net.law(&[b, a, w], move |x, _, g| {
                    let s = (x[1] * x[2] / p0).tanh();
                    let (m, d) = ((e1 + 1.0 / e2) / 2.0, (e1 - 1.0 / e2) / 2.0);
                    let (e, de) = (m + d * s, d * (1.0 - s * s) / p0);
                    (g[0], g[1], g[2]) = (1.0, r * (e + x[1] * de * x[2]), r * x[1] * x[1] * de);
                    x[0] + r * x[1] * e
                });
            }
            "BeltDrive" => {
                let (ra, rb) = (f.pos("rA")?, f.pos("rB")? * if f.is("direction", "Crossed") { -1.0 } else { 1.0 });
                // Pull by which the taut side exceeds the slack one, by the rope friction equation.
                let e = (f.pos("mu")? * f.pos("wrap")?).exp();
                let most = 2.0 * f.pos("tension")? * (e - 1.0) / (e + 1.0);
                let (v, p, n) = (self.inner("v_slip", "m/s"), self.inner("pull", "N"), self.inner("most", "N"));
                self.net.row_with(&[(n, 1.0)], &[], -most);
                self.net.row(&[(v, 1.0), (self.at(0), -ra), (self.at(1), rb)]);
                self.draw(0, p, ra);
                self.draw(1, p, -rb);
                self.slip(v, p, n, 1.0, f.pos("v_tol")?);
            }
            "FrictionClutch" => {
                let (v, t) = self.branch(1, 2, "");
                self.slip(v, t, self.at(0), f.pos("faces")? * f.pos("mu")? * f.pos("r_eff")?, f.pos("w_tol")?);
            }
            "DiscBrake" => {
                let t = self.flow(1, "t");
                self.slip(self.at(1), t, self.at(0), 2.0 * f.pos("mu")? * f.pos("r_eff")?, f.pos("w_tol")?);
            }
            "OneWayClutch" => {
                let (v, t) = self.branch(0, 1, "");
                let c = f.pos("D")?;
                self.net.law(&[v, t], move |x, p, g| {
                    (g[0], g[1]) = (if p == 1 { -c } else { 0.0 }, 1.0);
                    x[1] - if p == 1 { c * x[0] } else { 0.0 }
                }).pieces(|x| (x[0] > 0.0) as u32).marks(|x, push| push(x[0]));
            }
            "Leadscrew" => {
                let l = f.pos("lead")? / TAU * if f.is("hand", "Left-hand") { -1.0 } else { 1.0 };
                self.net.row(&[(self.at(1), 1.0), (self.at(0), -l)]);
                let (t, p) = (self.flow(0, "t"), self.flow(1, "f"));
                self.net.row(&[(t, 1.0), (p, l)]);
            }
            "SliderCrank" => {
                // The slider moves along the line through the shaft; angle 0 is the far end.
                let (r, l) = (f.pos("crank")?, f.pos("rod")?);
                if l <= r {
                    return f.fail("the rod must be longer than the crank.");
                }
                let (w, v, t, p, a, s) = (self.at(0), self.at(1), self.flow(0, "t"), self.flow(1, "f"), self.inner("angle", "rad"), self.inner("arm", "m"));
                self.net.state(a, &[(w, 1.0)], f.v("theta0")?, 4);
                self.net.law(&[s, a], move |x, _, g| {
                    let (sn, cs) = x[1].sin_cos();
                    let q = (l * l - r * r * sn * sn).sqrt();
                    (g[0], g[1]) = (1.0, r * cs + r * r * (cs * cs - sn * sn) / q + (r * r * sn * cs).powi(2) / q.powi(3));
                    x[0] + r * sn + r * r * sn * cs / q
                });
                self.net.law(&[v, w, s], |x, _, g| {
                    (g[0], g[1], g[2]) = (1.0, -x[2], -x[1]);
                    x[0] - x[1] * x[2]
                });
                self.net.law(&[t, p, s], |x, _, g| {
                    (g[0], g[1], g[2]) = (1.0, x[2], x[1]);
                    x[0] + x[1] * x[2]
                });
            }
            "TireMagicFormula" => {
                let c = [f.pos("B")?, f.pos("C")?, f.pos("D")?, f.v("E")?];
                let (r, vt) = (f.pos("radius")?, f.pos("V_th")?);
                let (n, axle, hub, out) = (self.at(0), self.at(1), self.at(2), self.at(3));
                let push = self.inner("F_x", "N");
                self.draw(1, push, r);
                self.draw(2, push, -1.0);
                // Slip in terms of the speed of the hub, which must not divide by zero.
                self.net.law(&[out, axle, hub], move |x, _, g| {
                    let (v, s) = (x[2], r * x[1] - x[2]);
                    let (d, dd) = if v.abs() >= vt { (v.abs(), v.signum()) } else { ((vt + v * v / vt) / 2.0, v / vt) };
                    (g[0], g[1], g[2]) = (1.0, -r / d, 1.0 / d + s * dd / (d * d));
                    x[0] - s / d
                });
                self.net.law(&[push, n, out], move |x, _, g| {
                    let [b, c, d, e] = c;
                    let (z, k) = (x[1].max(0.0), b * x[2]);
                    let u = k - e * (k - k.atan());
                    let y = (c * u.atan()).sin();
                    let du = b * (1.0 - e * (1.0 - 1.0 / (1.0 + k * k)));
                    (g[0], g[1], g[2]) = (1.0, if x[1] > 0.0 { -d * y } else { 0.0 }, -z * d * (c * u.atan()).cos() * c / (1.0 + u * u) * du);
                    x[0] - z * d * y
                });
            }
            "VehicleBody" => {
                // Ports: headwind W, incline beta, hub H; speed V, normal forces on each front and rear wheel.
                let (wind, tilt, v) = (self.at(0), self.at(1), self.at(2));
                let (m, a, b, h, gr) = (f.pos("mass")?, f.pos("a")?, f.pos("b")?, f.v("h")?, f.nonneg("g")?);
                let drag = 0.5 * f.nonneg("rho")? * f.nonneg("Cd")? * f.nonneg("area")?;
                let push = self.flow(2, "F");
                let (fd, up, down, acc) = (self.inner("F_drag", "N"), self.inner("F_slope", "N"), self.inner("F_weight", "N"), self.inner("a", "m/s^2"));
                self.net.law(&[fd, v, wind], move |x, _, g| {
                    let u = x[1] + x[2];
                    (g[0], g[1], g[2]) = (1.0, -2.0 * drag * u.abs(), -2.0 * drag * u.abs());
                    x[0] - drag * u * u.abs()
                });
                self.net.law(&[up, tilt], move |x, _, g| {
                    (g[0], g[1]) = (1.0, -m * gr * x[1].cos());
                    x[0] - m * gr * x[1].sin()
                });
                self.net.law(&[down, tilt], move |x, _, g| {
                    (g[0], g[1]) = (1.0, m * gr * x[1].sin());
                    x[0] - m * gr * x[1].cos()
                });
                self.net.row(&[(acc, m), (push, -1.0), (fd, 1.0), (up, 1.0)]);
                self.net.state(v, &[(acc, 1.0)], f.v("v0")?, 4);
                self.net.row(&[(self.at(3), 1.0), (v, -1.0)]);
                for (p, side, n, s) in [(4, b, f.pos("n_front")?, -1.0), (5, a, f.pos("n_rear")?, 1.0)] {
                    let c = 1.0 / (n * (a + b));
                    self.net.row(&[(self.at(p), 1.0), (down, -side * c), (fd, -s * h * c), (up, -s * h * c), (acc, -s * h * m * c)]);
                }
            }
            "Engine" => {
                // Throttle T, block B, shaft F.
                let (w, t) = self.branch(2, 1, "");
                let j = f.nonneg("J")?;
                let (made, s) = (self.inner("torque", "N*m"), self.at(0));
                if j > 0.0 {
                    self.net.state(w, &[(t, 1.0 / j), (made, 1.0 / j)], f.v("w0")?, 2);
                } else {
                    self.net.row(&[(t, 1.0), (made, 1.0)]);
                }
                let table = f.is("model", "Tabulated torque");
                let (x, y) = (f.num["speeds"].clone(), f.num["torques"].clone());
                if table && (x.len() != y.len() || x.len() < 2 || x.windows(2).any(|w| !(w[1] > w[0])) || y.iter().any(|v| !v.is_finite())) {
                    return f.fail("the speeds must increase and match the vector of torques.");
                }
                let (p, w0, stop) = (f.pos("P_max")?, f.pos("w_max")?, f.pos("w_stop")?);
                self.net.law(&[made, w, s], move |u, _, g| {
                    let (full, slope) = if u[1] >= stop {
                        (0.0, 0.0)
                    } else if table {
                        along(&x, &y, u[1], false)
                    } else {
                        // Power p*(z + z^2 - z^3), at its peak where z = 1.
                        let z = u[1].max(0.0) / w0;
                        (p / w0 * (1.0 + z - z * z), if u[1] > 0.0 { p / (w0 * w0) * (1.0 - 2.0 * z) } else { 0.0 })
                    };
                    let c = u[2].clamp(0.0, 1.0);
                    (g[0], g[1], g[2]) = (1.0, -c * slope, if c == u[2] { -full } else { 0.0 });
                    u[0] - c * full
                }).marks(move |u, push| push(u[1] - stop));
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
