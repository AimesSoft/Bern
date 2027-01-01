//! Generate the hello world for `gpui + macos` and check that what the
//! target cannot show yet fails the check where it is declared. Compiling
//! the generated application needs GPUI, which is not part of the
//! workspace; `bern build --target <gpui target>` does that.

use bern_backend_gpui::{Gpui, product_name};
use bern_target_api::{BuildContext, Framework, Registry, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile(example: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let config =
        bern_compiler::config::load(&workspace().join("examples").join(example).join("Bern.toml"))
            .unwrap();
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

fn gpui_macos() -> TargetConfig {
    TargetConfig {
        name: "gpui_macos".into(),
        platform: "macos".into(),
        ui: Some("gpui".into()),
        channels: vec!["ipc".into()],
        ..TargetConfig::default()
    }
}

#[test]
fn gpui_is_chosen_only_by_name() {
    let mut registry = Registry::new();
    registry.register(Box::new(Gpui::MACOS));
    registry.register(Box::new(Gpui::WINDOWS));
    registry.register(Box::new(Gpui::LINUX));
    for (platform, id) in [
        ("macos", "gpui-macos"),
        ("windows", "gpui-windows"),
        ("linux", "gpui-linux"),
    ] {
        let config = TargetConfig {
            name: platform.into(),
            platform: platform.into(),
            ui: Some("gpui".into()),
            ..TargetConfig::default()
        };
        assert_eq!(registry.resolve(&config).unwrap().descriptor().id, id);
        // Without `ui`, the platform's default technology is asked for,
        // which this registry does not have: never GPUI in its place.
        let default = TargetConfig { ui: None, ..config };
        assert!(registry.resolve(&default).is_err());
    }
}

#[test]
fn hello_generates_a_gpui_application() {
    let root = workspace();
    let (config, compiled) = compile("hello");
    let target = gpui_macos();
    let problems = Gpui::MACOS.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(product_name(&compiled.app), "Hello");
    let output = root.join("target/bern-test/gpui");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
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
    };
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let file = |name: &str| {
        let file = files
            .iter()
            .find(|file| file.path == Path::new(name))
            .unwrap_or_else(|| panic!("no {name}"));
        String::from_utf8(file.contents.clone()).unwrap()
    };
    let cargo = file("app/Cargo.toml");
    assert!(cargo.contains("bern-gpui = { path = "), "{cargo}");
    assert!(cargo.contains("[patch.crates-io]"));
    for name in [
        "gpui-pre",
        "gpui-pre-apple",
        "gpui-pre-linux",
        "gpui-pre-wgpu",
        "gpui-pre-windows",
    ] {
        let expected = format!(
            "{name} = {{ path = {} }}",
            bern_target_api::toml_string(&bern_target_api::glue::path(
                &root.join("crates/bern-gpui/vendor").join(name)
            ))
        );
        assert!(cargo.contains(&expected), "{cargo}");
    }
    let mut git_context = context.clone();
    git_context.framework = Framework::Git {
        url: "https://example.invalid/bern.git".into(),
        reference: Some(("rev".into(), "0123456789abcdef".into())),
    };
    let git_files = Gpui::MACOS.generate(&compiled.app, &git_context).unwrap();
    let git_manifest = String::from_utf8(
        git_files
            .iter()
            .find(|f| f.path == Path::new("app/Cargo.toml"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    for name in [
        "gpui-pre",
        "gpui-pre-apple",
        "gpui-pre-linux",
        "gpui-pre-wgpu",
        "gpui-pre-windows",
    ] {
        assert!(git_manifest.contains(&format!(
            "{name} = {{ git = \"https://example.invalid/bern.git\", rev = \"0123456789abcdef\" }}"
        )), "{git_manifest}");
    }
    git_context.framework = Framework::Registry("0.1.10".into());
    assert!(Gpui::MACOS.generate(&compiled.app, &git_context).is_err());

    let main = file("app/src/main.rs");
    assert!(main.contains("bern_gpui::run("), "{main}");
    assert!(main.contains("ipc: true"), "{main}");
    let ui = file("app/src/ui.rs");
    // The window's one line of text, in the title style, from the strings
    // of both languages.
    assert!(ui.contains("fn window_main(c: &b::Ctx) -> b::El"), "{ui}");
    assert!(ui.contains("b::TextStyle::Title"), "{ui}");
    assert!(ui.contains("你好，世界！"), "{ui}");
    assert!(ui.contains("Hello, World!"), "{ui}");
    assert!(
        ui.contains(
            "open: true, settings: false, utility: false, dialog: false, overlay: None, width: Some(480.0), height: Some(320.0)"
        ),
        "{ui}"
    );
    let manifest = file("build.json");
    for expected in [r#""ui": "gpui""#, r#""color_source": "bern_theme""#] {
        assert!(manifest.contains(expected), "{manifest}");
    }

    // On macOS an app bundle: its Info.plist and icon, the program in
    // `Contents/MacOS`, the command line in `Contents/Helpers` and linked
    // in `bin/`.
    let plist = file("Hello.app/Contents/Info.plist");
    for expected in [
        "<key>CFBundleExecutable</key>\n    <string>hello</string>",
        "<key>CFBundleIconFile</key>\n    <string>AppIcon</string>",
    ] {
        assert!(plist.contains(expected), "{plist}");
    }
    assert!(
        files
            .iter()
            .any(|file| file.path == Path::new("Hello.app/Contents/Resources/AppIcon.icns"))
    );
    let plan = Gpui::MACOS.plan(&compiled.app, &context).unwrap();
    assert!(
        plan.products
            .iter()
            .any(|product| product == &output.join("Hello.app")),
        "{:?}",
        plan.products
    );
    assert!(
        matches!(&plan.run, Some(bern_target_api::Run::Program(program)) if program == &output.join("Hello.app/Contents/MacOS/hello")),
        "{:?}",
        plan.run
    );
    assert!(plan.steps.iter().any(|step| matches!(step,
        bern_target_api::BuildStep::Copy { to, .. } if to == &output.join("Hello.app/Contents/Helpers/hello"))));
    // Windows programs carry their extension.
    let windows = Gpui::WINDOWS.plan(&compiled.app, &context).unwrap();
    let bin = output.join("bin");
    let cli_programs: Vec<_> = windows
        .products
        .iter()
        .filter(|p| p.parent() == Some(bin.as_path()))
        .collect();
    assert_eq!(cli_programs, [&bin.join("hello.exe")]);
    // Windows programs carry the icon, which GPUI gives every window, and
    // the version, from a resource script the build script compiles.
    let windows_files = Gpui::WINDOWS.generate(&compiled.app, &context).unwrap();
    let windows_file = |name: &str| {
        let file = windows_files
            .iter()
            .find(|file| file.path == Path::new(name))
            .unwrap_or_else(|| panic!("no {name}"));
        String::from_utf8_lossy(&file.contents).into_owned()
    };
    let script = windows_file("app/app.rc");
    for expected in ["1 ICON \"app.ico\"", "VALUE \"FileDescription\", \"Hello\""] {
        assert!(script.contains(expected), "{script}");
    }
    assert!(windows_file("app/build.rs").contains("embed_resource::compile(\"app.rc\""));
    let cargo = windows_file("app/Cargo.toml");
    assert!(
        cargo.contains("[build-dependencies]\nembed-resource"),
        "{cargo}"
    );
    assert!(cargo.contains("features = [\"windows\"]"), "{cargo}");
    assert!(!windows_file("app/app.ico").is_empty());
    // Linux takes neither.
    let linux_files = Gpui::LINUX.generate(&compiled.app, &context).unwrap();
    assert!(
        !linux_files
            .iter()
            .any(|file| file.path == Path::new("app/build.rs"))
    );
}

#[test]
fn showcase_passes_gpui_check_on_all_three_desktops() {
    let (_, compiled) = compile("showcase");
    for (target, platform) in [
        (&Gpui::MACOS, "macos"),
        (&Gpui::WINDOWS, "windows"),
        (&Gpui::LINUX, "linux"),
    ] {
        let cfg = TargetConfig {
            name: format!("gpui_{platform}"),
            platform: platform.into(),
            ui: Some("gpui".into()),
            channels: vec!["ipc".into()],
            ..TargetConfig::default()
        };
        let problems = target.check(&compiled.app, &cfg);
        assert!(
            problems.is_empty(),
            "gpui-{platform} showcase check failed: {problems:?}"
        );
    }
}

/// A macOS icon declared as an Icon Composer document goes beside the
/// bundle for `actool`, which compiles it into the bundle; the Info.plist
/// names the compiled icon.
#[test]
fn an_icon_composer_document_is_compiled_into_the_bundle() {
    let root = workspace();
    let (config, mut compiled) = compile("hello");
    let art = root.join("target/bern-test/gpui-icon-document");
    let _ = std::fs::remove_dir_all(&art);
    let json = r#"{"fill":"automatic","groups":[{"layers":[{"image-name":"Shape.svg","name":"Shape","glass":true}]}]}"#;
    for (path, text) in [
        ("Hello.icon/icon.json", json),
        ("Hello.icon/Assets/Shape.svg", "<svg/>"),
    ] {
        let path = art.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    compiled
        .app
        .app
        .platform_icons
        .insert("macos".into(), art.join("Hello.icon").display().to_string());
    let output = root.join("target/bern-test/gpui-icon-document-out");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let has = |name: &str| files.iter().any(|file| file.path == Path::new(name));
    assert!(has("AppIcon.icon/icon.json") && has("AppIcon.icon/Assets/Shape.svg"));
    assert!(!has("Hello.app/Contents/Resources/AppIcon.icns"));
    let plist = files
        .iter()
        .find(|file| file.path == Path::new("Hello.app/Contents/Info.plist"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    assert!(
        plist.contains("<key>CFBundleIconName</key>\n    <string>AppIcon</string>"),
        "{plist}"
    );
    let plan = Gpui::MACOS.plan(&compiled.app, &context).unwrap();
    let actool = plan
        .steps
        .iter()
        .find_map(|step| match step {
            bern_target_api::BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.first().is_some_and(|arg| arg == "actool") =>
            {
                Some(args.join(" "))
            }
            _ => None,
        })
        .expect("a step runs actool");
    assert!(actool.contains("--app-icon AppIcon"), "{actool}");
    assert!(
        actool.contains(&format!(
            "--compile {}",
            output.join("Hello.app/Contents/Resources").display()
        )),
        "{actool}"
    );
    let _ = std::fs::remove_dir_all(&art);
}

/// The gallery's `MenuBar` becomes the menus the runtime merges into the
/// system's: by role, with submenus, checked items, keys and file panels.
#[test]
fn the_menu_bar_is_generated_for_macos() {
    let root = workspace();
    let (config, compiled) = compile("gallery");
    let problems = Gpui::MACOS.check(&compiled.app, &gpui_macos());
    assert!(
        !problems
            .iter()
            .any(|problem| problem.message.contains("MenuBar")),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/gpui-menu-bar");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output,
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let ui = files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    for expected in [
        "fn menu_bar(c: &b::Ctx) -> Vec<b::BarMenu>",
        "menu_bar: Some(menu_bar)",
        "Some(\"file\")",
        "Some(\"about\")",
        "b::bar_submenu(",
        "b::bar_item(c, \"menu_open\"",
        "b::bar_item(c, \"menu_crimson\"",
        "v.push(b::BarEntry::Divider);",
    ] {
        assert!(ui.contains(expected), "the gallery lacks `{expected}`");
    }
    // A checked item reads its state; a picking one opens the panel first.
    let crimson = &ui[ui.find("b::bar_item(c, \"menu_crimson\"").unwrap()..];
    assert!(!crimson[..crimson.find("));").unwrap()].contains(", false, None,"));
    let open = &ui[ui.find("b::bar_item(c, \"menu_open\"").unwrap()..];
    assert!(open[..open.find("));").unwrap()].contains("Some(b::FilePrompt {"));
}

#[test]
fn motion_props_move_the_elements_they_are_on() {
    let root = workspace();
    let (config, compiled) = compile("gallery");
    let problems = Gpui::MACOS.check(&compiled.app, &gpui_macos());
    for prop in [
        "appear",
        "disappear",
        "stagger",
        "nudge",
        "animate",
        "scroll_scale",
        "scroll_opacity",
    ] {
        assert!(
            !problems
                .iter()
                .any(|problem| problem.message.contains(&format!("`{prop}`"))),
            "`{prop}` is shown without motion: {problems:?}"
        );
    }
    let output = root.join("target/bern-test/gpui-motion");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output,
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let ui = files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    for expected in [
        // Tokens and transitions of `style!`, built-in ones too.
        "const M_SMOOTH: b::Curve = (0.45, 1.0);",
        "static X_FADE: b::Transition = b::Transition { kind: b::TransitionKind::Fade, motion: M_SMOOTH };",
        // An element that appears and leaves, and the condition that keeps
        // it while it leaves.
        "appear: Some(&X_FADE), disappear: Some(&X_FADE)",
        "b::leaving(c, ",
        "b::leave(c, ",
        // The rows of a staggering list take turns.
        "b::staggered(c, ",
        // A nudge, and lengths that spring to their values.
        "nudge: Some(",
        "b::eased(c, ",
        // The film strip's cells follow scrolling, and the cell a changed
        // position scrolls to nudges.
        "scroll: Some((1.12, 0.6, (0.5, 0.5)))",
        ".within_scroll(",
        "arrival: true",
    ] {
        assert!(ui.contains(expected), "the gallery lacks `{expected}`");
    }
}

/// The generated interface of the hello world with `body` as its window's
/// content.
fn hello_with(name: &str, body: &str) -> String {
    let root = workspace();
    let dir = root.join("target/bern-test").join(name);
    let _ = std::fs::remove_dir_all(&dir);
    let copy = dir.join("source");
    for package in ["hello-core", "hello-protocol", "hello-ui"] {
        let from = root.join("examples/hello").join(package);
        for file in ["Cargo.toml", "src/lib.rs"] {
            let to = copy.join(package).join(file);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(from.join(file), to).unwrap();
        }
    }
    std::fs::copy(
        root.join("examples/hello/Bern.toml"),
        copy.join("Bern.toml"),
    )
    .unwrap();
    std::fs::write(
        copy.join("hello-ui/src/lib.rs"),
        format!(
            r#"use bern::prelude::*;
use hello_protocol::hello;

#[component]
pub fn app(app: hello::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "zh-Hans" => "你好", "en" => "Hello" }}, initial: open, width: 480, height: 320) {{
                {body}
            }}
        }}
    }}
}}
"#
        ),
    )
    .unwrap();
    let config = bern_compiler::config::load(&copy.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out"),
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap()
}

/// A stack that fills only through spacers inside it starts from its own
/// length beside a spacer, so that the spacers give way to what it holds.
#[test]
fn a_spaced_stack_keeps_its_length_beside_a_spacer() {
    let ui = hello_with(
        "gpui-spaced",
        r#"Column {
                    Row {
                        Spacer
                        Column {
                            Row { Spacer Text(content: tr! { "zh-Hans" => "一", "en" => "One" }) Spacer }
                        }
                        Spacer
                    }
                    Row {
                        Column {
                            Row { Spacer Text(content: tr! { "zh-Hans" => "二", "en" => "Two" }) }
                        }
                        Column {
                            Row { Spacer Text(content: tr! { "zh-Hans" => "三", "en" => "Three" }) }
                        }
                    }
                }"#,
    );
    assert_eq!(ui.matches("keep: true").count(), 1, "{ui}");
}

