//! X5 shell entry point.
//!
//! Modes:
//!   (no args)              PTY supervisor used by the Android app
//!   --shell                interactive shell on the current stdin/stdout
//!   --shell -c CMD [args]  run a command string
//!   --shell FILE [args]    run a script file

mod exec;
mod expand;
mod lexer;
mod lineedit;
mod parser;
mod pty;

use exec::{write_fd, Shell, SIGINT_FLAG};
use lineedit::{Editor, History};
use parser::{parse, ParseError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

enum ReadResult {
    Line(String),
    Eof,
    Interrupted,
}

/// Saved termios state for the interactive shell. The PTY stays in normal
/// canonical mode while child commands run, and only switches to non-canonical
/// no-echo mode while the shell's own line editor is reading a prompt.
struct Tty {
    orig: libc::termios,
    edit: libc::termios,
}

impl Tty {
    fn capture() -> Option<Self> {
        if unsafe { libc::isatty(0) } != 1 {
            return None;
        }
        let mut orig: libc::termios = unsafe { std::mem::zeroed() };
        if unsafe { libc::tcgetattr(0, &mut orig) } != 0 {
            return None;
        }
        let mut edit = orig;
        edit.c_lflag &= !(libc::ICANON
            | libc::ECHO
            | libc::ECHOE
            | libc::ECHOK
            | libc::ECHONL
            | libc::IEXTEN);
        edit.c_iflag &= !(libc::IXON | libc::IXOFF | libc::ICRNL);
        edit.c_cc[libc::VMIN] = 1;
        edit.c_cc[libc::VTIME] = 0;
        Some(Self { orig, edit })
    }

    fn set_edit(&self) {
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.edit);
        }
    }

    fn set_cooked(&self) {
        unsafe {
            libc::tcsetattr(0, libc::TCSANOW, &self.orig);
        }
    }
}

enum KeyRead {
    Byte(u8),
    Interrupted,
    Eof,
}

/// Read one byte from the PTY, interruptibly. SIGINT is blocked only around
/// the flag check and the ppoll wait, avoiding the classic lost-signal race
/// between checking the flag and entering a blocking read.
fn read_edit_byte() -> KeyRead {
    loop {
        let mut set: libc::sigset_t = unsafe { std::mem::zeroed() };
        let mut old: libc::sigset_t = unsafe { std::mem::zeroed() };
        unsafe {
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGINT);
            libc::sigprocmask(libc::SIG_BLOCK, &set, &mut old);
        }
        if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
            unsafe {
                libc::sigprocmask(libc::SIG_SETMASK, &old, std::ptr::null_mut());
            }
            return KeyRead::Interrupted;
        }
        let mut pfd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        let pr = unsafe { libc::ppoll(&mut pfd, 1, std::ptr::null(), &old) };
        let err = if pr < 0 {
            io::Error::last_os_error().raw_os_error().unwrap_or(0)
        } else {
            0
        };
        unsafe {
            libc::sigprocmask(libc::SIG_SETMASK, &old, std::ptr::null_mut());
        }
        if pr < 0 {
            if err == libc::EINTR {
                if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
                    return KeyRead::Interrupted;
                }
                continue;
            }
            return KeyRead::Eof;
        }
        if pr == 0 {
            continue;
        }
        if pfd.revents & libc::POLLIN != 0 {
            let mut b = 0u8;
            let n = unsafe { libc::read(0, &mut b as *mut u8 as *mut libc::c_void, 1) };
            if n == 1 {
                return KeyRead::Byte(b);
            }
            if n == 0 {
                return KeyRead::Eof;
            }
            let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if e == libc::EINTR {
                continue;
            }
            return KeyRead::Eof;
        }
        if pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0 {
            return KeyRead::Eof;
        }
    }
}

/// Read a follow-up byte for an escape sequence or UTF-8 character with a
/// short timeout so a lone Escape key never hangs waiting for more input.
fn read_timeout(ms: i32) -> Option<u8> {
    let mut pfd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let pr = unsafe { libc::poll(&mut pfd, 1, ms) };
    if pr <= 0 || pfd.revents & libc::POLLIN == 0 {
        return None;
    }
    let mut b = 0u8;
    let n = unsafe { libc::read(0, &mut b as *mut u8 as *mut libc::c_void, 1) };
    if n == 1 {
        Some(b)
    } else {
        None
    }
}

