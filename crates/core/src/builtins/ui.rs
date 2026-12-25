//! Controls in figure windows, properties of figures, dialogs and callbacks.
use super::graphics::{color, get_prop, set_prop};
use super::*;
use crate::controls::*;
use crate::plot::Rgb;
use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

/// What the interpreter remembers about graphics objects besides what is drawn.
#[derive(Default)]
pub struct State {
    /// Callbacks, tags and other values by object and lower-case name.
    pub props: HashMap<u32, HashMap<String, Value>>,
    /// Objects whose callbacks are running.
    running: Vec<u32>,
    resumed: BTreeSet<u32>,
    pub timers: Vec<Timer>,
}
pub struct Timer {
    pub id: u32,
    pub next: Instant,
    pub obj: Value,
}

const HANDLE: &str = "matlab.graphics.Graphics";
/// Functions that return graphics objects.
const MAKERS: &[&str] = &[
    "plot", "semilogx", "semilogy", "loglog", "plot3", "line", "fplot", "ezplot", "scatter", "scatter3", "bar", "barh", "histogram", "stairs", "stem", "area", "fill", "patch", "pie", "errorbar", "quiver", "surf", "surfc", "mesh", "waterfall",
    "meshc", "pcolor", "contour", "contourf", "imagesc", "image", "imshow", "text", "xline", "yline", "polarplot", "polar", "legend", "figure", "gcf", "gca", "axes", "subplot", "nexttile", "colorbar",
];
/// Whether a built-in function works on graphics objects given by number.
pub fn takes_handles(n: &str) -> bool {
    static NAMES: std::sync::OnceLock<std::collections::HashSet<&'static str>> = std::sync::OnceLock::new();
    NAMES
        .get_or_init(|| {
            let mut t = super::Table::new();
            super::graphics::register(&mut t);
            register(&mut t);
            t.into_keys().chain(["delete", "tiledlayout", "nexttile"]).collect()
        })
        .contains(n)
}
/// Replace graphics objects by their numbers, except where they are values of properties.
pub fn unwrap_args(a: &mut [Value]) {
    for k in 0..a.len() {
        if k == 0 || !a[k - 1].is_text() {
            if let Some(v) = Interp::handle_ids(&a[k]) {
                a[k] = v;
            }
        }
    }
}
/// Everything known about an object, as `get(h)` gives it.
pub fn all_props(it: &mut Interp, id: u32) -> R<Value> {
    let mut s = StructArr::new();
    for k in [
        "BackgroundColor", "Box", "Children", "Color", "ColumnName", "Data", "DisplayName", "Enable", "FontSize", "Items", "LineStyle", "LineWidth", "Limits", "Marker", "MarkerSize", "Max", "Min", "Name", "Number", "Parent", "Position", "String", "Style", "Tag", "Text", "Title", "Tooltip", "Type", "Units", "UserData", "Value", "Visible",
        "XData", "XGrid", "XLabel", "XLim", "XScale", "YData", "YGrid", "YLabel", "YLim", "YScale", "ZData",
    ] {
        if let Ok(v) = get_prop(it, id as f64, k) {
            s.set(k, v);
        }
    }
    if s.keys.is_empty() || !it.exists(id) {
        return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.");
    }
    Ok(s.into())
}
/// Properties of the screen, `get(0, …)`.
pub fn root(it: &mut Interp, k: &str) -> R<Value> {
    let k = &*k.to_lowercase();
    if let Some(v) = it.prop(0, k) {
        return Ok(v.clone());
    }
    Ok(match k {
        "handle" | "userdata" | "tag" => Value::empty(),
        "screensize" | "monitorpositions" => Tensor::row(vec![1.0, 1.0, SCREEN.0, SCREEN.1]).into(),
        "currentfigure" => {
            let n = it.gfx.current;
            if n == 0 { Value::empty() } else { it.wrap_id(n)? }
        }
        "children" => {
            let l: Vec<f64> = it.gfx.figs.keys().map(|k| *k as f64).collect();
            it.wrap_handles(Tensor::col(l).into())?
        }
        "units" => Value::from("pixels"),
        _ => return err(format!("Unrecognized or unsupported graphics property '{k}'.")),
    })
}
impl Interp {
    /// Close a window the way its user would.
    pub(crate) fn close_figure(&mut self, n: u32) {
        if self.ui.running.contains(&n) || !self.fire_ui(n, &["closerequestfcn"], vec![("EventName", Value::from("Close"))]) {
            self.delete_graphics(n);
        }
    }
    pub(crate) fn makes_handles(n: &str) -> bool {
        MAKERS.contains(&n)
    }
    /// The numbers behind graphics objects.
    pub(crate) fn handle_ids(v: &Value) -> Option<Value> {
        match v {
            Value::Obj(o) if &*o.cls.name == HANDLE => Some(o.slot(o.cls.parallel[0])),
            _ => None,
        }
    }
    pub(crate) fn wrap_handles(&mut self, ids: Value) -> R<Value> {
        if !matches!(&ids, Value::Num(t) if t.class == Class::Double) {
            return Ok(ids);
        }
        let c = self.class(HANDLE)?.unwrap();
        let mut o = self.blank(&c)?;
        o.put(c.parallel[0], ids);
        Ok(o.into())
    }
    fn wrap_id(&mut self, id: u32) -> R<Value> {
        self.wrap_handles((id as f64).into())
    }
    fn control(&mut self, id: u32) -> Option<&mut Control> {
        self.gfx.dirty = true;
        self.gfx.figs.values_mut().flat_map(|f| f.controls.iter_mut()).find(|c| c.id == id)
    }
    /// Number of the figure an object is in.
    pub(crate) fn figure_of(&self, id: u32) -> Option<u32> {
        self.gfx.figs.values().find(|f| f.num == id || f.controls.iter().any(|c| c.id == id) || f.axes.iter().any(|a| a.id == id || a.items.iter().any(|i| i.id == id))).map(|f| f.num)
    }
    pub(crate) fn exists(&self, id: u32) -> bool {
        self.figure_of(id).is_some()
    }
    fn prop(&self, id: u32, k: &str) -> Option<&Value> {
        self.ui.props.get(&id)?.get(k)
    }

    // ---- callbacks ----

