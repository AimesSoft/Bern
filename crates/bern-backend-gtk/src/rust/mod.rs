//! Rust generation from the IR.
//!
//! The generated module builds every component and window from the
//! runtime's standard components (`bern-gtk`). Expressions become Rust
//! expressions over schema values evaluated in a context `c`; locals
//! (component parameters, row variables, pattern bindings) live in the
//! context, so closures capture nothing and each binding re-runs only when
//! a cell it read changes.

use crate::style;
use bern_ir::style::{ColorRef, TransitionKind};
use bern_ir::{
    Application, AttachEdge, Expr, WindowChrome, WindowInitial, WindowResizable, WindowRole,
};
use bern_protocol::{Type, TypeTable, Value};
use std::cell::Cell;

mod content;
mod controls;
mod expr;
mod layout;
mod menus;
mod motion;
mod native;
mod navigation;
mod nodes;

/// Indented line writer.
#[derive(Default)]
struct Out {
    lines: Vec<String>,
    indent: usize,
}

impl Out {
    fn line(&mut self, text: impl AsRef<str>) {
        let text = text.as_ref();
        if text.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines
                .push(format!("{}{}", "    ".repeat(self.indent), text));
        }
    }

    fn open(&mut self, text: impl AsRef<str>) {
        self.line(text);
        self.indent += 1;
    }

    fn close(&mut self, text: impl AsRef<str>) {
        self.indent = self.indent.saturating_sub(1);
        self.line(text);
    }

    fn finish(self) -> String {
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }
}

/// A Rust string literal.
pub fn string(value: &str) -> String {
    format!("{value:?}")
}

pub(crate) fn float(value: f64) -> String {
    let text = format!("{value:?}");
    if text.contains('.') || text.contains('e') || text.contains("inf") || text.contains("NaN") {
        text
    } else {
        format!("{text}.0")
    }
}

fn some(value: Option<String>) -> String {
    value
        .map(|value| format!("Some({value})"))
        .unwrap_or_else(|| "None".into())
}

/// A Rust constant name for a style name: `pop_in` → `POP_IN`.
pub(crate) fn constant(prefix: &str, name: &str) -> String {
    let mut out = format!("{prefix}_");
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_uppercase());
        } else {
            out.push('_');
        }
    }
    out
}

/// A color of `style!` for the runtime.
pub(crate) fn color(color: &ColorRef) -> String {
    match color {
        ColorRef::Role { role } => format!("b::Color::Role({})", string(role)),
        ColorRef::Fixed { light, dark } => format!(
            "b::Color::Fixed(({}, {}, {}), ({}, {}, {}))",
            light.red, light.green, light.blue, dark.red, dark.green, dark.blue
        ),
    }
}

/// A schema value as a Rust expression.
fn literal(value: &Value) -> String {
    let list = |values: &[Value]| values.iter().map(literal).collect::<Vec<_>>().join(", ");
    match value {
        Value::Unit => "V::Unit".into(),
        Value::Bool(value) => format!("V::Bool({value})"),
        Value::Int(value) => format!("V::Int({value})"),
        Value::Float(value) => format!("V::Float({})", float(*value)),
        Value::Text(value) => format!("V::Text({}.into())", string(value)),
        Value::Enum { variant, fields } => {
            format!(
                "V::Enum {{ variant: {variant}, fields: vec![{}] }}",
                list(fields)
            )
        }
        Value::Optional(None) => "V::Optional(None)".into(),
        Value::Optional(Some(value)) => format!("V::some({})", literal(value)),
        Value::Record(values) => format!("V::Record(vec![{}])", list(values)),
        Value::List(values) => format!("V::List(vec![{}])", list(values)),
    }
}

pub struct Generator<'a> {
    app: &'a Application,
    project_dir: Option<&'a std::path::Path>,
    app_icons: Vec<(String, String)>,
    current_scope: std::cell::RefCell<String>,
    /// Whether the nodes being generated are a sidebar's items.
    in_sidebar: Cell<bool>,
    /// Whether the nodes being generated are direct children of a `Stack`.
    in_stack: Cell<bool>,
    /// Whether the current node is a top-level child of `SplitView`'s `Detail`.
    in_detail_top_level: Cell<bool>,
}

impl<'a> Generator<'a> {
    pub fn new(app: &'a Application) -> Self {
        Self {
            app,
            project_dir: None,
            app_icons: Vec::new(),
            current_scope: std::cell::RefCell::new(String::new()),
            in_sidebar: Cell::new(false),
            in_stack: Cell::new(false),
            in_detail_top_level: Cell::new(false),
        }
    }

    pub fn with_project_dir(app: &'a Application, project_dir: &'a std::path::Path) -> Self {
        Self {
            app,
            project_dir: Some(project_dir),
            app_icons: Vec::new(),
            current_scope: std::cell::RefCell::new(String::new()),
            in_sidebar: Cell::new(false),
            in_stack: Cell::new(false),
            in_detail_top_level: Cell::new(false),
        }
    }

