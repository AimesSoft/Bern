//! In-process minimal Wayland `wl_shm` compositor bridge for embedding
//! GTK3 + WebKit2GTK inside GPUI on pure Wayland without popping out an
//! external top-level window.
//!
//! Uses only `std` + `libc` (Unix domain sockets, `SCM_RIGHTS` fd passing,
//! `mmap`, `poll`). Clients connect to a private socket under
//! `$XDG_RUNTIME_DIR` (falling back to `/tmp`), render software `wl_shm`
//! buffers (`ARGB8888` / `XRGB8888`), and receive `xdg_toplevel` configure
//! events plus forwarded pointer, scroll, and keyboard input from GPUI.

use gpui::{Keystroke, Modifiers, MouseButton, RenderImage};
use std::collections::{HashMap, VecDeque};
use std::ffi::CString;
use std::os::fd::RawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

// Wayland SHM pixel formats.
pub(crate) const WL_SHM_FORMAT_ARGB8888: u32 = 0;
pub(crate) const WL_SHM_FORMAT_XRGB8888: u32 = 1;

// Wayland seat capabilities.
const WL_SEAT_CAPABILITY_POINTER: u32 = 1;
const WL_SEAT_CAPABILITY_KEYBOARD: u32 = 2;

// Wayland pointer/keyboard constants.
const WL_POINTER_BUTTON_STATE_RELEASED: u32 = 0;
const WL_POINTER_BUTTON_STATE_PRESSED: u32 = 1;
const WL_POINTER_AXIS_VERTICAL_SCROLL: u32 = 0;
const WL_POINTER_AXIS_HORIZONTAL_SCROLL: u32 = 1;
const WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1: u32 = 1;
const WL_KEYBOARD_KEY_STATE_RELEASED: u32 = 0;
const WL_KEYBOARD_KEY_STATE_PRESSED: u32 = 1;

// Linux evdev mouse buttons.
const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const BTN_MIDDLE: u32 = 0x112;

// xdg_toplevel states.
const XDG_TOPLEVEL_STATE_ACTIVATED: u32 = 4;

// Global registry names.
const GLOBAL_COMPOSITOR: u32 = 1;
const GLOBAL_SHM: u32 = 2;
const GLOBAL_OUTPUT: u32 = 3;
const GLOBAL_SEAT: u32 = 4;
const GLOBAL_XDG_WM_BASE: u32 = 5;

const MINIMAL_US_XKB_KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes "evdev" {
    minimum = 8;
    maximum = 255;
    <ESC>  = 9;
    <AE01> = 10; <AE02> = 11; <AE03> = 12; <AE04> = 13; <AE05> = 14;
    <AE06> = 15; <AE07> = 16; <AE08> = 17; <AE09> = 18; <AE10> = 19;
    <AE11> = 20; <AE12> = 21; <BKSP> = 22; <TAB>  = 23;
    <AD01> = 24; <AD02> = 25; <AD03> = 26; <AD04> = 27; <AD05> = 28;
    <AD06> = 29; <AD07> = 30; <AD08> = 31; <AD09> = 32; <AD10> = 33;
    <AD11> = 34; <AD12> = 35; <RTRN> = 36; <LCTL> = 37;
    <AC01> = 38; <AC02> = 39; <AC03> = 40; <AC04> = 41; <AC05> = 42;
    <AC06> = 43; <AC07> = 44; <AC08> = 45; <AC09> = 46; <AC10> = 47;
    <AC11> = 48; <TLDE> = 49; <LFSH> = 50; <BKSL> = 51;
    <AB01> = 52; <AB02> = 53; <AB03> = 54; <AB04> = 55; <AB05> = 56;
    <AB06> = 57; <AB07> = 58; <AB08> = 59; <AB09> = 60; <AB10> = 61;
    <RTSH> = 62; <LALT> = 64; <SPCE> = 65; <CAPS> = 66;
    <FK01> = 67; <FK02> = 68; <FK03> = 69; <FK04> = 70; <FK05> = 71;
    <FK06> = 72; <FK07> = 73; <FK08> = 74; <FK09> = 75; <FK10> = 76;
    <FK11> = 95; <FK12> = 96;
    <HOME> = 110; <UP> = 111; <PGUP> = 112; <LEFT> = 113; <RGHT> = 114;
    <END> = 115; <DOWN> = 116; <PGDN> = 117; <INS> = 118; <DELE> = 119;
    <LWIN> = 133;
};
xkb_types "basic" {
    virtual_modifiers NumLock;
    type "ONE_LEVEL" {
        modifiers = none;
        level_name[Level1] = "Any";
    };
    type "TWO_LEVEL" {
        modifiers = Shift;
        map[Shift] = Level2;
        level_name[Level1] = "Base";
        level_name[Level2] = "Shift";
    };
    type "ALPHABETIC" {
        modifiers = Shift + Lock;
        map[Shift] = Level2;
        map[Lock] = Level2;
        level_name[Level1] = "Base";
        level_name[Level2] = "Caps";
    };
};
xkb_compatibility "basic" {
    interpret Any { action = NoAction(); };
    interpret Shift_L { action = SetMods(modifiers=Shift); };
    interpret Shift_R { action = SetMods(modifiers=Shift); };
    interpret Control_L { action = SetMods(modifiers=Control); };
    interpret Alt_L { action = SetMods(modifiers=Mod1); };
    interpret Super_L { action = SetMods(modifiers=Mod4); };
    interpret Caps_Lock { action = LockMods(modifiers=Lock); };
};
xkb_symbols "us" {
    name[group1] = "English (US)";
    key <ESC>  { [ Escape ] };
    key <AE01> { [ 1, exclam ] };
    key <AE02> { [ 2, at ] };
    key <AE03> { [ 3, numbersign ] };
    key <AE04> { [ 4, dollar ] };
    key <AE05> { [ 5, percent ] };
    key <AE06> { [ 6, asciicircum ] };
    key <AE07> { [ 7, ampersand ] };
    key <AE08> { [ 8, asterisk ] };
    key <AE09> { [ 9, parenleft ] };
    key <AE10> { [ 0, parenright ] };
    key <AE11> { [ minus, underscore ] };
    key <AE12> { [ equal, plus ] };
    key <BKSP> { [ BackSpace ] };
    key <TAB>  { [ Tab, ISO_Left_Tab ] };
    key <AD01> { [ q, Q ] };
    key <AD02> { [ w, W ] };
    key <AD03> { [ e, E ] };
    key <AD04> { [ r, R ] };
    key <AD05> { [ t, T ] };
    key <AD06> { [ y, Y ] };
    key <AD07> { [ u, U ] };
    key <AD08> { [ i, I ] };
    key <AD09> { [ o, O ] };
    key <AD10> { [ p, P ] };
    key <AD11> { [ bracketleft, braceleft ] };
    key <AD12> { [ bracketright, braceright ] };
    key <RTRN> { [ Return ] };
    key <LCTL> { [ Control_L ] };
    key <AC01> { [ a, A ] };
    key <AC02> { [ s, S ] };
    key <AC03> { [ d, D ] };
    key <AC04> { [ f, F ] };
    key <AC05> { [ g, G ] };
    key <AC06> { [ h, H ] };
    key <AC07> { [ j, J ] };
    key <AC08> { [ k, K ] };
    key <AC09> { [ l, L ] };
    key <AC10> { [ semicolon, colon ] };
    key <AC11> { [ apostrophe, quotedbl ] };
    key <TLDE> { [ grave, asciitilde ] };
    key <LFSH> { [ Shift_L ] };
    key <BKSL> { [ backslash, bar ] };
    key <AB01> { [ z, Z ] };
    key <AB02> { [ x, X ] };
    key <AB03> { [ c, C ] };
    key <AB04> { [ v, V ] };
    key <AB05> { [ b, B ] };
    key <AB06> { [ n, N ] };
    key <AB07> { [ m, M ] };
    key <AB08> { [ comma, less ] };
    key <AB09> { [ period, greater ] };
    key <AB10> { [ slash, question ] };
    key <RTSH> { [ Shift_R ] };
    key <LALT> { [ Alt_L ] };
    key <SPCE> { [ space ] };
    key <CAPS> { [ Caps_Lock ] };
    key <FK01> { [ F1 ] }; key <FK02> { [ F2 ] }; key <FK03> { [ F3 ] }; key <FK04> { [ F4 ] };
    key <FK05> { [ F5 ] }; key <FK06> { [ F6 ] }; key <FK07> { [ F7 ] }; key <FK08> { [ F8 ] };
    key <FK09> { [ F9 ] }; key <FK10> { [ F10 ] }; key <FK11> { [ F11 ] }; key <FK12> { [ F12 ] };
    key <HOME> { [ Home ] }; key <UP> { [ Up ] }; key <PGUP> { [ Prior ] };
    key <LEFT> { [ Left ] }; key <RGHT> { [ Right ] }; key <END> { [ End ] };
    key <DOWN> { [ Down ] }; key <PGDN> { [ Next ] }; key <INS> { [ Insert ] };
    key <DELE> { [ Delete ] };
    key <LWIN> { [ Super_L ] };
    modifier_map Shift { <LFSH>, <RTSH> };
    modifier_map Control { <LCTL> };
    modifier_map Mod1 { <LALT> };
    modifier_map Mod4 { <LWIN> };
    modifier_map Lock { <CAPS> };
};
};
"#;

