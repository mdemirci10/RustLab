//! Units of physical quantities. Inside a network everything is in SI units.
use crate::value::{err_id, R};

/// Powers of m, kg, s, A and K. An angle has no unit.
pub type Dims = [i32; 5];
/// `value * factor + offset` is the value in SI units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unit {
    pub factor: f64,
    pub offset: f64,
    pub dims: Dims,
}
const ONE: Unit = Unit { factor: 1.0, offset: 0.0, dims: [0; 5] };
impl Unit {
    fn times(self, b: Unit, sign: i32) -> Unit {
        let mut dims = self.dims;
        dims.iter_mut().zip(b.dims).for_each(|(a, b)| *a += sign * b);
        Unit { factor: self.factor * b.factor.powi(sign), offset: 0.0, dims }
    }
    fn pow(self, n: i32) -> Unit {
        Unit { factor: self.factor.powi(n), offset: 0.0, dims: self.dims.map(|d| d * n) }
    }
}
/// Name, factor, dimensions, and whether prefixes such as `k` go with it.
const BASE: &[(&str, f64, Dims, bool)] = &[
    ("m", 1.0, [1, 0, 0, 0, 0], true),
    ("in", 0.0254, [1, 0, 0, 0, 0], false),
    ("ft", 0.3048, [1, 0, 0, 0, 0], false),
    ("mi", 1609.344, [1, 0, 0, 0, 0], false),
    ("g", 1e-3, [0, 1, 0, 0, 0], true),
    ("t", 1e3, [0, 1, 0, 0, 0], false),
    ("lbm", 0.45359237, [0, 1, 0, 0, 0], false),
    ("s", 1.0, [0, 0, 1, 0, 0], true),
    ("min", 60.0, [0, 0, 1, 0, 0], false),
    ("hr", 3600.0, [0, 0, 1, 0, 0], false),
    ("h", 3600.0, [0, 0, 1, 0, 0], false),
    ("d", 86400.0, [0, 0, 1, 0, 0], false),
    ("A", 1.0, [0, 0, 0, 1, 0], true),
    ("K", 1.0, [0, 0, 0, 0, 1], false),
    ("degC", 1.0, [0, 0, 0, 0, 1], false),
    ("degF", 5.0 / 9.0, [0, 0, 0, 0, 1], false),
    ("degR", 5.0 / 9.0, [0, 0, 0, 0, 1], false),
    ("deltaK", 1.0, [0, 0, 0, 0, 1], false),
    ("deltadegC", 1.0, [0, 0, 0, 0, 1], false),
    ("rad", 1.0, [0; 5], true),
    ("deg", std::f64::consts::PI / 180.0, [0; 5], false),
    ("rev", std::f64::consts::TAU, [0; 5], false),
    ("rpm", std::f64::consts::TAU / 60.0, [0, 0, -1, 0, 0], false),
    ("Hz", 1.0, [0, 0, -1, 0, 0], true),
    ("N", 1.0, [1, 1, -2, 0, 0], true),
    ("lbf", 4.4482216152605, [1, 1, -2, 0, 0], false),
    ("J", 1.0, [2, 1, -2, 0, 0], true),
    ("Wh", 3600.0, [2, 1, -2, 0, 0], true),
    ("W", 1.0, [2, 1, -3, 0, 0], true),
    ("HP", 745.6998715822702, [2, 1, -3, 0, 0], false),
    ("Pa", 1.0, [-1, 1, -2, 0, 0], true),
    ("bar", 1e5, [-1, 1, -2, 0, 0], true),
    ("psi", 6894.757293168361, [-1, 1, -2, 0, 0], false),
    ("atm", 101325.0, [-1, 1, -2, 0, 0], false),
    ("l", 1e-3, [3, 0, 0, 0, 0], true),
    ("L", 1e-3, [3, 0, 0, 0, 0], true),
    ("gal", 0.003785411784, [3, 0, 0, 0, 0], false),
    ("lpm", 1e-3 / 60.0, [3, 0, -1, 0, 0], false),
    ("gpm", 0.003785411784 / 60.0, [3, 0, -1, 0, 0], false),
    ("cSt", 1e-6, [2, 0, -1, 0, 0], false),
    ("cP", 1e-3, [-1, 1, -1, 0, 0], false),
    ("V", 1.0, [2, 1, -3, -1, 0], true),
    ("C", 1.0, [0, 0, 1, 1, 0], true),
    ("Ah", 3600.0, [0, 0, 1, 1, 0], true),
    ("Ohm", 1.0, [2, 1, -3, -2, 0], true),
    ("S", 1.0, [-2, -1, 3, 2, 0], true),
    ("F", 1.0, [-2, -1, 4, 2, 0], true),
    ("H", 1.0, [2, 1, -2, -2, 0], true),
    ("Wb", 1.0, [2, 1, -2, -1, 0], true),
    ("T", 1.0, [0, 1, -2, -1, 0], true),
];
const PREFIX: &[(char, f64)] = &[('T', 1e12), ('G', 1e9), ('M', 1e6), ('k', 1e3), ('d', 0.1), ('c', 0.01), ('m', 1e-3), ('u', 1e-6), ('n', 1e-9), ('p', 1e-12)];

