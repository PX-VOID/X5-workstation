//! Lightweight task metadata stored under linux-home/.x5/agents/*.json.
//! The format is intentionally small, line-oriented JSON understood by the
//! app's backup state capture and by `x5agent` itself.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Task {
    pub version: i32,
    pub id: String,
    pub harness: String,
    pub title: String,
    pub status: String,
    pub cwd: String,
    pub log: String,
    pub argv: Vec<String>,
    pub resume_argv: Vec<String>,
    pub created: i64,
    pub updated: i64,
    pub supervisor_pid: i32,
    pub child_pid: i32,
    pub pgid: i32,
    pub exit_code: Option<i32>,
    pub resumes: i32,
    pub session: String,
    pub soft_mb: u64,
    pub hard_mb: u64,
    pub rss_kb: u64,
    pub peak_rss_kb: u64,
    pub cpu_pct: u64,
    pub limit_state: String,
    pub killed_by_limit: bool,
    pub cpu_niced: bool,
    pub auto_resume: bool,
    pub note: String,
}

impl Task {
    pub fn new(id: String, harness: String, title: String, cwd: String) -> Self {
        let now = now_secs();
        Task {
            version: 1,
            id,
            harness,
            title,
            status: "queued".to_string(),
            cwd,
            log: String::new(),
            argv: Vec::new(),
            resume_argv: Vec::new(),
            created: now,
            updated: now,
            supervisor_pid: 0,
            child_pid: 0,
            pgid: 0,
            exit_code: None,
            resumes: 0,
            session: String::new(),
            soft_mb: 0,
            hard_mb: 0,
            rss_kb: 0,
            peak_rss_kb: 0,
            cpu_pct: 0,
            limit_state: "ok".to_string(),
            killed_by_limit: false,
            cpu_niced: false,
            auto_resume: true,
            note: String::new(),
        }
    }
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn esc_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 4);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn json_str(s: &str) -> String {
    format!("\"{}\"", esc_json(s))
}

fn json_str_array(items: &[String]) -> String {
    let mut out = String::from("[");
    for (i, s) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&json_str(s));
    }
    out.push(']');
    out
}

impl Task {
    pub fn to_json(&self) -> String {
        let exit = match self.exit_code {
            Some(n) => n.to_string(),
            None => "null".to_string(),
        };
        let mut s = String::new();
        s.push_str("{\n");
        s.push_str(&format!("  \"version\": {},\n", self.version));
        s.push_str(&format!("  \"id\": {},\n", json_str(&self.id)));
        s.push_str(&format!("  \"harness\": {},\n", json_str(&self.harness)));
        s.push_str(&format!("  \"title\": {},\n", json_str(&self.title)));
        s.push_str(&format!("  \"status\": {},\n", json_str(&self.status)));
        s.push_str(&format!("  \"cwd\": {},\n", json_str(&self.cwd)));
        s.push_str(&format!("  \"log\": {},\n", json_str(&self.log)));
        s.push_str(&format!("  \"argv\": {},\n", json_str_array(&self.argv)));
        s.push_str(&format!("  \"resume_argv\": {},\n", json_str_array(&self.resume_argv)));
        s.push_str(&format!("  \"created\": {},\n", self.created));
        s.push_str(&format!("  \"updated\": {},\n", self.updated));
        s.push_str(&format!("  \"supervisor_pid\": {},\n", self.supervisor_pid));
        s.push_str(&format!("  \"child_pid\": {},\n", self.child_pid));
        s.push_str(&format!("  \"pgid\": {},\n", self.pgid));
        s.push_str(&format!("  \"exit_code\": {},\n", exit));
        s.push_str(&format!("  \"resumes\": {},\n", self.resumes));
        s.push_str(&format!("  \"session\": {},\n", json_str(&self.session)));
        s.push_str(&format!("  \"soft_mb\": {},\n", self.soft_mb));
        s.push_str(&format!("  \"hard_mb\": {},\n", self.hard_mb));
        s.push_str(&format!("  \"rss_kb\": {},\n", self.rss_kb));
        s.push_str(&format!("  \"peak_rss_kb\": {},\n", self.peak_rss_kb));
        s.push_str(&format!("  \"cpu_pct\": {},\n", self.cpu_pct));
        s.push_str(&format!("  \"limit_state\": {},\n", json_str(&self.limit_state)));
        s.push_str(&format!("  \"killed_by_limit\": {},\n", self.killed_by_limit));
        s.push_str(&format!("  \"cpu_niced\": {},\n", self.cpu_niced));
        s.push_str(&format!("  \"auto_resume\": {},\n", self.auto_resume));
        s.push_str(&format!("  \"note\": {}\n", json_str(&self.note)));
        s.push_str("}\n");
        s
    }
}

fn parse_json_string(v: &str) -> Option<String> {
    let mut chars = v.trim().chars().peekable();
    if chars.next()? != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'b' => out.push('\u{08}'),
                'f' => out.push('\u{0c}'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let mut hex = String::new();
                    for _ in 0..4 {
                        hex.push(chars.next()?);
                    }
                    let n = u32::from_str_radix(&hex, 16).ok()?;
                    if let Some(ch) = char::from_u32(n) {
                        out.push(ch);
                    }
                }
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
    None
}

fn parse_json_array(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes: Vec<char> = v.trim().chars().collect();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == '"' {
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == '\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == '"' {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let frag: String = bytes[start..i.min(bytes.len())].iter().collect();
            if let Some(s) = parse_json_string(&frag) {
                out.push(s);
            }
        } else {
            i += 1;
        }
    }
    out
}

