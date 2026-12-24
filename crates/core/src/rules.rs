use crate::{classify, scan::FileInfo, Error, Result};
use chrono::Local;
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};

/// A user rule. All filled-in conditions must match. The first matching rule wins.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rule {
    pub name: String,
    pub enabled: bool,
    /// Without the dot. Empty means any.
    pub extensions: Vec<String>,
    /// Plain text, with `*` and `?` as wildcards. Not case sensitive.
    pub name_matches: String,
    pub larger_than_mb: Option<f64>,
    pub older_than_days: Option<i64>,
    pub action: Action,
    /// Folder template, for example `Documents/{year}`.
    pub destination: String,
    /// Name template, for example `{date} {name}`. Empty keeps the name.
    pub rename: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    #[default]
    Move,
    Leave,
}

pub struct Compiled<'a> {
    rule: &'a Rule,
    pattern: Option<Regex>,
}

pub fn compile(rules: &[Rule]) -> Result<Vec<Compiled<'_>>> {
    rules.iter().filter(|r| r.enabled).map(|rule| {
        let text = rule.name_matches.trim();
        let pattern = if text.is_empty() { None } else {
            let escaped = regex::escape(text).replace(r"\*", ".*").replace(r"\?", ".");
            // Without wildcards the text may appear anywhere in the name.
            let full = if text.contains(['*', '?']) { format!("^{escaped}$") } else { escaped };
            Some(RegexBuilder::new(&full).case_insensitive(true).build().map_err(|e| Error::BadRule(rule.name.clone(), e.to_string()))?)
        };
        Ok(Compiled { rule, pattern })
    }).collect()
}

impl<'a> Compiled<'a> {
    pub fn matches(&self, f: &FileInfo) -> bool {
        let r = self.rule;
        let ext = classify::split_name(&f.name).1.to_lowercase();
        let has_condition = !r.extensions.is_empty() || self.pattern.is_some() || r.larger_than_mb.is_some() || r.older_than_days.is_some();
        has_condition
            && (r.extensions.is_empty() || r.extensions.iter().any(|e| e.trim().trim_start_matches('.').eq_ignore_ascii_case(&ext)))
            && self.pattern.as_ref().is_none_or(|p| p.is_match(&f.name))
            && r.larger_than_mb.is_none_or(|mb| f.size as f64 > mb * 1_048_576.0)
            && r.older_than_days.is_none_or(|d| (Local::now() - f.modified).num_days() >= d)
    }
    pub fn rule(&self) -> &'a Rule { self.rule }
}

/// Fills in `{year}`, `{month}`, `{day}`, `{date}`, `{ext}`, `{category}` and `{name}`.
pub fn fill(template: &str, f: &FileInfo, category: &str) -> String {
    let (stem, ext) = classify::split_name(&f.name);
    let d = f.modified;
    template
        .replace("{year}", &d.format("%Y").to_string()).replace("{month}", &d.format("%m").to_string()).replace("{day}", &d.format("%d").to_string())
        .replace("{date}", &d.format("%Y-%m-%d").to_string()).replace("{ext}", &ext.to_lowercase()).replace("{category}", category)
        // Last, so a file called "{year}.txt" is not expanded.
        .replace("{name}", stem)
}

/// Makes one path segment valid on Windows, macOS and Linux.
pub fn clean_segment(s: &str) -> String {
    let mut out: String = s.chars().map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    while out.ends_with(['.', ' ']) { out.pop(); }
    let out = out.trim_start().to_string();
    let base = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.ends_with(|c: char| c.is_ascii_digit()));
    if out.is_empty() { "_".into() } else if reserved { format!("_{out}") } else { out }
}

/// Turns a folder template into safe relative segments. `..` and absolute paths cannot escape.
pub fn clean_folder(s: &str) -> Vec<String> {
    s.split(['/', '\\']).map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != "..").map(clean_segment).collect()
}
