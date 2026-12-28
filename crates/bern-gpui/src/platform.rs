//! Host platform services for GPUI (`bern::platform`): text & PNG clipboard,
//! system font enumeration, URL launching, and file open/reveal.

use bern_ffi::platform::{
    SystemFont, decode_base64, encode_base64, font_families_from_bytes, is_loopback_http_url,
};
use bern_ffi::protocol::CommandError;
use std::borrow::Cow;
use std::path::Path;
use std::sync::{Arc, OnceLock};

static TEXT_SYSTEM: OnceLock<Arc<gpui::TextSystem>> = OnceLock::new();

pub(crate) fn install_text_system(text_system: Arc<gpui::TextSystem>) {
    let _ = TEXT_SYSTEM.set(text_system);
}

fn register_font(path: &str) -> Result<String, CommandError> {
    let bytes = std::fs::read(path).map_err(|error| {
        let code = if error.kind() == std::io::ErrorKind::NotFound {
            "invalid_path"
        } else {
            "platform_failed"
        };
        CommandError::new(code, format!("failed to read font file: {error}"))
    })?;
    let families = font_families_from_bytes(&bytes);
    if families.is_empty() {
        return Err(CommandError::new(
            "invalid_font",
            "no valid font family found in file",
        ));
    }
    #[cfg(target_os = "macos")]
    imp::register_coretext_font(path);
    if let Some(text_system) = TEXT_SYSTEM.get() {
        text_system
            .add_fonts(vec![Cow::Owned(bytes)])
            .map_err(|error| CommandError::new("platform_failed", error.to_string()))?;
        crate::host::redraw();
    }
    serde_json::to_string(&families)
        .map_err(|error| CommandError::new("platform_failed", error.to_string()))
}

fn unregister_font(path: &str) -> Result<(), CommandError> {
    if path.is_empty() {
        return Err(CommandError::new(
            "invalid_path",
            "font path must not be empty",
        ));
    }
    #[cfg(target_os = "macos")]
    imp::unregister_coretext_font(path);
    if TEXT_SYSTEM.get().is_some() {
        crate::host::redraw();
    }
    Ok(())
}

pub(crate) struct Services;

