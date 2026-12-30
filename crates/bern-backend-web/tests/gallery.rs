//! The gallery in the browser: a television's layout and margins, the
//! dialog's first focus, and Escape closing the details while they show.

use bern_backend_web::WebBrowser;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

#[test]
fn gallery_generates_television_layouts_shortcuts_and_first_focus() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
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
    let target = config
        .targets
        .iter()
        .find(|target| target.name == "web_app")
        .unwrap()
        .clone();
    let problems = WebBrowser.check(&compiled.app, &target);
    assert!(
        problems
            .iter()
            .all(|problem| problem.severity == bern_target_api::Severity::Warning),
        "{problems:?}"
    );
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-gallery"),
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
    let script: String = WebBrowser
        .generate(&compiled.app, &context)
        .unwrap()
        .into_iter()
        .filter(|file| {
            file.path
                .extension()
                .is_some_and(|extension| extension == "mjs" || extension == "js")
        })
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .collect();
    for expected in [
        "tv: (p, ctx) => {",
        "ctx.win.tv.get()",
        "defaultFocus: true",
        "F.KeyShortcut(p, ctx, { key: \"escape\" }",
        "suggest: true",
        ".peek() + \"check\")",
        ".slice(0, -1).join(\"\"))",
        // The about window's first tab shows only its symbol.
        "icon: \"info.circle\", iconOnly: true, build: (p, ctx) => {",
        // The details' keys follow state, and the user chooses them.
        "F.shortcut(() => E.details_key.get(), ",
        "F.ShortcutInput(p, ctx, { id: \"details_key\"",
        // Choosing a pattern in the table opens it.
        "B.Watch(p, ctx, { value: () => ",
        // The about window's note in the accent; a page does not open at
        // login, so it has no such switch.
        "color: \"accent\"",
        // The record in the about window turns.
        "spin: () => (true), spinPeriod: 12",
        // Its picture beneath, blurred and lit under the pointer.
        "glow: 1, glowOpacity: 0.3, blur: 16",
    ] {
        assert!(
            script.contains(expected),
            "the gallery's script lacks `{expected}`"
        );
    }
}

#[test]
fn text_input_and_search_auto_focus_generate_for_web() {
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
                    Search(id: focused_search, value: draft.query, prompt: tr! { "en" => "Find" }, auto_focus: true)
                    Search(id: plain_search, value: draft.query, prompt: tr! { "en" => "Other" })
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-web-auto-focus-{}", std::process::id()));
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
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-protocol\"\nsource = \"autofocus-protocol/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.web]\nplatform = \"browser\"\nweb_mode = \"app\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = config.targets.first().unwrap().clone();
    assert!(WebBrowser.check(&compiled.app, &target).is_empty());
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
    let app_js: String = files
        .into_iter()
        .filter(|file| {
            file.path
                .extension()
                .is_some_and(|extension| extension == "mjs" || extension == "js")
        })
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .collect();
    assert!(app_js.contains("id: \"go\""), "{app_js}");
    assert!(app_js.contains("defaultFocus: true"), "{app_js}");
    assert!(
        app_js.lines().any(|line| line.contains("B.TextInput(")
            && line.contains("id: \"focused_note\"")
            && line.contains("autoFocus: true")),
        "{app_js}"
    );
    assert!(
        app_js.lines().any(|line| line.contains("B.TextInput(")
            && line.contains("id: \"plain_note\"")
            && !line.contains("autoFocus: true")),
        "{app_js}"
    );
    assert!(
        app_js.lines().any(|line| line.contains("B.Search(")
            && line.contains("id: \"focused_search\"")
            && line.contains("autoFocus: true")),
        "{app_js}"
    );
    assert!(
        app_js.lines().any(|line| line.contains("B.Search(")
            && line.contains("id: \"plain_search\"")
            && !line.contains("autoFocus: true")),
        "{app_js}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