/// A stack of controls in a row too narrow for them keeps its width, while
/// a stack of text gives it up and wraps.
#[test]
fn a_stack_of_controls_does_not_shrink_in_a_row() {
    let ui = hello_with(
        "gpui-firm",
        r#"Row {
                    Stack {
                        IconButton(id: down, icon: "arrow.down.circle", label: tr! { "zh-Hans" => "下载", "en" => "Download" }) => app.wave()
                    }
                    Stack {
                        Text(content: tr! { "zh-Hans" => "一", "en" => "One" })
                    }
                }"#,
    );
    assert_eq!(ui.matches("keep: true").count(), 1, "{ui}");
}

/// Reset is an opt-in mount/key watcher, not an unconditional path clear.
#[test]
fn navigation_reset_is_generated_only_when_requested() {
    use bern_ir::{Binding, Expr, ExprKind, Node, Prop};
    use bern_protocol::{Type, Value};
    let mut app = compile("showcase").1.app;
    let mut navigation = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node
            && element.kind == "Navigation"
        {
            navigation = Some(element.clone());
        }
    });
    let mut navigation = navigation.expect("showcase has typed navigation");
    let (session, field, ty) = app
        .sessions
        .iter()
        .find_map(|session| {
            session
                .fields
                .iter()
                .enumerate()
                .find_map(|(index, field)| {
                    matches!(field.ty, Type::Int | Type::Text | Type::Enum { .. })
                        .then(|| (session.name.clone(), index, field.ty.clone()))
                })
        })
        .expect("showcase has a key-valued session field");
    navigation.id = Some("reset_probe".into());
    // Keep the path's real session and route type while isolating this control.
    navigation.children.clear();
    app.components[0].body = Node::Element(navigation.clone());
    let plain = bern_backend_gpui::Generator::new(&app, "macos").generate(0, "{}");
    let start = plain
        .find("b::navigation(c,")
        .expect("navigation is generated");
    assert!(!plain[..start].contains("b::navigation_reset(c,"));
    for (ty, kind) in [
        (
            Type::Int,
            ExprKind::Literal {
                value: Value::Int(874_125),
            },
        ),
        (
            Type::Text,
            ExprKind::Literal {
                value: Value::Text("reset-key-probe".into()),
            },
        ),
        (
            Type::Enum {
                name: "Page".into(),
            },
            ExprKind::Variant {
                variant: 0,
                fields: vec![],
            },
        ),
        (
            ty,
            ExprKind::Binding {
                binding: Binding::Session {
                    session,
                    field,
                    path: vec![],
                },
            },
        ),
    ] {
        navigation.props.insert(
            "reset".into(),
            Prop::Expr {
                expr: Expr { ty, kind },
            },
        );
        app.components[0].body = Node::Element(navigation.clone());
        let code = bern_backend_gpui::Generator::new(&app, "macos").generate(0, "{}");
        let watch = code
            .find("b::navigation_reset(c,")
            .expect("reset uses mount/change state");
        let navigation = code[watch..].find("b::navigation(c,").unwrap() + watch;
        assert!(
            watch < navigation,
            "the old destination must not be built first"
        );
        assert!(code[watch..navigation].contains("b::navigation_reset(c,"));
    }
}

#[test]
fn button_double_tap_is_an_action_not_visible_content() {
    use bern_ir::Node;
    let mut app = compile("showcase").1.app;
    let mut button = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node
            && element.kind == "Button"
            && element.action.is_some()
        {
            button = Some(element.clone());
        }
    });
    let mut button = button.expect("showcase has an actionable button");
    button.children.clear();
    let mut double = button.clone();
    double.kind = "DoubleTap".into();
    double.props.clear();
    double.id = None;
    button.children.push(Node::Element(double));
    app.components[0].body = Node::Element(button);
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let code = generator.generate(0, "{}");
    assert!(code.contains("double_tap: Some(b::act("));
    assert!(code.contains("b::button(c,"));
    // The marker-only button uses its normal label, not an empty custom row.
    let component = code.split("double_tap: Some(b::act(").next().unwrap();
    assert!(component.ends_with("b::ButtonProps { "));
    assert!(!code.contains("b::double_tap("));
}

#[test]
fn swipe_generates_session_binding_and_separate_commit() {
    use bern_ir::{Node, Prop};
    let mut app = compile("showcase").1.app;
    let mut slider = None;
    let mut button = None;
    let mut active = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node {
            if element.kind == "Switch" {
                active = element.field("value").cloned();
            }
            if element.kind == "Slider" && element.field("value").is_some() {
                slider = Some(element.clone());
            }
            if element.kind == "Button" && element.action.is_some() {
                button = Some(element.clone());
            }
        }
    });
    let button = button.expect("an actionable child");
    let mut swipe = slider.expect("a session-backed slider");
    swipe.kind = "Swipe".into();
    swipe
        .props
        .retain(|name, _| ["id", "label", "value", "min", "max"].contains(&name.as_str()));
    swipe.action = button.action.clone();
    let mut commit = button.clone();
    commit.kind = "OnCommit".into();
    commit.props.clear();
    commit.children.clear();
    commit.id = None;
    swipe.children = vec![Node::Element(button), Node::Element(commit)];
    for horizontal in [false, true] {
        if horizontal {
            swipe.props.insert(
                "axis".into(),
                Prop::Keyword {
                    value: "horizontal".into(),
                },
            );
        }
        app.components[0].body = Node::Element(swipe.clone());
        let code = bern_backend_gpui::Generator::new(&app, "macos").generate(0, "{}");
        assert!(code.contains("b::swipe(c,"));
        assert!(code.contains(&format!(
            "horizontal: {horizontal}, distance: 300.0, track: false, continuous: false, active: None"
        )));
        assert!(code.contains("}, Some(b::act("));
        assert!(!code.contains("b::on_commit("));
    }
    swipe.props.insert(
        "track".into(),
        Prop::Keyword {
            value: "true".into(),
        },
    );
    swipe.props.insert(
        "continuous".into(),
        Prop::Keyword {
            value: "true".into(),
        },
    );
    swipe.props.insert(
        "active".into(),
        Prop::Field {
            field: active.unwrap(),
        },
    );
    app.components[0].body = Node::Element(swipe);
    let check_cfg = TargetConfig {
        name: "gpui_md3e_linux".into(),
        platform: "linux".into(),
        ui: Some("gpui-md3e".into()),
        ..TargetConfig::default()
    };
    let problems = Gpui::MD3E_LINUX.check(&app, &check_cfg);
    assert!(
        !problems.iter().any(|d| d.is_error()),
        "Swipe(track: true) must be accepted by GPUI check: {problems:?}"
    );
    let code = bern_backend_gpui::Generator::new(&app, "macos").generate(0, "{}");
    assert!(
        code.contains("track: true, continuous: true, active: Some(b::Field"),
        "{code}"
    );
}

#[test]
fn brightness_reports_availability_without_setting_the_requested_value() {
    use bern_ir::{Binding, Expr, ExprKind, IfNode, Node, Prop};
    use bern_protocol::Type;
    let mut app = compile("showcase").1.app;
    let mut slider = None;
    let mut available = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node {
            if element.kind == "Slider" && element.field("value").is_some() {
                slider = Some(element.clone());
            }
            if element.kind == "Switch" {
                available = element.field("value").cloned();
            }
        }
    });
    let mut brightness = slider.unwrap();
    brightness.kind = "ScreenBrightness".into();
    brightness.props.retain(|name, _| name == "value");
    brightness.props.insert(
        "available".into(),
        Prop::Field {
            field: available.unwrap(),
        },
    );
    brightness.action = None;
    brightness.children.clear();
    app.components[0].body = Node::If(IfNode {
        branches: vec![(
            Expr {
                ty: Type::Bool,
                kind: ExprKind::Binding {
                    binding: Binding::Window {
                        field: "touch".into(),
                    },
                },
            },
            vec![Node::Element(brightness)],
        )],
        otherwise: vec![],
    });
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let code = generator.generate(0, "{}");
    assert!(code.contains("c.window(\"touch\")"), "{code}");
    let call = code
        .lines()
        .find(|line| line.contains("b::screen_brightness(c,"))
        .unwrap();
    assert_eq!(
        call.matches("b::Field").count(),
        1,
        "only availability may be written: {call}"
    );
}

