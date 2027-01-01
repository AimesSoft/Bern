//! Code generation, cross-Apple-SDK Swift 6 type-checking, and macOS AppKit
//! runtime verification for borderless floating windows, horizontal resize
//! constraints, top-edge-anchored dynamic height, frame persistence,
//! `window.hovered`, attached floating strip panels, and `Text(effect:)`.

use bern_backend_swiftui::{
    MINIMUM_IOS, MINIMUM_MACOS, MINIMUM_TVOS, MINIMUM_WATCHOS, SwiftUiIos, SwiftUiMacos,
    SwiftUiTvos, SwiftUiWatchos,
};
use bern_ir::{
    Action, AppInfo, Application, AttachEdge, Binding, Element, Expr, ExprKind, IR_VERSION,
    Languages, Node, Presentation, Prop, SourceLocation, Text, Theme, ThemeMode, WindowCatalog,
    WindowChrome, WindowDef, WindowInitial, WindowOp, WindowResizable, WindowRole,
};
use bern_protocol::{LocalizedText, ProtocolDescriptor, StateField, Type, TypeTable, Value};
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

mod support;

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
        hide_on_deactivate: None,
        snap_to_edges: None,
        skip_taskbar: false,
        multi: false,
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
        keep_screen_on: None,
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
            dynamic_color: false,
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
                    per_session: false,
                },
                StateField {
                    name: "backdrop_mode".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                },
                StateField {
                    name: "window_theme".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                },
                StateField {
                    name: "expanded".into(),
                    ty: Type::Bool,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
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
            dynamic_color: None,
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
        .arg(support::cache::module_cache(&workspace()))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join(platform_file))
        .args(support::generated_swift_files(&sources))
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
    let swift = support::read_generated_swift(&output.join("Sources"));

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

fn button_node(id: &str, label: &str, action: Action) -> Node {
    let mut props = BTreeMap::new();
    props.insert(
        "label".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Text(label.into()),
                    },
                    ty: Type::Text,
                },
            },
        },
    );
    Node::Element(Element {
        kind: "Button".into(),
        id: Some(id.into()),
        path: format!("test.{id}"),
        props,
        template: None,
        children: Vec::new(),
        action: Some(action),
        skeleton: None,
        source: loc(),
    })
}

fn drag_area_node(path: &str, child: Node) -> Node {
    Node::Element(Element {
        kind: "WindowDragArea".into(),
        id: None,
        path: path.into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![child],
        action: None,
        skeleton: None,
        source: loc(),
    })
}

fn window_key_expr() -> Expr {
    Expr {
        kind: ExprKind::Binding {
            binding: Binding::Window {
                field: "key".into(),
            },
        },
        ty: Type::Text,
    }
}

fn literal_text(value: &str) -> Expr {
    Expr {
        kind: ExprKind::Literal {
            value: Value::Text(value.into()),
        },
        ty: Type::Text,
    }
}

fn literal_bool(value: bool) -> Expr {
    Expr {
        kind: ExprKind::Literal {
            value: Value::Bool(value),
        },
        ty: Type::Bool,
    }
}

