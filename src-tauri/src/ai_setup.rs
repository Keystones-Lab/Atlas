//! One-click setup for AI search: creates a private Python environment in the
//! app's data folder and installs the pinned packages into it, so nobody has to
//! open a terminal or set HUNCH_PYTHON.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const REQUIREMENTS: &str = include_str!("../embedding-requirements.txt");
/// Python versions the pinned packages have wheels for, most preferred first.
const VERSIONS: [&str; 4] = ["3.12", "3.13", "3.11", "3.14"];

#[derive(serde::Serialize, Clone)]
pub struct SetupEvent {
    /// "python", "environment", "packages", "done" or "error".
    pub step: &'static str,
    pub message: String,
    /// Extra detail, such as the package being downloaded.
    pub detail: Option<String>,
    /// For "error": "no_python" when a suitable Python must be installed first.
    pub code: Option<&'static str>,
}

impl SetupEvent {
    fn new(step: &'static str, message: impl Into<String>) -> Self {
        Self { step, message: message.into(), detail: None, code: None }
    }
}

pub fn env_dir(app_data: &Path) -> PathBuf {
    app_data.join("ai-runtime")
}

pub fn python_in(env: &Path) -> PathBuf {
    if cfg!(windows) {
        env.join("Scripts").join("python.exe")
    } else {
        env.join("bin").join("python")
    }
}

fn command(program: impl Into<OsString>) -> Command {
    let mut command = Command::new(program.into());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

/// A Python launcher and its arguments, such as `py -3.12`, for a supported version.
fn find_python() -> Option<(OsString, Vec<String>, String)> {
    let mut candidates: Vec<(OsString, Vec<String>)> = Vec::new();
    for version in VERSIONS {
        candidates.push(("py".into(), vec![format!("-{version}")]));
    }
    candidates.push(("python".into(), vec![]));
    candidates.push(("python3".into(), vec![]));
    for (program, args) in candidates {
        let output = command(&program)
            .args(&args)
            .args(["-c", "import sys; print('%d.%d' % sys.version_info[:2])"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(output) = output {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if output.status.success() && VERSIONS.contains(&version.as_str()) {
                return Some((program, args, version));
            }
        }
    }
    None
}

/// Run a command, sending each line it prints to `on_line`. On failure the
/// error ends with its last lines of output, which usually name the cause.
fn run(mut command: Command, mut on_line: impl FnMut(&str)) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let tail = Arc::new(Mutex::new(VecDeque::new()));
    let remember = |tail: &Arc<Mutex<VecDeque<String>>>, line: &str| {
        if let Ok(mut tail) = tail.lock() {
            tail.push_back(line.to_string());
            if tail.len() > 12 {
                tail.pop_front();
            }
        }
    };
    let stderr = child.stderr.take().map(|stderr| {
        let tail = tail.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                remember(&tail, &line);
            }
        })
    });
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            remember(&tail, &line);
            on_line(&line);
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some(handle) = stderr {
        let _ = handle.join();
    }
    if status.success() {
        return Ok(());
    }
    let tail = tail.lock().map(|t| t.iter().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default();
    Err(format!("exit status {status}\n{tail}"))
}

/// Install everything AI search needs. Returns the environment's interpreter.
pub fn install(app_data: &Path, emit: impl Fn(SetupEvent)) -> Result<PathBuf, SetupEvent> {
    emit(SetupEvent::new("python", "Looking for Python"));
    let Some((program, args, version)) = find_python() else {
        return Err(SetupEvent {
            code: Some("no_python"),
            ..SetupEvent::new(
                "error",
                "Hunch needs Python 3.12 for AI search. Install it, then choose Try again.",
            )
        });
    };

    let env = env_dir(app_data);
    let python = python_in(&env);
    if !python.is_file() {
        emit(SetupEvent::new("environment", format!("Creating a private environment with Python {version}")));
        let _ = std::fs::remove_dir_all(&env);
        let mut venv = command(&program);
        venv.args(&args).arg("-m").arg("venv").arg(&env);
        run(venv, |_| {}).map_err(|e| {
            SetupEvent::new("error", format!("Could not create the Python environment: {e}"))
        })?;
    }

    let requirements = env.join("requirements.txt");
    std::fs::write(&requirements, REQUIREMENTS)
        .map_err(|e| SetupEvent::new("error", format!("Could not write the package list: {e}")))?;
    emit(SetupEvent::new("packages", "Downloading AI libraries. This can take 5 to 15 minutes."));
    let mut pip = command(&python);
    pip.args(["-m", "pip", "install", "--disable-pip-version-check", "--progress-bar", "off", "-r"])
        .arg(&requirements);
    run(pip, |line| {
        let line = line.trim();
        let event = if let Some(name) = line.strip_prefix("Collecting ") {
            Some(("Downloading AI libraries. This can take 5 to 15 minutes.", name))
        } else if line.starts_with("Installing collected packages") {
            Some(("Installing AI libraries", ""))
        } else {
            None
        };
        if let Some((message, detail)) = event {
            let detail = detail.split([' ', '=', '<', '>', '[']).next().unwrap_or("").to_string();
            emit(SetupEvent {
                detail: (!detail.is_empty()).then_some(detail),
                ..SetupEvent::new("packages", message)
            });
        }
    })
    .map_err(|e| SetupEvent::new("error", format!("Installing the AI libraries failed. Check your internet connection and try again.\n{e}")))?;
    Ok(python)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requirements_are_embedded() {
        assert!(REQUIREMENTS.contains("sentence-transformers"));
    }

    /// Creates an environment and installs every package. Slow and needs the
    /// internet: cargo test --lib ai_setup -- --ignored --nocapture
    #[test]
    #[ignore]
    fn installs_into_a_fresh_folder() {
        let dir = std::env::temp_dir().join(format!("hunch-ai-setup-{}", std::process::id()));
        let python = install(&dir, |event| println!("{}: {} {:?}", event.step, event.message, event.detail))
            .map_err(|e| e.message)
            .unwrap();
        let output = Command::new(&python)
            .args(["-c", "import sentence_transformers, torch; print('ok')"])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "ok");
        let _ = std::fs::remove_dir_all(dir);
    }
}
