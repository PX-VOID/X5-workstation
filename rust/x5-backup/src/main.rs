//! X5 lightweight local backup store + git-based sync (`x5backup`).
//!
//! Pure std (+ libc for mtime) content-addressed store:
//!   store/objects/aa/<sha256>   chunk blobs (content-defined 16-256 KiB)
//!   store/snapshots/<id>.manifest
//!   store/config                selected paths (one per line)
//!   store/refs/latest           latest snapshot id
//!   store/local/                device-local state (device id, remote, status)
//!
//! Sync uses the git installed in the Alpine tools runtime. The store itself
//! is a git working tree containing `objects/`, `snapshots/` and `config`;
//! immutable chunk/object names and unique snapshot ids mean concurrent
//! devices merge cleanly. `config` conflicts are resolved as a union.

mod chunk;
mod control;
mod sha256;

use chunk::chunk_reader;
use sha256::{hex, sha256_hex};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

// ------------------------- formatting helpers -------------------------

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn format_utc(secs: i64) -> String {
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil-from-days (Howard Hinnant).
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if mo <= 2 { y + 1 } else { y };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        year, mo, d, h, m, s
    )
}

fn human_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KiB", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.2} MiB", n as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GiB", n as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ------------------------- paths / environment -------------------------

fn x5_home() -> Option<PathBuf> {
    env::var_os("X5_HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn default_store() -> Result<PathBuf, String> {
    if let Some(v) = env::var_os("X5_BACKUP_DIR") {
        let p = PathBuf::from(v);
        if !p.as_os_str().is_empty() {
            return Ok(p);
        }
    }
    if let Some(home) = x5_home() {
        return Ok(home.join("x5-backup"));
    }
    if let Some(home) = env::var_os("HOME") {
        return Ok(PathBuf::from(home).join(".x5-backup"));
    }
    Err("cannot determine X5_HOME; set X5_BACKUP_DIR".into())
}

fn state_dir() -> Option<PathBuf> {
    x5_home().map(|h| h.join("x5-state"))
}

fn store_dirs(store: &Path) {
    let _ = fs::create_dir_all(store.join("objects"));
    let _ = fs::create_dir_all(store.join("snapshots"));
    let _ = fs::create_dir_all(store.join("refs"));
    let _ = fs::create_dir_all(store.join("local"));
}

fn object_path(store: &Path, hash: &str) -> PathBuf {
    let prefix = &hash[..2.min(hash.len())];
    store.join("objects").join(prefix).join(hash)
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("x5"),
        std::process::id()
    ));
    {
        let mut f = File::create(&tmp).map_err(|e| format!("create {}: {}", tmp.display(), e))?;
        f.write_all(data)
            .map_err(|e| format!("write {}: {}", tmp.display(), e))?;
        f.sync_all().ok();
    }
    fs::rename(&tmp, path).map_err(|e| format!("rename {}: {}", path.display(), e))
}

fn absolute_path(p: &Path) -> PathBuf {
    let joined = if p.is_absolute() {
        p.to_path_buf()
    } else {
        env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(p)
    };
    let mut out = PathBuf::new();
    for comp in joined.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from("/")
    } else {
        out
    }
}

fn is_under(path: &Path, base: &Path) -> bool {
    let pc = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let bc = fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf());
    pc == bc || pc.starts_with(&bc)
}

fn device_id(store: &Path) -> String {
    let f = store.join("local/device");
    if let Some(id) = read_trim(&f) {
        if !id.is_empty() {
            return id;
        }
    }
    let mut rnd = [0u8; 8];
    if let Ok(mut f) = File::open("/dev/urandom") {
        let _ = f.read_exact(&mut rnd);
    }
    let id = if rnd.iter().any(|&b| b != 0) {
        hex(&rnd)
    } else {
        sha256_hex(format!("{}-{}", now_secs(), std::process::id()).as_bytes())[..16].to_string()
    };
    let _ = atomic_write(&f, id.as_bytes());
    id
}

// ------------------------- config (selected paths) -------------------------

fn read_config(store: &Path) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string(store.join("config")) {
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty()
                || l.starts_with('#')
                || l.starts_with("<<<<<<<")
                || l.starts_with(">>>>>>>")
                || l == "======="
            {
                continue;
            }
            let p = unesc(l);
            // Selected paths are always absolute and must not escape via `..`.
            if !p.starts_with('/') || p == "/" || p.split('/').any(|c| c == "..") {
                continue;
            }
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn write_config(store: &Path, paths: &[String]) -> Result<(), String> {
    let mut text = String::new();
    for p in paths {
        text.push_str(&esc(p));
        text.push('\n');
    }
    atomic_write(&store.join("config"), text.as_bytes())
}

// ------------------------- manifest model -------------------------

#[derive(Clone, Debug, PartialEq)]
enum EntryKind {
    File,
    Dir,
    Link,
}

impl EntryKind {
    fn as_str(&self) -> &'static str {
        match self {
            EntryKind::File => "f",
            EntryKind::Dir => "d",
            EntryKind::Link => "l",
        }
    }
}

#[derive(Clone, Debug)]
struct Entry {
    kind: EntryKind,
    mode: u32,
    size: u64,
    mtime: i64,
    path: String,
    chunks: Vec<String>,
}

#[derive(Clone, Debug)]
struct Manifest {
    id: String,
    time: i64,
    label: String,
    has_state: bool,
    logical: u64,
    entries: Vec<Entry>,
}

fn manifest_path(store: &Path, id: &str) -> PathBuf {
    store.join("snapshots").join(format!("{}.manifest", id))
}

fn save_manifest(store: &Path, m: &Manifest) -> Result<(), String> {
    let mut text = String::new();
    text.push_str("X5SNAP 1\n");
    text.push_str(&format!("id\t{}\n", esc(&m.id)));
    text.push_str(&format!("time\t{}\n", m.time));
    text.push_str(&format!("label\t{}\n", esc(&m.label)));
    text.push_str(&format!("state\t{}\n", if m.has_state { 1 } else { 0 }));
    text.push_str(&format!("logical\t{}\n", m.logical));
    for e in &m.entries {
        text.push_str(&format!(
            "entry\t{}\t{:o}\t{}\t{}\t{}\t{}\n",
            e.kind.as_str(),
            e.mode,
            e.size,
            e.mtime,
            esc(&e.path),
            e.chunks.join(",")
        ));
    }
    atomic_write(&manifest_path(store, &m.id), text.as_bytes())
}

