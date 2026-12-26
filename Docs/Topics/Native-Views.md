**English** · [简体中文](../zh-CN/Topics/Native-Views.md)

# Co-located native views (`NativeView`)

Updated: 2026-12-13. When an application needs a platform-specific control or surface that Bern's standard component set does not expose (such as AppKit `NSLevelIndicator` / `NSDatePicker`, WinUI 3 `NumberBox` / `CalendarView`, Android `AndroidView(RatingBar / CalendarView)`, GTK 4 `LevelBar` / `Calendar`, Qt 6 `QQuickItem` / QML views, or a custom GPUI / Web canvas), `NativeView` embeds co-located native source files right beside the `.rs` UI file that declares it.

Unlike runtime bridge escape hatches, `NativeView` keeps all semantics, localized strings, CLI entries and fallback behavior in the Rust declaration:

- **Co-located files**: Backend paths (`swiftui`, `winui3`, `compose`, `gtk`, `qt`, `gpui`, `web`) resolve relative to the declaring `.rs` file. `gpui` serves both `ui = "gpui"` and `ui = "gpui-md3e"`. Directory scanning (`sources = "pkg/src"`) skips `*.gtk.rs`, `*.gpui.rs`, `*.native.rs`, companion directories (`*.gtk/`, `*.gpui/`, `*.native/`), and dedicated native directories containing `mod`/`entry`/`index` `.gtk.rs` or `.gpui.rs` automatically.
- **No runtime internals exposed**: Each backend generates narrow, strongly typed `Props`, `Actions` and `Theme` structs for the view instead of exposing `BernRuntime` internals.
- **Mandatory CLI entries**: Every `NativeView` must declare at least one `NativeAction`, `NativeNumber`, `NativeBool` or `NativeInput` child. All seven backends register those entries automatically under `<component>.<view>.<entry>` so `ui inspect`, `ui activate`, `ui set-number`, `ui set-bool`, `ui edit` and `ui submit` work without piercing native widget trees.
- **Default full-width layout**: Without an explicit `width:` prop, `NativeView` fills the container's available width across all seven backends so native panels align cleanly inside `Column` layouts. Pass `width:` for a fixed width.
- **Localization and linting**: Pass user-visible text via `NativeText(name:, content: tr! { ... })` or entry `label:`s. The compiler also runs a lightweight lint over co-located native files and warns on obvious hardcoded display strings (suppress individual lines with `// bern-ignore-l10n`).
- **Progressive cross-platform coverage**: Provide `Fallback { ... }` for targets without a native file. Targets that have neither a matching backend file nor a `Fallback` fail at `bern check` / `bern build`.

## When to use `NativeView`

`NativeView` is intentionally a **narrow boundary for genuine native surfaces**, not a default shortcut whenever a general UI capability is missing from Bern. Reaching for `NativeView` for reusable UI behavior locks that capability inside a single app, creates per-platform maintenance overhead, and easily leaves other targets behind on `Fallback`.

| Situation | Preferred path | Examples |
| --- | --- | --- |
| Direct control over a native surface, rendering pipeline, or platform SDK | `NativeView` | Video playback surface, Metal / WGPU / OpenGL / Vulkan canvas, map or WebView, third-party native SDK widget, platform-unique control with no cross-app abstraction |
| Reusable UI semantics, typography, motion, chrome, or standard control behavior | Extend Bern across all seven backends | Streaming text transitions, translucent or blur chrome, scroll and focus behavior, layout modifiers, standard component options |

Before introducing a `NativeView`, check whether the feature truly needs application-level control over native handles (like a rendering canvas) or whether it is a general primitive that Bern itself should provide. If it belongs in the second group, add it to Bern's IR and implement it natively across all seven backends (`swiftui`, `winui3`, `gtk`, `qt`, `compose`, `gpui`, `web`) instead of working around it per app.

## Declaration structure

