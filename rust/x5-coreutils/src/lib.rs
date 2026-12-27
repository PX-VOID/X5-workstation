//! X5 minimal core commands, built as one multi-call applet binary.
//!
//! Usage: x5core <applet> [args...]
//! Applets: ls cat cp mv rm mkdir touch echo grep find head tail wc chmod
//!          true false sleep env

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub fn main_applet() -> i32 {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("x5core: missing applet name");
        return 2;
    }
    let name = args[0].as_str();
    let rest = &args[1..];
    match name {
        "ls" => ls(rest),
        "cat" => cat(rest),
        "cp" => cp(rest),
        "mv" => mv(rest),
        "rm" => rm(rest),
        "mkdir" => mkdir(rest),
        "touch" => touch(rest),
        "echo" => echo(rest),
        "grep" => grep(rest),
        "find" => find(rest),
        "head" => head(rest),
        "tail" => tail(rest),
        "wc" => wc(rest),
        "chmod" => chmod(rest),
        "true" => 0,
        "false" => 1,
        "sleep" => sleep_cmd(rest),
        "env" => env_cmd(rest),
        _ => {
            eprintln!("x5core: unknown applet: {}", name);
            2
        }
    }
}

fn ls(args: &[String]) -> i32 {
    let mut long = false;
    let mut all = false;
    let mut paths: Vec<String> = Vec::new();

    for a in args {
        match a.as_str() {
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 => {
                for ch in s[1..].chars() {
                    match ch {
                        'l' => long = true,
                        'a' => all = true,
                        '1' => {}
                        'h' => {}
                        other => {
                            eprintln!("ls: unknown option: -{}", other);
                            return 2;
                        }
                    }
                }
            }
            _ => paths.push(a.clone()),
        }
    }
    if paths.is_empty() {
        paths.push(".".to_string());
    }

    let mut status = 0;
    let multiple = paths.len() > 1;
    let tty = unsafe { libc::isatty(1) } == 1;
    for (i, path) in paths.iter().enumerate() {
        match ls_path(path, long, all, tty) {
            Ok(lines) => {
                if multiple {
                    if i > 0 {
                        println!();
                    }
                    println!("{}:", path);
                }
                for line in lines {
                    println!("{}", line);
                }
            }
            Err(e) => {
                eprintln!("ls: {}: {}", path, e);
                status = 1;
            }
        }
    }
    status
}

fn mode_string(mode: u32, is_dir: bool) -> String {
    let mut s = String::with_capacity(10);
    s.push(if is_dir { 'd' } else { '-' });
    for shift in [6, 3, 0] {
        s.push(if mode & (4 << shift) != 0 { 'r' } else { '-' });
        s.push(if mode & (2 << shift) != 0 { 'w' } else { '-' });
        s.push(if mode & (1 << shift) != 0 { 'x' } else { '-' });
    }
    s
}

fn ls_path(path: &str, long: bool, all: bool, tty: bool) -> io::Result<Vec<String>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() {
        if long {
            return Ok(vec![format!(
                "{} {:>8} {}",
                mode_string(meta.permissions().mode(), false),
                meta.len(),
                path
            )]);
        }
        return Ok(vec![path.to_string()]);
    }

    let mut entries: Vec<(String, Option<fs::Metadata>)> = Vec::new();
    if all {
        entries.push((".".to_string(), fs::symlink_metadata(path).ok()));
        if let Some(parent) = Path::new(path).parent() {
            let p = if parent.as_os_str().is_empty() {
                ".."
            } else {
                parent.to_str().unwrap_or("..")
            };
            entries.push(("..".to_string(), fs::symlink_metadata(p).ok()));
        } else {
            entries.push(("..".to_string(), None));
        }
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !all && name.starts_with('.') {
            continue;
        }
        entries.push((name, entry.metadata().ok()));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    if long {
        Ok(entries
            .into_iter()
            .map(|(name, meta)| match meta {
                Some(m) => format!(
                    "{} {:>8} {}",
                    mode_string(m.permissions().mode(), m.is_dir()),
                    m.len(),
                    name
                ),
                None => name,
            })
            .collect())
    } else if tty {
        let names: Vec<String> = entries.into_iter().map(|(n, _)| n).collect();
        Ok(vec![names.join("  ")])
    } else {
        // One name per line when output is not a terminal (POSIX behavior).
        Ok(entries.into_iter().map(|(n, _)| n).collect())
    }
}

