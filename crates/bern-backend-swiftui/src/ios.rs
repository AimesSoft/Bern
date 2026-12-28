//! The `swiftui + ios` target.
//!
//! The same generated SwiftUI as on macOS, in the one scene an iOS app has:
//! windows are virtual, the primary filling the scene and the others shown
//! as sheets over it. The engine runs in the app process, linked as a
//! static library built for the iOS simulator; the application CLI
//! is built for the Mac and reaches the app in the simulator through
//! the IPC channel. The package builds the app again for devices.

use crate::swift::{Generator, Platform};
use crate::{check_swiftui, component_names, glue, ios16, product_name, resources, swift_build};
use bern_ir::IR_VERSION;
use bern_ir::{Application, WindowInitial};
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, SimulatedSystem, Target, TargetConfig, TargetDescriptor, WindowCapabilities, icon,
    skill,
};
use std::path::{Path, PathBuf};

/// Minimum iOS: the release with Observation and the standard components
/// the runtime uses, as macOS 14 is on the Mac.
pub const MINIMUM_IOS: &str = "17.0";

/// Name of the application icon in the asset catalog.
pub const ICON_NAME: &str = "AppIcon";

const RUNTIME: &str = include_str!("../templates/BernRuntime.swift");
const MEDIA: &str = include_str!("../templates/BernMedia.swift");
const STYLE: &str = include_str!("../templates/BernStyle.swift");
pub(crate) const UIKIT_TEMPLATE: &str = include_str!("../templates/BernUIKit.swift");
const UIKIT: &str = UIKIT_TEMPLATE;
const HEADER: &str = include_str!("../templates/bern.h");

pub(crate) fn simulator_rust_target() -> &'static str {
    architectures().1
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum IosFrontendKind {
    Current,
    Ios16,
}

impl IosFrontendKind {
    pub(crate) fn minimum(self) -> &'static str {
        match self {
            Self::Current => MINIMUM_IOS,
            Self::Ios16 => ios16::MINIMUM,
        }
    }
}

pub(crate) fn frontends(target: &TargetConfig) -> IosFrontendKind {
    match FrontEnds::of(target) {
        FrontEnds::Ios16 => IosFrontendKind::Ios16,
        FrontEnds::Current | FrontEnds::Both | FrontEnds::Separate => IosFrontendKind::Current,
    }
}

/// Static Swift template sources compiled into the app before the split
/// generated sources under `Sources/Generated/`.
const TEMPLATE_SOURCES: &[&str] = &[
    "BernRuntime.swift",
    "BernMedia.swift",
    "BernStyle.swift",
    "BernUIKit.swift",
];

/// The framework of the front end of iOS 17 and later, in an app of both.
const UI_FRAMEWORK: &str = "BernUI17";

/// The framework of the engine, which both front ends of an app share.
const ENGINE_FRAMEWORK: &str = "BernEngine";

/// What a target builds, from its `frontends`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FrontEnds {
    /// The front end of iOS 17 and later, the engine linked in.
    Current,
    /// The front end of iOS 16, which also runs on later systems.
    Ios16,
    /// The executable is the front end of iOS 16; the other is a framework
    /// loaded on iOS 17 and later, and the engine a framework of both.
    Both,
    /// Two apps, each the one front end with the engine linked in: the
    /// build makes the app of iOS 17 and later, and the package both.
    Separate,
}

impl FrontEnds {
    fn of(target: &TargetConfig) -> Self {
        let named = |name: &str| target.frontends.iter().any(|frontend| frontend == name);
        match (named("swiftui"), named("swiftui-16")) {
            (_, false) => Self::Current,
            (false, true) => Self::Ios16,
            (true, true) if target.separate_packages => Self::Separate,
            (true, true) => Self::Both,
        }
    }

    /// The earliest system the app runs on.
    fn minimum(self) -> &'static str {
        match self {
            Self::Current | Self::Separate => MINIMUM_IOS,
            Self::Ios16 | Self::Both => ios16::MINIMUM,
        }
    }

    /// The earliest system the engine is built for.
    fn engine_minimum(self) -> &'static str {
        match self {
            Self::Current => MINIMUM_IOS,
            _ => ios16::MINIMUM,
        }
    }
}

/// A framework's executable in `frameworks`.
fn framework(frameworks: &Path, name: &str) -> PathBuf {
    frameworks.join(format!("{name}.framework")).join(name)
}

/// The `xcrun` arguments that link the engine in `rust_output` into its
/// framework, which shows the bridge's functions and nothing else.
fn engine_link(sdk: &str, triple: &str, rust_output: &Path, frameworks: &Path) -> Vec<String> {
    let path = |path: &Path| path.display().to_string();
    vec![
        "--sdk".to_string(),
        sdk.into(),
        "clang".into(),
        "-dynamiclib".into(),
        "-target".into(),
        triple.into(),
        format!(
            "-Wl,-force_load,{}",
            path(&rust_output.join("libbern_app.a"))
        ),
        format!("@{}", path(&crate::native_libs_file(rust_output))),
        "-Wl,-dead_strip".into(),
        "-Wl,-exported_symbol,_bern_*".into(),
        "-Wl,-no_warn_duplicate_libraries".into(),
        "-install_name".into(),
        format!("@rpath/{ENGINE_FRAMEWORK}.framework/{ENGINE_FRAMEWORK}"),
        "-o".into(),
        path(&framework(frameworks, ENGINE_FRAMEWORK)),
    ]
}

/// The asset catalog with the application icon, outside the bundle.
const ASSETS: &str = "Assets.xcassets";

/// The Rust target of iPhones and iPads, which the package is built for.
const DEVICE_TARGET: &str = "aarch64-apple-ios";

pub struct SwiftUiIos;

/// The shared SwiftUI features plus the browsing modes of iOS WebKit.
fn features() -> &'static [&'static str] {
    static FEATURES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    FEATURES.get_or_init(|| {
        crate::FEATURES
            .iter()
            .copied()
            .chain([bern_target_api::feature::WEB_CONTENT_MODE])
            .collect()
    })
}

/// The simulator's architecture as Swift and Rust name it, and the Rust
/// target of the Mac, which runs the command line tools.
fn architectures() -> (&'static str, &'static str, &'static str) {
    match std::env::consts::ARCH {
        "x86_64" => ("x86_64", "x86_64-apple-ios", "x86_64-apple-darwin"),
        _ => ("arm64", "aarch64-apple-ios-sim", "aarch64-apple-darwin"),
    }
}

