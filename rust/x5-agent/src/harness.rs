//! Optional AI harness registry, wrappers, installer/preflight helpers.
//!
//! The base APK/rootfs never bundles harness binaries. Everything installed
//! here lives under linux-home/.x5/harnesses (guest `/root/.x5/harnesses`) and
//! can be removed without touching the rest of X5.

use crate::task::{arr_field, str_field};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const GLIBC_VERSION: &str = "2.44";
const GLIBC_APK_URL: &str =
    "https://github.com/Jobians/alpine-glibc/releases/download/v2.44/glibc-2.44-r0-aarch64.apk";
const GLIBC_APK_SHA: &str =
    "fb4186dc80c50f3e721aff402e1e50fb190d86f21c7a500634142ada7f612f60";
const FREEBUFF_PINNED: &str = "0.2.39";
const FREEBUFF_SHA: &str =
    "812dd8bf7d75dedea5b663e60addc8a816320be9da085e106e0a27228a8bf61c";
const OPENCODE_PINNED: &str = "1.19.6";

#[derive(Clone, Debug)]
pub struct HarnessInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub pinned: String,
    pub config_guest: String,
    pub config_rel: String,
    pub env_defs: Vec<(String, String)>,
    pub notes: String,
    #[allow(dead_code)]
    pub builtin: bool,
    pub binary_rel: String,
    pub legacy_rel: String,
}

fn opencode_sha(ver: &str) -> Option<&'static str> {
    match ver {
        "1.19.6" => Some("45407388777dfc1894591c9727c169f202ad92c75757038950630a0fbb12ca97"),
        // Tested/sizeable newer standalone musl release (hash recorded in Phase 8).
        "2.6.7" => Some("5395ecbc685f6ead39d783c8fbb9cbdd0fbbd09b6435283e1ca7cb15f96074cc"),
        _ => None,
    }
}

fn valid_version(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 40
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
}

fn valid_sha(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn builtin_harnesses() -> Vec<HarnessInfo> {
    vec![
        HarnessInfo {
            id: "opencode".into(),
            name: "OpenCode".into(),
            kind: "musl".into(),
            pinned: OPENCODE_PINNED.into(),
            config_guest: "/root/.config/opencode".into(),
            config_rel: ".config/opencode".into(),
            env_defs: vec![(
                "OPENCODE_CONFIG_DIR".into(),
                "/root/.config/opencode".into(),
            )],
            notes: "Standalone musl binary; no Node/npm needed. Install/update on demand.".into(),
            builtin: true,
            binary_rel: ".x5/harnesses/opencode/bin/opencode".into(),
            legacy_rel: ".local/bin/opencode".into(),
        },
        HarnessInfo {
            id: "freebuff".into(),
            name: "Freebuff".into(),
            kind: "glibc".into(),
            pinned: FREEBUFF_PINNED.into(),
            config_guest: "/root/.config/manicode".into(),
            config_rel: ".config/manicode".into(),
            env_defs: vec![(
                "FREEBUFF_CONFIG_DIR".into(),
                "/root/.config/manicode".into(),
            )],
            notes: "Optional glibc Bun harness using a private glibc loader under its harness dir (not gcompat).".into(),
            builtin: true,
            binary_rel: ".x5/harnesses/freebuff/bin/freebuff".into(),
            legacy_rel: String::new(),
        },
        HarnessInfo {
            id: "luna".into(),
            name: "Luna".into(),
            kind: "native".into(),
            pinned: String::new(),
            config_guest: "/root/.config/luna".into(),
            config_rel: ".config/luna".into(),
            env_defs: vec![("LUNA_CONFIG_DIR".into(), "/root/.config/luna".into())],
            notes: "Luna-ready adapter: place binary at /root/.x5/harnesses/luna/bin/luna or a harness.json manifest.".into(),
            builtin: true,
            binary_rel: ".x5/harnesses/luna/bin/luna".into(),
            legacy_rel: String::new(),
        },
    ]
}

fn custom_harnesses(linux_home: &Path) -> Vec<HarnessInfo> {
    let dir = linux_home.join(".x5/harnesses");
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return out;
    };
    for ent in entries.flatten() {
        let hdir = ent.path();
        if !hdir.is_dir() {
            continue;
        }
        let manifest = hdir.join("harness.json");
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        let dir_name = ent.file_name().to_string_lossy().into_owned();
        let mut id = str_field(&text, "id");
        if id.is_empty() {
            id = dir_name.clone();
        }
        if builtin_harnesses().iter().any(|h| h.id == id) {
            continue;
        }
        let name = {
            let n = str_field(&text, "name");
            if n.is_empty() {
                id.clone()
            } else {
                n
            }
        };
        let binary = {
            let b = str_field(&text, "binary");
            if b.is_empty() {
                format!("bin/{}", id)
            } else {
                b
            }
        };
        let config_rel = {
            let c = str_field(&text, "config_dir");
            if c.is_empty() {
                format!(".config/{}", id)
            } else {
                c.trim_start_matches('/').trim_start_matches("root/").to_string()
            }
        };
        let env_defs = arr_field(&text, "env_defs")
            .into_iter()
            .filter_map(|e| {
                e.split_once('=')
                    .map(|(k, v)| (k.to_string(), v.to_string()))
            })
            .collect();
        out.push(HarnessInfo {
            id,
            name,
            kind: {
                let k = str_field(&text, "kind");
                if k.is_empty() {
                    "custom".into()
                } else {
                    k
                }
            },
            pinned: str_field(&text, "version"),
            config_guest: format!("/root/{}", config_rel),
            config_rel,
            env_defs,
            notes: str_field(&text, "notes"),
            builtin: false,
            binary_rel: format!(".x5/harnesses/{}/{}", dir_name, binary),
            legacy_rel: String::new(),
        });
    }
    out
}

