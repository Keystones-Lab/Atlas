use crate::embeddings;
use chrono::{DateTime, Local};
use rusqlite::{params, Connection, OptionalExtension, Result as SqlResult};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const LINES_PER_CHUNK: usize = 40;
/// Office docs / PDFs can be large; still avoid multi-hundred-MB binaries.
const MAX_FILE_BYTES: u64 = 80_000_000;

/// Folders that are not user documents (build caches). Skipping these is why
/// Desktop/Documents PDFs actually get reached instead of drowning in node_modules.
const SKIP_TOOLING_DIRS: &[&str] = &[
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
    "Coverage",
    "coverage",
    // Deep code trees on Desktop drown out real documents.
    "Programs",
    "Projects",
    "big_projects",
    ".windsurf",
    ".vscode",
    ".idea",
    "site-packages",
    "vendor",
    "migrations",
];

const INDEXABLE_EXTENSIONS: &[&str] = &[
    "txt", "md", "markdown", "rs", "ts", "tsx", "js", "jsx", "py", "css", "html", "htm", "json",
    "toml", "yaml", "yml", "csv", "log", "ini", "cfg", "conf", "xml", "sql", "sh", "bat", "ps1",
    "c", "cpp", "h", "hpp", "java", "go", "rb", "php", "r", "tex", "pdf", "docx", "pptx",
];

#[derive(Debug, Serialize, Clone)]
pub struct DocumentsType {
    pub path: String,
    pub name: String,
    pub file_type: String,
    pub size: i64,
    pub modified_at: String,
    pub indexed_at: String,
    pub hash: String,
}

#[derive(Debug, Clone)]
pub struct TextChunk {
    pub content: String,
    pub line_start: Option<i64>,
    pub line_end: Option<i64>,
    pub page_number: Option<i64>,
    pub slide_number: Option<i64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct SearchHit {
    pub chunk_id: Option<i64>,
    pub path: String,
    pub name: String,
    pub snippet: String,
    pub line_start: Option<i64>,
    pub line_end: Option<i64>,
    pub page_number: Option<i64>,
    pub slide_number: Option<i64>,
    pub file_type: String,
    pub location: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct FilePreview {
    pub path: String,
    pub name: String,
    pub file_type: String,
    pub size: i64,
    pub line_start: Option<i64>,
    pub line_end: Option<i64>,
    pub page_number: Option<i64>,
    pub slide_number: Option<i64>,
    pub location: String,
    pub content: String,
    pub query: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct IndexReport {
    /// Set when EmbeddingGemma could not load and files were indexed for keywords only.
    pub notice: Option<String>,
    pub failed: usize,
    pub first_error: Option<String>,
    pub indexed: usize,
    pub skipped: usize,
    pub scanned: usize,
    pub roots: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct IndexProgress {
    /// "scanning" (listing folders), "loading_model" or "indexing".
    pub phase: &'static str,
    pub indexed: usize,
    pub skipped: usize,
    pub scanned: usize,
    /// Files found by the folder scan; 0 while still scanning.
    pub total: usize,
    pub current_path: String,
}

fn media_kind(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "bmp" => Some("image"),
        "wav" | "flac" | "mp3" | "ogg" => Some("audio"),
        "mp4" | "mov" | "webm" | "mkv" => Some("video"),
        _ => None,
    }
}

fn is_indexable_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            media_kind(ext).is_some()
                || INDEXABLE_EXTENSIONS
                    .iter()
                    .any(|allowed| ext.eq_ignore_ascii_case(allowed))
        })
        .unwrap_or(false)
}

pub fn user_home() -> Result<PathBuf, String> {
    if let Ok(home) = std::env::var("USERPROFILE") {
        return Ok(PathBuf::from(home));
    }
    if let Ok(home) = std::env::var("HOME") {
        return Ok(PathBuf::from(home));
    }
    Err("Could not resolve user home directory".into())
}

/// Prefer real user libraries (PDFs/docs live here), not the entire profile tree.
pub fn default_index_roots() -> Result<Vec<PathBuf>, String> {
    let home = user_home()?;
    let candidates = [
        home.join("Documents"),
        home.join("Desktop"),
        home.join("Downloads"),
        home.join("Pictures"),
        home.join("Videos"),
        home.join("Music"),
        home.join("OneDrive"),
        home.join("OneDrive - Personal"),
    ];
    let mut roots = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for path in candidates {
        if path.is_dir() {
            let key = path.to_string_lossy().to_lowercase();
            if seen.insert(key) {
                roots.push(path);
            }
        }
    }
    if roots.is_empty() {
        if home.is_dir() {
            roots.push(home);
        } else {
            return Err("No indexable folders found".into());
        }
    }
    Ok(roots)
}

