//! The `web + browser` target.
//!
//! Generates a static page from the shared IR: HTML, the Bern Web
//! stylesheet with theme variables from the Bern theme kernel, the
//! JavaScript runtime and the generated application module. Windows are
//! virtual windows inside the page. See `Docs/Platforms/Web.md` for the
//! visual spec it implements.
//!
//! * `web_mode = "app"`: the engine, the UI session runtime and the C ABI
//!   run in the page as one WebAssembly module.
//! * `web_mode = "ui"`: the page runs the UI session runtime only and
//!   reaches the engine of a separate engine host over WebSocket; the build
//!   also produces that host, which serves the page, and the CLI that reaches the same
//!   engine through its IPC channel.

mod glue;
pub mod icons;
mod js;
mod strings;
mod style;
mod theme;
pub mod wasm;

use bern_ir::spec::COMPONENTS;
use bern_ir::{Application, IR_VERSION, Node};
use bern_protocol::Type;
use bern_target_api::{
    BuildContext, BuildPlan, BuildStep, ColorSource, Diagnostic, GeneratedFile, MediaSupport, Run,
    Signing, Target, TargetConfig, TargetDescriptor, WindowCapabilities, archive, check_common,
    dist_dir, files_below, icon, package_architecture, skill,
};
use std::path::{Path, PathBuf};

pub use js::Generator;

const RUNTIME: &str = include_str!("../templates/bern.js");
const FEATURE_RUNTIME: &str = include_str!("../templates/features.js");
const STYLES: &str = include_str!("../templates/bern.css");
const FEATURE_STYLES: &str = include_str!("../templates/features.css");
const WASM: &str = "app.wasm";
const RUST_TARGET: &str = "wasm32-unknown-unknown";

pub struct WebBrowser;

/// Components this target does not build yet.
/// IR features the Web builds.
const FEATURES: &[&str] = &[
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
    bern_target_api::feature::TABLE,
    bern_target_api::feature::CONTROLLED_TEXT,
    bern_target_api::feature::WATCH,
    bern_target_api::feature::LOGIN_SWITCH,
    bern_target_api::feature::PASTE,
    bern_target_api::feature::RUNTIME_THEME,
    bern_target_api::feature::RUNTIME_PALETTE,
    bern_target_api::feature::RUNTIME_IMAGES,
    bern_target_api::feature::PICTURE_FILLS,
    bern_target_api::feature::COVER_IMAGES,
    bern_target_api::feature::FILE_PICK,
    bern_target_api::feature::SCROLL_SNAP,
    bern_target_api::feature::SCROLL_ANCHOR,
    bern_target_api::feature::SCROLL_BROWSING,
    bern_target_api::feature::BOUND_BLUR,
    bern_target_api::feature::TEXT_BOLD,
    bern_target_api::feature::RAILS,
    bern_target_api::feature::POPOVER_BUTTON,
    bern_target_api::feature::SIZE_CLASSES,
    bern_target_api::feature::TEXT_FORMATS,
    bern_target_api::feature::TEXT_WEIGHTS,
    bern_target_api::feature::IMAGE_CORNERS,
    bern_target_api::feature::SIDEBAR_WIDTH,
    bern_target_api::feature::IMAGE_TEMPLATE,
    bern_target_api::feature::PAGE_BADGES,
    bern_target_api::feature::EDGE_GROW,
    bern_target_api::feature::DELAYED_APPEAR,
    bern_target_api::feature::AXIS_PADDING,
    bern_target_api::feature::SIDEBAR_HEADER,
    bern_target_api::feature::UNTITLED_DETAIL,
    bern_target_api::feature::IDLE_CONTROL,
    bern_target_api::feature::QUIET_SHORTCUTS,
    bern_target_api::feature::FILL_BUTTONS,
    bern_target_api::feature::TAB_ACCESSORY,
    bern_target_api::feature::GRID_CELLS,
    bern_target_api::feature::PAGE_SEARCH,
    bern_target_api::feature::FORM_LAYOUT,
    bern_target_api::feature::MODAL_COVER,
    bern_target_api::feature::WINDOW_SHORT,
    // A phone's browser locks the page to landscape where it allows a
    // lock: mostly while the page is fullscreen or an installed app.
    bern_target_api::feature::WINDOW_LANDSCAPE,
    bern_target_api::feature::WINDOW_KEEP_SCREEN_ON,
    bern_target_api::feature::TEXT_LINES,
    bern_target_api::feature::CONTROLLED_VALUES,
    bern_target_api::feature::SEARCH_PALETTE,
    bern_target_api::feature::ADAPTIVE_IMAGES,
    bern_target_api::feature::ACCORDION_LAYOUT,
    bern_target_api::feature::SCALED_SCENE,
    bern_target_api::feature::CAPSULE_CONTROLS,
    bern_target_api::feature::MODAL_FLOW_TIMER,
    bern_target_api::feature::TOOLBAR_LEADING,
    bern_target_api::feature::ICON_MENUS,
    bern_target_api::feature::ICON_LABELS,
    bern_target_api::feature::ICON_TABS,
    bern_target_api::feature::ROW_BASELINE,
    bern_target_api::feature::NATIVE_VIEW,
    bern_target_api::feature::APP_ICONS,
    bern_target_api::feature::POPUP_PLACEMENT,
    bern_target_api::feature::SWITCH_KNOB,
    bern_target_api::feature::BOLD_MENUS,
    bern_target_api::feature::TOOLTIP_KEYS,
    bern_target_api::feature::VERTICAL_SLIDERS,
    bern_target_api::feature::HOLD_SHORTCUTS,
    bern_target_api::feature::NATIVE_LISTS,
];

fn component_names() -> &'static [&'static str] {
    static NAMES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| COMPONENTS.iter().map(|spec| spec.name).collect())
}

fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A version for this build's page files. Browsers and static hosts cache
/// them; URLs carrying the version make every rebuild load fresh files.
fn build_version() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();
    format!("{:x}", nanos as u64)
}

