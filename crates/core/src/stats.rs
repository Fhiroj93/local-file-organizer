use crate::{classify, scan::{self, FileInfo}, Result};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Share { pub kind: String, pub files: usize, pub bytes: u64 }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub root: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub by_kind: Vec<Share>,
    pub largest: Vec<FileInfo>,
    /// Not changed for a year or more, biggest first.
    pub stale: Vec<FileInfo>,
    pub stale_bytes: u64,
}

pub fn collect(root: &Path) -> Result<Stats> {
    let root = scan::check_root(root)?;
    let mut files = scan::scan(&root, true, &[])?;
    let mut kinds: HashMap<&str, (usize, u64)> = HashMap::new();
    for f in &files {
        let ext = classify::split_name(&f.name).1;
        let k = kinds.entry(classify::kind_of(ext.rsplit('.').next().unwrap_or("")).unwrap_or("Other")).or_default();
        k.0 += 1;
        k.1 += f.size;
    }
    let mut by_kind: Vec<Share> = kinds.into_iter().map(|(k, (files, bytes))| Share { kind: k.into(), files, bytes }).collect();
    by_kind.sort_by_key(|s| std::cmp::Reverse(s.bytes));
    files.sort_by_key(|f| std::cmp::Reverse(f.size));
    let now = Local::now();
    let old: Vec<&FileInfo> = files.iter().filter(|f| (now - f.modified).num_days() >= 365).collect();
    Ok(Stats { root, files: files.len(), bytes: files.iter().map(|f| f.size).sum(), by_kind, stale_bytes: old.iter().map(|f| f.size).sum(), stale: old.into_iter().take(100).cloned().collect(), largest: files.iter().take(50).cloned().collect() })
}
