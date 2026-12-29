//! The `qt + linux` target.
//!
//! Generates a C++20 / Qt 6 Quick (QML + Qt Quick Controls 2) application from
//! the shared IR, integrating with KDE Plasma / Breeze and freedesktop Linux
//! desktop conventions. The Rust engine runs in-process behind `bern-ffi`,
//! linked statically as `libbern_app.a`.

mod cpp;
mod glue;
pub mod icons;
mod style;

use bern_ir::spec::COMPONENTS;
use bern_ir::{Application, IR_VERSION, Node};
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, Target, TargetConfig, TargetDescriptor, WindowCapabilities, archive, check_common,
    dist_dir, feature, files_below, icon, package_architecture, skill,
};
use std::path::{Path, PathBuf};

pub use cpp::Generator;
pub use glue::MINIMUM_QT;

/// The C++ runtime sources copied into every generated Qt 6 application.
pub(crate) const RUNTIME: &[(&str, &str)] = &[
    ("bern_base.h", include_str!("../templates/cpp/bern_base.h")),
    (
        "bern_base.cpp",
        include_str!("../templates/cpp/bern_base.cpp"),
    ),
    (
        "bern_pictures.h",
        include_str!("../templates/cpp/bern_pictures.h"),
    ),
    (
        "bern_main.cpp",
        include_str!("../templates/cpp/bern_main.cpp"),
    ),
    ("bern_qt.h", include_str!("../templates/cpp/bern_qt.h")),
    (
        "bern_qt_core.cpp",
        include_str!("../templates/cpp/bern_qt_core.cpp"),
    ),
    (
        "bern_qt_layout.cpp",
        include_str!("../templates/cpp/bern_qt_layout.cpp"),
    ),
    (
        "bern_qt_controls.cpp",
        include_str!("../templates/cpp/bern_qt_controls.cpp"),
    ),
    (
        "bern_qt_drawing.cpp",
        include_str!("../templates/cpp/bern_qt_drawing.cpp"),
    ),
    (
        "bern_qt_overlay.cpp",
        include_str!("../templates/cpp/bern_qt_overlay.cpp"),
    ),
    (
        "bern_qt_windows.cpp",
        include_str!("../templates/cpp/bern_qt_windows.cpp"),
    ),
];

/// The Qt Quick / QML templates copied into `app/qml/` of every generated app.
pub(crate) const QML: &[(&str, &str)] = &[
    (
        "bern_qml.qrc",
        include_str!("../templates/qml/bern_qml.qrc"),
    ),
    (
        "bern_qml_webengine.qrc",
        include_str!("../templates/qml/bern_qml_webengine.qrc"),
    ),
    (
        "Bern/BernWindow.qml",
        include_str!("../templates/qml/Bern/BernWindow.qml"),
    ),
    (
        "Bern/BernButton.qml",
        include_str!("../templates/qml/Bern/BernButton.qml"),
    ),
    (
        "Bern/BernSwitch.qml",
        include_str!("../templates/qml/Bern/BernSwitch.qml"),
    ),
    (
        "Bern/BernSlider.qml",
        include_str!("../templates/qml/Bern/BernSlider.qml"),
    ),
    (
        "Bern/BernTextField.qml",
        include_str!("../templates/qml/Bern/BernTextField.qml"),
    ),
    (
        "Bern/BernComboBox.qml",
        include_str!("../templates/qml/Bern/BernComboBox.qml"),
    ),
    (
        "Bern/BernProgress.qml",
        include_str!("../templates/qml/Bern/BernProgress.qml"),
    ),
    (
        "Bern/BernScrollView.qml",
        include_str!("../templates/qml/Bern/BernScrollView.qml"),
    ),
    (
        "Bern/BernSplitPane.qml",
        include_str!("../templates/qml/Bern/BernSplitPane.qml"),
    ),
    (
        "Bern/BernTabBar.qml",
        include_str!("../templates/qml/Bern/BernTabBar.qml"),
    ),
    (
        "Bern/BernPopup.qml",
        include_str!("../templates/qml/Bern/BernPopup.qml"),
    ),
    (
        "Bern/BernDialog.qml",
        include_str!("../templates/qml/Bern/BernDialog.qml"),
    ),
    (
        "Bern/BernDrawer.qml",
        include_str!("../templates/qml/Bern/BernDrawer.qml"),
    ),
    (
        "Bern/BernToolTip.qml",
        include_str!("../templates/qml/Bern/BernToolTip.qml"),
    ),
    (
        "Bern/BernWebPage.qml",
        include_str!("../templates/qml/Bern/BernWebPage.qml"),
    ),
];

/// Sizes rendered for `StatusItem(image:)` in Linux status notifier areas.
pub(crate) const STATUS_SIDES: [u32; 6] = [16, 22, 24, 32, 48, 64];

pub struct QtLinux;

fn component_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| COMPONENTS.iter().map(|spec| spec.name).collect())
}

