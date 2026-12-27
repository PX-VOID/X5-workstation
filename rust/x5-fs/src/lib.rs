//! Shared file operations layer for X5's GUI file panel and TUI file manager.
//! Zero external dependencies (pure std) so both targets share identical semantics
//! and binary size stays minimal.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub mtime: i64,
}

impl Entry {
    pub fn kind_char(&self) -> char {
        if self.is_dir {
            'd'
        } else if self.is_symlink {
            'l'
        } else {
            'f'
        }
    }
}

pub fn validate_name(name: &str) -> Result<&str, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("name cannot be empty".into());
    }
    if trimmed == "." || trimmed == ".." {
        return Err("invalid name".into());
    }
    if trimmed.contains('/') || trimmed.contains('\0') {
        return Err("name cannot contain '/' or NUL".into());
    }
    Ok(trimmed)
}

pub fn list_dir(path: &Path, show_hidden: bool) -> Result<Vec<Entry>, String> {
    let rd = fs::read_dir(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut out = Vec::new();
    for item in rd {
        let de = match item {
            Ok(d) => d,
            Err(_) => continue,
        };
        let name = de.file_name().to_string_lossy().into_owned();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        let lmeta = match fs::symlink_metadata(de.path()) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_symlink = lmeta.file_type().is_symlink();
        let (is_dir, size, mtime_sys) = if is_symlink {
            match fs::metadata(de.path()) {
                Ok(m) => (m.is_dir(), m.len(), m.modified().ok()),
                Err(_) => (false, lmeta.len(), lmeta.modified().ok()),
            }
        } else {
            (lmeta.is_dir(), lmeta.len(), lmeta.modified().ok())
        };
        let mtime = mtime_sys
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        out.push(Entry {
            name,
            is_dir,
            is_symlink,
            size,
            mtime,
        });
    }
    out.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(out)
}

pub fn make_dir(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let clean = validate_name(name)?;
    let target = parent.join(clean);
    if target.exists() {
        return Err(format!("already exists: {}", clean));
    }
    fs::create_dir_all(&target).map_err(|e| format!("mkdir {}: {}", clean, e))?;
    Ok(target)
}

pub fn rename_entry(src: &Path, new_name: &str) -> Result<PathBuf, String> {
    let clean = validate_name(new_name)?;
    let parent = src
        .parent()
        .ok_or_else(|| "cannot rename root directory".to_string())?;
    let dst = parent.join(clean);
    if src == dst {
        return Ok(dst);
    }
    if dst.exists() {
        return Err(format!("already exists: {}", clean));
    }
    fs::rename(src, &dst).map_err(|e| format!("rename: {}", e))?;
    Ok(dst)
}

pub fn remove_entry(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path).map_err(|e| format!("delete dir: {}", e))
    } else {
        fs::remove_file(path).map_err(|e| format!("delete: {}", e))
    }
}

fn copy_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(src).map_err(|e| format!("stat {}: {}", src.display(), e))?;
    if meta.file_type().is_symlink() {
        let target = fs::read_link(src).map_err(|e| format!("readlink: {}", e))?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(&target, dst).map_err(|e| format!("symlink: {}", e))?;
        #[cfg(not(unix))]
        let _ = target;
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {}", dst.display(), e))?;
        for item in fs::read_dir(src).map_err(|e| format!("readdir: {}", e))? {
            let de = item.map_err(|e| format!("readdir entry: {}", e))?;
            copy_recursive(&de.path(), &dst.join(de.file_name()))?;
        }
        return Ok(());
    }
    if let Some(p) = dst.parent() {
        if !p.exists() {
            fs::create_dir_all(p).map_err(|e| format!("mkdir parent: {}", e))?;
        }
    }
    fs::copy(src, dst).map_err(|e| format!("copy {}: {}", src.display(), e))?;
    Ok(())
}

fn check_not_into_self(src: &Path, dst: &Path) -> Result<(), String> {
    if let (Ok(cs), Ok(parent)) = (
        fs::canonicalize(src),
        dst.parent().map(fs::canonicalize).unwrap_or(Err(std::io::Error::from_raw_os_error(0))),
    ) {
        if cs.is_dir() && parent.starts_with(&cs) {
            return Err("cannot copy/move directory into itself".into());
        }
    }
    Ok(())
}

pub fn unique_dest(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let mut n = 1usize;
    loop {
        let p = dir.join(format!("{}-{}{}", stem, n, ext));
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

pub fn copy_entry(src: &Path, dst_dir: &Path, new_name: Option<&str>) -> Result<PathBuf, String> {
    if !src.exists() && fs::symlink_metadata(src).is_err() {
        return Err(format!("not found: {}", src.display()));
    }
    if !dst_dir.is_dir() {
        return Err(format!("destination is not a directory: {}", dst_dir.display()));
    }
    let base_name = match new_name {
        Some(n) if !n.trim().is_empty() => validate_name(n)?.to_string(),
        _ => src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| "invalid source name".to_string())?,
    };
    let mut dst = dst_dir.join(&base_name);
    if dst.exists() {
        dst = unique_dest(dst_dir, &base_name);
    }
    check_not_into_self(src, &dst)?;
    copy_recursive(src, &dst)?;
    Ok(dst)
}

pub fn move_entry(src: &Path, dst_dir: &Path, new_name: Option<&str>) -> Result<PathBuf, String> {
    if !src.exists() && fs::symlink_metadata(src).is_err() {
        return Err(format!("not found: {}", src.display()));
    }
    if !dst_dir.is_dir() {
        return Err(format!("destination is not a directory: {}", dst_dir.display()));
    }
    let base_name = match new_name {
        Some(n) if !n.trim().is_empty() => validate_name(n)?.to_string(),
        _ => src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(|| "invalid source name".to_string())?,
    };
    let mut dst = dst_dir.join(&base_name);
    if let (Ok(cs), Ok(cd)) = (fs::canonicalize(src), fs::canonicalize(&dst)) {
        if cs == cd {
            return Ok(dst);
        }
    }
    if dst.exists() {
        dst = unique_dest(dst_dir, &base_name);
    }
    check_not_into_self(src, &dst)?;
    if fs::rename(src, &dst).is_ok() {
        return Ok(dst);
    }
    copy_recursive(src, &dst)?;
    remove_entry(src)?;
    Ok(dst)
}

pub fn parent_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("/"),
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if bytes < 1024 * 1024 {
        format!("{:.1} K", bytes as f64 / 1024.0)
    } else if bytes < 1024 * 1024 * 1024 {
        format!("{:.1} M", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} G", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

/// Compact UTC date-time string `YYYY-MM-DD HH:MM` with zero external crates.
pub fn format_mtime(epoch_secs: i64) -> String {
    if epoch_secs <= 0 {
        return String::from("-");
    }
    let days = epoch_secs.div_euclid(86_400);
    let secs_of_day = epoch_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let min = (secs_of_day % 3600) / 60;
    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", y, m, d, hour, min)
}

pub fn tsv_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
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

#[allow(dead_code)]
fn _keep_system_time_used(_: SystemTime) {}
