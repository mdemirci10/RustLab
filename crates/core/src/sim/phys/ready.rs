//! Parts put together from the blocks of the library: masked subsystems, so that other
//! programs can read them too.
use super::super::mask::{Mask, MaskParam};
use super::super::{spec, Block, System};
use super::wire::{port_name, Wire};

struct Ready {
    name: &'static str,
    about: &'static str,
    display: &'static str,
    /// Name, prompt and value of each setting.
    params: &'static [(&'static str, &'static str, &'static str)],
    /// Kind, name, corner, whether turned, and settings.
    blocks: &'static [(&'static str, &'static str, (f64, f64), u8, &'static [(&'static str, &'static str)])],
    wires: &'static [(&'static str, &'static str)],
}
const CIRCLE: &str = "plot(0.5+0.4*cos(linspace(0,2*pi,40)), 0.5+0.4*sin(linspace(0,2*pi,40)), [0 0], [0 1], [1 1], [0 1]);\ndisp('M');";
const CHOPPER: &[(&str, &str, &str)] = &[("L", "Inductance (H)", "1e-3"), ("C", "Capacitance (F)", "1e-4"), ("Ron", "On resistance of switch and diode (Ohm)", "1e-3"), ("Vf", "Forward voltage of the diode (V)", "0.6"), ("i0", "Initial inductor current (A)", "0"), ("v0", "Initial output voltage (V)", "0")];
const PARTS: &[Ready] = &[
    Ready {
        name: "dc motor",
        about: "DC motor with permanent magnets: winding, rotor inertia and bearing friction.",
        display: CIRCLE,
        params: &[("Ra", "Armature resistance (Ohm)", "1"), ("La", "Armature inductance (H)", "1e-3"), ("Km", "Torque constant (N*m/A)", "0.05"), ("Jm", "Rotor inertia (kg*m^2)", "1e-4"), ("Bm", "Rotor damping (N*m/(rad/s))", "1e-5"), ("w0", "Initial speed (rad/s)", "0")],
        blocks: &[
            ("PMIOPort", "+", (40.0, 58.0), 0, &[("Side", "Left"), ("Port", "1")]),
            ("PMIOPort", "-", (40.0, 158.0), 0, &[("Side", "Left"), ("Port", "2")]),
            ("Resistor", "Ra", (120.0, 47.0), 0, &[("R", "Ra")]),
            ("Inductor", "La", (220.0, 47.0), 0, &[("L", "La"), ("g", "0")]),
            ("RotationalElectromechanicalConverter", "Converter", (330.0, 80.0), 0, &[("K", "Km")]),
            ("Inertia", "Rotor", (470.0, 40.0), 0, &[("inertia", "Jm"), ("w", "w0")]),
            ("RotationalDamper", "Bearing", (470.0, 107.0), 0, &[("D", "Bm")]),
            ("PMIOPort", "R", (600.0, 58.0), 2, &[("Side", "Right"), ("Port", "3")]),
            ("PMIOPort", "C", (600.0, 158.0), 2, &[("Side", "Right"), ("Port", "4")]),
        ],
        wires: &[("+/RConn1", "Ra/LConn1"), ("Ra/RConn1", "La/LConn1"), ("La/RConn1", "Converter/LConn1"), ("Converter/LConn2", "-/RConn1"), ("Converter/RConn2", "Rotor/LConn1"), ("Converter/RConn2", "Bearing/LConn1"), ("Converter/RConn2", "R/RConn1"), ("Converter/RConn1", "Bearing/RConn1"), ("Converter/RConn1", "C/RConn1")],
    },
    Ready {
        name: "battery",
        about: "Battery with internal resistance. Its voltage falls in a straight line with the charge taken out.",
        display: "plot([0 0.42], [0.5 0.5], [0.42 0.42], [0.1 0.9], [0.58 0.58], [0.3 0.7], [0.58 1], [0.5 0.5]);",
        params: &[("V0", "Voltage when full, without load (V)", "12"), ("Ri", "Internal resistance (Ohm)", "0.05"), ("Q", "Charge (A*hr); inf for no end", "inf"), ("dV", "Voltage lost from full to empty (V)", "2"), ("used", "Charge already used (A*hr)", "0")],
        blocks: &[
            ("PMIOPort", "+", (40.0, 58.0), 0, &[("Side", "Left"), ("Port", "1")]),
            ("Resistor", "Ri", (120.0, 47.0), 0, &[("R", "Ri")]),
            ("CurrentSensor", "Current", (220.0, 45.0), 0, &[]),
            ("PSIntegrator", "Charge", (320.0, 30.0), 0, &[("x0", "-3600*used")]),
            ("PSGain", "Drop", (390.0, 30.0), 0, &[("gain", "dV/(3600*Q)"), ("gain_unit", "V/C")]),
            ("PSConstant", "Full", (390.0, 100.0), 0, &[("constant", "V0"), ("constant_unit", "V")]),
            ("PSAdd", "Sum", (470.0, 45.0), 0, &[]),
            ("ControlledVoltageSource", "Voltage", (330.0, 170.0), 0, &[]),
            ("PMIOPort", "-", (600.0, 188.0), 2, &[("Side", "Right"), ("Port", "2")]),
        ],
        wires: &[("+/RConn1", "Ri/LConn1"), ("Ri/RConn1", "Current/LConn1"), ("Current/RConn2", "Voltage/LConn1"), ("Voltage/RConn2", "-/RConn1"), ("Current/RConn1", "Charge/LConn1"), ("Charge/RConn1", "Drop/LConn1"), ("Drop/RConn1", "Sum/LConn1"), ("Full/RConn1", "Sum/LConn2"), ("Sum/RConn1", "Voltage/RConn1")],
    },
    Ready {
        name: "buck",
        about: "Step-down converter: a switch, a diode, an inductor and a capacitor. The output is about the duty cycle times the input.",
        display: "plot([0.1 0.9], [0.8 0.2], [0.1 0.4], [0.2 0.2], [0.6 0.9], [0.8 0.8]);",
        params: CHOPPER,
        blocks: &[
            ("PMIOPort", "G", (40.0, 38.0), 0, &[("Side", "Left"), ("Port", "1")]),
            ("PMIOPort", "+", (40.0, 98.0), 0, &[("Side", "Left"), ("Port", "2")]),
            ("IdealSemiconductorSwitch", "Switch", (130.0, 80.0), 0, &[("Ron", "Ron"), ("Goff", "1e-8")]),
            ("Diode", "Diode", (230.0, 170.0), 0, &[("Vf", "Vf"), ("Ron", "Ron")]),
            ("Inductor", "L", (330.0, 87.0), 0, &[("L", "L"), ("g", "0"), ("i_L", "i0")]),
            ("Capacitor", "C", (450.0, 170.0), 0, &[("C", "C"), ("r", "0"), ("vc", "v0")]),
            ("PMIOPort", "out", (600.0, 98.0), 2, &[("Side", "Right"), ("Port", "3")]),
            ("PMIOPort", "-", (600.0, 238.0), 2, &[("Side", "Right"), ("Port", "4")]),
        ],
        wires: &[("G/RConn1", "Switch/LConn1"), ("+/RConn1", "Switch/LConn2"), ("Switch/RConn1", "L/LConn1"), ("Switch/RConn1", "Diode/RConn1"), ("Diode/LConn1", "-/RConn1"), ("L/RConn1", "out/RConn1"), ("L/RConn1", "C/LConn1"), ("C/RConn1", "-/RConn1")],
    },
    Ready {
        name: "boost",
        about: "Step-up converter: an inductor, a switch, a diode and a capacitor. The output is about the input over one minus the duty cycle.",
        display: "plot([0.1 0.9], [0.2 0.8], [0.1 0.4], [0.8 0.8], [0.6 0.9], [0.2 0.2]);",
        params: CHOPPER,
        blocks: &[
            ("PMIOPort", "G", (40.0, 38.0), 0, &[("Side", "Left"), ("Port", "1")]),
            ("PMIOPort", "+", (40.0, 98.0), 0, &[("Side", "Left"), ("Port", "2")]),
            ("IdealSemiconductorSwitch", "Switch", (230.0, 160.0), 0, &[("Ron", "Ron"), ("Goff", "1e-8")]),
            ("Diode", "Diode", (330.0, 87.0), 0, &[("Vf", "Vf"), ("Ron", "Ron")]),
            ("Inductor", "L", (130.0, 87.0), 0, &[("L", "L"), ("g", "0"), ("i_L", "i0")]),
            ("Capacitor", "C", (450.0, 170.0), 0, &[("C", "C"), ("r", "0"), ("vc", "v0")]),
            ("PMIOPort", "out", (600.0, 98.0), 2, &[("Side", "Right"), ("Port", "3")]),
            ("PMIOPort", "-", (600.0, 238.0), 2, &[("Side", "Right"), ("Port", "4")]),
        ],
        wires: &[("G/RConn1", "Switch/LConn1"), ("+/RConn1", "L/LConn1"), ("L/RConn1", "Switch/LConn2"), ("L/RConn1", "Diode/LConn1"), ("Switch/RConn1", "-/RConn1"), ("Diode/RConn1", "out/RConn1"), ("Diode/RConn1", "C/LConn1"), ("C/RConn1", "-/RConn1")],
    },
];

