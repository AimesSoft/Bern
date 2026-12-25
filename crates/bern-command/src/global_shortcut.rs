//! System-wide global keyboard shortcuts that fire even while no application
//! window has focus.
//!
//! Supported on desktop systems:
//! - **Windows**: Win32 `RegisterHotKey` / `UnregisterHotKey` on a dedicated
//!   message-loop thread (no elevated privileges or low-level keyboard hook).
//! - **macOS**: Carbon `RegisterEventHotKey` / `UnregisterEventHotKey` on the
//!   main event target (no Accessibility permission required).
//! - **Linux (X11)**: runtime-loaded `libX11.so.6` `XGrabKey` / `XUngrabKey`
//!   when running under an X11 session (`DISPLAY` set and `WAYLAND_DISPLAY`
//!   unset).
//!
//! Other hosts (mobile, television, watch, Web, and pure Wayland sessions)
//! report [`supported`] as `false` and treat calls as harmless no-ops.
//!
//! Every Bern frontend automatically calls [`set_suspended`] while a
//! `ShortcutInput` is recording a new key combination, so pressing an
//! already-bound global shortcut records it instead of firing its action.

use crate::wake::Waker;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

/// A binding registered with the operating system so it fires even while
/// no application window is focused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    /// Application-defined identifier returned by [`take_triggered`] when
    /// the user presses this shortcut.
    pub id: String,
    /// Shortcut in Bern's canonical syntax (`"cmd+alt+p"`, `"ctrl+alt+right"`).
    /// Must include at least one modifier key (`cmd`, `ctrl`, `alt`, or `shift`).
    pub keys: String,
}

/// Reason a global shortcut could not be registered with the operating system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// The shortcut syntax is invalid or lacks a required modifier key.
    Invalid {
        id: String,
        keys: String,
        message: String,
    },
    /// Another application or the operating system already owns this shortcut.
    Taken { id: String, keys: String },
    /// Registration failed on this host for an OS-specific reason.
    Unavailable {
        id: String,
        keys: String,
        message: String,
    },
}

/// A validated, normalized binding ready for an OS backend.
#[derive(Clone, Debug, PartialEq, Eq)]
struct ParsedBinding {
    id: String,
    keys: String,
    cmd: bool,
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

/// Desired bindings and suspension flag. This lock is ALWAYS held strictly for
/// in-memory reads/writes and NEVER held across OS calls, thread joins, or
/// cross-thread dispatches, preventing any AB-BA deadlock with platform workers
/// or main-thread event handlers.
#[derive(Default)]
struct State {
    desired: Vec<ParsedBinding>,
    suspended: bool,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));
static WAKER: LazyLock<Mutex<Option<Waker>>> = LazyLock::new(|| Mutex::new(None));
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static TRIGGERED: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Whether this platform supports registering system-wide global shortcuts.
pub fn supported() -> bool {
    platform::supported()
}

/// Whether `keys` is a valid global shortcut (valid Bern shortcut syntax
/// containing at least one modifier key).
pub fn parse_global_shortcut(keys: &str) -> Result<String, String> {
    let normal = bern_protocol::shortcut::parse_shortcut(keys)?;
    if !normal.contains('+') {
        return Err(
            "a global shortcut must include a modifier key (cmd, ctrl, alt or shift)".into(),
        );
    }
    Ok(normal)
}

fn parse_binding(binding: &Binding) -> Result<ParsedBinding, RegisterError> {
    let normal =
        parse_global_shortcut(&binding.keys).map_err(|message| RegisterError::Invalid {
            id: binding.id.clone(),
            keys: binding.keys.clone(),
            message,
        })?;
    let mut parts: Vec<&str> = normal.split('+').collect();
    let key = parts.pop().unwrap_or_default().to_string();
    let cmd = parts.contains(&"cmd");
    let ctrl = parts.contains(&"ctrl");
    let alt = parts.contains(&"alt");
    let shift = parts.contains(&"shift");
    Ok(ParsedBinding {
        id: binding.id.clone(),
        keys: normal,
        cmd,
        ctrl,
        alt,
        shift,
        key,
    })
}

/// Snapshot the effective bindings that should currently be registered with
/// the OS (empty while suspended). Called on each platform's own serial
/// execution thread so concurrent updates always converge to the latest state.
#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos", target_os = "linux")),
    allow(dead_code)
)]
fn effective_snapshot() -> Vec<ParsedBinding> {
    let guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.suspended {
        Vec::new()
    } else {
        guard.desired.clone()
    }
}

fn prepare_bindings(bindings: &[Binding]) -> (Vec<ParsedBinding>, Vec<RegisterError>) {
    let mut errors = Vec::new();
    let mut parsed = Vec::with_capacity(bindings.len());
    for binding in bindings {
        if binding.keys.trim().is_empty() {
            continue;
        }
        match parse_binding(binding) {
            Ok(item) => parsed.push(item),
            Err(err) => errors.push(err),
        }
    }
    (parsed, errors)
}

fn capture_waker() {
    if let Some(waker) = crate::wake::waker() {
        *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }
}

/// Replace the active set of global shortcuts and wait for the operating
/// system to finish registering them. Passing an empty slice unregisters
/// every active global shortcut synchronously.
///
/// Captures the caller's engine waker (when available) so triggered hotkeys
/// wake the engine automatically. Returns any bindings that could not be
/// registered (including [`RegisterError::Taken`] conflicts); valid,
/// non-conflicting bindings remain active.
///
/// On macOS, operating-system registration dispatches synchronously onto the
/// main queue. Do not call `set_bindings` from the engine thread while the UI
/// main thread may be waiting on the engine (such as during startup,
/// `Engine::wake`, or synchronous command dispatch); call [`queue_bindings`]
/// on the engine thread instead, and use `set_bindings` from a background
/// worker thread when interactive conflict feedback is needed.
pub fn set_bindings(bindings: &[Binding]) -> Vec<RegisterError> {
    let (parsed, mut errors) = prepare_bindings(bindings);
    capture_waker();

    let is_suspended = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        guard.desired = parsed;
        guard.suspended
    };

    if !platform::supported() || is_suspended {
        return errors;
    }
    errors.extend(platform::sync_blocking());
    errors
}

