//! Generate the showcase for `gtk + linux` and, where GTK 4 and
//! libadwaita are installed, type-check the generated application, so
//! generator mistakes fail here rather than in `bern build`.

use bern_backend_gtk::{GtkLinux, product_name};
use bern_ir::Application;
use bern_target_api::{BuildContext, BuildStep, Framework, Registry, Target, TargetConfig};
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn showcase() -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/showcase/Bern.toml")).unwrap();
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

fn linux_target(config: &bern_compiler::Config) -> TargetConfig {
    config
        .targets
        .iter()
        .find(|target| target.platform == "linux")
        .expect("the showcase declares a Linux target")
        .clone()
}

#[test]
fn linux_resolves_to_gtk_by_default() {
    let mut registry = Registry::new();
    registry.register(Box::new(GtkLinux));
    let config = TargetConfig {
        name: "linux".into(),
        platform: "linux".into(),
        ..TargetConfig::default()
    };
    assert_eq!(
        registry.resolve(&config).unwrap().descriptor().id,
        "gtk-linux"
    );
    let explicit = TargetConfig {
        ui: Some("flutter".into()),
        ..config
    };
    let error = registry.resolve(&explicit).err().unwrap();
    assert!(
        error.message.contains("flutter + linux"),
        "{}",
        error.message
    );
}

#[test]
fn languages_without_runtime_texts_are_rejected() {
    let (config, compiled) = showcase();
    let mut app: Application = compiled.app;
    // Use a reserved private-use language so adding translations cannot
    // turn this unsupported-language case into a supported one.
    app.languages.supported.push("qaa".into());
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(
        problems
            .iter()
            .any(|problem| problem.message.contains("no `qaa` translation")),
        "{problems:?}"
    );
}