fn load_manifest(store: &Path, id: &str) -> Result<Manifest, String> {
    let path = manifest_path(store, id);
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("snapshot {}: {}", id, e))?;
    let mut lines = text.lines();
    let header = lines.next().unwrap_or("");
    if !header.starts_with("X5SNAP") {
        return Err(format!("bad manifest header in {}", id));
    }
    let mut m = Manifest {
        id: id.to_string(),
        time: 0,
        label: String::new(),
        has_state: false,
        logical: 0,
        entries: Vec::new(),
    };
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match f.first().copied().unwrap_or("") {
            "id" => m.id = unesc(f.get(1).copied().unwrap_or("")),
            "time" => m.time = f.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
            "label" => m.label = unesc(f.get(1).copied().unwrap_or("")),
            "state" => m.has_state = f.get(1).copied().unwrap_or("0") != "0",
            "logical" => m.logical = f.get(1).and_then(|s| s.parse().ok()).unwrap_or(0),
            "entry" => {
                if f.len() < 7 {
                    return Err(format!("bad entry line in {}", id));
                }
                let kind = match f[1] {
                    "f" => EntryKind::File,
                    "d" => EntryKind::Dir,
                    "l" => EntryKind::Link,
                    other => return Err(format!("bad entry kind {} in {}", other, id)),
                };
                let mode = u32::from_str_radix(f[2], 8).unwrap_or(0o644);
                let size = f[3].parse().unwrap_or(0);
                let mtime = f[4].parse().unwrap_or(0);
                let path = unesc(f[5]);
                let chunks: Vec<String> = if f[6].is_empty() {
                    Vec::new()
                } else {
                    f[6].split(',').map(|s| s.to_string()).collect()
                };
                m.entries.push(Entry {
                    kind,
                    mode,
                    size,
                    mtime,
                    path,
                    chunks,
                });
            }
            _ => {}
        }
    }
    Ok(m)
}

fn list_snapshot_ids(store: &Path) -> Vec<String> {
    let mut ids = Vec::new();
    if let Ok(rd) = fs::read_dir(store.join("snapshots")) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|s| s.to_str()) == Some("manifest") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    ids.push(stem.to_string());
                }
            }
        }
    }
    ids.sort();
    ids
}

// ------------------------- object store -------------------------

fn put_chunk(store: &Path, data: &[u8], new_bytes: &mut u64, new_chunks: &mut u64) -> Result<String, String> {
    let h = chunk::chunk_hash(data);
    let p = object_path(store, &h);
    if p.is_file() {
        return Ok(h);
    }
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let tmp = p.with_file_name(format!(".tmp-{}-{}", std::process::id(), now_secs()));
    {
        let mut f = File::create(&tmp).map_err(|e| format!("create object: {}", e))?;
        f.write_all(data).map_err(|e| format!("write object: {}", e))?;
    }
    fs::rename(&tmp, &p).map_err(|e| format!("rename object: {}", e))?;
    *new_bytes += data.len() as u64;
    *new_chunks += 1;
    Ok(h)
}

fn store_file_chunks(store: &Path, path: &Path, new_bytes: &mut u64, new_chunks: &mut u64) -> Result<Vec<String>, String> {
    let mut f = File::open(path).map_err(|e| format!("open {}: {}", path.display(), e))?;
    let mut hashes = Vec::new();
    let res = chunk_reader(&mut f, |data| {
        match put_chunk(store, data, new_bytes, new_chunks) {
            Ok(h) => {
                hashes.push(h);
                Ok(())
            }
            Err(e) => Err(io::Error::new(io::ErrorKind::Other, e)),
        }
    });
    res.map_err(|e| format!("chunk {}: {}", path.display(), e))?;
    Ok(hashes)
}

fn read_object(store: &Path, hash: &str) -> Result<Vec<u8>, String> {
    fs::read(object_path(store, hash)).map_err(|e| format!("missing object {}: {}", hash, e))
}

// ------------------------- snapshot capture -------------------------

struct WalkItem {
    kind: EntryKind,
    mode: u32,
    mtime: i64,
    path: String,
    link_target: Option<String>,
}

fn walk_path(
    path: &Path,
    store: &Path,
    rootfs: Option<&Path>,
    out: &mut BTreeMap<String, WalkItem>,
    warnings: &mut Vec<String>,
) {
    // Never back up the backup store itself or the Linux rootfs by default.
    for skip in [Some(store), rootfs].into_iter().flatten() {
        if is_under(path, skip) {
            warnings.push(format!("skipped (excluded): {}", path.display()));
            return;
        }
    }
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            warnings.push(format!("skipped {}: {}", path.display(), e));
            return;
        }
    };
    let mode = meta.mode() & 0o7777;
    let mtime = meta.mtime();
    let pstr = path.to_string_lossy().into_owned();
    let ft = meta.file_type();
    if ft.is_symlink() {
        if let Ok(target) = fs::read_link(path) {
            out.insert(
                pstr.clone(),
                WalkItem {
                    kind: EntryKind::Link,
                    mode,
                    mtime,
                    path: pstr,
                    link_target: Some(target.to_string_lossy().into_owned()),
                },
            );
        }
    } else if ft.is_dir() {
        out.insert(
            pstr.clone(),
            WalkItem {
                kind: EntryKind::Dir,
                mode,
                mtime,
                path: pstr,
                link_target: None,
            },
        );
        let mut children: Vec<PathBuf> = match fs::read_dir(path) {
            Ok(rd) => rd.flatten().map(|e| e.path()).collect(),
            Err(e) => {
                warnings.push(format!("cannot read {}: {}", path.display(), e));
                return;
            }
        };
        children.sort();
        for child in children {
            walk_path(&child, store, rootfs, out, warnings);
        }
    } else if ft.is_file() {
        out.insert(
            pstr.clone(),
            WalkItem {
                kind: EntryKind::File,
                mode,
                mtime,
                path: pstr,
                link_target: None,
            },
        );
    }
}

