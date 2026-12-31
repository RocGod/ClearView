// Image decoding: EXIF orientation, animated GIF/WebP, and a background thread per request.
use image::codecs::{gif::GifDecoder, webp::WebPDecoder};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageReader, RgbaImage};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

const MAX_FRAMES: usize = 500; // keeps a huge animation from eating all memory
const MIN_DELAY_MS: u32 = 20; // browsers treat 0-10 ms GIF delays as 100 ms; 20 is a middle ground

/// One or more frames (several = animation) with the delay after each, in ms.
pub struct Decoded {
    pub frames: Vec<(RgbaImage, u32)>,
}

pub type Done = (PathBuf, Result<Arc<Decoded>, String>);

fn still(img: DynamicImage) -> Decoded {
    Decoded { frames: vec![(img.into_rgba8(), 0)] }
}

fn frames_of<'a>(d: impl AnimationDecoder<'a>) -> Option<Decoded> {
    let frames: Vec<_> = d
        .into_frames()
        .take(MAX_FRAMES)
        .filter_map(|f| f.ok())
        .map(|f| {
            let (n, d) = f.delay().numer_denom_ms();
            let ms = if d == 0 { 100 } else { n / d };
            (f.into_buffer(), ms.max(MIN_DELAY_MS))
        })
        .collect();
    (!frames.is_empty()).then_some(Decoded { frames })
}

fn open(path: &Path) -> Result<BufReader<std::fs::File>, String> {
    std::fs::File::open(path).map(BufReader::new).map_err(|e| e.to_string())
}

pub fn decode(path: &Path) -> Result<Decoded, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let animated = match ext.as_str() {
        "gif" => GifDecoder::new(open(path)?).ok().and_then(frames_of),
        "webp" => WebPDecoder::new(open(path)?).ok().filter(|d| d.has_animation()).and_then(frames_of),
        _ => None,
    };
    if let Some(a) = animated {
        return Ok(a);
    }
    let mut decoder = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?
        .into_decoder()
        .map_err(|e| e.to_string())?;
    let orientation = decoder.orientation(); // phone photos store their rotation in EXIF
    let mut img = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    if let Ok(o) = orientation {
        img.apply_orientation(o);
    }
    Ok(still(img))
}

/// Decodes `path` on its own thread and sends the result back; wakes the UI when done.
pub fn spawn(ctx: &eframe::egui::Context, tx: &mpsc::Sender<Done>, path: PathBuf) {
    let (ctx, tx) = (ctx.clone(), tx.clone());
    std::thread::spawn(move || {
        let r = decode(&path).map(Arc::new);
        let _ = tx.send((path, r));
        ctx.request_repaint();
    });
}
