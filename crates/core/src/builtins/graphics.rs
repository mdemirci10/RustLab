//! Plotting commands. They only edit the figure model; rendering lives in `plot`.
use super::*;
use crate::plot::{colormap, limits, Axes, Dash, Figure, Kind, Line, Rgb, COLORS};

fn color_name(s: &str) -> Option<Rgb> {
    Some(match s {
        "r" | "red" => [255, 0, 0],
        "g" | "green" => [0, 255, 0],
        "b" | "blue" => [0, 0, 255],
        "c" | "cyan" => [0, 255, 255],
        "m" | "magenta" => [255, 0, 255],
        "y" | "yellow" => [255, 255, 0],
        "k" | "black" => [0, 0, 0],
        "w" | "white" => [255, 255, 255],
        s if s.starts_with('#') && s.len() == 7 && s.is_ascii() => {
            let h = |i| u8::from_str_radix(&s[i..i + 2], 16).ok();
            [h(1)?, h(3)?, h(5)?]
        }
        _ => return None,
    })
}
pub fn color(v: &Value) -> R<Rgb> {
    if let Some(s) = v.str_opt() {
        return color_name(&s).ok_or_else(|| MError::new("", format!("Invalid color '{s}'.")));
    }
    let t = num(v)?;
    if t.re.len() != 3 {
        return err("Colors must be given as an RGB triplet or a color name.");
    }
    Ok([0, 1, 2].map(|k| (t.re[k].clamp(0.0, 1.0) * 255.0).round() as u8))
}
#[derive(Default, Clone)]
struct Spec {
    color: Option<Rgb>,
    dash: Option<Dash>,
    marker: Option<char>,
}
fn dash_name(s: &str) -> Option<Dash> {
    Some(match s {
        "-" => Dash::Solid,
        "--" => Dash::Dashed,
        ":" => Dash::Dotted,
        "-." => Dash::DashDot,
        "none" => Dash::None,
        _ => return None,
    })
}
/// Parse a line specification such as `r--o`; None when the text is not one.
fn spec(s: &str) -> Option<Spec> {
    let mut o = Spec::default();
    let mut r = s;
    while !r.is_empty() {
        if let Some((k, d)) = ["--", "-.", "-", ":"].iter().find(|p| r.starts_with(**p)).map(|p| (p.len(), dash_name(p))) {
            o.dash = d;
            r = &r[k..];
            continue;
        }
        let c = r.chars().next()?;
        if let Some(rgb) = color_name(&c.to_string()) {
            o.color = Some(rgb);
        } else if "o+*.xsd^v><ph".contains(c) {
            o.marker = Some(c);
        } else {
            return None;
        }
        r = &r[c.len_utf8()..];
    }
    Some(o)
}
fn marker_name(s: &str) -> Option<char> {
    Some(match s {
        "none" => return None,
        "square" => 's',
        "diamond" => 'd',
        "pentagram" => 'p',
        "hexagram" => 'h',
        s => s.chars().next()?,
    })
}
/// Name-value properties shared by line-like objects.
fn style(l: &mut Line, name: &mut String, k: &str, v: &Value) -> R<bool> {
    match k.to_lowercase().as_str() {
        "color" => l.color = color(v)?,
        "linewidth" => l.width = v.scalar()? * 1.33,
        "linestyle" => l.dash = dash_name(&v.str()?).ok_or_else(|| MError::new("", "Invalid line style."))?,
        "marker" => l.marker = marker_name(&v.str()?),
        "markersize" => l.msize = v.scalar()? * 1.33,
        "markerfacecolor" => {
            l.mfill = match v.str_opt().as_deref() {
                Some("none") => None,
                Some("auto" | "flat") => Some(l.color),
                _ => Some(color(v)?),
            }
        }
        "markeredgecolor" => l.color = color(v)?,
        "displayname" => *name = v.str()?,
        _ => return Ok(false),
    }
    Ok(true)
}
/// Split trailing `'Name', value` pairs from positional arguments.
fn split_props(a: &mut Vec<Value>) -> Vec<(String, Value)> {
    let known = ["color", "linewidth", "linestyle", "marker", "markersize", "markerfacecolor", "markeredgecolor", "displayname", "facecolor", "edgecolor", "facealpha", "barwidth", "fontsize", "normalization", "binwidth", "numbins", "label", "parent", "horizontalalignment", "fontweight", "interpreter", "location", "autoscalefactor", "levellist", "showtext", "handlevisibility", "basevalue", "capsize"];
    let mut o = vec![];
    while a.len() >= 2 {
        let i = a.len() - 2;
        match a[i].str_opt() {
            Some(s) if known.contains(&s.to_lowercase().as_str()) => {
                let v = a.pop().unwrap();
                a.pop();
                o.insert(0, (s.to_lowercase(), v));
            }
            _ => break,
        }
    }
    o
}
fn new_line(x: Vec<f64>, y: Vec<f64>, c: Rgb) -> Line {
    Line { x, y, z: None, color: c, width: 1.5, dash: Dash::Solid, marker: None, msize: 8.0, mfill: None }
}
fn cols(t: &Tensor) -> Vec<Vec<f64>> {
    if t.is_vector() || t.re.is_empty() {
        return vec![t.re.clone()];
    }
    (0..t.cols()).map(|j| t.re[j * t.rows()..(j + 1) * t.rows()].to_vec()).collect()
}
/// Match x data (vector or matrix) against the columns of y.
fn series(x: Option<&Tensor>, y: &Tensor) -> R<Vec<(Vec<f64>, Vec<f64>)>> {
    let mut ys = cols(y);
    let Some(x) = x else {
        return Ok(ys.into_iter().map(|y| ((1..=y.len()).map(|i| i as f64).collect(), y)).collect());
    };
    let xs = cols(x);
    if xs.len() == 1 && ys[0].len() != xs[0].len() && !y.is_vector() && y.cols() == xs[0].len() {
        ys = cols(&crate::ops::transpose_t(y, false));
    }
    let n = xs.len().max(ys.len());
    if (xs.len() != n && xs.len() != 1) || (ys.len() != n && ys.len() != 1) {
        return err("Vectors must be the same length.");
    }
    let r: Vec<_> = (0..n).map(|k| (xs[k.min(xs.len() - 1)].clone(), ys[k.min(ys.len() - 1)].clone())).collect();
    if r.iter().any(|(x, y)| x.len() != y.len()) {
        return err_id("MATLAB:samelen", "Vectors must be the same length.");
    }
    Ok(r)
}
fn handles(h: Vec<u32>, n: usize) -> R<Vec<Value>> {
    if n == 0 { Ok(vec![]) } else { one(Tensor::col(h.into_iter().map(|x| x as f64).collect())) }
}
/// Leading axes handle argument: make those axes current.
fn axes_arg(it: &mut Interp, a: &mut Vec<Value>) {
    if let Some(k) = (1..a.len()).rev().find(|k| a[k - 1].str_opt().is_some_and(|s| s.eq_ignore_ascii_case("parent")) && !a[*k].is_text()) {
        let h = Interp::handle_ids(&a[k]).unwrap_or_else(|| a[k].clone());
        a.drain(k - 1..=k);
        a.insert(0, h);
        a.push(Value::empty());
        axes_arg(it, a);
        a.pop();
        return;
    }
    if a.len() < 2 || a[0].numel() != 1 || !a[0].is_numeric() {
        return;
    }
    let h = a[0].scalar().unwrap_or(0.0);
    if h <= 1000.0 || h.fract() != 0.0 {
        return;
    }
    for f in it.gfx.figs.values_mut() {
        if let Some(i) = f.axes.iter().position(|x| x.id as f64 == h) {
            f.cur = i;
            it.gfx.current = f.num;
            a.remove(0);
            return;
        }
    }
}

fn plot(it: &mut Interp, mut a: Vec<Value>, nargout: usize, log: [bool; 2], three: bool) -> R<Vec<Value>> {
    axes_arg(it, &mut a);
    let props = split_props(&mut a);
    let mut out: Vec<(Line, Spec)> = vec![];
    let mut i = 0;
    while i < a.len() {
        if a[i].is_text() {
            return err(format!("Invalid or unsupported plot argument '{}'.", a[i].str().unwrap_or_default()));
        }
        let mut d = vec![num(&a[i])?.clone()];
        i += 1;
        let want = if three { 3 } else { 2 };
        while d.len() < want && i < a.len() && !a[i].is_text() {
            d.push(num(&a[i])?.clone());
            i += 1;
        }
        let mut s = Spec::default();
        if i < a.len() {
            if let Some(t) = a[i].str_opt() {
                s = spec(&t).ok_or_else(|| MError::new("", format!("Invalid or unsupported plot argument '{t}'.")))?;
                i += 1;
            }
        }
        if three {
            if d.len() < 3 {
                return err("Not enough input arguments.");
            }
            let xy = series(Some(&d[0]), &d[1])?;
            let xz = series(Some(&d[0]), &d[2])?;
            for ((x, y), (_, z)) in xy.into_iter().zip(xz) {
                if z.len() != x.len() {
                    return err("Vectors must be the same length.");
                }
                let mut l = new_line(x, y, [0; 3]);
                l.z = Some(z);
                out.push((l, s.clone()));
            }
            continue;
        }
        if d.len() == 1 && d[0].im.is_some() {
            let t = &d[0];
            out.push((new_line(t.re.clone(), t.im.clone().unwrap(), [0; 3]), s));
            continue;
        }
        let (x, y) = if d.len() == 2 { (Some(&d[0]), &d[1]) } else { (None, &d[0]) };
        if y.re.is_empty() {
            continue;
        }
        for (x, y) in series(x, y)? {
            out.push((new_line(x, y, [0; 3]), s.clone()));
        }
    }
    // Validate properties before touching the axes.
    for (k, v) in &props {
        if !style(&mut new_line(vec![], vec![], [0; 3]), &mut String::new(), k, v)? && k != "parent" && k != "handlevisibility" {
            return err(format!("Unrecognized property '{k}' for class 'Line'."));
        }
    }
    let ax = it.gfx.ax();
    ax.prepare();
    if !ax.hold || ax.items.is_empty() {
        ax.log = [log[0], log[1], false];
    }
    ax.is3d |= three;
    if three && !ax.hold {
        ax.grid = false;
    }
    let mut h = vec![];
    for (mut l, s) in out {
        l.color = match s.color {
            Some(c) => c,
            None => it.gfx.ax().next_color(),
        };
        if let Some(m) = s.marker {
            l.marker = Some(m);
            l.dash = s.dash.unwrap_or(Dash::None);
        } else if let Some(d) = s.dash {
            l.dash = d;
        }
        let mut name = String::new();
        for (k, v) in &props {
            style(&mut l, &mut name, k, v)?;
        }
        h.push(it.gfx.add(&name, Kind::Line(l)));
    }
    handles(h, nargout)
}