fn snapshot(store: &Path, args: &[String]) -> Result<i32, String> {
    store_dirs(store);
    let label = args.join(" ").trim().to_string();
    let label = if label.is_empty() {
        "snapshot".to_string()
    } else {
        label
    };
    let started = now_secs();
    let time = started;

    // 1. Ask the app to dump workspace/terminal/agent task state.
    let mut has_state = false;
    if let Some(sdir) = state_dir() {
        let _ = fs::remove_dir_all(&sdir);
        match control::send_x5_cmd("state-dump") {
            Ok(_) => {
                if sdir.is_dir() {
                    has_state = true;
                }
            }
            Err(e) => {
                eprintln!("warning: task state not captured ({}); snapshotting files only", e);
            }
        }
    } else {
        eprintln!("warning: X5_HOME not set; skipping task state");
    }

    // 2. Collect selected paths + task state dir.
    let mut selected = read_config(store);
    if has_state {
        if let Some(sdir) = state_dir() {
            let p = sdir.to_string_lossy().into_owned();
            if !selected.contains(&p) {
                selected.push(p);
            }
        }
    }
    if selected.is_empty() {
        eprintln!("warning: no selected paths; use 'x5backup add <path>' or snapshot is task-state only");
    }
    let rootfs = env::var_os("X5_ROOTFS").map(PathBuf::from);
    let mut items: BTreeMap<String, WalkItem> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    for p in &selected {
        let abs = absolute_path(Path::new(p));
        if !abs.exists() && fs::symlink_metadata(&abs).is_err() {
            warnings.push(format!("missing selected path: {}", abs.display()));
            continue;
        }
        walk_path(&abs, store, rootfs.as_deref(), &mut items, &mut warnings);
    }
    for w in &warnings {
        eprintln!("warning: {}", w);
    }

    // 3. Store chunks and build manifest entries.
    let mut entries = Vec::with_capacity(items.len());
    let mut new_bytes = 0u64;
    let mut new_chunks = 0u64;
    let mut logical = 0u64;
    let mut file_count = 0u64;
    let mut dir_count = 0u64;
    let mut link_count = 0u64;
    for item in items.into_values() {
        let chunks = match item.kind {
            EntryKind::Dir => Vec::new(),
            EntryKind::File => {
                file_count += 1;
                logical = logical.saturating_add(fs::metadata(&item.path).map(|m| m.len()).unwrap_or(0));
                store_file_chunks(store, Path::new(&item.path), &mut new_bytes, &mut new_chunks)?
            }
            EntryKind::Link => {
                link_count += 1;
                let target = item.link_target.clone().unwrap_or_default();
                let mut reader = io::Cursor::new(target.as_bytes());
                let mut hashes = Vec::new();
                let res = chunk_reader(&mut reader, |data| {
                    match put_chunk(store, data, &mut new_bytes, &mut new_chunks) {
                        Ok(h) => {
                            hashes.push(h);
                            Ok(())
                        }
                        Err(e) => Err(io::Error::new(io::ErrorKind::Other, e)),
                    }
                });
                res.map_err(|e| format!("link target: {}", e))?;
                hashes
            }
        };
        if item.kind == EntryKind::Dir {
            dir_count += 1;
        }
        let size = if item.kind == EntryKind::File {
            fs::metadata(&item.path).map(|m| m.len()).unwrap_or(0)
        } else {
            0
        };
        entries.push(Entry {
            kind: item.kind,
            mode: item.mode,
            size,
            mtime: item.mtime,
            path: item.path,
            chunks,
        });
    }

    // 4. Unique sortable snapshot id (millisecond time + device + hash).
    let dev = device_id(store);
    let dev_short = &dev[..dev.len().min(6)];
    let milli = now_millis();
    let mut id = format!(
        "s{:013}-{}-{}",
        milli,
        dev_short,
        &sha256_hex(format!("{}:{}:{}", milli, std::process::id(), label).as_bytes())[..8]
    );
    let mut suffix = 1;
    while manifest_path(store, &id).exists() {
        id = format!(
            "s{:013}-{}-{}-{}",
            milli,
            dev_short,
            &sha256_hex(label.as_bytes())[..8],
            suffix
        );
        suffix += 1;
    }
    let manifest = Manifest {
        id: id.clone(),
        time,
        label,
        has_state,
        logical,
        entries,
    };
    save_manifest(store, &manifest)?;
    let _ = atomic_write(&store.join("refs/latest"), id.as_bytes());
    write_status(store, None)?;
    control::notify_refresh();

    let snaps = list_snapshot_ids(store).len();
    println!(
        "ok: snapshot {} ({} files, {} dirs, {} links, logical {}; new {} chunks/{}, saved {}) state={} snapshots={}",
        id,
        file_count,
        dir_count,
        link_count,
        human_bytes(logical),
        new_chunks,
        human_bytes(new_bytes),
        human_bytes(logical.saturating_sub(new_bytes)),
        if has_state { "yes" } else { "no" },
        snaps
    );
    Ok(0)
}

// ------------------------- restore -------------------------

fn set_mtime(path: &Path, secs: i64) {
    use std::ffi::CString;
    if secs <= 0 {
        return;
    }
    if let Ok(c) = CString::new(path.to_string_lossy().as_bytes()) {
        let times = [
            libc::timespec {
                tv_sec: secs as libc::time_t,
                tv_nsec: 0,
            },
            libc::timespec {
                tv_sec: secs as libc::time_t,
                tv_nsec: 0,
            },
        ];
        unsafe {
            libc::utimensat(libc::AT_FDCWD, c.as_ptr(), times.as_ptr(), 0);
        }
    }
}

fn latest_snapshot(store: &Path) -> Option<String> {
    // Snapshot ids start with a fixed-width millisecond timestamp, so the
    // lexicographically last id is the newest snapshot even after a sync
    // pulls snapshots created on another device.
    let ids = list_snapshot_ids(store);
    if let Some(id) = ids.last() {
        return Some(id.clone());
    }
    read_trim(&store.join("refs/latest")).filter(|id| !id.is_empty() && manifest_path(store, id).is_file())
}

fn normalize_manifest_path(p: &str) -> Option<PathBuf> {
    if p.contains('\0') || !p.starts_with('/') {
        return None;
    }
    let mut out = PathBuf::from("/");
    for comp in Path::new(p).components() {
        match comp {
            Component::RootDir => {}
            Component::Normal(c) => out.push(c),
            // Reject parent/current-dir components and prefixes.
            _ => return None,
        }
    }
    Some(out)
}

