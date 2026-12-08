//! The WebUI's engine host starts an engine that keeps its settings and data,
//! as a native host's does.

use bern_backend_web::WebBrowser;
use bern_target_api::{BuildContext, EjectEngine, EjectOptions, Framework, GeneratedFile, Target};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile_planner_web_ui(
    javascript: bool,
    page_only: bool,
) -> (bern_compiler::Compiled, BuildContext) {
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
    let mut target = config
        .targets
        .iter()
        .find(|target| target.web_mode.as_deref() == Some("ui"))
        .unwrap()
        .clone();
    target.javascript = javascript;
    target.page_only = page_only;
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/web-ui-host"),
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
    (compiled, context)
}

fn file_text(files: &[GeneratedFile], path: &str) -> String {
    let file = files
        .iter()
        .find(|file| file.path == Path::new(path))
        .unwrap_or_else(|| panic!("missing generated file `{path}`"));
    String::from_utf8_lossy(&file.contents).into_owned()
}

#[test]
fn the_host_installs_the_applications_folders() {
    let (compiled, context) = compile_planner_web_ui(false, false);
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let host = file_text(&files, "glue/host/src/host.rs");
    let installed = format!(
        "Store::install_application({:?})",
        compiled.app.app.bundle_id
    );
    assert!(host.contains(&installed), "{host}");
}

#[test]
fn web_ui_javascript_configures_only_the_native_host() {
    let (compiled, context) = compile_planner_web_ui(true, false);

    // 1. Standard generate(): host gets quickjs, page WASM crate and bern.js do not.
    let files = WebBrowser.generate(&compiled.app, &context).unwrap();
    let host_cargo = file_text(&files, "glue/host/Cargo.toml");
    assert!(host_cargo.contains("bern-script"), "{host_cargo}");
    assert!(
        host_cargo.contains(r#"features = ["quickjs"]"#),
        "{host_cargo}"
    );

    let host_rs = file_text(&files, "glue/host/src/host.rs");
    assert!(
        host_rs.contains("bern_adapter_cli::script::install_host("),
        "{host_rs}"
    );

    let page_cargo = file_text(&files, "glue/page/Cargo.toml");
    assert!(!page_cargo.contains("bern-script"), "{page_cargo}");

    let bern_js = file_text(&files, "bern.js");
    assert!(!bern_js.contains("startScriptHost"), "{bern_js}");

    // 2. Eject (Source): rust/host gets quickjs; rust/page and runtime/bern.js do not.
    let source_eject = WebBrowser
        .eject(
            &compiled.app,
            &context,
            &EjectOptions {
                engine: EjectEngine::Source,
                with_cli: true,
                release: false,
                staging_dir: context.output_dir.join("staging-source"),
            },
        )
        .unwrap();
    let ejected_host_cargo = file_text(&source_eject.files, "rust/host/Cargo.toml");
    assert!(
        ejected_host_cargo.contains("bern-script"),
        "{ejected_host_cargo}"
    );
    assert!(
        ejected_host_cargo.contains(r#"features = ["quickjs"]"#),
        "{ejected_host_cargo}"
    );
    let ejected_page_cargo = file_text(&source_eject.files, "rust/page/Cargo.toml");
    assert!(
        !ejected_page_cargo.contains("bern-script"),
        "{ejected_page_cargo}"
    );
    let ejected_bern_js = file_text(&source_eject.files, "runtime/bern.js");
    assert!(
        !ejected_bern_js.contains("startScriptHost"),
        "{ejected_bern_js}"
    );

    // 3. Eject (Prebuilt): staging page/Cargo.toml and runtime/bern.js stay script-free.
    let prebuilt_eject = WebBrowser
        .eject(
            &compiled.app,
            &context,
            &EjectOptions {
                engine: EjectEngine::Prebuilt,
                with_cli: true,
                release: false,
                staging_dir: context.output_dir.join("staging-prebuilt"),
            },
        )
        .unwrap();
    let prebuilt_page_cargo = file_text(&prebuilt_eject.prebuilt_staging, "page/Cargo.toml");
    assert!(
        !prebuilt_page_cargo.contains("bern-script"),
        "{prebuilt_page_cargo}"
    );
    let prebuilt_bern_js = file_text(&prebuilt_eject.files, "runtime/bern.js");
    assert!(
        !prebuilt_bern_js.contains("startScriptHost"),
        "{prebuilt_bern_js}"
    );

    // 4. Embedded WebUI (page_only = true): generates cleanly without injecting bern-script into page.
    let (embedded_compiled, embedded_context) = compile_planner_web_ui(true, true);
    let embedded_files = WebBrowser
        .generate(&embedded_compiled.app, &embedded_context)
        .unwrap();
    let embedded_page_cargo = file_text(&embedded_files, "glue/page/Cargo.toml");
    assert!(
        !embedded_page_cargo.contains("bern-script"),
        "{embedded_page_cargo}"
    );
    let embedded_bern_js = file_text(&embedded_files, "bern.js");
    assert!(
        !embedded_bern_js.contains("startScriptHost"),
        "{embedded_bern_js}"
    );
}
