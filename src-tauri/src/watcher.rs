//! Keeps the index current: watches the chosen folders and indexes files as they
//! are added, changed, renamed or deleted, a couple of seconds after things settle.

use crate::indexer::{self, SyncResult};
use crate::settings::{self, Filter, Settings};
use notify_debouncer_full::notify::{
    event::ModifyKind, EventKind, RecommendedWatcher, RecursiveMode,
};
use notify_debouncer_full::{new_debouncer_opt, Config, DebounceEventResult, Debouncer, NoCache};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

type Watcher = Debouncer<RecommendedWatcher, NoCache>;

static WATCHER: Mutex<Option<Watcher>> = Mutex::new(None);
/// Changed paths, each with whether a folder there is new and must be read whole.
type Batch = Vec<(PathBuf, bool)>;
static QUEUE: OnceLock<Sender<Batch>> = OnceLock::new();

/// Called after each batch with what changed.
pub type OnUpdate = Box<dyn Fn(SyncResult) + Send + Sync>;

pub fn is_watching() -> bool {
    WATCHER.lock().is_ok_and(|w| w.is_some())
}

/// Start the worker that applies changes, once. `database` is the index's path.
fn queue(database: PathBuf, on_update: OnUpdate) -> Sender<Batch> {
    QUEUE
        .get_or_init(|| {
            let (send, receive) = channel();
            std::thread::Builder::new()
                .name("hunch-watcher".into())
                .spawn(move || apply_changes(database, receive, on_update))
                .expect("start the folder watcher");
            send
        })
        .clone()
}

fn apply_changes(database: PathBuf, receive: Receiver<Batch>, on_update: OnUpdate) {
    while let Ok(first) = receive.recv() {
        // Gather everything queued meanwhile, so a big copy is one batch.
        let mut paths: BTreeMap<PathBuf, bool> = BTreeMap::new();
        for (path, new_folder) in first
            .into_iter()
            .chain(std::iter::from_fn(|| receive.try_recv().ok()).flatten())
        {
            *paths.entry(path).or_default() |= new_folder;
        }
        // Wait for a full index to finish; it may already cover these files.
        let Ok(_running) = indexer::RUN_LOCK.lock() else {
            continue;
        };
        let Ok(conn) = crate::database::open_connection(&database) else {
            continue;
        };
        let settings = settings::load(&conn);
        let filter = Filter::new(&settings);
        let mut total = SyncResult::default();
        for (path, new_folder) in paths {
            match indexer::sync_path(&conn, &settings, &filter, &path, new_folder) {
                Ok(result) => {
                    total.indexed += result.indexed;
                    total.removed += result.removed;
                }
                Err(error) => eprintln!("Could not index {}: {error}", path.display()),
            }
        }
        if total != SyncResult::default() {
            on_update(total);
        }
    }
}

/// Watch the folders in `settings`, or stop watching if watching is off. Replaces
/// any earlier watcher.
pub fn restart(database: &Path, settings: &Settings, on_update: OnUpdate) -> Result<(), String> {
    let mut slot = WATCHER.lock().map_err(|e| e.to_string())?;
    if let Some(old) = slot.take() {
        old.stop_nonblocking();
    }
    if !settings.watch || settings.roots.is_empty() {
        return Ok(());
    }
    let send = queue(database.to_path_buf(), on_update);
    let filter = Filter::new(settings);
    let handler = move |result: DebounceEventResult| {
        let Ok(events) = result else { return };
        let paths: Batch = events
            .into_iter()
            .filter(|event| !event.kind.is_access())
            .flat_map(|event| {
                // A folder's own "modified" event only means something inside it
                // changed, which has its own event. New or renamed folders are read.
                let new_folder = matches!(
                    event.kind,
                    EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(_))
                );
                event
                    .event
                    .paths
                    .into_iter()
                    .map(move |path| (path, new_folder))
            })
            .filter(|(path, _)| !filter.skips_path(path))
            .collect();
        if !paths.is_empty() {
            let _ = send.send(paths);
        }
    };
    let config = Config::default().with_timeout(Duration::from_secs(2));
    let mut watcher: Watcher =
        new_debouncer_opt(config, handler, NoCache).map_err(|e| e.to_string())?;
    let mut watched = 0;
    for root in &settings.roots {
        // A missing folder (an unplugged drive) is skipped, not an error.
        if Path::new(root).is_dir() && watcher.watch(root, RecursiveMode::Recursive).is_ok() {
            watched += 1;
        }
    }
    if watched > 0 {
        *slot = Some(watcher);
    }
    Ok(())
}
