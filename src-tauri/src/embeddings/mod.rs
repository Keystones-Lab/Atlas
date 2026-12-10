//! EmbeddingGemma 2, run inside Hunch through ONNX Runtime.
//!
//! Text, images, audio and video become 256-number vectors in one space, so a
//! typed query finds a photo, a recording or a PDF page by what it means. The
//! model files are downloaded once (see `models`) and load in a second or two.

pub mod models;
pub mod preprocess;

use models::Part;
use ort::session::{builder::GraphOptimizationLevel, Session};
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// Vectors are cut to their first 256 numbers (Matryoshka) and renormalised.
pub const DIM: usize = 256;
/// Soft tokens per picture and per video frame: about 3 seconds of work each
/// on a 6-core PC, and within 2% of the full 280-token reading.
const IMAGE_TOKENS: usize = 140;
const MAX_VIDEO_FRAMES: usize = 8;
const MAX_TOKENS: usize = 2048;

const BOS: i64 = 2;
const EOS: i64 = 1;
const BEGIN_IMAGE: i64 = 255_999;
const BEGIN_AUDIO: i64 = 256_000;
const IMAGE_TOKEN: i64 = 258_880;
const AUDIO_TOKEN: i64 = 258_881;
const END_IMAGE: i64 = 258_882;
const END_AUDIO: i64 = 258_883;
const VIDEO_TOKEN: i64 = 258_884;

struct TextModel {
    session: Session,
    tokenizer: tokenizers::Tokenizer,
}

static DIR: OnceLock<PathBuf> = OnceLock::new();
static ENVIRONMENT: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();
static TEXT: Mutex<Option<TextModel>> = Mutex::new(None);
static VISION: Mutex<Option<Session>> = Mutex::new(None);
static AUDIO: Mutex<Option<Session>> = Mutex::new(None);

/// True once the text model is loaded. Search reads this so it never waits for
/// the model: until then it answers from the keyword index alone.
static READY: AtomicBool = AtomicBool::new(false);
static LOADING: AtomicBool = AtomicBool::new(false);
static DOWNLOADING: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static DOWNLOADED: AtomicU64 = AtomicU64::new(0);
/// Why the last start or download failed, shown until one succeeds.
static LAST_ERROR: Mutex<Option<(String, &'static str)>> = Mutex::new(None);

#[derive(serde::Serialize, Clone)]
pub struct Status {
    /// "idle", "loading", "ready" or "unavailable".
    pub state: &'static str,
    pub message: Option<String>,
    /// For "unavailable": "setup" (the model is not downloaded yet), "download"
    /// (a download failed) or "failed" (the model would not load).
    pub code: Option<&'static str>,
    /// For "loading": the current step, such as "Downloading the AI model".
    pub stage: Option<String>,
    /// For "loading": progress of the current step from 0 to 1, when known.
    pub progress: Option<f32>,
    /// Bytes downloaded and to download, while downloading.
    pub downloaded: Option<u64>,
    pub download_size: u64,
}

/// Point the engine at the app's data folder. `HUNCH_MODEL_DIR` overrides it.
/// If the text model is not there but is in one of `earlier` data folders (from
/// before the app's folder was renamed), that copy is used instead of
/// downloading it again.
pub fn set_data_dir(app_data: &Path, earlier: &[PathBuf]) {
    let dir = std::env::var_os("HUNCH_MODEL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let current = models::dir_in(app_data);
            if models::installed(&current, Part::Text) {
                return current;
            }
            earlier
                .iter()
                .map(|d| models::dir_in(d))
                .find(|d| models::installed(d, Part::Text))
                .unwrap_or(current)
        });
    let _ = DIR.set(dir);
}

fn dir() -> Result<&'static PathBuf, String> {
    DIR.get()
        .ok_or_else(|| "The AI model folder is not set".to_string())
}

/// Whether search can use AI: the text model is on disk.
pub fn installed() -> bool {
    dir().is_ok_and(|d| models::installed(d, Part::Text))
}