/// An actionable button of the showcase, without children, and the
/// pointer event of `kind` running its action.
fn button_and_event() -> (
    bern_ir::Application,
    bern_ir::Element,
    impl Fn(&str) -> bern_ir::Node,
) {
    use bern_ir::Node;
    let app = compile("showcase").1.app;
    let mut button = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node
            && element.kind == "Button"
            && element.action.is_some()
        {
            button = Some(element.clone());
        }
    });
    let mut button = button.expect("showcase has an actionable button");
    button.children.clear();
    let template = button.clone();
    let event = move |kind: &str| {
        let mut event = template.clone();
        event.kind = kind.into();
        event.props.clear();
        event.id = None;
        if kind == "ContextMenu" {
            let mut item = template.clone();
            item.kind = "MenuItem".into();
            item.props.retain(|name, _| name == "label");
            event.action = None;
            event.children = vec![Node::Element(item)];
        }
        Node::Element(event)
    };
    (app, button, event)
}

const POINTER_EVENTS: [&str; 4] = ["DoubleTap", "ContextMenu", "WheelUp", "WheelDown"];

/// The generated function of the application's first component.
fn first_component(app: &bern_ir::Application) -> String {
    let code = bern_backend_gpui::Generator::new(app, "macos").generate(0, "{}");
    let start = code
        .find(&format!("pub fn c_{}(", app.components[0].name))
        .unwrap();
    let end = code[start..]
        .find(
            "
}
",
        )
        .unwrap()
        + start;
    code[start..end].to_string()
}

#[test]
fn pointer_events_stand_around_a_video_and_a_stack() {
    use bern_ir::{Node, Prop};
    let (mut app, button, event) = button_and_event();
    let mut video = button.clone();
    video.kind = "Video".into();
    video.id = Some("preview_view".into());
    video.action = None;
    video.props.clear();
    video.props.insert(
        "player".into(),
        Prop::Player {
            id: "preview".into(),
        },
    );
    video.props.insert(
        "controls".into(),
        Prop::Keyword {
            value: "none".into(),
        },
    );
    video.children = POINTER_EVENTS.iter().map(|kind| event(kind)).collect();
    let mut stack = button.clone();
    stack.kind = "Stack".into();
    stack.id = None;
    stack.action = None;
    stack.props.clear();
    stack.children = vec![Node::Element(video)];
    stack
        .children
        .extend(POINTER_EVENTS.iter().map(|kind| event(kind)));
    app.components[0].body = Node::Element(stack);
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let problems = generator.check();
    assert!(
        !problems.iter().any(|problem| POINTER_EVENTS
            .iter()
            .chain(["MenuItem"].iter())
            .any(|kind| problem.message.contains(kind))),
        "{problems:?}"
    );
    let code = first_component(&app);
    assert_eq!(code.matches("b::pointer_events(c,").count(), 2, "{code}");
    assert_eq!(
        code.matches("b::PointerEvents { double_tap: Some(b::act(")
            .count(),
        2
    );
    assert_eq!(code.matches("wheel_up: Some(b::act(").count(), 2);
    assert_eq!(code.matches("wheel_down: Some(b::act(").count(), 2);
    assert_eq!(code.matches("b::menu_item(c,").count(), 2);
    // The stack's events stand around the stack, whose only layer is the
    // video with its own: no event is a layer.
    let outer = code.find("b::pointer_events(c,").unwrap();
    let stack = code.find("b::stack(c,").unwrap();
    let inner = code[stack..].find("b::pointer_events(c,").unwrap() + stack;
    let video = code.find("b::video(c,").unwrap();
    assert!(outer < stack && stack < inner && inner < video, "{code}");
    assert_eq!(
        code.matches("v.push(").count() - code.matches("v.push(b::menu_item(").count(),
        1,
        "{code}"
    );
    assert!(!code.contains("b::context_menu(c,"));
}

#[test]
fn a_button_turns_the_wheel_beside_its_own_events() {
    use bern_ir::Node;
    let (mut app, mut button, event) = button_and_event();
    button.children = vec![event("DoubleTap"), event("WheelUp"), event("WheelDown")];
    app.components[0].body = Node::Element(button);
    let code = first_component(&app);
    // Its own double click stays the button's; the wheel stands around it.
    assert!(code.contains("b::ButtonProps { double_tap: Some(b::act("));
    assert!(
        code.contains("b::PointerEvents { double_tap: None, wheel_up: Some(b::act("),
        "{code}"
    );
    assert!(code.contains("}, None, b::button(c,"), "{code}");
    // Wheel turns are no content: the button keeps its label.
    assert!(code.contains("b::button(c,"));
    assert!(!code.contains("b::button_with(c,"));
}

#[test]
fn a_slider_reports_where_the_pointer_hovers() {
    use bern_ir::{Node, Prop};
    let mut app = compile("showcase").1.app;
    let mut slider = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node
            && element.kind == "Slider"
            && element.field("value").is_some()
        {
            slider = Some(element.clone());
        }
    });
    let mut slider = slider.expect("a session-backed slider");
    app.components[0].body = Node::Element(slider.clone());
    let plain = bern_backend_gpui::Generator::new(&app, "macos").generate(0, "{}");
    // The showcase has diagnostics of its own elsewhere; hover adds none.
    let before = bern_backend_gpui::Generator::new(&app, "macos").check();
    assert!(
        plain.contains("max_icon: None, hover: None, vertical: false }"),
        "{plain}"
    );
    let field = slider.field("value").unwrap().clone();
    slider.props.insert("hover".into(), Prop::Field { field });
    app.components[0].body = Node::Element(slider);
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let problems = generator.check();
    assert_eq!(problems.len(), before.len(), "{problems:?}");
    let code = generator.generate(0, "{}");
    assert!(code.contains(", hover: Some(b::Field {"), "{code}");
}

#[test]
fn declarations_read_player_state_from_the_runtime() {
    use bern_ir::{Binding, Expr, ExprKind, IfNode, Node};
    use bern_protocol::Type;
    let (mut app, button, _) = button_and_event();
    app.components[0].body = Node::Element(button.clone());
    let before = bern_backend_gpui::Generator::new(&app, "macos").check();
    let read = |field: &str, ty: Type| Expr {
        ty,
        kind: ExprKind::Binding {
            binding: Binding::Player {
                player: "preview".into(),
                field: field.into(),
            },
        },
    };
    app.components[0].body = Node::If(IfNode {
        branches: vec![
            (
                read("playing", Type::Bool),
                vec![Node::Element(button.clone())],
            ),
            (read("buffering", Type::Bool), vec![Node::Element(button)]),
        ],
        otherwise: vec![],
    });
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let problems = generator.check();
    assert_eq!(problems.len(), before.len(), "{problems:?}");
    let code = first_component(&app);
    assert!(
        code.contains("c.player(\"preview\", \"playing\")"),
        "{code}"
    );
    assert!(
        code.contains("c.player(\"preview\", \"buffering\")"),
        "{code}"
    );
}

#[test]
fn the_target_lists_pointer_events_and_player_state() {
    use bern_target_api::feature;
    for target in [Gpui::MACOS, Gpui::WINDOWS, Gpui::LINUX] {
        let features = target.descriptor().features;
        for wanted in [
            feature::POINTER_EVENTS,
            feature::WHEEL,
            feature::HOVER,
            feature::SLIDER_HOVER,
            feature::PLAYER_STATE,
        ] {
            assert!(features.contains(&wanted), "{wanted}");
        }
        assert!(target.descriptor().components.contains(&"WheelUp"));
        assert!(target.descriptor().components.contains(&"WheelDown"));
        assert!(target.descriptor().components.contains(&"Hover"));
        assert!(target.descriptor().components.contains(&"ColorPicker"));
    }
}

