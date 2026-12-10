//! Turns pictures and sound into the tensors EmbeddingGemma 2's encoders expect.
//!
//! These follow the Gemma 4 image processor and audio feature extractor in Hugging Face
//! transformers, so vectors made here match the ones the Python pipeline made.

use image::{imageops::FilterType, RgbImage};
use realfft::RealFftPlanner;

pub const PATCH: usize = 16;
const POOLING: usize = 3;
/// Values in one patch: 16 x 16 pixels x 3 colours.
pub const PATCH_VALUES: usize = PATCH * PATCH * 3;

/// Patches of one image, padded to `max_patches`, with each patch's (x, y) grid position.
/// Padding patches are zero with position (-1, -1).
pub struct Patches {
    pub values: Vec<f32>,
    pub positions: Vec<i64>,
    pub max_patches: usize,
}

/// The largest size that keeps the aspect ratio, fits `max_patches` patches and has
/// sides that are multiples of 48 (patch size times pooling).
pub fn target_size(height: u32, width: u32, max_patches: usize) -> Result<(u32, u32), String> {
    let (h, w) = (height as f64, width as f64);
    let factor = ((max_patches * PATCH * PATCH) as f64 / (h * w)).sqrt();
    let side = (POOLING * PATCH) as f64;
    let mut target_h = (factor * h / side).floor() * side;
    let mut target_w = (factor * w / side).floor() * side;
    if target_h == 0.0 && target_w == 0.0 {
        return Err("The image is too small to read".into());
    }
    let max_side = ((max_patches / (POOLING * POOLING)) * POOLING * PATCH) as f64;
    if target_h == 0.0 {
        target_h = side;
        target_w = ((w / h).floor() * side).min(max_side);
    } else if target_w == 0.0 {
        target_w = side;
        target_h = ((h / w).floor() * side).min(max_side);
    }
    Ok((target_h as u32, target_w as u32))
}

/// Resize, scale to 0..1 and cut into 16 x 16 patches for an image budget of
/// `soft_tokens` (each soft token pools 3 x 3 patches).
pub fn image_patches(image: &RgbImage, soft_tokens: usize) -> Result<Patches, String> {
    let max_patches = soft_tokens * POOLING * POOLING;
    let (height, width) = target_size(image.height(), image.width(), max_patches)?;
    let resized = image::imageops::resize(image, width, height, FilterType::CatmullRom);
    let (ph, pw) = (height as usize / PATCH, width as usize / PATCH);
    let mut values = vec![0f32; max_patches * PATCH_VALUES];
    let mut positions = vec![-1i64; max_patches * 2];
    let raw = resized.as_raw();
    let row = width as usize * 3;
    for py in 0..ph {
        for px in 0..pw {
            let patch = py * pw + px;
            let out = &mut values[patch * PATCH_VALUES..(patch + 1) * PATCH_VALUES];
            // Each patch is laid out row by row, then column, then colour.
            for y in 0..PATCH {
                let start = (py * PATCH + y) * row + px * PATCH * 3;
                for (i, value) in raw[start..start + PATCH * 3].iter().enumerate() {
                    out[y * PATCH * 3 + i] = *value as f32 / 255.0;
                }
            }
            positions[patch * 2] = px as i64;
            positions[patch * 2 + 1] = py as i64;
        }
    }
    Ok(Patches {
        values,
        positions,
        max_patches,
    })
}

pub const SAMPLE_RATE: u32 = 16_000;
/// The extractor reads at most 30 seconds.
pub const MAX_SAMPLES: usize = 480_000;
const FRAME: usize = 320;
const HOP: usize = 160;
const FFT: usize = 512;
pub const MEL_BINS: usize = 128;

/// Log-mel features, one row of 128 per 10 ms frame, and which frames hold sound
/// rather than padding.
pub struct AudioFeatures {
    pub values: Vec<f32>,
    pub mask: Vec<bool>,
    pub frames: usize,
}

fn hz_to_mel(hz: f64) -> f64 {
    2595.0 * (1.0 + hz / 700.0).log10()
}

fn mel_to_hz(mel: f64) -> f64 {
    700.0 * (10f64.powf(mel / 2595.0) - 1.0)
}