pub fn field_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    for line in text.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix(&needle) else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        let mut v = rest.trim();
        if let Some(stripped) = v.strip_suffix(',') {
            v = stripped.trim_end();
        }
        return Some(v);
    }
    None
}

pub fn str_field(text: &str, key: &str) -> String {
    field_value(text, key)
        .and_then(parse_json_string)
        .unwrap_or_default()
}

pub fn i64_field(text: &str, key: &str) -> Option<i64> {
    field_value(text, key).and_then(|v| v.trim().parse::<i64>().ok())
}

pub fn bool_field(text: &str, key: &str) -> bool {
    field_value(text, key).map(|v| v.trim() == "true").unwrap_or(false)
}

pub fn arr_field(text: &str, key: &str) -> Vec<String> {
    field_value(text, key).map(parse_json_array).unwrap_or_default()
}

impl Task {
    pub fn from_json(text: &str) -> Option<Self> {
        let id = str_field(text, "id");
        if id.is_empty() {
            return None;
        }
        let exit_raw = field_value(text, "exit_code").unwrap_or("");
        let exit_code = if exit_raw == "null" || exit_raw.is_empty() {
            None
        } else {
            exit_raw.parse::<i32>().ok()
        };
        Some(Task {
            version: i64_field(text, "version").unwrap_or(1) as i32,
            id,
            harness: str_field(text, "harness"),
            title: str_field(text, "title"),
            status: str_field(text, "status"),
            cwd: str_field(text, "cwd"),
            log: str_field(text, "log"),
            argv: arr_field(text, "argv"),
            resume_argv: arr_field(text, "resume_argv"),
            created: i64_field(text, "created").unwrap_or(0),
            updated: i64_field(text, "updated").unwrap_or(0),
            supervisor_pid: i64_field(text, "supervisor_pid").unwrap_or(0) as i32,
            child_pid: i64_field(text, "child_pid").unwrap_or(0) as i32,
            pgid: i64_field(text, "pgid").unwrap_or(0) as i32,
            exit_code,
            resumes: i64_field(text, "resumes").unwrap_or(0) as i32,
            session: str_field(text, "session"),
            soft_mb: i64_field(text, "soft_mb").unwrap_or(0).max(0) as u64,
            hard_mb: i64_field(text, "hard_mb").unwrap_or(0).max(0) as u64,
            rss_kb: i64_field(text, "rss_kb").unwrap_or(0).max(0) as u64,
            peak_rss_kb: i64_field(text, "peak_rss_kb").unwrap_or(0).max(0) as u64,
            cpu_pct: i64_field(text, "cpu_pct").unwrap_or(0).max(0) as u64,
            limit_state: {
                let s = str_field(text, "limit_state");
                if s.is_empty() { "ok".to_string() } else { s }
            },
            killed_by_limit: bool_field(text, "killed_by_limit"),
            cpu_niced: bool_field(text, "cpu_niced"),
            auto_resume: field_value(text, "auto_resume").is_none()
                || bool_field(text, "auto_resume"),
            note: str_field(text, "note"),
        })
    }
}

pub fn tasks_dir(linux_home: &Path) -> PathBuf {
    linux_home.join(".x5/agents")
}

pub fn logs_dir(linux_home: &Path) -> PathBuf {
    tasks_dir(linux_home).join("logs")
}

pub fn task_path(linux_home: &Path, id: &str) -> PathBuf {
    tasks_dir(linux_home).join(format!("{}.json", id))
}

pub fn log_path(linux_home: &Path, task: &Task) -> PathBuf {
    if task.log.is_empty() {
        return logs_dir(linux_home).join(format!("{}.log", task.id));
    }
    let rel = task.log.trim_start_matches('/');
    tasks_dir(linux_home).join(rel)
}

pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("x5"),
        std::process::id()
    ));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("create {}: {}", tmp.display(), e))?;
        f.write_all(data).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
        f.sync_all().ok();
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {}", path.display(), e))
}

pub fn save_task(linux_home: &Path, task: &Task) -> Result<(), String> {
    atomic_write(&task_path(linux_home, &task.id), task.to_json().as_bytes())
}

pub fn load_task(linux_home: &Path, id: &str) -> Result<Task, String> {
    let path = task_path(linux_home, id);
    let text = fs::read_to_string(&path).map_err(|e| format!("task {}: {}", id, e))?;
    Task::from_json(&text).ok_or_else(|| format!("task {}: invalid metadata", id))
}

pub fn list_tasks(linux_home: &Path) -> Vec<Task> {
    let dir = tasks_dir(linux_home);
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return out;
    };
    for ent in entries.flatten() {
        let path = ent.path();
        if !path.is_file() || path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(&path) {
            if let Some(t) = Task::from_json(&text) {
                out.push(t);
            }
        }
    }
    out.sort_by(|a, b| b.updated.cmp(&a.updated).then(b.created.cmp(&a.created)));
    out
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn new_task_id() -> String {
    let mut rnd = [0u8; 2];
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        let _ = f.read_exact(&mut rnd);
    }
    format!(
        "t-{}-{:04x}",
        now_millis(),
        u16::from_be_bytes(rnd)
    )
}

pub fn append_log_file(path: &Path, line: &str) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{}", line);
    }
}

pub fn read_log_tail(path: &Path, lines: usize) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return String::new();
    };
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    let mut out = all[start..].join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    out
}