// ---------------------------------------------------------------------------
// Wayland wire codec (8-byte header + 4-byte aligned args)
// ---------------------------------------------------------------------------

#[derive(Default)]
pub(crate) struct WireEncoder {
    buf: Vec<u8>,
}

impl WireEncoder {
    pub(crate) fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub(crate) fn start(&mut self, obj_id: u32, opcode: u16) -> usize {
        let pos = self.buf.len();
        self.buf.extend_from_slice(&obj_id.to_ne_bytes());
        let word = u32::from(opcode);
        self.buf.extend_from_slice(&word.to_ne_bytes());
        pos
    }

    pub(crate) fn finish(&mut self, start: usize) {
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
        let total = (self.buf.len() - start) as u16;
        let opcode = u16::from_ne_bytes([self.buf[start + 4], self.buf[start + 5]]);
        let header_word = (u32::from(total) << 16) | u32::from(opcode);
        self.buf[start + 4..start + 8].copy_from_slice(&header_word.to_ne_bytes());
    }

    pub(crate) fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_ne_bytes());
    }

    pub(crate) fn i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_ne_bytes());
    }

    pub(crate) fn fixed(&mut self, v: f64) {
        let raw = (v * 256.0)
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        self.i32(raw);
    }

    pub(crate) fn string(&mut self, s: &str) {
        let bytes = s.as_bytes();
        let len = (bytes.len() + 1) as u32;
        self.u32(len);
        self.buf.extend_from_slice(bytes);
        self.buf.push(0);
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
    }

    pub(crate) fn array(&mut self, data: &[u8]) {
        self.u32(data.len() as u32);
        self.buf.extend_from_slice(data);
        while !self.buf.len().is_multiple_of(4) {
            self.buf.push(0);
        }
    }

    #[cfg(test)]
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        &self.buf
    }
}

pub(crate) struct WireDecoder<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> WireDecoder<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub(crate) fn u32(&mut self) -> Option<u32> {
        let end = self.pos.checked_add(4)?;
        if end > self.buf.len() {
            return None;
        }
        let v = u32::from_ne_bytes([
            self.buf[self.pos],
            self.buf[self.pos + 1],
            self.buf[self.pos + 2],
            self.buf[self.pos + 3],
        ]);
        self.pos = end;
        Some(v)
    }

    pub(crate) fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }

    pub(crate) fn string(&mut self) -> Option<String> {
        let len = self.u32()? as usize;
        if len == 0 {
            return Some(String::new());
        }
        let padded = (len + 3) & !3;
        let end = self.pos.checked_add(padded)?;
        if end > self.buf.len() {
            return None;
        }
        let slice = &self.buf[self.pos..self.pos + len];
        let trimmed = slice.strip_suffix(&[0]).unwrap_or(slice);
        self.pos = end;
        Some(String::from_utf8_lossy(trimmed).into_owned())
    }
}

pub(crate) fn decode_header(buf: &[u8]) -> Option<(u32, u16, u16)> {
    if buf.len() < 8 {
        return None;
    }
    let obj_id = u32::from_ne_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let word = u32::from_ne_bytes([buf[4], buf[5], buf[6], buf[7]]);
    let opcode = (word & 0xFFFF) as u16;
    let size = (word >> 16) as u16;
    if (size as usize) < 8 || !(size as usize).is_multiple_of(4) {
        return None;
    }
    Some((obj_id, opcode, size))
}

/// Convert a `wl_shm` pixel buffer slice (`ARGB8888` or `XRGB8888`, little-endian
/// `[B, G, R, A/X]`) with row `offset` and `stride` into tightly packed BGRA8
/// pixels ready for `gpui::RenderImage` (`bgra_render_image`).
pub(crate) fn convert_shm_to_bgra(
    src: &[u8],
    offset: usize,
    width: usize,
    height: usize,
    stride: usize,
    format: u32,
) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    if format != WL_SHM_FORMAT_ARGB8888 && format != WL_SHM_FORMAT_XRGB8888 {
        return None;
    }
    let row_bytes = width.checked_mul(4)?;
    if stride < row_bytes {
        return None;
    }
    let required = offset
        .checked_add((height - 1).checked_mul(stride)?)?
        .checked_add(row_bytes)?;
    if required > src.len() {
        return None;
    }
    let mut out = vec![0u8; row_bytes.checked_mul(height)?];
    for y in 0..height {
        let s_off = offset + y * stride;
        let d_off = y * row_bytes;
        let dst_row = &mut out[d_off..d_off + row_bytes];
        dst_row.copy_from_slice(&src[s_off..s_off + row_bytes]);
        if format == WL_SHM_FORMAT_XRGB8888 {
            for px in dst_row.as_chunks_mut::<4>().0 {
                px[3] = 0xFF;
            }
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// Shared mmap wrapper for wl_shm_pool / wl_buffer
// ---------------------------------------------------------------------------

struct ShmMapping {
    fd: RawFd,
    ptr: *mut libc::c_void,
    len: usize,
}

unsafe impl Send for ShmMapping {}

fn fd_file_len(fd: RawFd) -> Option<usize> {
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &raw mut st) } != 0 || st.st_size < 0 {
        return None;
    }
    usize::try_from(st.st_size).ok()
}

impl ShmMapping {
    fn new(fd: RawFd, size: usize) -> Option<Self> {
        let actual = fd_file_len(fd).unwrap_or(0);
        if size == 0 || size > actual {
            unsafe { libc::close(fd) };
            return None;
        }
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            unsafe { libc::close(fd) };
            return None;
        }
        Some(Self { fd, ptr, len: size })
    }

    fn resize(&mut self, new_size: usize) {
        if new_size == 0 || new_size == self.len {
            return;
        }
        let actual = fd_file_len(self.fd).unwrap_or(0);
        if new_size > actual {
            return;
        }
        let next = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                new_size,
                libc::PROT_READ,
                libc::MAP_SHARED,
                self.fd,
                0,
            )
        };
        if next != libc::MAP_FAILED {
            if !self.ptr.is_null() && self.ptr != libc::MAP_FAILED {
                unsafe { libc::munmap(self.ptr, self.len) };
            }
            self.ptr = next;
            self.len = new_size;
        }
    }

    fn as_slice(&self) -> &[u8] {
        if self.ptr.is_null() || self.ptr == libc::MAP_FAILED || self.len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr.cast::<u8>(), self.len) }
        }
    }
}

impl Drop for ShmMapping {
    fn drop(&mut self) {
        if !self.ptr.is_null() && self.ptr != libc::MAP_FAILED && self.len > 0 {
            unsafe { libc::munmap(self.ptr, self.len) };
        }
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}

// ---------------------------------------------------------------------------
// Bridge commands & page handles
// ---------------------------------------------------------------------------

struct PageSlot {
    window_id: String,
    width: i32,
    height: i32,
    frame: Arc<Mutex<Option<Arc<RenderImage>>>>,
}

enum BridgeCmd {
    Register {
        key: String,
        window_id: String,
        width: i32,
        height: i32,
        frame: Arc<Mutex<Option<Arc<RenderImage>>>>,
    },
    Unregister {
        key: String,
    },
    Resize {
        key: String,
        width: i32,
        height: i32,
    },
    PointerEnter {
        key: String,
        x: f64,
        y: f64,
    },
    PointerLeave {
        key: String,
    },
    PointerMotion {
        key: String,
        x: f64,
        y: f64,
    },
    PointerButton {
        key: String,
        button: u32,
        pressed: bool,
        x: f64,
        y: f64,
    },
    PointerAxis {
        key: String,
        dx: f64,
        dy: f64,
    },
    KeyboardEnter {
        key: String,
    },
    KeyboardLeave {
        key: String,
    },
    KeyboardKey {
        key: String,
        keycode: u32,
        pressed: bool,
        mods_depressed: u32,
    },
    Shutdown,
}

pub(crate) struct WaylandBridge {
    socket_path: PathBuf,
    display_arg: String,
    wake_write_fd: RawFd,
    cmds: Arc<Mutex<VecDeque<BridgeCmd>>>,
}

impl WaylandBridge {
    /// Return the process-wide Wayland `wl_shm` bridge used by GTK3 + WebKit2GTK.
    pub(crate) fn shared() -> Option<&'static Self> {
        static BRIDGE: OnceLock<Option<WaylandBridge>> = OnceLock::new();
        BRIDGE.get_or_init(|| Self::start(1)).as_ref()
    }

    pub(crate) fn display_arg(&self) -> &str {
        &self.display_arg
    }

    fn start(output_scale: i32) -> Option<Self> {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let sock_name = format!("bern-web-{pid}-{seq}.sock");
        let (socket_path, display_arg) =
            match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
                Some(runtime_dir) => (PathBuf::from(runtime_dir).join(&sock_name), sock_name),
                None => {
                    let path = PathBuf::from("/tmp").join(&sock_name);
                    let arg = path.to_string_lossy().into_owned();
                    (path, arg)
                }
            };

        let _ = std::fs::remove_file(&socket_path);
        let listen_fd = create_unix_listener(&socket_path)?;

