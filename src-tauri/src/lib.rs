use sysinfo::{Disks, System};
mod activity;
mod database;
mod embeddings;
mod indexer;
mod settings;
mod tray;
mod watcher;
mod winmedia;
use activity::ActivityEvent;
use indexer::{DocumentsType, FilePreview, IndexProgress, IndexReport, SearchHit};
use rusqlite::Connection;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

struct IndexingFlag {
    running: AtomicBool,
    /// Another run was asked for while one was running: start it when that ends.
    again: AtomicBool,
}

#[derive(Serialize, Clone)]
struct IndexState {
    running: bool,
    paused: bool,
    watching: bool,
}

fn index_state_of(app: &tauri::AppHandle) -> IndexState {
    IndexState {
        running: app
            .state::<Arc<IndexingFlag>>()
            .running
            .load(Ordering::SeqCst),
        paused: indexer::PAUSED.load(Ordering::SeqCst),
        watching: watcher::is_watching(),
    }
}

/// Tell the windows and the tray that indexing started, stopped, paused or resumed.
pub(crate) fn announce_index_state(app: &tauri::AppHandle) {
    emit_index_state(app);
}

fn emit_index_state(app: &tauri::AppHandle) {
    let state = index_state_of(app);
    tray::set_paused(app, state.paused);
    let _ = app.emit("index-state", state);
}

fn database_path(app: &tauri::AppHandle) -> PathBuf {
    app.state::<PathBuf>().inner().clone()
}

/// Watch the chosen folders (or stop, if watching is off) and report changes.
fn restart_watcher(app: &tauri::AppHandle, settings: &settings::Settings) {
    let handle = app.clone();
    let on_update: watcher::OnUpdate = Box::new(move |result| {
        let _ = handle.emit("index-updated", (result.indexed, result.removed));
    });
    if let Err(error) = watcher::restart(&database_path(app), settings, on_update) {
        eprintln!("Could not watch folders: {error}");
    }
    emit_index_state(app);
}
/// The Spotlight shortcut that was registered, such as "ctrl+super+space".
struct SpotlightShortcut(Mutex<Option<String>>);

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
/// The Run key entry. Development builds use their own, so trying start at
/// sign-in in a dev build never replaces the installed app's entry.
const RUN_VALUE: &str = if cfg!(debug_assertions) {
    "Hunch Dev"
} else {
    "Hunch"
};

/// Where this copy keeps its index, settings and focus history.
///
/// `HUNCH_DATA_DIR` overrides it. Development builds use a `dev` folder of their
/// own, so `npm run tauri dev` starts with an empty index and never reads or
/// changes the data of an installed Hunch.
fn data_dir(app: &tauri::App) -> Result<PathBuf, tauri::Error> {
    if let Some(dir) = std::env::var_os("HUNCH_DATA_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let dir = app.path().app_local_data_dir()?;
    Ok(if cfg!(debug_assertions) {
        dir.join("dev")
    } else {
        dir
    })
}

/// Whether Windows starts Hunch at sign-in, through the per-user Run key.
fn autostart_enabled() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        return std::process::Command::new("reg")
            .args(["query", RUN_KEY, "/v", RUN_VALUE])
            .creation_flags(0x08000000)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    #[allow(unreachable_code)]
    false
}

#[derive(Serialize)]
struct SystemInfo {
    cpu_percent: f32,
    used_memory: u64,
    total_memory: u64,
    used_disk: u64,
    total_disk: u64,
}

#[derive(Serialize)]
struct ProcessInfo {
    process_name: String,
    cpu_usage: f32,
    memory_used: u64,
    process_id: u32,
}

pub(crate) fn show_spotlight(app: &tauri::AppHandle) {
    show_spotlight_only(app);
}

fn show_spotlight_only(app: &tauri::AppHandle) {
    // Wispr-style: only the overlay window — do NOT raise the main dashboard.
    if let Some(win) = app.get_webview_window("spotlight") {
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("spotlight-shown", ());
    }
}

fn hide_spotlight_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("spotlight") {
        let _ = win.hide();
    }
}

