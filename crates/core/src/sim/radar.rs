//! Radar and phased array blocks. Most of them hold a System object of the package `phased`
//! and send whole frames: rows are samples in time, columns are pulses, angles or elements.
use super::aero::{c, d, p, specs, Def, Made};
use super::engine::{from, Rate};
use super::kernel::*;
use super::library::{Param, Spec};
use super::make::Args;
use crate::value::*;

pub const GROUPS: &[&str] = &[WAV, SIG, ARR];
const WAV: &str = "Radar: Waveforms and Propagation";
const SIG: &str = "Radar: Detection and Tracking";
const ARR: &str = "Radar: Arrays and Beamforming";
pub const SPECS: [Spec; DEFS.len()] = specs(DEFS);

const FS: Param = p("SampleRate", "1e6", "Sample rate (Hz)");
const PRF: Param = p("PRF", "1e4", "Pulse repetition frequency (Hz)");
const PW: Param = p("PulseWidth", "5e-5", "Pulse width (s)");
const NP: Param = p("NumPulses", "1", "Pulses in each output");
const SPAN: Param = c("SweepInterval", "Positive", "Sweep interval", &["Positive", "Symmetric"]);
const SPEED: Param = p("PropagationSpeed", "299792458", "Propagation speed (m/s)");
const FC: Param = p("OperatingFrequency", "3e8", "Operating frequency (Hz)");
const SEED: Param = p("Seed", "0", "Seed of the random numbers");
const SENSOR: Param = p("Sensor", "phased.IsotropicAntennaElement", "Antenna or array, such as phased.ULA(4,0.5)");
const ARRAY: Param = p("SensorArray", "phased.ULA(4,0.5)", "Array, such as phased.ULA(4,0.5)");
const PFA: Param = p("ProbabilityFalseAlarm", "0.1", "Probability of false alarm");
const RULE: Param = c("Method", "CA", "Method", &["CA", "GOCA", "SOCA", "OS"]);
const RANK: Param = p("Rank", "1", "Rank, for the method OS");
const SCAN: Param = p("ScanAngles", "-90:90", "Scan angles (degrees)");
const NSIG: Param = p("NumSignals", "1", "Number of signals");
const DIR: Param = p("Direction", "[0;0]", "Azimuth and elevation of the beam (degrees)");
const GAP: Param = p("spacing", "0.5", "Distance of the elements (wavelengths)");
const BIG: (f64, f64) = (90.0, 60.0);
const TALL: (f64, f64) = (90.0, 100.0);

