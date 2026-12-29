//! The `swiftui + macos` target, and with it the `swiftui + ios`,
//! `swiftui + tvos` and `swiftui + watchos` targets.
//!
//! Generates idiomatic SwiftUI from the shared IR: standard scenes,
//! containers and controls, which keep the system styles and colors
//! unless the app declares style overrides. The engine runs in the app
//! process; the build links it as a static library.

mod dmg;
mod glue;
pub mod ios;
mod ios16;
mod names;
mod resources;
mod style;
mod swift;
mod swift_build;
pub mod tvos;
pub mod watchos;
mod xcode;

use bern_ir::spec::COMPONENTS;
use bern_ir::{Application, IR_VERSION, Node, WindowInitial, WindowRole};
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, Target, TargetConfig, TargetDescriptor, WindowCapabilities, check_common, dist_dir,
    icon, package_architecture, skill,
};
use std::path::{Path, PathBuf};

pub use ios::{MINIMUM_IOS, SwiftUiIos};
pub use swift::{Generator, Platform};
pub use tvos::{MINIMUM_TVOS, SwiftUiTvos};
pub use watchos::{MINIMUM_WATCHOS, SwiftUiWatchos};

/// Minimum deployment target, chosen in the design document.
pub const MINIMUM_MACOS: &str = "14.0";

/// Launch Services' tool, which registers an app bundle and its icon.
const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// The application icon in `Contents/Resources` (`CFBundleIconFile`).
pub const ICON_FILE: &str = "AppIcon.icns";
/// The status item's picture in `Contents/Resources`, at one and two
/// pixels per point.
pub const STATUS_IMAGE: &str = "BernStatusIcon.png";
pub const STATUS_IMAGE_2X: &str = "BernStatusIcon@2x.png";

/// A declared Icon Composer document, copied outside the bundle under the
/// icon's name for `actool`, which compiles it into the bundle's
/// `Assets.car` and writes [`ICON_FILE`] beside it for earlier systems.
pub const ICON_DOCUMENT: &str = "AppIcon.icon";

/// The asset or resource name of the alternate icon `name`, beside
/// `AppIcon`: what `WindowSet(icon:)` switches to.
pub(crate) fn alternate_icon(name: &str) -> String {
    format!("AppIcon-{name}")
}

/// The alternate icons `WindowSet(icon:)` can switch to on `platform`, by
/// name, and where each comes from; an error names one with nothing for
/// the platform.
pub(crate) fn alternate_icons(
    app: &Application,
    platform: &str,
    project_dir: &Path,
) -> Result<Vec<(String, icon::Source)>, Vec<Diagnostic>> {
    icon::alternates(app, platform, project_dir).map_err(|message| vec![Diagnostic::error(message)])
}

/// The Icon Composer document `app` declares for `platform`, if any.
pub(crate) fn icon_document(
    app: &Application,
    platform: &str,
    project_dir: &Path,
) -> Option<PathBuf> {
    match icon::source(app, platform, project_dir) {
        icon::Source::Native(path) if icon::is_icon_document(&path) => Some(path),
        _ => None,
    }
}

/// The files of the Icon Composer document at `dir`, generated under
/// `into`.
pub(crate) fn icon_document_files(
    dir: &Path,
    into: &Path,
) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
    let failed = |message: String| vec![Diagnostic::error(message)];
    icon::icon_document(dir)
        .map_err(|message| failed(format!("the icon {} {message}", dir.display())))?
        .into_iter()
        .map(|file| {
            let contents = std::fs::read(dir.join(&file)).map_err(|error| {
                failed(format!(
                    "cannot read {}: {error}",
                    dir.join(&file).display()
                ))
            })?;
            Ok(GeneratedFile {
                path: into.join(file),
                contents,
            })
        })
        .collect()
}

/// Motion SwiftUI shows, on macOS and iOS.
pub(crate) const MOTION: &[&str] = &[
    "appear",
    "appear_delay",
    "disappear",
    "reflow",
    "hero",
    "anchor",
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
    "stagger",
    "idle_area",
    "cursor_hidden",
];

