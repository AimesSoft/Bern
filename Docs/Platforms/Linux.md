**English** · [简体中文](../zh-CN/Platforms/Linux.md)

# Linux

Bern supports three first-class UI backends under `platform = "linux"`, all linking the Rust engine in-process and built on Linux:

- **GTK 4 + libadwaita (`ui = "gtk"`, default)** — targets distributions with **GTK 4.14+** and **libadwaita 1.5+** (such as Ubuntu 24.04+, Fedora 40+, Arch, and SteamOS).
- **Qt 6 Quick / QML (`ui = "qt"`, first-class optional, Linux-only)** — generates a native C++20 / Qt 6 Quick / QML CMake project (**CMake 3.16+**, **3.21+ recommended**, **Qt 6.4+**: `Qt6Quick`, `Qt6QuickControls2`, `Qt6Widgets`, `Qt6Svg`), adopting the native KDE Breeze style (`org.kde.desktop`) on KDE Plasma and `Fusion` inheriting the system `QPalette` on other desktop environments.
- **GPUI (`ui = "gpui"` / `ui = "gpui-md3e"`, first-class optional)** — unified GPU-rendered desktop backend (including the Material 3 Expressive variant); see the [GPUI platform guide](GPUI.md).

Apps that ship multiple Linux toolkits declare separate targets (for example `[targets.linux]` with `ui = "gtk"` and `[targets.linux_qt]` with `ui = "qt"`) and package them as distinct `-gtk` / `-qt` artifacts.

## Prerequisites

- **Rust 1.100+** (`rustup update`).
- **For GTK 4 (`ui = "gtk"`)**: **pkg-config**, **GTK 4.14+**, **libadwaita 1.5+**, and **GStreamer** (for media playback):

```bash
# Debian / Ubuntu 24.04+
sudo apt install pkg-config libgtk-4-dev libadwaita-1-dev gstreamer1.0-libav

# Fedora 40+
sudo dnf install pkgconf-pkg-config gtk4-devel libadwaita-devel
```

If your GTK target sets `webview = true`, also install the WebKitGTK 6 development package (e.g., `libwebkitgtk-6.0-dev` on Ubuntu/Debian or `webkitgtk6.0-devel` on Fedora).

- **For Qt 6 (`ui = "qt"`)**: **CMake 3.16+** (**3.21+ recommended**), a **C++20 compiler** (`g++` / `clang++`), and **Qt 6.4+** development packages:

```bash
# Debian / Ubuntu 24.04+
sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev \
  qt6-wayland-dev qml6-module-qtquick qml6-module-qtquick-controls \
  qml6-module-qtquick-layouts qml6-module-qtquick-templates \
  qml6-module-qtquick-window
# Optional: KDE Breeze QML style, Qt Multimedia (Video), and Qt WebEngine (WebPage)
sudo apt install qml6-module-org-kde-desktop qt6-multimedia-dev qt6-webengine-dev

# Fedora 40+
sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel \
  qt6-qtsvg-devel qt6-qtwayland-devel qt6-qtmultimedia-devel qt6-qtwebengine-devel
```

Verify your toolchain with:

```bash
bern doctor
```

## Configuration in `Bern.toml`

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
publisher = "Example Inc"   # Used in .deb Maintainer metadata

[app.icon]
default = "assets/icon.png"
linux = "assets/icons/hicolor"   # Optional: square PNG or hicolor icon theme directory

[app.icon.dark]
default = "assets/icon-dark.png"
linux = "assets/icons/hicolor-dark"  # Optional: dark-mode window and status icon

[targets.linux]
platform = "linux"
ui = "gtk"
# prefer_gl_renderer = true   # Optional: prefer GSK_RENDERER=gl on Wayland + hardware GPU + GTK >= 4.16

# Optional separate Qt 6 Quick / QML target
[targets.linux_qt]
platform = "linux"
ui = "qt"
```

## Build, run, and debug

```bash
# Build the native binary, .desktop entry, app CLI, and Skill
bern build --target linux
bern build --target linux_qt