fn cat(args: &[String]) -> i32 {
    let outputs: Vec<String> = args.iter().filter(|a| *a != "--").cloned().collect();
    let mut status = 0;
    if outputs.is_empty() {
        let stdin = io::stdin();
        let mut lock = stdin.lock();
        let stdout = io::stdout();
        let mut out = stdout.lock();
        if io::copy(&mut lock, &mut out).is_err() {
            status = 1;
        }
        return status;
    }
    for path in outputs {
        match File::open(&path) {
            Ok(mut f) => {
                let stdout = io::stdout();
                let mut out = stdout.lock();
                if let Err(e) = io::copy(&mut f, &mut out) {
                    eprintln!("cat: {}: {}", path, e);
                    status = 1;
                }
            }
            Err(e) => {
                eprintln!("cat: {}: {}", path, e);
                status = 1;
            }
        }
    }
    status
}

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.is_dir() {
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let name = entry.file_name();
            copy_recursive(&entry.path(), &dst.join(name))?;
        }
        let _ = fs::set_permissions(dst, fs::Permissions::from_mode(meta.permissions().mode()));
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

fn cp(args: &[String]) -> i32 {
    let mut recursive = false;
    let mut operands: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "-r" | "-R" | "-a" => recursive = true,
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 => {
                if s.chars().skip(1).all(|c| c == 'r' || c == 'R' || c == 'a' || c == 'f' || c == 'v') {
                    if s.contains('r') || s.contains('R') || s.contains('a') {
                        recursive = true;
                    }
                } else {
                    eprintln!("cp: unknown option: {}", s);
                    return 2;
                }
            }
            _ => operands.push(a.clone()),
        }
    }
    if operands.len() < 2 {
        eprintln!("cp: missing file operand");
        return 2;
    }
    let dst_arg = operands.pop().unwrap();
    let dst = Path::new(&dst_arg);
    let dst_is_dir = dst.is_dir();
    if operands.len() > 1 && !dst_is_dir {
        eprintln!("cp: target '{}' is not a directory", dst_arg);
        return 1;
    }
    let mut status = 0;
    for src_arg in operands {
        let src = Path::new(&src_arg);
        let target = if dst_is_dir {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            dst.to_path_buf()
        };
        let result = if src.is_dir() {
            if !recursive {
                eprintln!("cp: -r not specified; omitting directory '{}'", src_arg);
                status = 1;
                continue;
            }
            copy_recursive(src, &target)
        } else {
            match fs::copy(src, &target) {
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            }
        };
        if let Err(e) = result {
            eprintln!("cp: cannot copy '{}' to '{}': {}", src_arg, target.display(), e);
            status = 1;
        }
    }
    status
}

