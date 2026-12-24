//! Core of Local File Organizer. No user interface code lives here.
//!
//! Three promises, each covered by tests:
//! 1. Nothing moves until a [`Plan`](plan::PlannedMove) is applied.
//! 2. An existing file is never overwritten.
//! 3. Every move is written to a journal first, so it can be undone even after a crash.

pub mod apply;
pub mod classify;
pub mod duplicates;
pub mod plan;
pub mod rules;
pub mod scan;
pub mod settings;
pub mod stats;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0} is not a folder you can open")]
    NotAFolder(PathBuf),
    #[error("{0} is a system or home folder. Choose a folder inside it, such as Downloads")]
    Protected(PathBuf),
    #[error("{0} is outside the folder being organized")]
    OutsideRoot(PathBuf),
    #[error("The rule \"{0}\" has an invalid pattern: {1}")]
    BadRule(String, String),
    #[error("This clean-up was not found in the history")]
    UnknownRun,
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("Settings could not be read: {0}")]
    Json(#[from] serde_json::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> Error {
    let path = path.into();
    move |e| Error::Io(path, e)
}
