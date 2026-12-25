//! Block diagrams: the model a user edits, and the library blocks come from.
//! `engine` runs a model, `mdl` stores it as text, `commands` exposes both to programs.
pub mod commands;
pub mod engine;
pub mod mdl;

use crate::value::{err, R};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// One adjustable setting of a block.
pub struct Param {
    pub name: &'static str,
    pub default: &'static str,
    pub label: &'static str,
    /// Allowed values, when the setting is a choice.
    pub choices: &'static [&'static str],
}
/// A kind of block in the library.
pub struct Spec {
    pub kind: &'static str,
    /// Name shown in the library, and given to new blocks.
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub size: (f64, f64),
    pub params: &'static [Param],
}
const fn p(name: &'static str, default: &'static str, label: &'static str) -> Param {
    Param { name, default, label, choices: &[] }
}
const fn c(name: &'static str, default: &'static str, label: &'static str, choices: &'static [&'static str]) -> Param {
    Param { name, default, label, choices }
}
const fn s(group: &'static str, kind: &'static str, name: &'static str, size: (f64, f64), about: &'static str, params: &'static [Param]) -> Spec {
    Spec { kind, name, group, about, size, params }
}
const ONOFF: &[&str] = &["off", "on"];
const TS: Param = p("SampleTime", "-1", "Sample time (-1 to inherit)");

pub const GROUPS: [&str; 12] = ["Commonly Used", "Continuous", "Discontinuities", "Discrete", "Logic and Bit Operations", "Lookup Tables", "Math Operations", "Ports & Subsystems", "Signal Routing", "Sinks", "Sources", "User-Defined Functions"];
/// Kinds repeated in the first group.
pub const COMMON: [&str; 16] = ["Constant", "Gain", "Sum", "Product", "Integrator", "TransferFcn", "Scope", "Step", "Sin", "Mux", "Demux", "Switch", "Saturate", "UnitDelay", "SubSystem", "Outport"];

const CON: &str = "Continuous";
const DISC: &str = "Discontinuities";
const DIS: &str = "Discrete";
const LOG: &str = "Logic and Bit Operations";
const LUT: &str = "Lookup Tables";
const MAT: &str = "Math Operations";
const SUB: &str = "Ports & Subsystems";
const ROU: &str = "Signal Routing";
const SNK: &str = "Sinks";
const SRC: &str = "Sources";
const USR: &str = "User-Defined Functions";
const SQ: (f64, f64) = (30.0, 30.0);
const BOX: (f64, f64) = (60.0, 36.0);
const BAR: (f64, f64) = (5.0, 40.0);

pub static LIBRARY: &[Spec] = &[
    // Sources
    s(SRC, "Constant", "Constant", SQ, "Output a constant value.", &[p("Value", "1", "Constant value")]),
    s(SRC, "Step", "Step", SQ, "Output a step.", &[p("Time", "1", "Step time"), p("Before", "0", "Initial value"), p("After", "1", "Final value")]),
    s(SRC, "Ramp", "Ramp", SQ, "Output a steadily rising signal.", &[p("slope", "1", "Slope"), p("start", "0", "Start time"), p("InitialOutput", "0", "Initial output")]),
    s(SRC, "Sin", "Sine Wave", SQ, "Output Amplitude*sin(Frequency*t + Phase) + Bias.", &[p("Amplitude", "1", "Amplitude"), p("Bias", "0", "Bias"), p("Frequency", "1", "Frequency (rad/sec)"), p("Phase", "0", "Phase (rad)"), p("SampleTime", "0", "Sample time (0 for continuous)")]),
    s(SRC, "DiscretePulseGenerator", "Pulse Generator", SQ, "Output pulses at regular intervals.", &[p("Amplitude", "1", "Amplitude"), p("Period", "10", "Period (secs)"), p("PulseWidth", "5", "Pulse width (% of period)"), p("PhaseDelay", "0", "Phase delay (secs)")]),
    s(SRC, "SignalGenerator", "Signal Generator", SQ, "Output a sine, square, sawtooth or random wave.", &[c("WaveForm", "sine", "Wave form", &["sine", "square", "sawtooth", "random"]), p("Amplitude", "1", "Amplitude"), p("Frequency", "1", "Frequency"), c("Units", "Hertz", "Units", &["Hertz", "rad/sec"])]),
    s(SRC, "RepeatingSequence", "Repeating Sequence", SQ, "Repeat a piecewise linear signal.", &[p("rep_seq_t", "[0 2]", "Time values"), p("rep_seq_y", "[0 2]", "Output values")]),
    s(SRC, "ChirpSignal", "Chirp Signal", SQ, "Output a sine wave whose frequency rises linearly.", &[p("f1", "0.1", "Initial frequency (Hz)"), p("T", "100", "Target time (secs)"), p("f2", "1", "Frequency at target time (Hz)")]),
    s(SRC, "Clock", "Clock", SQ, "Output the simulation time.", &[]),
    s(SRC, "DigitalClock", "Digital Clock", BOX, "Output the time at a fixed rate.", &[p("SampleTime", "1", "Sample time")]),
    s(SRC, "RandomNumber", "Random Number", SQ, "Output normally distributed random numbers.", &[p("Mean", "0", "Mean"), p("Variance", "1", "Variance"), p("Seed", "0", "Seed"), p("SampleTime", "0.1", "Sample time")]),
    s(SRC, "UniformRandomNumber", "Uniform Random Number", SQ, "Output uniformly distributed random numbers.", &[p("Minimum", "-1", "Minimum"), p("Maximum", "1", "Maximum"), p("Seed", "0", "Seed"), p("SampleTime", "0.1", "Sample time")]),
    s(SRC, "FromWorkspace", "From Workspace", BOX, "Read a signal from a workspace variable: [time, values], or a structure with Time and Data.", &[p("VariableName", "simin", "Data"), c("OutputAfterFinalValue", "Extrapolation", "After the final value", &["Extrapolation", "Holding final value", "Setting to zero"])]),
    s(SRC, "Ground", "Ground", (20.0, 20.0), "Output zero.", &[]),
    s(SRC, "Inport", "In1", (30.0, 14.0), "Input of a subsystem or model.", &[p("Port", "1", "Port number")]),
    // Sinks
    s(SNK, "Scope", "Scope", (30.0, 32.0), "Plot signals against time. Double-click after a simulation.", &[p("NumInputPorts", "1", "Number of input ports"), c("OpenAtSimulationStart", "off", "Open when the simulation runs", ONOFF)]),
    s(SNK, "XYGraph", "XY Graph", (30.0, 38.0), "Plot the second input against the first.", &[]),
    s(SNK, "Display", "Display", (90.0, 30.0), "Show the last value of a signal.", &[]),
    s(SNK, "ToWorkspace", "To Workspace", BOX, "Store a signal in the simulation output.", &[p("VariableName", "simout", "Variable name"), c("SaveFormat", "Timeseries", "Save format", &["Timeseries", "Structure With Time", "Structure", "Array"])]),
    s(SNK, "Terminator", "Terminator", (20.0, 20.0), "End an unused signal.", &[]),
    s(SNK, "Stop", "Stop Simulation", (36.0, 36.0), "Stop when the input is not zero.", &[]),
    s(SNK, "Outport", "Out1", (30.0, 14.0), "Output of a subsystem or model.", &[p("Port", "1", "Port number"), c("OutputWhenDisabled", "held", "Output when disabled", &["held", "reset"]), p("InitialOutput", "0", "Initial output")]),
    // Continuous
    s(CON, "Integrator", "Integrator", (30.0, 32.0), "Integrate the input over time.", &[c("ExternalReset", "none", "External reset", &["none", "rising", "falling", "either", "level"]), c("InitialConditionSource", "internal", "Initial condition source", &["internal", "external"]), p("InitialCondition", "0", "Initial condition"), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("ShowStatePort", "off", "Show state port", ONOFF)]),
    s(CON, "Derivative", "Derivative", (30.0, 30.0), "Differentiate the input over time.", &[]),
    s(CON, "TransferFcn", "Transfer Fcn", BOX, "Linear system given by polynomials in s.", &[p("Numerator", "[1]", "Numerator coefficients"), p("Denominator", "[1 1]", "Denominator coefficients")]),
    s(CON, "StateSpace", "State-Space", BOX, "x' = Ax + Bu,  y = Cx + Du.", &[p("A", "1", "A"), p("B", "1", "B"), p("C", "1", "C"), p("D", "1", "D"), p("InitialCondition", "0", "Initial conditions")]),
    s(CON, "ZeroPole", "Zero-Pole", BOX, "Linear system given by zeros, poles and gain.", &[p("Zeros", "[1]", "Zeros"), p("Poles", "[0 -1]", "Poles"), p("Gain", "1", "Gain")]),
    s(CON, "PIDController", "PID Controller", (38.0, 36.0), "P + I/s + D*N*s/(s + N).", &[p("P", "1", "Proportional (P)"), p("I", "1", "Integral (I)"), p("D", "0", "Derivative (D)"), p("N", "100", "Filter coefficient (N)"), p("InitialConditionForIntegrator", "0", "Integrator initial condition"), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("AntiWindupMode", "none", "Anti-windup method", &["none", "clamping"])]),
    s(CON, "TransportDelay", "Transport Delay", SQ, "Delay the input by a fixed time.", &[p("DelayTime", "1", "Time delay"), p("InitialOutput", "0", "Initial output")]),
    // Discrete
    s(DIS, "UnitDelay", "Unit Delay", (35.0, 34.0), "Hold and delay by one sample.", &[p("InitialCondition", "0", "Initial condition"), TS]),
    s(DIS, "Delay", "Delay", (35.0, 34.0), "Delay by a number of samples.", &[p("DelayLength", "2", "Delay length"), p("InitialCondition", "0", "Initial condition"), TS]),
    s(DIS, "Memory", "Memory", SQ, "Output the input from the previous step.", &[p("InitialCondition", "0", "Initial condition")]),
    s(DIS, "ZeroOrderHold", "Zero-Order Hold", (35.0, 31.0), "Sample the input and hold it.", &[p("SampleTime", "1", "Sample time")]),
    s(DIS, "DiscreteTransferFcn", "Discrete Transfer Fcn", BOX, "Linear system given by polynomials in z.", &[p("Numerator", "[1]", "Numerator coefficients"), p("Denominator", "[1 0.5]", "Denominator coefficients"), TS]),
    s(DIS, "DiscreteStateSpace", "Discrete State-Space", BOX, "x[n+1] = Ax + Bu,  y = Cx + Du.", &[p("A", "1", "A"), p("B", "1", "B"), p("C", "1", "C"), p("D", "1", "D"), p("InitialCondition", "0", "Initial conditions"), TS]),
    s(DIS, "DiscreteIntegrator", "Discrete-Time Integrator", (40.0, 36.0), "Accumulate or integrate a sampled signal.", &[c("IntegratorMethod", "Integration: Forward Euler", "Integrator method", &["Integration: Forward Euler", "Integration: Backward Euler", "Integration: Trapezoidal", "Accumulation: Forward Euler"]), p("gainval", "1.0", "Gain value"), p("InitialCondition", "0", "Initial condition"), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), p("SampleTime", "1", "Sample time (-1 to inherit)")]),
    s(DIS, "DiscreteDerivative", "Discrete Derivative", BOX, "K*(u[n] - u[n-1])/Ts.", &[p("gainval", "1.0", "Gain value"), TS]),
    // Math
    s(MAT, "Sum", "Sum", (20.0, 20.0), "Add or subtract inputs.", &[p("Inputs", "|++", "List of signs"), c("IconShape", "round", "Icon shape", &["round", "rectangular"])]),
    s(MAT, "Gain", "Gain", SQ, "Multiply by a constant.", &[p("Gain", "1", "Gain"), c("Multiplication", "Element-wise(K.*u)", "Multiplication", &["Element-wise(K.*u)", "Matrix(K*u)"])]),
    s(MAT, "Product", "Product", SQ, "Multiply or divide inputs.", &[p("Inputs", "2", "Number of inputs, or list such as */")]),
    s(MAT, "Abs", "Abs", SQ, "Absolute value.", &[]),
    s(MAT, "Signum", "Sign", SQ, "Sign of the input.", &[]),
    s(MAT, "Bias", "Bias", SQ, "Add a constant.", &[p("Bias", "0.0", "Bias")]),
    s(MAT, "Math", "Math Function", (30.0, 32.0), "Exponential, logarithm, power and others.", &[c("Operator", "exp", "Function", &["exp", "log", "10^u", "log10", "square", "reciprocal", "pow", "hypot", "rem", "mod"])]),
    s(MAT, "Sqrt", "Sqrt", (30.0, 32.0), "Square root.", &[]),
    s(MAT, "Trigonometry", "Trigonometric Function", (30.0, 32.0), "Sine, cosine and others.", &[c("Operator", "sin", "Function", &["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh"])]),
    s(MAT, "MinMax", "MinMax", (35.0, 32.0), "Smallest or largest input.", &[c("Function", "min", "Function", &["min", "max"]), p("Inputs", "1", "Number of input ports")]),
    s(MAT, "Rounding", "Rounding Function", (30.0, 32.0), "Round the input.", &[c("Operator", "floor", "Function", &["floor", "ceil", "round", "fix"])]),
    s(MAT, "DotProduct", "Dot Product", SQ, "Dot product of two vectors.", &[]),
    s(MAT, "SumOfElements", "Sum of Elements", SQ, "Add the elements of a vector.", &[]),
    // Logic
    s(LOG, "RelationalOperator", "Relational Operator", (30.0, 31.0), "Compare two inputs.", &[c("Operator", "<=", "Relational operator", &["==", "~=", "<", "<=", ">=", ">"])]),
    s(LOG, "Logic", "Logical Operator", (30.0, 31.0), "Combine inputs as true or false.", &[c("Operator", "AND", "Operator", &["AND", "OR", "NAND", "NOR", "XOR", "NOT"]), p("Inputs", "2", "Number of input ports")]),
    s(LOG, "CompareToConstant", "Compare To Constant", (40.0, 31.0), "Compare the input with a constant.", &[c("relop", "<=", "Operator", &["==", "~=", "<", "<=", ">=", ">"]), p("const", "3.0", "Constant value")]),
    s(LOG, "CompareToZero", "Compare To Zero", (40.0, 31.0), "Compare the input with zero.", &[c("relop", "<=", "Operator", &["==", "~=", "<", "<=", ">=", ">"])]),
    // Discontinuities
    s(DISC, "Saturate", "Saturation", SQ, "Limit the range of a signal.", &[p("UpperLimit", "0.5", "Upper limit"), p("LowerLimit", "-0.5", "Lower limit")]),
    s(DISC, "DeadZone", "Dead Zone", SQ, "Output zero inside a range.", &[p("LowerValue", "-0.5", "Start of dead zone"), p("UpperValue", "0.5", "End of dead zone")]),
    s(DISC, "Relay", "Relay", SQ, "Switch between two outputs with hysteresis.", &[p("OnSwitchValue", "eps", "Switch on point"), p("OffSwitchValue", "eps", "Switch off point"), p("OnOutputValue", "1", "Output when on"), p("OffOutputValue", "0", "Output when off")]),
    s(DISC, "Quantizer", "Quantizer", SQ, "Round to multiples of an interval.", &[p("QuantizationInterval", "0.5", "Quantization interval")]),
    s(DISC, "RateLimiter", "Rate Limiter", SQ, "Limit how fast a signal changes.", &[p("RisingSlewLimit", "1", "Rising slew rate"), p("FallingSlewLimit", "-1", "Falling slew rate")]),
    s(DISC, "Backlash", "Backlash", SQ, "Play in a mechanism.", &[p("BacklashWidth", "1", "Deadband width"), p("InitialOutput", "0", "Initial output")]),
    s(DISC, "Coulomb", "Coulomb & Viscous Friction", SQ, "sign(x)*(Gain*abs(x) + Offset).", &[p("offset", "1", "Coulomb friction value (Offset)"), p("gain", "1", "Coefficient of viscous friction (Gain)")]),
    // Lookup
    s(LUT, "Lookup_n-D", "1-D Lookup Table", (35.0, 34.0), "Interpolate in a table.", &[c("NumberOfTableDimensions", "1", "Number of table dimensions", &["1", "2"]), p("Table", "tanh([-5:5])", "Table data"), p("BreakpointsForDimension1", "[-5:5]", "Breakpoints 1"), p("BreakpointsForDimension2", "[1:3]", "Breakpoints 2"), c("ExtrapMethod", "Linear", "Outside the table", &["Linear", "Clip"])]),
    // Routing
    s(ROU, "Mux", "Mux", BAR, "Join signals into a vector.", &[p("Inputs", "2", "Number of inputs")]),
    s(ROU, "Demux", "Demux", BAR, "Split a vector.", &[p("Outputs", "2", "Number of outputs")]),
    s(ROU, "Switch", "Switch", (35.0, 45.0), "Pass input 1 or 3 depending on input 2.", &[c("Criteria", "u2 >= Threshold", "Pass first input when", &["u2 >= Threshold", "u2 > Threshold", "u2 ~= 0"]), p("Threshold", "0", "Threshold")]),
    s(ROU, "MultiPortSwitch", "Multiport Switch", (35.0, 55.0), "Pass the input chosen by the first one.", &[p("Inputs", "3", "Number of data ports")]),
    s(ROU, "Goto", "Goto", (40.0, 24.0), "Send a signal to From blocks with the same tag.", &[p("GotoTag", "A", "Goto tag"), c("TagVisibility", "local", "Tag visibility", &["local", "global"])]),
    s(ROU, "From", "From", (40.0, 24.0), "Receive the signal of a Goto block.", &[p("GotoTag", "A", "Goto tag")]),
    s(ROU, "Selector", "Selector", (40.0, 34.0), "Pick elements of a vector.", &[p("Indices", "[1 3]", "Index")]),
    // Subsystems
    s(SUB, "SubSystem", "Subsystem", (100.0, 42.0), "A diagram inside a block. Double-click to open.", &[]),
    s(SUB, "EnablePort", "Enable", (20.0, 20.0), "Run the subsystem only while a signal is positive.", &[c("StatesWhenEnabling", "held", "States when enabling", &["held", "reset"])]),
    s(SUB, "TriggerPort", "Trigger", (20.0, 20.0), "Run the subsystem when a signal crosses zero.", &[c("TriggerType", "rising", "Trigger type", &["rising", "falling", "either"])]),
    // User
    s(USR, "Fcn", "Fcn", BOX, "Expression of the input vector u.", &[p("Expr", "sin(u(1)*exp(2.3*(-u(2))))", "Expression")]),
    s(USR, "MATLABFunction", "MATLAB Function", (80.0, 50.0), "A function written in the MATLAB language.", &[p("Script", "function y = fcn(u)\ny = u;\nend", "Function")]),
    s(USR, "MATLABFcn", "Interpreted MATLAB Function", (60.0, 36.0), "Call a function or expression of u.", &[p("MATLABFcn", "sin", "Function")]),
];

