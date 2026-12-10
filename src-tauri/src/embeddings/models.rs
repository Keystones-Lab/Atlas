//! The EmbeddingGemma 2 ONNX files Hunch runs, and downloading them.
//!
//! Every file is pinned to one revision with its size and SHA-256, so a download
//! is checked before it is used and resumes where it stopped.

use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPO: &str = "onnx-community/embeddinggemma-2-ONNX";
const REVISION: &str = "daa72c51243991dfcaf9f9137d2c573d8f7790c0";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// The tokenizer and text model: all that search needs.
    Text,
    /// The image encoder, also used for video frames.
    Vision,
    Audio,
}

pub struct ModelFile {
    pub path: &'static str,
    pub size: u64,
    pub sha256: &'static str,
    pub part: Part,
}

pub const FILES: [ModelFile; 7] = [
    ModelFile {
        path: "tokenizer.json",
        size: 32_170_510,
        sha256: "4d777ef5bdc1aa36227abdfb77c3e49e7b9c892d16e1b6bda41c393504828be4",
        part: Part::Text,
    },
    ModelFile {
        path: "onnx/model_fp16.onnx",
        size: 425_780,
        sha256: "a49e227d7e0e5f4ee606d79879d084264366367bc6318f344ab179e35d4fd6a4",
        part: Part::Text,
    },
    ModelFile {
        path: "onnx/model_fp16.onnx_data",
        size: 542_085_120,
        sha256: "b9dbe09415d77c8686ba6e216a244086f4ada1608238c13f2bfaa587ba627207",
        part: Part::Text,
    },
    ModelFile {
        path: "onnx/vision_encoder_q4.onnx",
        size: 159_400,
        sha256: "7ea284226d4938f0ad921ab091f1d80a9ca699aa802984ef5cd5eec4f4761d96",
        part: Part::Vision,
    },
    ModelFile {
        path: "onnx/vision_encoder_q4.onnx_data",
        size: 108_957_696,
        sha256: "0a9d6c927334f152a33dd90874f65d6ea5228999abe6a450d3f7813677fa704c",
        part: Part::Vision,
    },
    ModelFile {
        path: "onnx/audio_encoder_quantized.onnx",
        size: 249_330,
        sha256: "04a9a9094ba76fb169e4c69be45a4b621580188654d6be59eab860eadcd42d3c",
        part: Part::Audio,
    },
    ModelFile {
        path: "onnx/audio_encoder_quantized.onnx_data",
        size: 340_058_624,
        sha256: "aa6361d898e1f1d6303f8dd2b5fabf4fd3629e15fd709e9cb06ac5cb9416a030",
        part: Part::Audio,
    },
];

pub const TEXT_MODEL: &str = "onnx/model_fp16.onnx";
pub const VISION_MODEL: &str = "onnx/vision_encoder_q4.onnx";
pub const AUDIO_MODEL: &str = "onnx/audio_encoder_quantized.onnx";
pub const TOKENIZER: &str = "tokenizer.json";

/// Bytes to download for everything.
pub fn total_size() -> u64 {
    FILES.iter().map(|f| f.size).sum()
}

/// Where the files of this revision live under the app's data folder.
pub fn dir_in(app_data: &Path) -> PathBuf {
    app_data
        .join("models")
        .join(format!("embeddinggemma-2-onnx-{}", &REVISION[..7]))
}

fn complete(dir: &Path, file: &ModelFile) -> bool {
    fs::metadata(dir.join(file.path)).is_ok_and(|m| m.len() == file.size)
}

/// Whether every file of `part` is on disk. Files are only moved into place after
/// their hash matched, so a matching size is enough here.
pub fn installed(dir: &Path, part: Part) -> bool {
    FILES
        .iter()
        .filter(|f| f.part == part)
        .all(|f| complete(dir, f))
}

/// Bytes already on disk, counting partial downloads.
fn present(dir: &Path) -> u64 {
    FILES
        .iter()
        .map(|f| {
            if complete(dir, f) {
                f.size
            } else {
                fs::metadata(partial(dir, f))
                    .map(|m| m.len().min(f.size))
                    .unwrap_or(0)
            }
        })
        .sum()
}

fn partial(dir: &Path, file: &ModelFile) -> PathBuf {
    dir.join(format!("{}.part", file.path))
}

fn agent() -> ureq::Agent {
    use ureq::tls::{TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_recv_body(Some(Duration::from_secs(60)))
        .user_agent(concat!("Hunch/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

/// Download the missing files of `parts`, in order, calling `progress(done, total)`
/// with bytes across all files. Stops early if `cancelled` returns true.
pub fn download(
    dir: &Path,
    parts: &[Part],
    progress: &dyn Fn(u64, u64),
    cancelled: &dyn Fn() -> bool,
) -> Result<(), String> {
    let total = total_size();
    let mut done = present(dir);
    progress(done, total);
    let agent = agent();
    for file in FILES.iter().filter(|f| parts.contains(&f.part)) {
        if complete(dir, file) {
            continue;
        }
        let target = dir.join(file.path);
        let part = partial(dir, file);
        if let Some(parent) = part.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        // Several attempts, each resuming from what is on disk.
        let mut attempt = 0;
        loop {
            let before = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
            let result = fetch(
                &agent,
                file,
                &part,
                &mut |bytes| {
                    done = done.saturating_add_signed(bytes);
                    progress(done, total);
                },
                cancelled,
            );
            match result {
                Ok(()) => break,
                Err(error) if cancelled() => return Err(error),
                Err(error) => {
                    let after = fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
                    // Count retries only when nothing was gained.
                    attempt = if after > before { 0 } else { attempt + 1 };
                    if attempt >= 4 {
                        return Err(format!("Could not download the AI model: {error}"));
                    }
                    done = present(dir);
                    std::thread::sleep(Duration::from_secs(2 * attempt as u64 + 1));
                }
            }
        }
        verify(&part, file)?;
        fs::rename(&part, &target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn fetch(
    agent: &ureq::Agent,
    file: &ModelFile,
    part: &Path,
    on_bytes: &mut dyn FnMut(i64),
    cancelled: &dyn Fn() -> bool,
) -> Result<(), String> {
    let mut have = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if have > file.size {
        fs::remove_file(part).map_err(|e| e.to_string())?;
        have = 0;
    }
    if have == file.size {
        return Ok(());
    }
    let url = format!(
        "https://huggingface.co/{REPO}/resolve/{REVISION}/{}",
        file.path
    );
    let mut request = agent.get(&url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let response = request.call().map_err(|e| e.to_string())?;
    let mut out = if have > 0 && response.status() == 206 {
        OpenOptions::new()
            .append(true)
            .open(part)
            .map_err(|e| e.to_string())?
    } else {
        // The server sent the whole file: start over.
        on_bytes(-(have as i64));
        File::create(part).map_err(|e| e.to_string())?
    };
    let mut body = response.into_body().into_reader();
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        if cancelled() {
            return Err("Download cancelled".into());
        }
        let read = body.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        out.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
        on_bytes(read as i64);
    }
    out.flush().map_err(|e| e.to_string())?;
    let size = fs::metadata(part).map(|m| m.len()).unwrap_or(0);
    if size != file.size {
        return Err(format!(
            "{} stopped at {size} of {} bytes",
            file.path, file.size
        ));
    }
    Ok(())
}

fn verify(part: &Path, file: &ModelFile) -> Result<(), String> {
    let mut input = File::open(part).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = input.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != file.sha256 {
        let _ = fs::remove_file(part);
        return Err(format!("{} was damaged in transit. Try again.", file.path));
    }
    Ok(())
}
