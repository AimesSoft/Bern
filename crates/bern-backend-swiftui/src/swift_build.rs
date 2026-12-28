//! Shared split-file Swift generation, stale-file pruning, and incremental /
//! multi-threaded `swiftc` invocation helpers for all Apple SwiftUI targets.

use crate::resources;
use crate::swift::{Generator, Platform};
use bern_ir::Application;
use bern_target_api::{BuildContext, BuildStep};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Mirror `Info.plist`, generated `<lang>.lproj` localization tables from
/// `generated_bundle`, and declared `app.resources` directly into `dest_bundle`
/// so device builds and packages do not require running a simulator build first.
pub fn stage_device_bundle_mirror(
    app: &Application,
    context: &BuildContext,
    generated_bundle: &Path,
    dest_bundle: &Path,
) -> BuildStep {
    let mut files: Vec<(PathBuf, PathBuf)> = app
        .resources
        .iter()
        .map(|resource| {
            (
                bern_target_api::svg::resource_path(context, &resource.name),
                PathBuf::from(&resource.name),
            )
        })
        .collect();
    files.push((
        generated_bundle.join("Info.plist"),
        PathBuf::from("Info.plist"),
    ));
    for (rel, _) in resources::localization_files(app) {
        files.push((generated_bundle.join(&rel), rel));
    }
    BuildStep::Mirror {
        dir: dest_bundle.to_path_buf(),
        files,
        keep: Vec::new(),
    }
}

/// Subdirectory under `Sources/` (or `Sources17/`, `Sources16/`) holding
/// per-component / per-window split Swift files generated from Rust IR.
pub const GENERATED_DIR: &str = "Generated";

/// Relative paths under `Sources/Generated/` (without the `Generated/` prefix)
/// emitted for `app` on `platform`.
pub fn split_relative_paths(app: &Application, platform: Platform) -> Vec<String> {
    Generator::new(app, platform).split_paths()
}

/// Full paths inside `sources_dir` for all split generated Swift files.
pub fn generated_swift_paths(
    app: &Application,
    platform: Platform,
    sources_dir: &Path,
) -> Vec<PathBuf> {
    let generated_root = sources_dir.join(GENERATED_DIR);
    split_relative_paths(app, platform)
        .into_iter()
        .map(|rel| generated_root.join(rel))
        .collect()
}

/// Build step that removes stale generated `.swift` files under
/// `<sources_dir>/Generated` when components or windows are renamed or removed,
/// while leaving all currently generated files untouched (preserving `mtime`
/// for incremental compilation).
pub fn prune_generated_step(
    app: &Application,
    platform: Platform,
    sources_dir: &Path,
) -> BuildStep {
    let keep = split_relative_paths(app, platform)
        .into_iter()
        .map(PathBuf::from)
        .collect();
    BuildStep::Mirror {
        dir: sources_dir.join(GENERATED_DIR),
        files: Vec::new(),
        keep,
    }
}

/// Parallel job count for `swiftc` (`-j` in debug, `-num-threads` in release).
pub fn parallelism() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .max(1)
}

