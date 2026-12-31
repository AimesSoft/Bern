**English** · [简体中文](../zh-CN/Platforms/Windows.md)

# Windows

Bern compiles the Windows target (`platform = "windows"`) to a native **C++/WinRT** executable linking the Rust engine in-process, targeting **Windows 10 version 2004 (build 19041) or newer** with zero .NET dependency and Microsoft's signed App-Local VC++ runtime DLLs bundled beside the executable. Windows targets must be built on Windows.

By default, Bern builds a **dual-frontend executable**: when the system has **Windows App Runtime 2**, it renders with **WinUI 3** (Fluent 2 + Mica backdrop); otherwise, it falls back seamlessly at launch to the inbox **XAML Islands** frontend.

## Prerequisites

- **Windows 10/11 host** (x64 or arm64).
- **Rust 1.100+** targeting the MSVC toolchain (`rustup default stable-msvc`).
- **Visual Studio 2022 or newer** with the **"Desktop development with C++"** workload (Visual Studio Build Tools are sufficient).
- **Windows 11 SDK** (providing `cppwinrt.exe`), installed through the Visual Studio Installer.

Verify your environment before building:

```powershell
bern doctor
```

## Configuration in `Bern.toml`

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
publisher = "Example Inc"

[app.icon]
default = "assets/icon.png"
windows = "assets/app.ico"   # Optional: PNG or multi-size .ico
titlebar = "assets/brand-mark.svg"  # Optional: monochrome SVG, square PNG, or .ico for the window title bar

[app.icon.dark]
default = "assets/icon-dark.png"
windows = "assets/app-dark.ico"  # Optional: dark-mode title bar and window icon
# titlebar = "assets/titlebar-dark.ico"  # Optional: dark title-bar override (SVGs auto-tint light/dark)

[targets.windows]
platform = "windows"
ui = "winui3"
# Default dual frontends; restrict only if you want a single frontend:
# frontends = ["winui3", "xaml-islands"]
# Default standard per-user Windows Installer (.msi); set "exe" for the single-window Direct2D installer:
# installer = "msi"
```

### Frontend selection (`frontends`)

| `frontends` | Runtime requirement | Behavior |
| --- | --- | --- |
| `["winui3", "xaml-islands"]` *(default)* | None (works out of the box on Windows 10 2004+) | Uses WinUI 3 when Windows App Runtime 2 is available; falls back seamlessly to inbox XAML Islands otherwise. |
| `["winui3"]` | Windows App Runtime 2 | Smaller binary; prompts the user to install Windows App Runtime if absent. |
| `["xaml-islands"]` | None (inbox Windows 10 2004+) | Always uses system XAML Islands without linking WinUI 3 headers. |

## Build, run, and debug

```powershell
# Build the native executable, generated app CLI, and Skill
bern build --target windows

# Build and launch the application
bern run --target windows
```

For WinUI 3 builds, set `BERN_WINDOWS_STARTUP=auto` to construct the page and menus while XAML initializes the compositor, then activate the window after layout. Each rendering callback has a low-priority dispatcher fallback so the window can open even when composition is paused. This order applies only to a single ordinary primary window with a unified title bar. Reopens, file activation, status items, applications declaring dialogs, attached windows and custom icons keep their existing order.

`BERN_WINDOWS_STARTUP=parallel` additionally lets an engine built for background initialization start on a COM MTA worker while WinUI 3 initializes. Select it only if the engine factory can run without UI thread services, a synchronous clipboard request or a thread-bound resource. A new single primary window is created on the UI thread while the factory finishes. UI callbacks and activation messages wait for the snapshot, handlers and window to be installed. Thread or COM initialization failure uses the ordinary path. An engine error is reported once. This mode has the same window restrictions as `auto` and leaves system XAML startup unchanged.

On WinUI 3 with a unified menu, the first outer `SplitPane` builds both panes immediately. The root attaches both panes in their original order during `Loading`, after the native title bar receives the menu. After the first composition, the window activates on the next `Rendering` event so the panes can use the new client height. The dispatcher fallback also completes the tree before activation. A window command can complete this step synchronously. Nested splits and all later mounts keep the ordinary order. A page that requests `default_focus` at mount attaches its panes and activates synchronously before the focus timer can run.

A native view can register a static `bern::Host::WinUIStartup` callback inside `#if BERN_WINUI && BERN_FIRST_FRAME` to begin independent device preparation after the process claims its single-instance slot. The callback must return immediately, must not access XAML or the engine, and must keep a fallback for unavailable devices. No device is created by the runtime for views without a callback.

