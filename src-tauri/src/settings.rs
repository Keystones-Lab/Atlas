//! What Hunch indexes and how: the folders to read, the folders to skip, and
//! whether to watch for changes and read text in pictures. Stored in the database.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path};
use std::sync::RwLock;

/// Folders that are not user documents: build caches, app data and code trees.
/// Skipping them is why documents get reached instead of drowning in node_modules.
pub const DEFAULT_EXCLUDES: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    "AppData",
    ".cargo",
    ".rustup",
    ".npm",
    ".cache",
    "dist",
    "build",
    ".next",
    "coverage",
    "Programs",
    "Projects",
    "big_projects",
    ".windsurf",
    ".vscode",
    ".idea",
    "site-packages",
    "vendor",
    "migrations",
    "$RECYCLE.BIN",
    "System Volume Information",
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub roots: Vec<String>,
    /// A folder name skipped anywhere (node_modules), or a whole path (D:\Games).
    pub excludes: Vec<String>,
    pub watch: bool,
    pub ocr: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            roots: crate::indexer::default_index_roots()
                .unwrap_or_default()
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
            excludes: DEFAULT_EXCLUDES.iter().map(|s| s.to_string()).collect(),
            watch: true,
            ocr: true,
        }
    }
}

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

fn ensure_table(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    )
}

/// The saved settings, or the defaults on first run. Cached after the first read.
pub fn load(conn: &Connection) -> Settings {
    if let Some(settings) = CURRENT.read().ok().and_then(|s| s.clone()) {
        return settings;
    }
    let stored = ensure_table(conn)
        .and_then(|_| {
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'indexing'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
        })
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<Settings>(&json).ok());
    let settings = normalize(stored.unwrap_or_default());
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(settings.clone());
    }
    settings
}

/// The settings in memory, for threads without a database connection.
pub fn current() -> Option<Settings> {
    CURRENT.read().ok().and_then(|s| s.clone())
}

pub fn save(conn: &Connection, settings: Settings) -> Result<Settings, String> {
    let settings = normalize(settings);
    ensure_table(conn).map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    conn.execute(
        "INSERT INTO settings(key, value) VALUES ('indexing', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![json],
    )
    .map_err(|e| e.to_string())?;
    if let Ok(mut current) = CURRENT.write() {
        *current = Some(settings.clone());
    }
    Ok(settings)
}

fn trim_folder(path: &str) -> String {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    // Keep the separator of a drive root: "D:" alone means the current folder on D.
    if trimmed.len() == 2 && trimmed.ends_with(':') {
        format!("{trimmed}\\")
    } else {
        trimmed.to_string()
    }
}

/// Trim, drop blanks and duplicates (ignoring case, as Windows does).
fn normalize(mut settings: Settings) -> Settings {
    let mut seen = std::collections::HashSet::new();
    settings.roots = settings
        .roots
        .iter()
        .map(|r| trim_folder(r))
        .filter(|r| !r.is_empty() && seen.insert(r.to_lowercase()))
        .collect();
    let mut seen = std::collections::HashSet::new();
    settings.excludes = settings
        .excludes
        .iter()
        .map(|e| trim_folder(e))
        .filter(|e| !e.is_empty() && seen.insert(e.to_lowercase()))
        .collect();
    settings
}

/// Decides which folders and files are skipped.
pub struct Filter {
    names: Vec<String>,
    paths: Vec<String>,
}

fn lower(path: &Path) -> String {
    path.to_string_lossy().to_lowercase().replace('/', "\\")
}

impl Filter {
    pub fn new(settings: &Settings) -> Self {
        let (paths, names): (Vec<String>, Vec<String>) = settings
            .excludes
            .iter()
            .map(|e| e.to_lowercase().replace('/', "\\"))
            .partition(|e| e.contains('\\') || e.contains(':'));
        Self { names, paths }
    }

    /// Whether a folder with this path is skipped, judging by its own name or path.
    pub fn skips_dir(&self, dir: &Path) -> bool {
        let name_skipped = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .is_some_and(|n| self.names.contains(&n));
        name_skipped || self.paths.iter().any(|p| lower(dir) == *p)
    }

    /// Whether anything on the way to `path` is skipped. Used for single paths from
    /// the folder watcher, where the walk that applies `skips_dir` did not run.
    pub fn skips_path(&self, path: &Path) -> bool {
        let text = lower(path);
        if self
            .paths
            .iter()
            .any(|p| text == *p || text.starts_with(&format!("{p}\\")))
        {
            return true;
        }
        let mut parts = path.components().filter_map(|c| match c {
            Component::Normal(name) => Some(name.to_string_lossy().to_lowercase()),
            _ => None,
        });
        // Every folder on the way, not the file's own name.
        let count = path
            .components()
            .filter(|c| matches!(c, Component::Normal(_)))
            .count();
        (0..count.saturating_sub(1)).any(|_| parts.next().is_some_and(|n| self.names.contains(&n)))
    }
}

/// The root that contains `path`, if any.
pub fn root_of<'a>(settings: &'a Settings, path: &Path) -> Option<&'a str> {
    let text = lower(path);
    settings
        .roots
        .iter()
        .filter(|root| {
            let root = lower(Path::new(root.as_str()));
            let root = root.trim_end_matches('\\');
            text == root || text.starts_with(&format!("{root}\\"))
        })
        .max_by_key(|root| root.len())
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        Settings {
            roots: vec![r"C:\Users\me\Documents".into(), "D:\\".into()],
            excludes: vec!["node_modules".into(), r"D:\Games".into()],
            watch: true,
            ocr: true,
        }
    }

    #[test]
    fn skips_names_anywhere_and_paths_below() {
        let filter = Filter::new(&settings());
        assert!(filter.skips_path(Path::new(
            r"C:\Users\me\Documents\app\node_modules\x\readme.md"
        )));
        assert!(filter.skips_path(Path::new(r"d:\games\save\notes.txt")));
        assert!(!filter.skips_path(Path::new(r"D:\Gamesroom\notes.txt")));
        assert!(!filter.skips_path(Path::new(r"C:\Users\me\Documents\node_modules.txt")));
        assert!(filter.skips_dir(Path::new(r"C:\x\NODE_MODULES")));
        assert!(filter.skips_dir(Path::new(r"D:\Games")));
    }

    #[test]
    fn finds_the_root_of_a_path() {
        let s = settings();
        assert_eq!(
            root_of(&s, Path::new(r"c:\users\me\documents\a.txt")),
            Some(r"C:\Users\me\Documents")
        );
        assert_eq!(root_of(&s, Path::new(r"D:\a\b.txt")), Some("D:\\"));
        assert_eq!(
            root_of(&s, Path::new(r"C:\Users\me\Documents2\a.txt")),
            None
        );
    }

    #[test]
    fn normalizes_folders() {
        let s = normalize(Settings {
            roots: vec![" C:\\A\\ ".into(), "c:\\a".into(), "".into(), "D:".into()],
            excludes: vec!["x".into(), "X".into()],
            ..settings()
        });
        assert_eq!(s.roots, vec!["C:\\A".to_string(), "D:\\".to_string()]);
        assert_eq!(s.excludes, vec!["x".to_string()]);
    }
}