/// The page icons, and their `<link>` elements: the Bern logo as SVG with a
/// PNG beside it and a square one for home screens; or the declared PNG for
/// all three uses; or a declared SVG; or a declared folder of page icons.
fn page_icons(
    app: &Application,
    context: &BuildContext,
    version: &str,
) -> Result<(Vec<GeneratedFile>, String), Vec<Diagnostic>> {
    let failed = |message: String| vec![Diagnostic::error(message)];
    let version = html_escape(version);
    if let icon::Source::Native(path) = icon::source(app, "browser", &context.project_dir) {
        if path.is_dir() {
            return folder_icons(&path, "icons", &version).map_err(failed);
        }
        let svg = std::fs::read(&path)
            .map_err(|error| failed(format!("cannot read the icon {}: {error}", path.display())))?;
        let mut files = vec![GeneratedFile {
            path: "favicon.svg".into(),
            contents: svg,
        }];
        if let Some(dark_decl) = app.app.dark_platform_icons.get("browser") {
            let dark_path = context.project_dir.join(dark_decl);
            if dark_path.is_file() {
                let dark_bytes = std::fs::read(&dark_path).map_err(|error| {
                    failed(format!(
                        "cannot read the icon {}: {error}",
                        dark_path.display()
                    ))
                })?;
                let is_png = icon::is_png_name(dark_decl);
                let (file, kind) = if is_png {
                    ("icon-dark.png", "image/png")
                } else {
                    ("favicon-dark.svg", "image/svg+xml")
                };
                files.push(GeneratedFile {
                    path: file.into(),
                    contents: dark_bytes,
                });
                return Ok((
                    files,
                    format!(
                        "<link rel=\"icon\" type=\"image/svg+xml\" media=\"(prefers-color-scheme: light)\" href=\"favicon.svg?v={version}\">\n<link rel=\"icon\" type=\"{kind}\" media=\"(prefers-color-scheme: dark)\" href=\"{file}?v={version}\">\n"
                    ),
                ));
            }
        }
        return Ok((
            files,
            format!(
                "<link rel=\"icon\" type=\"image/svg+xml\" href=\"favicon.svg?v={version}\">\n"
            ),
        ));
    }
    let round =
        icon::images(app, "browser", &context.project_dir, icon::Shape::AsDrawn).map_err(failed)?;
    let largest = icon::largest(&round);
    let mut files = vec![GeneratedFile {
        path: "icon.png".into(),
        contents: largest.png.to_vec(),
    }];
    if !icon::is_default(app, "browser") {
        if let Some(dark_src) = icon::dark_source(app, "browser", &context.project_dir) {
            match dark_src {
                icon::Source::Png(dark_path) => {
                    let dark_bytes = std::fs::read(&dark_path).map_err(|error| {
                        failed(format!(
                            "cannot read the icon {}: {error}",
                            dark_path.display()
                        ))
                    })?;
                    let dark_size = icon::png_size(&dark_bytes)
                        .map(|(w, h)| format!(" sizes=\"{w}x{h}\""))
                        .unwrap_or_default();
                    files.push(GeneratedFile {
                        path: "icon-dark.png".into(),
                        contents: dark_bytes,
                    });
                    let light_png = format!(
                        "<link rel=\"icon\" type=\"image/png\" sizes=\"{size}x{size}\" media=\"(prefers-color-scheme: light)\" href=\"icon.png?v={version}\">\n",
                        size = largest.size
                    );
                    let dark_png = format!(
                        "<link rel=\"icon\" type=\"image/png\"{dark_size} media=\"(prefers-color-scheme: dark)\" href=\"icon-dark.png?v={version}\">\n"
                    );
                    return Ok((
                        files,
                        format!(
                            "{light_png}{dark_png}<link rel=\"apple-touch-icon\" href=\"icon.png?v={version}\">\n"
                        ),
                    ));
                }
                icon::Source::Native(dark_path) if dark_path.is_file() => {
                    let dark_svg = std::fs::read(&dark_path).map_err(|error| {
                        failed(format!(
                            "cannot read the icon {}: {error}",
                            dark_path.display()
                        ))
                    })?;
                    files.push(GeneratedFile {
                        path: "favicon-dark.svg".into(),
                        contents: dark_svg,
                    });
                    let light_png = format!(
                        "<link rel=\"icon\" type=\"image/png\" sizes=\"{size}x{size}\" media=\"(prefers-color-scheme: light)\" href=\"icon.png?v={version}\">\n",
                        size = largest.size
                    );
                    let dark_link = format!(
                        "<link rel=\"icon\" type=\"image/svg+xml\" media=\"(prefers-color-scheme: dark)\" href=\"favicon-dark.svg?v={version}\">\n"
                    );
                    return Ok((
                        files,
                        format!(
                            "{light_png}{dark_link}<link rel=\"apple-touch-icon\" href=\"icon.png?v={version}\">\n"
                        ),
                    ));
                }
                _ => {}
            }
        }
        let png = format!(
            "<link rel=\"icon\" type=\"image/png\" sizes=\"{size}x{size}\" href=\"icon.png?v={version}\">\n",
            size = largest.size
        );
        return Ok((
            files,
            format!("{png}<link rel=\"apple-touch-icon\" href=\"icon.png?v={version}\">\n"),
        ));
    }
    let png = format!(
        "<link rel=\"icon\" type=\"image/png\" sizes=\"{size}x{size}\" href=\"icon.png?v={version}\">\n",
        size = largest.size
    );
    let square = icon::default_images(icon::Shape::Masked);
    let touch = square
        .iter()
        .find(|image| image.size == 256)
        .expect("the logo has a 256 pixel square");
    files.push(GeneratedFile::text("favicon.svg", icon::DEFAULT_SVG));
    files.push(GeneratedFile {
        path: "apple-touch-icon.png".into(),
        contents: touch.png.to_vec(),
    });
    Ok((
        files,
        format!(
            "<link rel=\"icon\" type=\"image/svg+xml\" href=\"favicon.svg?v={version}\">\n{png}<link rel=\"apple-touch-icon\" href=\"apple-touch-icon.png?v={version}\">\n"
        ),
    ))
}

