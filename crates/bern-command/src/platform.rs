//! Small host services that need the platform's document and UI APIs.
//!
//! Android installs these services before starting the engine. Calls are
//! synchronous and may copy large files; engines should perform imports
//! and exports on a worker thread. Other hosts report an explicit
//! `platform_unavailable` error until they install an implementation.

use bern_protocol::CommandError;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

/// Error returned by platform service calls.
pub type PlatformError = CommandError;

/// An installed system font family and its optional local font file path.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SystemFont {
    pub family: String,
    pub path: Option<String>,
}

/// The host implementation, installed before commands are accepted.
pub trait Services: Send + Sync {
    /// Execute one of the operations exposed by this module.
    fn request(&self, operation: &str, first: &str, second: &str) -> Result<String, CommandError>;
}

static SERVICES: RwLock<Option<Arc<dyn Services>>> = RwLock::new(None);

/// Install platform services. Hosts call this before creating the engine.
pub fn install(services: impl Services + 'static) {
    *SERVICES.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(services));
}

pub(crate) fn request(operation: &str, first: &str, second: &str) -> Result<String, CommandError> {
    // In the browser the page is the host: the engine reaches its
    // clipboard through the page's imports.
    #[cfg(target_arch = "wasm32")]
    if operation == "copy_text" && SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        #[link(wasm_import_module = "bern")]
        unsafe extern "C" {
            fn copy_text(ptr: *const u8, len: usize) -> i32;
        }
        // SAFETY: the page reads `len` bytes at `ptr` before returning.
        let status = unsafe { copy_text(first.as_ptr(), first.len()) };
        return if status == 0 {
            Ok(String::new())
        } else {
            Err(CommandError::new(
                "platform_unavailable",
                "the page has no clipboard",
            ))
        };
    }
    let host = SERVICES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| {
            CommandError::new("platform_unavailable", "the host has no platform services")
        })?;
    host.request(operation, first, second)
}

fn path_text(path: &Path) -> Result<&str, CommandError> {
    path.to_str()
        .ok_or_else(|| CommandError::new("invalid_path", "the path is not valid UTF-8"))
}

/// The interface language selected by the host, also available on engine threads.
static UI_LANGUAGE: RwLock<String> = RwLock::new(String::new());

/// Publish the host's current BCP 47 language tag after launch or a language change.
pub fn set_ui_language(tag: &str) {
    *UI_LANGUAGE.write().unwrap_or_else(|e| e.into_inner()) = tag.to_owned();
}

/// A headless engine or a host without localized UI returns an empty tag.
pub fn ui_language() -> String {
    #[cfg(target_os = "android")]
    if let Ok(tag) = request("ui_language", "", "") {
        return tag;
    }
    UI_LANGUAGE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

/// External handlers receive HTTPS links only, never files or custom schemes.
fn https_url(url: &str) -> bool {
    !url.chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
        && url
            .strip_prefix("https://")
            .and_then(|rest| rest.split(['/', '?', '#']).next())
            .is_some_and(|authority| !authority.is_empty() && !authority.contains('@'))
}

/// Whether `url` is an absolute `http://` link pointing strictly to a loopback
/// host (`127.0.0.1`, `localhost`, or `[::1]`) with an optional valid TCP port.
pub fn is_loopback_http_url(url: &str) -> bool {
    if url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
    {
        return false;
    }
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    let (host, port) = if let Some(after_ipv6) = authority.strip_prefix("[::1]") {
        ("[::1]", after_ipv6)
    } else if let Some(colon) = authority.find(':') {
        (&authority[..colon], &authority[colon..])
    } else {
        (authority, "")
    };
    let host_ok = host == "127.0.0.1" || host.eq_ignore_ascii_case("localhost") || host == "[::1]";
    if !host_ok {
        return false;
    }
    if port.is_empty() {
        return true;
    }
    let Some(port_digits) = port.strip_prefix(':') else {
        return false;
    };
    !port_digits.is_empty()
        && port_digits.bytes().all(|b| b.is_ascii_digit())
        && port_digits.parse::<u16>().is_ok_and(|p| p > 0)
}

/// Whether the host can hand an HTTPS URL to an external browser or handler.
pub fn can_open_https(url: &str) -> bool {
    https_url(url) && request("can_open_https", url, "").is_ok_and(|s| s.is_empty() || s == "yes")
}

/// Hand an HTTPS URL to the system's chosen application after a user action.
pub fn open_https(url: &str) -> Result<(), CommandError> {
    if !https_url(url) {
        return Err(CommandError::new(
            "invalid_url",
            "expected an absolute HTTPS link",
        ));
    }
    request("open_https", url, "").map(|_| ())
}

/// Whether the host can hand a loopback HTTP URL (`127.0.0.1`, `localhost`, or
/// `[::1]`) to an external browser or handler.
pub fn can_open_local_http(url: &str) -> bool {
    is_loopback_http_url(url)
        && request("can_open_local_http", url, "").is_ok_and(|s| s.is_empty() || s == "yes")
}

/// Hand a loopback HTTP URL (`127.0.0.1`, `localhost`, or `[::1]`) to the
/// system's chosen application after a user action.
pub fn open_local_http(url: &str) -> Result<(), CommandError> {
    if !is_loopback_http_url(url) {
        return Err(CommandError::new(
            "invalid_url",
            "expected an absolute loopback HTTP link",
        ));
    }
    request("open_local_http", url, "").map(|_| ())
}

/// Copy text using the system clipboard on the UI thread.
pub fn copy_text(text: &str) -> Result<(), CommandError> {
    request("copy_text", text, "").map(|_| ())
}

/// Encode raw bytes as standard base64 (RFC 4648) for platform host bridges.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Decode standard base64 (RFC 4648), ignoring ASCII whitespace.
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf = [0u8; 4];
    let mut len = 0usize;
    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            buf[len] = 255;
            len += 1;
        } else {
            let val = match byte {
                b'A'..=b'Z' => byte - b'A',
                b'a'..=b'z' => byte - b'a' + 26,
                b'0'..=b'9' => byte - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                _ => return Err(format!("invalid base64 byte: 0x{byte:02x}")),
            };
            buf[len] = val;
            len += 1;
        }
        if len == 4 {
            if buf[0] == 255 || buf[1] == 255 {
                return Err("malformed base64 padding".into());
            }
            out.push((buf[0] << 2) | (buf[1] >> 4));
            if buf[2] != 255 {
                out.push((buf[1] << 4) | (buf[2] >> 2));
                if buf[3] != 255 {
                    out.push((buf[2] << 6) | buf[3]);
                }
            }
            len = 0;
        }
    }
    if len != 0 {
        return Err("truncated base64 payload".into());
    }
    Ok(out)
}