/// IR features SwiftUI builds, on macOS and iOS.
pub(crate) const FEATURES: &[&str] = &[
    bern_target_api::feature::SCROLL_ANCHOR,
    bern_target_api::feature::SCROLL_BROWSING,
    bern_target_api::feature::BOUND_BLUR,
    bern_target_api::feature::TEXT_BOLD,
    bern_target_api::feature::CONTROLLED_VALUES,
    bern_target_api::feature::SIDEBAR_WIDTH,
    bern_target_api::feature::BUTTON_CONTENT,
    bern_target_api::feature::REVEAL,
    bern_target_api::feature::POINTER_EVENTS,
    bern_target_api::feature::WHEEL,
    bern_target_api::feature::HOVER,
    bern_target_api::feature::SLIDER_HOVER,
    bern_target_api::feature::PLAYER_STATE,
    bern_target_api::feature::TOOLBAR_SEARCH,
    bern_target_api::feature::SEARCH_RESULTS,
    bern_target_api::feature::SESSION_ACTIONS,
    bern_target_api::feature::TOGGLE_BUTTON,
    bern_target_api::feature::DIALOG_WINDOWS,
    bern_target_api::feature::BOUND_LENGTHS,
    bern_target_api::feature::APPEARANCE,
    bern_target_api::feature::SHORTCUTS,
    bern_target_api::feature::BOUND_SHORTCUTS,
    bern_target_api::feature::SHORTCUT_INPUT,
    bern_target_api::feature::MENU_BAR,
    bern_target_api::feature::STATUS_ITEM,
    bern_target_api::feature::RUNTIME_THEME,
    bern_target_api::feature::RUNTIME_PALETTE,
    bern_target_api::feature::RUNTIME_IMAGES,
    bern_target_api::feature::PICTURE_FILLS,
    bern_target_api::feature::COVER_IMAGES,
    bern_target_api::feature::FILE_PICK,
    bern_target_api::feature::TABLE,
    bern_target_api::feature::CONTROLLED_TEXT,
    bern_target_api::feature::WATCH,
    bern_target_api::feature::LOGIN_SWITCH,
    bern_target_api::feature::PASTE,
    bern_target_api::feature::SCROLL_SNAP,
    bern_target_api::feature::RAILS,
    bern_target_api::feature::POPOVER_BUTTON,
    bern_target_api::feature::SIDEBAR_HEADER,
    bern_target_api::feature::TEXT_WEIGHTS,
    bern_target_api::feature::TEXT_LINES,
    bern_target_api::feature::IMAGE_CORNERS,
    bern_target_api::feature::IMAGE_TEMPLATE,
    bern_target_api::feature::ADAPTIVE_IMAGES,
    bern_target_api::feature::ACCORDION_LAYOUT,
    bern_target_api::feature::SCALED_SCENE,
    bern_target_api::feature::CAPSULE_CONTROLS,
    bern_target_api::feature::MODAL_FLOW_TIMER,
    bern_target_api::feature::PAGE_BADGES,
    bern_target_api::feature::EDGE_GROW,
    bern_target_api::feature::DELAYED_APPEAR,
    bern_target_api::feature::ROW_BASELINE,
    bern_target_api::feature::ICON_MENUS,
    bern_target_api::feature::ICON_LABELS,
    bern_target_api::feature::ICON_TABS,
    bern_target_api::feature::TOOLBAR_LEADING,
    bern_target_api::feature::AXIS_PADDING,
    bern_target_api::feature::UNTITLED_DETAIL,
    bern_target_api::feature::IDLE_CONTROL,
    bern_target_api::feature::QUIET_SHORTCUTS,
    bern_target_api::feature::APP_ICONS,
    bern_target_api::feature::POPUP_PLACEMENT,
    bern_target_api::feature::BOLD_MENUS,
    bern_target_api::feature::TOOLTIP_KEYS,
    bern_target_api::feature::VERTICAL_SLIDERS,
    bern_target_api::feature::HOLD_SHORTCUTS,
    bern_target_api::feature::NATIVE_LISTS,
    bern_target_api::feature::FILL_BUTTONS,
    bern_target_api::feature::GRID_CELLS,
    bern_target_api::feature::TAB_ACCESSORY,
    bern_target_api::feature::PAGE_SEARCH,
    bern_target_api::feature::FORM_LAYOUT,
    bern_target_api::feature::MODAL_COVER,
    bern_target_api::feature::WINDOW_SHORT,
    bern_target_api::feature::WINDOW_LANDSCAPE,
    bern_target_api::feature::WINDOW_KEEP_SCREEN_ON,
    bern_target_api::feature::SEARCH_PALETTE,
    bern_target_api::feature::SIZE_CLASSES,
    bern_target_api::feature::TEXT_FORMATS,
    bern_target_api::feature::NATIVE_VIEW,
];

pub(crate) const RUNTIME: &str = include_str!("../templates/BernRuntime.swift");

/// The runtime template with the extensions of each file kind from the
/// shared table, so pickers, drops and the Info.plist agree.
pub(crate) fn runtime_source(template: &str, engine_kinds: &str) -> String {
    let table: Vec<String> = bern_ir::spec::FILE_KIND_EXTENSIONS
        .iter()
        .map(|(kind, extensions)| {
            let list: Vec<String> = extensions.iter().map(|ext| format!("\"{ext}\"")).collect();
            format!("\"{kind}\": [{}]", list.join(", "))
        })
        .collect();
    template
        .replace("/*bern:file-extensions*/", &table.join(", "))
        .replace("/*bern:engine-opens*/", engine_kinds)
}
/// The application's own `.svg` icons, outlined into 20-unit contours for
/// SwiftUI `Path` drawing in the control's foreground style.
pub(crate) fn app_icon_contours(
    app: &Application,
    context: &BuildContext,
) -> Result<Vec<(String, Vec<bern_target_api::app_icon::Contour>)>, Vec<Diagnostic>> {
    bern_target_api::app_icon::used(app)
        .into_iter()
        .map(|name| {
            let path = bern_target_api::svg::resource_path(context, &name);
            bern_target_api::app_icon::outline_contours(&path)
                .map(|contours| (name.clone(), contours))
                .map_err(|message| vec![Diagnostic::error(format!("icon `{name}`: {message}"))])
        })
        .collect()
}

pub(crate) fn runtime_with_svg(app: &Application, source: &str) -> String {
    let mut source = runtime_source(source, &app.engine_kinds());
    if bern_target_api::svg::svg_used(app) {
        source.push('\n');
        source.push_str(include_str!("../templates/BernSvg.swift"));
    }
    if bern_target_api::svg::webpage_used(app) {
        source.push('\n');
        source.push_str(include_str!("../templates/BernWebPage.swift"));
    }
    source
}
pub(crate) const MEDIA: &str = include_str!("../templates/BernMedia.swift");
pub(crate) const STYLE: &str = include_str!("../templates/BernStyle.swift");
pub(crate) const APPKIT: &str = include_str!("../templates/BernAppKit.swift");