impl Target for SwiftUiIos {
    fn build_hosts(&self) -> &'static [&'static str] {
        &["macos"]
    }

    fn descriptor(&self) -> TargetDescriptor {
        TargetDescriptor {
            styles: crate::style::SUPPORT,
            motion: crate::MOTION,
            window_chrome: true,
            text_marks: true,
            dynamic_items: true,
            features: features(),
            id: "swiftui-ios",
            ui: "swiftui",
            platforms: &["ios"],
            version: env!("CARGO_PKG_VERSION"),
            ir_versions: IR_VERSION..=IR_VERSION,
            color_source: ColorSource::Native,
            components: component_names(),
            windows: WindowCapabilities {
                native: false,
                virtual_windows: true,
                floating: false,
            },
            channels: &["ipc"],
            media: Some(MediaSupport {
                contract_versions: bern_media::MEDIA_CONTRACT_VERSION
                    ..=bern_media::MEDIA_CONTRACT_VERSION,
                backend: "avfoundation",
                backend_version: "1",
                presenter: "avplayerlayer",
                presenter_version: "1",
                background_playback: true,
                multi_view: true,
            }),
        }
    }

    fn check(&self, app: &Application, config: &TargetConfig) -> Vec<Diagnostic> {
        let app = &bern_target_api::svg::prepare(app, config);
        let mut diagnostics = check_swiftui(self, app, config, Platform::Ios);
        for window in &app.windows.windows {
            if window.id == app.windows.primary && window.initial != WindowInitial::Open {
                diagnostics.push(Diagnostic::error(format!(
                    "window `{}`: the primary window fills the iOS app's scene from launch; declare `initial: open`",
                    window.id
                )));
            }
        }
        diagnostics
    }

    fn generate(
        &self,
        app: &Application,
        context: &BuildContext,
    ) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
        self.generate_with(app, &context.with_agent(None))
    }

    fn generate_with(
        &self,
        app: &Application,
        context: &bern_target_api::BuildRequest<'_>,
    ) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        bern_target_api::svg::validate(app, context)?;
        let product = product_name(app);
        let bundle = PathBuf::from(format!("{product}.app"));
        let frontends = FrontEnds::of(&context.target);
        let app_icons = crate::app_icon_contours(app, context)?;
        let devices = ios_devices(&context.target);
        let mut files = swift_sources(app, frontends, app_icons);
        files.extend([
            GeneratedFile::text("Sources/bern.h", HEADER),
            GeneratedFile::text("glue/Cargo.toml", glue::cargo_toml(context, app)),
            GeneratedFile::text("glue/src/lib.rs", glue::lib_rs(context, app, Platform::Ios)),
            GeneratedFile::text("tools/Cargo.toml", glue::tools_cargo_toml(context, app)),
            GeneratedFile::text("tools/src/cli.rs", glue::cli_rs(context, app)),
            GeneratedFile::text(
                bundle.join("Info.plist"),
                resources::info_plist_ios_for_devices(app, &product, frontends.minimum(), &devices),
            ),
        ]);
        files.extend(resources::simulator_keychain_file(app, context));
        let lock = context.workspace_dir.join("Cargo.lock");
        if let Ok(contents) = std::fs::read(&lock) {
            for lock_path in ["glue/Cargo.lock", "tools/Cargo.lock"] {
                if !context.output_dir.join(lock_path).exists() {
                    files.push(GeneratedFile {
                        path: lock_path.into(),
                        contents: contents.clone(),
                    });
                }
            }
        }
        // An iOS bundle keeps its localizations at its top.
        for (path, table) in resources::localization_files(app) {
            files.push(GeneratedFile::text(bundle.join(path), table));
        }
        // The icon: a declared Icon Composer document beside the asset
        // catalog, a declared `.appiconset` as it is (with its dark and
        // tinted images), a declared PNG, or the Bern logo on a full square,
        // which iOS cuts to its rounded shape. `actool` compiles it into
        // the bundle's asset catalog.
        let failed = |message: String| vec![Diagnostic::error(message)];
        let set = PathBuf::from(ASSETS).join(format!("{ICON_NAME}.appiconset"));
        files.push(GeneratedFile::text(
            PathBuf::from(ASSETS).join("Contents.json"),
            "{\n  \"info\" : {\n    \"author\" : \"bern\",\n    \"version\" : 1\n  }\n}\n",
        ));
        if let Some(document) = crate::icon_document(app, "ios", &context.project_dir) {
            files.extend(crate::icon_document_files(
                &document,
                &PathBuf::from(format!("{ICON_NAME}.icon")),
            )?);
        } else if let icon::Source::Native(dir) = icon::source(app, "ios", &context.project_dir) {
            for file in icon::app_icon_set(&dir)
                .map_err(|message| failed(format!("the iOS icon {} {message}", dir.display())))?
            {
                let contents = std::fs::read(dir.join(&file)).map_err(|error| {
                    failed(format!(
                        "cannot read {}: {error}",
                        dir.join(&file).display()
                    ))
                })?;
                files.push(GeneratedFile {
                    path: set.join(file),
                    contents,
                });
            }
        } else {
            let images = icon::images(app, "ios", &context.project_dir, icon::Shape::Masked)
                .map_err(failed)?;
            let dark_png = match icon::dark_source(app, "ios", &context.project_dir) {
                Some(icon::Source::Png(_)) => icon::dark_images(app, "ios", &context.project_dir)
                    .map_err(failed)?
                    .map(|imgs| icon::largest(&imgs).png.to_vec()),
                _ => None,
            };
            let dark_entry = if dark_png.is_some() {
                format!(
                    ",\n    {{\n      \"appearances\" : [\n        {{\n          \"appearance\" : \"luminosity\",\n          \"value\" : \"dark\"\n        }}\n      ],\n      \"filename\" : \"{ICON_NAME}-dark.png\",\n      \"idiom\" : \"universal\",\n      \"platform\" : \"ios\",\n      \"size\" : \"1024x1024\"\n    }}"
                )
            } else {
                String::new()
            };
            files.push(GeneratedFile::text(
                set.join("Contents.json"),
                format!(
                    "{{\n  \"images\" : [\n    {{\n      \"filename\" : \"{ICON_NAME}.png\",\n      \"idiom\" : \"universal\",\n      \"platform\" : \"ios\",\n      \"size\" : \"1024x1024\"\n    }}{dark_entry}\n  ],\n  \"info\" : {{\n    \"author\" : \"bern\",\n    \"version\" : 1\n  }}\n}}\n"
                ),
            ));
            files.push(GeneratedFile {
                path: set.join(format!("{ICON_NAME}.png")),
                contents: icon::largest(&images).png.to_vec(),
            });
            if let Some(contents) = dark_png {
                files.push(GeneratedFile {
                    path: set.join(format!("{ICON_NAME}-dark.png")),
                    contents,
                });
            }
        }
        // The icons `WindowSet(icon:)` switches to, under their asset names:
        // an Icon Composer document beside the catalog, a declared
        // `.appiconset` as it is, or a 1024-pixel PNG in a set of its own.
        for (name, source) in crate::alternate_icons(app, "ios", &context.project_dir)? {
            let asset = crate::alternate_icon(&name);
            let set = PathBuf::from(ASSETS).join(format!("{asset}.appiconset"));
            match source {
                icon::Source::Native(path) if icon::is_icon_document(&path) => {
                    files.extend(crate::icon_document_files(
                        &path,
                        &PathBuf::from(format!("{asset}.icon")),
                    )?);
                }
                icon::Source::Native(dir) => {
                    for file in icon::app_icon_set(&dir).map_err(|message| {
                        failed(format!("the iOS icon {} {message}", dir.display()))
                    })? {
                        let contents = std::fs::read(dir.join(&file)).map_err(|error| {
                            failed(format!(
                                "cannot read {}: {error}",
                                dir.join(&file).display()
                            ))
                        })?;
                        files.push(GeneratedFile {
                            path: set.join(file),
                            contents,
                        });
                    }
                }
                icon::Source::Png(path) => {
                    let contents = std::fs::read(&path).map_err(|error| {
                        failed(format!("cannot read {}: {error}", path.display()))
                    })?;
                    if icon::png_size(&contents) != Some((1024, 1024)) {
                        return Err(failed(format!(
                            "the iOS icon {} is not 1024 × 1024 pixels; an alternate icon takes that size",
                            path.display()
                        )));
                    }
                    files.push(GeneratedFile::text(
                        set.join("Contents.json"),
                        format!(
                            "{{\n  \"images\" : [\n    {{\n      \"filename\" : \"{asset}.png\",\n      \"idiom\" : \"universal\",\n      \"platform\" : \"ios\",\n      \"size\" : \"1024x1024\"\n    }}\n  ],\n  \"info\" : {{\n    \"author\" : \"bern\",\n    \"version\" : 1\n  }}\n}}\n"
                        ),
                    ));
                    files.push(GeneratedFile {
                        path: set.join(format!("{asset}.png")),
                        contents,
                    });
                }
                icon::Source::Logo => {}
            }
        }
        let (architecture, _, _) = architectures();
        let media = self
            .descriptor()
            .media
            .filter(|_| app.uses_media())
            .map(|media| {
                serde_json::json!({
                    "contract": bern_media::MEDIA_CONTRACT_VERSION,
                    "backend": media.backend,
                    "backend_version": media.backend_version,
                    "presenter": media.presenter,
                    "presenter_version": media.presenter_version,
                    "players": app.players.iter().map(|player| &player.id).collect::<Vec<_>>(),
                })
            });
        let manifest = serde_json::json!({
            "target": self.descriptor().id,
            "ui": "swiftui",
            "platform": "ios",
            "destination": if context.device { "device" } else { "simulator" },
            "ir_version": app.ir_version,
            "generator": "bern-backend-swiftui",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "minimum_ios": FrontEnds::of(&context.target).minimum(),
            "architecture": if context.device { "arm64" } else { architecture },
            "profile": if context.release { "release" } else { "debug" },
            "engine_deployment": "in-process",
            "ui_bridge": "c-abi",
            "windows": "virtual",
            "channels": context.target.channels,
            "color_source": "native",
            "protocol": app.protocol.namespace,
            "protocol_fingerprint": format!("{:016x}", app.protocol.fingerprint()),
            "languages": app.languages.supported,
            "media": media,
            "resources": app.resources.iter().map(|resource| &resource.name).collect::<Vec<_>>(),
            "app_bundle": if context.device { PathBuf::from("device").join(&bundle) } else { bundle },
        });
        files.push(GeneratedFile::text(
            "build.json",
            serde_json::to_string_pretty(&manifest).expect("manifest"),
        ));
        if FrontEnds::of(&context.target) == FrontEnds::Current {
            files.extend(crate::native_swift_generated(app, context));
        }
        files.extend(bern_target_api::svg::static_files(app, context)?);
        bern_target_api::script::configure(&mut files, context);
        Ok(files)
    }

    fn package_requires_plan(&self, _context: &BuildContext) -> bool {
        false
    }

    fn plan(
        &self,
        app: &Application,
        context: &BuildContext,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        self.plan_with(app, &context.with_agent(None))
    }

    fn plan_with(
        &self,
        app: &Application,
        context: &bern_target_api::BuildRequest<'_>,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let output = &context.output_dir;
        let profile = if context.release { "release" } else { "debug" };
        let glue_target = context.workspace_dir.join("target/bern-glue");
        let path = |path: &std::path::Path| path.display().to_string();
        let cargo = |what: &str, target: &str| {
            let mut args = vec![
                "build".to_string(),
                what.into(),
                "--manifest-path".into(),
                path(&output.join("glue/Cargo.toml")),
                "--target".into(),
                target.into(),
                "--target-dir".into(),
                path(&glue_target),
            ];
            if context.release {
                args.push("--release".into());
            }
            args
        };
        let frontends = FrontEnds::of(&context.target);
        let minimum = frontends.minimum();
        let run =
            |description: &str, program: &str, args: Vec<String>, env: Vec<(String, String)>| {
                BuildStep::Run {
                    description: description.into(),
                    program: program.into(),
                    args,
                    cwd: output.clone(),
                    env,
                }
            };

        if context.device {
            return plan_device(app, context, &product, frontends, minimum, profile);
        }

        let bundle = output.join(format!("{product}.app"));
        let (architecture, rust_target, host_target) = architectures();
        let rust_output = glue_target.join(rust_target).join(profile);
        // The command line tools are for the computer that builds and need
        // no engine, so they build without what the engine links for a device.
        let tools_target = context.workspace_dir.join("target/bern-tools");
        let host_output = tools_target.join(host_target).join(profile);
        let cli = app.app.id.replace('_', "-");
        let executable = bundle.join(&product);
        let frameworks = bundle.join("Frameworks");
        let mut extra_linker_args = Vec::new();
        resources::link_simulator_keychain(context, &mut extra_linker_args);
        let linked_symbols = bundle.join(format!("{product}.dSYM"));
        let symbols = output.join(format!("{product}.app.dSYM"));

        let mut steps = prune_ios_generated_steps(app, output, frontends);
        steps.extend([
            BuildStep::Run {
                description: "Build the Rust engine and bridge for the iOS simulator".into(),
                program: "cargo".into(),
                args: crate::listing_native_libs(
                    &cargo("--lib", rust_target),
                    &crate::native_libs_file(&rust_output),
                ),
                cwd: output.join("glue"),
                env: vec![(
                    "IPHONEOS_DEPLOYMENT_TARGET".to_string(),
                    frontends.engine_minimum().to_string(),
                )],
            },
            BuildStep::Run {
                description: "Build the command line tools for this Mac".into(),
                program: "cargo".into(),
                args: {
                    let mut args = vec![
                        "build".to_string(),
                        "--manifest-path".into(),
                        output.join("tools/Cargo.toml").display().to_string(),
                        "--target-dir".into(),
                        tools_target.display().to_string(),
                        "--target".into(),
                        host_target.into(),
                    ];
                    if context.release {
                        args.push("--release".into());
                    }
                    args
                },
                cwd: output.join("tools"),
                env: vec![(
                    "MACOSX_DEPLOYMENT_TARGET".to_string(),
                    crate::MINIMUM_MACOS.to_string(),
                )],
            },
            BuildStep::CreateDir {
                path: bundle.clone(),
            },
            // Declared resources ship at the top of the bundle next to the
            // localizations and Info.plist; the steps below add the rest.
            BuildStep::Mirror {
                dir: bundle.clone(),
                files: app
                    .resources
                    .iter()
                    .map(|resource| {
                        (
                            bern_target_api::svg::resource_path(context, &resource.name),
                            PathBuf::from(&resource.name),
                        )
                    })
                    .collect(),
                keep: resources::localization_files(app)
                    .into_iter()
                    .map(|(path, _)| path)
                    .chain([PathBuf::from("Info.plist")])
                    .collect(),
            },
        ]);
        if let Some(step) = icon_scale_step(app, context)? {
            steps.push(step);
        }
        steps.extend([
            run(
                "Compile the icon",
                "xcrun",
                actool(app, context, &bundle, "iphonesimulator")?,
                vec![],
            ),
            BuildStep::RemoveIfExists {
                path: symbols.clone(),
            },
        ]);
        if frontends == FrontEnds::Both {
            let ui = framework(&frameworks, UI_FRAMEWORK);
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.extend([
                    BuildStep::CreateDir { path: dir.clone() },
                    BuildStep::Copy {
                        from: output.join(format!("Frameworks/{name}.plist")),
                        to: dir.join("Info.plist"),
                    },
                ]);
            }
            steps.push(run(
                "Link the engine into its framework",
                "xcrun",
                engine_link(
                    "iphonesimulator",
                    &format!("{architecture}-apple-ios{minimum}-simulator"),
                    &rust_output,
                    &frameworks,
                ),
                vec![],
            ));
            steps.extend(swift_compile_steps(
                app,
                &product,
                context,
                "iphonesimulator",
                &format!("{architecture}-apple-ios{MINIMUM_IOS}-simulator"),
                &rust_output,
                &ui,
                frontends,
                Part::Ui17,
                "Compile the front end of iOS 17 and later",
                &format!("iphonesimulator-ui17-{profile}"),
                Vec::new(),
            ));
            steps.extend([
                // As the executable's: beside the bundle.
                BuildStep::RemoveIfExists {
                    path: output.join(format!("{UI_FRAMEWORK}.framework.dSYM")),
                },
                run(
                    "Move the framework's debug symbols out of the bundle",
                    "mv",
                    vec![
                        path(&ui.with_extension("dSYM")),
                        path(&output.join(format!("{UI_FRAMEWORK}.framework.dSYM"))),
                    ],
                    vec![],
                ),
            ]);
            if context.release {
                for binary in [ui, framework(&frameworks, ENGINE_FRAMEWORK)] {
                    steps.push(run(
                        "Strip the symbols the dSYM keeps from a framework",
                        "xcrun",
                        vec!["strip".into(), "-S".into(), "-x".into(), path(&binary)],
                        vec![],
                    ));
                }
            }
        }
        steps.extend(swift_compile_steps(
            app,
            &product,
            context,
            "iphonesimulator",
            &format!("{architecture}-apple-ios{minimum}-simulator"),
            &rust_output,
            &executable,
            frontends,
            Part::App,
            "Compile the SwiftUI frontend",
            &format!("iphonesimulator-app-{profile}"),
            extra_linker_args,
        ));
        steps.push(
            // swiftc writes the dSYM next to the executable, inside the
            // bundle; it goes beside the bundle instead.
            run(
                "Move the debug symbols out of the bundle",
                "mv",
                vec![path(&linked_symbols), path(&symbols)],
                vec![],
            ),
        );
        if context.release {
            steps.push(run(
                "Strip the symbols the dSYM keeps from the executable",
                "xcrun",
                vec!["strip".into(), "-S".into(), "-x".into(), path(&executable)],
                vec![],
            ));
        }
        steps.extend([
            BuildStep::program_dir(output.join("bin"), [&cli]),
            BuildStep::Copy {
                from: host_output.join(&cli),
                to: output.join("bin").join(&cli),
            },
        ]);
        if frontends == FrontEnds::Both {
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.push(run(
                    "Sign a framework for the simulator",
                    "codesign",
                    vec!["--force".into(), "--sign".into(), "-".into(), path(&dir)],
                    vec![],
                ));
            }
        }
        steps.push(run(
            "Sign the app for the simulator",
            "codesign",
            vec!["--force".into(), "--sign".into(), "-".into(), path(&bundle)],
            vec![],
        ));
        // The agent skill beside `bin/`, where the app listens.
        let listens = skill::listens(&context.target.channels);
        let place = listens.then(|| {
            skill::Place::beside_bin(app, false).connect(skill::simulator_connect(app, "ios"))
        });
        steps.extend(skill::steps(app, output, place.as_ref()));
        let mut products = vec![bundle.clone(), output.join("bin").join(&cli), symbols];
        if listens {
            products.push(output.join(skill::path(app)));
        }
        Ok(BuildPlan {
            steps,
            notes: Vec::new(),
            run: Some(Run::Simulator {
                app: bundle,
                bundle_id: app.app.bundle_id.clone(),
                system: SimulatedSystem::Ios,
            }),
            products,
        })
    }

    /// An `.ipa` for iPhones and iPads: the bundle the build made, with the
    /// engine, the frontend and the icons built again for devices, signed
    /// ad hoc. iOS installs it once a tool signs it again, with an Apple ID
    /// (AltStore, Sideloadly) or a developer certificate.
    fn package(
        &self,
        app: &Application,
        context: &BuildContext,
        _signing: &Signing,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let output = &context.output_dir;
        let profile = if context.release { "release" } else { "debug" };
        let glue_target = context.workspace_dir.join("target/bern-glue");
        let rust_output = glue_target.join(DEVICE_TARGET).join(profile);
        let stage = output.join("package");
        let payload = stage.join("Payload");
        let staged = payload.join(format!("{product}.app"));
        let executable = staged.join(&product);
        let frontends = FrontEnds::of(&context.target);
        let minimum = frontends.minimum();
        let frameworks = staged.join("Frameworks");
        let dist = bern_target_api::dist_dir(context);
        let ipa = dist.join(format!("{product}-{}-ios.ipa", app.app.version));
        let path = |path: &Path| path.display().to_string();
        let run = |description: &str, program: &str, args: Vec<String>| BuildStep::Run {
            description: description.into(),
            program: program.into(),
            args,
            cwd: output.clone(),
            env: vec![],
        };
        let mut cargo = vec![
            "build".to_string(),
            "--lib".into(),
            "--manifest-path".into(),
            path(&output.join("glue/Cargo.toml")),
            "--target".into(),
            DEVICE_TARGET.into(),
            "--target-dir".into(),
            path(&glue_target),
        ];
        if context.release {
            cargo.push("--release".into());
        }
        let mut steps = prune_ios_generated_steps(app, output, frontends);
        steps.extend([
            BuildStep::Run {
                description: "Build the Rust engine and bridge for iOS devices".into(),
                program: "cargo".into(),
                args: crate::listing_native_libs(&cargo, &crate::native_libs_file(&rust_output)),
                cwd: output.join("glue"),
                env: vec![(
                    "IPHONEOS_DEPLOYMENT_TARGET".to_string(),
                    frontends.engine_minimum().to_string(),
                )],
            },
            BuildStep::RemoveIfExists {
                path: stage.clone(),
            },
            BuildStep::CreateDir {
                path: payload.clone(),
            },
            BuildStep::CreateDir { path: dist.clone() },
            BuildStep::RemoveIfExists { path: ipa.clone() },
            BuildStep::CreateDir {
                path: staged.clone(),
            },
            swift_build::stage_device_bundle_mirror(
                app,
                context,
                &output.join(format!("{product}.app")),
                &staged,
            ),
        ]);
        if let Some(step) = icon_scale_step(app, context)? {
            steps.push(step);
        }
        steps.push(run(
            "Compile the icon for devices",
            "xcrun",
            actool(app, context, &staged, "iphoneos")?,
        ));
        let ui = framework(&frameworks, UI_FRAMEWORK);
        if frontends == FrontEnds::Both {
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.extend([
                    BuildStep::CreateDir { path: dir.clone() },
                    BuildStep::Copy {
                        from: output.join(format!("Frameworks/{name}.plist")),
                        to: dir.join("Info.plist"),
                    },
                ]);
            }
            steps.push(run(
                "Link the engine into its framework for devices",
                "xcrun",
                engine_link(
                    "iphoneos",
                    &format!("arm64-apple-ios{minimum}"),
                    &rust_output,
                    &frameworks,
                ),
            ));
            steps.extend(swift_compile_steps(
                app,
                &product,
                context,
                "iphoneos",
                &format!("arm64-apple-ios{MINIMUM_IOS}"),
                &rust_output,
                &ui,
                frontends,
                Part::Ui17,
                "Compile the front end of iOS 17 and later for devices",
                &format!("iphoneos-ui17-{profile}"),
                Vec::new(),
            ));
            steps.push(BuildStep::RemoveIfExists {
                path: ui.with_extension("dSYM"),
            });
        }
        steps.extend(swift_compile_steps(
            app,
            &product,
            context,
            "iphoneos",
            &format!("arm64-apple-ios{minimum}"),
            &rust_output,
            &executable,
            frontends,
            Part::App,
            "Compile the SwiftUI frontend for devices",
            &format!("iphoneos-app-{profile}"),
            Vec::new(),
        ));
        steps.push(BuildStep::RemoveIfExists {
            path: staged.join(format!("{product}.dSYM")),
        });
        if context.release {
            steps.push(run(
                "Strip the symbols from the executable",
                "xcrun",
                vec!["strip".into(), "-S".into(), "-x".into(), path(&executable)],
            ));
            if frontends == FrontEnds::Both {
                for binary in [ui.clone(), framework(&frameworks, ENGINE_FRAMEWORK)] {
                    steps.push(run(
                        "Strip the symbols from a framework",
                        "xcrun",
                        vec!["strip".into(), "-S".into(), "-x".into(), path(&binary)],
                    ));
                }
            }
        }
        let mark = |plist: PathBuf| {
            run(
                "Mark the app for devices",
                "plutil",
                vec![
                    "-replace".into(),
                    "CFBundleSupportedPlatforms".into(),
                    "-json".into(),
                    r#"["iPhoneOS"]"#.into(),
                    path(&plist),
                ],
            )
        };
        steps.push(mark(staged.join("Info.plist")));
        if frontends == FrontEnds::Both {
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.extend([
                    mark(dir.join("Info.plist")),
                    run(
                        "Sign a framework ad hoc",
                        "codesign",
                        vec!["--force".into(), "--sign".into(), "-".into(), path(&dir)],
                    ),
                ]);
            }
        }
        steps.extend([
            run(
                "Sign the app ad hoc",
                "codesign",
                vec!["--force".into(), "--sign".into(), "-".into(), path(&staged)],
            ),
            run(
                "Make the .ipa",
                "ditto",
                vec![
                    "-c".into(),
                    "-k".into(),
                    "--norsrc".into(),
                    "--keepParent".into(),
                    path(&payload),
                    path(&ipa),
                ],
            ),
        ]);
        let mut products = vec![ipa];
        if frontends == FrontEnds::Separate {
            // The same app, its executable the front end of iOS 16.
            let ipa = dist.join(format!("{product}-{}-ios16.ipa", app.app.version));
            let stage = output.join("package16");
            let payload = stage.join("Payload");
            let staged16 = payload.join(format!("{product}.app"));
            let executable = staged16.join(&product);
            steps.extend([
                BuildStep::RemoveIfExists {
                    path: stage.clone(),
                },
                BuildStep::CreateDir {
                    path: payload.clone(),
                },
                BuildStep::RemoveIfExists { path: ipa.clone() },
                run(
                    "Copy the app for iOS 16",
                    "ditto",
                    vec![path(&staged), path(&staged16)],
                ),
                BuildStep::RemoveIfExists {
                    path: staged16.join("_CodeSignature"),
                },
            ]);
            steps.extend(swift_compile_steps(
                app,
                &product,
                context,
                "iphoneos",
                &format!("arm64-apple-ios{}", ios16::MINIMUM),
                &rust_output,
                &executable,
                frontends,
                Part::App16,
                "Compile the front end of iOS 16 for devices",
                &format!("iphoneos-app16-{profile}"),
                Vec::new(),
            ));
            steps.push(BuildStep::RemoveIfExists {
                path: staged16.join(format!("{product}.dSYM")),
            });
            if context.release {
                steps.push(run(
                    "Strip the symbols from the executable",
                    "xcrun",
                    vec!["strip".into(), "-S".into(), "-x".into(), path(&executable)],
                ));
            }
            steps.extend([
                run(
                    "Set the app's earliest system",
                    "plutil",
                    vec![
                        "-replace".into(),
                        "MinimumOSVersion".into(),
                        "-string".into(),
                        ios16::MINIMUM.into(),
                        path(&staged16.join("Info.plist")),
                    ],
                ),
                run(
                    "Sign the app ad hoc",
                    "codesign",
                    vec![
                        "--force".into(),
                        "--sign".into(),
                        "-".into(),
                        path(&staged16),
                    ],
                ),
                run(
                    "Make the .ipa of iOS 16",
                    "ditto",
                    vec![
                        "-c".into(),
                        "-k".into(),
                        "--norsrc".into(),
                        "--keepParent".into(),
                        path(&payload),
                        path(&ipa),
                    ],
                ),
            ]);
            products.push(ipa);
        }
        Ok(BuildPlan {
            steps,
            products,
            run: None,
            notes: vec![
                "the .ipa is signed ad hoc; iOS installs it once a tool signs it again with an Apple ID (AltStore, Sideloadly) or a developer certificate"
                    .into(),
            ],
        })
    }

    fn eject(
        &self,
        app: &Application,
        context: &BuildContext,
        options: &bern_target_api::EjectOptions,
    ) -> Result<bern_target_api::EjectedProject, Vec<Diagnostic>> {
        self.eject_with(app, &context.with_agent(None), options)
    }

    fn eject_with(
        &self,
        app: &Application,
        context: &bern_target_api::BuildRequest<'_>,
        options: &bern_target_api::EjectOptions,
    ) -> Result<bern_target_api::EjectedProject, Vec<Diagnostic>> {
        crate::xcode::eject_apple(app, context, options, Platform::Ios)
    }
}