/// Queue a replacement of the active global shortcuts without waiting for
/// the operating system to finish registering them.
///
/// Like [`set_bindings`], this captures the caller's engine waker (when
/// available) and validates shortcut syntax immediately, returning any
/// [`RegisterError::Invalid`] entries without touching the recording
/// suspension flag. Operating-system registration runs asynchronously, so
/// this function is safe to call from the engine thread during startup,
/// `Engine::wake`, or `Drop` even while the UI main thread is waiting on the
/// engine. OS-level conflicts such as [`RegisterError::Taken`] are not
/// reported.
pub fn queue_bindings(bindings: &[Binding]) -> Vec<RegisterError> {
    let (parsed, errors) = prepare_bindings(bindings);
    capture_waker();

    let should_sync = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let had_desired = !guard.desired.is_empty();
        let has_desired = !parsed.is_empty();
        guard.desired = parsed;
        !guard.suspended && (had_desired || has_desired)
    };

    if should_sync && platform::supported() {
        platform::sync_nonblocking();
    }
    errors
}

/// Unregister every active global shortcut without blocking the caller.
pub fn clear() {
    let _ = queue_bindings(&[]);
}

/// Temporarily suspend or resume active global shortcuts.
///
/// Bern frontends call this automatically while a `ShortcutInput` is recording
/// so pressing an already-bound global shortcut records the new keys instead
/// of firing its action.
pub fn set_suspended(suspended: bool) {
    let should_sync = {
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if guard.suspended == suspended {
            return;
        }
        guard.suspended = suspended;
        SUSPENDED.store(suspended, Ordering::Release);
        !guard.desired.is_empty()
    };
    if should_sync && platform::supported() {
        platform::sync_nonblocking();
    }
}

/// Whether global shortcuts are currently suspended.
pub fn is_suspended() -> bool {
    SUSPENDED.load(Ordering::Acquire)
}

/// Drain IDs of global shortcuts triggered since the last call.
pub fn take_triggered() -> Vec<String> {
    let mut queue = TRIGGERED.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *queue)
}

#[cfg_attr(
    not(any(target_os = "windows", target_os = "macos", target_os = "linux", test)),
    allow(dead_code)
)]
fn push_triggered(id: String) {
    if SUSPENDED.load(Ordering::Acquire) {
        return;
    }
    TRIGGERED.lock().unwrap_or_else(|e| e.into_inner()).push(id);
    let waker = WAKER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(waker) = waker {
        waker.wake();
    }
}

// ============================================================================
// Windows backend (Win32 RegisterHotKey / UnregisterHotKey)
// ============================================================================