pub fn all_harnesses(linux_home: &Path) -> Vec<HarnessInfo> {
    let mut all = builtin_harnesses();
    for h in custom_harnesses(linux_home) {
        if !all.iter().any(|x| x.id == h.id) {
            all.push(h);
        }
    }
    all
}

pub fn find_harness(linux_home: &Path, id: &str) -> Option<HarnessInfo> {
    all_harnesses(linux_home).into_iter().find(|h| h.id == id)
}

fn detect_version(linux_home: &Path, h: &HarnessInfo) -> Option<String> {
    let bin = linux_home.join(&h.binary_rel);
    if bin.is_file() {
        let marker = linux_home
            .join(".x5/harnesses")
            .join(&h.id)
            .join("version");
        if let Ok(v) = fs::read_to_string(&marker) {
            let v = v.trim();
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
        return Some("installed".into());
    }
    if !h.legacy_rel.is_empty() && linux_home.join(&h.legacy_rel).is_file() {
        return Some("legacy".into());
    }
    if h.id == "opencode" {
        // Previous Phase 6 installs live inside the Alpine rootfs, not
        // linux-home; keep working with them until the user reinstalls.
        if let Some(rootfs) = env::var_os("X5_ROOTFS") {
            if Path::new(&rootfs).join("usr/local/bin/opencode").is_file() {
                return Some("legacy".into());
            }
        }
    }
    None
}

pub fn ensure_layout(linux_home: &Path) {
    for rel in [
        ".x5/agents",
        ".x5/agents/logs",
        ".x5/agents/tmp",
        ".x5/agents/cache",
        ".x5/harnesses",
        ".x5/bin",
        ".config/opencode",
        ".config/manicode",
        ".config/luna",
        ".cache",
        ".local/share",
        ".local/state",
    ] {
        let _ = fs::create_dir_all(linux_home.join(rel));
    }
    write_wrapper(
        linux_home,
        "opencode",
        "#!/bin/sh\n\
# X5 agent wrapper v1: opencode\n\
export OPENCODE_CONFIG_DIR=\"${OPENCODE_CONFIG_DIR:-/root/.config/opencode}\"\n\
BIN=/root/.x5/harnesses/opencode/bin/opencode\n\
if [ ! -x \"$BIN\" ]; then\n\
  for L in /root/.local/bin/opencode /usr/local/bin/opencode; do\n\
    if [ -x \"$L\" ]; then BIN=\"$L\"; break; fi\n\
  done\n\
fi\n\
if [ ! -x \"$BIN\" ]; then\n\
  echo \"x5: opencode harness not installed (run: x5agent harness install opencode)\" >&2\n\
  exit 127\n\
fi\n\
exec \"$BIN\" \"$@\"\n",
    );
    write_wrapper(
        linux_home,
        "freebuff",
        "#!/bin/sh\n\
# X5 agent wrapper v1: freebuff\n\
export FREEBUFF_CONFIG_DIR=\"${FREEBUFF_CONFIG_DIR:-/root/.config/manicode}\"\n\
H=/root/.x5/harnesses/freebuff\n\
if [ ! -x \"$H/glibc/ld-linux-aarch64.so.1\" ] || [ ! -x \"$H/bin/freebuff\" ]; then\n\
  echo \"x5: freebuff harness not installed (run: x5agent harness install freebuff)\" >&2\n\
  exit 127\n\
fi\n\
exec \"$H/glibc/ld-linux-aarch64.so.1\" --library-path \"$H/glibc\" \"$H/bin/freebuff\" \"$@\"\n",
    );
    write_wrapper(
        linux_home,
        "luna",
        "#!/bin/sh\n\
# X5 agent wrapper v1: luna\n\
export LUNA_CONFIG_DIR=\"${LUNA_CONFIG_DIR:-/root/.config/luna}\"\n\
BIN=/root/.x5/harnesses/luna/bin/luna\n\
if [ -x \"$BIN\" ]; then exec \"$BIN\" \"$@\"; fi\n\
echo \"x5: luna harness is ready for integration; place binary at /root/.x5/harnesses/luna/bin/luna\" >&2\n\
exit 127\n",
    );
    // Custom manifest wrappers (Luna or any future harness manifest).
    for h in custom_harnesses(linux_home) {
        let wrapper = {
            let manifest = linux_home
                .join(".x5/harnesses")
                .join(&h.id)
                .join("harness.json");
            let text = fs::read_to_string(manifest).unwrap_or_default();
            let w = str_field(&text, "wrapper");
            if w.is_empty() {
                h.id.clone()
            } else {
                w
            }
        };
        if wrapper.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            let mut script = format!(
                "#!/bin/sh\n# X5 agent wrapper v1: {}\n",
                h.id
            );
            for (k, v) in &h.env_defs {
                if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    script.push_str(&format!("export {}=\"${{{}:-{}}}\"\n", k, k, v));
                }
            }
            script.push_str(&format!(
                "BIN=/root/{}\nif [ ! -x \"$BIN\" ]; then echo \"x5: {} harness not installed\" >&2; exit 127; fi\nexec \"$BIN\" \"$@\"\n",
                h.binary_rel.trim_start_matches('/'),
                h.id
            ));
            write_wrapper(linux_home, &wrapper, &script);
        }
    }
}

