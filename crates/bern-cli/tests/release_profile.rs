//! Every crate a target generates builds its releases with one code
//! generation unit and link-time optimization. Unix and Web targets strip
//! their symbol table; Windows targets keep a standard PE Debug Directory
//! pointing at an external `.pdb` (never shipped in the bundle) and avoid
//! `opt-level = "z"` / `panic = "abort"` on the CLI binary so security
//! scanners do not mistake small native utilities for packed stubs.

use bern_target_api::{BuildContext, Framework, Target};
use std::path::Path;

#[test]
fn every_generated_crate_optimizes_its_releases_across_crates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let targets: Vec<(&str, Box<dyn Target>)> = vec![
        ("macos", Box::new(bern_backend_swiftui::SwiftUiMacos)),
        ("ios", Box::new(bern_backend_swiftui::SwiftUiIos)),
        ("android", Box::new(bern_backend_compose::ComposeAndroid)),
        ("linux", Box::new(bern_backend_gtk::GtkLinux)),
        ("linux_qt", Box::new(bern_backend_qt::QtLinux)),
        ("windows", Box::new(bern_backend_winui3::WinUi3Windows)),
        ("gpui_macos", Box::new(bern_backend_gpui::Gpui::MACOS)),
        ("gpui_windows", Box::new(bern_backend_gpui::Gpui::WINDOWS)),
        ("web_app", Box::new(bern_backend_web::WebBrowser)),
        ("web_ui", Box::new(bern_backend_web::WebBrowser)),
    ];
    let mut manifests = Vec::new();
    for (name, target) in targets {
        let mut target_config = config
            .targets
            .iter()
            .find(|target| target.name == name)
            .cloned()
            .unwrap_or_else(|| {
                let (base, ui) = match name {
                    "linux_qt" => ("linux", "qt"),
                    "gpui_macos" => ("macos", "gpui"),
                    "gpui_windows" => ("windows", "gpui"),
                    other => panic!("unexpected synthetic target {other}"),
                };
                let mut gpui = config
                    .targets
                    .iter()
                    .find(|target| target.name == base)
                    .unwrap()
                    .clone();
                gpui.name = name.into();
                gpui.ui = Some(ui.into());
                gpui
            });
        if name == "web_app" && !target_config.channels.iter().any(|c| c == "ipc") {
            target_config.channels.push("ipc".into());
        }
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: root.join("target/bern-test/release-profile").join(name),
            target: target_config,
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
        let is_windows = matches!(name, "windows" | "gpui_windows");
        for file in target.generate(&compiled.app, &context).unwrap() {
            assert!(
                !file.path.ends_with("src/mcp.rs"),
                "{name}: {:?}",
                file.path
            );
            if !file.path.ends_with("Cargo.toml") {
                continue;
            }
            let shown = format!("{name}: {}", file.path.display());
            let manifest: toml::Table =
                toml::from_str(std::str::from_utf8(&file.contents).unwrap()).unwrap();
            assert!(
                manifest["dependencies"].get("bern-adapter-mcp").is_none(),
                "{shown}"
            );
            if let Some(bins) = manifest.get("bin").and_then(toml::Value::as_array) {
                assert!(
                    bins.iter()
                        .all(|bin| !bin["name"].as_str().unwrap().ends_with("-mcp")),
                    "{shown}"
                );
            }
            let release = &manifest["profile"]["release"];
            assert_eq!(release["lto"].as_bool(), Some(true), "{shown}");
            assert_eq!(release["codegen-units"].as_integer(), Some(1), "{shown}");
            if is_windows {
                assert_eq!(release["strip"].as_str(), Some("none"), "{shown}");
                assert_eq!(
                    release["debug"].as_str(),
                    Some("line-tables-only"),
                    "{shown}"
                );
                assert_eq!(
                    release["split-debuginfo"].as_str(),
                    Some("packed"),
                    "{shown}"
                );
                if file.path == Path::new("tools/Cargo.toml") {
                    assert_eq!(release["opt-level"].as_integer(), Some(3), "{shown}");
                    assert_eq!(release["panic"].as_str(), Some("unwind"), "{shown}");
                }
            } else {
                assert_eq!(release["strip"].as_bool(), Some(true), "{shown}");
                if file.path == Path::new("tools/Cargo.toml")
                    || file.path == Path::new("glue/control/Cargo.toml")
                {
                    assert_eq!(release["opt-level"].as_str(), Some("z"), "{shown}");
                    assert_eq!(release["panic"].as_str(), Some("abort"), "{shown}");
                }
            }
            manifests.push(shown);
        }
    }
    // Every platform builds its command line as a protocol-only `tools/` crate
    // beside the engine crate.
    assert_eq!(
        manifests,
        [
            "macos: glue/Cargo.toml",
            "macos: tools/Cargo.toml",
            "ios: glue/Cargo.toml",
            "ios: tools/Cargo.toml",
            "android: glue/Cargo.toml",
            "android: tools/Cargo.toml",
            "linux: app/Cargo.toml",
            "linux: tools/Cargo.toml",
            "linux_qt: glue/Cargo.toml",
            "linux_qt: tools/Cargo.toml",
            "windows: glue/Cargo.toml",
            "windows: tools/Cargo.toml",
            "gpui_macos: app/Cargo.toml",
            "gpui_macos: tools/Cargo.toml",
            "gpui_windows: app/Cargo.toml",
            "gpui_windows: tools/Cargo.toml",
            "web_app: glue/page/Cargo.toml",
            "web_app: glue/control/Cargo.toml",
            "web_ui: glue/page/Cargo.toml",
            "web_ui: glue/host/Cargo.toml",
        ]
    );
}

