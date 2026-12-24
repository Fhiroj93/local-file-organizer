use crate::{io, rules::Rule, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub rules: Vec<Rule>,
    pub include_subfolders: bool,
    /// Adds a year folder inside each category.
    pub group_by_year: bool,
    /// Categories to leave where they are.
    pub skip_categories: Vec<String>,
    /// Keep-tidy mode ignores files newer than this, so a fresh download stays put for a while.
    pub min_age_minutes: i64,
}
impl Default for Settings {
    fn default() -> Self {
        Self { rules: vec![], include_subfolders: false, group_by_year: false, skip_categories: vec!["Other".into()], min_age_minutes: 60 }
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("ORGANIZER_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("local-file-organizer"))
}

pub fn load(dir: &Path) -> Result<Settings> {
    match std::fs::read_to_string(dir.join("settings.json")) {
        Ok(s) => Ok(serde_json::from_str(&s)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(io(dir.join("settings.json"))(e)),
    }
}

pub fn save(dir: &Path, s: &Settings) -> Result<()> {
    crate::rules::compile(&s.rules)?;
    std::fs::create_dir_all(dir).map_err(io(dir))?;
    let tmp = dir.join("settings.json.new");
    std::fs::write(&tmp, serde_json::to_string_pretty(s)?).map_err(io(&tmp))?;
    std::fs::rename(&tmp, dir.join("settings.json")).map_err(io(&tmp))
}