#[tauri::command]
async fn get_system_info() -> Result<SystemInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut sys = System::new_all();

        let mut total_space = 0u64;
        let mut used_space = 0u64;

        sys.refresh_all();
        let disks = Disks::new_with_refreshed_list();
        for disk in &disks {
            if disk.mount_point() == std::path::Path::new("C:\\") {
                total_space = disk.total_space();
                let available = disk.available_space();
                used_space = total_space.saturating_sub(available);
            }
        }

        sys.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys.refresh_cpu_usage();
        let cpu_working = sys.global_cpu_usage();

        SystemInfo {
            cpu_percent: cpu_working,
            used_memory: sys.used_memory(),
            total_memory: sys.total_memory(),
            used_disk: used_space,
            total_disk: total_space,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_processes_info() -> Result<Vec<ProcessInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut list = Vec::new();
        let mut sys2 = System::new_all();
        sys2.refresh_all();
        sys2.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys2.refresh_cpu_usage();

        for (pid, process) in sys2.processes() {
            list.push(ProcessInfo {
                process_name: process.name().to_string_lossy().into_owned(),
                cpu_usage: process.cpu_usage(),
                memory_used: process.memory(),
                process_id: pid.as_u32(),
            });
        }

        list.sort_by(|a, b| {
            b.cpu_usage
                .partial_cmp(&a.cpu_usage)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        list.truncate(15);
        list
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_recent_activity(
    db: State<'_, Arc<Mutex<Connection>>>,
) -> Result<Vec<ActivityEvent>, String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    activity::recent_activity(&conn, 12).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_index_roots(db: State<'_, Arc<Mutex<Connection>>>) -> Result<Vec<String>, String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    Ok(settings::load(&conn).roots)
}

#[tauri::command]
fn debug_list_files(db: State<'_, Arc<Mutex<Connection>>>) -> Result<Vec<String>, String> {
    let settings = settings::load(&*db.lock().map_err(|e| e.to_string())?);
    let filter = settings::Filter::new(&settings);
    let mut all = Vec::new();
    for root in settings.roots {
        let mut paths = indexer::list_text_files(&root, &filter)?;
        all.append(&mut paths);
        if all.len() > 200 {
            all.truncate(200);
            break;
        }
    }
    for p in &all {
        println!("file: {p}");
    }
    Ok(all)
}

#[derive(Serialize, Clone)]
struct IndexDoneEvent {
    ok: bool,
    indexed: usize,
    skipped: usize,
    scanned: usize,
    roots: Vec<String>,
    error: Option<String>,
}

fn spawn_index(app: tauri::AppHandle, flag: Arc<IndexingFlag>) -> Result<(), String> {
    if flag
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        // Folders changed while indexing: read again once this run ends.
        flag.again.store(true, Ordering::SeqCst);
        return Ok(());
    }
    emit_index_state(&app);

    std::thread::spawn(move || loop {
        let result = (|| -> Result<IndexReport, String> {
            let conn = database::open_connection(app.state::<PathBuf>().inner())
                .map_err(|e| e.to_string())?;
            indexer::index_machine_with_progress(&conn, |progress: IndexProgress| {
                let _ = app.emit("index-progress", progress);
            })
        })();

        let again = flag.again.swap(false, Ordering::SeqCst);
        if !again {
            flag.running.store(false, Ordering::SeqCst);
            emit_index_state(&app);
        }
        match result {
            Ok(report) => {
                println!(
                    "Index update: {} new/changed, {} unchanged, {} scanned across {} roots",
                    report.indexed,
                    report.skipped,
                    report.scanned,
                    report.roots.len()
                );
                let _ = app.emit(
                    "index-done",
                    IndexDoneEvent {
                        ok: true,
                        indexed: report.indexed,
                        skipped: report.skipped,
                        scanned: report.scanned,
                        roots: report.roots,
                        error: [
                            report.notice,
                            report.first_error.map(|e| {
                                format!("{} files failed. First error: {e}", report.failed)
                            }),
                        ]
                        .into_iter()
                        .flatten()
                        .reduce(|a, b| {
                            format!(
                                "{a}
{b}"
                            )
                        }),
                    },
                );
            }
            Err(err) => {
                eprintln!("Index failed: {err}");
                let _ = app.emit(
                    "index-done",
                    IndexDoneEvent {
                        ok: false,
                        indexed: 0,
                        skipped: 0,
                        scanned: 0,
                        roots: vec![],
                        error: Some(err),
                    },
                );
            }
        }
        if !again {
            // After the first index, start watching so the index stays current.
            if !watcher::is_watching() {
                if let Ok(conn) = database::open_connection(&database_path(&app)) {
                    let settings = settings::load(&conn);
                    if settings.watch {
                        restart_watcher(&app, &settings);
                    }
                }
            }
            break;
        }
    });

    Ok(())
}

/// Start machine indexing on a background thread — does not freeze the UI.
#[tauri::command]
fn index_files(app: tauri::AppHandle, flag: State<'_, Arc<IndexingFlag>>) -> Result<(), String> {
    spawn_index(app, flag.inner().clone())
}

#[tauri::command]
fn list_documents(
    db: State<'_, Arc<Mutex<Connection>>>,
    limit: Option<u32>,
) -> Result<Vec<DocumentsType>, String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    indexer::list_documents(&conn, i64::from(limit.unwrap_or(400))).map_err(|e| e.to_string())
}

/// How many files are in the index, for the dashboard's welcome screen.
#[tauri::command]
fn document_count(db: State<'_, Arc<Mutex<Connection>>>) -> Result<i64, String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    conn.query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0))
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_files(app: tauri::AppHandle, query: String) -> Result<Vec<SearchHit>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conn =
            database::open_connection(app.state::<PathBuf>().inner()).map_err(|e| e.to_string())?;
        indexer::search(&conn, &query, 40)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn preview_file(
    app: tauri::AppHandle,
    chunk_id: Option<i64>,
    path: String,
    line_start: Option<i64>,
    line_end: Option<i64>,
    page_number: Option<i64>,
    slide_number: Option<i64>,
    query: Option<String>,
) -> Result<FilePreview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conn =
            database::open_connection(app.state::<PathBuf>().inner()).map_err(|e| e.to_string())?;
        indexer::file_preview(
            &conn,
            chunk_id,
            &path,
            line_start,
            line_end,
            page_number,
            slide_number,
            query.as_deref().unwrap_or(""),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_path(app: tauri::AppHandle, path: String, page_number: Option<i64>) -> Result<(), String> {
    if page_number.is_some() {
        if indexer::open_document(&path, page_number).is_ok() {
            return Ok(());
        }
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn open_spotlight_window(app: tauri::AppHandle) {
    show_spotlight_only(&app);
}

#[tauri::command]
fn hide_spotlight(app: tauri::AppHandle) {
    hide_spotlight_window(&app);
}

/// Meaning-search readiness, polled by the UI while the model loads.
#[tauri::command]
fn semantic_status() -> embeddings::Status {
    embeddings::status()
}

/// Start loading the AI model again, for example after it failed to load.
#[tauri::command]
fn start_semantic() {
    embeddings::start_in_background();
}

/// Turn on AI search: download the model (about 990 MB, once), then load it.
/// The UI follows progress through semantic_status.
#[tauri::command]
fn setup_ai() {
    std::thread::spawn(|| {
        if let Err(error) = embeddings::install() {
            eprintln!("AI search setup stopped: {error}");
        }
    });
}

/// Stop the model download. What arrived is kept, so the next try resumes.
#[tauri::command]
fn cancel_ai_setup() {
    embeddings::cancel_install();
}

#[tauri::command]
fn get_settings(db: State<'_, Arc<Mutex<Connection>>>) -> Result<settings::Settings, String> {
    Ok(settings::load(&*db.lock().map_err(|e| e.to_string())?))
}

/// Save indexing settings and act on them: forget removed folders, rewatch, and
/// read what became searchable.
#[tauri::command]
async fn save_settings(
    app: tauri::AppHandle,
    settings: settings::Settings,
) -> Result<settings::Settings, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let conn = database::open_connection(&database_path(&app)).map_err(|e| e.to_string())?;
        let old = settings::load(&conn);
        let new = settings::save(&conn, settings)?;
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        for root in old
            .roots
            .iter()
            .filter(|r| !new.roots.iter().any(|n| same(n, r)))
        {
            let _ = indexer::remove_under(&conn, root);
        }
        let added_root = new
            .roots
            .iter()
            .any(|r| !old.roots.iter().any(|o| same(o, r)));
        let excludes_changed = old.excludes != new.excludes;
        if excludes_changed {
            let _ = indexer::forget_skipped(&conn, &new);
        }
        if old.roots != new.roots || old.watch != new.watch || excludes_changed {
            restart_watcher(&app, &new);
        }
        let read_more = added_root
            || old.excludes.iter().any(|e| !new.excludes.contains(e))
            || (new.ocr && !old.ocr);
        if read_more {
            let flag = app.state::<Arc<IndexingFlag>>().inner().clone();
            spawn_index(app.clone(), flag)?;
        }
        let _ = app.emit("settings-changed", &new);
        let _ = app.emit("index-updated", (0, 0));
        Ok(new)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ask for a folder or drive with the Windows folder picker.
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (send, receive) = std::sync::mpsc::channel();
    app.dialog()
        .file()
        .set_title("Choose a folder for Hunch to read")
        .pick_folder(move |folder| {
            let _ = send.send(
                folder
                    .and_then(|f| f.into_path().ok())
                    .map(|p| p.to_string_lossy().into_owned()),
            );
        });
    tauri::async_runtime::spawn_blocking(move || receive.recv().ok().flatten())
        .await
        .ok()
        .flatten()
}

#[tauri::command]
fn index_state(app: tauri::AppHandle) -> IndexState {
    index_state_of(&app)
}

#[tauri::command]
fn set_paused(app: tauri::AppHandle, paused: bool) -> IndexState {
    indexer::PAUSED.store(paused, Ordering::SeqCst);
    emit_index_state(&app);
    index_state_of(&app)
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    /// Keys of the registered Spotlight shortcut, such as ["Ctrl", "Win", "Space"].
    shortcut: Option<Vec<String>>,
    autostart: bool,
    /// Whether the AI model is downloaded.
    ai_installed: bool,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle, shortcut: State<'_, SpotlightShortcut>) -> AppInfo {
    let keys = shortcut.0.lock().ok().and_then(|s| s.clone()).map(|s| {
        s.split('+')
            .map(|key| match key {
                "ctrl" => "Ctrl".to_string(),
                "super" => "Win".to_string(),
                "shift" => "Shift".to_string(),
                "alt" => "Alt".to_string(),
                "space" => "Space".to_string(),
                other => other.to_uppercase(),
            })
            .collect()
    });
    AppInfo {
        version: app.package_info().version.to_string(),
        shortcut: keys,
        autostart: autostart_enabled(),
        ai_installed: embeddings::installed(),
    }
}

/// Start Hunch minimized when the user signs in to Windows, or stop doing so.
#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut command = std::process::Command::new("reg");
        if enabled {
            command
                .args(["add", RUN_KEY, "/v", RUN_VALUE, "/t", "REG_SZ", "/f", "/d"])
                .arg(format!("\"{}\" --minimized", exe.display()));
        } else {
            command.args(["delete", RUN_KEY, "/v", RUN_VALUE, "/f"]);
        }
        let output = command
            .creation_flags(0x08000000)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() && enabled {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
    }
    let _ = enabled;
    Ok(autostart_enabled())
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

pub use winmedia::run_pdf_helper;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Starting Hunch again shows the running one instead of a second copy.
    // Development builds skip this, so they run next to an installed Hunch.
    #[cfg(not(debug_assertions))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        tray::show_main(app)
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(IndexingFlag { running: AtomicBool::new(false), again: AtomicBool::new(false) }))
        .manage(SpotlightShortcut(Mutex::new(None)))
        .setup(|app| {
            let path = data_dir(app)?.join("hunch.db");
            // On first launch, import the index of an earlier install: before
            // 0.1.4 the app's folder was com.hp.files, and before that it was Atlas.
            // Development builds always start empty.
            let local = app.path().local_data_dir()?;
            let legacy: Vec<PathBuf> = if cfg!(debug_assertions) || std::env::var_os("HUNCH_DATA_DIR").is_some() {
                Vec::new()
            } else {
                vec![
                    local.join("com.hp.files").join("hunch.db"),
                    app.path().app_local_data_dir()?.join("atlas.db"),
                    local.join("com.hp.files").join("atlas.db"),
                ]
            };
            let conn = database::init(&path, &legacy)?;
            let settings = settings::load(&conn);
            let documents: i64 = conn.query_row("SELECT COUNT(*) FROM documents", [], |r| r.get(0)).unwrap_or(0);
            app.manage(path);

            // Load EmbeddingGemma as soon as Hunch starts, so it is ready by the
            // first search. Until then, search answers from the keyword index.
            // The model is shared by installed and development builds; it holds no
            // personal data. A model downloaded under the old folder is reused.
            embeddings::set_data_dir(
                &app.path().app_local_data_dir()?,
                &[app.path().local_data_dir()?.join("com.hp.files")],
            );
            embeddings::start_in_background();

            // Started by Windows at sign-in: wait in the tray until needed.
            if !std::env::args().any(|arg| arg == "--minimized") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            tray::create(app.handle())?;

            let db = Arc::new(Mutex::new(conn));
            app.manage(db.clone());
            activity::start_tracker(app.handle().clone(), db);

            // Once there is an index, keep it current: watch the folders, and
            // catch up on what changed while Hunch was closed. The first index
            // waits for the user to start it.
            if documents > 0 && settings.watch {
                restart_watcher(app.handle(), &settings);
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(20));
                    let flag = handle.state::<Arc<IndexingFlag>>().inner().clone();
                    let _ = spawn_index(handle, flag);
                });
            }

            #[cfg(desktop)]
            {
                use tauri_plugin_global_shortcut::{
                    Builder, GlobalShortcutExt, ShortcutState,
                };

                // Build plugin without pre-registering shortcuts (avoids hard panic
                // when a hotkey is already taken by Windows / another app).
                app.handle().plugin(
                    Builder::new()
                        .with_handler(|app, _shortcut, event| {
                            if event.state == ShortcutState::Pressed {
                                show_spotlight_only(app);
                            }
                        })
                        .build(),
                )?;

                // Prefer Wispr-like Ctrl+Win+Space; fall back if already registered.
                let candidates = [
                    "ctrl+super+space",
                    "ctrl+shift+space",
                    "alt+space",
                ];
                let mut registered_any = false;
                for shortcut in candidates {
                    match app.global_shortcut().register(shortcut) {
                        Ok(()) => {
                            println!("Spotlight shortcut registered: {shortcut}");
                            if let Ok(mut current) = app.state::<SpotlightShortcut>().0.lock() {
                                *current = Some(shortcut.to_string());
                            }
                            registered_any = true;
                            break;
                        }
                        Err(err) => {
                            eprintln!("Spotlight shortcut skipped ({shortcut}): {err}");
                        }
                    }
                }
                if !registered_any {
                    eprintln!(
                        "No global Spotlight shortcut could be registered. Use the Spotlight button in Hunch."
                    );
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing hides to the tray, so the shortcut and watcher keep working.
            // Quit is in the tray menu.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if matches!(window.label(), "main" | "spotlight") && window.hide().is_ok() {
                    api.prevent_close();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            get_processes_info,
            get_recent_activity,
            get_index_roots,
            debug_list_files,
            index_files,
            list_documents,
            document_count,
            search_files,
            preview_file,
            open_path,
            open_spotlight_window,
            hide_spotlight,
            semantic_status,
            start_semantic,
            setup_ai,
            cancel_ai_setup,
            get_settings,
            save_settings,
            pick_folder,
            index_state,
            set_paused,
            app_info,
            set_autostart,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("Error while running tauri application")
}
