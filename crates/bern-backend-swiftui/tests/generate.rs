//! Generate the showcase and type-check the Swift output with the installed
//! toolchain, so generator mistakes fail here rather than in `bern build`.

use bern_backend_swiftui::{MINIMUM_IOS, MINIMUM_MACOS, SwiftUiIos, SwiftUiMacos};
use bern_ir::{Application, ResourceDef, SourceLocation};
use bern_target_api::{BuildContext, BuildPlan, BuildStep, Framework, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

use support::cache;

mod support;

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

#[test]
fn resources_must_fit_the_bundle_layout() {
    let (config, compiled) = showcase();
    let mut app: Application = compiled.app;
    let declared = SourceLocation {
        file: "Bern.toml".into(),
        line: 40,
        column: 10,
    };
    for name in [
        "en.lproj/Localizable.strings",
        "notes.lproj",
        "v1.2/clip.mp4",
        "media/clip.v2.mp4",
    ] {
        app.resources.push(ResourceDef {
            name: name.into(),
            declared: declared.clone(),
            picture: None,
        });
    }
    let macos = config.targets.iter().find(|t| t.name == "macos").unwrap();
    let problems = SwiftUiMacos.check(&app, macos);
    let messages: Vec<&str> = problems.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(problems.len(), 3, "{messages:?}");
    assert!(messages[0].contains("`en.lproj` is where the macOS bundle keeps localizations"));
    assert!(messages[1].contains("`notes.lproj`"));
    assert!(messages[2].contains("directory `v1.2` contains `.`"));
    assert!(
        problems
            .iter()
            .all(|d| d.location == Some(declared.clone()))
    );
}

#[test]
fn conditional_progress_rails_keep_the_posters_overlay_layout() {
    use bern_ir::{Element, Expr, ExprKind, IfNode, Node, Prop};
    use bern_protocol::{Type, Value};
    let (config, mut compiled) = showcase();
    let element = |kind: &str, props, children| {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: format!("test.{kind}"),
            props,
            template: None,
            children,
            action: None,
            skeleton: None,
            source: SourceLocation {
                file: "poster.rs".into(),
                line: 1,
                column: 1,
            },
        })
    };
    let image = element(
        "Image",
        [
            (
                "name".into(),
                Prop::Resource {
                    name: "images/bern.png".into(),
                },
            ),
            ("aspect".into(), Prop::Number { value: 2.0 / 3.0 }),
        ]
        .into(),
        vec![],
    );
    let bar = element(
        "Canvas",
        [("height".into(), Prop::Number { value: 4.0 })].into(),
        vec![],
    );
    let rail = element("Rail", Default::default(), vec![bar]);
    let conditional = Node::If(IfNode {
        branches: vec![(
            Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
            vec![rail],
        )],
        otherwise: vec![],
    });
    // The same image and optional progress bar must still use the sizing
    // contract of overlay layers, even though the Rail is inside an if.
    compiled.app.components[0].body =
        element("Stack", Default::default(), vec![image, conditional]);
    let output = workspace().join("target/bern-test/conditional-rail");
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    assert!(
        source.contains("BernLayers(alignment: .center) {"),
        "{source}"
    );
    assert!(source.contains(".bernFillsLayers()"), "{source}");
}

#[test]
fn rows_give_items_their_widths_and_sized_stacks_start_them() {
    use bern_ir::{Element, Expr, ExprKind, IfNode, Node, Prop};
    use bern_protocol::{Type, Value};
    let (config, mut compiled) = showcase();
    let element = |kind: &str, props, children| {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: format!("test.{kind}"),
            props,
            template: None,
            children,
            action: None,
            skeleton: None,
            source: SourceLocation {
                file: "row.rs".into(),
                line: 1,
                column: 1,
            },
        })
    };
    let text = || {
        element(
            "Text",
            [(
                "content".into(),
                Prop::Text {
                    text: bern_ir::Text::Dynamic {
                        expr: Expr {
                            ty: Type::Text,
                            kind: ExprKind::Literal {
                                value: Value::Text("Tag".into()),
                            },
                        },
                    },
                },
            )]
            .into(),
            vec![],
        )
    };
    let spacer = || element("Spacer", Default::default(), vec![]);
    // A spacer of the row inside a condition, and one of a column inside it.
    let conditional = Node::If(IfNode {
        branches: vec![(
            Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
            vec![spacer()],
        )],
        otherwise: vec![],
    });
    let column = element(
        "Column",
        [("width".into(), Prop::Number { value: 58.0 })].into(),
        vec![text(), spacer()],
    );
    let divider = element("Divider", Default::default(), vec![]);
    compiled.app.components[0].body = element(
        "Row",
        [
            ("gap".into(), Prop::Number { value: 10.0 }),
            ("width".into(), Prop::Number { value: 224.0 }),
        ]
        .into(),
        vec![text(), divider, conditional, column],
    );
    let output = workspace().join("target/bern-test/row-widths");
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    assert!(
        source.contains("BernRow(alignment: .center, spacing: 10.0) {"),
        "{source}"
    );
    let start = source
        .find("BernRow(alignment: .center, spacing: 10.0) {")
        .unwrap();
    let row = &source[start..start + source[start..].find(".frame(width: 224.0").unwrap()];
    // Only the row's own spacer grows along it alone.
    assert_eq!(
        row.matches(".layoutValue(key: BernRowSpacer.self, value: true)")
            .count(),
        1,
        "{row}"
    );
    assert!(row.contains("SwiftUI.HStack(spacing: 0) {"), "{row}");
    assert_eq!(
        row.matches(".layoutValue(key: BernRowDivider.self, value: true)")
            .count(),
        1,
        "{row}"
    );
    // Spacers of the row and of the column shrink to nothing, as on the
    // other targets: the system's least is a gap of 8 points on macOS and
    // 60 on tvOS, which squeezed a narrow row's texts.
    assert_eq!(
        row.matches("SwiftUI.Spacer(minLength: 0)\n").count(),
        2,
        "{row}"
    );
    assert!(!source.contains("SwiftUI.Spacer()"), "{source}");
    assert!(
        source.contains(".frame(width: 58.0, height: nil, alignment: .topLeading)"),
        "{source}"
    );
    assert!(
        source.contains(".frame(width: 224.0, height: nil, alignment: .leading)"),
        "{source}"
    );

    // Words that lead a row take its spacer's room: they fill what the
    // items after them leave and wrap there, instead of squeezing them.
    compiled.app.components[0].body = element(
        "Row",
        [("gap".into(), Prop::Number { value: 12.0 })].into(),
        vec![
            element("Column", Default::default(), vec![text(), text()]),
            spacer(),
            text(),
        ],
    );
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    let start = source
        .find("BernRow(alignment: .center, spacing: 12.0) {")
        .unwrap();
    let row = &source[start..];
    assert!(
        row.contains(".frame(maxWidth: .infinity, alignment: .leading)"),
        "{row}"
    );
    assert!(
        !row[..row.find("\n}").unwrap_or(row.len())].contains("BernRowSpacer"),
        "{row}"
    );
}

/// Both spacers of a centered label keep their share, even through a condition.
#[test]
fn centered_row_keeps_both_spacers() {
    use bern_ir::{Element, Expr, ExprKind, IfNode, Node, Prop};
    use bern_protocol::{Type, Value};
    let element = |kind: &str, props, children| {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: format!("test.{kind}"),
            props,
            template: None,
            children,
            action: None,
            skeleton: None,
            source: SourceLocation {
                file: "centered-row.rs".into(),
                line: 1,
                column: 1,
            },
        })
    };
    let (config, mut compiled) = showcase();
    let spacer = || element("Spacer", Default::default(), vec![]);
    let text = element(
        "Text",
        [(
            "content".into(),
            Prop::Text {
                text: bern_ir::Text::Dynamic {
                    expr: Expr {
                        ty: Type::Text,
                        kind: ExprKind::Literal {
                            value: Value::Text("Centered".into()),
                        },
                    },
                },
            },
        )]
        .into(),
        vec![],
    );
    for conditional in [false, true] {
        let tail = if conditional {
            Node::If(IfNode {
                branches: vec![(
                    Expr {
                        ty: Type::Bool,
                        kind: ExprKind::Literal {
                            value: Value::Bool(true),
                        },
                    },
                    vec![text.clone(), spacer()],
                )],
                otherwise: vec![],
            })
        } else {
            text.clone()
        };
        let mut children = vec![spacer(), tail];
        if !conditional {
            children.push(spacer());
        }
        compiled.app.components[0].body = element(
            "Row",
            [
                ("gap".into(), Prop::Number { value: 7.0 }),
                ("width".into(), Prop::Number { value: 224.0 }),
            ]
            .into(),
            children,
        );
        let output = workspace().join("target/bern-test/centered-row");
        let context = context(&config, &compiled, "macos", &output);
        let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
        let source = support::collect_generated_swift(&files, "Sources");
        let start = source
            .find("BernRow(alignment: .center, spacing: 7.0) {")
            .unwrap();
        let row = &source[start..start + source[start..].find(".frame(width: 224.0").unwrap()];
        assert_eq!(
            row.matches(".layoutValue(key: BernRowSpacer.self, value: true)")
                .count(),
            2,
            "{row}"
        );
        assert!(
            !row.contains(".frame(maxWidth: .infinity, alignment: .leading)"),
            "{row}"
        );
    }
}

/// A menu picker on macOS is the system's own pop-up, in the words' color,
/// not the accent the window gives everything else.
#[test]
fn macos_menu_pickers_take_no_accent() {
    let (config, compiled) = showcase();
    let output = workspace().join("target/bern-test/menu-picker");
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    let density = source
        .find("controls_page.density")
        .expect("the density picker");
    let before = &source[..density];
    let picker = before.rfind("SwiftUI.Picker(selection:").unwrap();
    assert!(
        before[picker..].contains(".pickerStyle(.menu).tint(nil as SwiftUI.Color?)"),
        "{}",
        &before[picker..]
    );
}

/// The showcase's tool strip: a segmented picker, a spacer and chips in a
/// flow; the chips are items of the flow, the spacer takes the rest of its
/// line. Labelled chips elsewhere wrap in a flow of their own.
#[test]
fn chip_pickers_are_items_of_their_flow() {
    let (config, compiled) = showcase();
    let output = workspace().join("target/bern-test/chips");
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    let start = source
        .find("BernFlow(gap: 10.0) {")
        .expect("the tool strip");
    let strip = &source[start..];
    let segmented = strip.find(".pickerStyle(.segmented)").unwrap();
    let spacer = strip
        .find(".layoutValue(key: BernRowSpacer.self, value: true)")
        .unwrap();
    let chips = strip.find("BernChips(selection:").unwrap();
    assert!(segmented < spacer && spacer < chips, "{strip}");
    assert!(
        strip[chips..].contains("flat: true, target: \"controls_page.strip_filter\""),
        "{strip}"
    );
    assert!(
        source.contains("flat: false, target: \"controls_page.density_chips\""),
        "{source}"
    );
}