/// What one run of `swiftc` builds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// The executable.
    App,
    /// The framework of the front end of iOS 17 and later.
    Ui17,
    /// The executable of the separate app of iOS 16.
    App16,
}

/// The Swift of the front ends a target builds: in `Sources` the one the
/// executable is, and in `Sources17` the framework's, in an app of both.
fn swift_sources(
    app: &Application,
    frontends: FrontEnds,
    app_icons: Vec<(String, Vec<bern_target_api::app_icon::Contour>)>,
) -> Vec<GeneratedFile> {
    let split_generated = Generator::new(app, Platform::Ios)
        .with_app_icons(app_icons)
        .generate_split(app.protocol.fingerprint());
    let (engine_fields, has_engine) = if frontends == FrontEnds::Current {
        (Vec::new(), false)
    } else {
        ios16::engine_fields_from_sources(split_generated.iter().map(|(_, s)| s.as_str()))
    };
    let templates = [
        ("BernRuntime.swift", crate::runtime_with_svg(app, RUNTIME)),
        ("BernMedia.swift", MEDIA.to_string()),
        ("BernStyle.swift", STYLE.to_string()),
        ("BernUIKit.swift", UIKIT.to_string()),
    ];
    let generated_entries: Vec<(String, String)> = split_generated
        .into_iter()
        .map(|(rel, source)| (format!("{}/{rel}", swift_build::GENERATED_DIR), source))
        .collect();
    let mut files = Vec::new();
    let swift_native: Vec<(String, String)> = crate::native_swift_sources(app)
        .into_iter()
        .map(|(name, _, source)| (name, source.to_string()))
        .collect();
    for (name, source) in templates
        .into_iter()
        .map(|(n, s)| (n.to_string(), s))
        .chain(generated_entries)
        .chain(if frontends == FrontEnds::Current {
            Vec::new()
        } else {
            swift_native
        })
    {
        match frontends {
            FrontEnds::Current => {
                files.push(GeneratedFile::text(format!("Sources/{name}"), source));
            }
            FrontEnds::Separate => {
                files.push(GeneratedFile::text(
                    format!("Sources16/{name}"),
                    ios16::rewrite_with_engine_fields(&source, &engine_fields, has_engine),
                ));
                files.push(GeneratedFile::text(format!("Sources/{name}"), source));
            }
            FrontEnds::Ios16 => files.push(GeneratedFile::text(
                format!("Sources/{name}"),
                ios16::rewrite_with_engine_fields(&source, &engine_fields, has_engine),
            )),
            FrontEnds::Both => {
                let source = ios16::without_entry(&source);
                files.push(GeneratedFile::text(
                    format!("Sources/{name}"),
                    ios16::rewrite_with_engine_fields(&source, &engine_fields, has_engine),
                ));
                files.push(GeneratedFile::text(format!("Sources17/{name}"), source));
            }
        }
    }
    match frontends {
        FrontEnds::Current => {}
        FrontEnds::Separate => {
            files.push(GeneratedFile::text(
                "Sources16/BernCompat16.swift",
                ios16::COMPAT,
            ));
        }
        FrontEnds::Ios16 | FrontEnds::Both => {
            files.push(GeneratedFile::text(
                "Sources/BernCompat16.swift",
                ios16::COMPAT,
            ));
        }
    }
    if frontends == FrontEnds::Both {
        let id = &app.app.bundle_id;
        files.extend([
            GeneratedFile::text("Sources/BernLaunch16.swift", ios16::LAUNCH),
            GeneratedFile::text("Sources17/BernEntry17.swift", ios16::ENTRY),
            GeneratedFile::text(
                format!("Frameworks/{ENGINE_FRAMEWORK}.plist"),
                ios16::framework_plist(ENGINE_FRAMEWORK, &format!("{id}.engine"), ios16::MINIMUM),
            ),
            GeneratedFile::text(
                format!("Frameworks/{UI_FRAMEWORK}.plist"),
                ios16::framework_plist(UI_FRAMEWORK, &format!("{id}.ui17"), MINIMUM_IOS),
            ),
        ]);
    }
    files
}