#[test]
fn showcase_generates_a_gtk_application() {
    let root = workspace();
    let (config, compiled) = showcase();
    let target_config = linux_target(&config);
    let problems = GtkLinux.check(&compiled.app, &target_config);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(product_name(&compiled.app), "Showcase");
    let output = root.join("target/bern-test/gtk");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: target_config,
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
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }

    // The engine learns the declared resource names and the channel.
    let main = std::fs::read_to_string(output.join("app/src/main.rs")).unwrap();
    assert!(
        main.contains(
            r#"resources: vec!["images/bern.png".into(), "images/hdr-gainmap.jpg".into(), "images/hdr-pq.png".into(), "images/landscape.jpg".into(), "media/aurora.mp4".into(), "media/broken.mp4".into(), "media/tides.mp4".into()]"#
        ),
        "{main}"
    );
    assert!(main.contains("ipc: true"), "{main}");
    let manifest = std::fs::read_to_string(output.join("build.json")).unwrap();
    for expected in [
        r#""ui": "gtk""#,
        r#""backend": "gtk-mediafile""#,
        r#""media/tides.mp4""#,
    ] {
        assert!(manifest.contains(expected), "{manifest}");
    }
    let desktop =
        std::fs::read_to_string(output.join("Showcase/dev.bern.showcase.desktop")).unwrap();
    assert!(desktop.contains("Name[zh_CN]=Bern 控件展示"), "{desktop}");
    // Without `[app].icon` the Bern logo sits beside the executable, named
    // after the application, and the desktop entry shows it.
    let icon = output.join("Showcase/icons/dev.bern.showcase.png");
    let png = std::fs::read(&icon).unwrap();
    assert_eq!(bern_target_api::icon::png_size(&png), Some((512, 512)));
    // Desktop entries write paths with `/`, also when generated on Windows.
    let written = icon.display().to_string().replace('\\', "/");
    assert!(desktop.contains(&format!("Icon={written}\n")), "{desktop}");

    // Every component is realized; without style overrides, colors come
    // from the system style.
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    // The tool strip: in the flow, a spacer takes the rest of its line and
    // the chips are items (the runtime adds them to the flow).
    let strip = &ui[ui
        .find("b::Flow(p, c, b::FlowProps { gap: Some(b::Num::Fixed(10.0)), align: 0.0 }")
        .unwrap()..];
    let spacer = strip.find("b::Spacer(p);").unwrap();
    let chips = strip.find("id: \"strip_filter\"").unwrap();
    assert!(spacer < chips, "{strip}");
    assert!(
        strip[chips..].contains("style: Some(\"chips\"), label_hidden: true"),
        "{strip}"
    );
    for forbidden in ["CssProvider", "rgb(", "@define-color", "gdk::RGBA"] {
        assert!(
            !ui.contains(forbidden),
            "generated code without style overrides uses `{forbidden}`"
        );
    }
    for expected in [
        "b::SplitView(p, c, b::SplitSpec {",
        "b::Navigation(p, c, Some(\"library\")",
        "b::Query(p, c, b::QueryProps { id: Some(\"library_results\")",
        "b::SkeletonHost(p, c,",
        "b::Skeleton(p, c, b::SkeletonProps {",
        "b::Adaptive(p, c, Some(\"clip_choice\")",
        "b::Tabs(p, c, Some(\"tabs\")",
        "b::Video(p, c, b::VideoProps { id: \"preview\", source: None, player: Some(\"preview\")",
        "fn close_settings(c: &b::Ctx) -> b::CloseCheck",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }

    // The plan builds the application, ships the resources next to the
    // executable and copies the entries.
    let plan = GtkLinux.plan(&compiled.app, &context).unwrap();
    let BuildStep::Run { program, .. } = &plan.steps[0] else {
        panic!("the plan starts with cargo");
    };
    assert_eq!(program, "cargo");
    let mirror = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Mirror { dir, files, .. } => Some((dir, files)),
            _ => None,
        })
        .expect("a mirror step");
    assert_eq!(mirror.0, &output.join("Showcase/resources"));
    assert!(mirror.1.contains(&(
        config.dir.join("media/aurora.mp4"),
        PathBuf::from("media/aurora.mp4")
    )));
    assert_eq!(
        plan.products,
        [
            output.join("Showcase/showcase"),
            output.join("bin/showcase"),
            output.join("skills/showcase/SKILL.md"),
        ]
    );

    // Type-check the generated application where GTK is installed.
    let gtk = Command::new("pkg-config")
        .args(["--exists", "gtk4 >= 4.14", "libadwaita-1 >= 1.5"])
        .status()
        .is_ok_and(|status| status.success());
    if !gtk {
        eprintln!("GTK 4.14 and libadwaita 1.5 not installed; skipping the type check");
        return;
    }
    let result = Command::new("cargo")
        .arg("check")
        .arg("--manifest-path")
        .arg(output.join("app/Cargo.toml"))
        .arg("--target-dir")
        .arg(root.join("target/bern-glue-linux"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "rustc rejected the generated application:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn example(name: &str) -> (bern_compiler::Config, Application) {
    let root = workspace();
    let config =
        bern_compiler::config::load(&root.join("examples").join(name).join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    (config, compiled.app)
}

fn linux() -> TargetConfig {
    TargetConfig {
        name: "linux".into(),
        platform: "linux".into(),
        ui: None,
        web_mode: None,
        web_extension: None,
        webview: None,
        javascript: false,
        android: None,
        devices: Vec::new(),
        abis: Vec::new(),
        channels: Vec::new(),
        frontends: Vec::new(),
        web_ui: None,
        page_only: false,
        separate_packages: false,
        installer: None,
    }
}

/// The planner and the gallery use styles, drawing, motion, the media
/// application components and the v0.29 and v0.30 features: GTK builds all
/// of them, and draws them with generated tables.
#[test]
fn planner_and_gallery_build_for_gtk() {
    for name in ["planner", "gallery"] {
        let (_, app) = example(name);
        let problems = GtkLinux.check(&app, &linux());
        assert!(
            problems.iter().all(|problem| !problem.is_error()),
            "{name}: {problems:?}"
        );
        assert!(problems.is_empty(), "{name} warns on GTK: {problems:?}");
        let ui = bern_backend_gtk::Generator::new(&app)
            .generate(0, "bern_gtk::protocol::ProtocolDescriptor::default()");
        assert!(!ui.contains("unsupported"), "{name}: {ui}");
        for expected in [
            "static STYLES: &[b::StyleDef] = &[",
            "const M_JELLY: b::Curve",
            "b::Canvas(p, c,",
        ] {
            assert!(ui.contains(expected), "{name} lacks `{expected}`");
        }
    }
    let (_, planner) = example("planner");
    let ui = bern_backend_gtk::Generator::new(&planner).generate(0, "x");
    // A dashed outline.
    for expected in [
        "dash: Some(4.5), dash_gap: Some(3.0)",
        "dash: None, dash_gap: None",
    ] {
        assert!(ui.contains(expected), "planner lacks `{expected}`");
    }
    let (_, gallery) = example("gallery");
    let ui = bern_backend_gtk::Generator::new(&gallery).generate(0, "x");
    for expected in [
        // Cards: a style with a corner and a shadow, shown on a button that
        // shows its content.
        "b::StyleDef { name: \"buttonCard\"",
        "b::ContentButton(p, c, b::ContentButtonProps { id: \"open_swatch\"",
        "reveal: true",
        "appearance: Some(\"dark\")",
        "b::Inspector(p, c, b::InspectorProps",
        "b::Rail(p, c, b::RailProps { vertical: false, anchor: Some(\"start\"), overhang: None }",
        "b::Place(p, c, b::PlaceProps { at: Some(b::Num::Bound(",
        "b::ScrollView(p, c, b::ScrollProps { axis: Some(\"horizontal\"), snap: Some(\"center\")",
        "b::PopoverButton(p, c,",
        "b::SplitButton(p, c,",
        // The caption's split button shows engine state and sets it.
        "id: \"caption\", label: Some(",
        "model: Some(b::Model::Controlled(b::get(|c| ",
        "b::Drop(p, c,",
        "b::Pinch(p, c,",
        "b::Swipe(p, c,",
        "b::Toast(p, c,",
        // Cards take turns appearing.
        "\"swatch\", Some(0.04), ",
        "b::shortcut(c, \"cmd+k\", b::act(|c| b::focus_target(c, \"find\")));",
        "b::session_set(c, b::Field { session: 0, field: 2 }, V::Bool(false))",
        "c.window(\"idle\")",
        "c.window(\"large\")",
        "dialog: true",
        "idle_after: Some(3.0)",
        "theme: Some(b::ThemeDef {",
        "b::Source::Url(b::url(&c.engine(",
        // Escape closes the details; the dialog's focus starts on its
        // button; the margins ask whether the window is a television's
        // (never, on a desktop).
        "b::KeyShortcut(p, c, b::KeyShortcutProps { keys: \"escape\", bound: None, enabled: None, quiet: false, hold: None, hold_after: None }",
        "b::default_focus(c, ",
        "c.window(\"tv\")",
        // Keys that type into the search, which suggests.
        "b::session_push_str(c, ",
        "b::session_pop(c, ",
        "suggest: true",
        // The about window's first tab shows only its symbol.
        "icon: Some(\"info.circle\"), icon_only: true }",
        "icon: None, icon_only: false }",
        // The details' keys follow state, and the user chooses them.
        "b::bound_shortcut(c, b::str(|c| ",
        "b::ShortcutInput(p, c, b::ShortcutInputProps { id: \"details_key\"",
        // Choosing a pattern in the table opens it.
        "b::Watch(p, c, b::WatchProps { value: Some(b::get(|c| ",
        // The about window's note in the accent, and the system's login
        // item as a switch.
        "color: Some(\"accent\")",
        "model: Some(b::login_model())",
        // The record in the about window turns.
        "spin: Some((",
        ", 12.0))",
    ] {
        assert!(ui.contains(expected), "the gallery lacks `{expected}`");
    }
}

/// Style effects GTK cannot show fail the check at the rule, unless the
/// rule exempts Linux.
#[test]
fn style_effects_gtk_cannot_show_fail_the_check() {
    let (_, mut app) = example("planner");
    let rule = app
        .style
        .rules
        .iter_mut()
        .find(|rule| rule.component == "SidebarItem")
        .expect("the planner styles its sidebar items");
    // Sidebar rows take no shadow on any target.
    rule.states[0]
        .effects
        .push(bern_ir::style::StyleEffect::Shadow {
            radius: 4.0,
            y: 1.0,
            opacity: 0.2,
        });
    let errors = GtkLinux.check(&app, &linux());
    assert!(
        errors.iter().any(|error| error
            .message
            .contains("cannot show `shadow` on `SidebarItem`")),
        "{errors:?}"
    );
    for rule in &mut app.style.rules {
        rule.exempt.push("linux".into());
    }
    let errors = GtkLinux.check(&app, &linux());
    assert!(
        !errors
            .iter()
            .any(|error| error.message.contains("cannot show")),
        "{errors:?}"
    );
}

/// The showcase with a `TabAccessory` in its first `Tabs`, shown while a
/// literal holds.
fn add_tab_accessory(app: &mut bern_ir::Application) {
    use bern_ir::{Element, Expr, ExprKind, Node, Prop, SourceLocation};
    fn into(node: &mut Node) -> bool {
        match node {
            Node::Element(element) if element.kind == "Tabs" => {
                element.children.push(Node::Element(Element {
                    kind: "TabAccessory".into(),
                    id: None,
                    path: "test.accessory".into(),
                    props: [(
                        "shown".into(),
                        Prop::Expr {
                            expr: Expr {
                                ty: bern_protocol::Type::Bool,
                                kind: ExprKind::Literal {
                                    value: bern_protocol::Value::Bool(true),
                                },
                            },
                        },
                    )]
                    .into(),
                    template: None,
                    children: vec![Node::Element(Element {
                        kind: "Spacer".into(),
                        id: None,
                        path: "test.accessory.0".into(),
                        props: Default::default(),
                        template: None,
                        children: vec![],
                        action: None,
                        skeleton: None,
                        source: SourceLocation {
                            file: "tabs.rs".into(),
                            line: 1,
                            column: 1,
                        },
                    })],
                    action: None,
                    skeleton: None,
                    source: SourceLocation {
                        file: "tabs.rs".into(),
                        line: 1,
                        column: 1,
                    },
                }));
                true
            }
            Node::Element(element) => element.children.iter_mut().any(into),
            Node::If(node) => {
                node.branches
                    .iter_mut()
                    .any(|(_, body)| body.iter_mut().any(into))
                    || node.otherwise.iter_mut().any(into)
            }
            _ => false,
        }
    }
    assert!(
        app.components
            .iter_mut()
            .any(|component| into(&mut component.body))
    );
}

#[test]
fn tab_accessory_slides_up_under_the_pages() {
    let (config, mut compiled) = showcase();
    add_tab_accessory(&mut compiled.app);
    let root = workspace();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gtk-tab-accessory"),
        target: linux_target(&config),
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
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let source = files
        .iter()
        .filter(|f| f.path.extension().is_some_and(|e| e == "rs"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .collect::<String>();
    assert!(
        source.contains("Some(b::TabAccessory { shown: Some(b::get(|c| "),
        "{source}"
    );
    // Type-check it against the runtime where GTK is installed.
    let gtk = Command::new("pkg-config")
        .args(["--exists", "gtk4 >= 4.14", "libadwaita-1 >= 1.5"])
        .status()
        .is_ok_and(|status| status.success());
    if !gtk {
        eprintln!("GTK 4.14 and libadwaita 1.5 not installed; skipping the type check");
        return;
    }
    let output = &context.output_dir;
    let _ = std::fs::remove_dir_all(output);
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let result = Command::new("cargo")
        .arg("check")
        .arg("--manifest-path")
        .arg(output.join("app/Cargo.toml"))
        .arg("--target-dir")
        .arg(root.join("target/bern-glue-linux"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "rustc rejected the generated application:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// An element of a test declaration.
fn node(
    kind: &str,
    props: Vec<(&str, bern_ir::Prop)>,
    children: Vec<bern_ir::Node>,
) -> bern_ir::Node {
    bern_ir::Node::Element(bern_ir::Element {
        kind: kind.into(),
        id: matches!(kind, "Menu" | "SearchItem" | "Button")
            .then(|| format!("test_{}", kind.to_lowercase())),
        path: format!("test.{kind}"),
        props: props
            .into_iter()
            .map(|(name, prop)| (name.to_string(), prop))
            .collect(),
        template: None,
        children,
        action: None,
        skeleton: None,
        source: bern_ir::SourceLocation {
            file: "features.rs".into(),
            line: 1,
            column: 1,
        },
    })
}

fn number(value: f64) -> bern_ir::Prop {
    bern_ir::Prop::Number { value }
}

fn word(value: &str) -> bern_ir::Prop {
    bern_ir::Prop::Keyword {
        value: value.into(),
    }
}

fn words(value: &str) -> bern_ir::Prop {
    bern_ir::Prop::Text {
        text: bern_ir::Text::Dynamic {
            expr: bern_ir::Expr {
                ty: bern_protocol::Type::Text,
                kind: bern_ir::ExprKind::Literal {
                    value: bern_protocol::Value::Text(value.into()),
                },
            },
        },
    }
}

fn icon(name: &str) -> bern_ir::Prop {
    bern_ir::Prop::Icon { name: name.into() }
}

fn flag(value: bool) -> bern_ir::Prop {
    bern_ir::Prop::Expr {
        expr: bern_ir::Expr {
            ty: bern_protocol::Type::Bool,
            kind: bern_ir::ExprKind::Literal {
                value: bern_protocol::Value::Bool(value),
            },
        },
    }
}

/// The showcase with a scene and a layer that bleeds out of it, an
/// accordion, wrapping rows, a grid of cells, a modal, a form's layout,
/// icon-only labels and menus, capsule controls and a search item at the
/// end of its first component.
fn add_layout_features(app: &mut Application) {
    let text = || {
        node(
            "Text",
            vec![
                ("content", words("Text")),
                ("lines", number(2.0)),
                ("font_size", number(12.0)),
                ("line_height", number(16.0)),
            ],
            vec![],
        )
    };
    let features = node(
        "Column",
        vec![("padding_x", number(12.0)), ("padding_y", number(4.0))],
        vec![
            node(
                "ScaleBox",
                vec![("width", number(400.0)), ("height", number(300.0))],
                vec![
                    node(
                        "Positioned",
                        vec![
                            ("x", number(0.0)),
                            ("y", number(0.0)),
                            ("width", number(400.0)),
                            ("height", number(300.0)),
                            ("bleed", flag(true)),
                        ],
                        vec![],
                    ),
                    node(
                        "Positioned",
                        vec![
                            ("x", number(10.0)),
                            ("y", number(20.0)),
                            ("width", number(100.0)),
                            ("height", number(40.0)),
                            ("animate", word("smooth")),
                        ],
                        vec![node(
                            "Marquee",
                            vec![("duration", number(8.0)), ("phase", number(0.2))],
                            vec![text()],
                        )],
                    ),
                ],
            ),
            node(
                "Accordion",
                vec![
                    ("count", number(3.0)),
                    ("selected", number(1.0)),
                    ("collapsed_width", number(40.0)),
                    ("height", number(120.0)),
                    ("corner", number(12.0)),
                    ("animate", word("bouncy")),
                ],
                vec![text(), text(), text()],
            ),
            node(
                "Flow",
                vec![("gap", number(4.0))],
                vec![node(
                    "Label",
                    vec![
                        ("title", words("Star")),
                        ("icon", icon("star")),
                        ("display", word("icon")),
                    ],
                    vec![],
                )],
            ),
            node(
                "Grid",
                vec![
                    ("min_width", number(80.0)),
                    ("row_gap", number(6.0)),
                    ("cell_ratio", number(0.667)),
                    ("cell_extra", number(20.0)),
                ],
                vec![
                    node(
                        "Image",
                        vec![
                            (
                                "source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern.png".into(),
                                },
                            ),
                            ("corner", number(8.0)),
                            ("rendering", word("template")),
                            ("aspect", number(1.5)),
                        ],
                        vec![],
                    ),
                    // A picture lowered from an SVG with colors per
                    // appearance: one for the dark one beside it.
                    node(
                        "Image",
                        vec![
                            (
                                "source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern.png".into(),
                                },
                            ),
                            (
                                "dark_source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern-dark.png".into(),
                                },
                            ),
                            ("width", number(24.0)),
                            ("height", number(24.0)),
                        ],
                        vec![],
                    ),
                ],
            ),
            node(
                "Row",
                vec![("align", word("baseline"))],
                vec![
                    text(),
                    node("Spacer", vec![], vec![]),
                    node(
                        "Menu",
                        vec![
                            ("label", words("More")),
                            ("icon", icon("ellipsis")),
                            ("style", word("icon")),
                            ("shape", word("capsule")),
                            ("height", number(30.0)),
                        ],
                        vec![],
                    ),
                    node(
                        "ControlGroup",
                        vec![("height", number(32.0))],
                        vec![node(
                            "SearchItem",
                            vec![
                                ("label", words("Open")),
                                ("icon", icon("folder")),
                                ("detail", words("File")),
                                ("hint", words("⌘O")),
                            ],
                            vec![],
                        )],
                    ),
                ],
            ),
            node(
                "Form",
                vec![("gap", number(12.0)), ("row_height", number(44.0))],
                vec![node(
                    "Section",
                    vec![("style", word("plain")), ("padding_x", number(8.0))],
                    vec![text()],
                )],
            ),
            node(
                "Modal",
                vec![
                    ("width", number(300.0)),
                    ("height", number(200.0)),
                    ("cover", word("compact")),
                ],
                vec![text()],
            ),
            // As tall as its content.
            node("Modal", vec![("width", number(280.0))], vec![text()]),
        ],
    );
    let component = app
        .components
        .iter_mut()
        .find(|component| {
            matches!(&component.body, bern_ir::Node::Element(body) if body.kind == "Form")
        })
        .expect("a component whose body is a form");
    let bern_ir::Node::Element(body) = &mut component.body else {
        unreachable!()
    };
    body.children.push(features);
}

/// The layout features of the scaled scenes, accordions, flows, cell
/// grids, modals and form layouts generate the runtime's elements, and
/// the application type-checks against the runtime where GTK is installed.
#[test]
fn layout_features_generate_for_gtk() {
    let (config, mut compiled) = showcase();
    add_layout_features(&mut compiled.app);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let ui = bern_backend_gtk::Generator::new(&compiled.app).generate(0, "x");
    assert!(!ui.contains("unsupported"), "{ui}");
    for expected in [
        "b::Stack(p, c, b::StackProps { axis: \"column\", gap: None, padding: b::Padding { all: None, x: Some(b::Num::Fixed(12.0)), y: Some(b::Num::Fixed(4.0)) }",
        "b::ScaleBox(p, c, b::ScaleBoxProps { width: Some(b::Num::Fixed(400.0)), height: Some(b::Num::Fixed(300.0)) }",
        // The background bleeds past the scene's edges; the other layer
        // stays in the scene.
        "b::Positioned(p, c, b::PositionedProps { x: Some(b::Num::Fixed(0.0)), y: Some(b::Num::Fixed(0.0)), width: Some(b::Num::Fixed(400.0)), height: Some(b::Num::Fixed(300.0)), animate: None, bleed: Some(b::get(|c| V::Bool(true))) }",
        "b::Positioned(p, c, b::PositionedProps { x: Some(b::Num::Fixed(10.0)), y: Some(b::Num::Fixed(20.0)), width: Some(b::Num::Fixed(100.0)), height: Some(b::Num::Fixed(40.0)), animate: Some(M_SMOOTH), bleed: None }",
        "b::Marquee(p, c, b::MarqueeProps { duration: Some(b::Num::Fixed(8.0)), phase: 0.2, paused: None, opacity: None, mode: None, align: None, reset_key: None }",
        "lines: Some(2.0), font_size: Some(b::Num::Fixed(12.0)), line_height: Some(b::Num::Fixed(16.0))",
        "b::Accordion(p, c, b::AccordionProps { count: Some(b::Num::Fixed(3.0)), selected: Some(b::Num::Fixed(1.0))",
        "b::Flow(p, c, b::FlowProps { gap: Some(b::Num::Fixed(4.0)), align: 0.0 }",
        "icon_only: true",
        "cells: Some((0.667, b::Num::Fixed(20.0)))",
        "corner: Some(b::Num::Fixed(8.0)), template: true, aspect: Some(1.5)",
        "b::ImageProps { source: \"images/bern.png\", dark: Some(\"images/bern-dark.png\"), one_size: true, label: None, width: Some(b::Num::Fixed(24.0)), height: Some(b::Num::Fixed(24.0))",
        "align: Some(\"baseline\")",
        "icon_only: true, shape: b::Shape { capsule: true, height: Some(b::Num::Fixed(30.0)) }",
        "b::ControlGroup(p, c, b::ControlGroupProps { label: None, height: Some(b::Num::Fixed(32.0)) }",
        "b::SearchItem(p, c, b::SearchItemProps { id: \"test_searchitem\"",
        "b::Form(p, c, b::FormProps { title: None, gap: Some(12.0), row_height: Some(44.0)",
        "plain: true, padding_x: Some(8.0)",
        "b::Modal(p, c, b::ModalProps { width: Some(b::Num::Fixed(300.0)), height: Some(b::Num::Fixed(200.0)), cover: true, decor: None, dismiss: None }",
        "b::Modal(p, c, b::ModalProps { width: Some(b::Num::Fixed(280.0)), height: None, cover: false, decor: None, dismiss: None }",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
    // Type-check it against the runtime where GTK is installed.
    let gtk = Command::new("pkg-config")
        .args(["--exists", "gtk4 >= 4.14", "libadwaita-1 >= 1.5"])
        .status()
        .is_ok_and(|status| status.success());
    if !gtk {
        eprintln!("GTK 4.14 and libadwaita 1.5 not installed; skipping the type check");
        return;
    }
    let root = workspace();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gtk-layout-features"),
        target: linux_target(&config),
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
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let output = &context.output_dir;
    let _ = std::fs::remove_dir_all(output);
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let result = Command::new("cargo")
        .arg("check")
        .arg("--manifest-path")
        .arg(output.join("app/Cargo.toml"))
        .arg("--target-dir")
        .arg(root.join("target/bern-glue-linux"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "rustc rejected the generated application:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// The first bytes of a PNG of `size` × `size` pixels.
fn png(size: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend_from_slice(&size.to_be_bytes());
    bytes.extend_from_slice(&size.to_be_bytes());
    bytes
}

#[test]
fn a_declared_icon_theme_ships_under_the_application_name() {
    let root = workspace();
    let (config, mut compiled) = showcase();
    let theme = root.join("target/bern-test/gtk-icon-theme");
    let _ = std::fs::remove_dir_all(&theme);
    for (path, contents) in [
        ("48x48/apps/art.png", png(48)),
        ("256x256/apps/art.png", png(256)),
        ("scalable/apps/art.svg", b"<svg/>".to_vec()),
        ("symbolic/apps/art-symbolic.svg", b"<svg/>".to_vec()),
    ] {
        let path = theme.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    // An absolute path stays itself when joined to the project directory.
    compiled
        .app
        .app
        .platform_icons
        .insert("linux".into(), theme.display().to_string());
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/gtk-icon"),
        target: linux_target(&config),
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
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let file = |path: &str| {
        files
            .iter()
            .find(|file| file.path == Path::new("Showcase").join(path))
            .map(|file| file.contents.clone())
            .unwrap_or_else(|| panic!("no generated {path}"))
    };
    // The largest PNG beside the executable; every icon in the theme,
    // named after the application.
    assert_eq!(file("icons/dev.bern.showcase.png"), png(256));
    assert_eq!(
        file("icons/hicolor/48x48/apps/dev.bern.showcase.png"),
        png(48)
    );
    assert_eq!(
        file("icons/hicolor/scalable/apps/dev.bern.showcase.svg"),
        b"<svg/>"
    );
    assert_eq!(
        file("icons/hicolor/symbolic/apps/dev.bern.showcase-symbolic.svg"),
        b"<svg/>"
    );
    let _ = std::fs::remove_dir_all(&theme);
}

/// `app` with its first icon replaced by `name`.
fn with_icon(app: &Application, name: &str) -> Application {
    fn replace(value: &mut serde_json::Value, name: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("kind").and_then(|kind| kind.as_str()) == Some("icon") {
                    map.insert("name".into(), name.into());
                    return true;
                }
                map.values_mut().any(|child| replace(child, name))
            }
            serde_json::Value::Array(items) => items.iter_mut().any(|child| replace(child, name)),
            _ => false,
        }
    }
    let mut value = serde_json::to_value(app).unwrap();
    assert!(replace(&mut value, name), "the application has no icon");
    serde_json::from_value(value).unwrap()
}

/// The runtime draws every name of the Bern icon set from the theme; a
/// name its table lacks fails the check at the element instead of showing
/// `image-missing` when the application runs.
#[test]
fn icons_the_table_lacks_fail_the_check() {
    for name in bern_target_api::icon_set::NAMES {
        assert!(bern_backend_gtk::icons::has(name), "{name}");
    }
    let (_, gallery) = example("gallery");
    for name in [
        "film.stack",
        "server.rack",
        "sparkles",
        "puzzlepiece.extension",
        "arrow.triangle.2.circlepath",
        "wifi",
        "no.such.symbol",
    ] {
        let problems = GtkLinux.check(&with_icon(&gallery, name), &linux());
        let rejected = problems.iter().any(|problem| {
            problem.is_error()
                && problem
                    .message
                    .starts_with(&format!("the GTK icon set has no `{name}`"))
        });
        assert_eq!(rejected, name == "no.such.symbol", "{name}: {problems:?}");
    }
    let ui = bern_backend_gtk::Generator::new(&with_icon(&gallery, "film.stack"))
        .generate(0, "bern_gtk::protocol::ProtocolDescriptor::default()");
    assert!(ui.contains("\"film.stack\""));
}

/// Where the planner listens, its build carries an agent skill beside
/// `bin/` listing the shell's and the modules' commands, and the packages
/// carry it too; without the channel there is none, and an earlier one is
/// removed.
#[test]
fn the_build_carries_an_agent_skill_where_the_app_listens() {
    let root = workspace();
    let (config, app) = example("planner");
    let target = config
        .targets
        .iter()
        .find(|target| target.platform == "linux")
        .unwrap()
        .clone();
    assert_eq!(target.channels, ["ipc"]);
    let output = root.join("target/bern-test/gtk-skill");
    let context = |target: TargetConfig| BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: String::new(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let skill = output.join("skills/planner/SKILL.md");
    let plan = GtkLinux.plan(&app, &context(target.clone())).unwrap();
    assert!(plan.products.contains(&skill));
    let written = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Write { path, contents } if *path == skill => {
                Some(String::from_utf8(contents.clone()).unwrap())
            }
            _ => None,
        })
        .expect("the plan writes the skill");
    for expected in [
        "---\nname: planner\ndescription: \"Operate 计划 / Planner (dev.bern.planner)",
        "Relative to this file: `../../bin/planner`.",
        "at `/opt/dev.bern.planner/bin/planner`",
        "### `planner planner rename`\n\nRename the plan.\n\n- `--title <text>`",
        "Errors: `empty_title`.",
        "### `planner notes add`\n\nAdd a note and return its id.",
        "### `planner modules set-enabled`",
        "| `title` | `text` | Title of the plan, shown above the notes. |",
        "### `planner ui activate`",
        "Interface languages, for `ui set-language`: `zh-Hans`, `en`.",
    ] {
        assert!(
            written.contains(expected),
            "the skill lacks `{expected}`:\n{written}"
        );
    }
    // Without the channel the programs cannot reach the app: no skill, and
    // the folder of an earlier build goes.
    let quiet = TargetConfig {
        channels: Vec::new(),
        ..target
    };
    let plan = GtkLinux.plan(&app, &context(quiet)).unwrap();
    assert!(!plan.products.contains(&skill));
    assert!(plan.steps.iter().any(|step| matches!(
        step,
        BuildStep::RemoveIfExists { path } if *path == output.join("skills")
    )));
    assert!(
        !plan
            .steps
            .iter()
            .any(|step| matches!(step, BuildStep::Write { path, .. } if *path == skill))
    );
}

const STAGE_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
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

/// A status item whose menu has every kind of item, branch and row.
const STATUS_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Button(id: add, label: tr! { "en" => "Add" }) => app.add()
            }
            StatusItem(icon: "star", label: tr! { "en" => "Stage: {n}"; n: app.count }, login_item: true) {
                CommandItem(id: status_add, label: tr! { "en" => "Add" }, checked: app.count > 2) => app.add()
                Divider
                CommandMenu(label: tr! { "en" => "More" }) {
                    if app.count > 0 {
                        CommandItem(id: more, label: tr! { "en" => "Add more" }, enabled: app.count < 9) => app.add()
                    } else {
                        Divider
                    }
                }
                ForEach(items: app.entries, key: id) |entry| {
                    CommandItem(id: entry, label: tr! { "en" => "Open {name}"; name: entry.name }) => windows.main.open()
                }
                if let Some(pinned) = app.pinned {
                    CommandItem(id: pinned, label: tr! { "en" => "Pinned {name}"; name: pinned.name }) => app.add()
                } else {
                    Divider
                }
                match app.mood {
                    Mood::Busy { task } => {
                        CommandItem(id: task, label: tr! { "en" => "Busy with {task}"; task: task }) => app.add()
                    }
                    _ => { Divider }
                }
            }
        }
    }
}
"#;

const STAGE_UI: &str = r#"
use bern::prelude::*;

style! {
    Button.stage {
        background: accent,
        corner: 10,
    }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Button(id: mini, label: tr! { "en" => "Add" }, variant: stage) => app.add()
            }
        }
    }
}
"#;