fn write_wrapper(linux_home: &Path, name: &str, content: &str) {
    let path = linux_home.join(".x5/bin").join(name);
    if let Ok(old) = fs::read_to_string(&path) {
        if !old.is_empty() && !old.contains("# X5 agent wrapper") {
            // Respect a user-edited wrapper.
            return;
        }
    }
    let _ = fs::create_dir_all(path.parent().unwrap_or(linux_home));
    if fs::write(&path, content.as_bytes()).is_ok() {
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o755));
    }
}

pub fn print_env(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    if let Some(id) = args.first() {
        let h = find_harness(linux_home, id)
            .ok_or_else(|| format!("unknown harness: {}", id))?;
        println!("X5_HARNESS={}", h.id);
        println!("X5_HARNESS_HOME=/root/.x5/harnesses/{}", h.id);
        for (k, v) in &h.env_defs {
            println!("{}={}", k, v);
        }
        println!("# config dir: {} (host linux-home/{})", h.config_guest, h.config_rel);
        println!("# PATH includes /root/.x5/bin and /root/.local/bin in the Alpine guest");
        return Ok(0);
    }
    println!("X5_AGENT_HOME={}", linux_home.join(".x5/agents").display());
    println!("X5_HARNESS_HOME={}", linux_home.join(".x5/harnesses").display());
    println!("X5_AGENT_BIN_WRAPPERS={}", linux_home.join(".x5/bin").display());
    println!("X5_AGENT_SOFT_MB={}", default_soft_mb());
    println!("X5_AGENT_HARD_MB={}", default_hard_mb());
    println!("# guest: PATH includes /root/.x5/bin:/root/.local/bin; config under /root/.config/<harness>");
    Ok(0)
}

pub fn default_soft_mb() -> u64 {
    if let Some(v) = env::var("X5_AGENT_SOFT_MB").ok().and_then(|s| s.parse().ok()) {
        return v;
    }
    let (s, _) = default_limits();
    s
}