fn mv(args: &[String]) -> i32 {
    let mut operands: Vec<String> = Vec::new();
    for a in args {
        if a == "--" {
            continue;
        }
        if a.starts_with('-') && a.len() > 1 {
            eprintln!("mv: unknown option: {}", a);
            return 2;
        }
        operands.push(a.clone());
    }
    if operands.len() < 2 {
        eprintln!("mv: missing file operand");
        return 2;
    }
    let dst_arg = operands.pop().unwrap();
    let dst = Path::new(&dst_arg);
    let dst_is_dir = dst.is_dir();
    if operands.len() > 1 && !dst_is_dir {
        eprintln!("mv: target '{}' is not a directory", dst_arg);
        return 1;
    }
    let mut status = 0;
    for src_arg in operands {
        let src = Path::new(&src_arg);
        let target = if dst_is_dir {
            dst.join(src.file_name().unwrap_or_default())
        } else {
            dst.to_path_buf()
        };
        if let Err(e) = fs::rename(src, &target) {
            // Cross-device fallback: copy then remove.
            let copied = if src.is_dir() {
                copy_recursive(src, &target)
            } else {
                fs::copy(src, &target).map(|_| ())
            };
            if copied.is_ok() {
                let removed = if src.is_dir() {
                    fs::remove_dir_all(src)
                } else {
                    fs::remove_file(src)
                };
                if let Err(e2) = removed {
                    eprintln!("mv: cannot remove '{}': {}", src_arg, e2);
                    status = 1;
                }
            } else {
                eprintln!("mv: cannot move '{}' to '{}': {}", src_arg, target.display(), e);
                status = 1;
            }
        }
    }
    status
}

fn rm(args: &[String]) -> i32 {
    let mut recursive = false;
    let mut force = false;
    let mut operands: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 => {
                for ch in s[1..].chars() {
                    match ch {
                        'r' | 'R' => recursive = true,
                        'f' => force = true,
                        other => {
                            eprintln!("rm: unknown option: -{}", other);
                            return 2;
                        }
                    }
                }
            }
            _ => operands.push(a.clone()),
        }
    }
    if operands.is_empty() {
        if force {
            return 0;
        }
        eprintln!("rm: missing operand");
        return 2;
    }
    let mut status = 0;
    for path in operands {
        let p = Path::new(&path);
        let meta = match fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) => {
                if !force {
                    eprintln!("rm: cannot remove '{}': {}", path, e);
                    status = 1;
                }
                continue;
            }
        };
        let result = if meta.is_dir() {
            if recursive {
                fs::remove_dir_all(p)
            } else {
                eprintln!("rm: cannot remove '{}': Is a directory", path);
                status = 1;
                continue;
            }
        } else {
            fs::remove_file(p)
        };
        if let Err(e) = result {
            if !force {
                eprintln!("rm: cannot remove '{}': {}", path, e);
                status = 1;
            }
        }
    }
    status
}

fn mkdir(args: &[String]) -> i32 {
    let mut parents = false;
    let mut operands: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "-p" => parents = true,
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("mkdir: unknown option: {}", s);
                return 2;
            }
            _ => operands.push(a.clone()),
        }
    }
    if operands.is_empty() {
        eprintln!("mkdir: missing operand");
        return 2;
    }
    let mut status = 0;
    for path in operands {
        let result = if parents {
            fs::create_dir_all(&path)
        } else {
            fs::create_dir(&path)
        };
        if let Err(e) = result {
            eprintln!("mkdir: cannot create directory '{}': {}", path, e);
            status = 1;
        }
    }
    status
}

fn touch(args: &[String]) -> i32 {
    let mut status = 0;
    let mut any = false;
    for path in args {
        if path == "--" {
            continue;
        }
        if path.starts_with('-') && path.len() > 1 {
            eprintln!("touch: unknown option: {}", path);
            return 2;
        }
        any = true;
        match OpenOptions::new().create(true).append(true).open(path) {
            Ok(_) => {}
            Err(e) => {
                eprintln!("touch: cannot touch '{}': {}", path, e);
                status = 1;
            }
        }
    }
    if !any {
        eprintln!("touch: missing file operand");
        return 2;
    }
    status
}

fn echo(args: &[String]) -> i32 {
    let mut newline = true;
    let mut start = 0;
    if args.first().map(|s| s.as_str()) == Some("-n") {
        newline = false;
        start = 1;
    }
    let text = args[start..].join(" ");
    if newline {
        println!("{}", text);
    } else {
        print!("{}", text);
        let _ = io::stdout().flush();
    }
    0
}

