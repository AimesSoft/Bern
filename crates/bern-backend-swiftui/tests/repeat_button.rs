//! Press-and-hold auto-repeat code generation and SDK type-checking for
//! `Button`, content `Button`, and `IconButton` across macOS, iOS (16 & 17+),
//! tvOS, and watchOS.

use bern_backend_swiftui::{
    MINIMUM_MACOS, MINIMUM_TVOS, MINIMUM_WATCHOS, SwiftUiIos, SwiftUiMacos, SwiftUiTvos,
    SwiftUiWatchos,
};
use bern_target_api::{BuildContext, Framework, GeneratedFile, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

mod support;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "stepper", version = 1)]
pub mod stepper {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub repeating: bool,
        pub enabled: bool,
    }

    #[commands]
    pub trait Commands {
        fn step(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stepper::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stepper" }, initial: open) {
                Column(gap: 12) {
                    Button(
                        id: inc_default,
                        label: tr! { "en" => "Increment" },
                        repeat: true,
                    ) => app.step()
                    Tooltip(
                        content: tr! { "en" => "Hold to step" },
                        placement: above,
                    ) {
                        Button(
                            id: inc_custom,
                            label: tr! { "en" => "Fast Step" },
                            enabled: app.enabled,
                            repeat: app.repeating,
                            repeat_delay: 0.5,
                            repeat_interval: 0.05,
                        ) => app.step()
                    }
                    Button(
                        id: content_repeat,
                        label: tr! { "en" => "Content Step" },
                        repeat: true,
                        repeat_delay: 0.4,
                    ) {
                        Text(content: tr! { "en" => "Hold Me" })
                    } => app.step()
                    IconButton(
                        id: icon_repeat,
                        icon: "plus",
                        label: tr! { "en" => "Add" },
                        enabled: app.enabled,
                        repeat: app.repeating,
                    ) => app.step()
                    Button(
                        id: plain_btn,
                        label: tr! { "en" => "Plain" },
                    ) => app.step()
                    IconButton(
                        id: plain_icon,
                        icon: "minus",
                        label: tr! { "en" => "Minus" },
                    ) => app.step()
                }
            }
        }
    }
}
"#;