fn allowed_restore_roots(store: &Path) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = read_config(store)
        .into_iter()
        .map(|p| absolute_path(Path::new(&p)))
        .collect();
    if let Some(home) = x5_home() {
        roots.push(absolute_path(&home.join("x5-state")));
    }
    let rootfs = env::var_os("X5_ROOTFS")
        .map(PathBuf::from)
        .and_then(|p| fs::canonicalize(p).ok());
    roots.retain(|r| {
        if let Some(rf) = &rootfs {
            if let Ok(c) = fs::canonicalize(r) {
                if c == *rf || c.starts_with(rf) {
                    return false;
                }
            }
        }
        true
    });
    roots
}

fn longest_root(roots: &[PathBuf], p: &Path) -> Option<PathBuf> {
    roots
        .iter()
        .filter(|r| p == *r || p.starts_with(r))
        .max_by_key(|r| r.as_os_str().len())
        .cloned()
}

fn ensure_dir_chain(root: &Path, dir: &Path) -> Result<(), String> {
    if dir != root && !dir.starts_with(root) {
        return Err(format!("refusing restore outside selected path: {}", dir.display()));
    }
    match fs::symlink_metadata(root) {
        Ok(m) if m.file_type().is_dir() || m.file_type().is_symlink() => {
            if m.file_type().is_symlink() {
                // A symlink selected root (e.g. Android /sdcard) is allowed,
                // but it must resolve to a directory.
                if !root.is_dir() {
                    return Err(format!("selected root is not a directory: {}", root.display()));
                }
            }
        }
        Ok(_) => {
            fs::remove_file(root).map_err(|e| format!("replace {}: {}", root.display(), e))?;
            fs::create_dir_all(root).map_err(|e| format!("mkdir {}: {}", root.display(), e))?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(root).map_err(|e| format!("mkdir {}: {}", root.display(), e))?;
        }
        Err(e) => return Err(format!("stat {}: {}", root.display(), e)),
    }
    let rel = match dir.strip_prefix(root) {
        Ok(r) => r,
        Err(_) => return Ok(()),
    };
    let mut cur = root.to_path_buf();
    for comp in rel.components() {
        if let Component::Normal(name) = comp {
            cur.push(name);
        } else {
            continue;
        }
        match fs::symlink_metadata(&cur) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "refusing symlinked directory in restore path: {}",
                    cur.display()
                ));
            }
            Ok(m) if m.is_dir() => {}
            Ok(_) => {
                fs::remove_file(&cur)
                    .map_err(|e| format!("replace {}: {}", cur.display(), e))?;
                fs::create_dir(&cur).map_err(|e| format!("mkdir {}: {}", cur.display(), e))?;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&cur).map_err(|e| format!("mkdir {}: {}", cur.display(), e))?;
            }
            Err(e) => return Err(format!("stat {}: {}", cur.display(), e)),
        }
    }
    Ok(())
}

fn restore(store: &Path, args: &[String]) -> Result<i32, String> {
    let mut no_state = false;
    let mut id: Option<String> = None;
    for a in args {
        if a == "--no-state" {
            no_state = true;
        } else if id.is_none() {
            id = Some(a.clone());
        }
    }
    let id = match id {
        Some(i) if i == "latest" => {
            latest_snapshot(store).ok_or_else(|| "no latest snapshot".to_string())?
        }
        Some(i) => i,
        None => latest_snapshot(store)
            .ok_or_else(|| "usage: x5backup restore <snapshot|latest> [--no-state]".to_string())?,
    };
    let m = load_manifest(store, &id)?;
    // Validate every path before touching the filesystem, and never restore
    // outside currently selected paths / task state or into the Linux rootfs.
    let roots = allowed_restore_roots(store);
    let rootfs = env::var_os("X5_ROOTFS")
        .map(PathBuf::from)
        .map(|p| absolute_path(&p));
    let rootfs_canon = rootfs.as_ref().and_then(|p| fs::canonicalize(p).ok());
    let mut resolved: Vec<(&Entry, PathBuf, PathBuf)> = Vec::with_capacity(m.entries.len());
    for e in &m.entries {
        let p = normalize_manifest_path(&e.path)
            .ok_or_else(|| format!("refusing unsafe path in manifest: {}", e.path))?;
        if let Some(rf) = &rootfs {
            if p == *rf || p.starts_with(rf) {
                return Err(format!("refusing to restore into Linux rootfs: {}", p.display()));
            }
        }
        let root = longest_root(&roots, &p).ok_or_else(|| {
            format!(
                "refusing to restore {} (outside selected paths; select its parent first)",
                p.display()
            )
        })?;
        // Block existing symlink ancestors that resolve into the rootfs.
        if let Some(rf) = &rootfs_canon {
            let mut probe = p.as_path();
            loop {
                if let Ok(c) = fs::canonicalize(probe) {
                    if c == *rf || c.starts_with(rf) {
                        return Err(format!("refusing restore into rootfs via symlink: {}", p.display()));
                    }
                    break;
                }
                match probe.parent() {
                    Some(parent) if parent != probe => probe = parent,
                    _ => break,
                }
            }
        }
        resolved.push((e, p, root));
    }

    let mut files = 0u64;
    let mut dirs: Vec<(PathBuf, u32, i64)> = Vec::new();
    let mut links = 0u64;
    for (e, p, root) in resolved {
        match e.kind {
            EntryKind::Dir => {
                ensure_dir_chain(&root, &p)
                    .map_err(|err| format!("mkdir {}: {}", p.display(), err))?;
                dirs.push((p, e.mode, e.mtime));
            }
            EntryKind::Link => {
                if p == root {
                    if let Some(parent) = p.parent() {
                        fs::create_dir_all(parent)
                            .map_err(|err| format!("mkdir {}: {}", parent.display(), err))?;
                    }
                } else if let Some(parent) = p.parent() {
                    ensure_dir_chain(&root, parent)?;
                }
                let mut target = Vec::new();
                for h in &e.chunks {
                    target.extend_from_slice(&read_object(store, h)?);
                }
                let target = String::from_utf8_lossy(&target).into_owned();
                if let Ok(meta) = fs::symlink_metadata(&p) {
                    if meta.file_type().is_dir() {
                        let _ = fs::remove_dir_all(&p);
                    } else {
                        let _ = fs::remove_file(&p);
                    }
                }
                symlink(&target, &p).map_err(|err| format!("symlink {}: {}", p.display(), err))?;
                links += 1;
            }
            EntryKind::File => {
                if p == root {
                    if let Some(parent) = p.parent() {
                        fs::create_dir_all(parent)
                            .map_err(|err| format!("mkdir {}: {}", parent.display(), err))?;
                    }
                } else if let Some(parent) = p.parent() {
                    ensure_dir_chain(&root, parent)?;
                }
                let tmp = p.with_file_name(format!(
                    ".x5restore-{}-{}",
                    std::process::id(),
                    files
                ));
                {
                    let mut f = File::create(&tmp).map_err(|err| format!("create {}: {}", tmp.display(), err))?;
                    for h in &e.chunks {
                        let data = read_object(store, h)?;
                        f.write_all(&data).map_err(|err| format!("write {}: {}", tmp.display(), err))?;
                    }
                }
                if fs::symlink_metadata(&p).is_ok() {
                    let meta = fs::symlink_metadata(&p).map_err(|err| err.to_string())?;
                    if meta.file_type().is_dir() {
                        fs::remove_dir_all(&p).map_err(|err| format!("remove dir {}: {}", p.display(), err))?;
                    }
                }
                fs::rename(&tmp, &p).map_err(|err| format!("rename {}: {}", p.display(), err))?;
                let _ = fs::set_permissions(&p, fs::Permissions::from_mode(e.mode & 0o777));
                set_mtime(&p, e.mtime);
                files += 1;
            }
        }
    }
    // Apply directory permissions deepest-first so read-only dirs can be filled.
    dirs.sort_by_key(|(p, _, _)| std::cmp::Reverse(p.as_os_str().len()));
    for (p, mode, mtime) in dirs {
        let _ = fs::set_permissions(&p, fs::Permissions::from_mode(mode & 0o777));
        set_mtime(&p, mtime);
    }
    // Finalize local state before asking the app to restore task state:
    // state restore recreates panes and may terminate this shell process.
    let want_state = m.has_state && !no_state;
    let _ = atomic_write(&store.join("refs/latest"), id.as_bytes());
    write_status(store, None)?;
    control::notify_refresh();
    println!(
        "ok: restored snapshot {} ({} files, {} links, state={})",
        id,
        files,
        links,
        if want_state { "yes" } else { "no" }
    );
    let _ = io::stdout().flush();
    if want_state {
        match control::send_x5_cmd("state-restore") {
            Ok(_) => {}
            Err(e) => eprintln!("warning: task state restore failed: {}", e),
        }
    }
    Ok(0)
}

