//! Block diagrams: the model a user edits, and the library blocks come from.
//! `library` lists the blocks, `engine` runs a model with the blocks `make` builds,
//! `store` turns models into trees that `mdl` and `slx` keep in files, and `commands`
//! exposes all of it to programs.
mod addon;
pub mod aero;
pub mod radar;
mod scope;
pub mod workspace;
pub mod vision;
mod cfun;
mod accel;
pub mod chart;
mod chart_code;
mod chart_file;
mod chart_run;
mod chart_type;
mod chart_table;
mod chart_object;
mod chart_atom;
pub mod codegen;
pub mod commands;
pub mod engine;
pub mod external;
mod kernel;
mod library;
mod make;
pub mod mask;
pub mod mdl;
mod more;
pub mod phys;
mod sfun;
mod slx;
mod solver;
pub mod store;
pub mod tree;
pub mod zip;

pub use library::*;
pub use mask::Mask;
pub use phys::{Dom, Pin, Wire};

use crate::value::{err, R};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn spec(kind: &str) -> Option<&'static Spec> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&str, &Spec>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| LIBRARY.iter().map(|s| (s.kind, s)).collect()).get(kind).copied()
}
/// A setting of a kind of block, or one that all blocks have.
pub fn param(kind: &str, n: &str) -> Option<&'static Param> {
    let find = |v: &'static [Param]| v.iter().find(|p| p.name.eq_ignore_ascii_case(n));
    spec(kind).and_then(|s| find(s.params)).or_else(|| find(EVERY))
}
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// Find a library block from a path such as `simulink/Sources/Sine Wave`.
pub fn find_spec(path: &str) -> Option<&'static Spec> {
    if let Some(k) = phys::kind_at(path) {
        return spec(k);
    }
    // Some blocks of add-on libraries share a name with others.
    if let Some(x) = path.starts_with("vision").then(|| vision::SOURCES.iter().find(|x| plain(x.1) == plain(path))).flatten() {
        return spec(x.0);
    }
    let n = plain(path.rsplit('/').next()?);
    let n = match n.as_str() {
        "inport" => "in1",
        "outport" => "out1",
        "saturate" => "saturation",
        "lookuptable" => "1dlookuptable",
        "atomicsubsystem" => "subsystem",
        "discretizeddcderivative" => "discretederivative",
        "initialcondition" => "ic",
        n => n,
    }
    .to_string();
    LIBRARY.iter().find(|s| plain(s.name) == n || plain(s.kind) == n).or_else(|| {
        let p = PRESETS.iter().find(|p| plain(p.name) == n)?;
        spec(p.kind)
    })
}
/// A new block for a library path, with the settings that path implies.
pub fn from_library(path: &str) -> Option<Block> {
    let n = plain(path.rsplit('/').next()?);
    let own = phys::kind_at(path).is_some() || LIBRARY.iter().any(|s| plain(s.name) == n || plain(s.kind) == n);
    match PRESETS.iter().find(|p| plain(p.name) == n && !own) {
        Some(p) => Some(p.block()),
        None => find_spec(path).map(Block::new),
    }
}
impl Preset {
    pub fn block(&self) -> Block {
        let mut b = Block::new(spec(self.kind).unwrap());
        b.name = self.name.into();
        for (k, v) in self.params {
            if *k != "#" {
                b.set(k, v);
                continue;
            }
            if phys::ready::fill(v, &mut b) {
                continue;
            }
            let s = b.sub.as_mut().unwrap();
            let mut y = 40.0;
            for w in v.split(' ') {
                match w {
                    "variants" => {
                        s.lines.clear();
                        for (i, x) in ["Choice1", "Choice2"].into_iter().enumerate() {
                            let mut c = Block::new(spec("SubSystem").unwrap());
                            c.name = x.into();
                            c.move_to(200.0, 40.0 + 100.0 * i as f64);
                            s.add(c);
                        }
                    }
                    "serve" => {
                        s.lines.clear();
                        s.blocks.clear();
                        let mut add = |k: &str, x: f64, y: f64, set: &[(&str, &str)]| {
                            let mut c = Block::new(spec(k).unwrap());
                            c.move_to(x, y);
                            set.iter().for_each(|(k, v)| c.set(k, v));
                            s.add(c)
                        };
                        add("TriggerPort", 220.0, 30.0, &[("TriggerType", "function-call"), ("IsSimulinkFunction", "on"), ("FunctionName", "f")]);
                        let (i, o) = (add("ArgIn", 110.0, 103.0, &[]), add("ArgOut", 360.0, 103.0, &[]));
                        s.lines.push(Line { from: (i, 0), to: (o, 0) });
                    }
                    "call" => s.blocks.values_mut().filter(|b| b.kind == "TriggerPort").for_each(|b| b.set("TriggerType", "function-call")),
                    k => {
                        let mut c = Block::new(spec(k).unwrap());
                        c.move_to(220.0, y);
                        y += 0.0;
                        if k == "WhileIterator" {
                            c.move_to(220.0, 180.0);
                        }
                        let id = s.add(c);
                        if k == "TriggerPort" && v.contains("EnablePort") {
                            s.blocks.get_mut(&id).unwrap().move_to(280.0, 40.0);
                        }
                    }
                }
            }
        }
        if self.name.starts_with("Variant") {
            b.set("LabelModeActiveChoice", "Choice1");
        }
        if matches!(b.kind.as_str(), "Sum" | "Lookup_n-D") {
            b.pos[3] = b.pos[1] + 34.0;
            b.pos[2] = b.pos[0] + 34.0;
        }
        b
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub name: String,
    pub kind: String,
    /// Settings that differ from the library, plus any this version does not know.
    pub params: Vec<(String, String)>,
    /// Left, top, right, bottom.
    pub pos: [f64; 4],
    /// Inputs on the right instead of the left.
    pub flip: bool,
    /// Quarter turns to the right, after `flip`.
    pub rot: u8,
    pub sub: Option<System>,
    /// Ports of a block whose settings do not tell them.
    pub given: Option<(usize, usize)>,
    /// Its physical ports on the left and right.
    pub given_conns: Option<(usize, usize)>,
    pub mask: Option<Box<Mask>>,
    /// The block of another library file that this is a copy of.
    pub link: Option<String>,
    /// Parts of a file's entry that mean nothing to this program, kept for saving.
    pub extra: Vec<tree::Elem>,
    /// Number in the file, which other parts of the file may refer to.
    pub sid: Option<String>,
}
impl Block {
    pub fn bare(name: &str, kind: &str, size: (f64, f64)) -> Block {
        Block { name: name.into(), kind: kind.into(), params: vec![], pos: [0.0, 0.0, size.0, size.1], flip: false, rot: 0, sub: None, given: None, given_conns: None, mask: None, link: None, extra: vec![], sid: None }
    }
    pub fn new(spec: &Spec) -> Block {
        let mut b = Block::bare(spec.name, spec.kind, spec.size);
        if spec.kind == "SubSystem" {
            // As in the library: one input passed straight to one output.
            let mut s = System::default();
            for (k, x) in [("Inport", 110.0), ("Outport", 360.0)] {
                let mut b = Block::new(self::spec(k).unwrap());
                b.move_to(x, 103.0);
                s.add(b);
            }
            s.lines.push(Line { from: (1, 0), to: (2, 0) });
            b.sub = Some(s);
        }
        b
    }
    pub fn move_to(&mut self, x: f64, y: f64) {
        let (w, h) = (self.pos[2] - self.pos[0], self.pos[3] - self.pos[1]);
        self.pos = [x, y, x + w, y + h];
    }
    pub fn get(&self, n: &str) -> &str {
        if let Some(v) = self.params.iter().find(|p| p.0.eq_ignore_ascii_case(n)) {
            return &v.1;
        }
        param(&self.kind, n).map_or("", |p| p.default)
    }
    pub fn set(&mut self, n: &str, v: &str) {
        let known = param(&self.kind, n);
        let n = known.map_or(n, |p| p.name);
        self.params.retain(|p| !p.0.eq_ignore_ascii_case(n));
        if known.is_none_or(|p| p.default != v) {
            self.params.push((n.into(), v.into()));
        }
        if n == "Chart" && self.kind == "Chart" {
            chart::sync(self);
        }
    }
    pub fn on(&self, n: &str) -> bool {
        self.get(n) == "on"
    }
    /// Signs of a Sum or Product, one for each input.
    pub fn signs(&self) -> Vec<char> {
        let (t, plus) = (self.get("Inputs").trim(), if self.kind == "Sum" { '+' } else { '*' });
        match t.parse::<usize>() {
            Ok(n) => vec![plus; n.clamp(1, 100)],
            Err(_) => {
                let v: Vec<char> = t.chars().filter(|c| "+-*/".contains(*c)).collect();
                if v.is_empty() { vec![plus] } else { v }
            }
        }
    }
    /// Numbers of signal inputs and outputs.
    pub fn ports(&self) -> (usize, usize) {
        let n = |k: &str| count(self.get(k)).clamp(1, 1000);
        let is = |k: &str, v: &str| (self.get(k) == v) as usize;
        let not = |k: &str, v: &str| (self.get(k) != v) as usize;
        let on = |k: &str| self.on(k) as usize;
        let list = |k: &str| split_top(self.get(k)).len();
        let picked = || split_top(self.get("IndexOptions")).iter().filter(|s| s.contains("port")).count();
        if let Some(p) = vision::ports(self) {
            return p;
        }
        match self.kind.as_str() {
            "Constant" | "Step" | "Ramp" | "DiscretePulseGenerator" | "SignalGenerator" | "RepeatingSequence" | "RepeatingSequenceInterpolated" | "RepeatingSequenceStair" | "ChirpSignal" | "Clock" | "DigitalClock" | "RandomNumber" | "UniformRandomNumber" | "BandLimitedNoise" | "CounterFreeRunning" | "CounterLimited" | "FromWorkspace" | "FromFile" | "FromSpreadsheet" | "DiscreteImpulse" | "BernoulliBinaryGenerator" | "RandomIntegerGenerator" | "Ground" | "Inport" | "From" | "DataStoreRead" | "FunctionCallGenerator" => (0, 1),
            "Sin" => (is("TimeSource", "Use external signal"), 1),
            "SignalBuilder" => (0, n("NumOutputs")),
            "Scope" => (n("NumInputPorts"), 0),
            "XYGraph" => (2, 0),
            "SpectrumAnalyzer" | "ArrayPlot" => (1, 0),
            "KalmanFilter" | "Convolution" | "CrossProduct" | "ErrorRateCalculation" => (2, 1),
            "LMSFilter" => (2, 3),
            "Sort" => (1, 1 + is("sortmode", "Value and index")),
            "DFlipFlop" | "JKFlipFlop" => (3, 2),
            "DLatch" | "SRFlipFlop" => (2, 2),
            "Display" | "ToWorkspace" | "ToFile" | "Terminator" | "Stop" | "Outport" | "Goto" | "Assertion" | "DataStoreWrite" => (1, 0),
            "CheckDynamicLowerBound" | "CheckDynamicUpperBound" => (2, on("export")),
            "CheckDynamicRange" | "CheckDynamicGap" => (3, on("export")),
            k if k.starts_with("Check") => (1, on("export")),
            "Integrator" => (1 + not("ExternalReset", "none") + is("InitialConditionSource", "external"), 1 + on("ShowStatePort")),
            "PIDController" | "DiscretePIDController" => (1 + not("ExternalReset", "none") + on("TrackingMode"), 1),
            "PIDController2DOF" => (2 + not("ExternalReset", "none") + on("TrackingMode"), 1),
            "SecondOrderIntegrator" => (1, 2),
            "Delay" => (1 + is("DelayLengthSource", "Input port") + not("ExternalReset", "None"), 1),
            "Sum" | "Product" => (self.signs().len(), 1),
            "Math" => (if ["pow", "hypot", "rem", "mod"].contains(&self.get("Operator")) { 2 } else { 1 }, 1),
            "Trigonometry" => (1 + is("Operator", "atan2"), 1 + is("Operator", "sincos")),
            "MinMax" | "Mux" | "Merge" | "BusCreator" => (n("Inputs"), 1),
            "Logic" => (if self.get("Operator") == "NOT" { 1 } else { n("Inputs") }, 1),
            "BitwiseOperator" => (if self.on("UseBitMask") || self.get("logicop") == "NOT" { 1 } else { n("NumInputPorts") }, 1),
            "RelationalOperator" | "DotProduct" | "VariableTransportDelay" | "MinMaxRunningResettable" | "IndexVector" | "ManualSwitch" => (2, 1),
            "Switch" | "IntervalTestDynamic" | "DeadZoneDynamic" | "SaturationDynamic" | "RateLimiterDynamic" | "LookupTableDynamic" => (3, 1),
            "Assignment" => (2 + picked(), 1),
            "Selector" => (1 + picked(), 1),
            "Find" => (1, 1 + on("ShowOutputForNonzeroInputValues")),
            "Concatenate" => (n("NumInputs"), 1),
            "ComplexToMagnitudeAngle" | "ComplexToRealImag" => (1, 1 + self.get("Output").contains(" and ") as usize),
            "MagnitudeAngleToComplex" | "RealImagToComplex" => (1 + self.get("Input").contains(" and ") as usize, 1),
            "Lookup_n-D" => (n("NumberOfTableDimensions"), 1),
            "PreLookup" => (1, 2),
            "Interpolation_n-D" => (2 * n("NumberOfTableDimensions"), 1),
            "LookupNDDirect" => (n("NumberOfTableDimensions").saturating_sub(match self.get("InputsSelectThisObjectFromTable") { "Column" => 1, "Element" => 0, _ => 2 }), 1),
            "Demux" => (1, n("Outputs")),
            "BusSelector" => (1, if self.on("OutputAsBus") { 1 } else { list("OutputSignals").max(1) }),
            "BusAssignment" => (1 + list("AssignedSignals"), 1),
            "MultiPortSwitch" => (1 + n("Inputs") + is("DataPortForDefault", "Additional data port"), 1),
            "SubSystem" => self.sub.as_ref().map_or(self.given.unwrap_or((0, 0)), |s| (s.count("Inport"), s.count("Outport"))),
            "EnablePort" | "TriggerPort" | "ResetPort" | "ActionPort" | "DataStoreMemory" | "GotoTagVisibility" => (0, 0),
            "If" => (n("NumInputs"), 1 + list("ElseIfExpressions") + on("ShowElse")),
            "ArgIn" => (0, 1),
            "ArgOut" => (1, 0),
            "FunctionCaller" => chart::head(self.get("FunctionPrototype")).map_or((0, 0), |h| (h.1.len(), h.2.len())),
            "SwitchCase" => (1, split_top(self.get("CaseConditions").trim().trim_start_matches('{').trim_end_matches('}')).len() + on("ShowDefaultCase")),
            "ForIterator" => (is("IterationSource", "external"), 1),
            "WhileIterator" => (1 + is("WhileBlockType", "while"), 1),
            "MATLABFunction" => signature(self.get("Script"), self.get("ParameterNames")),
            "Chart" => chart::ports(self.get("Chart")),
            "SimulinkPSConverter" => (1, 0),
            "PSSimulinkConverter" => (0, 1),
            "TwoWayConnection" => (1, 1),
            k if phys::part(k).is_some() => (0, 0),
            k if aero::def(k).is_some() => aero::ports(self).map_or((0, 0), |p| (p.0.len(), p.1.len())),
            _ => self.given.unwrap_or((1, 1)),
        }
    }
    /// Control inputs of a subsystem, after its signal inputs.
    pub fn controls(&self) -> Vec<&'static str> {
        if self.kind == "Chart" {
            return if chart::triggered(self.get("Chart")) { vec!["Trigger"] } else { vec![] };
        }
        let Some(s) = &self.sub else { return vec![] };
        if self.served().is_some() {
            return vec![];
        }
        [("EnablePort", "Enable"), ("TriggerPort", "Trigger"), ("ActionPort", "Ifaction"), ("ResetPort", "Reset")].into_iter().filter(|k| s.count(k.0) > 0).map(|k| k.1).collect()
    }
    /// The name of the function that a Simulink Function block is.
    pub fn served(&self) -> Option<&str> {
        self.sub.as_ref()?.blocks.values().find(|b| b.kind == "TriggerPort" && b.on("IsSimulinkFunction")).map(|b| b.get("FunctionName"))
    }
    pub fn inputs(&self) -> usize {
        self.ports().0 + self.controls().len()
    }
    /// Turn a point of the upright block, seen from its centre, to where it is drawn.
    fn turned(&self, x: f64, y: f64) -> (f64, f64) {
        let x = if self.flip { -x } else { x };
        let (x, y) = match self.rot % 4 {
            1 => (-y, x),
            2 => (-x, -y),
            3 => (y, -x),
            _ => (x, y),
        };
        ((self.pos[0] + self.pos[2]) / 2.0 + x, (self.pos[1] + self.pos[3]) / 2.0 + y)
    }
    /// Half the size of the upright block.
    fn half(&self) -> (f64, f64) {
        let (w, h) = ((self.pos[2] - self.pos[0]) / 2.0, (self.pos[3] - self.pos[1]) / 2.0);
        if self.rot % 2 == 1 { (h, w) } else { (w, h) }
    }
    /// Where a line meets input `i`; control inputs are on top.
    pub fn in_at(&self, i: usize) -> (f64, f64) {
        let (w, h) = self.half();
        let n = self.ports().0;
        if i >= n {
            let m = self.controls().len() as f64;
            let x = -w + 2.0 * w * (i - n + 1) as f64 / (m + 1.0);
            return self.turned(if self.flip { -x } else { x }, -h);
        }
        if self.kind == "Sum" && self.get("IconShape") == "round" {
            // A leading | leaves the top of the circle free.
            let slots: Vec<usize> = self.get("Inputs").chars().filter(|c| "+-|".contains(*c)).enumerate().filter(|(_, c)| *c != '|').map(|(k, _)| k).collect();
            let total = self.get("Inputs").chars().filter(|c| "+-|".contains(*c)).count().max(n);
            let k = slots.get(i).copied().unwrap_or(i);
            // From the top through the back to the bottom.
            let a = std::f64::consts::PI * if total > 1 { k as f64 / (total - 1) as f64 } else { 0.5 };
            return self.turned(-w * a.sin(), -w * a.cos());
        }
        self.turned(-w, -h + 2.0 * h * (2 * i + 1) as f64 / (2 * (n + self.conns().0)) as f64)
    }
    pub fn out_at(&self, i: usize) -> (f64, f64) {
        let (w, h) = self.half();
        if self.kind == "Integrator" && i == 1 {
            return self.turned(0.0, h);
        }
        let n = if self.kind == "Integrator" { 1 } else { (self.ports().1 + self.conns().1).max(1) };
        self.turned(w, -h + 2.0 * h * (2 * i + 1) as f64 / (2 * n) as f64)
    }
}
/// Split at commas that are not inside brackets or quotes.
pub fn split_top(s: &str) -> Vec<String> {
    let (mut o, mut depth, mut quote, mut cur) = (vec![], 0, false, String::new());
    for c in s.chars() {
        match c {
            '\'' => quote = !quote,
            '[' | '(' | '{' if !quote => depth += 1,
            ']' | ')' | '}' if !quote => depth -= 1,
            ',' if depth == 0 && !quote => {
                o.push(std::mem::take(&mut cur).trim().to_string());
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() || !o.is_empty() {
        o.push(cur.trim().into());
    }
    o
}
/// A number of ports: a number, or a list with one entry for each.
fn count(s: &str) -> usize {
    let s = s.trim();
    s.parse().unwrap_or_else(|_| match s.strip_prefix('[') {
        Some(r) => r.trim_end_matches(']').split([' ', ',', ';']).filter(|x| !x.is_empty()).count(),
        None if s.contains(',') || s.starts_with('\'') => split_top(s).len(),
        None => 2,
    })
}
/// Names of the inputs and outputs in the first line of a function.
pub fn header(s: &str) -> (Vec<String>, Vec<String>) {
    let Some(l) = s.lines().map(str::trim).find(|l| l.starts_with("function")) else { return (vec!["u".into()], vec!["y".into()]) };
    let l = l["function".len()..].split('%').next().unwrap_or("");
    let (out, rest) = l.split_once('=').unwrap_or(("", l));
    let names = |s: &str| s.split([',', ' ', '[', ']', '(', ')', ';']).filter(|x| !x.is_empty()).map(String::from).collect();
    (names(rest.split_once('(').map_or("", |x| x.1)), names(out))
}
fn signature(s: &str, params: &str) -> (usize, usize) {
    let (i, o) = header(s);
    let p: Vec<&str> = params.split([',', ' ']).collect();
    (i.iter().filter(|n| !p.contains(&n.as_str())).count(), o.len())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Block and output number.
    pub from: (u32, usize),
    /// Block and input number.
    pub to: (u32, usize),
}
/// What is known about the signal of an output port.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Signal {
    pub name: String,
    /// Record it in `logsout`.
    pub log: bool,
}
/// Text or a shaded area on the canvas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    pub text: String,
    pub pos: [f64; 4],
    pub area: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub blocks: BTreeMap<u32, Block>,
    pub lines: Vec<Line>,
    /// Lines between physical ports.
    pub wires: Vec<Wire>,
    /// Names and logging, by output port.
    pub signals: BTreeMap<(u32, usize), Signal>,
    /// Corners of lines laid by hand, by the input port where they end.
    pub routes: BTreeMap<(u32, usize), Vec<[f64; 2]>>,
    /// The same for physical lines, from the first port to the second.
    pub bends: BTreeMap<(Pin, Pin), Vec<[f64; 2]>>,
    pub notes: Vec<Note>,
}
impl System {
    pub fn count(&self, kind: &str) -> usize {
        self.blocks.values().filter(|b| b.kind == kind).count()
    }
    pub fn find(&self, name: &str) -> Option<u32> {
        let n = plain_name(name);
        self.blocks.iter().find(|b| plain_name(&b.1.name) == n).map(|b| *b.0)
    }
    /// A name no other block has, made by counting up.
    pub fn free_name(&self, want: &str) -> String {
        if self.find(want).is_none() {
            return want.into();
        }
        let stem = want.trim_end_matches(|c: char| c.is_ascii_digit());
        (1..).map(|i| format!("{stem}{i}")).find(|n| self.find(n).is_none()).unwrap()
    }
    pub fn add(&mut self, mut b: Block) -> u32 {
        b.name = self.free_name(&b.name);
        if ["Inport", "Outport", "PMIOPort"].contains(&b.kind.as_str()) {
            let used: Vec<usize> = self.blocks.values().filter(|x| x.kind == b.kind).filter_map(|x| x.get("Port").parse().ok()).collect();
            if b.get("Port").parse().map_or(true, |p: usize| used.contains(&p)) {
                b.set("Port", &(1..).find(|i| !used.contains(i)).unwrap().to_string());
            }
        }
        let id = self.blocks.keys().last().map_or(1, |k| k + 1);
        self.blocks.insert(id, b);
        id
    }
    pub fn remove(&mut self, id: u32) {
        self.blocks.remove(&id);
        self.lines.retain(|l| l.from.0 != id && l.to.0 != id);
        self.wires.retain(|w| w.a.0 != id && w.b.0 != id);
        self.clean();
    }
    /// Forget names and corners of lines that are gone.
    pub fn clean(&mut self) {
        let l = &self.lines;
        self.signals.retain(|k, s| (!s.name.is_empty() || s.log) && l.iter().any(|l| l.from == *k));
        self.routes.retain(|k, v| !v.is_empty() && l.iter().any(|l| l.to == *k));
        let w = &self.wires;
        self.bends.retain(|k, v| !v.is_empty() && w.iter().any(|w| (w.a, w.b) == *k));
    }
    /// Connect two ports. An input takes one line, so an old one gives way.
    pub fn connect(&mut self, l: Line) -> R<()> {
        let bad = |b: Option<&Block>, n: usize, have: usize, what: &str| match b {
            None => err("The block does not exist."),
            Some(b) if n >= have => err(format!("Block '{}' has no {what} port {}.", b.name, n + 1)),
            _ => Ok(()),
        };
        let (f, t) = (self.blocks.get(&l.from.0), self.blocks.get(&l.to.0));
        bad(f, l.from.1, f.map_or(0, |b| b.ports().1), "output")?;
        bad(t, l.to.1, t.map_or(0, |b| b.inputs()), "input")?;
        self.lines.retain(|x| x.to != l.to);
        self.routes.remove(&l.to);
        self.lines.push(l);
        Ok(())
    }
    /// Drop lines whose ports no longer exist.
    pub fn tidy(&mut self) {
        let b = &self.blocks;
        self.lines.retain(|l| b.get(&l.from.0).is_some_and(|x| l.from.1 < x.ports().1) && b.get(&l.to.0).is_some_and(|x| l.to.1 < x.inputs()));
        self.tidy_wires();
        self.clean();
    }
    /// Blocks of one kind ordered by port number.
    pub fn numbered(&self, kind: &str) -> Vec<u32> {
        let mut v: Vec<(usize, u32)> = self.blocks.iter().filter(|b| b.1.kind == kind).map(|(i, b)| (b.get("Port").parse().unwrap_or(usize::MAX), *i)).collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    }
    /// Place blocks in columns that follow the signals from left to right.
    pub fn arrange(&mut self) {
        self.routes.clear();
        self.bends.clear();
        // Physical lines count like others, from the right side of one block to the left of the next.
        let mut lines = self.lines.clone();
        lines.extend(self.wires.iter().map(|w| if w.b.1 && !w.a.1 { (w.b, w.a) } else { (w.a, w.b) }).map(|(a, b)| Line { from: (a.0, usize::MAX - a.1 as usize), to: (b.0, usize::MAX - b.1 as usize) }));
        let ids: Vec<u32> = self.blocks.keys().copied().collect();
        let next = |i: u32| lines.iter().filter(move |l| l.from.0 == i).map(|l| l.to.0);
        // Lines that close a loop do not count; find them by walking from the sources.
        let (mut state, mut order) = (BTreeMap::new(), vec![]);
        let mut back = vec![];
        let mut starts = ids.clone();
        starts.sort_by_key(|i| lines.iter().any(|l| l.to.0 == *i));
        for s in starts {
            let mut work = vec![(s, 0)];
            while let Some((v, k)) = work.pop() {
                if k == 0 && state.insert(v, 1).is_some() {
                    state.insert(v, 2);
                    continue;
                }
                match next(v).nth(k) {
                    Some(w) => {
                        work.push((v, k + 1));
                        match state.get(&w) {
                            Some(1) => back.push((v, w)),
                            Some(_) => {}
                            None => work.push((w, 0)),
                        }
                    }
                    None => {
                        state.insert(v, 2);
                        order.push(v);
                    }
                }
            }
        }
        order.reverse();
        let ahead: Vec<Line> = lines.iter().filter(|l| l.from.0 != l.to.0 && !back.contains(&(l.from.0, l.to.0))).copied().collect();
        let mut col: BTreeMap<u32, usize> = ids.iter().map(|i| (*i, 0)).collect();
        for i in &order {
            for l in ahead.iter().filter(|l| l.from.0 == *i) {
                let c = col[i] + 1;
                let t = col.get_mut(&l.to.0).unwrap();
                *t = c.max(*t);
            }
        }
        // Sources sit next to what they feed.
        for i in &order {
            if !ahead.iter().any(|l| l.to.0 == *i) {
                if let Some(c) = ahead.iter().filter(|l| l.from.0 == *i).map(|l| col[&l.to.0]).min() {
                    col.insert(*i, c.saturating_sub(1));
                }
            }
        }
        let mut x = 60.0;
        for c in 0..=col.values().copied().max().unwrap_or(0) {
            // Line each block up with what feeds it, then push overlaps apart.
            let mut v: Vec<(f64, u32)> = order
                .iter()
                .filter(|i| col[i] == c)
                .map(|i| {
                    let b = &self.blocks[i];
                    let y: Vec<f64> = ahead.iter().filter(|l| l.to.0 == *i).map(|l| if l.from.1 > 1 << 40 { let p = self.blocks[&l.from.0].pos; (p[1] + p[3] - b.pos[3] + b.pos[1]) / 2.0 } else { self.blocks[&l.from.0].out_at(l.from.1).1 - (b.in_at(l.to.1).1 - b.pos[1]) }).collect();
                    // Feedback paths go below.
                    let loops = back.iter().any(|q| q.0 == *i) && !ahead.iter().any(|l| l.from.0 == *i);
                    (if y.is_empty() { 60.0 } else { y.iter().sum::<f64>() / y.len() as f64 } + if loops { 70.0 } else { 0.0 }, *i)
                })
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let w = v.iter().map(|q| self.blocks[&q.1].pos).map(|p| p[2] - p[0]).fold(0.0, f64::max);
            let mut free = 0.0f64;
            for (y, i) in v {
                let b = self.blocks.get_mut(&i).unwrap();
                let y = y.max(free).round();
                b.move_to(x + ((w - (b.pos[2] - b.pos[0])) / 2.0).round(), y);
                free = b.pos[3] + 40.0;
            }
            x += w + 60.0;
        }
    }
    /// Move blocks into a new subsystem, with ports for every line that is cut.
    pub fn group(&mut self, ids: &[u32]) -> Option<u32> {
        let ids: Vec<u32> = ids.iter().copied().filter(|i| self.blocks.contains_key(i)).collect();
        if ids.is_empty() {
            return None;
        }
        let inside = |i: u32| ids.contains(&i);
        let mut b = Block::new(spec("SubSystem").unwrap());
        let mut s = System::default();
        for i in &ids {
            s.blocks.insert(*i, self.blocks[i].clone());
        }
        let at = ids.iter().map(|i| self.blocks[i].pos).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |a, p| [a[0].min(p[0]), a[1].min(p[1]), a[2].max(p[2]), a[3].max(p[3])]);
        let (mut ins, mut outs): (Vec<(u32, usize)>, Vec<(u32, usize)>) = (vec![], vec![]);
        let mut outer = vec![];
        for l in std::mem::take(&mut self.lines) {
            match (inside(l.from.0), inside(l.to.0)) {
                (true, true) => {
                    if let Some(r) = self.routes.get(&l.to) {
                        s.routes.insert(l.to, r.clone());
                    }
                    if let Some(g) = self.signals.get(&l.from) {
                        s.signals.insert(l.from, g.clone());
                    }
                    s.lines.push(l)
                }
                (false, false) => outer.push(l),
                (into, _) => {
                    self.routes.remove(&l.to);
                    let list = if into { &mut outs } else { &mut ins };
                    // Lines that share a source share a port.
                    let k = list.iter().position(|f| *f == l.from).unwrap_or_else(|| {
                        list.push(l.from);
                        list.len() - 1
                    });
                    let n = list.len();
                    let kind = if into { "Outport" } else { "Inport" };
                    let have = s.numbered(kind);
                    let port = if k < have.len() {
                        have[k]
                    } else {
                        let mut p = Block::new(spec(kind).unwrap());
                        let y = if into { s.blocks[&l.from.0].out_at(l.from.1).1 } else { s.blocks[&l.to.0].in_at(l.to.1).1 };
                        p.move_to(if into { at[2] + 60.0 } else { at[0] - 90.0 }, y - 7.0);
                        p.set("Port", &n.to_string());
                        let id = s.add(p);
                        if into {
                            s.lines.push(Line { from: l.from, to: (id, 0) });
                        }
                        id
                    };
                    if into {
                        outer.push(Line { from: (0, k), to: l.to });
                    } else {
                        s.lines.push(Line { from: (port, 0), to: l.to });
                        if !outer.iter().any(|o| o.to == (0, k)) {
                            outer.push(Line { from: l.from, to: (0, k) });
                        }
                    }
                }
            }
        }
        let cut = self.cut(&ids, &mut s, at);
        for i in &ids {
            self.blocks.remove(i);
        }
        let h = 20.0 * (ins.len() + s.sided(false).len()).max(outs.len() + s.sided(true).len()).max(2) as f64;
        let (cx, cy) = ((at[0] + at[2]) / 2.0, (at[1] + at[3]) / 2.0);
        b.pos = [cx - 50.0, cy - h / 2.0, cx + 50.0, cy + h / 2.0];
        b.sub = Some(s);
        let id = self.add(b);
        for l in &mut outer {
            if l.from.0 == 0 {
                l.from.0 = id;
            }
            if l.to.0 == 0 {
                l.to.0 = id;
            }
        }
        self.lines = outer;
        let real = |p: Pin| if p.0 == 0 { (id, p.1, p.2) } else { p };
        self.wires = cut.into_iter().map(|w| Wire { a: real(w.a), b: real(w.b) }).collect();
        self.clean();
        Some(id)
    }
}
/// Names compare with line breaks and spaces treated alike.
fn plain_name(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

const ONOFF: &[&str] = &["on", "off"];
const fn p(name: &'static str, default: &'static str, label: &'static str) -> Param {
    Param { name, default, label, choices: &[] }
}
const fn c(name: &'static str, default: &'static str, label: &'static str, choices: &'static [&'static str]) -> Param {
    Param { name, default, label, choices }
}
pub const CONFIG: &[Param] = &[
    p("StartTime", "0.0", "Start time"),
    p("StopTime", "10.0", "Stop time"),
    c("Solver", "ode45", "Solver", &["ode45", "ode23", "ode113", "ode15s", "ode23s", "ode23t", "ode23tb", "VariableStepDiscrete", "ode1", "ode2", "ode3", "ode4", "ode5", "ode8", "ode14x", "FixedStepDiscrete"]),
    p("FixedStep", "auto", "Fixed step size"),
    p("MaxStep", "auto", "Max step size"),
    p("InitialStep", "auto", "Initial step size"),
    p("RelTol", "1e-3", "Relative tolerance"),
    p("AbsTol", "auto", "Absolute tolerance"),
    p("MaxOrder", "5", "Maximum order (ode15s)"),
    p("ExtrapolationOrder", "4", "Extrapolation order (ode14x)"),
    c("ZeroCrossControl", "on", "Zero-crossing detection", ONOFF),
    c("AlgebraicLoopMsg", "warning", "Algebraic loops", &["none", "warning", "error"]),
    c("UnconnectedInputMsg", "warning", "Unconnected inputs", &["none", "warning", "error"]),
    c("SaveFormat", "Dataset", "Format of yout", &["Array", "Structure", "StructureWithTime", "Dataset"]),
    c("SignalLogging", "on", "Log marked signals", ONOFF),
    p("SignalLoggingName", "logsout", "Name of the logged signals"),
    c("SimscapeLogType", "none", "Log data of physical blocks", &["none", "all"]),
    p("SimscapeLogName", "simlog", "Name of the data of physical blocks"),
    c("SaveState", "off", "Save states as xout", ONOFF),
    c("LoadExternalInput", "off", "Read the inputs of the model", ONOFF),
    p("ExternalInput", "[t, u]", "External input"),
    c("LoadInitialState", "off", "Start from given states", ONOFF),
    p("InitialState", "xInitial", "Initial states"),
    p("InitFcn", "", "InitFcn: before the simulation is prepared"),
    p("StartFcn", "", "StartFcn: when the simulation starts"),
    p("StopFcn", "", "StopFcn: after the simulation"),
    p("PreLoadFcn", "", "PreLoadFcn: before the model is loaded"),
    p("PostLoadFcn", "", "PostLoadFcn: after the model is loaded"),
    p("CloseFcn", "", "CloseFcn: before the model is closed"),
    p("Description", "", "Description"),
    p("ModelWorkspaceCode", "", "Code that sets the variables of the model workspace"),
    p("ModelWorkspaceData", "", "Values kept in the model workspace"),
    p("ParameterArgumentNames", "", "Model arguments (names, separated by commas)"),
    c("SystemTargetFile", "grt.tlc", "Kind of C code", &["grt.tlc", "ert.tlc"]),
    c("SimulationMode", "normal", "Simulation mode", &["normal", "accelerator", "rapid-accelerator", "external"]),
    c("ExtMode", "off", "External mode: the program talks to the editor", ONOFF),
    p("ExtModeHost", "127.0.0.1", "Address of the program in external mode"),
    p("ExtModePort", "17725", "Port of the program in external mode"),
    c("ExtModeRealTime", "on", "Run in real time in external mode", ONOFF),
    c("TargetLang", "C", "Language of the code", &["C", "Rust"]),
    c("GenCodeOnly", "off", "Generate code only, without building the program", ONOFF),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub name: String,
    pub path: Option<PathBuf>,
    pub root: System,
    pub config: Vec<(String, String)>,
    /// A library: its blocks are used by other models.
    pub library: bool,
    /// Files inside the .slx that this program does not understand, kept for saving.
    pub parts: std::sync::Arc<Vec<(String, Vec<u8>)>>,
    pub dirty: bool,
}
impl Model {
    pub fn new(name: &str) -> Model {
        Model { name: name.into(), path: None, root: System::default(), config: vec![], library: false, parts: Default::default(), dirty: false }
    }
    pub fn get(&self, n: &str) -> Option<&str> {
        if let Some(v) = self.config.iter().find(|p| p.0.eq_ignore_ascii_case(n)) {
            return Some(&v.1);
        }
        CONFIG.iter().find(|p| p.name.eq_ignore_ascii_case(n)).map(|p| p.default)
    }
    pub fn set(&mut self, n: &str, v: &str) {
        let n = CONFIG.iter().find(|p| p.name.eq_ignore_ascii_case(n)).map_or(n, |p| p.name);
        self.config.retain(|p| !p.0.eq_ignore_ascii_case(n));
        self.config.push((n.into(), v.into()));
        self.dirty = true;
    }
    /// The diagram inside nested subsystems.
    pub fn system(&self, at: &[u32]) -> Option<&System> {
        at.iter().try_fold(&self.root, |s, i| s.blocks.get(i)?.sub.as_ref())
    }
    pub fn system_mut(&mut self, at: &[u32]) -> Option<&mut System> {
        at.iter().try_fold(&mut self.root, |s, i| s.blocks.get_mut(i)?.sub.as_mut())
    }
}

/// Recorded signals of one Scope.
#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// For each input port, its width and whether it changes only in jumps.
    pub ports: Vec<(usize, bool)>,
    /// One row of all inputs for each time.
    pub data: Vec<f64>,
}
/// What an output port carries, for display on its lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PortInfo {
    pub dims: String,
    pub kind: String,
    /// 0 when continuous, infinite when constant.
    pub step: f64,
    pub wide: bool,
}
/// Shared between a running simulation and whoever watches it.
#[derive(Default)]
pub struct Control {
    /// Hold the simulation where it is.
    pub pause: std::sync::atomic::AtomicBool,
    /// End the simulation at the next step.
    pub stop: std::sync::atomic::AtomicBool,
    pub running: std::sync::atomic::AtomicBool,
    /// What held the simulation, if a chart did.
    pub halted: std::sync::Mutex<String>,
    /// Steps to take although paused.
    pub steps: std::sync::atomic::AtomicU32,
    /// Models connected to a program in external mode, and whether it runs.
    pub links: std::sync::Mutex<BTreeMap<String, bool>>,
    /// Programs of the rapid accelerator that were started.
    pub runs: std::sync::atomic::AtomicU32,
    /// The present time, as bits of an f64.
    pub time: std::sync::atomic::AtomicU64,
    /// Refresh scopes and values during the simulation.
    pub live: std::sync::atomic::AtomicBool,
    /// Latest values of Display blocks, and active states of charts, by block path.
    pub values: std::sync::Mutex<(BTreeMap<String, Vec<f64>>, BTreeMap<String, Vec<String>>)>,
    /// Scopes to open although the simulation is still running.
    pub wanted: std::sync::Mutex<Vec<String>>,
    /// Signals of the models built last, by block path.
    pub ports: std::sync::Mutex<BTreeMap<String, Vec<PortInfo>>>,
}
/// Everything about models that a session holds.
#[derive(Clone, Default)]
pub struct Space {
    pub models: BTreeMap<String, Model>,
    pub current: String,
    /// Time and scope signals of each model's last run, by block path.
    pub traces: BTreeMap<String, (std::sync::Arc<Vec<f64>>, Trace)>,
    /// Final values for Display blocks, by block path.
    pub displays: BTreeMap<String, Vec<f64>>,
    /// Figures showing scopes, by block path.
    pub scopes: BTreeMap<String, u32>,
    /// Lets a front end follow and steer a simulation while it runs.
    pub control: std::sync::Arc<Control>,
    /// Set when a front end should redraw.
    pub dirty: bool,
    /// Number of the last change a front end sent.
    pub stamp: u64,
    /// A model or subsystem the user asked to see.
    pub show: Option<String>,
    /// What handles given to programs stand for.
    pub handles: Vec<String>,
    /// Functions that the model at work offers as blocks, and its time.
    servers: Vec<chart_atom::Shared>,
    /// Transitions made by programs that have no destination yet.
    loose: Vec<chart_object::Loose>,
    /// Why a chart asks to hold the simulation.
    halt: Option<String>,
    now: f64,
}

