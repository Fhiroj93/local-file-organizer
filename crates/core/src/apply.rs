use crate::{io, plan::{Names, PlannedMove}, scan, Error, Result};
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, fs::{self, File, OpenOptions}, io::{BufRead, BufReader, Write}, path::{Component, Path, PathBuf}};

/// One line of the journal. Lines are only ever appended.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Entry {
    Start { root: PathBuf, at: DateTime<Local> },
    /// Written before the move happens.
    Move { from: PathBuf, to: PathBuf, size: u64 },
    Failed { from: PathBuf },
    CreatedDir { path: PathBuf },
    Undone { at: DateTime<Local> },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub run_id: String,
    pub moved: usize,
    pub failed: Vec<Failure>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Failure { pub path: PathBuf, pub error: String }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run { pub id: String, pub root: PathBuf, pub at: DateTime<Local>, pub files: usize, pub bytes: u64, pub undone: bool }

struct Journal { file: File, path: PathBuf }
impl Journal {
    fn write(&mut self, e: &Entry) -> Result<()> {
        let mut line = serde_json::to_vec(e)?;
        line.push(b'\n');
        self.file.write_all(&line).and_then(|_| self.file.sync_data()).map_err(io(&self.path))
    }
}

fn runs_dir(data: &Path) -> PathBuf { data.join("history") }

fn inside(root: &Path, p: &Path) -> bool {
    p.starts_with(root) && p != root && !p.components().any(|c| matches!(c, Component::ParentDir))
}

/// Moves files as planned. A failure on one file does not stop the others.
pub fn apply(data: &Path, root: &Path, moves: &[PlannedMove]) -> Result<Outcome> {
    let root = scan::check_root(root)?;
    // The list may come from a user interface, so it is checked again here.
    if let Some(bad) = moves.iter().flat_map(|m| [&m.from, &m.to]).find(|p| !inside(&root, p)) { return Err(Error::OutsideRoot(bad.clone())); }
    let dir = runs_dir(data);
    fs::create_dir_all(&dir).map_err(io(&dir))?;
    let base = Local::now().format("%Y%m%d-%H%M%S%3f").to_string();
    let (id, path, file) = (0..).find_map(|n| {
        let id = if n == 0 { base.clone() } else { format!("{base}-{n}") };
        let path = dir.join(format!("{id}.jsonl"));
        match OpenOptions::new().append(true).create_new(true).open(&path) {
            Ok(f) => Some(Ok((id, path, f))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
            Err(e) => Some(Err(io(&path)(e))),
        }
    }).expect("endless range")?;
    let mut journal = Journal { file, path };
    journal.write(&Entry::Start { root: root.clone(), at: Local::now() })?;

    let mut out = Outcome { run_id: id, ..Default::default() };
    let mut names = Names::default();
    for m in moves {
        let result = (|| -> Result<()> {
            let parent = m.to.parent().unwrap_or(&root);
            for d in missing_dirs(parent) {
                fs::create_dir(&d).map_err(io(&d))?;
                journal.write(&Entry::CreatedDir { path: d })?;
            }
            // Things may have changed since the preview, so pick the free name now.
            let to = names.free(parent, &m.to.file_name().unwrap_or_default().to_string_lossy());
            journal.write(&Entry::Move { from: m.from.clone(), to: to.clone(), size: m.size })?;
            move_file(&m.from, &to)
        })();
        match result {
            Ok(()) => out.moved += 1,
            Err(e) => {
                journal.write(&Entry::Failed { from: m.from.clone() })?;
                out.failed.push(Failure { path: m.from.clone(), error: e.to_string() });
            }
        }
    }
    Ok(out)
}

fn missing_dirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = p.ancestors().take_while(|a| !a.exists()).map(Path::to_path_buf).collect();
    v.reverse();
    v
}

