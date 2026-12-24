use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// The folder a file belongs in, and why. The reason is shown to the user.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub folder: String,
    pub reason: String,
}

const EXTENSIONS: &[(&str, &[&str])] = &[
    ("Images", &["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "svg", "ico", "raw", "cr2", "cr3", "nef", "arw", "dng"]),
    ("Videos", &["mp4", "mkv", "mov", "avi", "webm", "wmv", "flv", "m4v", "mpg", "mpeg", "3gp"]),
    ("Audio", &["mp3", "wav", "flac", "m4a", "aac", "ogg", "opus", "wma", "aiff"]),
    ("Documents", &["pdf", "doc", "docx", "odt", "rtf", "txt", "md", "pages", "tex"]),
    ("Spreadsheets", &["xls", "xlsx", "xlsm", "csv", "tsv", "ods", "numbers"]),
    ("Presentations", &["ppt", "pptx", "odp", "key"]),
    ("Books", &["epub", "mobi", "azw3", "djvu", "cbz", "cbr"]),
    ("Archives", &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "tgz", "zst"]),
    ("Installers", &["exe", "msi", "msix", "dmg", "pkg", "deb", "rpm", "appimage", "apk", "iso"]),
    ("Code", &["js", "ts", "tsx", "jsx", "py", "rs", "go", "java", "c", "cpp", "h", "cs", "php", "rb", "sh", "ps1", "sql", "html", "css", "json", "xml", "yaml", "yml", "ipynb", "toml"]),
    ("Design", &["psd", "ai", "fig", "xd", "sketch", "indd", "blend", "stl", "obj", "dwg"]),
    ("Fonts", &["ttf", "otf", "woff", "woff2"]),
];

/// Names say more than extensions. Checked in order, only for the listed kinds of file.
static NAMES: LazyLock<Vec<(&str, Regex, &[&str])>> = LazyLock::new(|| {
    let docs: &[&str] = &["Documents", "Images", "Spreadsheets", "Presentations"];
    // \b does not see "_" as a break, so separators are normalized to spaces before matching.
    let r = |s: &str| Regex::new(&format!("(?i){s}")).expect("built-in pattern");
    vec![
        ("Screenshots", r(r"\b(screen ?shot|screen ?capture|bildschirmfoto|captura de pantalla)\b"), &["Images"]),
        ("Invoices", r(r"\b(invoice|receipt|bill|order confirmation|tax invoice|payment advice|inv ?\d{2,})\b"), docs),
        ("Certificates", r(r"\b(certificate|certification|diploma|marksheet|mark sheet|transcript|degree)\b"), docs),
        ("Resumes", r(r"\b(resume|curriculum vitae|cv|cover letter)\b"), &["Documents"]),
        ("Bank and tax", r(r"\b(statement|payslip|salary slip|form ?16|itr|tax return|gstr?|passbook)\b"), docs),
        ("Tickets", r(r"\b(boarding pass|e ?ticket|ticket|itinerary|pnr|booking confirmation)\b"), docs),
        ("IDs", r(r"\b(aadhaa?r|passport|driving licen[cs]e|voter id|pan card)\b"), docs),
        ("Study materials", r(r"\b(lecture|notes|syllabus|assignment|homework|question paper|exam|chapter|tutorial|lab manual|module|unit) ?\d*\b"), &["Documents", "Presentations", "Spreadsheets", "Videos"]),
    ]
});

/// Every folder the organizer can create by itself.
pub fn all_folders() -> Vec<&'static str> {
    let mut v: Vec<_> = EXTENSIONS.iter().map(|e| e.0).chain(NAMES.iter().map(|n| n.0)).chain(["Other"]).collect();
    v.sort_unstable();
    v
}

pub fn kind_of(ext: &str) -> Option<&'static str> {
    let ext = ext.to_ascii_lowercase();
    EXTENSIONS.iter().find(|(_, list)| list.contains(&ext.as_str())).map(|(k, _)| *k)
}

pub fn split_name(name: &str) -> (&str, &str) {
    for double in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst"] {
        let cut = name.len().saturating_sub(double.len());
        if cut > 0 && name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(double) {
            return (&name[..cut], &name[cut + 1..]);
        }
    }
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i + 1..]),
        _ => (name, ""),
    }
}

pub fn classify(name: &str) -> Category {
    let (stem, ext) = split_name(name);
    let last = ext.rsplit('.').next().unwrap_or("");
    let Some(kind) = kind_of(last) else {
        let reason = if ext.is_empty() { "No file extension".into() } else { format!("Unknown type .{ext}") };
        return Category { folder: "Other".into(), reason };
    };
    let words = stem.replace(['_', '-', '.', '+', '(', ')'], " ");
    for (folder, pattern, kinds) in NAMES.iter() {
        if kinds.contains(&kind) {
            if let Some(m) = pattern.find(&words) {
                return Category { folder: (*folder).into(), reason: format!("Name contains \"{}\"", m.as_str().trim()) };
            }
        }
    }
    Category { folder: kind.into(), reason: format!(".{ext} file") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_beat_extensions() {
        for (name, folder) in [
            ("photo123.jpg", "Images"), ("resume.docx", "Resumes"), ("lecture.mp4", "Study materials"), ("certificate.pdf", "Certificates"),
            ("notes.pdf", "Study materials"), ("Screenshot 2026-01-02 at 10.11.png", "Screenshots"), ("INV-2026-001.pdf", "Invoices"),
            ("Tax_Invoice_Amazon.pdf", "Invoices"), ("backup.tar.gz", "Archives"), ("Bank-Statement-March.pdf", "Bank and tax"),
            ("setup.exe", "Installers"), ("mystery", "Other"), (".env", "Other"), ("thing.qqq", "Other"), ("song.MP3", "Audio"),
        ] {
            assert_eq!(classify(name).folder, folder, "{name}");
        }
    }
    #[test]
    fn avoids_words_inside_words() {
        for (name, folder) in [("billboard.jpg", "Images"), ("footnotes.pdf", "Documents"), ("invoice-parser.py", "Code"), ("example.pdf", "Documents"), ("unity.pdf", "Documents")] {
            assert_eq!(classify(name).folder, folder, "{name}");
        }
    }
    #[test]
    fn splits_names() {
        assert_eq!(split_name("a.tar.gz"), ("a", "tar.gz"));
        assert_eq!(split_name("héé.gz"), ("héé", "gz"));
        assert_eq!(split_name(".bashrc"), (".bashrc", ""));
    }
}
