//! Execution engine for the X5 shell: fork/exec, pipelines, redirection,
//! built-ins, simple job control.

use crate::expand::{expand_single, expand_word, ShellEnv};
use crate::parser::{
    parse, AndOrOp, Command, ListEntry, ParseError, Redirect, SimpleCommand,
};
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub static SIGINT_FLAG: AtomicBool = AtomicBool::new(false);

extern "C" fn sigint_handler(_sig: libc::c_int) {
    SIGINT_FLAG.store(true, Ordering::SeqCst);
}

pub fn write_fd(fd: i32, s: &str) {
    let bytes = s.as_bytes();
    let mut off = 0usize;
    while off < bytes.len() {
        let n = unsafe {
            libc::write(
                fd,
                bytes[off..].as_ptr() as *const libc::c_void,
                bytes.len() - off,
            )
        };
        if n <= 0 {
            break;
        }
        off += n as usize;
    }
}

fn last_err() -> String {
    io::Error::last_os_error().to_string()
}

fn reset_signals_for_child() {
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_DFL);
        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
        libc::signal(libc::SIGTSTP, libc::SIG_DFL);
        libc::signal(libc::SIGTTIN, libc::SIG_DFL);
        libc::signal(libc::SIGTTOU, libc::SIG_DFL);
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        libc::signal(libc::SIGCHLD, libc::SIG_DFL);
    }
}

fn ignore_sig(sig: libc::c_int) {
    unsafe {
        libc::signal(sig, libc::SIG_IGN);
    }
}

fn install_sigint_handler() {
    unsafe {
        let mut sa: libc::sigaction = std::mem::zeroed();
        sa.sa_sigaction = sigint_handler as *const () as usize;
        sa.sa_flags = 0;
        libc::sigemptyset(&mut sa.sa_mask);
        libc::sigaction(libc::SIGINT, &sa, std::ptr::null_mut());
    }
}

const CORE_APPLETS: &[&str] = &[
    "ls", "cat", "cp", "mv", "rm", "mkdir", "touch", "echo", "grep", "find", "head", "tail",
    "wc", "chmod", "true", "false", "sleep", "env",
];

const LINUX_TOOLS: &[&str] = &[
    "git", "nano", "vi", "vim", "python3", "python", "pip3", "pip", "node", "npm", "npx", "apk",
    "ssh", "scp", "curl", "wget", "tar", "gzip", "zip", "unzip", "make", "gcc", "g++", "cc",
];

const BUILTINS: &[&str] = &[
    "cd", "pwd", "export", "unset", "exit", "echo", "test", "[", "true", "false", ".", "source",
    "set", "shift", "read", "jobs", "fg", "bg", "wait", ":", "type", "x5", "alias", "unalias",
    "layer",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JobState {
    Running,
    Stopped,
    Done,
}

#[derive(Debug, Clone)]
pub struct Job {
    pub id: i32,
    pub pgid: i32,
    pub pids: Vec<i32>,
    pub state: JobState,
    pub status: i32,
}

pub struct Shell {
    pub vars: HashMap<String, String>,
    pub exported: HashSet<String>,
    pub last_status: i32,
    pub positional: Vec<String>,
    pub script_name: String,
    pub interactive: bool,
    pub shell_pid: i32,
    pub tty_fd: i32,
    pub shell_pgid: i32,
    pub core_bin: PathBuf,
    pub exited: Option<i32>,
    pub errexit: bool,
    pub jobs: Vec<Job>,
    pub next_job_id: i32,
    pub aliases: HashMap<String, String>,
    pub rc_sig: Option<String>,
}

impl ShellEnv for Shell {
    fn get_var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }

    fn positional(&self) -> &[String] {
        &self.positional
    }

    fn script_name(&self) -> &str {
        &self.script_name
    }

    fn last_status(&self) -> i32 {
        self.last_status
    }

    fn shell_pid(&self) -> i32 {
        self.shell_pid
    }

    fn command_subst(&mut self, command: &str) -> String {
        self.run_command_subst(command)
    }
}

