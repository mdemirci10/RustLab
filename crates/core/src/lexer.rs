//! Tokeniser. Handles the context-sensitive parts of MATLAB: quote vs transpose,
//! whitespace inside brackets, command syntax, block comments and continuations.
use crate::value::{MError, R};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Num(f64, String),
    Imag(f64, String),
    Str(String),
    DStr(String),
    Ident(Rc<str>),
    Kw(&'static str),
    /// `end` used inside an index expression
    EndIdx,
    Op(&'static str),
    Newline,
    /// Command syntax: `hold on`
    Command(Rc<str>, Vec<String>),
    Eof,
}
#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
    /// preceded by whitespace
    pub sp: bool,
}

const KEYWORDS: &[&str] = &[
    "if", "elseif", "else", "end", "for", "parfor", "while", "switch", "case", "otherwise", "function", "return", "break", "continue", "try", "catch", "global", "persistent", "classdef",
];
/// Keywords only where a class or a function header makes them so.
const BLOCKS: &[&str] = &["properties", "methods", "events", "enumeration", "arguments"];
pub fn is_keyword(s: &str) -> bool {
    KEYWORDS.contains(&s)
}
/// Functions that are habitually called with command syntax.
const COMMANDS: &[&str] = &[
    "format", "hold", "close", "clear", "clearvars", "clc", "clf", "cd", "ls", "dir", "axis", "grid", "load", "save", "help", "doc", "type", "more", "warning", "addpath", "rmpath", "colormap", "figure", "open", "edit", "run", "mkdir", "rmdir", "delete",
    "diary", "who", "whos", "which", "shading", "disp", "view", "box", "legend", "pkg", "echo", "tic", "toc", "print",
];
const OPS: &[&str] = &[
    "...", ".^'", "==", "~=", "!=", "<=", ">=", "&&", "||", ".*", "./", ".\\", ".^", ".'", "+", "-", "*", "/", "\\", "^", "<", ">", "=", "&", "|", "~", "!", ",", ";", ":", "(", ")", "[", "]", "{", "}", ".", "@", "?",
];

