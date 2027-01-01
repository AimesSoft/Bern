use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn showcase() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/Bern.toml")
}

#[test]
fn showcase_compiles_to_ir() {
    let config = config::load(&showcase()).unwrap();
    let compiled = match compile(&config) {
        Ok(compiled) => compiled,
        Err(errors) => panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        ),
    };
    let app = &compiled.app;
    assert_eq!(compiled.protocol_module, "showcase_protocol::showcase");
    assert_eq!(app.windows.primary, "main");
    let main = app.window("main").unwrap();
    assert_eq!(main.initial, ir::WindowInitial::Open);
    assert_eq!(main.sessions, vec!["MainDraft"]);
    let settings = app.window("settings").unwrap();
    assert_eq!(settings.role, ir::WindowRole::Settings);
    assert_eq!(settings.sessions, vec!["SettingsDraft"]);
    assert!(app.component("main_window").is_some());
    let widget = app.component("item_count").expect("library component");
    assert_eq!(widget.module, vec!["showcase_widgets"]);
    let library = &compiled.libraries[0];
    assert_eq!(library.package, "showcase-widgets");
    assert_eq!(
        library.version,
        env!("CARGO_PKG_VERSION"),
        "the workspace version"
    );
    assert_eq!(library.descriptor_version, ir::LIBRARY_DESCRIPTOR_VERSION);
    assert!(
        app.component("app").is_none(),
        "the root becomes the window catalog"
    );
    let draft = app.session("MainDraft").unwrap();
    let volume = &draft.fields[draft.field_index("volume").unwrap()];
    assert_eq!(volume.initial, Value::Float(50.0));
    // Every text has a unique key and complete translations.
    let mut keys = BTreeSet::new();
    for text in &app.texts {
        assert!(keys.insert(text.key.clone()), "duplicate key {}", text.key);
        assert_eq!(text.translations.len(), 2, "{}", text.key);
    }
    assert!(keys.contains("Page.Text"));
    assert!(keys.contains("app.name"));
    // Declared resources, with the manifest entry that declared each.
    let names: Vec<&str> = app.resources.iter().map(|r| r.name.as_str()).collect();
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
    let declared = &app.resources[0].declared;
    assert!(declared.file.ends_with("Bern.toml"), "{}", declared.file);
    assert!(declared.line > 1 && declared.column > 1, "{declared:?}");
    // The IR is serializable and versioned.
    let json = serde_json::to_string(app).unwrap();
    let back: ir::Application = serde_json::from_str(&json).unwrap();
    assert_eq!(&back, app);
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "Fast", "ja" => "速い" })]
        Fast,
        #[label(tr! { "en" => "Slow", "ja" => "遅い" })]
        Slow,
    }

    #[state]
    pub struct State {
        pub count: i64,
        #[content]
        pub title: String,
        pub mode: Mode,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
    }
}
"#;

/// Write a throwaway project whose UI is `ui` and compile it.
fn compile_ui(ui: &str) -> Result<Compiled, Vec<Diagnostic>> {
    compile_project(PROTOCOL, ui)
}

fn compile_project(protocol: &str, ui: &str) -> Result<Compiled, Vec<Diagnostic>> {
    compile_project_with(protocol, ui, "")
}

/// Like `compile_project`, with extra `Bern.toml` tables.
fn compile_project_with(
    protocol: &str,
    ui: &str,
    manifest: &str,
) -> Result<Compiled, Vec<Diagnostic>> {
    let dir = write_project(protocol, ui, manifest);
    let config = config::load(&dir.join("Bern.toml"));
    let result = config.and_then(|config| compile(&config));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// A throwaway project in a new directory, with extra `Bern.toml` tables.
fn write_project(protocol: &str, ui: &str, manifest: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "bern-compiler-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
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
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "demo"
bundle_id = "dev.bern.demo"
version = "0.1.0"
name = { "en" = "Demo", "ja" = "デモ" }

[languages]
supported = ["en", "ja"]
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
"#
        .to_string()
            + manifest,
    )
    .unwrap();
    dir
}

#[test]
fn ios_builds_the_current_front_end_unless_told_otherwise() {
    let load = |table: &str| {
        let dir = write_project(
            PROTOCOL,
            "",
            &format!("\n[targets.ios]\nplatform = \"ios\"\n{table}"),
        );
        let result = config::load(&dir.join("Bern.toml"));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let ios = |config: &config::Config| {
        let target = config
            .targets
            .iter()
            .find(|target| target.name == "ios")
            .unwrap();
        (target.frontends.clone(), target.separate_packages)
    };
    let both = "frontends = [\"swiftui\", \"swiftui-16\"]\n";
    let both_listed = vec!["swiftui".to_string(), "swiftui-16".to_string()];
    assert_eq!(ios(&load("").unwrap()), (both_listed.clone(), false));
    assert_eq!(ios(&load(both).unwrap()), (both_listed, false));
    assert_eq!(
        ios(&load("frontends = [\"swiftui\"]\n").unwrap()),
        (vec!["swiftui".to_string()], false)
    );
    assert!(ios(&load(&format!("{both}packages = \"separate\"\n")).unwrap()).1);
    assert!(!ios(&load(&format!("{both}packages = \"one\"\n")).unwrap()).1);

    let message = |table: &str| load(table).unwrap_err()[0].message.clone();
    assert!(message("frontends = [\"uikit\"]").contains("unknown front end `uikit`"));
    assert!(message(&format!("{both}packages = \"many\"\n")).contains("`many`"));
    assert!(
        message("frontends = [\"swiftui\"]\npackages = \"separate\"\n").contains("both front ends")
    );
}

#[test]
fn web_ui_names_a_page_for_a_native_target() {
    let load = |table: &str| {
        let dir = write_project(
            PROTOCOL,
            "",
            &format!(
                r#"
[targets.desktop]
platform = "linux"
{table}
[targets.page]
ui = "web"
platform = "browser"
web_mode = "ui"
application_transport = "websocket"
application_codec = "json"

[targets.site]
ui = "web"
platform = "browser"
web_mode = "app"
"#
            ),
        );
        let result = config::load(&dir.join("Bern.toml"));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let config = load("web_ui = \"page\"\n").unwrap();
    let target = config
        .targets
        .iter()
        .find(|target| target.name == "desktop");
    assert_eq!(target.unwrap().web_ui.as_deref(), Some("page"));
    for wrong in ["site", "nothing"] {
        let errors = load(&format!("web_ui = \"{wrong}\"\n")).unwrap_err();
        assert!(
            errors[0].message.contains("web_mode = \"ui\""),
            "{errors:?}"
        );
    }
}

#[test]
fn windows_builds_both_front_ends_unless_told_otherwise() {
    let load = |table: &str| {
        let dir = write_project(
            PROTOCOL,
            "",
            &format!("\n[targets.windows]\nplatform = \"windows\"\n{table}"),
        );
        let result = config::load(&dir.join("Bern.toml"));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let frontends = |config: &config::Config| {
        let windows = config
            .targets
            .iter()
            .find(|target| target.name == "windows")
            .unwrap();
        windows.frontends.clone()
    };
    assert_eq!(frontends(&load("").unwrap()), ["winui3", "xaml-islands"]);
    assert_eq!(
        frontends(&load("frontends = [\"winui3\"]").unwrap()),
        ["winui3"]
    );
    assert_eq!(
        frontends(&load("frontends = [\"xaml-islands\"]").unwrap()),
        ["xaml-islands"]
    );
    let macos = load("").unwrap();
    assert!(
        macos
            .targets
            .iter()
            .find(|target| target.name == "macos")
            .unwrap()
            .frontends
            .is_empty()
    );

    let message = |table: &str| load(table).unwrap_err()[0].message.clone();
    assert!(message("frontends = []").contains("lists none"));
    assert!(message("frontends = [\"uwp\"]").contains("unknown front end `uwp`"));
    assert!(message("frontends = [\"winui3\", \"winui3\"]").contains("twice"));
    let dir = write_project(PROTOCOL, "", "frontends = [\"winui3\"]\n");
    let error = config::load(&dir.join("Bern.toml")).unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        error[0].message.contains("Windows targets only"),
        "{error:?}"
    );
}

fn wrap(body: &str) -> String {
    format!(
        r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub name: String,
    pub on: bool,
    pub mode: demo::Mode,
    pub file: MediaSource,
    pub size: f64,
    pub hover: Option<f64>,
}}

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                page(app: app, windows: windows)
            }}
            Window(id: about, title: tr! {{ "en" => "About", "ja" => "情報" }}) {{
                about_page()
            }}
        }}
    }}
}}

#[component]
pub fn about_page() -> impl View {{
    ui! {{ Spacer }}
}}

#[component]
pub fn page(app: demo::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
    )
}

fn errors(body: &str) -> String {
    match compile_ui(&wrap(body)) {
        Ok(_) => panic!("expected `{body}` to fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[test]
fn valid_declarations_compile() {
    compile_ui(&wrap(
        r#"Column {
            Text(content: tr! { "en" => "Count {n}", "ja" => "数 {n}"; n: app.count })
            TextInput(id: name, label: tr! { "en" => "Name", "ja" => "名前" }, value: draft.name)
            Button(id: add, label: tr! { "en" => "Add", "ja" => "追加" }) => app.add(1)
            Button(id: about, label: tr! { "en" => "About", "ja" => "情報" }) => windows.about.open()
            match draft.mode {
                Mode::Fast => { Text(content: app.mode) }
                Mode::Slow => { Spacer }
            }
        }"#,
    ))
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
        )
    });
}

#[test]
fn tab_accessory_stands_directly_in_its_tabs() {
    let tabs = |accessory: &str| {
        format!(
            r#"Tabs(selection: draft.mode) {{
                Tab(value: Mode::Fast, label: tr! {{ "en" => "Fast", "ja" => "速い" }}) {{ Spacer }}
                {accessory}
            }}"#
        )
    };
    compile_ui(&wrap(&tabs(
        "TabAccessory(shown: app.count > 0) { Spacer }",
    )))
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    assert!(
        errors(&tabs("if app.count > 0 { TabAccessory { Spacer } }"))
            .contains("directly in its `Tabs`")
    );
    assert!(
        errors(&tabs("TabAccessory { Spacer } TabAccessory { Spacer }"))
            .contains("keeps one `TabAccessory`")
    );
}

#[test]
fn an_icon_only_tab_has_an_icon() {
    let tab = |props: &str| {
        format!(
            r#"Tabs(selection: draft.mode) {{
                Tab(value: Mode::Fast, label: tr! {{ "en" => "Fast", "ja" => "速い" }}{props}) {{ Spacer }}
            }}"#
        )
    };
    let compiled =
        compile_ui(&wrap(&tab(r#", icon: "hare", display: icon"#))).unwrap_or_else(|errors| {
            panic!(
                "{}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
    let mut displays = Vec::new();
    compiled.app.walk(&mut |node, _| {
        if let ir::Node::Element(element) = node
            && element.kind == "Tab"
        {
            displays.push(element.keyword("display"));
        }
    });
    assert_eq!(displays, [Some("icon")]);
    assert!(errors(&tab(", display: icon")).contains("needs an `icon`"));
    assert!(
        errors(&tab(r#", icon: "hare", display: title"#))
            .contains("expected one of: title_and_icon, icon")
    );
}

#[test]
fn diagnostics_cover_the_documented_failures() {
    let cases = [
        (
            r#"Text(content: tr! { "en" => "Hello" })"#,
            "error[B102]: Missing translation\nMissing language: ja",
        ),
        (r#"Text(content: "Hello")"#, "error[B103]"),
        (
            r#"Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" })"#,
            "error[B301]",
        ),
        (
            r#"Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" }) => app.launch()"#,
            "has no command `launch`",
        ),
        (
            r#"TextInput(id: t, label: tr! { "en" => "T", "ja" => "T" }, value: app.title)"#,
            "controls only write to session state",
        ),
        (
            r#"Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" }) => app.add(draft.name)"#,
            "argument `amount` must be int, found text",
        ),
        (
            r#"match draft.mode { Mode::Fast => { Spacer } }"#,
            "non-exhaustive match; missing Mode::Slow",
        ),
        // Swift's `default` and Kotlin's `else` come last.
        (
            r#"match draft.mode { _ => { Spacer } Mode::Fast => { Spacer } }"#,
            "`_` must be the last arm of a `match`",
        ),
        (
            r#"Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" }) => windows.help.open()"#,
            "window `help` is not declared",
        ),
        (
            r#"Text(content: draft.on)"#,
            "bool has no text presentation",
        ),
        (
            r#"Text(content: tr! { "en" => "{a}", "ja" => "{b}"; a: app.count })"#,
            "error[B104]: every translation must use the same placeholders",
        ),
        (
            r#"Text(content: tr! { "en" => "{n}", "ja" => "{n}" })"#,
            "error[B104]: placeholder `{n}` has no argument",
        ),
        (
            r#"Text(content: tr! { "en" => "Hi", "ja" => "やあ"; n: app.count })"#,
            "error[B104]: argument `n` is not used",
        ),
        (
            r#"Text(content: tr! { "en" => "Hi", "ja" => "やあ", "fr" => "Salut" })"#,
            "error[B101]: language tag `fr` is not in [languages].supported",
        ),
        (
            r#"Text(content: tr! { "en" => "Hi", "en" => "Hey", "ja" => "やあ" })"#,
            "error[B101]: language `en` is translated twice",
        ),
        (r#"page(app: app, windows: windows)"#, "recursively"),
        (r#"missing_page()"#, "unknown component `missing_page`"),
        (
            r#"Column { Switch(id: a, label: tr! { "en" => "A", "ja" => "A" }, value: draft.on) Switch(id: a, label: tr! { "en" => "B", "ja" => "B" }, value: draft.on) }"#,
            "control id `a` is used twice",
        ),
    ];
    for (body, expected) in cases {
        let output = errors(body);
        assert!(
            output.contains(expected),
            "`{body}` should report `{expected}`, got:\n{output}"
        );
    }
}

const CONTENT_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub enum Notice {
        #[label(tr! { "en" => "Saved {title}", "ja" => "{title} を保存しました" })]
        Saved {
            #[content]
            title: String,
        },
        #[label(tr! { "en" => "{n, plural, one {# file} other {# files}} due {day, date, MMM d}", "ja" => "{n} 件、{day, date, M月d日}まで" })]
        Due { n: i64, day: CalendarDate },
    }

    #[state]
    pub struct State {
        pub count: i64,
        #[content]
        pub title: String,
        pub status: String,
        pub due: CalendarDate,
        pub notice: Notice,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
    }
}
"#;

fn content_ui(body: &str) -> String {
    format!(
        r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub name: String,
}}

#[component]
pub fn app(app: demo::Client) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                page(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn heading(#[content] title: String, note: String) -> impl View {{
    ui! {{ Text(content: title) }}
}}

#[component]
pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
    )
}

#[test]
fn shown_text_is_declared_content_and_arguments_fit_their_format() {
    let valid = r#"Column {
        Text(content: app.title)
        Text(content: draft.name)
        Text(content: app.notice)
        heading(title: app.title, note: app.status)
        Text(content: tr! { "en" => "{n, plural, =0 {no files} one {# file} other {# files}}", "ja" => "{n} 件"; n: app.count })
        Text(content: tr! { "en" => "Due {day, date, EEE, MMM d}", "ja" => "{day, date, M月d日}まで"; day: app.due })
        Text(content: tr! { "en" => "{t, duration, m:ss} left", "ja" => "残り {t, duration, m:ss}"; t: app.count })
        Text(content: tr! { "en" => "Saved {title}", "ja" => "{title} を保存"; title: app.title })
    }"#;
    compile_project(CONTENT_PROTOCOL, &content_ui(valid)).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let cases = [
        (
            r#"Text(content: app.status)"#,
            "error[B105]: `app.status` is shown as it is",
        ),
        (
            r#"Text(content: tr! { "en" => "Now {s}", "ja" => "今 {s}"; s: app.status })"#,
            "error[B105]: `app.status`",
        ),
        (
            r#"Text(content: tr! { "en" => "Now {s}", "ja" => "今 {s}"; s: "busy" })"#,
            "error[B105]: fixed text belongs in the translations",
        ),
        (
            r#"heading(title: app.status, note: app.status)"#,
            "error[B105]: `title` of `heading`",
        ),
        (
            r#"Text(content: tr! { "en" => "{n, plural, other {# files}}", "ja" => "{n} 件"; n: app.count })"#,
            "error[B104]: the `en` text needs the plural branch `one` of `n`",
        ),
        (
            r#"Text(content: tr! { "en" => "{n, plural, one {# x} other {# xs}}", "ja" => "{n}"; n: app.title })"#,
            "error[B104]: `{n, plural, …}` needs a number, found text",
        ),
        (
            r#"Text(content: tr! { "en" => "{d, date, MMM d}", "ja" => "{d, date, M月d日}"; d: app.count })"#,
            "error[B104]: `{d, date, …}` needs a `CalendarDate`, found int",
        ),
        (
            r#"Text(content: tr! { "en" => "{d}", "ja" => "{d}"; d: app.due })"#,
            "error[B104]: `{d}` is a date",
        ),
        (
            r#"Text(content: app.due)"#,
            "a date is written in the reader's language with `tr!`",
        ),
    ];
    for (body, expected) in cases {
        let output = match compile_project(CONTENT_PROTOCOL, &content_ui(body)) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(
            output.contains(expected),
            "`{body}` should report `{expected}`, got:\n{output}"
        );
    }
}

#[test]
fn diagnostics_point_at_the_declaration() {
    let output = errors(r#"Text(content: "Hello")"#);
    assert!(output.contains("--> demo-ui/src/lib.rs:"), "{output}");
}

#[test]
fn a_cached_component_caches_a_plain_stack() {
    let cached = |body: &str| {
        wrap(body).replace(
            "#[component]\npub fn page(",
            "#[component(cached)]\npub fn page(",
        )
    };
    let compiled = compile_ui(&cached("Stack { Spacer }")).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let page = compiled.app.components.iter().find(|c| c.name == "page");
    assert!(page.unwrap().cached);

    // Any other root is a misuse every backend reports, at the root.
    for (body, expected) in [
        (
            "Column { Spacer }",
            "needs the body to be one `Stack { … }`",
        ),
        (
            "Stack(under_bars: true) { Spacer }",
            "cannot cache a `Stack` with `under_bars`",
        ),
    ] {
        let output = match compile_ui(&cached(body)) {
            Ok(_) => panic!("expected cached `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(output.contains(expected), "{output}");
        assert!(output.contains("--> demo-ui/src/lib.rs:36:"), "{output}");
    }
}

#[test]
fn protocol_labels_follow_project_languages() {
    let protocol = PROTOCOL.replace(r#", "ja" => "速い""#, "");
    let output = match compile_project(&protocol, &wrap("Spacer")) {
        Ok(_) => panic!("a protocol label without `ja` must fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    assert!(output.contains("error[B102]"), "{output}");
    assert!(output.contains("demo-protocol/src/lib.rs"), "{output}");
}

/// A target registered from outside the compiler consumes the same IR.
mod independent_target {
    use super::*;
    use bern_target_api::{
        BuildContext, BuildPlan, ColorSource, GeneratedFile, Registry, Target, TargetConfig,
        TargetDescriptor, WindowCapabilities, check_common,
    };

    struct Outline;

    impl Target for Outline {
        fn descriptor(&self) -> TargetDescriptor {
            TargetDescriptor {
                styles: &[],
                motion: &[],
                window_chrome: false,
                text_marks: false,
                dynamic_items: false,
                features: &[],
                id: "outline-test",
                ui: "outline",
                platforms: &["test"],
                version: "0",
                ir_versions: IR_VERSION..=IR_VERSION,
                color_source: ColorSource::BernTheme,
                components: &["Form", "Section", "Text"],
                windows: WindowCapabilities {
                    native: false,
                    virtual_windows: true,
                    floating: false,
                },
                channels: &[],
                media: None,
            }
        }
        fn check(&self, app: &ir::Application, _: &TargetConfig) -> Vec<Diagnostic> {
            check_common(self, app)
        }
        fn generate(
            &self,
            app: &ir::Application,
            _: &BuildContext,
        ) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
            let outline: Vec<String> = app.components.iter().map(|c| c.name.clone()).collect();
            Ok(vec![GeneratedFile::text("outline.txt", outline.join("\n"))])
        }
        fn plan(
            &self,
            _: &ir::Application,
            _: &BuildContext,
        ) -> Result<BuildPlan, Vec<Diagnostic>> {
            Ok(BuildPlan::default())
        }
    }

    #[test]
    fn targets_without_idle_control_warn_that_idleness_stays_on() {
        let compiled = compile_project(
            MEDIA_PROTOCOL,
            &media_project(
                r#", idle_after: 3, idle_enabled: draft.name == """#,
                "",
                "Spacer",
            ),
        )
        .unwrap_or_else(|errors| panic!("{errors:?}"));
        let messages: Vec<String> = Outline
            .check(
                &compiled.app,
                &TargetConfig {
                    name: "outline".into(),
                    platform: "test".into(),
                    ui: None,
                    web_mode: None,
                    web_extension: None,
                    webview: None,
                    javascript: false,
                    android: None,
                    channels: vec![],
                    frontends: vec![],
                    web_ui: None,
                    page_only: false,
                    separate_packages: false,
                    devices: Vec::new(),
                    abis: vec![],
                    installer: None,
                },
            )
            .iter()
            .map(ToString::to_string)
            .collect();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("ignores `idle_enabled` of window `main`")),
            "{messages:?}"
        );
    }

    #[test]
    fn new_targets_register_without_compiler_changes() {
        let config = config::load(&showcase()).unwrap();
        let app = compile(&config).ok().unwrap().app;
        let mut registry = Registry::new();
        registry.register(Box::new(Outline));
        let target = registry
            .resolve(&TargetConfig {
                name: "outline".into(),
                platform: "test".into(),
                ui: Some("outline".into()),
                web_mode: None,
                web_extension: None,
                webview: None,
                javascript: false,
                android: None,
                channels: vec![],
                frontends: vec![],
                web_ui: None,
                page_only: false,
                separate_packages: false,
                devices: Vec::new(),
                abis: vec![],
                installer: None,
            })
            .unwrap();
        // The outline target lacks most components and reports each one
        // with its source location instead of generating partial UI.
        let problems = target.check(&app, &TargetConfig::default());
        assert!(
            problems
                .iter()
                .any(|d| d.message.contains("does not support `SplitView`"))
        );
        // Video needs a media backend the target does not have.
        assert!(
            problems
                .iter()
                .any(|d| d.message.contains("has no media backend"))
        );
        assert!(
            problems.iter().all(|d| d.location.is_some()),
            "diagnostics without location: {:#?}",
            problems
                .iter()
                .filter(|d| d.location.is_none())
                .collect::<Vec<_>>()
        );
        // A floating window needs a target that can draw one.
        let mut floating = app.clone();
        floating.windows.windows[1].presentation = ir::Presentation::Floating;
        let problems = target.check(&floating, &TargetConfig::default());
        assert!(problems.iter().any(|d| {
            d.message
                .contains("window `settings` requests floating presentation")
        }));
    }

    #[test]
    fn targets_name_the_features_they_lack() {
        let app = with_engine_pictures(
            r#"Column {
                Canvas(height: 80, label: tr! { "en" => "Header", "ja" => "ヘッダー" }) {
                    Shape(kind: rect, fill_from: app.poster, fade: down)
                }
                Image(source: app.cover, width: 100)
                Button(id: open, label: tr! { "en" => "Open", "ja" => "開く" }, pick: draft.file) => app.add(1)
                ScrollView(snap: start) {
                    Text(content: app.title, scroll_scale: 1.1)
                }
                Column(stagger: 0.03) { Spacer(appear: fade) }
                Rail { Spacer(at: 0.5) }
                PopoverButton(id: more, label: tr! { "en" => "More", "ja" => "その他" }) { Spacer }
            }"#,
        )
        .unwrap_or_else(|errors| panic!("{errors:?}"))
        .app;
        let problems = check_common(&Outline, &app);
        for expected in [
            "target `outline-test` cannot show pictures from a `MediaSource`",
            "target `outline-test` cannot fill a shape from a picture or fade it",
            "target `outline-test` cannot ask for a file with `pick:`",
            "target `outline-test` cannot snap a scroll view to its items",
            "target `outline-test` does not follow scrolling with `scroll_scale`: items keep their look",
            "target `outline-test` does not stagger: children appear together",
            "target `outline-test` cannot place elements on a `Rail`",
            "target `outline-test` cannot build a `PopoverButton`",
        ] {
            assert!(
                problems.iter().any(|d| d.message.contains(expected)),
                "{expected}: {problems:?}"
            );
        }
    }

    #[test]
    fn elements_placed_directly_in_a_window_are_checked() {
        let hi = r#"Text(content: tr! { "en" => "Hi", "ja" => "やあ" })"#;
        let source = wrap(hi).replace(
            "page(app: app, windows: windows)",
            &format!(
                r#"Column(stagger: 0.03) {{
                    page(app: app, windows: windows)
                    Rail {{ Spacer(at: 0.5) }}
                    PopoverButton(id: more, label: tr! {{ "en" => "More", "ja" => "その他" }}) {{ {hi} }}
                    Button(id: grow, label: tr! {{ "en" => "Grow", "ja" => "拡大" }}) {{ {hi} }} => app.add(1)
                }}"#
            ),
        );
        let app = compile_ui(&source)
            .unwrap_or_else(|errors| panic!("{errors:?}"))
            .app;
        let problems = check_common(&Outline, &app);
        for expected in [
            "target `outline-test` does not support `Column`",
            "target `outline-test` does not support `Rail`",
            "target `outline-test` cannot place elements on a `Rail`",
            "target `outline-test` cannot build a `PopoverButton`",
            "target `outline-test` does not stagger: children appear together",
            "target `outline-test` cannot build a `Button` that shows content instead of its label",
        ] {
            assert!(
                problems.iter().any(|d| d.message.contains(expected)),
                "{expected}: {problems:?}"
            );
        }
        // Each points at the element in the window.
        let column = problems
            .iter()
            .find(|d| d.message.contains("does not support `Column`"))
            .unwrap();
        assert!(column.location.is_some(), "{column:?}");
    }
}

/// A library that lacks a language the application requires is rejected
/// with the same B102 rule, naming the library and its version.
#[test]
fn libraries_must_cover_the_application_languages() {
    let dir = std::env::temp_dir().join(format!(
        "bern-library-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let widgets = dir.join("widgets");
    std::fs::create_dir_all(widgets.join("src")).unwrap();
    std::fs::write(
        widgets.join("Cargo.toml"),
        "[package]\nname = \"widgets\"\nversion = \"2.3.0\"\n",
    )
    .unwrap();
    std::fs::write(
        widgets.join("Bern.toml"),
        "[library]\npackage = \"widgets\"\nsources = [\"src/lib.rs\"]\n\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n",
    )
    .unwrap();
    std::fs::write(
        widgets.join("src/lib.rs"),
        r#"
        #[component]
        pub fn badge(count: i64) -> impl View {
            ui! { Text(content: tr! { "en" => "{n} new"; n: count }) }
        }
        "#,
    )
    .unwrap();
    let library = config::load_library(&widgets.join("Bern.toml")).unwrap();
    let described = compile_library(&library).unwrap();
    assert_eq!(described.version, "2.3.0");
    assert_eq!(described.components[0].module, vec!["widgets"]);
    // The application requires `en` and `ja`.
    let app = config::load(&showcase()).unwrap();
    let mut app = app;
    app.languages = vec!["en".into(), "ja".into()];
    let problems = check_library(&described, &app);
    let output = problems
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        output.contains("error[B102]") && output.contains("widgets 2.3.0") && output.contains("ja"),
        "{output}"
    );
    // A library cannot hold engine clients or session state.
    std::fs::write(
        widgets.join("src/lib.rs"),
        r#"
        #[component]
        pub fn panel(app: demo::Client) -> impl View { ui! { Spacer } }
        "#,
    )
    .unwrap();
    let errors =
        compile_library(&config::load_library(&widgets.join("Bern.toml")).unwrap()).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("value parameters only"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

const MEDIA_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub clip: Option<MediaSource>,
        pub saved: String,
    }

    #[commands]
    pub trait Commands {
        fn save(&mut self, name: String) -> Result<(), CommandError>;
    }
}
"#;

/// A project with application players, a media page and close checks.
fn media_project(window_props: &str, window_action: &str, body: &str) -> String {
    format!(
        r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub name: String,
}}

#[bern::session]
pub struct Other {{
    pub note: String,
}}

#[bern::players]
pub struct Players {{
    /// The application's preview player.
    pub preview: Player,
}}

#[component]
pub fn app(
    app: demo::Client,
    windows: AppWindows,
    players: Players,
    #[session] draft: Draft,
    #[session] other: Other,
) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open{window_props}) {{
                page(app: app, players: players)
            }}{window_action}
            Window(id: notes, title: tr! {{ "en" => "Notes", "ja" => "メモ" }}) {{
                notes_page()
            }}
        }}
    }}
}}

#[component]
pub fn notes_page(#[session] other: Other) -> impl View {{
    ui! {{ TextInput(id: note, label: tr! {{ "en" => "Note", "ja" => "メモ" }}, value: other.note) }}
}}

#[component]
pub fn page(app: demo::Client, players: Players, #[session] draft: Draft) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
    )
}

fn media_errors(window_props: &str, window_action: &str, body: &str) -> String {
    match compile_project(
        MEDIA_PROTOCOL,
        &media_project(window_props, window_action, body),
    ) {
        Ok(_) => panic!("expected `{window_props}` / `{body}` to fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

const CLOSE_CHECK: &str = r#", confirm_close: draft.name != app.saved, close_message: tr! { "en" => "Save the name?", "ja" => "名前を保存しますか？" }"#;

#[test]
fn video_players_and_close_checks_lower_to_ir() {
    let compiled = compile_project(
        MEDIA_PROTOCOL,
        &media_project(
            CLOSE_CHECK,
            " => app.save(draft.name)",
            r#"Column {
                Video(id: clip, source: app.clip, fit: cover)
                Video(id: preview, player: players.preview, controls: none, label: tr! { "en" => "Preview", "ja" => "プレビュー" })
                Button(id: play, label: tr! { "en" => "Play", "ja" => "再生" }) => players.preview.play()
                Button(id: seek, label: tr! { "en" => "Start", "ja" => "最初" }) => players.preview.seek(0)
                if let Some(clip) = app.clip {
                    Button(id: open, label: tr! { "en" => "Open", "ja" => "開く" }) => players.preview.open(clip)
                }
                TextInput(id: name, label: tr! { "en" => "Name", "ja" => "名前" }, value: draft.name)
            }"#,
        ),
    )
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
        )
    });
    let app = &compiled.app;
    assert_eq!(
        app.players,
        vec![ir::PlayerDef {
            id: "preview".into(),
            doc: "The application's preview player.".into()
        }]
    );
    assert!(app.uses_media());
    assert!(app.types.record_def(bern_media::MEDIA_SOURCE).is_some());
    let main = app.window("main").unwrap();
    let close = main.close.as_ref().expect("close check");
    assert_eq!(close.when.sessions(), vec!["Draft".to_string()]);
    assert!(matches!(close.save, Some(ir::Action::Engine { .. })));
    assert!(app.window("notes").unwrap().close.is_none());
    let page = app.component("page").unwrap();
    let mut actions = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && let Some(ir::Action::Media { player, op, .. }) = &element.action
        {
            actions.push((player.clone(), *op));
        }
    });
    assert_eq!(
        actions,
        vec![
            ("preview".to_string(), ir::MediaOp::Play),
            ("preview".to_string(), ir::MediaOp::Seek),
            ("preview".to_string(), ir::MediaOp::Open),
        ]
    );
}

