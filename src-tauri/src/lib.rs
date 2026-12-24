//! Thin layer between the interface and `organizer-core`. No file logic lives here.
use organizer_core::{apply::{self, Outcome, Run}, classify, duplicates::{self, DuplicateGroup}, plan::{self, Plan, PlannedMove}, settings::{self, Settings}, stats::{self, Stats}};
use std::{path::PathBuf, sync::{atomic::{AtomicU64, Ordering}, Arc}, time::Duration};
use tauri::{async_runtime::spawn_blocking, AppHandle, Emitter, Manager, State};

type Reply<T> = Result<T, String>;

/// Runs slow file work off the interface thread and turns errors into plain sentences.
async fn work<T: Send + 'static>(f: impl FnOnce() -> organizer_core::Result<T> + Send + 'static) -> Reply<T> {
    spawn_blocking(f).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

/// Each start or stop bumps the number. A watcher ends when its own number is out of date.
#[derive(Default, Clone)]
struct Watcher(Arc<AtomicU64>);

#[tauri::command]
async fn preview(folder: PathBuf, settings: Settings) -> Reply<Plan> { work(move || plan::build(&folder, &settings)).await }
#[tauri::command]
async fn apply_moves(root: PathBuf, moves: Vec<PlannedMove>) -> Reply<Outcome> { work(move || apply::apply(&settings::data_dir(), &root, &moves)).await }
#[tauri::command]
async fn undo(id: String) -> Reply<Outcome> { work(move || apply::undo(&settings::data_dir(), &id)).await }
#[tauri::command]
async fn history() -> Reply<Vec<Run>> { work(|| apply::history(&settings::data_dir())).await }
#[tauri::command]
async fn find_duplicates(folder: PathBuf) -> Reply<Vec<DuplicateGroup>> { work(move || duplicates::find(&folder)).await }
#[tauri::command]
async fn trash_duplicates(root: PathBuf, group: DuplicateGroup, remove: Vec<PathBuf>) -> Reply<usize> { work(move || duplicates::trash(&root, &group, &remove)).await }
#[tauri::command]
async fn storage(folder: PathBuf) -> Reply<Stats> { work(move || stats::collect(&folder)).await }
#[tauri::command]
async fn load_settings() -> Reply<Settings> { work(|| settings::load(&settings::data_dir())).await }
#[tauri::command]
async fn save_settings(settings: Settings) -> Reply<()> { work(move || settings::save(&settings::data_dir(), &settings)).await }
#[tauri::command]
fn folders() -> Vec<&'static str> { classify::all_folders() }
#[tauri::command]
fn downloads(app: AppHandle) -> Option<PathBuf> { app.path().download_dir().ok() }

#[tauri::command]
fn set_watch(app: AppHandle, watcher: State<Watcher>, folder: Option<PathBuf>) {
    let mine = watcher.0.fetch_add(1, Ordering::SeqCst) + 1;
    let Some(folder) = folder else { return };
    let current = watcher.0.clone();
    std::thread::spawn(move || {
        while current.load(Ordering::SeqCst) == mine {
            let data = settings::data_dir();
            let result = settings::load(&data).and_then(|s| {
                let mut p = plan::build(&folder, &s)?;
                p.keep_older_than(s.min_age_minutes);
                if p.moves.is_empty() { return Ok(None); }
                apply::apply(&data, &p.root, &p.moves).map(Some)
            });
            match result {
                Ok(Some(o)) => { let _ = app.emit("tidied", o); }
                Ok(None) => {}
                Err(e) => { let _ = app.emit("watch-stopped", e.to_string()); return; }
            }
            for _ in 0..30 { if current.load(Ordering::SeqCst) != mine { return; } std::thread::sleep(Duration::from_secs(1)); }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| { if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.set_focus(); } }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Watcher::default())
        .invoke_handler(tauri::generate_handler![preview, apply_moves, undo, history, find_duplicates, trash_duplicates, storage, load_settings, save_settings, folders, downloads, set_watch])
        .run(tauri::generate_context!())
        .expect("the app window could not open");
}