    pub fn with_app_icons(mut self, app_icons: Vec<(String, String)>) -> Self {
        self.app_icons = app_icons;
        self
    }

    fn types(&self) -> &TypeTable {
        &self.app.types
    }

    fn session_index(&self, name: &str) -> usize {
        self.app
            .sessions
            .iter()
            .position(|session| session.name == name)
            .expect("session")
    }

    /// The motion tokens, transitions, patterns and style overrides of
    /// `style!`.
    fn style_tables(&self, out: &mut Out) {
        let sheet = &self.app.style;
        out.line("// Motion tokens: period and damping ratio of each spring.");
        for token in &sheet.motion {
            out.line(format!(
                "pub(crate) const {}: b::Curve = ({}, {});",
                constant("M", &token.name),
                float(token.period),
                float(token.damping)
            ));
        }
        // Tokens the runtime uses even when the application changes none.
        for (name, period, damping) in bern_ir::style::BUILT_IN_MOTION {
            if sheet.token(name).is_none() {
                out.line(format!(
                    "pub(crate) const {}: b::Curve = ({}, {});",
                    constant("M", name),
                    float(period),
                    float(damping)
                ));
            }
        }
        out.line("");
        out.line("// Transitions of `appear` and `disappear`.");
        for transition in &sheet.transitions {
            let kind = match &transition.kind {
                TransitionKind::Fade => "b::TransitionKind::Fade".to_string(),
                TransitionKind::Grow { edge } => {
                    format!("b::TransitionKind::Grow(b::Edge::{edge:?})")
                }
                TransitionKind::Pop { from } => format!("b::TransitionKind::Pop({})", float(*from)),
                TransitionKind::Slide { edge, distance } => format!(
                    "b::TransitionKind::Slide(b::Edge::{edge:?}, {})",
                    float(*distance)
                ),
                TransitionKind::Move { edge } => {
                    format!("b::TransitionKind::Move(b::Edge::{edge:?})")
                }
            };
            out.line(format!(
                "pub(crate) static {}: b::Transition = b::Transition {{ kind: {kind}, motion: {} }};",
                constant("X", &transition.name),
                self.motion(&transition.motion)
            ));
        }
        out.line("");
        out.line("// Patterns of `style!`.");
        for pattern in &sheet.patterns {
            let bands: Vec<_> = pattern
                .bands
                .iter()
                .map(|band| {
                    format!(
                        "b::Band {{ color: {}, width: {}, opacity: {} }}",
                        some(band.color.as_ref().map(color)),
                        float(band.width),
                        float(band.opacity)
                    )
                })
                .collect();
            out.line(format!(
                "pub(crate) static {}: b::PatternDef = b::PatternDef {{ bands: &[{}], twill: {} }};",
                constant("P", &pattern.name),
                bands.join(", "),
                pattern.twill
            ));
        }
        out.line("");
        out.line("/// Style overrides of `style!`, as this target shows them.");
        out.open("pub(crate) static STYLES: &[b::StyleDef] = &[");
        for resolved in style::used(self.app) {
            out.line(format!("{},", style::declaration(self.app, &resolved)));
        }
        out.close("];");
        out.line("");
        out.line("/// Outlined application `.svg` icons registered as symbolic theme icons.");
        out.open("pub(crate) static APP_ICONS: &[(&str, &str)] = &[");
        for (name, svg) in &self.app_icons {
            out.line(format!("({}, {}),", string(name), string(svg)));
        }
        out.close("];");
        out.line("");
    }

