use serde::Deserialize;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const DIM: usize = 256;
const WORKER: &str = include_str!("embedding_worker.py");
static PROCESS: Mutex<Option<Worker>> = Mutex::new(None);
/// True while a loaded worker is available. Search reads this so it never waits
/// for the model to load: until then it answers from the keyword index alone.
static READY: AtomicBool = AtomicBool::new(false);
static LOADING: AtomicBool = AtomicBool::new(false);
/// What the worker is doing while it starts, and how far along (0 to 1) when known.
static STAGE: Mutex<Option<(String, Option<f32>)>> = Mutex::new(None);
/// Why the last start failed, shown to the user until a start succeeds.
static LAST_ERROR: Mutex<Option<StartError>> = Mutex::new(None);
/// The interpreter of the environment Hunch installs itself (see ai_setup).
static MANAGED_PYTHON: OnceLock<PathBuf> = OnceLock::new();

#[derive(Clone)]
struct StartError {
    message: String,
    /// "setup" when the Python runtime or its packages are missing, so the
    /// app can offer to install them. "failed" for anything else.
    code: &'static str,
}

impl StartError {
    fn setup(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: "setup" }
    }
    fn failed(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: "failed" }
    }
}

#[derive(serde::Serialize, Clone)]
pub struct Status {
    /// "idle" (not started), "loading", "ready" or "unavailable".
    pub state: &'static str,
    pub message: Option<String>,
    /// For "unavailable": "setup" (AI search is not installed) or "failed".
    pub code: Option<&'static str>,
    /// For "loading": the current step, such as "Downloading the AI model".
    pub stage: Option<String>,
    /// For "loading": progress of the current step from 0 to 1, when known.
    pub progress: Option<f32>,
}

pub fn status() -> Status {
    let error = LAST_ERROR.lock().ok().and_then(|e| e.clone());
    let state = if READY.load(Ordering::SeqCst) {
        "ready"
    } else if LOADING.load(Ordering::SeqCst) {
        "loading"
    } else if error.is_some() {
        "unavailable"
    } else {
        "idle"
    };
    let (stage, progress) = match STAGE.lock().ok().and_then(|s| s.clone()) {
        Some((stage, progress)) if state == "loading" => (Some(stage), progress),
        _ => (None, None),
    };
    let (message, code) = match error {
        Some(e) if state == "unavailable" => (Some(e.message), Some(e.code)),
        _ => (None, None),
    };
    Status { state, message, code, stage, progress }
}

/// Tell the worker where Hunch's own Python environment lives.
pub fn set_managed_python(path: PathBuf) {
    let _ = MANAGED_PYTHON.set(path);
}

/// The interpreter to run the worker with: HUNCH_PYTHON, then the environment
/// Hunch installed, then the project's .venv in development builds.
pub fn python_path() -> Option<OsString> {
    // ATLAS_PYTHON is the name used before the rename.
    if let Some(path) = std::env::var_os("HUNCH_PYTHON").or_else(|| std::env::var_os("ATLAS_PYTHON")) {
        return Some(path);
    }
    if let Some(path) = MANAGED_PYTHON.get().filter(|p| p.is_file()) {
        return Some(path.clone().into_os_string());
    }
    #[cfg(debug_assertions)]
    {
        let relative = if cfg!(windows) { "../.venv/Scripts/python.exe" } else { "../.venv/bin/python" };
        let local = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
        if local.is_file() {
            return Some(local.into_os_string());
        }
    }
    None
}

#[derive(Deserialize)]
struct Reply {
    ready: Option<bool>,
    vector: Option<Vec<f32>>,
    error: Option<String>,
    code: Option<String>,
    stage: Option<String>,
    progress: Option<f32>,
}

struct Worker {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Worker {
    fn start() -> Result<Self, StartError> {
        let python = python_path().ok_or_else(|| StartError::setup("AI search is not set up yet."))?;
        let mut command = Command::new(python);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .args(["-X", "utf8", "-u", "-c", WORKER])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| StartError::setup(format!("Cannot start Python for AI search: {e}")))?;
        let mut worker = Worker {
            input: child.stdin.take().ok_or_else(|| StartError::failed("Missing embedding input"))?,
            output: BufReader::new(
                child.stdout.take().ok_or_else(|| StartError::failed("Missing embedding output"))?,
            ),
            child,
        };
        loop {
            let reply = worker.read().map_err(StartError::failed)?;
            if let Some(stage) = reply.stage {
                if let Ok(mut current) = STAGE.lock() {
                    *current = Some((stage, reply.progress));
                }
                continue;
            }
            if reply.ready == Some(true) {
                return Ok(worker);
            }
            let message = reply.error.unwrap_or_else(|| "Embedding runtime failed to initialize".into());
            return Err(match reply.code.as_deref() {
                Some("setup") => StartError::setup(message),
                _ => StartError::failed(message),
            });
        }
    }

    fn read(&mut self) -> Result<Reply, String> {
        let mut line = String::new();
        if self
            .output
            .read_line(&mut line)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Err("The local embedding process stopped. Check the Python runtime and model installation.".into());
        }
        serde_json::from_str(&line).map_err(|e| format!("Invalid embedding response: {e}"))
    }
}

pub fn is_ready() -> bool {
    READY.load(Ordering::SeqCst)
}

fn worker_slot() -> Result<std::sync::MutexGuard<'static, Option<Worker>>, String> {
    let mut slot = PROCESS.lock().map_err(|e| e.to_string())?;
    if slot.is_none() {
        READY.store(false, Ordering::SeqCst);
        if let Ok(mut stage) = STAGE.lock() {
            *stage = Some(("Starting".into(), None));
        }
        LOADING.store(true, Ordering::SeqCst);
        let started = Worker::start();
        if let Ok(mut last) = LAST_ERROR.lock() {
            *last = started.as_ref().err().cloned();
        }
        LOADING.store(false, Ordering::SeqCst);
        *slot = Some(started.map_err(|e| e.message)?);
        READY.store(true, Ordering::SeqCst);
    }
    Ok(slot)
}

pub fn ensure_ready() -> Result<(), String> {
    worker_slot().map(|_| ())
}

/// Start loading the model on a background thread unless it is loaded or loading.
pub fn start_in_background() {
    if READY.load(Ordering::SeqCst) || LOADING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        if let Err(error) = ensure_ready() {
            eprintln!("Semantic search unavailable, using keywords only: {error}");
        }
    });
}

pub fn encode(kind: &str, value: &str, title: &str) -> Result<Vec<f32>, String> {
    let mut slot = worker_slot()?;
    let worker = slot.as_mut().ok_or("Missing embedding runtime")?;
    let request = serde_json::json!({ "kind": kind, "value": value, "title": title });
    let response = writeln!(worker.input, "{request}")
        .map_err(|e| e.to_string())
        .and_then(|_| worker.read());
    let reply = match response {
        Ok(reply) => reply,
        Err(error) => {
            READY.store(false, Ordering::SeqCst);
            *slot = None;
            return Err(error);
        }
    };
    if let Some(error) = reply.error {
        return Err(error);
    }
    reply
        .vector
        .filter(|v| v.len() == DIM && v.iter().all(|x| x.is_finite()))
        .ok_or_else(|| "Invalid EmbeddingGemma 2 vector".into())
}
