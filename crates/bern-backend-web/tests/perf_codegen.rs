use bern_backend_web::WebBrowser;
use bern_target_api::{BuildContext, Framework, GeneratedFile, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn file_text(files: &[GeneratedFile], path: &str) -> String {
    let file = files
        .iter()
        .find(|file| file.path == Path::new(path))
        .unwrap_or_else(|| panic!("missing generated file `{path}`"));
    String::from_utf8_lossy(&file.contents).into_owned()
}

#[test]
fn planner_web_app_generates_valid_js_and_size_optimized_wasm_profile() {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/planner/Bern.toml")).unwrap();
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
        .find(|target| target.web_mode.as_deref() == Some("app"))
        .or_else(|| {
            config
                .targets
                .iter()
                .find(|target| target.web_mode.is_some())
        })
        .unwrap()
        .clone();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-perf-codegen"),
        target,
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

    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let page_cargo = file_text(&files, "glue/page/Cargo.toml");
    assert!(page_cargo.contains("opt-level = \"s\""), "{page_cargo}");
    assert!(page_cargo.contains("panic = \"abort\""), "{page_cargo}");

    let app_js = file_text(&files, "app.js");
    let check_path =
        std::env::temp_dir().join(format!("bern-web-planner-check-{}.mjs", std::process::id()));
    std::fs::write(&check_path, &app_js).unwrap();
    let output = Command::new("node")
        .args(["--check"])
        .arg(&check_path)
        .output()
        .expect("node --check");
    let _ = std::fs::remove_file(&check_path);
    assert!(
        output.status.success(),
        "node --check failed for generated app.js:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
