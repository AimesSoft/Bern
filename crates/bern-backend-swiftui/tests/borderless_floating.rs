//! Code generation, cross-Apple-SDK Swift 6 type-checking, and macOS AppKit
//! runtime verification for borderless floating windows, horizontal resize
//! constraints, top-edge-anchored dynamic height, frame persistence,
//! `window.hovered`, attached floating strip panels, and `Text(effect:)`.

use bern_backend_swiftui::{
    MINIMUM_IOS, MINIMUM_MACOS, MINIMUM_TVOS, MINIMUM_WATCHOS, SwiftUiIos, SwiftUiMacos,
    SwiftUiTvos, SwiftUiWatchos,
};
use bern_ir::{
    AppInfo, Application, AttachEdge, Binding, Element, Expr, ExprKind, IR_VERSION, Languages,
    Node, Presentation, Prop, SourceLocation, Text, Theme, ThemeMode, WindowCatalog, WindowChrome,
    WindowDef, WindowInitial, WindowResizable, WindowRole,
};
use bern_protocol::{LocalizedText, ProtocolDescriptor, StateField, Type, TypeTable, Value};
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[path = "support/cache.rs"]
mod cache;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn loc() -> SourceLocation {
    SourceLocation {
        file: "windows.rs".into(),
        line: 1,
        column: 1,
    }
}

fn text_node(id: &str, content: &str, effect: Option<&str>) -> Node {
    let mut props = BTreeMap::new();
    props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Text(content.into()),
                    },
                    ty: Type::Text,
                },
            },
        },
    );
    if let Some(effect) = effect {
        props.insert(
            "effect".into(),
            Prop::Expr {
                expr: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Text(effect.into()),
                    },
                    ty: Type::Text,
                },
            },
        );
    }
    Node::Element(Element {
        kind: "Text".into(),
        id: Some(id.into()),
        path: format!("test.{id}"),
        props,
        template: None,
        children: Vec::new(),
        action: None,
        skeleton: None,
        source: loc(),
    })
}

fn engine_bool(field: usize) -> Expr {
    Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field,
                path: Vec::new(),
            },
        },
        ty: Type::Bool,
    }
}

fn engine_text(field: usize) -> Expr {
    Expr {
        kind: ExprKind::Binding {
            binding: Binding::Engine {
                field,
                path: Vec::new(),
            },
        },
        ty: Type::Text,
    }
}

fn window_hovered() -> Expr {
    Expr {
        kind: ExprKind::Binding {
            binding: Binding::Window {
                field: "hovered".into(),
            },
        },
        ty: Type::Bool,
    }
}