pub fn default_hard_mb() -> u64 {
    if let Some(v) = env::var("X5_AGENT_HARD_MB").ok().and_then(|s| s.parse().ok()) {
        return v;
    }
    let (_, h) = default_limits();
    h
}

pub fn default_limits() -> (u64, u64) {
    // Per-agent soft/hard RSS limits (MB) tuned in Phase 8 after measuring
    // real harnesses (TB330FU, Phase 8): OpenCode --version 77-133 MB;
    // headless `opencode run` 557-564 MB; Freebuff --version 107 MB,
    // `freebuff doctor` 155 MB; interactive OpenCode TUI 724 MB after a
    // reply (up to ~1.86 GB in the Phase 6 run). Overridable with
    // --soft/--hard or X5_AGENT_SOFT_MB / X5_AGENT_HARD_MB.
    let ram = crate::monitor::total_ram_mb();
    match ram {
        0..=2048 => (200, 256),
        2049..=3072 => (320, 384),
        3073..=4096 => (400, 512),
        4097..=6144 => (768, 1024),
        _ => (1536, 2304),
    }
}

pub fn max_agents() -> usize {
    if let Some(v) = env::var("X5_AGENT_MAX").ok().and_then(|s| s.parse().ok()) {
        return v;
    }
    match crate::monitor::total_ram_mb() {
        0..=2048 => 2,
        2049..=3072 => 3,
        _ => 4,
    }
}

pub fn print_list(linux_home: &Path) -> Result<i32, String> {
    ensure_layout(linux_home);
    println!(
        "{:<10} {:<18} {:<12} {:<10} {:<28} {}",
        "HARNESS", "STATUS", "VERSION", "KIND", "CONFIG (/root)", "NOTES"
    );
    for h in all_harnesses(linux_home) {
        let ver = detect_version(linux_home, &h);
        let status = if ver.is_some() { "installed" } else if h.id == "luna" { "planned/stub" } else { "not installed" };
        let shown = ver.unwrap_or_else(|| {
            if h.pinned.is_empty() {
                "-".into()
            } else {
                format!("pin {}", h.pinned)
            }
        });
        println!(
            "{:<10} {:<18} {:<12} {:<10} {:<28} {}",
            h.id,
            status,
            shown,
            h.kind,
            h.config_guest,
            h.notes
        );
    }
    println!("\nInstall/update on demand: x5agent harness install <name> | update <name> | uninstall <name>");
    println!("Config comes from linux-home/.config; no credentials are bundled.");
    Ok(0)
}