// ------------------------- status / list -------------------------

fn dir_size(path: &Path) -> (u64, u64) {
    let mut bytes = 0u64;
    let mut count = 0u64;
    fn rec(p: &Path, bytes: &mut u64, count: &mut u64) {
        if let Ok(rd) = fs::read_dir(p) {
            for ent in rd.flatten() {
                let path = ent.path();
                if path.is_dir() {
                    rec(&path, bytes, count);
                } else if let Ok(m) = path.metadata() {
                    *bytes += m.len();
                    *count += 1;
                }
            }
        }
    }
    rec(path, &mut bytes, &mut count);
    (bytes, count)
}

fn read_local_status(store: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(store.join("local/status")) {
        for line in text.lines() {
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.to_string(), v.to_string());
            }
        }
    }
    map
}

fn write_status(store: &Path, last_sync: Option<&str>) -> Result<(), String> {
    store_dirs(store);
    let prev = read_local_status(store);
    let ids = list_snapshot_ids(store);
    let latest = ids.last().cloned().unwrap_or_default();
    let (bytes, objects) = dir_size(&store.join("objects"));
    let mut logical = 0u64;
    if let Ok(m) = load_manifest(store, &latest) {
        logical = m.logical;
    }
    let (remote, branch) = read_remote(store);
    let sync = last_sync
        .map(|s| s.to_string())
        .or_else(|| prev.get("last_sync").cloned())
        .unwrap_or_else(|| "never".to_string());
    let text = format!(
        "latest={}\nsnapshots={}\nobjects={}\nbytes={}\nlogical={}\nlast_sync={}\nremote={}\nbranch={}\nupdated={}\n",
        esc(&latest),
        ids.len(),
        objects,
        bytes,
        logical,
        esc(&sync),
        esc(&remote),
        esc(&branch),
        now_secs()
    );
    atomic_write(&store.join("local/status"), text.as_bytes())
}

fn cmd_status(store: &Path) -> Result<i32, String> {
    let _ = write_status(store, None);
    let st = read_local_status(store);
    let selected = read_config(store);
    println!("store: {}", store.display());
    println!(
        "snapshots: {}  latest: {}",
        st.get("snapshots").cloned().unwrap_or_default(),
        st.get("latest").cloned().unwrap_or_else(|| "none".into())
    );
    println!(
        "objects: {}  store: {}  latest logical: {}",
        st.get("objects").cloned().unwrap_or_default(),
        human_bytes(st.get("bytes").and_then(|s| s.parse().ok()).unwrap_or(0)),
        human_bytes(st.get("logical").and_then(|s| s.parse().ok()).unwrap_or(0))
    );
    let remote = st.get("remote").cloned().unwrap_or_default();
    let branch = st.get("branch").cloned().unwrap_or_default();
    println!(
        "sync: {}  remote: {}  branch: {}",
        st.get("last_sync").cloned().unwrap_or_else(|| "never".into()),
        if remote.is_empty() { "(none)" } else { &remote },
        if branch.is_empty() { "main" } else { &branch }
    );
    if selected.is_empty() {
        println!("selected: (none — add with: x5backup add <path>)");
    } else {
        println!("selected:");
        for p in selected {
            println!("  {}", p);
        }
    }
    Ok(0)
}

