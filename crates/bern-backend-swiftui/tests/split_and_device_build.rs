//! Unit tests covering split Swift file generation, incremental Debug and
//! parallel WMO Release `swiftc` build plans, multi-file iOS 16 observation
//! rewriting, direct device `package()` staging without simulator prerequisite,
//! and `--device` physical-device `plan_with` / `generate_with` behavior.

use bern_backend_swiftui::{SwiftUiIos, SwiftUiMacos, SwiftUiTvos, SwiftUiWatchos};
use bern_target_api::{BuildContext, BuildPlan, BuildStep, Framework, Signing, Target};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile(manifest: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let config = bern_compiler::config::load(manifest).unwrap();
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
    target_name: &str,
    output: &Path,
    release: bool,
) -> BuildContext {
    let root = workspace();
    let target = config
        .targets
        .iter()
        .find(|target| target.name == target_name)
        .unwrap_or_else(|| panic!("project lacks target `{target_name}`"))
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
        release,
    }
}

fn test_root() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"))
        .join("bern-test/split-and-device")
}

#[test]
fn all_apple_targets_generate_split_swift_files_without_monolithic_generated_file() {
    let root = workspace();
    let (showcase_cfg, showcase_compiled) = compile(&root.join("examples/showcase/Bern.toml"));
    let (wear_cfg, wear_compiled) = compile(&root.join("examples/wearos/Bern.toml"));

    let cases: Vec<(
        &str,
        &dyn Target,
        &bern_compiler::Config,
        &bern_compiler::Compiled,
    )> = vec![
        ("macos", &SwiftUiMacos, &showcase_cfg, &showcase_compiled),
        ("ios", &SwiftUiIos, &showcase_cfg, &showcase_compiled),
        ("tvos", &SwiftUiTvos, &showcase_cfg, &showcase_compiled),
        ("watchos", &SwiftUiWatchos, &wear_cfg, &wear_compiled),
    ];

    for (name, backend, config, compiled) in cases {
        let output = test_root().join(format!("split-gen-{name}"));
        let ctx = build_context(config, compiled, name, &output, false);
        let app = compiled.app.on_platform(&ctx.target.platform);
        let files = backend.generate(&app, &ctx).unwrap();

        assert!(
            !files
                .iter()
                .any(|f| f.path == Path::new("Sources/BernGenerated.swift")),
            "{name}: must not emit monolithic Sources/BernGenerated.swift"
        );
        let split: Vec<String> = files
            .iter()
            .filter(|f| {
                f.path.starts_with("Sources/Generated")
                    && f.path.extension().and_then(|e| e.to_str()) == Some("swift")
            })
            .map(|f| f.path.to_string_lossy().replace('\\', "/"))
            .collect();
        assert!(
            split.len() >= 4,
            "{name}: expected multiple split Swift files under Sources/Generated/, got {split:?}"
        );
        for subdir in ["Models/", "Views/", "Windows/", "App/"] {
            assert!(
                split.iter().any(|p| p.contains(subdir)),
                "{name}: expected split file under Sources/Generated/{subdir}, got {split:?}"
            );
        }
    }

    // iOS `Both` and `Separate` modes must split every emitted front end too.
    for (mode, frontends, separate, secondary_dir) in [
        (
            "both",
            vec!["swiftui".into(), "swiftui-16".into()],
            false,
            "Sources17",
        ),
        (
            "separate",
            vec!["swiftui".into(), "swiftui-16".into()],
            true,
            "Sources16",
        ),
    ] {
        let output = test_root().join(format!("split-gen-ios-{mode}"));
        let mut ctx = build_context(&showcase_cfg, &showcase_compiled, "ios", &output, false);
        ctx.target.frontends = frontends;
        ctx.target.separate_packages = separate;
        let app = showcase_compiled.app.on_platform("ios");
        let files = SwiftUiIos.generate(&app, &ctx).unwrap();

        for dir in ["Sources", secondary_dir] {
            assert!(
                !files
                    .iter()
                    .any(|f| f.path == Path::new(dir).join("BernGenerated.swift")),
                "ios ({mode}): must not emit monolithic {dir}/BernGenerated.swift"
            );
            let count = files
                .iter()
                .filter(|f| {
                    f.path.starts_with(Path::new(dir).join("Generated"))
                        && f.path.extension().and_then(|e| e.to_str()) == Some("swift")
                })
                .count();
            assert!(
                count >= 4,
                "ios ({mode}): expected multiple split Swift files under {dir}/Generated/, got {count}"
            );
        }
    }
}