        let mut pipe_fds = [-1 as RawFd; 2];
        if unsafe { libc::pipe(pipe_fds.as_mut_ptr()) } != 0 {
            unsafe { libc::close(listen_fd) };
            let _ = std::fs::remove_file(&socket_path);
            return None;
        }
        set_nonblock_cloexec(pipe_fds[0]);
        set_nonblock_cloexec(pipe_fds[1]);
        let wake_read_fd = pipe_fds[0];
        let wake_write_fd = pipe_fds[1];

        let cmds = Arc::new(Mutex::new(VecDeque::new()));
        let cmds_thread = Arc::clone(&cmds);
        let path_for_thread = socket_path.clone();

        let _ = std::thread::Builder::new()
            .name("bern-wayland-web".into())
            .spawn(move || {
                run_server(listen_fd, wake_read_fd, cmds_thread, output_scale.max(1));
                unsafe {
                    libc::close(listen_fd);
                    libc::close(wake_read_fd);
                }
                let _ = std::fs::remove_file(&path_for_thread);
            });

        Some(Self {
            socket_path,
            display_arg,
            wake_write_fd,
            cmds,
        })
    }

    fn send(&self, cmd: BridgeCmd) {
        if let Ok(mut q) = self.cmds.lock() {
            q.push_back(cmd);
        }
        let byte = [1u8; 1];
        unsafe {
            let _ = libc::write(self.wake_write_fd, byte.as_ptr().cast(), 1);
        }
    }

    pub(crate) fn register_page(
        &self,
        key: &str,
        window_id: &str,
        width: i32,
        height: i32,
    ) -> Arc<Mutex<Option<Arc<RenderImage>>>> {
        let frame = Arc::new(Mutex::new(None));
        self.send(BridgeCmd::Register {
            key: key.to_string(),
            window_id: window_id.to_string(),
            width: width.max(1),
            height: height.max(1),
            frame: Arc::clone(&frame),
        });
        frame
    }

    pub(crate) fn unregister_page(&self, key: &str) {
        self.send(BridgeCmd::Unregister {
            key: key.to_string(),
        });
    }

    pub(crate) fn resize(&self, key: &str, width: i32, height: i32) {
        self.send(BridgeCmd::Resize {
            key: key.to_string(),
            width: width.max(1),
            height: height.max(1),
        });
    }

    pub(crate) fn pointer_enter(&self, key: &str, x: f64, y: f64) {
        self.send(BridgeCmd::PointerEnter {
            key: key.to_string(),
            x,
            y,
        });
    }

    pub(crate) fn pointer_leave(&self, key: &str) {
        self.send(BridgeCmd::PointerLeave {
            key: key.to_string(),
        });
    }

    pub(crate) fn pointer_motion(&self, key: &str, x: f64, y: f64) {
        self.send(BridgeCmd::PointerMotion {
            key: key.to_string(),
            x,
            y,
        });
    }

    pub(crate) fn pointer_button(
        &self,
        key: &str,
        button: MouseButton,
        pressed: bool,
        x: f64,
        y: f64,
    ) {
        let code = match button {
            MouseButton::Left => BTN_LEFT,
            MouseButton::Right => BTN_RIGHT,
            MouseButton::Middle => BTN_MIDDLE,
            MouseButton::Navigate(_) => return,
        };
        self.send(BridgeCmd::PointerButton {
            key: key.to_string(),
            button: code,
            pressed,
            x,
            y,
        });
    }

    pub(crate) fn pointer_axis(&self, key: &str, dx: f64, dy: f64) {
        self.send(BridgeCmd::PointerAxis {
            key: key.to_string(),
            dx,
            dy,
        });
    }

    pub(crate) fn keyboard_enter(&self, key: &str) {
        self.send(BridgeCmd::KeyboardEnter {
            key: key.to_string(),
        });
    }

    pub(crate) fn keyboard_leave(&self, key: &str) {
        self.send(BridgeCmd::KeyboardLeave {
            key: key.to_string(),
        });
    }

    pub(crate) fn keyboard_key(&self, key: &str, keystroke: &Keystroke, pressed: bool) {
        let Some((keycode, extra_shift)) = keystroke_to_evdev(keystroke) else {
            return;
        };
        let mut mods = modifiers_to_xkb(&keystroke.modifiers);
        if extra_shift {
            mods |= 1;
        }
        self.send(BridgeCmd::KeyboardKey {
            key: key.to_string(),
            keycode,
            pressed,
            mods_depressed: mods,
        });
    }
}

