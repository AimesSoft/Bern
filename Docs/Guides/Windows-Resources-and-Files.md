**English** · [简体中文](../zh-CN/Guides/Windows-Resources-and-Files.md)

# Multi-Window, Resources & Files

This guide covers declarative windows, system tray and menu bar integration, bundled assets, and cross-platform file access.

## 1. Declarative multi-window (`WindowSet` & `Window`)

Declare all application windows in one `WindowSet` at your root component:

```rust
#[component]
pub fn app(
    app: my_app::Client,
    windows: AppWindows,
    #[session] main_draft: MainDraft,
    #[session] settings_draft: SettingsDraft,
) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(
                id: main,
                title: tr! { "zh-Hans" => "主窗口", "en" => "Main" },
                initial: open,
                width: 960,
                height: 640,
                min_width: 720,
                min_height: 480
            ) {
                main_view(app: app)
            }
            Window(
                id: settings,
                title: tr! { "zh-Hans" => "设置", "en" => "Settings" },
                role: settings,
                width: 520,
                confirm_close: settings_draft.dirty,
                close_message: tr! { "zh-Hans" => "要保存更改吗？", "en" => "Save your changes?" }
            ) {
                settings_view(app: app)
            } => app.save_settings(settings_draft.name)
        }
    }
}
```

- **Native vs. virtual automatically**: desktop targets and iPadOS open native OS windows; iPhone, Android, Web, watchOS, and tvOS automatically present secondary windows as native sheets, full-screen covers, or dialogs while keeping the exact same `windows.<id>.open()` / `close()` / `activate()` commands.
- **Multi-instance keyed windows & drag handles**: declare `multi: true` on a secondary `Window` to open multiple concurrent instances keyed by a string (`windows.<id>.open(key)`, `close(key)`, `activate(key)`), read the active instance key via `window.key`, and wrap custom header regions of `chrome: borderless` windows in `WindowDragArea` so dragging stays scoped to the handle while interactive controls inside remain clickable.
- **Close confirmation protocol**: setting `confirm_close:` and binding a save command (`=> app.save_settings(...)`) wires up native Save / Discard / Cancel prompts for both window closes and application quit requests (`Cmd+Q`, `Ctrl+Q`, quit menus, and browser `beforeunload`) — and works identically over the app CLI (`window close` → `ConfirmationRequired` → `window confirm-close`).

## 2. Desktop system integration (`StatusItem` & `MenuBar`)

Inside `WindowSet`, you can also declare desktop system surfaces:

- **`StatusItem`** — system tray / menu bar status icon (monochrome SVG icon + `CommandItem` menu + optional `Switch(login_item: true)` for launch at login on desktop targets).
- **`MenuBar`** — macOS top menu bar integration and Linux Qt 6 window menu bar (blending with `chrome: unified`), merging `CommandMenu(role: file | edit | view | window | help | app | about)` into standard system menus alongside custom menus.
- **Floating utility windows** — anchor overlay windows or configure custom tool window behavior (`chrome: unified` / `borderless`, `always_on_top:`, `hide_on_deactivate:`, `no_activate: true`, `WindowDragArea`, `idle_after:`, `immersive:`).

## 3. Bundled resources (`[resources]`)

Declare static assets (images, sample media, icons, fonts, animated SVGs) relative to `Bern.toml`:

```toml
[resources]
paths = ["images", "media/intro.mp4"]
```

- In **`ui!`**, reference bundled assets by declared relative path: `Image(source: "images/cover.png")`.
- In **your Rust engine**, resolve them via `bern::resources::Resources::host()` without assuming macOS `.app`, Android `assets/`, or Windows directory layouts:

```rust
let source = bern::media::MediaSource::resource(&resources, "media/intro.mp4")?;
```

## 4. App icons (`[app.icon]`)

Provide a single square PNG for all targets, or specify per-platform native icon assets:

```toml
[app.icon]
default = "assets/icon.png"
macos = "assets/AppIcon.icon"        # PNG, .icns, or Icon Composer .icon
ios = "assets/AppIcon.icon"          # PNG, .appiconset, or Icon Composer .icon
tvos = "assets/AppIcon.brandassets"  # PNG (auto-layered) or .brandassets
windows = "assets/app.ico"           # PNG or .ico
linux = "assets/hicolor"             # PNG or hicolor icon theme dir
android = "assets/android-res"       # PNG or Android res dir
browser = "assets/icon.svg"          # PNG, SVG, or favicon folder
titlebar = "assets/brand-mark.svg"   # Optional: monochrome SVG, square PNG, or .ico for window title bars

# Optional dark-mode icon for platforms whose native icon format does not
# embed light and dark appearances together (Windows, Linux, GPUI, PNG Web/iOS).
# Shorthand `dark = "assets/icon-dark.png"` inside `[app.icon]` is also accepted.
[app.icon.dark]
default = "assets/icon-dark.png"
windows = "assets/app-dark.ico"      # Optional: PNG or .ico
linux = "assets/hicolor-dark"        # Optional: PNG or hicolor icon theme dir
# titlebar = "assets/titlebar-dark.ico"  # Optional: overrides dark title-bar icon (SVGs auto-tint)
```

Runtime alternate icons can be declared under `[app.alternate_icons]` and switched via `WindowSet(icon:)`. When `[app.icon.dark]` (or `[app.icon].dark`) is declared and no alternate icon is active, Windows title bars/frames/status icons, Linux GTK and Qt 6 window/status icons, GPUI window icons, PNG Web favicons, and PNG iOS asset catalogs switch automatically between the light and dark icons according to the active appearance. When `[app.icon].titlebar` is declared, platforms that render a window title-bar logo (Windows) display it in the top-left of the title bar while keeping the main application icon for the executable, taskbar, and switcher; a monochrome SVG is automatically rendered in black on light title bars and white on dark title bars (preserving SVG opacity).

## 5. Picking, saving, dropping & opening files

Bern unifies user-selected files across desktop paths, Android SAF `content://` URIs, and Web `blob:` URLs through `MediaSource` and `bern::files`:

- **File / folder / photo picker**: `Button(id: open, label: ..., pick: draft.file, files: "video") => app.open(draft.file)` (use `files: "folder"` for directories, `files: "photo"` to open the system photo library picker on iOS and Android with automatic fallback to image file picking on desktop and Web, or bind a `Vec<MediaSource>` draft for multi-file selection).
- **Native save dialog**: `Button(id: export, label: ..., save: draft.out, suggested_name: tr! { ... }) => app.export(draft.out)`.
- **Drag and drop**: wrap a surface in `Drop(value: draft.dropped, files: "video") { ... } => app.open(draft.dropped)`.
- **System file associations**: declare `[[app.opens]]` in `Bern.toml` so OS "Open With" routes files to your app:

```toml
[[app.opens]]
files = ["mp4", "mkv"]
menu = { "zh-Hans" = "打开视频", "en" = "Open Video" }
```

- **Reading and writing files in the engine**: use `source.file_name()`, `source.open()`, `bern::files::read(&url)`, `bern::files::write(&target, &bytes)`, `bern::files::list(&dir)`, and `bern::files::walk(&dir)` — they transparently handle local paths, `file:` URLs, Android `content://` trees (via JNI), and Web `blob:` / `save:` / `download:` targets.
- **Serving in-memory images**: expose dynamically generated or decrypted images from your Rust engine to UI `Image` views via `bern::files::serve`.
