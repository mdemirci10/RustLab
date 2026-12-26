//! Aerospace blocks: motion of rigid bodies, the air, sensors, actuators and conversions.
//! Metric units throughout; body axes point forward, to the right and down.
use super::engine::{Lehmer, Rate};
use super::kernel::*;
use super::library::{Param, Spec};
use super::make::Args;
use super::Block;
use crate::interp::Interp;
use crate::value::*;
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

/// A block with the names of its ports. `how` is an expression of the inputs and then all
/// settings, the name of a System object, or empty when the block is written in Rust.
pub struct Def {
    pub spec: Spec,
    pub ins: &'static str,
    pub outs: &'static str,
    pub how: &'static str,
}
pub(super) const fn p(name: &'static str, default: &'static str, label: &'static str) -> Param {
    Param { name, default, label, choices: &[] }
}
pub(super) const fn c(name: &'static str, default: &'static str, label: &'static str, choices: &'static [&'static str]) -> Param {
    Param { name, default, label, choices }
}
#[allow(clippy::too_many_arguments)]
pub const fn d(group: &'static str, kind: &'static str, name: &'static str, size: (f64, f64), about: &'static str, params: &'static [Param], ins: &'static str, outs: &'static str, how: &'static str) -> Def {
    Def { spec: Spec { kind, name, group, about, size, params }, ins, outs, how }
}
/// The library entries alone.
pub const fn specs<const N: usize>(d: &[Def]) -> [Spec; N] {
    let mut o = [d[0].spec; N];
    let mut i = 0;
    while i < N {
        o[i] = d[i].spec;
        i += 1;
    }
    o
}
pub const GROUPS: &[&str] = &[MOT, ENV, FLY, AXS, SEN, UNI];
const MOT: &str = "Aerospace: Motion";
const ENV: &str = "Aerospace: Environment";
const FLY: &str = "Aerospace: Flight Parameters";
const AXS: &str = "Aerospace: Axes and Quaternions";
const SEN: &str = "Aerospace: Sensors and Actuators";
const UNI: &str = "Aerospace: Unit Conversions";
pub const SPECS: [Spec; DEFS.len()] = specs(DEFS);

const ONOFF: &[&str] = &["off", "on"];
const MASS: Param = c("mtype", "Fixed", "Mass type", &["Fixed", "Simple Variable", "Custom Variable"]);
const SIX: &[Param] = &[MASS, p("xme_0", "[0 0 0]", "Initial position in Earth axes (m)"), p("Vm_0", "[0 0 0]", "Initial velocity in body axes (m/s)"), p("eul_0", "[0 0 0]", "Initial roll, pitch and yaw (rad)"), p("pm_0", "[0 0 0]", "Initial body rotation rates (rad/s)"), p("mass", "1.0", "Initial mass (kg)"), p("inertia", "eye(3)", "Inertia (kg*m^2), for fixed mass"), p("mass_e", "0.5", "Empty mass (kg), for simple variable mass"), p("mass_f", "2.0", "Full mass (kg)"), p("inertia_e", "eye(3)", "Empty inertia matrix"), p("inertia_f", "2*eye(3)", "Full inertia matrix")];
const SEQS: &[&str] = &["ZYX", "ZYZ", "ZXY", "ZXZ", "YXZ", "YXY", "YZX", "YZY", "XYZ", "XYX", "XZY", "XZX"];
const SEQ: Param = c("seq", "ZYX", "Rotation order", SEQS);
const FF: Param = p("F", "1/298.257223563", "Flattening");
const RR: Param = p("R", "6378137", "Equatorial radius (m)");
const LL0: Param = p("LL0", "[0 10]", "Initial geodetic latitude and longitude (deg)");
const PSI: Param = p("psi", "0", "Direction of the flat Earth x-axis (degrees clockwise from north)");
const HREF: Param = p("href", "0", "Reference height (m)");
const QUAT: (f64, f64) = (60.0, 50.0);
const WIDE: (f64, f64) = (80.0, 60.0);
const CONV: (f64, f64) = (60.0, 34.0);
const DIAL: (f64, f64) = (70.0, 70.0);
const XI: Param = p("x_initial", "0", "Initial states");
const NOISE: Param = c("noise_on", "off", "Add noise", ONOFF);
const NTS: Param = p("noise_ts", "0.01", "Noise sample time (s)");

pub const DEFS: &[Def] = &[
    d(MOT, "ThreeDOFBody", "3DOF (Body Axes)", (100.0, 110.0), "Motion of a rigid body in a vertical plane.", &[p("Vm_0", "100", "Initial speed (m/s)"), p("theta_0", "0", "Initial attitude (rad)"), p("alpha_0", "0", "Initial incidence (rad)"), p("q_0", "0", "Initial body rotation rate (rad/s)"), p("pos_0", "[0 0]", "Initial position x, z (m)"), p("mass", "1.0", "Mass (kg)"), p("Iyy", "1.0", "Pitch inertia (kg*m^2)"), c("g_in", "Internal", "Gravity source", &["Internal", "External"]), p("g", "9.81", "Acceleration of gravity (m/s^2)")], "Fx,Fz,M,g", "θ,q,dq/dt,Xe Ze,U w,Ax Az", ""),
    d(MOT, "SixDOFEuler", "6DOF (Euler Angles)", (110.0, 140.0), "Motion of a rigid body; attitude as Euler angles, which do not allow a pitch of 90 degrees. Forces must include the weight.", SIX, "F,M", "Ve,Xe,φ θ ψ,DCM,Vb,ω,dω/dt,Ab,Mass", ""),
    d(MOT, "SixDOFQuaternion", "6DOF (Quaternion)", (110.0, 140.0), "Motion of a rigid body in any attitude, kept as a quaternion. Forces must include the weight.", SIX, "F,M", "Ve,Xe,φ θ ψ,DCM,Vb,ω,dω/dt,Ab,Mass", ""),
    d(MOT, "PointMass4", "4th Order Point Mass (Longitudinal)", (90.0, 80.0), "A point mass in a vertical plane; the forces act along the flight path and upwards across it.", &[p("mass", "1.0", "Mass (kg)"), p("gamma_0", "0", "Initial flight path angle (rad)"), p("V_0", "100", "Initial airspeed (m/s)"), p("x_0", "0", "Initial downrange (m)"), p("h_0", "0", "Initial altitude (m)"), p("g", "9.81", "Acceleration of gravity (m/s^2)")], "Fx,Fz", "γ,V,x,h", ""),
    d(MOT, "PointMass6", "6th Order Point Mass (Coordinated Flight)", (90.0, 100.0), "A point mass in space; the forces act along the flight path, to the right and upwards across it.", &[p("mass", "1.0", "Mass (kg)"), p("gamma_0", "0", "Initial flight path angle (rad)"), p("chi_0", "0", "Initial heading (rad)"), p("V_0", "100", "Initial airspeed (m/s)"), p("pos_0", "[0 0]", "Initial north and east position (m)"), p("h_0", "0", "Initial altitude (m)"), p("g", "9.81", "Acceleration of gravity (m/s^2)")], "Fx,Fy,Fz", "γ,χ,V,North,East,h", ""),
    d(MOT, "OrbitPropagator", "Orbit Propagator", (90.0, 60.0), "Path of a satellite around the Earth in inertial axes.", &[c("propagator", "Kepler (unperturbed)", "Propagation", &["Kepler (unperturbed)", "Oblate Earth (J2)"]), c("stateFormat", "Orbital elements", "Initial state given as", &["Orbital elements", "Position and velocity"]), p("semiMajorAxis", "6786000", "Semi-major axis (m)"), p("eccentricity", "0.01", "Eccentricity"), p("inclination", "50", "Inclination (deg)"), p("raan", "95", "Right ascension of the ascending node (deg)"), p("argPeriapsis", "93", "Argument of periapsis (deg)"), p("trueAnomaly", "203", "True anomaly (deg)"), p("inertialPosition", "[3649700 3308200 -4676600]", "Position (m)"), p("inertialVelocity", "[-2750.8 6666.4 2573.4]", "Velocity (m/s)")], "", "X,V", ""),
    d(ENV, "ISAAtmosphere", "ISA Atmosphere Model", WIDE, "International Standard Atmosphere from 0 to 20 km.", &[], "h", "T,a,P,ρ", "@(h) atmosisa(h)"),
    d(ENV, "COESAAtmosphere", "COESA Atmosphere Model", WIDE, "U.S. Standard Atmosphere 1976 up to 84852 m of geopotential height.", &[c("action", "Warning", "Action for heights out of range", &["None", "Warning", "Error"])], "h", "T,a,P,ρ", "@(h,k) atmoscoesa(h,k)"),
    d(ENV, "WGS84Gravity", "WGS84 Gravity Model", WIDE, "Normal gravity of the ellipsoid, downwards, at a height and latitude.", &[c("model", "WGS84 Taylor Series", "Type of gravity model", &["WGS84 Taylor Series", "WGS84 Exact"])], "h,μ", "g", "@(h,m,k) gravitywgs84(h,m,0,erase(k(7:end),' '))"),
    d(ENV, "ZonalGravity", "Zonal Harmonic Gravity Model", WIDE, "Gravity of the Earth with zonal harmonics, at a position fixed to the Earth.", &[p("degree", "2", "Degree (2 to 4)")], "X", "g", "@(x,n) zonal_(x,n)"),
    d(ENV, "DrydenTurbulence", "Dryden Wind Turbulence Model (Continuous)", (100.0, 70.0), "Turbulence shaped by the filters of MIL-F-8785C. Above 2000 feet the intensity is a setting; from 1000 to 2000 feet scales and intensities change linearly.", &[p("W20", "15", "Wind speed at 6 m, which sets the intensity at low altitude (m/s)"), p("Wdeg", "0", "Wind direction at 6 m (degrees clockwise from north)"), p("sigma", "1.5", "Turbulence intensity above 2000 feet (m/s)"), p("Wingspan", "10", "Wingspan (m)"), p("ts", "0.1", "Noise sample time (s)"), p("Seed", "[23341 23342 23343 23344]", "Noise seeds"), c("T_on", "on", "Turbulence on", ONOFF)], "h,V,DCM", "V,ω", ""),
    d(ENV, "DiscreteGust", "Discrete Wind Gust Model", WIDE, "A gust that rises like 1-cos over a distance and then stays.", &[p("t_0", "5", "Gust start time (s)"), p("d_m", "[120 120 80]", "Gust length [dx dy dz] (m)"), p("v_m", "[3.5 3.5 3.0]", "Gust amplitude [ug vg wg] (m/s)")], "V", "V wind", ""),
    d(ENV, "WindShear", "Wind Shear Model", WIDE, "Mean wind that grows with the logarithm of the height, in body axes; constant above 1000 feet.", &[c("phase", "Category C", "Flight phase", &["Category C", "Other"]), p("W20", "15", "Wind speed at 6 m (m/s)"), p("Wdeg", "0", "Wind direction at 6 m (degrees clockwise from north)")], "h,DCM", "V wind", ""),
    d(FLY, "DynamicPressure", "Dynamic Pressure", CONV, "Half of density times speed squared.", &[], "V,ρ", "q", "@(v,r) r*sum(v.^2)/2"),
    d(FLY, "MachNumber", "Mach Number", CONV, "Speed over speed of sound.", &[], "V,a", "Mach", "@(v,a) norm(v)/a"),
    d(FLY, "IncidenceAirspeed", "Incidence & Airspeed", CONV, "Incidence and airspeed from the velocities along x and z of the body.", &[], "U w", "α,V", "@(u) deal(atan2(u(2),u(1)),norm(u))"),
    d(FLY, "IncidenceSideslip", "Incidence, Sideslip, & Airspeed", WIDE, "Incidence, sideslip and airspeed from the velocity in body axes.", &[], "Vb", "α,β,V", "@(u) incidence_(u)"),
    d(FLY, "AeroForces", "Aerodynamic Forces and Moments", (110.0, 90.0), "Forces and moments from coefficients. Moments are taken about the centre of gravity; both centres are positions in body axes. In wind and stability axes the coefficients are drag, side force and lift, and incidence and sideslip are needed.", &[c("in_ax", "Body", "Axes of the coefficients", &["Body", "Stability", "Wind"]), p("S", "1", "Reference area (m^2)"), p("b", "1", "Reference span (m)"), p("cbar", "1", "Reference length (m)")], "Coef,q,CG,CP,α β", "F,M", ""),
    d(FLY, "RelativeRatio", "Relative Ratio", WIDE, "Relative temperature, pressure and density of the air, with stagnation at a Mach number.", &[], "M,γ,T,P,ρ", "θ,δ,σ", "@(m,g,t,p,r) ratios_(m,g,t,p,r)"),
    d(FLY, "AirspeedCorrection", "Ideal Airspeed Correction", WIDE, "Change between true, calibrated and equivalent airspeed.", &[c("in_type", "TAS", "Airspeed input", &["TAS", "CAS", "EAS"]), c("out_type", "CAS", "Airspeed output", &["TAS", "CAS", "EAS"])], "V,a,P", "V", "@(v,a,p,i,o) correctairspeed(v,a,p,i,o)"),
    d(AXS, "AnglesToDCM", "Rotation Angles to Direction Cosine Matrix", CONV, "Three rotations in radians.", &[SEQ], "R1 R2 R3", "DCM", "@(r,s) angle2dcm(r(1),r(2),r(3),s)"),
    d(AXS, "DCMToAngles", "Direction Cosine Matrix to Rotation Angles", CONV, "Three rotations in radians.", &[SEQ], "DCM", "R1 R2 R3", "@(d,s) angles_(d,s)"),
    d(AXS, "AnglesToQuaternion", "Rotation Angles to Quaternions", CONV, "Three rotations in radians.", &[SEQ], "R1 R2 R3", "q", "@(r,s) angle2quat(r(1),r(2),r(3),s)'"),
    d(AXS, "QuaternionToAngles", "Quaternions to Rotation Angles", CONV, "Three rotations in radians.", &[SEQ], "q", "R1 R2 R3", "@(q,s) angles_(quat2dcm(q(:)'),s)"),
    d(AXS, "QuaternionToDCM", "Quaternions to Direction Cosine Matrix", CONV, "The scalar part of the quaternion comes first.", &[], "q", "DCM", "@(q) quat2dcm(q(:)')"),
    d(AXS, "DCMToQuaternion", "Direction Cosine Matrix to Quaternions", CONV, "The scalar part of the quaternion comes first.", &[], "DCM", "q", "@(d) dcm2quat(d)'"),
    d(AXS, "DCMBodyToWind", "Direction Cosine Matrix Body to Wind", CONV, "From incidence and sideslip.", &[], "α β", "DCM", "@(a) dcmbody2wind(a(1),a(2))"),
    d(AXS, "DCMToAlphaBeta", "Direction Cosine Matrix Body to Wind to Alpha and Beta", CONV, "Incidence and sideslip.", &[], "DCM", "α β", "@(d) alphabeta_(d)"),
    d(AXS, "DCMECEFToNED", "Direction Cosine Matrix ECEF to NED", CONV, "From axes fixed to the Earth to north, east and down.", &[], "μ l", "DCM", "@(m) dcmecef2ned(m(1),m(2))"),
    d(AXS, "ECEFToLLA", "ECEF Position to LLA", WIDE, "Geodetic latitude, longitude (degrees) and height.", &[FF, RR], "X", "μ l,h", "@(x,f,r) splitlla_(ecef2lla(x(:)',f,r))"),
    d(AXS, "LLAToECEF", "LLA to ECEF Position", WIDE, "Position in axes fixed to the Earth.", &[FF, RR], "μ l,h", "X", "@(m,h,f,r) lla2ecef([m(1) m(2) h],f,r)'"),
    d(AXS, "FlatEarthToLLA", "Flat Earth to LLA", WIDE, "Good near the reference place only.", &[LL0, PSI, HREF, FF, RR], "Xe", "μ l,h", "@(x,l,p,h,f,r) splitlla_(flat2lla(x(:)',l,p,h,f,r))"),
    d(AXS, "LLAToFlatEarth", "LLA to Flat Earth", WIDE, "Good near the reference place only.", &[LL0, PSI, HREF, FF, RR], "μ l,h", "Xe", "@(m,z,l,p,h,f,r) lla2flat([m(1) m(2) z],l,p,h,f,r)'"),
    d(AXS, "GeocentricToGeodetic", "Geocentric to Geodetic Latitude", CONV, "Latitude in degrees, and distance from the centre of the Earth.", &[FF, RR], "λ,r", "μ", "@(l,d,f,r) geoc2geod(l,d,f,r)"),
    d(AXS, "GeodeticToGeocentric", "Geodetic to Geocentric Latitude", CONV, "Latitude in degrees, and height.", &[FF, RR], "μ,h", "λ,r", "@(l,h,f,r) geod2geoc(l,h,f,r)"),
    d(AXS, "QuaternionConjugate", "Quaternion Conjugate", QUAT, "The vector part changes its sign.", &[], "q", "q'", "@(q) quatconj(q(:)')'"),
    d(AXS, "QuaternionDivision", "Quaternion Division", QUAT, "Inverse of r times q.", &[], "q,r", "q/r", "@(q,r) quatdivide(q(:)',r(:)')'"),
    d(AXS, "QuaternionInverse", "Quaternion Inverse", QUAT, "Inverse of a quaternion.", &[], "q", "inv(q)", "@(q) quatinv(q(:)')'"),
    d(AXS, "QuaternionModulus", "Quaternion Modulus", QUAT, "Length of a quaternion.", &[], "q", "|q|", "@(q) quatmod(q(:)')"),
    d(AXS, "QuaternionMultiplication", "Quaternion Multiplication", QUAT, "Product of quaternions.", &[], "q,r", "q*r", "@(q,r) quatmultiply(q(:)',r(:)')'"),
    d(AXS, "QuaternionNorm", "Quaternion Norm", QUAT, "Sum of the squares of a quaternion.", &[], "q", "norm", "@(q) quatnorm(q(:)')"),
    d(AXS, "QuaternionNormalize", "Quaternion Normalize", QUAT, "Quaternion with length 1.", &[], "q", "q", "@(q) quatnormalize(q(:)')'"),
    d(AXS, "QuaternionRotation", "Quaternion Rotation", QUAT, "A vector in the axes turned by a quaternion.", &[], "q,v", "v'", "@(q,v) quatrotate(q(:)',v(:)')'"),
    d(AXS, "QuaternionInterpolation", "Quaternion Interpolation", QUAT, "Attitude between two others.", &[c("method", "SLERP", "Method", &["SLERP", "LERP", "NLERP"])], "p,q,f", "q", "@(p,q,f,m) quatinterp(p(:)',q(:)',f,m)'"),
    d(SEN, "Accelerometer", "Three-Axis Accelerometer", (100.0, 100.0), "Measured acceleration, gravity excluded, at a place other than the centre of gravity.", &[p("imu", "[0 0 0]", "Location in body axes (m)"), c("dyn_on", "on", "Second-order dynamics", ONOFF), p("w_n", "190", "Natural frequency (rad/s)"), p("zeta", "0.707", "Damping ratio"), p("a_sf", "eye(3)", "Scale factors and cross-coupling"), p("a_bias", "[0 0 0]", "Measurement bias (m/s^2)"), p("a_sat", "[-inf -inf -inf inf inf inf]", "Lower and upper limits (m/s^2)"), NOISE, p("noise_seed", "[23093 23094 23095]", "Noise seeds"), p("noise_pwr", "[0.001 0.001 0.001]", "Noise power ((m/s^2)^2/Hz)"), NTS], "Ab,ω,dω/dt,CG,g", "A meas", ""),
    d(SEN, "Gyroscope", "Three-Axis Gyroscope", (100.0, 60.0), "Measured rotation rates.", &[c("dyn_on", "on", "Second-order dynamics", ONOFF), p("w_n", "190", "Natural frequency (rad/s)"), p("zeta", "0.707", "Damping ratio"), p("g_sf", "eye(3)", "Scale factors and cross-coupling"), p("g_bias", "[0 0 0]", "Measurement bias (rad/s)"), p("g_sens", "[0 0 0]", "Bias for an acceleration of one g (rad/s)"), p("g_sat", "[-inf -inf -inf inf inf inf]", "Lower and upper limits (rad/s)"), NOISE, p("noise_seed", "[23093 23094 23095]", "Noise seeds"), p("noise_pwr", "[0.0001 0.0001 0.0001]", "Noise power ((rad/s)^2/Hz)"), NTS], "ω,G's", "ω meas", ""),
    d(SEN, "IMU", "Three-Axis Inertial Measurement Unit", (110.0, 110.0), "An accelerometer and a gyroscope in one place.", &[p("imu", "[0 0 0]", "Location in body axes (m)"), c("dyn_on", "on", "Second-order dynamics", ONOFF), p("w_n", "190", "Natural frequency of the accelerometer (rad/s)"), p("zeta", "0.707", "Damping ratio of the accelerometer"), p("a_sf", "eye(3)", "Scale factors of the accelerometer"), p("a_bias", "[0 0 0]", "Bias of the accelerometer (m/s^2)"), p("a_sat", "[-inf -inf -inf inf inf inf]", "Limits of the accelerometer (m/s^2)"), p("w_g", "190", "Natural frequency of the gyroscope (rad/s)"), p("zeta_g", "0.707", "Damping ratio of the gyroscope"), p("g_sf", "eye(3)", "Scale factors of the gyroscope"), p("g_bias", "[0 0 0]", "Bias of the gyroscope (rad/s)"), p("g_sens", "[0 0 0]", "Gyroscope bias for one g (rad/s)"), p("g_sat", "[-inf -inf -inf inf inf inf]", "Limits of the gyroscope (rad/s)"), NOISE, p("noise_seed", "[23093 23094 23095 23096 23097 23098]", "Noise seeds"), p("noise_pwr", "[0.001 0.001 0.001 0.0001 0.0001 0.0001]", "Noise power"), NTS], "Ab,ω,dω/dt,CG,g", "A meas,ω meas", ""),
    d(SEN, "LinearActuator", "Linear Second-Order Actuator", WIDE, "An actuator that behaves as a second-order system.", &[p("w_n", "150", "Natural frequency (rad/s)"), p("zeta", "0.7", "Damping ratio"), p("p_0", "0", "Initial position"), p("v_0", "0", "Initial velocity")], "demand", "actual", ""),
    d(SEN, "NonlinearActuator", "Nonlinear Second-Order Actuator", WIDE, "An actuator with limited position and rate.", &[p("w_n", "150", "Natural frequency (rad/s)"), p("zeta", "0.7", "Damping ratio"), p("p_max", "20*pi/180", "Maximum deflection"), p("p_min", "-20*pi/180", "Minimum deflection"), p("r_max", "500*pi/180", "Maximum rate"), p("p_0", "0", "Initial position"), p("v_0", "0", "Initial velocity")], "demand", "actual", ""),
    d(SEN, "TurbofanEngine", "Turbofan Engine System", WIDE, "A simplified engine: thrust falls with the total pressure and the Mach number (delta0*(1-0.49*sqrt(M))) and follows the throttle with a lag. No tables of a real engine are used.", &[p("T_max", "45000", "Maximum sea-level static thrust (N)"), p("tau", "1", "Time constant (s)"), p("sfc", "1e-5", "Thrust specific fuel consumption at sea level (kg/(N*s))"), p("x_0", "0", "Initial throttle")], "Throttle,Mach,h", "Thrust,Fuel", ""),
    d(SEN, "Controller1D", "1D Controller [A(v),B(v),C(v),D(v)]", (110.0, 60.0), "A state-space controller scheduled by one variable. The last dimension of each matrix belongs to the breakpoints.", &[p("A", "reshape([-1 -2],1,1,2)", "A(v)"), p("B", "ones(1,1,2)", "B(v)"), p("C", "ones(1,1,2)", "C(v)"), p("D", "zeros(1,1,2)", "D(v)"), p("AVec", "[0 1]", "Breakpoints of v"), XI], "y,v", "u", ""),
    d(SEN, "Controller2D", "2D Controller [A(v),B(v),C(v),D(v)]", (110.0, 70.0), "A state-space controller scheduled by two variables. The last dimensions of each matrix belong to the breakpoints.", &[p("A", "-ones(1,1,2,2)", "A(v1,v2)"), p("B", "ones(1,1,2,2)", "B(v1,v2)"), p("C", "ones(1,1,2,2)", "C(v1,v2)"), p("D", "zeros(1,1,2,2)", "D(v1,v2)"), p("AVec", "[0 1]", "Breakpoints of v1"), p("BVec", "[0 1]", "Breakpoints of v2"), XI], "y,v1,v2", "u", ""),
    d(SEN, "Controller3D", "3D Controller [A(v),B(v),C(v),D(v)]", (110.0, 80.0), "A state-space controller scheduled by three variables. The last dimensions of each matrix belong to the breakpoints.", &[p("A", "-ones(1,1,2,2,2)", "A(v1,v2,v3)"), p("B", "ones(1,1,2,2,2)", "B(v1,v2,v3)"), p("C", "ones(1,1,2,2,2)", "C(v1,v2,v3)"), p("D", "zeros(1,1,2,2,2)", "D(v1,v2,v3)"), p("AVec", "[0 1]", "Breakpoints of v1"), p("BVec", "[0 1]", "Breakpoints of v2"), p("CVec", "[0 1]", "Breakpoints of v3"), XI], "y,v1,v2,v3", "u", ""),
    d(SEN, "AltimeterIndicator", "Altimeter Indicator", DIAL, "A dial for the altitude in feet.", &[], "h", "", "show"),
    d(SEN, "AirspeedIndicator", "Airspeed Indicator", DIAL, "A dial for the airspeed in knots.", &[p("Limit", "200", "Largest airspeed (knots)")], "V", "", "show"),
    d(SEN, "HeadingIndicator", "Heading Indicator", DIAL, "A compass for the heading in degrees.", &[], "ψ", "", "show"),
    d(SEN, "ArtificialHorizon", "Artificial Horizon", DIAL, "Roll and pitch in degrees.", &[], "φ θ", "", "show"),
    d(UNI, "AccelerationConversion", "Acceleration Conversion", CONV, "Change the unit.", &[c("IU", "ft/s^2", "Initial unit", ACC), c("OU", "m/s^2", "Final unit", ACC)], "u", "y", "@(u,a,b) convacc(u,a,b)"),
    d(UNI, "AngleConversion", "Angle Conversion", CONV, "Change the unit.", &[c("IU", "deg", "Initial unit", ANG), c("OU", "rad", "Final unit", ANG)], "u", "y", "@(u,a,b) convang(u,a,b)"),
    d(UNI, "AngularAccelerationConversion", "Angular Acceleration Conversion", CONV, "Change the unit.", &[c("IU", "deg/s^2", "Initial unit", ANA), c("OU", "rad/s^2", "Final unit", ANA)], "u", "y", "@(u,a,b) convangacc(u,a,b)"),
    d(UNI, "AngularVelocityConversion", "Angular Velocity Conversion", CONV, "Change the unit.", &[c("IU", "deg/s", "Initial unit", ANV), c("OU", "rad/s", "Final unit", ANV)], "u", "y", "@(u,a,b) convangvel(u,a,b)"),
    d(UNI, "DensityConversion", "Density Conversion", CONV, "Change the unit.", &[c("IU", "lbm/ft^3", "Initial unit", DEN), c("OU", "kg/m^3", "Final unit", DEN)], "u", "y", "@(u,a,b) convdensity(u,a,b)"),
    d(UNI, "ForceConversion", "Force Conversion", CONV, "Change the unit.", &[c("IU", "lbf", "Initial unit", FOR), c("OU", "N", "Final unit", FOR)], "u", "y", "@(u,a,b) convforce(u,a,b)"),
    d(UNI, "LengthConversion", "Length Conversion", CONV, "Change the unit.", &[c("IU", "ft", "Initial unit", LEN), c("OU", "m", "Final unit", LEN)], "u", "y", "@(u,a,b) convlength(u,a,b)"),
    d(UNI, "MassConversion", "Mass Conversion", CONV, "Change the unit.", &[c("IU", "lbm", "Initial unit", MAS), c("OU", "kg", "Final unit", MAS)], "u", "y", "@(u,a,b) convmass(u,a,b)"),
    d(UNI, "PressureConversion", "Pressure Conversion", CONV, "Change the unit.", &[c("IU", "psi", "Initial unit", PRE), c("OU", "Pa", "Final unit", PRE)], "u", "y", "@(u,a,b) convpres(u,a,b)"),
    d(UNI, "TemperatureConversion", "Temperature Conversion", CONV, "Change the unit.", &[c("IU", "R", "Initial unit", TEM), c("OU", "K", "Final unit", TEM)], "u", "y", "@(u,a,b) convtemp(u,a,b)"),
    d(UNI, "VelocityConversion", "Velocity Conversion", CONV, "Change the unit.", &[c("IU", "ft/s", "Initial unit", VEL), c("OU", "m/s", "Final unit", VEL)], "u", "y", "@(u,a,b) convvel(u,a,b)"),
];
const ACC: &[&str] = &["ft/s^2", "m/s^2", "km/s^2", "in/s^2", "km/h-s", "mph-s", "G's"];
const ANG: &[&str] = &["deg", "rad", "rev"];
const ANA: &[&str] = &["deg/s^2", "rad/s^2", "rpm/s"];
const ANV: &[&str] = &["deg/s", "rad/s", "rpm"];
const DEN: &[&str] = &["lbm/ft^3", "kg/m^3", "slug/ft^3", "lbm/in^3"];
const FOR: &[&str] = &["lbf", "N"];
const LEN: &[&str] = &["ft", "m", "km", "in", "mi", "naut mi"];
const MAS: &[&str] = &["lbm", "kg", "slug"];
const PRE: &[&str] = &["psi", "Pa", "psf", "atm"];
const TEM: &[&str] = &["K", "F", "C", "R"];
const VEL: &[&str] = &["ft/s", "m/s", "km/s", "in/s", "km/h", "mph", "kts", "ft/min"];

/// The entry of a kind of block of these add-on libraries.
pub fn def(kind: &str) -> Option<&'static Def> {
    static INDEX: std::sync::OnceLock<std::collections::HashMap<&str, &Def>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| DEFS.iter().chain(super::radar::DEFS).map(|d| (d.spec.kind, d)).collect()).get(kind).copied()
}
/// Names of the inputs and outputs as the settings of the block demand them.
pub fn ports(b: &Block) -> Option<(Vec<&'static str>, Vec<&'static str>)> {
    let f = def(&b.kind)?;
    let list = |s: &'static str| if s.is_empty() { vec![] } else { s.split(',').map(|s| s.trim_end_matches('*')).collect::<Vec<_>>() };
    let (mut i, mut o) = (list(f.ins), list(f.outs));
    match (b.kind.as_str(), b.get("mtype")) {
        ("SixDOFEuler" | "SixDOFQuaternion", m) => {
            match m {
                "Simple Variable" => i.push("dm/dt"),
                "Custom Variable" => i.extend(["dm/dt", "m", "dI/dt", "I"]),
                _ => {}
            }
            if m != "Simple Variable" {
                o.pop();
            }
        }
        ("ThreeDOFBody", _) if b.get("g_in") != "External" => drop(i.pop()),
        ("AeroForces", _) if b.get("in_ax") == "Body" => drop(i.pop()),
        _ => {}
    }
    Some((i, o))
}
/// Blocks of which the picture shows the value.
pub fn shows(kind: &str) -> bool {
    def(kind).is_some_and(|d| d.how == "show")
}

