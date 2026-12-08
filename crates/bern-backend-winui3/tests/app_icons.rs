//! Icons `WindowSet(icon:)` switches to, as this target ships them.

use bern_backend_winui3::WinUi3Windows;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// The gallery choosing its icon by its accent enum: every variant names
/// an alternate icon, a 1024-pixel PNG for every platform.
fn gallery_with_alternates(art: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
    let mut compiled =
        bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let _ = std::fs::remove_dir_all(art);
    std::fs::create_dir_all(art).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&1024u32.to_be_bytes());
    png.extend_from_slice(&1024u32.to_be_bytes());
    std::fs::write(art.join("alt.png"), png).unwrap();
    compiled.app.windows.icon = compiled.app.windows.accent.clone();
    let picture = art.join("alt.png").display().to_string();
    for (variant, _) in bern_target_api::icon::choices(&compiled.app) {
        compiled.app.app.alternate_icons.insert(
            bern_target_api::icon::alternate_name(&variant),
            [("default".to_string(), picture.clone())].into(),
        );
    }
    (config, compiled)
}

fn context(
    config: &bern_compiler::Config,
    compiled: &bern_compiler::Compiled,
    target: &str,
    output: &Path,
) -> BuildContext {
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.to_path_buf(),
        target: config
            .targets
            .iter()
            .find(|candidate| candidate.name == target)
            .unwrap()
            .clone(),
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

fn has(files: &[bern_target_api::GeneratedFile], suffix: &str) -> bool {
    files.iter().any(|file| {
        file.path
            .to_string_lossy()
            .replace('\\', "/")
            .ends_with(suffix)
    })
}

/// Each icon is an `.ico` beside the executable; the windows load the
/// chosen one.
#[test]
fn alternate_icons_are_icos_beside_the_executable() {
    let root = workspace();
    let art = root.join("target/bern-test/winui3-alternate-icons");
    let (config, compiled) = gallery_with_alternates(&art);
    let output = root.join("target/bern-test/winui3-alternate-icons-out");
    let files = WinUi3Windows
        .generate(
            &compiled.app,
            &context(&config, &compiled, "windows", &output),
        )
        .unwrap();
    assert!(has(&files, "app-neon.ico"));
    let sources: String = files
        .iter()
        .filter(|file| {
            file.path.extension().is_some_and(|extension| {
                extension == "cpp" || extension == "h" || extension == "inl"
            })
        })
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .collect();
    assert!(
        sources.contains("static std::wstring ThemeIcon(Ctx const& c)"),
        "ThemeIcon"
    );
    assert!(
        sources.contains("return L\"app-crimson.ico\";"),
        "app-crimson"
    );
    assert!(sources.contains("w.icon = ThemeIcon;"), "w.icon");
    let _ = std::fs::remove_dir_all(&art);
}

/// Optional `[app.icon.dark]` emits `app-dark.ico` and resource 4 in `app.rc`.
#[test]
fn dark_app_icon_emits_resource_four() {
    let root = workspace();
    let art = root.join("target/bern-test/winui3-dark-app-icon");
    let _ = std::fs::remove_dir_all(&art);
    std::fs::create_dir_all(&art).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    png.extend_from_slice(&1024u32.to_be_bytes());
    png.extend_from_slice(&1024u32.to_be_bytes());
    std::fs::write(art.join("dark.png"), png).unwrap();
    let config = bern_compiler::config::load(&root.join("examples/gallery/Bern.toml")).unwrap();
    let mut compiled =
        bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    compiled.app.app.dark_icon = Some(art.join("dark.png").display().to_string());
    let output = root.join("target/bern-test/winui3-dark-app-icon-out");
    let files = WinUi3Windows
        .generate(
            &compiled.app,
            &context(&config, &compiled, "windows", &output),
        )
        .unwrap();
    assert!(has(&files, "app/app-dark.ico"));
    let rc = files
        .iter()
        .find(|file| file.path == Path::new("app/app.rc"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    assert!(rc.contains("4 ICON \"app-dark.ico\""), "{rc}");
    let _ = std::fs::remove_dir_all(&art);
}
