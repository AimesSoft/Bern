# Global Shortcuts (`bern::global_shortcut`)

*Language: English · [简体中文](../zh-CN/Reference/Global-Shortcuts.md)*

`bern::global_shortcut` registers system-wide keyboard shortcuts on desktop hosts so application commands can run even when no window has focus.

## Platform support

| Platform | Mechanism | Notes |
| :--- | :--- | :--- |
| Windows | Win32 `RegisterHotKey` / `UnregisterHotKey` | Dedicated message-loop thread; no elevated privileges or keyboard hooks; uses `MOD_NOREPEAT`; reports `RegisterError::Taken` when another app already owns the shortcut |
| macOS | Carbon `RegisterEventHotKey` / `UnregisterEventHotKey` | Registered on the application event target; does not require Accessibility permission; reports `RegisterError::Taken` on conflict |
| Linux (X11) | Runtime-loaded `libX11.so.6` `XGrabKey` / `XUngrabKey` | Active when `DISPLAY` is set and `WAYLAND_DISPLAY` is unset; ignores Caps Lock / Num Lock masks; reports `RegisterError::Taken` on `BadAccess` |
| Linux (Wayland), iOS, Android, tvOS, watchOS, Web | No-op | `supported()` returns `false`; calls are harmless no-ops |

## Engine API

```rust
use bern::global_shortcut::{self, Binding, RegisterError};

// Check whether the current host supports system-wide shortcuts.
if global_shortcut::supported() {
    let errors = global_shortcut::set_bindings(&[
        Binding { id: "play_pause".into(), keys: "cmd+alt+p".into() },
        Binding { id: "next".into(), keys: "cmd+alt+right".into() },
    ]);
    for err in errors {
        match err {
            RegisterError::Taken { id, keys } => { /* notify user */ }
            RegisterError::Invalid { id, keys, message } => { /* missing modifier or unknown key */ }
            RegisterError::Unavailable { id, keys, message } => { /* OS failure */ }
        }
    }
}

// Inside `Engine::wake(&mut self)`:
for id in global_shortcut::take_triggered() {
    match id.as_str() {
        "play_pause" => { /* dispatch play/pause */ }
        "next" => { /* dispatch next */ }
        _ => {}
    }
}
```

## Rules and recording coordination

- **Modifier required**: Every global shortcut must include at least one modifier key (`cmd`, `ctrl`, `alt`, or `shift`). Bare keys such as `"space"` or `"k"` are rejected by `parse_global_shortcut` and `set_bindings` with `RegisterError::Invalid` so applications cannot hijack normal typing in other programs.
- **Automatic suspension during `ShortcutInput` recording**: Desktop frontends (SwiftUI, WinUI 3, Qt, GPUI, GTK) automatically call `bern::global_shortcut::set_suspended(true)` when any `ShortcutInput` enters recording mode and `set_suspended(false)` when recording ends, cancels, loses focus, or unmounts. Pressing an already-bound global shortcut therefore records the combination instead of triggering its background action.
- **Clearing all bindings**: Call `global_shortcut::clear()` (or `set_bindings(&[])`) to unregister every active global shortcut immediately.