/// IR features this target builds (aligned with `gtk-linux` and `winui3-windows`).
const FEATURES: &[&str] = &[
    feature::BUTTON_CONTENT,
    feature::SCROLL_ANCHOR,
    feature::SCROLL_BROWSING,
    feature::BOUND_BLUR,
    feature::TEXT_BOLD,
    feature::TAB_ACCESSORY,
    feature::REVEAL,
    feature::POINTER_EVENTS,
    feature::WHEEL,
    feature::HOVER,
    feature::SLIDER_HOVER,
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
    feature::TABLE,
    feature::CONTROLLED_TEXT,
    feature::WATCH,
    feature::LOGIN_SWITCH,
    feature::PASTE,
    feature::RUNTIME_THEME,
    feature::RUNTIME_PALETTE,
    feature::RUNTIME_IMAGES,
    feature::PICTURE_FILLS,
    feature::COVER_IMAGES,
    feature::FILE_PICK,
    feature::SCROLL_SNAP,
    feature::RAILS,
    feature::POPOVER_BUTTON,
    feature::SIZE_CLASSES,
    feature::TEXT_WEIGHTS,
    feature::TEXT_LINES,
    feature::IMAGE_CORNERS,
    feature::SIDEBAR_WIDTH,
    feature::CONTROLLED_VALUES,
    feature::SEARCH_PALETTE,
    feature::IMAGE_TEMPLATE,
    feature::ADAPTIVE_IMAGES,
    feature::SCALED_SCENE,
    feature::ACCORDION_LAYOUT,
    feature::CAPSULE_CONTROLS,
    feature::MODAL_FLOW_TIMER,
    feature::PAGE_BADGES,
    feature::IDLE_CONTROL,
    feature::QUIET_SHORTCUTS,
    feature::APP_ICONS,
    feature::POPUP_PLACEMENT,
    feature::SWITCH_KNOB,
    feature::BOLD_MENUS,
    feature::TOOLTIP_KEYS,
    feature::VERTICAL_SLIDERS,
    feature::HOLD_SHORTCUTS,
    feature::NATIVE_LISTS,
    feature::FILL_BUTTONS,
    feature::GRID_CELLS,
    feature::PAGE_SEARCH,
    feature::FORM_LAYOUT,
    feature::MODAL_COVER,
    feature::WINDOW_SHORT,
    // Not applicable on Linux desktop; declared so cross-platform apps do not warn.
    feature::WINDOW_LANDSCAPE,
    feature::WINDOW_KEEP_SCREEN_ON,
    feature::TEXT_FORMATS,
    feature::EDGE_GROW,
    feature::DELAYED_APPEAR,
    feature::TOOLBAR_LEADING,
    feature::AXIS_PADDING,
    feature::ICON_MENUS,
    feature::ICON_LABELS,
    feature::ICON_TABS,
    feature::ROW_BASELINE,
    feature::SIDEBAR_HEADER,
    feature::UNTITLED_DETAIL,
    feature::NATIVE_VIEW,
];

/// Motion properties this target shows.
const MOTION: &[&str] = &[
    "appear",
    "disappear",
    "reflow",
    "hero",
    "animate",
    "scroll_scale",
    "scroll_opacity",
    "scroll_origin_x",
    "scroll_origin_y",
    "nudge",
    "nudge_key",
    "nudge_scale",
    "nudge_motion",
    "reduce_motion",
    "spin",
    "spin_period",
    "glow",
    "glow_opacity",
    "blur",
    "appear_delay",
    "stagger",
    "idle_area",
    "cursor_hidden",
];

/// Directory name of the product, e.g. `Showcase` for app id `showcase`.
pub fn product_name(app: &Application) -> String {
    bern_target_api::names::pascal(&app.app.id)
}

fn executable(app: &Application) -> String {
    app.app.id.replace('_', "-")
}

/// Where the agent skill finds the CLI: beside `bin/` in the build, archive,
/// and `/opt/<bundle id>/bin/<executable>` when installed via `.deb`.
fn skill_place(app: &Application) -> skill::Place {
    skill::Place::beside_bin(app, false).installed(format!(
        "/opt/{}/bin/{}",
        app.app.bundle_id,
        executable(app)
    ))
}

/// The application icon beside the executable: `icons/<bundle id>.png`.
pub fn icon_file(app: &Application) -> PathBuf {
    PathBuf::from("icons").join(format!("{}.png", app.app.bundle_id))
}

/// Optional dark-mode application icon beside the executable:
/// `icons/<bundle id>-dark.png`.
pub fn dark_icon_file(app: &Application) -> PathBuf {
    PathBuf::from("icons").join(format!("{}-dark.png", app.app.bundle_id))
}

/// Relative path of an alternate icon beside the executable.
pub(crate) fn alternate_icon_path(app: &Application, name: &str) -> String {
    format!("icons/{}-{name}.png", app.app.bundle_id)
}

const THEME_DIR: &str = "icons/hicolor";

fn theme_files_named(id: &str, dir: &Path) -> Result<Vec<(icon::ThemeIcon, PathBuf)>, String> {
    Ok(icon::theme_icons(dir)?
        .into_iter()
        .map(|one| {
            let name = if one.symbolic {
                format!("{id}-symbolic.{}", one.extension)
            } else {
                format!("{id}.{}", one.extension)
            };
            let place = one.folder.join(name);
            (one, place)
        })
        .collect())
}

