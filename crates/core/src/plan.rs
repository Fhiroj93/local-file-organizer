use crate::{classify, rules::{self, Action}, scan::{self, FileInfo}, settings::Settings, Result};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::{Path, PathBuf}};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedMove {
    pub from: PathBuf,
    pub to: PathBuf,
    /// Destination folder relative to the root, with `/` separators.
    pub folder: String,
    pub reason: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub root: PathBuf,
    pub moves: Vec<PlannedMove>,
    /// Files that are already in place or were left alone.
    pub unchanged: usize,
}

impl Plan {
    /// Drops files that arrived recently. Used when tidying without a person watching.
    pub fn keep_older_than(&mut self, minutes: i64) {
        let before = self.moves.len();
        self.moves.retain(|m| std::fs::metadata(&m.from).ok().is_some_and(|d| {
            // A download keeps the server's modified time, so the creation time matters more.
            let newest = d.modified().ok().max(d.created().ok());
            newest.and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() as i64 >= minutes * 60)
        }));
        self.unchanged += before - self.moves.len();
    }
}

/// Folders this app creates at the top level. They are not re-sorted unless a rule says so.
fn own_folders(s: &Settings) -> Vec<String> {
    let mut v: Vec<String> = classify::all_folders().into_iter().map(String::from).collect();
    for r in &s.rules {
        if let Some(first) = rules::clean_folder(&r.destination).first() { if !first.contains('{') { v.push(first.clone()); } }
    }
    v
}

pub fn build(root: &Path, s: &Settings) -> Result<Plan> {
    let root = scan::check_root(root)?;
    let files = scan::scan(&root, s.include_subfolders, &own_folders(s))?;
    build_from(&root, &files, s)
}

pub fn build_from(root: &Path, files: &[FileInfo], s: &Settings) -> Result<Plan> {
    let compiled = rules::compile(&s.rules)?;
    let mut taken = Names::default();
    let mut moves = Vec::new();
    for f in files {
        let cat = classify::classify(&f.name);
        let rule = compiled.iter().find(|c| c.matches(f)).map(|c| c.rule());
        let (folder, reason, new_name) = match rule {
            Some(r) if r.action == Action::Leave => continue,
            Some(r) => {
                let name = if r.rename.trim().is_empty() { f.name.clone() } else {
                    let ext = classify::split_name(&f.name).1;
                    let stem = rules::fill(&r.rename, f, &cat.folder);
                    rules::clean_segment(&if ext.is_empty() { stem } else { format!("{stem}.{ext}") })
                };
                let dest = if r.destination.trim().is_empty() { "{category}" } else { &r.destination };
                (rules::fill(dest, f, &cat.folder), format!("Rule: {}", r.name), name)
            }
            None if s.skip_categories.contains(&cat.folder) => continue,
            None => (if s.group_by_year { format!("{}/{}", cat.folder, f.modified.format("%Y")) } else { cat.folder }, cat.reason, f.name.clone()),
        };
        let parts = rules::clean_folder(&folder);
        let dir = parts.iter().fold(root.to_path_buf(), |p, s| p.join(s));
        if dir.join(&new_name) == f.path { continue; }
        moves.push(PlannedMove { to: taken.free(&dir, &new_name), from: f.path.clone(), folder: parts.join("/"), reason, size: f.size });
    }
    moves.sort_by(|a, b| a.folder.cmp(&b.folder).then_with(|| a.from.cmp(&b.from)));
    Ok(Plan { root: root.into(), unchanged: files.len() - moves.len(), moves })
}

/// Hands out names that are free both on disk and within the plan. Case is ignored,
/// because Windows and macOS treat `A.txt` and `a.txt` as the same file.
#[derive(Default)]
pub struct Names { dirs: HashMap<PathBuf, HashSet<String>> }

impl Names {
    pub fn free(&mut self, dir: &Path, name: &str) -> PathBuf {
        let used = self.dirs.entry(dir.to_path_buf()).or_insert_with(|| {
            std::fs::read_dir(dir).map(|d| d.filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().to_lowercase())).collect()).unwrap_or_default()
        });
        let (stem, ext) = classify::split_name(name);
        let mut candidate = name.to_string();
        let mut n = 2;
        while !used.insert(candidate.to_lowercase()) {
            candidate = if ext.is_empty() { format!("{stem} ({n})") } else { format!("{stem} ({n}).{ext}") };
            n += 1;
        }
        dir.join(candidate)
    }
}
