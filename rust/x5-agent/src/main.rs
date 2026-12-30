//! X5 agent harness manager and background task runner (`x5agent`).
//!
//! Commands:
//!   x5agent bootstrap
//!   x5agent env [harness]
//!   x5agent harness <list|info|env|preflight|install|update|uninstall> [name]
//!   x5agent run [options] -- CMD [ARG...]
//!   x5agent list [--json]
//!   x5agent status [id]
//!   x5agent log <id> [lines] [--follow]
//!   x5agent stop|kill <id>
//!   x5agent resume <id> | resume-all
//!   x5agent resume-argv <id> -- CMD [ARG...]
//!   x5agent remove <id>
//!   x5agent supervise <id>     (internal detached supervisor)

mod harness;
mod monitor;
mod task;

use harness::{default_hard_mb, default_soft_mb, ensure_layout, find_harness, max_agents};
use monitor::{
    clock_ticks_per_sec, decode_wait_status, pid_alive, sample_tree, set_nice_tree, signal_tree,
};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use task::{
    append_log_file, list_tasks, load_task, log_path, new_task_id, now_secs, read_log_tail,
    save_task, task_path, valid_id, Task,
};

fn linux_home() -> Result<PathBuf, String> {
    if let Some(p) = env::var_os("X5_LINUX_HOME") {
        let p = PathBuf::from(p);
        if !p.as_os_str().is_empty() {
            return Ok(p);
        }
    }
    if let Some(h) = env::var_os("X5_HOME") {
        let p = PathBuf::from(h).join("linux-home");
        if !p.as_os_str().is_empty() {
            return Ok(p);
        }
    }
    if let Some(h) = env::var_os("HOME") {
        let p = PathBuf::from(h).join("linux-home");
        return Ok(p);
    }
    Err("X5_LINUX_HOME is not set".into())
}

