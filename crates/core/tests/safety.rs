use organizer_core::{apply, duplicates, plan, rules::{Action, Rule}, scan, settings::Settings, stats, Error};
use std::{fs, path::Path};
use tempfile::TempDir;

fn setup(files: &[(&str, &str)]) -> (TempDir, TempDir) {
    let (root, data) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    for (p, body) in files {
        let p = root.path().join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, body).unwrap();
    }
    (root, data)
}
fn tree(root: &Path) -> Vec<(String, String)> {
    let mut v: Vec<_> = walk(root).into_iter().map(|p| (p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), fs::read_to_string(&p).unwrap())).collect();
    v.sort();
    v
}
fn walk(d: &Path) -> Vec<std::path::PathBuf> {
    fs::read_dir(d).unwrap().flat_map(|e| { let p = e.unwrap().path(); if p.is_dir() { walk(&p) } else { vec![p] } }).collect()
}
fn dirs(d: &Path) -> usize { fs::read_dir(d).unwrap().filter(|e| e.as_ref().unwrap().path().is_dir()).count() }

#[test]
fn preview_changes_nothing_then_apply_then_undo_restores_everything() {
    let (root, data) = setup(&[("invoice.pdf", "1"), ("photo123.jpg", "2"), ("resume.docx", "3"), ("lecture.mp4", "4"), ("unknown.zzz", "5"), ("movie.mp4.crdownload", "6"), ("sub/keep.txt", "7")]);
    let before = tree(root.path());
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    assert_eq!(tree(root.path()), before);
    assert_eq!(p.moves.len(), 4);
    let out = apply::apply(data.path(), root.path(), &p.moves).unwrap();
    assert_eq!((out.moved, out.failed.len()), (4, 0));
    let after = tree(root.path());
    for f in ["Invoices/invoice.pdf", "Images/photo123.jpg", "Resumes/resume.docx", "Study materials/lecture.mp4", "unknown.zzz", "movie.mp4.crdownload", "sub/keep.txt"] {
        assert!(after.iter().any(|(n, _)| n == f), "{f} missing");
    }
    assert!(plan::build(root.path(), &Settings::default()).unwrap().moves.is_empty(), "a second run has nothing to do");
    assert_eq!(apply::history(data.path()).unwrap()[0].files, 4);
    assert_eq!(apply::undo(data.path(), &out.run_id).unwrap().moved, 4);
    assert_eq!(tree(root.path()), before);
    assert_eq!(dirs(root.path()), 1, "folders that were created are gone");
    assert!(apply::history(data.path()).unwrap()[0].undone);
    assert_eq!(apply::undo(data.path(), &out.run_id).unwrap().moved, 0, "undo runs once");
}

#[test]
fn never_overwrites() {
    let (root, data) = setup(&[("a.jpg", "new"), ("Images/a.jpg", "old"), ("Images/A (2).JPG", "older")]);
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    // Simulate a file that appears between the preview and the move.
    fs::write(root.path().join("Images/a (3).jpg"), "surprise").unwrap();
    apply::apply(data.path(), root.path(), &p.moves).unwrap();
    let mut bodies: Vec<_> = tree(root.path()).into_iter().map(|x| x.1).collect();
    bodies.sort();
    assert_eq!(bodies, ["new", "old", "older", "surprise"]);
}

#[test]
fn undo_keeps_files_added_later() {
    let (root, data) = setup(&[("a.jpg", "a")]);
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    let run = apply::apply(data.path(), root.path(), &p.moves).unwrap();
    fs::write(root.path().join("a.jpg"), "someone else").unwrap();
    fs::write(root.path().join("Images/later.jpg"), "later").unwrap();
    apply::undo(data.path(), &run.run_id).unwrap();
    let t = tree(root.path());
    assert!(t.contains(&("a.jpg".into(), "someone else".into())) && t.contains(&("a (2).jpg".into(), "a".into())) && t.contains(&("Images/later.jpg".into(), "later".into())));
}

#[test]
fn a_missing_file_does_not_stop_the_rest() {
    let (root, data) = setup(&[("a.jpg", "a"), ("b.jpg", "b")]);
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    fs::remove_file(root.path().join("a.jpg")).unwrap();
    let out = apply::apply(data.path(), root.path(), &p.moves).unwrap();
    assert_eq!((out.moved, out.failed.len()), (1, 1));
    assert_eq!(tree(root.path()), vec![("Images/b.jpg".to_string(), "b".to_string())], "no empty placeholder is left");
    assert_eq!(apply::undo(data.path(), &out.run_id).unwrap().failed.len(), 0);
}

#[test]
fn undo_survives_a_crash_in_the_middle() {
    let (root, data) = setup(&[("a.jpg", "a"), ("b.jpg", "b")]);
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    let run = apply::apply(data.path(), root.path(), &p.moves).unwrap();
    // As if the app died after logging b's move but before doing it, with a half-written line.
    fs::rename(root.path().join("Images/b.jpg"), root.path().join("b.jpg")).unwrap();
    let j = data.path().join("history").join(format!("{}.jsonl", run.run_id));
    let mut s = fs::read_to_string(&j).unwrap(); s.push_str("{\"type\":\"move\",\"fr"); fs::write(&j, s).unwrap();
    assert!(apply::undo(data.path(), &run.run_id).unwrap().failed.is_empty());
    assert_eq!(tree(root.path()).len(), 2);
    assert!(root.path().join("a.jpg").exists());
}