    /// Run a callback; true when there was one.
    fn fire_ui(&mut self, id: u32, names: &[&str], fields: Vec<(&str, Value)>) -> bool {
        let Some(f) = names.iter().find_map(|n| self.prop(id, n)).cloned() else { return false };
        if f.is_empty() && !matches!(f, Value::Func(_)) {
            return false;
        }
        let r = self.call_back(&f, id, fields);
        self.report_ui(r);
        true
    }
    fn report_ui(&mut self, r: R<()>) {
        if let Err(e) = r {
            if e.id != "RustLab:interrupt" {
                self.host.error(&e.report());
            }
        }
    }
    fn call_back(&mut self, f: &Value, id: u32, fields: Vec<(&str, Value)>) -> R<()> {
        self.ui.running.push(id);
        let r = (|| {
            if let (Some(s), false) = (f.str_opt(), matches!(f, Value::Func(_))) {
                // Text runs in the base workspace.
                return self.call("evalin", vec![Value::from("base"), Value::from(&*s)], 0).map(|_| ());
            }
            let src = self.wrap_id(id)?;
            let mut e = vec![("Source", src.clone())];
            e.extend(fields);
            let mut a = vec![src, StructArr::from_pairs(e).into()];
            let g = match f {
                Value::Cell(c) if !c.data.is_empty() => {
                    a.extend(c.data[1..].iter().cloned());
                    c.data[0].clone()
                }
                v => v.clone(),
            };
            self.call_value(&g, a, 0).map(|_| ())
        })();
        self.ui.running.pop();
        r
    }
    /// The value of a control as its user sees it.
    fn ui_value(&mut self, id: u32) -> Value {
        get_control(self, id, "value").ok().flatten().unwrap_or_else(Value::empty)
    }
    /// Carry out what the user did in a window.
    pub fn ui_event(&mut self, e: UiEvent) {
        let depth = self.frames.len();
        self.handle_event(e);
        self.frames.truncate(depth);
        self.flush_figures();
    }
    fn handle_event(&mut self, e: UiEvent) {
        let name = |s: &str| Value::from(s);
        if !self.gfx.figs.contains_key(&e.fig) {
            return;
        }
        if e.id == 0 {
            match e.what {
                Action::Close => self.close_figure(e.fig),
                Action::Resize(w, h) => {
                    let f = self.gfx.figs.get_mut(&e.fig).unwrap();
                    if (f.size.0 - w).abs() + (f.size.1 - h).abs() > 0.5 {
                        f.size = (w, h);
                        self.fire_ui(e.fig, &["sizechangedfcn", "resizefcn"], vec![("EventName", name("SizeChanged"))]);
                    }
                }
                Action::Key(k) => {
                    self.ui.props.entry(e.fig).or_default().insert("currentcharacter".into(), name(if k.chars().count() == 1 { &k } else { "" }));
                    self.fire_ui(e.fig, &["windowkeypressfcn", "keypressfcn"], vec![("Key", name(&k)), ("Character", name(if k.chars().count() == 1 { &k } else { "" })), ("Modifier", Arr::<Value>::new(vec![1, 0], vec![]).into()), ("EventName", name("KeyPress"))]);
                }
                Action::Press(x, y) => {
                    let f = &self.gfx.figs[&e.fig];
                    let (w, h) = f.size;
                    let at = Tensor::row(vec![x * w, (1.0 - y) * h]);
                    let hit = f.axes.iter().find(|a| { let Some(r) = f.axes_rect(a, w, h) else { return false }; x * w >= r[0] && x * w <= r[0] + r[2] && y * h >= r[1] && y * h <= r[1] + r[3] }).map(|a| a.id);
                    self.ui.props.entry(e.fig).or_default().insert("currentpoint".into(), at.into());
                    if let Some(a) = hit {
                        self.fire_ui(a, &["buttondownfcn"], vec![("EventName", name("Hit"))]);
                    }
                    self.fire_ui(e.fig, &["windowbuttondownfcn", "buttondownfcn"], vec![("EventName", name("WindowMousePress"))]);
                }
                _ => {}
            }
            return;
        }
        let was = self.ui_value(e.id);
        let Some(c) = self.control(e.id) else { return };
        if !c.enabled {
            return;
        }
        let (style, modern) = (c.style, c.modern);
        let changed: &[&str] = if modern { &["valuechangedfcn"] } else { &["callback"] };
        match e.what {
            Action::Click => match style {
                Style::Toggle | Style::Radio | Style::Check => {
                    let parent = c.place.parent;
                    let on = c.value == c.range.1;
                    let group = self.control(parent).is_some_and(|p| p.style == Style::Buttons);
                    if group {
                        if !on {
                            self.select_button(parent, e.id, true);
                        }
                        return;
                    }
                    let c = self.control(e.id).unwrap();
                    c.value = if on { c.range.0 } else { c.range.1 };
                    let v = self.ui_value(e.id);
                    self.fire_ui(e.id, changed, vec![("EventName", name("ValueChanged")), ("Value", v), ("PreviousValue", was)]);
                }
                Style::Menu => {
                    self.fire_ui(e.id, &["menuselectedfcn", "callback"], vec![("EventName", name("Action"))]);
                }
                Style::Link => {
                    if !self.fire_ui(e.id, &["hyperlinkclickedfcn"], vec![("EventName", name("HyperlinkClicked"))]) {
                        if let Some(u) = self.prop(e.id, "url").and_then(|v| v.str_opt()).filter(|u| u.starts_with("http://") || u.starts_with("https://")) {
                            self.host.open_url(&u);
                        }
                    }
                }
                _ => {
                    self.fire_ui(e.id, &["buttonpushedfcn", "imageclickedfcn", "callback"], vec![("EventName", name(if modern { "ButtonPushed" } else { "Action" }))]);
                }
            },
            Action::Text(s) => {
                if style == Style::Date {
                    if self.call("datetime", vec![name(&s)], 1).is_err() {
                        return;
                    }
                }
                let Some(c) = self.control(e.id) else { return };
                c.text = s;
                let v = self.ui_value(e.id);
                self.fire_ui(e.id, changed, vec![("EventName", name("ValueChanged")), ("Value", v), ("PreviousValue", was)]);
            }
            Action::Typing(s) => {
                self.fire_ui(e.id, &["valuechangingfcn"], vec![("EventName", name("ValueChanging")), ("Value", name(&s))]);
            }
            Action::Sliding(x) => {
                self.fire_ui(e.id, &["valuechangingfcn"], vec![("EventName", name("ValueChanging")), ("Value", x.into())]);
            }
            Action::Number(x) => {
                let (lo, hi) = c.range;
                c.value = x.clamp(lo.min(hi), hi.max(lo));
                let v = self.ui_value(e.id);
                self.fire_ui(e.id, changed, vec![("EventName", name("ValueChanged")), ("Value", v), ("PreviousValue", was)]);
            }
            Action::Pick(p) => {
                let n = c.items.len();
                c.picked = p.into_iter().filter(|i| *i < n || style == Style::Tabs).collect();
                if style == Style::Tabs {
                    let v = get_control(self, e.id, "selectedtab").ok().flatten().unwrap_or_else(Value::empty);
                    self.fire_ui(e.id, &["selectionchangedfcn"], vec![("EventName", name("SelectionChanged")), ("NewValue", v)]);
                    return;
                }
                let v = self.ui_value(e.id);
                self.fire_ui(e.id, changed, vec![("EventName", name("ValueChanged")), ("Value", v), ("PreviousValue", was)]);
            }
            Action::Cell(r, k, s) => {
                let r2 = self.edit_cell(e.id, r, k, &s);
                match r2 {
                    Ok((old, new)) => {
                        let at = Tensor::row(vec![r as f64 + 1.0, k as f64 + 1.0]);
                        self.fire_ui(e.id, &["celleditcallback"], vec![("EventName", name("CellEdit")), ("Indices", at.into()), ("EditData", name(&s)), ("PreviousData", old), ("NewData", new)]);
                    }
                    Err(x) => self.report_ui(Err(x)),
                }
            }
            Action::CellPick(r, k) => {
                let at = Tensor::row(vec![r as f64 + 1.0, k as f64 + 1.0]);
                self.fire_ui(e.id, &["cellselectioncallback", "selectionchangedfcn"], vec![("EventName", name("CellSelection")), ("Indices", at.into())]);
            }
            _ => {}
        }
    }
    /// Press one button of a group and release the others.
    fn select_button(&mut self, group: u32, id: u32, call: bool) {
        let mut old = None;
        for c in self.gfx.figs.values_mut().flat_map(|f| f.controls.iter_mut()).filter(|c| c.place.parent == group && matches!(c.style, Style::Radio | Style::Toggle)) {
            if c.value == c.range.1 && c.id != id {
                old = Some(c.id);
            }
            c.value = if c.id == id { c.range.1 } else { c.range.0 };
        }
        self.gfx.dirty = true;
        if call {
            let new = self.wrap_id(id).unwrap_or_else(|_| Value::empty());
            let old = old.and_then(|o| self.wrap_id(o).ok()).unwrap_or_else(Value::empty);
            self.fire_ui(id, &["callback"], vec![("EventName", Value::from("Action"))]);
            self.fire_ui(group, &["selectionchangedfcn", "selectionchangefcn"], vec![("EventName", Value::from("SelectionChanged")), ("OldValue", old), ("NewValue", new)]);
        }
    }
    fn edit_cell(&mut self, id: u32, r: usize, k: usize, s: &str) -> R<(Value, Value)> {
        let mut data = self.prop(id, "data").cloned().unwrap_or_else(Value::empty);
        let at = [Value::from(r as f64 + 1.0), Value::from(k as f64 + 1.0)];
        let sub = |kind: &str| StructArr::from_pairs(vec![("type", Value::from(kind)), ("subs", Value::cell_row(at.to_vec()))]).into();
        let kind = if matches!(data, Value::Num(_) | Value::Str(_)) { "()" } else { "{}" };
        let old = self.call("subsref", vec![data.clone(), sub(kind)], 1)?.remove(0);
        let new: Value = match &old {
            Value::Num(t) if t.class == Class::Char => s.into(),
            Value::Num(t) if t.class == Class::Logical => matches!(s, "true" | "1").into(),
            Value::Num(t) => Value::from(Tensor::with_class(vec![1, 1], vec![super::str2double(s).map_or(f64::NAN, |x| x.0)], t.class)),
            Value::Str(_) => Value::string(s.to_string()),
            _ => s.into(),
        };
        data = self.call("subsasgn", vec![data, sub(kind), new.clone()], 1)?.remove(0);
        set_control(self, id, "data", &data)?;
        Ok((old, new))
    }
    /// Remove a figure, a control with everything in it, axes or a plotted object.
    pub(crate) fn delete_graphics(&mut self, id: u32) {
        let Some(n) = self.figure_of(id) else { return };
        self.fire_ui(id, &["deletefcn"], vec![("EventName", Value::from("ObjectBeingDestroyed"))]);
        self.gfx.dirty = true;
        if n == id {
            let f = self.gfx.figs.remove(&n);
            for i in f.iter().flat_map(|f| f.controls.iter().map(|c| c.id).chain(f.axes.iter().map(|a| a.id))) {
                self.ui.props.remove(&i);
            }
            self.ui.props.remove(&n);
            self.gfx.current = self.gfx.figs.keys().last().copied().unwrap_or(0);
            return;
        }
        let Some(f) = self.gfx.figs.get_mut(&n) else { return };
        let mut gone = vec![id];
        let mut k = 0;
        while k < gone.len() {
            let p = gone[k];
            gone.extend(f.controls.iter().filter(|c| c.place.parent == p).map(|c| c.id));
            gone.extend(f.axes.iter().filter(|a| a.place.as_ref().is_some_and(|q| q.parent == p)).map(|a| a.id));
            k += 1;
        }
        f.controls.retain(|c| !gone.contains(&c.id));
        f.axes.retain(|a| !gone.contains(&a.id));
        f.axes.iter_mut().for_each(|a| a.items.retain(|i| i.id != id));
        f.cur = f.cur.min(f.axes.len().saturating_sub(1));
        gone.iter().for_each(|g| drop(self.ui.props.remove(g)));
    }
    /// Let the user work with the windows until `until`, or until `stop` says so.
    pub(crate) fn serve_ui(&mut self, until: Option<Instant>, mut stop: impl FnMut(&Interp) -> bool) -> R<()> {
        loop {
            self.flush_figures();
            let now = Instant::now();
            if self.interrupt.load(std::sync::atomic::Ordering::Relaxed) || stop(self) || until.is_some_and(|u| now >= u) {
                return Ok(());
            }
            self.run_timers();
            let left = until.map_or(Duration::from_millis(20), |u| u - now).min(Duration::from_millis(20));
            if self.host.has_ui() {
                if let Some(e) = self.host.ui_event(left) {
                    self.ui_event(e);
                }
            } else {
                std::thread::sleep(left);
            }
        }
    }
    /// Handle what is waiting without waiting for more.
    pub fn poll_ui(&mut self) {
        self.run_timers();
        for _ in 0..1000 {
            let Some(e) = self.host.ui_event(Duration::ZERO) else { break };
            self.ui_event(e);
        }
    }
    /// Time until the next timer is due.
    pub fn next_timer(&self) -> Option<Duration> {
        self.ui.timers.iter().map(|t| t.next.saturating_duration_since(Instant::now())).min()
    }
    pub fn run_timers(&mut self) {
        let now = Instant::now();
        let due: Vec<(u32, Value)> = self.ui.timers.iter().filter(|t| t.next <= now).map(|t| (t.id, t.obj.clone())).collect();
        for (id, obj) in due {
            // Not again while its own function runs.
            if self.ui.running.contains(&id) {
                continue;
            }
            self.ui.running.push(id);
            let r = self.call("tick_", vec![obj], 1);
            self.ui.running.pop();
            match r.as_deref() {
                Ok([v]) if v.scalar().is_ok_and(|p| p > 0.0) => {
                    let p = Duration::from_secs_f64(v.scalar().unwrap().min(1e6));
                    if let Some(t) = self.ui.timers.iter_mut().find(|t| t.id == id) {
                        t.next = (t.next + p).max(Instant::now());
                    }
                }
                _ => self.ui.timers.retain(|t| t.id != id),
            }
            if let Err(e) = r {
                self.report_ui(Err(e));
            }
        }
        self.flush_figures();
    }
}