pub fn lex(src: &str) -> R<Vec<Token>> {
    let c: Vec<char> = src.chars().collect();
    let mut out: Vec<Token> = Vec::new();
    let mut i = 0;
    let mut line = 1u32;
    let mut stack: Vec<char> = Vec::new();
    let mut sp = false;
    // Open blocks, and whether an `arguments` block may start here.
    let mut blocks: Vec<&str> = vec![];
    let mut header = false;
    let fail = |line: u32, m: &str| -> MError { MError::new("MATLAB:m_syntax", format!("Error: Line: {line}\n{m}")) };

    while i < c.len() {
        let ch = c[i];
        let at_line_start = c[..i].iter().rev().take_while(|x| **x != '\n').all(|x| x.is_whitespace());
        let stmt_start = stack.is_empty() && out.last().map_or(true, |t| matches!(t.tok, Tok::Newline | Tok::Op(";") | Tok::Op(",")));
        // Block comments: %{ and %} alone on their lines.
        if at_line_start && (ch == '%' || ch == '#') && c.get(i + 1) == Some(&'{') {
            let rest: String = c[i + 2..].iter().take_while(|x| **x != '\n').collect();
            if rest.trim().is_empty() {
                let mut depth = 0;
                loop {
                    let l: String = c[i..].iter().take_while(|x| **x != '\n').collect();
                    match l.trim() {
                        "%{" | "#{" => depth += 1,
                        "%}" | "#}" => depth -= 1,
                        _ => {}
                    }
                    i += l.chars().count();
                    if depth == 0 || i >= c.len() {
                        break;
                    }
                    i += 1;
                    line += 1;
                }
                continue;
            }
        }
        let in_matrix = matches!(stack.last(), Some('[' | '{'));
        if ch == '%' || (ch == '#' && at_line_start) {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '\n' {
            if in_matrix || stack.is_empty() {
                out.push(Token { tok: Tok::Newline, line, sp });
            }
            line += 1;
            i += 1;
            sp = true;
            if stack.is_empty() {
                sp = false;
            }
            continue;
        }
        if ch.is_whitespace() || ch == '\u{feff}' {
            i += 1;
            sp = true;
            continue;
        }
        if c[i..].starts_with(&['.', '.', '.']) {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
            i += 1;
            line += 1;
            sp = true;
            continue;
        }
        if stmt_start && ch == '!' {
            let l: String = c[i + 1..].iter().take_while(|x| **x != '\n').collect();
            i += 1 + l.chars().count();
            out.push(Token { tok: Tok::Command("system".into(), vec![l.trim().into()]), line, sp });
            continue;
        }
        if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(|x| x.is_ascii_digit())) {
            let s = i;
            let v;
            if ch == '0' && matches!(c.get(i + 1), Some('x' | 'X' | 'b' | 'B')) && c.get(i + 2).is_some_and(|x| x.is_ascii_hexdigit()) {
                let radix = if matches!(c[i + 1], 'x' | 'X') { 16 } else { 2 };
                i += 2;
                let mut n = 0f64;
                while i < c.len() && c[i].is_digit(radix) {
                    n = n * radix as f64 + c[i].to_digit(radix).unwrap() as f64;
                    i += 1;
                }
                v = n;
            } else {
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
                // `1.*x`, `1./x`, `1.^x` and `1.'` keep the dot with the operator.
                if i < c.len() && c[i] == '.' && !matches!(c.get(i + 1), Some('*' | '/' | '\\' | '^' | '\'')) && !c[i..].starts_with(&['.', '.', '.']) {
                    i += 1;
                    while i < c.len() && c[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                if i < c.len() && matches!(c[i], 'e' | 'E' | 'd' | 'D') {
                    let mut j = i + 1;
                    if matches!(c.get(j), Some('+' | '-')) {
                        j += 1;
                    }
                    if c.get(j).is_some_and(|x| x.is_ascii_digit()) {
                        while j < c.len() && c[j].is_ascii_digit() {
                            j += 1;
                        }
                        i = j;
                    }
                }
                let t: String = c[s..i].iter().collect::<String>().to_lowercase().replace('d', "e");
                v = t.parse().map_err(|_| fail(line, "Invalid number."))?;
            }
            let mut text: String = c[s..i].iter().collect();
            let imag = matches!(c.get(i), Some('i' | 'j')) && !c.get(i + 1).is_some_and(|x| x.is_alphanumeric() || *x == '_');
            if imag {
                text.push('i');
                i += 1;
            } else if c.get(i).is_some_and(|x| x.is_alphabetic() || *x == '_') {
                return Err(fail(line, "Invalid expression. Check for missing multiplication operator, missing or unbalanced delimiters, or other syntax error."));
            }
            out.push(Token { tok: if imag { Tok::Imag(v, text) } else { Tok::Num(v, text) }, line, sp });
            sp = false;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let s = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            let w: String = c[s..i].iter().collect();
            let after_dot = !sp && matches!(out.last(), Some(Token { tok: Tok::Op("."), .. }));
            let decl = matches!(blocks.last(), Some(&"properties" | &"events" | &"enumeration" | &"arguments"));
            if !after_dot && stmt_start && !decl {
                let place = if w == "arguments" { header } else { blocks.last() == Some(&"classdef") };
                let next = c[i..].iter().find(|x| !matches!(x, ' ' | '\t' | '\r'));
                if let Some(k) = BLOCKS.iter().find(|k| place && **k == w && matches!(next, None | Some('\n' | '(' | '%' | ';' | ','))) {
                    blocks.push(k);
                    out.push(Token { tok: Tok::Kw(k), line, sp });
                    sp = false;
                    continue;
                }
                header = w == "function";
            }
            if !after_dot {
                if let Some(k) = KEYWORDS.iter().find(|k| **k == w) {
                    if stack.is_empty() {
                        match *k {
                            "end" => {
                                header = blocks.pop() == Some("arguments");
                            }
                            "if" | "for" | "parfor" | "while" | "switch" | "try" | "function" | "classdef" => blocks.push(k),
                            _ => {}
                        }
                        out.push(Token { tok: Tok::Kw(k), line, sp });
                        sp = false;
                        continue;
                    }
                    if w == "end" {
                        out.push(Token { tok: Tok::EndIdx, line, sp });
                        sp = false;
                        continue;
                    }
                }
                if stmt_start && !decl {
                    if let Some((args, n)) = command_args(&w, &c[i..]) {
                        out.push(Token { tok: Tok::Command(w.as_str().into(), args), line, sp });
                        i += n;
                        sp = false;
                        continue;
                    }
                }
            }
            out.push(Token { tok: Tok::Ident(w.as_str().into()), line, sp });
            sp = false;
            continue;
        }
        if ch == '"' || ch == '\'' {
            let transpose = ch == '\''
                && match out.last().map(|t| &t.tok) {
                    Some(Tok::Num(..) | Tok::Imag(..) | Tok::Ident(_) | Tok::EndIdx | Tok::Str(_) | Tok::DStr(_)) => !(sp && in_matrix),
                    Some(Tok::Op(")" | "]" | "}" | "'" | ".'")) => !(sp && in_matrix),
                    _ => false,
                };
            if transpose {
                out.push(Token { tok: Tok::Op("'"), line, sp });
                sp = false;
                i += 1;
                continue;
            }
            let mut s = String::new();
            i += 1;
            loop {
                match c.get(i) {
                    None | Some('\n') => {
                        return Err(fail(line, if ch == '"' { "String is not terminated properly." } else { "Character vector is not terminated properly." }));
                    }
                    Some(x) if *x == ch => {
                        if c.get(i + 1) == Some(&ch) {
                            s.push(ch);
                            i += 2;
                        } else {
                            i += 1;
                            break;
                        }
                    }
                    Some(x) => {
                        s.push(*x);
                        i += 1;
                    }
                }
            }
            out.push(Token { tok: if ch == '"' { Tok::DStr(s) } else { Tok::Str(s) }, line, sp });
            sp = false;
            continue;
        }
        let op = OPS.iter().find(|o| c[i..].iter().take(o.len()).collect::<String>() == **o);
        let Some(op) = op else {
            return Err(fail(line, &format!("Invalid text character '{ch}'. Check for unsupported symbol, invisible character, or pasting of non-ASCII characters.")));
        };
        i += op.len();
        match *op {
            "(" | "[" | "{" => stack.push(ch),
            ")" | "]" | "}" => {
                let want = match ch {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if stack.pop() != Some(want) {
                    return Err(fail(line, &format!("Invalid expression. Unbalanced '{ch}'.")));
                }
            }
            _ => {}
        }
        let op = match *op {
            "!=" => "~=",
            "!" => "~",
            o => o,
        };
        out.push(Token { tok: Tok::Op(op), line, sp });
        sp = false;
    }
    if let Some(o) = stack.last() {
        return Err(MError::new("MATLAB:m_incomplete", format!("Error: Line: {line}\nInvalid expression. When calling a function or indexing a variable, use parentheses. Otherwise, check for mismatched delimiters. ('{o}' is not closed.)")));
    }
    out.push(Token { tok: Tok::Newline, line, sp: false });
    out.push(Token { tok: Tok::Eof, line, sp: false });
    Ok(out)
}

/// Decide whether `word rest...` is command syntax; returns arguments and consumed length.
fn command_args(word: &str, rest: &[char]) -> Option<(Vec<String>, usize)> {
    let ws = rest.iter().take_while(|x| **x == ' ' || **x == '\t').count();
    if ws == 0 {
        return None;
    }
    let first = *rest.get(ws)?;
    if matches!(first, '\n' | '\r' | '=' | '(' | ';' | ',' | '%') {
        // `x == 1` and `x = 1` are expressions; nothing after the word is a plain call.
        return None;
    }
    let next = rest.get(ws + 1).copied().unwrap_or('\n');
    let known = COMMANDS.contains(&word);
    if first.is_alphabetic() || first == '_' {
        // An identifier directly after another identifier can only be command syntax,
        // unless it is an assignment to a known-command name.
    } else if known {
        if "+-*/\\^<>&|~.:".contains(first) && next.is_whitespace() || (first == '~' && next == '=') {
            return None;
        }
    } else {
        return None;
    }
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut i = ws;
    let mut quote = false;
    while i < rest.len() {
        let ch = rest[i];
        if quote {
            if ch == '\n' {
                break;
            }
            if ch == '\'' {
                if rest.get(i + 1) == Some(&'\'') {
                    cur.push('\'');
                    i += 1;
                } else {
                    quote = false;
                }
            } else {
                cur.push(ch);
            }
        } else {
            match ch {
                // `syms f(x,y)`
                ',' if word == "syms" && cur.contains('(') && !cur.contains(')') => cur.push(ch),
                // `codegen f -args {0, zeros(3, 1)}`
                '{' if word == "codegen" => {
                    let mut d = 0;
                    let n = rest[i..].iter().take_while(|x| **x != '\n').position(|x| {
                        d += (*x == '{') as i32 - (*x == '}') as i32;
                        d == 0
                    });
                    let n = n.unwrap_or(0);
                    cur.extend(&rest[i..=i + n]);
                    (i, has) = (i + n, true);
                }
                '\n' | '\r' | ';' | ',' | '%' => break,
                '\'' => {
                    quote = true;
                    has = true;
                }
                ' ' | '\t' => {
                    if has {
                        args.push(std::mem::take(&mut cur));
                        has = false;
                    }
                }
                _ => {
                    cur.push(ch);
                    has = true;
                }
            }
        }
        i += 1;
    }
    if has {
        args.push(cur);
    }
    Some((args, i))
}
