//! External mode: signals of a generated program are shown while it runs, and changed
//! parameters are sent to it. The protocol is described in codegen/server.c.
use super::codegen::{self, accel, external as server};
use super::engine::{Outcome, Sim, Watch};
use super::{commands, Model};
use crate::interp::Interp;
use crate::value::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufRead, Read, Write};
use std::net::{Shutdown, SocketAddrV4, TcpStream};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

thread_local! {
    static LINKS: RefCell<BTreeMap<String, Link>> = const { RefCell::new(BTreeMap::new()) };
}
/// What the reading thread leaves for the interpreter.
#[derive(Default)]
struct Mail {
    rows: Vec<f64>,
    /// Answers: kind and content.
    answers: Vec<(u32, Vec<u8>)>,
    end: Option<String>,
    gone: bool,
}
/// A program that was started for the connection ends with it.
struct Child(std::process::Child);
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
struct Link {
    /// The model as it was when its parameters were sent.
    model: Model,
    s: Sim,
    stream: TcpStream,
    mail: Arc<Mutex<Mail>>,
    _child: Option<Child>,
    params: Vec<f64>,
    sum: u64,
    /// Numbers in a row, and the nodes they belong to.
    width: usize,
    nodes: Vec<usize>,
    o: Outcome,
    running: bool,
    watch: Watch,
    /// Parameters that need a new program were changed, and this was said.
    told: bool,
    /// Results go to `out` in the base workspace.
    keep: bool,
}
impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.send(5, &[]);
        let _ = self.stream.shutdown(Shutdown::Both);
    }
}
fn trouble<T>(m: String) -> R<T> {
    err_id("Simulink:ExtMode:Connection", m)
}
/// Read frames until the connection ends.
fn listen(mut s: TcpStream, mail: Arc<Mutex<Mail>>) {
    let mut head = [0u8; 8];
    let mut get = || -> std::io::Result<(u32, Vec<u8>)> {
        s.read_exact(&mut head)?;
        let word = |k: usize| u32::from_le_bytes(head[k..k + 4].try_into().unwrap());
        // No honest frame is longer.
        if word(4) > 1 << 26 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let mut b = vec![0; word(4) as usize];
        s.read_exact(&mut b)?;
        Ok((word(0), b))
    };
    while let Ok((kind, b)) = get() {
        let mut m = mail.lock().unwrap();
        match kind {
            // Nobody has fetched them for a long time: the oldest stay, the rest is lost.
            3 if m.rows.len() < 50_000_000 => m.rows.extend(b.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap()))),
            3 => {}
            4 => m.end = Some(String::from_utf8_lossy(&b).into_owned()),
            k => m.answers.push((k, b)),
        }
    }
    mail.lock().unwrap().gone = true;
}
impl Link {
    fn send(&mut self, kind: u32, b: &[u8]) -> R<()> {
        let mut v = kind.to_le_bytes().to_vec();
        v.extend((b.len() as u32).to_le_bytes());
        v.extend(b);
        self.stream.write_all(&v).or_else(|e| trouble(format!("The connection to the program of '{}' is lost: {e}", self.model.name)))
    }
    /// Send a request and wait for its answer.
    fn ask(&mut self, it: &Interp, kind: u32, b: &[u8]) -> R<Vec<u8>> {
        self.mail.lock().unwrap().answers.clear();
        self.send(kind, b)?;
        let start = Instant::now();
        loop {
            let mut m = self.mail.lock().unwrap();
            if let Some((k, b)) = (!m.answers.is_empty()).then(|| m.answers.remove(0)) {
                return if k == 9 { trouble(format!("The program of '{}' answers: {}", self.model.name, String::from_utf8_lossy(&b))) } else { Ok(b) };
            }
            let gone = m.gone;
            drop(m);
            if gone {
                return trouble(format!("The program of '{}' has closed the connection.", self.model.name));
            }
            if it.interrupt.load(Ordering::Relaxed) {
                return err_id("RustLab:interrupt", "Operation terminated by user");
            }
            if start.elapsed() > Duration::from_secs(5) {
                return trouble(format!("The program of '{}' does not answer.", self.model.name));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    /// Send parameters that differ from those the program has.
    fn tune(&mut self, it: &Interp, new: Vec<f64>) -> R<()> {
        let differs = |k: &usize| self.params[*k].to_bits() != new[*k].to_bits();
        let Some(a) = (0..new.len()).find(|k| differs(k)) else { return Ok(()) };
        let b = (0..new.len()).rfind(|k| differs(k)).unwrap() + 1;
        let mut v = (a as u32).to_le_bytes().to_vec();
        v.extend(new[a..b].iter().flat_map(|v| v.to_le_bytes()));
        self.ask(it, 2, &v)?;
        self.params = new;
        Ok(())
    }
}
/// A model as the generator sees it now.
struct Now {
    s: Sim,
    p: codegen::program::Program,
    name: String,
    params: Vec<f64>,
}
fn now(it: &mut Interp, m: &Model) -> R<Now> {
    let (s, _, p, name) = codegen::prepare(it, m)?;
    let params = accel::setter(&p, &name, "p").1;
    Ok(Now { s, p, name, params })
}
/// Where the program listens, from the settings of the model.
pub fn address(m: &Model) -> R<SocketAddrV4> {
    let host = match m.get("ExtModeHost").unwrap_or("").trim() {
        "localhost" => "127.0.0.1",
        h => h,
    };
    let port = m.get("ExtModePort").unwrap_or("").trim();
    match (host.parse(), port.parse()) {
        (Ok(h), Ok(p)) if p > 0 => Ok(SocketAddrV4::new(h, p)),
        (Err(_), _) => err_id("Simulink:Commands:SetParamInvArg", format!("ExtModeHost must be an IPv4 address such as 127.0.0.1, not '{host}'.")),
        _ => err_id("Simulink:Commands:SetParamInvArg", format!("ExtModePort must be a number from 1 to 65535, not '{port}'.")),
    }
}
/// Build the program of the model and start it, waiting for this connection.
fn launch(m: &Model, n: &Now) -> R<(Child, SocketAddrV4)> {
    let (files, parts) = codegen::sources(&n.p, &n.name, m, None, true)?;
    let exe = accel::built(&files, &parts, &n.name, accel::Kind::Server)?;
    let mut c = std::process::Command::new(exe);
    c.args(["-w", "-once", "-port", "0", "-host", "127.0.0.1", "-tf"]).arg(if n.p.tf.is_finite() { format!("{:?}", n.p.tf) } else { "inf".into() });
    c.arg(if m.get("ExtModeRealTime") == Some("off") { "-fast" } else { "-realtime" });
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    crate::builtins::mex::quiet(&mut c);
    let bad = |e: std::io::Error| MError::new("Simulink:ExtMode:Connection", format!("The program of '{}' could not be started: {e}", m.name));
    let mut c = Child(c.spawn().map_err(bad)?);
    let mut line = String::new();
    std::io::BufReader::new(c.0.stdout.take().unwrap().take(200)).read_line(&mut line).map_err(bad)?;
    match line.trim().strip_prefix("Listening on ").and_then(|a| a.parse().ok()) {
        Some(a) => Ok((c, a)),
        None => trouble(format!("The program of '{}' does not listen.", m.name)),
    }
}
fn show(it: &Interp, name: &str, running: Option<bool>) {
    let mut l = it.sim.control.links.lock().unwrap();
    match running {
        Some(r) => l.insert(name.into(), r),
        None => l.remove(name),
    };
}
pub fn connected(name: &str) -> bool {
    LINKS.with(|l| l.borrow().contains_key(name))
}
/// Connect to the program of a model. If none listens on this machine, it is built and started.
pub fn connect(it: &mut Interp, m: &Model) -> R<()> {
    if connected(&m.name) {
        return Ok(());
    }
    let at = address(m)?;
    let n = now(it, m)?;
    let (stream, child) = match TcpStream::connect_timeout(&at.into(), Duration::from_secs(if at.ip().is_loopback() { 1 } else { 5 })) {
        Ok(s) => (s, None),
        Err(_) if at.ip().is_loopback() => {
            let (c, at) = launch(m, &n)?;
            (TcpStream::connect_timeout(&at.into(), Duration::from_secs(5)).or_else(|e| trouble(format!("Cannot connect to the program of '{}': {e}", m.name)))?, Some(c))
        }
        Err(e) => return trouble(format!("No program answers at {at}: {e}. Build the model with ExtMode set to 'on' and start its program there.")),
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let mail = Arc::new(Mutex::new(Mail::default()));
    let (r, b) = (stream.try_clone().or_else(|e| trouble(e.to_string()))?, mail.clone());
    std::thread::spawn(move || listen(r, b));
    let s = n.s;
    let nodes: Vec<usize> = s.outs.iter().chain(s.scopes.iter().flat_map(|q| &q.ins)).chain(s.stores.iter().map(|q| &q.1)).copied().chain(s.displays.iter().map(|d| s.nodes[d.1].ins[0])).collect();
    let mut o = s.blank();
    (o.nx, o.states) = (0, vec![]);
    let sum = server::checksum(&n.p);
    let mut l = Link { model: m.clone(), s, stream, mail, _child: child, params: vec![f64::NAN; n.params.len()], sum, width: n.p.columns.len() + 1, nodes, o, running: false, watch: Watch::new(), told: false, keep: true };
    let info = l.ask(it, 1, &[])?;
    let word = |k: usize| info.get(4 * k..4 * k + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    if info.len() != 48 || word(0) != 1 {
        return trouble(format!("What listens at {at} is not a program made by this version of RustLab."));
    }
    let its = u64::from_le_bytes(info[16..24].try_into().unwrap());
    if its != sum || word(1) as usize + 1 != l.width || word(2) as usize != l.params.len() {
        return err_id("Simulink:ExtMode:Checksum", format!("The program at {at} was made from another model or another version of '{}'. Build it again.", m.name));
    }
    let v: Vec<u8> = 0u32.to_le_bytes().into_iter().chain(n.params.iter().flat_map(|v| v.to_le_bytes())).collect();
    l.ask(it, 2, &v)?;
    l.params = n.params;
    l.running = word(3) != 0;
    show(it, &m.name, Some(l.running));
    LINKS.with(|q| q.borrow_mut().insert(m.name.clone(), l));
    Ok(())
}
/// Work with a connection. It is put back afterwards unless the program has gone.
fn with<T>(it: &mut Interp, name: &str, f: impl FnOnce(&mut Interp, &mut Link) -> R<T>) -> R<T> {
    let Some(mut l) = LINKS.with(|q| q.borrow_mut().remove(name)) else {
        return trouble(format!("The model '{name}' is not connected. Use set_param('{name}', 'SimulationCommand', 'connect')."));
    };
    let r = f(it, &mut l);
    if l.mail.lock().unwrap().gone && !l.running {
        show(it, name, None);
    } else {
        show(it, name, Some(l.running));
        LINKS.with(|q| q.borrow_mut().insert(name.into(), l));
    }
    r
}
pub fn start(it: &mut Interp, m: &Model) -> R<()> {
    connect(it, m)?;
    with(it, &m.name, |it, l| {
        fetch(it, l)?;
        let mut o = l.s.blank();
        (o.nx, o.states) = (0, vec![]);
        l.o = o;
        {
            let mut b = l.mail.lock().unwrap();
            b.rows.clear();
            b.end = None;
        }
        l.ask(it, 3, &[])?;
        (l.running, l.keep) = (true, true);
        Ok(())
    })
}
/// Take what has arrived, and send what has changed. When the run is over its results are kept.
fn fetch(it: &mut Interp, l: &mut Link) -> R<()> {
    let name = l.model.name.clone();
    if let Some(m) = it.sim.models.get(&name).filter(|m| **m != l.model).cloned() {
        l.model = m.clone();
        // Faulty values are reported once and do not end the run.
        let r = now(it, &m).and_then(|n| {
            if server::checksum(&n.p) == l.sum {
                l.told = false;
                return l.tune(it, n.params);
            }
            err_id("Simulink:ExtMode:Structure", "this change needs a new program; it takes effect once the model is connected again.")
        });
        if let Err(e) = r {
            if !std::mem::replace(&mut l.told, true) {
                it.warn("Simulink:ExtMode:NotSent", &format!("The program of '{name}' keeps its parameters: {}", e.msg));
            }
        }
    }
    let (rows, end, gone) = {
        let mut m = l.mail.lock().unwrap();
        (std::mem::take(&mut m.rows), m.end.take(), m.gone)
    };
    for r in rows.chunks_exact(l.width) {
        let mut k = 1;
        for i in &l.nodes {
            let n = l.s.y[*i].len();
            l.s.y[*i].copy_from_slice(&r[k..k + n]);
            k += n;
        }
        l.s.record(r[0], &l.s.y, &[], &mut l.o);
    }
    if let Some(t) = l.o.t.last().copied() {
        l.s.watch(it, t, &l.o, &mut l.watch)?;
    }
    if l.o.t.len() * l.width > 200_000_000 {
        let _ = l.send(4, &[]);
    }
    if l.running && (end.is_some() || gone) {
        l.running = false;
        l.o.displays = l.s.displays.iter().map(|(p, n)| (p.clone(), l.s.y[l.s.nodes[*n].ins[0]].clone())).collect();
        commands::publish(it, &l.model, &l.o)?;
        if l.keep {
            let v = commands::output(&l.model, &l.o);
            it.frames[0].set(&"out".into(), v);
        }
        match end {
            Some(e) if !e.is_empty() => return err_id("Simulink:Engine:Error", format!("Error in the program of '{name}': {e}")),
            Some(_) => {}
            None => return trouble(format!("The program of '{name}' has gone.")),
        }
    }
    Ok(())
}
pub fn stop(it: &mut Interp, name: &str) -> R<()> {
    with(it, name, |it, l| {
        if !l.running {
            return Ok(());
        }
        l.ask(it, 4, &[])?;
        finish(it, l, Duration::from_secs(5))
    })
}
/// Wait until the run is over.
fn finish(it: &mut Interp, l: &mut Link, most: Duration) -> R<()> {
    let start = Instant::now();
    let mut asked = false;
    while l.running {
        fetch(it, l)?;
        let user = it.interrupt.load(Ordering::Relaxed);
        if !asked && (user || it.sim.control.stop.load(Ordering::Relaxed)) {
            asked = true;
            l.send(4, &[])?;
        }
        if user && !l.running {
            return err_id("RustLab:interrupt", "Operation terminated by user");
        }
        if l.running && start.elapsed() > most {
            return trouble(format!("The program of '{}' does not stop.", l.model.name));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}
pub fn disconnect(it: &mut Interp, name: &str) -> R<()> {
    let r = if connected(name) { stop(it, name) } else { Ok(()) };
    LINKS.with(|l| l.borrow_mut().remove(name));
    show(it, name, None);
    r
}
/// Bring all connections up to date; called from time to time.
pub fn poll(it: &mut Interp) -> R<()> {
    let all: Vec<String> = LINKS.with(|l| l.borrow().keys().cloned().collect());
    all.iter().try_for_each(|n| with(it, n, fetch))
}
pub fn status(it: &mut Interp, name: &str) -> R<Option<&'static str>> {
    poll(it)?;
    Ok(LINKS.with(|l| l.borrow().get(name).map(|l| if l.running { "external" } else { "connected" })))
}
/// A whole run, for `sim`.
pub fn run(it: &mut Interp, m: &Model) -> R<Outcome> {
    let before = connected(&m.name);
    let r = (|| {
        start(it, m)?;
        with(it, &m.name, |it, l| {
            l.keep = false;
            finish(it, l, Duration::MAX)?;
            Ok(std::mem::take(&mut l.o))
        })
    })();
    if !before {
        LINKS.with(|l| l.borrow_mut().remove(&m.name));
        show(it, &m.name, None);
    }
    r
}
