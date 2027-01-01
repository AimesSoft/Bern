//! Code-generation and target contract tests for `qt + linux`.

use bern_backend_qt::{Generator, QtLinux, product_name};
use bern_ir::{Application, Node, Prop};
use bern_target_api::{
    BuildContext, BuildStep, EjectEngine, EjectOptions, Framework, Registry, Target, TargetConfig,
};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile_example(name: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config =
        bern_compiler::config::load(&root.join("examples").join(name).join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{name}:\n{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    (config, compiled)
}

fn qt_target(channels: Vec<String>) -> TargetConfig {
    TargetConfig {
        name: "linux-qt".into(),
        platform: "linux".into(),
        ui: Some("qt".into()),
        channels,
        ..TargetConfig::default()
    }
}

fn build_context(
    config: &bern_compiler::Config,
    compiled: &bern_compiler::Compiled,
    target: TargetConfig,
    output_dir: PathBuf,
) -> BuildContext {
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir,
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

fn find_text<'a>(files: &'a [bern_target_api::GeneratedFile], path: &str) -> &'a str {
    let file = files
        .iter()
        .find(|f| f.path == Path::new(path))
        .unwrap_or_else(|| panic!("missing generated file `{path}`"));
    std::str::from_utf8(&file.contents).unwrap()
}

#[test]
fn qt_resolves_for_explicit_qt_ui_on_linux() {
    let mut registry = Registry::new();
    registry.register(Box::new(QtLinux));
    let config = qt_target(vec![]);
    let resolved = registry.resolve(&config).unwrap();
    assert_eq!(resolved.descriptor().id, "qt-linux");
    assert_eq!(resolved.descriptor().ui, "qt");
    assert_eq!(resolved.descriptor().platforms, &["linux"]);
    assert!(resolved.supports_prebuilt_eject());
}

#[test]
fn languages_without_runtime_texts_are_rejected() {
    let (_, compiled) = compile_example("showcase");
    let mut app: Application = compiled.app;
    app.languages.supported.push("qaa".into());
    let problems = QtLinux.check(&app, &qt_target(vec![]));
    assert!(
        problems
            .iter()
            .any(|problem| problem.message.contains("no `qaa` translation")),
        "{problems:?}"
    );
}

#[test]
fn hello_generates_a_qt_application() {
    let root = workspace();
    let (config, compiled) = compile_example("hello");
    let target = qt_target(vec!["ipc".into()]);
    let problems = QtLinux.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(product_name(&compiled.app), "Hello");

    let output = root.join("target/bern-test/qt-hello");
    let context = build_context(&config, &compiled, target, output.clone());
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let id_h = find_text(&files, "app/app_id.h");
    assert!(id_h.contains("#define BERN_BUNDLE_ID"), "{id_h}");
    assert!(id_h.contains("#define BERN_APP_ID \"hello\""), "{id_h}");
    assert!(id_h.contains("#define BERN_HAS_WEBENGINE 0"), "{id_h}");

    let catalog = find_text(&files, "app/app_catalog.cpp");
    assert!(catalog.contains("Catalog BernCatalog()"), "{catalog}");
    assert!(
        catalog.contains("char const* IconThemeName(std::string_view name)"),
        "{catalog}"
    );
    assert!(
        catalog.contains("char const* IconPath(std::string_view name)"),
        "{catalog}"
    );
    assert!(
        catalog.contains("std::pair<char const*, char const*> const kStrings0[]"),
        "{catalog}"
    );
    assert!(!catalog.contains("winrt::"), "{catalog}");
    assert!(!catalog.contains("wchar_t"), "{catalog}");

    let ui_cpp = find_text(&files, "app/app_ui.cpp");
    assert!(ui_cpp.contains("#include \"bern_qt.h\""), "{ui_cpp}");
    assert!(ui_cpp.contains("namespace bern::qt {"), "{ui_cpp}");
    assert!(ui_cpp.contains("#include \"app_ui.inl\""), "{ui_cpp}");

    let ui_inl = find_text(&files, "app/app_ui.inl");
    assert!(!ui_inl.contains("unsupported"), "{ui_inl}");
    assert!(!ui_inl.contains("winrt::"), "{ui_inl}");

    let cmake = find_text(&files, "app/CMakeLists.txt");
    assert!(
        cmake.contains("find_package(Qt6 REQUIRED COMPONENTS"),
        "{cmake}"
    );
    assert!(cmake.contains("qml/bern_qml.qrc"), "{cmake}");

    let build_sh = find_text(&files, "app/build.sh");
    assert!(
        build_sh.contains("--print=native-static-libs"),
        "{build_sh}"
    );
    assert!(build_sh.contains("BERN_BUILD_JOBS:-2"), "{build_sh}");

    let glue_toml = find_text(&files, "glue/Cargo.toml");
    assert!(
        glue_toml.contains("crate-type = [\"staticlib\"]"),
        "{glue_toml}"
    );
    assert!(glue_toml.contains("name = \"bern_app\""), "{glue_toml}");

    let manifest = find_text(&files, "build.json");
    assert!(manifest.contains(r#""target": "qt-linux""#), "{manifest}");
    assert!(manifest.contains(r#""ui": "qt""#), "{manifest}");

    let plan = QtLinux.plan(&compiled.app, &context).unwrap();
    assert!(matches!(&plan.steps[0], BuildStep::Run { program, .. } if program == "cargo"));
    assert!(
        plan.steps
            .iter()
            .any(|step| matches!(step, BuildStep::Run { program, .. } if program == "bash"))
    );
    assert_eq!(
        plan.products,
        [
            output.join("Hello/hello"),
            output.join("bin/hello"),
            output.join("skills/hello/SKILL.md"),
        ]
    );
}

#[test]
fn showcase_generates_a_qt_application() {
    let root = workspace();
    let (config, compiled) = compile_example("showcase");
    let target = qt_target(vec!["ipc".into()]);
    let problems = QtLinux.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(product_name(&compiled.app), "Showcase");

    let output = root.join("target/bern-test/qt-showcase");
    let context = build_context(&config, &compiled, target, output);
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let manifest = find_text(&files, "build.json");
    for expected in [
        r#""ui": "qt""#,
        r#""backend": "qt-multimedia""#,
        r#""presenter": "qtquick-video""#,
        r#""media/tides.mp4""#,
    ] {
        assert!(manifest.contains(expected), "{manifest}");
    }

    let desktop = find_text(&files, "Showcase/dev.bern.showcase.desktop");
    assert!(desktop.contains("Name[zh_CN]=Bern 控件展示"), "{desktop}");

    // Both the initial quit request and a second one while confirmation
    // is pending must use the QWindow API exposed by QQuickWindow.
    let windows = find_text(&files, "app/runtime/bern_qt_windows.cpp");
    for entry in ["void ContinueQuit() {", "void RequestQuit() {"] {
        let (_, body) = windows.split_once(entry).unwrap();
        let (body, _) = body.split_once("\n}\n").unwrap();
        assert!(body.contains("->requestActivate();"), "{entry}");
        assert!(!body.contains("->activateWindow("), "{entry}");
    }

    let ui = find_text(&files, "app/app_ui.inl");
    assert!(!ui.contains("/* unsupported"), "{ui}");
    assert!(!ui.contains("winrt::"), "{ui}");
    for expected in [
        "B::SplitView(p, c,",
        "B::Navigation(p, c, \"library\"",
        "B::Query(p, c, {.id = \"library_results\"",
        "B::SkeletonHost(p, c,",
        "B::Skeleton(p, c,",
        "B::Adaptive(p, c, \"clip_choice\"",
        "B::Tabs(p, c, {.id = \"tabs\"",
        "B::Video(p, c, {.id = \"preview\", .player = \"preview\"",
        "static CloseCheck close_settings(Ctx const& c)",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
}

#[test]
fn gallery_planner_catalog_svg_animation_and_native_controls_generate_for_qt() {
    let root = workspace();
    for name in [
        "gallery",
        "planner",
        "catalog",
        "svg-animation",
        "native-controls",
    ] {
        let (config, compiled) = compile_example(name);
        let target = qt_target(vec![]);
        let problems = QtLinux.check(&compiled.app, &target);
        assert!(
            problems.iter().all(|p| !p.is_error()),
            "{name} check errors: {problems:?}"
        );

        let context = build_context(
            &config,
            &compiled,
            target,
            root.join(format!("target/bern-test/qt-{name}")),
        );
        let files = QtLinux.generate(&compiled.app, &context).unwrap();
        let ui = find_text(&files, "app/app_ui.inl");
        let catalog = find_text(&files, "app/app_catalog.cpp");
        assert!(
            !ui.contains("/* unsupported"),
            "{name}: unsupported element in app_ui.inl"
        );
        assert!(!ui.contains("winrt::"), "{name}: winrt leak in app_ui.inl");
        assert!(
            !catalog.contains("winrt::"),
            "{name}: winrt leak in app_catalog.cpp"
        );
    }

    let (_, gallery) = compile_example("gallery");
    let ui = Generator::new(&gallery.app).interface();
    for expected in [
        "B::StyleDef const S_buttonCard",
        "B::ContentButton(p, c, {.id = \"open_swatch\"",
        "B::Inspector(p, c,",
        "B::PopoverButton(p, c,",
        "B::SplitButton(p, c,",
        "B::Drop(p, c,",
        "B::Pinch(p, c,",
        "B::Swipe(p, c,",
        "B::Toast(p, c,",
        "B::Table(p, c,",
    ] {
        assert!(ui.contains(expected), "gallery missing `{expected}`");
    }

    let (_, svg_demo) = compile_example("svg-animation");
    let svg_ui = Generator::new(&svg_demo.app).interface();
    assert!(svg_ui.contains("B::Svg(p, c,"), "{svg_ui}");
}

fn walk_mut(node: &mut Node, f: &mut impl FnMut(&mut Node)) {
    f(node);
    match node {
        Node::Element(el) => {
            for child in &mut el.children {
                walk_mut(child, f);
            }
            if let Some(skel) = &mut el.skeleton {
                for child in skel {
                    walk_mut(child, f);
                }
            }
        }
        Node::If(branch) => {
            for (_, body) in &mut branch.branches {
                for child in body {
                    walk_mut(child, f);
                }
            }
            for child in &mut branch.otherwise {
                walk_mut(child, f);
            }
        }
        Node::IfLet(branch) => {
            for child in &mut branch.then {
                walk_mut(child, f);
            }
            for child in &mut branch.otherwise {
                walk_mut(child, f);
            }
        }
        Node::Match(branch) => {
            for arm in &mut branch.arms {
                for child in &mut arm.body {
                    walk_mut(child, f);
                }
            }
        }
        Node::Component(_) => {}
    }
}

#[test]
fn native_view_supports_qt_cpp_and_qt_qml_dual_suffixes() {
    let root = workspace();
    let (config, mut compiled) = compile_example("native-controls");

    // Wire the first NativeView to a `.qt.cpp` file and the second to a `.qt.qml` file.
    let mut index = 0usize;
    let mut attach = |node: &mut Node| {
        if let Node::Element(el) = node
            && el.kind == "NativeView"
        {
            if index == 0 {
                el.props.insert(
                    "qt".into(),
                    Prop::NativeFile {
                        path: "native-controls-ui/src/first.qt.cpp".into(),
                    },
                );
            } else {
                el.props.insert(
                    "qt".into(),
                    Prop::NativeFile {
                        path: "native-controls-ui/src/second.qt.qml".into(),
                    },
                );
            }
            index += 1;
        }
    };
    for component in &mut compiled.app.components {
        walk_mut(&mut component.body, &mut attach);
    }
    for window in &mut compiled.app.windows.windows {
        walk_mut(&mut window.content, &mut attach);
    }
    assert!(
        index >= 2,
        "expected at least two NativeViews in native-controls"
    );

    compiled
        .app
        .native_files
        .push(bern_ir::native::NativeFileDef {
            path: "native-controls-ui/src/first.qt.cpp".into(),
            backend: "qt".into(),
            source:
                "QQuickItem* build(Props const&, Actions const&, Theme const&) { return nullptr; }"
                    .into(),
            companions: Vec::new(),
        });
    compiled
        .app
        .native_files
        .push(bern_ir::native::NativeFileDef {
            path: "native-controls-ui/src/second.qt.qml".into(),
            backend: "qt".into(),
            source: "import QtQuick\nItem {}".into(),
            companions: Vec::new(),
        });

    let target = qt_target(vec![]);
    let context = build_context(
        &config,
        &compiled,
        target,
        root.join("target/bern-test/qt-native-dual"),
    );
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let ui = find_text(&files, "app/app_ui.inl");
    assert!(ui.contains("namespace native_"), "{ui}");
    assert!(ui.contains("QColor accent() const"), "{ui}");
    assert!(ui.contains("QQuickItem* _el = native_"), "{ui}");
    assert!(ui.contains("B::MountNativeView(p, c, _el,"), "{ui}");
    assert!(ui.contains("B::QmlNativeHost _host;"), "{ui}");
    assert!(ui.contains("QStringLiteral(\"qrc:/bern/native/"), "{ui}");
    assert!(
        ui.contains("B::MountQmlNativeView(p, c, std::move(_host));"),
        "{ui}"
    );
    assert!(ui.contains("Controls::Register(c,"), "{ui}");
    assert!(!ui.contains("winrt::"), "{ui}");

    let qrc = find_text(&files, "app/app_native.qrc");
    assert!(qrc.contains("<qresource prefix=\"/bern\">"), "{qrc}");
    assert!(qrc.contains(".qml</file>"), "{qrc}");

    let cmake = find_text(&files, "app/CMakeLists.txt");
    assert!(cmake.contains("app_native.qrc"), "{cmake}");
}

#[test]
fn eject_supports_source_and_prebuilt_cmake_projects() {
    let root = workspace();
    let (config, compiled) = compile_example("hello");
    let target = qt_target(vec!["ipc".into()]);

    for engine in [EjectEngine::Source, EjectEngine::Prebuilt] {
        let context = build_context(
            &config,
            &compiled,
            target.clone(),
            root.join(format!("target/bern-test/qt-eject-{engine:?}")),
        );
        let options = EjectOptions {
            engine,
            with_cli: true,
            release: false,
            staging_dir: root.join("target/bern-test/qt-eject-staging"),
        };
        let ejected = QtLinux.eject(&compiled.app, &context, &options).unwrap();
        let cmake = find_text(&ejected.files, "CMakeLists.txt");
        assert!(cmake.contains("src/catalog/app_catalog.cpp"), "{cmake}");
        assert!(cmake.contains("src/ui/app_ui.cpp"), "{cmake}");
        assert!(cmake.contains("qml/bern_qml.qrc"), "{cmake}");
        assert!(find_text(&ejected.files, "README.md").contains("Qt 6"));

        match engine {
            EjectEngine::Source => {
                let build_rust = find_text(&ejected.files, "scripts/build-rust.sh");
                assert!(build_rust.contains("cargo rustc"), "{build_rust}");
                assert!(
                    build_rust.contains("--print=native-static-libs="),
                    "{build_rust}"
                );
                assert_eq!(
                    ejected.rust_manifests,
                    vec![PathBuf::from("rust/glue/Cargo.toml")]
                );
                assert!(ejected.prebuilt_steps.is_empty());
            }
            EjectEngine::Prebuilt => {
                assert!(!ejected.prebuilt_steps.is_empty());
                assert!(ejected.rust_manifests.is_empty());
            }
        }
    }
}

#[test]
fn style_effects_qt_cannot_show_fail_the_check() {
    let (_, mut compiled) = compile_example("planner");
    let rule = compiled
        .app
        .style
        .rules
        .iter_mut()
        .find(|rule| rule.component == "SidebarItem")
        .expect("planner styles its sidebar items");
    rule.states[0]
        .effects
        .push(bern_ir::style::StyleEffect::Shadow {
            radius: 4.0,
            y: 1.0,
            opacity: 0.2,
        });
    let errors = QtLinux.check(&compiled.app, &qt_target(vec![]));
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("cannot show `shadow` on `SidebarItem`")),
        "{errors:?}"
    );
    for rule in &mut compiled.app.style.rules {
        rule.exempt.push("linux".into());
    }
    let errors = QtLinux.check(&compiled.app, &qt_target(vec![]));
    assert!(
        !errors
            .iter()
            .any(|error| error.message.contains("cannot show")),
        "{errors:?}"
    );
}

#[test]
fn native_view_companions_and_cursor_hidden_generate_for_qt() {
    let root = workspace();
    let (config, mut compiled) = compile_example("native-controls");

    let mut index = 0usize;
    let mut attach = |node: &mut Node| {
        if let Node::Element(el) = node
            && el.kind == "NativeView"
        {
            if index == 0 {
                el.props.insert(
                    "qt".into(),
                    Prop::NativeFile {
                        path: "native-controls-ui/src/first.qt.cpp".into(),
                    },
                );
                el.props.insert(
                    "cursor_hidden".into(),
                    Prop::Expr {
                        expr: bern_ir::Expr {
                            kind: bern_ir::ExprKind::Literal {
                                value: bern_protocol::Value::Bool(true),
                            },
                            ty: bern_protocol::Type::Bool,
                        },
                    },
                );
            } else {
                el.props.insert(
                    "qt".into(),
                    Prop::NativeFile {
                        path: "native-controls-ui/src/second.qt.qml".into(),
                    },
                );
            }
            index += 1;
        }
    };
    for component in &mut compiled.app.components {
        walk_mut(&mut component.body, &mut attach);
    }
    for window in &mut compiled.app.windows.windows {
        walk_mut(&mut window.content, &mut attach);
    }
    assert!(index >= 2);

    compiled
        .app
        .native_files
        .push(bern_ir::native::NativeFileDef {
            path: "native-controls-ui/src/first.qt.cpp".into(),
            backend: "qt".into(),
            source: "#include \"first.qt/helper.h\"\nQQuickItem* build(Props const&, Actions const&, Theme const&) { return nullptr; }".into(),
            companions: vec![bern_ir::native::NativeCompanionFile {
                path: "native-controls-ui/src/first.qt/helper.h".into(),
                rel_path: "first.qt/helper.h".into(),
                source: "inline int helper_val() { return 42; }".into(),
            }],
        });
    compiled
        .app
        .native_files
        .push(bern_ir::native::NativeFileDef {
            path: "native-controls-ui/src/second.qt.qml".into(),
            backend: "qt".into(),
            source: "import QtQuick\nimport \"second.qt/util.js\" as Util\nItem {}".into(),
            companions: vec![bern_ir::native::NativeCompanionFile {
                path: "native-controls-ui/src/second.qt/util.js".into(),
                rel_path: "second.qt/util.js".into(),
                source: "function factor() { return 2; }".into(),
            }],
        });

    let target = qt_target(vec![]);
    let context = build_context(
        &config,
        &compiled,
        target.clone(),
        root.join("target/bern-test/qt-native-companions"),
    );
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let ui = find_text(&files, "app/app_ui.inl");
    assert!(ui.contains(".cursorHidden ="), "{ui}");
    assert!(ui.contains("first.qt.cpp\""), "{ui}");
    assert!(ui.contains("second.qt.qml\")"), "{ui}");
    assert!(
        files
            .iter()
            .any(|f| f.path.to_string_lossy().ends_with("first.qt/helper.h")),
        "expected C++ companion header to be emitted"
    );
    assert!(
        files
            .iter()
            .any(|f| f.path.to_string_lossy().ends_with("second.qt/util.js")),
        "expected QML companion script to be emitted"
    );
    let qrc = find_text(&files, "app/app_native.qrc");
    assert!(qrc.contains("second.qt.qml</file>"), "{qrc}");
    assert!(qrc.contains("second.qt/util.js</file>"), "{qrc}");

    let options = EjectOptions {
        engine: EjectEngine::Source,
        with_cli: false,
        release: false,
        staging_dir: root.join("target/bern-test/qt-native-companions-eject"),
    };
    let ejected = QtLinux.eject(&compiled.app, &context, &options).unwrap();
    assert!(
        ejected
            .files
            .iter()
            .any(|f| f.path.to_string_lossy().ends_with("first.qt/helper.h")),
        "expected C++ companion in ejected tree"
    );
    assert!(
        ejected
            .files
            .iter()
            .any(|f| f.path.to_string_lossy().ends_with("second.qt/util.js")),
        "expected QML companion in ejected tree"
    );
}

#[test]
fn hover_state_and_button_window_drag_generate_in_qt() {
    let root = workspace();
    let dir = root.join("target/bern-test/qt-hover-state-drag-project");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        (
            "qtstage-protocol",
            r#"
#[bern::protocol(namespace = "qtstage", version = 1)]
pub mod qtstage {
    use bern::prelude::*;
    #[state]
    pub struct State { pub count: i64 }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#,
        ),
        (
            "qtstage-ui",
            r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub zone_hovered: bool,
    pub combo_hovered: bool,
}

#[component]
pub fn app(app: qtstage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "QtHover" }, initial: open) {
                Column {
                    Row {
                        Hover(hovered: draft.zone_hovered)
                        Text(content: tr! { "en" => "Zone" })
                    }
                    Stack {
                        Hover(hovered: draft.combo_hovered, delay: 0.4) => app.ping()
                        Button(id: drag_btn, label: tr! { "en" => "Drag" }, window_drag: !window.fullscreen) {
                            DoubleTap => app.ping()
                        } => app.ping()
                        Button(id: plain_btn, label: tr! { "en" => "Plain" }) => app.ping()
                    }
                }
            }
        }
    }
}
"#,
        ),
        ("qtstage-core", ""),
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
id = "qtstage"
bundle_id = "dev.bern.qtstage"
version = "0.1.0"
name = { "en" = "QtStage" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "qtstage-protocol"
source = "qtstage-protocol/src/lib.rs"

[engine]
package = "qtstage-core"
type = "qtstage_core::Engine"

[ui]
package = "qtstage-ui"
sources = ["qtstage-ui/src/lib.rs"]
root = "app"

[targets.linux]
platform = "linux"
ui = "qt"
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
    let target = qt_target(vec![]);
    let context = build_context(
        &config,
        &compiled,
        target,
        root.join("target/bern-test/qt-hover-state-drag"),
    );
    let files = QtLinux.generate(&compiled.app, &context).unwrap();
    let ui = find_text(&files, "app/app_ui.inl");
    assert!(!ui.contains("unsupported"), "{ui}");
    assert_eq!(ui.matches(".hoverState = ").count(), 2, "{ui}");
    assert!(ui.contains(".hoverDelay = 0.4, .hoverState = "), "{ui}");
    assert_eq!(ui.matches(".windowDrag = ").count(), 1, "{ui}");
    let header = include_str!("../templates/cpp/bern_qt.h");
    assert!(
        header.contains("std::optional<Field> hoverState;"),
        "{header}"
    );
    assert!(header.contains("Get windowDrag;"), "{header}");
    let controls = include_str!("../templates/cpp/bern_qt_controls.cpp");
    assert!(
        controls.contains("c.win->window->startSystemMove();"),
        "{controls}"
    );
    assert!(controls.contains("Qt::WindowFullScreen"), "{controls}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qt_runtime_palette_wires_fusion_style_slider_accent_and_partial_role_fallback() {
    let (_, compiled) = compile_example("hello");
    let ui_without_palette = Generator::new(&compiled.app).ui_unit();
    assert!(
        ui_without_palette.contains("bool HasRuntimeTheme() { return false; }"),
        "{ui_without_palette}"
    );

    let mut with_palette = compiled.app.clone();
    with_palette.windows.palette = Some(bern_ir::Expr {
        kind: bern_ir::ExprKind::Literal {
            value: bern_protocol::Value::Text(
                r##"{"accent":{"light":"#006A60","dark":"#4FDAC8"}}"##.into(),
            ),
        },
        ty: bern_protocol::Type::Text,
    });
    let ui_with_palette = Generator::new(&with_palette).ui_unit();
    assert!(
        ui_with_palette.contains("bool HasRuntimeTheme() { return true; }"),
        "{ui_with_palette}"
    );
    let sharded = Generator::new(&with_palette).ui_sharded();
    let sharded_main = sharded
        .iter()
        .find(|(name, _)| name == "app_ui.cpp")
        .map(|(_, content)| content.as_str())
        .unwrap();
    assert!(
        sharded_main.contains("bool HasRuntimeTheme() { return true; }"),
        "{sharded_main}"
    );

    let main_cpp = include_str!("../templates/cpp/bern_main.cpp");
    assert!(
        main_cpp.contains("if (bern::qt::HasRuntimeTheme())"),
        "{main_cpp}"
    );
    assert!(
        main_cpp.contains("QQuickStyle::setStyle(QStringLiteral(\"Fusion\"))"),
        "{main_cpp}"
    );

    let slider_qml = include_str!("../templates/qml/Bern/BernSlider.qml");
    assert!(
        slider_qml.contains("property bool hasAccentColor: false"),
        "{slider_qml}"
    );
    assert!(
        slider_qml.contains("property color accentColor: \"transparent\""),
        "{slider_qml}"
    );
    assert!(
        slider_qml.contains("palette.highlight = accentColor"),
        "{slider_qml}"
    );

    let core_cpp = include_str!("../templates/cpp/bern_qt_core.cpp");
    assert!(
        core_cpp.contains("bool HasParsedRuntimePalette(Win const* win)"),
        "{core_cpp}"
    );
    assert!(
        core_cpp.contains("bool useSysPalette = qApp && !dynamicDisabled && (sysPalDark == dark);"),
        "{core_cpp}"
    );
    assert!(
        core_cpp.contains(
            "if (useSysPalette && !hasExplicitAccent) return pal.color(QPalette::Highlight);"
        ),
        "{core_cpp}"
    );
    assert!(
        core_cpp.contains(
            "if (useSysPalette && !hasExplicitAccent) return pal.color(QPalette::HighlightedText);"
        ),
        "{core_cpp}"
    );
}

#[test]
fn qt_window_set_dynamic_color_generates_runtime_toggle_without_highlight_leak() {
    let (_, compiled) = compile_example("hello");
    let mut with_dynamic = compiled.app.clone();
    with_dynamic.windows.dynamic_color = Some(bern_ir::Expr {
        kind: bern_ir::ExprKind::Literal {
            value: bern_protocol::Value::Bool(false),
        },
        ty: bern_protocol::Type::Bool,
    });

    let ui_unit = Generator::new(&with_dynamic).ui_unit();
    assert!(
        ui_unit.contains("bool HasRuntimeTheme() { return true; }"),
        "{ui_unit}"
    );
    let ui_inl = Generator::new(&with_dynamic).interface();
    assert!(
        ui_inl.contains(
            "w.dynamicColor = [](Ctx const& c) { return R::Truthy(Value::Bool(false)); };"
        ),
        "{ui_inl}"
    );

    let windows_cpp = include_str!("../templates/cpp/bern_qt_windows.cpp");
    assert!(
        windows_cpp.contains("bool nextActive = d.dynamicColor(rootCtx);"),
        "WindowSet(dynamic_color:) must take direct authority without && catalog.dynamicColor"
    );
    assert!(
        !windows_cpp.contains("app->catalog.dynamicColor && d.dynamicColor(rootCtx)"),
        "must not gate WindowSet(dynamic_color:) behind [theme].dynamic_color"
    );

    let core_cpp = include_str!("../templates/cpp/bern_qt_core.cpp");
    assert!(
        core_cpp.contains("bool HasParsedPaletteRole(Win const* win, bool dark, char const* role)"),
        "Qt core must expose HasParsedPaletteRole for per-role runtime palette checks"
    );
    assert!(
        core_cpp.contains(
            "bool follows_system = !HasParsedPaletteRole(win, dark, \"accent\") && dynamicEnabled;"
        ),
        "ResolveAccent must only suppress system dynamic accent when runtime palette declares \"accent\""
    );
    assert!(
        core_cpp.contains("bool followsSystemAccent = !hasPaletteAccent && dynamicEnabled;"),
        "ResolveRole must follow system accent when partial runtime palette omits \"accent\""
    );
    assert!(
        core_cpp.contains("if (!dynamicDisabled && qApp)"),
        "ResolveAccent must not leak QPalette::Highlight when dynamic_color is explicitly false"
    );
    assert!(
        core_cpp.contains("dynamicDisabled ||"),
        "ResolveRole must mark selection accent explicit when dynamic_color is disabled"
    );
}

#[test]
fn qt_flow_spacer_and_narrow_split_pane_bounds_stay_proportional() {
    let layout_cpp = include_str!("../templates/cpp/bern_qt_layout.cpp");
    assert!(
        layout_cpp.contains("bool spacer = IsSpacerItem(ch);")
            && layout_cpp.contains("double share = spacers > 0"),
        "Qt LayoutFlow must give Spacer zero line-break width and share remaining line width"
    );
    let split_qml = include_str!("../templates/qml/Bern/BernSplitPane.qml");
    assert!(
        split_qml.contains("function _effectiveFirstMin()")
            && split_qml.contains("function _effectiveSecondMin()"),
        "Qt BernSplitPane must scale minimum pane sizes proportionally when total < firstMinSize + secondMinSize"
    );
}

#[test]
fn qt_scroll_view_generates_clip() {
    let dir = std::env::temp_dir().join(format!("bern-qt-scroll-clip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "strip", version = 1)]
pub mod strip {
    use bern::prelude::*;
    #[state]
    pub struct State { pub count: i64 }
    #[commands]
    pub trait Commands { fn ping(&mut self) -> Result<(), CommandError>; }
}
"#;
    let ui = r#"
use bern::prelude::*;
use strip_protocol::strip;

#[bern::session]
pub struct ClipDraft {
    pub clipped: bool,
}

#[component]
pub fn app(app: strip::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Strip" }, initial: open) {
                Column {
                    ScrollView(axis: horizontal) {
                        Row { Text(content: tr! { "en" => "Default" }) }
                    }
                    ScrollView(axis: horizontal, clip: true) {
                        Row { Text(content: tr! { "en" => "Clipped" }) }
                    }
                    ScrollView(axis: horizontal, clip: draft.clipped) {
                        Row { Text(content: tr! { "en" => "Dynamic" }) }
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("strip-protocol", protocol),
        ("strip-ui", ui),
        ("strip-core", ""),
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
        "[app]\nid = \"strip\"\nbundle_id = \"dev.bern.strip\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Strip\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"strip-protocol\"\nsource = \"strip-protocol/src/lib.rs\"\n[engine]\npackage = \"strip-core\"\ntype = \"strip_core::Engine\"\n[ui]\npackage = \"strip-ui\"\nsources = [\"strip-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\nui = \"qt\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("linux");
    let problems = QtLinux.check(&app, &qt_target(vec![]));
    assert!(problems.is_empty(), "{problems:?}");
    let ui_inl = Generator::new(&app).interface();
    for expected in [
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly},"#,
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly, .clip = [](Ctx const& c) { return Value::Bool(true); }},"#,
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly, .clip = [](Ctx const& c) { return c.Session(0, 0); }},"#,
    ] {
        assert!(
            ui_inl.contains(expected),
            "Qt ScrollView lacks `{expected}`:\n{ui_inl}"
        );
    }
    let qt_h = include_str!("../templates/cpp/bern_qt.h");
    let layout_cpp = include_str!("../templates/cpp/bern_qt_layout.cpp");
    assert!(
        qt_h.contains("Get clip;"),
        "bern_qt.h must declare ScrollProps::clip"
    );
    assert!(
        layout_cpp.contains("weakSvClip->setClip(clipped)")
            && layout_cpp.contains("weakFlickClip->setClip(clipped)"),
        "bern_qt_layout.cpp must apply clip to both ScrollView and Flickable"
    );
}

#[test]
fn qt_button_and_icon_button_repeat_generate_isolated_props_and_touch_detection() {
    let dir = std::env::temp_dir().join(format!("bern-qt-button-repeat-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "stepper", version = 1)]
pub mod stepper {
    use bern::prelude::*;
    #[state]
    pub struct State { pub count: i64 }
    #[commands]
    pub trait Commands { fn step(&mut self) -> Result<(), CommandError>; }
}
"#;
    let ui = r#"
use bern::prelude::*;
use stepper_protocol::stepper;

#[component]
pub fn app(app: stepper::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stepper" }, initial: open) {
                Column {
                    Button(id: repeat_btn, label: tr! { "en" => "Inc" }, repeat: true, repeat_delay: 0.4, repeat_interval: 0.08) => app.step()
                    Button(id: repeat_content_btn, label: tr! { "en" => "TouchInc" }, repeat: window.touch) {
                        Text(content: tr! { "en" => "+" })
                    } => app.step()
                    IconButton(id: repeat_icon_btn, icon: "plus", label: tr! { "en" => "Add" }, repeat: true, repeat_delay: 0.5) => app.step()
                    Button(id: plain_btn, label: tr! { "en" => "Plain" }) => app.step()
                    IconButton(id: plain_icon_btn, icon: "minus", label: tr! { "en" => "Sub" }) => app.step()
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("stepper-protocol", protocol),
        ("stepper-ui", ui),
        ("stepper-core", ""),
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
        "[app]\nid = \"stepper\"\nbundle_id = \"dev.bern.stepper\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Stepper\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stepper-protocol\"\nsource = \"stepper-protocol/src/lib.rs\"\n[engine]\npackage = \"stepper-core\"\ntype = \"stepper_core::Engine\"\n[ui]\npackage = \"stepper-ui\"\nsources = [\"stepper-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\nui = \"qt\"\n",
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
    let app = compiled.app.on_platform("linux");
    let problems = QtLinux.check(&app, &qt_target(vec![]));
    assert!(problems.is_empty(), "{problems:?}");
    let ui_inl = Generator::new(&app).interface();
    assert!(!ui_inl.contains("unsupported"), "{ui_inl}");

    let slice = |needle: &str| {
        let start = ui_inl
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle}:\n{ui_inl}"));
        let end = ui_inl[start..]
            .find('\n')
            .map_or(ui_inl.len(), |offset| start + offset);
        &ui_inl[start..end]
    };
    let rb = slice("\"repeat_btn\"");
    assert!(
        rb.contains(".repeat = [](Ctx const& c) { return Value::Bool(true); }, .repeatDelay = 0.4, .repeatInterval = 0.08"),
        "{rb}"
    );
    let cb = slice("\"repeat_content_btn\"");
    assert!(
        cb.contains(".repeat = [](Ctx const& c) { return c.WindowFlag(\"touch\"); }"),
        "{cb}"
    );
    assert!(!cb.contains(".repeatDelay"), "{cb}");
    assert!(!cb.contains(".repeatInterval"), "{cb}");
    let ib = slice("\"repeat_icon_btn\"");
    assert!(
        ib.contains(".repeat = [](Ctx const& c) { return Value::Bool(true); }, .repeatDelay = 0.5"),
        "{ib}"
    );
    assert!(!ib.contains(".repeatInterval"), "{ib}");
    let pb = slice("\"plain_btn\"");
    assert!(!pb.contains(".repeat"), "{pb}");
    let pi = slice("\"plain_icon_btn\"");
    assert!(!pi.contains(".repeat"), "{pi}");

    let qt_h = include_str!("../templates/cpp/bern_qt.h");
    assert!(qt_h.contains("#include <QInputDevice>"), "{qt_h}");
    assert!(qt_h.contains("Get repeat;"), "{qt_h}");
    assert!(qt_h.contains("double repeatDelay = 0.35;"), "{qt_h}");
    assert!(qt_h.contains("double repeatInterval = 0.1;"), "{qt_h}");

    let controls_cpp = include_str!("../templates/cpp/bern_qt_controls.cpp");
    assert!(
        controls_cpp.contains("struct RepeatState"),
        "{controls_cpp}"
    );
    assert!(
        controls_cpp.contains("QEvent::TouchBegin"),
        "{controls_cpp}"
    );
    assert!(
        controls_cpp.contains("QEvent::TouchUpdate"),
        "{controls_cpp}"
    );
    assert!(controls_cpp.contains("QEvent::TouchEnd"), "{controls_cpp}");
    assert!(
        controls_cpp.contains("SIGNAL(canceled())"),
        "{controls_cpp}"
    );
    assert!(
        controls_cpp.contains("SIGNAL(pressedChanged())"),
        "{controls_cpp}"
    );
    assert!(
        controls_cpp.contains("bp.repeat = props.repeat;"),
        "{controls_cpp}"
    );

    let windows_cpp = include_str!("../templates/cpp/bern_qt_windows.cpp");
    assert!(
        windows_cpp.contains("QInputDevice::DeviceType::TouchScreen"),
        "{windows_cpp}"
    );
    assert!(
        windows_cpp.contains("win->touch.Set(hasTouch);"),
        "{windows_cpp}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_menu_items_generate_for_qt() {
    let root = workspace();
    let dir = root.join("target/bern-test/qt-dynamic-menu-src");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        (
            "qtdynmenu-protocol",
            r#"
#[bern::protocol(namespace = "qtdynmenu", version = 1)]
pub mod qtdynmenu {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub name: String,
        pub active: bool,
    }

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "Basic" })]
        Basic,
        #[label(tr! { "en" => "Tagged {tag}" })]
        Tagged {
            #[content]
            tag: String,
        },
    }

    #[state]
    pub struct State {
        pub show_extra: bool,
        pub entries: Vec<Entry>,
        pub current: Option<Entry>,
        pub mode: Mode,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
        fn select(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#,
        ),
        (
            "qtdynmenu-ui",
            r#"
use bern::prelude::*;

#[component]
pub fn app(app: qtdynmenu::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Qt Dynamic Menu" }, initial: open) {
                Row {
                    Menu(id: static_menu, label: tr! { "en" => "Static" }) {
                        MenuItem(id: static_ping, label: tr! { "en" => "Ping" }) => app.ping()
                    }
                    Menu(id: dynamic_menu, label: tr! { "en" => "Actions" }, hide_disabled: true) {
                        MenuItem(id: always_ping, label: tr! { "en" => "Ping" }, shortcut: "cmd+r") => app.ping()
                        if app.show_extra {
                            Divider
                            MenuItem(id: extra_ping, label: tr! { "en" => "Extra" }) => app.ping()
                        } else {
                            MenuItem(id: fallback_ping, label: tr! { "en" => "Fallback" }, enabled: false) => app.ping()
                        }
                        ForEach(items: app.entries, key: id) |entry| {
                            MenuItem(id: pick_entry, label: entry.name, checked: entry.active) => app.select(entry.id)
                        }
                        if let Some(cur) = app.current {
                            MenuItem(id: current_entry, label: cur.name) => app.select(cur.id)
                        }
                        match app.mode {
                            Mode::Tagged { tag } => {
                                MenuItem(id: tagged_mode, label: tag) => app.ping()
                            }
                            _ => {
                                Divider
                            }
                        }
                    }
                }
            }
        }
    }
}
"#,
        ),
        ("qtdynmenu-core", ""),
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
id = "qtdynmenu"
bundle_id = "dev.bern.qtdynmenu"
version = "0.1.0"
name = { "en" = "Qt Dynamic Menu" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "qtdynmenu-protocol"
source = "qtdynmenu-protocol/src/lib.rs"

[engine]
package = "qtdynmenu-core"
type = "qtdynmenu_core::Engine"

[ui]
package = "qtdynmenu-ui"
sources = ["qtdynmenu-ui/src/lib.rs"]
root = "app"

[targets.linux]
platform = "linux"
ui = "qt"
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
    let target = qt_target(vec![]);
    let problems = QtLinux.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = build_context(
        &config,
        &compiled,
        target,
        root.join("target/bern-test/qt-dynamic-menu"),
    );
    let files = QtLinux.generate(&compiled.app, &context).unwrap();
    let ui = find_text(&files, "app/app_ui.inl");
    assert!(!ui.contains("unsupported"), "{ui}");
    assert!(
        ui.contains("\"static_menu\",")
            && ui.contains("std::vector<std::optional<B::MenuItemDef>>{"),
        "{ui}"
    );
    for expected in [
        "\"dynamic_menu\",",
        "B::MenuLook{.hideDisabled = true}, [](Ctx const& c) {",
        "std::vector<std::optional<B::MenuItemDef>> items;",
        ".shortcut = \"cmd+r\"",
        "items.emplace_back(std::nullopt);",
        "items.back()->ctx = c;",
        "for (auto const& row : R::AsList(",
        "c.WithLocal(\"entry\", [row] { return row; }).WithKey([k = R::KeyText(R::At(row, {0}))] { return k; })",
        "value.IsSome()",
        "c.WithLocal(\"cur\", [value] { return R::Some(value).value_or(Value::Unit()); })",
        "auto tag = R::Tag(value);",
        "R::Payload(value, 0)",
        "return items;",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    let qt_h = include_str!("../templates/cpp/bern_qt.h");
    assert!(qt_h.contains("std::optional<Ctx> ctx;"), "{qt_h}");
    assert!(
        qt_h.contains(
            "std::function<std::vector<std::optional<MenuItemDef>>(Ctx const&)> buildItems"
        ),
        "{qt_h}"
    );
    let controls_cpp = include_str!("../templates/cpp/bern_qt_controls.cpp");
    for expected in [
        "Ctx const& itemCtx = def.ctx ? *def.ctx : ctx;",
        "Reactive::Run([c, latestItems, buildItems = std::move(buildItems)] {",
        "Controls::Register(itemCtx, def.id, \"menu_item\",",
        "Shortcut(itemCtx, def.boundShortcut, def.id, \"activate\");",
        "Shortcut(itemCtx, def.shortcut, def.id, \"activate\");",
    ] {
        assert!(
            controls_cpp.contains(expected),
            "bern_qt_controls.cpp missing `{expected}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn overlay_host_and_place_beside_overlay_are_generated_for_qt() {
    let root = workspace();
    let (config, compiled) = compile_example("hello");
    let target = qt_target(vec!["ipc".into()]);
    let output = root.join("target/bern-test/qt-overlay-contract");
    let context = build_context(&config, &compiled, target, output);
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let cmake = find_text(&files, "app/CMakeLists.txt");
    assert!(
        cmake.contains("runtime/bern_qt_overlay.cpp"),
        "CMakeLists.txt missing bern_qt_overlay.cpp"
    );

    let base_h = find_text(&files, "app/runtime/bern_base.h");
    for expected in [
        "bern_overlay_install_host(",
        "bern_overlay_press(",
        "bern_overlay_saved_place(",
        "bern_overlay_save_place(",
        "bern_overlay_set_rect(",
    ] {
        assert!(
            base_h.contains(expected),
            "bern_base.h missing `{expected}`"
        );
    }

    let overlay_cpp = find_text(&files, "app/runtime/bern_qt_overlay.cpp");
    for expected in [
        "void InstallOverlayHost()",
        "void UninstallOverlayHost()",
        "bern_overlay_install_host(",
        "bern_overlay_press(",
        "bern_overlay_saved_place(",
        "bern_overlay_save_place(",
        "bern_overlay_set_rect(",
        "Qt::QueuedConnection",
        "Qt::WA_TranslucentBackground",
        "Qt::WA_ShowWithoutActivating",
        "Qt::WindowStaysOnTopHint",
        "Qt::WindowTransparentForInput",
        "startSystemMove()",
        "setMask(",
        "QPainterPath",
        "ParseRubySpans(",
    ] {
        assert!(
            overlay_cpp.contains(expected),
            "bern_qt_overlay.cpp missing `{expected}`"
        );
    }

    let windows_cpp = find_text(&files, "app/runtime/bern_qt_windows.cpp");
    let install_pos = windows_cpp
        .find("InstallOverlayHost();")
        .expect("bern_qt_windows.cpp must call InstallOverlayHost()");
    let start_pos = windows_cpp
        .find("Host::Start(appDef.catalog, resDir)")
        .expect("bern_qt_windows.cpp must call Host::Start");
    assert!(
        install_pos < start_pos,
        "InstallOverlayHost() must run before Host::Start()"
    );
    assert!(
        windows_cpp.contains("static bool PlaceBesideOverlay(Win& win)"),
        "bern_qt_windows.cpp missing PlaceBesideOverlay"
    );
    assert!(
        windows_cpp.contains("PlaceBesideOverlay(*win);"),
        "Open() must invoke PlaceBesideOverlay for overlay-anchored windows"
    );
}

#[test]
fn webpage_profile_cookies_ua_and_close_selector_are_wired_for_qt() {
    let root = workspace();
    let (config, compiled) = compile_example("hello");
    let target = qt_target(vec![]);
    let output = root.join("target/bern-test/qt-webpage-contract");
    let context = build_context(&config, &compiled, target, output);
    let files = QtLinux.generate(&compiled.app, &context).unwrap();

    let webpage_qml = find_text(&files, "app/qml/Bern/BernWebPage.qml");
    for expected in [
        "offTheRecord: true",
        "signal closeRequested()",
        "function stopLoading()",
        "function applyCloseSelector(selector)",
        "function applyInitScript(script)",
        "WebEngineScript.DocumentCreation",
        "WebEngineScript.MainWorld",
        "runsOnSubFrames: false",
        "bern-web-page://close",
        "WebEngineNavigationRequest.IgnoreRequest",
        "root.closeRequested()",
        "onNewWindowRequested:",
        "root.url = request.requestedUrl",
    ] {
        assert!(
            webpage_qml.contains(expected),
            "BernWebPage.qml missing `{expected}`"
        );
    }

    let drawing_cpp = find_text(&files, "app/runtime/bern_qt_drawing.cpp");
    for expected in [
        "#include <QQuickWebEngineProfile>",
        "#include <QWebEngineCookieStore>",
        "#include <QNetworkCookie>",
        "new QQuickWebEngineProfile(web)",
        "profile->setOffTheRecord(true)",
        "props.userAgent",
        "setHttpUserAgent(userAgent)",
        "props.cookiesFile",
        "props.cookieDomain",
        "deleteAllCookies()",
        "QWebEngineCookieStore::cookieAdded",
        "props.closeOn",
        "applyCloseSelector",
        "props.initScript",
        "applyInitScript",
        "SIGNAL(closeRequested())",
        "Accessible.name",
        "stopLoading",
    ] {
        assert!(
            drawing_cpp.contains(expected),
            "bern_qt_drawing.cpp missing `{expected}`"
        );
    }
    assert!(
        !drawing_cpp.contains("currentUrl.contains(needle)"),
        "bern_qt_drawing.cpp must not use legacy url.contains matching for close_on"
    );
}

#[test]
fn text_input_and_search_auto_focus_generate_isolated_calls_for_qt() {
    let dir = std::env::temp_dir().join(format!("bern-qt-auto-focus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "autofocus", version = 1)]
pub mod autofocus {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn rename(&mut self, title: String) -> Result<(), CommandError>;
        fn submit(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
    pub note: String,
}

#[component]
pub fn app(app: autofocus::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Auto Focus" }, initial: open) {
                Column {
                    Button(id: go, label: tr! { "en" => "Go" }, default_focus: true) => app.submit()
                    TextInput(id: focused_note, label: tr! { "en" => "Note" }, value: draft.note, auto_focus: true) => app.submit()
                    TextInput(id: plain_note, label: tr! { "en" => "Plain" }, value: draft.note)
                    TextInput(id: focused_title, label: tr! { "en" => "Title" }, current: app.title, auto_focus: true) => app.rename(app.title)
                    Search(id: focused_search, value: draft.query, prompt: tr! { "en" => "Find" }, auto_focus: true)
                    Search(id: plain_search, value: draft.query, prompt: tr! { "en" => "Other" })
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("autofocus-protocol", protocol),
        ("autofocus-ui", ui),
        ("autofocus-core", ""),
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
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-protocol\"\nsource = \"autofocus-protocol/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\nui = \"qt\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("linux");
    assert!(QtLinux.check(&app, &qt_target(vec![])).is_empty());
    let ui_inl = Generator::new(&app).interface();
    assert!(ui_inl.contains("B::DefaultFocus(c, \"go\");"), "{ui_inl}");
    assert!(
        ui_inl.contains("B::AutoFocus(c, \"focused_note\");"),
        "{ui_inl}"
    );
    assert!(
        ui_inl.contains("B::AutoFocus(c, \"focused_title\");"),
        "{ui_inl}"
    );
    assert!(
        ui_inl.contains("B::AutoFocus(c, \"focused_search\");"),
        "{ui_inl}"
    );
    assert!(
        !ui_inl.contains("B::AutoFocus(c, \"plain_note\");"),
        "{ui_inl}"
    );
    assert!(
        !ui_inl.contains("B::AutoFocus(c, \"plain_search\");"),
        "{ui_inl}"
    );
    let qt_h = include_str!("../templates/cpp/bern_qt.h");
    let controls_cpp = include_str!("../templates/cpp/bern_qt_controls.cpp");
    assert!(qt_h.contains("void AutoFocus(Ctx const& c, char const* id);"));
    assert!(controls_cpp.contains("void AutoFocus(Ctx const& c, char const* id) {"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escape_shortcut_fires_in_text_input_while_yielding_to_ime_and_visual_tree_popups() {
    let windows_cpp = include_str!("../templates/cpp/bern_qt_windows.cpp");
    assert!(
        windows_cpp.contains("static bool HasOpenEscapePopup(QQuickWindow* window)")
            && windows_cpp.contains("item->childItems()")
            && windows_cpp.contains("current->children()")
            && windows_cpp.contains("window->property(\"overlay\")")
            && windows_cpp.contains("item->inherits(\"QQuickComboBox\")")
            && windows_cpp.contains("obj->inherits(\"QQuickPopup\")")
            && windows_cpp.contains("obj->inherits(\"QQuickToolTip\")")
            && windows_cpp.contains("BernToolTip")
            && windows_cpp.contains(
                "obj->property(\"visible\").toBool() || obj->property(\"opened\").toBool()"
            ),
        "Qt 6 Escape popup guard must traverse visual childItems, QObject children, overlay, and ComboBox popups while excluding tooltips"
    );
    assert!(
        windows_cpp.contains("bool plainEscape = mods == Qt::NoModifier && ke->key() == Qt::Key_Escape;")
            && windows_cpp.contains("bool imeComposing = inTextInput && !focused->property(\"preeditText\").toString().isEmpty();")
            && windows_cpp.contains("if (plainEscape && HasOpenEscapePopup(w->window))")
            && windows_cpp.contains("if (inTextInput && (((!hasCommandMod || standardTextEdit) && !plainEscape) || (plainEscape && imeComposing)))"),
        "Qt 6 shortcut filter must guard IME preeditText and open popups while allowing pure Escape in focused text inputs"
    );
}

#[test]
fn stack_hover_scale_and_shadow_generate_and_animate_box_for_qt() {
    let dir = std::env::temp_dir().join(format!(
        "bern-qt-stack-hover-scale-shadow-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "hoverstack", version = 1)]
pub mod hoverstack {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub active: bool,
    }

    #[commands]
    pub trait Commands {}
}
"#;
    let ui = r#"
use bern::prelude::*;
use hoverstack_protocol::hoverstack;

style! {
    Stack.poster {
        corner: 10,
        hover: scale(1.03, snappy) + shadow(16, y: 6, opacity: 0.3),
        settle: snappy,
    }
    Stack.card {
        background: surface.panel,
        corner: 12,
        shadow: shadow(4, y: 1, opacity: 0.12),
        hover: background(fill.subtle) + scale(1.02, snappy) + shadow(18, y: 6, opacity: 0.28),
        settle: snappy,
    }
}

#[component]
pub fn app(app: hoverstack::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Hover Stack" }, initial: open) {
                Column(gap: 12) {
                    Stack(variant: poster, enabled: app.active) {
                        Text(content: tr! { "en" => "Poster" })
                    }
                    Stack(variant: card) {
                        Text(content: tr! { "en" => "Card" })
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("hoverstack-protocol", protocol),
        ("hoverstack-ui", ui),
        ("hoverstack-core", ""),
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
        "[app]\nid = \"hoverstack\"\nbundle_id = \"dev.bern.hoverstack\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Hover Stack\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"hoverstack-protocol\"\nsource = \"hoverstack-protocol/src/lib.rs\"\n[engine]\npackage = \"hoverstack-core\"\ntype = \"hoverstack_core::Engine\"\n[ui]\npackage = \"hoverstack-ui\"\nsources = [\"hoverstack-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\nui = \"qt\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("linux");
    let problems = QtLinux.check(&app, &qt_target(vec![]));
    assert!(problems.is_empty(), "{problems:?}");
    let ui_inl = Generator::new(&app).interface();
    for expected in [
        "s.hover->scaleX = 1.03;",
        "s.hover->scaleY = 1.03;",
        "s.hover->motion = &M_snappy;",
        "s.hover->shadow = std::array<double, 3>{16.0, 6.0, 0.3};",
        "s.settle = &M_snappy;",
        "s.hover->scaleX = 1.02;",
        "s.hover->shadow = std::array<double, 3>{18.0, 6.0, 0.28};",
    ] {
        assert!(
            ui_inl.contains(expected),
            "Qt 6 Stack hover generation lacks `{expected}`:\n{ui_inl}"
        );
    }
    let layout_cpp = include_str!("../templates/cpp/bern_qt_layout.cpp");
    let core_cpp = include_str!("../templates/cpp/bern_qt_core.cpp");
    let layers_start = layout_cpp
        .find("void Layers(Parent const& p, Ctx const& c, LayersProps props, Build children)")
        .expect("Qt Layers implementation");
    let layers_end = layout_cpp[layers_start..]
        .find("void ScaleBox(")
        .map(|offset| layers_start + offset)
        .expect("end of Qt Layers");
    let layers_block = &layout_cpp[layers_start..layers_end];
    for expected in [
        "box->setTransformOrigin(QQuickItem::Center);",
        "box->clipChildren = props.style->corner.has_value();",
        "new QVariantAnimation(weak.data())",
        "if (weak) weak->setScale(v.toDouble());",
        "if (!*scaleInitialized || ReducedMotion() || !motion)",
        "weak->setScale(targetScale);",
        "QEasingCurve::OutBack",
        "QEasingCurve::OutCubic",
        "ApplyShadow(weak, props.style, hovered, false, false, false, !enabled);",
    ] {
        assert!(
            layers_block.contains(expected),
            "Qt 6 Layers block lacks `{expected}`:\n{layers_block}"
        );
    }
    assert!(
        core_cpp.contains("if (!item->property(\"bernBackground\").toBool())")
            && core_cpp.contains("else if (styleHasScale) {\n            item->setScale(1.0);")
            && core_cpp.contains(
                "layer->setProperty(\"enabled\", false);\n            layer->setProperty(\"effect\", QVariant::fromValue<QQmlComponent*>(nullptr));"
            )
            && core_cpp.contains("bool ReducedMotion()"),
        "Qt 6 core style/shadow helpers must isolate bernBackground scale, reset scale to 1.0, clear MultiEffect cleanly, and expose ReducedMotion"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn qt_snap_to_edges_generates_and_uses_debounced_x11_snap() {
    let dir = std::env::temp_dir().join(format!("bern-qt-snap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (pkg, src) in [
        (
            "snap-protocol",
            r#"
#[bern::protocol(namespace = "snap", version = 1)]
pub mod snap {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub snap_enabled: bool,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#,
        ),
        (
            "snap-ui",
            r#"
use bern::prelude::*;
use snap_protocol::snap;

#[component]
pub fn app(app: snap::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Main" })
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                chrome: borderless,
                snap_to_edges: app.snap_enabled
            ) {
                Text(content: tr! { "en" => "Tool" })
            }
        }
    }
}
"#,
        ),
        ("snap-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(pkg).join("src")).unwrap();
        std::fs::write(
            dir.join(pkg).join("Cargo.toml"),
            format!("[package]\nname = \"{pkg}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(pkg).join("src/lib.rs"), src).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"snapqt\"\nbundle_id = \"dev.bern.snapqt\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Snap Qt\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"snap-protocol\"\nsource = \"snap-protocol/src/lib.rs\"\n[engine]\npackage = \"snap-core\"\ntype = \"snap_core::Engine\"\n[ui]\npackage = \"snap-ui\"\nsources = [\"snap-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\nui = \"qt\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("linux");
    let problems = QtLinux.check(&app, &qt_target(vec![]));
    assert!(problems.is_empty(), "{problems:?}");
    let ui_inl = Generator::new(&app).interface();
    assert!(
        ui_inl.contains("w.snapToEdges = [](Ctx const& c) { return R::Truthy(c.Engine(0)); };"),
        "Qt 6 window interface lacks snapToEdges binding:\n{ui_inl}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let header = include_str!("../templates/cpp/bern_qt.h");
    let windows_cpp = include_str!("../templates/cpp/bern_qt_windows.cpp");
    assert!(header.contains("QPointer<QTimer> snapSettleTimer;"));
    assert!(header.contains("qint64 snapSuppressUntilMs = 0;"));
    assert!(header.contains("int snapDeferCount = 0;"));
    assert!(header.contains("bool restoringFrame = false;"));
    for expected in [
        "static bool IsWaylandPlatform()",
        "static void ApplyPendingEdgeSnap(",
        "static void ScheduleEdgeSnap(",
        "win.restoringFrame = true;",
        "win->snapDeferCount < 500",
        "win->snapSuppressUntilMs = QDateTime::currentMSecsSinceEpoch() + 250;",
        "if (pos == win->snapLastTarget) return;",
        "(QGuiApplication::keyboardModifiers() & Qt::AltModifier) != 0",
        "ScheduleEdgeSnap(w);",
    ] {
        assert!(
            windows_cpp.contains(expected),
            "bern_qt_windows.cpp missing `{expected}`"
        );
    }
}