/// Triangular HTK mel filters, 257 frequency bins by 128 filters, without normalisation.
fn mel_filters() -> Vec<f64> {
    let bins = FFT / 2 + 1;
    let (low, high) = (hz_to_mel(0.0), hz_to_mel(8000.0));
    let edges: Vec<f64> = (0..MEL_BINS + 2)
        .map(|i| mel_to_hz(low + (high - low) * i as f64 / (MEL_BINS + 1) as f64))
        .collect();
    let nyquist = SAMPLE_RATE as f64 / 2.0;
    let mut filters = vec![0f64; bins * MEL_BINS];
    for bin in 0..bins {
        let freq = nyquist * bin as f64 / (bins - 1) as f64;
        for mel in 0..MEL_BINS {
            let down = (freq - edges[mel]) / (edges[mel + 1] - edges[mel]);
            let up = (edges[mel + 2] - freq) / (edges[mel + 2] - edges[mel + 1]);
            filters[bin * MEL_BINS + mel] = down.min(up).max(0.0);
        }
    }
    filters
}

/// Features for mono 16 kHz audio, trimmed to 30 seconds.
pub fn audio_features(samples: &[f32]) -> Result<AudioFeatures, String> {
    let real = samples.len().min(MAX_SAMPLES);
    if real == 0 {
        return Err("The audio has no samples".into());
    }
    // Pad to a multiple of 128 samples, then add half a frame of silence in front.
    let padded = real.div_ceil(128) * 128;
    let left = FRAME / 2;
    let mut wave = vec![0f32; left + padded];
    wave[left..left + real].copy_from_slice(&samples[..real]);
    let valid_until = left + real;

    let frames = (wave.len() - (FRAME + 1)) / HOP + 1;
    // Periodic Hann window.
    let window: Vec<f32> = (0..FRAME)
        .map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / FRAME as f64).cos()) as f32)
        .collect();
    let filters = mel_filters();
    let mut planner = RealFftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(FFT);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let mut magnitude = vec![0f64; FFT / 2 + 1];
    let mut values = vec![0f32; frames * MEL_BINS];
    let mut mask = vec![false; frames];
    for frame in 0..frames {
        let start = frame * HOP;
        input.iter_mut().for_each(|v| *v = 0.0);
        for i in 0..FRAME {
            input[i] = (wave[start + i] * window[i]) as f64;
        }
        fft.process(&mut input, &mut spectrum)
            .map_err(|e| e.to_string())?;
        for (m, c) in magnitude.iter_mut().zip(&spectrum) {
            *m = c.norm();
        }
        // The frame counts as sound when its last sample is real audio.
        mask[frame] = start + FRAME < valid_until;
        if !mask[frame] {
            continue;
        }
        let row = &mut values[frame * MEL_BINS..(frame + 1) * MEL_BINS];
        for (mel, out) in row.iter_mut().enumerate() {
            let energy: f64 = magnitude
                .iter()
                .enumerate()
                .map(|(bin, m)| m * filters[bin * MEL_BINS + mel])
                .sum();
            *out = (energy + 0.001).ln() as f32;
        }
    }
    Ok(AudioFeatures {
        values,
        mask,
        frames,
    })
}

