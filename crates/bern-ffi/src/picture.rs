//! HDR pictures for frontends that draw them themselves: the Windows
//! frontends, whose XAML `Image` has no HDR. Decoded by `bern-image`; a
//! panic while decoding counts as a picture that does not decode.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// A decoded picture: RGBA rows, top to bottom, upright, in linear scRGB
/// (BT.709 primaries) with straight alpha and 1.0 at SDR white.
#[repr(C)]
pub struct BernPicture {
    pub width: u32,
    pub height: u32,
    /// The brightest color component, at least 1.
    pub peak: f32,
    pub pixels: *mut f32,
    pub len: usize,
}

/// How a picture carries HDR: 0 not at all (or not a picture), 1 PQ,
/// 2 HLG, 3 a gain map. Reads headers only.
///
/// # Safety
/// `data` must point to `len` readable bytes, or be null with `len == 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_picture_kind(data: *const u8, len: usize) -> u32 {
    // SAFETY: the caller's contract.
    let data = unsafe { bytes(data, len) };
    catch_unwind(|| match bern_image::kind(data) {
        None => 0,
        Some(bern_image::Kind::Pq) => 1,
        Some(bern_image::Kind::Hlg) => 2,
        Some(bern_image::Kind::GainMap) => 3,
    })
    .unwrap_or(0)
}

/// Decode an HDR picture into `out`. `headroom` is the display's peak over
/// its SDR white, which decides how much of a gain map applies; zero or
/// less applies all of it. False when the picture is not HDR or does not
/// decode; `out` is then untouched. Release a decoded picture with
/// `bern_picture_free`.
///
/// # Safety
/// `data` must point to `len` readable bytes, or be null with `len == 0`;
/// `out` must point to writable memory for one `BernPicture`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_picture_decode(
    data: *const u8,
    len: usize,
    headroom: f32,
    out: *mut BernPicture,
) -> bool {
    // SAFETY: the caller's contract.
    let data = unsafe { bytes(data, len) };
    let headroom = (headroom > 0.0).then_some(headroom);
    let decoded = catch_unwind(AssertUnwindSafe(|| {
        bern_image::decode(data, headroom, bern_image::Primaries::Bt709)
    }));
    let Ok(Ok(Some(picture))) = decoded else {
        return false;
    };
    let pixels = Box::into_raw(picture.pixels.into_boxed_slice());
    // SAFETY: the caller's contract.
    unsafe {
        out.write(BernPicture {
            width: picture.width,
            height: picture.height,
            peak: picture.peak,
            len: pixels.len(),
            pixels: pixels.cast(),
        });
    }
    true
}

/// Release the pixels of a picture from `bern_picture_decode`.
///
/// # Safety
/// `picture` must come from `bern_picture_decode` and not be freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_picture_free(picture: BernPicture) {
    if !picture.pixels.is_null() {
        // SAFETY: the pixels are the boxed slice `bern_picture_decode` made.
        drop(unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                picture.pixels,
                picture.len,
            ))
        });
    }
}

/// A decoded animated WebP picture: `frame_count` contiguous premultiplied
/// BGRA8 frames (`width * height * 4` bytes each) with per-frame delays in
/// milliseconds.
#[repr(C)]
pub struct BernAnimatedPicture {
    pub width: u32,
    pub height: u32,
    pub frame_count: u32,
    pub pixels: *mut u8,
    pub pixels_len: usize,
    pub delays_ms: *mut u32,
    pub delays_len: usize,
}

/// Whether `data` is an animated WebP container. Reads headers only.
///
/// # Safety
/// `data` must point to `len` readable bytes, or be null with `len == 0`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_animated_webp_is(data: *const u8, len: usize) -> bool {
    // SAFETY: the caller's contract.
    let data = unsafe { bytes(data, len) };
    catch_unwind(|| bern_image::is_animated_webp(data)).unwrap_or(false)
}

/// Decode an animated WebP picture into `out` as contiguous premultiplied
/// BGRA8 frames. Pass `max_side == 0` for no explicit side cap (the decoder
/// still enforces its default frame count and memory budgets). False when
/// `out` is null, `data` is not an animated WebP, or decoding fails; `out` is
/// then untouched. Release a decoded picture with `bern_animated_webp_free`.
///
/// # Safety
/// `data` must point to `len` readable bytes, or be null with `len == 0`;
/// `out` must be null or point to writable memory for one `BernAnimatedPicture`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_animated_webp_decode(
    data: *const u8,
    len: usize,
    max_side: u32,
    out: *mut BernAnimatedPicture,
) -> bool {
    if out.is_null() {
        return false;
    }
    // SAFETY: the caller's contract.
    let data = unsafe { bytes(data, len) };
    let max_side = (max_side > 0).then_some(max_side);
    let decoded = catch_unwind(AssertUnwindSafe(|| {
        bern_image::decode_animated_webp(
            data,
            max_side,
            bern_image::DEFAULT_MAX_ANIMATED_FRAMES,
            bern_image::DEFAULT_MAX_ANIMATED_BYTES,
            bern_image::PixelFormat::BgraPremul,
        )
    }));
    let Ok(Some(picture)) = decoded else {
        return false;
    };
    let Ok(frame_count) = u32::try_from(picture.frames.len()) else {
        return false;
    };
    let Some(frame_bytes) = (picture.width as usize)
        .checked_mul(picture.height as usize)
        .and_then(|px| px.checked_mul(4))
    else {
        return false;
    };
    let Some(total_bytes) = frame_bytes.checked_mul(picture.frames.len()) else {
        return false;
    };
    let mut flat_pixels = Vec::with_capacity(total_bytes);
    let mut delays = Vec::with_capacity(picture.frames.len());
    for frame in picture.frames {
        if frame.pixels.len() != frame_bytes {
            return false;
        }
        flat_pixels.extend_from_slice(&frame.pixels);
        delays.push(frame.delay_ms);
    }
    let pixels = Box::into_raw(flat_pixels.into_boxed_slice());
    let delays_ms = Box::into_raw(delays.into_boxed_slice());
    // SAFETY: `out` is non-null and writable per the caller's contract.
    unsafe {
        out.write(BernAnimatedPicture {
            width: picture.width,
            height: picture.height,
            frame_count,
            pixels_len: pixels.len(),
            pixels: pixels.cast(),
            delays_len: delays_ms.len(),
            delays_ms: delays_ms.cast(),
        });
    }
    true
}

