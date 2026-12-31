//! X5 proot launcher (`x5linux`).
//!
//! Runs commands from the Alpine Linux userland inside the bundled proot
//! rootfs. `x5sh` dispatches `linux`/`alpine` and common Linux tools
//! (`git`, `nano`, `python3`, `apk`, ...) here.
//!
//! Modes:
//!   x5linux --shell              interactive Alpine /bin/sh
//!   x5linux --check              check that the runtime is ready
//!   x5linux -c SCRIPT [args...]  run a shell script in Alpine
//!   x5linux CMD [args...]        run a command in Alpine
//!
//! Environment (set by Kotlin ShellProcess):
//!   X5_PROOT_BIN   path to libx5proot.so
//!   X5_ROOTFS      extracted Alpine rootfs directory
//!   X5_LINUX_HOME  host directory bound to guest /root
//!   X5_HOME        app files directory (bound at the same path)
//!   X5_STORAGE     shared storage root (bound at the same path and /sdcard)
//!   X5_PROOT_TMP   writable host directory for proot temporary files
//!   TERM           forwarded to the guest

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const GUEST_PATH: &str = "/root/.x5/layer/bin:/root/.x5/bin:/root/.local/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

fn die(msg: &str) -> ! {
    let _ = writeln!(io::stderr(), "x5linux: {}", msg);
    std::process::exit(127);
}

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn wait_ready(rootfs: &Path) {
    if rootfs.join("bin/busybox").exists() {
        return;
    }
    let extracting = rootfs.join(".x5-extracting");
    let start = Instant::now();
    while extracting.exists() && start.elapsed() < Duration::from_secs(30) {
        if rootfs.join("bin/busybox").exists() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn canonical(p: &Path) -> PathBuf {
    fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn rel_under(path: &Path, base: &Path) -> Option<PathBuf> {
    let p = canonical(path);
    let b = canonical(base);
    p.strip_prefix(&b).ok().map(|r| r.to_path_buf())
}

fn guest_cwd(host_cwd: &Path, host_home: &Path, linux_home: &Path, storage: Option<&Path>) -> String {
    if !linux_home.as_os_str().is_empty() {
        if let Some(rel) = rel_under(host_cwd, linux_home) {
            let s = rel.to_string_lossy();
            if s.is_empty() {
                return "/root".to_string();
            }
            return format!("/root/{}", s);
        }
    }
    // Android aliases app files as both /data/user/0/... and /data/data/...;
    // compare canonical paths but return the path we bind into the guest.
    if let Some(rel) = rel_under(host_cwd, host_home) {
        return host_home.join(rel).to_string_lossy().into_owned();
    }
    if let Some(storage) = storage {
        if let Some(rel) = rel_under(host_cwd, storage) {
            return storage.join(rel).to_string_lossy().into_owned();
        }
    }
    if host_cwd == Path::new("/") {
        return "/root".to_string();
    }
    "/root".to_string()
}

fn build_command(args: &[String]) -> Command {
    let proot = env_path("X5_PROOT_BIN").unwrap_or_else(|| die("X5_PROOT_BIN is not set"));
    if !proot.exists() {
        die(&format!("proot binary missing: {}", proot.display()));
    }
    let rootfs = env_path("X5_ROOTFS").unwrap_or_else(|| die("X5_ROOTFS is not set"));
    wait_ready(&rootfs);
    if !rootfs.join("bin/busybox").exists() {
        die(&format!(
            "Alpine tools runtime is not ready ({})",
            rootfs.display()
        ));
    }
    let host_home = env_path("X5_HOME").unwrap_or_else(|| env::current_dir().unwrap_or_default());
    let linux_home = env_path("X5_LINUX_HOME").unwrap_or_default();
    let storage = env_path("X5_STORAGE").filter(|p| p.is_dir());
    let cwd = env::current_dir().unwrap_or_else(|_| host_home.clone());
    let guest_cwd = guest_cwd(&cwd, &host_home, &linux_home, storage.as_deref());

    let mut cmd = Command::new(&proot);
    if let Some(dir) = proot.parent() {
        let mut libpath = dir.to_path_buf();
        if let Ok(existing) = env::var("LD_LIBRARY_PATH") {
            if !existing.is_empty() {
                libpath.push(existing);
            }
        }
        cmd.env("LD_LIBRARY_PATH", libpath);
    }
    if let Some(tmp) = env_path("X5_PROOT_TMP") {
        let _ = fs::create_dir_all(&tmp);
        cmd.env("PROOT_TMP_DIR", tmp);
    }
    if let Some(loader) = env_path("X5_PROOT_LOADER") {
        cmd.env("PROOT_LOADER", loader);
    }
    // Fake root inside the guest so package tools and file permissions work.
    // link2symlink emulates hard links (Android SELinux blocks real link()).
    cmd.arg("-0");
    cmd.arg("-l");
    let l2s = rootfs.join(".l2s");
    let _ = fs::create_dir_all(&l2s);
    cmd.env("PROOT_L2S_DIR", &l2s);
    cmd.arg("-r").arg(&rootfs);
    cmd.arg("-w").arg(&guest_cwd);

    for bind in ["/dev", "/proc", "/sys"] {
        if Path::new(bind).exists() {
            cmd.arg("-b").arg(bind);
        }
    }
    if host_home.exists() {
        cmd.arg("-b").arg(&host_home);
    }
    if linux_home.exists() {
        cmd.arg("-b").arg(format!("{}:/root", linux_home.display()));
    }
    if let Some(storage) = &storage {
        cmd.arg("-b").arg(storage);
        cmd.arg("-b").arg(format!("{}:/sdcard", storage.display()));
    }

    let term = env::var("TERM").unwrap_or_else(|_| "xterm-256color".to_string());
    let harness = env::var("X5_HARNESS").unwrap_or_default();
    cmd.arg("/usr/bin/env")
        .arg("-i")
        .arg("HOME=/root")
        .arg("USER=root")
        .arg("LOGNAME=root")
        .arg(format!("PATH={}", GUEST_PATH))
        .arg(format!("TERM={}", term))
        .arg("LANG=C.UTF-8")
        .arg("SHELL=/bin/sh")
        .arg("X5_AGENT_HOME=/root/.x5/agents")
        .arg("X5_HARNESS_HOME=/root/.x5/harnesses")
        .arg("X5_LAYER_DIR=/root/.x5/layer")
        .arg("X5_BASE_LOCKED=1")
        .arg("XDG_CONFIG_HOME=/root/.config")
        .arg("XDG_CACHE_HOME=/root/.cache")
        .arg("XDG_DATA_HOME=/root/.local/share")
        .arg("XDG_STATE_HOME=/root/.local/state")
        .arg(format!("X5_HARNESS={}", harness));
    if !linux_home.as_os_str().is_empty()
        && linux_home.join(".x5/layer/shell/guest-rc.sh").is_file()
    {
        cmd.arg("ENV=/root/.x5/layer/shell/guest-rc.sh");
    }

    if args.is_empty() || args[0] == "--shell" {
        cmd.arg("/bin/sh");
    } else if args[0] == "-c" {
        cmd.arg("/bin/sh").arg("-c");
        if args.len() < 2 {
            die("usage: linux -c SCRIPT [args...]");
        }
        cmd.arg(&args[1]);
        if args.len() > 2 {
            cmd.arg("x5");
            for a in &args[2..] {
                cmd.arg(a);
            }
        }
    } else {
        for a in args {
            cmd.arg(a);
        }
    }
    cmd
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--check") {
        let rootfs = env_path("X5_ROOTFS").unwrap_or_else(|| die("X5_ROOTFS is not set"));
        wait_ready(&rootfs);
        if rootfs.join("bin/busybox").exists() {
            println!("alpine runtime ready: {}", rootfs.display());
            return;
        }
        die(&format!("Alpine tools runtime is not ready ({})", rootfs.display()));
    }
    let mut cmd = build_command(&args);
    let err = cmd.exec();
    die(&format!("cannot run proot: {}", err));
}
