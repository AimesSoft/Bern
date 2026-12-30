**English** · [简体中文](../zh-CN/Platforms/GPUI.md)

# GPUI (Optional Unified Desktop)

Bern includes two optional **GPUI** desktop backends that render unified GPU-accelerated interfaces on **macOS, Windows, and Linux**:

- **`ui = "gpui"`**: Bern's own self-drawn visual system (`bern-surface` over `BernTheme`, shared with the Web target).
- **`ui = "gpui-md3e"`**: A **Material 3 Expressive** desktop backend powered by `gpui-kit-material` with Material HCT dynamic color palettes (and `WindowSet(palette:)` runtime overrides), sharing the same GPUI runtime, system integration, media/WebPage hosts, and `NativeView(gpui: "...")` pipeline.

Neither backend is the default for any platform—you opt into them explicitly in `Bern.toml` when you want identical GPU-rendered chrome across all three desktop systems alongside (or instead of) the native backends.

## Choosing between `ui = "gpui"` and `ui = "gpui-md3e"`

| Aspect | `ui = "gpui"` | `ui = "gpui-md3e"` |
| --- | --- | --- |
| **Target IDs** | `gpui-macos`, `gpui-windows`, `gpui-linux` | `gpui-md3e-macos`, `gpui-md3e-windows`, `gpui-md3e-linux` |
| **Visual system** | Bern's own `bern-surface` specification over `BernTheme` (shared with Web) | Material 3 Expressive powered by `gpui-kit-material` + `gpui-component` |
| **Color & theming** | `BernTheme` light/dark/high-contrast palette from `[theme].brand_seed` + `WindowSet(palette:)` | Material HCT dynamic color (`Spec2025`, `TonalSpot`) from `[theme].brand_seed` (or Material Baseline fallback) + `WindowSet(palette:)` role overlay |
| **Motion** | `BernTheme` & `style!` springs (reduced motion aware) | Material 3 Expressive `MotionScheme::Expressive` (auto-switches to `MotionScheme::Standard` when Reduce Motion is enabled) + `style!` springs |
| **Icons** | Bern bundled SVG catalog + app SVG icons | Bern semantic icon names mapped to embedded Rounded Material Symbols via `CompositeAssets`, with automatic fallback to app & Bern SVGs |
| **Dependency & build isolation** | Links `bern-gpui` with `DefaultKit` only (zero `gpui-kit-material` / `gpui-component` deps); builds in `target/bern-glue-gpui` | Links the standalone `bern-gpui-md3e` kit crate (`Md3eKit`) alongside `bern-gpui`; builds in `target/bern-glue-gpui-md3e` so caches stay isolated |
| **Runtime, IPC & `NativeView`** | Full GPUI runtime, CLI/Skill, `StatusItem`, `MenuBar`, `WebPage`, `Video`, `NativeView(gpui:)`, `bern eject`, `bern package` | Identical runtime, system integration, media/WebPage hosts, CLI/Skill, `NativeView(gpui:)`, `bern eject`, and `bern package` |

## Prerequisites

- **Rust 1.100+** (`rustup update`).
- Platform GPU/windowing build dependencies on the host you build for:
  - **macOS**: Standard Xcode Command Line Tools (no separate Metal compiler toolchain required; shaders compile at runtime via `runtime_shaders`). `WebKit`, `AVFoundation`, `CoreMedia`, and `ServiceManagement` are built into macOS.
  - **Windows**: Visual Studio C++ build tools + Windows 11 SDK (`rc.exe` / `fxc.exe`) and Rust `stable-msvc`. `WebPage` uses the installed Microsoft Edge WebView2 Runtime; built-in media playback uses Windows Media Foundation (`IMFMediaEngine`).
  - **Linux**: X11/Wayland, font, and GPU development headers plus a Vulkan or OpenGL ES driver (or Mesa software rendering). At runtime, `WebPage` dynamically loads WebKitGTK (`libwebkit2gtk-4.1.so.0` + `libgtk-3.so.0`) and built-in media playback dynamically loads GStreamer (`libgstreamer-1.0.so.0` + `libgstapp-1.0.so.0`) with zero link-time requirement when unused:

```bash
# Debian / Ubuntu
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev libssl-dev
```