fn named(s: &str) -> Option<Unit> {
    let find = |n: &str, pre: bool| BASE.iter().find(|b| b.0 == n && (b.3 || !pre)).map(|b| Unit { factor: b.1, offset: 0.0, dims: b.2 });
    find(s, false).or_else(|| {
        let c = s.chars().next()?;
        let p = PREFIX.iter().find(|p| p.0 == c)?;
        let u = find(&s[c.len_utf8()..], true)?;
        Some(Unit { factor: u.factor * p.1, ..u })
    })
}
/// The unit a text such as `N*m/(rad/s)` stands for.
pub fn unit(text: &str) -> R<Unit> {
    let t = text.trim();
    let bad = || err_id("physmod:common:units:InvalidUnit", format!("'{text}' is not a unit this version knows."));
    match t {
        "degC" => return Ok(Unit { offset: 273.15, ..named(t).unwrap() }),
        "degF" => return Ok(Unit { offset: 459.67 * 5.0 / 9.0, ..named(t).unwrap() }),
        "" => return Ok(ONE),
        _ => {}
    }
    let c: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
    let mut k = 0;
    match product(&c, &mut k, 0) {
        Some(u) if k == c.len() && u.factor.is_finite() && u.factor > 0.0 => Ok(u),
        _ => bad(),
    }
}
fn product(c: &[char], k: &mut usize, depth: usize) -> Option<Unit> {
    let mut u = factor(c, k, depth)?;
    while let Some(o @ ('*' | '/')) = c.get(*k) {
        *k += 1;
        u = u.times(factor(c, k, depth)?, if *o == '*' { 1 } else { -1 });
    }
    Some(u)
}
fn factor(c: &[char], k: &mut usize, depth: usize) -> Option<Unit> {
    let start = *k;
    let mut u = if c.get(*k) == Some(&'(') && depth < 20 {
        *k += 1;
        let u = product(c, k, depth + 1)?;
        if c.get(*k) != Some(&')') {
            return None;
        }
        *k += 1;
        u
    } else {
        while c.get(*k).is_some_and(|c| c.is_ascii_alphabetic()) {
            *k += 1;
        }
        if *k == start {
            // Only 1 is a number that makes sense here, as in 1/Ohm.
            if c.get(*k) != Some(&'1') {
                return None;
            }
            *k += 1;
            ONE
        } else {
            named(&c[start..*k].iter().collect::<String>())?
        }
    };
    if c.get(*k) == Some(&'^') {
        *k += 1;
        let s = *k;
        *k += (c.get(*k) == Some(&'-')) as usize;
        while c.get(*k).is_some_and(|c| c.is_ascii_digit()) {
            *k += 1;
        }
        u = u.pow(c[s..*k].iter().collect::<String>().parse().ok().filter(|n: &i32| n.abs() <= 9)?);
    }
    Some(u)
}

