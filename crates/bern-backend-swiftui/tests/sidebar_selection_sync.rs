//! Regression tests for SplitView sidebar/detail selection synchronization:
//! - styled `SidebarItem` passes value-semantic `isSelected` and `onSelect`
//!   into `BernSidebarRow` instead of a closure-backed `Binding`,
//! - `BernSplitView` carries a value-semantic `selectionID`,
//! - `SwiftUI.List(selection:)` short-circuits no-op writes,
//! - `Detail` switching on `selection` attaches `.id(selection)` inside the
//!   detail content (before `.bernColumnFollowsInert()`, `.navigationTitle`,
//!   and `.toolbar`),
//! - dynamic `nav_fallback` re-validates once `bernWindow.generation > 0`,
//! - macOS, iOS (16 & 17+), tvOS, and watchOS Swift 6 type checks pass.

mod support;

use bern_backend_swiftui::{
    MINIMUM_MACOS, MINIMUM_TVOS, MINIMUM_WATCHOS, SwiftUiIos, SwiftUiMacos, SwiftUiTvos,
    SwiftUiWatchos,
};
use bern_compiler::Compiled;
use bern_compiler::config::Config;
use bern_ir::Application;
use bern_target_api::{BuildContext, Framework, GeneratedFile, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .to_path_buf()
}

