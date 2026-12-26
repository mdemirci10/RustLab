//! Language-level functions: errors, evaluation, handles, workspace, environment.
use super::*;
use crate::format::{self, flatten_args, sprintf, unescape, Style};
use std::rc::Rc;

/// Build the MException value for a caught error.
pub fn exception(e: &MError) -> Value {
    let stack: Vec<Vec<Value>> = e.stack.iter().map(|(n, l)| vec![Value::from(""), Value::from(n.as_str()), (*l as f64).into()]).collect();
    let st = StructArr { keys: vec!["file".into(), "name".into(), "line".into()], elems: Arr::col(stack), cls: None };
    let mut s = StructArr::from_pairs(vec![("identifier", Value::from(e.id.as_str())), ("message", Value::from(e.msg.as_str())), ("stack", st.into())]);
    s.cls = Some("MException");
    s.into()
}
fn to_error(v: &Value) -> R<MError> {
    let Value::Struct(s) = v else { return err("Input must be an MException object or error structure.") };
    let t = |k: &str| s.get(k).and_then(|v| v.str_opt()).unwrap_or_default();
    let mut e = MError::new(&t("identifier"), t("message"));
    if let Some(Value::Struct(st)) = s.get("stack") {
        for x in &st.elems.data {
            if let (Some(n), Some(l)) = (st.key("name"), st.key("line")) {
                e.stack.push((x[n].str_opt().unwrap_or_default(), x[l].scalar().unwrap_or(0.0) as u32));
            }
        }
    }
    Ok(e)
}
/// `subsref`, with or without the overloads of the class.
fn access(it: &mut Interp, v: &Value, s: &Value, n: usize, plain: bool) -> R<Vec<Value>> {
    let steps = crate::classes::steps_from(s)?;
    let mut cur = vec![v.clone()];
    let mut k = 0;
    while k < steps.len() {
        let [x] = &cur[..] else { return err("Expected one output from a curly brace or dot indexing expression.") };
        let x = x.clone();
        // obj.method(args)
        if let (Value::Obj(o), crate::interp::Step::Field(m)) = (&x, &steps[k]) {
            if it.has_method(o, m) {
                let mut a = vec![x.clone()];
                if let Some(crate::interp::Step::Paren(p)) = steps.get(k + 1) {
                    a.extend(p.iter().cloned());
                    k += 1;
                }
                let out = if k + 1 >= steps.len() { n } else { 1 };
                cur = it.call(m, a, out)?;
                k += 1;
                continue;
            }
        }
        cur = if plain && k == 0 { it.plain_step(&x, &steps[k])? } else { it.step(&x, &steps[k], 1)? };
        k += 1;
    }
    Ok(cur)
}
/// `subsasgn`, with or without the overloads of the class.
fn replace(it: &mut Interp, mut a: Vec<Value>, plain: bool) -> R<Vec<Value>> {
    let v = a.pop().unwrap();
    let steps = crate::classes::steps_from(&a.pop().unwrap())?;
    let mut x = a.pop().unwrap();
    let e = crate::classes::Edit::Put(v);
    if plain { it.plain_edit(&mut x, &steps, e)? } else { it.edit(&mut x, &steps, e)? }
    Ok(vec![x])
}
fn is_id(s: &str) -> bool {
    s.contains(':') && !s.contains(char::is_whitespace) && !s.ends_with(':')
}
/// Split `(id, fmt, args...)` or `(fmt, args...)` into id and formatted message.
fn message(a: &[Value]) -> R<(String, String)> {
    let f = a[0].str()?;
    if a.len() > 1 && is_id(&f) {
        return Ok((f, sprintf(&unescape(&a[1].str()?), &flatten_args(&a[2..])?)));
    }
    // A lone message is taken literally.
    if a.len() == 1 {
        return Ok((String::new(), f));
    }
    Ok((String::new(), sprintf(&unescape(&f), &flatten_args(&a[1..])?)))
}

