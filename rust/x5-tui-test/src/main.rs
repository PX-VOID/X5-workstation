//! Tiny TUI test program for the X5 terminal.
//!
//! Uses raw mode, the alternate screen, ANSI cursor addressing and escape
//! sequences. Reads single keys from stdin. Quits on 'q' or Ctrl+C.
//! Keys: h/j/k/l or arrows move the mark; a/z change the color.
//! Draws a box that follows the terminal size and redraws on SIGWINCH.

use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

static WINCH: AtomicBool = AtomicBool::new(false);

extern "C" fn on_winch(_sig: libc::c_int) {
    WINCH.store(true, Ordering::SeqCst);
}

fn write_out(s: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

fn term_size() -> (i32, i32) {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
            return (ws.ws_col as i32, ws.ws_row as i32);
        }
    }
    (80, 24)
}

fn truncate(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    s.chars().take(max_chars).collect()
}

fn main() {
    let orig = unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut t) != 0 {
            return;
        }
        let orig = t;
        libc::cfmakeraw(&mut t);
        libc::tcsetattr(0, libc::TCSANOW, &t);
        orig
    };

    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = on_winch as *const () as usize;
        sa.sa_flags = 0;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGWINCH, &sa, std::ptr::null_mut());
    }

    write_out("\x1b[?1049h\x1b[?25l\x1b[2J");

    let mut x = 8i32;
    let mut y = 4i32;
    let mut color = 32i32;
    let mut count = 0u32;
    let mut last = String::from("none");

    draw(x, y, color, count, &last);

    let mut buf = [0u8; 8];
    'outer: loop {
        if WINCH.swap(false, Ordering::SeqCst) {
            draw(x, y, color, count, &last);
        }
        let mut pfd = libc::pollfd {
            fd: 0,
            events: libc::POLLIN,
            revents: 0,
        };
        let pr = unsafe { libc::poll(&mut pfd, 1, 150) };
        if pr < 0 {
            let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if e == libc::EINTR {
                continue;
            }
            break;
        }
        if pr == 0 {
            continue;
        }
        if pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL) != 0
            && pfd.revents & libc::POLLIN == 0
        {
            break;
        }
        let n = match std::io::stdin().read(&mut buf) {
            Ok(n) if n > 0 => n,
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        count += 1;
        let mut i = 0;
        while i < n {
            let b = buf[i];
            if b == b'q' || b == 3 {
                break 'outer;
            }
            match b {
                b'h' => x -= 1,
                b'l' => x += 1,
                b'k' => y -= 1,
                b'j' => y += 1,
                b'a' => color = 31,
                b'z' => color = 36,
                27 => {
                    // Arrow keys: ESC [ A/B/C/D
                    if i + 2 < n && buf[i + 1] == b'[' {
                        match buf[i + 2] {
                            b'A' => y -= 1,
                            b'B' => y += 1,
                            b'C' => x += 1,
                            b'D' => x -= 1,
                            _ => {}
                        }
                        i += 2;
                        last = format!("ESC[{}", buf[i] as char);
                    } else {
                        last = "ESC".to_string();
                    }
                }
                other => last = format!("0x{:02x}", other),
            }
            if b != 27 {
                last = format!("{} (0x{:02x})", (b as char), b);
            }
            i += 1;
        }
        draw(x, y, color, count, &last);
    }

    write_out("\x1b[?25h\x1b[?1049l");
    unsafe {
        libc::tcsetattr(0, libc::TCSANOW, &orig);
    }
    write_out("\r\n");
}

fn draw(x: i32, y: i32, color: i32, count: u32, last: &str) {
    let (cols, rows) = term_size();
    let width = (cols - 1).max(6) as usize; // box uses columns 1..width
    let inner_w = (width - 2) as i32;
    let top = 2i32;
    let bottom = (rows - 2).max(top + 1);
    let inner_h = (bottom - top - 1).max(1);
    let x = x.clamp(0, inner_w - 1);
    let y = y.clamp(0, inner_h - 1);

    let mut s = String::new();
    s.push_str("\x1b[0m\x1b[2J\x1b[H");
    s.push_str(&truncate(
        "X5 TUI DEMO | h j k l or arrows move | a/z color | q quit",
        (cols - 1) as usize,
    ));
    // Box from row 2 to bottom, width-1 columns.
    s.push_str("\r\n+");
    s.push_str(&"-".repeat(width - 2));
    s.push_str("+\r\n");
    for _ in 0..inner_h {
        s.push_str("|");
        s.push_str(&" ".repeat(width - 2));
        s.push_str("|\r\n");
    }
    s.push_str("+");
    s.push_str(&"-".repeat(width - 2));
    s.push('+');
    // Status line at the last row.
    s.push_str(&format!("\x1b[{};1H", rows));
    s.push_str(&truncate(
        &format!(
            "key: {}   keys: {}   pos: {},{}   size: {}x{}",
            last, count, x, y, cols, rows
        ),
        (cols - 1) as usize,
    ));
    // Draw mark inside the box at (x, y), zero-based inside the border.
    s.push_str(&format!(
        "\x1b[{};{}H\x1b[{}m#\x1b[0m",
        top + 1 + y,
        2 + x,
        color
    ));
    write_out(&s);
}