fn sleep_cmd(args: &[String]) -> i32 {
    let secs: f64 = match args.first().and_then(|s| s.parse().ok()) {
        Some(v) if v >= 0.0 => v,
        _ => {
            eprintln!("sleep: invalid time interval");
            return 2;
        }
    };
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
    0
}

fn env_cmd(_args: &[String]) -> i32 {
    let mut vars: Vec<(String, String)> = env::vars().collect();
    vars.sort();
    for (k, v) in vars {
        println!("{}={}", k, v);
    }
    0
}

fn chmod(args: &[String]) -> i32 {
    let mut silent = false;
    let mut operands: Vec<String> = Vec::new();
    for a in args {
        if a == "-f" {
            silent = true;
        } else if a == "--" {
            continue;
        } else {
            operands.push(a.clone());
        }
    }
    if operands.len() < 2 {
        eprintln!("chmod: missing operand");
        return 2;
    }
    let mode_arg = &operands[0];
    let files = &operands[1..];
    let mut status = 0;
    for file in files {
        let meta = match fs::metadata(file) {
            Ok(m) => m,
            Err(e) => {
                if !silent {
                    eprintln!("chmod: cannot access '{}': {}", file, e);
                }
                status = 1;
                continue;
            }
        };
        let old = meta.permissions().mode() & 0o7777;
        let new_mode = match parse_mode(mode_arg, old) {
            Some(m) => m,
            None => {
                eprintln!("chmod: invalid mode: '{}'", mode_arg);
                return 2;
            }
        };
        if let Err(e) = fs::set_permissions(file, fs::Permissions::from_mode(new_mode)) {
            if !silent {
                eprintln!("chmod: cannot change '{}': {}", file, e);
            }
            status = 1;
        }
    }
    status
}

fn parse_mode(spec: &str, old: u32) -> Option<u32> {
    if spec.chars().all(|c| ('0'..='7').contains(&c)) && !spec.is_empty() {
        return u32::from_str_radix(spec, 8).ok();
    }
    let mut mode = old;
    for part in spec.split(',') {
        let mut who = 0u32; // bit mask for u=0o700, g=0o070, o=0o007
        let mut idx = 0usize;
        let bytes = part.as_bytes();
        while idx < bytes.len() {
            match bytes[idx] as char {
                'u' => who |= 0o700,
                'g' => who |= 0o070,
                'o' => who |= 0o007,
                'a' => who |= 0o777,
                _ => break,
            }
            idx += 1;
        }
        if who == 0 {
            who = 0o777;
        }
        if idx >= bytes.len() {
            return None;
        }
        while idx < bytes.len() {
            let op = bytes[idx] as char;
            if !matches!(op, '+' | '-' | '=') {
                return None;
            }
            idx += 1;
            let mut perms = 0u32; // rwx bits in 0..7
            while idx < bytes.len() {
                match bytes[idx] as char {
                    'r' => perms |= 4,
                    'w' => perms |= 2,
                    'x' => perms |= 1,
                    'X' => perms |= 1,
                    _ => break,
                }
                idx += 1;
            }
            let bits = (if who & 0o700 != 0 { perms << 6 } else { 0 })
                | (if who & 0o070 != 0 { perms << 3 } else { 0 })
                | (if who & 0o007 != 0 { perms } else { 0 });
            match op {
                '+' => mode |= bits,
                '-' => mode &= !bits,
                '=' => {
                    mode &= !who;
                    mode |= bits;
                }
                _ => {}
            }
        }
    }
    Some(mode)
}

// ------------------------- regex / glob helpers -------------------------

#[derive(Clone, Debug)]
enum Atom {
    Any,
    Lit(char),
    Class { ranges: Vec<(char, char)>, neg: bool },
    Start,
    End,
}