fn resolve_core_bin() -> PathBuf {
    if let Ok(p) = std::env::var("X5_CORE_BIN") {
        if !p.is_empty() && Path::new(&p).exists() {
            return PathBuf::from(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["libx5core.so", "x5core"] {
                let p = dir.join(name);
                if p.exists() {
                    return p;
                }
            }
        }
    }
    PathBuf::from("x5core")
}

impl Shell {
    pub fn new(interactive: bool) -> Self {
        let mut vars: HashMap<String, String> = HashMap::new();
        let mut exported: HashSet<String> = HashSet::new();
        for (k, v) in std::env::vars() {
            exported.insert(k.clone());
            vars.insert(k, v);
        }
        if !vars.contains_key("PATH") {
            vars.insert(
                "PATH".to_string(),
                "/system/bin:/system/xbin:/product/bin:/vendor/bin".to_string(),
            );
            exported.insert("PATH".to_string());
        }
        if !vars.contains_key("PWD") {
            if let Ok(cwd) = std::env::current_dir() {
                vars.insert("PWD".to_string(), cwd.to_string_lossy().into_owned());
                exported.insert("PWD".to_string());
            }
        }
        if !vars.contains_key("HOME") {
            vars.insert("HOME".to_string(), "/".to_string());
            exported.insert("HOME".to_string());
        }
        Shell {
            vars,
            exported,
            last_status: 0,
            positional: Vec::new(),
            script_name: "x5sh".to_string(),
            interactive,
            shell_pid: unsafe { libc::getpid() },
            tty_fd: -1,
            shell_pgid: unsafe { libc::getpgrp() },
            core_bin: resolve_core_bin(),
            exited: None,
            errexit: false,
            jobs: Vec::new(),
            next_job_id: 1,
            aliases: HashMap::new(),
            rc_sig: None,
        }
    }

    pub fn setup_noninteractive(&mut self) {
        self.interactive = false;
        self.tty_fd = -1;
        ignore_sig(libc::SIGPIPE);
    }

    pub fn reap_jobs_now(&mut self) {
        self.reap_jobs();
    }

    pub fn setup_interactive_tty(&mut self) {
        if unsafe { libc::isatty(0) } == 1 {
            self.interactive = true;
            self.tty_fd = 0;
            self.shell_pgid = unsafe { libc::getpgrp() };
            unsafe {
                libc::tcsetpgrp(0, self.shell_pgid);
            }
            install_sigint_handler();
            ignore_sig(libc::SIGTTOU);
            ignore_sig(libc::SIGTTIN);
            ignore_sig(libc::SIGTSTP);
            ignore_sig(libc::SIGQUIT);
            ignore_sig(libc::SIGPIPE);
        } else {
            self.interactive = false;
            self.tty_fd = -1;
            ignore_sig(libc::SIGPIPE);
        }
    }

    // ------------------------- top-level script -------------------------

    pub fn run_source(&mut self, src: &str) -> i32 {
        let cmd = match parse(src) {
            Ok(c) => c,
            Err(ParseError::Incomplete) => {
                write_fd(2, "x5sh: syntax error: incomplete command\n");
                self.last_status = 2;
                return 2;
            }
            Err(ParseError::Syntax(msg)) => {
                write_fd(2, &format!("x5sh: syntax error: {}\n", msg));
                self.last_status = 2;
                return 2;
            }
        };
        let st = self.exec_command(&cmd);
        if let Some(code) = self.exited {
            code
        } else {
            st
        }
    }

    pub fn exec_command(&mut self, cmd: &Command) -> i32 {
        let status = self.exec_command_inner(cmd);
        self.last_status = status;
        status
    }

    fn exec_command_inner(&mut self, cmd: &Command) -> i32 {
        match cmd {
            Command::Simple(sc) => self.exec_simple(sc),
            Command::List(entries) => self.exec_list(entries),
            Command::AndOr { first, rest } => {
                let mut st = self.exec_command(first);
                for (op, rhs) in rest {
                    if self.exited.is_some() {
                        break;
                    }
                    let run = match op {
                        AndOrOp::And => st == 0,
                        AndOrOp::Or => st != 0,
                    };
                    if run {
                        st = self.exec_command(rhs);
                    }
                }
                st
            }
            Command::Pipeline { negated, stages } => {
                let st = self.exec_pipeline(stages, *negated);
                st
            }
            Command::If {
                branches,
                else_branch,
            } => {
                for (cond, body) in branches {
                    let c = self.exec_command(cond);
                    if self.exited.is_some() {
                        return c;
                    }
                    if c == 0 {
                        return self.exec_command(body);
                    }
                }
                match else_branch {
                    Some(b) => self.exec_command(b),
                    None => 0,
                }
            }
            Command::While {
                until,
                condition,
                body,
            } => {
                let mut st = 0;
                loop {
                    if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
                        return 130;
                    }
                    let c = self.exec_command(condition);
                    if self.exited.is_some() {
                        return c;
                    }
                    let go = if *until { c != 0 } else { c == 0 };
                    if !go {
                        break;
                    }
                    st = self.exec_command(body);
                    if self.exited.is_some() {
                        return st;
                    }
                    if self.errexit && st != 0 {
                        self.exited = Some(st);
                        return st;
                    }
                }
                st
            }
            Command::For { var, words, body } => {
                let items: Vec<String> = match words {
                    Some(raws) => {
                        let mut v = Vec::new();
                        for w in raws {
                            let mut fields = expand_word(self, w);
                            v.append(&mut fields);
                        }
                        v
                    }
                    None => self.positional.clone(),
                };
                let mut st = 0;
                for item in items {
                    if SIGINT_FLAG.swap(false, Ordering::SeqCst) {
                        return 130;
                    }
                    self.vars.insert(var.clone(), item);
                    st = self.exec_command(body);
                    if self.exited.is_some() {
                        return st;
                    }
                    if self.errexit && st != 0 {
                        self.exited = Some(st);
                        return st;
                    }
                }
                st
            }
            Command::Group { subshell, body } => {
                if *subshell {
                    self.run_subshell(body)
                } else {
                    self.exec_command(body)
                }
            }
            Command::Redirected {
                command,
                redirects,
            } => {
                let reds = match self.expand_redirects(redirects) {
                    Ok(r) => r,
                    Err(e) => {
                        write_fd(2, &format!("x5sh: {}\n", e));
                        return 1;
                    }
                };
                self.with_temp_redirects(&reds, |sh| sh.exec_command(command))
            }
        }
    }

    fn exec_list(&mut self, entries: &[ListEntry]) -> i32 {
        let mut st = 0;
        for e in entries {
            if self.exited.is_some() {
                break;
            }
            if e.background {
                st = self.spawn_background(&e.command);
            } else {
                st = self.exec_command(&e.command);
                if self.errexit && st != 0 && self.exited.is_none() {
                    self.exited = Some(st);
                    return st;
                }
            }
        }
        st
    }

    // ------------------------- redirection -------------------------

    fn expand_redirects(&mut self, redirs: &[Redirect]) -> Result<Vec<ERedirect>, String> {
        let mut out = Vec::new();
        for r in redirs {
            match r {
                Redirect::In { fd, target } => {
                    let t = expand_single(self, target);
                    if t.is_empty() {
                        return Err("empty redirection target".to_string());
                    }
                    out.push(ERedirect::In { fd: *fd, target: t });
                }
                Redirect::Out {
                    fd,
                    target,
                    append,
                } => {
                    let t = expand_single(self, target);
                    if t.is_empty() {
                        return Err("empty redirection target".to_string());
                    }
                    out.push(ERedirect::Out {
                        fd: *fd,
                        target: t,
                        append: *append,
                    });
                }
                Redirect::Dup { fd, target } => {
                    out.push(ERedirect::Dup {
                        fd: *fd,
                        target: *target,
                    });
                }
            }
        }
        Ok(out)
    }

    fn with_temp_redirects<F>(&mut self, reds: &[ERedirect], f: F) -> i32
    where
        F: FnOnce(&mut Self) -> i32,
    {
        if reds.is_empty() {
            return f(self);
        }
        let mut fds: Vec<i32> = Vec::new();
        for r in reds {
            let fd = match r {
                ERedirect::In { fd, .. }
                | ERedirect::Out { fd, .. }
                | ERedirect::Dup { fd, .. } => *fd,
            };
            if !fds.contains(&fd) {
                fds.push(fd);
            }
        }
        let mut saved: Vec<(i32, Option<i32>)> = Vec::new();
        for fd in &fds {
            let old = unsafe { libc::fcntl(*fd, libc::F_DUPFD_CLOEXEC, 10) };
            saved.push((*fd, if old >= 0 { Some(old) } else { None }));
        }
        if let Err(e) = apply_redirects(reds) {
            write_fd(2, &format!("x5sh: {}\n", e));
            restore_fds(&saved);
            return 1;
        }
        let st = f(self);
        restore_fds(&saved);
        st
    }

    // ------------------------- pipelines / background -------------------------

    fn exec_pipeline(&mut self, stages: &[Command], negated: bool) -> i32 {
        if stages.is_empty() {
            return 0;
        }
        if stages.len() == 1 {
            let st = self.exec_command(&stages[0]);
            return if negated {
                if st == 0 { 1 } else { 0 }
            } else {
                st
            };
        }
        let n = stages.len();
        let mut pids: Vec<i32> = Vec::with_capacity(n);
        let mut prev_read: Option<i32> = None;

        for (i, stage) in stages.iter().enumerate() {
            let mut pipe_fds = [-1i32; 2];
            if i + 1 < n {
                if unsafe { libc::pipe(pipe_fds.as_mut_ptr()) } != 0 {
                    write_fd(2, &format!("x5sh: pipe: {}\n", last_err()));
                    return 1;
                }
            }
            let pid = unsafe { libc::fork() };
            if pid < 0 {
                write_fd(2, &format!("x5sh: fork: {}\n", last_err()));
                return 1;
            }
            if pid == 0 {
                unsafe {
                    reset_signals_for_child();
                    if i == 0 {
                        libc::setpgid(0, 0);
                    } else {
                        libc::setpgid(0, pids[0]);
                    }
                }
                if let Some(pr) = prev_read {
                    unsafe {
                        libc::dup2(pr, 0);
                    }
                }
                if pipe_fds[1] >= 0 {
                    unsafe {
                        libc::dup2(pipe_fds[1], 1);
                    }
                }
                if prev_read.is_some() {
                    unsafe {
                        libc::close(prev_read.unwrap());
                    }
                }
                if pipe_fds[0] >= 0 {
                    unsafe {
                        libc::close(pipe_fds[0]);
                    }
                }
                if pipe_fds[1] >= 0 {
                    unsafe {
                        libc::close(pipe_fds[1]);
                    }
                }
                self.interactive = false;
                self.tty_fd = -1;
                let st = self.exec_command(stage);
                let code = self.exited.unwrap_or(st);
                unsafe { libc::_exit(code & 0xff) };
            }
            // Parent.
            if i == 0 {
                unsafe {
                    libc::setpgid(pid, pid);
                    if self.interactive && self.tty_fd >= 0 {
                        libc::tcsetpgrp(self.tty_fd, pid);
                    }
                }
            } else {
                unsafe {
                    libc::setpgid(pid, pids[0]);
                }
            }
            pids.push(pid);
            if prev_read.is_some() {
                unsafe {
                    libc::close(prev_read.unwrap());
                }
            }
            if pipe_fds[1] >= 0 {
                unsafe {
                    libc::close(pipe_fds[1]);
                }
            }
            prev_read = if pipe_fds[0] >= 0 {
                Some(pipe_fds[0])
            } else {
                None
            };
        }
        if let Some(pr) = prev_read {
            unsafe {
                libc::close(pr);
            }
        }

        let mut last_st = 0;
        let mut stopped_any = false;
        for (idx, pid) in pids.iter().enumerate() {
            let (st, stopped) = self.wait_pid(*pid);
            if stopped {
                stopped_any = true;
            }
            if idx + 1 == n {
                last_st = st;
            }
        }
        if stopped_any {
            self.add_job(pids[0], pids.clone(), JobState::Stopped, 0);
            write_fd(1, "\n[1]+ Stopped\n");
            last_st = 128 + libc::SIGTSTP;
        }
        if self.interactive && self.tty_fd >= 0 {
            unsafe {
                libc::tcsetpgrp(self.tty_fd, self.shell_pgid);
            }
        }
        if negated {
            if last_st == 0 { 1 } else { 0 }
        } else {
            last_st
        }
    }

    fn spawn_background(&mut self, cmd: &Command) -> i32 {
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            write_fd(2, &format!("x5sh: fork: {}\n", last_err()));
            return 1;
        }
        if pid == 0 {
            unsafe {
                reset_signals_for_child();
                libc::setpgid(0, 0);
                if self.interactive {
                    let devnull = CString::new("/dev/null").unwrap();
                    let fd = libc::open(devnull.as_ptr(), libc::O_RDONLY);
                    if fd >= 0 {
                        libc::dup2(fd, 0);
                        if fd != 0 {
                            libc::close(fd);
                        }
                    }
                }
            }
            self.interactive = false;
            self.tty_fd = -1;
            let st = self.exec_command(cmd);
            let code = self.exited.unwrap_or(st);
            unsafe { libc::_exit(code & 0xff) };
        }
        unsafe {
            libc::setpgid(pid, pid);
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(Job {
            id,
            pgid: pid,
            pids: vec![pid],
            state: JobState::Running,
            status: 0,
        });
        if self.interactive {
            write_fd(1, &format!("[{}] {}\n", id, pid));
        }
        0
    }

    fn run_subshell(&mut self, body: &Command) -> i32 {
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            write_fd(2, &format!("x5sh: fork: {}\n", last_err()));
            return 1;
        }
        if pid == 0 {
            unsafe {
                reset_signals_for_child();
            }
            self.interactive = false;
            self.tty_fd = -1;
            let st = self.exec_command(body);
            let code = self.exited.unwrap_or(st);
            unsafe { libc::_exit(code & 0xff) };
        }
        let (st, _stopped) = self.wait_pid(pid);
        st
    }

    fn wait_pid(&mut self, pid: i32) -> (i32, bool) {
        let mut status = 0i32;
        // Only an interactive job-control shell cares about child stops.
        // A background subshell must wait for its child to finish, so that
        // a stop + SIGCONT does not make the subshell exit early.
        let flags = if self.interactive { libc::WUNTRACED } else { 0 };
        loop {
            let r = unsafe { libc::waitpid(pid, &mut status, flags) };
            if r < 0 {
                let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    continue;
                }
                return (127, false);
            }
            if libc::WIFSTOPPED(status) {
                let sig = libc::WSTOPSIG(status);
                return (128 + sig, true);
            }
            if libc::WIFSIGNALED(status) {
                let sig = libc::WTERMSIG(status);
                if sig == libc::SIGINT {
                    write_fd(1, "\n");
                }
                return (128 + sig, false);
            }
            if libc::WIFEXITED(status) {
                return (libc::WEXITSTATUS(status), false);
            }
        }
    }

    fn add_job(&mut self, pgid: i32, pids: Vec<i32>, state: JobState, status: i32) {
        let id = self.next_job_id;
        self.next_job_id += 1;
        self.jobs.push(Job {
            id,
            pgid,
            pids,
            state,
            status,
        });
    }

    fn reap_jobs(&mut self) {
        loop {
            let mut status = 0i32;
            let r = unsafe {
                libc::waitpid(
                    -1,
                    &mut status,
                    libc::WNOHANG | libc::WUNTRACED | libc::WCONTINUED,
                )
            };
            if r <= 0 {
                break;
            }
            let mut found = false;
            for job in self.jobs.iter_mut() {
                if job.pids.contains(&r) || job.pgid == r {
                    found = true;
                    if libc::WIFSTOPPED(status) {
                        job.state = JobState::Stopped;
                    } else if libc::WIFCONTINUED(status) {
                        job.state = JobState::Running;
                    } else if libc::WIFEXITED(status) {
                        job.state = JobState::Done;
                        job.status = libc::WEXITSTATUS(status);
                    } else if libc::WIFSIGNALED(status) {
                        job.state = JobState::Done;
                        job.status = 128 + libc::WTERMSIG(status);
                    }
                }
            }
            let _ = found;
        }
    }

    pub fn reap_and_prompt_jobs(&mut self) {
        self.reap_jobs();
        self.jobs.retain(|j| j.state != JobState::Done);
    }

    // ------------------------- simple command -------------------------

    fn exec_simple(&mut self, sc: &SimpleCommand) -> i32 {
        // Expand assignments.
        let mut assigns: Vec<(String, String)> = Vec::new();
        for (name, raw) in &sc.assignments {
            let val = expand_single(self, raw);
            assigns.push((name.clone(), val));
        }
        // Expand words.
        let mut args: Vec<String> = Vec::new();
        for raw in &sc.words {
            let mut fields = expand_word(self, raw);
            args.append(&mut fields);
        }
        // Alias expansion (editable-layer shell rc).
        if !args.is_empty() && !self.aliases.is_empty() {
            let mut seen: HashSet<String> = HashSet::new();
            let mut guard = 0;
            while guard < 16 {
                guard += 1;
                let first = args[0].clone();
                if !seen.insert(first.clone()) {
                    break;
                }
                let val = match self.aliases.get(&first) {
                    Some(v) => v.clone(),
                    None => break,
                };
                let parsed = match parse(&val) {
                    Ok(c) => c,
                    Err(_) => break,
                };
                let simple = match parsed {
                    Command::Simple(sc)
                        if sc.assignments.is_empty() && sc.redirects.is_empty() =>
                    {
                        sc
                    }
                    _ => break,
                };
                let mut words: Vec<String> = Vec::new();
                for w in &simple.words {
                    words.extend(expand_word(self, w));
                }
                if words.is_empty() {
                    break;
                }
                words.extend(args.drain(1..));
                args = words;
            }
        }

        // Expand redirects.
        let reds = match self.expand_redirects(&sc.redirects) {
            Ok(r) => r,
            Err(e) => {
                write_fd(2, &format!("x5sh: {}\n", e));
                return 1;
            }
        };

        if args.is_empty() {
            // Assignment-only (or redirect-only) command.
            self.with_temp_redirects(&reds, |_sh| 0);
            for (name, val) in assigns {
                self.vars.insert(name, val);
            }
            return 0;
        }

        let name = args[0].clone();
        let cmd_args: Vec<String> = args[1..].to_vec();

        let x5_backup = name == "x5"
            && matches!(cmd_args.first().map(|s| s.as_str()), Some("backup") | Some("sync"))
            && self
                .vars
                .get("X5_BACKUP_BIN")
                .map(|v| !v.is_empty())
                .unwrap_or(false);
        let x5_agent = name == "x5"
            && matches!(cmd_args.first().map(|s| s.as_str()), Some("agent") | Some("agents"))
            && self
                .vars
                .get("X5_AGENT_BIN")
                .map(|v| !v.is_empty())
                .unwrap_or(false);
        if is_builtin(&name) && !x5_backup && !x5_agent {
            // Temporarily apply command assignments.
            let mut saved: Vec<(String, Option<String>)> = Vec::new();
            let persistent = is_special_builtin(&name);
            for (k, v) in &assigns {
                if !persistent {
                    saved.push((k.clone(), self.vars.get(k).cloned()));
                }
                self.vars.insert(k.clone(), v.clone());
            }
            let st = self.with_temp_redirects(&reds, |sh| sh.run_builtin(&name, &cmd_args));
            if !persistent {
                for (k, old) in saved {
                    match old {
                        Some(v) => {
                            self.vars.insert(k, v);
                        }
                        None => {
                            self.vars.remove(&k);
                        }
                    }
                }
            }
            return st;
        }

        // External command: editable layer bin overrides, then applets,
        // x5fm/backup/agent/linux tools, then PATH.
        let layer_override = self.find_layer_bin(&name);
        let (path, argv): (String, Vec<String>) = if let Some(lp) = layer_override {
            self.wrap_layer_script(&lp, &cmd_args)
        } else if x5_backup {
            let bk = self.vars.get("X5_BACKUP_BIN").cloned().unwrap_or_default();
            let mut a = vec![bk.clone()];
            if cmd_args.first().map(|s| s.as_str()) == Some("sync") {
                a.push("sync".to_string());
                a.extend(cmd_args[1..].to_vec());
            } else if cmd_args.len() == 1 {
                a.push("status".to_string());
            } else {
                a.extend(cmd_args[1..].to_vec());
            }
            (bk, a)
        } else if x5_agent {
            let agent = self.vars.get("X5_AGENT_BIN").cloned().unwrap_or_default();
            let mut a = vec![agent.clone()];
            if cmd_args.len() == 1 {
                a.push("status".to_string());
            } else {
                a.extend(cmd_args[1..].to_vec());
            }
            (agent, a)
        } else if (name == "x5agent" || name == "agent")
            && self.vars.get("X5_AGENT_BIN").map(|v| !v.is_empty()).unwrap_or(false)
        {
            let agent = self.vars.get("X5_AGENT_BIN").cloned().unwrap_or_default();
            let mut a = vec![agent.clone()];
            a.extend(cmd_args.clone());
            (agent, a)
        } else if CORE_APPLETS.contains(&name.as_str()) {
            let core = self.core_bin.to_string_lossy().into_owned();
            let mut a = vec![core.clone(), name.clone()];
            a.extend(cmd_args.clone());
            (core, a)
        } else if (name == "x5fm" || name == "fm") && self.vars.contains_key("X5_FM_BIN") {
            let fm = self.vars.get("X5_FM_BIN").cloned().unwrap_or_default();
            let mut a = vec![fm.clone()];
            a.extend(cmd_args.clone());
            (fm, a)
        } else if (name == "x5backup" || name == "backup" || name == "sync")
            && self.vars.get("X5_BACKUP_BIN").map(|v| !v.is_empty()).unwrap_or(false)
        {
            let bk = self.vars.get("X5_BACKUP_BIN").cloned().unwrap_or_default();
            let mut a = vec![bk.clone()];
            if name == "sync" {
                a.push("sync".to_string());
            } else if name == "backup" && cmd_args.is_empty() {
                a.push("status".to_string());
            }
            a.extend(cmd_args.clone());
            (bk, a)
        } else if LINUX_TOOLS.contains(&name.as_str())
            && self.vars.get("X5_LINUX_BIN").map(|v| !v.is_empty()).unwrap_or(false)
        {
            let linux = self.vars.get("X5_LINUX_BIN").cloned().unwrap_or_default();
            let mut a = vec![linux.clone(), name.clone()];
            a.extend(cmd_args.clone());
            (linux, a)
        } else if (name == "linux" || name == "alpine")
            && self.vars.get("X5_LINUX_BIN").map(|v| !v.is_empty()).unwrap_or(false)
        {
            let linux = self.vars.get("X5_LINUX_BIN").cloned().unwrap_or_default();
            let mut a = vec![linux.clone()];
            if cmd_args.is_empty() {
                a.push("--shell".to_string());
            } else {
                a.extend(cmd_args.clone());
            }
            (linux, a)
        } else if name.contains('/') {
            if self.is_layer_bin_path(&name) {
                self.wrap_layer_script(&name, &cmd_args)
            } else {
                (name.clone(), args.clone())
            }
        } else {
            match self.find_in_path(&name) {
                Some(p) => {
                    if self.is_layer_bin_path(&p) {
                        self.wrap_layer_script(&p, &cmd_args)
                    } else {
                        (p, args.clone())
                    }
                }
                None => {
                    let linux_bin = self.vars.get("X5_LINUX_BIN").cloned().unwrap_or_default();
                    if !linux_bin.is_empty() {
                        let mut a = vec![linux_bin.clone(), name.clone()];
                        a.extend(cmd_args.clone());
                        (linux_bin, a)
                    } else {
                        write_fd(2, &format!("x5sh: {}: not found\n", name));
                        return 127;
                    }
                }
            }
        };

        let extra_env: Vec<(String, String)> = assigns.clone();
        let env = self.build_env(&extra_env);
        self.spawn_external(&name, &path, &argv, &env, &reds, self.interactive && self.tty_fd >= 0)
    }

    fn layer_bin_dir(&self) -> Option<PathBuf> {
        self.vars
            .get("X5_LAYER_DIR")
            .filter(|v| !v.is_empty())
            .map(|d| Path::new(d).join("bin"))
    }

    fn find_layer_bin(&self, name: &str) -> Option<String> {
        if name.contains('/') {
            return None;
        }
        let dir = self.layer_bin_dir()?;
        let p = dir.join(name);
        let meta = fs::metadata(&p).ok()?;
        if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
            Some(p.to_string_lossy().into_owned())
        } else {
            None
        }
    }

    fn is_layer_bin_path(&self, path: &str) -> bool {
        let dir = match self.layer_bin_dir() {
            Some(d) => d,
            None => return false,
        };
        let p = Path::new(path);
        let canon_dir = fs::canonicalize(&dir).unwrap_or(dir);
        let canon_path = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        canon_path.starts_with(&canon_dir)
    }

    fn wrap_layer_script(&self, path: &str, cmd_args: &[String]) -> (String, Vec<String>) {
        let mut magic = [0u8; 4];
        let is_elf = fs::File::open(path)
            .and_then(|mut f| {
                use std::io::Read;
                f.read_exact(&mut magic).map(|_| magic == *b"\x7fELF")
            })
            .unwrap_or(false);
        if is_elf {
            let mut argv = vec![path.to_string()];
            argv.extend(cmd_args.iter().cloned());
            return (path.to_string(), argv);
        }
        let interp = if Path::new("/system/bin/sh").exists() {
            "/system/bin/sh"
        } else {
            "/bin/sh"
        };
        let mut argv = vec![interp.to_string(), path.to_string()];
        argv.extend(cmd_args.iter().cloned());
        (interp.to_string(), argv)
    }

    pub fn layer_dir(&self) -> Option<String> {
        self.vars
            .get("X5_LAYER_DIR")
            .filter(|v| !v.is_empty())
            .cloned()
    }

    pub fn reload_layer_rc(&mut self) -> bool {
        let dir = match self.layer_dir() {
            Some(d) => d,
            None => return false,
        };
        let rc = Path::new(&dir).join("shell").join("rc.sh");
        let meta = match fs::metadata(&rc) {
            Ok(m) => m,
            Err(_) => return false,
        };
        let sig = format!("{:?}:{}", meta.modified().ok(), meta.len());
        if self.rc_sig.as_deref() == Some(sig.as_str()) {
            return false;
        }
        self.rc_sig = Some(sig);
        let src = match fs::read_to_string(&rc) {
            Ok(s) => s,
            Err(e) => {
                write_fd(2, &format!("x5sh: layer rc: {}\n", e));
                return false;
            }
        };
        let saved_pos = self.positional.clone();
        let saved_name = self.script_name.clone();
        self.script_name = rc.to_string_lossy().into_owned();
        let _ = self.run_source(&src);
        self.positional = saved_pos;
        self.script_name = saved_name;
        true
    }

    fn find_in_path(&self, name: &str) -> Option<String> {
        let path = self.vars.get("PATH").cloned().unwrap_or_default();
        for dir in path.split(':') {
            if dir.is_empty() {
                continue;
            }
            let p = Path::new(dir).join(name);
            if let Ok(meta) = fs::metadata(&p) {
                if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
                    return Some(p.to_string_lossy().into_owned());
                }
            }
        }
        None
    }

    fn build_env(&self, extra: &[(String, String)]) -> Vec<String> {
        let mut map: HashMap<String, String> = HashMap::new();
        for k in &self.exported {
            if let Some(v) = self.vars.get(k) {
                map.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in extra {
            map.insert(k.clone(), v.clone());
        }
        let mut pairs: Vec<String> = map.into_iter().map(|(k, v)| format!("{}={}", k, v)).collect();
        pairs.sort();
        pairs
    }

    fn spawn_external(
        &mut self,
        display_name: &str,
        path: &str,
        argv: &[String],
        env: &[String],
        reds: &[ERedirect],
        foreground: bool,
    ) -> i32 {
        reset_sigpipe_if_needed();
        let path_c = match CString::new(path) {
            Ok(c) => c,
            Err(_) => return 1,
        };
        let argv_c: Vec<CString> = argv
            .iter()
            .filter_map(|a| CString::new(a.as_str()).ok())
            .collect();
        let env_c: Vec<CString> = env
            .iter()
            .filter_map(|a| CString::new(a.as_str()).ok())
            .collect();
        let mut argv_ptrs: Vec<*const libc::c_char> =
            argv_c.iter().map(|c| c.as_ptr()).collect();
        argv_ptrs.push(std::ptr::null());
        let mut env_ptrs: Vec<*const libc::c_char> =
            env_c.iter().map(|c| c.as_ptr()).collect();
        env_ptrs.push(std::ptr::null());
        let job_control = foreground && self.interactive && self.tty_fd >= 0;

        let pid = unsafe { libc::fork() };
        if pid < 0 {
            write_fd(2, &format!("x5sh: fork: {}\n", last_err()));
            return 1;
        }
        if pid == 0 {
            unsafe {
                reset_signals_for_child();
                if job_control {
                    // Only put ourselves in a new process group. The parent
                    // makes that group the terminal foreground group; calling
                    // tcsetpgrp(0, ...) here races with the parent and can
                    // stop the child with SIGTTOU because it is still in the
                    // background group at that instant.
                    libc::setpgid(0, 0);
                }
            }
            if let Err(e) = apply_redirects(reds) {
                write_fd(2, &format!("x5sh: {}\n", e));
                unsafe { libc::_exit(1) };
            }
            unsafe {
                libc::execve(path_c.as_ptr(), argv_ptrs.as_ptr(), env_ptrs.as_ptr());
            }
            let e = io::Error::last_os_error();
            let code = match e.raw_os_error() {
                Some(libc::EACCES) | Some(libc::ENOEXEC) => 126,
                _ => 127,
            };
            write_fd(2, &format!("x5sh: {}: {}\n", display_name, e));
            unsafe { libc::_exit(code) };
        }
        if job_control {
            unsafe {
                libc::setpgid(pid, pid);
                libc::tcsetpgrp(self.tty_fd, pid);
            }
        }
        let (st, stopped) = self.wait_pid(pid);
        if job_control {
            unsafe {
                libc::tcsetpgrp(self.tty_fd, self.shell_pgid);
            }
        }
        if stopped {
            self.add_job(pid, vec![pid], JobState::Stopped, 0);
            write_fd(1, "\n[1]+ Stopped\n");
            return 128 + libc::SIGTSTP;
        }
        st
    }

    // ------------------------- command substitution -------------------------

    fn run_command_subst(&mut self, command: &str) -> String {
        let parsed = match parse(command) {
            Ok(c) => c,
            Err(ParseError::Incomplete) => {
                write_fd(2, "x5sh: syntax error: incomplete command\n");
                return String::new();
            }
            Err(ParseError::Syntax(msg)) => {
                write_fd(2, &format!("x5sh: syntax error: {}\n", msg));
                return String::new();
            }
        };
        let mut fds = [-1i32; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return String::new();
        }
        let pid = unsafe { libc::fork() };
        if pid < 0 {
            unsafe {
                libc::close(fds[0]);
                libc::close(fds[1]);
            }
            return String::new();
        }
        if pid == 0 {
            unsafe {
                reset_signals_for_child();
                libc::close(fds[0]);
                libc::dup2(fds[1], 1);
                if fds[1] != 1 {
                    libc::close(fds[1]);
                }
            }
            self.interactive = false;
            self.tty_fd = -1;
            let st = self.exec_command(&parsed);
            let code = self.exited.unwrap_or(st);
            unsafe { libc::_exit(code & 0xff) };
        }
        unsafe {
            libc::close(fds[1]);
        }
        let mut bytes: Vec<u8> = Vec::new();
        let mut buf = [0u8; 1024];
        loop {
            let n = unsafe {
                libc::read(
                    fds[0],
                    buf.as_mut_ptr() as *mut libc::c_void,
                    buf.len(),
                )
            };
            if n > 0 {
                bytes.extend_from_slice(&buf[..n as usize]);
            } else if n == 0 {
                break;
            } else {
                let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    continue;
                }
                break;
            }
        }
        unsafe {
            libc::close(fds[0]);
        }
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
        String::from_utf8_lossy(&bytes).into_owned()
    }

    // ------------------------- built-ins -------------------------

    fn run_builtin(&mut self, name: &str, args: &[String]) -> i32 {
        match name {
            ":" => 0,
            "true" => 0,
            "false" => 1,
            "echo" => {
                let mut newline = true;
                let mut start = 0;
                if args.first().map(|s| s.as_str()) == Some("-n") {
                    newline = false;
                    start = 1;
                }
                let mut out = args[start..].join(" ");
                if newline {
                    out.push('\n');
                }
                write_fd(1, &out);
                0
            }
            "pwd" => match std::env::current_dir() {
                Ok(p) => {
                    write_fd(1, &format!("{}\n", p.display()));
                    0
                }
                Err(e) => {
                    write_fd(2, &format!("pwd: {}\n", e));
                    1
                }
            },
            "cd" => self.builtin_cd(args),
            "export" => self.builtin_export(args),
            "unset" => {
                for a in args {
                    self.vars.remove(a);
                    self.exported.remove(a);
                }
                0
            }
            "exit" => {
                let code = match args.first() {
                    Some(s) => s.parse::<i32>().unwrap_or(0) & 0xff,
                    None => self.last_status & 0xff,
                };
                self.exited = Some(code);
                code
            }
            "test" => self.builtin_test(args, false),
            "[" => self.builtin_test(args, true),
            "." | "source" => self.builtin_dot(args),
            "set" => self.builtin_set(args),
            "shift" => {
                let n = args
                    .first()
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(1);
                if n > self.positional.len() {
                    write_fd(2, "shift: can't shift that many\n");
                    1
                } else {
                    self.positional.drain(0..n);
                    0
                }
            }
            "read" => self.builtin_read(args),
            "jobs" => self.builtin_jobs(),
            "fg" => self.builtin_fg(args),
            "bg" => self.builtin_bg(args),
            "wait" => self.builtin_wait(args),
            "x5" => self.builtin_x5(args),
            "alias" => self.builtin_alias(args),
            "unalias" => self.builtin_unalias(args),
            "layer" => self.builtin_layer(args),
            "type" => {
                for a in args {
                    if is_builtin(a) {
                        write_fd(1, &format!("{} is a shell builtin\n", a));
                    } else if CORE_APPLETS.contains(&a.as_str()) {
                        write_fd(1, &format!("{} is an X5 core command\n", a));
                    } else if let Some(p) = self.find_in_path(a) {
                        write_fd(1, &format!("{} is {}\n", a, p));
                    } else {
                        write_fd(1, &format!("{}: not found\n", a));
                        return 127;
                    }
                }
                0
            }
            _ => 127,
        }
    }

    fn send_control(&mut self, args: &[String]) -> i32 {
        use std::io::{Read, Write};
        let port = match self
            .vars
            .get("X5_CTL_PORT")
            .and_then(|p| p.parse::<u16>().ok())
        {
            Some(p) if p > 0 => p,
            _ => {
                write_fd(2, "x5: pane control channel is not available\n");
                return 1;
            }
        };
        let token = self
            .vars
            .get("X5_CTL_TOKEN")
            .cloned()
            .unwrap_or_default();
        let mut stream = match std::net::TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => s,
            Err(e) => {
                write_fd(2, &format!("x5: connect: {}\n", e));
                return 1;
            }
        };
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(4)));
        let _ = stream.set_write_timeout(Some(std::time::Duration::from_secs(4)));
        let msg = format!("{}\t{}\n", token, args.join(" "));
        if let Err(e) = stream.write_all(msg.as_bytes()) {
            write_fd(2, &format!("x5: write: {}\n", e));
            return 1;
        }
        let _ = stream.flush();
        let mut buf: Vec<u8> = Vec::new();
        let mut tmp = [0u8; 1024];
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&tmp[..n]);
                    if buf.contains(&b'\n') {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let line = String::from_utf8_lossy(&buf);
        let line = line.trim_end_matches(|c| c == '\r' || c == '\n');
        if let Some(rest) = line.strip_prefix("ok:") {
            let text = rest.trim();
            if !text.is_empty() {
                write_fd(1, &format!("{}\n", text));
            }
            0
        } else {
            let text = line.strip_prefix("err:").unwrap_or(line).trim();
            write_fd(2, &format!("{}\n", if text.is_empty() { "x5: no response" } else { text }));
            1
        }
    }

    fn builtin_x5(&mut self, args: &[String]) -> i32 {
        if args.is_empty() {
            write_fd(2, "x5: usage: x5 <command> [args...]  (e.g. x5 split right, x5 open browser, x5 layer reload)\n");
            return 2;
        }
        self.send_control(args)
    }

    fn builtin_alias(&mut self, args: &[String]) -> i32 {
        if args.is_empty() {
            let mut names: Vec<&String> = self.aliases.keys().collect();
            names.sort();
            for name in names {
                if let Some(v) = self.aliases.get(name) {
                    write_fd(1, &format!("{}='{}'\n", name, v));
                }
            }
            return 0;
        }
        let mut status = 0;
        for a in args {
            if let Some(eq) = a.find('=') {
                let name = &a[..eq];
                let val = &a[eq + 1..];
                if name.is_empty() || name.contains('/') {
                    write_fd(2, &format!("alias: invalid name: {}\n", name));
                    status = 1;
                } else {
                    self.aliases.insert(name.to_string(), val.to_string());
                }
            } else if let Some(v) = self.aliases.get(a) {
                write_fd(1, &format!("{}='{}'\n", a, v));
            } else {
                write_fd(2, &format!("alias: {}: not found\n", a));
                status = 1;
            }
        }
        status
    }

    fn builtin_unalias(&mut self, args: &[String]) -> i32 {
        if args.is_empty() {
            write_fd(2, "unalias: usage: unalias name ... | -a\n");
            return 2;
        }
        let mut status = 0;
        for a in args {
            if a == "-a" {
                self.aliases.clear();
            } else if self.aliases.remove(a).is_none() {
                write_fd(2, &format!("unalias: {}: not found\n", a));
                status = 1;
            }
        }
        status
    }

    fn builtin_layer(&mut self, args: &[String]) -> i32 {
        let dir = match self.layer_dir() {
            Some(d) => d,
            None => {
                write_fd(2, "layer: X5_LAYER_DIR is not set\n");
                return 1;
            }
        };
        let sub = args
            .first()
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "status".to_string());
        let rest = if args.len() > 1 { &args[1..] } else { &[] };
        match sub.as_str() {
            "reload" => {
                let mut words = vec!["layer".to_string(), "reload".to_string()];
                words.extend(rest.iter().cloned());
                let st = self.send_control(&words);
                self.rc_sig = None;
                let rc_loaded = self.reload_layer_rc();
                if rc_loaded {
                    write_fd(1, "layer: shell rc reloaded\n");
                } else if st == 0 {
                    write_fd(1, "layer: shell rc unchanged or missing\n");
                }
                st
            }
            "edit" | "path" | "dir" => {
                let rel = rest.join(" ");
                if rel.trim().is_empty() {
                    write_fd(1, &format!("{}\n", dir));
                    return 0;
                }
                let p = Path::new(&dir);
                let target = Path::new(&rel);
                if target.is_absolute()
                    || target
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    write_fd(2, "layer: path escapes editable layer; base is locked\n");
                    return 1;
                }
                write_fd(1, &format!("{}\n", p.join(target).display()));
                0
            }
            "status" | "list" | "base" | "verify" | "help" => {
                if sub == "help" {
                    write_fd(
                        1,
                        "layer [status|reload|edit REL|path|list|base|verify]\n",
                    );
                    return 0;
                }
                let mut words = vec!["layer".to_string(), sub.clone()];
                words.extend(rest.iter().cloned());
                self.send_control(&words)
            }
            _ => {
                write_fd(2, &format!("layer: unknown command: {}\n", sub));
                2
            }
        }
    }

    fn builtin_cd(&mut self, args: &[String]) -> i32 {
        let target = match args.first() {
            None => self.vars.get("HOME").cloned().unwrap_or_else(|| "/".to_string()),
            Some(d) if d == "-" => match self.vars.get("OLDPWD").cloned() {
                Some(p) => p,
                None => {
                    write_fd(2, "cd: OLDPWD not set\n");
                    return 1;
                }
            },
            Some(d) => d.clone(),
        };
        let old = std::env::current_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Err(e) = std::env::set_current_dir(&target) {
            write_fd(2, &format!("cd: {}: {}\n", target, e));
            return 1;
        }
        let new = std::env::current_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|_| target.clone());
        self.vars.insert("OLDPWD".to_string(), old);
        self.vars.insert("PWD".to_string(), new.clone());
        self.exported.insert("PWD".to_string());
        self.exported.insert("OLDPWD".to_string());
        if args.first().map(|s| s.as_str()) == Some("-") {
            write_fd(1, &format!("{}\n", new));
        }
        0
    }

    fn builtin_export(&mut self, args: &[String]) -> i32 {
        if args.is_empty() || args[0] == "-p" {
            let mut names: Vec<&String> = self.exported.iter().collect();
            names.sort();
            for k in names {
                if let Some(v) = self.vars.get(k) {
                    write_fd(1, &format!("export {}='{}'\n", k, v.replace('\'', "'\\''")));
                }
            }
            return 0;
        }
        let mut status = 0;
        for a in args {
            if let Some(eq) = a.find('=') {
                let name = &a[..eq];
                let val = &a[eq + 1..];
                if !crate::parser::is_name(name) {
                    write_fd(2, &format!("export: '{}': not a valid identifier\n", name));
                    status = 1;
                    continue;
                }
                self.vars.insert(name.to_string(), val.to_string());
                self.exported.insert(name.to_string());
            } else {
                if !crate::parser::is_name(a) {
                    write_fd(2, &format!("export: '{}': not a valid identifier\n", a));
                    status = 1;
                    continue;
                }
                self.exported.insert(a.clone());
            }
        }
        status
    }

    fn builtin_dot(&mut self, args: &[String]) -> i32 {
        let file = match args.first() {
            Some(f) => f.clone(),
            None => {
                write_fd(2, ". : filename argument required\n");
                return 2;
            }
        };
        let src = match fs::read_to_string(&file) {
            Ok(s) => s,
            Err(e) => {
                write_fd(2, &format!(". : {}: {}\n", file, e));
                return 1;
            }
        };
        let saved_pos = self.positional.clone();
        let saved_name = self.script_name.clone();
        if args.len() > 1 {
            self.positional = args[1..].to_vec();
        }
        self.script_name = file.clone();
        let st = self.run_source(&src);
        if args.len() > 1 {
            self.positional = saved_pos;
        }
        self.script_name = saved_name;
        st
    }

    fn builtin_set(&mut self, args: &[String]) -> i32 {
        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--" => {
                    self.positional = args[i + 1..].to_vec();
                    return 0;
                }
                "-e" => self.errexit = true,
                "+e" => self.errexit = false,
                "-c" | "+c" | "-u" | "+u" | "-x" | "+x" | "-f" | "+f" => {}
                _ => {}
            }
            i += 1;
        }
        0
    }

    fn builtin_read(&mut self, args: &[String]) -> i32 {
        let name = args.first().cloned().unwrap_or_else(|| "REPLY".to_string());
        let mut bytes: Vec<u8> = Vec::new();
        let mut got_any = false;
        loop {
            let mut ch = 0u8;
            let n = unsafe {
                libc::read(0, &mut ch as *mut u8 as *mut libc::c_void, 1)
            };
            if n == 1 {
                got_any = true;
                if ch == b'\n' {
                    break;
                }
                bytes.push(ch);
            } else if n == 0 {
                break;
            } else {
                let e = io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if e == libc::EINTR {
                    if SIGINT_FLAG.load(Ordering::SeqCst) {
                        return 130;
                    }
                    continue;
                }
                break;
            }
        }
        let line = String::from_utf8_lossy(&bytes).trim_end_matches('\r').to_string();
        self.vars.insert(name, line);
        if got_any { 0 } else { 1 }
    }

    fn builtin_jobs(&mut self) -> i32 {
        self.reap_jobs();
        let jobs: Vec<Job> = self.jobs.clone();
        for j in jobs {
            let state = match j.state {
                JobState::Running => "Running".to_string(),
                JobState::Stopped => "Stopped".to_string(),
                JobState::Done => format!("Done({})", j.status),
            };
            write_fd(1, &format!("[{}] {} {}\n", j.id, state, j.pgid));
        }
        self.jobs.retain(|j| j.state != JobState::Done);
        0
    }

    fn select_job(&mut self, args: &[String]) -> Option<usize> {
        self.reap_jobs();
        let spec = args.first().map(|s| s.strip_prefix('%').unwrap_or(s));
        let idx = if let Some(s) = spec {
            if let Ok(id) = s.parse::<i32>() {
                self.jobs.iter().position(|j| j.id == id)
            } else if s == "-" {
                self.jobs.len().checked_sub(1)
            } else {
                None
            }
        } else {
            self.jobs
                .iter()
                .rposition(|j| j.state == JobState::Stopped)
                .or_else(|| self.jobs.len().checked_sub(1))
        };
        if idx.is_none() {
            write_fd(2, "x5sh: no current job\n");
        }
        idx
    }

    fn builtin_fg(&mut self, args: &[String]) -> i32 {
        let idx = match self.select_job(args) {
            Some(i) => i,
            None => return 1,
        };
        let job = self.jobs[idx].clone();
        if self.tty_fd >= 0 {
            unsafe {
                libc::tcsetpgrp(self.tty_fd, job.pgid);
            }
        }
        unsafe {
            libc::kill(-job.pgid, libc::SIGCONT);
        }
        let mut last = 0;
        let mut stopped = false;
        for pid in &job.pids {
            let (st, sp) = self.wait_pid(*pid);
            last = st;
            if sp {
                stopped = true;
            }
        }
        if self.tty_fd >= 0 {
            unsafe {
                libc::tcsetpgrp(self.tty_fd, self.shell_pgid);
            }
        }
        if stopped {
            self.jobs[idx].state = JobState::Stopped;
        } else {
            self.jobs.remove(idx);
        }
        last
    }

    fn builtin_bg(&mut self, args: &[String]) -> i32 {
        let idx = match self.select_job(args) {
            Some(i) => i,
            None => return 1,
        };
        let job = self.jobs[idx].clone();
        unsafe {
            libc::kill(-job.pgid, libc::SIGCONT);
        }
        self.jobs[idx].state = JobState::Running;
        0
    }

    fn builtin_wait(&mut self, args: &[String]) -> i32 {
        if args.is_empty() {
            self.reap_jobs();
            for j in self.jobs.clone() {
                if j.state != JobState::Done {
                    for pid in &j.pids {
                        let (st, _) = self.wait_pid(*pid);
                        self.last_status = st;
                    }
                }
            }
            self.reap_jobs();
            self.jobs.retain(|j| j.state != JobState::Done);
            return 0;
        }
        let mut status = 0;
        for a in args {
            if let Ok(pid) = a.parse::<i32>() {
                let (st, _) = self.wait_pid(pid);
                status = st;
            }
        }
        status
    }

    // ------------------------- test / [ -------------------------

    fn builtin_test(&mut self, args: &[String], bracket: bool) -> i32 {
        let mut a: Vec<String> = args.to_vec();
        if bracket {
            match a.last() {
                Some(last) if last == "]" => {
                    a.pop();
                }
                _ => {
                    write_fd(2, "[: missing ']'\n");
                    return 2;
                }
            }
        }
        let refs: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
        match eval_test_expr(&refs) {
            Ok(true) => 0,
            Ok(false) => 1,
            Err(msg) => {
                write_fd(2, &format!("test: {}\n", msg));
                2
            }
        }
    }
}

