//! System default audio output device change notifications.
//!
//! Desktop operating systems switch the default audio output device when users
//! plug in or disconnect headphones, Bluetooth headsets, HDMI monitors, or USB
//! DACs, or change the output device in system settings. Audio playback
//! backends often need to rebuild or re-route their output stream when this
//! happens.
//!
//! Engines and audio threads can consume changes in three ways:
//! - Call [`subscribe`] to receive low-latency direct callbacks as soon as a
//!   debounced change settles (without waiting for the UI or engine loop).
//!   Dropping the returned [`Subscription`] unregisters the callback.
//! - Call [`watch`] and drain [`take_changes`] inside the engine's `wake`
//!   hook; changes automatically wake the engine that last called [`watch`]
//!   or [`take_changes`].
//! - Poll [`generation`] lock-free from an audio thread to detect whether a
//!   new output change occurred since the last check.
//!
//! Native OS listeners run on macOS (CoreAudio), Windows (MMDevice /
//! `IMMNotificationClient`), and Linux (dynamically loaded `libpulse.so.0`
//! for PulseAudio and PipeWire-Pulse). Other platforms provide a lightweight
//! no-op watcher while keeping [`notify_from_host`], [`subscribe`],
//! [`take_changes`], and [`generation`] functional.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Condvar, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::time::{Duration, Instant};

/// Why an audio output notification was emitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeReason {
    /// The system's default audio output device changed (or all outputs were
    /// removed, in which case `device_id` is `None`).
    DefaultDeviceChanged,
    /// An audio output device was added, removed, or changed state without
    /// changing the default output device.
    DeviceListChanged,
}

/// A debounced system audio output device change event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputChange {
    /// Platform-specific device identifier (CoreAudio UID on macOS, MMDevice
    /// endpoint ID on Windows, PulseAudio/PipeWire sink name on Linux), if
    /// available.
    pub device_id: Option<String>,
    /// Human-readable device name when reported by the platform.
    pub device_name: Option<String>,
    /// Whether the default output switched or only the device list changed.
    pub reason: ChangeReason,
}

type SubscriberCallback = Arc<dyn Fn(&OutputChange) + Send + Sync>;

/// Keeps an audio output change callback registered until dropped.
pub struct Subscription {
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let mut subscribers = SUBSCRIBERS.lock().unwrap_or_else(|e| e.into_inner());
        subscribers.retain(|(id, _)| *id != self.id);
    }
}

/// Maximum queued events retained for [`take_changes`] so apps that only use
/// [`subscribe`] or [`generation`] never accumulate unbounded memory.
const MAX_PENDING_CHANGES: usize = 256;

/// Trailing debounce window for collapsing rapid OS notification bursts
/// (for example Bluetooth headset profile switches or HDMI hot-plug).
#[cfg(not(target_arch = "wasm32"))]
const DEBOUNCE_WINDOW: Duration = Duration::from_millis(180);

/// Upper bound on coalescing delay so continuous driver chatter cannot starve
/// notifications indefinitely.
#[cfg(not(target_arch = "wasm32"))]
const MAX_DEBOUNCE_WINDOW: Duration = Duration::from_millis(600);

static WATCH_ONCE: Once = Once::new();
static GENERATION: AtomicU64 = AtomicU64::new(0);
static NEXT_SUBSCRIBER: AtomicU64 = AtomicU64::new(1);
static CHANGES: Mutex<VecDeque<OutputChange>> = Mutex::new(VecDeque::new());
static SUBSCRIBERS: Mutex<Vec<(u64, SubscriberCallback)>> = Mutex::new(Vec::new());
/// The engine that last called [`watch`] or [`take_changes`], woken on each
/// debounced change from any thread.
static TAKER: Mutex<Option<crate::wake::Waker>> = Mutex::new(None);

fn capture_waker() {
    if let Some(waker) = crate::wake::waker() {
        *TAKER.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    }
}

/// Start listening for system audio output device changes on the current
/// platform (idempotent), and remember the calling engine's waker if called
/// from an engine thread.
pub fn watch() {
    capture_waker();
    WATCH_ONCE.call_once(platform_watch::start);
}

/// Return all debounced audio output changes since the last call, earliest
/// first, and refresh the saved engine waker if called from an engine thread.
pub fn take_changes() -> Vec<OutputChange> {
    capture_waker();
    let mut pending = CHANGES.lock().unwrap_or_else(|e| e.into_inner());
    pending.drain(..).collect()
}

/// Ensure system audio output watching is active and register a direct
/// callback invoked on every debounced change.
///
/// The callback runs on an internal notification thread (or synchronously on
/// WebAssembly) without waiting for the UI or engine loop, so audio threads
/// can react with minimal latency. Dropping the returned [`Subscription`]
/// unregisters the callback.
pub fn subscribe(callback: impl Fn(&OutputChange) + Send + Sync + 'static) -> Subscription {
    watch();
    let id = NEXT_SUBSCRIBER.fetch_add(1, Ordering::Relaxed);
    SUBSCRIBERS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((id, Arc::new(callback)));
    Subscription { id }
}

/// Monotonically increasing counter incremented by 1 on every emitted
/// debounced audio output change.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// Report an audio output change from a platform host into the same debounce,
/// subscriber, queue, generation, and engine-waker pipeline used by native
/// listeners.
pub fn notify_from_host(change: OutputChange) {
    enqueue_debounced(change);
}

