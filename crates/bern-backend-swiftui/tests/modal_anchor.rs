//! Anchor-based modal transitions (`anchor:` + `Modal(from:)`), the
//! window-level `BernAnchorRegistry` / `BernModalHost` runtime, and Swift 6
//! front-end checks across macOS, iOS 16 & 17+, tvOS, and watchOS.

#[cfg(target_os = "macos")]
use bern_backend_swiftui::{MINIMUM_MACOS, MINIMUM_TVOS, MINIMUM_WATCHOS};
use bern_backend_swiftui::{SwiftUiIos, SwiftUiMacos, SwiftUiTvos, SwiftUiWatchos};
use bern_target_api::{BuildContext, Framework, GeneratedFile, Target};
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(target_os = "macos")]
mod support;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn test_root() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"))
        .join("bern-test")
}

const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "anchor_demo", version = 1)]
pub mod anchor_demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub showing: bool,
        pub cover_open: bool,
    }

    #[commands]
    pub trait Commands {
        fn open_modal(&mut self) -> Result<(), CommandError>;
        fn close_modal(&mut self) -> Result<(), CommandError>;
        fn open_cover(&mut self) -> Result<(), CommandError>;
        fn close_cover(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const UI: &str = r#"
use bern::prelude::*;

style! {
    transition {
        pop_in: pop(snappy),
    }
}

#[component]
pub fn app(app: anchor_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Anchor Demo" }, initial: open) {
                Stack {
                    Toolbar {
                        IconButton(
                            id: toolbar_compose,
                            label: tr! { "en" => "Compose" },
                            icon: "plus",
                            anchor: compose
                        ) => app.open_modal()
                    }
                    Column(gap: 12, padding: 16) {
                        Button(
                            id: inline_compose,
                            label: tr! { "en" => "New Item" },
                            anchor: compose
                        ) => app.open_modal()
                        Row(gap: 8, anchor: banner) {
                            Text(content: tr! { "en" => "Banner" })
                        }
                        Rail(axis: horizontal, anchor: start) {
                            Text(content: tr! { "en" => "Start" }, at: 0.0)
                        }
                        Button(
                            id: open_cover,
                            label: tr! { "en" => "Open Sheet" }
                        ) => app.open_cover()
                    }
                    if app.showing {
                        Modal(width: 480, from: compose, appear: pop_in) {
                            Column(gap: 12, padding: 20) {
                                Text(content: tr! { "en" => "Anchored Modal" })
                                Button(
                                    id: done,
                                    label: tr! { "en" => "Done" }
                                ) => app.close_modal()
                            }
                        } => app.close_modal()
                    }
                    if app.cover_open {
                        Modal(width: 420, height: 320, cover: compact, appear: pop_in) {
                            Column(gap: 12, padding: 20) {
                                Text(content: tr! { "en" => "Cover Modal" })
                            }
                        } => app.close_cover()
                    }
                }
            }
        }
    }
}
"#;