impl bern_ffi::platform::Services for Services {
    fn request(&self, operation: &str, first: &str, _second: &str) -> Result<String, CommandError> {
        match operation {
            "can_open_https" if first.starts_with("https://") => {
                Ok(if can_open_url(first) { "yes" } else { "no" }.into())
            }
            "open_https" if first.starts_with("https://") => {
                open_url(first).map(|()| String::new())
            }
            "can_open_local_http" if is_loopback_http_url(first) => {
                Ok(if can_open_url(first) { "yes" } else { "no" }.into())
            }
            "open_local_http" if is_loopback_http_url(first) => {
                open_url(first).map(|()| String::new())
            }
            "copy_text" => copy_text(first).map(|()| String::new()),
            "copy_image" => {
                let bytes = decode_base64(first)
                    .map_err(|error| CommandError::new("platform_failed", error))?;
                if bytes.is_empty() {
                    return Err(CommandError::new("invalid_image", "image data is empty"));
                }
                copy_image(&bytes).map(|()| String::new())
            }
            "has_clipboard_image" => Ok(if has_clipboard_image()? { "1" } else { "0" }.into()),
            "read_clipboard_image" => match read_clipboard_image()? {
                Some(bytes) => Ok(encode_base64(&bytes)),
                None => Ok(String::new()),
            },
            "system_fonts" => {
                let fonts = system_fonts()?;
                serde_json::to_string(&fonts)
                    .map_err(|error| CommandError::new("platform_failed", error.to_string()))
            }
            "register_font" => register_font(first),
            "unregister_font" => unregister_font(first).map(|()| String::new()),
            "open_path" => open_path(first).map(|()| String::new()),
            "reveal_path" => reveal_path(first).map(|()| String::new()),
            _ => Err(CommandError::new(
                "platform_unavailable",
                format!("GPUI has no `{operation}`"),
            )),
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSPasteboard, NSPasteboardTypePNG,
        NSPasteboardTypeString, NSPasteboardTypeTIFF, NSWorkspace,
    };
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSString, NSURL};
    use std::ffi::c_void;

    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        static kCTFontFamilyNameAttribute: *const c_void;
        static kCTFontURLAttribute: *const c_void;
        fn CTFontManagerCopyAvailableFontFamilyNames() -> *const c_void;
        fn CTFontDescriptorCreateWithAttributes(attributes: *const c_void) -> *const c_void;
        fn CTFontDescriptorCreateMatchingFontDescriptors(
            descriptor: *const c_void,
            mandatory_attributes: *const c_void,
        ) -> *const c_void;
        fn CTFontDescriptorCopyAttribute(
            descriptor: *const c_void,
            attribute: *const c_void,
        ) -> *const c_void;
        fn CTFontManagerRegisterFontsForURL(
            font_url: *const c_void,
            scope: u32,
            error: *mut *const c_void,
        ) -> u8;
        fn CTFontManagerUnregisterFontsForURL(
            font_url: *const c_void,
            scope: u32,
            error: *mut *const c_void,
        ) -> u8;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
        fn CFArrayGetCount(array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(array: *const c_void, idx: isize) -> *const c_void;
        fn CFStringGetLength(string: *const c_void) -> isize;
        fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
        fn CFStringGetCString(
            string: *const c_void,
            buffer: *mut u8,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        fn CFURLCopyFileSystemPath(url: *const c_void, path_style: isize) -> *const c_void;
    }

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_URL_POSIX_PATH_STYLE: isize = 0;

    unsafe fn cf_string_to_rust(cf: *const c_void) -> Option<String> {
        if cf.is_null() {
            return None;
        }
        // SAFETY: `cf` is a non-null `CFStringRef`.
        let len = unsafe { CFStringGetLength(cf) };
        let max = unsafe { CFStringGetMaximumSizeForEncoding(len, K_CF_STRING_ENCODING_UTF8) } + 1;
        if max <= 0 {
            return None;
        }
        let mut buf = vec![0u8; max as usize];
        let ok =
            unsafe { CFStringGetCString(cf, buf.as_mut_ptr(), max, K_CF_STRING_ENCODING_UTF8) };
        if ok == 0 {
            return None;
        }
        let nul = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        buf.truncate(nul);
        String::from_utf8(buf).ok()
    }

    pub(super) fn can_open_url(url: &str) -> bool {
        let Some(ns_url) = NSURL::URLWithString(&NSString::from_str(url)) else {
            return false;
        };
        NSWorkspace::sharedWorkspace()
            .URLForApplicationToOpenURL(&ns_url)
            .is_some()
    }

    pub(super) fn open_url(url: &str) -> Result<(), CommandError> {
        let ns_url = NSURL::URLWithString(&NSString::from_str(url))
            .ok_or_else(|| CommandError::new("invalid_url", "invalid URL"))?;
        if NSWorkspace::sharedWorkspace().openURL(&ns_url) {
            Ok(())
        } else {
            Err(CommandError::new("platform_failed", "could not open URL"))
        }
    }

    pub(super) fn copy_text(text: &str) -> Result<(), CommandError> {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        let ok =
            unsafe { board.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) };
        if ok {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_failed",
                "could not write text to pasteboard",
            ))
        }
    }

    pub(super) fn copy_image(png_bytes: &[u8]) -> Result<(), CommandError> {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        let data = NSData::with_bytes(png_bytes);
        let ok = unsafe { board.setData_forType(Some(&data), NSPasteboardTypePNG) };
        if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data)
            && let Some(tiff) = image.TIFFRepresentation()
        {
            unsafe {
                let _ = board.setData_forType(Some(&tiff), NSPasteboardTypeTIFF);
            }
        }
        if ok {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_failed",
                "could not write image to pasteboard",
            ))
        }
    }

    pub(super) fn has_clipboard_image() -> Result<bool, CommandError> {
        let board = NSPasteboard::generalPasteboard();
        if let Some(types) = board.types() {
            for idx in 0..types.count() {
                let ty = types.objectAtIndex(idx).to_string();
                if ty == "public.png"
                    || ty == "public.tiff"
                    || ty == "public.jpeg"
                    || ty == "public.heic"
                    || ty == "public.webp"
                    || ty == "com.compuserve.gif"
                    || ty == "com.microsoft.bmp"
                {
                    return Ok(true);
                }
            }
        }
        Ok(NSImage::initWithPasteboard(NSImage::alloc(), &board).is_some())
    }

    pub(super) fn read_clipboard_image() -> Result<Option<Vec<u8>>, CommandError> {
        let board = NSPasteboard::generalPasteboard();
        if let Some(png) = unsafe { board.dataForType(NSPasteboardTypePNG) } {
            let bytes = png.to_vec();
            if !bytes.is_empty() {
                return Ok(Some(bytes));
            }
        }
        if let Some(tiff) = unsafe { board.dataForType(NSPasteboardTypeTIFF) }
            && let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff)
        {
            let props = NSDictionary::new();
            if let Some(png) = unsafe {
                rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props)
            } {
                let bytes = png.to_vec();
                if !bytes.is_empty() {
                    return Ok(Some(bytes));
                }
            }
        }
        if let Some(image) = NSImage::initWithPasteboard(NSImage::alloc(), &board)
            && let Some(tiff) = image.TIFFRepresentation()
            && let Some(rep) = NSBitmapImageRep::imageRepWithData(&tiff)
        {
            let props = NSDictionary::new();
            if let Some(png) = unsafe {
                rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &props)
            } {
                let bytes = png.to_vec();
                if !bytes.is_empty() {
                    return Ok(Some(bytes));
                }
            }
        }
        Ok(None)
    }

    pub(super) fn system_fonts() -> Result<Vec<SystemFont>, CommandError> {
        let mut fonts = Vec::new();
        // SAFETY: CoreText/CoreFoundation APIs are thread-safe and retain/release balanced.
        unsafe {
            let families = CTFontManagerCopyAvailableFontFamilyNames();
            if families.is_null() {
                return Ok(fonts);
            }
            let count = CFArrayGetCount(families);
            for i in 0..count {
                let cf_family = CFArrayGetValueAtIndex(families, i);
                let Some(family) = cf_string_to_rust(cf_family) else {
                    continue;
                };
                let key = kCTFontFamilyNameAttribute;
                let val = cf_family;
                let attrs = CFDictionaryCreate(
                    std::ptr::null(),
                    &key,
                    &val,
                    1,
                    std::ptr::null(),
                    std::ptr::null(),
                );
                let mut path = None;
                if !attrs.is_null() {
                    let desc = CTFontDescriptorCreateWithAttributes(attrs);
                    CFRelease(attrs);
                    if !desc.is_null() {
                        let matches =
                            CTFontDescriptorCreateMatchingFontDescriptors(desc, std::ptr::null());
                        CFRelease(desc);
                        if !matches.is_null() {
                            let mcount = CFArrayGetCount(matches);
                            for j in 0..mcount {
                                let matched = CFArrayGetValueAtIndex(matches, j);
                                let cf_url =
                                    CTFontDescriptorCopyAttribute(matched, kCTFontURLAttribute);
                                if !cf_url.is_null() {
                                    let cf_path =
                                        CFURLCopyFileSystemPath(cf_url, K_CF_URL_POSIX_PATH_STYLE);
                                    CFRelease(cf_url);
                                    if !cf_path.is_null() {
                                        path = cf_string_to_rust(cf_path);
                                        CFRelease(cf_path);
                                        if path.is_some() {
                                            break;
                                        }
                                    }
                                }
                            }
                            CFRelease(matches);
                        }
                    }
                }
                fonts.push(SystemFont { family, path });
            }
            CFRelease(families);
        }
        Ok(fonts)
    }

    pub(super) fn open_path(path: &str) -> Result<(), CommandError> {
        if !Path::new(path).exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        if NSWorkspace::sharedWorkspace().openURL(&url) {
            Ok(())
        } else {
            Err(CommandError::new("platform_failed", "could not open path"))
        }
    }

    pub(super) fn reveal_path(path: &str) -> Result<(), CommandError> {
        if !Path::new(path).exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let urls = NSArray::from_retained_slice(&[url]);
        NSWorkspace::sharedWorkspace().activateFileViewerSelectingURLs(&urls);
        Ok(())
    }

    pub(super) fn register_coretext_font(path: &str) {
        const K_CT_FONT_MANAGER_SCOPE_PROCESS: u32 = 1;
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let cf_url = objc2::rc::Retained::as_ptr(&url).cast::<c_void>();
        let mut cf_err: *const c_void = std::ptr::null();
        // SAFETY: `cf_url` is a valid toll-free bridged `CFURLRef`; error is released if non-null.
        unsafe {
            let _ = CTFontManagerRegisterFontsForURL(
                cf_url,
                K_CT_FONT_MANAGER_SCOPE_PROCESS,
                &mut cf_err,
            );
            if !cf_err.is_null() {
                CFRelease(cf_err);
            }
        }
    }

    pub(super) fn unregister_coretext_font(path: &str) {
        const K_CT_FONT_MANAGER_SCOPE_PROCESS: u32 = 1;
        let url = NSURL::fileURLWithPath(&NSString::from_str(path));
        let cf_url = objc2::rc::Retained::as_ptr(&url).cast::<c_void>();
        let mut cf_err: *const c_void = std::ptr::null();
        // SAFETY: `cf_url` is a valid toll-free bridged `CFURLRef`; error is released if non-null.
        unsafe {
            let _ = CTFontManagerUnregisterFontsForURL(
                cf_url,
                K_CT_FONT_MANAGER_SCOPE_PROCESS,
                &mut cf_err,
            );
            if !cf_err.is_null() {
                CFRelease(cf_err);
            }
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(hwnd: *mut c_void) -> i32;
        fn EmptyClipboard() -> i32;
        fn CloseClipboard() -> i32;
        fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalFree(mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(mem: *mut c_void) -> i32;
        fn GlobalSize(mem: *mut c_void) -> usize;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteW(
            hwnd: *mut c_void,
            operation: *const u16,
            file: *const u16,
            parameters: *const u16,
            directory: *const u16,
            show_cmd: i32,
        ) -> isize;
    }

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;
    const CF_DIBV5: u32 = 17;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const SW_SHOWNORMAL: i32 = 1;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn shell_open(target: &str) -> Result<(), CommandError> {
        let op = wide("open");
        let file = wide(target);
        // SAFETY: null-terminated UTF-16 strings passed to standard ShellExecuteW.
        let rc = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if rc > 32 {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_failed",
                format!("ShellExecuteW failed with code {rc}"),
            ))
        }
    }

    pub(super) fn can_open_url(_url: &str) -> bool {
        true
    }

    pub(super) fn open_url(url: &str) -> Result<(), CommandError> {
        shell_open(url)
    }

    fn set_clipboard_bytes(format: u32, bytes: &[u8]) -> Result<(), CommandError> {
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err(CommandError::new(
                    "platform_failed",
                    "could not open Windows clipboard",
                ));
            }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if mem.is_null() {
                CloseClipboard();
                return Err(CommandError::new("platform_failed", "GlobalAlloc failed"));
            }
            let ptr = GlobalLock(mem) as *mut u8;
            if ptr.is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return Err(CommandError::new("platform_failed", "GlobalLock failed"));
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            GlobalUnlock(mem);
            if SetClipboardData(format, mem).is_null() {
                GlobalFree(mem);
                CloseClipboard();
                return Err(CommandError::new(
                    "platform_failed",
                    "SetClipboardData failed",
                ));
            }
            CloseClipboard();
            Ok(())
        }
    }

    pub(super) fn copy_text(text: &str) -> Result<(), CommandError> {
        let units = wide(text);
        let bytes =
            unsafe { std::slice::from_raw_parts(units.as_ptr().cast::<u8>(), units.len() * 2) };
        set_clipboard_bytes(CF_UNICODETEXT, bytes)
    }

    fn encode_dibv5_from_png(png_bytes: &[u8]) -> Option<Vec<u8>> {
        let rgba = image::load_from_memory_with_format(png_bytes, image::ImageFormat::Png)
            .ok()?
            .to_rgba8();
        let (w, h) = rgba.dimensions();
        if w == 0 || h == 0 {
            return None;
        }
        let header_len: usize = 124; // BITMAPV5HEADER
        let pixel_bytes = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
        let mut out = vec![0u8; header_len + pixel_bytes];
        out[0..4].copy_from_slice(&(header_len as u32).to_le_bytes());
        out[4..8].copy_from_slice(&(w as i32).to_le_bytes());
        out[8..12].copy_from_slice(&(h as i32).to_le_bytes()); // bottom-up DIB
        out[12..14].copy_from_slice(&1u16.to_le_bytes()); // biPlanes
        out[14..16].copy_from_slice(&32u16.to_le_bytes()); // biBitCount
        out[16..20].copy_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS
        out[20..24].copy_from_slice(&(pixel_bytes as u32).to_le_bytes());
        out[40..44].copy_from_slice(&0x00FF_0000u32.to_le_bytes()); // bV5RedMask
        out[44..48].copy_from_slice(&0x0000_FF00u32.to_le_bytes()); // bV5GreenMask
        out[48..52].copy_from_slice(&0x0000_00FFu32.to_le_bytes()); // bV5BlueMask
        out[52..56].copy_from_slice(&0xFF00_0000u32.to_le_bytes()); // bV5AlphaMask
        out[56..60].copy_from_slice(&0x7352_4742u32.to_le_bytes()); // LCS_sRGB ("sRGB")
        let src = rgba.as_raw();
        let dst = &mut out[header_len..];
        let row_bytes = w as usize * 4;
        for y in 0..(h as usize) {
            let src_row = &src[y * row_bytes..(y + 1) * row_bytes];
            let dst_y = (h as usize - 1) - y;
            let dst_row = &mut dst[dst_y * row_bytes..(dst_y + 1) * row_bytes];
            for x in 0..(w as usize) {
                let i = x * 4;
                dst_row[i] = src_row[i + 2];
                dst_row[i + 1] = src_row[i + 1];
                dst_row[i + 2] = src_row[i];
                dst_row[i + 3] = src_row[i + 3];
            }
        }
        Some(out)
    }

    fn decode_dib_to_png(dib: &[u8]) -> Option<Vec<u8>> {
        if dib.len() < 40 {
            return None;
        }
        let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
        if header_size < 40 || dib.len() < header_size {
            return None;
        }
        let width_i = i32::from_le_bytes(dib[4..8].try_into().ok()?);
        let height_i = i32::from_le_bytes(dib[8..12].try_into().ok()?);
        let bpp = u16::from_le_bytes(dib[14..16].try_into().ok()?);
        let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
        let clr_used = u32::from_le_bytes(dib[32..36].try_into().ok()?) as usize;
        if width_i <= 0 || height_i == 0 {
            return None;
        }
        let w = width_i as usize;
        let top_down = height_i < 0;
        let h = height_i.unsigned_abs() as usize;
        if w > 16384 || h > 16384 {
            return None;
        }
        let masks_extra = if header_size == 40 && compression == 3 {
            12
        } else {
            0
        };
        let palette_bytes = if bpp <= 8 {
            let entries = if clr_used > 0 {
                clr_used
            } else {
                1usize << bpp
            };
            entries * 4
        } else {
            clr_used * 4
        };
        let pixel_offset = header_size
            .checked_add(masks_extra)?
            .checked_add(palette_bytes)?;
        if dib.len() < pixel_offset {
            return None;
        }
        let pixels = &dib[pixel_offset..];
        let mut rgba = vec![0u8; w.checked_mul(h)?.checked_mul(4)?];
        match bpp {
            32 if compression == 0 || compression == 3 => {
                let stride = w * 4;
                if pixels.len() < stride * h {
                    return None;
                }
                let mut any_alpha = false;
                for y in 0..h {
                    let src_y = if top_down { y } else { h - 1 - y };
                    let srow = &pixels[src_y * stride..(src_y + 1) * stride];
                    let drow = &mut rgba[y * stride..(y + 1) * stride];
                    for x in 0..w {
                        let i = x * 4;
                        let a = srow[i + 3];
                        if a != 0 {
                            any_alpha = true;
                        }
                        drow[i] = srow[i + 2];
                        drow[i + 1] = srow[i + 1];
                        drow[i + 2] = srow[i];
                        drow[i + 3] = a;
                    }
                }
                // Many Win32 apps put opaque 32-bit DIBs with alpha byte = 0.
                if !any_alpha {
                    for px in rgba.chunks_exact_mut(4) {
                        px[3] = 255;
                    }
                }
            }
            24 if compression == 0 => {
                let stride = (w * 3).div_ceil(4) * 4;
                if pixels.len() < stride * h {
                    return None;
                }
                for y in 0..h {
                    let src_y = if top_down { y } else { h - 1 - y };
                    let srow = &pixels[src_y * stride..(src_y + 1) * stride];
                    let drow = &mut rgba[y * w * 4..(y + 1) * w * 4];
                    for x in 0..w {
                        let si = x * 3;
                        let di = x * 4;
                        drow[di] = srow[si + 2];
                        drow[di + 1] = srow[si + 1];
                        drow[di + 2] = srow[si];
                        drow[di + 3] = 255;
                    }
                }
            }
            _ => return None,
        }
        let img = image::RgbaImage::from_raw(w as u32, h as u32, rgba)?;
        let mut out = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut out, image::ImageFormat::Png)
            .ok()?;
        Some(out.into_inner())
    }

    unsafe fn put_clipboard_format(format: u32, bytes: &[u8]) -> bool {
        let mem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) };
        if mem.is_null() {
            return false;
        }
        let ptr = unsafe { GlobalLock(mem) } as *mut u8;
        if ptr.is_null() {
            unsafe { GlobalFree(mem) };
            return false;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, bytes.len());
            GlobalUnlock(mem);
            if SetClipboardData(format, mem).is_null() {
                GlobalFree(mem);
                return false;
            }
        }
        true
    }

    pub(super) fn copy_image(png_bytes: &[u8]) -> Result<(), CommandError> {
        let png_name = wide("PNG");
        let fmt_png = unsafe { RegisterClipboardFormatW(png_name.as_ptr()) };
        let dibv5 = encode_dibv5_from_png(png_bytes);
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err(CommandError::new(
                    "platform_failed",
                    "could not open Windows clipboard",
                ));
            }
            EmptyClipboard();
            let png_ok = fmt_png != 0 && put_clipboard_format(fmt_png, png_bytes);
            let dib_ok = dibv5
                .as_deref()
                .is_some_and(|dib| put_clipboard_format(CF_DIBV5, dib));
            CloseClipboard();
            if png_ok || dib_ok {
                Ok(())
            } else {
                Err(CommandError::new(
                    "platform_failed",
                    "SetClipboardData failed",
                ))
            }
        }
    }

    pub(super) fn has_clipboard_image() -> Result<bool, CommandError> {
        let png_name = wide("PNG");
        unsafe {
            let fmt_png = RegisterClipboardFormatW(png_name.as_ptr());
            Ok((fmt_png != 0 && IsClipboardFormatAvailable(fmt_png) != 0)
                || IsClipboardFormatAvailable(CF_DIBV5) != 0
                || IsClipboardFormatAvailable(CF_DIB) != 0)
        }
    }

    unsafe fn read_clipboard_format(format: u32) -> Option<Vec<u8>> {
        let handle = unsafe { GetClipboardData(format) };
        if handle.is_null() {
            return None;
        }
        let size = unsafe { GlobalSize(handle) };
        let ptr = unsafe { GlobalLock(handle) } as *const u8;
        let data = if !ptr.is_null() && size > 0 {
            Some(unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec())
        } else {
            None
        };
        if !ptr.is_null() {
            unsafe { GlobalUnlock(handle) };
        }
        data
    }

    pub(super) fn read_clipboard_image() -> Result<Option<Vec<u8>>, CommandError> {
        let png_name = wide("PNG");
        let fmt_png = unsafe { RegisterClipboardFormatW(png_name.as_ptr()) };
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Ok(None);
            }
            let png_raw = (fmt_png != 0)
                .then(|| read_clipboard_format(fmt_png))
                .flatten();
            let dib_raw = if png_raw.is_none() {
                read_clipboard_format(CF_DIBV5).or_else(|| read_clipboard_format(CF_DIB))
            } else {
                None
            };
            CloseClipboard();
            if let Some(png) = png_raw {
                return Ok(Some(png));
            }
            if let Some(dib) = dib_raw {
                return Ok(decode_dib_to_png(&dib));
            }
            Ok(None)
        }
    }

    pub(super) fn system_fonts() -> Result<Vec<SystemFont>, CommandError> {
        let mut fonts = Vec::new();
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let dir = Path::new(&windir).join("Fonts");
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase());
                if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc")) {
                    continue;
                }
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    let family = stem.split('-').next().unwrap_or(stem).trim().to_string();
                    if !family.is_empty() {
                        fonts.push(SystemFont {
                            family,
                            path: Some(path.display().to_string()),
                        });
                    }
                }
            }
        }
        Ok(fonts)
    }

    pub(super) fn open_path(path: &str) -> Result<(), CommandError> {
        if !Path::new(path).exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        shell_open(path)
    }

    pub(super) fn reveal_path(path: &str) -> Result<(), CommandError> {
        if !Path::new(path).exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{path}"))
            .spawn()
            .map(|_| ())
            .map_err(|error| CommandError::new("platform_failed", error.to_string()))
    }
}