/// Merge a newly arrived event into an already pending event within the
/// current debounce window, preferring the latest information while
/// preserving [`ChangeReason::DefaultDeviceChanged`] semantics.
#[cfg(any(not(target_arch = "wasm32"), test))]
fn coalesce(pending: OutputChange, next: OutputChange) -> OutputChange {
    match (pending.reason, next.reason) {
        (_, ChangeReason::DefaultDeviceChanged) => {
            let device_name = if next.device_id.is_some() && next.device_id == pending.device_id {
                next.device_name.or(pending.device_name)
            } else {
                next.device_name
            };
            OutputChange {
                device_id: next.device_id,
                device_name,
                reason: ChangeReason::DefaultDeviceChanged,
            }
        }
        (ChangeReason::DefaultDeviceChanged, ChangeReason::DeviceListChanged) => OutputChange {
            device_id: pending.device_id,
            device_name: pending.device_name,
            reason: ChangeReason::DefaultDeviceChanged,
        },
        (ChangeReason::DeviceListChanged, ChangeReason::DeviceListChanged) => {
            let device_name = if next.device_id.is_some() {
                if next.device_id == pending.device_id {
                    next.device_name.or(pending.device_name)
                } else {
                    next.device_name
                }
            } else {
                next.device_name.or(pending.device_name)
            };
            OutputChange {
                device_id: next.device_id.or(pending.device_id),
                device_name,
                reason: ChangeReason::DeviceListChanged,
            }
        }
    }
}