fn parse_atoms(pattern: &str, ignore_case: bool) -> Vec<(Atom, bool)> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut atoms: Vec<(Atom, bool)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '^' if atoms.is_empty() => {
                atoms.push((Atom::Start, false));
                i += 1;
            }
            '$' if i + 1 == chars.len() => {
                atoms.push((Atom::End, false));
                i += 1;
            }
            '.' => {
                atoms.push((Atom::Any, false));
                i += 1;
            }
            '*' => {
                if atoms.is_empty() {
                    atoms.push((Atom::Lit('*'), false));
                } else {
                    let last = atoms.last_mut().unwrap();
                    last.1 = true;
                }
                i += 1;
            }
            '\\' => {
                i += 1;
                if i < chars.len() {
                    let mut lit = chars[i];
                    if ignore_case {
                        lit = lit.to_ascii_lowercase();
                    }
                    atoms.push((Atom::Lit(lit), false));
                    i += 1;
                } else {
                    atoms.push((Atom::Lit('\\'), false));
                }
            }
            '[' => {
                // Character class.
                let mut j = i + 1;
                let mut neg = false;
                if j < chars.len() && chars[j] == '^' {
                    neg = true;
                    j += 1;
                }
                let mut ranges: Vec<(char, char)> = Vec::new();
                let mut first = true;
                while j < chars.len() {
                    if chars[j] == ']' && !first {
                        break;
                    }
                    first = false;
                    let start = chars[j];
                    if j + 2 < chars.len() && chars[j + 1] == '-' && chars[j + 2] != ']' {
                        let end = chars[j + 2];
                        ranges.push((
                            if ignore_case { start.to_ascii_lowercase() } else { start },
                            if ignore_case { end.to_ascii_lowercase() } else { end },
                        ));
                        j += 3;
                    } else {
                        let v = if ignore_case { start.to_ascii_lowercase() } else { start };
                        ranges.push((v, v));
                        j += 1;
                    }
                }
                atoms.push((Atom::Class { ranges, neg }, false));
                i = if j < chars.len() { j + 1 } else { j };
            }
            _ => {
                let lit = if ignore_case { c.to_ascii_lowercase() } else { c };
                atoms.push((Atom::Lit(lit), false));
                i += 1;
            }
        }
    }
    atoms
}

fn atom_matches(atom: &Atom, c: char, ignore_case: bool) -> bool {
    let c = if ignore_case { c.to_ascii_lowercase() } else { c };
    match atom {
        Atom::Any => true,
        Atom::Lit(l) => *l == c,
        Atom::Class { ranges, neg } => {
            let inside = ranges.iter().any(|(a, b)| c >= *a && c <= *b);
            if *neg { !inside } else { inside }
        }
        Atom::Start | Atom::End => false,
    }
}

fn match_here(atoms: &[(Atom, bool)], text: &[char], ti: usize, ignore_case: bool) -> bool {
    if atoms.is_empty() {
        return true;
    }
    let (atom, star) = &atoms[0];
    let rest = &atoms[1..];
    match atom {
        Atom::Start => ti == 0 && match_here(rest, text, ti, ignore_case),
        Atom::End => ti == text.len() && match_here(rest, text, ti, ignore_case),
        _ => {
            if *star {
                let mut max = ti;
                while max < text.len() && atom_matches(atom, text[max], ignore_case) {
                    max += 1;
                }
                for end in (ti..=max).rev() {
                    if match_here(rest, text, end, ignore_case) {
                        return true;
                    }
                }
                false
            } else if ti < text.len() && atom_matches(atom, text[ti], ignore_case) {
                match_here(rest, text, ti + 1, ignore_case)
            } else {
                false
            }
        }
    }
}

pub fn simple_regex_match(pattern: &str, text: &str, ignore_case: bool) -> bool {
    let atoms = parse_atoms(pattern, ignore_case);
    let chars: Vec<char> = text.chars().collect();
    for start in 0..=chars.len() {
        if match_here(&atoms, &chars, start, ignore_case) {
            return true;
        }
    }
    false
}

pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_rec(&p, &t)
}