/// A picture lowered from an SVG with colors per appearance names the one
/// for the dark appearance beside it; at sides that never change it is
/// double-sampled.
#[test]
fn pictures_with_a_dark_one_follow_the_appearance() {
    use bern_ir::{Element, Node, Prop};
    let (config, mut compiled) = showcase();
    let resource = |name: &str| Prop::Resource { name: name.into() };
    compiled.app.components[0].body = Node::Element(Element {
        kind: "Image".into(),
        id: None,
        path: "test.Image".into(),
        props: [
            ("source".into(), resource("images/bern.png")),
            ("dark_source".into(), resource("images/hdr-pq.png")),
            ("width".into(), Prop::Number { value: 24.0 }),
            ("height".into(), Prop::Number { value: 24.0 }),
        ]
        .into(),
        template: None,
        children: vec![],
        action: None,
        skeleton: None,
        source: SourceLocation {
            file: "logo.rs".into(),
            line: 1,
            column: 1,
        },
    });
    let output = workspace().join("target/bern-test/dark-picture");
    let _ = std::fs::remove_dir_all(&output);
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = support::read_generated_swift(&output.join("Sources"));
    assert!(
        generated.contains(r#"BernImage(name: "images/bern.png", darkName: "images/hdr-pq.png", label: nil, width: 24.0, height: 24.0, fit: .contain, aspect: nil, oneSize: true)"#),
        "{generated}"
    );
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = output.join("Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&workspace()))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn showcase_generates_swift_that_type_checks() {
    let root = workspace();
    let (config, compiled) = showcase();
    let names: Vec<&str> = compiled
        .app
        .resources
        .iter()
        .map(|resource| resource.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "images/bern.png",
            "images/hdr-gainmap.jpg",
            "images/hdr-pq.png",
            "images/landscape.jpg",
            "media/aurora.mp4",
            "media/broken.mp4",
            "media/tides.mp4"
        ]
    );
    let output = root.join("target/bern-test/swiftui");
    let _ = std::fs::remove_dir_all(&output);
    let context = context(&config, &compiled, "macos", &output);
    let problems = SwiftUiMacos.check(&compiled.app, &context.target);
    assert!(problems.is_empty(), "{problems:?}");
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let swift = support::read_generated_swift(&output.join("Sources"));
    assert!(swift.contains("BernSkeletonHost("), "{swift}");
    assert!(swift.contains("BernSkeleton("), "{swift}");
    // The engine learns the declared names; the plan ships them into the
    // bundle next to the generated localizations, before signing.
    let glue = std::fs::read_to_string(output.join("glue/src/lib.rs")).unwrap();
    assert!(
        glue.contains(
            r#"resources: vec!["images/bern.png".into(), "images/hdr-gainmap.jpg".into(), "images/hdr-pq.png".into(), "images/landscape.jpg".into(), "media/aurora.mp4".into(), "media/broken.mp4".into(), "media/tides.mp4".into()]"#
        ),
        "{glue}"
    );
    let manifest = std::fs::read_to_string(output.join("build.json")).unwrap();
    assert!(manifest.contains(r#""media/tides.mp4""#), "{manifest}");
    // Without `[app].icon` the bundle carries the Bern logo, which the
    // resource mirror keeps.
    let icns = std::fs::read(output.join("Showcase.app/Contents/Resources/AppIcon.icns")).unwrap();
    assert_eq!(&icns[..4], b"icns");
    assert_eq!(
        u32::from_be_bytes([icns[4], icns[5], icns[6], icns[7]]) as usize,
        icns.len()
    );
    let plist = std::fs::read_to_string(output.join("Showcase.app/Contents/Info.plist")).unwrap();
    assert!(
        plist.contains("<key>CFBundleIconFile</key>\n    <string>AppIcon</string>"),
        "{plist}"
    );
    let plan = SwiftUiMacos.plan(&compiled.app, &context).unwrap();
    let mirror = plan
        .steps
        .iter()
        .position(
            |step| matches!(step, BuildStep::Mirror { dir, .. } if dir.ends_with("Resources")),
        )
        .expect("a mirror step");
    let sign = plan
        .steps
        .iter()
        .position(|step| matches!(step, BuildStep::Run { program, .. } if program == "codesign"))
        .unwrap();
    assert!(mirror < sign);
    let BuildStep::Mirror { dir, files, keep } = &plan.steps[mirror] else {
        unreachable!()
    };
    assert_eq!(dir, &output.join("Showcase.app/Contents/Resources"));
    assert!(files.contains(&(
        config.dir.join("media/aurora.mp4"),
        PathBuf::from("media/aurora.mp4")
    )));
    assert!(keep.contains(&PathBuf::from("en.lproj/InfoPlist.strings")));
    assert!(keep.contains(&PathBuf::from("zh-Hans.lproj/Localizable.strings")));

    // Debug symbols never ship in the bundle: the dSYM swiftc writes next to
    // the executable moves beside the bundle before signing, and release
    // builds strip what the dSYM keeps from the executable.
    let symbols = output.join("Showcase.app.dSYM");
    // Programs run, with the tool xcrun runs.
    let programs = |plan: &BuildPlan| -> Vec<String> {
        plan.steps
            .iter()
            .filter_map(|step| match step {
                BuildStep::Run { program, args, .. } if program == "xcrun" => {
                    Some(format!("xcrun {}", args[0]))
                }
                BuildStep::Run { program, .. } => Some(program.clone()),
                _ => None,
            })
            .collect()
    };
    let moved = plan.steps.iter().position(|step| {
        matches!(step, BuildStep::Run { program, args, .. }
            if program == "mv"
                && args[0] == output.join("Showcase.app/Contents/MacOS/Showcase.dSYM").display().to_string()
                && args[1] == symbols.display().to_string())
    });
    assert!(moved.is_some_and(|moved| moved < sign), "{:?}", plan.steps);
    assert!(
        plan.steps
            .iter()
            .any(|step| matches!(step, BuildStep::RemoveIfExists { path } if path == &symbols))
    );
    assert!(plan.products.contains(&symbols));
    assert!(!programs(&plan).contains(&"xcrun strip".to_string()));
    let release = SwiftUiMacos
        .plan(
            &compiled.app,
            &BuildContext {
                release: true,
                ..context.clone()
            },
        )
        .unwrap();
    // The engine, the list of native libraries it links, then the standalone
    // command line; the command line is signed before the app, and `bin/` links
    // to it last.
    assert_eq!(
        programs(&release),
        [
            "cargo",
            "cargo",
            "cargo",
            "xcrun swiftc",
            "mv",
            "xcrun strip",
            "codesign",
            "codesign",
            "touch",
            "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister",
            "ln",
        ]
    );
    // The command line and the agent skill are inside the
    // bundle before its signature seals it, so the app carries them
    // wherever it is moved or installed.
    let app_signature = plan
        .steps
        .iter()
        .position(|step| matches!(step, BuildStep::Run { program, args, .. }
            if program == "codesign" && args.last() == Some(&output.join("Showcase.app").display().to_string())))
        .unwrap();
    let helpers = output.join("Showcase.app/Contents/Helpers");
    let copied = plan.steps.iter().position(
        |step| matches!(step, BuildStep::Copy { to, .. } if to == &helpers.join("showcase")),
    );
    assert!(
        copied.is_some_and(|copied| copied < app_signature),
        "{:?}",
        plan.steps
    );
    let linked = plan.steps.iter().position(|step| {
        matches!(step, BuildStep::Run { program: ln, args, .. }
            if ln == "ln"
                && args[1] == "../Showcase.app/Contents/Helpers/showcase"
                && args[2] == output.join("bin/showcase").display().to_string())
    });
    assert!(linked.is_some_and(|linked| linked > app_signature));
    let bundled = output.join("Showcase.app/Contents/Resources/skills/showcase/SKILL.md");
    let written = plan.steps.iter().position(|step| {
        matches!(step, BuildStep::Write { path, contents }
            if path == &bundled
                && String::from_utf8_lossy(contents).contains("`../../../Helpers/showcase`")
                && String::from_utf8_lossy(contents).contains("/Applications/Showcase.app/Contents/Helpers/showcase"))
    });
    assert!(written.is_some_and(|written| written < app_signature));
    let listing = release
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { program, args, .. } if program == "cargo" => Some(args),
            _ => None,
        })
        .nth(1)
        .unwrap();
    assert_eq!(listing[..2], ["rustc", "--lib"]);
    assert!(listing.contains(&"--release".to_string()));
    let native_libs = listing
        .last()
        .unwrap()
        .strip_prefix("native-static-libs=")
        .unwrap();
    assert!(native_libs.ends_with("libbern_app.native-libs"));
    let swiftc = release
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { args, .. } if args[0] == "swiftc" => Some(args),
            _ => None,
        })
        .unwrap();
    assert!(
        swiftc
            .windows(2)
            .any(|pair| pair == ["-Xlinker", "-dead_strip"])
    );
    assert!(swiftc.contains(&"-g".to_string()));
    // swiftc links what the engine's static library needs.
    assert!(swiftc.contains(&format!("@{native_libs}")));

    // The showcase declares no style overrides, so it keeps the system look.
    let generated = support::read_generated_swift(&output.join("Sources"));
    for forbidden in [
        "Color(",
        ".background(",
        "glassEffect",
        "WKWebView",
        "JSONDecoder",
    ] {
        assert!(
            !generated.contains(forbidden),
            "generated Swift without style overrides uses `{forbidden}`"
        );
    }
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = output.join("Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// The build context of target `name` of the showcase, writing to `output`.
fn context(
    config: &bern_compiler::Config,
    compiled: &bern_compiler::Compiled,
    name: &str,
    output: &Path,
) -> BuildContext {
    let root = workspace();
    let target = config
        .targets
        .iter()
        .find(|target| target.name == name)
        .unwrap_or_else(|| panic!("the showcase declares target `{name}`"))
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

/// A title header owns the sidebar's name; content headers do not replace it.
#[test]
fn sidebar_title_headers_do_not_repeat_the_native_window_title() {
    use bern_backend_swiftui::SwiftUiTvos;
    use bern_ir::{Element, Node, Prop};

    for role in [None, Some(""), Some("content"), Some("title")] {
        let (config, mut compiled) = showcase();
        if let Some(role) = role {
            let main = compiled
                .app
                .components
                .iter_mut()
                .find(|component| component.name == "main_window")
                .unwrap();
            let Node::Element(split) = &mut main.body else {
                panic!("main window must be a split view")
            };
            let sidebar = split
                .children
                .iter_mut()
                .find_map(|node| match node {
                    Node::Element(element) if element.kind == "Sidebar" => Some(element),
                    _ => None,
                })
                .unwrap();
            sidebar.children.push(Node::Element(Element {
                kind: "SidebarHeader".into(),
                id: None,
                path: "main_window.sidebar_header".into(),
                props: if role.is_empty() {
                    Default::default()
                } else {
                    [("role".into(), Prop::Keyword { value: role.into() })].into()
                },
                template: None,
                children: Vec::new(),
                action: None,
                source: sidebar.source.clone(),
                skeleton: None,
            }));
        }
        for (name, target) in [
            ("ios", &SwiftUiIos as &dyn Target),
            ("tvos", &SwiftUiTvos as &dyn Target),
            ("macos", &SwiftUiMacos as &dyn Target),
        ] {
            let output = std::env::var_os("CARGO_TARGET_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| workspace().join("target"))
                .join("bern-test/sidebar-title-header");
            let mut context = context(&config, &compiled, name, &output);
            if name == "ios" {
                context.target.frontends = vec!["swiftui".into(), "swiftui-16".into()];
            }
            let app = compiled.app.on_platform(name);
            let files = target.generate(&app, &context).unwrap();
            let source_dirs: &[&str] = if name == "ios" {
                &["Sources", "Sources17"]
            } else {
                &["Sources"]
            };
            for sources_dir in source_dirs {
                let swift = support::collect_generated_swift(&files, sources_dir);
                assert_eq!(
                    swift.contains(".navigationTitle(bernWindow.title)"),
                    name != "macos" && role != Some("title"),
                    "{name} {role:?}: {sources_dir}"
                );
                if role.is_some() {
                    assert!(swift.contains(".safeAreaInset(edge: .top, spacing: 0)"));
                }
                assert!(
                    swift.contains(".navigationTitle({ () -> String in"),
                    "the selected detail destination keeps its title"
                );
            }
        }
    }
}

#[test]
fn ios_resources_must_not_take_the_bundles_own_names() {
    let (config, compiled) = showcase();
    let mut app: Application = compiled.app;
    let declared = SourceLocation {
        file: "Bern.toml".into(),
        line: 40,
        column: 10,
    };
    for name in [
        "Info.plist",
        "Assets.car",
        "Showcase",
        "AppIcon60x60@2x.png",
        "docs/Info.plist",
    ] {
        app.resources.push(ResourceDef {
            name: name.into(),
            declared: declared.clone(),
            picture: None,
        });
    }
    let target = config.targets.iter().find(|t| t.name == "ios").unwrap();
    let problems = SwiftUiIos.check(&app, target);
    let messages: Vec<&str> = problems.iter().map(|d| d.message.as_str()).collect();
    // A file of the same name in a directory is no conflict.
    assert_eq!(problems.len(), 4, "{messages:?}");
    assert!(
        messages
            .iter()
            .all(|m| m.contains("is a file of the iOS bundle itself")),
        "{messages:?}"
    );
}

#[test]
fn showcase_generates_ios_swift_that_type_checks() {
    let root = workspace();
    let (config, compiled) = showcase();
    let target = config.targets.iter().find(|t| t.name == "ios").unwrap();
    let problems = SwiftUiIos.check(&compiled.app, target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/swiftui-ios");
    let _ = std::fs::remove_dir_all(&output);
    let context = context(&config, &compiled, "ios", &output);
    let files = SwiftUiIos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let swift = support::read_generated_swift(&output.join("Sources"));
    assert!(swift.contains("BernSkeletonHost("), "{swift}");
    assert!(swift.contains("BernSkeleton("), "{swift}");
    // Windows are virtual; the channel listens only where `bern run` names
    // a directory the Mac reaches.
    let glue = std::fs::read_to_string(output.join("glue/src/lib.rs")).unwrap();
    // Settings is always virtual; the main window is native where the app
    // says it can open several windows (iPad).
    assert!(
        glue.contains(r#"id: "settings".into(), sessions: vec![1], presentation: bern_ffi::runtime::Presentation::Virtual"#),
        "{glue}"
    );
    assert!(
        glue.contains("presentation: if NATIVE_WINDOWS.load("),
        "{glue}"
    );
    assert!(
        glue.contains("pub extern \"C\" fn bern_app_native_windows(native: u8)"),
        "{glue}"
    );
    assert!(
        glue.contains(r#"ipc: ::std::env::var_os("BERN_IPC_DIR").is_some()"#),
        "{glue}"
    );
    // A flat bundle: Info.plist and the localizations at its top, a launch
    // screen so the app fills the screen, several scenes for iPad windows.
    let plist = std::fs::read_to_string(output.join("Showcase.app/Info.plist")).unwrap();
    for expected in [
        "<key>UILaunchScreen</key>",
        "<key>UIApplicationSupportsMultipleScenes</key>\n        <true/>",
        &format!("<key>MinimumOSVersion</key>\n    <string>{MINIMUM_IOS}</string>"),
        "<key>CFBundleIconName</key>\n            <string>AppIcon</string>",
    ] {
        assert!(plist.contains(expected), "{expected}\n{plist}");
    }
    assert!(
        output
            .join("Showcase.app/zh-Hans.lproj/Localizable.strings")
            .exists()
    );
    let icon =
        std::fs::read(output.join("Assets.xcassets/AppIcon.appiconset/AppIcon.png")).unwrap();
    assert_eq!(bern_target_api::icon::png_size(&icon), Some((1024, 1024)));

    let plan = SwiftUiIos.plan(&compiled.app, &context).unwrap();
    let programs: Vec<String> = plan
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { program, args, .. } if program == "xcrun" => Some(format!(
                "xcrun {}",
                args.iter()
                    .find(|a| !a.starts_with('-') && *a != "iphonesimulator")
                    .unwrap()
            )),
            BuildStep::Run { program, .. } => Some(program.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        programs,
        [
            "cargo",
            "cargo",
            "xcrun actool",
            "xcrun swiftc",
            "mv",
            "codesign"
        ]
    );
    // The engine for the simulator, the command line tools for the Mac.
    let targets: Vec<&String> = plan
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { program, args, .. } if program == "cargo" => args
                .windows(2)
                .find(|pair| pair[0] == "--target")
                .map(|pair| &pair[1]),
            _ => None,
        })
        .collect();
    assert!(targets[0].ends_with("-apple-ios-sim") || targets[0] == "x86_64-apple-ios");
    assert!(targets[1].ends_with("-apple-darwin"));
    assert!(matches!(
        &plan.run,
        Some(bern_target_api::Run::Simulator { bundle_id, .. }) if bundle_id == "dev.bern.showcase"
    ));

    let generated = support::read_generated_swift(&output.join("Sources"));
    for expected in [
        "import UIKit",
        r#"id: "main", for: String.self) { _ in"#,
        r#"} defaultValue: { "main" }"#,
        ".defaultSize(width: 920.0, height: 640.0)",
        ".windowResizability(.contentMinSize)",
        ".bernMinimumSize(width: 720.0, height: 480.0)",
        "CommandGroup(replacing: .appSettings)",
        "BernVirtualHost(initial: [])",
        r#"BernSheetChrome(kind: "settings", title: "#,
        ".navigationTitle(bernWindow.title)",
    ] {
        assert!(
            generated.contains(expected),
            "generated Swift lacks `{expected}`"
        );
    }
    for forbidden in ["AppKit", "NSApplication", "Color(", ".background("] {
        assert!(
            !generated.contains(forbidden),
            "generated iOS Swift without style overrides uses `{forbidden}`"
        );
    }
    support::check_ios(&root, &output);
}

/// An app of both iOS front ends: the executable is the rewritten source,
/// from iOS 16, and the source as it is a framework from iOS 17.
#[test]
fn both_ios_front_ends_compile_from_one_source() {
    let root = workspace();
    let (config, compiled) = showcase();
    let output = root.join("target/bern-test/swiftui-ios-both");
    let _ = std::fs::remove_dir_all(&output);
    let mut context = context(&config, &compiled, "ios", &output);
    context.target.frontends = vec!["swiftui".into(), "swiftui-16".into()];
    let files = SwiftUiIos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let swift = support::read_generated_swift(&output.join("Sources"));
    assert!(swift.contains("BernSkeletonHost("), "{swift}");
    assert!(swift.contains("BernSkeleton("), "{swift}");
    let plist = std::fs::read_to_string(output.join("Showcase.app/Info.plist")).unwrap();
    assert!(
        plist.contains("<key>MinimumOSVersion</key>\n    <string>16.0</string>"),
        "{plist}"
    );
    let runtime = std::fs::read_to_string(output.join("Sources/BernRuntime.swift")).unwrap();
    assert!(!runtime.contains("@Observable"));
    let current = std::fs::read_to_string(output.join("Sources17/BernRuntime.swift")).unwrap();
    assert!(current.contains("@Observable"));

    let plan = SwiftUiIos.plan(&compiled.app, &context).unwrap();
    let compiled_for: Vec<String> = plan
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { args, .. } if args.iter().any(|arg| arg == "swiftc") => args
                .iter()
                .position(|arg| arg == "-target")
                .map(|at| args[at + 1].clone()),
            _ => None,
        })
        .collect();
    assert_eq!(compiled_for.len(), 2, "{compiled_for:?}");
    assert!(compiled_for[0].contains("ios17.0"), "{compiled_for:?}");
    assert!(compiled_for[1].contains("ios16.0"), "{compiled_for:?}");

    support::check_ios(&root, &output);
}

const DYNAMIC_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub enum Dest {
        Home,
        Feed,
        Extra,
    }

    #[value]
    pub struct Entry {
        #[content]
        pub name: String,
        pub dest: Dest,
    }

    #[value]
    pub enum Size {
        #[label(tr! { "en" => "small" })]
        Small,
        #[label(tr! { "en" => "large" })]
        Large,
    }

    #[value]
    pub enum Notice {
        #[label(tr! { "en" => "Saved {name} on {day, date, EEE, MMM d}" })]
        Saved {
            #[content]
            name: String,
            day: CalendarDate,
        },
        #[label(tr! { "en" => "{n, plural, one {# {size} entry} other {# {size} entries}}" })]
        Counted { n: i64, size: Size, weight: f64 },
        #[label(tr! { "en" => "Idle" })]
        Idle,
    }

    #[state]
    pub struct State {
        pub entries: Vec<Entry>,
        pub levels: Vec<i64>,
        pub mode: Dest,
        pub picked: Option<Dest>,
        pub notice: Notice,
        pub due: CalendarDate,
        pub seconds: f64,
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
    }
}
"#;

const DYNAMIC_UI: &str = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub dest: demo::Dest,
    pub tab: demo::Dest,
    pub more: bool,
}

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                page(app: app)
            }
        }
    }
}

#[component]
pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {
    ui! {
        SplitView {
            Sidebar(id: nav, selection: draft.dest, fallback: Dest::Home) {
                SidebarItem(value: Dest::Home, label: tr! { "en" => "Home" }, badge: app.count)
                if draft.more {
                    SidebarItem(value: Dest::Extra, label: tr! { "en" => "Extra" })
                }
                Section(title: tr! { "en" => "Entries" }) {
                    ForEach(items: app.entries, key: name) |entry| {
                        SidebarItem(value: entry.dest, label: entry.name)
                    }
                }
                match app.mode {
                    Dest::Feed => { SidebarItem(value: Dest::Feed, label: tr! { "en" => "Feed" }) }
                    _ => {}
                }
            }
            Detail {
                Tabs(id: tabs, selection: draft.tab) {
                    Tab(value: Dest::Home, label: tr! { "en" => "Home" }) {
                        Column {
                            match app.mode {
                                Dest::Home => { Text(content: tr! { "en" => "Home content" }, appear: fade) }
                                Dest::Feed => { Text(content: tr! { "en" => "Feed content" }, appear: fade) }
                                Dest::Extra => { Text(content: tr! { "en" => "Extra content" }, appear: fade) }
                            }
                            Switch(id: more, label: tr! { "en" => "More" }, value: draft.more)
                            Canvas(height: 40) {
                                Series(values: app.levels, kind: area)
                                Shape(kind: rounded, x: 1, y: 1, width: 60, height: 38, corner: 8, stroke: control.border, stroke_width: 1.5, dash: 4.5, dash_gap: 3)
                            }
                            Stack(align: top_leading, under_bars: true) {
                                Button(id: resume, label: tr! { "en" => "Resume" }, shape: capsule, height: 32) {
                                    Row(gap: 6) {
                                        Text(content: tr! { "en" => "Resume" })
                                    }
                                } => app.add(1)
                            }
                            Text(content: tr! { "en" => "Marked" }, mark: accent)
                            Text(content: app.notice)
                            Text(content: tr! { "en" => "{n, plural, =0 {none} one {# level} other {# levels}} by {day, date, MMMM d, y}, {t, duration, h:mm:ss} left"; n: app.count, day: app.due, t: app.seconds })
                            Toolbar {
                                if draft.more {
                                    Button(id: add, label: tr! { "en" => "Add" }) => app.add(1)
                                }
                                ForEach(items: app.entries, key: name) |entry| {
                                    Button(id: open, label: entry.name) => app.add(2)
                                }
                            }
                        }
                    }
                    if let Some(picked) = app.picked {
                        Tab(value: picked, label: tr! { "en" => "Picked" }) {
                            Spacer
                        }
                    }
                }
            }
        }
    }
}
"#;

/// Items of a sidebar, tabs and a toolbar in conditions, a `match` and
/// lists, with a canvas and a marked text: the Swift type-checks.
#[test]
fn dynamic_navigation_items_type_check() {
    check_dynamic_navigation(false);
    check_dynamic_navigation(true);
}