fn reset_sigpipe_if_needed() {
    // The interactive shell ignores SIGPIPE; children reset it before exec.
    let _ = Ordering::SeqCst;
}

pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

fn is_special_builtin(name: &str) -> bool {
    matches!(
        name,
        "cd" | "export" | "unset" | "exit" | "." | "source" | "set" | "shift" | ":" | "read"
    )
}

// ------------------------- redirection helpers -------------------------

#[derive(Debug, Clone)]
pub enum ERedirect {
    In { fd: i32, target: String },
    Out { fd: i32, target: String, append: bool },
    Dup { fd: i32, target: i32 },
}

fn apply_redirects(reds: &[ERedirect]) -> Result<(), String> {
    for r in reds {
        match r {
            ERedirect::In { fd, target } => {
                let c = CString::new(target.as_str()).map_err(|_| "bad path".to_string())?;
                let f = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY) };
                if f < 0 {
                    return Err(format!("{}: {}", target, last_err()));
                }
                if unsafe { libc::dup2(f, *fd) } < 0 {
                    let e = last_err();
                    unsafe {
                        libc::close(f);
                    }
                    return Err(format!("{}: {}", target, e));
                }
                if f != *fd {
                    unsafe {
                        libc::close(f);
                    }
                }
            }
            ERedirect::Out {
                fd,
                target,
                append,
            } => {
                let c = CString::new(target.as_str()).map_err(|_| "bad path".to_string())?;
                let mut flags = libc::O_WRONLY | libc::O_CREAT;
                flags |= if *append { libc::O_APPEND } else { libc::O_TRUNC };
                let f = unsafe { libc::open(c.as_ptr(), flags, 0o644) };
                if f < 0 {
                    return Err(format!("{}: {}", target, last_err()));
                }
                if unsafe { libc::dup2(f, *fd) } < 0 {
                    let e = last_err();
                    unsafe {
                        libc::close(f);
                    }
                    return Err(format!("{}: {}", target, e));
                }
                if f != *fd {
                    unsafe {
                        libc::close(f);
                    }
                }
            }
            ERedirect::Dup { fd, target } => {
                if *target < 0 {
                    unsafe {
                        libc::close(*fd);
                    }
                } else {
                    if unsafe { libc::fcntl(*target, libc::F_GETFD) } < 0 {
                        return Err(format!("{fd}: bad file descriptor"));
                    }
                    if unsafe { libc::dup2(*target, *fd) } < 0 {
                        return Err(format!("{fd}: {}", last_err()));
                    }
                }
            }
        }
    }
    Ok(())
}

