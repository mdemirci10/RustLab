//! The interpreter on its own thread, so long computations never block the UI.
//! Values stay on that thread; the UI only sees text, summaries and figures.
use rustlab_core::{
    format,
    plot::{Figure, Graphics},
    Host, Interp,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub struct Var {
    pub name: String,
    pub value: String,
    pub size: String,
    pub class: String,
}
pub enum Event {
    Text(String),
    Error(String),
    Clear,
    /// `input` is waiting for a line.
    Input(String),
    Figures(BTreeMap<u32, Figure>),
    Edit(PathBuf),
    Done {
        /// The text was an unfinished statement; more lines are needed.
        incomplete: bool,
        vars: Vec<Var>,
        names: Vec<String>,
    },
    Quit,
}
enum Cmd {
    /// Typed at the prompt; may be unfinished.
    Prompt(String),
    /// A whole program.
    Run(String),
    File(PathBuf),
    /// The user closed a figure window.
    Close(u32),
}

type Wake = Arc<dyn Fn() + Send + Sync>;
#[derive(Clone)]
struct Queue {
    ev: Arc<Mutex<Vec<Event>>>,
    wake: Wake,
}
/// Output kept while the window is not drawing.
const MAX_PENDING: usize = 4 << 20;
impl Queue {
    fn push(&self, e: Event) {
        let mut q = self.ev.lock().unwrap();
        let idle = q.is_empty();
        match (q.last_mut(), e) {
            // Merge bursts so a tight printing or animation loop stays cheap.
            (Some(Event::Text(a)), Event::Text(b)) => {
                a.push_str(&b);
                if a.len() > MAX_PENDING {
                    let cut = (a.len() - MAX_PENDING / 2..a.len()).find(|i| a.is_char_boundary(*i)).unwrap();
                    a.drain(..cut);
                }
            }
            (Some(Event::Figures(a)), Event::Figures(b)) => *a = b,
            (_, e) => q.push(e),
        }
        drop(q);
        if idle {
            (self.wake)();
        }
    }
}

struct UiHost {
    q: Queue,
    input: Receiver<String>,
}
impl Host for UiHost {
    fn write(&mut self, s: &str) {
        self.q.push(Event::Text(s.into()));
    }
    fn input(&mut self, prompt: &str) -> Option<String> {
        while self.input.try_recv().is_ok() {}
        self.q.push(Event::Input(prompt.into()));
        self.input.recv().ok()
    }
    fn clear_screen(&mut self) {
        self.q.push(Event::Clear);
    }
    fn figures(&mut self, g: &Graphics) {
        self.q.push(Event::Figures(g.figs.clone()));
    }
    fn edit(&mut self, p: &Path) {
        self.q.push(Event::Edit(p.into()));
    }
}

pub struct Engine {
    cmd: Sender<Cmd>,
    input: Sender<String>,
    q: Queue,
    interrupt: Arc<AtomicBool>,
}
impl Engine {
    pub fn start(wake: Wake) -> Self {
        let (cmd, rx) = channel::<Cmd>();
        let (input, irx) = channel();
        let q = Queue { ev: Default::default(), wake };
        let (itx, int) = channel();
        let q2 = q.clone();
        std::thread::Builder::new()
            .name("interpreter".into())
            // Deeply recursive programs need far more stack than the default.
            .stack_size(512 << 20)
            .spawn(move || {
                let mut it = Interp::new(Box::new(UiHost { q: q2.clone(), input: irx }));
                let _ = itx.send(it.interrupt.clone());
                q2.push(done(&mut it, false));
                for c in rx {
                    let r = match c {
                        Cmd::Prompt(s) => it.prompt(&s),
                        Cmd::Run(s) => it.run(&s),
                        Cmd::File(p) => {
                            if let Some(d) = p.parent().map(PathBuf::from) {
                                if !it.path.contains(&d) {
                                    it.path.push(d);
                                }
                            }
                            it.run_script(&p)
                        }
                        Cmd::Close(n) => {
                            it.gfx.figs.remove(&n);
                            it.gfx.current = it.gfx.figs.keys().last().copied().unwrap_or(0);
                            continue;
                        }
                    };
                    let mut incomplete = false;
                    if it.quit {
                        q2.push(Event::Quit);
                        return;
                    }
                    if let Err(e) = r {
                        incomplete = e.id == "MATLAB:m_incomplete";
                        q2.push(if incomplete { Event::Text(String::new()) } else { Event::Error(e.report()) });
                    }
                    q2.push(done(&mut it, incomplete));
                }
            })
            .expect("cannot start the interpreter thread");
        Engine { cmd, input, q, interrupt: int.recv().expect("interpreter thread stopped") }
    }
    pub fn prompt(&self, s: String) {
        let _ = self.cmd.send(Cmd::Prompt(s));
    }
    pub fn run(&self, s: String) {
        let _ = self.cmd.send(Cmd::Run(s));
    }
    pub fn run_file(&self, p: PathBuf) {
        let _ = self.cmd.send(Cmd::File(p));
    }
    pub fn close(&self, n: u32) {
        let _ = self.cmd.send(Cmd::Close(n));
    }
    pub fn answer(&self, s: String) {
        let _ = self.input.send(s);
    }
    pub fn stop(&self) {
        self.interrupt.store(true, Ordering::Relaxed);
    }
    pub fn events(&self) -> Vec<Event> {
        std::mem::take(&mut *self.q.ev.lock().unwrap())
    }
}

fn done(it: &mut Interp, incomplete: bool) -> Event {
    let mut n: Vec<_> = it.frame().names().into_iter().filter(|n| !n.starts_with('#')).collect();
    n.sort_by_key(|n| (n.to_lowercase(), n.clone()));
    let vars: Vec<Var> = n
        .iter()
        .filter_map(|n| {
            let v = it.frame().get(n)?;
            Some(Var { name: n.to_string(), value: format::summary(&v), size: rustlab_core::value::dims_str(&v.dims(), "×"), class: v.class_name().to_string() })
        })
        .collect();
    let mut names: Vec<String> = it.builtin_names().into_iter().map(String::from).chain(vars.iter().map(|v| v.name.clone())).collect();
    names.sort();
    names.dedup();
    Event::Done { incomplete, vars, names }
}
