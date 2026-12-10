//! What Windows itself can read for Hunch: text in pictures (Windows OCR), pages
//! of scanned PDFs (Windows.Data.Pdf) and frames of videos (Windows media
//! editing). Nothing extra to install, and it all runs offline.
//!
//! These calls block on WinRT async operations, so call them from worker threads,
//! never from the UI thread.

use image::RgbImage;
use std::path::Path;

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::core::{Interface, HSTRING};
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Foundation::TimeSpan;
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, SoftwareBitmap,
    };
    use windows::Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::StorageFile;
    use windows::Storage::Streams::{
        Buffer, DataReader, DataWriter, IRandomAccessStream, InMemoryRandomAccessStream,
    };
    use windows::Win32::System::Com::{CoIncrementMTAUsage, CoInitializeEx, COINIT_MULTITHREADED};

    fn err(e: windows::core::Error) -> String {
        let message = e.message().to_string();
        if message.trim().is_empty() {
            format!("Windows error {:#010x}", e.code().0)
        } else {
            message
        }
    }

    /// WinRT needs the multithreaded COM apartment. Keep it alive for the whole
    /// process: some WinRT components (Windows.Data.Pdf) clean up on background
    /// threads and crash at exit if the apartment was torn down first.
    fn init() {
        static MTA: std::sync::Once = std::sync::Once::new();
        MTA.call_once(|| unsafe {
            let _ = CoIncrementMTAUsage();
        });
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    fn file(path: &Path) -> Result<StorageFile, String> {
        let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
        // canonicalize gives a \\?\ path, which StorageFile does not accept.
        let text = path.to_string_lossy();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        StorageFile::GetFileFromPathAsync(&HSTRING::from(text))
            .and_then(|op| op.join())
            .map_err(err)
    }

    fn engine() -> Result<OcrEngine, String> {
        OcrEngine::TryCreateFromUserProfileLanguages()
            .map_err(|_| "Windows has no OCR language installed".to_string())
    }

    fn bitmap_from_rgb(image: &RgbImage) -> Result<SoftwareBitmap, String> {
        let mut bgra = Vec::with_capacity(image.width() as usize * image.height() as usize * 4);
        for pixel in image.pixels() {
            bgra.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        }
        let writer = DataWriter::new().map_err(err)?;
        writer.WriteBytes(&bgra).map_err(err)?;
        let buffer = writer.DetachBuffer().map_err(err)?;
        SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            image.width() as i32,
            image.height() as i32,
        )
        .map_err(err)
    }

    fn bitmap_to_rgb(bitmap: &SoftwareBitmap) -> Result<RgbImage, String> {
        let bitmap = SoftwareBitmap::ConvertWithAlpha(
            bitmap,
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Ignore,
        )
        .map_err(err)?;
        let (width, height) = (
            bitmap.PixelWidth().map_err(err)? as u32,
            bitmap.PixelHeight().map_err(err)? as u32,
        );
        let size = width * height * 4;
        let buffer = Buffer::Create(size).map_err(err)?;
        bitmap.CopyToBuffer(&buffer).map_err(err)?;
        let reader = DataReader::FromBuffer(&buffer).map_err(err)?;
        let mut bgra = vec![0u8; buffer.Length().map_err(err)? as usize];
        reader.ReadBytes(&mut bgra).map_err(err)?;
        let rgb: Vec<u8> = bgra
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        RgbImage::from_raw(width, height, rgb).ok_or_else(|| "Bad frame size".to_string())
    }

    fn decode(stream: &IRandomAccessStream) -> Result<SoftwareBitmap, String> {
        let decoder = BitmapDecoder::CreateAsync(stream)
            .and_then(|op| op.join())
            .map_err(err)?;
        decoder
            .GetSoftwareBitmapConvertedAsync(
                BitmapPixelFormat::Bgra8,
                BitmapAlphaMode::Premultiplied,
            )
            .and_then(|op| op.join())
            .map_err(err)
    }

    fn recognize(engine: &OcrEngine, bitmap: &SoftwareBitmap) -> Result<String, String> {
        let result = engine
            .RecognizeAsync(bitmap)
            .and_then(|op| op.join())
            .map_err(err)?;
        let mut lines = Vec::new();
        for line in result.Lines().map_err(err)? {
            lines.push(line.Text().map_err(err)?.to_string());
        }
        Ok(lines.join("\n"))
    }

    pub fn ocr_image(image: &RgbImage) -> Result<String, String> {
        init();
        let engine = engine()?;
        let limit = OcrEngine::MaxImageDimension().map_err(err)?;
        let image = if image.width() > limit || image.height() > limit {
            let scale = limit as f32 / image.width().max(image.height()) as f32;
            image::imageops::resize(
                image,
                ((image.width() as f32 * scale) as u32).max(1),
                ((image.height() as f32 * scale) as u32).max(1),
                image::imageops::FilterType::Triangle,
            )
        } else {
            image.clone()
        };
        recognize(&engine, &bitmap_from_rgb(&image)?)
    }

    pub fn ocr_pdf(path: &Path, max_pages: u32) -> Result<Vec<(u32, String)>, String> {
        init();
        let engine = engine()?;
        let limit = OcrEngine::MaxImageDimension().map_err(err)?;
        let document = PdfDocument::LoadFromFileAsync(&file(path)?)
            .and_then(|op| op.join())
            .map_err(err)?;
        if document.IsPasswordProtected().unwrap_or(false) {
            return Err("The PDF is password protected".into());
        }
        let pages = document.PageCount().map_err(err)?.min(max_pages);
        let mut out = Vec::new();
        for index in 0..pages {
            let page = document.GetPage(index).map_err(err)?;
            let size = page.Size().map_err(err)?;
            // About 200 dots per inch, which OCR reads well, within its size limit.
            let scale = (200.0 / 96.0f32).min(limit as f32 / size.Width.max(size.Height).max(1.0));
            let options = PdfPageRenderOptions::new().map_err(err)?;
            options
                .SetDestinationWidth((size.Width * scale) as u32)
                .map_err(err)?;
            options
                .SetDestinationHeight((size.Height * scale) as u32)
                .map_err(err)?;
            let stream = InMemoryRandomAccessStream::new().map_err(err)?;
            page.RenderWithOptionsToStreamAsync(&stream, &options)
                .and_then(|op| op.join())
                .map_err(err)?;
            let bitmap = decode(&stream.cast().map_err(err)?)?;
            let text = recognize(&engine, &bitmap)?;
            if !text.trim().is_empty() {
                out.push((index + 1, text));
            }
        }
        Ok(out)
    }

    pub fn video_frames(
        path: &Path,
        count: impl Fn(f64) -> usize,
    ) -> Result<Vec<RgbImage>, String> {
        init();
        let clip = MediaClip::CreateFromFileAsync(&file(path)?)
            .and_then(|op| op.join())
            .map_err(|e| format!("Windows cannot read this video: {}", err(e)))?;
        let duration = clip.OriginalDuration().map_err(err)?.Duration;
        let properties = clip.GetVideoEncodingProperties().map_err(err)?;
        let (width, height) = (
            properties.Width().map_err(err)?,
            properties.Height().map_err(err)?,
        );
        let composition = MediaComposition::new().map_err(err)?;
        composition
            .Clips()
            .map_err(err)?
            .Append(&clip)
            .map_err(err)?;
        // Frames about 512 pixels on the long side are plenty for the encoder.
        let scale = (512.0 / width.max(height).max(1) as f64).min(1.0);
        let (w, h) = (
            ((width as f64 * scale) as i32).max(1),
            ((height as f64 * scale) as i32).max(1),
        );
        let frames = count(duration as f64 / 10_000_000.0);
        // Evenly spaced, avoiding the very first and last frame. One request for
        // all of them lets Windows decode the video in a single pass.
        let times: Vec<TimeSpan> = (0..frames)
            .map(|i| TimeSpan {
                Duration: duration * (2 * i as i64 + 1) / (2 * frames as i64),
            })
            .collect();
        let streams = composition
            .GetThumbnailsAsync(
                &windows_collections::IIterable::from(times),
                w,
                h,
                VideoFramePrecision::NearestKeyFrame,
            )
            .and_then(|op| op.join())
            .map_err(err)?;
        let mut out = Vec::new();
        for stream in streams {
            out.push(bitmap_to_rgb(&decode(&stream.cast().map_err(err)?)?)?);
        }
        Ok(out)
    }
}