#[test]
fn video_and_close_diagnostics() {
    let video = [
        (r#"Video(id: v)"#, "exactly one of `source:`"),
        (
            r#"Video(id: v, source: app.clip, player: players.preview)"#,
            "exactly one of `source:`",
        ),
        (
            r#"Video(id: v, source: app.count)"#,
            "`source` needs a MediaSource or Option<MediaSource>, found int",
        ),
        (
            r#"Video(id: v, player: players.extra)"#,
            "player `extra` is not declared",
        ),
        (
            r#"Button(id: b, label: tr! { "en" => "B", "ja" => "B" }) => players.preview.rewind()"#,
            "players support open, play, pause, seek, set_volume, set_muted",
        ),
        (
            r#"Button(id: b, label: tr! { "en" => "B", "ja" => "B" }) => players.preview.seek(draft.name)"#,
            "argument `position_ms` must be int, found text",
        ),
        (
            r#"Text(content: players.preview)"#,
            "read a field of the player, such as `players.preview.position`",
        ),
        (
            r#"Text(content: players.preview.speed)"#,
            "read a field of the player, such as `players.preview.position`",
        ),
        (
            r#"Text(content: players.extra.position)"#,
            "player `extra` is not declared",
        ),
    ];
    for (body, expected) in video {
        let output = media_errors("", "", body);
        assert!(
            output.contains(expected),
            "`{body}` should report `{expected}`, got:\n{output}"
        );
    }
    let close = [
        (
            r#", confirm_close: draft.name != """#,
            "",
            "declared together",
        ),
        ("", " => app.save(draft.name)", "needs `confirm_close:`"),
        (
            r#", confirm_close: other.note != "", close_message: tr! { "en" => "Discard?", "ja" => "破棄しますか？" }"#,
            "",
            "reads `Other`, which this window does not own",
        ),
        (
            CLOSE_CHECK,
            " => windows.notes.open()",
            "must be an engine command",
        ),
    ];
    for (props, action, expected) in close {
        let output = media_errors(props, action, "Spacer");
        assert!(
            output.contains(expected),
            "`{props}{action}` should report `{expected}`, got:\n{output}"
        );
    }
    let declared = MEDIA_PROTOCOL.replace(
        "#[state]",
        "#[value]\n    pub struct MediaSource { pub url: String }\n\n    #[state]",
    );
    let output = match compile_project(&declared, &media_project("", "", "Spacer")) {
        Ok(_) => panic!("declaring MediaSource must fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    assert!(
        output.contains("`MediaSource` is a framework type"),
        "{output}"
    );
}

const QUERY_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "Fast", "ja" => "速い" })]
        Fast,
        #[label(tr! { "en" => "Slow", "ja" => "遅い" })]
        Slow,
    }

    #[value]
    pub struct Hit {
        pub id: i64,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub count: i64,
        #[content]
        pub title: String,
        pub mode: Mode,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
    }

    #[queries]
    pub trait Queries {
        #[reads(count)]
        fn find(&self, text: String, answer: Answer<Vec<Hit>>);
        fn first(&self, text: String, answer: Answer<Option<Hit>>);
        fn total(&self, answer: Answer<i64>);
    }
}
"#;

fn query_errors(body: &str) -> String {
    match compile_project(QUERY_PROTOCOL, &wrap(body)) {
        Ok(_) => panic!("expected `{body}` to fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[test]
fn query_bindings_lower_with_typed_templates() {
    let compiled = compile_project(
        QUERY_PROTOCOL,
        &wrap(
            r#"Column {
            Query(
                id: hits,
                query: app.find(draft.name),
                presented: !draft.on,
                loading: tr! { "en" => "Searching…", "ja" => "検索中…" },
                empty: tr! { "en" => "No hits for {text}", "ja" => "{text} は見つかりません"; text: draft.name },
                icon: "magnifyingglass"
            ) |hits| {
                QueryStatusHeader {
                    if draft.on { Switch(id: tab, label: draft.name, value: draft.on) }
                }
                ScrollView {
                    Switch(id: tab, label: draft.name, value: draft.on)
                    ForEach(items: hits, key: id) |hit| { Text(content: hit.title) }
                }
            }
            Query(id: best, query: app.first(draft.name), empty: tr! { "en" => "None", "ja" => "なし" }) |hit| {
                Text(content: hit.title)
            }
            Query(id: total, query: app.total()) |draft| {
                QueryStatusHeader { Text(content: draft.name) }
                Text(content: draft)
            }
        }"#,
        ),
    )
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n")
        )
    });
    let app = &compiled.app;
    let find = app.protocol.command("demo.find").unwrap().1;
    assert!(find.is_query());
    assert_eq!(find.reads, vec!["count"]);
    let page = app.component("page").unwrap();
    let mut queries = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.kind == "Query"
        {
            queries.push(element.clone());
        }
    });
    assert_eq!(queries.len(), 3);
    let hits = &queries[0];
    assert_eq!(hits.id.as_deref(), Some("hits"));
    let condition = hits.query_presentation().unwrap();
    assert_eq!(condition.ty, Type::Bool);
    assert!(matches!(condition.kind, ir::ExprKind::Not { .. }));
    assert!(queries[1].query_presentation().is_none());
    let binding = hits.query("query").unwrap();
    assert_eq!(binding.query, 1);
    assert_eq!(binding.args.len(), 1);
    let hit = Type::Record { name: "Hit".into() };
    assert_eq!(binding.result, Type::list(hit.clone()));
    assert_eq!(hits.template.as_ref().unwrap().ty, Type::list(hit.clone()));
    assert!(hits.text("empty").is_some() && hits.text("loading").is_some());
    let (header, body) = hits.query_children();
    assert!(matches!(header, Some([ir::Node::If(_)])));
    assert!(matches!(body, [ir::Node::Element(e)] if e.kind == "ScrollView"));
    assert!(queries[1].query_children().0.is_none());
    // An optional result shows the value inside it.
    assert_eq!(queries[1].template.as_ref().unwrap().ty, hit);
    assert_eq!(queries[2].template.as_ref().unwrap().ty, Type::Int);
}

#[test]
fn query_diagnostics() {
    let cases = [
        (
            r#"Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" }) => app.find(draft.name)"#,
            "`find` is a query",
        ),
        (
            r#"Query(id: q, query: app.add(1)) |x| { Spacer }"#,
            "`add` is a command",
        ),
        (
            r#"Query(id: q, query: app.lookup(1)) |x| { Spacer }"#,
            "has no query `lookup`",
        ),
        (
            r#"Query(id: q, query: app.total(), empty: tr! { "en" => "None", "ja" => "なし" }) |n| { Spacer }"#,
            "`empty:` needs a query whose result can be empty",
        ),
        (
            r#"Query(id: q, query: app.find(draft.on)) |x| { Spacer }"#,
            "argument `text` must be text, found bool",
        ),
        (
            r#"Query(id: q, query: app.find(draft.name)) |hits| { Text(content: hits) }"#,
            "has no text presentation",
        ),
        (
            r#"Query(id: q, query: windows.main.find(draft.name)) |x| { Spacer }"#,
            "not the typed engine client",
        ),
        (
            r#"Query(id: q, query: app.total(), presented: draft.name) |n| { Spacer }"#,
            "this property must be bool, found text",
        ),
        (
            r#"Query(id: q, query: app.total(), presented: n == 0) |n| { Spacer }"#,
            "unknown binding `n`",
        ),
        (
            "Query(id: q, query: app.total()) |n| { QueryStatusHeader { Text(content: n) } Spacer }",
            "unknown binding `n`",
        ),
        (r#"Query(id: q, query: app.total())"#, "needs a template"),
        (
            r#"Text(content: app.find(draft.name))"#,
            "calls are not allowed",
        ),
    ];
    for (body, expected) in cases {
        let output = query_errors(body);
        assert!(
            output.contains(expected),
            "`{body}` should report `{expected}`, got:\n{output}"
        );
    }
}

#[test]
fn query_status_header_shape_and_control_ids() {
    let query = |body: &str| format!("Query(id: q, query: app.total()) |n| {{ {body} }}");
    let header = "QueryStatusHeader { Spacer }";
    for invalid in [
        header.to_owned(),
        query(&format!("Spacer {header}")),
        query(&format!("{header} {header}")),
        query(&format!("if draft.on {{ {header} }}")),
        query(&format!("Column {{ {header} }}")),
    ] {
        assert!(
            query_errors(&invalid).contains("first direct child of `Query`"),
            "{invalid}"
        );
    }
    for invalid in [
        "QueryStatusHeader {}",
        "QueryStatusHeader { Spacer Spacer }",
    ] {
        assert!(
            query_errors(&query(invalid)).contains("`QueryStatusHeader` takes exactly one child")
        );
    }
    let control = "Switch(id: tab, label: draft.name, value: draft.on)";
    let with_header = query(&format!("QueryStatusHeader {{ {control} }} Spacer"));
    for invalid in [
        format!("Column {{ {control} {with_header} }}"),
        format!("Column {{ {with_header} {control} }}"),
        query(&format!(
            "QueryStatusHeader {{ Column {{ {control} {control} }} }} Spacer"
        )),
        query(&format!("{header} {control} {control}")),
    ] {
        assert!(
            query_errors(&invalid).contains("control id `tab` is used twice"),
            "{invalid}"
        );
    }
}

/// Phase four: adaptive layouts and feature contracts.
mod contracts {
    use super::*;

    const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
        fn reset(&mut self) -> Result<(), CommandError>;
    }
}
"#;

    const LAYOUTS: &str = "\n[layouts]\ncompact_below = 600\n";

    const ADD: &str = r#"Button(id: add, label: tr! { "en" => "Add", "ja" => "追加" }, feature: PageFeature::Add) => app.add(1)"#;

    fn project(features: &str, body: &str) -> String {
        format!(
            r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub on: bool,
}}

#[bern::features]
pub enum PageFeature {{
    /// Add one.
    #[commands(add)]
    {features}
    Add,
}}

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                Column {{
                    page(app: app)
                    other(app: app)
                }}
            }}
        }}
    }}
}}

#[component(features = PageFeature)]
pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {{
    ui! {{
        {body}
    }}
}}

#[component]
pub fn other(app: demo::Client) -> impl View {{
    ui! {{ Spacer }}
}}
"#
        )
    }

    fn compiled(features: &str, body: &str) -> Compiled {
        compile_project_with(PROTOCOL, &project(features, body), LAYOUTS).unwrap_or_else(|errors| {
            panic!(
                "{}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        })
    }

    fn failure(features: &str, body: &str, manifest: &str) -> String {
        match compile_project_with(PROTOCOL, &project(features, body), manifest) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    /// The report on `platform`, as text.
    fn report(compiled: &Compiled, platform: &str) -> String {
        bern_target_api::feature_report(&compiled.app, platform)
            .diagnostics
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn layouts(compact: &str, expanded: &str) -> String {
        format!(
            "Adaptive(id: choice) {{ Layout(size: expanded) {{ {expanded} }} Layout(size: compact) {{ {compact} }} }}"
        )
    }

    #[test]
    fn a_feature_reached_in_every_size_is_covered() {
        let menu = format!(
            r#"Menu(id: more, label: tr! {{ "en" => "More", "ja" => "その他" }}) {{ {} }}"#,
            ADD.replace("Button", "MenuItem")
        );
        let compiled = compiled("", &layouts(&menu, ADD));
        let contract = &compiled.app.contracts[0];
        assert_eq!(contract.component, "page");
        let feature = &contract.features[0];
        assert_eq!(feature.commands, ["demo.add"]);
        for size in &feature.coverage {
            assert_eq!(
                size.coverage,
                ir::Coverage::Covered {
                    entries: vec!["page.add".into()]
                },
                "{size:?}"
            );
        }
        assert!(report(&compiled, "macos").is_empty());
    }

    #[test]
    fn a_feature_missing_in_one_size_is_b201() {
        let compiled = compiled("", &layouts("Spacer", ADD));
        let output = report(&compiled, "macos");
        assert!(
            output.contains("error[B201]: Feature missing in adaptive layout\nContract: PageFeature\nFeature: Add\ncompact: missing"),
            "{output}"
        );
        assert!(!output.contains("expanded: missing"), "{output}");
    }

    #[test]
    fn a_business_entry_without_a_feature_is_b202() {
        let body = format!(
            r#"Column {{ {ADD} Button(id: reset, label: tr! {{ "en" => "Reset", "ja" => "リセット" }}) => app.reset() }}"#
        );
        let output = failure("", &body, LAYOUTS);
        assert!(output.contains("error[B202]"), "{output}");
        assert!(
            output.contains("`page.reset` runs `demo.reset`"),
            "{output}"
        );
    }

    #[test]
    fn a_conditional_entry_is_unproven_b203_or_guaranteed_b206() {
        let body = format!("if draft.on {{ {ADD} }}");
        let output = report(&compiled("", &body), "macos");
        assert!(output.contains("error[B203]"), "{output}");
        let output = report(
            &compiled(r#"#[guaranteed("shown whenever the draft is on")]"#, &body),
            "macos",
        );
        assert!(output.contains("warning[B206]"), "{output}");
        assert!(!output.contains("error"), "{output}");
    }

    #[test]
    fn every_branch_reaching_a_feature_is_proven() {
        let body = format!(
            "if draft.on {{ {ADD} }} else {{ {} }}",
            ADD.replace("id: add", "id: add_too")
        );
        let compiled = compiled("", &body);
        assert!(report(&compiled, "macos").is_empty());
        assert!(matches!(
            compiled.app.contracts[0].features[0].coverage[0].coverage,
            ir::Coverage::Covered { .. }
        ));
    }

    #[test]
    fn wrong_commands_and_stray_features_are_b204() {
        let body = r#"Button(id: reset, label: tr! { "en" => "Reset", "ja" => "リセット" }, feature: PageFeature::Add) => app.reset()"#;
        let output = failure("", body, LAYOUTS);
        assert!(output.contains("error[B204]"), "{output}");
        assert!(
            output.contains("the feature is implemented by demo.add"),
            "{output}"
        );
        let stray = project("", ADD).replace(
            "ui! { Spacer }",
            r#"ui! { Button(id: x, label: tr! { "en" => "X", "ja" => "X" }, feature: PageFeature::Add) => app.add(1) }"#,
        );
        let output = match compile_project_with(PROTOCOL, &stray, LAYOUTS) {
            Ok(_) => panic!("a feature outside its scope must fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(output.contains("error[B204]"), "{output}");
        assert!(
            output.contains("outside the scope of contract `PageFeature`"),
            "{output}"
        );
    }

    #[test]
    fn an_exemption_applies_to_its_platform_only_b205() {
        let compiled = compiled(
            r#"#[exempt(macos, "no such control on this platform")]"#,
            "Spacer",
        );
        let output = report(&compiled, "macos");
        assert!(output.contains("note[B205]"), "{output}");
        assert!(!output.contains("error"), "{output}");
        assert!(report(&compiled, "browser").contains("error[B201]"));
    }

    #[test]
    fn adaptive_needs_every_size_b401_and_breakpoints_b402() {
        let only_expanded = format!("Adaptive {{ Layout(size: expanded) {{ {ADD} }} }}");
        let output = failure("", &only_expanded, LAYOUTS);
        assert!(
            output.contains("error[B401]: `Adaptive` needs exactly one `Layout(size: compact)`"),
            "{output}"
        );
        let output = failure("", &layouts(ADD, ADD), "");
        assert!(output.contains("error[B402]"), "{output}");
    }

    #[test]
    fn optional_sizes_need_their_breakpoints_and_borrow_layouts() {
        let medium = format!(
            "Adaptive(id: choice) {{ Layout(size: compact) {{ {ADD} }} Layout(size: medium) {{ {ADD} }} Layout(size: expanded) {{ {ADD} }} }}"
        );
        let output = failure("", &medium, LAYOUTS);
        assert!(
            output.contains("`Layout(size: medium)` needs `medium_below`"),
            "{output}"
        );
        let four = "\n[layouts]\ncompact_below = 600\nmedium_below = 1024\nexpanded_below = 1440\n";
        compile_project_with(PROTOCOL, &project("", &medium), four)
            .unwrap_or_else(|errors| panic!("{errors:?}"));
        // A size without a layout of its own shows the next larger one,
        // else the next smaller.
        use ir::LayoutSize::{Compact, Expanded, Large, Medium};
        assert_eq!(Medium.shown(&[Compact, Expanded]), Some(Expanded));
        assert_eq!(Large.shown(&[Compact, Expanded]), Some(Expanded));
        assert_eq!(Medium.shown(&[Compact, Medium, Expanded]), Some(Medium));
        let config = ir::LayoutConfig {
            compact_below: 600.0,
            medium_below: Some(1024.0),
            expanded_below: Some(1440.0),
        };
        assert_eq!(
            [599.0, 600.0, 1023.0, 1024.0, 1439.0, 1440.0].map(|width| config.size(width)),
            [Compact, Medium, Medium, Expanded, Expanded, Large]
        );
        // The window's size reads the same breakpoints.
        let padding = format!(
            "Column(padding: if window.large {{ 48 }} else if window.medium {{ 24 }} else {{ 16 }}) {{ {ADD} }}"
        );
        compile_project_with(PROTOCOL, &project("", &padding), four)
            .unwrap_or_else(|errors| panic!("{errors:?}"));
        let output = failure("", &padding, "");
        assert!(output.contains("error[B402]: `window.large`"), "{output}");
        let output = failure("", &padding, LAYOUTS);
        assert!(output.contains("needs `expanded_below`"), "{output}");
        let disordered = "\n[layouts]\ncompact_below = 600\nmedium_below = 500\n";
        let output = failure("", &padding, disordered);
        assert!(
            output.contains("[layouts].medium_below must be wider than compact_below"),
            "{output}"
        );
    }

    #[test]
    fn the_same_control_id_names_one_control_across_layouts() {
        // Duplicates within one layout are still errors.
        let twice = layouts(&format!("Column {{ {ADD} {ADD} }}"), ADD);
        let output = failure("", &twice, LAYOUTS);
        assert!(
            output.contains("control id `add` is used twice"),
            "{output}"
        );
    }

    const RESET: &str =
        r#"Button(id: reset, label: tr! { "en" => "Reset", "ja" => "リセット" }) => app.reset()"#;

    /// A second contract, `OtherFeature`, for `child` to be scoped by.
    const OTHER: &str = r#"
#[bern::features]
pub enum OtherFeature {
    #[commands(reset)]
    Reset,
}
"#;

    /// The contract project with `extra` declarations and one more
    /// component, `child`, declared with `attribute` and placing `body`.
    fn with_child(
        page: &str,
        attribute: &str,
        body: &str,
        extra: &str,
    ) -> Result<Compiled, Vec<Diagnostic>> {
        let source = format!(
            "{}{extra}\n{attribute}\npub fn child(app: demo::Client) -> impl View {{\n    ui! {{ {body} }}\n}}\n",
            project("", page)
        );
        compile_project_with(PROTOCOL, &source, LAYOUTS)
    }

    /// The diagnostics of a project that must fail, as text.
    fn text(result: Result<Compiled, Vec<Diagnostic>>) -> String {
        match result {
            Ok(_) => panic!("expected the project to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    /// The entries that reach a feature in one size.
    fn entries(coverage: &ir::Coverage) -> &[String] {
        match coverage {
            ir::Coverage::Covered { entries } | ir::Coverage::Conditional { entries } => entries,
            ir::Coverage::Missing => &[],
        }
    }

    #[test]
    fn a_feature_lowers_its_commands_sizes_and_reasons() {
        let compiled = compiled(
            r#"#[commands(reset, media.play)]
    #[guaranteed("shown whenever the page is")]
    #[exempt(linux, "no media keys")]"#,
            ADD,
        );
        let contract = &compiled.app.contracts[0];
        assert_eq!(contract.name, "PageFeature");
        let feature = &contract.features[0];
        assert_eq!(feature.name, "Add");
        assert_eq!(feature.doc, "Add one.");
        // Protocol commands by catalog id, media commands by their own.
        assert_eq!(feature.commands, ["demo.add", "demo.reset", "media.play"]);
        // Without `#[layouts]`, a feature is due in every required size.
        assert_eq!(
            feature.layouts,
            [ir::LayoutSize::Compact, ir::LayoutSize::Expanded]
        );
        assert_eq!(
            feature.guaranteed.as_deref(),
            Some("shown whenever the page is")
        );
        assert_eq!(feature.exemptions.len(), 1);
        assert_eq!(feature.exemptions[0].platform, "linux");
        assert_eq!(feature.exemptions[0].reason, "no media keys");
    }

    #[test]
    fn unknown_feature_commands_and_sizes_are_rejected() {
        for (features, expected) in [
            (
                "#[commands(launch)]",
                "`launch` is neither a command of the protocol nor a standard media command (`media.play`, …)",
            ),
            ("#[commands(media.fly)]", "`media.fly` is neither a command"),
            (
                "#[layouts(huge)]",
                "unknown layout size `huge`; sizes are compact, expanded and watch",
            ),
            // Contracts cover the required sizes and watch.
            (
                "#[layouts(medium)]",
                "sizes are compact, expanded and watch",
            ),
        ] {
            let output = failure(features, ADD, LAYOUTS);
            assert!(output.contains(expected), "{features}: {output}");
            assert!(output.contains("--> demo-ui/src/lib.rs:"), "{output}");
        }
    }

    #[test]
    fn a_feature_for_one_size_is_proven_in_that_size_only() {
        let compiled = compiled("#[layouts(expanded)]", &layouts("Spacer", ADD));
        let feature = &compiled.app.contracts[0].features[0];
        assert_eq!(feature.layouts, [ir::LayoutSize::Expanded]);
        assert_eq!(feature.coverage.len(), 1);
        assert_eq!(feature.coverage[0].size, ir::LayoutSize::Expanded);
        assert!(matches!(
            feature.coverage[0].coverage,
            ir::Coverage::Covered { .. }
        ));
        assert!(report(&compiled, "macos").is_empty());
    }

    #[test]
    fn a_feature_in_some_branches_only_stays_conditional() {
        let compiled = compiled("", &format!("if draft.on {{ {ADD} }} else {{ Spacer }}"));
        for size in &compiled.app.contracts[0].features[0].coverage {
            assert_eq!(
                size.coverage,
                ir::Coverage::Conditional {
                    entries: vec!["page.add".into()]
                },
                "{size:?}"
            );
        }
        assert!(report(&compiled, "macos").contains("error[B203]"));
    }

    #[test]
    fn components_a_scope_places_belong_to_it() {
        let compiled = with_child("child(app: app)", "#[component]", ADD, "")
            .unwrap_or_else(|errors| panic!("{errors:?}"));
        for size in &compiled.app.contracts[0].features[0].coverage {
            assert_eq!(
                size.coverage,
                ir::Coverage::Covered {
                    entries: vec!["child.add".into()]
                },
                "{size:?}"
            );
        }
        let output = text(with_child(
            "child(app: app)",
            "#[component]",
            &format!("Column {{ {ADD} {RESET} }}"),
            "",
        ));
        assert!(
            output.contains(
                "error[B202]: `child.reset` runs `demo.reset` inside the scope of contract `PageFeature`"
            ),
            "{output}"
        );
    }

    #[test]
    fn a_component_scoped_by_another_contract_answers_to_that_one() {
        let reset = RESET.replace(") =>", ", feature: OtherFeature::Reset) =>");
        let compiled = with_child(
            &format!("Column {{ {ADD} child(app: app) }}"),
            "#[component(features = OtherFeature)]",
            &reset,
            OTHER,
        )
        .unwrap_or_else(|errors| panic!("{errors:?}"));
        let coverage = |contract: &str| {
            let contract = compiled
                .app
                .contracts
                .iter()
                .find(|candidate| candidate.name == contract)
                .unwrap();
            assert_eq!(contract.features[0].coverage.len(), 2);
            entries(&contract.features[0].coverage[0].coverage).to_vec()
        };
        // The child's entries prove its own contract, not the page's.
        assert_eq!(coverage("PageFeature"), ["page.add"]);
        assert_eq!(coverage("OtherFeature"), ["child.reset"]);

        // A feature of the child's contract on the page is B204.
        let page = format!(
            "Column {{ {ADD} {} child(app: app) }}",
            reset.replace("id: reset", "id: again")
        );
        let output = text(with_child(
            &page,
            "#[component(features = OtherFeature)]",
            &reset,
            OTHER,
        ));
        assert!(
            output.contains(
                "error[B204]: `OtherFeature::Reset` belongs to contract `OtherFeature`, but `page.again` is in the scope of `PageFeature`"
            ),
            "{output}"
        );
    }

    #[test]
    fn an_entry_shared_by_two_scopes_is_reported_once() {
        let panel = r#"
#[component(features = OtherFeature)]
pub fn panel(app: demo::Client) -> impl View {
    ui! { child(app: app) }
}
"#;
        let output = text(with_child(
            &format!("Column {{ {ADD} child(app: app) }}"),
            "#[component]",
            RESET,
            &format!("{OTHER}{panel}"),
        ));
        assert_eq!(
            output.matches("`child.reset` runs `demo.reset`").count(),
            1,
            "{output}"
        );
    }

    #[test]
    fn a_scope_that_places_itself_is_reported_not_searched_forever() {
        // The page places itself, and so does a component it places.
        for (page, child) in [
            (format!("Column {{ {ADD} page(app: app) }}"), "Spacer"),
            (
                "child(app: app)".to_string(),
                &*format!("Column {{ {ADD} child(app: app) }}"),
            ),
        ] {
            let output = text(with_child(&page, "#[component]", child, ""));
            assert!(
                output.contains("components reference each other recursively"),
                "{output}"
            );
        }
    }

    #[test]
    fn a_feature_entry_runs_a_business_command_b204() {
        let flip = r#"Button(id: flip, label: tr! { "en" => "Flip", "ja" => "反転" }, feature: PageFeature::Add) => draft.on.toggle()"#;
        let output = failure("", &format!("Column {{ {ADD} {flip} }}"), LAYOUTS);
        assert!(
            output.contains(
                "error[B204]: `page.flip` names `PageFeature::Add` but runs no business command"
            ),
            "{output}"
        );
    }

    #[test]
    fn features_in_a_window_are_outside_every_scope_b204() {
        let source = project("", ADD).replace(
            "other(app: app)",
            &format!("other(app: app)\n{}", ADD.replace("id: add", "id: stray")),
        );
        let output = text(compile_project_with(PROTOCOL, &source, LAYOUTS));
        assert!(
            output.contains(
                "error[B204]: `PageFeature::Add` is used outside the scope of contract `PageFeature`"
            ),
            "{output}"
        );
    }
}

/// Compile `body` in a project that declares the resource `pics/a.png`.
fn with_picture(body: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let dir = write_project(
        PROTOCOL,
        &wrap(body),
        "\n[resources]\npaths = [\"pics/a.png\"]\n",
    );
    std::fs::create_dir_all(dir.join("pics")).unwrap();
    std::fs::write(dir.join("pics/a.png"), b"\x89PNG").unwrap();
    let config = config::load(&dir.join("Bern.toml"));
    let result = config.and_then(|config| compile(&config));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn images_progress_grids_and_stacks_lower_to_ir() {
    let compiled = with_picture(
        r#"Column {
            Image(source: "pics/a.png", label: tr! { "en" => "A", "ja" => "エー" }, width: 64)
            Progress(value: app.count, total: 10, label: tr! { "en" => "Done", "ja" => "完了" })
            Progress
            Grid(min_width: 100, gap: 4) {
                Stack(align: bottom_trailing) {
                    Image(source: "pics/a.png", width: 32, height: 32, fit: cover)
                    Spacer
                }
            }
        }"#,
    )
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let page = compiled.app.component("page").unwrap();
    let mut kinds = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            kinds.push(element.kind.clone());
            match element.kind.as_str() {
                "Image" => assert_eq!(element.resource("source"), Some("pics/a.png")),
                "Progress" if element.text("label").is_some() => {
                    assert_eq!(element.expr("value").unwrap().ty, Type::Int);
                    assert_eq!(element.number("total"), Some(10.0));
                }
                "Grid" => assert_eq!(element.number("min_width"), Some(100.0)),
                "Stack" => assert_eq!(element.keyword("align"), Some("bottom_trailing")),
                _ => {}
            }
        }
    });
    assert_eq!(
        kinds,
        [
            "Column", "Image", "Progress", "Progress", "Grid", "Stack", "Image", "Spacer"
        ]
    );
}

#[test]
fn animated_svg_resources_and_controls_are_checked() {
    let compile_svg = |body: &str| {
        let dir = write_project(
            PROTOCOL,
            &wrap(body),
            "\n[resources]\npaths = [\"motion.svg\"]\n",
        );
        std::fs::write(
            dir.join("motion.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg"/>"#,
        )
        .unwrap();
        let result = config::load(&dir.join("Bern.toml")).and_then(|c| compile(&c));
        let _ = std::fs::remove_dir_all(dir);
        result
    };
    assert!(compile_svg(r#"Svg(source: "motion.svg", width: 104, height: 104, playing: true, speed: 2, restart: app.count, interactive: false)"#).is_ok());
    for (body, expected) in [
        (
            r#"Svg(source: "motion.png", width: 104, height: 104)"#,
            "expected a declared .svg resource",
        ),
        (
            r#"Svg(source: "missing.svg", width: 104, height: 104)"#,
            "is not declared",
        ),
        (
            r#"Svg(source: "motion.svg", width: 0, height: 104)"#,
            "must be above zero",
        ),
        (
            r#"Svg(source: "motion.svg", width: 104, height: 104, playing: 3)"#,
            "bool",
        ),
        (
            r#"Svg(source: app.title, width: 104, height: 104)"#,
            "declared .svg resource",
        ),
    ] {
        let errors = compile_svg(body).err().unwrap();
        assert!(
            errors.iter().any(|e| e.message.contains(expected)),
            "{errors:?}"
        );
    }
}

#[test]
fn image_and_progress_diagnostics() {
    let cases = [
        (
            r#"Image(source: "pics/b.png", width: 10)"#,
            "resource `pics/b.png` is not declared",
        ),
        (
            r#"Image(source: "pics/a.gif", width: 10)"#,
            "`pics/a.gif` is not a PNG or JPEG image",
        ),
        (
            r#"Image(source: "../a.png", width: 10)"#,
            "hidden files, `.` and `..` are not resources",
        ),
        (
            r#"Image(source: app.title, width: 10)"#,
            "`source` needs a MediaSource or Option<MediaSource>, found text",
        ),
        (
            r#"Image(source: 3, width: 10)"#,
            "expected the name of a declared resource",
        ),
        (
            r#"Image(source: "pics/a.png")"#,
            "`Image` needs `width:`, `height:` or `aspect:`",
        ),
        (
            r#"Image(source: "pics/a.png", width: 0)"#,
            "`width` must be above zero",
        ),
        (
            r#"Progress(value: app.title)"#,
            "`value` must be a number, found",
        ),
        (r#"Progress(total: 5)"#, "`total:` needs a `value:`"),
        (
            r#"Progress(style: ring, width: 20)"#,
            "`style: ring` draws how far `value:` is",
        ),
        (
            r#"Progress(value: 0.5, stroke_width: 3)"#,
            "`stroke_width:` sizes a ring",
        ),
        (
            r#"Grid(min_width: -4) { Spacer }"#,
            "`min_width` must be above zero",
        ),
        (
            r#"Stack(align: middle) { Spacer }"#,
            "expected one of: top_leading",
        ),
    ];
    for (body, expected) in cases {
        let message = match with_picture(body) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{body}\n{message}");
    }
}

#[test]
fn pictures_placed_directly_in_a_window_are_declared() {
    let source = wrap("Spacer").replace(
        "page(app: app, windows: windows)",
        r#"Column {
                    page(app: app, windows: windows)
                    Image(source: "missing.png", width: 10)
                }"#,
    );
    let Err(errors) = compile_ui(&source) else {
        panic!("an undeclared picture in a window compiled");
    };
    let error = errors
        .iter()
        .find(|e| {
            e.message
                == "resource `missing.png` is not declared; list it under [resources] in Bern.toml"
        })
        .unwrap_or_else(|| panic!("{errors:?}"));
    assert!(error.location.is_some(), "{error:?}");
}

#[test]
fn sessions_read_directly_in_a_window_belong_to_it() {
    let source = wrap("Spacer")
        .replace(
            "pub fn app(app: demo::Client, windows: AppWindows)",
            "pub fn app(app: demo::Client, windows: AppWindows, #[session] draft: Draft)",
        )
        .replacen(
            "about_page()",
            r#"Column {
                    about_page()
                    if draft.on {
                        Switch(id: on, label: tr! { "en" => "On", "ja" => "オン" }, value: draft.on)
                    }
                }"#,
            1,
        );
    let app = compile_ui(&source)
        .unwrap_or_else(|errors| panic!("{errors:?}"))
        .app;
    assert_eq!(app.window("about").unwrap().sessions, ["Draft"]);
    assert_eq!(app.window("main").unwrap().sessions, ["Draft"]);
}

#[test]
fn window_app_version_is_the_version_of_the_app() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            Text(content: window.app_version)
            Text(content: tr! { "en" => "Version {version}", "ja" => "バージョン {version}"; version: window.app_version })
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = serde_json::to_string(&compiled.app.component("page").unwrap().body).unwrap();
    assert_eq!(page.matches("\"0.1.0\"").count(), 2, "{page}");
    // Decided here: no target has it to read.
    assert!(!page.contains("app_version"), "{page}");
}

#[test]
fn only_the_version_passes_for_content_as_fixed_text() {
    let text = errors(r#"Text(content: tr! { "en" => "{a}", "ja" => "{a}"; a: "0.2.0" })"#);
    assert!(text.contains("B105"), "{text}");
}

#[test]
fn window_expressions_read_only_sessions_the_window_owns() {
    for props in [
        ", immersive: draft.on",
        ", idle_after: 3, idle_enabled: draft.on",
        ", landscape: draft.on",
        ", keep_screen_on: draft.on",
    ] {
        let source = wrap("Spacer")
            .replace(
                "pub fn app(app: demo::Client, windows: AppWindows)",
                "pub fn app(app: demo::Client, windows: AppWindows, #[session] draft: Draft)",
            )
            .replace(r#""情報" })"#, &format!(r#""情報" }}{props})"#));
        assert!(source.contains(props));
        let Err(errors) = compile_ui(&source) else {
            panic!("`{props}` read a session the window does not own");
        };
        let error = errors
            .iter()
            .find(|e| {
                e.message
                    .contains("reads `Draft`, which this window does not own")
            })
            .unwrap_or_else(|| panic!("{errors:?}"));
        assert!(error.message.starts_with("window `about`"), "{error:?}");
        assert!(error.location.is_some(), "{error:?}");
    }
}

#[test]
fn windows_cannot_place_the_root() {
    let source = wrap("Spacer").replacen("about_page()", "app(app: app, windows: windows)", 1);
    let Err(errors) = compile_ui(&source) else {
        panic!("a window that places the root compiled");
    };
    assert!(
        errors
            .iter()
            .any(|e| e.message == "the root component cannot be placed by a component or a window"),
        "{errors:?}"
    );
}

/// Compile `body` with pictures the engine gives and the resource
/// `pics/a.png`.
fn with_engine_pictures(body: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let protocol = PROTOCOL.replace(
        "pub mode: Mode,",
        "pub mode: Mode,\n        pub poster: Option<MediaSource>,\n        pub cover: MediaSource,",
    );
    let dir = write_project(
        &protocol,
        &wrap(body),
        "\n[resources]\npaths = [\"pics/a.png\"]\n",
    );
    std::fs::create_dir_all(dir.join("pics")).unwrap();
    std::fs::write(dir.join("pics/a.png"), b"\x89PNG").unwrap();
    let config = config::load(&dir.join("Bern.toml"));
    let result = config.and_then(|config| compile(&config));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn pictures_come_from_the_engine_and_color_shapes() {
    let compiled = with_engine_pictures(
        r#"Column {
            Image(source: app.poster, height: 150, label: tr! { "en" => "Poster", "ja" => "ポスター" })
            Image(source: app.cover, width: 100, fit: cover)
            Canvas(height: 180, label: tr! { "en" => "Header", "ja" => "ヘッダー" }) {
                Shape(kind: rect, fill_from: app.poster, fade: down)
                Shape(kind: rect, fill_from: "pics/a.png", opacity: 0.5)
            }
        }"#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            match element.kind.as_str() {
                "Image" => seen.push(element.expr("source").unwrap().ty.display()),
                "Shape" => seen.push(format!(
                    "{:?} {:?} {:?}",
                    element.expr("fill_from").map(|expr| expr.ty.display()),
                    element.resource("fill_from"),
                    element.keyword("fade")
                )),
                _ => {}
            }
        }
    });
    assert_eq!(
        seen,
        [
            "MediaSource?",
            "MediaSource",
            r#"Some("MediaSource?") None Some("down")"#,
            r#"None Some("pics/a.png") None"#,
        ]
    );

    for (body, expected) in [
        (
            "Image(source: app.count, width: 10)",
            "`source` needs a MediaSource or Option<MediaSource>, found int",
        ),
        (
            "Canvas { Shape(kind: rect, fill_from: app.title) }",
            "found text",
        ),
        (
            "Canvas { Shape(kind: rect, fill_from: \"pics/b.png\") }",
            "resource `pics/b.png` is not declared",
        ),
        (
            "Canvas { Shape(kind: rect, fill_from: app.poster, fade: sideways) }",
            "expected one of: up, down, left, right",
        ),
    ] {
        let message = match with_engine_pictures(body) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{body}\n{message}");
    }
}

#[test]
fn modules_compose_into_one_catalog_and_bind_by_namespace() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/planner/Bern.toml");
    let config = config::load(&manifest).unwrap();
    let ids: Vec<_> = config
        .modules
        .iter()
        .map(|module| module.id.as_str())
        .collect();
    assert_eq!(ids, ["notes", "tags"]);
    assert_eq!(config.modules[1].depends, ["notes"]);
    // `sources = "ui/src"` collects the directory.
    let files: Vec<_> = config.modules[0]
        .ui_sources
        .iter()
        .map(|file| file.display.as_str())
        .collect();
    assert_eq!(
        files,
        [
            "modules/notes/ui/src/lib.rs",
            "modules/notes/ui/src/list.rs",
            "modules/notes/ui/src/page.rs"
        ]
    );

    let compiled = compile(&config).unwrap();
    let protocol = &compiled.app.protocol;
    assert_eq!(protocol.modules, ["notes", "tags"]);
    let fields: Vec<_> = protocol
        .state
        .iter()
        .map(|field| field.name.as_str())
        .collect();
    // Both modules are optional, so the switches follow them.
    assert_eq!(
        fields,
        [
            "title",
            "activity",
            "notes.items",
            "notes.count",
            "tags.labels",
            "modules.notes",
            "modules.tags"
        ]
    );
    assert!(config.modules.iter().all(|module| module.optional));
    assert_eq!(
        compiled.module_protocols,
        ["notes_protocol::notes", "tags_protocol::tags"]
    );
    let list = compiled
        .app
        .components
        .iter()
        .find(|component| component.name == "notes_list")
        .unwrap();
    assert_eq!(
        list.params[0].kind,
        ir::ParamKind::Client {
            namespace: "notes".into()
        }
    );
    // `notes.count` reads the flattened `notes.count` state field directly.
    let notes_count = protocol.state_index("notes.count").unwrap();
    let mut found = false;
    list.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            for prop in element.props.values() {
                if format!("{prop:?}").contains(&format!("field: {notes_count}, path: []")) {
                    found = true;
                }
            }
        }
    });
    assert!(found, "a binding reads notes.count");

    // The notes page joins the `main` page slot's enum, and the summary slot
    // and page content call the contributed components.
    let pages = compiled.app.types.enum_def("MainPage").unwrap();
    let variants: Vec<_> = pages.variants.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(variants, ["Overview", "Archive", "Notes"]);
    assert_eq!(
        pages.variants[2].label.as_ref().unwrap().translations["en"],
        "Notes"
    );
    let mut calls = Vec::new();
    for component in &compiled.app.components {
        let mut refs = Vec::new();
        component_refs(&component.body, &mut refs);
        calls.extend(
            refs.into_iter()
                .map(|called| (component.name.clone(), called)),
        );
    }
    assert!(calls.contains(&("overview".into(), "notes_summary".into())));
    assert!(calls.contains(&("main_window".into(), "notes_page".into())));

    // `pages.notes.show()` in the module sets the shell's page selection,
    // and the summary reads the session that holds it.
    let summary = compiled
        .app
        .components
        .iter()
        .find(|component| component.name == "notes_summary")
        .unwrap();
    let mut shows = None;
    summary.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && let Some(ir::Action::Session {
                field,
                op: ir::SessionOp::Set { value },
            }) = &element.action
        {
            shows = Some((field.ty.clone(), value.kind.clone()));
        }
    });
    let (ty, value) = shows.expect("the link sets a session field");
    assert_eq!(
        ty,
        Type::Enum {
            name: "MainPage".into()
        }
    );
    assert!(
        matches!(value, ir::ExprKind::Variant { variant: 2, .. }),
        "{value:?}"
    );
    assert!(
        summary
            .params
            .iter()
            .any(|param| matches!(&param.kind, ir::ParamKind::Session { .. }))
    );
}

/// Copy the files of `from` into `to`, leaving out build output.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, name) = (entry.path(), entry.file_name());
        if name == "target" {
            continue;
        }
        if path.is_dir() {
            copy_tree(&path, &to.join(name));
        } else if let Err(error) = std::fs::copy(&path, to.join(name)) {
            // Another test's scratch manifest, gone again.
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::NotFound,
                "{}",
                path.display()
            );
        }
    }
}

