use std::io::Cursor;

use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::codecs::webp::WebPDecoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, Delay, Frame, RgbaImage};

pub const STICKER_ANIM_MAX_DIM: u32 = 360;
const MAX_ANIM_FRAMES: usize = 120;
const MIN_FRAME_DELAY_MS: u32 = 20;
const MAX_FRAME_DELAY_MS: u32 = 5_000;
const ALPHA_CUTOFF: u8 = 96;

/// Return `true` when `bytes` begins with a GIF87a or GIF89a signature.
pub fn is_gif_bytes(bytes: &[u8]) -> bool {
    bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a")
}

/// Return `true` when `bytes` is a GIF containing at least two decodable frames.
pub fn is_animated_gif(bytes: &[u8]) -> bool {
    if !is_gif_bytes(bytes) {
        return false;
    }
    let Ok(decoder) = GifDecoder::new(Cursor::new(bytes)) else {
        return false;
    };
    let mut frames = decoder.into_frames();
    let Some(Ok(_)) = frames.next() else {
        return false;
    };
    matches!(frames.next(), Some(Ok(_)))
}

/// Return `true` when `bytes` is an animated WebP container.
pub fn is_animated_webp(bytes: &[u8]) -> bool {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return false;
    }
    WebPDecoder::new(Cursor::new(bytes))
        .map(|dec| dec.has_animation())
        .unwrap_or(false)
}

/// Patch every Graphic Control Extension block in `gif_bytes` to use disposal method 2
/// (`DisposalMethod::Background`) so transparent sticker frames do not leave ghost trails.
pub fn patch_gif_disposal_background(gif_bytes: &mut [u8]) -> usize {
    if !is_gif_bytes(gif_bytes) || gif_bytes.len() < 13 {
        return 0;
    }
    let mut pos: usize = 6;
    let lsd_packed = gif_bytes[pos + 4];
    pos = pos.saturating_add(7);
    if lsd_packed & 0x80 != 0 {
        let gct_entries = 1usize << ((lsd_packed & 0x07) + 1);
        pos = pos.saturating_add(gct_entries.saturating_mul(3));
    }
    let mut patched = 0usize;
    while pos < gif_bytes.len() {
        let introducer = gif_bytes[pos];
        pos = pos.saturating_add(1);
        match introducer {
            0x21 => {
                let Some(&label) = gif_bytes.get(pos) else {
                    break;
                };
                pos = pos.saturating_add(1);
                if label == 0xF9 {
                    let Some(&block_size) = gif_bytes.get(pos) else {
                        break;
                    };
                    if block_size == 4 && pos.saturating_add(5) < gif_bytes.len() {
                        let packed_idx = pos.saturating_add(1);
                        gif_bytes[packed_idx] = (gif_bytes[packed_idx] & !0x1C) | 0x08;
                        patched = patched.saturating_add(1);
                    }
                }
                while pos < gif_bytes.len() {
                    let sub_len = gif_bytes[pos] as usize;
                    pos = pos.saturating_add(1);
                    if sub_len == 0 {
                        break;
                    }
                    let Some(next) = pos.checked_add(sub_len) else {
                        return patched;
                    };
                    if next > gif_bytes.len() {
                        return patched;
                    }
                    pos = next;
                }
            }
            0x2C => {
                if pos.saturating_add(9) > gif_bytes.len() {
                    break;
                }
                let img_packed = gif_bytes[pos + 8];
                pos = pos.saturating_add(9);
                if img_packed & 0x80 != 0 {
                    let lct_entries = 1usize << ((img_packed & 0x07) + 1);
                    let Some(next) = pos.checked_add(lct_entries.saturating_mul(3)) else {
                        break;
                    };
                    pos = next;
                }
                if pos >= gif_bytes.len() {
                    break;
                }
                pos = pos.saturating_add(1);
                while pos < gif_bytes.len() {
                    let sub_len = gif_bytes[pos] as usize;
                    pos = pos.saturating_add(1);
                    if sub_len == 0 {
                        break;
                    }
                    let Some(next) = pos.checked_add(sub_len) else {
                        return patched;
                    };
                    if next > gif_bytes.len() {
                        return patched;
                    }
                    pos = next;
                }
            }
            0x3B => break,
            _ => break,
        }
    }
    patched
}

fn clean_rgba_for_gif(rgba: &mut RgbaImage) {
    for px in rgba.pixels_mut() {
        if px[3] < ALPHA_CUTOFF {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 0;
        } else {
            px[3] = 255;
        }
    }
}