```rust
NativeView(
    id: meter,
    label: tr! { "zh-Hans" => "原生电平仪表", "en" => "Native Level Meter" },
    swiftui: "meter.swiftui.swift",
    winui3: "meter.winui3.cpp",
    compose: "meter.compose.kt",
    gtk: "meter.gtk.rs",
    qt: "meter.qt.cpp",
    gpui: "meter.gpui.rs",
    web: "meter.web.js",
) {
    NativeText(name: heading, content: tr! { "zh-Hans" => "原生电平与步进器", "en" => "Native Meter & Stepper" })
    NativeDraft(name: hover, value: draft.hover_level)
    NativeNumber(id: level, label: tr! { "zh-Hans" => "电平", "en" => "Level" }, current: app.level, min: 0, max: 10, step: 1) => app.set_level(app.level)
    NativeBool(id: boosted, label: tr! { "zh-Hans" => "增强模式", "en" => "Boost Mode" }, checked: app.boosted) => app.set_boosted(app.boosted)
    NativeAction(id: reset, label: tr! { "zh-Hans" => "重置", "en" => "Reset" }) => app.reset()
    Fallback {
        Slider(id: level_fallback, label: tr! { "zh-Hans" => "电平", "en" => "Level" }, current: app.level, min: 0, max: 10) => app.set_level(app.level)
    }
}
```

## Generated types per backend

For each `NativeView`, the backend exposes:

- Every `NativeValue(name:, value:)` and `NativeText(name:, content:)` as a read-only field in `Props`.
- Every `NativeDraft(name:, value:)` as a read-only field in `Props` and a `set_<name>` / `set<Name>` callback in `Actions`.
- Every entry (`NativeAction`, `NativeNumber`, `NativeBool`, `NativeInput`) with its localized `<id>_label` / `<id>Label` in `Props`, current value (`level`, `boosted`, `date`, plus `min` / `max` / optional `step` for `NativeNumber`), and its typed callback in `Actions` (`reset`, `set_level` / `setLevel`, `set_boosted` / `setBoosted`, `set_date` / `setDate`).
- A read-only `Theme` with `dark` / `is_dark` and semantic colors (`accent`, `surface`, `text_primary` / `textPrimary`, `text_secondary` / `textSecondary`, `border` mapped to `control.border`). On GPUI (`ui = "gpui"` / `ui = "gpui-md3e"`), `Theme` also provides `popup_surface` (`popup.surface`) and `popup_border` (`popup.border`) for floating overlays and native tooltip cards.

| Backend | File suffix | Entry point & naming | `Props` read model | Build integration |
| --- | --- | --- | --- | --- |
| SwiftUI | `.swift` | `struct <IdPascal>NativeView: View { let props: <IdPascal>NativeProps; let actions: <IdPascal>NativeActions; let theme: BernNativeTheme }` (`camelCase` fields) | Direct values (SwiftUI tracks `@Observable` reads automatically) | Passed directly by original path to `swiftc` (or rewritten into `Sources/` for `swiftui-16`) |
| WinUI 3 / Islands | `.cpp` / `.inl` | `inline xaml::UIElement build(Props const& props, Actions const& actions, Theme const& theme)` inside `namespace native_<sym>` (`snake_case` fields) | Reactive getters `std::function<T()>` read inside `Reactive::Run(...)` | `#include "<abs_path>"` inside `app_ui.inl` (compiled for both `bern::winui` with `BERN_WINUI=1` and `bern::islands` with `BERN_WINUI=0`) |
| Compose | `.kt` | `@Composable fun NativeContent(props: Props, actions: Actions, theme: Theme)` in `<pkg>.native_<sym>` (`camelCase` fields) | Direct immutable `data class` values on each recomposition | Emitted into `<pkg>/native_<sym>/NativeContent.kt` and preserved in Gradle `Mirror` |
| GTK 4 | `.gtk.rs` | `pub fn build(props: Props, actions: Actions, theme: Theme) -> impl IsA<gtk::Widget>` inside `mod native_<sym>` (`snake_case` fields) | Reactive getters `Rc<dyn Fn() -> T>` read inside `bern_gtk::reactive::effect(...)` | `#[path = "<abs_path>"] mod impl_;` inside generated `app/src/ui.rs` |
| Qt 6 (Linux) | `.qt.cpp` / `.qt.qml` | C++20 `inline QQuickItem* build(Props const& props, Actions const& actions, Theme const& theme)` inside `namespace native_<sym>` (`snake_case` fields), or QML item receiving `bernProps` / `bernActions` / `bernTheme` | Reactive getters `std::function<T()>` in C++ (`Reactive::Run(...)`) or `QVariantMap` properties in QML | `.qt.cpp` included inside `app_ui.cpp`; `.qt.qml` embedded in `app_native.qrc` via `B::QmlNativeHost` |
| GPUI (`ui = "gpui"` / `ui = "gpui-md3e"`) | `.gpui.rs` | `pub fn render(props: Props, actions: Actions, theme: Theme) -> impl IntoElement` inside `mod native_<sym>` (`snake_case` fields) | Direct snapshot values per render frame | `#[path = "<abs_path>"] mod impl_;` inside generated `app/src/ui.rs` (`ui = "gpui-md3e"` reuses `gpui: "<file>.gpui.rs"`) |
| Web | `.js` | `export function mount({ host, props, actions, theme, effect, onCleanup })` (`camelCase` fields) | Reactive getters `() => val` read inside the passed `effect(...)`; dispose in `onCleanup(...)` | Emitted as ES module `native/<sym>.js`, statically imported by `app.js` and included in `bern package` |