/// `how` is either a formula or a System object and, after a bar, the call for each step with
/// `o` for the object, `u1`... for the inputs and `p` for the settings that are not properties.
/// A star marks a complex output.
pub const DEFS: &[Def] = &[
    d(WAV, "RectangularWaveform", "Rectangular Waveform", BIG, "Pulses of constant amplitude.", &[FS, PW, PRF, NP], "", "Y*", "phased.RectangularWaveform"),
    d(WAV, "LinearFMWaveform", "Linear FM Waveform", BIG, "Pulses with a linear change of frequency.", &[FS, PW, PRF, p("SweepBandwidth", "1e5", "Sweep bandwidth (Hz)"), c("SweepDirection", "Up", "Sweep direction", &["Up", "Down"]), SPAN, c("Envelope", "Rectangular", "Envelope", &["Rectangular", "Gaussian"]), NP], "", "Y*", "phased.LinearFMWaveform"),
    d(WAV, "PhaseCodedWaveform", "Phase-Coded Waveform", BIG, "Pulses made of chips with coded phases.", &[FS, c("Code", "Frank", "Phase code", &["Frank", "P1", "P3", "P4", "Barker", "Zadoff-Chu"]), p("ChipWidth", "1e-5", "Chip width (s)"), p("NumChips", "4", "Number of chips"), PRF, NP], "", "Y*", "phased.PhaseCodedWaveform"),
    d(WAV, "FMCWWaveform", "FMCW Waveform", BIG, "Continuous wave with frequency sweeps.", &[FS, p("SweepTime", "1e-4", "Sweep time (s)"), p("SweepBandwidth", "1e5", "Sweep bandwidth (Hz)"), c("SweepDirection", "Up", "Sweep direction", &["Up", "Down", "Triangle"]), SPAN, p("NumSweeps", "1", "Sweeps in each output")], "", "Y*", "phased.FMCWWaveform"),
    d(WAV, "RadarTransmitter", "Transmitter", BIG, "Amplifies pulses to the peak power and the gain.", &[p("PeakPower", "5000", "Peak power (W)"), p("Gain", "20", "Gain (dB)"), p("LossFactor", "0", "Loss (dB)")], "X", "Y*", "phased.Transmitter"),
    d(WAV, "RadarRadiator", "Radiator", BIG, "Sends a signal in the given directions. Each column of the output belongs to one direction.", &[SENSOR, SPEED, FC], "X,Ang", "Y*", "phased.Radiator"),
    d(WAV, "FreeSpaceChannel", "Free Space", TALL, "Delay, loss and Doppler shift between two points in free space.", &[SPEED, FC, c("TwoWayPropagation", "off", "Two-way propagation", &["off", "on"]), FS], "X,Pos1,Pos2,Vel1,Vel2", "Y*", "phased.FreeSpace"),
    d(WAV, "TwoRayChannel", "Two-Ray Channel", TALL, "A direct path and a reflection from the flat ground at the height zero.", &[SPEED, FC, p("GroundReflectionCoefficient", "-1", "Ground reflection coefficient"), FS], "X,Pos1,Pos2,Vel1,Vel2", "Y*", "phased.TwoRayChannel"),
    d(WAV, "RadarTarget", "Radar Target", BIG, "Reflects a signal. A fluctuating cross-section changes at every step.", &[p("MeanRCS", "1", "Mean radar cross section (m^2)"), c("Model", "Nonfluctuating", "Fluctuation model", &["Nonfluctuating", "Swerling1", "Swerling2", "Swerling3", "Swerling4"]), SPEED, FC, SEED], "X", "Y*", "phased.RadarTarget|step(o,u1,true)"),
    d(WAV, "RadarPlatform", "Motion Platform", BIG, "Position and velocity of moving objects, one for each column.", &[p("InitialPosition", "[0;0;0]", "Initial position (m)"), p("Velocity", "[0;0;0]", "Velocity (m/s)"), p("T", "1e-4", "Sample time (s)")], "", "Pos,Vel", "phased.Platform|step(o,p.T)"),
    d(WAV, "RadarCollector", "Collector", BIG, "Receives plane waves from the given directions. Each column of the output belongs to one element.", &[SENSOR, SPEED, FC], "X,Ang", "Y*", "phased.Collector"),
    d(WAV, "ReceiverPreamp", "Receiver Preamp", BIG, "Adds thermal noise and amplifies.", &[p("Gain", "20", "Gain (dB)"), p("LossFactor", "0", "Loss (dB)"), p("NoiseFigure", "0", "Noise figure (dB)"), p("ReferenceTemperature", "290", "Reference temperature (K)"), FS, SEED], "X", "Y*", "phased.ReceiverPreamp"),
    d(WAV, "RangeAngleCalculator", "Range Angle Calculator", BIG, "Distance and direction of positions, seen from a reference.", &[], "Pos,RefPos", "Range,Ang", "@(p,r) rangeangle(p,r)"),
    d(WAV, "RadialSpeedCalculator", "Radial Speed", TALL, "Speed at which positions come closer to a reference.", &[], "Pos,Vel,RefPos,RefVel", "Speed", "@(p,v,a,b) radialspeed(p,v,a,b)"),
    d(SIG, "MatchedFilter", "Matched Filter", BIG, "Filters each column. The coefficients may come from getMatchedFilter of a waveform.", &[p("Coefficients", "[1;1]", "Coefficients")], "X", "Y*", "phased.MatchedFilter"),
    d(SIG, "TimeVaryingGain", "Time Varying Gain", BIG, "Makes up for the loss at each range.", &[p("RangeLoss", "0", "Loss at each sample (dB)"), p("ReferenceLoss", "0", "Reference loss (dB)")], "X", "Y*", "phased.TimeVaryingGain"),
    d(SIG, "StretchProcessor", "Stretch Processor", BIG, "Turns the range within a span into frequency by mixing with a sweep.", &[FS, PW, PRF, p("SweepSlope", "2e9", "Sweep slope (Hz/s)"), SPAN, SPEED, p("ReferenceRange", "5000", "Reference range (m)"), p("RangeSpan", "500", "Range span (m)")], "X", "Y*", "phased.StretchProcessor"),
    d(SIG, "DechirpMixer", "Dechirp Mixer", BIG, "The reference times the conjugate of the signal.", &[], "X,Xref", "Y*", "@(x,r) complex(dechirp(x,r))"),
    d(SIG, "PulseIntegrator", "Pulse Integrator", BIG, "Adds the pulses in the columns.", &[c("method", "noncoherent", "Method", &["noncoherent", "coherent"])], "X", "Y", "@(x,m) pulsint(x,m)"),
    d(SIG, "CFARDetector", "CFAR Detector", BIG, "Compares each cell of each column with the noise around it. The input is power.", &[RULE, RANK, p("NumGuardCells", "2", "Guard cells"), p("NumTrainingCells", "20", "Training cells"), PFA], "X", "Y,Th", "phased.CFARDetector('ThresholdOutputPort',true,#)|cfarall_(o,u1)"),
    d(SIG, "CFARDetector2D", "2-D CFAR Detector", BIG, "Compares cells of an image with the noise around them. Cells near the edge give 0.", &[RULE, RANK, p("GuardBandSize", "[1 1]", "Guard band (rows, columns)"), p("TrainingBandSize", "[2 2]", "Training band (rows, columns)"), PFA], "X", "Y,Th", "phased.CFARDetector2D('ThresholdOutputPort',true,#)|cfarall_(o,u1)"),
    d(SIG, "RangeDopplerResponse", "Range-Doppler Response", TALL, "Matched filter along the columns and Fourier transform along the rows.", &[p("coefficients", "1", "Coefficients of the matched filter"), FS, SPEED, FC, c("DopplerOutput", "Frequency", "Doppler output", &["Frequency", "Speed"]), PRF], "X", "Resp*,Range,Dop", "phased.RangeDopplerResponse('PRFSource','Property',#)|step(o,u1,p.coefficients)"),
    d(SIG, "TrackingKF", "Tracking Kalman Filter", BIG, "State of a moving object from measured positions.", &[c("MotionModel", "2D Constant Velocity", "Motion model", &["1D Constant Velocity", "2D Constant Velocity", "3D Constant Velocity", "1D Constant Acceleration", "2D Constant Acceleration", "3D Constant Acceleration"]), p("State", "[0;0;0;0]", "Initial state"), p("StateCovariance", "1e3", "Initial covariance"), p("ProcessNoise", "1", "Covariance of the acceleration"), p("MeasurementNoise", "1", "Covariance of the measurement"), p("T", "1", "Sample time (s)")], "z", "x", "trackingKF|track_(o,u1,p.T)"),
    d(ARR, "SteeringVectorBlock", "Steering Vector", BIG, "Response of an array to plane waves.", &[ARRAY, SPEED, p("fc", "3e8", "Operating frequency (Hz)")], "Ang", "SV*", "phased.SteeringVector|step(o,p.fc,u1)"),
    d(ARR, "PhaseShiftBeamformer", "Phase Shift Beamformer", BIG, "Adds the elements after a shift of the phases towards a direction.", &[ARRAY, SPEED, FC, DIR], "X", "Y*,W*", "phased.PhaseShiftBeamformer('WeightsOutputPort',true,#)"),
    d(ARR, "MVDRBeamformer", "MVDR Beamformer", BIG, "Least power without a change of the signal from one direction.", &[ARRAY, SPEED, FC, p("DiagonalLoadingFactor", "0.001", "Diagonal loading"), DIR], "X", "Y*,W*", "phased.MVDRBeamformer('WeightsOutputPort',true,#)"),
    d(ARR, "BeamscanEstimator", "Beamscan Spectrum", BIG, "Power from each direction by moving a beam.", &[ARRAY, SPEED, FC, SCAN, NSIG], "X", "Y,Ang", "phased.BeamscanEstimator('DOAOutputPort',true,#)"),
    d(ARR, "MVDREstimator", "MVDR Spectrum", BIG, "Power from each direction with MVDR weights.", &[ARRAY, SPEED, FC, SCAN, NSIG], "X", "Y,Ang", "phased.MVDREstimator('DOAOutputPort',true,#)"),
    d(ARR, "MUSICEstimator", "MUSIC Spectrum", BIG, "Peaks where a direction does not fit the noise.", &[ARRAY, SPEED, FC, SCAN, NSIG], "X", "Y,Ang", "phased.MUSICEstimator('DOAOutputPort',true,#)"),
    d(ARR, "RootMUSICDOA", "Root MUSIC DOA", BIG, "Directions of signals at a uniform linear array.", &[NSIG, GAP], "X", "Ang", "@(x,n,d) rootmusicdoa(snapcov_(x),n,'ElementSpacing',d)"),
    d(ARR, "ESPRITDOA", "ESPRIT DOA", BIG, "Directions of signals at a uniform linear array.", &[NSIG, GAP], "X", "Ang", "@(x,n,d) espritdoa(snapcov_(x),n,'ElementSpacing',d)"),
    d(ARR, "MonopulseTracker", "Sum-Difference Monopulse", BIG, "Improves a direction from the sum and the difference of two halves of a linear array.", &[ARRAY, SPEED, FC], "X,Steer", "Ang", "phased.SumDifferenceMonopulseTracker"),
];