/// Text Windows OCR finds in a picture, line by line. Empty if there is none.
pub fn ocr_image(image: &RgbImage) -> Result<String, String> {
    #[cfg(windows)]
    return imp::ocr_image(image);
    #[cfg(not(windows))]
    {
        let _ = image;
        Err("OCR needs Windows".into())
    }
}

/// The argument that makes Hunch read one PDF and exit (see `run_pdf_helper`).
pub const PDF_HELPER_ARG: &str = "--ocr-pdf";
/// A PDF that takes longer than this to read is given up on.
const PDF_HELPER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);

/// OCR text of the first `max_pages` pages of a PDF, as (page number, text) for
/// pages where text was found.
///
/// Rendering with Windows.Data.Pdf leaves state behind that crashes the process
/// when it exits, so a separate Hunch process does the reading and is ended with
/// TerminateProcess. That also keeps a damaged PDF from taking Hunch down.
pub fn ocr_pdf(path: &Path, max_pages: u32) -> Result<Vec<(u32, String)>, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = Command::new(exe);
    command
        .arg(PDF_HELPER_ARG)
        .arg(path)
        .arg(max_pages.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // No console window, and below normal priority: this is background work.
        command.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("No output from the PDF reader")?;
    let reader = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stdout.read_to_string(&mut out);
        out
    });
    let started = std::time::Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if started.elapsed() > PDF_HELPER_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Reading the scanned PDF took too long".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let output = reader
        .join()
        .map_err(|_| "The PDF reader failed".to_string())?;
    serde_json::from_str::<Result<Vec<(u32, String)>, String>>(&output)
        .map_err(|_| "The PDF reader stopped early".to_string())?
}