/// Publish a settled change: enqueue for [`take_changes`], increment
/// [`generation`], invoke direct subscribers, and wake the saved engine.
fn emit_change(change: OutputChange) {
    {
        let mut pending = CHANGES.lock().unwrap_or_else(|e| e.into_inner());
        if pending.len() >= MAX_PENDING_CHANGES {
            pending.pop_front();
        }
        pending.push_back(change.clone());
    }

    GENERATION.fetch_add(1, Ordering::AcqRel);

    let subscribers: Vec<SubscriberCallback> = {
        let list = SUBSCRIBERS.lock().unwrap_or_else(|e| e.into_inner());
        list.iter().map(|(_, cb)| Arc::clone(cb)).collect()
    };
    for callback in subscribers {
        let _ = catch_unwind(AssertUnwindSafe(|| callback(&change)));
    }

    let taker = TAKER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(waker) = taker {
        waker.wake();
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct DebounceState {
    pending: Option<OutputChange>,
    first_at: Option<Instant>,
    deadline: Option<Instant>,
}

#[cfg(not(target_arch = "wasm32"))]
struct Debouncer {
    state: Mutex<DebounceState>,
    cvar: Condvar,
}

#[cfg(not(target_arch = "wasm32"))]
fn debouncer() -> &'static Arc<Debouncer> {
    static DEBOUNCER: OnceLock<Arc<Debouncer>> = OnceLock::new();
    DEBOUNCER.get_or_init(|| {
        let shared = Arc::new(Debouncer {
            state: Mutex::new(DebounceState {
                pending: None,
                first_at: None,
                deadline: None,
            }),
            cvar: Condvar::new(),
        });
        let worker = Arc::clone(&shared);
        let _ = std::thread::Builder::new()
            .name("bern-audio-debounce".into())
            .spawn(move || debounce_loop(worker));
        shared
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn debounce_loop(debouncer: Arc<Debouncer>) {
    loop {
        let ready = {
            let mut state = debouncer.state.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let Some(deadline) = state.deadline else {
                    state = debouncer
                        .cvar
                        .wait(state)
                        .unwrap_or_else(|e| e.into_inner());
                    continue;
                };
                let now = Instant::now();
                if now >= deadline {
                    state.deadline = None;
                    state.first_at = None;
                    break state.pending.take();
                }
                let remaining = deadline.saturating_duration_since(now);
                let (next_state, _) = debouncer
                    .cvar
                    .wait_timeout(state, remaining)
                    .unwrap_or_else(|e| e.into_inner());
                state = next_state;
            }
        };
        if let Some(change) = ready {
            emit_change(change);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn enqueue_debounced(change: OutputChange) {
    let debouncer = debouncer();
    let now = Instant::now();
    {
        let mut state = debouncer.state.lock().unwrap_or_else(|e| e.into_inner());
        let first_at = *state.first_at.get_or_insert(now);
        state.pending = Some(match state.pending.take() {
            Some(existing) => coalesce(existing, change),
            None => change,
        });
        let next_deadline = (now + DEBOUNCE_WINDOW).min(first_at + MAX_DEBOUNCE_WINDOW);
        state.deadline = Some(next_deadline);
    }
    debouncer.cvar.notify_one();
}

#[cfg(target_arch = "wasm32")]
fn enqueue_debounced(change: OutputChange) {
    emit_change(change);
}

#[cfg(target_os = "macos")]
mod platform_watch {
    use super::{ChangeReason, OutputChange, enqueue_debounced};
    use std::ffi::{CStr, c_char, c_void};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::ptr;
    use std::sync::Mutex;

    type AudioObjectID = u32;
    type AudioObjectPropertySelector = u32;
    type AudioObjectPropertyScope = u32;
    type AudioObjectPropertyElement = u32;
    type OSStatus = i32;
    type CFTypeRef = *const c_void;
    type CFStringRef = *const c_void;

    const K_AUDIO_OBJECT_UNKNOWN: AudioObjectID = 0;
    const K_AUDIO_OBJECT_SYSTEM_OBJECT: AudioObjectID = 1;
    const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: AudioObjectPropertyScope = 0x676C_6F62; // 'glob'
    const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN: AudioObjectPropertyElement = 0;
    const K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE: AudioObjectPropertySelector =
        0x644F_7574; // 'dOut'
    const K_AUDIO_HARDWARE_PROPERTY_DEVICES: AudioObjectPropertySelector = 0x6465_7623; // 'dev#'
    const K_AUDIO_DEVICE_PROPERTY_DEVICE_UID: AudioObjectPropertySelector = 0x7569_6420; // 'uid '
    const K_AUDIO_OBJECT_PROPERTY_NAME: AudioObjectPropertySelector = 0x6C6E_616D; // 'lnam'
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

    #[repr(C)]
    #[derive(Clone, Copy)]
    #[allow(dead_code)]
    struct AudioObjectPropertyAddress {
        m_selector: AudioObjectPropertySelector,
        m_scope: AudioObjectPropertyScope,
        m_element: AudioObjectPropertyElement,
    }

    type AudioObjectPropertyListenerProc = unsafe extern "C" fn(
        in_object_id: AudioObjectID,
        in_number_addresses: u32,
        in_addresses: *const AudioObjectPropertyAddress,
        in_client_data: *mut c_void,
    ) -> OSStatus;

    #[link(name = "CoreAudio", kind = "framework")]
    unsafe extern "C" {
        fn AudioObjectGetPropertyDataSize(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            out_data_size: *mut u32,
        ) -> OSStatus;

        fn AudioObjectGetPropertyData(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_qualifier_data_size: u32,
            in_qualifier_data: *const c_void,
            io_data_size: *mut u32,
            out_data: *mut c_void,
        ) -> OSStatus;

        fn AudioObjectAddPropertyListener(
            in_object_id: AudioObjectID,
            in_address: *const AudioObjectPropertyAddress,
            in_listener: AudioObjectPropertyListenerProc,
            in_client_data: *mut c_void,
        ) -> OSStatus;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: CFTypeRef);
        fn CFStringGetLength(the_string: CFStringRef) -> isize;
        fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
        fn CFStringGetCString(
            the_string: CFStringRef,
            buffer: *mut c_char,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
    }

    struct CfReleaseGuard(CFTypeRef);

    impl Drop for CfReleaseGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was retained by CoreAudio when copied out
                // via `AudioObjectGetPropertyData`.
                unsafe { CFRelease(self.0) };
            }
        }
    }

    #[derive(Clone, Default)]
    struct AudioSnapshot {
        default_device: AudioObjectID,
        default_uid: Option<String>,
        default_name: Option<String>,
        devices: Vec<AudioObjectID>,
    }

    static SNAPSHOT: Mutex<AudioSnapshot> = Mutex::new(AudioSnapshot {
        default_device: K_AUDIO_OBJECT_UNKNOWN,
        default_uid: None,
        default_name: None,
        devices: Vec::new(),
    });

    fn global_address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
        AudioObjectPropertyAddress {
            m_selector: selector,
            m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        }
    }

    fn read_default_output_device() -> AudioObjectID {
        let addr = global_address(K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE);
        let mut device_id: AudioObjectID = K_AUDIO_OBJECT_UNKNOWN;
        let mut size = std::mem::size_of::<AudioObjectID>() as u32;
        // SAFETY: `addr` and `device_id` point to valid stack values matching
        // CoreAudio's expected `AudioDeviceID` size.
        let status = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut size,
                (&mut device_id as *mut AudioObjectID).cast(),
            )
        };
        if status == 0 {
            device_id
        } else {
            K_AUDIO_OBJECT_UNKNOWN
        }
    }

    fn read_device_list() -> Vec<AudioObjectID> {
        let addr = global_address(K_AUDIO_HARDWARE_PROPERTY_DEVICES);
        let mut size: u32 = 0;
        // SAFETY: querying the byte size of `kAudioHardwarePropertyDevices`.
        let status = unsafe {
            AudioObjectGetPropertyDataSize(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut size,
            )
        };
        if status != 0 || size == 0 {
            return Vec::new();
        }
        let count = (size as usize) / std::mem::size_of::<AudioObjectID>();
        let mut devices = vec![K_AUDIO_OBJECT_UNKNOWN; count];
        let mut actual_size = (count * std::mem::size_of::<AudioObjectID>()) as u32;
        // SAFETY: `devices` holds `count` `AudioObjectID` slots matching `actual_size`.
        let status = unsafe {
            AudioObjectGetPropertyData(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &addr,
                0,
                ptr::null(),
                &mut actual_size,
                devices.as_mut_ptr().cast(),
            )
        };
        if status != 0 {
            return Vec::new();
        }
        let written = (actual_size as usize) / std::mem::size_of::<AudioObjectID>();
        devices.truncate(written);
        devices.sort_unstable();
        devices
    }

    fn cf_string_to_rust(cf_str: CFStringRef) -> Option<String> {
        if cf_str.is_null() {
            return None;
        }
        let _guard = CfReleaseGuard(cf_str);
        // SAFETY: `cf_str` is a valid non-null `CFStringRef` returned by CoreAudio.
        let len = unsafe { CFStringGetLength(cf_str) };
        if len < 0 {
            return None;
        }
        // SAFETY: `CFStringGetMaximumSizeForEncoding` computes the upper bound
        // in bytes for UTF-8 encoding of `len` UTF-16 code units.
        let max_bytes =
            unsafe { CFStringGetMaximumSizeForEncoding(len, K_CF_STRING_ENCODING_UTF8) };
        if max_bytes < 0 {
            return None;
        }
        let buf_len = (max_bytes as usize).saturating_add(1);
        let mut buffer = vec![0u8; buf_len];
        // SAFETY: `buffer` has `buf_len` writable bytes for the null-terminated C string.
        let ok = unsafe {
            CFStringGetCString(
                cf_str,
                buffer.as_mut_ptr().cast::<c_char>(),
                buf_len as isize,
                K_CF_STRING_ENCODING_UTF8,
            )
        };
        if ok == 0 {
            return None;
        }
        // SAFETY: `CFStringGetCString` succeeded and wrote a NUL-terminated UTF-8 string.
        let text = unsafe { CStr::from_ptr(buffer.as_ptr().cast::<c_char>()) }
            .to_string_lossy()
            .into_owned();
        (!text.is_empty()).then_some(text)
    }

    fn read_device_string(
        device_id: AudioObjectID,
        selector: AudioObjectPropertySelector,
    ) -> Option<String> {
        if device_id == K_AUDIO_OBJECT_UNKNOWN {
            return None;
        }
        let addr = global_address(selector);
        let mut cf_str: CFStringRef = ptr::null();
        let mut size = std::mem::size_of::<CFStringRef>() as u32;
        // SAFETY: CoreAudio writes a +1 retained `CFStringRef` into `cf_str`.
        let status = unsafe {
            AudioObjectGetPropertyData(
                device_id,
                &addr,
                0,
                ptr::null(),
                &mut size,
                (&mut cf_str as *mut CFStringRef).cast(),
            )
        };
        if status != 0 {
            return None;
        }
        cf_string_to_rust(cf_str)
    }

    fn read_snapshot() -> AudioSnapshot {
        let default_device = read_default_output_device();
        let default_uid = read_device_string(default_device, K_AUDIO_DEVICE_PROPERTY_DEVICE_UID);
        let default_name = read_device_string(default_device, K_AUDIO_OBJECT_PROPERTY_NAME);
        let devices = read_device_list();
        AudioSnapshot {
            default_device,
            default_uid,
            default_name,
            devices,
        }
    }

    unsafe extern "C" fn on_property_change(
        _in_object_id: AudioObjectID,
        in_number_addresses: u32,
        in_addresses: *const AudioObjectPropertyAddress,
        _in_client_data: *mut c_void,
    ) -> OSStatus {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let mut saw_default = false;
            let mut saw_devices = false;
            if !in_addresses.is_null() && in_number_addresses > 0 {
                // SAFETY: CoreAudio guarantees `in_addresses` points to
                // `in_number_addresses` initialized `AudioObjectPropertyAddress` values.
                let slice = unsafe {
                    std::slice::from_raw_parts(in_addresses, in_number_addresses as usize)
                };
                for addr in slice {
                    match addr.m_selector {
                        K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE => saw_default = true,
                        K_AUDIO_HARDWARE_PROPERTY_DEVICES => saw_devices = true,
                        _ => {}
                    }
                }
            }
            if !saw_default && !saw_devices {
                return;
            }

            let current = read_snapshot();
            let (default_changed, devices_changed) = {
                let mut prev = SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner());
                let default_changed = current.default_device != prev.default_device
                    || current.default_uid != prev.default_uid;
                let devices_changed = current.devices != prev.devices;
                *prev = current.clone();
                (default_changed, devices_changed)
            };

            if default_changed {
                enqueue_debounced(OutputChange {
                    device_id: current.default_uid,
                    device_name: current.default_name,
                    reason: ChangeReason::DefaultDeviceChanged,
                });
            } else if devices_changed {
                enqueue_debounced(OutputChange {
                    device_id: current.default_uid,
                    device_name: current.default_name,
                    reason: ChangeReason::DeviceListChanged,
                });
            }
        }));
        0
    }

    pub(super) fn start() {
        *SNAPSHOT.lock().unwrap_or_else(|e| e.into_inner()) = read_snapshot();

        let default_addr = global_address(K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE);
        // SAFETY: registering a process-lifetime static `extern "C"` listener
        // with CoreAudio on `kAudioObjectSystemObject`.
        let status = unsafe {
            AudioObjectAddPropertyListener(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &default_addr,
                on_property_change,
                ptr::null_mut(),
            )
        };
        if status != 0 {
            eprintln!(
                "bern::audio_output: failed to register CoreAudio default output listener (OSStatus {status})"
            );
        }

        let devices_addr = global_address(K_AUDIO_HARDWARE_PROPERTY_DEVICES);
        // SAFETY: registering the device-list listener on `kAudioObjectSystemObject`.
        let status = unsafe {
            AudioObjectAddPropertyListener(
                K_AUDIO_OBJECT_SYSTEM_OBJECT,
                &devices_addr,
                on_property_change,
                ptr::null_mut(),
            )
        };
        if status != 0 {
            eprintln!(
                "bern::audio_output: failed to register CoreAudio device list listener (OSStatus {status})"
            );
        }
    }
}