# Build and start the app
bern run --target linux
bern run --target linux_qt
```

Build outputs under `target/bern/<target>/<Product>/`:

- `<app>` — native GTK 4 or Qt 6 application binary.
- `resources/` — bundled assets, translations, and optional `__bern_web_ui/`.
- `<bundle_id>.desktop` — freedesktop launcher entry.
- `bin/<app>` — generated app CLI.
- `skills/<app>/SKILL.md` — generated agent Skill.

Drive the running app via its CLI:

```bash
target/bern/linux/Tasks/bin/tasks --help
target/bern/linux/Tasks/bin/tasks window screenshot --output linux.png
```

Useful debugging environment variables:

| Variable | Effect |
| --- | --- |
| `BERN_APPEARANCE=light\|dark` | Overrides system light/dark color scheme. |
| `BERN_MOTION=reduce` | Disables spring animations and forces reduced motion. |
| `BERN_MOTION_LOG=1` | Prints element motion transforms to stderr. |
| `BERN_TRACE=<rules>` | Enables performance tracing (or pass `--trace` to `bern run`). |
| `BERN_SNAPSHOT_DIR=<dir>` | Saves automatic window snapshots to `<dir>`. |
| `BERN_QT_STYLE=<style>` | Overrides the Qt Quick Controls 2 style for `ui = "qt"` (e.g., `org.kde.desktop` or `Fusion`). |

## Platform behavior and adaptations

### GTK 4 vs. Qt 6 comparison

| Area | GTK 4 (`ui = "gtk"`, default) | Qt 6 Quick / QML (`ui = "qt"`) |
| --- | --- | --- |
| Toolkit & styling | GTK 4.14+ + libadwaita 1.5+ | Qt 6.4+ Quick / QML (`org.kde.desktop` / Breeze on KDE Plasma, switching to `Fusion` when `WindowSet(palette:)` or `WindowSet(dynamic_color:)` is declared; `Fusion` + system `QPalette` elsewhere) |
| `chrome: unified` & `MenuBar` | Packs native `PopoverMenuBar` into `adw::HeaderBar` (hiding redundant title when page has none) | Enables `Qt::FramelessWindowHint`, 4-edge/4-corner `startSystemResize`, and a windowed `1px` `control.border` hairline; merges `MenuBar` into a single `32px` menu + drag + caption strip, or uses the `36px` `Header` for drag + caption buttons when no `MenuBar` is declared (auto-hidden when `immersive` is true) |
| `Sidebar` & `SidebarHeader(role: title)` | Omits `role: title`; adds an invisible overlay edge resize strip (`180–480px`) with `persist_width: true` saved under `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json` | Omits `role: title`; renders a `240px` default (or explicit `width:`) sidebar panel with `collapsed` toggle |
| `StatusItem` & autostart | StatusNotifierItem + dbusmenu; XDG autostart `.desktop` entry | `QSystemTrayIcon` + `QMenu`; XDG autostart `.desktop` entry |
| `Video` & media | Custom `MediaKernel` (`FrameSink` + GTK frame clock) / GStreamer | Custom `MediaKernel` (`FrameSink`) / optional `Qt6::Multimedia` (`QMediaPlayer`) |
| `WebPage` | WebKitGTK 6 (requires AppArmor profile on Ubuntu 24.04+) | Optional `Qt6WebEngineQuick` with ephemeral per-view `QQuickWebEngineProfile`, `cookies_file`/`cookie_domain`, `user_agent`, `close_on` selector interception, and `init_script` injection; degrades to an `EmptyState` placeholder with "Open in Browser" when WebEngine is absent |
| Desktop `overlay` | Translucent frameless overlay window with hover controls, drag-to-move, and per-button click-through (`set_input_region`) | Translucent frameless always-on-top overlay window (`QWidget` + `QPainter`) with `TextEffect`, ruby annotations, `lit`/`route` progress, click-through with unlocked button holes, drag persistence, and `Window(overlay:)` placement |
| `Tooltip` | Supports `content`, `keys`, and two-stage `detail:` expansion | Supports `content` and `keys` (two-stage `detail:` expansion is not yet rendered) |
| `NativeView` | `gtk: "native/foo.gtk.rs"` (`impl IsA<gtk::Widget>`) | `qt: "native/foo.qt.cpp"` (`QQuickItem* build(...)`) and `qt: "native/foo.qt.qml"` (`B::QmlNativeHost` with `bernProps` / `bernActions` / `bernTheme`) |

- **Window chrome (`unified` and `borderless`)**: On Qt 6, `chrome: unified` on standard windows enables `Qt::FramelessWindowHint`, four-edge and four-corner `startSystemResize` handles, and a subtle `1px` `control.border` frame while windowed (for legibility on Wayland compositors without server-side shadows). When a `MenuBar` is declared, it merges into a single `32px` top strip containing the menus, `WindowDragArea`, and `WindowButtons`; without a `MenuBar`, the `36px` `Header` hosts the drag region and caption buttons. Both automatically hide when `immersive` is true. `chrome: borderless` hides the title bar and frame altogether, delegating dragging to `WindowDragArea`.
- **GPUI window frame (client-side decorations)**: When the [GPUI backend](GPUI.md) draws its own frame on Linux (a desktop without server-side decorations, or `chrome: unified`), a floating window draws its own shadow, a `1px` outline, and rounded corners in a transparent padding around the content, and the edges that resize it lie in that padding. Maximized windows, windows tiled on any side, and full-screen windows are square, with no shadow, outline, or resize edges. The content bounds without the shadow padding are always reported to the compositor as the xdg-shell window geometry, so the compositor's focus ring, tiling layout, and snapping follow the content. Tiling compositors such as niri only report tiling to applications when configured to: enable `prefer-no-csd`, or add a window rule with `tiled-state true` for tiled windows, so tiled windows drop the shadow and outline.
- **Header bars & sidebar**: Because libadwaita's sidebar header bar already displays the application title (and Qt 6's window title bar already shows the app icon and name), `SidebarHeader(role: title)` is omitted automatically on both Linux GTK 4 and Qt 6. On GTK 4, when `Sidebar` omits a fixed `width:`, Bern wraps the native `adw::NavigationSplitView` / `adw::OverlaySplitView` in a `gtk::Overlay` with an invisible edge resize strip so users can drag to resize the sidebar (`180–480px`) while preserving native narrow-window collapse; setting `Sidebar(persist_width: true)` remembers the dragged width in `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json`.
- **System tray & autostart**: On GTK 4, `StatusItem` registers a **StatusNotifierItem** with **dbusmenu** (working on GNOME with AppIndicator, KDE Plasma, and wlroots/Wayland status bars); on Qt 6, it uses `QSystemTrayIcon` with a native `QMenu`. Both keep the process running after all windows close, and `Switch(login_item: true)` manages an XDG autostart `.desktop` entry.
- **Custom media core**: On GTK 4, `Video` exposes a `FrameSink` and GTK frame clock when the engine installs a custom `MediaKernel`; on Qt 6, `Video` supports custom `MediaKernel` (`FrameSink`) and optional `Qt6::Multimedia` (`QMediaPlayer`).
- **WebPage**: On GTK 4, enabling `webview = true` uses WebKitGTK 6. On Ubuntu 24.04+, AppArmor restricts unprivileged user namespaces for binaries outside an installed AppArmor profile. The `.deb` package generated by `bern package` installs the required AppArmor profile automatically; when running an unpacked `.tar.gz` or local dev build on Ubuntu 24.04+, either install that profile or set `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` for local testing only. On Qt 6, `WebPage` uses optional `Qt6WebEngineQuick` when installed, creating an ephemeral per-view `QQuickWebEngineProfile` (`offTheRecord`) with `cookies_file`/`cookie_domain` injection, custom `user_agent`, `close_on` CSS selector interception (`bern-web-page://close`), `init_script` document-creation injection, and same-view new-window handling; if `Qt6WebEngineQuick` is not enabled in the build, it automatically degrades to an `EmptyState` placeholder with an "Open in Browser" button (`QDesktopServices::openUrl`).
- **Desktop overlays (`bern::overlay`)**: Both GTK 4 and Qt 6 install a native Linux overlay host so `bern::overlay::supported()` returns `true`. Qt 6 renders translucent frameless always-on-top overlays with `TextEffect` (`None`/`Shadow`/`Outline`), ruby annotations, 60fps `route` progress lighting, hover controls, click-through (using input masks on Wayland and a click-through surface paired with a masked button strip on X11 so text is never clipped), drag-to-move with saved anchor persistence, and `Window(overlay:)` beside-overlay placement.
- **File dialogs, associations & icons**: Both backends support native file open/save dialogs (GTK file chooser portal / `QFileDialog`), `Drop`, keyboard shortcuts and `ShortcutInput`, `runtime_palette`, `animated_svg`, `app_icons`, and `vertical_sliders`. `[[app.opens]]` writes `MimeType=` entries into the `.desktop` file, and `[app.icon].linux` accepts a PNG or an entire `hicolor` theme directory.
- **Native views**: Co-located GTK 4 widgets mount via `NativeView(gtk: "...")`, and co-located Qt 6 Quick views mount via `NativeView(qt: "...")` — supporting both `.qt.cpp` (`QQuickItem* build(Props const&, Actions const&, Theme const&)`) and `.qt.qml` (via `B::QmlNativeHost`, injecting `bernProps`, `bernActions`, and `bernTheme`). See [Native views](../Topics/Native-Views.md).
- **OpenGL renderer preference (`prefer_gl_renderer = true`)**: Optional flag under `[targets.<name>]` for Linux GTK targets embedding OpenGL surfaces (such as `gtk::GLArea` inside a `NativeView`). When enabled, Bern sets `GSK_RENDERER=gl` on the single-threaded startup path before GTK initializes, taking effect only on Wayland with a hardware GPU and GTK >= 4.16. An explicit `GSK_RENDERER` environment variable always takes precedence.
- **Qt 6 styling & icons**: On KDE Plasma, `ui = "qt"` automatically selects `org.kde.desktop` (Breeze) when installed; when an application declares a runtime theme binding (`WindowSet(palette:)` or `WindowSet(dynamic_color:)`), Bern selects `Fusion` on KDE as well so native controls respond to runtime palette, dynamic color, and accent updates instead of remaining pinned to KDE's `Kirigami.Theme` / `KColorScheme`. On GNOME and other desktops it selects `Fusion` and inherits the platform `QPalette`. When `WindowSet(dynamic_color:)` evaluates to `false`, both GTK 4 and Qt 6 stop following desktop highlight colors and fall back to `[theme].brand_seed` (or Adwaita Blue on GTK 4 / neutral blue on Qt 6 when `brand_seed` is omitted). System freedesktop symbolic icons are loaded via `QIcon::fromTheme` with automatic `breeze`/`Adwaita` fallbacks and built-in SVG outlines.