#[test]
fn hover_state_and_button_window_drag_generate_in_gpui() {
    use bern_ir::{Expr, ExprKind, FieldRef, Node, Prop, SessionDef, SessionFieldDef};
    use bern_protocol::{Type, Value};

    let (mut app, mut button, event) = button_and_event();
    app.sessions.push(SessionDef {
        name: "HoverDraft".into(),
        fields: vec![SessionFieldDef {
            name: "hovered".into(),
            ty: Type::Bool,
            initial: Value::Bool(false),
        }],
    });
    let field = FieldRef {
        session: "HoverDraft".into(),
        field: 0,
        ty: Type::Bool,
    };

    let mut hover_only = match event("Hover") {
        Node::Element(el) => el,
        _ => unreachable!(),
    };
    hover_only.action = None;
    hover_only.props.insert(
        "hovered".into(),
        Prop::Field {
            field: field.clone(),
        },
    );

    let mut hover_combo = match event("Hover") {
        Node::Element(el) => el,
        _ => unreachable!(),
    };
    hover_combo
        .props
        .insert("hovered".into(), Prop::Field { field });
    hover_combo
        .props
        .insert("delay".into(), Prop::Number { value: 0.4 });

    let mut plain_button = button.clone();
    plain_button.id = Some("plain".into());
    button.id = Some("drag_surface".into());
    button.props.insert(
        "window_drag".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    button.children = vec![event("DoubleTap"), Node::Element(hover_only)];

    let stack = bern_ir::Element {
        kind: "Stack".into(),
        path: "page/0".into(),
        id: None,
        props: Default::default(),
        children: vec![
            Node::Element(hover_combo),
            Node::Element(button),
            Node::Element(plain_button),
        ],
        action: None,
        template: None,
        skeleton: None,
        source: bern_ir::SourceLocation {
            file: "test.rs".into(),
            line: 1,
            column: 1,
        },
    };
    app.components[0].body = Node::Element(stack);
    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let code = generator.generate(0, "{}");
    assert!(
        code.contains("hover: None, hover_state: Some(b::Field {"),
        "{code}"
    );
    assert!(
        code.contains("0.4)), hover_state: Some(b::Field {"),
        "{code}"
    );
    assert!(
        code.contains("window_drag: rt::truthy(&bern_ffi::protocol::Value::Bool(true))"),
        "{code}"
    );
    assert!(code.contains("window_drag: false"), "{code}");
}

#[test]
fn utility_overlay_window_and_color_picker_generate_without_errors() {
    let protocol = r#"
#[bern::protocol(namespace = "palette", version = 1)]
pub mod palette {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub color: i64,
    }

    #[commands]
    pub trait Commands {
        fn set_color(&mut self, color: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use palette_protocol::palette;

#[bern::session]
pub struct Draft {
    pub picked: f64,
}

#[component]
pub fn tool_view(app: palette::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(gap: 8) {
            ColorPicker(id: swatch, label: tr! { "en" => "Color" }, current: app.color) => app.set_color(app.color)
            ColorPicker(id: local, label: tr! { "en" => "Draft" }, value: draft.picked)
        }
    }
}

#[component]
pub fn app(app: palette::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Hello" })
            }
            Window(id: tool, title: tr! { "en" => "Tool" }, initial: closed, role: utility, overlay: "lyrics", width: 280, height: 320) {
                tool_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-utility-color-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("palette-protocol", protocol),
        ("palette-ui", ui),
        ("palette-core", ""),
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
id = "util"
bundle_id = "dev.bern.util"
version = "0.1.0"
name = { "en" = "Util" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "palette-protocol"
source = "palette-protocol/src/lib.rs"

[engine]
package = "palette-core"
type = "palette_core::Engine"

[ui]
package = "palette-ui"
sources = ["palette-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &compiled.app,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let generated = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(generated.contains("b::color_picker("), "{generated}");
    assert!(generated.contains("utility: true"), "{generated}");
    assert!(
        generated.contains("overlay: Some(\"lyrics\")"),
        "{generated}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_checked_popover_shape_opacity_saturation_color_and_sidebar_collapsed_generate() {
    let protocol = r#"
#[bern::protocol(namespace = "controls", version = 1)]
pub mod controls {
    use bern::prelude::*;

    #[value]
    pub enum Section {
        #[label(tr! { "en" => "Home" })]
        Home,
        #[label(tr! { "en" => "Library" })]
        Library,
    }

    #[state]
    pub struct State {
        pub active: bool,
        pub amount: f64,
    }

    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use controls_protocol::controls::{self, Section};

#[bern::session]
pub struct Draft {
    pub tab: Section,
    pub collapsed: bool,
    pub picture: MediaSource,
}

#[component]
pub fn main_view(app: controls::Client, #[session] draft: Draft) -> impl View {
    ui! {
        SplitView {
            Sidebar(selection: draft.tab, collapsed: draft.collapsed) {
                SidebarItem(value: Section::Home, label: tr! { "en" => "Home" })
                SidebarItem(value: Section::Library, label: tr! { "en" => "Library" })
            }
            Detail {
                Column(opacity: app.amount, animate: smooth, tint: status.warning) {
                    Menu(id: sort, label: tr! { "en" => "Sort" }) {
                        MenuItem(id: opt, label: tr! { "en" => "Active" }, checked: app.active) => app.toggle()
                    }
                    PopoverButton(id: pop, label: tr! { "en" => "Filter" }, icon: "slider.horizontal.3", shape: capsule, height: 32) {
                        Text(content: tr! { "en" => "Filter body" })
                    }
                    Label(title: tr! { "en" => "OK" }, icon: "checkmark.circle.fill", color: status.success)
                    IconButton(id: fav, icon: "heart.fill", label: tr! { "en" => "Like" }, color: status.error) => app.toggle()
                    Button(id: visit, label: tr! { "en" => "Visit" }, cursor: pointer) => app.toggle()
                    Shortcut(key: "right", enabled: app.active, quiet: true) => app.toggle()
                    Shortcut(key: "space", quiet: false) => app.toggle()
                    Image(source: draft.picture, width: 120, height: 80, saturation: app.amount, animate: smooth)
                }
                DetailFooter {
                    Text(content: tr! { "en" => "Now playing" })
                }
            }
        }
    }
}

#[component]
pub fn app(app: controls::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir =
        std::env::temp_dir().join(format!("bern-gpui-controls-sidebar-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("controls-protocol", protocol),
        ("controls-ui", ui),
        ("controls-core", ""),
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
        "[app]\nid = \"controls\"\nbundle_id = \"dev.bern.controls\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Controls\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"controls-protocol\"\nsource = \"controls-protocol/src/lib.rs\"\n[engine]\npackage = \"controls-core\"\ntype = \"controls_core::Engine\"\n[ui]\npackage = \"controls-ui\"\nsources = [\"controls-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\nui = \"gpui\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = Gpui::MACOS.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &compiled.app,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let generated = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    for expected in [
        "b::split_view(c, Some(b::Field {",
        ".with_tint(\"status.warning\")",
        "opacity: Some(b::eased(",
        "b::menu_item(c, \"opt\",",
        "shape: b::Shape::Capsule, height: Some(32.0)",
        "Some(\"status.success\")",
        "color: Some(\"status.error\")",
        "cursor: Some(\"pointer\")",
        "b::shortcut(c, b::ShortcutProps { key: \"right\".to_string(),",
        "quiet: true, hold: None, hold_after: 0.3 }, Some(",
        "b::shortcut(c, b::ShortcutProps { key: \"space\".to_string(), enabled: true, quiet: false, hold: None, hold_after: 0.3 }, Some(",
        "b::image_url(c, rt::url(",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_controls_and_app_icons_generate_for_gpui() {
    let protocol = r#"
#[bern::protocol(namespace = "player", version = 1)]
pub mod player {
    use bern::prelude::*;

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "Fit" })]
        Fit,
        #[label(tr! { "en" => "Fill" })]
        Fill,
    }

    #[value]
    pub struct TrackItem {
        pub id: String,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub volume: f64,
        pub muted: bool,
        pub tags: Vec<String>,
        pub queue: Vec<TrackItem>,
        pub hint_key: String,
    }

    #[commands]
    pub trait Commands {
        fn set_volume(&mut self, volume: f64) -> Result<(), CommandError>;
        fn toggle_mute(&mut self, muted: bool) -> Result<(), CommandError>;
        fn seek_step(&mut self) -> Result<(), CommandError>;
        fn move_item(&mut self, from: i64, to: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use player_protocol::player::{self, Mode};

style! {
    Stack.framed {
        border: border(control.border, width: 1),
        corner: 8,
    }
    Switch.accent_knob {
        foreground: accent,
    }
}

#[bern::session]
pub struct Draft {
    pub mode: Mode,
    pub boosting: bool,
    pub from_idx: i64,
    pub to_idx: i64,
}

#[component]
pub fn player_bar(app: player::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Stack(variant: framed, idle_area: 2.0) {
            NativeView(id: canvas, label: tr! { "en" => "Canvas" }, gpui: "canvas.rs") {
                NativeValue(name: tags, value: app.tags)
                NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.seek_step()
                Fallback {
                    Text(content: tr! { "en" => "Video" })
                }
            }
            Row(gap: 8) {
                Tooltip(content: tr! { "en" => "Play" }, keys: app.hint_key, placement: above) {
                    IconButton(id: play, icon: "icons/play.svg", label: tr! { "en" => "Play" }) => app.seek_step()
                }
                PopoverButton(id: vol_pop, label: tr! { "en" => "Volume" }, icon: "plus.circle", placement: above) {
                    Slider(
                        id: vol,
                        label: tr! { "en" => "Volume" },
                        label_hidden: true,
                        current: app.volume,
                        min: 0.0,
                        max: 1.0,
                        axis: vertical
                    ) => app.set_volume(app.volume)
                }
                Menu(id: speed_menu, label: tr! { "en" => "Speed" }, style: icon, bold: true, placement: above) {
                    MenuItem(id: fast, label: tr! { "en" => "2x" }, icon: "arrow.uturn.backward") => app.seek_step()
                }
                Switch(id: mute_sw, label: tr! { "en" => "Mute" }, checked: app.muted, variant: accent_knob) => app.toggle_mute(app.muted)
                Picker(id: mode_seg, label: tr! { "en" => "Mode" }, value: draft.mode, style: segmented, shape: capsule, height: 28)
                Picker(id: mode_chips, label: tr! { "en" => "Chips" }, value: draft.mode, style: chips, shape: capsule)
                LanguagePicker(id: lang, label: tr! { "en" => "Language" })
                Reorderable(
                    id: queue,
                    label: tr! { "en" => "Queue" },
                    items: app.queue,
                    key: id,
                    move_from: draft.from_idx,
                    move_to: draft.to_idx,
                    move_buttons: false
                ) |item| {
                    Text(content: item.title)
                    Spacer
                    Label(title: tr! { "en" => "Drag" }, icon: "line.3.horizontal", display: icon)
                } => app.move_item(draft.from_idx, draft.to_idx)
                Shortcut(key: "right", hold: draft.boosting, hold_after: 0.25, quiet: true) => app.seek_step()
            }
        }
    }
}

#[component]
pub fn app(app: player::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Player" }, initial: open, idle_after: 3.0) {
                player_bar(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir =
        std::env::temp_dir().join(format!("bern-gpui-player-controls-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("player-protocol", protocol),
        ("player-ui", ui),
        ("player-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(dir.join("player-ui/src/canvas.rs"), "pub fn render() {}\n").unwrap();
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(
        dir.join("icons/play.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M8 5v14l11-7z"/></svg>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "player"
bundle_id = "dev.bern.player"
version = "0.1.0"
name = { "en" = "Player" }

[languages]
supported = ["en"]
default = "en"

[resources]
paths = ["icons/play.svg"]

[protocol]
package = "player-protocol"
source = "player-protocol/src/lib.rs"

[engine]
package = "player-core"
type = "player_core::Engine"

[ui]
package = "player-ui"
sources = ["player-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let target = config.targets.first().unwrap().clone();
    let problems = Gpui::MACOS.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &compiled.app,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let generated = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    for expected in [
        "b::idle_area(c, \"0#idle\", 2.0",
        "b::native_host(c,",
        "b::Grow { flex: true, width: true, height: false, keep: false }",
        "b::tooltip(c, \"0.1.0\", b::TooltipProps {",
        "placement: Some(\"above\")",
        "vertical: true",
        "bold: true",
        "look: Some(&STYLE_2)",
        "b::PickerStyle::Chips",
        "b::language_picker(c,",
        "b::reorderable(c, \"queue\",",
        "move_buttons: false",
        "hold_after: 0.25",
        "border: Some((b::Color::Role(\"control.border\"), 1.0))",
        "pub tags: Vec<String>",
        "\"icons/play.svg\"",
        "\"line.3.horizontal\"",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gallery_passes_gpui_check_and_generates_parity_widgets() {
    let root = workspace();
    let (config, compiled) = compile("gallery");
    let target = gpui_macos();
    let problems = Gpui::MACOS.check(&compiled.app, &target);
    assert!(problems.is_empty(), "gallery check failed: {problems:?}");
    let output = root.join("target/bern-test/gpui-gallery");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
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
    };
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let ui = files
        .iter()
        .find(|f| f.path == Path::new("app/src/ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    for expected in [
        "b::table(c,",
        "b::text_input_controlled(c,",
        "b::sidebar_selection(c,",
        "b::drop_area(c,",
        "c.in_section(true)",
    ] {
        assert!(
            ui.contains(expected),
            "missing `{expected}` in gallery ui.rs"
        );
    }
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn status_item_login_switch_webpage_palette_and_package_generate() {
    let root = workspace();
    let dir = root.join("target/bern-test/gpui-parity-features");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "parity", version = 1)]
pub mod parity {
    use bern::prelude::*;

    #[state]
    pub struct State {
        #[content]
        pub palette: String,
        #[content]
        pub page_url: String,
        #[content]
        pub close_sel: String,
        #[content]
        pub note: String,
        pub show_tray: bool,
    }

    #[commands]
    pub trait Commands {
        fn set_note(&mut self, text: String) -> Result<(), CommandError>;
        fn close_web(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use parity_protocol::parity;

#[bern::session]
pub struct Draft {
    pub show_inspector: bool,
    pub clipboard: String,
    pub dirty: bool,
}

#[component]
pub fn main_view(app: parity::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(idle_area: 5) {
            WindowButtons(edge: leading)
            Switch(id: login, label: tr! { "en" => "Open at Login" }, login_item: true)
            Button(id: paste_btn, label: tr! { "en" => "Paste" }, paste: draft.clipboard) => app.set_note(draft.clipboard)
            TextInput(id: ctrl_in, label: tr! { "en" => "Note" }, current: app.note) => app.set_note(app.note)
            Marquee(duration: 8) {
                Text(content: tr! { "en" => "Scrolling" })
            }
            List {
                Text(content: tr! { "en" => "Row 1" })
            }
            WebPage(url: app.page_url, content_mode: mobile, close_on: app.close_sel, label: tr! { "en" => "Browser" }) => app.close_web()
            Inspector(presented: draft.show_inspector, width: 260) {
                Text(content: tr! { "en" => "Details" })
            }
        }
    }
}

#[component]
pub fn windows(app: parity::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, palette: app.palette) {
            StatusItem(icon: "star", label: tr! { "en" => "Parity" }, login_item: true, shown: app.show_tray) {
                CommandItem(id: close_w, label: tr! { "en" => "Close Web" }) => app.close_web()
            }
            Window(id: main, title: tr! { "en" => "Main" }, initial: open, confirm_close: draft.dirty, close_message: tr! { "en" => "Unsaved" }) {
                main_view(app: app)
            }
            Window(id: settings, title: tr! { "en" => "Settings" }, role: settings, initial: closed) {
                Text(content: tr! { "en" => "Settings" })
            }
            Window(id: confirm, title: tr! { "en" => "Confirm" }, role: dialog, initial: closed) {
                Text(content: tr! { "en" => "Modal" })
            }
        }
    }
}
"#;
    for (package, source) in [
        ("parity-protocol", protocol),
        ("parity-ui", ui),
        ("parity-core", "pub struct Engine;\n"),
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
        r#"[app]
id = "parity"
bundle_id = "dev.bern.parity"
version = "1.2.3"
name = { "en" = "Parity" }

[languages]
default = "en"
supported = ["en"]

[protocol]
package = "parity-protocol"
source = "parity-protocol/src/lib.rs"

[engine]
package = "parity-core"
type = "parity_core::Engine"

[ui]
package = "parity-ui"
sources = ["parity-ui/src/lib.rs"]
root = "windows"

[targets.gpui_macos]
platform = "macos"
ui = "gpui"
channels = ["ipc"]

[targets.gpui_windows]
platform = "windows"
ui = "gpui"
channels = ["ipc"]

[targets.gpui_linux]
platform = "linux"
ui = "gpui"
channels = ["ipc"]
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|e| panic!("{e:?}"));
    for (gpui, name) in [
        (&Gpui::MACOS, "gpui_macos"),
        (&Gpui::WINDOWS, "gpui_windows"),
        (&Gpui::LINUX, "gpui_linux"),
    ] {
        let target = config
            .targets
            .iter()
            .find(|t| t.name == name)
            .unwrap()
            .clone();
        let problems = gpui.check(&compiled.app, &target);
        let errors: Vec<_> = problems.iter().filter(|d| d.is_error()).collect();
        assert!(errors.is_empty(), "{name} check errors: {errors:?}");
        if name == "gpui_macos" {
            assert!(problems.is_empty(), "{name} check warnings: {problems:?}");
        } else {
            assert_eq!(
                problems.len(),
                1,
                "{name} expected web_content_mode warning: {problems:?}"
            );
        }
        let output = dir.join(format!("out-{name}"));
        let ctx = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: output.clone(),
            target,
            protocol_package: config.protocol_package.name.clone(),
            protocol_path: config.protocol_package.dir.clone(),
            protocol_module: compiled.protocol_module.clone(),
            engine_package: config.engine_package.name.clone(),
            engine_path: config.engine_package.dir.clone(),
            engine_type: config.engine_type.clone(),
            modules: Vec::new(),
            framework: Framework::Path(root.join("crates")),
            release: true,
        };
        let files = gpui.generate(&compiled.app, &ctx).unwrap();
        let ui = files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .unwrap();
        for expected in [
            "fn window_palette(c: &b::Ctx) -> String",
            "fn status_menu(c: &b::Ctx, m: &mut b::StatusMenu)",
            "status_item: Some(b::StatusItemDef {",
            "source: None, template: None, title: None, panel: None",
            "b::login_model()",
            "b::web_page(c,",
            "b::WebPageProps {",
            "content_mode: \"mobile\"",
            "b::inspector(c,",
            "b::marquee(c,",
            "b::list(c,",
            "b::window_buttons(c, false)",
            "b::idle_area(c, \"0#idle\", 5.0,",
            "settings: true",
            "dialog: true",
            "window_main_close",
        ] {
            assert!(ui.contains(expected), "{name}: missing `{expected}`:\n{ui}");
        }
        // Verify Target::package() builds a valid packaging plan for each platform.
        std::fs::create_dir_all(output.join("Parity/resources")).unwrap();
        std::fs::write(output.join("Parity/parity"), b"").unwrap();
        std::fs::create_dir_all(output.join("bin")).unwrap();
        let pkg = gpui
            .package(&compiled.app, &ctx, &bern_target_api::Signing::default())
            .unwrap();
        assert!(!pkg.products.is_empty(), "{name}: no package products");
        assert!(!pkg.steps.is_empty(), "{name}: no package steps");
    }
    // macOS notarization without signing identity must fail cleanly.
    let mac_target = config
        .targets
        .iter()
        .find(|t| t.name == "gpui_macos")
        .unwrap()
        .clone();
    let mac_ctx = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out-gpui_macos"),
        target: mac_target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: true,
    };
    let bad_signing = bern_target_api::Signing {
        macos_notary_profile: Some("profile".into()),
        ..Default::default()
    };
    assert!(
        Gpui::MACOS
            .package(&compiled.app, &mac_ctx, &bad_signing)
            .is_err()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hover_image_placeholder_and_lazy_row_generate_for_gpui() {
    let protocol = r#"
#[bern::protocol(namespace = "items", version = 1)]
pub mod items {
    use bern::prelude::*;

    #[value]
    pub enum Route {
        Detail,
    }

    #[value]
    pub struct Entry {
        pub id: String,
        pub cover: MediaSource,
    }

    #[state]
    pub struct State {
        pub entries: Vec<Entry>,
        pub hovered: i64,
    }

    #[commands]
    pub trait Commands {
        fn on_hover(&mut self, n: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use items_protocol::items::{self, Route};

#[bern::session]
pub struct Draft {
    pub nav_path: Vec<Route>,
}

#[component]
pub fn app(app: items::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Items" }, initial: open) {
                Navigation(path: draft.nav_path) {
                    Column {
                        NavLink(id: item_link, route: Route::Detail) {
                            Text(content: tr! { "en" => "Item" })
                            Hover(delay: 0.25) => app.on_hover(1)
                        }
                        ScrollView(axis: horizontal) {
                            Row(gap: 12) {
                                ForEach(items: app.entries, key: id) |entry| {
                                    Image(source: entry.cover, width: 200, height: 120) {
                                        Skeleton(width: 200, height: 120)
                                        Hover(delay: 0.1) => app.on_hover(2)
                                    }
                                }
                            }
                        }
                    }
                    Destination |route| {
                        Text(content: tr! { "en" => "Detail" })
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-hover-lazy-row-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("items-protocol", protocol),
        ("items-ui", ui),
        ("items-core", ""),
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
id = "items"
bundle_id = "dev.bern.items"
version = "0.1.0"
name = { "en" = "Items" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "items-protocol"
source = "items-protocol/src/lib.rs"

[engine]
package = "items-core"
type = "items_core::Engine"

[ui]
package = "items-ui"
sources = ["items-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&styled, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &styled,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let code = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(
        code.contains("hover: Some((b::act(|c: &b::Ctx| { b::dispatch(c, 0, vec![bern_ffi::protocol::Value::Int(1)]);  }), 0.25))"),
        "{code}"
    );
    assert!(
        code.contains("hover: Some((b::act(|c: &b::Ctx| { b::dispatch(c, 0, vec![bern_ffi::protocol::Value::Int(2)]);  }), 0.1))"),
        "{code}"
    );
    assert!(code.contains("b::nav_link(c,"), "{code}");
    assert!(code.contains("b::lazy_row(c,"), "{code}");
    assert!(code.contains("b::image_url(c, rt::url("), "{code}");
    assert!(code.contains("b::skeleton(c,"), "{code}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scroll_view_passes_page_wheel_and_drag_scroll_props() {
    let protocol = r#"
#[bern::protocol(namespace = "shelf", version = 1)]
pub mod shelf {
    use bern::prelude::*;

    #[value]
    pub struct Card {
        pub id: i64,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub cards: Vec<Card>,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use shelf_protocol::shelf;

#[bern::session]
pub struct Draft {
    pub page: i64,
    pub current: i64,
    pub browsing: bool,
}

#[component]
pub fn app(app: shelf::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Shelf" }, initial: open) {
                Column {
                    Button(id: next_page, label: tr! { "en" => "Next" }) => draft.page.add(1)
                    ScrollView(
                        axis: horizontal,
                        snap: start,
                        position: draft.current,
                        browsing: draft.browsing,
                        page: draft.page,
                        wheel: cross,
                        drag_scroll: true,
                    ) {
                        Row(gap: 12) {
                            ForEach(items: app.cards, key: id) |card| {
                                Text(content: card.title)
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-gpui-scroll-page-wheel-drag-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("shelf-protocol", protocol),
        ("shelf-ui", ui),
        ("shelf-core", ""),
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
id = "shelf"
bundle_id = "dev.bern.shelf"
version = "0.1.0"
name = { "en" = "Shelf" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "shelf-protocol"
source = "shelf-protocol/src/lib.rs"

[engine]
package = "shelf-core"
type = "shelf_core::Engine"

[ui]
package = "shelf-ui"
sources = ["shelf-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&styled, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &styled,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let code = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(code.contains("b::scroll_view("), "{code}");
    assert!(
        code.contains("page: Some(b::Field { session: 0, field: 0 })"),
        "{code}"
    );
    assert!(code.contains("cross_wheel: true"), "{code}");
    assert!(
        code.contains("drag_scroll: rt::truthy(&bern_ffi::protocol::Value::Bool(true))"),
        "{code}"
    );
    assert!(
        code.contains("b::session_add(c, b::Field { session: 0, field: 0 }, bern_ffi::protocol::Value::Int(1))"),
        "{code}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scroll_view_generates_scroll_to_and_scroll_key() {
    let protocol = r#"
#[bern::protocol(namespace = "list", version = 1)]
pub mod list {
    use bern::prelude::*;

    #[value]
    pub struct RowItem {
        pub id: i64,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub rows: Vec<RowItem>,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use list_protocol::list;

#[bern::session]
pub struct ListDraft {
    pub target: i64,
    pub tick: i64,
}

#[component]
pub fn app(app: list::Client, windows: AppWindows, #[session] draft: ListDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "List" }, initial: open) {
                Column {
                    IconButton(id: locate, icon: "scope", label: tr! { "en" => "Locate" }) => draft.tick.add(1)
                    ScrollView(
                        restore_key: "rows",
                        scroll_to: draft.target,
                        scroll_key: draft.tick,
                        anchor: 0.35,
                        arrival: nudge,
                    ) {
                        Column(gap: 8) {
                            ForEach(items: app.rows, key: id) |row| {
                                Text(content: row.title)
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-scroll-to-key-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("list-protocol", protocol),
        ("list-ui", ui),
        ("list-core", ""),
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
id = "list"
bundle_id = "dev.bern.list"
version = "0.1.0"
name = { "en" = "List" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "list-protocol"
source = "list-protocol/src/lib.rs"

[engine]
package = "list-core"
type = "list_core::Engine"

[ui]
package = "list-ui"
sources = ["list-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&styled, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &styled,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let code = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(code.contains("b::scroll_view("), "{code}");
    assert!(code.contains("scroll_to: Some(c.session(0, 0))"), "{code}");
    assert!(code.contains("scroll_key: Some(c.session(0, 1))"), "{code}");
    assert!(code.contains("anchor: Some(0.35)"), "{code}");
    assert!(code.contains("arrival: true"), "{code}");
    assert!(code.contains("position: None"), "{code}");
    assert!(code.contains("restore_key: Some("), "{code}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn floating_tool_window_drag_area_hide_on_deactivate_and_multi_generate_for_gpui() {
    let protocol = r#"
#[bern::protocol(namespace = "tool", version = 1)]
pub mod tool {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub auto_hide: bool,
        #[content]
        pub active_key: String,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use tool_protocol::tool;

#[component]
pub fn app(app: tool::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column {
                    Button(id: open_tool, label: tr! { "en" => "Open" }) => windows.tool.open(app.active_key)
                    Button(id: focus_tool, label: tr! { "en" => "Focus" }) => windows.tool.activate("inspector")
                    Button(id: fs_tool, label: tr! { "en" => "Full" }) => windows.tool.toggle_fullscreen("inspector")
                    Button(id: focus_main, label: tr! { "en" => "Main" }) => windows.main.activate()
                }
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                chrome: borderless,
                role: utility,
                no_activate: true,
                hide_on_deactivate: app.auto_hide,
                snap_to_edges: app.auto_hide,
                multi: true
            ) {
                tool_view(windows: windows)
            }
        }
    }
}

#[component]
pub fn tool_view(windows: AppWindows) -> impl View {
    ui! {
        WindowDragArea {
            Row {
                Text(content: window.key)
                Button(id: close_self, label: tr! { "en" => "Close" }) => windows.tool.close(window.key)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-multi-drag-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("tool-protocol", protocol),
        ("tool-ui", ui),
        ("tool-core", ""),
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
id = "tool"
bundle_id = "dev.bern.tool"
version = "0.1.0"
name = { "en" = "Tool" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "tool-protocol"
source = "tool-protocol/src/lib.rs"

[engine]
package = "tool-core"
type = "tool_core::Engine"

[ui]
package = "tool-ui"
sources = ["tool-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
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
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&styled, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &styled,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let code = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    for expected in [
        "b::window_drag_area(c,",
        "c.window(\"key\")",
        "b::window_command_keyed(c, b::WindowOp::Open, \"tool\", rt::plain(&c.engine(1)))",
        "b::window_command_keyed(c, b::WindowOp::Open, \"tool\", rt::plain(&bern_ffi::protocol::Value::Text(\"inspector\".into())))",
        "b::window_command_keyed(c, b::WindowOp::ToggleFullscreen, \"tool\", rt::plain(&bern_ffi::protocol::Value::Text(\"inspector\".into())))",
        "b::window_command(c, b::WindowOp::Open, \"main\")",
        "b::window_command_keyed(c, b::WindowOp::Close, \"tool\", rt::plain(&c.window(\"key\")))",
        "pub(crate) fn window_tool_hide_on_deactivate(c: &b::Ctx) -> bool",
        "pub(crate) fn window_tool_snap_to_edges(c: &b::Ctx) -> bool",
        "has_drag_area: true, hide_on_deactivate: Some(window_tool_hide_on_deactivate), snap_to_edges: Some(window_tool_snap_to_edges), no_activate: true, multi: true",
        "has_drag_area: false, hide_on_deactivate: None, snap_to_edges: None, no_activate: false, multi: false",
    ] {
        assert!(
            code.contains(expected),
            "GPUI floating tool / multi-window generation lacks `{expected}`:\n{code}"
        );
    }
    let gpui_native = include_str!("../../bern-gpui/src/native.rs");
    let gpui_windows = include_str!("../../bern-gpui/src/windows.rs");
    for expected in [
        "RawWindowHandle::Xcb(w), RawDisplayHandle::Xcb(d)",
        "OnceLock<Option<XcbFns>>",
        "libxcb.so.1",
        "libxcb-randr.so.0",
        "xcb_configure_window",
        "libc::free(self.0.cast())",
    ] {
        assert!(
            gpui_native.contains(expected),
            "bern-gpui native.rs missing XCB edge-snap guard `{expected}`"
        );
    }
    assert!(
        gpui_windows.contains("last_window_bounds")
            && gpui_windows.contains("origin != prev_origin && cur_size == prev_size"),
        "bern-gpui windows.rs must gate edge snapping to pure move events"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gpui_md3e_is_chosen_only_by_name() {
    let mut registry = Registry::new();
    registry.register(Box::new(Gpui::MACOS));
    registry.register(Box::new(Gpui::WINDOWS));
    registry.register(Box::new(Gpui::LINUX));
    registry.register(Box::new(Gpui::MD3E_MACOS));
    registry.register(Box::new(Gpui::MD3E_WINDOWS));
    registry.register(Box::new(Gpui::MD3E_LINUX));
    for (platform, id) in [
        ("macos", "gpui-md3e-macos"),
        ("windows", "gpui-md3e-windows"),
        ("linux", "gpui-md3e-linux"),
    ] {
        let config = TargetConfig {
            name: format!("md3e_{platform}"),
            platform: platform.into(),
            ui: Some("gpui-md3e".into()),
            ..TargetConfig::default()
        };
        let resolved = registry.resolve(&config).unwrap();
        assert_eq!(resolved.descriptor().id, id);
        assert_eq!(resolved.descriptor().ui, "gpui-md3e");

        let plain = TargetConfig {
            ui: Some("gpui".into()),
            ..config.clone()
        };
        let plain_resolved = registry.resolve(&plain).unwrap();
        assert_eq!(plain_resolved.descriptor().id, format!("gpui-{platform}"));
        assert_eq!(plain_resolved.descriptor().ui, "gpui");

        let default = TargetConfig { ui: None, ..config };
        assert!(registry.resolve(&default).is_err());
    }
}

#[test]
fn gpui_md3e_generates_md3e_feature_isolated_target_dir_and_eject() {
    let root = workspace();
    let (config, compiled) = compile("hello");
    for (target, platform, id) in [
        (&Gpui::MD3E_MACOS, "macos", "gpui-md3e-macos"),
        (&Gpui::MD3E_WINDOWS, "windows", "gpui-md3e-windows"),
        (&Gpui::MD3E_LINUX, "linux", "gpui-md3e-linux"),
    ] {
        let cfg = TargetConfig {
            name: format!("gpui_md3e_{platform}"),
            platform: platform.into(),
            ui: Some("gpui-md3e".into()),
            channels: vec!["ipc".into()],
            ..TargetConfig::default()
        };
        let problems = target.check(&compiled.app, &cfg);
        assert!(problems.is_empty(), "{id}: {problems:?}");
        let output = root.join("target/bern-test").join(id);
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: output.clone(),
            target: cfg,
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
        let files = target.generate(&compiled.app, &context).unwrap();
        let file = |name: &str| {
            let found = files
                .iter()
                .find(|file| file.path == Path::new(name))
                .unwrap_or_else(|| panic!("{id}: missing {name}"));
            String::from_utf8(found.contents.clone()).unwrap()
        };
        let cargo = file("app/Cargo.toml");
        assert!(
            cargo.contains(&format!("features = [\"{platform}\"]")),
            "{id}: {cargo}"
        );
        assert!(
            !cargo.contains("\"md3e\""),
            "{id}: bern-gpui must not carry legacy md3e feature: {cargo}"
        );
        assert!(
            cargo.contains("bern-gpui-md3e = { path = "),
            "{id}: expected bern-gpui-md3e crate dependency: {cargo}"
        );
        assert!(cargo.contains("[patch.crates-io]"), "{id}: {cargo}");
        assert!(cargo.contains("gpui-pre = { path = "), "{id}: {cargo}");

        let main_rs = file("app/src/main.rs");
        assert!(
            main_rs.contains("bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>("),
            "{id}: {main_rs}"
        );

        let build_json = file("build.json");
        assert!(
            build_json.contains(&format!(r#""target": "{id}""#)),
            "{build_json}"
        );
        assert!(build_json.contains(r#""ui": "gpui-md3e""#), "{build_json}");
        assert!(build_json.contains(r#""kit": "md3e""#), "{build_json}");

        let plan = target.plan(&compiled.app, &context).unwrap();
        let expected_target_dir = root
            .join("target/bern-glue-gpui-md3e")
            .display()
            .to_string();
        assert!(
            plan.steps.iter().any(|step| matches!(
                step,
                bern_target_api::BuildStep::Run { program, args, .. }
                    if program == "cargo" && args.iter().any(|arg| arg == &expected_target_dir)
            )),
            "{id}: expected isolated target dir `{expected_target_dir}` in plan"
        );

        let ejected = target
            .eject(
                &compiled.app,
                &context,
                &bern_target_api::EjectOptions {
                    engine: bern_target_api::EjectEngine::Source,
                    with_cli: false,
                    release: false,
                    staging_dir: root.join("target/bern-test/eject-staging").join(id),
                },
            )
            .unwrap();
        let ejected_cargo = ejected
            .files
            .iter()
            .find(|f| f.path == Path::new("Cargo.toml"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .unwrap();
        assert!(
            ejected_cargo.contains(&format!("features = [\"{platform}\"]")),
            "{id}: {ejected_cargo}"
        );
        assert!(!ejected_cargo.contains("\"md3e\""), "{id}: {ejected_cargo}");
        assert!(
            ejected_cargo.contains("bern-gpui-md3e = { path = "),
            "{id}: {ejected_cargo}"
        );
        assert!(
            ejected_cargo.contains("[patch.crates-io]"),
            "{id}: {ejected_cargo}"
        );
        let ejected_main = ejected
            .files
            .iter()
            .find(|f| f.path == Path::new("src/main.rs"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .unwrap();
        assert!(
            ejected_main.contains("bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>("),
            "{id}: {ejected_main}"
        );
    }

    // Plain `gpui` keeps its original feature set and target directory unchanged.
    let plain_cfg = gpui_macos();
    let plain_ctx = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gpui-plain-check"),
        target: plain_cfg,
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
    let plain_files = Gpui::MACOS.generate(&compiled.app, &plain_ctx).unwrap();
    let plain_cargo = plain_files
        .iter()
        .find(|f| f.path == Path::new("app/Cargo.toml"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(
        plain_cargo.contains("features = [\"macos\"]"),
        "{plain_cargo}"
    );
    assert!(!plain_cargo.contains("\"md3e\""), "{plain_cargo}");
    assert!(!plain_cargo.contains("bern-gpui-md3e"), "{plain_cargo}");
    let plain_main = plain_files
        .iter()
        .find(|f| f.path == Path::new("app/src/main.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(plain_main.contains("bern_gpui::run("), "{plain_main}");
    assert!(!plain_main.contains("run_with_kit"), "{plain_main}");
}

#[test]
fn gpui_kit_config_injects_builtin_md3e_and_custom_kits() {
    use bern_target_api::{KitConfig, KitSource};

    let root = workspace();
    let (config, compiled) = compile("hello");
    let make_ctx = |name: &str| BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test").join(name),
        target: gpui_macos(),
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

    // 1. `ui = "gpui"` + explicit built-in `kit = "md3e"` matches `ui = "gpui-md3e"`.
    let md3e_kit = KitConfig::builtin_md3e();
    let ctx_md3e = make_ctx("gpui-kit-md3e");
    let mut req_md3e = ctx_md3e.with_agent(None);
    req_md3e.kit = Some(&md3e_kit);
    let files = Gpui::MACOS.generate_with(&compiled.app, &req_md3e).unwrap();
    let cargo = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/Cargo.toml"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    let main_rs = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/main.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(cargo.contains("features = [\"macos\"]"), "{cargo}");
    assert!(!cargo.contains("\"md3e\""), "{cargo}");
    assert!(cargo.contains("bern-gpui-md3e = { path = "), "{cargo}");
    assert!(
        main_rs.contains("bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>("),
        "{main_rs}"
    );
    let plan = Gpui::MACOS.plan_with(&compiled.app, &req_md3e).unwrap();
    let expected_md3e_dir = root
        .join("target/bern-glue-gpui-md3e")
        .display()
        .to_string();
    assert!(
        plan.steps.iter().any(|step| matches!(
            step,
            bern_target_api::BuildStep::Run { program, args, .. }
                if program == "cargo" && args.iter().any(|arg| arg == &expected_md3e_dir)
        )),
        "expected isolated dir `{expected_md3e_dir}`"
    );

    // 2. Third-party custom kits across path, registry version, and git sources.
    let cases = [
        (
            "custom-path",
            KitConfig {
                name: "custom_path".into(),
                package: "my-gpui-kit".into(),
                entry: "my_gpui_kit::CustomKit".into(),
                features: vec!["glass".into()],
                default_features: Some(false),
                source: KitSource::Path {
                    path: PathBuf::from("../kits/my-gpui-kit"),
                },
            },
            r#"my-gpui-kit = { path = "../kits/my-gpui-kit", default-features = false, features = ["glass"] }"#,
            "target/bern-glue-gpui-custom_path",
        ),
        (
            "custom-version",
            KitConfig {
                name: "ocean".into(),
                package: "ocean-gpui-kit".into(),
                entry: "ocean_gpui_kit::OceanKit".into(),
                features: vec![],
                default_features: None,
                source: KitSource::Registry {
                    version: "0.4.1".into(),
                },
            },
            r#"ocean-gpui-kit = { version = "0.4.1" }"#,
            "target/bern-glue-gpui-ocean",
        ),
        (
            "custom-git",
            KitConfig {
                name: "nord-kit".into(),
                package: "nord-gpui-kit".into(),
                entry: "nord_gpui_kit::NordKit".into(),
                features: vec!["icons".into()],
                default_features: None,
                source: KitSource::Git {
                    git: "https://example.com/nord-gpui-kit.git".into(),
                    branch: Some("main".into()),
                    tag: None,
                    rev: None,
                },
            },
            r#"nord-gpui-kit = { git = "https://example.com/nord-gpui-kit.git", branch = "main", features = ["icons"] }"#,
            "target/bern-glue-gpui-nord-kit",
        ),
    ];

    for (slug, kit_cfg, expected_dep, expected_rel_dir) in cases {
        let ctx = make_ctx(&format!("gpui-kit-{slug}"));
        let mut req = ctx.with_agent(None);
        req.kit = Some(&kit_cfg);

        let files = Gpui::MACOS.generate_with(&compiled.app, &req).unwrap();
        let cargo = String::from_utf8(
            files
                .iter()
                .find(|f| f.path == Path::new("app/Cargo.toml"))
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        let main_rs = String::from_utf8(
            files
                .iter()
                .find(|f| f.path == Path::new("app/src/main.rs"))
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        assert!(cargo.contains(expected_dep), "{slug}: {cargo}");
        assert!(
            main_rs.contains(&format!("bern_gpui::run_with_kit::<{}>(", kit_cfg.entry)),
            "{slug}: {main_rs}"
        );

        let plan = Gpui::MACOS.plan_with(&compiled.app, &req).unwrap();
        let expected_dir = root.join(expected_rel_dir).display().to_string();
        assert!(
            plan.steps.iter().any(|step| matches!(
                step,
                bern_target_api::BuildStep::Run { program, args, .. }
                    if program == "cargo" && args.iter().any(|arg| arg == &expected_dir)
            )),
            "{slug}: expected isolated target dir `{expected_dir}`"
        );

        let ejected = Gpui::MACOS
            .eject_with(
                &compiled.app,
                &req,
                &bern_target_api::EjectOptions {
                    engine: bern_target_api::EjectEngine::Source,
                    with_cli: false,
                    release: false,
                    staging_dir: root.join("target/bern-test/eject-staging").join(slug),
                },
            )
            .unwrap();
        let ejected_cargo = String::from_utf8(
            ejected
                .files
                .iter()
                .find(|f| f.path == Path::new("Cargo.toml"))
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        let ejected_main = String::from_utf8(
            ejected
                .files
                .iter()
                .find(|f| f.path == Path::new("src/main.rs"))
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap();
        assert!(
            ejected_cargo.contains(expected_dep),
            "{slug}: {ejected_cargo}"
        );
        assert!(
            ejected_main.contains(&format!("bern_gpui::run_with_kit::<{}>(", kit_cfg.entry)),
            "{slug}: {ejected_main}"
        );
    }
}

#[test]
fn gpui_md3e_reuses_gpui_native_views() {
    let root = workspace();
    let (config, compiled) = compile("native-controls");
    let cfg = TargetConfig {
        name: "gpui_md3e_macos".into(),
        platform: "macos".into(),
        ui: Some("gpui-md3e".into()),
        channels: vec!["ipc".into()],
        ..TargetConfig::default()
    };
    let problems = Gpui::MD3E_MACOS.check(&compiled.app, &cfg);
    assert!(
        !problems.iter().any(|d| d.is_error()),
        "gpui-md3e should reuse `gpui` NativeView implementations: {problems:?}"
    );
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gpui-md3e-native-views"),
        target: cfg,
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
    let files = Gpui::MD3E_MACOS.generate(&compiled.app, &context).unwrap();
    let ui = files
        .iter()
        .find(|f| f.path == Path::new("app/src/ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(
        ui.contains("mod native_"),
        "expected generated GPUI NativeView module in ui.rs"
    );
    assert!(
        ui.contains("::render(_props, _actions, _theme)"),
        "expected NativeView render call in ui.rs"
    );
}

#[test]
fn gpui_generate_split_populates_custom_svg_and_view_icons() {
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-gpui-split-custom-icons-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[protocol(namespace = "demo", version = 1)]
pub mod demo {
    #[state]
    pub struct State {
        pub count: i64,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn tool_rail(app: demo::Client) -> impl View {
    ui! {
        Row {
            IconButton(
                id: tool_btn,
                icon: "assets/icons/custom_tool.svg",
                label: tr! { "en" => "Tool" }
            ) => app.ping()
            Divider
            IconButton(
                id: add_btn,
                icon: "plus.circle",
                label: tr! { "en" => "Add" }
            ) => app.ping()
        }
    }
}

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Demo" }, initial: open) {
                tool_rail(app: app)
            }
        }
    }
}
"#;
    for (package, source) in [
        ("demo-protocol", protocol),
        ("demo-ui", ui),
        ("demo-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::create_dir_all(dir.join("assets/icons")).unwrap();
    std::fs::write(
        dir.join("assets/icons/custom_tool.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path d="M4 20L20 4" stroke="currentColor" stroke-width="2" fill="none"/></svg>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "split_icon_demo"
bundle_id = "dev.bern.spliticondemo"
version = "0.1.0"
name = { "en" = "SplitIconDemo" }

[languages]
supported = ["en"]
default = "en"

[resources]
paths = ["assets"]

[protocol]
package = "demo-protocol"
source = "demo-protocol/src/lib.rs"

[engine]
package = "demo-core"
type = "demo_core::Engine"

[ui]
package = "demo-ui"
sources = ["demo-ui/src/lib.rs"]
root = "app"

[targets.linux_md3e]
platform = "linux"
ui = "gpui-md3e"
"#,
    )
    .unwrap();

    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(|e| e.message.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let cfg = config.targets.first().unwrap().clone();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("ejected"),
        target: cfg,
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
    let ejected = Gpui::MD3E_LINUX
        .eject(
            &compiled.app,
            &context,
            &bern_target_api::EjectOptions {
                engine: bern_target_api::EjectEngine::Source,
                with_cli: false,
                release: false,
                staging_dir: dir.join("staging"),
            },
        )
        .unwrap();
    let styles = ejected
        .files
        .iter()
        .find(|f| f.path == Path::new("src/ui/styles.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .expect("src/ui/styles.rs generated");

    assert!(
        styles.contains(r#"("assets/icons/custom_tool.svg", "#),
        "expected custom SVG icon in ejected styles.rs ICONS table, got:\n{styles}"
    );
    assert!(
        styles.contains(r#"("plus.circle", "#),
        "expected view-referenced built-in icon in ejected styles.rs ICONS table, got:\n{styles}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn gpui_runtime_optimization_surfaces_preserve_three_desktop_targets() {
    let root = workspace();
    let (config, compiled) = compile("gallery");
    for (target, platform) in [
        (&Gpui::MACOS, "macos"),
        (&Gpui::WINDOWS, "windows"),
        (&Gpui::LINUX, "linux"),
    ] {
        let cfg = TargetConfig {
            name: format!("gpui_perf_{platform}"),
            platform: platform.into(),
            ui: Some("gpui".into()),
            channels: vec!["ipc".into()],
            ..TargetConfig::default()
        };
        let problems = target.check(&compiled.app, &cfg);
        assert!(problems.is_empty(), "{platform}: {problems:?}");
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: root
                .join("target/bern-test")
                .join(format!("gpui-perf-{platform}")),
            target: cfg,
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
        let files = target.generate(&compiled.app, &context).unwrap();
        let cargo = files
            .iter()
            .find(|f| f.path == Path::new("app/Cargo.toml"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .expect("app/Cargo.toml generated");
        assert!(
            cargo.contains(&format!("features = [\"{platform}\"]")),
            "{platform}: {cargo}"
        );
        let ui = files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .expect("app/src/ui.rs generated");
        assert!(ui.contains("b::menu("), "{platform}: missing b::menu");
        assert!(ui.contains("b::table("), "{platform}: missing b::table");
        assert!(ui.contains("b::canvas("), "{platform}: missing b::canvas");
    }
}

#[test]
fn gpui_window_set_dynamic_color_generates_binding_and_starts_watcher() {
    let root = workspace();
    let (config, compiled) = compile("hello");
    let cfg = TargetConfig {
        name: "gpui_dynamic_color".into(),
        platform: "linux".into(),
        ui: Some("gpui".into()),
        channels: vec![],
        ..TargetConfig::default()
    };
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gpui-dynamic-color"),
        target: cfg.clone(),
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

    let without = Gpui::LINUX.generate(&compiled.app, &context).unwrap();
    let ui_without = without
        .iter()
        .find(|f| f.path == Path::new("app/src/ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(
        ui_without.contains("dynamic_color_binding: None,"),
        "{ui_without}"
    );

    let mut with_dynamic = compiled.app.clone();
    with_dynamic.windows.dynamic_color = Some(bern_ir::Expr {
        kind: bern_ir::ExprKind::Literal {
            value: bern_protocol::Value::Bool(true),
        },
        ty: bern_protocol::Type::Bool,
    });
    let problems = Gpui::LINUX.check(&with_dynamic, &cfg);
    assert!(problems.is_empty(), "{problems:?}");
    let with_files = Gpui::LINUX.generate(&with_dynamic, &context).unwrap();
    let ui_with = with_files
        .iter()
        .find(|f| f.path == Path::new("app/src/ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(
        ui_with.contains("fn window_dynamic_color(c: &b::Ctx) -> bool"),
        "{ui_with}"
    );
    assert!(
        ui_with.contains("dynamic_color_binding: Some(window_dynamic_color),"),
        "{ui_with}"
    );

    let host_rs = std::fs::read_to_string(root.join("crates/bern-gpui/src/host.rs")).unwrap();
    assert!(
        host_rs.contains("if def.dynamic_color || def.dynamic_color_binding.is_some()"),
        "GPUI host must start dynamic_color watcher when dynamic_color_binding is present"
    );
    for runtime_file in [
        "crates/bern-gpui/src/ctx.rs",
        "crates/bern-gpui/src/windows.rs",
    ] {
        let src = std::fs::read_to_string(root.join(runtime_file)).unwrap();
        assert!(
            src.contains(".map_or(def.dynamic_color, |binding| binding(&probe))"),
            "{runtime_file}: dynamic_color_binding must override def.dynamic_color directly"
        );
    }
}

#[test]
fn flow_fills_width_and_split_pane_scales_min_bounds_in_narrow_containers() {
    let root = workspace();
    let rust_gen =
        std::fs::read_to_string(root.join("crates/bern-backend-gpui/src/rust.rs")).unwrap();
    assert!(
        rust_gen.contains("\"Flow\" => Greed {\n                width: true,\n                height: false,\n            }"),
        "GPUI Flow must carry horizontal width greed so enclosing Columns stretch to available width"
    );
    let extra_rs = std::fs::read_to_string(root.join("crates/bern-gpui/src/extra.rs")).unwrap();
    assert!(
        extra_rs.contains("clamp_ratio(crate::value::as_f64(&c.read(f)), measured_usable)"),
        "GPUI SplitPane must clamp ratio against measured usable extent"
    );
    assert!(
        extra_rs.contains("eff_min_first") && extra_rs.contains("eff_min_second"),
        "GPUI SplitPane must scale pane min bounds proportionally when narrower than min_first + min_second"
    );
}

#[test]
fn scroll_view_passes_clip_prop() {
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
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-scroll-clip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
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
        r#"
[app]
id = "strip"
bundle_id = "dev.bern.strip"
version = "0.1.0"
name = { "en" = "Strip" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "strip-protocol"
source = "strip-protocol/src/lib.rs"

[engine]
package = "strip-core"
type = "strip_core::Engine"

[ui]
package = "strip-ui"
sources = ["strip-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let target = config.targets[0].clone();
    let problems = Gpui::MACOS.check(&styled, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = Gpui::MACOS
        .generate(
            &styled,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: dir.join("out"),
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
            },
        )
        .unwrap();
    let code = files
        .iter()
        .find(|f| f.path.ends_with("ui.rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .unwrap();
    assert!(code.contains("b::scroll(c,"), "{code}");
    assert!(
        code.contains("clip: Some(rt::truthy(&bern_ffi::protocol::Value::Bool(true)))"),
        "{code}"
    );
    assert!(
        code.contains("clip: Some(rt::truthy(&c.session(0, 0)))"),
        "{code}"
    );
}

#[test]
fn button_and_icon_button_repeat_generate_in_gpui() {
    use bern_ir::{Binding, Expr, ExprKind, Node, Prop};
    use bern_protocol::{Type, Value};

    let (mut app, mut repeat_button, _) = button_and_event();
    let mut plain_button = repeat_button.clone();
    plain_button.id = Some("plain_btn".into());

    repeat_button.id = Some("repeat_btn".into());
    repeat_button.props.insert(
        "repeat".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    );
    repeat_button
        .props
        .insert("repeat_delay".into(), Prop::Number { value: 0.4 });
    repeat_button
        .props
        .insert("repeat_interval".into(), Prop::Number { value: 0.08 });

    let mut plain_icon_btn = plain_button.clone();
    plain_icon_btn.kind = "IconButton".into();
    plain_icon_btn.id = Some("plain_icon".into());
    plain_icon_btn.props.retain(|name, _| name == "label");
    plain_icon_btn.props.insert(
        "icon".into(),
        Prop::Icon {
            name: "arrow.uturn.backward".into(),
        },
    );

    let mut repeat_icon_btn = plain_icon_btn.clone();
    repeat_icon_btn.id = Some("repeat_icon".into());
    repeat_icon_btn.props.insert(
        "repeat".into(),
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Binding {
                    binding: Binding::Window {
                        field: "touch".into(),
                    },
                },
            },
        },
    );

    let stack = bern_ir::Element {
        kind: "Stack".into(),
        path: "page/0".into(),
        id: None,
        props: Default::default(),
        children: vec![
            Node::Element(plain_button),
            Node::Element(repeat_button),
            Node::Element(plain_icon_btn),
            Node::Element(repeat_icon_btn),
        ],
        action: None,
        template: None,
        skeleton: None,
        source: bern_ir::SourceLocation {
            file: "test.rs".into(),
            line: 1,
            column: 1,
        },
    };
    app.components[0].body = Node::Element(stack);

    let generator = bern_backend_gpui::Generator::new(&app, "macos");
    let problems = generator.check();
    assert!(
        !problems.iter().any(|p| p.message.contains("repeat")),
        "repeat props must be accepted by GPUI backend: {problems:?}"
    );
    let code = first_component(&app);
    assert!(
        code.contains("repeat: false, repeat_delay: 0.35, repeat_interval: 0.1 }"),
        "{code}"
    );
    assert!(
        code.contains(
            "repeat: rt::truthy(&bern_ffi::protocol::Value::Bool(true)), repeat_delay: 0.4, repeat_interval: 0.08 }"
        ),
        "{code}"
    );
    assert!(
        code.contains(
            "repeat: rt::truthy(&c.window(\"touch\")), repeat_delay: 0.35, repeat_interval: 0.1 }"
        ),
        "{code}"
    );
}

#[test]
fn dynamic_menu_items_generate_with_control_flow() {
    let protocol = r#"
#[bern::protocol(namespace = "dynmenu", version = 1)]
pub mod dynmenu {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub name: String,
    }

    #[value]
    pub enum Mood {
        Calm,
        Busy {
            #[content]
            task: String,
        },
    }

    #[state]
    pub struct State {
        pub count: i64,
        pub entries: Vec<Entry>,
        pub pinned: Option<Entry>,
        pub mood: Mood,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: dynmenu::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Dynamic Menu" }, initial: open) {
                Column {
                    Menu(id: show_all, label: tr! { "en" => "All" }, hide_disabled: false) {
                        MenuItem(id: one, label: tr! { "en" => "One" }) => app.add()
                    }
                    Menu(id: dyn_menu, label: tr! { "en" => "Actions" }, hide_disabled: true) {
                        if app.count > 0 {
                            MenuItem(id: reset_item, label: tr! { "en" => "Reset" }) => app.add()
                        } else {
                            Divider
                        }
                        if let Some(pin) = app.pinned {
                            MenuItem(id: pinned_item, label: pin.name) => app.add()
                        }
                        match app.mood {
                            Mood::Calm => {
                                MenuItem(id: calm_item, label: tr! { "en" => "Calm" }) => app.add()
                            }
                            Mood::Busy { task } => {
                                MenuItem(id: busy_item, label: task) => app.add()
                            }
                        }
                        ForEach(items: app.entries, key: id) |entry| {
                            MenuItem(id: row_item, label: entry.name) => app.add()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-dynamic-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("dynmenu-proto", protocol),
        ("dynmenu-ui", ui),
        ("dynmenu-core", ""),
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
id = "dynmenu"
bundle_id = "dev.bern.dynmenu"
version = "0.1.0"
name = { "en" = "Dynamic Menu" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "dynmenu-proto"
source = "dynmenu-proto/src/lib.rs"

[engine]
package = "dynmenu-core"
type = "dynmenu_core::Engine"

[ui]
package = "dynmenu-ui"
sources = ["dynmenu-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"
ui = "gpui"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = Gpui::MACOS.check(&compiled.app, &gpui_macos());
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out"),
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let generated = files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    for expected in [
        "b::menu(c, \"show_all\",",
        "hide_disabled: false,",
        "b::menu(c, \"dyn_menu\",",
        "hide_disabled: true,",
        "let mut v: Vec<b::MenuEntry> = Vec::new();",
        "v.push(b::MenuEntry::Divider);",
        "if let Some(x) = rt::some(",
        "match rt::tag(&m)",
        "for item in rt::as_list(",
        "let key = rt::key_text(&rt::at(item.clone(), &[0])); let c = &c.with_local(\"entry\", item).with_key(key);",
        "v.push(b::menu_item(c, \"row_item\",",
    ] {
        assert!(
            generated.contains(expected),
            "GPUI dynamic Menu generation lacks `{expected}`:\n{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_input_and_search_auto_focus_generate_for_gpui() {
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
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-gpui-auto-focus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("autofocus-proto", protocol),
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
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-proto\"\nsource = \"autofocus-proto/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\nui = \"gpui\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = Gpui::MACOS.check(&compiled.app, &gpui_macos());
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out"),
        target: gpui_macos(),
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let generated = files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    assert!(
        generated.contains("b::text_input(c, \"focused_note\",")
            && generated.contains("auto_focus: true, ..Default::default()"),
        "{generated}"
    );
    assert!(
        generated.contains("b::text_input(c, \"plain_note\",")
            && generated.contains("auto_focus: false, ..Default::default()"),
        "{generated}"
    );
    assert!(
        generated.contains("b::text_input_controlled(c, \"focused_title\","),
        "{generated}"
    );
    assert!(
        generated.contains("b::search(c, \"focused_search\",")
            && generated.contains("auto_focus: true }"),
        "{generated}"
    );
    assert!(
        generated.contains("b::search(c, \"plain_search\",")
            && generated.contains("auto_focus: false }"),
        "{generated}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stack_hover_scale_and_shadow_emit_style_fields_and_stack_with_only_when_scaled() {
    let protocol = r#"
#[bern::protocol(namespace = "card_demo", version = 1)]
pub mod card_demo {
    #[state]
    pub struct State {
        #[content]
        pub title: String,
    }

    #[commands]
    pub trait Commands {}
}
"#;
    let ui = r#"
use bern::prelude::*;

style! {
    Stack.poster_card {
        corner: 12,
        hover: scale(1.04, snappy) + shadow(16, y: 6, opacity: 0.24),
        settle: jelly,
    }

    Stack.shadow_only {
        corner: 10,
        shadow: 4,
        hover: shadow(14, y: 5, opacity: 0.2),
    }

    Stack.plain_row {
        background: surface.raised,
        hover: background(fill.subtle),
    }
}

#[component]
pub fn app(app: card_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Cards" }, initial: open) {
                Column(gap: 12) {
                    Stack(variant: poster_card, width: 140, height: 200) {
                        Text(content: app.title)
                    }
                    Stack(variant: shadow_only, width: 140, height: 80) {
                        Text(content: app.title)
                    }
                    Stack(variant: plain_row, width: 140, height: 48) {
                        Text(content: app.title)
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-gpui-stack-hover-scale-shadow-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("card-demo-proto", protocol),
        ("card-demo-ui", ui),
        ("card-demo-core", ""),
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
        "[app]\nid = \"card_demo\"\nbundle_id = \"dev.bern.carddemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Cards\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"card-demo-proto\"\nsource = \"card-demo-proto/src/lib.rs\"\n[engine]\npackage = \"card-demo-core\"\ntype = \"card_demo_core::Engine\"\n[ui]\npackage = \"card-demo-ui\"\nsources = [\"card-demo-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\nui = \"gpui\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();

    let gpui_cfg = gpui_macos();
    let md3e_cfg = TargetConfig {
        name: "gpui_md3e_macos".into(),
        platform: "macos".into(),
        ui: Some("gpui-md3e".into()),
        channels: vec!["ipc".into()],
        ..TargetConfig::default()
    };
    let problems = Gpui::MACOS.check(&compiled.app, &gpui_cfg);
    assert!(problems.is_empty(), "gpui check failed: {problems:?}");
    let md3e_problems = Gpui::MD3E_MACOS.check(&compiled.app, &md3e_cfg);
    assert!(
        md3e_problems.is_empty(),
        "gpui-md3e check failed: {md3e_problems:?}"
    );

    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out"),
        target: gpui_cfg,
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
    let files = Gpui::MACOS.generate(&compiled.app, &context).unwrap();
    let generated = files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();

    assert!(
        generated.contains("hover_scale: Some((1.04, 1.04))")
            && generated.contains("hover_motion: Some(M_SNAPPY)")
            && generated.contains("hover_shadow: Some((16.0, 6.0, 0.24))")
            && generated.contains("settle: Some(M_JELLY)"),
        "poster_card style must emit hover_scale, hover_motion, hover_shadow, and settle:\n{generated}"
    );
    assert!(
        generated.contains("hover_shadow: Some((14.0, 5.0, 0.2))"),
        "shadow_only style must emit hover_shadow:\n{generated}"
    );
    assert_eq!(
        generated.matches("b::stack_with(c,").count(),
        1,
        "only the Stack with hover scale must emit b::stack_with:\n{generated}"
    );
    assert!(
        generated.contains("|c: &b::Ctx|"),
        "b::stack_with must pass a closure taking &b::Ctx:\n{generated}"
    );
    assert_eq!(
        generated.matches("b::stack(c,").count(),
        2,
        "Stacks without hover scale must keep emitting b::stack:\n{generated}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