/// Names that may be set on any object without a visible effect here.
const QUIET: &[&str] = &[
    "tag", "userdata", "handlevisibility", "interruptible", "busyaction", "hittest", "pickableparts", "contextmenu", "uicontextmenu", "clipping", "selectionhighlight", "selected", "fontname", "fontunits", "fontsmoothing", "interactions", "toolbar", "menubar", "dockcontrols",
    "autoresizechildren", "scrollable", "icon", "iconalignment", "wordwrap", "numbertitle", "resize", "windowstyle", "renderer", "pointer", "innerposition", "outerposition", "paperposition", "paperpositionmode", "papersize", "paperunits", "color", "bordertype", "borderwidth", "bordercolor", "shadowcolor",
    "highlightcolor", "titleposition", "accelerator", "separator", "url", "itemsdata", "cdata", "data", "columnformat", "rowstriping", "columnsortable", "placeholder", "valuedisplayformat", "lowerlimitinclusive", "upperlimitinclusive", "roundfractionalvalues", "majorticks", "minorticks", "majorticklabels",
    "majorticksmode", "majorticklabelsmode", "minorticksmode", "orientation", "enablecallback", "listboxtop", "sliderstep", "windowstate", "currentcharacter", "currentpoint", "currentobject", "graphicssmoothing", "nextplot", "alphamap", "windowbuttonmotionfcn", "layoutoptions", "rearrangeablecolumns", "xcolor", "ycolor",
    "zcolor", "gridlinestyle", "gridalpha", "gridcolor", "minorgridlinestyle", "tickdir", "ticklength", "ticklabelinterpreter", "xticklabelrotation", "yticklabelrotation", "tickdirmode", "layer", "colororder", "linestyleorder", "titlefontweight", "titlefontsizemultiplier", "labelfontsizemultiplier", "linejoin",
    "alignvertexcenters", "seriesindex", "markeredgecolor", "interpreter", "horizontalalignment", "verticalalignment", "rotation", "margin", "backgroundcolor", "edgecolor", "fontangle", "fontweight", "xminortick", "yminortick", "xaxislocation", "yaxislocation", "dataaspectratio", "plotboxaspectratio", "displayname",
    "scalecolors", "colorscheme", "digits", "limits", "displayformat", "disableddates", "disableddaysofweek", "imagesource", "scalemethod", "multiline", "visibleaxes", "handle", "guidata_", "xlimmode", "ylimmode", "xtickmode", "ytickmode", "theme",
];
fn quiet(k: &str) -> bool {
    k.ends_with("fcn") || k.ends_with("callback") || QUIET.contains(&k)
}
fn on(v: &Value) -> R<bool> {
    match v.str_opt() {
        Some(s) => Ok(!matches!(s.to_lowercase().as_str(), "off" | "inactive" | "false")),
        None => v.is_true(),
    }
}
fn on_off(b: bool) -> Value {
    Value::from(if b { "on" } else { "off" })
}
fn rgb(c: &Option<Rgb>, d: f64) -> Value {
    Tensor::row(c.map_or(vec![d; 3], |c| c.iter().map(|x| (*x as f64 / 255.0 * 1e4).round() / 1e4).collect())).into()
}
fn lines(v: &Value) -> R<String> {
    if let Value::Num(t) = v {
        if t.class != Class::Char {
            return super::strings::num2str(v, &[])?.str();
        }
    }
    Ok(v.str_list()?.iter().map(|s| s.trim_end()).collect::<Vec<_>>().join("\n"))
}
/// Pixels in one unit of the given kind.
fn unit(u: &str) -> R<Option<(f64, f64)>> {
    Ok(Some(match u {
        "pixels" => (1.0, 1.0),
        "normalized" => return Ok(None),
        "characters" => (7.0, 15.0),
        "points" => (96.0 / 72.0, 96.0 / 72.0),
        "inches" => (96.0, 96.0),
        "centimeters" => (96.0 / 2.54, 96.0 / 2.54),
        _ => return err(format!("Unknown units '{u}'. Use pixels, normalized, characters, points, inches or centimeters.")),
    }))
}
fn four(v: &Value) -> R<[f64; 4]> {
    let t = num(v)?;
    <[f64; 4]>::try_from(t.re.as_slice()).ok().filter(|p| p.iter().all(|x| x.is_finite())).ok_or_else(|| MError::new("", "Position must be a 4-element vector [left bottom width height]."))
}
/// Size in pixels of the area where the children of `parent` are placed.
fn room(it: &Interp, parent: u32) -> (f64, f64) {
    let Some(f) = it.figure_of(parent).and_then(|n| it.gfx.figs.get(&n)) else { return (560.0, 420.0) };
    if f.num == parent {
        return f.size;
    }
    let head = f.control(parent).map_or(0.0, |c| c.head());
    f.layout(f.size.0, f.size.1).get(&parent).map_or(f.size, |r| (r[2], r[3] - head))
}
fn units(it: &Interp, id: u32, norm: bool) -> String {
    it.prop(id, "units").and_then(|v| v.str_opt()).unwrap_or(if norm { "normalized".into() } else { "pixels".into() })
}
/// Handle `Position`, `Units`, `Parent` and `Layout` of controls and axes.
pub fn place_prop(it: &mut Interp, id: u32, p: &mut Place, k: &str, v: &Value) -> R<bool> {
    match k {
        "position" | "innerposition" | "outerposition" => {
            let q = four(v)?;
            let u = units(it, id, p.norm);
            match unit(&u)? {
                None => {
                    p.pos = q;
                    p.norm = true;
                }
                Some((x, y)) => {
                    p.pos = [q[0] * x, q[1] * y, q[2] * x, q[3] * y];
                    p.norm = false;
                }
            }
            (p.row, p.col) = (None, None);
        }
        "units" => {
            let u = v.str()?.to_lowercase();
            let full = ["pixels", "normalized", "characters", "points", "inches", "centimeters"].into_iter().find(|x| u.len() >= 3 && x.starts_with(&*u)).unwrap_or(&u).to_string();
            let to = unit(&full)?;
            let (w, h) = room(it, p.parent);
            if to.is_none() != p.norm {
                let q = p.pos;
                p.pos = if p.norm { [q[0] * w, q[1] * h, q[2] * w, q[3] * h] } else { [q[0] / w, q[1] / h, q[2] / w, q[3] / h] };
                p.norm = !p.norm;
            }
            it.ui.props.entry(id).or_default().insert("units".into(), Value::from(&*full));
        }
        "parent" => {
            let to = num(&Interp::handle_ids(v).unwrap_or_else(|| v.clone()))?.re.first().copied().unwrap_or(0.0) as u32;
            if !it.exists(to) {
                return err("The parent does not exist.");
            }
            p.parent = to;
        }
        "layout" => {
            let Value::Struct(s) = v else { return err("Layout must have the fields Row and Column.") };
            let span = |n: &str| -> R<Option<(usize, usize)>> {
                let Some(v) = s.get(n).filter(|v| !v.is_empty()) else { return Ok(None) };
                let t = num(&v)?;
                let (a, b) = (t.re[0], t.re[t.re.len() - 1]);
                if !(a >= 1.0 && b >= a && b <= 1000.0) { err("Layout rows and columns must be positive integers.") } else { Ok(Some((a as usize - 1, b as usize - 1))) }
            };
            (p.row, p.col) = (span("Row")?, span("Column")?);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
pub fn place_get(it: &mut Interp, id: u32, p: &Place, k: &str) -> R<Option<Value>> {
    Ok(Some(match k {
        "position" | "innerposition" | "outerposition" => {
            let mut q = p.pos;
            if p.row.is_some() || it.figure_of(p.parent).and_then(|n| it.gfx.figs[&n].control(p.parent)).is_some_and(|c| c.style == Style::Grid) {
                let n = it.figure_of(id).unwrap_or(1);
                let f = &it.gfx.figs[&n];
                if let Some(r) = f.layout(f.size.0, f.size.1).get(&id) {
                    q = [r[0], f.size.1 - r[1] - r[3], r[2], r[3]];
                }
            } else if let Some((x, y)) = unit(&units(it, id, p.norm))? {
                q = [q[0] / x, q[1] / y, q[2] / x, q[3] / y];
            }
            Tensor::row(q.to_vec()).into()
        }
        "units" => Value::from(&*units(it, id, p.norm)),
        "parent" => it.wrap_id(p.parent)?,
        "layout" => {
            let span = |s: Option<(usize, usize)>| s.map_or_else(Value::empty, |(a, b)| if a == b { (a as f64 + 1.0).into() } else { Tensor::row(vec![a as f64 + 1.0, b as f64 + 1.0]).into() });
            StructArr::from_pairs(vec![("Row", span(p.row)), ("Column", span(p.col))]).into()
        }
        _ => return Ok(None),
    }))
}
fn sizes(v: &Value) -> R<Vec<Size>> {
    let one = |v: &Value| -> R<Size> {
        match v.str_opt() {
            Some(s) if s == "fit" => Ok(Size::Fit),
            Some(s) => s.strip_suffix('x').and_then(|n| if n.is_empty() { Some(1.0) } else { n.parse().ok() }).map(Size::Star).ok_or_else(|| MError::new("", format!("Unknown size '{s}'. Use a number of pixels, 'fit' or a share such as '1x'."))),
            None => Ok(Size::Px(v.scalar()?)),
        }
    };
    match v {
        Value::Cell(c) => c.data.iter().map(one).collect(),
        Value::Num(t) if t.class != Class::Char => Ok(t.re.iter().map(|x| Size::Px(*x)).collect()),
        Value::Str(s) => s.data.iter().map(|s| one(&Value::from(&**s))).collect(),
        v => Ok(vec![one(v)?]),
    }
}
fn cells_of(v: &Value) -> Vec<Vec<String>> {
    let d = v.dims();
    let (r, c) = (d[0], d[1..].iter().product::<usize>());
    let text = |i: usize| match v {
        Value::Num(t) if t.class == Class::Logical => if t.re[i] != 0.0 { "true".into() } else { "false".into() },
        Value::Num(t) => crate::format::g(t.re[i], 5),
        Value::Str(s) => s.data[i].clone(),
        Value::Cell(c) => match &c.data[i] {
            Value::Num(t) if t.class == Class::Logical && t.is_scalar() => if t.re[0] != 0.0 { "true".into() } else { "false".into() },
            Value::Num(t) if t.is_scalar() && t.class != Class::Char => crate::format::g(t.re[0], 5),
            Value::Num(t) if t.re.is_empty() => String::new(),
            x => x.str_opt().unwrap_or_else(|| crate::format::brief(x, true)),
        },
        _ => String::new(),
    };
    (0..r).map(|i| (0..c).map(|j| text(i + j * r)).collect()).collect()
}
fn bad_prop<T>(k: &str, what: &str) -> R<T> {
    err_id("MATLAB:class:InvalidProperty", format!("Unrecognized property '{k}' for {what}."))
}

pub fn set_control(it: &mut Interp, id: u32, k: &str, v: &Value) -> R<()> {
    let key = k.to_lowercase();
    let Some(c) = it.control(id).cloned() else { return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.") };
    let mut c = c;
    if place_prop(it, id, &mut c.place, &key, v)? {
        *it.control(id).unwrap() = c;
        return Ok(());
    }
    use Style::*;
    let text_style = matches!(c.style, Edit | TextArea);
    match key.as_str() {
        "style" => {
            let s = match v.str()?.to_lowercase().as_str() {
                "pushbutton" => Push,
                "togglebutton" => Toggle,
                "radiobutton" => Radio,
                "checkbox" => Check,
                "edit" => Edit,
                "text" => Label,
                "slider" => Slider,
                "listbox" => List,
                "popupmenu" => Popup,
                "frame" => Panel,
                s => return err(format!("Unknown style '{s}' of a control.")),
            };
            let n = Control::new(id, s, false, c.place.parent);
            (c.style, c.align) = (s, n.align);
            if matches!(s, List | Popup) && c.picked.is_empty() {
                c.picked = vec![0];
                c.items = c.text.lines().map(String::from).collect();
            }
        }
        "string" | "text" | "title" if !c.modern && matches!(c.style, List | Popup) => {
            c.items = match v.str_opt() {
                // One text with bars separates the choices.
                Some(s) => s.split('|').map(String::from).collect(),
                None => v.str_list()?.iter().map(|s| s.trim_end().to_string()).collect(),
            };
            let n = c.items.len();
            c.picked.retain(|p| *p < n);
            if c.picked.is_empty() && c.style == Popup {
                c.picked = vec![0];
            }
        }
        "string" | "text" | "title" | "label" => c.text = lines(v)?,
        "items" => {
            c.items = v.str_list()?;
            let n = c.items.len();
            c.picked.retain(|p| *p < n);
            if c.picked.is_empty() && matches!(c.style, Popup | Switch) && n > 0 {
                c.picked = vec![0];
            }
        }
        "value" => {
            let data = it.prop(id, "itemsdata").cloned().filter(|v| !v.is_empty());
            if c.modern && matches!(c.style, Popup | List | Switch) || c.modern && c.style == Knob && !c.items.is_empty() {
                let want: Vec<Value> = match (v, &data) {
                    (Value::Cell(l), _) if c.multi || data.is_none() => l.data.clone(),
                    (v, _) => vec![v.clone()],
                };
                let mut p = vec![];
                for w in want {
                    let at = match &data {
                        Some(Value::Cell(d)) => d.data.iter().position(|x| super::array::equal(x, &w)),
                        Some(d) => (0..d.numel()).find(|i| crate::index::index(d, &[(*i as f64 + 1.0).into()]).is_ok_and(|x| super::array::equal(&x, &w))),
                        None => w.str_opt().and_then(|s| c.items.iter().position(|i| *i == s)),
                    };
                    match at {
                        Some(i) => p.push(i),
                        None if c.editable && c.style == Popup && w.is_text() => c.text = w.str()?,
                        None => return err_id("MATLAB:ui:DropDown:invalidValue", "The value must be one of the items."),
                    }
                }
                c.picked = p;
            } else if text_style && c.modern {
                c.text = lines(v)?;
            } else if c.style == Date {
                c.text = if v.is_empty() || matches!(v, Value::Obj(_)) && it.call("isnat", vec![v.clone()], 1)?[0].is_true()? { String::new() } else { let d = it_date(it, v)?; it.call("string", vec![d, Value::from("yyyy-MM-dd")], 1)?.remove(0).str()? };
            } else if matches!(c.style, Popup | List) {
                c.picked = num(v)?.re.iter().filter(|x| **x >= 1.0).map(|x| *x as usize - 1).collect();
            } else if matches!(c.style, Radio | Toggle | Check) {
                let b = num(v)?.re.first().is_some_and(|x| *x != 0.0 && (*x == c.range.1 || c.modern || *x != c.range.0));
                c.value = if b { c.range.1 } else { c.range.0 };
                if b && it.control(c.place.parent).is_some_and(|p| p.style == Buttons) {
                    let parent = c.place.parent;
                    *it.control(id).unwrap() = c;
                    it.select_button(parent, id, false);
                    return Ok(());
                }
            } else {
                let x = v.scalar()?;
                if c.modern && matches!(c.style, Slider | Spinner | Number) && !(x >= c.range.0 && x <= c.range.1) {
                    return err_id("MATLAB:ui:Slider:valueNotInRange", "The value must lie within the limits.");
                }
                c.value = x;
            }
        }
        "selectedobject" => {
            let to = Interp::handle_ids(v).unwrap_or_else(|| v.clone());
            let to = num(&to)?.re.first().copied().unwrap_or(0.0) as u32;
            it.select_button(id, to, false);
            return Ok(());
        }
        "selectedtab" => {
            let to = num(&Interp::handle_ids(v).unwrap_or_else(|| v.clone()))?.re.first().copied().unwrap_or(0.0) as u32;
            let n = it.figure_of(id).unwrap();
            c.picked = it.gfx.figs[&n].tabs(id).iter().position(|t| *t == to).into_iter().collect();
        }
        "min" => c.range.0 = v.scalar()?,
        "max" => {
            let on = c.value == c.range.1;
            c.range.1 = v.scalar()?;
            if on && matches!(c.style, Radio | Toggle | Check) {
                c.value = c.range.1;
            }
            c.multi = c.range.1 - c.range.0 > 1.0;
        }
        "limits" => {
            let p = num(v)?.re.clone();
            if p.len() != 2 || !(p[0] < p[1]) {
                return err("Limits must be a 2-element vector of increasing values.");
            }
            c.range = (p[0], p[1]);
            c.value = c.value.clamp(p[0], p[1]);
        }
        "step" => c.step = v.scalar()?,
        "sliderstep" => c.step = num(v)?.re.first().copied().unwrap_or(0.01),
        "multiselect" => c.multi = on(v)?,
        "enable" => c.enabled = on(v)?,
        "visible" => c.visible = on(v)?,
        "editable" if c.style != Table => c.editable = on(v)?,
        "orientation" => c.vertical = v.str()?.eq_ignore_ascii_case("vertical"),
        "foregroundcolor" | "fontcolor" => c.fg = Some(color(v)?),
        "color" if c.style == Lamp => c.fg = Some(color(v)?),
        "backgroundcolor" => c.bg = if v.str_opt().as_deref() == Some("none") { None } else { Some(color(v)?) },
        "fontsize" => c.font = v.scalar()?.clamp(1.0, 500.0),
        "fontweight" => c.bold = v.str()? == "bold",
        "fontangle" => c.italic = v.str()? == "italic",
        "horizontalalignment" => c.align = match v.str()?.as_str() { "left" => -1, "right" => 1, _ => 0 },
        "tooltip" | "tooltipstring" => c.tip = lines(v)?,
        "placeholder" => c.hint = v.str()?,
        "rowheight" | "columnwidth" if c.grid.is_some() => {
            let s = sizes(v)?;
            let g = c.grid.as_mut().unwrap();
            if key == "rowheight" { g.rows = s } else { g.cols = s }
        }
        "padding" if c.grid.is_some() => {
            let p = num(v)?.re.clone();
            c.grid.as_mut().unwrap().pad = if p.len() == 1 { [p[0]; 4] } else { four(v)? };
        }
        "rowspacing" if c.grid.is_some() => c.grid.as_mut().unwrap().gap.1 = v.scalar()?,
        "columnspacing" if c.grid.is_some() => c.grid.as_mut().unwrap().gap.0 = v.scalar()?,
        "data" if c.style == Table => {
            let mut show = v.clone();
            if matches!(v, Value::Obj(o) if o.cls.columns.is_some()) {
                show = it.call("table2cell", vec![v.clone()], 1)?.remove(0);
                c.table.heads = { let p = StructArr::from_pairs(vec![("type", Value::from(".")), ("subs", Value::from("Properties"))]); let q = StructArr::from_pairs(vec![("type", Value::from(".")), ("subs", Value::from("VariableNames"))]); let r = it.call("subsref", vec![v.clone(), p.into()], 1)?.remove(0); it.call("subsref", vec![r, q.into()], 1)?.remove(0).str_list()? };
                if let Value::Cell(q) = &show {
                    // Objects such as dates are shown as text.
                    let l: Vec<Value> = q.data.iter().map(|x| if matches!(x, Value::Obj(_)) { it.call("char", vec![x.clone()], 1).map(|mut r| r.remove(0)).unwrap_or_else(|_| Value::from("")) } else { x.clone() }).collect();
                    show = Arr::new(q.dims.clone(), l).into();
                }
            }
            c.table.rows = cells_of(&show);
            it.ui.props.entry(id).or_default().insert("data".into(), v.clone());
        }
        "columnname" => c.table.heads = if v.is_empty() || v.str_opt().as_deref() == Some("numbered") { vec![] } else { v.str_list()? },
        "rowname" => c.table.names = if v.is_empty() || v.str_opt().as_deref() == Some("numbered") { vec![] } else { v.str_list()? },
        "columneditable" => c.table.editable = num(v)?.re.iter().map(|x| *x != 0.0).collect(),
        "columnwidth" => c.table.widths = match v {
            Value::Cell(l) => l.data.iter().map(|x| x.scalar().ok().filter(|_| !x.is_text())).collect(),
            _ => vec![],
        },
        "imagesource" | "cdata" | "icon" => {
            let img = if let Some(p) = v.str_opt().filter(|_| v.is_text()) { if p.is_empty() { Value::empty() } else { it.call("imread", vec![Value::from(&*p)], 1)?.remove(0) } } else { v.clone() };
            let d = img.dims();
            c.image = match &img {
                Value::Num(t) if d.len() == 3 && d[2] == 3 => {
                    let (h, w) = (d[0], d[1]);
                    let k = if t.class == Class::UInt8 { 1.0 } else { 255.0 };
                    Some((w, h, (0..h * w).map(|i| { let (r, q) = (i / w, i % w); [0, 1, 2].map(|b| (t.re[r + q * h + b * h * w] * k).clamp(0.0, 255.0) as u8) }).collect()))
                }
                _ => None,
            };
            it.ui.props.entry(id).or_default().insert(key.clone(), v.clone());
        }
        "state" | "checked" => c.value = on(v)? as u8 as f64,
        k2 if quiet(k2) => {
            it.ui.props.entry(id).or_default().insert(key.clone(), v.clone());
        }
        _ => return bad_prop(k, "a control"),
    }
    if quiet(&key) {
        it.ui.props.entry(id).or_default().insert(key, v.clone());
    }
    if let Some(x) = it.control(id) {
        *x = c;
    }
    Ok(())
}
fn it_date(it: &mut Interp, v: &Value) -> R<Value> {
    if matches!(v, Value::Obj(_)) { Ok(v.clone()) } else { Ok(it.call("datetime", vec![v.clone()], 1)?.remove(0)) }
}
pub fn get_control(it: &mut Interp, id: u32, key: &str) -> R<Option<Value>> {
    let Some(c) = it.control(id).cloned() else { return Ok(None) };
    if let Some(v) = place_get(it, id, &c.place, key)? {
        return Ok(Some(v));
    }
    use Style::*;
    let texts = |s: &str| if s.contains('\n') { Value::cellstr(&s.lines().map(String::from).collect::<Vec<_>>(), true) } else { Value::from(s) };
    let list = |l: &[String]| Value::cellstr(l, false);
    Ok(Some(match key {
        "style" => Value::from(match c.style { Push => "pushbutton", Toggle => "togglebutton", Radio => "radiobutton", Check => "checkbox", Edit => "edit", Label => "text", Slider => "slider", List => "listbox", Popup => "popupmenu", _ => "frame" }),
        "string" if matches!(c.style, List | Popup) => Value::cellstr(&c.items, true),
        "string" | "text" | "title" | "label" => texts(&c.text),
        "items" => list(&c.items),
        "value" => {
            let data = it.prop(id, "itemsdata").cloned().filter(|v| !v.is_empty());
            let item = |i: usize| match &data {
                Some(Value::Cell(d)) => d.data.get(i).cloned().unwrap_or_else(Value::empty),
                Some(d) => crate::index::index(d, &[(i as f64 + 1.0).into()]).unwrap_or_else(|_| Value::empty()),
                None => c.items.get(i).map_or_else(Value::empty, |s| Value::from(&**s)),
            };
            match c.style {
                Popup | List | Switch if c.modern => {
                    if c.multi { Value::cell_row(c.picked.iter().map(|i| item(*i)).collect()) } else { match c.picked.first() { Some(i) => item(*i), None if c.editable && !c.text.is_empty() => Value::from(&*c.text), None => Value::empty() } }
                }
                Popup | List => Tensor::row(c.picked.iter().map(|i| *i as f64 + 1.0).collect()).into(),
                TextArea => Value::cellstr(&c.text.split('\n').map(String::from).collect::<Vec<_>>(), true),
                Edit if c.modern => Value::from(&*c.text),
                Date => if c.text.is_empty() { it.call("NaT", vec![], 1)?.remove(0) } else { it.call("datetime", vec![Value::from(&*c.text)], 1)?.remove(0) },
                Radio | Toggle | Check if c.modern => (c.value == c.range.1).into(),
                _ => c.value.into(),
            }
        }
        "selectedobject" => {
            let s = it.gfx.figs.values().flat_map(|f| &f.controls).find(|x| x.place.parent == id && matches!(x.style, Radio | Toggle) && x.value == x.range.1).map(|x| x.id);
            match s { Some(s) => it.wrap_id(s)?, None => Value::empty() }
        }
        "selectedtab" => {
            let n = it.figure_of(id).unwrap();
            let t = it.gfx.figs[&n].tabs(id);
            match t.get(c.picked.first().copied().unwrap_or(0)) { Some(t) => { let t = *t; it.wrap_id(t)? } None => Value::empty() }
        }
        "buttons" | "children" => {
            let n = it.figure_of(id).unwrap();
            let f = &it.gfx.figs[&n];
            let l: Vec<f64> = f.controls.iter().filter(|x| x.place.parent == id).map(|x| x.id as f64).chain(f.axes.iter().filter(|a| a.place.as_ref().is_some_and(|p| p.parent == id)).map(|a| a.id as f64)).collect();
            it.wrap_handles(Tensor::col(l).into())?
        }
        "min" => c.range.0.into(),
        "max" => c.range.1.into(),
        "limits" => Tensor::row(vec![c.range.0, c.range.1]).into(),
        "step" => c.step.into(),
        "multiselect" => on_off(c.multi),
        "enable" => on_off(c.enabled),
        "visible" => on_off(c.visible),
        "editable" => on_off(c.editable),
        "foregroundcolor" | "fontcolor" => rgb(&c.fg, 0.0),
        "color" => rgb(&c.fg, 0.0),
        "backgroundcolor" => rgb(&c.bg, 0.94),
        "fontsize" => c.font.into(),
        "fontweight" => Value::from(if c.bold { "bold" } else { "normal" }),
        "fontangle" => Value::from(if c.italic { "italic" } else { "normal" }),
        "horizontalalignment" => Value::from(match c.align { -1 => "left", 1 => "right", _ => "center" }),
        "tooltip" | "tooltipstring" => Value::from(&*c.tip),
        "placeholder" => Value::from(&*c.hint),
        "columnname" => list(&c.table.heads),
        "rowname" => list(&c.table.names),
        "columneditable" => Value::logical(vec![1, c.table.editable.len()], c.table.editable.clone()),
        "rowheight" | "columnwidth" if c.grid.is_some() => {
            let g = c.grid.as_ref().unwrap();
            let s = if key == "rowheight" { &g.rows } else { &g.cols };
            Value::cell_row(s.iter().map(|s| match s { Size::Px(p) => (*p).into(), Size::Star(k) => Value::from(&*format!("{k}x")), Size::Fit => Value::from("fit") }).collect())
        }
        "checked" | "state" => on_off(c.value != 0.0),
        "type" => Value::from(kind_name(&c)),
        _ => return Ok(None),
    }))
}
fn kind_name(c: &Control) -> &'static str {
    use Style::*;
    if !c.modern && !matches!(c.style, Panel | Buttons | Table | Tabs | Tab | Menu | Progress) {
        return "uicontrol";
    }
    match c.style {
        Push => "uibutton",
        Toggle => "uitogglebutton",
        Radio => "uiradiobutton",
        Check => "uicheckbox",
        Edit => "uieditfield",
        Number => "uinumericeditfield",
        Label => "uilabel",
        Slider => "uislider",
        List => "uilistbox",
        Popup => "uidropdown",
        Panel => "uipanel",
        Buttons => "uibuttongroup",
        TextArea => "uitextarea",
        Spinner => "uispinner",
        Table => "uitable",
        Grid => "uigridlayout",
        Tabs => "uitabgroup",
        Tab => "uitab",
        Switch => "uiswitch",
        Knob => "uiknob",
        Gauge => "uigauge",
        Lamp => "uilamp",
        Image => "uiimage",
        Link => "uihyperlink",
        Progress => "progress",
        Menu => "uimenu",
        Date => "uidatepicker",
    }
}

pub fn set_figure(it: &mut Interp, n: u32, k: &str, v: &Value) -> R<()> {
    let key = k.to_lowercase();
    if n == 0 {
        // Values a program keeps with the screen.
        it.ui.props.entry(0).or_default().insert(key, v.clone());
        return Ok(());
    }
    if !it.gfx.figs.contains_key(&n) {
        return err_id("MATLAB:class:InvalidHandle", "Invalid or deleted object.");
    }
    it.gfx.dirty = true;
    let screen = SCREEN;
    let u = units(it, n, false);
    let f = it.gfx.figs.get_mut(&n).unwrap();
    match key.as_str() {
        "name" => f.name = v.str()?,
        "visible" => f.visible = on(v)?,
        "color" if v.str_opt().as_deref() != Some("none") => f.color = color(v)?,
        "position" | "innerposition" | "outerposition" => {
            let q = four(v)?;
            let (x, y) = unit(&u)?.unwrap_or(screen);
            f.size = ((q[2] * x).clamp(1.0, 1e4), (q[3] * y).clamp(1.0, 1e4));
            f.at = (q[0] * x, q[1] * y);
        }
        "units" => {
            unit(&v.str()?.to_lowercase())?;
            it.ui.props.entry(n).or_default().insert("units".into(), Value::from(&*v.str()?.to_lowercase()));
        }
        "menubar" | "toolbar" if v.str_opt().as_deref() == Some("none") => f.bare = true,
        "colormap" => {
            it.call("colormap", vec![(n as f64).into(), v.clone()], 0)?;
        }
        "currentaxes" => {
            let a = num(&Interp::handle_ids(v).unwrap_or_else(|| v.clone()))?.re.first().copied().unwrap_or(0.0) as u32;
            if let Some(i) = f.axes.iter().position(|x| x.id == a) {
                f.cur = i;
            }
        }
        "numbertitle" => f.plain = !on(v)?,
        "closerequestfcn" => f.keep = !v.is_empty() || matches!(v, Value::Func(_)),
        _ if quiet(&key) => {}
        _ => return bad_prop(k, "a figure"),
    }
    if quiet(&key) {
        it.ui.props.entry(n).or_default().insert(key, v.clone());
    }
    Ok(())
}
const SCREEN: (f64, f64) = (1440.0, 900.0);
fn get_figure(it: &mut Interp, n: u32, key: &str) -> R<Option<Value>> {
    let Some(f) = it.gfx.figs.get(&n) else { return Ok(None) };
    Ok(Some(match key {
        "name" => Value::from(&*f.name),
        "number" => (n as f64).into(),
        "visible" => on_off(f.visible),
        "color" => rgb(&Some(f.color), 1.0),
        "type" => Value::from("figure"),
        "position" | "innerposition" | "outerposition" => {
            let (x, y) = unit(&units(it, n, false))?.unwrap_or(SCREEN);
            Tensor::row(vec![f.at.0 / x, f.at.1 / y, f.size.0 / x, f.size.1 / y]).into()
        }
        "units" => Value::from(&*units(it, n, false)),
        "children" => {
            let l: Vec<f64> = f.controls.iter().filter(|x| x.place.parent == n).map(|x| x.id as f64).chain(f.axes.iter().filter(|a| a.place.as_ref().is_none_or(|p| p.parent == n)).map(|a| a.id as f64)).collect();
            it.wrap_handles(Tensor::col(l).into())?
        }
        "currentaxes" => match f.axes.get(f.cur).map(|a| a.id) { Some(a) => it.wrap_id(a)?, None => Value::empty() },
        "parent" => 0.0.into(),
        _ => return Ok(None),
    }))
}
/// Properties kept for any object, and those with a usual default.
pub fn get_other(it: &mut Interp, id: u32, key: &str) -> R<Option<Value>> {
    if id <= 1000 {
        if let Some(v) = get_figure(it, id, key)? {
            return Ok(Some(v));
        }
    } else if let Some(v) = get_control(it, id, key)? {
        return Ok(Some(v));
    }
    if let Some(v) = it.prop(id, key) {
        return Ok(Some(v.clone()));
    }
    if key == "parent" {
        let p = it.gfx.figs.values().find_map(|f| f.axes.iter().find_map(|a| if a.id == id { Some(a.place.as_ref().map_or(f.num, |p| p.parent)) } else { a.items.iter().any(|i| i.id == id).then_some(a.id) }));
        return p.map(|p| it.wrap_id(p)).transpose();
    }
    Ok(match key {
        "tag" => Some(Value::from("")),
        _ if quiet(key) => Some(Value::empty()),
        _ => None,
    })
}
pub fn set_other(it: &mut Interp, id: u32, key: &str, v: &Value) -> bool {
    let ok = quiet(key);
    if ok {
        it.ui.props.entry(id).or_default().insert(key.into(), v.clone());
    }
    ok
}

/// `f(parent, 'Name', value, …)`: a new control in `parent`, the current figure or a new window.
fn make(it: &mut Interp, style: Style, modern: bool, mut a: Vec<Value>) -> R<Value> {
    let mut parent = None;
    if a.first().is_some_and(|v| v.is_numeric() && v.numel() == 1) {
        parent = Some(a.remove(0).scalar()? as u32);
    }
    let mut style = style;
    let mut kind = String::new();
    if a.len() % 2 == 1 && a[0].is_text() {
        kind = a.remove(0).str()?.to_lowercase();
    }
    if let Some(k) = (0..a.len()).step_by(2).find(|k| a[*k].str_opt().is_some_and(|s| s.eq_ignore_ascii_case("parent"))) {
        parent = num(&Interp::handle_ids(&a[k + 1]).unwrap_or_else(|| a[k + 1].clone()))?.re.first().map(|x| *x as u32);
        a.drain(k..k + 2);
    }
    let parent = match parent {
        Some(p) if it.exists(p) => p,
        Some(_) => return err("The parent of the control does not exist."),
        None if modern && !matches!(style, Style::Menu) => {
            let n = it.gfx.figure(None).num;
            it.gfx.fig().modern();
            n
        }
        None => it.gfx.fig().num,
    };
    let n = it.figure_of(parent).unwrap();
    let modern = modern || it.gfx.figs[&n].uifigure;
    match (style, kind.as_str()) {
        (Style::Push, "state") => style = Style::Toggle,
        (Style::Edit, "numeric") => style = Style::Number,
        (_, "" | "push" | "text" | "slider" | "rocker" | "toggle" | "circular" | "semicircular" | "ninetydegree" | "continuous") => {}
        (Style::Gauge, "linear") => style = Style::Progress,
        (Style::Knob, "discrete") => {}
        (_, k) => return err(format!("Unknown kind of control '{k}'.")),
    }
    let id = it.gfx.id();
    let mut c = Control::new(id, style, modern, parent);
    if modern {
        c.text = match style {
            Style::Push | Style::Toggle | Style::Radio => "Button".into(),
            Style::Label => "Label".into(),
            Style::Check => "Check Box".into(),
            Style::Panel | Style::Buttons | Style::Tab => String::new(),
            _ => String::new(),
        };
        match style {
            Style::Popup => (c.items, c.picked, c.editable) = ((1..5).map(|k| format!("Option {k}")).collect(), vec![0], false),
            Style::List => (c.items, c.picked) = ((1..5).map(|k| format!("Item {k}")).collect(), vec![0]),
            Style::Switch => (c.items, c.picked) = (vec!["Off".into(), "On".into()], vec![0]),
            Style::Knob if kind == "discrete" => (c.items, c.picked) = (["Off", "Low", "Medium", "High"].map(String::from).to_vec(), vec![0]),
            Style::Lamp => c.fg = Some([0, 255, 0]),
            _ => {}
        }
        if kind == "toggle" || kind == "linear" && c.range.1 == 0.0 {
            c.vertical = true;
        }
    }
    let f = it.gfx.figs.get_mut(&n).unwrap();
    f.controls.push(c);
    it.gfx.dirty = true;
    let mut r = if style == Style::Grid && a.first().is_some_and(|v| !v.is_text()) { set_grid(it, id, &a.remove(0)) } else { Ok(()) };
    // Lists and limits first: the value has to fit them.
    let rank = |k: &str| match k.to_lowercase().as_str() { "style" | "units" => 0, "items" | "string" | "itemsdata" | "limits" | "min" | "max" | "multiselect" | "columnname" => 1, "value" => 3, _ => 2 };
    let mut pairs: Vec<(String, Value)> = vec![];
    for p in a.chunks(2) {
        match p {
            [k, v] => pairs.push((k.str()?, v.clone())),
            _ => r = err("Specify pairs of property names and values."),
        }
    }
    pairs.sort_by_key(|p| rank(&p.0));
    for (k, v) in pairs {
        if r.is_ok() {
            r = set_control(it, id, &k, &v);
        }
    }
    if let Err(e) = r {
        it.delete_graphics(id);
        return Err(e);
    }
    // The first button of a group starts pressed.
    let f = &it.gfx.figs[&n];
    let press = |x: &&Control| matches!(x.style, Style::Radio | Style::Toggle);
    if f.control(parent).is_some_and(|p| p.style == Style::Buttons) && f.control(id).as_ref().is_some_and(press) && f.controls.iter().filter(press).filter(|x| x.place.parent == parent).count() == 1 {
        let c = it.control(id).unwrap();
        c.value = c.range.1;
    }
    let had = it.prop(id, "createfcn").is_some();
    if had {
        it.fire_ui(id, &["createfcn"], vec![("EventName", Value::from("Create"))]);
    }
    it.wrap_id(id)
}
fn set_grid(it: &mut Interp, id: u32, v: &Value) -> R<()> {
    let p = num(v)?.re.clone();
    let [r, c] = p[..] else { return err("Specify the numbers of rows and columns of the grid.") };
    let k = |x: f64| vec![Size::Star(1.0); (x.max(1.0) as usize).min(500)];
    let g = it.control(id).unwrap().grid.as_mut().unwrap();
    (g.rows, g.cols) = (k(r), k(c));
    Ok(())
}
fn ids(v: &Value) -> Vec<u32> {
    match v {
        Value::Num(t) => t.re.iter().map(|x| if *x >= 1.0 { *x as u32 } else { 0 }).collect(),
        _ => vec![],
    }
}
fn filters(v: Option<&Value>) -> R<Vec<(String, Vec<String>)>> {
    let ext = |s: &str| -> Vec<String> { s.split(';').map(|p| p.trim().trim_start_matches('*').trim_start_matches('.').to_string()).map(|e| if e.is_empty() { "*".into() } else { e }).collect() };
    Ok(match v {
        Some(Value::Cell(c)) => {
            let r = c.dims[0];
            (0..r).map(|i| { let s = c.data[i].str()?; let n = if c.data.len() >= 2 * r { c.data[i + r].str()? } else { s.clone() }; Ok((n, ext(&s))) }).collect::<R<Vec<_>>>()?
        }
        Some(v) if v.is_text() && v.str()?.contains('*') => vec![(v.str()?, ext(&v.str()?))],
        _ => vec![],
    })
}

pub fn register(t: &mut super::Table) {
    macro_rules! controls { ($($name:literal $style:ident $modern:literal),+ $(,)?) => { $( def!(t, $name, 0, 99, |it, a, n| make(it, Style::$style, $modern, a).map(|v| vec![v])); )+ } }
    controls!(
        "uicontrol" Push false, "uipanel" Panel false, "uibuttongroup" Buttons false, "uitable" Table false, "uitabgroup" Tabs false, "uitab" Tab false, "uimenu" Menu false, "uiprogress_" Progress false,
        "uibutton" Push true, "uilabel" Label true, "uieditfield" Edit true, "uitextarea" TextArea true, "uidropdown" Popup true, "uicheckbox" Check true, "uiradiobutton" Radio true, "uitogglebutton" Toggle true, "uislider" Slider true, "uispinner" Spinner true,
        "uilistbox" List true, "uiswitch" Switch true, "uiknob" Knob true, "uigauge" Gauge true, "uilamp" Lamp true, "uiimage" Image true, "uihyperlink" Link true, "uigridlayout" Grid true, "uidatepicker" Date true,
    );
    def!(t, "uifigure", 0, 99, |it, a, n| {
        if a.len() % 2 == 1 {
            return err("Specify pairs of property names and values.");
        }
        let k = it.gfx.figure(None).num;
        it.gfx.fig().modern();
        for p in a.chunks(2) {
            set_figure(it, k, &p[0].str()?, &p[1])?;
        }
        Ok(vec![it.wrap_id(k)?])
    });
    def!(t, "uiaxes", 0, 99, |it, a, n| {
        let parent = if a.first().is_some_and(|v| v.is_numeric()) { a.remove(0).scalar()? as u32 } else { it.gfx.fig().num };
        let Some(k) = it.figure_of(parent) else { return err("The parent of the axes does not exist.") };
        let id = it.gfx.id();
        let f = it.gfx.figs.get_mut(&k).unwrap();
        let mut x = crate::plot::Axes::new(id, [0.0, 0.0, 1.0, 1.0]);
        x.place = Some(Place { parent, pos: [10.0, 10.0, 400.0, 300.0], norm: false, row: None, col: None });
        f.axes.push(x);
        f.cur = f.axes.len() - 1;
        for p in a.chunks(2) {
            let [k, v] = p else { return err("Specify pairs of property names and values.") };
            set_prop(it, id as f64, &k.str()?, v)?;
        }
        Ok(vec![it.wrap_id(id)?])
    });
    def!(t, "handle_text_", 1, 1, |it, a, n| {
        let id = a[0].scalar()? as u32;
        if !it.exists(id) {
            return one("  handle to deleted object\n");
        }
        let kind = kind_of(it, id);
        let mut s = StructArr::new();
        let show: &[&str] = match kind.as_str() {
            "figure" => &["Number", "Name", "Color", "Position", "Units"],
            "axes" => &["XLim", "YLim", "XScale", "YScale", "Position", "Units"],
            "line" => &["Color", "LineStyle", "LineWidth", "Marker", "MarkerSize", "XData", "YData"],
            "uicontrol" => &["Style", "String", "Value", "Position", "Units"],
            "uitable" => &["Data", "ColumnName", "Position"],
            "uibutton" | "uilabel" | "uihyperlink" => &["Text", "Position"],
            "text" => &["String", "FontSize", "Color"],
            "uipanel" | "uibuttongroup" | "uitab" => &["Title", "Position", "Units"],
            _ => &["Value", "Items", "Limits", "Position"],
        };
        for k in show {
            if let Ok(v) = get_prop(it, id as f64, k) {
                s.set(k, v);
            }
        }
        one(&*format!("  {kind} with properties:\n\n{}", crate::format::struct_fields(&s)))
    });
    def!(t, "kind_text_", 1, 1, |it, a, n| { let id = a[0].scalar()? as u32; one(&*kind_of(it, id)) });
    def!(t, "isvalid" | "ishghandle" | "ishandle" | "isgraphics", 1, 2, |it, a, n| {
        let d = a[0].dims();
        if !a[0].is_numeric() {
            return one(Value::logical(d.clone(), vec![false; d.iter().product()]));
        }
        let kind = a.get(1).map(|v| v.str()).transpose()?;
        let r: Vec<bool> = num(&a[0])?.re.clone().iter().map(|x| *x >= 1.0 && x.fract() == 0.0 && it.exists(*x as u32) && kind.as_ref().is_none_or(|k| kind_of(it, *x as u32) == *k)).collect();
        one(Value::logical(d, r))
    });
    def!(t, "findobj" | "findall" | "allchild", 0, 99, |it, a, n| {
        let from = if a.first().is_some_and(|v| v.is_numeric()) { ids(&a.remove(0)) } else { it.gfx.figs.keys().copied().collect() };
        let mut all: Vec<u32> = vec![];
        for r in from {
            if r == 0 {
                all.extend(it.gfx.figs.keys().copied().collect::<Vec<_>>());
            }
            all.push(r);
        }
        let mut k = 0;
        while k < all.len() {
            let Some(f) = it.figure_of(all[k]).and_then(|f| it.gfx.figs.get(&f)) else { k += 1; continue };
            let p = all[k];
            let kids: Vec<u32> = f.controls.iter().filter(|c| c.place.parent == p).map(|c| c.id).chain(f.axes.iter().filter(|x| x.place.as_ref().map_or(f.num, |q| q.parent) == p).map(|x| x.id)).chain(f.axes.iter().filter(|x| x.id == p).flat_map(|x| x.items.iter().map(|i| i.id))).collect();
            all.extend(kids.into_iter().filter(|i| !all.contains(i)).collect::<Vec<_>>());
            k += 1;
        }
        a.retain(|v| !matches!(v.str_opt().as_deref(), Some("-depth" | "flat" | "-and")));
        let mut out = vec![];
        for id in all.into_iter().filter(|i| *i > 0) {
            let mut ok = it.exists(id);
            for p in a.chunks(2) {
                let [k, v] = p else { return err("Specify pairs of property names and values.") };
                let key = k.str()?.trim_start_matches('-').to_lowercase();
                let x = if key == "type" { Some(Value::from(&*kind_of(it, id))) } else { get_prop(it, id as f64, &key).ok() };
                ok = ok && x.is_some_and(|x| super::array::equal(&x, v) || x.str_opt().is_some() && x.str_opt() == v.str_opt());
            }
            if ok {
                out.push(id as f64);
            }
        }
        Ok(vec![it.wrap_handles(Tensor::new(if out.is_empty() { vec![0, 0] } else { vec![out.len(), 1] }, out).into())?])
    });
    def!(t, "gcbo", 0, 0, |it, a, n| match it.ui.running.last().copied() { Some(i) => Ok(vec![it.wrap_id(i)?]), None => one(Value::empty()) });
    def!(t, "gcbf", 0, 0, |it, a, n| match it.ui.running.last().and_then(|i| it.figure_of(*i)) { Some(i) => Ok(vec![it.wrap_id(i)?]), None => one(Value::empty()) });
    def!(t, "ancestor", 2, 3, |it, a, n| {
        let (mut id, want) = (a[0].scalar()? as u32, a[1].str_list()?);
        for _ in 0..50 {
            if want.contains(&kind_of(it, id)) {
                return Ok(vec![it.wrap_id(id)?]);
            }
            match get_other(it, id, "parent")?.and_then(|p| Interp::handle_ids(&p)).and_then(|p| p.scalar().ok()) { Some(p) if p >= 1.0 => id = p as u32, _ => break }
        }
        one(Value::empty())
    });
    def!(t, "guidata", 1, 2, |it, a, n| {
        let Some(f) = it.figure_of(a[0].scalar()? as u32) else { return err("The object does not exist.") };
        if a.len() == 2 {
            it.ui.props.entry(f).or_default().insert("guidata_".into(), a.remove(1));
            return Ok(vec![]);
        }
        one(it.prop(f, "guidata_").cloned().unwrap_or_else(Value::empty))
    });
    def!(t, "guihandles", 0, 1, |it, a, n| {
        let f = match a.first() { Some(v) => it.figure_of(v.scalar()? as u32).unwrap_or(0), None => it.gfx.current };
        let list: Vec<u32> = it.gfx.figs.get(&f).map_or(vec![], |f| std::iter::once(f.num).chain(f.controls.iter().map(|c| c.id)).chain(f.axes.iter().map(|x| x.id)).collect());
        let mut s = StructArr::new();
        for id in list {
            if let Some(tag) = it.prop(id, "tag").and_then(|v| v.str_opt()).filter(|s| !s.is_empty()) {
                let h = it.wrap_id(id)?;
                s.set(&tag, h);
            }
        }
        one(s)
    });
    def!(t, "uiwait", 0, 2, |it, a, n| {
        let f = match a.first() { Some(v) => it.figure_of(v.scalar()? as u32).unwrap_or(0), None => it.gfx.current };
        let until = a.get(1).map(|v| v.scalar()).transpose()?.map(|s| Instant::now() + Duration::from_secs_f64(s.max(0.0).min(1e6)));
        it.ui.resumed.remove(&f);
        if !it.host.has_ui() && until.is_none() {
            return no_window("uiwait");
        }
        it.serve_ui(until, |it| !it.gfx.figs.contains_key(&f) || it.ui.resumed.contains(&f))?;
        Ok(vec![])
    });
    def!(t, "uiresume", 0, 1, |it, a, n| {
        let f = match a.first() { Some(v) => it.figure_of(v.scalar()? as u32).unwrap_or(0), None => it.gfx.current };
        it.ui.resumed.insert(f);
        Ok(vec![])
    });
    def!(t, "waitfor", 1, 3, |it, a, n| {
        let id = a[0].scalar()? as u32;
        if !it.host.has_ui() {
            return no_window("waitfor");
        }
        let watch = a.get(1).map(|v| v.str()).transpose()?;
        let want = a.get(2).cloned();
        let first = match &watch { Some(k) => get_prop(it, id as f64, k).ok(), None => None };
        // The property is looked at between events.
        loop {
            let mut seen = 0;
            it.serve_ui(None, |it| { seen += 1; seen > 1 || !it.exists(id) })?;
            if !it.exists(id) || it.interrupt.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            if let Some(k) = &watch {
                let now = get_prop(it, id as f64, k).ok();
                let hit = match (&want, &now) { (Some(w), Some(v)) => super::array::equal(w, v), (None, v) => !super::array::equal(&first.clone().unwrap_or_else(Value::empty), &v.clone().unwrap_or_else(Value::empty)), _ => true };
                if hit {
                    break;
                }
            }
        }
        Ok(vec![])
    });
    def!(t, "has_ui_", 0, 0, |it, a, n| one(it.host.has_ui()));
    def!(t, "uigetfile" | "uiputfile" | "uigetdir", 0, 5, |it, a, n| unreachable!());
    for (name, kind) in [("uigetfile", FileKind::Open), ("uiputfile", FileKind::Save), ("uigetdir", FileKind::Folder)] {
        let f: Builtin = match kind {
            FileKind::Open => |it, a, _| ask_file(it, a, FileKind::Open),
            FileKind::Save => |it, a, _| ask_file(it, a, FileKind::Save),
            _ => |it, a, _| ask_file(it, a, FileKind::Folder),
        };
        t.insert(name, f);
    }
    def!(t, "timer_start_", 2, 2, |it, a, n| {
        let id = it.gfx.id();
        let next = Instant::now() + Duration::from_secs_f64(a[1].scalar()?.max(0.0).min(1e6));
        it.ui.timers.push(Timer { id, next, obj: a.remove(0) });
        one(id as f64)
    });
    def!(t, "timer_stop_", 1, 1, |it, a, n| {
        let id = a[0].scalar()? as u32;
        it.ui.timers.retain(|t| t.id != id);
        Ok(vec![])
    });
    def!(t, "serve_ui_", 1, 1, |it, a, n| {
        let until = Instant::now() + Duration::from_secs_f64(a[0].scalar()?.max(0.0).min(1e6));
        it.serve_ui(Some(until), |_| false).map(|_| vec![])
    });
    // Do what a user would do, for tests of programs with windows.
    def!(t, "ui_do_", 2, 4, |it, a, n| {
        let id = a[0].scalar()? as u32;
        let Some(fig) = it.figure_of(id) else { return err("The object does not exist.") };
        let v = a.get(2).cloned().unwrap_or_else(Value::empty);
        let what = match a[1].str()?.as_str() {
            "click" => Action::Click,
            "close" => Action::Close,
            "text" => Action::Text(v.str()?),
            "typing" => Action::Typing(v.str()?),
            "number" => Action::Number(v.scalar()?),
            "sliding" => Action::Sliding(v.scalar()?),
            "key" => Action::Key(v.str()?),
            "pick" => Action::Pick(num(&v)?.re.iter().map(|x| (*x - 1.0).max(0.0) as usize).collect()),
            "cell" => { let p = num(&v)?.re.clone(); let [r, c] = p[..] else { return err("Specify a row and a column.") }; Action::Cell((r - 1.0).max(0.0) as usize, (c - 1.0).max(0.0) as usize, a.get(3).map_or(Ok(String::new()), |v| v.str())?) }
            "resize" => { let p = num(&v)?.re.clone(); let [w, h] = p[..] else { return err("Specify a width and a height.") }; Action::Resize(w, h) }
            s => return err(format!("Unknown action '{s}'.")),
        };
        it.ui_event(UiEvent { fig, id: if id == fig { 0 } else { id }, what });
        Ok(vec![])
    });
}
fn no_window<T>(f: &str) -> R<T> {
    err_id("RustLab:noWindow", format!("'{f}' needs a window. Run the program in rustlab-gui."))
}
fn kind_of(it: &mut Interp, id: u32) -> String {
    use crate::plot::Kind;
    if id <= 1000 {
        return "figure".into();
    }
    if let Some(c) = it.control(id) {
        return kind_name(c).into();
    }
    if it.gfx.axes_by_id(id).is_some() {
        return "axes".into();
    }
    match it.gfx.item(id).map(|i| &i.kind) {
        Some(Kind::Line(_)) => "line",
        Some(Kind::Text { .. }) => "text",
        Some(Kind::Image { .. }) => "image",
        Some(Kind::Surface { .. }) => "surface",
        Some(Kind::Ref { .. }) => "constantline",
        Some(_) => "patch",
        None => "",
    }
    .into()
}
fn ask_file(it: &mut Interp, a: Vec<Value>, kind: FileKind) -> R<Vec<Value>> {
    let mut a = a;
    let many = match a.iter().position(|v| v.str_opt().is_some_and(|s| s.eq_ignore_ascii_case("multiselect"))) {
        Some(k) => {
            let r = a.get(k + 1).is_some_and(|v| on(v).unwrap_or(false));
            a.truncate(k);
            r
        }
        None => false,
    };
    let kind = if many && kind == FileKind::Open { FileKind::OpenMany } else { kind };
    let text = |k: usize| a.get(k).and_then(|v| v.str_opt()).unwrap_or_default();
    let (title, start) = match kind {
        FileKind::Folder => (text(1), text(0)),
        // A single name in place of the filter is the suggested file.
        _ => (text(1), if text(2).is_empty() && !text(0).contains('*') && !matches!(a.first(), Some(Value::Cell(_))) { text(0) } else { text(2) }),
    };
    let ask = FileAsk { kind, title: if title.is_empty() { match kind { FileKind::Save => "Save".into(), FileKind::Folder => "Select a folder".into(), _ => "Open".into() } } else { title }, filters: filters(a.first())?, start: start.into() };
    it.flush_figures();
    let got = it.host.ask_file(&ask);
    let Some(l) = got.filter(|l| !l.is_empty()) else { return Ok(vec![0.0.into(), 0.0.into(), 0.0.into()]) };
    if kind == FileKind::Folder {
        return one(&*l[0].to_string_lossy());
    }
    let dir = l[0].parent().map(|d| d.join("").to_string_lossy().into_owned()).unwrap_or_default();
    let names: Vec<String> = l.iter().map(|p| p.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    let n = if many && names.len() > 1 { Value::cellstr(&names, false) } else { Value::from(&*names[0]) };
    Ok(vec![n, Value::from(&*dir), 1.0.into()])
}