#[test]
fn gpui_md3e_generated_crates_optimize_releases() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let targets: Vec<(&str, &str, Box<dyn Target>)> = vec![
        (
            "gpui_md3e_macos",
            "macos",
            Box::new(bern_backend_gpui::Gpui::MD3E_MACOS),
        ),
        (
            "gpui_md3e_windows",
            "windows",
            Box::new(bern_backend_gpui::Gpui::MD3E_WINDOWS),
        ),
        (
            "gpui_md3e_linux",
            "linux",
            Box::new(bern_backend_gpui::Gpui::MD3E_LINUX),
        ),
    ];
    for (name, base, target) in targets {
        let mut target_config = config
            .targets
            .iter()
            .find(|t| t.name == base)
            .unwrap()
            .clone();
        target_config.name = name.into();
        target_config.ui = Some("gpui-md3e".into());
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: root.join("target/bern-test/release-profile").join(name),
            target: target_config,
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
        let is_windows = base == "windows";
        let mut saw_app = false;
        for file in target.generate(&compiled.app, &context).unwrap() {
            if !file.path.ends_with("Cargo.toml") {
                continue;
            }
            let raw = std::str::from_utf8(&file.contents).unwrap();
            let manifest: toml::Table = toml::from_str(raw).unwrap();
            let release = &manifest["profile"]["release"];
            assert_eq!(release["lto"].as_bool(), Some(true), "{name}");
            assert_eq!(release["codegen-units"].as_integer(), Some(1), "{name}");
            if file.path == Path::new("app/Cargo.toml") {
                saw_app = true;
                let features = manifest["dependencies"]["bern-gpui"]["features"]
                    .as_array()
                    .unwrap();
                assert!(features.iter().any(|f| f.as_str() == Some(base)), "{raw}");
                assert!(
                    manifest["dependencies"].get("bern-gpui-md3e").is_some(),
                    "{raw}"
                );
            }
            if is_windows {
                assert_eq!(release["strip"].as_str(), Some("none"), "{name}");
            } else {
                assert_eq!(release["strip"].as_bool(), Some(true), "{name}");
            }
        }
        assert!(saw_app, "{name}: missing app/Cargo.toml");
    }
}