## Configuration in `Bern.toml`

Give each desktop OS its own target entry with `ui = "gpui"` (Bern's `bern-surface` look) or `ui = "gpui-md3e"` (Material 3 Expressive via `gpui-kit-material`):

```toml
[targets.gpui_macos]
platform = "macos"
ui = "gpui"

[targets.gpui_windows]
platform = "windows"
ui = "gpui"

[targets.gpui_linux]
platform = "linux"
ui = "gpui"
```

Or opt into Material 3 Expressive across the three desktop platforms:

```toml
[targets.gpui_md3e_macos]
platform = "macos"
ui = "gpui-md3e"

[targets.gpui_md3e_windows]
platform = "windows"
ui = "gpui-md3e"

[targets.gpui_md3e_linux]
platform = "linux"
ui = "gpui-md3e"
```

Both `ui = "gpui"` and `ui = "gpui-md3e"` targets can coexist in the same `Bern.toml` with the default native targets (`swiftui`, `winui3`, `gtk`). Use `--target` to select which one to build or run. To plug in third-party Rust GPUI visual kits via `[kits.<name>]` and `kit = "<name>"`, see [GPUI UI kits](../Topics/GPUI-Kits.md) and [Backend & GPUI kit audit](../Topics/Backend-Audit.md).

## Build, run, and debug

```bash
# Check feature coverage for a GPUI or Material 3 Expressive target
bern check --target gpui_macos
bern check --target gpui_md3e_macos

# Build the GPUI binary, generated app CLI, and Skill
bern build --target gpui_macos
bern build --target gpui_md3e_macos

# Build and launch the GPUI app
bern run --target gpui_macos
bern run --target gpui_md3e_macos
```

Default `ui = "gpui"` builds compile into `target/bern-glue-gpui` using `bern_gpui::kit::DefaultKit`, while `ui = "gpui-md3e"` (or `ui = "gpui"` with `kit = "md3e"`) links the standalone `bern-gpui-md3e` crate and builds into `target/bern-glue-gpui-md3e`—so switching between kits never invalidates another kit's build cache.

Because both `ui = "gpui"` and `ui = "gpui-md3e"` link `bern-gpui` and the same Rust engine in-process and expose the same IPC channel as the native desktop targets, the generated app CLI, UI session commands (`back`, `focus`, `set_file`, `window.*`, close confirmation protocol), `BERN_TRACE` UI spans, and Skill work identically:

```bash
target/bern/gpui_macos/bin/tasks --help
target/bern/gpui_macos/bin/tasks window screenshot --output gpui.png
```

Useful debugging environment variables:

| Variable | Effect |
| --- | --- |
| `BERN_WINDOW_OFFSCREEN=1` | Moves newly opened GPUI windows off-screen—useful for running automated UI/CLI checks without stealing focus on an active desktop. |
| `BERN_APPEARANCE=light\|dark` | Overrides system light/dark appearance. |
| `BERN_MOTION=reduce\|slow` | Disables springs or slows them 10× for frame-by-frame inspection. |
| `BERN_MOTION_LOG=1` | Logs active spring animations to stderr. |
| `BERN_MEDIA_LOG=1` | Logs video-to-kernel media handoff diagnostics. |
| `BERN_TRACE=<rules>` | Enables performance tracing (or use `bern run --trace ...`). |
| `BERN_GPUI_UNCAPPED=0\|1` | Overrides Wayland uncapped frame pacing on Linux (defaults to enabled on `niri` for active, visible, non-resizing windows; set `0` to force standard `wl_surface::frame` callback pacing or `1` to enable on other Wayland compositors). |
| `BERN_GPUI_FRAME_PACING=0\|1` | Overrides refresh-interval-aware Wayland `calloop` timer pacing when uncapped mode is active (off by default for `ui = "gpui"`, on by default for `ui = "gpui-md3e"` on Linux). |
| `BERN_GPUI_UNCAPPED_PIN=0\|1` | Controls pinning the UI main thread to performance cores on hybrid Linux CPUs for `ui = "gpui-md3e"` (set `0`/`false`/`off`/`no` to disable). |
| `BERN_GPUI_PROFILE=0\|1` | Prints periodic 120-draw GPUI layout/prepaint/paint/input/present stage averages to stderr. |
| `BERN_WGPU_BACKEND=auto\|gl\|vulkan\|vulkan-first` | Overrides wgpu backend selection on Linux (targets using `gpui-pre-wgpu`; `ui = "gpui-md3e"` defaults to `vulkan-first` on Linux while keeping hardware GPUs above software renderers). |
| `BERN_WGPU_ASYNC_PRESENT=0\|1` | Enables or disables asynchronous offscreen wgpu presentation on non-GL backends (`ui = "gpui-md3e"` defaults to `1` on Linux). |
| `BERN_WGPU_PRESENT_MODE=<list>` | Comma-separated wgpu present-mode preference (`immediate`, `mailbox`, `fifo_relaxed`, `fifo`). |
| `BERN_WGPU_FRAME_LATENCY=<n>` | Overrides `desired_maximum_frame_latency` for wgpu surfaces (clamped to at least `1`, defaults to `2`). |
| `BERN_WGPU_TIMING=0\|1` / `BERN_WGPU_INFO=0\|1` | Logs periodic 120-frame synchronous wgpu acquire/render/present timings or initial surface present-mode capabilities to stderr. |

## Platform behavior and adaptations

- **Close confirmation**: Across desktop GPUI platforms (macOS, Windows, Linux, and FreeBSD), a pending `Window(confirm_close:)` prompt renders above in-window modals, isolates keyboard and IME focus while active, and suppresses transient popups beneath it. In-window modals dim and block the entire window (including unified/inline title-bar content) while keeping window caption buttons above the modal scrim so clicking the window close button requests confirmation without dismissing the modal. Tab and Shift+Tab move between confirmation buttons without layout shift; Escape cancels the close request (and pressing Enter or Space before selecting a button also defaults to Cancel), leaving the underlying modal open.
- **Full desktop IR parity**: Supports all desktop Bern components, features, styles, and motion tokens—including `Table`/`TableColumn`/`TableMenu`, `List`, `Inspector`, `Marquee`, `WindowButtons`, `Slot`, `Sidebar(fallback:)`, `Drop(opens:)`, `WindowRole::Settings` and `WindowRole::Dialog` (modal blocking), `Window(confirm_close:)`, `WindowSet(palette:)`, `Text(lit*)`, `TextInput(current:)`, `paste:`, `Rail(overhang:)`, `idle_area`, `glow_opacity`, `Stack` border/hover styles, pure-Rust animated `Svg` (`BSVG`), and opt-in in-process `javascript = true`.
- **Unified visual system (`ui = "gpui"`, `bern-surface`)**: Lowers self-drawn controls through `bern-surface` over `BernTheme` (shared with the Web target), delivering identical high-contrast neutral palettes, translucent surfaces, perpendicular white capsule slider thumbs, runtime semantic palette overrides, spacing, rounded corners, and spring physics across macOS, Windows, Linux, and Web.
- **Material 3 Expressive visual system (`ui = "gpui-md3e"`, `gpui-kit-material`)**:
  - **Component coverage**: Renders desktop buttons, switches, checkboxes, pickers/comboboxes, horizontal and vertical sliders (including continuous controlled dragging and hover reporting), linear and ring progress indicators, text/number/date/time/shortcut/color inputs, forms, split views, tabs, toolbars, search fields and command palettes, menus, popovers, alerts, modals, bottom sheets, tables, lists, tree views, reorderable lists, banners, disclosures, tooltips, badges, avatars, skeletons, query states, and the video control bar using Material 3 Expressive styling via `gpui-kit-material` and `gpui-component`.
  - **Dynamic color & runtime palettes**: Derives Material 3 Expressive light/dark color roles from `[theme].brand_seed` using Material HCT dynamic color (`Spec2025`, `TonalSpot`), falls back to Material's Baseline scheme when no seed is configured, and overlays `WindowSet(palette:)` runtime JSON role overrides (accent/primary, surface containers, text/icon roles, outlines, status colors, and scrim) cleanly on top. On Linux, `[theme].dynamic_color = true`—or the runtime `WindowSet(dynamic_color: <bool>)` toggle, which starts the watcher and overrides the compile-time default whenever bound—follows the system dynamic seed at runtime (DankMaterialShell `dms-colors.json` first, XDG portal `accent-color` fallback) and repaints open windows when it changes; an explicit `WindowSet(palette:)` accent or `WindowSet(accent:)` takes precedence over the dynamic seed.
  - **Motion & icons**: Uses `MotionScheme::Expressive` (automatically falling back to `MotionScheme::Standard` when system Reduce Motion is active) alongside `style!` springs, and resolves icons by mapping Bern semantic icon names to embedded Rounded Material Symbols first, with automatic fallback via `CompositeAssets` to `icons/<name>.svg` (application-owned and Bern bundled SVGs) for unmapped names.
  - **Shared runtime parity**: Reuses the exact same `ui = "gpui"` runtime, IPC/CLI/Skill, native system integration, native `WebPage`, built-in media executors, `NativeView(gpui: "...")`, `bern eject`, and `bern package` pipelines.
- **Native system integration**:
  - **Menu bar**: Native macOS `MenuBar` (`platform = "macos"`).
  - **Status item (`StatusItem`)**: Native tray icon and dynamic menu on all three platforms (macOS `NSStatusBar`, Windows `Shell_NotifyIconW`, Linux D-Bus `StatusNotifierItem` + `com.canonical.dbusmenu`), keeping the app alive after the last window closes and launching silently with `--at-login`.
  - **Open at Login (`Switch(login_item: true)`)**: macOS `SMAppService` (with LaunchAgent fallback when unbundled), Windows `HKCU\...\Run` registry, and Linux XDG Autostart `.desktop`.
  - **Desktop overlays (`bern::overlay`)**: On Linux, GPUI registers a native overlay host (`bern::overlay::supported()` returns `true`), using `wlr-layer-shell` (`Layer::Overlay`) on Wayland compositors that support it (falling back to a transparent floating window otherwise) and `_NET_WM_STATE_ABOVE` + X11 `ShapeInput` click-through on X11, with `TextEffect`, ruby annotations, `lit`/`route` progress, drag-to-move persistence, and `Window(overlay:)` beside-overlay placement.
- **Native embedded `WebPage`**: Uses native platform WebViews (`WKWebView` on macOS, `WebView2` on Windows, `WebKitGTK` on Linux) supporting `cookies_file`, `cookie_domain`, `user_agent`, `close_on`, and `init_script`, plus native WebKit `content_mode` on macOS (Windows and Linux emit the standard build warning and keep the engine default mode, matching WinUI 3 and GTK). On Linux X11 it reparents into the GPUI window; on pure Wayland sessions it embeds directly inside the GPUI view via an in-process Wayland `wl_shm` bridge with pointer, scroll, and keyboard forwarding instead of opening a separate top-level window.
- **Media playback (`Video`)**: Ships built-in native media executors on all three platforms (macOS `AVFoundation`, Windows `IMFMediaEngine`, Linux `GStreamer`) along with GPUI's standard `Video(controls:)` playback control bar. When an application supplies its own `MediaKernel`, the application kernel continues to take priority automatically.
- **Native views**: Both `ui = "gpui"` and `ui = "gpui-md3e"` mount co-located GPUI views through `NativeView(gpui: "...")` (keeping `Fallback` for non-GPUI targets). See [Native views](../Topics/Native-Views.md).

## Packaging and signing

`bern package` produces distributable artifacts for all three desktop targets in both `ui = "gpui"` and `ui = "gpui-md3e"` modes into `target/bern/dist/`:

```bash
# macOS: signed (and optionally notarized) .dmg disk image (also works with gpui_md3e_macos)
bern package --target gpui_macos

# Windows: portable .zip (with optional signtool signing via BERN_WINDOWS_CERTIFICATE)
bern package --target gpui_windows

# Linux: portable .tar.gz plus .deb package (when dpkg-deb is available)
bern package --target gpui_linux
```

Signing environment variables (`BERN_MACOS_DEV_SIGNING_IDENTITY`, `BERN_MACOS_SIGNING_IDENTITY`, `BERN_MACOS_NOTARY_PROFILE`, `BERN_WINDOWS_CERTIFICATE`, `BERN_WINDOWS_PASSWORD`, `BERN_WINDOWS_TIMESTAMP`) match the native desktop targets.