fn prune_ios_generated_steps(
    app: &Application,
    output: &Path,
    frontends: FrontEnds,
) -> Vec<BuildStep> {
    let mut steps = vec![swift_build::prune_generated_step(
        app,
        Platform::Ios,
        &output.join("Sources"),
    )];
    match frontends {
        FrontEnds::Both => steps.push(swift_build::prune_generated_step(
            app,
            Platform::Ios,
            &output.join("Sources17"),
        )),
        FrontEnds::Separate => steps.push(swift_build::prune_generated_step(
            app,
            Platform::Ios,
            &output.join("Sources16"),
        )),
        FrontEnds::Current | FrontEnds::Ios16 => {}
    }
    steps
}

fn icon_scale_step(
    app: &Application,
    context: &BuildContext,
) -> Result<Option<BuildStep>, Vec<Diagnostic>> {
    let scale = match icon::source(app, "ios", &context.project_dir) {
        icon::Source::Native(_) => false,
        _ => {
            let images = icon::images(app, "ios", &context.project_dir, icon::Shape::Masked)
                .map_err(|message| vec![Diagnostic::error(message)])?;
            icon::largest(&images).size != 1024
        }
    };
    if !scale {
        return Ok(None);
    }
    let icon_set = context
        .output_dir
        .join(ASSETS)
        .join(format!("{ICON_NAME}.appiconset"));
    Ok(Some(BuildStep::Run {
        description: "Scale the icon to 1024 pixels".into(),
        program: "sips".into(),
        args: vec![
            "-z".into(),
            "1024".into(),
            "1024".into(),
            icon_set
                .join(format!("{ICON_NAME}.png"))
                .display()
                .to_string(),
        ],
        cwd: context.output_dir.clone(),
        env: Vec::new(),
    }))
}