type V3 = [f64; 3];
/// By columns, as signals are.
type M3 = [f64; 9];
fn v3(v: &[f64]) -> V3 {
    [v[0], v[1], v[2]]
}
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(k: f64, a: V3) -> V3 {
    a.map(|v| k * v)
}
fn sub(a: V3, b: V3) -> V3 {
    add(a, mul(-1.0, b))
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn apply(m: &M3, v: V3) -> V3 {
    [0, 1, 2].map(|i| m[i] * v[0] + m[i + 3] * v[1] + m[i + 6] * v[2])
}
fn turned(m: &M3) -> M3 {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}
/// x of m x = b.
fn solve(m: &M3, b: V3) -> V3 {
    let (p, q, r) = (v3(&m[..3]), v3(&m[3..]), v3(&m[6..]));
    let d = dot(p, cross(q, r));
    [dot(b, cross(q, r)) / d, dot(p, cross(b, r)) / d, dot(p, cross(q, b)) / d]
}
/// From Earth to body axes, for roll, pitch and yaw.
fn euler(e: V3) -> M3 {
    let ((sf, cf), (st, ct), (sp, cp)) = (e[0].sin_cos(), e[1].sin_cos(), e[2].sin_cos());
    [ct * cp, sf * st * cp - cf * sp, cf * st * cp + sf * sp, ct * sp, sf * st * sp + cf * cp, cf * st * sp - sf * cp, -st, sf * ct, cf * ct]
}
fn quat(q: &[f64]) -> M3 {
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt();
    let (w, x, y, z) = (q[0] / n, q[1] / n, q[2] / n, q[3] / n);
    [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y), 2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x), 2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y)]
}
fn angles(m: &M3) -> V3 {
    [m[7].atan2(m[8]), -m[6].clamp(-1.0, 1.0).asin(), m[3].atan2(m[0])]
}