pub fn default_index_roots_display() -> Result<Vec<String>, String> {
    Ok(default_index_roots()?
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect())
}

pub fn list_text_files(root: &str) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    collect_files(Path::new(root), &mut paths, 0)?;
    Ok(paths)
}

fn collect_files(dir: &Path, out: &mut Vec<String>, depth: usize) -> Result<(), String> {
    if depth > 40 {
        return Ok(());
    }
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return Ok(()),
    };
    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if SKIP_TOOLING_DIRS
                    .iter()
                    .any(|s| name.eq_ignore_ascii_case(s))
                {
                    continue;
                }
            }
            collect_files(&path, out, depth + 1)?;
        } else if path.is_file() && is_indexable_file(&path) {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.eq_ignore_ascii_case("__init__.py")
                    || name.eq_ignore_ascii_case(".DS_Store")
                {
                    continue;
                }
            }
            if let Ok(meta) = path.metadata() {
                if meta.len() > MAX_FILE_BYTES {
                    continue;
                }
                // Skip empty stubs that create noise in the index.
                if meta.len() < 3 {
                    continue;
                }
            }
            out.push(path.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

pub fn path_to_document(path: &str) -> Result<DocumentsType, String> {
    let data = fs::metadata(path).map_err(|e| e.to_string())?;
    let p = Path::new(path);
    let name = p
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string();
    let file_type = p
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_string();
    let modified = data.modified().map_err(|e| e.to_string())?;
    let modified_nanos = modified
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    // Fast fingerprint: extractor version + size + mtime — bump version to force re-extract.
    let hash = format!("gemma2-256-v1:{}:{}", data.len(), modified_nanos);

    Ok(DocumentsType {
        path: path.to_string(),
        name,
        file_type,
        size: data.len() as i64,
        modified_at: DateTime::<Local>::from(modified).to_rfc3339(),
        indexed_at: Local::now().to_rfc3339(),
        hash,
    })
}

fn strip_xml_to_text(xml: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut in_tag = false;
    let mut last_space = true;
    for ch in xml.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !last_space {
                    out.push(' ');
                    last_space = true;
                }
            }
            _ if !in_tag => {
                if ch.is_whitespace() {
                    if !last_space {
                        out.push(' ');
                        last_space = true;
                    }
                } else {
                    out.push(ch);
                    last_space = false;
                }
            }
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn chunk_plain_text(text: &str) -> Vec<TextChunk> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        if text.trim().is_empty() {
            return Vec::new();
        }
        return vec![TextChunk {
            content: text.to_string(),
            line_start: Some(1),
            line_end: Some(1),
            page_number: None,
            slide_number: None,
        }];
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < lines.len() {
        let end = (start + LINES_PER_CHUNK).min(lines.len());
        let content = lines[start..end].join("\n");
        if !content.trim().is_empty() {
            chunks.push(TextChunk {
                content,
                line_start: Some((start + 1) as i64),
                line_end: Some(end as i64),
                page_number: None,
                slide_number: None,
            });
        }
        start = end;
    }
    chunks
}

fn extract_pdf_chunks(path: &str) -> Result<Vec<TextChunk>, String> {
    let bytes = fs::read(path).map_err(|e| format!("pdf read {path}: {e}"))?;
    if bytes.len() < 5 || !bytes.starts_with(b"%PDF") {
        return Err(format!("pdf {path}: not a PDF (bad header)"));
    }

    if let Ok(pages) = pdf_extract::extract_text_from_mem_by_pages(&bytes) {
        let mut out = Vec::new();
        for (i, page) in pages.into_iter().enumerate() {
            let content = page.trim().to_string();
            if content.is_empty() {
                continue;
            }
            out.push(TextChunk {
                content,
                line_start: None,
                line_end: None,
                page_number: Some((i + 1) as i64),
                slide_number: None,
            });
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }

    let text = match pdf_extract::extract_text_from_mem(&bytes) {
        Ok(t) if !t.trim().is_empty() => t,
        _ => salvage_pdf_strings(&bytes),
    };

    if text.trim().is_empty() {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        return Ok(vec![TextChunk {
            content: format!(
                "{name} (PDF has little extractable text — may be scanned or image-based)"
            ),
            line_start: None,
            line_end: None,
            page_number: Some(1),
            slide_number: None,
        }]);
    }

    let pages: Vec<&str> = text
        .split('\u{000C}')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if pages.is_empty() {
        return Ok(chunk_plain_text(&text));
    }
    let mut out = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        out.push(TextChunk {
            content: (*page).to_string(),
            line_start: None,
            line_end: None,
            page_number: Some((i + 1) as i64),
            slide_number: None,
        });
    }
    Ok(out)
}