fn glob_rec(p: &[char], t: &[char]) -> bool {
    if p.is_empty() {
        return t.is_empty();
    }
    match p[0] {
        '*' => {
            let rest = &p[1..];
            for i in 0..=t.len() {
                if glob_rec(rest, &t[i..]) {
                    return true;
                }
            }
            false
        }
        '?' => !t.is_empty() && glob_rec(&p[1..], &t[1..]),
        '[' => {
            let mut j = 1;
            let mut neg = false;
            if j < p.len() && p[j] == '^' {
                neg = true;
                j += 1;
            }
            let mut ranges: Vec<(char, char)> = Vec::new();
            let mut first = true;
            while j < p.len() && (p[j] != ']' || first) {
                first = false;
                if j + 2 < p.len() && p[j + 1] == '-' && p[j + 2] != ']' {
                    ranges.push((p[j], p[j + 2]));
                    j += 3;
                } else {
                    ranges.push((p[j], p[j]));
                    j += 1;
                }
            }
            if j >= p.len() || t.is_empty() {
                return false;
            }
            let c = t[0];
            let inside = ranges.iter().any(|(a, b)| c >= *a && c <= *b);
            let ok = if neg { !inside } else { inside };
            ok && glob_rec(&p[j + 1..], &t[1..])
        }
        '\\' => {
            if p.len() < 2 || t.is_empty() {
                false
            } else {
                p[1] == t[0] && glob_rec(&p[2..], &t[1..])
            }
        }
        c => !t.is_empty() && t[0] == c && glob_rec(&p[1..], &t[1..]),
    }
}

fn grep(args: &[String]) -> i32 {
    let mut ignore_case = false;
    let mut invert = false;
    let mut number = false;
    let mut count_only = false;
    let mut quiet = false;
    let mut pattern: Option<String> = None;
    let mut files: Vec<String> = Vec::new();

    for a in args {
        if pattern.is_none() && a.starts_with('-') && a.len() > 1 && a != "--" {
            for ch in a[1..].chars() {
                match ch {
                    'i' => ignore_case = true,
                    'v' => invert = true,
                    'n' => number = true,
                    'c' => count_only = true,
                    'q' => quiet = true,
                    other => {
                        eprintln!("grep: unknown option: -{}", other);
                        return 2;
                    }
                }
            }
        } else if pattern.is_none() {
            pattern = Some(a.clone());
        } else {
            files.push(a.clone());
        }
    }
    let pattern = match pattern {
        Some(p) => p,
        None => {
            eprintln!("grep: missing pattern");
            return 2;
        }
    };

    let inputs: Vec<(Option<String>, String)> = if files.is_empty() {
        let mut text = String::new();
        if let Err(e) = io::stdin().read_to_string(&mut text) {
            eprintln!("grep: stdin: {}", e);
            return 1;
        }
        vec![(None, text)]
    } else {
        let mut out = Vec::new();
        for f in &files {
            match fs::read(f) {
                Ok(bytes) => out.push((Some(f.clone()), String::from_utf8_lossy(&bytes).into_owned())),
                Err(e) => {
                    eprintln!("grep: {}: {}", f, e);
                    return 1;
                }
            }
        }
        out
    };

    let show_name = inputs.len() > 1;
    let mut matched_any = false;
    let mut status = 1;
    for (name, text) in inputs {
        let mut count = 0usize;
        for (i, line) in text.lines().enumerate() {
            let is_match = simple_regex_match(&pattern, line, ignore_case);
            let selected = if invert { !is_match } else { is_match };
            if selected {
                matched_any = true;
                count += 1;
                if !count_only && !quiet {
                    let mut prefix = String::new();
                    if show_name {
                        prefix.push_str(name.as_deref().unwrap_or(""));
                        prefix.push(':');
                    }
                    if number {
                        prefix.push_str(&format!("{}:", i + 1));
                    }
                    println!("{}{}", prefix, line);
                }
            }
        }
        if count_only && !quiet {
            if show_name {
                println!("{}:{}", name.as_deref().unwrap_or(""), count);
            } else {
                println!("{}", count);
            }
        }
        if count > 0 {
            status = 0;
        }
    }
    if quiet {
        if matched_any { 0 } else { 1 }
    } else {
        status
    }
}