pub fn print_info(linux_home: &Path, id: &str) -> Result<i32, String> {
    let h = find_harness(linux_home, id)
        .ok_or_else(|| format!("unknown harness: {}", id))?;
    let ver = detect_version(linux_home, &h);
    println!("id: {}", h.id);
    println!("name: {}", h.name);
    println!("kind: {}", h.kind);
    println!(
        "status: {}",
        ver.as_deref().unwrap_or(if h.id == "luna" { "planned/stub" } else { "not installed" })
    );
    if !h.pinned.is_empty() {
        println!("pinned/default version: {}", h.pinned);
    }
    println!("binary: /root/{}", h.binary_rel);
    if !h.legacy_rel.is_empty() {
        println!("legacy path: /root/{}", h.legacy_rel);
    }
    println!("config dir: {} (host linux-home/{})", h.config_guest, h.config_rel);
    println!("wrapper: /root/.x5/bin/{}", h.id);
    for (k, v) in &h.env_defs {
        println!("env: {}={}", k, v);
    }
    println!("notes: {}", h.notes);
    Ok(0)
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

fn rootfs_ready() -> Option<bool> {
    if let Some(r) = env::var_os("X5_ROOTFS") {
        let p = PathBuf::from(r);
        return Some(p.join("bin/busybox").is_file());
    }
    None
}

fn run_guest_capture(script: &str) -> Result<std::process::Output, String> {
    let bin = linux_bin_path().ok_or_else(|| "X5_LINUX_BIN is not set".to_string())?;
    Command::new(bin)
        .arg("-c")
        .arg(script)
        .output()
        .map_err(|e| format!("cannot run Alpine runtime: {}", e))
}

fn run_guest_status(script: &str) -> Result<std::process::ExitStatus, String> {
    let bin = linux_bin_path().ok_or_else(|| "X5_LINUX_BIN is not set".to_string())?;
    Command::new(bin)
        .arg("-c")
        .arg(script)
        .status()
        .map_err(|e| format!("cannot run Alpine runtime: {}", e))
}

pub fn preflight(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    let targets: Vec<HarnessInfo> = if let Some(id) = args.first() {
        vec![find_harness(linux_home, id)
            .ok_or_else(|| format!("unknown harness: {}", id))?]
    } else {
        all_harnesses(linux_home)
    };
    let mut failed = false;
    let linux = linux_bin_path();
    let rootfs = rootfs_ready();
    let guest = run_guest_capture(
        "echo \"ARCH=$(uname -m)\"; \
         for t in wget tar sha256sum timeout; do \
           if command -v \"$t\" >/dev/null 2>&1; then echo \"TOOL $t ok\"; \
           else echo \"TOOL $t missing\"; fi; \
         done",
    );
    let mut arch = String::new();
    let mut tools: Vec<(String, bool)> = Vec::new();
    let mut guest_err = String::new();
    match &guest {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some(a) = line.strip_prefix("ARCH=") {
                    arch = a.trim().to_string();
                } else if let Some(rest) = line.strip_prefix("TOOL ") {
                    let mut it = rest.split_whitespace();
                    if let (Some(name), Some(state)) = (it.next(), it.next()) {
                        tools.push((name.to_string(), state == "ok"));
                    }
                }
            }
            if !out.status.success() {
                guest_err = format!("guest probe exited {:?}", out.status.code());
            }
        }
        Err(e) => guest_err = e.clone(),
    }
    let runtime_ok = linux.is_some() && guest.is_ok() && guest.as_ref().map(|o| o.status.success()).unwrap_or(false);
    let rootfs_ok = rootfs.unwrap_or(runtime_ok);
    let arch_ok = arch == "aarch64";
    let tools_ok = tools.iter().all(|(_, ok)| *ok) && tools.len() == 4;
    if !runtime_ok || !rootfs_ok || !arch_ok || !tools_ok {
        failed = true;
    }
    for h in targets {
        println!("preflight {}", h.id);
        println!(
            "  runtime: {} ({})",
            if runtime_ok { "ok" } else { "FAIL" },
            linux
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "X5_LINUX_BIN missing".into())
        );
        println!(
            "  rootfs: {}",
            if rootfs_ok { "ready" } else { "not ready" }
        );
        if !arch.is_empty() {
            println!("  arch: {} ({})", arch, if arch_ok { "ok" } else { "FAIL" });
        } else if !guest_err.is_empty() {
            println!("  arch: FAIL ({})", guest_err);
        }
        let tool_str: Vec<String> = tools
            .iter()
            .map(|(n, ok)| format!("{}={}", n, if *ok { "ok" } else { "missing" }))
            .collect();
        println!(
            "  guest tools: {} ({})",
            if tools.is_empty() { "unavailable".into() } else { tool_str.join(" ") },
            if tools_ok { "ok" } else { "FAIL" }
        );
        let ver = detect_version(linux_home, &h);
        let is_installed = ver.is_some();
        println!(
            "  harness: {}",
            match &ver {
                Some(v) => format!("installed ({})", v),
                None => format!(
                    "not installed{}",
                    if h.pinned.is_empty() { String::new() } else { format!(" (pinned {})", h.pinned) }
                ),
            }
        );
        println!("  config: {} (host linux-home/{})", h.config_guest, h.config_rel);
        for (k, v) in &h.env_defs {
            println!("  env: {}={}", k, v);
        }
        if h.id == "freebuff" && is_installed {
            let hdir = linux_home.join(".x5/harnesses/freebuff");
            let loader = hdir.join("glibc/ld-linux-aarch64.so.1").is_file();
            let libc = hdir.join("glibc/libc.so.6").is_file();
            let ff = hdir.join("bin/freebuff").is_file();
            println!(
                "  freebuff files: loader={} libc={} binary={} ({})",
                if loader { "ok" } else { "missing" },
                if libc { "ok" } else { "missing" },
                if ff { "ok" } else { "missing" },
                if loader && libc && ff { "ok" } else { "FAIL" }
            );
            if !(loader && libc && ff) {
                failed = true;
            }
        }
        println!("  result: {}", if failed { "FAIL" } else { "ok" });
    }
    Ok(if failed { 1 } else { 0 })
}