fn linux_bin_path() -> Option<PathBuf> {
    if let Some(p) = env::var_os("X5_LINUX_BIN") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            for n in ["libx5linux.so", "x5linux"] {
                let p = dir.join(n);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn host_find_in_path(name: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    for dir in env::split_paths(&path) {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn human_mb(kb: u64) -> String {
    if kb == 0 {
        "0M".into()
    } else if kb < 1024 {
        format!("{}K", kb)
    } else {
        format!("{}M", kb / 1024)
    }
}

fn age_string(updated: i64) -> String {
    let d = now_secs().saturating_sub(updated).max(0);
    if d < 60 {
        format!("{}s", d)
    } else if d < 3600 {
        format!("{}m", d / 60)
    } else if d < 86400 {
        format!("{}h", d / 3600)
    } else {
        format!("{}d", d / 86400)
    }
}

fn spawn_supervisor(id: &str) -> Result<i32, String> {
    let exe = env::current_exe().map_err(|e| format!("current exe: {}", e))?;
    let mut cmd = Command::new(exe);
    cmd.arg("supervise").arg(id);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("cannot start task supervisor: {}", e))?;
    Ok(child.id() as i32)
}

fn task_alive(t: &Task) -> bool {
    (t.status == "running" || t.status == "queued")
        && (pid_alive(t.supervisor_pid) || pid_alive(t.child_pid))
}

fn resolve_argv(t: &Task) -> Vec<String> {
    let raw: &Vec<String> = if t.resumes > 0 && !t.resume_argv.is_empty() {
        &t.resume_argv
    } else {
        &t.argv
    };
    if raw.is_empty() {
        return Vec::new();
    }
    let first = &raw[0];
    if first == "linux" || first == "alpine" {
        if let Some(linux) = linux_bin_path() {
            let mut v = vec![linux.to_string_lossy().into_owned()];
            v.extend(raw[1..].iter().cloned());
            return v;
        }
        return raw.clone();
    }
    let host_direct = Path::new(first).is_absolute()
        || (first.contains('/') && Path::new(first).is_file())
        || host_find_in_path(first).is_some();
    if host_direct {
        return raw.clone();
    }
    if let Some(linux) = linux_bin_path() {
        let mut v = vec![linux.to_string_lossy().into_owned()];
        v.extend(raw.iter().cloned());
        return v;
    }
    raw.clone()
}

fn supervisor_grace_secs() -> u64 {
    env::var("X5_AGENT_GRACE_SEC")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(5)
        .clamp(1, 60)
}

fn try_wait(child: i32) -> Option<i32> {
    let mut status: libc::c_int = 0;
    let rc = unsafe { libc::waitpid(child, &mut status, libc::WNOHANG) };
    if rc == child {
        Some(status)
    } else {
        None
    }
}

fn finalize_task(linux_home: &Path, task: &mut Task, raw_status: i32, killed_by_limit: bool) {
    let (exited, code) = decode_wait_status(raw_status);
    task.exit_code = Some(code);
    task.killed_by_limit = killed_by_limit;
    task.status = if killed_by_limit {
        "killed".into()
    } else if exited && code == 0 {
        "done".into()
    } else if !exited && (code == libc::SIGTERM || code == libc::SIGINT || code == libc::SIGHUP) {
        "stopped".into()
    } else {
        "failed".into()
    };
    if killed_by_limit {
        task.limit_state = "killed".into();
    }
    task.updated = now_secs();
    task.supervisor_pid = 0;
    task.child_pid = 0;
    task.pgid = 0;
    let _ = save_task(linux_home, task);
    let log = log_path(linux_home, task);
    append_log_file(
        &log,
        &format!(
            "[x5agent] task {} exited status={} code={} peak_rss={} MB{}",
            task.id,
            task.status,
            task.exit_code.unwrap_or(-1),
            task.peak_rss_kb / 1024,
            if killed_by_limit { " (limit kill)" } else { "" }
        ),
    );
}

fn acquire_supervisor_lock(linux_home: &Path, id: &str) -> Result<fs::File, String> {
    let dir = task::tasks_dir(linux_home);
    let _ = fs::create_dir_all(&dir);
    let path = dir.join(format!(".{}.lock", id));
    let f = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| format!("open supervisor lock: {}", e))?;
    let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc != 0 {
        return Err(format!("task {} already has an active supervisor", id));
    }
    Ok(f)
}

fn supervise(linux_home: &Path, id: &str) -> Result<i32, String> {
    // One supervisor per task even if resume/run is invoked concurrently.
    let _supervisor_lock = acquire_supervisor_lock(linux_home, id)?;
    let mut task = load_task(linux_home, id)?;
    let log = log_path(linux_home, &task);
    if let Some(parent) = log.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let supervisor_pid = std::process::id() as i32;
    task.supervisor_pid = supervisor_pid;
    task.status = "running".into();
    task.updated = now_secs();
    let _ = save_task(linux_home, &task);

    let argv = resolve_argv(&task);
    if argv.is_empty() {
        let msg = "empty command";
        task.status = "failed".into();
        task.note = msg.into();
        task.supervisor_pid = 0;
        task.updated = now_secs();
        let _ = save_task(linux_home, &task);
        append_log_file(&log, &format!("[x5agent] task {} failed: {}", id, msg));
        return Err(msg.to_string());
    }

    let log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log)
        .map_err(|e| format!("open log {}: {}", log.display(), e))?;
    {
        let mut f = &log_file;
        let _ = writeln!(
            f,
            "[x5agent] task {} harness={} attempt={} soft={}MB hard={}MB started_epoch={}",
            task.id,
            if task.harness.is_empty() { "-" } else { &task.harness },
            task.resumes + 1,
            task.soft_mb,
            task.hard_mb,
            now_secs()
        );
    }
    let out_clone = log_file
        .try_clone()
        .map_err(|e| format!("clone log handle: {}", e))?;
    let err_clone = log_file
        .try_clone()
        .map_err(|e| format!("clone log handle: {}", e))?;

    let cwd = PathBuf::from(&task.cwd);
    let run_dir = if cwd.is_dir() { cwd } else { linux_home.to_path_buf() };
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    cmd.stdin(Stdio::null()).stdout(Stdio::from(out_clone)).stderr(Stdio::from(err_clone));
    cmd.current_dir(run_dir);
    cmd.env("X5_HARNESS", &task.harness);
    cmd.env("X5_AGENT_HOME", linux_home.join(".x5/agents"));
    cmd.env("X5_HARNESS_HOME", linux_home.join(".x5/harnesses"));
    cmd.env("X5_TASK_ID", &task.id);
    cmd.env("X5_TASK_LOG", log.to_string_lossy().into_owned());
    if env::var_os("TERM").is_none() {
        cmd.env("TERM", "xterm-256color");
    }
    unsafe {
        cmd.pre_exec(|| {
            libc::setpgid(0, 0);
            Ok(())
        });
    }
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("spawn failed: {}", e);
            task.status = "failed".into();
            task.note = msg.clone();
            task.supervisor_pid = 0;
            task.updated = now_secs();
            let _ = save_task(linux_home, &task);
            append_log_file(&log, &format!("[x5agent] task {} {}", id, msg));
            return Err(msg);
        }
    };
    let child_pid = child.id() as i32;
    drop(child);
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, child_pid as libc::id_t, 10);
    }
    task.child_pid = child_pid;
    task.pgid = child_pid;
    task.updated = now_secs();
    let _ = save_task(linux_home, &task);

    let hz = clock_ticks_per_sec().max(1);
    let grace = supervisor_grace_secs();
    let mut last_sample = Instant::now()
        .checked_sub(Duration::from_secs(1))
        .unwrap_or_else(Instant::now);
    let mut prev_ticks: u64 = 0;
    let mut prev_time = Instant::now();
    let mut hard_stop: Option<Instant> = None;
    let mut soft_warned = false;
    let mut cpu_over_since: Option<Instant> = None;
    let mut killed_by_limit = false;
    #[allow(unused_assignments)]
    let mut raw_status: Option<i32> = None;

    loop {
        if let Some(st) = try_wait(child_pid) {
            raw_status = Some(st);
            break;
        }
        if let Some(t0) = hard_stop {
            if t0.elapsed() >= Duration::from_secs(grace) {
                append_log_file(
                    &log,
                    &format!(
                        "[x5agent] hard limit grace {}s expired; SIGKILL task {}",
                        grace, id
                    ),
                );
                signal_tree(child_pid, task.pgid, libc::SIGKILL);
                killed_by_limit = true;
                // Wait until the killed child is reaped.
                loop {
                    if let Some(st) = try_wait(child_pid) {
                        raw_status = Some(st);
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
                break;
            }
        }
        if last_sample.elapsed() >= Duration::from_secs(1) {
            let sample = sample_tree(child_pid);
            let now = Instant::now();
            let dt_ms = now.duration_since(prev_time).as_millis().max(1) as u64;
            let cpu_pct = if sample.cpu_ticks >= prev_ticks {
                let dticks = sample.cpu_ticks - prev_ticks;
                ((dticks * 100_000) / (hz * dt_ms)).min(10_000)
            } else {
                0
            };
            prev_ticks = sample.cpu_ticks;
            prev_time = now;
            last_sample = now;
            task.rss_kb = sample.rss_kb;
            if sample.rss_kb > task.peak_rss_kb {
                task.peak_rss_kb = sample.rss_kb;
            }
            task.cpu_pct = cpu_pct;

            let soft_kb = task.soft_mb.saturating_mul(1024);
            let hard_kb = task.hard_mb.saturating_mul(1024);
            if hard_kb > 0 && sample.rss_kb >= hard_kb && hard_stop.is_none() {
                task.limit_state = "hard".into();
                hard_stop = Some(now);
                append_log_file(
                    &log,
                    &format!(
                        "[x5agent] HARD limit exceeded: rss={}KB hard={}MB; SIGSTOP task {} for {}s grace",
                        sample.rss_kb,
                        task.hard_mb,
                        id,
                        grace
                    ),
                );
                signal_tree(child_pid, task.pgid, libc::SIGSTOP);
            } else if hard_stop.is_none() && soft_kb > 0 && sample.rss_kb >= soft_kb {
                task.limit_state = "soft".into();
                set_nice_tree(child_pid, 19);
                task.cpu_niced = true;
                if !soft_warned {
                    soft_warned = true;
                    append_log_file(
                        &log,
                        &format!(
                            "[x5agent] WARN soft limit exceeded: rss={}KB soft={}MB; nice +19 applied",
                            sample.rss_kb, task.soft_mb
                        ),
                    );
                }
            } else if hard_stop.is_none() && task.limit_state == "soft" {
                task.limit_state = "ok".into();
            }

            if cpu_pct > 90 {
                let since = *cpu_over_since.get_or_insert(now);
                if since.elapsed() >= Duration::from_secs(30) && !task.cpu_niced {
                    task.cpu_niced = true;
                    append_log_file(
                        &log,
                        &format!(
                            "[x5agent] CPU above 90% for 30s (now {}%); lowering priority to nice +19",
                            cpu_pct
                        ),
                    );
                    set_nice_tree(child_pid, 19);
                }
            } else {
                cpu_over_since = None;
            }
            task.updated = now_secs();
            let _ = save_task(linux_home, &task);
        }
        thread::sleep(Duration::from_millis(250));
    }

    if let Some(st) = raw_status {
        finalize_task(linux_home, &mut task, st, killed_by_limit);
    }
    Ok(0)
}

fn parse_run_args(args: &[String]) -> Result<(Task, Vec<String>), String> {
    let (linux_home, _) = (linux_home()?, ());
    let mut harness = String::new();
    let mut title = String::new();
    let mut cwd = env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| linux_home.to_string_lossy().into_owned());
    let mut soft: Option<u64> = None;
    let mut hard: Option<u64> = None;
    let mut auto_resume = true;
    let mut session = String::new();
    let mut note = String::new();
    let mut command: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--" {
            command.extend_from_slice(&args[i + 1..]);
            break;
        }
        match a.as_str() {
            "--harness" | "-H" => {
                i += 1;
                harness = args.get(i).cloned().ok_or("--harness needs a name")?;
            }
            "--title" | "-t" => {
                i += 1;
                title = args.get(i).cloned().ok_or("--title needs text")?;
            }
            "--cwd" | "-C" => {
                i += 1;
                cwd = args.get(i).cloned().ok_or("--cwd needs a path")?;
            }
            "--soft" => {
                i += 1;
                soft = Some(
                    args.get(i)
                        .ok_or("--soft needs MB")?
                        .parse()
                        .map_err(|_| "--soft must be a number in MB".to_string())?,
                );
            }
            "--hard" => {
                i += 1;
                hard = Some(
                    args.get(i)
                        .ok_or("--hard needs MB")?
                        .parse()
                        .map_err(|_| "--hard must be a number in MB".to_string())?,
                );
            }
            "--no-resume" => auto_resume = false,
            "--session" => {
                i += 1;
                session = args.get(i).cloned().ok_or("--session needs an id")?;
            }
            "--note" => {
                i += 1;
                note = args.get(i).cloned().ok_or("--note needs text")?;
            }
            s if s.starts_with('-') => {
                return Err(format!("unknown run option: {} (use -- before the command)", s));
            }
            _ => {
                command.extend_from_slice(&args[i..]);
                break;
            }
        }
        i += 1;
    }
    if command.is_empty() {
        return Err("usage: x5agent run [options] -- CMD [ARG...]".into());
    }
    if !harness.is_empty() && find_harness(&linux_home, &harness).is_none() {
        return Err(format!(
            "unknown harness: {} (run: x5agent harness list)",
            harness
        ));
    }
    let cwd_path = PathBuf::from(&cwd);
    if !cwd_path.is_dir() {
        return Err(format!("cwd is not a directory: {}", cwd));
    }
    let cwd = fs::canonicalize(&cwd_path)
        .unwrap_or(cwd_path)
        .to_string_lossy()
        .into_owned();
    let (def_soft, def_hard) = (default_soft_mb(), default_hard_mb());
    let soft_mb = soft.unwrap_or(def_soft);
    let hard_mb = hard.unwrap_or(def_hard);
    if hard_mb > 0 && soft_mb > hard_mb {
        return Err(format!(
            "soft limit {} MB is above hard limit {} MB",
            soft_mb, hard_mb
        ));
    }
    if title.trim().is_empty() {
        title = if !harness.is_empty() {
            format!("{} {}", harness, command[0])
        } else {
            Path::new(&command[0])
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| command[0].clone())
        };
    }
    let mut id = new_task_id();
    let mut tries = 0;
    while task_path(&linux_home, &id).exists() && tries < 10 {
        id = new_task_id();
        tries += 1;
    }
    let mut task = Task::new(id.clone(), harness, title, cwd);
    task.log = format!("logs/{}.log", id);
    task.argv = command.clone();
    task.resume_argv = command;
    task.soft_mb = soft_mb;
    task.hard_mb = hard_mb;
    task.auto_resume = auto_resume;
    task.session = session;
    task.note = note;
    Ok((task, Vec::new()))
}