/// Entry point of the helper process: read the PDF named on the command line,
/// print the result as JSON and end at once. Returns false if this process is
/// not the helper.
pub fn run_pdf_helper() -> bool {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_none_or(|a| a != PDF_HELPER_ARG) {
        return false;
    }
    let path = args
        .get(2)
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let pages = args
        .get(3)
        .and_then(|p| p.to_str()?.parse().ok())
        .unwrap_or(1);
    #[cfg(windows)]
    let reply = imp::ocr_pdf(&path, pages);
    #[cfg(not(windows))]
    let reply: Result<Vec<(u32, String)>, String> =
        Err(format!("OCR needs Windows ({}, {pages})", path.display()));
    {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        let _ = serde_json::to_writer(&mut out, &reply);
        let _ = out.flush();
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::exit(0);
}

/// Evenly spaced frames of a video: one a second, up to eight.
pub fn video_frames(path: &Path) -> Result<Vec<RgbImage>, String> {
    #[cfg(windows)]
    return imp::video_frames(path, crate::embeddings::video_frame_count);
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Reading video needs Windows".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// Run with HUNCH_MEDIA (holding screen.png) and HUNCH_VIDEO set. Scanned PDFs
    /// are read by the app's helper process: `files.exe --ocr-pdf <file> 3`.
    #[test]
    #[ignore = "needs sample files"]
    fn reads_pictures_pdfs_and_videos() {
        let media = std::path::PathBuf::from(std::env::var("HUNCH_MEDIA").unwrap());
        let only = std::env::var("HUNCH_ONLY").unwrap_or_default();
        if only.is_empty() || only == "ocr" {
            let image = crate::embeddings::decode_image(&media.join("screen.png")).unwrap();
            let started = std::time::Instant::now();
            let text = ocr_image(&image).unwrap();
            eprintln!(
                "OCR: {} words in {:?}",
                text.split_whitespace().count(),
                started.elapsed()
            );
            assert!(text.split_whitespace().count() > 10);
        }
        if only.is_empty() || only == "video" {
            let started = std::time::Instant::now();
            let frames = video_frames(Path::new(&std::env::var("HUNCH_VIDEO").unwrap())).unwrap();
            eprintln!(
                "video: {} frames of {}x{} in {:?}",
                frames.len(),
                frames[0].width(),
                frames[0].height(),
                started.elapsed()
            );
            assert!(!frames.is_empty());
        }
    }
}
