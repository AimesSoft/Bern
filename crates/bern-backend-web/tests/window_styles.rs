//! Content written directly in a window, not in a component: the page
//! defines a styled control's style as it does for one in a component,
//! places what is smaller than the window at its top leading corner, and
//! keeps the window's idle areas and `landscape`.

use bern_backend_web::WebBrowser;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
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

/// A project whose window holds `ui` directly, compiled from sources
/// written under `dir`.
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

[targets.web_app]
ui = "web"
platform = "browser"
web_mode = "app"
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

/// A variant of a control written directly in a window has its entry in
/// `S`, which the button refers to.
#[test]
fn a_style_variant_in_a_window_is_defined() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/web-stage-project"), STAGE_UI);
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-stage"),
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
    let script = WebBrowser
        .generate(&compiled.app, &context)
        .unwrap()
        .into_iter()
        .find(|file| file.path.as_os_str() == "app.js")
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .expect("the page's `app.js`");
    let defined = script
        .find("const S = {\n  buttonStage: { ")
        .unwrap_or_else(|| panic!("`buttonStage` is not defined:\n{script}"));
    let used = script
        .find("B.Button(p, ctx, { id: \"mini\", ")
        .unwrap_or_else(|| panic!("no button `mini`:\n{script}"));
    assert!(defined < used, "{script}");
    assert!(
        script[used..].contains("style: S.buttonStage }"),
        "{script}"
    );
}

/// Content smaller than the window starts at its top leading corner, as on
/// the other targets: the window's content, also through a condition or a
/// component, goes into the window's own element, a column there spans its
/// width with its items at its alignment, a button keeps its own width, and
/// a stack without a size fills the window.
#[test]
fn content_in_a_window_starts_at_its_top_leading_corner() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/web-place-project"), PLACE_UI);
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-place"),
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
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let text = |name: &str| {
        files
            .iter()
            .find(|file| file.path.as_os_str() == name)
            .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
            .unwrap_or_else(|| panic!("no `{name}`"))
    };
    let script = text("app.js");
    for expected in [
        "B.When(p, ctx, ",
        "B.Layers(p, ctx, { align: \"bottom\" }, ",
        "c_centered(p, B.child(ctx, \"centered\"), ",
    ] {
        assert!(script.contains(expected), "missing `{expected}`:\n{script}");
    }
    // The window's content is a column whose children stretch across it:
    // a column there is as wide as the window. A column places its items
    // by its alignment, leading by default, so a button keeps its width.
    let style = text("bern.css");
    let content = &style[style.find("\n.bern-window-content {\n").unwrap()..];
    let content = &content[..content.find('}').unwrap()];
    assert!(content.contains("flex-direction: column;"), "{content}");
    assert!(!content.contains("align-items"), "{content}");
    assert!(style.contains(".bern-window-content > .bern-layers,\n.bern-modal-content > .bern-layers,\n.bern-layers:has(.bern-split) {\n  width: 100%;\n  height: 100%;"));
    assert!(style.contains(".bern-vstack.bern-align-leading {\n  align-items: flex-start;\n}"));
    let runtime = text("bern.js");
    assert!(
        runtime.contains("bern-align-${align ?? (axis === \"column\" ? \"leading\" : \"center\")}")
    );
}

