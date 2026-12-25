//! Symbolic expressions.
use crate::ast::BinOp;
use crate::value::*;
use std::rc::Rc;
pub type S = Rc<Sx>;
pub enum Sx {
    Var(Rc<str>),
}
pub fn text(e: &S) -> String {
    let Sx::Var(v) = &**e;
    v.to_string()
}
pub fn to_sym(_v: &Value) -> R<Value> {
    err("no sym")
}
pub fn zero() -> S {
    Rc::new(Sx::Var("0".into()))
}
pub fn binary(_o: BinOp, _a: &Value, _b: &Value) -> R<Value> {
    err("no sym")
}
