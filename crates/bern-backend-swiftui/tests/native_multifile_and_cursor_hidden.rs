//! Multi-file `NativeView` support (build + Xcode eject) and `cursor_hidden`
//! code generation + Swift template verification.

use bern_backend_swiftui::{SwiftUiIos, SwiftUiMacos, SwiftUiTvos, SwiftUiWatchos};
use bern_ir::native::{NativeCompanionFile, NativeFileDef};
use bern_ir::{Element, Expr, ExprKind, Node, Prop, SourceLocation};
use bern_protocol::{Type, Value};
use bern_target_api::eject::{EjectEngine, EjectOptions};
use bern_target_api::{BuildContext, BuildStep, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn build_context(
    config: &bern_compiler::config::Config,
    output: PathBuf,
    target: TargetConfig,
) -> BuildContext {
    let compiled = bern_compiler::compile(config).expect("compile");
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: workspace(),
        output_dir: output,
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module,
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(workspace().join("crates")),
        release: false,
    }
}

fn write_multifile_project(dir: &Path) {
    let protocol = r#"
#[bern::protocol(namespace = "surface_demo", version = 1)]
pub mod surface_demo {
    #[state]
    pub struct State {
        pub hide_cursor: bool,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use surface_demo_protocol::surface_demo;

#[component]
pub fn app(app: surface_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Surface" }, initial: open) {
                Column(gap: 8) {
                    Stack(cursor_hidden: app.hide_cursor) {
                        NativeView(
                            id: canvas,
                            label: tr! { "en" => "Canvas" },
                            swiftui: "canvas.swiftui.swift",
                        ) {
                            NativeAction(id: tap, label: tr! { "en" => "Tap" }) => app.ping()
                        }
                    }
                    NativeView(
                        id: badge,
                        label: tr! { "en" => "Badge" },
                        swiftui: "badge.swift",
                    ) {
                        NativeAction(id: pulse, label: tr! { "en" => "Pulse" }) => app.ping()
                    }
                }
            }
        }
    }
}
"#;
    let canvas_entry = r#"
import SwiftUI

struct CanvasNativeView: View {
    let props: CanvasNativeProps
    let actions: CanvasNativeActions
    let theme: BernNativeTheme

    var body: some View {
        Rectangle().fill(canvasHelperTint(theme))
    }
}
"#;
    let canvas_helper = r#"
import SwiftUI

func canvasHelperTint(_ theme: BernNativeTheme) -> Color {
    theme.surface.opacity(canvasMathScale())
}
"#;
    let canvas_math = r#"
func canvasMathScale() -> Double { 0.5 }
"#;
    let badge_entry = r#"
import SwiftUI

struct BadgeNativeView: View {
    let props: BadgeNativeProps
    let actions: BadgeNativeActions
    let theme: BernNativeTheme