fn check_dynamic_navigation(styled: bool) {
    let root = workspace();
    let dir = root.join(if styled {
        "target/bern-test/dynamic-styled-project"
    } else {
        "target/bern-test/dynamic-project"
    });
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("demo-protocol", DYNAMIC_PROTOCOL),
        ("demo-ui", DYNAMIC_UI),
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
    if styled {
        std::fs::write(
            dir.join("demo-ui/src/lib.rs"),
            format!("{DYNAMIC_UI}\nstyle! {{ SidebarItem {{ hover: background(fill.subtle) + scale(1.03, snappy), selected: fill(fill.strong) }} Sidebar {{ background: color(light: \"#FAFAFA\", dark: \"#171717\") }} Detail {{ background: color(light: \"#F2F2F2\", dark: \"#1E1E1E\") }} }}"),
        )
        .unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "demo"
bundle_id = "dev.bern.demo"
version = "0.1.0"
name = { "en" = "Demo" }

[languages]
supported = ["en"]
default = "en"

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

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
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
    let output = root.join(if styled {
        "target/bern-test/swiftui-dynamic-styled"
    } else {
        "target/bern-test/swiftui-dynamic"
    });
    let _ = std::fs::remove_dir_all(&output);
    let mut context = context(&config, &compiled, "macos", &output);
    context.project_dir = dir.clone();
    let problems = SwiftUiMacos.check(&compiled.app, &context.target);
    assert!(problems.is_empty(), "{problems:?}");
    for file in SwiftUiMacos.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = support::read_generated_swift(&output.join("Sources"));
    // The Mac's list selects styled rows too, so the click that brings the
    // window forward picks one, as in the system's sidebars.
    assert!(
        !generated.contains(".bernSidebarNavigation("),
        "{generated}"
    );
    assert!(generated.contains("SwiftUI.List(selection:"), "{generated}");
    assert_eq!(generated.contains("BernSidebarRow("), styled);
    assert_eq!(
        generated.contains(".bernSidebarStyle(BernStyles.sidebar)"),
        styled
    );
    assert_eq!(
        generated.contains(".bernDetailStyle(BernStyles.detail)"),
        styled
    );
    // A transition on a match arm must start when the discriminator changes,
    // including when no button/engine command supplies an animation transaction.
    assert!(
        generated
            .lines()
            .any(|line| line.contains(".animation(") && line.contains("value: bernEngine.mode)")),
        "{generated}"
    );
    if !styled {
        // The tag goes outside the badge: inside it, the system sidebar's row
        // has no selection value and clicking it does nothing.
        let lines: Vec<&str> = generated.lines().map(str::trim).collect();
        let badge = lines
            .iter()
            .position(|line| *line == ".badge(Int(bernEngine.count))")
            .expect("the badge");
        assert_eq!(lines[badge + 1], ".tag(App_Dest.home)", "{generated}");
    }
    if styled {
        // Every styled row carries the value the Mac's list selects.
        let lines: Vec<&str> = generated.lines().map(str::trim).collect();
        for (at, line) in lines.iter().enumerate() {
            if line.starts_with("BernSidebarRow(") {
                assert!(lines[at + 1].starts_with(".tag("), "{generated}");
            }
        }
        // On iOS the rows select themselves, and keyboard navigation must
        // see conditional, repeated and matched rows, not just the
        // destinations that existed at initial construction.
        let ios_output = root.join("target/bern-test/swiftui-dynamic-styled-ios");
        let _ = std::fs::remove_dir_all(&ios_output);
        let mut ios = crate::context(&config, &compiled, "ios", &ios_output);
        ios.project_dir = dir.clone();
        let problems = SwiftUiIos.check(&compiled.app, &ios.target);
        assert!(problems.is_empty(), "{problems:?}");
        for file in SwiftUiIos.generate(&compiled.app, &ios).unwrap() {
            let path = ios_output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let ios_generated = support::read_generated_swift(&ios_output.join("Sources"));
        assert!(
            !ios_generated.contains("SwiftUI.List(selection:"),
            "{ios_generated}"
        );
        support::check_ios(&root, &ios_output);
        let navigation = ios_generated
            .lines()
            .find(|line| line.contains(".bernSidebarNavigation("))
            .unwrap();
        assert!(
            navigation.contains("values: { () -> [App_Dest] in"),
            "{navigation}"
        );
        assert!(navigation.contains(".extra"), "{navigation}");
        assert!(navigation.contains(".entries"), "{navigation}");
        assert!(navigation.contains(".feed"), "{navigation}");
    }
    // The selection falls back when its item goes away.
    assert!(
        generated.contains(".onChange(of: { () -> [App_Dest] in"),
        "{generated}"
    );
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = output.join("Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

const PALETTE_UI: &str = r#"
use bern::prelude::*;
use demo_protocol::demo;
#[bern::value] pub enum Page { #[label(tr! { "en" => "Home" })] Home }
#[bern::session] pub struct Draft { pub page: Page, pub query: String, pub file: MediaSource }
#[component]
pub fn app(app: demo::Client) -> impl View {
 ui! {
  WindowSet(handle: Windows, primary: main) {
   Window(id: main, initial: open, title: tr! { "en" => "Palette" }) { screen(app: app) }
  }
 }
}
#[component]
pub fn screen(app: demo::Client, #[session] draft: Draft) -> impl View {
 ui! {
  Stack(enabled: draft.query == "") {
   SplitView {
    Sidebar(id: pages, selection: draft.page) {
     SidebarItem(value: Page::Home, label: tr! { "en" => "Home" })
    }
    Detail {
     Toolbar {
      Spacer
      Search(id: search, value: draft.query, style: palette, prompt: tr! { "en" => "Search" }, panel_prompt: tr! { "en" => "Search everything" }, shortcut: "cmd+k", width: 640, height: 480) {
       Column(gap: 0) {
        SearchItem(id: action, label: tr! { "en" => "Action" }, icon: "play", detail: tr! { "en" => "Episode 2" }, hint: tr! { "en" => "Return" }) => app.add(1)
        SearchItem(id: poster, label: tr! { "en" => "Poster" }, navigation: false) { Text(content: tr! { "en" => "Poster" }) } => app.add(2)
        SearchItem(id: file, label: tr! { "en" => "File" }, pick: draft.file, files: "video") => app.add(3)
       }
      }
     }
     Text(content: tr! { "en" => "Home" })
     ScrollView(axis: horizontal, indicators: hidden, appear: fade) { Text(content: tr! { "en" => "Shelf" }) }
     ScrollView(axis: horizontal, indicators: mouse) { Text(content: tr! { "en" => "Strip" }) }
     Form(appear: fade) { Section { Text(content: tr! { "en" => "Row" }) } }
    }
   }
  }
 }
}
"#;

#[test]
fn search_palette_generates_native_controls_and_type_checks() {
    let root = workspace();
    let dir = root.join("target/bern-test/search-palette-project");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("demo-protocol", DYNAMIC_PROTOCOL),
        ("demo-ui", PALETTE_UI),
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
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "demo"
bundle_id = "dev.bern.demo"
version = "0.1.0"
name = { "en" = "Demo" }

[languages]
supported = ["en"]
default = "en"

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

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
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
    let output = root.join("target/bern-test/swiftui-search-palette");
    let _ = std::fs::remove_dir_all(&output);
    let mut context = context(&config, &compiled, "macos", &output);
    context.project_dir = dir.clone();
    let problems = SwiftUiMacos.check(&compiled.app, &context.target);
    assert!(problems.is_empty(), "{problems:?}");
    for file in SwiftUiMacos.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated = support::read_generated_swift(&output.join("Sources"));
    assert!(generated.contains("BernSearchPaletteHost {"));
    assert!(generated.contains("BernSearchPalette(text:"));
    assert!(generated.contains("BernSearchItem(target:"));
    assert!(generated.contains("BernPaletteDetail()"));
    assert!(!generated.contains(".modifier(BernSearchable("));
    // A disabled split view keeps its toolbar safe area on macOS.
    assert!(generated.contains(".disabled(!("));
    assert!(!generated.contains(".allowsHitTesting("));
    assert!(generated.contains(".scrollIndicators(.never)"));
    // The strip shows its scroll bar only for a mouse.
    assert!(generated.contains(".bernMouseIndicators()"));
    // Scroll views enter without moving themselves: a scroll view's
    // content enters on appear inside it, and a form fades below the bar.
    let shelf = generated
        .split("SwiftUI.ScrollView(.horizontal) {")
        .nth(1)
        .unwrap();
    let shelf = &shelf[..shelf.find(".scrollIndicators").unwrap()];
    assert!(
        shelf.contains("SwiftUI.Group {") && shelf.contains("appear: BernAppear.fade, delay: 0.0)"),
        "{shelf}"
    );
    assert!(generated.contains(".bernScrollEntrance(motion:"));
    // iOS shows the same palette: the system text field, a tap outside to
    // close.
    let ios_output = root.join("target/bern-test/swiftui-search-palette-ios");
    let _ = std::fs::remove_dir_all(&ios_output);
    let mut ios = crate::context(&config, &compiled, "ios", &ios_output);
    ios.project_dir = dir.clone();
    let problems = SwiftUiIos.check(&compiled.app, &ios.target);
    assert!(problems.is_empty(), "{problems:?}");
    for file in SwiftUiIos.generate(&compiled.app, &ios).unwrap() {
        let path = ios_output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ios_generated = support::read_generated_swift(&ios_output.join("Sources"));
    assert!(ios_generated.contains("BernSearchPaletteHost {"));
    assert!(ios_generated.contains("BernSearchPalette(text:"));
    support::check_ios(&root, &ios_output);
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = output.join("Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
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
fn tab_accessory_is_the_tab_views_bottom_accessory() {
    let (config, mut compiled) = showcase();
    add_tab_accessory(&mut compiled.app);
    for (platform, files) in [
        ("ios", {
            let output = workspace().join("target/bern-test/tab-accessory-ios");
            let context = context(&config, &compiled, "ios", &output);
            SwiftUiIos.generate(&compiled.app, &context).unwrap()
        }),
        ("macos", {
            let output = workspace().join("target/bern-test/tab-accessory-macos");
            let context = context(&config, &compiled, "macos", &output);
            SwiftUiMacos.generate(&compiled.app, &context).unwrap()
        }),
    ] {
        let source = files
            .iter()
            .filter(|f| f.path.extension().is_some_and(|e| e == "swift"))
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
            .collect::<String>();
        for expected in [
            "let bernAccessory = SwiftUI.AnyView(SwiftUI.Group {",
            "let bernAccessoryShown: Bool = true",
            ".bernTabAccessoryInset(bernAccessoryShown, bernAccessory)",
            ".bernTabAccessory(bernAccessoryShown, bernAccessory)",
        ] {
            assert!(source.contains(expected), "{platform}: {expected}");
        }
    }
}

#[test]
fn declared_apple_icons_are_used_as_they_are() {
    let root = workspace();
    let (config, mut compiled) = showcase();
    let art = root.join("target/bern-test/swiftui-icons");
    let _ = std::fs::remove_dir_all(&art);
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&1024u32.to_be_bytes());
    png.extend_from_slice(&1024u32.to_be_bytes());
    let mut icns = b"icns".to_vec();
    icns.extend_from_slice(&(16 + png.len() as u32).to_be_bytes());
    icns.extend_from_slice(b"ic10");
    icns.extend_from_slice(&(8 + png.len() as u32).to_be_bytes());
    icns.extend_from_slice(&png);
    let contents = r#"{"images":[{"filename":"Icon.png","idiom":"universal","platform":"ios","size":"1024x1024"},{"appearances":[{"appearance":"luminosity","value":"tinted"}],"filename":"Icon-tinted.png","idiom":"universal","platform":"ios","size":"1024x1024"}]}"#;
    for (path, bytes) in [
        ("App.icns", icns.clone()),
        (
            "AppIcon.appiconset/Contents.json",
            contents.as_bytes().to_vec(),
        ),
        ("AppIcon.appiconset/Icon.png", png.clone()),
        ("AppIcon.appiconset/Icon-tinted.png", png.clone()),
    ] {
        let path = art.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    // Absolute paths stay themselves when joined to the project directory.
    let icons = &mut compiled.app.app.platform_icons;
    icons.insert("macos".into(), art.join("App.icns").display().to_string());
    icons.insert(
        "ios".into(),
        art.join("AppIcon.appiconset").display().to_string(),
    );
    let output = root.join("target/bern-test/swiftui-icons-out");
    let file = |files: &[bern_target_api::GeneratedFile], path: &str| {
        files
            .iter()
            .find(|file| file.path == Path::new(path))
            .map(|file| file.contents.clone())
            .unwrap_or_else(|| panic!("no generated {path}"))
    };
    let mac = SwiftUiMacos
        .generate(
            &compiled.app,
            &context(&config, &compiled, "macos", &output),
        )
        .unwrap();
    assert_eq!(
        file(&mac, "Showcase.app/Contents/Resources/AppIcon.icns"),
        icns
    );
    let ios = SwiftUiIos
        .generate(&compiled.app, &context(&config, &compiled, "ios", &output))
        .unwrap();
    let set = "Assets.xcassets/AppIcon.appiconset";
    assert_eq!(
        file(&ios, &format!("{set}/Contents.json")),
        contents.as_bytes()
    );
    assert_eq!(file(&ios, &format!("{set}/Icon-tinted.png")), png);
    // The set has its own sizes: nothing scales it.
    let plan = SwiftUiIos
        .plan(&compiled.app, &context(&config, &compiled, "ios", &output))
        .unwrap();
    assert!(!plan.steps.iter().any(|step| matches!(
        step,
        BuildStep::Run { program, .. } if program == "sips"
    )));
    let _ = std::fs::remove_dir_all(&art);
}

/// An Icon Composer document goes beside the bundle under the icon's name,
/// and `actool` compiles it on macOS and iOS alike.
#[test]
fn icon_composer_documents_are_compiled_by_actool() {
    let root = workspace();
    let (config, mut compiled) = showcase();
    let art = root.join("target/bern-test/swiftui-icon-document");
    let _ = std::fs::remove_dir_all(&art);
    let json = r#"{"fill":"automatic","groups":[{"layers":[{"image-name":"Shape.svg","name":"Shape","glass":true}]}]}"#;
    for (path, text) in [
        ("App.icon/icon.json", json),
        ("App.icon/Assets/Shape.svg", "<svg/>"),
    ] {
        let path = art.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let document = art.join("App.icon").display().to_string();
    let icons = &mut compiled.app.app.platform_icons;
    icons.insert("macos".into(), document.clone());
    icons.insert("ios".into(), document);
    let output = root.join("target/bern-test/swiftui-icon-document-out");
    let compiled_document = output.join("AppIcon.icon").display().to_string();
    let has = |files: &[bern_target_api::GeneratedFile], path: &str| {
        files.iter().any(|file| file.path == Path::new(path))
    };
    let actool = |plan: &bern_target_api::BuildPlan| {
        plan.steps
            .iter()
            .find_map(|step| match step {
                BuildStep::Run { program, args, .. }
                    if program == "xcrun" && args.first().is_some_and(|arg| arg == "actool") =>
                {
                    Some(args.clone())
                }
                _ => None,
            })
            .expect("a step runs actool")
    };
    let given = |args: &[String], flag: &str, value: &str| {
        args.windows(2)
            .any(|pair| pair[0] == flag && pair[1] == value)
    };

    let mac_context = context(&config, &compiled, "macos", &output);
    let mac = SwiftUiMacos.generate(&compiled.app, &mac_context).unwrap();
    assert!(has(&mac, "AppIcon.icon/icon.json"));
    assert!(has(&mac, "AppIcon.icon/Assets/Shape.svg"));
    // actool writes the .icns for earlier systems itself.
    assert!(!has(&mac, "Showcase.app/Contents/Resources/AppIcon.icns"));
    let plist = mac
        .iter()
        .find(|file| file.path == Path::new("Showcase.app/Contents/Info.plist"))
        .unwrap();
    assert!(
        String::from_utf8_lossy(&plist.contents)
            .contains("<key>CFBundleIconName</key>\n    <string>AppIcon</string>")
    );
    let args = actool(&SwiftUiMacos.plan(&compiled.app, &mac_context).unwrap());
    assert_eq!(args[1], compiled_document);
    assert!(given(&args, "--platform", "macosx"), "{args:?}");
    assert!(given(&args, "--app-icon", "AppIcon"), "{args:?}");

    let ios_context = context(&config, &compiled, "ios", &output);
    let ios = SwiftUiIos.generate(&compiled.app, &ios_context).unwrap();
    assert!(has(&ios, "AppIcon.icon/icon.json"));
    assert!(!has(
        &ios,
        "Assets.xcassets/AppIcon.appiconset/Contents.json"
    ));
    let args = actool(&SwiftUiIos.plan(&compiled.app, &ios_context).unwrap());
    assert!(args.contains(&compiled_document), "{args:?}");
    assert!(given(&args, "--app-icon", "AppIcon"), "{args:?}");
    let _ = std::fs::remove_dir_all(&art);
}

/// Icons `WindowSet(icon:)` switches to: compiled beside the primary one,
/// listed in iOS's Info.plist, chosen at run time by their asset names.
#[test]
fn alternate_icons_compile_beside_the_primary_and_switch_at_run_time() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
    let mut compiled =
        bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let art = root.join("target/bern-test/swiftui-alternate-icons");
    let _ = std::fs::remove_dir_all(&art);
    let json = r#"{"fill":"automatic","groups":[{"layers":[{"image-name":"Shape.svg","name":"Shape","glass":true}]}]}"#;
    for (path, text) in [
        ("Alt.icon/icon.json", json),
        ("Alt.icon/Assets/Shape.svg", "<svg/>"),
    ] {
        let path = art.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    // The gallery's accent enum stands in for the icon's: every variant
    // names an alternate icon, all from the same document.
    compiled.app.windows.icon = compiled.app.windows.accent.clone();
    let document = art.join("Alt.icon").display().to_string();
    for (variant, _) in bern_target_api::icon::choices(&compiled.app) {
        let name = bern_target_api::icon::alternate_name(&variant);
        compiled.app.app.alternate_icons.insert(
            name,
            [
                ("macos".to_string(), document.clone()),
                ("ios".to_string(), document.clone()),
            ]
            .into(),
        );
    }
    let output = root.join("target/bern-test/swiftui-alternate-icons-out");
    let has = |files: &[bern_target_api::GeneratedFile], path: &str| {
        files.iter().any(|file| file.path == Path::new(path))
    };
    let text = |files: &[bern_target_api::GeneratedFile], path: &str| {
        String::from_utf8_lossy(
            &files
                .iter()
                .find(|file| file.path == Path::new(path))
                .unwrap()
                .contents,
        )
        .into_owned()
    };
    let actool = |plan: &BuildPlan| {
        plan.steps
            .iter()
            .find_map(|step| match step {
                BuildStep::Run { program, args, .. }
                    if program == "xcrun" && args.first().is_some_and(|arg| arg == "actool") =>
                {
                    Some(args.join(" "))
                }
                _ => None,
            })
            .expect("a step runs actool")
    };

    let mac_context = context(&config, &compiled, "macos", &output);
    let mac = SwiftUiMacos.generate(&compiled.app, &mac_context).unwrap();
    assert!(has(&mac, "AppIcon-crimson.icon/icon.json"));
    assert!(
        support::collect_generated_swift(&mac, "Sources")
            .contains(r#"BernIconChoice(icon: (["Crimson": "AppIcon-crimson""#)
    );
    // The record in the about window turns.
    assert!(
        mac.iter()
            .filter(|file| file.path.extension().is_some_and(|ext| ext == "swift"))
            .any(|file| String::from_utf8_lossy(&file.contents)
                .contains(".bernSpin(true, period: 12.0)"))
    );
    // Its picture beneath, pre-blurred and lit under the pointer, inside its
    // corner.
    assert!(
        mac.iter()
            .filter(|file| file.path.extension().is_some_and(|ext| ext == "swift"))
            .any(|file| {
                let text = String::from_utf8_lossy(&file.contents);
                text.contains("blur: 16.0)")
                    && text.contains(".clipShape(SwiftUI.RoundedRectangle(cornerRadius: 12.0, style: .continuous))")
                    && text.contains(".bernGlow(1.0, opacity: 0.3, corner: 12.0)")
            })
    );
    let args = actool(&SwiftUiMacos.plan(&compiled.app, &mac_context).unwrap());
    assert!(args.contains("--alternate-app-icon AppIcon-neon"), "{args}");
    assert!(!args.contains("--app-icon"), "{args}");

    let ios_context = context(&config, &compiled, "ios", &output);
    let ios = SwiftUiIos.generate(&compiled.app, &ios_context).unwrap();
    assert!(has(&ios, "AppIcon-ultramarine.icon/icon.json"));
    let plist = text(&ios, "Gallery.app/Info.plist");
    assert!(
        plist.contains("<key>CFBundleAlternateIcons</key>"),
        "{plist}"
    );
    assert!(
        plist.contains("<string>AppIcon-crimson</string>"),
        "{plist}"
    );
    let args = actool(&SwiftUiIos.plan(&compiled.app, &ios_context).unwrap());
    assert!(args.contains("AppIcon-crimson.icon"), "{args}");
    assert!(
        args.contains("--alternate-app-icon AppIcon-crimson"),
        "{args}"
    );
    let _ = std::fs::remove_dir_all(&art);
}

/// A scene's background bleeds to the window's edges; the traffic lights
/// keep their room on macOS only.
#[test]
fn scene_layers_bleed_and_window_buttons_keep_the_traffic_lights_room() {
    use bern_ir::{Element, Expr, ExprKind, Node, Prop};
    use bern_protocol::{Type, Value};
    let (config, mut compiled) = showcase();
    let element = |kind: &str, props: Vec<(&str, Prop)>, children| {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: format!("test.{kind}"),
            props: props
                .into_iter()
                .map(|(name, prop)| (name.into(), prop))
                .collect(),
            template: None,
            children,
            action: None,
            skeleton: None,
            source: SourceLocation {
                file: "scene.rs".into(),
                line: 1,
                column: 1,
            },
        })
    };
    let number = |value| Prop::Number { value };
    let place = |x, y, width, height| {
        vec![
            ("x", number(x)),
            ("y", number(y)),
            ("width", number(width)),
            ("height", number(height)),
        ]
    };
    let mut background = place(0.0, 0.0, 1280.0, 800.0);
    background.push((
        "bleed",
        Prop::Expr {
            expr: Expr {
                ty: Type::Bool,
                kind: ExprKind::Literal {
                    value: Value::Bool(true),
                },
            },
        },
    ));
    compiled.app.components[0].body = element(
        "ScaleBox",
        vec![("width", number(1280.0)), ("height", number(800.0))],
        vec![
            element("Positioned", background, vec![]),
            element(
                "Positioned",
                place(14.0, 0.0, 1246.0, 64.0),
                vec![element(
                    "Row",
                    vec![],
                    vec![
                        element("WindowButtons", vec![], vec![]),
                        element("Spacer", vec![], vec![]),
                    ],
                )],
            ),
        ],
    );
    let output = workspace().join("target/bern-test/scene-bleed");
    let context = context(&config, &compiled, "macos", &output);
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let source = support::collect_generated_swift(&files, "Sources");
    assert!(
        source.contains(
            ".modifier(BernBleedingLayer(x: 0.0, y: 0.0, width: 1280.0, height: 800.0, bleed: true))"
        ),
        "{source}"
    );
    // A layer that does not bleed keeps its own space for its layers.
    assert!(
        source.contains(".environment(\\.bernSceneRoom, nil)"),
        "{source}"
    );
    assert!(
        source.contains("#if os(macOS)\n")
            && source.contains("SwiftUI.Color.clear.frame(width: 84, height: 1)"),
        "{source}"
    );
}

/// A backdrop that bleeds keeps its place and draws past the safe area on
/// a phone, at the top of a vertical scroll view's content also through
/// the room the scroll view keeps above it; a Mac window has no safe area
/// at its sides to pass.
#[test]
fn a_bleeding_canvas_passes_the_safe_area_on_a_phone() {
    use bern_ir::{Element, Node, Prop};
    let (config, mut compiled) = showcase();
    let element = |kind: &str, props: Vec<(&str, Prop)>, children: Vec<Node>| {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: format!("test.{kind}"),
            props: props
                .into_iter()
                .map(|(name, prop)| (name.into(), prop))
                .collect(),
            template: None,
            children,
            action: None,
            skeleton: None,
            source: SourceLocation {
                file: "canvas.rs".into(),
                line: 1,
                column: 1,
            },
        })
    };
    let canvas = element(
        "Canvas",
        vec![
            ("height", Prop::Number { value: 400.0 }),
            (
                "bleed",
                Prop::Keyword {
                    value: "true".into(),
                },
            ),
        ],
        vec![],
    );
    compiled.app.components[0].body = element("ScrollView", vec![], vec![canvas]);
    let source = |files: Vec<bern_target_api::GeneratedFile>| {
        support::collect_generated_swift(&files, "Sources")
    };
    let output = workspace().join("target/bern-test/canvas-bleed");
    let phone = source(
        SwiftUiIos
            .generate(&compiled.app, &context(&config, &compiled, "ios", &output))
            .unwrap(),
    );
    assert!(
        phone.contains("SwiftUI.Color.clear\n") && phone.contains(".bernBleed {\n"),
        "{phone}"
    );
    // The scroll view marks the top of its content and the room above it.
    assert!(
        phone.contains(".coordinateSpace(.named(bernScrollContentSpace))\n")
            && phone.contains(".bernScrollTopRoom()\n"),
        "{phone}"
    );
    let mac = source(
        SwiftUiMacos
            .generate(
                &compiled.app,
                &context(&config, &compiled, "macos", &output),
            )
            .unwrap(),
    );
    assert!(
        !mac.contains(".bernBleed") && !mac.contains(".bernScrollTopRoom()"),
        "{mac}"
    );
}

const STAGE_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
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

/// A drop area that opens videos, written directly in the window.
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
                    Text(content: tr! { "en" => "Clip" })
                } => app.add()
            }
        }
    }
}
"#;