fn find(args: &[String]) -> i32 {
    let mut roots: Vec<String> = Vec::new();
    let mut name_pat: Option<String> = None;
    let mut type_filter: Option<char> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-name" => {
                i += 1;
                if i < args.len() {
                    name_pat = Some(args[i].clone());
                }
            }
            "-type" => {
                i += 1;
                if i < args.len() {
                    type_filter = args[i].chars().next();
                }
            }
            s if s.starts_with('-') && s.len() > 1 => {
                eprintln!("find: unknown option: {}", s);
                return 2;
            }
            s => roots.push(s.to_string()),
        }
        i += 1;
    }
    if roots.is_empty() {
        roots.push(".".to_string());
    }
    let mut status = 0;
    for root in roots {
        if let Err(e) = find_walk(Path::new(&root), name_pat.as_deref(), type_filter, true, &mut status) {
            eprintln!("find: {}: {}", root, e);
            status = 1;
        }
    }
    status
}

fn find_walk(
    path: &Path,
    name_pat: Option<&str>,
    type_filter: Option<char>,
    is_root: bool,
    status: &mut i32,
) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            if is_root {
                return Err(e);
            }
            return Ok(());
        }
    };
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    let name_ok = match name_pat {
        Some(p) => glob_match(p, &file_name),
        None => true,
    };
    let type_ok = match type_filter {
        Some('f') => meta.is_file(),
        Some('d') => meta.is_dir(),
        Some('l') => meta.file_type().is_symlink(),
        Some(_) => true,
        None => true,
    };
    if name_ok && type_ok {
        println!("{}", path.display());
    }
    if meta.is_dir() {
        let mut entries: Vec<_> = fs::read_dir(path)?.filter_map(|e| e.ok()).collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let _ = find_walk(&entry.path(), name_pat, type_filter, false, status);
        }
    }
    if false {
        *status = 1;
    }
    Ok(())
}

fn read_input(path: Option<&str>, content: &mut String) -> io::Result<()> {
    match path {
        Some(p) => {
            let bytes = fs::read(p)?;
            *content = String::from_utf8_lossy(&bytes).into_owned();
        }
        None => {
            let mut s = String::new();
            io::stdin().read_to_string(&mut s)?;
            *content = s;
        }
    }
    Ok(())
}

fn parse_n_arg(cmd: &str, args: &[String], default_n: usize) -> Result<(usize, Vec<String>), i32> {
    let mut n = default_n;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "-n" {
            i += 1;
            if i >= args.len() {
                eprintln!("{}: option requires an argument -- n", cmd);
                return Err(2);
            }
            n = match args[i].parse() {
                Ok(v) if v >= 0 => v,
                _ => {
                    eprintln!("{}: invalid number of lines: '{}'", cmd, args[i]);
                    return Err(2);
                }
            };
        } else if let Some(rest) = a.strip_prefix("-n") {
            if !rest.is_empty() {
                n = match rest.parse() {
                    Ok(v) => v,
                    Err(_) => {
                        eprintln!("{}: invalid number of lines: '{}'", cmd, rest);
                        return Err(2);
                    }
                };
            }
        } else if a == "--" {
        } else if a.starts_with('-') {
            eprintln!("{}: unknown option: {}", cmd, a);
            return Err(2);
        } else {
            files.push(a.clone());
        }
        i += 1;
    }
    Ok((n, files))
}

