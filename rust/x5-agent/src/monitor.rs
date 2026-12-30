//! Tiny Linux/Android process-tree sampler used by the agent supervisor.
//!
//! No external dependencies beyond libc: reads /proc/<pid>/stat and
//! /proc/<pid>/status for each process in the child tree.

use std::collections::{HashMap, HashSet};
use std::fs;

#[derive(Clone, Debug, Default)]
pub struct Sample {
    pub rss_kb: u64,
    pub cpu_ticks: u64,
    pub pids: Vec<i32>,
}

#[derive(Clone, Copy, Debug)]
struct ProcStat {
    ppid: i32,
    ticks: u64,
    rss_pages: i64,
}

fn parse_stat(text: &str) -> Option<(i32, ProcStat)> {
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close <= open {
        return None;
    }
    let pid: i32 = text[..open].trim().parse().ok()?;
    let rest: Vec<&str> = text[close + 1..].split_whitespace().collect();
    if rest.len() < 22 {
        return None;
    }
    let ppid: i32 = rest[1].parse().ok()?;
    let utime: u64 = rest[11].parse().ok()?;
    let stime: u64 = rest[12].parse().ok()?;
    let rss_pages: i64 = rest[21].parse().ok()?;
    Some((
        pid,
        ProcStat {
            ppid,
            ticks: utime.saturating_add(stime),
            rss_pages,
        },
    ))
}

fn read_vm_rss_kb(pid: i32) -> Option<u64> {
    let text = fs::read_to_string(format!("/proc/{}/status", pid)).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let mut it = rest.split_whitespace();
            let kb: u64 = it.next()?.parse().ok()?;
            return Some(kb);
        }
    }
    None
}

fn scan_procs() -> HashMap<i32, ProcStat> {
    let mut map = HashMap::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return map;
    };
    for ent in entries.flatten() {
        let name = ent.file_name();
        let s = name.to_string_lossy();
        if !s.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(text) = fs::read_to_string(format!("/proc/{}/stat", s)) else {
            continue;
        };
        if let Some((pid, st)) = parse_stat(&text) {
            map.insert(pid, st);
        }
    }
    map
}

pub fn sample_tree(root: i32) -> Sample {
    let procs = scan_procs();
    if !procs.contains_key(&root) {
        return Sample::default();
    }
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for (&pid, st) in &procs {
        children.entry(st.ppid).or_default().push(pid);
    }
    let mut seen = HashSet::new();
    let mut stack = vec![root];
    let mut pids = Vec::new();
    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        if !procs.contains_key(&pid) {
            continue;
        }
        pids.push(pid);
        if let Some(kids) = children.get(&pid) {
            for &k in kids {
                stack.push(k);
            }
        }
    }
    pids.sort_unstable();
    let page_kb = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64 / 1024;
    let mut rss_kb = 0u64;
    let mut cpu_ticks = 0u64;
    for pid in &pids {
        if let Some(st) = procs.get(pid) {
            cpu_ticks = cpu_ticks.saturating_add(st.ticks);
            if let Some(kb) = read_vm_rss_kb(*pid) {
                rss_kb = rss_kb.saturating_add(kb);
            } else if st.rss_pages > 0 {
                rss_kb = rss_kb.saturating_add(st.rss_pages as u64 * page_kb.max(1));
            }
        }
    }
    Sample {
        rss_kb,
        cpu_ticks,
        pids,
    }
}

pub fn pid_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    let rc = unsafe { libc::kill(pid, 0) };
    if rc == 0 {
        return true;
    }
    let err = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    // EPERM or SELinux EACCES both mean the process exists but is not
    // signalable from this domain (e.g. a task started via `run-as`).
    err == libc::EPERM || err == libc::EACCES
}

pub fn signal_tree(root: i32, pgid: i32, sig: i32) {
    let pids = sample_tree(root).pids;
    if pgid > 0 && pgid != root {
        unsafe {
            libc::kill(-pgid, sig);
        }
    }
    for pid in pids {
        unsafe {
            libc::kill(pid, sig);
        }
    }
    if root > 0 {
        unsafe {
            libc::kill(root, sig);
        }
    }
}

pub fn set_nice_tree(root: i32, nice: i32) {
    let pids = sample_tree(root).pids;
    for pid in pids {
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, nice);
        }
    }
}

/// Decode a raw waitpid status into (exited, code_or_signal).
pub fn decode_wait_status(status: i32) -> (bool, i32) {
    let sig = status & 0x7f;
    if sig == 0 {
        (true, (status >> 8) & 0xff)
    } else {
        (false, sig)
    }
}

pub fn total_ram_mb() -> u64 {
    let pages = unsafe { libc::sysconf(libc::_SC_PHYS_PAGES) };
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if pages > 0 && page > 0 {
        return (pages as u64).saturating_mul(page as u64) / (1024 * 1024);
    }
    0
}

pub fn clock_ticks_per_sec() -> u64 {
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if hz > 0 {
        hz as u64
    } else {
        100
    }
}
