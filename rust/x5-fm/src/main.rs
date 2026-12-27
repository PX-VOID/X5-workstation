//! X5 two-pane TUI file manager (`x5fm`) + shared `--op` CLI backend used by
//! the Kotlin GUI file panel. Both use `x5-fs` directly so file semantics match.

use std::env;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use x5_fs::{
    copy_entry, format_mtime, format_size, list_dir, make_dir, move_entry, parent_of,
    remove_entry, rename_entry, tsv_escape, Entry,
};

static WINCH: AtomicBool = AtomicBool::new(false);

extern "C" fn on_winch(_sig: libc::c_int) {
    WINCH.store(true, Ordering::SeqCst);
}

// ------------------------- --op CLI mode -------------------------

fn run_op(args: &[String]) -> i32 {
    let op = match args.first() {
        Some(s) => s.as_str(),
        None => {
            eprintln!("usage: x5fm --op <list|mkdir|copy|move|rename|delete> ...");
            return 2;
        }
    };
    let rest = &args[1..];
    match op {
        "list" => {
            let dir = match rest.first() {
                Some(d) => PathBuf::from(d),
                None => return err_out("missing dir"),
            };
            let show_hidden = rest.get(1).map(|s| s == "1" || s == "true").unwrap_or(false);
            match list_dir(&dir, show_hidden) {
                Ok(entries) => {
                    let mut out = String::new();
                    for e in entries {
                        out.push(e.kind_char());
                        out.push('\t');
                        out.push_str(&e.size.to_string());
                        out.push('\t');
                        out.push_str(&e.mtime.to_string());
                        out.push('\t');
                        out.push_str(&tsv_escape(&e.name));
                        out.push('\n');
                    }
                    print!("{}", out);
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        "mkdir" => {
            if rest.len() < 2 {
                return err_out("usage: mkdir <parent> <name>");
            }
            match make_dir(Path::new(&rest[0]), &rest[1]) {
                Ok(p) => {
                    println!("{}", p.display());
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        "copy" => {
            if rest.len() < 2 {
                return err_out("usage: copy <src> <dst_dir> [new_name]");
            }
            let new_name = rest.get(2).map(|s| s.as_str());
            match copy_entry(Path::new(&rest[0]), Path::new(&rest[1]), new_name) {
                Ok(p) => {
                    println!("{}", p.display());
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        "move" => {
            if rest.len() < 2 {
                return err_out("usage: move <src> <dst_dir> [new_name]");
            }
            let new_name = rest.get(2).map(|s| s.as_str());
            match move_entry(Path::new(&rest[0]), Path::new(&rest[1]), new_name) {
                Ok(p) => {
                    println!("{}", p.display());
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        "rename" => {
            if rest.len() < 2 {
                return err_out("usage: rename <src> <new_name>");
            }
            match rename_entry(Path::new(&rest[0]), &rest[1]) {
                Ok(p) => {
                    println!("{}", p.display());
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        "delete" => {
            if rest.is_empty() {
                return err_out("usage: delete <path>");
            }
            match remove_entry(Path::new(&rest[0])) {
                Ok(()) => {
                    println!("ok");
                    0
                }
                Err(e) => err_out(&e),
            }
        }
        _ => err_out(&format!("unknown op: {}", op)),
    }
}

fn err_out(msg: &str) -> i32 {
    eprintln!("{}", msg);
    1
}

// ------------------------- X5 control helper -------------------------

fn send_x5_cmd(cmd: &str) -> Result<String, String> {
    let port: u16 = env::var("X5_CTL_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .filter(|&p| p > 0)
        .ok_or_else(|| "X5 control channel unavailable".to_string())?;
    let token = env::var("X5_CTL_TOKEN").unwrap_or_default();
    let mut stream = TcpStream::connect_timeout(
        &format!("127.0.0.1:{}", port).parse().unwrap(),
        Duration::from_millis(800),
    )
    .map_err(|e| format!("control connect: {}", e))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let line = format!("{}\t{}\n", token, cmd);
    stream
        .write_all(line.as_bytes())
        .map_err(|e| format!("control write: {}", e))?;
    let mut resp = String::new();
    let _ = stream.read_to_string(&mut resp);
    Ok(resp.trim().to_string())
}

// ------------------------- TUI state -------------------------

struct PaneState {
    dir: PathBuf,
    entries: Vec<Entry>,
    cursor: usize,
    scroll: usize,
    err: Option<String>,
}

impl PaneState {
    fn new(dir: PathBuf, show_hidden: bool) -> Self {
        let mut p = Self {
            dir,
            entries: Vec::new(),
            cursor: 0,
            scroll: 0,
            err: None,
        };
        p.reload(show_hidden, None);
        p
    }

    fn reload(&mut self, show_hidden: bool, keep_name: Option<&str>) {
        match list_dir(&self.dir, show_hidden) {
            Ok(list) => {
                self.entries = list;
                self.err = None;
                if let Some(name) = keep_name {
                    if let Some(idx) = self.entries.iter().position(|e| e.name == name) {
                        self.cursor = idx;
                    }
                }
                if self.entries.is_empty() {
                    self.cursor = 0;
                    self.scroll = 0;
                } else if self.cursor >= self.entries.len() {
                    self.cursor = self.entries.len() - 1;
                }
            }
            Err(e) => {
                self.entries.clear();
                self.cursor = 0;
                self.scroll = 0;
                self.err = Some(e);
            }
        }
    }

    fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.cursor)
    }

    fn selected_path(&self) -> Option<PathBuf> {
        self.selected().map(|e| self.dir.join(&e.name))
    }

    fn move_cursor(&mut self, delta: isize) {
        if self.entries.is_empty() {
            self.cursor = 0;
            return;
        }
        let max = (self.entries.len() - 1) as isize;
        self.cursor = (self.cursor as isize + delta).clamp(0, max) as usize;
    }

    fn ensure_visible(&mut self, body_rows: usize) {
        if body_rows == 0 {
            return;
        }
        if self.cursor < self.scroll {
            self.scroll = self.cursor;
        } else if self.cursor >= self.scroll + body_rows {
            self.scroll = self.cursor + 1 - body_rows;
        }
    }
}

enum PromptMode {
    None,
    Mkdir(String),
    Rename { src: PathBuf, buf: String },
    ConfirmDelete(PathBuf),
}

fn term_size() -> (usize, usize) {
    unsafe {
        let mut ws: libc::winsize = std::mem::zeroed();
        if libc::ioctl(1, libc::TIOCGWINSZ, &mut ws) == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
            return (ws.ws_col as usize, ws.ws_row as usize);
        }
    }
    (80, 24)
}

fn fit_chars(s: &str, width: usize) -> String {
    let mut out = String::with_capacity(width);
    let mut n = 0usize;
    for ch in s.chars() {
        if n >= width {
            break;
        }
        out.push(ch);
        n += 1;
    }
    while n < width {
        out.push(' ');
        n += 1;
    }
    out
}

fn tail_chars(s: &str, width: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= width {
        return fit_chars(s, width);
    }
    if width <= 2 {
        return chars[chars.len() - width..].iter().collect();
    }
    let mut out = String::with_capacity(width);
    out.push('…');
    for c in &chars[chars.len() - (width - 1)..] {
        out.push(*c);
    }
    out
}

fn write_out(s: &str) {
    let mut out = std::io::stdout();
    let _ = out.write_all(s.as_bytes());
    let _ = out.flush();
}

fn draw(
    panes: &mut [PaneState; 2],
    active: usize,
    show_hidden: bool,
    status: &str,
    prompt: &PromptMode,
) {
    let (cols, rows) = term_size();
    let rows = rows.max(6);
    let cols = cols.max(24);
    let body_rows = rows.saturating_sub(4); // header + pane-header + sep + footer

    let left_w = cols / 2;
    let right_w = cols - left_w;

    panes[0].ensure_visible(body_rows);
    panes[1].ensure_visible(body_rows);

    let mut frame = String::with_capacity(cols * rows + 512);
    frame.push_str("\x1b[H");

    // Line 1: title bar.
    let title = format!(
        " x5fm  |  {}  |  hidden:{}  |  {}",
        if active == 0 { "LEFT" } else { "RIGHT" },
        if show_hidden { "on" } else { "off" },
        panes[active].dir.display()
    );
    frame.push_str("\x1b[48;5;236;38;5;75;1m");
    frame.push_str(&fit_chars(&title, cols));
    frame.push_str("\x1b[0m\r\n");

    // Line 2: pane headers.
    for (idx, w) in [(0usize, left_w), (1usize, right_w)] {
        let inner = w.saturating_sub(1);
        let prefix = if idx == active { "▶ " } else { "  " };
        let hdr = format!("{}{}", prefix, panes[idx].dir.display());
        if idx == active {
            frame.push_str("\x1b[48;5;24;97;1m");
        } else {
            frame.push_str("\x1b[48;5;235;38;5;246m");
        }
        frame.push_str(&tail_chars(&hdr, inner));
        frame.push_str("\x1b[0m");
        if idx == 0 {
            frame.push_str("\x1b[38;5;240m│\x1b[0m");
        }
    }
    frame.push_str("\r\n");

    // Body rows.
    for r in 0..body_rows {
        for (idx, w) in [(0usize, left_w), (1usize, right_w)] {
            let inner = w.saturating_sub(1);
            let p = &panes[idx];
            let entry_idx = p.scroll + r;
            if r == 0 && p.err.is_some() {
                let msg = format!("! {}", p.err.as_deref().unwrap_or("error"));
                frame.push_str("\x1b[31m");
                frame.push_str(&fit_chars(&msg, inner));
                frame.push_str("\x1b[0m");
            } else if let Some(e) = p.entries.get(entry_idx) {
                let is_cur = entry_idx == p.cursor;
                let suffix = if e.is_dir {
                    "/"
                } else if e.is_symlink {
                    "@"
                } else {
                    ""
                };
                let size_str = if e.is_dir {
                    String::from("<DIR>")
                } else {
                    format_size(e.size)
                };
                let size_w = if inner >= 26 { 8 } else { 0 };
                let name_w = inner.saturating_sub(size_w + 1);
                let disp_name = format!("{}{}", e.name, suffix);
                let line = if size_w > 0 {
                    format!(
                        "{} {:>7}",
                        fit_chars(&disp_name, name_w),
                        size_str
                    )
                } else {
                    fit_chars(&disp_name, inner)
                };

                if is_cur && idx == active {
                    frame.push_str("\x1b[48;5;31;97;1m");
                } else if is_cur {
                    frame.push_str("\x1b[48;5;238;37m");
                } else if e.is_dir {
                    frame.push_str("\x1b[38;5;75;1m");
                } else if e.is_symlink {
                    frame.push_str("\x1b[38;5;81m");
                } else {
                    frame.push_str("\x1b[38;5;252m");
                }
                frame.push_str(&fit_chars(&line, inner));
                frame.push_str("\x1b[0m");
            } else if r == 0 && p.entries.is_empty() {
                frame.push_str("\x1b[38;5;242m");
                frame.push_str(&fit_chars("(empty)", inner));
                frame.push_str("\x1b[0m");
            } else {
                frame.push_str(&fit_chars("", inner));
            }
            if idx == 0 {
                frame.push_str("\x1b[38;5;240m│\x1b[0m");
            }
        }
        frame.push_str("\r\n");
    }

    // Info line (selected entry metadata or status).
    let info = if !status.is_empty() {
        status.to_string()
    } else if let Some(e) = panes[active].selected() {
        format!(
            " {}  |  {}  |  {}  ({}/{})",
            e.name,
            if e.is_dir { "DIR".to_string() } else { format!("{} B", e.size) },
            format_mtime(e.mtime),
            panes[active].cursor + 1,
            panes[active].entries.len()
        )
    } else {
        format!(" 0 items")
    };
    frame.push_str("\x1b[48;5;235;38;5;249m");
    frame.push_str(&fit_chars(&info, cols));
    frame.push_str("\x1b[0m\r\n");

    // Bottom line: inline prompt or key hints.
    match prompt {
        PromptMode::None => {
            let hints = " Tab:pane j/k:move h/l:dir c:copy m:move n:mkdir r:ren d:del b:web .:hid q:quit";
            frame.push_str("\x1b[48;5;236;38;5;152m");
            frame.push_str(&fit_chars(hints, cols));
            frame.push_str("\x1b[0m");
        }
        PromptMode::Mkdir(buf) => {
            let s = format!(" New folder: {}_", buf);
            frame.push_str("\x1b[48;5;24;97m");
            frame.push_str(&fit_chars(&s, cols));
            frame.push_str("\x1b[0m");
        }
        PromptMode::Rename { buf, .. } => {
            let s = format!(" Rename to: {}_", buf);
            frame.push_str("\x1b[48;5;24;97m");
            frame.push_str(&fit_chars(&s, cols));
            frame.push_str("\x1b[0m");
        }
        PromptMode::ConfirmDelete(path) => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
            let s = format!(" Delete '{}'? (y/N)", name);
            frame.push_str("\x1b[48;5;88;97;1m");
            frame.push_str(&fit_chars(&s, cols));
            frame.push_str("\x1b[0m");
        }
    }

    write_out(&frame);
}

fn default_dirs(args: &[String]) -> (PathBuf, PathBuf) {
    let storage = env::var("X5_STORAGE").ok().map(PathBuf::from);
    let downloads = env::var("X5_DOWNLOADS").ok().map(PathBuf::from);
    let home = env::var("HOME").ok().map(PathBuf::from).unwrap_or_else(|| {
        env::current_dir().unwrap_or_else(|_| PathBuf::from("/"))
    });
    let cwd = env::current_dir().unwrap_or_else(|_| home.clone());

    let readable_dir = |p: &PathBuf| p.is_dir() && list_dir(p, false).is_ok();

    let left = if let Some(a) = args.first() {
        PathBuf::from(a)
    } else if let Some(s) = storage.as_ref().filter(|p| readable_dir(p)) {
        s.clone()
    } else {
        cwd.clone()
    };

    let right = if let Some(a) = args.get(1) {
        PathBuf::from(a)
    } else if let Some(d) = downloads.as_ref().filter(|p| readable_dir(p)) {
        d.clone()
    } else {
        home
    };

    (left, right)
}

fn run_tui(args: &[String]) -> i32 {
    let orig = unsafe {
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut t) != 0 {
            eprintln!("x5fm: not a terminal");
            return 1;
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

    let (left_dir, right_dir) = default_dirs(args);
    let mut show_hidden = false;
    let mut panes = [
        PaneState::new(left_dir, show_hidden),
        PaneState::new(right_dir, show_hidden),
    ];
    let mut active = 0usize;
    let mut status = String::new();
    let mut prompt = PromptMode::None;

    write_out("\x1b[?1049h\x1b[?25l\x1b[2J");
    draw(&mut panes, active, show_hidden, &status, &prompt);

    let mut buf = [0u8; 32];
    'outer: loop {
        if WINCH.swap(false, Ordering::SeqCst) {
            write_out("\x1b[2J");
            draw(&mut panes, active, show_hidden, &status, &prompt);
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
        let n = match std::io::stdin().read(&mut buf) {
            Ok(n) if n > 0 => n,
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };

        let mut i = 0;
        while i < n {
            let b = buf[i];
            let mut next_prompt: Option<PromptMode> = None;

            match &mut prompt {
                PromptMode::Mkdir(text) => {
                    match b {
                        27 => {
                            status = "Cancelled".into();
                            next_prompt = Some(PromptMode::None);
                            i = n;
                        }
                        b'\r' | b'\n' => {
                            let name = text.clone();
                            let dir = panes[active].dir.clone();
                            match make_dir(&dir, &name) {
                                Ok(p) => {
                                    let created = p.file_name().and_then(|x| x.to_str()).map(|s| s.to_string());
                                    panes[active].reload(show_hidden, created.as_deref());
                                    status = format!("Created {}", name);
                                }
                                Err(e) => status = format!("Error: {}", e),
                            }
                            next_prompt = Some(PromptMode::None);
                        }
                        8 | 127 => {
                            text.pop();
                        }
                        32..=126 => {
                            text.push(b as char);
                        }
                        _ => {}
                    }
                    i += 1;
                    if let Some(np) = next_prompt {
                        prompt = np;
                    }
                    draw(&mut panes, active, show_hidden, &status, &prompt);
                    continue;
                }
                PromptMode::Rename { src, buf: text } => {
                    match b {
                        27 => {
                            status = "Cancelled".into();
                            next_prompt = Some(PromptMode::None);
                            i = n;
                        }
                        b'\r' | b'\n' => {
                            let new_name = text.clone();
                            let s = src.clone();
                            match rename_entry(&s, &new_name) {
                                Ok(_) => {
                                    panes[active].reload(show_hidden, Some(&new_name));
                                    status = format!("Renamed to {}", new_name);
                                }
                                Err(e) => status = format!("Error: {}", e),
                            }
                            next_prompt = Some(PromptMode::None);
                        }
                        8 | 127 => {
                            text.pop();
                        }
                        32..=126 => {
                            text.push(b as char);
                        }
                        _ => {}
                    }
                    i += 1;
                    if let Some(np) = next_prompt {
                        prompt = np;
                    }
                    draw(&mut panes, active, show_hidden, &status, &prompt);
                    continue;
                }
                PromptMode::ConfirmDelete(path) => {
                    if b == b'y' || b == b'Y' {
                        let p = path.clone();
                        match remove_entry(&p) {
                            Ok(()) => {
                                panes[active].reload(show_hidden, None);
                                status = "Deleted".into();
                                if panes[0].dir == panes[1].dir {
                                    panes[1 - active].reload(show_hidden, None);
                                }
                            }
                            Err(e) => status = format!("Error: {}", e),
                        }
                    } else {
                        status = "Delete cancelled".into();
                    }
                    prompt = PromptMode::None;
                    i = n;
                    draw(&mut panes, active, show_hidden, &status, &prompt);
                    continue;
                }
                PromptMode::None => {}
            }

            // Normal mode keys.
            if b == b'q' || b == 3 {
                break 'outer;
            }
            status.clear();
            let mut action = String::new();
            match b {
                b'\t' => active = 1 - active,
                b'j' => panes[active].move_cursor(1),
                b'k' => panes[active].move_cursor(-1),
                b'g' => panes[active].cursor = 0,
                b'G' => {
                    let len = panes[active].entries.len();
                    panes[active].cursor = len.saturating_sub(1);
                }
                b'h' | 8 | 127 => {
                    let old_name = panes[active]
                        .dir
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                    let parent = parent_of(&panes[active].dir);
                    if parent != panes[active].dir {
                        panes[active].dir = parent;
                        panes[active].cursor = 0;
                        panes[active].scroll = 0;
                        panes[active].reload(show_hidden, old_name.as_deref());
                    }
                }
                b'l' | b'\r' | b'\n' => {
                    if let Some(e) = panes[active].selected().cloned() {
                        if e.is_dir {
                            panes[active].dir = panes[active].dir.join(&e.name);
                            panes[active].cursor = 0;
                            panes[active].scroll = 0;
                            panes[active].reload(show_hidden, None);
                        } else {
                            let path = panes[active].dir.join(&e.name);
                            let url = format!("file://{}", path.display());
                            match send_x5_cmd(&format!("browser {}", url)) {
                                Ok(_) => status = format!("Opened {} in browser", e.name),
                                Err(_) => status = format!("Selected: {}", path.display()),
                            }
                        }
                    }
                }
                b'b' => {
                    if let Some(path) = panes[active].selected_path() {
                        let url = format!("file://{}", path.display());
                        match send_x5_cmd(&format!("browser {}", url)) {
                            Ok(r) => status = r,
                            Err(e) => status = e,
                        }
                    }
                }
                b'.' => {
                    show_hidden = !show_hidden;
                    let k0 = panes[0].selected().map(|e| e.name.clone());
                    let k1 = panes[1].selected().map(|e| e.name.clone());
                    panes[0].reload(show_hidden, k0.as_deref());
                    panes[1].reload(show_hidden, k1.as_deref());
                }
                b'R' => {
                    let k0 = panes[0].selected().map(|e| e.name.clone());
                    let k1 = panes[1].selected().map(|e| e.name.clone());
                    panes[0].reload(show_hidden, k0.as_deref());
                    panes[1].reload(show_hidden, k1.as_deref());
                    status = "Refreshed".into();
                }
                b'c' => action = "copy".into(),
                b'm' => action = "move".into(),
                b'n' => prompt = PromptMode::Mkdir(String::new()),
                b'r' => {
                    if let Some(e) = panes[active].selected() {
                        let src = panes[active].dir.join(&e.name);
                        prompt = PromptMode::Rename {
                            src,
                            buf: e.name.clone(),
                        };
                    }
                }
                b'd' => {
                    if let Some(path) = panes[active].selected_path() {
                        prompt = PromptMode::ConfirmDelete(path);
                    }
                }
                27 => {
                    // Escape sequences: arrows, PgUp/PgDn, F2/F5/F6/F7/F8.
                    if i + 2 < n && buf[i + 1] == b'[' {
                        match buf[i + 2] {
                            b'A' => panes[active].move_cursor(-1),
                            b'B' => panes[active].move_cursor(1),
                            b'C' => {
                                if let Some(e) = panes[active].selected().cloned() {
                                    if e.is_dir {
                                        panes[active].dir = panes[active].dir.join(&e.name);
                                        panes[active].cursor = 0;
                                        panes[active].scroll = 0;
                                        panes[active].reload(show_hidden, None);
                                    }
                                }
                            }
                            b'D' => {
                                let old_name = panes[active]
                                    .dir
                                    .file_name()
                                    .and_then(|s| s.to_str())
                                    .map(|s| s.to_string());
                                let parent = parent_of(&panes[active].dir);
                                if parent != panes[active].dir {
                                    panes[active].dir = parent;
                                    panes[active].cursor = 0;
                                    panes[active].scroll = 0;
                                    panes[active].reload(show_hidden, old_name.as_deref());
                                }
                            }
                            b'5' if i + 3 < n && buf[i + 3] == b'~' => {
                                panes[active].move_cursor(-10);
                                i += 1;
                            }
                            b'6' if i + 3 < n && buf[i + 3] == b'~' => {
                                panes[active].move_cursor(10);
                                i += 1;
                            }
                            b'1' if i + 4 < n && buf[i + 4] == b'~' => {
                                match buf[i + 3] {
                                    b'5' => action = "copy".into(), // F5
                                    b'7' => action = "move".into(), // F6
                                    b'8' => prompt = PromptMode::Mkdir(String::new()), // F7
                                    b'9' => {
                                        if let Some(path) = panes[active].selected_path() {
                                            prompt = PromptMode::ConfirmDelete(path);
                                        }
                                    }
                                    _ => {}
                                }
                                i += 2;
                            }
                            _ => {}
                        }
                        i += 2;
                    } else if i + 2 < n && buf[i + 1] == b'O' && buf[i + 2] == b'Q' {
                        // F2
                        if let Some(e) = panes[active].selected() {
                            let src = panes[active].dir.join(&e.name);
                            prompt = PromptMode::Rename {
                                src,
                                buf: e.name.clone(),
                            };
                        }
                        i += 2;
                    }
                }
                _ => {}
            }

            if !action.is_empty() {
                let other = 1 - active;
                if let Some(src) = panes[active].selected_path() {
                    let dst_dir = panes[other].dir.clone();
                    let res = if action == "copy" {
                        copy_entry(&src, &dst_dir, None)
                    } else {
                        move_entry(&src, &dst_dir, None)
                    };
                    match res {
                        Ok(dst) => {
                            let dst_name = dst
                                .file_name()
                                .and_then(|s| s.to_str())
                                .map(|s| s.to_string());
                            panes[active].reload(show_hidden, None);
                            panes[other].reload(show_hidden, dst_name.as_deref());
                            status = format!(
                                "{} -> {}",
                                if action == "copy" { "Copied" } else { "Moved" },
                                dst.display()
                            );
                        }
                        Err(e) => status = format!("Error: {}", e),
                    }
                }
            }

            i += 1;
        }
        draw(&mut panes, active, show_hidden, &status, &prompt);
    }

    write_out("\x1b[0m\x1b[?25h\x1b[?1049l");
    unsafe {
        libc::tcsetattr(0, libc::TCSANOW, &orig);
    }
    0
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let code = if args.first().map(|s| s.as_str()) == Some("--op") {
        run_op(&args[1..])
    } else {
        run_tui(&args)
    };
    std::process::exit(code);
}