### Scalar & draft type mapping

| Rust type | SwiftUI | WinUI 3 / Islands | Compose | GTK 4 / GPUI | Qt 6 | Web |
| --- | --- | --- | --- | --- | --- | --- |
| `bool` | `Bool` | `bool` | `Boolean` | `bool` | `bool` | `boolean` |
| `i64` | `Int64` | `int64_t` | `Long` | `i64` | `int64_t` | `number` |
| `f64` | `Double` | `double` | `Double` | `f64` | `double` | `number` |
| `String` | `String` | `winrt::hstring` | `String` | `String` | `QString` | `string` |
| `Option<f64>` | `Double?` | `std::optional<double>` | `Double?` | `Option<f64>` | `std::optional<double>` | `number \| null` |

## Multi-file native views

When a native implementation grows beyond a single file, Bern discovers companion files automatically using either of two conventions relative to the entry file declared on `NativeView`:

1. **Sibling `<stem>/` companion subdirectory**: Place a directory next to the entry file matching its file stem (for example `canvas.gtk/` next to `canvas.gtk.rs`, or `canvas.web/` next to `canvas.web.js`). All companion files with matching backend extensions inside that directory tree are collected automatically.
2. **Dedicated directory (`mod.<backend>.<ext>`, `index.<backend>.<ext>`, or `entry.<backend>.<ext>`)**: Place the entry file inside its own folder (for example `canvas/mod.gtk.rs`, `canvas/index.web.js`, or `canvas/entry.swiftui.swift`). All companion files with matching extensions in that folder tree are collected automatically while skipping dotfiles, other declared entry files, and files or subdirectories tagged for other backends.

```text
ui/src/
├── panel.rs
├── surface.web.js            # Convention 1: sibling <stem>/ directory
├── surface.web/
│   └── helper.js
└── canvas/                   # Convention 2: dedicated directory
    ├── mod.gtk.rs
    └── renderer.rs
```

Companion files must stay inside the project root and go through the same hardcoded-text l10n lint as entry files.

| Backend | Allowed companion extensions | Build & `eject` behavior |
| --- | --- | --- |
| SwiftUI | `.swift` | Compiled alongside the entry file; `eject` copies entry and companions into the ejected Swift sources with no external paths |
| WinUI 3 / Islands | `.cpp`, `.inl`, `.h`, `.hpp` | Included relative to the entry file; `eject` copies entry and companions into the ejected native tree with no external paths |
| Compose | `.kt` | Each companion's existing `package` line is replaced with `package <pkg>.native_<sym>` and emitted under `<pkg>/native_<sym>/<rel_path>`, preserved in Gradle `Mirror` and `eject` |
| GTK 4 / GPUI | `.rs` | Relative Rust module paths work from the entry file; `eject` copies entry and companions into the ejected crate preserving relative layout with no external paths |
| Qt 6 (Linux) | `.cpp`, `.inl`, `.h`, `.hpp`, `.qml`, `.js` | C++ companions resolve relative to the `.qt.cpp` entry file; QML/JS companions are embedded under `qrc:/bern/native/<sym>/` alongside the `.qt.qml` entry; `eject` copies entry and companions into `native/<sym>/` with no external paths |
| Web | `.js`, `.mjs`, `.css` | Single-file views stay at `native/<sym>.js`; multi-file views emit as `native/<sym>/<entry_filename>` with companions at `native/<sym>/<rel_path>` (`src/native/...` on `eject`) so relative ESM imports (`./helper.js`, `./<stem>/helper.js`) resolve natively |

