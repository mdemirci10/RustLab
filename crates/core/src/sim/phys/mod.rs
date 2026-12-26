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
mod body;
mod drive;
mod fluid;
mod semi;
mod three;
pub mod ready;
pub mod units;
pub mod wire;

pub use list::{Part, PortDef, PARTS};
pub use wire::{Pin, Wire};

/// What kind of quantity a port deals in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Dom {
    Electrical,
    Translational,
    Rotational,
    Thermal,
    Hydraulic,
    /// Three electrical phases in one line.
    Three,
    Magnetic,
    Gas,
    /// Isothermal liquid: pressure and mass flow.
    Liquid,
    /// Position and orientation of a rigid body.
    Frame,
    /// A physical signal: values with a direction and no flow.
    Signal,
    /// Two signals that pass each other.
    Link,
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
            Dom::Three => "three-phase electrical",
            Dom::Magnetic => "magnetic",
            Dom::Gas => "gas",
            Dom::Liquid => "isothermal liquid",
            Dom::Frame => "multibody frame",
            Dom::Signal => "physical signal",
            Dom::Link => "two-way connection",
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
            Dom::Magnetic => ("mmf", "A", "phi", "Wb"),
            Dom::Liquid => ("p", "Pa", "mdot", "kg/s"),
            _ => ("s", "1", "", "1"),
        }
    }
    /// The values a point has, with names and units, and the flows that belong to them.
    fn pairs(self) -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
        match self {
            Dom::Three => vec![("va", "V", "ia", "A"), ("vb", "V", "ib", "A"), ("vc", "V", "ic", "A")],
            Dom::Gas => vec![("p", "Pa", "mdot", "kg/s"), ("T", "K", "Phi", "W")],
            Dom::Frame => vec![],
            d => vec![d.pair()],
        }
    }
    fn reference(self) -> &'static str {
        match self {
            Dom::Electrical => "Electrical Reference",
            Dom::Translational => "Mechanical Translational Reference",
            Dom::Rotational => "Mechanical Rotational Reference",
            Dom::Thermal => "Thermal Reference",
            Dom::Three => "Grounded Neutral (Three-Phase)",
            Dom::Magnetic => "Magnetic Reference",
            Dom::Gas => "Absolute Reference (G)",
            Dom::Liquid => "Reservoir (IL)",
            Dom::Frame => "World Frame",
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
];
/// The kind of block behind a path in a library of physical blocks.
pub fn kind_at(path: &str) -> Option<&'static str> {
    let first = path.split('/').next()?.trim();
    if !["fl_lib", "nesl_utility", "rustlab_lib", "ee_lib", "sdl_lib", "sm_lib"].contains(&first) {
        return None;
    }
    let n = super::plain(path.rsplit('/').next()?);
    if let Some(a) = ALSO.iter().find(|a| a.0 == n) {
        return part(a.1).map(|p| p.kind);
    }
    PARTS.iter().find(|p| super::plain(p.lib.rsplit('/').next().unwrap_or("")) == n || super::plain(p.kind) == n).map(|p| p.kind)
}
/// Why a block of the physical libraries is not there, if it belongs to a kind of network that is missing.
pub fn missing(path: &str) -> Option<String> {
    let what = [("(MA)", "Moist air"), ("(TL)", "Thermal liquid"), ("(2P)", "Two-phase fluid")].iter().find(|k| path.trim_end().ends_with(k.0))?.1;
    Some(format!("{what} networks are not supported, so there is no block '{}'. Use gas (G) or isothermal liquid (IL) blocks.", path.rsplit('/').next()?))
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