fn theme_files(app: &Application, dir: &Path) -> Result<Vec<(icon::ThemeIcon, PathBuf)>, String> {
    theme_files_named(&app.app.bundle_id, dir)
}

/// The application's own `.svg` icons, each outlined in a 20×20 square.
pub(crate) fn app_icon_paths(
    app: &Application,
    context: &BuildContext,
) -> Result<Vec<(String, String)>, Vec<Diagnostic>> {
    bern_target_api::app_icon::used(app)
        .into_iter()
        .map(|name| {
            let path = bern_target_api::svg::resource_path(context, &name);
            bern_target_api::app_icon::outline(&path)
                .map(|data| (name.clone(), data))
                .map_err(|message| vec![Diagnostic::error(format!("icon `{name}`: {message}"))])
        })
        .collect()
}

/// Files writable only by their owner: 644 for files, 755 for executables/dirs.
fn normalize_permissions(dir: &Path) -> BuildStep {
    BuildStep::Run {
        description: "Set the file permissions".into(),
        program: "chmod".into(),
        args: vec![
            "-R".into(),
            "u+rwX,go+rX,go-w".into(),
            dir.display().to_string(),
        ],
        cwd: dir.parent().unwrap_or(dir).to_path_buf(),
        env: vec![],
    }
}

/// Generate Linux application icons (primary, optional dark, alternates, status).
fn collect_linux_icons(
    app: &Application,
    context: &BuildContext,
    prefix: &Path,
) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
    let mut files = Vec::new();
    let failed = |message: String| vec![Diagnostic::error(message)];
    let read = |path: &Path| {
        std::fs::read(path)
            .map_err(|error| failed(format!("cannot read {}: {error}", path.display())))
    };
    match icon::source(app, "linux", &context.project_dir) {
        icon::Source::Native(dir) => {
            let icons = theme_files(app, &dir)
                .map_err(|message| failed(format!("the Linux icon {} {message}", dir.display())))?;
            let largest = icons
                .iter()
                .filter(|(one, _)| !one.symbolic)
                .filter_map(|(one, _)| one.size.map(|size| (size, &one.path)))
                .max_by_key(|(size, _)| *size)
                .map(|(_, path)| path)
                .expect("an icon theme has a PNG");
            files.push(GeneratedFile {
                path: prefix.join(icon_file(app)),
                contents: read(&dir.join(largest))?,
            });
            for (one, place) in &icons {
                files.push(GeneratedFile {
                    path: prefix.join(THEME_DIR).join(place),
                    contents: read(&dir.join(&one.path))?,
                });
            }
        }
        _ => {
            let images = icon::images(app, "linux", &context.project_dir, icon::Shape::AsDrawn)
                .map_err(failed)?;
            files.push(GeneratedFile {
                path: prefix.join(icon_file(app)),
                contents: icon::largest(&images).png.to_vec(),
            });
        }
    }
    if let Some(dark_source) = icon::dark_source(app, "linux", &context.project_dir) {
        let dark_id = format!("{}-dark", app.app.bundle_id);
        match dark_source {
            icon::Source::Native(dir) => {
                let icons = theme_files_named(&dark_id, &dir).map_err(|message| {
                    failed(format!("the Linux dark icon {} {message}", dir.display()))
                })?;
                let largest = icons
                    .iter()
                    .filter(|(one, _)| !one.symbolic)
                    .filter_map(|(one, _)| one.size.map(|size| (size, &one.path)))
                    .max_by_key(|(size, _)| *size)
                    .map(|(_, path)| path)
                    .expect("an icon theme has a PNG");
                files.push(GeneratedFile {
                    path: prefix.join(dark_icon_file(app)),
                    contents: read(&dir.join(largest))?,
                });
                for (one, place) in &icons {
                    files.push(GeneratedFile {
                        path: prefix.join(THEME_DIR).join(place),
                        contents: read(&dir.join(&one.path))?,
                    });
                }
            }
            icon::Source::Png(_) => {
                if let Some(images) =
                    icon::dark_images(app, "linux", &context.project_dir).map_err(failed)?
                {
                    files.push(GeneratedFile {
                        path: prefix.join(dark_icon_file(app)),
                        contents: icon::largest(&images).png.to_vec(),
                    });
                }
            }
            icon::Source::Logo => {}
        }
    }
    for (name, source) in icon::alternates(app, "linux", &context.project_dir).map_err(failed)? {
        let contents = match source {
            icon::Source::Native(dir) => {
                let largest = icon::theme_icons(&dir)
                    .map_err(|message| {
                        failed(format!("the Linux icon {} {message}", dir.display()))
                    })?
                    .into_iter()
                    .filter(|one| !one.symbolic)
                    .filter_map(|one| one.size.map(|size| (size, one.path)))
                    .max_by_key(|(size, _)| *size)
                    .map(|(_, path)| path)
                    .expect("an icon theme has a PNG");
                read(&dir.join(largest))?
            }
            icon::Source::Png(path) => read(&path)?,
            icon::Source::Logo => continue,
        };
        files.push(GeneratedFile {
            path: prefix.join(alternate_icon_path(app, &name)),
            contents,
        });
    }
    if let Some(name) = icon::status_image(app) {
        let path = bern_target_api::svg::resource_path(context, name);
        for side in STATUS_SIDES {
            files.push(GeneratedFile {
                path: prefix.join(format!("icons/status/{side}.png")),
                contents: icon::status_picture(&path, side, icon::ON_LIGHT).map_err(|message| {
                    vec![Diagnostic::error(format!("StatusItem image: {message}"))]
                })?,
            });
        }
    }
    Ok(files)
}