#[cfg(any(target_os = "linux", target_os = "freebsd"))]
mod imp {
    use super::*;
    use std::io::Write;
    use std::process::{Command, Stdio};

    pub(super) fn can_open_url(_url: &str) -> bool {
        true
    }

    pub(super) fn open_url(url: &str) -> Result<(), CommandError> {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| CommandError::new("platform_failed", error.to_string()))
    }

    fn pipe_to(program: &str, args: &[&str], bytes: &[u8]) -> bool {
        let Ok(mut child) = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(bytes);
        }
        child.wait().is_ok_and(|status| status.success())
    }

    pub(super) fn copy_text(text: &str) -> Result<(), CommandError> {
        let bytes = text.as_bytes();
        if pipe_to("wl-copy", &[], bytes)
            || pipe_to("xclip", &["-selection", "clipboard"], bytes)
            || pipe_to("xsel", &["--clipboard", "--input"], bytes)
        {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_unavailable",
                "no Linux clipboard utility (wl-copy/xclip/xsel) found",
            ))
        }
    }

    pub(super) fn copy_image(png_bytes: &[u8]) -> Result<(), CommandError> {
        if pipe_to("wl-copy", &["--type", "image/png"], png_bytes)
            || pipe_to(
                "xclip",
                &["-selection", "clipboard", "-t", "image/png"],
                png_bytes,
            )
        {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_unavailable",
                "no Linux clipboard image utility (wl-copy/xclip) found",
            ))
        }
    }

    pub(super) fn has_clipboard_image() -> Result<bool, CommandError> {
        for (prog, args) in [
            ("wl-paste", &["--list-types"][..]),
            (
                "xclip",
                &["-o", "-selection", "clipboard", "-t", "TARGETS"][..],
            ),
        ] {
            if let Ok(output) = Command::new(prog).args(args).output()
                && output.status.success()
            {
                let text = String::from_utf8_lossy(&output.stdout);
                return Ok(text.lines().any(|line| {
                    matches!(
                        line.trim(),
                        "image/png" | "image/jpeg" | "image/webp" | "image/gif"
                    )
                }));
            }
        }
        Ok(false)
    }

    pub(super) fn read_clipboard_image() -> Result<Option<Vec<u8>>, CommandError> {
        for (prog, args) in [
            ("wl-paste", &["--no-newline", "--type", "image/png"][..]),
            (
                "xclip",
                &["-o", "-selection", "clipboard", "-t", "image/png"][..],
            ),
        ] {
            if let Ok(output) = Command::new(prog).args(args).output()
                && output.status.success()
                && !output.stdout.is_empty()
            {
                return Ok(Some(output.stdout));
            }
        }
        for mime in ["image/jpeg", "image/webp", "image/gif"] {
            for (prog, args) in [
                ("wl-paste", vec!["--no-newline", "--type", mime]),
                ("xclip", vec!["-o", "-selection", "clipboard", "-t", mime]),
            ] {
                if let Ok(output) = Command::new(prog).args(&args).output()
                    && output.status.success()
                    && !output.stdout.is_empty()
                    && let Ok(img) = image::load_from_memory(&output.stdout)
                {
                    let mut out = std::io::Cursor::new(Vec::new());
                    if img.write_to(&mut out, image::ImageFormat::Png).is_ok() {
                        return Ok(Some(out.into_inner()));
                    }
                }
            }
        }
        Ok(None)
    }

    fn scan_dir(dir: &Path, fonts: &mut Vec<SystemFont>) {
        let Ok(read) = std::fs::read_dir(dir) else {
            return;
        };
        for item in read.flatten() {
            let path = item.path();
            if path.is_dir() {
                scan_dir(&path, fonts);
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            if !matches!(ext.as_deref(), Some("ttf" | "otf" | "ttc" | "otc")) {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let family = stem
                    .split('-')
                    .next()
                    .unwrap_or(stem)
                    .replace('_', " ")
                    .trim()
                    .to_string();
                if !family.is_empty() {
                    fonts.push(SystemFont {
                        family,
                        path: Some(path.display().to_string()),
                    });
                }
            }
        }
    }

    pub(super) fn system_fonts() -> Result<Vec<SystemFont>, CommandError> {
        let mut fonts = Vec::new();
        if let Ok(output) = Command::new("fc-list")
            .args(["--format=%{family}\t%{file}\n"])
            .output()
            && output.status.success()
        {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                if let Some((families, file)) = line.split_once('\t') {
                    let family = families.split(',').next().unwrap_or("").trim();
                    let file = file.trim();
                    if !family.is_empty() {
                        fonts.push(SystemFont {
                            family: family.to_string(),
                            path: (!file.is_empty()).then(|| file.to_string()),
                        });
                    }
                }
            }
        }
        if fonts.is_empty() {
            let mut dirs = vec![
                std::path::PathBuf::from("/usr/share/fonts"),
                std::path::PathBuf::from("/usr/local/share/fonts"),
            ];
            if let Ok(home) = std::env::var("HOME") {
                let home = std::path::PathBuf::from(home);
                dirs.push(home.join(".local/share/fonts"));
                dirs.push(home.join(".fonts"));
            }
            for dir in dirs {
                scan_dir(&dir, &mut fonts);
            }
        }
        Ok(fonts)
    }

    pub(super) fn open_path(path: &str) -> Result<(), CommandError> {
        if !Path::new(path).exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| CommandError::new("platform_failed", error.to_string()))
    }

    pub(super) fn reveal_path(path: &str) -> Result<(), CommandError> {
        let target = Path::new(path);
        if !target.exists() {
            return Err(CommandError::new(
                "platform_failed",
                format!("path does not exist: {path}"),
            ));
        }
        let folder = if target.is_dir() {
            target
        } else {
            target.parent().unwrap_or(target)
        };
        Command::new("xdg-open")
            .arg(folder)
            .spawn()
            .map(|_| ())
            .map_err(|error| CommandError::new("platform_failed", error.to_string()))
    }
}