#[cfg(target_os = "windows")]
mod platform_watch {
    use super::{ChangeReason, OutputChange, enqueue_debounced};
    use std::sync::Mutex;
    use std::sync::mpsc::{self, Sender};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Foundation::{PROPERTYKEY, RPC_E_CHANGED_MODE};
    use windows::Win32::Media::Audio::{
        DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
        IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eMultimedia, eRender,
    };
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
        STGM_READ,
    };
    use windows::core::{PCWSTR, Result as WinResult, implement};

    enum WinEvent {
        DefaultChanged(Option<String>),
        ListChanged(Option<String>),
    }

    fn pcwstr_to_option(ptr: &PCWSTR) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        // SAFETY: MMDevApi passes valid NUL-terminated UTF-16 device IDs when non-null.
        unsafe { ptr.to_string() }
            .ok()
            .filter(|text| !text.is_empty())
    }

    #[implement(IMMNotificationClient)]
    struct NotificationClient {
        tx: Mutex<Sender<WinEvent>>,
    }

    impl NotificationClient {
        fn send(&self, event: WinEvent) {
            if let Ok(sender) = self.tx.lock() {
                let _ = sender.send(event);
            }
        }
    }

    impl IMMNotificationClient_Impl for NotificationClient_Impl {
        fn OnDeviceStateChanged(
            &self,
            pwstrdeviceid: &PCWSTR,
            _dwnewstate: DEVICE_STATE,
        ) -> WinResult<()> {
            self.send(WinEvent::ListChanged(pcwstr_to_option(pwstrdeviceid)));
            Ok(())
        }

        fn OnDeviceAdded(&self, pwstrdeviceid: &PCWSTR) -> WinResult<()> {
            self.send(WinEvent::ListChanged(pcwstr_to_option(pwstrdeviceid)));
            Ok(())
        }

        fn OnDeviceRemoved(&self, pwstrdeviceid: &PCWSTR) -> WinResult<()> {
            self.send(WinEvent::ListChanged(pcwstr_to_option(pwstrdeviceid)));
            Ok(())
        }

        fn OnDefaultDeviceChanged(
            &self,
            flow: EDataFlow,
            role: ERole,
            pwstrdefaultdeviceid: &PCWSTR,
        ) -> WinResult<()> {
            if flow == eRender && (role == eConsole || role == eMultimedia) {
                self.send(WinEvent::DefaultChanged(pcwstr_to_option(
                    pwstrdefaultdeviceid,
                )));
            }
            Ok(())
        }

        fn OnPropertyValueChanged(
            &self,
            _pwstrdeviceid: &PCWSTR,
            _key: &PROPERTYKEY,
        ) -> WinResult<()> {
            Ok(())
        }
    }

    fn friendly_name(enumerator: &IMMDeviceEnumerator, device_id: Option<&str>) -> Option<String> {
        let id = device_id?;
        let wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is NUL-terminated and lives for the duration of `GetDevice`.
        let device = unsafe { enumerator.GetDevice(PCWSTR::from_raw(wide.as_ptr())) }.ok()?;
        // SAFETY: reading read-only endpoint properties on the MTA thread that owns `enumerator`.
        let store = unsafe { device.OpenPropertyStore(STGM_READ) }.ok()?;
        // SAFETY: `PKEY_Device_FriendlyName` is a valid constant `PROPERTYKEY`.
        let prop = unsafe { store.GetValue(&PKEY_Device_FriendlyName) }.ok()?;
        let name = prop.to_string();
        (!name.is_empty()).then_some(name)
    }

    struct ComGuard(bool);

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: matches the `CoInitializeEx` call that succeeded on this thread.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn run_watcher() -> WinResult<()> {
        // SAFETY: initializing COM as multithreaded on our dedicated watcher thread.
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let should_uninit = if hr.is_ok() {
            true
        } else if hr == RPC_E_CHANGED_MODE {
            false
        } else {
            return Err(hr.into());
        };
        let _com = ComGuard(should_uninit);

        // SAFETY: COM is initialized on this thread; `MMDeviceEnumerator` is a system class.
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }?;
        let (tx, rx) = mpsc::channel::<WinEvent>();
        let client: IMMNotificationClient = NotificationClient { tx: Mutex::new(tx) }.into();

        // SAFETY: `client` implements `IMMNotificationClient` and stays alive for the
        // entire loop below (and is explicitly unregistered if the channel ever closes).
        unsafe { enumerator.RegisterEndpointNotificationCallback(&client) }?;

        // Keep `enumerator` and `client` alive on this thread while resolving friendly
        // names off MMDevApi's callback thread to avoid COM re-entrancy.
        while let Ok(event) = rx.recv() {
            match event {
                WinEvent::DefaultChanged(device_id) => {
                    let device_name = friendly_name(&enumerator, device_id.as_deref());
                    enqueue_debounced(OutputChange {
                        device_id,
                        device_name,
                        reason: ChangeReason::DefaultDeviceChanged,
                    });
                }
                WinEvent::ListChanged(device_id) => {
                    let device_name = friendly_name(&enumerator, device_id.as_deref());
                    enqueue_debounced(OutputChange {
                        device_id,
                        device_name,
                        reason: ChangeReason::DeviceListChanged,
                    });
                }
            }
        }

        // SAFETY: unregistering our previously registered notification client before drop.
        let _ = unsafe { enumerator.UnregisterEndpointNotificationCallback(&client) };
        Ok(())
    }

    pub(super) fn start() {
        let spawn = std::thread::Builder::new()
            .name("bern-audio-win".into())
            .spawn(|| {
                if let Err(error) = run_watcher() {
                    eprintln!(
                        "bern::audio_output: failed to start Windows MMDevice watcher: {error}"
                    );
                }
            });
        if let Err(error) = spawn {
            eprintln!("bern::audio_output: failed to spawn Windows watcher thread: {error}");
        }
    }
}

