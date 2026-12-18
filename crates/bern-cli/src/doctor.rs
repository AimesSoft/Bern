//! `bern doctor`: whether this computer has what each target needs to
//! build, and what to install when it does not.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The oldest Rust that builds Bern.
const RUST: (u32, u32) = (1, 100);
/// The oldest macOS SDK the SwiftUI target compiles against (Xcode 26).
const MACOS_SDK: (u32, u32) = (26, 0);
const GTK: (u32, u32) = (4, 14);
const LIBADWAITA: (u32, u32) = (1, 5);
const QT: (u32, u32) = (6, 4);
const WASM_TARGET: &str = "wasm32-unknown-unknown";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Ready(String),
    /// What is missing, and how to get it.
    Missing(String, String),
    /// The target builds on another operating system.
    Elsewhere(&'static str),
}

pub struct Check {
    pub title: &'static str,
    /// Platforms of the targets this check covers, as `Bern.toml` names
    /// them; empty for the checks every target needs.
    pub platforms: &'static [&'static str],
    /// Specific UI backend when a platform has more than one native toolchain
    /// (for example `"qt"` or `"gpui"` on Linux); `None` for the platform's
    /// default check.
    pub ui: Option<&'static str>,
    pub status: Status,
}

/// What is checked: title, platforms, optional specific UI backend, the
/// operating system that builds them (`None` for any), and the check.
type Spec = (
    &'static str,
    &'static [&'static str],
    Option<&'static str>,
    Option<(&'static str, &'static str)>,
    fn() -> Status,
);

const SPECS: &[Spec] = &[
    ("Rust", &[], None, None, rust),
    (
        "macOS · SwiftUI",
        &["macos"],
        None,
        Some(("macos", "macOS")),
        macos,
    ),
    (
        "iOS · SwiftUI",
        &["ios"],
        None,
        Some(("macos", "macOS")),
        ios,
    ),
    (
        "tvOS · SwiftUI",
        &["tvos"],
        None,
        Some(("macos", "macOS")),
        tvos,
    ),
    (
        "watchOS · SwiftUI",
        &["watchos"],
        None,
        Some(("macos", "macOS")),
        watchos,
    ),
    (
        "Windows · WinUI 3",
        &["windows"],
        None,
        Some(("windows", "Windows")),
        windows,
    ),
    (
        "Linux · GTK 4",
        &["linux"],
        None,
        Some(("linux", "Linux")),
        linux,
    ),
    (
        "Linux · Qt 6",
        &["linux"],
        Some("qt"),
        Some(("linux", "Linux")),
        linux_qt,
    ),
    (
        "Linux · GPUI",
        &["linux"],
        Some("gpui"),
        Some(("linux", "Linux")),
        linux_gpui,
    ),
    ("Android · Compose", &["android"], None, None, android),
    ("Wear OS · Compose", &["wearos"], None, None, wearos),
    ("Web · WebAssembly", &["browser"], None, None, web),
];

fn run(spec: &Spec) -> Check {
    let (title, platforms, ui, host, check) = *spec;
    let status = match host {
        Some((os, name)) if os != std::env::consts::OS => Status::Elsewhere(name),
        _ => check(),
    };
    Check {
        title,
        platforms,
        ui,
        status,
    }
}

/// Every check, for this computer.
pub fn checks() -> Vec<Check> {
    SPECS.iter().map(run).collect()
}

fn normalize_ui(ui: &str) -> &str {
    if ui.starts_with("gpui-") { "gpui" } else { ui }
}

/// Find the pre-computed check matching `(platform, ui)`, falling back to the
/// platform's default check when no UI-specific check exists.
pub fn find_for_target<'a>(
    checks: &'a [Check],
    platform: &str,
    ui: Option<&str>,
) -> Option<&'a Check> {
    if let Some(ui) = ui {
        let lookup = normalize_ui(ui);
        if let Some(found) = checks
            .iter()
            .find(|check| check.platforms.contains(&platform) && check.ui == Some(lookup))
        {
            return Some(found);
        }
    }
    checks
        .iter()
        .find(|check| check.platforms.contains(&platform) && check.ui.is_none())
}

