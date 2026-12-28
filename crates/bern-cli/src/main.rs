//! `bern`: the build tool.
//!
//! It creates projects, loads `Bern.toml`, compiles the declarations to
//! IR, resolves each target through the registry, lets the target check
//! and generate, runs the target's build plan and starts what it built. The
//! build tool is separate from the application CLI that `bern build`
//! generates.

mod audit;
mod doctor;
mod eject;
mod eject_rust;
mod framework;
mod module;
mod new;
mod run;

use bern_compiler::{Compiled, Config};
use bern_target_api::{
    BuildContext, BuildStep, Diagnostic, EjectEngine, Framework, Registry, Target,
};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

mod modules;

const USAGE: &str = "\
bern: create, check, build and run Bern applications

Usage:
  bern new <path> [--bundle-id ID] [--languages LIST] [--bern-path DIR]
  bern new --module <id> [--manifest PATH]
  bern run    [--manifest PATH] [--target NAME] [--release] [--port PORT] [--trace RULES]
  bern build  [--manifest PATH] [--target NAME] [--release] [--device]
  bern package [--manifest PATH] [--target NAME]
  bern eject  [--manifest PATH] [--target NAME] [--out DIR] [--engine source|prebuilt] [--release] [--with-cli] [--force]
  bern check  [--manifest PATH] [--target NAME]
  bern audit  [--target ID] [--kit DIR] [--format text|json|markdown] [--out PATH] [--compile] [--runtime] [--baseline PATH] [--write-baseline PATH]
  bern doctor [--manifest PATH]
  bern ir     [--manifest PATH]
  bern --version

Commands:
  new          Create an application in <path>: a window with a counter; with
               --module, a module of the application in modules/<id>
  run          Build one target and start it (default: this computer's)
  build        Build targets (default: every one this computer can build)
  package      Make release packages to install, in target/bern/dist
  eject        Emit standalone native IDE projects that build without Bern
  check        Check declarations, translations and feature coverage
  audit        Full-surface conformance audit for backends and GPUI kits (L0-L3)
  doctor       Show what this computer needs to build each target
  ir           Print the compiled IR as JSON

Options:
  --manifest   Path to Bern.toml (default: search from the current directory)
  --target     Target name from [targets.<name>]
  --out        Output path for `bern eject` (directory) or `bern audit` (report file)
  --kit        Path to a GPUI kit crate directory for `bern audit --kit <path>`
  --format     Output format for `bern audit`: `text` (default), `json`, or `markdown`
  --compile    Run real compiler checks during `bern audit` L2 verification
  --runtime    Run L3 offscreen GPUI runtime contract probe during `bern audit`
  --baseline   Compare `bern audit` results against a saved baseline JSON snapshot
  --write-baseline  Save the current `bern audit` snapshot as a baseline JSON file
  --engine     How `bern eject` ships the Rust engine: `source` (default,
               offline self-contained Rust workspace) or `prebuilt` (compiled
               engine binary; no Rust toolchain required)
  --with-cli   Keep the application CLI, IPC channel, and SKILL.md in `bern eject`
  --force      Overwrite a non-empty `--out` directory in `bern eject`
  --exclude-module  Omit module ids from compilation (comma-separated; repeatable)
  --release    Optimized build
  --device     Build directly for a physical Apple device (ios/tvos/watchos)
               instead of a simulator, enabling fast incremental device builds
  --port       Local HTTP port, 1–65535, for browser app runs;
               omitted: choose a free port (a fixed port preserves browser storage)
  --trace      Start the app with performance tracing, such as engine,ui,slow:16ms
               or command:library.*; the same rules as BERN_TRACE and trace.start
  --bundle-id  Reverse-DNS bundle id (default: com.example.<name>)
  --languages  Languages, comma-separated, the default first (default: en,zh-Hans;
               the template has text in en, zh-Hans, zh-Hant and ja)
  --bern-path  Bern checkout the project builds with (default: the checkout this
               bern was built from, else the Git repository)

Signing (bern package, plus optional local macOS/iOS signing for bern build/run):
  BERN_MACOS_DEV_SIGNING_IDENTITY    Keychain identity for local macOS build/run (avoids repeated Keychain prompts)
  BERN_MACOS_SIGNING_IDENTITY        Developer ID Application identity in the keychain
  BERN_MACOS_NOTARY_PROFILE          notarytool keychain profile, to notarize the .dmg
  BERN_IOS_SIGNING_IDENTITY          Apple Development keychain identity for `bern build --target ios --device`
  BERN_IOS_PROVISIONING_PROFILE      Path to a `.mobileprovision` file for `bern build --target ios --device`
  BERN_IOS_BUNDLE_ID                 Optional CFBundleIdentifier override matching the provisioning profile
  BERN_WINDOWS_CERTIFICATE           SHA-1 thumbprint of a certificate in the user's store, or a .pfx
  BERN_WINDOWS_CERTIFICATE_PASSWORD  password of the .pfx
";

#[derive(Debug, Default)]
struct Options {
    command: String,
    /// `bern new <path>`.
    path: Option<PathBuf>,
    manifest: Option<PathBuf>,
    target: Option<String>,
    release: bool,
    device: bool,
    port: Option<u16>,
    /// `bern run --trace`: trace rules for the started app.
    trace: Option<String>,
    bundle_id: Option<String>,
    languages: Option<Vec<String>>,
    bern_path: Option<PathBuf>,
    /// `bern new --module <id>`.
    module: Option<String>,
    exclude_modules: Vec<String>,
    /// `bern eject` options.
    out: Option<PathBuf>,
    eject_engine: Option<EjectEngine>,
    with_cli: bool,
    force: bool,
    /// `bern audit` options.
    audit_kit: Option<PathBuf>,
    audit_format: Option<audit::AuditFormat>,
    audit_compile: bool,
    audit_runtime: bool,
    audit_baseline: Option<PathBuf>,
    audit_write_baseline: Option<PathBuf>,
}

fn parse() -> Result<Options, String> {
    parse_args(std::env::args().skip(1))
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let command = args.next().ok_or_else(|| USAGE.to_string())?;
    if command == "--help" || command == "-h" || command == "help" {
        return Err(USAGE.to_string());
    }
    let allowed: &[&str] = match command.as_str() {
        "new" => &[
            "--bundle-id",
            "--languages",
            "--bern-path",
            "--module",
            "--manifest",
        ],
        "run" => &[
            "--manifest",
            "--target",
            "--release",
            "--port",
            "--trace",
            "--exclude-module",
        ],
        "build" => &[
            "--manifest",
            "--target",
            "--release",
            "--device",
            "--exclude-module",
        ],
        "package" => &["--manifest", "--target", "--exclude-module"],
        "eject" => &[
            "--manifest",
            "--target",
            "--out",
            "--engine",
            "--release",
            "--with-cli",
            "--force",
            "--exclude-module",
        ],
        "check" => &["--manifest", "--target", "--exclude-module"],
        "audit" => &[
            "--target",
            "--kit",
            "--format",
            "--out",
            "--compile",
            "--runtime",
            "--baseline",
            "--write-baseline",
            "--bern-path",
        ],
        "doctor" => &["--manifest"],
        "ir" => &["--manifest", "--exclude-module"],
        other => return Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    let mut options = Options {
        command,
        ..Options::default()
    };
    while let Some(arg) = args.next() {
        if arg.starts_with("--") && !allowed.contains(&arg.as_str()) {
            return Err(format!(
                "`bern {}` does not take `{arg}`\n\n{USAGE}",
                options.command
            ));
        }
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--manifest" => options.manifest = Some(value()?.into()),
            "--target" => options.target = Some(value()?),
            "--release" => options.release = true,
            "--device" => options.device = true,
            "--port" => {
                options.port = Some(
                    value()?
                        .parse::<u16>()
                        .ok()
                        .filter(|port| *port > 0)
                        .ok_or("--port must be an integer from 1 to 65535")?,
                );
            }
            "--trace" => {
                let rules = value()?;
                // Wrong rules fail before anything is built.
                bern_command::trace::Rules::parse(&rules)
                    .map_err(|error| format!("--trace: {error}"))?;
                options.trace = Some(rules);
            }
            "--bundle-id" => options.bundle_id = Some(value()?),
            "--languages" => {
                options.languages = Some(
                    value()?
                        .split(',')
                        .map(|language| language.trim().to_string())
                        .filter(|language| !language.is_empty())
                        .collect(),
                )
            }
            "--bern-path" => options.bern_path = Some(value()?.into()),
            "--module" => options.module = Some(value()?),
            "--out" => options.out = Some(value()?.into()),
            "--engine" => {
                options.eject_engine = Some(match value()?.as_str() {
                    "source" => EjectEngine::Source,
                    "prebuilt" => EjectEngine::Prebuilt,
                    other => {
                        return Err(format!(
                            "--engine must be `source` or `prebuilt`, not `{other}`"
                        ));
                    }
                });
            }
            "--with-cli" => options.with_cli = true,
            "--force" => options.force = true,
            "--kit" => options.audit_kit = Some(value()?.into()),
            "--format" => {
                options.audit_format = Some(match value()?.as_str() {
                    "text" => audit::AuditFormat::Text,
                    "json" => audit::AuditFormat::Json,
                    "markdown" | "md" => audit::AuditFormat::Markdown,
                    other => {
                        return Err(format!(
                            "--format must be `text`, `json`, or `markdown`, not `{other}`"
                        ));
                    }
                });
            }
            "--compile" => options.audit_compile = true,
            "--runtime" => options.audit_runtime = true,
            "--baseline" => options.audit_baseline = Some(value()?.into()),
            "--write-baseline" => options.audit_write_baseline = Some(value()?.into()),
            "--exclude-module" => {
                for id in value()?.split(',').map(str::trim) {
                    if !bern_syntax::valid_id(id) {
                        return Err(format!(
                            "--exclude-module needs comma-separated module ids; invalid id `{id}`"
                        ));
                    }
                    if !options.exclude_modules.iter().any(|other| other == id) {
                        options.exclude_modules.push(id.to_string());
                    }
                }
            }
            _ if options.command == "new" && options.path.is_none() => {
                options.path = Some(arg.into())
            }
            other => return Err(format!("unexpected argument `{other}`\n\n{USAGE}")),
        }
    }
    if options.command == "new" && options.path.is_none() && options.module.is_none() {
        return Err(format!("`bern new` needs a path\n\n{USAGE}"));
    }
    Ok(options)
}

fn registry() -> Registry {
    let mut registry = Registry::new();
    registry.register(Box::new(bern_backend_swiftui::SwiftUiMacos));
    registry.register(Box::new(bern_backend_swiftui::SwiftUiIos));
    registry.register(Box::new(bern_backend_swiftui::SwiftUiTvos));
    registry.register(Box::new(bern_backend_swiftui::SwiftUiWatchos));
    registry.register(Box::new(bern_backend_web::WebBrowser));
    registry.register(Box::new(bern_backend_gtk::GtkLinux));
    registry.register(Box::new(bern_backend_qt::QtLinux));
    registry.register(Box::new(bern_backend_gpui::Gpui::MACOS));
    registry.register(Box::new(bern_backend_gpui::Gpui::WINDOWS));
    registry.register(Box::new(bern_backend_gpui::Gpui::LINUX));
    registry.register(Box::new(bern_backend_gpui::Gpui::MD3E_MACOS));
    registry.register(Box::new(bern_backend_gpui::Gpui::MD3E_WINDOWS));
    registry.register(Box::new(bern_backend_gpui::Gpui::MD3E_LINUX));
    registry.register(Box::new(bern_backend_winui3::WinUi3Windows));
    registry.register(Box::new(bern_backend_compose::ComposeAndroid));
    registry.register(Box::new(bern_backend_compose::ComposeWearos));
    registry
}

fn find_manifest(start: &Path) -> Option<PathBuf> {
    let mut directory = Some(start.to_path_buf());
    while let Some(current) = directory {
        let candidate = current.join("Bern.toml");
        if candidate.is_file() {
            return Some(candidate);
        }
        directory = current.parent().map(Path::to_path_buf);
    }
    None
}

/// The nearest enclosing Cargo workspace, as Cargo resolves it. A
/// checkout nested inside another workspace (such as a Git worktree inside
/// its main checkout) builds against its own crates and target directory.
fn find_workspace(start: &Path) -> Option<PathBuf> {
    let mut directory = Some(start.to_path_buf());
    while let Some(current) = directory {
        let manifest = current.join("Cargo.toml");
        if std::fs::read_to_string(&manifest)
            .is_ok_and(|text| text.lines().any(|line| line.trim() == "[workspace]"))
        {
            return Some(current);
        }
        directory = current.parent().map(Path::to_path_buf);
    }
    None
}

fn report(diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        eprintln!("{diagnostic}\n");
    }
}

