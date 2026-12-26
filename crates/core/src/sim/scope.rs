//! The window of a scope: which part of a run it shows, by time span and trigger.
use super::kernel::eval_in;
use super::{workspace, Block, Model};
use crate::interp::Interp;
use crate::value::*;

#[derive(Default)]
pub struct View {
    /// First and last row (exclusive) worth drawing.
    pub rows: Option<(usize, usize)>,
    pub span: Option<(f64, f64)>,
    /// Signal, level and time of the trigger.
    pub mark: Option<(usize, f64, Option<f64>)>,
    pub note: String,
}
/// Times at which a signal crosses a level, with the direction of the crossing. After one it must
/// first go back by the hysteresis.
pub fn edges(t: &[f64], y: &[f64], level: f64, hyst: f64, jumps: bool) -> Vec<(f64, bool)> {
    let mut o = vec![];
    let (mut low, mut high) = (false, false);
    for k in 0..y.len() {
        let v = y[k];
        let cross = |to: f64| if jumps || k == 0 || y[k] == y[k - 1] { t[k] } else { t[k - 1] + (t[k] - t[k - 1]) * ((to - y[k - 1]) / (y[k] - y[k - 1])).clamp(0.0, 1.0) };
        if low && v >= level {
            o.push((cross(level), true));
            low = false;
        } else if high && v <= level {
            o.push((cross(level), false));
            high = false;
        }
        low |= v < level && v <= level - hyst;
        high |= v > level && v >= level + hyst;
        if v < level {
            high = false;
        }
        if v > level {
            low = false;
        }
    }
    o
}
pub fn view(it: &mut Interp, m: &Model, b: &Block, t: &[f64], tr: &super::Trace, w: usize) -> R<View> {
    let (mode, auto) = (b.get("TriggerMode"), b.get("TimeSpan").trim() == "auto");
    let n = t.len();
    if n < 2 || mode == "Off" && auto {
        return Ok(View::default());
    }
    let vars = workspace::vars(it, m).unwrap_or_default();
    let mut num = |k: &str| -> R<Vec<f64>> {
        let bad = |e: &str| MError::new("Simulink:Parameters:InvParamSetting", format!("Invalid setting in block '{}' for parameter '{k}': {e}", b.name));
        let v = eval_in(it, &vars, b.get(k)).map_err(|e| bad(&e.msg))?;
        let v = v.tensor().map_err(|e| bad(&e.msg))?.re.clone();
        if v.is_empty() || v[0].is_nan() { Err(bad("it must be a number.")) } else { Ok(v) }
    };
    let (t0, t1) = (t[0], t[n - 1]);
    let span = if auto { (t1 - t0) / 5.0 } else { num("TimeSpan")?[0] };
    if !(span > 0.0) {
        return err(format!("The time span of '{}' must be positive.", b.name));
    }
    let mut v = View::default();
    let mut from = (t1 - span).max(t0);
    if mode != "Off" {
        let c = num("TriggerChannel")?[0];
        if c.fract() != 0.0 || !(1.0..=w as f64).contains(&c) {
            return err(format!("The trigger source of '{}' must be a number from 1 to {w}.", b.name));
        }
        let c = c as usize - 1;
        let (level, hyst, width) = (num("TriggerLevel")?[0], num("TriggerHysteresis")?[0].abs(), num("TriggerWidth")?);
        let (place, delay, hold) = (num("TriggerPosition")?[0].clamp(0.0, 100.0) / 100.0, num("TriggerDelay")?[0], num("TriggerHoldoff")?[0]);
        let mut a = 0;
        let jumps = tr.ports.iter().find(|p| { a += p.0; c < a }).is_some_and(|p| p.1);
        let y: Vec<f64> = (0..n).map(|k| tr.data[k * w + c]).collect();
        let e = edges(t, &y, level, hyst, jumps);
        let want = |up: bool| match b.get("TriggerPolarity") { "Rising" => up, "Falling" => !up, _ => true };
        let hits: Vec<f64> = match b.get("TriggerType") {
            // A pulse ends with the edge opposite to the one that began it.
            "Pulse Width" => e.windows(2).filter(|p| want(p[0].1) && p[1].1 != p[0].1).filter(|p| { let d = p[1].0 - p[0].0; d >= width[0] && d <= width.get(1).copied().unwrap_or(f64::INFINITY) }).map(|p| p[1].0).collect(),
            "Timeout" => {
                let d = width.iter().copied().find(|v| *v > 0.0 && v.is_finite()).unwrap_or(f64::INFINITY);
                let e: Vec<f64> = e.iter().filter(|p| want(p.1)).map(|p| p.0).collect();
                e.iter().enumerate().filter(|(k, x)| e.get(k + 1).copied().unwrap_or(t1) - **x > d).map(|(_, x)| x + d).collect()
            }
            _ => e.iter().filter(|p| want(p.1)).map(|p| p.0).collect(),
        };
        let mut last = f64::NEG_INFINITY;
        let hits: Vec<f64> = hits.into_iter().filter(|x| { let k = *x - last >= hold; if k { last = *x; } k }).collect();
        // The latest trigger whose window is complete, or the latest of all.
        let end = |x: f64| x + delay + (1.0 - place) * span;
        let hit = if mode == "Once" { hits.first().copied() } else { hits.iter().rev().copied().find(|x| end(*x) <= t1 + 1e-9 * span && end(*x) - span >= t0 - 1e-9 * span).or(hits.last().copied()) };
        v.mark = Some((c, level, hit));
        match hit {
            Some(x) => from = end(x) - span,
            None if mode == "Auto" => {}
            None => {
                v.note = "Waiting for a trigger".into();
                v.rows = Some((0, 0));
            }
        }
    }
    v.span = Some((from, from + span));
    v.rows = v.rows.or_else(|| Some((t.partition_point(|x| *x < from).saturating_sub(1), (t.partition_point(|x| *x <= from + span) + 1).min(n))));
    Ok(v)
}
#[test]
fn edges_need_the_hysteresis() {
    let t = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let y = [-1.0, 1.0, -0.1, 0.1, -1.0, 1.0, -1.0];
    assert_eq!(edges(&t, &y, 0.0, 0.0, false).len(), 6);
    assert_eq!(edges(&t, &y, 0.0, 0.5, false), vec![(0.5, true), (1.0 + 1.0 / 1.1, false), (4.5, true), (5.5, false)]);
    assert_eq!(edges(&t, &y, 0.0, 0.5, true)[0], (1.0, true));
}