fn restore_fds(saved: &[(i32, Option<i32>)]) {
    for (fd, old) in saved.iter().rev() {
        match old {
            Some(o) => unsafe {
                libc::dup2(*o, *fd);
                libc::close(*o);
            },
            None => unsafe {
                libc::close(*fd);
            },
        }
    }
}

// ------------------------- test expression evaluator -------------------------

struct TestParser<'a> {
    args: &'a [&'a str],
    pos: usize,
}

fn eval_test_expr(args: &[&str]) -> Result<bool, String> {
    if args.is_empty() {
        return Ok(false);
    }
    let mut p = TestParser { args, pos: 0 };
    let v = p.or_expr()?;
    if p.pos < p.args.len() {
        return Err(format!("unexpected argument: {}", p.args[p.pos]));
    }
    Ok(v)
}

impl<'a> TestParser<'a> {
    fn peek(&self) -> Option<&'a str> {
        self.args.get(self.pos).copied()
    }

    fn or_expr(&mut self) -> Result<bool, String> {
        let mut v = self.and_expr()?;
        while self.peek() == Some("-o") {
            self.pos += 1;
            let r = self.and_expr()?;
            v = v || r;
        }
        Ok(v)
    }

    fn and_expr(&mut self) -> Result<bool, String> {
        let mut v = self.not_expr()?;
        while self.peek() == Some("-a") {
            self.pos += 1;
            let r = self.not_expr()?;
            v = v && r;
        }
        Ok(v)
    }

    fn not_expr(&mut self) -> Result<bool, String> {
        if self.peek() == Some("!") {
            self.pos += 1;
            return Ok(!self.not_expr()?);
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<bool, String> {
        let cur = match self.peek() {
            Some(s) => s,
            None => return Err("missing argument".to_string()),
        };
        if cur == "(" {
            self.pos += 1;
            let v = self.or_expr()?;
            if self.peek() != Some(")") {
                return Err("missing ')'".to_string());
            }
            self.pos += 1;
            return Ok(v);
        }
        // Binary operators are detected by looking at the next token.
        let next = self.args.get(self.pos + 1).copied();
        if let Some(op) = next {
            let binary = matches!(
                op,
                "=" | "!=" | "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge"
            );
            if binary {
                let l = self.args[self.pos];
                let r = match self.args.get(self.pos + 2) {
                    Some(s) => *s,
                    None => return Err(format!("{}: missing argument", op)),
                };
                self.pos += 3;
                return Ok(match op {
                    "=" => l == r,
                    "!=" => l != r,
                    _ => {
                        let li = l.parse::<i64>().map_err(|_| format!("{}: integer expression expected", l))?;
                        let ri = r.parse::<i64>().map_err(|_| format!("{}: integer expression expected", r))?;
                        match op {
                            "-eq" => li == ri,
                            "-ne" => li != ri,
                            "-lt" => li < ri,
                            "-le" => li <= ri,
                            "-gt" => li > ri,
                            "-ge" => li >= ri,
                            _ => false,
                        }
                    }
                });
            }
        }
        // Unary operators.
        if cur.len() == 2 && cur.starts_with('-') {
            let arg = match self.args.get(self.pos + 1) {
                Some(s) => *s,
                None => return Err(format!("{}: missing argument", cur)),
            };
            self.pos += 2;
            let path = Path::new(arg);
            let v = match cur {
                "-e" => fs::symlink_metadata(path).is_ok(),
                "-f" => fs::metadata(path).map(|m| m.is_file()).unwrap_or(false),
                "-d" => fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false),
                "-s" => fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false),
                "-L" | "-h" => fs::symlink_metadata(path)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false),
                "-r" => unsafe { libc::access(cstr(arg).as_ptr(), libc::R_OK) == 0 },
                "-w" => unsafe { libc::access(cstr(arg).as_ptr(), libc::W_OK) == 0 },
                "-x" => unsafe { libc::access(cstr(arg).as_ptr(), libc::X_OK) == 0 },
                "-z" => arg.is_empty(),
                "-n" => !arg.is_empty(),
                _ => {
                    // Not a unary operator: treat as string (with the next token left alone).
                    self.pos -= 1; // only consumed cur
                    let s = cur;
                    self.pos += 1;
                    return Ok(!s.is_empty());
                }
            };
            return Ok(v);
        }
        // Single string.
        self.pos += 1;
        Ok(!cur.is_empty())
    }
}

fn cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new("").unwrap())
}