/// The block `f` with a System object.
pub(super) fn make(a: &mut Args, f: &Def, rate: &mut Rate) -> R<Made> {
    let (ctor, call) = f.how.split_once('|').unwrap_or((f.how, ""));
    let names = |s: &str, c: char| (1..=if s.is_empty() { 0 } else { s.split(',').count() }).map(|i| format!("{c}{i}")).collect::<Vec<_>>();
    let (u, y) = (names(f.ins, 'u'), names(f.outs, 'y'));
    let (mut s, mut list) = (StructArr::from_pairs(vec![]), String::new());
    for q in f.spec.params {
        let v = a.b.get(q.name);
        s.set(q.name, match v {
            _ if q.choices.is_empty() => a.value(q.name)?,
            "on" | "off" => Value::from(v == "on"),
            _ => v.into(),
        });
        if !call.contains(&format!("p.{}", q.name)) {
            list += &format!(",'{0}',p.{0}", q.name);
        }
        if q.name == "Seed" {
            list += ",'SeedSource','Property'";
        }
    }
    let (list, all) = (list.trim_start_matches(','), std::iter::once("o").chain(u.iter().map(|s| s.as_str())).collect::<Vec<_>>().join(","));
    let ctor = if ctor.contains('#') { ctor.replace('#', list) } else { format!("{ctor}({list})") };
    let call = if call.is_empty() { format!("step({all})") } else { call.into() };
    let parts: String = f.outs.split(',').zip(&y).filter(|o| o.0.ends_with('*')).map(|o| format!("{0} = complex({0}); ", o.1)).collect();
    let args = u.iter().map(|s| s.as_str()).chain(["p"]).collect::<Vec<_>>().join(",");
    let src = format!("function [{}] = step_({args})\npersistent o\nif isempty(o), o = {ctor}; end\n[{0}] = {call}; {parts}\nend", y.join(","));
    *rate = match f.spec.kind {
        "RadarPlatform" | "TrackingKF" => Rate::Every(a.num("T")?, 0.0),
        "FMCWWaveform" => Rate::Every(a.num("NumSweeps")? * a.num("SweepTime")?, 0.0),
        k if k.ends_with("Waveform") => Rate::Every(a.num("NumPulses")? / a.num("PRF")?, 0.0),
        _ => Rate::Inherit,
    };
    if matches!(rate, Rate::Every(t, _) if !(*t > 0.0 && t.is_finite())) {
        return a.fail("the sample time must be positive.");
    }
    let mut k = Calls::new(crate::interp::function_from(&src).map_err(|e| from(a.path, e))?, y.len());
    k.fixed = vec![(usize::MAX, s.into())];
    (k.keeps, k.source) = (true, Some(src));
    Ok(Made::one(k, y.len()))
}