/// A project of the interface `ui` over a small protocol, compiled from
/// sources written under `dir`.
fn stage_project(dir: &Path, ui: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("stage-protocol", STAGE_PROTOCOL),
        ("stage-ui", ui),
        ("stage-core", ""),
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

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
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

/// A variant of a control written directly in a window, not in a
/// component, has its style in `BernStyles` as one in a component has, on
/// macOS and iOS; the Swift type-checks.
#[test]
fn a_style_variant_in_a_window_is_defined() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/swiftui-stage-project"),
        STAGE_UI,
    );
    for (name, target) in [
        ("macos", &SwiftUiMacos as &dyn Target),
        ("ios", &SwiftUiIos),
    ] {
        let output = root.join(format!("target/bern-test/swiftui-stage-{name}"));
        let _ = std::fs::remove_dir_all(&output);
        let context = context(&config, &compiled, name, &output);
        let problems = target.check(&compiled.app, &context.target);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        for file in target.generate(&compiled.app, &context).unwrap() {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let generated = support::read_generated_swift(&output.join("Sources"));
        let defined = generated
            .find("enum BernStyles {\n    static let buttonStage = BernStyle(")
            .unwrap_or_else(|| panic!("{name}: `buttonStage` is not defined:\n{generated}"));
        let used = generated
            .find(".buttonStyle(BernButtonStyle(style: BernStyles.buttonStage))")
            .unwrap_or_else(|| panic!("{name}: the button does not use its style:\n{generated}"));
        assert!(defined < used, "{generated}");
    }
    support::check_ios(&root, &root.join("target/bern-test/swiftui-stage-ios"));
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = root.join("target/bern-test/swiftui-stage-macos/Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// A drop area that opens files, written directly in a window rather than
/// in a component, still has the Info.plist list its kinds as document
/// types, on macOS and iOS.
#[test]
fn a_drop_in_a_window_lists_its_document_types() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/swiftui-drop-project"), DROP_UI);
    for (name, target, own) in [
        (
            "macos",
            &SwiftUiMacos as &dyn Target,
            "<key>CFBundleTypeExtensions</key>",
        ),
        (
            "ios",
            &SwiftUiIos,
            "<string>dev.bern.stage.file.mkv</string>",
        ),
    ] {
        let output = root.join(format!("target/bern-test/swiftui-drop-{name}"));
        let context = context(&config, &compiled, name, &output);
        let problems = target.check(&compiled.app, &context.target);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        let files = target.generate(&compiled.app, &context).unwrap();
        let plist = files
            .iter()
            .find(|file| file.path.ends_with("Info.plist"))
            .unwrap_or_else(|| panic!("{name}: no Info.plist"));
        let plist = String::from_utf8_lossy(&plist.contents);
        for expected in [
            "<key>CFBundleDocumentTypes</key>",
            "<string>Video</string>",
            "<string>public.movie</string>",
            own,
        ] {
            assert!(
                plist.contains(expected),
                "{name}: missing `{expected}`:\n{plist}"
            );
        }
    }
}

/// Content smaller than the window starts at its top leading corner, as on
/// the other targets: a column written directly in the window spans its
/// width, its alignment placing its items across it, also through a
/// component; a stack without a size fills the window. A column inside
/// them keeps its own width. The Swift type-checks.
#[test]
fn content_in_a_window_starts_at_its_top_leading_corner() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/swiftui-place-project"),
        PLACE_UI,
    );
    for (name, target) in [
        ("macos", &SwiftUiMacos as &dyn Target),
        ("ios", &SwiftUiIos),
    ] {
        let output = root.join(format!("target/bern-test/swiftui-place-{name}"));
        let _ = std::fs::remove_dir_all(&output);
        let context = context(&config, &compiled, name, &output);
        let problems = target.check(&compiled.app, &context.target);
        assert!(problems.is_empty(), "{name}: {problems:?}");
        for file in target.generate(&compiled.app, &context).unwrap() {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let generated = support::read_generated_swift(&output.join("Sources"));
        let style = std::fs::read_to_string(output.join("Sources/BernStyle.swift")).unwrap();
        // The window places its content at its top leading corner.
        assert!(
            style.contains(
                ".frame(width: bounds.size.width, height: bounds.size.height, alignment: .topLeading)"
            ),
            "{name}"
        );
        let window = &generated[generated.find("struct BernWindow0").unwrap()..];
        assert_eq!(
            window
                .matches(".frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)")
                .count(),
            1,
            "{name}: the stack fills the window:\n{window}"
        );
        let lines: Vec<&str> = window.lines().map(str::trim).collect();
        let call = lines
            .iter()
            .position(|line| *line == "AppView_centered()")
            .unwrap();
        assert_eq!(
            lines[call + 1],
            ".frame(maxWidth: .infinity, alignment: .center)",
            "{name}: the component's column spans the window:\n{window}"
        );
        assert_eq!(
            window
                .matches(".frame(maxWidth: .infinity, alignment: .leading)")
                .count(),
            1,
            "{name}: the column spans the window:\n{window}"
        );
        // The inner column and the component's own body keep their width.
        assert!(
            !window.contains(".frame(maxWidth: .infinity, alignment: .trailing)"),
            "{name}:\n{window}"
        );
        let component = &generated[generated.find("struct AppView_centered").unwrap()..];
        let component = &component[..component
            .find("struct BernWindow0")
            .unwrap_or(component.len())];
        assert!(
            !component.contains("maxWidth: .infinity"),
            "{name}:\n{component}"
        );
    }
    support::check_ios(&root, &root.join("target/bern-test/swiftui-place-ios"));
    if !Command::new("xcrun")
        .arg("--find")
        .arg("swiftc")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("swiftc not available; skipping type check");
        return;
    }
    let sources = root.join("target/bern-test/swiftui-place-macos/Sources");
    let result = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

/// Whole-window motion runs through a render-time `Transition` (no `GeometryEffect`
/// or async `.task` start) so Core Animation composites at 120Hz without shifting
/// safe areas or overshooting past the entry edge.
#[test]
fn whole_window_motion_uses_composited_render_transition() {
    let style = include_str!("../templates/BernStyle.swift");
    assert!(!style.contains("BernMoveIn"));
    assert!(!style.contains("BernMoveOut"));
    assert!(style.contains("private struct BernWholeMoveTransition: Transition"));
    assert!(style.contains("BernWholeMoveTransition(edge: edge, distanceFactor: 1.0)"));
    assert!(style.contains("BernWholeMoveTransition(edge: edge, distanceFactor: 1.1)"));
    assert!(style.contains("damping: max($0.damping, 1.0)"));
    assert!(
        style.contains("var entersItself: Bool {\n        if case .grow = self { return true }")
    );
    assert!(style.contains("if corner > 0 {\n                blur(radius: radius).clipShape("));
    assert!(style.contains("} else {\n                blur(radius: radius).clipped()"));
}

/// Slider feedback is tied to the interaction binding, never observed values.
#[test]
fn slider_feedback_uses_native_ios_selection_only_during_interaction() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    assert!(runtime.contains("BernSliderInteraction(value: previewBinding"));
    assert!(runtime.contains("if feedbackEnabled && editing && next != value"));
    assert!(runtime.contains("if feedbackEnabled && active && !editing"));
    assert!(runtime.contains("if #available(iOS 26.0, *)"));
    assert!(runtime.contains("content.sensoryFeedback(.selection, trigger: trigger)"));
    let controls = include_str!("../src/swift/controls.rs");
    assert!(controls.contains("BernSliderInteraction(value: {}"));
    assert!(controls.contains("SwiftUI.Slider(value: binding"));
    let media = include_str!("../templates/BernMedia.swift");
    assert!(media.contains("BernSliderInteraction(value: $value"));
}