use imp::{
    can_open_url, copy_image, copy_text, has_clipboard_image, open_path, open_url,
    read_clipboard_image, reveal_path, system_fonts,
};

#[cfg(test)]
mod tests {
    use super::*;
    use bern_ffi::platform::Services as _;

    #[test]
    fn local_http_dispatch_accepts_loopback_and_rejects_remote() {
        let services = Services;
        let reply = services
            .request("can_open_local_http", "http://127.0.0.1:8787/", "")
            .unwrap();
        assert!(matches!(reply.as_str(), "yes" | "no"));

        for bad in [
            "http://example.com/",
            "http://192.168.1.1:8787/",
            "http://localhost.evil.com/",
            "https://127.0.0.1:8787/",
            "file:///etc/passwd",
        ] {
            assert!(services.request("can_open_local_http", bad, "").is_err());
            assert!(services.request("open_local_http", bad, "").is_err());
        }
    }

    #[test]
    fn unregister_font_rejects_empty_and_accepts_non_empty_path() {
        let services = Services;
        assert_eq!(
            services
                .request("unregister_font", "", "")
                .unwrap_err()
                .code,
            "invalid_path"
        );
        assert_eq!(
            services
                .request("unregister_font", "/tmp/bern_nonexistent_font.ttf", "")
                .unwrap(),
            ""
        );
    }
}