/// Copy a PNG image to the system clipboard.
pub fn copy_image(png_bytes: &[u8]) -> Result<(), PlatformError> {
    if png_bytes.is_empty() {
        return Err(CommandError::new("invalid_image", "image data is empty"));
    }
    #[cfg(target_arch = "wasm32")]
    if SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        #[link(wasm_import_module = "bern")]
        unsafe extern "C" {
            fn copy_image(ptr: *const u8, len: usize) -> i32;
        }
        // SAFETY: the page reads `len` bytes at `ptr` before returning.
        let status = unsafe { copy_image(png_bytes.as_ptr(), png_bytes.len()) };
        return if status == 0 {
            Ok(())
        } else {
            Err(CommandError::new(
                "platform_unavailable",
                "the page cannot write images to the clipboard",
            ))
        };
    }
    let encoded = encode_base64(png_bytes);
    request("copy_image", &encoded, "").map(|_| ())
}

/// Return whether the system clipboard currently holds an image, without
/// decoding the full image payload or triggering intrusive paste prompts on
/// platforms that expose metadata-only inspection.
pub fn has_clipboard_image() -> Result<bool, PlatformError> {
    #[cfg(target_arch = "wasm32")]
    if SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        return Ok(false);
    }
    let raw = request("has_clipboard_image", "", "")?;
    let trimmed = raw.trim();
    Ok(trimmed == "1"
        || trimmed.eq_ignore_ascii_case("true")
        || trimmed.eq_ignore_ascii_case("yes"))
}

/// Read an image from the system clipboard as PNG bytes, or `Ok(None)` when
/// the clipboard does not currently hold an image.
pub fn read_clipboard_image() -> Result<Option<Vec<u8>>, PlatformError> {
    #[cfg(target_arch = "wasm32")]
    if SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        return Err(CommandError::new(
            "platform_unavailable",
            "synchronous clipboard image reading is not available in the browser",
        ));
    }
    let raw = request("read_clipboard_image", "", "")?;
    if raw.trim().is_empty() {
        return Ok(None);
    }
    decode_base64(&raw).map(Some).map_err(|error| {
        CommandError::new(
            "platform_failed",
            format!("invalid clipboard image payload: {error}"),
        )
    })
}

