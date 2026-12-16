**English** · [简体中文](../zh-CN/Platforms/Linux.md)

# Linux

Bern supports two independent native Linux UI backends under `platform = "linux"`, both linking the Rust engine in-process and built on Linux:

- **GTK 4 + libadwaita (`ui = "gtk"`, default)** — targets distributions with **GTK 4.14+** and **libadwaita 1.5+** (such as Ubuntu 24.04+, Fedora 40+, Arch, and SteamOS).
- **Qt 6 Quick / QML (`ui = "qt"`)** — targets distributions with **Qt 6.4+** (`Qt6Quick`, `Qt6QuickControls2`, `Qt6Widgets`, `Qt6Svg`), adopting the native KDE Breeze style (`org.kde.desktop`) on KDE Plasma and `Fusion` inheriting the system `QPalette` on other desktop environments.

Apps that ship both toolkits declare two separate targets (for example `[targets.linux]` with `ui = "gtk"` and `[targets.linux_qt]` with `ui = "qt"`) and package them as distinct `-gtk` / `-qt` artifacts.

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

- **For Qt 6 (`ui = "qt"`)**: **CMake 3.21+**, a **C++20 compiler** (`g++` / `clang++`), and **Qt 6.4+** development packages:

```bash
# Debian / Ubuntu 24.04+
sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev \
  qt6-wayland-dev qml6-module-qtquick qml6-module-qtquick-controls \
  qml6-module-qtquick-layouts qml6-module-qtquick-templates \
  qml6-module-qtquick-window qml6-module-qtquick-effects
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

- **Header bars & sidebar**: Because libadwaita's sidebar header bar already displays the application title (and KDE's button layout shows the app icon), `SidebarHeader(role: title)` is omitted automatically on Linux. When `Sidebar` omits a fixed `width:`, Bern wraps the native `adw::NavigationSplitView` / `adw::OverlaySplitView` in a `gtk::Overlay` with an invisible edge resize strip so users can drag to resize the sidebar (`180–480px`) while preserving native narrow-window collapse; setting `Sidebar(persist_width: true)` remembers the dragged width in `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json`.
- **System tray & autostart**: `StatusItem` registers a **StatusNotifierItem** with **dbusmenu** (works on GNOME with AppIndicator, KDE Plasma, and wlroots/Wayland status bars) and keeps the process running after all windows close. `Switch(login_item: true)` manages an XDG autostart `.desktop` entry.
- **Custom media core**: `Video` exposes a `FrameSink` and GTK frame clock when the engine installs a custom `MediaKernel`.
- **WebPage and Ubuntu 24.04+ AppArmor**: When `webview = true` is enabled, `WebPage` uses WebKitGTK 6. On Ubuntu 24.04+, AppArmor restricts unprivileged user namespaces for binaries outside an installed AppArmor profile. The `.deb` package generated by `bern package` installs the required AppArmor profile automatically; when running an unpacked `.tar.gz` or local dev build on Ubuntu 24.04+, either install that profile or set `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` for local testing only.
- **File associations & icons**: `[[app.opens]]` writes `MimeType=` entries into the `.desktop` file. `[app.icon].linux` accepts a PNG or an entire `hicolor` theme directory.
- **Native views**: Co-located GTK 4 widgets mount via `NativeView(gtk: "...")`, and co-located Qt 6 Quick views mount via `NativeView(qt: "...")` (supporting both `.qt.cpp` C++20 `QQuickItem*` factories and `.qt.qml` QML components). See [Native views](../Topics/Native-Views.md).
- **OpenGL renderer preference (`prefer_gl_renderer = true`)**: Optional flag under `[targets.<name>]` for Linux GTK targets embedding OpenGL surfaces (such as `gtk::GLArea` inside a `NativeView`). When enabled, Bern sets `GSK_RENDERER=gl` on the single-threaded startup path before GTK initializes, taking effect only on Wayland with a hardware GPU and GTK >= 4.16. An explicit `GSK_RENDERER` environment variable always takes precedence.
- **Qt 6 styling & icons**: On KDE Plasma, `ui = "qt"` automatically selects `org.kde.desktop` (Breeze) when installed; on GNOME and other desktops it selects `Fusion` and inherits the platform `QPalette`. System freedesktop symbolic icons are loaded via `QIcon::fromTheme` with automatic `breeze`/`Adwaita` fallbacks and built-in SVG outlines.

## Packaging and signing

```bash
bern package --target linux
bern package --target linux_qt
```

`bern package` builds a release binary and creates two archives in `target/bern/dist/`:

- **GTK target (`ui = "gtk"`)**: `<Product>-<version>-linux-<arch>.deb` and `<Product>-<version>-linux-<arch>.tar.gz`.
- **Qt target (`ui = "qt"`)**: `<Product>-<version>-linux-<arch>-qt.deb` and `<Product>-<version>-linux-<arch>-qt.tar.gz`, declaring Qt 6 runtime dependencies in `DEBIAN/control` (`libqt6core6t64 | libqt6core6`, `libqt6gui6t64 | libqt6gui6`, `libqt6widgets6t64 | libqt6widgets6`, `libqt6qml6`, `libqt6quick6`, `libqt6quickcontrols2-6`, `libqt6svg6`, plus optional Qt Multimedia / Qt WebEngine packages).