/// A declared folder of page icons, copied to `icons/` and linked by kind:
/// `favicon.ico` for browsers without SVG icons, then SVG icons, PNG icons
/// only when there is neither (the maskable ones belong to the manifest),
/// `apple-touch-icon*.png` for home screens, and the web app manifest.
fn folder_icons(
    dir: &Path,
    base: &str,
    version: &str,
) -> Result<(Vec<GeneratedFile>, String), String> {
    let names = icon::page_icons(dir)
        .map_err(|message| format!("the browser icon {} {message}", dir.display()))?;
    let mut files = Vec::new();
    let mut found: Vec<(String, String, Vec<u8>)> = Vec::new();
    for name in names {
        let shown = name.to_string_lossy().into_owned();
        let contents = std::fs::read(dir.join(&name))
            .map_err(|error| format!("cannot read {}: {error}", dir.join(&name).display()))?;
        let extension = name
            .extension()
            .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        found.push((shown, extension, contents));
    }
    let href = |name: &str| format!("{base}/{name}?v={version}");
    let vector = found
        .iter()
        .any(|(_, extension, _)| extension == "svg" || extension == "ico");
    let mut ico = String::new();
    let mut svg = String::new();
    let mut png = String::new();
    let mut touch = String::new();
    let mut manifest = String::new();
    for (name, extension, contents) in &found {
        let lower = name.to_ascii_lowercase();
        match extension.as_str() {
            "ico" => ico.push_str(&format!(
                "<link rel=\"icon\" href=\"{}\" sizes=\"32x32\">\n",
                href(name)
            )),
            "svg" => svg.push_str(&format!(
                "<link rel=\"icon\" type=\"image/svg+xml\" href=\"{}\">\n",
                href(name)
            )),
            "png" if lower.starts_with("apple-touch-icon") => touch.push_str(&format!(
                "<link rel=\"apple-touch-icon\" href=\"{}\">\n",
                href(name)
            )),
            "png" if !vector && !lower.contains("maskable") => {
                let sizes = icon::png_size(contents)
                    .map(|(width, height)| format!(" sizes=\"{width}x{height}\""))
                    .unwrap_or_default();
                png.push_str(&format!(
                    "<link rel=\"icon\" type=\"image/png\"{sizes} href=\"{}\">\n",
                    href(name)
                ));
            }
            "webmanifest" | "json" => manifest.push_str(&format!(
                "<link rel=\"manifest\" href=\"{}\">\n",
                href(name)
            )),
            _ => {}
        }
    }
    for (name, _, contents) in found {
        files.push(GeneratedFile {
            path: PathBuf::from(base).join(name),
            contents,
        });
    }
    Ok((files, format!("{ico}{svg}{png}{touch}{manifest}")))
}

/// The icons `WindowSet(icon:)` switches to: each in `icons-<name>/`, its
/// `<link>`s in a `<template id="bern-icon-<name>">` the runtime swaps in.
fn alternate_page_icons(
    app: &Application,
    context: &BuildContext,
    version: &str,
) -> Result<(Vec<GeneratedFile>, String), Vec<Diagnostic>> {
    let failed = |message: String| vec![Diagnostic::error(message)];
    let version = html_escape(version);
    let mut files = Vec::new();
    let mut templates = String::new();
    for (name, source) in icon::alternates(app, "browser", &context.project_dir).map_err(failed)? {
        let base = format!("icons-{name}");
        let links = match source {
            icon::Source::Native(path) if path.is_dir() => {
                let (found, links) = folder_icons(&path, &base, &version).map_err(failed)?;
                files.extend(found);
                // The page keeps its web app manifest.
                links
                    .lines()
                    .filter(|line| !line.contains("rel=\"manifest\""))
                    .map(|line| format!("{line}\n"))
                    .collect()
            }
            icon::Source::Native(path) | icon::Source::Png(path) => {
                let contents = std::fs::read(&path).map_err(|error| {
                    failed(format!("cannot read the icon {}: {error}", path.display()))
                })?;
                let png = icon::is_png_name(&path.display().to_string());
                let file = if png { "icon.png" } else { "favicon.svg" };
                files.push(GeneratedFile {
                    path: PathBuf::from(&base).join(file),
                    contents,
                });
                let kind = if png { "image/png" } else { "image/svg+xml" };
                format!("<link rel=\"icon\" type=\"{kind}\" href=\"{base}/{file}?v={version}\">\n")
            }
            icon::Source::Logo => String::new(),
        };
        templates.push_str(&format!(
            "<template id=\"bern-icon-{name}\">\n{links}</template>\n"
        ));
    }
    Ok((files, templates))
}

fn app_icons(
    app: &Application,
    project_dir: &Path,
) -> Result<Vec<(String, String)>, Vec<Diagnostic>> {
    let mut out = Vec::new();
    for name in bern_target_api::app_icon::used(app) {
        let path = project_dir.join(&name);
        let outlined = bern_target_api::app_icon::outline(&path).map_err(|error| {
            vec![Diagnostic::error(format!(
                "cannot outline icon `{name}` ({}): {error}",
                path.display()
            ))]
        })?;
        out.push((name, outlined));
    }
    Ok(out)
}

fn index_html(app: &Application, version: &str, icons: &str) -> String {
    let title = app
        .app
        .name
        .get(&app.languages.default)
        .unwrap_or(&app.app.id);
    format!(
        r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
{icons}<link rel="stylesheet" href="theme.css?v={version}">
<link rel="stylesheet" href="bern.css?v={version}">
<script type="module" src="app.js?v={version}"></script>
</head>
<body>
<div id="bern-host" class="bern-host"></div>
</body>
</html>
"#,
        lang = html_escape(&app.languages.default),
        title = html_escape(title),
        version = html_escape(version),
    )
}

fn nested_optional(ty: &Type) -> bool {
    match ty {
        Type::Optional { inner } => {
            matches!(**inner, Type::Optional { .. }) || nested_optional(inner)
        }
        Type::List { inner } => nested_optional(inner),
        _ => false,
    }
}