/// Fill a new subsystem with a ready part. False if there is none of this name.
pub fn fill(name: &str, b: &mut Block) -> bool {
    let Some(r) = PARTS.iter().find(|r| r.name == name) else { return false };
    let mut s = System::default();
    for (kind, name, at, rot, params) in r.blocks {
        let mut x = Block::new(spec(kind).unwrap());
        x.name = name.to_string();
        x.flip = *rot == 2;
        x.move_to(at.0, at.1);
        params.iter().for_each(|(k, v)| x.set(k, v));
        s.add(x);
    }
    for (p, q) in r.wires {
        let pin = |p: &str| {
            let (b, k) = p.rsplit_once('/').unwrap();
            let (right, n) = port_name(k).unwrap();
            (s.find(b).unwrap(), right, n)
        };
        let w = Wire { a: pin(p), b: pin(q) };
        s.join(w).unwrap();
    }
    let params = r.params.iter().map(|p| MaskParam { name: p.0.into(), prompt: p.1.into(), style: "edit".into(), value: p.2.into(), evaluate: true }).collect();
    b.mask = Some(Box::new(Mask { kind: b.name.clone(), about: r.about.into(), display: r.display.into(), params, ..Mask::new() }));
    b.sub = Some(s);
    b.pos = [b.pos[0], b.pos[1], b.pos[0] + 60.0, b.pos[1] + 60.0];
    true
}