fn read_utf8_continuation(first: u8) -> char {
    let need = match first {
        0xC2..=0xDF => 1,
        0xE0..=0xEF => 2,
        0xF0..=0xF4 => 3,
        _ => return '\u{FFFD}',
    };
    let mut bytes = vec![first];
    for _ in 0..need {
        match read_timeout(50) {
            Some(b) if b & 0xC0 == 0x80 => bytes.push(b),
            _ => return '\u{FFFD}',
        }
    }
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|s| s.chars().next())
        .unwrap_or('\u{FFFD}')
}

#[derive(Debug, PartialEq, Eq)]
enum EscAction {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Delete,
    WordLeft,
    WordRight,
    KillWordForward,
    ClearScreen,
    Ignore,
}

fn parse_csi(kind: u8, params: &[u8], final_byte: u8) -> EscAction {
    let param_str = String::from_utf8_lossy(params);
    let first = param_str.split(';').next().unwrap_or("");
    let modifier = param_str.split(';').nth(1).unwrap_or("");
    // Modifier 5 = Ctrl, 3 = Alt (for Ctrl/Alt-left/right word movement).
    let ctrl_or_alt = modifier == "5" || modifier == "3";
    match final_byte {
        b'A' => EscAction::Up,
        b'B' => EscAction::Down,
        b'C' => {
            if ctrl_or_alt {
                EscAction::WordRight
            } else {
                EscAction::Right
            }
        }
        b'D' => {
            if ctrl_or_alt {
                EscAction::WordLeft
            } else {
                EscAction::Left
            }
        }
        b'H' => EscAction::Home,
        b'F' => EscAction::End,
        b'~' => match first {
            "1" | "7" => EscAction::Home,
            "4" | "8" => EscAction::End,
            "3" => EscAction::Delete,
            _ => EscAction::Ignore,
        },
        b'b' if kind == b'[' => EscAction::WordLeft,
        b'f' if kind == b'[' => EscAction::WordRight,
        _ => EscAction::Ignore,
    }
}

fn read_escape_action() -> EscAction {
    let first = match read_timeout(40) {
        Some(b) => b,
        None => return EscAction::Ignore,
    };
    if first == b'[' || first == b'O' {
        let mut params: Vec<u8> = Vec::new();
        loop {
            let b = match read_timeout(40) {
                Some(b) => b,
                None => return EscAction::Ignore,
            };
            if (0x40..=0x7e).contains(&b) {
                return parse_csi(first, &params, b);
            }
            if params.len() < 16 {
                params.push(b);
            } else {
                return EscAction::Ignore;
            }
        }
    }
    match first {
        b'b' => EscAction::WordLeft,
        b'f' => EscAction::WordRight,
        b'd' => EscAction::KillWordForward,
        b'l' => EscAction::ClearScreen,
        _ => EscAction::Ignore,
    }
}

fn redraw_line(prompt: &str, ed: &Editor) {
    let mut out = String::new();
    out.push('\r');
    out.push_str("\x1b[K");
    out.push_str(prompt);
    out.push_str(&ed.text());
    let after = ed.len().saturating_sub(ed.cursor());
    if after > 0 {
        out.push_str(&format!("\x1b[{}D", after));
    }
    write_fd(1, &out);
}

fn finish_line(prompt: &str, ed: &Editor, suffix: &str) {
    let mut out = String::from("\r\x1b[K");
    out.push_str(prompt);
    out.push_str(&ed.text());
    out.push_str(suffix);
    write_fd(1, &out);
}

fn history_path(shell: &Shell) -> Option<PathBuf> {
    if let Some(p) = shell.vars.get("X5_HISTORY_FILE") {
        if p.is_empty() {
            return None;
        }
        return Some(PathBuf::from(p));
    }
    let home = match shell.vars.get("HOME") {
        Some(h) if !h.is_empty() => h.clone(),
        _ => return None,
    };
    Some(Path::new(&home).join(format!(".x5_history_{}", shell.shell_pid)))
}