#[cfg(target_os = "windows")]
mod platform {
    use super::{RegisterError, effective_snapshot, push_triggered};
    use std::collections::{HashMap, VecDeque};
    use std::sync::{Arc, LazyLock, Mutex, mpsc};
    use windows::Win32::Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, LPARAM, WPARAM};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
        UnregisterHotKey, VK_BACK, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR,
        VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP, VkKeyScanW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY,
    };

    pub(super) fn supported() -> bool {
        true
    }

    struct SyncRequest {
        reply: Option<mpsc::SyncSender<Vec<RegisterError>>>,
    }

    struct Worker {
        thread_id: u32,
        pending: Arc<Mutex<VecDeque<SyncRequest>>>,
    }

    static WORKER: LazyLock<Option<Worker>> = LazyLock::new(spawn_worker);

    fn spawn_worker() -> Option<Worker> {
        let pending = Arc::new(Mutex::new(VecDeque::<SyncRequest>::new()));
        let worker_pending = Arc::clone(&pending);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<u32>(1);

        let spawned = std::thread::Builder::new()
            .name("bern-global-shortcut".into())
            .spawn(move || {
                // Force creation of this thread's Win32 message queue before
                // exposing its thread ID to `PostThreadMessageW`.
                let mut msg = MSG::default();
                unsafe {
                    let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                }
                let tid = unsafe { GetCurrentThreadId() };
                let _ = ready_tx.send(tid);

                let mut active: HashMap<i32, String> = HashMap::new();
                loop {
                    let ret = unsafe { GetMessageW(&mut msg, None, 0, 0) };
                    if ret.0 <= 0 {
                        break;
                    }
                    match msg.message {
                        WM_APP => {
                            let requests: Vec<SyncRequest> = {
                                let mut q =
                                    worker_pending.lock().unwrap_or_else(|e| e.into_inner());
                                q.drain(..).collect()
                            };
                            if requests.is_empty() {
                                continue;
                            }
                            let errors = apply_latest(&mut active);
                            for req in requests {
                                if let Some(reply) = req.reply {
                                    let _ = reply.send(errors.clone());
                                }
                            }
                        }
                        WM_HOTKEY => {
                            let numeric_id = msg.wParam.0 as i32;
                            if let Some(id) = active.get(&numeric_id) {
                                push_triggered(id.clone());
                            }
                        }
                        _ => {}
                    }
                }
                for numeric_id in active.keys() {
                    unsafe {
                        let _ = UnregisterHotKey(None, *numeric_id);
                    }
                }
            });
        if spawned.is_err() {
            return None;
        }
        let thread_id = ready_rx.recv().ok()?;
        Some(Worker { thread_id, pending })
    }

    fn apply_latest(active: &mut HashMap<i32, String>) -> Vec<RegisterError> {
        for numeric_id in active.keys() {
            unsafe {
                let _ = UnregisterHotKey(None, *numeric_id);
            }
        }
        active.clear();
        let bindings = effective_snapshot();
        let mut errors = Vec::new();
        for (index, binding) in bindings.into_iter().enumerate() {
            let Some((vk, extra_shift)) = key_to_vk(&binding.key) else {
                errors.push(RegisterError::Invalid {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!(
                        "key `{}` is not supported as a Windows global shortcut",
                        binding.key
                    ),
                });
                continue;
            };
            let mut mods = MOD_NOREPEAT;
            if binding.cmd || binding.ctrl {
                mods |= MOD_CONTROL;
            }
            if binding.alt {
                mods |= MOD_ALT;
            }
            if binding.shift || extra_shift {
                mods |= MOD_SHIFT;
            }
            if (mods & (MOD_CONTROL | MOD_ALT | MOD_SHIFT)) == HOT_KEY_MODIFIERS(0) {
                errors.push(RegisterError::Invalid {
                    id: binding.id,
                    keys: binding.keys,
                    message: "global shortcut needs a modifier".into(),
                });
                continue;
            }
            let numeric_id = (index as i32) + 1;
            match unsafe { RegisterHotKey(None, numeric_id, mods, vk) } {
                Ok(()) => {
                    active.insert(numeric_id, binding.id);
                }
                Err(err) => {
                    if err.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() {
                        errors.push(RegisterError::Taken {
                            id: binding.id,
                            keys: binding.keys,
                        });
                    } else {
                        errors.push(RegisterError::Unavailable {
                            id: binding.id,
                            keys: binding.keys,
                            message: err.message(),
                        });
                    }
                }
            }
        }
        errors
    }

    fn unavailable_for_snapshot(message: &str) -> Vec<RegisterError> {
        effective_snapshot()
            .into_iter()
            .map(|b| RegisterError::Unavailable {
                id: b.id,
                keys: b.keys,
                message: message.into(),
            })
            .collect()
    }

    pub(super) fn sync_blocking() -> Vec<RegisterError> {
        let Some(worker) = WORKER.as_ref() else {
            return unavailable_for_snapshot("global shortcut worker failed to start");
        };
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        worker
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(SyncRequest {
                reply: Some(reply_tx),
            });
        if unsafe { PostThreadMessageW(worker.thread_id, WM_APP, WPARAM(0), LPARAM(0)) }.is_err() {
            return unavailable_for_snapshot("failed to notify global shortcut worker");
        }
        reply_rx.recv().unwrap_or_default()
    }

    pub(super) fn sync_nonblocking() {
        let Some(worker) = WORKER.as_ref() else {
            return;
        };
        worker
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(SyncRequest { reply: None });
        let _ = unsafe { PostThreadMessageW(worker.thread_id, WM_APP, WPARAM(0), LPARAM(0)) };
    }

    /// Map a Bern key name to `(vk, requires_shift)`. Characters that depend
    /// on Ctrl/AltGr in the active keyboard layout are rejected rather than
    /// silently binding a different base key.
    fn key_to_vk(key: &str) -> Option<(u32, bool)> {
        match key {
            "space" => Some((u32::from(VK_SPACE.0), false)),
            "escape" => Some((u32::from(VK_ESCAPE.0), false)),
            "return" => Some((u32::from(VK_RETURN.0), false)),
            "tab" => Some((u32::from(VK_TAB.0), false)),
            "delete" => Some((u32::from(VK_BACK.0), false)),
            "up" => Some((u32::from(VK_UP.0), false)),
            "down" => Some((u32::from(VK_DOWN.0), false)),
            "left" => Some((u32::from(VK_LEFT.0), false)),
            "right" => Some((u32::from(VK_RIGHT.0), false)),
            "home" => Some((u32::from(VK_HOME.0), false)),
            "end" => Some((u32::from(VK_END.0), false)),
            "pageup" => Some((u32::from(VK_PRIOR.0), false)),
            "pagedown" => Some((u32::from(VK_NEXT.0), false)),
            other => {
                let mut chars = other.chars();
                let ch = chars.next()?;
                if chars.next().is_some() {
                    return None;
                }
                if ch.is_ascii_lowercase() {
                    return Some(((ch as u32) - ('a' as u32) + 0x41, false));
                }
                if ch.is_ascii_digit() {
                    return Some((ch as u32, false));
                }
                let scan = unsafe { VkKeyScanW(ch as u16) };
                if scan == -1 {
                    return None;
                }
                let raw = scan as u16;
                let vk = u32::from(raw & 0xFF);
                let shift_state = (raw >> 8) & 0xFF;
                // Bit 0 is Shift; bits 1..=2 are Ctrl/Alt (AltGr), which cannot
                // be represented without altering user modifiers.
                if (shift_state & !1) != 0 {
                    return None;
                }
                Some((vk, (shift_state & 1) != 0))
            }
        }
    }
}

// ============================================================================
// macOS backend (Carbon HIToolbox RegisterEventHotKey)
// ============================================================================

#[cfg(target_os = "macos")]
mod platform {
    use super::{RegisterError, effective_snapshot, push_triggered};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::{LazyLock, Mutex};

    type OSStatus = i32;
    type EventTargetRef = *mut c_void;
    type EventHandlerCallRef = *mut c_void;
    type EventHandlerRef = *mut c_void;
    type EventRef = *mut c_void;
    type EventHotKeyRef = *mut c_void;
    type EventHandlerUPP =
        unsafe extern "C" fn(EventHandlerCallRef, EventRef, *mut c_void) -> OSStatus;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct EventHotKeyID {
        signature: u32,
        id: u32,
    }

    const K_EVENT_CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
    const K_EVENT_HOT_KEY_PRESSED: u32 = 5;
    const K_EVENT_PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const TYPE_EVENT_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
    const HOT_KEY_SIGNATURE: u32 = u32::from_be_bytes(*b"BERN");
    const EVENT_HOT_KEY_EXISTS_ERR: OSStatus = -9878;
    const EVENT_NOT_HANDLED_ERR: OSStatus = -9874;
    const CMD_KEY: u32 = 1 << 8;
    const SHIFT_KEY: u32 = 1 << 9;
    const OPTION_KEY: u32 = 1 << 11;
    const CONTROL_KEY: u32 = 1 << 12;