#[test]
fn undo_clears_a_placeholder_left_by_a_crash() {
    let (root, data) = setup(&[("a.jpg", "a")]);
    let p = plan::build(root.path(), &Settings::default()).unwrap();
    let run = apply::apply(data.path(), root.path(), &p.moves).unwrap();
    fs::rename(root.path().join("Images/a.jpg"), root.path().join("a.jpg")).unwrap();
    fs::write(root.path().join("Images/a.jpg"), "").unwrap();
    apply::undo(data.path(), &run.run_id).unwrap();
    assert_eq!(tree(root.path()), vec![("a.jpg".to_string(), "a".to_string())]);
}

#[test]
fn refuses_paths_outside_the_folder() {
    let (root, data) = setup(&[("a.jpg", "a")]);
    let mut p = plan::build(root.path(), &Settings::default()).unwrap();
    p.moves[0].to = root.path().join("../escaped.jpg");
    assert!(matches!(apply::apply(data.path(), root.path(), &p.moves), Err(Error::OutsideRoot(_))));
    assert!(matches!(apply::undo(data.path(), "../../etc/passwd"), Err(Error::UnknownRun)));
}

#[test]
fn refuses_system_folders() {
    assert!(matches!(scan::check_root(&dirs_home()), Err(Error::Protected(_))));
    #[cfg(unix)]
    for p in ["/", "/usr", "/etc"] { assert!(matches!(scan::check_root(Path::new(p)), Err(Error::Protected(_))), "{p}"); }
    assert!(matches!(scan::check_root(Path::new("/definitely/not/here")), Err(Error::NotAFolder(_))));
}
fn dirs_home() -> std::path::PathBuf { std::env::home_dir().unwrap() }

#[test]
fn rules_come_first_and_cannot_escape() {
    let (root, data) = setup(&[("report.pdf", "1"), ("secret.pdf", "2"), ("x.log", "3"), ("CON.txt", "4")]);
    filetime::set_file_mtime(root.path().join("report.pdf"), filetime::FileTime::from_unix_time(1_700_000_000, 0)).unwrap();
    let rule = |name: &str, m: &str, dest: &str| Rule { name: name.into(), enabled: true, name_matches: m.into(), destination: dest.into(), ..Default::default() };
    let s = Settings { rules: vec![
        Rule { action: Action::Leave, ..rule("keep", "secret*", "") },
        Rule { rename: "{date} {name}".into(), ..rule("reports", "report", "../../Work/{year}") },
        Rule { extensions: vec![".LOG".into()], ..rule("logs", "", "Logs") },
        rule("empty rule does nothing", "", "Trap"),
    ], ..Default::default() };
    let p = plan::build(root.path(), &s).unwrap();
    apply::apply(data.path(), root.path(), &p.moves).unwrap();
    let names: Vec<_> = tree(root.path()).into_iter().map(|x| x.0).collect();
    assert!(names.contains(&"Work/2023/2023-11-14 report.pdf".to_string()) || names.contains(&"Work/2023/2023-11-15 report.pdf".to_string()), "{names:?}");
    assert!(names.contains(&"secret.pdf".to_string()) && names.contains(&"Logs/x.log".to_string()));
    assert!(!names.iter().any(|n| n.starts_with("Trap")));
}

#[test]
fn leaves_projects_and_hidden_files_alone() {
    let (root, _) = setup(&[("app/package.json", "{}"), ("app/logo.png", "x"), (".hidden.jpg", "x"), ("holiday/pic.jpg", "x")]);
    let p = plan::build(root.path(), &Settings { include_subfolders: true, ..Default::default() }).unwrap();
    assert_eq!(p.moves.len(), 1);
    assert!(p.moves[0].from.ends_with("pic.jpg"));
}

#[test]
fn finds_true_duplicates_only() {
    let big = "x".repeat(70_000);
    let (root, _) = setup(&[("a.txt", "same"), ("sub/a (1).txt", "same"), ("b.txt", "diff"), ("big1", &(big.clone() + "1")), ("big2", &(big.clone() + "2")), ("big3", &(big + "1")), ("e1", ""), ("e2", "")]);
    let g = duplicates::find(root.path()).unwrap();
    assert_eq!(g.len(), 2);
    let small = g.iter().find(|g| g.size == 4).unwrap();
    assert!(small.files[0].path.ends_with("a.txt"), "the original is suggested to keep");
    let all: Vec<_> = small.files.iter().map(|f| f.path.clone()).collect();
    assert!(duplicates::trash(root.path(), small, &all).is_err(), "never removes every copy");
    fs::write(&small.files[1].path, "edit").unwrap();
    assert!(duplicates::trash(root.path(), small, &all[1..]).is_err(), "never removes a file that changed");
}

#[test]
fn measures_storage() {
    let (root, _) = setup(&[("a.jpg", "12345"), ("deep/b.pdf", "123")]);
    filetime::set_file_mtime(root.path().join("a.jpg"), filetime::FileTime::from_unix_time(1_500_000_000, 0)).unwrap();
    let s = stats::collect(root.path()).unwrap();
    assert_eq!((s.files, s.bytes, s.stale_bytes, s.by_kind[0].kind.as_str()), (2, 8, 5, "Images"));
}
