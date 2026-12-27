//! PTY supervisor: owns the PTY master, bridges Kotlin pipes to the shell
//! running on the PTY slave. Handles the resize control sequence:
//! ESC ] 9002 ; cols ; rows BEL

use crate::exec::write_fd;
use std::ffi::CString;
use std::io;
use std::sync::atomic::{AtomicI32, Ordering};

static CHILD_PID: AtomicI32 = AtomicI32::new(0);

extern "C" fn term_handler(_sig: libc::c_int) {
    let pid = CHILD_PID.load(Ordering::SeqCst);
    if pid > 0 {
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
            libc::kill(pid, libc::SIGKILL);
        }
    }
    unsafe { libc::_exit(0) };
}

const RESIZE_PREFIX: &[u8] = b"\x1b]9002;";

pub fn run_supervisor() -> ! {
    let cols: u16 = std::env::var("X5_COLS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(80);
    let rows: u16 = std::env::var("X5_ROWS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(24);
    let cols = cols.max(2);
    let rows = rows.max(2);

    let mut master = -1i32;
    let mut slave = -1i32;
    let win = libc::winsize {
        ws_row: rows,
        ws_col: cols,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null(),
            &win,
        )
    };
    if rc != 0 {
        write_fd(2, &format!("x5sh: openpty failed: {}\n", io::Error::last_os_error()));
        std::process::exit(1);
    }

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            write_fd(2, &format!("x5sh: current_exe failed: {}\n", e));
            std::process::exit(1);
        }
    };
    let exe_str = exe.to_string_lossy().into_owned();
    let path_c = CString::new(exe_str.as_str()).unwrap_or_else(|_| CString::new("/").unwrap());
    let arg1 = CString::new("--shell").unwrap();
    let argv: [*const libc::c_char; 3] = [path_c.as_ptr(), arg1.as_ptr(), std::ptr::null()];

    let pid = unsafe { libc::fork() };
    if pid < 0 {
        write_fd(2, &format!("x5sh: fork failed: {}\n", io::Error::last_os_error()));
        std::process::exit(1);
    }
    if pid == 0 {
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            libc::signal(libc::SIGHUP, libc::SIG_DFL);
            libc::signal(libc::SIGTERM, libc::SIG_DFL);
            libc::setsid();
            libc::ioctl(slave, libc::TIOCSCTTY as _, 0);
            libc::dup2(slave, 0);
            libc::dup2(slave, 1);
            libc::dup2(slave, 2);
            if slave > 2 {
                libc::close(slave);
            }
            libc::close(master);
            libc::execv(path_c.as_ptr(), argv.as_ptr());
        }
        write_fd(2, &format!("x5sh: execv failed: {}\n", io::Error::last_os_error()));
        unsafe { libc::_exit(127) };
    }

    CHILD_PID.store(pid, Ordering::SeqCst);
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            let mut sa: libc::sigaction = std::mem::zeroed();
            sa.sa_sigaction = term_handler as *const () as usize;
            sa.sa_flags = 0;
            libc::sigemptyset(&mut sa.sa_mask);
            libc::sigaction(sig, &sa, std::ptr::null_mut());
        }
        libc::close(slave);
    }

    let mut inbuf: Vec<u8> = Vec::new();
    let mut outbuf = [0u8; 8192];
    loop {
        let mut fds = [
            libc::pollfd {
                fd: 0,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: master,
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        let pr = unsafe { libc::poll(fds.as_mut_ptr(), 2, -1) };
        if pr < 0 {
            let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if e == libc::EINTR {
                continue;
            }
            break;
        }
        if fds[0].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let n = unsafe { libc::read(0, outbuf.as_mut_ptr() as *mut libc::c_void, outbuf.len()) };
            if n > 0 {
                inbuf.extend_from_slice(&outbuf[..n as usize]);
                process_input(&mut inbuf, master, pid);
            } else if n == 0 {
                // Kotlin side closed stdin: hang up the shell.
                unsafe {
                    libc::kill(pid, libc::SIGHUP);
                }
                break;
            } else {
                let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    continue;
                }
                break;
            }
        }
        if fds[1].revents & (libc::POLLIN | libc::POLLHUP | libc::POLLERR) != 0 {
            let n = unsafe {
                libc::read(master, outbuf.as_mut_ptr() as *mut libc::c_void, outbuf.len())
            };
            if n > 0 {
                write_all(1, &outbuf[..n as usize]);
            } else if n == 0 {
                break;
            } else {
                let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    continue;
                }
                // EIO means the slave was closed: shell exited.
                break;
            }
        }
    }

    CHILD_PID.store(0, Ordering::SeqCst);
    let mut status = 0i32;
    loop {
        let r = unsafe { libc::waitpid(pid, &mut status, 0) };
        if r >= 0 {
            break;
        }
        let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
        if e != libc::EINTR {
            break;
        }
    }
    let code = if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        128 + libc::WTERMSIG(status)
    } else {
        0
    };
    std::process::exit(code);
}

fn write_all(fd: i32, data: &[u8]) {
    let mut off = 0usize;
    while off < data.len() {
        let n = unsafe {
            libc::write(
                fd,
                data[off..].as_ptr() as *const libc::c_void,
                data.len() - off,
            )
        };
        if n <= 0 {
            let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if e == libc::EINTR {
                continue;
            }
            break;
        }
        off += n as usize;
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).find(|&i| &hay[i..i + needle.len()] == needle)
}

fn prefix_suffix_len(hay: &[u8], prefix: &[u8]) -> usize {
    let max = hay.len().min(prefix.len() - 1);
    for len in (1..=max).rev() {
        if &hay[hay.len() - len..] == &prefix[..len] {
            return len;
        }
    }
    0
}

fn process_input(inbuf: &mut Vec<u8>, master: i32, child_pid: i32) {
    loop {
        if let Some(pos) = find_subslice(inbuf, RESIZE_PREFIX) {
            if pos > 0 {
                write_all(master, &inbuf[..pos]);
                inbuf.drain(..pos);
            }
            // inbuf starts with RESIZE_PREFIX; find BEL.
            let body_start = RESIZE_PREFIX.len();
            if let Some(rel_end) = inbuf[body_start..].iter().position(|&b| b == 0x07) {
                let body = String::from_utf8_lossy(&inbuf[body_start..body_start + rel_end]).into_owned();
                inbuf.drain(..body_start + rel_end + 1);
                let mut parts = body.split(';');
                let cols: u16 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                let rows: u16 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
                if cols >= 2 && rows >= 2 {
                    let win = libc::winsize {
                        ws_row: rows,
                        ws_col: cols,
                        ws_xpixel: 0,
                        ws_ypixel: 0,
                    };
                    unsafe {
                        libc::ioctl(master, libc::TIOCSWINSZ as _, &win);
                        libc::kill(child_pid, libc::SIGWINCH);
                    }
                }
                continue;
            } else {
                // Wait for more bytes (incomplete control sequence).
                return;
            }
        } else {
            let keep = prefix_suffix_len(inbuf, RESIZE_PREFIX);
            let send_len = inbuf.len() - keep;
            if send_len > 0 {
                write_all(master, &inbuf[..send_len]);
                inbuf.drain(..send_len);
            }
            return;
        }
    }
}
