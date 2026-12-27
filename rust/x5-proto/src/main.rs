//! X5 Phase 1 prototype shell.
//!
//! Small native process that proves: a Rust binary built for Android arm64
//! can start from the Kotlin app and talk over pipes to the terminal view.
//! This is NOT the real shell. The real POSIX shell starts in Phase 2.

use std::io::{self, BufRead, Write};
use std::time::Duration;

fn line(out: &mut impl Write, text: &str) {
    let _ = out.write_all(text.as_bytes());
    let _ = out.write_all(b"\r\n");
}

fn prompt(out: &mut impl Write) {
    let _ = out.write_all(b"$ ");
    let _ = out.flush();
}

fn main() {
    // Benchmark helpers: run without reading stdin.
    let arg1 = std::env::args().nth(1);
    if arg1.as_deref() == Some("version") {
        line(&mut io::stdout(), "x5-proto 0.1.0");
        return;
    }
    if arg1.as_deref() == Some("--sleep") {
        let secs: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        std::thread::sleep(Duration::from_secs(secs));
        return;
    }

    let stdin = io::stdin();
    let mut out = io::stdout();

    line(&mut out, "X5 prototype shell (Rust, arm64)");
    line(&mut out, "Type 'help' for commands.");
    prompt(&mut out);

    for line_in in stdin.lock().lines() {
        let line_in = match line_in {
            Ok(l) => l,
            Err(_) => break,
        };
        let input = line_in.trim_end_matches(['\r', '\n']);
        let trimmed = input.trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("");
        let arg = parts.next().unwrap_or("").trim();

        match cmd {
            "" => {}
            "help" => {
                line(&mut out, "help            show this text");
                line(&mut out, "echo TEXT       print text");
                line(&mut out, "pwd             print current directory");
                line(&mut out, "ls [PATH]       list a directory");
                line(&mut out, "uname           print system name");
                line(&mut out, "exit            end the prototype shell");
            }
            "echo" => line(&mut out, arg),
            "pwd" => match std::env::current_dir() {
                Ok(dir) => line(&mut out, &dir.display().to_string()),
                Err(e) => line(&mut out, &format!("pwd: {}", e)),
            },
            "ls" => {
                let path = if arg.is_empty() { "." } else { arg };
                match std::fs::read_dir(path) {
                    Ok(entries) => {
                        let mut names: Vec<String> = entries
                            .filter_map(|e| e.ok())
                            .map(|e| e.file_name().to_string_lossy().into_owned())
                            .collect();
                        names.sort();
                        if !names.is_empty() {
                            line(&mut out, &names.join("  "));
                        }
                    }
                    Err(e) => line(&mut out, &format!("ls: {}: {}", path, e)),
                }
            }
            "uname" => line(&mut out, "Android arm64 (X5 prototype, bionic)"),
            "sleep" => {
                let secs: u64 = arg.parse().unwrap_or(0);
                std::thread::sleep(Duration::from_secs(secs));
            }
            "exit" | "quit" => {
                line(&mut out, "bye");
                let _ = out.flush();
                break;
            }
            _ => line(&mut out, &format!("x5: {}: not found", cmd)),
        }

        prompt(&mut out);
    }
}
