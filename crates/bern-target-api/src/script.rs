//! Build-time selection and shared sources of the JavaScript host.
use crate::BuildContext;

pub fn dependency(context: &BuildContext) -> String {
    let Some(backend) = context.target.javascript_backend() else {
        return String::new();
    };
    format!(
        "bern-script = {{ {}, features = [{}] }}\n",
        context.framework.dependency("bern-script"),
        if backend == "quickjs" {
            "\"quickjs\""
        } else {
            ""
        }
    )
}

pub fn webview(_context: &BuildContext) -> bool {
    false
}

pub const RUNTIME: &str = bern_script::HOST_RUNTIME;

/// Identity inputs of the Windows script host (`quickjs` runs in Rust/C, so no C++
/// WebView2 bridge is injected).
pub const WINDOWS_SOURCES: [&str; 1] = [include_str!("script.rs")];

/// Add only the selected host to generated sources and dependencies.
pub fn configure(files: &mut [crate::GeneratedFile], context: &BuildContext) {
    let Some(backend) = context.target.javascript_backend() else {
        return;
    };
    let web_ui =
        context.target.platform == "browser" && context.target.web_mode.as_deref() == Some("ui");
    for file in files {
        let path = file.path.to_string_lossy();
        if path.ends_with("Cargo.toml") {
            if file
                .path
                .ends_with(std::path::Path::new("tools/Cargo.toml"))
                || file
                    .path
                    .ends_with(std::path::Path::new("control/Cargo.toml"))
            {
                continue;
            }
            if web_ui && !file.path.ends_with(std::path::Path::new("host/Cargo.toml")) {
                continue;
            }
            let source = String::from_utf8_lossy(&file.contents);
            file.contents = source
                .replacen(
                    "[dependencies]\n",
                    &format!("[dependencies]\n{}", dependency(context)),
                    1,
                )
                .into_bytes();
        } else if backend == "browser" && path.ends_with("bern.js") {
            let mut source = String::from_utf8_lossy(&file.contents).into_owned();
            source = source.replace(
                "  start(fingerprint, resources) {",
                "  start(fingerprint, resources) {\n    this.stopScripts = startScriptHost(this);",
            );
            source = source.replace(
                "      throw new Error(message);",
                "      this.stopScripts?.();\n      throw new Error(message);",
            );
            source.push_str(include_str!("../templates/script/host.js"));
            file.contents = source.into_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Framework, GeneratedFile, TargetConfig};
    use std::path::PathBuf;

    #[test]
    fn configure_skips_protocol_only_cli_manifests() {
        let context = BuildContext {
            project_dir: PathBuf::from("/tmp/app"),
            workspace_dir: PathBuf::from("/tmp/app"),
            output_dir: PathBuf::from("/tmp/app/out"),
            target: TargetConfig {
                platform: "windows".into(),
                javascript: true,
                ..TargetConfig::default()
            },
            protocol_package: "app-protocol".into(),
            protocol_path: PathBuf::from("/tmp/app/protocol"),
            protocol_module: "app_protocol::app".into(),
            engine_package: "app-core".into(),
            engine_path: PathBuf::from("/tmp/app/core"),
            engine_type: "app_core::Engine".into(),
            modules: Vec::new(),
            framework: Framework::Path(PathBuf::from("/tmp/bern/crates")),
            release: true,
        };
        let manifest =
            "[package]\nname = \"x\"\n\n[dependencies]\napp-protocol = { path = \"p\" }\n";
        let mut files = vec![
            GeneratedFile::text("glue/Cargo.toml", manifest),
            GeneratedFile::text("tools/Cargo.toml", manifest),
            GeneratedFile::text("glue/control/Cargo.toml", manifest),
        ];
        configure(&mut files, &context);
        let glue = std::str::from_utf8(&files[0].contents).unwrap();
        let tools = std::str::from_utf8(&files[1].contents).unwrap();
        let control = std::str::from_utf8(&files[2].contents).unwrap();
        assert!(glue.contains("bern-script"), "{glue}");
        assert!(!tools.contains("bern-script"), "{tools}");
        assert!(!control.contains("bern-script"), "{control}");
    }
}