/// Grids for surface-like plots from (Z), (X,Y,Z) or (X,Y,Z,C).
fn grids(a: &[Value]) -> R<(Vec<f64>, Vec<f64>, Tensor, Vec<f64>)> {
    let z = num(if a.len() >= 3 { &a[2] } else { &a[0] })?.clone();
    let (r, c) = (z.rows(), z.cols());
    if r < 2 || c < 2 {
        return err("Z must be a matrix, not a scalar or vector.");
    }
    let full = |v: &Tensor, isx: bool| -> R<Vec<f64>> {
        if v.dims == z.dims {
            return Ok(v.re.clone());
        }
        if v.re.len() != if isx { c } else { r } {
            return err("Data dimensions must agree.");
        }
        Ok((0..r * c).map(|k| v.re[if isx { k / r } else { k % r }]).collect())
    };
    let (x, y) = if a.len() >= 3 {
        (full(num(&a[0])?, true)?, full(num(&a[1])?, false)?)
    } else {
        ((0..r * c).map(|k| (k / r + 1) as f64).collect(), (0..r * c).map(|k| (k % r + 1) as f64).collect())
    };
    let cd = match (a.len(), a.last()) {
        (4, Some(v)) | (2, Some(v)) if v.numel() == r * c => num(v)?.re.clone(),
        _ => z.re.clone(),
    };
    Ok((x, y, z, cd))
}
fn surface(it: &mut Interp, mut a: Vec<Value>, n: usize, fill: bool, contour_too: bool) -> R<Vec<Value>> {
    axes_arg(it, &mut a);
    let p = split_props(&mut a);
    let edge = !p.iter().any(|(k, v)| k == "edgecolor" && v.str_opt().as_deref() == Some("none"));
    let (x, y, z, c) = grids(&a)?;
    let ax = it.gfx.ax();
    ax.prepare();
    ax.is3d = true;
    ax.grid = true;
    let id = it.gfx.add("", Kind::Surface { x: x.clone(), y: y.clone(), z: z.re.clone(), c, ny: z.rows(), nx: z.cols(), fill, edge });
    if contour_too {
        let l = levels(&z.re, 10);
        let segs = contour_segs(&x, &y, &z, &l, &it.gfx.fig().clone());
        it.gfx.add("", Kind::Segments { segs, width: 1.2 });
    }
    handles(vec![id], n)
}
fn levels(z: &[f64], n: usize) -> Vec<f64> {
    let f = || z.iter().copied().filter(|x| x.is_finite());
    let (lo, hi) = (f().fold(f64::INFINITY, f64::min), f().fold(f64::NEG_INFINITY, f64::max));
    if hi <= lo {
        return vec![lo];
    }
    // Round level spacing, as contour's automatic levels do.
    let raw = (hi - lo) / n as f64;
    let p = 10f64.powf(raw.log10().floor());
    let s = p * [1.0, 2.0, 5.0, 10.0].into_iter().find(|m| raw / p <= *m * 1.3).unwrap();
    let mut v = vec![];
    let mut k = (lo / s).floor() + 1.0;
    while k * s < hi {
        v.push(k * s);
        k += 1.0;
    }
    v
}
/// Marching squares over the grid.
fn contour_segs(x: &[f64], y: &[f64], z: &Tensor, lv: &[f64], f: &Figure) -> Vec<([f64; 4], Rgb)> {
    let (r, c) = (z.rows(), z.cols());
    let lo = z.re.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = z.re.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut o = vec![];
    for l in lv {
        let col = if let Some(m) = &f.custom_map { m[(((l - lo) / (hi - lo)).clamp(0.0, 1.0) * (m.len() - 1) as f64) as usize] } else { colormap(&f.colormap, (l - lo) / (hi - lo)).unwrap_or([0; 3]) };
        for j in 0..c - 1 {
            for i in 0..r - 1 {
                let q = [i + j * r, i + 1 + j * r, i + 1 + (j + 1) * r, i + (j + 1) * r];
                let mut p = vec![];
                for k in 0..4 {
                    let (a, b) = (q[k], q[(k + 1) % 4]);
                    let (u, v) = (z.re[a], z.re[b]);
                    if (u < *l) != (v < *l) {
                        let t = (l - u) / (v - u);
                        p.push((x[a] + t * (x[b] - x[a]), y[a] + t * (y[b] - y[a])));
                    }
                }
                if p.len() == 4 && (q.iter().map(|k| z.re[*k]).sum::<f64>() / 4.0 < *l) == (z.re[q[0]] < *l) {
                    // Resolve the saddle with the cell-centre value.
                    p.rotate_left(1);
                }
                for s in p.chunks_exact(2) {
                    o.push(([s[0].0, s[0].1, s[1].0, s[1].1], col));
                }
            }
        }
    }
    o
}
fn rect(x0: f64, x1: f64, y0: f64, y1: f64) -> Vec<(f64, f64)> {
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}
fn bars(it: &mut Interp, mut a: Vec<Value>, n: usize, horiz: bool) -> R<Vec<Value>> {
    axes_arg(it, &mut a);
    let p = split_props(&mut a);
    let stacked = take_flag(&mut a, "stacked");
    take_flag(&mut a, "grouped");
    let mut w = 0.8;
    let mut col = None;
    if let Some(s) = a.last().and_then(|v| v.str_opt()) {
        col = Some(color_name(&s).ok_or_else(|| MError::new("", format!("Invalid bar option '{s}'.")))?);
        a.pop();
    }
    if a.len() == 3 || (a.len() == 2 && a[1].numel() == 1 && a[0].numel() > 1) {
        w = a.pop().unwrap().scalar()?;
    }
    let (mut edge, mut alpha, mut name) = (Some([0, 0, 0]), 1.0, String::new());
    for (k, v) in &p {
        match k.as_str() {
            "facecolor" | "color" => col = Some(color(v)?),
            "edgecolor" => edge = if v.str_opt().as_deref() == Some("none") { None } else { Some(color(v)?) },
            "facealpha" => alpha = v.scalar()?,
            "barwidth" => w = v.scalar()?,
            "displayname" => name = v.str()?,
            _ => {}
        }
    }
    let y = num(a.last().ok_or_else(|| MError::new("", "Not enough input arguments."))?)?.clone();
    let ys = cols(&y);
    let m = ys[0].len();
    let x: Vec<f64> = if a.len() > 1 { num(&a[0])?.re.clone() } else { (1..=m).map(|x| x as f64).collect() };
    if x.len() != m {
        return err("X must be the same length as Y.");
    }
    let gap = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(f64::INFINITY, f64::min);
    let gap = if gap.is_finite() && gap > 0.0 { gap } else { 1.0 };
    let k = ys.len();
    let ax = it.gfx.ax();
    ax.prepare();
    if a.len() < 2 || x.iter().all(|x| x.fract() == 0.0) && m <= 20 {
        let mut t = x.clone();
        t.sort_by(f64::total_cmp);
        if m <= 20 {
            ax.ticks[horiz as usize] = Some(t);
        }
    }
    let mut h = vec![];
    let (mut pos, mut neg) = (vec![0.0; m], vec![0.0; m]);
    for (j, v) in ys.iter().enumerate() {
        let c = col.unwrap_or_else(|| it.gfx.ax().next_color());
        let polys = (0..m)
            .map(|i| {
                let (l, r, b, t);
                if stacked || k == 1 {
                    (l, r) = (x[i] - w * gap / 2.0, x[i] + w * gap / 2.0);
                } else {
                    let g = gap * (k as f64 / (k as f64 + 1.5)).min(0.8);
                    let s = x[i] - g / 2.0 + g * j as f64 / k as f64;
                    let pad = g / k as f64 * (1.0 - w) / 2.0;
                    (l, r) = (s + pad, s + g / k as f64 - pad);
                }
                if stacked {
                    let base = if v[i] >= 0.0 { &mut pos[i] } else { &mut neg[i] };
                    b = *base;
                    *base += v[i];
                    t = *base;
                } else {
                    (b, t) = (0.0, v[i]);
                }
                if horiz { rect(b, t, l, r) } else { rect(l, r, b, t) }
            })
            .collect();
        h.push(it.gfx.add(&name, Kind::Patch { polys, color: c, edge, alpha }));
    }
    handles(h, n)
}