    var body: some View {
        Circle().fill(theme.accent)
    }
}
"#;

    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("surface-demo-protocol", protocol),
        ("surface-ui", ui),
        ("surface-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    let ui_src = dir.join("surface-ui/src");
    std::fs::create_dir_all(ui_src.join("canvas.swiftui/sub")).unwrap();
    std::fs::write(ui_src.join("canvas.swiftui.swift"), canvas_entry).unwrap();
    std::fs::write(ui_src.join("canvas.swiftui/helper.swift"), canvas_helper).unwrap();
    std::fs::write(ui_src.join("canvas.swiftui/sub/math.swift"), canvas_math).unwrap();
    std::fs::write(ui_src.join("badge.swift"), badge_entry).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"[app]
id = "surface_demo"
bundle_id = "dev.bern.surfacedemo"
version = "0.1.0"
name = { "en" = "Surface Demo" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "surface-demo-protocol"
source = "surface-demo-protocol/src/lib.rs"
[engine]
package = "surface-core"
type = "surface_core::Engine"
[ui]
package = "surface-ui"
sources = ["surface-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
[targets.ios]
platform = "ios"
frontends = ["swiftui"]
[targets.ios16]
platform = "ios"
frontends = ["swiftui-16"]
[targets.tvos]
platform = "tvos"
[targets.watchos]
platform = "watchos"
"#,
    )
    .unwrap();
}

#[test]
fn swiftui_multifile_native_view_plan_and_eject() {
    let root = workspace();
    let dir = root.join("target/bern-test/swiftui-multifile-src");
    let out_mac = root.join("target/bern-test/swiftui-multifile-mac");
    let out_ios = root.join("target/bern-test/swiftui-multifile-ios");
    let out_ios16 = root.join("target/bern-test/swiftui-multifile-ios16");
    let out_eject = root.join("target/bern-test/swiftui-multifile-eject");
    write_multifile_project(&dir);

    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = &compiled.app;

    let canvas_def = app
        .native_files
        .iter()
        .find(|f| f.backend == "swiftui" && f.path.ends_with("canvas.swiftui.swift"))
        .expect("canvas native file");
    assert_eq!(
        canvas_def.companions.len(),
        2,
        "{:?}",
        canvas_def.companions
    );

    let mac_target = config
        .targets
        .iter()
        .find(|t| t.name == "macos")
        .unwrap()
        .clone();
    let ios_target = config
        .targets
        .iter()
        .find(|t| t.name == "ios")
        .unwrap()
        .clone();
    let ios16_target = config
        .targets
        .iter()
        .find(|t| t.name == "ios16")
        .unwrap()
        .clone();
    let tv_target = config
        .targets
        .iter()
        .find(|t| t.name == "tvos")
        .unwrap()
        .clone();
    let watch_target = config
        .targets
        .iter()
        .find(|t| t.name == "watchos")
        .unwrap()
        .clone();

    assert!(SwiftUiMacos.check(app, &mac_target).is_empty());
    assert!(SwiftUiIos.check(app, &ios_target).is_empty());
    assert!(SwiftUiTvos.check(app, &tv_target).is_empty());
    assert!(SwiftUiWatchos.check(app, &watch_target).is_empty());

    // macOS plan passes entry + both companion `.swift` files to swiftc.
    let mac_ctx = build_context(&config, out_mac.clone(), mac_target.clone());
    let mac_files = SwiftUiMacos.generate(app, &mac_ctx).unwrap();
    let generated_swift = String::from_utf8(
        mac_files
            .iter()
            .find(|f| f.path == Path::new("Sources/BernGenerated.swift"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        generated_swift.contains(".bernCursorHidden(bernEngine.hideCursor)"),
        "expected `.bernCursorHidden` in generated Swift:\n{generated_swift}"
    );
    let mac_plan = SwiftUiMacos.plan(app, &mac_ctx).unwrap();
    let swiftc_args = mac_plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.first().map(String::as_str) == Some("swiftc") =>
            {
                Some(args.clone())
            }
            _ => None,
        })
        .expect("swiftc step");
    assert!(
        swiftc_args
            .iter()
            .any(|a| a.ends_with("canvas.swiftui.swift"))
    );
    assert!(
        swiftc_args
            .iter()
            .any(|a| a.ends_with("canvas.swiftui/helper.swift"))
    );
    assert!(
        swiftc_args
            .iter()
            .any(|a| a.ends_with("canvas.swiftui/sub/math.swift"))
    );
    assert!(swiftc_args.iter().any(|a| a.ends_with("badge.swift")));

    // iOS 16 rewritten build generates & compiles both entry and companion files.
    let ios16_ctx = build_context(&config, out_ios16.clone(), ios16_target);
    let ios16_files = SwiftUiIos.generate(app, &ios16_ctx).unwrap();
    let ios16_names: Vec<String> = ios16_files
        .iter()
        .map(|f| f.path.to_string_lossy().replace('\\', "/"))
        .collect();
    assert!(
        ios16_names
            .iter()
            .any(|n| n == "Sources/BernNative_0.swift"),
        "{ios16_names:?}"
    );
    assert!(
        ios16_names
            .iter()
            .any(|n| n == "Sources/BernNative_1.swift"),
        "{ios16_names:?}"
    );
    assert!(
        ios16_names
            .iter()
            .any(|n| n.starts_with("Sources/BernNative_") && n.contains("_0.swift")),
        "expected companion generated file for iOS 16: {ios16_names:?}"
    );
    assert!(
        ios16_names
            .iter()
            .any(|n| n.starts_with("Sources/BernNative_") && n.contains("_1.swift")),
        "expected second companion generated file for iOS 16: {ios16_names:?}"
    );
    let ios16_plan = SwiftUiIos.plan(app, &ios16_ctx).unwrap();
    let ios16_swiftc = ios16_plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.iter().any(|a| a == "swiftc") =>
            {
                Some(args.clone())
            }
            _ => None,
        })
        .expect("ios16 swiftc step");
    assert!(
        ios16_swiftc
            .iter()
            .any(|a| a.contains("BernNative_") && a.ends_with("_0.swift"))
    );
    assert!(
        ios16_swiftc
            .iter()
            .any(|a| a.contains("BernNative_") && a.ends_with("_1.swift"))
    );

    // iOS Current plan also passes disk paths for companions.
    let ios_ctx = build_context(&config, out_ios.clone(), ios_target);
    let ios_plan = SwiftUiIos.plan(app, &ios_ctx).unwrap();
    let ios_swiftc = ios_plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.iter().any(|a| a == "swiftc") =>
            {
                Some(args.clone())
            }
            _ => None,
        })
        .expect("ios swiftc step");
    assert!(
        ios_swiftc
            .iter()
            .any(|a| a.ends_with("canvas.swiftui/helper.swift"))
    );
    assert!(
        ios_swiftc
            .iter()
            .any(|a| a.ends_with("canvas.swiftui/sub/math.swift"))
    );

    // Eject preserves single-file layout (`Sources/Native/Badge.swift`) and
    // groups multi-file native entries + companions under `Sources/Native/{stem}/`.
    let eject_ctx = build_context(&config, out_eject.clone(), mac_target);
    let ejected = SwiftUiMacos
        .eject(
            app,
            &eject_ctx,
            &EjectOptions {
                engine: EjectEngine::Source,
                staging_dir: out_eject.join("staging"),
                release: false,
                with_cli: false,
            },
        )
        .unwrap();
    let paths: Vec<String> = ejected
        .files
        .iter()
        .map(|f| f.path.to_string_lossy().replace('\\', "/"))
        .collect();
    assert!(
        paths.iter().any(|p| p == "Sources/Native/Badge.swift"),
        "single-file native view must keep flat path: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "Sources/Native/CanvasSwiftui/canvas.swiftui.swift"),
        "multi-file entry expected under Sources/Native/{{stem}}/{{entry_filename}}: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "Sources/Native/CanvasSwiftui/canvas.swiftui/helper.swift"),
        "companion helper expected: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "Sources/Native/CanvasSwiftui/canvas.swiftui/sub/math.swift"),
        "nested companion expected: {paths:?}"
    );

    let pbx = String::from_utf8(
        ejected
            .files
            .iter()
            .find(|f| f.path.ends_with("project.pbxproj"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(pbx.contains("Sources/Native/Badge.swift"));
    assert!(pbx.contains("Sources/Native/CanvasSwiftui/canvas.swiftui.swift"));
    assert!(pbx.contains("Sources/Native/CanvasSwiftui/canvas.swiftui/helper.swift"));
    assert!(pbx.contains("Sources/Native/CanvasSwiftui/canvas.swiftui/sub/math.swift"));
    assert!(
        !pbx.contains(&dir.display().to_string()),
        "ejected project.pbxproj must never leak external paths"
    );

    #[cfg(target_os = "macos")]
    {
        let pbx_path = out_eject.join("SurfaceDemo.xcodeproj/project.pbxproj");
        std::fs::create_dir_all(pbx_path.parent().unwrap()).unwrap();
        std::fs::write(&pbx_path, &pbx).unwrap();
        let lint = std::process::Command::new("plutil")
            .args(["-lint"])
            .arg(&pbx_path)
            .output()
            .unwrap();
        assert!(
            lint.status.success(),
            "plutil -lint failed: {}",
            String::from_utf8_lossy(&lint.stderr)
        );
    }
}

#[test]
fn swiftui_diskless_multifile_native_view_generates_companion_sources() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/hello/Bern.toml")).unwrap();
    let mut app = bern_compiler::compile(&config).unwrap().app;
    app.native_files.push(NativeFileDef {
        path: "virtual/entry.swiftui.swift".into(),
        backend: "swiftui".into(),
        source: "struct VirtualEntry {}\n".into(),
        companions: vec![
            NativeCompanionFile {
                path: "virtual/entry.swiftui/helper.swift".into(),
                rel_path: "entry.swiftui/helper.swift".into(),
                source: "func virtualHelper() {}\n".into(),
            },
            NativeCompanionFile {
                path: "virtual/entry.swiftui/notes.txt".into(),
                rel_path: "entry.swiftui/notes.txt".into(),
                source: "ignored".into(),
            },
        ],
    });
    let output = root.join("target/bern-test/swiftui-diskless-multifile");
    let ctx = BuildContext {
        project_dir: output.join("nonexistent-project"),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: config.targets[0].clone(),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: "hello_protocol".into(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let generated = SwiftUiMacos.generate(&app, &ctx).unwrap();
    assert!(
        generated
            .iter()
            .any(|f| f.path == Path::new("Sources/BernNative_0.swift"))
    );
    assert!(
        generated
            .iter()
            .any(|f| f.path == Path::new("Sources/BernNative_0_0.swift"))
    );
    assert!(
        !generated
            .iter()
            .any(|f| f.path == Path::new("Sources/BernNative_0_1.swift"))
    );

    let plan = SwiftUiMacos.plan(&app, &ctx).unwrap();
    let swiftc_args = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.first().map(String::as_str) == Some("swiftc") =>
            {
                Some(args.clone())
            }
            _ => None,
        })
        .expect("swiftc step");
    assert!(
        swiftc_args
            .iter()
            .any(|a| a.ends_with("Sources/BernNative_0.swift"))
    );
    assert!(
        swiftc_args
            .iter()
            .any(|a| a.ends_with("Sources/BernNative_0_0.swift"))
    );
}

#[cfg(target_os = "macos")]
#[test]
fn swiftui_cursor_hidden_primitive_compiles_and_runs() {
    use std::{fs, process::Command};
    let root = workspace().join("target/bern-test/swiftui-cursor-hidden");
    fs::create_dir_all(&root).unwrap();

    let appkit = include_str!("../templates/BernAppKit.swift");
    let start = appkit
        .find("/// Cached local transparent `NSCursor`")
        .expect("BernCursor section");
    let end = appkit[start..]
        .find("// MARK: - Open panel")
        .expect("end of BernCursor section")
        + start;
    let snippet = &appkit[start..end];

    let source = root.join("cursor_test.swift");
    let program = format!(
        r#"import AppKit
import SwiftUI

{snippet}

extension View {{
    func bernCursorHidden(_ hidden: Bool) -> some View {{ modifier(BernCursorHidden(hidden: hidden)) }}
}}

struct ProbeView: View {{
    let hidden: Bool
    var body: some View {{
        Color.clear.bernCursorHidden(hidden)
    }}
}}

@main struct CursorPrimitiveTest {{
    @MainActor static func main() {{
        NSApplication.shared.setActivationPolicy(.prohibited)
        let cursor = BernCursor.hidden
        precondition(cursor.image.size == NSSize(width: 1, height: 1), "expected 1x1 transparent cursor")
        precondition(cursor.hotSpot == .zero, "expected zero hotspot")
        let same = BernCursor.hidden
        precondition(cursor === same, "expected cached singleton NSCursor")
        _ = ProbeView(hidden: true)
        _ = ProbeView(hidden: false)
    }}
}}
"#
    );
    fs::write(&source, program).unwrap();
    let binary = root.join("cursor-test");
    let compiled = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-target",
            &format!(
                "{}-apple-macos14.0",
                if std::env::consts::ARCH == "x86_64" {
                    "x86_64"
                } else {
                    "arm64"
                }
            ),
        ])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&binary).output().unwrap();
    assert!(
        ran.status.success(),
        "cursor-test failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

#[test]
fn cursor_hidden_modifier_generated_across_apple_platforms() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/hello/Bern.toml")).unwrap();
    let mut app = bern_compiler::compile(&config).unwrap().app;
    let mut props = std::collections::BTreeMap::new();
    props.insert(
        "cursor_hidden".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    app.windows.windows[0].content = Node::Element(Element {
        kind: "Stack".into(),
        id: None,
        path: "0".into(),
        props,
        children: Vec::new(),
        template: None,
        skeleton: None,
        action: None,
        source: SourceLocation {
            file: "ui.rs".into(),
            line: 1,
            column: 1,
        },
    });
    for platform in [
        bern_backend_swiftui::Platform::Macos,
        bern_backend_swiftui::Platform::Ios,
        bern_backend_swiftui::Platform::Tvos,
        bern_backend_swiftui::Platform::Watchos,
    ] {
        let code = bern_backend_swiftui::Generator::new(&app, platform).generate(0);
        assert!(
            code.contains(".bernCursorHidden(true)"),
            "expected .bernCursorHidden(true) for {platform:?}:\n{code}"
        );
    }
    assert!(include_str!("../templates/BernAppKit.swift").contains("func bernCursorHidden("));
    assert!(include_str!("../templates/BernUIKit.swift").contains("func bernCursorHidden("));
    assert!(include_str!("../templates/BernWatchKit.swift").contains("func bernCursorHidden("));
}