pub fn status() -> Status {
    let error = LAST_ERROR.lock().ok().and_then(|e| e.clone());
    let downloading = DOWNLOADING.load(Ordering::SeqCst);
    let total = models::total_size();
    let base = Status {
        state: "idle",
        message: None,
        code: None,
        stage: None,
        progress: None,
        downloaded: None,
        download_size: total,
    };
    if downloading {
        let done = DOWNLOADED.load(Ordering::SeqCst);
        return Status {
            state: "loading",
            stage: Some("Downloading the AI model".into()),
            progress: Some((done as f64 / total as f64).min(1.0) as f32),
            downloaded: Some(done),
            ..base
        };
    }
    if READY.load(Ordering::SeqCst) {
        return Status {
            state: "ready",
            ..base
        };
    }
    if LOADING.load(Ordering::SeqCst) {
        return Status {
            state: "loading",
            stage: Some("Loading the AI model".into()),
            ..base
        };
    }
    if let Some((message, code)) = error {
        return Status {
            state: "unavailable",
            message: Some(message),
            code: Some(code),
            ..base
        };
    }
    if !installed() {
        return Status {
            state: "unavailable",
            message: Some("AI search is not turned on yet.".into()),
            code: Some("setup"),
            ..base
        };
    }
    base
}

pub fn is_ready() -> bool {
    READY.load(Ordering::SeqCst)
}

