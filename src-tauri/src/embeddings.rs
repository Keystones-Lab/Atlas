use serde::Deserialize;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const DIM: usize = 256;
const WORKER: &str = include_str!("embedding_worker.py");
static PROCESS: Mutex<Option<Worker>> = Mutex::new(None);
/// True while a loaded worker is available. Search reads this so it never waits
/// for the model to load: until then it answers from the keyword index alone.
static READY: AtomicBool = AtomicBool::new(false);
static LOADING: AtomicBool = AtomicBool::new(false);
/// Why the last start failed, shown to the user until a start succeeds.
static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);

#[derive(serde::Serialize, Clone)]
pub struct Status {
    /// "idle" (not started), "loading", "ready" or "unavailable".
    pub state: &'static str,
    pub message: Option<String>,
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
    Status {
        state,
        message: if state == "unavailable" { error } else { None },
    }
}

#[derive(Deserialize)]
struct Reply {
    ready: Option<bool>,
    vector: Option<Vec<f32>>,
    error: Option<String>,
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
    fn start() -> Result<Self, String> {
        // HUNCH_PYTHON names the interpreter; ATLAS_PYTHON is the name used before the rename.
        let python = std::env::var_os("HUNCH_PYTHON")
            .or_else(|| std::env::var_os("ATLAS_PYTHON"))
            .unwrap_or_else(|| {
            #[cfg(debug_assertions)]
            {
                let relative = if cfg!(windows) {
                    "../.venv/Scripts/python.exe"
                } else {
                    "../.venv/bin/python"
                };
                let local = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
                if local.is_file() {
                    return local.into_os_string();
                }
            }
            "python".into()
        });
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
            .map_err(|e| format!("Cannot start the embedding runtime. Check HUNCH_PYTHON: {e}"))?;
        let mut worker = Worker {
            input: child.stdin.take().ok_or("Missing embedding input")?,
            output: BufReader::new(child.stdout.take().ok_or("Missing embedding output")?),
            child,
        };
        let reply = worker.read()?;
        if reply.ready != Some(true) {
            return Err(reply
                .error
                .unwrap_or_else(|| "Embedding runtime failed to initialize".into()));
        }
        Ok(worker)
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
        LOADING.store(true, Ordering::SeqCst);
        let started = Worker::start();
        LOADING.store(false, Ordering::SeqCst);
        if let Ok(mut last) = LAST_ERROR.lock() {
            *last = started.as_ref().err().cloned();
        }
        *slot = Some(started?);
        READY.store(true, Ordering::SeqCst);
    }
    Ok(slot)
}

pub fn ensure_ready() -> Result<(), String> {
    worker_slot().map(|_| ())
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