/// `ColorPicker` with both `i64` draft and `i64` controlled sources, inside a
/// `Window(role: utility, overlay:)`, type-checks cleanly under Swift 6.
#[test]
fn utility_overlay_window_and_int_color_picker_typecheck_in_swift() {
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
            ColorPicker(id: controlled, label: tr! { "en" => "Color" }, current: app.color) => app.set_color(app.color)
            ColorPicker(id: draft_float, label: tr! { "en" => "Draft Float" }, value: draft.picked)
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
    let dir =
        std::env::temp_dir().join(format!("bern-swiftui-utility-color-{}", std::process::id()));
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
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let out = dir.join("out");
    let ctx = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out.clone(),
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
    let files = SwiftUiMacos.generate(&compiled.app, &ctx).unwrap();
    for file in &files {
        let path = out.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = out.join("Sources");
    if cfg!(target_os = "macos")
        && Command::new("xcrun")
            .arg("--find")
            .arg("swiftc")
            .output()
            .is_ok_and(|o| o.status.success())
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected the generated code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_checked_popover_shape_opacity_saturation_color_and_sidebar_collapsed_typecheck() {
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
                    PopoverButton(id: options, label: tr! { "en" => "Options" }, icon: "gearshape") {
                        Button(id: check, label: tr! { "en" => "Test connection" }) => app.toggle()
                        Button(id: save, label: tr! { "en" => "Save" }, prominence: prominent) => app.toggle()
                    }
                    Label(title: tr! { "en" => "OK" }, icon: "checkmark.circle.fill", color: status.success)
                    IconButton(id: fav, icon: "heart.fill", label: tr! { "en" => "Like" }, color: status.error) => app.toggle()
                    Image(source: draft.picture, width: 120, height: 80, saturation: app.amount, animate: smooth)
                    Marquee(duration: 5, opacity: 0.6) {
                        Text(content: tr! { "en" => "Banner" })
                    }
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
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-controls-sidebar-{}",
        std::process::id()
    ));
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
        "[app]\nid = \"controls\"\nbundle_id = \"dev.bern.controls\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Controls\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"controls-protocol\"\nsource = \"controls-protocol/src/lib.rs\"\n[engine]\npackage = \"controls-core\"\ntype = \"controls_core::Engine\"\n[ui]\npackage = \"controls-ui\"\nsources = [\"controls-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = dir.join("out");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        "BernSplitView(collapsed: SwiftUI.Binding(get: { session_Draft.collapsed }, set: { session_Draft.collapsed = $0 }), selectionID: AnyHashable(session_Draft.tab))",
        "SwiftUI.Toggle(isOn: SwiftUI.Binding(",
        "triggerStyle: .circle(diameter: 32.0, plain: false)",
        "triggerStyle: .button(.icon, height: nil)",
        ".bernButtonLook(.secondary)",
        ".bernButtonLook(.prominent)",
        ".foregroundStyle(BernColor.role(\"status.success\").color)",
        ".foregroundStyle(BernColor.role(\"status.error\").color)",
        ".saturation(min(max(Double(",
        ".opacity(min(max(Double(",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    assert_eq!(
        generated.matches(".opacity(min(max(").count(),
        1,
        "Marquee owns its opacity:\n{generated}"
    );
    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected the generated code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn detail_footer_and_macos_form_background_typecheck() {
    let protocol = r#"
#[bern::protocol(namespace = "nav_footer", version = 1)]
pub mod nav_footer {
    use bern::prelude::*;

    #[value]
    pub enum Section {
        #[label(tr! { "en" => "Settings" })]
        Settings,
    }

    #[value]
    pub enum SubRoute {
        Audio,
    }

    #[state]
    pub struct State {
        #[content]
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use nav_footer_protocol::nav_footer::{self, Section, SubRoute};

#[bern::session]
pub struct Draft {
    pub tab: Section,
    pub path: Vec<SubRoute>,
    pub show_bar: bool,
}

#[component]
pub fn main_view(app: nav_footer::Client, #[session] draft: Draft) -> impl View {
    ui! {
        SplitView {
            Sidebar(selection: draft.tab) {
                SidebarItem(value: Section::Settings, label: tr! { "en" => "Settings" })
            }
            Detail(titled: false) {
                Navigation(path: draft.path) {
                    Form(title: tr! { "en" => "Settings" }) {
                        Section(title: tr! { "en" => "General" }) {
                            NavLink(id: open_audio, route: SubRoute::Audio) {
                                Text(content: tr! { "en" => "Audio" })
                            }
                            Button(id: credit_link, label: tr! { "en" => "Framework" }, cursor: pointer) {
                                Text(content: tr! { "en" => "Framework" })
                            } => app.ping()
                            Button(id: plain_link, label: tr! { "en" => "More" }, cursor: pointer) => app.ping()
                        }
                    }
                    Destination |route| {
                        match route {
                            SubRoute::Audio => {
                                Form(title: tr! { "en" => "Audio" }) {
                                    Section {
                                        Text(content: app.title)
                                    }
                                }
                            }
                        }
                    }
                }
                DetailFooter {
                    if draft.show_bar {
                        Divider
                        Text(content: app.title)
                    }
                }
            }
        }
    }
}

#[component]
pub fn app(app: nav_footer::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir =
        std::env::temp_dir().join(format!("bern-swiftui-detail-footer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("nav-footer-protocol", protocol),
        ("nav-footer-ui", ui),
        ("nav-footer-core", ""),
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
        "[app]\nid = \"navfooter\"\nbundle_id = \"dev.bern.navfooter\"\nversion = \"0.1.0\"\nname = { \"en\" = \"NavFooter\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"nav-footer-protocol\"\nsource = \"nav-footer-protocol/src/lib.rs\"\n[engine]\npackage = \"nav-footer-core\"\ntype = \"nav_footer_core::Engine\"\n[ui]\npackage = \"nav-footer-ui\"\nsources = [\"nav-footer-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = dir.join("out");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        "BernDetailContent {",
        "} footer: {",
        ".bernScrollContentBackgroundHidden()",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    assert!(
        generated.matches("BernDetailContent {").count() >= 2,
        "expected BernDetailContent on both Detail and Destination:\n{generated}"
    );
    assert!(
        generated
            .matches(".bernCursor(\"pointer\", enabled: true)")
            .count()
            == 2,
        "expected .bernCursor on both content and standard buttons:\n{generated}"
    );
    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected the generated code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tab_content_is_wrapped_in_a_single_container_view() {
    let protocol = r#"
#[bern::protocol(namespace = "tab_wrap", version = 1)]
pub mod tab_wrap {
    use bern::prelude::*;

    #[value]
    pub enum Page {
        #[label(tr! { "en" => "Home" })]
        Home,
        #[label(tr! { "en" => "Library" })]
        Library,
    }

    #[state]
    pub struct State {
        #[content]
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use tab_wrap_protocol::tab_wrap::{self, Page};

#[bern::session]
pub struct Draft {
    pub page: Page,
    pub detail: bool,
}

#[component]
pub fn library_page(app: tab_wrap::Client, #[session] draft: Draft) -> impl View {
    ui! {
        if draft.detail {
            Stack {
                Text(content: app.title)
            }
            Shortcut(key: "escape") => draft.detail.set(false)
        } else {
            Button(id: open_detail, label: tr! { "en" => "Open" }) => draft.detail.set(true)
        }
    }
}

#[component]
pub fn main_view(app: tab_wrap::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Tabs(id: main_tabs, selection: draft.page) {
            Tab(value: Page::Home, label: tr! { "en" => "Home" }, icon: "house") {
                Text(content: app.title)
            }
            Tab(value: Page::Library, label: tr! { "en" => "Library" }, icon: "books.vertical") {
                library_page(app: app)
            }
        }
    }
}

#[component]
pub fn app(app: tab_wrap::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tabs" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-tab-wrap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("tab-wrap-protocol", protocol),
        ("tab-wrap-ui", ui),
        ("tab-wrap-core", ""),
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
        "[app]\nid = \"tabwrap\"\nbundle_id = \"dev.bern.tabwrap\"\nversion = \"0.1.0\"\nname = { \"en\" = \"TabWrap\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"tab-wrap-protocol\"\nsource = \"tab-wrap-protocol/src/lib.rs\"\n[engine]\npackage = \"tab-wrap-core\"\ntype = \"tab_wrap_core::Engine\"\n[ui]\npackage = \"tab-wrap-ui\"\nsources = [\"tab-wrap-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.ios]\nplatform = \"ios\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();

    for (platform, backend) in [
        ("ios", &SwiftUiIos as &dyn Target),
        ("macos", &SwiftUiMacos as &dyn Target),
    ] {
        let target = config
            .targets
            .iter()
            .find(|t| t.platform.as_str() == platform)
            .unwrap()
            .clone();
        let problems = backend.check(&compiled.app, &target);
        assert!(problems.is_empty(), "{platform}: {problems:?}");
        let output = dir.join(format!("out-{platform}"));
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
        let files = backend.generate(&compiled.app, &context).unwrap();
        for file in &files {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &file.contents).unwrap();
        }
        let sources = output.join("Sources");
        let generated = support::read_generated_swift(&sources);
        let tab_view_start = generated
            .find("SwiftUI.TabView(selection:")
            .unwrap_or_else(|| panic!("{platform}: missing SwiftUI.TabView:\n{generated}"));
        let tab_view_section = &generated[tab_view_start..];
        let tab_view_end = tab_view_section
            .find(".bernAccentTint()")
            .unwrap_or(tab_view_section.len());
        let tab_view_body = &tab_view_section[..tab_view_end];
        assert_eq!(
            tab_view_body.matches("SwiftUI.ZStack {").count(),
            2,
            "{platform}: each Tab should wrap its body in a single SwiftUI.ZStack:\n{tab_view_body}"
        );
        assert!(
            !tab_view_body.contains("SwiftUI.Group {"),
            "{platform}: Tab must not wrap its body in transparent SwiftUI.Group:\n{tab_view_body}"
        );
        #[cfg(target_os = "macos")]
        if platform == "macos" {
            let result = Command::new("xcrun")
                .args([
                    "swiftc",
                    "-typecheck",
                    "-swift-version",
                    "6",
                    "-parse-as-library",
                ])
                .arg("-target")
                .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
                .arg("-module-cache-path")
                .arg(cache::module_cache(&root))
                .arg("-import-objc-header")
                .arg(sources.join("bern.h"))
                .arg(sources.join("BernRuntime.swift"))
                .arg(sources.join("BernMedia.swift"))
                .arg(sources.join("BernStyle.swift"))
                .arg(sources.join("BernAppKit.swift"))
                .args(support::generated_swift_files(&sources))
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "swiftc rejected the generated code:\n{}",
                String::from_utf8_lossy(&result.stderr)
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_controls_and_app_icons_typecheck_on_apple() {
    let protocol = r#"
#[bern::protocol(namespace = "player_proto", version = 1)]
pub mod player_proto {
    use bern::protocol::*;

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "One" })]
        One,
        #[label(tr! { "en" => "Two" })]
        Two,
    }

    #[value]
    pub struct RowItem {
        pub id: String,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub play_key: String,
        pub volume: f64,
        pub enabled: bool,
        pub tags: Vec<String>,
        pub rows: Vec<RowItem>,
    }

    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
        fn set_volume(&mut self, value: f64) -> Result<(), CommandError>;
        fn set_enabled(&mut self, value: bool) -> Result<(), CommandError>;
        fn reorder(&mut self, from: i64, to: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use player_proto::player_proto::{self, Mode};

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
    pub hover: Option<f64>,
    pub mode: Mode,
    pub move_from: i64,
    pub move_to: i64,
}

#[component]
pub fn main_view(app: player_proto::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(gap: 8) {
            Shortcut(key: "right", hold: draft.boosting, hold_after: 0.35, quiet: true) => app.toggle()
            Tooltip(content: tr! { "en" => "Play" }, keys: app.play_key) {
                IconButton(id: play, icon: "icons/custom.svg", label: tr! { "en" => "Play" }) => app.toggle()
            }
            Tooltip(content: tr! { "en" => "Equal" }, keys: "space", placement: above) {
                IconButton(id: eq, icon: "line.2.horizontal", label: tr! { "en" => "Equal" }) => app.toggle()
            }
            Label(title: tr! { "en" => "Two" }, icon: "line.2.horizontal", display: icon)
            Label(title: tr! { "en" => "Custom" }, icon: "icons/custom.svg", display: icon)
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
                    max: 1.0,
                    min_icon: "speaker.fill",
                    max_icon: "speaker.wave.3.fill",
                    hover: draft.hover,
                    continuous: true
                ) => app.set_volume(app.volume)
            }
            Slider(
                id: draft_vol,
                label: tr! { "en" => "Level" },
                axis: vertical,
                value: draft.level,
                min: 0.0,
                max: 1.0
            )
            Switch(id: sw, label: tr! { "en" => "Bright" }, checked: app.enabled, variant: bright) => app.set_enabled(app.enabled)
            Picker(id: seg, label: tr! { "en" => "Mode" }, value: draft.mode, style: segmented, shape: capsule)
            Picker(id: ch, label: tr! { "en" => "Chips" }, value: draft.mode, style: chips, shape: capsule)
            LanguagePicker(id: lang, label: tr! { "en" => "Language" })
            Reorderable(
                id: order,
                label: tr! { "en" => "Order" },
                items: app.rows,
                key: id,
                move_from: draft.move_from,
                move_to: draft.move_to,
                move_buttons: false
            ) |item| {
                Text(content: item.title)
                Spacer()
                Label(title: tr! { "en" => "Drag" }, icon: "line.3.horizontal", display: icon)
            } => app.reorder(draft.move_from, draft.move_to)
            Stack(variant: framed, height: 120) {
                NativeView(id: canvas, label: tr! { "en" => "Canvas" }, swiftui: "canvas.swift") {
                    NativeValue(name: tags, value: app.tags)
                    NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.toggle()
                }
            }
            Tooltip(content: tr! { "en" => "Toggle" }) {
                if app.enabled {
                    IconButton(id: toggle_on, icon: "play.fill", label: tr! { "en" => "On" }) => app.toggle()
                } else {
                    IconButton(id: toggle_off, icon: "pause.fill", label: tr! { "en" => "Off" }) => app.toggle()
                }
            }
        }
    }
}

#[component]
pub fn app(app: player_proto::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Player" }, initial: open, idle_after: 3.0) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let native_swift = r#"
import SwiftUI

struct CanvasNativeView: View {
    let props: CanvasNativeProps
    let actions: CanvasNativeActions
    let theme: BernNativeTheme

    var body: some View {
        Text(verbatim: props.tags.joined(separator: ","))
    }
}
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 3l14 9-14 9V3z" fill="currentColor"/></svg>"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-player-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("player-proto", protocol),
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
    std::fs::write(dir.join("player-ui/src/canvas.swift"), native_swift).unwrap();
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/custom.svg"), svg).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"player\"\nbundle_id = \"dev.bern.player\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Player\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"player-proto\"\nsource = \"player-proto/src/lib.rs\"\n[engine]\npackage = \"player-core\"\ntype = \"player_core::Engine\"\n[ui]\npackage = \"player-ui\"\nsources = [\"player-ui/src/lib.rs\"]\nroot = \"app\"\n[resources]\npaths = [\"icons/custom.svg\"]\n[targets.macos]\nplatform = \"macos\"\n",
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
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(
        problems.iter().all(|d| !d.is_error()),
        "SwiftUI check should only warn on switch_knob, not error: {problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|d| d.message.contains("switch_knob") || d.message.contains("Switch")),
        "expected switch_knob warning on SwiftUI: {problems:?}"
    );
    let output = dir.join("out-macos");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        "enum BernAppIconCatalog {",
        "BernAppIcons.install(BernAppIconCatalog.path)",
        "BernHoldKeyShortcut(",
        "BernControlledVerticalSlider(",
        "BernVerticalSlider(",
        "placement: \"above\"",
        ".fontWeight(.bold)",
        ".bernTooltip(",
        "bern.language.system",
        "let tags: [String]",
        "BernIconLabel(title: BernText.string(\"main_view.0.3.title\"), icon: \"line.2.horizontal\")",
        "BernIconLabel(title: BernText.string(\"main_view.0.4.title\"), icon: \"icons/custom.svg\")",
        "moveButtons: false,",
    ] {
        assert!(
            generated.contains(expected),
            "BernGenerated.swift lacks `{expected}`:\n{generated}"
        );
    }
    assert!(
        !generated.contains("systemImage: \"line.2.horizontal\""),
        "BernGenerated.swift must never emit raw SF Symbol `line.2.horizontal`:\n{generated}"
    );
    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources));
        cmd.arg(dir.join("player-ui/src/canvas.swift"));
        for file in &files {
            if file.path.extension().and_then(|e| e.to_str()) == Some("swift")
                && !file.path.starts_with("Sources/Generated")
                && !matches!(
                    file.path.file_name().and_then(|n| n.to_str()),
                    Some(
                        "BernRuntime.swift"
                            | "BernMedia.swift"
                            | "BernStyle.swift"
                            | "BernAppKit.swift"
                    )
                )
            {
                cmd.arg(output.join(&file.path));
            }
        }
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected player controls Swift code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sidebar_label_adapts_icon_foreground_to_selection_prominence() {
    let style_swift = include_str!("../templates/BernStyle.swift");
    let start = style_swift
        .find("private struct BernSidebarIcon")
        .expect("BernSidebarIcon must exist in BernStyle.swift");
    let slice = &style_swift[start..];
    let end = slice
        .find("// MARK: - Theme")
        .expect("Theme marker after BernSidebarLabel");
    let section = &slice[..end];
    assert!(
        section.contains("backgroundProminence")
            && section.contains("prominence == .increased")
            && section.contains(".foregroundStyle(.primary)"),
        "BernSidebarLabel must switch icon to .primary on increased backgroundProminence:\n{section}"
    );
}

#[test]
fn image_placeholder_hover_delay_and_lazy_row_typecheck() {
    let protocol = r#"
#[bern::protocol(namespace = "opt_proto", version = 1)]
pub mod opt_proto {
    use bern::prelude::*;

    #[value]
    pub struct CardItem {
        pub id: String,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub items: Vec<CardItem>,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use opt_proto::opt_proto;

#[bern::value]
pub enum Route {
    Detail,
}

#[bern::session]
pub struct Draft {
    pub picture: MediaSource,
    pub path: Vec<Route>,
}

#[component]
pub fn app(app: opt_proto::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Opt" }, initial: open) {
                Navigation(path: draft.path) {
                    Column(gap: 16) {
                        Image(source: draft.picture, width: 120, height: 80, fit: cover) {
                            Text(content: tr! { "en" => "Loading" })
                        }
                        Image(source: draft.picture, width: 64, height: 64, fit: contain)
                        Stack {
                            Text(content: tr! { "en" => "Hoverable" })
                            Hover(delay: 0.15) => app.ping()
                        }
                        NavLink(id: open_detail, route: Route::Detail) {
                            Text(content: tr! { "en" => "Details" })
                            Hover => app.ping()
                        }
                        ScrollView(axis: horizontal) {
                            Row(gap: 12) {
                                ForEach(items: app.items, key: id) |item| {
                                    Text(content: item.title)
                                }
                            }
                        }
                    }
                    Destination |route| {
                        match route {
                            Route::Detail => {
                                Text(content: tr! { "en" => "Detail" })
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
    let dir = std::env::temp_dir().join(format!("bern-swiftui-opt-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [("opt-proto", protocol), ("opt-ui", ui), ("opt-core", "")] {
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
        "[app]\nid = \"opt\"\nbundle_id = \"dev.bern.opt\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Opt\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"opt-proto\"\nsource = \"opt-proto/src/lib.rs\"\n[engine]\npackage = \"opt-core\"\ntype = \"opt_core::Engine\"\n[ui]\npackage = \"opt-ui\"\nsources = [\"opt-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n[targets.tvos]\nplatform = \"tvos\"\n",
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

    let macos_target = config
        .targets
        .iter()
        .find(|t| t.name == "macos")
        .unwrap()
        .clone();
    let app = bern_target_api::style::for_platforms(&compiled.app, &["macos"]);
    let app = app.on_platform("macos");
    let problems = SwiftUiMacos.check(&app, &macos_target);
    assert!(
        problems.iter().all(|d| !d.is_error()),
        "macOS check failed: {problems:?}"
    );
    let output = dir.join("out-macos");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: macos_target,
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
    let files = SwiftUiMacos.generate(&app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    assert!(
        generated
            .contains("width: 120.0, height: 80.0, fit: .cover, aspect: nil, oneSize: true) {"),
        "expected trailing placeholder closure on Image:\n{generated}"
    );
    assert!(
        generated
            .contains("width: 64.0, height: 64.0, fit: .contain, aspect: nil, oneSize: true)\n"),
        "expected no trailing closure on plain Image:\n{generated}"
    );
    assert!(
        generated.contains("hoverDelay: 0.15, shaped: true)"),
        "expected Hover(delay: 0.15) on Stack:\n{generated}"
    );
    assert!(
        generated.contains("hoverDelay: 0.0, shaped: true)"),
        "expected Hover without delay on NavLink:\n{generated}"
    );
    assert!(
        generated.contains("SwiftUI.LazyHStack(alignment: .center, spacing: 12.0) {"),
        "expected LazyHStack for horizontal lazy Row:\n{generated}"
    );
    assert!(!generated.contains("unsupported Hover"), "{generated}");

    let tvos_target = config
        .targets
        .iter()
        .find(|t| t.name == "tvos")
        .unwrap()
        .clone();
    let tv_app = compiled.app.on_platform("tvos");
    let tv_problems = bern_backend_swiftui::SwiftUiTvos.check(&tv_app, &tvos_target);
    assert!(
        tv_problems.iter().all(|d| !d.is_error()),
        "tvOS check should only warn for Hover: {tv_problems:?}"
    );
    assert!(
        tv_problems.iter().any(|d| d.message.contains("Hover")),
        "expected Hover warning on tvOS: {tv_problems:?}"
    );

    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_palette_and_native_theme_role_typecheck() {
    let root = workspace();
    let dir = root.join("target/bern-test/swiftui-runtime-palette-src");
    let output = root.join("target/bern-test/swiftui-runtime-palette");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    let protocol = r#"
#[bern::protocol(namespace = "palette_demo", version = 1)]
pub mod palette_demo {
    #[state]
    pub struct State {
        pub palette: String,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use palette_demo_protocol::palette_demo;

style! {
    Stack.card {
        background: surface.panel,
        border: border(control.border, width: 1),
        corner: 10,
    }
    Button.chip {
        background: fill.subtle,
        foreground: text.primary,
        hover: background(fill.strong),
        pressed: background(surface.raised),
        disabled: background(disabled.surface) + foreground(disabled.foreground),
    }
}

#[component]
pub fn app(app: palette_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, palette: app.palette) {
            Window(id: main, title: tr! { "en" => "Palette" }, initial: open) {
                Stack(variant: card) {
                    Column(gap: 8) {
                        Button(id: ping, label: tr! { "en" => "Ping" }, variant: chip) => app.ping()
                        Canvas(width: 80, height: 24) {
                            Shape(kind: rounded, fill: surface.raised, stroke: control.border)
                        }
                        NativeView(id: preview, label: tr! { "en" => "Preview" }, swiftui: "preview.swift") {
                            NativeAction(id: tap, label: tr! { "en" => "Tap" }) => app.ping()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let native_swift = r#"
import SwiftUI

struct PreviewNativeView: View {
    let props: PreviewNativeProps
    let actions: PreviewNativeActions
    let theme: BernNativeTheme

    var body: some View {
        Rectangle()
            .fill(theme.role("surface.panel"))
            .overlay(theme.surface.opacity(0.1))
    }
}
"#;
    for (package, source) in [
        ("palette-demo-protocol", protocol),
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
    std::fs::write(dir.join("palette-ui/src/preview.swift"), native_swift).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"palette_demo\"\nbundle_id = \"dev.bern.palettedemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Palette Demo\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"palette-demo-protocol\"\nsource = \"palette-demo-protocol/src/lib.rs\"\n[engine]\npackage = \"palette-core\"\ntype = \"palette_core::Engine\"\n[ui]\npackage = \"palette-ui\"\nsources = [\"palette-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets[0].clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    assert!(
        generated.contains("func role(_ name: String) -> Color { BernColor.role(name).color }"),
        "expected BernNativeTheme.role:\n{generated}"
    );
    assert!(
        generated.contains("v0 = BernThemeState.shared.palette, v1 = BernThemeState.shared.accent"),
        "expected Canvas to capture palette/accent:\n{generated}"
    );

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources))
        .arg(dir.join("palette-ui/src/preview.swift"));
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn macos_native_tooltip_overlay_and_default_suppression() {
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-tooltip-{}", std::process::id()));
    let output =
        std::env::temp_dir().join(format!("bern-swiftui-tooltip-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);

    let protocol = r#"
#[bern::protocol(namespace = "tooltip_demo", version = 1)]
pub mod tooltip_demo {
    #[state]
    pub struct State {
        pub active: bool,
        pub color: i64,
    }
    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
        fn set_color(&mut self, color: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use tooltip_demo_protocol::tooltip_demo;

style! {
    IconButton.tool_btn {
        background: surface.raised,
        corner: 6,
        padding: 4,
    }
}

#[component]
pub fn app(app: tooltip_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tooltip Demo" }, initial: open) {
                ScrollView {
                    Column(gap: 8) {
                        Tooltip(content: tr! { "en" => "Styled tool tip" }, keys: "cmd+b") {
                            IconButton(
                                id: styled_icon,
                                icon: "paintbrush",
                                label: tr! { "en" => "Brush" },
                                variant: tool_btn,
                            ) => app.toggle()
                        }
                        IconButton(
                            id: plain_icon,
                            icon: "magnifyingglass",
                            label: tr! { "en" => "Search" },
                        ) => app.toggle()
                        Tooltip(content: tr! { "en" => "Snap toggle tip" }) {
                            Switch(
                                id: snap_btn,
                                label: tr! { "en" => "Snap" },
                                style: button,
                                checked: app.active,
                            ) => app.toggle()
                        }
                        Tooltip(content: tr! { "en" => "Pick primary color" }) {
                            ColorPicker(
                                id: primary_color,
                                label: tr! { "en" => "Color" },
                                current: app.color,
                            ) => app.set_color(app.color)
                        }
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("tooltip-demo-protocol", protocol),
        ("tooltip-ui", ui),
        ("tooltip-core", ""),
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
        "[app]\nid = \"tooltip_demo\"\nbundle_id = \"dev.bern.tooltipdemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Tooltip Demo\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"tooltip-demo-protocol\"\nsource = \"tooltip-demo-protocol/src/lib.rs\"\n[engine]\npackage = \"tooltip-core\"\ntype = \"tooltip_core::Engine\"\n[ui]\npackage = \"tooltip-ui\"\nsources = [\"tooltip-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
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
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");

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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }

    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    let style_swift = std::fs::read_to_string(sources.join("BernStyle.swift")).unwrap();

    assert_eq!(
        generated.matches(".bernDefaultTooltip(").count(),
        3,
        "expected styled IconButton, plain IconButton, and button-style Switch to emit .bernDefaultTooltip:\n{generated}"
    );
    assert!(
        !generated.contains(".help("),
        "controls should use .bernDefaultTooltip instead of raw .help:\n{generated}"
    );
    assert_eq!(
        generated.matches(".bernTooltip(").count(),
        3,
        "expected three explicit .bernTooltip wrappers:\n{generated}"
    );
    assert!(
        generated.contains("keys: \"cmd+b\""),
        "expected shortcut keys on Tooltip:\n{generated}"
    );
    assert!(
        generated.contains(".toggleStyle(BernButtonToggleStyle())")
            && !generated.contains(".toggleStyle(.button)"),
        "button-style Switch should use BernButtonToggleStyle:\n{generated}"
    );
    for expected in [
        "var bernHasTooltip: Bool",
        "func bernDefaultTooltip(_ text: String)",
        "private struct BernMacTooltipOverlay: NSViewRepresentable",
        "private final class BernMacTooltipView: NSView, NSViewToolTipOwner",
        "override func hitTest(_ point: NSPoint) -> NSView?",
        "addToolTip(rect, owner: self, userData: nil)",
        ".environment(\\.bernHasTooltip, true)",
        ".accessibilityHint(Text(verbatim: shown))",
        "var bernOnAccent: Color?",
        "var bernForeground: Color?",
        "struct BernTintModifier: ViewModifier",
        "struct BernButtonToggleStyle: ToggleStyle",
    ] {
        assert!(
            style_swift.contains(expected),
            "BernStyle.swift lacks `{expected}`"
        );
    }

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources));
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated tooltip code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn hidden_shortcuts_avoid_localized_buttons_and_modals_animate_crisply() {
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-modal-perf-{}", std::process::id()));
    let output = std::env::temp_dir().join(format!(
        "bern-swiftui-modal-perf-out-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);

    let protocol = r#"
#[bern::protocol(namespace = "modal_perf", version = 1)]
pub mod modal_perf {
    #[state]
    pub struct State {
        pub count: i64,
    }
    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use modal_perf_protocol::modal_perf;

#[bern::session]
pub struct Draft {
    pub open: bool,
    pub holding: bool,
}

#[component]
pub fn app(app: modal_perf::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Modal Shortcut Demo" }, initial: open) {
                Column(gap: 12) {
                    Shortcut(key: "cmd+k") => draft.open.set(true)
                    Shortcut(key: "right", hold: draft.holding, hold_after: 0.3, quiet: true) => app.bump()
                    Button(id: open_modal, label: tr! { "en" => "Open" }) => draft.open.set(true)
                    if draft.open {
                        Modal(width: 420) {
                            Column(gap: 8) {
                                Text(content: tr! { "en" => "Dialog" })
                                Button(id: close_modal, label: tr! { "en" => "Close" }) => draft.open.set(false)
                            }
                        } => draft.open.set(false)
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("modal-perf-protocol", protocol),
        ("modal-perf-ui", ui),
        ("modal-perf-core", ""),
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
        "[app]\nid = \"modal_perf\"\nbundle_id = \"dev.bern.modalperf\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Modal Shortcut Demo\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"modal-perf-protocol\"\nsource = \"modal-perf-protocol/src/lib.rs\"\n[engine]\npackage = \"modal-perf-core\"\ntype = \"modal_perf_core::Engine\"\n[ui]\npackage = \"modal-perf-ui\"\nsources = [\"modal-perf-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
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
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");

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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }

    let sources = output.join("Sources");
    let style_swift = std::fs::read_to_string(sources.join("BernStyle.swift")).unwrap();
    let runtime_swift = std::fs::read_to_string(sources.join("BernRuntime.swift")).unwrap();

    for forbidden in [
        "Button(\"\",",
        "Text(\"+\\(items.count - count)\")",
        "Text(\"esc\")",
        ".accessibilityLabel(\"Close search\")",
        "TextField(\"\",",
        "Stepper(\"\",",
    ] {
        assert!(
            !style_swift.contains(forbidden),
            "BernStyle.swift should not contain `{forbidden}`"
        );
    }
    assert_eq!(
        style_swift
            .matches("Button(action: action) { EmptyView() }\n")
            .count(),
        4,
        "all four hidden-shortcut sites should use EmptyView buttons"
    );
    let modal_host_start = style_swift.find("struct BernModalHost: View").unwrap();
    let modal_host_end = modal_host_start
        + style_swift[modal_host_start..]
            .find("private struct BernModalSurface")
            .unwrap();
    let modal_host = &style_swift[modal_host_start..modal_host_end];
    for expected in [
        "withAnimation(.easeOut(duration: 0.14))",
        "withAnimation(.easeOut(duration: 0.10))",
        "DispatchQueue.main.asyncAfter(deadline: .now() + 0.10",
        ".scaleEffect((reduce || shown ? 1.0 : 0.97) * active.scale)",
        ".offset(y: (reduce || shown) ? 0 : -4)",
    ] {
        assert!(
            modal_host.contains(expected),
            "BernModalHost lacks `{expected}`"
        );
    }

    let modal_overlay_start = runtime_swift
        .find(".overlayPreferenceValue(BernModalContent.self)")
        .unwrap();
    let modal_overlay_end = modal_overlay_start
        + runtime_swift[modal_overlay_start..]
            .find(".bernHeroRoot()")
            .unwrap();
    let modal_overlay = &runtime_swift[modal_overlay_start..modal_overlay_end];
    assert!(
        !modal_overlay.contains(".animation("),
        "outer BernModalContent overlay should not compound a second animation:\n{modal_overlay}"
    );
    assert!(
        !modal_overlay.contains(".transition(.opacity)"),
        "outer BernModalContent overlay should not compound an outer opacity transition:\n{modal_overlay}"
    );
    assert!(
        !runtime_swift.contains("SwiftUI.Text(\"\\(sung)\\(now)\\(rest)\")"),
        "bernLit should avoid LocalizedStringKey interpolation"
    );

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources));
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated modal/shortcut code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn runtime_handles_local_http_platform_requests() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    for expected in [
        r#"case "can_open_local_http", "open_local_http":"#,
        r#"host == "127.0.0.1" || host == "localhost" || host == "::1" || host == "[::1]""#,
        r#"if name == "open_local_http""#,
        r#"if name == "can_open_local_http""#,
    ] {
        assert!(
            runtime.contains(expected),
            "BernRuntime.swift should contain `{expected}`"
        );
    }
}

/// AppKit tracking on an offset child can miss its visually exposed bounds.
/// Send local moves through SwiftUI and check the actual panel owner.
#[cfg(target_os = "macos")]
#[test]
fn progressive_hover_follows_adjacent_controls_in_an_offset_row() {
    let style = include_str!("../templates/BernStyle.swift");
    let start = style
        .find("private final class BernMacProgressiveTooltipPanel")
        .unwrap();
    let end = style
        .find("private let bernMacProgressiveTooltips =")
        .unwrap();
    let source = format!(
        "import AppKit\nimport SwiftUI\n{}\n{}",
        &style[start..end],
        r#"
private final class TestWindow: NSPanel {
    var active = true
    override var isKeyWindow: Bool { active }
    func simulateActivation() {
        active = true
        NotificationCenter.default.post(name: NSWindow.didBecomeKeyNotification, object: self)
    }
    var point = NSPoint(x: 5, y: 5)
    override var mouseLocationOutsideOfEventStream: NSPoint { point }
}
private final class TestApp: NSApplication {
    // Isolate the hosting view from unrelated physical pointer movement.
    override func sendEvent(_ event: NSEvent) {
        if [.mouseEntered, .mouseExited, .mouseMoved].contains(event.type) { return }
        super.sendEvent(event)
    }
    override var isActive: Bool { true }
    override var keyWindow: NSWindow? { windows.first { $0 is TestWindow } }
}
private extension BernMacProgressiveTooltipController {
    func prepare() { panel.alphaValue = 0 }
    func verify(_ expected: String?, expanded expectedExpansion: Bool? = nil) {
        if let expectedExpansion { precondition(expanded == expectedExpansion) }
        precondition(owner?.tooltipTitle == expected, "got \(owner?.tooltipTitle ?? "-") for \(expected ?? "-")")
        precondition(panel.isVisible == (expected != nil))
        precondition(!panel.isKeyWindow && panel.ignoresMouseEvents)
    }
}
@MainActor private final class TestLabels: ObservableObject {
    @Published var first = "A"
    @Published var secondDetail = ""
}
private struct TestRow: View {
    @ObservedObject var labels: TestLabels
    var body: some View {
        HStack(spacing: 4) {
            ForEach(["A", "B"], id: \.self) { title in
                Color.blue.frame(width: 40, height: 32)
                    .modifier(BernMacProgressiveTooltip(
                        title: title == "A" ? labels.first : title, keys: "",
                        detail: title == "A" ? "More" : labels.secondDetail,
                        placement: nil, detailDelayMs: 200
                    ))
            }
        }
    }
}
@main struct HoverTest {
    @MainActor static func main() {
        let app = TestApp.shared as! TestApp
        app.setActivationPolicy(.prohibited)
        // Both panels are transparent, nonactivating and ignore physical input.
        let window = TestWindow(contentRect: NSRect(x: 0, y: 0, width: 500, height: 100),
                                styleMask: [.nonactivatingPanel, .borderless], backing: .buffered, defer: false)
        window.alphaValue = 0
        window.ignoresMouseEvents = true
        window.acceptsMouseMovedEvents = true
        window.isFloatingPanel = true
        let labels = TestLabels()
        let row = TestRow(labels: labels)
        let host = NSHostingView(rootView: row.clipped().offset(x: 150).frame(width: 500, height: 100))
        window.contentView = host
        window.orderBack(nil)
        let controller = BernMacProgressiveTooltipController.shared
        controller.prepare()
        Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(200))

            for (x, title): (CGFloat, String?) in [(5, nil), (378, "A"), (422, "B"), (378, "A"), (5, nil)] {
                window.point = NSPoint(x: x, y: 50)
                let event = NSEvent.mouseEvent(with: .mouseMoved, location: window.point, modifierFlags: [],
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                    context: nil, eventNumber: 0, clickCount: 0, pressure: 0)!
                // Background windows don't reliably forward moves. Deliver to
                // the root hosting view and let SwiftUI hit-test its contents.
                if title == "B" { window.active = false }
                host.mouseMoved(with: event)
                try? await Task.sleep(for: .milliseconds(100))
                if title == "B" {
                    controller.verify(nil)
                    window.simulateActivation()
                }
                controller.verify(title)
                if title == "A" {
                    // The pointer stays put as the label disappears and returns.
                    labels.first = ""
                    try? await Task.sleep(for: .milliseconds(100))
                    controller.verify(nil)
                    labels.first = "A"
                    try? await Task.sleep(for: .milliseconds(100))
                    controller.verify("A")
                } else if title == "B" {
                    controller.verify("B", expanded: false)
                    labels.secondDetail = "More"
                    try? await Task.sleep(for: .milliseconds(400))
                    controller.verify("B", expanded: true)
                    labels.secondDetail = ""
                    try? await Task.sleep(for: .milliseconds(100))
                    controller.verify("B", expanded: false)
                    controller.hide(for: nil)
                    window.simulateActivation()
                    controller.verify(nil)
                }
            }
            exit(0)
        }
        app.run()
    }
}
"#,
    );
    let dir = std::env::temp_dir().join(format!("bern-tooltip-hover-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("hover.swift");
    let binary = dir.join("hover");
    std::fs::write(&file, source).unwrap();
    let compiled = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-target",
        ])
        .arg(format!(
            "{}-apple-macos{MINIMUM_MACOS}",
            if cfg!(target_arch = "aarch64") {
                "arm64"
            } else {
                "x86_64"
            }
        ))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&workspace()))
        .arg(&file)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let run = Command::new(binary).output().unwrap();
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn tooltip_progressive_detail_generates_and_compiles() {
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-tooltip-detail-{}",
        std::process::id()
    ));
    let output = std::env::temp_dir().join(format!(
        "bern-swiftui-tooltip-detail-out-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);

    let protocol = r#"
#[bern::protocol(namespace = "tooltip_detail", version = 1)]
pub mod tooltip_detail {
    #[state]
    pub struct State {
        pub active: bool,
    }
    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use tooltip_detail_protocol::tooltip_detail;

#[component]
pub fn app(app: tooltip_detail::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tooltip Detail" }, initial: open) {
                Column(gap: 8) {
                    Tooltip(content: tr! { "en" => "Plain tip" }, keys: "cmd+p") {
                        IconButton(id: plain_btn, icon: "paintbrush", label: tr! { "en" => "Plain" }) => app.toggle()
                    }
                    Tooltip(
                        content: tr! { "en" => "Brush" },
                        keys: "b",
                        placement: below,
                        detail: tr! { "en" => "Paint smooth strokes along the pointer path." },
                        detail_delay: 400,
                    ) {
                        IconButton(id: detail_btn, icon: "pencil", label: tr! { "en" => "Brush" }) => app.toggle()
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("tooltip-detail-protocol", protocol),
        ("tooltip-detail-ui", ui),
        ("tooltip-detail-core", ""),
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
        "[app]\nid = \"tooltip_detail\"\nbundle_id = \"dev.bern.tooltipdetail\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Tooltip Detail\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"tooltip-detail-protocol\"\nsource = \"tooltip-detail-protocol/src/lib.rs\"\n[engine]\npackage = \"tooltip-detail-core\"\ntype = \"tooltip_detail_core::Engine\"\n[ui]\npackage = \"tooltip-detail-ui\"\nsources = [\"tooltip-detail-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\nprogressive_tooltips = true\n[targets.other]\nplatform = \"macos\"\n",
    )
    .unwrap();

    let (config, settings) =
        bern_compiler::config::load_build(&dir.join("Bern.toml"), &[]).unwrap();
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
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");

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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let uses_progressive_panel = |files: &[bern_target_api::GeneratedFile]| {
        let plist = files
            .iter()
            .find(|f| f.path.ends_with("Info.plist"))
            .unwrap();
        std::str::from_utf8(&plist.contents)
            .unwrap()
            .contains("<key>BernProgressiveTooltips</key>")
    };
    assert!(!uses_progressive_panel(&files));
    let opted_in = settings.request(&context);
    assert!(opted_in.progressive_tooltips);
    let mut other = context.clone();
    other.target = config.targets[1].clone();
    assert!(!settings.request(&other).progressive_tooltips);
    assert!(uses_progressive_panel(
        &SwiftUiMacos
            .generate_with(&compiled.app, &opted_in)
            .unwrap()
    ));
    let options = bern_target_api::eject::EjectOptions {
        engine: bern_target_api::eject::EjectEngine::Source,
        with_cli: false,
        release: false,
        staging_dir: output.join("stage"),
    };
    let ejected = SwiftUiMacos
        .eject_with(&compiled.app, &opted_in, &options)
        .unwrap();
    assert!(uses_progressive_panel(&ejected.files));
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }

    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    let style_swift = std::fs::read_to_string(sources.join("BernStyle.swift")).unwrap();

    assert!(
        generated.contains("keys: \"cmd+p\")"),
        "plain tooltip without detail should keep its signature:\n{generated}"
    );
    assert!(
        generated.contains("placement: \"below\", detail: ")
            && generated.contains("detailDelay: 400"),
        "progressive tooltip should emit placement, detail, and detailDelay:\n{generated}"
    );
    for expected in [
        ".onHover { hovered = $0 }",
        "nsView.setHovered(hovered)",
        "if bernMacProgressiveTooltips",
        "if !trimmedDetail.isEmpty || bernMacProgressiveTooltips",
        "private final class BernMacProgressiveTooltipPanel: NSPanel",
        "override var canBecomeKey: Bool { false }",
        "panel.ignoresMouseEvents = true",
        "effect.material = .toolTip",
        "private let hostingController: NSHostingController<BernMacProgressiveTooltipContent>",
        "hostingController.sizingOptions = []",
        ".lineLimit(nil)",
        ".fixedSize(horizontal: false, vertical: true)",
        "hostingController.sizeThatFits(",
        "hostingController.view.layoutSubtreeIfNeeded()",
        "private final class BernMacProgressiveTooltipView: NSView",
        "NSEvent.addLocalMonitorForEvents",
        "panel.orderFront(nil)",
        "guard tooltipText != text else { return }",
        "private enum BernThemePaletteCache",
        "private static var lastRuntimePaletteJson: String?",
        "if lastRuntimePaletteJson == text {",
        "let colors = BernThemePaletteCache.parse(palette)",
        "if BernThemeState.shared.palette != colors {",
        "if BernThemeState.shared.accent != chosen {",
    ] {
        assert!(
            style_swift.contains(expected),
            "BernStyle.swift lacks `{expected}`"
        );
    }
    let tooltip_section = style_swift
        .split("private struct BernMacProgressiveTooltipContent")
        .nth(1)
        .and_then(|rest| {
            rest.split("private struct BernMacProgressiveTooltipOverlay")
                .next()
        })
        .expect("BernMacProgressiveTooltipContent section missing");
    assert!(
        !tooltip_section.contains(".fixedSize()"),
        "progressive tooltip view must not apply outer .fixedSize() that collapses multiline height"
    );
    assert!(
        !tooltip_section.contains("fittingSize"),
        "progressive tooltip controller must measure with sizeThatFits(in:) instead of unconstrained fittingSize"
    );
    let progressive_view_section = style_swift
        .split("private final class BernMacProgressiveTooltipView: NSView")
        .nth(1)
        .and_then(|rest| rest.split("#endif").next())
        .expect("BernMacProgressiveTooltipView section missing");
    for expected in [
        "guard hovered != value else { return }",
        "if window.isKeyWindow",
        "BernMacProgressiveTooltipController.shared.show(for: self)",
        "guard tooltipTitle != title",
        "|| tooltipKeys != keys",
        "|| tooltipDetail != detail",
        "|| tooltipPlacement != placement",
        "|| self.detailDelayMs != detailDelayMs",
        "BernMacProgressiveTooltipController.updateIfActive(for: self)",
    ] {
        assert!(
            progressive_view_section.contains(expected),
            "BernMacProgressiveTooltipView lacks `{expected}`"
        );
    }
    assert!(
        !progressive_view_section.contains("NSTrackingArea"),
        "hover must follow the SwiftUI control, including outside offset ancestor bounds"
    );

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources));
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated progressive tooltip code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn split_pane_uses_global_drag_clamped_start_and_paired_cursor() {
    let style_swift = include_str!("../templates/BernStyle.swift");
    let split_section = style_swift
        .split("struct BernSplitPane<First: View, Second: View>: View")
        .nth(1)
        .and_then(|rest| rest.split("struct BernReorderable<").next())
        .expect("BernSplitPane section missing");
    for expected in [
        "DragGesture(minimumDistance: 0, coordinateSpace: .global)",
        "dragStartRatio = Double(effectiveRatio(total: total))",
        "private var cursorPushed: Bool = false",
        ".onDisappear {",
        "setResizeCursor(false)",
    ] {
        assert!(
            split_section.contains(expected),
            "BernSplitPane missing `{expected}`"
        );
    }
    assert!(
        !split_section.contains("DragGesture(minimumDistance: 0)"),
        "BernSplitPane must not use local-coordinate DragGesture on a moving handle"
    );
}

#[test]
fn text_align_and_container_max_width_generate_and_typecheck() {
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-align-maxwidth-{}",
        std::process::id()
    ));
    let output = std::env::temp_dir().join(format!(
        "bern-swiftui-align-maxwidth-out-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);

    let protocol = r#"
#[bern::protocol(namespace = "layout_align", version = 1)]
pub mod layout_align {
    use bern::prelude::*;

    #[state]
    pub struct State {
        #[content]
        pub text: String,
        pub annotations: String,
        pub lit: f64,
        #[content]
        pub path: String,
        pub clock: f64,
        pub since: f64,
        pub cap: f64,
    }

    #[commands]
    pub trait Commands {
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use layout_align_protocol::layout_align;

#[component]
pub fn app(app: layout_align::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Layout" }, initial: open) {
                Column(max_width: 600, align: center) {
                    Text(content: tr! { "en" => "Default" })
                    Text(content: tr! { "en" => "Leading" }, align: leading)
                    Text(content: tr! { "en" => "Centered" }, align: center)
                    Text(content: tr! { "en" => "Trailing" }, align: trailing)
                    Text(content: app.text, markdown: true, align: center)
                    Text(content: app.text, lit: app.lit, lit_path: app.path, lit_clock: app.clock, lit_since: app.since, align: center)
                    Text(content: app.text, mark: accent, align: trailing)
                    Text(content: app.text, ruby: app.annotations, align: center)
                    Column(max_width: 0) {
                        Text(content: tr! { "en" => "Unbounded" })
                    }
                    Column(max_width: app.cap, align: trailing) {
                        Text(content: tr! { "en" => "Dynamic cap" })
                    }
                    Row(max_width: 320, align: top) {
                        Text(content: tr! { "en" => "Capped row" })
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("layout-align-protocol", protocol),
        ("layout-align-ui", ui),
        ("layout-align-core", ""),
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
        "[app]\nid = \"layout_align\"\nbundle_id = \"dev.bern.layoutalign\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Layout\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"layout-align-protocol\"\nsource = \"layout-align-protocol/src/lib.rs\"\n[engine]\npackage = \"layout-align-core\"\ntype = \"layout_align_core::Engine\"\n[ui]\npackage = \"layout-align-ui\"\nsources = [\"layout-align-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();

    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let target = config.targets[0].clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");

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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        ".multilineTextAlignment(.leading)",
        ".multilineTextAlignment(.center)",
        ".multilineTextAlignment(.trailing)",
        ", align: .center) {",
        ".bernMaxWidth(600.0)",
        ".frame(maxWidth: .infinity, alignment: .center)",
        ".bernMaxWidth(Double(bernEngine.cap))",
        ".bernMaxWidth(320.0)",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    assert!(
        !generated.contains("maxWidth: 0.0"),
        "non-positive constant max_width must remain unbounded:\n{generated}"
    );
    // Count: 7 Text elements specify `align`, while Default / Unbounded / Dynamic cap / Capped row do not.
    assert_eq!(
        generated.matches(".multilineTextAlignment(").count(),
        7,
        "only Texts with explicit align should emit multilineTextAlignment:\n{generated}"
    );

    #[cfg(target_os = "macos")]
    {
        let mut cmd = Command::new("xcrun");
        cmd.args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg("-target")
        .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
        .arg("-module-cache-path")
        .arg(cache::module_cache(&root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"))
        .arg(sources.join("BernRuntime.swift"))
        .arg(sources.join("BernMedia.swift"))
        .arg(sources.join("BernStyle.swift"))
        .arg(sources.join("BernAppKit.swift"))
        .args(support::generated_swift_files(&sources));
        let result = cmd.output().unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated align/max_width code:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn scroll_view_scroll_to_key_generates_for_apple_targets_and_ios16() {
    use bern_backend_swiftui::{SwiftUiTvos, SwiftUiWatchos};

    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-scroll-to-{}", std::process::id()));
    let output =
        std::env::temp_dir().join(format!("bern-swiftui-scroll-to-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);

    let protocol = r#"
#[bern::protocol(namespace = "scroll_jump", version = 1)]
pub mod scroll_jump {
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
        pub active_id: i64,
    }

    #[commands]
    pub trait Commands {
        fn open(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use scroll_jump_protocol::scroll_jump;

#[bern::session]
pub struct Draft {
    pub restore_id: String,
    pub jump_key: i64,
    pub selected: i64,
}

#[component]
pub fn app(app: scroll_jump::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Jump" }, initial: open) {
                Column(gap: 8) {
                    IconButton(id: locate, icon: "scope", label: tr! { "en" => "Locate" }) => draft.jump_key.set(1)
                    ScrollView(
                        restore_key: draft.restore_id,
                        scroll_to: app.active_id,
                        scroll_key: draft.jump_key,
                        anchor: 0.35,
                        arrival: nudge,
                    ) {
                        Column(gap: 4) {
                            ForEach(items: app.rows, key: id) |row| {
                                Button(id: open_row, label: row.title) => app.open(row.id)
                            }
                        }
                    }
                    ScrollView(
                        axis: horizontal,
                        position: draft.selected,
                        scroll_to: app.active_id,
                        scroll_key: draft.jump_key,
                        arrival: nudge,
                    ) {
                        Row(gap: 8) {
                            ForEach(items: app.rows, key: id) |row| {
                                Button(id: open_horiz, label: row.title) => app.open(row.id)
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("scroll-jump-protocol", protocol),
        ("scroll-jump-ui", ui),
        ("scroll-jump-core", ""),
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
id = "scroll_jump"
bundle_id = "dev.bern.scrolljump"
version = "0.1.0"
name = { "en" = "Jump" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "scroll-jump-protocol"
source = "scroll-jump-protocol/src/lib.rs"

[engine]
package = "scroll-jump-core"
type = "scroll_jump_core::Engine"

[ui]
package = "scroll-jump-ui"
sources = ["scroll-jump-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
frontends = ["swiftui", "swiftui-16"]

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

    for (platform, backend) in [
        ("macos", &SwiftUiMacos as &dyn Target),
        ("ios", &SwiftUiIos as &dyn Target),
        ("tvos", &SwiftUiTvos as &dyn Target),
        ("watchos", &SwiftUiWatchos as &dyn Target),
    ] {
        let target = config
            .targets
            .iter()
            .find(|t| t.name == platform)
            .unwrap()
            .clone();
        let problems = backend.check(&compiled.app, &target);
        assert!(problems.is_empty(), "{platform}: {problems:?}");

        let platform_out = output.join(platform);
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: platform_out.clone(),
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
        let files = backend.generate(&compiled.app, &context).unwrap();
        for file in &files {
            let path = platform_out.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &file.contents).unwrap();
        }

        let source_dirs: Vec<PathBuf> = if platform == "ios" {
            vec![platform_out.join("Sources"), platform_out.join("Sources17")]
        } else {
            vec![platform_out.join("Sources")]
        };
        for path in source_dirs {
            let generated = support::read_generated_swift(&path);
            assert!(
                generated.contains(
                    ".bernScrollRestore(session_Draft.restoreId, axis: .vertical, hasPosition: false)"
                ),
                "{platform} ({}):\n{generated}",
                path.display()
            );
            assert!(
                generated.contains(
                    ".bernScrollTo(bernEngine.activeId, key: session_Draft.jumpKey, anchor: UnitPoint(x: 0.5, y: 0.35), motion: BernMotion(period: 0.45, damping: 1.0), arrival: BernMotion(period: 0.42, damping: 0.42), hasItems: false)"
                ),
                "{platform} ({}):\n{generated}",
                path.display()
            );
            assert!(
                generated.contains(
                    ".bernScrollTo(bernEngine.activeId, key: session_Draft.jumpKey, anchor: UnitPoint(x: 0.5, y: 0.5), motion: BernMotion(period: 0.45, damping: 1.0), arrival: BernMotion(period: 0.42, damping: 0.42), hasItems: true)"
                ),
                "{platform} ({}):\n{generated}",
                path.display()
            );
            assert_eq!(
                generated.matches(".bernScrollItem(row.id)").count(),
                2,
                "{platform} ({}): both scroll_to ScrollViews must attach .bernScrollItem:\n{generated}",
                path.display()
            );
        }
    }

    // Verify iOS 16 rewrite of `BernScrollTo` and `BernScrollItems`.
    let ios16_style = std::fs::read_to_string(output.join("ios/Sources/BernStyle.swift")).unwrap();
    for expected in [
        "final class BernScrollItems: ObservableObject {",
        "@StateObject private var ownItems = BernScrollItems()",
        ".bernOnChange(of: key) { _, next in",
        ".coordinateSpace(name: bernScrollSpace)",
        "proxy.scrollTo(wanted, anchor: targetAnchor)",
    ] {
        assert!(
            ios16_style.contains(expected),
            "iOS 16 BernStyle.swift lacks `{expected}`"
        );
    }
    for forbidden in [
        "@ObservationIgnored",
        "@Published private var scrollToTarget",
        "@Published private var scrollToEpoch",
        "@Published private var scrollToReady",
    ] {
        assert!(
            !ios16_style.contains(forbidden),
            "iOS 16 BernStyle.swift must not contain `{forbidden}`"
        );
    }

    support::check_ios(&root, &output.join("ios"));

    #[cfg(target_os = "macos")]
    {
        let sources = output.join("macos/Sources");
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated scroll_to Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn split_detail_under_bars_preserves_sidebar_toggle() {
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-detail-under-bars-{}",
        std::process::id()
    ));
    let output = dir.join("out");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("proto/src")).unwrap();
    std::fs::create_dir_all(dir.join("ui/src")).unwrap();
    std::fs::create_dir_all(dir.join("detail-core/src")).unwrap();
    std::fs::write(
        dir.join("proto/Cargo.toml"),
        "[package]\nname = \"detail-proto\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("ui/Cargo.toml"),
        "[package]\nname = \"detail-ui\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("detail-core/Cargo.toml"),
        "[package]\nname = \"detail-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("detail-core/src/lib.rs"), "").unwrap();
    std::fs::write(
        dir.join("proto/src/lib.rs"),
        r#"
#[bern::protocol(namespace = "detail_proto", version = 1)]
pub mod detail_proto {
    #[state]
    pub struct State {
        pub count: i64,
    }
    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), bern::CommandError>;
    }
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("ui/src/lib.rs"),
        r#"
use bern::prelude::*;

#[bern::value]
pub enum Page {
    Home,
}

#[bern::session]
pub struct Draft {
    #[initial(Page::Home)]
    pub page: Page,
}

#[component]
pub fn detail_page(app: detail_proto::Client) -> impl View {
    ui! {
        Stack(align: top, under_bars: true) {
            Button(id: bump, label: tr! { "en" => "Bump" }) => app.bump()
        }
    }
}

#[component]
pub fn root(app: detail_proto::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Split" }, initial: open) {
                SplitView {
                    Sidebar(id: nav, selection: draft.page) {
                        SidebarItem(value: Page::Home, label: tr! { "en" => "Home" })
                    }
                    Detail(titled: false) {
                        detail_page(app: app)
                    }
                }
            }
        }
    }
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"detailunder\"\nbundle_id = \"dev.bern.detailunder\"\nversion = \"0.1.0\"\nname = { \"en\" = \"DetailUnder\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"detail-proto\"\nsource = \"proto/src/lib.rs\"\n[engine]\npackage = \"detail-core\"\ntype = \"detail_core::Engine\"\n[ui]\npackage = \"detail-ui\"\nsources = [\"ui/src/lib.rs\"]\nroot = \"root\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let root = workspace();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let generated = support::collect_generated_swift(&files, "Sources");
    let style = std::str::from_utf8(
        &files
            .iter()
            .find(|f| f.path == Path::new("Sources/BernStyle.swift"))
            .expect("BernStyle.swift")
            .contents,
    )
    .unwrap();
    assert!(
        generated.contains(".environment(\\.bernInSplitDetail, true)"),
        "SplitView Detail must mark bernInSplitDetail in environment"
    );
    assert!(
        style.contains("preference(key: BernCoversWindow.self, value: !inSplitDetail)"),
        "bernSidebarToggleHidden must keep the sidebar toggle when inside SplitView Detail"
    );

    #[cfg(target_os = "macos")]
    {
        for file in &files {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &file.contents).unwrap();
        }
        let sources = output.join("Sources");
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated detail under_bars Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_streaming_emits_bern_stream_text_and_typechecks_swift6() {
    let dir = std::env::temp_dir().join(format!("bern-text-streaming-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let output = dir.join("out");
    std::fs::create_dir_all(dir.join("stream-proto/src")).unwrap();
    std::fs::create_dir_all(dir.join("stream-core/src")).unwrap();
    std::fs::create_dir_all(dir.join("stream-ui/src")).unwrap();
    std::fs::write(
        dir.join("stream-proto/Cargo.toml"),
        "[package]\nname = \"stream-proto\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("stream-core/Cargo.toml"),
        "[package]\nname = \"stream-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("stream-ui/Cargo.toml"),
        "[package]\nname = \"stream-ui\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("stream-proto/src/lib.rs"),
        r#"use bern::prelude::*;
#[bern::protocol(namespace = "sample", version = 1)]
pub mod sample {
    #[state]
    pub struct State {
        pub active: bool,
        #[content]
        pub reply: String,
    }
    #[commands]
    pub trait Commands {}
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("stream-ui/src/lib.rs"),
        r#"use bern::prelude::*;
use stream_proto::sample;
#[component]
pub fn root(app: sample::Client) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stream" }, initial: open) {
                Column(gap: 8) {
                    Text(content: app.reply, markdown: true, streaming: app.active, selectable: true)
                    Text(content: tr! { "en" => "Plain" })
                }
            }
        }
    }
}
"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"streamdemo\"\nbundle_id = \"dev.bern.streamdemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"StreamDemo\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stream-proto\"\nsource = \"stream-proto/src/lib.rs\"\n[engine]\npackage = \"stream-core\"\ntype = \"stream_core::Engine\"\n[ui]\npackage = \"stream-ui\"\nsources = [\"stream-ui/src/lib.rs\"]\nroot = \"root\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let root = workspace();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    let generated = support::collect_generated_swift(&files, "Sources");
    assert!(
        generated.contains("BernStreamText(content:"),
        "Text(streaming:) must emit BernStreamText:\n{generated}"
    );
    assert!(
        generated.contains("SwiftUI.Text(verbatim:"),
        "plain Text without streaming must keep SwiftUI.Text unchanged:\n{generated}"
    );

    #[cfg(target_os = "macos")]
    {
        for file in &files {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &file.contents).unwrap();
        }
        let sources = output.join("Sources");
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated streaming Text Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_lines_zero_is_unlimited_while_positive_lines_keep_limit() {
    let (_, mut compiled) = showcase();
    let component = compiled
        .app
        .components
        .iter_mut()
        .find(|c| matches!(&c.body, bern_ir::Node::Element(e) if e.kind == "Form"))
        .expect("showcase has a Form component");
    let bern_ir::Node::Element(form) = &mut component.body else {
        unreachable!()
    };
    let loc = SourceLocation {
        file: "test.rs".into(),
        line: 1,
        column: 1,
    };
    let make_text = |id: &str, text: &str, lines: Option<f64>, ruby: bool| {
        let mut props = std::collections::BTreeMap::new();
        props.insert(
            "content".into(),
            bern_ir::Prop::Text {
                text: bern_ir::Text::Dynamic {
                    expr: bern_ir::Expr {
                        ty: bern_protocol::Type::Text,
                        kind: bern_ir::ExprKind::Literal {
                            value: bern_protocol::Value::Text(text.into()),
                        },
                    },
                },
            },
        );
        if let Some(value) = lines {
            props.insert("lines".into(), bern_ir::Prop::Number { value });
        }
        if ruby {
            props.insert(
                "ruby".into(),
                bern_ir::Prop::Expr {
                    expr: bern_ir::Expr {
                        ty: bern_protocol::Type::Text,
                        kind: bern_ir::ExprKind::Literal {
                            value: bern_protocol::Value::Text("[]".into()),
                        },
                    },
                },
            );
        }
        bern_ir::Node::Element(bern_ir::Element {
            kind: "Text".into(),
            id: Some(id.into()),
            path: id.into(),
            props,
            template: None,
            children: Vec::new(),
            action: None,
            source: loc.clone(),
            skeleton: None,
        })
    };
    form.children.clear();
    form.children
        .push(make_text("text_zero", "UnlimitedZero", Some(0.0), false));
    form.children
        .push(make_text("text_neg", "UnlimitedNeg", Some(-2.0), false));
    form.children
        .push(make_text("text_two", "ClampedTwo", Some(2.0), false));
    form.children
        .push(make_text("ruby_zero", "RubyZero", Some(0.0), true));

    let swift =
        bern_backend_swiftui::Generator::new(&compiled.app, bern_backend_swiftui::Platform::Macos)
            .generate(0);
    let zero_slice = swift
        .split("\"UnlimitedZero\"")
        .nth(1)
        .and_then(|s| s.split("\"UnlimitedNeg\"").next())
        .expect("UnlimitedZero block");
    assert!(
        !zero_slice.contains(".lineLimit("),
        "lines: 0 must not emit .lineLimit:\n{zero_slice}"
    );
    let neg_slice = swift
        .split("\"UnlimitedNeg\"")
        .nth(1)
        .and_then(|s| s.split("\"ClampedTwo\"").next())
        .expect("UnlimitedNeg block");
    assert!(
        !neg_slice.contains(".lineLimit("),
        "negative lines must not emit .lineLimit:\n{neg_slice}"
    );
    let two_slice = swift
        .split("\"ClampedTwo\"")
        .nth(1)
        .and_then(|s| s.split("\"RubyZero\"").next())
        .expect("ClampedTwo block");
    assert!(
        two_slice.contains(".lineLimit(2)"),
        "positive lines must keep .lineLimit(2):\n{two_slice}"
    );
    let ruby_slice = swift.split("\"RubyZero\"").nth(1).expect("RubyZero block");
    assert!(
        ruby_slice.contains("lines: nil"),
        "BernRubyText with lines: 0 must pass lines: nil:\n{ruby_slice}"
    );
}

#[test]
fn marquee_overflow_mode_generates_and_typechecks() {
    let protocol = r#"
#[bern::protocol(namespace = "banner", version = 1)]
pub mod banner {
    use bern::prelude::*;

    #[state]
    pub struct State {
        #[content]
        pub title: String,
        #[content]
        pub track_key: String,
        pub paused: bool,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use banner_protocol::banner;

#[component]
pub fn main_view(app: banner::Client) -> impl View {
    ui! {
        Column(gap: 8) {
            Marquee(duration: 8) {
                Text(content: tr! { "en" => "Ticker line" })
            }
            Marquee(duration: 10, paused: app.paused, mode: overflow, align: center, reset_key: app.track_key) {
                Text(content: app.title)
            }
        }
    }
}

#[component]
pub fn app(app: banner::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Banner" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-marquee-overflow-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("banner-protocol", protocol),
        ("banner-ui", ui),
        ("banner-core", ""),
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
        "[app]\nid = \"banner\"\nbundle_id = \"dev.bern.banner\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Banner\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"banner-protocol\"\nsource = \"banner-protocol/src/lib.rs\"\n[engine]\npackage = \"banner-core\"\ntype = \"banner_core::Engine\"\n[ui]\npackage = \"banner-ui\"\nsources = [\"banner-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = dir.join("out");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        "BernMarquee(duration: 8.0, phase: 0.0, paused: false, opacity: 1.0) {",
        ", mode: .overflow, align: .center, resetKey: String(describing: ",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated Marquee overflow Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn label_custom_svg_icon_follows_style_and_font_size() {
    let protocol = r#"
#[bern::protocol(namespace = "badges", version = 1)]
pub mod badges {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub active: bool,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use badges_protocol::badges;

style! {
    text {
        subheadline: font(size: 8.5, weight: semibold),
    }
}

#[component]
pub fn main_view(app: badges::Client) -> impl View {
    ui! {
        Column {
            Label(title: tr! { "en" => "Default" }, icon: "icons/badge.svg")
            Label(title: tr! { "en" => "Mini" }, icon: "icons/badge.svg", style: subheadline)
            Label(title: tr! { "en" => "Caption" }, icon: "icons/badge.svg", style: caption)
            Label(title: tr! { "en" => "Large" }, icon: "icons/badge.svg", font_size: 24)
        }
    }
}

#[component]
pub fn app(app: badges::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Badges" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><circle cx="12" cy="12" r="10" fill="currentColor"/></svg>"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-label-custom-icon-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("badges-protocol", protocol),
        ("badges-ui", ui),
        ("badges-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/badge.svg"), svg).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"badges\"\nbundle_id = \"dev.bern.badges\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Badges\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"badges-protocol\"\nsource = \"badges-protocol/src/lib.rs\"\n[engine]\npackage = \"badges-core\"\ntype = \"badges_core::Engine\"\n[ui]\npackage = \"badges-ui\"\nsources = [\"badges-ui/src/lib.rs\"]\nroot = \"app\"\n[resources]\npaths = [\"icons/badge.svg\"]\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = dir.join("out");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        "BernIconLabel(title: BernText.string(\"main_view.0.0.title\"), icon: \"icons/badge.svg\")",
        "BernIconLabel(title: BernText.string(\"main_view.0.1.title\"), icon: \"icons/badge.svg\", iconFontSize: 8.5)",
        "BernIconLabel(title: BernText.string(\"main_view.0.2.title\"), icon: \"icons/badge.svg\", iconStyle: \"caption\")",
        "BernIconLabel(title: BernText.string(\"main_view.0.3.title\"), icon: \"icons/badge.svg\", iconFontSize: 24.0)",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated custom SVG label Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_dynamic_items_generate_and_typecheck() {
    let protocol = r#"
#[bern::protocol(namespace = "dynmenu", version = 1)]
pub mod dynmenu {
    use bern::prelude::*;

    #[value]
    pub struct Track {
        pub id: String,
        #[content]
        pub title: String,
        pub selected: bool,
        pub available: bool,
    }

    #[value]
    pub enum Mode {
        Auto,
        Custom {
            #[content]
            title: String,
        },
        Empty,
    }

    #[state]
    pub struct State {
        pub show_extra: bool,
        pub current: Option<Track>,
        pub mode: Mode,
        pub tracks: Vec<Track>,
    }

    #[commands]
    pub trait Commands {
        fn reset(&mut self) -> Result<(), CommandError>;
        fn clear(&mut self) -> Result<(), CommandError>;
        fn select(&mut self, id: String) -> Result<(), CommandError>;
        fn pick_mode(&mut self, name: String) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use dynmenu_protocol::dynmenu::{self, Mode};

#[bern::session]
pub struct Draft {
    pub export_path: MediaSource,
}

#[component]
pub fn main_view(app: dynmenu::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(gap: 8) {
            Menu(id: plain, label: tr! { "en" => "Plain" }) {
                MenuItem(id: static_reset, label: tr! { "en" => "Reset" }) => app.reset()
            }
            Menu(id: tracks_menu, label: tr! { "en" => "Tracks" }, hide_disabled: true) {
                MenuItem(id: reset, label: tr! { "en" => "Reset" }, shortcut: "cmd+r") => app.reset()
                if app.show_extra {
                    Divider
                    MenuItem(
                        id: clear,
                        label: tr! { "en" => "Clear" },
                        icon: "trash",
                        role: destructive,
                        save: draft.export_path
                    ) => app.clear()
                } else {
                    Divider
                }
                if let Some(current) = app.current {
                    MenuItem(
                        id: current_item,
                        label: current.title,
                        checked: current.selected,
                        enabled: current.available
                    ) => app.select(current.id)
                }
                match app.mode {
                    Mode::Auto => {
                        MenuItem(id: auto_item, label: tr! { "en" => "Auto" }) => app.reset()
                    }
                    Mode::Custom { title } => {
                        MenuItem(id: custom_item, label: title) => app.pick_mode(title)
                    }
                    Mode::Empty => {}
                }
                ForEach(items: app.tracks, key: id) |track| {
                    MenuItem(
                        id: track_item,
                        label: track.title,
                        checked: track.selected,
                        enabled: track.available
                    ) => app.select(track.id)
                }
            }
        }
    }
}

#[component]
pub fn app(app: dynmenu::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Dynamic Menu" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir =
        std::env::temp_dir().join(format!("bern-swiftui-dynamic-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("dynmenu-protocol", protocol),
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
        "[app]\nid = \"dynmenu\"\nbundle_id = \"dev.bern.dynmenu\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Dynamic Menu\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"dynmenu-protocol\"\nsource = \"dynmenu-protocol/src/lib.rs\"\n[engine]\npackage = \"dynmenu-core\"\ntype = \"dynmenu_core::Engine\"\n[ui]\npackage = \"dynmenu-ui\"\nsources = [\"dynmenu-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    let problems = SwiftUiMacos.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let output = dir.join("out");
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
    let files = SwiftUiMacos.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let sources = output.join("Sources");
    let generated = support::read_generated_swift(&sources);
    for expected in [
        // Pure static menu keeps direct `.bernControl(...)` chaining.
        ".bernControl(\"main_view.plain\", role: \"menu\"",
        ".bernControl(\"main_view.static_reset\", role: \"button\"",
        // Dynamic menu body emits native SwiftUI control flow and ForEach.
        "if bernEngine.showExtra {",
        "SwiftUI.Divider()",
        "SwiftUI.Button(role: .destructive, action: {",
        "BernFiles.save(",
        "if let current = bernEngine.current {",
        "switch bernEngine.mode {",
        "case .auto:",
        "case .custom(let title):",
        "case .empty:",
        "SwiftUI.ForEach(bernEngine.tracks, id: \\.id) { track in",
        "if track.available {",
        ".bernKeyboardShortcut(",
        // Dynamic control registration uses non-interactive background anchors with item keys.
        ".background {",
        "SwiftUI.ZStack {",
        "SwiftUI.Color.clear.bernControl(\"main_view.clear\"",
        "SwiftUI.Color.clear.bernControl(\"main_view.current_item\"",
        "SwiftUI.Color.clear.bernControl(\"main_view.custom_item\"",
        "SwiftUI.Color.clear.bernControl(\"main_view.track_item\"",
        ".bernItemKey(track.id)",
        ".allowsHitTesting(false)",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    #[cfg(target_os = "macos")]
    {
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
            ])
            .arg("-target")
            .arg(format!("arm64-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&root))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "swiftc rejected generated dynamic menu Swift:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_input_and_search_auto_focus_generate_for_macos_and_ios() {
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
    pub toolbar_query: String,
}

#[component]
pub fn main_view(app: autofocus::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(gap: 8) {
            Toolbar {
                Search(id: bar_search, value: draft.toolbar_query, prompt: tr! { "en" => "Bar" }, auto_focus: true)
            }
            Button(id: go, label: tr! { "en" => "Go" }, default_focus: true) => app.submit()
            TextInput(id: focused_note, label: tr! { "en" => "Note" }, value: draft.note, auto_focus: true) => app.submit()
            TextInput(id: plain_note, label: tr! { "en" => "Plain" }, value: draft.note)
            TextInput(id: focused_title, label: tr! { "en" => "Title" }, current: app.title, auto_focus: true) => app.rename(app.title)
            Search(id: focused_search, value: draft.query, prompt: tr! { "en" => "Find" }, auto_focus: true)
            Search(id: plain_search, value: draft.query, prompt: tr! { "en" => "Other" })
        }
    }
}

#[component]
pub fn app(app: autofocus::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Auto Focus" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-auto-focus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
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
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-protocol\"\nsource = \"autofocus-protocol/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n[targets.ios]\nplatform = \"ios\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();

    for (platform_name, is_macos) in [("macos", true), ("ios", false)] {
        let target = config
            .targets
            .iter()
            .find(|t| t.platform == platform_name)
            .unwrap()
            .clone();
        let output = dir.join(format!("out-{platform_name}"));
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: output.clone(),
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
        let files = if is_macos {
            assert!(SwiftUiMacos.check(&compiled.app, &target).is_empty());
            SwiftUiMacos.generate(&compiled.app, &context).unwrap()
        } else {
            assert!(SwiftUiIos.check(&compiled.app, &target).is_empty());
            SwiftUiIos.generate(&compiled.app, &context).unwrap()
        };
        for file in &files {
            let path = output.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, &file.contents).unwrap();
        }
        let sources = output.join("Sources");
        let generated = support::read_generated_swift(&sources);
        assert!(generated.contains(".bernDefaultFocus()"), "{generated}");
        assert!(
            generated.contains("BernHeldText(")
                && generated.contains(", autoFocus: true) { text in"),
            "{generated}"
        );
        assert!(
            generated.contains("BernSearchField(")
                && generated.contains("target: \"main_view.focused_search\", autoFocus: true"),
            "{generated}"
        );
        assert!(
            generated.contains("target: \"main_view.bar_search\", autoFocus: true"),
            "{generated}"
        );
        assert!(
            !generated.contains("target: \"main_view.plain_search\", autoFocus: true"),
            "{generated}"
        );
        if is_macos {
            assert!(
                generated.contains(".modifier(BernComposerFocus(autoFocus: true))"),
                "{generated}"
            );
            assert!(
                generated.contains(".modifier(BernComposerFocus())"),
                "{generated}"
            );
        } else {
            assert!(generated.contains(".bernAutoFocus()"), "{generated}");
            assert!(!generated.contains("BernComposerFocus"), "{generated}");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn escape_shortcut_fires_in_text_input_while_yielding_to_ime_and_overlays() {
    let style = include_str!("../templates/BernStyle.swift");
    let runtime = include_str!("../templates/BernRuntime.swift");

    assert!(
        runtime.contains("@ObservationIgnored var searchPaletteOpen = false"),
        "BernWindowContext must track open search palette state on macOS"
    );
    assert!(
        style.contains("window?.searchPaletteOpen = presented")
            && style.contains("window?.searchPaletteOpen = false"),
        "BernSearchPaletteHost must sync searchPaletteOpen with BernWindowContext"
    );
    assert!(
        style.contains("static func hasMarkedText(in window: NSWindow?) -> Bool")
            && style.contains(
                "(window?.firstResponder as? NSTextInputClient)?.hasMarkedText() ?? false"
            ),
        "BernPlainShortcutMonitor must guard active IME composition via NSTextInputClient.hasMarkedText()"
    );
    assert!(
        style.contains("let mods = flags.intersection([.command, .control, .option, .shift])")
            && style.contains("let isPlainEscape = event.keyCode == 53 && mods.isEmpty")
            && style.contains("if isTextEditing(in: event.window) {")
            && style.contains(
                "guard isPlainEscape, !hasMarkedText(in: event.window) else { return false }"
            ),
        "BernPlainShortcutMonitor must allow only non-composing pure Escape while editing text"
    );
    assert!(
        style.contains("!owner.popoverStack.isEmpty || owner.searchPaletteOpen")
            && style.contains("hasOpenInteractiveChildWindow(in: event.window)"),
        "BernPlainShortcutMonitor must yield Escape to open popovers, search palettes, and popup child windows"
    );
}

#[test]
fn stack_hover_scale_and_shadow_generates_surface_style_and_disabled_order() {
    let protocol = r#"
#[bern::protocol(namespace = "stack_hover", version = 1)]
pub mod stack_hover {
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
use stack_hover_protocol::stack_hover;

style! {
    Stack.card {
        corner: 12,
        hover: scale(1.03, snappy) + shadow(14, y: 6, opacity: 0.18),
        settle: jelly,
    }
}

#[component]
pub fn app(app: stack_hover::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Cards" }, initial: open) {
                Stack(variant: card, enabled: app.active) {
                    Text(content: tr! { "en" => "Card" })
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-swiftui-stack-hover-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("stack-hover-protocol", protocol),
        ("stack-hover-ui", ui),
        ("stack-hover-core", ""),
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
        "[app]\nid = \"stack_hover\"\nbundle_id = \"dev.bern.stackhover\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Stack Hover\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stack-hover-protocol\"\nsource = \"stack-hover-protocol/src/lib.rs\"\n[engine]\npackage = \"stack-hover-core\"\ntype = \"stack_hover_core::Engine\"\n[ui]\npackage = \"stack-hover-ui\"\nsources = [\"stack-hover-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.macos]\nplatform = \"macos\"\n[targets.ios]\nplatform = \"ios\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();

    for (platform_name, is_macos) in [("macos", true), ("ios", false)] {
        let target = config
            .targets
            .iter()
            .find(|t| t.platform == platform_name)
            .unwrap()
            .clone();
        let output = dir.join(format!("out-{platform_name}"));
        let ctx = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: output,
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
        let problems = if is_macos {
            SwiftUiMacos.check(&compiled.app, &target)
        } else {
            SwiftUiIos.check(&compiled.app, &target)
        };
        assert!(
            problems.is_empty(),
            "unexpected check diagnostics on {platform_name}: {problems:?}"
        );
        let files = if is_macos {
            SwiftUiMacos.generate(&compiled.app, &ctx).unwrap()
        } else {
            SwiftUiIos.generate(&compiled.app, &ctx).unwrap()
        };
        let generated = support::collect_generated_swift(&files, "Sources");
        assert!(
            generated.contains("static let stackCard = BernStyle(")
                && generated.contains("corner: 12.0")
                && generated.contains("hover: BernLook(scale: CGSize(width: 1.03, height: 1.03), shadow: BernShadow(radius: 14.0, y: 6.0, opacity: 0.18), motion: BernMotion(")
                && generated.contains("settle: BernMotion("),
            "expected Stack.card hover scale + shadow + settle style on {platform_name}:\n{generated}"
        );
        let surface_idx = generated
            .find(".modifier(BernSurface(style: BernStyles.stackCard))")
            .expect("expected BernSurface modifier on Stack");
        let disabled_idx = generated
            .find(".disabled(!(")
            .expect("expected disabled modifier on Stack");
        assert!(
            surface_idx < disabled_idx,
            "BernSurface must be applied before .disabled so @Environment(\\.isEnabled) observes Stack(enabled: false):\n{generated}"
        );
    }

    let style = include_str!("../templates/BernStyle.swift");
    let surface_start = style
        .find("struct BernSurface: ViewModifier {")
        .expect("BernSurface definition");
    let surface_end = style[surface_start..]
        .find("struct BernButtonToggleStyle")
        .map(|offset| surface_start + offset)
        .unwrap();
    let surface = &style[surface_start..surface_end];
    assert!(
        surface.contains("surface(content, look: look)")
            && surface.contains(".bernTransform(")
            && surface.contains("hasShadow: style.hasShadow")
            && surface.contains("hasTransform: style.hasGeometricTransform")
            && surface.contains("let activeHover = isEnabled && hover")
            && surface.contains(".onChange(of: isEnabled)"),
        "BernSurface must keep shadow outside clipShape and guard hover on isEnabled:\n{surface}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
