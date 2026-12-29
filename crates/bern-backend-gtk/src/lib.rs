//! The `gtk + linux` target.
//!
//! Generates a Rust application from the shared IR: GTK 4 with libadwaita,
//! following the GNOME platform's containers, rows and styles, with colors
//! from the system style manager. The engine runs in the application
//! process; the runtime (`bern-gtk`) reaches it through the same
//! in-process interface the other native targets use. GTK is a
//! requirement of this target's build only.

mod glue;
pub mod icons;
mod rust;
mod style;

use bern_ir::spec::COMPONENTS;
use bern_ir::{Application, IR_VERSION, Node};
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, Target, TargetConfig, TargetDescriptor, WindowCapabilities, archive, check_common,
    dist_dir, feature, files_below, icon, package_architecture, skill,
};
use std::path::{Path, PathBuf};

pub use rust::Generator;

/// GTK and libadwaita versions the runtime is built against; the
/// application needs at least these on the system.
pub const MINIMUM_GTK: &str = "4.14";
pub const MINIMUM_LIBADWAITA: &str = "1.5";

/// The sizes `StatusItem(image:)` is drawn at, as status areas draw the
/// application icon.
pub(crate) const STATUS_SIDES: [u32; 6] = [16, 22, 24, 32, 48, 64];

pub struct GtkLinux;

fn component_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| COMPONENTS.iter().map(|spec| spec.name).collect())
}

/// The further parts of the IR this target builds.
const FEATURES: &[&str] = &[
    bern_target_api::feature::SCROLL_ANCHOR,
    bern_target_api::feature::SCROLL_BROWSING,
    bern_target_api::feature::BOUND_BLUR,
    bern_target_api::feature::TEXT_BOLD,
    feature::BUTTON_CONTENT,
    feature::TAB_ACCESSORY,
    feature::REVEAL,
    feature::POINTER_EVENTS,
    feature::HOVER,
    feature::WHEEL,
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
    feature::RUNTIME_THEME,
    feature::RUNTIME_PALETTE,
    feature::RUNTIME_IMAGES,
    feature::PICTURE_FILLS,
    feature::COVER_IMAGES,
    feature::FILE_PICK,
    feature::TABLE,
    feature::CONTROLLED_TEXT,
    feature::WATCH,
    feature::LOGIN_SWITCH,
    feature::PASTE,
    feature::SCROLL_SNAP,
    feature::RAILS,
    feature::POPOVER_BUTTON,
    feature::SIZE_CLASSES,
    feature::TEXT_FORMATS,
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
    feature::FILL_BUTTONS,
    feature::GRID_CELLS,
    feature::PAGE_SEARCH,
    feature::FORM_LAYOUT,
    feature::MODAL_COVER,
    feature::WINDOW_SHORT,
    // Not applicable, so nothing to warn about: a desktop window has no
    // orientation, and where a Linux phone turns its screen, Wayland lets
    // an application ask for no orientation.
    feature::WINDOW_LANDSCAPE,
    feature::WINDOW_KEEP_SCREEN_ON,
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
    feature::APP_ICONS,
    feature::POPUP_PLACEMENT,
    feature::SWITCH_KNOB,
    feature::BOLD_MENUS,
    feature::TOOLTIP_KEYS,
    feature::VERTICAL_SLIDERS,
    feature::HOLD_SHORTCUTS,
    feature::NATIVE_LISTS,
];

fn app_icon_svgs(
    app: &Application,
    context: &BuildContext,
) -> Result<Vec<(String, String)>, Vec<Diagnostic>> {
    let mut out = Vec::new();
    for name in bern_target_api::app_icon::used(app) {
        let path = context.project_dir.join(&name);
        let data = bern_target_api::app_icon::outline(&path)
            .map_err(|message| vec![Diagnostic::error(format!("icon `{name}`: {message}"))])?;
        out.push((name, bern_target_api::app_icon::svg_document(&data)));
    }
    Ok(out)
}