impl Drop for WaylandBridge {
    fn drop(&mut self) {
        self.send(BridgeCmd::Shutdown);
        if self.wake_write_fd >= 0 {
            unsafe { libc::close(self.wake_write_fd) };
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

// ---------------------------------------------------------------------------
// Keystroke -> Linux evdev keycode mapping
// ---------------------------------------------------------------------------

fn modifiers_to_xkb(mods: &Modifiers) -> u32 {
    let mut mask = 0u32;
    if mods.shift {
        mask |= 1;
    }
    if mods.control {
        mask |= 4;
    }
    if mods.alt {
        mask |= 8;
    }
    if mods.platform {
        mask |= 64;
    }
    mask
}

/// Map a GPUI `Keystroke` to `(linux_evdev_keycode, needs_shift)`.
pub(crate) fn keystroke_to_evdev(keystroke: &Keystroke) -> Option<(u32, bool)> {
    let raw = keystroke
        .key_char
        .as_deref()
        .filter(|s| {
            s.chars().count() == 1
                && !keystroke.modifiers.control
                && !keystroke.modifiers.alt
                && !keystroke.modifiers.platform
        })
        .unwrap_or(keystroke.key.as_str());

    if let Some(ch) = raw.chars().next().filter(|_| raw.chars().count() == 1) {
        return match ch {
            'a' => Some((30, false)),
            'A' => Some((30, true)),
            'b' => Some((48, false)),
            'B' => Some((48, true)),
            'c' => Some((46, false)),
            'C' => Some((46, true)),
            'd' => Some((32, false)),
            'D' => Some((32, true)),
            'e' => Some((18, false)),
            'E' => Some((18, true)),
            'f' => Some((33, false)),
            'F' => Some((33, true)),
            'g' => Some((34, false)),
            'G' => Some((34, true)),
            'h' => Some((35, false)),
            'H' => Some((35, true)),
            'i' => Some((23, false)),
            'I' => Some((23, true)),
            'j' => Some((36, false)),
            'J' => Some((36, true)),
            'k' => Some((37, false)),
            'K' => Some((37, true)),
            'l' => Some((38, false)),
            'L' => Some((38, true)),
            'm' => Some((50, false)),
            'M' => Some((50, true)),
            'n' => Some((49, false)),
            'N' => Some((49, true)),
            'o' => Some((24, false)),
            'O' => Some((24, true)),
            'p' => Some((25, false)),
            'P' => Some((25, true)),
            'q' => Some((16, false)),
            'Q' => Some((16, true)),
            'r' => Some((19, false)),
            'R' => Some((19, true)),
            's' => Some((31, false)),
            'S' => Some((31, true)),
            't' => Some((20, false)),
            'T' => Some((20, true)),
            'u' => Some((22, false)),
            'U' => Some((22, true)),
            'v' => Some((47, false)),
            'V' => Some((47, true)),
            'w' => Some((17, false)),
            'W' => Some((17, true)),
            'x' => Some((45, false)),
            'X' => Some((45, true)),
            'y' => Some((21, false)),
            'Y' => Some((21, true)),
            'z' => Some((44, false)),
            'Z' => Some((44, true)),
            '1' => Some((2, false)),
            '!' => Some((2, true)),
            '2' => Some((3, false)),
            '@' => Some((3, true)),
            '3' => Some((4, false)),
            '#' => Some((4, true)),
            '4' => Some((5, false)),
            '$' => Some((5, true)),
            '5' => Some((6, false)),
            '%' => Some((6, true)),
            '6' => Some((7, false)),
            '^' => Some((7, true)),
            '7' => Some((8, false)),
            '&' => Some((8, true)),
            '8' => Some((9, false)),
            '*' => Some((9, true)),
            '9' => Some((10, false)),
            '(' => Some((10, true)),
            '0' => Some((11, false)),
            ')' => Some((11, true)),
            '-' => Some((12, false)),
            '_' => Some((12, true)),
            '=' => Some((13, false)),
            '+' => Some((13, true)),
            '[' => Some((26, false)),
            '{' => Some((26, true)),
            ']' => Some((27, false)),
            '}' => Some((27, true)),
            ';' => Some((39, false)),
            ':' => Some((39, true)),
            '\'' => Some((40, false)),
            '"' => Some((40, true)),
            '`' => Some((41, false)),
            '~' => Some((41, true)),
            '\\' => Some((43, false)),
            '|' => Some((43, true)),
            ',' => Some((51, false)),
            '<' => Some((51, true)),
            '.' => Some((52, false)),
            '>' => Some((52, true)),
            '/' => Some((53, false)),
            '?' => Some((53, true)),
            ' ' => Some((57, false)),
            _ => None,
        };
    }

    match keystroke.key.as_str() {
        "escape" => Some((1, false)),
        "backspace" => Some((14, false)),
        "tab" => Some((15, false)),
        "enter" => Some((28, false)),
        "space" => Some((57, false)),
        "f1" => Some((59, false)),
        "f2" => Some((60, false)),
        "f3" => Some((61, false)),
        "f4" => Some((62, false)),
        "f5" => Some((63, false)),
        "f6" => Some((64, false)),
        "f7" => Some((65, false)),
        "f8" => Some((66, false)),
        "f9" => Some((67, false)),
        "f10" => Some((68, false)),
        "f11" => Some((87, false)),
        "f12" => Some((88, false)),
        "home" => Some((102, false)),
        "up" => Some((103, false)),
        "pageup" => Some((104, false)),
        "left" => Some((105, false)),
        "right" => Some((106, false)),
        "end" => Some((107, false)),
        "down" => Some((108, false)),
        "pagedown" => Some((109, false)),
        "insert" => Some((110, false)),
        "delete" => Some((111, false)),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Unix socket + SCM_RIGHTS + memfd helpers
// ---------------------------------------------------------------------------

fn set_nonblock_cloexec(fd: RawFd) {
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
        let fd_flags = libc::fcntl(fd, libc::F_GETFD);
        if fd_flags >= 0 {
            libc::fcntl(fd, libc::F_SETFD, fd_flags | libc::FD_CLOEXEC);
        }
    }
}

fn create_unix_listener(path: &Path) -> Option<RawFd> {
    let cpath = CString::new(path.to_string_lossy().as_bytes()).ok()?;
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = cpath.as_bytes_with_nul();
    if bytes.len() > addr.sun_path.len() {
        return None;
    }
    for (dst, &src) in addr.sun_path.iter_mut().zip(bytes) {
        *dst = src as libc::c_char;
    }
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    if fd < 0 {
        return None;
    }
    set_nonblock_cloexec(fd);
    let addr_len = std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len();
    let ok = unsafe {
        libc::bind(
            fd,
            (&raw const addr).cast::<libc::sockaddr>(),
            addr_len as libc::socklen_t,
        ) == 0
            && libc::listen(fd, 8) == 0
    };
    if !ok {
        unsafe { libc::close(fd) };
        return None;
    }
    Some(fd)
}

fn create_keymap_fd(keymap: &str) -> Option<(RawFd, u32)> {
    let bytes = keymap.as_bytes();
    let total_len = bytes.len() + 1;
    let mut fd = unsafe {
        libc::syscall(
            libc::SYS_memfd_create,
            c"bern-web-xkb".as_ptr(),
            libc::MFD_CLOEXEC,
        ) as RawFd
    };
    if fd < 0 {
        let fallback = format!("/tmp/bern-web-xkb-{}.tmp", std::process::id());
        let cpath = CString::new(fallback).ok()?;
        fd = unsafe {
            libc::open(
                cpath.as_ptr(),
                libc::O_RDWR | libc::O_CREAT | libc::O_TRUNC | libc::O_CLOEXEC,
                0o600,
            )
        };
        if fd >= 0 {
            unsafe { libc::unlink(cpath.as_ptr()) };
        }
    }
    if fd < 0 {
        return None;
    }
    let mut written = 0usize;
    let mut payload = Vec::with_capacity(total_len);
    payload.extend_from_slice(bytes);
    payload.push(0);
    while written < payload.len() {
        let n = unsafe {
            libc::write(
                fd,
                payload[written..].as_ptr().cast(),
                payload.len() - written,
            )
        };
        if n <= 0 {
            unsafe { libc::close(fd) };
            return None;
        }
        written += n as usize;
    }
    unsafe { libc::lseek(fd, 0, libc::SEEK_SET) };
    Some((fd, total_len as u32))
}

fn recv_with_fds(
    fd: RawFd,
    out_buf: &mut Vec<u8>,
    out_fds: &mut VecDeque<RawFd>,
) -> Result<usize, ()> {
    let mut data = [0u8; 4096];
    let mut iov = libc::iovec {
        iov_base: data.as_mut_ptr().cast(),
        iov_len: data.len(),
    };
    let mut ctrl_buf = [0u64; 16];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &raw mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = ctrl_buf.as_mut_ptr().cast();
    msg.msg_controllen = std::mem::size_of_val(&ctrl_buf) as _;

    let n = unsafe { libc::recvmsg(fd, &raw mut msg, libc::MSG_CMSG_CLOEXEC) };
    if n < 0 {
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::WouldBlock
            || err.kind() == std::io::ErrorKind::Interrupted
        {
            return Ok(0);
        }
        return Err(());
    }
    if n == 0 {
        return Err(());
    }
    out_buf.extend_from_slice(&data[..n as usize]);

    unsafe {
        let mut cmsg = libc::CMSG_FIRSTHDR(&raw const msg);
        while !cmsg.is_null() {
            if (*cmsg).cmsg_level == libc::SOL_SOCKET && (*cmsg).cmsg_type == libc::SCM_RIGHTS {
                let data_ptr = libc::CMSG_DATA(cmsg);
                let header_len = libc::CMSG_LEN(0) as usize;
                let total_len = (*cmsg).cmsg_len as usize;
                if total_len >= header_len {
                    let count = (total_len - header_len) / std::mem::size_of::<RawFd>();
                    for i in 0..count {
                        let mut rfd: RawFd = 0;
                        std::ptr::copy_nonoverlapping(
                            data_ptr.add(i * std::mem::size_of::<RawFd>()),
                            (&raw mut rfd).cast::<u8>(),
                            std::mem::size_of::<RawFd>(),
                        );
                        out_fds.push_back(rfd);
                    }
                }
            }
            cmsg = libc::CMSG_NXTHDR(&raw const msg, cmsg);
        }
    }
    Ok(n as usize)
}

const MAX_WOULDBLOCK_RETRIES: u32 = 200;

fn send_all(fd: RawFd, mut data: &[u8]) -> bool {
    let mut retries = 0u32;
    while !data.is_empty() {
        let n = unsafe { libc::send(fd, data.as_ptr().cast(), data.len(), libc::MSG_NOSIGNAL) };
        if n > 0 {
            data = &data[n as usize..];
            retries = 0;
            continue;
        }
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if err.kind() == std::io::ErrorKind::WouldBlock {
            if retries >= MAX_WOULDBLOCK_RETRIES {
                return false;
            }
            retries += 1;
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        return false;
    }
    true
}

fn send_with_fd(fd: RawFd, data: &[u8], attach_fd: RawFd) -> bool {
    let mut iov = libc::iovec {
        iov_base: data.as_ptr() as *mut libc::c_void,
        iov_len: data.len(),
    };
    let mut ctrl_buf = [0u64; 8];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &raw mut iov;
    msg.msg_iovlen = 1;
    msg.msg_control = ctrl_buf.as_mut_ptr().cast();
    msg.msg_controllen = unsafe { libc::CMSG_SPACE(std::mem::size_of::<RawFd>() as u32) as _ };

    unsafe {
        let cmsg = libc::CMSG_FIRSTHDR(&raw const msg);
        if cmsg.is_null() {
            return false;
        }
        (*cmsg).cmsg_level = libc::SOL_SOCKET;
        (*cmsg).cmsg_type = libc::SCM_RIGHTS;
        (*cmsg).cmsg_len = libc::CMSG_LEN(std::mem::size_of::<RawFd>() as u32) as _;
        let data_ptr = libc::CMSG_DATA(cmsg);
        std::ptr::copy_nonoverlapping(
            (&raw const attach_fd).cast::<u8>(),
            data_ptr,
            std::mem::size_of::<RawFd>(),
        );
    }

    let mut retries = 0u32;
    loop {
        let n = unsafe { libc::sendmsg(fd, &raw const msg, libc::MSG_NOSIGNAL) };
        if n >= 0 {
            return (n as usize) == data.len() || send_all(fd, &data[n as usize..]);
        }
        let err = std::io::Error::last_os_error();
        if err.kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if err.kind() == std::io::ErrorKind::WouldBlock {
            if retries >= MAX_WOULDBLOCK_RETRIES {
                return false;
            }
            retries += 1;
            std::thread::sleep(std::time::Duration::from_millis(1));
            continue;
        }
        return false;
    }
}

// ---------------------------------------------------------------------------
// Server protocol state machine
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObjKind {
    Display,
    Registry,
    Compositor,
    Region,
    Shm,
    ShmPool,
    Buffer,
    Surface,
    Output,
    Seat,
    Pointer,
    Keyboard,
    Touch,
    XdgWmBase,
    XdgPositioner,
    XdgSurface,
    XdgToplevel,
    XdgPopup,
}

struct BufferState {
    pool: Arc<Mutex<ShmMapping>>,
    offset: usize,
    width: usize,
    height: usize,
    stride: usize,
    format: u32,
}

struct SurfaceState {
    pending_buffer: Option<u32>,
    has_pending_attach: bool,
    pending_frames: Vec<u32>,
    buffer_scale: i32,
    page_key: Option<String>,
}

struct XdgSurfaceState {
    wl_surface: u32,
    toplevel_id: Option<u32>,
}

struct ToplevelState {
    xdg_surface: u32,
    wl_surface: u32,
    page_key: Option<String>,
}

struct ClientConn {
    fd: RawFd,
    read_buf: Vec<u8>,
    recv_fds: VecDeque<RawFd>,
    objects: HashMap<u32, ObjKind>,
    pools: HashMap<u32, Arc<Mutex<ShmMapping>>>,
    buffers: HashMap<u32, BufferState>,
    surfaces: HashMap<u32, SurfaceState>,
    xdg_surfaces: HashMap<u32, XdgSurfaceState>,
    toplevels: HashMap<u32, ToplevelState>,
    pointers: Vec<u32>,
    keyboards: Vec<u32>,
    pointer_focus_surface: Option<u32>,
    keyboard_focus_surface: Option<u32>,
    last_mods: u32,
    next_serial: u32,
    start_instant: Instant,
    output_scale: i32,
}

impl ClientConn {
    fn new(fd: RawFd, output_scale: i32) -> Self {
        let mut objects = HashMap::new();
        objects.insert(1, ObjKind::Display);
        Self {
            fd,
            read_buf: Vec::new(),
            recv_fds: VecDeque::new(),
            objects,
            pools: HashMap::new(),
            buffers: HashMap::new(),
            surfaces: HashMap::new(),
            xdg_surfaces: HashMap::new(),
            toplevels: HashMap::new(),
            pointers: Vec::new(),
            keyboards: Vec::new(),
            pointer_focus_surface: None,
            keyboard_focus_surface: None,
            last_mods: 0,
            next_serial: 1,
            start_instant: Instant::now(),
            output_scale,
        }
    }

    fn serial(&mut self) -> u32 {
        let s = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1).max(1);
        s
    }

    fn timestamp_ms(&self) -> u32 {
        self.start_instant.elapsed().as_millis() as u32
    }

    fn send_bytes(&self, bytes: &[u8]) -> bool {
        if bytes.is_empty() {
            return true;
        }
        send_all(self.fd, bytes)
    }

    fn send_delete_id(&self, id: u32) {
        let mut enc = WireEncoder::new();
        let s = enc.start(1, 1); // wl_display.delete_id
        enc.u32(id);
        enc.finish(s);
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_toplevel_configure(&mut self, toplevel_id: u32, xdg_surface_id: u32, w: i32, h: i32) {
        let serial = self.serial();
        let mut enc = WireEncoder::new();
        let s = enc.start(toplevel_id, 0); // xdg_toplevel.configure
        enc.i32(w.max(1));
        enc.i32(h.max(1));
        enc.array(&XDG_TOPLEVEL_STATE_ACTIVATED.to_ne_bytes());
        enc.finish(s);
        let s2 = enc.start(xdg_surface_id, 0); // xdg_surface.configure
        enc.u32(serial);
        enc.finish(s2);
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn surface_for_key(&self, key: &str) -> Option<u32> {
        self.surfaces
            .iter()
            .find(|(_, s)| s.page_key.as_deref() == Some(key))
            .map(|(&id, _)| id)
    }

    fn toplevel_for_key(&self, key: &str) -> Option<(u32, u32)> {
        self.toplevels
            .iter()
            .find(|(_, t)| t.page_key.as_deref() == Some(key))
            .map(|(&id, t)| (id, t.xdg_surface))
    }

    fn bind_toplevel_to_page(
        &mut self,
        toplevel_id: u32,
        key: String,
        pages: &HashMap<String, PageSlot>,
    ) {
        let mut xdg_id = None;
        if let Some(tl) = self.toplevels.get_mut(&toplevel_id) {
            tl.page_key = Some(key.clone());
            xdg_id = Some(tl.xdg_surface);
            if let Some(surf) = self.surfaces.get_mut(&tl.wl_surface) {
                surf.page_key = Some(key.clone());
            }
        }
        if let (Some(xdg_surface_id), Some(slot)) = (xdg_id, pages.get(&key)) {
            self.send_toplevel_configure(toplevel_id, xdg_surface_id, slot.width, slot.height);
        }
    }

    fn process_messages(
        &mut self,
        pages: &HashMap<String, PageSlot>,
        pending_keys: &mut VecDeque<String>,
    ) -> bool {
        let mut consumed = 0usize;
        while self.read_buf.len() - consumed >= 8 {
            let slice = &self.read_buf[consumed..];
            let Some((obj_id, opcode, size)) = decode_header(slice) else {
                return false;
            };
            let msg_len = size as usize;
            if slice.len() < msg_len {
                break;
            }
            let payload = slice[8..msg_len].to_vec();
            consumed += msg_len;
            self.dispatch(obj_id, opcode, &payload, pages, pending_keys);
        }
        if consumed > 0 {
            self.read_buf.drain(..consumed);
        }
        true
    }

    fn dispatch(
        &mut self,
        obj_id: u32,
        opcode: u16,
        payload: &[u8],
        pages: &HashMap<String, PageSlot>,
        pending_keys: &mut VecDeque<String>,
    ) {
        let Some(&kind) = self.objects.get(&obj_id) else {
            return;
        };
        let mut dec = WireDecoder::new(payload);
        match (kind, opcode) {
            // wl_display.sync(callback)
            (ObjKind::Display, 0) => {
                if let Some(cb_id) = dec.u32() {
                    let serial = self.serial();
                    let mut enc = WireEncoder::new();
                    let s = enc.start(cb_id, 0); // wl_callback.done
                    enc.u32(serial);
                    enc.finish(s);
                    let s2 = enc.start(1, 1); // wl_display.delete_id
                    enc.u32(cb_id);
                    enc.finish(s2);
                    let _ = self.send_bytes(enc.as_bytes());
                }
            }
            // wl_display.get_registry(registry)
            (ObjKind::Display, 1) => {
                if let Some(reg_id) = dec.u32() {
                    self.objects.insert(reg_id, ObjKind::Registry);
                    let globals = [
                        (GLOBAL_COMPOSITOR, "wl_compositor", 4u32),
                        (GLOBAL_SHM, "wl_shm", 1),
                        (GLOBAL_OUTPUT, "wl_output", 2),
                        (GLOBAL_SEAT, "wl_seat", 5),
                        (GLOBAL_XDG_WM_BASE, "xdg_wm_base", 2),
                    ];
                    let mut enc = WireEncoder::new();
                    for (name, iface, ver) in globals {
                        let s = enc.start(reg_id, 0); // wl_registry.global
                        enc.u32(name);
                        enc.string(iface);
                        enc.u32(ver);
                        enc.finish(s);
                    }
                    let _ = self.send_bytes(enc.as_bytes());
                }
            }
            // wl_registry.bind(name, interface, version, new_id)
            (ObjKind::Registry, 0) => {
                let (Some(name), Some(_iface), Some(_ver), Some(new_id)) =
                    (dec.u32(), dec.string(), dec.u32(), dec.u32())
                else {
                    return;
                };
                match name {
                    GLOBAL_COMPOSITOR => {
                        self.objects.insert(new_id, ObjKind::Compositor);
                    }
                    GLOBAL_SHM => {
                        self.objects.insert(new_id, ObjKind::Shm);
                        let mut enc = WireEncoder::new();
                        for fmt in [WL_SHM_FORMAT_ARGB8888, WL_SHM_FORMAT_XRGB8888] {
                            let s = enc.start(new_id, 0); // wl_shm.format
                            enc.u32(fmt);
                            enc.finish(s);
                        }
                        let _ = self.send_bytes(enc.as_bytes());
                    }
                    GLOBAL_OUTPUT => {
                        self.objects.insert(new_id, ObjKind::Output);
                        let mut enc = WireEncoder::new();
                        let s = enc.start(new_id, 0); // wl_output.geometry
                        enc.i32(0);
                        enc.i32(0);
                        enc.i32(500);
                        enc.i32(300);
                        enc.i32(0); // subpixel unknown
                        enc.string("Bern");
                        enc.string("Offscreen");
                        enc.i32(0); // transform normal
                        enc.finish(s);
                        let s2 = enc.start(new_id, 1); // wl_output.mode
                        enc.u32(3); // CURRENT | PREFERRED
                        enc.i32(1920 * self.output_scale);
                        enc.i32(1080 * self.output_scale);
                        enc.i32(60000);
                        enc.finish(s2);
                        let s3 = enc.start(new_id, 3); // wl_output.scale
                        enc.i32(self.output_scale);
                        enc.finish(s3);
                        let s4 = enc.start(new_id, 2); // wl_output.done
                        enc.finish(s4);
                        let _ = self.send_bytes(enc.as_bytes());
                    }
                    GLOBAL_SEAT => {
                        self.objects.insert(new_id, ObjKind::Seat);
                        let mut enc = WireEncoder::new();
                        let s = enc.start(new_id, 0); // wl_seat.capabilities
                        enc.u32(WL_SEAT_CAPABILITY_POINTER | WL_SEAT_CAPABILITY_KEYBOARD);
                        enc.finish(s);
                        let s2 = enc.start(new_id, 1); // wl_seat.name
                        enc.string("seat0");
                        enc.finish(s2);
                        let _ = self.send_bytes(enc.as_bytes());
                    }
                    GLOBAL_XDG_WM_BASE => {
                        self.objects.insert(new_id, ObjKind::XdgWmBase);
                    }
                    _ => {}
                }
            }
            // wl_compositor.create_surface / create_region
            (ObjKind::Compositor, 0) => {
                if let Some(id) = dec.u32() {
                    self.objects.insert(id, ObjKind::Surface);
                    self.surfaces.insert(
                        id,
                        SurfaceState {
                            pending_buffer: None,
                            has_pending_attach: false,
                            pending_frames: Vec::new(),
                            buffer_scale: 1,
                            page_key: None,
                        },
                    );
                }
            }
            (ObjKind::Compositor, 1) => {
                if let Some(id) = dec.u32() {
                    self.objects.insert(id, ObjKind::Region);
                }
            }
            // wl_region.destroy
            (ObjKind::Region, 0) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_shm.create_pool(id, size) + SCM_RIGHTS fd
            (ObjKind::Shm, 0) => {
                let (Some(pool_id), Some(size)) = (dec.u32(), dec.i32()) else {
                    return;
                };
                self.objects.insert(pool_id, ObjKind::ShmPool);
                if let Some(fd) = self.recv_fds.pop_front() {
                    if size > 0
                        && let Some(mapping) = ShmMapping::new(fd, size as usize)
                    {
                        self.pools.insert(pool_id, Arc::new(Mutex::new(mapping)));
                    } else if size <= 0 {
                        unsafe { libc::close(fd) };
                    }
                }
            }
            // wl_shm_pool.create_buffer
            (ObjKind::ShmPool, 0) => {
                let (
                    Some(buf_id),
                    Some(offset),
                    Some(width),
                    Some(height),
                    Some(stride),
                    Some(format),
                ) = (
                    dec.u32(),
                    dec.i32(),
                    dec.i32(),
                    dec.i32(),
                    dec.i32(),
                    dec.u32(),
                )
                else {
                    return;
                };
                self.objects.insert(buf_id, ObjKind::Buffer);
                if offset >= 0
                    && width > 0
                    && height > 0
                    && stride > 0
                    && let Some(pool) = self.pools.get(&obj_id).cloned()
                {
                    self.buffers.insert(
                        buf_id,
                        BufferState {
                            pool,
                            offset: offset as usize,
                            width: width as usize,
                            height: height as usize,
                            stride: stride as usize,
                            format,
                        },
                    );
                }
            }
            // wl_shm_pool.destroy
            (ObjKind::ShmPool, 1) => {
                self.pools.remove(&obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_shm_pool.resize
            (ObjKind::ShmPool, 2) => {
                if let Some(new_size) = dec.i32()
                    && new_size > 0
                    && let Some(pool) = self.pools.get(&obj_id)
                    && let Ok(mut guard) = pool.lock()
                {
                    guard.resize(new_size as usize);
                }
            }
            // wl_buffer.destroy
            (ObjKind::Buffer, 0) => {
                self.buffers.remove(&obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_surface.destroy
            (ObjKind::Surface, 0) => {
                self.surfaces.remove(&obj_id);
                self.objects.remove(&obj_id);
                if self.pointer_focus_surface == Some(obj_id) {
                    self.pointer_focus_surface = None;
                }
                if self.keyboard_focus_surface == Some(obj_id) {
                    self.keyboard_focus_surface = None;
                }
                self.send_delete_id(obj_id);
            }
            // wl_surface.attach(buffer, x, y)
            (ObjKind::Surface, 1) => {
                if let Some(buf_id) = dec.u32()
                    && let Some(surf) = self.surfaces.get_mut(&obj_id)
                {
                    surf.has_pending_attach = true;
                    surf.pending_buffer = (buf_id != 0).then_some(buf_id);
                }
            }
            // wl_surface.frame(callback)
            (ObjKind::Surface, 3) => {
                if let Some(cb_id) = dec.u32()
                    && let Some(surf) = self.surfaces.get_mut(&obj_id)
                {
                    surf.pending_frames.push(cb_id);
                }
            }
            // wl_surface.commit()
            (ObjKind::Surface, 6) => {
                let (attached, frames, page_key) = match self.surfaces.get_mut(&obj_id) {
                    Some(surf) => {
                        let attached = if surf.has_pending_attach {
                            surf.has_pending_attach = false;
                            surf.pending_buffer
                        } else {
                            None
                        };
                        let frames = std::mem::take(&mut surf.pending_frames);
                        (attached, frames, surf.page_key.clone())
                    }
                    None => return,
                };

                if let Some(buf_id) = attached {
                    if let Some(buf) = self.buffers.get(&buf_id)
                        && let Ok(mapping) = buf.pool.lock()
                        && let Some(bgra) = convert_shm_to_bgra(
                            mapping.as_slice(),
                            buf.offset,
                            buf.width,
                            buf.height,
                            buf.stride,
                            buf.format,
                        )
                        && let Some(image) =
                            crate::bgra_render_image(buf.width as u32, buf.height as u32, bgra)
                    {
                        let target_slot =
                            page_key.as_deref().and_then(|k| pages.get(k)).or_else(|| {
                                (pages.len() == 1).then(|| pages.values().next()).flatten()
                            });
                        if let Some(slot) = target_slot {
                            if let Ok(mut guard) = slot.frame.lock() {
                                *guard = Some(image);
                            }
                            crate::host::redraw_window(slot.window_id.clone());
                        }
                    }
                    // Release buffer immediately after copying pixels so GTK can reuse it.
                    let mut enc = WireEncoder::new();
                    let s = enc.start(buf_id, 0); // wl_buffer.release
                    enc.finish(s);
                    let _ = self.send_bytes(enc.as_bytes());
                }

                if !frames.is_empty() {
                    let ts = self.timestamp_ms();
                    let mut enc = WireEncoder::new();
                    for cb_id in frames {
                        let s = enc.start(cb_id, 0); // wl_callback.done
                        enc.u32(ts);
                        enc.finish(s);
                        let s2 = enc.start(1, 1); // wl_display.delete_id
                        enc.u32(cb_id);
                        enc.finish(s2);
                    }
                    let _ = self.send_bytes(enc.as_bytes());
                }
            }
            // wl_surface.set_buffer_scale(scale)
            (ObjKind::Surface, 8) => {
                if let Some(scale) = dec.i32()
                    && scale > 0
                    && let Some(surf) = self.surfaces.get_mut(&obj_id)
                {
                    surf.buffer_scale = scale;
                }
            }
            // wl_seat.get_pointer
            (ObjKind::Seat, 0) => {
                if let Some(ptr_id) = dec.u32() {
                    self.objects.insert(ptr_id, ObjKind::Pointer);
                    self.pointers.push(ptr_id);
                }
            }
            // wl_seat.get_keyboard
            (ObjKind::Seat, 1) => {
                if let Some(kbd_id) = dec.u32() {
                    self.objects.insert(kbd_id, ObjKind::Keyboard);
                    self.keyboards.push(kbd_id);
                    if let Some((km_fd, km_size)) = create_keymap_fd(MINIMAL_US_XKB_KEYMAP) {
                        let mut enc = WireEncoder::new();
                        let s = enc.start(kbd_id, 0); // wl_keyboard.keymap
                        enc.u32(WL_KEYBOARD_KEYMAP_FORMAT_XKB_V1);
                        enc.u32(km_size);
                        enc.finish(s);
                        let _ = send_with_fd(self.fd, enc.as_bytes(), km_fd);
                        unsafe { libc::close(km_fd) };
                    }
                    let mut enc = WireEncoder::new();
                    let s = enc.start(kbd_id, 5); // wl_keyboard.repeat_info
                    enc.i32(25);
                    enc.i32(400);
                    enc.finish(s);
                    let _ = self.send_bytes(enc.as_bytes());
                }
            }
            // wl_seat.get_touch
            (ObjKind::Seat, 2) => {
                if let Some(touch_id) = dec.u32() {
                    self.objects.insert(touch_id, ObjKind::Touch);
                }
            }
            // wl_seat.release
            (ObjKind::Seat, 3) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_pointer.release
            (ObjKind::Pointer, 1) => {
                self.pointers.retain(|&id| id != obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_keyboard.release
            (ObjKind::Keyboard, 0) => {
                self.keyboards.retain(|&id| id != obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // wl_touch.release
            (ObjKind::Touch, 0) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // xdg_wm_base.destroy
            (ObjKind::XdgWmBase, 0) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // xdg_wm_base.create_positioner
            (ObjKind::XdgWmBase, 1) => {
                if let Some(pos_id) = dec.u32() {
                    self.objects.insert(pos_id, ObjKind::XdgPositioner);
                }
            }
            // xdg_wm_base.get_xdg_surface(id, surface)
            (ObjKind::XdgWmBase, 2) => {
                let (Some(xdg_id), Some(wl_surface)) = (dec.u32(), dec.u32()) else {
                    return;
                };
                self.objects.insert(xdg_id, ObjKind::XdgSurface);
                self.xdg_surfaces.insert(
                    xdg_id,
                    XdgSurfaceState {
                        wl_surface,
                        toplevel_id: None,
                    },
                );
            }
            // xdg_positioner.destroy
            (ObjKind::XdgPositioner, 0) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // xdg_surface.destroy
            (ObjKind::XdgSurface, 0) => {
                self.xdg_surfaces.remove(&obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // xdg_surface.get_toplevel(id)
            (ObjKind::XdgSurface, 1) => {
                let Some(tl_id) = dec.u32() else { return };
                let Some(wl_surface) = self.xdg_surfaces.get(&obj_id).map(|x| x.wl_surface) else {
                    return;
                };
                if let Some(xs) = self.xdg_surfaces.get_mut(&obj_id) {
                    xs.toplevel_id = Some(tl_id);
                }
                self.objects.insert(tl_id, ObjKind::XdgToplevel);

                // Tentatively associate with the next pending registered page;
                // `xdg_toplevel.set_title(key)` refines/confirms the binding.
                let matched_key = pending_keys
                    .pop_front()
                    .filter(|k| pages.contains_key(k))
                    .or_else(|| {
                        (pages.len() == 1)
                            .then(|| pages.keys().next().cloned())
                            .flatten()
                    });
                let (w, h) = matched_key
                    .as_deref()
                    .and_then(|k| pages.get(k))
                    .map_or((800, 600), |s| (s.width, s.height));

                if let Some(key) = &matched_key
                    && let Some(surf) = self.surfaces.get_mut(&wl_surface)
                {
                    surf.page_key = Some(key.clone());
                }
                self.toplevels.insert(
                    tl_id,
                    ToplevelState {
                        xdg_surface: obj_id,
                        wl_surface,
                        page_key: matched_key,
                    },
                );
                self.send_toplevel_configure(tl_id, obj_id, w, h);
            }
            // xdg_surface.get_popup(id, parent, positioner)
            (ObjKind::XdgSurface, 2) => {
                if let Some(popup_id) = dec.u32() {
                    self.objects.insert(popup_id, ObjKind::XdgPopup);
                    let serial = self.serial();
                    let mut enc = WireEncoder::new();
                    let s = enc.start(popup_id, 0); // xdg_popup.configure
                    enc.i32(0);
                    enc.i32(0);
                    enc.i32(200);
                    enc.i32(160);
                    enc.finish(s);
                    let s2 = enc.start(obj_id, 0); // xdg_surface.configure
                    enc.u32(serial);
                    enc.finish(s2);
                    let _ = self.send_bytes(enc.as_bytes());
                }
            }
            // xdg_toplevel.destroy
            (ObjKind::XdgToplevel, 0) => {
                self.toplevels.remove(&obj_id);
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            // xdg_toplevel.set_title(title) — GTK sets title = WebPage key so
            // multiple embedded pages bind unambiguously to their surfaces.
            (ObjKind::XdgToplevel, 2) => {
                if let Some(title) = dec.string()
                    && pages.contains_key(&title)
                {
                    pending_keys.retain(|k| k != &title);
                    let already = self
                        .toplevels
                        .get(&obj_id)
                        .is_some_and(|t| t.page_key.as_deref() == Some(title.as_str()));
                    if !already {
                        self.bind_toplevel_to_page(obj_id, title, pages);
                    }
                }
            }
            // xdg_popup.destroy
            (ObjKind::XdgPopup, 0) => {
                self.objects.remove(&obj_id);
                self.send_delete_id(obj_id);
            }
            _ => {}
        }
    }

    fn send_pointer_enter(&mut self, surface_id: u32, x: f64, y: f64) {
        if self.pointers.is_empty() {
            return;
        }
        if self.pointer_focus_surface == Some(surface_id) {
            return;
        }
        if let Some(prev) = self.pointer_focus_surface.take() {
            let serial = self.serial();
            let mut enc = WireEncoder::new();
            for &ptr in &self.pointers {
                let s = enc.start(ptr, 1); // wl_pointer.leave
                enc.u32(serial);
                enc.u32(prev);
                enc.finish(s);
                let sf = enc.start(ptr, 5); // wl_pointer.frame
                enc.finish(sf);
            }
            let _ = self.send_bytes(enc.as_bytes());
        }
        self.pointer_focus_surface = Some(surface_id);
        let serial = self.serial();
        let mut enc = WireEncoder::new();
        for &ptr in &self.pointers {
            let s = enc.start(ptr, 0); // wl_pointer.enter
            enc.u32(serial);
            enc.u32(surface_id);
            enc.fixed(x);
            enc.fixed(y);
            enc.finish(s);
            let sf = enc.start(ptr, 5); // wl_pointer.frame
            enc.finish(sf);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_pointer_leave(&mut self, surface_id: u32) {
        if self.pointers.is_empty() || self.pointer_focus_surface != Some(surface_id) {
            return;
        }
        self.pointer_focus_surface = None;
        let serial = self.serial();
        let mut enc = WireEncoder::new();
        for &ptr in &self.pointers {
            let s = enc.start(ptr, 1); // wl_pointer.leave
            enc.u32(serial);
            enc.u32(surface_id);
            enc.finish(s);
            let sf = enc.start(ptr, 5); // wl_pointer.frame
            enc.finish(sf);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_pointer_motion(&mut self, surface_id: u32, x: f64, y: f64) {
        if self.pointers.is_empty() {
            return;
        }
        if self.pointer_focus_surface != Some(surface_id) {
            self.send_pointer_enter(surface_id, x, y);
        }
        let ts = self.timestamp_ms();
        let mut enc = WireEncoder::new();
        for &ptr in &self.pointers {
            let s = enc.start(ptr, 2); // wl_pointer.motion
            enc.u32(ts);
            enc.fixed(x);
            enc.fixed(y);
            enc.finish(s);
            let sf = enc.start(ptr, 5); // wl_pointer.frame
            enc.finish(sf);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_pointer_button(&mut self, surface_id: u32, button: u32, pressed: bool, x: f64, y: f64) {
        if self.pointers.is_empty() {
            return;
        }
        if self.pointer_focus_surface != Some(surface_id) {
            self.send_pointer_enter(surface_id, x, y);
        }
        let serial = self.serial();
        let ts = self.timestamp_ms();
        let state = if pressed {
            WL_POINTER_BUTTON_STATE_PRESSED
        } else {
            WL_POINTER_BUTTON_STATE_RELEASED
        };
        let mut enc = WireEncoder::new();
        for &ptr in &self.pointers {
            let sm = enc.start(ptr, 2); // ensure button lands at latest coords
            enc.u32(ts);
            enc.fixed(x);
            enc.fixed(y);
            enc.finish(sm);
            let sb = enc.start(ptr, 3); // wl_pointer.button
            enc.u32(serial);
            enc.u32(ts);
            enc.u32(button);
            enc.u32(state);
            enc.finish(sb);
            let sf = enc.start(ptr, 5); // wl_pointer.frame
            enc.finish(sf);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_pointer_axis(&mut self, surface_id: u32, dx: f64, dy: f64) {
        if self.pointers.is_empty() || (dx.abs() < 0.001 && dy.abs() < 0.001) {
            return;
        }
        if self.pointer_focus_surface != Some(surface_id) {
            self.send_pointer_enter(surface_id, 0.0, 0.0);
        }
        let ts = self.timestamp_ms();
        let mut enc = WireEncoder::new();
        for &ptr in &self.pointers {
            if dy.abs() >= 0.001 {
                let sa = enc.start(ptr, 4); // wl_pointer.axis
                enc.u32(ts);
                enc.u32(WL_POINTER_AXIS_VERTICAL_SCROLL);
                enc.fixed(dy);
                enc.finish(sa);
            }
            if dx.abs() >= 0.001 {
                let sa = enc.start(ptr, 4); // wl_pointer.axis
                enc.u32(ts);
                enc.u32(WL_POINTER_AXIS_HORIZONTAL_SCROLL);
                enc.fixed(dx);
                enc.finish(sa);
            }
            let sf = enc.start(ptr, 5); // wl_pointer.frame
            enc.finish(sf);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_keyboard_enter(&mut self, surface_id: u32) {
        if self.keyboards.is_empty() || self.keyboard_focus_surface == Some(surface_id) {
            return;
        }
        if let Some(prev) = self.keyboard_focus_surface.take() {
            let serial = self.serial();
            let mut enc = WireEncoder::new();
            for &kbd in &self.keyboards {
                let s = enc.start(kbd, 2); // wl_keyboard.leave
                enc.u32(serial);
                enc.u32(prev);
                enc.finish(s);
            }
            let _ = self.send_bytes(enc.as_bytes());
        }
        self.keyboard_focus_surface = Some(surface_id);
        let serial = self.serial();
        let mut enc = WireEncoder::new();
        for &kbd in &self.keyboards {
            let s = enc.start(kbd, 1); // wl_keyboard.enter
            enc.u32(serial);
            enc.u32(surface_id);
            enc.array(&[]);
            enc.finish(s);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_keyboard_leave(&mut self, surface_id: u32) {
        if self.keyboards.is_empty() || self.keyboard_focus_surface != Some(surface_id) {
            return;
        }
        self.keyboard_focus_surface = None;
        let serial = self.serial();
        let mut enc = WireEncoder::new();
        for &kbd in &self.keyboards {
            let s = enc.start(kbd, 2); // wl_keyboard.leave
            enc.u32(serial);
            enc.u32(surface_id);
            enc.finish(s);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }

    fn send_keyboard_key(
        &mut self,
        surface_id: u32,
        keycode: u32,
        pressed: bool,
        mods_depressed: u32,
    ) {
        if self.keyboards.is_empty() {
            return;
        }
        if self.keyboard_focus_surface != Some(surface_id) {
            self.send_keyboard_enter(surface_id);
        }
        let mut enc = WireEncoder::new();
        if mods_depressed != self.last_mods {
            self.last_mods = mods_depressed;
            let serial = self.serial();
            for &kbd in &self.keyboards {
                let sm = enc.start(kbd, 4); // wl_keyboard.modifiers
                enc.u32(serial);
                enc.u32(mods_depressed);
                enc.u32(0);
                enc.u32(0);
                enc.u32(0);
                enc.finish(sm);
            }
        }
        let serial = self.serial();
        let ts = self.timestamp_ms();
        let state = if pressed {
            WL_KEYBOARD_KEY_STATE_PRESSED
        } else {
            WL_KEYBOARD_KEY_STATE_RELEASED
        };
        for &kbd in &self.keyboards {
            let sk = enc.start(kbd, 3); // wl_keyboard.key
            enc.u32(serial);
            enc.u32(ts);
            enc.u32(keycode);
            enc.u32(state);
            enc.finish(sk);
        }
        let _ = self.send_bytes(enc.as_bytes());
    }
}

impl Drop for ClientConn {
    fn drop(&mut self) {
        for fd in self.recv_fds.drain(..) {
            unsafe { libc::close(fd) };
        }
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
        }
    }
}

fn run_server(
    listen_fd: RawFd,
    wake_read_fd: RawFd,
    cmds: Arc<Mutex<VecDeque<BridgeCmd>>>,
    output_scale: i32,
) {
    let mut clients: Vec<ClientConn> = Vec::new();
    let mut pages: HashMap<String, PageSlot> = HashMap::new();
    let mut pending_keys: VecDeque<String> = VecDeque::new();

    loop {
        let mut pollfds = Vec::with_capacity(2 + clients.len());
        pollfds.push(libc::pollfd {
            fd: listen_fd,
            events: libc::POLLIN,
            revents: 0,
        });
        pollfds.push(libc::pollfd {
            fd: wake_read_fd,
            events: libc::POLLIN,
            revents: 0,
        });
        for client in &clients {
            pollfds.push(libc::pollfd {
                fd: client.fd,
                events: libc::POLLIN,
                revents: 0,
            });
        }

        let ready = unsafe { libc::poll(pollfds.as_mut_ptr(), pollfds.len() as libc::nfds_t, -1) };
        if ready < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            break;
        }

        // Accept new client connections.
        if (pollfds[0].revents & libc::POLLIN) != 0 {
            loop {
                let cfd =
                    unsafe { libc::accept(listen_fd, std::ptr::null_mut(), std::ptr::null_mut()) };
                if cfd < 0 {
                    break;
                }
                set_nonblock_cloexec(cfd);
                clients.push(ClientConn::new(cfd, output_scale));
            }
        }

        // Drain outbound commands from GPUI.
        if (pollfds[1].revents & libc::POLLIN) != 0 {
            let mut drain = [0u8; 64];
            loop {
                let n = unsafe { libc::read(wake_read_fd, drain.as_mut_ptr().cast(), drain.len()) };
                if n <= 0 {
                    break;
                }
            }
            let batch: Vec<BridgeCmd> = match cmds.lock() {
                Ok(mut q) => q.drain(..).collect(),
                Err(_) => Vec::new(),
            };
            for cmd in batch {
                match cmd {
                    BridgeCmd::Shutdown => return,
                    BridgeCmd::Register {
                        key,
                        window_id,
                        width,
                        height,
                        frame,
                    } => {
                        pages.insert(
                            key.clone(),
                            PageSlot {
                                window_id,
                                width,
                                height,
                                frame,
                            },
                        );
                        pending_keys.push_back(key);
                    }
                    BridgeCmd::Unregister { key } => {
                        pages.remove(&key);
                        pending_keys.retain(|k| k != &key);
                    }
                    BridgeCmd::Resize { key, width, height } => {
                        if let Some(slot) = pages.get_mut(&key) {
                            slot.width = width;
                            slot.height = height;
                        }
                        for client in &mut clients {
                            if let Some((tl_id, xdg_id)) = client.toplevel_for_key(&key) {
                                client.send_toplevel_configure(tl_id, xdg_id, width, height);
                            }
                        }
                    }
                    BridgeCmd::PointerEnter { key, x, y } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_pointer_enter(surf, x, y);
                            }
                        }
                    }
                    BridgeCmd::PointerLeave { key } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_pointer_leave(surf);
                            }
                        }
                    }
                    BridgeCmd::PointerMotion { key, x, y } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_pointer_motion(surf, x, y);
                            }
                        }
                    }
                    BridgeCmd::PointerButton {
                        key,
                        button,
                        pressed,
                        x,
                        y,
                    } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_pointer_button(surf, button, pressed, x, y);
                            }
                        }
                    }
                    BridgeCmd::PointerAxis { key, dx, dy } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_pointer_axis(surf, dx, dy);
                            }
                        }
                    }
                    BridgeCmd::KeyboardEnter { key } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_keyboard_enter(surf);
                            }
                        }
                    }
                    BridgeCmd::KeyboardLeave { key } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_keyboard_leave(surf);
                            }
                        }
                    }
                    BridgeCmd::KeyboardKey {
                        key,
                        keycode,
                        pressed,
                        mods_depressed,
                    } => {
                        for client in &mut clients {
                            if let Some(surf) = client.surface_for_key(&key) {
                                client.send_keyboard_key(surf, keycode, pressed, mods_depressed);
                            }
                        }
                    }
                }
            }
        }

        // Read and dispatch messages from connected clients.
        let mut dead = Vec::new();
        for (idx, client) in clients.iter_mut().enumerate() {
            let revents = pollfds[2 + idx].revents;
            if (revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0
                && (revents & libc::POLLIN) == 0
            {
                dead.push(idx);
                continue;
            }
            if (revents & libc::POLLIN) != 0
                && (recv_with_fds(client.fd, &mut client.read_buf, &mut client.recv_fds).is_err()
                    || !client.process_messages(&pages, &mut pending_keys))
            {
                dead.push(idx);
            }
        }
        for idx in dead.into_iter().rev() {
            clients.remove(idx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_encoder_and_decoder_roundtrip_aligned_message() {
        let mut enc = WireEncoder::new();
        let start = enc.start(7, 3);
        enc.u32(42);
        enc.string("wl_shm");
        enc.i32(-12);
        enc.fixed(10.5);
        enc.finish(start);

        let bytes = enc.into_bytes();
        assert_eq!(bytes.len() % 4, 0);
        let (obj_id, opcode, size) = decode_header(&bytes).expect("valid header");
        assert_eq!(obj_id, 7);
        assert_eq!(opcode, 3);
        assert_eq!(size as usize, bytes.len());

        let mut dec = WireDecoder::new(&bytes[8..]);
        assert_eq!(dec.u32(), Some(42));
        assert_eq!(dec.string().as_deref(), Some("wl_shm"));
        assert_eq!(dec.i32(), Some(-12));
        assert_eq!(dec.i32(), Some((10.5 * 256.0) as i32));
    }

    #[test]
    fn convert_shm_handles_argb8888_and_xrgb8888_with_stride_and_offset() {
        // 2x2 image with offset=4, stride=12 (4 bytes padding per row).
        let mut raw = vec![0u8; 4 + 12 * 2];
        // Row 0 pixels: [B, G, R, A/X]
        raw[4..12].copy_from_slice(&[10, 20, 30, 0, 40, 50, 60, 128]);
        // Row 1 pixels
        raw[16..24].copy_from_slice(&[70, 80, 90, 64, 100, 110, 120, 255]);

        let argb =
            convert_shm_to_bgra(&raw, 4, 2, 2, 12, WL_SHM_FORMAT_ARGB8888).expect("valid argb8888");
        assert_eq!(
            argb,
            vec![
                10, 20, 30, 0, 40, 50, 60, 128, 70, 80, 90, 64, 100, 110, 120, 255
            ]
        );

        let xrgb =
            convert_shm_to_bgra(&raw, 4, 2, 2, 12, WL_SHM_FORMAT_XRGB8888).expect("valid xrgb8888");
        assert_eq!(
            xrgb,
            vec![
                10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 255
            ]
        );

        // Out-of-bounds stride / unknown format rejected.
        assert!(convert_shm_to_bgra(&raw, 4, 2, 2, 4, WL_SHM_FORMAT_ARGB8888).is_none());
        assert!(convert_shm_to_bgra(&raw, 4, 2, 2, 12, 99).is_none());
    }

    #[test]
    fn keystroke_maps_ascii_and_navigation_keys() {
        let ks_a = Keystroke {
            key: "a".into(),
            key_char: Some("a".into()),
            modifiers: Modifiers::default(),
        };
        assert_eq!(keystroke_to_evdev(&ks_a), Some((30, false)));

        let ks_at = Keystroke {
            key: "2".into(),
            key_char: Some("@".into()),
            modifiers: Modifiers {
                shift: true,
                ..Default::default()
            },
        };
        assert_eq!(keystroke_to_evdev(&ks_at), Some((3, true)));

        let ks_enter = Keystroke {
            key: "enter".into(),
            key_char: None,
            modifiers: Modifiers::default(),
        };
        assert_eq!(keystroke_to_evdev(&ks_enter), Some((28, false)));
    }
}