fn scale_rgba_if_needed(rgba: RgbaImage, max_dim: u32) -> RgbaImage {
    let limit = max_dim.max(16);
    let w = rgba.width();
    let h = rgba.height();
    if w <= limit && h <= limit {
        return rgba;
    }
    let (new_w, new_h) = if w >= h {
        let scaled_h = ((u64::from(h) * u64::from(limit)) / u64::from(w.max(1))).max(1) as u32;
        (limit, scaled_h)
    } else {
        let scaled_w = ((u64::from(w) * u64::from(limit)) / u64::from(h.max(1))).max(1) as u32;
        (scaled_w, limit)
    };
    image::imageops::resize(&rgba, new_w, new_h, FilterType::Lanczos3)
}

fn encode_rgba_frames_to_gif(frames: Vec<(RgbaImage, u32)>, max_dim: u32) -> Option<Vec<u8>> {
    if frames.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut out, 3);
        encoder.set_repeat(Repeat::Infinite).ok()?;
        for (rgba, delay_ms) in frames.into_iter().take(MAX_ANIM_FRAMES) {
            let mut scaled = scale_rgba_if_needed(rgba, max_dim);
            clean_rgba_for_gif(&mut scaled);
            let clamped_delay = delay_ms.max(MIN_FRAME_DELAY_MS).min(MAX_FRAME_DELAY_MS);
            let frame = Frame::from_parts(
                scaled,
                0,
                0,
                Delay::from_numer_denom_ms(clamped_delay, 1),
            );
            encoder.encode_frame(frame).ok()?;
        }
    }
    let _ = patch_gif_disposal_background(&mut out);
    Some(out)
}

/// Transcode an animated WebP payload into a looping GIF and return `(gif_bytes, first_frame)`.
pub fn transcode_animated_webp_to_gif(bytes: &[u8], max_dim: u32) -> Option<(Vec<u8>, RgbaImage)> {
    if !is_animated_webp(bytes) {
        return None;
    }
    let decoder = WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let mut frames: Vec<(RgbaImage, u32)> = Vec::new();
    for frame_res in decoder.into_frames().take(MAX_ANIM_FRAMES) {
        let Ok(frame) = frame_res else {
            break;
        };
        let (num, denom) = frame.delay().numer_denom_ms();
        let delay_ms = (num / denom.max(1)).max(MIN_FRAME_DELAY_MS);
        frames.push((frame.into_buffer(), delay_ms));
    }
    if frames.len() < 2 {
        return None;
    }
    let first_frame = frames.first()?.0.clone();
    let gif_bytes = encode_rgba_frames_to_gif(frames, max_dim)?;
    Some((gif_bytes, first_frame))
}

/// Slice a horizontal Zalo sticker sprite sheet into a looping GIF and return `(gif_bytes, first_frame)`.
pub fn transcode_sprite_sheet_to_gif(
    bytes: &[u8],
    total_frames: u32,
    duration_ms: u32,
    max_dim: u32,
) -> Option<(Vec<u8>, RgbaImage)> {
    if !(2..=(MAX_ANIM_FRAMES as u32)).contains(&total_frames) {
        return None;
    }
    let rgba = image::load_from_memory(bytes).ok()?.to_rgba8();
    let frame_w = rgba.width() / total_frames;
    let frame_h = rgba.height();
    if frame_w < 16 || frame_h < 16 {
        return None;
    }
    let delay_ms = if duration_ms == 0 {
        250
    } else {
        duration_ms.max(30).min(1_500)
    };
    let mut frames: Vec<(RgbaImage, u32)> = Vec::with_capacity(total_frames as usize);
    for idx in 0..total_frames {
        let x0 = idx.saturating_mul(frame_w);
        let cropped = image::imageops::crop_imm(&rgba, x0, 0, frame_w, frame_h).to_image();
        frames.push((cropped, delay_ms));
    }
    let first_frame = frames.first()?.0.clone();
    let gif_bytes = encode_rgba_frames_to_gif(frames, max_dim)?;
    Some((gif_bytes, first_frame))
}

/// Preserve animated GIF payloads losslessly or transcode animated WebP payloads to looping GIF.
pub fn prepare_animated_gif(bytes: &[u8], max_dim: u32) -> Option<(Vec<u8>, RgbaImage)> {
    if is_animated_gif(bytes) {
        let first_frame = image::load_from_memory(bytes).ok()?.to_rgba8();
        return Some((bytes.to_vec(), first_frame));
    }
    if is_animated_webp(bytes) {
        return transcode_animated_webp_to_gif(bytes, max_dim);
    }
    None
}
