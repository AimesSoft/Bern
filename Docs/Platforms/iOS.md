**English** · [简体中文](../zh-CN/Platforms/iOS.md)

# iOS & iPadOS

Bern compiles the iOS target (`platform = "ios"`) to a native **SwiftUI + UIKit** app bundle built on macOS, supporting both **iPhone** and **iPad**. By default, Bern ships dual frontends inside one app bundle so devices on **iOS 17+** use the modern SwiftUI frontend while **iOS 16** devices seamlessly fall back to the iOS 16 frontend.

## Prerequisites

- **macOS host** with **Rust 1.100+** and **Xcode 26 or newer** (including the iOS platform SDK and simulators).
- Add the Rust targets for the iOS simulator and physical devices:

```bash
# On Apple Silicon Macs (use x86_64-apple-ios on Intel Macs)
rustup target add aarch64-apple-ios-sim aarch64-apple-ios
bern doctor
```

## Configuration in `Bern.toml`

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
files_folder = true          # Expose app Documents directory in the iOS Files app
background_audio = false     # Enable AVAudioSession background playback
photos = false               # Request photo library save permission when saving images or videos
local_network = false        # Request local network permission (NSLocalNetworkUsageDescription)

[app.icon]
default = "assets/icon.png"
ios = "assets/AppIcon.icon"  # Optional: PNG, .appiconset, or Icon Composer .icon

[targets.ios]
platform = "ios"
ui = "swiftui"
# Default dual frontends; omit unless you want to restrict versions or split packages:
# frontends = ["swiftui", "swiftui-16"]
# packages = "one"           # "one" (default, single .ipa) or "separate"
# Optional: restrict device families (`["iphone", "ipad"]` by default; e.g. `["ipad"]` for iPad-only apps and smaller Assets.car):
# devices = ["iphone", "ipad"]
```

### Dual frontends (`swiftui` + `swiftui-16`)

| `frontends` | Minimum iOS | Packaging (`packages`) | Behavior |
| --- | --- | --- | --- |
| `["swiftui", "swiftui-16"]` *(default)* | iOS 16.0 | `"one"` (single `.ipa`) or `"separate"` (`-ios.ipa` + `-ios16.ipa`) | Shared `BernEngine.framework` (Rust) + `BernUI17.framework` loaded via `dlopen` on iOS 17+; iOS 16 falls back to the built-in iOS 16 frontend. |
| `["swiftui"]` | iOS 17.0 | Single `.ipa` | Drops the iOS 16 fallback for smaller bundles and full iOS 17+ APIs only. |

## Build, run, and debug

```bash
# Build for the iOS simulator (incremental split SwiftUI + debug Rust)
bern build --target ios

# Build directly for a physical iPhone/iPad under target/bern/ios/device/
# (skips the simulator build and Mac host CLI; preserves workspace [profile.dev.package.*] optimizations)
bern build --target ios --device

# Optional: sign the physical device bundle directly with a development certificate & profile
BERN_IOS_SIGNING_IDENTITY="Apple Development: ..." \
BERN_IOS_PROVISIONING_PROFILE="/path/to/profile.mobileprovision" \
BERN_IOS_BUNDLE_ID="com.example.tasks.dev" \
bern build --target ios --device

# Boot/reuse an iOS simulator, install the app, and launch it with local IPC wired up
bern run --target ios
```

When launched via `bern run --target ios`, Bern forwards `SIMCTL_CHILD_BERN_IPC_DIR` into the simulator so your host machine can drive the simulator app directly with the generated app CLI:

```bash
target/bern/ios/bin/tasks --engine ios window screenshot --output ios.png
```

Useful debugging environment variables (pass through `SIMCTL_CHILD_*` when launching manually via `xcrun simctl`):

| Variable | Effect |
| --- | --- |
| `BERN_FRONT_END=16` | Forces the iOS 16 fallback frontend on an iOS 17+ simulator so you can verify iOS 16 layout and behavior without a separate iOS 16 runtime. |
| `BERN_APPEARANCE=light\|dark` | Overrides system appearance. |
| `BERN_MOTION=reduce\|slow` | Forces reduced motion or slows springs 10×. |
| `BERN_TRACE=<rules>` | Enables tracing (or use `bern run --target ios --trace ...`). |
| `BERN_SNAPSHOT_DIR=<dir>` | Writes window snapshots into the specified directory. |

## Platform behavior and adaptations

- **iPhone vs. iPad windows**: Secondary standard/settings/dialog windows present as virtual sheets inside the primary scene, while `role: utility` windows open as non-modal draggable and resizable in-app floating panels over the primary window rather than spawning separate full-screen scenes. On iPhone, compact navigation uses a tab bar (`TabAccessory` maps to the system accessory above the tab bar on iOS 26.1+); on iPadOS, the Settings window also responds to `⌘,` and `window.menu_bar` becomes `true` only when the window itself is in iPadOS windowed mode.
- **Orientation locking**: `Window(landscape: true)` locks orientation on iPhone when a screen (such as a video player) requests landscape.
- **Icons and alternate icons**: `[app.icon].ios` accepts a PNG, `.appiconset`, or Icon Composer `.icon` (compiled to light/dark/tinted Liquid Glass `Assets.car`). `[app.alternate_icons]` maps to `CFBundleAlternateIcons` and switches icons at runtime via `WindowSet(icon:)`.
- **Files and sharing**: `file_pick` opens the system document picker (or `PHPickerViewController` for `files: "photo"` without requiring full photo-library permission); `bern::platform::open_path` presents the system share sheet (`UIActivityViewController`), `bern::platform::export_path` copies a local file or folder into a picked security-scoped Files folder, and setting `files_folder = true` sets `UIFileSharingEnabled` and `LSSupportsOpeningDocumentsInPlace` so the app's documents appear in the Files app.
- **iPadOS system menu bar & non-applicable desktop items**: On iPadOS, `MenuBar` builds native system menus directly via UIKit `UIMenuBuilder` (replacing system File/Edit items cleanly without SwiftUI divider/shortcut conflicts, and exposing the top menu bar in windowed mode when `window.menu_bar` is `true`). `StatusItem` and `Switch(login_item: true)` are accepted cleanly as no-ops so shared desktop/mobile declarations compile without `#[cfg]` guards.
- **iOS 16 fallback differences**: When running on iOS 16 (`swiftui-16`), scroll paging (`ScrollView(snap:)`), `scroll_scale` / `scroll_opacity`, hardware keyboard `onKeyPress`, iPad multi-window scenes, and HDR images are gracefully reduced (inspector opens as a sheet, iPad uses virtual windows, images render in SDR).
- **Native views**: Co-located SwiftUI/UIKit views mount through `NativeView(ios: "...")`. See [Native views](../Topics/Native-Views.md).

## Packaging and signing

```bash
bern package --target ios
```

`bern package --target ios` builds the release arm64 device bundle directly (without running a redundant simulator build first) and writes an ad-hoc `.ipa` under `target/bern/dist/` (or two `.ipa` files when `packages = "separate"`).

Generated SwiftUI views and windows are emitted as split per-component Swift files under `Sources/Generated/`: debug builds compile them with `swiftc -incremental` and `-output-file-map` across all CPU cores, while release builds keep `-Osize -whole-module-optimization -dead_strip` with multi-threaded codegen (`-num-threads`) so `.ipa` bundle size stays compact.

Because Apple requires a distribution or development provisioning profile and signing certificate for installation on physical devices or TestFlight/App Store uploads, re-sign the generated `.ipa` with your team certificate and provisioning profile before deploying to devices or submitting via Xcode / `xcrun altool` / Transporter.