/// The check for targets on `(platform, ui)`, falling back to the platform's
/// default check when no UI-specific check exists.
pub fn check_target(platform: &str, ui: Option<&str>) -> Option<Check> {
    if let Some(ui) = ui {
        let lookup = normalize_ui(ui);
        if let Some(spec) = SPECS.iter().find(|(_, platforms, spec_ui, _, _)| {
            platforms.contains(&platform) && *spec_ui == Some(lookup)
        }) {
            return Some(run(spec));
        }
    }
    SPECS
        .iter()
        .find(|(_, platforms, spec_ui, _, _)| platforms.contains(&platform) && spec_ui.is_none())
        .map(run)
}

pub fn print(checks: &[Check]) {
    for check in checks {
        match &check.status {
            Status::Ready(detail) => {
                eprintln!("\x1b[1;32m[✓]\x1b[0m {}: {detail}", check.title)
            }
            Status::Missing(problem, fix) => {
                eprintln!("\x1b[1;31m[✗]\x1b[0m {}: {problem}", check.title);
                for line in fix.lines() {
                    eprintln!("      {line}");
                }
            }
            Status::Elsewhere(os) => {
                eprintln!("\x1b[2m[-] {}: builds on {os}\x1b[0m", check.title)
            }
        }
    }
}

/// Run `program` and return its standard output, if it succeeds.
fn output(program: impl AsRef<std::ffi::OsStr>, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// The first `major.minor` in `text`.
fn version(text: &str) -> Option<(u32, u32)> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|word| {
            let mut parts = word.split('.');
            let major = parts.next()?.parse().ok()?;
            let minor = parts.next()?.parse().ok()?;
            Some((major, minor))
        })
}

fn rust() -> Status {
    let Some(rustc) = output("rustc", &["--version"]) else {
        return Status::Missing(
            "rustc is not installed".into(),
            "install Rust from https://rustup.rs".into(),
        );
    };
    let Some(cargo) = output("cargo", &["--version"]) else {
        return Status::Missing(
            "cargo is not installed".into(),
            "install Rust from https://rustup.rs".into(),
        );
    };
    let found = version(&rustc).unwrap_or((0, 0));
    if found < RUST {
        return Status::Missing(
            format!("{rustc}; Bern needs Rust {}.{}", RUST.0, RUST.1),
            "rustup update".into(),
        );
    }
    Status::Ready(format!("{rustc}, {cargo}"))
}

fn macos() -> Status {
    let fix = "install Xcode 26 or newer from the App Store, then run\nsudo xcode-select --switch /Applications/Xcode.app";
    let Some(sdk) = output("xcrun", &["--sdk", "macosx", "--show-sdk-version"]) else {
        return Status::Missing("no macOS SDK".into(), fix.into());
    };
    if version(&sdk).is_none_or(|found| found < MACOS_SDK) {
        return Status::Missing(
            format!(
                "macOS SDK {sdk}; SwiftUI needs SDK {}.{} or newer",
                MACOS_SDK.0, MACOS_SDK.1
            ),
            fix.into(),
        );
    }
    let Some(swift) = output("xcrun", &["swiftc", "--version"]) else {
        return Status::Missing("no Swift compiler".into(), fix.into());
    };
    let swift = swift
        .lines()
        .find_map(|line| {
            let at = line.find("Swift version ")?;
            line[at + "Swift version ".len()..]
                .split_whitespace()
                .next()
        })
        .unwrap_or("found");
    Status::Ready(format!("macOS SDK {sdk}, Swift {swift}"))
}

/// The iOS simulator SDK and the Rust target for the simulator. A
/// simulator to run in is `bern run`'s concern, not the build's.
fn ios() -> Status {
    simulator("iOS", "iphonesimulator", "ios")
}

/// The tvOS simulator SDK and the Rust target for the Apple TV simulator,
/// whose standard library rustup ships (tier 2).
fn tvos() -> Status {
    simulator("tvOS", "appletvsimulator", "tvos")
}

