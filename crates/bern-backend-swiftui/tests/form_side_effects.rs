//! Non-visual side-effect nodes (`Watch`, `Timer`, `Shortcut`) must not emit
//! zero-size child views inside SwiftUI `Form`, `Section`, `VStack`/`HStack`,
//! or structural `if` branches: SwiftUI's grouped `Form` turns any non-empty
//! direct child into an empty rounded card, `Section` turns it into an empty
//! row with a divider, and stacks add phantom spacing around it.
//!
//! At the same time, lifting side effects must never wrap multi-child or
//! conditionally-empty siblings in `SwiftUI.Group { ... }.onChange(...)`,
//! which would either fire N times or drop callbacks when the branch is empty.

#[cfg(target_os = "macos")]
use bern_backend_swiftui::MINIMUM_MACOS;
use bern_backend_swiftui::SwiftUiMacos;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};
#[cfg(target_os = "macos")]
use std::process::Command;

#[cfg(target_os = "macos")]
#[path = "support/cache.rs"]
mod cache;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "prefs", version = 1)]
pub mod prefs {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub rev: i64,
        pub show_extra: bool,
        pub show_inner: bool,
        pub on: bool,
        pub tick_enabled: bool,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
        fn set_on(&mut self, on: bool) -> Result<(), CommandError>;
    }
}
"#;

const UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn extra_sections(app: prefs::Client) -> impl View {
    ui! {
        if app.show_extra {
            Watch(value: app.rev) => app.ping()
            Section(title: tr! { "en" => "Sub A" }) {
                Text(content: tr! { "en" => "Row A" })
            }
            Section(title: tr! { "en" => "Sub B" }) {
                Text(content: tr! { "en" => "Row B" })
            }
        }
    }
}

#[component]
pub fn standalone_section(app: prefs::Client) -> impl View {
    ui! {
        Section(title: tr! { "en" => "Standalone" }) {
            Watch(value: app.rev) => app.ping()
            Timer(interval: 5.0, enabled: app.tick_enabled) => app.ping()
            Switch(id: standalone_on, label: tr! { "en" => "Standalone On" }, checked: app.on) => app.set_on(app.on)
        }
    }
}

#[component]
pub fn app(app: prefs::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Settings" }, initial: open, width: 560) {
                Form {
                    Watch(value: app.rev) => app.ping()
                    Section(style: plain) {
                        Text(content: tr! { "en" => "Heading" })
                    }
                    Section(title: tr! { "en" => "General" }) {
                        Watch(value: app.rev) => app.ping()
                        Timer(interval: 5.0, enabled: app.tick_enabled) => app.ping()
                        Switch(id: on, label: tr! { "en" => "On" }, checked: app.on) => app.set_on(app.on)
                    }
                    if app.show_extra {
                        Watch(value: app.rev) => app.ping()
                        if app.show_inner {
                            Section(title: tr! { "en" => "Nested" }) {
                                Column(gap: 10) {
                                    Watch(value: app.rev) => app.ping()
                                    Text(content: tr! { "en" => "Details" })
                                }
                            }
                        }
                    }
                    extra_sections(app: app)
                    standalone_section(app: app)
                }
            }
        }
    }
}
"#;