/// Declared number of inputs or outputs of a function, negative when the last one is variable.
fn arity(it: &mut Interp, f: &Value, inputs: bool) -> R<Option<Value>> {
    let count = |p: &[Rc<str>], v: &str| if p.last().is_some_and(|x| &**x == v) { -(p.len() as f64) } else { p.len() as f64 };
    let (name, u) = match f {
        Value::Func(h) => match &**h {
            FuncValue::Anon { params, .. } => return Ok(Some(if inputs { count(params, "varargin") } else { 1.0 }.into())),
            FuncValue::Named(n, u) => (n.to_string(), u.clone()),
        },
        v => (v.str()?, None),
    };
    let u = if u.is_some() { u } else { it.declared(&name)? };
    match u {
        Some(u) => Ok(Some(if inputs { count(&u.def.params, "varargin") } else { count(&u.def.outs, "varargout") }.into())),
        None => err(format!("The number of arguments of '{name}' is not known.")),
    }
}

pub fn register(t: &mut Table) {
    def!(t, "error", 1, 999, |it, a, n| {
        if let Value::Struct(_) = &a[0] {
            return Err(to_error(&a[0])?);
        }
        let (id, m) = message(&a)?;
        if m.is_empty() {
            return Ok(vec![]);
        }
        Err(MError::new(&id, m))
    });
    def!(t, "warning", 0, 999, |it, a, n| {
        // The state as a structure array that warning takes back: first the general one, then the exceptions.
        let state = |it: &Interp| {
            let row = |id: &str, on: bool| vec![Value::from(id), Value::from(if on { "on" } else { "off" })];
            let mut v = vec![row("all", !it.warnings_off.iter().any(|x| x == "all"))];
            v.extend(it.warnings_off.iter().filter(|x| *x != "all").map(|x| row(x, false)));
            Value::from(StructArr { keys: vec!["identifier".into(), "state".into()], elems: Arr::col(v), cls: None })
        };
        let set = |it: &mut Interp, id: String, off: bool| {
            it.warnings_off.retain(|x| *x != id && id != "all");
            if off {
                it.warnings_off.push(id);
            }
        };
        match a.first() {
            None => return Ok(vec![state(it)]),
            Some(Value::Struct(s)) => {
                let (Some(i), Some(w)) = (s.key("identifier"), s.key("state")) else { return err("The warning state must have the fields 'identifier' and 'state'.") };
                let old = state(it);
                for e in &s.elems.data {
                    set(it, e[i].str()?, e[w].str()? == "off");
                }
                return Ok(if n > 0 { vec![old] } else { vec![] });
            }
            Some(v) => {
                if let Some(s) = v.str_opt().filter(|s| s == "on" || s == "off") {
                    let old = state(it);
                    set(it, a.get(1).and_then(|v| v.str_opt()).unwrap_or("all".into()), s == "off");
                    return Ok(if n > 0 { vec![old] } else { vec![] });
                }
            }
        }
        let (id, m) = message(&a)?;
        it.warn(&id, &m);
        Ok(vec![])
    });
    def!(t, "lasterr", 0, 0, |it, a, n| one(it.last_error.as_ref().map_or("", |e| &e.msg)));
    def!(t, "lastwarn", 0, 2, |it, a, n| {
        let old = std::mem::take(&mut it.last_warning);
        it.last_warning = match a.first() {
            Some(m) => (m.str()?, a.get(1).map(|v| v.str()).transpose()?.unwrap_or_default()),
            None => old.clone(),
        };
        Ok(if n == 0 && !a.is_empty() { vec![] } else { vec![Value::from(old.0.as_str()), Value::from(old.1.as_str())] })
    });
    def!(t, "MException", 2, 999, |it, a, n| {
        let id = a[0].str()?;
        let m = sprintf(&unescape(&a[1].str()?), &flatten_args(&a[2..])?);
        one(exception(&MError::new(&id, m)))
    });
    def!(t, "throw" | "rethrow", 1, 1, |it, a, n| Err(to_error(&a[0])?));
    def!(t, "getReport", 1, 9, |it, a, n| {
        let e = to_error(&a[0])?;
        let mut s = match e.stack.first() {
            Some((f, _)) => format!("Error using {f}\n{}", e.msg),
            None => e.msg.clone(),
        };
        for (f, l) in &e.stack {
            s += &format!("\n\nError in {f} (line {l})");
        }
        one(&*s)
    });
    def!(t, "assert", 1, 999, |it, a, n| {
        if a[0].is_true()? {
            return Ok(vec![]);
        }
        if a.len() == 1 {
            return err_id("MATLAB:assertion:failed", "Assertion failed.");
        }
        let (id, m) = message(&a[1..])?;
        Err(MError::new(&id, m))
    });
    def!(t, "nargin", 0, 1, |it, a, n| match if let Some(f) = a.first() { arity(it, f, true)? } else { nargin(it) } {
        Some(v) => Ok(vec![v]),
        None => err("You can only call nargin/nargout from within a MATLAB function."),
    });
    def!(t, "nargout", 0, 1, |it, a, n| match if let Some(f) = a.first() { arity(it, f, false)? } else { nargout(it) } {
        Some(v) => Ok(vec![v]),
        None => err("You can only call nargin/nargout from within a MATLAB function."),
    });
    def!(t, "narginchk", 2, 2, |it, a, n| {
        let k = nargin(it).unwrap_or(0.0.into()).scalar()?;
        if k < a[0].scalar()? {
            return err_id("MATLAB:narginchk:notEnoughInputs", "Not enough input arguments.");
        }
        if k > a[1].scalar()? {
            return err_id("MATLAB:narginchk:tooManyInputs", "Too many input arguments.");
        }
        Ok(vec![])
    });

    // --- classes ---
    def!(t, "methods" | "properties" | "events" | "enumeration" | "metaclass" | "meta.class.fromName", 1, 2, |it, a, n| err("Input must be an object or the name of a class."));
    def!(t, "ismethod", 2, 2, |it, a, n| {
        let k = a[1].str()?;
        let c = match a[0].str_opt() {
            Some(s) => it.class(&s)?,
            None => None,
        };
        one(c.is_some_and(|c| c.methods.contains_key(&*k)))
    });
    def!(t, "builtin", 1, 999, |it, a, n| {
        let f = a.remove(0).str()?;
        match (f.as_str(), a.first()) {
            ("subsref", Some(_)) => return access(it, &a[0], &a[1], n, true),
            ("subsasgn", Some(_)) => return replace(it, a, true),
            ("numel" | "size" | "length" | "isempty", _) | (_, None | Some(Value::Num(_))) => {}
            ("disp" | "display", Some(Value::Obj(o))) => {
                let s = it.object_text(o)?;
                it.out(&s);
                return Ok(vec![]);
            }
            _ => {}
        }
        it.call_builtin(&f, a, n)
    });
    def!(t, "subsref", 2, 2, |it, a, n| access(it, &a[0], &a[1], n, false));
    def!(t, "subsasgn", 3, 3, |it, a, n| replace(it, a, false));
    def!(t, "substruct", 2, 99, |it, a, n| {
        let e = a.chunks(2).map(|p| p.to_vec()).collect::<Vec<_>>();
        if e.iter().any(|p| p.len() != 2) {
            return err("There must be at least two input arguments, given in pairs.");
        }
        one(StructArr { keys: vec!["type".into(), "subs".into()], elems: Arr::row(e), cls: None })
    });
    def!(t, "import", 0, 99, |it, a, n| {
        for v in &a {
            let s = v.str()?;
            it.frame().imports.push(s);
        }
        Ok(vec![])
    });

    // --- evaluation and handles ---
    def!(t, "feval", 1, 999, |it, a, n| {
        let f = a.remove(0);
        it.call_value(&f, a, n)
    });
    def!(t, "eval", 1, 2, |it, a, n| {
        let src = a[0].str()?;
        if n > 0 {
            let p = crate::parser::parse(&src)?;
            if let Some(crate::ast::Stmt { kind: crate::ast::StmtKind::Expr(e, _), .. }) = p.stmts.first() {
                return it.eval_multi(e, n);
            }
        }
        let line = it.frame().line;
        let r = crate::parser::parse(&src).and_then(|p| it.exec_block(&p.stmts));
        it.frame().line = line;
        match r {
            Ok(_) => Ok(vec![]),
            Err(e) if a.len() > 1 && e.id != "RustLab:interrupt" => {
                it.last_error = Some(e);
                let p = crate::parser::parse(&a[1].str()?)?;
                it.exec_block(&p.stmts).map(|_| vec![])
            }
            Err(e) => Err(e),
        }
    });
    def!(t, "evalc", 1, 1, |it, a, n| {
        let p = crate::parser::parse(&a[0].str()?)?;
        let depth = it.capture.len();
        it.capture.push(String::new());
        let line = it.frame().line;
        let r = it.exec_block(&p.stmts);
        it.frame().line = line;
        let s = it.capture.get(depth).cloned().unwrap_or_default();
        it.capture.truncate(depth);
        r?;
        one(&*s)
    });
    def!(t, "assignin", 3, 3, |it, a, n| {
        let k: Rc<str> = a[1].str()?.as_str().into();
        let v = a.remove(2);
        let i = match a[0].str()?.as_str() {
            "base" => 0,
            _ => it.frames.len().saturating_sub(2),
        };
        it.frames[i].set(&k, v);
        Ok(vec![])
    });
    def!(t, "func2str", 1, 1, |it, a, n| match &a[0] {
        Value::Func(f) => match &**f {
            FuncValue::Named(n, _) => one(&**n),
            _ => one(&*format::func_text(&a[0])),
        },
        _ => err("Input must be a function handle."),
    });
    def!(t, "str2func", 1, 1, |it, a, n| {
        let s = a[0].str()?;
        let s = s.trim();
        if s.starts_with('@') {
            let p = crate::parser::parse(s)?;
            if let Some(crate::ast::Stmt { kind: crate::ast::StmtKind::Expr(e, _), .. }) = p.stmts.first() {
                return Ok(vec![it.eval(e)?]);
            }
            return err("Invalid function handle text.");
        }
        Ok(vec![it.handle(s)])
    });
    def!(t, "is_function_handle", 1, 1, |it, a, n| one(matches!(a[0], Value::Func(_))));
    def!(t, "run", 1, 1, |it, a, n| {
        let s = a[0].str()?;
        let mut p = std::path::PathBuf::from(&s);
        if !p.exists() {
            p = std::path::PathBuf::from(format!("{s}.m"));
        }
        if !p.exists() {
            if let Some(f) = it.find_file(s.trim_end_matches(".m")) {
                p = f;
            }
        }
        if !p.exists() {
            return err(format!("RUN: unable to find file '{s}'."));
        }
        it.run_file(&p).map(|_| vec![])
    });

    // --- workspace ---
    def!(t, "clear" | "clearvars", 0, 999, |it, a, n| {
        let names: Vec<String> = a.iter().map(|v| v.str()).collect::<R<_>>()?;
        if names.first().is_some_and(|n| matches!(n.as_str(), "all" | "-all" | "mex" | "functions")) {
            super::mex::unload(it, |_| true);
            if matches!(names[0].as_str(), "mex" | "functions") {
                return Ok(vec![]);
            }
        }
        super::mex::unload(it, |p| p.file_stem().is_some_and(|s| names.iter().any(|n| *s == **n)));
        if names.is_empty() || names[0] == "all" || names[0] == "-all" {
            it.frame().clear_all();
            if !names.is_empty() {
                it.globals.borrow_mut().clear();
            }
            return Ok(vec![]);
        }
        let except = names[0] == "-except";
        for v in it.frame().names() {
            let hit = names.iter().any(|p| wildcard(p, &v));
            if hit != except && !v.starts_with('#') {
                it.frame().clear(&v);
            }
        }
        Ok(vec![])
    });
    def!(t, "who", 0, 0, |it, a, n| {
        let v: Vec<String> = it.frame().names().iter().filter(|x| !x.starts_with('#')).map(|x| x.to_string()).collect();
        if n > 0 {
            return one(Value::cellstr(&v, true));
        }
        if !v.is_empty() {
            it.out(&format!("\nYour variables are:\n\n{}\n\n", v.join("  ")));
        }
        Ok(vec![])
    });
    def!(t, "whos", 0, 99, |it, a, n| {
        let want: Vec<String> = a.iter().map(|v| v.str()).collect::<R<_>>()?;
        let mut rows = vec![];
        for k in it.frame().names() {
            if k.starts_with('#') || !(want.is_empty() || want.iter().any(|p| wildcard(p, &k))) {
                continue;
            }
            if let Some(v) = it.frame().get(&k) {
                rows.push((k.to_string(), dims_str(&v.dims(), "x"), bytes(&v), v.class_name().to_string()));
            }
        }
        if rows.is_empty() {
            return Ok(vec![]);
        }
        let w = rows.iter().map(|r| r.0.len()).max().unwrap().max(4);
        let mut s = format!("  {:w$}      {:>10} {:>14}  {}\n\n", "Name", "Size", "Bytes", "Class");
        for r in rows {
            s += &format!("  {:w$}      {:>10} {:>14}  {}\n", r.0, r.1, r.2, r.3);
        }
        it.out(&(s + "\n"));
        Ok(vec![])
    });
    def!(t, "exist", 1, 2, |it, a, n| {
        let k = a[0].str()?;
        let kind = a.get(1).and_then(|v| v.str_opt()).unwrap_or_default();
        let p = std::path::Path::new(&k);
        let any = kind.is_empty();
        let r = if (any || kind == "var") && it.frame().has(&k) {
            1.0
        } else if (any || kind == "file") && it.find_file(&k).is_some_and(|p| p.extension().is_some_and(|e| e == super::mex::EXT)) {
            3.0
        } else if (any || kind == "file") && (it.find_file(&k).is_some() || p.is_file()) {
            2.0
        } else if (any || kind == "dir" || kind == "file") && p.is_dir() {
            7.0
        } else if (any || kind == "class") && matches!(it.class(&k), Ok(Some(_))) {
            8.0
        } else if (any || kind == "builtin") && it.is_builtin(&k) {
            5.0
        } else {
            0.0
        };
        one(r)
    });
    def!(t, "matlab.lang.makeValidName" | "genvarname", 1, 5, |it, a, n| {
        let f = |s: &str| {
            // Blanks go and the next letter becomes a capital.
            let (mut o, mut up) = (String::new(), false);
            for c in s.chars() {
                if c.is_whitespace() {
                    up = !o.is_empty();
                } else {
                    if up { o.extend(c.to_uppercase()) } else { o.push(c) }
                    up = false;
                }
            }
            let mut o: String = o.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
            if !o.starts_with(|c: char| c.is_ascii_alphabetic()) || crate::lexer::is_keyword(&o) {
                o.insert(0, 'x');
            }
            o
        };
        let l = a[0].str_list()?;
        let o: Vec<String> = l.iter().map(|s| f(s)).collect();
        Ok(vec![match &a[0] {
            Value::Cell(c) => Arr::new(c.dims.clone(), o.iter().map(|s| Value::from(s.as_str())).collect()).into(),
            Value::Str(s) => Arr::new(s.dims.clone(), o.clone()).into(),
            _ => Value::from(o.first().map_or("x", |s| s.as_str())),
        }, Value::logical(if a[0].is_char() { vec![1, 1] } else { a[0].dims() }, o.iter().zip(&l).map(|(x, y)| x != y).collect())])
    });
    def!(t, "matlab.lang.makeUniqueStrings", 1, 3, |it, a, n| {
        let mut used = a.get(1).map_or(Ok(vec![]), |v| v.str_list())?;
        let mut o = vec![];
        for s in a[0].str_list()? {
            let mut c = s.clone();
            let mut k = 0;
            while used.contains(&c) {
                k += 1;
                c = format!("{s}_{k}");
            }
            used.push(c.clone());
            o.push(c);
        }
        one(match &a[0] {
            Value::Cell(c) => Arr::new(c.dims.clone(), o.iter().map(|s| Value::from(s.as_str())).collect()).into(),
            Value::Str(s) => Value::from(Arr::new(s.dims.clone(), o)),
            _ => Value::from(o[0].as_str()),
        })
    });
    def!(t, "isvarname", 1, 1, |it, a, n| {
        let s = a[0].str_opt().unwrap_or_default();
        one(s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !crate::lexer::is_keyword(&s))
    });
    def!(t, "iskeyword", 1, 1, |it, a, n| one(crate::lexer::is_keyword(&a[0].str()?)));
    def!(t, "which", 1, 1, |it, a, n| {
        let k = a[0].str()?;
        let s = if it.frame().has(&k) {
            format!("{k} is a variable.")
        } else if let Some(p) = it.find_file(&k) {
            p.display().to_string()
        } else if it.is_builtin(&k) {
            format!("built-in ({k})")
        } else {
            format!("'{k}' not found.")
        };
        if n > 0 {
            return one(&*s);
        }
        it.out(&format!("{s}\n"));
        Ok(vec![])
    });
    def!(t, "rehash", 0, 1, |it, a, n| {
        it.rescan();
        Ok(vec![])
    });
    def!(t, "help" | "doc", 0, 1, |it, a, n| {
        let Some(k) = a.first() else {
            let v = it.builtin_names();
            let mut s = format!("RustLab has {} built-in functions:\n\n", v.len());
            for c in v.chunks(6) {
                s += &(c.iter().map(|x| format!("{x:<16}")).collect::<String>().trim_end().to_string() + "\n");
            }
            it.out(&s);
            return Ok(vec![]);
        };
        let k = k.str()?;
        if let Some(p) = it.find_file(&k) {
            // The first comment block of a user file is its help text.
            let src = std::fs::read_to_string(&p).unwrap_or_default();
            let h: Vec<&str> = src.lines().skip_while(|l| !l.trim_start().starts_with('%')).take_while(|l| l.trim_start().starts_with('%')).map(|l| l.trim_start().trim_start_matches('%')).collect();
            it.out(&if h.is_empty() { format!("No help found for {k}.m.\n") } else { h.join("\n") + "\n" });
        } else if it.is_builtin(&k) {
            it.out(&format!("{k} is a RustLab built-in function that follows the MATLAB function of the same name.\n"));
        } else {
            it.out(&format!("'{k}' not found.\n"));
        }
        Ok(vec![])
    });
    def!(t, "format", 0, 2, |it, a, n| {
        if a.is_empty() {
            it.fmt = Default::default();
        }
        for v in &a {
            match v.str()?.to_lowercase().as_str() {
                "short" => it.fmt.style = Style::Short,
                "long" => it.fmt.style = Style::Long,
                "g" if it.fmt.style == Style::Long && a.len() > 1 => it.fmt.style = Style::LongG,
                "e" if it.fmt.style == Style::Long && a.len() > 1 => it.fmt.style = Style::LongE,
                "shortg" | "g" => it.fmt.style = Style::ShortG,
                "longg" => it.fmt.style = Style::LongG,
                "shorte" | "e" => it.fmt.style = Style::ShortE,
                "longe" => it.fmt.style = Style::LongE,
                "bank" => it.fmt.style = Style::Bank,
                "rat" | "rational" => it.fmt.style = Style::Rat,
                "compact" => it.fmt.compact = true,
                "loose" => it.fmt.compact = false,
                s => return err(format!("Unknown format option '{s}'.")),
            }
        }
        Ok(vec![])
    });
    def!(t, "clc" | "home", 0, 0, |it, a, n| {
        it.host.clear_screen();
        Ok(vec![])
    });
    def!(t, "exit" | "quit", 0, 1, |it, a, n| {
        it.quit = true;
        err_id("RustLab:quit", "")
    });
    def!(t, "more" | "diary" | "echo" | "pkg" | "commandwindow", 0, 9, |it, a, n| Ok(vec![]));

    // --- environment ---
    def!(t, "tic", 0, 0, |it, a, n| {
        it.tic = std::time::Instant::now();
        if n > 0 { one(START.with(|s| s.elapsed().as_micros() as f64)) } else { Ok(vec![]) }
    });
    def!(t, "toc", 0, 1, |it, a, n| {
        let s = match a.first() {
            Some(v) => START.with(|s| s.elapsed().as_micros() as f64 - v.scalar().unwrap_or(0.0)) / 1e6,
            None => it.tic.elapsed().as_secs_f64(),
        };
        if n > 0 {
            return one(s);
        }
        it.out(&format!("Elapsed time is {s:.6} seconds.\n"));
        Ok(vec![])
    });
    def!(t, "cputime", 0, 0, |it, a, n| one(START.with(|s| s.elapsed().as_secs_f64())));
    def!(t, "pause", 0, 1, |it, a, n| {
        it.flush_figures();
        match a.first() {
            Some(v) if !v.is_char() => {
                let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(v.scalar()?.max(0.0).min(1e6));
                it.serve_ui(Some(end), |_| false)?;
            }
            Some(_) => {}
            None => {
                it.host.input("");
            }
        }
        Ok(vec![])
    });
    def!(t, "version", 0, 0, |it, a, n| one(concat!("RustLab ", env!("CARGO_PKG_VERSION"))));
    def!(t, "ver", 0, 0, |it, a, n| {
        it.out(concat!("RustLab ", env!("CARGO_PKG_VERSION"), " - MATLAB-compatible environment written in Rust\n"));
        Ok(vec![])
    });
    def!(t, "computer", 0, 0, |it, a, n| one(&*format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)));
    def!(t, "ispc", 0, 0, |it, a, n| one(cfg!(windows)));
    def!(t, "ismac", 0, 0, |it, a, n| one(cfg!(target_os = "macos")));
    def!(t, "isunix", 0, 0, |it, a, n| one(cfg!(unix)));
    def!(t, "getenv", 1, 1, |it, a, n| one(&*std::env::var(a[0].str()?).unwrap_or_default()));
    def!(t, "setenv", 1, 2, |it, a, n| {
        let (k, v) = (a[0].str()?, a.get(1).map_or(Ok(String::new()), |v| v.str())?);
        if k.is_empty() || k.contains(['=', '\0']) || v.contains('\0') {
            return err_id("MATLAB:setenv:InvalidName", format!("'{k}' cannot be the name of an environment variable, or its value is not valid."));
        }
        if a.len() > 1 { std::env::set_var(k, v) } else { std::env::remove_var(k) }
        Ok(vec![])
    });
    def!(t, "system" | "unix", 1, 1, |it, a, n| {
        let c = a[0].str()?;
        let o = shell(&c).output().map_err(|e| MError::new("", e.to_string()))?;
        let s = String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr);
        if n < 2 {
            it.out(&s);
        }
        if n == 0 {
            return Ok(vec![]);
        }
        Ok(vec![(o.status.code().unwrap_or(-1) as f64).into(), Value::from(s.as_str())])
    });
    def!(t, "clock", 0, 0, |it, a, n| one(Tensor::row(civil(now_local()).to_vec())));
    def!(t, "now", 0, 0, |it, a, n| one(now_local() / 86400.0 + 719529.0));
    def!(t, "date", 0, 0, |it, a, n| one(&*datestr(now_local() / 86400.0 + 719529.0, "dd-mmm-yyyy")));
    def!(t, "datestr", 1, 2, |it, a, n| {
        let v = num(&a[0])?;
        let d = if v.re.len() == 6 { datenum(&v.re) } else { a[0].scalar()? };
        let f = a.get(1).and_then(|v| v.str_opt()).unwrap_or(if d.fract() == 0.0 { "dd-mmm-yyyy" } else { "dd-mmm-yyyy HH:MM:SS" }.into());
        if !d.is_finite() || d.abs() > 1e9 {
            return err("DATESTR failed converting date number to date vector.");
        }
        one(&*datestr(d, &f))
    });
}