/// `reflow` GTK cannot show, in components and in the content written
/// directly in a window: the children of a column, row or stack and the
/// cells of a grid with `cell_ratio` slide; a flow box grid lays out its
/// own cells, so it warns there and the cells move at once.
fn reflow_warnings(app: &Application) -> Vec<Diagnostic> {
    fn slides(kind: Option<&str>) -> bool {
        matches!(kind, Some("Column" | "Row" | "Stack" | "CellGrid"))
    }
    fn visit(nodes: &[Node], container: Option<&str>, out: &mut Vec<Diagnostic>) {
        for node in nodes {
            match node {
                Node::Element(element) => {
                    let kind = match element.kind.as_str() {
                        "Grid" if element.number("cell_ratio").is_some() => "CellGrid",
                        other => other,
                    };
                    let moves = if kind == "ForEach" {
                        slides(container)
                    } else {
                        slides(Some(kind))
                    };
                    if element.keyword("reflow").is_some() && !moves {
                        out.push(
                            Diagnostic::warning(format!(
                                "target `gtk-linux` slides only the children of a `Column`, `Row` or `Stack` and the cells of a `Grid` with `cell_ratio` with `reflow`; the items of this `{}` move at once",
                                element.kind
                            ))
                            .at(element.source.clone()),
                        );
                    }
                    // Conditions and repetition keep the container.
                    let inner = if element.kind == "ForEach" {
                        container
                    } else {
                        Some(kind)
                    };
                    visit(&element.children, inner, out);
                }
                Node::If(node) => {
                    for (_, body) in &node.branches {
                        visit(body, container, out);
                    }
                    visit(&node.otherwise, container, out);
                }
                Node::IfLet(node) => {
                    visit(&node.then, container, out);
                    visit(&node.otherwise, container, out);
                }
                Node::Match(node) => {
                    for arm in &node.arms {
                        visit(&arm.body, container, out);
                    }
                }
                Node::Component(_) => {}
            }
        }
    }
    let mut out = Vec::new();
    for component in &app.components {
        visit(std::slice::from_ref(&component.body), None, &mut out);
    }
    for window in &app.windows.windows {
        visit(std::slice::from_ref(&window.content), None, &mut out);
    }
    out
}

/// Directory and executable name of the product, e.g. `Showcase` and
/// `showcase` for app id `showcase`.
pub fn product_name(app: &Application) -> String {
    bern_target_api::names::pascal(&app.app.id)
}

/// Where the agent skill finds the CLI: in `bin/` beside it, in the
/// build, the `.tar.gz` and the folder the `.deb` installs.
fn skill_place(app: &Application) -> skill::Place {
    skill::Place::beside_bin(app, false).installed(format!(
        "/opt/{}/bin/{}",
        app.app.bundle_id,
        executable(app)
    ))
}

/// The application icon beside the executable, named after the
/// application so the icon theme finds it: `icons/<bundle id>.png`.
pub fn icon_file(app: &Application) -> PathBuf {
    PathBuf::from("icons").join(format!("{}.png", app.app.bundle_id))
}

/// Optional dark-mode application icon beside the executable:
/// `icons/<bundle id>-dark.png`.
pub fn dark_icon_file(app: &Application) -> PathBuf {
    PathBuf::from("icons").join(format!("{}-dark.png", app.app.bundle_id))
}

/// Where a declared icon theme folder goes beside the executable, for the
/// package to install: `icons/hicolor`.
const THEME_DIR: &str = "icons/hicolor";

/// The icons of a declared icon theme folder, each with its place in
/// `hicolor`, named after `id` (`48x48/apps/<id>.png`).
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

/// The icons of a declared icon theme folder, each with its place in
/// `hicolor`, named after the application (`48x48/apps/<bundle id>.png`).
fn theme_files(app: &Application, dir: &Path) -> Result<Vec<(icon::ThemeIcon, PathBuf)>, String> {
    theme_files_named(&app.app.bundle_id, dir)
}

fn executable(app: &Application) -> String {
    app.app.id.replace('_', "-")
}