/// Units offered for a quantity, by its default unit.
const OFFERS: &[&[&str]] = &[
    &["V", "mV", "kV", "uV"],
    &["A", "mA", "uA", "kA"],
    &["Ohm", "mOhm", "kOhm", "MOhm"],
    &["1/Ohm", "S", "mS", "uS"],
    &["F", "mF", "uF", "nF", "pF"],
    &["H", "mH", "uH", "nH"],
    &["Hz", "kHz", "MHz", "GHz"],
    &["rad", "deg", "rev"],
    &["rad/s", "rpm", "deg/s", "rev/s"],
    &["rad/s^2", "deg/s^2"],
    &["m", "cm", "mm", "um", "km", "in", "ft"],
    &["m/s", "mm/s", "km/hr", "ft/s", "mi/hr"],
    &["m/s^2", "ft/s^2"],
    &["kg", "g", "t", "lbm"],
    &["kg*m^2", "g*cm^2", "lbm*in^2"],
    &["N", "kN", "mN", "lbf"],
    &["N*m", "mN*m", "kN*m", "lbf*ft"],
    &["N/m", "N/mm", "kN/m", "lbf/in"],
    &["N/(m/s)", "N/(mm/s)", "kN/(m/s)"],
    &["N*m/rad", "N*m/deg"],
    &["N*m/(rad/s)", "N*m/rpm", "N*m/(deg/s)"],
    &["V/(rad/s)", "V/rpm", "N*m/A"],
    &["V/(m/s)", "N/A"],
    &["K", "degC", "degF"],
    &["W", "kW", "mW", "HP"],
    &["J", "kJ", "Wh", "kWh"],
    &["J/(kg*K)", "kJ/(kg*K)"],
    &["W/(m*K)", "mW/(m*K)"],
    &["W/(m^2*K)", "kW/(m^2*K)"],
    &["W/(m^2*K^4)"],
    &["m^2", "cm^2", "mm^2", "in^2"],
    &["m^3", "l", "cm^3", "mm^3"],
    &["m^3/s", "lpm", "l/s", "gpm"],
    &["Pa", "kPa", "MPa", "bar", "psi", "atm"],
    &["Pa/(m^3/s)", "bar/lpm"],
    &["kg/m^3", "g/cm^3"],
    &["A*hr", "mA*hr", "C"],
    &["s", "ms", "us", "min", "hr"],
];
pub fn offers(unit: &str) -> &'static [&'static str] {
    OFFERS.iter().copied().find(|o| o[0] == unit).unwrap_or(&[])
}
/// The usual unit with these dimensions, for messages and logs.
pub fn name_of(d: Dims) -> String {
    if d == [0; 5] {
        return "1".into();
    }
    if let Some(o) = OFFERS.iter().find(|o| unit(o[0]).is_ok_and(|u| u.dims == d && u.factor == 1.0)) {
        return o[0].into();
    }
    let n = ["m", "kg", "s", "A", "K"];
    n.iter().zip(d).filter(|x| x.1 != 0).map(|(n, p)| if p == 1 { n.to_string() } else { format!("{n}^{p}") }).collect::<Vec<_>>().join("*")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_convert() {
        let f = |s: &str| unit(s).unwrap().factor;
        let near = |a: f64, b: f64| assert!((a - b).abs() <= 1e-12 * b.abs(), "{a} {b}");
        near(f("mV"), 1e-3);
        near(f("kOhm"), 1e3);
        near(f("uF"), 1e-6);
        near(f("mm/s"), 1e-3);
        near(f("rpm"), 0.10471975511965977);
        near(f("N*m/(rad/s)"), 1.0);
        near(f("km/hr"), 1.0 / 3.6);
        near(f("1/Ohm"), 1.0);
        near(f("W/(m^2*K^4)"), 1.0);
        near(f("lbf*ft"), 1.3558179483314004);
        assert_eq!(unit("degC").unwrap().offset, 273.15);
        assert_eq!(unit("N*m/A").unwrap().dims, unit("V/(rad/s)").unwrap().dims);
        for bad in ["furlong", "V//A", "(V", "V)", "2*V", "V^", "V^99", "m^2^2x", "kK", "1/0"] {
            assert!(unit(bad).is_err(), "{bad}");
        }
        assert!(unit(&"(".repeat(100_000)).is_err());
        for o in OFFERS {
            let d = unit(o[0]).unwrap();
            assert_eq!(d.factor, if o[0] == "A*hr" { 3600.0 } else { 1.0 }, "{}", o[0]);
            assert!(o.iter().all(|u| unit(u).unwrap().dims == d.dims), "{}", o[0]);
        }
        assert_eq!(name_of(unit("kg*m/s^2").unwrap().dims), "N");
    }
}