On memory-constrained builders, set `CARGO_BUILD_JOBS=1` for the build process to compile the generated Windows C++ files one at a time. Each compiler invocation releases its memory before the next file. Large interfaces are compiled in groups of whole components. Each group uses a separate compile command. The linker reads the group objects from a response file. Each selected front end defines its own styles, native views and windows once. The compiler options and the choice of front ends stay the same.

Windows reports full-screen windows as `FullScreen`. Restore returns to the previous normal or maximized window. Restoring a minimized window first returns to its previous presentation. In either Windows front end, leaving full screen while minimized or inactive defers maximization until the window is active. An asynchronous save cannot close a reopened window or a draft edited again while saving. WinUI 3 also retains the normal restore bounds across the presenter switch. Confirmed close leaves full screen before releasing the title bar input site. Cancelling a close keeps full screen. A quit request waits for the matching confirmation or save. Cancellation, a changed draft, save failure or a failed presenter restore stops the quit. Each presentation timeout applies only to its own command and window instance. Leaving full screen restores fixed and borderless window constraints. A failed native confirmation cancels that request without closing the window. Dialog windows use their own native buttons for close confirmation so the same XAML root never needs a second dialog. A second dialog on the same owner is rejected while the first is open.

Closing an owner directly leaves it open if its dialog has unsaved changes requiring confirmation, a pending decision or a save in progress. Close the dialog first if the owner itself needs to show a confirmation. When quitting the app, the host resolves the child first and waits for the native dialog to finish closing before asking about the owner. Edits during a save invalidate its close decision while the save continues. If native presentation fails after a dialog draft has changed, opening or activating that dialog again retries the same mounted content once the root is available.

During close confirmation, the dialog blocks pointer and keyboard edits and returns focus to the previous field on cancellation if that field is still available. A retained dialog reports itself as hidden and unfocused until it opens again. It follows language and appearance changes while hidden.

**First-build note**: On the first build, Bern runs `cppwinrt.exe` to generate C++/WinRT projection headers under `target/bern-winrt/` and builds a precompiled header (about 2.4 GB per build profile). Subsequent incremental builds reuse the precompiled header and typically finish in a few seconds.

Drive the running app via the generated app CLI in `target/bern/windows/bin/`:

```powershell
target\bern\windows\bin\tasks.exe --help
target\bern\windows\bin\tasks.exe window screenshot --output win.png
```

Useful debugging environment variables:

| Variable | Effect |
| --- | --- |
| `BERN_FORCE_ISLANDS=1` | Forces the XAML Islands fallback on machines that already have Windows App Runtime 2 installed. |
| `BERN_APP_RUNTIME=installed\|inbox\|none` | Restricts which Windows App Runtime source startup checks, for testing runtime fallback paths. |
| `BERN_APPEARANCE=light\|dark` | Overrides system light/dark theme. |
| `BERN_FRAME_RATE=1` | Shows WinUI XAML frame-rate counters on every window. |
| `BERN_TRACE=<rules>` | Enables performance tracing (or pass `--trace` to `bern run`). |
| `BERN_SNAPSHOT_DIR=<dir>` | Writes window snapshots into `<dir>`. |

## Platform behavior and adaptations

