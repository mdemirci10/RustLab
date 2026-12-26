//! External mode: the generated program with a server that shows signals and takes parameters
//! while it runs. The protocol is described at the head of `server.c`.
use super::program::*;
use std::hash::{Hash, Hasher};

const SERVER: &str = include_str!("server.c");

/// What the program of a model and its picture in the editor must have in common.
pub fn checksum(p: &Program) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&p.code, &p.columns, p.tuned.iter().map(|t| (&t.0, t.1.name(), t.2.len())).collect::<Vec<_>>(), p.h.to_bits(), env!("CARGO_PKG_VERSION")).hash(&mut h);
    h.finish()
}
pub struct Place<'a> {
    pub host: &'a str,
    pub port: u16,
    pub real_time: bool,
}
pub fn main_file(p: &Program, m: &str, at: &Place) -> String {
    let (set, params) = super::accel::setter(p, m, "p");
    let signals: String = p.columns.iter().enumerate().map(|(k, c)| format!("y[{k}] = {};\n", c.1)).collect();
    let values = if params.is_empty() { "0.0".to_string() } else { wrapped(&params.iter().map(|v| num(*v)).collect::<Vec<_>>()) };
    let mut t = SERVER.to_string();
    for (a, b) in [
        ("SIGNAL_COUNT", p.columns.len().to_string()),
        ("PARAM_COUNT", params.len().to_string()),
        ("PARAM_VALUES", values),
        ("UINT64_C(CHECKSUM)", format!("UINT64_C({:#x})", checksum(p))),
        ("SETTER\n", pretty(&set)),
        ("SIGNALS\n}", format!("{}}}", pretty(&signals))),
        ("\"HOST\"", format!("\"{}\"", at.host)),
        ("port = PORT", format!("port = {}", at.port)),
        ("fast = FAST", format!("fast = {}", !at.real_time as u8)),
        ("STOP_TIME", if p.tf.is_finite() { "UP_STOP".into() } else { "HUGE_VAL".into() }),
        ("MODEL.h", format!("{m}.h")),
        ("UP_ST", format!("{}_ST", m.to_uppercase())),
        ("M_step", format!("{m}_step")),
        ("M_initialize", format!("{m}_initialize")),
        ("M_terminate", format!("{m}_terminate")),
        ("M_M.", format!("{m}_M.")),
    ] {
        t = t.replace(a, &b);
    }
    t
}
