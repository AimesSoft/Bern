//! The `swiftui + tvos` target.
//!
//! The generated SwiftUI of iOS, on a television: one full-screen scene
//! driven by the focus engine, with the Siri Remote instead of touch or a
//! pointer. Windows are virtual, the primary filling the screen and the
//! others shown as sheets over it. Controls are tvOS's own, with the
//! system's focus effects: buttons lift and turn white under the focus,
//! cards tilt. The engine runs in the app process, linked as a static
//! library built for the Apple TV simulator; the application CLI
//! is built for the Mac and reaches the app in the simulator through
//! the IPC channel. Only what a television shows is built: an `Adaptive`
//! with a `tv` layout shows that layout, and `window.tv` is known (see
//! `Application::on_television`).

use crate::swift::{Generator, Platform};
use crate::{check_swiftui, component_names, glue, product_name, resources, swift_build};
use bern_ir::IR_VERSION;
use bern_ir::{Application, WindowInitial};
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, SimulatedSystem, Target, TargetConfig, TargetDescriptor, WindowCapabilities,
    brand_assets, feature, icon, skill,
};
use std::path::{Path, PathBuf};

/// Minimum tvOS: 18, the release with Observation, switch toggles and the
/// tab views the runtime uses; it runs on every Apple TV that tvOS 17 ran
/// on (Apple TV HD and every Apple TV 4K).
pub const MINIMUM_TVOS: &str = "18.0";

/// Name of the application icon in the asset catalog: the brand assets
/// with the layered icon and the Top Shelf images.
pub const ICON_NAME: &str = brand_assets::NAME;

const RUNTIME: &str = include_str!("../templates/BernRuntime.swift");
const MEDIA: &str = include_str!("../templates/BernMedia.swift");
const STYLE: &str = include_str!("../templates/BernStyle.swift");
pub(crate) const UIKIT_TEMPLATE: &str = include_str!("../templates/BernUIKit.swift");
const UIKIT: &str = UIKIT_TEMPLATE;
const HEADER: &str = include_str!("../templates/bern.h");

pub(crate) fn simulator_rust_target() -> &'static str {
    architectures().1
}

/// Static Swift template sources compiled into the app before the split
/// generated sources under `Sources/Generated/`.
const TEMPLATE_SOURCES: &[&str] = &[
    "BernRuntime.swift",
    "BernMedia.swift",
    "BernStyle.swift",
    "BernUIKit.swift",
];

/// The asset catalog with the application icon, outside the bundle.
const ASSETS: &str = "Assets.xcassets";

/// The Rust target of Apple TVs, which the package is built for.
const DEVICE_TARGET: &str = "aarch64-apple-tvos";

/// IR features SwiftUI builds on tvOS: those of macOS and iOS, without the
/// ones a television has no system part for. tvOS has no open panel or
/// file system to pick from (`file_pick`), no pointer to hover with
/// (`reveal`, whose content then always shows, as the focus engine reaches
/// it like any other), and its sidebar is a floating panel of the system's
/// width (`sidebar_width`). A television is always landscape, so
/// `window_landscape` has nothing to turn and nothing to warn about.
/// A popover's content shows in a sheet, tvOS's own way to show more over a
/// screen; keyboard shortcuts are the Siri Remote's buttons.
pub(crate) const FEATURES: &[&str] = &[
    feature::CONTROLLED_VALUES,
    // A list of row buttons stands for the table tvOS has not; there is
    // no clipboard, so no `paste`.
    feature::TABLE,
    feature::CONTROLLED_TEXT,
    feature::WATCH,
    feature::LOGIN_SWITCH,
    feature::BUTTON_CONTENT,
    feature::POINTER_EVENTS,
    feature::PLAYER_STATE,
    feature::TOOLBAR_SEARCH,
    feature::SEARCH_RESULTS,
    feature::SESSION_ACTIONS,
    feature::TOGGLE_BUTTON,
    feature::DIALOG_WINDOWS,
    feature::BOUND_LENGTHS,
    feature::APPEARANCE,
    feature::SHORTCUTS,
    feature::BOUND_SHORTCUTS,
    feature::SHORTCUT_INPUT,
    feature::MENU_BAR,
    feature::STATUS_ITEM,
    feature::RUNTIME_THEME,
    feature::RUNTIME_PALETTE,
    feature::RUNTIME_IMAGES,
    feature::PICTURE_FILLS,
    feature::COVER_IMAGES,
    feature::SCROLL_ANCHOR,
    feature::SCROLL_SNAP,
    feature::RAILS,
    feature::POPOVER_BUTTON,
    feature::SIDEBAR_HEADER,
    feature::TEXT_BOLD,
    feature::TEXT_WEIGHTS,
    feature::TEXT_LINES,
    feature::IMAGE_CORNERS,
    feature::IMAGE_TEMPLATE,
    feature::ADAPTIVE_IMAGES,
    feature::ACCORDION_LAYOUT,
    feature::SCALED_SCENE,
    feature::CAPSULE_CONTROLS,
    feature::MODAL_FLOW_TIMER,
    feature::PAGE_BADGES,
    feature::EDGE_GROW,
    feature::DELAYED_APPEAR,
    feature::ROW_BASELINE,
    feature::ICON_MENUS,
    feature::ICON_LABELS,
    feature::ICON_TABS,
    feature::TOOLBAR_LEADING,
    feature::AXIS_PADDING,
    feature::UNTITLED_DETAIL,
    feature::IDLE_CONTROL,
    feature::QUIET_SHORTCUTS,
    feature::APP_ICONS,
    feature::POPUP_PLACEMENT,
    feature::BOLD_MENUS,
    feature::VERTICAL_SLIDERS,
    feature::NATIVE_LISTS,
    feature::FILL_BUTTONS,
    feature::GRID_CELLS,
    feature::TAB_ACCESSORY,
    feature::PAGE_SEARCH,
    feature::FORM_LAYOUT,
    feature::MODAL_COVER,
    feature::WINDOW_SHORT,
    feature::WINDOW_LANDSCAPE,
    feature::WINDOW_KEEP_SCREEN_ON,
    feature::SEARCH_PALETTE,
    feature::SIZE_CLASSES,
    feature::TEXT_FORMATS,
    feature::NATIVE_VIEW,
];