thread_local! {
    static START: std::time::Instant = std::time::Instant::now();
    /// Local offset from UTC in seconds, asked from the system once.
    static OFFSET: f64 = system_offset().unwrap_or(0.0);
}
/// The command shell of the system with a command for it.
#[cfg(windows)]
fn shell(c: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    // cmd has rules of its own for quotes: with /S it takes off the outer two and keeps the rest.
    let mut p = std::process::Command::new("cmd");
    p.raw_arg(format!("/S /C \"{c}\""));
    crate::builtins::mex::quiet(&mut p);
    p
}
#[cfg(not(windows))]
fn shell(c: &str) -> std::process::Command {
    let mut p = std::process::Command::new("sh");
    p.args(["-c", c]);
    p
}
#[cfg(windows)]
fn system_offset() -> Option<f64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetTimeZoneInformation(info: *mut u8) -> u32;
    }
    // TIME_ZONE_INFORMATION: biases in minutes at 0, 84 (standard) and 168 (daylight).
    #[repr(align(4))]
    struct Info([u8; 172]);
    let mut b = Info([0; 172]);
    // SAFETY: the buffer has the size and alignment of the structure.
    let kind = unsafe { GetTimeZoneInformation(b.0.as_mut_ptr()) };
    let at = |p: usize| i32::from_le_bytes(b.0[p..p + 4].try_into().unwrap());
    let extra = match kind {
        1 => at(84),
        2 => at(168),
        0 => 0,
        _ => return None,
    };
    Some(-(at(0) + extra) as f64 * 60.0)
}
#[cfg(not(windows))]
fn system_offset() -> Option<f64> {
    let o = std::process::Command::new("date").arg("+%z").output().ok()?;
    let v: f64 = String::from_utf8(o.stdout).ok()?.trim().parse().ok()?;
    Some(((v / 100.0).trunc() * 60.0 + v % 100.0) * 60.0)
}
pub(super) fn offset() -> f64 {
    OFFSET.with(|o| *o)
}
pub(super) fn now_local() -> f64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    t + OFFSET.with(|o| *o)
}
/// Unix seconds to [y m d H M S].
pub(super) fn civil(t: f64) -> [f64; 6] {
    let days = (t / 86400.0).floor();
    let s = t - days * 86400.0;
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    [y as f64, m as f64, d as f64, (s / 3600.0).floor(), (s % 3600.0 / 60.0).floor(), s % 60.0]
}
pub(super) fn datenum(v: &[f64]) -> f64 {
    let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
    if v.len() == 1 {
        return v[0];
    }
    if v.iter().any(|x| !x.is_finite() || x.abs() > 1e9) {
        return f64::NAN;
    }
    let (y, m, d) = (g(0) as i64, g(1) as i64, g(2));
    let y = y + (m - 1).div_euclid(12);
    let m = (m - 1).rem_euclid(12) + 1;
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146097 + doe - 719468 + 719529) as f64 + d - 1.0 + (g(3) * 3600.0 + g(4) * 60.0 + g(5)) / 86400.0
}
fn datestr(d: f64, f: &str) -> String {
    let c = civil(((d - 719529.0) * 86400.0 * 1000.0).round() / 1000.0);
    let mon = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][c[1] as usize - 1];
    f.replace("yyyy", &format!("{:04}", c[0]))
        .replace("yy", &format!("{:02}", c[0] % 100.0))
        .replace("dd", &format!("{:02}", c[2]))
        .replace("HH", &format!("{:02}", c[3]))
        .replace("MM", &format!("{:02}", c[4]))
        .replace("SS", &format!("{:02}", c[5].floor()))
        .replace("FFF", &format!("{:03}", (c[5].fract() * 1000.0).floor()))
        .replace("mmm", mon)
        .replace("mm", &format!("{:02}", c[1]))
}

pub fn wildcard(p: &str, s: &str) -> bool {
    match p.split_once('*') {
        None => p == s,
        Some((a, rest)) => s.strip_prefix(a).is_some_and(|s| (0..=s.len()).any(|i| s.is_char_boundary(i) && wildcard(rest, &s[i..]))),
    }
}
fn bytes(v: &Value) -> usize {
    match v {
        Value::Num(t) => t.re.len() * t.class.bytes() * if t.im.is_some() { 2 } else { 1 },
        Value::Str(s) => s.data.iter().map(|x| 54 + 2 * x.len()).sum(),
        Value::Cell(c) => c.data.iter().map(|x| 104 + bytes(x)).sum(),
        Value::Struct(s) => s.keys.len() * 64 + s.elems.data.iter().flatten().map(|x| 104 + bytes(x)).sum::<usize>(),
        Value::Obj(o) if !o.cls.handle => o.values().iter().map(bytes).sum(),
        Value::Sparse(s) => s.re.len() * 16 + s.ptr.len() * 8,
        _ => 8,
    }
}