/// Static Swift template sources compiled into the app before the split
/// generated sources under `Sources/Generated/`.
const TEMPLATE_SOURCES: &[&str] = &[
    "BernRuntime.swift",
    "BernMedia.swift",
    "BernStyle.swift",
    "BernAppKit.swift",
];
pub(crate) const HEADER: &str = include_str!("../templates/bern.h");

pub struct SwiftUiMacos;

pub(crate) fn component_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| COMPONENTS.iter().map(|spec| spec.name).collect())
}

/// Bundle and executable name, e.g. `Showcase` for app id `showcase`.
pub fn product_name(app: &Application) -> String {
    names::pascal(&app.app.id)
}

/// All Swift files belonging to `NativeView` elements (each entry plus its
/// `.swift` companions), returning `(generated_filename, ir_path, source)`
/// deduplicated by normalized IR path in deterministic order.
pub(crate) fn native_swift_sources(app: &Application) -> Vec<(String, &str, &str)> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (idx, file) in app
        .native_files
        .iter()
        .filter(|f| f.backend == "swiftui")
        .enumerate()
    {
        if seen.insert(file.path.as_str()) {
            out.push((
                format!("BernNative_{idx}.swift"),
                file.path.as_str(),
                file.source.as_str(),
            ));
        }
        for (cidx, comp) in file
            .companions
            .iter()
            .filter(|c| c.rel_path.to_ascii_lowercase().ends_with(".swift"))
            .enumerate()
        {
            if seen.insert(comp.path.as_str()) {
                out.push((
                    format!("BernNative_{idx}_{cidx}.swift"),
                    comp.path.as_str(),
                    comp.source.as_str(),
                ));
            }
        }
    }
    out
}

/// Co-located `.swift` files for `NativeView` elements (including companions).
/// Real files under `context.project_dir` are compiled directly in place so
/// diagnostics and debug info point straight back to the source tree; in-memory
/// builds without a disk checkout fall back to generated files under `Sources/`.
pub(crate) fn native_swift_generated(
    app: &Application,
    context: &BuildContext,
) -> Vec<GeneratedFile> {
    let mut files = Vec::new();
    for (name, path, source) in native_swift_sources(app) {
        if !context.project_dir.join(path).exists() {
            files.push(GeneratedFile::text(
                format!("Sources/{name}"),
                source.to_string(),
            ));
        }
    }
    files
}

pub(crate) fn native_swift_paths(app: &Application, context: &BuildContext) -> Vec<PathBuf> {
    let mut seen = std::collections::BTreeSet::new();
    let mut paths = Vec::new();
    for (name, path, _) in native_swift_sources(app) {
        let real = context.project_dir.join(path);
        let resolved = if real.exists() {
            real
        } else {
            context.output_dir.join(format!("Sources/{name}"))
        };
        if seen.insert(resolved.clone()) {
            paths.push(resolved);
        }
    }
    paths
}

/// The agent skill in the macOS bundle, `Contents/Resources/skills/<cli>`,
/// with the CLI in `Contents/Helpers`; an installed copy keeps it
/// in Applications.
fn bundled_skill(product: &str, cli: &str) -> skill::Place {
    skill::Place {
        cli: format!("../../../Helpers/{cli}"),
        installed: Some(format!(
            "/Applications/{product}.app/Contents/Helpers/{cli}"
        )),
        connect: None,
    }
}

/// Cargo arguments that build the engine's static library like `build`
/// (`cargo build --lib …`) and have rustc write the native libraries and
/// frameworks it needs to `file` (its `native-static-libs`). swiftc reads
/// the file as a response file: a dependency of the engine, such as a
/// media kernel, may link system frameworks the frontend does not name.
pub(crate) fn listing_native_libs(build: &[String], file: &std::path::Path) -> Vec<String> {
    let mut args: Vec<String> = build
        .iter()
        .filter(|arg| arg.as_str() != "--lib" && arg.as_str() != "--bins")
        .cloned()
        .collect();
    if let Some(first) = args.first_mut() {
        *first = "rustc".into();
    }
    args.insert(1, "--lib".into());
    args.extend([
        "--".into(),
        "--print".into(),
        format!("native-static-libs={}", file.display()),
    ]);
    args
}

/// The response file of [`listing_native_libs`] next to the library.
pub(crate) fn native_libs_file(rust_output: &std::path::Path) -> PathBuf {
    rust_output.join("libbern_app.native-libs")
}

pub(crate) fn architecture() -> (&'static str, &'static str) {
    match std::env::consts::ARCH {
        "x86_64" => ("x86_64", "x86_64-apple-darwin"),
        _ => ("arm64", "aarch64-apple-darwin"),
    }
}