pub struct SwiftUiTvos;

/// The components SwiftUI builds on tvOS: all but `WebPage`, which needs a
/// web engine, and tvOS has none (no WebKit).
fn tv_component_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        component_names()
            .iter()
            .copied()
            .filter(|name| !matches!(*name, "WebPage" | "ColorPicker"))
            .collect()
    })
}

/// The simulator's architecture as Swift and Rust name it, and the Rust
/// target of the Mac, which runs the command line tools.
fn architectures() -> (&'static str, &'static str, &'static str) {
    match std::env::consts::ARCH {
        "x86_64" => ("x86_64", "x86_64-apple-tvos", "x86_64-apple-darwin"),
        _ => ("arm64", "aarch64-apple-tvos-sim", "aarch64-apple-darwin"),
    }
}

impl Target for SwiftUiTvos {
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
            features: FEATURES,
            id: "swiftui-tvos",
            ui: "swiftui",
            platforms: &["tvos"],
            version: env!("CARGO_PKG_VERSION"),
            ir_versions: IR_VERSION..=IR_VERSION,
            color_source: ColorSource::Native,
            components: tv_component_names(),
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
        // Only what a television shows is built, and checked.
        let app = &app.on_television();
        let mut diagnostics = check_swiftui(self, app, config, Platform::Tvos);
        for window in &app.windows.windows {
            if window.id == app.windows.primary && window.initial != WindowInitial::Open {
                diagnostics.push(Diagnostic::error(format!(
                    "window `{}`: the primary window fills the television from launch; declare `initial: open`",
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
        let app = &app.on_television();
        bern_target_api::svg::validate(app, context)?;
        let product = product_name(app);
        let bundle = PathBuf::from(format!("{product}.app"));
        let app_icons = crate::app_icon_contours(app, context)?;
        let mut files = vec![
            GeneratedFile::text(
                "Sources/BernRuntime.swift",
                crate::runtime_with_svg(app, RUNTIME),
            ),
            GeneratedFile::text("Sources/BernMedia.swift", MEDIA),
            GeneratedFile::text("Sources/BernStyle.swift", STYLE),
            GeneratedFile::text("Sources/BernUIKit.swift", UIKIT),
            GeneratedFile::text("Sources/bern.h", HEADER),
            GeneratedFile::text("glue/Cargo.toml", glue::cargo_toml(context, app)),
            GeneratedFile::text(
                "glue/src/lib.rs",
                glue::lib_rs(context, app, Platform::Tvos),
            ),
            GeneratedFile::text("tools/Cargo.toml", glue::tools_cargo_toml(context, app)),
            GeneratedFile::text("tools/src/cli.rs", glue::cli_rs(context, app)),
            GeneratedFile::text(
                bundle.join("Info.plist"),
                resources::info_plist_tvos(app, &product, MINIMUM_TVOS),
            ),
        ];
        for (rel, content) in Generator::new(app, Platform::Tvos)
            .with_app_icons(app_icons)
            .generate_split(app.protocol.fingerprint())
        {
            files.push(GeneratedFile::text(
                PathBuf::from("Sources")
                    .join(swift_build::GENERATED_DIR)
                    .join(rel),
                content,
            ));
        }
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
        // A tvOS bundle keeps its localizations at its top, as iOS's does.
        for (path, table) in resources::localization_files(app) {
            files.push(GeneratedFile::text(bundle.join(path), table));
        }
        // The icon: a declared `.brandassets` folder as it is, or one drawn
        // from the declared square PNG or the Bern logo: the icon floating
        // over a back layer of its own ground, and the Top Shelf images.
        // `actool` compiles it into the bundle's asset catalog.
        let failed = |message: String| vec![Diagnostic::error(message)];
        let set = PathBuf::from(ASSETS).join(format!("{ICON_NAME}.brandassets"));
        files.push(GeneratedFile::text(
            PathBuf::from(ASSETS).join("Contents.json"),
            "{\n  \"info\" : {\n    \"author\" : \"bern\",\n    \"version\" : 1\n  }\n}\n",
        ));
        let drawn = match icon::source(app, "tvos", &context.project_dir) {
            icon::Source::Native(dir) => {
                let listed = brand_assets::check(&dir).map_err(|message| {
                    failed(format!("the tvOS icon {} {message}", dir.display()))
                })?;
                let mut read = Vec::new();
                for file in listed {
                    let contents = std::fs::read(dir.join(&file)).map_err(|error| {
                        failed(format!(
                            "cannot read {}: {error}",
                            dir.join(&file).display()
                        ))
                    })?;
                    read.push((file, contents));
                }
                read
            }
            _ => {
                let images = icon::images(app, "tvos", &context.project_dir, icon::Shape::Masked)
                    .map_err(failed)?;
                brand_assets::generate(&icon::largest(&images).png)
                    .map_err(|message| failed(format!("the tvOS icon {message}")))?
            }
        };
        for (path, contents) in drawn {
            files.push(GeneratedFile {
                path: set.join(path),
                contents,
            });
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
            "platform": "tvos",
            "destination": if context.device { "device" } else { "simulator" },
            "ir_version": app.ir_version,
            "generator": "bern-backend-swiftui",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "minimum_tvos": MINIMUM_TVOS,
            "architecture": if context.device { "arm64" } else { architecture },
            "profile": if context.release { "release" } else { "debug" },
            "engine_deployment": "in-process",
            "ui_bridge": "c-abi",
            "windows": "virtual",
            "input": "focus",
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
        files.extend(crate::native_swift_generated(app, context));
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
        let app = &app.on_television();
        let product = product_name(app);
        let output = &context.output_dir;
        let sources = output.join("Sources");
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
            let rust_output = glue_target.join(DEVICE_TARGET).join(profile);
            let device_dir = output.join("device");
            let bundle = device_dir.join(format!("{product}.app"));
            let executable = bundle.join(&product);
            let linked_symbols = bundle.join(format!("{product}.dSYM"));
            let symbols = device_dir.join(format!("{product}.app.dSYM"));
            let mut steps = vec![
                swift_build::prune_generated_step(app, Platform::Tvos, &sources),
                BuildStep::Run {
                    description: "Build the Rust engine and bridge for Apple TV".into(),
                    program: "cargo".into(),
                    args: crate::listing_native_libs(
                        &cargo("--lib", DEVICE_TARGET),
                        &crate::native_libs_file(&rust_output),
                    ),
                    cwd: output.join("glue"),
                    env: vec![(
                        "TVOS_DEPLOYMENT_TARGET".to_string(),
                        MINIMUM_TVOS.to_string(),
                    )],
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
                run(
                    "Compile the icon and Top Shelf images for devices",
                    "xcrun",
                    actool(context, &bundle, "appletvos"),
                    vec![],
                ),
                BuildStep::RemoveIfExists {
                    path: symbols.clone(),
                },
            ];
            steps.extend(swift_compile_steps(
                app,
                &product,
                context,
                "appletvos",
                &format!("arm64-apple-tvos{MINIMUM_TVOS}"),
                &rust_output,
                &executable,
                "Compile the SwiftUI frontend for devices",
                &format!("appletvos-{profile}"),
            ));
            steps.push(run(
                "Move the debug symbols out of the bundle",
                "mv",
                vec![path(&linked_symbols), path(&symbols)],
                vec![],
            ));
            if context.release {
                steps.push(run(
                    "Strip the symbols the dSYM keeps from the executable",
                    "xcrun",
                    vec!["strip".into(), "-S".into(), "-x".into(), path(&executable)],
                    vec![],
                ));
            }
            steps.extend([
                run(
                    "Mark the app for devices",
                    "plutil",
                    vec![
                        "-replace".into(),
                        "CFBundleSupportedPlatforms".into(),
                        "-json".into(),
                        r#"["AppleTVOS"]"#.into(),
                        path(&bundle.join("Info.plist")),
                    ],
                    vec![],
                ),
                run(
                    "Sign the app ad hoc",
                    "codesign",
                    vec!["--force".into(), "--sign".into(), "-".into(), path(&bundle)],
                    vec![],
                ),
            ]);
            return Ok(BuildPlan {
                steps,
                notes: vec![
                    "the device bundle is signed ad hoc; re-sign with a developer certificate and provisioning profile before installing on Apple TV".into(),
                ],
                run: None,
                products: vec![bundle, symbols],
            });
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
        let linked_symbols = bundle.join(format!("{product}.dSYM"));
        let symbols = output.join(format!("{product}.app.dSYM"));

        let mut steps = vec![
            swift_build::prune_generated_step(app, Platform::Tvos, &sources),
            BuildStep::Run {
                description: "Build the Rust engine and bridge for the Apple TV simulator".into(),
                program: "cargo".into(),
                args: crate::listing_native_libs(
                    &cargo("--lib", rust_target),
                    &crate::native_libs_file(&rust_output),
                ),
                cwd: output.join("glue"),
                env: vec![(
                    "TVOS_DEPLOYMENT_TARGET".to_string(),
                    MINIMUM_TVOS.to_string(),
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
            run(
                "Compile the icon and Top Shelf images",
                "xcrun",
                actool(context, &bundle, "appletvsimulator"),
                vec![],
            ),
            BuildStep::RemoveIfExists {
                path: symbols.clone(),
            },
        ];
        steps.extend(swift_compile_steps(
            app,
            &product,
            context,
            "appletvsimulator",
            &format!("{architecture}-apple-tvos{MINIMUM_TVOS}-simulator"),
            &rust_output,
            &executable,
            "Compile the SwiftUI frontend",
            &format!("appletvsimulator-{profile}"),
        ));
        steps.extend([
            // swiftc writes the dSYM next to the executable, inside the
            // bundle; it goes beside the bundle instead.
            run(
                "Move the debug symbols out of the bundle",
                "mv",
                vec![path(&linked_symbols), path(&symbols)],
                vec![],
            ),
        ]);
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
            run(
                "Sign the app for the simulator",
                "codesign",
                vec!["--force".into(), "--sign".into(), "-".into(), path(&bundle)],
                vec![],
            ),
        ]);
        // The agent skill beside `bin/`, where the app listens.
        let listens = skill::listens(&context.target.channels);
        let place = listens.then(|| {
            skill::Place::beside_bin(app, false).connect(skill::simulator_connect(app, "tvos"))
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
                system: SimulatedSystem::Tvos,
            }),
            products,
        })
    }

    /// An `.ipa` for Apple TVs: the bundle the build made, with the engine,
    /// the frontend and the icon built again for devices, signed ad hoc. An
    /// Apple TV installs it once a tool signs it again, with an Apple ID or
    /// a developer certificate.
    fn package(
        &self,
        app: &Application,
        context: &BuildContext,
        _signing: &Signing,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let app = &app.on_television();
        let product = product_name(app);
        let output = &context.output_dir;
        let profile = if context.release { "release" } else { "debug" };
        let glue_target = context.workspace_dir.join("target/bern-glue");
        let rust_output = glue_target.join(DEVICE_TARGET).join(profile);
        let stage = output.join("package");
        let payload = stage.join("Payload");
        let staged = payload.join(format!("{product}.app"));
        let executable = staged.join(&product);
        let dist = bern_target_api::dist_dir(context);
        let ipa = dist.join(format!("{product}-{}-tvos.ipa", app.app.version));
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
        let sources = output.join("Sources");
        let mut steps = vec![
            swift_build::prune_generated_step(app, Platform::Tvos, &sources),
            BuildStep::Run {
                description: "Build the Rust engine and bridge for Apple TV".into(),
                program: "cargo".into(),
                args: crate::listing_native_libs(&cargo, &crate::native_libs_file(&rust_output)),
                cwd: output.join("glue"),
                env: vec![(
                    "TVOS_DEPLOYMENT_TARGET".to_string(),
                    MINIMUM_TVOS.to_string(),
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
            run(
                "Compile the icon and Top Shelf images for devices",
                "xcrun",
                actool(context, &staged, "appletvos"),
            ),
        ];
        steps.extend(swift_compile_steps(
            app,
            &product,
            context,
            "appletvos",
            &format!("arm64-apple-tvos{MINIMUM_TVOS}"),
            &rust_output,
            &executable,
            "Compile the SwiftUI frontend for devices",
            &format!("appletvos-{profile}"),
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
        }
        steps.extend([
            run(
                "Mark the app for devices",
                "plutil",
                vec![
                    "-replace".into(),
                    "CFBundleSupportedPlatforms".into(),
                    "-json".into(),
                    r#"["AppleTVOS"]"#.into(),
                    path(&staged.join("Info.plist")),
                ],
            ),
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
        Ok(BuildPlan {
            steps,
            products: vec![ipa],
            run: None,
            notes: vec![
                "the .ipa is signed ad hoc; an Apple TV installs it once a tool signs it again with an Apple ID or a developer certificate"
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
        crate::xcode::eject_apple(app, context, options, Platform::Tvos)
    }
}

/// Build steps that compile the Apple TV frontend for `sdk`, linked with the
/// engine in `rust_output`.
#[allow(clippy::too_many_arguments)]
fn swift_compile_steps(
    app: &Application,
    product: &str,
    context: &BuildContext,
    sdk: &str,
    triple: &str,
    rust_output: &Path,
    executable: &Path,
    description: &str,
    bucket: &str,
) -> Vec<BuildStep> {
    let path = |path: &Path| path.display().to_string();
    let sources = context.output_dir.join("Sources");
    let base_args = vec![
        "--sdk".to_string(),
        sdk.into(),
        "swiftc".into(),
        "-swift-version".into(),
        "6".into(),
        "-parse-as-library".into(),
        "-module-name".into(),
        product.into(),
        "-target".into(),
        triple.into(),
        "-import-objc-header".into(),
        path(&sources.join("bern.h")),
        "-L".into(),
        path(rust_output),
        "-lbern_app".into(),
        format!("@{}", path(&crate::native_libs_file(rust_output))),
        // rustc's list repeats libraries swiftc links anyway.
        "-Xlinker".into(),
        "-no_warn_duplicate_libraries".into(),
        "-framework".into(),
        "SwiftUI".into(),
        "-framework".into(),
        "UIKit".into(),
        "-framework".into(),
        "AVFoundation".into(),
        "-framework".into(),
        "AVKit".into(),
        "-module-cache-path".into(),
        path(&context.workspace_dir.join("target/bern-swift-module-cache")),
    ];
    let mut swift_files: Vec<PathBuf> = TEMPLATE_SOURCES
        .iter()
        .map(|file| sources.join(file))
        .collect();
    swift_files.extend(swift_build::generated_swift_paths(
        app,
        Platform::Tvos,
        &sources,
    ));
    swift_files.extend(crate::native_swift_paths(app, context));
    let build_dir = context.output_dir.join("swift-build").join(bucket);
    swift_build::compile_steps(swift_build::SwiftCompileSpec {
        description,
        program: "xcrun",
        base_args,
        extra_linker_args: Vec::new(),
        swift_files,
        output_path: executable,
        module_name: product,
        emit_library: false,
        release: context.release,
        build_dir: &build_dir,
        cwd: &context.output_dir,
        env: Vec::new(),
    })
}

/// The `xcrun` arguments that compile the asset catalog into `bundle` for
/// `platform` (`appletvsimulator` or `appletvos`).
fn actool(context: &BuildContext, bundle: &Path, platform: &str) -> Vec<String> {
    let output = &context.output_dir;
    let path = |path: &Path| path.display().to_string();
    vec![
        "actool".into(),
        path(&output.join(ASSETS)),
        "--compile".into(),
        path(bundle),
        "--platform".into(),
        platform.into(),
        "--minimum-deployment-target".into(),
        MINIMUM_TVOS.into(),
        "--app-icon".into(),
        ICON_NAME.into(),
        "--output-partial-info-plist".into(),
        path(&output.join("AssetCatalog.plist")),
        "--target-device".into(),
        "tv".into(),
        "--optimization".into(),
        "space".into(),
        "--output-format".into(),
        "human-readable-text".into(),
        "--errors".into(),
        "--warnings".into(),
    ]
}