impl Target for QtLinux {
    fn build_hosts(&self) -> &'static [&'static str] {
        &["linux"]
    }

    fn descriptor(&self) -> TargetDescriptor {
        TargetDescriptor {
            styles: style::SUPPORT,
            motion: MOTION,
            window_chrome: true,
            text_marks: true,
            dynamic_items: true,
            features: FEATURES,
            id: "qt-linux",
            ui: "qt",
            platforms: &["linux"],
            version: env!("CARGO_PKG_VERSION"),
            ir_versions: IR_VERSION..=IR_VERSION,
            color_source: ColorSource::Native,
            components: component_names(),
            windows: WindowCapabilities {
                native: true,
                virtual_windows: false,
                floating: true,
            },
            channels: &["ipc"],
            media: Some(MediaSupport {
                contract_versions: bern_media::MEDIA_CONTRACT_VERSION
                    ..=bern_media::MEDIA_CONTRACT_VERSION,
                backend: "qt-multimedia",
                backend_version: "1",
                presenter: "qtquick-video",
                presenter_version: "1",
                background_playback: true,
                multi_view: true,
            }),
        }
    }

    fn check(&self, app: &Application, config: &TargetConfig) -> Vec<Diagnostic> {
        let app = &bern_target_api::svg::prepare(app, config);
        let mut diagnostics = check_common(self, app);
        let framework = bern_target_api::texts::framework_languages();
        for language in &app.languages.supported {
            if !framework.contains(&language.as_str()) {
                diagnostics.push(Diagnostic::error(format!(
                    "the Qt runtime has no `{language}` translation of its own texts; supported: {}",
                    framework.join(", ")
                )));
            }
        }
        for channel in &config.channels {
            if !self.descriptor().channels.contains(&channel.as_str()) {
                diagnostics.push(Diagnostic::error(format!(
                    "target `{}`: channel `{channel}` is not available on Linux",
                    config.name
                )));
            }
        }
        diagnostics.extend(bern_target_api::icon_set::check(
            app,
            "the Qt icon set",
            icons::has,
        ));
        let mut visit = |node: &Node| {
            if let Node::Element(element) = node
                && element.kind == "Picker"
                && let Some(field) = element.field("value")
                && let bern_protocol::Type::Enum { name } = &field.ty
                && app
                    .types
                    .enum_def(name)
                    .is_some_and(|def| !def.is_unit_only())
            {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "`Picker` lists the variants of `{name}`, which must not carry data"
                    ))
                    .at(element.source.clone()),
                );
            }
        };
        for component in &app.components {
            component.body.walk(&mut visit);
        }
        for window in &app.windows.windows {
            window.content.walk(&mut visit);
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
        let executable = executable(app);
        let profile = if context.release { "release" } else { "debug" };
        let glue_target_dir = context.workspace_dir.join("target/bern-glue-qt-linux");
        let engine = glue_target_dir.join(profile).join("libbern_app.a");
        let bundle = context.output_dir.join(&product);
        let with_webengine =
            bern_target_api::svg::webpage_used(app) || bern_target_api::script::webview(context);

        let generator = Generator::with_project_dir(app, &context.project_dir)
            .with_app_icons(app_icon_paths(app, context)?)
            .with_webengine(with_webengine);
        let native_cpp = generator.native_cpp_files();
        let native_qml = generator.native_qml_files();
        let has_native_qrc = !native_qml.is_empty();

        let sharded = app.components.len() > cpp::UI_SHARD_THRESHOLD;
        let ui_files: Vec<(String, String)> = if sharded {
            generator.ui_sharded()
        } else {
            vec![
                ("app_ui.inl".into(), generator.interface()),
                ("app_ui.cpp".into(), generator.ui_unit()),
            ]
        };
        let extra_ui_sources: Vec<String> = ui_files
            .iter()
            .filter(|(name, _)| name.ends_with(".cpp") && name != "app_ui.cpp")
            .map(|(name, _)| name.clone())
            .collect();

        let mut files = vec![
            GeneratedFile::text("glue/Cargo.toml", glue::cargo_toml(context, app)),
            GeneratedFile::text("glue/src/lib.rs", glue::lib_rs(context, app)),
            GeneratedFile::text(
                "tools/Cargo.toml",
                bern_target_api::glue::tools_cargo_toml(context, app),
            ),
            GeneratedFile::text("tools/src/cli.rs", glue::cli_rs(context, app)),
            GeneratedFile::text(
                "app/CMakeLists.txt",
                glue::cmake_lists(&glue::CmakeSpec {
                    executable: &executable,
                    with_webengine,
                    has_native_qrc,
                    ejected: false,
                    prebuilt_engine: false,
                    extra_ui_sources,
                }),
            ),
            GeneratedFile::text(
                "app/build.sh",
                glue::build_script(&glue::BuildScript {
                    bundle: &bundle,
                    executable: &executable,
                    glue_manifest: &context.output_dir.join("glue/Cargo.toml"),
                    glue_target_dir: &glue_target_dir,
                    engine: &engine,
                    release: context.release,
                }),
            ),
            GeneratedFile::text("app/app_id.h", generator.identity()),
            GeneratedFile::text(
                "app/app_catalog.cpp",
                generator.catalog(app.protocol.fingerprint()),
            ),
            GeneratedFile::text(
                PathBuf::from(&product).join(format!("{}.desktop", app.app.bundle_id)),
                glue::desktop_entry(app, &bundle.join(&executable), &bundle.join(icon_file(app))),
            ),
        ];
        for (name, contents) in ui_files {
            files.push(GeneratedFile::text(format!("app/{name}"), contents));
        }

        for (name, contents) in RUNTIME {
            files.push(GeneratedFile::text(
                format!("app/runtime/{name}"),
                *contents,
            ));
        }
        for (name, contents) in QML {
            files.push(GeneratedFile::text(format!("app/qml/{name}"), *contents));
        }
        for (rel, contents) in native_cpp {
            files.push(GeneratedFile::text(format!("app/{rel}"), contents));
        }
        if has_native_qrc {
            files.push(GeneratedFile::text(
                "app/app_native.qrc",
                glue::native_qrc(&native_qml),
            ));
            for (rel, contents) in native_qml {
                files.push(GeneratedFile::text(format!("app/{rel}"), contents));
            }
        }

        files.extend(collect_linux_icons(app, context, Path::new(&product))?);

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
            "ui": "qt",
            "platform": "linux",
            "ir_version": app.ir_version,
            "generator": "bern-backend-qt",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "toolkit": { "qt": MINIMUM_QT },
            "architecture": std::env::consts::ARCH,
            "profile": profile,
            "engine_deployment": "in-process",
            "ui_bridge": "cpp",
            "channels": context.target.channels,
            "color_source": "native",
            "protocol": app.protocol.namespace,
            "protocol_fingerprint": format!("{:016x}", app.protocol.fingerprint()),
            "languages": app.languages.supported,
            "media": media,
            "resources": app.resources.iter().map(|resource| &resource.name).collect::<Vec<_>>(),
            "product": product,
        });
        files.push(GeneratedFile::text(
            "build.json",
            serde_json::to_string_pretty(&manifest).expect("manifest"),
        ));
        files.extend(bern_target_api::svg::static_files(app, context)?);
        bern_target_api::script::configure(&mut files, context);
        Ok(files)
    }

    fn plan(
        &self,
        app: &Application,
        context: &BuildContext,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let executable = executable(app);
        let output = &context.output_dir;
        let bundle = output.join(&product);
        let profile = if context.release { "release" } else { "debug" };
        let glue_target = context.workspace_dir.join("target/bern-glue-qt-linux");
        let tools_target = context.workspace_dir.join("target/bern-tools");
        let tools_built = tools_target.join(profile);
        let mut cargo = vec![
            "rustc".to_string(),
            "--lib".into(),
            "--manifest-path".into(),
            output.join("glue/Cargo.toml").display().to_string(),
            "--target-dir".into(),
            glue_target.display().to_string(),
        ];
        let mut tools_cargo = vec![
            "build".to_string(),
            "--manifest-path".into(),
            output.join("tools/Cargo.toml").display().to_string(),
            "--target-dir".into(),
            tools_target.display().to_string(),
        ];
        if context.release {
            cargo.push("--release".into());
            tools_cargo.push("--release".into());
        }
        let native_libs_file = glue_target.join(profile).join("libbern_app.native-libs");
        cargo.extend([
            "--".into(),
            format!("--print=native-static-libs={}", native_libs_file.display()),
        ]);
        let mut steps = vec![
            BuildStep::Run {
                description: "Build the engine library".into(),
                program: "cargo".into(),
                args: cargo,
                cwd: output.join("glue"),
                env: vec![],
            },
            BuildStep::Run {
                description: "Build the command line".into(),
                program: "cargo".into(),
                args: tools_cargo,
                cwd: output.join("tools"),
                env: vec![],
            },
            BuildStep::CreateDir {
                path: bundle.clone(),
            },
            BuildStep::Run {
                description: "Build the Qt 6 application".into(),
                program: "bash".into(),
                args: vec![output.join("app/build.sh").display().to_string()],
                cwd: output.join("app"),
                env: vec![],
            },
            BuildStep::Mirror {
                dir: bundle.join("resources"),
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
                keep: vec![],
            },
            BuildStep::program_dir(output.join("bin"), [&executable]),
            BuildStep::Copy {
                from: tools_built.join(&executable),
                to: output.join("bin").join(&executable),
            },
        ];
        let listens = skill::listens(&context.target.channels);
        let place = listens.then(|| skill_place(app));
        steps.extend(skill::steps(app, output, place.as_ref()));
        let mut products = vec![
            bundle.join(&executable),
            output.join("bin").join(&executable),
        ];
        if listens {
            products.push(output.join(skill::path(app)));
        }
        Ok(BuildPlan {
            steps,
            notes: Vec::new(),
            run: Some(Run::Program(bundle.join(&executable))),
            products,
        })
    }

    fn package(
        &self,
        app: &Application,
        context: &BuildContext,
        _signing: &Signing,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let executable = executable(app);
        let output = &context.output_dir;
        let bundle = output.join(&product);
        let stage = output.join("package");
        let dist = dist_dir(context);
        let id = &app.app.bundle_id;
        let desktop = format!("{id}.desktop");
        let read = |error: std::io::Error| {
            vec![Diagnostic::error(format!(
                "cannot read {}: {error}",
                bundle.display()
            ))]
        };
        let mut files: Vec<_> = files_below(&bundle)
            .map_err(read)?
            .into_iter()
            .filter(|(_, path)| path != Path::new(&desktop))
            .collect();
        files.push((
            output.join("bin").join(&executable),
            PathBuf::from("bin").join(&executable),
        ));
        if skill::listens(&context.target.channels) {
            files.push((output.join(skill::path(app)), skill::path(app)));
        }
        let portable = stage.join(&product);
        let (archive_step, archive_file) = archive(
            &portable,
            &dist.join(format!(
                "{product}-{}-linux-{}-qt",
                app.app.version,
                package_architecture()
            )),
        );
        let mut steps = vec![
            BuildStep::RemoveIfExists {
                path: stage.clone(),
            },
            BuildStep::CreateDir { path: dist.clone() },
            BuildStep::Mirror {
                dir: portable,
                files: files.clone(),
                keep: vec![],
            },
            BuildStep::RemoveIfExists {
                path: archive_file.clone(),
            },
            normalize_permissions(&stage),
            archive_step,
        ];
        let mut products = vec![archive_file];
        let mut notes = Vec::new();
        let dpkg = std::process::Command::new("dpkg-deb")
            .arg("--version")
            .output()
            .is_ok_and(|output| output.status.success());
        if dpkg {
            let root = stage.join("deb");
            let installed = PathBuf::from("/opt").join(id);
            let mut icons: Vec<(PathBuf, Vec<u8>)> =
                match icon::source(app, "linux", &context.project_dir) {
                    icon::Source::Native(dir) => {
                        let mut icons = Vec::new();
                        for (_, place) in theme_files(app, &dir)
                            .map_err(|message| vec![Diagnostic::error(message)])?
                        {
                            let contents =
                                std::fs::read(bundle.join(THEME_DIR).join(&place)).map_err(read)?;
                            icons.push((place, contents));
                        }
                        icons
                    }
                    _ => {
                        let icon_bytes =
                            std::fs::read(bundle.join(icon_file(app))).map_err(read)?;
                        let size = icon::png_size(&icon_bytes).map_or(256, |(width, _)| width);
                        vec![(
                            PathBuf::from(format!("{size}x{size}/apps/{id}.png")),
                            icon_bytes,
                        )]
                    }
                };
            if let Some(dark_source) = icon::dark_source(app, "linux", &context.project_dir) {
                let dark_id = format!("{id}-dark");
                match dark_source {
                    icon::Source::Native(dir) => {
                        for (_, place) in theme_files_named(&dark_id, &dir)
                            .map_err(|message| vec![Diagnostic::error(message)])?
                        {
                            let contents =
                                std::fs::read(bundle.join(THEME_DIR).join(&place)).map_err(read)?;
                            icons.push((place, contents));
                        }
                    }
                    icon::Source::Png(_) => {
                        let icon_bytes =
                            std::fs::read(bundle.join(dark_icon_file(app))).map_err(read)?;
                        let size = icon::png_size(&icon_bytes).map_or(256, |(width, _)| width);
                        icons.push((
                            PathBuf::from(format!("{size}x{size}/apps/{dark_id}.png")),
                            icon_bytes,
                        ));
                    }
                    icon::Source::Logo => {}
                }
            }
            let architecture = match std::env::consts::ARCH {
                "aarch64" => "arm64",
                "x86_64" => "amd64",
                other => other,
            };
            let deb = dist.join(format!(
                "{product}-{}-linux-{}-qt.deb",
                app.app.version,
                package_architecture()
            ));
            let installed_size: u64 = files
                .iter()
                .filter_map(|(source, _)| std::fs::metadata(source).ok())
                .map(|metadata| metadata.len())
                .sum();
            steps.extend([
                BuildStep::Mirror {
                    dir: root.join(installed.strip_prefix("/").expect("absolute")),
                    files,
                    keep: vec![],
                },
                BuildStep::Write {
                    path: root.join("usr/share/applications").join(&desktop),
                    contents: glue::desktop_entry(app, &installed.join(&executable), Path::new(id))
                        .into_bytes(),
                },
                BuildStep::CreateDir {
                    path: root.join("usr/bin"),
                },
                BuildStep::Run {
                    description: "Link the launcher".into(),
                    program: "ln".into(),
                    args: vec![
                        "-s".into(),
                        installed.join(&executable).display().to_string(),
                        root.join("usr/bin").join(&executable).display().to_string(),
                    ],
                    cwd: stage.clone(),
                    env: vec![],
                },
                BuildStep::Write {
                    path: root.join("DEBIAN/control"),
                    contents: glue::debian_control(
                        app,
                        &executable,
                        architecture,
                        installed_size.div_ceil(1024),
                        bern_target_api::script::webview(context),
                    )
                    .into_bytes(),
                },
            ]);
            for (place, contents) in icons {
                steps.push(BuildStep::Write {
                    path: root.join("usr/share/icons/hicolor").join(place),
                    contents,
                });
            }
            for (place, contents) in glue::file_menus(app, &installed.join(&executable), id) {
                steps.push(BuildStep::Write {
                    path: root.join(place),
                    contents: contents.into_bytes(),
                });
            }
            steps.extend([
                BuildStep::RemoveIfExists { path: deb.clone() },
                normalize_permissions(&root),
                BuildStep::Run {
                    description: "Make the Debian package".into(),
                    program: "dpkg-deb".into(),
                    args: vec![
                        "--root-owner-group".into(),
                        "-Zxz".into(),
                        "-z9".into(),
                        "--build".into(),
                        root.display().to_string(),
                        deb.display().to_string(),
                    ],
                    cwd: stage.clone(),
                    env: vec![],
                },
            ]);
            products.insert(0, deb);
        } else {
            notes.push(format!(
                "dpkg-deb is not installed here, so there is no .deb; the .tar.gz runs on any Linux with Qt {MINIMUM_QT}+"
            ));
        }
        Ok(BuildPlan {
            steps,
            products,
            run: None,
            notes,
        })
    }

    fn supports_prebuilt_eject(&self) -> bool {
        true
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
        use bern_target_api::eject::{
            EjectEngine, EjectedProject, clean_generated_file, copy_declared_resources, readme,
            sanitized_context,
        };
        let sanitized = sanitized_context(context, options);
        let context = &sanitized.with_agent(context.agent);
        let app = &bern_target_api::svg::prepare(app, &context.target);
        bern_target_api::svg::validate(app, context)?;
        let product = product_name(app);
        let exe = executable(app);
        let with_webengine =
            bern_target_api::svg::webpage_used(app) || bern_target_api::script::webview(context);

        let generator = Generator::with_project_dir(app, &context.project_dir)
            .with_app_icons(app_icon_paths(app, context)?)
            .with_webengine(with_webengine);
        let native_qml = generator.native_qml_files();
        let has_native_qrc = !native_qml.is_empty();

        let mut files = vec![
            GeneratedFile::text(
                "CMakeLists.txt",
                glue::cmake_lists(&glue::CmakeSpec {
                    executable: &exe,
                    with_webengine,
                    has_native_qrc,
                    ejected: true,
                    prebuilt_engine: options.engine == EjectEngine::Prebuilt,
                    extra_ui_sources: Vec::new(),
                }),
            ),
            GeneratedFile::text("src/app_id.h", generator.identity()),
            GeneratedFile::text("src/catalog/app_catalog.cpp", generator.catalog(0)),
            GeneratedFile::text("src/ui/app_ui.cpp", generator.ui_unit()),
            GeneratedFile::text(
                PathBuf::from("assets").join(format!("{}.desktop", app.app.bundle_id)),
                glue::desktop_entry(app, Path::new(&exe), Path::new(&app.app.bundle_id)),
            ),
        ];

        for (rel, content) in generator.interface_split() {
            files.push(GeneratedFile::text(PathBuf::from("src").join(rel), content));
        }
        for (name, contents) in RUNTIME {
            files.push(GeneratedFile::text(
                format!("src/runtime/{name}"),
                *contents,
            ));
        }
        for (name, contents) in QML {
            files.push(GeneratedFile::text(format!("qml/{name}"), *contents));
        }
        if has_native_qrc {
            files.push(GeneratedFile::text(
                "app_native.qrc",
                glue::native_qrc(&native_qml),
            ));
            for (rel, contents) in native_qml {
                files.push(GeneratedFile::text(rel, contents));
            }
        }

        files.extend(collect_linux_icons(app, context, Path::new("assets"))?);
        files.extend(copy_declared_resources(
            app,
            context,
            Path::new("resources"),
        )?);
        for svg in bern_target_api::svg::static_files(app, context)? {
            files.push(GeneratedFile {
                path: PathBuf::from("resources").join(svg.path),
                contents: svg.contents,
            });
        }

        let mut executables = Vec::new();
        let mut rust_manifests = Vec::new();
        let mut prebuilt_staging = Vec::new();
        let mut prebuilt_steps = Vec::new();
        let glue_cargo = glue::cargo_toml_for(context, app, options.with_cli);
        let glue_lib = glue::lib_rs(context, app);

        match options.engine {
            EjectEngine::Source => {
                files.push(GeneratedFile::text("rust/glue/Cargo.toml", glue_cargo));
                files.push(GeneratedFile::text("rust/glue/src/lib.rs", glue_lib));
                rust_manifests.push(PathBuf::from("rust/glue/Cargo.toml"));
                if options.with_cli {
                    files.push(GeneratedFile::text(
                        "rust/glue/src/cli.rs",
                        glue::cli_rs(context, app),
                    ));
                }
                files.push(GeneratedFile::text(
                    "scripts/build-rust.sh",
                    glue::eject_build_rust_script(),
                ));
                executables.push(PathBuf::from("scripts/build-rust.sh"));
            }
            EjectEngine::Prebuilt => {
                prebuilt_staging.push(GeneratedFile::text("glue/Cargo.toml", glue_cargo));
                prebuilt_staging.push(GeneratedFile::text("glue/src/lib.rs", glue_lib));
                if options.with_cli {
                    prebuilt_staging.push(GeneratedFile::text(
                        "glue/src/cli.rs",
                        glue::cli_rs(context, app),
                    ));
                }
                if let Ok(lock) = std::fs::read(context.workspace_dir.join("Cargo.lock")) {
                    prebuilt_staging.push(GeneratedFile {
                        path: "glue/Cargo.lock".into(),
                        contents: lock,
                    });
                }
                bern_target_api::script::configure(&mut prebuilt_staging, context);

                let staging = &options.staging_dir;
                let profile = if options.release { "release" } else { "debug" };
                let target_dir = context.workspace_dir.join("target/bern-glue-qt-linux");
                let arch = std::env::consts::ARCH;
                let mut cargo = vec![
                    "rustc".to_string(),
                    "--lib".into(),
                    "--manifest-path".into(),
                    staging.join("glue/Cargo.toml").display().to_string(),
                    "--target-dir".into(),
                    target_dir.display().to_string(),
                ];
                if options.release {
                    cargo.push("--release".into());
                }
                let native_libs_file = target_dir.join(profile).join("libbern_app.native-libs");
                cargo.extend([
                    "--".into(),
                    format!("--print=native-static-libs={}", native_libs_file.display()),
                ]);
                let lib_dir = context.output_dir.join("lib").join(arch);
                prebuilt_steps.extend([
                    BuildStep::Run {
                        description: format!("Build prebuilt Rust engine for Linux ({arch})"),
                        program: "cargo".into(),
                        args: cargo,
                        cwd: staging.join("glue"),
                        env: vec![],
                    },
                    BuildStep::CreateDir {
                        path: lib_dir.clone(),
                    },
                    BuildStep::Copy {
                        from: target_dir.join(profile).join("libbern_app.a"),
                        to: lib_dir.join("libbern_app.a"),
                    },
                    BuildStep::Copy {
                        from: native_libs_file,
                        to: lib_dir.join("native-static-libs.txt"),
                    },
                ]);
            }
        }

        if options.with_cli && skill::listens(&context.target.channels) {
            files.push(GeneratedFile::text(
                skill::path(app),
                skill::markdown(
                    app,
                    &skill::Place {
                        cli: exe.clone(),
                        installed: None,
                        connect: None,
                    },
                ),
            ));
        }

        bern_target_api::script::configure(&mut files, context);

        let app_title = app.app.name.get(&app.languages.default).unwrap_or(&product);
        let build_help = match options.engine {
            EjectEngine::Source => format!(
                "Install Qt {MINIMUM_QT}+ development packages (`qt6-base-dev`, `qt6-declarative-dev`, `qt6-svg-dev`, and optionally `qt6-multimedia-dev` / `qt6-webengine-dev`), CMake, and Rust, then run:\n\n```sh\ncmake -S . -B build -DCMAKE_BUILD_TYPE=Release\ncmake --build build --parallel 2\n./build/{exe}\n```"
            ),
            EjectEngine::Prebuilt => format!(
                "Install Qt {MINIMUM_QT}+ development packages and CMake (no Rust toolchain required; the pre-compiled engine archive is bundled in `lib/`), then run:\n\n```sh\ncmake -S . -B build -DCMAKE_BUILD_TYPE=Release\ncmake --build build --parallel 2\n./build/{exe}\n```"
            ),
        };
        let layout_help = "- `CMakeLists.txt` — Standalone Qt 6 CMake project\n- `src/catalog/app_catalog.cpp` — Localized strings, types, commands, sessions, and icons\n- `src/ui/app_ui.cpp` & `src/ui/app_ui.inl` — UI entry point\n- `src/ui/views/` & `src/ui/windows/` — Split C++ UI components and windows\n- `src/runtime/` — Self-contained Bern Qt 6 C++ runtime\n- `qml/` — Qt Quick Controls 2 QML templates\n- `resources/` & `assets/` — Bundled application resources, icons, and `.desktop` entry";
        files.push(GeneratedFile::text(
            "README.md",
            readme(
                app_title,
                "Linux · Qt 6 QML",
                options.engine,
                &[
                    ("Building & Running", &build_help),
                    ("Project Layout", layout_help),
                ],
            ),
        ));

        let files = files.into_iter().map(clean_generated_file).collect();
        Ok(EjectedProject {
            files,
            executables,
            rust_manifests,
            rust_root: PathBuf::from("rust"),
            prebuilt_staging,
            prebuilt_steps,
            notes: vec![format!(
                "Run `cmake -S . -B build && cmake --build build --parallel 2` inside the ejected folder on Linux with Qt {MINIMUM_QT}+."
            )],
        })
    }
}