/// Content smaller than the window, written directly in it: a column, a
/// component's centered column and a stack, through a condition.
const PLACE_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                if app.count > 1 {
                    Stack(align: bottom) {
                        Button(id: layer, label: tr! { "en" => "Layer" }) => app.add()
                    }
                } else if app.count > 0 {
                    centered(app: app)
                } else {
                    Column(gap: 12, padding: 24) {
                        Column(align: trailing) {
                            Text(content: tr! { "en" => "Inner" })
                        }
                        Button(id: add, label: tr! { "en" => "Add" }) => app.add()
                    }
                }
            }
        }
    }
}

#[component]
pub fn centered(app: stage::Client) -> impl View {
    ui! {
        Column(gap: 12, align: center) {
            Button(id: centered, label: tr! { "en" => "Centered" }) => app.add()
        }
    }
}
"#;

/// A drop area that opens videos, around a grid that asks to `reflow`,
/// written directly in the window.
const DROP_UI: &str = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub file: MediaSource,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Drop(id: clip, label: tr! { "en" => "Drop a Video" }, value: draft.file, files: "video", opens: true) {
                    Grid(min_width: 120, reflow: smooth) {
                        Text(content: tr! { "en" => "Clip" })
                    }
                } => app.add()
            }
        }
    }
}
"#;

