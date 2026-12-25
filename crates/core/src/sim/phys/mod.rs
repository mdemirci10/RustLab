//! Physical modelling: blocks joined by lines without direction. A line stands for a
//! point of a circuit, a shaft, a body at one temperature: what it joins shares one value
//! (voltage, velocity, temperature, pressure), and what flows into it sums to zero.
//! `list` holds the library, `parts` the equations of each block, `net` solves them,
//! `build` turns the networks of a model into nodes for the engine, `wire` is the
//! editing side.
pub(super) mod build;
pub mod list;
mod net;
mod parts;
pub mod ready;
pub mod units;
pub mod wire;

pub use list::{Part, PARTS};
pub use wire::{Pin, Wire};

/// What kind of quantity a port deals in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Dom {
    Electrical,
    Translational,
    Rotational,
    Thermal,
    Hydraulic,
    /// A physical signal: one value with a direction and no flow.
    Signal,
    /// Whatever it is connected to.
    Any,
}
impl Dom {
    pub fn name(self) -> &'static str {
        match self {
            Dom::Electrical => "electrical",
            Dom::Translational => "mechanical translational",
            Dom::Rotational => "mechanical rotational",
            Dom::Thermal => "thermal",
            Dom::Hydraulic => "hydraulic",
            Dom::Signal => "physical signal",
            Dom::Any => "physical",
        }
    }
    /// Names and units of the value shared and of the flow.
    fn pair(self) -> (&'static str, &'static str, &'static str, &'static str) {
        match self {
            Dom::Electrical => ("v", "V", "i", "A"),
            Dom::Translational => ("v", "m/s", "f", "N"),
            Dom::Rotational => ("w", "rad/s", "t", "N*m"),
            Dom::Thermal => ("T", "K", "Q", "W"),
            Dom::Hydraulic => ("p", "Pa", "q", "m^3/s"),
            _ => ("s", "1", "", "1"),
        }
    }
    fn reference(self) -> &'static str {
        match self {
            Dom::Electrical => "Electrical Reference",
            Dom::Translational => "Mechanical Translational Reference",
            Dom::Rotational => "Mechanical Rotational Reference",
            Dom::Thermal => "Thermal Reference",
            _ => "Hydraulic Reference",
        }
    }
}
pub fn part(kind: &str) -> Option<&'static Part> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&str, &Part>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| PARTS.iter().map(|p| (p.kind, p)).collect()).get(kind).copied()
}
/// Other names under which blocks appear in files.
const ALSO: &[(&str, &str)] = &[
    ("idealheatflowsource", "ControlledHeatFlowSource"),
    ("idealtemperaturesource", "ControlledTemperatureSource"),
    ("controlledheatflowsource", "ControlledHeatFlowSource"),
    ("idealheatflowsensor", "HeatFlowSensor"),
    ("idealtemperaturesensor", "TemperatureSensor"),
    ("idealhydraulicflowratesource", "HydraulicFlowSource"),
    ("idealhydraulicpressuresource", "HydraulicPressureSource"),
    ("idealhydraulicflowratesensor", "HydraulicFlowSensor"),
    ("idealhydraulicpressuresensor", "HydraulicPressureSensor"),
    ("pslookuptable1d", "PSLookup"),
    ("twowayconnection", ""),
];
/// The kind of block behind a path in a library of physical blocks.
pub fn kind_at(path: &str) -> Option<&'static str> {
    let first = path.split('/').next()?.trim();
    if !["fl_lib", "nesl_utility", "rustlab_lib"].contains(&first) {
        return None;
    }
    let n = super::plain(path.rsplit('/').next()?);
    if let Some(a) = ALSO.iter().find(|a| a.0 == n) {
        return part(a.1).map(|p| p.kind);
    }
    PARTS.iter().find(|p| super::plain(p.lib.rsplit('/').next().unwrap_or("")) == n || super::plain(p.kind) == n).map(|p| p.kind)
}
/// The kind of block a component file such as `foundation.electrical.elements.resistor` describes.
pub fn component(path: &str) -> Option<&'static str> {
    let n = super::plain(path.rsplit('.').next()?);
    PARTS.iter().find(|p| super::plain(p.lib.rsplit('/').next().unwrap_or("")) == n || super::plain(p.kind) == n).map(|p| p.kind)
}
/// Names that settings had in earlier versions.
pub fn renamed(kind: &str, k: &str) -> String {
    let (stem, tail) = k.strip_suffix("_unit").map_or((k, ""), |s| (s, "_unit"));
    let new = match (kind, stem) {
        ("Capacitor", "v0") => "vc",
        ("Inductor", "i0") => "i_L",
        ("Mass", "v0") => "v",
        ("Inertia", "w0") => "w",
        ("TranslationalSpring", "init_def") => "x",
        ("RotationalSpring", "init_def") => "phi",
        ("ThermalMass", "T0" | "init_temp") => "T",
        ("IdealTranslationalMotionSensor", "init_pos") => "offset",
        ("IdealRotationalMotionSensor", "init_angle") => "offset",
        _ => return k.into(),
    };
    format!("{new}{tail}")
}