fn compile_project(dir: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("anchor-demo-protocol", PROTOCOL),
        ("anchor-demo-ui", UI),
        ("anchor-demo-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "anchor_demo"
bundle_id = "dev.bern.anchor-demo"
version = "0.1.0"
name = { "en" = "Anchor Demo" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "anchor-demo-protocol"
source = "anchor-demo-protocol/src/lib.rs"

[engine]
package = "anchor-demo-core"
type = "anchor_demo_core::Engine"

[ui]
package = "anchor-demo-ui"
sources = ["anchor-demo-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"

[targets.tvos]
platform = "tvos"

[targets.watchos]
platform = "watchos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    (config, compiled)
}

fn build_context(
    config: &bern_compiler::Config,
    compiled: &bern_compiler::Compiled,
    name: &str,
    output: &Path,
) -> BuildContext {
    let root = workspace();
    let target = config
        .targets
        .iter()
        .find(|t| t.name == name)
        .unwrap()
        .clone();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.to_path_buf(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    }
}

fn write_files(output: &Path, files: &[GeneratedFile]) {
    let _ = std::fs::remove_dir_all(output);
    for file in files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
}

#[cfg(target_os = "macos")]
fn check_macos_front_end(root: &Path, output: &Path) {
    let sources = output.join("Sources");
    let header = sources.join("bern.h");
    let arch = if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    };
    let mut command = Command::new("xcrun");
    command
        .args(["swiftc", "-wmo", "-emit-sil", "-o", "/dev/null"])
        .args(["-swift-version", "6", "-parse-as-library"])
        .arg("-target")
        .arg(format!("{arch}-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(support::cache::module_cache(root))
        .arg("-import-objc-header")
        .arg(&header);
    for file in [
        "BernRuntime.swift",
        "BernMedia.swift",
        "BernStyle.swift",
        "BernAppKit.swift",
    ] {
        command.arg(sources.join(file));
    }
    command.args(support::generated_swift_files(&sources));
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected macOS front end:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[cfg(target_os = "macos")]
fn check_watchos_front_end(root: &Path, output: &Path) {
    if !Command::new("xcrun")
        .args(["--sdk", "watchsimulator", "--show-sdk-path"])
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("no watchsimulator SDK; skipping watchOS check");
        return;
    }
    let sources = output.join("Sources");
    let header = sources.join("bern.h");
    let arch = if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    };
    let mut command = Command::new("xcrun");
    command
        .args([
            "--sdk",
            "watchsimulator",
            "swiftc",
            "-wmo",
            "-emit-sil",
            "-o",
            "/dev/null",
        ])
        .args(["-swift-version", "6", "-parse-as-library"])
        .arg("-target")
        .arg(format!("{arch}-apple-watchos{MINIMUM_WATCHOS}-simulator"))
        .arg("-module-cache-path")
        .arg(support::cache::module_cache(root))
        .arg("-import-objc-header")
        .arg(&header);
    for file in [
        "BernRuntime.swift",
        "BernMedia.swift",
        "BernStyle.swift",
        "BernWatchKit.swift",
    ] {
        command.arg(sources.join(file));
    }
    command.args(support::generated_swift_files(&sources));
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected watchOS front end:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn modal_anchor_codegen_host_isolation_and_four_platform_typecheck() {
    let base = test_root().join("modal-anchor");
    let (config, compiled) = compile_project(&base.join("project"));

    // 1. macOS code generation, capability check, and assertions.
    let macos_out = base.join("macos");
    let macos_ctx = build_context(&config, &compiled, "macos", &macos_out);
    let macos_app = compiled.app.on_platform(&macos_ctx.target.platform);
    let macos_problems = SwiftUiMacos.check(&macos_app, &macos_ctx.target);
    assert!(
        macos_problems.is_empty(),
        "unexpected macOS diagnostics: {macos_problems:?}"
    );
    let macos_files = SwiftUiMacos.generate(&macos_app, &macos_ctx).unwrap();
    write_files(&macos_out, &macos_files);

    let generated = support::read_generated_swift(&macos_out.join("Sources"));
    // Toolbar IconButton uses inner-label anchor tracking so native toolbar glass stays intact.
    assert!(
        generated.contains("BernAnchorTrigger(name: \"compose\", trackOuter: false) { bernActivateAnchor, bernAnchorToken in"),
        "{generated}"
    );
    assert!(
        generated.contains(".bernAnchor(\"compose\", token: bernAnchorToken)"),
        "{generated}"
    );
    // Inline Button tracks its full outer frame and activates its token in its action.
    assert!(
        generated.contains("BernAnchorTrigger(name: \"compose\", trackOuter: true) { bernActivateAnchor, bernAnchorToken in"),
        "{generated}"
    );
    assert!(generated.contains("bernActivateAnchor();"), "{generated}");
    // Non-button layout element gets `.bernAnchor("banner")`.
    assert!(generated.contains(".bernAnchor(\"banner\")"), "{generated}");
    // `Rail(anchor: start)` must never emit `.bernAnchor("start")`.
    assert!(!generated.contains(".bernAnchor(\"start\")"), "{generated}");
    // Anchored modal passes `from: "compose"` and omits `BernEntrance` / `.bernTransition(`.
    let anchored_start = generated
        .find("from: \"compose\"")
        .expect("anchored modal must pass `from: \"compose\"`");
    let anchored_slice = &generated[anchored_start
        ..anchored_start
            + generated[anchored_start..]
                .find("} presentation: { modal in")
                .unwrap()
            + 180];
    assert!(
        !anchored_slice.contains(".bernTransition("),
        "anchored modal must skip BernEntrance:\n{anchored_slice}"
    );
    // Non-anchored cover modal keeps its presentation transition for full-screen cover mode.
    let cover_start = generated
        .find("cover: true")
        .expect("cover modal must pass `cover: true`");
    let cover_slice = &generated[cover_start..];
    assert!(
        cover_slice.contains(".bernTransition("),
        "cover modal should keep presentation transition for full-screen mode:\n{cover_slice}"
    );

    // Floating modal host branches must never wrap content in `active.presentation` (`BernEntrance`).
    let style = std::fs::read_to_string(macos_out.join("Sources/BernStyle.swift")).unwrap();
    let host_section = style.split("struct BernModalHost: View").nth(1).unwrap();
    let anchored_fn = host_section
        .split("private func anchoredFloating(")
        .nth(1)
        .unwrap()
        .split("private func centeredFloating(")
        .next()
        .unwrap();
    let centered_fn = host_section
        .split("private func centeredFloating(")
        .nth(1)
        .unwrap()
        .split("private struct BernModalContentFit:")
        .next()
        .unwrap();
    assert!(
        !anchored_fn.contains("active.presentation"),
        "anchoredFloating must not apply active.presentation:\n{anchored_fn}"
    );
    assert!(
        !centered_fn.contains("active.presentation"),
        "centeredFloating must not apply active.presentation:\n{centered_fn}"
    );
    assert!(
        host_section.contains("active.presentation(AnyView(active.content"),
        "fullScreen should still apply active.presentation"
    );

    // Window-level Escape monitor for macOS modals (empty / read-only / cover: compact).
    let escape_monitor_start = style
        .find("private struct BernModalEscapeMonitor: NSViewRepresentable")
        .expect("BernModalEscapeMonitor definition");
    let escape_monitor_end = style[escape_monitor_start..]
        .find("struct BernSearchPalette")
        .map(|o| escape_monitor_start + o)
        .expect("end of BernModalEscapeMonitor");
    let escape_monitor = &style[escape_monitor_start..escape_monitor_end];
    for expected in [
        "NSEvent.addLocalMonitorForEvents(matching: .keyDown)",
        "guard event.keyCode == 53 else { return false }",
        "if BernShortcuts.isRecording { return false }",
        "guard let window, event.window === window else { return false }",
        "if window.attachedSheet != nil { return false }",
        "window.childWindows?.contains(where: { $0.isVisible && !$0.ignoresMouseEvents && !($0 is BernAttachedPanel) }) == true",
        "if let input = window.firstResponder as? NSTextInputClient, input.hasMarkedText()",
        "NSEvent.removeMonitor(monitor)",
    ] {
        assert!(
            escape_monitor.contains(expected),
            "BernModalEscapeMonitor missing `{expected}`"
        );
    }
    let fullscreen_fn = host_section
        .split("private func fullScreen(")
        .nth(1)
        .unwrap()
        .split("private func floating(")
        .next()
        .unwrap();
    for (name, body) in [
        ("fullScreen", fullscreen_fn),
        ("anchoredFloating", anchored_fn),
        ("centeredFloating", centered_fn),
    ] {
        assert!(
            body.contains("if active.dismiss != nil && !closing")
                && body.contains("BernModalEscapeMonitor { triggerDismiss() }"),
            "BernModalHost.{name} must mount BernModalEscapeMonitor when dismissible and not closing:\n{body}"
        );
    }

    // 2. iOS (both iOS 16 and iOS 17+ front ends).
    let ios_out = base.join("ios");
    let ios_ctx = build_context(&config, &compiled, "ios", &ios_out);
    let ios_app = compiled.app.on_platform(&ios_ctx.target.platform);
    let ios_problems = SwiftUiIos.check(&ios_app, &ios_ctx.target);
    assert!(
        ios_problems.iter().all(|d| !d.is_error()),
        "unexpected iOS errors: {ios_problems:?}"
    );
    write_files(&ios_out, &SwiftUiIos.generate(&ios_app, &ios_ctx).unwrap());

    // 3. tvOS.
    let tvos_out = base.join("tvos");
    let tvos_ctx = build_context(&config, &compiled, "tvos", &tvos_out);
    let tvos_app = compiled.app.on_platform(&tvos_ctx.target.platform);
    let tvos_problems = SwiftUiTvos.check(&tvos_app, &tvos_ctx.target);
    assert!(
        tvos_problems.iter().all(|d| !d.is_error()),
        "unexpected tvOS errors: {tvos_problems:?}"
    );
    write_files(
        &tvos_out,
        &SwiftUiTvos.generate(&tvos_app, &tvos_ctx).unwrap(),
    );

    // 4. watchOS.
    let watchos_out = base.join("watchos");
    let watchos_ctx = build_context(&config, &compiled, "watchos", &watchos_out);
    let watchos_app = compiled.app.on_platform(&watchos_ctx.target.platform);
    let watchos_problems = SwiftUiWatchos.check(&watchos_app, &watchos_ctx.target);
    assert!(
        watchos_problems.iter().all(|d| !d.is_error()),
        "unexpected watchOS errors: {watchos_problems:?}"
    );
    write_files(
        &watchos_out,
        &SwiftUiWatchos.generate(&watchos_app, &watchos_ctx).unwrap(),
    );

    // 5. Swift 6 compilation checks across macOS, iOS 16 & 17+, tvOS, watchOS.
    #[cfg(target_os = "macos")]
    {
        let root = workspace();
        check_macos_front_end(&root, &macos_out);
        support::check_ios(&root, &ios_out);
        support::check_front_end(
            &root,
            &tvos_out.join("Sources"),
            &tvos_out.join("Sources/bern.h"),
            ("appletvsimulator", "tvos", MINIMUM_TVOS),
            &[],
        );
        check_watchos_front_end(&root, &watchos_out);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn anchor_registry_resolves_active_visible_snapshot_and_fallback() {
    let dir = test_root().join("anchor-registry-unit");
    std::fs::create_dir_all(&dir).unwrap();
    let style = include_str!("../templates/BernStyle.swift");
    let start = style
        .find("@MainActor final class BernAnchorRegistry")
        .expect("BernAnchorRegistry in BernStyle.swift");
    let end = start
        + style[start..]
            .find("private struct BernAnchorsKey")
            .expect("BernAnchorsKey after BernAnchorRegistry");
    let registry_src = &style[start..end];

    let harness = r#"
import Foundation
import CoreGraphics

@main struct AnchorRegistryTest {
    @MainActor static func main() {
        let reg = BernAnchorRegistry()
        let window = CGRect(x: 0, y: 0, width: 1000, height: 700)
        let a = UUID()
        let b = UUID()
        let c = UUID()

        // 1. Unknown anchor degrades cleanly to nil.
        precondition(reg.resolve("compose", in: window) == nil)

        // 2. Multiple instances sharing a logical name: before activation,
        //    the first mounted visible entry is chosen.
        let rectA = CGRect(x: 20, y: 12, width: 34, height: 34)
        let rectB = CGRect(x: 420, y: 300, width: 120, height: 36)
        reg.update("compose", token: a, rect: rectA)
        reg.update("compose", token: b, rect: rectB)
        precondition(reg.resolve("compose", in: window) == rectA)

        // 3. Activating B prioritizes B's live geometry.
        reg.activate("compose", token: b)
        precondition(reg.resolve("compose", in: window) == rectB)

        // 4. Live updates to the active token track window resize / layout moves.
        let rectBMoved = CGRect(x: 620, y: 340, width: 120, height: 36)
        reg.update("compose", token: b, rect: rectBMoved)
        precondition(reg.resolve("compose", in: window) == rectBMoved)

        // 5. If the active token scrolls off-window, fall back to another live visible entry (A).
        reg.update("compose", token: b, rect: CGRect(x: 2000, y: 340, width: 120, height: 36))
        precondition(reg.resolve("compose", in: window) == rectA)

        // 6. When B is visible in-window and all live entries unmount, fall back to lastActive's snapshot.
        reg.update("compose", token: b, rect: rectBMoved)
        reg.remove("compose", token: a)
        reg.remove("compose", token: b)
        precondition(reg.resolve("compose", in: window) == rectBMoved)

        // 7. If even the snapshot lies outside the window (e.g. window shrank), degrade to nil.
        let tinyWindow = CGRect(x: 0, y: 0, width: 300, height: 200)
        precondition(reg.resolve("compose", in: tinyWindow) == nil)

        // 8. Zero-size frames are ignored and degrade to nil.
        reg.update("empty", token: c, rect: CGRect(x: 10, y: 10, width: 0, height: 30))
        reg.activate("empty", token: c)
        precondition(reg.resolve("empty", in: window) == nil)

        print("anchor registry passed")
    }
}
"#;
    let source = dir.join("AnchorRegistryTest.swift");
    let binary = dir.join("anchor-registry-test");
    std::fs::write(&source, format!("{harness}\n{registry_src}")).unwrap();
    let compile = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&binary).output().unwrap();
    assert!(
        run.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
}