/// Two tab views whose middle tab is under a condition, one with a
/// fallback and one without.
const TABS_UI: &str = r#"
use bern::prelude::*;

#[bern::value]
pub enum Pick {
    A,
    B,
    C,
}

#[bern::session]
pub struct Draft {
    pub plain: Pick,
    pub backed: Pick,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Tabs(id: plain, selection: draft.plain) {
                    Tab(value: Pick::A, label: tr! { "en" => "A" }) {
                        Text(content: tr! { "en" => "A" })
                    }
                    if app.count > 0 {
                        Tab(value: Pick::B, label: tr! { "en" => "B" }) {
                            Text(content: tr! { "en" => "B" })
                        }
                    }
                    Tab(value: Pick::C, label: tr! { "en" => "C" }) {
                        Text(content: tr! { "en" => "C" })
                    }
                }
            }
            Window(id: other, title: tr! { "en" => "Other" }, initial: open) {
                Tabs(id: backed, selection: draft.backed, fallback: Pick::C) {
                    Tab(value: Pick::A, label: tr! { "en" => "A" }) {
                        Text(content: tr! { "en" => "A" })
                    }
                    if app.count > 0 {
                        Tab(value: Pick::B, label: tr! { "en" => "B" }) {
                            Text(content: tr! { "en" => "B" })
                        }
                    }
                    Tab(value: Pick::C, label: tr! { "en" => "C" }) {
                        Text(content: tr! { "en" => "C" })
                    }
                }
            }
        }
    }
}
"#;

/// Two sidebars: one whose header only names the window, one whose header
/// is content.
const SIDEBAR_UI: &str = r#"
use bern::prelude::*;

#[bern::value]
pub enum Pick {
    A,
    B,
}

#[bern::session]
pub struct Draft {
    pub named: Pick,
    pub filled: Pick,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                SplitView {
                    Sidebar(id: named, selection: draft.named) {
                        SidebarHeader(role: title) {
                            Text(content: tr! { "en" => "Stage" }, style: headline)
                        }
                        SidebarItem(value: Pick::A, label: tr! { "en" => "A" }, icon: "house")
                        SidebarItem(value: Pick::B, label: tr! { "en" => "B" }, icon: "calendar")
                    }
                    Detail {
                        Text(content: tr! { "en" => "Detail" })
                    }
                }
            }
            Window(id: other, title: tr! { "en" => "Other" }, initial: open) {
                SplitView {
                    Sidebar(id: filled, selection: draft.filled) {
                        SidebarHeader {
                            Text(content: tr! { "en" => "Shelf" })
                        }
                        SidebarItem(value: Pick::A, label: tr! { "en" => "A" }, icon: "house")
                        SidebarItem(value: Pick::B, label: tr! { "en" => "B" }, icon: "calendar")
                    }
                    Detail {
                        Text(content: tr! { "en" => "Detail" })
                    }
                }
            }
        }
    }
}
"#;

/// A window that rests after three seconds and holds landscape, over a
/// picture where a resting mouse lets it rest after one.
const IDLE_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open, idle_after: 3, landscape: true) {
                Button(id: picture, label: tr! { "en" => "Picture" }, idle_area: 1) {
                    Spacer
                } => app.add()
            }
        }
    }
}
"#;

/// The stage engine the generated application instantiates.
const STAGE_CORE: &str = r#"
use stage_protocol::stage::{self, State};

pub struct Engine {
    state: State,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            state: State {
                count: 0,
                entries: Vec::new(),
                pinned: None,
                mood: stage::Mood::Calm,
            },
        }
    }
}

impl stage::Commands for Engine {
    fn add(&mut self) -> Result<(), bern::CommandError> {
        Ok(())
    }
}

impl stage::Engine for Engine {
    fn state(&self) -> &State {
        &self.state
    }
}
"#;
/// A project of the interface `ui` over a small protocol, compiled from
/// sources written under `dir`.
fn stage_project(dir: &Path, ui: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    stage_project_with(dir, ui, &[], "")
}

/// A stage project with `files` beside its `Bern.toml` and `extra` at the
/// end of it.
fn stage_project_with(
    dir: &Path,
    ui: &str,
    files: &[(&str, &str)],
    extra: &str,
) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (name, contents) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    let bern = workspace().join("crates/bern");
    for (package, source, dependencies) in [
        ("stage-protocol", STAGE_PROTOCOL, "bern = { path = %q }"),
        ("stage-ui", ui, ""),
        (
            "stage-core",
            STAGE_CORE,
            "bern = { path = %q }\nstage-protocol = { path = \"../stage-protocol\" }",
        ),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        let dependencies = dependencies.replace("%q", &format!("{:?}", bern.display().to_string()));
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "stage"
bundle_id = "dev.bern.stage"
version = "0.1.0"
name = { "en" = "Stage" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "stage-protocol"
source = "stage-protocol/src/lib.rs"

[engine]
package = "stage-core"
type = "stage_core::Engine"

[ui]
package = "stage-ui"
sources = ["stage-ui/src/lib.rs"]
root = "app"

[targets.linux]
platform = "linux"
"#
        .to_string()
            + extra,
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

/// The context building a stage project into `output`.
fn stage_context(
    config: &bern_compiler::Config,
    compiled: &bern_compiler::Compiled,
    output: &Path,
) -> BuildContext {
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.to_path_buf(),
        target: linux_target(config),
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

/// A variant of a control written directly in a window, not in a
/// component, has its style in the table as one in a component has.
#[test]
fn a_style_variant_in_a_window_is_defined() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-stage-project"), STAGE_UI);
    let target = linux_target(&config);
    let problems = GtkLinux.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-stage");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "static STYLES: &[b::StyleDef] = &[\n    b::StyleDef { name: \"buttonStage\", ",
        "b::Button(p, c, b::ButtonProps { id: \"mini\", ",
        "style: Some(&STYLES[0])",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
}

/// The status item's menu is a function that adds items as the state is
/// when the menu is built, and the application definition carries it.
#[test]
fn a_status_item_builds_its_menu() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-status-project"), STATUS_UI);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-status");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "fn status_menu(c: &b::Ctx, m: &mut b::StatusMenu) {",
        "m.sub(b::text::tr(",
        "for row in rt::as_list(",
        "let c = &c.with_local(\"entry\", Rc::new(move || row.clone()));",
        "let tag = rt::tag(&value);",
        "status_item: Some(b::StatusItemDef { label: b::str(|c| ",
        "menu: status_menu, login_item: true, shown: None, image: &[], source: None, template: None, title: None, panel: None }),",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    // With `shown`: what it reads, for the item to follow.
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-status-shown-project"),
        &STATUS_UI.replace(
            "StatusItem(icon: \"star\",",
            "StatusItem(shown: app.count > 0, icon: \"star\",",
        ),
    );
    let output = root.join("target/bern-test/gtk-status-shown");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let ui = &files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .unwrap()
        .contents;
    let ui = String::from_utf8_lossy(ui);
    assert!(ui.contains("shown: Some(|c: &b::Ctx| "), "{ui}");
    // With its own picture: the SVG's shape at each size, beside the code
    // that embeds it.
    let (config, compiled) = stage_project_with(
        &root.join("target/bern-test/gtk-status-image-project"),
        &STATUS_UI.replace(
            "StatusItem(icon: \"star\",",
            "StatusItem(image: \"art/tray.svg\",",
        ),
        &[(
            "art/tray.svg",
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#08f"/></svg>"##,
        )],
        "\n[resources]\npaths = [\"art/tray.svg\"]\n",
    );
    let output = root.join("target/bern-test/gtk-status-image");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    for side in [16, 22, 24, 32, 48, 64] {
        let file = files
            .iter()
            .find(|file| file.path == Path::new(&format!("app/src/status/{side}.png")))
            .unwrap_or_else(|| panic!("no {side} pixel picture"));
        assert_eq!(
            bern_target_api::icon::png_size(&file.contents),
            Some((side, side))
        );
    }
    let ui = &files
        .iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .unwrap()
        .contents;
    let ui = String::from_utf8_lossy(ui);
    assert!(
        ui.contains("image: &[(16, include_bytes!(\"status/16.png\")), (22, include_bytes!(\"status/22.png\"))"),
        "{ui}"
    );
}

/// A drop area that opens files, written directly in a window rather than
/// in a component, still has the desktop entry offer the application for
/// its kinds.
#[test]
fn a_drop_in_a_window_registers_its_kinds() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-drop-project"), DROP_UI);
    let output = root.join("target/bern-test/gtk-drop");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let entry = std::fs::read_to_string(output.join("Stage/dev.bern.stage.desktop")).unwrap();
    for expected in ["/stage %U\n", "MimeType=video/mp4;video/x-matroska;"] {
        assert!(entry.contains(expected), "missing `{expected}`:\n{entry}");
    }
}