fn load_history(shell: &Shell) -> History {
    let path = match history_path(shell) {
        Some(p) => p,
        None => return History::default(),
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => History::from_lines(text.lines()),
        Err(_) => History::default(),
    }
}

fn append_history(shell: &Shell, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = match history_path(shell) {
        Some(p) => p,
        None => return,
    };
    let mut text = String::new();
    if let Ok(old) = std::fs::read_to_string(&path) {
        let lines: Vec<&str> = old.lines().collect();
        let start = lines.len().saturating_sub(199);
        for l in &lines[start..] {
            text.push_str(l);
            text.push('\n');
        }
    }
    text.push_str(trimmed);
    text.push('\n');
    let _ = std::fs::write(&path, text);
}

fn read_simple_line() -> ReadResult {
    let mut bytes: Vec<u8> = Vec::new();
    loop {
        let mut b = 0u8;
        let n = unsafe { libc::read(0, &mut b as *mut u8 as *mut libc::c_void, 1) };
        if n == 1 {
            if b == b'\n' {
                break;
            }
            if b != b'\r' {
                bytes.push(b);
            }
        } else if n == 0 {
            if bytes.is_empty() {
                return ReadResult::Eof;
            }
            break;
        } else {
            let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if e == libc::EINTR {
                if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
                    return ReadResult::Interrupted;
                }
                continue;
            }
            return ReadResult::Eof;
        }
    }
    ReadResult::Line(String::from_utf8_lossy(&bytes).into_owned())
}