fn project(dir: &Path) -> (Config, Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    let protocol = r#"
#[bern::protocol(namespace = "sync", version = 1)]
pub mod sync {
    use bern::prelude::*;

    #[value]
    pub enum Section {
        #[label(tr! { "en" => "Overview" })]
        Overview,
        #[label(tr! { "en" => "Library" })]
        Library,
        #[label(tr! { "en" => "Queue" })]
        Queue,
    }

    #[state]
    pub struct State {
        pub show_queue: bool,
        pub badge_count: i64,
    }

    #[commands]
    pub trait Commands {
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use sync_protocol::sync::{self, Section};

#[bern::session]
pub struct NavSession {
    pub section: Section,
    pub collapsed: bool,
}

style! {
    SidebarItem {
        corner: 8,
        hover: background(fill.subtle) + scale(1.02, snappy),
        selected: fill(fill.strong),
    }
}

#[component]
pub fn main_view(app: sync::Client, #[session] nav: NavSession) -> impl View {
    ui! {
        SplitView {
            Sidebar(selection: nav.section, collapsed: nav.collapsed, fallback: Section::Overview) {
                SidebarItem(
                    value: Section::Overview,
                    label: tr! { "en" => "Overview" },
                    icon: "house",
                    badge: app.badge_count
                )
                SidebarItem(
                    value: Section::Library,
                    label: tr! { "en" => "Library" },
                    icon: "books.vertical"
                )
                if app.show_queue {
                    SidebarItem(
                        value: Section::Queue,
                        label: tr! { "en" => "Queue" },
                        icon: "list.bullet"
                    )
                }
            }
            Detail {
                match nav.section {
                    Section::Overview => {
                        Text(content: tr! { "en" => "Overview page" })
                    }
                    Section::Library => {
                        Text(content: tr! { "en" => "Library page" })
                    }
                    Section::Queue => {
                        Text(content: tr! { "en" => "Queue page" })
                    }
                }
                Toolbar {
                    Button(id: refresh, label: tr! { "en" => "Refresh" }) => app.refresh()
                }
            }
        }
    }
}

#[component]
pub fn app(app: sync::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Sync" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;

    for (package, source) in [
        ("sync-protocol", protocol),
        ("sync-ui", ui),
        ("sync-core", ""),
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
id = "sync"
bundle_id = "dev.bern.sync"
version = "0.1.0"
name = { "en" = "Sync" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "sync-protocol"
source = "sync-protocol/src/lib.rs"

[engine]
package = "sync-core"
type = "sync_core::Engine"

[ui]
package = "sync-ui"
sources = ["sync-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"

[targets.tvos]
platform = "tvos"

[targets.watchos]
platform = "watchos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    (config, compiled)
}

fn build_context(
    config: &Config,
    compiled: &Compiled,
    target_name: &str,
    output_dir: &Path,
) -> BuildContext {
    let target = config
        .targets
        .iter()
        .find(|target| target.name == target_name)
        .unwrap()
        .clone();
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output_dir.to_path_buf(),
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

fn write_files(output: &Path, files: &[GeneratedFile]) {
    let _ = std::fs::remove_dir_all(output);
    for file in files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
}

fn architecture() -> &'static str {
    if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    }
}

fn typecheck(root: &Path, output: &Path, sdk: &str, triple: String, files: &[&str]) {
    let Some(sdk_path) = Command::new("xcrun")
        .args(["--sdk", sdk, "--show-sdk-path"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    else {
        eprintln!("no {sdk} SDK; skipping the check");
        return;
    };
    let sources = output.join("Sources");
    let mut command = Command::new("xcrun");
    command
        .args([
            "--sdk",
            sdk,
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-sdk",
        ])
        .arg(&sdk_path)
        .arg("-target")
        .arg(&triple)
        .arg("-module-cache-path")
        .arg(support::cache::module_cache(root))
        .arg("-import-objc-header")
        .arg(sources.join("bern.h"));
    for file in files {
        command.arg(sources.join(file));
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "swiftc rejected the generated code for {triple}:\n{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn assert_common_sync_codegen(source: &str, is_macos: bool) {
    assert!(
        source.contains(
            "BernSplitView(collapsed: SwiftUI.Binding(get: { session_NavSession.collapsed }, set: { session_NavSession.collapsed = $0 }), selectionID: AnyHashable(session_NavSession.section)) {"
        ),
        "expected BernSplitView with value-semantic selectionID:\n{source}"
    );
    assert!(
        source.contains(
            "BernSidebarRow(label: BernText.string(\"main_view.0.0.0.label\"), systemImage: \"house\", isSelected: (session_NavSession.section) == (App_Section.overview), onSelect: { session_NavSession.section = App_Section.overview }, style: BernStyles.sidebarItem, badge: Int(bernEngine.badgeCount))"
        ),
        "expected BernSidebarRow with value-semantic isSelected and onSelect:\n{source}"
    );
    let mut row_count = 0;
    for line in source.lines().map(str::trim) {
        if line.starts_with("BernSidebarRow(") {
            row_count += 1;
            assert!(
                line.contains("isSelected:")
                    && line.contains("onSelect:")
                    && !line.contains("selection:"),
                "unexpected BernSidebarRow signature: {line}"
            );
        }
    }
    assert_eq!(row_count, 3, "expected 3 styled sidebar rows:\n{source}");
    if is_macos {
        assert!(
            source.contains(
                "SwiftUI.List(selection: SwiftUI.Binding(get: { Optional(session_NavSession.section) }, set: { if let value = $0, value != session_NavSession.section { session_NavSession.section = value } })) {"
            ),
            "expected List(selection:) to skip no-op same-value writebacks:\n{source}"
        );
    }
    // `.id(session_NavSession.section)` must sit on the inner detail content,
    // strictly before `.bernColumnFollowsInert()`, `.navigationTitle(...)`, and `.toolbar`.
    let detail_block = source.split_once("} detail: {").expect("detail block").1;
    let id_pos = detail_block
        .find(".id(session_NavSession.section)")
        .expect("missing .id(selection) on matching detail content");
    let inert_pos = detail_block
        .find(".bernColumnFollowsInert()")
        .expect("missing .bernColumnFollowsInert()");
    let title_pos = detail_block
        .find(".navigationTitle(")
        .expect("missing .navigationTitle");
    let toolbar_pos = detail_block.find(".toolbar {").expect("missing .toolbar");
    assert!(
        id_pos < inert_pos && inert_pos < title_pos && title_pos < toolbar_pos,
        "expected .id(selection) before inert/title/toolbar:\n{detail_block}"
    );
    // `nav_fallback` must re-verify once `bernWindow.generation > 0`.
    assert!(
        source.contains(".onChange(of: bernWindow.generation) { _, generation in guard generation > 0 else { return };"),
        "expected generation-based nav_fallback re-check:\n{source}"
    );
}

#[test]
fn sidebar_selection_sync_macos_codegen_and_typecheck() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/sidebar-sync-project-macos"));
    let context = build_context(
        &config,
        &compiled,
        "macos",
        &build_root.join("bern-test/sidebar-sync-macos"),
    );
    let app: Application = compiled.app.on_platform(&context.target.platform);
    let problems = SwiftUiMacos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    write_files(
        &context.output_dir,
        &SwiftUiMacos.generate(&app, &context).unwrap(),
    );
    let source =
        std::fs::read_to_string(context.output_dir.join("Sources/BernGenerated.swift")).unwrap();
    assert_common_sync_codegen(&source, true);
    let style =
        std::fs::read_to_string(context.output_dir.join("Sources/BernStyle.swift")).unwrap();
    for expected in [
        "func clearTableSelectionHighlight()",
        "override func viewWillMove(toWindow newWindow: NSWindow?)",
        "override func viewDidMoveToSuperview()",
        "deinit {",
        "!isHiddenOrHasHiddenAncestor",
        "window?.attachedSheet == nil",
        "hit.isDescendant(of: table)",
        "self.pressed(true)",
    ] {
        assert!(
            style.contains(expected),
            "missing `{expected}` in BernStyle.swift"
        );
    }
    typecheck(
        &root,
        &context.output_dir,
        "macosx",
        format!("{}-apple-macos{MINIMUM_MACOS}", architecture()),
        &[
            "BernRuntime.swift",
            "BernMedia.swift",
            "BernStyle.swift",
            "BernAppKit.swift",
            "BernGenerated.swift",
        ],
    );
}

#[test]
fn sidebar_selection_sync_ios_codegen_and_typecheck() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/sidebar-sync-project-ios"));
    let context = build_context(
        &config,
        &compiled,
        "ios",
        &build_root.join("bern-test/sidebar-sync-ios"),
    );
    let app: Application = compiled.app.on_platform(&context.target.platform);
    let problems = SwiftUiIos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    write_files(
        &context.output_dir,
        &SwiftUiIos.generate(&app, &context).unwrap(),
    );
    let source17 =
        std::fs::read_to_string(context.output_dir.join("Sources17/BernGenerated.swift")).unwrap();
    assert_common_sync_codegen(&source17, false);
    assert!(!source17.contains("SwiftUI.List(selection:"), "{source17}");
    assert!(source17.contains(".bernSidebarNavigation("), "{source17}");
    support::check_ios(&root, &context.output_dir);
}

#[test]
fn sidebar_selection_sync_tvos_codegen_and_typecheck() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/sidebar-sync-project-tvos"));
    let context = build_context(
        &config,
        &compiled,
        "tvos",
        &build_root.join("bern-test/sidebar-sync-tvos"),
    );
    let app: Application = compiled.app.on_platform(&context.target.platform);
    let problems = SwiftUiTvos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    write_files(
        &context.output_dir,
        &SwiftUiTvos.generate(&app, &context).unwrap(),
    );
    let source =
        std::fs::read_to_string(context.output_dir.join("Sources/BernGenerated.swift")).unwrap();
    assert_common_sync_codegen(&source, false);
    typecheck(
        &root,
        &context.output_dir,
        "appletvsimulator",
        format!("{}-apple-tvos{MINIMUM_TVOS}-simulator", architecture()),
        &[
            "BernRuntime.swift",
            "BernMedia.swift",
            "BernStyle.swift",
            "BernUIKit.swift",
            "BernGenerated.swift",
        ],
    );
}

#[test]
fn sidebar_selection_sync_watchos_codegen_and_typecheck() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/sidebar-sync-project-watchos"));
    let context = build_context(
        &config,
        &compiled,
        "watchos",
        &build_root.join("bern-test/sidebar-sync-watchos"),
    );
    let app: Application = compiled.app.on_platform(&context.target.platform);
    let problems = SwiftUiWatchos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    write_files(
        &context.output_dir,
        &SwiftUiWatchos.generate(&app, &context).unwrap(),
    );
    let source =
        std::fs::read_to_string(context.output_dir.join("Sources/BernGenerated.swift")).unwrap();
    assert_common_sync_codegen(&source, false);
    typecheck(
        &root,
        &context.output_dir,
        "watchsimulator",
        format!(
            "{}-apple-watchos{MINIMUM_WATCHOS}-simulator",
            architecture()
        ),
        &[
            "BernRuntime.swift",
            "BernMedia.swift",
            "BernStyle.swift",
            "BernWatchKit.swift",
            "BernGenerated.swift",
        ],
    );
}