pub fn set_prop(it: &mut Interp, h: f64, k: &str, v: &Value) -> R<()> {
    let key = k.to_lowercase();
    let id = h as u32;
    if h <= 1000.0 {
        return super::ui::set_figure(it, id, k, v);
    }
    if it.gfx.figs.values().any(|f| f.control(id).is_some()) {
        return super::ui::set_control(it, id, k, v);
    }
    if let Some(i) = it.gfx.item(id) {
        let mut name = i.name.clone();
        let ok = match &mut i.kind {
            Kind::Line(l) => match key.as_str() {
                "xdata" => {
                    l.x = num(v)?.re.clone();
                    true
                }
                "ydata" => {
                    l.y = num(v)?.re.clone();
                    true
                }
                "zdata" => {
                    l.z = Some(num(v)?.re.clone());
                    true
                }
                _ => style(l, &mut name, k, v)?,
            },
            Kind::Patch { color: c, edge, alpha, .. } => match key.as_str() {
                "facecolor" => {
                    *c = color(v)?;
                    true
                }
                "edgecolor" => {
                    *edge = if v.str_opt().as_deref() == Some("none") { None } else { Some(color(v)?) };
                    true
                }
                "facealpha" => {
                    *alpha = v.scalar()?;
                    true
                }
                _ => false,
            },
            Kind::Surface { edge, .. } if key == "edgecolor" => {
                *edge = v.str_opt().as_deref() != Some("none");
                true
            }
            Kind::Text { s, color: c, size, .. } => match key.as_str() {
                "string" => {
                    *s = v.str()?;
                    true
                }
                "color" => {
                    *c = color(v)?;
                    true
                }
                "fontsize" => {
                    *size = v.scalar()?;
                    true
                }
                _ => false,
            },
            _ => false,
        };
        if key == "displayname" {
            name = v.str()?;
        } else if !ok {
            if super::ui::set_other(it, id, &key, v) {
                return Ok(());
            }
            return err(format!("Unrecognized or unsupported graphics property '{k}'."));
        }
        i.name = name;
        return Ok(());
    }
    if matches!(key.as_str(), "position" | "innerposition" | "outerposition" | "units" | "parent" | "layout") {
        if let Some(n) = it.figure_of(id) {
            let ax = it.gfx.axes_by_id(id).unwrap();
            let mut p = ax.place.clone().unwrap_or(crate::controls::Place { parent: n, pos: [ax.pos[0], 1.0 - ax.pos[1] - ax.pos[3], ax.pos[2], ax.pos[3]], norm: true, row: None, col: None });
            super::ui::place_prop(it, id, &mut p, &key, v)?;
            let ax = it.gfx.axes_by_id(id).unwrap();
            // Axes among the controls of an app keep room for their labels.
            if key.starts_with("position") || key.starts_with("inner") {
                ax.inner = ax.place.is_none() || ax.inner;
            }
            ax.place = Some(p);
            return Ok(());
        }
    }
    let Some(ax) = it.gfx.axes_by_id(id) else { return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.") };
    let text = |v: &Value| -> R<String> { let v = if let Value::Struct(s) = v { s.get("String").cloned().unwrap_or_else(Value::empty) } else { v.clone() }; Ok(v.str_list()?.join(" ")) };
    let on = || -> R<bool> { Ok(match v.str_opt() { Some(s) => s == "on", None => v.is_true()? }) };
    let ix = match key.chars().next() { Some('x') => 0, Some('y') => 1, _ => 2 };
    match key.as_str() {
        "xlim" | "ylim" | "zlim" => ax.lim[ix] = Some(pair(v)?),
        "xtick" | "ytick" | "ztick" => ax.ticks[ix] = Some(num(v)?.re.clone()),
        "xticklabel" | "yticklabel" | "zticklabel" => ax.ticklabels[ix] = Some(v.str_list()?),
        "xscale" | "yscale" | "zscale" => ax.log[ix] = v.str()? == "log",
        "xgrid" | "ygrid" | "zgrid" => ax.grid = on()?,
        "ydir" => ax.ydir_rev = v.str()? == "reverse",
        "fontsize" => ax.font = v.scalar()?,
        "box" => ax.boxed = on()?,
        "view" => ax.view = pair(v)?,
        "clim" => ax.clim = Some(pair(v)?),
        "nextplot" => ax.hold = v.str()? == "add",
        "title" => ax.title = text(v)?,
        "xlabel" | "ylabel" | "zlabel" => ax.labels[ix] = text(v)?,
        "visible" => ax.off = !on()?,
        "colorbar" => ax.colorbar = on()?,
        _ if super::ui::set_other(it, id, &key, v) => {}
        _ => return err(format!("Unrecognized or unsupported graphics property '{k}'.")),
    }
    Ok(())
}
pub fn get_prop(it: &mut Interp, h: f64, k: &str) -> R<Value> {
    let key = k.to_lowercase();
    let id = h as u32;
    let rgb = |c: &Rgb| Value::from(Tensor::row(c.iter().map(|x| *x as f64 / 255.0).collect()));
    if let Some(i) = it.gfx.item(id) {
        if let Kind::Line(l) = &i.kind {
            match key.as_str() {
                "xdata" => return Ok(Tensor::row(l.x.clone()).into()),
                "ydata" => return Ok(Tensor::row(l.y.clone()).into()),
                "color" => return Ok(rgb(&l.color)),
                "linewidth" => return Ok(if l.width == 1.5 { 0.5 } else { l.width / 1.33 }.into()),
                "zdata" => return Ok(l.z.clone().map_or_else(Value::empty, |z| Tensor::row(z).into())),
                "markersize" => return Ok(l.msize.into()),
                "marker" => return Ok(Value::from(&*l.marker.map_or("none".to_string(), |m| m.to_string()))),
                "linestyle" => return Ok(Value::from(match l.dash { Dash::Solid => "-", Dash::Dashed => "--", Dash::Dotted => ":", Dash::DashDot => "-.", Dash::None => "none" })),
                _ => {}
            }
        }
        if let Kind::Text { s, color, size, x, y, z } = &i.kind {
            match key.as_str() {
                "string" => return Ok(Value::from(&**s)),
                "color" => return Ok(rgb(color)),
                "fontsize" => return Ok((*size).into()),
                "position" => return Ok(Tensor::row(vec![*x, *y, *z]).into()),
                _ => {}
            }
        }
        if let Kind::Patch { color, alpha, .. } = &i.kind {
            match key.as_str() {
                "facecolor" => return Ok(rgb(color)),
                "facealpha" => return Ok((*alpha).into()),
                _ => {}
            }
        }
        if key == "displayname" {
            return Ok(Value::from(&*i.name));
        }
    }
    if let Some(a) = it.gfx.axes_by_id(id) {
        let l = limits(a);
        match key.as_str() {
            "xlim" => return Ok(Tensor::row(vec![l[0].0, l[0].1]).into()),
            "ylim" => return Ok(Tensor::row(vec![l[1].0, l[1].1]).into()),
            "zlim" => return Ok(Tensor::row(vec![l[2].0, l[2].1]).into()),
            _ => {}
        }
        let onoff = |b: bool| Ok(Value::from(if b { "on" } else { "off" }));
        let label = |s: &str| Ok(StructArr::from_pairs(vec![("String", Value::from(s))]).into());
        let ix = match key.chars().next() { Some('x') => 0, Some('y') => 1, _ => 2 };
        match key.as_str() {
            "title" => return label(&a.title),
            "xlabel" | "ylabel" | "zlabel" => return label(&a.labels[ix]),
            "xgrid" | "ygrid" | "zgrid" => return onoff(a.grid),
            "box" => return onoff(a.boxed),
            "visible" => return onoff(!a.off),
            "xscale" | "yscale" | "zscale" => return Ok(Value::from(if a.log[ix] { "log" } else { "linear" })),
            "xtick" | "ytick" | "ztick" => return Ok(a.ticks[ix].clone().map_or_else(Value::empty, |t| Tensor::row(t).into())),
            "ydir" => return Ok(Value::from(if a.ydir_rev { "reverse" } else { "normal" })),
            "fontsize" => return Ok(a.font.into()),
            "nextplot" => return Ok(Value::from(if a.hold { "add" } else { "replace" })),
            "view" => return Ok(Tensor::row(vec![a.view.0, a.view.1]).into()),
            "clim" => if let Some(c) = a.clim { return Ok(Tensor::row(vec![c.0, c.1]).into()) },
            "type" => return Ok(Value::from("axes")),
            "children" => {
                let l: Vec<f64> = a.items.iter().rev().map(|i| i.id as f64).collect();
                return it.wrap_handles(Tensor::col(l).into());
            }
            "position" | "innerposition" | "outerposition" | "units" | "layout" => {
                let p = a.place.clone().unwrap_or(crate::controls::Place { parent: 0, pos: [a.pos[0], 1.0 - a.pos[1] - a.pos[3], a.pos[2], a.pos[3]], norm: true, row: None, col: None });
                return Ok(super::ui::place_get(it, id, &p, &key)?.unwrap());
            }
            _ => {}
        }
    }
    if !it.exists(id) {
        return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.");
    }
    if let Some(v) = super::ui::get_other(it, id, &key)? {
        return Ok(v);
    }
    err(format!("Unrecognized or unsupported graphics property '{k}'."))
}
fn pair(v: &Value) -> R<(f64, f64)> {
    let t = num(v)?;
    if t.re.len() != 2 {
        return err("Value must be a 2-element vector.");
    }
    Ok((t.re[0], t.re[1]))
}
fn lim_pair(v: &Value) -> R<(f64, f64)> {
    let p = pair(v)?;
    if p.0 >= p.1 { err("Limits must be a 2-element vector of increasing numeric values.") } else { Ok(p) }
}
fn lim_cmd(it: &mut Interp, mut a: Vec<Value>, n: usize, k: usize) -> R<Vec<Value>> {
    axes_arg(it, &mut a);
    match a.first() {
        None => {
            let l = limits(it.gfx.ax())[k];
            return one(Tensor::row(vec![l.0, l.1]));
        }
        Some(v) if v.is_text() => {
            if v.str()? == "auto" {
                it.gfx.ax().lim[k] = None;
            }
        }
        Some(v) => {
            let p = lim_pair(v)?;
            it.gfx.ax().lim[k] = Some(p);
        }
    }
    let _ = n;
    Ok(vec![])
}
fn label(it: &mut Interp, mut a: Vec<Value>, f: fn(&mut Axes, String)) -> R<Vec<Value>> {
    axes_arg(it, &mut a);
    let s = a.first().ok_or_else(|| MError::new("", "Not enough input arguments."))?;
    let s = if s.is_text() || matches!(s, Value::Cell(_)) { s.str_list()?.join(" ") } else { super::strings::num2str(s, &[])?.str()? };
    f(it.gfx.ax(), s);
    Ok(vec![])
}
fn segments(it: &mut Interp, segs: Vec<[f64; 4]>, c: Rgb, w: f64, name: &str) -> u32 {
    it.gfx.add(name, Kind::Segments { segs: segs.into_iter().map(|s| (s, c)).collect(), width: w })
}

pub fn register(t: &mut Table) {
    def!(t, "plot", 1, 999, |it, a, n| plot(it, a, n, [false, false], false));
    def!(t, "semilogx", 1, 999, |it, a, n| plot(it, a, n, [true, false], false));
    def!(t, "semilogy", 1, 999, |it, a, n| plot(it, a, n, [false, true], false));
    def!(t, "loglog", 1, 999, |it, a, n| plot(it, a, n, [true, true], false));
    def!(t, "plot3", 3, 999, |it, a, n| plot(it, a, n, [false, false], true));
    def!(t, "line", 2, 99, |it, a, n| {
        let h = it.gfx.ax().hold;
        it.gfx.ax().hold = true;
        let r = plot(it, a, n, [false, false], false);
        it.gfx.ax().hold = h;
        r
    });
    def!(t, "fplot" | "ezplot", 1, 9, |it, a, n| {
        let (lo, hi) = match a.get(1).filter(|v| v.numel() == 2 && !v.is_text()) {
            Some(v) => pair(v)?,
            None => (-5.0, 5.0),
        };
        let x: Vec<f64> = (0..=400).map(|i| lo + (hi - lo) * i as f64 / 400.0).collect();
        let f = a.remove(0);
        if a.first().is_some_and(|v| !v.is_text()) {
            a.remove(0);
        }
        let y = it.call1(&f, vec![Tensor::row(x.clone()).into()])?;
        let y = if y.numel() == 1 { Tensor::row(vec![y.scalar()?; x.len()]).into() } else { y };
        let mut b = vec![Tensor::row(x).into(), y];
        b.extend(a);
        plot(it, b, n, [false, false], false)
    });
    fn scatter(it: &mut Interp, mut a: Vec<Value>, n: usize, three: bool) -> R<Vec<Value>> {
        axes_arg(it, &mut a);
        let props = split_props(&mut a);
        let fill = take_flag(&mut a, "filled");
        let k = if three { 3 } else { 2 };
        if a.len() < k {
            return err("Not enough input arguments.");
        }
        let d: Vec<Vec<f64>> = a[..k].iter().map(|v| num(v).map(|t| t.re.clone())).collect::<R<_>>()?;
        if d.iter().any(|x| x.len() != d[0].len()) {
            return err("X and Y must be vectors of the same length.");
        }
        let mut size = 36.0f64;
        let (mut col, mut cdata, mut mk) = (None, None, 'o');
        for v in &a[k..] {
            if let Some(s) = v.str_opt() {
                let s = spec(&s).ok_or_else(|| MError::new("", format!("Invalid scatter argument '{s}'.")))?;
                col = s.color.or(col);
                mk = s.marker.unwrap_or(mk);
            } else if v.numel() == 1 {
                size = v.scalar()?;
            } else if v.numel() == 3 && d[0].len() != 3 {
                col = Some(color(v)?);
            } else if v.numel() == d[0].len() {
                cdata = Some(num(v)?.re.clone());
            }
        }
        let ax = it.gfx.ax();
        ax.prepare();
        ax.is3d |= three;
        ax.grid |= three;
        let c = col.unwrap_or_else(|| ax.next_color());
        let mut mkline = |ix: &[usize], c: Rgb| -> R<u32> {
            let p = |k: usize| ix.iter().map(|i| d[k][*i]).collect::<Vec<_>>();
            let mut l = new_line(p(0), p(1), c);
            l.z = three.then(|| p(2));
            l.dash = Dash::None;
            l.marker = Some(mk);
            l.msize = size.sqrt() * 1.33;
            l.mfill = fill.then_some(c);
            let mut name = String::new();
            for (k, v) in &props {
                style(&mut l, &mut name, k, v)?;
            }
            Ok(it.gfx.add(&name, Kind::Line(l)))
        };
        let all: Vec<usize> = (0..d[0].len()).collect();
        let Some(cd) = cdata else { let h = mkline(&all, c)?; return handles(vec![h], n) };
        // Colour data: one item per colour-map bucket.
        let (lo, hi) = (cd.iter().copied().fold(f64::INFINITY, f64::min), cd.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let bucket = |i: usize| if hi > lo { ((cd[i] - lo) / (hi - lo) * 31.0).round() as usize } else { 16 };
        let mut h = vec![];
        for b in 0..32 {
            let ix: Vec<usize> = all.iter().copied().filter(|i| bucket(*i) == b).collect();
            if !ix.is_empty() {
                h.push(mkline(&ix, colormap("parula", b as f64 / 31.0).unwrap())?);
            }
        }
        handles(h, n)
    }
    def!(t, "scatter", 2, 99, |it, a, n| scatter(it, a, n, false));
    def!(t, "scatter3", 3, 99, |it, a, n| scatter(it, a, n, true));
    def!(t, "bar", 1, 99, |it, a, n| bars(it, a, n, false));
    def!(t, "barh", 1, 99, |it, a, n| bars(it, a, n, true));
    def!(t, "histogram", 1, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let p = split_props(&mut a);
        let v = num(&a[0])?.re.clone();
        let mut e = match a.get(1) {
            Some(x) if x.numel() > 1 => num(x)?.re.clone(),
            Some(x) => sets::bin_edges(&v, Some(x.index_size()?)),
            None => sets::bin_edges(&v, None),
        };
        let (mut col, mut alpha, mut name, mut norm) = (None, 0.6, String::new(), String::new());
        for (k, x) in &p {
            match k.as_str() {
                "numbins" => e = sets::bin_edges(&v, Some(x.index_size()?)),
                "binwidth" => {
                    let w = x.scalar()?;
                    let lo = (v.iter().copied().fold(f64::INFINITY, f64::min) / w).floor() * w;
                    let hi = v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    e = (0..=((hi - lo) / w).ceil().max(1.0) as usize).map(|i| lo + w * i as f64).collect();
                }
                "facecolor" => col = Some(color(x)?),
                "facealpha" => alpha = x.scalar()?,
                "displayname" => name = x.str()?,
                "normalization" => norm = x.str()?,
                _ => {}
            }
        }
        let mut c = sets::count(&v, &e);
        let tot: f64 = c.iter().sum();
        for (i, x) in c.iter_mut().enumerate() {
            match norm.as_str() {
                "probability" => *x /= tot,
                "pdf" => *x /= tot * (e[i + 1] - e[i]),
                _ => {}
            }
        }
        let ax = it.gfx.ax();
        ax.prepare();
        let col = col.unwrap_or_else(|| ax.next_color());
        let polys = c.iter().enumerate().map(|(i, h)| rect(e[i], e[i + 1], 0.0, *h)).collect();
        let h = it.gfx.add(&name, Kind::Patch { polys, color: col, edge: Some([0, 0, 0]), alpha });
        handles(vec![h], n)
    });
    def!(t, "hist", 1, 99, |it, a, n| {
        let v = num(&a[0])?.re.clone();
        if n == 0 {
            if a.len() == 1 {
                a.push(10.0.into());
            }
            return it.call("histogram", a, 0);
        }
        // Counts and the centers of the bins.
        let (lo, hi) = v.iter().filter(|x| x.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |m, x| (m.0.min(*x), m.1.max(*x)));
        let x: Vec<f64> = match a.get(1) {
            Some(c) if c.numel() > 1 => num(c)?.re.clone(),
            c => {
                let k = c.map(|c| c.index_size()).transpose()?.unwrap_or(10).max(1);
                let (lo, hi) = if lo < hi { (lo, hi) } else { (lo - 0.5, lo + 0.5) };
                (0..k).map(|i| lo + (hi - lo) * (i as f64 + 0.5) / k as f64).collect()
            }
        };
        let mut c = vec![0.0; x.len()];
        for v in v.iter().filter(|v| !v.is_nan()) {
            c[x.windows(2).take_while(|w| *v > (w[0] + w[1]) / 2.0).count()] += 1.0;
        }
        Ok(vec![Tensor::row(c).into(), Tensor::row(x).into()])
    });
    def!(t, "stairs", 1, 9, |it, a, n| {
        let k = if a.len() > 1 && !a[1].is_text() { 2 } else { 1 };
        let y = num(&a[k - 1])?.re.clone();
        let x = if k == 2 { num(&a[0])?.re.clone() } else { (1..=y.len()).map(|x| x as f64).collect() };
        if x.len() != y.len() {
            return err("Vectors must be the same length.");
        }
        let (mut p, mut q) = (vec![], vec![]);
        for i in 0..x.len() {
            if i > 0 {
                p.push(x[i]);
                q.push(y[i - 1]);
            }
            p.push(x[i]);
            q.push(y[i]);
        }
        let mut b = vec![Tensor::row(p).into(), Tensor::row(q).into()];
        b.extend(a.drain(k..));
        plot(it, b, n, [false, false], false)
    });
    def!(t, "stem", 1, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let props = split_props(&mut a);
        let fill = take_flag(&mut a, "filled");
        let sp = a.last().and_then(|v| v.str_opt()).and_then(|s| spec(&s));
        if sp.is_some() {
            a.pop();
        }
        let y = num(a.last().ok_or_else(|| MError::new("", "Not enough input arguments."))?)?.re.clone();
        let x = if a.len() > 1 { num(&a[0])?.re.clone() } else { (1..=y.len()).map(|x| x as f64).collect() };
        if x.len() != y.len() {
            return err("X must be same length as Y.");
        }
        let ax = it.gfx.ax();
        ax.prepare();
        let sp = sp.unwrap_or_default();
        let c = sp.color.unwrap_or_else(|| ax.next_color());
        let mut l = new_line(x.clone(), y.clone(), c);
        l.dash = Dash::None;
        l.marker = Some(sp.marker.unwrap_or('o'));
        l.mfill = fill.then_some(c);
        let mut name = String::new();
        for (k, v) in &props {
            style(&mut l, &mut name, k, v)?;
        }
        l.dash = Dash::None;
        let (c, w) = (l.color, l.width);
        let h = it.gfx.add(&name, Kind::Line(l));
        // NaN breaks turn the stems into one unlabelled line object.
        let (mut p, mut q) = (vec![], vec![]);
        for (x, y) in x.iter().zip(&y) {
            p.extend([*x, *x, f64::NAN]);
            q.extend([0.0, *y, f64::NAN]);
        }
        let mut s = new_line(p, q, c);
        s.width = w;
        it.gfx.add("", Kind::Line(s));
        handles(vec![h], n)
    });
    def!(t, "area", 1, 9, |it, a, n| {
        axes_arg(it, &mut a);
        let p = split_props(&mut a);
        let y = num(a.last().unwrap())?.clone();
        let ys = cols(&y);
        let m = ys[0].len();
        let x: Vec<f64> = if a.len() > 1 { num(&a[0])?.re.clone() } else { (1..=m).map(|x| x as f64).collect() };
        if x.len() != m {
            return err("X must be the same length as Y.");
        }
        it.gfx.ax().prepare();
        let mut base = vec![0.0; m];
        let mut h = vec![];
        for v in ys {
            let top: Vec<f64> = base.iter().zip(&v).map(|(a, b)| a + b).collect();
            let poly: Vec<_> = x.iter().copied().zip(top.iter().copied()).chain(x.iter().copied().zip(base.iter().copied()).rev()).collect();
            let mut c = it.gfx.ax().next_color();
            let mut alpha = 1.0;
            for (k, v) in &p {
                match k.as_str() { "facecolor" => c = color(v)?, "facealpha" => alpha = v.scalar()?, _ => {} }
            }
            h.push(it.gfx.add("", Kind::Patch { polys: vec![poly], color: c, edge: Some([0, 0, 0]), alpha }));
            base = top;
        }
        handles(h, n)
    });
    def!(t, "fill" | "patch", 3, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let p = split_props(&mut a);
        let (x, y) = (num(&a[0])?.re.clone(), num(&a[1])?.re.clone());
        let c = color(&a[2])?;
        let (mut edge, mut alpha, mut name) = (Some([0, 0, 0]), 1.0, String::new());
        for (k, v) in &p {
            match k.as_str() {
                "facealpha" => alpha = v.scalar()?,
                "edgecolor" => edge = if v.str_opt().as_deref() == Some("none") { None } else { Some(color(v)?) },
                "displayname" => name = v.str()?,
                _ => {}
            }
        }
        it.gfx.ax().prepare();
        let h = it.gfx.add(&name, Kind::Patch { polys: vec![x.into_iter().zip(y).collect()], color: c, edge, alpha });
        handles(vec![h], n)
    });
    def!(t, "pie", 1, 2, |it, a, n| {
        let v = num(&a[0])?.re.clone();
        let l = a.last().filter(|v| matches!(v, Value::Cell(_) | Value::Str(_))).map(|v| v.str_list()).transpose()?;
        let s: f64 = v.iter().sum();
        let ax = it.gfx.ax();
        ax.prepare();
        ax.off = true;
        ax.equal = true;
        ax.lim = [Some((-1.35, 1.35)), Some((-1.25, 1.25)), None];
        let mut th = std::f64::consts::FRAC_PI_2;
        for (i, x) in v.iter().enumerate() {
            let d = x / s.max(if s < 1.0 { 1.0 } else { 0.0 }) * std::f64::consts::TAU;
            let k = (d * 40.0).ceil().max(2.0) as usize;
            let mut p = vec![(0.0, 0.0)];
            p.extend((0..=k).map(|j| { let a = th + d * j as f64 / k as f64; (a.cos(), a.sin()) }));
            let m = th + d / 2.0;
            th += d;
            it.gfx.add("", Kind::Patch { polys: vec![p], color: COLORS[i % 7], edge: Some([0, 0, 0]), alpha: 1.0 });
            let s = l.as_ref().and_then(|l| l.get(i).cloned()).unwrap_or(format!("{:.0}%", x / s * 100.0));
            let off = if m.cos() < 0.0 { s.chars().count() as f64 * 0.055 } else { 0.0 };
            it.gfx.add("", Kind::Text { x: 1.1 * m.cos() - off, y: 1.1 * m.sin(), z: 0.0, s, color: [0, 0, 0], size: 12.0 });
        }
        Ok(vec![])
    });
    def!(t, "errorbar", 2, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let props = split_props(&mut a);
        let sp = a.last().and_then(|v| v.str_opt()).and_then(|s| spec(&s));
        if sp.is_some() {
            a.pop();
        }
        if a.len() == 2 {
            let k = a[0].numel();
            a.insert(0, Tensor::row((1..=k).map(|x| x as f64).collect()).into());
        }
        let v: Vec<Vec<f64>> = a.iter().map(|v| num(v).map(|t| t.re.clone())).collect::<R<_>>()?;
        if v.len() < 3 {
            return err("Not enough input arguments.");
        }
        let hi = v.get(3).unwrap_or(&v[2]);
        if v[1].len() != v[0].len() || v[2].len() != v[0].len() || hi.len() != v[0].len() {
            return err("X, Y, and error bar lengths must match.");
        }
        let ax = it.gfx.ax();
        ax.prepare();
        let sp = sp.unwrap_or_default();
        let c = sp.color.unwrap_or_else(|| ax.next_color());
        let mut l = new_line(v[0].clone(), v[1].clone(), c);
        l.marker = sp.marker;
        l.dash = sp.dash.unwrap_or(if sp.marker.is_some() { Dash::None } else { Dash::Solid });
        let mut name = String::new();
        for (k, x) in &props {
            style(&mut l, &mut name, k, x)?;
        }
        let c = l.color;
        let (x0, x1) = (v[0].iter().copied().fold(f64::INFINITY, f64::min), v[0].iter().copied().fold(f64::NEG_INFINITY, f64::max));
        let w = (x1 - x0).max(1e-9) * 0.015;
        let mut s = vec![];
        for i in 0..v[0].len() {
            let (x, a, b) = (v[0][i], v[1][i] - v[2][i], v[1][i] + hi[i]);
            s.extend([[x, a, x, b], [x - w, a, x + w, a], [x - w, b, x + w, b]]);
        }
        let h = it.gfx.add(&name, Kind::Line(l));
        segments(it, s, c, 1.0, "");
        handles(vec![h], n)
    });
    def!(t, "quiver", 2, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let props = split_props(&mut a);
        let mut c = a.last().and_then(|v| v.str_opt()).and_then(|s| spec(&s)).and_then(|s| s.color);
        a.retain(|v| !v.is_text());
        let sc = if a.len() == 5 || a.len() == 3 { a.pop().unwrap().scalar()? } else { 1.0 };
        let (x, y, u, v) = if a.len() == 2 {
            let r = num(&a[0])?.rows();
            let k = a[0].numel();
            ((0..k).map(|i| (i / r + 1) as f64).collect::<Vec<_>>(), (0..k).map(|i| (i % r + 1) as f64).collect::<Vec<_>>(), num(&a[0])?.re.clone(), num(&a[1])?.re.clone())
        } else if a.len() == 4 {
            let (x, y, _, _) = if a[0].numel() == a[2].numel() { (num(&a[0])?.re.clone(), num(&a[1])?.re.clone(), 0, 0) } else { let g = grids(&[a[0].clone(), a[1].clone(), a[2].clone()])?; (g.0, g.1, 0, 0) };
            (x, y, num(&a[2])?.re.clone(), num(&a[3])?.re.clone())
        } else {
            return err("QUIVER expects (u,v) or (x,y,u,v).");
        };
        if x.len() != u.len() || y.len() != u.len() || v.len() != u.len() {
            return err("The sizes of X, Y, U, and V must match.");
        }
        for (k, p) in &props {
            if k == "color" {
                c = Some(color(p)?);
            }
        }
        // Scale the longest arrow to the typical grid spacing.
        let span = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max) - v.iter().copied().fold(f64::INFINITY, f64::min);
        let g = (span(&x).max(span(&y)) / (x.len() as f64).sqrt().max(1.0)).max(1e-12);
        let m = u.iter().zip(&v).map(|(a, b)| a.hypot(*b)).fold(0.0, f64::max);
        let k = if sc == 0.0 { 1.0 } else if m > 0.0 { sc * 0.9 * g / m } else { 0.0 };
        let ax = it.gfx.ax();
        ax.prepare();
        let c = c.unwrap_or_else(|| ax.next_color());
        let mut s = vec![];
        for i in 0..x.len() {
            let (dx, dy) = (u[i] * k, v[i] * k);
            let (ex, ey) = (x[i] + dx, y[i] + dy);
            s.extend([[x[i], y[i], ex, ey], [ex, ey, ex - 0.3 * dx + 0.15 * dy, ey - 0.3 * dy - 0.15 * dx], [ex, ey, ex - 0.3 * dx - 0.15 * dy, ey - 0.3 * dy + 0.15 * dx]]);
        }
        let h = segments(it, s, c, 1.2, "");
        handles(vec![h], n)
    });
    def!(t, "surf", 1, 99, |it, a, n| surface(it, a, n, true, false));
    def!(t, "surfc", 1, 99, |it, a, n| surface(it, a, n, true, true));
    def!(t, "mesh" | "waterfall", 1, 99, |it, a, n| surface(it, a, n, false, false));
    def!(t, "meshc", 1, 99, |it, a, n| surface(it, a, n, false, true));
    def!(t, "pcolor", 1, 9, |it, a, n| {
        let (x, y, z, c) = grids(&a)?;
        it.gfx.ax().prepare();
        it.gfx.ax().tight = true;
        let id = it.gfx.add("", Kind::Surface { x, y, z: z.re.clone(), c, ny: z.rows(), nx: z.cols(), fill: true, edge: true });
        handles(vec![id], n)
    });
    fn contour(it: &mut Interp, mut a: Vec<Value>, filled: bool) -> R<Vec<Value>> {
        axes_arg(it, &mut a);
        split_props(&mut a);
        let mut col = None;
        if let Some(s) = a.last().and_then(|v| v.str_opt()) {
            col = spec(&s).and_then(|s| s.color);
            a.pop();
        }
        let lv = if a.len() == 2 || a.len() == 4 { a.pop() } else { None };
        if a.is_empty() {
            return err("Not enough input arguments.");
        }
        let (x, y, z, _) = grids(&a)?;
        if z.re.len() > 1 << 25 {
            return err("The matrix has too many points for contour lines.");
        }
        let l = match lv {
            Some(v) if v.numel() == 1 => { let k = v.index_size()?; let (lo, hi) = (z.re.iter().copied().fold(f64::INFINITY, f64::min), z.re.iter().copied().fold(f64::NEG_INFINITY, f64::max)); (1..=k).map(|i| lo + (hi - lo) * i as f64 / (k + 1) as f64).collect() }
            Some(v) => num(&v)?.re.clone(),
            None => levels(&z.re, 8),
        };
        let ax = it.gfx.ax();
        ax.prepare();
        ax.tight = true;
        let mut segs = contour_segs(&x, &y, &z, &l, &it.gfx.fig().clone());
        if filled {
            // Resample finely and quantise to the level bands.
            let (r, c) = (z.rows(), z.cols());
            let k = (240 / r.max(c)).clamp(1, 24);
            let (ny, nx) = ((r - 1) * k, (c - 1) * k);
            let mut b = l.clone();
            b.sort_by(f64::total_cmp);
            let lo = z.re.iter().copied().fold(f64::INFINITY, f64::min);
            let mut cd = Vec::with_capacity(nx * ny);
            for j in 0..nx {
                for i in 0..ny {
                    let (u, v) = ((j as f64 + 0.5) / k as f64, (i as f64 + 0.5) / k as f64);
                    let (p, q) = (u as usize, v as usize);
                    let (s, t) = (u - p as f64, v - q as f64);
                    let w = (1.0 - t) * ((1.0 - s) * z.at(q, p) + s * z.at(q, p + 1)) + t * ((1.0 - s) * z.at(q + 1, p) + s * z.at(q + 1, p + 1));
                    let n = b.partition_point(|x| *x <= w);
                    cd.push(if n == 0 { lo } else { b[n - 1] });
                }
            }
            let (x0, x1, y0, y1) = (x[0], x[x.len() - 1], y[0], y[y.len() - 1]);
            let (hx, hy) = ((x1 - x0) / nx as f64 / 2.0, (y1 - y0) / ny as f64 / 2.0);
            it.gfx.add("", Kind::Image { c: cd, rgb: None, ny, nx, x: (x0 + hx, x1 - hx), y: (y0 + hy, y1 - hy) });
            segs.iter_mut().for_each(|s| s.1 = [40, 40, 40]);
        }
        if let Some(c) = col {
            segs.iter_mut().for_each(|s| s.1 = c);
        }
        it.gfx.add("", Kind::Segments { segs, width: if filled { 0.7 } else { 1.4 } });
        Ok(vec![])
    }
    def!(t, "contour", 1, 99, |it, a, n| contour(it, a, false));
    def!(t, "contourf", 1, 99, |it, a, n| contour(it, a, true));
    fn image(it: &mut Interp, a: &[Value], scaled: bool) -> R<Vec<Value>> {
        let (xr, yr, c) = if a.len() >= 3 { (Some(&a[0]), Some(&a[1]), &a[2]) } else { (None, None, &a[0]) };
        let t = num(c)?;
        let (r, k) = (t.dims[0], t.dims[1]);
        let rng = |v: Option<&Value>, n: usize| -> R<(f64, f64)> {
            match v {
                Some(v) if !v.is_empty() => { let v = &num(v)?.re; Ok((v[0], v[v.len() - 1])) }
                _ => Ok((1.0, n as f64)),
            }
        };
        let (x, y) = (rng(xr, k)?, rng(yr, r)?);
        let unit = match t.class { Class::UInt8 => 1.0, Class::UInt16 => 1.0 / 257.0, _ => 255.0 };
        let rgb = (t.dims.len() == 3 && t.dims[2] == 3).then(|| (0..r * k).map(|i| [0, 1, 2].map(|p| (t.re[i + p * r * k] * unit).round().clamp(0.0, 255.0) as u8)).collect());
        let ax = it.gfx.ax();
        ax.prepare();
        ax.ydir_rev = true;
        if !scaled {
            ax.clim = Some((1.0, 256.0));
        }
        // Integer images count the colours from 0, others from 1.
        let first = if !scaled && t.class.is_int() { 1.0 } else { 0.0 };
        let id = it.gfx.add("", Kind::Image { c: t.re[..r * k].iter().map(|x| x + first).collect(), rgb, ny: r, nx: k, x, y });
        one(id as f64)
    }
    def!(t, "imagesc", 1, 4, |it, a, n| image(it, &a, true).map(|v| if n > 0 { v } else { vec![] }));
    def!(t, "image", 1, 4, |it, a, n| image(it, &a, false).map(|v| if n > 0 { v } else { vec![] }));
    def!(t, "imshow", 1, 99, |it, a, n| {
        let mut map = None;
        if let Some(f) = a[0].str_opt() {
            let r = it.call("imread", vec![f.as_str().into()], 2)?;
            map = r.get(1).filter(|m| !m.is_empty()).cloned();
            a[0] = r[0].clone();
        } else if a.get(1).is_some_and(|v| !v.is_text() && v.dims().get(1) == Some(&3)) {
            map = Some(a.remove(1));
        }
        let class = num(&a[0])?.class;
        let v = image(it, &a[..1], map.is_none())?;
        let range = a.get(1).filter(|v| !v.is_text() && v.numel() == 2).map(pair).transpose()?;
        let auto = a.get(1).is_some_and(|v| v.is_empty());
        let ax = it.gfx.ax();
        ax.off = true;
        ax.equal = true;
        if let Some(m) = map {
            it.call("colormap", vec![m], 0)?;
            return if n > 0 { Ok(v) } else { Ok(vec![]) };
        }
        if !auto {
            ax.clim = Some(range.unwrap_or(class.int_range().filter(|r| r.0 == 0.0).unwrap_or((0.0, 1.0))));
        }
        let f = it.gfx.fig();
        f.colormap = "gray".into();
        f.custom_map = None;
        if n > 0 { Ok(v) } else { Ok(vec![]) }
    });
    def!(t, "text", 3, 99, |it, a, n| {
        let p = split_props(&mut a);
        let (x, y) = (num(&a[0])?.re.clone(), num(&a[1])?.re.clone());
        let z = if a.len() > 3 { num(&a[2])?.re.clone() } else { vec![0.0] };
        let s = a.last().unwrap().str_list()?;
        if s.is_empty() || z.is_empty() {
            return Ok(vec![]);
        }
        let (mut c, mut size) = ([0, 0, 0], 11.0);
        for (k, v) in &p {
            match k.as_str() { "color" => c = color(v)?, "fontsize" => size = v.scalar()?, _ => {} }
        }
        let mut h = vec![];
        for i in 0..x.len().min(y.len()) {
            h.push(it.gfx.add("", Kind::Text { x: x[i], y: y[i], z: z[i.min(z.len() - 1)], s: s[i.min(s.len() - 1)].clone(), color: c, size }));
        }
        handles(h, n)
    });
    fn refline(it: &mut Interp, mut a: Vec<Value>, n: usize, v: bool) -> R<Vec<Value>> {
        let p = split_props(&mut a);
        let mut l = new_line(vec![], vec![], [38, 38, 38]);
        l.width = 1.0;
        let mut lab = String::new();
        let mut name = String::new();
        for x in &a[1..] {
            let s = x.str()?;
            match spec(&s) {
                Some(s) => {
                    l.color = s.color.unwrap_or(l.color);
                    l.dash = s.dash.unwrap_or(l.dash);
                }
                None => lab = s,
            }
        }
        for (k, x) in &p {
            if k == "label" { lab = x.str()? } else { style(&mut l, &mut name, k, x)?; }
        }
        let h = num(&a[0])?.re.clone().into_iter().map(|at| it.gfx.add(&name, Kind::Ref { at, v, color: l.color, width: l.width, dash: l.dash, label: lab.clone() })).collect();
        handles(h, n)
    }
    def!(t, "xline", 1, 99, |it, a, n| refline(it, a, n, true));
    def!(t, "yline", 1, 99, |it, a, n| refline(it, a, n, false));
    def!(t, "polarplot" | "polar", 2, 9, |it, a, n| {
        let (th, r) = (num(&a[0])?.re.clone(), num(&a[1])?.re.clone());
        if th.len() != r.len() {
            return err("Vectors must be the same length.");
        }
        let ax = it.gfx.ax();
        let fresh = !ax.hold || ax.items.is_empty();
        ax.prepare();
        let m = r.iter().fold(0.0f64, |m, x| m.max(x.abs())).max(1e-12);
        if fresh {
            ax.off = true;
            ax.equal = true;
            let (p, st) = { let l = levels(&[0.0, m * 1.0001], 4); (l.clone(), l.last().copied().unwrap_or(m).max(m)) };
            ax.lim = [Some((-1.2 * st, 1.2 * st)), Some((-1.15 * st, 1.15 * st)), None];
            let mut s = vec![];
            let mut rs = p.clone();
            if rs.last().is_none_or(|l| *l < st) {
                rs.push(st);
            }
            for q in &rs {
                for k in 0..90 {
                    let f = |k: usize| { let a = k as f64 * std::f64::consts::TAU / 90.0; (q * a.cos(), q * a.sin()) };
                    let (u, v) = (f(k), f(k + 1));
                    s.push([u.0, u.1, v.0, v.1]);
                }
            }
            for k in 0..12 {
                let a = k as f64 * std::f64::consts::PI / 6.0;
                s.push([0.0, 0.0, st * a.cos(), st * a.sin()]);
            }
            segments(it, s, [215, 215, 215], 0.8, "");
            for k in 0..12 {
                let a = k as f64 * std::f64::consts::PI / 6.0;
                it.gfx.add("", Kind::Text { x: 1.08 * st * a.cos() - 0.05 * st, y: 1.08 * st * a.sin(), z: 0.0, s: format!("{}°", k * 30), color: [38, 38, 38], size: 11.0 });
            }
            for q in p {
                it.gfx.add("", Kind::Text { x: q * 0.17, y: q * 0.985, z: 0.0, s: crate::format::g(q, 4), color: [110, 110, 110], size: 10.0 });
            }
        }
        let mut b: Vec<Value> = vec![Tensor::row(th.iter().zip(&r).map(|(t, r)| r * t.cos()).collect()).into(), Tensor::row(th.iter().zip(&r).map(|(t, r)| r * t.sin()).collect()).into()];
        b.extend(a.drain(2..));
        let h = it.gfx.ax().hold;
        it.gfx.ax().hold = true;
        let r = plot(it, b, n, [false, false], false);
        it.gfx.ax().hold = h;
        r
    });

    // --- decorations ---
    def!(t, "title", 1, 99, |it, a, n| label(it, a, |x, s| x.title = s));
    def!(t, "xlabel", 1, 99, |it, a, n| label(it, a, |x, s| x.labels[0] = s));
    def!(t, "ylabel", 1, 99, |it, a, n| label(it, a, |x, s| x.labels[1] = s));
    def!(t, "zlabel", 1, 99, |it, a, n| label(it, a, |x, s| x.labels[2] = s));
    def!(t, "sgtitle" | "suptitle", 1, 9, |it, a, n| {
        it.gfx.fig().sgtitle = a[0].str()?;
        Ok(vec![])
    });
    def!(t, "legend", 0, 99, |it, a, n| {
        axes_arg(it, &mut a);
        let loc = take_opt(&mut a, "Location").map_or(Ok("northeast".to_string()), |v| v.str())?;
        split_props(&mut a);
        let mut names = vec![];
        for v in &a {
            if v.is_text() || matches!(v, Value::Cell(_)) {
                names.extend(v.str_list()?);
            }
        }
        let ax = it.gfx.ax();
        ax.legend = match names.first().map(|s| s.as_str()) {
            Some("off") => None,
            Some("show" | "on") => Some((vec![], loc)),
            _ => Some((names, loc)),
        };
        Ok(vec![])
    });
    fn toggle(a: &[Value], cur: bool) -> R<bool> {
        Ok(match a.last().and_then(|v| v.str_opt()).as_deref() { Some("on" | "minor") => true, Some("off") => false, None => !cur, Some(s) => return err(format!("Unknown option '{s}'.")) })
    }
    def!(t, "grid", 0, 2, |it, a, n| {
        axes_arg(it, &mut a);
        let ax = it.gfx.ax();
        ax.grid = toggle(&a, ax.grid)?;
        Ok(vec![])
    });
    def!(t, "hold", 0, 2, |it, a, n| {
        axes_arg(it, &mut a);
        let ax = it.gfx.ax();
        ax.hold = toggle(&a, ax.hold)?;
        Ok(vec![])
    });
    def!(t, "ishold", 0, 0, |it, a, n| one(it.gfx.ax().hold));
    def!(t, "box", 0, 2, |it, a, n| {
        axes_arg(it, &mut a);
        let ax = it.gfx.ax();
        ax.boxed = toggle(&a, ax.boxed)?;
        Ok(vec![])
    });
    def!(t, "axis", 0, 3, |it, a, n| {
        axes_arg(it, &mut a);
        if a.is_empty() {
            let l = limits(it.gfx.ax());
            return one(Tensor::row(vec![l[0].0, l[0].1, l[1].0, l[1].1]));
        }
        for v in &a {
            let ax = it.gfx.ax();
            match v.str_opt().as_deref() {
                Some("equal") => ax.equal = true,
                Some("image") => {
                    ax.equal = true;
                    ax.tight = true;
                }
                Some("square" | "normal" | "vis3d" | "manual") => {}
                Some("tight") => ax.tight = true,
                Some("auto") => ax.lim = [None; 3],
                Some("off") => ax.off = true,
                Some("on") => ax.off = false,
                Some("ij") => ax.ydir_rev = true,
                Some("xy") => ax.ydir_rev = false,
                Some(s) => return err(format!("Unknown command option '{s}'.")),
                None => {
                    let t = num(v)?;
                    if t.re.len() < 4 || t.re.len() % 2 == 1 {
                        return err("Vector must have 4, 6, or 8 elements.");
                    }
                    for (k, p) in t.re.chunks(2).take(3).enumerate() {
                        if p[0] >= p[1] {
                            return err("Limits must be increasing.");
                        }
                        ax.lim[k] = Some((p[0], p[1]));
                    }
                }
            }
        }
        Ok(vec![])
    });
    def!(t, "xlim", 0, 2, |it, a, n| lim_cmd(it, a, n, 0));
    def!(t, "ylim", 0, 2, |it, a, n| lim_cmd(it, a, n, 1));
    def!(t, "zlim", 0, 2, |it, a, n| lim_cmd(it, a, n, 2));
    def!(t, "caxis" | "clim", 0, 2, |it, a, n| {
        axes_arg(it, &mut a);
        let p = a.first().filter(|v| !v.is_text()).map(lim_pair).transpose()?;
        it.gfx.ax().clim = p;
        Ok(vec![])
    });
    fn ticks(it: &mut Interp, mut a: Vec<Value>, k: usize, lab: bool) -> R<Vec<Value>> {
        axes_arg(it, &mut a);
        let v = a.first().ok_or_else(|| MError::new("", "Not enough input arguments."))?;
        if lab {
            it.gfx.ax().ticklabels[k] = Some(if v.is_numeric() { num(v)?.re.iter().map(|x| crate::format::num2str(*x)).collect() } else { v.str_list()? });
        } else {
            it.gfx.ax().ticks[k] = Some(num(v)?.re.clone());
        }
        Ok(vec![])
    }
    def!(t, "xticks", 1, 2, |it, a, n| ticks(it, a, 0, false));
    def!(t, "yticks", 1, 2, |it, a, n| ticks(it, a, 1, false));
    def!(t, "zticks", 1, 2, |it, a, n| ticks(it, a, 2, false));
    def!(t, "xticklabels", 1, 2, |it, a, n| ticks(it, a, 0, true));
    def!(t, "yticklabels", 1, 2, |it, a, n| ticks(it, a, 1, true));
    def!(t, "colorbar", 0, 2, |it, a, n| {
        it.gfx.ax().colorbar = a.last().and_then(|v| v.str_opt()).as_deref() != Some("off");
        Ok(vec![])
    });
    def!(t, "colormap", 0, 2, |it, a, n| {
        axes_arg(it, &mut a);
        let Some(v) = a.first() else {
            let f = it.gfx.fig().clone();
            return one(map_matrix(|t| colormap(&f.colormap, t).unwrap_or([0; 3]), 256));
        };
        let f = it.gfx.fig();
        if let Some(s) = v.str_opt() {
            if colormap(&s, 0.0).is_none() {
                return err(format!("Unknown colormap '{s}'."));
            }
            f.colormap = s;
            f.custom_map = None;
        } else {
            let t = num(v)?;
            if t.cols() != 3 || t.rows() == 0 {
                return err("Colormap must have 3 columns: [R,G,B].");
            }
            f.custom_map = Some((0..t.rows()).map(|i| [0, 1, 2].map(|k| (t.at(i, k).clamp(0.0, 1.0) * 255.0).round() as u8)).collect());
            // Pictures drawn by image use the colours one by one.
            let m = t.rows() as f64;
            f.axes.iter_mut().filter(|a| a.clim.is_some_and(|c| c.0 == 1.0) && a.items.iter().any(|i| matches!(i.kind, Kind::Image { rgb: None, .. }))).for_each(|a| a.clim = Some((1.0, m)));
        }
        Ok(vec![])
    });
    fn map_matrix(f: impl Fn(f64) -> Rgb, k: usize) -> Tensor {
        let v: Vec<Rgb> = (0..k).map(|i| f(i as f64 / (k.max(2) - 1) as f64)).collect();
        Tensor::new(vec![k, 3], (0..3).flat_map(|c| v.iter().map(move |r| r[c] as f64 / 255.0)).collect())
    }
    macro_rules! maps { ($($name:literal),+) => { $( def!(t, $name, 0, 1, |it, a, n| one(map_matrix(|t| colormap($name, t).unwrap(), a.first().map_or(Ok(256), |v| v.index_size())?))); )+ }; }
    maps!("parula", "jet", "hot", "cool", "gray", "hsv", "bone", "copper", "spring", "summer", "autumn", "winter", "turbo");
    def!(t, "shading", 1, 2, |it, a, n| {
        let e = a.last().unwrap().str()? == "faceted";
        for i in &mut it.gfx.ax().items {
            if let Kind::Surface { edge, .. } = &mut i.kind {
                *edge = e;
            }
        }
        Ok(vec![])
    });
    def!(t, "view", 1, 3, |it, a, n| {
        axes_arg(it, &mut a);
        let v = if a.len() == 2 { (a[0].scalar()?, a[1].scalar()?) } else if a[0].numel() == 1 { if a[0].scalar()? == 2.0 { (0.0, 90.0) } else { (-37.5, 30.0) } } else { pair(&a[0])? };
        it.gfx.ax().view = v;
        it.gfx.ax().is3d = true;
        Ok(vec![])
    });
    def!(t, "rotate3d" | "zoom" | "pan" | "lighting" | "camlight" | "light" | "material" | "set_graphics_defaults", 0, 9, |it, a, n| Ok(vec![]));

    // --- figures ---
    def!(t, "figure", 0, 99, |it, a, n| {
        let k = if a.first().is_some_and(|v| !v.is_text()) { Some(a.remove(0).index_size()? as u32) } else { None };
        if k == Some(0) {
            return err("Figure number must be a positive integer.");
        }
        let id = it.gfx.figure(k).num;
        for p in a.chunks(2) {
            let [k, v] = p else { return err("Specify pairs of property names and values.") };
            super::ui::set_figure(it, id, &k.str()?, v)?;
        }
        let k = id as f64;
        if n > 0 { one(k) } else { Ok(vec![]) }
    });
    def!(t, "gcf", 0, 0, |it, a, n| one(it.gfx.fig().num as f64));
    def!(t, "gca", 0, 0, |it, a, n| one(it.gfx.ax().id as f64));
    def!(t, "axes", 0, 99, |it, a, n| {
        if a.len() == 1 && it.gfx.axes_by_id(a[0].scalar()? as u32).is_some() {
            a.push(Value::empty());
            axes_arg(it, &mut a);
            return Ok(vec![]);
        }
        if a.len() % 2 == 1 {
            a.insert(0, "Parent".into());
        }
        let id = it.gfx.id();
        let to = (0..a.len()).step_by(2).find(|k| a[*k].str_opt().is_some_and(|s| s.eq_ignore_ascii_case("parent"))).map(|k| { let v = &a[k + 1]; Interp::handle_ids(v).unwrap_or_else(|| v.clone()).scalar() }).transpose()?;
        if let Some(n) = to.and_then(|p| it.figure_of(p as u32)) {
            it.gfx.current = n;
        }
        let f = it.gfx.fig();
        f.axes.push(Axes::new(id, [0.0, 0.0, 1.0, 1.0]));
        f.cur = f.axes.len() - 1;
        a.chunks_mut(2).filter(|p| p[0].str_opt().is_some_and(|s| s.eq_ignore_ascii_case("units"))).for_each(|p| p[0] = "0units".into());
        let mut p: Vec<(String, Value)> = a.chunks(2).map(|p| Ok((p[0].str()?, p[1].clone()))).collect::<R<_>>()?;
        // The parent and the units give the position its meaning.
        p.sort_by_key(|p| match p.0.to_lowercase().as_str() { "parent" => 0, "0units" => 1, _ => 2 });
        for (k, v) in p {
            set_prop(it, id as f64, k.trim_start_matches('0'), &v)?;
        }
        one(id as f64)
    });
    def!(t, "subplot", 1, 9, |it, a, n| {
        let (r, c, p) = if a.len() >= 3 {
            (a[0].index_size()?, a[1].index_size()?, num(&a[2])?.re.clone())
        } else {
            let k = a[0].index_size()?;
            (k / 100, k / 10 % 10, vec![(k % 10) as f64])
        };
        if p.is_empty() || p.iter().any(|x| !(*x >= 1.0) || *x as usize > r * c) {
            return err("Index exceeds number of subplots.");
        }
        let cell = |x: f64| ((x as usize - 1) / c, (x as usize - 1) % c);
        let (mut r0, mut r1, mut c0, mut c1) = (r, 0, c, 0);
        for (i, j) in p.iter().map(|x| cell(*x)) {
            (r0, r1, c0, c1) = (r0.min(i), r1.max(i), c0.min(j), c1.max(j));
        }
        let pos = [c0 as f64 / c as f64, r0 as f64 / r as f64, (c1 - c0 + 1) as f64 / c as f64, (r1 - r0 + 1) as f64 / r as f64];
        let same = |q: &[f64; 4]| q.iter().zip(&pos).all(|(a, b)| (a - b).abs() < 1e-9);
        let id = it.gfx.id();
        let f = it.gfx.fig();
        if let Some(i) = f.axes.iter().position(|x| same(&x.pos)) {
            f.cur = i;
        } else {
            // New axes replace any they overlap.
            f.axes.retain(|x| { let q = x.pos; q[0] + q[2] <= pos[0] + 1e-9 || pos[0] + pos[2] <= q[0] + 1e-9 || q[1] + q[3] <= pos[1] + 1e-9 || pos[1] + pos[3] <= q[1] + 1e-9 });
            f.axes.push(Axes::new(id, pos));
            f.cur = f.axes.len() - 1;
        }
        let id = f.axes[f.cur].id;
        if n > 0 { one(id as f64) } else { Ok(vec![]) }
    });
    def!(t, "clf", 0, 1, |it, a, n| {
        let f = it.gfx.fig();
        f.axes.clear();
        f.sgtitle.clear();
        f.controls.clear();
        Ok(vec![])
    });
    def!(t, "cla", 0, 1, |it, a, n| {
        let ax = it.gfx.ax();
        ax.items.clear();
        ax.color_idx = 0;
        Ok(vec![])
    });
    def!(t, "close" | "closereq", 0, 1, |it, a, n| {
        let k = match a.first() {
            None => vec![it.gfx.current],
            Some(v) if v.is_text() => {
                if v.str()? == "all" {
                    it.gfx.figs.keys().copied().collect()
                } else {
                    vec![v.str()?.parse().map_err(|_| MError::new("", "Specified window does not exist."))?]
                }
            }
            Some(v) => num(v)?.re.iter().map(|x| *x as u32).collect(),
        };
        for k in k {
            it.close_figure(k);
        }
        Ok(vec![])
    });
    def!(t, "drawnow" | "refresh", 0, 2, |it, a, n| {
        it.flush_figures();
        it.poll_ui();
        Ok(vec![])
    });
    def!(t, "set", 1, 99, |it, a, n| {
        let h = num(&a[0])?.re.clone();
        if let (2, Some(Value::Struct(s))) = (a.len(), a.get(1)) {
            let l: Vec<(String, Value)> = s.keys.iter().map(|k| (k.to_string(), s.get(k).cloned().unwrap_or_else(Value::empty))).collect();
            for x in h {
                for (k, v) in &l {
                    set_prop(it, x, k, v)?;
                }
            }
            return Ok(vec![]);
        }
        if a.len() % 2 == 0 {
            return err("Invalid parameter/value pair arguments.");
        }
        for x in h {
            for p in a[1..].chunks(2) {
                set_prop(it, x, &p[0].str()?, &p[1])?;
            }
        }
        Ok(vec![])
    });
    def!(t, "get", 1, 2, |it, a, n| {
        if matches!(&a[0], Value::Struct(_)) && a.len() == 2 {
            return crate::sim::commands::method(it, "get", a);
        }
        let h = num(&a[0])?.clone();
        if a.len() == 1 {
            return Ok(vec![super::ui::all_props(it, a[0].scalar()? as u32)?]);
        }
        let get = |it: &mut Interp, h: f64, k: &str| if h == 0.0 { super::ui::root(it, k) } else { get_prop(it, h, k) };
        if let Value::Cell(c) = &a[1] {
            let l = c.data.iter().map(|k| get(it, a[0].scalar()?, &k.str()?)).collect::<R<Vec<_>>>()?;
            return one(Value::cell_row(l));
        }
        let k = a[1].str()?;
        if h.re.len() == 1 {
            return one(get(it, h.re[0], &k)?);
        }
        let l = h.re.iter().map(|x| get(it, *x, &k)).collect::<R<Vec<_>>>()?;
        one(Arr::col(l))
    });
    def!(t, "saveas" | "print" | "exportgraphics" | "exportapp", 1, 9, |it, a, n| {
        let k = a.first().filter(|v| !v.is_text()).map(|v| v.scalar()).transpose()?.filter(|k| *k <= 1000.0).map(|k| k as u32).unwrap_or(it.gfx.current);
        let Some(p) = a.iter().filter_map(|v| v.str_opt()).find(|s| !s.starts_with('-') && !matches!(s.as_str(), "svg" | "png" | "pdf" | "jpg" | "epsc")) else { return err("Specify an output file name.") };
        let Some(f) = it.gfx.figs.get(&k) else { return err("There is no figure to save.") };
        let mut path = std::path::PathBuf::from(&p);
        // A format argument supplies a missing extension: saveas(f, 'plot', 'png').
        if path.extension().is_none() {
            let f = a.iter().skip(1).filter_map(|v| v.str_opt()).map(|s| s.trim_start_matches("-d").to_string()).find(|s| matches!(s.as_str(), "svg" | "png"));
            path.set_extension(f.unwrap_or("png".into()));
        }
        // Controls have places in pixels.
        let (w, h) = if f.controls.is_empty() { (800.0, 600.0) } else { f.size };
        f.save(&path, w, h)?;
        it.gfx.saved = true;
        Ok(vec![])
    });
}