fn write_if_changed(path: &Path, contents: &[u8]) -> std::io::Result<bool> {
    if std::fs::read(path).is_ok_and(|existing| existing == contents) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)?;
    Ok(true)
}

/// Remove everything below `dir/relative` that no wanted path needs.
fn prune(dir: &Path, relative: &Path, wanted: &BTreeSet<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if wanted.contains(&path) {
                // A wanted file replaces a directory of the same name.
                std::fs::remove_dir_all(entry.path())?;
            } else if wanted.iter().any(|wanted| wanted.starts_with(&path)) {
                prune(dir, &path, wanted)?;
            } else {
                std::fs::remove_dir_all(entry.path())?;
            }
        } else if !wanted.contains(&path) {
            std::fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// Copy the contents and permissions (an executable stays executable) of
/// `from` to `to` unless `to` already has the same size and modification
/// time; extended attributes are not copied.
fn copy_contents(from: &Path, to: &Path) -> std::io::Result<()> {
    let source = std::fs::metadata(from)?;
    let modified = source.modified()?;
    if let Ok(existing) = std::fs::metadata(to)
        && existing.is_file()
        && existing.len() == source.len()
        && existing.modified().is_ok_and(|time| time == modified)
    {
        return std::fs::set_permissions(to, source.permissions());
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut input = std::fs::File::open(from)?;
    let mut output = std::fs::File::create(to)?;
    std::io::copy(&mut input, &mut output)?;
    output.set_permissions(source.permissions())?;
    output.set_modified(modified)
}

/// Copy `from` to a new file that then replaces `to`. Overwriting an
/// executable in place keeps the file and its cached code signature on
/// macOS, which then kills the rebuilt program at launch; a running old
/// version also keeps its own file.
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(".bern-new");
    let staged = to.with_file_name(name);
    std::fs::copy(from, &staged)?;
    std::fs::rename(&staged, to).inspect_err(|_| {
        let _ = std::fs::remove_file(&staged);
    })
}

fn mirror(dir: &Path, files: &[(PathBuf, PathBuf)], keep: &[PathBuf]) -> Result<(), String> {
    let wanted: BTreeSet<PathBuf> = files
        .iter()
        .map(|(_, to)| to.clone())
        .chain(keep.iter().cloned())
        .collect();
    std::fs::create_dir_all(dir)
        .and_then(|()| prune(dir, Path::new(""), &wanted))
        .map_err(|error| format!("cannot update {}: {error}", dir.display()))?;
    for (from, to) in files {
        copy_contents(from, &dir.join(to)).map_err(|error| {
            format!(
                "cannot copy {} to {}: {error}",
                from.display(),
                dir.join(to).display()
            )
        })?;
    }
    Ok(())
}

fn run_step(step: &BuildStep) -> Result<(), String> {
    match step {
        BuildStep::Run {
            description,
            program,
            args,
            cwd,
            env,
        } => {
            eprintln!("     \x1b[1;32mRunning\x1b[0m {description}");
            let status = Command::new(program)
                .args(args)
                .current_dir(cwd)
                .envs(env.iter().map(|(key, value)| (key, value)))
                .status()
                .map_err(|error| format!("cannot run `{program}`: {error}"))?;
            if !status.success() {
                return Err(format!(
                    "{description} failed ({program} exited with {status})"
                ));
            }
            Ok(())
        }
        BuildStep::CreateDir { path } => std::fs::create_dir_all(path)
            .map_err(|error| format!("cannot create {}: {error}", path.display())),
        BuildStep::Copy { from, to } => replace_file(from, to).map_err(|error| {
            format!(
                "cannot copy {} to {}: {error}",
                from.display(),
                to.display()
            )
        }),
        BuildStep::WebAssembly { from, dir } => bern_backend_web::wasm::prepare(from, dir),
        BuildStep::Mirror { dir, files, keep } => mirror(dir, files, keep),
        BuildStep::RemoveIfExists { path } => {
            if path.is_dir() {
                std::fs::remove_dir_all(path).map_err(|error| error.to_string())
            } else if path.exists() {
                std::fs::remove_file(path).map_err(|error| error.to_string())
            } else {
                Ok(())
            }
        }
        BuildStep::Write { path, contents } => write_if_changed(path, contents)
            .map(|_| ())
            .map_err(|error| format!("cannot write {}: {error}", path.display())),
    }
}

/// Run a plan's steps; false after reporting the first failure.
fn run_steps(steps: &[BuildStep]) -> bool {
    for step in steps {
        if let Err(message) = run_step(step) {
            eprintln!("error: {message}");
            return false;
        }
    }
    true
}

fn print_notes(notes: &[String]) {
    for note in notes {
        eprintln!("       \x1b[1;33mNote\x1b[0m {note}");
    }
}

fn context(
    config: &Config,
    compiled: &Compiled,
    workspace: &Path,
    target: &bern_target_api::TargetConfig,
    framework: &Framework,
    release: bool,
) -> BuildContext {
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: workspace.to_path_buf(),
        output_dir: {
            let base = workspace.join("target").join("bern").join(&target.name);
            let excluded = modules::excluded(config);
            if excluded.is_empty() {
                base
            } else {
                base.join(format!("without-{}", excluded.replace(',', "+")))
            }
        },
        target: target.clone(),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: config
            .modules
            .iter()
            .zip(&compiled.module_protocols)
            .map(|(module, protocol_module)| bern_target_api::ModuleBuild {
                id: module.id.clone(),
                protocol_package: module.protocol_package.name.clone(),
                protocol_path: module.protocol_package.dir.clone(),
                protocol_module: protocol_module.clone(),
                engine_package: module.engine_package.name.clone(),
                engine_path: module.engine_package.dir.clone(),
                engine_type: module.engine_type.clone(),
                optional: module.optional,
                enabled: module.enabled,
                depends: module.depends.clone(),
            })
            .collect(),
        framework: framework.clone(),
        release,
    }
}