/// Pull readable `(...)` Tj / TJ strings when pdf-extract fails (corrupt trailer, etc.).
fn salvage_pdf_strings(bytes: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(bytes);
    let mut out = String::new();
    let mut chars = lossy.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '(' {
            continue;
        }
        let mut piece = String::new();
        let mut depth = 1i32;
        let mut escaped = false;
        while let Some(c) = chars.next() {
            if escaped {
                match c {
                    'n' => piece.push('\n'),
                    'r' => piece.push('\r'),
                    't' => piece.push('\t'),
                    _ => piece.push(c),
                }
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '(' => {
                    depth += 1;
                    piece.push(c);
                }
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                    piece.push(c);
                }
                _ => piece.push(c),
            }
        }
        let trimmed = piece.trim();
        if trimmed.len() < 2 {
            continue;
        }
        // Skip binary-ish garbage.
        let printable = trimmed
            .chars()
            .filter(|c| c.is_ascii_graphic() || c.is_whitespace())
            .count();
        if printable * 10 < trimmed.chars().count() * 7 {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(trimmed);
        if out.len() > 80_000 {
            break;
        }
    }
    out
}

fn extract_docx_chunks(path: &str) -> Result<Vec<TextChunk>, String> {
    let file = fs::File::open(path).map_err(|e| format!("docx open {path}: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("docx zip {path}: {e}"))?;

    let mut combined = String::new();
    let mut names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let item = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = item.name().to_string();
        if name == "word/document.xml"
            || name.starts_with("word/header")
            || name.starts_with("word/footer")
            || name.starts_with("word/footnotes")
            || name.starts_with("word/endnotes")
        {
            names.push(name);
        }
    }
    names.sort();
    for name in names {
        let mut part = archive.by_name(&name).map_err(|e| e.to_string())?;
        let mut xml = String::new();
        part.read_to_string(&mut xml)
            .map_err(|e| format!("docx read {path}: {e}"))?;
        let with_breaks = xml
            .replace("</w:p>", "</w:p>\n")
            .replace("</a:t>", "</a:t> ");
        let text = strip_xml_to_text(&with_breaks);
        if !text.trim().is_empty() {
            if !combined.is_empty() {
                combined.push_str("\n\n");
            }
            combined.push_str(&text);
        }
    }

    if combined.trim().is_empty() {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        return Ok(vec![TextChunk {
            content: format!("{name} (Word file appears image-only — open the file to view)"),
            line_start: Some(1),
            line_end: Some(1),
            page_number: None,
            slide_number: None,
        }]);
    }
    Ok(chunk_plain_text(&combined))
}

fn extract_pptx_chunks(path: &str) -> Result<Vec<TextChunk>, String> {
    let file = fs::File::open(path).map_err(|e| format!("pptx open {path}: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("pptx zip {path}: {e}"))?;
    let mut slide_names: Vec<String> = Vec::new();
    for i in 0..archive.len() {
        let item = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = item.name().to_string();
        if name.starts_with("ppt/slides/slide") && name.ends_with(".xml") {
            slide_names.push(name);
        }
    }
    slide_names.sort_by(|a, b| {
        let num = |s: &str| {
            s.trim_start_matches("ppt/slides/slide")
                .trim_end_matches(".xml")
                .parse::<u32>()
                .unwrap_or(0)
        };
        num(a).cmp(&num(b))
    });

    let mut out = Vec::new();
    for (i, name) in slide_names.iter().enumerate() {
        let mut slide = archive.by_name(name).map_err(|e| e.to_string())?;
        let mut xml = String::new();
        slide.read_to_string(&mut xml).map_err(|e| e.to_string())?;
        let text = strip_xml_to_text(&xml);
        if text.trim().is_empty() {
            continue;
        }
        out.push(TextChunk {
            content: text,
            line_start: None,
            line_end: None,
            page_number: None,
            slide_number: Some((i + 1) as i64),
        });
    }
    if out.is_empty() {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path);
        out.push(TextChunk {
            content: format!("{name} (presentation has little extractable text — open to view)"),
            line_start: None,
            line_end: None,
            page_number: None,
            slide_number: Some(1),
        });
    }
    Ok(out)
}

/// Build location-aware chunks for any supported file type.
pub fn extract_chunks(path: &str) -> Result<Vec<TextChunk>, String> {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => extract_pdf_chunks(path),
        "docx" => extract_docx_chunks(path),
        "pptx" => extract_pptx_chunks(path),
        "ppt" => Err("Legacy .ppt is not supported — save as .pptx".into()),
        _ => {
            let bytes = fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
            Ok(chunk_plain_text(&String::from_utf8_lossy(&bytes)))
        }
    }
}

pub fn index_machine_with_progress<F>(
    conn: &Connection,
    mut on_progress: F,
) -> Result<IndexReport, String>
where
    F: FnMut(IndexProgress),
{
    let roots = default_index_roots()?;
    let mut failed = 0;
    let mut first_error = None;
    // None until the first changed file needs it; then whether the model loaded.
    let mut semantic: Option<bool> = None;
    let mut notice = None;
    let mut indexed = 0usize;
    let mut skipped = 0usize;
    let mut scanned = 0usize;

    // List every folder first so progress has a real total.
    let mut seen = std::collections::HashSet::new();
    let mut paths = Vec::new();
    for root in &roots {
        let root_str = root.to_string_lossy();
        on_progress(IndexProgress {
            phase: "scanning",
            indexed,
            skipped,
            scanned,
            total: 0,
            current_path: root_str.to_string(),
        });
        for path in list_text_files(&root_str)? {
            if seen.insert(path.clone()) {
                paths.push(path);
            }
        }
    }
    let total = paths.len();

    // Report at most ~8 times a second, so a fast run of unchanged files does
    // not flood the UI and a run of failing files still shows movement.
    let mut last_report: Option<std::time::Instant> = None;
    let mut report = |phase: &'static str, indexed, skipped, scanned, path: &str, force: bool| {
        if force || last_report.is_none_or(|t| t.elapsed().as_millis() >= 120) {
            last_report = Some(std::time::Instant::now());
            on_progress(IndexProgress {
                phase,
                indexed,
                skipped,
                scanned,
                total,
                current_path: path.to_string(),
            });
        }
    };

    for path in paths {
        scanned += 1;
        let doc = match path_to_document(&path) {
            Ok(d) => d,
            Err(_) => continue,
        };

        // Skip unchanged files (same size + mtime fingerprint). A file indexed
        // without the model is stored under a lexical fingerprint, so it is
        // embedded on a later run once the model is available.
        let stored = stored_hash(conn, &doc.path).ok().flatten();
        let unchanged = |semantic: Option<bool>| match (&stored, semantic) {
            (Some(old), Some(false)) => *old == lexical_fingerprint(&doc.hash),
            (Some(old), _) => *old == doc.hash,
            (None, _) => false,
        };
        if !unchanged(semantic) && semantic.is_none() {
            report("loading_model", indexed, skipped, scanned, "", true);
            semantic = Some(match embeddings::ensure_ready() {
                Ok(()) => true,
                Err(error) => {
                    notice = Some(format!(
                        "AI search is off, so new files were indexed for keywords only. They get AI search on the next update after it is turned on. {error}"
                    ));
                    false
                }
            });
        }
        if unchanged(semantic) {
            skipped += 1;
            report("indexing", indexed, skipped, scanned, &path, false);
            continue;
        }

        report("indexing", indexed, skipped, scanned, &path, false);
        match index_document_content(conn, &doc, semantic == Some(true)) {
            Ok(()) => indexed += 1,
            Err(error) => {
                failed += 1;
                first_error.get_or_insert_with(|| format!("{}: {error}", doc.name));
            }
        }
    }

    Ok(IndexReport {
        notice,
        failed,
        first_error,
        indexed,
        skipped,
        scanned,
        roots: roots
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

fn stored_hash(conn: &Connection, path: &str) -> SqlResult<Option<String>> {
    let value: Option<Option<String>> = conn
        .query_row(
            "SELECT hash FROM documents WHERE path = ?1",
            params![path],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?;
    Ok(value.flatten().filter(|h| !h.is_empty()))
}

fn lexical_fingerprint(hash: &str) -> String {
    format!("lexical-{hash}")
}

fn index_document_content(
    conn: &Connection,
    doc: &DocumentsType,
    semantic: bool,
) -> Result<(), String> {
    let media = media_kind(&doc.file_type);
    let stored_doc;
    let doc = if semantic {
        doc
    } else {
        stored_doc = DocumentsType {
            hash: lexical_fingerprint(&doc.hash),
            ..doc.clone()
        };
        &stored_doc
    };
    let chunks = if let Some(kind) = media {
        vec![TextChunk {
            content: format!("{} ({kind})", doc.name),
            page_number: None,
            slide_number: None,
            line_start: None,
            line_end: None,
        }]
    } else {
        extract_chunks(&doc.path)?
    };
    let mut passages = Vec::new();
    for chunk in &chunks {
        // Bound individual inputs even for single-line code and very long PDF pages.
        let mut chars = chunk.content.chars().peekable();
        while chars.peek().is_some() {
            let content: String = chars.by_ref().take(4000).collect();
            let bytes = if semantic {
                let input = if media.is_some() { &doc.path } else { &content };
                let vector = embeddings::encode(media.unwrap_or("text"), input, &doc.name)?;
                Some(
                    vector
                        .iter()
                        .flat_map(|x| x.to_le_bytes())
                        .collect::<Vec<u8>>(),
                )
            } else {
                None
            };
            passages.push((chunk, content, bytes));
        }
    }
    // Do inference before taking the write lock. A failed replacement keeps the
    // previous fingerprint, chunks and vectors together for the next retry.
    let save = || -> SqlResult<()> {
        let tx = conn.unchecked_transaction()?;
        let id = upsert_document(&tx, doc)?;
        tx.execute("DELETE FROM chunks WHERE document_id = ?1", [id])?;
        for (chunk, content, bytes) in passages {
            tx.execute("INSERT INTO chunks(document_id, content, page_number, slide_number, line_start, line_end)
                        VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, content, chunk.page_number, chunk.slide_number, chunk.line_start, chunk.line_end])?;
            if let Some(bytes) = bytes {
                tx.execute(
                    "INSERT INTO gemma2_vectors(chunk_id, embedding) VALUES (?1, ?2)",
                    params![tx.last_insert_rowid(), bytes],
                )?;
            }
        }
        tx.commit()
    };
    save().map_err(|e| e.to_string())
}

pub fn upsert_document(conn: &Connection, event: &DocumentsType) -> SqlResult<i64> {
    conn.execute(
        "INSERT INTO documents (path, name, type, size, modified_at, indexed_at, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(path) DO UPDATE SET
           name = excluded.name,
           type = excluded.type,
           size = excluded.size,
           modified_at = excluded.modified_at,
           indexed_at = excluded.indexed_at,
           hash = excluded.hash",
        params![
            event.path,
            event.name,
            event.file_type,
            event.size,
            event.modified_at,
            event.indexed_at,
            event.hash,
        ],
    )?;
    conn.query_row(
        "SELECT id FROM documents WHERE path = ?1",
        params![event.path],
        |row| row.get(0),
    )
}

pub fn list_documents(conn: &Connection, limit: i64) -> SqlResult<Vec<DocumentsType>> {
    let mut stmt = conn.prepare(
        "SELECT path, name, type, size, modified_at, indexed_at, hash
         FROM documents
         ORDER BY indexed_at DESC, id DESC
         LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |row| {
        Ok(DocumentsType {
            path: row.get(0)?,
            name: row.get(1)?,
            file_type: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            size: row.get::<_, Option<i64>>(3)?.unwrap_or(0),
            modified_at: row.get::<_, Option<String>>(4)?.unwrap_or_default(),
            indexed_at: row.get::<_, Option<String>>(5)?.unwrap_or_default(),
            hash: row.get::<_, Option<String>>(6)?.unwrap_or_default(),
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn hit_location(
    page: Option<i64>,
    slide: Option<i64>,
    start: Option<i64>,
    end: Option<i64>,
) -> String {
    if let Some(p) = page {
        return format!("Page {p}");
    }
    if let Some(s) = slide {
        return format!("Slide {s}");
    }
    match (start, end) {
        (Some(a), Some(b)) if a == b => format!("Line {a}"),
        (Some(a), Some(b)) => format!("Lines {a}–{b}"),
        _ => "Match".into(),
    }
}

/// Hybrid search: exact filename matches first, then passages ranked by fusing
/// BM25 keyword ranks with EmbeddingGemma cosine ranks. Without a loaded model
/// it still answers from the keyword index, so search never blocks on Python.
pub fn search(conn: &Connection, query: &str, limit: usize) -> Result<Vec<SearchHit>, String> {
    let query = query.trim();
    if query.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let has_vectors: bool = conn
        .query_row("SELECT EXISTS(SELECT 1 FROM gemma2_vectors)", [], |r| {
            r.get(0)
        })
        .map_err(|e| e.to_string())?;
    let vector = if has_vectors && embeddings::is_ready() {
        embeddings::encode("query", query, "").unwrap_or_else(|error| {
            eprintln!("Semantic search skipped: {error}");
            Vec::new()
        })
    } else {
        Vec::new()
    };
    ranked_hits(conn, query, &vector, limit).map_err(|e| e.to_string())
}

/// Turn free text into a forgiving FTS5 query: every word is quoted (so input
/// such as `C++` or `-v` cannot break the syntax) and any word may match. The
/// last word also matches as a prefix, for search-as-you-type.
fn build_fts_query(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
        .take(16)
        .map(|w| format!("\"{w}\""))
        .collect();
    let mut fts = words.join(" OR ");
    if fts.is_empty() {
        return None;
    }
    if query.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
        fts.push('*');
    }
    Some(fts)
}

/// Reciprocal Rank Fusion constant from Cormack et al. (2009). It lets a passage
/// that both retrievers agree on beat one that tops only a single list.
const RRF_K: f32 = 60.0;

fn ranked_hits(
    conn: &Connection,
    query: &str,
    vector: &[f32],
    limit: usize,
) -> SqlResult<Vec<SearchHit>> {
    let tx = conn.unchecked_transaction()?;
    let mut hits = Vec::new();
    let mut names = tx.prepare(
        "SELECT path, name, COALESCE(type, '') FROM documents
         WHERE instr(lower(name), lower(?1)) > 0 OR instr(lower(path), lower(?1)) > 0
         ORDER BY (lower(name) = lower(?1)) DESC, name, path LIMIT ?2",
    )?;
    for row in names.query_map(params![query, limit as i64], |r| {
        Ok(SearchHit {
            chunk_id: None,
            path: r.get(0)?,
            name: r.get(1)?,
            file_type: r.get(2)?,
            snippet: "Matched by filename or path".into(),
            location: "Filename".into(),
            line_start: None,
            line_end: None,
            page_number: None,
            slide_number: None,
        })
    })? {
        hits.push(row?);
    }
    // Keep literal navigation available without letting a common folder name
    // consume every slot before a content match can be shown.
    let extra_names = hits.split_off(hits.len().min(3).min(limit));
    let remaining = limit - hits.len();
    if remaining == 0 {
        return Ok(hits);
    }
    let pool = (remaining * 2).max(50);
    let mut fused: std::collections::HashMap<i64, f32> = std::collections::HashMap::new();
    let mut snippets: std::collections::HashMap<i64, String> = std::collections::HashMap::new();

    if let Some(fts) = build_fts_query(query) {
        let mut stmt = tx.prepare(
            "SELECT rowid, snippet(chunks_fts, 0, '⟦', '⟧', '…', 24) FROM chunks_fts
             WHERE chunks_fts MATCH ?1 ORDER BY bm25(chunks_fts) LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![fts, pool as i64], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        for (rank, row) in rows.enumerate() {
            let (id, snippet) = row?;
            *fused.entry(id).or_default() += 1.0 / (RRF_K + rank as f32 + 1.0);
            snippets.insert(id, snippet);
        }
    }

    if !vector.is_empty() {
        // Both sides are unit vectors. Their dot product is cosine similarity.
        // Retain just the best K IDs while streaming the on-disk vectors.
        let mut ranked: Vec<(f32, i64)> = Vec::with_capacity(pool + 1);
        let mut scan = tx.prepare("SELECT chunk_id, embedding FROM gemma2_vectors")?;
        let mut rows = scan.query([])?;
        while let Some(row) = rows.next()? {
            let blob = row.get_ref(1)?.as_blob()?;
            if blob.len() != vector.len() * 4 {
                continue;
            }
            let score: f32 = blob
                .chunks_exact(4)
                .zip(vector)
                .map(|(b, q)| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) * q)
                .sum();
            let pos = ranked.partition_point(|(other, _)| *other >= score);
            if pos < pool {
                ranked.insert(pos, (score, row.get(0)?));
                ranked.truncate(pool);
            }
        }
        for (rank, (_, id)) in ranked.into_iter().enumerate() {
            *fused.entry(id).or_default() += 1.0 / (RRF_K + rank as f32 + 1.0);
        }
    }

    let mut order: Vec<(i64, f32)> = fused.into_iter().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    order.truncate(remaining);

    let mut select = tx.prepare(
        "SELECT d.path, d.name, d.type, substr(c.content,1,200), c.line_start, c.line_end, c.page_number, c.slide_number
         FROM chunks c JOIN documents d ON d.id = c.document_id WHERE c.id = ?1")?;
    for (id, _) in order {
        let hit = select
            .query_row([id], |r| {
                let (start, end, page, slide) = (r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?);
                Ok(SearchHit {
                    chunk_id: Some(id),
                    path: r.get(0)?,
                    name: r.get(1)?,
                    file_type: r.get(2)?,
                    snippet: r.get(3)?,
                    line_start: start,
                    line_end: end,
                    page_number: page,
                    slide_number: slide,
                    location: hit_location(page, slide, start, end),
                })
            })
            .optional()?;
        if let Some(mut hit) = hit {
            if let Some(snippet) = snippets.remove(&id) {
                hit.snippet = snippet;
            }
            hits.push(hit);
        }
    }
    hits.extend(extra_names.into_iter().take(limit - hits.len()));
    Ok(hits)
}

pub fn file_preview(
    conn: &Connection,
    chunk_id: Option<i64>,
    path: &str,
    line_start: Option<i64>,
    line_end: Option<i64>,
    page_number: Option<i64>,
    slide_number: Option<i64>,
    query: &str,
) -> Result<FilePreview, String> {
    let (name, file_type, size) = conn
        .query_row(
            "SELECT name, COALESCE(type, ''), COALESCE(size, 0) FROM documents WHERE path = ?1",
            [path],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .map_err(|e| e.to_string())?;
    let filename_hit = [line_start, line_end, page_number, slide_number]
        .iter()
        .all(Option::is_none);
    let content: Option<String> = conn.query_row(
        "SELECT c.content FROM chunks c JOIN documents d ON d.id = c.document_id
         WHERE d.path = ?1 AND (?7 IS NULL OR c.id = ?7) AND (?2 OR
            (c.line_start IS ?3 AND c.line_end IS ?4 AND c.page_number IS ?5 AND c.slide_number IS ?6))
         ORDER BY c.id LIMIT 1",
        params![path, filename_hit, line_start, line_end, page_number, slide_number, chunk_id],
        |row| row.get(0),
    ).optional().map_err(|e| e.to_string())?;
    let content = content.unwrap_or_else(|| {
        "This passage is no longer indexed. Search again or open the file.".into()
    });
    let location = if filename_hit {
        "File".into()
    } else {
        hit_location(page_number, slide_number, line_start, line_end)
    };
    Ok(FilePreview {
        path: path.to_string(),
        name,
        file_type,
        size,
        line_start,
        line_end,
        page_number,
        slide_number,
        location,
        content,
        query: query.to_string(),
    })
}

/// Open a file; for PDFs try to jump near the page when the OS viewer supports it.
pub fn open_document(path: &str, page_number: Option<i64>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        if let Some(page) = page_number {
            let target = format!("{path}#page={page}");
            let _ = Command::new("cmd")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/C", "start", "", &target])
                .status();
            return Ok(());
        }
        Command::new("cmd")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["/C", "start", "", path])
            .status()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (path, page_number);
        Err("open_document: unsupported OS".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::database::migrate(&conn).unwrap();
        conn.execute(
            "INSERT INTO documents(id, path, name, type) VALUES (1,'notes.rs','notes.rs','rs')",
            [],
        )
        .unwrap();
        conn
    }

    #[test]
    fn repeated_previews_find_the_selected_chunk_beyond_the_first_twelve() {
        let conn = fixture();
        for n in 1..=20 {
            conn.execute(
                "INSERT INTO chunks(document_id,content,line_start,line_end)
                 VALUES (1, ?1, ?2, ?3)",
                params![format!("passage {n}"), 40 * n - 39, 40 * n],
            )
            .unwrap();
        }
        for n in [1, 20, 2, 19] {
            let preview = file_preview(
                &conn,
                Some(n),
                "notes.rs",
                Some(40 * n - 39),
                Some(40 * n),
                None,
                None,
                "passage",
            )
            .unwrap();
            assert_eq!(preview.content, format!("passage {n}"));
        }
        let missing =
            file_preview(&conn, None, "notes.rs", None, None, Some(27), None, "").unwrap();
        assert!(missing.content.contains("no longer indexed"));
    }

    #[test]
    fn ranking_and_preview_use_the_same_passage_id() {
        let conn = fixture();
        let mut query = vec![0.0_f32; embeddings::DIM];
        query[0] = 1.0;
        for (i, score) in [0.1_f32, 0.9, 0.4].into_iter().enumerate() {
            conn.execute(
                "INSERT INTO chunks(document_id, content, page_number) VALUES (1, ?1, 2)",
                [format!("part {i}")],
            )
            .unwrap();
            let id = conn.last_insert_rowid();
            let mut v = vec![0.0_f32; embeddings::DIM];
            v[0] = score;
            v[1] = (1.0 - score * score).sqrt();
            let blob: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            conn.execute(
                "INSERT INTO gemma2_vectors VALUES (?1, ?2)",
                params![id, blob],
            )
            .unwrap();
        }
        let hits = ranked_hits(&conn, "concept", &query, 2).unwrap();
        assert_eq!(
            hits.iter().map(|h| h.snippet.as_str()).collect::<Vec<_>>(),
            ["part 1", "part 2"]
        );
        let selected = &hits[0];
        assert_eq!(
            file_preview(
                &conn,
                selected.chunk_id,
                &selected.path,
                None,
                None,
                selected.page_number,
                None,
                ""
            )
            .unwrap()
            .content,
            selected.snippet
        );
    }
    fn add_chunk(conn: &Connection, content: &str, vector: Option<f32>) -> i64 {
        conn.execute(
            "INSERT INTO chunks(document_id, content, line_start, line_end) VALUES (1, ?1, 1, 1)",
            [content],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        if let Some(score) = vector {
            let mut v = vec![0.0_f32; embeddings::DIM];
            v[0] = score;
            v[1] = (1.0 - score * score).sqrt();
            let blob: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
            conn.execute(
                "INSERT INTO gemma2_vectors VALUES (?1, ?2)",
                params![id, blob],
            )
            .unwrap();
        }
        id
    }

    #[test]
    fn keyword_search_works_without_the_model_and_highlights_exact_tokens() {
        let conn = fixture();
        add_chunk(
            &conn,
            "Deploy failed with ERR_4021 on the build server",
            None,
        );
        add_chunk(
            &conn,
            "Quarterly invoice summary for the finance team",
            None,
        );
        let hits = search(&conn, "err_4021", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert!(
            hits[0].snippet.contains("⟦ERR_4021⟧"),
            "{}",
            hits[0].snippet
        );
        // Prefix match on the word still being typed, and FTS syntax is inert.
        assert_eq!(search(&conn, "quarter", 5).unwrap().len(), 1);
        assert!(search(&conn, "\"\" OR -NEAR(", 5).is_ok());
    }

    #[test]
    fn fusion_ranks_a_passage_both_retrievers_agree_on_first() {
        let conn = fixture();
        let semantic_only = add_chunk(&conn, "how to fix a dripping tap", Some(0.95));
        let both = add_chunk(&conn, "replace the washer in the faucet", Some(0.9));
        let keyword_only = add_chunk(&conn, "washer and dryer manual", None);
        let mut query = vec![0.0_f32; embeddings::DIM];
        query[0] = 1.0;
        let hits = ranked_hits(&conn, "washer", &query, 3).unwrap();
        let ids: Vec<_> = hits.iter().map(|h| h.chunk_id.unwrap()).collect();
        assert_eq!(ids[0], both);
        assert!(ids.contains(&semantic_only) && ids.contains(&keyword_only));
    }

    #[test]
    fn keyword_index_follows_reindexing() {
        let conn = fixture();
        add_chunk(&conn, "alpha", None);
        assert_eq!(search(&conn, "alpha", 5).unwrap().len(), 1);
        conn.execute("DELETE FROM chunks WHERE document_id = 1", [])
            .unwrap();
        add_chunk(&conn, "beta", None);
        assert!(search(&conn, "alpha", 5).unwrap().is_empty());
        assert_eq!(search(&conn, "beta", 5).unwrap().len(), 1);
    }

    #[test]
    fn without_the_model_files_are_kept_for_keywords_and_marked_for_embedding() {
        let dir = std::env::temp_dir().join(format!("hunch-lexical-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("note.txt");
        std::fs::write(&path, "Invoice INV-2291 is overdue").unwrap();
        let conn = fixture();
        let doc = path_to_document(path.to_str().unwrap()).unwrap();
        index_document_content(&conn, &doc, false).unwrap();
        let stored = stored_hash(&conn, &doc.path).unwrap().unwrap();
        assert_eq!(stored, lexical_fingerprint(&doc.hash));
        assert_ne!(stored, doc.hash);
        assert_eq!(search(&conn, "INV-2291", 5).unwrap()[0].name, "note.txt");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "requires the local EmbeddingGemma 2 runtime and weights"]
    fn local_model_indexes_and_retrieves_an_actual_file() {
        let dir = std::env::temp_dir().join(format!("hunch-search-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let conn = fixture();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        let path = dir.join("a.txt");
        let other = dir.join("b.txt");
        std::fs::write(
            &path,
            "Replace the worn washer to stop a dripping water tap.",
        )
        .unwrap();
        std::fs::write(&other, "The orchestra will perform a piano concerto.").unwrap();
        for file in [&path, &other] {
            let doc = path_to_document(file.to_str().unwrap()).unwrap();
            index_document_content(&conn, &doc, true).unwrap();
            assert_eq!(stored_hash(&conn, &doc.path).unwrap(), Some(doc.hash));
        }
        embeddings::ensure_ready().unwrap();
        let hits = search(&conn, "How do I repair a leaking sink?", 2).unwrap();
        assert_eq!(hits[0].name, "a.txt");
        let hit = &hits[0];
        assert!(file_preview(
            &conn,
            hit.chunk_id,
            &hit.path,
            hit.line_start,
            hit.line_end,
            hit.page_number,
            hit.slide_number,
            ""
        )
        .unwrap()
        .content
        .contains("washer"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
