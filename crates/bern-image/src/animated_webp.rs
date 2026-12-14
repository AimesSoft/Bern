//! Animated WebP detection and decoding for targets whose platform image
//! loader does not animate WebP natively.

use std::io::Cursor;

/// Default upper bound on decoded animation frames.
pub const DEFAULT_MAX_ANIMATED_FRAMES: usize = 160;
/// Default upper bound on total decoded RGBA/BGRA bytes across all frames.
pub const DEFAULT_MAX_ANIMATED_BYTES: usize = 32 * 1024 * 1024;
/// Upper bound on single-frame scratch allocations inside the WebP decoder.
pub const MAX_DECODE_MEMORY_BYTES: usize = 64 * 1024 * 1024;

/// Output channel order for decoded premultiplied 8-bit animation frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PixelFormat {
    /// Premultiplied 8-bit R, G, B, A.
    RgbaPremul,
    /// Premultiplied 8-bit B, G, R, A.
    BgraPremul,
}

/// One composited frame of an animated picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimatedFrame {
    pub pixels: Vec<u8>,
    pub delay_ms: u32,
}

/// A decoded multi-frame picture with uniform frame dimensions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimatedPicture {
    pub width: u32,
    pub height: u32,
    pub frames: Vec<AnimatedFrame>,
}

/// Returns true when `data` begins with a RIFF/WEBP container whose headers
/// declare animation (`VP8X` animation bit `0x02` or an `ANIM` chunk).
///
/// Works on both full files and short header prefixes (30+ bytes cover a
/// standard `RIFF` + `WEBP` + `VP8X` header).
pub fn is_animated_webp(data: &[u8]) -> bool {
    if data.len() < 12 || &data[..4] != b"RIFF" || &data[8..12] != b"WEBP" {
        return false;
    }
    let mut pos = 12usize;
    while let Some(header_end) = pos.checked_add(8) {
        if header_end > data.len() {
            break;
        }
        let fourcc = &data[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            data[pos + 4],
            data[pos + 5],
            data[pos + 6],
            data[pos + 7],
        ]) as usize;
        match fourcc {
            b"VP8X" => {
                if chunk_size >= 10
                    && let Some(end) = header_end.checked_add(10)
                    && end <= data.len()
                {
                    return (data[header_end] & 0x02) != 0;
                }
                return false;
            }
            b"ANIM" => return true,
            b"VP8 " | b"VP8L" => return false,
            _ => {}
        }
        let Some(padded) = chunk_size.checked_add(chunk_size & 1) else {
            break;
        };
        let Some(next) = header_end.checked_add(padded) else {
            break;
        };
        if next > data.len() {
            break;
        }
        pos = next;
    }
    false
}

/// Decodes a multi-frame animated WebP into premultiplied 8-bit frames.
///
/// Returns `None` for non-WebP data, static or single-frame WebPs, invalid
/// bitstreams, or zero/too-small limits.
pub fn decode_animated_webp(
    data: &[u8],
    max_side: Option<u32>,
    max_frames: usize,
    max_bytes: usize,
    format: PixelFormat,
) -> Option<AnimatedPicture> {
    if !is_animated_webp(data) || max_frames < 2 || max_bytes == 0 {
        return None;
    }

    let mut decoder = image_webp::WebPDecoder::new(Cursor::new(data)).ok()?;
    decoder.set_memory_limit(MAX_DECODE_MEMORY_BYTES);
    if !decoder.is_animated() {
        return None;
    }

    let (src_w, src_h) = decoder.dimensions();
    let total = decoder.num_frames() as usize;
    if src_w == 0 || src_h == 0 || total < 2 {
        return None;
    }

    let frame_cap = total.min(max_frames);
    let (dst_w, dst_h) = target_dimensions(src_w, src_h, max_side, frame_cap, max_bytes)?;

    let raw_len = decoder.output_buffer_size()?;
    if raw_len == 0 || raw_len > MAX_DECODE_MEMORY_BYTES {
        return None;
    }
    let has_alpha = decoder.has_alpha();
    let expected_raw_len = (src_w as usize)
        .checked_mul(src_h as usize)?
        .checked_mul(if has_alpha { 4 } else { 3 })?;
    if raw_len != expected_raw_len {
        return None;
    }

    let dst_frame_bytes = (dst_w as usize).checked_mul(dst_h as usize)?.checked_mul(4)?;
    let mut raw = vec![0u8; raw_len];
    let mut frames = Vec::with_capacity(frame_cap);
    let mut accumulated_bytes = 0usize;

    for _ in 0..frame_cap {
        if !frames.is_empty() && accumulated_bytes.saturating_add(dst_frame_bytes) > max_bytes {
            break;
        }
        let raw_ms = match decoder.read_frame(&mut raw) {
            Ok(ms) => ms,
            Err(image_webp::DecodingError::NoMoreFrames) => break,
            Err(_) => return None,
        };
        let pixels = convert_and_resize_frame(&raw, src_w, src_h, has_alpha, dst_w, dst_h, format);
        let delay_ms = if raw_ms < 11 { 100 } else { raw_ms };
        accumulated_bytes = accumulated_bytes.saturating_add(pixels.len());
        frames.push(AnimatedFrame { pixels, delay_ms });
    }

    if frames.len() >= 2 {
        Some(AnimatedPicture {
            width: dst_w,
            height: dst_h,
            frames,
        })
    } else {
        None
    }
}

