//! The block library: kinds of blocks, their settings, and variants offered under other names.

/// Settings every block has.
pub const EVERY: &[Param] = &[
    c("Commented", "off", "Leave out of the simulation", &["off", "on", "through"]),
    c("ShowName", "on", "Show the name", ONOFF),
    c("HideAutomaticName", "off", "Hide a name that was not chosen", ONOFF),
    p("Description", "", "Description"),
    p("Tag", "", "Tag"),
    p("Priority", "", "Priority"),
    p("BackgroundColor", "white", "Background color"),
    p("ForegroundColor", "black", "Foreground color"),
    p("VariantControl", "", "Condition for a variant subsystem"),
    c("OutDataTypeStr", "", "Output data type", CLASSES),
    c("RndMeth", "Floor", "Integer rounding mode", &["Floor", "Ceiling", "Convergent", "Nearest", "Round", "Simplest", "Zero"]),
    c("SaturateOnIntegerOverflow", "off", "Saturate on integer overflow", ONOFF),
    p("OpenFcn", "", "Code to run when the block is opened"),
];
/// One adjustable setting of a block.
pub struct Param {
    pub name: &'static str,
    pub default: &'static str,
    pub label: &'static str,
    /// Allowed values, when the setting is a choice.
    pub choices: &'static [&'static str],
}
impl Param {
    /// The choices are only suggestions: a data type may be any expression.
    pub fn open(&self) -> bool {
        self.name == "OutDataTypeStr"
    }
}
/// A kind of block in the library.
#[derive(Clone, Copy)]
pub struct Spec {
    pub kind: &'static str,
    /// Name shown in the library, and given to new blocks.
    pub name: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub size: (f64, f64),
    pub params: &'static [Param],
}
pub(super) const fn p(name: &'static str, default: &'static str, label: &'static str) -> Param {
    Param { name, default, label, choices: &[] }
}
pub(super) const fn c(name: &'static str, default: &'static str, label: &'static str, choices: &'static [&'static str]) -> Param {
    Param { name, default, label, choices }
}
pub(super) const fn s(group: &'static str, kind: &'static str, name: &'static str, size: (f64, f64), about: &'static str, params: &'static [Param]) -> Spec {
    Spec { kind, name, group, about, size, params }
}
pub(super) const ONOFF: &[&str] = &["off", "on"];
const RELOPS: &[&str] = &["==", "~=", "<", "<=", ">=", ">"];
const CLASSES: &[&str] = &["Inherit: Inherit via internal rule", "Inherit: Same as input", "Inherit: Inherit via back propagation", "double", "single", "int8", "uint8", "int16", "uint16", "int32", "uint32", "boolean", "fixdt(1,16)", "fixdt(1,16,0)", "fixdt(1,16,2^0,0)"];
const EDGES: &[&str] = &["None", "Rising", "Falling", "Either", "Level"];
const AFTER: &[&str] = &["Linear extrapolation", "Hold last value", "Ground value"];
const LOOK: &[&str] = &["Interpolation-Extrapolation", "Interpolation-Use End Values", "Use Input Nearest", "Use Input Below", "Use Input Above"];
const TSA: Param = p("tsamp", "-1", "Sample time (-1 to inherit)");
const VINIT: Param = p("vinit", "0.0", "Initial condition");
const ENABLED: Param = c("enabled", "on", "Enable assertion", ONOFF);
const HALT: Param = c("stopWhenAssertionFail", "on", "Stop the simulation when the check fails", ONOFF);
const EXPORT: Param = c("export", "off", "Output the result of the check", ONOFF);
const TS0: Param = p("SampleTime", "0", "Sample time (0 for continuous)");
pub(super) const TS: Param = p("SampleTime", "-1", "Sample time (-1 to inherit)");

const OWN_GROUPS: &[&str] = &["Commonly Used", "Continuous", "Discontinuities", "Discrete", "Logic and Bit Operations", "Lookup Tables", "Math Operations", "Model Verification", "Ports & Subsystems", "Signal Attributes", "Signal Routing", "Sinks", "Sources", "User-Defined Functions", CTL, DSP, COM, super::vision::GROUP, FLP];
pub const GROUPS: &[&str] = &both::<&str, { OWN_GROUPS.len() + ADDED_GROUPS.len() }>(OWN_GROUPS, ADDED_GROUPS);
const AERO_GROUPS: &[&str] = &both::<&str, { super::aero::GROUPS.len() + super::radar::GROUPS.len() }>(super::aero::GROUPS, super::radar::GROUPS);
const ADDED_GROUPS: &[&str] = &both::<&str, { AERO_GROUPS.len() + super::phys::list::GROUPS.len() }>(AERO_GROUPS, &super::phys::list::GROUPS);
const CTL: &str = "Control System";
const DSP: &str = "Signal Processing";
const COM: &str = "Communications";
const FLP: &str = "Flip-Flops";
const GRAY: &[&str] = &["Gray", "Binary"];
const BITS: &[&str] = &["Integer", "Bit"];
const WIN: Param = p("WindowLength", "4", "Window length");
const RUN: Param = c("run", "off", "Running: over all samples so far", ONOFF);
pub(super) const OPEN: Param = c("OpenAtSimulationStart", "on", "Show a figure at the end of the simulation", ONOFF);
/// Kinds repeated in the first group.
pub const COMMON: [&str; 16] = ["Constant", "Gain", "Sum", "Product", "Integrator", "TransferFcn", "Scope", "Step", "Sin", "Mux", "Demux", "Switch", "Saturate", "UnitDelay", "SubSystem", "Outport"];

const CON: &str = "Continuous";
const DISC: &str = "Discontinuities";
const DIS: &str = "Discrete";
const LOG: &str = "Logic and Bit Operations";
const LUT: &str = "Lookup Tables";
const MAT: &str = "Math Operations";
const VER: &str = "Model Verification";
const ATT: &str = "Signal Attributes";
const SUB: &str = "Ports & Subsystems";
const ROU: &str = "Signal Routing";
const SNK: &str = "Sinks";
const SRC: &str = "Sources";
const USR: &str = "User-Defined Functions";
const SQ: (f64, f64) = (30.0, 30.0);
const BOX: (f64, f64) = (60.0, 36.0);
const BAR: (f64, f64) = (5.0, 40.0);

/// Two lists as one.
const fn both<T: Copy, const N: usize>(a: &[T], b: &[T]) -> [T; N] {
    let mut o = [a[0]; N];
    let mut i = 0;
    while i < N {
        o[i] = if i < a.len() { a[i] } else { b[i - a.len()] };
        i += 1;
    }
    o
}
/// All blocks, those of physical networks last.
pub const LIBRARY: &[Spec] = &both::<Spec, { OWN.len() + ADDED_BLOCKS.len() }>(OWN, ADDED_BLOCKS);
const AERO_BLOCKS: &[Spec] = &both::<Spec, { super::aero::SPECS.len() + super::radar::SPECS.len() }>(&super::aero::SPECS, &super::radar::SPECS);
const ADDED_BLOCKS: &[Spec] = &both::<Spec, { AERO_BLOCKS.len() + super::phys::list::SPECS.len() }>(AERO_BLOCKS, super::phys::list::SPECS);
const OWN: &[Spec] = &both::<Spec, { SIGNAL_BLOCKS.len() + super::vision::SPECS.len() }>(SIGNAL_BLOCKS, super::vision::SPECS);
const SIGNAL_BLOCKS: &[Spec] = &[
    // Sources
    s(SRC, "Constant", "Constant", SQ, "Output a constant value.", &[p("Value", "1", "Constant value"), c("VectorParams1D", "on", "Interpret vector parameters as 1-D", ONOFF), p("SampleTime", "inf", "Sample time")]),
    s(SRC, "Step", "Step", SQ, "Output a step.", &[p("Time", "1", "Step time"), p("Before", "0", "Initial value"), p("After", "1", "Final value"), TS0]),
    s(SRC, "Ramp", "Ramp", SQ, "Output a steadily rising signal.", &[p("slope", "1", "Slope"), p("start", "0", "Start time"), p("InitialOutput", "0", "Initial output")]),
    s(SRC, "Sin", "Sine Wave", SQ, "Output Amplitude*sin(Frequency*t + Phase) + Bias.", &[c("TimeSource", "Use simulation time", "Time (t)", &["Use simulation time", "Use external signal"]), p("Amplitude", "1", "Amplitude"), p("Bias", "0", "Bias"), p("Frequency", "1", "Frequency (rad/sec)"), p("Phase", "0", "Phase (rad)"), p("SampleTime", "0", "Sample time (0 for continuous)")]),
    s(SRC, "DiscretePulseGenerator", "Pulse Generator", SQ, "Output pulses at regular intervals.", &[c("PulseType", "Time based", "Pulse type", &["Time based", "Sample based"]), p("Amplitude", "1", "Amplitude"), p("Period", "10", "Period (secs or samples)"), p("PulseWidth", "5", "Pulse width (% of period or samples)"), p("PhaseDelay", "0", "Phase delay (secs or samples)"), p("SampleTime", "1", "Sample time (sample based)")]),
    s(SRC, "SignalGenerator", "Signal Generator", SQ, "Output a sine, square, sawtooth or random wave.", &[c("WaveForm", "sine", "Wave form", &["sine", "square", "sawtooth", "random"]), p("Amplitude", "1", "Amplitude"), p("Frequency", "1", "Frequency"), c("Units", "Hertz", "Units", &["Hertz", "rad/sec"]), TS0]),
    s(SRC, "RepeatingSequence", "Repeating Sequence", SQ, "Repeat a piecewise linear signal.", &[p("rep_seq_t", "[0 2]", "Time values"), p("rep_seq_y", "[0 2]", "Output values")]),
    s(SRC, "RepeatingSequenceInterpolated", "Repeating Sequence Interpolated", SQ, "Repeat a sampled signal, interpolating between its points.", &[p("OutValues", "[3 1 4 2 1]", "Vector of output values"), p("TimeValues", "[0 0.1 0.5 0.6 1]", "Vector of time values"), c("LookUpMeth", "Interpolation-Use End Values", "Lookup method", LOOK), p("tsamp", "0.01", "Sample time")]),
    s(SRC, "RepeatingSequenceStair", "Repeating Sequence Stair", SQ, "Repeat a list of values, one for each sample.", &[p("OutValues", "[3 1 4 2 1]", "Vector of output values"), TSA]),
    s(SRC, "ChirpSignal", "Chirp Signal", SQ, "Output a sine wave whose frequency rises linearly.", &[p("f1", "0.1", "Initial frequency (Hz)"), p("T", "100", "Target time (secs)"), p("f2", "1", "Frequency at target time (Hz)")]),
    s(SRC, "Clock", "Clock", SQ, "Output the simulation time.", &[]),
    s(SRC, "DigitalClock", "Digital Clock", BOX, "Output the time at a fixed rate.", &[p("SampleTime", "1", "Sample time")]),
    s(SRC, "RandomNumber", "Random Number", SQ, "Output normally distributed random numbers.", &[p("Mean", "0", "Mean"), p("Variance", "1", "Variance"), p("Seed", "0", "Seed"), p("SampleTime", "0.1", "Sample time")]),
    s(SRC, "UniformRandomNumber", "Uniform Random Number", SQ, "Output uniformly distributed random numbers.", &[p("Minimum", "-1", "Minimum"), p("Maximum", "1", "Maximum"), p("Seed", "0", "Seed"), p("SampleTime", "0.1", "Sample time")]),
    s(SRC, "BandLimitedNoise", "Band-Limited White Noise", SQ, "White noise for continuous systems: random numbers whose variance is Cov/Ts.", &[p("Cov", "[0.1]", "Noise power"), p("Ts", "0.1", "Sample time"), p("seed", "[23341]", "Seed")]),
    s(SRC, "CounterFreeRunning", "Counter Free-Running", (40.0, 30.0), "Count samples and start again at zero after 2^bits - 1.", &[p("NumBits", "16", "Number of bits"), TSA]),
    s(SRC, "CounterLimited", "Counter Limited", (40.0, 30.0), "Count samples and start again at zero after the upper limit.", &[p("uplimit", "7", "Upper limit"), TSA]),
    s(SRC, "SignalBuilder", "Signal Builder", BOX, "Piecewise linear signals, each given as [times; values].", &[p("Signals", "{[0 1 1 2 2 10; 0 0 1 1 0 0]}", "Cell array with one [times; values] for each output"), p("NumOutputs", "1", "Number of outputs")]),
    s(SRC, "FromFile", "From File", BOX, "Read a signal from a MAT-file.", &[p("FileName", "untitled.mat", "File name"), c("ExtrapolationAfterLastDataPoint", "Linear extrapolation", "After the last data point", AFTER), TS0]),
    s(SRC, "FromSpreadsheet", "From Spreadsheet", BOX, "Read signals from a text file or worksheet whose first column is time.", &[p("FileName", "untitled.csv", "File name"), p("SheetName", "Sheet1", "Sheet name"), c("ExtrapolationAfterLastDataPoint", "Hold last value", "After the last data point", AFTER), TS0]),
    s(SRC, "FromWorkspace", "From Workspace", BOX, "Read a signal from a workspace variable: [time, values], or a structure with Time and Data.", &[p("VariableName", "simin", "Data"), c("OutputAfterFinalValue", "Extrapolation", "After the final value", &["Extrapolation", "Holding final value", "Setting to zero"]), TS0]),
    s(SRC, "Ground", "Ground", (20.0, 20.0), "Output zero.", &[]),
    s(SRC, "Inport", "In1", (30.0, 14.0), "Input of a subsystem or model.", &[p("Port", "1", "Port number"), p("PortDimensions", "-1", "Port dimensions (-1 to inherit)"), c("OutDataTypeStr", "Inherit: auto", "Data type", &["Inherit: auto", "double", "single", "int8", "uint8", "int16", "uint16", "int32", "uint32", "boolean"])]),
    // Sinks
    s(SNK, "Scope", "Scope", (30.0, 32.0), "Plot signals against time. Double-click after a simulation.", &[p("NumInputPorts", "1", "Number of input ports"), c("OpenAtSimulationStart", "off", "Open when the simulation runs", ONOFF), p("TimeSpan", "auto", "Time span (s), or auto for the whole run"), c("TriggerMode", "Off", "Trigger", &["Off", "Auto", "Normal", "Once"]), c("TriggerType", "Edge", "Trigger type", &["Edge", "Pulse Width", "Timeout"]), p("TriggerChannel", "1", "Trigger source (number of the signal)"), c("TriggerPolarity", "Rising", "Polarity", &["Rising", "Falling", "Either"]), p("TriggerLevel", "0", "Trigger level"), p("TriggerHysteresis", "0", "Hysteresis"), p("TriggerWidth", "[0 inf]", "Pulse width [min max], or time without an edge (s)"), p("TriggerPosition", "50", "Place of the trigger in the window (%)"), p("TriggerDelay", "0", "Delay (s)"), p("TriggerHoldoff", "0", "Holdoff (s)")]),
    s(SNK, "XYGraph", "XY Graph", (30.0, 38.0), "Plot the second input against the first.", &[]),
    s(SNK, "Display", "Display", (90.0, 30.0), "Show the last value of a signal.", &[]),
    s(SNK, "ToWorkspace", "To Workspace", BOX, "Store a signal in the simulation output.", &[p("VariableName", "simout", "Variable name"), c("SaveFormat", "Timeseries", "Save format", &["Timeseries", "Structure With Time", "Structure", "Array"])]),
    s(SNK, "ToFile", "To File", BOX, "Store time and signals in a MAT-file.", &[p("Filename", "untitled.mat", "File name"), p("MatrixName", "ans", "Variable name"), c("SaveFormat", "Timeseries", "Save format", &["Timeseries", "Array"])]),
    s(SNK, "Terminator", "Terminator", (20.0, 20.0), "End an unused signal.", &[]),
    s(SNK, "Stop", "Stop Simulation", (36.0, 36.0), "Stop when the input is not zero.", &[]),
    s(SNK, "Outport", "Out1", (30.0, 14.0), "Output of a subsystem or model.", &[p("Port", "1", "Port number"), c("OutputWhenDisabled", "held", "Output when disabled", &["held", "reset"]), p("InitialOutput", "0", "Initial output")]),
    // Continuous
    s(CON, "Integrator", "Integrator", (30.0, 32.0), "Integrate the input over time.", &[c("ExternalReset", "none", "External reset", &["none", "rising", "falling", "either", "level"]), c("InitialConditionSource", "internal", "Initial condition source", &["internal", "external"]), p("InitialCondition", "0", "Initial condition"), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("ShowStatePort", "off", "Show state port", ONOFF)]),
    s(CON, "Derivative", "Derivative", (30.0, 30.0), "Differentiate the input over time.", &[]),
    s(CON, "TransferFcn", "Transfer Fcn", BOX, "Linear system given by polynomials in s.", &[p("Numerator", "[1]", "Numerator coefficients"), p("Denominator", "[1 1]", "Denominator coefficients")]),
    s(CON, "StateSpace", "State-Space", BOX, "x' = Ax + Bu,  y = Cx + Du.", &[p("A", "1", "A"), p("B", "1", "B"), p("C", "1", "C"), p("D", "1", "D"), p("InitialCondition", "0", "Initial conditions")]),
    s(CON, "ZeroPole", "Zero-Pole", BOX, "Linear system given by zeros, poles and gain.", &[p("Zeros", "[1]", "Zeros"), p("Poles", "[0 -1]", "Poles"), p("Gain", "1", "Gain")]),
    s(CON, "PIDController", "PID Controller", (38.0, 36.0), "P + I/s + D*N*s/(s + N), with limits and anti-windup.", &[c("Controller", "PID", "Controller", &["PID", "PI", "PD", "P", "I"]), c("Form", "Parallel", "Form", &["Parallel", "Ideal"]), c("TimeDomain", "Continuous-time", "Time domain", &["Continuous-time", "Discrete-time"]), p("SampleTime", "-1", "Sample time (discrete-time only)"), c("IntegratorMethod", "Forward Euler", "Integrator method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), c("FilterMethod", "Forward Euler", "Filter method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), p("P", "1", "Proportional (P)"), p("I", "1", "Integral (I)"), p("D", "0", "Derivative (D)"), c("UseFilter", "on", "Use filtered derivative", ONOFF), p("N", "100", "Filter coefficient (N)"), p("InitialConditionForIntegrator", "0", "Integrator initial condition"), p("InitialConditionForFilter", "0", "Filter initial condition"), c("ExternalReset", "none", "External reset", &["none", "rising", "falling", "either", "level"]), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("AntiWindupMode", "none", "Anti-windup method", &["none", "back-calculation", "clamping"]), p("Kb", "1", "Back-calculation coefficient (Kb)"), c("TrackingMode", "off", "Tracking mode", ONOFF), p("Kt", "1", "Tracking coefficient (Kt)")]),
    s(CON, "PIDController2DOF", "PID Controller (2DOF)", (44.0, 40.0), "PID with weights on the reference: P(b r - y) + I/s (r - y) + D s (c r - y).", &[c("Controller", "PID", "Controller", &["PID", "PI", "PD", "P", "I"]), c("Form", "Parallel", "Form", &["Parallel", "Ideal"]), c("TimeDomain", "Continuous-time", "Time domain", &["Continuous-time", "Discrete-time"]), p("SampleTime", "-1", "Sample time (discrete-time only)"), c("IntegratorMethod", "Forward Euler", "Integrator method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), c("FilterMethod", "Forward Euler", "Filter method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), p("P", "1", "Proportional (P)"), p("I", "1", "Integral (I)"), p("D", "0", "Derivative (D)"), c("UseFilter", "on", "Use filtered derivative", ONOFF), p("N", "100", "Filter coefficient (N)"), p("b", "1", "Setpoint weight (b)"), p("c", "1", "Setpoint weight (c)"), p("InitialConditionForIntegrator", "0", "Integrator initial condition"), p("InitialConditionForFilter", "0", "Filter initial condition"), c("ExternalReset", "none", "External reset", &["none", "rising", "falling", "either", "level"]), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("AntiWindupMode", "none", "Anti-windup method", &["none", "back-calculation", "clamping"]), p("Kb", "1", "Back-calculation coefficient (Kb)"), c("TrackingMode", "off", "Tracking mode", ONOFF), p("Kt", "1", "Tracking coefficient (Kt)")]),
    s(CON, "SecondOrderIntegrator", "Second-Order Integrator", (40.0, 44.0), "Integrate twice, with limits on position and speed.", &[p("ICX", "0.0", "Initial condition of x"), p("ICDXDT", "0.0", "Initial condition of dx/dt"), c("LimitX", "off", "Limit x", ONOFF), p("UpperLimitX", "inf", "Upper limit of x"), p("LowerLimitX", "-inf", "Lower limit of x"), c("LimitDXDT", "off", "Limit dx/dt", ONOFF), p("UpperLimitDXDT", "inf", "Upper limit of dx/dt"), p("LowerLimitDXDT", "-inf", "Lower limit of dx/dt")]),
    s(CON, "VariableTransportDelay", "Variable Transport Delay", (34.0, 34.0), "Delay the first input by the time given by the second.", &[p("MaximumDelay", "10", "Maximum delay"), p("InitialOutput", "0", "Initial output")]),
    s(CON, "TransportDelay", "Transport Delay", SQ, "Delay the input by a fixed time.", &[p("DelayTime", "1", "Time delay"), p("InitialOutput", "0", "Initial output")]),
    // Discrete
    s(DIS, "UnitDelay", "Unit Delay", (35.0, 34.0), "Hold and delay by one sample.", &[p("InitialCondition", "0", "Initial condition"), TS]),
    s(DIS, "Delay", "Delay", (35.0, 34.0), "Delay by a number of samples.", &[c("DelayLengthSource", "Dialog", "Delay length source", &["Dialog", "Input port"]), p("DelayLength", "2", "Delay length"), p("DelayLengthUpperLimit", "100", "Upper limit of the delay length"), p("InitialCondition", "0", "Initial condition"), c("ExternalReset", "None", "External reset", EDGES), TS]),
    s(DIS, "Memory", "Memory", SQ, "Output the input from the previous step.", &[p("InitialCondition", "0", "Initial condition")]),
    s(DIS, "ZeroOrderHold", "Zero-Order Hold", (35.0, 31.0), "Sample the input and hold it.", &[p("SampleTime", "1", "Sample time")]),
    s(DIS, "FirstOrderHold", "First-Order Hold", (35.0, 31.0), "Continue the line through the last two samples.", &[p("Ts", "1", "Sample time")]),
    s(DIS, "TappedDelay", "Tapped Delay", (40.0, 34.0), "Output the last samples as a vector.", &[p("vinit", "0.0", "Initial condition"), p("samptime", "-1", "Sample time (-1 to inherit)"), p("NumDelays", "4", "Number of delays"), c("DelayOrder", "Oldest", "First output", &["Oldest", "Newest"]), c("includeCurrent", "off", "Include the current input", ONOFF)]),
    s(DIS, "Difference", "Difference", (40.0, 34.0), "u[n] - u[n-1].", &[p("ICPrevInput", "0.0", "Initial condition of the previous input"), TS]),
    s(DIS, "DiscreteFilter", "Discrete Filter", BOX, "Linear filter given by polynomials in 1/z.", &[p("Numerator", "[1]", "Numerator"), p("Denominator", "[1 0.5]", "Denominator"), p("InitialStates", "0", "Initial states"), TS]),
    s(DIS, "DiscreteFir", "Discrete FIR Filter", BOX, "Weighted sum of the last samples.", &[p("Coefficients", "[0.5 0.5]", "Coefficients"), p("InitialStates", "0", "Initial states"), TS]),
    s(DIS, "DiscreteZeroPole", "Discrete Zero-Pole", BOX, "Linear system given by zeros, poles and gain in z.", &[p("Zeros", "[1]", "Zeros"), p("Poles", "[0 0.5]", "Poles"), p("Gain", "1", "Gain"), TS]),
    s(DIS, "DiscretePIDController", "Discrete PID Controller", (44.0, 36.0), "PID controller that works on samples.", &[c("Controller", "PID", "Controller", &["PID", "PI", "PD", "P", "I"]), c("Form", "Parallel", "Form", &["Parallel", "Ideal"]), c("TimeDomain", "Discrete-time", "Time domain", &["Continuous-time", "Discrete-time"]), p("SampleTime", "-1", "Sample time (discrete-time only)"), c("IntegratorMethod", "Forward Euler", "Integrator method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), c("FilterMethod", "Forward Euler", "Filter method (discrete-time)", &["Forward Euler", "Backward Euler", "Trapezoidal"]), p("P", "1", "Proportional (P)"), p("I", "1", "Integral (I)"), p("D", "0", "Derivative (D)"), c("UseFilter", "on", "Use filtered derivative", ONOFF), p("N", "100", "Filter coefficient (N)"), p("InitialConditionForIntegrator", "0", "Integrator initial condition"), p("InitialConditionForFilter", "0", "Filter initial condition"), c("ExternalReset", "none", "External reset", &["none", "rising", "falling", "either", "level"]), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), c("AntiWindupMode", "none", "Anti-windup method", &["none", "back-calculation", "clamping"]), p("Kb", "1", "Back-calculation coefficient (Kb)"), c("TrackingMode", "off", "Tracking mode", ONOFF), p("Kt", "1", "Tracking coefficient (Kt)")]),
    s(DIS, "DiscreteTransferFcn", "Discrete Transfer Fcn", BOX, "Linear system given by polynomials in z.", &[p("Numerator", "[1]", "Numerator coefficients"), p("Denominator", "[1 0.5]", "Denominator coefficients"), TS]),
    s(DIS, "DiscreteStateSpace", "Discrete State-Space", BOX, "x[n+1] = Ax + Bu,  y = Cx + Du.", &[p("A", "1", "A"), p("B", "1", "B"), p("C", "1", "C"), p("D", "1", "D"), p("InitialCondition", "0", "Initial conditions"), TS]),
    s(DIS, "DiscreteIntegrator", "Discrete-Time Integrator", (40.0, 36.0), "Accumulate or integrate a sampled signal.", &[c("IntegratorMethod", "Integration: Forward Euler", "Integrator method", &["Integration: Forward Euler", "Integration: Backward Euler", "Integration: Trapezoidal", "Accumulation: Forward Euler"]), p("gainval", "1.0", "Gain value"), p("InitialCondition", "0", "Initial condition"), c("LimitOutput", "off", "Limit output", ONOFF), p("UpperSaturationLimit", "inf", "Upper limit"), p("LowerSaturationLimit", "-inf", "Lower limit"), p("SampleTime", "1", "Sample time (-1 to inherit)")]),
    s(DIS, "DiscreteDerivative", "Discrete Derivative", BOX, "K*(u[n] - u[n-1])/Ts.", &[p("gainval", "1.0", "Gain value"), p("ICPrevScaledInput", "0.0", "Initial condition of the previous scaled input K*u/Ts"), TS]),
    // Math
    s(MAT, "Sum", "Sum", (20.0, 20.0), "Add or subtract inputs.", &[p("Inputs", "|++", "List of signs"), c("IconShape", "round", "Icon shape", &["round", "rectangular"]), c("CollapseMode", "All dimensions", "Sum over", &["All dimensions", "Specified dimension"]), p("CollapseDim", "1", "Dimension")]),
    s(MAT, "Gain", "Gain", SQ, "Multiply by a constant.", &[p("Gain", "1", "Gain"), c("Multiplication", "Element-wise(K.*u)", "Multiplication", &["Element-wise(K.*u)", "Matrix(K*u)", "Matrix(u*K)", "Matrix(K*u) (u vector)"])]),
    s(MAT, "Product", "Product", SQ, "Multiply or divide inputs.", &[p("Inputs", "2", "Number of inputs, or list such as */"), c("Multiplication", "Element-wise(.*)", "Multiplication", &["Element-wise(.*)", "Matrix(*)"]), c("CollapseMode", "All dimensions", "Multiply over", &["All dimensions", "Specified dimension"]), p("CollapseDim", "1", "Dimension")]),
    s(MAT, "Abs", "Abs", SQ, "Absolute value.", &[]),
    s(MAT, "Signum", "Sign", SQ, "Sign of the input.", &[]),
    s(MAT, "Bias", "Bias", SQ, "Add a constant.", &[p("Bias", "0.0", "Bias")]),
    s(MAT, "Math", "Math Function", (30.0, 32.0), "Exponential, logarithm, power and others.", &[c("Operator", "exp", "Function", &["exp", "log", "10^u", "log10", "magnitude^2", "square", "pow", "conj", "reciprocal", "hypot", "rem", "mod", "transpose", "hermitian"])]),
    s(MAT, "Sqrt", "Sqrt", (30.0, 32.0), "Square root.", &[c("Operator", "sqrt", "Function", &["sqrt", "signedSqrt", "rSqrt"])]),
    s(MAT, "Trigonometry", "Trigonometric Function", (30.0, 32.0), "Sine, cosine and others.", &[c("Operator", "sin", "Function", &["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "sincos"])]),
    s(MAT, "MinMax", "MinMax", (35.0, 32.0), "Smallest or largest input.", &[c("Function", "min", "Function", &["min", "max"]), p("Inputs", "1", "Number of input ports")]),
    s(MAT, "Rounding", "Rounding Function", (30.0, 32.0), "Round the input.", &[c("Operator", "floor", "Function", &["floor", "ceil", "round", "fix"])]),
    s(MAT, "DotProduct", "Dot Product", SQ, "Dot product of two vectors.", &[]),
    s(MAT, "SliderGain", "Slider Gain", SQ, "Gain with a range to choose from.", &[p("low", "0", "Low"), p("gain", "1", "Gain"), p("high", "2", "High")]),
    s(MAT, "UnaryMinus", "Unary Minus", SQ, "Change the sign.", &[]),
    s(MAT, "SampleTimeMath", "Weighted Sample Time Math", (40.0, 34.0), "Combine the input with the weighted sample time.", &[c("TsampMathOp", "+", "Operation", &["+", "-", "*", "/", "Ts Only", "1/Ts Only"]), p("weightValue", "1.0", "Weight value"), TS]),
    s(MAT, "Polyval", "Polynomial", BOX, "Evaluate a polynomial.", &[p("Coefs", "[1 2 3]", "Polynomial coefficients, highest power first")]),
    s(MAT, "AlgebraicConstraint", "Algebraic Constraint", BOX, "Find the output z that makes the input zero.", &[p("InitialGuess", "0", "Initial guess")]),
    s(MAT, "Assignment", "Assignment", (60.0, 40.0), "Replace elements of the first input by the second.", &[c("IndexMode", "One-based", "Index mode", &["One-based", "Zero-based"]), p("NumberOfDimensions", "1", "Number of dimensions"), p("IndexOptions", "Index vector (dialog)", "Index option for each dimension: Select all, Index vector (dialog), Index vector (port), Starting index (dialog) or (port)"), p("Indices", "1", "Index (for matrices: rows, columns)"), p("OutputSizes", "1", "Output size, for starting indices")]),
    s(MAT, "Find", "Find", SQ, "Positions of elements that are not zero, filled up with zeros.", &[c("IndexMode", "One-based", "Index mode", &["One-based", "Zero-based"]), c("ShowOutputForNonzeroInputValues", "off", "Show output for the values", ONOFF)]),
    s(MAT, "MinMaxRunningResettable", "MinMax Running Resettable", (60.0, 36.0), "Smallest or largest value so far; the second input starts again.", &[c("Function", "min", "Function", &["min", "max"]), p("vinit", "0.0", "Initial condition")]),
    s(MAT, "PermuteDimensions", "Permute Dimensions", (40.0, 34.0), "Reorder the dimensions of an array.", &[p("Order", "[2,1]", "Order")]),
    s(MAT, "Reshape", "Reshape", SQ, "Change the dimensions of a signal.", &[c("OutputDimensionality", "1-D array", "Output dimensionality", &["1-D array", "Column vector (2-D)", "Row vector (2-D)", "Customize"]), p("OutputDimensions", "[1,1]", "Output dimensions")]),
    s(MAT, "Squeeze", "Squeeze", SQ, "Remove dimensions of length one.", &[]),
    s(MAT, "Concatenate", "Matrix Concatenate", (20.0, 40.0), "Join vectors or matrices.", &[p("NumInputs", "2", "Number of inputs"), c("Mode", "Multidimensional array", "Mode", &["Vector", "Multidimensional array"]), p("ConcatenateDimension", "2", "Concatenate dimension")]),
    s(MAT, "ComplexToMagnitudeAngle", "Complex to Magnitude-Angle", (40.0, 34.0), "Magnitude and angle of a complex signal.", &[c("Output", "Magnitude and angle", "Output", &["Magnitude and angle", "Magnitude", "Angle"])]),
    s(MAT, "ComplexToRealImag", "Complex to Real-Imag", (40.0, 34.0), "Parts of a complex signal.", &[c("Output", "Real and imag", "Output", &["Real and imag", "Real", "Imag"])]),
    s(MAT, "MagnitudeAngleToComplex", "Magnitude-Angle to Complex", (40.0, 34.0), "Complex signal from magnitude and angle.", &[c("Input", "Magnitude and angle", "Input", &["Magnitude and angle", "Magnitude", "Angle"]), p("ConstantPart", "0", "Angle or magnitude not given")]),
    s(MAT, "RealImagToComplex", "Real-Imag to Complex", (40.0, 34.0), "Complex signal from its parts.", &[c("Input", "Real and imag", "Input", &["Real and imag", "Real", "Imag"]), p("ConstantPart", "0", "Part not given")]),
    s(MAT, "SumOfElements", "Sum of Elements", SQ, "Add the elements of a vector.", &[]),
    // Logic
    s(LOG, "RelationalOperator", "Relational Operator", (30.0, 31.0), "Compare two inputs.", &[c("Operator", "<=", "Relational operator", RELOPS)]),
    s(LOG, "Logic", "Logical Operator", (30.0, 31.0), "Combine inputs as true or false.", &[c("Operator", "AND", "Operator", &["AND", "OR", "NAND", "NOR", "XOR", "NOT"]), p("Inputs", "2", "Number of input ports")]),
    s(LOG, "CompareToConstant", "Compare To Constant", (40.0, 31.0), "Compare the input with a constant.", &[c("relop", "<=", "Operator", RELOPS), p("const", "3.0", "Constant value")]),
    s(LOG, "CompareToZero", "Compare To Zero", (40.0, 31.0), "Compare the input with zero.", &[c("relop", "<=", "Operator", RELOPS)]),
    s(LOG, "IntervalTest", "Interval Test", (44.0, 34.0), "True inside an interval.", &[c("IntervalClosedRight", "on", "Interval closed on the right", ONOFF), p("uplimit", "0.5", "Upper limit"), c("IntervalClosedLeft", "on", "Interval closed on the left", ONOFF), p("lowlimit", "-0.5", "Lower limit")]),
    s(LOG, "IntervalTestDynamic", "Interval Test Dynamic", (44.0, 44.0), "True between two signals: upper limit, input, lower limit.", &[c("IntervalClosedRight", "on", "Interval closed on the right", ONOFF), c("IntervalClosedLeft", "on", "Interval closed on the left", ONOFF)]),
    s(LOG, "CombinatorialLogic", "Combinatorial Logic", (44.0, 34.0), "Look up a truth table; the inputs are the binary digits of the row.", &[p("TruthTable", "[0 0;0 1;0 1;1 0;0 1;1 0;1 0;1 1]", "Truth table")]),
    s(LOG, "DetectChange", "Detect Change", (44.0, 34.0), "True when the signal differs from its previous sample.", &[VINIT]),
    s(LOG, "DetectIncrease", "Detect Increase", (44.0, 34.0), "True when the signal is above its previous sample.", &[VINIT]),
    s(LOG, "DetectDecrease", "Detect Decrease", (44.0, 34.0), "True when the signal is below its previous sample.", &[VINIT]),
    s(LOG, "DetectRisePositive", "Detect Rise Positive", (44.0, 34.0), "True when the signal becomes positive.", &[VINIT]),
    s(LOG, "DetectRiseNonnegative", "Detect Rise Nonnegative", (44.0, 34.0), "True when the signal is no longer negative.", &[VINIT]),
    s(LOG, "DetectFallNegative", "Detect Fall Negative", (44.0, 34.0), "True when the signal becomes negative.", &[VINIT]),
    s(LOG, "DetectFallNonpositive", "Detect Fall Nonpositive", (44.0, 34.0), "True when the signal is no longer positive.", &[VINIT]),
    s(LOG, "BitwiseOperator", "Bitwise Operator", (44.0, 34.0), "Combine the bits of whole numbers.", &[c("logicop", "AND", "Operator", &["AND", "OR", "NAND", "NOR", "XOR", "NOT"]), c("UseBitMask", "on", "Use bit mask", ONOFF), p("NumInputPorts", "1", "Number of input ports"), p("BitMask", "bin2dec('11011001')", "Bit mask")]),
    s(LOG, "ArithShift", "Shift Arithmetic", (44.0, 34.0), "Move the bits of a number: multiply or divide by a power of two.", &[c("BitShiftDirection", "Left", "Direction", &["Left", "Right", "Bidirectional"]), p("BitShiftNumber", "8", "Number of bits")]),
    s(LOG, "BitSet", "Bit Set", (40.0, 30.0), "Set one bit to one.", &[p("iBit", "0", "Index of bit (0 is least significant)")]),
    s(LOG, "BitClear", "Bit Clear", (40.0, 30.0), "Set one bit to zero.", &[p("iBit", "0", "Index of bit (0 is least significant)")]),
    // Discontinuities
    s(DISC, "Saturate", "Saturation", SQ, "Limit the range of a signal.", &[p("UpperLimit", "0.5", "Upper limit"), p("LowerLimit", "-0.5", "Lower limit")]),
    s(DISC, "DeadZone", "Dead Zone", SQ, "Output zero inside a range.", &[p("LowerValue", "-0.5", "Start of dead zone"), p("UpperValue", "0.5", "End of dead zone")]),
    s(DISC, "Relay", "Relay", SQ, "Switch between two outputs with hysteresis.", &[p("OnSwitchValue", "eps", "Switch on point"), p("OffSwitchValue", "eps", "Switch off point"), p("OnOutputValue", "1", "Output when on"), p("OffOutputValue", "0", "Output when off")]),
    s(DISC, "Quantizer", "Quantizer", SQ, "Round to multiples of an interval.", &[p("QuantizationInterval", "0.5", "Quantization interval")]),
    s(DISC, "RateLimiter", "Rate Limiter", SQ, "Limit how fast a signal changes.", &[p("RisingSlewLimit", "1", "Rising slew rate"), p("FallingSlewLimit", "-1", "Falling slew rate")]),
    s(DISC, "Backlash", "Backlash", SQ, "Play in a mechanism.", &[p("BacklashWidth", "1", "Deadband width"), p("InitialOutput", "0", "Initial output")]),
    s(DISC, "Coulomb", "Coulomb & Viscous Friction", SQ, "sign(x)*(Gain*abs(x) + Offset).", &[p("offset", "1", "Coulomb friction value (Offset)"), p("gain", "1", "Coefficient of viscous friction (Gain)")]),
    s(DISC, "DeadZoneDynamic", "Dead Zone Dynamic", (44.0, 44.0), "Dead zone between two signals: upper limit, input, lower limit.", &[]),
    s(DISC, "SaturationDynamic", "Saturation Dynamic", (44.0, 44.0), "Limit a signal by others: upper limit, input, lower limit.", &[]),
    s(DISC, "RateLimiterDynamic", "Rate Limiter Dynamic", (44.0, 44.0), "Limit the slope by signals: rising limit, input, falling limit.", &[]),
    s(DISC, "HitCross", "Hit Crossing", SQ, "One at the instant the input crosses a value.", &[p("HitCrossingOffset", "0", "Hit crossing offset"), c("HitCrossingDirection", "either", "Hit crossing direction", &["either", "rising", "falling"])]),
    s(DISC, "WrapToZero", "Wrap To Zero", SQ, "Zero once the input exceeds the threshold.", &[p("Threshold", "255", "Threshold")]),
    // Lookup
    s(LUT, "Lookup_n-D", "1-D Lookup Table", (35.0, 34.0), "Interpolate in a table.", &[c("NumberOfTableDimensions", "1", "Number of table dimensions", &["1", "2", "3", "4"]), p("Table", "tanh([-5:5])", "Table data"), p("BreakpointsForDimension1", "[-5:5]", "Breakpoints 1"), p("BreakpointsForDimension2", "[1:3]", "Breakpoints 2"), p("BreakpointsForDimension3", "[1:3]", "Breakpoints 3"), p("BreakpointsForDimension4", "[1:3]", "Breakpoints 4"), c("InterpMethod", "Linear", "Between the points", &["Linear", "Linear point-slope", "Flat", "Nearest", "Cubic spline"]), c("ExtrapMethod", "Linear", "Outside the table", &["Linear", "Clip"])]),
    s(LUT, "PreLookup", "Prelookup", (40.0, 34.0), "Interval index and fraction for Interpolation Using Prelookup.", &[p("BreakpointsData", "[10 20 30 40 50 60 70 80 90 100 110]", "Breakpoints"), c("ExtrapMethod", "Clip", "Outside the breakpoints", &["Clip", "Linear"])]),
    s(LUT, "Interpolation_n-D", "Interpolation Using Prelookup", (45.0, 44.0), "Interpolate with the index and fraction of Prelookup blocks.", &[c("NumberOfTableDimensions", "1", "Number of table dimensions", &["1", "2", "3", "4"]), p("Table", "sin(1:11)", "Table data"), c("InterpMethod", "Linear", "Interpolation method", &["Linear", "Flat"])]),
    s(LUT, "LookupNDDirect", "Direct Lookup Table (n-D)", (45.0, 40.0), "Element, column or matrix of a table, picked by zero-based indices.", &[c("NumberOfTableDimensions", "2", "Number of table dimensions", &["1", "2", "3", "4"]), c("InputsSelectThisObjectFromTable", "Element", "Inputs select", &["Element", "Column", "2-D Matrix"]), p("Table", "[4 5 6;16 19 20;10 18 23]", "Table data")]),
    s(LUT, "LookupTableDynamic", "Lookup Table Dynamic", (45.0, 44.0), "Interpolate in a table given by signals: x, breakpoints, values.", &[c("LookUpMeth", "Interpolation-Extrapolation", "Lookup method", LOOK)]),
    s(LUT, "SineLookup", "Sine", SQ, "sin(2*pi*u).", &[]),
    s(LUT, "CosineLookup", "Cosine", SQ, "cos(2*pi*u).", &[]),
    // Routing
    s(ROU, "Mux", "Mux", BAR, "Join signals into a vector.", &[p("Inputs", "2", "Number of inputs, or their widths")]),
    s(ROU, "Demux", "Demux", BAR, "Split a vector.", &[p("Outputs", "2", "Number of outputs, or their widths")]),
    s(ROU, "Switch", "Switch", (35.0, 45.0), "Pass input 1 or 3 depending on input 2.", &[c("Criteria", "u2 >= Threshold", "Pass first input when", &["u2 >= Threshold", "u2 > Threshold", "u2 ~= 0"]), p("Threshold", "0", "Threshold")]),
    s(ROU, "MultiPortSwitch", "Multiport Switch", (35.0, 55.0), "Pass the input chosen by the first one.", &[c("DataPortOrder", "One-based contiguous", "Data port order", &["One-based contiguous", "Zero-based contiguous"]), p("Inputs", "3", "Number of data ports"), c("DataPortForDefault", "Last data port", "Data port for other values", &["Last data port", "Additional data port"]), c("DiagnosticForDefault", "Error", "When the control input fits no port", &["None", "Warning", "Error"])]),
    s(ROU, "IndexVector", "Index Vector", (35.0, 40.0), "Pass the element of the second input chosen by the first.", &[c("DataPortOrder", "One-based contiguous", "Data port order", &["One-based contiguous", "Zero-based contiguous"])]),
    s(ROU, "ManualSwitch", "Manual Switch", (30.0, 34.0), "Pass one of two inputs; double-click to change over.", &[c("sw", "1", "Position", &["1", "0"])]),
    s(ROU, "Merge", "Merge", (35.0, 40.0), "Pass the input that was computed last, from subsystems that take turns.", &[p("Inputs", "2", "Number of inputs"), p("InitialOutput", "[]", "Initial output")]),
    s(ROU, "BusCreator", "Bus Creator", BAR, "Join signals into a bus, by name.", &[p("Inputs", "2", "Number of inputs")]),
    s(ROU, "BusSelector", "Bus Selector", BAR, "Take signals out of a bus.", &[p("OutputSignals", "signal1,signal2", "Selected signals"), c("OutputAsBus", "off", "Output as one bus", ONOFF)]),
    s(ROU, "BusAssignment", "Bus Assignment", (60.0, 40.0), "Replace signals in a bus.", &[p("AssignedSignals", "signal1", "Signals to assign")]),
    s(ROU, "DataStoreMemory", "Data Store Memory", (50.0, 32.0), "Memory shared by Data Store Read and Write blocks.", &[p("DataStoreName", "A", "Data store name"), p("InitialValue", "0", "Initial value")]),
    s(ROU, "DataStoreRead", "Data Store Read", (50.0, 32.0), "Read a data store.", &[p("DataStoreName", "A", "Data store name"), TS]),
    s(ROU, "DataStoreWrite", "Data Store Write", (50.0, 32.0), "Write to a data store.", &[p("DataStoreName", "A", "Data store name"), TS]),
    s(ROU, "GotoTagVisibility", "Goto Tag Visibility", (45.0, 26.0), "Where a scoped Goto tag can be seen.", &[p("GotoTag", "A", "Goto tag")]),
    s(ROU, "Goto", "Goto", (40.0, 24.0), "Send a signal to From blocks with the same tag.", &[p("GotoTag", "A", "Goto tag"), c("TagVisibility", "local", "Tag visibility", &["local", "scoped", "global"])]),
    s(ROU, "From", "From", (40.0, 24.0), "Receive the signal of a Goto block.", &[p("GotoTag", "A", "Goto tag")]),
    s(ROU, "Selector", "Selector", (40.0, 34.0), "Pick elements of a vector.", &[c("IndexMode", "One-based", "Index mode", &["One-based", "Zero-based"]), p("NumberOfDimensions", "1", "Number of dimensions"), p("IndexOptions", "Index vector (dialog)", "Index option for each dimension: Select all, Index vector (dialog), Index vector (port), Starting index (dialog) or (port)"), p("Indices", "[1 3]", "Index (for matrices: rows, columns)"), p("OutputSizes", "1", "Output size, for starting indices")]),
    // Subsystems
    s(SUB, "SubSystem", "Subsystem", (100.0, 42.0), "A diagram inside a block. Double-click to open.", &[c("TreatAsAtomicUnit", "off", "Treat as atomic unit", ONOFF), c("Variant", "off", "Variant subsystem: run one of the subsystems inside", ONOFF), p("LabelModeActiveChoice", "", "Name of the active variant")]),
    s(SUB, "EnablePort", "Enable", (20.0, 20.0), "Run the subsystem only while a signal is positive.", &[c("StatesWhenEnabling", "held", "States when enabling", &["held", "reset"])]),
    s(SUB, "TriggerPort", "Trigger", (20.0, 20.0), "Run the subsystem when a signal crosses zero, or when it is called.", &[c("TriggerType", "rising", "Trigger type", &["rising", "falling", "either", "function-call"]), c("IsSimulinkFunction", "off", "Treat as Simulink function", ONOFF), p("FunctionName", "f", "Function name")]),
    s(USR, "ArgIn", "Argument Inport", (30.0, 14.0), "An argument of a Simulink Function block.", &[p("Port", "1", "Port number"), p("ArgumentName", "u", "Argument name")]),
    s(USR, "ArgOut", "Argument Outport", (30.0, 14.0), "A result of a Simulink Function block.", &[p("Port", "1", "Port number"), p("ArgumentName", "y", "Argument name")]),
    s(USR, "FunctionCaller", "Function Caller", (90.0, 40.0), "Call a Simulink Function block.", &[p("FunctionPrototype", "y = f(u)", "Function prototype"), TS]),
    s(SUB, "ResetPort", "Reset", (20.0, 20.0), "Set the states of the subsystem back when a signal crosses zero.", &[c("ResetTriggerType", "rising", "Reset trigger type", &["rising", "falling", "either", "level"])]),
    s(SUB, "ActionPort", "Action Port", (20.0, 20.0), "Run the subsystem while an If or Switch Case block chooses it.", &[c("InitializeStates", "held", "States when execution is resumed", &["held", "reset"])]),
    s(SUB, "If", "If", (70.0, 50.0), "Choose If Action subsystems by conditions on u1, u2 and so on.", &[p("NumInputs", "1", "Number of inputs"), p("IfExpression", "u1 > 0", "If expression"), p("ElseIfExpressions", "", "Elseif expressions (comma-separated)"), c("ShowElse", "on", "Show else condition", ONOFF)]),
    s(SUB, "SwitchCase", "Switch Case", (70.0, 50.0), "Choose Switch Case Action subsystems by the value of the input.", &[p("CaseConditions", "{1}", "Case conditions, such as {1,[7,9,4]}"), c("ShowDefaultCase", "on", "Show default case", ONOFF)]),
    s(SUB, "ForIterator", "For Iterator", (50.0, 32.0), "Run the subsystem several times at each time step.", &[c("ResetStates", "held", "States when starting", &["held", "reset"]), c("IterationSource", "internal", "Iteration limit source", &["internal", "external"]), p("IterationLimit", "5", "Iteration limit"), c("IndexMode", "One-based", "Index mode", &["One-based", "Zero-based"])]),
    s(SUB, "WhileIterator", "While Iterator", (50.0, 32.0), "Run the subsystem at each time step for as long as a condition holds.", &[p("MaxIters", "5", "Maximum number of iterations (-1 for unlimited)"), c("WhileBlockType", "while", "While loop type", &["while", "do-while"]), c("ResetStates", "held", "States when starting", &["held", "reset"])]),
    s(SUB, "FunctionCallGenerator", "Function-Call Generator", (50.0, 32.0), "Call function-call subsystems at a fixed rate.", &[p("sample_time", "1", "Sample time"), p("numberOfIterations", "1", "Number of iterations")]),
    s(SUB, "ModelReference", "Model", (100.0, 50.0), "Another model used as a block.", &[p("ModelName", "", "Model name"), p("ParameterArgumentValues", "", "Model arguments: struct('name', value, ...)")]),
    // User
    s(USR, "Fcn", "Fcn", BOX, "Expression of the input vector u.", &[p("Expr", "sin(u(1)*exp(2.3*(-u(2))))", "Expression")]),
    s(USR, "MATLABFunction", "MATLAB Function", (80.0, 50.0), "A function written in the MATLAB language. Persistent variables keep their values between steps.", &[p("ParameterNames", "", "Arguments taken from the workspace instead of ports"), TS, p("Script", "function y = fcn(u)\ny = u;\nend", "Function")]),
    s(USR, "MATLABSystem", "MATLAB System", (80.0, 50.0), "A System object: a class derived from matlab.System whose stepImpl method gives the outputs. Set its properties with set_param.", &[p("System", "", "System object class name"), TS]),
    s(USR, "S-Function", "S-Function", (60.0, 36.0), "A level 1 S-function: [sys,x0,str,ts] = f(t,x,u,flag,p1,...); or one of level 2 written in C or C++ and compiled with mex.", &[p("FunctionName", "system", "S-function name"), p("Parameters", "", "S-function parameters")]),
    s(USR, "M-S-Function", "Level-2 MATLAB S-Function", (70.0, 40.0), "A level 2 S-function: a file whose setup function registers its methods.", &[p("FunctionName", "matlabfile", "S-function name"), p("Parameters", "", "Parameters")]),
    s(USR, "Chart", "Chart", (90.0, 60.0), "A state machine. Double-click to open it.", &[TS, p("Chart", "input u\noutput y = 0\nstate Off\n  entry: y = 0;\nend\nstate On\n  entry: y = 1;\nend\n-> Off\nOff -> On [u > 0]\nOn -> Off [u <= 0]\n", "Chart")]),
    s(USR, "MATLABFcn", "Interpreted MATLAB Function", (60.0, 36.0), "Call a function or expression of u.", &[p("MATLABFcn", "sin", "Function")]),
    // Attributes
    s(ATT, "DataTypeConversion", "Data Type Conversion", (50.0, 34.0), "Convert a signal to another data type.", &[c("OutDataTypeStr", "Inherit: Inherit via back propagation", "Output data type", CLASSES), c("RndMeth", "Floor", "Integer rounding mode", &["Floor", "Ceiling", "Convergent", "Nearest", "Round", "Simplest", "Zero"]), c("SaturateOnIntegerOverflow", "off", "Saturate on integer overflow", ONOFF), c("ConvertRealWorld", "Real World Value (RWV)", "Input and output to have equal", &["Real World Value (RWV)", "Stored Integer (SI)"])]),
    s(ATT, "SignalConversion", "Signal Conversion", (40.0, 34.0), "Pass a signal on.", &[]),
    s(ATT, "SignalSpecification", "Signal Specification", (45.0, 34.0), "Demand dimensions of a signal.", &[p("Dimensions", "-1", "Dimensions (-1 for any)")]),
    s(ATT, "RateTransition", "Rate Transition", (40.0, 40.0), "Pass a signal between parts with different sample times.", &[p("X0", "0", "Initial condition"), p("OutPortSampleTime", "-1", "Output port sample time (-1 to inherit)")]),
    s(ATT, "InitialCondition", "IC", SQ, "Replace the first value of a signal.", &[p("Value", "1", "Initial value")]),
    s(ATT, "Width", "Width", SQ, "Number of elements of a signal.", &[]),
    // Control
    s(CTL, "LTISystem", "LTI System", (70.0, 40.0), "A linear model made with tf, zpk or ss.", &[p("sys", "tf(1,[1 1])", "LTI system variable"), p("IC", "[]", "Initial states")]),
    s(CTL, "KalmanFilter", "Kalman Filter", (80.0, 60.0), "Estimate the states of a discrete-time system from its input u and output y.", &[p("A", "1", "A"), p("B", "1", "B"), p("C", "1", "C"), p("D", "0", "D"), c("UseG", "off", "Use the G matrix", ONOFF), p("G", "1", "G"), p("Q", "0.05", "Process noise covariance Q"), p("R", "1", "Measurement noise covariance R"), p("N", "0", "Covariance between them N"), p("X0", "0", "Initial states"), p("P0", "1", "Initial covariance of the error"), c("UseCurrentEstimator", "on", "Use the present measurement to improve the estimate", ONOFF), TS]),
    // Signal processing
    s(DSP, "FFT", "FFT", (50.0, 36.0), "Fast Fourier transform of each column.", &[c("InheritFFTLength", "on", "Length of the input", ONOFF), p("FFTLength", "64", "FFT length")]),
    s(DSP, "IFFT", "IFFT", (50.0, 36.0), "Inverse Fourier transform of each column.", &[c("InheritFFTLength", "on", "Length of the input", ONOFF), p("FFTLength", "64", "FFT length")]),
    s(DSP, "MagnitudeFFT", "Magnitude FFT", (56.0, 36.0), "Magnitude of the Fourier transform, or its square.", &[c("mag_or_magsq", "Magnitude squared", "Output", &["Magnitude squared", "Magnitude"]), c("fftLenInherit", "on", "Length of the input", ONOFF), p("fftlen", "64", "FFT length")]),
    s(DSP, "DCT", "DCT", (50.0, 36.0), "Discrete cosine transform.", &[]),
    s(DSP, "IDCT", "IDCT", (50.0, 36.0), "Inverse discrete cosine transform.", &[]),
    s(DSP, "Buffer", "Buffer", (45.0, 36.0), "Collect samples into frames; the output is slower than the input.", &[p("N", "64", "Output buffer size"), p("V", "0", "Buffer overlap"), p("ic", "0", "Initial conditions")]),
    s(DSP, "Unbuffer", "Unbuffer", (45.0, 36.0), "Give the rows of a frame one after another.", &[p("N", "64", "Rows of the input"), p("ic", "0", "Initial conditions")]),
    s(DSP, "Downsample", "Downsample", (40.0, 36.0), "Keep every Nth sample.", &[p("N", "2", "Downsample factor"), p("phase", "0", "Sample offset"), p("ic", "0", "Initial condition")]),
    s(DSP, "Upsample", "Upsample", (40.0, 36.0), "Put zeros between the samples.", &[p("N", "2", "Upsample factor"), p("phase", "0", "Sample offset")]),
    s(DSP, "FIRDecimation", "FIR Decimation", (55.0, 36.0), "Filter, then keep every Dth sample.", &[p("h", "fir1(35,0.4)", "FIR filter coefficients"), p("D", "2", "Decimation factor")]),
    s(DSP, "FIRInterpolation", "FIR Interpolation", (55.0, 36.0), "Put zeros between the samples, then filter.", &[p("h", "2*fir1(15,0.5)", "FIR filter coefficients"), p("L", "2", "Interpolation factor")]),
    s(DSP, "BiquadFilter", "Biquad Filter", (60.0, 40.0), "A filter made of second-order sections.", &[p("SOSMatrix", "[1 0.3 0.4 1 0.1 0.2]", "SOS matrix (sections by 6)"), p("ScaleValues", "1", "Scale values"), TS]),
    s(DSP, "AnalogFilterDesign", "Analog Filter Design", (60.0, 40.0), "A classic analog filter.", &[c("method", "Butterworth", "Design method", &["Butterworth", "Chebyshev I", "Chebyshev II", "Elliptic"]), c("filttype", "Lowpass", "Filter type", &["Lowpass", "Highpass", "Bandpass", "Bandstop"]), p("N", "8", "Filter order"), p("Wlo", "30", "Passband edge frequency, or the lower one (rad/s)"), p("Whi", "80", "Upper passband edge frequency (rad/s)"), p("Rp", "2", "Passband ripple in dB"), p("Rs", "40", "Stopband attenuation in dB")]),
    s(DSP, "LMSFilter", "LMS Filter", (70.0, 56.0), "Adapt a filter so that it turns the input into the desired signal.", &[c("Algo", "LMS", "Algorithm", &["LMS", "Normalized LMS", "Sign-Error LMS", "Sign-Data LMS", "Sign-Sign LMS"]), p("L", "32", "Filter length"), p("mu", "0.1", "Step size"), p("leakage", "1.0", "Leakage factor (0 to 1)"), p("ic", "0", "Initial value of filter weights"), TS]),
    s(DSP, "MedianFilter", "Median Filter", (55.0, 36.0), "Median of the last samples.", &[WIN, TS]),
    s(DSP, "MovingAverage", "Moving Average", (55.0, 36.0), "Mean of the last samples.", &[WIN, TS]),
    s(DSP, "MovingMaximum", "Moving Maximum", (55.0, 36.0), "Largest of the last samples.", &[WIN, TS]),
    s(DSP, "MovingMinimum", "Moving Minimum", (55.0, 36.0), "Smallest of the last samples.", &[WIN, TS]),
    s(DSP, "MovingRMS", "Moving RMS", (55.0, 36.0), "Root mean square of the last samples.", &[WIN, TS]),
    s(DSP, "MovingStandardDeviation", "Moving Standard Deviation", (55.0, 36.0), "Standard deviation of the last samples.", &[WIN, TS]),
    s(DSP, "MovingVariance", "Moving Variance", (55.0, 36.0), "Variance of the last samples.", &[WIN, TS]),
    s(DSP, "Mean", "Mean", (50.0, 34.0), "Mean of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "Variance", "Variance", (50.0, 34.0), "Variance of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "StandardDeviation", "Standard Deviation", (50.0, 34.0), "Standard deviation of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "RMS", "RMS", (50.0, 34.0), "Root mean square of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "Maximum", "Maximum", (50.0, 34.0), "Largest element of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "Minimum", "Minimum", (50.0, 34.0), "Smallest element of each column, or of all samples so far.", &[RUN, TS]),
    s(DSP, "Median", "Median", (50.0, 34.0), "Median of each column.", &[]),
    s(DSP, "Sort", "Sort", (50.0, 40.0), "Sort the elements.", &[c("sortmode", "Value", "Output", &["Value", "Value and index"]), c("ordmode", "Ascending", "Order", &["Ascending", "Descending"])]),
    s(DSP, "Histogram", "Histogram", (50.0, 34.0), "How many elements fall into each bin.", &[p("umin", "0", "Lower limit"), p("umax", "10", "Upper limit"), p("nbins", "11", "Number of bins"), c("norm", "off", "Normalized", ONOFF)]),
    s(DSP, "Autocorrelation", "Autocorrelation", (56.0, 36.0), "Correlation of a vector with itself.", &[p("maxLag", "-1", "Largest lag (-1 for all)")]),
    s(DSP, "Convolution", "Convolution", (50.0, 40.0), "Convolution of two vectors.", &[]),
    s(DSP, "WindowFunction", "Window Function", (56.0, 36.0), "Multiply a vector by a window.", &[c("wintype", "Hamming", "Window type", &["Bartlett", "Blackman", "Boxcar", "Chebyshev", "Hamming", "Hann", "Kaiser", "Triang"]), p("beta", "10", "Beta (Kaiser)"), p("Rs", "50", "Stopband attenuation in dB (Chebyshev)")]),
    s(DSP, "dBConversion", "dB Conversion", (50.0, 34.0), "Convert to decibels.", &[c("fcn", "dB", "Convert to", &["dB", "dBm"]), c("dB", "Power", "Input signal", &["Power", "Amplitude"]), p("R", "1", "Load resistance (ohms)")]),
    s(DSP, "dBGain", "dB Gain", (50.0, 34.0), "A gain given in decibels.", &[p("gain", "0", "Gain (dB)"), c("sigtype", "Amplitude (20*log10)", "Input signal", &["Power (10*log10)", "Amplitude (20*log10)"])]),
    s(DSP, "Normalization", "Normalization", (56.0, 34.0), "Divide a vector by its norm.", &[c("norm", "2-norm", "Norm", &["2-norm", "Squared 2-norm"]), p("bias", "1e-10", "Normalization bias")]),
    s(DSP, "Unwrap", "Unwrap", (50.0, 34.0), "Remove jumps of 2 pi from the phases of a vector.", &[]),
    s(DSP, "CumulativeSum", "Cumulative Sum", (56.0, 34.0), "Sums of the first elements.", &[]),
    s(DSP, "CumulativeProduct", "Cumulative Product", (56.0, 34.0), "Products of the first elements.", &[]),
    s(DSP, "ZeroCrossing", "Zero Crossing", (56.0, 34.0), "Count how often the signal has changed its sign.", &[TS]),
    s(DSP, "Flip", "Flip", (45.0, 34.0), "Reverse the order of elements.", &[c("dim", "Columns", "Flip along", &["Columns", "Rows"])]),
    s(DSP, "Pad", "Pad", (45.0, 34.0), "Make columns longer or shorter.", &[p("numOutRows", "128", "Output column size"), p("padVal", "0", "Value to pad with")]),
    s(DSP, "CrossProduct", "Cross Product", (50.0, 40.0), "Cross product of two vectors with three elements.", &[]),
    s(DSP, "CreateDiagonalMatrix", "Create Diagonal Matrix", (56.0, 34.0), "Matrix with the input on its diagonal.", &[]),
    s(DSP, "ExtractDiagonal", "Extract Diagonal", (56.0, 34.0), "The diagonal of a matrix.", &[]),
    s(DSP, "Determinant", "Determinant", (56.0, 34.0), "Determinant of a square matrix.", &[]),
    s(DSP, "Pseudoinverse", "Pseudoinverse", (60.0, 34.0), "Moore-Penrose inverse of a matrix.", &[]),
    s(DSP, "DiscreteImpulse", "Discrete Impulse", (45.0, 34.0), "One at a single sample, zero at all others.", &[p("delay", "0", "Delay (samples)"), p("SampleTime", "1", "Sample time")]),
    s(DSP, "SpectrumAnalyzer", "Spectrum Analyzer", (45.0, 40.0), "Show the spectrum of a sampled signal when the simulation ends.", &[OPEN, TS]),
    s(DSP, "ArrayPlot", "Array Plot", (45.0, 40.0), "Show the last vector when the simulation ends.", &[OPEN]),
    // Communications
    s(COM, "BernoulliBinaryGenerator", "Bernoulli Binary Generator", (56.0, 36.0), "Random zeros and ones.", &[p("P", "0.5", "Probability of zero"), p("seed", "61", "Initial seed"), p("SampleTime", "1", "Sample time")]),
    s(COM, "RandomIntegerGenerator", "Random Integer Generator", (56.0, 36.0), "Random whole numbers from 0 to M-1.", &[p("M", "8", "Set size"), p("seed", "37", "Initial seed"), p("SampleTime", "1", "Sample time")]),
    s(COM, "MPSKModulator", "M-PSK Modulator Baseband", (60.0, 40.0), "Phase shift keying.", &[p("M", "8", "M-ary number"), c("InType", "Integer", "Input type", BITS), c("Dec", "Gray", "Constellation ordering", GRAY), p("Ph", "pi/8", "Phase offset (rad)")]),
    s(COM, "MPSKDemodulator", "M-PSK Demodulator Baseband", (60.0, 40.0), "Decide which symbol was sent.", &[p("M", "8", "M-ary number"), c("OutType", "Integer", "Output type", BITS), c("Dec", "Gray", "Constellation ordering", GRAY), p("Ph", "pi/8", "Phase offset (rad)")]),
    s(COM, "RectangularQAMModulator", "Rectangular QAM Modulator Baseband", (60.0, 40.0), "Quadrature amplitude modulation.", &[p("M", "16", "M-ary number"), c("InType", "Integer", "Input type", BITS), c("Dec", "Gray", "Constellation ordering", GRAY), p("MinDist", "2", "Minimum distance"), p("Ph", "0", "Phase offset (rad)")]),
    s(COM, "RectangularQAMDemodulator", "Rectangular QAM Demodulator Baseband", (60.0, 40.0), "Decide which symbol was sent.", &[p("M", "16", "M-ary number"), c("OutType", "Integer", "Output type", BITS), c("Dec", "Gray", "Constellation ordering", GRAY), p("MinDist", "2", "Minimum distance"), p("Ph", "0", "Phase offset (rad)")]),
    s(COM, "AWGNChannel", "AWGN Channel", (56.0, 36.0), "Add white Gaussian noise.", &[c("noiseMode", "Signal to noise ratio  (Eb/No)", "Mode", &["Signal to noise ratio  (Eb/No)", "Signal to noise ratio  (Es/No)", "Signal to noise ratio  (SNR)", "Variance from mask"]), p("EbNodB", "10", "Eb/No (dB)"), p("EsNodB", "10", "Es/No (dB)"), p("SNRdB", "10", "SNR (dB)"), p("bitsPerSym", "1", "Bits per symbol"), p("SamplesPerSymbol", "1", "Samples per symbol"), p("Ps", "1", "Input signal power (watts)"), p("variance", "1", "Variance"), p("seed", "67", "Initial seed"), TS]),
    s(COM, "ErrorRateCalculation", "Error Rate Calculation", (60.0, 44.0), "Compare what was sent with what was received: rate, errors and symbols.", &[p("N", "0", "Receive delay"), TS]),
    s(COM, "IntegerToBit", "Integer to Bit Converter", (56.0, 36.0), "Bits of whole numbers, most significant first.", &[p("nbits", "3", "Bits per integer")]),
    s(COM, "BitToInteger", "Bit to Integer Converter", (56.0, 36.0), "Whole numbers from bits, most significant first.", &[p("nbits", "3", "Bits per integer")]),
    // Flip-flops
    s(FLP, "DFlipFlop", "D Flip-Flop", (45.0, 60.0), "Takes over D when the clock rises; zero at !CLR clears it.", &[p("ic", "0", "Initial condition of Q")]),
    s(FLP, "DLatch", "D Latch", (45.0, 50.0), "Follows D while C is on.", &[p("ic", "0", "Initial condition of Q")]),
    s(FLP, "SRFlipFlop", "S-R Flip-Flop", (45.0, 50.0), "S sets and R resets the output.", &[p("ic", "0", "Initial condition of Q")]),
    s(FLP, "JKFlipFlop", "J-K Flip-Flop", (45.0, 60.0), "J sets, K resets and both toggle the output when the clock falls.", &[p("ic", "0", "Initial condition of Q")]),
    // Verification
    s(VER, "Assertion", "Assertion", (36.0, 36.0), "Check that a signal is not zero.", &[c("Enabled", "on", "Enable assertion", ONOFF), p("AssertionFailFcn", "", "Code to run when the assertion fails"), c("StopWhenAssertionFail", "on", "Stop the simulation when the assertion fails", ONOFF)]),
    s(VER, "CheckStaticLowerBound", "Check Static Lower Bound", (40.0, 34.0), "Check that a signal stays above a value.", &[p("min", "0", "Lower bound"), ENABLED, HALT, EXPORT]),
    s(VER, "CheckStaticUpperBound", "Check Static Upper Bound", (40.0, 34.0), "Check that a signal stays below a value.", &[p("max", "100", "Upper bound"), ENABLED, HALT, EXPORT]),
    s(VER, "CheckStaticRange", "Check Static Range", (40.0, 34.0), "Check that a signal stays in a range.", &[p("max", "100", "Upper bound"), p("min", "0", "Lower bound"), ENABLED, HALT, EXPORT]),
    s(VER, "CheckStaticGap", "Check Static Gap", (40.0, 34.0), "Check that a signal stays out of a range.", &[p("max", "100", "Upper bound"), p("min", "0", "Lower bound"), ENABLED, HALT, EXPORT]),
    s(VER, "CheckDynamicLowerBound", "Check Dynamic Lower Bound", (44.0, 44.0), "Check that the first signal stays below the second.", &[ENABLED, HALT, EXPORT]),
    s(VER, "CheckDynamicUpperBound", "Check Dynamic Upper Bound", (44.0, 44.0), "Check that the first signal stays above the second.", &[ENABLED, HALT, EXPORT]),
    s(VER, "CheckDynamicRange", "Check Dynamic Range", (44.0, 44.0), "Check that a signal stays between two others: maximum, minimum, signal.", &[ENABLED, HALT, EXPORT]),
    s(VER, "CheckDynamicGap", "Check Dynamic Gap", (44.0, 44.0), "Check that a signal stays outside two others: maximum, minimum, signal.", &[ENABLED, HALT, EXPORT]),
    s(VER, "CheckDiscreteGradient", "Check Discrete Gradient", (40.0, 34.0), "Check how much a signal changes between samples.", &[p("gradient", "1", "Maximum gradient"), ENABLED, HALT, EXPORT]),
];

/// Entries of the library that are another block with settings of their own.
pub struct Preset {
    pub name: &'static str,
    pub group: &'static str,
    pub kind: &'static str,
    pub params: &'static [(&'static str, &'static str)],
}
const fn q(group: &'static str, name: &'static str, kind: &'static str, params: &'static [(&'static str, &'static str)]) -> Preset {
    Preset { name, group, kind, params }
}
pub static PRESETS: &[Preset] = &[
    q("Electrical", "Battery", "SubSystem", &[("#", "battery")]),
    q("Electrical", "DC Motor", "SubSystem", &[("#", "dc motor")]),
    q("Semiconductors", "Buck Converter", "SubSystem", &[("#", "buck")]),
    q("Semiconductors", "Boost Converter", "SubSystem", &[("#", "boost")]),
    q(MAT, "Add", "Sum", &[("Inputs", "++"), ("IconShape", "rectangular")]),
    q(MAT, "Subtract", "Sum", &[("Inputs", "+-"), ("IconShape", "rectangular")]),
    q(MAT, "Divide", "Product", &[("Inputs", "*/")]),
    q(MAT, "Product of Elements", "Product", &[("Inputs", "*")]),
    q(MAT, "Matrix Multiply", "Product", &[("Inputs", "**"), ("Multiplication", "Matrix(*)")]),
    q(MAT, "Vector Concatenate", "Concatenate", &[("Mode", "Vector")]),
    q(MAT, "Sine Wave Function", "Sin", &[("TimeSource", "Use external signal")]),
    q(LUT, "2-D Lookup Table", "Lookup_n-D", &[("NumberOfTableDimensions", "2"), ("Table", "[4 5 6;16 19 20;10 18 23]"), ("BreakpointsForDimension1", "[10,22,31]"), ("BreakpointsForDimension2", "[10,22,31]")]),
    q(LUT, "n-D Lookup Table", "Lookup_n-D", &[("NumberOfTableDimensions", "3"), ("Table", "reshape(repmat([4 5 6;16 19 20;10 18 23],1,2),[3,3,2])"), ("BreakpointsForDimension1", "[10,22,31]"), ("BreakpointsForDimension2", "[10,22,31]"), ("BreakpointsForDimension3", "[5,7]")]),
    q(DIS, "Resettable Delay", "Delay", &[("DelayLength", "1"), ("ExternalReset", "Rising")]),
    q(DIS, "Variable Integer Delay", "Delay", &[("DelayLengthSource", "Input port")]),
    q(CON, "Integrator Limited", "Integrator", &[("LimitOutput", "on"), ("UpperSaturationLimit", "1"), ("LowerSaturationLimit", "0")]),
    q(CON, "Second-Order Integrator Limited", "SecondOrderIntegrator", &[("LimitX", "on"), ("UpperLimitX", "1"), ("LowerLimitX", "0")]),
    q(SUB, "Atomic Subsystem", "SubSystem", &[("TreatAsAtomicUnit", "on")]),
    q(SUB, "Enabled Subsystem", "SubSystem", &[("#", "EnablePort")]),
    q(SUB, "Triggered Subsystem", "SubSystem", &[("#", "TriggerPort")]),
    q(SUB, "Enabled and Triggered Subsystem", "SubSystem", &[("#", "EnablePort TriggerPort")]),
    q(SUB, "Function-Call Subsystem", "SubSystem", &[("#", "TriggerPort call")]),
    q(USR, "State Transition Table", "Chart", &[("Chart", super::chart_table::STATES)]),
    q(USR, "Truth Table", "Chart", &[("Chart", super::chart_table::TRUTH)]),
    q(USR, "Simulink Function", "SubSystem", &[("#", "serve")]),
    q(SUB, "Resettable Subsystem", "SubSystem", &[("#", "ResetPort")]),
    q(SUB, "If Action Subsystem", "SubSystem", &[("#", "ActionPort")]),
    q(SUB, "Switch Case Action Subsystem", "SubSystem", &[("#", "ActionPort")]),
    q(SUB, "For Iterator Subsystem", "SubSystem", &[("#", "ForIterator")]),
    q(SUB, "While Iterator Subsystem", "SubSystem", &[("#", "WhileIterator")]),
    q(SUB, "Variant Subsystem", "SubSystem", &[("Variant", "on"), ("#", "variants")]),
];
/// Where Simulink's own library keeps blocks that are not built into it: our name, the
/// block's path, and its mask type. Files refer to these blocks by path.
pub const SOURCES: &[(&str, &str, &str)] = &both::<(&str, &str, &str), { OWN_SOURCES.len() + super::vision::SOURCES.len() }>(OWN_SOURCES, super::vision::SOURCES);
const OWN_SOURCES: &[(&str, &str, &str)] = &[
    ("RepeatingSequence", "simulink/Sources/Repeating\nSequence", "Repeating table"),
    ("RepeatingSequenceInterpolated", "simulink/Sources/Repeating\nSequence\nInterpolated", "Repeating Sequence Interpolated"),
    ("RepeatingSequenceStair", "simulink/Sources/Repeating\nSequence\nStair", "Repeating Sequence Stair"),
    ("ChirpSignal", "simulink/Sources/Chirp Signal", "chirp"),
    ("BandLimitedNoise", "simulink/Sources/Band-Limited\nWhite Noise", "Band-Limited White Noise."),
    ("CounterFreeRunning", "simulink/Sources/Counter\nFree-Running", "Counter Free-Running"),
    ("CounterLimited", "simulink/Sources/Counter\nLimited", "Counter Limited"),
    ("XYGraph", "simulink/Sinks/XY Graph", "XY scope."),
    ("PIDController", "simulink/Continuous/PID Controller", "PID 1dof"),
    ("PIDController2DOF", "simulink/Continuous/PID Controller (2DOF)", "PID 2dof"),
    ("DiscretePIDController", "simulink/Discrete/Discrete PID Controller", "PID 1dof"),
    ("FirstOrderHold", "simulink/Discrete/First-Order\nHold", "First-Order Hold"),
    ("TappedDelay", "simulink/Discrete/Tapped Delay", "Tapped Delay Line"),
    ("Difference", "simulink/Discrete/Difference", "Difference"),
    ("DiscreteDerivative", "simulink/Discrete/Discrete Derivative", "Discrete Derivative"),
    ("SliderGain", "simulink/Math\nOperations/Slider\nGain", "Slider Gain"),
    ("MinMaxRunningResettable", "simulink/Math\nOperations/MinMax\nRunning\nResettable", "MinMax Running Resettable"),
    ("IntervalTest", "simulink/Logic and Bit\nOperations/Interval Test", "Interval Test"),
    ("IntervalTestDynamic", "simulink/Logic and Bit\nOperations/Interval Test\nDynamic", "Interval Test Dynamic"),
    ("CompareToConstant", "simulink/Logic and Bit\nOperations/Compare\nTo Constant", "Compare To Constant"),
    ("CompareToZero", "simulink/Logic and Bit\nOperations/Compare\nTo Zero", "Compare To Zero"),
    ("DetectChange", "simulink/Logic and Bit\nOperations/Detect\nChange", "Detect Change"),
    ("DetectIncrease", "simulink/Logic and Bit\nOperations/Detect\nIncrease", "Detect Increase"),
    ("DetectDecrease", "simulink/Logic and Bit\nOperations/Detect\nDecrease", "Detect Decrease"),
    ("DetectRisePositive", "simulink/Logic and Bit\nOperations/Detect Rise\nPositive", "Detect Rise Positive"),
    ("DetectRiseNonnegative", "simulink/Logic and Bit\nOperations/Detect Rise\nNonnegative", "Detect Rise Nonnegative"),
    ("DetectFallNegative", "simulink/Logic and Bit\nOperations/Detect Fall\nNegative", "Detect Fall Negative"),
    ("DetectFallNonpositive", "simulink/Logic and Bit\nOperations/Detect Fall\nNonpositive", "Detect Fall Nonpositive"),
    ("BitwiseOperator", "simulink/Logic and Bit\nOperations/Bitwise\nOperator", "Bitwise Operator"),
    ("BitSet", "simulink/Logic and Bit\nOperations/Bit Set", "Bit Set"),
    ("BitClear", "simulink/Logic and Bit\nOperations/Bit Clear", "Bit Clear"),
    ("DeadZoneDynamic", "simulink/Discontinuities/Dead Zone\nDynamic", "Dead Zone Dynamic"),
    ("SaturationDynamic", "simulink/Discontinuities/Saturation\nDynamic", "Saturation Dynamic"),
    ("RateLimiterDynamic", "simulink/Discontinuities/Rate Limiter\nDynamic", "Rate Limiter Dynamic"),
    ("WrapToZero", "simulink/Discontinuities/Wrap To Zero", "Wrap To Zero"),
    ("Coulomb", "simulink/Discontinuities/Coulomb &\nViscous Friction", "Coulombic and Viscous Friction"),
    ("LookupTableDynamic", "simulink/Lookup\nTables/Lookup Table\nDynamic", "Lookup Table Dynamic"),
    ("SineLookup", "simulink/Lookup\nTables/Sine", "Sine and Cosine"),
    ("CosineLookup", "simulink/Lookup\nTables/Cosine", "Sine and Cosine"),
    ("ManualSwitch", "simulink/Signal\nRouting/Manual Switch", "Manual Switch"),
    ("FunctionCallGenerator", "simulink/Ports &\nSubsystems/Function-Call\nGenerator", "Function-Call Generator"),
    ("LTISystem", "cstblocks/LTI System", "LTI Block"),
    ("KalmanFilter", "cstblocks/State\nEstimation/Kalman Filter", "Kalman Filter"),
    ("FFT", "dspxfrm3/FFT", "FFT"),
    ("IFFT", "dspxfrm3/IFFT", "IFFT"),
    ("MagnitudeFFT", "dspxfrm3/Magnitude\nFFT", "Magnitude FFT"),
    ("DCT", "dspxfrm3/DCT", "DCT"),
    ("IDCT", "dspxfrm3/IDCT", "IDCT"),
    ("Buffer", "dspbuff3/Buffer", "Buffer"),
    ("Unbuffer", "dspbuff3/Unbuffer", "Unbuffer"),
    ("Downsample", "dspsigops/Downsample", "Downsample"),
    ("Upsample", "dspsigops/Upsample", "Upsample"),
    ("FIRDecimation", "dspmlti4/FIR\nDecimation", "FIR Decimation"),
    ("FIRInterpolation", "dspmlti4/FIR\nInterpolation", "FIR Interpolation"),
    ("BiquadFilter", "dsparch4/Biquad\nFilter", "Biquad Filter"),
    ("AnalogFilterDesign", "dsparch4/Analog\nFilter Design", "Analog Filter Design"),
    ("LMSFilter", "dspadpt3/LMS Filter", "LMS Filter"),
    ("Mean", "dspstat3/Mean", "Mean"),
    ("Variance", "dspstat3/Variance", "Variance"),
    ("StandardDeviation", "dspstat3/Standard\nDeviation", "Standard Deviation"),
    ("RMS", "dspstat3/RMS", "RMS"),
    ("Maximum", "dspstat3/Maximum", "Maximum"),
    ("Minimum", "dspstat3/Minimum", "Minimum"),
    ("Median", "dspstat3/Median", "Median"),
    ("Sort", "dspstat3/Sort", "Sort"),
    ("Histogram", "dspstat3/Histogram", "Histogram"),
    ("Convolution", "dspsigops/Convolution", "Convolution"),
    ("WindowFunction", "dspsigops/Window\nFunction", "Window Function"),
    ("ZeroCrossing", "dspsigops/Zero Crossing", "Zero Crossing"),
    ("Unwrap", "dspsigops/Unwrap", "Unwrap"),
    ("dBConversion", "dspmathops/dB Conversion", "dB Conversion"),
    ("dBGain", "dspmathops/dB Gain", "dB Gain"),
    ("Normalization", "dspmathops/Normalization", "Normalization"),
    ("CumulativeSum", "dspmathops/Cumulative\nSum", "Cumulative Sum"),
    ("CumulativeProduct", "dspmathops/Cumulative\nProduct", "Cumulative Product"),
    ("BernoulliBinaryGenerator", "commrandsrc3/Bernoulli Binary\nGenerator", "Bernoulli Binary Generator"),
    ("RandomIntegerGenerator", "commrandsrc3/Random Integer\nGenerator", "Random Integer Generator"),
    ("MPSKModulator", "commdigbbndpm3/M-PSK\nModulator\nBaseband", "M-PSK Modulator Baseband"),
    ("MPSKDemodulator", "commdigbbndpm3/M-PSK\nDemodulator\nBaseband", "M-PSK Demodulator Baseband"),
    ("RectangularQAMModulator", "commdigbbndam3/Rectangular QAM\nModulator\nBaseband", "Rectangular QAM Modulator Baseband"),
    ("RectangularQAMDemodulator", "commdigbbndam3/Rectangular QAM\nDemodulator\nBaseband", "Rectangular QAM Demodulator Baseband"),
    ("AWGNChannel", "commchan3/AWGN\nChannel", "AWGN Channel"),
    ("ErrorRateCalculation", "commsink2/Error Rate\nCalculation", "Error Rate Calculation"),
    ("DFlipFlop", "simulink_extras/Flip Flops/D Flip-Flop", "DFlipFlop"),
    ("DLatch", "simulink_extras/Flip Flops/D Latch", "DLatch"),
    ("SRFlipFlop", "simulink_extras/Flip Flops/S-R\nFlip-Flop", "SRFlipFlop"),
    ("JKFlipFlop", "simulink_extras/Flip Flops/J-K\nFlip-Flop", "JKFlipFlop"),
    ("CheckStaticLowerBound", "simulink/Model\nVerification/Check \nStatic Lower Bound", "Checks_SMin"),
    ("CheckStaticUpperBound", "simulink/Model\nVerification/Check \nStatic Upper Bound", "Checks_SMax"),
    ("CheckStaticRange", "simulink/Model\nVerification/Check \nStatic Range", "Checks_SRange"),
    ("CheckStaticGap", "simulink/Model\nVerification/Check \nStatic Gap", "Checks_SGap"),
    ("CheckDynamicLowerBound", "simulink/Model\nVerification/Check \nDynamic Lower Bound", "Checks_DMin"),
    ("CheckDynamicUpperBound", "simulink/Model\nVerification/Check \nDynamic Upper Bound", "Checks_DMax"),
    ("CheckDynamicRange", "simulink/Model\nVerification/Check \nDynamic Range", "Checks_DRange"),
    ("CheckDynamicGap", "simulink/Model\nVerification/Check \nDynamic Gap", "Checks_DGap"),
    ("CheckDiscreteGradient", "simulink/Model\nVerification/Check \nDiscrete Gradient", "Checks_Gradient"),
];