fn floating_panels_app() -> Application {
    let mut app = sample_app();
    app.protocol.state.push(StateField {
        name: "auto_hide".into(),
        ty: Type::Bool,
        doc: String::new(),
        content: false,
        stream: false,
        keyed: None,
        per_session: false,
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
        content: text_node("body", id, None),
        sessions: Vec::new(),
        close: None,
        chrome: WindowChrome::Standard,
        always_on_top: None,
        hide_on_deactivate: None,
        snap_to_edges: None,
        skip_taskbar: false,
        multi: false,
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
        keep_screen_on: None,
    };

    let mut main = base_window("main");
    main.initial = WindowInitial::Open;
    main.width = Some(960.0);
    main.height = Some(640.0);
    main.content = Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: "main.root".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![
            button_node(
                "open_palette",
                "Open Palette",
                Action::Window {
                    op: WindowOp::Open,
                    window: "tool_palette".into(),
                    key: None,
                },
            ),
            button_node(
                "open_inspector",
                "Open Inspector",
                Action::Window {
                    op: WindowOp::Open,
                    window: "inspector".into(),
                    key: Some(literal_text("item-a")),
                },
            ),
            button_node(
                "activate_inspector",
                "Focus Inspector",
                Action::Window {
                    op: WindowOp::Activate,
                    window: "inspector".into(),
                    key: Some(literal_text("item-a")),
                },
            ),
            button_node(
                "close_inspector",
                "Close Inspector",
                Action::Window {
                    op: WindowOp::Close,
                    window: "inspector".into(),
                    key: Some(literal_text("item-a")),
                },
            ),
            button_node(
                "close_utility",
                "Close Utility",
                Action::Window {
                    op: WindowOp::Close,
                    window: "utility_regular".into(),
                    key: None,
                },
            ),
        ],
        action: None,
        skeleton: None,
        source: loc(),
    });

    // Regular SwiftUI.Window with role=utility, hide_on_deactivate, and WindowDragArea.
    let mut utility_regular = base_window("utility_regular");
    utility_regular.role = WindowRole::Utility;
    utility_regular.chrome = WindowChrome::Borderless;
    utility_regular.width = Some(300.0);
    utility_regular.height = Some(200.0);
    utility_regular.always_on_top = Some(engine_bool(0));
    utility_regular.hide_on_deactivate = Some(engine_bool(4));
    utility_regular.content = Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: "utility.root".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![drag_area_node(
            "utility.drag",
            text_node("utility_title", "Utility Header", None),
        )],
        action: None,
        skeleton: None,
        source: loc(),
    });

    // Non-activating borderless floating NSPanel with WindowDragArea and hide_on_deactivate.
    let mut tool_palette = base_window("tool_palette");
    tool_palette.role = WindowRole::Utility;
    tool_palette.chrome = WindowChrome::Borderless;
    tool_palette.no_activate = true;
    tool_palette.width = Some(280.0);
    tool_palette.height = Some(360.0);
    tool_palette.min_width = Some(220.0);
    tool_palette.min_height = Some(200.0);
    tool_palette.max_width = Some(480.0);
    tool_palette.max_height = Some(640.0);
    tool_palette.always_on_top = Some(engine_bool(0));
    tool_palette.hide_on_deactivate = Some(literal_bool(true));
    tool_palette.skip_taskbar = true;
    tool_palette.backdrop = Some(engine_text(1));
    tool_palette.appearance = Some(engine_text(2));
    tool_palette.persist_frame = true;
    tool_palette.hover_leave_delay = Some(0.12);
    tool_palette.content = Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: "palette.root".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![drag_area_node(
            "palette.drag",
            Node::Element(Element {
                kind: "Row".into(),
                id: None,
                path: "palette.header".into(),
                props: BTreeMap::new(),
                template: None,
                children: vec![text_node("palette_title", "Tools", None)],
                action: None,
                skeleton: None,
                source: loc(),
            }),
        )],
        action: None,
        skeleton: None,
        source: loc(),
    });

    // Multi-instance keyed floating NSPanel displaying `window.key` and closing by key.
    let mut key_text_props = BTreeMap::new();
    key_text_props.insert(
        "content".into(),
        Prop::Text {
            text: Text::Dynamic {
                expr: window_key_expr(),
            },
        },
    );
    let key_text = Node::Element(Element {
        kind: "Text".into(),
        id: Some("key_label".into()),
        path: "inspector.key".into(),
        props: key_text_props,
        template: None,
        children: Vec::new(),
        action: None,
        skeleton: None,
        source: loc(),
    });

    let mut inspector = base_window("inspector");
    inspector.role = WindowRole::Utility;
    inspector.chrome = WindowChrome::Borderless;
    inspector.no_activate = true;
    inspector.multi = true;
    inspector.width = Some(300.0);
    inspector.height = Some(260.0);
    inspector.min_width = Some(220.0);
    inspector.min_height = Some(180.0);
    inspector.max_width = Some(520.0);
    inspector.max_height = Some(600.0);
    inspector.persist_frame = true;
    inspector.content = Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: "inspector.root".into(),
        props: BTreeMap::new(),
        template: None,
        children: vec![
            drag_area_node("inspector.drag", key_text),
            button_node(
                "close_self",
                "Close",
                Action::Window {
                    op: WindowOp::Close,
                    window: "inspector".into(),
                    key: Some(window_key_expr()),
                },
            ),
        ],
        action: None,
        skeleton: None,
        source: loc(),
    });

    app.windows.windows = vec![main, utility_regular, tool_palette, inspector];
    app
}