/// Enumerate installed system font families (with optional local font file
/// paths), sorted by family name and deduplicated.
pub fn system_fonts() -> Result<Vec<SystemFont>, PlatformError> {
    #[cfg(target_arch = "wasm32")]
    if SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        return Err(CommandError::new(
            "platform_unavailable",
            "system font enumeration is not available in the browser",
        ));
    }
    let raw = request("system_fonts", "", "")?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    let parsed: Vec<SystemFont> = serde_json::from_str(&raw).map_err(|error| {
        CommandError::new(
            "platform_failed",
            format!("invalid system fonts payload: {error}"),
        )
    })?;
    let mut by_family: BTreeMap<(String, String), Option<String>> = BTreeMap::new();
    for font in parsed {
        let family = font.family.trim().to_string();
        if family.is_empty() {
            continue;
        }
        let path = font
            .path
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());
        let key = (family.to_lowercase(), family);
        by_family
            .entry(key)
            .and_modify(|existing| {
                if existing.is_none() && path.is_some() {
                    *existing = path.clone();
                }
            })
            .or_insert(path);
    }
    Ok(by_family
        .into_iter()
        .map(|((_, family), path)| SystemFont { family, path })
        .collect())
}

/// Extract deduplicated font family names from raw `.ttf`, `.otf`, or `.ttc`
/// bytes, preferring OpenType typographic (preferred) family names over legacy
/// family names and preserving first-seen order.
pub fn font_families_from_bytes(bytes: &[u8]) -> Vec<String> {
    fn table_family_name(table: ttf_parser::name::Table<'_>) -> Option<String> {
        let pick = |target_id: u16| -> Option<String> {
            let mut mac_or_unicode: Option<String> = None;
            let mut fallback: Option<String> = None;
            for name in table.names {
                if name.name_id != target_id {
                    continue;
                }
                let Some(decoded) = name.to_string() else {
                    continue;
                };
                let trimmed = decoded.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if name.platform_id == ttf_parser::PlatformId::Windows && name.language_id == 0x0409
                {
                    return Some(trimmed.to_string());
                }
                if (name.platform_id == ttf_parser::PlatformId::Unicode
                    || (name.platform_id == ttf_parser::PlatformId::Macintosh
                        && name.language_id == 0))
                    && mac_or_unicode.is_none()
                {
                    mac_or_unicode = Some(trimmed.to_string());
                }
                if fallback.is_none() {
                    fallback = Some(trimmed.to_string());
                }
            }
            mac_or_unicode.or(fallback)
        };
        pick(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| pick(ttf_parser::name_id::FAMILY))
    }

    let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    let mut families = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let name_tag = ttf_parser::Tag::from_bytes(b"name");
    for index in 0..count {
        let Ok(raw_face) = ttf_parser::RawFace::parse(bytes, index) else {
            continue;
        };
        let Some(name_data) = raw_face.table(name_tag) else {
            continue;
        };
        let Some(name_table) = ttf_parser::name::Table::parse(name_data) else {
            continue;
        };
        if let Some(family) = table_family_name(name_table)
            && seen.insert(family.to_lowercase())
        {
            families.push(family);
        }
    }
    families
}

/// Read a local `.ttf`, `.otf`, or `.ttc` font file and extract its
/// deduplicated family names (preferred family first).
pub fn font_families_from_file(path: &Path) -> Result<Vec<String>, PlatformError> {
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
    Ok(families)
}

#[cfg(not(target_arch = "wasm32"))]
fn normalize_font_path(path: &Path) -> PathBuf {
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| {
        if let (Some(parent), Some(file_name)) = (path.parent(), path.file_name()) {
            let base = if parent.as_os_str().is_empty() {
                std::env::current_dir()
                    .ok()
                    .and_then(|d| std::fs::canonicalize(d).ok())
            } else {
                std::fs::canonicalize(parent).ok()
            };
            if let Some(base) = base {
                return base.join(file_name);
            }
        }
        if path.is_relative()
            && let Ok(cwd) = std::env::current_dir()
        {
            return cwd.join(path);
        }
        path.to_path_buf()
    });
    #[cfg(target_os = "windows")]
    if let Some(raw) = canonical.to_str() {
        if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc}"));
        }
        if let Some(stripped) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    canonical
}

/// Register a local `.ttf`, `.otf`, or `.ttc` font file for use by the current
/// process's UI and desktop overlays. Returns the deduplicated list of family
/// names resolved from the file (primary family first), ready to pass to
/// `font_family`.
pub fn register_font(path: impl AsRef<Path>) -> Result<Vec<String>, PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        return Err(CommandError::new(
            "platform_unavailable",
            "local font registration is not available in the browser",
        ));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = path.as_ref();
        if !path.is_file() {
            return Err(CommandError::new(
                "invalid_path",
                format!("font file does not exist: {}", path.display()),
            ));
        }
        let normalized = normalize_font_path(path);
        let path_str = path_text(&normalized)?;
        let raw = request("register_font", path_str, "")?;
        let families = if raw.trim().is_empty() {
            font_families_from_file(&normalized)?
        } else {
            let parsed: Vec<String> = serde_json::from_str(&raw).map_err(|error| {
                CommandError::new(
                    "platform_failed",
                    format!("invalid register_font payload: {error}"),
                )
            })?;
            let mut families = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            for family in parsed {
                let trimmed = family.trim();
                if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
                    families.push(trimmed.to_string());
                }
            }
            families
        };
        #[cfg(target_os = "windows")]
        crate::overlay::register_windows_font_path(&normalized);
        Ok(families)
    }
}