fn project(dir: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("stepper-protocol", PROTOCOL),
        ("stepper-ui", UI),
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
        r#"
[app]
id = "stepper"
bundle_id = "dev.bern.stepper"
version = "0.1.0"
name = { "en" = "Stepper" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "stepper-protocol"
source = "stepper-protocol/src/lib.rs"

[engine]
package = "stepper-core"
type = "stepper_core::Engine"

[ui]
package = "stepper-ui"
sources = ["stepper-ui/src/lib.rs"]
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

fn build_context(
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
        .unwrap_or_else(|| panic!("missing target `{name}`"))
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

fn write(output: &Path, files: &[GeneratedFile]) {
    let _ = std::fs::remove_dir_all(output);
    for file in files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
}

fn assert_repeat_codegen(source: &str) {
    assert_eq!(
        source.matches("BernRepeatTrigger(").count(),
        4,
        "only the four buttons declaring `repeat` should emit BernRepeatTrigger:\n{source}"
    );
    assert!(
        source.contains("BernRepeatTrigger(repeating: true, enabled: true, delay: 0.35, interval: 0.1, action: {"),
        "default repeat delay/interval missing:\n{source}"
    );
    assert!(
        source.contains("delay: 0.5, interval: 0.05, action: {"),
        "custom repeat_delay/repeat_interval missing:\n{source}"
    );
    assert!(
        source.contains("delay: 0.4, interval: 0.1, action: {"),
        "content button repeat_delay with default interval missing:\n{source}"
    );
    assert_eq!(
        source.matches("bernRepeatAction()").count(),
        4,
        "each repeating button must route SwiftUI.Button action through bernRepeatAction():\n{source}"
    );
    // Non-repeating buttons stay untouched.
    assert!(
        source.contains(".bernControl(\"main.plain_btn\""),
        "plain button missing:\n{source}"
    );
    assert!(
        source.contains(".bernControl(\"main.plain_icon\""),
        "plain icon button missing:\n{source}"
    );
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

fn architecture() -> &'static str {
    if std::env::consts::ARCH == "x86_64" {
        "x86_64"
    } else {
        "arm64"
    }
}

#[test]
fn repeat_buttons_compile_for_both_ios_frontends_and_suppress_long_press_tooltip() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/repeat-button-project-ios"));
    let context = build_context(
        &config,
        &compiled,
        "ios",
        &build_root.join("bern-test/repeat-button-ios"),
    );
    let app = compiled.app.on_platform(&context.target.platform);
    let problems = SwiftUiIos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    write(
        &context.output_dir,
        &SwiftUiIos.generate(&app, &context).unwrap(),
    );
    for path in [
        "Sources/BernGenerated.swift",
        "Sources17/BernGenerated.swift",
    ] {
        let generated = std::fs::read_to_string(context.output_dir.join(path)).unwrap();
        assert_repeat_codegen(&generated);
    }
    for path in ["Sources/BernStyle.swift", "Sources17/BernStyle.swift"] {
        let style = std::fs::read_to_string(context.output_dir.join(path)).unwrap();
        for expected in [
            "struct BernRepeatTrigger<Content: View>: View",
            "BernIOSRepeatAnchorView",
            "BernIOSRepeatWindowHost",
            "isRepeatSuppressed(at: point, hitView: hitView, in: window)",
            "isContextMenuSuppressed(at: point, hitView: hitView, in: window)",
            "isHostingRootView(",
            "if let visualOrder = compareVisualOrder(hitView, anchor, in: window), visualOrder < 0",
            "override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool",
        ] {
            assert!(style.contains(expected), "{path} lacks `{expected}`");
        }
    }
    support::check_ios(&root, &context.output_dir);
}

#[test]
fn repeat_buttons_type_check_for_macos_tvos_and_watchos() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/repeat-button-project-apple"));

    // macOS
    let macos_ctx = build_context(
        &config,
        &compiled,
        "macos",
        &build_root.join("bern-test/repeat-button-macos"),
    );
    let macos_app = compiled.app.on_platform(&macos_ctx.target.platform);
    assert!(
        SwiftUiMacos
            .check(&macos_app, &macos_ctx.target)
            .iter()
            .all(|problem| !problem.is_error())
    );
    write(
        &macos_ctx.output_dir,
        &SwiftUiMacos.generate(&macos_app, &macos_ctx).unwrap(),
    );
    assert_repeat_codegen(
        &std::fs::read_to_string(macos_ctx.output_dir.join("Sources/BernGenerated.swift")).unwrap(),
    );
    typecheck(
        &root,
        &macos_ctx.output_dir,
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

    // tvOS
    let tvos_ctx = build_context(
        &config,
        &compiled,
        "tvos",
        &build_root.join("bern-test/repeat-button-tvos"),
    );
    let tvos_app = compiled.app.on_platform(&tvos_ctx.target.platform);
    assert!(
        SwiftUiTvos
            .check(&tvos_app, &tvos_ctx.target)
            .iter()
            .all(|problem| !problem.is_error())
    );
    write(
        &tvos_ctx.output_dir,
        &SwiftUiTvos.generate(&tvos_app, &tvos_ctx).unwrap(),
    );
    assert_repeat_codegen(
        &std::fs::read_to_string(tvos_ctx.output_dir.join("Sources/BernGenerated.swift")).unwrap(),
    );
    typecheck(
        &root,
        &tvos_ctx.output_dir,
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

    // watchOS
    let watchos_ctx = build_context(
        &config,
        &compiled,
        "watchos",
        &build_root.join("bern-test/repeat-button-watchos"),
    );
    let watchos_app = compiled.app.on_platform(&watchos_ctx.target.platform);
    assert!(
        SwiftUiWatchos
            .check(&watchos_app, &watchos_ctx.target)
            .iter()
            .all(|problem| !problem.is_error())
    );
    write(
        &watchos_ctx.output_dir,
        &SwiftUiWatchos.generate(&watchos_app, &watchos_ctx).unwrap(),
    );
    assert_repeat_codegen(
        &std::fs::read_to_string(watchos_ctx.output_dir.join("Sources/BernGenerated.swift"))
            .unwrap(),
    );
    typecheck(
        &root,
        &watchos_ctx.output_dir,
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