/// Build a deterministic `swiftc` output-file-map JSON document mapping every
/// input `.swift` path to its persistent `.o`, `.d`, `.swiftdeps`, and partial
/// `.swiftmodule` inside `build_dir`.
pub fn output_file_map_json(build_dir: &Path, swift_files: &[PathBuf]) -> Vec<u8> {
    let mut map: BTreeMap<String, BTreeMap<&'static str, String>> = BTreeMap::new();
    let mut root_entry = BTreeMap::new();
    root_entry.insert(
        "swift-dependencies",
        build_dir.join("master.swiftdeps").display().to_string(),
    );
    map.insert(String::new(), root_entry);

    for file in swift_files {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("unit");
        let sanitized: String = stem
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let hash = fnv1a64(file.to_string_lossy().as_bytes());
        let key = format!("{sanitized}_{hash:016x}");
        let mut entry = BTreeMap::new();
        entry.insert(
            "object",
            build_dir.join(format!("{key}.o")).display().to_string(),
        );
        entry.insert(
            "dependencies",
            build_dir.join(format!("{key}.d")).display().to_string(),
        );
        entry.insert(
            "swift-dependencies",
            build_dir
                .join(format!("{key}.swiftdeps"))
                .display()
                .to_string(),
        );
        entry.insert(
            "swiftmodule",
            build_dir
                .join(format!("{key}~partial.swiftmodule"))
                .display()
                .to_string(),
        );
        map.insert(file.display().to_string(), entry);
    }

    serde_json::to_vec_pretty(&map).expect("output-file-map serializes")
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Parameters for compiling a SwiftUI target binary (executable or framework).
pub struct SwiftCompileSpec<'a> {
    pub description: &'a str,
    pub program: &'a str,
    /// Common `swiftc` arguments up to (and including) `-module-cache-path`
    /// and any `-emit-library` / `-install_name` flags, without optimization
    /// flags, source files, or `-o`.
    pub base_args: Vec<String>,
    /// Optional trailing linker flags inserted before `-o` (e.g. simulator
    /// keychain flags).
    pub extra_linker_args: Vec<String>,
    pub swift_files: Vec<PathBuf>,
    pub output_path: &'a Path,
    pub module_name: &'a str,
    pub emit_library: bool,
    pub release: bool,
    pub build_dir: &'a Path,
    pub cwd: &'a Path,
    pub env: Vec<(String, String)>,
}

/// Construct the build steps to compile a Swift module.
///
/// - **Debug (`release == false`)**: enables `-incremental`, `-output-file-map`,
///   `-emit-module-path`, and `-j <cores>` with `-Onone -g` so unchanged split
///   Swift files are skipped across builds while parallelizing cold builds.
///   Removes the previous output binary first so `swiftc` always re-links the
///   freshly built Rust static library even when zero Swift files changed.
/// - **Release (`release == true`)**: preserves `-Osize -whole-module-optimization`
///   and `-Xlinker -dead_strip` (identical binary size to single-file builds)
///   and adds `-num-threads <cores>` for parallel LLVM optimization/codegen.
pub fn compile_steps(spec: SwiftCompileSpec<'_>) -> Vec<BuildStep> {
    let threads = parallelism().to_string();
    let mut args = spec.base_args;
    let mut steps = Vec::new();

    if spec.release {
        args.extend([
            "-Osize".to_string(),
            "-whole-module-optimization".into(),
            "-num-threads".into(),
            threads,
            "-g".into(),
            "-Xlinker".into(),
            "-dead_strip".into(),
        ]);
    } else {
        let map_path = spec.build_dir.join("output-file-map.json");
        let module_path = spec
            .build_dir
            .join(format!("{}.swiftmodule", spec.module_name));
        let map_bytes = output_file_map_json(spec.build_dir, &spec.swift_files);
        steps.push(BuildStep::CreateDir {
            path: spec.build_dir.to_path_buf(),
        });
        steps.push(BuildStep::Write {
            path: map_path.clone(),
            contents: map_bytes,
        });
        // Removing the linked binary ensures the linker step always re-runs
        // against the latest Rust static library even when all `.o` files are
        // reused via incremental compilation.
        steps.push(BuildStep::RemoveIfExists {
            path: spec.output_path.to_path_buf(),
        });
        steps.push(BuildStep::RemoveIfExists {
            path: spec.output_path.with_extension("dSYM"),
        });

        args.extend([
            "-incremental".to_string(),
            "-output-file-map".into(),
            map_path.display().to_string(),
        ]);
        if !spec.emit_library {
            args.push("-emit-executable".into());
        }
        args.extend([
            "-emit-module-path".into(),
            module_path.display().to_string(),
            "-j".into(),
            threads,
            "-Onone".into(),
            "-g".into(),
        ]);
    }

    for file in &spec.swift_files {
        args.push(file.display().to_string());
    }
    args.extend(spec.extra_linker_args);
    args.push("-o".into());
    args.push(spec.output_path.display().to_string());

    steps.push(BuildStep::Run {
        description: spec.description.into(),
        program: spec.program.into(),
        args,
        cwd: spec.cwd.to_path_buf(),
        env: spec.env,
    });
    steps
}