/// `reflow` GTK cannot show warns in a window's own content as it does in
/// a component.
#[test]
fn reflow_in_a_window_is_checked() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-reflow-project"), DROP_UI);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(
        problems.iter().any(|problem| problem
            .message
            .ends_with("the items of this `Grid` move at once")),
        "{problems:?}"
    );
}

/// Content smaller than the window starts at its top leading corner, as on
/// the other targets. The runtime does it: the window's content, also
/// through a condition or a component, goes into the window's own parent,
/// which makes a stack without a size fill the window and leaves a button
/// at the leading edge of a column that stretches the rest (the runtime's
/// own tests check that).
#[test]
fn content_in_a_window_starts_at_its_top_leading_corner() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-place-project"), PLACE_UI);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-place");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "fn w_main(p: &b::Parent, c: &b::Ctx) {\n    b::When(p, c, ",
        "b::Layers(p, c, b::LayersProps { align: Some(\"bottom\"), width: None, height: None, ",
        "c_centered(p, &c.child(\"centered\", vec![]));",
        "b::StackProps { axis: \"column\", gap: Some(b::Num::Fixed(12.0)), padding: b::Padding { all: Some(b::Num::Fixed(24.0)), x: None, y: None }, width: None, height: None, align: None, ",
        "b::ButtonProps { id: \"add\", ",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
}

/// `Tabs` hands its `fallback` to the runtime, which moves the selection
/// there when the selected tab's branch goes, and to the first tab left
/// without one, as on the other targets (the runtime's own tests check the
/// choice).
#[test]
fn tabs_hand_their_fallback_to_the_runtime() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-tabs-project"), TABS_UI);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-tabs");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "b::Tabs(p, c, Some(\"plain\"), b::Field { session: 0, field: 0 }, None, b::build(|p, c| {",
        "b::Tabs(p, c, Some(\"backed\"), b::Field { session: 0, field: 1 }, Some(b::get(|c| rt::variant(2, vec![]))), b::build(|p, c| {",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
}

/// The sidebar's header bar already names the window, so a header that
/// only does that is left out; a header with other content stays.
#[test]
fn a_header_that_names_the_window_is_left_out() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-sidebar-project"),
        SIDEBAR_UI,
    );
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-sidebar");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    assert_eq!(ui.matches("header: None,").count(), 1, "{ui}");
    assert_eq!(ui.matches("header: Some(").count(), 1, "{ui}");
    let named = ui.find("Some(\"named\")").expect(&ui);
    let filled = ui.find("Some(\"filled\")").expect(&ui);
    assert!(ui[named..filled].contains("header: None,"), "{ui}");
}

/// The picture is an idle area of its window; neither it nor `landscape`,
/// which a desktop window has nothing to do with, warns.
#[test]
fn an_idle_area_is_watched_by_its_window() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/gtk-idle-project"), IDLE_UI);
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-idle");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "b::Decor { idle_area: Some(1.0), ..Default::default() }",
        "idle_after: Some(3.0)",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
}

#[test]
fn ruby_metadata_reaches_the_ordinary_text_runtime() {
    let root = workspace();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let ui = STAGE_UI.replace(
        "Button(id: mini, label: tr! { \"en\" => \"Add\" }, variant: stage) => app.add()",
        r#"Text(content: tr! { "en" => "字𠮷文" }, ruby: "[[1,2,\"よし\"]]")"#,
    );
    let (config, compiled) = stage_project(&target.join("bern-test/gtk-ruby-project"), &ui);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: target.join("bern-test/gtk-ruby"),
        target: linux_target(&config),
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
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let generated = files
        .iter()
        .map(|file| String::from_utf8_lossy(&file.contents))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        generated.contains("ruby: Some(b::str(|c| rt::plain(&"),
        "missing ruby getter"
    );
    assert!(generated.contains("よし"), "missing ruby metadata");
}

/// Reset is an opt-in mount/key watcher, not an unconditional path clear.
#[test]
fn navigation_reset_is_generated_only_when_requested() {
    use bern_ir::{Binding, Expr, ExprKind, Node, Prop};
    use bern_protocol::{Type, Value};
    let mut app = showcase().1.app;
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
    let plain = bern_backend_gtk::Generator::new(&app).generate(0, "{}");
    let start = plain
        .find("b::Navigation(p, c")
        .expect("navigation is generated");
    assert!(!plain[..start].contains("b::Watch(p, c"));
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
        let code = bern_backend_gtk::Generator::new(&app).generate(0, "{}");
        let watch = code
            .find("b::Watch(p, c")
            .expect("reset uses mount/change state");
        let navigation = code[watch..].find("b::Navigation(p, c").unwrap() + watch;
        assert!(
            watch < navigation,
            "the old destination must not be built first"
        );
        assert!(code[watch..navigation].contains("b::session_set(c,"));
    }
}

/// Pointer events on a video, a stack, a button and a slider, a slider's
/// hover and a player's state read in declarations.
const POINTER_UI: &str = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub level: f64,
    pub hover: Option<f64>,
}

#[bern::players]
pub struct Players {
    pub preview: Player,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, players: Players, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Column {
                    Video(id: preview, player: players.preview) {
                        DoubleTap => players.preview.pause()
                        ContextMenu {
                            MenuItem(id: replay, label: tr! { "en" => "Replay" }) => players.preview.seek(0)
                            Divider
                        }
                        WheelUp => players.preview.set_volume(1.0)
                        WheelDown => players.preview.set_volume(0.0)
                    }
                    Stack {
                        Text(content: tr! { "en" => "Layer" })
                        DoubleTap => app.add()
                        ContextMenu {
                            MenuItem(id: again, label: tr! { "en" => "Again" }) => app.add()
                        }
                        WheelUp => app.add()
                        WheelDown => app.add()
                    }
                    Button(id: wheel, label: tr! { "en" => "Wheel" }) {
                        WheelDown => app.add()
                    } => app.add()
                    Slider(id: level, label: tr! { "en" => "Level" }, value: draft.level, hover: draft.hover, min: 0, max: 1) {
                        WheelUp => app.add()
                    }
                    Progress(value: players.preview.progress)
                    if players.preview.playing {
                        Text(content: tr! { "en" => "{at} of {length}"; at: players.preview.position_ms, length: players.preview.duration })
                    }
                }
            }
        }
    }
}
"#;