/// Unregister a local font file previously registered with [`register_font`]
/// for the current process so host font caches release stale file paths before
/// deletion or replacement.
pub fn unregister_font(path: impl AsRef<Path>) -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        return Err(CommandError::new(
            "platform_unavailable",
            "local font unregistration is not available in the browser",
        ));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = path.as_ref();
        if path.as_os_str().is_empty() {
            return Err(CommandError::new(
                "invalid_path",
                "font path must not be empty",
            ));
        }
        let normalized = normalize_font_path(path);
        let path_str = path_text(&normalized)?;
        let result = request("unregister_font", path_str, "").map(|_| ());
        #[cfg(target_os = "windows")]
        crate::overlay::unregister_windows_font_path(&normalized);
        result
    }
}

/// Reveal a local file or folder in the system file manager (Finder on macOS,
/// File Explorer on Windows, the desktop file manager on Linux).
pub fn reveal_path(path: impl AsRef<Path>) -> Result<(), PlatformError> {
    #[cfg(target_arch = "wasm32")]
    if SERVICES.read().unwrap_or_else(|e| e.into_inner()).is_none() {
        return Err(CommandError::new(
            "platform_unavailable",
            "file manager reveal is not available in the browser",
        ));
    }
    request("reveal_path", path_text(path.as_ref())?, "").map(|_| ())
}

/// Reveal a local file or folder in the system file manager.
pub fn reveal_in_file_manager(path: &str) -> Result<(), PlatformError> {
    reveal_path(path)
}

/// Save the picture at `path`, a PNG or a JPEG, where the system keeps the
/// user's photos, for other apps to pick from: the photo library on iOS,
/// which asks the user the first time (`[app].photos` says why), and the
/// Pictures collection on Android 10 and later. `refused` when the user
/// does not allow it, `platform_unavailable` where there is no such place.
/// The call waits for the system's answer: make it on a worker thread.
pub fn save_image(path: impl AsRef<Path>) -> Result<(), CommandError> {
    request("save_image", path_text(path.as_ref())?, "").map(|_| ())
}

/// Save the video at `path` (such as an MP4 or MOV) where the system keeps
/// the user's media, for other apps to pick from: the photo library on iOS,
/// which asks the user the first time (`[app].photos` says why), and the
/// Movies collection on Android 10 and later. `refused` when the user does
/// not allow it, `platform_unavailable` where there is no such place.
/// The call waits for the system's answer: make it on a worker thread.
pub fn save_video(path: impl AsRef<Path>) -> Result<(), CommandError> {
    request("save_video", path_text(path.as_ref())?, "").map(|_| ())
}

/// Open a local file or a `content://` document with another application.
/// Android grants read access only to that file. Private directories must
/// be exported with [`export_path`] before another application can browse them.
pub fn open_path(path: impl AsRef<Path>) -> Result<(), CommandError> {
    request("open_path", path_text(path.as_ref())?, "").map(|_| ())
}

/// `<shared>/Android/data/<package>/files`, created by the system when
/// missing. Needs no runtime permission, unlike [`all_files_allowed`].
/// `None` where the platform has no such folder or external storage is
/// unavailable.
pub fn external_files_dir() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    return request_external_files_dir();
    #[cfg(not(target_os = "android"))]
    None
}

#[cfg(any(target_os = "android", test))]
fn request_external_files_dir() -> Option<PathBuf> {
    let path = request("external_files_dir", "", "").ok()?;
    if path.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(path))
}

/// Whether the user lets the application reach every file on shared
/// storage by path, with `std::fs`: `false` on Android until the user allows
/// it, `true` everywhere else, where there is nothing to ask.
pub fn all_files_allowed() -> bool {
    #[cfg(target_os = "android")]
    return request("all_files_allowed", "", "").is_ok_and(|answer| answer == "yes");
    #[cfg(not(target_os = "android"))]
    true
}

/// The engine that asked last, to wake when the user has answered.
static ASKED: Mutex<Option<crate::wake::Waker>> = Mutex::new(None);