/// Build an installable physical iOS/iPadOS `.app` bundle directly for
/// `aarch64-apple-ios` under `<output>/device/<Product>.app`, skipping the
/// simulator build and Mac host CLI.
fn plan_device(
    app: &Application,
    context: &bern_target_api::BuildRequest<'_>,
    product: &str,
    frontends: FrontEnds,
    minimum: &str,
    profile: &str,
) -> Result<BuildPlan, Vec<Diagnostic>> {
    let output = &context.output_dir;
    let glue_target = context.workspace_dir.join("target/bern-glue");
    let rust_output = glue_target.join(DEVICE_TARGET).join(profile);
    let device_dir = output.join("device");
    let bundle = device_dir.join(format!("{product}.app"));
    let executable = bundle.join(product);
    let frameworks = bundle.join("Frameworks");
    let linked_symbols = bundle.join(format!("{product}.dSYM"));
    let symbols = device_dir.join(format!("{product}.app.dSYM"));
    let path = |p: &Path| p.display().to_string();
    let run = |description: &str, program: &str, args: Vec<String>| BuildStep::Run {
        description: description.into(),
        program: program.into(),
        args,
        cwd: output.clone(),
        env: Vec::new(),
    };
    let mut cargo = vec![
        "build".to_string(),
        "--lib".into(),
        "--manifest-path".into(),
        path(&output.join("glue/Cargo.toml")),
        "--target".into(),
        DEVICE_TARGET.into(),
        "--target-dir".into(),
        path(&glue_target),
    ];
    if context.release {
        cargo.push("--release".into());
    }
    let mut steps = prune_ios_generated_steps(app, output, frontends);
    steps.extend([
        BuildStep::Run {
            description: "Build the Rust engine and bridge for iOS devices".into(),
            program: "cargo".into(),
            args: crate::listing_native_libs(&cargo, &crate::native_libs_file(&rust_output)),
            cwd: output.join("glue"),
            env: vec![(
                "IPHONEOS_DEPLOYMENT_TARGET".to_string(),
                frontends.engine_minimum().to_string(),
            )],
        },
        BuildStep::CreateDir {
            path: device_dir.clone(),
        },
        BuildStep::CreateDir {
            path: bundle.clone(),
        },
        swift_build::stage_device_bundle_mirror(
            app,
            context,
            &output.join(format!("{product}.app")),
            &bundle,
        ),
    ]);
    if let Some(step) = icon_scale_step(app, context)? {
        steps.push(step);
    }
    steps.extend([
        run(
            "Compile the icon for devices",
            "xcrun",
            actool(app, context, &bundle, "iphoneos")?,
        ),
        BuildStep::RemoveIfExists {
            path: symbols.clone(),
        },
    ]);
    let ui = framework(&frameworks, UI_FRAMEWORK);
    if frontends == FrontEnds::Both {
        for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
            let dir = frameworks.join(format!("{name}.framework"));
            steps.extend([
                BuildStep::CreateDir { path: dir.clone() },
                BuildStep::Copy {
                    from: output.join(format!("Frameworks/{name}.plist")),
                    to: dir.join("Info.plist"),
                },
            ]);
        }
        steps.push(run(
            "Link the engine into its framework for devices",
            "xcrun",
            engine_link(
                "iphoneos",
                &format!("arm64-apple-ios{minimum}"),
                &rust_output,
                &frameworks,
            ),
        ));
        steps.extend(swift_compile_steps(
            app,
            product,
            context,
            "iphoneos",
            &format!("arm64-apple-ios{MINIMUM_IOS}"),
            &rust_output,
            &ui,
            frontends,
            Part::Ui17,
            "Compile the front end of iOS 17 and later for devices",
            &format!("iphoneos-ui17-{profile}"),
            Vec::new(),
        ));
        steps.extend([
            BuildStep::RemoveIfExists {
                path: device_dir.join(format!("{UI_FRAMEWORK}.framework.dSYM")),
            },
            run(
                "Move the framework's debug symbols out of the bundle",
                "mv",
                vec![
                    path(&ui.with_extension("dSYM")),
                    path(&device_dir.join(format!("{UI_FRAMEWORK}.framework.dSYM"))),
                ],
            ),
        ]);
        if context.release {
            for binary in [ui.clone(), framework(&frameworks, ENGINE_FRAMEWORK)] {
                steps.push(run(
                    "Strip the symbols the dSYM keeps from a framework",
                    "xcrun",
                    vec!["strip".into(), "-S".into(), "-x".into(), path(&binary)],
                ));
            }
        }
    }
    steps.extend(swift_compile_steps(
        app,
        product,
        context,
        "iphoneos",
        &format!("arm64-apple-ios{minimum}"),
        &rust_output,
        &executable,
        frontends,
        Part::App,
        "Compile the SwiftUI frontend for devices",
        &format!("iphoneos-app-{profile}"),
        Vec::new(),
    ));
    steps.push(run(
        "Move the debug symbols out of the bundle",
        "mv",
        vec![path(&linked_symbols), path(&symbols)],
    ));
    if context.release {
        steps.push(run(
            "Strip the symbols the dSYM keeps from the executable",
            "xcrun",
            vec!["strip".into(), "-S".into(), "-x".into(), path(&executable)],
        ));
    }
    let mark = |plist: PathBuf| {
        run(
            "Mark the app for devices",
            "plutil",
            vec![
                "-replace".into(),
                "CFBundleSupportedPlatforms".into(),
                "-json".into(),
                r#"["iPhoneOS"]"#.into(),
                path(&plist),
            ],
        )
    };
    steps.push(mark(bundle.join("Info.plist")));
    if frontends == FrontEnds::Both {
        for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
            steps.push(mark(
                frameworks.join(format!("{name}.framework/Info.plist")),
            ));
        }
    }

    let dev_identity = std::env::var("BERN_IOS_SIGNING_IDENTITY")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let dev_profile = std::env::var("BERN_IOS_PROVISIONING_PROFILE")
        .ok()
        .filter(|v| !v.trim().is_empty());
    let dev_bundle_id = std::env::var("BERN_IOS_BUNDLE_ID")
        .ok()
        .filter(|v| !v.trim().is_empty());

    let mut notes = Vec::new();
    let partial_signing_env =
        dev_identity.is_some() || dev_profile.is_some() || dev_bundle_id.is_some();
    if let (Some(identity), Some(profile_path)) = (dev_identity, dev_profile) {
        if let Some(bundle_id) = dev_bundle_id {
            steps.push(run(
                "Override the device bundle identifier",
                "plutil",
                vec![
                    "-replace".into(),
                    "CFBundleIdentifier".into(),
                    "-string".into(),
                    bundle_id,
                    path(&bundle.join("Info.plist")),
                ],
            ));
        }
        steps.push(BuildStep::Copy {
            from: PathBuf::from(&profile_path),
            to: bundle.join("embedded.mobileprovision"),
        });
        if frontends == FrontEnds::Both {
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.push(run(
                    "Sign a framework for devices",
                    "codesign",
                    vec![
                        "--force".into(),
                        "--sign".into(),
                        identity.clone(),
                        "--timestamp=none".into(),
                        path(&dir),
                    ],
                ));
            }
        }
        let entitlements_plist = device_dir.join("entitlements.plist");
        let decoded_profile = device_dir.join("profile.plist");
        steps.push(BuildStep::Run {
            description: "Sign the app with the developer provisioning profile".into(),
            program: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                "set -eu; security cms -D -i \"$1\" > \"$2\"; /usr/libexec/PlistBuddy -x -c 'Print :Entitlements' \"$2\" > \"$3\"; codesign --force --sign \"$4\" --entitlements \"$3\" --timestamp=none \"$5\"; rm -f \"$2\"".into(),
                "_".into(),
                profile_path,
                path(&decoded_profile),
                path(&entitlements_plist),
                identity,
                path(&bundle),
            ],
            cwd: output.clone(),
            env: Vec::new(),
        });
        notes.push(format!(
            "signed for physical devices; install with `xcrun devicectl device install app --device <UDID> {}`",
            bundle.display()
        ));
    } else {
        if frontends == FrontEnds::Both {
            for name in [ENGINE_FRAMEWORK, UI_FRAMEWORK] {
                let dir = frameworks.join(format!("{name}.framework"));
                steps.push(run(
                    "Sign a framework ad hoc",
                    "codesign",
                    vec!["--force".into(), "--sign".into(), "-".into(), path(&dir)],
                ));
            }
        }
        steps.push(run(
            "Sign the app ad hoc",
            "codesign",
            vec!["--force".into(), "--sign".into(), "-".into(), path(&bundle)],
        ));
        if partial_signing_env {
            notes.push(
                "incomplete iOS device signing configuration: both BERN_IOS_SIGNING_IDENTITY and BERN_IOS_PROVISIONING_PROFILE must be set together; fell back to ad-hoc signing"
                    .into(),
            );
        } else {
            notes.push(
                "the device bundle is signed ad hoc; set BERN_IOS_SIGNING_IDENTITY and BERN_IOS_PROVISIONING_PROFILE (and optionally BERN_IOS_BUNDLE_ID) to sign directly for a physical device"
                    .into(),
            );
        }
    }

    Ok(BuildPlan {
        steps,
        notes,
        run: None,
        products: vec![bundle, symbols],
    })
}

