//! RustLab in a terminal: an interactive prompt, script files and one-liners.
use rustlab_core::{plot::Graphics, Host, Interp, MError};
use rustyline::{completion::Completer, error::ReadlineError, history::DefaultHistory, Editor};
use std::cell::RefCell;
use std::io::{IsTerminal, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

const HELP: &str = "\
RustLab - a free, open-source MATLAB-compatible environment

Usage: rustlab [options] [file.m]

  file.m              run a script and exit
  -e, --eval CODE     run CODE and exit
  -i, --interactive   stay at the prompt after running a file or code
      --figures DIR   save every figure as DIR/figure_N.svg
  -h, --help          show this help
  -V, --version       show the version

With no file, starts the interactive prompt. For windows, an editor and
on-screen plots, run rustlab-gui.";

struct Term {
    figures: Option<PathBuf>,
    /// Tell the user once that figures have no window here.
    hint: bool,
}
impl Host for Term {
    fn write(&mut self, s: &str) {
        let mut o = std::io::stdout();
        // A closed pipe (`rustlab x.m | head`) should end the program quietly.
        if o.write_all(s.as_bytes()).and_then(|_| o.flush()).is_err() {
            std::process::exit(0);
        }
    }
    fn input(&mut self, prompt: &str) -> Option<String> {
        self.write(prompt);
        let mut s = String::new();
        match std::io::stdin().read_line(&mut s) {
            Ok(n) if n > 0 => Some(s.trim_end_matches(['\n', '\r']).to_string()),
            _ => None,
        }
    }
    fn clear_screen(&mut self) {
        if std::io::stdout().is_terminal() {
            self.write("\x1b[2J\x1b[H");
        }
    }
    fn figures(&mut self, g: &Graphics) {
        if let Some(d) = &self.figures {
            for (n, f) in &g.figs {
                let p = d.join(format!("figure_{n}.svg"));
                if let Err(e) = std::fs::create_dir_all(d).and_then(|_| std::fs::write(&p, f.to_svg(800.0, 600.0))) {
                    eprintln!("Unable to write {}: {e}", p.display());
                }
            }
        } else if self.hint && !g.saved && !g.figs.is_empty() {
            self.hint = false;
            eprintln!("(Figures have no window in the terminal. Save one with saveas(gcf, 'plot.png'), or use rustlab-gui.)");
        }
    }
}

fn report(e: &MError) {
    if std::io::stderr().is_terminal() {
        eprintln!("\x1b[31m{}\x1b[0m\n", e.report());
    } else {
        eprintln!("{}", e.report());
    }
}

#[derive(rustyline::Helper, rustyline::Hinter, rustyline::Highlighter, rustyline::Validator)]
struct Names(Rc<RefCell<Vec<String>>>);
impl Completer for Names {
    type Candidate = String;
    fn complete(&self, line: &str, pos: usize, _: &rustyline::Context<'_>) -> rustyline::Result<(usize, Vec<String>)> {
        let start = line[..pos].rfind(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(0, |i| i + line[i..].chars().next().map_or(1, char::len_utf8));
        let w = &line[start..pos];
        if w.is_empty() {
            return Ok((pos, vec![]));
        }
        Ok((start, self.0.borrow().iter().filter(|n| n.starts_with(w)).cloned().collect()))
    }
}

fn history_path() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(|h| PathBuf::from(h).join(".rustlab_history"))
}

fn repl(it: &mut Interp) -> Result<(), String> {
    let names = Rc::new(RefCell::new(vec![]));
    let cfg = rustyline::Config::builder().completion_type(rustyline::CompletionType::List).build();
    let mut ed: Editor<Names, DefaultHistory> = Editor::with_config(cfg).map_err(|e| e.to_string())?;
    ed.set_helper(Some(Names(names.clone())));
    let hist = history_path();
    if let Some(h) = &hist {
        let _ = ed.load_history(h);
    }
    println!("RustLab {} - type 'help' for help, 'exit' to quit.\n", env!("CARGO_PKG_VERSION"));
    let mut buf = String::new();
    while !it.quit {
        let mut v: Vec<String> = it.builtin_names().into_iter().map(String::from).collect();
        v.extend(it.frame().names().iter().filter(|n| !n.starts_with('#')).map(|n| n.to_string()));
        v.sort();
        v.dedup();
        *names.borrow_mut() = v;
        match ed.readline(if buf.is_empty() { ">> " } else { "" }) {
            Ok(l) => {
                if !l.trim().is_empty() {
                    let _ = ed.add_history_entry(l.as_str());
                }
                buf.push_str(&l);
                buf.push('\n');
                match it.prompt(&buf) {
                    // An open block or bracket: keep reading lines.
                    Err(e) if e.id == "MATLAB:m_incomplete" => continue,
                    Err(_) if it.quit => {}
                    Err(e) => report(&e),
                    Ok(()) => {}
                }
                buf.clear();
            }
            Err(ReadlineError::Interrupted) => buf.clear(),
            Err(ReadlineError::Eof) => break,
            Err(e) => return Err(e.to_string()),
        }
    }
    if let Some(h) = &hist {
        let _ = ed.save_history(h);
    }
    Ok(())
}

fn run() -> u8 {
    let mut args = std::env::args().skip(1);
    let (mut file, mut code, mut stay, mut figures) = (None, None, false, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{HELP}");
                return 0;
            }
            "-V" | "--version" => {
                println!("rustlab {}", env!("CARGO_PKG_VERSION"));
                return 0;
            }
            "-i" | "--interactive" => stay = true,
            "-e" | "--eval" | "--figures" => {
                let Some(v) = args.next() else {
                    eprintln!("rustlab: {a} needs a value");
                    return 2;
                };
                if a == "--figures" { figures = Some(PathBuf::from(v)) } else { code = Some(v) }
            }
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("rustlab: unknown option {s} (see rustlab --help)");
                return 2;
            }
            _ if file.is_none() => file = Some(PathBuf::from(a)),
            _ => {
                eprintln!("rustlab: only one file can be given");
                return 2;
            }
        }
    }
    let tty = std::io::stdin().is_terminal();
    let batch = file.is_some() || code.is_some();
    let mut it = Interp::new(Box::new(Term { hint: figures.is_none(), figures }));

    // First Ctrl-C stops the running command; a second one while it is still
    // stopping ends the program.
    static STOP: OnceLock<Arc<AtomicBool>> = OnceLock::new();
    let _ = STOP.set(it.interrupt.clone());
    let _ = ctrlc::set_handler(|| {
        if STOP.get().is_some_and(|s| s.swap(true, Ordering::Relaxed)) {
            std::process::exit(130);
        }
    });

    let r = if let Some(f) = &file {
        if let Some(d) = rustlab_core::builtins::io::full_path(f).ok().and_then(|p| p.parent().map(PathBuf::from)) {
            it.path.push(d);
        }
        it.run_script(f)
    } else if let Some(c) = &code {
        it.run(c)
    } else if !tty {
        let mut s = String::new();
        if let Err(e) = std::io::stdin().read_to_string(&mut s) {
            eprintln!("rustlab: {e}");
            return 1;
        }
        it.run(&s)
    } else {
        Ok(())
    };
    let mut status = 0;
    if let Err(e) = r {
        if !it.quit {
            report(&e);
            status = 1;
        }
    }
    if tty && !it.quit && (stay || !batch) {
        if let Err(e) = repl(&mut it) {
            eprintln!("rustlab: {e}");
            status = 1;
        }
    }
    status
}

fn main() -> ExitCode {
    // Failures inside built-ins are reported as ordinary errors.
    std::panic::set_hook(Box::new(|_| {}));
    // Deeply recursive programs need far more stack than a main thread has.
    let t = std::thread::Builder::new().stack_size(512 << 20).spawn(run).expect("cannot start the interpreter thread");
    ExitCode::from(t.join().unwrap_or(101))
}