fn write_manifest(linux_home: &Path, h: &HarnessInfo, version: &str) {
    let dir = linux_home.join(".x5/harnesses").join(&h.id);
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("version"), format!("{}\n", version));
    let env_json = h
        .env_defs
        .iter()
        .map(|(k, v)| format!("\"{}={}\"", k, v))
        .collect::<Vec<_>>()
        .join(", ");
    let binary = h
        .binary_rel
        .strip_prefix(&format!(".x5/harnesses/{}/", h.id))
        .unwrap_or("bin");
    let text = format!(
        "{{\n  \"id\": \"{}\",\n  \"name\": \"{}\",\n  \"kind\": \"{}\",\n  \"version\": \"{}\",\n  \"binary\": \"{}\",\n  \"config_dir\": \"{}\",\n  \"wrapper\": \"{}\",\n  \"env_defs\": [{}],\n  \"notes\": \"{}\"\n}}\n",
        h.id,
        crate::task::esc_json(&h.name),
        crate::task::esc_json(&h.kind),
        crate::task::esc_json(version),
        crate::task::esc_json(binary),
        crate::task::esc_json(&h.config_rel),
        crate::task::esc_json(&h.id),
        env_json,
        crate::task::esc_json(&h.notes)
    );
    let _ = fs::write(dir.join("harness.json"), text);
    let _ = fs::write(dir.join("installed"), format!("{}\n", version));
}

fn install_opencode(linux_home: &Path, version: &str, force: bool) -> Result<i32, String> {
    let h = find_harness(linux_home, "opencode").unwrap();
    if !valid_version(version) {
        return Err(format!("invalid OpenCode version: {}", version));
    }
    if let Some(cur) = detect_version(linux_home, &h) {
        if !force && cur == version {
            println!("opencode {} is already installed", version);
            return Ok(0);
        }
    }
    let sha = match opencode_sha(version) {
        Some(s) => s.to_string(),
        None => env::var("X5_OPENCODE_SHA256")
            .ok()
            .filter(|s| valid_sha(s))
            .ok_or_else(|| {
                format!(
                    "no pinned checksum for OpenCode {}; set X5_OPENCODE_SHA256 (64 hex chars)",
                    version
                )
            })?,
    };
    let url = format!(
        "https://github.com/anomalyco/opencode/releases/download/v{}/opencode-linux-arm64-musl.tar.gz",
        version
    );
    println!("Installing OpenCode {} (standalone musl)...", version);
    let script = r#"set -e
H=/root/.x5/harnesses/opencode
T=/root/.x5/agents/tmp/opencode-install.tgz
mkdir -p "$H/bin" /root/.x5/agents/tmp
rm -f "$T"
wget -q -T 60 -O "$T" "@URL@"
ACT=$(sha256sum "$T" | awk '{print $1}')
if [ "$ACT" != "@SHA@" ]; then
  echo "checksum mismatch: got $ACT expected @SHA@" >&2
  rm -f "$T"
  exit 1
fi
rm -rf "$H/bin"
mkdir -p "$H/bin"
tar -xzf "$T" -C "$H/bin"
rm -f "$T"
chmod +x "$H/bin/opencode"
ls -l "$H/bin/opencode"
"#
    .replace("@URL@", &url)
    .replace("@SHA@", &sha);
    let status = run_guest_status(&script)?;
    if !status.success() {
        return Err(format!("OpenCode install failed (exit {:?})", status.code()));
    }
    write_manifest(linux_home, &h, version);
    ensure_layout(linux_home);
    println!("ok: opencode {} installed at /root/.x5/harnesses/opencode/bin/opencode", version);
    println!("run in X5 shell: opencode  (config: ~/.config/opencode)");
    Ok(0)
}