/// Release the pixel and delay buffers of a picture from `bern_animated_webp_decode`.
///
/// # Safety
/// `picture` must come from `bern_animated_webp_decode` (or have null pointers)
/// and not be freed before.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bern_animated_webp_free(picture: BernAnimatedPicture) {
    if !picture.pixels.is_null() {
        // SAFETY: `pixels` is the boxed slice `bern_animated_webp_decode` made.
        drop(unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                picture.pixels,
                picture.pixels_len,
            ))
        });
    }
    if !picture.delays_ms.is_null() {
        // SAFETY: `delays_ms` is the boxed slice `bern_animated_webp_decode` made.
        drop(unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                picture.delays_ms,
                picture.delays_len,
            ))
        });
    }
}

unsafe fn bytes<'a>(data: *const u8, len: usize) -> &'a [u8] {
    if data.is_null() || len == 0 {
        &[]
    } else {
        // SAFETY: the caller's contract.
        unsafe { std::slice::from_raw_parts(data, len) }
    }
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

    #[test]
    fn decodes_and_frees_through_the_c_abi() {
        let data = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../bern-image/tests/fixtures/hdr-pq.png"
        ))
        .unwrap();
        // SAFETY: valid buffers.
        unsafe {
            assert_eq!(bern_picture_kind(data.as_ptr(), data.len()), 1);
            assert_eq!(bern_picture_kind(std::ptr::null(), 0), 0);
            let mut picture = std::mem::MaybeUninit::<BernPicture>::uninit();
            assert!(bern_picture_decode(
                data.as_ptr(),
                data.len(),
                0.0,
                picture.as_mut_ptr()
            ));
            let picture = picture.assume_init();
            assert_eq!(
                (picture.width, picture.height, picture.len),
                (640, 360, 640 * 360 * 4)
            );
            assert!((picture.peak - 4.0).abs() < 0.02);
            bern_picture_free(picture);
        }
    }

    #[test]
    fn decodes_and_frees_animated_webp_through_the_c_abi() {
        // SAFETY: valid pointers and lengths.
        unsafe {
            assert!(!bern_animated_webp_is(std::ptr::null(), 0));
            assert!(!bern_animated_webp_is(b"GIF89a000000".as_ptr(), 12));
            assert!(bern_animated_webp_is(
                ANIMATED_RGBA_WEBP.as_ptr(),
                ANIMATED_RGBA_WEBP.len()
            ));
            assert!(!bern_animated_webp_decode(
                ANIMATED_RGBA_WEBP.as_ptr(),
                ANIMATED_RGBA_WEBP.len(),
                0,
                std::ptr::null_mut()
            ));

            let mut picture = std::mem::MaybeUninit::<BernAnimatedPicture>::uninit();
            assert!(bern_animated_webp_decode(
                ANIMATED_RGBA_WEBP.as_ptr(),
                ANIMATED_RGBA_WEBP.len(),
                0,
                picture.as_mut_ptr()
            ));
            let picture = picture.assume_init();
            assert_eq!(
                (picture.width, picture.height, picture.frame_count),
                (4, 4, 2)
            );
            assert_eq!(picture.pixels_len, 4 * 4 * 4 * 2);
            assert_eq!(picture.delays_len, 2);

            let pixels = std::slice::from_raw_parts(picture.pixels, picture.pixels_len);
            let delays = std::slice::from_raw_parts(picture.delays_ms, picture.delays_len);
            // Premultiplied BGRA8 for frame 0 (200, 100, 50, 128) -> (25, 50, 100, 128).
            assert_eq!(&pixels[0..4], &[25, 50, 100, 128]);
            // Premultiplied BGRA8 for frame 1 (40, 80, 160, 255) -> (160, 80, 40, 255).
            assert_eq!(&pixels[64..68], &[160, 80, 40, 255]);
            assert_eq!(delays, &[50, 100]);

            bern_animated_webp_free(picture);

            // Freeing null pointers must be a safe no-op.
            bern_animated_webp_free(BernAnimatedPicture {
                width: 0,
                height: 0,
                frame_count: 0,
                pixels: std::ptr::null_mut(),
                pixels_len: 0,
                delays_ms: std::ptr::null_mut(),
                delays_len: 0,
            });
        }
    }
}