fn sample_app() -> Application {
    let hovered_content = Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: "root".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![
            text_node("title", "Now Active", Some("shadow")),
            text_node("subtitle", "Subtitle Line", Some("outline")),
            Node::If(bern_ir::IfNode {
                branches: vec![(
                    window_hovered(),
                    vec![text_node("hover_tag", "Hovered", None)],
                )],
                otherwise: Vec::new(),
            }),
        ],
        action: None,
        skeleton: None,
        source: loc(),
    });

    let strip_content = Node::Element(Element {
        kind: "Row".into(),
        id: None,
        path: "strip".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![
            text_node("strip_line", "Floating Strip", Some("outline")),
            Node::If(bern_ir::IfNode {
                branches: vec![(
                    window_hovered(),
                    vec![text_node("strip_hover", "Live", None)],
                )],
                otherwise: Vec::new(),
            }),
        ],
        action: None,
        skeleton: None,
        source: loc(),
    });

    let base_window = |id: &str| WindowDef {
        id: id.into(),
        title: LocalizedText::new([("en", id)]),
        presentation: Presentation::Auto,
        role: WindowRole::Standard,
        overlay: None,
        initial: WindowInitial::Closed,
        width: None,
        height: None,
        min_width: None,
        min_height: None,
        max_width: None,
        max_height: None,
        resizable: WindowResizable::Both,
        content: text_node("main_text", "Main", None),
        sessions: Vec::new(),
        close: None,
        chrome: WindowChrome::Standard,
        always_on_top: None,
        skip_taskbar: false,
        backdrop: None,
        appearance: None,
        dynamic_height: None,
        persist_frame: false,
        hover_leave_delay: None,
        attach_to: None,
        attach_edge: None,
        attach_gap: 0.0,
        attach_inset: 0.0,
        pass_through: false,
        no_activate: false,
        shown: None,
        immersive: None,
        idle_after: None,
        idle_enabled: None,
        landscape: None,
    };

    let mut main = base_window("main");
    main.initial = WindowInitial::Open;
    main.width = Some(800.0);
    main.height = Some(600.0);

    let mut floating = base_window("floating");
    floating.chrome = WindowChrome::Borderless;
    floating.width = Some(360.0);
    floating.min_width = Some(300.0);
    floating.min_height = Some(64.0);
    floating.max_width = Some(600.0);
    floating.max_height = Some(360.0);
    floating.resizable = WindowResizable::Horizontal;
    floating.always_on_top = Some(engine_bool(0));
    floating.skip_taskbar = true;
    floating.backdrop = Some(engine_text(1));
    floating.appearance = Some(engine_text(2));
    floating.dynamic_height = Some(Expr {
        kind: ExprKind::If {
            cond: Box::new(engine_bool(3)),
            then: Box::new(Expr {
                kind: ExprKind::Literal {
                    value: Value::Float(320.0),
                },
                ty: Type::Float,
            }),
            otherwise: Box::new(Expr {
                kind: ExprKind::Literal {
                    value: Value::Float(64.0),
                },
                ty: Type::Float,
            }),
        },
        ty: Type::Float,
    });
    floating.persist_frame = true;
    floating.hover_leave_delay = Some(0.14);
    floating.content = hovered_content;

    let mut top_strip = base_window("top_strip");
    top_strip.chrome = WindowChrome::Borderless;
    top_strip.height = Some(34.0);
    top_strip.attach_to = Some("floating".into());
    top_strip.attach_edge = Some(AttachEdge::Top);
    top_strip.attach_gap = 6.0;
    top_strip.attach_inset = 8.0;
    top_strip.pass_through = true;
    top_strip.no_activate = true;
    top_strip.shown = Some(window_hovered());
    top_strip.content = strip_content.clone();

    let mut bottom_strip = base_window("bottom_strip");
    bottom_strip.chrome = WindowChrome::Borderless;
    bottom_strip.height = Some(40.0);
    bottom_strip.attach_to = Some("floating".into());
    bottom_strip.attach_edge = Some(AttachEdge::Bottom);
    bottom_strip.attach_gap = 4.0;
    bottom_strip.attach_inset = 12.0;
    bottom_strip.pass_through = false;
    bottom_strip.no_activate = true;
    bottom_strip.shown = Some(Expr {
        kind: ExprKind::Binary {
            op: bern_ir::BinaryOp::And,
            lhs: Box::new(window_hovered()),
            rhs: Box::new(engine_bool(0)),
        },
        ty: Type::Bool,
    });
    bottom_strip.content = strip_content;

    Application {
        ir_version: IR_VERSION,
        app: AppInfo {
            id: "floating-demo".into(),
            name: LocalizedText::new([("en", "Floating Demo")]),
            bundle_id: "org.example.floatingdemo".into(),
            version: "0.1.0".into(),
            icon: None,
            platform_icons: BTreeMap::new(),
            dark_icon: None,
            dark_platform_icons: BTreeMap::new(),
            titlebar_icon: None,
            dark_titlebar_icon: None,
            alternate_icons: BTreeMap::new(),
            publisher: None,
            files_folder: false,
            cleartext_http: false,
            background_audio: false,
            overlays: false,
            photos: false,
            local_network: false,
            opens: Vec::new(),
        },
        languages: Languages {
            default: "en".into(),
            supported: vec!["en".into()],
            strict: true,
        },
        theme: Theme {
            mode: ThemeMode::System,
            brand_seed: None,
        },
        protocol: ProtocolDescriptor {
            descriptor_version: 1,
            namespace: "floating_demo".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![
                StateField {
                    name: "pinned".into(),
                    ty: Type::Bool,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                },
                StateField {
                    name: "backdrop_mode".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                },
                StateField {
                    name: "window_theme".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                },
                StateField {
                    name: "expanded".into(),
                    ty: Type::Bool,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                },
            ],
            commands: Vec::new(),
            events: Vec::new(),
            modules: Vec::new(),
        },
        types: TypeTable::default(),
        sessions: Vec::new(),
        windows: WindowCatalog {
            handle: "DemoWindows".into(),
            primary: "main".into(),
            windows: vec![main, floating, top_strip, bottom_strip],
            accent: None,
            palette: None,
            appearance: None,
            icon: None,
            font_family: None,
            menu_bar: None,
            status_item: None,
        },
        players: Vec::new(),
        components: Vec::new(),
        texts: Vec::new(),
        resources: Vec::new(),
        layouts: None,
        contracts: Vec::new(),
        style: bern_ir::style::StyleSheet::default(),
        native_files: Vec::new(),
    }
}