fn cmd_prune(store: &Path, args: &[String]) -> Result<i32, String> {
    store_dirs(store);
    let mut keep: usize = 5;
    let mut dry = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--keep" | "-k" => {
                i += 1;
                keep = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .ok_or_else(|| "usage: x5backup prune [--keep N] [--dry-run]".to_string())?;
            }
            "--dry-run" => dry = true,
            other => {
                return Err(format!(
                    "unknown prune option: {} (usage: x5backup prune [--keep N] [--dry-run])",
                    other
                ))
            }
        }
        i += 1;
    }
    let ids = list_snapshot_ids(store);
    if ids.len() <= keep {
        println!(
            "ok: prune kept {} snapshot(s) (limit {})",
            ids.len(),
            keep
        );
        return Ok(0);
    }
    let remove_count = ids.len() - keep;
    let removed_ids: Vec<String> = ids[..remove_count].to_vec();
    let remaining: Vec<String> = ids[remove_count..].to_vec();
    if dry {
        println!(
            "ok: prune dry-run would remove {} snapshot(s), keep {} (latest {})",
            remove_count,
            remaining.len(),
            remaining.last().cloned().unwrap_or_default()
        );
        return Ok(0);
    }
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    for id in &remaining {
        if let Ok(m) = load_manifest(store, id) {
            for e in &m.entries {
                for h in &e.chunks {
                    referenced.insert(h.clone());
                }
            }
        }
    }
    for id in &removed_ids {
        let _ = fs::remove_file(manifest_path(store, id));
    }
    let mut removed_objects = 0u64;
    let mut removed_bytes = 0u64;
    let objects = store.join("objects");
    if let Ok(rd) = fs::read_dir(&objects) {
        for ent in rd.flatten() {
            let dir = ent.path();
            if !dir.is_dir() {
                continue;
            }
            if let Ok(sub) = fs::read_dir(&dir) {
                for obj in sub.flatten() {
                    let p = obj.path();
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if p.is_file() && !referenced.contains(name) {
                        if let Ok(meta) = p.metadata() {
                            removed_bytes = removed_bytes.saturating_add(meta.len());
                        }
                        if fs::remove_file(&p).is_ok() {
                            removed_objects += 1;
                        }
                    }
                }
            }
            let _ = fs::remove_dir(&dir);
        }
    }
    if let Some(latest) = remaining.last() {
        let _ = atomic_write(&store.join("refs/latest"), latest.as_bytes());
    }
    write_status(store, None)?;
    control::notify_refresh();
    println!(
        "ok: pruned {} snapshot(s), removed {} unused object(s) ({}) · kept {} (latest {})",
        removed_ids.len(),
        removed_objects,
        human_bytes(removed_bytes),
        remaining.len(),
        remaining.last().cloned().unwrap_or_default()
    );
    Ok(0)
}

fn cmd_list(store: &Path) -> Result<i32, String> {
    let ids = list_snapshot_ids(store);
    if ids.is_empty() {
        println!("no snapshots");
        return Ok(0);
    }
    for id in ids {
        match load_manifest(store, &id) {
            Ok(m) => {
                let files = m.entries.iter().filter(|e| e.kind == EntryKind::File).count();
                let dirs = m.entries.iter().filter(|e| e.kind == EntryKind::Dir).count();
                println!(
                    "{}  {}  files={} dirs={} logical={} state={}  {}",
                    m.id,
                    format_utc(m.time),
                    files,
                    dirs,
                    human_bytes(m.logical),
                    if m.has_state { "yes" } else { "no" },
                    m.label
                );
            }
            Err(e) => println!("{}  (unreadable: {})", id, e),
        }
    }
    Ok(0)
}

// ------------------------- git sync -------------------------

fn git_bin() -> Result<String, String> {
    let p = env::var("X5_LINUX_BIN").unwrap_or_default();
    if p.is_empty() {
        return Err("X5_LINUX_BIN is not set (Alpine tools runtime required for git sync)".into());
    }
    if !Path::new(&p).exists() {
        return Err(format!("X5_LINUX_BIN missing: {}", p));
    }
    Ok(p)
}