## Platform notes

- **Apple (`swiftui`)**: One `.swift` file serves macOS, iOS, tvOS and watchOS; branch platform-specific controls with `#if os(macOS) ... #else ... #endif`.
- **Windows (`winui3`)**: `app_ui.inl` compiles once in `bern::winui` (`BERN_WINUI == 1`) and once in `bern::islands` (`BERN_WINUI == 0`). Use the shared `xaml::` / `controls::` / `media::` aliases and guard WinUI 3-only controls (such as `controls::NumberBox`) with `#if BERN_WINUI`. Capture WinRT handles by value in `Reactive::Run([=]() mutable { ... })`.
- **Android (`compose`)**: Use standard Compose Material 3 composables or embed classic Android widgets through `androidx.compose.ui.viewinterop.AndroidView`. Omit `package` declarations in `*.compose.kt`; the generator hoists your `import` lines under the per-view subpackage.
- **Linux (`gtk`)**: `bern-gtk` re-exports `gtk`, `adw`, `gio` and `glib`. Read `props` inside `bern_gtk::reactive::effect(...)` and guard widget signal callbacks against re-entrant sync updates.
- **Linux (`qt`)**: `.qt.cpp` files are included directly inside `namespace native_<sym>`, so omit top-level `#include` lines and `Q_OBJECT` macros (use `QQuickItem` + Qt 6 Scene Graph `QSG*` / `QSGRendererInterface` APIs for GPU-accelerated rendering, `QQuickPaintedItem`, or QML via `B::CreateQmlItem`). `.qt.qml` files mount through `B::QmlNativeHost` with reactive `bernProps`, `bernActions`, and `bernTheme` bindings.
- **Desktop GPU (`gpui` / `gpui-md3e`)**: Targets using `ui = "gpui-md3e"` reuse the same `gpui: "<file>.gpui.rs"` file and `render(props, actions, theme)` entry point as `ui = "gpui"`, receiving the active Material 3 Expressive theme colors (including `popup_surface` and `popup_border`) through `Theme`.
- **Web (`web`)**: Use the `effect` and `onCleanup` callbacks passed into `mount(...)` instead of re-importing `./bern.js` directly. Browser-native ESM URL imports work directly without a bundler.

## Verification (`examples/native-controls`)

Multi-backend showcase in [examples/native-controls](../../examples/native-controls/) (`meter` and `calendar` views). Verified on 2026-11-19 / 2026-11-20:

- **macOS (SwiftUI + AppKit)**: Built and run on real macOS (`NSLevelIndicator` + `Gauge` + `Stepper` + `NSDatePicker`); full CLI end-to-end verification (`ui inspect`, `set-number`, `set-bool`, `edit`, `set-language`, `activate`) passed.
- **Windows 11 (WinUI 3)**: Built and run on real Windows 11 (`ProgressBar` + `NumberBox` + `ToggleSwitch` + `CalendarView`); full-width layout and full CLI end-to-end verification passed.
- **Windows 10 VM (XAML Islands)**: Run on Windows 10 Pro 22H2 (`ProgressBar` + `-`/`+` stepper + `ToggleSwitch` + `CalendarView`); full-width layout and full CLI end-to-end verification passed.
- **Ubuntu Linux VM (GTK 4 / libadwaita)**: Built and run on GNOME Wayland (`gtk::LevelBar` + `gtk::SpinButton` + `gtk::ToggleButton` + `gtk::Calendar`); full-width layout and full CLI end-to-end verification passed.
- **iOS 26.5 Simulator (iPhone 17 Pro)**: Built and run (`Gauge` + `ProgressView` + `Stepper` + graphical `DatePicker`); full-width layout and full CLI end-to-end verification passed.
- **Android Emulator (Pixel 9 Pro XL)**: Built APK, installed and launched (`CircularProgressIndicator` + `AndroidView(RatingBar)` + `FilterChip` + `AndroidView(CalendarView)`); full-width rendering verified visually. Remote Android CLI over `adb forward` was not separately verified.
- **GPUI (macOS)**: Built and run offscreen (`meter.gpui.rs` segmented meter + `calendar.gpui.rs` calendar grid); full-width rendering and CLI operations (`ui inspect`, `set-number`, `set-bool`) verified.
- **Web**: Passed `bern check`, unit tests and code generation; not yet run interactively in a browser.
