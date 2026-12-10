use rusqlite::{Connection, OptionalExtension, Result};
use std::path::Path;

pub fn open_connection(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", true)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS documents (
            id INTEGER PRIMARY KEY,
            path TEXT NOT NULL UNIQUE,
            name TEXT NOT NULL,
            type TEXT,
            size INTEGER,
            modified_at TEXT,
            indexed_at TEXT,
            hash TEXT
        );

        CREATE TABLE IF NOT EXISTS chunks (
            id INTEGER PRIMARY KEY,
            document_id INTEGER NOT NULL,
            content TEXT NOT NULL,
            page_number INTEGER,
            slide_number INTEGER,
            line_start INTEGER,
            line_end INTEGER,
            FOREIGN KEY (document_id) REFERENCES documents(id)
        );

        CREATE TABLE IF NOT EXISTS activity_events (
            id INTEGER PRIMARY KEY,
            started_at TEXT NOT NULL,
            ended_at TEXT,
            application TEXT,
            window_title TEXT,
            path TEXT,
            event_type TEXT
        );

        CREATE TABLE IF NOT EXISTS schema_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )?;

    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS chunks_document ON chunks(document_id);
         CREATE TABLE IF NOT EXISTS gemma2_vectors (
            chunk_id INTEGER PRIMARY KEY REFERENCES chunks(id) ON DELETE CASCADE,
            embedding BLOB NOT NULL CHECK(length(embedding) = 1024)
         );",
    )?;

    // Keyword index over the same passages the vectors describe. Older builds
    // kept a standalone chunks_fts with a different shape, so rebuild it once.
    let fts: Option<String> = conn
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'chunks_fts'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if fts.as_deref() != Some(FTS_VERSION) {
        conn.execute_batch(&format!(
            "BEGIN;
             DROP TABLE IF EXISTS chunks_fts;
             CREATE VIRTUAL TABLE chunks_fts USING fts5(
                content, content='chunks', content_rowid='id',
                tokenize=\"unicode61 remove_diacritics 2 tokenchars '_'\"
             );
             INSERT INTO chunks_fts(chunks_fts) VALUES ('rebuild');
             INSERT INTO schema_meta(key, value) VALUES ('chunks_fts', '{FTS_VERSION}')
                ON CONFLICT(key) DO UPDATE SET value = excluded.value;
             COMMIT;"
        ))?;
    }
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS chunks_fts_insert AFTER INSERT ON chunks BEGIN
            INSERT INTO chunks_fts(rowid, content) VALUES (new.id, new.content);
         END;
         CREATE TRIGGER IF NOT EXISTS chunks_fts_delete AFTER DELETE ON chunks BEGIN
            INSERT INTO chunks_fts(chunks_fts, rowid, content) VALUES ('delete', old.id, old.content);
         END;
         CREATE TRIGGER IF NOT EXISTS chunks_fts_update AFTER UPDATE OF content ON chunks BEGIN
            INSERT INTO chunks_fts(chunks_fts, rowid, content) VALUES ('delete', old.id, old.content);
            INSERT INTO chunks_fts(rowid, content) VALUES (new.id, new.content);
         END;",
    )?;
    // Scanned PDFs indexed before Hunch could OCR them: read them again once.
    let rescanned: Option<String> = conn
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'scanned_pdfs'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    if rescanned.is_none() {
        conn.execute_batch(
            "UPDATE documents SET hash = '' WHERE id IN
                (SELECT document_id FROM chunks WHERE content LIKE '%PDF has little extractable text%');
             INSERT INTO schema_meta(key, value) VALUES ('scanned_pdfs', 'ocr1');",
        )?;
    }
    Ok(())
}

const FTS_VERSION: &str = "2";

/// VACUUM INTO takes a consistent snapshot, including committed WAL pages.
pub fn init(
    path: &Path,
    legacy: &[std::path::PathBuf],
) -> Result<Connection, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(path.parent().ok_or("missing database directory")?)?;
    if !path.exists() {
        if let Some(source) = legacy.iter().find(|p| p.is_file()) {
            let old =
                Connection::open_with_flags(source, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            // Publish only a finished snapshot. Concurrent launches can share the winner.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos();
            let staging = path.with_extension(format!("{}-{now}.tmp", std::process::id()));
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&staging)?;
            let copy = old.execute(
                "VACUUM INTO ?1",
                [staging.to_str().ok_or("invalid database path")?],
            );
            let publish = copy.map(|_| std::fs::hard_link(&staging, path));
            std::fs::remove_file(staging)?;
            if let Err(error) = publish? {
                if error.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(error.into());
                }
            }
        }
    }
    let conn = open_connection(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    migrate(&conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upgrade_replaces_an_old_standalone_keyword_table_and_indexes_existing_passages() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE documents (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
                type TEXT, size INTEGER, modified_at TEXT, indexed_at TEXT, hash TEXT);
             CREATE TABLE chunks (id INTEGER PRIMARY KEY, document_id INTEGER NOT NULL, content TEXT NOT NULL,
                page_number INTEGER, slide_number INTEGER, line_start INTEGER, line_end INTEGER);
             CREATE VIRTUAL TABLE chunks_fts USING fts5(content, path, name);
             INSERT INTO documents(id, path, name) VALUES (1, 'a.txt', 'a.txt');
             INSERT INTO chunks(document_id, content) VALUES (1, 'kept passage');",
        )
        .unwrap();
        migrate(&conn).unwrap();
        migrate(&conn).unwrap();
        let found: i64 = conn
            .query_row(
                "SELECT count(*) FROM chunks_fts WHERE chunks_fts MATCH 'kept'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(found, 1);
    }

    #[test]
    fn first_launch_imports_committed_wal_rows_and_reopen_keeps_local_updates() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("hunch-migration-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("legacy.db");
        let destination = dir.join("user").join("hunch.db");
        let old = open_connection(&source).unwrap();
        old.pragma_update(None, "journal_mode", "WAL").unwrap();
        migrate(&old).unwrap();
        old.execute("INSERT INTO documents(path,name) VALUES ('a','a')", [])
            .unwrap();
        old.execute(
            "INSERT INTO activity_events(started_at) VALUES ('time')",
            [],
        )
        .unwrap();
        {
            let db = init(&destination, std::slice::from_ref(&source)).unwrap();
            assert_eq!(crate::activity::recent_activity(&db, 12).unwrap().len(), 1);
            db.execute("INSERT INTO documents(path,name) VALUES ('b','b')", [])
                .unwrap();
        }
        let db = init(&destination, std::slice::from_ref(&source)).unwrap();
        assert_eq!(crate::indexer::list_documents(&db, 400).unwrap().len(), 2);
        assert_eq!(crate::indexer::list_documents(&old, 400).unwrap().len(), 1);
        drop(db);
        drop(old);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