#[test]
fn browser_extension_is_loaded_built_and_packaged_with_the_page() {
    use bern_target_api::{BuildStep, Signing};
    let root = workspace();
    let project = root.join("target/bern-test/web-extension-project");
    let (_, compiled) = stage_project(&project, STAGE_UI);
    let manifest = project.join("Bern.toml");
    let config_text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, format!("{config_text}\nweb_extension = {{ path = \"web\", build = [\"python3\", \"build.py\"] }}\n")).unwrap();
    std::fs::create_dir_all(project.join("web")).unwrap();
    std::fs::write(
        project.join("web/index.js"),
        "export default () => ({imports:{}});",
    )
    .unwrap();
    let config = bern_compiler::config::load(&manifest).unwrap();
    let output = root.join("target/bern-test/web-extension-output");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: config.targets[0].clone(),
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
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let text = |name: &str| {
        String::from_utf8(
            files
                .iter()
                .find(|f| f.path == Path::new(name))
                .unwrap()
                .contents
                .clone(),
        )
        .unwrap()
    };
    assert!(text("app.js").starts_with("import './extension-loader.js?v="));
    assert!(text("extension-loader.js").contains("installWebExtension(setup)"));
    let plan = WebBrowser.plan(&compiled.app, &context).unwrap();
    let BuildStep::Run {
        program, args, cwd, ..
    } = &plan.steps[0]
    else {
        panic!("extension builds first")
    };
    assert_eq!(program, "python3");
    assert_eq!(
        args,
        &[
            "build.py".to_string(),
            output.join("extension").display().to_string()
        ]
    );
    // Config resolves the project path; a worktree may share target through a symlink.
    assert_eq!(cwd, &project.join("web").canonicalize().unwrap());
    std::fs::create_dir_all(output.join("extension/lib")).unwrap();
    std::fs::write(output.join("extension/lib/worker.wasm"), [0, 97, 115, 109]).unwrap();
    let package = WebBrowser
        .package(&compiled.app, &context, &Signing::default())
        .unwrap();
    assert!(format!("{:?}", package.steps).contains("extension/lib/worker.wasm"));
    std::fs::remove_file(project.join("web/index.js")).unwrap();
    assert!(WebBrowser.generate(&compiled.app, &context).is_err());
}

/// A window that rests after three seconds and holds landscape, over a
/// picture where a resting mouse lets it rest after one.
const IDLE_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open, idle_after: 3, landscape: app.count > 0) {
                Button(id: picture, label: tr! { "en" => "Picture" }, idle_area: 1) {
                    Spacer
                } => app.add()
            }
        }
    }
}
"#;

/// `idle_area` marks its element for the page's idle count, and
/// `landscape` reaches the window, both without a warning.
#[test]
fn an_idle_area_and_landscape_reach_the_page() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/web-idle-project"), IDLE_UI);
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-idle"),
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
    let script = WebBrowser
        .generate(&compiled.app, &context)
        .unwrap()
        .into_iter()
        .find(|file| file.path.as_os_str() == "app.js")
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .expect("the page's `app.js`");
    for expected in ["idleAfter: 3, ", "landscape: (ctx) => (", "idleArea: 1"] {
        assert!(script.contains(expected), "missing `{expected}`:\n{script}");
    }
}

#[test]
fn player_controls_and_app_icons_generate_for_web() {
    let root = workspace();
    let dir = root.join("target/bern-test/web-player-controls-project");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "player_web", version = 1)]