/// A page can come first in its slot, show only while a field of its
/// module is true, and stay out of tab bars.
#[test]
fn module_pages_start_hide_and_stay_out_of_tabs() {
    let planner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/planner");
    let dir = std::env::temp_dir().join(format!(
        "bern-pages-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    copy_tree(&planner, &dir);
    let edit = |file: &str, from: &str, to: &str| {
        let path = dir.join(file);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(from), "{file}: {from}");
        std::fs::write(&path, text.replacen(from, to, 1)).unwrap();
    };
    edit(
        "modules/notes/protocol/src/lib.rs",
        "pub count: i64,",
        "pub count: i64,\n        pub any: bool,",
    );
    edit(
        "modules/notes/Bern.toml",
        "component = \"notes_page\"",
        "component = \"notes_page\"\nwhen = \"any\"\nstart = true\ntab = false",
    );
    // The same pages in a tab bar too, in a compact window.
    edit(
        "Bern.toml",
        "[[modules]]",
        "[layouts]\ncompact_below = 600\n\n[[modules]]",
    );
    edit(
        "planner-ui/src/lib.rs",
        "        SplitView {",
        "        Adaptive(id: shell) { Layout(size: compact) { Tabs(selection: draft.page) {\n            Pages(slot: main)\n            Tab(value: MainPage::Overview, label: tr! { \"zh-Hans\" => \"概览\", \"en\" => \"Overview\" }) { Spacer }\n        } }\n        Layout(size: expanded) { SplitView {",
    );
    edit(
        "planner-ui/src/lib.rs",
        "                    _ => { PageContent(slot: main, selected: draft.page) }\n                }\n            }\n        }",
        "                    _ => { PageContent(slot: main, selected: draft.page) }\n                }\n            }\n        } } }",
    );
    let config = config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let _ = std::fs::remove_dir_all(&dir);

    // Its variant comes first, so a selection starts on it.
    let pages = compiled.app.types.enum_def("MainPage").unwrap();
    let variants: Vec<_> = pages.variants.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(variants, ["Notes", "Overview", "Archive"]);

    /// Each navigation item of `kind` for the notes page, with how many
    /// conditions stand around it.
    fn items(nodes: &[ir::Node], kind: &str, around: usize, found: &mut Vec<usize>) {
        for node in nodes {
            match node {
                ir::Node::Element(element) => {
                    let notes = element
                        .props
                        .get("value")
                        .is_some_and(|value| format!("{value:?}").contains("variant: 0"));
                    if element.kind == kind && notes {
                        found.push(around);
                    }
                    items(&element.children, kind, around, found);
                }
                ir::Node::If(node) => {
                    for (_, body) in &node.branches {
                        items(body, kind, around + 1, found);
                    }
                    items(&node.otherwise, kind, around, found);
                }
                _ => {}
            }
        }
    }
    let window = compiled
        .app
        .components
        .iter()
        .find(|component| component.name == "main_window")
        .unwrap();
    let (mut sidebar, mut tabs) = (Vec::new(), Vec::new());
    items(
        std::slice::from_ref(&window.body),
        "SidebarItem",
        0,
        &mut sidebar,
    );
    items(std::slice::from_ref(&window.body), "Tab", 0, &mut tabs);
    // The sidebar item shows while the module runs and while `any` holds.
    assert_eq!(sidebar, [2]);
    assert!(tabs.is_empty(), "no tab for a page with `tab = false`");
}

/// A module's protocol uses the value types of the modules it depends
/// on; its descriptor carries a copy, and the application has one.
#[test]
fn module_protocols_use_the_types_of_their_dependencies() {
    let planner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/planner");
    let dir = std::env::temp_dir().join(format!(
        "bern-imports-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    copy_tree(&planner, &dir);
    let protocol = dir.join("modules/tags/protocol/src/lib.rs");
    let text = std::fs::read_to_string(&protocol).unwrap();
    let text = text
        .replacen(
            "    use bern::prelude::*;",
            "    use bern::prelude::*;\n    use notes_protocol::notes::Note;",
            1,
        )
        .replacen(
            "pub labels: Vec<Tag>,",
            "pub labels: Vec<Tag>,\n        pub last: Option<Note>,",
            1,
        );
    std::fs::write(&protocol, text).unwrap();
    let config = config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let _ = std::fs::remove_dir_all(&dir);
    let last = compiled
        .app
        .protocol
        .state
        .iter()
        .find(|field| field.name == "tags.last")
        .unwrap();
    assert_eq!(
        last.ty,
        Type::optional(Type::Record {
            name: "Note".into()
        })
    );
    let notes = compiled
        .app
        .types
        .records
        .iter()
        .filter(|def| def.name == "Note")
        .count();
    assert_eq!(notes, 1, "one `Note` in the application");

    // Without the dependency the type is unknown.
    let undeclared = bern_syntax::items::parse_source_file(
        r#"
        #[bern::protocol(namespace = "tags", version = 1)]
        pub mod tags {
            use bern::prelude::*;
            #[state]
            pub struct State { pub last: Option<Note> }
            #[commands]
            pub trait Commands {}
        }
        "#,
    )
    .unwrap();
    let error = bern_syntax::lower::protocol_descriptor(&undeclared.protocols[0].1).unwrap_err();
    assert!(
        error.to_string().contains("depend on the module"),
        "{error}"
    );
}

#[test]
fn the_files_an_application_opens_are_checked() {
    let hello = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello");
    let text = std::fs::read_to_string(hello.join("Bern.toml")).unwrap();
    let language = config::load(&hello.join("Bern.toml"))
        .unwrap()
        .default_language;
    let load = |opens: &str| {
        let manifest = hello.join(format!("Bern-opens-{}.toml", std::process::id()));
        std::fs::write(&manifest, format!("{text}\n[[app.opens]]\n{opens}\n")).unwrap();
        let config = config::load(&manifest);
        let _ = std::fs::remove_file(&manifest);
        config
    };
    let menu = format!("files = [\"audio\", \".CUE\"]\nmenu = {{ \"{language}\" = \"Play\" }}");
    let config = load(&menu).unwrap();
    assert_eq!(config.opens[0].files, "audio .cue");
    assert_eq!(config.opens[0].menu_text("xx", &language), Some("Play"));
    let wrong = |opens: &str, message: &str| {
        let errors = load(opens).unwrap_err();
        assert!(
            errors.iter().any(|error| error.message.contains(message)),
            "{errors:?}"
        );
    };
    wrong("files = [\"sound\"]", "neither a kind");
    wrong("files = []", "at least one kind");
    wrong(
        "files = [\"audio\"]\nmenu = { \"xx\" = \"Play\" }",
        "default language",
    );
}

#[test]
fn module_manifests_are_checked() {
    let planner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/planner");
    let text = std::fs::read_to_string(planner.join("Bern.toml")).unwrap();
    // Tags listed before the notes module it depends on.
    let swapped = text.replace(
        "[[modules]]\npath = \"modules/notes\"\n\n[[modules]]\npath = \"modules/tags\"",
        "[[modules]]\npath = \"modules/tags\"\n\n[[modules]]\npath = \"modules/notes\"",
    );
    assert_ne!(swapped, text);
    let manifest = planner.join(format!("Bern-swapped-{}.toml", std::process::id()));
    std::fs::write(&manifest, swapped).unwrap();
    let errors = config::load(&manifest).unwrap_err();
    let _ = std::fs::remove_file(&manifest);
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("lists after it")),
        "{errors:?}"
    );
}

#[test]
fn sidebar_footers_and_toolbar_searches_are_checked() {
    let window = |footer: &str, toolbar: &str| {
        wrap(&format!(
            r#"SplitView {{
                Sidebar(selection: draft.mode) {{
                    SidebarItem(value: Mode::Fast, label: tr! {{ "en" => "Fast", "ja" => "速い" }})
                    {footer}
                }}
                Detail {{
                    Toolbar {{ {toolbar} }}
                    Spacer
                }}
            }}"#
        ))
    };
    let footer = "SidebarFooter { Text(content: app.title) }";
    let search = "Search(id: find, value: draft.name) { Text(content: app.title) }";
    compile_ui(&window(footer, search)).unwrap_or_else(|errors| panic!("{errors:?}"));
    for (footer, toolbar, expected) in [
        (
            format!("{footer} {footer}"),
            String::new(),
            "at most one `SidebarFooter`",
        ),
        (
            String::new(),
            format!("{search} {}", search.replace("find", "again")),
            "at most one `Search`",
        ),
        (
            String::new(),
            format!("if draft.on {{ {search} }}"),
            "stands directly in its `Toolbar`",
        ),
    ] {
        let message = match compile_ui(&window(&footer, &toolbar)) {
            Ok(_) => panic!("expected `{footer}` / `{toolbar}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{footer} {toolbar}: {message}");
    }
    let outside = errors(footer);
    assert!(outside.contains("SidebarFooter"), "{outside}");

    let detail_window = |detail_footer: &str| {
        wrap(&format!(
            r#"SplitView {{
                Sidebar(selection: draft.mode) {{
                    SidebarItem(value: Mode::Fast, label: tr! {{ "en" => "Fast", "ja" => "速い" }})
                }}
                Detail {{
                    Spacer
                    {detail_footer}
                }}
            }}"#
        ))
    };
    let detail_footer = "DetailFooter { Text(content: app.title) }";
    compile_ui(&detail_window(detail_footer)).unwrap_or_else(|errors| panic!("{errors:?}"));
    for (body, expected) in [
        (
            format!("{detail_footer} {detail_footer}"),
            "at most one `DetailFooter`",
        ),
        (
            format!("if draft.on {{ {detail_footer} }}"),
            "directly in its `Detail`",
        ),
    ] {
        let message = match compile_ui(&detail_window(&body)) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{body}: {message}");
    }
    let detail_outside = errors(detail_footer);
    assert!(detail_outside.contains("DetailFooter"), "{detail_outside}");
}