/// Let the user allow reaching every file on shared storage (Android, whose
/// target needs `android = { all_files_access = true }`); nothing elsewhere.
/// Android 11 and later open the application's page in the system's
/// settings, and earlier versions show the storage permissions. Ask from a
/// command: when the user comes back the engine's `wake` runs, whatever the
/// answer, and reads [`all_files_allowed`] again. `platform_failed` when the
/// target does not declare it or the system has no such page.
pub fn ask_all_files() -> Result<(), CommandError> {
    *ASKED.lock().unwrap_or_else(|e| e.into_inner()) = crate::wake::waker();
    #[cfg(target_os = "android")]
    return request("all_files_ask", "", "").map(|_| ());
    #[cfg(not(target_os = "android"))]
    Ok(())
}

/// The user came back from what [`ask_all_files`] showed: what the host calls.
pub fn all_files_answered() {
    let asked = ASKED.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(waker) = asked {
        waker.wake();
    }
}

/// Make the application what opens the files `[[app.opens]]` declares, as
/// far as the system lets an application do so. macOS and Linux change it at
/// once, and Windows, which leaves the choice to the user, opens the
/// application's page in Settings. On Android and iOS the user chooses when
/// opening a file, so the answer is `platform_unavailable`.
pub fn make_default_opener() -> Result<(), CommandError> {
    request("make_default_opener", "", "").map(|_| ())
}

/// Recursively import a user-selected Android document tree into a local
/// directory. Returns the new root, named after the selected folder.
/// Existing local files are never overwritten; colliding names are numbered.
pub fn import_folder(uri: &str, destination: impl AsRef<Path>) -> Result<PathBuf, CommandError> {
    request("import_folder", uri, path_text(destination.as_ref())?).map(PathBuf::from)
}