pub mod player_web {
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
        pub counts: Vec<i64>,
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
use player_web_proto::player_web::{self, Mode};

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
pub fn app(app: player_web::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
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
                    Picker(id: seg, label: tr! { "en" => "Mode" }, value: draft.mode, style: segmented, shape: capsule, height: 32)
                    Picker(id: ch, label: tr! { "en" => "Chips" }, value: draft.mode, style: chips, shape: capsule)
                    LanguagePicker(id: lang, label: tr! { "en" => "Language" })
                    Stack(variant: framed, height: 120) {
                        NativeView(id: canvas, label: tr! { "en" => "Canvas" }, web: "canvas.js") {
                            NativeValue(name: tags, value: app.tags)
                            NativeValue(name: counts, value: app.counts)
                            NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.toggle()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 3l14 9-14 9V3z" fill="currentColor"/></svg>"#;
    for (package, source) in [
        ("player-web-proto", protocol),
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
    std::fs::write(
        dir.join("player-ui/src/canvas.js"),
        "export function mount() { return document.createElement('div'); }\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("icons")).unwrap();
    std::fs::write(dir.join("icons/custom.svg"), svg).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"player\"\nbundle_id = \"dev.bern.player\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Player\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"player-web-proto\"\nsource = \"player-web-proto/src/lib.rs\"\n[engine]\npackage = \"player-core\"\ntype = \"player_core::Engine\"\n[ui]\npackage = \"player-ui\"\nsources = [\"player-ui/src/lib.rs\"]\nroot = \"app\"\n[resources]\npaths = [\"icons/custom.svg\"]\n[targets.web]\nplatform = \"browser\"\nweb_mode = \"app\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-player-controls"),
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
    let script = WebBrowser
        .generate(&compiled.app, &context)
        .unwrap()
        .into_iter()
        .find(|file| file.path.as_os_str() == "app.js")
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .expect("the page's `app.js`");
    for expected in [
        "appIcons: { \"icons/custom.svg\":",
        "holdAfter: 0.35",
        "placement: \"above\"",
        "bold: true",
        "axis: \"vertical\"",
        "look: S.switchBright",
        "(E.counts.get()).map(Number)",
    ] {
        assert!(script.contains(expected), "missing `{expected}`:\n{script}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nav_link_stretches_inside_leading_columns_and_stacks() {
    let css = include_str!("../templates/bern.css");
    for expected in [
        ".bern-vstack > .bern-navlink {\n  align-self: stretch;\n  width: 100%;\n}",
        ".bern-layers > .bern-navlink {\n  justify-self: stretch;\n  width: 100%;\n}",
        ".bern-layers > .bern-nav-page",
        ".bern-button:not(.bern-button-fill) {\n  flex-shrink: 0;\n}",
    ] {
        assert!(css.contains(expected), "missing `{expected}` in bern.css");
    }
    assert!(
        !css.contains(".bern-dropdown-wrap:has(> .bern-control-capsule) { width: 100%; }"),
        "capsule dropdown wrap must not force width: 100% outside sized containers"
    );

    let features = include_str!("../templates/features.css");
    for expected in [
        "isolation: isolate;",
        ".bern-popover-panel {\n  padding: 0;\n  overflow: hidden;\n}",
        ".bern-popover-body {",
        ".bern-popover-panel.bern-glass",
    ] {
        assert!(
            features.contains(expected),
            "missing `{expected}` in features.css"
        );
    }
}

#[test]
fn stack_layers_contain_positioned_children_without_overriding_absolute_position() {
    let css = include_str!("../templates/bern.css");
    let layers_rule = css
        .split("\n.bern-layers {\n")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("missing .bern-layers rule in bern.css");
    assert!(
        layers_rule.contains("position: relative;"),
        ".bern-layers must establish a containing block:\n{layers_rule}"
    );
    assert!(
        !layers_rule.contains("z-index"),
        ".bern-layers must not introduce a stacking context via z-index:\n{layers_rule}"
    );

    let features = include_str!("../templates/features.css");
    assert!(
        features.contains(".bern-layers > * {\n  isolation: isolate;\n}"),
        "every Stack layer should remain isolated in features.css"
    );
    assert!(
        features.contains(".bern-layers > :not(.bern-positioned) {\n  position: relative;\n}"),
        ".bern-layers must exclude .bern-positioned from position: relative in features.css"
    );
    assert!(
        !features.contains(".bern-layers > * {\n  position: relative;"),
        ".bern-layers > * must not set position: relative unconditionally"
    );
}

#[test]
fn split_pane_scroll_native_view_and_row_divider_layout_rules() {
    let features = include_str!("../templates/features.css");
    for expected in [
        ":is(.bern-split-first, .bern-split-second) > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height) {\n  grid-template-columns: minmax(0, 100%);\n  grid-template-rows: minmax(0, 100%);\n}",
        ".bern-hstack > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height) {\n  grid-template-rows: minmax(0, 100%);\n}",
        ".bern-hstack > .bern-layers:is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height):is(.bern-fill-width, .bern-layout-width):not(.bern-sized-width) {\n  grid-template-columns: minmax(0, 100%);\n}",
        ".bern-search-results, .bern-split-first, .bern-split-second) > :is(.bern-fill-width, .bern-layout-width):not(.bern-inspector, .bern-sized-width) {\n  align-self: stretch;\n  width: auto;\n}",
        ":is(.bern-split-first, .bern-split-second) > :is(.bern-fill-height, .bern-layout-height):not(.bern-inspector, .bern-sized-height) {\n  flex: 1 1 0;\n  min-height: 0;\n}",
        ".bern-vstack > :is(.bern-scroll:not(.bern-scroll-horizontal), .bern-split-pane):not(.bern-sized-height) {\n  flex: 1 1 0;\n  min-height: 0;\n}",
        ".bern-vstack > .bern-scroll-horizontal:not(.bern-sized-height) {\n  flex: 0 0 auto;\n}",
        ":is(.bern-modal, .bern-window-dialog):not(.bern-sized-height) .bern-vstack > .bern-scroll:not(.bern-scroll-horizontal, .bern-sized-height) {\n  flex: 1 1 auto;\n}",
        ".bern-popover-panel:not(.bern-sized-height) .bern-vstack:not(.bern-sized-height) > .bern-scroll:not(.bern-scroll-horizontal, .bern-sized-height) {\n  flex: 1 1 auto;\n}",
        ".bern-hstack > :is(.bern-fill-height, .bern-layout-height):not(.bern-sized-height) {\n  align-self: stretch;\n  min-height: 0;\n}",
        ".bern-vstack > .bern-layers:not(.bern-fill-height, .bern-layout-height) {\n  flex-shrink: 0;\n}",
    ] {
        assert!(
            features.contains(expected),
            "missing `{expected}` in features.css"
        );
    }

    let css = include_str!("../templates/bern.css");
    for expected in [
        ".bern-vstack > .bern-split-pane:not(.bern-sized-height) {\n  height: auto;\n}",
        ".bern-native-view:not(.bern-sized-width) {\n  min-width: 0;\n}",
        ".bern-native-view:not(.bern-sized-height) {\n  min-height: 0;\n}",
        ".bern-divider {\n  flex: none;\n  align-self: stretch;\n  margin: 0;\n  border: 0;\n  border-top: 1px solid var(--bern-separator);\n}",
        ".bern-hstack > .bern-divider {\n  flex: none;\n  align-self: stretch;\n  width: 1px;\n  height: auto;\n  border-top: 0;\n  border-left: 1px solid var(--bern-separator);\n}",
        ".bern-tool-group > .bern-divider {\n  align-self: center;\n  height: 20px;",
        ".bern-layers > .bern-divider {\n  justify-self: stretch;\n  align-self: auto;\n}",
    ] {
        assert!(css.contains(expected), "missing `{expected}` in bern.css");
    }

    let js = include_str!("../templates/bern.js");
    assert!(
        js.contains("node.classList.contains(\"bern-native-view\")"),
        "layoutIntent must recognize .bern-native-view in bern.js"
    );
    assert!(
        js.contains("dialog.classList.add(\"bern-sized-height\")"),
        "Modal with explicit height must mark .bern-sized-height in bern.js"
    );
    assert!(
        js.contains("element.classList.add(\"bern-sized-height\")"),
        "Dialog window with explicit height must mark .bern-sized-height in bern.js"
    );
}

#[test]
fn split_pane_js_uses_shrinkable_flex_half_handle_offset_and_lostpointercapture() {
    let js = include_str!("../templates/bern.js");
    let split_start = js
        .find("export function SplitPane(")
        .expect("SplitPane exists in bern.js");
    let split_end = js[split_start..]
        .find("export function Reorderable(")
        .map(|offset| split_start + offset)
        .expect("SplitPane ends before Reorderable");
    let split_body = &js[split_start..split_end];
    for expected in [
        "paneA.style.flex = `${r.toFixed(4)} 1 0%`;",
        "paneB.style.flex = `${(1 - r).toFixed(4)} 1 0%`;",
        "const usable = Math.max(1, total - 8);",
        "- 4;",
        "\"lostpointercapture\"",
    ] {
        assert!(
            split_body.contains(expected),
            "Web SplitPane missing `{expected}`"
        );
    }
    assert!(
        !split_body.contains("paneA.style.flex = `0 0 "),
        "Web SplitPane must not use non-shrinking flex: 0 0 on paneA"
    );
    assert!(
        split_body.contains("const r = clampRatio(ratioField.get(), usableExtent.get());"),
        "Web SplitPane must clamp ratio against measured usableExtent"
    );
    assert!(
        split_body.contains("min(${minA}px, calc((100% - 8px) *"),
        "Web SplitPane must scale min bounds proportionally when narrower than minFirst + minSecond"
    );

    let features = include_str!("../templates/features.css");
    assert!(
        features.contains("> .bern-layers:is(.bern-fill-width, .bern-layout-width):not(.bern-sized-width) {\n  grid-template-columns: minmax(0, 100%);\n}"),
        "width-filling Stack (including fixed-height strips) must constrain grid-template-columns"
    );
}

#[test]
fn window_drag_area_multi_instance_and_window_key_generate_for_web() {
    let dir = std::env::temp_dir().join("bern-web-multi-window-drag-area");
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
                    Button(id: fs_keyed, label: tr! { "en" => "Fullscreen" }) => windows.tool.toggle_fullscreen("inspector")
                    Button(id: activate_main, label: tr! { "en" => "Main" }) => windows.main.activate()
                }
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                presentation: floating,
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
    let root = workspace();
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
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
    };
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let app_js = std::str::from_utf8(
        &files
            .iter()
            .find(|file| file.path.to_string_lossy().ends_with("app.js"))
            .unwrap()
            .contents,
    )
    .unwrap();
    for expected in [
        "B.WindowDragArea(p, ctx, ",
        "ctx.win.key",
        "B.openWindow(\"tool\", ctx.s.PanelDraft.active_key.get())",
        "B.activateWindow(\"tool\", \"inspector\")",
        "B.toggleFullscreen(\"tool\", \"inspector\")",
        "B.activateWindow(\"main\")",
        "B.closeWindow(\"tool\", ctx.win.key)",
        "multi: true",
        "utility: true",
        "borderless: true",
        "switcher: true",
        "hideOnDeactivate: (ctx) => (ctx.s.PanelDraft.auto_hide.get())",
    ] {
        assert!(
            app_js.contains(expected),
            "Web app.js missing `{expected}`:\n{app_js}"
        );
    }

    let bern_js = include_str!("../templates/bern.js");
    for expected in [
        "export function WindowDragArea(p, ctx, children)",
        "\"data-bern-drag-handle\": \"1\"",
        "windowOpenedKeyed(kind, key)",
        "\"bern_window_opened_keyed\"",
        "export function activateWindow(id, key = \"\")",
        "this.draggableRegion(win, body);",
        "bern-window-borderless",
    ] {
        assert!(bern_js.contains(expected), "bern.js missing `{expected}`");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_menu_items_generate_for_web() {
    let dir = std::env::temp_dir().join(format!("bern-web-dynamic-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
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

[targets.web]
platform = "browser"
web_mode = "app"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let root = workspace();
    let target = config.targets[0].clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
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
    };
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let app_js = std::str::from_utf8(
        &files
            .iter()
            .find(|file| file.path.to_string_lossy().ends_with("app.js"))
            .unwrap()
            .contents,
    )
    .unwrap();
    for expected in [
        "B.Menu(p, ctx, { id: \"plain_menu\",",
        "B.Menu(p, ctx, { id: \"dyn_menu\",",
        "hideDisabled: true }, () => {",
        "const out = [];",
        "shortcut: \"cmd+r\"",
        "out.push(null);",
        "if (_v !== null) {",
        "const _tag = _m.tag;",
        "for (const _row of (",
        "const l_entry = () => _row;",
        "const _key = () => String(_row.id);",
        "const _ctx = { ...ctx, key: _key, keys: [...(ctx.keys ?? []), _key] };",
        "return out;",
    ] {
        assert!(
            app_js.contains(expected),
            "Web dynamic Menu app.js missing `{expected}`:\n{app_js}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