/// Files writable only by their owner, as installed files are: 644, and
/// 755 for programs and directories.
fn normalize_permissions(dir: &std::path::Path) -> BuildStep {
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

impl Target for GtkLinux {
    fn build_hosts(&self) -> &'static [&'static str] {
        &["linux"]
    }

    fn descriptor(&self) -> TargetDescriptor {
        TargetDescriptor {
            styles: style::SUPPORT,
            motion: &[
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
            ],
            window_chrome: true,
            text_marks: true,
            dynamic_items: true,
            features: FEATURES,
            id: "gtk-linux",
            ui: "gtk",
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
                backend: "gtk-mediafile",
                backend_version: "1",
                presenter: "gtkpicture",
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
                    "the GTK runtime has no `{language}` translation of its own texts; supported: {}",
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
            "the GTK icon set",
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
        diagnostics.extend(reflow_warnings(app));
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
        let app_icons = app_icon_svgs(app, context)?;
        let generator =
            Generator::with_project_dir(app, &context.project_dir).with_app_icons(app_icons);
        let ui_rs = generator.generate(
            app.protocol.fingerprint(),
            &bern_target_api::glue::descriptor_expr(context),
        );
        let native_fallbacks = generator.native_view_fallback_files();
        let mut files = vec![
            GeneratedFile::text("app/Cargo.toml", glue::cargo_toml(context, app)),
            GeneratedFile::text(
                "app/src/main.rs",
                glue::main_rs(context, app, context.prefer_gl_renderer),
            ),
            GeneratedFile::text("app/src/ui.rs", ui_rs),
            GeneratedFile::text(
                "tools/Cargo.toml",
                bern_target_api::glue::tools_cargo_toml(context, app),
            ),
            GeneratedFile::text("tools/src/cli.rs", glue::cli_rs(context, app)),
            GeneratedFile::text(
                PathBuf::from(&product).join(format!("{}.desktop", app.app.bundle_id)),
                glue::desktop_entry(
                    app,
                    &context.output_dir.join(&product).join(&executable),
                    &context.output_dir.join(&product).join(icon_file(app)),
                ),
            ),
        ];
        for (rel, content) in native_fallbacks {
            files.push(GeneratedFile::text(
                PathBuf::from("app/src").join(rel),
                content,
            ));
        }
        // `StatusItem(image:)`: the SVG's shape at the sizes status areas
        // draw, in black on clear; the runtime gives it the bar's colour.
        if let Some(name) = icon::status_image(app) {
            let path = bern_target_api::svg::resource_path(context, name);
            for side in STATUS_SIDES {
                files.push(GeneratedFile {
                    path: format!("app/src/status/{side}.png").into(),
                    contents: icon::status_picture(&path, side, icon::ON_LIGHT).map_err(
                        |message| vec![Diagnostic::error(format!("StatusItem image: {message}"))],
                    )?,
                });
            }
        }
        // The application icon next to the executable, which adds the
        // directory to the icon theme and names it after the application:
        // the declared PNG or the Bern logo, or the largest PNG of a
        // declared icon theme, whose icons all go below it for the package.
        let failed = |message: String| vec![Diagnostic::error(message)];
        let read = |path: &Path| {
            std::fs::read(path)
                .map_err(|error| failed(format!("cannot read {}: {error}", path.display())))
        };
        match icon::source(app, "linux", &context.project_dir) {
            icon::Source::Native(dir) => {
                let icons = theme_files(app, &dir).map_err(|message| {
                    failed(format!("the Linux icon {} {message}", dir.display()))
                })?;
                let largest = icons
                    .iter()
                    .filter(|(one, _)| !one.symbolic)
                    .filter_map(|(one, _)| one.size.map(|size| (size, &one.path)))
                    .max_by_key(|(size, _)| *size)
                    .map(|(_, path)| path)
                    .expect("an icon theme has a PNG");
                files.push(GeneratedFile {
                    path: PathBuf::from(&product).join(icon_file(app)),
                    contents: read(&dir.join(largest))?,
                });
                for (one, place) in &icons {
                    files.push(GeneratedFile {
                        path: PathBuf::from(&product).join(THEME_DIR).join(place),
                        contents: read(&dir.join(&one.path))?,
                    });
                }
            }
            _ => {
                let images = icon::images(app, "linux", &context.project_dir, icon::Shape::AsDrawn)
                    .map_err(failed)?;
                files.push(GeneratedFile {
                    path: PathBuf::from(&product).join(icon_file(app)),
                    contents: icon::largest(&images).png.to_vec(),
                });
            }
        }
        // Optional dark-mode application icon (`<bundle id>-dark`), beside
        // the default icon for desktops that show the window icon in dark chrome.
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
                        path: PathBuf::from(&product).join(dark_icon_file(app)),
                        contents: read(&dir.join(largest))?,
                    });
                    for (one, place) in &icons {
                        files.push(GeneratedFile {
                            path: PathBuf::from(&product).join(THEME_DIR).join(place),
                            contents: read(&dir.join(&one.path))?,
                        });
                    }
                }
                icon::Source::Png(_) => {
                    if let Some(images) =
                        icon::dark_images(app, "linux", &context.project_dir).map_err(failed)?
                    {
                        files.push(GeneratedFile {
                            path: PathBuf::from(&product).join(dark_icon_file(app)),
                            contents: icon::largest(&images).png.to_vec(),
                        });
                    }
                }
                icon::Source::Logo => {}
            }
        }
        // The icons `WindowSet(icon:)` switches to, beside the application's
        // own as `<bundle id>-<name>.png`: a declared PNG, or the largest PNG
        // of a declared icon theme.
        for (name, source) in
            icon::alternates(app, "linux", &context.project_dir).map_err(failed)?
        {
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
                path: PathBuf::from(&product)
                    .join("icons")
                    .join(format!("{}-{name}.png", app.app.bundle_id)),
                contents,
            });
        }
        let lock = context.workspace_dir.join("Cargo.lock");
        if let Ok(contents) = std::fs::read(&lock) {
            for lock_path in ["app/Cargo.lock", "tools/Cargo.lock"] {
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
            "ui": "gtk",
            "platform": "linux",
            "ir_version": app.ir_version,
            "generator": "bern-backend-gtk",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "toolkit": { "gtk": MINIMUM_GTK, "libadwaita": MINIMUM_LIBADWAITA },
            "architecture": std::env::consts::ARCH,
            "profile": if context.release { "release" } else { "debug" },
            "engine_deployment": "in-process",
            "ui_bridge": "rust",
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
        let target_dir = context.workspace_dir.join("target/bern-glue-linux");
        let built = target_dir.join(profile);
        let tools_target = context.workspace_dir.join("target/bern-tools");
        let tools_built = tools_target.join(profile);
        let mut cargo = vec![
            "build".to_string(),
            "--manifest-path".into(),
            output.join("app/Cargo.toml").display().to_string(),
            "--target-dir".into(),
            target_dir.display().to_string(),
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
        let mut steps = vec![
            BuildStep::Run {
                description: "Build the GTK application and engine".into(),
                program: "cargo".into(),
                args: cargo,
                cwd: output.join("app"),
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
            // Declared resources ship next to the executable, which finds
            // them relative to itself.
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
            BuildStep::Copy {
                from: built.join(format!("{executable}-ui")),
                to: bundle.join(&executable),
            },
            BuildStep::program_dir(output.join("bin"), [&executable]),
            BuildStep::Copy {
                from: tools_built.join(&executable),
                to: output.join("bin").join(&executable),
            },
        ];
        // The agent skill beside `bin/`, where the app listens.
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

    /// A Debian package (with `dpkg-deb`, where the system has it) that
    /// installs into `/opt/<bundle id>` with a menu entry, an icon in the
    /// icon theme and a launcher in `/usr/bin`, and a `.tar.gz` of the same
    /// folder to run without installing. Both carry the CLI in `bin/` and its generated skill
    /// in `skills/`. With `Svg`, the `.deb` also installs the
    /// AppArmor profile WebKitGTK's sandbox needs (`glue::apparmor_files`).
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
        // The desktop entry beside the build points into the build; the
        // package writes its own.
        let mut files: Vec<_> = files_below(&bundle)
            .map_err(read)?
            .into_iter()
            .filter(|(_, path)| path != std::path::Path::new(&desktop))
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
                "{product}-{}-linux-{}",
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
            // Every icon of a declared icon theme, or the one PNG at its size.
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
                "{product}-{}-linux-{}.deb",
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
                    contents: glue::desktop_entry(
                        app,
                        &installed.join(&executable),
                        std::path::Path::new(id),
                    )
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
            let mut programs = Vec::new();
            for file in glue::apparmor_files(
                app,
                &installed.join(&executable),
                bern_target_api::script::webview(context),
            ) {
                let path = root.join(&file.path);
                if file.program {
                    programs.push(path.display().to_string());
                }
                steps.push(BuildStep::Write {
                    path,
                    contents: file.contents.into_bytes(),
                });
            }
            steps.extend([
                BuildStep::RemoveIfExists { path: deb.clone() },
                normalize_permissions(&root),
            ]);
            if !programs.is_empty() {
                steps.push(BuildStep::Run {
                    description: "Make the maintainer scripts executable".into(),
                    program: "chmod".into(),
                    args: [vec!["755".to_string()], programs].concat(),
                    cwd: stage.clone(),
                    env: vec![],
                });
            }
            steps.push(BuildStep::Run {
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
            });
            products.insert(0, deb);
        } else {
            notes.push("dpkg-deb is not installed here, so there is no .deb; the .tar.gz runs on any Linux with GTK 4.14 and libadwaita 1.5".into());
        }
        if bern_target_api::svg::webpage_used(app) || bern_target_api::script::webview(context) {
            notes.push(format!(
                "`WebPage` uses WebKitGTK, whose sandbox stops the app on Ubuntu 24.04 and later unless an AppArmor profile grants it `userns`: the .deb installs one for /opt/{id}/{executable}; the .tar.gz does not, so give the unpacked {executable} one there"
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
        false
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
        if options.engine == EjectEngine::Prebuilt {
            return Err(vec![Diagnostic::error(
                "the GTK 4 frontend is native Rust source code and always requires Cargo; eject with `--engine source`",
            )]);
        }
        let sanitized = sanitized_context(context, options);
        let mut ejected_request = sanitized.with_agent(context.agent);
        ejected_request.prefer_gl_renderer = context.prefer_gl_renderer;
        ejected_request.progressive_tooltips = context.progressive_tooltips;
        let context = &ejected_request;
        let generated = self.generate_with(app, context)?;
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let product = product_name(app);
        let exe = executable(app);

        let mut files: Vec<GeneratedFile> = Vec::new();
        for file in generated {
            if file.path == Path::new("build.json")
                || file.path == Path::new("app/Cargo.toml")
                || file.path == Path::new("app/src/main.rs")
                || file.path == Path::new("app/src/ui.rs")
                || file.path.starts_with("app/src/native")
                || file.path == Path::new("app/src/cli.rs")
                || file.path == Path::new("app/Cargo.lock")
                || file.path == Path::new("tools/Cargo.toml")
                || file.path == Path::new("tools/src/cli.rs")
                || file.path == Path::new("tools/Cargo.lock")
            {
                continue;
            }
            if let Ok(rel) = file.path.strip_prefix("app/src/status") {
                files.push(GeneratedFile {
                    path: PathBuf::from("src/ui/status").join(rel),
                    contents: file.contents,
                });
            } else if let Ok(rel) = file.path.strip_prefix(&product) {
                if rel.extension().is_some_and(|ext| ext == "desktop") {
                    files.push(GeneratedFile::text(
                        PathBuf::from("assets").join(rel),
                        glue::desktop_entry(app, Path::new(&exe), Path::new(&app.app.bundle_id)),
                    ));
                } else {
                    files.push(GeneratedFile {
                        path: PathBuf::from("assets").join(rel),
                        contents: file.contents,
                    });
                }
            } else {
                // Static SVG assets sit under `resources/`.
                files.push(GeneratedFile {
                    path: PathBuf::from("resources").join(&file.path),
                    contents: file.contents,
                });
            }
        }

        files.push(GeneratedFile::text(
            "Cargo.toml",
            glue::cargo_toml_for(context, app, options.with_cli, true),
        ));
        files.push(GeneratedFile::text(
            "src/main.rs",
            glue::main_rs_for(context, app, 0, true, context.prefer_gl_renderer),
        ));
        if options.with_cli {
            files.push(GeneratedFile::text(
                "src/cli.rs",
                glue::cli_rs(context, app),
            ));
        }

        let app_icons = app_icon_svgs(app, context)?;
        let split = Generator::with_project_dir(app, &context.project_dir)
            .with_app_icons(app_icons)
            .generate_split(0, &bern_target_api::glue::descriptor_expr(context));
        for (rel, content) in split {
            files.push(GeneratedFile::text(
                PathBuf::from("src/ui").join(rel),
                content,
            ));
        }

        files.extend(copy_declared_resources(
            app,
            context,
            Path::new("resources"),
        )?);

        if options.with_cli && skill::listens(&context.target.channels) {
            let cli_name = format!("{exe}-cli");
            files.push(GeneratedFile::text(
                skill::path(app),
                skill::markdown(
                    app,
                    &skill::Place {
                        cli: cli_name,
                        installed: None,
                        connect: None,
                    },
                ),
            ));
        }

        bern_target_api::script::configure(&mut files, context);

        let app_title = app.app.name.get(&app.languages.default).unwrap_or(&product);
        let build_help = format!(
            "Install GTK 4 (`libgtk-4-dev`), libadwaita (`libadwaita-1-dev`), and libsoup 3 (`libsoup-3.0-dev`), then run:\n\n```sh\ncargo run\n```\n\nFor a release binary, run `cargo build --release` (the executable is `target/release/{exe}`)."
        );
        let layout_help = "- `src/main.rs` — Application entry point\n- `src/ui/mod.rs` — App definition and window registration\n- `src/ui/views/` — One Rust module per UI component\n- `src/ui/windows/` — One Rust module per window\n- `src/ui/styles.rs` & `src/ui/strings.rs` — Styles and localized strings\n- `resources/` — Bundled application resources\n- `crates/` & `vendor/bern/` — Self-contained application engine and Bern GTK runtime";
        files.push(GeneratedFile::text(
            "README.md",
            readme(
                app_title,
                "Linux · GTK 4 + libadwaita",
                EjectEngine::Source,
                &[
                    ("Building & Running", &build_help),
                    ("Project Layout", layout_help),
                ],
            ),
        ));

        let files = files.into_iter().map(clean_generated_file).collect();
        Ok(EjectedProject {
            files,
            executables: Vec::new(),
            rust_manifests: vec![PathBuf::from("Cargo.toml")],
            rust_root: PathBuf::from("."),
            prebuilt_staging: Vec::new(),
            prebuilt_steps: Vec::new(),
            notes: vec![
                "Run `cargo run` inside the ejected folder on Linux with GTK 4 + libadwaita."
                    .into(),
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflow_placed_directly_in_a_window_warns() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        let mut hello = bern_compiler::compile(&config).unwrap().app;
        assert!(reflow_warnings(&hello).is_empty());
        // A flow box grid around the window's text, sliding its cells.
        let content = &mut hello.windows.windows[0].content;
        let Node::Element(text) = content.clone() else {
            panic!("{content:?}");
        };
        let mut grid = text.clone();
        grid.kind = "Grid".into();
        grid.props = [(
            "reflow".to_string(),
            bern_ir::Prop::Keyword {
                value: "snappy".into(),
            },
        )]
        .into();
        grid.children = vec![Node::Element(text)];
        *content = Node::Element(grid);
        let warnings = reflow_warnings(&hello);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0]
                .message
                .contains("the items of this `Grid` move at once"),
            "{warnings:?}"
        );
    }

    #[test]
    fn text_streaming_codegen_emits_getter_only_when_set() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        let plain_app = bern_compiler::compile(&config).unwrap().app;

        let plain_code = Generator::new(&plain_app).generate(0, "descriptor");
        assert!(
            plain_code.contains("b::Text(p, c, b::TextProps {"),
            "{plain_code}"
        );
        assert!(
            !plain_code.contains("streaming:"),
            "plain Text should not emit `streaming`: {plain_code}"
        );

        let mut streaming_app = plain_app;
        let Node::Element(ref mut text) = streaming_app.windows.windows[0].content else {
            panic!("expected root Text element in hello example");
        };
        text.props.insert(
            "streaming".into(),
            bern_ir::Prop::Expr {
                expr: bern_ir::Expr {
                    ty: bern_protocol::Type::Bool,
                    kind: bern_ir::ExprKind::Literal {
                        value: bern_protocol::Value::Bool(true),
                    },
                },
            },
        );

        let streaming_code = Generator::new(&streaming_app).generate(0, "descriptor");
        assert!(
            streaming_code.contains("streaming: Some(b::get(|c| V::Bool(true)))"),
            "streaming Text should emit getter: {streaming_code}"
        );
    }

    #[test]
    fn cursor_hidden_codegen_and_motion_capability() {
        assert!(GtkLinux.descriptor().motion.contains(&"cursor_hidden"));

        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        let plain_app = bern_compiler::compile(&config).unwrap().app;

        let plain_code = Generator::new(&plain_app).generate(0, "descriptor");
        assert!(
            !plain_code.contains("cursor_hidden:"),
            "plain element should not emit cursor_hidden: {plain_code}"
        );

        let mut hidden_app = plain_app;
        let Node::Element(ref mut text) = hidden_app.windows.windows[0].content else {
            panic!("expected root Text element in hello example");
        };
        text.props.insert(
            "cursor_hidden".into(),
            bern_ir::Prop::Expr {
                expr: bern_ir::Expr {
                    ty: bern_protocol::Type::Bool,
                    kind: bern_ir::ExprKind::Literal {
                        value: bern_protocol::Value::Bool(true),
                    },
                },
            },
        );

        let hidden_code = Generator::new(&hidden_app).generate(0, "descriptor");
        assert!(
            hidden_code.contains("cursor_hidden: Some(b::get(|c| V::Bool(true)))"),
            "cursor_hidden should emit getter: {hidden_code}"
        );
    }

    #[test]
    fn prefer_gl_renderer_emits_pre_init_only_when_enabled() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        let app = bern_compiler::compile(&config).unwrap().app;
        let target_cfg = bern_target_api::TargetConfig {
            name: "gtk-linux".into(),
            ui: Some("gtk".into()),
            platform: "linux".into(),
            channels: vec!["ipc".into()],
            ..Default::default()
        };
        let build_ctx = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: config.dir.join("../.."),
            output_dir: config.dir.join("target/test-gtk"),
            target: target_cfg,
            protocol_package: "hello-protocol".into(),
            protocol_path: config.dir.join("protocol"),
            protocol_module: "hello_protocol::hello".into(),
            engine_package: "hello-engine".into(),
            engine_path: config.dir.join("engine"),
            engine_type: "hello_engine::Engine".into(),
            framework: bern_target_api::Framework::Path(config.dir.join("../../crates")),
            modules: vec![],
            release: false,
        };
        let req_off = build_ctx.with_agent(None);
        let main_off = glue::main_rs(&req_off, &app, false);
        assert!(
            !main_off.contains("prefer_gl_renderer_before_init"),
            "{main_off}"
        );
        assert!(
            main_off.contains("fn main() -> bern_gtk::glib::ExitCode {\n    bern_gtk::run("),
            "{main_off}"
        );

        let main_on = glue::main_rs(&req_off, &app, true);
        assert!(
            main_on.contains(
                "fn main() -> bern_gtk::glib::ExitCode {\n    bern_gtk::prefer_gl_renderer_before_init();\n    bern_gtk::run("
            ),
            "{main_on}"
        );

        let eject_off = glue::main_rs_for(&req_off, &app, 0, true, false);
        assert!(!eject_off.contains("prefer_gl_renderer_before_init"));
        let eject_on = glue::main_rs_for(&req_off, &app, 0, true, true);
        assert!(eject_on.contains(
            "fn main() -> bern_gtk::glib::ExitCode {\n    bern_gtk::prefer_gl_renderer_before_init();\n    bern_gtk::run("
        ));

        // Verify `Target::generate_with` and `Target::eject_with` forward `prefer_gl_renderer`.
        let gen_off = GtkLinux.generate_with(&app, &req_off).unwrap();
        let gen_main_off = std::str::from_utf8(
            &gen_off
                .iter()
                .find(|f| f.path == Path::new("app/src/main.rs"))
                .unwrap()
                .contents,
        )
        .unwrap();
        assert!(!gen_main_off.contains("prefer_gl_renderer_before_init"));

        let mut req_on = build_ctx.with_agent(None);
        req_on.prefer_gl_renderer = true;
        let gen_on = GtkLinux.generate_with(&app, &req_on).unwrap();
        let gen_main_on = std::str::from_utf8(
            &gen_on
                .iter()
                .find(|f| f.path == Path::new("app/src/main.rs"))
                .unwrap()
                .contents,
        )
        .unwrap();
        assert!(gen_main_on.contains(
            "fn main() -> bern_gtk::glib::ExitCode {\n    bern_gtk::prefer_gl_renderer_before_init();\n    bern_gtk::run("
        ));

        let eject_opts = bern_target_api::EjectOptions {
            engine: bern_target_api::eject::EjectEngine::Source,
            with_cli: false,
            release: false,
            staging_dir: config.dir.join("target/test-gtk-eject"),
        };
        let ejected_off = GtkLinux.eject_with(&app, &req_off, &eject_opts).unwrap();
        let ejected_main_off = std::str::from_utf8(
            &ejected_off
                .files
                .iter()
                .find(|f| f.path == Path::new("src/main.rs"))
                .unwrap()
                .contents,
        )
        .unwrap();
        assert!(!ejected_main_off.contains("prefer_gl_renderer_before_init"));

        let ejected_on = GtkLinux.eject_with(&app, &req_on, &eject_opts).unwrap();
        let ejected_main_on = std::str::from_utf8(
            &ejected_on
                .files
                .iter()
                .find(|f| f.path == Path::new("src/main.rs"))
                .unwrap()
                .contents,
        )
        .unwrap();
        assert!(ejected_main_on.contains(
            "fn main() -> bern_gtk::glib::ExitCode {\n    bern_gtk::prefer_gl_renderer_before_init();\n    bern_gtk::run("
        ));
    }

    #[test]
    fn native_view_multifile_build_and_eject() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello/Bern.toml");
        let config = bern_compiler::config::load(&manifest).unwrap();
        let mut app = bern_compiler::compile(&config).unwrap().app;

        let native_el = bern_ir::Element {
            kind: "NativeView".into(),
            path: "0".into(),
            id: Some("canvas".into()),
            props: [
                (
                    "label".into(),
                    bern_ir::Prop::Text {
                        text: bern_ir::Text::Dynamic {
                            expr: bern_ir::Expr {
                                ty: bern_protocol::Type::Text,
                                kind: bern_ir::ExprKind::Literal {
                                    value: bern_protocol::Value::Text("Canvas".into()),
                                },
                            },
                        },
                    },
                ),
                (
                    "gtk".into(),
                    bern_ir::Prop::NativeFile {
                        path: "src/native/canvas.gtk.rs".into(),
                    },
                ),
            ]
            .into(),
            action: None,
            template: None,
            children: vec![],
            source: Default::default(),
            skeleton: None,
        };
        app.windows.windows[0].content = Node::Element(native_el);

        // Single-file (no companions): keep existing eject layout and inline fallback.
        app.native_files = vec![bern_ir::native::NativeFileDef {
            path: "src/native/canvas.gtk.rs".into(),
            backend: "gtk".into(),
            source: "pub fn build() {}\n".into(),
            companions: vec![],
        }];
        let gen_single = Generator::new(&app);
        assert!(gen_single.native_view_fallback_files().is_empty());
        let split_single = gen_single.generate_split(0, "descriptor");
        let native_mod_single = &split_single
            .iter()
            .find(|(p, _)| p == "native/mod.rs")
            .unwrap()
            .1;
        assert!(
            native_mod_single.contains("#[path = \"main_canvas.rs\"]"),
            "{native_mod_single}"
        );
        assert!(
            split_single
                .iter()
                .any(|(p, _)| p == "native/main_canvas.rs")
        );

        // Multi-file (with companions): emit subdir + companions in both eject and diskless build.
        app.native_files[0].companions = vec![bern_ir::native::NativeCompanionFile {
            path: "src/native/canvas.gtk/mip.rs".into(),
            rel_path: "canvas.gtk/mip.rs".into(),
            source: "pub fn helper() {}\n".into(),
        }];
        let gen_multi = Generator::new(&app);
        let ui_multi = gen_multi.generate(0, "descriptor");
        assert!(
            ui_multi.contains("#[path = \"native\"]\nmod native_main_canvas"),
            "{ui_multi}"
        );
        assert!(
            ui_multi.contains("#[path = \"main_canvas/canvas.gtk.rs\"]"),
            "{ui_multi}"
        );
        let fallback_files = gen_multi.native_view_fallback_files();
        assert!(
            fallback_files
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gtk.rs")
        );
        assert!(
            fallback_files
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gtk/mip.rs")
        );

        let split_multi = gen_multi.generate_split(0, "descriptor");
        let native_mod_multi = &split_multi
            .iter()
            .find(|(p, _)| p == "native/mod.rs")
            .unwrap()
            .1;
        assert!(
            native_mod_multi.contains("#[path = \".\"]\npub(crate) mod native_main_canvas"),
            "{native_mod_multi}"
        );
        assert!(
            native_mod_multi.contains("#[path = \"main_canvas/canvas.gtk.rs\"]"),
            "{native_mod_multi}"
        );
        assert!(
            split_multi
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gtk.rs")
        );
        assert!(
            split_multi
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gtk/mip.rs")
        );
    }
}
