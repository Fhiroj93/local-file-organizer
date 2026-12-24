use clap::{Parser, Subcommand};
use organizer_core::{apply, duplicates, plan, settings, stats, Error};
use std::{io::{IsTerminal, Write}, path::PathBuf, process::ExitCode, time::Duration};

/// Organize a messy folder. Nothing moves until you agree, and every clean-up can be undone.
#[derive(Parser)]
#[command(version)]
struct Cli { #[command(subcommand)] command: Command }

#[derive(Subcommand)]
enum Command {
    /// Show what would move. Changes nothing.
    Preview { folder: PathBuf, #[arg(short, long)] subfolders: bool, /** Print JSON for scripts */ #[arg(long)] json: bool },
    /// Move files into folders after asking
    Run { folder: PathBuf, #[arg(short, long)] subfolders: bool, /** Don't ask first */ #[arg(short, long)] yes: bool },
    /// Undo the latest clean-up, or the one with this id
    Undo { id: Option<String> },
    /// List past clean-ups
    History,
    /// List identical files. Changes nothing.
    Duplicates { folder: PathBuf, #[arg(long)] json: bool },
    /// Show what takes up space
    Storage { folder: PathBuf },
    /// Keep a folder tidy until you press Ctrl+C
    Watch { folder: PathBuf, /** Seconds between checks */ #[arg(long, default_value_t = 60)] every: u64 },
}

pub fn human(b: u64) -> String {
    let (mut v, mut u) = (b as f64, 0);
    while v >= 1024.0 && u < 4 { v /= 1024.0; u += 1; }
    if u == 0 { format!("{b} B") } else { format!("{v:.1} {}", ["B", "KB", "MB", "GB", "TB"][u]) }
}

fn print_plan(p: &plan::Plan) {
    let mut folder = "";
    for m in &p.moves {
        if m.folder != folder { folder = &m.folder; println!("\n{folder}/"); }
        println!("  {}  ({})", m.from.strip_prefix(&p.root).unwrap_or(&m.from).display(), m.reason);
    }
    println!("\n{} files to move, {} left where they are.", p.moves.len(), p.unchanged);
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(code) => code,
        Err(e) => { eprintln!("Error: {e}"); ExitCode::FAILURE }
    }
}

fn report(o: &apply::Outcome, verb: &str) -> ExitCode {
    println!("{verb} {} files.", o.moved);
    for f in &o.failed { eprintln!("  Skipped {}: {}", f.path.display(), f.error); }
    if o.failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(2) }
}

fn run(c: Command) -> Result<ExitCode, Error> {
    let data = settings::data_dir();
    let mut s = settings::load(&data)?;
    match c {
        Command::Preview { folder, subfolders, json } => {
            s.include_subfolders |= subfolders;
            let p = plan::build(&folder, &s)?;
            if json { println!("{}", serde_json::to_string_pretty(&p)?) } else { print_plan(&p) }
        }
        Command::Run { folder, subfolders, yes } => {
            s.include_subfolders |= subfolders;
            let p = plan::build(&folder, &s)?;
            print_plan(&p);
            if p.moves.is_empty() { return Ok(ExitCode::SUCCESS); }
            if !yes {
                if !std::io::stdin().is_terminal() { eprintln!("Add --yes to run without a prompt."); return Ok(ExitCode::FAILURE); }
                print!("Move these files? [y/N] ");
                let _ = std::io::stdout().flush();
                let mut a = String::new();
                let _ = std::io::stdin().read_line(&mut a);
                if !a.trim().eq_ignore_ascii_case("y") { println!("Nothing was moved."); return Ok(ExitCode::SUCCESS); }
            }
            let o = apply::apply(&data, &p.root, &p.moves)?;
            let code = report(&o, "Moved");
            println!("To undo: tidy undo {}", o.run_id);
            return Ok(code);
        }
        Command::Undo { id } => {
            let Some(id) = id.or(apply::history(&data)?.into_iter().find(|r| !r.undone).map(|r| r.id)) else { println!("There is nothing to undo."); return Ok(ExitCode::SUCCESS) };
            return Ok(report(&apply::undo(&data, &id)?, "Put back"));
        }
        Command::History => for r in apply::history(&data)? { println!("{}  {}  {} files, {}  {}{}", r.id, r.at.format("%Y-%m-%d %H:%M"), r.files, human(r.bytes), r.root.display(), if r.undone { "  (undone)" } else { "" }) },
        Command::Duplicates { folder, json } => {
            let g = duplicates::find(&folder)?;
            if json { println!("{}", serde_json::to_string_pretty(&g)?); return Ok(ExitCode::SUCCESS); }
            for d in &g { println!("\n{} each", human(d.size)); for (i, f) in d.files.iter().enumerate() { println!("  {} {}", if i == 0 { "keep" } else { "copy" }, f.path.display()); } }
            println!("\n{} groups. Removing the copies would free {}.", g.len(), human(g.iter().map(|d| d.size * (d.files.len() as u64 - 1)).sum()));
        }
        Command::Storage { folder } => {
            let st = stats::collect(&folder)?;
            println!("{} files, {}\n", st.files, human(st.bytes));
            for k in &st.by_kind { println!("{:<14} {:>9}  {} files", k.kind, human(k.bytes), k.files); }
            println!("\nLargest:"); for f in st.largest.iter().take(10) { println!("{:>9}  {}", human(f.size), f.path.display()); }
        }
        Command::Watch { folder, every } => {
            println!("Keeping {} tidy. Files are moved once they are {} minutes old. Press Ctrl+C to stop.", folder.display(), s.min_age_minutes);
            loop {
                let mut p = plan::build(&folder, &s)?;
                p.keep_older_than(s.min_age_minutes);
                if !p.moves.is_empty() { report(&apply::apply(&data, &p.root, &p.moves)?, &format!("{} Moved", chrono::Local::now().format("%H:%M"))); }
                std::thread::sleep(Duration::from_secs(every.max(5)));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}
