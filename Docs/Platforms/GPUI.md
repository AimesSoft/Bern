**English** · [简体中文](../zh-CN/Platforms/GPUI.md)

# GPUI (Optional Unified Desktop)

Bern includes two optional **GPUI** desktop backends that render unified GPU-accelerated interfaces on **macOS, Windows, and Linux**:

- **`ui = "gpui"`**: Bern's own self-drawn visual system (`bern-surface` over `BernTheme`, shared with the Web target).
- **`ui = "gpui-md3e"`**: A **Material 3 Expressive** desktop backend powered by `gpui-kit-material` with Material HCT dynamic color palettes (and `WindowSet(palette:)` runtime overrides), sharing the same GPUI runtime, system integration, media/WebPage hosts, and `NativeView(gpui: "...")` pipeline.

Neither backend is the default for any platform—you opt into them explicitly in `Bern.toml` when you want identical GPU-rendered chrome across all three desktop systems alongside (or instead of) the native backends.

## Prerequisites

- **Rust 1.100+** (`rustup update`).
- Platform GPU/windowing build dependencies on the host you build for:
  - **macOS**: Standard Xcode Command Line Tools (no separate Metal compiler toolchain required; shaders compile at runtime via `runtime_shaders`). `WebKit`, `AVFoundation`, `CoreMedia`, and `ServiceManagement` are built into macOS.
  - **Windows**: Visual Studio C++ build tools + Windows 11 SDK (`rc.exe` / `fxc.exe`) and Rust `stable-msvc`. `WebPage` uses the installed Microsoft Edge WebView2 Runtime; built-in media playback uses Windows Media Foundation (`IMFMediaEngine`).
  - **Linux**: X11/Wayland, font, and GPU development headers plus a Vulkan or OpenGL ES driver (or Mesa software rendering). At runtime, `WebPage` dynamically loads WebKitGTK (`libwebkit2gtk-4.1.so.0` + `libgtk-3.so.0`) and built-in media playback dynamically loads GStreamer (`libgstreamer-1.0.so.0` + `libgstapp-1.0.so.0`) with zero link-time requirement when unused:

```bash
# Debian / Ubuntu
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev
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

Both `ui = "gpui"` and `ui = "gpui-md3e"` targets can coexist in the same `Bern.toml` with the default native targets (`swiftui`, `winui3`, `gtk`). Use `--target` to select which one to build or run.

## Build, run, and debug

```bash
# Check feature coverage for a GPUI target (replace with gpui_md3e_macos for Material 3 Expressive)
bern check --target gpui_macos

# Build the GPUI binary, generated app CLI, and Skill
bern build --target gpui_macos

# Build and launch the GPUI app (or --target gpui_md3e_macos)
bern run --target gpui_macos
```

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

## Platform behavior and adaptations

- **Full desktop IR parity**: Supports all desktop Bern components, features, styles, and motion tokens—including `Table`/`TableColumn`/`TableMenu`, `List`, `Inspector`, `Marquee`, `WindowButtons`, `Slot`, `Sidebar(fallback:)`, `Drop(opens:)`, `WindowRole::Settings` and `WindowRole::Dialog` (modal blocking), `Window(confirm_close:)`, `WindowSet(palette:)`, `Text(lit*)`, `TextInput(current:)`, `paste:`, `Rail(overhang:)`, `idle_area`, `glow_opacity`, `Stack` border/hover styles, pure-Rust animated `Svg` (`BSVG`), and opt-in in-process `javascript = true`.
- **Unified visual system (`ui = "gpui"`, `bern-surface`)**: Lowers self-drawn controls through `bern-surface` over `BernTheme` (shared with the Web target), delivering identical high-contrast neutral palettes, translucent surfaces, perpendicular white capsule slider thumbs, runtime semantic palette overrides, spacing, rounded corners, and spring physics across macOS, Windows, Linux, and Web.
- **Material 3 Expressive visual system (`ui = "gpui-md3e"`, `gpui-kit-material`)**: Renders desktop controls with Material 3 Expressive components, shapes, and typography via `gpui-kit-material`, generates light/dark color roles with Material HCT dynamic color, respects `WindowSet(palette:)` runtime overrides, and maps Bern semantic icons to Material Symbols—while keeping full runtime parity with `ui = "gpui"` (system integration, native `WebPage`, built-in media executors, and `NativeView(gpui:)`).
- **Native system integration**:
  - **Menu bar**: Native macOS `MenuBar` (`platform = "macos"`).
  - **Status item (`StatusItem`)**: Native tray icon and dynamic menu on all three platforms (macOS `NSStatusBar`, Windows `Shell_NotifyIconW`, Linux D-Bus `StatusNotifierItem` + `com.canonical.dbusmenu`), keeping the app alive after the last window closes and launching silently with `--at-login`.
  - **Open at Login (`Switch(login_item: true)`)**: macOS `SMAppService` (with LaunchAgent fallback when unbundled), Windows `HKCU\...\Run` registry, and Linux XDG Autostart `.desktop`.
- **Native embedded `WebPage`**: Uses native platform WebViews (`WKWebView` on macOS, `WebView2` on Windows, `WebKitGTK` on Linux) supporting `cookies_file`, `cookie_domain`, `user_agent`, and `close_on`, plus native WebKit `content_mode` on macOS (Windows and Linux emit the standard build warning and keep the engine default mode, matching WinUI 3 and GTK).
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