    /// The accent and appearance of `WindowSet`, chosen at run time.
    fn theme(&self, out: &mut Out) {
        let windows = &self.app.windows;
        if windows.accent.is_none()
            && windows.appearance.is_none()
            && windows.palette.is_none()
            && windows.dynamic_color.is_none()
            && windows.icon.is_none()
            && windows.font_family.is_none()
        {
            out.line("theme: None,");
            return;
        }
        let variants = |expr: &Expr| match &expr.ty {
            Type::Enum { name } => self
                .types()
                .enum_def(name)
                .map(|def| {
                    def.variants
                        .iter()
                        .map(|variant| variant.name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let accents: Vec<String> = windows
            .accent
            .as_ref()
            .map(|expr| {
                variants(expr)
                    .iter()
                    .enumerate()
                    .filter_map(|(index, name)| {
                        let accent = self.app.style.accent(name)?;
                        let ColorRef::Fixed { light, dark } = &accent.color else {
                            return None;
                        };
                        Some(format!(
                            "({index}, ({}, {}, {}), ({}, {}, {}))",
                            light.red, light.green, light.blue, dark.red, dark.green, dark.blue
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let appearances: Vec<String> = windows
            .appearance
            .as_ref()
            .map(|expr| {
                variants(expr)
                    .iter()
                    .enumerate()
                    .map(|(index, name)| format!("({index}, {})", string(&name.to_lowercase())))
                    .collect()
            })
            .unwrap_or_default();
        out.open("theme: Some(b::ThemeDef {");
        out.line(format!(
            "accent: {},",
            some(
                windows
                    .accent
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        out.line(format!("accents: &[{}],", accents.join(", ")));
        out.line(format!(
            "palette: {},",
            some(
                windows
                    .palette
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        out.line(format!(
            "dynamic_color: {},",
            some(
                windows
                    .dynamic_color
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        let (fallback_light, fallback_dark) = self
            .app
            .theme
            .brand_seed
            .map(|seed| {
                let rgb = (seed.red, seed.green, seed.blue);
                (rgb, rgb)
            })
            .unwrap_or(((0x35, 0x84, 0xE4), (0x78, 0xAE, 0xED)));
        out.line(format!(
            "fallback_accent: (({}, {}, {}), ({}, {}, {})),",
            fallback_light.0,
            fallback_light.1,
            fallback_light.2,
            fallback_dark.0,
            fallback_dark.1,
            fallback_dark.2,
        ));
        out.line(format!(
            "appearance: {},",
            some(
                windows
                    .appearance
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        out.line(format!("appearances: &[{}],", appearances.join(", ")));
        // Each variant's icon name: the application's own for `Default`,
        // `<bundle id>-<name>` for an alternate icon.
        let icons: Vec<String> = bern_target_api::icon::choices(self.app)
            .iter()
            .enumerate()
            .map(|(index, (_, alternate))| {
                let name = match alternate {
                    Some(name) => format!("{}-{name}", self.app.app.bundle_id),
                    None => self.app.app.bundle_id.clone(),
                };
                format!("({index}, {})", string(&name))
            })
            .collect();
        out.line(format!(
            "icon: {},",
            some(
                windows
                    .icon
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        out.line(format!("icons: &[{}],", icons.join(", ")));
        out.line(format!(
            "font_family: {},",
            some(
                windows
                    .font_family
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.expr(expr)))
            )
        ));
        out.close("}),");
    }

    fn emit_strings(&self, out: &mut Out) {
        out.line("/// Strings of every supported language.");
        out.open("pub(crate) static STRINGS: b::text::StringTable = &[");
        for (language, table) in bern_target_api::texts::tables(self.app) {
            out.open(format!("({}, &[", string(&language)));
            for (key, text) in table {
                out.line(format!("({}, {}),", string(&key), string(&text)));
            }
            out.close("]),");
        }
        out.close("];");
        out.line("");
    }

    fn tree_has_exclusive_window_resources(
        &self,
        node: &bern_ir::Node,
        visited: &mut std::collections::HashSet<String>,
    ) -> bool {
        match node {
            bern_ir::Node::Element(element) => {
                if matches!(
                    element.kind.as_str(),
                    "Video" | "Query" | "WebPage" | "NativeView"
                ) {
                    return true;
                }
                if element
                    .children
                    .iter()
                    .any(|child| self.tree_has_exclusive_window_resources(child, visited))
                {
                    return true;
                }
                if let Some(skeleton) = &element.skeleton
                    && skeleton
                        .iter()
                        .any(|child| self.tree_has_exclusive_window_resources(child, visited))
                {
                    return true;
                }
                false
            }
            bern_ir::Node::Component(reference) => {
                if !visited.insert(reference.component.clone()) {
                    return false;
                }
                self.app
                    .component(&reference.component)
                    .is_some_and(|comp| {
                        self.tree_has_exclusive_window_resources(&comp.body, visited)
                    })
            }
            bern_ir::Node::If(node) => {
                node.branches.iter().any(|(_, body)| {
                    body.iter()
                        .any(|n| self.tree_has_exclusive_window_resources(n, visited))
                }) || node
                    .otherwise
                    .iter()
                    .any(|n| self.tree_has_exclusive_window_resources(n, visited))
            }
            bern_ir::Node::IfLet(node) => {
                node.then
                    .iter()
                    .any(|n| self.tree_has_exclusive_window_resources(n, visited))
                    || node
                        .otherwise
                        .iter()
                        .any(|n| self.tree_has_exclusive_window_resources(n, visited))
            }
            bern_ir::Node::Match(node) => node.arms.iter().any(|arm| {
                arm.body
                    .iter()
                    .any(|n| self.tree_has_exclusive_window_resources(n, visited))
            }),
        }
    }

    fn window_is_reusable(&self, window: &bern_ir::WindowDef) -> bool {
        if window.id == self.app.windows.primary
            || window.attach_to.is_some()
            || window.overlay.is_some()
            || window.multi
            || window.role == WindowRole::Dialog
        {
            return false;
        }
        let is_status_panel = self.app.windows.status_item.as_ref().is_some_and(|item| {
            matches!(
                item.prop("panel"),
                Some(bern_ir::Prop::Window { id }) if id == &window.id
            )
        });
        if is_status_panel {
            return false;
        }
        let has_attached = self
            .app
            .windows
            .windows
            .iter()
            .any(|other| other.attach_to.as_deref() == Some(window.id.as_str()));
        if has_attached {
            return false;
        }
        let mut visited = std::collections::HashSet::new();
        !self.tree_has_exclusive_window_resources(&window.content, &mut visited)
    }

    fn emit_app_fn(&self, out: &mut Out, fingerprint: u64, descriptor: &str) {
        let app = self.app;
        out.line("/// The application, as the runtime sees it.");
        out.open("pub fn app() -> b::AppDef {");
        out.open("b::AppDef {");
        out.line(format!("id: {},", string(&app.app.id)));
        out.line(format!("bundle_id: {},", string(&app.app.bundle_id)));
        out.line("name: \"app.name\",");
        out.line(format!("version: {},", string(&app.app.version)));
        out.line(format!("fingerprint: 0x{fingerprint:016x},"));
        let languages: Vec<_> = app
            .languages
            .supported
            .iter()
            .map(|language| string(language))
            .collect();
        out.line(format!("languages: &[{}],", languages.join(", ")));
        out.line(format!(
            "default_language: {},",
            string(&app.languages.default)
        ));
        out.line("strings: STRINGS,");
        out.line(format!("descriptor: ({descriptor}).clone(),"));
        out.line(format!(
            "types: {},",
            bern_target_api::glue::types_expr(&app.types)
        ));
        out.open("sessions: vec![");
        for session in &app.sessions {
            let fields: Vec<_> = session
                .fields
                .iter()
                .map(|field| {
                    format!(
                        "({}, {}, {})",
                        string(&field.name),
                        bern_target_api::glue::type_expr(&field.ty),
                        literal(&field.initial)
                    )
                })
                .collect();
            out.line(format!(
                "b::SessionDef {{ name: {}, fields: vec![{}] }},",
                string(&session.name),
                fields.join(", ")
            ));
        }
        out.close("],");
        out.open("windows: vec![");
        for window in &app.windows.windows {
            let optional = |value: Option<f64>| some(value.map(float));
            let sessions: Vec<_> = window
                .sessions
                .iter()
                .map(|name| self.session_index(name).to_string())
                .collect();
            let immersive = some(
                window
                    .immersive
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let idle_enabled = some(
                window
                    .idle_enabled
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let keep_screen_on = some(
                window
                    .keep_screen_on
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let always_on_top = some(
                window
                    .always_on_top
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let hide_on_deactivate = some(
                window
                    .hide_on_deactivate
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let snap_to_edges = some(
                window
                    .snap_to_edges
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let has_drag_area = app.window_has_drag_area(&window.id);
            let backdrop = some(
                window
                    .backdrop
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| rt::plain(&{})", self.expr(expr))),
            );
            let appearance = some(
                window
                    .appearance
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| rt::plain(&{})", self.expr(expr))),
            );
            let dynamic_height = some(
                window
                    .dynamic_height
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| rt::as_f64(&{})", self.expr(expr))),
            );
            let shown = some(
                window
                    .shown
                    .as_ref()
                    .map(|expr| format!("|c: &b::Ctx| {}", self.condition(expr))),
            );
            let resizable = match window.resizable {
                WindowResizable::Both => "b::WindowResizable::Both",
                WindowResizable::Horizontal => "b::WindowResizable::Horizontal",
                WindowResizable::Vertical => "b::WindowResizable::Vertical",
                WindowResizable::None => "b::WindowResizable::None",
            };
            let attach_to = some(window.attach_to.as_deref().map(string));
            let attach_edge = match window.attach_edge {
                Some(AttachEdge::Top) => "Some(b::AttachEdge::Top)",
                Some(AttachEdge::Bottom) => "Some(b::AttachEdge::Bottom)",
                None => "None",
            };
            let overlay = window
                .overlay
                .as_deref()
                .map(|id| format!("Some({})", string(id)))
                .unwrap_or_else(|| "None".into());
            let reusable = self.window_is_reusable(window);
            out.line(format!(
                "b::WindowDef {{ id: {}, title: {}, settings: {}, width: {}, height: {}, min_width: {}, min_height: {}, max_width: {}, max_height: {}, resizable: {resizable}, initial_open: {}, sessions: vec![{}], render: w_{}, close: {}, dialog: {}, utility: {}, overlay: {overlay}, unified: {}, borderless: {}, always_on_top: {always_on_top}, skip_taskbar: {}, backdrop: {backdrop}, appearance: {appearance}, dynamic_height: {dynamic_height}, persist_frame: {}, hover_leave_delay: {}, attach_to: {attach_to}, attach_edge: {attach_edge}, attach_gap: {}, attach_inset: {}, pass_through: {}, no_activate: {}, shown: {shown}, idle_after: {}, immersive: {immersive}, idle_enabled: {idle_enabled}, keep_screen_on: {keep_screen_on}, has_drag_area: {has_drag_area}, hide_on_deactivate: {hide_on_deactivate}, snap_to_edges: {snap_to_edges}, multi: {}, reusable: {reusable} }},",
                string(&window.id),
                string(&window.title.key),
                window.role == WindowRole::Settings,
                optional(window.width),
                optional(window.height),
                optional(window.min_width),
                optional(window.min_height),
                optional(window.max_width),
                optional(window.max_height),
                window.initial == WindowInitial::Open && window.attach_to.is_none(),
                sessions.join(", "),
                window.id,
                if window.close.is_some() {
                    format!("Some(close_{})", window.id)
                } else {
                    "None".into()
                },
                window.role == WindowRole::Dialog,
                window.role == WindowRole::Utility,
                window.chrome == WindowChrome::Unified,
                window.chrome == WindowChrome::Borderless,
                window.skip_taskbar,
                window.persist_frame,
                optional(window.hover_leave_delay),
                float(window.attach_gap),
                float(window.attach_inset),
                window.pass_through,
                window.no_activate,
                optional(window.idle_after),
                window.multi,
            ));
        }
        out.close("],");
        out.line(format!("primary: {},", string(&app.windows.primary)));
        let players: Vec<_> = app
            .players
            .iter()
            .map(|player| string(&player.id))
            .collect();
        out.line(format!("players: vec![{}],", players.join(", ")));
        out.line(format!(
            "compact_below: {},",
            some(app.layouts.map(|layouts| float(layouts.compact_below)))
        ));
        out.line(format!(
            "medium_below: {},",
            some(
                app.layouts
                    .and_then(|layouts| layouts.medium_below)
                    .map(float)
            )
        ));
        out.line(format!(
            "expanded_below: {},",
            some(
                app.layouts
                    .and_then(|layouts| layouts.expanded_below)
                    .map(float)
            )
        ));
        let static_brand_seed = if app.windows.dynamic_color.is_some() {
            None
        } else {
            app.theme
                .brand_seed
                .map(|seed| format!("({}, {}, {})", seed.red, seed.green, seed.blue))
        };
        out.line(format!("brand_seed: {},", some(static_brand_seed)));
        out.line("styles: STYLES,");
        out.line("app_icons: APP_ICONS,");
        let text_styles: Vec<String> = app
            .style
            .text_weights
            .iter()
            .map(|style| {
                format!(
                    "({}, {}, {})",
                    string(&style.style),
                    string(&style.weight),
                    some(style.size.map(float))
                )
            })
            .collect();
        out.line(format!("text_styles: &[{}],", text_styles.join(", ")));
        self.theme(out);
        let kinds: Vec<String> = bern_ir::spec::FILE_KIND_EXTENSIONS
            .iter()
            .map(|(kind, extensions)| {
                let extensions: Vec<String> = extensions.iter().map(|ext| string(ext)).collect();
                format!("({}, &[{}])", string(kind), extensions.join(", "))
            })
            .collect();
        out.line(format!("file_kinds: &[{}],", kinds.join(", ")));
        out.line(format!("opens: {},", string(&app.engine_kinds())));
        let types: Vec<String> = crate::glue::opened_types(app)
            .into_iter()
            .filter(|kind| *kind != "inode/directory")
            .map(string)
            .collect();
        out.line(format!("opened_types: &[{}],", types.join(", ")));
        let menus: Vec<String> = app
            .app
            .opens
            .iter()
            .filter(|opens| !opens.menu.is_empty())
            .map(|opens| {
                let mut texts: Vec<_> = opens.menu.iter().collect();
                texts.sort_by_key(|(language, _)| **language != app.languages.default);
                let texts: Vec<String> = texts
                    .iter()
                    .map(|(language, text)| format!("({}, {})", string(language), string(text)))
                    .collect();
                format!("&[{}]", texts.join(", "))
            })
            .collect();
        out.line(format!("file_menus: &[{}],", menus.join(", ")));
        let status_item = app.windows.status_item.as_ref().map(|item| {
            let image: Vec<String> = if item.resource("image").is_some() {
                crate::STATUS_SIDES
                    .iter()
                    .map(|side| format!("({side}, include_bytes!(\"status/{side}.png\"))"))
                    .collect()
            } else {
                Vec::new()
            };
            let shown = item.expr("shown").map_or_else(
                || "None".to_string(),
                |shown| format!("Some(|c: &b::Ctx| {})", self.condition(shown)),
            );
            let source = if let Some(expr) = item.expr("source") {
                format!(
                    "Some(|c: &b::Ctx| b::url(&{}).unwrap_or_default())",
                    self.expr(expr)
                )
            } else if let Some(resource) = item.resource("source") {
                format!("Some(|_: &b::Ctx| {}.to_string())", string(resource))
            } else {
                "None".to_string()
            };
            let template = item.expr("template").map_or_else(
                || "None".to_string(),
                |expr| format!("Some(|c: &b::Ctx| {})", self.condition(expr)),
            );
            let title = item.text("title").map_or_else(
                || "None".to_string(),
                |text| format!("Some(|c: &b::Ctx| {})", self.text(text)),
            );
            let panel = match item.prop("panel") {
                Some(bern_ir::Prop::Window { id }) => format!("Some({})", string(id)),
                _ => "None".to_string(),
            };
            format!(
                "b::StatusItemDef {{ label: {}, menu: status_menu, login_item: {}, shown: {shown}, image: &[{}], source: {source}, template: {template}, title: {title}, panel: {panel} }}",
                self.text_prop(item, "label")
                    .unwrap_or_else(|| "b::str(|_| String::new())".into()),
                item.keyword("login_item") == Some("true"),
                image.join(", ")
            )
        });
        out.line(format!("status_item: {},", some(status_item)));
        out.line(format!(
            "menu_bar: {},",
            if app.windows.menu_bar.is_some() {
                "Some(menu_bar)"
            } else {
                "None"
            }
        ));
        out.close("}");
        out.close("}");
    }

    /// Generate the ejected, multi-module GTK Rust UI tree under `src/ui/`
    /// (`mod.rs`, `styles.rs`, `strings.rs`, `views/*.rs`, `windows/*.rs`,
    /// and copied `native/*`).
    pub fn generate_split(&self, fingerprint: u64, descriptor: &str) -> Vec<(String, String)> {
        let app = self.app;
        let mut files: Vec<(String, String)> = Vec::new();
        let allow_line =
            "#![allow(unused_imports, unused_variables, unused_parens, dead_code, clippy::all)]";

        // styles.rs
        {
            let mut out = Out::default();
            out.line("// Styles, motion tokens, transitions, and patterns.");
            out.line("// Ejected from Bern — edit freely.");
            out.line(allow_line);
            out.line("");
            out.line("use bern_gtk as b;");
            out.line("");
            self.style_tables(&mut out);
            files.push(("styles.rs".into(), out.finish()));
        }

        // strings.rs
        {
            let mut out = Out::default();
            out.line("// Localized string tables.");
            out.line("// Ejected from Bern — edit freely.");
            out.line(allow_line);
            out.line("");
            out.line("use bern_gtk as b;");
            out.line("");
            self.emit_strings(&mut out);
            files.push(("strings.rs".into(), out.finish()));
        }

        // native/mod.rs + native/<symbol>.rs
        let (native_mod, native_impls) = self.native_view_modules_split();
        let has_native = !native_mod.is_empty();
        if has_native {
            files.push(("native/mod.rs".into(), native_mod));
            for (rel, content) in native_impls {
                files.push((rel, content));
            }
        }

        // views/mod.rs + views/<component>.rs
        let view_stems = bern_target_api::eject::unique_stems(
            app.components.iter().map(|c| c.name.as_str()),
            bern_target_api::eject::snake_filename,
        );
        let mut views_mod = Out::default();
        views_mod.line("// UI view components.");
        views_mod.line("// Ejected from Bern — edit freely.");
        views_mod.line("");
        for (component, stem) in app.components.iter().zip(&view_stems) {
            views_mod.line(format!("mod {stem};"));
            views_mod.line(format!("pub(crate) use {stem}::*;"));
            let mut out = Out::default();
            out.line(format!("// View component: {}", component.name));
            out.line("// Ejected from Bern — edit freely.");
            out.line(allow_line);
            out.line("");
            out.line("use super::super::*;");
            out.line("");
            self.component(&mut out, component);
            files.push((format!("views/{stem}.rs"), out.finish()));
        }
        files.push(("views/mod.rs".into(), views_mod.finish()));

        // windows/mod.rs + windows/<window>.rs
        let window_stems = bern_target_api::eject::unique_stems(
            app.windows.windows.iter().map(|w| w.id.as_str()),
            bern_target_api::eject::snake_filename,
        );
        let mut windows_mod = Out::default();
        windows_mod.line("// Application windows.");
        windows_mod.line("// Ejected from Bern — edit freely.");
        windows_mod.line("");
        for (window, stem) in app.windows.windows.iter().zip(&window_stems) {
            windows_mod.line(format!("mod {stem};"));
            windows_mod.line(format!("pub(crate) use {stem}::*;"));
            let mut out = Out::default();
            out.line(format!("// Window: {}", window.id));
            out.line("// Ejected from Bern — edit freely.");
            out.line(allow_line);
            out.line("");
            out.line("use super::super::*;");
            out.line("");
            self.window(&mut out, window);
            files.push((format!("windows/{stem}.rs"), out.finish()));
        }
        files.push(("windows/mod.rs".into(), windows_mod.finish()));

        // ui/mod.rs
        {
            let mut out = Out::default();
            out.line("// Application UI entry point.");
            out.line("// Ejected from Bern — edit freely.");
            out.line(allow_line);
            out.line("");
            out.line("pub(crate) use bern_gtk as b;");
            out.line("pub(crate) use bern_gtk::protocol::Value as V;");
            out.line("pub(crate) use bern_gtk::value as rt;");
            out.line("pub(crate) use std::rc::Rc;");
            out.line("");
            out.line("mod strings;");
            out.line("mod styles;");
            if has_native {
                out.line("mod native;");
            }
            out.line("mod views;");
            out.line("mod windows;");
            out.line("");
            out.line("pub(crate) use strings::*;");
            out.line("pub(crate) use styles::*;");
            if has_native {
                out.line("pub(crate) use native::*;");
            }
            out.line("pub(crate) use views::*;");
            out.line("pub(crate) use windows::*;");
            out.line("");
            self.status_menu(&mut out);
            self.menu_bar(&mut out);
            self.emit_app_fn(&mut out, fingerprint, descriptor);
            files.push(("mod.rs".into(), out.finish()));
        }

        files
    }

    /// The application's `ui.rs`.
    pub fn generate(&self, fingerprint: u64, descriptor: &str) -> String {
        let app = self.app;
        let mut out = Out::default();
        out.line("// Generated by Bern from the Rust declarations. Do not edit.");
        out.line(
            "#![allow(unused_imports, unused_variables, unused_parens, dead_code, clippy::all)]",
        );
        out.line("");
        out.line("use bern_gtk as b;");
        out.line("use bern_gtk::protocol::Value as V;");
        out.line("use bern_gtk::value as rt;");
        out.line("use std::rc::Rc;");
        out.line("");
        self.style_tables(&mut out);
        self.native_view_modules(&mut out);
        out.line("// Components.");
        for component in &app.components {
            self.component(&mut out, component);
        }
        out.line("// Windows.");
        for window in &app.windows.windows {
            self.window(&mut out, window);
        }
        self.status_menu(&mut out);
        self.menu_bar(&mut out);
        self.emit_strings(&mut out);
        self.emit_app_fn(&mut out, fingerprint, descriptor);
        out.finish()
    }

    /// `status_menu`: the application's items of the status item's menu,
    /// added at once each time the menu is built; branches and rows are
    /// Rust control flow.
    fn status_menu(&self, out: &mut Out) {
        let Some(item) = &self.app.windows.status_item else {
            return;
        };
        out.line("/// The application's items of the status item's menu.");
        out.open("fn status_menu(c: &b::Ctx, m: &mut b::StatusMenu) {");
        self.status_nodes(out, &item.children);
        out.close("}");
        out.line("");
    }

    /// `menu_bar`: the application's menus in the window's native
    /// `gtk::PopoverMenuBar`, rebuilt reactively when state or language changes.
    fn menu_bar(&self, out: &mut Out) {
        let Some(bar) = &self.app.windows.menu_bar else {
            return;
        };
        let previous = std::mem::replace(&mut *self.current_scope.borrow_mut(), "menu_bar".into());
        out.line("/// The application's menus in the window's native menu bar.");
        out.open("fn menu_bar(c: &b::Ctx, m: &mut b::MenuBarBuilder) {");
        for node in &bar.children {
            let bern_ir::Node::Element(menu) = node else {
                continue;
            };
            if menu.kind != "CommandMenu" {
                continue;
            }
            let role = some(menu.keyword("role").map(string));
            let label = menu
                .text("label")
                .map(|text| self.text(text))
                .unwrap_or_else(|| "String::new()".into());
            out.open(format!("m.menu({role}, {label}, |m| {{"));
            self.menu_bar_nodes(out, &menu.children);
            out.close("});");
        }
        out.close("}");
        out.line("");
        *self.current_scope.borrow_mut() = previous;
    }

    fn menu_bar_nodes(&self, out: &mut Out, nodes: &[bern_ir::Node]) {
        use bern_ir::{Node, Prop};
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "CommandItem" => {
                        let id = self.id(element);
                        let label = element
                            .text("label")
                            .map(|text| self.text(text))
                            .unwrap_or_else(|| "String::new()".into());
                        let shortcut = match element.prop("shortcut") {
                            Some(Prop::Keyword { value }) => {
                                format!("Some({}.into())", string(value))
                            }
                            Some(Prop::Expr { expr }) => {
                                format!("Some(rt::as_text(&{}))", self.expr(expr))
                            }
                            _ => "None".into(),
                        };
                        let enabled = element
                            .expr("enabled")
                            .map(|expr| self.condition(expr))
                            .unwrap_or_else(|| "true".into());
                        let checked =
                            some(element.expr("checked").map(|expr| self.condition(expr)));
                        out.line(format!(
                            "m.item(c, {id}, {label}, {shortcut}, {enabled}, {checked}, {}, {}, {});",
                            self.pick(element),
                            some(self.field(element, "paste")),
                            self.action(element),
                        ));
                    }
                    "CommandMenu" => {
                        out.open(format!(
                            "m.sub({}, |m| {{",
                            element
                                .text("label")
                                .map(|text| self.text(text))
                                .unwrap_or_else(|| "String::new()".into())
                        ));
                        self.menu_bar_nodes(out, &element.children);
                        out.close("});");
                    }
                    "Divider" => out.line("m.divider();"),
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!("for row in rt::as_list({}) {{", self.expr(items)));
                        out.line(format!(
                            "let c = &c.with_local({}, Rc::new(move || row.clone()));",
                            string(&template.var)
                        ));
                        self.menu_bar_nodes(out, &element.children);
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if {} {{", self.condition(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {} {{", self.condition(condition)));
                        }
                        self.menu_bar_nodes(out, body);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open(format!(
                        "if let Some(value) = rt::some({}) {{",
                        self.expr(&node.value)
                    ));
                    out.line(format!(
                        "let c = &c.with_local({}, Rc::new(move || value.clone()));",
                        string(&node.var)
                    ));
                    self.menu_bar_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.menu_bar_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::Match(node) => {
                    out.open("{");
                    out.line(format!("let value = {};", self.expr(&node.value)));
                    out.line("let tag = rt::tag(&value);");
                    let arms = node
                        .arms
                        .iter()
                        .filter(|arm| arm.variant.is_some())
                        .chain(node.arms.iter().filter(|arm| arm.variant.is_none()));
                    for (index, arm) in arms.enumerate() {
                        let test = match arm.variant {
                            Some(variant) => format!("tag == Some({variant})"),
                            None => "true".into(),
                        };
                        if index == 0 {
                            out.open(format!("if {test} {{"));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {test} {{"));
                        }
                        for binding in &arm.bindings {
                            out.line(format!(
                                "let c = &c.with_local({}, {{ let value = value.clone(); Rc::new(move || rt::payload(value.clone(), {})) }});",
                                string(&binding.name),
                                binding.field
                            ));
                        }
                        self.menu_bar_nodes(out, &arm.body);
                    }
                    if !node.arms.is_empty() {
                        out.close("}");
                    }
                    out.close("}");
                }
                Node::Component(_) => {}
            }
        }
    }

    fn status_nodes(&self, out: &mut Out, nodes: &[bern_ir::Node]) {
        use bern_ir::Node;
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "CommandItem" => {
                        let label = element
                            .text("label")
                            .map(|text| self.text(text))
                            .unwrap_or_else(|| "String::new()".into());
                        let enabled = element
                            .expr("enabled")
                            .map(|expr| self.condition(expr))
                            .unwrap_or_else(|| "true".into());
                        let checked =
                            some(element.expr("checked").map(|expr| self.condition(expr)));
                        out.line(format!(
                            "m.item(c, {label}, {enabled}, {checked}, {});",
                            self.action(element)
                        ));
                    }
                    "CommandMenu" => {
                        out.open(format!(
                            "m.sub({}, |m| {{",
                            element
                                .text("label")
                                .map(|text| self.text(text))
                                .unwrap_or_else(|| "String::new()".into())
                        ));
                        self.status_nodes(out, &element.children);
                        out.close("});");
                    }
                    "Divider" => out.line("m.divider();"),
                    "ForEach" => {
                        let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        else {
                            continue;
                        };
                        out.open(format!("for row in rt::as_list({}) {{", self.expr(items)));
                        out.line(format!(
                            "let c = &c.with_local({}, Rc::new(move || row.clone()));",
                            string(&template.var)
                        ));
                        self.status_nodes(out, &element.children);
                        out.close("}");
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index == 0 {
                            out.open(format!("if {} {{", self.condition(condition)));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {} {{", self.condition(condition)));
                        }
                        self.status_nodes(out, body);
                    }
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.status_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::IfLet(node) => {
                    out.open(format!(
                        "if let Some(value) = rt::some({}) {{",
                        self.expr(&node.value)
                    ));
                    out.line(format!(
                        "let c = &c.with_local({}, Rc::new(move || value.clone()));",
                        string(&node.var)
                    ));
                    self.status_nodes(out, &node.then);
                    if !node.otherwise.is_empty() {
                        out.indent -= 1;
                        out.open("} else {");
                        self.status_nodes(out, &node.otherwise);
                    }
                    out.close("}");
                }
                Node::Match(node) => {
                    out.open("{");
                    out.line(format!("let value = {};", self.expr(&node.value)));
                    out.line("let tag = rt::tag(&value);");
                    // Arms of a variant first, then the wildcard, as the
                    // runtime's `match` chooses.
                    let arms = node
                        .arms
                        .iter()
                        .filter(|arm| arm.variant.is_some())
                        .chain(node.arms.iter().filter(|arm| arm.variant.is_none()));
                    for (index, arm) in arms.enumerate() {
                        let test = match arm.variant {
                            Some(variant) => format!("tag == Some({variant})"),
                            None => "true".into(),
                        };
                        if index == 0 {
                            out.open(format!("if {test} {{"));
                        } else {
                            out.indent -= 1;
                            out.open(format!("}} else if {test} {{"));
                        }
                        for binding in &arm.bindings {
                            out.line(format!(
                                "let c = &c.with_local({}, {{ let value = value.clone(); Rc::new(move || rt::payload(value.clone(), {})) }});",
                                string(&binding.name),
                                binding.field
                            ));
                        }
                        self.status_nodes(out, &arm.body);
                    }
                    if !node.arms.is_empty() {
                        out.close("}");
                    }
                    out.close("}");
                }
                Node::Component(_) => {}
            }
        }
    }
}