/// Build steps that compile the iOS Swift sources with the `sdk` for `triple`,
/// linking the engine built in `rust_output`, into `executable`.
#[allow(clippy::too_many_arguments)]
fn swift_compile_steps(
    app: &Application,
    product: &str,
    context: &BuildContext,
    sdk: &str,
    triple: &str,
    rust_output: &Path,
    executable: &Path,
    frontends: FrontEnds,
    part: Part,
    description: &str,
    bucket: &str,
    extra_linker_args: Vec<String>,
) -> Vec<BuildStep> {
    let path = |path: &Path| path.display().to_string();
    let header = context.output_dir.join("Sources/bern.h");
    let (sources, module) = match part {
        Part::App => (context.output_dir.join("Sources"), product.to_string()),
        Part::App16 => (context.output_dir.join("Sources16"), product.to_string()),
        Part::Ui17 => (
            context.output_dir.join("Sources17"),
            format!("{product}{UI_FRAMEWORK}"),
        ),
    };
    let engine = if frontends == FrontEnds::Both {
        let frameworks = match part {
            Part::App | Part::App16 => executable.parent().map(|bundle| bundle.join("Frameworks")),
            Part::Ui17 => executable
                .parent()
                .and_then(Path::parent)
                .map(Path::to_path_buf),
        }
        .unwrap_or_default();
        vec![
            "-F".to_string(),
            path(&frameworks),
            "-framework".into(),
            ENGINE_FRAMEWORK.into(),
            "-Xlinker".into(),
            "-rpath".into(),
            "-Xlinker".into(),
            "@executable_path/Frameworks".into(),
        ]
    } else {
        vec![
            "-L".to_string(),
            path(rust_output),
            "-lbern_app".into(),
            format!("@{}", path(&crate::native_libs_file(rust_output))),
            // rustc's list repeats libraries swiftc links anyway.
            "-Xlinker".into(),
            "-no_warn_duplicate_libraries".into(),
        ]
    };
    let mut base_args = vec![
        "--sdk".to_string(),
        sdk.into(),
        "swiftc".into(),
        "-swift-version".into(),
        "6".into(),
        "-parse-as-library".into(),
        "-module-name".into(),
        module.clone(),
        "-target".into(),
        triple.into(),
        "-import-objc-header".into(),
        path(&header),
    ];
    base_args.extend(engine);
    base_args.extend([
        "-framework".to_string(),
        "SwiftUI".into(),
        "-framework".into(),
        "UIKit".into(),
        "-framework".into(),
        "AVFoundation".into(),
        "-framework".into(),
        "AVKit".into(),
        "-framework".into(),
        "Photos".into(),
        "-framework".into(),
        "PhotosUI".into(),
        "-module-cache-path".into(),
        path(&context.workspace_dir.join("target/bern-swift-module-cache")),
    ]);
    if part == Part::Ui17 {
        base_args.extend([
            "-emit-library".to_string(),
            "-Xlinker".into(),
            "-install_name".into(),
            "-Xlinker".into(),
            format!("@rpath/{UI_FRAMEWORK}.framework/{UI_FRAMEWORK}"),
        ]);
    }
    let mut swift_files: Vec<PathBuf> = TEMPLATE_SOURCES
        .iter()
        .map(|file| sources.join(file))
        .collect();
    swift_files.extend(swift_build::generated_swift_paths(
        app,
        Platform::Ios,
        &sources,
    ));
    if frontends == FrontEnds::Current {
        swift_files.extend(crate::native_swift_paths(app, context));
    } else {
        for (name, _, _) in crate::native_swift_sources(app) {
            swift_files.push(sources.join(name));
        }
    }
    match (part, frontends) {
        (Part::Ui17, _) => swift_files.push(sources.join("BernEntry17.swift")),
        (Part::App, FrontEnds::Current | FrontEnds::Separate) => {}
        (Part::App16, _) | (Part::App, FrontEnds::Ios16) => {
            swift_files.push(sources.join("BernCompat16.swift"));
        }
        (Part::App, FrontEnds::Both) => {
            swift_files.push(sources.join("BernCompat16.swift"));
            swift_files.push(sources.join("BernLaunch16.swift"));
        }
    }
    let build_dir = context.output_dir.join("swift-build").join(bucket);
    swift_build::compile_steps(swift_build::SwiftCompileSpec {
        description,
        program: "xcrun",
        base_args,
        extra_linker_args,
        swift_files,
        output_path: executable,
        module_name: &module,
        emit_library: part == Part::Ui17,
        release: context.release,
        build_dir: &build_dir,
        cwd: &context.output_dir,
        env: Vec::new(),
    })
}