#[cfg(target_os = "linux")]
mod platform_watch {
    use super::{ChangeReason, OutputChange, enqueue_debounced};
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::ptr;
    use std::time::Duration;

    enum PaMainloop {}
    enum PaMainloopApi {}
    enum PaContext {}
    enum PaOperation {}

    const PA_CONTEXT_READY: c_int = 4;
    const PA_CONTEXT_FAILED: c_int = 5;
    const PA_CONTEXT_TERMINATED: c_int = 6;
    const PA_CONTEXT_NOFLAGS: c_int = 0;

    const PA_SUBSCRIPTION_MASK_SINK: u32 = 0x0001;
    const PA_SUBSCRIPTION_MASK_SERVER: u32 = 0x0080;

    const PA_SUBSCRIPTION_EVENT_FACILITY_MASK: u32 = 0x000F;
    const PA_SUBSCRIPTION_EVENT_SINK: u32 = 0x0000;
    const PA_SUBSCRIPTION_EVENT_SERVER: u32 = 0x0007;
    const PA_SUBSCRIPTION_EVENT_TYPE_MASK: u32 = 0x0030;
    const PA_SUBSCRIPTION_EVENT_NEW: u32 = 0x0000;
    const PA_SUBSCRIPTION_EVENT_REMOVE: u32 = 0x0020;

    #[repr(C)]
    #[allow(dead_code)]
    struct PaSampleSpec {
        format: c_int,
        rate: u32,
        channels: u8,
    }

    #[repr(C)]
    #[allow(dead_code)]
    struct PaServerInfo {
        user_name: *const c_char,
        host_name: *const c_char,
        server_version: *const c_char,
        server_name: *const c_char,
        sample_spec: PaSampleSpec,
        default_sink_name: *const c_char,
        default_source_name: *const c_char,
        cookie: u32,
    }