pub fn spec(kind: &str) -> Option<&'static Spec> {
    LIBRARY.iter().find(|s| s.kind == kind)
}
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// Find a library block from a path such as `simulink/Sources/Sine Wave`.
pub fn find_spec(path: &str) -> Option<&'static Spec> {
    let n = plain(path.rsplit('/').next()?);
    let n = match n.as_str() {
        "inport" => "in1",
        "outport" => "out1",
        "saturate" => "saturation",
        "atomicsubsystem" | "enabledsubsystem" | "triggeredsubsystem" => "subsystem",
        "add" | "subtract" => "sum",
        "divide" => "product",
        "lookuptable" => "1dlookuptable",
        n => n,
    }
    .to_string();
    LIBRARY.iter().find(|s| plain(s.name) == n || plain(s.kind) == n)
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
    pub sub: Option<System>,
}
impl Block {
    pub fn new(spec: &Spec) -> Block {
        let mut b = Block { name: spec.name.into(), kind: spec.kind.into(), params: vec![], pos: [0.0, 0.0, spec.size.0, spec.size.1], flip: false, sub: None };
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
        spec(&self.kind).and_then(|s| s.params.iter().find(|p| p.name.eq_ignore_ascii_case(n))).map_or("", |p| p.default)
    }
    pub fn set(&mut self, n: &str, v: &str) {
        let known = spec(&self.kind).and_then(|s| s.params.iter().find(|p| p.name.eq_ignore_ascii_case(n)));
        let n = known.map_or(n, |p| p.name);
        self.params.retain(|p| !p.0.eq_ignore_ascii_case(n));
        if known.is_none_or(|p| p.default != v) {
            self.params.push((n.into(), v.into()));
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
        let n = |k: &str| self.get(k).trim().parse::<usize>().unwrap_or(2).clamp(1, 100);
        match self.kind.as_str() {
            "Constant" | "Step" | "Ramp" | "Sin" | "DiscretePulseGenerator" | "SignalGenerator" | "RepeatingSequence" | "ChirpSignal" | "Clock" | "DigitalClock" | "RandomNumber" | "UniformRandomNumber" | "FromWorkspace" | "Ground" | "Inport" | "From" => (0, 1),
            "Scope" => (n("NumInputPorts"), 0),
            "XYGraph" => (2, 0),
            "Display" | "ToWorkspace" | "Terminator" | "Stop" | "Outport" | "Goto" => (1, 0),
            "Integrator" => (1 + (self.get("ExternalReset") != "none") as usize + (self.get("InitialConditionSource") == "external") as usize, 1 + self.on("ShowStatePort") as usize),
            "Sum" | "Product" => (self.signs().len(), 1),
            "Math" => (if ["pow", "hypot", "rem", "mod"].contains(&self.get("Operator")) { 2 } else { 1 }, 1),
            "Trigonometry" => (if self.get("Operator") == "atan2" { 2 } else { 1 }, 1),
            "MinMax" => (n("Inputs"), 1),
            "Logic" => (if self.get("Operator") == "NOT" { 1 } else { n("Inputs") }, 1),
            "RelationalOperator" | "DotProduct" => (2, 1),
            "Lookup_n-D" => (if self.get("NumberOfTableDimensions") == "2" { 2 } else { 1 }, 1),
            "Mux" => (n("Inputs"), 1),
            "Demux" => (1, n("Outputs")),
            "Switch" => (3, 1),
            "MultiPortSwitch" => (1 + n("Inputs"), 1),
            "SubSystem" => self.sub.as_ref().map_or((0, 0), |s| (s.count("Inport"), s.count("Outport"))),
            "EnablePort" | "TriggerPort" => (0, 0),
            "MATLABFunction" => signature(self.get("Script")),
            _ => (1, 1),
        }
    }
    /// Control inputs of a subsystem, after its signal inputs: enable, trigger.
    pub fn controls(&self) -> Vec<&'static str> {
        let Some(s) = &self.sub else { return vec![] };
        [("EnablePort", "Enable"), ("TriggerPort", "Trigger")].into_iter().filter(|k| s.count(k.0) > 0).map(|k| k.1).collect()
    }
    pub fn inputs(&self) -> usize {
        self.ports().0 + self.controls().len()
    }
    /// Where a line meets input `i`; control inputs are on top.
    pub fn in_at(&self, i: usize) -> (f64, f64) {
        let [l, t, r, b] = self.pos;
        let n = self.ports().0;
        if i >= n {
            let m = self.controls().len() as f64;
            return (l + (r - l) * (i - n + 1) as f64 / (m + 1.0), t);
        }
        if self.kind == "Sum" && self.get("IconShape") == "round" {
            // A leading | leaves the top of the circle free.
            let (cx, cy, rad) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0);
            let slots: Vec<usize> = self.get("Inputs").chars().filter(|c| "+-|".contains(*c)).enumerate().filter(|(_, c)| *c != '|').map(|(k, _)| k).collect();
            let total = self.get("Inputs").chars().filter(|c| "+-|".contains(*c)).count().max(n);
            let k = slots.get(i).copied().unwrap_or(i);
            // From the top through the back to the bottom.
            let a = std::f64::consts::PI * if total > 1 { k as f64 / (total - 1) as f64 } else { 0.5 };
            let dx = -rad * a.sin();
            return (cx + if self.flip { -dx } else { dx }, cy - rad * a.cos());
        }
        (if self.flip { r } else { l }, t + (b - t) * (2 * i + 1) as f64 / (2 * n) as f64)
    }
    pub fn out_at(&self, i: usize) -> (f64, f64) {
        let [l, t, r, b] = self.pos;
        let n = self.ports().1;
        if self.kind == "Integrator" && i == 1 {
            return ((l + r) / 2.0, b);
        }
        let n = if self.kind == "Integrator" { 1 } else { n.max(1) };
        (if self.flip { l } else { r }, t + (b - t) * (2 * i + 1) as f64 / (2 * n) as f64)
    }
}
/// Counts of inputs and outputs in the first line of a function.
fn signature(s: &str) -> (usize, usize) {
    let Some(l) = s.lines().map(str::trim).find(|l| l.starts_with("function")) else { return (1, 1) };
    let l = l["function".len()..].split('%').next().unwrap_or("");
    let (out, rest) = l.split_once('=').unwrap_or(("", l));
    let names = |s: &str| s.split([',', ' ', '[', ']', '(', ')']).filter(|x| !x.is_empty()).count();
    let args = rest.split_once('(').map_or("", |x| x.1);
    (names(args), names(out))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    /// Block and output number.
    pub from: (u32, usize),
    /// Block and input number.
    pub to: (u32, usize),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub blocks: BTreeMap<u32, Block>,
    pub lines: Vec<Line>,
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
        if b.kind == "Inport" || b.kind == "Outport" {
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
        self.lines.push(l);
        Ok(())
    }
    /// Drop lines whose ports no longer exist.
    pub fn tidy(&mut self) {
        let b = &self.blocks;
        self.lines.retain(|l| b.get(&l.from.0).is_some_and(|x| l.from.1 < x.ports().1) && b.get(&l.to.0).is_some_and(|x| l.to.1 < x.inputs()));
    }
    /// Blocks of one kind ordered by port number.
    pub fn numbered(&self, kind: &str) -> Vec<u32> {
        let mut v: Vec<(usize, u32)> = self.blocks.iter().filter(|b| b.1.kind == kind).map(|(i, b)| (b.get("Port").parse().unwrap_or(usize::MAX), *i)).collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    }
    /// Place blocks in columns that follow the signals from left to right.
    pub fn arrange(&mut self) {
        let ids: Vec<u32> = self.blocks.keys().copied().collect();
        let next = |i: u32| self.lines.iter().filter(move |l| l.from.0 == i).map(|l| l.to.0);
        // Lines that close a loop do not count; find them by walking from the sources.
        let (mut state, mut order) = (BTreeMap::new(), vec![]);
        let mut back = vec![];
        let mut starts = ids.clone();
        starts.sort_by_key(|i| self.lines.iter().any(|l| l.to.0 == *i));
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
        let ahead: Vec<Line> = self.lines.iter().filter(|l| l.from.0 != l.to.0 && !back.contains(&(l.from.0, l.to.0))).copied().collect();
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
                    let y: Vec<f64> = ahead.iter().filter(|l| l.to.0 == *i).map(|l| self.blocks[&l.from.0].out_at(l.from.1).1 - (b.in_at(l.to.1).1 - b.pos[1])).collect();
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
                (true, true) => s.lines.push(l),
                (false, false) => outer.push(l),
                (into, _) => {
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
        for i in &ids {
            self.blocks.remove(i);
        }
        let h = 20.0 * ins.len().max(outs.len()).max(2) as f64;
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
        Some(id)
    }
}
/// Names compare with line breaks and spaces treated alike.
fn plain_name(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub const CONFIG: &[Param] = &[
    p("StartTime", "0.0", "Start time"),
    p("StopTime", "10.0", "Stop time"),
    c("Solver", "ode45", "Solver", &["ode45", "ode23", "ode23s", "ode15s", "VariableStepDiscrete", "ode1", "ode2", "ode3", "ode4", "FixedStepDiscrete"]),
    p("FixedStep", "auto", "Fixed step size"),
    p("MaxStep", "auto", "Max step size"),
    p("InitialStep", "auto", "Initial step size"),
    p("RelTol", "1e-3", "Relative tolerance"),
    p("AbsTol", "auto", "Absolute tolerance"),
    c("ZeroCrossControl", "on", "Zero-crossing detection", &["on", "off"]),
    c("AlgebraicLoopMsg", "warning", "Algebraic loops", &["none", "warning", "error"]),
    c("UnconnectedInputMsg", "warning", "Unconnected inputs", &["none", "warning", "error"]),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub name: String,
    pub path: Option<PathBuf>,
    pub root: System,
    pub config: Vec<(String, String)>,
    pub dirty: bool,
}
impl Model {
    pub fn new(name: &str) -> Model {
        Model { name: name.into(), path: None, root: System::default(), config: vec![], dirty: false }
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
    /// Set when a front end should redraw.
    pub dirty: bool,
    /// Number of the last change a front end sent.
    pub stamp: u64,
    /// A model or subsystem the user asked to see.
    pub show: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_is_consistent() {
        for s in LIBRARY {
            assert!(GROUPS.contains(&s.group), "{}", s.kind);
            assert_eq!(find_spec(&format!("simulink/x/{}", s.name)).unwrap().kind, s.kind);
            let b = Block::new(s);
            for p in s.params {
                assert!(p.choices.is_empty() || p.choices.contains(&p.default), "{} {}", s.kind, p.name);
            }
            let (i, o) = b.ports();
            for k in 0..i {
                let (x, y) = b.in_at(k);
                assert!(x >= b.pos[0] && y >= b.pos[1] && x <= b.pos[2] && y <= b.pos[3], "{}", s.kind);
            }
            assert!(i + o > 0 || ["EnablePort", "TriggerPort"].contains(&s.kind));
        }
        assert!(COMMON.iter().all(|k| spec(k).is_some()));
        assert_eq!(signature("function [a, b] = f(x,y, z) % c"), (3, 2));
        assert_eq!(signature("function f"), (0, 0));
    }
}
