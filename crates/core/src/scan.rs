use crate::{io, Error, Result};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
    pub modified: DateTime<Local>,
}

/// Files that another program is probably still writing.
const PARTIAL: &[&str] = &["crdownload", "part", "partial", "download", "opdownload", "tmp"];
/// A folder holding one of these is a project. Moving pieces out of it would break it.
const PROJECT_MARKERS: &[&str] = &[".git", "package.json", "Cargo.toml", "pyproject.toml", "pom.xml", "go.mod", ".venv", ".idea", "composer.json"];

pub fn is_hidden(e: &DirEntry) -> bool {
    let name = e.file_name().to_string_lossy();
    if name.starts_with('.') || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini") || name.eq_ignore_ascii_case("thumbs.db") {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_HIDDEN or FILE_ATTRIBUTE_SYSTEM
        if e.metadata().map(|m| m.file_attributes() & 0x6 != 0).unwrap_or(false) {
            return true;
        }
    }
    false
}

fn is_bundle(e: &DirEntry) -> bool {
    let name = e.file_name().to_string_lossy();
    e.file_type().is_dir() && (name == "node_modules" || [".app", ".photoslibrary", ".bundle"].iter().any(|s| name.ends_with(s)) || PROJECT_MARKERS.iter().any(|m| e.path().join(m).exists()))
}

/// Resolves the folder and refuses places where moving files could break the computer.
pub fn check_root(root: &Path) -> Result<PathBuf> {
    let real = std::fs::canonicalize(root).map_err(|_| Error::NotAFolder(root.into()))?;
    if !real.is_dir() {
        return Err(Error::NotAFolder(root.into()));
    }
    let plain = strip_verbatim(&real);
    let lower = plain.to_string_lossy().to_lowercase().replace('\\', "/");
    let win = ["windows", "program files", "program files (x86)", "programdata"];
    let is_home = dirs::home_dir().and_then(|h| std::fs::canonicalize(h).ok()).is_some_and(|h| h == real);
    let in_unix = !cfg!(windows) && is_unix_system(&lower);
    let in_win = cfg!(windows) && lower.split('/').nth(1).is_some_and(|d| win.contains(&d));
    if real.parent().is_none() || is_home || in_unix || in_win {
        return Err(Error::Protected(plain));
    }
    Ok(plain)
}

/// Expects a resolved path in lower case.
fn is_unix_system(path: &str) -> bool {
    // On macOS /etc and /var are links into /private, so the resolved path starts there.
    let path = match path.strip_prefix("/private") {
        Some("") => return true,
        Some(rest) if rest.starts_with('/') => rest,
        _ => path,
    };
    let inside = ["/etc", "/usr", "/bin", "/sbin", "/lib", "/boot", "/dev", "/proc", "/sys", "/system", "/library", "/applications", "/var/db", "/var/root", "/var/lib"];
    // Temporary folders live below /var on macOS and are fine to tidy, /var itself is not.
    path == "/var" || inside.iter().any(|p| path == *p || path.strip_prefix(p).is_some_and(|r| r.starts_with('/')))
}

/// Windows canonical paths start with \\?\, which other programs may not accept.
fn strip_verbatim(p: &Path) -> PathBuf {
    match p.to_str().and_then(|s| s.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

/// Lists ordinary files. Links are never followed. Unreadable entries are skipped.
pub fn scan(root: &Path, include_subfolders: bool, skip_folders: &[String]) -> Result<Vec<FileInfo>> {
    std::fs::read_dir(root).map_err(io(root))?;
    let depth = if include_subfolders { 32 } else { 1 };
    let walk = WalkDir::new(root).min_depth(1).max_depth(depth).follow_links(false).into_iter();
    let mut files: Vec<FileInfo> = walk
        .filter_entry(|e| !is_hidden(e) && !is_bundle(e) && !(e.depth() == 1 && e.file_type().is_dir() && skip_folders.iter().any(|s| e.file_name().to_string_lossy() == **s)))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| !e.path().extension().is_some_and(|x| PARTIAL.contains(&x.to_string_lossy().to_lowercase().as_str())))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some(FileInfo { name: e.file_name().to_string_lossy().into_owned(), path: e.into_path(), size: m.len(), modified: m.modified().ok()?.into() })
        })
        .collect();
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::is_unix_system;
    #[test]
    fn knows_system_folders_behind_macos_links() {
        for p in ["/private", "/private/etc", "/private/etc/ssh", "/private/var", "/private/var/db", "/etc", "/usr/lib", "/system/library"] { assert!(is_unix_system(p), "{p}"); }
        for p in ["/private/var/folders/ab/t/x", "/users/me/downloads", "/home/me/etc", "/privateer", "/etcetera", "/tmp/x"] { assert!(!is_unix_system(p), "{p}"); }
    }
}