struct GitOutcome {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn git_raw(store: &Path, args: &[&str], check_git: bool) -> Result<GitOutcome, String> {
    let bin = git_bin()?;
    let mut cmd = Command::new(bin);
    cmd.current_dir(store);
    cmd.arg("git");
    cmd.arg("-c").arg("safe.directory=*");
    cmd.arg("-c").arg("user.name=X5");
    cmd.arg("-c").arg("user.email=x5@localhost");
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.arg("-c").arg("commit.gpgsign=false");
    for a in args {
        cmd.arg(a);
    }
    let out = cmd.output().map_err(|e| format!("run git: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if check_git && !out.status.success() {
        let low = stderr.to_lowercase();
        if low.contains("not found") || low.contains("no such file") || low.contains("exec") {
            return Err(format!(
                "git unavailable in Alpine runtime (run: apk add git) — {}",
                stderr.lines().next().unwrap_or("failed")
            ));
        }
        return Err(format!(
            "git {} failed: {}",
            args.first().copied().unwrap_or(""),
            stderr.if_empty("exit error")
        ));
    }
    Ok(GitOutcome {
        ok: out.status.success(),
        stdout,
        stderr,
    })
}

trait IfEmpty {
    fn if_empty(self, fallback: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.trim().is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

fn read_remote(store: &Path) -> (String, String) {
    let text = fs::read_to_string(store.join("local/remote")).unwrap_or_default();
    let mut lines = text.lines();
    let url = lines.next().unwrap_or("").trim().to_string();
    let mut branch = lines.next().unwrap_or("").trim().to_string();
    if branch.is_empty() {
        branch = "main".to_string();
    }
    (url, branch)
}

fn write_remote(store: &Path, url: &str, branch: &str) -> Result<(), String> {
    store_dirs(store);
    atomic_write(&store.join("local/remote"), format!("{}\n{}\n", url, branch).as_bytes())
}

fn ensure_global_safe_directory(store: &Path, path: &str) {
    if !path.starts_with('/') {
        return;
    }
    if let Ok(out) = git_raw(store, &["config", "--global", "--get-all", "safe.directory"], false) {
        if out.ok && out.stdout.lines().any(|l| l.trim() == path) {
            return;
        }
    }
    // Alpine git under proot sees /sdcard files as a different owner and
    // ignores `-c safe.directory` for local transport; global config works.
    let _ = git_raw(
        store,
        &["config", "--global", "--add", "safe.directory", path],
        false,
    );
}

fn ensure_git_repo(store: &Path) -> Result<(), String> {
    store_dirs(store);
    // Verify git and Alpine runtime first.
    let v = git_raw(store, &["--version"], true)?;
    if !v.ok {
        return Err("git unavailable in Alpine runtime".into());
    }
    let store_str = store.to_string_lossy().into_owned();
    ensure_global_safe_directory(store, &store_str);
    if !store.join(".git").exists() {
        let init = git_raw(store, &["init", "-q"], true)?;
        if !init.ok {
            return Err(format!("git init failed: {}", init.stderr));
        }
    }
    let gi = store.join(".gitignore");
    if !gi.exists() {
        let _ = atomic_write(
            &gi,
            b"local/\nrefs/\n.x5restore-*\n.*.tmp-*\n",
        );
    }
    Ok(())
}

fn git_commit_local(store: &Path, msg: &str) -> Result<bool, String> {
    let add = git_raw(store, &["add", "-A", "--", "."], true)?;
    if !add.ok {
        return Err(format!("git add failed: {}", add.stderr));
    }
    let diff = git_raw(store, &["diff", "--cached", "--quiet"], false)?;
    if diff.ok {
        return Ok(false); // nothing staged
    }
    let c = git_raw(store, &["commit", "-q", "-m", msg], true)?;
    if !c.ok {
        return Err(format!("git commit failed: {}", c.stderr));
    }
    Ok(true)
}

fn read_git_show(store: &Path, spec: &str) -> Option<String> {
    git_raw(store, &["show", spec], false)
        .ok()
        .filter(|o| o.ok)
        .map(|o| o.stdout)
}

fn union_config(store: &Path) -> bool {
    let ours = read_git_show(store, ":2:config").unwrap_or_default();
    let theirs = read_git_show(store, ":3:config").unwrap_or_default();
    let mut set: BTreeSet<String> = BTreeSet::new();
    for text in [ours, theirs] {
        for line in text.lines() {
            let l = line.trim();
            if !l.is_empty()
                && !l.starts_with('#')
                && !l.starts_with("<<<<<<<")
                && !l.starts_with(">>>>>>>")
                && l != "======="
            {
                set.insert(l.to_string());
            }
        }
    }
    let joined = set.into_iter().collect::<Vec<_>>().join("\n");
    let data = if joined.is_empty() { String::new() } else { format!("{}\n", joined) };
    atomic_write(&store.join("config"), data.as_bytes()).is_ok()
}

fn git_pull_merge(store: &Path, url: &str, branch: &str) -> Result<String, String> {
    let fetch = git_raw(store, &["fetch", "--no-tags", url, branch], false)?;
    if !fetch.ok {
        let low = fetch.stderr.to_lowercase();
        if low.contains("couldn't find remote ref")
            || low.contains("couldn't find remote")
            || low.contains("does not exist")
            || low.contains("not our ref")
        {
            return Ok("remote branch empty".into());
        }
        return Err(format!("git fetch failed: {}", fetch.stderr));
    }
    let verify = git_raw(store, &["rev-parse", "--verify", "FETCH_HEAD"], false)?;
    if !verify.ok {
        return Ok("remote branch empty".into());
    }
    let merge = git_raw(store, &["merge", "--allow-unrelated-histories", "--no-edit", "FETCH_HEAD"], false)?;
    if merge.ok {
        return Ok("merged".into());
    }
    // Merge failed: check unresolved conflicts.
    let unmerged = git_raw(store, &["diff", "--name-only", "--diff-filter=U"], false)?;
    let files: Vec<String> = unmerged
        .stdout
        .lines()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let only_config = !files.is_empty() && files.iter().all(|f| f == "config");
    if only_config {
        if union_config(store) {
            let _ = git_raw(store, &["add", "config"], false);
            let c = git_raw(store, &["commit", "-q", "--no-edit"], false)?;
            if c.ok || c.stderr.contains("nothing to commit") {
                return Ok("merged (config union)".into());
            }
            return Err(format!("config union commit failed: {}", c.stderr));
        }
    }
    let _ = git_raw(store, &["merge", "--abort"], false);
    Err(format!(
        "git merge conflict ({}); resolve manually in {}",
        if files.is_empty() { "unknown".into() } else { files.join(", ") },
        store.display()
    ))
}

fn record_sync_error(store: &Path, msg: &str) {
    let short = msg.replace(['\n', '\r'], " ");
    let _ = write_status(store, Some(&format!("error: {}", short)));
}

fn cmd_sync(store: &Path, args: &[String], pull_only: bool, push_only: bool) -> Result<i32, String> {
    store_dirs(store);
    if let Err(e) = ensure_git_repo(store) {
        record_sync_error(store, &e);
        return Err(e);
    }
    let msg = {
        let rest = args.join(" ");
        if rest.trim().is_empty() {
            "x5 backup sync".to_string()
        } else {
            rest.trim().to_string()
        }
    };
    let committed = match git_commit_local(store, &msg) {
        Ok(c) => c,
        Err(e) => {
            record_sync_error(store, &e);
            return Err(e);
        }
    };
    let (url, branch) = read_remote(store);
    if url.is_empty() {
        if pull_only || push_only {
            let msg = "no remote set; use: x5backup remote set <url> [branch]".to_string();
            record_sync_error(store, &msg);
            return Err(msg);
        }
        write_status(store, Some("local only (no remote set)"))?;
        control::notify_refresh();
        println!(
            "ok: local commit {} (no remote set; use: x5backup remote set <url> [branch])",
            if committed { "created" } else { "not needed" }
        );
        return Ok(0);
    }
    if let Some(local) = url.strip_prefix("file://") {
        ensure_global_safe_directory(store, local);
    } else {
        ensure_global_safe_directory(store, &url);
    }
    let mut details: Vec<String> = Vec::new();
    if !push_only {
        match git_pull_merge(store, &url, &branch) {
            Ok(d) => details.push(d),
            Err(e) => {
                record_sync_error(store, &e);
                return Err(e);
            }
        }
    }
    if !pull_only {
        let refspec = format!("HEAD:{}", branch);
        let push = git_raw(store, &["push", &url, &refspec], false);
        match push {
            Ok(out) if out.ok => details.push("pushed".into()),
            Ok(out) => {
                let msg = format!("git push failed: {}", out.stderr);
                record_sync_error(store, &msg);
                return Err(msg);
            }
            Err(e) => {
                record_sync_error(store, &e);
                return Err(e);
            }
        }
    }
    write_status(store, Some("ok"))?;
    control::notify_refresh();
    let ids = list_snapshot_ids(store).len();
    println!(
        "ok: sync {} -> {} ({}): snapshots={} commit={}",
        if pull_only { "pull" } else if push_only { "push" } else { "push+pull" },
        url,
        branch,
        ids,
        details.join(", ")
    );
    Ok(0)
}

// ------------------------- commands -------------------------

fn usage() {
    println!(
        "x5backup — X5 local backup + git sync\n\
         \n\
         Commands:\n\
           add <path>                 select a file or folder for backups\n\
           remove <path>              remove a selected path\n\
           paths                      list selected paths\n\
           snapshot [label]           capture selected files + workspace/task state\n\
           list                       list snapshots\n\
           prune [--keep N] [--dry-run]  keep newest N snapshots and delete unused chunks\n\
           restore <id|latest> [--no-state]  restore files and app task state\n\
           status                     store, selection and sync status\n\
           remote set <url> [branch]  configure git remote (user-chosen URL/path)\n\
           remote                     show configured remote\n\
           sync [--pull|--push] [msg] commit local store and sync with remote\n\
           pull [msg]                 pull/merge remote snapshots only\n\
           push [msg]                 push local snapshots only\n\
         \n\
         Env: X5_HOME, X5_BACKUP_DIR, X5_ROOTFS, X5_LINUX_BIN, X5_CTL_PORT, X5_CTL_TOKEN\n\
         Rootfs and the backup store itself are excluded from snapshots by default."
    );
}

fn main() {
    // Behave like a regular Unix CLI when piped into `head`/`grep -q`.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let mut args: Vec<String> = env::args().skip(1).collect();
    let mut store_override: Option<PathBuf> = None;
    if args.first().map(|s| s.as_str()) == Some("--store") {
        if args.len() < 2 {
            eprintln!("x5backup: --store requires a directory");
            std::process::exit(2);
        }
        store_override = Some(PathBuf::from(&args[1]));
        args.drain(0..2);
    }
    let store = match store_override.or_else(|| default_store().ok()) {
        Some(s) => absolute_path(&s),
        None => {
            eprintln!("x5backup: {}", default_store().err().unwrap_or_default());
            std::process::exit(2);
        }
    };
    let cmd = args.first().cloned().unwrap_or_else(|| "help".to_string());
    let rest = if args.len() > 1 { &args[1..] } else { &[][..] };
    let result: Result<i32, String> = (|| -> Result<i32, String> {
        match cmd.as_str() {
        "help" | "--help" | "-h" => {
            usage();
            Ok(0)
        }
        "init" => {
            store_dirs(&store);
            let _ = device_id(&store);
            write_status(&store, None)?;
            println!("ok: store {}", store.display());
            Ok(0)
        }
        "add" => {
            store_dirs(&store);
            if rest.is_empty() {
                Err("usage: x5backup add <path>".into())
            } else {
                let abs = absolute_path(Path::new(&rest.join(" ")));
                if abs == Path::new("/") {
                    Err("refusing to select filesystem root; choose a folder or file".into())
                } else if fs::symlink_metadata(&abs).is_err() {
                    Err(format!("path does not exist: {}", abs.display()))
                } else {
                    let mut paths = read_config(&store);
                    let p = abs.to_string_lossy().into_owned();
                    if !paths.contains(&p) {
                        paths.push(p);
                    }
                    write_config(&store, &paths)?;
                    write_status(&store, None)?;
                    control::notify_refresh();
                    println!("ok: selected {}", abs.display());
                    Ok(0)
                }
            }
        }
        "remove" | "rm" => {
            store_dirs(&store);
            let p = absolute_path(Path::new(&rest.join(" "))).to_string_lossy().into_owned();
            let mut paths = read_config(&store);
            let before = paths.len();
            paths.retain(|x| x != &p && x != &rest.join(" "));
            write_config(&store, &paths)?;
            write_status(&store, None)?;
            control::notify_refresh();
            if paths.len() == before {
                Err(format!("not selected: {}", p))
            } else {
                println!("ok: removed {}", p);
                Ok(0)
            }
        }
        "paths" => {
            store_dirs(&store);
            let paths = read_config(&store);
            if paths.is_empty() {
                println!("(no selected paths)");
            } else {
                for p in paths {
                    println!("{}", p);
                }
            }
            Ok(0)
        }
        "snapshot" | "snap" => snapshot(&store, rest),
        "list" | "ls" => cmd_list(&store),
        "prune" => cmd_prune(&store, rest),
        "restore" => restore(&store, rest),
        "status" | "st" => cmd_status(&store),
        "remote" => {
            store_dirs(&store);
            if rest.first().map(|s| s.as_str()) == Some("set") {
                if rest.len() < 2 {
                    Err("usage: x5backup remote set <url> [branch]".into())
                } else {
                    let url = rest[1].clone();
                    let branch = rest.get(2).cloned().unwrap_or_else(|| "main".to_string());
                    write_remote(&store, &url, &branch)?;
                    write_status(&store, None)?;
                    control::notify_refresh();
                    println!("ok: remote {} branch {}", url, branch);
                    Ok(0)
                }
            } else {
                let (url, branch) = read_remote(&store);
                if url.is_empty() {
                    println!("(no remote; use: x5backup remote set <url> [branch])");
                } else {
                    println!("{} branch {}", url, branch);
                }
                Ok(0)
            }
        }
        "sync" => {
            let mut pull_only = false;
            let mut push_only = false;
            let mut rest2 = Vec::new();
            for a in rest {
                match a.as_str() {
                    "--pull" | "pull" => pull_only = true,
                    "--push" | "push" => push_only = true,
                    _ => rest2.push(a.clone()),
                }
            }
            if pull_only && push_only {
                Err("choose --pull or --push, not both".into())
            } else {
                cmd_sync(&store, &rest2, pull_only, push_only)
            }
        }
        "pull" => cmd_sync(&store, rest, true, false),
        "push" => cmd_sync(&store, rest, false, true),
        other => Err(format!("unknown command: {} (try: x5backup help)", other)),
    }})();
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("x5backup: {}", e);
            std::process::exit(1);
        }
    }
}