/// The `xcrun` arguments that compile the asset catalog into `bundle` for
/// `platform` (`iphonesimulator` or `iphoneos`). A declared Icon Composer
/// document is compiled with the catalog: Liquid Glass layers for iOS 26,
/// and flat images drawn from them for earlier systems.
/// Effective iOS device families for a target (`["iphone", "ipad"]` when
/// omitted in `Bern.toml`).
pub(crate) fn ios_devices(target: &TargetConfig) -> Vec<&'static str> {
    if target.devices.is_empty() {
        return vec!["iphone", "ipad"];
    }
    let mut out = Vec::with_capacity(target.devices.len());
    for device in &target.devices {
        match device.as_str() {
            "iphone" => out.push("iphone"),
            "ipad" => out.push("ipad"),
            _ => {}
        }
    }
    if out.is_empty() {
        vec!["iphone", "ipad"]
    } else {
        out
    }
}

fn actool(
    app: &Application,
    context: &BuildContext,
    bundle: &Path,
    platform: &str,
) -> Result<Vec<String>, Vec<Diagnostic>> {
    let output = &context.output_dir;
    let path = |path: &Path| path.display().to_string();
    let mut catalogs = vec![path(&output.join(ASSETS))];
    if crate::icon_document(app, "ios", &context.project_dir).is_some() {
        catalogs.push(path(&output.join(format!("{ICON_NAME}.icon"))));
    }
    // The alternate icons, from the catalog or their own documents.
    let mut alternates = Vec::new();
    for (name, source) in crate::alternate_icons(app, "ios", &context.project_dir)? {
        let asset = crate::alternate_icon(&name);
        if matches!(&source, icon::Source::Native(path) if icon::is_icon_document(path)) {
            catalogs.push(path(&output.join(format!("{asset}.icon"))));
        }
        alternates.extend(["--alternate-app-icon".to_string(), asset]);
    }
    let mut target_devices = Vec::new();
    for device in ios_devices(&context.target) {
        target_devices.push("--target-device".to_string());
        target_devices.push(device.to_string());
    }
    Ok([
        vec!["actool".into()],
        catalogs,
        vec![
            "--compile".into(),
            path(bundle),
            "--platform".into(),
            platform.into(),
            "--minimum-deployment-target".into(),
            FrontEnds::of(&context.target).minimum().into(),
            "--app-icon".into(),
            ICON_NAME.into(),
        ],
        alternates,
        vec![
            "--output-partial-info-plist".into(),
            path(&output.join("AssetCatalog.plist")),
        ],
        target_devices,
        vec![
            "--optimization".into(),
            "space".into(),
            "--output-format".into(),
            "human-readable-text".into(),
            "--errors".into(),
            "--warnings".into(),
        ],
    ]
    .concat())
}