- **Title bar & sidebar**: The custom Fluent title bar already displays the app icon (from `.ico` bitmaps) and title, so `SidebarHeader(role: title)` is omitted automatically on Windows.
- **System tray & login**: `StatusItem` creates a Windows notification area icon with a native popup menu and keeps the process alive after all windows close. `Switch(login_item: true)` toggles per-user Windows startup registration.
- **Custom media core**: `Video` provides a `SwapChainPanel` and vertical-blank frame clock when a custom `MediaKernel` is registered.
- **WebView**: `WebPage` uses WebView2 when `webview = true` is set on the target.
- **Markdown**: Inline Markdown (`Text(markdown)`) strips markup to plain text on Windows.
- **Menu bar**: `MenuBar` renders as a native WinUI 3 / XAML Islands `MenuBar` on the primary standard window (secondary, dialog, utility, and settings windows do not mount it). On WinUI 3, when the primary window declares `chrome: unified`, the `MenuBar` merges directly into the native `TitleBar` strip alongside the icon, page tools, drag area, and caption buttons; otherwise (and on XAML Islands) it appears as a dedicated row above the content.
- **Secrets**: `bern::secrets` encrypts each secret with per-user Windows DPAPI (`CryptProtectData`, bound to the application ID and key name via `OptionalEntropy`) and writes the ciphertext atomically under `%LOCALAPPDATA%\<bundle_id>\bern-credentials\`. This removes Windows Credential Manager's 2560-byte blob limit for larger payloads (such as cookies or multi-account credentials) with no prompts, while lazily migrating and cleaning up older Windows Credential Manager entries on read, write, and delete.
- **Native views**: Co-located WinUI 3 / C++ views mount via `NativeView(windows: "...")`. See [Native views](../Topics/Native-Views.md).

## Packaging and signing

```powershell
bern package --target windows
```

`bern package --target windows` compiles a release build and writes two artifacts under `target\bern\dist\`:

- `<app>-<version>-windows-<arch>.msi` *(default)* — standard per-user Windows Installer package (no administrator privileges or UAC prompt required; built with Windows' built-in `makecab.exe` and `msi.lib`, no WiX required; purely declarative tables with no custom action binaries; includes a native directory-picker wizard and remembers custom install locations across upgrades from earlier `.msi` or legacy `-setup.exe` installations; populates PE `File.Version` and `MsiFileHash` while removing legacy `uninstall.exe` and uninstall registry entries; supports `msiexec /i <pkg>.msi INSTALLDIR="D:\Apps\MyApp" /qn` silent install and native Settings > Apps uninstall). Set `installer = "exe"` under `[targets.windows]` to build the single-window Direct2D `<app>-<version>-windows-<arch>-setup.exe` instead.
- `<app>-<version>-windows-<arch>.zip` — portable archive containing the app, App-Local CRT DLLs, CLI, and Skill.

When `Bern.toml` declares custom Windows target names (for example `[targets.windows-win11]` and `[targets.windows-win10]` for single-frontend splits), the target name replaces `windows` in the artifact file names (`<app>-<version>-<target>-<arch>.msi`, `-setup.exe`, and `.zip`) so builds do not overwrite one another in `target\bern\dist\`.

Without a code-signing certificate, Windows SmartScreen warns users about an unsigned binary. Set either a certificate thumbprint in your Windows certificate store or a `.pfx` file path to sign both the app binaries and the installer with SHA-256 timestamping:

```powershell
# Using a certificate already installed in the current user's store
$env:BERN_WINDOWS_CERTIFICATE = "0123456789ABCDEF..."
bern package --target windows

# Or using a .pfx file
$env:BERN_WINDOWS_CERTIFICATE = "C:\certs\release.pfx"
$env:BERN_WINDOWS_CERTIFICATE_PASSWORD = "your-password"
bern package --target windows
```

For public open-source applications built with Bern on GitHub Actions, you can also apply for free Windows-trusted Authenticode code signing through the [SignPath Foundation](https://signpath.org/) instead of purchasing a commercial certificate.
