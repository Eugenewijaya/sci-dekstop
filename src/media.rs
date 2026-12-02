#![allow(dead_code)]

use image::codecs::gif::GifDecoder;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, ImageFormat, ImageReader};
use rodio::{OutputStream, Sink, Source};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

pub const MAX_POLAROID_DIM: u32 = 480;
pub const POLAROID_JPEG_QUALITY: u8 = 82;
pub const MAX_POLAROID_GIF_DIM: u32 = 320;
pub const MAX_WALLPAPER_WIDTH: u32 = 1920;
pub const MAX_WALLPAPER_HEIGHT: u32 = 1080;
pub const WALLPAPER_JPEG_QUALITY: u8 = 88;
pub const MAX_WALLPAPER_GIF_WIDTH: u32 = 640;
pub const MAX_WALLPAPER_GIF_HEIGHT: u32 = 360;
pub const MAX_GIF_FRAMES: usize = 36;

/// Bounded in-memory decoded animated GIF frames (RGBA8) and per-frame delays.
#[derive(Debug, Clone)]
pub struct DecodedGif {
    /// Each element is `(width, height, rgba8_bytes)`
    pub frames: Vec<(u32, u32, Vec<u8>)>,
    /// Delay per frame in milliseconds (clamped >= 40ms)
    pub delays_ms: Vec<u32>,
}

impl DecodedGif {
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn frame_to_slint_image(&self, index: usize) -> Option<slint::Image> {
        if self.frames.is_empty() {
            return None;
        }
        let (w, h, ref rgba) = self.frames[index % self.frames.len()];
        rgba_frame_to_slint_image(w, h, rgba)
    }

    pub fn delay_ms(&self, index: usize) -> u32 {
        if self.delays_ms.is_empty() {
            return 100;
        }
        self.delays_ms[index % self.delays_ms.len()]
    }
}

/// Converts a raw RGBA8 byte slice `(width * height * 4)` into a `slint::Image`.
pub fn rgba_frame_to_slint_image(width: u32, height: u32, rgba: &[u8]) -> Option<slint::Image> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if width == 0 || height == 0 || rgba.len() < expected {
        return None;
    }
    let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &rgba[..expected],
        width,
        height,
    );
    Some(slint::Image::from_rgba8(buf))
}

/// Detects whether `path` is a GIF image (by format sniffing or `.gif` extension).
pub fn is_gif_path(path: &Path) -> bool {
    if let Ok(reader) = ImageReader::open(path) {
        if let Ok(guessed) = reader.with_guessed_format() {
            if guessed.format() == Some(ImageFormat::Gif) {
                return true;
            }
        }
    }
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("gif"))
        .unwrap_or(false)
}

/// Decodes up to `max_frames` of an animated `.gif`, downscaling any frame larger
/// than `max_w x max_h` so playback stays fast and well inside the <100 MB RAM budget.
pub fn decode_gif_bounded(
    path: &Path,
    max_w: u32,
    max_h: u32,
    max_frames: usize,
) -> Result<DecodedGif, String> {
    let file = File::open(path).map_err(|e| format!("Gagal membuka file GIF: {e}"))?;
    let reader = BufReader::new(file);
    let decoder = GifDecoder::new(reader).map_err(|e| format!("Format GIF tidak valid: {e}"))?;

    let limit = max_frames.max(1);
    let mut frames = Vec::new();
    let mut delays_ms = Vec::new();

    for frame_res in decoder.into_frames().take(limit) {
        let frame = frame_res.map_err(|e| format!("Gagal membaca frame GIF: {e}"))?;
        let (numer, denom) = frame.delay().numer_denom_ms();
        let raw_ms = if denom == 0 { 100 } else { numer / denom };
        let clamped_ms = raw_ms.clamp(40, 5_000);

        let rgba_buf = frame.into_buffer();
        let (w, h, bytes) = if rgba_buf.width() > max_w || rgba_buf.height() > max_h {
            let resized =
                DynamicImage::ImageRgba8(rgba_buf).resize(max_w, max_h, FilterType::Triangle);
            let out = resized.into_rgba8();
            (out.width(), out.height(), out.into_raw())
        } else {
            (rgba_buf.width(), rgba_buf.height(), rgba_buf.into_raw())
        };

        frames.push((w, h, bytes));
        delays_ms.push(clamped_ms);
    }

    if frames.is_empty() {
        return Err("File GIF tidak memiliki frame gambar.".into());
    }

    Ok(DecodedGif { frames, delays_ms })
}

