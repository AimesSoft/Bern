//! Generate the examples for Android and check the Kotlin, the Gradle
//! project and the glue. Compiling the Kotlin needs Gradle and its
//! downloads; `bern build --target android` does that.

use bern_backend_compose::ComposeAndroid;
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile(example: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config =
        bern_compiler::config::load(&root.join("examples").join(example).join("Bern.toml"))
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

fn android(config: &bern_compiler::Config) -> TargetConfig {
    config
        .targets
        .iter()
        .find(|target| target.platform == "android")
        .expect("an android target")
        .clone()
}

fn context(config: &bern_compiler::Config, compiled: &bern_compiler::Compiled) -> BuildContext {
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/compose"),
        target: android(config),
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

fn file<'a>(files: &'a [bern_target_api::GeneratedFile], suffix: &str) -> &'a str {
    let file = files
        .iter()
        .find(|file| file.path.to_string_lossy().ends_with(suffix))
        .unwrap_or_else(|| panic!("no generated `{suffix}`"));
    std::str::from_utf8(&file.contents).unwrap()
}

#[test]
fn hello_generates_a_gradle_project_and_the_jni_glue() {
    let (config, compiled) = compile("hello");
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "dev/bern/hello/BernGenerated.kt");
    assert!(kotlin.contains("package dev.bern.hello"));
    assert!(kotlin.contains("class MainActivity : ComponentActivity()"));
    assert!(kotlin.contains("object BernEngine {"));
    assert!(kotlin.contains("fun wave(bernWindow: BernWindowContext?"));
    let manifest = file(&files, "AndroidManifest.xml");
    assert!(manifest.contains("android:name=\".MainActivity\""));
    let settings = file(&files, "settings.gradle.kts");
    assert!(settings.contains("val central = mavenCentral()"));
    assert!(settings.contains(
        "exclusiveContent {\n            forRepositories(central)\n            filter { includeGroupAndSubgroups(\"org.jetbrains.kotlin\") }\n        }"
    ));
    let build = file(&files, "app/build.gradle.kts");
    assert!(build.contains("applicationId = \"dev.bern.hello\""));
    assert!(build.contains("minSdk = 26"));
    let glue = file(&files, "glue/src/lib.rs");
    assert!(glue.contains("fn Java_dev_bern_runtime_BernNative_start("));
    assert!(file(&files, "glue/Cargo.toml").contains("crate-type = [\"cdylib\"]"));
    // The runtime's strings in every language, with Java specifiers.
    let texts = file(&files, "assets/bern/texts/zh-Hans.json");
    assert!(
        texts.contains("\"bern.window.open\": \"打开“%s”\""),
        "{texts}"
    );
    assert!(file(&files, "res/values-b+zh+Hans/strings.xml").contains(">你好<"));
    // The control channel brings the command line for this computer.
    assert!(file(&files, "tools/src/cli.rs").contains("bern_adapter_cli::run("));
}

#[test]
fn planner_generates_styles_drawing_and_dynamic_items() {
    let (config, compiled) = compile("planner");
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    assert!(kotlin.contains("object BernStyles {"), "{kotlin}");
    assert!(kotlin.contains("val buttonHero = BernStyle("));
    assert!(kotlin.contains("BernStyledSidebarItem("));
    assert!(kotlin.contains("object BernPatterns {"));
    assert!(kotlin.contains("BernDraw.series(this, bernPalette, bernValues0"));
    // A dashed outline.
    assert!(kotlin.contains(", dash = 4.5, dashGap = 3.0)"), "{kotlin}");
    assert!(kotlin.contains("BernMarkedText("));
    // The archive item comes and goes; the selection falls back.
    assert!(kotlin.contains("LaunchedEffect(bernVisible)"));
    assert!(kotlin.contains("if (session_PlannerDraft.page !in bernVisible)"));
    // Tags pop in when added.
    assert!(kotlin.contains("BernAppear(BernTransition.Pop("));
    // The title grows from one style to the other; the window goes
    // immersive once idle.
    assert!(kotlin.contains("BernHero(\"title\", BernMotion("));
    assert!(kotlin.contains("AnimatedContent("));
    assert!(kotlin.contains("BernWindowRoot(context, idleAfter = 3.0, immersive = "));
}

#[test]
fn showcase_generates_video_queries_and_windows() {
    let (config, compiled) = compile("showcase");
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    assert!(
        kotlin.contains("BernVideo(\"media_page.featured\""),
        "{kotlin}"
    );
    assert!(kotlin.contains("BernQueryView("));
    assert!(kotlin.contains("BernSkeletonHost("));
    assert!(kotlin.contains("BernSkeleton("));
    assert!(kotlin.contains("BernTabs(content = {"));
    assert!(kotlin.contains("BernToolbarPicker("));
    assert!(kotlin.contains("\"settings\" -> BernWindow"));
    let build = file(&files, "app/build.gradle.kts");
    assert!(build.contains("androidx.media3:media3-exoplayer"));
}

/// The showcase's tool strip: a segmented picker at its own width, a
/// spacer taking the rest of its line, and chips that are items of the
/// `FlowRow`; labelled chips elsewhere wrap in a flow of their own.
/// A release keeps only the resources its code reaches, and a name looked up
/// at run time reaches none: the rounded picture would lose its clipping.
#[test]
fn a_rounded_video_reaches_its_layout() {
    let (config, compiled) = compile("gallery");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let media = file(&files, "dev/bern/runtime/BernMedia.kt");
    assert!(media.contains("dev.bern.gallery.R.layout.bern_player_texture"));
    assert!(!media.contains("getIdentifier"));
    assert!(!media.contains("__APP_PACKAGE__"));
}

#[test]
fn chip_pickers_are_items_of_their_flow() {
    let (config, compiled) = compile("showcase");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    let start = kotlin.find("BernFlow(10f.dp) {").expect("the tool strip");
    let strip = &kotlin[start..];
    let segmented = strip.find("\"segmented\", Modifier.testTag(").unwrap();
    let spacer = strip.find("Spacer(Modifier.weight(1f))").unwrap();
    let chips = strip.find("\"chips\", Modifier.testTag(").unwrap();
    assert!(segmented < spacer && spacer < chips, "{strip}");
    assert!(
        strip[segmented..spacer].contains("labelHidden = true, inFlow = true)"),
        "{strip}"
    );
    assert!(
        strip[chips..].starts_with("\"chips\", Modifier.testTag(\"controls_page.strip_filter\"), labelHidden = true, inFlow = true)"),
        "{strip}"
    );
    assert!(
        kotlin.contains(
            "\"chips\", Modifier.testTag(\"controls_page.density_chips\"), labelHidden = false)"
        ),
        "{kotlin}"
    );
}