fn cmd_run(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    let (mut task, _) = parse_run_args(args)?;
    let running = list_tasks(linux_home)
        .into_iter()
        .filter(task_alive)
        .count();
    let max = max_agents();
    if running >= max {
        return Err(format!(
            "agent concurrency limit reached ({}/{} running); stop a task or set X5_AGENT_MAX",
            running, max
        ));
    }
    if task.harness.is_empty() && task.argv.is_empty() {
        return Err("no command".into());
    }
    save_task(linux_home, &task)?;
    let log = log_path(linux_home, &task);
    if let Err(e) = spawn_supervisor(&task.id) {
        task.status = "failed".into();
        task.note = e.clone();
        task.updated = now_secs();
        let _ = save_task(linux_home, &task);
        return Err(e);
    }
    // Let the supervisor publish its first state write (best-effort).
    thread::sleep(Duration::from_millis(80));
    let latest = load_task(linux_home, &task.id).unwrap_or(task.clone());
    println!(
        "task {} started (harness={}, limits={}MB/{}MB, log=/root/.x5/agents/logs/{}.log, status={})",
        latest.id,
        if latest.harness.is_empty() { "-" } else { &latest.harness },
        latest.soft_mb,
        latest.hard_mb,
        latest.id,
        latest.status
    );
    println!("follow: x5agent log {} --follow   status: x5agent status {}", latest.id, latest.id);
    let _ = log;
    Ok(0)
}

