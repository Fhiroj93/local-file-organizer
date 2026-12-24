use crate::{io, scan::{self, FileInfo}, Error, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, HashMap}, fs::File, io::Read, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub hash: String,
    pub size: u64,
    /// The first file is the suggested one to keep.
    pub files: Vec<FileInfo>,
}

const HEAD: usize = 64 * 1024;

fn hash(path: &Path, limit: Option<usize>) -> std::io::Result<[u8; 32]> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut left = limit.unwrap_or(usize::MAX);
    while left > 0 {
        let want = buf.len().min(left);
        let n = f.read(&mut buf[..want])?;
        if n == 0 { break; }
        h.update(&buf[..n]);
        left -= n;
    }
    Ok(h.finalize().into())
}

/// Two names for one file on disk are not duplicates: deleting one frees nothing.
#[cfg(unix)]
fn identity(p: &Path) -> Option<(u64, u64)> { use std::os::unix::fs::MetadataExt; std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino())) }
#[cfg(not(unix))]
fn identity(_: &Path) -> Option<(u64, u64)> { None }

/// Narrows by size, then by the first 64 KB, and only then reads whole files.
pub fn find(root: &Path) -> Result<Vec<DuplicateGroup>> {
    let root = scan::check_root(root)?;
    let mut by_size: HashMap<u64, Vec<FileInfo>> = HashMap::new();
    let mut seen = std::collections::HashSet::new();
    for f in scan::scan(&root, true, &[])? {
        if f.size == 0 || identity(&f.path).is_some_and(|i| !seen.insert(i)) { continue; }
        by_size.entry(f.size).or_default().push(f);
    }
    let regroup = |files: Vec<FileInfo>, limit: Option<usize>| -> Vec<([u8; 32], Vec<FileInfo>)> {
        let mut m: BTreeMap<[u8; 32], Vec<FileInfo>> = BTreeMap::new();
        for f in files { if let Ok(h) = hash(&f.path, limit) { m.entry(h).or_default().push(f); } }
        m.into_iter().filter(|(_, v)| v.len() > 1).collect()
    };
    let mut groups: Vec<DuplicateGroup> = by_size.into_par_iter().filter(|(_, v)| v.len() > 1).flat_map_iter(|(size, files)| {
        let first = regroup(files, Some(HEAD));
        let full = if size as usize <= HEAD { first } else { first.into_iter().flat_map(|(_, v)| regroup(v, None)).collect() };
        full.into_iter().map(move |(h, mut files)| {
            files.sort_by_key(|f| (looks_like_copy(&f.name), f.modified, f.path.components().count()));
            DuplicateGroup { hash: h.iter().map(|b| format!("{b:02x}")).collect(), size, files }
        }).collect::<Vec<_>>()
    }).collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.size * (g.files.len() as u64 - 1)));
    Ok(groups)
}

fn looks_like_copy(name: &str) -> bool {
    let stem = crate::classify::split_name(name).0.to_lowercase();
    stem.contains("copy") || (stem.ends_with(')') && stem.rfind('(').is_some_and(|i| stem[i + 1..stem.len() - 1].chars().all(|c| c.is_ascii_digit())))
}

/// Sends files to the Recycle Bin or Trash. Each one must still have an identical copy that stays.
pub fn trash(root: &Path, group: &DuplicateGroup, remove: &[PathBuf]) -> Result<usize> {
    let root = scan::check_root(root)?;
    let keep: Vec<&FileInfo> = group.files.iter().filter(|f| !remove.contains(&f.path)).collect();
    let refuse = |m: &str| Error::Io(root.clone(), std::io::Error::other(m.to_string()));
    let original = keep.iter().find_map(|f| hash(&f.path, None).ok()).ok_or_else(|| refuse("at least one copy must stay"))?;
    for p in remove {
        if !p.starts_with(&root) || !group.files.iter().any(|f| &f.path == p) { return Err(Error::OutsideRoot(p.clone())); }
        if hash(p, None).map_err(io(p))? != original { return Err(refuse("a file changed since the scan. Scan again")); }
    }
    trash::delete_all(remove).map_err(|e| refuse(&e.to_string()))?;
    Ok(remove.len())
}
