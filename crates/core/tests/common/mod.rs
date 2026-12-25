use rustlab_core::{Host, Interp, MError};
use std::cell::RefCell;
use std::rc::Rc;

pub struct Capture(Rc<RefCell<String>>);
impl Host for Capture {
    fn write(&mut self, s: &str) {
        self.0.borrow_mut().push_str(s);
    }
}
pub struct Session {
    pub it: Interp,
    out: Rc<RefCell<String>>,
}
impl Session {
    pub fn new() -> Self {
        let out = Rc::new(RefCell::new(String::new()));
        Session { it: Interp::new(Box::new(Capture(out.clone()))), out }
    }
    pub fn try_run(&mut self, src: &str) -> (String, Option<MError>) {
        let e = self.it.run(src).err();
        (std::mem::take(&mut *self.out.borrow_mut()), e)
    }
    pub fn run(&mut self, src: &str) -> String {
        let (o, e) = self.try_run(src);
        if let Some(e) = e {
            panic!("{src}\n{o}\nfailed: {}", e.report());
        }
        o
    }
}
#[allow(dead_code)]
pub fn run(src: &str) -> String {
    Session::new().run(src)
}
#[allow(dead_code)]
pub fn error(src: &str) -> MError {
    let (o, e) = Session::new().try_run(src);
    e.unwrap_or_else(|| panic!("{src}\nshould fail but printed {o}"))
}
