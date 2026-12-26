//! C code of state charts.
use super::Machine;
use crate::sim::codegen::program::*;
use crate::value::*;

pub fn block(g: &mut Gen, i: usize, _: &Machine) -> R<Code> {
    g.fail(i, "state charts are not supported in generated code yet.")
}