fn install_freebuff(linux_home: &Path, version: &str, force: bool) -> Result<i32, String> {
    let h = find_harness(linux_home, "freebuff").unwrap();
    if !valid_version(version) {
        return Err(format!("invalid Freebuff version: {}", version));
    }
    if let Some(cur) = detect_version(linux_home, &h) {
        if !force && cur == version {
            println!("freebuff {} is already installed", version);
            return Ok(0);
        }
    }
    let sha = if version == FREEBUFF_PINNED {
        FREEBUFF_SHA.to_string()
    } else {
        env::var("X5_FREEBUFF_SHA256")
            .ok()
            .filter(|s| valid_sha(s))
            .ok_or_else(|| {
                format!(
                    "no pinned checksum for Freebuff {}; set X5_FREEBUFF_SHA256 (64 hex chars)",
                    version
                )
            })?
    };
    let url = format!(
        "https://github.com/CodebuffAI/codebuff-community/releases/download/freebuff-v{}/freebuff-linux-arm64.tar.gz",
        version
    );
    println!("Installing Freebuff {} (optional glibc harness + private glibc {} loader)...", version, GLIBC_VERSION);
    let script = r#"set -e
H=/root/.x5/harnesses/freebuff
T=/root/.x5/agents/tmp/freebuff-install.tgz
G=/root/.x5/agents/tmp/x5-glibc.apk
X=/root/.x5/agents/tmp/x5-glibc-extract
mkdir -p "$H/bin" "$H/glibc" /root/.x5/agents/tmp
rm -f "$T" "$G"
rm -rf "$X"
wget -q -T 60 -O "$T" "@URL@"
ACT=$(sha256sum "$T" | awk '{print $1}')
if [ "$ACT" != "@SHA@" ]; then
  echo "freebuff checksum mismatch: got $ACT expected @SHA@" >&2
  rm -f "$T"
  exit 1
fi
wget -q -T 60 -O "$G" "@GLIBC_URL@"
GACT=$(sha256sum "$G" | awk '{print $1}')
if [ "$GACT" != "@GLIBC_SHA@" ]; then
  echo "glibc checksum mismatch: got $GACT expected @GLIBC_SHA@" >&2
  rm -f "$G"
  exit 1
fi
rm -rf "$H/bin"
mkdir -p "$H/bin"
tar -xzf "$T" -C "$H/bin"
rm -f "$T"
mkdir -p "$X"
tar -xzf "$G" -C "$X" 2>/dev/null || true
rm -rf "$H/glibc"
mkdir -p "$H/glibc"
for f in ld-linux-aarch64.so.1 libc.so.6 libm.so.6 libdl.so.2 libpthread.so.0; do
  if [ ! -f "$X/usr/glibc-compat/lib/$f" ]; then
    echo "missing glibc file after extract: $f" >&2
    exit 1
  fi
  cp "$X/usr/glibc-compat/lib/$f" "$H/glibc/$f"
done
chmod +x "$H/bin/freebuff" "$H/glibc/ld-linux-aarch64.so.1"
rm -rf "$X" "$G"
ls -l "$H/bin/freebuff" "$H/glibc/ld-linux-aarch64.so.1"
"#
    .replace("@URL@", &url)
    .replace("@SHA@", &sha)
    .replace("@GLIBC_URL@", GLIBC_APK_URL)
    .replace("@GLIBC_SHA@", GLIBC_APK_SHA);
    let status = run_guest_status(&script)?;
    if !status.success() {
        return Err(format!("Freebuff install failed (exit {:?})", status.code()));
    }
    write_manifest(linux_home, &h, version);
    ensure_layout(linux_home);
    println!("ok: freebuff {} installed at /root/.x5/harnesses/freebuff/bin/freebuff", version);
    println!("run in X5 shell: freebuff doctor  |  freebuff  (config: ~/.config/manicode)");
    Ok(0)
}

fn latest_opencode_version() -> Option<String> {
    let out = run_guest_capture(
        "wget -q -T 15 -O - https://api.github.com/repos/anomalyco/opencode/releases/latest 2>/dev/null | sed -n 's/.*\"tag_name\"[ ]*:[ ]*\"v\\([^\"]*\\)\".*/\\1/p' | head -n 1",
    )
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if valid_version(&v) {
        Some(v)
    } else {
        None
    }
}