    // Carbon `ItemCount` and `ByteCount` are `unsigned long` (`usize` on 64-bit macOS).
    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> EventTargetRef;
        fn InstallEventHandler(
            in_target: EventTargetRef,
            in_handler: EventHandlerUPP,
            in_num_types: usize,
            in_list: *const EventTypeSpec,
            in_user_data: *mut c_void,
            out_ref: *mut EventHandlerRef,
        ) -> OSStatus;
        fn GetEventParameter(
            in_event: EventRef,
            in_name: u32,
            in_desired_type: u32,
            out_actual_type: *mut u32,
            in_buffer_size: usize,
            out_actual_size: *mut usize,
            out_data: *mut c_void,
        ) -> OSStatus;
        fn RegisterEventHotKey(
            in_hot_key_code: u32,
            in_hot_key_modifiers: u32,
            in_hot_key_id: EventHotKeyID,
            in_target: EventTargetRef,
            in_options: u32,
            out_ref: *mut EventHotKeyRef,
        ) -> OSStatus;
        fn UnregisterEventHotKey(in_hot_key: EventHotKeyRef) -> OSStatus;
    }

    unsafe extern "C" {
        fn pthread_main_np() -> libc::c_int;
    }

    struct Registered {
        raw: usize,
        id: String,
    }

    #[derive(Default)]
    struct MacState {
        handler_installed: bool,
        active: HashMap<u32, Registered>,
    }

    static MAC_STATE: LazyLock<Mutex<MacState>> = LazyLock::new(|| Mutex::new(MacState::default()));

    pub(super) fn supported() -> bool {
        true
    }

    unsafe extern "C" fn hot_key_handler(
        _next: EventHandlerCallRef,
        event: EventRef,
        _user_data: *mut c_void,
    ) -> OSStatus {
        let mut hk_id = EventHotKeyID::default();
        let status = unsafe {
            GetEventParameter(
                event,
                K_EVENT_PARAM_DIRECT_OBJECT,
                TYPE_EVENT_HOT_KEY_ID,
                ptr::null_mut(),
                std::mem::size_of::<EventHotKeyID>(),
                ptr::null_mut(),
                (&mut hk_id as *mut EventHotKeyID).cast::<c_void>(),
            )
        };
        if status != 0 || hk_id.signature != HOT_KEY_SIGNATURE {
            return EVENT_NOT_HANDLED_ERR;
        }
        let triggered = MAC_STATE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active
            .get(&hk_id.id)
            .map(|entry| entry.id.clone());
        if let Some(id) = triggered {
            push_triggered(id);
            0
        } else {
            EVENT_NOT_HANDLED_ERR
        }
    }

    fn apply_latest_on_main() -> Vec<RegisterError> {
        let bindings = effective_snapshot();
        let mut state = MAC_STATE.lock().unwrap_or_else(|e| e.into_inner());
        let target = unsafe { GetApplicationEventTarget() };
        if target.is_null() {
            return bindings
                .into_iter()
                .map(|b| RegisterError::Unavailable {
                    id: b.id,
                    keys: b.keys,
                    message: "macOS application event target is unavailable".into(),
                })
                .collect();
        }
        if !state.handler_installed && !bindings.is_empty() {
            let spec = EventTypeSpec {
                event_class: K_EVENT_CLASS_KEYBOARD,
                event_kind: K_EVENT_HOT_KEY_PRESSED,
            };
            let mut handler_ref: EventHandlerRef = ptr::null_mut();
            let status = unsafe {
                InstallEventHandler(
                    target,
                    hot_key_handler,
                    1,
                    &spec,
                    ptr::null_mut(),
                    &mut handler_ref,
                )
            };
            if status == 0 {
                state.handler_installed = true;
            } else {
                return bindings
                    .into_iter()
                    .map(|b| RegisterError::Unavailable {
                        id: b.id,
                        keys: b.keys,
                        message: format!("InstallEventHandler failed ({status})"),
                    })
                    .collect();
            }
        }

        for (_, entry) in state.active.drain() {
            if entry.raw != 0 {
                unsafe {
                    let _ = UnregisterEventHotKey(entry.raw as EventHotKeyRef);
                }
            }
        }

        let mut errors = Vec::new();
        for (index, binding) in bindings.into_iter().enumerate() {
            let Some(code) = key_to_carbon(&binding.key) else {
                errors.push(RegisterError::Invalid {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!(
                        "key `{}` is not supported as a macOS global shortcut",
                        binding.key
                    ),
                });
                continue;
            };
            let mut mods = 0u32;
            if binding.cmd {
                mods |= CMD_KEY;
            }
            if binding.ctrl {
                mods |= CONTROL_KEY;
            }
            if binding.alt {
                mods |= OPTION_KEY;
            }
            if binding.shift {
                mods |= SHIFT_KEY;
            }
            let numeric_id = (index as u32) + 1;
            let hk_id = EventHotKeyID {
                signature: HOT_KEY_SIGNATURE,
                id: numeric_id,
            };
            let mut hk_ref: EventHotKeyRef = ptr::null_mut();
            let status = unsafe { RegisterEventHotKey(code, mods, hk_id, target, 0, &mut hk_ref) };
            if status == 0 && !hk_ref.is_null() {
                state.active.insert(
                    numeric_id,
                    Registered {
                        raw: hk_ref as usize,
                        id: binding.id,
                    },
                );
            } else if status == EVENT_HOT_KEY_EXISTS_ERR {
                errors.push(RegisterError::Taken {
                    id: binding.id,
                    keys: binding.keys,
                });
            } else {
                errors.push(RegisterError::Unavailable {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!("RegisterEventHotKey failed ({status})"),
                });
            }
        }
        errors
    }

    pub(super) fn sync_blocking() -> Vec<RegisterError> {
        if unsafe { pthread_main_np() != 0 } {
            apply_latest_on_main()
        } else {
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            dispatch2::DispatchQueue::main().exec_sync(move || {
                let _ = tx.send(apply_latest_on_main());
            });
            rx.recv().unwrap_or_default()
        }
    }

    pub(super) fn sync_nonblocking() {
        if unsafe { pthread_main_np() != 0 } {
            let _ = apply_latest_on_main();
        } else {
            dispatch2::DispatchQueue::main().exec_async(|| {
                let _ = apply_latest_on_main();
            });
        }
    }

    fn key_to_carbon(key: &str) -> Option<u32> {
        match key {
            "a" => Some(0x00),
            "s" => Some(0x01),
            "d" => Some(0x02),
            "f" => Some(0x03),
            "h" => Some(0x04),
            "g" => Some(0x05),
            "z" => Some(0x06),
            "x" => Some(0x07),
            "c" => Some(0x08),
            "v" => Some(0x09),
            "b" => Some(0x0B),
            "q" => Some(0x0C),
            "w" => Some(0x0D),
            "e" => Some(0x0E),
            "r" => Some(0x0F),
            "y" => Some(0x10),
            "t" => Some(0x11),
            "1" => Some(0x12),
            "2" => Some(0x13),
            "3" => Some(0x14),
            "4" => Some(0x15),
            "6" => Some(0x16),
            "5" => Some(0x17),
            "=" => Some(0x18),
            "9" => Some(0x19),
            "7" => Some(0x1A),
            "-" => Some(0x1B),
            "8" => Some(0x1C),
            "0" => Some(0x1D),
            "]" => Some(0x1E),
            "o" => Some(0x1F),
            "u" => Some(0x20),
            "[" => Some(0x21),
            "i" => Some(0x22),
            "p" => Some(0x23),
            "return" => Some(0x24),
            "l" => Some(0x25),
            "j" => Some(0x26),
            "'" => Some(0x27),
            "k" => Some(0x28),
            ";" => Some(0x29),
            "\\" => Some(0x2A),
            "," => Some(0x2B),
            "/" => Some(0x2C),
            "n" => Some(0x2D),
            "m" => Some(0x2E),
            "." => Some(0x2F),
            "tab" => Some(0x30),
            "space" => Some(0x31),
            "`" => Some(0x32),
            "delete" => Some(0x33),
            "escape" => Some(0x35),
            "home" => Some(0x73),
            "pageup" => Some(0x74),
            "end" => Some(0x77),
            "pagedown" => Some(0x79),
            "left" => Some(0x7B),
            "right" => Some(0x7C),
            "down" => Some(0x7D),
            "up" => Some(0x7E),
            _ => None,
        }
    }
}