    type PaContextNotifyCb = unsafe extern "C" fn(*mut PaContext, *mut c_void);
    type PaContextSubscribeCb = unsafe extern "C" fn(*mut PaContext, c_int, u32, *mut c_void);
    type PaContextSuccessCb = unsafe extern "C" fn(*mut PaContext, c_int, *mut c_void);
    type PaServerInfoCb = unsafe extern "C" fn(*mut PaContext, *const PaServerInfo, *mut c_void);

    struct PulseApi {
        mainloop_new: unsafe extern "C" fn() -> *mut PaMainloop,
        mainloop_free: unsafe extern "C" fn(*mut PaMainloop),
        mainloop_get_api: unsafe extern "C" fn(*mut PaMainloop) -> *mut PaMainloopApi,
        mainloop_run: unsafe extern "C" fn(*mut PaMainloop, *mut c_int) -> c_int,
        mainloop_quit: unsafe extern "C" fn(*mut PaMainloop, c_int),
        context_new: unsafe extern "C" fn(*mut PaMainloopApi, *const c_char) -> *mut PaContext,
        context_unref: unsafe extern "C" fn(*mut PaContext),
        context_connect:
            unsafe extern "C" fn(*mut PaContext, *const c_char, c_int, *const c_void) -> c_int,
        context_disconnect: unsafe extern "C" fn(*mut PaContext),
        context_get_state: unsafe extern "C" fn(*const PaContext) -> c_int,
        context_set_state_callback:
            unsafe extern "C" fn(*mut PaContext, Option<PaContextNotifyCb>, *mut c_void),
        context_set_subscribe_callback:
            unsafe extern "C" fn(*mut PaContext, Option<PaContextSubscribeCb>, *mut c_void),
        context_subscribe: unsafe extern "C" fn(
            *mut PaContext,
            u32,
            Option<PaContextSuccessCb>,
            *mut c_void,
        ) -> *mut PaOperation,
        context_get_server_info:
            unsafe extern "C" fn(*mut PaContext, PaServerInfoCb, *mut c_void) -> *mut PaOperation,
        operation_unref: unsafe extern "C" fn(*mut PaOperation),
    }

    // SAFETY: function pointers loaded from `libpulse.so.0` are immutable and
    // safe to share across threads; `libpulse` stays loaded for process lifetime.
    unsafe impl Send for PulseApi {}
    unsafe impl Sync for PulseApi {}