fn swiftc_steps(plan: &BuildPlan) -> Vec<(usize, &[String])> {
    plan.steps
        .iter()
        .enumerate()
        .filter_map(|(idx, step)| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.iter().any(|a| a == "swiftc") =>
            {
                Some((idx, args.as_slice()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn debug_and_release_plans_configure_incremental_split_and_wmo_parallel_swiftc() {
    let root = workspace();
    let (showcase_cfg, showcase_compiled) = compile(&root.join("examples/showcase/Bern.toml"));
    let (wear_cfg, wear_compiled) = compile(&root.join("examples/wearos/Bern.toml"));

    let cases: Vec<(
        &str,
        &dyn Target,
        &bern_compiler::Config,
        &bern_compiler::Compiled,
    )> = vec![
        ("macos", &SwiftUiMacos, &showcase_cfg, &showcase_compiled),
        ("ios", &SwiftUiIos, &showcase_cfg, &showcase_compiled),
        ("tvos", &SwiftUiTvos, &showcase_cfg, &showcase_compiled),
        ("watchos", &SwiftUiWatchos, &wear_cfg, &wear_compiled),
    ];

    for (name, backend, config, compiled) in cases {
        let output = test_root().join(format!("plan-{name}"));
        let debug_ctx = build_context(config, compiled, name, &output, false);
        let app = compiled.app.on_platform(&debug_ctx.target.platform);
        let debug_plan = backend.plan(&app, &debug_ctx).unwrap();

        // 1. Stale split-file pruning via BuildStep::Mirror on Sources/Generated.
        let generated_dir = output.join("Sources/Generated");
        let prune = debug_plan.steps.iter().find_map(|step| match step {
            BuildStep::Mirror { dir, files, keep } if dir == &generated_dir => Some((files, keep)),
            _ => None,
        });
        let (prune_files, prune_keep) = prune.unwrap_or_else(|| {
            panic!("{name}: Debug plan missing BuildStep::Mirror for Sources/Generated")
        });
        assert!(
            prune_files.is_empty(),
            "{name}: Sources/Generated prune mirror must not overwrite files (preserves mtime)"
        );
        assert!(
            prune_keep.len() >= 4,
            "{name}: Sources/Generated prune mirror must keep current split files, got {prune_keep:?}"
        );

        // 2. Output file map is written for incremental Debug builds.
        let map_write = debug_plan
            .steps
            .iter()
            .enumerate()
            .find_map(|(idx, step)| match step {
                BuildStep::Write { path, contents }
                    if path.file_name().and_then(|n| n.to_str())
                        == Some("output-file-map.json") =>
                {
                    Some((idx, path, contents))
                }
                _ => None,
            });
        let (map_idx, map_path, map_bytes) =
            map_write.unwrap_or_else(|| panic!("{name}: Debug plan missing output-file-map.json"));
        let map_json: serde_json::Value = serde_json::from_slice(map_bytes).unwrap();
        let map_obj = map_json.as_object().expect("output-file-map JSON object");
        assert!(
            map_obj
                .get("")
                .and_then(|v| v.get("swift-dependencies"))
                .is_some(),
            "{name}: output-file-map missing root swift-dependencies entry"
        );
        assert!(
            map_obj
                .keys()
                .any(|k| k.contains("Sources/Generated/") && k.ends_with(".swift")),
            "{name}: output-file-map missing split Swift file entries"
        );

        // 3. Debug swiftc uses incremental + output-file-map + emit-module-path + -j,
        //    and removes the old linked binary before running swiftc so Rust updates relink.
        let debug_swiftc = swiftc_steps(&debug_plan);
        assert!(
            !debug_swiftc.is_empty(),
            "{name}: missing Debug swiftc step"
        );
        let (swiftc_idx, args) = debug_swiftc[0];
        assert!(
            map_idx < swiftc_idx,
            "{name}: output-file-map.json must be written before swiftc runs"
        );
        assert!(args.iter().any(|a| a == "-incremental"), "{name}: {args:?}");
        assert!(
            args.windows(2)
                .any(|w| w[0] == "-output-file-map" && w[1] == map_path.display().to_string()),
            "{name}: {args:?}"
        );
        assert!(
            args.windows(2)
                .any(|w| w[0] == "-emit-module-path" && w[1].ends_with(".swiftmodule")),
            "{name}: {args:?}"
        );
        assert!(
            args.windows(2)
                .any(|w| w[0] == "-j" && w[1].parse::<usize>().is_ok_and(|n| n >= 1)),
            "{name}: {args:?}"
        );
        assert!(
            !args.iter().any(|a| a == "-whole-module-optimization"),
            "{name}: Debug must not enable -whole-module-optimization"
        );
        assert!(
            !args.iter().any(|a| a == "-Osize"),
            "{name}: Debug must not enable -Osize"
        );
        let out_pos = args.iter().position(|a| a == "-o").expect("-o flag");
        let output_binary = PathBuf::from(&args[out_pos + 1]);
        let remove_idx = debug_plan.steps.iter().position(
            |step| matches!(step, BuildStep::RemoveIfExists { path } if path == &output_binary),
        );
        assert!(
            remove_idx.is_some_and(|idx| idx < swiftc_idx),
            "{name}: Debug plan must remove previous output binary {} before swiftc to guarantee Rust relink",
            output_binary.display()
        );

        // 4. Release plan preserves -Osize -whole-module-optimization -Xlinker -dead_strip
        //    plus -num-threads, and omits -incremental and output-file-map.json.
        let release_ctx = build_context(config, compiled, name, &output, true);
        let release_plan = backend.plan(&app, &release_ctx).unwrap();
        assert!(
            !release_plan.steps.iter().any(|step| matches!(
                step,
                BuildStep::Write { path, .. }
                    if path.file_name().and_then(|n| n.to_str()) == Some("output-file-map.json")
            )),
            "{name}: Release plan must not write output-file-map.json"
        );
        let release_swiftc = swiftc_steps(&release_plan);
        assert!(
            !release_swiftc.is_empty(),
            "{name}: missing Release swiftc step"
        );
        for (_, rargs) in release_swiftc {
            assert!(rargs.iter().any(|a| a == "-Osize"), "{name}: {rargs:?}");
            assert!(
                rargs.iter().any(|a| a == "-whole-module-optimization"),
                "{name}: {rargs:?}"
            );
            assert!(
                rargs.windows(2).any(|w| w == ["-Xlinker", "-dead_strip"]),
                "{name}: {rargs:?}"
            );
            assert!(
                rargs
                    .windows(2)
                    .any(|w| w[0] == "-num-threads" && w[1].parse::<usize>().is_ok_and(|n| n >= 1)),
                "{name}: {rargs:?}"
            );
            assert!(
                !rargs.iter().any(|a| a == "-incremental"),
                "{name}: Release must not pass -incremental: {rargs:?}"
            );
            assert!(
                !rargs.iter().any(|a| a == "-output-file-map"),
                "{name}: Release must not pass -output-file-map: {rargs:?}"
            );
        }
    }
}

#[test]
fn ios16_multifile_rewrite_observes_engine_fields_in_component_views() {
    let dir = test_root().join("ios16-multifile-project");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "notes", version = 1)]
pub mod notes {
    use bern::prelude::*;

    #[state]
    pub struct State {
        #[content]
        pub heading: String,
        pub total: i64,
    }

    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use notes_protocol::notes;

#[component]
pub fn app(app: notes::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Notes" }, initial: open) {
                header_panel(app: app)
            }
        }
    }
}

#[component]
pub fn header_panel(app: notes::Client) -> impl View {
    ui! {
        Column(gap: 8) {
            Text(content: app.heading)
            Button(id: bump, label: tr! { "en" => "Bump" }) => app.bump()
        }
    }
}
"#;
    for (package, source) in [
        ("notes-protocol", protocol),
        ("notes-ui", ui),
        ("notes-core", ""),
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
id = "notes"
bundle_id = "dev.bern.notes.ios16"
version = "0.1.0"
name = { "en" = "Notes" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "notes-protocol"
source = "notes-protocol/src/lib.rs"

[engine]
package = "notes-core"
type = "notes_core::Engine"

[ui]
package = "notes-ui"
sources = ["notes-ui/src/lib.rs"]
root = "app"

[targets.ios]
platform = "ios"
"#,
    )
    .unwrap();
    let (config, compiled) = compile(&dir.join("Bern.toml"));
    let app = compiled.app.on_platform("ios");

    for (mode, frontends, separate, rewritten_dir) in [
        ("ios16", vec!["swiftui-16".into()], false, "Sources"),
        (
            "both",
            vec!["swiftui".into(), "swiftui-16".into()],
            false,
            "Sources",
        ),
        (
            "separate",
            vec!["swiftui".into(), "swiftui-16".into()],
            true,
            "Sources16",
        ),
    ] {
        let output = test_root().join(format!("ios16-multifile-{mode}"));
        let mut ctx = build_context(&config, &compiled, "ios", &output, false);
        ctx.target.frontends = frontends;
        ctx.target.separate_packages = separate;
        let files = SwiftUiIos.generate(&app, &ctx).unwrap();

        // Component view lives in its own split file under `<rewritten_dir>/Generated/Views/`.
        let views_prefix = Path::new(rewritten_dir).join("Generated/Views");
        let view_file = files
            .iter()
            .find(|f| {
                f.path.starts_with(&views_prefix)
                    && String::from_utf8_lossy(&f.contents)
                        .contains("struct AppView_header_panel: View")
            })
            .unwrap_or_else(|| {
                panic!(
                    "ios ({mode}): missing split component view file under {}",
                    views_prefix.display()
                )
            });
        let view_src = std::str::from_utf8(&view_file.contents).unwrap();
        assert!(
            view_src.contains("BernFieldObserver16("),
            "ios ({mode}): split component view must subscribe via BernFieldObserver16:\n{view_src}"
        );
        assert!(
            view_src.contains("BernEngine.shared"),
            "ios ({mode}): split component view must read BernEngine.shared:\n{view_src}"
        );
        assert!(
            !view_src.contains("@BernObject(BernEngine.self)"),
            "ios ({mode}): split component view must not degrade to @BernObject(BernEngine.self):\n{view_src}"
        );

        // Engine model in its own file emits field-level change signals.
        let models_prefix = Path::new(rewritten_dir).join("Generated/Models");
        let engine_file = files
            .iter()
            .find(|f| {
                f.path.starts_with(&models_prefix)
                    && String::from_utf8_lossy(&f.contents).contains("final class BernEngine")
            })
            .unwrap_or_else(|| {
                panic!(
                    "ios ({mode}): missing split BernEngine model file under {}",
                    models_prefix.display()
                )
            });
        let engine_src = std::str::from_utf8(&engine_file.contents).unwrap();
        assert!(
            engine_src.contains("BernEngineSignals16.send("),
            "ios ({mode}): split BernEngine file must broadcast per-field signals:\n{engine_src}"
        );
    }
}

#[test]
fn mobile_and_watch_packages_skip_simulator_plan_and_stage_device_bundles_directly() {
    let root = workspace();
    let (showcase_cfg, showcase_compiled) = compile(&root.join("examples/showcase/Bern.toml"));
    let (wear_cfg, wear_compiled) = compile(&root.join("examples/wearos/Bern.toml"));

    let mac_ctx = build_context(
        &showcase_cfg,
        &showcase_compiled,
        "macos",
        &test_root().join("pkg-macos"),
        true,
    );
    assert!(SwiftUiMacos.package_requires_plan(&mac_ctx));

    type PackageCase<'a> = (
        &'a str,
        &'a dyn Target,
        &'a bern_compiler::Config,
        &'a bern_compiler::Compiled,
        &'a str,
        &'a str,
        &'a str,
    );
    let cases: Vec<PackageCase<'_>> = vec![
        (
            "ios",
            &SwiftUiIos,
            &showcase_cfg,
            &showcase_compiled,
            "aarch64-apple-ios",
            "iphoneos",
            "iphonesimulator",
        ),
        (
            "tvos",
            &SwiftUiTvos,
            &showcase_cfg,
            &showcase_compiled,
            "aarch64-apple-tvos",
            "appletvos",
            "appletvsimulator",
        ),
        (
            "watchos",
            &SwiftUiWatchos,
            &wear_cfg,
            &wear_compiled,
            "aarch64-apple-watchos",
            "watchos",
            "watchsimulator",
        ),
    ];

    for (name, backend, config, compiled, device_triple, device_sdk, sim_sdk) in cases {
        let output = test_root().join(format!("pkg-{name}"));
        let ctx = build_context(config, compiled, name, &output, true);
        assert!(
            !backend.package_requires_plan(&ctx),
            "{name}: package_requires_plan() must return false"
        );
        let app = compiled.app.on_platform(&ctx.target.platform);
        let pkg = backend.package(&app, &ctx, &Signing::default()).unwrap();

        // Package directly mirrors Info.plist (and resources) into the staged device bundle.
        let has_plist_mirror = pkg.steps.iter().any(|step| match step {
            BuildStep::Mirror { files, .. } => files
                .iter()
                .any(|(_, dest)| dest == Path::new("Info.plist")),
            _ => false,
        });
        assert!(
            has_plist_mirror,
            "{name}: package() must directly mirror Info.plist into the staged bundle"
        );
        if !app.resources.is_empty() {
            let first_res = PathBuf::from(&app.resources[0].name);
            let has_resource_mirror = pkg.steps.iter().any(|step| match step {
                BuildStep::Mirror { files, .. } => files.iter().any(|(_, dest)| dest == &first_res),
                _ => false,
            });
            assert!(
                has_resource_mirror,
                "{name}: package() must directly mirror declared resources ({}) into the staged bundle",
                first_res.display()
            );
        }

        // Cargo targets device only; never builds simulator or Mac host CLI.
        let cargo_steps: Vec<&[String]> = pkg
            .steps
            .iter()
            .filter_map(|step| match step {
                BuildStep::Run { program, args, .. } if program == "cargo" => Some(args.as_slice()),
                _ => None,
            })
            .collect();
        assert!(!cargo_steps.is_empty(), "{name}: missing cargo build step");
        for args in &cargo_steps {
            assert!(
                args.windows(2).any(|w| w == ["--target", device_triple]),
                "{name}: package cargo step must target {device_triple}: {args:?}"
            );
            assert!(
                !args.iter().any(|a| a.contains("-sim")
                    || a.contains("darwin")
                    || a.contains("tools/Cargo.toml")),
                "{name}: package cargo step must not depend on simulator or host CLI: {args:?}"
            );
        }

        // Swift compilation targets the device SDK and never a simulator SDK.
        let swiftcs = swiftc_steps(&pkg);
        assert!(
            !swiftcs.is_empty(),
            "{name}: missing swiftc step in package()"
        );
        for (_, args) in swiftcs {
            assert!(
                args.windows(2).any(|w| w == ["--sdk", device_sdk]),
                "{name}: package swiftc must use --sdk {device_sdk}: {args:?}"
            );
            assert!(
                !args
                    .iter()
                    .any(|a| a.contains(sim_sdk) || a.contains("-simulator")),
                "{name}: package swiftc must not use simulator SDK: {args:?}"
            );
        }
    }
}