fn target_dimensions(
    src_w: u32,
    src_h: u32,
    max_side: Option<u32>,
    frame_cap: usize,
    max_bytes: usize,
) -> Option<(u32, u32)> {
    let mut dst_w = src_w;
    let mut dst_h = src_h;

    if let Some(limit) = max_side
        && limit > 0
    {
        let longer = src_w.max(src_h);
        if longer > limit {
            let scale = f64::from(limit) / f64::from(longer);
            dst_w = ((f64::from(src_w) * scale).round() as u32)
                .clamp(1, src_w);
            dst_h = ((f64::from(src_h) * scale).round() as u32)
                .clamp(1, src_h);
        }
    }

    let est_frame_bytes = (dst_w as usize).checked_mul(dst_h as usize)?.checked_mul(4)?;
    let est_total = est_frame_bytes.saturating_mul(frame_cap);
    if est_total > max_bytes {
        let mut scale = (max_bytes as f64 / est_total as f64).sqrt();
        let longer = dst_w.max(dst_h);
        if longer > 64 {
            let floor_scale = 64.0 / f64::from(longer);
            if scale < floor_scale {
                let fw = ((f64::from(dst_w) * floor_scale).floor() as u32).clamp(1, dst_w);
                let fh = ((f64::from(dst_h) * floor_scale).floor() as u32).clamp(1, dst_h);
                let floor_frame_bytes = (fw as usize).saturating_mul(fh as usize).saturating_mul(4);
                if floor_frame_bytes.saturating_mul(2) <= max_bytes {
                    scale = floor_scale;
                }
            }
        }
        dst_w = ((f64::from(dst_w) * scale).floor() as u32).clamp(1, dst_w);
        dst_h = ((f64::from(dst_h) * scale).floor() as u32).clamp(1, dst_h);
    }

    Some((dst_w, dst_h))
}

#[inline]
fn premultiply(c: u8, a: u16) -> u8 {
    ((u16::from(c) * a + 127) / 255) as u8
}

#[inline]
fn pack_pixel(r: u8, g: u8, b: u8, a: u8, format: PixelFormat) -> [u8; 4] {
    match format {
        PixelFormat::RgbaPremul => [r, g, b, a],
        PixelFormat::BgraPremul => [b, g, r, a],
    }
}