/// Pointer events go on the widgets their element makes, through
/// `b::Pointer`; a button keeps its own double tap and menu and takes only
/// the wheel there; a slider takes the wheel before it scrolls its value.
#[test]
fn pointer_events_slider_hover_and_player_state_reach_the_runtime() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-pointer-project"),
        POINTER_UI,
    );
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-pointer");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    assert_eq!(ui.matches("b::Pointer(p, c, ").count(), 4, "{ui}");
    let video = &ui[ui.find("b::Pointer(p, c, ").unwrap()..ui.find("b::Video(p, c,").unwrap()];
    for expected in [
        "double_tap: Some(b::act(|c| b::media(c, b::MediaOp::Pause, \"preview\", vec![])))",
        "menu: vec![Some(b::MenuItem { id: \"replay\"",
        "b::MediaOp::Seek, \"preview\", vec![V::Int(0)]))), pick: None, paste: None }), None]",
        "wheel_up: Some(b::act(|c| b::media(c, b::MediaOp::SetVolume, \"preview\", vec![V::Float(1.0)])))",
        "wheel_down: Some(b::act(|c| b::media(c, b::MediaOp::SetVolume, \"preview\", vec![V::Float(0.0)])))",
        "capture_wheel: false }, b::build(|p, c| {",
    ] {
        assert!(video.contains(expected), "missing `{expected}`:\n{video}");
    }
    let second = ui.match_indices("b::Pointer(p, c, ").nth(1).unwrap().0;
    let stack = &ui[second..ui.find("b::Layers(p, c,").unwrap()];
    assert!(
        stack.contains("menu: vec![Some(b::MenuItem { id: \"again\""),
        "{stack}"
    );
    for expected in [
        // The button's own props carry no double tap or menu, and its
        // event is no content.
        "b::PointerProps { double_tap: None, menu: vec![], wheel_up: None, wheel_down: Some(",
        "b::Button(p, c, b::ButtonProps { id: \"wheel\", ",
        "menu: vec![], double_tap: None, cursor: None, window_drag: None, repeat: None, repeat_delay: None, repeat_interval: None }, Some(b::act(",
        "capture_wheel: true }",
        "label_hidden: false, continuous: false, vertical: false, hover: Some(b::Field { session: 0, field: 1 }) }",
        "b::player_state(\"preview\", \"progress\")",
        "rt::truthy(&b::player_state(\"preview\", \"playing\"))",
        "b::player_state(\"preview\", \"position_ms\")",
        "b::player_state(\"preview\", \"duration\")",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    assert!(!ui.contains("b::ContentButton(p, c,"), "{ui}");
    assert_eq!(ui.matches("capture_wheel: true").count(), 1, "{ui}");
    // Type-check it against the runtime where GTK is installed.
    let gtk = Command::new("pkg-config")
        .args(["--exists", "gtk4 >= 4.14", "libadwaita-1 >= 1.5"])
        .status()
        .is_ok_and(|status| status.success());
    if !gtk {
        eprintln!("GTK 4.14 and libadwaita 1.5 not installed; skipping the type check");
        return;
    }
    let result = Command::new("cargo")
        .arg("check")
        .arg("--manifest-path")
        .arg(output.join("app/Cargo.toml"))
        .arg("--target-dir")
        .arg(root.join("target/bern-glue-linux"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "rustc rejected the generated application:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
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
pub fn app(app: controls::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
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
                            Image(source: draft.picture, width: 120, height: 80, saturation: app.amount, animate: smooth)
                            Marquee(duration: 5, opacity: 0.6) {
                                Text(content: tr! { "en" => "Banner" })
                            }
                        }
                        DetailFooter {
                            Text(content: tr! { "en" => "Now playing" })
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/gtk-controls-sidebar-project");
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
        "[app]\nid = \"controls\"\nbundle_id = \"dev.bern.controls\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Controls\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"controls-protocol\"\nsource = \"controls-protocol/src/lib.rs\"\n[engine]\npackage = \"controls-core\"\ntype = \"controls_core::Engine\"\n[ui]\npackage = \"controls-ui\"\nsources = [\"controls-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.linux]\nplatform = \"linux\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-controls-sidebar");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "collapsed: Some(b::Field { session: 0, field: 1 })",
        "checked: Some(b::get(",
        "shape: b::Shape { capsule: true, height: Some(b::Num::Fixed(32.0)) }",
        "color: Some(\"status.success\")",
        "color: Some(\"status.error\")",
        "cursor: Some(\"pointer\")",
        "saturation: Some(b::Num::Bound(",
        "opacity: Some((b::Num::Bound(",
        "detail_footer: Some(",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    assert_eq!(
        generated.matches("opacity: Some((b::Num::").count(),
        1,
        "Marquee owns its opacity:\n{generated}"
    );
}

#[test]
fn player_controls_and_app_icons_generate_for_gtk() {
    let protocol = r#"
#[bern::protocol(namespace = "player_gtk", version = 1)]
pub mod player_gtk {
    use bern::protocol::*;

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "One" })]
        One,
        #[label(tr! { "en" => "Two" })]
        Two,
    }

    #[state]
    pub struct State {
        pub play_key: String,
        pub volume: f64,
        pub enabled: bool,
        pub tags: Vec<String>,
    }

    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
        fn set_volume(&mut self, value: f64) -> Result<(), CommandError>;
        fn set_enabled(&mut self, value: bool) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use player_gtk::player_gtk::{self, Mode};

style! {
    Stack.framed {
        border: border(control.border, width: 1),
        corner: 8,
    }
    Switch.bright {
        foreground: accent,
    }
}

#[bern::session]
pub struct Draft {
    pub boosting: bool,
    pub level: f64,
    pub mode: Mode,
}

#[component]
pub fn app(app: player_gtk::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Player" }, initial: open, idle_after: 3.0) {
                Column(gap: 8) {
                    Shortcut(key: "right", hold: draft.boosting, hold_after: 0.35, quiet: true) => app.toggle()
                    Tooltip(content: tr! { "en" => "Play" }, keys: app.play_key, placement: above) {
                        IconButton(id: play, icon: "icons/custom.svg", label: tr! { "en" => "Play" }) => app.toggle()
                    }
                    Menu(id: speed, label: tr! { "en" => "1.0x" }, style: icon, bold: true, placement: above) {
                        MenuItem(id: fast, label: tr! { "en" => "2.0x" }, icon: "arrow.uturn.backward") => app.toggle()
                    }
                    PopoverButton(id: vol_pop, icon: "plus.circle", label: tr! { "en" => "Volume" }, placement: above) {
                        Slider(
                            id: vol,
                            label: tr! { "en" => "Volume" },
                            label_hidden: true,
                            axis: vertical,
                            current: app.volume,
                            min: 0.0,
                            max: 1.0
                        ) => app.set_volume(app.volume)
                    }
                    Switch(id: sw, label: tr! { "en" => "Bright" }, checked: app.enabled, variant: bright) => app.set_enabled(app.enabled)
                    Picker(id: seg, label: tr! { "en" => "Mode" }, value: draft.mode, style: segmented, shape: capsule)
                    Picker(id: ch, label: tr! { "en" => "Chips" }, value: draft.mode, style: chips, shape: capsule)
                    LanguagePicker(id: lang, label: tr! { "en" => "Language" })
                    Stack(variant: framed, height: 120) {
                        NativeView(id: canvas, label: tr! { "en" => "Canvas" }, gtk: "canvas.rs") {
                            NativeValue(name: tags, value: app.tags)
                            NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.toggle()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let native_rs = r#"
pub fn build(_props: &Props, _actions: &Actions, _theme: &Theme) -> gtk::Widget {
    gtk::Box::new(gtk::Orientation::Vertical, 0).into()
}
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 3l14 9-14 9V3z" fill="currentColor"/></svg>"#;
    let root = workspace();
    let dir = root.join("target/bern-test/gtk-player-controls-project");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("player-gtk", protocol),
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
    std::fs::write(dir.join("player-ui/src/canvas.rs"), native_rs).unwrap();
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/custom.svg"), svg).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"player\"\nbundle_id = \"dev.bern.player\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Player\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"player-gtk\"\nsource = \"player-gtk/src/lib.rs\"\n[engine]\npackage = \"player-core\"\ntype = \"player_core::Engine\"\n[ui]\npackage = \"player-ui\"\nsources = [\"player-ui/src/lib.rs\"]\nroot = \"app\"\n[resources]\npaths = [\"icons/custom.svg\"]\n[targets.linux]\nplatform = \"linux\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-player-controls");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "pub(crate) static APP_ICONS: &[(&str, &str)]",
        "\"icons/custom.svg\"",
        "hold: Some(b::Field { session: 0, field: 0 }), hold_after: Some(0.35)",
        "placement: Some(\"above\")",
        "bound_keys: Some(b::str(",
        "bold: true",
        "vertical: true",
        "look: Some(&STYLES[0])",
        "widget.set_vexpand(true);",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn menu_bar_generates_native_gtk_popover_menu_bar() {
    let root = workspace();
    let dir = root.join("target/bern-test/gtk-menu-bar-project");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "menus", version = 1)]
pub mod menus {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub active: bool,
        pub open_key: String,
    }

    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: menus::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Menus" }, initial: open) {
                Column {
                    if window.menu_bar {
                        Text(content: tr! { "en" => "Native menu bar" })
                    }
                }
            }
            MenuBar {
                CommandMenu(role: file) {
                    CommandItem(id: bump, label: tr! { "en" => "Bump" }, shortcut: app.open_key, enabled: app.count < 10) => app.bump()
                }
                CommandMenu(label: tr! { "en" => "Tools" }) {
                    CommandItem(id: toggle, label: tr! { "en" => "Active" }, checked: app.active, shortcut: "cmd+t") => app.toggle()
                    Divider
                    CommandMenu(label: tr! { "en" => "More" }) {
                        if app.active {
                            CommandItem(id: extra, label: tr! { "en" => "Extra" }) => app.bump()
                        }
                    }
                }
                CommandMenu(role: about) {
                    CommandItem(id: about, label: tr! { "en" => "About" }) => windows.main.open()
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("menus-gtk", protocol),
        ("menus-ui", ui),
        ("menus-core", ""),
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
id = "menus"
bundle_id = "dev.bern.menus"
version = "0.1.0"
name = { "en" = "Menus" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "menus-gtk"
source = "menus-gtk/src/lib.rs"

[engine]
package = "menus-core"
type = "menus_core::Engine"

[ui]
package = "menus-ui"
sources = ["menus-ui/src/lib.rs"]
root = "app"

[targets.linux]
platform = "linux"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-menu-bar");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "fn menu_bar(c: &b::Ctx, m: &mut b::MenuBarBuilder) {",
        "menu_bar: Some(menu_bar),",
        "m.menu(Some(\"file\"), String::new(), |m| {",
        "m.menu(Some(\"about\"), String::new(), |m| {",
        "Some(\"cmd+t\".into())",
        "Some(rt::as_text(&c.engine(2)))",
        "m.divider();",
        "m.sub(",
        "b::Text(p, c, b::TextProps {",
    ] {
        assert!(
            generated.contains(expected),
            "GTK MenuBar lacks `{expected}`:\n{generated}"
        );
    }
    assert!(!generated.contains("c.window(\"menu_bar\")"), "{generated}");
}

/// `ScrollView` passes `page`, `wheel: cross`, and `drag_scroll` (both literal
/// and dynamic boolean bindings) into `b::ScrollProps`.
#[test]
fn scroll_view_generates_page_cross_wheel_and_drag_scroll() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct Shelf {
    pub page: i64,
    pub drag: bool,
    pub browsing: bool,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] shelf: Shelf) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Shelf" }, initial: open) {
                Column {
                    ScrollView(axis: horizontal, page: shelf.page, wheel: cross, drag_scroll: true, browsing: shelf.browsing) {
                        Row(gap: 12) {
                            Text(content: tr! { "en" => "Item" })
                        }
                    }
                    ScrollView(axis: horizontal, wheel: axis, drag_scroll: shelf.drag) {
                        Row(gap: 12) {
                            Text(content: tr! { "en" => "Item" })
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-scroll-props-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-scroll-props");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "browsing: Some(b::Field { session: 0, field: 2 }), page: Some(b::Field { session: 0, field: 0 }), cross_wheel: true, drag_scroll: Some(b::get(|c| V::Bool(true)))",
        "browsing: None, page: None, cross_wheel: false, drag_scroll: Some(b::get(|c| c.session(0, 1)))",
    ] {
        assert!(
            generated.contains(expected),
            "GTK ScrollView lacks `{expected}`:\n{generated}"
        );
    }
}

/// Dynamic `shortcut` expressions on `CommandItem` borrow the evaluated
/// `Value` when calling `rt::as_text`.
#[test]
fn command_item_dynamic_shortcut_borrows_value() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct Keys {
    pub open_key: String,
    pub alt_key: String,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] keys: Keys) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Keys" }, initial: open) {
                Button(id: add, label: tr! { "en" => "Add" }) => app.add()
            }
            MenuBar {
                CommandMenu(role: file) {
                    CommandItem(id: open_item, label: tr! { "en" => "Open" }, shortcut: keys.open_key) => app.add()
                    CommandItem(id: alt_item, label: tr! { "en" => "Alt" }, shortcut: if app.count > 0 { keys.open_key } else { keys.alt_key }) => app.add()
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-cmd-key-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-cmd-key");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "Some(rt::as_text(&c.session(0, 0)))",
        "Some(rt::as_text(&(if rt::truthy(&rt::gt(c.engine(0), V::Int(0))) { c.session(0, 0) } else { c.session(0, 1) })))",
    ] {
        assert!(
            generated.contains(expected),
            "GTK CommandItem dynamic shortcut lacks `{expected}`:\n{generated}"
        );
    }
    assert!(
        !generated.contains("Some(rt::as_text(c.") && !generated.contains("Some(rt::as_text(("),
        "GTK CommandItem dynamic shortcut must borrow its value:\n{generated}"
    );
}

/// Borderless floating windows, horizontal resizing, dynamic height,
/// backdrop/appearance, attached top/bottom windows, `window.hovered`, and
/// `Text(effect:)` all reach `bern-gtk` declarations cleanly.
#[test]
fn borderless_floating_attached_windows_hovered_and_text_effect() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct PanelDraft {
    pub expanded: bool,
    pub pinned: bool,
    pub theme_mode: String,
    pub surface_mode: String,
    pub text_fx: String,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: PanelDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open, width: 960, height: 720) {
                Column {
                    Text(content: tr! { "en" => "Main" }, effect: "shadow")
                    Button(id: open_panel, label: tr! { "en" => "Open" }) => windows.floating.open()
                }
            }
            Window(
                id: floating,
                title: tr! { "en" => "Floating" },
                initial: closed,
                chrome: borderless,
                width: 420,
                min_width: 320,
                max_width: 720,
                min_height: 72,
                max_height: 220,
                height: if draft.expanded { 140 } else { 72 },
                resizable: horizontal,
                always_on_top: draft.pinned,
                skip_taskbar: true,
                backdrop: draft.surface_mode,
                appearance: draft.theme_mode,
                persist_frame: true,
                hover_leave_delay: 0.14
            ) {
                Column {
                    if window.hovered {
                        Text(content: tr! { "en" => "Hovered" }, effect: "outline")
                    } else {
                        Text(content: tr! { "en" => "Idle" }, effect: draft.text_fx)
                    }
                }
            }
            Window(
                id: top_bar,
                title: tr! { "en" => "Top Bar" },
                chrome: borderless,
                attach_to: floating,
                attach_edge: top,
                attach_gap: 6,
                attach_inset: 12,
                pass_through: true,
                no_activate: true,
                shown: window.hovered,
                backdrop: "acrylic",
                height: 36
            ) {
                Text(content: tr! { "en" => "Top" }, effect: "shadow")
            }
            Window(
                id: bottom_bar,
                title: tr! { "en" => "Bottom Bar" },
                chrome: borderless,
                attach_to: floating,
                attach_edge: bottom,
                attach_gap: 4,
                attach_inset: 8,
                shown: app.count > 0,
                height: 28
            ) {
                Text(content: tr! { "en" => "Bottom" }, effect: "none")
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-borderless-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-borderless");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "max_width: Some(720.0), max_height: Some(220.0), resizable: b::WindowResizable::Horizontal",
        "borderless: true, always_on_top: Some(|c: &b::Ctx| rt::truthy(&c.session(0, 1))), skip_taskbar: true",
        "backdrop: Some(|c: &b::Ctx| rt::plain(&c.session(0, 3)))",
        "appearance: Some(|c: &b::Ctx| rt::plain(&c.session(0, 2)))",
        "dynamic_height: Some(|c: &b::Ctx| rt::as_f64(&(if rt::truthy(&c.session(0, 0)) { V::Int(140) } else { V::Int(72) })))",
        "persist_frame: true, hover_leave_delay: Some(0.14)",
        "attach_to: Some(\"floating\"), attach_edge: Some(b::AttachEdge::Top), attach_gap: 6.0, attach_inset: 12.0, pass_through: true, no_activate: true, shown: Some(|c: &b::Ctx| rt::truthy(&c.window(\"hovered\")))",
        "attach_to: Some(\"floating\"), attach_edge: Some(b::AttachEdge::Bottom), attach_gap: 4.0, attach_inset: 8.0, pass_through: false, no_activate: false, shown: Some(|c: &b::Ctx| rt::truthy(&rt::gt(c.engine(0), V::Int(0))))",
        "c.window(\"hovered\")",
        "effect: Some(b::str(|c| rt::plain(&V::Text(\"shadow\".into()))))",
        "effect: Some(b::str(|c| rt::plain(&V::Text(\"outline\".into()))))",
        "effect: Some(b::str(|c| rt::plain(&c.session(0, 4))))",
        "effect: Some(b::str(|c| rt::plain(&V::Text(\"none\".into()))))",
    ] {
        assert!(
            generated.contains(expected),
            "GTK borderless/attached generation lacks `{expected}`:\n{generated}"
        );
    }
    // Attached windows are never marked initial_open.
    let top_line = generated
        .lines()
        .find(|line| line.contains("id: \"top_bar\""))
        .expect("top_bar WindowDef");
    assert!(top_line.contains("initial_open: false"), "{top_line}");
}

#[test]
fn text_align_and_container_max_width_generate_for_gtk() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct Draft {
    pub limit: i64,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Layout" }, initial: open, width: 800, height: 600) {
                Column(align: center, gap: 12) {
                    Column(max_width: 560, gap: 8) {
                        Text(content: tr! { "en" => "Default" })
                        Text(content: tr! { "en" => "Leading" }, align: leading)
                        Text(content: tr! { "en" => "Centered" }, align: center)
                        Text(content: tr! { "en" => "Trailing" }, align: trailing)
                    }
                    Row(max_width: draft.limit, gap: 8) {
                        Text(content: tr! { "en" => "Dynamic" })
                    }
                    ScrollView(axis: horizontal) {
                        Row(max_width: 480, gap: 8) {
                            ForEach(items: app.entries, key: id) |entry| {
                                Text(content: entry.name)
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
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-text-align-max-width-src"),
        ui,
    );
    let app = bern_target_api::style::for_platforms(&compiled.app, &["linux"]);
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-text-align-max-width");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "align: None, ..Default::default() }",
        "align: Some(\"leading\"), ..Default::default() }",
        "align: Some(\"center\"), ..Default::default() }",
        "align: Some(\"trailing\"), ..Default::default() }",
        "max_width: Some(b::Num::Fixed(560.0)) }",
        "max_width: Some(b::Num::Bound(b::get(|c| c.session(0, 0)))) }",
        "b::LazyRowProps { gap: Some(b::Num::Fixed(8.0)), padding: b::Padding { all: None, x: None, y: None }, width: None, height: None, align: None, animate: None, max_width: Some(b::Num::Fixed(480.0)) }",
    ] {
        assert!(
            generated.contains(expected),
            "GTK generation lacks `{expected}`:\n{generated}"
        );
    }
}

/// `ScrollView` passes `scroll_to`, `scroll_key`, `arrival: nudge`, `anchor`,
/// and `restore_key` into `b::ScrollProps`, and the `"scope"` icon passes GTK checks.
#[test]
fn scroll_view_generates_scroll_to_and_scroll_key() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct LocateDraft {
    pub target_id: i64,
    pub scroll_token: i64,
    pub restore: String,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: LocateDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Locate" }, initial: open) {
                Column {
                    IconButton(id: locate, icon: "scope", label: tr! { "en" => "Locate" }) => draft.scroll_token.add(1)
                    ScrollView(
                        scroll_to: draft.target_id,
                        scroll_key: draft.scroll_token,
                        arrival: nudge,
                        anchor: 0.35,
                        restore_key: draft.restore,
                    ) {
                        Column {
                            Text(content: tr! { "en" => "Item" })
                        }
                    }
                    ScrollView(scroll_to: 42, scroll_key: draft.scroll_token) {
                        Column {
                            Text(content: tr! { "en" => "Literal" })
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-scroll-to-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-scroll-to");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "position: None, arrival_nudge: true,",
        "anchor: Some(0.35),",
        "restore_key: Some(b::str(|c| rt::key_text(&c.session(0, 2)))), scroll_to: Some(b::get(|c| c.session(0, 0))), scroll_key: Some(b::get(|c| c.session(0, 1)))",
        "restore_key: None, scroll_to: Some(b::get(|c| V::Int(42))), scroll_key: Some(b::get(|c| c.session(0, 1)))",
        "icon: \"scope\"",
    ] {
        assert!(
            generated.contains(expected),
            "GTK ScrollView scroll_to generation lacks `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn floating_tool_window_drag_area_hide_on_deactivate_and_multi_generate_for_gtk() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct ToolDraft {
    pub auto_hide: bool,
    pub key: String,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: ToolDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column {
                    Button(id: open_tool, label: tr! { "en" => "Open" }) => windows.tool.open(draft.key)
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
                hide_on_deactivate: draft.auto_hide,
                snap_to_edges: draft.auto_hide,
                multi: true
            ) {
                tool_view(windows: windows)
            }
        }
    }
}

#[component]
pub fn tool_view(windows: AppWindows, #[session] draft: ToolDraft) -> impl View {
    ui! {
        Column {
            WindowDragArea {
                Row {
                    Text(content: window.key)
                    Button(id: close_self, label: tr! { "en" => "Close" }) => windows.tool.close(window.key)
                }
            }
            Switch(id: auto_hide, label: tr! { "en" => "Auto hide" }, value: draft.auto_hide)
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-multi-drag-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-multi-drag");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    for expected in [
        "b::WindowDragArea(p, c,",
        "c.window(\"key\")",
        "b::open_window_keyed(c, \"tool\", &rt::plain(&c.session(0, 1)))",
        "b::activate_window_keyed(c, \"tool\", &rt::plain(&V::Text(\"inspector\".into())))",
        "b::toggle_fullscreen_keyed(c, \"tool\", &rt::plain(&V::Text(\"inspector\".into())))",
        "b::activate_window(c, \"main\")",
        "b::close_window_keyed(c, \"tool\", &rt::plain(&c.window(\"key\")))",
        "has_drag_area: true, hide_on_deactivate: Some(|c: &b::Ctx| rt::truthy(&c.session(0, 0))), snap_to_edges: Some(|c: &b::Ctx| rt::truthy(&c.session(0, 0))), multi: true",
        "has_drag_area: false, hide_on_deactivate: None, snap_to_edges: None, multi: false",
    ] {
        assert!(
            generated.contains(expected),
            "GTK floating tool / multi-window generation lacks `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn hover_state_and_button_window_drag_reach_gtk_runtime() {
    let root = workspace();
    let ui_src = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub zone_hovered: bool,
    pub combo_hovered: bool,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "HoverAndDrag" }, initial: open) {
                Column {
                    Row {
                        Hover(hovered: draft.zone_hovered)
                        Text(content: tr! { "en" => "Zone" })
                    }
                    Stack {
                        Hover(hovered: draft.combo_hovered, delay: 0.4) => app.add()
                        Button(id: drag_btn, label: tr! { "en" => "Drag" }, window_drag: !window.fullscreen) {
                            DoubleTap => app.add()
                            Text(content: tr! { "en" => "Surface" })
                        } => app.add()
                    }
                    Button(id: plain_btn, label: tr! { "en" => "Plain" }) => app.add()
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-hover-drag-project"),
        ui_src,
    );
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-hover-drag");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    for file in GtkLinux.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/src/ui.rs")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    assert!(
        ui.contains("hover: None, hover_state: Some(b::Field { session: 0, field: 0 })"),
        "{ui}"
    );
    assert!(
        ui.contains("hover_state: Some(b::Field { session: 0, field: 1 })"),
        "{ui}"
    );
    assert!(ui.contains("window_drag: Some("), "{ui}");
    assert!(ui.contains("window_drag: None"), "{ui}");
}

#[test]
fn gtk_window_set_dynamic_color_generates_binding_and_adwaita_fallback_accent() {
    let root = workspace();
    let ui_src = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, dynamic_color: app.count > 0) {
            Window(id: main, title: tr! { "en" => "DynamicColor" }, initial: open) {
                Text(content: tr! { "en" => "Hello" })
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-dynamic-color-project"),
        ui_src,
    );
    let problems = GtkLinux.check(&compiled.app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let output = root.join("target/bern-test/gtk-dynamic-color");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&compiled.app, &context).unwrap();
    let ui = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(ui.contains("dynamic_color: Some(|c: &b::Ctx|"), "{ui}");
    assert!(
        ui.contains("fallback_accent: ((53, 132, 228), (120, 174, 237)),"),
        "missing default Adwaita Blue fallback_accent:\n{ui}"
    );
    assert!(
        !ui.contains("(234, 234, 234)"),
        "fallback_accent must not use low-contrast #EAEAEA:\n{ui}"
    );

    let mut branded = compiled.app.clone();
    branded.theme.brand_seed = Some(bern_ir::Srgb {
        red: 0x10,
        green: 0x80,
        blue: 0x60,
    });
    let branded_files = GtkLinux.generate(&branded, &context).unwrap();
    let branded_ui = String::from_utf8(
        branded_files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        branded_ui.contains("brand_seed: None,"),
        "dynamic_color-bound apps must not emit static AppDef.brand_seed:\n{branded_ui}"
    );
    assert!(
        !branded_ui.contains("brand_seed: Some((16, 128, 96)),"),
        "static brand_seed would permanently override system accent when dynamic_color is true:\n{branded_ui}"
    );
    assert!(
        branded_ui.contains("fallback_accent: ((16, 128, 96), (16, 128, 96)),"),
        "brand_seed should override fallback_accent:\n{branded_ui}"
    );

    let mut static_branded = branded;
    static_branded.windows.dynamic_color = None;
    let static_files = GtkLinux.generate(&static_branded, &context).unwrap();
    let static_ui = String::from_utf8(
        static_files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        static_ui.contains("brand_seed: Some((16, 128, 96)),"),
        "apps without dynamic_color binding should keep static AppDef.brand_seed:\n{static_ui}"
    );
}

#[test]
fn scroll_view_generates_clip() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct ClipDraft {
    pub clipped: bool,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Clip" }, initial: open) {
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
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-scroll-clip-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-scroll-clip");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&app, &context).unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    for expected in [
        "scroll_to: None, scroll_key: None, clip: None",
        "scroll_to: None, scroll_key: None, clip: Some(b::get(|c| V::Bool(true)))",
        "scroll_to: None, scroll_key: None, clip: Some(b::get(|c| c.session(0, 0)))",
    ] {
        assert!(
            generated.contains(expected),
            "GTK ScrollView lacks `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn button_and_icon_button_generate_repeat_props() {
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage;

#[bern::session]
pub struct RepeatDraft {
    pub can_repeat: bool,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: RepeatDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Repeat" }, initial: open) {
                Column {
                    Button(id: plain_btn, label: tr! { "en" => "Plain" }) => app.add()
                    Button(
                        id: step_btn,
                        label: tr! { "en" => "Step" },
                        repeat: true,
                        repeat_delay: 0.4,
                        repeat_interval: 0.08
                    ) => app.add()
                    Button(
                        id: content_btn,
                        label: tr! { "en" => "Hold" },
                        repeat: draft.can_repeat
                    ) {
                        Text(content: tr! { "en" => "Hold" })
                    } => app.add()
                    IconButton(
                        id: step_icon,
                        icon: "plus",
                        label: tr! { "en" => "Plus" },
                        repeat: draft.can_repeat,
                        repeat_delay: 0.25,
                        repeat_interval: 0.05
                    ) => app.add()
                    IconButton(
                        id: plain_icon,
                        icon: "minus",
                        label: tr! { "en" => "Minus" }
                    ) => app.add()
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-repeat-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-repeat");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&app, &context).unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    for expected in [
        "id: \"plain_btn\",",
        "window_drag: None, repeat: None, repeat_delay: None, repeat_interval: None",
        "id: \"step_btn\",",
        "repeat: Some(b::get(|c| V::Bool(true))), repeat_delay: Some(0.4), repeat_interval: Some(0.08)",
        "b::ContentButton(p, c, b::ContentButtonProps { id: \"content_btn\",",
        "repeat: Some(b::get(|c| c.session(0, 0))), repeat_delay: None, repeat_interval: None",
        "b::IconButton(p, c, b::IconButtonProps { id: \"step_icon\",",
        "repeat: Some(b::get(|c| c.session(0, 0))), repeat_delay: Some(0.25), repeat_interval: Some(0.05)",
        "b::IconButton(p, c, b::IconButtonProps { id: \"plain_icon\",",
        "color: None, repeat: None, repeat_delay: None, repeat_interval: None",
    ] {
        assert!(
            generated.contains(expected),
            "GTK repeat generation lacks `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn dynamic_menu_items_generate_with_control_flow() {
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Dynamic Menu" }, initial: open) {
                Column {
                    Menu(id: plain_menu, label: tr! { "en" => "Static" }) {
                        MenuItem(id: static_one, label: tr! { "en" => "One" }) => app.add()
                    }
                    Menu(id: dyn_menu, label: tr! { "en" => "Actions" }, hide_disabled: true) {
                        if app.count > 0 {
                            MenuItem(id: reset_item, label: tr! { "en" => "Reset" }, shortcut: "cmd+r") => app.add()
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
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-dyn-menu-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-dyn-menu");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&app, &context).unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    for expected in [
        "b::Menu(p, c, b::MenuProps { id: \"plain_menu\",",
        "b::menu_dynamic(p, c, b::MenuProps { id: \"dyn_menu\",",
        "hide_disabled: true,",
        "let mut out: Vec<Option<b::DynamicMenuEntry>> = Vec::new();",
        "Some(b::MenuShortcut::Fixed(\"cmd+r\"))",
        "out.push(None);",
        "if let Some(value) = rt::some(",
        "let tag = rt::tag(&value);",
        "for row in rt::as_list(",
        "let key = rt::key_text(&rt::at(row.clone(), &[0]));",
        ".with_local(\"entry\", Rc::new(move || row.clone())).with_key(Rc::new(move || key.clone()));",
        "out.push(Some(b::DynamicMenuEntry { ctx: c.clone(), item: b::MenuItem { id: \"row_item\",",
    ] {
        assert!(
            generated.contains(expected),
            "GTK dynamic Menu generation lacks `{expected}`:\n{generated}"
        );
    }
}

#[test]
fn text_input_and_search_auto_focus_generate_for_gtk() {
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
    pub note: String,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Auto Focus" }, initial: open) {
                Column {
                    Button(id: go, label: tr! { "en" => "Go" }, default_focus: true) => app.add()
                    TextInput(id: focused_note, label: tr! { "en" => "Note" }, value: draft.note, auto_focus: true)
                    TextInput(id: plain_note, label: tr! { "en" => "Plain" }, value: draft.note)
                    Search(id: focused_search, value: draft.query, prompt: tr! { "en" => "Find" }, auto_focus: true)
                    Search(id: plain_search, value: draft.query, prompt: tr! { "en" => "Other" })
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let (config, compiled) = stage_project(&root.join("target/bern-test/gtk-auto-focus-src"), ui);
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-auto-focus");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&app, &context).unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        generated.contains("b::default_focus(c, \"go\");"),
        "{generated}"
    );
    assert!(
        generated.contains("b::auto_focus(c, \"focused_note\");"),
        "{generated}"
    );
    assert!(
        generated.contains("b::auto_focus(c, \"focused_search\");"),
        "{generated}"
    );
    assert!(
        !generated.contains("b::auto_focus(c, \"plain_note\");"),
        "{generated}"
    );
    assert!(
        !generated.contains("b::auto_focus(c, \"plain_search\");"),
        "{generated}"
    );
}

#[test]
fn stack_hover_scale_and_shadow_generate_for_gtk() {
    let ui = r#"
use bern::prelude::*;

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
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Hover Stack" }, initial: open) {
                Column(gap: 12) {
                    Stack(variant: poster) {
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
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/gtk-stack-hover-scale-shadow-src"),
        ui,
    );
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/gtk-stack-hover-scale-shadow");
    let _ = std::fs::remove_dir_all(&output);
    let context = stage_context(&config, &compiled, &output);
    let files = GtkLinux.generate(&app, &context).unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path == Path::new("app/src/ui.rs"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    for expected in [
        "name: \"stackPoster\"",
        "scale: Some((1.03, 1.03))",
        "motion: Some(M_SNAPPY)",
        "shadow: Some((16.0, 6.0, 0.3))",
        "settle: Some(M_SNAPPY)",
        "name: \"stackCard\"",
        "scale: Some((1.02, 1.02))",
        "shadow: Some((18.0, 6.0, 0.28))",
    ] {
        assert!(
            generated.contains(expected),
            "GTK Stack hover generation lacks `{expected}`:\n{generated}"
        );
    }
    let gtk_style = include_str!("../../bern-gtk/src/style.rs");
    for expected in [
        "pub(crate) fn stack_needs_motion(",
        "MotionBox::wrap(widget)",
        "motion.set_shadow(effective.shadow);",
        "crate::motion::reduced()",
        "connect_notify_local(Some(\"can-target\")",
        "connect_notify_local(Some(\"sensitive\")",
        "gtk::StateFlags::INSENSITIVE",
    ] {
        assert!(
            gtk_style.contains(expected),
            "bern-gtk style.rs lacks `{expected}`"
        );
    }
}