### Quitting from the Qt system tray

When a window needs confirmation, the Qt Quick host raises it and calls `QWindow::requestActivate()`. The desktop decides whether to grant focus. Choosing Quit again while a decision is pending requests focus for the same window and keeps the existing confirmation open.

## Ejecting to standalone native projects

Both Linux backends support `bern eject`: GTK 4 exports a standalone Cargo project, while Qt 6 exports a standalone CMake project supporting **both `--engine source` and `--engine prebuilt`** (bundling `lib/<arch>/libbern_app.a` in prebuilt mode):

```bash
# Standalone Qt 6 CMake project with full Rust source or prebuilt static engine
bern eject --target linux_qt --engine source --out ./ejected-qt
bern eject --target linux_qt --engine prebuilt --out ./ejected-qt-prebuilt

# Build directly with CMake (no bern CLI required)
cmake -S ./ejected-qt -B ./ejected-qt/build && cmake --build ./ejected-qt/build
```

See [Ejecting to standalone native projects](../Topics/Eject.md) for full details.

## Packaging and signing

```bash
bern package --target linux
bern package --target linux_qt
```

`bern package` builds a release binary and creates two archives in `target/bern/dist/`:

- **GTK target (`ui = "gtk"`)**: `<Product>-<version>-linux-<arch>.deb` and `<Product>-<version>-linux-<arch>.tar.gz`.
- **Qt target (`ui = "qt"`)**: `<Product>-<version>-linux-<arch>-qt.deb` and `<Product>-<version>-linux-<arch>-qt.tar.gz` with **zero GTK runtime dependencies**, declaring Qt 6 runtime dependencies in `DEBIAN/control` (`libqt6core6t64 | libqt6core6`, `libqt6gui6t64 | libqt6gui6`, `libqt6widgets6t64 | libqt6widgets6`, `libqt6qml6`, `libqt6quick6`, `libqt6quickcontrols2-6`, `libqt6svg6`, plus optional Qt Multimedia / Qt WebEngine packages).