fn convert_and_resize_frame(
    raw: &[u8],
    src_w: u32,
    src_h: u32,
    has_alpha: bool,
    dst_w: u32,
    dst_h: u32,
    format: PixelFormat,
) -> Vec<u8> {
    let sw = src_w as usize;
    let sh = src_h as usize;
    let dw = dst_w as usize;
    let dh = dst_h as usize;

    if sw == dw && sh == dh {
        let mut out = Vec::with_capacity(dw * dh * 4);
        if has_alpha {
            for p in raw.chunks_exact(4) {
                let a = p[3];
                let a16 = u16::from(a);
                let pr = premultiply(p[0], a16);
                let pg = premultiply(p[1], a16);
                let pb = premultiply(p[2], a16);
                out.extend_from_slice(&pack_pixel(pr, pg, pb, a, format));
            }
        } else {
            for p in raw.chunks_exact(3) {
                out.extend_from_slice(&pack_pixel(p[0], p[1], p[2], 255, format));
            }
        }
        return out;
    }

    // Premultiply in source space before filtering to avoid dark halos along
    // transparent edges.
    let mut premul = Vec::with_capacity(sw * sh * 4);
    if has_alpha {
        for p in raw.chunks_exact(4) {
            let a = p[3];
            let a16 = u16::from(a);
            premul.extend_from_slice(&[
                premultiply(p[0], a16),
                premultiply(p[1], a16),
                premultiply(p[2], a16),
                a,
            ]);
        }
    } else {
        for p in raw.chunks_exact(3) {
            premul.extend_from_slice(&[p[0], p[1], p[2], 255]);
        }
    }

    // Separable exact area-average downscale in premultiplied RGBA space.
    let x_scale = sw as f64 / dw as f64;
    let y_scale = sh as f64 / dh as f64;

    let x_spans: Vec<(usize, usize, f64, f64)> = (0..dw)
        .map(|dx| {
            let x0 = dx as f64 * x_scale;
            let x1 = (dx + 1) as f64 * x_scale;
            let ix0 = (x0.floor() as usize).min(sw - 1);
            let ix1 = (x1.ceil() as usize).min(sw).max(ix0 + 1);
            (ix0, ix1, x0, x1)
        })
        .collect();

    let mut horiz = vec![0.0f32; sh * dw * 4];
    for sy in 0..sh {
        let src_row = &premul[sy * sw * 4..(sy + 1) * sw * 4];
        let dst_row = &mut horiz[sy * dw * 4..(sy + 1) * dw * 4];
        for (dx, &(ix0, ix1, x0, x1)) in x_spans.iter().enumerate() {
            let mut acc = [0.0f64; 4];
            let mut w_sum = 0.0f64;
            for sx in ix0..ix1 {
                let w = ((sx + 1) as f64).min(x1) - (sx as f64).max(x0);
                if w <= 0.0 {
                    continue;
                }
                let base = sx * 4;
                acc[0] += f64::from(src_row[base]) * w;
                acc[1] += f64::from(src_row[base + 1]) * w;
                acc[2] += f64::from(src_row[base + 2]) * w;
                acc[3] += f64::from(src_row[base + 3]) * w;
                w_sum += w;
            }
            let inv = if w_sum > 0.0 { 1.0 / w_sum } else { 0.0 };
            let out_base = dx * 4;
            dst_row[out_base] = (acc[0] * inv) as f32;
            dst_row[out_base + 1] = (acc[1] * inv) as f32;
            dst_row[out_base + 2] = (acc[2] * inv) as f32;
            dst_row[out_base + 3] = (acc[3] * inv) as f32;
        }
    }

    let mut out = Vec::with_capacity(dw * dh * 4);
    for dy in 0..dh {
        let y0 = dy as f64 * y_scale;
        let y1 = (dy + 1) as f64 * y_scale;
        let iy0 = (y0.floor() as usize).min(sh - 1);
        let iy1 = (y1.ceil() as usize).min(sh).max(iy0 + 1);
        for dx in 0..dw {
            let mut acc = [0.0f64; 4];
            let mut w_sum = 0.0f64;
            for sy in iy0..iy1 {
                let w = ((sy + 1) as f64).min(y1) - (sy as f64).max(y0);
                if w <= 0.0 {
                    continue;
                }
                let base = (sy * dw + dx) * 4;
                acc[0] += f64::from(horiz[base]) * w;
                acc[1] += f64::from(horiz[base + 1]) * w;
                acc[2] += f64::from(horiz[base + 2]) * w;
                acc[3] += f64::from(horiz[base + 3]) * w;
                w_sum += w;
            }
            let inv = if w_sum > 0.0 { 1.0 / w_sum } else { 0.0 };
            let a = (acc[3] * inv).round().clamp(0.0, 255.0) as u8;
            let r = ((acc[0] * inv).round().clamp(0.0, 255.0) as u8).min(a);
            let g = ((acc[1] * inv).round().clamp(0.0, 255.0) as u8).min(a);
            let b = ((acc[2] * inv).round().clamp(0.0, 255.0) as u8).min(a);
            out.extend_from_slice(&pack_pixel(r, g, b, a, format));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4x4 2-frame lossless RGBA animated WebP:
    /// - frame 0: solid RGBA (200, 100, 50, 128), delay 50 ms
    /// - frame 1: solid RGBA (40, 80, 160, 255), delay 5 ms (clamped to 100 ms)
    const ANIMATED_RGBA_WEBP: &[u8] = &[
        0x52, 0x49, 0x46, 0x46, 0x88, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38,
        0x58, 0x0a, 0x00, 0x00, 0x00, 0x12, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x00,
        0x41, 0x4e, 0x49, 0x4d, 0x06, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x41,
        0x4e, 0x4d, 0x46, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
        0x00, 0x03, 0x00, 0x00, 0x32, 0x00, 0x00, 0x02, 0x56, 0x50, 0x38, 0x4c, 0x11, 0x00, 0x00,
        0x00, 0x2f, 0x03, 0xc0, 0x00, 0x10, 0x07, 0x50, 0xb2, 0x22, 0x57, 0xa6, 0x80, 0x81, 0x88,
        0xe8, 0x7f, 0x00, 0x00, 0x41, 0x4e, 0x4d, 0x46, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x00, 0x05, 0x00, 0x00, 0x00, 0x56, 0x50,
        0x38, 0x4c, 0x11, 0x00, 0x00, 0x00, 0x2f, 0x03, 0xc0, 0x00, 0x00, 0x07, 0x50, 0xa8, 0xa2,
        0x14, 0xb4, 0xff, 0x81, 0x88, 0xe8, 0x7f, 0x00, 0x00,
    ];

    /// 4x4 2-frame lossless opaque RGB animated WebP (`has_alpha() == false`):
    /// - frame 0: solid RGB (220, 110, 40), delay 40 ms
    /// - frame 1: solid RGB (30, 90, 180), delay 60 ms
    const ANIMATED_RGB_WEBP: &[u8] = &[
        0x52, 0x49, 0x46, 0x46, 0x88, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38,
        0x58, 0x0a, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x00,
        0x41, 0x4e, 0x49, 0x4d, 0x06, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x41,
        0x4e, 0x4d, 0x46, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03, 0x00,
        0x00, 0x03, 0x00, 0x00, 0x28, 0x00, 0x00, 0x02, 0x56, 0x50, 0x38, 0x4c, 0x11, 0x00, 0x00,
        0x00, 0x2f, 0x03, 0xc0, 0x00, 0x00, 0x07, 0x50, 0xb7, 0x72, 0x17, 0xa5, 0xff, 0x81, 0x88,
        0xe8, 0x7f, 0x00, 0x00, 0x41, 0x4e, 0x4d, 0x46, 0x2a, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x03, 0x00, 0x00, 0x03, 0x00, 0x00, 0x3c, 0x00, 0x00, 0x00, 0x56, 0x50,
        0x38, 0x4c, 0x11, 0x00, 0x00, 0x00, 0x2f, 0x03, 0xc0, 0x00, 0x00, 0x07, 0x50, 0xad, 0x7a,
        0x94, 0xb6, 0xff, 0x81, 0x88, 0xe8, 0x7f, 0x00, 0x00,
    ];

    fn make_webp_chunk(fourcc: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8 + payload.len() + (payload.len() & 1));
        out.extend_from_slice(fourcc);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        if payload.len() & 1 != 0 {
            out.push(0);
        }
        out
    }

    fn wrap_riff_webp(body: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + body.len());
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(body);
        out
    }

    #[test]
    fn is_animated_webp_header_detection_and_bounds() {
        assert!(!is_animated_webp(&[]));
        assert!(!is_animated_webp(b"RIFF1234WEB"));
        assert!(!is_animated_webp(b"GIF89a0000000000"));

        // Static simple VP8 / VP8L.
        let vp8 = wrap_riff_webp(&make_webp_chunk(b"VP8 ", &[0u8; 12]));
        assert!(!is_animated_webp(&vp8));
        let vp8l = wrap_riff_webp(&make_webp_chunk(b"VP8L", &[0u8; 12]));
        assert!(!is_animated_webp(&vp8l));

        // Static extended VP8X (alpha only, no animation bit).
        let vp8x_static = wrap_riff_webp(&make_webp_chunk(
            b"VP8X",
            &[0x10, 0, 0, 0, 3, 0, 0, 3, 0, 0],
        ));
        assert!(!is_animated_webp(&vp8x_static));

        // Truncated VP8X payload (< 10 bytes).
        let vp8x_short = wrap_riff_webp(&make_webp_chunk(b"VP8X", &[0x02, 0, 0, 0]));
        assert!(!is_animated_webp(&vp8x_short));

        // Animated VP8X full file and 32-byte header prefix.
        assert!(is_animated_webp(ANIMATED_RGBA_WEBP));
        assert!(is_animated_webp(&ANIMATED_RGBA_WEBP[..32]));
        assert!(is_animated_webp(ANIMATED_RGB_WEBP));

        // Unknown odd-sized chunk followed by ANIM chunk.
        let mut body = make_webp_chunk(b"JUNK", &[1, 2, 3]);
        body.extend_from_slice(&make_webp_chunk(b"ANIM", &[0, 0, 0, 0, 0, 0]));
        let anim_after_junk = wrap_riff_webp(&body);
        assert!(is_animated_webp(&anim_after_junk));

        // Malformed overflowing chunk size must not panic or match.
        let mut bad = Vec::new();
        bad.extend_from_slice(b"RIFF\x20\x00\x00\x00WEBPJUNK\xff\xff\xff\xffANIM\x06\x00\x00\x00\x00\x00\x00\x00\x00\x00");
        assert!(!is_animated_webp(&bad));
    }

    #[test]
    fn rejects_static_and_single_frame_webp() {
        let mut static_webp = Vec::new();
        let pixels = vec![255u8; 4 * 4 * 4];
        image_webp::WebPEncoder::new(&mut static_webp)
            .encode(&pixels, 4, 4, image_webp::ColorType::Rgba8)
            .unwrap();
        assert!(!is_animated_webp(&static_webp));
        assert!(
            decode_animated_webp(
                &static_webp,
                None,
                DEFAULT_MAX_ANIMATED_FRAMES,
                DEFAULT_MAX_ANIMATED_BYTES,
                PixelFormat::RgbaPremul,
            )
            .is_none()
        );

        // Single-frame ANMF container with VP8X animation flag still returns None.
        let mut single = ANIMATED_RGBA_WEBP[..94].to_vec();
        let riff_len = (single.len() - 8) as u32;
        single[4..8].copy_from_slice(&riff_len.to_le_bytes());
        assert!(is_animated_webp(&single));
        assert!(
            decode_animated_webp(
                &single,
                None,
                DEFAULT_MAX_ANIMATED_FRAMES,
                DEFAULT_MAX_ANIMATED_BYTES,
                PixelFormat::RgbaPremul,
            )
            .is_none()
        );
    }

    #[test]
    fn decodes_rgba_premul_bgra_premul_and_delay_clamping() {
        let rgba = decode_animated_webp(
            ANIMATED_RGBA_WEBP,
            None,
            DEFAULT_MAX_ANIMATED_FRAMES,
            DEFAULT_MAX_ANIMATED_BYTES,
            PixelFormat::RgbaPremul,
        )
        .expect("RGBA animated WebP should decode");
        assert_eq!((rgba.width, rgba.height), (4, 4));
        assert_eq!(rgba.frames.len(), 2);
        assert_eq!(rgba.frames[0].delay_ms, 50);
        // 5 ms < 11 ms is clamped to 100 ms.
        assert_eq!(rgba.frames[1].delay_ms, 100);
        // (200, 100, 50, 128) premultiplied -> (100, 50, 25, 128).
        assert_eq!(&rgba.frames[0].pixels[0..4], &[100, 50, 25, 128]);
        assert_eq!(&rgba.frames[1].pixels[0..4], &[40, 80, 160, 255]);

        let bgra = decode_animated_webp(
            ANIMATED_RGBA_WEBP,
            None,
            DEFAULT_MAX_ANIMATED_FRAMES,
            DEFAULT_MAX_ANIMATED_BYTES,
            PixelFormat::BgraPremul,
        )
        .expect("BGRA animated WebP should decode");
        assert_eq!(&bgra.frames[0].pixels[0..4], &[25, 50, 100, 128]);
        assert_eq!(&bgra.frames[1].pixels[0..4], &[160, 80, 40, 255]);
    }

    #[test]
    fn decodes_opaque_three_channel_rgb_webp() {
        let rgba = decode_animated_webp(
            ANIMATED_RGB_WEBP,
            None,
            DEFAULT_MAX_ANIMATED_FRAMES,
            DEFAULT_MAX_ANIMATED_BYTES,
            PixelFormat::RgbaPremul,
        )
        .expect("Opaque RGB animated WebP should decode");
        assert_eq!((rgba.width, rgba.height), (4, 4));
        assert_eq!(rgba.frames.len(), 2);
        assert_eq!(rgba.frames[0].delay_ms, 40);
        assert_eq!(rgba.frames[1].delay_ms, 60);
        assert_eq!(&rgba.frames[0].pixels[0..4], &[220, 110, 40, 255]);
        assert_eq!(&rgba.frames[1].pixels[0..4], &[30, 90, 180, 255]);

        let bgra = decode_animated_webp(
            ANIMATED_RGB_WEBP,
            None,
            DEFAULT_MAX_ANIMATED_FRAMES,
            DEFAULT_MAX_ANIMATED_BYTES,
            PixelFormat::BgraPremul,
        )
        .expect("Opaque RGB animated WebP should decode to BGRA");
        assert_eq!(&bgra.frames[0].pixels[0..4], &[40, 110, 220, 255]);
        assert_eq!(&bgra.frames[1].pixels[0..4], &[180, 90, 30, 255]);
    }

    #[test]
    fn downscales_with_max_side_and_memory_budget() {
        let scaled = decode_animated_webp(
            ANIMATED_RGBA_WEBP,
            Some(2),
            DEFAULT_MAX_ANIMATED_FRAMES,
            DEFAULT_MAX_ANIMATED_BYTES,
            PixelFormat::RgbaPremul,
        )
        .expect("Scaled animated WebP should decode");
        assert_eq!((scaled.width, scaled.height), (2, 2));
        assert_eq!(scaled.frames.len(), 2);
        assert_eq!(scaled.frames[0].pixels.len(), 2 * 2 * 4);
        assert_eq!(&scaled.frames[0].pixels[0..4], &[100, 50, 25, 128]);
        assert_eq!(&scaled.frames[1].pixels[0..4], &[40, 80, 160, 255]);

        // Memory budget of 32 bytes for 2 frames forces 4x4 down to 2x2 (16 bytes/frame).
        let budgeted = decode_animated_webp(
            ANIMATED_RGBA_WEBP,
            None,
            DEFAULT_MAX_ANIMATED_FRAMES,
            32,
            PixelFormat::BgraPremul,
        )
        .expect("Budgeted animated WebP should downscale and decode");
        assert_eq!((budgeted.width, budgeted.height), (2, 2));
        assert_eq!(budgeted.frames.len(), 2);
        assert_eq!(&budgeted.frames[0].pixels[0..4], &[25, 50, 100, 128]);

        // max_frames < 2 returns None.
        assert!(
            decode_animated_webp(
                ANIMATED_RGBA_WEBP,
                None,
                1,
                DEFAULT_MAX_ANIMATED_BYTES,
                PixelFormat::RgbaPremul,
            )
            .is_none()
        );
    }

    #[test]
    fn premultiplied_downscale_avoids_dark_halos() {
        // 2x1: left is opaque red (255, 0, 0, 255), right is transparent black (0, 0, 0, 0).
        let raw = [255, 0, 0, 255, 0, 0, 0, 0];
        let out = convert_and_resize_frame(&raw, 2, 1, true, 1, 1, PixelFormat::RgbaPremul);
        assert_eq!(out, vec![128, 0, 0, 128]);
        let out_bgra = convert_and_resize_frame(&raw, 2, 1, true, 1, 1, PixelFormat::BgraPremul);
        assert_eq!(out_bgra, vec![0, 0, 128, 128]);
    }
}