fn generate_macos_project(dir: &Path, output: &Path) -> String {
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(output);
    for (package, source) in [
        ("prefs-protocol", PROTOCOL),
        ("prefs-ui", UI),
        ("prefs-core", ""),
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
id = "prefs"
bundle_id = "dev.bern.prefs.effects"
version = "0.1.0"
name = { "en" = "Prefs" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "prefs-protocol"
source = "prefs-protocol/src/lib.rs"

[engine]
package = "prefs-core"
type = "prefs_core::Engine"

[ui]
package = "prefs-ui"
sources = ["prefs-ui/src/lib.rs"]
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
    let root = workspace();
    let target = config
        .targets
        .iter()
        .find(|target| target.name == "macos")
        .unwrap()
        .clone();
    let ctx = BuildContext {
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
    };
    let app = compiled.app.on_platform("macos");
    for file in SwiftUiMacos.generate(&app, &ctx).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    std::fs::read_to_string(output.join("Sources/BernGenerated.swift")).unwrap()
}

#[test]
fn side_effects_are_lifted_without_empty_rows_or_group_modifier_fanout() {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"));
    let project_dir = target.join("bern-test/form-side-effects-project");
    let output_dir = target.join("bern-test/form-side-effects-macos");
    let swift = generate_macos_project(&project_dir, &output_dir);

    // 1. Form leading Watch must not break `heading: true` detection for plain opening Section.
    assert!(
        swift.contains(".bernFormLayout(gap: nil, rowHeight: nil, heading: true)"),
        "leading Watch in Form must not prevent heading: true detection:\n{swift}"
    );

    // 2. Inside SwiftUI.Form body: zero direct BernWatch/BernTimer children,
    //    and no SwiftUI.Group modifier wrapper.
    let (_, after_form_open) = swift.split_once("SwiftUI.Form {").unwrap();
    let (form_body, after_form_close) = after_form_open.split_once(".formStyle(.grouped)").unwrap();
    assert!(
        {
            let lines: Vec<&str> = form_body.lines().map(str::trim).collect();
            lines.iter().enumerate().all(|(i, line)| {
                !line.starts_with("BernWatch(") || (i > 0 && lines[i - 1] == ".background {")
            })
        },
        "BernWatch must never be emitted as a direct child view inside Form/Section/VStack:\n{form_body}"
    );
    assert!(
        !form_body.contains("BernTimer("),
        "BernTimer must not be emitted as a child view inside Form/Section:\n{form_body}"
    );
    assert!(
        !form_body.contains("SwiftUI.Group {"),
        "Form branches must not wrap sibling views in SwiftUI.Group to host modifiers:\n{form_body}"
    );

    // 3. Form's direct Watch, General Section's Watch/Timer, and conditional Watch
    //    (even when paired with an inner `if app.show_inner` that may be empty)
    //    are all mirrored cleanly into Form's `.background { ... }`.
    assert!(
        after_form_close.contains(".background {")
            && after_form_close.contains("BernWatch(value: bernEngine.rev)")
            && after_form_close
                .contains("BernTimer(interval: 5.0, enabled: bernEngine.tickEnabled)")
            && after_form_close.contains("if bernEngine.showExtra {"),
        "Form must hoist direct, section, and conditional side effects into .background:\n{after_form_close}"
    );

    // 4. Multi-section sub-component (`extra_sections`) attaches `.onChange` to ONE
    //    concrete host Section, never wrapping both sections in `SwiftUI.Group`.
    let extra_start = swift.find("struct AppView_extra_sections: View").unwrap();
    let extra_slice =
        &swift[extra_start..extra_start + swift[extra_start..].find("\n}\n").unwrap()];
    assert!(
        !extra_slice.contains("BernWatch(") && !extra_slice.contains("SwiftUI.Group {"),
        "extra_sections must attach Watch to one concrete Section without SwiftUI.Group:\n{extra_slice}"
    );
    assert_eq!(
        extra_slice
            .matches(".onChange(of: bernEngine.rev, initial: true)")
            .count(),
        1,
        "extra_sections must attach exactly one .onChange modifier:\n{extra_slice}"
    );

    // 5. Standalone Section sub-component attaches Watch/Timer as Section modifiers.
    let standalone_start = swift
        .find("struct AppView_standalone_section: View")
        .unwrap();
    let standalone_slice = &swift
        [standalone_start..standalone_start + swift[standalone_start..].find("\n}\n").unwrap()];
    assert!(
        !standalone_slice.contains("BernWatch(") && !standalone_slice.contains("BernTimer("),
        "standalone_section must not emit zero-size child views inside Section:\n{standalone_slice}"
    );
    assert!(
        standalone_slice.contains(".onChange(of: bernEngine.rev, initial: true)")
            && standalone_slice.contains(
                ".modifier(BernTimerModifier(interval: 5.0, enabled: bernEngine.tickEnabled)"
            ),
        "standalone_section must attach Watch and Timer modifiers to Section:\n{standalone_slice}"
    );

    // 6. Typecheck the generated macOS sources against Bern templates on macOS.
    #[cfg(target_os = "macos")]
    {
        let Some(sdk) = Command::new("xcrun")
            .args(["--sdk", "macosx", "--show-sdk-path"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        else {
            return;
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let sources = output_dir.join("Sources");
        let output = Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
                "-sdk",
            ])
            .arg(sdk)
            .arg("-target")
            .arg(format!("{arch}-apple-macos{MINIMUM_MACOS}"))
            .arg("-module-cache-path")
            .arg(cache::module_cache(&workspace()))
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .arg(sources.join("BernGenerated.swift"))
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "generated Form/Section side-effect SwiftUI code failed typecheck:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