// ============================================================================
// Linux X11 backend (runtime-loaded libX11.so.6 XGrabKey)
// ============================================================================

#[cfg(target_os = "linux")]
mod platform {
    use super::{RegisterError, effective_snapshot, push_triggered};
    use std::collections::VecDeque;
    use std::ffi::{CString, c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use std::ptr;
    use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
    use std::sync::{Arc, LazyLock, Mutex, mpsc};

    type Display = c_void;
    type Window = c_ulong;
    type KeySym = c_ulong;
    type KeyCode = u8;

    const SHIFT_MASK: c_uint = 1 << 0;
    const LOCK_MASK: c_uint = 1 << 1;
    const CONTROL_MASK: c_uint = 1 << 2;
    const MOD1_MASK: c_uint = 1 << 3;
    const MOD2_MASK: c_uint = 1 << 4;
    const GRAB_MODE_ASYNC: c_int = 1;
    const KEY_PRESS: c_int = 2;
    const BAD_ACCESS: u8 = 10;
    const LOCK_COMBOS: [c_uint; 4] = [0, LOCK_MASK, MOD2_MASK, LOCK_MASK | MOD2_MASK];

    #[repr(C)]
    struct XKeyEvent {
        kind: c_int,
        serial: c_ulong,
        send_event: c_int,
        display: *mut Display,
        window: Window,
        root: Window,
        subwindow: Window,
        time: c_ulong,
        x: c_int,
        y: c_int,
        x_root: c_int,
        y_root: c_int,
        state: c_uint,
        keycode: c_uint,
        same_screen: c_int,
    }

    #[repr(C)]
    union XEvent {
        kind: c_int,
        key: std::mem::ManuallyDrop<XKeyEvent>,
        pad: [c_long; 24],
    }

    #[repr(C)]
    struct XErrorEvent {
        kind: c_int,
        display: *mut Display,
        resource_id: c_ulong,
        serial: c_ulong,
        error_code: u8,
        request_code: u8,
        minor_code: u8,
    }

    type ErrorHandler = unsafe extern "C" fn(*mut Display, *mut XErrorEvent) -> c_int;

    struct X11Api {
        open_display: unsafe extern "C" fn(*const c_char) -> *mut Display,
        close_display: unsafe extern "C" fn(*mut Display) -> c_int,
        default_root_window: unsafe extern "C" fn(*mut Display) -> Window,
        connection_number: unsafe extern "C" fn(*mut Display) -> c_int,
        string_to_keysym: unsafe extern "C" fn(*const c_char) -> KeySym,
        keysym_to_keycode: unsafe extern "C" fn(*mut Display, KeySym) -> KeyCode,
        grab_key:
            unsafe extern "C" fn(*mut Display, c_int, c_uint, Window, c_int, c_int, c_int) -> c_int,
        ungrab_key: unsafe extern "C" fn(*mut Display, c_int, c_uint, Window) -> c_int,
        sync: unsafe extern "C" fn(*mut Display, c_int) -> c_int,
        pending: unsafe extern "C" fn(*mut Display) -> c_int,
        next_event: unsafe extern "C" fn(*mut Display, *mut XEvent) -> c_int,
        set_error_handler: unsafe extern "C" fn(Option<ErrorHandler>) -> Option<ErrorHandler>,
    }

    static X11_API: LazyLock<Option<X11Api>> = LazyLock::new(load_x11);
    static ACTIVE_DISPLAY: AtomicUsize = AtomicUsize::new(0);
    static LAST_X_ERROR: AtomicU8 = AtomicU8::new(0);
    static PREV_X_HANDLER: LazyLock<Mutex<Option<ErrorHandler>>> =
        LazyLock::new(|| Mutex::new(None));

    unsafe extern "C" fn capture_x_error(dpy: *mut Display, err: *mut XErrorEvent) -> c_int {
        let expected = ACTIVE_DISPLAY.load(Ordering::Acquire);
        if !err.is_null() && expected != 0 && (dpy as usize) == expected {
            LAST_X_ERROR.store(unsafe { (*err).error_code }, Ordering::Release);
            return 0;
        }
        let prev = *PREV_X_HANDLER.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(handler) = prev {
            unsafe { handler(dpy, err) }
        } else {
            0
        }
    }

    fn load_x11() -> Option<X11Api> {
        let lib_name = CString::new("libX11.so.6").ok()?;
        let handle = unsafe { libc::dlopen(lib_name.as_ptr(), libc::RTLD_LAZY | libc::RTLD_LOCAL) };
        if handle.is_null() {
            return None;
        }
        unsafe fn sym<T>(handle: *mut c_void, name: &str) -> Option<T> {
            let c_name = CString::new(name).ok()?;
            let ptr = unsafe { libc::dlsym(handle, c_name.as_ptr()) };
            if ptr.is_null() {
                None
            } else {
                Some(unsafe { std::mem::transmute_copy(&ptr) })
            }
        }
        unsafe {
            Some(X11Api {
                open_display: sym(handle, "XOpenDisplay")?,
                close_display: sym(handle, "XCloseDisplay")?,
                default_root_window: sym(handle, "XDefaultRootWindow")?,
                connection_number: sym(handle, "XConnectionNumber")?,
                string_to_keysym: sym(handle, "XStringToKeysym")?,
                keysym_to_keycode: sym(handle, "XKeysymToKeycode")?,
                grab_key: sym(handle, "XGrabKey")?,
                ungrab_key: sym(handle, "XUngrabKey")?,
                sync: sym(handle, "XSync")?,
                pending: sym(handle, "XPending")?,
                next_event: sym(handle, "XNextEvent")?,
                set_error_handler: sym(handle, "XSetErrorHandler")?,
            })
        }
    }

    fn is_x11_session() -> bool {
        let has_display = std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty());
        let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        has_display && !has_wayland
    }