#[test]
fn gallery_generates_stagger_rails_popovers_and_four_sizes() {
    let (config, compiled) = compile("gallery");
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    // The wall's cards take turns rising; the card is a component, whose
    // root takes its turn on the clock of the repetition it stands in.
    assert!(
        kotlin.contains("BernStaggered(rememberBernStagger(0.04)) {"),
        "{kotlin}"
    );
    assert!(kotlin.contains(", staggered = true) {"));
    // The film's timeline: ticks at fractions, names from their start, the
    // level's fill as large as the stack it stands in.
    assert!(kotlin.contains("BernRail(false, BernRailAnchor.Center) {"));
    assert!(kotlin.contains("BernRail(false, BernRailAnchor.Start) {"));
    assert!(
        kotlin.contains("BernRail(false, BernRailAnchor.Center, Modifier.matchParentSize()) {")
    );
    assert!(kotlin.contains("BernPlace((swatch.at).toDouble(), null, null, null) {"));
    assert!(kotlin.contains(
        "BernPlace(null, (0L).toDouble(), (session_GalleryDraft.level).toDouble(), null) {"
    ));
    assert!(
        kotlin
            .contains("BernPlace((session_GalleryDraft.level).toDouble(), null, null, BernMotion(")
    );
    // The frame's volume in a popover.
    assert!(kotlin.contains("BernPopoverButton(\"frame.volume\""));
    // Four sizes: the wall's padding reads the window's, and the film's
    // controls choose among three layouts.
    assert!(kotlin.contains("bernWindow.large"));
    assert!(kotlin.contains("BernHost.layouts = BernLayouts(600.0, 1024.0, 1440.0)"));
    assert!(kotlin.contains("medium = {"));
    assert!(kotlin.contains("large = null,"));
    // A television's layout and margins, the dialog's first focus, and
    // Escape (a television's Back) closing the details while they show.
    assert!(kotlin.contains("tv = {"));
    assert!(kotlin.contains("bernWindow.tv"));
    // The record in the about window turns.
    assert!(kotlin.contains(".bernSpin(true, 12.0)"), "{kotlin}");
    // Its picture beneath, pre-blurred and lit under the pointer.
    assert!(
        kotlin.contains("Box(Modifier.bernGlow(1f, 0.3f, 12f))"),
        "{kotlin}"
    );
    assert!(kotlin.contains("blur = 16f, oneSize = true)"), "{kotlin}");
    assert!(!kotlin.contains(".bernBlur(16f.dp, 12f)"), "{kotlin}");
    assert!(kotlin.contains("bernDefaultFocus()"));
    assert!(
        kotlin.contains("BernShortcut(\"escape\", { true }) {"),
        "{kotlin}"
    );
    // Keys that type, a search that suggests, a television's caption.
    assert!(kotlin.contains("session_GalleryDraft.query = session_GalleryDraft.query + \"check\""));
    assert!(kotlin.contains("offsetByCodePoints"));
    assert!(
        kotlin
            .contains("\"caption\" to Pair(\"regular\", if (BernHost.television) 14.0 else null)")
    );
    // The details' keys follow state, and the user chooses them.
    assert!(
        kotlin.contains("BernShortcut(BernEngine.detailsKey) {"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernShortcutInput(\"about.details_key\""),
        "{kotlin}"
    );
    // The remote's arrows move the focus before a shortcut takes them.
    assert!(kotlin.contains("if (BernHost.television && BernShortcuts.isArrow(event))"));
    // The table page: a data table with a choice, sorting headings and a
    // row menu; a field whose edits rename; a button that pastes.
    assert!(
        kotlin.contains("BernControl(\"table_page.swatch_table\", \"table\""),
        "{kotlin}"
    );
    assert!(kotlin.contains("BernTableHeading("), "{kotlin}");
    // Choosing a pattern opens it.
    assert!(
        kotlin.contains("BernWatch(session_GalleryDraft.chosen) {"),
        "{kotlin}"
    );
    // The about window's note in the accent; Android has no login items.
    assert!(
        kotlin.contains("bernPalette().role(\"accent\")"),
        "{kotlin}"
    );
    assert!(!kotlin.contains("open_at_login"), "{kotlin}");
    assert!(
        kotlin.contains("BernTableRow(swatch.id in session_GalleryDraft.chosen"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernHeldTextInput(BernEngine.openedName"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernClipboard.paste { text -> session_GalleryDraft.query = text; "),
        "{kotlin}"
    );
    // The about window's first tab shows only its symbol.
    assert_eq!(
        kotlin.matches(", iconOnly = true) {").count(),
        1,
        "{kotlin}"
    );
    let runtime = file(&files, "BernRuntime.kt");
    assert!(!runtime.contains("__APP_PACKAGE__"));
    assert!(runtime.contains("addCustomAction(if (liked) \"unlike\" else \"like\""));
    assert!(file(&files, "bern_now_playing_like.xml").contains("<vector"));
    assert!(file(&files, "bern_now_playing_liked.xml").contains("<vector"));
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
fn tab_accessory_sits_above_the_navigation_bar() {
    let (config, mut compiled) = compile("showcase");
    add_tab_accessory(&mut compiled.app);
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let source = files
        .iter()
        .filter(|f| f.path.extension().is_some_and(|e| e == "kt"))
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .collect::<String>();
    assert!(source.contains("}, accessory = {"), "{source}");
    assert!(source.contains("if (true) BernTabAccessory {"), "{source}");
}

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

/// The showcase with a scene, an accordion, wrapping rows, a grid of
/// cells, a modal, a form's layout, icon-only labels and menus, capsule
/// controls and a search item at the end of its first component.
fn add_layout_features(app: &mut bern_ir::Application) {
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
                    // The scene's background bleeds to the box's edges.
                    node(
                        "Positioned",
                        vec![
                            ("x", number(0.0)),
                            ("y", number(0.0)),
                            ("width", number(400.0)),
                            ("height", number(300.0)),
                            (
                                "bleed",
                                bern_ir::Prop::Expr {
                                    expr: bern_ir::Expr {
                                        ty: bern_protocol::Type::Bool,
                                        kind: bern_ir::ExprKind::Literal {
                                            value: bern_protocol::Value::Bool(true),
                                        },
                                    },
                                },
                            ),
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
                            vec![node("WindowButtons", vec![], vec![]), text()],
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
/// grids, modals and form layouts generate the runtime's composables; the
/// Kotlin compiles in `bern build --target android`.
#[test]
fn layout_features_generate_for_compose() {
    let (config, mut compiled) = compile("showcase");
    add_layout_features(&mut compiled.app);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.showcase", 0);
    assert!(!kotlin.contains("unsupported"), "{kotlin}");
    let dump = std::env::var("BERN_DUMP").ok();
    if let Some(path) = dump {
        std::fs::write(path, &kotlin).unwrap();
    }
    for expected in [
        "Column(Modifier.padding(horizontal = 12f.dp, vertical = 4f.dp)",
        "BernScaleBox(400f.dp, 300f.dp) {",
        "BernPositioned(0f.dp, 0f.dp, 400f.dp, 300f.dp, bleed = BernBleed(true, 0f.dp, 0f.dp, 400f.dp, 300f.dp, null)) {",
        "BernPositioned(bernLength(10f.dp, BernMotion(",
        "BernMarquee(8.0, 0.2, false, (1).toFloat()) {",
        "BernText(BernText.text(\"Text\"), bernTextStyle(\"body\", size = 12f, lineHeight = 16f), Color.Unspecified, lines = 2)",
        "BernAccordion(3, 1, bernLength(40f.dp, BernMotion(0.5, 0.62)), 8.dp,",
        "BernFlow(4f.dp) {",
        "bernTextStyle(\"body\"), iconOnly = true)",
        "BernGrid(minWidth = 80f.dp, gap = 8.dp, rowGap = 6f.dp, cellRatio = 0.667f, cellExtra = 20f.dp) {",
        ", corner = 8f.dp, template = true, aspect = 1.5f, maxSide = 168f.dp)",
        "BernImage(\"images/bern.png\", null, 24f.dp, 24f.dp, ContentScale.Fit, dark = \"images/bern-dark.png\", oneSize = true)",
        "Box(Modifier.alignByBaseline()) {",
        "iconOnly = true, shape = BernShape(true, 30f.dp)) { dismiss ->",
        "BernControlGroup(null, 32f.dp) {",
        "BernSearchItem(\"text_page.test_searchitem\", BernText.text(\"Open\")",
        "BernForm(gap = 12f.dp, rows = BernRows(44f.dp, null, null)) {",
        "BernSection(null, null, plain = true, paddingX = 8f.dp) {",
        "BernModal(300f.dp, 200f.dp, true, null, null) {",
        "BernModal(280f.dp, androidx.compose.ui.unit.Dp.Unspecified, false, null, null) {",
    ] {
        assert!(kotlin.contains(expected), "missing `{expected}`");
    }
}

const FORMATS_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "formats", version = 1)]
pub mod formats {
    use bern::prelude::*;

    #[value]
    pub enum Size {
        #[label(tr! { "en" => "small", "zh-Hans" => "小" })]
        Small,
        #[label(tr! { "en" => "large", "zh-Hans" => "大" })]
        Large,
    }

    #[value]
    pub enum Notice {
        #[label(tr! { "en" => "No notice", "zh-Hans" => "没有通知" })]
        Nothing,
        #[label(tr! { "en" => "Saved {name} on {day, date, EEE, MMM d}", "zh-Hans" => "已保存 {name}，{day, date, M月d日 EEE}" })]
        Saved {
            #[content]
            name: String,
            day: CalendarDate,
        },
        #[label(tr! { "en" => "{n, plural, one {# {size} file} other {# {size} files}}", "zh-Hans" => "{n} 个{size}文件" })]
        Files { n: i64, size: Size },
    }

    #[state]
    pub struct State {
        pub count: i64,
        pub seconds: f64,
        pub today: CalendarDate,
        pub notice: Notice,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const FORMATS_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: formats::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Formats", "zh-Hans" => "格式" }, initial: open) {
                Column {
                    Text(content: tr! { "en" => "{n, plural, =0 {no files} one {# file} other {# files}}", "zh-Hans" => "{n} 个文件"; n: app.count })
                    Text(content: tr! { "en" => "Today is {d, date, EEEE, MMMM d, y}", "zh-Hans" => "今天是 {d, date, y年M月d日 EEEE}"; d: app.today })
                    Text(content: tr! { "en" => "{t, duration, m:ss} used", "zh-Hans" => "已用 {t, duration, m:ss}"; t: app.seconds })
                    Text(content: tr! { "en" => "Braces {{stay}}", "zh-Hans" => "括号 {{保留}}" })
                    Text(content: app.notice)
                }
            }
        }
    }
}
"#;

/// A project with plural branches, dates, durations and labels that show
/// their variant's fields, compiled from sources written under `dir`.
fn formats_project(dir: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("formats-protocol", FORMATS_PROTOCOL),
        ("formats-ui", FORMATS_UI),
        ("formats-core", ""),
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
id = "formats"
bundle_id = "dev.bern.formats"
version = "0.1.0"
name = { "en" = "Formats", "zh-Hans" = "格式" }

[languages]
supported = ["en", "zh-Hans"]
default = "en"

[protocol]
package = "formats-protocol"
source = "formats-protocol/src/lib.rs"

[engine]
package = "formats-core"
type = "formats_core::Engine"

[ui]
package = "formats-ui"
sources = ["formats-ui/src/lib.rs"]
root = "app"

[targets.android]
platform = "android"

[targets.windows]
platform = "windows"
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

/// Texts with plural branches, dates and durations pass named, typed
/// arguments; labels fill in their variant's fields; the string tables
/// keep Bern's format for texts with arguments and carry the date names.
#[test]
fn text_formats_generate_for_compose() {
    let root = workspace();
    let (config, compiled) =
        formats_project(&root.join("target/bern-test/compose-formats-project"));
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "dev/bern/formats/BernGenerated.kt");
    for expected in [
        "is Saved -> BernText.format(\"Notice.Saved\", mapOf(\"name\" to BernText.arg(name), \"day\" to (day).bernArg))",
        "is Files -> BernText.format(\"Notice.Files\", mapOf(\"n\" to BernText.arg(n), \"size\" to BernText.arg(size)))",
        "is Nothing -> BernText.string(\"Notice.Nothing\")",
        "val bernArg: BernArg get() = BernArg.Date(year, month, day)",
        "mapOf(\"n\" to BernText.arg(BernEngine.count))",
        "mapOf(\"d\" to (BernEngine.today).bernArg)",
        "mapOf(\"t\" to BernText.arg(BernEngine.seconds))",
    ] {
        assert!(kotlin.contains(expected), "missing `{expected}`");
    }
    let en = file(&files, "assets/bern/texts/en.json");
    assert!(
        en.contains(r#""{n, plural, =0 {no files} one {# file} other {# files}}""#),
        "{en}"
    );
    assert!(en.contains(r#""Braces {stay}""#), "{en}");
    assert!(
        en.contains(r#""bern.date.weekday_long.1": "Monday""#),
        "{en}"
    );
    let zh = file(&files, "assets/bern/texts/zh-Hans.json");
    assert!(zh.contains(r#""bern.date.weekday.1": "周一""#), "{zh}");
    assert!(zh.contains(r#""今天是 {d, date, y年M月d日 EEEE}""#), "{zh}");
    let runtime = file(&files, "dev/bern/runtime/BernRuntime.kt");
    assert!(runtime.contains("class BernTextParser"));
}

#[test]
fn a_declared_res_folder_is_the_launcher_icon() {
    let (config, mut compiled) = compile("hello");
    let res = workspace().join("target/bern-test/compose-icon-res");
    let _ = std::fs::remove_dir_all(&res);
    for (path, contents) in [
        ("mipmap-anydpi-v26/ic_launcher.xml", "<adaptive-icon/>"),
        (
            "mipmap-anydpi-v26/ic_launcher_round.xml",
            "<adaptive-icon/>",
        ),
        ("mipmap-hdpi/ic_launcher_foreground.png", "png"),
        ("values/ic_launcher_background.xml", "<resources/>"),
    ] {
        let path = res.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    // An absolute path stays itself when joined to the project directory.
    compiled
        .app
        .app
        .platform_icons
        .insert("android".into(), res.display().to_string());
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    assert_eq!(
        file(&files, "main/res/mipmap-anydpi-v26/ic_launcher.xml"),
        "<adaptive-icon/>"
    );
    assert_eq!(
        file(&files, "main/res/values/ic_launcher_background.xml"),
        "<resources/>"
    );
    let manifest = file(&files, "AndroidManifest.xml");
    assert!(manifest.contains("android:icon=\"@mipmap/ic_launcher\""));
    assert!(
        manifest.contains("android:roundIcon=\"@mipmap/ic_launcher_round\""),
        "{manifest}"
    );
    // The folder replaces the PNG launcher icon.
    assert!(
        !files
            .iter()
            .any(|file| file.path.ends_with("mipmap-xxxhdpi/ic_launcher.png"))
    );
    let _ = std::fs::remove_dir_all(&res);
}

/// `app` with its first icon replaced by `name`.
fn with_icon(app: &bern_ir::Application, name: &str) -> bern_ir::Application {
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

/// `BernIcons.get` has a branch for every name of the Bern icon set, each
/// a Material icon; a name the table lacks fails the check at the element
/// instead of showing the neutral dot when the application runs.
#[test]
fn icons_come_from_the_table_and_others_fail_the_check() {
    let (config, compiled) = compile("gallery");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let views = file(&files, "dev/bern/runtime/BernViews.kt");
    assert!(!views.contains("/*bern:icon-branches*/"));
    for name in bern_target_api::icon_set::NAMES {
        assert!(views.contains(&format!("        \"{name}\" -> ")), "{name}");
    }
    for branch in [
        "\"film.stack\" -> videoLibrary",
        "\"server.rack\" -> dns",
        "\"sparkles\" -> autoAwesome",
        "\"puzzlepiece.extension\" -> extension",
        "\"arrow.triangle.2.circlepath\" -> sync",
        "\"wifi\" -> wifi",
        "\"keyboard\" -> keyboard",
        "\"minus\" -> remove",
        "\"arrow.left\" -> Icons.AutoMirrored.Filled.ArrowBack",
    ] {
        assert!(views.contains(branch), "{branch}");
    }
    assert!(views.contains("private val videoLibrary by lazy"));
    for name in ["film.stack", "server.rack", "no.such.symbol"] {
        let problems = ComposeAndroid.check(&with_icon(&compiled.app, name), &android(&config));
        let rejected = problems.iter().any(|problem| {
            problem.is_error()
                && problem
                    .message
                    .starts_with(&format!("the Material icon set has no `{name}`"))
        });
        assert_eq!(rejected, name == "no.such.symbol", "{name}: {problems:?}");
    }
}

/// Puts a copy of the showcase's name field in a row after it, its label
/// hidden.
fn add_field_in_row(app: &mut bern_ir::Application) {
    use bern_ir::{Element, Node, Prop};
    fn into(node: &mut Node) -> bool {
        match node {
            Node::Element(element) => {
                let field = element.children.iter().find_map(|child| match child {
                    Node::Element(child)
                        if child.kind == "TextInput" && child.id.as_deref() == Some("name") =>
                    {
                        Some(child.clone())
                    }
                    _ => None,
                });
                let Some(mut beside) = field else {
                    return element.children.iter_mut().any(into);
                };
                beside.id = Some("beside_name".into());
                beside.path = format!("{}.beside", beside.path);
                beside.props.insert(
                    "label_hidden".into(),
                    Prop::Keyword {
                        value: "true".into(),
                    },
                );
                element.children.push(Node::Element(Element {
                    kind: "Row".into(),
                    id: None,
                    path: format!("{}.row", element.path),
                    props: Default::default(),
                    template: None,
                    children: vec![Node::Element(beside)],
                    action: None,
                    source: element.source.clone(),
                    skeleton: None,
                }));
                true
            }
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
fn a_text_input_takes_the_room_of_its_row_and_can_hide_its_label() {
    let (config, mut compiled) = compile("showcase");
    add_field_in_row(&mut compiled.app);
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    let beside = kotlin
        .lines()
        .find(|line| line.contains("BernTextInput(") && line.contains("beside_name"))
        .expect("the field in the row");
    assert!(
        beside.ends_with(".weight(1f), labelHidden = true)"),
        "{beside}"
    );
    let name = kotlin
        .lines()
        .find(|line| line.contains("BernTextInput(") && line.contains(".name\")"))
        .expect("the field in its column");
    assert!(name.ends_with("), labelHidden = false)"), "{name}");
    assert!(!name.contains(".weight(1f)"), "{name}");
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
                if app.count > 5 {
                    switcher(app: app)
                } else if app.count > 1 {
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

#[component]
pub fn switcher(app: stage::Client) -> impl View {
    ui! {
        if app.count > 6 {
            Stack(align: top_leading) {
                Text(content: tr! { "en" => "Many" })
            }
        } else {
            Column(gap: 4) {
                Text(content: tr! { "en" => "Some" })
            }
        }
    }
}
"#;

/// A drop area that opens videos, around a picture from the network,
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
                    Image(source: draft.file, height: 120, label: tr! { "en" => "Clip" })
                } => app.add()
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

/// A project of the interface `ui` over a small protocol, compiled from
/// sources written under `dir`.
fn stage_project(dir: &Path, ui: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    stage_project_with(dir, STAGE_PROTOCOL, ui)
}

fn stage_project_with(
    dir: &Path,
    protocol: &str,
    ui: &str,
) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("stage-protocol", protocol),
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

[targets.android]
platform = "android"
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
/// component, has its style in `BernStyles` as one in a component has.
#[test]
fn a_style_variant_in_a_window_is_defined() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/compose-stage-project"),
        STAGE_UI,
    );
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    let defined = kotlin
        .find("object BernStyles {\n    val buttonStage = BernStyle(")
        .unwrap_or_else(|| panic!("`buttonStage` is not defined:\n{kotlin}"));
    let used = kotlin
        .find("style = BernStyles.buttonStage, modifier = Modifier.testTag(\"main.mini\")")
        .unwrap_or_else(|| panic!("the button does not use its style:\n{kotlin}"));
    assert!(defined < used, "{kotlin}");
}

/// A drop area that opens files and a picture from the network, written
/// directly in a window rather than in a component, still reach the
/// manifest: the activity takes the kinds other apps hand over, and the
/// application may use the network.
#[test]
fn a_drop_and_a_network_picture_in_a_window_reach_the_manifest() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/compose-drop-project"), DROP_UI);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let manifest = file(&files, "AndroidManifest.xml");
    for expected in [
        "<uses-permission android:name=\"android.permission.INTERNET\" />",
        "android:launchMode=\"singleTask\"",
        "<action android:name=\"android.intent.action.VIEW\" />",
        "<data android:mimeType=\"video/*\" />",
    ] {
        assert!(
            manifest.contains(expected),
            "missing `{expected}`:\n{manifest}"
        );
    }
}

/// Content smaller than the window starts at its top leading corner, as on
/// the other targets: a column written directly in the window spans its
/// width, its alignment placing its items across it, also through a
/// component; a stack without a size fills the window. A column inside
/// them keeps its own width.
#[test]
fn content_in_a_window_starts_at_its_top_leading_corner() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/compose-place-project"),
        PLACE_UI,
    );
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let runtime = file(&files, "BernRuntime.kt");
    assert!(
        runtime.contains(
            ".consumeWindowInsets(padding).imePadding().fillMaxSize(),\n                contentAlignment = Alignment.TopStart,\n"
        ),
        "the window places its content at its top leading corner"
    );
    let kotlin = file(&files, "BernGenerated.kt");
    let window = &kotlin[kotlin.find("fun BernWindow0()").unwrap()..];
    for (expected, what) in [
        (
            "Box(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter, propagateMinConstraints = true) {",
            "the stack fills the window",
        ),
        (
            "Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopStart, propagateMinConstraints = true) { AppView_switcher() }",
            "a component whose body is a condition fills the window",
        ),
        (
            "Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopCenter) { AppView_centered() }",
            "the component's column spans the window",
        ),
        (
            "Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.TopStart) {",
            "the column spans the window",
        ),
    ] {
        assert_eq!(window.matches(expected).count(), 1, "{what}:\n{window}");
    }
    // The inner column and the component's own body keep their width.
    assert!(!window.contains("Alignment.TopEnd"), "{window}");
    let component = &kotlin[kotlin.find("fun AppView_centered(").unwrap()..];
    let component = &component[..component.find("\n}\n").unwrap()];
    assert!(!component.contains("fillMaxWidth"), "{component}");
}

/// A canvas with nothing to draw, which an application writes to keep
/// room, is a spacer: no drawing node and no semantics of its own; one
/// with shapes stays a canvas.
#[test]
fn a_canvas_with_nothing_to_draw_is_a_spacer() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/compose-room-project"), ROOM_UI);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    let window = &kotlin[kotlin.find("fun BernWindow0()").unwrap()..];
    assert!(
        window.contains("Spacer(Modifier.bernFrame(null, 12f.dp))"),
        "{window}"
    );
    assert_eq!(window.matches("Canvas(").count(), 1, "{window}");
    assert!(window.contains("BernDraw.shape("), "{window}");
}

/// A backdrop that bleeds keeps its place and draws past the safe area it
/// reaches; in a vertical scroll view the view keeps room around what it
/// scrolls for it, the status bar's above. A canvas that does not bleed
/// draws in its own bounds.
#[test]
fn a_bleeding_canvas_passes_the_safe_area() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/compose-bleed-project"),
        BLEED_UI,
    );
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    let window = &kotlin[kotlin.find("fun BernWindow0()").unwrap()..];
    for expected in [
        "val bernBleed = remember { BernCanvasBleed() }",
        "Canvas(Modifier.matchParentSize().bernBleed(bernBleed).clearAndSetSemantics {}) {",
        "bernBleed.draw(this) {",
    ] {
        assert_eq!(
            window.matches(expected).count(),
            1,
            "`{expected}`:\n{window}"
        );
    }
    assert!(window.contains("BernScrollColumn("), "{window}");
    assert_eq!(window.matches("Canvas(").count(), 2, "{window}");
    // The window gives its safe area; scroll views keep their room, and a
    // scene has none.
    let runtime = file(&files, "BernRuntime.kt");
    assert!(
        runtime.contains("LocalBernSafeArea provides safeArea"),
        "{runtime}"
    );
    let features = file(&files, "BernFeatures.kt");
    for expected in [
        ".bernScrollRoom(room, state)\n                .bernVerticalScroll(state)\n                .bernScrollRoomContent(room),",
        ".bernScrollRoom(room, state.scroll)",
        "LocalBernScrollRoom provides if (horizontal) LocalBernScrollRoom.current else room,",
    ] {
        assert!(features.contains(expected), "`{expected}`");
    }
    let scene = file(&files, "BernScene.kt");
    assert!(
        scene.contains("LocalBernSceneRoom provides room, LocalBernSafeArea provides null"),
        "a scene has no safe area"
    );
}

/// A page whose header has a backdrop that bleeds, over a bar that does
/// not, in a scroll view.
const BLEED_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                ScrollView {
                    Stack {
                        Canvas(bleed: true) {
                            Shape(kind: rect, fill: accent)
                        }
                        Text(content: tr! { "en" => "Header" })
                    }
                    Canvas(height: 4) {
                        Shape(kind: rect, fill: accent)
                    }
                    Button(id: add, label: tr! { "en" => "Add" }) => app.add()
                }
            }
        }
    }
}
"#;

/// The Gradle project carries focused baseline and startup profiles naming
/// hot-path Bern runtime and generated interface classes so they are compiled
/// ahead of time and packed into primary DEX pages.
#[test]
fn the_runtime_and_the_interface_are_in_the_baseline_profile() {
    let (config, compiled) = compile("hello");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let profile = file(&files, "app/src/main/baseline-prof.txt");
    for rule in [
        "HSPLdev/bern/runtime/BernHost*->*(**)**",
        "HSPLdev/bern/runtime/BernPictures*->*(**)**",
        "HSPLdev/bern/runtime/BernViewsKt*->*(**)**",
        "HSPLdev/bern/runtime/BernLazy*->*(**)**",
        "HSPLdev/bern/runtime/BernStyle*->*(**)**",
        "HSPLdev/bern/hello/MainActivity*->*(**)**",
        "HSPLdev/bern/hello/BernEngine*->*(**)**",
    ] {
        assert!(profile.contains(rule), "missing `{rule}`:\n{profile}");
    }
    assert!(
        !profile.contains("HSPLdev/bern/runtime/**->**(**)**"),
        "overly broad runtime wildcard should be tightened:\n{profile}"
    );
    let startup = file(&files, "app/src/main/startup-prof.txt");
    assert!(startup.contains("HSPLdev/bern/hello/MainActivity*->onCreate(Landroid/os/Bundle;)V"));
    assert!(startup.contains("HSPLdev/bern/runtime/BernHost*->start(**)**"));
}

/// Room kept by an empty canvas between two buttons, and a drawn bar.
const ROOM_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Column {
                    Button(id: first, label: tr! { "en" => "First" }) => app.add()
                    Canvas(height: 12)
                    Canvas(width: 40, height: 4) {
                        Shape(kind: rect, fill: accent)
                    }
                    Button(id: second, label: tr! { "en" => "Second" }) => app.add()
                }
            }
        }
    }
}
"#;

/// The picture watches whether a mouse rests over it, for the window's
/// idle count; neither it nor `landscape` warns.
#[test]
fn an_idle_area_watches_where_the_mouse_rests() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/compose-idle-project"), IDLE_UI);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let kotlin = file(&files, "BernGenerated.kt");
    assert!(
        kotlin.contains("Box(Modifier.bernIdleArea(1.0)) {"),
        "{kotlin}"
    );
    assert!(kotlin.contains("idleAfter = 3.0"), "{kotlin}");
    assert!(kotlin.contains("landscape = true"), "{kotlin}");
}