fn generate_for(platform: &str, target: &dyn Target) -> PathBuf {
    let root = workspace();
    let app = sample_app();
    let target_config = TargetConfig {
        name: platform.into(),
        ui: Some("swiftui".into()),
        platform: platform.into(),
        ..TargetConfig::default()
    };
    let diagnostics = target.check(&app, &target_config);
    assert!(diagnostics.is_empty(), "{platform}: {diagnostics:?}");
    let output = root.join(format!("target/bern-test/swiftui-floating-{platform}"));
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: root.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: target_config,
        protocol_package: "demo_protocol".into(),
        protocol_path: root.clone(),
        protocol_module: "demo_protocol".into(),
        engine_package: "demo_engine".into(),
        engine_path: root.clone(),
        engine_type: "demo_engine::Engine".into(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    for file in target.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    output
}

enum AppleSdk {
    Macos,
    Ios,
    Tvos,
    Watchos,
}

fn typecheck(output: &Path, sdk: AppleSdk) {
    let arch = if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    };
    let (sdk_name, target, platform_file) = match sdk {
        AppleSdk::Macos => (
            "macosx",
            format!("{arch}-apple-macos{MINIMUM_MACOS}"),
            "BernAppKit.swift",
        ),
        AppleSdk::Ios => (
            "iphonesimulator",
            format!("{arch}-apple-ios{MINIMUM_IOS}-simulator"),
            "BernUIKit.swift",
        ),
        AppleSdk::Tvos => (
            "appletvsimulator",
            format!("{arch}-apple-tvos{MINIMUM_TVOS}-simulator"),
            "BernUIKit.swift",
        ),
        AppleSdk::Watchos => (
            "watchsimulator",
            format!("{arch}-apple-watchos{MINIMUM_WATCHOS}-simulator"),
            "BernWatchKit.swift",
        ),
    };
    let Some(sdk_path) = Command::new("xcrun")
        .args(["--sdk", sdk_name, "--show-sdk-path"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    else {
        eprintln!("no {sdk_name} SDK; skipping type check");
        return;
    };
    let sources = output.join("Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-O",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-sdk",
        ])
        .arg(sdk_path)
        .arg("-target")
        .arg(target)
        .arg("-module-cache-path")
        .arg(cache::module_cache(&workspace()))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join(platform_file))
        .arg(sources.join("BernGenerated.swift"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc ({sdk_name}) rejected generated Swift:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn macos_generates_and_typechecks_borderless_attached_and_text_effect() {
    let output = generate_for("macos", &SwiftUiMacos);
    let swift = std::fs::read_to_string(output.join("Sources/BernGenerated.swift")).unwrap();

    for expected in [
        // Borderless window behavior and properties
        "borderless: true",
        "minWidth: 300.0",
        "minHeight: 64.0",
        "maxWidth: 600.0",
        "maxHeight: 360.0",
        "resizable: .horizontal",
        "dynamicHeight: Double(((bernEngine.expanded) ? (Double(320.0)) : (Double(64.0))))",
        "alwaysOnTop: bernEngine.pinned",
        "skipTaskbar: true",
        "backdrop: bernEngine.backdropMode",
        "appearance: bernEngine.windowTheme",
        "persistFrame: true",
        "hoverLeaveDelay: 0.14",
        // Scene chrome and default size fallback (width + min_height when height is dynamic)
        ".windowStyle(.hiddenTitleBar)",
        ".defaultSize(width: 360.0, height: 64.0)",
        ".windowResizability(.contentMinSize)",
        // Dynamic height omits minHeight from SwiftUI .frame so AppKit controls height freely
        ".frame(minWidth: 300.0)",
        // Host mounts attached strip hosts in background
        "BernAttachedHost2(hostContext: context)",
        "BernAttachedHost3(hostContext: context)",
        // Attached hosts map `window.hovered` to hostContext
        "struct BernAttachedHost2: View {",
        "private var bernWindow: BernWindowContext { hostContext }",
        "edge: .top, gap: 6.0, inset: 8.0, explicitHeight: 34.0, minHeight: nil, passThrough: true, noActivate: true, shown: bernWindow.hovered",
        "edge: .bottom, gap: 4.0, inset: 12.0, explicitHeight: 40.0, minHeight: nil, passThrough: false, noActivate: true, shown: (bernWindow.hovered) && (bernEngine.pinned)",
        // Attached window kinds flagged and excluded from standalone scenes
        r#"BernWindowKind(id: "top_strip", title: "", isSettings: false, isDialog: false, isUtility: false, isAttached: true"#,
        r#"BernWindowKind(id: "bottom_strip", title: "", isSettings: false, isDialog: false, isUtility: false, isAttached: true"#,
        // Text effects & window.hovered
        r#".bernTextEffect("shadow")"#,
        r#".bernTextEffect("outline")"#,
        "if bernWindow.hovered {",
    ] {
        assert!(
            swift.contains(expected),
            "BernGenerated.swift lacks `{expected}`:\n{swift}"
        );
    }

    // Attached windows must never become standalone top-level SwiftUI.Window scenes.
    for forbidden in [
        r#"), id: "top_strip""#,
        r#"), id: "bottom_strip""#,
        ".frame(minWidth: 300.0, minHeight: 64.0)",
    ] {
        assert!(
            !swift.contains(forbidden),
            "BernGenerated.swift should not contain `{forbidden}`"
        );
    }

    typecheck(&output, AppleSdk::Macos);
}

#[test]
fn non_macos_apple_targets_typecheck_new_window_and_text_primitives() {
    let ios = generate_for("ios", &SwiftUiIos);
    typecheck(&ios, AppleSdk::Ios);

    let tvos = generate_for("tvos", &SwiftUiTvos);
    typecheck(&tvos, AppleSdk::Tvos);

    let watchos = generate_for("watchos", &SwiftUiWatchos);
    typecheck(&watchos, AppleSdk::Watchos);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_appkit_runtime_math_and_hover_propagation() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    let appkit = include_str!("../templates/BernAppKit.swift");

    // Extract self-contained pieces or compile minimal harness with the real types.
    let top_anchored = appkit
        .split_once("struct ResizeLimits: Equatable {")
        .unwrap()
        .1
        .split_once("weak var nsWindow: NSWindow?")
        .unwrap()
        .0;
    let clamped_helpers = appkit
        .split_once("static func frameDefaultsKey(")
        .unwrap()
        .1
        .split_once("func schedulePersistFrame(")
        .unwrap()
        .0;
    let target_frames = appkit
        .split_once("static func targetFrames(")
        .unwrap()
        .1
        .split_once("func configure(")
        .unwrap()
        .0;

    assert!(runtime.contains("var hovered = false"));
    assert!(runtime.contains("func setHovered(_ value: Bool)"));
    assert!(appkit.contains("NSVisualEffectView"));
    assert!(appkit.contains("windowWillResize"));
    assert!(appkit.contains("addChildWindow(panel, ordered: .above)"));
    assert!(appkit.contains("NSTrackingArea("));

    let swift_test = format!(
        r#"
import AppKit

enum BernWindowResizable: Equatable, Sendable {{ case both, horizontal, vertical, none }}
enum BernAttachEdge: Equatable, Sendable {{ case top, bottom }}

@MainActor
final class MiniContext {{
    var hovered = false
    var children: [MiniContext] = []
    func setHovered(_ v: Bool) {{
        guard hovered != v else {{ return }}
        hovered = v
        for c in children {{ c.hovered = v }}
    }}
}}

@MainActor
enum Harness {{
    struct ResizeLimits: Equatable {{
{top_anchored}

    static func frameDefaultsKey(
{clamped_helpers}

    static func targetFrames(
{target_frames}
}}

@main
enum FloatingRuntimeTest {{
    @MainActor static func main() {{
        // 1. Horizontal resize locks vertical height and clamps width to [300, 600].
        let limits = Harness.ResizeLimits(
            minWidth: 300, minHeight: 64, maxWidth: 600, maxHeight: 360, resizable: .horizontal
        )
        let current = NSSize(width: 360, height: 64)
        let narrowed = limits.clamp(NSSize(width: 180, height: 220), current: current)
        precondition(narrowed == NSSize(width: 300, height: 64), "min width & locked height")
        let widened = limits.clamp(NSSize(width: 900, height: 40), current: current)
        precondition(widened == NSSize(width: 600, height: 64), "max width & locked height")

        // 2. Top-edge anchoring keeps frame.maxY constant on expand & collapse.
        let collapsed = NSRect(x: 200, y: 736, width: 360, height: 64) // maxY == 800
        let expanded = Harness.topAnchoredFrame(from: collapsed, newHeight: 320)
        precondition(expanded.maxY == 800 && expanded.origin.y == 480 && expanded.height == 320)
        let back = Harness.topAnchoredFrame(from: expanded, newHeight: 64)
        precondition(back == collapsed)

        // 3. Persist frame restores within visibleFrame while honoring targetHeight.
        let visible = NSRect(x: 0, y: 0, width: 1440, height: 900)
        let restored = Harness.clampedRestoredFrame(
            savedX: 2000, savedTopY: 850, savedWidth: 420, targetHeight: 64,
            minWidth: 300, maxWidth: 600, visible: visible
        )
        precondition(restored.origin.x == 1020 && restored.width == 420 && restored.height == 64 && restored.maxY == 850)
        precondition(!Harness.frameDefaultsKey(windowID: "mini", bundleID: "org.example.app").hasPrefix("bern."))

        // 4. Attached strip geometry (top & bottom) matches host width - 2*inset and gap.
        let host = NSRect(x: 100, y: 400, width: 360, height: 80) // minY=400, maxY=480
        let top = Harness.targetFrames(hostFrame: host, edge: .top, gap: 6, inset: 8, height: 34)
        precondition(top.shown == NSRect(x: 108, y: 486, width: 344, height: 34))
        precondition(top.hidden.origin.y < top.shown.origin.y, "top strip expands upward")
        let bottom = Harness.targetFrames(hostFrame: host, edge: .bottom, gap: 4, inset: 12, height: 40)
        precondition(bottom.shown == NSRect(x: 112, y: 356, width: 336, height: 40))
        precondition(bottom.hidden.origin.y > bottom.shown.origin.y, "bottom strip expands downward")

        // 5. Hover propagation synchronously mirrors host hover into attached child.
        let parentCtx = MiniContext()
        let childCtx = MiniContext()
        parentCtx.children.append(childCtx)
        parentCtx.setHovered(true)
        precondition(childCtx.hovered == true)
        parentCtx.setHovered(false)
        precondition(childCtx.hovered == false)
    }}
}}
"#
    );

    let dir = std::env::temp_dir().join(format!("bern-floating-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("main.swift");
    std::fs::write(&source, swift_test).unwrap();
    let binary = dir.join("test");
    let compiled = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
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
        "runtime test failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