    pub(super) fn supported() -> bool {
        is_x11_session() && X11_API.is_some()
    }

    struct SyncRequest {
        reply: Option<mpsc::SyncSender<Vec<RegisterError>>>,
    }

    struct Worker {
        wake_fd: c_int,
        pending: Arc<Mutex<VecDeque<SyncRequest>>>,
    }

    static WORKER: LazyLock<Option<Worker>> = LazyLock::new(spawn_worker);

    fn spawn_worker() -> Option<Worker> {
        if !supported() {
            return None;
        }
        let api = X11_API.as_ref()?;
        let mut fds = [0 as c_int; 2];
        if unsafe { libc::pipe(fds.as_mut_ptr()) } != 0 {
            return None;
        }
        let (read_fd, write_fd) = (fds[0], fds[1]);
        let pending = Arc::new(Mutex::new(VecDeque::<SyncRequest>::new()));
        let worker_pending = Arc::clone(&pending);
        let (ready_tx, ready_rx) = mpsc::sync_channel::<bool>(1);

        let spawned = std::thread::Builder::new()
            .name("bern-global-shortcut".into())
            .spawn(move || {
                let dpy = unsafe { (api.open_display)(ptr::null()) };
                if dpy.is_null() {
                    let _ = ready_tx.send(false);
                    unsafe {
                        libc::close(read_fd);
                    }
                    return;
                }
                let root = unsafe { (api.default_root_window)(dpy) };
                let x_fd = unsafe { (api.connection_number)(dpy) };
                let _ = ready_tx.send(true);

                let mut active: Vec<(KeyCode, c_uint, String)> = Vec::new();
                let mut pollfds = [
                    libc::pollfd {
                        fd: x_fd,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                    libc::pollfd {
                        fd: read_fd,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                ];

                loop {
                    let ready = unsafe { libc::poll(pollfds.as_mut_ptr(), 2, -1) };
                    if ready < 0 {
                        let err = std::io::Error::last_os_error();
                        if err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        break;
                    }
                    if (pollfds[1].revents & libc::POLLIN) != 0 {
                        let mut buf = [0u8; 64];
                        unsafe {
                            let _ = libc::read(read_fd, buf.as_mut_ptr().cast(), buf.len());
                        }
                        let requests: Vec<SyncRequest> = {
                            let mut q = worker_pending.lock().unwrap_or_else(|e| e.into_inner());
                            q.drain(..).collect()
                        };
                        if !requests.is_empty() {
                            let errors = apply_latest(api, dpy, root, &mut active);
                            for req in requests {
                                if let Some(reply) = req.reply {
                                    let _ = reply.send(errors.clone());
                                }
                            }
                        }
                    }
                    while unsafe { (api.pending)(dpy) } > 0 {
                        let mut event = XEvent { pad: [0; 24] };
                        unsafe {
                            (api.next_event)(dpy, &mut event);
                        }
                        if unsafe { event.kind } == KEY_PRESS {
                            let ke = unsafe { &*event.key };
                            let cleaned = ke.state & (SHIFT_MASK | CONTROL_MASK | MOD1_MASK);
                            if let Some((_, _, id)) = active.iter().find(|(code, mask, _)| {
                                u32::from(*code) == ke.keycode && *mask == cleaned
                            }) {
                                push_triggered(id.clone());
                            }
                        }
                    }
                }
                for (code, mask, _) in active.drain(..) {
                    for extra in LOCK_COMBOS {
                        unsafe {
                            (api.ungrab_key)(dpy, c_int::from(code), mask | extra, root);
                        }
                    }
                }
                unsafe {
                    (api.close_display)(dpy);
                    libc::close(read_fd);
                }
            });
        if spawned.is_err() {
            unsafe {
                libc::close(read_fd);
                libc::close(write_fd);
            }
            return None;
        }
        if !ready_rx.recv().unwrap_or(false) {
            unsafe {
                libc::close(write_fd);
            }
            return None;
        }
        Some(Worker {
            wake_fd: write_fd,
            pending,
        })
    }

    fn apply_latest(
        api: &X11Api,
        dpy: *mut Display,
        root: Window,
        active: &mut Vec<(KeyCode, c_uint, String)>,
    ) -> Vec<RegisterError> {
        for (code, mask, _) in active.drain(..) {
            for extra in LOCK_COMBOS {
                unsafe {
                    (api.ungrab_key)(dpy, c_int::from(code), mask | extra, root);
                }
            }
        }
        let bindings = effective_snapshot();
        let mut errors = Vec::new();
        for binding in bindings {
            let Some(sym_name) = key_to_x11_name(&binding.key) else {
                errors.push(RegisterError::Invalid {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!(
                        "key `{}` is not supported as an X11 global shortcut",
                        binding.key
                    ),
                });
                continue;
            };
            let Ok(c_sym) = CString::new(sym_name) else {
                continue;
            };
            let keysym = unsafe { (api.string_to_keysym)(c_sym.as_ptr()) };
            let code = unsafe { (api.keysym_to_keycode)(dpy, keysym) };
            if keysym == 0 || code == 0 {
                errors.push(RegisterError::Invalid {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!(
                        "key `{}` could not be mapped on this keyboard layout",
                        binding.key
                    ),
                });
                continue;
            }
            let mut mask = 0u32;
            if binding.cmd || binding.ctrl {
                mask |= CONTROL_MASK;
            }
            if binding.alt {
                mask |= MOD1_MASK;
            }
            if binding.shift {
                mask |= SHIFT_MASK;
            }
            ACTIVE_DISPLAY.store(dpy as usize, Ordering::Release);
            let prev = unsafe { (api.set_error_handler)(Some(capture_x_error)) };
            *PREV_X_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = prev;

            let mut grabbed_combos: Vec<c_uint> = Vec::with_capacity(LOCK_COMBOS.len());
            let mut failed_err = 0u8;
            for extra in LOCK_COMBOS {
                LAST_X_ERROR.store(0, Ordering::Release);
                unsafe {
                    (api.grab_key)(
                        dpy,
                        c_int::from(code),
                        mask | extra,
                        root,
                        0,
                        GRAB_MODE_ASYNC,
                        GRAB_MODE_ASYNC,
                    );
                    (api.sync)(dpy, 0);
                }
                let x_err = LAST_X_ERROR.load(Ordering::Acquire);
                if x_err != 0 {
                    failed_err = x_err;
                    break;
                }
                grabbed_combos.push(extra);
            }
            if failed_err != 0 {
                for extra in grabbed_combos {
                    unsafe {
                        (api.ungrab_key)(dpy, c_int::from(code), mask | extra, root);
                    }
                }
                unsafe {
                    (api.sync)(dpy, 0);
                }
            }
            unsafe {
                (api.set_error_handler)(prev);
            }
            *PREV_X_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = None;
            ACTIVE_DISPLAY.store(0, Ordering::Release);

            if failed_err == BAD_ACCESS {
                errors.push(RegisterError::Taken {
                    id: binding.id,
                    keys: binding.keys,
                });
            } else if failed_err != 0 {
                errors.push(RegisterError::Unavailable {
                    id: binding.id,
                    keys: binding.keys,
                    message: format!("XGrabKey failed with X11 error {failed_err}"),
                });
            } else {
                active.push((code, mask, binding.id));
            }
        }
        errors
    }

    fn unavailable_for_snapshot(message: &str) -> Vec<RegisterError> {
        effective_snapshot()
            .into_iter()
            .map(|b| RegisterError::Unavailable {
                id: b.id,
                keys: b.keys,
                message: message.into(),
            })
            .collect()
    }

    pub(super) fn sync_blocking() -> Vec<RegisterError> {
        let Some(worker) = WORKER.as_ref() else {
            return unavailable_for_snapshot("X11 global shortcut worker failed to start");
        };
        let (reply_tx, reply_rx) = mpsc::sync_channel(1);
        worker
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(SyncRequest {
                reply: Some(reply_tx),
            });
        let byte = [1u8; 1];
        unsafe {
            let _ = libc::write(worker.wake_fd, byte.as_ptr().cast(), 1);
        }
        reply_rx.recv().unwrap_or_default()
    }

    pub(super) fn sync_nonblocking() {
        let Some(worker) = WORKER.as_ref() else {
            return;
        };
        worker
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push_back(SyncRequest { reply: None });
        let byte = [1u8; 1];
        unsafe {
            let _ = libc::write(worker.wake_fd, byte.as_ptr().cast(), 1);
        }
    }

    fn key_to_x11_name(key: &str) -> Option<&'static str> {
        match key {
            "space" => Some("space"),
            "escape" => Some("Escape"),
            "return" => Some("Return"),
            "tab" => Some("Tab"),
            "delete" => Some("BackSpace"),
            "up" => Some("Up"),
            "down" => Some("Down"),
            "left" => Some("Left"),
            "right" => Some("Right"),
            "home" => Some("Home"),
            "end" => Some("End"),
            "pageup" => Some("Page_Up"),
            "pagedown" => Some("Page_Down"),
            "-" => Some("minus"),
            "=" => Some("equal"),
            "[" => Some("bracketleft"),
            "]" => Some("bracketright"),
            "\\" => Some("backslash"),
            ";" => Some("semicolon"),
            "'" => Some("apostrophe"),
            "," => Some("comma"),
            "." => Some("period"),
            "/" => Some("slash"),
            "`" => Some("grave"),
            "a" => Some("a"),
            "b" => Some("b"),
            "c" => Some("c"),
            "d" => Some("d"),
            "e" => Some("e"),
            "f" => Some("f"),
            "g" => Some("g"),
            "h" => Some("h"),
            "i" => Some("i"),
            "j" => Some("j"),
            "k" => Some("k"),
            "l" => Some("l"),
            "m" => Some("m"),
            "n" => Some("n"),
            "o" => Some("o"),
            "p" => Some("p"),
            "q" => Some("q"),
            "r" => Some("r"),
            "s" => Some("s"),
            "t" => Some("t"),
            "u" => Some("u"),
            "v" => Some("v"),
            "w" => Some("w"),
            "x" => Some("x"),
            "y" => Some("y"),
            "z" => Some("z"),
            "0" => Some("0"),
            "1" => Some("1"),
            "2" => Some("2"),
            "3" => Some("3"),
            "4" => Some("4"),
            "5" => Some("5"),
            "6" => Some("6"),
            "7" => Some("7"),
            "8" => Some("8"),
            "9" => Some("9"),
            _ => None,
        }
    }
}

// ============================================================================
// Unsupported platforms (iOS, Android, tvOS, watchOS, Web / wasm32)
// ============================================================================

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod platform {
    use super::RegisterError;

    pub(super) fn supported() -> bool {
        false
    }

    pub(super) fn sync_blocking() -> Vec<RegisterError> {
        Vec::new()
    }

    pub(super) fn sync_nonblocking() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_shortcut_requires_at_least_one_modifier() {
        assert_eq!(parse_global_shortcut("alt+cmd+p").unwrap(), "cmd+alt+p");
        assert_eq!(
            parse_global_shortcut("Ctrl + Alt + Right").unwrap(),
            "ctrl+alt+right"
        );
        assert!(parse_global_shortcut("space").is_err());
        assert!(parse_global_shortcut("k").is_err());
        assert!(parse_global_shortcut("").is_err());
        assert!(parse_global_shortcut("hyper+p").is_err());
    }

    #[test]
    fn parse_binding_extracts_modifiers_and_key() {
        let parsed = parse_binding(&Binding {
            id: "play".into(),
            keys: "Shift + Alt + Cmd + Space".into(),
        })
        .unwrap();
        assert_eq!(parsed.id, "play");
        assert_eq!(parsed.keys, "cmd+alt+shift+space");
        assert!(parsed.cmd);
        assert!(!parsed.ctrl);
        assert!(parsed.alt);
        assert!(parsed.shift);
        assert_eq!(parsed.key, "space");
    }

    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn push_triggered_respects_suspension_and_drains_cleanly() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_triggered();
        SUSPENDED.store(false, Ordering::Release);
        push_triggered("a".into());
        push_triggered("b".into());
        assert_eq!(take_triggered(), vec!["a", "b"]);
        assert!(take_triggered().is_empty());

        SUSPENDED.store(true, Ordering::Release);
        push_triggered("ignored".into());
        assert!(take_triggered().is_empty());
        SUSPENDED.store(false, Ordering::Release);
    }