fn generate_app_for(
    app: &Application,
    label: &str,
    platform: &str,
    target: &dyn Target,
) -> PathBuf {
    let root = workspace();
    let target_config = TargetConfig {
        name: platform.into(),
        ui: Some("swiftui".into()),
        platform: platform.into(),
        ..TargetConfig::default()
    };
    let diagnostics = target.check(app, &target_config);
    assert!(diagnostics.is_empty(), "{platform}: {diagnostics:?}");
    let output = root.join(format!("target/bern-test/swiftui-{label}-{platform}"));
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
    for file in target.generate(app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    output
}

#[test]
fn floating_panel_drag_area_hide_on_deactivate_and_multi_key_codegen_and_typecheck() {
    let app = floating_panels_app();

    let macos = generate_app_for(&app, "panels", "macos", &SwiftUiMacos);
    let macos_swift = support::read_generated_swift(&macos.join("Sources"));

    for expected in [
        // WindowDragArea modifier
        ".modifier(BernWindowDragArea())",
        // Regular SwiftUI.Window with utility + hide_on_deactivate + drag area
        "hideOnDeactivate: bernEngine.autoHide",
        "isUtility: true",
        "hasDragArea: true",
        r#"SwiftUI.Window(SwiftUI.Text(verbatim: BernText.string("")), id: "utility_regular")"#,
        // Floating NSPanel registration and behavior
        r#"BernHost.shared.registerPanel(id: "tool_palette") { key in"#,
        "BernFloatingPanelController(",
        "noActivate: true",
        "initialHideOnDeactivate: true",
        ".modifier(BernFloatingPanelBehavior(context: context, borderless: true, alwaysOnTop: bernEngine.pinned, hideOnDeactivate: true, backdrop: bernEngine.backdropMode, appearance: bernEngine.windowTheme, hoverLeaveDelay: 0.12, hasDragArea: true))",
        // Multi-instance keyed panel + window.key + keyed actions
        r#"BernHost.shared.registerPanel(id: "inspector") { key in"#,
        "multi: true",
        "isMulti: true",
        "bernWindow.key",
        r#"BernHost.shared.open("tool_palette")"#,
        r#"BernHost.shared.open("inspector", key: "item-a")"#,
        r#"BernHost.shared.activate("inspector", key: "item-a")"#,
        r#"BernHost.shared.close("inspector", key: "item-a")"#,
        r#"BernHost.shared.close("inspector", key: bernWindow.key)"#,
        r#"BernHost.shared.close("utility_regular")"#,
    ] {
        assert!(
            macos_swift.contains(expected),
            "macOS BernGenerated.swift lacks `{expected}`:\n{macos_swift}"
        );
    }

    // Panel-backed macOS windows must not emit SwiftUI.Window scenes.
    for forbidden in [r#"), id: "tool_palette""#, r#"), id: "inspector""#] {
        assert!(
            !macos_swift.contains(forbidden),
            "macOS BernGenerated.swift should not contain `{forbidden}`"
        );
    }

    typecheck(&macos, AppleSdk::Macos);

    // Non-macOS Apple targets: iOS (in-app virtual sheets & floating utility panels), tvOS, watchOS.
    let ios = generate_app_for(&app, "panels", "ios", &SwiftUiIos);
    let ios_swift = support::read_generated_swift(&ios.join("Sources"));
    for expected in [
        r#"case "inspector":"#,
        "BernWindow3(key: key)",
        "let (kind, key) = BernHost.splitInstanceSlot(slot)",
        "init(key: String = \"\") {",
    ] {
        assert!(
            ios_swift.contains(expected),
            "iOS BernGenerated.swift lacks `{expected}`:\n{ios_swift}"
        );
    }
    for forbidden in [
        r#"), id: "tool_palette""#,
        r#"), id: "inspector""#,
        r#"BernSheetChrome(kind: "tool_palette""#,
    ] {
        assert!(
            !ios_swift.contains(forbidden),
            "iOS BernGenerated.swift should not contain `{forbidden}`"
        );
    }
    let ios_uikit = std::fs::read_to_string(ios.join("Sources/BernUIKit.swift")).unwrap();
    assert!(
        !ios_uikit.contains("hasMultipleActiveScenes"),
        "iOS BernUIKit.swift must not treat multiple connected scenes as windowed menu-bar mode"
    );
    assert!(
        ios_uikit.contains("BernFloatingWindowsOverlay"),
        "iOS BernUIKit.swift must host in-app floating utility windows"
    );
    typecheck(&ios, AppleSdk::Ios);

    let tvos = generate_app_for(&app, "panels", "tvos", &SwiftUiTvos);
    typecheck(&tvos, AppleSdk::Tvos);

    let watchos = generate_app_for(&app, "panels", "watchos", &SwiftUiWatchos);
    typecheck(&watchos, AppleSdk::Watchos);
}

#[cfg(target_os = "macos")]
#[test]
fn macos_appkit_floating_panel_drag_resize_and_multi_key_runtime() {
    let dir = std::env::temp_dir().join(format!("bern-panel-runtime-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
    let c_stub = dir.join("bern_stub.c");
    std::fs::write(
        &c_stub,
        r#"
#include "bern.h"
#include <stdlib.h>
#include <string.h>
#include <stdio.h>

static int g_dummy_app = 1;
static uint64_t g_next_gen = 1;
static int g_opened_keyed_calls = 0;
static int g_closed_calls = 0;
static char g_last_opened_key[256] = {0};

static BernBuffer make_buf(const uint8_t *data, size_t len) {
    uint8_t *ptr = (uint8_t *)malloc(len ? len : 1);
    if (len) memcpy(ptr, data, len);
    BernBuffer b = { ptr, len, len ? len : 1 };
    return b;
}

static void write_u32(uint8_t *p, uint32_t v) {
    p[0] = (uint8_t)(v & 0xFF);
    p[1] = (uint8_t)((v >> 8) & 0xFF);
    p[2] = (uint8_t)((v >> 16) & 0xFF);
    p[3] = (uint8_t)((v >> 24) & 0xFF);
}

static void write_u64(uint8_t *p, uint64_t v) {
    for (int i = 0; i < 8; i++) p[i] = (uint8_t)((v >> (8 * i)) & 0xFF);
}

int bern_test_opened_keyed_count(void) { return g_opened_keyed_calls; }
int bern_test_closed_count(void) { return g_closed_calls; }
const char *bern_test_last_key(void) { return g_last_opened_key; }

void bern_platform_language(const uint8_t *tag, size_t len) { (void)tag; (void)len; }
void bern_platform_install(void *ctx, int32_t (*req)(void *, const uint8_t *, size_t, const uint8_t *, size_t, const uint8_t *, size_t)) { (void)ctx; (void)req; }
void bern_platform_install_with_reply(void *ctx, int32_t (*req)(void *, const uint8_t *, size_t, const uint8_t *, size_t, const uint8_t *, size_t, void *, BernPlatformReply)) { (void)ctx; (void)req; }
void bern_files_opened(const uint8_t *url, size_t len) { (void)url; (void)len; }
uint8_t bern_files_served(const uint8_t *url, size_t len) { (void)url; (void)len; return 0; }
BernBuffer bern_files_read(const uint8_t *url, size_t len) { (void)url; (void)len; return make_buf(NULL, 0); }
void bern_app_native_windows(uint8_t native) { (void)native; }
BernApp *bern_app_start(uint64_t fp, const uint8_t *res, size_t res_len, BernCallbacks cb, BernBuffer *err) {
    (void)fp; (void)res; (void)res_len; (void)cb;
    if (err) *err = make_buf(NULL, 0);
    return (BernApp *)&g_dummy_app;
}
void bern_app_stop(BernApp *app) { (void)app; }
uint8_t bern_log_level(void) { return 2; }
void bern_log(uint8_t level, const uint8_t *target, size_t target_len, const uint8_t *message, size_t message_len) {
    (void)level; (void)target; (void)target_len; (void)message; (void)message_len;
}
BernBuffer bern_app_snapshot(BernApp *app) {
    (void)app;
    uint8_t out[12] = {0};
    write_u64(out, 1);
    write_u32(out + 8, 0);
    return make_buf(out, sizeof(out));
}
BernBuffer bern_app_engine_id(BernApp *app) { (void)app; return make_buf((const uint8_t *)"test", 4); }
BernBuffer bern_app_channel(BernApp *app) { (void)app; return make_buf((const uint8_t *)"dev", 3); }
void bern_app_dispatch(BernApp *app, uint32_t cmd, const uint8_t *p, size_t l, uint64_t t) { (void)app; (void)cmd; (void)p; (void)l; (void)t; }

static BernBuffer make_window_opened_response(uint32_t kind, const char *suffix) {
    uint64_t gen = g_next_gen++;
    char id[128];
    int id_len = snprintf(id, sizeof(id), "w%u#%llu%s", kind, (unsigned long long)gen, suffix ? suffix : "");
    size_t total = 1 + 8 + 4 + (size_t)id_len + 4;
    uint8_t *buf = (uint8_t *)calloc(1, total);
    buf[0] = 0;
    write_u64(buf + 1, gen);
    write_u32(buf + 9, (uint32_t)id_len);
    memcpy(buf + 13, id, (size_t)id_len);
    write_u32(buf + 13 + id_len, 0);
    BernBuffer b = { buf, total, total };
    return b;
}

BernBuffer bern_window_opened(BernApp *app, uint32_t kind) {
    (void)app;
    return make_window_opened_response(kind, "");
}

BernBuffer bern_window_opened_keyed(BernApp *app, uint32_t kind, const uint8_t *key_ptr, size_t key_len) {
    (void)app;
    g_opened_keyed_calls++;
    size_t n = key_len < sizeof(g_last_opened_key) - 1 ? key_len : sizeof(g_last_opened_key) - 1;
    if (key_ptr && n > 0) memcpy(g_last_opened_key, key_ptr, n);
    g_last_opened_key[n] = '\0';
    char suffix[280];
    snprintf(suffix, sizeof(suffix), ":%s", g_last_opened_key);
    return make_window_opened_response(kind, suffix);
}

void bern_window_closed(BernApp *app, uint32_t kind, uint64_t gen) {
    (void)app; (void)kind; (void)gen;
    g_closed_calls++;
}

uint64_t bern_window_facts(BernApp *app, uint32_t kind, uint64_t gen, uint8_t s, uint8_t v, uint8_t sz, double x, double y, double w, double h, uint8_t f, uint32_t a) {
    (void)app; (void)kind; (void)gen; (void)s; (void)v; (void)sz; (void)x; (void)y; (void)w; (void)h; (void)f; (void)a;
    return 1;
}

BernBuffer bern_window_request_close(BernApp *app, uint32_t kind, uint64_t gen, uint8_t nc, uint8_t cs) {
    (void)app; (void)kind; (void)gen; (void)nc; (void)cs;
    uint8_t out[2] = {0, 0};
    return make_buf(out, sizeof(out));
}

BernBuffer bern_window_confirm_close(BernApp *app, uint32_t kind, uint64_t gen, const uint8_t *b, size_t l) {
    (void)app; (void)kind; (void)gen; (void)b; (void)l;
    uint8_t out[2] = {0, 0};
    return make_buf(out, sizeof(out));
}

BernBuffer bern_session_set(BernApp *app, uint32_t k, uint64_t g, uint32_t s, uint32_t f, const uint8_t *v, size_t l) {
    (void)app; (void)k; (void)g; (void)s; (void)f; (void)v; (void)l;
    uint8_t out[1] = {0};
    return make_buf(out, 1);
}
void bern_session_complete(BernApp *app, uint64_t req, const uint8_t *b, size_t l) { (void)app; (void)req; (void)b; (void)l; }
BernBuffer bern_query_open(BernApp *app, uint32_t k, uint64_t g, uint32_t q) { (void)app; (void)k; (void)g; (void)q; uint8_t o[9] = {0}; return make_buf(o, 9); }
BernBuffer bern_query_request(BernApp *app, uint64_t s, const uint8_t *p, size_t l) { (void)app; (void)s; (void)p; (void)l; uint8_t o[1] = {0}; return make_buf(o, 1); }
void bern_query_close(BernApp *app, uint64_t s) { (void)app; (void)s; }
BernBuffer bern_media_executor_attached(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; uint8_t o[1] = {0}; return make_buf(o, 1); }
void bern_media_executor_detached(BernApp *app) { (void)app; }
BernBuffer bern_media_snapshot(BernApp *app) { (void)app; uint8_t o[4] = {0}; return make_buf(o, 4); }
void bern_media_dispatch(BernApp *app, uint32_t c, const uint8_t *p, size_t l, uint64_t t) { (void)app; (void)c; (void)p; (void)l; (void)t; }
BernBuffer bern_media_create(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; uint8_t o[1] = {0}; return make_buf(o, 1); }
BernBuffer bern_media_bind(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; uint8_t o[1] = {0}; return make_buf(o, 1); }
void bern_media_release(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_view(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_complete(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_event(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
BernBuffer bern_media_kernel_attach(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; uint8_t o[1] = {0}; return make_buf(o, 1); }
void bern_media_surface_attach(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_surface_resize(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_surface_detach(BernApp *app, const uint8_t *b, size_t l) { (void)app; (void)b; (void)l; }
void bern_media_surface_frame(BernApp *app, const uint8_t *v, size_t l, double n, double t) { (void)app; (void)v; (void)l; (void)n; (void)t; }
uint8_t bern_svg_cached(const uint8_t *k, size_t l) { (void)k; (void)l; return 0; }
BernSvgPlayer *bern_svg_open(const uint8_t *k, size_t kl, const uint8_t *d, size_t dl) { (void)k; (void)kl; (void)d; (void)dl; return NULL; }
void bern_svg_free(BernSvgPlayer *p) { (void)p; }
uint8_t bern_svg_configure(BernSvgPlayer *p, uint8_t pl, double sp, double rs, uint8_t f, uint8_t i, uint8_t d, uint8_t rm, uint32_t c) { (void)p; (void)pl; (void)sp; (void)rs; (void)f; (void)i; (void)d; (void)rm; (void)c; return 0; }
uint8_t bern_svg_pointer(BernSvgPlayer *p, uint8_t k, float x, float y) { (void)p; (void)k; (void)x; (void)y; return 0; }
uint8_t bern_svg_render(BernSvgPlayer *p, double now, uint32_t w, uint32_t h, uint8_t f) { (void)p; (void)now; (void)w; (void)h; (void)f; return 0; }
const uint8_t *bern_svg_pixels_ptr(const BernSvgPlayer *p) { (void)p; return NULL; }
size_t bern_svg_pixels_len(const BernSvgPlayer *p) { (void)p; return 0; }
void bern_buffer_free(BernBuffer b) { if (b.ptr) free(b.ptr); }
uint8_t bern_overlay_rect(const uint8_t *id, size_t l, double *x, double *y, double *w, double *h) { (void)id; (void)l; (void)x; (void)y; (void)w; (void)h; return 0; }
void bern_global_shortcut_set_suspended(uint8_t s) { (void)s; }
"#,
    )
    .unwrap();

    let bridging = dir.join("bridge.h");
    std::fs::write(
        &bridging,
        format!(
            "#include \"{}\"\nint bern_test_opened_keyed_count(void);\nint bern_test_closed_count(void);\nconst char *bern_test_last_key(void);\n",
            templates.join("bern.h").display()
        ),
    )
    .unwrap();

    let swift_main = dir.join("PanelRuntimeMain.swift");
    std::fs::write(
        &swift_main,
        r#"
import AppKit
import SwiftUI

let bernAppBreakpoints = BernBreakpoints(compact: 600, medium: 900, expanded: 1200)

@MainActor
@Observable
final class BernEngine {
    static let shared = BernEngine()
}

@main
enum PanelRuntimeTest {
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)

        let host = BernHost.shared
        host.start(
            fingerprint: 1,
            kinds: [
                BernWindowKind(id: "main", title: "Main", isSettings: false, isDialog: false, isUtility: false, isAttached: false, overlay: nil, defaultSize: CGSize(width: 800, height: 600)),
                BernWindowKind(id: "palette", title: "Palette", isSettings: false, isDialog: false, isUtility: true, isAttached: false, overlay: nil, defaultSize: CGSize(width: 280, height: 320)),
                BernWindowKind(id: "inspector", title: "Inspector", isSettings: false, isDialog: false, isUtility: true, isAttached: false, overlay: nil, defaultSize: CGSize(width: 300, height: 240), isMulti: true),
                BernWindowKind(id: "sticky", title: "Sticky", isSettings: false, isDialog: false, isUtility: true, isAttached: false, overlay: nil, defaultSize: CGSize(width: 260, height: 200)),
            ],
            primary: "main"
        ) { _, _ in }

        host.registerPanel(id: "palette") { key in
            BernFloatingPanelController(
                spec: BernFloatingPanelSpec(
                    kind: 1,
                    kindID: "palette",
                    key: key,
                    titleKey: "Palette",
                    isUtility: true,
                    borderless: true,
                    noActivate: true,
                    multi: false,
                    skipTaskbar: true,
                    persistFrame: false,
                    hasDragArea: true,
                    width: 280,
                    height: 320,
                    minWidth: 200,
                    minHeight: 160,
                    maxWidth: 500,
                    maxHeight: 600,
                    resizable: .both,
                    hoverLeaveDelay: 0.12,
                    initialAlwaysOnTop: true,
                    initialHideOnDeactivate: true
                ),
                sessions: { [] },
                content: { ctx in
                    AnyView(
                        BernWindowRoot(context: ctx) {
                            Text("Palette").modifier(BernWindowDragArea())
                        }
                        .modifier(BernFloatingPanelBehavior(
                            context: ctx,
                            borderless: true,
                            alwaysOnTop: true,
                            hideOnDeactivate: true,
                            backdrop: "acrylic",
                            hasDragArea: true
                        ))
                        .environment(BernEngine.shared)
                    )
                }
            )
        }

        host.registerPanel(id: "inspector") { key in
            BernFloatingPanelController(
                spec: BernFloatingPanelSpec(
                    kind: 2,
                    kindID: "inspector",
                    key: key,
                    titleKey: "Inspector",
                    isUtility: true,
                    borderless: true,
                    noActivate: true,
                    multi: true,
                    skipTaskbar: true,
                    persistFrame: false,
                    hasDragArea: true,
                    width: 300,
                    height: 240,
                    minWidth: 220,
                    minHeight: 180,
                    maxWidth: 520,
                    maxHeight: 600,
                    resizable: .both,
                    initialHideOnDeactivate: true
                ),
                sessions: { [] },
                content: { ctx in
                    AnyView(
                        BernWindowRoot(context: ctx) {
                            Text(ctx.key).modifier(BernWindowDragArea())
                        }
                        .modifier(BernFloatingPanelBehavior(
                            context: ctx,
                            borderless: true,
                            hideOnDeactivate: true,
                            hasDragArea: true
                        ))
                        .environment(BernEngine.shared)
                    )
                }
            )
        }

        host.registerPanel(id: "sticky") { key in
            BernFloatingPanelController(
                spec: BernFloatingPanelSpec(
                    kind: 3,
                    kindID: "sticky",
                    key: key,
                    titleKey: "Sticky",
                    isUtility: true,
                    borderless: true,
                    noActivate: true,
                    multi: false,
                    skipTaskbar: true,
                    persistFrame: false,
                    hasDragArea: true,
                    width: 260,
                    height: 200,
                    resizable: .both,
                    initialAlwaysOnTop: false,
                    initialHideOnDeactivate: nil
                ),
                sessions: { [] },
                content: { ctx in
                    AnyView(
                        BernWindowRoot(context: ctx) {
                            Text("Sticky").modifier(BernWindowDragArea())
                        }
                        .modifier(BernFloatingPanelBehavior(
                            context: ctx,
                            borderless: true,
                            alwaysOnTop: false,
                            hideOnDeactivate: nil,
                            hasDragArea: true
                        ))
                        .environment(BernEngine.shared)
                    )
                }
            )
        }

        // 1. Open non-activating borderless floating panel: verify NSPanel flags,
        //    becomesKeyOnlyIfNeeded, hide_on_deactivate, drag-area background lock.
        host.open("palette")
        guard let paletteCtrl = host.platform.floatingPanels["palette"],
              let palettePanel = paletteCtrl.panel
        else { preconditionFailure("palette panel should be created") }
        precondition(palettePanel.becomesKeyOnlyIfNeeded == true, "noActivate enables becomesKeyOnlyIfNeeded")
        precondition(palettePanel.canBecomeKey == true && palettePanel.canBecomeMain == false)
        precondition(palettePanel.styleMask.contains(.borderless) && palettePanel.styleMask.contains(.nonactivatingPanel))
        precondition(palettePanel.isFloatingPanel == true)
        precondition(palettePanel.worksWhenModal == true)
        precondition(palettePanel.level == .floating)
        precondition(palettePanel.hidesOnDeactivate == true, "hide_on_deactivate must apply")
        precondition(palettePanel.isMovableByWindowBackground == false, "WindowDragArea disables background move")
        precondition(palettePanel.isExcludedFromWindowsMenu == true)

        // Dynamic update toggles hideOnDeactivate -> false and alwaysOnTop -> false (utility stays .floating).
        paletteCtrl.updateDynamic(
            BernFloatingPanelDynamicConfig(alwaysOnTop: false, hideOnDeactivate: false),
            animateHeight: false
        )
        precondition(palettePanel.hidesOnDeactivate == false, "dynamic hideOnDeactivate update")
        precondition(palettePanel.level == .floating, "utility window keeps .floating when alwaysOnTop=false")

        // 1b. Panel without hide_on_deactivate (nil) must initialize and stay hidesOnDeactivate == false
        //     even when alwaysOnTop == false and across true -> false transitions.
        host.open("sticky")
        guard let stickyCtrl = host.platform.floatingPanels["sticky"],
              let stickyPanel = stickyCtrl.panel
        else { preconditionFailure("sticky panel should be created") }
        precondition(stickyPanel.hidesOnDeactivate == false, "initial alwaysOnTop=false & hideOnDeactivate=nil must not hide on deactivate")
        stickyCtrl.updateDynamic(
            BernFloatingPanelDynamicConfig(alwaysOnTop: true, hideOnDeactivate: nil),
            animateHeight: false
        )
        precondition(stickyPanel.hidesOnDeactivate == false, "alwaysOnTop=true & hideOnDeactivate=nil stays false")
        stickyCtrl.updateDynamic(
            BernFloatingPanelDynamicConfig(alwaysOnTop: false, hideOnDeactivate: nil),
            animateHeight: false
        )
        precondition(stickyPanel.hidesOnDeactivate == false, "alwaysOnTop true->false with hideOnDeactivate=nil stays false")
        stickyCtrl.updateDynamic(
            BernFloatingPanelDynamicConfig(alwaysOnTop: true, hideOnDeactivate: true),
            animateHeight: false
        )
        precondition(stickyPanel.hidesOnDeactivate == true, "explicit hideOnDeactivate=true applies")
        stickyCtrl.updateDynamic(
            BernFloatingPanelDynamicConfig(alwaysOnTop: false, hideOnDeactivate: nil),
            animateHeight: false
        )
        precondition(stickyPanel.hidesOnDeactivate == false, "reverting hideOnDeactivate to nil resets hidesOnDeactivate to false")

        // 2. Verify BernWindowDragAreaView.DragView properties.
        let dragView = BernWindowDragAreaView.DragView()
        precondition(dragView.mouseDownCanMoveWindow == true)
        precondition(dragView.acceptsFirstMouse(for: nil) == true)

        // 3. Verify 6pt borderless 4-edge + 4-corner resize overlay hit testing & frame math.
        let overlay = BernBorderlessResizeOverlayView(frame: NSRect(x: 0, y: 0, width: 300, height: 240))
        overlay.resizeLimits = BernWindowPlatform.ResizeLimits(
            minWidth: 220, minHeight: 180, maxWidth: 520, maxHeight: 600, resizable: .both
        )
        let bounds = overlay.bounds
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 2, y: 120), in: bounds, resizable: .both) == .left)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 298, y: 120), in: bounds, resizable: .both) == .right)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 150, y: 238), in: bounds, resizable: .both) == .top)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 150, y: 2), in: bounds, resizable: .both) == .bottom)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 3, y: 237), in: bounds, resizable: .both) == [.top, .left])
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 297, y: 237), in: bounds, resizable: .both) == [.top, .right])
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 3, y: 3), in: bounds, resizable: .both) == [.bottom, .left])
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 297, y: 3), in: bounds, resizable: .both) == [.bottom, .right])
        // Interior beyond 6pt must pass through completely (nil hitTest).
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 150, y: 120), in: bounds, resizable: .both).isEmpty)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 7, y: 7), in: bounds, resizable: .both).isEmpty)
        precondition(overlay.hitTest(NSPoint(x: 150, y: 120)) == nil, "interior clicks pass through")
        precondition(overlay.hitTest(NSPoint(x: 2, y: 120)) === overlay, "edge clicks captured for resize")
        // Axis constraints: horizontal ignores top/bottom, none ignores everything.
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 150, y: 2), in: bounds, resizable: .horizontal).isEmpty)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 2, y: 120), in: bounds, resizable: .vertical).isEmpty)
        precondition(BernBorderlessResizeOverlayView.hitEdge(at: NSPoint(x: 2, y: 120), in: bounds, resizable: .none).isEmpty)

        // Resize math: left-edge drag past minWidth clamps width and keeps right edge anchored.
        let start = NSRect(x: 200, y: 300, width: 300, height: 240)
        let leftClamped = BernBorderlessResizeOverlayView.resizedFrame(
            startFrame: start,
            startMouse: NSPoint(x: 200, y: 400),
            currentMouse: NSPoint(x: 450, y: 400),
            edge: .left,
            limits: overlay.resizeLimits
        )
        precondition(leftClamped.width == 220 && leftClamped.maxX == start.maxX && leftClamped.height == 240)

        let bottomRight = BernBorderlessResizeOverlayView.resizedFrame(
            startFrame: start,
            startMouse: NSPoint(x: 500, y: 300),
            currentMouse: NSPoint(x: 550, y: 260),
            edge: [.bottom, .right],
            limits: overlay.resizeLimits
        )
        precondition(bottomRight == NSRect(x: 200, y: 260, width: 350, height: 280))

        // 4. Multi-instance keyed open, cascade offset, FFI `bern_window_opened_keyed`, and independent close.
        host.open("inspector", key: "alpha")
        host.open("inspector", key: "beta")
        precondition(bern_test_opened_keyed_count() == 2, "bern_window_opened_keyed called twice")
        precondition(String(cString: bern_test_last_key()) == "beta")
        guard let alphaCtx = host.windowContext("inspector", key: "alpha"),
              let betaCtx = host.windowContext("inspector", key: "beta"),
              let alphaPanel = host.systemWindow("inspector", key: "alpha"),
              let betaPanel = host.systemWindow("inspector", key: "beta")
        else { preconditionFailure("both keyed instances should be open") }
        precondition(alphaCtx.key == "alpha" && betaCtx.key == "beta")
        precondition(alphaPanel !== betaPanel)
        precondition(betaPanel.frame.origin.x == alphaPanel.frame.origin.x + 28, "second instance cascades +28pt X")
        precondition(betaPanel.frame.origin.y == alphaPanel.frame.origin.y - 28, "second instance cascades -28pt Y")

        // Closing "alpha" releases its controller & calls bern_window_closed while keeping "beta" alive.
        host.close("inspector", key: "alpha")
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        precondition(host.windowContext("inspector", key: "alpha") == nil, "alpha detached")
        precondition(host.platform.floatingPanels[BernHost.instanceSlot("inspector", key: "alpha")] == nil, "alpha controller released")
        precondition(host.windowContext("inspector", key: "beta") === betaCtx, "beta stays open")
        precondition(bern_test_closed_count() >= 1)

        // 5. SessionCommand WindowOpen (8) & WindowClose (9) with optional key bytes.
        var openCmd = BernWriter()
        openCmd.u32(8)
        openCmd.text("inspector")
        openCmd.u8(1)
        openCmd.text("gamma")
        host.receiveSessionRequest(42, openCmd.bytes)
        precondition(host.windowContext("inspector", key: "gamma") != nil, "session command opened keyed window")
        precondition(bern_test_opened_keyed_count() == 3)

        var closeCmd = BernWriter()
        closeCmd.u32(9)
        closeCmd.text("inspector")
        closeCmd.u8(1)
        closeCmd.text("gamma")
        host.receiveSessionRequest(43, closeCmd.bytes)
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        precondition(host.windowContext("inspector", key: "gamma") == nil, "session command closed keyed window")

        // Cleanup remaining panels.
        host.close("inspector", key: "beta")
        host.close("palette")
        host.close("sticky")
        RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        precondition(host.platform.floatingPanels.isEmpty, "all floating panels released on close")
        print("panel runtime ok")
    }
}
"#,
    )
    .unwrap();

    let stub_obj = dir.join("bern_stub.o");
    let cc = Command::new("xcrun")
        .args(["clang", "-c"])
        .arg("-I")
        .arg(&templates)
        .arg(&c_stub)
        .arg("-o")
        .arg(&stub_obj)
        .output()
        .unwrap();
    assert!(
        cc.status.success(),
        "clang failed:\n{}",
        String::from_utf8_lossy(&cc.stderr)
    );

    let arch = if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    };
    let sdk_path = String::from_utf8_lossy(
        &Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .unwrap()
            .stdout,
    )
    .trim()
    .to_string();

    let runtime_src = std::fs::read_to_string(templates.join("BernRuntime.swift"))
        .unwrap()
        .replace("[/*bern:file-extensions*/]", "[:]");
    let runtime_copy = dir.join("BernRuntime.swift");
    std::fs::write(&runtime_copy, runtime_src).unwrap();

    let binary = dir.join("panel-runtime-test");
    let compiled = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-sdk",
            &sdk_path,
            "-target",
            &format!("{arch}-apple-macos{MINIMUM_MACOS}"),
            "-module-cache-path",
        ])
        .arg(support::cache::module_cache(&workspace()))
        .arg("-import-objc-header")
        .arg(&bridging)
        .arg(&runtime_copy)
        .arg(templates.join("BernMedia.swift"))
        .arg(templates.join("BernStyle.swift"))
        .arg(templates.join("BernAppKit.swift"))
        .arg(&swift_main)
        .arg(&stub_obj)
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
        "panel runtime test failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn snap_to_edges_wires_both_floating_panel_and_standard_window_behavior() {
    let mut app = sample_app();
    let mut floating_panel = app.windows.windows[1].clone();
    floating_panel.id = "floating_panel".into();
    floating_panel.no_activate = true;
    floating_panel.snap_to_edges = Some(engine_bool(0));
    app.windows.windows.push(floating_panel);

    let mut plain_borderless = app.windows.windows[1].clone();
    plain_borderless.id = "plain_borderless".into();
    plain_borderless.no_activate = false;
    plain_borderless.multi = false;
    plain_borderless.snap_to_edges = Some(Expr {
        kind: ExprKind::Literal {
            value: Value::Bool(true),
        },
        ty: Type::Bool,
    });
    app.windows.windows.push(plain_borderless);

    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-snap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let target_config = TargetConfig {
        name: "macos".into(),
        ui: Some("swiftui".into()),
        platform: "macos".into(),
        ..TargetConfig::default()
    };
    let context = BuildContext {
        project_dir: root.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.clone(),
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
    let files = SwiftUiMacos.generate(&app, &context).unwrap();
    let combined: String = files
        .iter()
        .filter(|f| f.path.extension().and_then(|e| e.to_str()) == Some("swift"))
        .filter_map(|f| std::str::from_utf8(&f.contents).ok())
        .collect();
    assert!(
        combined.contains("BernFloatingPanelBehavior(")
            && combined.contains("snapToEdges: bernEngine.pinned"),
        "Floating panel behavior must forward reactive snapToEdges"
    );
    assert!(
        combined.contains("BernWindowBehavior(") && combined.contains("snapToEdges: true"),
        "Standard borderless BernWindowBehavior must forward snapToEdges"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let appkit = include_str!("../templates/BernAppKit.swift");
    let style = include_str!("../templates/BernStyle.swift");
    assert!(
        !appkit.contains("guard isFloatingPanel, !styleMask.contains(.titled)"),
        "BernAppKit must not restrict snap_to_edges to isFloatingPanel"
    );
    for expected in [
        "var snapToEdgesEnabled = false",
        "var isManualDragging = false",
        "private var isSnappingToEdges = false",
        "private var snapSettleAttempts = 0",
        "func canSnapWindow(_ window: NSWindow) -> Bool",
        "func applyEdgeSnapNow(_ window: NSWindow, kindID: String? = nil)",
        "private func scheduleSnapSettleCheck(for window: NSWindow, kindID: String)",
        "func noteWindowMovedForSnap(_ window: NSWindow, kindID: String)",
        "static func finishEdgeSnap(for window: NSWindow)",
        "context.platform.cancelPendingEdgeSnap()",
        "private var didDrag = false",
        "override func viewDidMoveToWindow()",
        ".onChange(of: snapToEdges)",
        "context.platform.snapToEdgesEnabled = wantSnap",
        "context.platform.snapToEdgesEnabled = effectiveSnap",
        "guard !NSEvent.modifierFlags.contains(.option) else { return nil }",
    ] {
        assert!(
            appkit.contains(expected),
            "BernAppKit.swift missing `{expected}`"
        );
    }
    assert!(
        style.contains("BernWindowPlatform.finishEdgeSnap(for: target)"),
        "BernStyle.swift Button(window_drag:) must trigger finishEdgeSnap after performDrag"
    );
}