/// Export a local file or directory into a user-selected Android document
/// tree. Returns the created document URI; colliding names are numbered.
/// The source is retained, and the selected tree must have write permission.
pub fn export_path(source: impl AsRef<Path>, tree_uri: &str) -> Result<String, CommandError> {
    request("export_path", path_text(source.as_ref())?, tree_uri)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wake::{Waker, enter};
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn the_answer_wakes_the_engine_that_asked_once() {
        let woken = Arc::new(AtomicUsize::new(0));
        let count = woken.clone();
        let waker = Waker::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            true
        });
        {
            let _running = enter(&waker);
            ask_all_files().unwrap();
        }
        all_files_answered();
        waker.taken();
        all_files_answered();
        assert_eq!(woken.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn base64_roundtrips_arbitrary_bytes() {
        for sample in [
            b"".as_slice(),
            b"a",
            b"ab",
            b"abc",
            b"abcd",
            b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR",
        ] {
            let encoded = encode_base64(sample);
            let decoded = decode_base64(&encoded).unwrap();
            assert_eq!(decoded, sample);
        }
        assert!(decode_base64("abc").is_err());
        assert!(decode_base64("****").is_err());
    }

    static SERVICES_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn loopback_http_url_validation() {
        for valid in [
            "http://127.0.0.1:8787/",
            "http://localhost:8787/path?a=1",
            "http://LOCALHOST:8787/path#frag",
            "http://[::1]:8787",
            "http://[::1]:8787/ui?k=v#top",
            "http://[::1]",
            "http://127.0.0.1",
            "http://127.0.0.1?a=1",
            "http://127.0.0.1#frag",
            "http://127.0.0.1:1",
            "http://127.0.0.1:65535",
            "http://localhost",
        ] {
            assert!(is_loopback_http_url(valid), "expected valid: {valid}");
        }

        for invalid in [
            "",
            "http://",
            "http://192.168.1.1:8787",
            "http://example.com",
            "http://localhost.evil.com",
            "http://127.0.0.1.evil.com",
            "http://[::1]evil.com",
            "http://127.0.0.1@evil.com",
            "http://user@127.0.0.1:8787",
            "http://127.0.0.1:",
            "http://127.0.0.1:0",
            "http://127.0.0.1:65536",
            "http://127.0.0.1:99999",
            "http://127.0.0.1:+8787",
            "http://127.0.0.1:-8787",
            "http://127.0.0.1:87a",
            "http://[::1]:0",
            "http://[::1]:99999",
            "https://127.0.0.1",
            "https://127.0.0.1:8787/",
            "HTTP://127.0.0.1:8787/",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "http://127.0.0.1:8787/foo bar",
            "http://127.0.0.1:8787/foo\\bar",
            "http://127.0.0.1:8787/\n",
        ] {
            assert!(
                !is_loopback_http_url(invalid),
                "expected invalid: {invalid}"
            );
            let err = open_local_http(invalid).unwrap_err();
            assert_eq!(
                err.code, "invalid_url",
                "expected invalid_url for {invalid}"
            );
        }
    }

    #[test]
    fn local_http_uses_platform_services() {
        let _guard = SERVICES_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct Mock {
            can_reply: Mutex<String>,
            opened: Mutex<Option<String>>,
        }
        impl Services for Mock {
            fn request(
                &self,
                operation: &str,
                first: &str,
                _second: &str,
            ) -> Result<String, CommandError> {
                match operation {
                    "can_open_local_http" => Ok(self.can_reply.lock().unwrap().clone()),
                    "open_local_http" => {
                        *self.opened.lock().unwrap() = Some(first.to_string());
                        Ok(String::new())
                    }
                    _ => Err(CommandError::new("platform_unavailable", "unsupported")),
                }
            }
        }
        struct Forward(Arc<Mock>);
        impl Services for Forward {
            fn request(&self, op: &str, first: &str, second: &str) -> Result<String, CommandError> {
                self.0.request(op, first, second)
            }
        }
        let mock = Arc::new(Mock {
            can_reply: Mutex::new("yes".into()),
            opened: Mutex::new(None),
        });
        install(Forward(Arc::clone(&mock)));

        assert!(can_open_local_http("http://127.0.0.1:8787/"));
        assert!(!can_open_local_http("http://example.com"));
        *mock.can_reply.lock().unwrap() = String::new();
        assert!(can_open_local_http("http://localhost:8787/"));
        *mock.can_reply.lock().unwrap() = "no".into();
        assert!(!can_open_local_http("http://[::1]:8787"));

        open_local_http("http://127.0.0.1:8787/ui").unwrap();
        assert_eq!(
            mock.opened.lock().unwrap().as_deref(),
            Some("http://127.0.0.1:8787/ui")
        );
    }

    #[test]
    fn bitmap_clipboard_fonts_and_reveal_use_platform_services() {
        let _guard = SERVICES_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct Mock {
            copied: Mutex<Option<String>>,
            clipboard_reply: Mutex<String>,
            fonts_reply: Mutex<String>,
            revealed: Mutex<Option<String>>,
        }
        impl Services for Mock {
            fn request(
                &self,
                operation: &str,
                first: &str,
                _second: &str,
            ) -> Result<String, CommandError> {
                match operation {
                    "copy_image" => {
                        *self.copied.lock().unwrap() = Some(first.to_string());
                        Ok(String::new())
                    }
                    "has_clipboard_image" => {
                        let has = !self.clipboard_reply.lock().unwrap().trim().is_empty();
                        Ok(if has { "1" } else { "0" }.to_string())
                    }
                    "read_clipboard_image" => Ok(self.clipboard_reply.lock().unwrap().clone()),
                    "system_fonts" => Ok(self.fonts_reply.lock().unwrap().clone()),
                    "reveal_path" => {
                        *self.revealed.lock().unwrap() = Some(first.to_string());
                        Ok(String::new())
                    }
                    _ => Err(CommandError::new("platform_unavailable", "unsupported")),
                }
            }
        }
        let png = b"\x89PNG\r\n\x1a\n\x01\x02\x03";
        let mock = Arc::new(Mock {
            copied: Mutex::new(None),
            clipboard_reply: Mutex::new(String::new()),
            fonts_reply: Mutex::new(
                serde_json::to_string(&vec![
                    SystemFont {
                        family: "Zed Mono".into(),
                        path: Some("/fonts/Zed.ttf".into()),
                    },
                    SystemFont {
                        family: "Arial".into(),
                        path: None,
                    },
                    SystemFont {
                        family: "Arial".into(),
                        path: Some("/fonts/Arial.ttf".into()),
                    },
                    SystemFont {
                        family: "  ".into(),
                        path: None,
                    },
                ])
                .unwrap(),
            ),
            revealed: Mutex::new(None),
        });
        struct Forward(Arc<Mock>);
        impl Services for Forward {
            fn request(&self, op: &str, first: &str, second: &str) -> Result<String, CommandError> {
                self.0.request(op, first, second)
            }
        }
        install(Forward(Arc::clone(&mock)));

        assert!(copy_image(&[]).is_err());
        copy_image(png).unwrap();
        assert_eq!(
            mock.copied.lock().unwrap().as_deref(),
            Some(encode_base64(png).as_str())
        );

        assert!(!has_clipboard_image().unwrap());
        assert_eq!(read_clipboard_image().unwrap(), None);
        *mock.clipboard_reply.lock().unwrap() = encode_base64(png);
        assert!(has_clipboard_image().unwrap());
        assert_eq!(
            read_clipboard_image().unwrap().as_deref(),
            Some(png.as_slice())
        );

        let fonts = system_fonts().unwrap();
        assert_eq!(
            fonts,
            vec![
                SystemFont {
                    family: "Arial".into(),
                    path: Some("/fonts/Arial.ttf".into()),
                },
                SystemFont {
                    family: "Zed Mono".into(),
                    path: Some("/fonts/Zed.ttf".into()),
                },
            ]
        );

        reveal_in_file_manager("/tmp/example.txt").unwrap();
        assert_eq!(
            mock.revealed.lock().unwrap().as_deref(),
            Some("/tmp/example.txt")
        );
    }

    #[test]
    fn external_files_dir_uses_platform_services() {
        let _guard = SERVICES_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        struct Mock {
            reply: Mutex<Result<String, CommandError>>,
        }
        impl Services for Mock {
            fn request(
                &self,
                operation: &str,
                _first: &str,
                _second: &str,
            ) -> Result<String, CommandError> {
                match operation {
                    "external_files_dir" => self.reply.lock().unwrap().clone(),
                    _ => Err(CommandError::new("platform_unavailable", "unsupported")),
                }
            }
        }
        struct Forward(Arc<Mock>);
        impl Services for Forward {
            fn request(&self, op: &str, first: &str, second: &str) -> Result<String, CommandError> {
                self.0.request(op, first, second)
            }
        }
        let expected = "/storage/emulated/0/Android/data/com.example.app/files";
        let mock = Arc::new(Mock {
            reply: Mutex::new(Ok(expected.into())),
        });
        install(Forward(Arc::clone(&mock)));

        assert_eq!(request_external_files_dir(), Some(PathBuf::from(expected)));

        *mock.reply.lock().unwrap() = Ok(String::new());
        assert_eq!(request_external_files_dir(), None);

        *mock.reply.lock().unwrap() = Ok("   ".into());
        assert_eq!(request_external_files_dir(), None);

        *mock.reply.lock().unwrap() = Err(CommandError::new("platform_failed", "unmounted"));
        assert_eq!(request_external_files_dir(), None);

        #[cfg(not(target_os = "android"))]
        assert_eq!(external_files_dir(), None);
    }

    fn minimal_ttf_with_names(records: &[(u16, u16, u16, &str)]) -> Vec<u8> {
        let mut string_storage = Vec::new();
        let mut encoded_records = Vec::new();
        for &(platform_id, encoding_id, language_id, text) in records {
            let offset = string_storage.len() as u16;
            let bytes: Vec<u8> = if platform_id == 3 || platform_id == 0 {
                text.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
            } else {
                text.as_bytes().to_vec()
            };
            let length = bytes.len() as u16;
            string_storage.extend_from_slice(&bytes);
            encoded_records.push((platform_id, encoding_id, language_id, length, offset));
        }
        // Build `name` table: format(2), count(2), stringOffset(2), records(12*N), strings
        let mut name_table = Vec::new();
        let count = records.len() as u16;
        let string_offset = 6 + count * 12;
        name_table.extend_from_slice(&0u16.to_be_bytes());
        name_table.extend_from_slice(&count.to_be_bytes());
        name_table.extend_from_slice(&string_offset.to_be_bytes());
        for (idx, &(platform_id, encoding_id, language_id, length, offset)) in
            encoded_records.iter().enumerate()
        {
            let name_id = if idx == 0 && records.len() > 1 {
                ttf_parser::name_id::FAMILY
            } else {
                ttf_parser::name_id::TYPOGRAPHIC_FAMILY
            };
            name_table.extend_from_slice(&platform_id.to_be_bytes());
            name_table.extend_from_slice(&encoding_id.to_be_bytes());
            name_table.extend_from_slice(&language_id.to_be_bytes());
            name_table.extend_from_slice(&name_id.to_be_bytes());
            name_table.extend_from_slice(&length.to_be_bytes());
            name_table.extend_from_slice(&offset.to_be_bytes());
        }
        name_table.extend_from_slice(&string_storage);

        // Minimal valid sfnt with just a `name` table (ttf-parser parses name table lazily).
        let mut font = Vec::new();
        font.extend_from_slice(&0x00010000u32.to_be_bytes()); // sfntVersion
        font.extend_from_slice(&1u16.to_be_bytes()); // numTables
        font.extend_from_slice(&16u16.to_be_bytes()); // searchRange
        font.extend_from_slice(&0u16.to_be_bytes()); // entrySelector
        font.extend_from_slice(&0u16.to_be_bytes()); // rangeShift
        // Table record for `name`
        let table_offset = 12u32 + 16u32;
        font.extend_from_slice(b"name");
        font.extend_from_slice(&0u32.to_be_bytes()); // checksum
        font.extend_from_slice(&table_offset.to_be_bytes());
        font.extend_from_slice(&(name_table.len() as u32).to_be_bytes());
        font.extend_from_slice(&name_table);
        font
    }

    #[test]
    fn font_families_from_bytes_prefers_typographic_family_and_handles_invalid() {
        assert!(font_families_from_bytes(b"").is_empty());
        assert!(font_families_from_bytes(b"not a font").is_empty());

        let ttf = minimal_ttf_with_names(&[
            (3, 1, 0x0409, "Legacy Family Bold"),
            (3, 1, 0x0409, "Preferred Family"),
        ]);
        assert_eq!(
            font_families_from_bytes(&ttf),
            vec!["Preferred Family".to_string()]
        );
    }

    #[test]
    fn register_font_validates_path_and_calls_platform_service() {
        let _guard = SERVICES_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let missing = std::env::temp_dir().join("bern_missing_font_does_not_exist.ttf");
        assert_eq!(register_font(&missing).unwrap_err().code, "invalid_path");

        let temp = std::env::temp_dir().join(format!(
            "bern_register_font_test_{}.ttf",
            std::process::id()
        ));
        let ttf = minimal_ttf_with_names(&[(3, 1, 0x0409, "Custom Test Font")]);
        std::fs::write(&temp, &ttf).unwrap();
        assert_eq!(
            font_families_from_file(&temp).unwrap(),
            vec!["Custom Test Font".to_string()]
        );

        struct Mock {
            received: Mutex<Option<String>>,
            reply: Mutex<String>,
        }
        impl Services for Mock {
            fn request(
                &self,
                operation: &str,
                first: &str,
                _second: &str,
            ) -> Result<String, CommandError> {
                match operation {
                    "register_font" => {
                        *self.received.lock().unwrap() = Some(first.to_string());
                        Ok(self.reply.lock().unwrap().clone())
                    }
                    _ => Err(CommandError::new("platform_unavailable", "unsupported")),
                }
            }
        }
        struct Forward(Arc<Mock>);
        impl Services for Forward {
            fn request(&self, op: &str, first: &str, second: &str) -> Result<String, CommandError> {
                self.0.request(op, first, second)
            }
        }
        let mock = Arc::new(Mock {
            received: Mutex::new(None),
            reply: Mutex::new(
                r#"["Custom Test Font","custom test font","  ","Alt Family"]"#.into(),
            ),
        });
        install(Forward(Arc::clone(&mock)));

        let families = register_font(&temp).unwrap();
        assert_eq!(
            families,
            vec!["Custom Test Font".to_string(), "Alt Family".to_string()]
        );
        assert!(mock.received.lock().unwrap().is_some());

        *mock.reply.lock().unwrap() = String::new();
        assert_eq!(
            register_font(&temp).unwrap(),
            vec!["Custom Test Font".to_string()]
        );

        let _ = std::fs::remove_file(&temp);
    }

    #[test]
    fn unregister_font_normalizes_existing_and_removed_paths() {
        let _guard = SERVICES_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(unregister_font("").unwrap_err().code, "invalid_path");

        let temp = std::env::temp_dir().join(format!(
            "bern_unregister_font_test_{}.ttf",
            std::process::id()
        ));
        let ttf = minimal_ttf_with_names(&[(3, 1, 0x0409, "Temp Font")]);
        std::fs::write(&temp, &ttf).unwrap();

        struct Mock {
            unregistered: Mutex<Vec<String>>,
        }
        impl Services for Mock {
            fn request(
                &self,
                operation: &str,
                first: &str,
                _second: &str,
            ) -> Result<String, CommandError> {
                match operation {
                    "unregister_font" => {
                        self.unregistered.lock().unwrap().push(first.to_string());
                        Ok(String::new())
                    }
                    _ => Err(CommandError::new("platform_unavailable", "unsupported")),
                }
            }
        }
        struct Forward(Arc<Mock>);
        impl Services for Forward {
            fn request(&self, op: &str, first: &str, second: &str) -> Result<String, CommandError> {
                self.0.request(op, first, second)
            }
        }
        let mock = Arc::new(Mock {
            unregistered: Mutex::new(Vec::new()),
        });
        install(Forward(Arc::clone(&mock)));

        // Unregister while the file still exists.
        unregister_font(&temp).unwrap();
        // Remove the file, then verify unregister_font still accepts and normalizes the same path.
        std::fs::remove_file(&temp).unwrap();
        unregister_font(&temp).unwrap();

        let calls = mock.unregistered.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0], calls[1]);
        assert!(calls[0].ends_with(temp.file_name().unwrap().to_str().unwrap()));
    }
}