fn read_edited_line(prompt: &str, tty: &Tty, history: &mut History) -> ReadResult {
    tty.set_edit();
    history.reset_nav();
    let mut ed = Editor::new();
    write_fd(1, prompt);
    loop {
        let b = match read_edit_byte() {
            KeyRead::Byte(b) => b,
            KeyRead::Interrupted => {
                finish_line(prompt, &ed, "^C\r\n");
                tty.set_cooked();
                return ReadResult::Interrupted;
            }
            KeyRead::Eof => {
                write_fd(1, "\r\n");
                tty.set_cooked();
                return ReadResult::Eof;
            }
        };
        match b {
            b'\r' | b'\n' => {
                finish_line(prompt, &ed, "\r\n");
                let line = ed.text();
                tty.set_cooked();
                return ReadResult::Line(line);
            }
            0x1b => match read_escape_action() {
                EscAction::Up => {
                    if let Some(entry) = history.prev(&ed.text()) {
                        ed.set(&entry);
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::Down => {
                    if let Some(entry) = history.next() {
                        ed.set(&entry);
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::Left => {
                    if ed.move_left() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::Right => {
                    if ed.move_right() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::Home => {
                    if ed.home() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::End => {
                    if ed.end() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::Delete => {
                    if ed.delete() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::WordLeft => {
                    if ed.word_left() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::WordRight => {
                    if ed.word_right() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::KillWordForward => {
                    if ed.kill_word_forward() {
                        redraw_line(prompt, &ed);
                    }
                }
                EscAction::ClearScreen => {
                    write_fd(1, "\x1b[2J\x1b[H");
                    redraw_line(prompt, &ed);
                }
                EscAction::Ignore => {}
            },
            0x01 => {
                if ed.home() {
                    redraw_line(prompt, &ed);
                }
            }
            0x02 => {
                if ed.move_left() {
                    redraw_line(prompt, &ed);
                }
            }
            0x03 => {
                finish_line(prompt, &ed, "^C\r\n");
                tty.set_cooked();
                return ReadResult::Interrupted;
            }
            0x04 => {
                if ed.len() == 0 {
                    tty.set_cooked();
                    return ReadResult::Eof;
                }
                if ed.delete() {
                    redraw_line(prompt, &ed);
                }
            }
            0x05 => {
                if ed.end() {
                    redraw_line(prompt, &ed);
                }
            }
            0x06 => {
                if ed.move_right() {
                    redraw_line(prompt, &ed);
                }
            }
            0x08 | 0x7f => {
                if ed.backspace() {
                    redraw_line(prompt, &ed);
                }
            }
            0x09 => {}
            0x0b => {
                if ed.kill_to_end() {
                    redraw_line(prompt, &ed);
                }
            }
            0x0c => {
                write_fd(1, "\x1b[2J\x1b[H");
                redraw_line(prompt, &ed);
            }
            0x0e => {
                if let Some(entry) = history.next() {
                    ed.set(&entry);
                    redraw_line(prompt, &ed);
                }
            }
            0x10 => {
                if let Some(entry) = history.prev(&ed.text()) {
                    ed.set(&entry);
                    redraw_line(prompt, &ed);
                }
            }
            0x11 | 0x13 | 0x07 => {}
            0x15 => {
                if ed.kill_to_start() {
                    redraw_line(prompt, &ed);
                }
            }
            0x17 => {
                if ed.kill_word() {
                    redraw_line(prompt, &ed);
                }
            }
            0x20..=0x7e => {
                ed.insert_char(b as char);
                redraw_line(prompt, &ed);
            }
            b if b >= 0x80 => {
                let ch = read_utf8_continuation(b);
                ed.insert_char(ch);
                redraw_line(prompt, &ed);
            }
            _ => {}
        }
    }
}

fn interactive_loop(mut shell: Shell) -> i32 {
    shell.setup_interactive_tty();
    shell.reap_and_prompt_jobs();
    shell.reload_layer_rc();
    let tty = Tty::capture();
    let mut history = load_history(&shell);
    let mut buf = String::new();
    loop {
        if shell.reload_layer_rc() {
            write_fd(1, "x5: layer rc reloaded\n");
        }
        let prompt = if buf.is_empty() { "$ " } else { "> " };
        let result = match &tty {
            Some(t) => read_edited_line(prompt, t, &mut history),
            None => {
                write_fd(1, prompt);
                read_simple_line()
            }
        };
        match result {
            ReadResult::Interrupted => {
                buf.clear();
            }
            ReadResult::Eof => {
                if tty.is_none() {
                    write_fd(1, "\n");
                }
                return shell.exited.unwrap_or(shell.last_status);
            }
            ReadResult::Line(line) => {
                if buf.is_empty() {
                    buf.push_str(&line);
                } else {
                    buf.push('\n');
                    buf.push_str(&line);
                }
                match parse(&buf) {
                    Err(ParseError::Incomplete) => {}
                    Err(ParseError::Syntax(msg)) => {
                        write_fd(2, &format!("x5sh: syntax error: {}\n", msg));
                        shell.last_status = 2;
                        buf.clear();
                    }
                    Ok(cmd) => {
                        append_history(&shell, &buf);
                        if !buf.contains('\n') {
                            history.push(&buf);
                        }
                        buf.clear();
                        shell.reap_jobs_now();
                        let st = shell.exec_command(&cmd);
                        shell.last_status = st;
                        shell.reap_jobs_now();
                        if let Some(code) = shell.exited {
                            return code;
                        }
                    }
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) != Some("--shell") {
        pty::run_supervisor();
    }
    let rest = &args[1..];
    if rest.first().map(|s| s.as_str()) == Some("-c") {
        let cmd = rest.get(1).cloned().unwrap_or_default();
        let mut shell = Shell::new(false);
        shell.setup_noninteractive();
        shell.reload_layer_rc();
        if rest.len() > 2 {
            shell.script_name = rest[2].clone();
            shell.positional = rest[3..].to_vec();
        }
        let st = shell.run_source(&cmd);
        std::process::exit(st & 0xff);
    } else if let Some(script_path) = rest.first() {
        let mut shell = Shell::new(false);
        shell.setup_noninteractive();
        shell.reload_layer_rc();
        shell.script_name = script_path.clone();
        shell.positional = rest[1..].to_vec();
        let src = match std::fs::read_to_string(script_path) {
            Ok(s) => s,
            Err(e) => {
                write_fd(2, &format!("x5sh: {}: {}\n", script_path, e));
                std::process::exit(127);
            }
        };
        let st = shell.run_source(&src);
        std::process::exit(st & 0xff);
    } else {
        let shell = Shell::new(true);
        let code = interactive_loop(shell);
        std::process::exit(code & 0xff);
    }
}