/// The watchOS simulator SDK and the Rust target for the Apple Watch
/// simulator, whose standard library rustup ships (tier 2).
fn watchos() -> Status {
    simulator("watchOS", "watchsimulator", "watchos")
}

/// The simulator SDK `sdk` of `system` and the Rust target for its
/// simulator on this Mac.
fn simulator(system: &str, sdk: &str, os: &str) -> Status {
    let fix = format!(
        "install Xcode 26 or newer from the App Store with the {system} platform, then run\nsudo xcode-select --switch /Applications/Xcode.app"
    );
    let Some(version_found) = output("xcrun", &["--sdk", sdk, "--show-sdk-version"]) else {
        return Status::Missing(format!("no {system} simulator SDK"), fix);
    };
    if version(&version_found).is_none_or(|found| found < MACOS_SDK) {
        return Status::Missing(
            format!(
                "{system} SDK {version_found}; SwiftUI needs SDK {}.{} or newer",
                MACOS_SDK.0, MACOS_SDK.1
            ),
            fix,
        );
    }
    let simulator = if std::env::consts::ARCH == "x86_64" {
        if os == "watchos" {
            format!("x86_64-apple-{os}-sim")
        } else {
            format!("x86_64-apple-{os}")
        }
    } else {
        format!("aarch64-apple-{os}-sim")
    };
    let Some(sysroot) = output("rustc", &["--print", "sysroot"]) else {
        return Status::Missing(
            "rustc is not installed".into(),
            "install Rust from https://rustup.rs".into(),
        );
    };
    if !Path::new(&sysroot)
        .join("lib/rustlib")
        .join(&simulator)
        .is_dir()
    {
        return Status::Missing(
            format!("the {simulator} target is not installed"),
            format!("rustup target add {simulator}"),
        );
    }
    Status::Ready(format!(
        "{system} simulator SDK {version_found}, the {simulator} target"
    ))
}

/// The Android SDK, NDK and Gradle, and the Rust target for phones.
fn android() -> Status {
    android_with_targets(&[bern_backend_compose::RUST_TARGET])
}

/// The Android SDK, NDK and Gradle, and the default 64-bit + 32-bit ARM Rust
/// targets used by Wear OS releases.
fn wearos() -> Status {
    android_with_targets(&[
        bern_backend_compose::RUST_TARGET,
        bern_backend_compose::ARMV7_RUST_TARGET,
    ])
}

fn android_with_targets(targets: &[&str]) -> Status {
    let tools = match bern_backend_compose::toolchain::describe() {
        Ok(tools) => tools,
        Err(problem) => {
            return Status::Missing(
                problem,
                "install Android Studio with the NDK (SDK Manager → SDK Tools), and Gradle 9.4 or newer".into(),
            );
        }
    };
    let Some(sysroot) = output("rustc", &["--print", "sysroot"]) else {
        return Status::Missing(
            "rustc is not installed".into(),
            "install Rust from https://rustup.rs".into(),
        );
    };
    let rustlib = Path::new(&sysroot).join("lib/rustlib");
    let missing: Vec<&str> = targets
        .iter()
        .copied()
        .filter(|target| !rustlib.join(target).is_dir())
        .collect();
    if !missing.is_empty() {
        let joined = missing.join(" ");
        return Status::Missing(
            if missing.len() == 1 {
                format!("the {} target is not installed", missing[0])
            } else {
                format!("the {} targets are not installed", missing.join(", "))
            },
            format!("rustup target add {joined}"),
        );
    }
    let label = if targets.len() == 1 {
        format!("the {} target", targets[0])
    } else {
        format!("the {} targets", targets.join(", "))
    };
    Status::Ready(format!("{tools}, {label}"))
}