#[test]
fn ruby_text_keeps_source_indices_styles_and_timing_in_compose() {
    let metadata = |value: &str| {
        let bern_ir::Prop::Text {
            text: bern_ir::Text::Dynamic { expr },
        } = words(value)
        else {
            unreachable!()
        };
        bern_ir::Prop::Expr { expr }
    };
    let (config, mut compiled) = compile("showcase");
    let component = compiled.app.components.iter_mut().find(|component| {
        matches!(&component.body, bern_ir::Node::Element(body) if body.kind == "Form")
    }).unwrap();
    let bern_ir::Node::Element(body) = &mut component.body else {
        unreachable!()
    };
    body.children.push(node(
        "Text",
        vec![
            ("content", words("𠮷野\n漢字")),
            ("ruby", metadata("[[0,2,\"よしの\"],[3,5,\"かんじ\"]]")),
            ("font_size", number(24.0)),
            ("lines", number(2.0)),
            ("lit", number(1.5)),
            ("lit_path", words("[[0,0],[1,2]]")),
            ("lit_clock", number(0.25)),
            ("lit_since", number(42.0)),
        ],
        vec![],
    ));
    body.children.push(node(
        "Text",
        vec![("content", words("plain")), ("ruby", metadata("[]"))],
        vec![],
    ));
    body.children
        .push(node("Text", vec![("content", words("unchanged"))], vec![]));
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.showcase", 0);
    assert!(kotlin.contains("BernRubyText(BernText.text("));
    assert!(kotlin.contains("ruby = \"[[0,2,"));
    assert!(kotlin.contains("lines = 2, lit = { 1.5 }"));
    assert!(kotlin.contains("litClock = { 0.25 }, litSince = { 42.0 }"));
    assert!(kotlin.contains("BernText(BernText.text(\"unchanged\")"));
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let views = file(&files, "BernViews.kt");
    for expected in [
        "rememberTextMeasurer()",
        "if (spans.isEmpty())",
        "BernText(text, style, color, lines, lit, litPath, litClock, litSince, streaming)",
        "this.text = androidx.compose.ui.text.AnnotatedString(text)",
        "body.getLineEnd(line, visibleEnd = true)",
        "body.size.height + reserve * body.lineCount",
        "bernRubySlot(centers, index",
        "text.offsetByCodePoints(offset, 1)",
    ] {
        assert!(views.contains(expected), "missing {expected}");
    }
    let style = file(&files, "BernStyle.kt");
    for expected in [
        "text.offsetByCodePoints(0, start)",
        "end > count",
        "row.opt(2) !is String",
        "if (it.start < end) false",
        "span.reading.offsetByCodePoints(0, a)",
        "(centers[index - 1] + centers[index]) / 2",
    ] {
        assert!(style.contains(expected), "missing {expected}");
    }
    let runtime = file(&files, "BernRuntime.kt");
    for expected in [
        "line.optString(\"ruby\")",
        "rubySpans = bernRuby(text.toString(), ruby)",
        "setLineSpacing(height.toFloat(), 1f)",
        "drawRuby(canvas, shown, lines, lit)",
        "annotation.textScaleX = minOf(1f",
        "shown.codePointCount(0, fragment.first.first)",
    ] {
        assert!(runtime.contains(expected), "missing {expected}");
    }
}

#[test]
fn navigation_reset_is_remembered_only_by_its_key_before_reading_the_path() {
    use bern_ir::{Binding, Expr, ExprKind, FieldRef, Prop, SessionDef, SessionFieldDef};
    use bern_protocol::{EnumDef, Type, Value, VariantDef};

    let (_, mut compiled) = compile("hello");
    let app = &mut compiled.app;
    app.types.enums.push(EnumDef {
        name: "RootPage".into(),
        variants: vec![VariantDef {
            name: "Home".into(),
            fields: vec![],
            label: None,
        }],
    });
    app.sessions.push(SessionDef {
        name: "NavigationDraft".into(),
        fields: vec![
            SessionFieldDef {
                name: "routes".into(),
                ty: Type::list(Type::Text),
                initial: Value::List(vec![]),
            },
            SessionFieldDef {
                name: "root_key".into(),
                ty: Type::Int,
                initial: Value::Int(0),
            },
        ],
    });
    let path = Prop::Field {
        field: FieldRef {
            session: "NavigationDraft".into(),
            field: 0,
            ty: Type::list(Type::Text),
        },
    };
    let navigation = |reset: Option<Expr>| {
        let mut props = vec![("path", path.clone())];
        if let Some(expr) = reset {
            props.push(("reset", Prop::Expr { expr }));
        }
        node("Navigation", props, vec![])
    };
    app.windows.windows[0].content = navigation(None);
    let original = bern_backend_compose::Generator::new(app).generate("test.navigation", 0);
    assert!(!original.contains("routes = emptyList()"));
    for (ty, initial) in [
        (Type::Int, Value::Int(0)),
        (Type::Text, Value::Text(String::new())),
        (
            Type::Enum {
                name: "RootPage".into(),
            },
            Value::unit_variant(0),
        ),
    ] {
        let session = app.sessions.last_mut().unwrap();
        session.fields[1].ty = ty.clone();
        session.fields[1].initial = initial;
        app.windows.windows[0].content = navigation(Some(Expr {
            ty,
            kind: ExprKind::Binding {
                binding: Binding::Session {
                    session: "NavigationDraft".into(),
                    field: 1,
                    path: vec![],
                },
            },
        }));
        let generated = bern_backend_compose::Generator::new(app).generate("test.navigation", 0);
        let reset = generated
            .find("remember(session_NavigationDraft.rootKey) {")
            .unwrap();
        let clear = generated
            .find("session_NavigationDraft.routes = emptyList()")
            .unwrap();
        let select = generated
            .find("if (session_NavigationDraft.routes.isEmpty())")
            .unwrap();
        assert!(reset < clear && clear < select, "{generated}");
        assert_eq!(generated.matches("routes = emptyList()").count(), 1);
        assert!(!generated.contains("remember(session_NavigationDraft.routes"));
        assert!(!generated.contains("LaunchedEffect(session_NavigationDraft"));
    }
    app.windows.windows[0].content = navigation(None);
    // The session's declaration changed, but Navigation without reset still
    // has precisely the original root/destination selection and no clearing.
    let generated = bern_backend_compose::Generator::new(app).generate("test.navigation", 0);
    let selection = "if (session_NavigationDraft.routes.isEmpty())";
    let body = |source: &str| source[source.find(selection).unwrap()..].to_string();
    assert_eq!(body(&generated), body(&original));
    assert!(!generated.contains("routes = emptyList()"));
}

#[test]
fn touch_gestures_extract_actions_instead_of_rendering_them() {
    use bern_ir::{Action, FieldRef, Node, Prop, SessionDef, SessionFieldDef, SessionOp};
    use bern_protocol::{Type, Value};
    let (_, mut compiled) = compile("hello");
    let app = &mut compiled.app;
    app.sessions.push(SessionDef {
        name: "Touch".into(),
        fields: vec![
            SessionFieldDef {
                name: "value".into(),
                ty: Type::Float,
                initial: Value::Float(0.5),
            },
            SessionFieldDef {
                name: "active".into(),
                ty: Type::Bool,
                initial: Value::Bool(false),
            },
        ],
    });
    let field = |index, ty| FieldRef {
        session: "Touch".into(),
        field: index,
        ty,
    };
    let action = Action::Session {
        field: field(1, Type::Bool),
        op: SessionOp::Toggle,
    };
    let mut double = node("DoubleTap", vec![], vec![]);
    if let Node::Element(element) = &mut double {
        element.action = Some(action.clone());
    }
    app.windows.windows[0].content = node("Button", vec![], vec![double.clone()]);
    let code = bern_backend_compose::Generator::new(app).generate("test.touch", 0);
    assert!(code.contains("BernButton("), "{code}");
    assert!(
        code.contains("onDoubleTap = { session_Touch.active = !session_Touch.active }"),
        "{code}"
    );
    assert!(!code.contains("BernContentButton("));
    let button = node(
        "Button",
        vec![],
        vec![double, node("Spacer", vec![], vec![])],
    );
    let mut commit = node("OnCommit", vec![], vec![]);
    if let Node::Element(element) = &mut commit {
        element.action = Some(action);
    }
    app.windows.windows[0].content = node(
        "Swipe",
        vec![
            (
                "value",
                Prop::Field {
                    field: field(0, Type::Float),
                },
            ),
            (
                "active",
                Prop::Field {
                    field: field(1, Type::Bool),
                },
            ),
            (
                "continuous",
                Prop::Keyword {
                    value: "true".into(),
                },
            ),
        ],
        vec![button, commit],
    );
    let code = bern_backend_compose::Generator::new(app).generate("test.touch", 0);
    assert!(code.contains("BernSwipe("), "{code}");
    assert!(code.contains("300.0"), "{code}");
    assert!(code.contains("track = false"), "{code}");
    assert!(code.contains("continuous = true"), "{code}");
    assert!(
        code.contains("onActive = { session_Touch.active = it }"),
        "{code}"
    );
    assert!(
        code.contains("onCommit = { session_Touch.active = !session_Touch.active }"),
        "{code}"
    );
    assert!(code.contains("BernContentButton("), "{code}");
    assert!(!code.contains("BernDoubleTap("));
    assert!(!code.contains("BernOnCommit("));
    assert!(
        code.contains(
            "val next = it.coerceIn(0.0, 1.0); bernCommitSwipe({ session_Touch.value = next }"
        ),
        "{code}"
    );
    app.windows.windows[0].content = node(
        "ScreenBrightness",
        vec![
            (
                "value",
                Prop::Field {
                    field: field(0, Type::Float),
                },
            ),
            (
                "available",
                Prop::Field {
                    field: field(1, Type::Bool),
                },
            ),
        ],
        vec![],
    );
    let code = bern_backend_compose::Generator::new(app).generate("test.touch", 0);
    assert!(code.contains("BernScreenBrightness(session_Touch.value, { session_Touch.value = it }, { session_Touch.active = it })"), "{code}");
    let runtime = include_str!("../templates/BernRuntime.kt");
    assert!(runtime.contains("val touch: Boolean get() = BernHost.touch"));
    assert!(
        runtime.contains("hasSystemFeature(android.content.pm.PackageManager.FEATURE_TOUCHSCREEN)")
    );
}

#[test]
fn bern_row_folds_leading_words_and_marks_yielding_items() {
    let dir = std::env::temp_dir().join("bern-compose-row-shrinking-test");
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn trailing_time(app: stage::Client) -> impl View {
    ui! {
        Text(content: tr! { "en" => "{n}" ; n: app.count }, style: caption, lines: 1)
    }
}

#[component]
pub fn stretch_slider(app: stage::Client) -> impl View {
    ui! {
        Slider(id: progress, label: tr! { "en" => "Progress" }, label_hidden: true, current: app.count, min: 0, max: 10) => app.add()
    }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Row(gap: 12, align: center) {
                    Column(gap: 4) {
                        Row(gap: 8, align: center) {
                            if app.count > 0 {
                                Row(gap: 8, align: center) {
                                    Text(content: tr! { "en" => "Primary Title" }, lines: 1)
                                    Text(content: tr! { "en" => "Secondary Subtitle" }, lines: 1)
                                }
                            } else {
                                Text(content: tr! { "en" => "Idle" }, lines: 1)
                            }
                            Spacer
                            IconButton(id: fav, icon: "heart", prominence: plain, label: tr! { "en" => "Favorite" }) => app.add()
                            trailing_time(app: app)
                        }
                        stretch_slider(app: app)
                    }
                }
            }
        }
    }
}
"#;
    let (_, compiled) = stage_project(&dir, ui);
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);
    // Outer column around a spaced row and a slider component stretches in its row.
    assert!(
        kotlin.contains(
            "Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4f.dp)"
        ),
        "{kotlin}"
    );
    // Exhaustive conditional leading words fold the spacer into a weighted box.
    assert!(kotlin.contains("Box(Modifier.weight(1f)) {"), "{kotlin}");
    assert!(!kotlin.contains("bernRowSpacer()"), "{kotlin}");
    // Sibling texts inside the inner `BernRow` mark themselves as yielding, while
    // `IconButton` stays firm and the trailing text component is marked yielding.
    assert!(kotlin.contains("BernRow("), "{kotlin}");
    let scene = include_str!("../templates/BernScene.kt");
    let row_body = scene
        .split_once("fun BernRow(")
        .expect("BernRow in BernScene.kt")
        .1;
    assert!(
        row_body
            .contains("val offered = if (unweightedIdeal > room.toLong()) bernOfferUnweighted("),
        "BernRow must not cap unweighted children to their intrinsic width when they fit:\n{row_body}"
    );
    assert!(
        row_body.contains("(left - reservedAfter).coerceIn(0, left)"),
        "BernRow must reserve later unweighted children's natural widths when measuring:\n{row_body}"
    );
    assert!(
        kotlin
            .contains("Box(Modifier.bernRowYields(ellipsizes = true)) { AppView_trailing_time() }"),
        "{kotlin}"
    );
    let _ = std::fs::remove_dir_all(&dir);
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
                    Row {
                        Stack {
                            TextInput(id: note, label: tr! { "en" => "Note" }, value: draft.note)
                            DoubleTap => app.add()
                            ContextMenu {
                                MenuItem(id: again, label: tr! { "en" => "Again" }) => app.add()
                            }
                            WheelUp => app.add()
                            WheelDown => app.add()
                        }
                        Slider(id: level, label: tr! { "en" => "Level" }, value: draft.level, hover: draft.hover, min: 0, max: 1) {
                            WheelUp => app.add()
                        }
                    }
                    Button(id: wheel, label: tr! { "en" => "Wheel" }) {
                        WheelDown => app.add()
                    } => app.add()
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