    unsafe fn load_sym<T: Copy>(handle: *mut c_void, name: &CStr) -> Option<T> {
        // SAFETY: `handle` is a valid `dlopen` handle and `name` is NUL-terminated.
        let sym = unsafe { libc::dlsym(handle, name.as_ptr()) };
        if sym.is_null() {
            return None;
        }
        // SAFETY: caller ensures `T` is a C function pointer matching `libpulse`'s ABI.
        Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&sym) })
    }

    fn load_pulse_api() -> Option<PulseApi> {
        // SAFETY: loading optional `libpulse.so.0` at runtime so Linux builds do not
        // require PulseAudio development headers or link-time `.so` dependencies.
        let handle =
            unsafe { libc::dlopen(c"libpulse.so.0".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL) };
        if handle.is_null() {
            return None;
        }
        // SAFETY: all symbol names and signatures match `libpulse.so.0` public C ABI.
        let api = (|| unsafe {
            Some(PulseApi {
                mainloop_new: load_sym(handle, c"pa_mainloop_new")?,
                mainloop_free: load_sym(handle, c"pa_mainloop_free")?,
                mainloop_get_api: load_sym(handle, c"pa_mainloop_get_api")?,
                mainloop_run: load_sym(handle, c"pa_mainloop_run")?,
                mainloop_quit: load_sym(handle, c"pa_mainloop_quit")?,
                context_new: load_sym(handle, c"pa_context_new")?,
                context_unref: load_sym(handle, c"pa_context_unref")?,
                context_connect: load_sym(handle, c"pa_context_connect")?,
                context_disconnect: load_sym(handle, c"pa_context_disconnect")?,
                context_get_state: load_sym(handle, c"pa_context_get_state")?,
                context_set_state_callback: load_sym(handle, c"pa_context_set_state_callback")?,
                context_set_subscribe_callback: load_sym(
                    handle,
                    c"pa_context_set_subscribe_callback",
                )?,
                context_subscribe: load_sym(handle, c"pa_context_subscribe")?,
                context_get_server_info: load_sym(handle, c"pa_context_get_server_info")?,
                operation_unref: load_sym(handle, c"pa_operation_unref")?,
            })
        })();
        if api.is_none() {
            // SAFETY: unloading incomplete library handle on symbol lookup failure.
            unsafe { libc::dlclose(handle) };
        }
        api
    }

    struct SessionState {
        api: &'static PulseApi,
        mainloop: *mut PaMainloop,
        initialized: bool,
        last_default_sink: Option<String>,
        pending_sink_list_event: bool,
        was_ready: bool,
    }

    unsafe extern "C" fn on_server_info(
        _ctx: *mut PaContext,
        info: *const PaServerInfo,
        userdata: *mut c_void,
    ) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if userdata.is_null() || info.is_null() {
                return;
            }
            // SAFETY: `userdata` points to the live `SessionState` owned by the
            // single-threaded `pa_mainloop_run` session.
            let state = unsafe { &mut *(userdata.cast::<SessionState>()) };
            // SAFETY: `info` is valid for the duration of the callback.
            let sink_ptr = unsafe { (*info).default_sink_name };
            let default_sink = if sink_ptr.is_null() {
                None
            } else {
                // SAFETY: `default_sink_name` is a NUL-terminated C string when non-null.
                let name = unsafe { CStr::from_ptr(sink_ptr) }
                    .to_string_lossy()
                    .into_owned();
                (!name.is_empty()).then_some(name)
            };

            if !state.initialized {
                state.initialized = true;
                state.last_default_sink = default_sink;
                state.pending_sink_list_event = false;
                return;
            }

            let list_changed = std::mem::replace(&mut state.pending_sink_list_event, false);
            if default_sink != state.last_default_sink {
                state.last_default_sink = default_sink.clone();
                enqueue_debounced(OutputChange {
                    device_id: default_sink,
                    device_name: None,
                    reason: ChangeReason::DefaultDeviceChanged,
                });
            } else if list_changed {
                enqueue_debounced(OutputChange {
                    device_id: default_sink,
                    device_name: None,
                    reason: ChangeReason::DeviceListChanged,
                });
            }
        }));
    }

    unsafe extern "C" fn on_subscribe_event(
        ctx: *mut PaContext,
        event_type: c_int,
        _idx: u32,
        userdata: *mut c_void,
    ) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if userdata.is_null() || ctx.is_null() {
                return;
            }
            let raw = event_type as u32;
            let facility = raw & PA_SUBSCRIPTION_EVENT_FACILITY_MASK;
            let kind = raw & PA_SUBSCRIPTION_EVENT_TYPE_MASK;
            if facility != PA_SUBSCRIPTION_EVENT_SERVER && facility != PA_SUBSCRIPTION_EVENT_SINK {
                return;
            }
            // SAFETY: `userdata` points to the active `SessionState` on the mainloop thread.
            let state = unsafe { &mut *(userdata.cast::<SessionState>()) };
            if facility == PA_SUBSCRIPTION_EVENT_SINK
                && matches!(
                    kind,
                    PA_SUBSCRIPTION_EVENT_NEW | PA_SUBSCRIPTION_EVENT_REMOVE
                )
            {
                state.pending_sink_list_event = true;
            }
            // SAFETY: `ctx` is live and ready inside this mainloop callback.
            let op = unsafe { (state.api.context_get_server_info)(ctx, on_server_info, userdata) };
            if !op.is_null() {
                // SAFETY: dropping our reference does not cancel the pending operation.
                unsafe { (state.api.operation_unref)(op) };
            }
        }));
    }

    unsafe extern "C" fn on_context_state(ctx: *mut PaContext, userdata: *mut c_void) {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            if userdata.is_null() || ctx.is_null() {
                return;
            }
            // SAFETY: `userdata` points to the active `SessionState` on the mainloop thread.
            let state = unsafe { &mut *(userdata.cast::<SessionState>()) };
            // SAFETY: `ctx` is a valid PulseAudio context pointer.
            let current = unsafe { (state.api.context_get_state)(ctx) };
            match current {
                PA_CONTEXT_READY => {
                    state.was_ready = true;
                    let mask = PA_SUBSCRIPTION_MASK_SINK | PA_SUBSCRIPTION_MASK_SERVER;
                    // SAFETY: subscribing to sink and server events on the ready context.
                    let sub_op =
                        unsafe { (state.api.context_subscribe)(ctx, mask, None, ptr::null_mut()) };
                    if !sub_op.is_null() {
                        // SAFETY: releasing our reference to the subscribe operation.
                        unsafe { (state.api.operation_unref)(sub_op) };
                    }
                    // Seed `last_default_sink` without emitting a spurious initial event.
                    // SAFETY: querying initial server info on the ready context.
                    let info_op = unsafe {
                        (state.api.context_get_server_info)(ctx, on_server_info, userdata)
                    };
                    if !info_op.is_null() {
                        // SAFETY: releasing our reference to the server info operation.
                        unsafe { (state.api.operation_unref)(info_op) };
                    }
                }
                PA_CONTEXT_FAILED | PA_CONTEXT_TERMINATED => {
                    // SAFETY: stopping the mainloop so the reconnect loop can clean up and retry.
                    unsafe { (state.api.mainloop_quit)(state.mainloop, 0) };
                }
                _ => {}
            }
        }));
    }

    fn run_once(api: &'static PulseApi) -> bool {
        // SAFETY: creating a single-threaded PulseAudio mainloop owned by this thread.
        let mainloop = unsafe { (api.mainloop_new)() };
        if mainloop.is_null() {
            return false;
        }
        // SAFETY: `mainloop` is non-null.
        let ml_api = unsafe { (api.mainloop_get_api)(mainloop) };
        if ml_api.is_null() {
            // SAFETY: freeing the newly allocated mainloop on error.
            unsafe { (api.mainloop_free)(mainloop) };
            return false;
        }
        // SAFETY: creating a PulseAudio context on `ml_api`.
        let ctx = unsafe { (api.context_new)(ml_api, c"bern-audio-output".as_ptr()) };
        if ctx.is_null() {
            // SAFETY: freeing the mainloop after context creation failure.
            unsafe { (api.mainloop_free)(mainloop) };
            return false;
        }

        let state_ptr = Box::into_raw(Box::new(SessionState {
            api,
            mainloop,
            initialized: false,
            last_default_sink: None,
            pending_sink_list_event: false,
            was_ready: false,
        }));

        // SAFETY: `ctx`, `mainloop`, and `state_ptr` stay valid until `mainloop_run`
        // finishes and all callbacks are cleared below.
        unsafe {
            (api.context_set_state_callback)(ctx, Some(on_context_state), state_ptr.cast());
            (api.context_set_subscribe_callback)(ctx, Some(on_subscribe_event), state_ptr.cast());
            let connected =
                (api.context_connect)(ctx, ptr::null(), PA_CONTEXT_NOFLAGS, ptr::null());
            if connected >= 0 {
                let mut retval: c_int = 0;
                let _ = (api.mainloop_run)(mainloop, &mut retval);
            }
            (api.context_set_state_callback)(ctx, None, ptr::null_mut());
            (api.context_set_subscribe_callback)(ctx, None, ptr::null_mut());
            (api.context_disconnect)(ctx);
            (api.context_unref)(ctx);
            (api.mainloop_free)(mainloop);
        }

        // SAFETY: `ctx` and `mainloop` have been torn down; no further callbacks can
        // dereference `state_ptr`.
        let state = unsafe { Box::from_raw(state_ptr) };
        state.was_ready
    }

    pub(super) fn start() {
        let Some(api) = load_pulse_api() else {
            return;
        };
        let api: &'static PulseApi = Box::leak(Box::new(api));
        let spawn = std::thread::Builder::new()
            .name("bern-audio-linux".into())
            .spawn(move || {
                let mut backoff = Duration::from_secs(2);
                let max_backoff = Duration::from_secs(30);
                loop {
                    let was_ready = run_once(api);
                    if was_ready {
                        backoff = Duration::from_secs(2);
                    }
                    std::thread::sleep(backoff);
                    backoff = (backoff * 2).min(max_backoff);
                }
            });
        if let Err(error) = spawn {
            eprintln!("bern::audio_output: failed to spawn Linux watcher thread: {error}");
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform_watch {
    pub(super) fn start() {}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    use std::sync::atomic::AtomicUsize;

    /// Serialize tests that interact with module-wide statics and the shared
    /// debounce thread.
    #[cfg(not(target_arch = "wasm32"))]
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[cfg(not(target_arch = "wasm32"))]
    fn wait_until_generation(target: u64, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if generation() >= target {
                return true;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        generation() >= target
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn wait_for(timeout: Duration, mut predicate: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if predicate() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        predicate()
    }

    #[test]
    fn coalesce_prefers_default_device_change_and_latest_metadata() {
        let list_first = OutputChange {
            device_id: Some("dev-a".into()),
            device_name: Some("USB DAC".into()),
            reason: ChangeReason::DeviceListChanged,
        };
        let default_next = OutputChange {
            device_id: Some("dev-b".into()),
            device_name: Some("Headphones".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        };
        assert_eq!(coalesce(list_first, default_next.clone()), default_next);

        let trailing_list = OutputChange {
            device_id: Some("dev-c".into()),
            device_name: Some("Monitor".into()),
            reason: ChangeReason::DeviceListChanged,
        };
        assert_eq!(coalesce(default_next.clone(), trailing_list), default_next);

        let newer_default = OutputChange {
            device_id: Some("dev-d".into()),
            device_name: Some("Bluetooth".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        };
        assert_eq!(coalesce(default_next, newer_default.clone()), newer_default);

        let cleared_default = OutputChange {
            device_id: None,
            device_name: None,
            reason: ChangeReason::DefaultDeviceChanged,
        };
        assert_eq!(
            coalesce(newer_default, cleared_default.clone()),
            cleared_default
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn notify_from_host_debounces_burst_and_updates_generation_and_queue() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_changes();
        let before = generation();

        notify_from_host(OutputChange {
            device_id: Some("hdmi-1".into()),
            device_name: Some("HDMI".into()),
            reason: ChangeReason::DeviceListChanged,
        });
        notify_from_host(OutputChange {
            device_id: Some("bt-1".into()),
            device_name: Some("Wireless Headset".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        });
        notify_from_host(OutputChange {
            device_id: Some("usb-2".into()),
            device_name: Some("USB Dock".into()),
            reason: ChangeReason::DeviceListChanged,
        });

        assert!(
            wait_until_generation(before + 1, Duration::from_secs(2)),
            "debounced event should emit within timeout"
        );
        assert_eq!(generation(), before + 1);

        let changes = take_changes();
        assert_eq!(changes.len(), 1);
        assert_eq!(
            changes[0],
            OutputChange {
                device_id: Some("bt-1".into()),
                device_name: Some("Wireless Headset".into()),
                reason: ChangeReason::DefaultDeviceChanged,
            }
        );
        assert!(take_changes().is_empty());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn subscribe_delivers_events_and_unregisters_on_drop() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_changes();

        let received = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&received);
        let sub = subscribe(move |change| {
            seen.lock().unwrap().push(change.clone());
        });

        let gen1 = generation();
        notify_from_host(OutputChange {
            device_id: Some("spk-1".into()),
            device_name: Some("Built-in Speakers".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        });
        assert!(wait_until_generation(gen1 + 1, Duration::from_secs(2)));
        assert!(wait_for(Duration::from_millis(300), || {
            received.lock().unwrap().len() == 1
        }));
        assert_eq!(
            received.lock().unwrap()[0].device_id.as_deref(),
            Some("spk-1")
        );

        drop(sub);

        let gen2 = generation();
        notify_from_host(OutputChange {
            device_id: Some("spk-2".into()),
            device_name: Some("External DAC".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        });
        assert!(wait_until_generation(gen2 + 1, Duration::from_secs(2)));
        // Wait briefly past subscriber dispatch to verify the dropped subscriber is not called.
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(received.lock().unwrap().len(), 1);
        let _ = take_changes();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn cross_thread_change_wakes_saved_engine_waker() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = take_changes();

        let wakes = Arc::new(AtomicUsize::new(0));
        let wakes_cb = Arc::clone(&wakes);
        let waker = crate::wake::Waker::new(move || {
            wakes_cb.fetch_add(1, Ordering::SeqCst);
            true
        });

        {
            let _entered = crate::wake::enter(&waker);
            let _ = take_changes();
        }
        // Outside `wake::enter`, current thread has no waker; emission happens on
        // the debouncer background thread and must still wake the saved `TAKER`.
        assert!(crate::wake::waker().is_none());

        let before = generation();
        notify_from_host(OutputChange {
            device_id: Some("line-out".into()),
            device_name: Some("Line Out".into()),
            reason: ChangeReason::DefaultDeviceChanged,
        });
        assert!(wait_until_generation(before + 1, Duration::from_secs(2)));
        assert!(wait_for(Duration::from_millis(300), || {
            wakes.load(Ordering::SeqCst) == 1
        }));

        // Clear saved test waker so later tests do not hold onto it.
        *TAKER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let _ = take_changes();
    }
}