/// Resample to 16 kHz with a windowed-sinc low-pass filter.
pub fn resample(samples: &[f32], rate: u32) -> Vec<f32> {
    if rate == SAMPLE_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = SAMPLE_RATE as f64 / rate as f64;
    let cutoff = ratio.min(1.0) * 0.95;
    let half_width = 24.0 / cutoff;
    let out_len = (samples.len() as f64 * ratio).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for n in 0..out_len {
        let center = n as f64 / ratio;
        let first = (center - half_width).ceil().max(0.0) as usize;
        let last = ((center + half_width).floor() as usize).min(samples.len() - 1);
        let mut sum = 0.0;
        for (k, sample) in samples.iter().enumerate().take(last + 1).skip(first) {
            let t = k as f64 - center;
            let x = t * cutoff;
            let sinc = if x.abs() < 1e-9 {
                1.0
            } else {
                (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
            };
            // Blackman window over the filter's width.
            let phase = (t / half_width + 1.0) * 0.5;
            let window = 0.42 - 0.5 * (2.0 * std::f64::consts::PI * phase).cos()
                + 0.08 * (4.0 * std::f64::consts::PI * phase).cos();
            sum += *sample as f64 * cutoff * sinc * window;
        }
        out.push(sum as f32);
    }
    out
}

/// Decode an audio file to mono samples at 16 kHz, reading at most 30 seconds.
pub fn load_audio(path: &std::path::Path) -> Result<Vec<f32>, String> {
    use symphonia::core::{
        audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions,
        io::MediaSourceStream, meta::MetadataOptions, probe::Hint,
    };
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported audio: {e}"))?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or("The file has no audio track")?
        .clone();
    let rate = track
        .codec_params
        .sample_rate
        .ok_or("Unknown sample rate")?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Unsupported audio codec: {e}"))?;
    let limit = (MAX_SAMPLES as u64 * rate as u64 / SAMPLE_RATE as u64) as usize + rate as usize;
    let mut mono = Vec::new();
    while mono.len() < limit {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(_)) | Err(Error::ResetRequired) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != track.id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(e.to_string()),
        };
        let channels = decoded.spec().channels.count().max(1);
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
        buffer.copy_interleaved_ref(decoded);
        for frame in buffer.samples().chunks(channels) {
            mono.push(frame.iter().sum::<f32>() / channels as f32);
        }
    }
    if mono.is_empty() {
        return Err("The audio has no samples".into());
    }
    Ok(resample(&mono, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_size_matches_transformers() {
        // A 1920 x 1080 picture with a 140-token budget.
        let (h, w) = target_size(1080, 1920, 140 * 9).unwrap();
        assert_eq!((h % 48, w % 48), (0, 0));
        assert!((h as usize / 16) * (w as usize / 16) <= 1260);
        // A thin strip keeps one row of pooled patches.
        assert_eq!(target_size(10, 4000, 1260).unwrap().0, 48);
    }

    fn read_f32(path: std::path::PathBuf) -> Vec<f32> {
        std::fs::read(path)
            .unwrap()
            .chunks(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect()
    }

    fn reference_dir() -> std::path::PathBuf {
        std::env::var("HUNCH_REFERENCE")
            .expect("HUNCH_REFERENCE")
            .into()
    }

    #[test]
    #[ignore = "needs reference tensors from the Python processor"]
    fn image_patches_match_python() {
        let media = std::path::PathBuf::from(std::env::var("HUNCH_MEDIA").unwrap());
        let image = crate::embeddings::decode_image(&media.join("image.jpg")).unwrap();
        let patches = image_patches(&image, 140).unwrap();
        let expected = read_f32(reference_dir().join("image_140.pixels.f32"));
        let positions: Vec<i64> = std::fs::read(reference_dir().join("image_140.positions.i64"))
            .unwrap()
            .chunks(8)
            .map(|b| i64::from_le_bytes(b.try_into().unwrap()))
            .collect();
        assert_eq!(patches.positions, positions);
        let mean = patches
            .values
            .iter()
            .zip(&expected)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / expected.len() as f32;
        eprintln!("mean pixel difference {mean}");
        assert!(mean < 0.01);
    }

    #[test]
    #[ignore = "needs reference tensors from the Python processor"]
    fn audio_features_match_python() {
        let wave = read_f32(reference_dir().join("audio_wave.f32"));
        let features = audio_features(&wave).unwrap();
        let expected = read_f32(reference_dir().join("audio.features.f32"));
        let mask: Vec<bool> = std::fs::read(reference_dir().join("audio.mask.u8"))
            .unwrap()
            .iter()
            .map(|b| *b != 0)
            .collect();
        assert_eq!(features.mask, mask);
        let worst = features
            .values
            .iter()
            .zip(&expected)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        eprintln!("largest feature difference {worst}");
        assert!(worst < 1e-3);

        // Decoding and resampling here instead of soundfile and soxr.
        let media = std::path::PathBuf::from(std::env::var("HUNCH_MEDIA").unwrap());
        let ours = load_audio(&media.join("audio.wav")).unwrap();
        assert!((ours.len() as i64 - wave.len() as i64).abs() <= 2);
        let error = ours
            .iter()
            .zip(&wave)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            / wave.iter().map(|b| b * b).sum::<f32>();
        eprintln!("resampling error {error}");
        assert!(error < 1e-3);
    }

    #[test]
    fn audio_mask_counts_real_frames() {
        let features = audio_features(&vec![0.1; 16_000]).unwrap();
        assert_eq!(features.values.len(), features.frames * MEL_BINS);
        assert!(features.mask.iter().filter(|m| **m).count() >= 98);
    }
}
