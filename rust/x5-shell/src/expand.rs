//! Word expansion for the X5 shell.

use crate::parser::is_name;
use std::fs;
use std::path::Path;

pub trait ShellEnv {
    fn get_var(&self, name: &str) -> Option<String>;
    fn positional(&self) -> &[String];
    fn script_name(&self) -> &str;
    fn last_status(&self) -> i32;
    fn shell_pid(&self) -> i32;
    fn command_subst(&mut self, command: &str) -> String;
}

#[derive(Debug, Clone)]
struct Field {
    text: String,
    glob: bool,
}

struct Buf {
    fields: Vec<Field>,
    cur: String,
    has: bool,
    glob: bool,
}

impl Buf {
    fn new() -> Self {
        Buf {
            fields: Vec::new(),
            cur: String::new(),
            has: false,
            glob: false,
        }
    }

    fn finish(&mut self) {
        if self.has {
            self.fields.push(Field {
                text: std::mem::take(&mut self.cur),
                glob: self.glob,
            });
            self.has = false;
            self.glob = false;
        }
    }

    fn push_quoted(&mut self, s: &str) {
        self.cur.push_str(s);
        self.has = true;
    }

    fn push_literal(&mut self, c: char, do_glob: bool) {
        self.cur.push(c);
        self.has = true;
        if do_glob && matches!(c, '*' | '?' | '[') {
            self.glob = true;
        }
    }

    fn push_expansion(&mut self, s: &str, quoted: bool, split: bool, do_glob: bool) {
        if quoted {
            self.cur.push_str(s);
            self.has = true;
            return;
        }
        if split {
            for ch in s.chars() {
                if ch == ' ' || ch == '\t' || ch == '\n' {
                    self.finish();
                } else {
                    self.cur.push(ch);
                    self.has = true;
                    if do_glob && matches!(ch, '*' | '?' | '[') {
                        self.glob = true;
                    }
                }
            }
        } else {
            self.cur.push_str(s);
            if !s.is_empty() {
                self.has = true;
                if do_glob && s.chars().any(|c| matches!(c, '*' | '?' | '[')) {
                    self.glob = true;
                }
            }
        }
    }
}

pub fn expand_word(env: &mut impl ShellEnv, raw: &str) -> Vec<String> {
    let fields = expand_internal(env, raw, true, true);
    let mut out = Vec::new();
    for f in fields {
        if f.glob && f.text.chars().any(|c| matches!(c, '*' | '?' | '[')) {
            let matches = glob_expand(&f.text);
            if matches.is_empty() {
                out.push(f.text);
            } else {
                out.extend(matches);
            }
        } else {
            out.push(f.text);
        }
    }
    out
}

pub fn expand_single(env: &mut impl ShellEnv, raw: &str) -> String {
    let fields = expand_internal(env, raw, false, false);
    match fields.first() {
        Some(f) => f.text.clone(),
        None => String::new(),
    }
}

fn expand_internal(
    env: &mut impl ShellEnv,
    raw: &str,
    split: bool,
    do_glob: bool,
) -> Vec<Field> {
    let chars: Vec<char> = raw.chars().collect();
    let mut idx = 0usize;
    let mut buf = Buf::new();
    if !chars.is_empty() && chars[0] == '~' && (chars.len() == 1 || chars[1] == '/') {
        let home = env.get_var("HOME").unwrap_or_default();
        buf.push_quoted(&home);
        idx = 1;
    }
    let _ = process_chars(
        env,
        &chars,
        &mut idx,
        None,
        false,
        &mut buf,
        split,
        do_glob,
    );
    buf.finish();
    buf.fields
}