/// Moves one file without ever replacing another.
fn move_file(from: &Path, to: &Path) -> Result<()> {
    let meta = fs::symlink_metadata(from).map_err(io(from))?;
    if !meta.is_file() { return Err(Error::Io(from.into(), std::io::Error::other("no longer an ordinary file"))); }
    // Claim the name first. This fails if anything is there, and closes the gap between checking and moving.
    OpenOptions::new().write(true).create_new(true).open(to).map_err(io(to))?;
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            // The destination is on another drive: copy, confirm the size, then remove the original.
            let copied = fs::copy(from, to).and_then(|n| {
                let f = OpenOptions::new().write(true).open(to)?;
                if let Ok(t) = meta.modified() { let _ = f.set_modified(t); }
                f.sync_all()?;
                if n == meta.len() { Ok(()) } else { Err(std::io::Error::other("the copy is incomplete")) }
            });
            match copied {
                Ok(()) => fs::remove_file(from).map_err(io(from)),
                Err(e) => { let _ = fs::remove_file(to); Err(io(from)(e)) }
            }
        }
        Err(e) => { let _ = fs::remove_file(to); Err(io(from)(e)) }
    }
}

fn read_run(path: &Path) -> Result<Vec<Entry>> {
    let f = File::open(path).map_err(|_| Error::UnknownRun)?;
    // A crash can leave half a line at the end. It describes a move that never started.
    Ok(BufReader::new(f).lines().map_while(|l| l.ok()).filter_map(|l| serde_json::from_str(&l).ok()).collect())
}

pub fn history(data: &Path) -> Result<Vec<Run>> {
    let Ok(dir) = fs::read_dir(runs_dir(data)) else { return Ok(vec![]) };
    let mut runs: Vec<Run> = dir.filter_map(|e| {
        let path = e.ok()?.path();
        if path.extension()? != "jsonl" { return None; }
        let entries = read_run(&path).ok()?;
        let Some(Entry::Start { root, at }) = entries.first().cloned() else { return None };
        let failed: Vec<&PathBuf> = entries.iter().filter_map(|e| if let Entry::Failed { from } = e { Some(from) } else { None }).collect();
        let sizes: Vec<u64> = entries.iter().filter_map(|e| match e { Entry::Move { from, size, .. } if !failed.contains(&from) => Some(*size), _ => None }).collect();
        Some(Run { id: path.file_stem()?.to_string_lossy().into_owned(), root, at, files: sizes.len(), bytes: sizes.iter().sum(), undone: entries.iter().any(|e| matches!(e, Entry::Undone { .. })) })
    }).filter(|r| r.files > 0).collect();
    runs.sort_by(|a, b| b.at.cmp(&a.at));
    Ok(runs)
}

/// Puts files back. If something now occupies the old place, the file returns under a numbered name.
pub fn undo(data: &Path, run_id: &str) -> Result<Outcome> {
    if run_id.is_empty() || !run_id.chars().all(|c| c.is_ascii_digit() || c == '-') { return Err(Error::UnknownRun); }
    let path = runs_dir(data).join(format!("{run_id}.jsonl"));
    let entries = read_run(&path)?;
    let mut out = Outcome { run_id: run_id.into(), ..Default::default() };
    if entries.iter().any(|e| matches!(e, Entry::Undone { .. })) { return Ok(out); }
    let failed: HashMap<&PathBuf, ()> = entries.iter().filter_map(|e| if let Entry::Failed { from } = e { Some((from, ())) } else { None }).collect();
    let mut names = Names::default();
    for e in entries.iter().rev() {
        let Entry::Move { from, to, size } = e else { continue };
        if failed.contains_key(from) { continue; }
        // Logged but interrupted before it happened: the file never left.
        if from.exists() && !to.exists() { continue; }
        // Interrupted after claiming the name: remove the empty placeholder.
        if from.exists() && *size > 0 && fs::metadata(to).is_ok_and(|m| m.len() == 0) { let _ = fs::remove_file(to); continue; }
        let result = (|| -> Result<()> {
            let parent = from.parent().ok_or(Error::UnknownRun)?;
            fs::create_dir_all(parent).map_err(io(parent))?;
            move_file(to, &names.free(parent, &from.file_name().unwrap_or_default().to_string_lossy()))
        })();
        match result { Ok(()) => out.moved += 1, Err(e) => out.failed.push(Failure { path: to.clone(), error: e.to_string() }) }
    }
    for e in entries.iter().rev() {
        // Only succeeds on empty folders, so anything added since then is kept.
        if let Entry::CreatedDir { path } = e { let _ = fs::remove_dir(path); }
    }
    // Leave the run open if something could not be restored, so it can be tried again.
    if out.failed.is_empty() {
        let file = OpenOptions::new().append(true).open(&path).map_err(io(&path))?;
        Journal { file, path }.write(&Entry::Undone { at: Local::now() })?;
    }
    Ok(out)
}