impl Target for SwiftUiMacos {
    fn build_hosts(&self) -> &'static [&'static str] {
        &["macos"]
    }

    fn descriptor(&self) -> TargetDescriptor {
        TargetDescriptor {
            styles: style::SUPPORT,
            motion: MOTION,
            window_chrome: true,
            text_marks: true,
            dynamic_items: true,
            features: FEATURES,
            id: "swiftui-macos",
            ui: "swiftui",
            platforms: &["macos"],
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
                backend: "avfoundation",
                backend_version: "1",
                presenter: "avplayerview",
                presenter_version: "1",
                background_playback: true,
                multi_view: true,
            }),
        }
    }

    fn check(&self, app: &Application, config: &TargetConfig) -> Vec<Diagnostic> {
        let app = &bern_target_api::svg::prepare(app, config);
        let mut diagnostics = check_swiftui(self, app, config, Platform::Macos);
        for window in &app.windows.windows {
            if window.id == app.windows.primary && window.initial != WindowInitial::Open {
                diagnostics.push(Diagnostic::error(format!(
                    "window `{}`: macOS 14 always shows the primary window at launch; declare `initial: open`",
                    window.id
                )));
            }
            if window.role == WindowRole::Settings && window.initial == WindowInitial::Open {
                diagnostics.push(Diagnostic::error(format!(
                    "window `{}`: a settings window cannot open at launch on macOS",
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
        let app_icons = app_icon_contours(app, context)?;
        let mut files = vec![
            GeneratedFile::text(
                "Sources/BernRuntime.swift",
                crate::runtime_with_svg(app, RUNTIME),
            ),
            GeneratedFile::text("Sources/BernMedia.swift", MEDIA),
            GeneratedFile::text("Sources/BernStyle.swift", STYLE),
            GeneratedFile::text("Sources/BernAppKit.swift", APPKIT),
            GeneratedFile::text("Sources/bern.h", HEADER),
            GeneratedFile::text("glue/Cargo.toml", glue::cargo_toml(context, app)),
            GeneratedFile::text(
                "glue/src/lib.rs",
                glue::lib_rs(context, app, Platform::Macos),
            ),
            GeneratedFile::text("tools/Cargo.toml", glue::tools_cargo_toml(context, app)),
            GeneratedFile::text("tools/src/cli.rs", glue::cli_rs(context, app)),
            GeneratedFile::text(
                bundle.join("Contents/Info.plist"),
                resources::info_plist(
                    app,
                    &product,
                    MINIMUM_MACOS,
                    icon_document(app, "macos", &context.project_dir).is_some(),
                    context.progressive_tooltips,
                ),
            ),
        ];
        for (rel, content) in Generator::new(app, Platform::Macos)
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
        for (path, table) in resources::localization_files(app)
            .into_iter()
            .chain(resources::services_menu_files(app))
        {
            files.push(GeneratedFile::text(
                bundle.join("Contents/Resources").join(path),
                table,
            ));
        }
        // The application icon: a declared Icon Composer document for
        // `actool` to compile, a declared `.icns` as it is, a declared PNG,
        // or the Bern logo on a full square that macOS cuts to its rounded
        // shape.
        let failed = |message: String| vec![Diagnostic::error(message)];
        if let Some(document) = icon_document(app, "macos", &context.project_dir) {
            files.extend(icon_document_files(&document, Path::new(ICON_DOCUMENT))?);
        } else {
            let contents = match icon::source(app, "macos", &context.project_dir) {
                icon::Source::Native(path) => std::fs::read(&path).map_err(|error| {
                    failed(format!("cannot read the icon {}: {error}", path.display()))
                })?,
                _ => icon::icns(
                    &icon::images(app, "macos", &context.project_dir, icon::Shape::Masked)
                        .map_err(failed)?,
                ),
            };
            files.push(GeneratedFile {
                path: bundle.join("Contents/Resources").join(ICON_FILE),
                contents,
            });
        }
        // `StatusItem(image:)`: the SVG's shape at the menu bar's 18 points,
        // which the menu bar draws in its own colour.
        if let Some(name) = icon::status_image(app) {
            let path = bern_target_api::svg::resource_path(context, name);
            for (side, file) in [(18, STATUS_IMAGE), (36, STATUS_IMAGE_2X)] {
                files.push(GeneratedFile {
                    path: bundle.join("Contents/Resources").join(file),
                    contents: icon::status_picture(&path, side, icon::ON_LIGHT)
                        .map_err(|message| failed(format!("StatusItem image: {message}")))?,
                });
            }
        }
        // The icons `WindowSet(icon:)` switches to, under their asset names:
        // an Icon Composer document beside the primary one for `actool`, an
        // `.icns` or a PNG in `Contents/Resources`.
        for (name, source) in alternate_icons(app, "macos", &context.project_dir)? {
            match source {
                icon::Source::Native(path) if icon::is_icon_document(&path) => {
                    files.extend(icon_document_files(
                        &path,
                        Path::new(&format!("{}.icon", alternate_icon(&name))),
                    )?);
                }
                icon::Source::Native(path) | icon::Source::Png(path) => {
                    let contents = std::fs::read(&path).map_err(|error| {
                        failed(format!("cannot read the icon {}: {error}", path.display()))
                    })?;
                    let extension = if icon::is_png_name(&path.display().to_string()) {
                        "png"
                    } else {
                        "icns"
                    };
                    files.push(GeneratedFile {
                        path: bundle
                            .join("Contents/Resources")
                            .join(format!("{}.{extension}", alternate_icon(&name))),
                        contents,
                    });
                }
                icon::Source::Logo => {}
            }
        }
        let (architecture, _) = architecture();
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
            "platform": "macos",
            "ir_version": app.ir_version,
            "generator": "bern-backend-swiftui",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "minimum_macos": MINIMUM_MACOS,
            "architecture": architecture,
            "profile": if context.release { "release" } else { "debug" },
            "engine_deployment": "in-process",
            "ui_bridge": "c-abi",
            "channels": context.target.channels,
            "color_source": "native",
            "protocol": app.protocol.namespace,
            "protocol_fingerprint": format!("{:016x}", app.protocol.fingerprint()),
            "languages": app.languages.supported,
            "media": media,
            "resources": app.resources.iter().map(|resource| &resource.name).collect::<Vec<_>>(),
            "app_bundle": bundle,
        });
        files.push(GeneratedFile::text(
            "build.json",
            serde_json::to_string_pretty(&manifest).expect("manifest"),
        ));
        files.extend(native_swift_generated(app, context));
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
        let output = &context.output_dir;
        let bundle = output.join(format!("{product}.app"));
        let (architecture, rust_target) = architecture();
        let profile = if context.release { "release" } else { "debug" };
        let glue_target = context.workspace_dir.join("target/bern-glue");
        let rust_output = glue_target.join(rust_target).join(profile);
        let tools_target = context.workspace_dir.join("target/bern-tools");
        let tools_output = tools_target.join(rust_target).join(profile);
        let cli = app.app.id.replace('_', "-");
        let env = vec![(
            "MACOSX_DEPLOYMENT_TARGET".to_string(),
            MINIMUM_MACOS.to_string(),
        )];

        let mut cargo = vec![
            "build".to_string(),
            "--manifest-path".into(),
            output.join("glue/Cargo.toml").display().to_string(),
            "--target".into(),
            rust_target.into(),
            "--target-dir".into(),
            glue_target.display().to_string(),
        ];
        let mut tools_cargo = vec![
            "build".to_string(),
            "--manifest-path".into(),
            output.join("tools/Cargo.toml").display().to_string(),
            "--target".into(),
            rust_target.into(),
            "--target-dir".into(),
            tools_target.display().to_string(),
        ];
        if context.release {
            cargo.push("--release".into());
            tools_cargo.push("--release".into());
        }
        let sources = output.join("Sources");
        let swiftc_base = vec![
            "swiftc".to_string(),
            "-swift-version".into(),
            "6".into(),
            "-parse-as-library".into(),
            "-module-name".into(),
            product.clone(),
            "-target".into(),
            format!("{architecture}-apple-macos{MINIMUM_MACOS}"),
            "-import-objc-header".into(),
            sources.join("bern.h").display().to_string(),
            "-L".into(),
            rust_output.display().to_string(),
            "-lbern_app".into(),
            format!("@{}", native_libs_file(&rust_output).display()),
            // rustc's list repeats libraries swiftc links anyway.
            "-Xlinker".into(),
            "-no_warn_duplicate_libraries".into(),
            "-framework".into(),
            "SwiftUI".into(),
            "-framework".into(),
            "AppKit".into(),
            "-framework".into(),
            "AVFoundation".into(),
            "-framework".into(),
            "AVKit".into(),
            "-module-cache-path".into(),
            context
                .workspace_dir
                .join("target/bern-swift-module-cache")
                .display()
                .to_string(),
        ];
        let mut swift_files: Vec<PathBuf> = TEMPLATE_SOURCES
            .iter()
            .map(|file| sources.join(file))
            .collect();
        swift_files.extend(swift_build::generated_swift_paths(
            app,
            Platform::Macos,
            &sources,
        ));
        swift_files.extend(native_swift_paths(app, context));
        let executable = bundle.join("Contents/MacOS").join(&product);
        // swiftc writes the dSYM next to the executable, inside the bundle;
        // it ships beside the bundle instead, where lldb and crash report
        // symbolication find it.
        let linked_symbols = bundle
            .join("Contents/MacOS")
            .join(format!("{product}.dSYM"));
        let symbols = output.join(format!("{product}.app.dSYM"));

        let alternates = alternate_icons(app, "macos", &context.project_dir)?;
        let native_libs = listing_native_libs(&cargo, &native_libs_file(&rust_output));
        let mut steps = vec![
            swift_build::prune_generated_step(app, Platform::Macos, &sources),
            BuildStep::Run {
                description: "Build the Rust engine and bridge".into(),
                program: "cargo".into(),
                args: cargo,
                cwd: output.join("glue"),
                env: env.clone(),
            },
            BuildStep::Run {
                description: "List the native libraries the engine links".into(),
                program: "cargo".into(),
                args: native_libs,
                cwd: output.join("glue"),
                env: env.clone(),
            },
            BuildStep::Run {
                description: "Build the command line".into(),
                program: "cargo".into(),
                args: tools_cargo,
                cwd: output.join("tools"),
                env: env.clone(),
            },
            BuildStep::CreateDir {
                path: bundle.join("Contents/MacOS"),
            },
            // Declared resources ship in Contents/Resources next to the
            // generated localizations, before the bundle is signed.
            BuildStep::Mirror {
                dir: bundle.join("Contents/Resources"),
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
                    .chain(resources::services_menu_files(app))
                    .map(|(path, _)| path)
                    .chain([PathBuf::from(ICON_FILE)])
                    .chain(
                        icon::status_image(app)
                            .map(|_| [STATUS_IMAGE, STATUS_IMAGE_2X].map(PathBuf::from))
                            .into_iter()
                            .flatten(),
                    )
                    .chain(alternates.iter().flat_map(|(name, _)| {
                        ["png", "icns"].map(|extension| {
                            PathBuf::from(format!("{}.{extension}", alternate_icon(name)))
                        })
                    }))
                    .collect(),
            },
            // Symbols of an earlier build must not stay in or beside the
            // bundle.
            BuildStep::RemoveIfExists {
                path: linked_symbols.clone(),
            },
            BuildStep::RemoveIfExists {
                path: symbols.clone(),
            },
        ];
        let swift_build_dir = output.join("swift-build").join(format!("macos-{profile}"));
        steps.extend(swift_build::compile_steps(swift_build::SwiftCompileSpec {
            description: "Compile the SwiftUI frontend",
            program: "xcrun",
            base_args: swiftc_base,
            extra_linker_args: Vec::new(),
            swift_files,
            output_path: &executable,
            module_name: &product,
            emit_library: false,
            release: context.release,
            build_dir: &swift_build_dir,
            cwd: output,
            env,
        }));
        steps.push(BuildStep::Run {
            description: "Move the debug symbols out of the bundle".into(),
            program: "mv".into(),
            args: vec![
                linked_symbols.display().to_string(),
                symbols.display().to_string(),
            ],
            cwd: output.clone(),
            env: vec![],
        });
        // Icon Composer documents, the primary icon's and the alternates':
        // Liquid Glass layers in Assets.car for macOS 26, and an .icns drawn
        // from the primary for earlier systems.
        let primary_document = icon_document(app, "macos", &context.project_dir).is_some();
        let documents: Vec<String> = alternates
            .iter()
            .filter(|(_, source)| matches!(source, icon::Source::Native(path) if icon::is_icon_document(path)))
            .map(|(name, _)| alternate_icon(name))
            .collect();
        if primary_document || !documents.is_empty() {
            let mut inputs = Vec::new();
            let mut names = Vec::new();
            if primary_document {
                inputs.push(output.join(ICON_DOCUMENT).display().to_string());
                names.extend(["--app-icon".to_string(), "AppIcon".into()]);
            }
            for document in &documents {
                inputs.push(
                    output
                        .join(format!("{document}.icon"))
                        .display()
                        .to_string(),
                );
                names.extend(["--alternate-app-icon".to_string(), document.clone()]);
            }
            steps.push(BuildStep::Run {
                description: "Compile the icon".into(),
                program: "xcrun".into(),
                args: [
                    vec!["actool".into()],
                    inputs,
                    vec![
                        "--compile".into(),
                        bundle.join("Contents/Resources").display().to_string(),
                        "--platform".into(),
                        "macosx".into(),
                        "--minimum-deployment-target".into(),
                        MINIMUM_MACOS.into(),
                    ],
                    names,
                    vec![
                        "--output-partial-info-plist".into(),
                        output.join("AssetCatalog.plist").display().to_string(),
                        "--optimization".into(),
                        "space".into(),
                        "--output-format".into(),
                        "human-readable-text".into(),
                        "--errors".into(),
                        "--warnings".into(),
                    ],
                ]
                .concat(),
                cwd: output.clone(),
                env: vec![],
            });
        }
        if context.release {
            steps.push(BuildStep::Run {
                description: "Strip the symbols the dSYM keeps from the executable".into(),
                program: "xcrun".into(),
                args: vec![
                    "strip".into(),
                    "-S".into(),
                    "-x".into(),
                    executable.display().to_string(),
                ],
                cwd: output.clone(),
                env: vec![],
            });
        }
        // The command line lives in the bundle, in
        // `Contents/Helpers`, and the agent skill listing its commands in
        // `Contents/Resources/skills`, so a copy of the app moved or
        // installed anywhere carries them. The CLI is signed before
        // the app, whose signature seals both files.
        let helpers = bundle.join("Contents/Helpers");
        let listens = skill::listens(&context.target.channels);
        steps.push(BuildStep::program_dir(helpers.clone(), [&cli]));
        steps.push(BuildStep::Copy {
            from: tools_output.join(&cli),
            to: helpers.join(&cli),
        });
        let local_identity = bern_target_api::Signing::local_macos_identity();
        steps.push(BuildStep::Run {
            description: "Sign the command line for local use".into(),
            program: "codesign".into(),
            args: vec![
                "--force".into(),
                "--sign".into(),
                local_identity.clone(),
                helpers.join(&cli).display().to_string(),
            ],
            cwd: output.clone(),
            env: vec![],
        });
        if listens {
            steps.push(BuildStep::Write {
                path: bundle.join("Contents/Resources").join(skill::path(app)),
                contents: skill::markdown(app, &bundled_skill(&product, &cli)).into_bytes(),
            });
        }
        steps.extend([
            BuildStep::Run {
                description: "Sign the app for local use".into(),
                program: "codesign".into(),
                args: vec![
                    "--force".into(),
                    "--sign".into(),
                    local_identity,
                    bundle.display().to_string(),
                ],
                cwd: output.clone(),
                env: vec![],
            },
            // Each build replaces the bundle at the same place, where Finder
            // and the Dock keep showing the icon they first saw; registering
            // it again makes them read the new one.
            BuildStep::Run {
                description: "Refresh the app's icon in Finder and the Dock".into(),
                program: "touch".into(),
                args: vec![bundle.display().to_string()],
                cwd: output.clone(),
                env: vec![],
            },
            BuildStep::Run {
                description: "Register the app again with Launch Services".into(),
                program: LSREGISTER.into(),
                args: vec!["-f".into(), bundle.display().to_string()],
                cwd: output.clone(),
                env: vec![],
            },
            BuildStep::program_dir(output.join("bin"), [&cli]),
        ]);
        // `bin/` beside the bundle, as every target lays it out, links to
        // the CLI inside it.
        steps.push(BuildStep::Run {
            description: "Link the command line in bin/".into(),
            program: "ln".into(),
            args: vec![
                "-sf".into(),
                format!("../{product}.app/Contents/Helpers/{cli}"),
                output.join("bin").join(&cli).display().to_string(),
            ],
            cwd: output.clone(),
            env: vec![],
        });
        // The agent skill beside `bin/` too, where the app listens.
        let place = listens.then(|| skill::Place::beside_bin(app, false));
        steps.extend(skill::steps(app, output, place.as_ref()));
        let mut products = vec![bundle.clone(), output.join("bin").join(&cli), symbols];
        if listens {
            products.push(output.join(skill::path(app)));
        }
        Ok(BuildPlan {
            steps,
            notes: Vec::new(),
            run: Some(Run::Program(bundle.join("Contents/MacOS").join(&product))),
            products,
        })
    }

    /// A disk image with the app and a link to Applications. The app built
    /// already carries the command line in
    /// `Contents/Helpers` and the agent skill in `Contents/Resources/skills`;
    /// the CLI and the app are signed again with the identity from [`Signing`]
    /// (hardened runtime and a secure timestamp, as notarization requires)
    /// and notarized when a notary profile is given; otherwise signed for
    /// this Mac only.
    fn package(
        &self,
        app: &Application,
        context: &BuildContext,
        signing: &Signing,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let output = &context.output_dir;
        let cli = app.app.id.replace('_', "-");
        let stage = output.join("package");
        let volume = stage.join("volume");
        let staged = volume.join(format!("{product}.app"));
        let helpers = staged.join("Contents/Helpers");
        let dist = dist_dir(context);
        let image = dist.join(format!(
            "{product}-{}-macos-{}.dmg",
            app.app.version,
            package_architecture()
        ));
        let name = app
            .app
            .name
            .get(&app.languages.default)
            .map(str::to_string)
            .unwrap_or_else(|| product.clone());
        if signing.macos_notary_profile.is_some() && signing.macos_identity.is_none() {
            return Err(vec![Diagnostic::error(
                "BERN_MACOS_NOTARY_PROFILE needs BERN_MACOS_SIGNING_IDENTITY: notarization takes a Developer ID signature",
            )]);
        }
        let run = |description: &str, program: &str, args: Vec<String>| BuildStep::Run {
            description: description.into(),
            program: program.into(),
            args,
            cwd: output.clone(),
            env: vec![],
        };
        let path = |path: &std::path::Path| path.display().to_string();
        // Hardened runtime and a timestamp with a real identity; an ad hoc
        // signature otherwise.
        let sign = |target: &std::path::Path| -> Vec<String> {
            match &signing.macos_identity {
                Some(identity) => vec![
                    "--force".into(),
                    "--options".into(),
                    "runtime".into(),
                    "--timestamp".into(),
                    "--sign".into(),
                    identity.clone(),
                    path(target),
                ],
                None => vec!["--force".into(), "--sign".into(), "-".into(), path(target)],
            }
        };
        let mut steps = vec![
            BuildStep::RemoveIfExists {
                path: stage.clone(),
            },
            BuildStep::CreateDir {
                path: volume.clone(),
            },
            BuildStep::CreateDir { path: dist.clone() },
            BuildStep::RemoveIfExists {
                path: image.clone(),
            },
            run(
                "Copy the app",
                "ditto",
                vec![path(&output.join(format!("{product}.app"))), path(&staged)],
            ),
        ];
        steps.push(run(
            "Sign the command line",
            "codesign",
            sign(&helpers.join(&cli)),
        ));
        steps.push(run("Sign the app", "codesign", sign(&staged)));
        steps.push(run(
            "Link Applications",
            "ln",
            vec![
                "-s".into(),
                "/Applications".into(),
                path(&volume.join("Applications")),
            ],
        ));
        // The window the image opens to. `.DS_Store` goes in once the volume
        // exists: `diskutil image create` leaves such files out.
        let writable = stage.join("writable.dmg");
        let mount = stage.join("mount");
        let layout = stage.join("layout");
        steps.push(BuildStep::Write {
            path: volume.join(dmg::BACKGROUND_PATH),
            contents: dmg::BACKGROUND.to_vec(),
        });
        steps.push(BuildStep::Copy {
            from: staged.join("Contents/Resources").join(ICON_FILE),
            to: volume.join(dmg::VOLUME_ICON),
        });
        steps.push(BuildStep::Write {
            path: layout.clone(),
            contents: dmg::ds_store(&name, &format!("{product}.app")),
        });
        steps.push(BuildStep::CreateDir {
            path: mount.clone(),
        });
        // `diskutil image` where macOS has it; `hdiutil`, which newer systems
        // call deprecated, before that.
        let diskutil = std::process::Command::new("diskutil")
            .args(["image", "create", "from", "--help"])
            .output()
            .is_ok_and(|output| output.status.success());
        let strings = |args: &[&str]| args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        // LZMA: about a quarter smaller than zlib, and macOS 10.15 opens it.
        const DISK_IMAGE_FORMAT: &str = "ULMO";
        steps.extend(if diskutil {
            vec![
                run(
                    "Make the volume",
                    "diskutil",
                    strings(&[
                        "image",
                        "create",
                        "from",
                        "--format",
                        "RAW",
                        "--volumeName",
                        &name,
                        &path(&volume),
                        &path(&writable),
                    ]),
                ),
                run(
                    "Mount the volume",
                    "diskutil",
                    strings(&[
                        "image",
                        "attach",
                        "--nobrowse",
                        "--mountPoint",
                        &path(&mount),
                        &path(&writable),
                    ]),
                ),
            ]
        } else {
            vec![
                run(
                    "Make the volume",
                    "hdiutil",
                    strings(&[
                        "create",
                        "-volname",
                        &name,
                        "-srcfolder",
                        &path(&volume),
                        "-ov",
                        "-format",
                        "UDRW",
                        &path(&writable),
                    ]),
                ),
                run(
                    "Mount the volume",
                    "hdiutil",
                    strings(&[
                        "attach",
                        "-nobrowse",
                        "-noautoopen",
                        "-mountpoint",
                        &path(&mount),
                        &path(&writable),
                    ]),
                ),
            ]
        });
        steps.push(BuildStep::Copy {
            from: layout,
            to: mount.join(".DS_Store"),
        });
        steps.push(run(
            "Give the volume its icon",
            "xattr",
            strings(&[
                "-wx",
                "com.apple.FinderInfo",
                dmg::CUSTOM_ICON,
                &path(&mount),
            ]),
        ));
        steps.extend(if diskutil {
            vec![
                run(
                    "Unmount the volume",
                    "diskutil",
                    strings(&["eject", &path(&mount)]),
                ),
                run(
                    "Make the disk image",
                    "diskutil",
                    strings(&[
                        "image",
                        "create",
                        "from",
                        "--format",
                        DISK_IMAGE_FORMAT,
                        &path(&writable),
                        &path(&image),
                    ]),
                ),
            ]
        } else {
            vec![
                run(
                    "Unmount the volume",
                    "hdiutil",
                    strings(&["detach", &path(&mount)]),
                ),
                run(
                    "Make the disk image",
                    "hdiutil",
                    strings(&[
                        "convert",
                        &path(&writable),
                        "-format",
                        DISK_IMAGE_FORMAT,
                        "-o",
                        &path(&image),
                    ]),
                ),
            ]
        });
        let mut notes = Vec::new();
        match (&signing.macos_identity, &signing.macos_notary_profile) {
            (Some(identity), profile) => {
                steps.push(run(
                    "Sign the disk image",
                    "codesign",
                    vec![
                        "--force".into(),
                        "--timestamp".into(),
                        "--sign".into(),
                        identity.clone(),
                        path(&image),
                    ],
                ));
                if let Some(profile) = profile {
                    steps.push(run(
                        "Notarize the disk image",
                        "xcrun",
                        vec![
                            "notarytool".into(),
                            "submit".into(),
                            path(&image),
                            "--keychain-profile".into(),
                            profile.clone(),
                            "--wait".into(),
                        ],
                    ));
                    steps.push(run(
                        "Staple the notarization",
                        "xcrun",
                        vec!["stapler".into(), "staple".into(), path(&image)],
                    ));
                } else {
                    notes.push(
                        "the disk image is signed but not notarized; Gatekeeper on other Macs warns about it (set BERN_MACOS_NOTARY_PROFILE)"
                            .into(),
                    );
                }
            }
            (None, _) => notes.push(
                "the app is signed for this Mac only; Gatekeeper on other Macs refuses it (set BERN_MACOS_SIGNING_IDENTITY to a Developer ID Application identity)"
                    .into(),
            ),
        }
        Ok(BuildPlan {
            steps,
            products: vec![image],
            run: None,
            notes,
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
        xcode::eject_apple(app, context, options, Platform::Macos)
    }
}

/// What both SwiftUI targets check: the common rules, the bundle layout of
/// the resources, the runtime's own translations, channels, and where
/// `Search` and `Picker` can go.
pub(crate) fn check_swiftui(
    target: &dyn Target,
    app: &Application,
    config: &TargetConfig,
    platform: Platform,
) -> Vec<Diagnostic> {
    let system = platform.system();
    let mut diagnostics = check_common(target, app);
    diagnostics.extend(resources::check_declared(app, platform));
    let framework = resources::framework_languages();
    for language in &app.languages.supported {
        if !framework.contains(&language.as_str()) {
            diagnostics.push(Diagnostic::error(format!(
                "the SwiftUI runtime has no `{language}` translation of its own texts; supported: {}",
                framework.join(", ")
            )));
        }
    }
    for channel in &config.channels {
        if !target.descriptor().channels.contains(&channel.as_str()) {
            diagnostics.push(Diagnostic::error(format!(
                "target `{}`: channel `{channel}` is not available on {system}",
                config.name
            )));
        }
    }
    let mut visit = |node: &Node, parent: Option<&str>| {
        if let Node::Element(element) = node {
            if element.kind == "Search"
                && element.keyword("style") == Some("palette")
                && parent != Some("Toolbar")
            {
                diagnostics.push(
                    Diagnostic::error("a search palette goes in a Toolbar")
                        .at(element.source.clone()),
                );
            }
            if element.kind == "Picker"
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
        }
    };
    app.walk(&mut visit);
    diagnostics
}
