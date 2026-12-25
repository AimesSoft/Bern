# 全局快捷键（`bern::global_shortcut`）

*语言：[English](../../Reference/Global-Shortcuts.md) · 简体中文*

`bern::global_shortcut` 用于在桌面平台上注册系统级全局快捷键，使应用即使处于后台或无窗口聚焦状态也能响应热键触发。

## 平台支持

| 平台 | 底层机制 | 说明 |
| :--- | :--- | :--- |
| Windows | Win32 `RegisterHotKey` / `UnregisterHotKey` | 独立消息循环线程；无需管理员权限或底层键盘钩子；启用 `MOD_NOREPEAT`；已被其他应用占用时返回 `RegisterError::Taken` |
| macOS | Carbon `RegisterEventHotKey` / `UnregisterEventHotKey` | 注册到应用事件目标；无需「辅助功能」权限；冲突时返回 `RegisterError::Taken` |
| Linux（X11） | 运行时动态加载 `libX11.so.6` `XGrabKey` / `XUngrabKey` | 在 `DISPLAY` 已设置且 `WAYLAND_DISPLAY` 未设置时生效；忽略 Caps Lock / Num Lock 掩码；`BadAccess` 时返回 `RegisterError::Taken` |
| Linux（Wayland）、iOS、Android、tvOS、watchOS、Web | 空操作 | `supported()` 返回 `false`，调用均为无害空操作 |

## 引擎接口

```rust
use bern::global_shortcut::{self, Binding, RegisterError};

// 在引擎线程首次 `Engine::wake(&mut self)` 中：
// `queue_bindings` 捕获引擎唤醒器并异步排队系统注册，不阻塞等待 UI 主线程。
if global_shortcut::supported() {
    let _ = global_shortcut::queue_bindings(&[
        Binding { id: "play_pause".into(), keys: "cmd+alt+p".into() },
        Binding { id: "next".into(), keys: "cmd+alt+right".into() },
    ]);
}

// 在后台工作线程交互式改键、需要即时获知冲突反馈时：
if global_shortcut::supported() {
    let errors = global_shortcut::set_bindings(&[
        Binding { id: "play_pause".into(), keys: "cmd+alt+p".into() },
        Binding { id: "next".into(), keys: "cmd+alt+right".into() },
    ]);
    for err in errors {
        match err {
            RegisterError::Taken { id, keys } => { /* 提示用户热键已被占用 */ }
            RegisterError::Invalid { id, keys, message } => { /* 缺少修饰键或未知按键 */ }
            RegisterError::Unavailable { id, keys, message } => { /* 系统注册失败 */ }
        }
    }
}

// 在 `Engine::wake(&mut self)` 中消费触发事件：
for id in global_shortcut::take_triggered() {
    match id.as_str() {
        "play_pause" => { /* 执行播放/暂停 */ }
        "next" => { /* 执行下一首 */ }
        _ => {}
    }
}
```

## 约束与录键联动

- **强制包含修饰键**：全局快捷键必须至少包含一个修饰键（`cmd`、`ctrl`、`alt` 或 `shift`）。裸按键（如 `"space"` 或 `"k"`）会被 `parse_global_shortcut`、`queue_bindings` 与 `set_bindings` 以 `RegisterError::Invalid` 拒绝，避免应用劫持用户在其他软件中的正常打字。
- **引擎非阻塞注册与后台冲突检查分离**：在 macOS 上 Carbon 热键注册运行于主队列。在引擎线程（如启动期或首次 `Engine::wake`，此时 UI 主线程可能正等待引擎）中应调用 `global_shortcut::queue_bindings(&[...])` 捕获唤醒器并异步排队注册；仅在后台工作线程处理交互式改键、需要同步获取 `RegisterError::Taken` 冲突结果时调用 `global_shortcut::set_bindings(&[...])`。
- **`ShortcutInput` 录键自动暂停**：桌面后端（SwiftUI、WinUI 3、Qt、GPUI、GTK）在任意 `ShortcutInput` 进入录键态时自动调用 `bern::global_shortcut::set_suspended(true)`，并在录键完成、取消、失焦或卸载时自动调用 `set_suspended(false)`。用户按下已被自身占用的全局快捷键时会正常录入，而不会误触发后台动作。
- **清空全部绑定**：调用 `global_shortcut::clear()`（或 `queue_bindings(&[])`）可异步排队注销全部已注册的全局快捷键且不阻塞调用方，可在引擎线程 `Drop` 中安全调用。
