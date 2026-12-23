//! Multi-file `NativeView` support (build + Visual Studio eject) and
//! `cursor_hidden` code generation + C++ template verification.

use bern_backend_winui3::WinUi3Windows;
use bern_ir::native::{NativeCompanionFile, NativeFileDef};
use bern_ir::{Element, Expr, ExprKind, Node, Prop, SourceLocation};
use bern_protocol::{LocalizedText, Type, Value};
use bern_target_api::eject::{EjectEngine, EjectOptions};
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn write_multifile_winui_project(dir: &Path) {
    let protocol = r#"
#[bern::protocol(namespace = "surface_win", version = 1)]
pub mod surface_win {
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
use surface_win_protocol::surface_win;

#[component]
pub fn app(app: surface_win::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Surface" }, initial: open) {
                Column(gap: 8) {
                    Svg(source: "mark.svg", width: 16, height: 16, label: tr! { "en" => "Mark" })
                    Svg(source: "pulse.svg", width: 16, height: 16, label: tr! { "en" => "Pulse" })
                    Stack(cursor_hidden: app.hide_cursor) {
                        NativeView(
                            id: canvas,
                            label: tr! { "en" => "Canvas" },
                            winui3: "canvas.winui3.cpp",
                        ) {
                            NativeAction(id: tap, label: tr! { "en" => "Tap" }) => app.ping()
                        }
                    }
                    Stack {
                        NativeView(
                            id: badge,
                            label: tr! { "en" => "Badge" },
                            winui3: "badge.cpp",
                        ) {
                            NativeAction(id: pulse, label: tr! { "en" => "Pulse" }) => app.ping()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let canvas_entry = r#"
#include "canvas.winui3/helper.h"
#include "canvas.winui3/sub/math.inl"
inline xaml::UIElement build(Props const&, Actions const&, Theme const& theme) {
    auto grid = controls::Grid();
    grid.Background(media::SolidColorBrush(helper_color(theme)));
    return grid;
}
"#;
    let canvas_helper = r#"
#pragma once
inline winrt::Windows::UI::Color helper_color(Theme const& theme) {
    return theme.surface();
}
"#;
    let canvas_math = r#"
inline double canvas_scale() { return 1.0; }
"#;
    let badge_entry = r#"
inline xaml::UIElement build(Props const&, Actions const&, Theme const& theme) {
    auto grid = controls::Grid();
    grid.Background(media::SolidColorBrush(theme.accent()));
    return grid;
}
"#;

    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("surface-win-protocol", protocol),
        ("surface-win-ui", ui),
        ("surface-win-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    let ui_src = dir.join("surface-win-ui/src");
    std::fs::create_dir_all(ui_src.join("canvas.winui3/sub")).unwrap();
    std::fs::write(ui_src.join("canvas.winui3.cpp"), canvas_entry).unwrap();
    std::fs::write(ui_src.join("canvas.winui3/helper.h"), canvas_helper).unwrap();
    std::fs::write(ui_src.join("canvas.winui3/sub/math.inl"), canvas_math).unwrap();
    std::fs::write(ui_src.join("badge.cpp"), badge_entry).unwrap();
    std::fs::write(
        dir.join("mark.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><rect width="4" height="4"/></svg>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("pulse.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 4"><circle cx="2" cy="2" r="1"><animate attributeName="r" values="1;2;1" dur="1s"/></circle></svg>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"[app]
id = "surface_win"
bundle_id = "dev.bern.surfacewin"
version = "0.1.0"
name = { "en" = "Surface Win" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "surface-win-protocol"
source = "surface-win-protocol/src/lib.rs"
[engine]
package = "surface-win-core"
type = "surface_win_core::Engine"
[ui]
package = "surface-win-ui"
sources = ["surface-win-ui/src/lib.rs"]
root = "app"
[resources]
paths = ["mark.svg", "pulse.svg"]
[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
}

#[test]
fn winui3_multifile_native_view_build_and_eject() {
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-multifile-src");
    let out_build = root.join("target/bern-test/winui3-multifile-build");
    let out_eject = root.join("target/bern-test/winui3-multifile-eject");
    write_multifile_winui_project(&dir);

    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = &compiled.app;
    let target: TargetConfig = config.targets[0].clone();

    let problems = WinUi3Windows.check(app, &target);
    assert!(problems.is_empty(), "unexpected diagnostics: {problems:?}");

    let ctx = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_build.clone(),
        target: target.clone(),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };

    // Regular build: includes absolute disk path so MSVC resolves relative `#include`.
    let built = WinUi3Windows.generate(app, &ctx).unwrap();
    let app_ui = String::from_utf8(
        built
            .iter()
            .find(|f| f.path == Path::new("app/app_ui.inl"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(app_ui.contains("canvas.winui3.cpp\""), "{app_ui}");
    assert!(app_ui.contains("badge.cpp\""), "{app_ui}");
    assert!(
        app_ui.contains(".cursorHidden = [](Ctx const& c) { return c.Engine(0); }"),
        "expected reactive `.cursorHidden` in DecorateProps:\n{app_ui}"
    );
    assert_eq!(
        app_ui.matches(".cursorHidden =").count(),
        1,
        "only the Stack declaring `cursor_hidden` should emit `.cursorHidden`"
    );

    // Eject: single-file stays `src/native/<symbol>.inl`, multi-file uses
    // `src/native/<symbol>/<entry_filename>` + companions under `src/native/<symbol>/<rel_path>`.
    let eject_ctx = BuildContext {
        output_dir: out_eject.clone(),
        ..ctx
    };
    let ejected = WinUi3Windows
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

    // Ejection has no previous build output. Copy declared sources and
    // emit each derived picture/scene once, just like a regular build.
    for name in [
        "mark.svg",
        "pulse.svg",
        "__bern_static_svg/mark.svg.png",
        "__bern_anim_svg/pulse.svg.bsvg",
    ] {
        let expected = if name.starts_with("__bern_") {
            built
                .iter()
                .find(|f| f.path == Path::new(name))
                .unwrap()
                .contents
                .clone()
        } else {
            std::fs::read(dir.join(name)).unwrap()
        };
        let resource = Path::new("resources/assets").join(name);
        let mut matches = ejected.files.iter().filter(|f| f.path == resource);
        assert_eq!(matches.next().unwrap().contents, expected, "{name}");
        assert!(matches.next().is_none(), "duplicate {name}");
    }

    assert!(
        paths.iter().any(|p| p == "src/native/main_badge.inl"),
        "single-file native view must keep `src/native/<symbol>.inl`: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "src/native/main_canvas/canvas.winui3.cpp"),
        "multi-file entry expected: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "src/native/main_canvas/canvas.winui3/helper.h"),
        "companion header expected: {paths:?}"
    );
    assert!(
        paths
            .iter()
            .any(|p| p == "src/native/main_canvas/canvas.winui3/sub/math.inl"),
        "nested companion expected: {paths:?}"
    );

    let native_views_inl = String::from_utf8(
        ejected
            .files
            .iter()
            .find(|f| f.path == Path::new("src/ui/native_views.inl"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(native_views_inl.contains("#include \"../native/main_badge.inl\""));
    assert!(native_views_inl.contains("#include \"../native/main_canvas/canvas.winui3.cpp\""));
    assert!(
        !native_views_inl.contains(&dir.display().to_string()),
        "ejected native_views.inl must not leak external paths"
    );

    let vcxproj = String::from_utf8(
        ejected
            .files
            .iter()
            .find(|f| f.path.extension().and_then(|e| e.to_str()) == Some("vcxproj"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(vcxproj.contains(r#"<ClInclude Include="src\native\main_badge.inl" />"#));
    assert!(
        vcxproj.contains(r#"<ClInclude Include="src\native\main_canvas\canvas.winui3.cpp" />"#)
    );
    assert!(
        vcxproj
            .contains(r#"<ClInclude Include="src\native\main_canvas\canvas.winui3\helper.h" />"#)
    );
    assert!(
        vcxproj.contains(
            r#"<ClInclude Include="src\native\main_canvas\canvas.winui3\sub\math.inl" />"#
        )
    );
    assert!(
        !vcxproj.contains(r#"<ClCompile Include="src\native\main_canvas\canvas.winui3.cpp""#),
        "native entry/companions are #included inside namespace and must not be ClCompile"
    );

    let filters = String::from_utf8(
        ejected
            .files
            .iter()
            .find(|f| f.path.to_string_lossy().ends_with(".vcxproj.filters"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(filters.contains("src\\native\\main_canvas\\canvas.winui3\\helper.h"));
    assert!(filters.contains("<Filter>Native</Filter>"));
}

#[test]
fn winui3_diskless_multifile_native_view_writes_companions_for_build() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/hello/Bern.toml")).unwrap();
    let mut app = bern_compiler::compile(&config).unwrap().app;

    let mut native_props = std::collections::BTreeMap::new();
    native_props.insert(
        "label".into(),
        Prop::Text {
            text: bern_ir::Text::Localized {
                text: LocalizedText::new([("en", "Canvas")]),
                args: Vec::new(),
            },
        },
    );
    native_props.insert(
        "winui3".into(),
        Prop::NativeFile {
            path: "virtual/canvas.winui3.cpp".into(),
        },
    );
    app.windows.windows[0].content = Node::Element(Element {
        kind: "NativeView".into(),
        id: Some("canvas".into()),
        path: "0".into(),
        props: native_props,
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
    app.native_files.push(NativeFileDef {
        path: "virtual/canvas.winui3.cpp".into(),
        backend: "winui3".into(),
        source: "#include \"canvas.winui3/helper.h\"\ninline xaml::UIElement build(Props const&, Actions const&, Theme const&) { return controls::Grid(); }\n".into(),
        companions: vec![NativeCompanionFile {
            path: "virtual/canvas.winui3/helper.h".into(),
            rel_path: "canvas.winui3/helper.h".into(),
            source: "#pragma once\ninline int helper_val() { return 1; }\n".into(),
        }],
    });

    let output = root.join("target/bern-test/winui3-diskless-multifile");
    let target = config
        .targets
        .iter()
        .find(|t| t.platform == "windows")
        .cloned()
        .unwrap_or_else(|| config.targets[0].clone());
    let ctx = BuildContext {
        project_dir: output.join("nonexistent-project"),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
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

    let files = WinUi3Windows.generate(&app, &ctx).unwrap();
    let app_ui = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/app_ui.inl"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        app_ui.contains("#include \"native/main_canvas/canvas.winui3.cpp\""),
        "diskless multi-file native view should include generated relative file:\n{app_ui}"
    );
    assert!(
        files
            .iter()
            .any(|f| f.path == Path::new("app/native/main_canvas/canvas.winui3.cpp"))
    );
    assert!(
        files
            .iter()
            .any(|f| f.path == Path::new("app/native/main_canvas/canvas.winui3/helper.h"))
    );
}

#[test]
fn winui3_cursor_hidden_templates_and_codegen() {
    let base_h = include_str!("../templates/cpp/bern_base.h");
    let motion_inl = include_str!("../templates/cpp/bern_ui_motion.inl");

    assert!(base_h.contains("inline HCURSOR BernHiddenCursorHandle()"));
    assert!(base_h.contains("::CreateCursor("));
    assert!(
        base_h.contains("::GetSystemMetrics(SM_CXCURSOR)"),
        "BernHiddenCursorHandle must query system cursor metrics instead of passing 1x1"
    );
    assert!(
        !base_h.contains("0, 0, 1, 1,"),
        "BernHiddenCursorHandle must not pass invalid 1x1 dimensions to CreateCursor"
    );
    assert!(base_h.contains("inline void BernApplyNativeHiddenCursor()"));
    assert!(base_h.contains("inline uint64_t BernRegisterHiddenCursorProbe("));
    assert!(base_h.contains("inline void BernUnregisterHiddenCursorProbe("));
    assert!(base_h.contains("WH_CALLWNDPROCRET"));
    assert!(base_h.contains("WM_SETCURSOR"));
    assert!(base_h.contains("HTCLIENT"));
    assert!(
        !base_h.contains("ShowCursor("),
        "BernHiddenCursorHandle must never use global ShowCursor"
    );

    assert!(
        motion_inl.contains(
            "inline winrt::Microsoft::UI::Input::InputCursor BernCreateHiddenInputCursor()"
        )
    );
    assert!(motion_inl.contains("IInputCursorStaticsInterop"));
    assert!(motion_inl.contains("CreateFromHCursor("));
    assert!(motion_inl.contains("prot.ProtectedCursor(hook->hiddenCursor)"));
    assert!(
        !motion_inl.contains("prot.ProtectedCursor(nullptr)"),
        "ApplyHiddenCursor must assign a transparent InputCursor instead of nullptr (which inherits IDC_ARROW)"
    );
    assert!(motion_inl.contains("inline void ApplyHiddenCursor("));
    assert!(motion_inl.contains("HWND rootHwnd = nullptr"));
    assert!(motion_inl.contains("BernRegisterHiddenCursorProbe(rootHwnd,"));
    assert!(motion_inl.contains("Get cursorHidden;"));
    assert!(motion_inl.contains("if (props.cursorHidden)"));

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
    let target = config
        .targets
        .iter()
        .find(|t| t.platform == "windows")
        .cloned()
        .unwrap_or_else(|| config.targets[0].clone());
    let problems = WinUi3Windows.check(&app, &target);
    assert!(
        !problems.iter().any(|d| d.message.contains("cursor_hidden")),
        "unexpected cursor_hidden warning: {problems:?}"
    );
    let code = bern_backend_winui3::Generator::new(&app).interface();
    assert!(
        code.contains(".cursorHidden = [](Ctx const& c) { return Value::Bool(true); }"),
        "expected literal cursorHidden getter:\n{code}"
    );
}