#[test]
fn ios_device_build_request_targets_physical_device_and_skips_host_cli_and_simulator() {
    let root = workspace();
    let (config, compiled) = compile(&root.join("examples/showcase/Bern.toml"));
    let output = test_root().join("ios-device-plan");
    let ctx = build_context(&config, &compiled, "ios", &output, false);
    let app = compiled.app.on_platform("ios");

    // Default (simulator) generate_with marks build.json as simulator.
    let sim_files = SwiftUiIos
        .generate_with(&app, &ctx.with_agent(None))
        .unwrap();
    let sim_manifest: serde_json::Value = serde_json::from_slice(
        &sim_files
            .iter()
            .find(|f| f.path == Path::new("build.json"))
            .unwrap()
            .contents,
    )
    .unwrap();
    assert_eq!(sim_manifest["destination"], "simulator");

    // Physical device request marks build.json as device.
    let device_request = ctx.with_agent(None).with_device(true);
    let dev_files = SwiftUiIos.generate_with(&app, &device_request).unwrap();
    let dev_manifest: serde_json::Value = serde_json::from_slice(
        &dev_files
            .iter()
            .find(|f| f.path == Path::new("build.json"))
            .unwrap()
            .contents,
    )
    .unwrap();
    assert_eq!(dev_manifest["destination"], "device");

    let plan = SwiftUiIos.plan_with(&app, &device_request).unwrap();
    let expected_bundle = output.join("device/Showcase.app");
    assert!(
        plan.products.contains(&expected_bundle),
        "device plan must produce {}, got {:?}",
        expected_bundle.display(),
        plan.products
    );
    assert!(
        plan.run.is_none(),
        "device build must not produce a Simulator run target"
    );
    assert!(
        !plan
            .products
            .iter()
            .any(|p| p.to_string_lossy().contains("/bin/")),
        "device build must not ship Mac host CLI in products: {:?}",
        plan.products
    );

    // Direct staging mirror into device/Showcase.app.
    assert!(
        plan.steps.iter().any(|step| match step {
            BuildStep::Mirror { dir, files, .. } => {
                dir == &expected_bundle
                    && files
                        .iter()
                        .any(|(_, dest)| dest == Path::new("Info.plist"))
            }
            _ => false,
        }),
        "device plan must mirror Info.plist directly into {}",
        expected_bundle.display()
    );

    // Cargo builds aarch64-apple-ios only; no simulator target and no Mac host CLI.
    let cargo_steps: Vec<&[String]> = plan
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { program, args, .. } if program == "cargo" => Some(args.as_slice()),
            _ => None,
        })
        .collect();
    assert!(!cargo_steps.is_empty(), "missing cargo build step");
    for args in &cargo_steps {
        assert!(
            args.windows(2)
                .any(|w| w == ["--target", "aarch64-apple-ios"]),
            "device cargo step must target aarch64-apple-ios: {args:?}"
        );
        assert!(
            !args.iter().any(|a| a.contains("-sim")
                || a.contains("darwin")
                || a.contains("tools/Cargo.toml")),
            "device cargo step must skip simulator and Mac host CLI: {args:?}"
        );
    }

    // swiftc and actool use iphoneos SDK and arm64-apple-ios (never simulator).
    let swiftcs = swiftc_steps(&plan);
    assert!(!swiftcs.is_empty(), "missing swiftc step in device plan");
    for (_, args) in swiftcs {
        assert!(
            args.windows(2).any(|w| w == ["--sdk", "iphoneos"]),
            "device swiftc must use --sdk iphoneos: {args:?}"
        );
        assert!(
            args.windows(2).any(|w| w[0] == "-target"
                && w[1].starts_with("arm64-apple-ios")
                && !w[1].contains("simulator")),
            "device swiftc must target arm64-apple-ios: {args:?}"
        );
        assert!(
            !args
                .iter()
                .any(|a| a.contains("iphonesimulator") || a.contains("-simulator")),
            "device swiftc must not reference simulator: {args:?}"
        );
    }
    let actool = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Run { program, args, .. }
                if program == "xcrun" && args.iter().any(|a| a == "actool") =>
            {
                Some(args.as_slice())
            }
            _ => None,
        })
        .expect("actool step");
    assert!(
        actool.windows(2).any(|w| w == ["--platform", "iphoneos"]),
        "device actool must use --platform iphoneos: {actool:?}"
    );
}