/// What a block with states knows besides its inputs.
struct Now<'a> {
    t: f64,
    noise: &'a [f64],
}
type Rule = Box<dyn Fn(&Now, &In, &[f64], &mut [f64]) -> R<()>>;
/// Random numbers held between the multiples of a time.
struct Noise {
    ts: f64,
    seeds: Vec<f64>,
    size: Vec<f64>,
    s: Vec<Lehmer>,
    v: Vec<f64>,
    k: f64,
}
/// A block with continuous states, and inputs and outputs of fixed sizes.
struct Flow {
    /// Names and widths of the inputs.
    ins: Vec<(&'static str, usize)>,
    outs: Vec<Vec<usize>>,
    x0: Vec<f64>,
    /// Whether the outputs need the inputs at once.
    direct: bool,
    out: Rule,
    der: Rule,
    /// Keeps the states sound at major steps.
    tidy: Option<Box<dyn Fn(&mut [f64])>>,
    noise: Option<Noise>,
    /// A time at which something happens.
    when: f64,
}
impl Flow {
    fn new(ins: Vec<(&'static str, usize)>, outs: Vec<Vec<usize>>, x0: Vec<f64>, out: impl Fn(&Now, &In, &[f64], &mut [f64]) -> R<()> + 'static, der: impl Fn(&Now, &In, &[f64], &mut [f64]) -> R<()> + 'static) -> Flow {
        Flow { ins, outs, x0, direct: false, out: Box::new(out), der: Box::new(der), tidy: None, noise: None, when: f64::INFINITY }
    }
}
impl Kernel for Flow {
    fn ty(&mut self, _: &mut Interp, _: &[Option<&Ty>]) -> R<Option<Ty>> {
        let mut o: Vec<Ty> = self.outs.iter().map(|d| Ty::new(d.clone(), Class::Double)).collect();
        Ok(Some(if o.len() == 1 { o.remove(0) } else { Ty::parts(o) }))
    }
    fn prepare(&mut self, _: &mut Interp, _: &Ty, u: &[&Ty]) -> R<()> {
        for (t, (n, w)) in u.iter().zip(&self.ins) {
            if t.complex || t.bus.is_some() {
                return err(format!("the input {n} must be a real signal."));
            }
            if t.len() != *w {
                return err_id("Simulink:Engine:Dimensions", format!("the input {n} must have {w} element{}, not {}.", if *w == 1 { "" } else { "s" }, t.len()));
            }
        }
        Ok(())
    }
    fn states(&self) -> usize {
        self.x0.len()
    }
    fn init(&mut self, x: &mut [f64]) {
        x.copy_from_slice(&self.x0);
        if let Some(n) = &mut self.noise {
            (n.s, n.k) = (n.seeds.iter().map(|s| Lehmer(*s)).collect(), -1.0);
        }
    }
    fn feeds(&self, _: usize) -> bool {
        self.direct
    }
    fn held(&self) -> Held {
        Held::Smooth
    }
    fn event(&self, t: f64) -> f64 {
        let n = self.noise.as_ref().map_or(f64::INFINITY, |n| ((t / n.ts + 1e-9).floor() + 1.0) * n.ts);
        if self.when > t { n.min(self.when) } else { n }
    }
    fn output(&mut self, c: &mut Ctx, u: &In, x: &mut [f64], o: &mut [f64]) -> R<()> {
        if c.major {
            if let Some(n) = &mut self.noise {
                let k = (c.t / n.ts + 1e-9).floor();
                while n.k < k {
                    n.v = n.s.iter_mut().zip(&n.size).map(|(s, a)| a * s.normal()).collect();
                    n.k += 1.0;
                }
            }
            if let Some(f) = &self.tidy {
                f(x);
            }
        }
        (self.out)(&Now { t: c.t, noise: self.noise.as_ref().map_or(&[], |n| &n.v) }, u, x, o)
    }
    fn derivative(&mut self, c: &mut Ctx, u: &In, x: &[f64], dx: &mut [f64]) -> R<()> {
        (self.der)(&Now { t: c.t, noise: self.noise.as_ref().map_or(&[], |n| &n.v) }, u, x, dx)
    }
}
/// The nodes of a block: outputs that depend on states only, and others that also need the
/// inputs at once. Each port is the part of one of them, so no false algebraic loops arise.
pub(super) struct Made {
    pub main: Boxed,
    pub late: Option<Boxed>,
    pub order: Vec<(bool, usize)>,
}
impl Made {
    pub fn one(k: impl Kernel + 'static, no: usize) -> Made {
        Made { main: Box::new(k), late: None, order: (0..no).map(|i| (false, i)).collect() }
    }
}
/// Three numbers of a setting.
fn three(a: &mut Args, n: &str) -> R<V3> {
    let v = a.vec(n)?;
    if v.len() != 3 { a.fail(&format!("{n} must have three elements.")) } else { Ok(v3(&v)) }
}
fn nine(a: &mut Args, n: &str) -> R<M3> {
    let t = a.tensor(n)?;
    match <M3>::try_from(t.re) {
        Ok(m) if t.dims == [3, 3] && t.im.is_none() => Ok(m),
        _ => a.fail(&format!("{n} must be a 3-by-3 matrix.")),
    }
}
fn positive(a: &mut Args, n: &str) -> R<f64> {
    let v = a.num(n)?;
    if v > 0.0 && v.is_finite() { Ok(v) } else { a.fail(&format!("{n} must be positive.")) }
}
fn noise(a: &mut Args, ts: &str, seeds: &str, n: usize, size: impl Fn(f64) -> Vec<f64>) -> R<Noise> {
    let (ts, s) = (positive(a, ts)?, a.vec(seeds)?);
    if s.len() != n {
        return a.fail(&format!("{n} noise seeds are needed."));
    }
    let size = size(ts);
    if size.len() != n || size.iter().any(|v| !v.is_finite()) {
        return a.fail(&format!("the noise power needs {n} numbers that are not negative."));
    }
    Ok(Noise { ts, seeds: s, size, s: vec![], v: vec![0.0; n], k: -1.0 })
}

/// The kernels of a block of these libraries.
pub(super) fn make(a: &mut Args, f: &Def, rate: &mut Rate) -> R<Made> {
    let (ins, outs) = ports(a.b).unwrap_or_default();
    let no = outs.len();
    if !f.how.is_empty() && !f.how.starts_with('@') {
        return super::radar::make(a, f, rate);
    }
    if !f.how.is_empty() {
        let mut fixed = vec![];
        for p in f.spec.params {
            fixed.push(if p.choices.is_empty() { a.value(p.name)? } else { a.b.get(p.name).into() });
        }
        let mut k = Calls::formula(a.it, f.how, fixed).map_err(|e| super::engine::from(a.path, e))?;
        k.outs = no;
        return Ok(Made::one(k, no));
    }
    *rate = Rate::Continuous;
    let kind = f.spec.kind;
    match kind {
        "SixDOFEuler" | "SixDOFQuaternion" => six(a, kind == "SixDOFQuaternion", ins),
        "ThreeDOFBody" => {
            let (v, th, al, q0, m, i) = (a.num("Vm_0")?, a.num("theta_0")?, a.num("alpha_0")?, a.num("q_0")?, positive(a, "mass")?, positive(a, "Iyy")?);
            let (pos, g, outside) = (a.vec("pos_0")?, a.num("g")?, ins.len() == 4);
            if pos.len() != 2 {
                return a.fail("pos_0 must have two elements.");
            }
            // States: attitude, rate, position and velocity.
            let acc = move |u: &In, th: f64, q: f64, v: (f64, f64)| {
                let g = if outside { u.at(3, 0) } else { g };
                (u.at(0, 0) / m - q * v.1 - g * th.sin(), u.at(1, 0) / m + q * v.0 + g * th.cos(), u.at(2, 0) / i)
            };
            let w: Vec<_> = ins.iter().map(|n| (*n, 1)).collect();
            let main = Flow::new(w.clone(), vec![vec![1], vec![1], vec![2], vec![2]], vec![th, q0, pos[0], pos[1], v * al.cos(), v * al.sin()], |_, _, x, o| {
                o.copy_from_slice(x);
                Ok(())
            }, move |_, u, x, dx| {
                let (s, c) = x[0].sin_cos();
                let (du, dw, dq) = acc(u, x[0], x[1], (x[4], x[5]));
                dx.copy_from_slice(&[x[1], dq, x[4] * c + x[5] * s, x[5] * c - x[4] * s, du, dw]);
                Ok(())
            });
            let n = ins.len();
            let late = Fun::new(|_| Ok(Ty::parts(vec![Ty::one(), Ty::wide(2)])), move |_, u, o| {
                let x = u.u(n);
                let (du, dw, dq) = acc(u, x[0], x[1], (x[4], x[5]));
                o.copy_from_slice(&[dq, du, dw]);
            });
            Ok(Made { main: Box::new(main), late: Some(Box::new(late)), order: vec![(false, 0), (false, 1), (true, 0), (false, 2), (false, 3), (true, 1)] })
        }
        "PointMass4" => {
            let (m, g) = (positive(a, "mass")?, a.num("g")?);
            let x0 = vec![a.num("gamma_0")?, positive(a, "V_0")?, a.num("x_0")?, a.num("h_0")?];
            Ok(Made::one(Flow::new(vec![("Fx", 1), ("Fz", 1)], vec![vec![1]; 4], x0, |_, _, x, o| {
                o.copy_from_slice(x);
                Ok(())
            }, move |_, u, x, dx| {
                let (s, c) = x[0].sin_cos();
                dx.copy_from_slice(&[(u.at(1, 0) / m - g * c) / x[1], u.at(0, 0) / m - g * s, x[1] * c, x[1] * s]);
                Ok(())
            }), no))
        }
        "PointMass6" => {
            let (m, g, pos) = (positive(a, "mass")?, a.num("g")?, a.vec("pos_0")?);
            if pos.len() != 2 {
                return a.fail("pos_0 must have two elements.");
            }
            let x0 = vec![a.num("gamma_0")?, a.num("chi_0")?, positive(a, "V_0")?, pos[0], pos[1], a.num("h_0")?];
            Ok(Made::one(Flow::new(vec![("Fx", 1), ("Fy", 1), ("Fz", 1)], vec![vec![1]; 6], x0, |_, _, x, o| {
                o.copy_from_slice(x);
                Ok(())
            }, move |_, u, x, dx| {
                let ((s, c), (sx, cx)) = (x[0].sin_cos(), x[1].sin_cos());
                let v = x[2];
                dx.copy_from_slice(&[(u.at(2, 0) / m - g * c) / v, u.at(1, 0) / (m * v * c), u.at(0, 0) / m - g * s, v * c * cx, v * c * sx, v * s]);
                Ok(())
            }), no))
        }
        "OrbitPropagator" => {
            let (r, v) = if a.is("stateFormat", "Orbital elements") {
                let mut e = vec![];
                for n in ["semiMajorAxis", "eccentricity", "inclination", "raan", "argPeriapsis", "trueAnomaly"] {
                    e.push(Value::from(a.num(n)?));
                }
                let x = a.it.call("keplerian2ijk", e, 2).map_err(|e| super::engine::from(a.path, e))?;
                (v3(&x[0].tensor()?.re), v3(&x[1].tensor()?.re))
            } else {
                (three(a, "inertialPosition")?, three(a, "inertialVelocity")?)
            };
            if dot(r, r) == 0.0 || dot(cross(r, v), cross(r, v)) == 0.0 {
                return a.fail("the position and the velocity do not describe an orbit.");
            }
            let outs = vec![vec![3], vec![3]];
            Ok(Made::one(if a.is("propagator", "Oblate Earth (J2)") {
                Flow::new(vec![], outs, [r, v].concat(), |_, _, x, o| {
                    o.copy_from_slice(x);
                    Ok(())
                }, |_, _, x, dx| {
                    let (r, d) = (v3(x), dot(v3(x), v3(x)).sqrt());
                    let (k, z) = (1.5 * J2 * (RE / d) * (RE / d), (r[2] / d) * (r[2] / d));
                    dx[..3].copy_from_slice(&x[3..]);
                    (0..3).for_each(|i| dx[3 + i] = -GM / (d * d * d) * r[i] * (1.0 + k * (if i == 2 { 3.0 } else { 1.0 } - 5.0 * z)));
                    Ok(())
                })
            } else {
                Flow::new(vec![], outs, vec![], move |n, _, _, o| {
                    let (p, q) = kepler(r, v, n.t)?;
                    o.copy_from_slice(&[p, q].concat());
                    Ok(())
                }, |_, _, _, _| Ok(()))
            }, no))
        }
        "DrydenTurbulence" => dryden(a, no),
        "DiscreteGust" => {
            let (t0, len, amp) = (a.num("t_0")?, three(a, "d_m")?, three(a, "v_m")?);
            if len.iter().any(|v| !(*v > 0.0)) {
                return a.fail("the gust lengths must be positive.");
            }
            let mut f = Flow::new(vec![("V", 1)], vec![vec![3]], vec![0.0], move |_, _, x, o| {
                (0..3).for_each(|i| o[i] = amp[i] / 2.0 * (1.0 - (PI * (x[0] / len[i]).clamp(0.0, 1.0)).cos()));
                Ok(())
            }, move |n, u, _, dx| {
                dx[0] = if n.t >= t0 { u.at(0, 0) } else { 0.0 };
                Ok(())
            });
            f.when = t0;
            Ok(Made::one(f, no))
        }
        "WindShear" => {
            let (z0, w, dir) = (if a.is("phase", "Category C") { 0.15 } else { 2.0 }, a.num("W20")?, a.num("Wdeg")?.to_radians());
            let mut f = Flow::new(vec![("h", 1), ("DCM", 9)], vec![vec![3]], vec![], move |_, u, _, o| {
                let h = (u.at(0, 0) / FT).clamp(3.0, 1000.0);
                let s = w * (h / z0).ln() / (20.0 / z0).ln();
                // Wind from the north blows to the south.
                o.copy_from_slice(&apply(&mat(u.u(1)), [-s * dir.cos(), -s * dir.sin(), 0.0]));
                Ok(())
            }, |_, _, _, _| Ok(()));
            f.direct = true;
            Ok(Made::one(f, no))
        }
        "AeroForces" => {
            let (s, b, c) = (a.num("S")?, a.num("b")?, a.num("cbar")?);
            let ax = ["Body", "Stability", "Wind"].iter().position(|n| a.is("in_ax", n)).unwrap_or(0);
            let w = ins.iter().zip([6, 1, 3, 3, 2]).map(|(n, w)| (*n, w)).collect();
            let mut f = Flow::new(w, vec![vec![3], vec![3]], vec![], move |_, u, _, o| {
                let (k, qs) = (u.u(0), u.at(1, 0) * s);
                let (mut f, mut m) = (mul(qs, v3(k)), [qs * b * k[3], qs * c * k[4], qs * b * k[5]]);
                if ax > 0 {
                    let (al, be) = (u.at(4, 0), if ax == 2 { u.at(4, 1) } else { 0.0 });
                    let ((sa, ca), (sb, cb)) = (al.sin_cos(), be.sin_cos());
                    // From wind to body axes.
                    let w = [ca * cb, sb, sa * cb, -ca * sb, cb, -sa * sb, -sa, 0.0, ca];
                    f = apply(&w, [-f[0], f[1], -f[2]]);
                    m = apply(&w, m);
                }
                m = add(m, cross(sub(v3(u.u(3)), v3(u.u(2))), f));
                o.copy_from_slice(&[f, m].concat());
                Ok(())
            }, |_, _, _, _| Ok(()));
            f.direct = true;
            Ok(Made::one(f, no))
        }
        "Accelerometer" | "Gyroscope" | "IMU" => sensor(a, kind, ins, no),
        "LinearActuator" | "NonlinearActuator" => {
            let (w, z) = (positive(a, "w_n")?, a.num("zeta")?);
            let lim = if kind == "LinearActuator" { (f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY) } else { (a.num("p_min")?, a.num("p_max")?, a.num("r_max")?) };
            if !(lim.0 < lim.1 && lim.2 > 0.0) {
                return a.fail("the limits of the actuator are not in order.");
            }
            let x0 = vec![a.num("p_0")?.clamp(lim.0, lim.1), a.num("v_0")?.clamp(-lim.2, lim.2)];
            let mut f = Flow::new(vec![("demand", 1)], vec![vec![1]], x0, move |_, _, x, o| {
                o[0] = x[0].clamp(lim.0, lim.1);
                Ok(())
            }, move |_, u, x, dx| {
                let (p, v) = (x[0], x[1].clamp(-lim.2, lim.2));
                let g = w * w * (u.at(0, 0) - p) - 2.0 * z * w * v;
                let stuck = |a: f64| p >= lim.1 && a > 0.0 || p <= lim.0 && a < 0.0;
                dx[0] = if stuck(v) { 0.0 } else { v };
                dx[1] = if v >= lim.2 && g > 0.0 || v <= -lim.2 && g < 0.0 || v == 0.0 && stuck(g) { 0.0 } else { g };
                Ok(())
            });
            f.tidy = Some(Box::new(move |x| {
                if x[0] >= lim.1 && x[1] > 0.0 || x[0] <= lim.0 && x[1] < 0.0 {
                    x[1] = 0.0;
                }
                (x[0], x[1]) = (x[0].clamp(lim.0, lim.1), x[1].clamp(-lim.2, lim.2));
            }));
            Ok(Made::one(f, no))
        }
        "TurbofanEngine" => {
            let (top, tau, sfc, x0) = (positive(a, "T_max")?, positive(a, "tau")?, a.num("sfc")?, a.num("x_0")?);
            let mut f = Flow::new(vec![("Throttle", 1), ("Mach", 1), ("h", 1)], vec![vec![1], vec![1]], vec![x0.clamp(0.0, 1.0)], move |_, u, x, o| {
                let (m, h) = (u.at(1, 0).max(0.0), u.at(2, 0).clamp(0.0, 20000.0));
                let q = (288.15 - 0.0065 * h.min(11000.0)) / 288.15;
                let e = 9.80665 / (0.0065 * 287.0531);
                let d = q.powf(e) * (9.80665 / (287.0531 * 216.65) * (11000.0 - h).min(0.0)).exp();
                let k = 1.0 + 0.2 * m * m;
                o[0] = top * x[0] * d * k.powf(3.5) * (1.0 - 0.49 * m.sqrt()).max(0.0);
                o[1] = sfc * (q * k).sqrt() * o[0];
                Ok(())
            }, move |_, u, x, dx| {
                dx[0] = (u.at(0, 0).clamp(0.0, 1.0) - x[0]) / tau;
                Ok(())
            });
            f.direct = true;
            Ok(Made::one(f, no))
        }
        _ => scheduled(a, ins, no),
    }
}
const FT: f64 = 0.3048;
const GM: f64 = 3.986004418e14;
const RE: f64 = 6378136.3;
const J2: f64 = 0.0010826269;
fn mat(v: &[f64]) -> M3 {
    let mut m = [0.0; 9];
    m.copy_from_slice(&v[..9]);
    m
}

fn six(a: &mut Args, by_quat: bool, ins: Vec<&'static str>) -> R<Made> {
    let how = ["Fixed", "Simple Variable", "Custom Variable"].iter().position(|n| a.is("mtype", n)).unwrap_or(0);
    let (x, v, e, w, m0) = (three(a, "xme_0")?, three(a, "Vm_0")?, three(a, "eul_0")?, three(a, "pm_0")?, positive(a, "mass")?);
    let (fixed, me, mf, ie, full) = if how == 1 { ([0.0; 9], positive(a, "mass_e")?, positive(a, "mass_f")?, nine(a, "inertia_e")?, nine(a, "inertia_f")?) } else { (if how == 0 { nine(a, "inertia")? } else { [0.0; 9] }, 0.0, 1.0, [0.0; 9], [0.0; 9]) };
    let det = |m: &M3| dot(v3(m), cross(v3(&m[3..]), v3(&m[6..])));
    if how == 0 && det(&fixed) == 0.0 || how == 1 && (det(&ie) == 0.0 || det(&full) == 0.0) {
        return a.fail("the inertia matrix is singular.");
    }
    if how == 1 && !(me < mf && (me..=mf).contains(&m0)) {
        return a.fail("the initial mass must be between the empty and the full mass.");
    }
    let mut x0 = [x, v, w].concat();
    if by_quat {
        // Turns about z, y and x, one after the other.
        let ((sf, cf), (st, ct), (sp, cp)) = ((e[0] / 2.0).sin_cos(), (e[1] / 2.0).sin_cos(), (e[2] / 2.0).sin_cos());
        x0.extend([cp * ct * cf + sp * st * sf, cp * ct * sf - sp * st * cf, cp * st * cf + sp * ct * sf, sp * ct * cf - cp * st * sf]);
    } else {
        x0.extend(e);
    }
    let na = x0.len();
    if how == 1 {
        x0.push(m0);
    }
    // Rates of the velocity and the rotation, both in body axes.
    let acc = Rc::new(move |u: &In, v: V3, w: V3, mass: f64| -> R<(V3, V3)> {
        let (mut m, mut i, mut di) = (m0, fixed, [0.0; 9]);
        if how == 1 {
            let k = (mass - me) / (mf - me);
            let flows = !(mass <= me && u.at(2, 0) < 0.0 || mass >= mf && u.at(2, 0) > 0.0);
            m = mass;
            for n in 0..9 {
                i[n] = ie[n] + k * (full[n] - ie[n]);
                di[n] = if flows { (full[n] - ie[n]) / (mf - me) * u.at(2, 0) } else { 0.0 };
            }
        } else if how == 2 {
            (m, di, i) = (u.at(3, 0), mat(u.u(4)), mat(u.u(5)));
            if !(m > 0.0) {
                return err("the mass must be positive.");
            }
        }
        let dv = sub(mul(1.0 / m, v3(u.u(0))), cross(w, v));
        let dw = solve(&i, sub(sub(v3(u.u(1)), cross(w, apply(&i, w))), apply(&di, w)));
        if dw.iter().any(|v| !v.is_finite()) {
            return err("the inertia matrix is singular.");
        }
        Ok((dv, dw))
    });
    let widths: Vec<_> = ins.iter().zip([3, 3, 1, 1, 9, 9]).map(|(n, w)| (*n, w)).collect();
    let mut outs = vec![vec![3], vec![3], vec![3], vec![3, 3], vec![3], vec![3]];
    if how == 1 {
        outs.push(vec![1]);
    }
    let att = move |x: &[f64]| if by_quat { quat(&x[9..13]) } else { euler(v3(&x[9..])) };
    let f = acc.clone();
    let mut main = Flow::new(widths, outs, x0, move |_, _, x, o| {
        let d = att(x);
        o[..3].copy_from_slice(&apply(&turned(&d), v3(&x[3..])));
        o[3..6].copy_from_slice(&x[..3]);
        o[6..9].copy_from_slice(&if by_quat { angles(&d) } else { v3(&x[9..]) });
        o[9..18].copy_from_slice(&d);
        o[18..24].copy_from_slice(&x[3..9]);
        if how == 1 {
            o[24] = x[na];
        }
        Ok(())
    }, move |_, u, x, dx| {
        let (v, w) = (v3(&x[3..]), v3(&x[6..]));
        let (dv, dw) = f(u, v, w, if how == 1 { x[na] } else { 0.0 })?;
        dx[..3].copy_from_slice(&apply(&turned(&att(x)), v));
        dx[3..6].copy_from_slice(&dv);
        dx[6..9].copy_from_slice(&dw);
        let [p, q, r] = w;
        if by_quat {
            let s = &x[9..13];
            // The last term brings the length back to 1.
            let k = 1.0 - s.iter().map(|v| v * v).sum::<f64>();
            for (i, r) in [-(s[1] * p + s[2] * q + s[3] * r), s[0] * p + s[2] * r - s[3] * q, s[0] * q + s[3] * p - s[1] * r, s[0] * r + s[1] * q - s[2] * p].into_iter().enumerate() {
                dx[9 + i] = r / 2.0 + k * s[i];
            }
        } else {
            let ((sf, cf), (st, ct)) = (x[9].sin_cos(), x[10].sin_cos());
            if ct.abs() < 1e-9 {
                return err("the pitch reached 90 degrees, where Euler angles fail. Use 6DOF (Quaternion).");
            }
            let y = (q * sf + r * cf) / ct;
            dx[9..12].copy_from_slice(&[p + y * st, q * cf - r * sf, y]);
        }
        if how == 1 {
            let d = u.at(2, 0);
            dx[na] = if x[na] <= me && d < 0.0 || x[na] >= mf && d > 0.0 { 0.0 } else { d };
        }
        Ok(())
    });
    if how == 1 {
        main.tidy = Some(Box::new(move |x| x[na] = x[na].clamp(me, mf)));
    }
    let n = ins.len();
    let late = Fun::checked(|_| Ok(Ty::parts(vec![Ty::wide(3), Ty::wide(3)])), move |_, u, o| {
        let x = u.u(n);
        let (dv, dw) = acc(u, v3(&x[18..]), v3(&x[21..]), if how == 1 { x[24] } else { 0.0 })?;
        o.copy_from_slice(&[dw, dv].concat());
        Ok(())
    });
    let mut order: Vec<_> = (0..6).map(|i| (false, i)).collect();
    order.extend([(true, 0), (true, 1)]);
    if how == 1 {
        order.push((false, 6));
    }
    Ok(Made { main: Box::new(main), late: Some(Box::new(late)), order })
}

/// Position and velocity on an orbit without disturbances after a time, by universal variables.
fn kepler(r: V3, v: V3, t: f64) -> R<(V3, V3)> {
    let (d, k) = (dot(r, r).sqrt(), GM.sqrt());
    let (al, rv) = (2.0 / d - dot(v, v) / GM, dot(r, v) / k);
    let t = if al > 0.0 { t % (TAU / (k * al.powf(1.5))) } else { t };
    // Stumpff functions.
    let cs = |z: f64| {
        if z > 1e-3 {
            let s = z.sqrt();
            ((1.0 - s.cos()) / z, (s - s.sin()) / (s * z))
        } else if z < -1e-3 {
            let s = (-z).sqrt();
            ((1.0 - s.cosh()) / z, (s.sinh() - s) / (-z * s))
        } else {
            (0.5 - z / 24.0 + z * z / 720.0, 1.0 / 6.0 - z / 120.0 + z * z / 5040.0)
        }
    };
    // The time grows with x, so halving helps whenever a step of Newton leaves the bounds.
    let time = |x: f64| {
        let (c, s) = cs(al * x * x);
        (rv * x * x * c + (1.0 - al * d) * x * x * x * s + d * x, x * x * c + rv * x * (1.0 - al * x * x * s) + d * (1.0 - al * x * x * c), c, s)
    };
    let goal = k * t;
    let mut hi = (goal / d).abs().max(1.0) * t.signum();
    while t != 0.0 && (time(hi).0 - goal) * t.signum() < 0.0 {
        hi *= 2.0;
        if !hi.is_finite() {
            return err("the orbit cannot be computed.");
        }
    }
    let (mut lo, mut x) = (0.0, if al > 0.0 { goal * al } else { hi / 2.0 });
    for _ in 0..200 {
        let (f, slope, ..) = time(x);
        if ((f - goal) * t.signum()) < 0.0 { lo = x } else { hi = x }
        let mut n = x - (f - goal) / slope;
        if !(n >= lo.min(hi) && n <= lo.max(hi)) {
            n = (lo + hi) / 2.0;
        }
        let done = (n - x).abs() <= 1e-15 * x.abs();
        x = n;
        if done {
            break;
        }
    }
    let (_, e, c, s) = time(x);
    let p = add(mul(1.0 - x * x * c / d, r), mul(t - x * x * x * s / k, v));
    let (fd, gd) = (k / (e * d) * x * (al * x * x * s - 1.0), 1.0 - x * x * c / e);
    Ok((p, add(mul(fd, r), mul(gd, v))))
}

fn dryden(a: &mut Args, no: usize) -> R<Made> {
    let (w20, dir, high, b, on) = (a.num("W20")?, a.num("Wdeg")?.to_radians(), a.num("sigma")?, positive(a, "Wingspan")?, a.b.on("T_on"));
    let n = noise(a, "ts", "Seed", 4, |ts| vec![(PI / ts).sqrt(); 4])?;
    // Scales and intensities along the flight, across and upwards; and how far the axes are those of the body.
    let scale = move |h: f64| {
        let h = (h / FT).max(10.0);
        let low = |h: f64| {
            let k = 0.177 + 0.000823 * h;
            let (l, s) = (h / k.powf(1.2) * FT, 0.1 * w20);
            ([l, l, h * FT], [s / k.powf(0.4), s / k.powf(0.4), s])
        };
        let (l, s) = low(h.min(1000.0));
        let f = ((h - 1000.0) / 1000.0).clamp(0.0, 1.0);
        (l.map(|l| l + f * (1750.0 * FT - l)), s.map(|s| s + f * (high - s)), f)
    };
    // The outputs of the filters for u, v and w.
    let gusts = move |x: &[f64], l: V3, s: V3, v: f64| -> V3 {
        let k = |i: usize| s[i] * (l[i] / (PI * v)).sqrt();
        let r = 3f64.sqrt();
        [k(0) * 2f64.sqrt() * x[0], k(1) * (x[2] + r * (x[1] - x[2])), k(2) * (x[4] + r * (x[3] - x[4]))]
    };
    let mut f = Flow::new(vec![("h", 1), ("V", 1), ("DCM", 9)], vec![vec![3], vec![3]], vec![0.0; 8], move |_, u, x, o| {
        if !on {
            o.fill(0.0);
            return Ok(());
        }
        let v = u.at(1, 0).max(0.1);
        let (l, s, f) = scale(u.at(0, 0));
        let g = gusts(x, l, s, v);
        let (ce, se) = (dir.cos(), dir.sin());
        // Near the ground the axes follow the mean wind.
        let to = |v: V3| add(mul(1.0 - f, apply(&mat(u.u(2)), [ce * v[0] - se * v[1], se * v[0] + ce * v[1], v[2]])), mul(f, v));
        let kp = s[2] * (0.8 / v).sqrt() * (PI / (4.0 * b)).powf(1.0 / 6.0) / l[2].cbrt();
        let w = [kp * x[5], (g[2] / v - x[6]) * PI * v / (4.0 * b), -(g[1] / v - x[7]) * PI * v / (3.0 * b)];
        o.copy_from_slice(&[to(g), to(w)].concat());
        Ok(())
    }, move |n, u, x, dx| {
        let v = u.at(1, 0).max(0.1);
        let (l, s, _) = scale(u.at(0, 0));
        let g = gusts(x, l, s, v);
        let z = n.noise;
        let k = l.map(|l| v / l);
        dx.copy_from_slice(&[(z[0] - x[0]) * k[0], (z[1] - x[1]) * k[1], (x[1] - x[2]) * k[1], (z[2] - x[3]) * k[2], (x[3] - x[4]) * k[2], (z[3] - x[5]) * PI * v / (4.0 * b), (g[2] / v - x[6]) * PI * v / (4.0 * b), (g[1] / v - x[7]) * PI * v / (3.0 * b)]);
        Ok(())
    });
    (f.noise, f.direct) = (Some(n), true);
    Ok(Made::one(f, no))
}

fn sensor(a: &mut Args, kind: &str, ins: Vec<&'static str>, no: usize) -> R<Made> {
    let (acc, gyr) = (kind != "Gyroscope", kind != "Accelerometer");
    let lim = |a: &mut Args, n: &str| -> R<Vec<f64>> {
        let v = a.vec(n)?;
        if v.len() != 6 || (0..3).any(|i| !(v[i] <= v[i + 3])) { a.fail(&format!("{n} needs three lower and three upper limits.")) } else { Ok(v) }
    };
    // Each instrument: scale, bias, limits, frequency and damping.
    let mut parts = vec![];
    let at = if acc { three(a, "imu")? } else { [0.0; 3] };
    if acc {
        parts.push((nine(a, "a_sf")?, three(a, "a_bias")?, lim(a, "a_sat")?, positive(a, "w_n")?, a.num("zeta")?));
    }
    let sens = if gyr { three(a, "g_sens")? } else { [0.0; 3] };
    if gyr {
        let (w, z) = if acc { ("w_g", "zeta_g") } else { ("w_n", "zeta") };
        parts.push((nine(a, "g_sf")?, three(a, "g_bias")?, lim(a, "g_sat")?, positive(a, w)?, a.num(z)?));
    }
    let n = 3 * parts.len();
    let slow = a.b.on("dyn_on");
    let noise = if a.b.on("noise_on") {
        let p = a.vec("noise_pwr")?;
        Some(noise(a, "noise_ts", "noise_seed", n, |ts| p.iter().map(|p| (p / ts).sqrt()).collect())?)
    } else {
        None
    };
    let parts = Rc::new(parts);
    // What the instruments aim at, before their own dynamics.
    let q = parts.clone();
    let goal = Rc::new(move |u: &In| -> Vec<f64> {
        let mut o = vec![];
        let mut g = [0.0; 3];
        if acc {
            let (w, r) = (v3(u.u(1)), sub(at, v3(u.u(3))));
            let f = sub(add(v3(u.u(0)), add(cross(w, cross(w, r)), cross(v3(u.u(2)), r))), v3(u.u(4)));
            g = mul(1.0 / 9.80665, f);
            o.extend(add(apply(&q[0].0, f), q[0].1));
        }
        if gyr {
            let (w, g) = if acc { (v3(u.u(1)), g) } else { (v3(u.u(0)), v3(u.u(1))) };
            let p = &q[q.len() - 1];
            o.extend(add(add(apply(&p.0, w), p.1), [sens[0] * g[0], sens[1] * g[1], sens[2] * g[2]]));
        }
        o
    });
    let (f, q) = (goal.clone(), parts.clone());
    let w = ins.iter().map(|n| (*n, 3)).collect();
    let mut k = Flow::new(w, vec![vec![3]; parts.len()], vec![0.0; if slow { 2 * n } else { 0 }], move |e, u, x, o| {
        if slow { o.copy_from_slice(&x[..n]) } else { o.copy_from_slice(&f(u)) }
        for (i, o) in o.iter_mut().enumerate() {
            let l = &q[i / 3].2;
            *o = (*o + e.noise.get(i).copied().unwrap_or(0.0)).clamp(l[i % 3], l[i % 3 + 3]);
        }
        Ok(())
    }, move |_, u, x, dx| {
        for (i, g) in goal(u).into_iter().enumerate().filter(|_| slow) {
            let (w, z) = (parts[i / 3].3, parts[i / 3].4);
            (dx[i], dx[n + i]) = (x[n + i], w * w * (g - x[i]) - 2.0 * z * w * x[n + i]);
        }
        Ok(())
    });
    (k.noise, k.direct) = (noise, !slow);
    Ok(Made::one(k, no))
}

/// A linear controller whose matrices are interpolated between breakpoints.
fn scheduled(a: &mut Args, ins: Vec<&'static str>, no: usize) -> R<Made> {
    let nv = ins.len() - 1;
    let mut grid = vec![];
    for n in &["AVec", "BVec", "CVec"][..nv] {
        let v = a.vec(n)?;
        if v.windows(2).any(|w| !(w[1] > w[0])) {
            return a.fail("the breakpoints must increase.");
        }
        grid.push(v);
    }
    let mut m = vec![];
    for n in ["A", "B", "C", "D"] {
        let t = a.tensor(n)?;
        if t.im.is_some() || (0..nv).any(|k| t.dims.get(2 + k).copied().unwrap_or(1) != grid[k].len()) || t.dims.len() > 2 + nv {
            return a.fail(&format!("the last dimensions of {n} must match the breakpoints."));
        }
        m.push(t);
    }
    let (n, nu, ny) = (m[0].dims[0], m[1].dims[1], m[2].dims[0]);
    if [(0, n, n), (1, n, nu), (2, ny, n), (3, ny, nu)].iter().any(|(k, r, c)| m[*k].dims[..2] != [*r, *c]) {
        return a.fail("the sizes of A, B, C and D do not match.");
    }
    let x0 = a.vec("x_initial")?;
    let x0 = a.fit(x0, n)?;
    let direct = m[3].re.iter().any(|v| *v != 0.0);
    // Corners around the present values and their weights; outside the last breakpoint counts.
    let corners = move |u: &In| {
        let mut c = vec![(0, 1.0)];
        let mut step = 1;
        for (k, g) in grid.iter().enumerate() {
            let v = u.at(1 + k, 0).clamp(g[0], g[g.len() - 1]);
            let i = g.partition_point(|b| *b <= v).clamp(1, g.len().max(2) - 1) - 1;
            let f = if g.len() > 1 { (v - g[i]) / (g[i + 1] - g[i]) } else { 0.0 };
            c = c.into_iter().flat_map(|(at, w)| [(at + i * step, w * (1.0 - f)), (at + (i + 1) * step, w * f)]).filter(|c| c.1 != 0.0).collect();
            step *= g.len();
        }
        c
    };
    // o += M(v) x.
    let m = Rc::new(m);
    let run = Rc::new(move |k: usize, u: &In, x: &[f64], o: &mut [f64]| {
        let (r, c) = (m[k].dims[0], m[k].dims[1]);
        for (at, w) in corners(u) {
            for j in 0..c {
                (0..r).for_each(|i| o[i] += w * m[k].re[at * r * c + j * r + i] * x[j]);
            }
        }
    });
    let f = run.clone();
    let w = ins.iter().enumerate().map(|(k, n)| (*n, if k == 0 { nu } else { 1 })).collect();
    let mut k = Flow::new(w, vec![vec![ny]], x0, move |_, u, x, o| {
        o.fill(0.0);
        f(2, u, x, o);
        if direct {
            f(3, u, u.u(0), o);
        }
        Ok(())
    }, move |_, u, x, dx| {
        dx.fill(0.0);
        run(0, u, x, dx);
        run(1, u, u.u(0), dx);
        Ok(())
    });
    // C depends on the scheduling variables.
    k.direct = true;
    Ok(Made::one(k, no))
}