fn set_error(error: Option<(String, &'static str)>) {
    if let Ok(mut last) = LAST_ERROR.lock() {
        *last = error;
    }
}

fn environment() -> Result<&'static ort::environment::Environment, String> {
    ENVIRONMENT
        .get_or_init(|| {
            ort::init()
                .with_name("hunch")
                .with_telemetry(false)
                .build()
                .map_err(|e| format!("ONNX Runtime did not start: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn load_session(file: &str) -> Result<Session, String> {
    let path = dir()?.join(file);
    // Leave half the cores to the rest of the PC while indexing runs.
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let threads = (threads / 2).clamp(2, 8);
    Session::builder(environment()?)
        .and_then(|b| {
            b.with_optimization_level(GraphOptimizationLevel::Level3)
                .map_err(Into::into)
        })
        .and_then(|b| b.with_intra_threads(threads).map_err(Into::into))
        .and_then(|mut b| b.commit_from_file(&path))
        .map_err(|e| format!("Could not load {file}: {e}"))
}

/// Load the text model if it is not loaded. Fails with code "setup" until the
/// model is downloaded.
pub fn ensure_ready() -> Result<(), String> {
    let mut slot = TEXT.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Ok(());
    }
    if !installed() {
        let message = "AI search is not turned on yet.".to_string();
        set_error(None);
        return Err(message);
    }
    LOADING.store(true, Ordering::SeqCst);
    let loaded = (|| -> Result<TextModel, String> {
        let tokenizer = tokenizers::Tokenizer::from_file(dir()?.join(models::TOKENIZER))
            .map_err(|e| format!("Could not read the tokenizer: {e}"))?;
        let session = load_session(models::TEXT_MODEL)?;
        let mut model = TextModel { session, tokenizer };
        // The first run sets up kernels; do it now rather than on the first search.
        run_text(
            &mut model,
            "task: search result | query: warm up",
            &[],
            None,
        )?;
        Ok(model)
    })();
    LOADING.store(false, Ordering::SeqCst);
    match loaded {
        Ok(model) => {
            *slot = Some(model);
            set_error(None);
            READY.store(true, Ordering::SeqCst);
            Ok(())
        }
        Err(message) => {
            set_error(Some((message.clone(), "failed")));
            Err(message)
        }
    }
}

/// Load the model on a background thread if it is downloaded and not loaded.
pub fn start_in_background() {
    if READY.load(Ordering::SeqCst) || LOADING.load(Ordering::SeqCst) || !installed() {
        return;
    }
    std::thread::spawn(|| {
        if let Err(error) = ensure_ready() {
            eprintln!("AI search unavailable, using keywords only: {error}");
        }
    });
}

/// Download whatever is missing, then load the model. Returns at once if a
/// download is already running.
pub fn install() -> Result<(), String> {
    if DOWNLOADING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    CANCEL.store(false, Ordering::SeqCst);
    set_error(None);
    let result = dir().and_then(|dir| {
        models::download(
            dir,
            &[Part::Text, Part::Vision, Part::Audio],
            &|done, _| DOWNLOADED.store(done, Ordering::SeqCst),
            &|| CANCEL.load(Ordering::SeqCst),
        )
    });
    DOWNLOADING.store(false, Ordering::SeqCst);
    match result {
        Ok(()) => ensure_ready(),
        Err(error) => {
            if !CANCEL.load(Ordering::SeqCst) {
                set_error(Some((error.clone(), "download")));
            }
            Err(error)
        }
    }
}

/// Stop a running download. What arrived so far is kept for next time.
pub fn cancel_install() {
    CANCEL.store(true, Ordering::SeqCst);
}

fn tokens(model: &TextModel, text: &str) -> Result<Vec<i64>, String> {
    let encoding = model
        .tokenizer
        .encode(text, true)
        .map_err(|e| e.to_string())?;
    let mut ids: Vec<i64> = encoding.get_ids().iter().map(|&id| id as i64).collect();
    if ids.len() > MAX_TOKENS {
        ids.truncate(MAX_TOKENS - 1);
        ids.push(EOS);
    }
    Ok(ids)
}

/// Features from the image, video or audio encoder, as rows of 512 numbers.
enum Media {
    Image(Vec<f32>),
    Video(Vec<f32>),
    Audio(Vec<f32>),
}

fn run_text(
    model: &mut TextModel,
    text: &str,
    ids: &[i64],
    media: Option<Media>,
) -> Result<Vec<f32>, String> {
    let ids = if ids.is_empty() {
        tokens(model, text)?
    } else {
        ids.to_vec()
    };
    let length = ids.len();
    let empty = || Tensor::from_array(([0usize, 512], Vec::<f32>::new()));
    let features = |values: Vec<f32>| Tensor::from_array(([values.len() / 512, 512], values));
    let (image, video, audio) = match media {
        None => (empty(), empty(), empty()),
        Some(Media::Image(v)) => (features(v), empty(), empty()),
        Some(Media::Video(v)) => (empty(), features(v), empty()),
        Some(Media::Audio(v)) => (empty(), empty(), features(v)),
    };
    let outputs = model
        .session
        .run(ort::inputs![
            "input_ids" => Tensor::from_array(([1usize, length], ids)).map_err(|e| e.to_string())?,
            "attention_mask" => Tensor::from_array(([1usize, length], vec![1i64; length])).map_err(|e| e.to_string())?,
            "image_features" => image.map_err(|e| e.to_string())?,
            "video_features" => video.map_err(|e| e.to_string())?,
            "audio_features" => audio.map_err(|e| e.to_string())?,
        ])
        .map_err(|e| format!("The AI model failed: {e}"))?;
    let (_, values) = outputs["sentence_embedding"]
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    truncate(values)
}

fn truncate(values: &[f32]) -> Result<Vec<f32>, String> {
    if values.len() < DIM {
        return Err("The AI model returned a short vector".into());
    }
    let mut vector = values[..DIM].to_vec();
    let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    if !norm.is_finite() || norm == 0.0 {
        return Err("The AI model returned an empty vector".into());
    }
    vector.iter_mut().for_each(|x| *x /= norm);
    Ok(vector)
}

/// Load an encoder for pictures or sound, downloading it first if needed.
fn media_session(
    slot: &'static Mutex<Option<Session>>,
    part: Part,
    file: &str,
) -> Result<std::sync::MutexGuard<'static, Option<Session>>, String> {
    let mut guard = slot.lock().map_err(|e| e.to_string())?;
    if guard.is_none() {
        let dir = dir()?;
        if !models::installed(dir, part) {
            models::download(dir, &[part], &|_, _| {}, &|| CANCEL.load(Ordering::SeqCst))?;
        }
        *guard = Some(load_session(file)?);
    }
    Ok(guard)
}

/// Run the vision encoder on one picture or video frame.
fn image_features(image: &image::RgbImage) -> Result<Vec<f32>, String> {
    let patches = preprocess::image_patches(image, IMAGE_TOKENS)?;
    let mut guard = media_session(&VISION, Part::Vision, models::VISION_MODEL)?;
    let session = guard.as_mut().ok_or("The image model is not loaded")?;
    let n = patches.max_patches;
    let outputs = session
        .run(ort::inputs![
            "pixel_values" => Tensor::from_array(([1usize, n, preprocess::PATCH_VALUES], patches.values)).map_err(|e| e.to_string())?,
            "pixel_position_ids" => Tensor::from_array(([1usize, n, 2], patches.positions)).map_err(|e| e.to_string())?,
        ])
        .map_err(|e| format!("The image model failed: {e}"))?;
    let (_, values) = outputs["image_features"]
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    Ok(values.to_vec())
}

fn audio_features(samples: &[f32]) -> Result<Vec<f32>, String> {
    let features = preprocess::audio_features(samples)?;
    let mut guard = media_session(&AUDIO, Part::Audio, models::AUDIO_MODEL)?;
    let session = guard.as_mut().ok_or("The audio model is not loaded")?;
    let frames = features.frames;
    let outputs = session
        .run(ort::inputs![
            "input_features" => Tensor::from_array(([1usize, frames, preprocess::MEL_BINS], features.values)).map_err(|e| e.to_string())?,
            "input_features_mask" => Tensor::from_array(([1usize, frames], features.mask)).map_err(|e| e.to_string())?,
        ])
        .map_err(|e| format!("The audio model failed: {e}"))?;
    let (_, values) = outputs["audio_features"]
        .try_extract_tensor::<f32>()
        .map_err(|e| e.to_string())?;
    Ok(values.to_vec())
}

/// Token ids for media alone: the begin marker, one placeholder per feature row,
/// the end marker.
fn media_ids(begin: i64, token: i64, end: i64, rows: usize) -> Vec<i64> {
    let mut ids = Vec::with_capacity(rows + 4);
    ids.extend([BOS, begin]);
    ids.extend(std::iter::repeat_n(token, rows));
    ids.extend([end, EOS]);
    ids
}

fn with_text<T>(run: impl FnOnce(&mut TextModel) -> Result<T, String>) -> Result<T, String> {
    ensure_ready()?;
    let mut slot = TEXT.lock().map_err(|e| e.to_string())?;
    let model = slot.as_mut().ok_or("The AI model is not loaded")?;
    run(model)
}

pub fn decode_image(path: &Path) -> Result<image::RgbImage, String> {
    let reader = image::ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?;
    let mut reader = reader;
    reader.no_limits();
    Ok(reader
        .decode()
        .map_err(|e| format!("Unreadable image: {e}"))?
        .to_rgb8())
}

pub fn encode_image(image: &image::RgbImage) -> Result<Vec<f32>, String> {
    let features = image_features(image)?;
    let ids = media_ids(BEGIN_IMAGE, IMAGE_TOKEN, END_IMAGE, features.len() / 512);
    with_text(|model| run_text(model, "", &ids, Some(Media::Image(features))))
}

pub fn encode_audio(samples: &[f32]) -> Result<Vec<f32>, String> {
    let features = audio_features(samples)?;
    let ids = media_ids(BEGIN_AUDIO, AUDIO_TOKEN, END_AUDIO, features.len() / 512);
    with_text(|model| run_text(model, "", &ids, Some(Media::Audio(features))))
}

/// A video is read as up to eight evenly spaced frames.
pub fn encode_video(frames: &[image::RgbImage]) -> Result<Vec<f32>, String> {
    if frames.is_empty() {
        return Err("The video has no frames".into());
    }
    let mut ids = vec![BOS];
    let mut all = Vec::new();
    for frame in frames.iter().take(MAX_VIDEO_FRAMES) {
        let features = image_features(frame)?;
        ids.push(BEGIN_IMAGE);
        ids.extend(std::iter::repeat_n(VIDEO_TOKEN, features.len() / 512));
        ids.push(END_IMAGE);
        all.extend(features);
    }
    ids.push(EOS);
    with_text(|model| run_text(model, "", &ids, Some(Media::Video(all))))
}

/// How many frames to read from a video of `seconds`: one a second, up to eight.
pub fn video_frame_count(seconds: f64) -> usize {
    (seconds.round() as usize).clamp(1, MAX_VIDEO_FRAMES)
}

/// A search query, with the prompt the model was trained with.
pub fn encode_query(query: &str) -> Result<Vec<f32>, String> {
    with_text(|model| {
        run_text(
            model,
            &format!("task: search result | query: {query}"),
            &[],
            None,
        )
    })
}

/// A passage of a document, with its file name as the title.
pub fn encode_document(title: &str, text: &str) -> Result<Vec<f32>, String> {
    let title = if title.trim().is_empty() {
        "none"
    } else {
        title
    };
    with_text(|model| run_text(model, &format!("title: {title} | text: {text}"), &[], None))
}

#[cfg(test)]
mod tests {
    //! Compares with vectors from the Python pipeline. Run with
    //! `HUNCH_MODEL_DIR=<onnx download> HUNCH_REFERENCE=<ref folder> cargo test -- --ignored`.
    use super::*;

    fn reference(name: &str) -> Vec<f32> {
        let dir = std::env::var("HUNCH_REFERENCE").expect("HUNCH_REFERENCE");
        let bytes =
            std::fs::read(Path::new(&dir).join(format!("{name}.f32"))).expect("reference vector");
        bytes
            .chunks(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect()
    }

    fn cosine(a: &[f32], b: &[f32]) -> f32 {
        let b = truncate(b).unwrap();
        a.iter().zip(&b).map(|(x, y)| x * y).sum()
    }

    fn setup() {
        let _ = DIR.set(PathBuf::from(
            std::env::var("HUNCH_MODEL_DIR").expect("HUNCH_MODEL_DIR"),
        ));
    }

    #[test]
    #[ignore = "needs the downloaded model and reference vectors"]
    fn matches_python_pipeline() {
        setup();
        let started = std::time::Instant::now();
        ensure_ready().unwrap();
        eprintln!("load {:?}", started.elapsed());
        let query = encode_query("how do I fix a leaking sink").unwrap();
        let doc = encode_document(
            "Home repairs.docx",
            "Kitchen tap drips when closed. Replace the worn washer.",
        )
        .unwrap();
        eprintln!("query {}", cosine(&query, &reference("query")));
        eprintln!("doc {}", cosine(&doc, &reference("doc")));
        assert!(cosine(&query, &reference("query")) > 0.999);
        assert!(cosine(&doc, &reference("doc")) > 0.999);

        let media = PathBuf::from(std::env::var("HUNCH_MEDIA").expect("HUNCH_MEDIA"));
        let started = std::time::Instant::now();
        let image = encode_image(&decode_image(&media.join("image.jpg")).unwrap()).unwrap();
        // The reference read the picture at 280 tokens; 140 tokens with the 4-bit
        // encoder lands within 2-3% of it.
        eprintln!(
            "image {} in {:?}",
            cosine(&image, &reference("image")),
            started.elapsed()
        );
        assert!(cosine(&image, &reference("image")) > 0.97);

        let started = std::time::Instant::now();
        let samples = preprocess::load_audio(&media.join("audio.wav")).unwrap();
        let audio = encode_audio(&samples).unwrap();
        eprintln!(
            "audio {} in {:?}",
            cosine(&audio, &reference("audio")),
            started.elapsed()
        );
        assert!(cosine(&audio, &reference("audio")) > 0.99);
    }
}
