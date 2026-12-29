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
mod parser;
mod pty;

use exec::{write_fd, Shell, SIGINT_FLAG};
use parser::{parse, ParseError};
use std::io;
use std::sync::atomic::Ordering;

enum ReadResult {
    Line(String),
    Eof,
    Interrupted,
}

fn read_line() -> ReadResult {
    if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
        return ReadResult::Interrupted;
    }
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

fn append_history(shell: &Shell, line: &str) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let path = if let Some(p) = shell.vars.get("X5_HISTORY_FILE") {
        if p.is_empty() {
            return;
        }
        std::path::PathBuf::from(p)
    } else {
        let home = match shell.vars.get("HOME") {
            Some(h) if !h.is_empty() => h.clone(),
            _ => return,
        };
        std::path::Path::new(&home).join(format!(".x5_history_{}", shell.shell_pid))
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

fn interactive_loop(mut shell: Shell) -> i32 {
    shell.setup_interactive_tty();
    shell.reap_and_prompt_jobs();
    write_fd(1, "$ ");
    let mut buf = String::new();
    loop {
        match read_line() {
            ReadResult::Interrupted => {
                buf.clear();
                write_fd(1, "$ ");
            }
            ReadResult::Eof => {
                write_fd(1, "\n");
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
                    Err(ParseError::Incomplete) => {
                        write_fd(1, "> ");
                    }
                    Err(ParseError::Syntax(msg)) => {
                        write_fd(2, &format!("x5sh: syntax error: {}\n", msg));
                        shell.last_status = 2;
                        buf.clear();
                        write_fd(1, "$ ");
                    }
                    Ok(cmd) => {
                        append_history(&shell, &buf);
                        buf.clear();
                        shell.reap_jobs_now();
                        let st = shell.exec_command(&cmd);
                        shell.last_status = st;
                        shell.reap_jobs_now();
                        if let Some(code) = shell.exited {
                            return code;
                        }
                        write_fd(1, "$ ");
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
        if rest.len() > 2 {
            shell.script_name = rest[2].clone();
            shell.positional = rest[3..].to_vec();
        }
        let st = shell.run_source(&cmd);
        std::process::exit(st & 0xff);
    } else if let Some(script_path) = rest.first() {
        let mut shell = Shell::new(false);
        shell.setup_noninteractive();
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