#[test]
fn session_actions_panels_and_notices_are_checked() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            Button(id: open, label: tr! { "en" => "Open", "ja" => "開く" }) => draft.on.set(true)
            Button(id: flip, label: tr! { "en" => "Flip", "ja" => "反転" }) => draft.on.toggle()
            Button(id: fast, label: tr! { "en" => "Fast", "ja" => "速い" }) => draft.mode.set(Mode::Fast)
            Button(id: large, label: tr! { "en" => "Large", "ja" => "大" }) => draft.size.set(18)
            Button(id: key, label: tr! { "en" => "A", "ja" => "A" }) => draft.name.push_str("A")
            Button(id: back, label: tr! { "en" => "Delete", "ja" => "削除" }) => draft.name.pop()
            Switch(id: panel, label: tr! { "en" => "Panel", "ja" => "パネル" }, value: draft.on, style: button, icon: "sidebar.right")
            Toast(content: app.title, key: app.count, duration: 2)
            Inspector(presented: draft.on, width: 300) {
                Text(content: app.title)
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut ops = Vec::new();
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && let Some(ir::Action::Session { op, .. }) = &element.action
            {
                ops.push(match op {
                    ir::SessionOp::Toggle => "toggle",
                    ir::SessionOp::PushStr { .. } => "push_str",
                    ir::SessionOp::Pop => "pop",
                    ir::SessionOp::Add { .. } => "add",
                    ir::SessionOp::Set { .. } => "set",
                });
                // A whole number set on a decimal field is that decimal.
                if let ir::SessionOp::Set { value } = op
                    && value.ty == Type::Float
                {
                    assert_eq!(
                        value.kind,
                        ir::ExprKind::Literal {
                            value: Value::Float(18.0)
                        }
                    );
                }
            }
        });
    }
    assert_eq!(ops, ["set", "toggle", "set", "set", "push_str", "pop"]);
    compile_ui(&wrap(
        r#"Toolbar {
            SplitButton(id: danmaku, label: tr! { "en" => "Comments", "ja" => "コメント" }, icon: "text.bubble", value: draft.on) {
                Switch(id: merge, label: tr! { "en" => "Merge", "ja" => "まとめる" }, value: draft.on)
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let label = r#"label: tr! { "en" => "Go", "ja" => "行く" }"#;
    for (body, expected) in [
        (
            format!("Button(id: go, {label}) => draft.name.toggle()"),
            "flips a `bool`",
        ),
        (
            format!("Button(id: go, {label}) => draft.on.set(\"yes\")"),
            "the new value",
        ),
        (
            format!("Button(id: go, {label}) => draft.on.clear()"),
            "support `set(value)`",
        ),
        (
            format!("Button(id: go, {label}) => draft.on.push_str(\"x\")"),
            "edit a `String`",
        ),
        (
            format!("Button(id: go, {label}) => draft.name.push_str(3)"),
            "the text to add",
        ),
        (
            "Column { if draft.on { Inspector(presented: draft.on) { Spacer } } }".to_string(),
            "stands directly in the container",
        ),
        (
            "Column { Inspector(presented: draft.on) { Spacer } Inspector(presented: draft.on) { Spacer } }"
                .to_string(),
            "at most one `Inspector`",
        ),
    ] {
        let message = errors(&body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn files_are_picked_and_dropped() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            Toolbar {
                IconButton(id: open, icon: "folder", label: tr! { "en" => "Open", "ja" => "開く" }, pick: draft.file, files: "Video, .SRT", shortcut: "cmd+o") => app.add(1)
                Divider
                Menu(id: more, label: tr! { "en" => "More", "ja" => "その他" }) {
                    MenuItem(id: folder, label: tr! { "en" => "Folder", "ja" => "フォルダ" }, pick: draft.file, files: "folder") => app.add(2)
                    MenuItem(id: photo, label: tr! { "en" => "Photo", "ja" => "写真" }, pick: draft.file, files: "photo") => app.add(4)
                }
            }
            Drop(id: drop, label: tr! { "en" => "Drop", "ja" => "ドロップ" }, value: draft.file, files: "video", over: draft.on, opens: true) {
                Text(content: app.title, nudge: draft.on)
            } => app.add(3)
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && let Some(files) = element.keyword("files")
        {
            let field = element.field("pick").or(element.field("value")).unwrap();
            seen.push(format!("{} {files} {}", element.kind, field.ty.display()));
        }
    });
    assert_eq!(
        seen,
        [
            "IconButton video .srt MediaSource",
            "MenuItem folder MediaSource",
            "MenuItem photo MediaSource",
            "Drop video MediaSource",
        ]
    );
    let mut flags = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            if let Some(opens) = element.keyword("opens") {
                flags.push(format!("opens {opens}"));
            }
            if let Some(nudge) = element.expr("nudge") {
                flags.push(format!("nudge {}", nudge.ty.display()));
            }
        }
    });
    assert_eq!(flags, ["opens true", "nudge bool"]);

    let open =
        r#"IconButton(id: open, icon: "folder", label: tr! { "en" => "Open", "ja" => "開く" }"#;
    for (body, expected) in [
        (format!(r#"{open}, pick: draft.file, files: "movies") => app.add(1)"#), "neither a kind"),
        (format!(r#"{open}, pick: draft.file, files: "any video") => app.add(1)"#), "`any` already takes every file"),
        (format!(r#"{open}, pick: draft.file, files: "video .mp4 video") => app.add(1)"#), "written twice"),
        (format!(r#"{open}, files: "video") => app.add(1)"#), "add `pick: draft.file`"),
        (format!(r#"{open}, pick: draft.name) => app.add(1)"#), "a `MediaSource`, `Option<MediaSource>` or `Vec<MediaSource>` field"),
        (
            r#"Drop(id: d, label: tr! { "en" => "D", "ja" => "D" }, value: draft.file) { Spacer }"#.to_string(),
            "UI action must bind",
        ),
        (
            r#"Drop(id: d, label: tr! { "en" => "D", "ja" => "D" }, value: draft.file) { Spacer Spacer } => app.add(1)"#.to_string(),
            "takes exactly one child",
        ),
        (format!(r#"Toolbar {{ Divider {open}) => app.add(1) }}"#), "put it between items"),
        (format!(r#"Toolbar {{ {open}) => app.add(1) Divider Divider {open}) => app.add(1) }}"#), "put it between items"),
        (
            format!(r#"Toolbar {{ {open}) => app.add(1) if draft.on {{ Divider }} }}"#),
            "stands directly in it",
        ),
        (
            r#"Drop(id: d, label: tr! { "en" => "D", "ja" => "D" }, value: draft.file, opens: yes) { Spacer } => app.add(1)"#.to_string(),
            "expected `true` or `false`",
        ),
        ("Text(content: app.title, nudge: app.title)".to_string(), "bool"),
    ] {
        let message = errors(&body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn scrolling_and_gestures_link_to_values() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            ScrollView(axis: horizontal, snap: center, position: draft.name) {
                Row(gap: 30) {
                    Text(content: app.title, scroll_scale: 1.12, scroll_opacity: 0.6)
                }
            }
            Pinch(id: zoom, label: tr! { "en" => "Zoom", "ja" => "拡大" }, value: draft.size, min: 100, max: 320) {
                Spacer
            } => app.add(1)
            Swipe(id: level, label: tr! { "en" => "Level", "ja" => "レベル" }, value: draft.size, min: 0, max: 1, axis: vertical, distance: 200) {
                Spacer
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            match element.kind.as_str() {
                "ScrollView" => seen.push(format!(
                    "{:?} {}",
                    element.keyword("snap"),
                    element.field("position").unwrap().ty.display()
                )),
                "Text" => seen.push(format!(
                    "{:?} {:?}",
                    element.number("scroll_scale"),
                    element.number("scroll_opacity")
                )),
                "Pinch" | "Swipe" => seen.push(format!(
                    "{} {:?} {:?} {}",
                    element.kind,
                    element.number("min"),
                    element.number("distance"),
                    element.action.is_some()
                )),
                _ => {}
            }
        }
    });
    assert_eq!(
        seen,
        [
            r#"Some("center") text"#,
            "Some(1.12) Some(0.6)",
            "Pinch Some(100.0) None true",
            "Swipe Some(0.0) Some(200.0) false",
        ]
    );

    let pinch = r#"Pinch(id: z, label: tr! { "en" => "Z", "ja" => "Z" }, value: draft.size"#;
    for (body, expected) in [
        ("Text(content: app.title, scroll_scale: 0)".to_string(), "`scroll_scale` must be above zero"),
        ("Text(content: app.title, scroll_opacity: 1.5)".to_string(), "an opacity from 0 to 1"),
        ("ScrollView(position: draft.on) { Spacer }".to_string(), "an `i64` or `String` field"),
        ("ScrollView(snap: middle) { Spacer }".to_string(), "expected one of: start, center"),
        ("ScrollView(arrival: nudge) { Spacer }".to_string(), "add `position: draft.x`"),
        (format!("{pinch}, min: 3, max: 3) {{ Spacer }}"), "`Pinch` needs `min` below `max`"),
        (format!("{pinch}, min: 1, max: 3)"), "takes exactly one child"),
        (format!("{pinch}, min: 1, max: 3, distance: 4) {{ Spacer }}"), "distance"),
        (
            r#"Swipe(id: s, label: tr! { "en" => "S", "ja" => "S" }, value: draft.size, min: 0, max: 1, distance: 0) { Spacer }"#.to_string(),
            "`distance` must be above zero",
        ),
    ] {
        let message = errors(&body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn spinning_follows_a_condition() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            Text(content: app.title, spin: draft.on, spin_period: -15)
            Text(content: app.title, spin: true)
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.kind == "Text"
        {
            seen.push(format!(
                "{:?} {:?}",
                element.expr("spin").map(|spin| spin.ty.display()),
                element.number("spin_period")
            ));
        }
    });
    assert_eq!(
        seen,
        [r#"Some("bool") Some(-15.0)"#, r#"Some("bool") None"#]
    );

    for (body, expected) in [
        (
            "Text(content: app.title, spin: draft.on, spin_period: 0)",
            "other than zero",
        ),
        (
            "Text(content: app.title, spin_period: 2)",
            "needs a `spin` condition",
        ),
        ("Text(content: app.title, spin: app.title)", "bool"),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn glow_and_blur_take_numbers() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            Text(content: app.title, glow: 1.05, glow_opacity: 0.22, blur: 28)
            Text(content: app.title, glow: 1)
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.kind == "Text"
        {
            seen.push(format!(
                "{:?} {:?} {:?}",
                element.number("glow"),
                element.number("glow_opacity"),
                element.number("blur")
            ));
        }
    });
    assert_eq!(
        seen,
        ["Some(1.05) Some(0.22) Some(28.0)", "Some(1.0) None None"]
    );

    for (body, expected) in [
        ("Text(content: app.title, glow: 0)", "greater than zero"),
        ("Text(content: app.title, blur: -4)", "greater than zero"),
        (
            "Text(content: app.title, glow: 1, glow_opacity: 1.5)",
            "up to 1",
        ),
        (
            "Text(content: app.title, glow_opacity: 0.3)",
            "needs a `glow` radius",
        ),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn rails_stagger_and_popover_buttons() {
    let compiled = compile_ui(&wrap(
        r#"Column(gap: 8, stagger: 0.03) {
            Text(content: app.title, appear: fade)
            Rail(anchor: start) {
                Text(content: app.title, at: draft.size, animate: smooth)
                Canvas(from: 0, to: draft.size) { Shape(kind: rect, fill: fill.subtle) }
                if draft.on {
                    Spacer(at: 1)
                }
            }
            Grid(min_width: 120, stagger: 0.05) {
                Text(content: app.title, appear: fade)
            }
            PopoverButton(id: volume, label: tr! { "en" => "Volume", "ja" => "音量" }, icon: "speaker.wave.3.fill", presented: draft.on) {
                Slider(id: level, label: tr! { "en" => "Level", "ja" => "レベル" }, value: draft.size, min: 0, max: 1)
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut seen = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            if let Some(step) = element.number("stagger") {
                seen.push(format!("{} staggers {step}", element.kind));
            }
            for name in ["at", "from", "to"] {
                if element.prop(name).is_some() {
                    seen.push(format!("{} {name}", element.kind));
                }
            }
            if element.kind == "PopoverButton" {
                seen.push(format!("popover {}", element.field("presented").is_some()));
            }
        }
    });
    assert_eq!(
        seen,
        [
            "Column staggers 0.03",
            "Text at",
            "Canvas from",
            "Canvas to",
            "Spacer at",
            "Grid staggers 0.05",
            "popover true",
        ]
    );
    for (body, expected) in [
        (
            "Text(content: app.title, at: 0.5)",
            "place an element on the `Rail` it stands in",
        ),
        (
            "Rail { Spacer }",
            "needs `at:` (a fraction of the rail) or `from:` and `to:`",
        ),
        ("Rail { Spacer(at: 0.1, from: 0, to: 1) }", "not both"),
        ("Rail { Spacer(from: 0) }", "`from:` and `to:` go together"),
        ("Rail { Spacer(at: draft.on) }", "`at` must be a number"),
        (
            "Text(content: app.title, stagger: 0.1)",
            "spaces out the children of a container",
        ),
        (
            "Column(stagger: 2) { Spacer }",
            "a delay from 0 to 1 second",
        ),
        (
            "Rail(axis: diagonal) { Spacer(at: 0) }",
            "expected one of: horizontal, vertical",
        ),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn lengths_follow_state_and_ifs_choose_values() {
    let compiled = compile_ui(&wrap(
        r#"Column(padding: if window.idle { 0 } else { 24 }, gap: if draft.on { 8 } else { 2.5 }, width: 320, animate: hero, appearance: dark) {
            Grid(min_width: if draft.on { 120 } else { 240 }) { Spacer }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut column = None;
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && element.kind == "Column"
            {
                column = Some(element.clone());
            }
        });
    }
    let column = column.expect("column");
    assert!(
        matches!(column.prop("padding"), Some(ir::Prop::Expr { expr }) if expr.ty == Type::Int)
    );
    // A whole number beside a float makes a float.
    assert!(matches!(column.prop("gap"), Some(ir::Prop::Expr { expr }) if expr.ty == Type::Float));
    assert!(matches!(column.prop("width"), Some(ir::Prop::Number { value }) if *value == 320.0));
    assert_eq!(column.keyword("animate"), Some("hero"));
    assert_eq!(column.keyword("appearance"), Some("dark"));

    for (body, expected) in [
        (
            "Column(padding: if app.title { 0 } else { 1 }) { Spacer }",
            "condition is a `bool`",
        ),
        (
            "Column(padding: if draft.on { 0 } else { app.title }) { Spacer }",
            "same type",
        ),
        ("Column(padding: draft.name) { Spacer }", "is a length"),
        (
            "Column(padding: if draft.on { 0 }) { Spacer }",
            "needs an `else`",
        ),
        ("Column(animate: wobble) { Spacer }", "wobble"),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn shortcuts_are_normalized_and_checked() {
    assert_eq!(
        ir::spec::parse_shortcut("Shift+CMD+P").as_deref(),
        Ok("cmd+shift+p")
    );
    assert_eq!(ir::spec::parse_shortcut("space").as_deref(), Ok("space"));
    assert_eq!(ir::spec::parse_shortcut("cmd+,").as_deref(), Ok("cmd+,"));
    let compiled = compile_ui(&wrap(
        r#"Column {
            Button(id: go, label: tr! { "en" => "Go", "ja" => "行く" }, shortcut: "cmd+k") => app.add(1)
            Switch(id: on, label: tr! { "en" => "On", "ja" => "オン" }, value: draft.on, style: button, shortcut: "escape")
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut shortcuts = Vec::new();
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && let Some(shortcut) = element.keyword("shortcut")
            {
                shortcuts.push(shortcut.to_string());
            }
        });
    }
    assert_eq!(shortcuts, ["cmd+k", "escape"]);
    for (shortcut, expected) in [
        ("hyper+k", "is not a modifier"),
        ("cmd+enter", "is not a key"),
        ("cmd+cmd+k", "written twice"),
    ] {
        let message = errors(&format!(
            r#"Button(id: go, label: tr! {{ "en" => "Go", "ja" => "行く" }}, shortcut: "{shortcut}") => app.add(1)"#
        ));
        assert!(message.contains(expected), "{shortcut}: {message}");
    }
}

#[test]
fn accents_and_appearance_come_from_enums() {
    let source = |props: &str, accents: &str| {
        format!(
            "{}\nstyle! {{ accents {{ {accents} }} }}\n",
            wrap("Spacer").replace(
                "WindowSet(handle: AppWindows, primary: main)",
                &format!("WindowSet(handle: AppWindows, primary: main{props})"),
            )
        )
    };
    let compiled = compile_ui(&source(
        ", accent: app.mode",
        r##"fast: "#FF2E55", slow: color(light: "#2A51D4", dark: "#6E8BFF")"##,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    assert!(compiled.app.windows.accent.is_some());
    assert_eq!(compiled.app.style.accents.len(), 2);
    assert!(compiled.app.style.accent("Fast").is_some());

    for (props, accents, expected) in [
        (
            ", accent: app.mode",
            r##"fast: "#FF2E55""##,
            "accent `Slow` is not declared",
        ),
        (
            ", accent: app.title",
            r##"fast: "#FF2E55""##,
            "is an enum whose variants",
        ),
        (
            ", appearance: app.mode",
            "",
            "an enum of `System`, `Light` and `Dark`",
        ),
        ("", "fast: accent", "an accent is"),
    ] {
        let message = match compile_ui(&source(props, accents)) {
            Ok(_) => panic!("expected `{props}` / `{accents}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{props} {accents}: {message}");
    }
}

#[test]
fn the_icon_comes_from_an_enum_naming_alternate_icons() {
    // `Mode` with a `Default` variant: `Default` is `[app.icon]`, `Slow`
    // names `[app.alternate_icons.slow]`.
    let protocol = PROTOCOL.replace("Fast,", "Default,");
    let compile_with = |props: &str, manifest: &str| {
        let ui = wrap("Spacer").replace(
            "WindowSet(handle: AppWindows, primary: main)",
            &format!("WindowSet(handle: AppWindows, primary: main{props})"),
        );
        let dir = write_project(&protocol, &ui, manifest);
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&1024u32.to_be_bytes());
        png.extend_from_slice(&1024u32.to_be_bytes());
        std::fs::write(dir.join("slow.png"), png).unwrap();
        let result = config::load(&dir.join("Bern.toml")).and_then(|c| compile(&c));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let message = |result: Result<Compiled, Vec<Diagnostic>>| match result {
        Ok(_) => panic!("expected an error"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let declared = "\n[app.alternate_icons.slow]\ndefault = \"slow.png\"\n";
    let compiled =
        compile_with(", icon: app.mode", declared).unwrap_or_else(|errors| panic!("{errors:?}"));
    assert!(compiled.app.windows.icon.is_some());
    assert_eq!(
        compiled.app.app.alternate_icons["slow"]["default"],
        "slow.png"
    );
    assert_eq!(
        bern_target_api::icon::choices(&compiled.app),
        [
            ("Default".to_string(), None),
            ("Slow".to_string(), Some("slow".to_string()))
        ]
    );

    let undeclared = message(compile_with(", icon: app.mode", ""));
    assert!(
        undeclared.contains("`[app.alternate_icons.slow]`"),
        "{undeclared}"
    );
    let not_enum = message(compile_with(", icon: app.title", declared));
    assert!(not_enum.contains("`icon` is an enum"), "{not_enum}");
    let misnamed = message(compile_with(
        "",
        "\n[app.alternate_icons.Slow]\ndefault = \"slow.png\"\n",
    ));
    assert!(misnamed.contains("lowercase letters"), "{misnamed}");
}

#[test]
fn dark_app_icon_accepts_shorthand_and_platform_table() {
    let make_png = || {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&1024u32.to_be_bytes());
        png.extend_from_slice(&1024u32.to_be_bytes());
        png
    };
    let compile_with = |manifest: &str| {
        let ui = wrap("Spacer");
        let dir = write_project(PROTOCOL, &ui, manifest);
        std::fs::write(dir.join("light.png"), make_png()).unwrap();
        std::fs::write(dir.join("dark.png"), make_png()).unwrap();
        let result = config::load(&dir.join("Bern.toml")).and_then(|c| compile(&c));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let shorthand = compile_with("\n[app.icon]\ndefault = \"light.png\"\ndark = \"dark.png\"\n")
        .unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(shorthand.app.app.icon.as_deref(), Some("light.png"));
    assert_eq!(shorthand.app.app.dark_icon.as_deref(), Some("dark.png"));

    let table = compile_with(
        "\n[app.icon]\ndefault = \"light.png\"\n[app.icon.dark]\ndefault = \"dark.png\"\nwindows = \"dark.png\"\nlinux = \"dark.png\"\n",
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(table.app.app.dark_icon.as_deref(), Some("dark.png"));
    assert_eq!(
        table
            .app
            .app
            .dark_platform_icons
            .get("windows")
            .map(String::as_str),
        Some("dark.png")
    );
    assert_eq!(
        table
            .app
            .app
            .dark_platform_icons
            .get("linux")
            .map(String::as_str),
        Some("dark.png")
    );

    let bad = match compile_with(
        "\n[app.icon]\ndefault = \"light.png\"\n[app.icon.dark]\nunknown = \"dark.png\"\n",
    ) {
        Ok(_) => panic!("expected an error for unknown dark icon platform"),
        Err(errors) => errors,
    };
    let msg = bad
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(msg.contains("not a platform"), "{msg}");
}

#[test]
fn titlebar_icon_accepts_svg_and_dark_override_and_rejects_bad_format() {
    let make_png = |side: u32| {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&side.to_be_bytes());
        png.extend_from_slice(&side.to_be_bytes());
        png
    };
    let compile_with = |manifest: &str| {
        let ui = wrap("Spacer");
        let dir = write_project(PROTOCOL, &ui, manifest);
        std::fs::write(dir.join("light.png"), make_png(1024)).unwrap();
        std::fs::write(dir.join("tb.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24\" height=\"24\" viewBox=\"0 0 24 24\"><rect width=\"20\" height=\"20\" x=\"2\" y=\"2\" fill=\"currentColor\"/></svg>").unwrap();
        std::fs::write(dir.join("tb-dark.png"), make_png(32)).unwrap();
        std::fs::write(dir.join("bad.txt"), "nope").unwrap();
        let result = config::load(&dir.join("Bern.toml")).and_then(|c| compile(&c));
        let _ = std::fs::remove_dir_all(&dir);
        result
    };
    let compiled = compile_with(
        "\n[app.icon]\ndefault = \"light.png\"\ntitlebar = \"tb.svg\"\n[app.icon.dark]\ntitlebar = \"tb-dark.png\"\n",
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    assert_eq!(compiled.app.app.titlebar_icon.as_deref(), Some("tb.svg"));
    assert_eq!(
        compiled.app.app.dark_titlebar_icon.as_deref(),
        Some("tb-dark.png")
    );

    let bad = match compile_with("\n[app.icon]\ndefault = \"light.png\"\ntitlebar = \"bad.txt\"\n")
    {
        Ok(_) => panic!("expected an error for unsupported titlebar icon format"),
        Err(errors) => errors,
    };
    let msg = bad
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(msg.contains(".svg"), "{msg}");
}

#[test]
fn navigation_items_may_come_and_go() {
    let sidebar = |props: &str, items: &str| {
        wrap(&format!(
            r#"SplitView {{
                Sidebar(selection: draft.mode{props}) {{
                    SidebarItem(value: Mode::Fast, label: tr! {{ "en" => "Fast", "ja" => "速い" }})
                    {items}
                }}
                Detail {{ Spacer }}
            }}"#
        ))
    };
    compile_ui(&sidebar(
        ", fallback: Mode::Fast",
        r#"if draft.on {
            SidebarItem(value: Mode::Slow, label: tr! { "en" => "Slow", "ja" => "遅い" })
        }
        match app.mode {
            Mode::Slow => { SidebarItem(value: Mode::Slow, label: tr! { "en" => "Slow", "ja" => "遅い" }) }
            _ => {}
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    for (props, items, expected) in [
        (
            "",
            "if draft.on { Text(content: app.title) }",
            "cannot contain `Text`",
        ),
        (", fallback: 3", "", "this value"),
    ] {
        let message = match compile_ui(&sidebar(props, items)) {
            Ok(_) => panic!("expected `{items}` with `{props}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{props} {items}: {message}");
    }
}

#[test]
fn canvas_and_text_marks_are_checked() {
    let with_style = |body: &str| {
        format!(
            "{}\nstyle! {{ pattern {{ check1: check(band(accent, 2, 0.3), gap(4), twill: true) }} }}\n",
            wrap(body)
        )
    };
    let compiled = compile_ui(&with_style(
        r#"Column {
            Text(content: app.title, mark: accent)
            Canvas(height: 40, label: tr! { "en" => "Chart", "ja" => "図" }) {
                Shape(kind: rounded, corner: 6, fill: fill.subtle)
                Pattern(name: check1, opacity: 0.5)
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let pattern = compiled.app.style.pattern("check1").unwrap();
    assert_eq!(pattern.bands.len(), 2);
    assert!(pattern.bands[1].color.is_none());
    assert!(pattern.twill);

    for (body, expected) in [
        (
            "Text(content: app.title, mark: brand)",
            "is not a color role",
        ),
        ("Canvas { Pattern(name: plaid) }", "is not a pattern"),
        (
            "Canvas { Series(values: app.count) }",
            "is a list of numbers",
        ),
        ("Shape(kind: rect)", "Canvas"),
        ("Canvas { Text(content: app.title) }", "cannot contain"),
    ] {
        let message = match compile_ui(&with_style(body)) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{body}: {message}");
    }
}

/// Corners `style!` names, with Windows' own values.
const CORNERS: &str = "corner { card: 22, poster: 10 }
    #[target(windows)] corner { card: 8, poster: 6 }
    Button.stage { corner: card }";

/// Compile `body` with [`CORNERS`] in a project that has a picture.
fn with_corners(body: &str) -> Result<Compiled, Vec<Diagnostic>> {
    let dir = write_project(
        PROTOCOL,
        &format!("{}\nstyle! {{ {CORNERS} }}\n", wrap(body)),
        "\n[resources]\npaths = [\"pics/a.png\"]\n",
    );
    std::fs::create_dir_all(dir.join("pics")).unwrap();
    std::fs::write(dir.join("pics/a.png"), b"\x89PNG").unwrap();
    let config = config::load(&dir.join("Bern.toml"));
    let result = config.and_then(|config| compile(&config));
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn named_corners_take_each_platform_radius() {
    let compiled = with_corners(
        r#"Column {
            Button(id: stage, label: app.title, variant: stage) {
                Image(source: "pics/a.png", width: 528, height: 297, corner: card)
            } => app.add(1)
            Image(source: "pics/a.png", width: 100, height: 150, corner: if draft.on { poster } else { 0 })
            Canvas(height: 40, label: tr! { "en" => "Frame", "ja" => "枠" }) {
                Shape(kind: rounded, corner: card, fill: fill.subtle)
            }
        }"#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let style = &compiled.app.style;
    assert_eq!(style.corner("card", "macos"), Some(22.0));
    assert_eq!(style.corner("card", "windows"), Some(8.0));
    assert_eq!(style.corner("poster", "linux"), Some(10.0));
    // The rule takes the radius everywhere, then Windows' own after it.
    use ir::style::StyleEffect;
    let stage: Vec<_> = style
        .rules
        .iter()
        .filter(|rule| rule.variant.as_deref() == Some("stage"))
        .collect();
    assert_eq!(stage.len(), 2);
    assert_eq!(stage[0].base, [StyleEffect::Corner { radius: 22.0 }]);
    assert_eq!(stage[1].targets, ["windows"]);
    assert_eq!(stage[1].base, [StyleEffect::Corner { radius: 8.0 }]);
    let corners = |platform: &str| {
        let app = compiled.app.on_platform(platform);
        let mut found = Vec::new();
        app.walk(&mut |node, _| {
            if let ir::Node::Element(element) = node
                && let Some(corner) = element.prop("corner")
            {
                found.push(match corner {
                    ir::Prop::Number { value } => format!("{} {value}", element.kind),
                    ir::Prop::Expr { expr } => match &expr.kind {
                        ir::ExprKind::If { then, .. } => {
                            format!("{} if {:?}", element.kind, then.kind)
                        }
                        other => format!("{} {other:?}", element.kind),
                    },
                    other => format!("{} {other:?}", element.kind),
                });
            }
        });
        found
    };
    assert_eq!(
        corners("macos"),
        [
            "Image 22",
            "Image if Literal { value: Float(10.0) }",
            "Shape 22"
        ]
    );
    assert_eq!(
        corners("windows"),
        [
            "Image 8",
            "Image if Literal { value: Float(6.0) }",
            "Shape 8"
        ]
    );

    for (body, expected) in [
        (
            r#"Image(source: "pics/a.png", width: 10, height: 10, corner: tile)"#,
            "corner `tile` is not declared; `style!` names card, poster",
        ),
        (
            r#"Image(source: "pics/a.png", width: 10, height: 10, corner: if draft.on { tile } else { 0 })"#,
            "corner `tile` is not declared",
        ),
    ] {
        let message = match with_corners(body) {
            Ok(_) => panic!("expected `{body}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(message.contains(expected), "{body}: {message}");
    }
    for (body, expected) in [
        (
            "#[target(windows)] corner { card: 8 }",
            "needs a radius for every platform first",
        ),
        (
            "corner { card: 22 } corner { card: 20 }",
            "already has a radius for every platform",
        ),
        ("corner { card: 22, card: 20 }", "is named twice"),
        (
            "corner { card: 22 } #[target(amiga)] corner { card: 8 }",
            "is not a platform",
        ),
        ("corner { card: -2 }", "0 or more"),
        (
            "Button.stage { corner: card }",
            "corner `card` is not declared",
        ),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn buttons_show_content_and_reveal_on_hover() {
    let compiled = compile_ui(&wrap(
        r#"Stack(align: top_trailing) {
            Button(id: card, label: tr! { "en" => "Open", "ja" => "開く" }) {
                Column {
                    Text(content: app.title)
                    Spacer
                }
            } => app.add(1)
            IconButton(id: star, icon: "star", label: tr! { "en" => "Star", "ja" => "星" }, reveal: hover) => app.add(2)
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let (mut content, mut revealed) = (None, None);
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node {
                if element.id.as_deref() == Some("card") {
                    content = Some(element.children.len());
                }
                if element.keyword("reveal") == Some("hover") {
                    revealed = Some(element.kind.clone());
                }
            }
        });
    }
    assert_eq!(content, Some(1));
    assert_eq!(revealed.as_deref(), Some("IconButton"));

    let label = r#"label: tr! { "en" => "Open", "ja" => "開く" }"#;
    for (body, expected) in [
        (
            format!(
                "Button(id: card, {label}) {{ Text(content: app.title) Spacer }} => app.add(1)"
            ),
            "shows one child",
        ),
        (
            format!("Button(id: card, {label}, icon: \"star\") {{ Spacer }} => app.add(1)"),
            "draws no label of its own",
        ),
        (
            format!(
                "Button(id: card, {label}) {{ Column {{ Button(id: inner, {label}) => app.add(2) }} }} => app.add(1)"
            ),
            "cannot hold `Button`",
        ),
        (
            format!(
                "Button(id: card, {label}) {{ Video(id: clip, source: draft.file) }} => app.add(1)"
            ),
            "cannot hold `Video`",
        ),
        (
            "Text(content: app.title, reveal: always)".to_string(),
            "hover",
        ),
    ] {
        let message = errors(&body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn a_composer_clears_its_draft_after_sending() {
    let label = r#"label: tr! { "en" => "Say", "ja" => "言う" }"#;
    let body = format!(
        "Row {{ TextInput(id: say, {label}, value: draft.name, submit: clear) => app.add(1) Button(id: send, {label}, clears: draft.name) => app.add(1) }}"
    );
    let compiled = compile_ui(&wrap(&body)).unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut clearing = 0;
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let bern_ir::Node::Element(element) = node
                && element.clearing().is_some()
            {
                clearing += 1;
            }
        });
    }
    assert_eq!(clearing, 2);
    assert!(
        errors(&format!(
            "Button(id: send, {label}, clears: draft.on) => app.add(1)"
        ))
        .contains("bool")
    );
}

#[test]
fn any_element_may_be_an_idle_area() {
    let label = r#"label: tr! { "en" => "Pause", "ja" => "一時停止" }"#;
    let body = format!(
        "Stack {{ Button(id: frame, {label}, idle_area: 1) {{ Spacer }} => app.add(1) Column(idle_area: 0.5) {{ Spacer }} }}"
    );
    if let Err(errors) = compile_ui(&wrap(&body)) {
        panic!("{body}: {errors:?}");
    }
}

#[test]
fn any_element_may_hide_its_cursor() {
    let label = r#"label: tr! { "en" => "Surface", "ja" => "サーフェス" }"#;
    let body = format!(
        "Stack(cursor_hidden: draft.on) {{ Button(id: frame, {label}, cursor_hidden: true) {{ Spacer }} => app.add(1) }}"
    );
    if let Err(errors) = compile_ui(&wrap(&body)) {
        panic!("{body}: {errors:?}");
    }
    assert!(
        errors("Stack(cursor_hidden: 1) { Spacer }").contains("bool"),
        "non-bool cursor_hidden should fail typecheck"
    );
}

#[test]
fn a_button_shows_a_video_without_controls() {
    let label = r#"label: tr! { "en" => "Pause", "ja" => "一時停止" }"#;
    let body = format!(
        "Button(id: frame, {label}) {{ Stack {{ Video(id: clip, source: draft.file, controls: none) }} }} => app.add(1)"
    );
    if let Err(errors) = compile_ui(&wrap(&body)) {
        panic!("{body}: {errors:?}");
    }
}

/// Parse the body of a `style!` invocation.
fn style_item(body: &str) -> bern_syntax::StyleItem {
    let item: syn::ItemMacro = syn::parse_str(&format!("style! {{ {body} }}")).unwrap();
    bern_syntax::parse_style(item.mac.tokens).unwrap()
}

/// Lower the application's one `style!`, declared in `ui.rs`.
fn lower_style(body: &str) -> (ir::style::StyleSheet, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let sheet = style::lower(&[("ui.rs".into(), style_item(body))], &mut diagnostics);
    (sheet, diagnostics)
}

/// Lowering `body` reports a diagnostic containing `expected`.
fn assert_style_error(body: &str, expected: &str) {
    let (_, diagnostics) = lower_style(body);
    assert!(
        diagnostics.iter().any(|d| d.message.contains(expected)),
        "{body}: {diagnostics:?}"
    );
}

#[test]
fn style_rules_are_lowered_and_checked() {
    let (sheet, diagnostics) = lower_style(
        "motion { jelly: spring(period: 0.5, damping: 0.4) }
         SidebarItem { corner: 8, hover: background(fill.subtle) + scale(1.03, snappy), selected: indicator(accent, edge: leading, width: 4), settle: jelly }
         #[target(macos)] Button.hero { background: color(light: \"#FF2E55\", dark: \"#FF5577\"), size: large }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(sheet.token("jelly").unwrap().period, 0.5);
    assert_eq!(sheet.rules.len(), 2);
    let item = &sheet.rules[0];
    assert_eq!(item.states.len(), 2);
    assert_eq!(item.states[0].effects.len(), 2);
    assert_eq!(item.settle.as_deref(), Some("jelly"));
    assert_eq!(sheet.rules[1].targets, ["macos"]);
    assert_eq!(
        style::variants(&sheet),
        [("Button".to_string(), "hero".to_string())]
    );

    let (sheet, diagnostics) = lower_style(
        "Button.card { shadow: 4, hover: shadow(12, y: 5, opacity: 0.3) + scale(1.03, snappy) }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let card = &sheet.rules[0];
    use ir::style::StyleEffect;
    assert_eq!(
        card.base[0],
        StyleEffect::Shadow {
            radius: 4.0,
            y: 4.0 / 3.0,
            opacity: 0.2
        }
    );
    assert_eq!(
        card.states[0].effects[0],
        StyleEffect::Shadow {
            radius: 12.0,
            y: 5.0,
            opacity: 0.3
        }
    );

    // A border at rest takes a width as the states' does.
    let (sheet, diagnostics) = lower_style(
        "Button.day { border: border(fill.subtle, width: 0.5), hover: border(accent) }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(matches!(
        &sheet.rules[0].base[0],
        StyleEffect::Border { width, .. } if *width == 0.5
    ));
    assert!(matches!(
        &sheet.rules[0].states[0].effects[0],
        StyleEffect::Border { width, .. } if *width == 1.0
    ));

    for (body, expected) in [
        ("Button { hover: shadow(-2) }", "radius of 0 or more"),
        ("Slider { corner: 4 }", "does not take style overrides"),
        ("Button { background: brand }", "is not a color role"),
        (
            "Button { hover: scale(1.1, wobble) }",
            "is not a motion token",
        ),
        (
            "Button { selected: fill(accent) }",
            "has no `selected` state",
        ),
        (
            "SidebarItem { hover: fill(accent) }",
            "does not apply in the `hover` state",
        ),
        (
            "Button { background: color(light: \"#FFFFFF\") }",
            "gives both modes",
        ),
        ("#[target(amiga)] Button { corner: 4 }", "is not a platform"),
        ("Button { margin: 4 }", "is not a style property"),
        (
            "Button { width: 4 }",
            "`Button` writes no `width`; a style sets it on Row, Column, Stack",
        ),
        (
            "pattern { plain: check(gap(4)) }",
            "needs a colored band wider than zero",
        ),
        (
            "pattern { plain: stripes(band(accent, 2)) }",
            "a pattern is `check(",
        ),
        (
            "pattern { plain: check(band(brand, 2)) }",
            "is not a color role",
        ),
        // Effects that miss their color, and lengths and opacities out
        // of range.
        (
            "Button { hover: background() }",
            "`background` takes a color, such as `background(accent)`",
        ),
        (
            "Button { hover: foreground() }",
            "`foreground` takes a color",
        ),
        ("Button { hover: border() }", "`border` takes a color"),
        ("SidebarItem { selected: fill() }", "`fill` takes a color"),
        (
            "SidebarItem { selected: indicator(edge: top) }",
            "`indicator` takes a color",
        ),
        (
            "Button { hover: border(accent, width: -1) }",
            "a border's width is 0 or more",
        ),
        (
            "SidebarItem { selected: indicator(accent, width: -3) }",
            "an indicator's width is 0 or more",
        ),
        (
            "Button { hover: opacity(1.5) }",
            "an opacity is from 0 to 1",
        ),
        (
            "Button { hover: opacity(-0.5) }",
            "an opacity is from 0 to 1",
        ),
        ("Button { corner: -4 }", "`corner` is 0 or more"),
        ("Button { padding: -2 }", "`padding` is 0 or more"),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn an_application_lowers_at_most_one_style() {
    let mut diagnostics = Vec::new();
    let sheet = style::lower(&[], &mut diagnostics);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(sheet.motion.len(), ir::style::BUILT_IN_MOTION.len());
    assert_eq!(sheet.transitions, ir::style::built_in_transitions());
    assert!(sheet.rules.is_empty() && sheet.patterns.is_empty());
    assert!(sheet.accents.is_empty() && sheet.text_weights.is_empty());

    // Only the first is lowered; each further one is reported where it
    // is declared.
    let sheet = style::lower(
        &[
            ("a.rs".into(), style_item("Button { corner: 4 }")),
            ("b.rs".into(), style_item("IconButton { corner: 8 }")),
            ("c.rs".into(), style_item("Stack { padding: 2 }")),
        ],
        &mut diagnostics,
    );
    assert_eq!(sheet.rules.len(), 1);
    assert_eq!(sheet.rules[0].component, "Button");
    let files: Vec<&str> = diagnostics
        .iter()
        .map(|d| {
            assert!(d.message.contains("at most one `style!`"), "{d:?}");
            d.location.as_ref().unwrap().file.as_str()
        })
        .collect();
    assert_eq!(files, ["b.rs", "c.rs"]);
}

#[test]
fn motion_tokens_are_springs_that_replace_built_ins_by_name() {
    let (sheet, diagnostics) = lower_style(
        "motion { snappy: spring(period: 0.3, damping: 0.7), wobble: spring(period: 0.6, damping: 0.3) }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(sheet.motion.len(), ir::style::BUILT_IN_MOTION.len() + 1);
    let snappy = sheet.token("snappy").unwrap();
    assert_eq!((snappy.period, snappy.damping), (0.3, 0.7));
    assert_eq!(sheet.token("wobble").unwrap().period, 0.6);
    assert!(sheet.token("smooth").is_some());

    for (body, expected) in [
        ("motion { wobble: 0.5 }", "a motion token is `spring("),
        (
            "motion { wobble: bounce(period: 0.5, damping: 0.5) }",
            "a motion token is `spring(",
        ),
        (
            "motion { wobble: spring(period: 0.5) }",
            "a spring needs `period:` and `damping:`",
        ),
        (
            "motion { wobble: spring(period: 0, damping: 0.5) }",
            "a spring's period and damping are positive",
        ),
        (
            "motion { wobble: spring(period: 0.5, damping: -1) }",
            "a spring's period and damping are positive",
        ),
    ] {
        let (sheet, diagnostics) = lower_style(body);
        assert!(
            diagnostics.iter().any(|d| d.message.contains(expected)),
            "{body}: {diagnostics:?}"
        );
        assert!(sheet.token("wobble").is_none(), "{body}");
    }
}

#[test]
fn transitions_name_a_kind_and_a_motion_token() {
    use ir::style::{Edge, TransitionKind};
    let (sheet, diagnostics) = lower_style(
        "motion { wobble: spring(period: 0.6, damping: 0.3) }
         transition {
             appear: fade(wobble),
             rise: slide(edge: top, distance: 24, snappy),
             drop: slide(),
             unfold: grow(edge: leading),
             open: grow(),
             zoom: pop(from: 0.5),
             pop: pop(0.6, bouncy),
             sheet: move(bottom, wobble),
         }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let kind = |name: &str| {
        let transition = sheet.transition(name).unwrap();
        (transition.kind.clone(), transition.motion.as_str())
    };
    assert_eq!(kind("appear"), (TransitionKind::Fade, "wobble"));
    assert_eq!(
        kind("rise"),
        (
            TransitionKind::Slide {
                edge: Edge::Top,
                distance: 24.0
            },
            "snappy"
        )
    );
    // Without arguments: from the bottom, 16 points, the smooth token.
    assert_eq!(
        kind("drop"),
        (
            TransitionKind::Slide {
                edge: Edge::Bottom,
                distance: 16.0
            },
            "smooth"
        )
    );
    assert_eq!(
        kind("unfold"),
        (
            TransitionKind::Grow {
                edge: Edge::Leading
            },
            "smooth"
        )
    );
    assert_eq!(
        kind("open"),
        (TransitionKind::Grow { edge: Edge::Bottom }, "smooth")
    );
    assert_eq!(kind("zoom"), (TransitionKind::Pop { from: 0.5 }, "smooth"));
    // A sheet: the whole size from the edge.
    assert_eq!(
        kind("sheet"),
        (TransitionKind::Move { edge: Edge::Bottom }, "wobble")
    );
    // A built-in transition is replaced, not declared twice.
    assert_eq!(kind("pop"), (TransitionKind::Pop { from: 0.6 }, "bouncy"));
    assert_eq!(sheet.transitions.len(), 3 + 7);

    for (body, expected) in [
        ("transition { a: fade }", "a transition is `fade(token)`"),
        (
            "transition { a: spin(smooth) }",
            "`spin` is not a transition; use fade, pop, grow, slide or move",
        ),
        (
            "transition { a: slide(edge: left) }",
            "`left` is not an edge; use leading, trailing, top or bottom",
        ),
        (
            "transition { a: fade(wobbly) }",
            "`wobbly` is not a motion token; declare it under `motion { … }`",
        ),
    ] {
        assert_style_error(body, expected);
    }
    let (sheet, _) = lower_style("transition { a: spin(smooth) }");
    assert!(sheet.transition("a").is_none());
}

#[test]
fn patterns_weave_colored_bands_and_gaps() {
    use ir::style::{Band, ColorRef};
    let (sheet, diagnostics) = lower_style(
        r##"pattern {
            tartan: check(band(accent, 4), gap(2), band(color(light: "#102030", dark: "#405060"), 1, 0.5)),
            plain: check(band(accent, 1)),
            plain: check(band(accent, 2), twill: true),
        }"##,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let tartan = sheet.pattern("tartan").unwrap();
    assert_eq!(
        tartan.bands,
        [
            // A band is opaque unless it says otherwise.
            Band {
                color: Some(ColorRef::Role {
                    role: "accent".into()
                }),
                width: 4.0,
                opacity: 1.0
            },
            Band {
                color: None,
                width: 2.0,
                opacity: 0.0
            },
            Band {
                color: Some(ColorRef::Fixed {
                    light: ir::Srgb::parse("#102030").unwrap(),
                    dark: ir::Srgb::parse("#405060").unwrap()
                }),
                width: 1.0,
                opacity: 0.5
            },
        ]
    );
    assert!(!tartan.twill);
    // A later pattern of the same name replaces the earlier one.
    assert_eq!(sheet.patterns.len(), 2);
    let plain = sheet.pattern("plain").unwrap();
    assert_eq!(plain.bands[0].width, 2.0);
    assert!(plain.twill);

    for (body, expected) in [
        (
            "pattern { a: check(band(accent)) }",
            "a band is `band(color, width, opacity)`",
        ),
        (
            "pattern { a: check(band(accent, wide)) }",
            "a band's width is a number",
        ),
        (
            "pattern { a: check(band(accent, 2, half)) }",
            "a band's opacity is a number",
        ),
        (
            "pattern { a: check(band(accent, 2), gap(wide)) }",
            "a gap's width is a number",
        ),
        (
            "pattern { a: check(band(accent, 2), stripe(1)) }",
            "a pattern holds `band(…)`, `gap(…)` and `twill: true`",
        ),
        ("pattern { a: plaid }", "a pattern is `check(band(color"),
        (
            "pattern { a: check(band(accent, 0)) }",
            "a pattern needs a colored band wider than zero",
        ),
        (
            "pattern { a: check(band(accent, 2), gap()) }",
            "a gap is `gap(width)`",
        ),
        (
            "pattern { a: check(band(accent, 2), band(accent, -2)) }",
            "a band's width is 0 or more",
        ),
        (
            "pattern { a: check(band(accent, 2), gap(-1)) }",
            "a gap's width is 0 or more",
        ),
        (
            "pattern { a: check(band(accent, 2, 1.5)) }",
            "a band's opacity is from 0 to 1",
        ),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn accents_are_colors_for_both_modes() {
    use ir::style::ColorRef;
    let red = ir::Srgb::parse("#FF0000").unwrap();
    let (sheet, diagnostics) = lower_style(
        r##"accents {
            red: "#FF0000",
            blue: color(light: "#0000FF", dark: "#8080FF"),
            green: "#00FF00",
            green: "#008800",
            pink: "#F48BA6",
        }"##,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    // One hex color that reads in both modes serves both as chosen.
    assert_eq!(
        sheet.accent("red").unwrap().color,
        ColorRef::Fixed {
            light: red,
            dark: red
        }
    );
    assert_eq!(
        sheet.accent("blue").unwrap().color,
        ColorRef::Fixed {
            light: ir::Srgb::parse("#0000FF").unwrap(),
            dark: ir::Srgb::parse("#8080FF").unwrap()
        }
    );
    // A later accent of the same name replaces the earlier one.
    assert_eq!(sheet.accents.len(), 4);
    let green = ir::Srgb::parse("#008800").unwrap();
    assert_eq!(
        sheet.accent("green").unwrap().color,
        ColorRef::Fixed {
            light: green,
            dark: green
        }
    );
    // A pale one darkens on light surfaces until it and the text on it
    // read, and stays as chosen on dark ones.
    let pink = ir::Srgb::parse("#F48BA6").unwrap();
    let ColorRef::Fixed { light, dark } = sheet.accent("pink").unwrap().color.clone() else {
        panic!("an accent is a fixed color");
    };
    assert_eq!(dark, pink);
    assert_ne!(light, pink);

    for (body, expected) in [
        (
            r##"accents { red: "#F00" }"##,
            "`#F00` is not a `#RRGGBB` color",
        ),
        (
            r##"accents { red: color(light: "#FF0000", dark: "red") }"##,
            "`red` is not a `#RRGGBB` color",
        ),
        (
            r##"accents { red: color(light: "#FF0000", dark: 3) }"##,
            "a color is written `\"#RRGGBB\"`",
        ),
        (
            r##"accents { red: color(light: "#FF0000", night: "#000000") }"##,
            "write `color(light: \"#RRGGBB\", dark: \"#RRGGBB\")`",
        ),
        (
            r##"accents { red: color(light: "#FF0000") }"##,
            "a fixed color gives both modes",
        ),
    ] {
        assert_style_error(body, expected);
        assert!(lower_style(body).0.accents.is_empty(), "{body}");
    }
}

#[test]
fn text_styles_take_a_weight_and_a_size() {
    use ir::style::TextWeight;
    let (sheet, diagnostics) = lower_style(
        "text {
            large_title: heavy,
            title: font(size: 30, weight: semibold),
            body: font(size: 15, tv: 18),
            caption: bold,
            caption: light,
        }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let weight = |style: &str, weight: &str, size: Option<f64>, tv_size: Option<f64>| TextWeight {
        style: style.into(),
        weight: weight.into(),
        size,
        tv_size,
    };
    assert_eq!(
        sheet.text_weights,
        [
            weight("large_title", "heavy", None, None),
            weight("title", "semibold", Some(30.0), None),
            // A size alone keeps the regular weight; `tv` is the size on a
            // television.
            weight("body", "regular", Some(15.0), Some(18.0)),
            // A later entry for a style replaces the earlier one.
            weight("caption", "light", None, None),
        ]
    );

    for (body, expected) in [
        ("text { poster: heavy }", "`poster` is not a text style"),
        (
            "text { control: font(size: 14) }",
            "`control` is the platform's control font",
        ),
        ("text { title: chunky }", "`chunky` is not a weight"),
        (
            "text { title: font(weight: chunky) }",
            "`chunky` is not a weight",
        ),
        (
            "text { title: font(size: big) }",
            "`font` takes `size: points`, `tv: points` (the size on a television) and `weight: name`",
        ),
        (
            "text { title: 700 }",
            "a text style takes a weight, such as `heavy`",
        ),
        (
            "text { title: font(size: -3) }",
            "a text size is more than 0 points",
        ),
        (
            "text { title: font(size: 0, weight: bold) }",
            "a text size is more than 0 points",
        ),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn style_rules_take_base_properties_states_and_platforms() {
    use ir::style::{ColorRef, ControlSize, Edge, StyleEffect, StyleState};
    let role = |role: &str| ColorRef::Role { role: role.into() };
    let (sheet, diagnostics) = lower_style(
        r#"#[target(ios, android)]
        #[exempt(browser, "no hover on touch")]
        Button.pill {
            corner: 12,
            padding: 6,
            size: small,
            foreground: text.primary,
            border: control.border,
            hover: offset(y: -2, snappy) + opacity(0.8) + border(accent, width: 2),
            pressed: scale(x: 0.97, y: 0.9, press),
            focus: system,
            disabled: none,
        }
        SidebarItem { selected: fill(accent) + indicator(accent) + indicator(accent, edge: bottom) }
        IconButton.flat { size: extra_large }"#,
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let pill = &sheet.rules[0];
    assert_eq!(pill.variant.as_deref(), Some("pill"));
    assert_eq!(pill.targets, ["ios", "android"]);
    assert_eq!(pill.exempt, ["browser"]);
    assert_eq!(
        pill.base,
        [
            StyleEffect::Corner { radius: 12.0 },
            StyleEffect::Padding { length: 6.0 },
            StyleEffect::Size {
                size: ControlSize::Small
            },
            StyleEffect::Foreground {
                color: role("text.primary")
            },
            // A border is one point wide unless it says otherwise.
            StyleEffect::Border {
                color: role("control.border"),
                width: 1.0
            },
        ]
    );
    let states: Vec<(StyleState, &[StyleEffect])> = pill
        .states
        .iter()
        .map(|state| (state.state, state.effects.as_slice()))
        .collect();
    assert_eq!(
        states,
        [
            (
                StyleState::Hover,
                &[
                    StyleEffect::Offset {
                        x: 0.0,
                        y: -2.0,
                        motion: "snappy".into()
                    },
                    // Without a token, effects move with `smooth`.
                    StyleEffect::Opacity {
                        value: 0.8,
                        motion: "smooth".into()
                    },
                    StyleEffect::Border {
                        color: role("accent"),
                        width: 2.0
                    },
                ][..]
            ),
            (
                StyleState::Pressed,
                &[StyleEffect::Scale {
                    x: 0.97,
                    y: 0.9,
                    motion: "press".into()
                }][..]
            ),
            (StyleState::Focus, &[StyleEffect::System][..]),
            (StyleState::Disabled, &[StyleEffect::Nothing][..]),
        ]
    );
    // An indicator marks the leading edge, three points wide, unless it
    // says otherwise.
    assert_eq!(
        sheet.rules[1].states[0].effects,
        [
            StyleEffect::Fill {
                color: role("accent")
            },
            StyleEffect::Indicator {
                color: role("accent"),
                edge: Edge::Leading,
                width: 3.0
            },
            StyleEffect::Indicator {
                color: role("accent"),
                edge: Edge::Bottom,
                width: 3.0
            },
        ]
    );
    assert_eq!(
        sheet.rules[2].base,
        [StyleEffect::Size {
            size: ControlSize::ExtraLarge
        }]
    );
    assert_eq!(
        style::variants(&sheet),
        [
            ("Button".to_string(), "pill".to_string()),
            ("IconButton".to_string(), "flat".to_string())
        ]
    );

    let (stack_sheet, stack_diagnostics) = lower_style("Stack { hover: scale(1.03, snappy) }");
    assert!(stack_diagnostics.is_empty(), "{stack_diagnostics:?}");
    assert_eq!(stack_sheet.rules[0].states.len(), 1);

    for (body, expected) in [
        ("Form { hover: scale(1.1) }", "`Form` has no `hover` state"),
        ("Button { corner: round }", "corner `round` is not declared"),
        ("Button { corner: \"8\" }", "`corner` is a number"),
        ("Button { padding: wide }", "`padding` is a number"),
        (
            "Button { size: huge }",
            "`size` is small, regular, large or extra_large",
        ),
        ("Button { settle: wobbly }", "`settle` names a motion token"),
        (
            "#[exempt(amiga, \"old\")] Button { corner: 4 }",
            "`amiga` is not a platform",
        ),
        (
            "Button { hover: glow(accent) }",
            "`glow` is not a style effect",
        ),
        ("Button { hover: 3 }", "expected an effect such as"),
        (
            "Button { hover: scale(snappy) }",
            "write `scale(1.03, token)` or `scale(x: 0.97, y: 0.9, token)`",
        ),
        (
            "Button { hover: opacity(snappy) }",
            "write `opacity(0.6, token)`",
        ),
        (
            "Button { hover: shadow(opacity: 0.5) }",
            "write `shadow(12)` or `shadow(12, y: 4, opacity: 0.2)`",
        ),
        (
            "Button { hover: shadow(8, opacity: 1.5) }",
            "an opacity from 0 to 1",
        ),
        (
            "Button { hover: indicator(accent) }",
            "`indicator` does not apply in the `hover` state",
        ),
        (
            "SidebarItem { selected: indicator(accent, edge: left) }",
            "`left` is not an edge",
        ),
        (
            "Button { background: rgb(1, 2, 3) }",
            "a color is a role such as `accent` or `color(light: …, dark: …)`",
        ),
    ] {
        assert_style_error(body, expected);
    }
    // An effect that does not apply is left out; the others stay.
    let (sheet, _) = lower_style("Button { hover: indicator(accent) + scale(1.1) }");
    assert_eq!(sheet.rules[0].states[0].effects.len(), 1);
    assert_eq!(sheet.rules[0].states[0].effects[0].name(), "scale");
}

#[test]
fn controls_placed_directly_in_a_window_use_their_style() {
    let source = format!(
        "{}\nstyle! {{ Button.hero {{ corner: 8 }} IconButton {{ corner: 4 }} }}\n",
        wrap("Spacer").replace(
            "page(app: app, windows: windows)",
            r#"Button(id: grow, label: tr! { "en" => "Grow", "ja" => "拡大" }, variant: hero) => app.add(1)"#,
        )
    );
    let app = compile_ui(&source)
        .unwrap_or_else(|errors| panic!("{errors:?}"))
        .app;
    let names: Vec<String> = bern_target_api::style::used(&app, "macos")
        .into_iter()
        .map(|style| style.name)
        .collect();
    // No `IconButton` is placed anywhere, so its rule is not used.
    assert_eq!(names, ["buttonHero"]);
}

#[test]
fn controlled_popovers_validate_state_and_dismissal_action() {
    let label = r#"tr! { "en" => "Settings", "ja" => "設定" }"#;
    for (body, expected) in [
        (
            format!("PopoverButton(id: settings, label: {label}, open: true) {{ Spacer }}"),
            "needs an action",
        ),
        (
            format!(
                "PopoverButton(id: settings, label: {label}, open: true, presented: draft.on) {{ Spacer }} => app.add(1)"
            ),
            "not both",
        ),
        (
            format!(
                "PopoverButton(id: settings, label: {label}, presented: app.count) {{ Spacer }}"
            ),
            "session",
        ),
        (
            format!("PopoverButton(id: settings, label: {label}) {{ Spacer }} => app.add(1)"),
            "action needs `open`",
        ),
        (
            format!(
                "PopoverButton(id: settings, label: {label}, open: app.count) {{ Spacer }} => app.add(1)"
            ),
            "bool",
        ),
    ] {
        let message = errors(&body);
        assert!(message.contains(expected), "{body}: {message}");
    }
    let protocol = PROTOCOL
        .replace("pub count: i64,", "pub count: i64, pub panel: bool,")
        .replace(
            "fn add(",
            "fn panel(&mut self, open: bool) -> Result<(), CommandError>; fn add(",
        );
    compile_project(&protocol, &wrap(&format!(
        "Column {{ PopoverButton(id: settings, label: {label}, open: app.panel) {{ Spacer }} => app.panel(app.panel) PopoverButton(id: draft, label: {label}, presented: draft.on) {{ Spacer }} PopoverButton(id: local, label: {label}) {{ Spacer }} }}"
    ))).unwrap();
}

#[test]
fn controlled_settings_reject_ambiguous_sources_and_non_enum_selections() {
    let label = r#"tr! { "en" => "Preference", "ja" => "設定" }"#;
    for (body, message) in [
        (
            format!("Switch(id: flag, label: {label}, checked: true)"),
            "needs an action",
        ),
        (
            format!(
                "Switch(id: flag, label: {label}, checked: true, value: draft.on) => app.add(1)"
            ),
            "exactly one",
        ),
        (
            format!("Picker(id: mode, label: {label}, selected: app.count) => app.add(1)"),
            "enum",
        ),
        (
            format!("SplitButton(id: split, label: {label}, checked: true) {{ Spacer }}"),
            "needs an action",
        ),
        (
            format!(
                "SplitButton(id: split, label: {label}, checked: true, value: draft.on) {{ Spacer }} => app.add(1)"
            ),
            "exactly one",
        ),
        (
            format!("SplitButton(id: split, label: {label}) {{ Spacer }}"),
            "exactly one",
        ),
    ] {
        assert!(errors(&body).contains(message), "{}", errors(&body));
    }
    compile_ui(&wrap(&format!("Column {{ Switch(id: flag, label: {label}, checked: true) => app.add(1) Picker(id: mode, label: {label}, selected: app.mode) => app.add(1) }}"))).unwrap();
    // A split button shows engine state and changes it with its action,
    // or toggles a draft field as before.
    compile_ui(&wrap(&format!("Column {{ SplitButton(id: split, label: {label}, checked: true) {{ Spacer }} => app.add(1) SplitButton(id: drafted, label: {label}, value: draft.on) {{ Spacer }} }}"))).unwrap();
}

#[test]
fn chip_pickers_take_no_button_size() {
    let label = r#"tr! { "en" => "Mode", "ja" => "モード" }"#;
    let message = errors(&format!(
        "Picker(id: mode, label: {label}, value: draft.mode, style: chips, height: 30)"
    ));
    assert!(
        message.contains("`style: chips` shows a chip per option"),
        "{message}"
    );
    // `shape: capsule` draws each chip as a capsule.
    compile_ui(&wrap(&format!(
        "Column {{ Picker(id: mode, label: {label}, value: draft.mode, style: chips, shape: capsule) }}"
    )))
    .unwrap();
    compile_ui(&wrap(&format!(
        "Flow(gap: 10) {{ Spacer Picker(id: mode, label: {label}, value: draft.mode, style: chips, label_hidden: true) }}"
    )))
    .unwrap();
}

#[test]
fn hold_after_requires_hold_and_positive_seconds() {
    let missing_hold = errors(r#"Shortcut(key: "right", hold_after: 0.3) => app.add(1)"#);
    assert!(
        missing_hold.contains("`hold_after` on `Shortcut` requires `hold`"),
        "{missing_hold}"
    );
    let zero = errors(r#"Shortcut(key: "right", hold: draft.on, hold_after: 0) => app.add(1)"#);
    assert!(
        zero.contains("`hold_after` on `Shortcut` must be greater than 0"),
        "{zero}"
    );
    compile_ui(&wrap(
        r#"Column { Shortcut(key: "right", hold: draft.on, hold_after: 0.25) => app.add(1) }"#,
    ))
    .unwrap();
}

#[test]
fn player_scene_and_controlled_slider_validate_sources() {
    let label = r#"tr! { "en" => "Position", "ja" => "位置" }"#;
    for (body, message) in [
        (
            format!("Slider(id: position, label: {label}, current: app.count, min: 0, max: 100)"),
            "needs an action",
        ),
        (
            format!(
                "Slider(id: position, label: {label}, current: app.count, value: draft.size, min: 0, max: 100) => app.add(app.count)"
            ),
            "exactly one",
        ),
    ] {
        assert!(errors(&body).contains(message), "{}", errors(&body));
    }
    let body = format!(
        r#"ScaleBox(width: 1280, height: 800) {{
        Positioned(x: -68, y: 14, width: 54, height: 16) {{
            Text(content: app.title, style: caption, font_size: if draft.on {{ 20 }} else {{ 30 }})
        }}
        Slider(id: position, label: {label}, current: app.count, min: 0, max: 100) => app.add(app.count)
    }}"#
    );
    compile_ui(&wrap(&body)).unwrap();
}

#[test]
fn slide_and_grow_take_their_edge_and_distance_by_name_or_by_position() {
    use ir::style::{Edge, TransitionKind};
    let (sheet, diagnostics) = lower_style(
        "transition {
             page: slide(bottom, 12, smooth),
             panel: slide(trailing, 24, hero),
             named: slide(edge: trailing, distance: 24, hero),
             mixed: slide(top, distance: 30, bouncy),
             drop: slide(top, jelly),
             lift: slide(leading),
             near: slide(8, snappy),
             unfold: grow(trailing, jelly),
             rise: grow(top),
         }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let kind = |name: &str| {
        let transition = sheet.transition(name).unwrap();
        (transition.kind.clone(), transition.motion.as_str())
    };
    let slide = |edge, distance| TransitionKind::Slide { edge, distance };
    assert_eq!(kind("page"), (slide(Edge::Bottom, 12.0), "smooth"));
    assert_eq!(kind("panel"), (slide(Edge::Trailing, 24.0), "hero"));
    assert_eq!(kind("named"), kind("panel"));
    assert_eq!(kind("mixed"), (slide(Edge::Top, 30.0), "bouncy"));
    assert_eq!(kind("drop"), (slide(Edge::Top, 16.0), "jelly"));
    // A name alone is the edge when it is one, otherwise the token.
    assert_eq!(kind("lift"), (slide(Edge::Leading, 16.0), "smooth"));
    assert_eq!(kind("near"), (slide(Edge::Bottom, 8.0), "snappy"));
    assert_eq!(
        kind("unfold"),
        (
            TransitionKind::Grow {
                edge: Edge::Trailing
            },
            "jelly"
        )
    );
    assert_eq!(
        kind("rise"),
        (TransitionKind::Grow { edge: Edge::Top }, "smooth")
    );

    let not_an_edge = "is not an edge; use leading, trailing, top or bottom";
    for (body, expected) in [
        ("transition { a: slide(right, 24, hero) }", not_an_edge),
        ("transition { a: slide(left, smooth) }", not_an_edge),
        ("transition { a: grow(right, jelly) }", not_an_edge),
        ("transition { a: grow(edge: left) }", not_an_edge),
        (
            "transition { a: slide(right) }",
            "`right` is neither an edge nor a motion token",
        ),
        (
            "transition { a: slide(top, 24, wobbly) }",
            "`wobbly` is not a motion token",
        ),
        (
            "transition { a: slide(bottom, -12, smooth) }",
            "a slide's distance is 0 or more",
        ),
        (
            "transition { a: slide(bottom, 12, 24, smooth) }",
            "write `slide(bottom, 16, token)`",
        ),
        (
            "transition { a: slide(edge: top, bottom, smooth) }",
            "write `slide(bottom, 16, token)`",
        ),
        (
            "transition { a: slide(top, 24, hero, jelly) }",
            "write `slide(bottom, 16, token)`",
        ),
        (
            "transition { a: grow(bottom, 12, smooth) }",
            "write `grow(bottom, token)`",
        ),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn styles_set_the_lengths_elements_write_for_their_platforms() {
    use ir::style::{Metric, StyleEffect};
    let (sheet, diagnostics) = lower_style(
        "Row.brand { gap: 5, padding_x: 12 }
         #[target(browser)] Row.brand { gap: 10, padding_x: 0, width: fit }
         Form.settings { gap: 10, row_height: 44, padding_y: 6 }
         IconButton.transport { font_size: 20, height: 14 }",
    );
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let metric = |metric, value| StyleEffect::Metric { metric, value };
    assert_eq!(
        sheet.rules[1].base,
        vec![
            metric(Metric::Gap, Some(10.0)),
            metric(Metric::PaddingX, Some(0.0)),
            metric(Metric::Width, None),
        ]
    );
    assert!(
        sheet.rules[2]
            .base
            .contains(&metric(Metric::RowHeight, Some(44.0)))
    );
    assert_eq!(
        sheet.rules[3].base,
        vec![
            metric(Metric::FontSize, Some(20.0)),
            metric(Metric::Height, Some(14.0)),
        ]
    );
    for (body, expected) in [
        (
            "Button.x { gap: 4 }",
            "`Button` writes no `gap`; a style sets it on Row, Column, Form",
        ),
        (
            "Row.x { font_size: 13 }",
            "`Row` writes no `font_size`; a style sets it on IconButton",
        ),
        ("Row.x { width: wide }", "`width` is a length or `fit`"),
        ("Row.x { gap: -1 }", "`gap` is 0 or more"),
        ("Row.x { gap: fit }", "`gap` is a number"),
        (
            "IconButton.x { font_size: 0 }",
            "`font_size` is more than 0",
        ),
        ("Row.x { hover: scale(1.1) }", "`Row` has no `hover` state"),
    ] {
        assert_style_error(body, expected);
    }
}

#[test]
fn webview_capability_prunes_branches_components_and_bound_expressions() {
    let ui = r#"
#[component]
pub fn animated() -> impl View { ui! { Text(content: tr! { "en" => "animated", "ja" => "animated" }) } }
#[component]
pub fn still() -> impl View { ui! { Text(content: tr! { "en" => "still", "ja" => "still" }) } }
#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }) {
                Column(gap: if window.webview { 10 } else { 20 }) {
                    if window.webview { animated() } else { still() }
                    if window.webview && app.count > 0 { animated() }
                }
            }
        }
    }
}
"#;
    let app = compile_ui(ui).unwrap().app;
    for enabled in [true, false] {
        let app = app.with_webview(enabled);
        assert!(
            app.component(if enabled { "animated" } else { "still" })
                .is_some()
        );
        assert!(
            app.component(if enabled { "still" } else { "animated" })
                .is_none()
        );
        let json = serde_json::to_string(&app).unwrap();
        assert!(
            !json.contains("\"field\":\"webview\""),
            "capabilities must not reach runtime bindings"
        );
    }
}

#[test]
fn excluded_modules_do_not_load_sources_or_contribute_to_the_catalog() {
    let ui =
        wrap("Column { if build.modules.downloads { nonexistent(app: missing) } else { Spacer } }");
    let dir = write_project(
        PROTOCOL,
        &ui,
        "\n[[modules]]\npath = \"missing-implementation\"\n",
    );
    std::fs::create_dir_all(dir.join("missing-implementation")).unwrap();
    // No Rust files or Cargo manifests: identity metadata is enough to exclude it.
    std::fs::write(
        dir.join("missing-implementation/Bern.toml"),
        "[module]\nid = \"downloads\"\ndepends = []\n",
    )
    .unwrap();
    let config = config::load_excluding(&dir.join("Bern.toml"), &["downloads".into()]).unwrap();
    assert!(config.modules.is_empty());
    let compiled = compile(&config).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(compiled.module_protocols.is_empty());
    assert!(
        !serde_json::to_string(&compiled.app)
            .unwrap()
            .contains("nonexistent")
    );
    let errors = config::load_excluding(&dir.join("Bern.toml"), &["typo".into()]).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.message.contains("unknown module `typo`"))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn excluding_a_required_module_reports_the_retained_dependency_chain() {
    let dir = write_project(
        PROTOCOL,
        &wrap("Spacer"),
        "\n[[modules]]\npath = \"a\"\n[[modules]]\npath = \"b\"\n[[modules]]\npath = \"c\"\n",
    );
    for (id, depends) in [("a", "[]"), ("b", "[\"a\"]"), ("c", "[\"b\"]")] {
        std::fs::create_dir_all(dir.join(id)).unwrap();
        std::fs::write(
            dir.join(id).join("Bern.toml"),
            format!("[module]\nid = {id:?}\ndepends = {depends}\n"),
        )
        .unwrap();
    }
    let errors = config::load_excluding(&dir.join("Bern.toml"), &["a".into()]).unwrap_err();
    assert!(
        errors.iter().any(|e| e.message.contains("c -> b -> a")),
        "{errors:?}"
    );
    let config = config::load_excluding(
        &dir.join("Bern.toml"),
        &["a".into(), "b".into(), "c".into()],
    )
    .unwrap();
    assert!(config.modules.is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn runtime_palette_requires_text_and_is_optional() {
    let plain = wrap("Spacer");
    assert!(compile_ui(&plain).unwrap().app.windows.palette.is_none());
    let source = |binding: &str| {
        plain.replace(
            "WindowSet(handle: AppWindows, primary: main)",
            &format!("WindowSet(handle: AppWindows, primary: main, palette: {binding})"),
        )
    };
    let compiled = compile_ui(&source("app.title")).unwrap();
    assert_eq!(compiled.app.windows.palette.unwrap().ty, Type::Text);
    let errors = compile_ui(&source("app.mode")).err().unwrap();
    assert!(
        errors
            .iter()
            .any(|e| e.to_string().contains("`palette` is a text binding"))
    );
}

#[test]
fn runtime_dynamic_color_requires_bool_and_is_optional() {
    let plain = wrap("Spacer");
    assert!(
        compile_ui(&plain)
            .unwrap()
            .app
            .windows
            .dynamic_color
            .is_none()
    );
    let source = |binding: &str| {
        plain.replace(
            "WindowSet(handle: AppWindows, primary: main)",
            &format!("WindowSet(handle: AppWindows, primary: main, dynamic_color: {binding})"),
        )
    };
    let compiled = compile_ui(&source("app.count > 0")).unwrap();
    assert_eq!(
        compiled.app.windows.dynamic_color.as_ref().unwrap().ty,
        Type::Bool
    );
    let count_field = compiled
        .app
        .protocol
        .state
        .iter()
        .position(|field| field.name == "count")
        .unwrap();
    assert!(
        compiled
            .app
            .window_engine_fields("main")
            .contains(&count_field),
        "window_engine_fields should track engine fields read by WindowSet(dynamic_color:)"
    );
    let errors = compile_ui(&source("app.title")).err().unwrap();
    assert_eq!(
        errors.len(),
        1,
        "non-bool dynamic_color must emit a single diagnostic without duplicates: {errors:?}"
    );
    assert!(errors[0].to_string().contains("must be bool"), "{errors:?}");
}

#[test]
fn window_set_font_family_accepts_static_and_dynamic_text() {
    let plain = wrap("Spacer");
    assert!(
        compile_ui(&plain)
            .unwrap()
            .app
            .windows
            .font_family
            .is_none()
    );
    let source = |value: &str| {
        plain.replace(
            "WindowSet(handle: AppWindows, primary: main)",
            &format!("WindowSet(handle: AppWindows, primary: main, font_family: {value})"),
        )
    };
    let static_compiled = compile_ui(&source("\"Source Han Sans\"")).unwrap();
    assert_eq!(
        static_compiled.app.windows.font_family.as_ref().unwrap().ty,
        Type::Text
    );
    let dynamic_compiled = compile_ui(&source("app.title")).unwrap();
    assert_eq!(
        dynamic_compiled
            .app
            .windows
            .font_family
            .as_ref()
            .unwrap()
            .ty,
        Type::Text
    );
    let title_field = dynamic_compiled
        .app
        .protocol
        .state
        .iter()
        .position(|f| f.name == "title")
        .unwrap();
    assert!(
        dynamic_compiled
            .app
            .window_engine_fields("main")
            .contains(&title_field)
    );
    assert!(compile_ui(&source("app.mode")).is_err());
}

#[test]
fn text_font_family_accepts_static_and_dynamic_text() {
    let static_ok = compile_ui(&wrap(
        r#"Text(content: tr! { "en" => "Hello", "ja" => "こんにちは" }, font_family: "Noto Serif")"#,
    ))
    .unwrap();
    let page = static_ok.app.component("page").unwrap();
    let ir::Node::Element(el) = &page.body else {
        panic!("expected Text element");
    };
    assert_eq!(el.expr("font_family").unwrap().ty, Type::Text);

    let dynamic_ok = compile_ui(&wrap(
        r#"Text(content: tr! { "en" => "Hello", "ja" => "こんにちは" }, font_family: if draft.on { app.title } else { "" })"#,
    ))
    .unwrap();
    let title_field = dynamic_ok
        .app
        .protocol
        .state
        .iter()
        .position(|f| f.name == "title")
        .unwrap();
    assert!(
        dynamic_ok
            .app
            .window_engine_fields("main")
            .contains(&title_field)
    );

    let bad = compile_ui(&wrap(
        r#"Text(content: tr! { "en" => "Hello", "ja" => "こんにちは" }, font_family: app.mode)"#,
    ));
    assert!(bad.is_err());
}

/// `wrap`'s project with a `MenuBar` of `menus` in the window set, whose
/// root reads the main window's `Draft`.
fn with_menu_bar(body: &str, menus: &str) -> String {
    wrap(body)
        .replace(
            "pub fn app(app: demo::Client, windows: AppWindows) -> impl View {",
            "pub fn app(app: demo::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {",
        )
        .replace(
            "                about_page()\n            }\n",
            &format!("                about_page()\n            }}\n            {menus}\n"),
        )
}

#[test]
fn the_menu_bar_lowers_into_the_window_catalog_with_the_primary_windows_drafts() {
    let ui = with_menu_bar(
        "Spacer",
        r#"MenuBar {
                CommandMenu(role: file) {
                    CommandItem(id: open, label: tr! { "en" => "Open", "ja" => "開く" }, shortcut: "cmd+o", pick: draft.file, files: "video") => app.add(1)
                }
                CommandMenu(label: tr! { "en" => "Count", "ja" => "数" }) {
                    CommandItem(id: add, label: tr! { "en" => "Add", "ja" => "追加" }, shortcut: app.title, enabled: app.count > 0, checked: draft.on) => app.add(1)
                    Divider
                    CommandMenu(label: tr! { "en" => "More", "ja" => "他" }) {
                        if app.count > 2 {
                            CommandItem(id: about, label: tr! { "en" => "About", "ja" => "情報" }) => windows.about.open()
                        }
                    }
                }
            }"#,
    );
    let app = compile_ui(&ui).unwrap_or_else(|e| panic!("{e:?}")).app;
    let bar = app.windows.menu_bar.as_ref().expect("the menu bar");
    assert_eq!(bar.children.len(), 2);
    let main = app.window("main").unwrap();
    assert!(
        main.sessions.iter().any(|session| session == "Draft"),
        "the primary window owns the drafts the menu bar reads: {:?}",
        main.sessions
    );
    let json = serde_json::to_string(bar).unwrap();
    assert!(json.contains("\"shortcut\":{\"kind\":\"expr\""), "{json}");
    // `window.menu_bar` folds to true on desktop platforms, false on platforms
    // without a menu bar, and remains runtime-evaluated on iOS (iPad vs iPhone)
    // and Web browsers (desktop viewport vs narrow viewport).
    let page = |app: &bern_ir::Application| {
        serde_json::to_string(&app.component("page").unwrap().body).unwrap()
    };
    let probe = compile_ui(&with_menu_bar(
        r#"Column { if window.menu_bar { Text(content: tr! { "en" => "Mac", "ja" => "Mac" }) } else { Spacer } }"#,
        "MenuBar { CommandMenu(role: help) { CommandItem(id: about, label: tr! { \"en\" => \"About\", \"ja\" => \"情報\" }) => windows.about.open() } }",
    ))
    .unwrap()
    .app;
    for desktop in ["macos", "windows", "linux"] {
        let rendered = page(&probe.on_platform(desktop));
        assert!(rendered.contains("\"Text\""), "{desktop}: {rendered}");
        assert!(!rendered.contains("menu_bar"), "{desktop}: {rendered}");
    }
    for no_bar in ["android", "tvos", "watchos"] {
        let rendered = page(&probe.on_platform(no_bar));
        assert!(!rendered.contains("\"Text\""), "{no_bar}: {rendered}");
        assert!(!rendered.contains("menu_bar"), "{no_bar}: {rendered}");
    }
    for dynamic in ["ios", "browser"] {
        let rendered = page(&probe.on_platform(dynamic));
        assert!(rendered.contains("\"Text\""), "{dynamic}: {rendered}");
        assert!(rendered.contains("menu_bar"), "{dynamic}: {rendered}");
    }
}

#[test]
fn menu_bar_shapes_are_checked() {
    for (menus, expected) in [
        (
            "MenuBar { CommandMenu { CommandItem(id: a, label: tr! { \"en\" => \"A\", \"ja\" => \"A\" }) => app.add(1) } }",
            "takes `label:` for a menu of its own, or `role:`",
        ),
        (
            "MenuBar { CommandMenu(label: tr! { \"en\" => \"A\", \"ja\" => \"A\" }) { CommandMenu(role: file) { Divider } } }",
            "a submenu takes `label:`",
        ),
        (
            "MenuBar { CommandMenu(role: view) { Button(id: b, label: tr! { \"en\" => \"B\", \"ja\" => \"B\" }) => app.add(1) } }",
            "cannot contain `Button`",
        ),
        (
            "MenuBar { CommandMenu(role: view) { CommandItem(id: a, label: tr! { \"en\" => \"A\", \"ja\" => \"A\" }) } }",
            "B301",
        ),
        (
            "MenuBar { CommandMenu(role: view) { Divider } } MenuBar { CommandMenu(role: help) { Divider } }",
            "has one `MenuBar`",
        ),
    ] {
        let errors = match compile_ui(&with_menu_bar("Spacer", menus)) {
            Ok(_) => panic!("expected `{menus}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(errors.contains(expected), "`{menus}`: {errors}");
    }
    let errors =
        errors(r#"CommandItem(id: a, label: tr! { "en" => "A", "ja" => "A" }) => app.add(1)"#);
    assert!(
        errors.contains("may only appear directly inside CommandMenu"),
        "{errors}"
    );
}

#[test]
fn the_status_item_lowers_into_the_window_catalog_and_belongs_to_no_window() {
    let ui = with_menu_bar(
        "Spacer",
        r#"StatusItem(icon: "star", label: tr! { "en" => "Demo", "ja" => "デモ" }, login_item: true) {
                CommandItem(id: add, label: tr! { "en" => "Add", "ja" => "追加" }, enabled: app.count > 0, checked: app.count > 2) => app.add(1)
                Divider
                CommandMenu(label: tr! { "en" => "More", "ja" => "他" }) {
                    if app.count > 2 {
                        CommandItem(id: about, label: tr! { "en" => "About", "ja" => "情報" }) => windows.about.open()
                    }
                }
            }"#,
    );
    let app = compile_ui(&ui).unwrap_or_else(|e| panic!("{e:?}")).app;
    let item = app.windows.status_item.as_ref().expect("the status item");
    assert_eq!(item.icon("icon"), Some("star"));
    assert_eq!(item.keyword("login_item"), Some("true"));
    assert_eq!(item.children.len(), 3);
    assert!(app.windows.menu_bar.is_none());
    for (items, expected) in [
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { CommandItem(id: a, label: tr! { "en" => "A", "ja" => "A" }, checked: draft.on) => app.add(1) }"#,
            "runs without a window, so it has no drafts",
        ),
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { CommandItem(id: a, label: tr! { "en" => "A", "ja" => "A" }, pick: draft.file) => app.add(1) }"#,
            "takes no `pick:`",
        ),
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { CommandItem(id: a, label: tr! { "en" => "A", "ja" => "A" }, shortcut: "cmd+a") => app.add(1) }"#,
            "takes no `shortcut:`",
        ),
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { if window.compact { Divider } }"#,
            "cannot read `window.compact`",
        ),
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { Divider } StatusItem(icon: "star", label: tr! { "en" => "B", "ja" => "B" }) { Divider }"#,
            "has one `StatusItem`",
        ),
        (
            r#"StatusItem(label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "icon",
        ),
        (
            r#"StatusItem(icon: "star", template: true, label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "supply `source:`",
        ),
        (
            r#"StatusItem(icon: "star", panel: missing, label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "not declared in the WindowSet",
        ),
        (
            r#"Window(id: detail, title: tr! { "en" => "D", "ja" => "D" }, multi: true) { Spacer } StatusItem(icon: "star", panel: detail, label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "single-instance window",
        ),
        (
            r#"StatusItem(icon: "star", label: tr! { "en" => "A", "ja" => "A" }) { CommandMenu(role: file) { Divider } }"#,
            "a submenu takes `label:`",
        ),
    ] {
        let errors = match compile_ui(&with_menu_bar("Spacer", items)) {
            Ok(_) => panic!("expected `{items}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(errors.contains(expected), "`{items}`: {errors}");
    }
}

#[test]
fn a_status_item_shows_a_symbol_or_its_own_svg() {
    let compile_item = |item: &str| {
        let dir = write_project(
            PROTOCOL,
            &with_menu_bar("Spacer", item),
            "\n[resources]\npaths = [\"tray.svg\"]\n",
        );
        std::fs::write(
            dir.join("tray.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7"/></svg>"#,
        )
        .unwrap();
        let result = config::load(&dir.join("Bern.toml")).and_then(|c| compile(&c));
        let _ = std::fs::remove_dir_all(dir);
        result
    };
    let app = compile_item(
        r#"StatusItem(image: "tray.svg", label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
    )
    .unwrap_or_else(|e| panic!("{e:?}"))
    .app;
    let item = app.windows.status_item.as_ref().expect("the status item");
    assert_eq!(item.resource("image"), Some("tray.svg"));
    assert_eq!(item.icon("icon"), None);
    for (item, expected) in [
        (
            r#"StatusItem(icon: "star", image: "tray.svg", label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "write one of them",
        ),
        (
            r#"StatusItem(image: "tray.png", label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "expected a declared .svg resource",
        ),
        (
            r#"StatusItem(image: "other.svg", label: tr! { "en" => "A", "ja" => "A" }) { Divider }"#,
            "is not declared",
        ),
    ] {
        let errors = match compile_item(item) {
            Ok(_) => panic!("expected `{item}` to fail"),
            Err(errors) => errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        };
        assert!(errors.contains(expected), "`{item}`: {errors}");
    }
}

#[test]
fn shortcuts_follow_text_and_shortcut_inputs_keep_state() {
    let app = compile_ui(&wrap(
        r#"Column {
            Button(id: add, label: tr! { "en" => "Add", "ja" => "追加" }, shortcut: app.title) => app.add(1)
            Shortcut(key: draft.name) => app.add(1)
            ShortcutInput(id: key, label: tr! { "en" => "Key", "ja" => "キー" }, current: app.title) => app.add(1)
        }"#,
    ))
    .unwrap_or_else(|e| panic!("{e:?}"))
    .app;
    let json = serde_json::to_string(&app.component("page").unwrap().body).unwrap();
    assert!(json.matches("\"kind\":\"expr\"").count() >= 3, "{json}");
    for (body, expected) in [
        (
            r#"Button(id: add, label: tr! { "en" => "Add", "ja" => "追加" }, shortcut: app.count) => app.add(1)"#,
            "a shortcut",
        ),
        (
            r#"Shortcut(key: true) => app.add(1)"#,
            "a text it follows such as `app.keys.open`",
        ),
        (
            r#"ShortcutInput(id: key, label: tr! { "en" => "Key", "ja" => "キー" }, current: "cmd+k") => app.add(1)"#,
            "`current` is the shortcut the state holds",
        ),
        (
            r#"ShortcutInput(id: key, label: tr! { "en" => "Key", "ja" => "キー" }, current: app.title)"#,
            "B301",
        ),
    ] {
        let errors = errors(body);
        assert!(errors.contains(expected), "`{body}`: {errors}");
    }
}

const TABLE_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub struct Row {
        pub id: String,
        #[content]
        pub name: String,
        pub delay: i64,
    }

    #[state]
    pub struct State {
        pub rows: Vec<Row>,
        pub by_name: bool,
        pub down: bool,
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn open(&mut self, ids: Vec<String>) -> Result<(), CommandError>;
        fn remove(&mut self, ids: Vec<String>) -> Result<(), CommandError>;
        fn sort_name(&mut self) -> Result<(), CommandError>;
        fn rename(&mut self, title: String) -> Result<(), CommandError>;
    }
}
"#;

fn table_ui(body: &str) -> String {
    format!(
        r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub chosen: Vec<String>,
    pub name: String,
    pub file: MediaSource,
}}

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                page(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
    )
}

fn table_errors(body: &str) -> String {
    match compile_project(TABLE_PROTOCOL, &table_ui(body)) {
        Ok(_) => panic!("expected `{body}` to fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[test]
fn tables_take_columns_a_selection_and_a_row_menu() {
    let compiled = compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"Table(id: rows, label: tr! { "en" => "Rows", "ja" => "行" }, items: app.rows, key: id, selection: draft.chosen) |row| {
                TableColumn(title: tr! { "en" => "Name", "ja" => "名前" }, width: 160, sorted: app.by_name, descending: app.down) {
                    Text(content: row.name)
                } => app.sort_name()
                TableColumn(title: tr! { "en" => "Delay", "ja" => "遅延" }) {
                    Text(content: tr! { "en" => "{n} ms", "ja" => "{n} ms"; n: row.delay })
                }
                TableMenu {
                    MenuItem(id: remove, label: tr! { "en" => "Remove", "ja" => "削除" }, role: destructive) => app.remove(draft.chosen)
                    Divider
                    MenuItem(id: open, label: tr! { "en" => "Open", "ja" => "開く" }) => app.open(draft.chosen)
                }
            } => app.open(draft.chosen)"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut table = None;
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && element.kind == "Table"
            {
                table = Some(element.clone());
            }
        });
    }
    let table = table.expect("a table");
    assert_eq!(table.template.as_ref().map(|t| t.var.as_str()), Some("row"));
    assert!(matches!(
        table.prop("selection"),
        Some(ir::Prop::Field { .. })
    ));
    assert!(matches!(table.action, Some(ir::Action::Engine { .. })));
    let kinds: Vec<&str> = table
        .children
        .iter()
        .filter_map(|node| match node {
            ir::Node::Element(element) => Some(element.kind.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["TableColumn", "TableColumn", "TableMenu"]);
}

#[test]
fn table_headings_and_menus_belong_to_no_row() {
    let heading = table_errors(
        r#"Table(id: rows, label: tr! { "en" => "Rows", "ja" => "行" }, items: app.rows, key: id) |row| {
            TableColumn(title: row.name) { Text(content: row.name) }
        }"#,
    );
    assert!(heading.contains("cannot read `row`"), "{heading}");
    let menu = table_errors(
        r#"Table(id: rows, label: tr! { "en" => "Rows", "ja" => "行" }, items: app.rows, key: id) |row| {
            TableColumn(title: tr! { "en" => "Name", "ja" => "名前" }) { Text(content: row.name) }
            TableMenu {
                MenuItem(id: open, label: row.name) => app.open(draft.chosen)
            }
        }"#,
    );
    assert!(menu.contains("the row menu"), "{menu}");
    let selection = table_errors(
        r#"Table(id: rows, label: tr! { "en" => "Rows", "ja" => "行" }, items: app.rows, key: id, selection: draft.name) |row| {
            TableColumn(title: tr! { "en" => "Name", "ja" => "名前" }) { Text(content: row.name) }
        }"#,
    );
    assert!(selection.contains("Vec<String>"), "{selection}");
    let empty = table_errors(
        r#"Table(id: rows, label: tr! { "en" => "Rows", "ja" => "行" }, items: app.rows, key: id) |row| {
            TableMenu {
                MenuItem(id: open, label: tr! { "en" => "Open", "ja" => "開く" }) => app.open(draft.chosen)
            }
        }"#,
    );
    assert!(empty.contains("at least one `TableColumn`"), "{empty}");
}

#[test]
fn a_text_input_shows_state_and_each_edit_runs_the_action() {
    let compiled = compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"TextInput(id: title, label: tr! { "en" => "Title", "ja" => "題名" }, current: app.title) => app.rename(app.title)"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut input = None;
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && element.kind == "TextInput"
            {
                input = Some(element.clone());
            }
        });
    }
    let input = input.expect("a text input");
    assert!(input.expr("current").is_some());
    assert!(matches!(input.action, Some(ir::Action::Engine { .. })));
    let both = table_errors(
        r#"TextInput(id: title, label: tr! { "en" => "Title", "ja" => "題名" }, value: draft.name, current: app.title) => app.rename(app.title)"#,
    );
    assert!(both.contains("write one of them"), "{both}");
    let silent = table_errors(
        r#"TextInput(id: title, label: tr! { "en" => "Title", "ja" => "題名" }, current: app.title)"#,
    );
    assert!(silent.contains("needs an action"), "{silent}");
}

#[test]
fn a_watch_follows_plain_values_and_needs_an_action() {
    let compiled = compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"Column {
                Watch(value: draft.chosen) => app.open(draft.chosen)
                Watch(value: app.title) => app.rename(app.title)
            }"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let mut watches = Vec::new();
    for component in &compiled.app.components {
        component.body.walk(&mut |node| {
            if let ir::Node::Element(element) = node
                && element.kind == "Watch"
            {
                watches.push(element.clone());
            }
        });
    }
    assert_eq!(watches.len(), 2);
    assert!(watches.iter().all(|watch| watch.expr("value").is_some()
        && matches!(watch.action, Some(ir::Action::Engine { .. }))));
    let records = table_errors(r#"Watch(value: app.rows) => app.open(draft.chosen)"#);
    assert!(records.contains("`value` follows"), "{records}");
    let silent = table_errors(r#"Watch(value: draft.chosen)"#);
    assert!(!silent.is_empty());
}

#[test]
fn text_takes_the_accent_or_a_status_color() {
    compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"Column {
                Text(content: tr! { "en" => "Fast", "ja" => "速い" }, color: status.success)
                Text(content: tr! { "en" => "Mine", "ja" => "自分" }, color: accent)
            }"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let surface = table_errors(
        r#"Text(content: tr! { "en" => "Fast", "ja" => "速い" }, color: surface.panel)"#,
    );
    assert!(surface.contains("a text's `color` is one of"), "{surface}");
    let both = table_errors(
        r#"Text(content: tr! { "en" => "Fast", "ja" => "速い" }, color: status.error, emphasis: secondary)"#,
    );
    assert!(both.contains("write one of them"), "{both}");
}

#[test]
fn a_login_item_switch_shows_the_system_setting() {
    compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"Switch(id: at_login, label: tr! { "en" => "Open at Login", "ja" => "ログイン時に開く" }, login_item: true)"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let checked = table_errors(
        r#"Switch(id: at_login, label: tr! { "en" => "Open at Login", "ja" => "ログイン時に開く" }, login_item: true, checked: true)"#,
    );
    assert!(checked.contains("takes no `checked`"), "{checked}");
    let acting = table_errors(
        r#"Switch(id: at_login, label: tr! { "en" => "Open at Login", "ja" => "ログイン時に開く" }, login_item: true) => app.rename(app.title)"#,
    );
    assert!(acting.contains("takes no action"), "{acting}");
}

#[test]
fn paste_reads_the_clipboard_into_a_text_draft() {
    compile_project(
        TABLE_PROTOCOL,
        &table_ui(
            r#"Column {
                Button(id: paste, label: tr! { "en" => "Paste", "ja" => "貼り付け" }, paste: draft.name) => app.rename(draft.name)
                Menu(id: more, label: tr! { "en" => "More", "ja" => "その他" }) {
                    MenuItem(id: paste_item, label: tr! { "en" => "Paste", "ja" => "貼り付け" }, paste: draft.name) => app.rename(draft.name)
                }
            }"#,
        ),
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let not_text = table_errors(
        r#"Button(id: paste, label: tr! { "en" => "Paste", "ja" => "貼り付け" }, paste: draft.chosen) => app.open(draft.chosen)"#,
    );
    assert!(!not_text.is_empty());
    let both = table_errors(
        r#"Button(id: paste, label: tr! { "en" => "Paste", "ja" => "貼り付け" }, pick: draft.file, paste: draft.name) => app.rename(draft.name)"#,
    );
    assert!(both.contains("takes at most one of"), "{both}");
}

#[test]
fn ruby_metadata_accepts_literals_and_conditional_text_without_translations() {
    for value in [
        r#""""#,
        r#""[]""#,
        "draft.name",
        r#"if draft.on { draft.name } else { "" }"#,
    ] {
        let body = format!("Text(content: app.title, ruby: {value})");
        let compiled =
            compile_ui(&wrap(&body)).unwrap_or_else(|errors| panic!("{value}: {errors:?}"));
        let mut found = false;
        compiled.app.walk(&mut |node, _| {
            if let ir::Node::Element(element) = node
                && element.kind == "Text"
                && element.prop("ruby").is_some()
            {
                assert!(element.expr("ruby").is_some());
                found = true;
            }
        });
        assert!(found);
        assert!(
            !compiled
                .app
                .texts
                .iter()
                .any(|text| text.key.ends_with(".ruby"))
        );
    }
    assert!(errors("Text(content: app.title, ruby: 42)").contains("text"));
    assert!(errors(r#"Text(content: "Hello")"#).contains("B103"));
}

#[test]
fn navigation_reset_accepts_stable_keys_but_not_flags() {
    let view = |key: &str| {
        wrap(&format!(
            "Navigation(path: draft.path, reset: {key}) {{ Spacer Destination |route| {{ Spacer }} }}"
        ))
        .replace("pub mode: demo::Mode,", "pub mode: demo::Mode, pub path: Vec<demo::Mode>,")
    };
    for key in ["draft.mode", "draft.name", "app.count"] {
        let compiled = compile_ui(&view(key)).unwrap_or_else(|errors| panic!("{errors:?}"));
        let mut resets = 0;
        for component in &compiled.app.components {
            component.body.walk(&mut |node| {
                if let ir::Node::Element(element) = node
                    && element.kind == "Navigation"
                    && element.expr("reset").is_some()
                {
                    resets += 1;
                }
            });
        }
        assert_eq!(resets, 1);
    }
    let errors = compile_ui(&view("draft.on"))
        .err()
        .expect("a boolean is not a root identity");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("`reset` identifies")),
        "{errors:?}"
    );
}

#[test]
fn gesture_actions_are_metadata_and_stand_directly_in_their_owner() {
    compile_ui(&wrap(
        r#"Column {
        ScreenBrightness(value: draft.size, available: draft.on)
        if window.touch {
            Swipe(id: level, label: app.title, value: draft.size, min: 0, max: 1,
                  continuous: true, active: draft.on) {
                Button(id: surface, label: app.title) {
                    DoubleTap => app.add(2)
                } => app.add(1)
                OnCommit => app.add(3)
            } => app.add(4)
        }
    }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    for (body, expected) in [
        (
            r#"Button(id: b, label: app.title) { DoubleTap => app.add(1) DoubleTap => app.add(2) } => app.add(3)"#,
            "at most one `DoubleTap`",
        ),
        (
            r#"Button(id: b, label: app.title) { if draft.on { DoubleTap => app.add(1) } } => app.add(2)"#,
            "direct child",
        ),
        (r#"DoubleTap => app.add(1)"#, "Button"),
        (
            r#"Button(id: b, label: app.title) { DoubleTap } => app.add(1)"#,
            "B301",
        ),
        (
            r#"Swipe(id: s, label: app.title, value: draft.size, min: 0, max: 1) { OnCommit => app.add(1) }"#,
            "exactly one child",
        ),
        (
            r#"Swipe(id: s, label: app.title, value: draft.size, min: 0, max: 1) { Spacer OnCommit => app.add(1) OnCommit => app.add(2) }"#,
            "at most one `OnCommit`",
        ),
        (
            r#"ScreenBrightness(value: draft.on, available: draft.on)"#,
            "f64",
        ),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }
}

#[test]
fn pointer_events_attach_to_visual_elements() {
    let compiled = compile_ui(&wrap(
        r#"Column {
        Stack {
            Text(content: app.title)
            DoubleTap => app.add(1)
            ContextMenu { MenuItem(id: copy, label: app.title) => app.add(2) }
            WheelUp => app.add(3)
            WheelDown => app.add(4)
            Hover(delay: 0.2) => app.add(10)
        }
        Text(content: app.title) { WheelUp => app.add(5) }
        Slider(id: level, label: app.title, value: draft.size, hover: draft.hover, min: 0, max: 1) {
            WheelUp => app.add(6)
            WheelDown => app.add(7)
        }
        Button(id: b, label: app.title) { WheelUp => app.add(8) } => app.add(9)
    }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut owners = Vec::new();
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.has_pointer_events()
        {
            let events: Vec<&str> = ir::spec::POINTER_EVENTS
                .iter()
                .copied()
                .filter(|kind| element.pointer_event(kind).is_some())
                .collect();
            assert!(!element.content().any(
                |node| matches!(node, ir::Node::Element(e) if events.contains(&e.kind.as_str()))
            ));
            owners.push((element.kind.clone(), events));
        }
    });
    assert_eq!(
        owners,
        vec![
            (
                "Stack".to_string(),
                vec!["DoubleTap", "ContextMenu", "WheelUp", "WheelDown", "Hover"]
            ),
            ("Text".to_string(), vec!["WheelUp"]),
            ("Slider".to_string(), vec!["WheelUp", "WheelDown"]),
            ("Button".to_string(), vec!["WheelUp"]),
        ]
    );
    let mut hover = None;
    page.body.walk(&mut |node| {
        if let ir::Node::Element(slider) = node
            && slider.kind == "Slider"
        {
            hover = slider.props.get("hover").cloned();
        }
    });
    assert!(
        matches!(&hover, Some(ir::Prop::Field { field }) if field.ty == bern_protocol::Type::optional(bern_protocol::Type::Float)),
        "{hover:?}"
    );
    let errors = |body: &str| match compile_ui(&wrap(body)) {
        Ok(_) => panic!("expected `{body}` to fail"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };
    for (body, expected) in [
        (
            r#"TextInput(id: t, label: app.title, value: draft.name) { DoubleTap => app.add(1) }"#,
            "`TextInput` does not take children",
        ),
        (
            r#"Text(content: app.title) { Spacer }"#,
            "does not take children other than DoubleTap, ContextMenu, WheelUp, WheelDown, Hover",
        ),
        (
            r#"Stack { Spacer Hover(delay: -0.1) => app.add(1) }"#,
            "finite number >= 0",
        ),
        (
            r#"Stack { Spacer WheelUp => app.add(1) WheelUp => app.add(2) }"#,
            "at most one `WheelUp`",
        ),
        (
            r#"Stack { Spacer ContextMenu { Divider } ContextMenu { Divider } }"#,
            "at most one `ContextMenu`",
        ),
        (
            r#"Stack { Spacer if draft.on { WheelDown => app.add(1) } }"#,
            "direct child",
        ),
        (r#"Stack { Spacer WheelDown }"#, "B301"),
        (
            r#"Button(id: b, label: app.title) { Stack { Spacer DoubleTap => app.add(1) } } => app.add(2)"#,
            "cannot hold `DoubleTap`",
        ),
        (
            r#"Slider(id: s, label: app.title, value: draft.size, hover: draft.size, min: 0, max: 1)"#,
            "an `Option<f64>` field",
        ),
        (r#"Stack { Spacer Hover }"#, "B301"),
        (
            r#"Stack { Spacer Hover(delay: 0.4, hovered: draft.on) }"#,
            "`delay` on `Hover` requires an action",
        ),
        (
            r#"Stack { Spacer Hover(hovered: draft.size) }"#,
            "a `bool` field",
        ),
        (
            r#"Button(id: b, label: app.title, window_drag: draft.size) => app.add(1)"#,
            "bool",
        ),
        (
            r#"Button(id: b, label: app.title, repeat: draft.size) => app.add(1)"#,
            "bool",
        ),
        (
            r#"Button(id: b, label: app.title, repeat_delay: 0.3) => app.add(1)"#,
            "`repeat_delay` on `Button` requires `repeat`",
        ),
        (
            r#"IconButton(id: b, icon: "arrow.uturn.backward", label: app.title, repeat_interval: 0.1) => app.add(1)"#,
            "`repeat_interval` on `IconButton` requires `repeat`",
        ),
        (
            r#"Button(id: b, label: app.title, repeat: true, repeat_delay: 0) => app.add(1)"#,
            "`repeat_delay` on `Button` must be greater than 0",
        ),
        (
            r#"Button(id: b, label: app.title, repeat: true, repeat_interval: -0.1) => app.add(1)"#,
            "`repeat_interval` on `Button` must be greater than 0",
        ),
        (
            r#"Button(id: b, label: app.title, repeat: true, window_drag: true) => app.add(1)"#,
            "`repeat` on `Button` cannot be combined with `window_drag`",
        ),
        (
            r#"Button(id: b, label: app.title, repeat: true) { DoubleTap => app.add(2) Text(content: app.title) } => app.add(1)"#,
            "`repeat` on `Button` cannot be combined with `DoubleTap`",
        ),
    ] {
        let message = errors(body);
        assert!(message.contains(expected), "{body}: {message}");
    }

    // `Hover(hovered:)` alone, combined with `delay: => action`, and `Button(window_drag:)`.
    let compiled = compile_ui(&wrap(
        r#"Column {
        Row {
            Hover(hovered: draft.on)
            Text(content: app.title)
        }
        Column {
            Hover(hovered: draft.on, delay: 0.4) => app.add(1)
            Text(content: app.title)
        }
        Stack {
            Hover(hovered: draft.on)
            Button(id: surface, label: app.title, window_drag: !draft.on) {
                DoubleTap => app.add(2)
                Hover(hovered: draft.on)
                Text(content: app.title)
            } => app.add(3)
        }
        Row {
            Button(id: rep_btn, label: app.title, repeat: window.touch, repeat_delay: 0.4, repeat_interval: 0.08) => app.add(4)
            IconButton(id: rep_icon, icon: "arrow.uturn.backward", label: app.title, repeat: window.touch) => app.add(5)
        }
    }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let page = compiled.app.component("page").unwrap();
    let mut hover_fields = 0usize;
    let mut hover_actions = 0usize;
    let mut window_drag_buttons = 0usize;
    let mut repeat_controls = 0usize;
    page.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node {
            if element.kind == "Hover" {
                if element.field("hovered").is_some() {
                    hover_fields += 1;
                }
                if element.action.is_some() {
                    hover_actions += 1;
                }
            }
            if element.kind == "Button" && element.expr("window_drag").is_some() {
                window_drag_buttons += 1;
            }
            if matches!(element.kind.as_str(), "Button" | "IconButton")
                && element.expr("repeat").is_some()
            {
                repeat_controls += 1;
            }
        }
    });
    assert_eq!(hover_fields, 4);
    assert_eq!(hover_actions, 1);
    assert_eq!(window_drag_buttons, 1);
    assert_eq!(repeat_controls, 2);
}

#[test]
fn declarations_read_player_state() {
    let compiled = compile_project(
        MEDIA_PROTOCOL,
        &media_project(
            "",
            "",
            r#"Column {
                Video(id: preview, player: players.preview)
                Progress(value: players.preview.progress)
                if players.preview.playing {
                    Text(content: players.preview.position_ms)
                }
            }"#,
        ),
    )
    .unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let page = compiled.app.component("page").unwrap();
    let mut read = Vec::new();
    let mut visit = |expr: &ir::Expr| {
        expr.walk(&mut |part| {
            if let ir::ExprKind::Binding {
                binding: ir::Binding::Player { player, field },
            } = &part.kind
            {
                read.push((player.clone(), field.clone(), part.ty.clone()));
            }
        });
    };
    page.body.walk(&mut |node| match node {
        ir::Node::Element(element) => {
            for prop in element.props.values() {
                match prop {
                    ir::Prop::Expr { expr } => visit(expr),
                    ir::Prop::Text { text } => text.exprs().into_iter().for_each(&mut visit),
                    _ => {}
                }
            }
        }
        ir::Node::If(node) => {
            for (condition, _) in &node.branches {
                visit(condition);
            }
        }
        _ => {}
    });
    use bern_protocol::Type;
    assert_eq!(
        read,
        vec![
            ("preview".into(), "progress".into(), Type::Float),
            ("preview".into(), "playing".into(), Type::Bool),
            ("preview".into(), "position_ms".into(), Type::Int),
        ]
    );
}

#[test]
fn utility_overlay_windows_and_color_picker_compile_and_validate() {
    let valid = compile_ui(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;

        #[bern::session]
        pub struct StyleDraft {
            pub color: f64,
        }

        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        page(app: app)
                    }
                    Window(id: tool, title: tr! { "en" => "Tool", "ja" => "Tool" }, initial: closed, role: utility, overlay: "lyrics", width: 320, height: 400) {
                        tool_panel(app: app)
                    }
                }
            }
        }

        #[component]
        pub fn page(app: demo::Client) -> impl View {
            ui! { Text(content: app.title) }
        }

        #[component]
        pub fn tool_panel(app: demo::Client, #[session] draft: StyleDraft) -> impl View {
            ui! {
                Column {
                    ColorPicker(id: swatch, label: tr! { "en" => "Color", "ja" => "Color" }, value: draft.color)
                }
            }
        }"#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));
    let tool = valid.app.window("tool").expect("utility window");
    assert_eq!(tool.role, ir::WindowRole::Utility);
    assert_eq!(tool.overlay.as_deref(), Some("lyrics"));

    let errors = |ui: &str| match compile_ui(ui) {
        Ok(_) => panic!("expected error"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };

    let message = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;

        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        page(app: app)
                    }
                    Window(id: tool, title: tr! { "en" => "Tool", "ja" => "Tool" }, initial: closed, overlay: "lyrics") {
                        page(app: app)
                    }
                }
            }
        }

        #[component]
        pub fn page(app: demo::Client) -> impl View {
            ui! { Text(content: app.title) }
        }"#,
    );
    assert!(message.contains("requires `role: utility`"), "{message}");

    let message = errors(&wrap(
        r#"ColorPicker(id: bad, label: app.title, current: app.count)"#,
    ));
    assert!(message.contains("needs an action"), "{message}");
}

#[test]
fn m2_controls_and_dynamic_picker_validation() {
    let valid = compile_ui(&wrap(
        r#"
        Column {
            Tooltip(content: tr! { "en" => "Tip", "ja" => "Tip" }) {
                Button(id: btn, label: tr! { "en" => "Go", "ja" => "Go" }) => app.add(1)
            }
            Tooltip(
                content: tr! { "en" => "Progressive", "ja" => "Progressive" },
                keys: "cmd+k",
                detail: tr! { "en" => "Detailed description", "ja" => "詳細な説明" },
                detail_delay: 350,
            ) {
                Button(id: btn_detail, label: tr! { "en" => "Inspect", "ja" => "Inspect" }) => app.add(1)
            }
            Banner(
                id: notice,
                severity: warning,
                title: tr! { "en" => "Notice", "ja" => "Notice" },
                content: tr! { "en" => "Body", "ja" => "Body" }
            ) {
                Button(id: act, label: tr! { "en" => "Fix", "ja" => "Fix" }) => app.add(1)
            } => draft.on.set(false)
            Disclosure(id: disc_draft, label: tr! { "en" => "More", "ja" => "More" }, expanded: draft.on) {
                Text(content: app.title)
            }
            Disclosure(id: disc_local, label: tr! { "en" => "Local", "ja" => "Local" }) {
                Text(content: app.title)
            }
            Disclosure(id: disc_ctrl, label: tr! { "en" => "Ctrl", "ja" => "Ctrl" }, open: app.count > 0) {
                Text(content: app.title)
            } => app.add(1)
            NumberInput(id: num_draft, label: tr! { "en" => "Size", "ja" => "Size" }, value: draft.size, min: 0, max: 100, step: 0.5, precision: 1)
            NumberInput(id: num_ctrl, label: tr! { "en" => "Count", "ja" => "Count" }, current: app.count, min: 0, max: 10, step: 1) => app.add(app.count)
            Picker(
                id: combo,
                label: tr! { "en" => "Mode", "ja" => "Mode" },
                value: draft.mode,
                style: combobox,
                prompt: tr! { "en" => "Filter", "ja" => "Filter" }
            )
            Alert(
                title: tr! { "en" => "Delete?", "ja" => "Delete?" },
                message: tr! { "en" => "Cannot undo", "ja" => "Cannot undo" }
            ) {
                AlertAction(id: cancel, label: tr! { "en" => "Cancel", "ja" => "Cancel" }, role: cancel) => draft.on.set(false)
                AlertAction(id: confirm, label: tr! { "en" => "Delete", "ja" => "Delete" }, role: destructive) => app.add(1)
            } => draft.on.set(false)
        }
        "#,
    ));
    assert!(valid.is_ok(), "{:?}", valid.err());

    let errors = |body: &str| match compile_ui(&wrap(body)) {
        Ok(_) => panic!("expected compile error for:\n{body}"),
        Err(errs) => errs
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };

    let msg = errors(r#"Tooltip(content: tr! { "en" => "Tip", "ja" => "Tip" }) { }"#);
    assert!(msg.contains("one child"), "{msg}");

    let msg = errors(
        r#"Tooltip(content: tr! { "en" => "Tip", "ja" => "Tip" }, detail: tr! { "en" => "Only en" }) { Button(id: b, label: tr! { "en" => "Go", "ja" => "Go" }) => app.add(1) }"#,
    );
    assert!(msg.contains("ja"), "{msg}");

    let msg = errors(
        r#"Tooltip(content: tr! { "en" => "Tip", "ja" => "Tip" }, detail: tr! { "en" => "Detail", "ja" => "詳細" }, detail_delay: -10) { Button(id: b, label: tr! { "en" => "Go", "ja" => "Go" }) => app.add(1) }"#,
    );
    assert!(msg.contains("detail_delay"), "{msg}");

    let msg = errors(
        r#"Disclosure(id: d, label: tr! { "en" => "D", "ja" => "D" }, open: app.count > 0) { Text(content: app.title) }"#,
    );
    assert!(msg.contains("needs an action"), "{msg}");

    let msg = errors(
        r#"Disclosure(id: d, label: tr! { "en" => "D", "ja" => "D" }, expanded: draft.on, open: app.count > 0) { Text(content: app.title) } => app.add(1)"#,
    );
    assert!(msg.contains("not both"), "{msg}");

    let msg = errors(
        r#"NumberInput(id: n, label: tr! { "en" => "N", "ja" => "N" }, current: app.count)"#,
    );
    assert!(msg.contains("needs an action"), "{msg}");

    let msg =
        errors(r#"Alert(title: tr! { "en" => "A", "ja" => "A" }) { Text(content: app.title) }"#);
    assert!(msg.contains("AlertAction"), "{msg}");
}

#[test]
fn m3_controls_and_file_dialogs_validation() {
    let m3_ui = |body: &str| {
        format!(
            r#"
            use bern::prelude::*;
            use demo_protocol::demo;

            #[bern::session]
            pub struct Draft {{
                pub day: CalendarDate,
                pub min_day: CalendarDate,
                pub mins: f64,
                pub files: Vec<MediaSource>,
                pub dest: String,
                pub dest_media: Option<MediaSource>,
                pub single: MediaSource,
                pub note: String,
            }}

            #[component]
            pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
                ui! {{
                    WindowSet(handle: AppWindows, primary: main) {{
                        Window(id: main, title: tr! {{ "en" => "Main", "ja" => "Main" }}, initial: open) {{
                            page(app: app)
                        }}
                    }}
                }}
            }}

            #[component]
            pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {{
                ui! {{ {body} }}
            }}
            "#
        )
    };
    let valid = compile_ui(&m3_ui(
        r#"
        Column {
            Text(content: tr! { "en" => "Copy me", "ja" => "Copy me" }, selectable: true)
            DatePicker(id: d_draft, label: tr! { "en" => "Date", "ja" => "Date" }, value: draft.day, min: draft.min_day)
            DatePicker(id: d_ctrl, label: tr! { "en" => "Ctrl", "ja" => "Ctrl" }, current: draft.min_day) => app.add(1)
            TimePicker(id: t_draft, label: tr! { "en" => "Time", "ja" => "Time" }, value: draft.mins, min: 480, max: 1080, step: 15)
            TimePicker(id: t_ctrl, label: tr! { "en" => "Ctrl Time", "ja" => "Ctrl Time" }, current: app.count, step: 5) => app.add(1)
            Button(id: open_many, label: tr! { "en" => "Pick Many", "ja" => "Pick Many" }, pick: draft.files, files: "picture") => app.add(1)
            Button(id: save_str, label: tr! { "en" => "Save", "ja" => "Save" }, save: draft.dest, suggested_name: tr! { "en" => "out.txt", "ja" => "out.txt" }) => app.add(1)
            Button(id: save_opt, label: tr! { "en" => "Save Media", "ja" => "Save Media" }, save: draft.dest_media, files: ".txt") => app.add(1)
            EmptyState(title: tr! { "en" => "Nothing here", "ja" => "Nothing here" }, message: tr! { "en" => "Add one", "ja" => "Add one" }, icon: "tray") {
                Button(id: add_first, label: tr! { "en" => "Add", "ja" => "Add" }) => app.add(1)
            }
            Badge(content: tr! { "en" => "New", "ja" => "New" }, tone: accent, icon: "star")
            Avatar(label: tr! { "en" => "Ada", "ja" => "Ada" }, size: 40, shape: rounded)
            Avatar(source: draft.single, label: tr! { "en" => "Photo", "ja" => "Photo" })
        }
        "#,
    ));
    assert!(valid.is_ok(), "{:?}", valid.err());

    let errs = |body: &str| match compile_ui(&m3_ui(body)) {
        Ok(_) => panic!("expected compile error for:\n{body}"),
        Err(errs) => errs
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };

    let msg = errs(
        r#"Button(id: b, label: tr! { "en" => "B", "ja" => "B" }, pick: draft.single, save: draft.dest) => app.add(1)"#,
    );
    assert!(msg.contains("save:"), "{msg}");

    let msg = errs(
        r#"Button(id: b, label: tr! { "en" => "B", "ja" => "B" }, suggested_name: tr! { "en" => "a.txt", "ja" => "a.txt" }) => app.add(1)"#,
    );
    assert!(msg.contains("suggested_name:"), "{msg}");

    let msg = errs(
        r#"DatePicker(id: d, label: tr! { "en" => "D", "ja" => "D" }, current: draft.min_day)"#,
    );
    assert!(msg.contains("needs an action"), "{msg}");

    let msg = errs(
        r#"TimePicker(id: t, label: tr! { "en" => "T", "ja" => "T" }, value: draft.mins, min: 1500)"#,
    );
    assert!(msg.contains("1439"), "{msg}");

    let msg = errs(r#"Avatar(label: tr! { "en" => "A", "ja" => "A" }, size: 0)"#);
    assert!(msg.contains("above zero"), "{msg}");
}

#[test]
fn m4_controls_validation() {
    let m4_protocol = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    #[value]
    pub struct TreeRow {
        pub id: i64,
        pub parent_id: Option<i64>,
        pub bad_parent: Option<String>,
        #[content]
        pub label: String,
    }

    #[state]
    pub struct State {
        pub rows: Vec<TreeRow>,
        pub busy: bool,
    }

    #[commands]
    pub trait Commands {
        fn move_item(&mut self, from: i64, to: i64) -> Result<(), CommandError>;
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let m4_ui = |body: &str| {
        format!(
            r#"
            use bern::prelude::*;
            use demo_protocol::demo;

            #[bern::session]
            pub struct Draft {{
                pub selected: i64,
                pub wrong_selected: String,
                pub expanded: Vec<i64>,
                pub wrong_expanded: Vec<String>,
                pub ratio: f64,
                pub from: i64,
                pub to: i64,
                pub open: bool,
            }}

            #[component]
            pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
                ui! {{
                    WindowSet(handle: AppWindows, primary: main) {{
                        Window(id: main, title: tr! {{ "en" => "Main", "ja" => "Main" }}, initial: open) {{
                            page(app: app)
                        }}
                    }}
                }}
            }}

            #[component]
            pub fn page(app: demo::Client, #[session] draft: Draft) -> impl View {{
                ui! {{ {body} }}
            }}
            "#
        )
    };

    let valid = compile_project(
        m4_protocol,
        &m4_ui(
            r#"
            Refreshable(id: feed, refreshing: app.busy) {
                Column {
                    TreeView(
                        id: tree,
                        label: tr! { "en" => "Tree", "ja" => "Tree" },
                        items: app.rows,
                        key: id,
                        parent: parent_id,
                        selection: draft.selected,
                        expanded: draft.expanded
                    ) |row| {
                        Text(content: row.label)
                    } => app.refresh()
                    SplitPane(id: panes, axis: horizontal, ratio: draft.ratio, min_first: 100, min_second: 100) {
                        Text(content: tr! { "en" => "A", "ja" => "A" })
                        Text(content: tr! { "en" => "B", "ja" => "B" })
                    }
                    Reorderable(
                        id: list,
                        label: tr! { "en" => "List", "ja" => "List" },
                        items: app.rows,
                        key: id,
                        move_from: draft.from,
                        move_to: draft.to
                    ) |row| {
                        Text(content: row.label)
                    } => app.move_item(draft.from, draft.to)
                    Reorderable(
                        id: compact_list,
                        label: tr! { "en" => "Compact", "ja" => "Compact" },
                        items: app.rows,
                        key: id,
                        move_from: draft.from,
                        move_to: draft.to,
                        move_buttons: false
                    ) |row| {
                        Text(content: row.label)
                    } => app.move_item(draft.from, draft.to)
                    if draft.open {
                        BottomSheet(detents: medium, drag_indicator: true) {
                            Text(content: tr! { "en" => "Sheet", "ja" => "Sheet" })
                        } => draft.open.set(false)
                    }
                }
            } => app.refresh()
            "#,
        ),
    );
    assert!(valid.is_ok(), "{:?}", valid.err());

    let errs = |body: &str| match compile_project(m4_protocol, &m4_ui(body)) {
        Ok(_) => panic!("expected compile error for:\n{body}"),
        Err(errs) => errs
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };

    let msg =
        errs(r#"SplitPane { Text(content: tr! { "en" => "Only one", "ja" => "Only one" }) }"#);
    assert!(msg.contains("two children"), "{msg}");

    let msg = errs(
        r#"SplitPane(min_first: 0) { Text(content: tr! { "en" => "A", "ja" => "A" }) Text(content: tr! { "en" => "B", "ja" => "B" }) }"#,
    );
    assert!(msg.contains("above zero"), "{msg}");

    let msg = errs(
        r#"TreeView(id: t, label: tr! { "en" => "T", "ja" => "T" }, items: app.rows, key: id, parent: bad_parent) |row| { Text(content: row.label) }"#,
    );
    assert!(msg.contains("parent"), "{msg}");

    let msg = errs(
        r#"TreeView(id: t, label: tr! { "en" => "T", "ja" => "T" }, items: app.rows, key: id, parent: parent_id, selection: draft.wrong_selected) |row| { Text(content: row.label) }"#,
    );
    assert!(msg.contains("selection"), "{msg}");

    let msg = errs(
        r#"TreeView(id: t, label: tr! { "en" => "T", "ja" => "T" }, items: app.rows, key: id, parent: parent_id, expanded: draft.wrong_expanded) |row| { Text(content: row.label) }"#,
    );
    assert!(msg.contains("expanded"), "{msg}");

    let msg = errs(
        r#"Reorderable(id: r, label: tr! { "en" => "R", "ja" => "R" }, items: app.rows, key: id, move_from: draft.from, move_to: draft.to) |row| { Text(content: row.label) }"#,
    );
    assert!(msg.contains("action"), "{msg}");

    let msg = errs(r#"Refreshable(id: f) { Text(content: tr! { "en" => "A", "ja" => "A" }) }"#);
    assert!(msg.contains("action"), "{msg}");

    let msg = errs(
        r#"Refreshable(id: f) { Text(content: tr! { "en" => "A", "ja" => "A" }) Text(content: tr! { "en" => "B", "ja" => "B" }) } => app.refresh()"#,
    );
    assert!(msg.contains("one child"), "{msg}");
}

#[test]
fn menu_item_checked_popover_shape_opacity_saturation_color_and_sidebar_collapsed() {
    let valid = wrap(
        r#"SplitView {
            Sidebar(selection: draft.mode, collapsed: draft.on) {
                SidebarItem(value: Mode::Fast, label: tr! { "en" => "Fast", "ja" => "速い" })
                SidebarItem(value: Mode::Slow, label: tr! { "en" => "Slow", "ja" => "遅い" })
            }
            Detail {
                Column(opacity: 0.5, tint: status.warning) {
                    Menu(id: sort, label: tr! { "en" => "Sort", "ja" => "並び替え" }) {
                        MenuItem(id: a, label: tr! { "en" => "A", "ja" => "A" }, checked: draft.on) => app.add(1)
                    }
                    PopoverButton(id: filters, label: tr! { "en" => "Filters", "ja" => "絞り込み" }, icon: "slider.horizontal.3", shape: capsule, height: 32) {
                        Text(content: tr! { "en" => "Inside", "ja" => "中" })
                    }
                    Label(title: tr! { "en" => "Done", "ja" => "完了" }, icon: "checkmark.circle.fill", color: status.success)
                    IconButton(id: fav, icon: "heart.fill", label: tr! { "en" => "Favorite", "ja" => "お気に入り" }, color: status.error) => app.add(1)
                    Image(source: draft.file, width: 120, height: 80, saturation: 0, opacity: draft.size, animate: smooth)
                    Marquee(duration: 5, opacity: 0.7) {
                        Text(content: tr! { "en" => "Ticker", "ja" => "ティッカー" })
                    }
                }
            }
        }"#,
    );
    let compiled = compile_ui(&valid).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(compiled.app.component("page").is_some());

    let errs = |body: &str| {
        compile_ui(&wrap(body))
            .err()
            .expect("expected compile error")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(errs(r#"Column(opacity: 1.5) { Spacer }"#).contains("from 0 to 1"));
    assert!(errs(r#"Column(opacity: -0.1) { Spacer }"#).contains("from 0 to 1"));
    assert!(
        errs(r#"Image(source: draft.file, width: 120, saturation: 1.2)"#).contains("from 0 to 1")
    );
    assert!(
        errs(r#"Image(source: draft.file, width: 120, saturation: -0.5)"#).contains("from 0 to 1")
    );
    assert!(
        errs(
            r#"Menu(id: m, label: tr! { "en" => "M", "ja" => "M" }) { MenuItem(id: a, label: tr! { "en" => "A", "ja" => "A" }, checked: app.count) => app.add(1) }"#
        )
        .contains("bool")
    );
    assert!(
        errs(
            r#"SplitView { Sidebar(selection: draft.mode, collapsed: draft.name) { SidebarItem(value: Mode::Fast, label: tr! { "en" => "Fast", "ja" => "速い" }) } Detail { Spacer } }"#
        )
        .contains("bool")
    );
    assert!(
        errs(r#"Label(title: tr! { "en" => "X", "ja" => "X" }, icon: "star", color: not_a_role)"#)
            .contains("color")
    );
}

#[test]
fn sidebar_persist_width_flag_checks_and_lowers() {
    let valid = wrap(
        r#"SplitView {
            Sidebar(id: nav, selection: draft.mode, persist_width: true) {
                SidebarItem(value: Mode::Fast, label: tr! { "en" => "Fast", "ja" => "速い" })
            }
            Detail { Spacer }
        }"#,
    );
    let compiled = compile_ui(&valid).unwrap_or_else(|e| panic!("{e:?}"));
    let page = compiled.app.component("page").expect("page component");
    let ir::Node::Element(split) = &page.body else {
        panic!("expected SplitView root");
    };
    let sidebar = split
        .children
        .iter()
        .find_map(|n| match n {
            ir::Node::Element(el) if el.kind == "Sidebar" => Some(el),
            _ => None,
        })
        .expect("Sidebar child");
    assert_eq!(sidebar.keyword("persist_width"), Some("true"));

    let with_width = wrap(
        r#"SplitView {
            Sidebar(selection: draft.mode, width: 240, persist_width: true) {
                SidebarItem(value: Mode::Fast, label: tr! { "en" => "Fast", "ja" => "速い" })
            }
            Detail { Spacer }
        }"#,
    );
    compile_ui(&with_width).unwrap_or_else(|e| panic!("{e:?}"));

    let bad = compile_ui(&wrap(
        r#"SplitView {
            Sidebar(selection: draft.mode, persist_width: draft.on) {
                SidebarItem(value: Mode::Fast, label: tr! { "en" => "Fast", "ja" => "速い" })
            }
            Detail { Spacer }
        }"#,
    ))
    .err()
    .expect("expected non-literal persist_width to fail");
    let msg = bad
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(msg.contains("true") && msg.contains("false"), "{msg}");
}

#[test]
fn window_low_ram_compiles_and_folds_correctly() {
    let compiled = compile_ui(&wrap(
        r#"Column {
            if window.low_ram {
                Text(content: tr! { "en" => "Low RAM", "ja" => "低メモリ" })
            } else {
                Spacer
            }
        }"#,
    ))
    .unwrap_or_else(|e| panic!("{e:?}"));
    let page = |app: &bern_ir::Application| {
        serde_json::to_string(&app.component("page").unwrap().body).unwrap()
    };
    let android = page(&compiled.app.on_platform("android"));
    assert!(android.contains("low_ram"), "android: {android}");
    assert!(android.contains("\"Text\""), "android: {android}");
    let watch = page(&compiled.app.on_watch());
    assert!(watch.contains("low_ram"), "watch: {watch}");
    assert!(watch.contains("\"Text\""), "watch: {watch}");
    let tv = page(&compiled.app.on_television());
    assert!(!tv.contains("low_ram"), "tv: {tv}");
    assert!(!tv.contains("\"Text\""), "tv: {tv}");
    assert!(tv.contains("\"Spacer\""), "tv: {tv}");
}

#[test]
fn session_add_action_checks_integer_field_and_delta() {
    let source = |body: &str| {
        format!(
            r#"
use bern::prelude::*;

#[bern::session]
pub struct Pager {{
    pub page: i64,
    pub on: bool,
    pub label: String,
    pub size: f64,
}}

#[component]
pub fn app(app: demo::Client) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                shelf(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn shelf(app: demo::Client, #[session] pager: Pager) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
        )
    };

    let compiled = compile_ui(&source(
        r#"Column {
            Button(id: next, label: tr! { "en" => "Next", "ja" => "次へ" }) => pager.page.add(1)
            Button(id: prev, label: tr! { "en" => "Prev", "ja" => "前へ" }) => pager.page.add(-1)
            Button(id: jump, label: tr! { "en" => "Jump", "ja" => "移動" }) => pager.page.add(app.count)
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let shelf = compiled.app.component("shelf").unwrap();
    let mut deltas = Vec::new();
    shelf.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && let Some(ir::Action::Session {
                field,
                op: ir::SessionOp::Add { delta },
            }) = &element.action
        {
            assert_eq!(field.session, "Pager");
            assert_eq!(field.ty, Type::Int);
            assert_eq!(delta.ty, Type::Int);
            deltas.push(delta.kind.clone());
        }
    });
    assert_eq!(deltas.len(), 3);
    assert_eq!(
        deltas[0],
        ir::ExprKind::Literal {
            value: Value::Int(1),
        }
    );
    assert_eq!(
        deltas[1],
        ir::ExprKind::Literal {
            value: Value::Int(-1),
        }
    );
    assert!(matches!(
        &deltas[2],
        ir::ExprKind::Binding {
            binding: ir::Binding::Engine { .. }
        }
    ));

    let errs = |body: &str| {
        compile_ui(&source(body))
            .err()
            .expect("expected compile error")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let non_int_field =
        errs(r#"Button(id: bad, label: tr! { "en" => "Bad", "ja" => "不可" }) => pager.on.add(1)"#);
    assert!(
        non_int_field.contains("`add(delta)` adds to an `i64`"),
        "{non_int_field}"
    );

    let float_field = errs(
        r#"Button(id: bad, label: tr! { "en" => "Bad", "ja" => "不可" }) => pager.size.add(1)"#,
    );
    assert!(
        float_field.contains("`add(delta)` adds to an `i64`"),
        "{float_field}"
    );

    let non_int_delta = errs(
        r#"Button(id: bad, label: tr! { "en" => "Bad", "ja" => "不可" }) => pager.page.add("1")"#,
    );
    assert!(non_int_delta.contains("int"), "{non_int_delta}");

    let missing_arg = errs(
        r#"Button(id: bad, label: tr! { "en" => "Bad", "ja" => "不可" }) => pager.page.add()"#,
    );
    assert!(missing_arg.contains("add(delta)"), "{missing_arg}");
}

#[test]
fn scroll_view_page_wheel_and_drag_scroll_properties() {
    let source = |body: &str| {
        format!(
            r#"
use bern::prelude::*;

#[bern::session]
pub struct Shelf {{
    pub page: i64,
    pub drag: bool,
    pub name: String,
}}

#[component]
pub fn app(app: demo::Client) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                shelf(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn shelf(app: demo::Client, #[session] shelf: Shelf) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
        )
    };

    let compiled = compile_ui(&source(
        r#"Column {
            ScrollView(axis: horizontal, page: shelf.page, wheel: cross, drag_scroll: true) {
                Row(gap: 12) {
                    Text(content: app.title)
                }
            }
            ScrollView(axis: horizontal, wheel: axis, drag_scroll: shelf.drag) {
                Row(gap: 12) {
                    Text(content: app.title)
                }
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let shelf = compiled.app.component("shelf").unwrap();
    let mut scrolls = Vec::new();
    shelf.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.kind == "ScrollView"
        {
            scrolls.push((
                element
                    .field("page")
                    .map(|field| (field.session.clone(), field.ty.clone())),
                element.keyword("wheel").map(str::to_string),
                element.prop("drag_scroll").cloned(),
            ));
        }
    });
    assert_eq!(scrolls.len(), 2);
    assert_eq!(scrolls[0].0, Some(("Shelf".into(), Type::Int)));
    assert_eq!(scrolls[0].1.as_deref(), Some("cross"));
    assert!(matches!(
        &scrolls[0].2,
        Some(ir::Prop::Expr { expr })
            if expr.ty == Type::Bool
                && expr.kind == ir::ExprKind::Literal { value: Value::Bool(true) }
    ));

    assert_eq!(scrolls[1].0, None);
    assert_eq!(scrolls[1].1.as_deref(), Some("axis"));
    assert!(matches!(
        &scrolls[1].2,
        Some(ir::Prop::Expr { expr })
            if expr.ty == Type::Bool
                && matches!(expr.kind, ir::ExprKind::Binding { binding: ir::Binding::Session { .. } })
    ));

    let errs = |body: &str| {
        compile_ui(&source(body))
            .err()
            .expect("expected compile error")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let bad_page = errs(r#"ScrollView(axis: horizontal, page: shelf.name) { Spacer }"#);
    assert!(
        bad_page.contains("i64") || bad_page.contains("int"),
        "{bad_page}"
    );

    let bad_wheel = errs(r#"ScrollView(axis: horizontal, wheel: diagonal) { Spacer }"#);
    assert!(
        bad_wheel.contains("wheel") || bad_wheel.contains("cross"),
        "{bad_wheel}"
    );

    let bad_drag = errs(r#"ScrollView(axis: horizontal, drag_scroll: shelf.name) { Spacer }"#);
    assert!(bad_drag.contains("bool"), "{bad_drag}");
}

#[test]
fn scroll_view_restore_key_property() {
    let source = |body: &str| {
        format!(
            r#"
use bern::prelude::*;

#[bern::session]
pub struct Shelf {{
    pub page: i64,
    pub drag: bool,
    pub name: String,
}}

#[component]
pub fn app(app: demo::Client) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                shelf(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn shelf(app: demo::Client, #[session] shelf: Shelf) -> impl View {{
    ui! {{
        {body}
    }}
}}
"#
        )
    };

    let compiled = compile_ui(&source(
        r#"Column {
            ScrollView(restore_key: "library") {
                Text(content: app.title)
            }
            ScrollView(axis: horizontal, restore_key: shelf.name) {
                Text(content: app.title)
            }
            ScrollView(restore_key: shelf.page) {
                Text(content: app.title)
            }
            ScrollView(restore_key: if shelf.drag { "all" } else { "recent" }) {
                Text(content: app.title)
            }
        }"#,
    ))
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let shelf = compiled.app.component("shelf").unwrap();
    let mut keys = Vec::new();
    shelf.body.walk(&mut |node| {
        if let ir::Node::Element(element) = node
            && element.kind == "ScrollView"
        {
            keys.push(element.expr("restore_key").cloned());
        }
    });
    assert_eq!(keys.len(), 4);
    assert!(matches!(
        &keys[0],
        Some(expr)
            if expr.ty == Type::Text
                && expr.kind
                    == ir::ExprKind::Literal {
                        value: Value::Text("library".into())
                    }
    ));
    assert!(matches!(
        &keys[1],
        Some(expr) if expr.ty == Type::Text && matches!(expr.kind, ir::ExprKind::Binding { binding: ir::Binding::Session { .. } })
    ));
    assert!(matches!(
        &keys[2],
        Some(expr) if expr.ty == Type::Int
    ));
    assert!(matches!(
        &keys[3],
        Some(expr) if expr.ty == Type::Text && matches!(expr.kind, ir::ExprKind::If { .. })
    ));

    let bad_key = compile_ui(&source(r#"ScrollView(restore_key: shelf.drag) { Spacer }"#))
        .err()
        .expect("expected compile error for bool restore_key")
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(bad_key.contains("restore_key"), "{bad_key}");
}

#[test]
fn scroll_view_scroll_to_and_scroll_key_property() {
    let source = |scroll: &str| {
        format!(
            r#"
            use bern::prelude::*;
            use demo_protocol::demo;

            #[bern::session]
            pub struct ListDraft {{
                pub target: i64,
                pub tick: i64,
                pub label: String,
                pub flag: bool,
            }}

            #[component]
            pub fn app(app: demo::Client) -> impl View {{
                ui! {{
                    WindowSet(handle: AppWindows, primary: main) {{
                        Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                            list(app: app)
                        }}
                    }}
                }}
            }}

            #[component]
            pub fn list(app: demo::Client, #[session] draft: ListDraft) -> impl View {{
                ui! {{
                    {scroll}
                }}
            }}
            "#
        )
    };

    let compiled = compile_ui(&source(
        r#"
        Column {
            ScrollView(restore_key: "items", scroll_to: draft.target, scroll_key: draft.tick, anchor: 0.35, arrival: nudge) {
                Spacer
            }
            ScrollView(scroll_to: draft.label, scroll_key: "k1") {
                Spacer
            }
        }
        "#,
    ))
    .expect("valid scroll_to + scroll_key scroll views");

    let mut targets = Vec::new();
    compiled.app.walk(&mut |node, _| {
        if let ir::Node::Element(el) = node
            && el.kind == "ScrollView"
        {
            targets.push((
                el.expr("scroll_to").cloned(),
                el.expr("scroll_key").cloned(),
                el.number("anchor"),
                el.keyword("arrival").map(str::to_string),
            ));
        }
    });
    assert_eq!(targets.len(), 2);
    assert!(matches!(&targets[0].0, Some(expr) if expr.ty == Type::Int));
    assert!(matches!(&targets[0].1, Some(expr) if expr.ty == Type::Int));
    assert_eq!(targets[0].2, Some(0.35));
    assert_eq!(targets[0].3.as_deref(), Some("nudge"));
    assert!(matches!(&targets[1].0, Some(expr) if expr.ty == Type::Text));
    assert!(matches!(&targets[1].1, Some(expr) if expr.ty == Type::Text));

    for (scroll, expected) in [
        (
            r#"ScrollView(scroll_to: draft.target) { Spacer }"#,
            "add `scroll_key: ...`",
        ),
        (
            r#"ScrollView(scroll_key: draft.tick) { Spacer }"#,
            "add `scroll_to: ...`",
        ),
        (
            r#"ScrollView(scroll_to: draft.flag, scroll_key: draft.tick) { Spacer }"#,
            "scroll_to",
        ),
        (
            r#"ScrollView(scroll_to: draft.target, scroll_key: draft.flag) { Spacer }"#,
            "scroll_key",
        ),
    ] {
        let message = compile_ui(&source(scroll))
            .err()
            .expect("expected compile error")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(message.contains(expected), "{scroll}: {message}");
    }
}

#[test]
fn scroll_view_clip_property() {
    let source = |body: &str| {
        format!(
            r#"
        use bern::prelude::*;
        use demo_protocol::demo;

        #[bern::session]
        pub struct ClipDraft {{
            pub clipped: bool,
            pub count: i64,
        }}

        #[component]
        pub fn app(app: demo::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {{
            ui! {{
                WindowSet(handle: AppWindows, primary: main) {{
                    Window(id: main, title: tr! {{ "en" => "Clip", "ja" => "Clip" }}, initial: open) {{
                        Column {{
                            {body}
                        }}
                    }}
                }}
            }}
        }}
        "#
        )
    };

    let compiled = compile_ui(&source(
        r#"
            ScrollView(axis: horizontal) { Spacer }
            ScrollView(axis: horizontal, clip: true) { Spacer }
            ScrollView(axis: horizontal, clip: false) { Spacer }
            ScrollView(axis: horizontal, clip: draft.clipped) { Spacer }
            ScrollView(clip: true) { Spacer }
        "#,
    ))
    .expect("valid ScrollView clip properties");

    let mut clips = Vec::new();
    compiled.app.walk(&mut |node, _| {
        if let ir::Node::Element(el) = node
            && el.kind == "ScrollView"
        {
            clips.push(el.expr("clip").cloned());
        }
    });
    assert_eq!(clips.len(), 5);
    assert!(clips[0].is_none());
    assert!(matches!(
        &clips[1],
        Some(expr) if expr.ty == Type::Bool && matches!(expr.kind, ir::ExprKind::Literal { value: Value::Bool(true) })
    ));
    assert!(matches!(
        &clips[2],
        Some(expr) if expr.ty == Type::Bool && matches!(expr.kind, ir::ExprKind::Literal { value: Value::Bool(false) })
    ));
    assert!(matches!(&clips[3], Some(expr) if expr.ty == Type::Bool));
    assert!(matches!(
        &clips[4],
        Some(expr) if expr.ty == Type::Bool && matches!(expr.kind, ir::ExprKind::Literal { value: Value::Bool(true) })
    ));

    for bad in [
        r#"ScrollView(clip: "yes") { Spacer }"#,
        r#"ScrollView(clip: draft.count) { Spacer }"#,
    ] {
        let message = compile_ui(&source(bad))
            .err()
            .expect("expected compile error for non-bool clip")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(message.contains("must be bool"), "{bad}: {message}");
    }
}

#[test]
fn borderless_floating_attached_windows_hovered_and_text_effect() {
    let valid = compile_ui(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;

        #[bern::session]
        pub struct PanelDraft {
            pub expanded: bool,
            pub pinned: bool,
        }

        #[component]
        pub fn app(app: demo::Client, #[session] draft: PanelDraft) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open, width: 960, height: 760) {
                        main_view(app: app)
                    }
                    Window(
                        id: mini,
                        title: tr! { "en" => "Mini", "ja" => "Mini" },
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
                        backdrop: "acrylic",
                        appearance: app.title,
                        persist_frame: true,
                        hover_leave_delay: 0.14
                    ) {
                        mini_view(app: app)
                    }
                    Window(
                        id: bar,
                        title: tr! { "en" => "Bar", "ja" => "Bar" },
                        chrome: borderless,
                        attach_to: mini,
                        attach_edge: top,
                        attach_gap: 6,
                        attach_inset: 12,
                        pass_through: true,
                        no_activate: true,
                        shown: app.count > 0,
                        height: 36
                    ) {
                        bar_view(app: app)
                    }
                }
            }
        }

        #[component]
        pub fn main_view(app: demo::Client) -> impl View {
            ui! { Text(content: app.title, effect: "shadow") }
        }

        #[component]
        pub fn mini_view(app: demo::Client, #[session] draft: PanelDraft) -> impl View {
            ui! {
                Column {
                    if window.hovered {
                        Text(content: app.title, effect: "outline")
                    } else {
                        Text(content: app.title, effect: app.title)
                    }
                }
            }
        }

        #[component]
        pub fn bar_view(app: demo::Client) -> impl View {
            ui! { Text(content: app.title, effect: "none") }
        }"#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let main = valid.app.window("main").expect("main window");
    assert_eq!(main.height, Some(760.0));
    assert!(main.dynamic_height.is_none());
    assert_eq!(main.chrome, ir::WindowChrome::Standard);
    assert_eq!(main.resizable, ir::WindowResizable::Both);

    let mini = valid.app.window("mini").expect("mini window");
    assert_eq!(mini.chrome, ir::WindowChrome::Borderless);
    assert_eq!(mini.resizable, ir::WindowResizable::Horizontal);
    assert_eq!(mini.width, Some(420.0));
    assert_eq!(mini.height, None);
    assert!(mini.dynamic_height.is_some());
    assert_eq!(mini.min_width, Some(320.0));
    assert_eq!(mini.max_width, Some(720.0));
    assert_eq!(mini.min_height, Some(72.0));
    assert_eq!(mini.max_height, Some(220.0));
    assert!(mini.always_on_top.is_some());
    assert!(mini.skip_taskbar);
    assert!(mini.backdrop.is_some());
    assert!(mini.appearance.is_some());
    assert!(mini.persist_frame);
    assert_eq!(mini.hover_leave_delay, Some(0.14));
    assert_eq!(mini.attach_to, None);
    assert_eq!(mini.attach_edge, None);

    let bar = valid.app.window("bar").expect("bar window");
    assert_eq!(bar.initial, ir::WindowInitial::Closed);
    assert_eq!(bar.chrome, ir::WindowChrome::Borderless);
    assert_eq!(bar.attach_to.as_deref(), Some("mini"));
    assert_eq!(bar.attach_edge, Some(ir::AttachEdge::Top));
    assert_eq!(bar.attach_gap, 6.0);
    assert_eq!(bar.attach_inset, 12.0);
    assert!(bar.pass_through);
    assert!(bar.no_activate);
    assert!(bar.shown.is_some());
    assert_eq!(bar.height, Some(36.0));
    assert!(bar.dynamic_height.is_none());

    // `window_engine_fields` picks up engine bindings from `shown` and `appearance`.
    let count_field = valid
        .app
        .protocol
        .state
        .iter()
        .position(|f| f.name == "count")
        .expect("count field");
    assert!(valid.app.window_engine_fields("bar").contains(&count_field));

    // `on_television` resolves `window.hovered` to false.
    let tv = valid.app.on_television();
    let tv_mini = tv.component("mini_view").expect("mini_view on tv");
    let mut found_hovered_binding = false;
    tv_mini.body.walk(&mut |node| {
        if let ir::Node::If(branch) = node {
            for (cond, _) in &branch.branches {
                cond.walk(&mut |sub| {
                    if matches!(
                        &sub.kind,
                        ir::ExprKind::Binding {
                            binding: ir::Binding::Window { field }
                        } if field == "hovered"
                    ) {
                        found_hovered_binding = true;
                    }
                });
            }
        }
    });
    assert!(!found_hovered_binding);

    let errors = |ui: &str| match compile_ui(ui) {
        Ok(_) => panic!("expected compile error"),
        Err(errors) => errors
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
    };

    // attach_to without attach_edge
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: bar, title: tr! { "en" => "Bar", "ja" => "Bar" }, attach_to: main) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("requires `attach_edge:`"), "{msg}");

    // attach_edge without attach_to
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: bar, title: tr! { "en" => "Bar", "ja" => "Bar" }, attach_edge: bottom) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("requires `attach_to:`"), "{msg}");

    // attach_to targeting unknown window
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: bar, title: tr! { "en" => "Bar", "ja" => "Bar" }, attach_to: ghost, attach_edge: top) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("not declared in the WindowSet"), "{msg}");

    // attach_to targeting itself
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: bar, title: tr! { "en" => "Bar", "ja" => "Bar" }, attach_to: bar, attach_edge: top) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("cannot refer to itself"), "{msg}");

    // attach_to targeting another attached window
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: bar1, title: tr! { "en" => "Bar1", "ja" => "Bar1" }, attach_to: main, attach_edge: top) {
                        Text(content: app.title)
                    }
                    Window(id: bar2, title: tr! { "en" => "Bar2", "ja" => "Bar2" }, attach_to: bar1, attach_edge: bottom) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("itself an attached window"), "{msg}");

    // primary window cannot have attach_to
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: host, title: tr! { "en" => "Host", "ja" => "Host" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, attach_to: host, attach_edge: top) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(
        msg.contains("the primary window cannot have `attach_to:`"),
        "{msg}"
    );

    // negative hover_leave_delay
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open, hover_leave_delay: -0.5) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("hover_leave_delay"), "{msg}");
}

#[test]
fn floating_tool_window_drag_area_hide_on_deactivate_and_multi_instance() {
    let valid = compile_ui(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;

        #[bern::session]
        pub struct ToolDraft {
            pub auto_hide: bool,
        }

        #[component]
        pub fn app(app: demo::Client, windows: AppWindows, #[session] draft: ToolDraft) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        main_view(app: app, windows: windows)
                    }
                    Window(
                        id: tool,
                        title: tr! { "en" => "Tool", "ja" => "Tool" },
                        initial: closed,
                        chrome: borderless,
                        role: utility,
                        hide_on_deactivate: draft.auto_hide,
                        multi: true
                    ) {
                        tool_view(app: app, windows: windows)
                    }
                }
            }
        }

        #[component]
        pub fn main_view(app: demo::Client, windows: AppWindows) -> impl View {
            ui! {
                Column {
                    Button(id: open_tool, label: tr! { "en" => "Open", "ja" => "Open" }) => windows.tool.open(app.title)
                    Button(id: focus_tool, label: tr! { "en" => "Focus", "ja" => "Focus" }) => windows.tool.activate("inspector")
                    Button(id: fs_tool, label: tr! { "en" => "Full", "ja" => "Full" }) => windows.tool.toggle_fullscreen("inspector")
                }
            }
        }

        #[component]
        pub fn tool_view(app: demo::Client, windows: AppWindows, #[session] draft: ToolDraft) -> impl View {
            ui! {
                Column {
                    WindowDragArea {
                        Row {
                            Text(content: window.key)
                            Button(id: close_self, label: tr! { "en" => "Close", "ja" => "Close" }) => windows.tool.close(window.key)
                        }
                    }
                    Switch(id: auto_hide, label: tr! { "en" => "Auto hide", "ja" => "Auto hide" }, value: draft.auto_hide)
                }
            }
        }"#,
    )
    .unwrap_or_else(|errors| panic!("{errors:?}"));

    let tool = valid.app.window("tool").expect("tool window");
    assert!(tool.multi);
    assert!(tool.hide_on_deactivate.is_some());
    assert!(!tool.has_drag_area());
    assert!(valid.app.window_has_drag_area("tool"));
    assert!(!valid.app.window_has_drag_area("main"));

    // Verify television pruning preserves `window.key` as a runtime binding.
    let tv_app = valid.app.on_television();
    let tv_tool_view = tv_app.component("tool_view").expect("tool_view");
    let mut saw_key_text = false;
    let mut saw_key_close = false;
    tv_tool_view.body.walk(&mut |node| {
        if let ir::Node::Element(el) = node {
            if el.kind == "Text"
                && let Some(ir::Text::Dynamic { expr }) = el.text("content")
                && matches!(
                    &expr.kind,
                    ir::ExprKind::Binding {
                        binding: ir::Binding::Window { field }
                    } if field == "key"
                )
            {
                saw_key_text = true;
            }
            if let Some(ir::Action::Window {
                op: ir::WindowOp::Close,
                window,
                key: Some(key_expr),
            }) = &el.action
                && window == "tool"
                && matches!(
                    &key_expr.kind,
                    ir::ExprKind::Binding {
                        binding: ir::Binding::Window { field }
                    } if field == "key"
                )
            {
                saw_key_close = true;
            }
        }
    });
    assert!(
        saw_key_text,
        "window.key binding must survive on_television"
    );
    assert!(
        saw_key_close,
        "Action::Window key must survive on_television"
    );

    let errors = |source: &str| -> String {
        compile_ui(source)
            .err()
            .expect("expected compilation failure")
            .into_iter()
            .map(|d| d.message)
            .collect::<Vec<_>>()
            .join("\n")
    };

    // multi: true cannot be primary
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: closed, multi: true) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(
        msg.contains("the primary window cannot have `multi: true`"),
        "{msg}"
    );

    // multi: true cannot have role: settings
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: prefs, title: tr! { "en" => "Prefs", "ja" => "Prefs" }, role: settings, multi: true) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(
        msg.contains("cannot be used with `role: settings`"),
        "{msg}"
    );

    // multi: true cannot be combined with attach_to
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: attached, title: tr! { "en" => "Attached", "ja" => "Attached" }, attach_to: main, attach_edge: top, multi: true) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(
        msg.contains("cannot be combined with `attach_to:`"),
        "{msg}"
    );

    // multi: true cannot be initial: open
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Text(content: app.title)
                    }
                    Window(id: tool, title: tr! { "en" => "Tool", "ja" => "Tool" }, initial: open, multi: true) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("must use `initial: closed`"), "{msg}");

    // multi: true window action without key fails
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Button(id: open_tool, label: tr! { "en" => "Open", "ja" => "Open" }) => windows.tool.open()
                    }
                    Window(id: tool, title: tr! { "en" => "Tool", "ja" => "Tool" }, initial: closed, multi: true) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(msg.contains("require a key argument"), "{msg}");

    // single-instance window action with key fails with original message
    let msg = errors(
        r#"
        use bern::prelude::*;
        use demo_protocol::demo;
        #[component]
        pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
            ui! {
                WindowSet(handle: AppWindows, primary: main) {
                    Window(id: main, title: tr! { "en" => "Main", "ja" => "Main" }, initial: open) {
                        Button(id: open_other, label: tr! { "en" => "Open", "ja" => "Open" }) => windows.other.open("k")
                    }
                    Window(id: other, title: tr! { "en" => "Other", "ja" => "Other" }, initial: closed) {
                        Text(content: app.title)
                    }
                }
            }
        }"#,
    );
    assert!(
        msg.contains("window actions look like `windows.settings.open()`"),
        "{msg}"
    );
}

#[test]
fn menu_allows_dynamic_control_flow_and_rejects_invalid_children() {
    let protocol = r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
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
        fn add(&mut self, amount: i64) -> Result<(), CommandError>;
    }
}
"#;
    let wrap_menu = |body: &str| {
        format!(
            r#"
use bern::prelude::*;

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Main", "ja" => "メイン" }}, initial: open) {{
                Menu(id: actions, label: tr! {{ "en" => "Actions", "ja" => "操作" }}) {{
                    {body}
                }}
            }}
        }}
    }}
}}
"#
        )
    };

    let valid = wrap_menu(
        r#"
        if app.count > 0 {
            MenuItem(id: reset, label: tr! { "en" => "Reset", "ja" => "リセット" }) => app.add(0)
            Divider
        } else {
            MenuItem(id: start, label: tr! { "en" => "Start", "ja" => "開始" }) => app.add(1)
        }
        if let Some(pin) = app.pinned {
            MenuItem(id: pin_item, label: pin.name) => app.add(pin.id)
        }
        match app.mood {
            Mood::Calm => {
                MenuItem(id: calm_item, label: tr! { "en" => "Calm", "ja" => "静か" }) => app.add(1)
            }
            Mood::Busy { task } => {
                MenuItem(id: busy_item, label: task) => app.add(2)
            }
        }
        ForEach(items: app.entries, key: id) |entry| {
            MenuItem(id: row_item, label: entry.name) => app.add(entry.id)
            Divider
        }
        "#,
    );
    let compiled = compile_project(protocol, &valid).unwrap_or_else(|e| panic!("{e:?}"));
    let ir::Node::Element(menu) = &compiled.app.windows.windows[0].content else {
        panic!("expected Menu as window content");
    };
    assert_eq!(menu.kind, "Menu");
    assert!(menu.children.iter().any(|n| matches!(n, ir::Node::If(_))));
    assert!(
        menu.children
            .iter()
            .any(|n| matches!(n, ir::Node::IfLet(_)))
    );
    assert!(
        menu.children
            .iter()
            .any(|n| matches!(n, ir::Node::Match(_)))
    );
    assert!(
        menu.children
            .iter()
            .any(|n| matches!(n, ir::Node::Element(el) if el.kind == "ForEach"))
    );

    let invalid_foreach = wrap_menu(
        r#"
        ForEach(items: app.entries, key: id) |entry| {
            Button(id: bad_btn, label: entry.name) => app.add(entry.id)
        }
        "#,
    );
    let errs = compile_project(protocol, &invalid_foreach)
        .err()
        .expect("Menu -> ForEach -> Button must be rejected")
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        errs.contains("Menu") && errs.contains("Button"),
        "expected Menu child error for Button:\n{errs}"
    );

    let invalid_if = wrap_menu(
        r#"
        if app.count > 0 {
            Text(content: tr! { "en" => "Nope", "ja" => "不可" })
        }
        "#,
    );
    let errs = compile_project(protocol, &invalid_if)
        .err()
        .expect("Menu -> if -> Text must be rejected")
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        errs.contains("Menu") && errs.contains("Text"),
        "expected Menu child error for Text:\n{errs}"
    );
}

#[test]
fn multi_file_protocol_compiles_and_attributes_diagnostics_to_subfiles() {
    let dir = write_project(
        r#"
#[bern::protocol(namespace = "demo", version = 1)]
pub mod demo {
    use bern::prelude::*;

    mod types;
    pub use types::*;

    mod state;
    pub use state::*;

    pub mod commands;
    pub use commands::*;

    #[path = "custom_queries.rs"]
    mod queries;
    pub use queries::*;
}
"#,
        r#"
use bern::prelude::*;
use demo_protocol::demo;

#[component]
pub fn app(app: demo::Client) -> impl View {
    ui! {
        WindowSet(handle: Windows, primary: main) {
            Window(id: main, title: tr! { "en" => "Editor", "ja" => "エディタ" }, initial: open) {
                Column {
                    Text(content: app.title)
                    Button(id: pen_btn, label: tr! { "en" => "Pen", "ja" => "ペン" }) => app.select_tool(Tool::Pen)
                    Button(id: layer_btn, label: tr! { "en" => "Add Layer", "ja" => "レイヤー追加" }) => app.add_layer(app.title)
                    Query(id: q, query: app.layer_summary()) |summary| {
                        Text(content: summary)
                    }
                }
            }
        }
    }
}
"#,
        "",
    );

    let proto_dir = dir.join("demo-protocol/src/demo");
    std::fs::create_dir_all(proto_dir.join("commands")).unwrap();
    std::fs::write(
        proto_dir.join("types.rs"),
        r#"
use bern::prelude::*;

#[value]
pub enum Tool {
    #[label(tr! { "en" => "Pen", "ja" => "ペン" })]
    Pen,
    #[label(tr! { "en" => "Eraser", "ja" => "消しゴム" })]
    Eraser,
}
"#,
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("state.rs"),
        r#"
use super::Tool;

#[state]
pub struct State {
    #[content]
    pub title: String,
    pub tool: Tool,
    pub layer_count: i64,
}
"#,
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("commands/mod.rs"),
        "pub mod canvas;\npub mod layers;\npub use canvas::*;\npub use layers::*;\n",
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("commands/canvas.rs"),
        r#"
use bern::prelude::*;
use super::super::Tool;

#[commands]
pub trait CanvasCommands {
    fn select_tool(&mut self, tool: Tool) -> Result<(), CommandError>;
}
"#,
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("commands/layers.rs"),
        r#"
use bern::prelude::*;

#[commands]
pub trait LayerCommands {
    fn add_layer(&mut self, name: String) -> Result<i64, CommandError>;
}
"#,
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("custom_queries.rs"),
        r#"
use bern::prelude::*;

#[queries]
pub trait LayerQueries {
    #[reads(layer_count)]
    fn layer_summary(&self, answer: Answer<i64>);
}
"#,
    )
    .unwrap();

    let cfg = config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = compile(&cfg).unwrap_or_else(|errs| {
        panic!(
            "multi-file protocol should compile:\n{}",
            errs.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let cmd_ids: Vec<&str> = compiled
        .app
        .protocol
        .commands
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(
        cmd_ids,
        ["demo.select_tool", "demo.add_layer", "demo.layer_summary"]
    );

    // 1. Missing translation in `types.rs` reports `demo-protocol/src/demo/types.rs`.
    std::fs::write(
        proto_dir.join("types.rs"),
        r#"
use bern::prelude::*;

#[value]
pub enum Tool {
    #[label(tr! { "en" => "Pen" })]
    Pen,
    #[label(tr! { "en" => "Eraser", "ja" => "消しゴム" })]
    Eraser,
}
"#,
    )
    .unwrap();
    let errs = compile(&cfg).err().expect("missing ja translation");
    assert!(
        errs.iter().any(|d| d
            .location
            .as_ref()
            .is_some_and(|loc| loc.file == "demo-protocol/src/demo/types.rs" && loc.line == 6)),
        "expected error located in types.rs:6, got: {errs:#?}"
    );

    // Restore `types.rs` and introduce a lowering error in `custom_queries.rs`.
    std::fs::write(
        proto_dir.join("types.rs"),
        r#"
use bern::prelude::*;

#[value]
pub enum Tool {
    #[label(tr! { "en" => "Pen", "ja" => "ペン" })]
    Pen,
    #[label(tr! { "en" => "Eraser", "ja" => "消しゴム" })]
    Eraser,
}
"#,
    )
    .unwrap();
    std::fs::write(
        proto_dir.join("custom_queries.rs"),
        r#"
use bern::prelude::*;

#[queries]
pub trait LayerQueries {
    #[reads(nonexistent_field)]
    fn layer_summary(&self, answer: Answer<i64>);
}
"#,
    )
    .unwrap();
    let errs = compile(&cfg).err().expect("invalid #[reads] field");
    assert!(
        errs.iter().any(|d| d.location.as_ref().is_some_and(|loc| {
            loc.file == "demo-protocol/src/demo/custom_queries.rs" && loc.line == 6
        })),
        "expected error located in custom_queries.rs:6, got: {errs:#?}"
    );

    // Introduce a parse error (unsupported `i32`) in `commands/canvas.rs`.
    std::fs::write(
        proto_dir.join("commands/canvas.rs"),
        r#"
use bern::prelude::*;

#[commands]
pub trait CanvasCommands {
    fn select_tool(&mut self, id: i32) -> Result<(), CommandError>;
}
"#,
    )
    .unwrap();
    let errs = compile(&cfg).err().expect("unsupported i32 param");
    assert!(
        errs.iter().any(|d| d.location.as_ref().is_some_and(|loc| {
            loc.file == "demo-protocol/src/demo/commands/canvas.rs" && loc.line == 6
        })),
        "expected error located in commands/canvas.rs:6, got: {errs:#?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn window_snap_to_edges_parses_static_literal_and_dynamic_binding() {
    let dir = std::env::temp_dir().join(format!("bern-snap-to-edges-{}", std::process::id()));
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
                id: static_tool,
                title: tr! { "en" => "Static Tool" },
                initial: closed,
                chrome: borderless,
                snap_to_edges: true
            ) {
                Text(content: tr! { "en" => "Static" })
            }
            Window(
                id: dynamic_tool,
                title: tr! { "en" => "Dynamic Tool" },
                initial: closed,
                chrome: borderless,
                snap_to_edges: app.snap_enabled
            ) {
                Text(content: tr! { "en" => "Dynamic" })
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
        r#"
[app]
id = "snapdemo"
bundle_id = "dev.bern.snapdemo"
version = "0.1.0"
name = { "en" = "Snap Demo" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "snap-protocol"
source = "snap-protocol/src/lib.rs"

[engine]
package = "snap-core"
type = "snap_core::Engine"

[ui]
package = "snap-ui"
sources = ["snap-ui/src/lib.rs"]
root = "app"
"#,
    )
    .unwrap();

    let cfg = config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = compile(&cfg).unwrap_or_else(|errs| panic!("compile failed: {errs:#?}"));

    let main_win = compiled
        .app
        .windows
        .windows
        .iter()
        .find(|w| w.id == "main")
        .unwrap();
    assert!(main_win.snap_to_edges.is_none());

    let static_win = compiled
        .app
        .windows
        .windows
        .iter()
        .find(|w| w.id == "static_tool")
        .unwrap();
    assert!(matches!(
        static_win.snap_to_edges.as_ref().map(|e| &e.kind),
        Some(bern_ir::ExprKind::Literal {
            value: bern_protocol::Value::Bool(true)
        })
    ));

    let dynamic_win = compiled
        .app
        .windows
        .windows
        .iter()
        .find(|w| w.id == "dynamic_tool")
        .unwrap();
    assert!(matches!(
        dynamic_win.snap_to_edges.as_ref().map(|e| &e.kind),
        Some(bern_ir::ExprKind::Binding {
            binding: bern_ir::Binding::Engine { field: 0, .. }
        })
    ));

    let _ = std::fs::remove_dir_all(&dir);
}