/// The engine host and command line of a `ui` build,
/// as their files in `bin/` are named on this machine.
fn programs(app: &Application) -> [String; 2] {
    let program = glue::program(app);
    [format!("{program}-host"), program]
        .map(|name| format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

impl Target for WebBrowser {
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
                "stagger",
                "idle_area",
                "appear_delay",
                "nudge_key",
                "nudge_scale",
                "nudge_motion",
                "reduce_motion",
                "spin",
                "spin_period",
                "glow",
                "glow_opacity",
                "blur",
                "cursor_hidden",
            ],
            window_chrome: true,
            text_marks: true,
            dynamic_items: true,
            features: FEATURES,
            id: "web-browser",
            ui: "web",
            platforms: &["browser"],
            version: env!("CARGO_PKG_VERSION"),
            ir_versions: IR_VERSION..=IR_VERSION,
            color_source: ColorSource::BernTheme,
            components: component_names(),
            windows: WindowCapabilities {
                native: false,
                virtual_windows: true,
                floating: true,
            },
            channels: &["ipc"],
            media: Some(MediaSupport {
                contract_versions: bern_media::MEDIA_CONTRACT_VERSION
                    ..=bern_media::MEDIA_CONTRACT_VERSION,
                backend: "html-media-element",
                backend_version: "1",
                presenter: "html-video",
                presenter_version: "1",
                background_playback: true,
                multi_view: false,
            }),
        }
    }

    fn check(&self, app: &Application, config: &TargetConfig) -> Vec<Diagnostic> {
        let app = &bern_target_api::svg::prepare(app, config);
        let mut diagnostics = check_common(self, app);
        let _ui = match config.web_mode.as_deref() {
            Some("app") => false,
            Some("ui") => true,
            _ => {
                diagnostics.push(Diagnostic::error(format!(
                    "target `{}`: set `web_mode = \"app\"` or `\"ui\"`",
                    config.name
                )));
                false
            }
        };
        for channel in &config.channels {
            if channel != "ipc" {
                diagnostics.push(Diagnostic::error(format!(
                    "target `{}`: unknown channel `{channel}`",
                    config.name
                )));
            }
        }
        let framework = bern_target_api::texts::framework_languages();
        for language in &app.languages.supported {
            if !framework.contains(&language.as_str()) {
                diagnostics.push(Diagnostic::error(format!(
                    "the Web runtime has no `{language}` translation of its own texts; supported: {}",
                    framework.join(", ")
                )));
            }
        }
        for problem in theme::problems(app) {
            diagnostics.push(Diagnostic::error(problem));
        }
        diagnostics.extend(bern_target_api::icon_set::check(
            app,
            "the Web icon set",
            |icon| icons::svg(icon).is_some(),
        ));
        let mut visit = |node: &Node, _: Option<&str>| {
            if let Node::Element(element) = node
                && element.kind == "Picker"
                && let Some(field) = element.field("value")
                && let Type::Enum { name } = &field.ty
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
        app.walk(&mut visit);
        let mut types: Vec<&Type> = app.protocol.state.iter().map(|field| &field.ty).collect();
        types.extend(
            app.sessions
                .iter()
                .flat_map(|session| session.fields.iter().map(|field| &field.ty)),
        );
        if types.iter().any(|ty| nested_optional(ty)) {
            diagnostics.push(Diagnostic::error(
                "the Web target does not support an optional of an optional",
            ));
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
        let strings = strings::tables(app);
        let remote = context.target.web_mode.as_deref() == Some("ui");
        let version = build_version();
        let (mut icon_files, mut icon_links) = page_icons(app, context, &version)?;
        let (alternate_files, alternate_links) = alternate_page_icons(app, context, &version)?;
        icon_files.extend(alternate_files);
        icon_links.push_str(&alternate_links);
        let custom_icons = app_icons(app, &context.project_dir)?;
        let mut files = vec![
            GeneratedFile::text("index.html", index_html(app, &version, &icon_links)),
            GeneratedFile::text("bern.js", RUNTIME),
            // It imports `bern.js` by the same versioned URL as the page, so
            // both share one runtime.
            GeneratedFile::text(
                "features.js",
                format!(
                    "{}{}",
                    FEATURE_RUNTIME.replace("__BERN_VERSION__", &version),
                    if bern_target_api::svg::used(app) {
                        include_str!("../templates/svg.js")
                    } else {
                        ""
                    }
                ),
            ),
            GeneratedFile::text(
                "bern.css",
                format!(
                    "{STYLES}\n{FEATURE_STYLES}\n{}",
                    bern_surface::web::stylesheet()
                ),
            ),
            GeneratedFile::text("theme.css", theme::stylesheet(app)),
            GeneratedFile::text("THIRD_PARTY_NOTICES.txt", icons::NOTICES),
            GeneratedFile::text(
                "app.js",
                Generator::new(app).with_app_icons(custom_icons).generate(
                    app.protocol.fingerprint(),
                    &strings,
                    &format!("{WASM}?v={version}"),
                    if remote { "ui" } else { "app" },
                    &version,
                ),
            ),
            GeneratedFile::text(
                "glue/page/Cargo.toml",
                glue::page_cargo_toml(context, app, remote),
            ),
            GeneratedFile::text(
                "glue/page/src/lib.rs",
                glue::page_lib_rs(context, app, remote),
            ),
        ];
        if let Some(extension) = &context.target.web_extension {
            if !context
                .project_dir
                .join(&extension.path)
                .join("index.js")
                .is_file()
            {
                return Err(vec![Diagnostic::error(
                    "web_extension.path must contain index.js",
                )]);
            }
            files.push(GeneratedFile::text("extension-loader.js", format!(
                "import {{ installWebExtension }} from './bern.js?v={version}';\nimport setup from './extension/index.js?v={version}';\ninstallWebExtension(setup);\n"
            )));
            let app_js = files
                .iter_mut()
                .find(|file| file.path == Path::new("app.js"))
                .unwrap();
            let mut contents =
                format!("import './extension-loader.js?v={version}';\n").into_bytes();
            contents.extend_from_slice(&app_js.contents);
            app_js.contents = contents;
        }
        files.extend(js::native::web_native_files(app, &context.project_dir));
        files.extend(icon_files);
        let mut crates = vec!["glue/page"];
        if !remote && skill::listens(&context.target.channels) {
            let mut tools_app = app.clone();
            tools_app.app.bundle_id.push_str(".web");
            files.extend([
                GeneratedFile::text("control.js", include_str!("../templates/control.js")),
                GeneratedFile::text(
                    "serve-bridge.py",
                    include_str!("../templates/serve-bridge.py"),
                ),
                GeneratedFile::text(
                    "control.json",
                    serde_json::json!({"bundle_id":tools_app.app.bundle_id}).to_string(),
                ),
                GeneratedFile::text(
                    "glue/control/Cargo.toml",
                    glue::control_cargo_toml(context, app),
                ),
                GeneratedFile::text("glue/control/src/cli.rs", glue::cli_rs(context, &tools_app)),
            ]);
            crates.push("glue/control");
        }
        if remote {
            files.extend([
                GeneratedFile::text("glue/host/Cargo.toml", glue::host_cargo_toml(context, app)),
                GeneratedFile::text("glue/host/src/host.rs", glue::host_rs(context, app)),
                GeneratedFile::text("glue/host/src/cli.rs", glue::cli_rs(context, app)),
            ]);
            crates.push("glue/host");
        }
        // Pin the generated crates to the workspace's dependency versions.
        let lock = context.workspace_dir.join("Cargo.lock");
        if let Ok(contents) = std::fs::read(&lock) {
            for dir in crates {
                let path = PathBuf::from(dir).join("Cargo.lock");
                if !context.output_dir.join(&path).exists() {
                    files.push(GeneratedFile {
                        path,
                        contents: contents.clone(),
                    });
                }
            }
        }
        let manifest = serde_json::json!({
            "target": self.descriptor().id,
            "ui": "web",
            "platform": "browser",
            "web_mode": context.target.web_mode,
            "ir_version": app.ir_version,
            "generator": "bern-backend-web",
            "generator_version": env!("CARGO_PKG_VERSION"),
            "profile": if context.release { "release" } else { "debug" },
            "engine_deployment": if remote { "engine-host" } else { "in-page" },
            "application_transport": if remote { "websocket" } else { "in-process" },
            "application_codec": if remote { Some("json") } else { None },
            "channels": context.target.channels,
            "ui_bridge": "wasm-c-abi",
            "color_source": "bern-theme",
            "theme_algorithm": bern_theme::ALGORITHM_VERSION,
            "theme_mode": app.theme.mode,
            "protocol": app.protocol.namespace,
            "protocol_fingerprint": format!("{:016x}", app.protocol.fingerprint()),
            "languages": app.languages.supported,
            "resources": app.resources.iter().map(|resource| &resource.name).collect::<Vec<_>>(),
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
        let output = &context.output_dir;
        let remote = context.target.web_mode.as_deref() == Some("ui");
        let profile = if context.release { "release" } else { "debug" };
        // Separate target directories, so switching modes never mixes an
        // engine-carrying module with a WebUI one.
        let mode = if remote { "ui" } else { "app" };
        let page_target = context
            .workspace_dir
            .join(format!("target/bern-web-glue/{mode}"));
        let module = page_target
            .join(RUST_TARGET)
            .join(profile)
            .join("bern_web_app.wasm");
        let cargo = |manifest: &str, target_dir: &PathBuf, rust_target: Option<&str>| {
            let mut args = vec![
                "build".to_string(),
                "--manifest-path".into(),
                output.join(manifest).display().to_string(),
                "--target-dir".into(),
                target_dir.display().to_string(),
            ];
            if let Some(rust_target) = rust_target {
                args.push("--target".into());
                args.push(rust_target.into());
            }
            if context.release {
                args.push("--release".into());
            }
            args
        };
        let mut steps = vec![
            BuildStep::Run {
                description: if remote {
                    "Build the page runtime for WebAssembly".into()
                } else {
                    "Build the engine and runtime for WebAssembly".into()
                },
                program: "cargo".into(),
                args: cargo("glue/page/Cargo.toml", &page_target, Some(RUST_TARGET)),
                cwd: output.join("glue/page"),
                env: vec![],
            },
            BuildStep::WebAssembly {
                from: module,
                dir: output.clone(),
            },
            // Declared resources are served below `resources/`.
            BuildStep::Mirror {
                dir: output.join("resources"),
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
        ];
        if let Some(extension) = &context.target.web_extension {
            let source = context.project_dir.join(&extension.path);
            let destination = output.join("extension");
            let step = if let Some((program, args)) = extension.build.split_first() {
                let mut args = args.to_vec();
                args.push(destination.display().to_string());
                BuildStep::Run {
                    description: "Build the application browser extension".into(),
                    program: program.clone(),
                    args,
                    cwd: source,
                    env: vec![],
                }
            } else {
                BuildStep::Mirror {
                    dir: destination,
                    files: files_below(&source)
                        .map_err(|error| vec![Diagnostic::error(error.to_string())])?,
                    keep: vec![],
                }
            };
            steps.insert(0, step);
        } else {
            steps.push(BuildStep::RemoveIfExists {
                path: output.join("extension"),
            });
            steps.push(BuildStep::RemoveIfExists {
                path: output.join("extension-loader.js"),
            });
        }
        let mut products = vec![output.join("index.html")];
        if !remote {
            // A target switched from `ui` to `app` must not keep the engine
            // host and its programs next to a page that no longer uses them.
            steps.push(BuildStep::RemoveIfExists {
                path: output.join("bin"),
            });
            steps.push(BuildStep::RemoveIfExists {
                path: output.join("glue/host"),
            });
            if skill::listens(&context.target.channels) {
                let target = context.workspace_dir.join("target/bern-web-glue/control");
                steps.push(BuildStep::Run {
                    description: "Build the browser CLI (no native engine)".into(),
                    program: "cargo".into(),
                    args: cargo("glue/control/Cargo.toml", &target, None),
                    cwd: output.join("glue/control"),
                    env: vec![],
                });
                let name = format!("{}{}", glue::program(app), std::env::consts::EXE_SUFFIX);
                steps.push(BuildStep::program_dir(output.join("bin"), [&name]));
                steps.push(BuildStep::Copy {
                    from: target.join(profile).join(&name),
                    to: output.join("bin").join(&name),
                });
                products.push(output.join("bin").join(&name));
            } else {
                for name in [
                    "control.js",
                    "control.json",
                    "serve-bridge.py",
                    "glue/control",
                ] {
                    steps.push(BuildStep::RemoveIfExists {
                        path: output.join(name),
                    });
                }
            }
        }
        // A native target carries the page; its engine is the app's own.
        let page_only = context.target.page_only;
        if remote && !page_only {
            let host_target = context.workspace_dir.join("target/bern-web-glue/host");
            let built = host_target.join(profile);
            steps.push(BuildStep::Run {
                description: "Build the engine host and CLI".into(),
                program: "cargo".into(),
                args: cargo("glue/host/Cargo.toml", &host_target, None),
                cwd: output.join("glue/host"),
                env: vec![],
            });
            // Every project built for this target shares its output
            // directory, and a renamed application leaves its old programs
            // there: `bin/` keeps this build's programs only. They are copied
            // by replacing the files, as rebuilt programs must be, so the
            // mirror only clears the rest.
            steps.push(BuildStep::program_dir(output.join("bin"), programs(app)));
            for name in programs(app) {
                steps.push(BuildStep::Copy {
                    from: built.join(&name),
                    to: output.join("bin").join(&name),
                });
                products.push(output.join("bin").join(&name));
            }
        }
        // The agent skill beside `bin/`, for a listening host or browser bridge.
        // An embedded page has no standalone CLI.
        let listens = skill::listens(&context.target.channels) && !page_only;
        let place = listens.then(|| {
            skill::Place::beside_bin(app, cfg!(windows)).connect(if remote { format!(
                "The CLI reaches the engine host `{program}-host` beside it. Start the host with `bern run --target {target}` before calling the CLI. The `ui` and `window` commands act on the page while a browser has it open.",
                program = glue::program(app),
                target = context.target.name,
            ) } else { format!(
                "The CLI addresses the pure Web app's `.web` IPC namespace, separate from desktop instances. Start `python3 serve-bridge.py --port 18766` in the build directory (or `bern run --target {}`), and open its printed credential URL. The engine runs in that browser tab; the local server only relays requests. Several tabs require CLI `--engine ID`. Closing a tab removes its endpoint. Streaming state subscriptions are not supported.", context.target.name
            ) })
        });
        steps.extend(skill::steps(app, output, place.as_ref()));
        if listens {
            products.push(output.join(skill::path(app)));
        }
        let run = if remote {
            let host = format!(
                "{}-host{}",
                glue::program(app),
                std::env::consts::EXE_SUFFIX
            );
            Run::PageHost(output.join("bin").join(host))
        } else {
            Run::Page(output.clone())
        };
        Ok(BuildPlan {
            steps,
            products,
            notes: Vec::new(),
            run: Some(run),
        })
    }

    /// The files a server needs, in one archive: the page and its assets
    /// for an `app` build; with a `ui` build also the engine host and its
    /// command line, for this machine, and its generated skill.
    fn package(
        &self,
        app: &Application,
        context: &BuildContext,
        _signing: &Signing,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        let app = &bern_target_api::svg::prepare(app, &context.target);
        let output = &context.output_dir;
        let remote = context.target.web_mode.as_deref() == Some("ui");
        let program = glue::program(app);
        let dist = dist_dir(context);
        let staged = output.join("package").join(&program);
        // This build's files by name: every project built for this target
        // shares its output directory, which keeps what earlier builds left
        // (other programs, icons, resources). Generated sources and build
        // reports stay behind.
        let mut paths: Vec<PathBuf> = self
            .generate(app, context)?
            .into_iter()
            .map(|file| file.path)
            .filter(|path| {
                !path.starts_with("glue")
                    && !["build.json", "serve-bridge.py", "control.json"]
                        .iter()
                        .any(|name| path == Path::new(name))
            })
            .collect();
        paths.push(WASM.into());
        paths.extend(
            app.resources
                .iter()
                .map(|resource| Path::new("resources").join(&resource.name)),
        );
        if remote {
            paths.extend(programs(app).map(|name| Path::new("bin").join(name)));
        }
        let mut files: Vec<_> = paths
            .into_iter()
            .map(|path| (output.join(&path), path))
            .collect();
        if context.target.web_extension.is_some() {
            files.extend(
                files_below(&output.join("extension"))
                    .map_err(|error| vec![Diagnostic::error(error.to_string())])?
                    .into_iter()
                    .map(|(source, path)| (source, Path::new("extension").join(path))),
            );
        }
        // Optional JavaScript glue and local snippets are part of the static
        // page in both modes, never a native host or a global runtime install.
        let bindings = output.join("bindgen");
        if bindings.is_dir() {
            files.extend(
                files_below(&bindings)
                    .map_err(|error| vec![Diagnostic::error(error.to_string())])?
                    .into_iter()
                    .map(|(source, path)| (source, Path::new("bindgen").join(path))),
            );
        }
        // The agent skill, which each build writes afresh.
        let skills = output.join("skills");
        if remote && skills.is_dir() {
            let below = files_below(&skills).map_err(|error| {
                vec![Diagnostic::error(format!(
                    "cannot read {}: {error}",
                    skills.display()
                ))]
            })?;
            files.extend(
                below
                    .into_iter()
                    .map(|(source, path)| (source, Path::new("skills").join(path))),
            );
        }
        let stem = if remote {
            format!(
                "{program}-{}-webui-{}-{}",
                app.app.version,
                std::env::consts::OS,
                package_architecture()
            )
        } else {
            format!("{program}-{}-web", app.app.version)
        };
        let (archive_step, archive_file) = archive(&staged, &dist.join(stem));
        Ok(BuildPlan {
            steps: vec![
                BuildStep::RemoveIfExists {
                    path: output.join("package"),
                },
                BuildStep::CreateDir { path: dist.clone() },
                BuildStep::Mirror {
                    dir: staged,
                    files,
                    keep: vec![],
                },
                BuildStep::RemoveIfExists {
                    path: archive_file.clone(),
                },
                archive_step,
            ],
            products: vec![archive_file],
            run: None,
            notes: Vec::new(),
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
        use bern_target_api::eject::{
            EjectEngine, EjectedProject, clean_generated_file, copy_declared_resources, readme,
            sanitized_context,
        };
        let sanitized = sanitized_context(context, options);
        let context = &sanitized.with_agent(context.agent);
        let app = &bern_target_api::svg::prepare(app, &context.target);
        bern_target_api::svg::validate(app, context)?;
        let remote = context.target.web_mode.as_deref() == Some("ui");
        let strings = strings::tables(app);
        let version = "ejected";
        let (icon_files, icon_links) = page_icons(app, context, version)?;
        let (alternate_files, alternate_links) = alternate_page_icons(app, context, version)?;
        let all_icon_links = format!("{icon_links}{alternate_links}");

        let title = app
            .app
            .name
            .get(&app.languages.default)
            .unwrap_or(&app.app.id);
        let index = format!(
            r#"<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
{icons}<link rel="stylesheet" href="styles/theme.css">
<link rel="stylesheet" href="styles/bern.css">
<script type="module" src="src/app.js"></script>
</head>
<body>
<div id="bern-host" class="bern-host"></div>
</body>
</html>
"#,
            lang = html_escape(&app.languages.default),
            title = html_escape(title),
            icons = all_icon_links,
        );

        let features_js = format!(
            "{}{}",
            FEATURE_RUNTIME.replace("./bern.js?v=__BERN_VERSION__", "./bern.js"),
            if bern_target_api::svg::used(app) {
                include_str!("../templates/svg.js")
            } else {
                ""
            }
        );

        let mut files: Vec<GeneratedFile> = vec![
            GeneratedFile::text("index.html", index),
            GeneratedFile::text("runtime/bern.js", RUNTIME),
            GeneratedFile::text("runtime/features.js", features_js),
            GeneratedFile::text(
                "styles/bern.css",
                format!(
                    "{STYLES}\n{FEATURE_STYLES}\n{}",
                    bern_surface::web::stylesheet()
                ),
            ),
            GeneratedFile::text("styles/theme.css", theme::stylesheet(app)),
            GeneratedFile::text("THIRD_PARTY_NOTICES.txt", icons::NOTICES),
        ];

        let custom_icons = app_icons(app, &context.project_dir)?;
        // Split ES modules (`fingerprint = 0` relaxes catalog check).
        for (rel, content) in Generator::new(app)
            .with_app_icons(custom_icons)
            .generate_split(0, &strings, WASM, if remote { "ui" } else { "app" })
        {
            files.push(GeneratedFile::text(rel, content));
        }

        // Copy co-located Web NativeView modules into `src/native/`.
        for native in js::native::web_native_files(app, &context.project_dir) {
            files.push(GeneratedFile {
                path: PathBuf::from("src").join(native.path),
                contents: native.contents,
            });
        }

        // Page icons, declared resources, and SVG static assets.
        files.extend(icon_files);
        files.extend(alternate_files);
        files.extend(copy_declared_resources(
            app,
            context,
            Path::new("resources"),
        )?);
        for svg_file in bern_target_api::svg::static_files(app, context)? {
            files.push(GeneratedFile {
                path: PathBuf::from("resources").join(svg_file.path),
                contents: svg_file.contents,
            });
        }

        // Copy declared web extension if configured.
        if let Some(extension) = &context.target.web_extension {
            let src = context.project_dir.join(&extension.path);
            if !src.join("index.js").is_file() {
                return Err(vec![Diagnostic::error(
                    "web_extension.path must contain index.js",
                )]);
            }
            for (abs, rel) in
                files_below(&src).map_err(|error| vec![Diagnostic::error(error.to_string())])?
            {
                let contents = std::fs::read(&abs).map_err(|error| {
                    vec![Diagnostic::error(format!(
                        "cannot read {}: {error}",
                        abs.display()
                    ))]
                })?;
                files.push(GeneratedFile {
                    path: PathBuf::from("extension").join(rel),
                    contents,
                });
            }
            files.push(GeneratedFile::text(
                "src/extension-loader.js",
                "import { installWebExtension } from '../runtime/bern.js';\nimport setup from '../extension/index.js';\ninstallWebExtension(setup);\n",
            ));
            if let Some(app_js) = files
                .iter_mut()
                .find(|file| file.path == Path::new("src/app.js"))
            {
                let mut content = b"import './extension-loader.js';\n".to_vec();
                content.extend_from_slice(&app_js.contents);
                app_js.contents = content;
            }
        }

        let mut executables = Vec::new();
        let mut rust_manifests = Vec::new();
        let mut prebuilt_staging = Vec::new();
        let mut prebuilt_steps = Vec::new();

        match options.engine {
            EjectEngine::Source => {
                files.push(GeneratedFile::text(
                    "rust/page/Cargo.toml",
                    glue::page_cargo_toml(context, app, remote),
                ));
                files.push(GeneratedFile::text(
                    "rust/page/src/lib.rs",
                    glue::page_lib_rs(context, app, remote),
                ));
                rust_manifests.push(PathBuf::from("rust/page/Cargo.toml"));
                if remote {
                    files.push(GeneratedFile::text(
                        "rust/host/Cargo.toml",
                        glue::host_cargo_toml(context, app),
                    ));
                    files.push(GeneratedFile::text(
                        "rust/host/src/host.rs",
                        glue::host_rs(context, app),
                    ));
                    files.push(GeneratedFile::text(
                        "rust/host/src/cli.rs",
                        glue::cli_rs(context, app),
                    ));
                    rust_manifests.push(PathBuf::from("rust/host/Cargo.toml"));
                } else if options.with_cli && skill::listens(&context.target.channels) {
                    let mut tools_app = app.clone();
                    tools_app.app.bundle_id.push_str(".web");
                    files.extend([
                        GeneratedFile::text("control.js", include_str!("../templates/control.js")),
                        GeneratedFile::text(
                            "serve-bridge.py",
                            include_str!("../templates/serve-bridge.py"),
                        ),
                        GeneratedFile::text(
                            "control.json",
                            serde_json::json!({"bundle_id": tools_app.app.bundle_id}).to_string(),
                        ),
                        GeneratedFile::text(
                            "rust/control/Cargo.toml",
                            glue::control_cargo_toml(context, app),
                        ),
                        GeneratedFile::text(
                            "rust/control/src/cli.rs",
                            glue::cli_rs(context, &tools_app),
                        ),
                    ]);
                    rust_manifests.push(PathBuf::from("rust/control/Cargo.toml"));
                }
                let build_sh = PathBuf::from("scripts/build-wasm.sh");
                files.push(GeneratedFile::text(
                    build_sh.clone(),
                    r#"#!/bin/sh
# Build the vendored Rust engine to WebAssembly (app.wasm). Edit freely.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROFILE="debug"
CARGO_ARGS=""
if [ "${1:-}" = "--release" ]; then
    PROFILE="release"
    CARGO_ARGS="--release"
fi

cd "$ROOT/rust/page"
# shellcheck disable=SC2086
cargo build \
    --manifest-path "$ROOT/rust/page/Cargo.toml" \
    --target wasm32-unknown-unknown \
    --target-dir "$ROOT/rust/target" \
    $CARGO_ARGS

cp "$ROOT/rust/target/wasm32-unknown-unknown/$PROFILE/bern_web_app.wasm" "$ROOT/app.wasm"
echo "Updated $ROOT/app.wasm"
"#,
                ));
                executables.push(build_sh);
                files.push(GeneratedFile::text(
                    "scripts/build-wasm.cmd",
                    r#"@echo off
rem Build the vendored Rust engine to WebAssembly (app.wasm). Edit freely.
setlocal EnableExtensions
set "ROOT=%~dp0.."
set "PROFILE=debug"
set "CARGO_ARGS="
if /i "%~1"=="--release" (
    set "PROFILE=release"
    set "CARGO_ARGS=--release"
)
pushd "%ROOT%\rust\page" || exit /b 1
cargo build --manifest-path "%ROOT%\rust\page\Cargo.toml" --target wasm32-unknown-unknown --target-dir "%ROOT%\rust\target" %CARGO_ARGS% || (popd & exit /b 1)
popd
copy /y "%ROOT%\rust\target\wasm32-unknown-unknown\%PROFILE%\bern_web_app.wasm" "%ROOT%\app.wasm" >nul || exit /b 1
echo Updated %ROOT%\app.wasm
"#
                    .replace('\n', "\r\n"),
                ));
            }
            EjectEngine::Prebuilt => {
                prebuilt_staging.push(GeneratedFile::text(
                    "page/Cargo.toml",
                    glue::page_cargo_toml(context, app, remote),
                ));
                prebuilt_staging.push(GeneratedFile::text(
                    "page/src/lib.rs",
                    glue::page_lib_rs(context, app, remote),
                ));
                if let Ok(lock) = std::fs::read(context.workspace_dir.join("Cargo.lock")) {
                    prebuilt_staging.push(GeneratedFile {
                        path: "page/Cargo.lock".into(),
                        contents: lock,
                    });
                }
                bern_target_api::script::configure(&mut prebuilt_staging, context);

                let staging = &options.staging_dir;
                let profile = if options.release { "release" } else { "debug" };
                let mode = if remote { "ui" } else { "app" };
                let page_target = context
                    .workspace_dir
                    .join(format!("target/bern-web-glue/{mode}"));
                let mut cargo = vec![
                    "build".to_string(),
                    "--manifest-path".into(),
                    staging.join("page/Cargo.toml").display().to_string(),
                    "--target".into(),
                    RUST_TARGET.into(),
                    "--target-dir".into(),
                    page_target.display().to_string(),
                ];
                if options.release {
                    cargo.push("--release".into());
                }
                prebuilt_steps.extend([
                    BuildStep::Run {
                        description: "Build prebuilt WebAssembly engine".into(),
                        program: "cargo".into(),
                        args: cargo,
                        cwd: staging.join("page"),
                        env: vec![],
                    },
                    BuildStep::WebAssembly {
                        from: page_target
                            .join(RUST_TARGET)
                            .join(profile)
                            .join("bern_web_app.wasm"),
                        dir: context.output_dir.clone(),
                    },
                ]);
            }
        }

        if options.with_cli && skill::listens(&context.target.channels) {
            let cli_name = glue::program(app);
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

        let build_help = match options.engine {
            EjectEngine::Source => {
                "First compile the WebAssembly module (requires `rustup target add wasm32-unknown-unknown`):\n\n```sh\n./scripts/build-wasm.sh        # or scripts\\build-wasm.cmd on Windows\n```\n\nThen serve the folder with any static HTTP server (ES modules require HTTP, not `file://`):\n\n```sh\npython3 -m http.server 8080\n```"
            }
            EjectEngine::Prebuilt => {
                "No Rust or bundler required — `app.wasm` is already compiled in this folder. Serve with any static HTTP server:\n\n```sh\npython3 -m http.server 8080\n```"
            }
        };
        let layout_help = "- `index.html` — Entry HTML page\n- `src/app.js` — Application startup and window catalog\n- `src/models.js` — Protocol codecs, state cells, and command dispatchers\n- `src/styles.js` — Motion tokens, transitions, patterns, and style overrides\n- `src/views/` — One ES module per UI component\n- `src/windows/` — One ES module per window\n- `runtime/` & `styles/` — Self-contained Bern DOM runtime and CSS\n- `resources/` — Bundled application resources";
        files.push(GeneratedFile::text(
            "README.md",
            readme(
                title,
                "Web · DOM + WebAssembly",
                options.engine,
                &[
                    ("Running & Building", build_help),
                    ("Project Layout", layout_help),
                ],
            ),
        ));

        let files = files.into_iter().map(clean_generated_file).collect();
        let note = match options.engine {
            EjectEngine::Source => {
                "Run `./scripts/build-wasm.sh` then serve the folder with any static HTTP server."
            }
            EjectEngine::Prebuilt => {
                "Serve the ejected folder with any static HTTP server (for example `python3 -m http.server`)."
            }
        };
        Ok(EjectedProject {
            files,
            executables,
            rust_manifests,
            rust_root: PathBuf::from("rust"),
            prebuilt_staging,
            prebuilt_steps,
            notes: vec![note.into()],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_of_page_icons_is_linked_by_kind() {
        let dir = std::env::temp_dir().join(format!("bern-page-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        png.extend_from_slice(&512u32.to_be_bytes());
        png.extend_from_slice(&512u32.to_be_bytes());
        for (name, contents) in [
            ("favicon.ico", vec![0, 0, 1, 0]),
            ("favicon.svg", b"<svg/>".to_vec()),
            ("apple-touch-icon.png", png.clone()),
            ("icon-512.png", png.clone()),
            ("icon-maskable-512.png", png.clone()),
            ("site.webmanifest", b"{}".to_vec()),
        ] {
            std::fs::write(dir.join(name), contents).unwrap();
        }
        let (files, links) = folder_icons(&dir, "icons", "7").unwrap();
        assert_eq!(files.len(), 6);
        assert!(files.iter().all(|file| file.path.starts_with("icons")));
        assert_eq!(
            links,
            "<link rel=\"icon\" href=\"icons/favicon.ico?v=7\" sizes=\"32x32\">\n\
             <link rel=\"icon\" type=\"image/svg+xml\" href=\"icons/favicon.svg?v=7\">\n\
             <link rel=\"apple-touch-icon\" href=\"icons/apple-touch-icon.png?v=7\">\n\
             <link rel=\"manifest\" href=\"icons/site.webmanifest?v=7\">\n"
        );
        // Without an SVG or an .ico, the PNG icons are the page icons; the
        // maskable one stays the manifest's.
        std::fs::remove_file(dir.join("favicon.ico")).unwrap();
        std::fs::remove_file(dir.join("favicon.svg")).unwrap();
        let (_, links) = folder_icons(&dir, "icons", "7").unwrap();
        assert!(links.contains(
            "<link rel=\"icon\" type=\"image/png\" sizes=\"512x512\" href=\"icons/icon-512.png?v=7\">"
        ));
        assert!(!links.contains("maskable"), "{links}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