fn cmd_list(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    let tasks = list_tasks(linux_home);
    if args.iter().any(|a| a == "--json") {
        let mut out = String::from("[\n");
        for (i, t) in tasks.iter().enumerate() {
            let json = t.to_json();
            let trimmed = json.trim_end();
            out.push_str(trimmed);
            if i + 1 < tasks.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("]\n");
        print!("{}", out);
        return Ok(0);
    }
    if tasks.is_empty() {
        println!("no agent tasks (start one: x5agent run --title demo -- sh -c '...')");
        return Ok(0);
    }
    println!(
        "{:<22} {:<10} {:<8} {:<11} {:<7} {:<6} {:<8} TITLE",
        "ID", "HARNESS", "STATUS", "RSS/PEAK", "CPU", "LIMIT", "AGE"
    );
    for t in tasks {
        let alive = task_alive(&t);
        let status = if t.status == "running" && !alive {
            "stale".to_string()
        } else {
            t.status.clone()
        };
        println!(
            "{:<22} {:<10} {:<8} {:<11} {:<7} {:<6} {:<8} {}",
            t.id,
            if t.harness.is_empty() { "-" } else { &t.harness },
            status,
            format!("{}/{}", human_mb(t.rss_kb), human_mb(t.peak_rss_kb)),
            format!("{}%", t.cpu_pct),
            t.limit_state,
            age_string(t.updated),
            t.title
        );
    }
    Ok(0)
}

fn cmd_status(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    if let Some(id) = args.first() {
        let t = load_task(linux_home, id)?;
        let alive = task_alive(&t);
        println!("id: {}", t.id);
        println!("title: {}", t.title);
        println!("harness: {}", if t.harness.is_empty() { "-" } else { &t.harness });
        println!("status: {}{}", t.status, if t.status == "running" && !alive { " (stale)" } else { "" });
        println!("alive: {}", if alive { "yes" } else { "no" });
        println!("cwd: {}", t.cwd);
        println!("log: {}", log_path(linux_home, &t).display());
        println!("argv: {}", t.argv.join(" "));
        if !t.resume_argv.is_empty() {
            println!("resume_argv: {}", t.resume_argv.join(" "));
        }
        println!("created: {} updated: {}", t.created, t.updated);
        println!("resumes: {} auto_resume: {}", t.resumes, t.auto_resume);
        if !t.session.is_empty() {
            println!("session: {}", t.session);
        }
        println!(
            "rss: {} MB peak: {} MB cpu: {}%",
            t.rss_kb / 1024,
            t.peak_rss_kb / 1024,
            t.cpu_pct
        );
        println!(
            "limits: soft {} MB hard {} MB state {} killed_by_limit {} cpu_niced {}",
            t.soft_mb, t.hard_mb, t.limit_state, t.killed_by_limit, t.cpu_niced
        );
        println!(
            "pids: supervisor={} child={} pgid={} exit_code={:?}",
            t.supervisor_pid, t.child_pid, t.pgid, t.exit_code
        );
        if !t.note.is_empty() {
            println!("note: {}", t.note);
        }
        return Ok(0);
    }
    let tasks = list_tasks(linux_home);
    let running = tasks.iter().filter(|t| task_alive(t)).count();
    let done = tasks.iter().filter(|t| t.status == "done").count();
    let failed = tasks.iter().filter(|t| t.status == "failed" || t.status == "killed").count();
    println!(
        "agents: {} running/{} total ({} done, {} failed/killed) max={} default_limits={}MB/{}MB",
        running,
        tasks.len(),
        done,
        failed,
        max_agents(),
        default_soft_mb(),
        default_hard_mb()
    );
    if !tasks.is_empty() {
        return cmd_list(linux_home, &[]);
    }
    Ok(0)
}

fn cmd_log(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    let id = args.first().ok_or("usage: x5agent log <id> [lines] [--follow]")?;
    let follow = args.iter().any(|a| a == "--follow" || a == "-f");
    let lines = args
        .iter()
        .skip(1)
        .find_map(|a| a.parse::<usize>().ok())
        .unwrap_or(80);
    let task = load_task(linux_home, id)?;
    let path = log_path(linux_home, &task);
    let initial = read_log_tail(&path, lines);
    print!("{}", initial);
    let _ = io::stdout().flush();
    if !follow {
        return Ok(0);
    }
    let mut offset = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    loop {
        thread::sleep(Duration::from_millis(400));
        if let Ok(mut f) = fs::File::open(&path) {
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            if len > offset {
                if f.seek(SeekFrom::Start(offset)).is_ok() {
                    let mut buf = String::new();
                    if f.read_to_string(&mut buf).is_ok() {
                        print!("{}", buf);
                        let _ = io::stdout().flush();
                        offset = len;
                    }
                }
            } else if len < offset {
                offset = len;
            }
        }
        let current = load_task(linux_home, id).unwrap_or_else(|_| task.clone());
        if current.status != "running" && current.status != "queued" {
            // Print anything written right before exit, then stop.
            if let Ok(rest) = fs::read_to_string(&path) {
                if rest.len() as u64 > offset {
                    print!("{}", &rest[offset as usize..]);
                    let _ = io::stdout().flush();
                }
            }
            break;
        }
    }
    Ok(0)
}

fn cmd_stop(linux_home: &Path, args: &[String], force: bool) -> Result<i32, String> {
    let id = args
        .first()
        .filter(|a| !a.starts_with("--"))
        .ok_or("usage: x5agent stop|kill <id>")?;
    let mut task = load_task(linux_home, id)?;
    if !task_alive(&task) {
        println!("task {} is not running (status={})", id, task.status);
        return Ok(0);
    }
    let sig = if force || args.iter().any(|a| a == "--force" || a == "-9") {
        libc::SIGKILL
    } else {
        libc::SIGTERM
    };
    if task.child_pid > 0 {
        signal_tree(task.child_pid, task.pgid, sig);
    } else if task.supervisor_pid > 0 {
        unsafe {
            libc::kill(task.supervisor_pid, sig);
        }
    }
    task.note = format!(
        "{} requested{}",
        if sig == libc::SIGKILL { "SIGKILL" } else { "SIGTERM" },
        if force { " (force)" } else { "" }
    );
    task.updated = now_secs();
    let _ = save_task(linux_home, &task);
    println!(
        "sent {} to task {} (pgid {})",
        if sig == libc::SIGKILL { "SIGKILL" } else { "SIGTERM" },
        id,
        task.pgid
    );
    Ok(0)
}

fn cmd_resume_argv(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    let id = args.first().ok_or("usage: x5agent resume-argv <id> -- CMD [ARG...]")?;
    let rest = if args.get(1).map(|s| s.as_str()) == Some("--") {
        &args[2..]
    } else {
        &args[1..]
    };
    if rest.is_empty() {
        return Err("resume-argv needs a command".into());
    }
    let mut task = load_task(linux_home, id)?;
    task.resume_argv = rest.to_vec();
    task.updated = now_secs();
    save_task(linux_home, &task)?;
    let log = log_path(linux_home, &task);
    append_log_file(
        &log,
        &format!("[x5agent] resume command set: {}", rest.join(" ")),
    );
    println!("task {} resume argv: {}", id, rest.join(" "));
    Ok(0)
}

fn resume_one(linux_home: &Path, id: &str, explicit: bool) -> Result<bool, String> {
    let mut task = load_task(linux_home, id)?;
    if !valid_id(id) {
        return Err("invalid task id".into());
    }
    if task_alive(&task) {
        if explicit {
            println!("task {} is already running (supervisor {})", id, task.supervisor_pid);
        }
        return Ok(false);
    }
    if explicit {
        if task.status == "running" || task.status == "queued" || task.status == "killed" {
            // Allow explicit resume of interrupted or killed tasks.
            task.killed_by_limit = false;
            if task.limit_state == "killed" || task.limit_state == "hard" {
                task.limit_state = "ok".into();
            }
        } else if task.status == "done" || task.status == "failed" || task.status == "stopped" {
            // Explicit resume restarts finished tasks too.
        }
    } else if task.killed_by_limit {
        return Ok(false);
    }
    task.resumes += 1;
    task.status = "queued".into();
    task.supervisor_pid = 0;
    task.child_pid = 0;
    task.pgid = 0;
    task.exit_code = None;
    task.updated = now_secs();
    task.note = format!("resumed after restart (attempt {})", task.resumes + 1);
    save_task(linux_home, &task)?;
    let log = log_path(linux_home, &task);
    append_log_file(
        &log,
        &format!(
            "[x5agent] resume requested (attempt {})",
            task.resumes + 1
        ),
    );
    if let Err(e) = spawn_supervisor(id) {
        task.status = "failed".into();
        task.note = format!("resume spawn failed: {}", e);
        task.updated = now_secs();
        let _ = save_task(linux_home, &task);
        return Err(e);
    }
    Ok(true)
}

fn cmd_resume(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    if args.first().map(|s| s.as_str()) == Some("all") || args.iter().any(|a| a == "--all") {
        let mut resumed = 0;
        let quiet = args.iter().any(|a| a == "--quiet" || a == "-q");
        for t in list_tasks(linux_home) {
            if !t.auto_resume {
                continue;
            }
            if t.status != "running" && t.status != "queued" {
                continue;
            }
            if task_alive(&t) {
                continue;
            }
            match resume_one(linux_home, &t.id, false) {
                Ok(true) => {
                    resumed += 1;
                    if !quiet {
                        println!("resumed task {} ({})", t.id, t.title);
                    }
                }
                Ok(false) => {}
                Err(e) => eprintln!("warning: resume {}: {}", t.id, e),
            }
        }
        if !quiet {
            if resumed == 0 {
                println!("no resumable agent tasks");
            } else {
                println!("resumed {} task(s)", resumed);
            }
        }
        return Ok(0);
    }
    let Some(id) = args.iter().find(|a| !a.starts_with('-')) else {
        return Err("usage: x5agent resume <id> | resume all".into());
    };
    if resume_one(linux_home, id, true)? {
        println!("resumed task {}", id);
    }
    Ok(0)
}

fn cmd_remove(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    let id = args.first().ok_or("usage: x5agent remove <id>")?;
    let task = load_task(linux_home, id)?;
    if task_alive(&task) {
        return Err(format!("task {} is still running; stop it first", id));
    }
    let log = log_path(linux_home, &task);
    let _ = fs::remove_file(&log);
    let path = task_path(linux_home, id);
    fs::remove_file(&path).map_err(|e| format!("remove {}: {}", path.display(), e))?;
    println!("removed task {}", id);
    Ok(0)
}

fn cmd_env(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    if let Some(name) = args.first() {
        return harness::print_env(linux_home, &[name.clone()]);
    }
    harness::print_env(linux_home, &[])
}

fn usage() {
    println!(
        "x5agent — X5 lightweight agent harness and background task runner\n\
\n\
usage:\n\
  x5agent bootstrap\n\
  x5agent env [harness]\n\
  x5agent harness list | info <name> | env <name> | preflight [name]\n\
  x5agent harness install|update|uninstall <name> [--force|--purge]\n\
  x5agent run [--harness NAME] [--title TEXT] [--cwd DIR]\n\
               [--soft MB] [--hard MB] [--no-resume] [--session ID]\n\
               [--note TEXT] -- CMD [ARG...]\n\
  x5agent list [--json] | status [id] | log <id> [lines] [--follow]\n\
  x5agent stop|kill <id> [--force] | resume <id> | resume all\n\
  x5agent resume-argv <id> -- CMD [ARG...] | remove <id>\n\
\n\
Harnesses: opencode (optional musl), freebuff (optional glibc loader), luna (adapter/stub).\n\
Tasks/logs live in linux-home/.x5/agents; config stays in linux-home/.config."
    );
}

fn main() {
    // Behave like a normal Unix CLI when piped into `head`/`grep -m1`.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let args: Vec<String> = env::args().skip(1).collect();
    let lh = match linux_home() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("x5agent: {}", e);
            std::process::exit(1);
        }
    };
    let result = if args.is_empty() {
        usage();
        Ok(0)
    } else {
        match args[0].as_str() {
            "help" | "--help" | "-h" | "usage" => {
                usage();
                Ok(0)
            }
            "bootstrap" | "setup" | "init" => {
                ensure_layout(&lh);
                println!("ok: agent dirs/wrappers ready at {}", lh.join(".x5").display());
                Ok(0)
            }
            "env" => cmd_env(&lh, &args[1..]),
            "harness" | "harnesses" | "h" => harness::cmd_harness(&lh, &args[1..]),
            "run" | "start" => cmd_run(&lh, &args[1..]),
            "list" | "ls" | "tasks" => cmd_list(&lh, &args[1..]),
            "status" | "st" => cmd_status(&lh, &args[1..]),
            "log" | "logs" => cmd_log(&lh, &args[1..]),
            "stop" => cmd_stop(&lh, &args[1..], false),
            "kill" => cmd_stop(&lh, &args[1..], true),
            "resume" => cmd_resume(&lh, &args[1..]),
            "resume-argv" => cmd_resume_argv(&lh, &args[1..]),
            "remove" | "rm" => cmd_remove(&lh, &args[1..]),
            "supervise" => {
                let id = match args.get(1) {
                    Some(id) => id,
                    None => {
                        eprintln!("x5agent: supervise needs task id");
                        std::process::exit(2);
                    }
                };
                supervise(&lh, id)
            }
            other => Err(format!("unknown command: {} (try: x5agent help)", other)),
        }
    };
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("x5agent: {}", e);
            std::process::exit(1);
        }
    }
}