/// Bounded GIF decoder for Polaroid slots (`max_dim = 320`, `max_frames = 36`).
pub fn decode_polaroid_gif(path: &Path) -> Result<DecodedGif, String> {
    decode_gif_bounded(
        path,
        MAX_POLAROID_GIF_DIM,
        MAX_POLAROID_GIF_DIM,
        MAX_GIF_FRAMES,
    )
}

/// Bounded GIF decoder for Custom Wallpaper (`max 640x360`, `max_frames = 36`).
pub fn decode_wallpaper_gif(path: &Path) -> Result<DecodedGif, String> {
    decode_gif_bounded(
        path,
        MAX_WALLPAPER_GIF_WIDTH,
        MAX_WALLPAPER_GIF_HEIGHT,
        MAX_GIF_FRAMES,
    )
}

fn atomic_replace(tmp_path: &Path, dest_path: &Path) -> Result<(), String> {
    if dest_path.exists() {
        let _ = fs::remove_file(dest_path);
    }
    if fs::rename(tmp_path, dest_path).is_err() {
        fs::copy(tmp_path, dest_path)
            .map_err(|e| format!("Gagal menyimpan file media akhir: {e}"))?;
        let _ = fs::remove_file(tmp_path);
    }
    Ok(())
}

/// Processes and saves a Polaroid image (slots 1..=3):
/// - If `.gif`: validates via `decode_polaroid_gif` (`max_dim = 320`, `max_frames = 36`)
///   and copies into `<photos_dir>/polaroid_{slot}.gif`.
/// - Otherwise (`.jpg/.png/.webp/.bmp`): resizes to max `480x480` JPEG 82% into
///   `<photos_dir>/polaroid_{slot}.jpg`.
/// Returns `(saved_filename, dest_path, is_gif)`.
pub fn process_and_save_polaroid(
    source_path: &Path,
    photos_dir: &Path,
    slot: usize,
) -> Result<(String, PathBuf, bool), String> {
    if !(1..=3).contains(&slot) {
        return Err("Slot polaroid harus 1..3".into());
    }
    fs::create_dir_all(photos_dir).map_err(|e| format!("Gagal membuat folder foto: {e}"))?;

    if is_gif_path(source_path) {
        // Validate that GIF decodes cleanly within bounds before overwriting slot
        let _ = decode_polaroid_gif(source_path)?;

        let filename = format!("polaroid_{slot}.gif");
        let dest_path = photos_dir.join(&filename);
        let tmp_path = photos_dir.join(format!("polaroid_{slot}.gif.tmp"));

        fs::copy(source_path, &tmp_path)
            .map_err(|e| format!("Gagal menyalin file GIF polaroid: {e}"))?;
        atomic_replace(&tmp_path, &dest_path)?;

        // Clean up old static `.jpg` if switching from static to GIF
        let old_jpg = photos_dir.join(format!("polaroid_{slot}.jpg"));
        if old_jpg.exists() {
            let _ = fs::remove_file(old_jpg);
        }

        return Ok((filename, dest_path, true));
    }

    let reader = ImageReader::open(source_path)
        .map_err(|e| format!("Gagal membuka file gambar: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Format gambar tidak dikenali: {e}"))?;

    let img = reader
        .decode()
        .map_err(|e| format!("Gagal membaca gambar: {e}"))?;

    let resized = if img.width() > MAX_POLAROID_DIM || img.height() > MAX_POLAROID_DIM {
        img.resize(MAX_POLAROID_DIM, MAX_POLAROID_DIM, FilterType::Triangle)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let filename = format!("polaroid_{slot}.jpg");
    let dest_path = photos_dir.join(&filename);
    let tmp_path = photos_dir.join(format!("polaroid_{slot}.jpg.tmp"));

    {
        let file =
            File::create(&tmp_path).map_err(|e| format!("Gagal membuat file tujuan foto: {e}"))?;
        let mut writer = BufWriter::new(file);
        let mut encoder = JpegEncoder::new_with_quality(&mut writer, POLAROID_JPEG_QUALITY);
        encoder
            .encode_image(&rgb)
            .map_err(|e| format!("Gagal kompresi JPEG: {e}"))?;
    }

    atomic_replace(&tmp_path, &dest_path)?;

    let old_gif = photos_dir.join(format!("polaroid_{slot}.gif"));
    if old_gif.exists() {
        let _ = fs::remove_file(old_gif);
    }

    Ok((filename, dest_path, false))
}

/// Processes and saves a Custom Wallpaper into `data_dir`:
/// - Animated `.gif`: validated via `decode_wallpaper_gif` (`max 640x360`, up to 36 frames)
///   and saved as `wallpaper_custom.gif` -> returns `Ok(("wallpaper_custom.gif", true))`.
/// - Static `.jpg/.png/.webp/.bmp`: resized to max `1920x1080` JPEG 88% and saved as
///   `wallpaper_custom.jpg` -> returns `Ok(("wallpaper_custom.jpg", false))`.
pub fn process_and_save_wallpaper(
    source_path: &Path,
    data_dir: &Path,
) -> Result<(String, bool), String> {
    fs::create_dir_all(data_dir).map_err(|e| format!("Gagal membuat folder data: {e}"))?;

    if is_gif_path(source_path) {
        let _ = decode_wallpaper_gif(source_path)?;

        let filename = "wallpaper_custom.gif".to_string();
        let dest_path = data_dir.join(&filename);
        let tmp_path = data_dir.join("wallpaper_custom.gif.tmp");

        fs::copy(source_path, &tmp_path)
            .map_err(|e| format!("Gagal menyalin GIF wallpaper: {e}"))?;
        atomic_replace(&tmp_path, &dest_path)?;

        let old_jpg = data_dir.join("wallpaper_custom.jpg");
        if old_jpg.exists() {
            let _ = fs::remove_file(old_jpg);
        }

        return Ok((filename, true));
    }

    let reader = ImageReader::open(source_path)
        .map_err(|e| format!("Gagal membuka gambar wallpaper: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Format gambar wallpaper tidak dikenali: {e}"))?;

    let img = reader
        .decode()
        .map_err(|e| format!("Gagal membaca gambar wallpaper: {e}"))?;

    let resized = if img.width() > MAX_WALLPAPER_WIDTH || img.height() > MAX_WALLPAPER_HEIGHT {
        img.resize(
            MAX_WALLPAPER_WIDTH,
            MAX_WALLPAPER_HEIGHT,
            FilterType::Triangle,
        )
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let filename = "wallpaper_custom.jpg".to_string();
    let dest_path = data_dir.join(&filename);
    let tmp_path = data_dir.join("wallpaper_custom.jpg.tmp");

    {
        let file = File::create(&tmp_path)
            .map_err(|e| format!("Gagal membuat file wallpaper sementara: {e}"))?;
        let mut writer = BufWriter::new(file);
        let mut encoder = JpegEncoder::new_with_quality(&mut writer, WALLPAPER_JPEG_QUALITY);
        encoder
            .encode_image(&rgb)
            .map_err(|e| format!("Gagal kompresi JPEG wallpaper: {e}"))?;
    }

    atomic_replace(&tmp_path, &dest_path)?;

    let old_gif = data_dir.join("wallpaper_custom.gif");
    if old_gif.exists() {
        let _ = fs::remove_file(old_gif);
    }

    Ok((filename, false))
}

/// Load a static Polaroid or Wallpaper image into a `slint::Image`.
pub fn load_slint_photo(path: &Path) -> Option<slint::Image> {
    if !path.exists() {
        return None;
    }
    slint::Image::load_from_path(path).ok()
}

/// Gentle pentatonic chime synthesized purely in memory (zero external audio files).
struct GentleChime {
    sample_rate: u32,
    sample_idx: u32,
    total_samples: u32,
}

impl GentleChime {
    fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            sample_idx: 0,
            total_samples: (sample_rate as f32 * 1.45) as u32,
        }
    }
}