    #[test]
    fn queue_bindings_validates_syntax_and_preserves_suspension() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_suspended(true);
        assert!(is_suspended());

        let errors = queue_bindings(&[
            Binding {
                id: "play".into(),
                keys: "cmd+alt+p".into(),
            },
            Binding {
                id: "bad".into(),
                keys: "space".into(),
            },
        ]);
        assert_eq!(errors.len(), 1);
        assert!(matches!(
            &errors[0],
            RegisterError::Invalid { id, .. } if id == "bad"
        ));
        assert!(is_suspended());
        assert!(effective_snapshot().is_empty());

        {
            let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
            assert_eq!(state.desired.len(), 1);
            assert_eq!(state.desired[0].id, "play");
            assert_eq!(state.desired[0].keys, "cmd+alt+p");
        }

        clear();
        assert!(is_suspended());
        assert!(
            STATE
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .desired
                .is_empty()
        );

        set_suspended(false);
        assert!(!is_suspended());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn queue_bindings_and_clear_never_wait_for_main_queue() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_suspended(false);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let errors = queue_bindings(&[Binding {
                id: "play".into(),
                keys: "cmd+alt+p".into(),
            }]);
            clear();
            let _ = tx.send((errors.is_empty(), is_suspended()));
        });
        let (no_errors, suspended) = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("queue_bindings or clear blocked waiting for main queue");
        assert!(no_errors);
        assert!(!suspended);
    }

    #[test]
    fn worker_updates_preserve_waker_captured_on_engine_thread() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_triggered();
        set_suspended(true);

        let woken = std::sync::Arc::new(AtomicBool::new(false));
        let woken_flag = std::sync::Arc::clone(&woken);
        let engine_waker = crate::wake::Waker::new(move || {
            woken_flag.store(true, Ordering::Release);
            true
        });
        {
            let _entered = crate::wake::enter(&engine_waker);
            let _ = queue_bindings(&[]);
        }

        // Subsequent updates on a worker thread (without a thread-local waker)
        // must keep the engine waker intact so triggered hotkeys still wake it.
        std::thread::spawn(|| {
            let _ = set_bindings(&[Binding {
                id: "play".into(),
                keys: "cmd+alt+p".into(),
            }]);
            clear();
        })
        .join()
        .expect("worker thread panicked");

        set_suspended(false);
        push_triggered("play".into());
        assert_eq!(take_triggered(), vec!["play"]);
        assert!(woken.load(Ordering::Acquire));
        *WAKER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}