fn windows() -> Status {
    let program_files = std::env::var_os("ProgramFiles(x86)")
        .map_or_else(|| PathBuf::from(r"C:\Program Files (x86)"), PathBuf::from);
    let tools = "Visual Studio 2022 or newer with \"Desktop development with C++\"\n(the Build Tools are enough): https://visualstudio.microsoft.com/downloads/";
    let vswhere = program_files.join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let component = if std::env::consts::ARCH == "aarch64" {
        "Microsoft.VisualStudio.Component.VC.Tools.ARM64"
    } else {
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64"
    };
    let found = output(
        &vswhere,
        &[
            "-latest",
            "-products",
            "*",
            "-requires",
            component,
            "-property",
            "displayName",
            // The name is localized; without this it comes in the
            // console code page.
            "-utf8",
        ],
    )
    .filter(|name| !name.is_empty());
    let Some(visual_studio) = found else {
        return Status::Missing("no C++ build tools".into(), tools.into());
    };
    let Some(sdk) = windows_sdk(&program_files.join(r"Windows Kits\10\bin")) else {
        return Status::Missing(
            format!("{visual_studio}, but no Windows SDK with cppwinrt.exe"),
            "add a Windows 11 SDK in the Visual Studio Installer".into(),
        );
    };
    let host = output("rustc", &["-vV"]).unwrap_or_default();
    if !host.contains("windows-msvc") {
        return Status::Missing(
            "Rust does not target the MSVC toolchain".into(),
            "rustup default stable-msvc".into(),
        );
    }
    Status::Ready(format!("{visual_studio}, Windows SDK {sdk}"))
}

/// The newest Windows SDK below `bin` that has `cppwinrt.exe`.
fn windows_sdk(bin: &Path) -> Option<String> {
    let mut versions: Vec<(Vec<u32>, String)> = std::fs::read_dir(bin)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let parts: Option<Vec<u32>> = name.split('.').map(|part| part.parse().ok()).collect();
            let has_cppwinrt = ["x64", "arm64", "x86"]
                .iter()
                .any(|arch| entry.path().join(arch).join("cppwinrt.exe").is_file());
            has_cppwinrt.then_some((parts?, name))
        })
        .collect();
    versions.sort();
    versions.pop().map(|(_, name)| name)
}

fn linux() -> Status {
    let packages = "Debian and Ubuntu: sudo apt install libgtk-4-dev libadwaita-1-dev gstreamer1.0-libav\nFedora: sudo dnf install gtk4-devel libadwaita-devel";
    if output("pkg-config", &["--version"]).is_none() {
        return Status::Missing("pkg-config is not installed".into(), packages.into());
    }
    let mut found = Vec::new();
    for (module, name, needed) in [
        ("gtk4", "GTK", GTK),
        ("libadwaita-1", "libadwaita", LIBADWAITA),
    ] {
        let Some(installed) = output("pkg-config", &["--modversion", module]) else {
            return Status::Missing(format!("{name} is not installed"), packages.into());
        };
        if version(&installed).is_none_or(|version| version < needed) {
            return Status::Missing(
                format!(
                    "{name} {installed}; Bern needs {}.{} or newer",
                    needed.0, needed.1
                ),
                packages.into(),
            );
        }
        found.push(format!("{name} {installed}"));
    }
    Status::Ready(found.join(", "))
}

fn linux_qt() -> Status {
    let packages = "Debian and Ubuntu: sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev qt6-wayland-dev qt6-multimedia-dev qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window\nFedora: sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg-devel qt6-qtwayland-devel qt6-qtmultimedia-devel";
    if output("cmake", &["--version"]).is_none() {
        return Status::Missing("cmake is not installed".into(), packages.into());
    }
    if output("c++", &["--version"]).is_none() && output("g++", &["--version"]).is_none() {
        return Status::Missing(
            "no C++ compiler (c++/g++) is installed".into(),
            packages.into(),
        );
    }
    let qt_version = output("pkg-config", &["--modversion", "Qt6Quick"])
        .or_else(|| output("qmake6", &["-query", "QT_VERSION"]));
    let Some(installed) = qt_version else {
        return Status::Missing(
            "Qt 6 Quick development packages are not installed".into(),
            packages.into(),
        );
    };
    if version(&installed).is_none_or(|v| v < QT) {
        return Status::Missing(
            format!("Qt {installed}; Bern needs {}.{} or newer", QT.0, QT.1),
            packages.into(),
        );
    }
    if output("pkg-config", &["--modversion", "Qt6QuickControls2"]).is_none()
        && output("pkg-config", &["--modversion", "Qt6Declarative"]).is_none()
    {
        return Status::Missing(
            format!("Qt {installed}, but Qt6QuickControls2 is not installed"),
            packages.into(),
        );
    }
    Status::Ready(format!("Qt {installed}"))
}