pub fn install(linux_home: &Path, args: &[String], update: bool) -> Result<i32, String> {
    ensure_layout(linux_home);
    let name = args
        .first()
        .ok_or_else(|| "usage: x5agent harness install <opencode|freebuff|luna>".to_string())?;
    let force = args.iter().skip(1).any(|a| a == "--force");
    match name.as_str() {
        "opencode" => {
            let target = if update {
                if let Ok(v) = env::var("X5_OPENCODE_VERSION") {
                    v
                } else if let Some(v) = latest_opencode_version() {
                    if opencode_sha(&v).is_some() || env::var("X5_OPENCODE_SHA256").is_ok() {
                        v
                    } else {
                        println!(
                            "latest OpenCode v{} has no pinned checksum yet; using pinned {}",
                            v, OPENCODE_PINNED
                        );
                        OPENCODE_PINNED.to_string()
                    }
                } else {
                    OPENCODE_PINNED.to_string()
                }
            } else {
                env::var("X5_OPENCODE_VERSION").unwrap_or_else(|_| OPENCODE_PINNED.to_string())
            };
            if update {
                let h = find_harness(linux_home, "opencode").unwrap();
                if detect_version(linux_home, &h).as_deref() == Some(target.as_str()) && !force {
                    println!("opencode {} is up to date", target);
                    return Ok(0);
                }
            }
            install_opencode(linux_home, &target, force || update)
        }
        "freebuff" => {
            let target = env::var("X5_FREEBUFF_VERSION")
                .unwrap_or_else(|_| FREEBUFF_PINNED.to_string());
            if update {
                let h = find_harness(linux_home, "freebuff").unwrap();
                if detect_version(linux_home, &h).as_deref() == Some(target.as_str()) && !force {
                    println!("freebuff {} is up to date (pinned/known-good registry)", target);
                    return Ok(0);
                }
            }
            install_freebuff(linux_home, &target, force || update)
        }
        "luna" => {
            println!("Luna is a Luna-ready integration stub: no binary is bundled or downloaded.");
            println!("Place Luna at /root/.x5/harnesses/luna/bin/luna (host linux-home/.x5/harnesses/luna/bin/luna)");
            println!("or add /root/.x5/harnesses/luna/harness.json; then `x5agent harness list` and the luna wrapper use it.");
            Ok(0)
        }
        other => Err(format!(
            "unknown or non-installable harness: {} (built-ins: opencode, freebuff; stub: luna)",
            other
        )),
    }
}

pub fn uninstall(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    ensure_layout(linux_home);
    let name = args
        .first()
        .ok_or_else(|| "usage: x5agent harness uninstall <name> [--purge]".to_string())?;
    let h = find_harness(linux_home, name)
        .ok_or_else(|| format!("unknown harness: {}", name))?;
    let purge = args.iter().skip(1).any(|a| a == "--purge");
    let dir = linux_home.join(".x5/harnesses").join(&h.id);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("remove {}: {}", dir.display(), e))?;
    }
    let wrapper = linux_home.join(".x5/bin").join(&h.id);
    if wrapper.exists() {
        // Leave user-edited wrappers alone; remove only our managed scripts.
        let managed = fs::read_to_string(&wrapper)
            .map(|old| old.is_empty() || old.contains("# X5 agent wrapper"))
            .unwrap_or(true);
        if managed {
            let _ = fs::remove_file(&wrapper);
        }
    }
    if purge && !h.config_rel.is_empty() {
        let cfg = linux_home.join(&h.config_rel);
        if cfg.exists() {
            let _ = fs::remove_dir_all(&cfg);
            println!("removed config {}", cfg.display());
        }
    }
    if h.id == "opencode" && !h.legacy_rel.is_empty() {
        let legacy = linux_home.join(&h.legacy_rel);
        if legacy.exists() {
            println!("note: legacy binary still present at /root/{} (remove manually if desired)", h.legacy_rel);
        }
    }
    if dir.exists() {
        return Err(format!("failed to remove {}", dir.display()));
    }
    println!(
        "ok: uninstalled {} (config {})",
        h.id,
        if purge && !h.config_rel.is_empty() {
            "removed"
        } else {
            "kept; use --purge to remove"
        }
    );
    Ok(0)
}

pub fn cmd_harness(linux_home: &Path, args: &[String]) -> Result<i32, String> {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("list");
    let rest = if args.len() > 1 { &args[1..] } else { &[] };
    match sub {
        "list" | "ls" => print_list(linux_home),
        "info" | "show" => {
            let id = rest.first().ok_or_else(|| "usage: x5agent harness info <name>".to_string())?;
            print_info(linux_home, id)
        }
        "env" => print_env(linux_home, rest),
        "preflight" | "doctor" | "check" => preflight(linux_home, rest),
        "install" => install(linux_home, rest, false),
        "update" | "upgrade" => install(linux_home, rest, true),
        "uninstall" | "remove" | "rm" => uninstall(linux_home, rest),
        other => Err(format!(
            "usage: x5agent harness <list|info|env|preflight|install|update|uninstall> [name] (got {})",
            other
        )),
    }
}