/// How an operating system is called in messages.
fn os_name(os: &str) -> &str {
    match os {
        "macos" => "macOS",
        "ios" => "iOS",
        "tvos" => "tvOS",
        "watchos" => "watchOS",
        "android" => "Android",
        "wearos" => "Wear OS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    }
}

/// Whether this computer can build `target`.
fn builds_here(target: &dyn Target) -> bool {
    let hosts = target.build_hosts();
    hosts.is_empty() || hosts.contains(&std::env::consts::OS)
}

/// Operating systems that can build `target`, for messages.
fn hosts_text(target: &dyn Target) -> String {
    target
        .build_hosts()
        .iter()
        .map(|os| os_name(os))
        .collect::<Vec<_>>()
        .join(" or ")
}

fn main() -> ExitCode {
    if matches!(std::env::args().nth(1).as_deref(), Some("--version" | "-V")) {
        println!("bern {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let options = match parse() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match options.command.as_str() {
        "new" => create(&options),
        "audit" => audit::run(&options),
        "doctor" => doctor(&options),
        "eject" => eject::run(&options),
        _ => build(&options),
    }
}

fn manifest(options: &Options) -> Option<PathBuf> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    // From the working directory: a bare file name has no directory of its
    // own to find the application's workspace from.
    options
        .manifest
        .clone()
        .map(|path| cwd.join(path))
        .or_else(|| find_manifest(&cwd))
}

/// `bern new --module <id>`.
fn create_module(options: &Options, id: &str) -> ExitCode {
    let Some(manifest) = manifest(options) else {
        eprintln!(
            "error: no Bern.toml here or in a parent directory; run inside the application or pass --manifest"
        );
        return ExitCode::FAILURE;
    };
    let module = match module::NewModule::new(&manifest, id) {
        Ok(module) => module,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    match module.write() {
        Ok(notes) => {
            eprintln!(
                "    \x1b[1;32mCreated\x1b[0m module `{id}` in {}",
                module.app_dir.join(module.path()).display()
            );
            eprintln!(
                "             listed under [[modules]] in {}",
                manifest.display()
            );
            for note in notes {
                eprintln!("    note: {note}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// `bern new`.
fn create(options: &Options) -> ExitCode {
    if let Some(id) = &options.module {
        return create_module(options, id);
    }
    let source = match &options.bern_path {
        Some(path) => match path.canonicalize() {
            Ok(path) if new::is_checkout(&path) => new::Source::Checkout(path),
            _ => {
                eprintln!("error: {} is not a Bern checkout", path.display());
                return ExitCode::FAILURE;
            }
        },
        None => new::Source::default_for_this_build(),
    };
    let path = options.path.clone().expect("parsed");
    let project = match new::NewProject::new(
        path,
        options.bundle_id.clone(),
        options.languages.clone(),
        source,
    ) {
        Ok(project) => project,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(message) = project.write() {
        eprintln!("error: {message}");
        return ExitCode::FAILURE;
    }
    eprintln!(
        "    \x1b[1;32mCreated\x1b[0m {} ({}) in {}",
        project.name(),
        project.id,
        project.dir.display()
    );
    match &project.source {
        new::Source::Checkout(checkout) => {
            eprintln!("             with Bern from {}", checkout.display())
        }
        new::Source::Git(url) => eprintln!("             with Bern from {url}"),
        new::Source::Release(version) => {
            eprintln!("             with Bern {version} from crates.io")
        }
    }
    eprintln!();
    eprintln!("Start it on this computer:");
    eprintln!();
    eprintln!("    cd {}", project.dir.display());
    eprintln!("    bern run");
    eprintln!();
    eprintln!("`bern doctor` shows what each target needs to build here.");
    ExitCode::SUCCESS
}

/// `bern doctor`.
fn doctor(options: &Options) -> ExitCode {
    let checks = doctor::checks();
    eprintln!(
        "bern {} on {} ({})",
        env!("CARGO_PKG_VERSION"),
        os_name(std::env::consts::OS),
        std::env::consts::ARCH
    );
    eprintln!();
    doctor::print(&checks);
    let missing = |check: &doctor::Check| matches!(check.status, doctor::Status::Missing(..));
    // Without a project only Rust is required; in one, every declared
    // target that builds here.
    let mut failed = checks
        .iter()
        .any(|check| check.platforms.is_empty() && missing(check));
    let Some(manifest) = manifest(options) else {
        return if failed {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        };
    };
    eprintln!();
    let config = match bern_compiler::config::load(&manifest) {
        Ok(config) => config,
        Err(errors) => {
            report(&errors);
            return ExitCode::FAILURE;
        }
    };
    eprintln!("Project {} ({})", config.app_id, manifest.display());
    match find_workspace(&config.dir)
        .ok_or_else(|| format!("{} is not inside a Cargo workspace", config.dir.display()))
        .and_then(|workspace| framework::detect(&workspace, &config.engine_package.name))
    {
        Ok(framework) => eprintln!("    Bern from {}", describe(&framework)),
        Err(message) => {
            eprintln!("    \x1b[1;31merror\x1b[0m: {message}");
            failed = true;
        }
    }
    for target in &config.targets {
        let check = doctor::find_for_target(&checks, &target.platform, target.ui.as_deref());
        let state = match check.map(|check| &check.status) {
            Some(doctor::Status::Ready(_)) => "\x1b[32mbuilds here\x1b[0m".to_string(),
            Some(doctor::Status::Missing(..)) => {
                failed = true;
                format!(
                    "\x1b[31mneeds {}, see above\x1b[0m",
                    check.map_or("", |check| check.title)
                )
            }
            Some(doctor::Status::Elsewhere(os)) => format!("\x1b[2mbuilds on {os}\x1b[0m"),
            None => format!("unknown platform `{}`", target.platform),
        };
        eprintln!("    {:<12} {state}", target.name);
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn describe(framework: &Framework) -> String {
    match framework {
        Framework::Path(crates) => crates.parent().unwrap_or(crates).display().to_string(),
        Framework::Git { url, reference } => match reference {
            Some((kind, value)) => format!("{url} ({kind} {value})"),
            None => url.clone(),
        },
        Framework::Registry(version) => format!("crates.io ({version})"),
    }
}

/// `bern check`, `bern build`, `bern package`, `bern run` and `bern ir`.
/// Build the page of the `web_mode = "ui"` target `name`, without its engine
/// host, and give its files as resources for a native target to carry.
fn web_ui_page(
    config: &Config,
    compiled: &Compiled,
    workspace: &Path,
    registry: &Registry,
    framework: &Framework,
    name: &str,
    release: bool,
) -> Result<Vec<bern_ir::ResourceDef>, ExitCode> {
    let failed = |errors: &[Diagnostic]| {
        report(errors);
        ExitCode::FAILURE
    };
    let mut page = config
        .targets
        .iter()
        .find(|target| target.name == name)
        .expect("the configuration checks the target")
        .clone();
    page.page_only = true;
    let target = registry
        .resolve(&page)
        .map_err(|error| failed(std::slice::from_ref(&error)))?;
    let context = context(config, compiled, workspace, &page, framework, release);
    let app = compiled.app.on_platform(&page.platform);
    let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
    let mut files = target
        .generate(&app, &context)
        .map_err(|errors| failed(&errors))?;
    if let Err(error) = modules::configure(&mut files, config) {
        eprintln!("error: {error}");
        return Err(ExitCode::FAILURE);
    }
    for file in &files {
        if let Err(error) = write_if_changed(&context.output_dir.join(&file.path), &file.contents) {
            eprintln!("error: cannot write {}: {error}", file.path.display());
            return Err(ExitCode::FAILURE);
        }
    }
    let mut plan = target
        .plan(&app, &context)
        .map_err(|errors| failed(&errors))?;
    modules::environment(&mut plan.steps, config);
    if !run_steps(&plan.steps) {
        return Err(ExitCode::FAILURE);
    }
    // What the page loads; the rest of the folder is how it was made, and
    // what other builds of the target left.
    let keep = |path: &Path| {
        let first = path.components().next().map(|part| part.as_os_str());
        let first = first.and_then(|part| part.to_str()).unwrap_or_default();
        !first.starts_with("without-")
            && ![
                "glue",
                "bin",
                "package",
                "skills",
                "build.json",
                "features.json",
                "control.json",
                "serve-bridge.py",
            ]
            .contains(&first)
    };
    let found = bern_target_api::files_below(&context.output_dir).map_err(|error| {
        eprintln!(
            "error: cannot read {}: {error}",
            context.output_dir.display()
        );
        ExitCode::FAILURE
    })?;
    Ok(found
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| keep(path))
        .map(|path| bern_ir::ResourceDef {
            name: format!(
                "{}/{}",
                bern_target_api::WEB_UI_FOLDER,
                path.to_string_lossy().replace('\\', "/")
            ),
            declared: Default::default(),
            picture: None,
        })
        .collect())
}

fn build(options: &Options) -> ExitCode {
    let Some(manifest) = manifest(options) else {
        eprintln!(
            "error: no Bern.toml found; pass --manifest, or create a project with `bern new`"
        );
        return ExitCode::from(2);
    };
    let (config, settings) =
        match bern_compiler::config::load_build(&manifest, &options.exclude_modules) {
            Ok(config) => config,
            Err(errors) => {
                report(&errors);
                return ExitCode::FAILURE;
            }
        };
    let compiled = match bern_compiler::compile(&config) {
        Ok(compiled) => compiled,
        Err(errors) => {
            report(&errors);
            eprintln!("error: could not compile `{}`", config.app_id);
            return ExitCode::FAILURE;
        }
    };
    report(&compiled.warnings);
    if options.command == "ir" {
        println!(
            "{}",
            serde_json::to_string_pretty(&compiled.app).expect("IR serializes")
        );
        return ExitCode::SUCCESS;
    }
    let Some(workspace) = find_workspace(&config.dir) else {
        eprintln!(
            "error: {} is not inside a Cargo workspace",
            config.dir.display()
        );
        return ExitCode::FAILURE;
    };
    for library in &compiled.libraries {
        let path = workspace
            .join("target/bern/libraries")
            .join(format!("{}.json", library.package));
        let json = serde_json::to_vec_pretty(library).expect("descriptor serializes");
        if let Err(error) = write_if_changed(&path, &json) {
            eprintln!("error: cannot write {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
        eprintln!(
            "  \x1b[1;32mDescribed\x1b[0m {} {} ({} components, sources {})",
            library.package,
            library.version,
            library.components.len(),
            library.source_fingerprint
        );
    }
    let registry = registry();
    let mut targets = Vec::new();
    for target_config in &config.targets {
        if options
            .target
            .as_ref()
            .is_some_and(|name| *name != target_config.name)
        {
            continue;
        }
        match registry.resolve(target_config) {
            Ok(target) => targets.push((target_config, target)),
            Err(error) => {
                report(&[error]);
                return ExitCode::FAILURE;
            }
        }
    }
    if targets.is_empty() {
        eprintln!(
            "error: no matching [targets.*] entry in {}",
            manifest.display()
        );
        return ExitCode::FAILURE;
    }
    // Without --target, `build` builds what this computer can, and `run`
    // starts this computer's own target, else one any computer builds.
    // Targets whose tools are missing here are skipped with what to install.
    if options.target.is_none() && options.command != "check" {
        let mut here = Vec::new();
        for (target_config, target) in targets {
            if !builds_here(target) {
                if options.command != "run" {
                    eprintln!(
                        "   \x1b[1;33mSkipping\x1b[0m {}: builds on {}",
                        target_config.name,
                        hosts_text(target)
                    );
                }
                continue;
            }
            if let Some(doctor::Check {
                title,
                status: doctor::Status::Missing(problem, fix),
                ..
            }) = doctor::check_target(&target_config.platform, Some(target.descriptor().ui))
            {
                eprintln!(
                    "   \x1b[1;33mSkipping\x1b[0m {}: needs {title}: {problem}",
                    target_config.name
                );
                for line in fix.lines() {
                    eprintln!("            {line}");
                }
                continue;
            }
            here.push((target_config, target));
        }
        targets = here;
        if options.command == "run" {
            // This computer's own platform first, such as macOS rather than
            // the iOS simulator on a Mac, then another native target.
            let own = targets
                .iter()
                .position(|(config, _)| config.platform == std::env::consts::OS);
            let native = targets
                .iter()
                .position(|(_, target)| !target.build_hosts().is_empty());
            targets = own
                .or(native)
                .or((!targets.is_empty()).then_some(0))
                .map(|index| vec![targets.swap_remove(index)])
                .unwrap_or_default();
        }
        if targets.is_empty() {
            eprintln!(
                "error: no target in {} builds on {}; pass --target to generate one anyway",
                manifest.display(),
                os_name(std::env::consts::OS)
            );
            return ExitCode::FAILURE;
        }
    }
    if options.command == "run" && targets.len() != 1 {
        eprintln!("error: `bern run` starts one target");
        return ExitCode::FAILURE;
    }
    let signing = bern_target_api::Signing::from_env();
    let framework = if options.command == "check" {
        None
    } else {
        match framework::detect(&workspace, &config.engine_package.name) {
            Ok(framework) => Some(framework),
            Err(message) => {
                eprintln!("error: cannot tell where Bern comes from: {message}");
                return ExitCode::FAILURE;
            }
        }
    };
    for (target_config, target) in targets {
        let descriptor = target.descriptor();
        // The application as this platform shows it: named corners at
        // their radii here.
        let app = compiled.app.on_platform(&target_config.platform);
        let mut problems = target.check(&app, target_config);
        let features = bern_target_api::feature_report(&app, &target_config.platform);
        problems.extend(features.diagnostics.iter().cloned());
        report(&problems);
        if !features.rows.is_empty() {
            eprintln!(
                "   \x1b[1;32mFeatures\x1b[0m for {} ({})",
                descriptor.id, target_config.platform
            );
            for line in features.lines() {
                eprintln!("            {line}");
            }
        }
        if problems.iter().any(Diagnostic::is_error) {
            eprintln!(
                "error: `{}` cannot be built for `{}`",
                config.app_id, descriptor.id
            );
            return ExitCode::FAILURE;
        }
        eprintln!(
            "    \x1b[1;32mChecked\x1b[0m {} for {} ({} components, {} windows)",
            config.app_id,
            descriptor.id,
            compiled.app.components.len(),
            compiled.app.windows.windows.len()
        );
        let Some(framework) = &framework else {
            continue;
        };
        // What a named target needs on this computer, before any tool
        // fails with a message of its own.
        let needs = options
            .target
            .as_ref()
            .and_then(|_| doctor::check_target(&target_config.platform, Some(descriptor.ui)));
        match needs.map(|check| (check.title, check.status)) {
            Some((title, doctor::Status::Missing(problem, fix))) => {
                eprintln!(
                    "error: building `{}` needs {title}: {problem}",
                    target_config.name
                );
                for line in fix.lines() {
                    eprintln!("       {line}");
                }
                return ExitCode::FAILURE;
            }
            Some((_, doctor::Status::Elsewhere(os))) => {
                eprintln!("error: `{}` builds on {os}", target_config.name);
                return ExitCode::FAILURE;
            }
            _ => {}
        }
        let context = context(
            &config,
            &compiled,
            &workspace,
            target_config,
            framework,
            options.release || options.command == "package",
        );
        // The lengths the styles set for this target's platforms, on the
        // application with its named corners already at their radii.
        let mut app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
        if let Some(page) = &target_config.web_ui {
            let release = options.release || options.command == "package";
            match web_ui_page(
                &config, &compiled, &workspace, &registry, framework, page, release,
            ) {
                Ok(files) => app.to_mut().resources.extend(files),
                Err(code) => return code,
            }
        }
        if options.device && !matches!(target_config.platform.as_str(), "ios" | "tvos" | "watchos")
        {
            eprintln!(
                "error: `--device` is only supported for iOS, tvOS, and watchOS targets (got `{}`)",
                target_config.platform
            );
            return ExitCode::FAILURE;
        }
        let request = settings.request(&context).with_device(options.device);
        let files = match target.generate_with(&app, &request) {
            Ok(files) => files,
            Err(errors) => {
                report(&errors);
                return ExitCode::FAILURE;
            }
        };
        let features_json = serde_json::json!({
            "platform": target_config.platform,
            "features": features
                .rows
                .iter()
                .map(|(contract, feature, size, result)| serde_json::json!({
                    "contract": contract,
                    "feature": feature,
                    "size": size,
                    "result": result,
                }))
                .collect::<Vec<_>>(),
        });
        let mut files = files;
        if let Err(error) = modules::configure(&mut files, &config) {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
        files.push(bern_target_api::GeneratedFile::text(
            "features.json",
            serde_json::to_string_pretty(&features_json).expect("report serializes"),
        ));
        let mut changed = 0;
        for file in &files {
            match write_if_changed(&context.output_dir.join(&file.path), &file.contents) {
                Ok(true) => changed += 1,
                Ok(false) => {}
                Err(error) => {
                    eprintln!("error: cannot write {}: {error}", file.path.display());
                    return ExitCode::FAILURE;
                }
            }
        }
        eprintln!(
            "  \x1b[1;32mGenerated\x1b[0m {} files ({changed} changed) in {}",
            files.len(),
            context.output_dir.display()
        );
        let run_plan = options.command != "package" || target.package_requires_plan(&context);
        let plan = if run_plan {
            let mut plan = match target.plan_with(&app, &request) {
                Ok(plan) => plan,
                Err(errors) => {
                    report(&errors);
                    return ExitCode::FAILURE;
                }
            };
            if options.command == "run"
                && let Some(run) = &plan.run
                && let Err(message) = run::validate_port(run, options.port)
            {
                eprintln!("error: {message}");
                return ExitCode::FAILURE;
            }
            modules::environment(&mut plan.steps, &config);
            if !run_steps(&plan.steps) {
                return ExitCode::FAILURE;
            }
            for product in &plan.products {
                eprintln!("   \x1b[1;32mFinished\x1b[0m {}", product.display());
            }
            print_notes(&plan.notes);
            Some(plan)
        } else {
            None
        };
        if options.command == "package" {
            let mut packages = match target.package_with(&app, &request, &signing) {
                Ok(packages) => packages,
                Err(errors) => {
                    report(&errors);
                    return ExitCode::FAILURE;
                }
            };
            modules::environment(&mut packages.steps, &config);
            if !run_steps(&packages.steps) {
                return ExitCode::FAILURE;
            }
            for product in &packages.products {
                eprintln!("   \x1b[1;32mPackaged\x1b[0m {}", product.display());
            }
            print_notes(&packages.notes);
        }
        if options.command == "run" {
            let Some(run) = plan.as_ref().and_then(|plan| plan.run.as_ref()) else {
                eprintln!("error: `{}` builds nothing to start", descriptor.id);
                return ExitCode::FAILURE;
            };
            return match run::start(run, options.port, options.trace.as_deref()) {
                Ok(code) => code,
                Err(message) => {
                    eprintln!("error: {message}");
                    ExitCode::FAILURE
                }
            };
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files_below(dir: &Path) -> Vec<String> {
        bern_target_api::files_below(dir)
            .unwrap()
            .into_iter()
            .map(|(_, relative)| {
                // `/`-separated on every platform, as resource names are.
                let parts: Vec<String> = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect();
                parts.join("/")
            })
            .collect()
    }

    #[test]
    fn mirror_ships_exactly_the_declared_files() {
        let root = std::env::temp_dir().join(format!("bern-mirror-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (project, bundle) = (root.join("project"), root.join("Resources"));
        std::fs::create_dir_all(project.join("media")).unwrap();
        std::fs::create_dir_all(bundle.join("en.lproj")).unwrap();
        std::fs::create_dir_all(bundle.join("old")).unwrap();
        std::fs::write(project.join("media/a.mp4"), b"first").unwrap();
        std::fs::write(project.join("media/b.mp4"), b"bee").unwrap();
        std::fs::write(bundle.join("en.lproj/Localizable.strings"), b"strings").unwrap();
        std::fs::write(bundle.join("old/stale.mp4"), b"stale").unwrap();
        std::fs::write(bundle.join("media"), b"was a file").unwrap();
        let files = |names: &[&str]| -> Vec<(PathBuf, PathBuf)> {
            names
                .iter()
                .map(|name| (project.join(name), PathBuf::from(name)))
                .collect()
        };
        let keep = vec![PathBuf::from("en.lproj/Localizable.strings")];

        mirror(&bundle, &files(&["media/a.mp4", "media/b.mp4"]), &keep).unwrap();
        assert_eq!(
            files_below(&bundle),
            ["en.lproj/Localizable.strings", "media/a.mp4", "media/b.mp4"]
        );
        assert_eq!(std::fs::read(bundle.join("media/a.mp4")).unwrap(), b"first");

        // A changed source is copied again; a dropped one disappears.
        std::fs::write(project.join("media/a.mp4"), b"second!").unwrap();
        mirror(&bundle, &files(&["media/a.mp4"]), &keep).unwrap();
        assert_eq!(
            files_below(&bundle),
            ["en.lproj/Localizable.strings", "media/a.mp4"]
        );
        assert_eq!(
            std::fs::read(bundle.join("media/a.mp4")).unwrap(),
            b"second!"
        );

        // A program stays executable.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(project.join("tool"), b"#!/bin/sh").unwrap();
            std::fs::set_permissions(project.join("tool"), std::fs::Permissions::from_mode(0o755))
                .unwrap();
            mirror(&bundle, &files(&["tool"]), &keep).unwrap();
            let mode = std::fs::metadata(bundle.join("tool"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o755);
        }

        // Nothing declared: only the kept files remain.
        mirror(&bundle, &[], &keep).unwrap();
        assert_eq!(files_below(&bundle), ["en.lproj/Localizable.strings"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Run the steps of a plan that place files. What its `cargo` runs and
    /// archive would make is faked: a source a copy lacks becomes a file.
    fn place_files(steps: &[BuildStep]) {
        for step in steps {
            match step {
                BuildStep::Run { .. } => continue,
                BuildStep::WebAssembly { from, .. } if !from.exists() => {
                    std::fs::create_dir_all(from.parent().unwrap()).unwrap();
                    std::fs::write(from, b"\0asm\x01\0\0\0").unwrap();
                }
                BuildStep::Copy { from, .. } if !from.exists() => {
                    std::fs::create_dir_all(from.parent().unwrap()).unwrap();
                    std::fs::write(from, b"built").unwrap();
                }
                _ => {}
            }
            run_step(step).unwrap();
        }
    }

    #[test]
    fn a_web_ui_package_carries_only_its_own_project() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let workspace = std::env::temp_dir().join(format!("bern-web-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&workspace);
        let framework = Framework::Path(root.join("crates"));
        let web = bern_backend_web::WebBrowser;
        // Both projects build into the same output directory, the gallery
        // first, with a folder of page icons left by yet another one.
        let mut built = None;
        for example in ["gallery", "planner"] {
            let config =
                bern_compiler::config::load(&root.join("examples").join(example).join("Bern.toml"))
                    .unwrap();
            let compiled = bern_compiler::compile(&config).unwrap();
            let target = config
                .targets
                .iter()
                .find(|target| target.name == "web_ui")
                .unwrap();
            let context = context(&config, &compiled, &workspace, target, &framework, false);
            for file in web.generate(&compiled.app, &context).unwrap() {
                write_if_changed(&context.output_dir.join(&file.path), &file.contents).unwrap();
            }
            write_if_changed(&context.output_dir.join("icons/site.webmanifest"), b"{}").unwrap();
            // Simulate an incremental build over an older distribution.
            write_if_changed(
                &context
                    .output_dir
                    .join(format!("bin/planner-mcp{}", std::env::consts::EXE_SUFFIX)),
                b"old helper",
            )
            .unwrap();
            place_files(&web.plan(&compiled.app, &context).unwrap().steps);
            built = Some((compiled, context));
        }
        let (compiled, context) = built.unwrap();
        let mut programs: Vec<String> = ["planner", "planner-host"]
            .iter()
            .map(|name| format!("{name}{}", std::env::consts::EXE_SUFFIX))
            .collect();
        programs.sort();
        assert_eq!(files_below(&context.output_dir.join("bin")), programs);
        for path in [
            "bindgen/bern_bindgen_bg.js",
            "bindgen/snippets/local/inline0.js",
        ] {
            write_if_changed(&context.output_dir.join(path), b"export {};").unwrap();
        }

        let package = web
            .package(
                &compiled.app,
                &context,
                &bern_target_api::Signing::default(),
            )
            .unwrap();
        place_files(&package.steps);
        let staged = files_below(&context.output_dir.join("package/planner"));
        for expected in [
            "index.html",
            "app.js",
            "app.wasm",
            "bindgen/bern_bindgen_bg.js",
            "bindgen/snippets/local/inline0.js",
            "bern.css",
            "favicon.svg",
        ] {
            assert!(staged.iter().any(|path| path == expected), "{staged:?}");
        }
        let shipped: Vec<&str> = staged
            .iter()
            .filter_map(|path| path.strip_prefix("bin/"))
            .collect();
        assert_eq!(shipped, programs);
        assert!(
            staged.iter().all(|path| !path.contains("gallery")
                && !path.starts_with("resources/")
                && !path.starts_with("icons/")
                && !path.starts_with("glue/")
                && path != "build.json"
                && path != "features.json"),
            "{staged:?}"
        );
        let _ = std::fs::remove_dir_all(&workspace);
    }

    #[test]
    fn web_app_control_is_opt_in_and_the_package_stays_static() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let workspace =
            std::env::temp_dir().join(format!("bern-web-control-{}", std::process::id()));
        let config = bern_compiler::config::load(&root.join("examples/planner/Bern.toml")).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(root.join("crates"));
        let web = bern_backend_web::WebBrowser;
        let mut target = config
            .targets
            .iter()
            .find(|t| t.name == "web_ui")
            .unwrap()
            .clone();
        target.name = "web_app".into();
        target.web_mode = Some("app".into());
        target.channels = vec!["ipc".into()];
        let context = context(&config, &compiled, &workspace, &target, &framework, false);
        let files = web.generate(&compiled.app, &context).unwrap();
        let source = |name: &str| {
            String::from_utf8(
                files
                    .iter()
                    .find(|f| f.path == Path::new(name))
                    .unwrap()
                    .contents
                    .clone(),
            )
            .unwrap()
        };
        assert!(source("glue/page/Cargo.toml").contains("features = [\"control\"]"));
        assert!(
            source("glue/control/src/cli.rs")
                .contains(&format!("{}.web", compiled.app.app.bundle_id))
        );
        assert!(!files.iter().any(|f| f.path.starts_with("glue/host")));
        for file in files {
            write_if_changed(&context.output_dir.join(file.path), &file.contents).unwrap();
        }
        place_files(&web.plan(&compiled.app, &context).unwrap().steps);
        assert_eq!(
            files_below(&context.output_dir.join("bin")),
            [format!("planner{}", std::env::consts::EXE_SUFFIX)]
        );
        write_if_changed(
            &context.output_dir.join("bindgen/snippets/local/inline0.js"),
            b"export {};",
        )
        .unwrap();
        place_files(
            &web.package(
                &compiled.app,
                &context,
                &bern_target_api::Signing::default(),
            )
            .unwrap()
            .steps,
        );
        let packaged = files_below(&context.output_dir.join("package/planner"));
        assert!(packaged.iter().any(|p| p == "control.js"));
        assert!(
            packaged
                .iter()
                .any(|p| p == "bindgen/snippets/local/inline0.js")
        );
        assert!(!packaged.iter().any(|p| p.starts_with("bin/")
            || p.starts_with("skills/")
            || p.starts_with("glue/")
            || p == "serve-bridge.py"
            || p == "control.json"));
        // Removing the channel also removes the local relay and native tools.
        let mut disabled = context.clone();
        disabled.target.channels.clear();
        let generated = web.generate(&compiled.app, &disabled).unwrap();
        assert!(!generated.iter().any(|f| f.path == Path::new("control.js")));
        place_files(&web.plan(&compiled.app, &disabled).unwrap().steps);
        assert!(!disabled.output_dir.join("bin").exists());
        assert!(!disabled.output_dir.join("serve-bridge.py").exists());
        let _ = std::fs::remove_dir_all(workspace);
    }

    fn parsed(args: &[&str]) -> Result<Options, String> {
        parse_args(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn each_command_takes_its_own_options() {
        let new = parsed(&[
            "new",
            "work/my_app",
            "--languages",
            "ja, en",
            "--bundle-id",
            "dev.me.app",
        ])
        .unwrap();
        assert_eq!(new.path, Some(PathBuf::from("work/my_app")));
        assert_eq!(
            new.languages,
            Some(vec!["ja".to_string(), "en".to_string()])
        );
        assert_eq!(new.bundle_id.as_deref(), Some("dev.me.app"));
        assert!(parsed(&["new"]).unwrap_err().contains("needs a path"));
        assert!(
            parsed(&["new", "a", "b"])
                .unwrap_err()
                .contains("unexpected argument `b`")
        );
        assert!(
            parsed(&["new", "a", "--release"])
                .unwrap_err()
                .contains("does not take `--release`")
        );

        let run = parsed(&["run", "--target", "web_app", "--release"]).unwrap();
        assert_eq!(run.target.as_deref(), Some("web_app"));
        assert!(run.release);
        assert!(parsed(&["check", "--release"]).is_err());
        assert!(parsed(&["doctor", "--target", "macos"]).is_err());
        assert!(
            parsed(&["build", "--target"])
                .unwrap_err()
                .contains("needs a value")
        );
        assert!(parsed(&["deploy"]).unwrap_err().contains("unknown command"));
    }

    #[test]
    fn web_run_port_is_optional_nonzero_and_run_only() {
        assert_eq!(parsed(&["run"]).unwrap().port, None);
        for (value, port) in [("1", 1), ("4173", 4173), ("65535", 65535)] {
            assert_eq!(parsed(&["run", "--port", value]).unwrap().port, Some(port));
        }
        for value in ["0", "-1", "65536", "abc", "4.2"] {
            assert!(
                parsed(&["run", "--port", value])
                    .unwrap_err()
                    .contains("1 to 65535")
            );
        }
        assert!(
            parsed(&["run", "--port"])
                .unwrap_err()
                .contains("needs a value")
        );
        for command in ["build", "check", "package", "doctor"] {
            assert!(
                parsed(&[command, "--port", "4173"])
                    .unwrap_err()
                    .contains("does not take `--port`")
            );
        }
    }

    #[test]
    fn run_trace_rules_are_checked_before_building() {
        assert_eq!(
            parsed(&["run", "--trace", "engine,ui,slow:16ms"])
                .unwrap()
                .trace
                .as_deref(),
            Some("engine,ui,slow:16ms")
        );
        assert!(
            parsed(&["run", "--trace", "engin"])
                .unwrap_err()
                .contains("--trace: unknown trace rule `engin`")
        );
        assert!(
            parsed(&["build", "--trace", "engine"])
                .unwrap_err()
                .contains("does not take `--trace`")
        );
    }

    #[test]
    fn device_flag_is_accepted_by_build_and_rejected_by_other_commands() {
        let build = parsed(&["build", "--target", "ios", "--device"]).unwrap();
        assert_eq!(build.command, "build");
        assert_eq!(build.target.as_deref(), Some("ios"));
        assert!(build.device);

        let default_build = parsed(&["build", "--target", "ios"]).unwrap();
        assert!(!default_build.device);

        for command in ["package", "check", "run", "doctor"] {
            assert!(
                parsed(&[command, "--device"])
                    .unwrap_err()
                    .contains("does not take `--device`"),
                "`bern {command} --device` should be rejected"
            );
        }
    }
}

#[cfg(test)]
mod module_option_tests {
    use super::*;
    #[test]
    fn every_compilation_command_accepts_repeated_and_comma_separated_exclusions() {
        for command in ["run", "build", "package", "eject", "check", "ir"] {
            let options = parse_args(
                [
                    command,
                    "--exclude-module",
                    "notes,tags",
                    "--exclude-module",
                    "tags,sync",
                ]
                .into_iter()
                .map(str::to_string),
            )
            .unwrap();
            assert_eq!(options.exclude_modules, ["notes", "tags", "sync"]);
        }
        for value in [
            "",
            "notes,",
            ",notes",
            "notes,,tags",
            "--target",
            "notes/../tags",
        ] {
            assert!(
                parse_args(
                    ["build", "--exclude-module", value]
                        .into_iter()
                        .map(str::to_string)
                )
                .is_err()
            );
        }
    }

    #[test]
    fn eject_cli_arguments_parse_and_validate() {
        let parsed = parse_args(
            [
                "eject",
                "--target",
                "macos",
                "--out",
                "/tmp/out-macos",
                "--engine",
                "prebuilt",
                "--release",
                "--with-cli",
                "--force",
            ]
            .into_iter()
            .map(str::to_string),
        )
        .unwrap();
        assert_eq!(parsed.command, "eject");
        assert_eq!(parsed.target.as_deref(), Some("macos"));
        assert_eq!(parsed.out, Some(PathBuf::from("/tmp/out-macos")));
        assert_eq!(parsed.eject_engine, Some(EjectEngine::Prebuilt));
        assert!(parsed.release);
        assert!(parsed.with_cli);
        assert!(parsed.force);

        assert!(
            parse_args(
                ["eject", "--engine", "invalid"]
                    .into_iter()
                    .map(str::to_string)
            )
            .unwrap_err()
            .contains("--engine must be `source` or `prebuilt`")
        );
    }

    #[test]
    fn engine_manifests_round_trip_unicode_paths_and_isolate_agent_settings() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let (config, settings) =
            bern_compiler::config::load_build(&repo.join("examples/agent/Bern.toml"), &[]).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(repo.join("crates"));
        let registry = registry();
        let scratch = std::env::temp_dir().join(format!("bern-glue-{}", std::process::id()));
        let engine = scratch.join("core\u{3000}e\u{301}");
        std::fs::create_dir_all(&engine).unwrap();
        std::fs::write(engine.join("Cargo.toml"), "[features]\nbern-agent = []\n").unwrap();
        let guide = scratch.join("skills").join("index");
        std::fs::create_dir_all(&guide).unwrap();
        std::fs::write(
            guide.join("SKILL.md"),
            "# 分批处理\nRead the next page until done.",
        )
        .unwrap();
        for (name, ui) in [
            ("macos", "swiftui"),
            ("macos", "gpui"),
            ("macos", "gpui-md3e"),
            ("windows", "winui3"),
            ("linux", "gtk"),
            ("linux", "qt"),
            ("android", "compose"),
            ("web_app", "web"),
            ("web_app", "web-ui"),
        ] {
            let mut target = config
                .targets
                .iter()
                .find(|t| t.name == name)
                .unwrap()
                .clone();
            if matches!(ui, "gpui" | "gpui-md3e" | "qt") {
                target.ui = Some(ui.into());
            }
            if ui == "web-ui" {
                target.web_mode = Some("ui".into());
            }
            if name == "android" {
                assert!(target.android.as_ref().unwrap().network);
            }
            let backend = registry.resolve(&target).unwrap();
            let app = compiled.app.on_platform(&target.platform);
            let mut ctx = context(&config, &compiled, &repo, &target, &framework, false);
            ctx.project_dir = scratch.clone();
            ctx.engine_path = engine.clone();
            for enabled in [true, false] {
                if !enabled {
                    ctx.target.name = "plain".into();
                }
                let request = settings.request(&ctx);
                assert_eq!(request.agent.is_some(), enabled);
                let files = backend.generate_with(&app, &request).unwrap();
                let mut engines = 0;
                for file in &files {
                    if !file.path.ends_with("Cargo.toml") {
                        continue;
                    }
                    let manifest = std::str::from_utf8(&file.contents)
                        .unwrap()
                        .parse::<toml::Table>()
                        .unwrap();
                    let deps = &manifest["dependencies"];
                    let Some(dep) = deps.get(&ctx.engine_package) else {
                        assert!(
                            deps.get("bern").is_none(),
                            "unexpected engine integration in {:?}",
                            file.path
                        );
                        continue;
                    };
                    engines += 1;
                    assert_eq!(
                        dep["path"].as_str().unwrap(),
                        bern_target_api::glue::path(&engine)
                    );
                    assert_eq!(dep.get("features").is_some(), enabled);
                    assert_eq!(deps.get("bern").is_some(), enabled);
                    if enabled {
                        assert_eq!(dep["features"][0].as_str(), Some("bern-agent"));
                        assert_eq!(
                            deps["bern"]["features"][0].as_str(),
                            Some("agent-javascript")
                        );
                    }
                }
                assert_eq!(engines, 1, "{ui}");
                let sources = files
                    .iter()
                    .filter(|file| file.path.extension().is_some_and(|ext| ext == "rs"))
                    .map(|file| String::from_utf8_lossy(&file.contents))
                    .collect::<Vec<_>>()
                    .join("\n");
                for text in [
                    "::bern::agent::configure_application(",
                    "::bern::agent::ApplicationSkills {",
                    "分批处理",
                ] {
                    assert_eq!(
                        sources.matches(text).count(),
                        usize::from(enabled),
                        "{ui}: {text}"
                    );
                }
                assert!(!sources.contains("## Calling commands"), "{ui}");
                assert!(!sources.contains("## Driving the UI"), "{ui}");
            }
        }
        std::fs::remove_dir_all(scratch).unwrap();
    }

    #[test]
    fn eject_source_produces_offline_self_contained_projects_for_all_backends() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let manifest_path = repo.join("examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest_path).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(repo.join("crates"));
        let reg = registry();
        let scratch = std::env::temp_dir().join(format!("bern-eject-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);

        // Include every backend: macOS (SwiftUI), Windows (WinUI 3), Linux (GTK 4),
        // Android (Compose), Web (DOM + WASM), plus GPUI on macOS.
        let mut target_configs = config.targets.clone();
        target_configs.push(bern_target_api::TargetConfig {
            name: "gpui_macos".into(),
            platform: "macos".into(),
            ui: Some("gpui".into()),
            web_mode: None,
            web_extension: None,
            webview: None,
            javascript: false,
            android: None,
            devices: Vec::new(),
            abis: Vec::new(),
            channels: Vec::new(),
            frontends: Vec::new(),
            web_ui: None,
            page_only: false,
            separate_packages: false,
            installer: None,
        });
        target_configs.push(bern_target_api::TargetConfig {
            name: "gpui_md3e_macos".into(),
            platform: "macos".into(),
            ui: Some("gpui-md3e".into()),
            web_mode: None,
            web_extension: None,
            webview: None,
            javascript: false,
            android: None,
            devices: Vec::new(),
            abis: Vec::new(),
            channels: Vec::new(),
            frontends: Vec::new(),
            web_ui: None,
            page_only: false,
            separate_packages: false,
            installer: None,
        });

        for target_config in &target_configs {
            let target = reg.resolve(target_config).unwrap();
            let out_dir = scratch.join(&target_config.name);
            std::fs::create_dir_all(&out_dir).unwrap();
            let mut ctx = context(&config, &compiled, &repo, target_config, &framework, false);
            ctx.output_dir = out_dir.clone();
            let app = compiled.app.on_platform(&target_config.platform);
            let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
            let opts = bern_target_api::EjectOptions {
                engine: EjectEngine::Source,
                with_cli: false,
                release: false,
                staging_dir: scratch.join("staging").join(&target_config.name),
            };
            let mut ejected = target.eject(&app, &ctx, &opts).unwrap();
            modules::configure(&mut ejected.files, &config).unwrap();
            for file in &ejected.files {
                write_if_changed(&out_dir.join(&file.path), &file.contents).unwrap();
            }
            let report = eject_rust::bundle_offline_workspace(
                &out_dir,
                &ejected.rust_root,
                &ejected.rust_manifests,
                &config,
                &repo,
                &framework,
            )
            .unwrap();
            assert!(
                report.app_crates >= 2,
                "{}: expected protocol + engine",
                target_config.name
            );
            assert!(
                report.bern_crates >= 1,
                "{}: expected vendored Bern crates",
                target_config.name
            );

            // Verify zero leftover `Do not edit` banners in generated project files
            // and zero absolute references back to the original repository inside
            // every ejected Cargo.toml.
            let repo_slash = repo.display().to_string().replace('\\', "/");
            for file in &ejected.files {
                if let Ok(text) = std::str::from_utf8(&file.contents) {
                    assert!(
                        !text.contains("Do not edit."),
                        "{}/{}: leftover generated banner",
                        target_config.name,
                        file.path.display()
                    );
                    if target_config.platform == "windows" {
                        assert!(
                            !text.to_ascii_lowercase().contains("powershell"),
                            "Windows ejected output must never embed PowerShell commands: {}",
                            file.path.display()
                        );
                    }
                }
            }
            for manifest_rel in &ejected.rust_manifests {
                let text = std::fs::read_to_string(out_dir.join(manifest_rel)).unwrap();
                assert!(
                    !text.contains(&repo_slash),
                    "{}/{}: leaked absolute path to original repo:\n{text}",
                    target_config.name,
                    manifest_rel.display()
                );
                assert!(
                    !text.contains("workspace = true"),
                    "{}/{}: unexpanded workspace inheritance:\n{text}",
                    target_config.name,
                    manifest_rel.display()
                );
            }
        }

        // Verify platform-specific IDE entry files and split UI layouts.
        assert!(
            scratch
                .join("macos/Hello.xcodeproj/project.pbxproj")
                .is_file()
        );
        assert!(scratch.join("macos/Sources/App/AppEntry.swift").is_file());
        assert!(
            scratch
                .join("macos/Sources/Windows/MainWindow.swift")
                .is_file()
        );
        assert!(scratch.join("macos/scripts/build-rust.sh").is_file());

        assert!(scratch.join("windows/Hello.sln").is_file());
        assert!(scratch.join("windows/Hello.vcxproj").is_file());
        assert!(scratch.join("windows/Hello.vcxproj.filters").is_file());
        assert!(scratch.join("windows/scripts/prepare-sdk.cmd").is_file());
        assert!(scratch.join("windows/scripts/build-rust.cmd").is_file());
        assert!(scratch.join("windows/src/ui/app_ui.inl").is_file());

        assert!(scratch.join("android/settings.gradle.kts").is_file());
        assert!(scratch.join("android/app/build.gradle.kts").is_file());
        assert!(
            scratch
                .join("android/gradle/wrapper/gradle-wrapper.properties")
                .is_file()
        );
        assert!(
            scratch
                .join("android/app/src/main/kotlin/dev/bern/hello/MainActivity.kt")
                .is_file()
        );

        assert!(scratch.join("linux/Cargo.toml").is_file());
        assert!(scratch.join("linux/src/ui/mod.rs").is_file());
        assert!(scratch.join("linux/src/ui/views/mod.rs").is_file());

        assert!(scratch.join("gpui_macos/Cargo.toml").is_file());
        assert!(scratch.join("gpui_macos/src/ui/mod.rs").is_file());
        let gpui_toml = std::fs::read_to_string(scratch.join("gpui_macos/Cargo.toml")).unwrap();
        assert!(
            gpui_toml.contains("vendor/bern/bern-gpui/vendor/gpui-pre"),
            "{gpui_toml}"
        );
        assert!(!gpui_toml.contains("bern-gpui-md3e"), "{gpui_toml}");

        assert!(scratch.join("gpui_md3e_macos/Cargo.toml").is_file());
        assert!(scratch.join("gpui_md3e_macos/src/ui/mod.rs").is_file());
        assert!(
            scratch
                .join("gpui_md3e_macos/vendor/bern/bern-gpui-md3e/Cargo.toml")
                .is_file()
        );
        let gpui_md3e_toml =
            std::fs::read_to_string(scratch.join("gpui_md3e_macos/Cargo.toml")).unwrap();
        assert!(
            gpui_md3e_toml.contains("vendor/bern/bern-gpui/vendor/gpui-pre"),
            "{gpui_md3e_toml}"
        );
        assert!(
            gpui_md3e_toml.contains("vendor/bern/bern-gpui-md3e"),
            "{gpui_md3e_toml}"
        );

        assert!(scratch.join("web_app/index.html").is_file());
        assert!(scratch.join("web_app/src/app.js").is_file());
        assert!(scratch.join("web_app/src/models.js").is_file());
        assert!(scratch.join("web_app/scripts/build-wasm.sh").is_file());

        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn eject_copies_native_views_without_external_paths() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let manifest_path = repo.join("examples/native-controls/Bern.toml");
        let config = bern_compiler::config::load(&manifest_path).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(repo.join("crates"));
        let reg = registry();
        let scratch =
            std::env::temp_dir().join(format!("bern-eject-native-views-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let repo_slash = repo.display().to_string().replace('\\', "/");

        for target_config in &config.targets {
            let target = reg.resolve(target_config).unwrap();
            let out_dir = scratch.join(&target_config.name);
            let mut ctx = context(&config, &compiled, &repo, target_config, &framework, false);
            ctx.output_dir = out_dir.clone();
            let app = compiled.app.on_platform(&target_config.platform);
            let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
            let opts = bern_target_api::EjectOptions {
                engine: EjectEngine::Source,
                with_cli: false,
                release: false,
                staging_dir: scratch.join("staging").join(&target_config.name),
            };
            let ejected = target.eject(&app, &ctx, &opts).unwrap();
            for file in &ejected.files {
                // Skip raw Cargo.toml before offline bundler rewrites them.
                if file.path.file_name().is_some_and(|n| n == "Cargo.toml") {
                    continue;
                }
                if let Ok(text) = std::str::from_utf8(&file.contents) {
                    assert!(
                        !text.contains(&repo_slash),
                        "{}/{}: leaked external project path in native view output",
                        target_config.name,
                        file.path.display()
                    );
                }
            }
        }
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn eject_copies_multi_file_native_views_without_external_paths() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let scratch = std::env::temp_dir().join(format!(
            "bern-eject-multi-native-views-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&scratch);
        let proj = scratch.join("project");
        let ui_src = proj.join("demo-ui/src");

        std::fs::create_dir_all(proj.join("demo-protocol/src")).unwrap();
        std::fs::create_dir_all(proj.join("demo-core/src")).unwrap();
        for dir in [
            "surface.swiftui",
            "surface.winui3",
            "surface.compose",
            "surface.gtk",
            "surface.gpui",
            "surface.web",
            "canvas_swift",
            "canvas_winui",
            "canvas_compose",
            "canvas_gtk",
            "canvas_gpui",
            "canvas_web",
        ] {
            std::fs::create_dir_all(ui_src.join(dir)).unwrap();
        }

        let bern_protocol = repo.join("crates/bern-protocol");
        let bern_crate = repo.join("crates/bern");
        let toml_path = |p: &Path| p.display().to_string().replace('\\', "/");

        std::fs::write(
            proj.join("Bern.toml"),
            r#"[app]
id = "multi_native"
bundle_id = "dev.bern.multinative"
version = "0.1.0"
name = { "en" = "Multi Native" }

[languages]
supported = ["en"]
default = "en"
strict = true

[protocol]
package = "demo-protocol"
source = "demo-protocol/src/lib.rs"

[engine]
package = "demo-core"
type = "demo_core::DemoEngine"

[ui]
package = "demo-ui"
sources = "demo-ui/src"
root = "app"

[targets.macos]
platform = "macos"
channels = ["ipc"]

[targets.ios]
platform = "ios"
channels = ["ipc"]

[targets.windows]
platform = "windows"
channels = ["ipc"]

[targets.linux]
platform = "linux"
channels = ["ipc"]

[targets.gpui]
ui = "gpui"
platform = "macos"
channels = ["ipc"]

[targets.android]
platform = "android"
channels = ["ipc"]

[targets.web_app]
ui = "web"
platform = "browser"
web_mode = "app"
"#,
        )
        .unwrap();

        std::fs::write(
            proj.join("demo-protocol/Cargo.toml"),
            format!(
                "[package]\nname = \"demo-protocol\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nbern-protocol = {{ path = \"{}\" }}\n",
                toml_path(&bern_protocol)
            ),
        )
        .unwrap();
        std::fs::write(
            proj.join("demo-protocol/src/lib.rs"),
            "#[bern::protocol(namespace = \"demo\", version = 1)]\npub mod demo {\n    use bern::prelude::*;\n    #[state]\n    pub struct State { pub count: i64 }\n    #[commands]\n    pub trait Commands {\n        fn ping(&mut self) -> Result<(), CommandError>;\n    }\n}\n",
        )
        .unwrap();

        std::fs::write(
            proj.join("demo-core/Cargo.toml"),
            format!(
                "[package]\nname = \"demo-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ndemo-protocol = {{ path = \"../demo-protocol\" }}\nbern = {{ path = \"{}\" }}\n",
                toml_path(&bern_crate)
            ),
        )
        .unwrap();
        std::fs::write(
            proj.join("demo-core/src/lib.rs"),
            "#[derive(Default)]\npub struct DemoEngine;\n",
        )
        .unwrap();

        std::fs::write(
            proj.join("demo-ui/Cargo.toml"),
            format!(
                "[package]\nname = \"demo-ui\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ndemo-protocol = {{ path = \"../demo-protocol\" }}\nbern = {{ path = \"{}\" }}\n",
                toml_path(&bern_crate)
            ),
        )
        .unwrap();
        std::fs::write(
            ui_src.join("lib.rs"),
            r#"use bern::prelude::*;

#[component]
pub fn app(app: demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Multi Native" }, initial: open) {
                Column(gap: 8) {
                    NativeView(
                        id: surface,
                        label: tr! { "en" => "Surface" },
                        swiftui: "surface.swiftui.swift",
                        winui3: "surface.winui3.cpp",
                        compose: "surface.compose.kt",
                        gtk: "surface.gtk.rs",
                        gpui: "surface.gpui.rs",
                        web: "surface.web.js",
                    ) {
                        NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.ping()
                    }
                    NativeView(
                        id: canvas,
                        label: tr! { "en" => "Canvas" },
                        swiftui: "canvas_swift/mod.swiftui.swift",
                        winui3: "canvas_winui/mod.winui3.cpp",
                        compose: "canvas_compose/mod.compose.kt",
                        gtk: "canvas_gtk/mod.gtk.rs",
                        gpui: "canvas_gpui/mod.gpui.rs",
                        web: "canvas_web/mod.web.js",
                    ) {
                        NativeAction(id: ping, label: tr! { "en" => "Ping" }) => app.ping()
                    }
                }
            }
        }
    }
}
"#,
        )
        .unwrap();

        // Convention A: sibling `<stem>/` companion subdirectories.
        std::fs::write(
            ui_src.join("surface.swiftui.swift"),
            "import SwiftUI\nstruct SurfaceNativeView: View {\n    let props: SurfaceNativeProps\n    let actions: SurfaceNativeActions\n    let theme: BernNativeTheme\n    var body: some View { EmptyView() }\n}\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.swiftui/HelperA.swift"),
            "// SURFACE_SWIFT_HELPER_TOKEN\nfunc surfaceSwiftHelper() -> Int { 1 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.winui3.cpp"),
            "#include \"surface.winui3/helper_a.hpp\"\ninline xaml::UIElement build(Props const&, Actions const&, Theme const&) { return controls::Border(); }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.winui3/helper_a.hpp"),
            "// SURFACE_WINUI_HELPER_TOKEN\ninline int surface_winui_helper() { return 1; }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.compose.kt"),
            "import androidx.compose.runtime.Composable\n@Composable fun NativeContent(props: Props, actions: Actions, theme: Theme) { surfaceComposeHelper() }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.compose/HelperA.kt"),
            "package com.ignored.surface\n// SURFACE_COMPOSE_HELPER_TOKEN\ninternal fun surfaceComposeHelper(): Int = 1\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.gtk.rs"),
            "#[path = \"surface.gtk/helper_a.rs\"] mod helper_a;\nuse bern_gtk::gtk;\npub fn build(_props: Props, _actions: Actions, _theme: Theme) -> gtk::Box { let _ = helper_a::value(); gtk::Box::new(gtk::Orientation::Vertical, 0) }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.gtk/helper_a.rs"),
            "// SURFACE_GTK_HELPER_TOKEN\npub fn value() -> i32 { 1 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.gpui.rs"),
            "#[path = \"surface.gpui/helper_a.rs\"] mod helper_a;\nuse bern_gpui::gpui::*;\npub fn render(_props: Props, _actions: Actions, _theme: Theme) -> impl IntoElement { let _ = helper_a::value(); div() }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.gpui/helper_a.rs"),
            "// SURFACE_GPUI_HELPER_TOKEN\npub fn value() -> i32 { 1 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.web.js"),
            "import { surfaceWebHelper } from './surface.web/helper_a.js';\nexport function mount() { surfaceWebHelper(); return document.createElement('div'); }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("surface.web/helper_a.js"),
            "// SURFACE_WEB_HELPER_TOKEN\nexport function surfaceWebHelper() { return 1; }\n",
        )
        .unwrap();

        // Convention B: dedicated directory with `mod.<backend>.<ext>`.
        std::fs::write(
            ui_src.join("canvas_swift/mod.swiftui.swift"),
            "import SwiftUI\nstruct CanvasNativeView: View {\n    let props: CanvasNativeProps\n    let actions: CanvasNativeActions\n    let theme: BernNativeTheme\n    var body: some View { EmptyView() }\n}\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_swift/HelperB.swift"),
            "// CANVAS_SWIFT_HELPER_TOKEN\nfunc canvasSwiftHelper() -> Int { 2 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_winui/mod.winui3.cpp"),
            "#include \"helper_b.hpp\"\ninline xaml::UIElement build(Props const&, Actions const&, Theme const&) { return controls::Border(); }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_winui/helper_b.hpp"),
            "// CANVAS_WINUI_HELPER_TOKEN\ninline int canvas_winui_helper() { return 2; }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_compose/mod.compose.kt"),
            "import androidx.compose.runtime.Composable\n@Composable fun NativeContent(props: Props, actions: Actions, theme: Theme) { canvasComposeHelper() }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_compose/HelperB.kt"),
            "package com.ignored.canvas\n// CANVAS_COMPOSE_HELPER_TOKEN\ninternal fun canvasComposeHelper(): Int = 2\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_gtk/mod.gtk.rs"),
            "mod helper_b;\nuse bern_gtk::gtk;\npub fn build(_props: Props, _actions: Actions, _theme: Theme) -> gtk::Box { let _ = helper_b::value(); gtk::Box::new(gtk::Orientation::Vertical, 0) }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_gtk/helper_b.rs"),
            "// CANVAS_GTK_HELPER_TOKEN\npub fn value() -> i32 { 2 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_gpui/mod.gpui.rs"),
            "mod helper_b;\nuse bern_gpui::gpui::*;\npub fn render(_props: Props, _actions: Actions, _theme: Theme) -> impl IntoElement { let _ = helper_b::value(); div() }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_gpui/helper_b.rs"),
            "// CANVAS_GPUI_HELPER_TOKEN\npub fn value() -> i32 { 2 }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_web/mod.web.js"),
            "import { canvasWebHelper } from './helper_b.js';\nexport function mount() { canvasWebHelper(); return document.createElement('div'); }\n",
        )
        .unwrap();
        std::fs::write(
            ui_src.join("canvas_web/helper_b.js"),
            "// CANVAS_WEB_HELPER_TOKEN\nexport function canvasWebHelper() { return 2; }\n",
        )
        .unwrap();

        let config = bern_compiler::config::load(&proj.join("Bern.toml")).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
            panic!(
                "compile failed:\n{}",
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        });
        let framework = Framework::Path(repo.join("crates"));
        let reg = registry();
        let proj_canon = proj.canonicalize().unwrap_or_else(|_| proj.clone());
        let proj_slash = proj.display().to_string().replace('\\', "/");
        let proj_canon_slash = proj_canon.display().to_string().replace('\\', "/");
        let repo_slash = repo.display().to_string().replace('\\', "/");

        for target_config in &config.targets {
            let target = reg.resolve(target_config).unwrap();
            let out_dir = scratch.join("out").join(&target_config.name);
            let mut ctx = context(&config, &compiled, &repo, target_config, &framework, false);
            ctx.output_dir = out_dir.clone();
            let app = compiled.app.on_platform(&target_config.platform);
            let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
            let opts = bern_target_api::EjectOptions {
                engine: EjectEngine::Source,
                with_cli: false,
                release: false,
                staging_dir: scratch.join("staging").join(&target_config.name),
            };
            let ejected = target.eject(&app, &ctx, &opts).unwrap();

            let (expected_a, expected_b) = match target.descriptor().ui {
                "swiftui" => ("SURFACE_SWIFT_HELPER_TOKEN", "CANVAS_SWIFT_HELPER_TOKEN"),
                "winui3" => ("SURFACE_WINUI_HELPER_TOKEN", "CANVAS_WINUI_HELPER_TOKEN"),
                "compose" => (
                    "SURFACE_COMPOSE_HELPER_TOKEN",
                    "CANVAS_COMPOSE_HELPER_TOKEN",
                ),
                "gtk" => ("SURFACE_GTK_HELPER_TOKEN", "CANVAS_GTK_HELPER_TOKEN"),
                "gpui" => ("SURFACE_GPUI_HELPER_TOKEN", "CANVAS_GPUI_HELPER_TOKEN"),
                "web" => ("SURFACE_WEB_HELPER_TOKEN", "CANVAS_WEB_HELPER_TOKEN"),
                other => panic!("unexpected backend ui `{other}`"),
            };

            let mut found_a = false;
            let mut found_b = false;
            for file in &ejected.files {
                // Skip raw Cargo.toml before offline bundler rewrites them.
                if file.path.file_name().is_some_and(|n| n == "Cargo.toml") {
                    continue;
                }
                if let Ok(text) = std::str::from_utf8(&file.contents) {
                    if text.contains(expected_a) {
                        found_a = true;
                    }
                    if text.contains(expected_b) {
                        found_b = true;
                    }
                    assert!(
                        !text.contains(&proj_slash)
                            && !text.contains(&proj_canon_slash)
                            && !text.contains(&repo_slash),
                        "{}/{}: leaked external project path in ejected multi-file native view output",
                        target_config.name,
                        file.path.display()
                    );
                }
            }
            assert!(
                found_a,
                "{}: missing Convention A (<stem>/) companion token `{expected_a}` in ejected files",
                target_config.name
            );
            assert!(
                found_b,
                "{}: missing Convention B (mod.<backend>.<ext>) companion token `{expected_b}` in ejected files",
                target_config.name
            );
        }

        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn eject_prebuilt_mode_excludes_rust_sources_and_rejects_rust_frontends() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let manifest_path = repo.join("examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest_path).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(repo.join("crates"));
        let reg = registry();
        let scratch =
            std::env::temp_dir().join(format!("bern-eject-prebuilt-{}", std::process::id()));

        for name in ["macos", "windows", "web_app"] {
            let tc = config.targets.iter().find(|t| t.name == name).unwrap();
            let target = reg.resolve(tc).unwrap();
            assert!(target.supports_prebuilt_eject(), "{name}");
            let mut ctx = context(&config, &compiled, &repo, tc, &framework, true);
            ctx.output_dir = scratch.join(name);
            let app = compiled.app.on_platform(&tc.platform);
            let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
            let opts = bern_target_api::EjectOptions {
                engine: EjectEngine::Prebuilt,
                with_cli: false,
                release: true,
                staging_dir: scratch.join("staging").join(name),
            };
            let ejected = target.eject(&app, &ctx, &opts).unwrap();
            assert!(
                ejected.rust_manifests.is_empty(),
                "{name}: prebuilt must not vendor rust manifests"
            );
            assert!(
                !ejected.prebuilt_steps.is_empty(),
                "{name}: prebuilt must provide build steps"
            );
            assert!(
                ejected.files.iter().all(|f| !f.path.starts_with("rust")),
                "{name}: prebuilt must not emit rust/ files into the ejected project"
            );
        }

        let linux_tc = config.targets.iter().find(|t| t.name == "linux").unwrap();
        let linux_target = reg.resolve(linux_tc).unwrap();
        assert!(!linux_target.supports_prebuilt_eject());
        let mut ctx = context(&config, &compiled, &repo, linux_tc, &framework, false);
        ctx.output_dir = scratch.join("linux");
        let app = compiled.app.on_platform(&linux_tc.platform);
        let opts = bern_target_api::EjectOptions {
            engine: EjectEngine::Prebuilt,
            with_cli: false,
            release: false,
            staging_dir: scratch.join("staging/linux"),
        };
        assert!(linux_target.eject(&app, &ctx, &opts).is_err());
    }

    #[test]
    fn eject_showcase_has_unique_swift_and_kotlin_basenames() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let manifest_path = repo.join("examples/showcase/Bern.toml");
        let config = bern_compiler::config::load(&manifest_path).unwrap();
        let compiled = bern_compiler::compile(&config).unwrap();
        let framework = Framework::Path(repo.join("crates"));
        let reg = registry();
        let scratch =
            std::env::temp_dir().join(format!("bern-eject-showcase-names-{}", std::process::id()));

        for (target_name, ext) in [("macos", "swift"), ("android", "kt")] {
            let tc = config
                .targets
                .iter()
                .find(|t| t.name == target_name)
                .unwrap();
            let target = reg.resolve(tc).unwrap();
            let mut ctx = context(&config, &compiled, &repo, tc, &framework, false);
            ctx.output_dir = scratch.join(target_name);
            let app = compiled.app.on_platform(&tc.platform);
            let app = bern_target_api::style::for_platforms(&app, target.descriptor().platforms);
            let opts = bern_target_api::EjectOptions {
                engine: EjectEngine::Source,
                with_cli: false,
                release: false,
                staging_dir: scratch.join("staging").join(target_name),
            };
            let ejected = target.eject(&app, &ctx, &opts).unwrap();
            let mut seen = BTreeSet::new();
            for file in &ejected.files {
                if file.path.extension().and_then(|e| e.to_str()) != Some(ext) {
                    continue;
                }
                // For Android, skip `dev/bern/runtime/` which lives in a separate package.
                if file.path.to_string_lossy().contains("dev/bern/runtime") {
                    continue;
                }
                let basename = file
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                assert!(
                    seen.insert(basename.clone()),
                    "{target_name}: duplicate .{ext} basename `{basename}` ({})",
                    file.path.display()
                );
            }
        }
    }
}