fn linux_gpui() -> Status {
    let packages = "Debian and Ubuntu: sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev libssl-dev\nFedora: sudo dnf install pkgconf-pkg-config libxkbcommon-devel libxkbcommon-x11-devel wayland-devel libxcb-devel fontconfig-devel freetype-devel openssl-devel";
    if output("pkg-config", &["--version"]).is_none() {
        return Status::Missing("pkg-config is not installed".into(), packages.into());
    }
    let mut found = Vec::new();
    for (module, name) in [
        ("xkbcommon", "libxkbcommon"),
        ("xkbcommon-x11", "libxkbcommon-x11"),
        ("wayland-client", "libwayland"),
        ("xcb", "libxcb"),
        ("fontconfig", "fontconfig"),
        ("freetype2", "freetype2"),
        ("openssl", "libssl"),
    ] {
        let Some(installed) = output("pkg-config", &["--modversion", module]) else {
            return Status::Missing(format!("{name} is not installed"), packages.into());
        };
        found.push(format!("{name} {installed}"));
    }
    Status::Ready(found.join(", "))
}

fn web() -> Status {
    let Some(sysroot) = output("rustc", &["--print", "sysroot"]) else {
        return Status::Missing(
            "rustc is not installed".into(),
            "install Rust from https://rustup.rs".into(),
        );
    };
    if Path::new(&sysroot)
        .join("lib/rustlib")
        .join(WASM_TARGET)
        .is_dir()
    {
        Status::Ready(format!("the {WASM_TARGET} target"))
    } else {
        Status::Missing(
            format!("the {WASM_TARGET} target is not installed"),
            format!("rustup target add {WASM_TARGET}"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_from_tool_output() {
        assert_eq!(version("rustc 1.100.1 (abc 2026-09-01)"), Some((1, 100)));
        assert_eq!(version("26.1"), Some((26, 1)));
        assert_eq!(version("4.14.2"), Some((4, 14)));
        assert_eq!(version("none"), None);
        assert!((1, 99) < RUST && (1, 101) > RUST);
    }

    #[test]
    fn checks_cover_every_platform_once() {
        let checks = checks();
        for platform in [
            "macos", "ios", "tvos", "watchos", "windows", "linux", "android", "wearos", "browser",
        ] {
            assert_eq!(
                checks
                    .iter()
                    .filter(|check| check.platforms.contains(&platform) && check.ui.is_none())
                    .count(),
                1,
                "{platform}"
            );
        }
        assert_eq!(
            checks
                .iter()
                .filter(|check| check.platforms.contains(&"linux") && check.ui == Some("qt"))
                .count(),
            1,
            "linux qt"
        );
        assert_eq!(
            checks
                .iter()
                .filter(|check| check.platforms.contains(&"linux") && check.ui == Some("gpui"))
                .count(),
            1,
            "linux gpui"
        );
        assert_eq!(
            find_for_target(&checks, "linux", Some("gtk")).map(|c| c.title),
            Some("Linux · GTK 4")
        );
        assert_eq!(
            find_for_target(&checks, "linux", Some("qt")).map(|c| c.title),
            Some("Linux · Qt 6")
        );
        assert_eq!(
            find_for_target(&checks, "linux", Some("gpui")).map(|c| c.title),
            Some("Linux · GPUI")
        );
        assert_eq!(
            find_for_target(&checks, "linux", Some("gpui-md3e")).map(|c| c.title),
            Some("Linux · GPUI")
        );
        // Exactly the checks whose targets build on another system are
        // reported as elsewhere, whichever system runs the tests.
        for (check, (_, _, _, host, _)) in checks.iter().zip(SPECS) {
            let elsewhere = host.is_some_and(|(os, _)| os != std::env::consts::OS);
            assert_eq!(
                matches!(check.status, Status::Elsewhere(_)),
                elsewhere,
                "{}",
                check.title
            );
        }
    }
}