/// Call a Simulink Function block of the model at work.
pub fn serve(it: &mut crate::interp::Interp, name: &str, args: &[crate::value::Value]) -> Option<crate::value::R<Vec<crate::value::Value>>> {
    let s = it.sim.servers.iter().find(|s| s.try_borrow().is_ok_and(|s| s.name == name)).cloned()?;
    let t = it.sim.now;
    Some(chart_atom::Server::call(&s, it, t, args))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_is_consistent() {
        for s in LIBRARY {
            assert!(GROUPS.contains(&s.group), "{}", s.kind);
            assert_eq!(find_spec(&format!("simulink/x/{}", s.name)).unwrap().kind, s.kind);
            assert_eq!(LIBRARY.iter().filter(|q| q.kind == s.kind || q.name == s.name).count(), 1, "{}", s.kind);
            let b = Block::new(s);
            for p in s.params {
                assert!(p.open() || p.choices.is_empty() || p.choices.contains(&p.default), "{} {}", s.kind, p.name);
            }
            let (i, o) = b.ports();
            for k in 0..i {
                let (x, y) = b.in_at(k);
                assert!(x >= b.pos[0] && y >= b.pos[1] && x <= b.pos[2] && y <= b.pos[3], "{}", s.kind);
            }
            assert!(i + o > 0 || b.conns() != (0, 0) || ["EnablePort", "TriggerPort", "ResetPort", "ActionPort", "DataStoreMemory", "GotoTagVisibility", "FunctionCaller"].contains(&s.kind), "{}", s.kind);
        }
        for p in PRESETS {
            assert!(GROUPS.contains(&p.group) && spec(p.kind).is_some(), "{}", p.name);
            assert!(p.params.iter().all(|x| x.0 == "#" || param(p.kind, x.0).is_some_and(|q| q.open() || q.choices.is_empty() || q.choices.contains(&x.1))), "{}", p.name);
            assert_eq!(from_library(p.name).unwrap().name, p.name);
        }
        for (k, path, _) in SOURCES {
            assert_eq!(find_spec(path).map(|s| s.kind), Some(*k), "{path}");
        }
        assert_eq!(split_top("[1,2], u1 > f(a,b),'x,y'").len(), 3);
        assert_eq!((count("3"), count("[1 2]"), count("'a','b','c'")), (3, 2, 3));
        assert!(COMMON.iter().all(|k| spec(k).is_some()));
        assert_eq!(signature("function [a, b] = f(x,y, z) % c", "y"), (2, 2));
        assert_eq!(signature("function f", ""), (0, 0));
    }
}