#[test]
fn pointer_events_slider_hover_and_player_state() {
    let dir = workspace().join("target/bern-test/compose-pointer-events");
    let ui = POINTER_UI.replace(
        "pub hover: Option<f64>,",
        "pub hover: Option<f64>,\n    pub note: String,",
    );
    let (config, compiled) = stage_project(&dir, &ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);
    // The video's events stand around it; its menu item is a control too.
    assert!(
        kotlin.contains("BernControl(\"main.replay\", \"button\""),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernPointerEvents(Modifier, onDoubleTap = { BernMedia.command(BernMediaCommand.Pause, \"preview\", bernWindow.id) }, onWheelUp = { BernMedia.setVolume(\"preview\", 1.0, bernWindow.id) }, onWheelDown = { BernMedia.setVolume(\"preview\", 0.0, bernWindow.id) }, menu = { dismiss ->"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("{ dismiss(); BernMedia.seek(\"preview\", 0L, bernWindow.id) }"),
        "{kotlin}"
    );
    let video = kotlin.find("BernVideo(").unwrap();
    let wrapper = kotlin
        .find("BernPointerEvents(Modifier, onDoubleTap")
        .unwrap();
    assert!(wrapper < video, "{kotlin}");
    // The box around a stack takes the share of the row the stack would.
    assert!(
        kotlin.contains("BernPointerEvents(Modifier.weight(1f), onDoubleTap = { BernEngine.add(bernWindow) }, onWheelUp = { BernEngine.add(bernWindow) }, onWheelDown = { BernEngine.add(bernWindow) }, menu = { dismiss ->"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("Box(Modifier, contentAlignment = Alignment.Center) {"),
        "{kotlin}"
    );
    // A slider in a row too, with where the pointer hovers.
    assert!(
        kotlin.contains(
            "BernPointerEvents(Modifier.weight(1f), onWheelUp = { BernEngine.add(bernWindow) }) {"
        ),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("modifier = Modifier.testTag(\"main.level\"), onHover = { it: Double? -> session_Draft.hover = it })"),
        "{kotlin}"
    );
    // A button takes its wheel on itself, beside its own action.
    assert!(
        kotlin.contains(".testTag(\"main.wheel\").bernWheel(null, { BernEngine.add(bernWindow) })) { BernEngine.add(bernWindow) }"),
        "{kotlin}"
    );
    // Events are not content.
    for event in ["DoubleTap", "WheelUp", "WheelDown", "ContextMenu"] {
        assert!(
            !kotlin.contains(&format!("unsupported {event}")),
            "{kotlin}"
        );
    }
    assert!(!kotlin.contains("BernContentButton("), "{kotlin}");
    // Player state is read from the media state.
    assert!(
        kotlin.contains("BernProgress((BernMedia.fields(\"preview\").progress).toDouble()"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("if (BernMedia.fields(\"preview\").playing) {"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernMedia.fields(\"preview\").positionMs"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("BernMedia.fields(\"preview\").duration"),
        "{kotlin}"
    );
    // A watch keeps the taps and menus, without a wheel or hovering.
    let watch = bern_backend_compose::Generator::new(&compiled.app.on_watch())
        .with_watch(true)
        .generate("dev.bern.stage", 0);
    assert!(
        watch.contains("BernPointerEvents(Modifier, onDoubleTap = {"),
        "{watch}"
    );
    assert!(!watch.contains("onWheelUp"), "{watch}");
    assert!(!watch.contains("bernWheel("), "{watch}");
    assert!(!watch.contains("onHover"), "{watch}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hover_state_and_button_window_drag_generate_in_compose() {
    let dir = workspace().join("target/bern-test/compose-hover-state-drag");
    let ui = r#"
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
                        Button(id: drag_btn, label: tr! { "en" => "Drag" }, window_drag: true) {
                            Hover(hovered: draft.zone_hovered)
                            DoubleTap => app.add()
                        } => app.add()
                    }
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);
    assert!(
        kotlin.contains(
            "onHoveredChange = { hovered: Boolean -> session_Draft.zoneHovered = hovered }"
        ),
        "{kotlin}"
    );
    assert!(
        kotlin.contains("onHover = { BernEngine.add(bernWindow) }, hoverDelay = 0.4, onHoveredChange = { hovered: Boolean -> session_Draft.comboHovered = hovered }"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains(".bernHover(null, onHoveredChange = { hovered: Boolean -> session_Draft.zoneHovered = hovered })"),
        "{kotlin}"
    );
    let watch = bern_backend_compose::Generator::new(&compiled.app.on_watch())
        .with_watch(true)
        .generate("dev.bern.stage", 0);
    assert!(!watch.contains("onHoveredChange"), "{watch}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pointer_runtime_takes_no_room_and_lets_taps_through() {
    let features = include_str!("../templates/BernFeatures.kt");
    let views = include_str!("../templates/BernViews.kt");
    let wear = include_str!("../templates/wear/BernWearPanels.kt");
    let media = include_str!("../templates/BernMedia.kt");
    let body = |source: &'static str, name: &str| {
        let start = source.find(name).unwrap_or_else(|| panic!("{name}"));
        let rest = &source[start..];
        &rest[..rest.find("\n}\n").unwrap()]
    };
    let layout = body(features, "fun BernPointerBox(");
    assert!(layout.contains("it.measure(constraints)"), "{layout}");
    let taps = body(features, "fun Modifier.bernDoubleTapThrough(");
    assert!(taps.contains("PointerEventPass.Main"), "{taps}");
    assert!(!taps.contains("detectTapGestures"), "{taps}");
    assert_eq!(taps.matches(".consume()").count(), 1, "{taps}");
    let wheel = body(features, "fun Modifier.bernWheel(");
    assert!(wheel.contains("PointerEventType.Scroll"), "{wheel}");
    assert!(wheel.contains("change.scrollDelta.y"), "{wheel}");
    assert!(wheel.contains("change.consume()"), "{wheel}");
    let hover = body(features, "fun Modifier.bernSliderHover(");
    assert!(hover.contains("PointerType.Touch"), "{hover}");
    assert!(
        hover.contains("PointerEventType.Exit -> put(null)"),
        "{hover}"
    );
    assert!(hover.contains("if (rtl) 1.0 - along else along"), "{hover}");
    assert!(body(views, "fun BernPointerEvents(").contains("DropdownMenu("));
    assert!(body(wear, "fun BernPointerEvents(").contains("BernWearDialog("));
    let fields = body(media, "class BernPlayerFields(");
    for field in [
        "val position: Double",
        "val duration: Double",
        "val progress: Double",
        "val positionMs: Long",
        "val durationMs: Long?",
        "val playing: Boolean",
        "val paused: Boolean",
        "val buffering: Boolean",
        "val ended: Boolean",
        "val failed: Boolean",
        "val seekable: Boolean",
        "val volume: Double get() = state?.volume ?: 1.0",
        "val muted: Boolean",
    ] {
        assert!(fields.contains(field), "{field}");
    }
}

#[test]
fn effects_box_lifts_row_weight_out_of_box_scope() {
    let dir = workspace().join("target/bern-test/compose-effects-flex");
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
    pub level: f64,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, initial: open, title: tr! { "en" => "Effects" }) {
                Column(gap: 8) {
                    Row(gap: 8) {
                        Button(id: wide_row, label: tr! { "en" => "Open" }, glow: 1.0, glow_opacity: 0.3) {
                            Row {
                                Text(content: tr! { "en" => "Item" })
                                Spacer()
                            }
                        } => app.add()
                        Button(id: action, label: tr! { "en" => "Mark" }) => app.add()
                    }
                    Row(gap: 8) {
                        TextInput(id: field, label: tr! { "en" => "Name" }, value: draft.query, glow: 1.0)
                        Button(id: submit, label: tr! { "en" => "Go" }) => app.add()
                    }
                    Row(gap: 8) {
                        Slider(id: vol, label: tr! { "en" => "Volume" }, value: draft.level, min: 0, max: 1, glow: 1.0)
                        Button(id: mute, label: tr! { "en" => "Mute" }) => app.add()
                    }
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);
    // The effects Box takes the row's `.weight(1f)` and propagates tight width
    // constraints down so the inner control never calls `RowScope.weight` inside `BoxScope`.
    assert!(
        kotlin.contains(
            "Box(Modifier.weight(1f).bernGlow(1f, 0.3f, 0f), propagateMinConstraints = true) {"
        ),
        "{kotlin}"
    );
    assert!(
        kotlin.contains(
            "Box(Modifier.weight(1f).bernGlow(1f, 0.4f, 0f), propagateMinConstraints = true) {"
        ),
        "{kotlin}"
    );
    for control in ["BernContentButton(", "BernTextInput(", "BernSlider("] {
        let line = kotlin
            .lines()
            .find(|line| line.contains(control))
            .unwrap_or_else(|| panic!("missing {control}:\n{kotlin}"));
        assert!(
            !line.contains(".weight(1f)"),
            "{control} must not emit `.weight(1f)` inside an effects Box: {line}"
        );
    }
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
                            Shortcut(key: "right", enabled: app.active, quiet: true) => app.toggle()
                            Shortcut(key: "space", quiet: false) => app.toggle()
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
    let dir = std::env::temp_dir().join(format!(
        "bern-compose-controls-sidebar-{}",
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
        "[app]\nid = \"controls\"\nbundle_id = \"dev.bern.controls\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Controls\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"controls-protocol\"\nsource = \"controls-protocol/src/lib.rs\"\n[engine]\npackage = \"controls-core\"\ntype = \"controls_core::Engine\"\n[ui]\npackage = \"controls-ui\"\nsources = [\"controls-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.controls", 0);
    for expected in [
        "collapsed = session_Draft.collapsed",
        "onCollapsed = { session_Draft.collapsed = it }",
        ".bernOpacity((BernEngine.amount).toFloat(), BernMotion(0.45, 1.0))",
        "checked = BernEngine.active",
        "shape = BernShape(true, 32f.dp)",
        "color = BernColor.Role(\"status.success\")",
        "color = BernColor.Role(\"status.error\")",
        "BernShortcut(\"right\", { BernEngine.active }, quiet = true) {",
        "BernShortcut(\"space\", { true }) {",
        "saturation = bernFloat((BernEngine.amount).toFloat(), BernMotion(0.45, 1.0))",
        "detailFooter = {",
    ] {
        assert!(kotlin.contains(expected), "missing `{expected}`:\n{kotlin}");
    }
    assert_eq!(
        kotlin.matches(".bernOpacity(").count(),
        1,
        "Marquee owns its opacity:\n{kotlin}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn player_controls_and_app_icons_generate_for_compose() {
    let protocol = r#"
#[bern::protocol(namespace = "player_compose", version = 1)]
pub mod player_compose {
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
use player_compose_proto::player_compose::{self, Mode};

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
    pub mode: Mode,
}

#[component]
pub fn app(app: player_compose::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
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
                        NativeView(id: canvas, label: tr! { "en" => "Canvas" }, compose: "canvas.kt") {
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
    let native_kt = r#"
@androidx.compose.runtime.Composable
fun CanvasNativeView(props: CanvasNativeProps, actions: CanvasNativeActions, theme: BernNativeTheme) {}
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 3l14 9-14 9V3z" fill="currentColor"/></svg>"#;
    let dir = std::env::temp_dir().join(format!(
        "bern-compose-player-controls-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("player-compose-proto", protocol),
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
    std::fs::write(dir.join("player-ui/src/canvas.kt"), native_kt).unwrap();
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/custom.svg"), svg).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"player\"\nbundle_id = \"dev.bern.player\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Player\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"player-compose-proto\"\nsource = \"player-compose-proto/src/lib.rs\"\n[engine]\npackage = \"player-core\"\ntype = \"player_core::Engine\"\n[ui]\npackage = \"player-ui\"\nsources = [\"player-ui/src/lib.rs\"]\nroot = \"app\"\n[resources]\npaths = [\"icons/custom.svg\"]\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let generated = files
        .iter()
        .find(|file| file.path.ends_with("BernGenerated.kt"))
        .expect("BernGenerated.kt");
    let kotlin = String::from_utf8(generated.contents.clone()).unwrap();
    let views = files
        .iter()
        .find(|file| file.path.ends_with("BernViews.kt"))
        .expect("BernViews.kt");
    let views_src = String::from_utf8(views.contents.clone()).unwrap();
    assert!(views_src.contains("\"icons/custom.svg\" ->"), "{views_src}");
    assert!(!views_src.contains("/*bern:app-icon-branches*/"));
    let native_file = files
        .iter()
        .find(|file| file.path.to_string_lossy().contains("native_main_canvas"))
        .expect("native_main_canvas kotlin file");
    let native_src = String::from_utf8(native_file.contents.clone()).unwrap();
    assert!(
        native_src.contains("val tags: List<String>"),
        "{native_src}"
    );
    for expected in [
        "hold = { it: Boolean -> session_Draft.boosting = it }, holdAfter = 0.35",
        "placement = \"above\"",
        "bold = true",
        "vertical = true",
        "style = BernStyles.switchBright",
        "tags = BernEngine.tags",
        "Box(Modifier.fillMaxSize())",
    ] {
        assert!(kotlin.contains(expected), "missing `{expected}`:\n{kotlin}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn image_placeholder_preblur_hover_lazy_row_and_priority_gate() {
    let dir = workspace().join("target/bern-test/compose-details-opt");
    let ui = r#"
use bern::prelude::*;
use stage_protocol::stage::{self, Route};

#[bern::session]
pub struct Draft {
    pub hovered: bool,
    pub blurred: f64,
    pub path: Vec<Route>,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Details" }, initial: open) {
                Navigation(id: nav, path: draft.path) {
                    Column(gap: 8) {
                        Image(source: app.poster, width: 180, height: 120, fit: cover) {
                            Skeleton(corner: 8)
                            Hover(delay: 0.25) => app.ping()
                        }
                        Image(source: app.poster, fit: cover, blur: 40)
                        Image(source: app.poster, width: 80, height: 80, blur: draft.blurred, animate: smooth)
                        NavLink(id: link, route: Route::Detail) {
                            Text(content: tr! { "en" => "Link" })
                            Hover => app.ping()
                        }
                        ScrollView(axis: horizontal) {
                            Row(gap: 12) {
                                ForEach(items: app.rows, key: id) |item| {
                                    Image(source: item.poster, width: 140, height: 200, fit: cover)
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
    let protocol = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    #[value]
    pub struct RowItem {
        pub id: i64,
        pub poster: MediaSource,
    }
    #[value]
    pub enum Route {
        Detail,
    }
    #[state]
    pub struct State {
        pub poster: MediaSource,
        pub rows: Vec<RowItem>,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("stage-protocol", protocol),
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
        "[app]\nid = \"stage\"\nbundle_id = \"dev.bern.stage\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Stage\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stage-protocol\"\nsource = \"stage-protocol/src/lib.rs\"\n[engine]\npackage = \"stage-core\"\ntype = \"stage_core::Engine\"\n[ui]\npackage = \"stage-ui\"\nsources = [\"stage-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let prepared = bern_target_api::svg::prepare(&styled, &android(&config));
    let kotlin = bern_backend_compose::Generator::new(&prepared).generate("dev.bern.stage", 0);
    // 1. Placeholder trailing lambda on Image, plus stale-while-revalidate retention in template.
    assert!(
        kotlin.contains("BernImageURL((BernEngine.poster).url, null, 180f.dp, 120f.dp, ContentScale.Crop, twice = true) {\n"),
        "{kotlin}"
    );
    let compose_features = include_str!("../templates/BernFeatures.kt");
    assert!(!compose_features.contains("var picture by remember(url)"));
    assert!(compose_features.contains("var picture by remember { mutableStateOf(syncCached) }"));
    assert!(compose_features.contains("android.util.LruCache<String, Float>(512)"));
    assert!(
        kotlin.contains("BernSkeleton(corner = 8f.dp, baseOpacity = 0.07f)"),
        "{kotlin}"
    );
    // 2. Static preblur skips Modifier.bernBlur and passes blur parameter; animated blur keeps Modifier.bernBlur.
    assert!(kotlin.contains("blur = 40f)"), "{kotlin}");
    assert!(!kotlin.contains(".bernBlur(40f.dp"), "{kotlin}");
    assert!(
        kotlin.contains(
            ".bernBlur(bernLength((session_Draft.blurred).toFloat().coerceAtLeast(0f).dp"
        ),
        "{kotlin}"
    );
    // 3. Hover(delay:) generates onHover and hoverDelay; watch drops them.
    assert!(
        kotlin.contains("onHover = { BernEngine.ping(bernWindow) }, hoverDelay = 0.25) {"),
        "{kotlin}"
    );
    assert!(
        kotlin
            .contains("BernPointerEvents(Modifier, onHover = { BernEngine.ping(bernWindow) }) {\n"),
        "{kotlin}"
    );
    assert!(!kotlin.contains("unsupported Hover"), "{kotlin}");
    let watch = bern_backend_compose::Generator::new(&compiled.app.on_watch())
        .with_watch(true)
        .generate("dev.bern.stage", 0);
    assert!(!watch.contains("onHover ="), "{watch}");
    assert!(!watch.contains("hoverDelay ="), "{watch}");
    // 4. Horizontal scroll view emits BernScrollRow and lazy row emits BernLazyRow.
    assert!(
        kotlin.contains("BernScrollRow(Modifier, rememberScrollState(), gap = 8.dp) {"),
        "{kotlin}"
    );
    assert!(
        kotlin.contains(
            "BernLazyRow(BernEngine.rows, key = { item -> BernKey.of(item.id) }, gap = 12f.dp"
        ),
        "{kotlin}"
    );
    // 5. Runtime templates implement fade-in, boxBlur3Pass, bernHover, BernLazyRow, PriorityGate.
    let features = include_str!("../templates/BernFeatures.kt");
    for symbol in [
        "var picture by remember { mutableStateOf(syncCached) }",
        "val hadPicture = picture != null",
        "alpha.animateTo(1f, tween(250))",
        "boxBlur3Pass(",
        "fun Modifier.bernHover(",
        "LocalBernHorizontalViewport",
        "fun <T> BernLazyRow(",
        "private class PriorityGate(",
        "downloadGate.promote(url, priority)",
        "BernPictures.Priority.HIGH",
    ] {
        assert!(
            features.contains(symbol),
            "BernFeatures.kt missing `{symbol}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scroll_view_page_wheel_and_drag_scroll_generate_clean_kotlin() {
    let dir = std::env::temp_dir().join(format!(
        "bern-compose-scroll-page-wheel-drag-{}",
        std::process::id()
    ));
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
                Column(gap: 8) {
                    Button(id: next_page, label: tr! { "en" => "Next" }) => draft.page.add(1)
                    ScrollView(
                        axis: horizontal,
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
                    ScrollView(axis: horizontal, page: draft.page) {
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
    let protocol = r#"
#[bern::protocol(namespace = "shelf", version = 1)]
pub mod shelf {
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
        "[app]\nid = \"shelf\"\nbundle_id = \"dev.bern.shelf\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Shelf\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"shelf-protocol\"\nsource = \"shelf-protocol/src/lib.rs\"\n[engine]\npackage = \"shelf-core\"\ntype = \"shelf_core::Engine\"\n[ui]\npackage = \"shelf-ui\"\nsources = [\"shelf-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let prepared = bern_target_api::svg::prepare(&styled, &android(&config));
    let kotlin = bern_backend_compose::Generator::new(&prepared).generate("dev.bern.shelf", 0);
    assert!(kotlin.contains("page = session_Draft.page"), "{kotlin}");
    assert!(kotlin.contains("session_Draft.page += 1L"), "{kotlin}");
    assert!(
        kotlin.matches("BernScroll(true,").count() == 2,
        "page-only ScrollView should also lower to BernScroll:\n{kotlin}"
    );
    let features = include_str!("../templates/BernFeatures.kt");
    for symbol in [
        "fun pageTarget(delta: Long, pendingTargetOffset: Float? = null)",
        "page: Long? = null,",
        "LaunchedEffect(page)",
    ] {
        assert!(
            features.contains(symbol),
            "BernFeatures.kt missing `{symbol}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_palette_generates_for_android_and_wearos() {
    let dir = workspace().join("target/bern-test/compose-runtime-palette");
    let protocol = r#"
#[bern::protocol(namespace = "theme_demo", version = 1)]
pub mod theme_demo {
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
use theme_demo_protocol::theme_demo;

style! {
    Stack.panel {
        background: surface.panel,
        border: border(control.border, width: 1),
        corner: 12,
    }
    Button.action {
        background: fill.subtle,
        foreground: text.primary,
        hover: background(fill.strong),
        pressed: background(surface.raised),
        disabled: background(disabled.surface) + foreground(disabled.foreground),
    }
}

#[component]
pub fn app(app: theme_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, palette: app.palette) {
            Window(id: main, title: tr! { "en" => "Palette" }, initial: open) {
                Stack(variant: panel) {
                    Column(gap: 8) {
                        Button(id: ping, label: tr! { "en" => "Ping" }, variant: action) => app.ping()
                        NativeView(id: preview, label: tr! { "en" => "Preview" }, compose: "preview.kt") {
                            NativeAction(id: tap, label: tr! { "en" => "Tap" }) => app.ping()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let native_kt = r#"
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

@Composable
fun NativeContent(props: Props, actions: Actions, theme: Theme) {
    Box(Modifier.background(theme.role("surface.panel")))
}
"#;
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("theme-demo-protocol", protocol),
        ("theme-ui", ui),
        ("theme-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(dir.join("theme-ui/src/preview.kt"), native_kt).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"theme_demo\"\nbundle_id = \"dev.bern.themedemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Theme Demo\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"theme-demo-protocol\"\nsource = \"theme-demo-protocol/src/lib.rs\"\n[engine]\npackage = \"theme-core\"\ntype = \"theme_core::Engine\"\n[ui]\npackage = \"theme-ui\"\nsources = [\"theme-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n[targets.wearos]\nplatform = \"wearos\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();

    let android_target = android(&config);
    let problems = ComposeAndroid.check(&compiled.app, &android_target);
    assert!(problems.is_empty(), "android check failed: {problems:?}");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();
    let generated = String::from_utf8(
        files
            .iter()
            .find(|f| f.path.ends_with("BernGenerated.kt"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        generated.contains("BernThemeChoice(null, null, BernEngine.palette)"),
        "expected palette binding in BernThemeChoice:\n{generated}"
    );
    assert!(
        generated.contains("palette = _bernNativePal,"),
        "expected NativeView theme palette forwarding:\n{generated}"
    );
    let native_src = String::from_utf8(
        files
            .iter()
            .find(|f| f.path.to_string_lossy().contains("native_main_preview"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(
        native_src.contains("fun role(name: String): Color = palette?.role(name)"),
        "expected Theme.role in Compose NativeView:\n{native_src}"
    );
    let features = String::from_utf8(
        files
            .iter()
            .find(|f| f.path.ends_with("BernFeatures.kt"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(features.contains("object BernRuntimePalette"));
    assert!(features.contains("BernRuntimePalette.update(palette)"));
    assert!(features.contains("bernApplyPaletteScheme("));

    let wear_target = config
        .targets
        .iter()
        .find(|t| t.platform == "wearos")
        .unwrap()
        .clone();
    let wear_problems = bern_backend_compose::ComposeWearos.check(&compiled.app, &wear_target);
    assert!(
        wear_problems.is_empty(),
        "wear check failed: {wear_problems:?}"
    );
    let mut wear_ctx = context(&config, &compiled);
    wear_ctx.target = wear_target;
    let wear_files = bern_backend_compose::ComposeWearos
        .generate(&compiled.app, &wear_ctx)
        .unwrap();
    let wear_root = String::from_utf8(
        wear_files
            .iter()
            .find(|f| f.path.ends_with("BernWearRoot.kt"))
            .unwrap()
            .contents
            .clone(),
    )
    .unwrap();
    assert!(wear_root.contains("val paletteRoles = BernRuntimePalette.roles"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_handles_local_http_platform_requests() {
    let runtime = include_str!("../templates/BernRuntime.kt");
    for expected in [
        r#""can_open_local_http" ->"#,
        r#""open_local_http" ->"#,
        "private fun localHttpIntent(url: String)",
        r#"host == "127.0.0.1" || host == "localhost" || host == "::1" || host == "[::1]""#,
    ] {
        assert!(
            runtime.contains(expected),
            "BernRuntime.kt should contain `{expected}`"
        );
    }
}

#[test]
fn runtime_handles_external_files_dir_platform_request() {
    let runtime = include_str!("../templates/BernRuntime.kt");
    assert!(
        runtime.contains(r#""external_files_dir" -> BernFiles.externalFilesDir(application)"#),
        "BernRuntime.kt should dispatch external_files_dir to BernFiles.externalFilesDir"
    );

    let features = include_str!("../templates/BernFeatures.kt");
    for expected in [
        "fun externalFilesDir(context: Context): String",
        "context.getExternalFilesDir(null)",
        "android.os.Environment.getExternalStorageState(dir)",
        "android.os.Environment.MEDIA_MOUNTED",
    ] {
        assert!(
            features.contains(expected),
            "BernFeatures.kt should contain `{expected}`"
        );
    }
}

#[test]
fn nested_columns_components_conditions_and_appear_stacks_preserve_scroll_height() {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"));
    let dir = target.join(format!(
        "bern-test/compose-scroll-chain-{}",
        std::process::id()
    ));
    let protocol = r#"
#[bern::protocol(namespace = "nested", version = 1)]
pub mod nested {
    use bern::prelude::*;
    #[value]
    pub enum SectionTab { First, Second }
    #[state]
    pub struct State {
        pub ready: bool,
        pub tab: SectionTab,
        pub refreshing: bool,
    }
    #[commands]
    pub trait Commands {
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: nested::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, initial: open, title: tr! { "en" => "Nested Scroll" }) {
                Stack(appear: fade) {
                    Column(gap: 8) {
                        Text(content: tr! { "en" => "Header" })
                        outer_section(app: app)
                        Text(content: tr! { "en" => "Footer" })
                    }
                }
            }
            Window(id: direct, title: tr! { "en" => "Direct" }) {
                Column(gap: 8) {
                    Text(content: tr! { "en" => "Direct Header" })
                    Column(gap: 4) {
                        Text(content: tr! { "en" => "Subheader" })
                        ScrollView {
                            Text(content: tr! { "en" => "Direct Scroll Body" })
                        }
                    }
                    Refreshable(id: pull_list, refreshing: app.refreshing) {
                        ScrollView {
                            Text(content: tr! { "en" => "Pull Body" })
                        }
                    } => app.refresh()
                    ScrollView(appear: fade) {
                        Text(content: tr! { "en" => "Appear Scroll Body" })
                    }
                    if app.ready {
                        Column(gap: 4, appear: fade) {
                            Text(content: tr! { "en" => "Animated Header" })
                            ScrollView {
                                Text(content: tr! { "en" => "Animated Body" })
                            }
                        }
                    } else {
                        Text(content: tr! { "en" => "Idle" })
                    }
                }
            }
        }
    }
}

#[component]
pub fn outer_section(app: nested::Client) -> impl View {
    ui! {
        if app.ready {
            Column(gap: 6) {
                Text(content: tr! { "en" => "Tabs" })
                tab_body(app: app)
            }
        } else {
            Text(content: tr! { "en" => "Loading" })
        }
    }
}

#[component]
pub fn tab_body(app: nested::Client) -> impl View {
    ui! {
        match app.tab {
            SectionTab::First => {
                ScrollView {
                    Text(content: tr! { "en" => "Tab First List" })
                }
            }
            SectionTab::Second => {
                ScrollView {
                    Text(content: tr! { "en" => "Tab Second List" })
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project_with(&dir, protocol, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.nested", 0);

    // Window 0: Stack(appear: fade) lifts its vertical flex onto BernAppear and keeps
    // Stack + outer Column filling height in Scope::Other, then passes LocalBernFlex to outer_section.
    let win0 = kotlin
        .split("fun BernWindow0()")
        .nth(1)
        .unwrap()
        .split("fun BernWindow1()")
        .next()
        .unwrap();
    assert!(
        win0.contains("BernAppear(BernTransition.Fade, BernMotion(0.45, 1.0), modifier = Modifier.bernFlexible().fillMaxHeight())"),
        "outer Stack(appear:) should lift vertical fill onto BernAppear:\n{win0}"
    );
    assert!(
        win0.contains(
            "Box(Modifier.bernFlexible().fillMaxHeight(), contentAlignment = Alignment.Center)"
        ),
        "Stack in Scope::Other around filling Column must fill height:\n{win0}"
    );
    assert!(
        win0.contains("Column(Modifier.bernFlexible(row = false).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(8f.dp)"),
        "outer Column inside Stack must fill height:\n{win0}"
    );
    assert!(
        win0.contains(
            "CompositionLocalProvider(LocalBernFlex provides this) { AppView_outer_section() }"
        ),
        "outer_section must receive outer Column's LocalBernFlex:\n{win0}"
    );

    // ComponentA (outer_section): inner Column inside if/else in Scope::Other takes outer Column's
    // weight via bernFlexible(row = false).fillMaxHeight() and passes its own LocalBernFlex to tab_body.
    let outer_section = kotlin
        .split("fun AppView_outer_section()")
        .nth(1)
        .unwrap()
        .split("/// Generated from")
        .next()
        .unwrap();
    assert!(
        outer_section.contains("Column(Modifier.bernFlexible(row = false).fillMaxHeight(), verticalArrangement = Arrangement.spacedBy(6f.dp)"),
        "inner Column inside component branch must take outer Column weight and fill height:\n{outer_section}"
    );
    assert!(
        outer_section.contains(
            "CompositionLocalProvider(LocalBernFlex provides this) { AppView_tab_body() }"
        ),
        "tab_body must receive inner Column's LocalBernFlex:\n{outer_section}"
    );

    // ComponentB (tab_body): ScrollView inside match takes inner Column's weight via bernFlexible().fillMaxHeight().
    let tab_body = kotlin
        .split("fun AppView_tab_body()")
        .nth(1)
        .unwrap()
        .split("// MARK: - Windows")
        .next()
        .unwrap();
    assert!(
        tab_body
            .contains("BernScrollColumn(Modifier.bernFlexible().fillMaxHeight().fillMaxWidth()"),
        "ScrollView inside match must take flexible height:\n{tab_body}"
    );

    // Window 1: direct nested Column, Refreshable, ScrollView(appear:), and animated_if all take `.weight(1f)`.
    let win1 = kotlin.split("fun BernWindow1()").nth(1).unwrap();
    assert!(
        win1.contains(
            "Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4f.dp)"
        ),
        "direct nested Column holding ScrollView must take .weight(1f):\n{win1}"
    );
    assert!(
        win1.contains("BernRefreshable(target = \"direct.pull_list\", refreshing = BernEngine.refreshing, onRefresh = { BernEngine.refresh(bernWindow) }, modifier = Modifier.weight(1f))"),
        "Refreshable holding ScrollView must take .weight(1f):\n{win1}"
    );
    assert!(
        win1.contains(
            "BernAppear(BernTransition.Fade, BernMotion(0.45, 1.0), modifier = Modifier.weight(1f))"
        ),
        "ScrollView(appear:) must lift .weight(1f) onto BernAppear:\n{win1}"
    );
    assert!(
        win1.contains("AnimatedContent(\n                        targetState = bernBranch,\n                        modifier = Modifier.weight(1f),"),
        "animated_if holding a filling Column must lift .weight(1f) onto AnimatedContent:\n{win1}"
    );
    assert!(
        win1.contains("CompositionLocalProvider(LocalBernVisibility provides this, LocalBernFlex provides null)"),
        "AnimatedContent must clear outer LocalBernFlex:\n{win1}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn plain_auto_sized_columns_and_horizontal_scrolls_are_not_stretched() {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"));
    let dir = target.join(format!(
        "bern-test/compose-auto-column-{}",
        std::process::id()
    ));
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, initial: open, title: tr! { "en" => "Cards" }) {
                Column(gap: 12) {
                    plain_card()
                    Column(gap: 4) {
                        Text(content: tr! { "en" => "Inline Card Title" })
                        Text(content: tr! { "en" => "Inline Card Body" })
                    }
                    Column(gap: 6) {
                        Text(content: tr! { "en" => "Horizontal Strip" })
                        ScrollView(axis: horizontal) {
                            Row(gap: 8) {
                                Text(content: tr! { "en" => "Chip A" })
                                Text(content: tr! { "en" => "Chip B" })
                            }
                        }
                    }
                    Column(gap: 4, height: 180) {
                        ScrollView {
                            Text(content: tr! { "en" => "Bounded Box" })
                        }
                    }
                    ScrollView {
                        Column(gap: 8) {
                            plain_card()
                            Column(gap: 4) {
                                Text(content: tr! { "en" => "Inside Scroll" })
                                Spacer()
                                Text(content: tr! { "en" => "Bottom" })
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn plain_card() -> impl View {
    ui! {
        Column(gap: 4, padding: 12) {
            Text(content: tr! { "en" => "Card Heading" })
            Text(content: tr! { "en" => "Card Subtitle" })
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);

    // Component holding a plain auto-height Column must NOT get bernFlexible or fillMaxHeight.
    let card = kotlin
        .split("fun AppView_plain_card()")
        .nth(1)
        .unwrap()
        .split("// MARK: - Windows")
        .next()
        .unwrap();
    assert!(
        card.contains(
            "Column(Modifier.padding(12f.dp), verticalArrangement = Arrangement.spacedBy(4f.dp)"
        ),
        "plain auto-height Column must not be stretched:\n{card}"
    );
    assert!(!card.contains(".bernFlexible"), "{card}");
    assert!(!card.contains(".fillMaxHeight"), "{card}");
    assert!(!card.contains(".weight("), "{card}");

    let win = kotlin.split("fun BernWindow0()").nth(1).unwrap();
    // Plain inline card Column and horizontal-scroll Column must stay auto-sized.
    assert!(
        win.contains("Column(Modifier, verticalArrangement = Arrangement.spacedBy(4f.dp), horizontalAlignment = Alignment.Start) {\n                    BernText(BernText.string(\"app.0.0.0.1.0.content\")"),
        "plain inline Column must not take .weight(1f):\n{win}"
    );
    assert!(
        win.contains("Column(Modifier, verticalArrangement = Arrangement.spacedBy(6f.dp), horizontalAlignment = Alignment.Start) {\n                    BernText(BernText.string(\"app.0.0.0.2.0.content\")"),
        "Column with horizontal ScrollView must not take .weight(1f):\n{win}"
    );
    // Explicitly height-sized Column keeps `.height(180f.dp)` without `.weight(1f)`.
    assert!(
        win.contains(
            "Column(Modifier.height(180f.dp), verticalArrangement = Arrangement.spacedBy(4f.dp)"
        ),
        "fixed-height Column must not take .weight(1f):\n{win}"
    );
    // Inside a vertical ScrollView, nested Columns and components must not receive ColumnScope weight or LocalBernFlex.
    let inside_scroll = win.split("BernScrollColumn(").nth(1).unwrap();
    assert!(
        !inside_scroll.contains("LocalBernFlex provides this"),
        "components inside vertical ScrollView must not receive LocalBernFlex:\n{inside_scroll}"
    );
    assert!(
        !inside_scroll.contains("Column(Modifier.weight(1f)"),
        "nested Columns inside vertical ScrollView must not take .weight(1f):\n{inside_scroll}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn split_pane_drag_uses_updated_state_and_incremental_ratio() {
    let views_kt = include_str!("../templates/BernViews.kt");
    assert!(
        views_kt.contains("import androidx.compose.runtime.rememberUpdatedState"),
        "BernViews.kt must import rememberUpdatedState"
    );
    let split_section = views_kt
        .split("fun BernSplitPane(")
        .nth(1)
        .and_then(|rest| rest.split("fun <T> BernReorderable(").next())
        .expect("BernSplitPane section missing");
    for expected in [
        "val latestRatio by rememberUpdatedState(ratio)",
        "val latestWriteRatio by rememberUpdatedState(writeRatio)",
        "onDragStart = {",
        "latestWriteRatio(draggingRatio)",
    ] {
        assert!(
            split_section.contains(expected),
            "BernSplitPane missing `{expected}`"
        );
    }
}

#[test]
fn row_keeps_natural_width_for_spaced_containers_beside_spacers() {
    let dir = workspace().join("target/bern-test/compose-row-keeps");
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
}

#[component]
pub fn conditional_steps(app: stage::Client) -> impl View {
    ui! {
        Column(gap: 0) {
            if app.count > 0 {
                Column(gap: 8, align: center) {
                    Button(id: save_btn, label: tr! { "en" => "Save" }, prominence: prominent) => app.add()
                    Text(content: tr! { "en" => "Pick the saved picture" }, style: footnote)
                }
            } else {
                Row(gap: 16, align: center) {
                    Spacer
                    Label(title: tr! { "en" => "Open" }, icon: "iphone", style: caption)
                    Label(title: tr! { "en" => "Scan" }, icon: "qrcode", style: caption)
                    Spacer
                }
            }
        }
    }
}

#[component]
pub fn spaced_row_root(app: stage::Client) -> impl View {
    ui! {
        Row(gap: 12, align: center) {
            Spacer
            Text(content: tr! { "en" => "Centered row" })
            Spacer
        }
    }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, initial: open, title: tr! { "en" => "Demo" }) {
                Column(gap: 16) {
                    Row(padding_x: 20, padding_y: 24) {
                        Spacer
                        Column(gap: 20, align: center) {
                            Text(content: tr! { "en" => "Modal Title" }, style: title2)
                            conditional_steps(app: app)
                        }
                        Spacer
                    }
                    Row(gap: 8) {
                        Spacer
                        conditional_steps(app: app)
                        Spacer
                    }
                    Row(gap: 8) {
                        Spacer
                        spaced_row_root(app: app)
                        Spacer
                    }
                    Row(gap: 8) {
                        Spacer
                        Column(gap: 12, align: leading) {
                            TextInput(id: field, label: tr! { "en" => "Query" }, value: draft.query)
                            Row(gap: 8) {
                                Spacer
                                Text(content: tr! { "en" => "Hint" })
                                Spacer
                            }
                        }
                        Spacer
                    }
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin = bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stage", 0);

    let win = kotlin.split("fun BernWindow0()").nth(1).unwrap();
    assert!(
        win.contains(
            "Column(Modifier.weight(1f).bernRowKeeps(), verticalArrangement = Arrangement.spacedBy(20f.dp), horizontalAlignment = Alignment.CenterHorizontally)"
        ),
        "Column only filling through inner spacers must mark bernRowKeeps:\n{win}"
    );
    assert!(
        win.contains("Box(Modifier.weight(1f).bernRowKeeps()) { AppView_conditional_steps() }"),
        "Component only filling through inner spacers must mark bernRowKeeps:\n{win}"
    );
    assert!(
        win.contains("Spacer(Modifier.weight(1f).bernRowSpacer())"),
        "Row spacers must keep bernRowSpacer:\n{win}"
    );
    assert!(
        win.contains(
            "Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(12f.dp), horizontalAlignment = Alignment.Start)"
        ),
        "Column with self-filling TextInput must NOT mark bernRowKeeps:\n{win}"
    );

    let row_root = kotlin
        .split("fun AppView_spaced_row_root()")
        .nth(1)
        .unwrap()
        .split("// MARK: - Windows")
        .next()
        .unwrap();
    assert!(
        row_root.contains("BernRow(Modifier.bernFlexible(column = false, keeps = true)"),
        "Flex-root spaced Row component must pass keeps = true to bernFlexible:\n{row_root}"
    );

    let scene = include_str!("../templates/BernScene.kt");
    for expected in [
        "fun Modifier.bernFlexible(column: Boolean = true, row: Boolean = true, keeps: Boolean = false)",
        "fun Modifier.bernRowKeeps(): Modifier = this.then(BernRowKeepsModifier)",
        "private fun bernShareWeighted(",
        "val hasSpacer = (0 until n).any { data[it]?.spacer == true }",
        "if (hasSpacer && data[i]?.keeps == true)",
    ] {
        assert!(
            scene.contains(expected),
            "BernScene.kt missing `{expected}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_align_and_container_max_width_generate_for_compose_and_wear() {
    let dir = workspace().join("target/bern-test/compose-text-align-max-width");
    let protocol = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub items: Vec<Entry>,
        #[content]
        pub ruby: String,
        pub lit: f64,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
    pub limit: i64,
}

#[component]
pub fn capped_row_root(app: stage::Client) -> impl View {
    ui! {
        Row(max_width: 480, gap: 8) {
            Text(content: tr! { "en" => "Lead" })
            Spacer
            Text(content: tr! { "en" => "Tail" }, align: trailing)
        }
    }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, initial: open, title: tr! { "en" => "Layout" }) {
                Column(align: center, gap: 16) {
                    Column(max_width: 600, gap: 8) {
                        Text(content: tr! { "en" => "Default" })
                        Text(content: tr! { "en" => "Leading" }, align: leading)
                        Text(content: tr! { "en" => "Centered" }, align: center)
                        Text(content: tr! { "en" => "Trailing" }, align: trailing)
                        Text(content: tr! { "en" => "**Bold**" }, markdown: true, align: center)
                        Text(content: tr! { "en" => "Marked" }, mark: accent, align: trailing)
                        Text(content: tr! { "en" => "Ruby" }, ruby: app.ruby, align: center)
                        Text(content: tr! { "en" => "Lit" }, lit: app.lit, align: center)
                    }
                    Row(gap: 8) {
                        Spacer
                        Column(max_width: 560, gap: 8) {
                            TextInput(id: field, label: tr! { "en" => "Query" }, value: draft.query)
                        }
                        Spacer
                    }
                    Row(max_width: draft.limit, gap: 8) {
                        Text(content: tr! { "en" => "Dynamic" })
                    }
                    Row(max_width: 0, gap: 8) {
                        Text(content: tr! { "en" => "Uncapped" })
                    }
                    Row(gap: 8) {
                        Spacer
                        capped_row_root(app: app)
                        Spacer
                    }
                    ScrollView(axis: horizontal) {
                        Row(max_width: 440, gap: 8) {
                            ForEach(items: app.items, key: id) |entry| {
                                Column(width: 140) {
                                    Text(content: entry.title)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project_with(&dir, protocol, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    for watch in [false, true] {
        let kotlin = bern_backend_compose::Generator::new(&styled)
            .with_watch(watch)
            .generate("dev.bern.stage", 0);
        for expected in [
            "import androidx.compose.foundation.layout.widthIn",
            "import androidx.compose.ui.text.style.TextAlign",
            "import androidx.compose.ui.unit.Dp",
            ", bernTextStyle(\"body\"), Color.Unspecified)",
            "bernTextStyle(\"body\", textAlign = TextAlign.Start)",
            "bernTextStyle(\"body\", textAlign = TextAlign.Center)",
            "bernTextStyle(\"body\", textAlign = TextAlign.End)",
            "Column(Modifier.widthIn(max = 600f.dp), verticalArrangement = Arrangement.spacedBy(8f.dp), horizontalAlignment = Alignment.Start)",
            "Column(Modifier.weight(1f).bernRowMaxWidth(560f.dp).widthIn(max = 560f.dp), verticalArrangement = Arrangement.spacedBy(8f.dp), horizontalAlignment = Alignment.Start)",
            "BernRow(Modifier.widthIn(max = (session_Draft.limit).toFloat().coerceAtLeast(0f).dp.let { if (it.value.isFinite() && it > 0.dp) it else Dp.Unspecified }), gap = 8f.dp, verticalAlignment = Alignment.CenterVertically)",
            "BernRow(Modifier, gap = 8f.dp, verticalAlignment = Alignment.CenterVertically)",
            "BernRow(Modifier.bernFlexible(column = false, keeps = true).bernFlexibleMaxWidth(480f.dp).widthIn(max = 480f.dp), gap = 8f.dp, verticalAlignment = Alignment.CenterVertically)",
            "BernLazyRow(BernEngine.items, key = { entry -> BernKey.of(entry.id) }, gap = 8f.dp, verticalAlignment = Alignment.CenterVertically, modifier = Modifier.widthIn(max = 440f.dp))",
        ] {
            assert!(
                kotlin.contains(expected),
                "Compose (watch={watch}) generation lacks `{expected}`:\n{kotlin}"
            );
        }
        assert!(
            kotlin.lines().any(|line| line.contains("BernMarkdownText(")
                && line.contains("bernTextStyle(\"body\", textAlign = TextAlign.Center)")),
            "BernMarkdownText must receive textAlign:\n{kotlin}"
        );
        assert!(
            kotlin.lines().any(|line| line.contains("BernMarkedText(")
                && line.contains("bernTextStyle(\"body\", textAlign = TextAlign.End)")),
            "BernMarkedText must receive textAlign:\n{kotlin}"
        );
        assert!(
            kotlin.lines().any(|line| line.contains("BernRubyText(")
                && line.contains("bernTextStyle(\"body\", textAlign = TextAlign.Center)")
                && line.contains("ruby = BernEngine.ruby")),
            "BernRubyText must receive textAlign:\n{kotlin}"
        );
        assert!(
            kotlin.lines().any(|line| line.contains("BernText(")
                && line.contains("bernTextStyle(\"body\", textAlign = TextAlign.Center)")
                && line.contains("lit = { (BernEngine.lit).toDouble() }")),
            "Lit BernText must receive textAlign:\n{kotlin}"
        );
    }

    let scene = include_str!("../templates/BernScene.kt");
    for expected in [
        "textAlign: TextAlign = TextAlign.Unspecified",
        "fun Modifier.bernRowMaxWidth(max: Dp): Modifier",
        "fun Modifier.bernFlexibleMaxWidth(max: Dp): Modifier",
        "minWidth = if (d.fill && !capped) share else 0",
    ] {
        assert!(
            scene.contains(expected),
            "BernScene.kt missing `{expected}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scroll_view_scroll_to_and_scope_icon_generate_clean_kotlin() {
    let dir =
        std::env::temp_dir().join(format!("bern-compose-scroll-to-key-{}", std::process::id()));
    let ui = r#"
use bern::prelude::*;
use locate_protocol::locate;

#[bern::session]
pub struct Draft {
    pub target_id: i64,
    pub scroll_token: i64,
    pub restore: String,
}

#[component]
pub fn app(app: locate::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Locate" }, initial: open) {
                Column(gap: 8) {
                    IconButton(id: locate_btn, icon: "scope", label: tr! { "en" => "Locate" }) => draft.scroll_token.add(1)
                    ScrollView(
                        scroll_to: draft.target_id,
                        scroll_key: draft.scroll_token,
                        arrival: nudge,
                        anchor: 0.35,
                        restore_key: draft.restore,
                    ) {
                        Column(gap: 8) {
                            ForEach(items: app.rows, key: id) |row| {
                                Text(content: row.title)
                            }
                        }
                    }
                    ScrollView(scroll_to: 42, scroll_key: draft.scroll_token) {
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
    let protocol = r#"
#[bern::protocol(namespace = "locate", version = 1)]
pub mod locate {
    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub title: String,
    }
    #[state]
    pub struct State {
        pub rows: Vec<Entry>,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("locate-protocol", protocol),
        ("locate-ui", ui),
        ("locate-core", ""),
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
        "[app]\nid = \"locate\"\nbundle_id = \"dev.bern.locate\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Locate\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"locate-protocol\"\nsource = \"locate-protocol/src/lib.rs\"\n[engine]\npackage = \"locate-core\"\ntype = \"locate_core::Engine\"\n[ui]\npackage = \"locate-ui\"\nsources = [\"locate-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let prepared = bern_target_api::svg::prepare(&styled, &android(&config));
    let kotlin = bern_backend_compose::Generator::new(&prepared).generate("dev.bern.locate", 0);
    assert_eq!(
        kotlin
            .matches("BernScroll(false, null, null, null,")
            .count(),
        2,
        "both scroll_to ScrollViews should lower to BernScroll:\n{kotlin}"
    );
    for expected in [
        "anchor = 0.35f, restoreKey = session_Draft.restore, scrollTo = session_Draft.targetId, scrollKey = session_Draft.scrollToken",
        "scrollTo = 42L, scrollKey = session_Draft.scrollToken",
        "Modifier.bernScrollItem(row.id)",
        "\"scope\"",
    ] {
        assert!(
            kotlin.contains(expected),
            "Compose ScrollView scroll_to generation lacks `{expected}`:\n{kotlin}"
        );
    }
    let nudged_line = kotlin
        .lines()
        .find(|line| line.contains("scrollTo = session_Draft.targetId"))
        .expect("scroll_to BernScroll line");
    assert_eq!(
        nudged_line.matches("BernMotion(").count(),
        2,
        "scroll_to + arrival: nudge should pass both smooth and arrival motions:\n{nudged_line}"
    );
    let features = include_str!("../templates/BernFeatures.kt");
    for symbol in [
        "fun offsetAt(key: Any, atFraction: Float): Float?",
        "scrollTo: Any? = null,",
        "scrollKey: Any? = null,",
        "LaunchedEffect(scrollKey)",
    ] {
        assert!(
            features.contains(symbol),
            "BernFeatures.kt missing `{symbol}`"
        );
    }
    let views = include_str!("../templates/BernViews.kt");
    assert!(
        views.contains("private val myLocation by lazy"),
        "BernViews.kt missing `myLocation` icon definition"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn row_divider_marks_bern_row_divider() {
    let dir = workspace().join("target/bern-test/compose-row-divider");
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Column {
                    Row(gap: 6) {
                        Text(content: tr! { "en" => "Left" })
                        Divider
                        Text(content: tr! { "en" => "Right" })
                    }
                    Divider
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    for watch in [false, true] {
        let kotlin = bern_backend_compose::Generator::new(&styled)
            .with_watch(watch)
            .generate("dev.bern.stage", 0);
        assert!(
            kotlin.contains("VerticalDivider(Modifier.bernRowDivider())"),
            "Compose (watch={watch}) Row divider must apply bernRowDivider():\n{kotlin}"
        );
        assert!(
            kotlin.contains("HorizontalDivider()"),
            "Compose (watch={watch}) Column divider must remain HorizontalDivider():\n{kotlin}"
        );
    }

    let scene = include_str!("../templates/BernScene.kt");
    for expected in [
        "val divider: Boolean = false,",
        "fun Modifier.bernRowDivider(): Modifier",
        "minHeight = rowH, maxHeight = rowH",
    ] {
        assert!(
            scene.contains(expected),
            "BernScene.kt missing `{expected}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_streaming_generates_compose_and_markdown_bindings() {
    let dir = workspace().join("target/bern-test/compose-text-streaming");
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct StreamDraft {
    pub reply: String,
    pub live: bool,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: StreamDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stream" }, initial: open) {
                Column(gap: 6) {
                    Text(content: draft.reply, streaming: draft.live)
                    Text(content: draft.reply, markdown: true, streaming: draft.live)
                    Text(content: draft.reply, mark: accent, streaming: true)
                    Text(content: draft.reply, ruby: "[]", streaming: draft.live)
                    Text(content: tr! { "en" => "Static" })
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    for watch in [false, true] {
        let kotlin = bern_backend_compose::Generator::new(&styled)
            .with_watch(watch)
            .generate("dev.bern.stage", 0);
        assert!(
            kotlin.contains("BernText(BernText.text(session_StreamDraft.reply), bernTextStyle(\"body\"), Color.Unspecified, streaming = session_StreamDraft.live)"),
            "Compose (watch={watch}) streaming BernText mismatch:\n{kotlin}"
        );
        assert!(
            kotlin.contains("BernMarkdownText(BernText.text(session_StreamDraft.reply), bernTextStyle(\"body\"), Color.Unspecified, streaming = session_StreamDraft.live)"),
            "Compose (watch={watch}) streaming BernMarkdownText mismatch:\n{kotlin}"
        );
        assert!(
            kotlin.contains("BernMarkedText(BernText.text(session_StreamDraft.reply), bernTextStyle(\"body\"), Color.Unspecified, BernColor.Role(\"accent\"), streaming = true)"),
            "Compose (watch={watch}) streaming BernMarkedText mismatch:\n{kotlin}"
        );
        assert!(
            kotlin.contains("BernRubyText(BernText.text(session_StreamDraft.reply), bernTextStyle(\"body\"), Color.Unspecified, ruby = \"[]\", streaming = session_StreamDraft.live)"),
            "Compose (watch={watch}) streaming BernRubyText mismatch:\n{kotlin}"
        );
        let static_line = kotlin
            .lines()
            .find(|line| line.contains("BernText(BernText.string("))
            .expect("plain BernText line");
        assert!(
            !static_line.contains("streaming ="),
            "plain BernText must not emit streaming argument:\n{static_line}"
        );
    }

    let scene = include_str!("../templates/BernScene.kt");
    for expected in [
        "fun rememberBernStreamingText(",
        "val reduced = bernReduceMotion()",
        "LaunchedEffect(state.slicesVersion)",
        "withFrameNanos",
        "streaming: Boolean = false,",
    ] {
        assert!(
            scene.contains(expected),
            "BernScene.kt missing `{expected}`"
        );
    }
    let style = include_str!("../templates/BernStyle.kt");
    assert!(style.contains("streaming: Boolean = false,"));
    let views = include_str!("../templates/BernViews.kt");
    assert!(views.contains("streaming: Boolean = false,"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn window_drag_area_multi_instance_and_window_key_generate_for_compose_and_wear() {
    let dir = std::env::temp_dir().join("bern-compose-multi-window-drag-area");
    let ui = r#"
use bern::prelude::*;

#[session]
pub struct PanelDraft {
    pub auto_hide: bool,
    pub active_key: String,
}

#[component]
pub fn app(
    app: stage::Client,
    windows: AppWindows,
    #[session] draft: PanelDraft,
) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column(gap: 8) {
                    Button(id: open_keyed, label: tr! { "en" => "Open" }) => windows.tool.open(draft.active_key)
                    Button(id: activate_keyed, label: tr! { "en" => "Activate" }) => windows.tool.activate("inspector")
                    Button(id: activate_main, label: tr! { "en" => "Main" }) => windows.main.activate()
                }
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                role: utility,
                chrome: borderless,
                hide_on_deactivate: draft.auto_hide,
                multi: true
            ) {
                WindowDragArea {
                    Row(gap: 6) {
                        Text(content: window.key)
                        Switch(id: auto_hide, label: tr! { "en" => "Auto hide" }, value: draft.auto_hide)
                        Button(id: close_self, label: tr! { "en" => "Close" }) => windows.tool.close(window.key)
                    }
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    for watch in [false, true] {
        let kotlin = bern_backend_compose::Generator::new(&styled)
            .with_watch(watch)
            .generate("dev.bern.stage", 0);
        for expected in [
            "BernWindowDragArea {",
            "fun BernWindow0() {",
            "fun BernWindow1(windowKey: String = \"\") {",
            "BernWindowContext(1, \"tool\", false, listOf(App_PanelDraft()), key = windowKey)",
            "BernWindowKind(\"tool\", \"app.0.1.title\", false, isUtility = true, overlay = null, multi = true)",
            "BernWindowRoot(context, unified = true, borderless = true) {",
            "\"main\" -> BernWindow0()",
            "\"tool\" -> BernWindow1(windowKey)",
            "BernText.text(bernWindow.key)",
            "BernHost.open(\"tool\", session_PanelDraft.activeKey)",
            "BernHost.activate(\"tool\", \"inspector\")",
            "BernHost.activate(\"main\")",
            "BernHost.close(\"tool\", bernWindow.key)",
        ] {
            assert!(
                kotlin.contains(expected),
                "Compose (watch={watch}) missing `{expected}`:\n{kotlin}"
            );
        }
    }

    let runtime = include_str!("../templates/BernRuntime.kt");
    for expected in [
        "external fun windowOpenedKeyed(handle: Long, kind: Int, key: ByteArray): ByteArray",
        "val key: String = \"\",",
        "BernNative.windowOpenedKeyed(handle, context.kind, context.key.toByteArray(Charsets.UTF_8))",
        "fun open(kindID: String, key: String = \"\")",
        "fun activate(kindID: String, key: String = \"\")",
        "fun close(kindID: String, key: String = \"\")",
        "optionalTrailingKey(reader)",
        "val floatingWindows = mutableStateListOf<String>()",
        "fun BernFloatingWindowsOverlay(",
        "LocalBernFloatingWindowDrag",
    ] {
        assert!(
            runtime.contains(expected),
            "BernRuntime.kt missing `{expected}`"
        );
    }
    let views = include_str!("../templates/BernViews.kt");
    assert!(views.contains("fun BernWindowDragArea(content: @Composable () -> Unit)"));
    assert!(views.contains("LocalBernFloatingWindowDrag.current"));
    let wear_root = include_str!("../templates/wear/BernWearRoot.kt");
    assert!(
        wear_root.contains("fun BernVirtualHost(window: @Composable (String, String) -> Unit)")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runtime_templates_support_animated_webp() {
    let features = include_str!("../templates/BernFeatures.kt");
    for symbol in [
        "private fun isGifHeader(bytes: ByteArray, length: Int = bytes.size): Boolean",
        "private fun isAnimatedWebpHeader(bytes: ByteArray, length: Int = bytes.size): Boolean",
        "private fun isAnimatedHeader(bytes: ByteArray, length: Int = bytes.size): Boolean",
        "private fun isLocalAnimated(context: Context, uri: Uri, scheme: String): Boolean",
        "isAnimatedHeader(bytes)",
        "isLocalAnimated(context, uri, scheme)",
        "AnimatedImageDrawable",
    ] {
        assert!(
            features.contains(symbol),
            "BernFeatures.kt missing `{symbol}`"
        );
    }
}

#[test]
fn cursor_hidden_generates_modifier_and_declares_capability() {
    assert!(
        ComposeAndroid
            .descriptor()
            .motion
            .contains(&"cursor_hidden")
    );
    assert!(
        bern_backend_compose::ComposeWearos
            .descriptor()
            .motion
            .contains(&"cursor_hidden")
    );

    let dir =
        std::env::temp_dir().join(format!("bern-compose-cursor-hidden-{}", std::process::id()));
    let ui = r#"
use bern::prelude::*;

#[session]
pub struct CursorDraft {
    pub hide: bool,
}

#[component]
pub fn app(
    app: stage::Client,
    windows: AppWindows,
    #[session] draft: CursorDraft,
) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column(gap: 8) {
                    Text(content: tr! { "en" => "Visible" })
                    Text(content: tr! { "en" => "Hidden" }, cursor_hidden: draft.hide)
                }
            }
        }
    }
}
"#;
    let (config, compiled) = stage_project(&dir, ui);
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let kotlin = bern_backend_compose::Generator::new(&styled).generate("dev.bern.stage", 0);
    assert!(
        kotlin.contains(".bernCursorHidden(session_CursorDraft.hide)"),
        "expected .bernCursorHidden modifier:\n{kotlin}"
    );
    assert_eq!(
        kotlin.matches(".bernCursorHidden(").count(),
        1,
        "element without cursor_hidden must not emit .bernCursorHidden:\n{kotlin}"
    );

    let features = include_str!("../templates/BernFeatures.kt");
    for expected in [
        "import androidx.compose.ui.input.pointer.pointerHoverIcon",
        "fun Modifier.bernCursorHidden(hidden: Boolean): Modifier",
        "Build.VERSION.SDK_INT < Build.VERSION_CODES.N",
        "android.view.PointerIcon.TYPE_NULL",
        "androidx.compose.ui.input.pointer.PointerIcon(",
        "this.pointerHoverIcon(nullIcon, overrideDescendants = true)",
    ] {
        assert!(
            features.contains(expected),
            "BernFeatures.kt missing `{expected}`"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_view_multi_file_emits_companions_and_keeps_in_mirror() {
    use bern_target_api::{BuildStep, EjectEngine, EjectOptions};

    let dir = std::env::temp_dir().join(format!(
        "bern-compose-native-multi-file-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column(gap: 8) {
                    NativeView(
                        id: surface,
                        label: tr! { "en" => "Surface" },
                        compose: "surface.compose.kt"
                    ) {
                        NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.tap()
                    }
                    NativeView(
                        id: canvas,
                        label: tr! { "en" => "Canvas" },
                        compose: "canvas_dir/mod.compose.kt"
                    ) {
                        NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.tap()
                    }
                }
            }
        }
    }
}
"#;
    let protocol = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    use bern::prelude::*;
    #[state]
    pub struct State {
        pub active: bool,
    }
    #[commands]
    pub trait Commands {
        fn tap(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    for (package, source) in [
        ("stage-protocol", protocol),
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

[targets.android]
platform = "android"
"#,
    )
    .unwrap();

    let ui_src = dir.join("stage-ui/src");
    std::fs::create_dir_all(ui_src.join("surface.compose")).unwrap();
    std::fs::create_dir_all(ui_src.join("canvas_dir/sub")).unwrap();
    std::fs::write(
        ui_src.join("surface.compose.kt"),
        "import androidx.compose.runtime.Composable\n@Composable fun NativeContent(props: Props, actions: Actions, theme: Theme) { helperA() }\n",
    )
    .unwrap();
    std::fs::write(
        ui_src.join("surface.compose/HelperA.kt"),
        "package com.old.surface\nimport kotlin.math.abs\ninternal fun helperA(): Int = abs(-1)\n",
    )
    .unwrap();
    std::fs::write(
        ui_src.join("canvas_dir/mod.compose.kt"),
        "import androidx.compose.runtime.Composable\n@Composable fun NativeContent(props: Props, actions: Actions, theme: Theme) { helperB(); helperSub() }\n",
    )
    .unwrap();
    std::fs::write(
        ui_src.join("canvas_dir/HelperB.kt"),
        "package com.old.canvas\ninternal fun helperB(): Int = 2\n",
    )
    .unwrap();
    std::fs::write(
        ui_src.join("canvas_dir/NativeContent.kt"),
        "internal fun collidedName(): Int = 3\n",
    )
    .unwrap();
    std::fs::write(
        ui_src.join("canvas_dir/sub/HelperSub.kt"),
        "package com.old.canvas.sub\ninternal fun helperSub(): Int = 4\n",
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
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");

    let ctx = context(&config, &compiled);
    let files = ComposeAndroid.generate(&compiled.app, &ctx).unwrap();

    let expected_files = [
        (
            "dev/bern/stage/native_main_surface/NativeContent.kt",
            "package dev.bern.stage.native_main_surface",
        ),
        (
            "dev/bern/stage/native_main_surface/surface.compose/HelperA.kt",
            "package dev.bern.stage.native_main_surface",
        ),
        (
            "dev/bern/stage/native_main_canvas/NativeContent.kt",
            "package dev.bern.stage.native_main_canvas",
        ),
        (
            "dev/bern/stage/native_main_canvas/HelperB.kt",
            "package dev.bern.stage.native_main_canvas",
        ),
        (
            "dev/bern/stage/native_main_canvas/NativeContent_2.kt",
            "package dev.bern.stage.native_main_canvas",
        ),
        (
            "dev/bern/stage/native_main_canvas/sub/HelperSub.kt",
            "package dev.bern.stage.native_main_canvas",
        ),
    ];
    for (suffix, expected_pkg) in expected_files {
        let content = file(&files, suffix);
        assert!(
            content.contains(expected_pkg),
            "{suffix} missing `{expected_pkg}`:\n{content}"
        );
        assert!(
            !content.contains("package com.old."),
            "{suffix} still contains old package:\n{content}"
        );
    }

    match ComposeAndroid.plan(&compiled.app, &ctx) {
        Ok(plan) => {
            let mirror_keep = plan
                .steps
                .iter()
                .find_map(|step| match step {
                    BuildStep::Mirror { dir, keep, .. }
                        if dir.to_string_lossy().ends_with("app/src/main/kotlin") =>
                    {
                        Some(keep.clone())
                    }
                    _ => None,
                })
                .expect("Kotlin Mirror build step");
            for (suffix, _) in expected_files {
                assert!(
                    mirror_keep
                        .iter()
                        .any(|p| p.to_string_lossy().replace('\\', "/") == suffix),
                    "Mirror keep missing `{suffix}`: {mirror_keep:?}"
                );
            }
        }
        Err(diagnostics)
            if diagnostics
                .iter()
                .all(|d| d.message.contains("Android SDK is not installed")) =>
        {
            // Environments without an Android SDK still verify `generate` and `eject`
            // above/below, and the unit test in `lib.rs` covers `native_keep` directly.
        }
        Err(diagnostics) => panic!("unexpected plan diagnostics: {diagnostics:?}"),
    }

    let opts = EjectOptions {
        engine: EjectEngine::Source,
        with_cli: false,
        release: false,
        staging_dir: dir.join("staging"),
    };
    let ejected = ComposeAndroid.eject(&compiled.app, &ctx, &opts).unwrap();
    for (suffix, _) in expected_files {
        let expected_ejected = format!("app/src/main/kotlin/{suffix}");
        assert!(
            ejected
                .files
                .iter()
                .any(|f| f.path.to_string_lossy().replace('\\', "/") == expected_ejected),
            "ejected project missing `{expected_ejected}`"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_lines_zero_is_unlimited_and_does_not_clamp_or_ellipsize() {
    let (_, mut compiled) = compile("showcase");
    let component = compiled
        .app
        .components
        .iter_mut()
        .find(|component| {
            matches!(&component.body, bern_ir::Node::Element(body) if body.kind == "Form")
        })
        .unwrap();
    let bern_ir::Node::Element(body) = &mut component.body else {
        unreachable!()
    };
    body.children.clear();
    body.children.push(node(
        "Row",
        vec![],
        vec![
            node(
                "Text",
                vec![("content", words("ZeroLines")), ("lines", number(0.0))],
                vec![],
            ),
            node("Spacer", vec![], vec![]),
            node(
                "Text",
                vec![("content", words("TwoLines")), ("lines", number(2.0))],
                vec![],
            ),
        ],
    ));
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.showcase", 0);
    assert!(
        kotlin.contains(
            "BernText(BernText.text(\"ZeroLines\"), bernTextStyle(\"body\"), Color.Unspecified)"
        ),
        "lines: 0 must omit lines parameter:\n{kotlin}"
    );
    assert!(
        !kotlin.contains("ZeroLines\"), bernTextStyle(\"body\"), Color.Unspecified, lines ="),
        "lines: 0 must not clamp to 1:\n{kotlin}"
    );
    assert!(
        kotlin.contains("BernText(BernText.text(\"TwoLines\"), bernTextStyle(\"body\"), Color.Unspecified, lines = 2)"),
        "positive lines must remain intact:\n{kotlin}"
    );
}

#[test]
fn sidebar_search_switches_to_palette_button_in_navigation_rail() {
    let (_, compiled) = compile("showcase");
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.showcase", 0);
    let rail_branch = kotlin
        .find("if (LocalBernRail.current) {\n")
        .expect("sidebar search should branch on LocalBernRail.current");
    let snippet = &kotlin[rail_branch..(rail_branch + 1200).min(kotlin.len())];
    assert!(
        snippet.contains("Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {"),
        "rail branch should center the icon trigger:\n{snippet}"
    );
    assert!(
        snippet.contains("BernSearchPalette("),
        "rail branch should open the search palette dialog:\n{snippet}"
    );
    assert!(
        snippet.contains("} else {\n") && snippet.contains("BernSearchField("),
        "wide sidebar branch must keep BernSearchField unchanged:\n{snippet}"
    );
}

#[test]
fn compose_window_set_dynamic_color_generates_toggle_and_brand_fallback() {
    let (config, compiled) = compile("hello");
    let mut app = compiled.app.clone();
    app.windows.dynamic_color = Some(bern_ir::Expr {
        kind: bern_ir::ExprKind::Literal {
            value: bern_protocol::Value::Bool(false),
        },
        ty: bern_protocol::Type::Bool,
    });

    let android_target = android(&config);
    let problems = ComposeAndroid.check(&app, &android_target);
    assert!(problems.is_empty(), "{problems:?}");

    let kotlin = bern_backend_compose::Generator::new(&app).generate("dev.bern.hello", 0);
    assert!(
        kotlin.contains("BernThemeChoice(null, null, dynamicColor = false)"),
        "expected dynamicColor arg in BernThemeChoice:\n{kotlin}"
    );

    let mut branded = app.clone();
    branded.theme.brand_seed = Some(bern_ir::Srgb {
        red: 0x2F,
        green: 0x6F,
        blue: 0xE4,
    });
    let branded_kotlin =
        bern_backend_compose::Generator::new(&branded).generate("dev.bern.hello", 0);
    assert!(
        branded_kotlin.contains(
            "BernThemeChoice(null, null, dynamicColor = false, brandAccent = BernColor.Fixed("
        ),
        "expected brandAccent fallback beside dynamicColor:\n{branded_kotlin}"
    );

    let features = include_str!("../templates/BernFeatures.kt");
    assert!(features.contains("var dynamicColor by mutableStateOf<Boolean?>(null)"));
    assert!(features.contains("var brandAccent by mutableStateOf<BernColor?>(null)"));
    assert!(features.contains("if (dynamicColor && Build.VERSION.SDK_INT >= 31)"));
    assert!(features.contains("private data class Key(val dark: Boolean, val accent: BernColor?, val dynamicColor: Boolean)"));

    let wear_root = include_str!("../templates/wear/BernWearRoot.kt");
    assert!(wear_root.contains("val useDynamic = dynamicColor != false"));
    assert!(wear_root.contains(
        "val base = if (useDynamic) dynamicColorScheme(context) ?: ColorScheme() else ColorScheme()"
    ));
}

#[test]
fn scroll_view_clip_generates_clean_kotlin() {
    let dir = std::env::temp_dir().join(format!("bern-compose-clip-{}", std::process::id()));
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
    pub page: i64,
}

#[component]
pub fn app(app: strip::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {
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
                    ScrollView(axis: horizontal, page: draft.page, clip: true) {
                        Row { Text(content: tr! { "en" => "TrackedClipped" }) }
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
        "[app]\nid = \"strip\"\nbundle_id = \"dev.bern.strip\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Strip\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"strip-protocol\"\nsource = \"strip-protocol/src/lib.rs\"\n[engine]\npackage = \"strip-core\"\ntype = \"strip_core::Engine\"\n[ui]\npackage = \"strip-ui\"\nsources = [\"strip-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let prepared = bern_target_api::svg::prepare(&styled, &android(&config));
    let kotlin = bern_backend_compose::Generator::new(&prepared).generate("dev.bern.strip", 0);
    for expected in [
        "BernScrollRow(Modifier, rememberScrollState(), gap = 8.dp) {",
        "BernScrollRow(Modifier.clipToBounds(), rememberScrollState(), gap = 8.dp) {",
        "BernScrollRow(Modifier.then(if (session_ClipDraft.clipped) Modifier.clipToBounds() else Modifier), rememberScrollState(), gap = 8.dp) {",
        "Modifier.clipToBounds(), page = session_ClipDraft.page)",
    ] {
        assert!(
            kotlin.contains(expected),
            "Compose ScrollView clip lacks `{expected}`:\n{kotlin}"
        );
    }
}

#[test]
fn button_and_icon_button_repeat_and_tooltip_guard_generate_for_compose_and_wear() {
    let dir = std::env::temp_dir().join(format!("bern-compose-repeat-{}", std::process::id()));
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

#[bern::session]
pub struct RepeatDraft {
    pub can_repeat: bool,
}

#[component]
pub fn app(app: stepper::Client, windows: AppWindows, #[session] draft: RepeatDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Repeat" }, initial: open) {
                Column {
                    Tooltip(content: tr! { "en" => "Plain tip" }) {
                        Button(id: plain_btn, label: tr! { "en" => "Plain" }) => app.step()
                    }
                    Button(
                        id: step_btn,
                        label: tr! { "en" => "Step" },
                        repeat: true,
                        repeat_delay: 0.4,
                        repeat_interval: 0.08
                    ) => app.step()
                    Button(
                        id: content_btn,
                        label: tr! { "en" => "Hold" },
                        repeat: draft.can_repeat
                    ) {
                        Text(content: tr! { "en" => "Hold" })
                    } => app.step()
                    Tooltip(content: tr! { "en" => "Step up" }) {
                        IconButton(
                            id: step_icon,
                            icon: "plus",
                            label: tr! { "en" => "Plus" },
                            repeat: draft.can_repeat,
                            repeat_delay: 0.25,
                            repeat_interval: 0.05
                        ) => app.step()
                    }
                    Tooltip(content: tr! { "en" => "Both" }) {
                        Row {
                            IconButton(
                                id: a_icon,
                                icon: "plus",
                                label: tr! { "en" => "A" },
                                repeat: true
                            ) => app.step()
                            IconButton(
                                id: b_icon,
                                icon: "minus",
                                label: tr! { "en" => "B" },
                                repeat: draft.can_repeat
                            ) => app.step()
                        }
                    }
                    IconButton(
                        id: plain_icon,
                        icon: "minus",
                        label: tr! { "en" => "Minus" }
                    ) => app.step()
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
        "[app]\nid = \"stepper\"\nbundle_id = \"dev.bern.stepper\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Stepper\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stepper-protocol\"\nsource = \"stepper-protocol/src/lib.rs\"\n[engine]\npackage = \"stepper-core\"\ntype = \"stepper_core::Engine\"\n[ui]\npackage = \"stepper-ui\"\nsources = [\"stepper-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let styled = bern_target_api::style::for_platforms(&compiled.app, &["android"]);
    let prepared = bern_target_api::svg::prepare(&styled, &android(&config));
    let kotlin = bern_backend_compose::Generator::new(&prepared).generate("dev.bern.stepper", 0);
    let wear_kotlin = bern_backend_compose::Generator::new(&prepared)
        .with_watch(true)
        .generate("dev.bern.stepper", 0);

    for generated in [&kotlin, &wear_kotlin] {
        for expected in [
            "repeat = true, repeatDelayMs = 400L, repeatIntervalMs = 80L",
            "BernContentButton(",
            "repeat = session_RepeatDraft.canRepeat, onClick = {",
            ", enableLongPress = !(session_RepeatDraft.canRepeat)) {",
            "repeat = session_RepeatDraft.canRepeat, repeatDelayMs = 250L, repeatIntervalMs = 50L",
            ", enableLongPress = !((true) || (session_RepeatDraft.canRepeat))) {",
        ] {
            assert!(
                generated.contains(expected),
                "Compose repeat generation lacks `{expected}`:\n{generated}"
            );
        }
        let tooltip_lines: Vec<&str> = generated
            .lines()
            .filter(|line| line.trim_start().starts_with("BernTooltip("))
            .collect();
        assert_eq!(tooltip_lines.len(), 3, "{tooltip_lines:?}");
        assert!(
            !tooltip_lines[0].contains("enableLongPress"),
            "plain tooltip should not emit enableLongPress: {}",
            tooltip_lines[0]
        );
        // Plain buttons without repeat must not emit repeat args.
        let plain_line = generated
            .lines()
            .find(|line| {
                line.contains("testTag(\"main.plain_btn\")") && line.contains("BernButton(")
            })
            .expect("plain BernButton line");
        assert!(!plain_line.contains("repeat ="), "{plain_line}");
        let plain_icon_line = generated
            .lines()
            .find(|line| {
                line.contains("testTag(\"main.plain_icon\")") && line.contains("BernIconButton(")
            })
            .expect("plain BernIconButton line");
        assert!(!plain_icon_line.contains("repeat ="), "{plain_icon_line}");
    }

    let features = include_str!("../templates/BernFeatures.kt");
    assert!(features.contains("fun Modifier.bernRepeat("));
    assert!(features.contains("if (!repeat && !suppressRelease) return this"));
    let views = include_str!("../templates/BernViews.kt");
    assert!(views.contains("enableLongPress: Boolean = true"));
    assert!(views.contains("enableUserInput = userInput"));
    let wear_views = include_str!("../templates/wear/BernWearViews.kt");
    assert!(
        wear_views
            .contains(".bernRepeat(enabled, repeat, repeatDelayMs, repeatIntervalMs, onClick)")
    );
    let wear_panels = include_str!("../templates/wear/BernWearPanels.kt");
    assert!(wear_panels.contains("enableLongPress: Boolean = true"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_dynamic_items_generate_for_compose_and_wear() {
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

#[component]
pub fn app(app: dynmenu::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Dynamic Menu" }, initial: open) {
                Column(gap: 8) {
                    Menu(id: tracks_menu, label: tr! { "en" => "Tracks" }, hide_disabled: true) {
                        MenuItem(id: reset, label: tr! { "en" => "Reset" }, shortcut: "ctrl+r") => app.reset()
                        if app.show_extra {
                            Divider
                            MenuItem(
                                id: clear,
                                label: tr! { "en" => "Clear" },
                                icon: "trash",
                                role: destructive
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
    }
}
"#;
    let dir =
        std::env::temp_dir().join(format!("bern-compose-dynamic-menu-{}", std::process::id()));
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
        "[app]\nid = \"dynmenu\"\nbundle_id = \"dev.bern.dynmenu\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Dynamic Menu\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"dynmenu-protocol\"\nsource = \"dynmenu-protocol/src/lib.rs\"\n[engine]\npackage = \"dynmenu-core\"\ntype = \"dynmenu_core::Engine\"\n[ui]\npackage = \"dynmenu-ui\"\nsources = [\"dynmenu-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.dynmenu", 0);
    let wear_kotlin = bern_backend_compose::Generator::new(&compiled.app)
        .with_watch(true)
        .generate("dev.bern.dynmenu", 0);

    for generated in [&kotlin, &wear_kotlin] {
        for expected in [
            "BernControl(\"main.tracks_menu\", \"menu\"",
            "BernControl(\"main.reset\", \"button\"",
            "BernShortcut(\"ctrl+r\") {",
            "if (BernEngine.showExtra) {",
            "BernControl(\"main.clear\", \"button\"",
            "(BernEngine.current).let { current ->",
            "if (current != null) {",
            "BernControl(\"main.current_item\", \"button\"",
            "when (val bernValue = BernEngine.mode) {",
            "App_Mode.Auto -> {",
            "is App_Mode.Custom -> {",
            "val title = bernValue.title",
            "BernControl(\"main.custom_item\", \"button\"",
            "for (track in BernEngine.tracks) {",
            "key(BernKey.of(track.id)) {",
            "CompositionLocalProvider(LocalBernItemKeys provides LocalBernItemKeys.current + \"[${track.id}]\") {",
            "BernControl(\"main.track_item\", \"button\"",
            "BernMenu(",
            "HorizontalDivider()",
            "destructive = true) { dismiss(); BernEngine.clear(bernWindow) }",
            "if (track.available) {",
            "checked = track.selected) { dismiss(); BernEngine.select(track.id, bernWindow) }",
        ] {
            assert!(
                generated.contains(expected),
                "Compose dynamic menu lacks `{expected}`:\n{generated}"
            );
        }
        // `if (BernEngine.showExtra)` appears in both control registration and BernMenu body.
        assert!(
            generated.matches("if (BernEngine.showExtra) {").count() >= 2,
            "expected conditional block in both control registration and menu body:\n{generated}"
        );
        // `for (track in BernEngine.tracks)` appears in both control registration and menu body.
        assert!(
            generated
                .matches("for (track in BernEngine.tracks) {")
                .count()
                >= 2,
            "expected ForEach loop in both control registration and menu body:\n{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn text_input_and_search_auto_focus_generate_for_compose_and_wear() {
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
    pub bar_query: String,
}

#[component]
pub fn app(app: autofocus::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Auto Focus" }, initial: open) {
                Column {
                    Toolbar {
                        Search(id: bar_search, value: draft.bar_query, prompt: tr! { "en" => "Bar" }, auto_focus: true)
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
    }
}
"#;
    let dir = std::env::temp_dir().join(format!("bern-compose-auto-focus-{}", std::process::id()));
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
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-protocol\"\nsource = \"autofocus-protocol/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    assert!(
        ComposeAndroid
            .check(&compiled.app, &android(&config))
            .is_empty()
    );
    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.autofocus", 0);
    let wear_kotlin = bern_backend_compose::Generator::new(&compiled.app)
        .with_watch(true)
        .generate("dev.bern.autofocus", 0);
    for generated in [&kotlin, &wear_kotlin] {
        assert!(generated.contains("bernDefaultFocus()"), "{generated}");
        assert!(
            generated.lines().any(|line| line.contains("BernTextInput(")
                && line.contains("focused_note")
                && line.contains("autoFocus = true")),
            "{generated}"
        );
        assert!(
            generated.lines().any(|line| line.contains("BernTextInput(")
                && line.contains("plain_note")
                && !line.contains("autoFocus = true")),
            "{generated}"
        );
        assert!(
            generated
                .lines()
                .any(|line| line.contains("BernHeldTextInput(")
                    && line.contains("focused_title")
                    && line.contains("autoFocus = true")),
            "{generated}"
        );
        assert!(
            generated
                .lines()
                .any(|line| line.contains("BernSearchField(")
                    && line.contains("focused_search")
                    && line.contains("autoFocus = true")),
            "{generated}"
        );
        assert!(
            generated
                .lines()
                .any(|line| line.contains("BernSearchField(")
                    && line.contains("plain_search")
                    && !line.contains("autoFocus = true")),
            "{generated}"
        );
        assert!(
            generated
                .lines()
                .any(|line| line.contains("BernToolbarSearch(")
                    && line.contains("bar_search")
                    && line.contains("autoFocus = true")),
            "{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn stack_hover_scale_and_shadow_generates_style_and_runtime_wiring() {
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
    let dir = std::env::temp_dir().join(format!("bern-compose-stack-hover-{}", std::process::id()));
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
        "[app]\nid = \"stack_hover\"\nbundle_id = \"dev.bern.stackhover\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Stack Hover\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"stack-hover-protocol\"\nsource = \"stack-hover-protocol/src/lib.rs\"\n[engine]\npackage = \"stack-hover-core\"\ntype = \"stack_hover_core::Engine\"\n[ui]\npackage = \"stack-hover-ui\"\nsources = [\"stack-hover-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.android]\nplatform = \"android\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let problems = ComposeAndroid.check(&compiled.app, &android(&config));
    assert!(
        problems.is_empty(),
        "unexpected check problems: {problems:?}"
    );

    let kotlin =
        bern_backend_compose::Generator::new(&compiled.app).generate("dev.bern.stackhover", 0);
    assert!(
        kotlin.contains("val stackCard = BernStyle(")
            && kotlin.contains("corner = 12.0")
            && kotlin.contains("hover = BernLook(scaleX = 1.03f, scaleY = 1.03f, shadowRadius = 14.0, shadowY = 6.0, shadowOpacity = 0.18, motion = BernMotion(")
            && kotlin.contains("settle = BernMotion("),
        "expected Stack.card hover scale + shadow + settle style:\n{kotlin}"
    );
    assert!(
        kotlin.contains("BernStack(") && kotlin.contains("style = BernStyles.stackCard, enabled ="),
        "expected BernStack invocation with style and enabled:\n{kotlin}"
    );

    let scene = include_str!("../templates/BernScene.kt");
    let stack_start = scene.find("fun BernStack(").expect("BernStack definition");
    let stack_end = scene[stack_start..]
        .find("fun BernScaleBox(")
        .map(|offset| stack_start + offset)
        .unwrap();
    let stack_fn = &scene[stack_start..stack_end];
    let transform_idx = stack_fn
        .find("surface = surface.bernTransform(look, motion)")
        .expect("BernStack must apply bernTransform when style.hasTransform");
    let shadow_idx = stack_fn
        .find("surface = surface.bernShadow(look, motion, shape ?: RectangleShape)")
        .expect("BernStack must apply bernShadow when style.hasShadow");
    let clip_idx = stack_fn
        .find("if (shape != null) surface = surface.clip(shape)")
        .expect("BernStack must clip after transform and shadow");
    assert!(
        transform_idx < shadow_idx && shadow_idx < clip_idx,
        "BernStack must apply transform and shadow before clip:\n{stack_fn}"
    );
    assert!(
        stack_fn.contains("if (style.hover != null)")
            && stack_fn.contains("val activeHover = enabled && interaction.hovered")
            && stack_fn.contains("style.look(false, activeHover, false, enabled)")
            && stack_fn.contains("if (style.hasTransform)")
            && stack_fn.contains("if (style.hasShadow)"),
        "BernStack must gate hover/transform/shadow cleanly on style declarations:\n{stack_fn}"
    );

    let features = include_str!("../templates/BernFeatures.kt");
    let shadow_start = features
        .find("fun Modifier.bernShadow(")
        .expect("bernShadow definition");
    let shadow_end = features[shadow_start..]
        .find("fun BernContentButton(")
        .map(|offset| shadow_start + offset)
        .unwrap();
    let shadow_fn = &features[shadow_start..shadow_end];
    assert!(
        !shadow_fn.contains("if (bernReduceMotion()) return this"),
        "bernShadow must keep drawing static shadows when reduce motion is active:\n{shadow_fn}"
    );
    assert!(
        shadow_fn.contains("if (bernReduceMotion())")
            && shadow_fn.contains("if (radius <= 0f) return this")
            && shadow_fn.contains("shadowElevation = radius * density"),
        "bernShadow must draw static shadow elevation under reduce motion:\n{shadow_fn}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generated_compose_and_runtime_wrappers_close_ui_composable_targets() {
    let dir = std::env::temp_dir().join(format!(
        "bern_compose_ui_composable_targets_{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let (_, compiled) = stage_project(&dir, STAGE_UI);
    let kotlin = bern_backend_compose::Generator::new(&compiled.app)
        .generate("dev.bern.targets", compiled.app.protocol.fingerprint());
    let file_ann = kotlin
        .find("@file:androidx.compose.ui.UiComposable")
        .expect("generated Kotlin must declare @file:androidx.compose.ui.UiComposable");
    let pkg = kotlin
        .find("package dev.bern.targets")
        .expect("package declaration");
    assert!(
        file_ann < pkg,
        "@file:androidx.compose.ui.UiComposable must precede package declaration"
    );

    for (name, src) in [
        ("BernViews.kt", include_str!("../templates/BernViews.kt")),
        ("BernScene.kt", include_str!("../templates/BernScene.kt")),
        ("BernStyle.kt", include_str!("../templates/BernStyle.kt")),
        (
            "BernFeatures.kt",
            include_str!("../templates/BernFeatures.kt"),
        ),
        (
            "BernRuntime.kt",
            include_str!("../templates/BernRuntime.kt"),
        ),
        ("BernMedia.kt", include_str!("../templates/BernMedia.kt")),
        ("BernSvg.kt", include_str!("../templates/BernSvg.kt")),
        (
            "BernWebPage.kt",
            include_str!("../templates/BernWebPage.kt"),
        ),
        (
            "BernWearViews.kt",
            include_str!("../templates/wear/BernWearViews.kt"),
        ),
        (
            "BernWearPanels.kt",
            include_str!("../templates/wear/BernWearPanels.kt"),
        ),
        (
            "BernWearRoot.kt",
            include_str!("../templates/wear/BernWearRoot.kt"),
        ),
        (
            "BernWearMedia.kt",
            include_str!("../templates/wear/BernWearMedia.kt"),
        ),
    ] {
        let ann = src
            .find("@file:androidx.compose.ui.UiComposable")
            .unwrap_or_else(|| {
                panic!("{name} must declare @file:androidx.compose.ui.UiComposable")
            });
        let p = src
            .find("package dev.bern.runtime")
            .unwrap_or_else(|| panic!("{name} missing package declaration"));
        assert!(
            ann < p,
            "{name}: @file:androidx.compose.ui.UiComposable must precede package"
        );
    }

    let style = include_str!("../templates/BernStyle.kt");
    assert!(style.contains(
        "fun BernUnstaggered(content: @Composable @androidx.compose.ui.UiComposable () -> Unit)"
    ));
    assert!(style.contains("fun BernStaggered(clock: BernStagger, content: @Composable @androidx.compose.ui.UiComposable () -> Unit)"));
    let views = include_str!("../templates/BernViews.kt");
    assert!(views.contains("skeleton: @Composable @androidx.compose.ui.UiComposable () -> Unit"));
    let scene = include_str!("../templates/BernScene.kt");
    assert!(
        scene
            .contains("content: @Composable @androidx.compose.ui.UiComposable RowScope.() -> Unit")
    );
    assert!(
        scene
            .contains("content: @Composable @androidx.compose.ui.UiComposable BoxScope.() -> Unit")
    );

    let _ = std::fs::remove_dir_all(&dir);
}