#[allow(clippy::too_many_arguments)]
fn process_chars(
    env: &mut impl ShellEnv,
    chars: &[char],
    idx: &mut usize,
    end_quote: Option<char>,
    in_dquote: bool,
    buf: &mut Buf,
    split: bool,
    do_glob: bool,
) -> Result<(), ()> {
    while *idx < chars.len() {
        let c = chars[*idx];
        if let Some(q) = end_quote {
            if c == q {
                *idx += 1;
                return Ok(());
            }
        }
        match c {
            '\'' if !in_dquote => {
                *idx += 1;
                let mut content = String::new();
                let mut closed = false;
                while *idx < chars.len() {
                    let ch = chars[*idx];
                    *idx += 1;
                    if ch == '\'' {
                        closed = true;
                        break;
                    }
                    content.push(ch);
                }
                if !closed {
                    return Err(());
                }
                buf.push_quoted(&content);
            }
            '"' if !in_dquote => {
                *idx += 1;
                process_chars(env, chars, idx, Some('"'), true, buf, split, do_glob)?;
                buf.push_quoted(""); // preserve empty quoted strings
            }
            '\\' => {
                *idx += 1;
                if *idx >= chars.len() {
                    buf.push_quoted("\\");
                    continue;
                }
                let next = chars[*idx];
                *idx += 1;
                if in_dquote {
                    match next {
                        '$' | '`' | '"' | '\\' => {
                            let mut s = String::new();
                            s.push(next);
                            buf.push_quoted(&s);
                        }
                        '\n' => {}
                        _ => {
                            buf.push_quoted("\\");
                            let mut s = String::new();
                            s.push(next);
                            buf.push_quoted(&s);
                        }
                    }
                } else if next != '\n' {
                    buf.push_literal(next, false);
                }
            }
            '$' => {
                *idx += 1;
                expand_dollar(env, chars, idx, in_dquote, buf, split, do_glob);
            }
            '`' => {
                *idx += 1;
                let mut cmd = String::new();
                let mut closed = false;
                while *idx < chars.len() {
                    let ch = chars[*idx];
                    *idx += 1;
                    if ch == '`' {
                        closed = true;
                        break;
                    }
                    if ch == '\\' && *idx < chars.len() {
                        let n = chars[*idx];
                        *idx += 1;
                        match n {
                            '`' | '$' | '\\' => cmd.push(n),
                            '\n' => {}
                            _ => {
                                cmd.push('\\');
                                cmd.push(n);
                            }
                        }
                    } else {
                        cmd.push(ch);
                    }
                }
                if closed {
                    let out = env.command_subst(&cmd);
                    let trimmed = out.trim_end_matches('\n');
                    buf.push_expansion(trimmed, in_dquote, split && !in_dquote, do_glob);
                }
            }
            _ => {
                *idx += 1;
                if in_dquote {
                    let mut s = String::new();
                    s.push(c);
                    buf.push_quoted(&s);
                } else {
                    buf.push_literal(c, do_glob);
                }
            }
        }
    }
    if end_quote.is_some() {
        Err(())
    } else {
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn expand_dollar(
    env: &mut impl ShellEnv,
    chars: &[char],
    idx: &mut usize,
    in_dquote: bool,
    buf: &mut Buf,
    split: bool,
    do_glob: bool,
) {
    if *idx >= chars.len() {
        buf.push_expansion("$", in_dquote, false, false);
        if in_dquote {
            buf.push_quoted("");
        }
        return;
    }
    let c = chars[*idx];
    if c == '(' {
        // Check for arithmetic $(( ... ))
        if *idx + 1 < chars.len() && chars[*idx + 1] == '(' {
            let expr_start = *idx + 2;
            let mut j = expr_start;
            let mut depth = 0i32;
            let mut end: Option<(usize, usize)> = None;
            while j < chars.len() {
                if chars[j] == '(' {
                    depth += 1;
                } else if chars[j] == ')' {
                    if depth > 0 {
                        depth -= 1;
                    } else {
                        if j + 1 < chars.len() && chars[j + 1] == ')' {
                            end = Some((j, j + 2));
                            break;
                        }
                        break;
                    }
                }
                j += 1;
            }
            if let Some((expr_end, next)) = end {
                let expr: String = chars[expr_start..expr_end].iter().collect();
                let val = eval_arith(env, &expr);
                *idx = next;
                let s = val.to_string();
                buf.push_expansion(&s, in_dquote, split && !in_dquote, do_glob);
                return;
            }
            // Fall through as command substitution with broken syntax; consume rest.
            *idx = chars.len();
            return;
        }
        // Command substitution $( ... )
        let start = *idx + 1;
        let mut j = start;
        let mut depth = 1i32;
        let mut quote: Option<char> = None;
        while j < chars.len() {
            let ch = chars[j];
            if let Some(q) = quote {
                if ch == '\\' && q == '"' && j + 1 < chars.len() {
                    j += 2;
                    continue;
                }
                if ch == q {
                    quote = None;
                }
            } else {
                match ch {
                    '\'' | '"' => quote = Some(ch),
                    '\\' => {
                        j += 2;
                        continue;
                    }
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            j += 1;
        }
        if depth == 0 && j < chars.len() {
            let inner: String = chars[start..j].iter().collect();
            *idx = j + 1;
            let out = env.command_subst(&inner);
            let trimmed = out.trim_end_matches('\n');
            buf.push_expansion(trimmed, in_dquote, split && !in_dquote, do_glob);
        } else {
            *idx = chars.len();
        }
        return;
    }
    if c == '{' {
        let start = *idx + 1;
        let mut j = start;
        while j < chars.len() && chars[j] != '}' {
            j += 1;
        }
        if j >= chars.len() {
            *idx = chars.len();
            return;
        }
        let inner: String = chars[start..j].iter().collect();
        *idx = j + 1;
        let (name, op, word) = parse_braced(&inner);
        let value = special_value(env, &name);
        let out = match op {
            None => value.unwrap_or_default(),
            Some((opc, colon)) => match opc {
                '-' | '=' => {
                    let missing = match &value {
                        None => true,
                        Some(v) => colon && v.is_empty(),
                    };
                    if missing {
                        expand_single(env, &word)
                    } else {
                        value.unwrap_or_default()
                    }
                }
                '+' => {
                    let present = match &value {
                        None => false,
                        Some(v) => !colon || !v.is_empty(),
                    };
                    if present {
                        expand_single(env, &word)
                    } else {
                        String::new()
                    }
                }
                '?' => value.unwrap_or_default(),
                _ => value.unwrap_or_default(),
            },
        };
        buf.push_expansion(&out, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c == '?' {
        *idx += 1;
        let s = env.last_status().to_string();
        buf.push_expansion(&s, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c == '#' {
        *idx += 1;
        let s = env.positional().len().to_string();
        buf.push_expansion(&s, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c == '$' {
        *idx += 1;
        let s = env.shell_pid().to_string();
        buf.push_expansion(&s, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c == '!' || c == '-' {
        *idx += 1;
        buf.push_expansion("", in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c == '*' || c == '@' {
        *idx += 1;
        let joined = env.positional().join(" ");
        buf.push_expansion(&joined, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c.is_ascii_digit() {
        *idx += 1;
        let val = if c == '0' {
            env.script_name().to_string()
        } else {
            let n = (c as u8 - b'0') as usize;
            env.positional().get(n - 1).cloned().unwrap_or_default()
        };
        buf.push_expansion(&val, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    if c.is_ascii_alphabetic() || c == '_' {
        let start = *idx;
        while *idx < chars.len() && (chars[*idx].is_ascii_alphanumeric() || chars[*idx] == '_') {
            *idx += 1;
        }
        let name: String = chars[start..*idx].iter().collect();
        let val = env.get_var(&name).unwrap_or_default();
        buf.push_expansion(&val, in_dquote, split && !in_dquote, do_glob);
        return;
    }
    // Literal '$'.
    buf.push_expansion("$", in_dquote, false, false);
    if in_dquote {
        buf.push_quoted("");
    }
}

fn parse_braced(inner: &str) -> (String, Option<(char, bool)>, String) {
    // Returns (name, Some((operator, colon)), word).
    let chars: Vec<char> = inner.chars().collect();
    let mut i = 0;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
        i += 1;
    }
    let name: String = chars[..i].iter().collect();
    if i >= chars.len() {
        return (name, None, String::new());
    }
    let mut j = i;
    let mut colon = false;
    if chars[j] == ':' && j + 1 < chars.len() {
        colon = true;
        j += 1;
    }
    let opc = chars[j];
    if !matches!(opc, '-' | '=' | '+' | '?') {
        return (name, None, String::new());
    }
    j += 1;
    let word: String = chars[j..].iter().collect();
    (name, Some((opc, colon)), word)
}

fn special_value(env: &impl ShellEnv, name: &str) -> Option<String> {
    match name {
        "?" => Some(env.last_status().to_string()),
        "#" => Some(env.positional().len().to_string()),
        "$" => Some(env.shell_pid().to_string()),
        "*" | "@" => Some(env.positional().join(" ")),
        "0" => Some(env.script_name().to_string()),
        _ => env.get_var(name),
    }
}

fn glob_expand(pattern: &str) -> Vec<String> {
    let absolute = pattern.starts_with('/');
    let comps: Vec<&str> = pattern
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();
    let mut cur: Vec<String> = vec![if absolute { "/".to_string() } else { String::new() }];
    for comp in comps {
        let wildcard = comp.chars().any(|c| matches!(c, '*' | '?' | '['));
        let mut next: Vec<String> = Vec::new();
        for base in &cur {
            if wildcard {
                let dir = if base.is_empty() {
                    "."
                } else if base == "/" {
                    "/"
                } else {
                    base.as_str()
                };
                if let Ok(rd) = fs::read_dir(dir) {
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        if name.starts_with('.') && !comp.starts_with('.') {
                            continue;
                        }
                        if x5_coreutils::glob_match(comp, &name) {
                            next.push(join_display(base, &name));
                        }
                    }
                }
            } else {
                let p = join_display(base, comp);
                if Path::new(&p).exists() {
                    next.push(p);
                }
            }
        }
        cur = next;
    }
    cur.sort();
    cur
}

fn join_display(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_string()
    } else if base == "/" {
        format!("/{}", name)
    } else {
        format!("{}/{}", base, name)
    }
}

// ------------------------- arithmetic $(( ... )) -------------------------

struct Arith<'a> {
    chars: Vec<char>,
    pos: usize,
    env: &'a mut dyn FnMut(&str) -> i64,
}

fn eval_arith(env: &mut impl ShellEnv, expr: &str) -> i64 {
    let mut lookup = |name: &str| -> i64 {
        env.get_var(name)
            .and_then(|v| v.trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let mut a = Arith {
        chars: expr.chars().collect(),
        pos: 0,
        env: &mut lookup,
    };
    a.expr()
}

impl<'a> Arith<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len() && self.chars[self.pos].is_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_ws();
        self.chars.get(self.pos).copied()
    }

    fn expr(&mut self) -> i64 {
        let mut v = self.term();
        loop {
            match self.peek() {
                Some('+') => {
                    self.pos += 1;
                    v = v.wrapping_add(self.term());
                }
                Some('-') => {
                    self.pos += 1;
                    v = v.wrapping_sub(self.term());
                }
                _ => break,
            }
        }
        v
    }

    fn term(&mut self) -> i64 {
        let mut v = self.unary();
        loop {
            match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    v = v.wrapping_mul(self.unary());
                }
                Some('/') => {
                    self.pos += 1;
                    let d = self.unary();
                    v = if d == 0 { 0 } else { v / d };
                }
                Some('%') => {
                    self.pos += 1;
                    let d = self.unary();
                    v = if d == 0 { 0 } else { v % d };
                }
                _ => break,
            }
        }
        v
    }

    fn unary(&mut self) -> i64 {
        match self.peek() {
            Some('-') => {
                self.pos += 1;
                self.unary().wrapping_neg()
            }
            Some('+') => {
                self.pos += 1;
                self.unary()
            }
            Some('!') => {
                self.pos += 1;
                if self.unary() == 0 { 1 } else { 0 }
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> i64 {
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let v = self.expr();
                if self.peek() == Some(')') {
                    self.pos += 1;
                }
                v
            }
            Some(c) if c.is_ascii_digit() => {
                let start = self.pos;
                while self.pos < self.chars.len() && self.chars[self.pos].is_ascii_alphanumeric() {
                    self.pos += 1;
                }
                let s: String = self.chars[start..self.pos].iter().collect();
                if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                    i64::from_str_radix(hex, 16).unwrap_or(0)
                } else {
                    s.parse().unwrap_or(0)
                }
            }
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                let start = self.pos;
                while self.pos < self.chars.len()
                    && (self.chars[self.pos].is_ascii_alphanumeric() || self.chars[self.pos] == '_')
                {
                    self.pos += 1;
                }
                let name: String = self.chars[start..self.pos].iter().collect();
                (self.env)(&name)
            }
            _ => 0,
        }
    }
}

#[allow(dead_code)]
fn _is_name_used(s: &str) -> bool {
    is_name(s)
}