fn head(args: &[String]) -> i32 {
    let (n, files) = match parse_n_arg("head", args, 10) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let inputs: Vec<Option<String>> = if files.is_empty() {
        vec![None]
    } else {
        files.iter().map(|f| Some(f.clone())).collect()
    };
    let multiple = inputs.len() > 1;
    let mut status = 0;
    for (i, f) in inputs.iter().enumerate() {
        let mut content = String::new();
        if let Err(e) = read_input(f.as_deref(), &mut content) {
            eprintln!("head: {}: {}", f.as_deref().unwrap_or("stdin"), e);
            status = 1;
            continue;
        }
        if multiple {
            if i > 0 {
                println!();
            }
            println!("==> {} <==", f.as_deref().unwrap_or("standard input"));
        }
        for line in content.lines().take(n) {
            println!("{}", line);
        }
    }
    status
}

fn tail(args: &[String]) -> i32 {
    let (n, files) = match parse_n_arg("tail", args, 10) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let inputs: Vec<Option<String>> = if files.is_empty() {
        vec![None]
    } else {
        files.iter().map(|f| Some(f.clone())).collect()
    };
    let multiple = inputs.len() > 1;
    let mut status = 0;
    for (i, f) in inputs.iter().enumerate() {
        let mut content = String::new();
        if let Err(e) = read_input(f.as_deref(), &mut content) {
            eprintln!("tail: {}: {}", f.as_deref().unwrap_or("stdin"), e);
            status = 1;
            continue;
        }
        if multiple {
            if i > 0 {
                println!();
            }
            println!("==> {} <==", f.as_deref().unwrap_or("standard input"));
        }
        let lines: Vec<&str> = content.lines().collect();
        let start = lines.len().saturating_sub(n);
        for line in &lines[start..] {
            println!("{}", line);
        }
    }
    status
}

fn wc(args: &[String]) -> i32 {
    let mut show_l = false;
    let mut show_w = false;
    let mut show_c = false;
    let mut files: Vec<String> = Vec::new();
    for a in args {
        match a.as_str() {
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 => {
                for ch in s[1..].chars() {
                    match ch {
                        'l' => show_l = true,
                        'w' => show_w = true,
                        'c' => show_c = true,
                        other => {
                            eprintln!("wc: unknown option: -{}", other);
                            return 2;
                        }
                    }
                }
            }
            _ => files.push(a.clone()),
        }
    }
    if !show_l && !show_w && !show_c {
        show_l = true;
        show_w = true;
        show_c = true;
    }
    let inputs: Vec<Option<String>> = if files.is_empty() {
        vec![None]
    } else {
        files.iter().map(|f| Some(f.clone())).collect()
    };
    let multiple = inputs.len() > 1;
    let mut totals = (0usize, 0usize, 0usize);
    let mut status = 0;
    for f in &inputs {
        let mut content = String::new();
        if let Err(e) = read_input(f.as_deref(), &mut content) {
            eprintln!("wc: {}: {}", f.as_deref().unwrap_or("stdin"), e);
            status = 1;
            continue;
        }
        let l = content.as_bytes().iter().filter(|b| **b == b'\n').count();
        let w = content.split_whitespace().count();
        let c = content.len();
        totals.0 += l;
        totals.1 += w;
        totals.2 += c;
        let mut parts: Vec<String> = Vec::new();
        if show_l {
            parts.push(format!("{:>7}", l));
        }
        if show_w {
            parts.push(format!("{:>7}", w));
        }
        if show_c {
            parts.push(format!("{:>7}", c));
        }
        if let Some(name) = f {
            parts.push(name.clone());
        }
        println!("{}", parts.join(" "));
    }
    if multiple {
        let mut parts: Vec<String> = Vec::new();
        if show_l {
            parts.push(format!("{:>7}", totals.0));
        }
        if show_w {
            parts.push(format!("{:>7}", totals.1));
        }
        if show_c {
            parts.push(format!("{:>7}", totals.2));
        }
        parts.push("total".to_string());
        println!("{}", parts.join(" "));
    }
    status
}