impl Iterator for GentleChime {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.sample_idx >= self.total_samples {
            return None;
        }
        let t = self.sample_idx as f32 / self.sample_rate as f32;
        self.sample_idx += 1;

        let two_pi = std::f32::consts::TAU;
        let note1 = (two_pi * 523.25 * t).sin() * (-3.2 * t).exp();
        let note2 = if t > 0.24 {
            let t2 = t - 0.24;
            (two_pi * 659.25 * t2).sin() * (-2.8 * t2).exp() * 0.85
        } else {
            0.0
        };
        let note3 = if t > 0.48 {
            let t3 = t - 0.48;
            (two_pi * 783.99 * t3).sin() * (-2.6 * t3).exp() * 0.75
        } else {
            0.0
        };

        let attack = (t / 0.015).min(1.0);
        let sample = (note1 + note2 + note3) * attack * 0.22;
        Some(sample.clamp(-0.9, 0.9))
    }
}

impl Source for GentleChime {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(1450))
    }
}

/// Plays a calm chime on a short-lived background thread and drops the audio stream immediately.
pub fn play_gentle_chime() {
    let _ = thread::Builder::new()
        .name("meja-digital-chime".into())
        .spawn(|| {
            if let Ok((_stream, handle)) = OutputStream::try_default() {
                if let Ok(sink) = Sink::try_new(&handle) {
                    sink.append(GentleChime::new(44_100));
                    sink.sleep_until_end();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, Rgb, RgbImage, Rgba, RgbaImage};
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_media_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("meja_digital_media_v2_{tag}_{nanos}"))
    }

    #[test]
    fn test_polaroid_static_resize_clamps_to_480_jpeg() {
        let dir = temp_media_dir("polaroid_jpg");
        fs::create_dir_all(&dir).unwrap();

        let src_path = dir.join("big_photo.png");
        let mut big = RgbImage::new(1600, 1200);
        for (x, y, px) in big.enumerate_pixels_mut() {
            *px = Rgb([(x % 255) as u8, (y % 255) as u8, 128]);
        }
        big.save(&src_path).unwrap();

        let photos = dir.join("photos");
        let (filename, out_path, is_gif) =
            process_and_save_polaroid(&src_path, &photos, 2).unwrap();
        assert_eq!(filename, "polaroid_2.jpg");
        assert!(!is_gif);
        assert!(out_path.exists());

        let decoded = ImageReader::open(&out_path).unwrap().decode().unwrap();
        assert_eq!(decoded.width(), 480);
        assert_eq!(decoded.height(), 360);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_animated_gif_polaroid_and_wallpaper_bounded_decode() {
        let dir = temp_media_dir("gif_engine");
        fs::create_dir_all(&dir).unwrap();

        let gif_path = dir.join("anim_test.gif");
        {
            let file = File::create(&gif_path).unwrap();
            let mut encoder = GifEncoder::new_with_speed(file, 30);
            encoder.set_repeat(Repeat::Infinite).unwrap();

            for i in 0..3u8 {
                let mut img = RgbaImage::new(360, 270);
                for (x, y, px) in img.enumerate_pixels_mut() {
                    *px = Rgba([i * 60, (x % 200) as u8, (y % 200) as u8, 255]);
                }
                let frame = Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(90, 1));
                encoder.encode_frame(frame).unwrap();
            }
        }

        // Polaroid GIF (max 320px)
        let photos = dir.join("photos");
        let (p_name, p_dest, p_is_gif) = process_and_save_polaroid(&gif_path, &photos, 1).unwrap();
        assert_eq!(p_name, "polaroid_1.gif");
        assert!(p_is_gif);
        let decoded_p = decode_polaroid_gif(&p_dest).unwrap();
        assert_eq!(decoded_p.len(), 3);
        assert!(decoded_p.frames[0].0 <= 320 && decoded_p.frames[0].1 <= 320);
        assert!(decoded_p.frame_to_slint_image(0).is_some());

        // Wallpaper GIF (max 640x360)
        let (w_name, w_is_gif) = process_and_save_wallpaper(&gif_path, &dir).unwrap();
        assert_eq!(w_name, "wallpaper_custom.gif");
        assert!(w_is_gif);
        let decoded_w = decode_wallpaper_gif(&dir.join(&w_name)).unwrap();
        assert_eq!(decoded_w.len(), 3);
        assert!(decoded_w.frames[0].0 <= 640 && decoded_w.frames[0].1 <= 360);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_static_wallpaper_clamps_to_1920x1080() {
        let dir = temp_media_dir("wall_jpg");
        fs::create_dir_all(&dir).unwrap();

        let src_path = dir.join("4k_wall.png");
        let big = RgbImage::from_pixel(2560, 1440, Rgb([248, 243, 230]));
        big.save(&src_path).unwrap();

        let (fname, is_gif) = process_and_save_wallpaper(&src_path, &dir).unwrap();
        assert_eq!(fname, "wallpaper_custom.jpg");
        assert!(!is_gif);

        let decoded = ImageReader::open(dir.join(&fname))
            .unwrap()
            .decode()
            .unwrap();
        assert_eq!(decoded.width(), 1920);
        assert_eq!(decoded.height(), 1080);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_chime_generates_bounded_samples() {
        let chime = GentleChime::new(44_100);
        let samples: Vec<f32> = chime.collect();
        assert!(samples.len() > 60_000);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 0.9));
    }
}
