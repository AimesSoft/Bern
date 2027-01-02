//! Rust source of a GPUI application's interface: one function per
//! component and per window that builds its elements from `bern-gpui`, run
//! again on every render, and the [`AppDef`](bern_gpui::AppDef) the
//! runtime starts from.
//!
//! Control flow is Rust's own: `if`, `if let`, `match` and the rows of a
//! `ForEach` push the elements they show onto their container's list.
//! The generator realizes only what this target lists; everything else is
//! reported where it is declared, so a build never shows a placeholder in
//! its place.

mod motion;
#[path = "rust_native.rs"]
mod native;

use bern_ir::style::{ColorRef, ControlSize, StyleEffect, StyleState};
use bern_ir::{
    Action, Application, BinaryOp, Binding, ComponentArg, ComponentDef, Element, Expr, ExprKind,
    Node, ParamKind, Prop, SessionOp, SourceLocation, Text, WindowChrome, WindowDef, WindowInitial,
    WindowResizable, WindowRole,
};
use bern_protocol::{Type, Value};
use bern_target_api::Diagnostic;
use bern_target_api::glue::value_expr;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// Properties every element may carry: the entry of a feature contract,
/// the light or dark appearance of its content, and the motion
/// properties, which this target shows without motion (the shared check
/// warns of each).
const COMMON: &[&str] = &[
    "feature",
    "appearance",
    "tint",
    "glass",
    "appear",
    "appear_delay",
    "disappear",
    "reflow",
    "hero",
    "hero_key",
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
    "stagger",
    "idle_area",
    "cursor_hidden",
    // Drawn by the runtime's filters: GPUI blurs and lights nothing itself.
    "blur",
    "opacity",
    "glow",
    "glow_opacity",
    // Where a child stands on a `Rail`.
    "at",
    "from",
    "to",
    "reveal",
    "skeleton",
    "skeleton_count",
];

/// The components this target builds, each with the properties it shows;
/// `id` is a control's identity.
pub const COMPONENTS: &[(&str, &[&str])] = &[
    (
        "Column",
        &[
            "gap",
            "padding",
            "padding_x",
            "padding_y",
            "width",
            "max_width",
            "height",
            "align",
            "variant",
        ],
    ),
    (
        "Row",
        &[
            "gap",
            "padding",
            "padding_x",
            "padding_y",
            "width",
            "max_width",
            "height",
            "align",
            "variant",
            "lazy",
        ],
    ),
    ("Flow", &["gap", "align"]),
    (
        "Grid",
        &[
            "min_width",
            "gap",
            "row_gap",
            "padding",
            "padding_x",
            "padding_y",
            "cell_ratio",
            "cell_extra",
            "masonry",
            // Set by `bern_ir::lower_lists` on a list from a column.
            "align",
        ],
    ),
    (
        "Stack",
        &[
            "variant",
            "enabled",
            "align",
            "width",
            "height",
            "under_bars",
        ],
    ),
    (
        "ScrollView",
        &[
            "axis",
            "indicators",
            "snap",
            "position",
            "arrival",
            "open_at",
            "open_center",
            "anchor",
            "browsing",
            "page",
            "wheel",
            "drag_scroll",
            "restore_key",
            "scroll_to",
            "scroll_key",
            "clip",
        ],
    ),
    ("Spacer", &[]),
    ("Divider", &[]),
    ("WindowButtons", &["edge"]),
    (
        "Text",
        &[
            "content",
            "ruby",
            "style",
            "emphasis",
            "lines",
            "font_size",
            "color",
            "line_height",
            "markdown",
            "mark",
            "bold",
            "selectable",
            "streaming",
            "effect",
            "font_family",
            "align",
            "lit",
            "lit_path",
            "lit_clock",
            "lit_since",
        ],
    ),
    (
        "Label",
        &["title", "icon", "style", "color", "font_size", "display"],
    ),
    (
        "Svg",
        &[
            "source",
            "static_source",
            "width",
            "height",
            "label",
            "fit",
            "playing",
            "speed",
            "restart",
            "interactive",
            "data",
            "external_links",
        ],
    ),
    (
        "Image",
        &[
            "source",
            "dark_source",
            "label",
            "width",
            "height",
            "corner",
            "fit",
            "rendering",
            "saturation",
            "aspect",
        ],
    ),
    (
        "Progress",
        &["value", "total", "label", "style", "width", "stroke_width"],
    ),
    (
        "Button",
        &[
            "id",
            "label",
            "icon",
            "role",
            "prominence",
            "cursor",
            "enabled",
            "width",
            "pick",
            "save",
            "suggested_name",
            "files",
            "paste",
            "shortcut",
            "shape",
            "height",
            "variant",
            "clears",
            "default_focus",
            "window_drag",
            "repeat",
            "repeat_delay",
            "repeat_interval",
        ],
    ),
    (
        "IconButton",
        &[
            "id",
            "icon",
            "label",
            "enabled",
            "pick",
            "save",
            "suggested_name",
            "files",
            "paste",
            "prominence",
            "color",
            "height",
            "font_size",
            "icon_progress",
            "badge_icon",
            "badge_visible",
            "variant",
            "shortcut",
            "default_focus",
            "repeat",
            "repeat_delay",
            "repeat_interval",
        ],
    ),
    (
        "Switch",
        &[
            "id",
            "label",
            "value",
            "checked",
            "style",
            "label_hidden",
            "shape",
            "height",
            "icon",
            "variant",
            "shortcut",
            "login_item",
        ],
    ),
    (
        "Picker",
        &[
            "id",
            "label",
            "value",
            "selected",
            "items",
            "key",
            "item_label",
            "prompt",
            "label_hidden",
            "style",
            "shape",
            "height",
        ],
    ),
    ("LanguagePicker", &["id", "label", "label_hidden"]),
    (
        "TextInput",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "prompt",
            "kind",
            "submit",
            "clear_key",
            "auto_focus",
        ],
    ),
    (
        "PopoverButton",
        &[
            "id",
            "label",
            "icon",
            "presented",
            "open",
            "panel_appearance",
            "prominence",
            "font_size",
            "shape",
            "height",
            "placement",
            "shortcut",
        ],
    ),
    ("Modal", &["width", "height", "cover", "from"]),
    (
        "Form",
        &[
            "gap",
            "title",
            "variant",
            "row_height",
            "padding_x",
            "padding_y",
        ],
    ),
    (
        "Section",
        &["title", "footer", "style", "padding_x", "padding_y"],
    ),
    ("Tabs", &["id", "selection", "fallback", "bar"]),
    ("Tab", &["value", "label", "icon", "display"]),
    ("TabAccessory", &["shown"]),
    ("Drop", &["id", "label", "value", "files", "over", "opens"]),
    ("Adaptive", &["id"]),
    ("Layout", &["size"]),
    ("ForEach", &["items", "key"]),
    ("List", &["items", "key"]),
    ("Table", &["id", "label", "items", "key", "selection"]),
    ("TableColumn", &["title", "width", "sorted", "descending"]),
    ("TableMenu", &[]),
    ("Inspector", &["presented", "width"]),
    (
        "Marquee",
        &[
            "duration",
            "phase",
            "paused",
            "opacity",
            "mode",
            "align",
            "reset_key",
        ],
    ),
    (
        "Skeleton",
        &[
            "width",
            "height",
            "fraction",
            "max_width",
            "aspect",
            "corner",
            "shape",
            "tone",
            "opacity",
            "pulse",
        ],
    ),
    (
        "Query",
        &[
            "id",
            "query",
            "presented",
            "loading",
            "loading_style",
            "empty",
            "failed",
            "icon",
        ],
    ),
    ("QueryStatusHeader", &[]),
    ("Toolbar", &[]),
    (
        "Video",
        &[
            "id", "source", "player", "label", "controls", "fit", "sizing", "corner",
        ],
    ),
    ("FocusRegion", &[]),
    ("WindowDragArea", &[]),
    ("Pinch", &["id", "label", "value", "min", "max"]),
    (
        "Swipe",
        &[
            "id",
            "label",
            "value",
            "min",
            "max",
            "axis",
            "distance",
            "track",
            "continuous",
            "active",
        ],
    ),
    ("ScreenBrightness", &["value", "available"]),
    ("DoubleTap", &[]),
    ("WheelUp", &[]),
    ("WheelDown", &[]),
    ("Hover", &["delay", "hovered"]),
    ("OnCommit", &[]),
    (
        "NativeView",
        &[
            "id", "label", "swiftui", "winui3", "compose", "gtk", "qt", "gpui", "web",
        ],
    ),
    ("NativeValue", &["name", "value"]),
    ("NativeText", &["name", "content"]),
    ("NativeDraft", &["name", "value"]),
    ("NativeAction", &["id", "label", "enabled", "feature"]),
    (
        "NativeNumber",
        &[
            "id", "label", "current", "min", "max", "step", "enabled", "feature",
        ],
    ),
    (
        "NativeBool",
        &["id", "label", "checked", "enabled", "feature"],
    ),
    (
        "NativeInput",
        &["id", "label", "current", "enabled", "feature"],
    ),
    ("Fallback", &[]),
    (
        "SplitButton",
        &[
            "id",
            "label",
            "value",
            "checked",
            "icon",
            "shape",
            "height",
            "more_label",
            "shortcut",
        ],
    ),
    (
        "PreviewList",
        &["items", "key", "item_height", "gap", "more_height"],
    ),
    (
        "Accordion",
        &[
            "count",
            "selected",
            "collapsed_width",
            "height",
            "gap",
            "corner",
        ],
    ),
    (
        "Search",
        &[
            "id",
            "value",
            "prompt",
            "shortcut",
            "style",
            "display",
            "panel_prompt",
            "width",
            "height",
            "font_size",
            "suggest",
            "auto_focus",
        ],
    ),
    (
        "SearchItem",
        &[
            "id",
            "label",
            "icon",
            "detail",
            "hint",
            "navigation",
            "pick",
            "files",
        ],
    ),
    ("Slot", &["id"]),
    ("Canvas", &["width", "height", "label", "bleed"]),
    (
        "Shape",
        &[
            "kind",
            "x",
            "y",
            "width",
            "height",
            "corner",
            "fill",
            "fill_from",
            "fade",
            "stroke",
            "stroke_width",
            "dash",
            "dash_gap",
            "opacity",
        ],
    ),
    (
        "Series",
        &[
            "values",
            "kind",
            "max",
            "fill",
            "stroke",
            "stroke_width",
            "opacity",
        ],
    ),
    ("Pattern", &["name", "opacity"]),
    (
        "Menu",
        &[
            "id",
            "label",
            "hide_disabled",
            "icon",
            "style",
            "shape",
            "height",
            "bold",
            "placement",
        ],
    ),
    (
        "MenuItem",
        &[
            "id",
            "label",
            "icon",
            "role",
            "checked",
            "enabled",
            "shortcut",
            "pick",
            "save",
            "suggested_name",
            "files",
            "paste",
        ],
    ),
    ("PickerOption", &["value", "label"]),
    ("MenuBar", &[]),
    ("CommandMenu", &["label", "role"]),
    (
        "CommandItem",
        &[
            "id",
            "label",
            "shortcut",
            "enabled",
            "checked",
            "pick",
            "save",
            "suggested_name",
            "files",
            "paste",
        ],
    ),
    ("ControlGroup", &["label", "height"]),
    (
        "Slider",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "continuous",
            "min",
            "max",
            "step",
            "min_icon",
            "max_icon",
            "tint",
            "hover",
            "axis",
        ],
    ),
    (
        "ColorPicker",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "width",
            "height",
            "corner",
            "feature",
        ],
    ),
    (
        "Shortcut",
        &["key", "enabled", "quiet", "hold", "hold_after"],
    ),
    (
        "ShortcutInput",
        &[
            "id",
            "label",
            "label_hidden",
            "current",
            "prompt",
            "empty",
            "enabled",
        ],
    ),
    ("Toast", &["content", "icon", "key", "duration"]),
    ("Timer", &["interval", "enabled"]),
    ("Watch", &["value"]),
    ("ScaleBox", &["width", "height"]),
    ("Positioned", &["x", "y", "width", "height", "bleed"]),
    ("Rail", &["axis", "anchor", "overhang"]),
    ("Navigation", &["path", "reset", "id"]),
    ("NavLink", &["id", "route"]),
    ("Destination", &[]),
    ("SplitView", &[]),
    (
        "Sidebar",
        &[
            "selection",
            "collapsed",
            "width",
            "id",
            "fallback",
            "persist_width",
        ],
    ),
    (
        "SidebarItem",
        &["value", "label", "icon", "badge", "variant"],
    ),
    ("SidebarHeader", &["role"]),
    ("SidebarFooter", &[]),
    ("Detail", &["titled"]),
    ("DetailFooter", &[]),
    (
        "Tooltip",
        &["content", "keys", "placement", "detail", "detail_delay"],
    ),
    (
        "Banner",
        &[
            "id",
            "severity",
            "title",
            "content",
            "icon",
            "dismiss_label",
        ],
    ),
    ("Disclosure", &["id", "label", "icon", "expanded", "open"]),
    (
        "NumberInput",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "min",
            "max",
            "step",
            "precision",
            "enabled",
        ],
    ),
    ("Alert", &["title", "message"]),
    ("AlertAction", &["id", "label", "role", "enabled"]),
    (
        "DatePicker",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "min",
            "max",
            "enabled",
        ],
    ),
    (
        "TimePicker",
        &[
            "id",
            "label",
            "label_hidden",
            "value",
            "current",
            "min",
            "max",
            "step",
            "enabled",
        ],
    ),
    ("EmptyState", &["title", "message", "icon"]),
    ("Badge", &["content", "tone", "icon"]),
    ("Avatar", &["label", "source", "size", "shape"]),
    (
        "TreeView",
        &[
            "id",
            "label",
            "items",
            "key",
            "parent",
            "selection",
            "expanded",
        ],
    ),
    (
        "SplitPane",
        &["id", "axis", "ratio", "min_first", "min_second"],
    ),
    (
        "Reorderable",
        &[
            "id",
            "label",
            "items",
            "key",
            "move_from",
            "move_to",
            "move_buttons",
        ],
    ),
    ("BottomSheet", &["detents", "drag_indicator"]),
    ("Refreshable", &["id", "refreshing"]),
    (
        "StatusItem",
        &["label", "icon", "image", "login_item", "shown"],
    ),
    (
        "WebPage",
        &[
            "url",
            "cookies_file",
            "cookie_domain",
            "user_agent",
            "content_mode",
            "close_on",
            "init_script",
            "label",
        ],
    ),
];

/// The names [`COMPONENTS`] lists, with the window catalog's.
pub const COMPONENT_NAMES: &[&str] = &[
    "WindowSet",
    "Window",
    "Column",
    "Row",
    "Flow",
    "Grid",
    "Stack",
    "ScrollView",
    "Spacer",
    "Divider",
    "WindowButtons",
    "Text",
    "Label",
    "Svg",
    "Image",
    "Skeleton",
    "Progress",
    "Button",
    "IconButton",
    "Switch",
    "Picker",
    "LanguagePicker",
    "TextInput",
    "PopoverButton",
    "Modal",
    "Form",
    "Section",
    "Tabs",
    "Tab",
    "TabAccessory",
    "Drop",
    "Adaptive",
    "Layout",
    "ForEach",
    "List",
    "Table",
    "TableColumn",
    "TableMenu",
    "Inspector",
    "Marquee",
    "Query",
    "QueryStatusHeader",
    "Toolbar",
    "Video",
    "NativeView",
    "NativeValue",
    "NativeText",
    "NativeDraft",
    "NativeAction",
    "NativeNumber",
    "NativeBool",
    "NativeInput",
    "Fallback",
    "Search",
    "SearchItem",
    "FocusRegion",
    "WindowDragArea",
    "Pinch",
    "Swipe",
    "ScreenBrightness",
    "DoubleTap",
    "WheelUp",
    "WheelDown",
    "Hover",
    "OnCommit",
    "SplitButton",
    "PreviewList",
    "Accordion",
    "Slot",
    "Pages",
    "PageContent",
    "Canvas",
    "Shape",
    "Series",
    "Pattern",
    "Menu",
    "MenuItem",
    "MenuBar",
    "CommandMenu",
    "CommandItem",
    "PickerOption",
    "ControlGroup",
    "Slider",
    "ColorPicker",
    "Shortcut",
    "ShortcutInput",
    "Toast",
    "Timer",
    "Watch",
    "ScaleBox",
    "Positioned",
    "Rail",
    "Navigation",
    "NavLink",
    "Destination",
    "SplitView",
    "Sidebar",
    "SidebarItem",
    "SidebarHeader",
    "SidebarFooter",
    "ContextMenu",
    "Detail",
    "DetailFooter",
    "Tooltip",
    "Banner",
    "Disclosure",
    "NumberInput",
    "Alert",
    "AlertAction",
    "DatePicker",
    "TimePicker",
    "EmptyState",
    "Badge",
    "Avatar",
    "TreeView",
    "SplitPane",
    "Reorderable",
    "BottomSheet",
    "Refreshable",
    "StatusItem",
    "WebPage",
];

/// Icons the runtime draws itself, whatever the application declares.
const RUNTIME_ICONS: &[&str] = &[
    "arrow.clockwise",
    "calendar",
    "checkmark",
    "checkmark.circle",
    "chevron.down",
    "chevron.left",
    "chevron.right",
    "chevron.up",
    "chevron.up.chevron.down",
    "exclamationmark.triangle",
    "info.circle",
    "magnifyingglass",
    "minus",
    "pause.fill",
    "play.fill",
    "plus",
    "speaker.slash.fill",
    "speaker.wave.3.fill",
    "tray",
    "xmark",
    "xmark.circle.fill",
];

fn string(text: &str) -> String {
    format!("{text:?}")
}

fn float(value: f64) -> String {
    format!("{:?}", value as f32)
}

fn infer_precision(precision: Option<f64>, step: Option<f64>, is_int: bool) -> u32 {
    if let Some(p) = precision {
        return p.round().clamp(0.0, 6.0) as u32;
    }
    if is_int {
        return 0;
    }
    if let Some(s) = step {
        let formatted = format!("{s:.4}");
        let trimmed = formatted.trim_end_matches('0');
        if let Some((_, frac)) = trimmed.split_once('.') {
            return (frac.len() as u32).min(4);
        }
    }
    0
}

/// The direction a container lays its children out in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Axis {
    Column,
    Row,
}

/// Whether a node takes the space it is given, across and down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Greed {
    width: bool,
    height: bool,
}

impl Greed {
    fn or(self, other: Greed) -> Greed {
        Greed {
            width: self.width || other.width,
            height: self.height || other.height,
        }
    }

    /// Whether it takes the space along `axis`.
    fn along(self, axis: Axis) -> bool {
        match axis {
            Axis::Column => self.height,
            Axis::Row => self.width,
        }
    }

    /// How an element taking this space grows in a container of `axis`;
    /// with `keep`, from its own length.
    fn grow(self, axis: Axis, keep: bool) -> String {
        let (flex, width, height) = match axis {
            Axis::Column => (self.height, self.width, false),
            Axis::Row => (self.width, false, self.height),
        };
        format!("b::Grow {{ flex: {flex}, width: {width}, height: {height}, keep: {keep} }}")
    }
}

pub struct Generator<'a> {
    app: &'a Application,
    /// The platform whose `style!` rules apply.
    platform: &'a str,
    /// The UI variant identifier (`"gpui"` or `"gpui-md3e"`).
    ui: &'static str,
    project_dir: Option<&'a std::path::Path>,
    current_scope: RefCell<String>,
    diagnostics: RefCell<Vec<Diagnostic>>,
    icons: RefCell<BTreeSet<String>>,
    /// The corners of its container each child lies on (bits for top-left,
    /// top-right, bottom-right and bottom-left), by the address of its node.
    corners: RefCell<std::collections::HashMap<usize, u8>>,
    /// The next element or component is built as it leaves.
    leaving: std::cell::Cell<bool>,
    /// Conditions numbered so far, for their names.
    conditions: std::cell::Cell<usize>,
    /// The spring the children of the container being built slide with
    /// (`reflow`), for its children to take; and that of the children
    /// being pushed.
    reflow_next: RefCell<Option<String>>,
    reflow_now: RefCell<Option<String>>,
    /// The children being pushed are the layers of a `Stack` or `Modal`.
    layers: std::cell::Cell<bool>,
    /// The children being pushed stand beside a `Spacer` of their container.
    spacer: std::cell::Cell<bool>,
}

/// How a container places its children, for the corners they lie on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Along {
    /// Not on its corners: scrolled, wrapped, in cells.
    None,
    Column,
    Row,
    /// All on top of each other, each on every corner.
    Layers,
}

impl<'a> Generator<'a> {
    pub fn new(app: &'a Application, platform: &'a str) -> Self {
        Self {
            app,
            platform,
            ui: "gpui",
            project_dir: None,
            current_scope: RefCell::new(String::new()),
            diagnostics: RefCell::new(Vec::new()),
            icons: RefCell::new(RUNTIME_ICONS.iter().map(|icon| icon.to_string()).collect()),
            corners: RefCell::new(std::collections::HashMap::new()),
            leaving: std::cell::Cell::new(false),
            conditions: std::cell::Cell::new(0),
            reflow_next: RefCell::new(None),
            reflow_now: RefCell::new(None),
            layers: std::cell::Cell::new(false),
            spacer: std::cell::Cell::new(false),
        }
    }

    pub fn with_project_dir(
        app: &'a Application,
        platform: &'a str,
        project_dir: &'a std::path::Path,
    ) -> Self {
        let mut generator = Self::new(app, platform);
        generator.project_dir = Some(project_dir);
        generator
    }

    pub fn with_ui(mut self, ui: &'static str) -> Self {
        self.ui = ui;
        self
    }

    fn unsupported(&self, what: String, at: Option<&SourceLocation>) {
        let diagnostic = Diagnostic::error(format!("the GPUI target does not show {what} yet"));
        self.diagnostics.borrow_mut().push(match at {
            Some(source) => diagnostic.at(source.clone()),
            None => diagnostic,
        });
    }

    /// What the generated source would leave out.
    pub fn check(&self) -> Vec<Diagnostic> {
        self.generate(0, "descriptor");
        self.diagnostics.take()
    }

    /// Generate the ejected, multi-module GPUI Rust UI tree under `src/ui/`
    /// (`mod.rs`, `styles.rs`, `strings.rs`, `views/*.rs`, `windows/*.rs`,
    /// and copied `native/*`).
    pub fn generate_split(&self, fingerprint: u64, descriptor: &str) -> Vec<(String, String)> {
        let app = self.app;
        let mut files: Vec<(String, String)> = Vec::new();
        let allow_line = "#![allow(unused_imports, unused_variables, unused_mut, unused_parens, unused_braces, dead_code, clippy::all)]";

        // strings.rs
        {
            let mut out = String::new();
            out.push_str("// Localized string tables.\n// Ejected from Bern — edit freely.\n");
            out.push_str(allow_line);
            out.push_str("\n\nuse bern_gpui as b;\n\n");
            out.push_str("/// Strings of every supported language.\npub(crate) static STRINGS: b::text::StringTable = &[\n");
            for (language, table) in bern_target_api::texts::tables(app) {
                out.push_str(&format!("    ({}, &[\n", string(&language)));
                for (key, text) in table {
                    out.push_str(&format!("        ({}, {}),\n", string(&key), string(&text)));
                }
                out.push_str("    ]),\n");
            }
            out.push_str("];\n");
            files.push(("strings.rs".into(), out));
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
        let mut views_mod =
            String::from("// UI view components.\n// Ejected from Bern — edit freely.\n\n");
        for (component, stem) in app.components.iter().zip(&view_stems) {
            views_mod.push_str(&format!("mod {stem};\npub(crate) use {stem}::*;\n"));
            let mut out = format!(
                "// View component: {}\n// Ejected from Bern — edit freely.\n{allow_line}\n\nuse super::super::*;\n\n",
                component.name
            );
            out.push_str(&self.component(component));
            files.push((format!("views/{stem}.rs"), out));
        }
        files.push(("views/mod.rs".into(), views_mod));

        // windows/mod.rs + windows/<window>.rs
        let window_stems = bern_target_api::eject::unique_stems(
            app.windows.windows.iter().map(|w| w.id.as_str()),
            bern_target_api::eject::snake_filename,
        );
        let mut windows_mod =
            String::from("// Application windows.\n// Ejected from Bern — edit freely.\n\n");
        for (window, stem) in app.windows.windows.iter().zip(&window_stems) {
            windows_mod.push_str(&format!("mod {stem};\npub(crate) use {stem}::*;\n"));
            let mut out = format!(
                "// Window: {}\n// Ejected from Bern — edit freely.\n{allow_line}\n\nuse super::super::*;\n\n",
                window.id
            );
            out.push_str(&self.window_content(window));
            files.push((format!("windows/{stem}.rs"), out));
        }
        files.push(("windows/mod.rs".into(), windows_mod));

        // ui/mod.rs
        {
            let mut out = format!(
                "// Application UI entry point.\n// Ejected from Bern — edit freely.\n{allow_line}\n\n"
            );
            out.push_str("pub(crate) use bern_gpui as b;\n");
            out.push_str("pub(crate) use bern_gpui::protocol::Value as V;\n");
            out.push_str("pub(crate) use bern_gpui::value as rt;\n\n");
            out.push_str("mod strings;\nmod styles;\n");
            if has_native {
                out.push_str("mod native;\n");
            }
            out.push_str("mod views;\nmod windows;\n\n");
            out.push_str("pub(crate) use strings::*;\npub(crate) use styles::*;\n");
            if has_native {
                out.push_str("pub(crate) use native::*;\n");
            }
            out.push_str("pub(crate) use views::*;\npub(crate) use windows::*;\n\n");
            out.push_str(&self.window_theme());
            out.push('\n');
            out.push_str(&self.menu_bar());
            out.push('\n');
            out.push_str(&self.status_menu());
            out.push('\n');
            out.push_str(&self.app_def(fingerprint, descriptor));
            self.window_catalog();
            files.push(("mod.rs".into(), out));
        }

        // styles.rs — emitted after views, windows, and menus so `self.icons`
        // contains every built-in and custom `.svg` icon referenced anywhere.
        {
            let mut out = String::new();
            out.push_str(
                "// Styles, motion tokens, and icon table.\n// Ejected from Bern — edit freely.\n",
            );
            out.push_str(allow_line);
            out.push_str("\n\nuse bern_gpui as b;\n\n");
            out.push_str(&self.motion_tables());
            out.push('\n');
            out.push_str(&self.styles());
            out.push('\n');
            out.push_str(&self.icon_table());
            out.push('\n');
            files.push(("styles.rs".into(), out));
        }

        files
    }

    pub fn generate(&self, fingerprint: u64, descriptor: &str) -> String {
        let app = self.app;
        let mut out = String::new();
        let mut line = |text: &str| {
            out.push_str(text);
            out.push('\n');
        };
        line("// Generated by Bern from the Rust declarations. Do not edit.");
        line(
            "#![allow(unused_imports, unused_variables, unused_mut, unused_parens, unused_braces, dead_code, clippy::all)]",
        );
        line("");
        line("use bern_gpui as b;");
        line("use bern_gpui::protocol::Value as V;");
        line("use bern_gpui::value as rt;");
        line("");
        line(&self.native_view_modules());
        line("// Components.");
        for component in &app.components {
            line(&self.component(component));
        }
        line("// Windows.");
        for window in &app.windows.windows {
            line(&self.window_content(window));
        }
        line(&self.motion_tables());
        line(&self.styles());
        line(&self.window_theme());
        line(&self.menu_bar());
        line(&self.status_menu());
        line("/// Strings of every supported language.");
        line("static STRINGS: b::text::StringTable = &[");
        for (language, table) in bern_target_api::texts::tables(app) {
            line(&format!("    ({}, &[", string(&language)));
            for (key, text) in table {
                line(&format!("        ({}, {}),", string(&key), string(&text)));
            }
            line("    ]),");
        }
        line("];");
        line("");
        line(&self.icon_table());
        line(&self.app_def(fingerprint, descriptor));
        self.window_catalog();
        out
    }

    // MARK: - Windows and the application

    fn component(&self, component: &ComponentDef) -> String {
        *self.current_scope.borrow_mut() = component.name.clone();
        // Controls of the body are named after the component; the element
        // the body is keeps the space its caller gives it. A body that
        // plays `disappear` is also built as it leaves.
        let body = self.root(&component.body);
        let body = if component.cached {
            match &component.body {
                Node::Element(element)
                    if element.kind == "Stack" && element.prop("under_bars").is_none() =>
                {
                    let width = self.length(element, "width");
                    let height = self.length(element, "height");
                    format!(
                        "b::cached_component(c, {}, b::CachedLayout {{ width: {}, height: {} }}, |c: &b::Ctx| {{ {} }})",
                        string(&component.name),
                        width,
                        height,
                        body,
                    )
                }
                // `bern-syntax` rejects `#[component(cached)]` on any other
                // root, so only IR written by hand reaches this arm; it is
                // built uncached, as every other backend builds it.
                _ => body,
            }
        } else {
            body
        };
        let mut out = format!(
            "pub fn c_{}(c: &b::Ctx) -> Option<b::El> {{\n    {}\n}}\n",
            component.name, body
        );
        if let Some(leaving) = self.leaving_component(component) {
            out.push_str(&leaving);
        }
        out
    }

    fn window_content(&self, window: &WindowDef) -> String {
        *self.current_scope.borrow_mut() = window.id.clone();
        let mut out = format!(
            "pub(crate) fn window_{}(c: &b::Ctx) -> b::El {{\n    ({}).unwrap_or_else(|| b::column(c, b::Flex::default(), Vec::new()))\n}}\n",
            window.id,
            self.root(&window.content)
        );
        for (name, expr) in [
            ("immersive", &window.immersive),
            ("idle_enabled", &window.idle_enabled),
            ("keep_screen_on", &window.keep_screen_on),
            ("hide_on_deactivate", &window.hide_on_deactivate),
            ("snap_to_edges", &window.snap_to_edges),
        ] {
            if let Some(expr) = expr {
                out.push_str(&format!(
                    "pub(crate) fn window_{}_{name}(c: &b::Ctx) -> bool {{\n    {}\n}}\n",
                    window.id,
                    self.condition(expr)
                ));
            }
        }
        if let Some(close) = &window.close {
            let save = match &close.save {
                Some(Action::Engine { command, args }) => {
                    let values: Vec<_> = args.iter().map(|arg| self.expr(arg, None)).collect();
                    format!(
                        "Some(std::rc::Rc::new(|c: &b::Ctx, done: b::Done| b::dispatch_with(c, {command}, vec![{}], Some(done))))",
                        values.join(", ")
                    )
                }
                _ => "None".into(),
            };
            out.push_str(&format!(
                "pub(crate) fn window_{}_close(c: &b::Ctx) -> b::CloseCheck {{\n    b::CloseCheck {{ needs_confirmation: {}, message: {}, save: {save} }}\n}}\n",
                window.id,
                self.condition(&close.when),
                self.text(&close.message, None),
            ));
        }
        out
    }

    /// A component may contribute no element at all. Only a window needs a
    /// concrete (possibly empty) content root.
    fn root(&self, node: &Node) -> String {
        match node {
            Node::Element(element) if element.kind != "ForEach" => {
                let Some(code) = self.element(element, "c") else {
                    return "None::<b::El>".into();
                };
                self.present_element(element, &code)
                    .unwrap_or_else(|| format!("Some({code})"))
            }
            _ => Self::root_column(&self.children_along(
                std::slice::from_ref(node),
                Axis::Column,
                Along::Layers,
            )),
        }
    }

    fn root_column(children: &str) -> String {
        format!(
            "{{ let children = {children}; (!children.is_empty()).then(|| b::column(c, b::Flex::default(), children)) }}"
        )
    }

    /// Window properties beyond the size, the title and the chrome are not
    /// shown yet.
    fn window_catalog(&self) {
        let catalog = &self.app.windows;
        for window in &catalog.windows {
            let mut unsupported = Vec::new();
            if !matches!(
                window.role,
                WindowRole::Standard
                    | WindowRole::Settings
                    | WindowRole::Utility
                    | WindowRole::Dialog
            ) {
                unsupported.push("role");
            }
            // A desktop window has no orientation to turn (`landscape`), and
            // `presentation` resolves to native desktop windows.
            for property in unsupported {
                self.unsupported(format!("`Window(id: {}, {property}:)`", window.id), None);
            }
        }
    }

    /// The accent, palette and appearance the application chooses at run time.
    fn window_theme(&self) -> String {
        let catalog = &self.app.windows;
        let mut out = String::new();
        if let Some(expr) = &catalog.accent {
            let arms: Vec<String> = self
                .enum_variants(&expr.ty)
                .into_iter()
                .enumerate()
                .filter_map(|(index, name)| {
                    let accent = self.app.style.accent(&name)?;
                    match &accent.color {
                        ColorRef::Fixed { light, dark } => Some(format!(
                            "Some({index}) => Some((({}, {}, {}), ({}, {}, {}))),",
                            light.red, light.green, light.blue, dark.red, dark.green, dark.blue
                        )),
                        ColorRef::Role { role } => Some(format!(
                            "Some({index}) => Some(c.role_accent({})),",
                            string(role)
                        )),
                    }
                })
                .collect();
            out.push_str(&format!(
                "fn window_accent(c: &b::Ctx) -> Option<((u8, u8, u8), (u8, u8, u8))> {{\n    match rt::tag(&{}) {{\n        {}\n        _ => None,\n    }}\n}}\n",
                self.expr(expr, None),
                arms.join("\n        ")
            ));
        }
        if let Some(expr) = &catalog.palette {
            out.push_str(&format!(
                "fn window_palette(c: &b::Ctx) -> String {{\n    rt::as_text(&{})\n}}\n",
                self.expr(expr, None),
            ));
        }
        if let Some(expr) = &catalog.dynamic_color {
            out.push_str(&format!(
                "fn window_dynamic_color(c: &b::Ctx) -> bool {{\n    rt::truthy(&{})\n}}\n",
                self.expr(expr, None),
            ));
        }
        if let Some(expr) = &catalog.font_family {
            out.push_str(&format!(
                "fn window_font_family(c: &b::Ctx) -> String {{\n    rt::plain(&{})\n}}\n",
                self.expr(expr, None),
            ));
        }
        if let Some(expr) = &catalog.appearance {
            let arms: Vec<String> = self
                .enum_variants(&expr.ty)
                .into_iter()
                .enumerate()
                .map(|(index, name)| {
                    let appearance = match name.as_str() {
                        "Light" => "Light",
                        "Dark" => "Dark",
                        _ => "System",
                    };
                    format!("Some({index}) => b::Appearance::{appearance},")
                })
                .collect();
            out.push_str(&format!(
                "fn window_appearance(c: &b::Ctx) -> b::Appearance {{\n    match rt::tag(&{}) {{\n        {}\n        _ => b::Appearance::System,\n    }}\n}}\n",
                self.expr(expr, None),
                arms.join("\n        ")
            ));
        }
        // The icon the application shows, from the pictures it ships.
        if let Some(expr) = &catalog.icon {
            let pictures = crate::icon_pictures(self.app, self.platform);
            let picture = |name: &str| {
                pictures
                    .iter()
                    .find(|(shipped, _)| {
                        std::path::Path::new(shipped)
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            == Some(name)
                    })
                    .map(|(shipped, _)| format!("Some({})", string(shipped)))
                    .unwrap_or_else(|| "None".into())
            };
            let arms: Vec<String> = bern_target_api::icon::choices(self.app)
                .into_iter()
                .enumerate()
                .map(|(index, (_, alternate))| {
                    format!(
                        "Some({index}) => {},",
                        picture(alternate.as_deref().unwrap_or("app"))
                    )
                })
                .collect();
            out.push_str(&format!(
                "fn window_icon(c: &b::Ctx) -> Option<&'static str> {{\n    match rt::tag(&{}) {{\n        {}\n        _ => {},\n    }}\n}}\n",
                self.expr(expr, None),
                arms.join("\n        "),
                picture("app")
            ));
        }
        out
    }

    fn enum_variants(&self, ty: &Type) -> Vec<String> {
        match ty {
            Type::Enum { name } => self
                .app
                .types
                .enum_def(name)
                .map(|def| {
                    def.variants
                        .iter()
                        .map(|variant| variant.name.clone())
                        .collect()
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// The icons the application shows, as SVG documents from the Web
    /// target's set.
    fn icon_table(&self) -> String {
        let mut entries = Vec::new();
        for (index, name) in self.icons.borrow().iter().enumerate() {
            if bern_target_api::app_icon::is_app_icon(name) {
                if let Some(dir) = self.project_dir {
                    match bern_target_api::app_icon::outline(&dir.join(name)) {
                        Ok(path) => {
                            let document = bern_target_api::app_icon::svg_document(&path);
                            entries.push(format!("    ({}, {}),", string(name), string(&document)));
                        }
                        Err(error) => {
                            self.diagnostics
                                .borrow_mut()
                                .push(Diagnostic::error(format!(
                                    "cannot outline icon `{name}`: {error}"
                                )))
                        }
                    }
                }
                continue;
            }
            match bern_backend_web::icons::svg(name) {
                Some(markup) => {
                    let markup = markup.replace(
                        bern_backend_web::icons::ID_PLACEHOLDER,
                        &format!("bern-icon-{index}"),
                    );
                    let document = format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
                        markup.replace("currentColor", "black")
                    );
                    entries.push(format!("    ({}, {}),", string(name), string(&document)));
                }
                None => self.unsupported(format!("the icon `{name}`"), None),
            }
        }
        format!(
            "/// The icons the application shows.\npub(crate) static ICONS: &[(&str, &str)] = &[\n{}\n];\n",
            entries.join("\n")
        )
    }

    fn app_def(&self, fingerprint: u64, descriptor: &str) -> String {
        let app = self.app;
        let languages: Vec<_> = app
            .languages
            .supported
            .iter()
            .map(|language| string(language))
            .collect();
        let size = |value: Option<f64>| match value {
            Some(value) => format!("Some({value:?})"),
            None => "None".into(),
        };
        let windows: Vec<String> = app
            .windows
            .windows
            .iter()
            .map(|window| {
                let engine_fields: Vec<String> = app
                    .window_engine_fields(&window.id)
                    .into_iter()
                    .map(|f| f.to_string())
                    .collect();
                let overlay = window
                    .overlay
                    .as_deref()
                    .map(|id| format!("Some({})", string(id)))
                    .unwrap_or_else(|| "None".into());
                let has_drag_area = app.window_has_drag_area(&window.id);
                format!(
                    "b::WindowDef {{ id: {}, title: {}, open: {}, settings: {}, utility: {}, dialog: {}, overlay: {overlay}, width: {}, height: {}, min_width: {}, min_height: {}, unified: {}, borderless: {}, resizable: {}, persist_frame: {}, persist_height: {}, idle_after: {}, immersive: {}, idle_enabled: {}, keep_screen_on: {}, has_drag_area: {has_drag_area}, hide_on_deactivate: {}, snap_to_edges: {}, no_activate: {}, multi: {}, close: {}, engine_fields: &[{}], content: window_{} }},",
                    string(&window.id),
                    string(&window.title.key),
                    window.initial == WindowInitial::Open && window.attach_to.is_none(),
                    window.role == WindowRole::Settings,
                    window.role == WindowRole::Utility,
                    window.role == WindowRole::Dialog,
                    size(window.width),
                    size(window.height),
                    size(window.min_width),
                    size(window.min_height),
                    window.chrome == WindowChrome::Unified,
                    window.chrome == WindowChrome::Borderless,
                    window.resizable != WindowResizable::None,
                    window.persist_frame,
                    window.persist_frame
                        && window.dynamic_height.is_none()
                        && matches!(
                            window.resizable,
                            WindowResizable::Both | WindowResizable::Vertical
                        ),
                    size(window.idle_after),
                    match window.immersive {
                        Some(_) => format!("Some(window_{}_immersive)", window.id),
                        None => "None".into(),
                    },
                    match window.idle_enabled {
                        Some(_) => format!("Some(window_{}_idle_enabled)", window.id),
                        None => "None".into(),
                    },
                    match window.keep_screen_on {
                        Some(_) => format!("Some(window_{}_keep_screen_on)", window.id),
                        None => "None".into(),
                    },
                    match window.hide_on_deactivate {
                        Some(_) => format!("Some(window_{}_hide_on_deactivate)", window.id),
                        None => "None".into(),
                    },
                    match window.snap_to_edges {
                        Some(_) => format!("Some(window_{}_snap_to_edges)", window.id),
                        None => "None".into(),
                    },
                    window.no_activate,
                    window.multi,
                    match window.close {
                        Some(_) => format!("Some(window_{}_close)", window.id),
                        None => "None".into(),
                    },
                    engine_fields.join(", "),
                    window.id,
                )
            })
            .collect();
        let sessions: Vec<String> = app
            .sessions
            .iter()
            .map(|session| {
                let fields: Vec<_> = session
                    .fields
                    .iter()
                    .map(|field| {
                        format!(
                            "({}, {}, {})",
                            string(&field.name),
                            bern_target_api::glue::type_expr(&field.ty),
                            value_expr(&field.initial)
                        )
                    })
                    .collect();
                format!(
                    "b::SessionDef {{ name: {}, fields: vec![{}] }},",
                    string(&session.name),
                    fields.join(", ")
                )
            })
            .collect();
        let brand = match app.theme.brand_seed {
            Some(seed) => format!("Some(({}, {}, {}))", seed.red, seed.green, seed.blue),
            None => "None".into(),
        };
        let dynamic_color = app.theme.dynamic_color;
        let dynamic_color_binding = if app.windows.dynamic_color.is_some() {
            "Some(window_dynamic_color)"
        } else {
            "None"
        };
        let layouts = app.layouts;
        format!(
            "/// The application, as the runtime sees it.
pub fn app() -> b::AppDef {{
    b::AppDef {{
        id: {id},
        bundle_id: {bundle_id},
        name: \"app.name\",
        version: {version},
        fingerprint: 0x{fingerprint:016x},
        languages: &[{languages}],
        default_language: {default_language},
        strings: STRINGS,
        descriptor: ({descriptor}).clone(),
        types: {types},
        sessions: vec![
            {sessions}
        ],
        windows: vec![
            {windows}
        ],
        primary: {primary},
        compact_below: {compact},
        medium_below: {medium},
        expanded_below: {expanded},
        brand_seed: {brand},
        dynamic_color: {dynamic_color},
        dynamic_color_binding: {dynamic_color_binding},
        accent: {accent},
        palette: {palette},
        font_family: {font_family},
        appearance: {appearance},
        app_icon: {app_icon},
        app_icon_dark: {app_icon_dark},
        window_icon: {window_icon},
        menu_bar: {menu_bar},
        status_item: {status_item},
        icons: ICONS,
        text_weights: &[{text_weights}],
        file_kinds: &[{file_kinds}],
        opens: {opens},
    }}
}}
",
            id = string(&app.app.id),
            bundle_id = string(&app.app.bundle_id),
            version = string(&app.app.version),
            languages = languages.join(", "),
            default_language = string(&app.languages.default),
            types = bern_target_api::glue::types_expr(&app.types),
            sessions = sessions.join("\n            "),
            windows = windows.join("\n            "),
            primary = string(&app.windows.primary),
            compact = size(layouts.map(|layouts| layouts.compact_below)),
            medium = size(layouts.and_then(|layouts| layouts.medium_below)),
            expanded = size(layouts.and_then(|layouts| layouts.expanded_below)),
            accent = if app.windows.accent.is_some() {
                "Some(window_accent)"
            } else {
                "None"
            },
            palette = if app.windows.palette.is_some() {
                "Some(window_palette)"
            } else {
                "None"
            },
            font_family = if app.windows.font_family.is_some() {
                "Some(window_font_family)"
            } else {
                "None"
            },
            text_weights = app
                .style
                .text_weights
                .iter()
                .map(|weight| format!(
                    "({}, {}, {})",
                    string(&weight.style),
                    match weight.weight.as_str() {
                        "ultralight" => 100,
                        "thin" => 200,
                        "light" => 300,
                        "regular" => 400,
                        "medium" => 500,
                        "semibold" => 600,
                        "bold" => 700,
                        "heavy" => 800,
                        "black" => 900,
                        _ => 400,
                    },
                    match weight.size {
                        Some(size) => format!("Some({})", float(size)),
                        None => "None".into(),
                    }
                ))
                .collect::<Vec<_>>()
                .join(", "),
            appearance = if app.windows.appearance.is_some() {
                "Some(window_appearance)"
            } else {
                "None"
            },
            app_icon = crate::icon_pictures(app, self.platform)
                .into_iter()
                .find(|(shipped, _)| shipped.starts_with("icons/app."))
                .map(|(shipped, _)| format!("Some({})", string(&shipped)))
                .unwrap_or_else(|| "None".into()),
            app_icon_dark = crate::icon_pictures(app, self.platform)
                .into_iter()
                .find(|(shipped, _)| shipped.starts_with("icons/app-dark."))
                .map(|(shipped, _)| format!("Some({})", string(&shipped)))
                .unwrap_or_else(|| "None".into()),
            window_icon = if app.windows.icon.is_some() {
                "Some(window_icon)"
            } else {
                "None"
            },
            menu_bar = if app.windows.menu_bar.is_some() {
                "Some(menu_bar)"
            } else {
                "None"
            },
            status_item = match &app.windows.status_item {
                Some(item) => {
                    let label = item
                        .text("label")
                        .map(|t| self.text(t, Some(&item.source)))
                        .unwrap_or_else(|| "String::new()".into());
                    let shown = match item.expr("shown") {
                        Some(expr) => format!("Some(|c: &b::Ctx| {})", self.condition(expr)),
                        None => "None".into(),
                    };
                    let image: Vec<String> = if item.resource("image").is_some() {
                        crate::STATUS_SIDES
                            .iter()
                            .map(|side| format!("({side}, include_bytes!(\"status/{side}.png\"))"))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let source = if let Some(expr) = item.expr("source") {
                        format!(
                            "Some(|c: &b::Ctx| rt::url(&{}))",
                            self.expr(expr, Some(&item.source))
                        )
                    } else if let Some(resource) = item.resource("source") {
                        format!("Some(|_: &b::Ctx| {}.to_string())", string(resource))
                    } else {
                        "None".into()
                    };
                    let template = match item.expr("template") {
                        Some(expr) => format!("Some(|c: &b::Ctx| {})", self.condition(expr)),
                        None => "None".into(),
                    };
                    let title = match item.text("title") {
                        Some(t) => {
                            format!("Some(|c: &b::Ctx| {})", self.text(t, Some(&item.source)))
                        }
                        None => "None".into(),
                    };
                    let panel = match item.prop("panel") {
                        Some(bern_ir::Prop::Window { id }) => format!("Some({})", string(id)),
                        _ => "None".into(),
                    };
                    format!(
                        "Some(b::StatusItemDef {{ label: |c: &b::Ctx| {label}, menu: status_menu, login_item: {}, shown: {shown}, image: &[{}], source: {source}, template: {template}, title: {title}, panel: {panel} }})",
                        item.keyword("login_item") == Some("true"),
                        image.join(", "),
                    )
                }
                None => "None".into(),
            },
            file_kinds = bern_ir::spec::FILE_KIND_EXTENSIONS
                .iter()
                .map(|(kind, extensions)| {
                    let exts: Vec<String> = extensions.iter().map(|ext| string(ext)).collect();
                    format!("({}, &[{}])", string(kind), exts.join(", "))
                })
                .collect::<Vec<_>>()
                .join(", "),
            opens = string(&app.engine_kinds()),
        )
    }

    // MARK: - Menu bar

    /// `menu_bar`, the application's menus in the menu bar, when it declares
    /// a `MenuBar`: built with the primary window's context, whose drafts its
    /// items read and write.
    fn menu_bar(&self) -> String {
        let Some(bar) = &self.app.windows.menu_bar else {
            return String::new();
        };
        let menus: Vec<String> = bar
            .children
            .iter()
            .filter_map(|node| match node {
                Node::Element(menu) if menu.kind == "CommandMenu" => Some(menu),
                _ => None,
            })
            .map(|menu| {
                format!(
                    "b::bar_menu({}, {}, {})",
                    self.bar_label(menu),
                    match menu.keyword("role") {
                        Some(role) => format!("Some({})", string(role)),
                        None => "None".into(),
                    },
                    self.bar_entries(&menu.children)
                )
            })
            .collect();
        format!(
            "/// The application's menus in the menu bar.\nfn menu_bar(c: &b::Ctx) -> Vec<b::BarMenu> {{\n    vec![{}]\n}}\n",
            menus.join(", ")
        )
    }

    fn bar_label(&self, element: &Element) -> String {
        element
            .text("label")
            .map(|label| self.text(label, Some(&element.source)))
            .unwrap_or_else(|| "String::new()".into())
    }

    /// The items of a menu bar menu: commands, dividers and submenus.
    fn bar_entries(&self, nodes: &[Node]) -> String {
        self.entries(
            nodes,
            "b::BarEntry",
            &|out, child| match child.kind.as_str() {
                "Divider" => out.push_str("v.push(b::BarEntry::Divider); "),
                "CommandMenu" => out.push_str(&format!(
                    "v.push(b::bar_submenu({}, {})); ",
                    self.bar_label(child),
                    self.bar_entries(&child.children)
                )),
                "CommandItem" => out.push_str(&format!(
                    "v.push(b::bar_item(c, {}, {}, {}, {}, {}, {}, {}, {})); ",
                    string(child.id.as_deref().unwrap_or(&child.path)),
                    self.bar_label(child),
                    self.shortcut(child),
                    self.enabled(child),
                    child
                        .expr("checked")
                        .map(|checked| self.condition(checked))
                        .unwrap_or_else(|| "false".into()),
                    self.pick(child),
                    self.paste_field(child),
                    self.action(child)
                )),
                other => self.unsupported(format!("`{other}` in a menu"), Some(&child.source)),
            },
        )
    }

    // MARK: - Status item

    fn status_menu(&self) -> String {
        let Some(item) = &self.app.windows.status_item else {
            return String::new();
        };
        let mut body = String::new();
        self.status_nodes(&mut body, &item.children);
        format!(
            "/// The application's items of the status item's menu.\nfn status_menu(c: &b::Ctx, m: &mut b::StatusMenu) {{\n    {body}\n}}\n"
        )
    }

    fn status_nodes(&self, out: &mut String, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Element(element) => match element.kind.as_str() {
                    "CommandItem" => {
                        let at = Some(&element.source);
                        let label = element
                            .text("label")
                            .map(|text| self.text(text, at))
                            .unwrap_or_else(|| "String::new()".into());
                        let enabled = self.enabled(element);
                        let checked = match element.expr("checked") {
                            Some(expr) => format!("Some({})", self.condition(expr)),
                            None => "None".into(),
                        };
                        out.push_str(&format!(
                            "m.item(c, {label}, {enabled}, {checked}, {}); ",
                            self.action(element)
                        ));
                    }
                    "CommandMenu" => {
                        let label = element
                            .text("label")
                            .map(|text| self.text(text, Some(&element.source)))
                            .unwrap_or_else(|| "String::new()".into());
                        out.push_str(&format!("m.sub({label}, |m| {{ "));
                        self.status_nodes(out, &element.children);
                        out.push_str("}); ");
                    }
                    "Divider" => out.push_str("m.divider(); "),
                    "ForEach" => {
                        if let (Some(items), Some(template)) =
                            (element.expr("items"), &element.template)
                        {
                            out.push_str(&format!(
                                "for row in rt::as_list({}) {{ let c = &c.with_local({}, row); ",
                                self.expr(items, Some(&element.source)),
                                string(&template.var)
                            ));
                            self.status_nodes(out, &element.children);
                            out.push_str("} ");
                        }
                    }
                    _ => {}
                },
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index > 0 {
                            out.push_str("else ");
                        }
                        out.push_str(&format!("if {} {{ ", self.condition(condition)));
                        self.status_nodes(out, body);
                        out.push_str("} ");
                    }
                    if !node.otherwise.is_empty() {
                        out.push_str("else { ");
                        self.status_nodes(out, &node.otherwise);
                        out.push_str("} ");
                    }
                }
                Node::IfLet(node) => {
                    out.push_str(&format!(
                        "if let Some(x) = rt::some({}) {{ let c = &c.with_local({}, x); ",
                        self.expr(&node.value, None),
                        string(&node.var)
                    ));
                    self.status_nodes(out, &node.then);
                    out.push_str("} ");
                    if !node.otherwise.is_empty() {
                        out.push_str("else { ");
                        self.status_nodes(out, &node.otherwise);
                        out.push_str("} ");
                    }
                }
                Node::Match(node) => {
                    out.push_str(&format!(
                        "{{ let m_val = {}; match rt::tag(&m_val) {{ ",
                        self.expr(&node.value, None)
                    ));
                    let mut wildcard = false;
                    for arm in &node.arms {
                        match arm.variant {
                            Some(variant) => out.push_str(&format!("Some({variant}) => {{ ")),
                            None => {
                                wildcard = true;
                                out.push_str("_ => { ");
                            }
                        }
                        for binding in &arm.bindings {
                            out.push_str(&format!(
                                "let c = &c.with_local({}, rt::payload(m_val.clone(), {})); ",
                                string(&binding.name),
                                binding.field
                            ));
                        }
                        self.status_nodes(out, &arm.body);
                        out.push_str("} ");
                    }
                    if !wildcard {
                        out.push_str("_ => {} ");
                    }
                    out.push_str("} } ");
                }
                Node::Component(_) => {}
            }
        }
    }

    // MARK: - Styles

    /// The `style!` rules the declarations use: a static for each surface
    /// (`Stack`, `Form`, `Sidebar`, `Detail`, a `PopoverButton`'s panel) and
    /// each control (`Button`, `IconButton`, `SidebarItem`) kind and variant.
    fn styles(&self) -> String {
        let mut out = String::new();
        for (index, (kind, variant)) in self.styled("surface").iter().enumerate() {
            let Some(resolved) =
                bern_target_api::style::resolve(self.app, self.platform, kind, variant.as_deref())
            else {
                continue;
            };
            let mut fields = Vec::new();
            for effect in &resolved.base {
                match effect {
                    StyleEffect::Background { color } => {
                        fields.push(format!("background: Some({})", color_expr(color)))
                    }
                    StyleEffect::Foreground { color } => {
                        fields.push(format!("foreground: Some({})", color_expr(color)))
                    }
                    StyleEffect::Border { color, width } => fields.push(format!(
                        "border: Some(({}, {}))",
                        color_expr(color),
                        float(*width)
                    )),
                    StyleEffect::Corner { radius } => {
                        fields.push(format!("corner: Some({})", float(*radius)))
                    }
                    StyleEffect::Shadow { radius, y, opacity } => fields.push(format!(
                        "shadow: Some(({}, {}, {}))",
                        float(*radius),
                        float(*y),
                        float(*opacity)
                    )),
                    // The shared check reports what the target cannot show.
                    _ => {}
                }
            }
            for (state, effects) in &resolved.states {
                if *state == StyleState::Hover {
                    for effect in effects {
                        match effect {
                            StyleEffect::Background { color } => {
                                fields
                                    .push(format!("hover_background: Some({})", color_expr(color)));
                            }
                            StyleEffect::Scale { x, y, motion } => {
                                fields.push(format!(
                                    "hover_scale: Some(({}, {}))",
                                    float(*x),
                                    float(*y)
                                ));
                                fields.push(format!(
                                    "hover_motion: Some({})",
                                    motion::constant("M", motion)
                                ));
                            }
                            StyleEffect::Shadow { radius, y, opacity } => {
                                fields.push(format!(
                                    "hover_shadow: Some(({}, {}, {}))",
                                    float(*radius),
                                    float(*y),
                                    float(*opacity)
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            }
            if let Some(settle) = &resolved.settle {
                fields.push(format!("settle: Some({})", motion::constant("M", settle)));
            }
            fields.push("..b::Style::NONE".into());
            out.push_str(&format!(
                "pub(crate) static STYLE_{index}: b::Style = b::Style {{ {} }};\n",
                fields.join(", ")
            ));
        }
        for (index, (kind, variant)) in self.styled("control").iter().enumerate() {
            let Some(resolved) =
                bern_target_api::style::resolve(self.app, self.platform, kind, variant.as_deref())
            else {
                continue;
            };
            let mut fields = vec![format!("base: {}", look(&resolved.base))];
            for effect in &resolved.base {
                match effect {
                    StyleEffect::Corner { radius } => {
                        fields.push(format!("corner: Some({})", float(*radius)))
                    }
                    StyleEffect::Padding { length } => {
                        fields.push(format!("padding: Some({})", float(*length)))
                    }
                    StyleEffect::Size { size } => fields.push(format!(
                        "size: Some(b::ControlSize::{})",
                        match size {
                            ControlSize::Small => "Small",
                            ControlSize::Regular => "Regular",
                            ControlSize::Large => "Large",
                            ControlSize::ExtraLarge => "ExtraLarge",
                        }
                    )),
                    _ => {}
                }
            }
            for (state, effects) in &resolved.states {
                let name = match state {
                    StyleState::Hover => "hover",
                    StyleState::Pressed => "pressed",
                    StyleState::Disabled => "disabled",
                    StyleState::Selected => "selected",
                    StyleState::Focus => continue,
                };
                fields.push(format!("{name}: Some({})", look(effects)));
            }
            if let Some(settle) = &resolved.settle {
                fields.push(format!("settle: Some({})", motion::constant("M", settle)));
            }
            fields.push("..b::ControlStyle::NONE".into());
            out.push_str(&format!(
                "pub(crate) static CONTROL_STYLE_{index}: b::ControlStyle = b::ControlStyle {{ {} }};\n",
                fields.join(", ")
            ));
        }
        out
    }

    /// The kinds and variants of styled elements in the declarations, in a
    /// stable order: `surface` ones or `control` ones.
    fn styled(&self, family: &str) -> Vec<(String, Option<String>)> {
        let kinds: &[&str] = if family == "surface" {
            &[
                "Stack",
                "Form",
                "Sidebar",
                "Detail",
                "PopoverButton",
                "Switch",
            ]
        } else {
            &["Button", "IconButton", "SidebarItem"]
        };
        let mut used = BTreeSet::new();
        self.app.walk(&mut |node, _| {
            if let Node::Element(element) = node
                && kinds.contains(&element.kind.as_str())
            {
                used.insert((
                    element.kind.clone(),
                    element.keyword("variant").map(str::to_string),
                ));
            }
        });
        used.into_iter().collect()
    }

    fn style_index(&self, family: &str, element: &Element) -> Option<usize> {
        let wanted = (
            element.kind.clone(),
            element.keyword("variant").map(str::to_string),
        );
        bern_target_api::style::resolve(
            self.app,
            self.platform,
            &element.kind,
            element.keyword("variant"),
        )?;
        self.styled(family).iter().position(|used| *used == wanted)
    }

    fn surface_style(&self, _kind: &str, element: &Element) -> String {
        match self.style_index("surface", element) {
            Some(index) => format!("Some(&STYLE_{index})"),
            None => "None".into(),
        }
    }

    fn stack_style(&self, element: &Element) -> String {
        self.surface_style("Stack", element)
    }

    fn stack_has_hover_scale(&self, element: &Element) -> bool {
        bern_target_api::style::resolve(
            self.app,
            self.platform,
            "Stack",
            element.keyword("variant"),
        )
        .is_some_and(|resolved| {
            resolved.states.iter().any(|(state, effects)| {
                *state == StyleState::Hover
                    && effects
                        .iter()
                        .any(|effect| matches!(effect, StyleEffect::Scale { .. }))
            })
        })
    }

    fn control_style(&self, element: &Element) -> String {
        match self.style_index("control", element) {
            Some(index) => format!("Some(&CONTROL_STYLE_{index})"),
            None => "None".into(),
        }
    }

    /// A button's key combination: written, or following state.
    fn shortcut(&self, element: &Element) -> String {
        match element.prop("shortcut") {
            Some(Prop::Keyword { value }) => format!("Some({}.to_string())", string(value)),
            Some(Prop::Expr { expr }) => format!(
                "Some(rt::plain(&{}))",
                self.expr(expr, Some(&element.source))
            ),
            _ => "None".into(),
        }
    }

    // MARK: - Space

    /// Whether a node takes the space its container gives.
    /// Whether `node`, as a layer of a stack, covers the whole stack with
    /// an opaque surface: a filling stack with an opaque background, or one
    /// with such a layer; through components and the branches they show.
    fn covers(&self, node: &Node) -> bool {
        fn covering(generator: &Generator<'_>, node: &Node, depth: usize) -> bool {
            if depth > 8 {
                return false;
            }
            match node {
                Node::Element(element) if element.kind == "Stack" => {
                    let greed = generator.element_greed(element, Axis::Column);
                    let opaque = bern_target_api::style::resolve(
                        generator.app,
                        generator.platform,
                        "Stack",
                        element.keyword("variant"),
                    )
                    .is_some_and(|resolved| {
                        resolved.base.iter().any(|effect| {
                            matches!(effect, StyleEffect::Background { color }
                                if matches!(color, ColorRef::Fixed { .. })
                                    || matches!(color, ColorRef::Role { role } if role.starts_with("surface.")))
                        })
                    });
                    greed.width
                        && greed.height
                        && (opaque
                            || element
                                .children
                                .iter()
                                .any(|layer| covering(generator, layer, depth + 1)))
                }
                // A video covers what is under it: it stands under the
                // window's drawing, which would hide the picture there.
                Node::Element(element) if element.kind == "Video" => true,
                Node::Component(reference) => generator
                    .app
                    .component(&reference.component)
                    .is_some_and(|component| covering(generator, &component.body, depth + 1)),
                _ => false,
            }
        }
        covering(self, node, 0)
    }

    fn greed(&self, node: &Node, axis: Axis) -> Greed {
        match node {
            Node::Element(element) => self.element_greed(element, axis),
            Node::Component(reference) => self
                .app
                .component(&reference.component)
                .map(|component| self.greed(&component.body, axis))
                .unwrap_or_default(),
            Node::If(node) => node
                .branches
                .iter()
                .flat_map(|(_, body)| body.iter())
                .chain(node.otherwise.iter())
                .fold(Greed::default(), |greed, node| {
                    greed.or(self.greed(node, axis))
                }),
            Node::IfLet(node) => node
                .then
                .iter()
                .chain(node.otherwise.iter())
                .fold(Greed::default(), |greed, node| {
                    greed.or(self.greed(node, axis))
                }),
            Node::Match(node) => node
                .arms
                .iter()
                .flat_map(|arm| arm.body.iter())
                .fold(Greed::default(), |greed, node| {
                    greed.or(self.greed(node, axis))
                }),
        }
    }

    fn children_greed(&self, nodes: &[Node], axis: Axis) -> Greed {
        nodes.iter().fold(Greed::default(), |greed, node| {
            let spacer = matches!(node, Node::Element(element) if element.kind == "Spacer");
            let own = if spacer {
                Greed {
                    width: axis == Axis::Row,
                    height: axis == Axis::Column,
                }
            } else {
                self.greed(node, axis)
            };
            greed.or(own)
        })
    }

    /// Whether `node` takes the space along `axis` only through `Spacer`s
    /// inside it: what it holds still has a length of its own.
    fn spaced(&self, node: &Node, axis: Axis) -> bool {
        match node {
            Node::Element(element) => match element.kind.as_str() {
                "Column" => self.spaced_in(&element.children, Some(Axis::Column), axis),
                "Row" => self.spaced_in(&element.children, Some(Axis::Row), axis),
                "Stack" => self.spaced_in(&element.children, None, axis),
                _ => false,
            },
            Node::Component(reference) => self
                .app
                .component(&reference.component)
                .is_some_and(|component| self.spaced(&component.body, axis)),
            Node::If(node) => {
                let arms: Vec<&Node> = node
                    .branches
                    .iter()
                    .flat_map(|(_, body)| body.iter())
                    .chain(node.otherwise.iter())
                    .collect();
                self.spaced_among(&arms, None, axis)
            }
            Node::IfLet(node) => {
                let arms: Vec<&Node> = node.then.iter().chain(node.otherwise.iter()).collect();
                self.spaced_among(&arms, None, axis)
            }
            Node::Match(node) => {
                let arms: Vec<&Node> = node.arms.iter().flat_map(|arm| arm.body.iter()).collect();
                self.spaced_among(&arms, None, axis)
            }
        }
    }

    fn spaced_in(&self, nodes: &[Node], container: Option<Axis>, axis: Axis) -> bool {
        self.spaced_among(&nodes.iter().collect::<Vec<_>>(), container, axis)
    }

    /// Whether `nodes`, in a container laying them out along `container`,
    /// take the space along `axis` only through `Spacer`s.
    fn spaced_among(&self, nodes: &[&Node], container: Option<Axis>, axis: Axis) -> bool {
        let mut spaced = false;
        for node in nodes {
            if matches!(node, Node::Element(element) if element.kind == "Spacer") {
                spaced = spaced || container == Some(axis);
            } else if self.greed(node, axis).along(axis) {
                if !self.spaced(node, axis) {
                    return false;
                }
                spaced = true;
            }
        }
        spaced
    }

    fn element_greed(&self, element: &Element, parent: Axis) -> Greed {
        // A length that fills (`width: fill`) is no fixed length, nor are a
        // `ScaleBox`'s, the size of its scene, which it fits into whatever
        // space it is given.
        let fixed = |name: &str| {
            element.kind != "ScaleBox"
                && element.prop(name).is_some()
                && element.keyword(name) != Some("fill")
        };
        let greed = match element.kind.as_str() {
            // A shelf scrolling sideways is as tall as what it shows.
            "ScrollView" if element.keyword("axis") == Some("horizontal") => Greed {
                width: true,
                height: false,
            },
            "ScrollView" | "Form" | "Tabs" | "ScaleBox" | "SplitView" | "SplitPane"
            | "Navigation" | "Table" | "WebPage" => Greed {
                width: true,
                height: true,
            },
            "Divider" => Greed {
                width: parent == Axis::Column,
                height: parent == Axis::Row,
            },
            "NativeView" => Greed {
                width: parent == Axis::Column || self.layers.get(),
                height: self.layers.get(),
            },
            "Slider" if element.keyword("axis") == Some("vertical") => Greed {
                width: false,
                height: true,
            },
            "TextInput" | "NumberInput" | "DatePicker" | "TimePicker" | "EmptyState" | "Banner"
            | "Disclosure" | "TreeView" | "Reorderable" | "Refreshable" | "Progress" | "Slider"
            | "Section" | "NavLink" | "SearchItem" | "List" | "Marquee" => Greed {
                width: true,
                height: false,
            },
            "Tooltip" | "Slot" => self.children_greed(&element.children, parent),
            "Alert" | "AlertAction" | "BottomSheet" | "WindowButtons" | "Inspector" => Greed {
                width: false,
                height: false,
            },
            "Picker" => Greed {
                width: element.keyword("style") == Some("segmented")
                    || element.prop("label_hidden").is_none(),
                height: false,
            },
            // A switch with its label spans the row; without, it is just
            // the switch.
            "Switch" => Greed {
                width: element.keyword("style") != Some("checkbox")
                    && element.prop("label_hidden").is_none(),
                height: false,
            },
            // A button with content is as large as its content wants.
            "Button" => Greed {
                width: element.keyword("width") == Some("fill"),
                height: false,
            }
            .or(self.children_greed(&element.children, Axis::Row)),
            "Video" => Greed {
                width: true,
                height: element.keyword("sizing") == Some("fill"),
            },
            // A list lowered from a column takes the room its rows would
            // have given the column.
            "Grid" if bern_ir::lowered_list_align(element).is_some() => {
                self.children_greed(&element.children, Axis::Column)
            }
            // A responsive `Grid` fills its container's width so enclosing
            // `Column`s stretch to the available width instead of shrink-wrapping.
            "Grid" => Greed {
                width: true,
                height: false,
            },
            // A picture with only its shape is as wide as its container.
            "Svg" => Greed {
                width: false,
                height: false,
            },
            "Image" => Greed {
                width: element.prop("aspect").is_some() && element.prop("height").is_none(),
                height: false,
            },
            "Skeleton" => Greed {
                width: element.prop("width").is_none(),
                height: element.prop("width").is_none()
                    && element.prop("height").is_none()
                    && element.prop("fraction").is_none()
                    && element.prop("aspect").is_none(),
            },
            "Toolbar" | "Search" => Greed {
                width: true,
                height: false,
            },
            "Accordion" => Greed {
                width: true,
                height: element.prop("height").is_none(),
            },
            // A drawing without a size fills the space it is given, as on
            // the web; as a layer of a `Stack` it fills the stack, which
            // keeps the height its other layers give.
            "Canvas" => Greed {
                width: true,
                height: true,
            },

            "PreviewList" => Greed {
                width: false,
                height: true,
            },
            "Column" | "Drop" | "Adaptive" | "Layout" | "ForEach" | "Query" | "FocusRegion"
            | "WindowDragArea" | "Pinch" | "Swipe" => {
                self.children_greed(&element.children, Axis::Column)
            }
            // A wrapping `Flow` fills its container's width so enclosing
            // `Column`s stretch to the available width instead of shrink-wrapping.
            "Flow" => Greed {
                width: true,
                height: false,
            },
            "Row" => self.children_greed(&element.children, Axis::Row),
            // Along its axis it fills; across, as much as what stands on it.
            "Rail" => {
                let vertical = element.keyword("axis") == Some("vertical");
                let across = self.children_greed(
                    &element.children,
                    if vertical { Axis::Row } else { Axis::Column },
                );
                Greed {
                    width: !vertical || across.width,
                    height: vertical || across.height,
                }
            }
            // As large as its largest layer: it fills what any layer fills,
            // but a drawing without a size only fills across, the stack
            // keeping the height its other layers give.
            "Stack" => element
                .children
                .iter()
                .fold(Greed::default(), |greed, layer| {
                    let own = self.greed(layer, Axis::Column);
                    greed.or(match layer {
                        Node::Element(canvas) if canvas.kind == "Canvas" => Greed {
                            width: own.width,
                            height: false,
                        },
                        _ => own,
                    })
                }),
            _ => Greed::default(),
        };
        Greed {
            width: greed.width && !fixed("width"),
            height: greed.height && !fixed("height"),
        }
    }

    // MARK: - Nodes

    /// The elements `nodes` show, as an expression for a `Vec<b::El>` in a
    /// container of `axis`.
    fn children(&self, nodes: &[Node], axis: Axis) -> String {
        self.children_along(nodes, axis, Along::None)
    }

    /// The children of a container that places them `along`, each told the
    /// container's corners it lies on.
    fn children_along(&self, nodes: &[Node], axis: Axis, along: Along) -> String {
        self.assign_corners(nodes, along, 0b1111);
        // The children of a reflowing container slide to their places.
        let reflow = self.reflow_next.borrow_mut().take();
        let around = self.reflow_now.replace(reflow);
        let layers = self.layers.replace(along == Along::Layers);
        let spacer = self.spacer.replace(
            nodes
                .iter()
                .any(|node| matches!(node, Node::Element(element) if element.kind == "Spacer")),
        );
        let mut body = String::new();
        for node in nodes {
            self.push(&mut body, node, axis);
        }
        self.spacer.replace(spacer);
        self.layers.replace(layers);
        self.reflow_now.replace(around);
        format!("{{ let mut v: Vec<b::El> = Vec::new(); {body} v }}")
    }

    /// Note the corners each of `nodes` lies on, within `allowed`: the first
    /// and last of a column or row, every layer; through conditions to the
    /// elements they show.
    fn assign_corners(&self, nodes: &[Node], along: Along, allowed: u8) {
        let count = nodes.len();
        for (index, node) in nodes.iter().enumerate() {
            let (first, last) = (index == 0, index + 1 == count);
            let mask = match along {
                Along::None => 0,
                Along::Layers => 0b1111,
                Along::Column => (if first { 0b0011 } else { 0 }) | (if last { 0b1100 } else { 0 }),
                Along::Row => (if first { 0b1001 } else { 0 }) | (if last { 0b0110 } else { 0 }),
            } & allowed;
            match node {
                Node::Element(element) if element.kind == "ForEach" => {}
                Node::Element(_) | Node::Component(_) => {
                    self.corners
                        .borrow_mut()
                        .insert(node as *const Node as usize, mask);
                }
                Node::If(node) => {
                    for (_, body) in &node.branches {
                        self.assign_corners(body, along, mask);
                    }
                    self.assign_corners(&node.otherwise, along, mask);
                }
                Node::IfLet(node) => {
                    self.assign_corners(&node.then, along, mask);
                    self.assign_corners(&node.otherwise, along, mask);
                }
                Node::Match(node) => {
                    for arm in &node.arms {
                        self.assign_corners(&arm.body, along, mask);
                    }
                }
            }
        }
    }

    /// The corners the child `node` lies on, as `.corners(…)`.
    fn corners_of(&self, node: &Node) -> String {
        let mask = self
            .corners
            .borrow()
            .get(&(node as *const Node as usize))
            .copied()
            .unwrap_or(0);
        format!(".corners({mask})")
    }

    /// The corners left to a container's content: its own radius, or none
    /// on the sides its padding keeps clear.
    fn rounding(&self, element: &Element) -> Option<String> {
        let own = |family: &str| {
            let resolved = bern_target_api::style::resolve(
                self.app,
                self.platform,
                &element.kind,
                element.keyword("variant"),
            )?;
            self.style_index(family, element)?;
            resolved.base.iter().find_map(|effect| match effect {
                StyleEffect::Corner { radius } => Some(*radius),
                _ => None,
            })
        };
        let padded = |name: &str| element.prop(name).is_some() && element.number(name) != Some(0.0);
        match element.kind.as_str() {
            "Column" | "Row" => {
                let mut sides = 0u8;
                if padded("padding") {
                    sides |= 0b1111;
                }
                if padded("padding_y") {
                    sides |= 0b0101;
                }
                if padded("padding_x") {
                    sides |= 0b1010;
                }
                (sides != 0).then(|| format!(".rounding(None, {sides})"))
            }
            "Stack" => {
                own("surface").map(|radius| format!(".rounding(Some({}), 0)", float(radius)))
            }
            "Button" if !element.children.is_empty() => {
                own("control").map(|radius| format!(".rounding(Some({}), 0)", float(radius)))
            }
            "Modal" => Some(format!(
                ".in_modal({})",
                element.keyword("cover") == Some("compact")
            )),
            "PopoverButton" | "SplitButton" => Some(".in_popover()".into()),
            _ => None,
        }
    }

    /// Statements that push the elements of `node` onto `v`.
    /// Whether `node`, being pushed, keeps its own length: `Spacer`s beside
    /// it give way to what it holds, and a stack of controls does not
    /// shrink in a row too narrow for them, which would cut them off.
    fn keeps(&self, node: &Node, axis: Axis) -> bool {
        if self.greed(node, axis).along(axis) {
            self.spacer.get() && self.spaced(node, axis)
        } else {
            axis == Axis::Row && self.stacked(node) && !self.yields(node)
        }
    }

    /// Whether `node` is a column, row or stack.
    fn stacked(&self, node: &Node) -> bool {
        match node {
            Node::Element(element) => matches!(element.kind.as_str(), "Column" | "Row" | "Stack"),
            Node::Component(reference) => self
                .app
                .component(&reference.component)
                .is_some_and(|component| self.stacked(&component.body)),
            _ => false,
        }
    }

    /// Whether `node` gives up width in a row too narrow for it: text and
    /// what holds it.
    fn yields(&self, node: &Node) -> bool {
        match node {
            Node::Element(element) => match element.kind.as_str() {
                "Text" | "Label" => true,
                "Column" | "Row" | "Stack" | "ForEach" => {
                    element.children.iter().any(|child| self.yields(child))
                }
                _ => false,
            },
            Node::Component(reference) => self
                .app
                .component(&reference.component)
                .is_some_and(|component| self.yields(&component.body)),
            Node::If(node) => node
                .branches
                .iter()
                .flat_map(|(_, body)| body.iter())
                .chain(node.otherwise.iter())
                .any(|node| self.yields(node)),
            Node::IfLet(node) => node
                .then
                .iter()
                .chain(node.otherwise.iter())
                .any(|node| self.yields(node)),
            Node::Match(node) => node
                .arms
                .iter()
                .flat_map(|arm| arm.body.iter())
                .any(|node| self.yields(node)),
        }
    }

    fn push(&self, out: &mut String, node: &Node, axis: Axis) {
        match node {
            Node::Element(element)
                if element.kind != "Query"
                    && element.expr("skeleton").is_some()
                    && element.skeleton.is_some() =>
            {
                let active = element.expr("skeleton").unwrap();
                let skeleton_nodes = element.skeleton.as_ref().unwrap();
                let mut real = element.clone();
                real.props.remove("skeleton");
                real.props.remove("skeleton_count");
                real.skeleton = None;
                let mut skel_out = String::new();
                for child in skeleton_nodes {
                    self.push(&mut skel_out, child, axis);
                }
                let mut real_out = String::new();
                self.push(&mut real_out, &Node::Element(real), axis);
                out.push_str(&format!(
                    "v.extend(b::skeleton_host(c, {}, {}, |c| {{ let mut v: Vec<b::El> = Vec::new(); {skel_out} v }}, |c| {{ let mut v: Vec<b::El> = Vec::new(); {real_out} v }})); ",
                    string(&element.path),
                    self.condition(active),
                ));
            }
            Node::Element(element) if element.kind == "ForEach" => {
                self.for_each(out, element, axis)
            }
            Node::Element(element) if element.kind == "Slot" => {
                for child in &element.children {
                    self.push(out, child, axis);
                }
            }
            Node::Element(element) if element.kind == "Inspector" => {
                // Realized by its enclosing container (`wrap_inspector`).
            }
            Node::Element(element) => {
                let row_axis = if matches!(axis, Axis::Row) {
                    ".in_row()"
                } else {
                    ""
                };
                let ctx = format!(
                    "&c.grown({}){row_axis}{}",
                    self.element_greed(element, axis)
                        .grow(axis, self.keeps(node, axis)),
                    self.corners_of(node)
                );
                let reflow = self.reflow_now.borrow().clone();
                let covering = self.layers.get() && self.covers(node);
                if let Some(code) = self.element(element, &ctx) {
                    let code = if covering {
                        format!("b::cover({code})")
                    } else {
                        code
                    };
                    let code = match reflow {
                        Some(curve) => format!(
                            "b::reflowed(c, {}, {curve}, {code})",
                            string(element.id.as_deref().unwrap_or(&element.path))
                        ),
                        None => code,
                    };
                    self.push_element(out, element, &code);
                }
            }
            Node::Component(reference) => {
                let Some(component) = self.app.component(&reference.component) else {
                    return;
                };
                let mut params = Vec::new();
                for param in &component.params {
                    if !matches!(param.kind, ParamKind::Value { .. }) {
                        continue;
                    }
                    let value = reference.args.iter().find(|(name, _)| *name == param.name);
                    if let Some((_, ComponentArg::Value { expr })) = value {
                        params.push(format!(
                            "({}, {})",
                            string(&param.name),
                            self.expr(expr, Some(&reference.source))
                        ));
                    }
                }
                // Where it is called keeps apart what each call draws.
                let file = std::path::Path::new(&reference.source.file)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let site = format!(
                    "{file}:{}:{}",
                    reference.source.line, reference.source.column
                );
                let prefix = if self.leaving.replace(false) {
                    "l"
                } else {
                    "c"
                };
                let row_axis = if matches!(axis, Axis::Row) {
                    ".in_row()"
                } else {
                    ""
                };
                let call = format!(
                    "{prefix}_{}(&c.child({}, {}, vec![{}]).grown({}){row_axis}{})",
                    component.name,
                    string(&component.name),
                    string(&site),
                    params.join(", "),
                    self.greed(node, axis).grow(axis, self.keeps(node, axis)),
                    self.corners_of(node)
                );
                let code = match self.reflow_now.borrow().clone() {
                    Some(curve) => format!(
                        "b::reflowed(c, {}, {curve}, child)",
                        string(&format!("{}@{site}", component.name))
                    ),
                    None => "child".into(),
                };
                let code = if self.layers.get() && self.covers(node) {
                    format!("b::cover({code})")
                } else {
                    code
                };
                out.push_str(&format!(
                    "if let Some(child) = {call} {{ v.push({code}); }} "
                ));
            }
            Node::If(node)
                if node.branches.iter().any(|(_, body)| self.leaves(body))
                    || self.leaves(&node.otherwise) =>
            {
                self.push_if_leaving(out, node, axis)
            }
            Node::IfLet(node) if self.leaves(&node.then) || self.leaves(&node.otherwise) => {
                self.push_if_let_leaving(out, node, axis)
            }
            Node::Match(node) if node.arms.iter().any(|arm| self.leaves(&arm.body)) => {
                self.push_match_leaving(out, node, axis)
            }
            Node::If(node) => {
                for (index, (condition, body)) in node.branches.iter().enumerate() {
                    if index > 0 {
                        out.push_str("else ");
                    }
                    out.push_str(&format!("if {} {{ ", self.condition(condition)));
                    for node in body {
                        self.push(out, node, axis);
                    }
                    out.push_str("} ");
                }
                if !node.otherwise.is_empty() {
                    out.push_str("else { ");
                    for node in &node.otherwise {
                        self.push(out, node, axis);
                    }
                    out.push_str("} ");
                }
            }
            Node::IfLet(node) => {
                out.push_str(&format!(
                    "if let Some(x) = rt::some({}) {{ let c = &c.with_local({}, x); ",
                    self.expr(&node.value, None),
                    string(&node.var)
                ));
                for node in &node.then {
                    self.push(out, node, axis);
                }
                out.push_str("} ");
                if !node.otherwise.is_empty() {
                    out.push_str("else { ");
                    for node in &node.otherwise {
                        self.push(out, node, axis);
                    }
                    out.push_str("} ");
                }
            }
            Node::Match(node) => {
                out.push_str(&format!(
                    "{{ let m = {}; match rt::tag(&m) {{ ",
                    self.expr(&node.value, None)
                ));
                let mut wildcard = false;
                for arm in &node.arms {
                    match arm.variant {
                        Some(variant) => out.push_str(&format!("Some({variant}) => {{ ")),
                        None => {
                            wildcard = true;
                            out.push_str("_ => { ");
                        }
                    }
                    for binding in &arm.bindings {
                        out.push_str(&format!(
                            "let c = &c.with_local({}, rt::payload(m.clone(), {})); ",
                            string(&binding.name),
                            binding.field
                        ));
                    }
                    for node in &arm.body {
                        self.push(out, node, axis);
                    }
                    out.push_str("} ");
                }
                if !wildcard {
                    out.push_str("_ => {} ");
                }
                out.push_str("} } ");
            }
        }
    }

    fn for_each(&self, out: &mut String, element: &Element, axis: Axis) {
        let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
            element.expr("items"),
            &element.template,
            element.prop("key"),
        ) else {
            self.unsupported("this `ForEach`".into(), Some(&element.source));
            return;
        };
        // Each row's elements; inside a scroll view that rests on items,
        // the runtime wraps them to note where they are.
        let step = element.number("stagger");
        if let Some(step) = step {
            out.push_str(&format!(
                "b::staggered(c, {}, {}, || {{ ",
                string(&format!("{}#stagger", element.path)),
                float(step)
            ));
        }
        // Rows that left stay, where they were, while what of them plays
        // `disappear` leaves.
        let leaves = self.leaves(&element.children);
        let list = string(&element.path);
        out.push_str(&format!(
            "{{ let list = c; for (item, gone) in b::rows(c, {list}, rt::as_list({}), {leaves}, |item| rt::at(item.clone(), &[{field}])) {{ let key = rt::at(item.clone(), &[{field}]); let c = &c.with_local({}, item).with_item(&key); ",
            self.expr(items, Some(&element.source)),
            string(&template.var)
        ));
        if leaves {
            out.push_str(&format!(
                "if gone {{ b::left_row(list, {list}, &key, || {{ "
            ));
            self.push_leaving(out, &element.children, axis);
            out.push_str("}); continue; } ");
        } else {
            out.push_str("let _ = (gone, list); ");
        }
        let item_ctx = if matches!(axis, Axis::Row) {
            "&c.grown(b::Grow::NONE).in_row()".to_string()
        } else {
            format!(
                "&c.grown({})",
                self.children_greed(&element.children, Axis::Column)
                    .grow(Axis::Column, false)
            )
        };
        out.push_str(&format!(
            "b::scroll_items({item_ctx}, key, |c| {{ let mut v: Vec<b::El> = Vec::new(); "
        ));
        for node in &element.children {
            self.push(out, node, axis);
        }
        out.push_str("v }, &mut v); } } ");
        if step.is_some() {
            out.push_str("}); ");
        }
    }

    /// An element's expression, built in context `ctx`; the element's own
    /// context, which its children build in too, adds its local appearance
    /// and a `Stack`'s `enabled`.
    fn element(&self, element: &Element, ctx: &str) -> Option<String> {
        if element.kind != "Query"
            && let (Some(active), Some(skeleton_nodes)) =
                (element.expr("skeleton"), &element.skeleton)
        {
            let mut real = element.clone();
            real.props.remove("skeleton");
            real.props.remove("skeleton_count");
            real.skeleton = None;
            let mut skel_out = String::new();
            for child in skeleton_nodes {
                self.push(&mut skel_out, child, Axis::Column);
            }
            let real_code = self.element(&real, "c")?;
            return Some(format!(
                "b::skeleton_host_one({ctx}, {}, {}, |c| {{ let mut v: Vec<b::El> = Vec::new(); {skel_out} v }}, |c| {real_code})",
                string(&element.path),
                self.condition(active),
            ));
        }
        // Built as it leaves, it plays its `disappear`; what it contains is
        // built as ever.
        let leaving = self.leaving.replace(false);
        let around = self.reflow_now.replace(None);
        let layers = self.layers.replace(false);
        let spacer = self.spacer.replace(false);
        let code = self.element_built(element, ctx, leaving);
        self.spacer.replace(spacer);
        self.layers.replace(layers);
        self.reflow_now.replace(around);
        code
    }

    fn element_built(&self, element: &Element, ctx: &str, leaving: bool) -> Option<String> {
        // Pointer events stand around what the element shows, not in it; a
        // `Button` takes its double click and menu itself.
        let owner = element.has_pointer_events()
            && bern_ir::spec::POINTER_OWNERS.contains(&element.kind.as_str());
        let events = owner.then_some(element);
        let content;
        let element = if owner && element.kind != "Button" {
            content = Element {
                children: element.content().cloned().collect(),
                ..element.clone()
            };
            &content
        } else {
            element
        };
        let Some((_, properties)) = COMPONENTS.iter().find(|(kind, _)| *kind == element.kind)
        else {
            // The target's capability check names the component.
            return None;
        };
        for name in element.props.keys() {
            if !properties.contains(&name.as_str()) && !COMMON.contains(&name.as_str()) {
                self.unsupported(
                    format!("`{}({name}:)`", element.kind),
                    Some(&element.source),
                );
            }
        }
        // Pictures of resources turn; anything else stays still.
        if element.expr("spin").is_some()
            && !(element.kind == "Image" && element.resource("source").is_some())
        {
            self.diagnostics.borrow_mut().push(
                Diagnostic::warning(format!(
                    "the GPUI target turns only an `Image` of a resource: this `{}` stays still",
                    element.kind
                ))
                .at(element.source.clone()),
            );
        }
        let mut scope = ctx.to_string();
        if let Some(appearance) = element.keyword("appearance") {
            scope = format!("&({scope}).with_appearance({})", appearance == "dark");
        }
        if let Some(tint) = element.keyword("tint") {
            scope = format!("&({scope}).with_tint({})", string(tint));
        }
        if element.kind == "Stack"
            && let Some(enabled) = element.expr("enabled")
        {
            scope = format!("&({scope}).with_enabled({})", self.condition(enabled));
        }
        // Text and icons in a styled stack take its foreground.
        if element.kind == "Stack" {
            let style = self.stack_style(element);
            if style != "None" {
                scope = format!("&({scope}).with_surface({style})");
            }
        }
        // A container whose content shows while the pointer is over it.
        if reveals(&element.children) {
            scope = format!("&({scope}).revealing()");
        }
        // The rounded corners its content lies on.
        if let Some(rounding) = self.rounding(element) {
            scope = format!("&({scope}){rounding}");
        }
        let reflow = self.reflow_of(element);
        if let Some(curve) = &reflow {
            self.reflow_next.replace(Some(curve.clone()));
        }
        let code = self.element_code(element);
        self.reflow_next.replace(None);
        let code = code?;
        let code = match events {
            Some(events) => self.pointer_events(events, code),
            None => code,
        };
        let code = match reflow {
            Some(_) => format!("b::reflow_origin({code})"),
            None => code,
        };
        let code = if element.prop("reveal").is_some() {
            format!("b::reveal(c, {code})")
        } else {
            code
        };
        let code = if element.prop("default_focus").is_some() {
            format!(
                "b::focus_on_appear(c, {}, {code})",
                string(element.id.as_deref().unwrap_or(&element.path))
            )
        } else {
            code
        };
        let code = match element.number("idle_area") {
            Some(seconds) => format!(
                "b::idle_area(c, {}, {seconds:?}, {code})",
                string(&format!("{}#idle", element.path))
            ),
            None => code,
        };
        let code = match element.expr("cursor_hidden") {
            Some(hidden) => format!("b::cursor_hidden(c, {}, {code})", self.condition(hidden)),
            None => code,
        };
        let code = if leaving {
            self.left(element, code)
        } else {
            self.moved(element, code)
        };
        // Blurred: what it and its content draw, kept within its box.
        let code = match self.length_value(element, "blur") {
            Some(radius) => format!("b::blur_scope(c, {radius}, |c| {{ {code} }})"),
            None => code,
        };
        // Lit under the pointer, over its blurred picture.
        let code = match element.number("glow") {
            Some(factor) => format!(
                "b::glow(c, {}, &|c: &b::Ctx| {{ {code} }}, {}, {}, {})",
                string(element.id.as_deref().unwrap_or(&element.path)),
                float(factor),
                float(element.number("glow_opacity").unwrap_or(0.4)),
                self.optional_length(element, "corner"),
            ),
            None => code,
        };
        let code = self.wrap_inspector(&element.children, code);
        Some(format!("{{ let c = {scope}; {code} }}"))
    }

    fn paste_field(&self, element: &Element) -> String {
        match element.field("paste") {
            Some(field) => format!(
                "Some({})",
                field_ref(self.session_index(&field.session), field.field)
            ),
            None => "None".into(),
        }
    }

    fn wrap_inspector(&self, children: &[Node], body: String) -> String {
        let inspector = children.iter().find_map(|node| match node {
            Node::Element(child) if child.kind == "Inspector" => Some(child),
            _ => None,
        });
        let Some(inspector) = inspector else {
            return body;
        };
        let Some(presented) = inspector.field("presented") else {
            return body;
        };
        let width = self.optional_length(inspector, "width");
        let panel = self.children(&inspector.children, Axis::Column);
        format!(
            "b::inspector(c, {}, {width}, {body}, {panel})",
            field_ref(self.session_index(&presented.session), presented.field)
        )
    }

    /// A query's lease belongs to the page even when the element (including
    /// any placement or decoration around it) is absent. Used at roots too.
    fn present_element(&self, element: &Element, item: &str) -> Option<String> {
        if element.kind != "Query" {
            return None;
        }
        let call = element.query("query").expect("typed query");
        let args = call
            .args
            .iter()
            .map(|arg| self.expr(arg, Some(&element.source)))
            .collect::<Vec<_>>()
            .join(", ");
        let id = string(element.id.as_deref().unwrap_or(&element.path));
        let guard = element
            .query_presentation()
            .map_or_else(String::new, |when| {
                format!(".filter(|_| {})", self.condition(when))
            });
        Some(format!(
            "b::own_query(c, {id}, {}, vec![{args}]){guard}.map(|bern_owned_query| {item})",
            call.query
        ))
    }

    fn push_element(&self, out: &mut String, element: &Element, item: &str) {
        if let Some(optional) = self.present_element(element, item) {
            out.push_str(&format!("v.extend({optional}); "));
        } else {
            out.push_str(&format!("v.push({item}); "));
        }
    }

    /// An element built in context `c`.
    fn element_code(&self, element: &Element) -> Option<String> {
        let at = Some(&element.source);
        let id = || string(element.id.as_deref().unwrap_or(&element.path));
        let text = |name: &str| {
            element
                .text(name)
                .map(|text| self.text(text, at))
                .unwrap_or_else(|| "String::new()".into())
        };
        let optional_text = |name: &str| match element.text(name) {
            Some(text) => format!("Some({})", self.text(text, at)),
            None => "None".into(),
        };
        let column = |nodes: &[Node]| self.children(nodes, Axis::Column);
        let shape = || match element.keyword("shape") {
            Some("capsule") => "b::Shape::Capsule",
            Some("chip") => "b::Shape::Chip",
            _ => "b::Shape::Default",
        };
        Some(match element.kind.as_str() {
            "Column" | "Row" | "Flow" => {
                if element.kind == "Row"
                    && let Some(each) = bern_ir::lazy_row_items(element)
                    && let (Some(items), Some(template), Some(Prop::Key { field, .. })) =
                        (each.expr("items"), &each.template, each.prop("key"))
                {
                    let mut body = String::new();
                    for node in &each.children {
                        self.push(&mut body, node, Axis::Row);
                    }
                    let leaves = self.leaves(&each.children);
                    let list = string(&each.path);
                    let mut leaving = String::new();
                    if leaves {
                        self.push_leaving(&mut leaving, &each.children, Axis::Row);
                    }
                    let row = format!(
                        "|c: &b::Ctx, item: &V, gone: bool| {{ let list = c; let key = rt::at(item.clone(), &[{field}]); let c = &c.with_local({}, item.clone()).with_item(&key); let mut v: Vec<b::El> = Vec::new(); if gone {{ b::left_row(list, {list}, &key, || {{ {leaving} }}); return v; }} b::scroll_items(c, key, |c| {{ let mut v: Vec<b::El> = Vec::new(); {body} v }}, &mut v); v }}",
                        string(&template.var),
                    );
                    let lazy = format!(
                        "b::lazy_row(c, {}, {}, b::rows(c, {list}, rt::as_list({}), {leaves}, |item| rt::at(item.clone(), &[{field}])), |item| rt::at(item.clone(), &[{field}]), {row})",
                        string(&element.path),
                        self.flex(element),
                        self.expr(items, Some(&element.source)),
                    );
                    return Some(
                        match each.number("stagger").or_else(|| element.number("stagger")) {
                            Some(step) => format!(
                                "b::staggered(c, {}, {}, || {lazy})",
                                string(&format!("{}#stagger", element.path)),
                                float(step)
                            ),
                            None => lazy,
                        },
                    );
                }
                let axis = if element.kind == "Column" {
                    Axis::Column
                } else {
                    Axis::Row
                };
                let along = match element.kind.as_str() {
                    "Column" => Along::Column,
                    "Row" => Along::Row,
                    _ => Along::None,
                };
                format!(
                    "b::{}(c, {}, {})",
                    element.kind.to_ascii_lowercase(),
                    self.flex(element),
                    self.staggered(element, self.children_along(&element.children, axis, along))
                )
            }
            "Stack" => {
                let under_bars = element.prop("under_bars").is_some();
                let children = self.staggered(
                    element,
                    self.children_along(&element.children, Axis::Column, Along::Layers),
                );
                // Its layers reach under the title bar, where a toolbar keeps
                // clear of the title bar's buttons and nested `Stack(under_bars:)`
                // sees `c.is_under_bars()` so `-title_bar` is applied only once.
                let children = if under_bars {
                    format!("{{ let c = &c.under_bars(); {children} }}")
                } else {
                    children
                };
                let stack_key = string(&format!("stack.hover.{}", element.path));
                if self.stack_has_hover_scale(element) {
                    format!(
                        "b::stack_with(c, b::Layers {{ key: {stack_key}, under_bars: {under_bars}, align: b::Align::{}, width: {}, height: {}, style: {} }}, |c: &b::Ctx| {children})",
                        stack_align(element.keyword("align")),
                        self.length(element, "width"),
                        self.length(element, "height"),
                        self.stack_style(element),
                    )
                } else {
                    format!(
                        "b::stack(c, b::Layers {{ key: {stack_key}, under_bars: {under_bars}, align: b::Align::{}, width: {}, height: {}, style: {} }}, {children})",
                        stack_align(element.keyword("align")),
                        self.length(element, "width"),
                        self.length(element, "height"),
                        self.stack_style(element),
                    )
                }
            }
            "ScrollView" => {
                let horizontal = element.keyword("axis") == Some("horizontal");
                let children = self.children(
                    &element.children,
                    if horizontal { Axis::Row } else { Axis::Column },
                );
                let snap = match element.keyword("snap") {
                    Some("start") => "Start",
                    Some("center") => "Center",
                    _ => "None",
                };
                let position = element.field("position");
                let open_at = match element.number("open_at") {
                    Some(at) => format!("Some({})", float(at)),
                    None => "None".into(),
                };
                let open_center = match element.expr("open_center") {
                    Some(center) => format!("Some(rt::as_f64(&{}) as f32)", self.expr(center, at)),
                    None => match element.number("open_center") {
                        Some(center) => format!("Some({})", float(center)),
                        None => "None".into(),
                    },
                };
                let anchor = match element.number("anchor") {
                    Some(anchor) => format!("Some({})", float(anchor)),
                    None => "None".into(),
                };
                let browsing = match element.field("browsing") {
                    Some(field) => format!(
                        "Some({})",
                        field_ref(self.session_index(&field.session), field.field)
                    ),
                    None => "None".into(),
                };
                let page = match element.field("page") {
                    Some(field) => format!(
                        "Some({})",
                        field_ref(self.session_index(&field.session), field.field)
                    ),
                    None => "None".into(),
                };
                let cross_wheel = element.keyword("wheel") == Some("cross");
                let drag_scroll = match element.expr("drag_scroll") {
                    Some(expr) => self.condition(expr),
                    None => "false".into(),
                };
                let restore_key = match element.expr("restore_key") {
                    Some(expr) => format!("Some(rt::key_text(&{}))", self.expr(expr, at)),
                    None => "None".into(),
                };
                let scroll_to = match element.expr("scroll_to") {
                    Some(expr) => format!("Some({})", self.expr(expr, at)),
                    None => "None".into(),
                };
                let scroll_key = match element.expr("scroll_key") {
                    Some(expr) => format!("Some({})", self.expr(expr, at)),
                    None => "None".into(),
                };
                let clip = match element.expr("clip") {
                    Some(expr) => format!("Some({})", self.condition(expr)),
                    None => "None".into(),
                };
                if snap == "None"
                    && position.is_none()
                    && open_at == "None"
                    && open_center == "None"
                    && browsing == "None"
                    && page == "None"
                    && !cross_wheel
                    && element.prop("drag_scroll").is_none()
                    && restore_key == "None"
                    && scroll_to == "None"
                    && element.prop("clip").is_none()
                {
                    // What follows scrolling inside measures itself against
                    // the view.
                    format!(
                        "{{ let content = {{ let c = &c.within_scroll(b::scroll_key(c, {path}), {horizontal}); {children} }}; b::scroll(c, {path}, {horizontal}, content) }}",
                        path = string(&element.path)
                    )
                } else {
                    // The rows of the first lists inside are its items.
                    format!(
                        "{{ let items = b::scroll_key(c, {path}); let content = {{ let c = &c.in_scroll(Some(items.clone())).within_scroll(items, {horizontal}); {children} }}; b::scroll_view(c, {path}, b::ScrollProps {{ horizontal: {horizontal}, snap: b::Snap::{snap}, position: {}, open_at: {open_at}, open_center: {open_center}, arrival: {arrival}, anchor: {anchor}, browsing: {browsing}, page: {page}, cross_wheel: {cross_wheel}, drag_scroll: {drag_scroll}, restore_key: {restore_key}, scroll_to: {scroll_to}, scroll_key: {scroll_key}, clip: {clip} }}, content) }}",
                        match position {
                            Some(field) => format!(
                                "Some({})",
                                field_ref(self.session_index(&field.session), field.field)
                            ),
                            None => "None".into(),
                        },
                        path = string(&element.path),
                        arrival = element.keyword("arrival") == Some("nudge"),
                    )
                }
            }
            "Spacer" => "b::spacer(c)".into(),
            "Grid" => {
                let props = format!(
                    "b::GridProps {{ min_width: {}, gap: {}, row_gap: {}, pad: b::Pad {{ all: {}, x: {}, y: {} }}, cell_ratio: {}, cell_extra: {}, align: {} }}",
                    self.number(element, "min_width", 120.0),
                    self.number(element, "gap", 0.0),
                    self.optional_length(element, "row_gap"),
                    self.number(element, "padding", 0.0),
                    self.optional_length(element, "padding_x"),
                    self.optional_length(element, "padding_y"),
                    match element.number("cell_ratio") {
                        Some(ratio) => format!("Some({})", float(ratio)),
                        None => "None".into(),
                    },
                    self.number(element, "cell_extra", 0.0),
                    // A list lowered from a column places its rows as the
                    // column would.
                    match bern_ir::lowered_list_align(element) {
                        Some("center") => "Some(b::Align::Center)",
                        Some("trailing") => "Some(b::Align::Trailing)",
                        Some(_) => "Some(b::Align::Leading)",
                        None => "None",
                    },
                );
                // A grid of one `ForEach` builds, in a scroll view, only
                // the rows near what is in sight.
                if let Some(each) = bern_ir::lazy_grid_items(element)
                    && let (Some(items), Some(template), Some(Prop::Key { field, .. })) =
                        (each.expr("items"), &each.template, each.prop("key"))
                {
                    let mut body = String::new();
                    for node in &each.children {
                        self.push(&mut body, node, Axis::Column);
                    }
                    // Rows that left stay, where they were, while what of
                    // them plays `disappear` leaves.
                    let leaves = self.leaves(&each.children);
                    let list = string(&each.path);
                    let mut leaving = String::new();
                    if leaves {
                        self.push_leaving(&mut leaving, &each.children, Axis::Column);
                    }
                    let row = format!(
                        "|c: &b::Ctx, item: &V, gone: bool| {{ let list = c; let key = rt::at(item.clone(), &[{field}]); let c = &c.with_local({}, item.clone()).with_item(&key); let mut v: Vec<b::El> = Vec::new(); if gone {{ b::left_row(list, {list}, &key, || {{ {leaving} }}); return v; }} b::scroll_items(c, key, |c| {{ let mut v: Vec<b::El> = Vec::new(); {body} v }}, &mut v); v }}",
                        string(&template.var),
                    );
                    let grid = format!(
                        "b::lazy_grid(c, {}, {props}, b::rows(c, {list}, rt::as_list({}), {leaves}, |item| rt::at(item.clone(), &[{field}])), |item| rt::at(item.clone(), &[{field}]), {row})",
                        string(&element.path),
                        self.expr(items, Some(&element.source)),
                    );
                    return Some(
                        match each.number("stagger").or_else(|| element.number("stagger")) {
                            Some(step) => format!(
                                "b::staggered(c, {}, {}, || {grid})",
                                string(&format!("{}#stagger", element.path)),
                                float(step)
                            ),
                            None => grid,
                        },
                    );
                }
                format!(
                    "b::grid(c, {}, {props}, {})",
                    string(&element.path),
                    self.staggered(element, self.children(&element.children, Axis::Column))
                )
            }
            "Divider" => "b::divider(c)".into(),
            "Video" => {
                let controls = element.keyword("controls") != Some("none");
                let (source, player) = match (element.expr("source"), element.prop("player")) {
                    (Some(source), _) => (
                        format!("Some({})", self.expr(source, at)),
                        "None".to_string(),
                    ),
                    (None, Some(Prop::Player { id })) => {
                        ("None".to_string(), format!("Some({})", string(id)))
                    }
                    _ => ("None".to_string(), "None".to_string()),
                };
                format!(
                    "b::video(c, {}, b::VideoProps {{ player: {player}, source: {source}, label: {}, fit: {}, corner: {}, controls: {controls} }})",
                    id(),
                    text("label"),
                    match element.keyword("fit") {
                        Some("cover") => 1,
                        Some("fill") => 2,
                        _ => 0,
                    },
                    self.number(element, "corner", 0.0),
                )
            }
            "FocusRegion" => format!(
                "b::focus_region(c, {}, {})",
                string(&element.path),
                column(&element.children)
            ),
            "WindowDragArea" => format!("b::window_drag_area(c, {})", column(&element.children)),
            "ScreenBrightness" => {
                let Some(available) = element.field("available") else {
                    self.unsupported(
                        "a `ScreenBrightness` without an availability draft".into(),
                        at,
                    );
                    return None;
                };
                format!(
                    "b::screen_brightness(c, {}, {})",
                    string(&element.path),
                    field_ref(self.session_index(&available.session), available.field)
                )
            }
            "DoubleTap" | "WheelUp" | "WheelDown" | "Hover" | "OnCommit" => return None,
            "NativeView" => return self.native_view_code(element),
            "Swipe" => {
                let Some(field) = element.field("value") else {
                    self.unsupported("a `Swipe` without a draft".into(), at);
                    return None;
                };
                let content: Vec<_> = element
                    .children
                    .iter()
                    .filter(
                        |node| !matches!(node, Node::Element(child) if child.kind == "OnCommit"),
                    )
                    .cloned()
                    .collect();
                let commit = element
                    .children
                    .iter()
                    .find_map(|node| match node {
                        Node::Element(child) if child.kind == "OnCommit" => {
                            Some(self.action(child))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "None".into());
                let active = element
                    .field("active")
                    .map(|field| {
                        format!(
                            "Some({})",
                            field_ref(self.session_index(&field.session), field.field)
                        )
                    })
                    .unwrap_or_else(|| "None".into());
                format!(
                    "b::swipe(c, {}, {}, {}, b::SwipeProps {{ min: {}, max: {}, horizontal: {}, distance: {}, track: {}, continuous: {}, active: {} }}, {}, {}, {})",
                    id(),
                    text("label"),
                    field_ref(self.session_index(&field.session), field.field),
                    self.number(element, "min", 0.0),
                    self.number(element, "max", 1.0),
                    element.keyword("axis") == Some("horizontal"),
                    self.number(element, "distance", 300.0),
                    element.keyword("track") == Some("true"),
                    element.prop("continuous").is_some(),
                    active,
                    self.action(element),
                    commit,
                    column(&content)
                )
            }
            "Pinch" => {
                let Some(field) = element.field("value") else {
                    self.unsupported("a `Pinch` without a draft".into(), at);
                    return None;
                };
                format!(
                    "b::pinch(c, {}, {}, {}, {}, {}, {}, {})",
                    id(),
                    text("label"),
                    field_ref(self.session_index(&field.session), field.field),
                    float(element.number("min").unwrap_or(0.0)),
                    float(element.number("max").unwrap_or(1.0)),
                    self.action(element),
                    column(&element.children)
                )
            }
            "SplitButton" => {
                let model = self.model(element, "checked")?;
                format!(
                    "b::split_button(c, {}, {}, {model}, b::SplitProps {{ icon: {}, shape: {}, height: {}, more_label: {}, shortcut: {} }}, || {})",
                    id(),
                    text("label"),
                    self.icon(element.icon("icon")),
                    shape(),
                    self.optional_length(element, "height"),
                    text("more_label"),
                    self.shortcut(element),
                    self.children_along(&element.children, Axis::Column, Along::Column)
                )
            }
            "PreviewList" => {
                let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
                    element.expr("items"),
                    &element.template,
                    element.prop("key"),
                ) else {
                    self.unsupported("this `PreviewList`".into(), at);
                    return None;
                };
                format!(
                    "b::preview_list(c, {}, rt::as_list({}), {field}, b::PreviewProps {{ item_height: {}, gap: {}, more_height: {} }}, &|c: &b::Ctx, item: V| {{ let c = &c.with_local({}, item); {} }})",
                    string(&element.path),
                    self.expr(items, at),
                    float(element.number("item_height").unwrap_or(44.0)),
                    float(element.number("gap").unwrap_or(0.0)),
                    float(element.number("more_height").unwrap_or(22.0)),
                    string(&template.var),
                    column(&element.children)
                )
            }
            "Accordion" => format!(
                "b::accordion(c, b::AccordionProps {{ id: {}, motion: {}, selected: rt::as_f64(&{}) as usize, collapsed_width: {}, height: {}, gap: {}, corner: {} }}, {})",
                string(&element.path),
                match element.keyword("animate") {
                    Some(token) => format!("Some({})", self.curve(token)),
                    None => "None".into(),
                },
                element
                    .expr("selected")
                    .map(|selected| self.expr(selected, at))
                    .unwrap_or_else(|| "V::Int(0)".into()),
                self.number(element, "collapsed_width", 80.0),
                self.optional_length(element, "height"),
                self.number(element, "gap", 0.0),
                self.number(element, "corner", 0.0),
                self.children(&element.children, Axis::Row)
            ),
            "Toolbar" => {
                // Items before the first `Spacer` stand at the leading end.
                let split = element.children.iter().position(
                    |node| matches!(node, Node::Element(child) if child.kind == "Spacer"),
                );
                let (leading, trailing) = match split {
                    Some(at) => (&element.children[..at], &element.children[at + 1..]),
                    None => (&element.children[..0], &element.children[..]),
                };
                format!(
                    "{{ let c = &c.in_toolbar(true); b::toolbar(c, {}, {}) }}",
                    self.children(leading, Axis::Row),
                    self.children(trailing, Axis::Row)
                )
            }
            "Search" => {
                let Some(field) = element.field("value") else {
                    self.unsupported("a `Search` without a draft".into(), at);
                    return None;
                };
                let number = |name: &str| match element.number(name) {
                    Some(value) => format!("Some({})", float(value)),
                    None => "None".into(),
                };
                format!(
                    "b::search(c, {}, {}, b::SearchProps {{ prompt: {}, panel_prompt: {}, palette: {}, icon_only: {}, width: {}, height: {}, font_size: {}, suggest: {}, shortcut: {}, auto_focus: {} }}, {}, {})",
                    id(),
                    field_ref(self.session_index(&field.session), field.field),
                    text("prompt"),
                    optional_text("panel_prompt"),
                    element.keyword("style") == Some("palette"),
                    element.keyword("display") == Some("icon"),
                    number("width"),
                    number("height"),
                    number("font_size"),
                    element.prop("suggest").is_some(),
                    self.shortcut(element),
                    element.keyword("auto_focus") == Some("true"),
                    self.action(element),
                    if element.children.is_empty() {
                        "None".to_string()
                    } else {
                        format!("Some(&|c: &b::Ctx| {})", column(&element.children))
                    }
                )
            }
            "SearchItem" => format!(
                "b::search_item(c, {}, b::SearchItemProps {{ label: {}, icon: {}, detail: {}, hint: {}, navigation: {}, pick: {} }}, {}, {})",
                id(),
                text("label"),
                self.icon(element.icon("icon")),
                optional_text("detail"),
                optional_text("hint"),
                match element.expr("navigation") {
                    Some(navigation) => self.condition(navigation),
                    None => "true".into(),
                },
                self.pick(element),
                self.action(element),
                if element.children.is_empty() {
                    "None".to_string()
                } else {
                    format!("Some({})", column(&element.children))
                }
            ),
            "Query" => {
                let template = element.template.as_ref()?;
                let (header, body) = element.query_children();
                let props = format!(
                    "b::QueryProps {{ loading: {}, failed: {}, empty: {}, icon: {} }}",
                    optional_text("loading"),
                    optional_text("failed"),
                    optional_text("empty"),
                    self.icon(element.icon("icon"))
                );
                let success = format!(
                    "|c: &b::Ctx, data: V| {{ let c = &c.with_local({}, data); {} }}",
                    string(&template.var),
                    column(body)
                );
                let header_fn = match header {
                    Some(header) => format!("|c: &b::Ctx| {}", column(header)),
                    None => "|_: &b::Ctx| Vec::new()".to_string(),
                };
                match &element.skeleton {
                    Some(skeleton_nodes) => format!(
                        "bern_owned_query.present_with_skeleton(c, {props}, {header_fn}, Some(|c: &b::Ctx| {}), {success})",
                        column(skeleton_nodes)
                    ),
                    None => match header {
                        Some(header) => format!(
                            "bern_owned_query.present_with_header(c, {props}, |c: &b::Ctx| {}, {success})",
                            column(header)
                        ),
                        None => format!("bern_owned_query.present(c, {props}, {success})"),
                    },
                }
            }
            "WindowButtons" => format!(
                "b::window_buttons(c, {})",
                element.keyword("edge") == Some("trailing")
            ),
            "List" => {
                if let (Some(items), Some(Prop::Key { field: key_idx, .. }), Some(template)) = (
                    element.expr("items"),
                    element.prop("key"),
                    &element.template,
                ) {
                    let var = string(&template.var);
                    let row_body = column(&element.children);
                    format!(
                        "{{ let mut rows: Vec<b::El> = Vec::new(); for item in rt::as_list({}) {{ let key = rt::key_text(&rt::at(item.clone(), &[{key_idx}])); let c = &c.with_key(key).with_local({var}, item); rows.extend({row_body}); }} b::list(c, rows) }}",
                        self.expr(items, at)
                    )
                } else {
                    format!("b::list(c, {})", column(&element.children))
                }
            }
            "Table" => {
                let items = element.expr("items")?;
                let Some(Prop::Key { field: key_idx, .. }) = element.prop("key") else {
                    return None;
                };
                let var = element
                    .template
                    .as_ref()
                    .map(|t| t.var.as_str())
                    .unwrap_or("item");
                let selection = match element.field("selection") {
                    Some(field) => format!(
                        "Some({})",
                        field_ref(self.session_index(&field.session), field.field)
                    ),
                    None => "None".into(),
                };
                let mut cols = Vec::new();
                let mut table_menu = "None".to_string();
                for node in &element.children {
                    if let Node::Element(child) = node {
                        match child.kind.as_str() {
                            "TableColumn" => {
                                let cat = Some(&child.source);
                                let title = child
                                    .text("title")
                                    .map(|t| self.text(t, cat))
                                    .unwrap_or_else(|| "String::new()".into());
                                let width = self.optional_length(child, "width");
                                let sorted = child
                                    .expr("sorted")
                                    .map(|e| self.condition(e))
                                    .unwrap_or_else(|| "false".into());
                                let descending = child
                                    .expr("descending")
                                    .map(|e| self.condition(e))
                                    .unwrap_or_else(|| "false".into());
                                let sort = self.action(child);
                                let cell = child
                                    .children
                                    .first()
                                    .and_then(|n| match n {
                                        Node::Element(el) => self.element(el, "c"),
                                        _ => None,
                                    })
                                    .unwrap_or_else(|| {
                                        format!(
                                            "b::row(c, b::Flex::default(), {})",
                                            self.children(&child.children, Axis::Row)
                                        )
                                    });
                                cols.push(format!(
                                    "b::TableColumnDef {{ title: {title}, width: {width}, sorted: {sorted}, descending: {descending}, sort: {sort}, cell: std::rc::Rc::new(|c: &b::Ctx| {cell}) }}"
                                ));
                            }
                            "TableMenu" => {
                                table_menu = format!(
                                    "Some(std::rc::Rc::new(|c: &b::Ctx| {}))",
                                    self.menu_entries(&child.children)
                                );
                            }
                            _ => {}
                        }
                    }
                }
                format!(
                    "{{ let rows: Vec<b::TableRowData> = rt::as_list({}).into_iter().map(|item| {{ let key_value = rt::at(item.clone(), &[{key_idx}]); let key_text = rt::key_text(&key_value); b::TableRowData {{ key_text, key_value, item }} }}).collect(); b::table(c, {}, b::TableProps {{ label: {}, selection: {selection} }}, rows, vec![{}], {}, {}, {table_menu}) }}",
                    self.expr(items, at),
                    id(),
                    text("label"),
                    cols.join(", "),
                    string(var),
                    self.action(element),
                )
            }
            "Marquee" => {
                let mut extra = String::new();
                let mut omitted = false;
                match element.keyword("mode") {
                    Some("overflow") => extra.push_str(", mode: b::MarqueeProps::MODE_OVERFLOW"),
                    Some("ticker") => extra.push_str(", mode: b::MarqueeProps::MODE_TICKER"),
                    Some(other) => {
                        self.unsupported(format!("`Marquee(mode: {other})`"), at);
                        omitted = true;
                    }
                    None => omitted = true,
                }
                match element.keyword("align") {
                    Some("leading") => extra.push_str(", align: b::MarqueeProps::ALIGN_LEADING"),
                    Some("center") => extra.push_str(", align: b::MarqueeProps::ALIGN_CENTER"),
                    Some("trailing") => extra.push_str(", align: b::MarqueeProps::ALIGN_TRAILING"),
                    Some(other) => {
                        self.unsupported(format!("`Marquee(align: {other})`"), at);
                        omitted = true;
                    }
                    None => omitted = true,
                }
                match element.expr("reset_key") {
                    Some(expr) => extra.push_str(&format!(
                        ", reset_key: Some(rt::key_text(&{}))",
                        self.expr(expr, at)
                    )),
                    None => omitted = true,
                }
                if omitted {
                    extra.push_str(", ..Default::default()");
                }
                format!(
                    "b::marquee(c, {}, b::MarqueeProps {{ duration: {}, phase: {}, paused: {}, opacity: {}{extra} }}, {})",
                    id(),
                    self.length_value(element, "duration")
                        .unwrap_or_else(|| "12.0".into()),
                    float(element.number("phase").unwrap_or(0.0)),
                    element
                        .expr("paused")
                        .map(|e| self.condition(e))
                        .unwrap_or_else(|| "false".into()),
                    element
                        .expr("opacity")
                        .map(|e| format!("(rt::as_f64(&{}) as f32)", self.expr(e, at)))
                        .or_else(|| element.number("opacity").map(float))
                        .unwrap_or_else(|| "1.0".into()),
                    self.children(&element.children, Axis::Row),
                )
            }
            "Text" => {
                let streaming = match element.expr("streaming") {
                    Some(streaming) => format!(
                        ", streaming: {}, stream_key: Some(c.key({}))",
                        self.condition(streaming),
                        string(&element.path)
                    ),
                    None => ", ..Default::default()".into(),
                };
                format!(
                    "b::text(c, {}, b::TextProps {{ style: b::TextStyle::{}, emphasis: b::Emphasis::{}, lines: {}, size: {}, color: {}, line_height: {}, markdown: {}, mark: {}, bold: {}, ruby: {}, selectable: {}, lit: {}, lit_path: {}, lit_clock: {}, lit_since: {}, effect: {}, font_family: {}, align: {}{streaming} }})",
                    text("content"),
                    pascal(element.keyword("style").unwrap_or("body")),
                    pascal(element.keyword("emphasis").unwrap_or("primary")),
                    match element.prop("lines") {
                        Some(Prop::Number { value }) if *value > 0.0 => {
                            format!("Some({})", value.max(1.0) as usize)
                        }
                        Some(Prop::Number { .. }) => "None".into(),
                        Some(Prop::Expr { expr }) => format!(
                            "Some(rt::as_f64(&{})).filter(|v| *v > 0.0).map(|v| v.max(1.0) as usize)",
                            self.expr(expr, at)
                        ),
                        _ => "None".into(),
                    },
                    self.optional_length(element, "font_size"),
                    self.text_color(element),
                    self.optional_length(element, "line_height"),
                    element.prop("markdown").is_some(),
                    match element.keyword("mark") {
                        Some(role) => format!("Some({})", string(role)),
                        None => "None".into(),
                    },
                    match element.expr("bold") {
                        Some(bold) => self.condition(bold),
                        None => "false".into(),
                    },
                    element
                        .expr("ruby")
                        .map(|expr| format!("Some(rt::plain(&{}))", self.expr(expr, at)))
                        .unwrap_or_else(|| "None".into()),
                    element.keyword("selectable") == Some("true"),
                    match (element.expr("lit"), element.number("lit")) {
                        (Some(expr), _) => format!("Some(rt::as_f64(&{}))", self.expr(expr, at)),
                        (None, Some(n)) => format!("Some({n:?})"),
                        (None, None) => "None".into(),
                    },
                    optional_text("lit_path"),
                    match (element.expr("lit_clock"), element.number("lit_clock")) {
                        (Some(expr), _) => format!("Some(rt::as_f64(&{}))", self.expr(expr, at)),
                        (None, Some(n)) => format!("Some({n:?})"),
                        (None, None) => "None".into(),
                    },
                    match (element.expr("lit_since"), element.number("lit_since")) {
                        (Some(expr), _) => format!("Some(rt::as_f64(&{}))", self.expr(expr, at)),
                        (None, Some(n)) => format!("Some({n:?})"),
                        (None, None) => "None".into(),
                    },
                    element
                        .expr("effect")
                        .map(|expr| format!("Some(rt::plain(&{}))", self.expr(expr, at)))
                        .unwrap_or_else(|| "None".into()),
                    element
                        .expr("font_family")
                        .map(|expr| format!("Some(rt::plain(&{}))", self.expr(expr, at)))
                        .unwrap_or_else(|| "None".into()),
                    match element.keyword("align") {
                        Some("leading") => "Some(b::gpui::TextAlign::Left)",
                        Some("center") => "Some(b::gpui::TextAlign::Center)",
                        Some("trailing") => "Some(b::gpui::TextAlign::Right)",
                        Some(other) => {
                            self.unsupported(format!("`Text(align: {other})`"), at);
                            "None"
                        }
                        None => "None",
                    },
                )
            }
            "Label" => format!(
                "b::label(c, {}, {}, b::TextStyle::{}, {}, {}, {})",
                text("title"),
                self.icon(element.icon("icon")),
                pascal(element.keyword("style").unwrap_or("body")),
                match element.keyword("color") {
                    Some(color) => format!("Some({})", string(color)),
                    None => "None".into(),
                },
                self.optional_length(element, "font_size"),
                element.keyword("display") == Some("icon"),
            ),
            "Svg" => {
                let fit = match element.keyword("fit") {
                    Some("cover") | Some("fill_width") => "Cover",
                    Some("fill") | Some("stretch") => "Fill",
                    _ => "Contain",
                };
                format!(
                    "b::svg(c, b::SvgProps {{ element: {}, source: {}, label: {}, width: {}, height: {}, fit: b::Fit::{fit}, playing: {}, speed: {}, restart: {}, interactive: {} }})",
                    string(&element.path),
                    string(element.resource("source").unwrap_or_default()),
                    optional_text("label"),
                    self.length_value(element, "width")
                        .unwrap_or_else(|| "0.0".into()),
                    self.length_value(element, "height")
                        .unwrap_or_else(|| "0.0".into()),
                    element
                        .expr("playing")
                        .map(|e| format!("rt::truthy(&{})", self.expr(e, at)))
                        .unwrap_or_else(|| "true".into()),
                    element
                        .expr("speed")
                        .map(|e| format!("rt::as_f64(&{})", self.expr(e, at)))
                        .unwrap_or_else(|| "1.0".into()),
                    element
                        .expr("restart")
                        .map(|e| format!("rt::as_f64(&{})", self.expr(e, at)))
                        .unwrap_or_else(|| "0.0".into()),
                    element.keyword("interactive").unwrap_or("true"),
                )
            }
            "Image" => {
                let fit = match element.keyword("fit") {
                    Some("cover") | Some("fill_width") => "Cover",
                    Some("fill") | Some("stretch") => "Fill",
                    _ => "Contain",
                };
                let template = element.keyword("rendering") == Some("template");
                let aspect = match element.number("aspect") {
                    Some(aspect) => format!("Some({})", float(aspect)),
                    None => "None".into(),
                };
                // Without a size it covers the room its container gives.
                let covers = ["width", "height", "aspect"]
                    .iter()
                    .all(|name| element.prop(name).is_none());
                let placeholder = if element.has_content() {
                    format!(
                        "Some(std::rc::Rc::new({{ let c = c.clone(); move || {{ let c = &c; {} }} }}))",
                        self.children(&element.children, Axis::Column)
                    )
                } else {
                    "None".into()
                };
                let Some(source) = element.resource("source") else {
                    let source = element.expr("source")?;
                    return Some(format!(
                        "b::image_url(c, rt::url(&{}), {}, {}, {}, b::Fit::{fit}, {template}, {aspect}, {}, {covers}, {placeholder}, {})",
                        self.expr(source, at),
                        self.optional_length(element, "width"),
                        self.optional_length(element, "height"),
                        self.optional_length(element, "corner"),
                        self.optional_length(element, "saturation"),
                        string(&element.path),
                    ));
                };
                // GPUI turns pictures of resources only (`check` warns of
                // the rest).
                let spin = match element.expr("spin") {
                    Some(when) => format!(
                        "Some(({}, b::Spin {{ on: rt::truthy(&{}), period: {} }}))",
                        string(&element.path),
                        self.expr(when, at),
                        float(element.number("spin_period").unwrap_or(1.0))
                    ),
                    None => "None".into(),
                };
                format!(
                    "b::image(c, {}, {}, {}, {}, {}, b::Fit::{fit}, {template}, {aspect}, {}, {spin}, {covers}, {placeholder}, {})",
                    string(source),
                    match element.resource("dark_source") {
                        Some(dark) => format!("Some({})", string(dark)),
                        None => "None".into(),
                    },
                    self.optional_length(element, "width"),
                    self.optional_length(element, "height"),
                    self.optional_length(element, "corner"),
                    self.optional_length(element, "saturation"),
                    string(&element.path),
                )
            }
            "Skeleton" => {
                let shape = match element.keyword("shape") {
                    Some("capsule") => "b::SkeletonShape::Capsule",
                    Some("circle") => "b::SkeletonShape::Circle",
                    _ => "b::SkeletonShape::Rect",
                };
                let base_opacity = element.number("opacity").unwrap_or_else(|| {
                    match element.keyword("tone").unwrap_or("media") {
                        "primary" => 0.09,
                        "secondary" => 0.06,
                        _ => 0.07,
                    }
                });
                let corner = self
                    .length_value(element, "corner")
                    .unwrap_or_else(|| "8.0".into());
                let fraction = match element.number("fraction") {
                    Some(f) => format!("Some({})", float(f)),
                    None => "None".into(),
                };
                let aspect = match element.number("aspect") {
                    Some(a) => format!("Some({})", float(a)),
                    None => "None".into(),
                };
                format!(
                    "b::skeleton(c, b::SkeletonProps {{ width: {}, height: {}, fraction: {fraction}, max_width: {}, aspect: {aspect}, corner: {corner}, shape: {shape}, base_opacity: {}, pulse: {} }})",
                    self.optional_length(element, "width"),
                    self.optional_length(element, "height"),
                    self.optional_length(element, "max_width"),
                    float(base_opacity),
                    element.keyword("pulse") != Some("false"),
                )
            }
            "Progress"
                if element.keyword("style") == Some("ring")
                    && let Some(value) = element.expr("value") =>
            {
                format!(
                    "b::progress_ring(c, rt::as_f64(&{}), {}, {}, {})",
                    self.expr(value, at),
                    element
                        .number("total")
                        .map(|total| format!("{total:?}"))
                        .unwrap_or_else(|| "1.0".into()),
                    self.length_value(element, "width")
                        .unwrap_or_else(|| "24.0".into()),
                    float(element.number("stroke_width").unwrap_or(3.0)),
                )
            }
            "Progress" => format!(
                "b::progress(c, {}, {})",
                match element.expr("value") {
                    Some(value) => format!(
                        "Some((rt::as_f64(&{}), {}))",
                        self.expr(value, at),
                        element
                            .expr("total")
                            .map(|total| format!("rt::as_f64(&{})", self.expr(total, at)))
                            .or_else(|| element.number("total").map(|total| format!("{total:?}")))
                            .unwrap_or_else(|| "1.0".into())
                    ),
                    None => "None".into(),
                },
                optional_text("label")
            ),
            "Button" => {
                let prominence = match element.keyword("prominence").unwrap_or("standard") {
                    "prominent" => "Prominent",
                    "plain" => "Plain",
                    _ => "Standard",
                };
                let role = match element.keyword("role").unwrap_or("normal") {
                    "destructive" => "Destructive",
                    "cancel" => "Cancel",
                    _ => "Normal",
                };
                let double_tap = element
                    .children
                    .iter()
                    .find_map(|node| match node {
                        Node::Element(child) if child.kind == "DoubleTap" => {
                            Some(self.action(child))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "None".into());
                let window_drag = element
                    .expr("window_drag")
                    .map(|expr| self.condition(expr))
                    .unwrap_or_else(|| "false".into());
                let (repeat, repeat_delay, repeat_interval) = self.repeat_props(element);
                let props = format!(
                    "b::ButtonProps {{ double_tap: {double_tap}, label: {}, icon: {}, prominence: b::Prominence::{prominence}, role: b::Role::{role}, enabled: {}, shape: {}, height: {}, style: {}, pick: {}, paste: {}, shortcut: {}, cursor: {}, window_drag: {window_drag}, repeat: {repeat}, repeat_delay: {repeat_delay}, repeat_interval: {repeat_interval} }}",
                    text("label"),
                    self.icon(element.icon("icon")),
                    self.enabled(element),
                    shape(),
                    self.optional_length(element, "height"),
                    self.control_style(element),
                    self.pick(element),
                    self.paste_field(element),
                    self.shortcut(element),
                    match element.keyword("cursor") {
                        Some(cursor) => format!("Some({})", string(cursor)),
                        None => "None".into(),
                    },
                );
                // A `ContextMenu` is not part of what the button shows; its
                // wheel turns stand around it (`pointer_events`).
                let (menus, content): (Vec<Node>, Vec<Node>) = element
                    .children
                    .iter()
                    .filter(|node| {
                        !matches!(node, Node::Element(child) if matches!(child.kind.as_str(), "DoubleTap" | "WheelUp" | "WheelDown" | "Hover"))
                    })
                    .cloned()
                    .partition(
                        |node| matches!(node, Node::Element(child) if child.kind == "ContextMenu"),
                    );
                let button = if content.is_empty() {
                    format!("b::button(c, {}, {props}, {})", id(), self.action(element))
                } else {
                    // The content stands in a row that the button's own
                    // corner rounds.
                    format!(
                        "b::button_with(c, {}, {props}, {}, &|c: &b::Ctx| {})",
                        id(),
                        self.action(element),
                        self.children_along(&content, Axis::Row, Along::Row)
                    )
                };
                match menus.first() {
                    Some(Node::Element(menu)) => format!(
                        "b::context_menu(c, {}, &|c: &b::Ctx| {button}, {})",
                        id(),
                        self.menu_entries(&menu.children)
                    ),
                    _ => button,
                }
            }
            "IconButton" => {
                let (repeat, repeat_delay, repeat_interval) = self.repeat_props(element);
                format!(
                    "b::icon_button(c, {}, {}, b::IconButtonProps {{ label: {}, prominence: b::Prominence::{}, color: {}, enabled: {}, height: {}, size: {}, style: {}, pick: {}, paste: {}, shortcut: {}, icon_progress: {}, badge_icon: {}, badge_visible: {}, repeat: {repeat}, repeat_delay: {repeat_delay}, repeat_interval: {repeat_interval} }}, {})",
                    id(),
                    string(self.icon_name(element.icon("icon").unwrap_or("questionmark"))),
                    text("label"),
                    match element.keyword("prominence") {
                        Some("prominent") => "Prominent",
                        Some("plain") => "Plain",
                        _ => "Standard",
                    },
                    match element.keyword("color") {
                        Some(color) => format!("Some({})", string(color)),
                        None => "None".into(),
                    },
                    self.enabled(element),
                    self.optional_length(element, "height"),
                    self.optional_length(element, "font_size"),
                    self.control_style(element),
                    self.pick(element),
                    self.paste_field(element),
                    self.shortcut(element),
                    self.optional_length(element, "icon_progress"),
                    self.icon(element.icon("badge_icon")),
                    element
                        .expr("badge_visible")
                        .map(|value| self.condition(value))
                        .unwrap_or_else(|| "true".into()),
                    self.action(element)
                )
            }
            "Switch" => {
                let model = if element.keyword("login_item") == Some("true") {
                    "b::login_model()".to_string()
                } else {
                    self.model(element, "checked")?
                };
                format!(
                    "b::switch(c, {}, {}, {model}, b::SwitchProps {{ style: b::SwitchStyle::{}, label_hidden: {}, icon: {}, shape: {}, height: {}, look: {}, shortcut: {} }})",
                    id(),
                    text("label"),
                    match element.keyword("style") {
                        Some("checkbox") => "Checkbox",
                        Some("button") => "Button",
                        _ => "Switch",
                    },
                    element.prop("label_hidden").is_some(),
                    self.icon(element.icon("icon")),
                    shape(),
                    self.optional_length(element, "height"),
                    self.surface_style("Switch", element),
                    self.shortcut(element),
                )
            }
            "WebPage" => {
                let expr_str = |name: &str| match (element.expr(name), element.text(name)) {
                    (Some(e), _) => format!("rt::plain(&{})", self.expr(e, at)),
                    (None, Some(t)) => self.text(t, at),
                    (None, None) => "String::new()".into(),
                };
                let mode = element.keyword("content_mode").unwrap_or("auto");
                format!(
                    "b::web_page(c, {}, b::WebPageProps {{ url: {}, cookies_file: {}, cookie_domain: {}, user_agent: {}, content_mode: {}, close_on: {}, init_script: {}, label: {} }}, {})",
                    id(),
                    expr_str("url"),
                    expr_str("cookies_file"),
                    expr_str("cookie_domain"),
                    expr_str("user_agent"),
                    string(mode),
                    expr_str("close_on"),
                    expr_str("init_script"),
                    text("label"),
                    self.action(element),
                )
            }
            "Picker" => {
                let model = self.model(element, "selected")?;
                let options = if let Some(items_expr) = element.expr("items") {
                    let Type::List { inner } = &items_expr.ty else {
                        return None;
                    };
                    let Type::Record { name: rec_name } = inner.as_ref() else {
                        return None;
                    };
                    let def = self.app.types.record_def(rec_name)?;
                    let Some(Prop::Key { field: key_idx, .. }) = element.prop("key") else {
                        return None;
                    };
                    let Some(Prop::Key {
                        field: label_idx, ..
                    }) = element.prop("item_label")
                    else {
                        return None;
                    };
                    let label_code = match &def.fields[*label_idx].ty {
                        Type::Enum { name } => {
                            format!("b::text::display(&lv, Some({}))", string(name))
                        }
                        _ => "rt::plain(&lv)".into(),
                    };
                    format!(
                        "rt::as_list({}).into_iter().map(|row| {{ let k = rt::at(row.clone(), &[{key_idx}]); let lv = rt::at(row, &[{label_idx}]); (k, {label_code}) }}).collect::<Vec<_>>()",
                        self.expr(items_expr, at)
                    )
                } else {
                    let ty = element
                        .expr("selected")
                        .map(|expr| expr.ty.clone())
                        .or_else(|| element.field("value").map(|field| self.field_type(field)));
                    self.options(element, ty.as_ref())?
                };
                format!(
                    "b::picker(c, {}, {}, {}, {model}, {options}, b::PickerStyle::{}, {}, {})",
                    id(),
                    text("label"),
                    element.prop("label_hidden").is_some(),
                    match element.keyword("style") {
                        Some("segmented") => "Segmented",
                        Some("chips") => "Chips",
                        _ => "Menu",
                    },
                    shape(),
                    self.optional_length(element, "height"),
                )
            }
            "Tooltip" => {
                let children = self.children(&element.children, Axis::Column);
                let keys = match element.prop("keys") {
                    Some(Prop::Keyword { value }) => format!("Some({}.to_string())", string(value)),
                    Some(Prop::Expr { expr }) => {
                        format!("Some(rt::plain(&{}))", self.expr(expr, at))
                    }
                    _ => "None".into(),
                };
                let placement = match element.keyword("placement") {
                    Some(side) => format!("Some({})", string(side)),
                    None => "None".into(),
                };
                let detail = element
                    .text("detail")
                    .map(|t| format!("Some({})", self.text(t, at)))
                    .unwrap_or_else(|| "None".into());
                let detail_delay = match element.number("detail_delay") {
                    Some(ms) => format!("Some({})", float(ms)),
                    None => "None".into(),
                };
                format!(
                    "b::tooltip(c, {}, b::TooltipProps {{ content: {}, keys: {keys}, placement: {placement}, detail: {detail}, detail_delay: {detail_delay} }}, ({children}).into_iter().next().unwrap_or_else(|| b::column(c, b::Flex::default(), vec![])))",
                    string(&element.path),
                    text("content"),
                )
            }
            "Banner" => {
                let id_opt = element
                    .id
                    .as_deref()
                    .map(|v| format!("Some({})", string(v)))
                    .unwrap_or_else(|| "None".into());
                let title_opt = element
                    .text("title")
                    .map(|t| format!("Some({})", self.text(t, at)))
                    .unwrap_or_else(|| "None".into());
                let dismiss_label_opt = element
                    .text("dismiss_label")
                    .map(|t| format!("Some({})", self.text(t, at)))
                    .unwrap_or_else(|| "None".into());
                let children = self.children(&element.children, Axis::Row);
                format!(
                    "b::banner(c, b::BannerProps {{ id: {id_opt}, severity: {}, title: {title_opt}, content: {}, icon: {}, dismiss_label: {dismiss_label_opt} }}, {}, {children})",
                    string(element.keyword("severity").unwrap_or("info")),
                    text("content"),
                    self.icon(element.icon("icon")),
                    self.action(element),
                )
            }
            "Disclosure" => {
                let model = if let Some(open) = element.expr("open") {
                    format!(
                        "Some(b::Model::Controlled({}, {}))",
                        self.expr(open, at),
                        self.commit(element, open)
                    )
                } else if let Some(field) = element.field("expanded") {
                    format!(
                        "Some(b::Model::Field({}, {}))",
                        field_ref(self.session_index(&field.session), field.field),
                        self.action(element),
                    )
                } else {
                    "None".into()
                };
                let then = if element.expr("open").is_some() || element.field("expanded").is_some()
                {
                    "None".into()
                } else {
                    self.action(element)
                };
                let children = self.children(&element.children, Axis::Column);
                format!(
                    "b::disclosure(c, {}, {}, {}, {model}, {then}, || {children})",
                    id(),
                    text("label"),
                    self.icon(element.icon("icon")),
                )
            }
            "NumberInput" => {
                let model = self.model(element, "current")?;
                let is_int = matches!(element.expr("current").map(|e| &e.ty), Some(Type::Int));
                let precision =
                    infer_precision(element.number("precision"), element.number("step"), is_int);
                let opt_f64 = |name: &str| {
                    element
                        .number(name)
                        .map(|n| format!("Some({n:?}_f64)"))
                        .unwrap_or_else(|| "None".into())
                };
                format!(
                    "b::number_input(c, {}, b::NumberInputProps {{ label: {}, label_hidden: {}, min: {}, max: {}, step: {:?}_f64, precision: {precision}, enabled: {} }}, {model})",
                    id(),
                    text("label"),
                    element.prop("label_hidden").is_some(),
                    opt_f64("min"),
                    opt_f64("max"),
                    element.number("step").unwrap_or(1.0),
                    self.enabled(element),
                )
            }
            "Alert" => {
                let msg_opt = element
                    .text("message")
                    .map(|t| format!("Some({})", self.text(t, at)))
                    .unwrap_or_else(|| "None".into());
                let mut specs = Vec::new();
                for child in &element.children {
                    let Node::Element(act) = child else { continue };
                    if act.kind != "AlertAction" {
                        continue;
                    }
                    let act_at = Some(&act.source);
                    let act_label = act
                        .text("label")
                        .map(|t| self.text(t, act_at))
                        .unwrap_or_else(|| "String::new()".into());
                    specs.push(format!(
                        "b::AlertActionSpec {{ id: {}, label: {act_label}, role: {}, enabled: {}, action: {} }}",
                        string(act.id.as_deref().unwrap_or("")),
                        string(act.keyword("role").unwrap_or("default")),
                        self.enabled(act),
                        self.action(act),
                    ));
                }
                format!(
                    "b::alert(c, {}, {msg_opt}, vec![{}], {})",
                    text("title"),
                    specs.join(", "),
                    self.action(element),
                )
            }
            "DatePicker" => {
                let model = self.model(element, "current")?;
                let opt_date = |name: &str| {
                    element
                        .expr(name)
                        .map(|e| format!("Some({})", self.expr(e, at)))
                        .unwrap_or_else(|| "None".into())
                };
                format!(
                    "b::date_picker(c, {}, b::DatePickerProps {{ label: {}, label_hidden: {}, min: {}, max: {}, enabled: {} }}, {model})",
                    id(),
                    text("label"),
                    element.keyword("label_hidden") == Some("true"),
                    opt_date("min"),
                    opt_date("max"),
                    self.enabled(element),
                )
            }
            "TimePicker" => {
                let model = self.model(element, "current")?;
                format!(
                    "b::time_picker(c, {}, b::TimePickerProps {{ label: {}, label_hidden: {}, min: {:?}_f64, max: {:?}_f64, step: {:?}_f64, enabled: {} }}, {model})",
                    id(),
                    text("label"),
                    element.keyword("label_hidden") == Some("true"),
                    element.number("min").unwrap_or(0.0),
                    element.number("max").unwrap_or(1439.0),
                    element.number("step").unwrap_or(1.0),
                    self.enabled(element),
                )
            }
            "EmptyState" => {
                let msg = element
                    .text("message")
                    .map(|t| format!("Some({})", self.text(t, at)))
                    .unwrap_or_else(|| "None".into());
                let actions = self.children(&element.children, Axis::Row);
                format!(
                    "b::empty_state(c, {}, {msg}, {}, {actions})",
                    text("title"),
                    self.icon(element.icon("icon")),
                )
            }
            "Badge" => format!(
                "b::badge(c, {}, {}, {})",
                text("content"),
                string(element.keyword("tone").unwrap_or("neutral")),
                self.icon(element.icon("icon")),
            ),
            "Avatar" => {
                let resource = match element.resource("source") {
                    Some(res) => format!("Some({})", string(res)),
                    None => "None".into(),
                };
                let url = match element.expr("source") {
                    Some(expr) => format!("Some(rt::url(&{}))", self.expr(expr, at)),
                    None => "None".into(),
                };
                let size = self
                    .length_value(element, "size")
                    .unwrap_or_else(|| "36.0".into());
                format!(
                    "b::avatar(c, b::AvatarProps {{ label: {}, resource: {resource}, url: {url}, size: {size}, rounded: {} }})",
                    text("label"),
                    element.keyword("shape") == Some("rounded"),
                )
            }
            "TreeView" => {
                let (
                    Some(items),
                    Some(template),
                    Some(Prop::Key {
                        field: key_field, ..
                    }),
                    Some(Prop::Key {
                        field: parent_field,
                        ..
                    }),
                ) = (
                    element.expr("items"),
                    &element.template,
                    element.prop("key"),
                    element.prop("parent"),
                )
                else {
                    self.unsupported("this `TreeView`".into(), at);
                    return None;
                };
                let selection = match element.field("selection") {
                    Some(f) => format!(
                        "Some({})",
                        field_ref(self.session_index(&f.session), f.field)
                    ),
                    None => "None".into(),
                };
                let expanded = match element.field("expanded") {
                    Some(f) => format!(
                        "Some({})",
                        field_ref(self.session_index(&f.session), f.field)
                    ),
                    None => "None".into(),
                };
                format!(
                    "b::tree_view(c, {}, b::TreeViewProps {{ label: {}, key_field: {key_field}, parent_field: {parent_field}, selection: {selection}, expanded: {expanded} }}, rt::as_list({}), &|c: &b::Ctx, item: V| {{ let c = &c.with_local({}, item); {} }}, {})",
                    id(),
                    text("label"),
                    self.expr(items, at),
                    string(&template.var),
                    column(&element.children),
                    self.action(element),
                )
            }
            "SplitPane" => {
                if element.children.len() != 2 {
                    self.unsupported("`SplitPane` requires two children".into(), at);
                    return None;
                }
                let ratio = match element.field("ratio") {
                    Some(f) => format!(
                        "Some({})",
                        field_ref(self.session_index(&f.session), f.field)
                    ),
                    None => "None".into(),
                };
                let min_first = self
                    .length_value(element, "min_first")
                    .unwrap_or_else(|| "120.0".into());
                let min_second = self
                    .length_value(element, "min_second")
                    .unwrap_or_else(|| "120.0".into());
                let split_id = match element.id.as_deref() {
                    Some(name) => format!("Some({})", string(name)),
                    None => "None".into(),
                };
                let first_children = self.children(&element.children[0..1], Axis::Column);
                let second_children = self.children(&element.children[1..2], Axis::Column);
                let first = format!(
                    "({first_children}).into_iter().next().unwrap_or_else(|| b::column(c, b::Flex::default(), vec![]))"
                );
                let second = format!(
                    "({second_children}).into_iter().next().unwrap_or_else(|| b::column(c, b::Flex::default(), vec![]))"
                );
                format!(
                    "b::split_pane(c, {}, b::SplitPaneProps {{ id: {split_id}, vertical: {}, ratio: {ratio}, min_first: {min_first}, min_second: {min_second} }}, {first}, {second})",
                    string(&element.path),
                    element.keyword("axis") == Some("vertical"),
                )
            }
            "Reorderable" => {
                let (
                    Some(items),
                    Some(template),
                    Some(Prop::Key {
                        field: key_field, ..
                    }),
                    Some(from_field),
                    Some(to_field),
                ) = (
                    element.expr("items"),
                    &element.template,
                    element.prop("key"),
                    element.field("move_from"),
                    element.field("move_to"),
                )
                else {
                    self.unsupported("this `Reorderable`".into(), at);
                    return None;
                };
                let move_buttons = element.keyword("move_buttons") != Some("false");
                format!(
                    "b::reorderable(c, {}, b::ReorderableProps {{ label: {}, key_field: {key_field}, from: {}, to: {}, move_buttons: {move_buttons} }}, rt::as_list({}), &|c: &b::Ctx, item: V| {{ let c = &c.with_local({}, item); {} }}, {})",
                    id(),
                    text("label"),
                    field_ref(self.session_index(&from_field.session), from_field.field),
                    field_ref(self.session_index(&to_field.session), to_field.field),
                    self.expr(items, at),
                    string(&template.var),
                    self.children(&element.children, Axis::Row),
                    self.action(element),
                )
            }
            "BottomSheet" => {
                let detents = string(element.keyword("detents").unwrap_or("both"));
                let drag_indicator = element.keyword("drag_indicator") != Some("false");
                format!(
                    "b::bottom_sheet(c, b::BottomSheetProps {{ detents: {detents}, drag_indicator: {drag_indicator} }}, {}, {})",
                    self.children(&element.children, Axis::Column),
                    self.action(element),
                )
            }
            "Refreshable" => {
                let refreshing = match element.expr("refreshing") {
                    Some(e) => format!("rt::truthy(&{})", self.expr(e, at)),
                    None => "false".into(),
                };
                let children = self.children(&element.children, Axis::Column);
                let child = format!(
                    "({children}).into_iter().next().unwrap_or_else(|| b::column(c, b::Flex::default(), vec![]))"
                );
                format!(
                    "b::refreshable(c, {}, {refreshing}, {child}, {})",
                    id(),
                    self.action(element),
                )
            }
            "LanguagePicker" => format!(
                "b::language_picker(c, {}, {}, {})",
                id(),
                text("label"),
                element.prop("label_hidden").is_some(),
            ),
            "TextInput" => {
                let kind = match element.keyword("kind").unwrap_or("plain") {
                    "secure" => "Secure",
                    "multiline" => "Multiline",
                    _ => "Text",
                };
                let props = format!(
                    "b::InputProps {{ label: {}, label_hidden: {}, prompt: {}, kind: b::InputKind::{kind}, clear_on_submit: {}, clear_key: {}, auto_focus: {}, ..Default::default() }}",
                    text("label"),
                    element.prop("label_hidden").is_some(),
                    text("prompt"),
                    element.keyword("submit") == Some("clear"),
                    match element.expr("clear_key") {
                        Some(key) => format!("Some(rt::as_f64(&{}) as i64)", self.expr(key, at)),
                        None => "None".into(),
                    },
                    element.keyword("auto_focus") == Some("true"),
                );
                if let Some(field) = element.field("value") {
                    format!(
                        "b::text_input(c, {}, {props}, {}, {})",
                        id(),
                        field_ref(self.session_index(&field.session), field.field),
                        self.action(element)
                    )
                } else if let Some(current) = element.expr("current") {
                    format!(
                        "b::text_input_controlled(c, {}, {props}, b::Model::Controlled({}, {}))",
                        id(),
                        self.expr(current, at),
                        self.commit(element, current)
                    )
                } else {
                    self.unsupported("a `TextInput` without a draft or `current`".into(), at);
                    return None;
                }
            }
            "PopoverButton" => {
                let presented = if let Some(field) = element.field("presented") {
                    format!(
                        "Some(b::Model::Field({}, None))",
                        field_ref(self.session_index(&field.session), field.field)
                    )
                } else if let Some(open) = element.expr("open") {
                    format!(
                        "Some(b::Model::Controlled({}, {}))",
                        self.expr(open, at),
                        self.commit(element, open)
                    )
                } else {
                    "None".into()
                };
                format!(
                    "b::popover_button(c, {}, {}, {}, b::PopoverProps {{ presented: {presented}, dark: {}, style: {}, plain: {}, size: {}, shape: {}, height: {}, placement: {}, shortcut: {} }}, || {})",
                    id(),
                    text("label"),
                    self.icon(element.icon("icon")),
                    match element.keyword("panel_appearance") {
                        Some("window") => "Some(c.window_dark())",
                        Some("dark") => "Some(true)",
                        Some("light") => "Some(false)",
                        _ => "None",
                    },
                    self.surface_style("PopoverButton", element),
                    element.keyword("prominence") == Some("plain"),
                    self.optional_length(element, "font_size"),
                    shape(),
                    self.optional_length(element, "height"),
                    match element.keyword("placement") {
                        Some(side) => format!("Some({})", string(side)),
                        None => "None".into(),
                    },
                    self.shortcut(element),
                    self.children_along(&element.children, Axis::Column, Along::Column)
                )
            }
            "Modal" => format!(
                "b::modal(c, b::ModalProps {{ width: {}, height: {}, cover_compact: {}, pose: {}, dismiss: {} }}, {})",
                self.optional_length(element, "width"),
                self.optional_length(element, "height"),
                element.keyword("cover") == Some("compact"),
                self.pose(element),
                self.action(element),
                self.children_along(&element.children, Axis::Column, Along::Layers)
            ),
            "Form" => {
                let props = format!(
                    "b::FormProps {{ gap: {}, row_height: {}, padding_x: {}, padding_y: {}, style: {} }}",
                    self.number(element, "gap", 16.0),
                    self.optional_length(element, "row_height"),
                    self.optional_length(element, "padding_x"),
                    self.optional_length(element, "padding_y"),
                    self.surface_style("Form", element),
                );
                format!(
                    "{{ let form = {props}; b::form(c, form, {}, {{ let c = &c.in_form(form); {} }}) }}",
                    optional_text("title"),
                    column(&element.children)
                )
            }
            "Section" => {
                let plain = element.keyword("style") == Some("plain");
                format!(
                    "b::section(c, {}, {}, b::SectionProps {{ plain: {plain}, padding_x: {}, padding_y: {} }}, {{ let c = &c.in_section({}); {} }})",
                    optional_text("title"),
                    optional_text("footer"),
                    self.optional_length(element, "padding_x"),
                    self.optional_length(element, "padding_y"),
                    !plain,
                    column(&element.children)
                )
            }
            "Tabs" => self.tabs(element, "c")?,
            "Menu" => format!(
                "b::menu(c, {}, {}, b::MenuProps {{ icon: {}, icon_only: {}, shape: {}, height: {}, hide_disabled: {}, bold: {}, placement: {} }}, {})",
                id(),
                text("label"),
                self.icon(element.icon("icon")),
                element.keyword("style") == Some("icon"),
                shape(),
                self.optional_length(element, "height"),
                element.keyword("hide_disabled") == Some("true"),
                element.keyword("bold") == Some("true"),
                match element.keyword("placement") {
                    Some(side) => format!("Some({})", string(side)),
                    None => "None".into(),
                },
                self.menu_entries(&element.children)
            ),
            "ControlGroup" => format!(
                "b::control_group(c, {}, {})",
                self.optional_length(element, "height"),
                self.children(&element.children, Axis::Row)
            ),
            "Slider" => {
                let model = self.model(element, "current")?;
                let bound =
                    |name: &str, fallback: f64| match (element.expr(name), element.number(name)) {
                        (Some(expr), _) => format!("rt::as_f64(&{})", self.expr(expr, at)),
                        (None, Some(value)) => format!("{value:?}"),
                        (None, None) => format!("{fallback:?}"),
                    };
                format!(
                    "b::slider(c, {}, {}, {model}, b::SliderProps {{ tint: {}, min: {}, max: {}, step: {}, continuous: {}, label_hidden: {}, min_icon: {}, max_icon: {}, hover: {}, vertical: {} }})",
                    id(),
                    text("label"),
                    match element.keyword("tint") {
                        Some(tint) => format!("Some({})", string(tint)),
                        None => "None".into(),
                    },
                    bound("min", 0.0),
                    bound("max", 1.0),
                    match (element.expr("step"), element.number("step")) {
                        (Some(expr), _) => format!("Some(rt::as_f64(&{}))", self.expr(expr, at)),
                        (None, Some(step)) => format!("Some({step:?})"),
                        (None, None) => "None".into(),
                    },
                    element.prop("continuous").is_some(),
                    element.prop("label_hidden").is_some(),
                    self.icon(element.icon("min_icon")),
                    self.icon(element.icon("max_icon")),
                    match element.field("hover") {
                        Some(field) => format!(
                            "Some({})",
                            field_ref(self.session_index(&field.session), field.field)
                        ),
                        None => "None".into(),
                    },
                    element.keyword("axis") == Some("vertical"),
                )
            }
            "ColorPicker" => {
                let model = self.model(element, "current")?;
                let opt_f32 = |name: &str| match element.number(name) {
                    Some(v) => format!("Some({}_f32)", float(v)),
                    None => "None".into(),
                };
                format!(
                    "b::color_picker(c, {}, {}, {model}, b::ColorPickerProps {{ label_hidden: {}, width: {}, height: {}, corner: {} }})",
                    id(),
                    text("label"),
                    element.keyword("label_hidden") == Some("true"),
                    opt_f32("width"),
                    opt_f32("height"),
                    opt_f32("corner"),
                )
            }
            "Shortcut" => {
                let key = match element.prop("key") {
                    Some(Prop::Keyword { value }) => format!("{}.to_string()", string(value)),
                    Some(Prop::Expr { expr }) => format!("rt::plain(&{})", self.expr(expr, at)),
                    _ => "String::new()".into(),
                };
                let quiet = element.keyword("quiet") == Some("true");
                let hold = match element.field("hold") {
                    Some(field) => format!(
                        "Some({})",
                        field_ref(self.session_index(&field.session), field.field)
                    ),
                    None => "None".into(),
                };
                let hold_after = element.number("hold_after").unwrap_or(0.3);
                format!(
                    "b::shortcut(c, b::ShortcutProps {{ key: {key}, enabled: {}, quiet: {quiet}, hold: {hold}, hold_after: {hold_after:?} }}, {})",
                    self.enabled(element),
                    self.action(element)
                )
            }
            "ShortcutInput" => {
                let Some(current) = element.expr("current") else {
                    self.unsupported("a `ShortcutInput` without `current`".into(), at);
                    return None;
                };
                format!(
                    "b::shortcut_input(c, {}, rt::plain(&{}), b::ShortcutInputProps {{ label: {}, label_hidden: {}, prompt: {}, empty: {}, enabled: {} }}, {})",
                    id(),
                    self.expr(current, at),
                    text("label"),
                    element.prop("label_hidden").is_some(),
                    text("prompt"),
                    text("empty"),
                    self.enabled(element),
                    self.commit(element, current)
                )
            }
            "Toast" => format!(
                "b::toast(c, {}, {}, {}, {})",
                text("content"),
                self.icon(element.icon("icon")),
                match element.expr("key") {
                    Some(key) => format!("Some(rt::plain(&{}))", self.expr(key, at)),
                    None => "None".into(),
                },
                match element.number("duration") {
                    Some(duration) => format!("Some({duration:?})"),
                    None => "None".into(),
                }
            ),
            "Timer" => format!(
                "b::timer(c, {}, {}, {}, {})",
                string(&element.path),
                match (element.expr("interval"), element.number("interval")) {
                    (Some(expr), _) => format!("rt::as_f64(&{})", self.expr(expr, at)),
                    (None, Some(value)) => format!("{value:?}"),
                    (None, None) => "1.0".into(),
                },
                self.enabled(element),
                self.action(element)
            ),
            "Watch" => format!(
                "b::watch(c, {}, {}, {})",
                string(&element.path),
                self.expr(element.expr("value")?, at),
                self.action(element)
            ),
            "ScaleBox" => format!(
                "b::scale_box(c, {}, {}, {}, || {})",
                string(&element.path),
                float(element.number("width").unwrap_or(0.0)),
                float(element.number("height").unwrap_or(0.0)),
                column(&element.children)
            ),
            "Positioned" => format!(
                "b::positioned(c, b::Place {{ x: {}, y: {}, width: {}, height: {}, bleed: {}, pose: {} }}, {})",
                self.number(element, "x", 0.0),
                self.number(element, "y", 0.0),
                self.optional_length(element, "width"),
                self.optional_length(element, "height"),
                element.prop("bleed").is_some(),
                self.pose(element),
                column(&element.children)
            ),
            "Rail" => {
                let vertical = element.keyword("axis") == Some("vertical");
                let anchor = match element.keyword("anchor") {
                    Some("start") => "Start",
                    Some("end") => "End",
                    _ => "Center",
                };
                let axis = if vertical { Axis::Column } else { Axis::Row };
                let children =
                    self.entries(&element.children, "(b::El, b::Placement)", &|out, child| {
                        let fraction = |name: &str| match (child.expr(name), child.number(name)) {
                            (Some(expr), _) => Some(self.animated(
                                child,
                                name,
                                format!(
                                    "(rt::as_f64(&{}) as f32)",
                                    self.expr(expr, Some(&child.source))
                                ),
                            )),
                            (None, Some(value)) => Some(float(value)),
                            (None, None) => None,
                        };
                        let placement = match (fraction("at"), fraction("from"), fraction("to")) {
                            (Some(at), _, _) => format!("b::Placement::At({at})"),
                            (None, Some(from), Some(to)) => {
                                format!("b::Placement::Span({from}, {to})")
                            }
                            (None, Some(from), None) => format!("b::Placement::Span({from}, 1.0)"),
                            (None, None, Some(to)) => format!("b::Placement::Span(0.0, {to})"),
                            _ => "b::Placement::At(0.0)".into(),
                        };
                        let row_axis = if matches!(axis, Axis::Row) {
                            ".in_row()"
                        } else {
                            ""
                        };
                        let ctx = format!(
                            "&c.grown({}){row_axis}",
                            self.element_greed(child, axis).grow(axis, false)
                        );
                        if let Some(code) = self.element(child, &ctx) {
                            self.push_element(out, child, &format!("({code}, {placement})"));
                        }
                    });
                let overhang = self
                    .length_value(element, "overhang")
                    .unwrap_or_else(|| "0.0".into());
                format!("b::rail(c, {vertical}, b::RailAnchor::{anchor}, {overhang}, {children})")
            }
            "Navigation" => {
                let Some(path) = element.field("path") else {
                    self.unsupported("a `Navigation` without a path".into(), at);
                    return None;
                };
                let session = self.session_index(&path.session);
                let field = field_ref(session, path.field);
                let destination = element.children.iter().find_map(|node| match node {
                    Node::Element(child) if child.kind == "Destination" => Some(child),
                    _ => None,
                });
                let root: Vec<Node> = element
                    .children
                    .iter()
                    .filter(
                        |node| !matches!(node, Node::Element(child) if child.kind == "Destination"),
                    )
                    .cloned()
                    .collect();
                let var = destination
                    .and_then(|destination| destination.template.as_ref())
                    .map(|template| template.var.clone())
                    .unwrap_or_else(|| "route".into());
                let pushed = destination
                    .map(|destination| column(&destination.children))
                    .unwrap_or_else(|| "Vec::new()".into());
                let nav_id = element
                    .id
                    .as_deref()
                    .map(|name| format!("Some({})", string(name)))
                    .unwrap_or_else(|| "None".into());
                let body = format!(
                    "{{ let c = &c.in_navigation({field}); let path = rt::as_list(c.session({session}, {})); match path.last().cloned() {{ Some(route) => {{ let c = &c.with_local({}, route); b::navigation(c, {nav_id}, {field}, path.len(), None, {pushed}) }} None => b::navigation(c, {nav_id}, {field}, 0, None, {}) }} }}",
                    path.field,
                    string(&var),
                    column(&root)
                );
                match element.expr("reset") {
                    Some(reset) => format!(
                        "b::navigation_reset(c, {}, {field}, {}, |c| {body})",
                        id(),
                        self.expr(reset, at),
                    ),
                    None => body,
                }
            }
            "NavLink" => format!(
                "b::nav_link(c, {}, {}, {}, {})",
                id(),
                self.row_label(&element.children)
                    .unwrap_or_else(|| "String::new()".into()),
                element
                    .expr("route")
                    .map(|route| self.expr(route, at))
                    .unwrap_or_else(|| "V::Unit".into()),
                column(&element.children)
            ),
            "SplitView" => {
                let sidebar = element.children.iter().find_map(|node| match node {
                    Node::Element(child) if child.kind == "Sidebar" => Some(child),
                    _ => None,
                });
                let detail = element.children.iter().find_map(|node| match node {
                    Node::Element(child) if child.kind == "Detail" => Some(child),
                    _ => None,
                });
                let (Some(sidebar), Some(detail)) = (sidebar, detail) else {
                    self.unsupported("a `SplitView` without a sidebar and a detail".into(), at);
                    return None;
                };
                let Some(selection) = sidebar.field("selection") else {
                    self.unsupported(
                        "a `Sidebar` without a selection".into(),
                        Some(&sidebar.source),
                    );
                    return None;
                };
                let session = self.session_index(&selection.session);
                let selection_ref = field_ref(session, selection.field);
                let part = |kind: &str| -> Vec<Node> {
                    sidebar
                        .children
                        .iter()
                        .filter_map(|node| match node {
                            Node::Element(child) if child.kind == kind => {
                                Some(child.children.clone())
                            }
                            _ => None,
                        })
                        .flatten()
                        .collect()
                };
                let items: Vec<Node> = sidebar
                    .children
                    .iter()
                    .filter(|node| {
                        !matches!(node, Node::Element(child) if matches!(child.kind.as_str(), "SidebarHeader" | "SidebarFooter"))
                    })
                    .cloned()
                    .collect();
                // Mounted sidebar items through control flow, for title lookup and fallback.
                let mounted_items = self.sidebar_items_expr(&items);
                let fallback = match sidebar.expr("fallback") {
                    Some(fb) => format!("Some({})", self.expr(fb, Some(&sidebar.source))),
                    None => "None".into(),
                };
                let title = if detail
                    .prop("titled")
                    .and_then(|_| detail.expr("titled"))
                    .is_some_and(|expr| {
                        matches!(
                            &expr.kind,
                            ExprKind::Literal {
                                value: Value::Bool(false)
                            }
                        )
                    }) {
                    "None".to_string()
                } else {
                    "b::sidebar_title(&selected, mounted_items)".to_string()
                };
                let collapsed = match sidebar.field("collapsed") {
                    Some(field) => format!(
                        "Some({})",
                        field_ref(self.session_index(&field.session), field.field)
                    ),
                    None => "None".into(),
                };
                let detail_footer: Vec<Node> = detail
                    .children
                    .iter()
                    .filter_map(|node| match node {
                        Node::Element(child) if child.kind == "DetailFooter" => {
                            Some(child.children.clone())
                        }
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let detail_content: Vec<Node> = detail
                    .children
                    .iter()
                    .filter(|node| {
                        !matches!(node, Node::Element(child) if child.kind == "DetailFooter")
                    })
                    .cloned()
                    .collect();
                let detail_view = self.wrap_inspector(
                    &detail.children,
                    format!(
                        "b::detail(c, {title}, {collapsed}, {}, {}, {})",
                        column(&detail_content),
                        column(&detail_footer),
                        self.surface_style("Detail", detail),
                    ),
                );
                format!(
                    "{{ let mounted_items = {mounted_items}; let selected = b::sidebar_selection(c, &mounted_items, c.session({session}, {}), {fallback}, {selection_ref}); b::split_view(c, {collapsed}, {{ let c = &c.in_sidebar({selection_ref}); b::sidebar(c, {}, {}, {}, {}, {}) }}, {detail_view}) }}",
                    selection.field,
                    self.optional_length(sidebar, "width"),
                    column(&part("SidebarHeader")),
                    column(&items),
                    column(&part("SidebarFooter")),
                    self.surface_style("Sidebar", sidebar),
                )
            }
            "SidebarItem" => format!(
                "b::sidebar_item(c, {}, {}, {}, {}, {})",
                element
                    .expr("value")
                    .map(|value| self.expr(value, at))
                    .unwrap_or_else(|| "V::Unit".into()),
                text("label"),
                self.icon(element.icon("icon")),
                match element.expr("badge") {
                    Some(badge) => format!("Some(rt::as_f64(&{}) as i64)", self.expr(badge, at)),
                    None => "None".into(),
                },
                self.control_style(element),
            ),
            "Canvas" => format!(
                "b::canvas(c, {}, {}, {})",
                self.length(element, "width"),
                self.length(element, "height"),
                self.canvas_ops_expr(element)
            ),
            "Drop" => {
                let Some(field) = element.field("value") else {
                    self.unsupported("a `Drop` without a draft".into(), at);
                    return None;
                };
                let label = element
                    .text("label")
                    .map(|text| self.text(text, at))
                    .unwrap_or_else(|| "String::new()".into());
                let files = string(element.keyword("files").unwrap_or("any"));
                let opens = element.keyword("opens") == Some("true");
                format!(
                    "b::drop_area(c, {}, {label}, {files}, {opens}, {}, {}, {}, {})",
                    id(),
                    field_ref(self.session_index(&field.session), field.field),
                    match element.field("over") {
                        Some(over) => format!(
                            "Some({})",
                            field_ref(self.session_index(&over.session), over.field)
                        ),
                        None => "None".into(),
                    },
                    self.action(element),
                    column(&element.children)
                )
            }
            "Adaptive" => {
                let layouts: Vec<String> = element
                    .children
                    .iter()
                    .filter_map(|node| match node {
                        Node::Element(layout) if layout.kind == "Layout" => {
                            let size = match layout.keyword("size") {
                                // A desktop is never a television.
                                Some("tv") => return None,
                                Some("compact") => "Compact",
                                Some("medium") => "Medium",
                                Some("large") => "Large",
                                Some("expanded") => "Expanded",
                                other => {
                                    self.unsupported(
                                        format!("`Layout(size: {})`", other.unwrap_or("")),
                                        Some(&layout.source),
                                    );
                                    return None;
                                }
                            };
                            Some(format!(
                                "(b::Size::{size}, Box::new(|| {}) as Box<dyn FnOnce() -> Vec<b::El> + '_>)",
                                column(&layout.children)
                            ))
                        }
                        _ => None,
                    })
                    .collect();
                format!("b::adaptive(c, vec![{}])", layouts.join(", "))
            }
            _ => return None,
        })
    }

    /// Collect the `(value, label)` pairs of currently mounted `SidebarItem`s
    /// through control flow and grouping containers (`Section`, `Column`, etc.).
    fn sidebar_items_expr(&self, nodes: &[Node]) -> String {
        fn collect(g: &Generator<'_>, out: &mut String, node: &Node) {
            match node {
                Node::Element(element) if element.kind == "SidebarItem" => {
                    if let (Some(value), Some(label)) =
                        (element.expr("value"), element.text("label"))
                    {
                        out.push_str(&format!(
                            "v.push(({}, {})); ",
                            g.expr(value, Some(&element.source)),
                            g.text(label, Some(&element.source))
                        ));
                    }
                }
                Node::Element(element) if element.kind == "ForEach" => {
                    if let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
                        element.expr("items"),
                        &element.template,
                        element.prop("key"),
                    ) {
                        out.push_str(&format!(
                            "for item in rt::as_list({}) {{ let key = rt::key_text(&rt::at(item.clone(), &[{field}])); let c = &c.with_local({}, item).with_key(key); ",
                            g.expr(items, Some(&element.source)),
                            string(&template.var)
                        ));
                        for child in &element.children {
                            collect(g, out, child);
                        }
                        out.push_str("} ");
                    }
                }
                Node::Element(element)
                    if !matches!(element.kind.as_str(), "SidebarHeader" | "SidebarFooter") =>
                {
                    for child in &element.children {
                        collect(g, out, child);
                    }
                }
                Node::If(node) => {
                    for (index, (condition, body)) in node.branches.iter().enumerate() {
                        if index > 0 {
                            out.push_str("else ");
                        }
                        out.push_str(&format!("if {} {{ ", g.condition(condition)));
                        for child in body {
                            collect(g, out, child);
                        }
                        out.push_str("} ");
                    }
                    if !node.otherwise.is_empty() {
                        out.push_str("else { ");
                        for child in &node.otherwise {
                            collect(g, out, child);
                        }
                        out.push_str("} ");
                    }
                }
                Node::IfLet(node) => {
                    out.push_str(&format!(
                        "if let Some(x) = rt::some({}) {{ let c = &c.with_local({}, x); ",
                        g.expr(&node.value, None),
                        string(&node.var)
                    ));
                    for child in &node.then {
                        collect(g, out, child);
                    }
                    out.push_str("} ");
                    if !node.otherwise.is_empty() {
                        out.push_str("else { ");
                        for child in &node.otherwise {
                            collect(g, out, child);
                        }
                        out.push_str("} ");
                    }
                }
                Node::Match(node) => {
                    out.push_str(&format!(
                        "{{ let m = {}; match rt::tag(&m) {{ ",
                        g.expr(&node.value, None)
                    ));
                    let mut wildcard = false;
                    for arm in &node.arms {
                        match arm.variant {
                            Some(variant) => out.push_str(&format!("Some({variant}) => {{ ")),
                            None => {
                                wildcard = true;
                                out.push_str("_ => { ");
                            }
                        }
                        for binding in &arm.bindings {
                            out.push_str(&format!(
                                "let c = &c.with_local({}, rt::payload(m.clone(), {})); ",
                                string(&binding.name),
                                binding.field
                            ));
                        }
                        for child in &arm.body {
                            collect(g, out, child);
                        }
                        out.push_str("} ");
                    }
                    if !wildcard {
                        out.push_str("_ => {} ");
                    }
                    out.push_str("} } ");
                }
                _ => {}
            }
        }
        let mut body = String::new();
        for node in nodes {
            collect(self, &mut body, node);
        }
        format!("{{ let mut v: Vec<(V, String)> = Vec::new(); {body} v }}")
    }

    /// The text a row shows first, the accessible name of a link.
    fn row_label(&self, nodes: &[Node]) -> Option<String> {
        nodes.iter().find_map(|node| match node {
            Node::Element(element) => match element.kind.as_str() {
                "Text" => element.text("content").map(|text| self.text(text, None)),
                "Label" => element.text("title").map(|text| self.text(text, None)),
                _ => self.row_label(&element.children),
            },
            _ => None,
        })
    }

    /// A list of `item` built from `nodes` through control flow: `on`
    /// pushes what each element gives onto `v`.
    fn entries(&self, nodes: &[Node], item: &str, on: &dyn Fn(&mut String, &Element)) -> String {
        let mut body = String::new();
        for node in nodes {
            self.flow(&mut body, node, on);
        }
        format!("{{ let mut v: Vec<{item}> = Vec::new(); {body} v }}")
    }

    fn flow(&self, out: &mut String, node: &Node, on: &dyn Fn(&mut String, &Element)) {
        match node {
            Node::Element(element) if element.kind == "ForEach" => {
                let (Some(items), Some(template), Some(Prop::Key { field, .. })) = (
                    element.expr("items"),
                    &element.template,
                    element.prop("key"),
                ) else {
                    return;
                };
                out.push_str(&format!(
                    "for item in rt::as_list({}) {{ let key = rt::key_text(&rt::at(item.clone(), &[{field}])); let c = &c.with_local({}, item).with_key(key); ",
                    self.expr(items, Some(&element.source)),
                    string(&template.var)
                ));
                for node in &element.children {
                    self.flow(out, node, on);
                }
                out.push_str("} ");
            }
            Node::Element(element) => {
                for name in element.props.keys() {
                    let known = COMPONENTS
                        .iter()
                        .find(|(kind, _)| *kind == element.kind)
                        .is_some_and(|(_, properties)| properties.contains(&name.as_str()));
                    if !known && !COMMON.contains(&name.as_str()) {
                        self.unsupported(
                            format!("`{}({name}:)`", element.kind),
                            Some(&element.source),
                        );
                    }
                }
                on(out, element)
            }
            Node::Component(reference) => self.unsupported(
                format!("the component `{}` here", reference.component),
                Some(&reference.source),
            ),
            Node::If(node) => {
                for (index, (condition, body)) in node.branches.iter().enumerate() {
                    if index > 0 {
                        out.push_str("else ");
                    }
                    out.push_str(&format!("if {} {{ ", self.condition(condition)));
                    for node in body {
                        self.flow(out, node, on);
                    }
                    out.push_str("} ");
                }
                if !node.otherwise.is_empty() {
                    out.push_str("else { ");
                    for node in &node.otherwise {
                        self.flow(out, node, on);
                    }
                    out.push_str("} ");
                }
            }
            Node::IfLet(node) => {
                out.push_str(&format!(
                    "if let Some(x) = rt::some({}) {{ let c = &c.with_local({}, x); ",
                    self.expr(&node.value, None),
                    string(&node.var)
                ));
                for node in &node.then {
                    self.flow(out, node, on);
                }
                out.push_str("} ");
                if !node.otherwise.is_empty() {
                    out.push_str("else { ");
                    for node in &node.otherwise {
                        self.flow(out, node, on);
                    }
                    out.push_str("} ");
                }
            }
            Node::Match(node) => {
                out.push_str(&format!(
                    "{{ let m = {}; match rt::tag(&m) {{ ",
                    self.expr(&node.value, None)
                ));
                let mut wildcard = false;
                for arm in &node.arms {
                    match arm.variant {
                        Some(variant) => out.push_str(&format!("Some({variant}) => {{ ")),
                        None => {
                            wildcard = true;
                            out.push_str("_ => { ");
                        }
                    }
                    for binding in &arm.bindings {
                        out.push_str(&format!(
                            "let c = &c.with_local({}, rt::payload(m.clone(), {})); ",
                            string(&binding.name),
                            binding.field
                        ));
                    }
                    for node in &arm.body {
                        self.flow(out, node, on);
                    }
                    out.push_str("} ");
                }
                if !wildcard {
                    out.push_str("_ => {} ");
                }
                out.push_str("} } ");
            }
        }
    }

    /// The drawing elements of a `Canvas`, through any control flow (`if`, `if let`, `match`, `ForEach`).
    fn canvas_ops_expr(&self, element: &Element) -> String {
        let role = |child: &Element, name: &str| match child.keyword(name) {
            Some(role) => format!("Some(b::Color::Role({}))", string(role)),
            None => "None".into(),
        };
        self.entries(&element.children, "b::Op", &|out, child| {
            for name in child.props.keys() {
                let known = COMPONENTS
                    .iter()
                    .find(|(kind, _)| *kind == child.kind)
                    .is_some_and(|(_, properties)| properties.contains(&name.as_str()));
                if !known && !COMMON.contains(&name.as_str()) {
                    self.unsupported(format!("`{}({name}:)`", child.kind), Some(&child.source));
                }
            }
            let number = |name: &str, fallback: f64| float(child.number(name).unwrap_or(fallback));
            let optional = |name: &str| match child.number(name) {
                Some(value) => format!("Some({})", float(value)),
                None => "None".into(),
            };
            let stroke = |child: &Element| match child.keyword("stroke") {
                Some(stroke) => format!(
                    "Some((b::Color::Role({}), {}))",
                    string(stroke),
                    float(child.number("stroke_width").unwrap_or(1.0))
                ),
                None => "None".into(),
            };
            match child.kind.as_str() {
                "Shape" => {
                    let kind = match child.keyword("kind").unwrap_or("rect") {
                        "rounded" => "Rounded",
                        "capsule" => "Capsule",
                        "ellipse" => "Ellipse",
                        _ => "Rect",
                    };
                    let fade = match child.keyword("fade") {
                        Some("up") => "Some(b::Fade::Up)",
                        Some("down") => "Some(b::Fade::Down)",
                        Some("left") => "Some(b::Fade::Left)",
                        Some("right") => "Some(b::Fade::Right)",
                        _ => "None",
                    };
                    let dash = match child.number("dash") {
                        Some(dash) => format!(
                            "Some(({}, {}))",
                            float(dash),
                            float(child.number("dash_gap").unwrap_or(dash))
                        ),
                        None => "None".into(),
                    };
                    out.push_str(&format!(
                        "v.push(b::Op::Shape(b::ShapeOp {{ kind: b::ShapeKind::{kind}, x: {}, y: {}, width: {}, height: {}, corner: {}, fill: {}, picture: {}, fade: {fade}, stroke: {}, dash: {dash}, opacity: {} }})); ",
                        number("x", 0.0),
                        number("y", 0.0),
                        optional("width"),
                        optional("height"),
                        number("corner", 0.0),
                        role(child, "fill"),
                        match child.expr("fill_from") {
                            Some(picture) => format!("Some(rt::url(&{}))", self.expr(picture, Some(&child.source))),
                            None => "None".into(),
                        },
                        stroke(child),
                        number("opacity", 1.0),
                    ));
                }
                "Series" => {
                    let values = child
                        .expr("values")
                        .map(|list| {
                            format!(
                                "rt::as_list({}).iter().map(rt::as_f64).collect()",
                                self.expr(list, Some(&child.source))
                            )
                        })
                        .unwrap_or_else(|| "Vec::new()".into());
                    let max = match (child.expr("max"), child.number("max")) {
                        (Some(max), _) => {
                            format!("Some(rt::as_f64(&{}))", self.expr(max, Some(&child.source)))
                        }
                        (None, Some(max)) => format!("Some({max:?})"),
                        (None, None) => "None".into(),
                    };
                    out.push_str(&format!(
                        "v.push(b::Op::Series(b::SeriesOp {{ values: {values}, area: {}, max: {max}, fill: {}, stroke: {}, opacity: {} }})); ",
                        child.keyword("kind") == Some("area"),
                        role(child, "fill"),
                        stroke(child),
                        number("opacity", 1.0),
                    ));
                }
                "Pattern" => {
                    let Some(pattern) = child
                        .keyword("name")
                        .and_then(|name| self.app.style.pattern(name))
                    else {
                        return;
                    };
                    let bands: Vec<String> = pattern
                        .bands
                        .iter()
                        .map(|band| {
                            format!(
                                "b::Band {{ width: {}, color: {}, opacity: {} }}",
                                float(band.width),
                                match &band.color {
                                    Some(color) => format!("Some({})", color_expr(color)),
                                    None => "None".into(),
                                },
                                float(band.opacity)
                            )
                        })
                        .collect();
                    out.push_str(&format!(
                        "v.push(b::Op::Pattern(b::PatternOp {{ bands: &[{}], twill: {}, opacity: {} }})); ",
                        bands.join(", "),
                        pattern.twill,
                        number("opacity", 1.0),
                    ));
                }
                _ => {}
            }
        })
    }

    /// `code`, the expression of `element`, with the pointer events it
    /// declares: on a `Button`, only its wheel turns and hover.
    fn pointer_events(&self, element: &Element, code: String) -> String {
        let action = |kind: &str| {
            element
                .pointer_event(kind)
                .map(|event| self.action(event))
                .unwrap_or_else(|| "None".into())
        };
        let (double_tap, menu) = if element.kind == "Button" {
            ("None".to_string(), "None".to_string())
        } else {
            (
                action("DoubleTap"),
                match element.pointer_event("ContextMenu") {
                    Some(menu) => format!("Some({})", self.menu_entries(&menu.children)),
                    None => "None".into(),
                },
            )
        };
        let (up, down) = (action("WheelUp"), action("WheelDown"));
        let hover_event = element.pointer_event("Hover");
        let hover = hover_event
            .and_then(|event| {
                let act = self.action_fn(event)?;
                let delay = event.number("delay").unwrap_or(0.0).max(0.0);
                Some(format!("Some(({act}, {}))", float(delay)))
            })
            .unwrap_or_else(|| "None".into());
        let hover_state = hover_event
            .and_then(|event| event.field("hovered"))
            .map(|field| {
                format!(
                    "Some({})",
                    field_ref(self.session_index(&field.session), field.field)
                )
            })
            .unwrap_or_else(|| "None".into());
        if [&double_tap, &menu, &up, &down, &hover, &hover_state]
            .iter()
            .all(|code| code.as_str() == "None")
        {
            return code;
        }
        format!(
            "b::pointer_events(c, {}, b::PointerEvents {{ double_tap: {double_tap}, wheel_up: {up}, wheel_down: {down}, hover: {hover}, hover_state: {hover_state} }}, {menu}, {code})",
            string(element.id.as_deref().unwrap_or(&element.path))
        )
    }

    /// The entries of a `Menu` or `ContextMenu`, through any control flow.
    fn menu_entries(&self, children: &[Node]) -> String {
        self.entries(
            children,
            "b::MenuEntry",
            &|out, child| match child.kind.as_str() {
                "Divider" => out.push_str("v.push(b::MenuEntry::Divider); "),
                "MenuItem" => {
                    let at = Some(&child.source);
                    let checked = match child.expr("checked") {
                        Some(expr) => format!("Some({})", self.condition(expr)),
                        None => "None".into(),
                    };
                    out.push_str(&format!(
                        "v.push(b::menu_item(c, {}, {}, {}, {}, {checked}, {}, {}, {}, {}, {})); ",
                        string(child.id.as_deref().unwrap_or(&child.path)),
                        child
                            .text("label")
                            .map(|label| self.text(label, at))
                            .unwrap_or_else(|| "String::new()".into()),
                        self.icon(child.icon("icon")),
                        child.keyword("role") == Some("destructive"),
                        self.enabled(child),
                        self.pick(child),
                        self.paste_field(child),
                        self.shortcut(child),
                        self.action(child)
                    ));
                }
                other => self.unsupported(format!("`{other}` in a `Menu`"), Some(&child.source)),
            },
        )
    }

    fn tabs(&self, element: &Element, c: &str) -> Option<String> {
        let at = Some(&element.source);
        let Some(field) = element.field("selection") else {
            self.unsupported("`Tabs` without a draft".into(), at);
            return None;
        };
        let session = self.session_index(&field.session);
        let target = field_ref(session, field.field);
        // The tabs, through any control flow around them.
        let tabs = self.entries(
            &element.children,
            "(V, String, Option<&'static str>, bool)",
            &|out, tab| {
                if tab.kind == "TabAccessory" {
                    return;
                }
                if tab.kind != "Tab" {
                    self.unsupported(format!("`{}` among `Tab`s", tab.kind), Some(&tab.source));
                    return;
                }
                let Some(value) = tab.expr("value") else {
                    return;
                };
                out.push_str(&format!(
                    "v.push(({}, {}, {}, {})); ",
                    self.expr(value, Some(&tab.source)),
                    tab.text("label")
                        .map(|label| self.text(label, Some(&tab.source)))
                        .unwrap_or_else(|| "String::new()".into()),
                    self.icon(tab.icon("icon")),
                    tab.keyword("display") == Some("icon"),
                ));
            },
        );
        // The bar kept with the tabs, while it is shown.
        let accessory = element
            .children
            .iter()
            .find_map(|node| match node {
                Node::Element(accessory) if accessory.kind == "TabAccessory" => Some(accessory),
                _ => None,
            })
            .map(|accessory| {
                format!(
                    "if {} {{ Some({}) }} else {{ None }}",
                    accessory
                        .expr("shown")
                        .map(|shown| self.condition(shown))
                        .unwrap_or_else(|| "true".into()),
                    self.children(&accessory.children, Axis::Column)
                )
            })
            .unwrap_or_else(|| "None".into());
        // The content of the chosen one.
        let content = self.entries(&element.children, "b::El", &|out, tab| {
            if tab.kind != "Tab" {
                return;
            }
            let Some(value) = tab.expr("value") else {
                return;
            };
            out.push_str(&format!(
                "if selected == {} {{ v.extend({}); }} ",
                self.expr(value, Some(&tab.source)),
                self.children(&tab.children, Axis::Column)
            ));
        });
        // A chosen tab that is gone gives way to `fallback`, or to the
        // first tab. `bar: floating` is for phones: on desktops the bar
        // stays as it is.
        let fallback = match element.expr("fallback") {
            Some(fallback) => format!("Some({})", self.expr(fallback, at)),
            None => "None".into(),
        };
        Some(format!(
            "{{ let tabs = {tabs}; let selected = b::tab_selection({c}, &tabs, c.session({session}, {}), {fallback}, &b::Model::Field({target}, None)); b::tabs({c}, {}, tabs, selected.clone(), b::Model::Field({target}, None), {content}, {accessory}) }}",
            field.field,
            string(element.id.as_deref().unwrap_or(&element.path)),
        ))
    }

    // MARK: - Properties

    fn flex(&self, element: &Element) -> String {
        let fallback = if element.kind == "Row" {
            "center"
        } else {
            "leading"
        };
        let align = match element.keyword("align").unwrap_or(fallback) {
            "leading" | "top" => "Start",
            "center" => "Center",
            "trailing" | "bottom" => "End",
            "baseline" => "Baseline",
            other => {
                self.unsupported(
                    format!("`{}(align: {other})`", element.kind),
                    Some(&element.source),
                );
                "Start"
            }
        };
        // `style!` lengths for this platform are already written in place
        // of the element's own (`bern_target_api::style::for_platforms`).
        format!(
            "b::Flex {{ gap: {}, pad: b::Pad {{ all: {}, x: {}, y: {} }}, width: {}, max_width: {}, height: {}, align: b::Align::{align} }}",
            self.number(element, "gap", 0.0),
            self.number(element, "padding", 0.0),
            self.optional_length(element, "padding_x"),
            self.optional_length(element, "padding_y"),
            self.length(element, "width"),
            self.optional_length(element, "max_width"),
            self.length(element, "height"),
        )
    }

    /// A length in points: a number, or one bound to an expression.
    fn length_value(&self, element: &Element, name: &str) -> Option<String> {
        match element.prop(name)? {
            Prop::Number { value } => Some(float(*value)),
            Prop::Expr { expr } => Some(self.animated(
                element,
                name,
                format!(
                    "(rt::as_f64(&{}) as f32)",
                    self.expr(expr, Some(&element.source))
                ),
            )),
            Prop::Keyword { value } => {
                if !(element.kind == "Button" && name == "width" && value == "fill") {
                    self.unsupported(
                        format!("`{}({name}: {value})`", element.kind),
                        Some(&element.source),
                    );
                }
                None
            }
            _ => None,
        }
    }

    fn number(&self, element: &Element, name: &str, fallback: f64) -> String {
        self.length_value(element, name)
            .unwrap_or_else(|| float(fallback))
    }

    fn optional_length(&self, element: &Element, name: &str) -> String {
        match self.length_value(element, name) {
            Some(value) => format!("Some({value})"),
            None => "None".into(),
        }
    }

    fn length(&self, element: &Element, name: &str) -> String {
        match self.length_value(element, name) {
            Some(value) => format!("b::Len::Fixed({value})"),
            None => "b::Len::Auto".into(),
        }
    }

    fn text_color(&self, element: &Element) -> String {
        match element.keyword("color") {
            Some(color) => format!("Some({})", string(color)),
            None => "None".into(),
        }
    }

    fn enabled(&self, element: &Element) -> String {
        match element.expr("enabled") {
            Some(expr) => self.condition(expr),
            None => "true".into(),
        }
    }

    fn repeat_props(&self, element: &Element) -> (String, String, String) {
        let repeat = match element.expr("repeat") {
            Some(expr) => self.condition(expr),
            None => match element.keyword("repeat") {
                Some("true") => "true".into(),
                _ => "false".into(),
            },
        };
        let seconds = |name: &str, default: f64| match element.prop(name) {
            Some(Prop::Number { value }) => format!("{value:?}"),
            Some(Prop::Expr { expr }) => {
                format!("rt::as_f64(&{})", self.expr(expr, Some(&element.source)))
            }
            _ => format!("{default:?}"),
        };
        (
            repeat,
            seconds("repeat_delay", 0.35),
            seconds("repeat_interval", 0.1),
        )
    }

    fn icon_name<'n>(&self, name: &'n str) -> &'n str {
        self.icons.borrow_mut().insert(name.to_string());
        name
    }

    fn icon(&self, name: Option<&str>) -> String {
        match name {
            Some(name) => format!("Some({})", string(self.icon_name(name))),
            None => "None".into(),
        }
    }

    fn pick(&self, element: &Element) -> String {
        if let Some(field) = element.field("save") {
            let suggested_name = element
                .text("suggested_name")
                .map(|t| format!("Some({})", self.text(t, Some(&element.source))))
                .unwrap_or_else(|| "None".into());
            return format!(
                "Some(b::FilePrompt {{ field: {}, kinds: {}, save: true, suggested_name: {suggested_name} }})",
                field_ref(self.session_index(&field.session), field.field),
                string(element.keyword("files").unwrap_or("any"))
            );
        }
        match element.field("pick") {
            Some(field) => format!(
                "Some(b::FilePrompt {{ field: {}, kinds: {}, save: false, suggested_name: None }})",
                field_ref(self.session_index(&field.session), field.field),
                string(element.keyword("files").unwrap_or("any"))
            ),
            None => "None".into(),
        }
    }

    fn session_index(&self, session: &str) -> usize {
        self.app
            .sessions
            .iter()
            .position(|candidate| candidate.name == session)
            .unwrap_or(0)
    }

    fn field_type(&self, field: &bern_ir::FieldRef) -> Type {
        self.app
            .session(&field.session)
            .and_then(|session| session.fields.get(field.field))
            .map(|field| field.ty.clone())
            .unwrap_or(Type::Unit)
    }

    /// The options of a picker: the variants of its enum, with their
    /// labels.
    fn options(&self, element: &Element, ty: Option<&Type>) -> Option<String> {
        // Explicit options, with labels that may follow state.
        if !element.children.is_empty() {
            return Some(
                self.entries(&element.children, "(V, String)", &|out, child| {
                    if child.kind != "PickerOption" {
                        self.unsupported(
                            format!("`{}` in a `Picker`", child.kind),
                            Some(&child.source),
                        );
                        return;
                    }
                    let at = Some(&child.source);
                    let value = child
                        .expr("value")
                        .map(|value| self.expr(value, at))
                        .unwrap_or_else(|| "V::Unit".into());
                    let label = child
                        .text("label")
                        .map(|label| self.text(label, at))
                        .unwrap_or_else(|| "String::new()".into());
                    out.push_str(&format!("v.push(({value}, {label})); "));
                }),
            );
        }
        let Some(Type::Enum { name }) = ty else {
            self.unsupported(
                "a `Picker` of anything but an enum".into(),
                Some(&element.source),
            );
            return None;
        };
        let def = self.app.types.enum_def(name)?;
        if !def.is_unit_only() {
            self.unsupported(
                format!("a `Picker` of `{name}`, whose variants carry data"),
                Some(&element.source),
            );
            return None;
        }
        let options: Vec<String> = (0..def.variants.len())
            .map(|index| {
                format!(
                    "(rt::variant({index}, vec![]), b::text::label({}, {index}))",
                    string(name)
                )
            })
            .collect();
        Some(format!("vec![{}]", options.join(", ")))
    }

    /// What a control shows and changes: its draft field, after which its
    /// action runs; or the value `controlled` reads, which a change commits
    /// by running the action's command with the new value in its place.
    fn model(&self, element: &Element, controlled: &str) -> Option<String> {
        let at = Some(&element.source);
        if let Some(expr) = element.expr(controlled) {
            return Some(format!(
                "b::Model::Controlled({}, {})",
                self.expr(expr, at),
                self.commit(element, expr)
            ));
        }
        let Some(field) = element.field("value") else {
            self.unsupported(format!("a `{}` without a value", element.kind), at);
            return None;
        };
        Some(format!(
            "b::Model::Field({}, {})",
            field_ref(self.session_index(&field.session), field.field),
            self.action(element)
        ))
    }

    /// What a change of a value the engine holds runs: the action's
    /// command, with the new value in place of `controlled`.
    fn commit(&self, element: &Element, controlled: &Expr) -> String {
        let at = Some(&element.source);
        let commit = match element.action.as_ref() {
            Some(Action::Engine { command, args }) => {
                let values: Vec<_> = args
                    .iter()
                    .map(|arg| {
                        if arg != controlled {
                            self.expr(arg, at)
                        } else if arg.ty == Type::Int {
                            "V::Int(rt::as_f64(&v).round() as i64)".to_string()
                        } else {
                            "v.clone()".to_string()
                        }
                    })
                    .collect();
                format!("b::dispatch(c, {command}, vec![{}])", values.join(", "))
            }
            Some(other) => self.action_body(other, at),
            None => String::new(),
        };
        format!("std::rc::Rc::new(|c: &b::Ctx, v: V| {{ {commit}; }})")
    }

    // MARK: - Expressions, texts and actions

    fn binding(&self, binding: &Binding, at: Option<&SourceLocation>) -> String {
        let indices = |path: &[usize]| {
            path.iter()
                .map(|index| index.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        };
        match binding {
            Binding::Engine { field, path: p } if p.is_empty() => format!("c.engine({field})"),
            Binding::Engine { field, path: p } => {
                format!("c.engine_at({field}, &[{}])", indices(p))
            }
            Binding::Session {
                session,
                field,
                path: p,
            } if p.is_empty() => {
                format!("c.session({}, {field})", self.session_index(session))
            }
            Binding::Session {
                session,
                field,
                path: p,
            } => format!(
                "c.session_at({}, {field}, &[{}])",
                self.session_index(session),
                indices(p)
            ),
            Binding::Local { name, path: p, .. } if p.is_empty() => {
                format!("c.local({})", string(name))
            }
            Binding::Local { name, path: p, .. } => {
                format!("c.local_at({}, &[{}])", string(name), indices(p))
            }
            // No foldable runs this target.
            Binding::Window { field } if field == "fold" => value_expr(&Value::Float(0.0)),
            Binding::Window { field } => {
                if !matches!(
                    field.as_str(),
                    "compact"
                        | "medium"
                        | "expanded"
                        | "large"
                        | "short"
                        | "rail"
                        | "unfolded"
                        | "tabletop"
                        | "keyboard"
                        | "touch"
                        | "tv"
                        | "low_ram"
                        | "idle"
                        | "hovered"
                        | "fullscreen"
                        | "menu_bar"
                        | "key"
                ) {
                    self.unsupported(format!("`window.{field}`"), at);
                }
                format!("c.window({})", string(field))
            }
            Binding::Player { player, field } => {
                if !bern_ir::PLAYER_FIELDS.contains(&field.as_str()) {
                    self.unsupported(format!("`players.{player}.{field}`"), at);
                }
                format!("c.player({}, {})", string(player), string(field))
            }
        }
    }

    fn expr(&self, expr: &Expr, at: Option<&SourceLocation>) -> String {
        match &expr.kind {
            ExprKind::Literal { value } => value_expr(value),
            ExprKind::Corner { radius, .. } => value_expr(&Value::Float(*radius)),
            ExprKind::Binding { binding } => self.binding(binding, at),
            ExprKind::Variant { variant, fields } => {
                let values: Vec<_> = fields.iter().map(|field| self.expr(field, at)).collect();
                format!("rt::variant({variant}, vec![{}])", values.join(", "))
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => format!(
                "(if {} {{ {} }} else {{ {} }})",
                self.condition(cond),
                self.expr(then, at),
                self.expr(otherwise, at)
            ),
            ExprKind::Not { expr } => format!("rt::not({})", self.expr(expr, at)),
            ExprKind::Neg { expr } => format!("rt::neg({})", self.expr(expr, at)),
            ExprKind::Binary { op, lhs, rhs } => {
                let (left, right) = (self.expr(lhs, at), self.expr(rhs, at));
                match op {
                    BinaryOp::And => format!("rt::and({left}, || {right})"),
                    BinaryOp::Or => format!("rt::or({left}, || {right})"),
                    other => {
                        let name = match other {
                            BinaryOp::Eq => "eq",
                            BinaryOp::Ne => "ne",
                            BinaryOp::Lt => "lt",
                            BinaryOp::Le => "le",
                            BinaryOp::Gt => "gt",
                            _ => "ge",
                        };
                        format!("rt::{name}({left}, {right})")
                    }
                }
            }
        }
    }

    fn condition(&self, expr: &Expr) -> String {
        format!("rt::truthy(&{})", self.expr(expr, None))
    }

    /// A `tr!` argument: numbers keep their value for plural branches,
    /// dates stay dates, enums are their labels.
    fn argument(&self, expr: &Expr, at: Option<&SourceLocation>) -> String {
        let value = self.expr(expr, at);
        match &expr.ty {
            Type::Record { name } if name == bern_protocol::format::CALENDAR_DATE => {
                format!("b::text::date(&{value})")
            }
            Type::Enum { name } => format!("b::text::arg(&{value}, Some({}))", string(name)),
            _ => format!("b::text::arg(&{value}, None)"),
        }
    }

    fn text(&self, text: &Text, at: Option<&SourceLocation>) -> String {
        match text {
            Text::Localized { text, args } => {
                if text.params.is_empty() {
                    format!("b::text::tr({})", string(&text.key))
                } else {
                    let values: Vec<_> = text
                        .params
                        .iter()
                        .map(|param| {
                            let value = args
                                .iter()
                                .find(|(name, _)| name == param)
                                .map(|(_, expr)| self.argument(expr, at))
                                .unwrap_or_else(|| "b::text::arg(&V::Unit, None)".into());
                            format!("({}, {value})", string(param))
                        })
                        .collect();
                    format!(
                        "b::text::fmt({}, &[{}])",
                        string(&text.key),
                        values.join(", ")
                    )
                }
            }
            Text::Dynamic { expr } => {
                let value = self.expr(expr, at);
                match &expr.ty {
                    Type::Enum { name } => {
                        format!("b::text::display(&{value}, Some({}))", string(name))
                    }
                    _ => format!("rt::plain(&{value})"),
                }
            }
        }
    }

    fn action_body(&self, action: &Action, at: Option<&SourceLocation>) -> String {
        match action {
            Action::Engine { command, args } => {
                let values: Vec<_> = args.iter().map(|arg| self.expr(arg, at)).collect();
                format!("b::dispatch(c, {command}, vec![{}])", values.join(", "))
            }
            Action::Session { field, op } => {
                let target = field_ref(self.session_index(&field.session), field.field);
                match op {
                    SessionOp::Set { value } => {
                        format!("b::session_set(c, {target}, {})", self.expr(value, at))
                    }
                    SessionOp::Toggle => format!("b::session_toggle(c, {target})"),
                    SessionOp::PushStr { value } => {
                        format!("b::session_push_str(c, {target}, {})", self.expr(value, at))
                    }
                    SessionOp::Pop => format!("b::session_pop(c, {target})"),
                    SessionOp::Add { delta } => {
                        format!("b::session_add(c, {target}, {})", self.expr(delta, at))
                    }
                }
            }
            Action::Window { op, window, key } => {
                let op_name = match op {
                    bern_ir::WindowOp::Open | bern_ir::WindowOp::Activate => "Open",
                    bern_ir::WindowOp::Close => "Close",
                    bern_ir::WindowOp::ToggleFullscreen => "ToggleFullscreen",
                };
                match key {
                    Some(key) => format!(
                        "b::window_command_keyed(c, b::WindowOp::{op_name}, {}, rt::plain(&{}))",
                        string(window),
                        self.expr(key, at)
                    ),
                    None => format!(
                        "b::window_command(c, b::WindowOp::{op_name}, {})",
                        string(window)
                    ),
                }
            }
            Action::Media { player, op, args } => format!(
                "b::media(c, b::MediaOp::{}, {}, vec![{}])",
                match op {
                    bern_ir::MediaOp::Open => "Open",
                    bern_ir::MediaOp::Play => "Play",
                    bern_ir::MediaOp::Pause => "Pause",
                    bern_ir::MediaOp::Seek => "Seek",
                    bern_ir::MediaOp::SetVolume => "SetVolume",
                    bern_ir::MediaOp::SetMuted => "SetMuted",
                },
                string(player),
                args.iter()
                    .map(|arg| self.expr(arg, at))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// An element's action closure (`b::act(...)`), then the draft it clears.
    fn action_fn(&self, element: &Element) -> Option<String> {
        let at = Some(&element.source);
        let action = element.action.as_ref()?;
        let clear = element
            .clearing()
            .map(|clear| format!("{};", self.action_body(&clear, at)))
            .unwrap_or_default();
        Some(format!(
            "b::act(|c: &b::Ctx| {{ {}; {clear} }})",
            self.action_body(action, at)
        ))
    }

    /// An element's action, then the draft it clears.
    fn action(&self, element: &Element) -> String {
        match self.action_fn(element) {
            Some(act) => format!("Some({act})"),
            None => "None".into(),
        }
    }
}

fn field_ref(session: usize, field: usize) -> String {
    format!("b::Field {{ session: {session}, field: {field} }}")
}

/// One state's look from its effects; what the target cannot show is
/// left to the shared check.
fn look(effects: &[StyleEffect]) -> String {
    let mut fields = Vec::new();
    for effect in effects {
        match effect {
            StyleEffect::Background { color } => {
                fields.push(format!("background: Some({})", color_expr(color)))
            }
            StyleEffect::Foreground { color } => {
                fields.push(format!("foreground: Some({})", color_expr(color)))
            }
            StyleEffect::Border { color, width } => fields.push(format!(
                "border: Some(({}, {}))",
                color_expr(color),
                float(*width)
            )),
            StyleEffect::Shadow { radius, y, opacity } => fields.push(format!(
                "shadow: Some(({}, {}, {}))",
                float(*radius),
                float(*y),
                float(*opacity)
            )),
            StyleEffect::Opacity { value, .. } => {
                fields.push(format!("opacity: Some({})", float(*value)))
            }
            StyleEffect::Fill { color } => {
                fields.push(format!("fill: Some({})", color_expr(color)))
            }
            StyleEffect::Scale { x, y, motion } => {
                fields.push(format!("scale: Some(({}, {}))", float(*x), float(*y)));
                fields.push(format!("motion: Some({})", motion::constant("M", motion)));
            }
            StyleEffect::Nothing => fields.push("none: true".into()),
            _ => {}
        }
    }
    fields.push("..b::Look::NONE".into());
    format!("b::Look {{ {} }}", fields.join(", "))
}

/// Whether an element among `nodes`, through conditions and lists, shows
/// only while the pointer is over its container (`reveal: hover`).
fn reveals(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) if element.kind == "ForEach" => reveals(&element.children),
        Node::Element(element) => element.prop("reveal").is_some(),
        Node::If(node) => {
            node.branches.iter().any(|(_, body)| reveals(body)) || reveals(&node.otherwise)
        }
        Node::IfLet(node) => reveals(&node.then) || reveals(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| reveals(&arm.body)),
        Node::Component(_) => false,
    })
}

fn color_expr(color: &ColorRef) -> String {
    match color {
        ColorRef::Role { role } => format!("b::Color::Role({})", string(role)),
        ColorRef::Fixed { light, dark } => format!(
            "b::Color::Fixed {{ light: ({}, {}, {}), dark: ({}, {}, {}) }}",
            light.red, light.green, light.blue, dark.red, dark.green, dark.blue
        ),
    }
}

fn stack_align(align: Option<&str>) -> &'static str {
    match align.unwrap_or("center") {
        "top_leading" => "TopLeading",
        "top" => "Top",
        "top_trailing" => "TopTrailing",
        "leading" => "Leading",
        "trailing" => "Trailing",
        "bottom_leading" => "BottomLeading",
        "bottom" => "Bottom",
        "bottom_trailing" => "BottomTrailing",
        _ => "Center",
    }
}

/// `large_title` → `LargeTitle`.
fn pascal(keyword: &str) -> String {
    keyword
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Generator, pascal};
    use bern_ir::{
        AppInfo, Application, Element, Expr, ExprKind, Languages, Prop, SourceLocation, Text,
        Theme, ThemeMode, WindowCatalog,
    };
    use bern_protocol::{LocalizedText, ProtocolDescriptor, Type, TypeTable, Value};
    use std::collections::BTreeMap;

    fn test_app() -> Application {
        Application {
            ir_version: bern_ir::IR_VERSION,
            app: AppInfo {
                id: "test".into(),
                bundle_id: "test.app".into(),
                name: LocalizedText::default(),
                version: "1".into(),
                icon: None,
                platform_icons: BTreeMap::new(),
                dark_icon: None,
                dark_platform_icons: BTreeMap::new(),
                titlebar_icon: None,
                dark_titlebar_icon: None,
                alternate_icons: BTreeMap::new(),
                publisher: None,
                files_folder: false,
                cleartext_http: false,
                background_audio: false,
                overlays: false,
                photos: false,
                local_network: false,
                opens: Vec::new(),
            },
            languages: Languages {
                supported: vec!["en".into()],
                default: "en".into(),
                strict: true,
            },
            theme: Theme {
                mode: ThemeMode::System,
                brand_seed: None,
                dynamic_color: false,
            },
            protocol: ProtocolDescriptor {
                descriptor_version: 1,
                namespace: "test".into(),
                version: 1,
                types: TypeTable::default(),
                state: vec![],
                commands: vec![],
                events: vec![],
                modules: vec![],
            },
            types: TypeTable::default(),
            sessions: vec![],
            windows: WindowCatalog {
                handle: "Windows".into(),
                primary: "main".into(),
                windows: vec![],
                accent: None,
                palette: None,
                dynamic_color: None,
                appearance: None,
                icon: None,
                font_family: None,
                menu_bar: None,
                status_item: None,
            },
            players: vec![],
            components: vec![],
            texts: vec![],
            resources: vec![],
            layouts: None,
            contracts: vec![],
            style: Default::default(),
            native_files: vec![],
        }
    }

    fn test_element(kind: &str) -> Element {
        Element {
            kind: kind.into(),
            id: Some(kind.to_lowercase()),
            path: kind.into(),
            props: BTreeMap::new(),
            template: None,
            children: vec![],
            action: None,
            source: SourceLocation::default(),
            skeleton: None,
        }
    }

    fn text_prop(value: &str) -> Prop {
        Prop::Text {
            text: Text::Dynamic {
                expr: Expr {
                    ty: Type::Text,
                    kind: ExprKind::Literal {
                        value: Value::Text(value.into()),
                    },
                },
            },
        }
    }

    #[test]
    fn text_supports_the_ruby_metadata_property() {
        let (_, props) = super::COMPONENTS
            .iter()
            .find(|(name, _)| *name == "Text")
            .unwrap();
        assert!(props.contains(&"ruby"));
        assert!(props.contains(&"align"));
        assert!(props.contains(&"streaming"));
    }

    #[test]
    fn text_streaming_emits_prop_and_stream_key_only_when_set() {
        let app = test_app();
        let generator = Generator::new(&app, "macos");

        let mut plain = test_element("Text");
        plain.props.insert("content".into(), text_prop("Hello"));
        let plain_code = generator.element(&plain, "c").unwrap();
        assert!(!plain_code.contains("streaming:"), "{plain_code}");
        assert!(!plain_code.contains("stream_key:"), "{plain_code}");

        let mut streaming = test_element("Text");
        streaming.path = "window/column/text#0".into();
        streaming.props.insert("content".into(), text_prop("Hello"));
        streaming.props.insert(
            "streaming".into(),
            Prop::Expr {
                expr: Expr {
                    ty: Type::Bool,
                    kind: ExprKind::Literal {
                        value: Value::Bool(true),
                    },
                },
            },
        );
        let streaming_code = generator.element(&streaming, "c").unwrap();
        assert!(
            streaming_code
                .contains("streaming: rt::truthy(&bern_ffi::protocol::Value::Bool(true))"),
            "{streaming_code}"
        );
        assert!(
            streaming_code.contains("stream_key: Some(c.key(\"window/column/text#0\"))"),
            "{streaming_code}"
        );
    }

    #[test]
    fn column_and_row_support_max_width_and_text_emits_align() {
        for container in ["Column", "Row"] {
            let (_, props) = super::COMPONENTS
                .iter()
                .find(|(name, _)| *name == container)
                .unwrap();
            assert!(props.contains(&"max_width"));
        }

        let app = test_app();
        let generator = Generator::new(&app, "macos");

        let mut plain_text = test_element("Text");
        plain_text
            .props
            .insert("content".into(), text_prop("Hello"));
        let plain_code = generator.element(&plain_text, "c").unwrap();
        assert!(plain_code.contains("align: None"), "{plain_code}");

        for (keyword, expected) in [
            ("leading", "align: Some(b::gpui::TextAlign::Left)"),
            ("center", "align: Some(b::gpui::TextAlign::Center)"),
            ("trailing", "align: Some(b::gpui::TextAlign::Right)"),
        ] {
            let mut aligned = test_element("Text");
            aligned.props.insert("content".into(), text_prop("Hello"));
            aligned.props.insert(
                "align".into(),
                Prop::Keyword {
                    value: keyword.into(),
                },
            );
            let code = generator.element(&aligned, "c").unwrap();
            assert!(code.contains(expected), "{code}");
        }

        let mut col = test_element("Column");
        col.props
            .insert("max_width".into(), Prop::Number { value: 480.0 });
        let col_code = generator.flex(&col);
        assert!(col_code.contains("max_width: Some(480.0)"), "{col_code}");

        let plain_row = test_element("Row");
        let row_code = generator.flex(&plain_row);
        assert!(row_code.contains("max_width: None"), "{row_code}");
    }

    #[test]
    fn keywords_become_variants() {
        assert_eq!(pascal("large_title"), "LargeTitle");
        assert_eq!(pascal("title2"), "Title2");
        assert_eq!(pascal("prominent"), "Prominent");
    }

    #[test]
    fn cursor_hidden_codegen_and_motion_capability() {
        use bern_target_api::Target as _;
        assert!(
            crate::Gpui::MACOS
                .descriptor()
                .motion
                .contains(&"cursor_hidden")
        );
        assert!(super::COMMON.contains(&"cursor_hidden"));

        let app = test_app();
        let generator = Generator::new(&app, "macos");

        let mut plain_text = test_element("Text");
        plain_text
            .props
            .insert("content".into(), text_prop("Hello"));
        let plain_code = generator.element(&plain_text, "c").unwrap();
        assert!(!plain_code.contains("b::cursor_hidden("), "{plain_code}");

        let mut hidden_text = plain_text;
        hidden_text.props.insert(
            "cursor_hidden".into(),
            Prop::Expr {
                expr: Expr {
                    ty: Type::Bool,
                    kind: ExprKind::Literal {
                        value: Value::Bool(true),
                    },
                },
            },
        );
        let hidden_code = generator.element(&hidden_text, "c").unwrap();
        assert!(
            hidden_code.contains(
                "b::cursor_hidden(c, rt::truthy(&bern_ffi::protocol::Value::Bool(true)),"
            ),
            "{hidden_code}"
        );
    }

    #[test]
    fn native_view_multifile_build_and_eject() {
        let mut app = test_app();
        let mut native_el = test_element("NativeView");
        native_el.id = Some("canvas".into());
        native_el.props.insert("label".into(), text_prop("Canvas"));
        native_el.props.insert(
            "gpui".into(),
            Prop::NativeFile {
                path: "src/native/canvas.gpui.rs".into(),
            },
        );
        native_el.props.insert(
            "qt".into(),
            Prop::NativeFile {
                path: "src/native/canvas.qt.cpp".into(),
            },
        );
        app.components.push(bern_ir::ComponentDef {
            name: "Main".into(),
            module: Vec::new(),
            params: vec![],
            body: bern_ir::Node::Element(native_el),
            source: SourceLocation::default(),
            cached: false,
        });

        // Single-file (no companions): keep existing eject layout and inline fallback.
        app.native_files = vec![bern_ir::native::NativeFileDef {
            path: "src/native/canvas.gpui.rs".into(),
            backend: "gpui".into(),
            source: "pub fn render() {}\n".into(),
            companions: vec![],
        }];
        let gen_single = Generator::new(&app, "macos");
        assert!(gen_single.native_view_fallback_files().is_empty());
        let split_single = gen_single.generate_split(0, "descriptor");
        assert!(
            gen_single.diagnostics.borrow().is_empty(),
            "{:?}",
            gen_single.diagnostics.borrow()
        );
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
            path: "src/native/canvas.gpui/tile.rs".into(),
            rel_path: "canvas.gpui/tile.rs".into(),
            source: "pub fn tile() {}\n".into(),
        }];
        let gen_multi = Generator::new(&app, "macos");
        let ui_multi = gen_multi.generate(0, "descriptor");
        assert!(
            ui_multi.contains("#[path = \"native\"]\nmod native_main_canvas"),
            "{ui_multi}"
        );
        assert!(
            ui_multi.contains("#[path = \"main_canvas/canvas.gpui.rs\"]"),
            "{ui_multi}"
        );
        let fallback_files = gen_multi.native_view_fallback_files();
        assert!(
            fallback_files
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gpui.rs")
        );
        assert!(
            fallback_files
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gpui/tile.rs")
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
            native_mod_multi.contains("#[path = \"main_canvas/canvas.gpui.rs\"]"),
            "{native_mod_multi}"
        );
        assert!(
            split_multi
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gpui.rs")
        );
        assert!(
            split_multi
                .iter()
                .any(|(p, _)| p == "native/main_canvas/canvas.gpui/tile.rs")
        );
    }

    #[test]
    fn popover_and_split_button_propagate_panel_corners_to_children() {
        let app = test_app();
        let generator = Generator::new(&app, "macos");

        let mut single_pop = test_element("PopoverButton");
        single_pop.id = Some("pop_one".into());
        single_pop.props.insert("label".into(), text_prop("Open"));
        single_pop
            .children
            .push(super::Node::Element(test_element("Stack")));
        let single_code = generator.element(&single_pop, "c").unwrap();
        assert!(single_code.contains(".in_popover()"), "{single_code}");
        assert!(single_code.contains(".corners(15)"), "{single_code}");

        let mut multi_pop = test_element("PopoverButton");
        multi_pop.id = Some("pop_two".into());
        multi_pop.props.insert("label".into(), text_prop("Open"));
        multi_pop
            .children
            .push(super::Node::Element(test_element("Stack")));
        multi_pop
            .children
            .push(super::Node::Element(test_element("Stack")));
        let multi_code = generator.element(&multi_pop, "c").unwrap();
        assert!(multi_code.contains(".in_popover()"), "{multi_code}");
        assert!(multi_code.contains(".corners(3)"), "{multi_code}");
        assert!(multi_code.contains(".corners(12)"), "{multi_code}");
    }

    #[test]
    fn component_names_exist_in_ir_spec_and_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for &name in super::COMPONENT_NAMES {
            assert!(
                seen.insert(name),
                "duplicate entry `{name}` in COMPONENT_NAMES"
            );
            assert!(
                bern_ir::spec::COMPONENTS
                    .iter()
                    .any(|spec| spec.name == name),
                "COMPONENT_NAMES entry `{name}` is not present in bern_ir::spec::COMPONENTS"
            );
        }
    }

    #[test]
    fn text_lines_zero_emits_none_while_positive_lines_clamp() {
        let app = test_app();
        let generator = Generator::new(&app, "macos");

        let mut zero = test_element("Text");
        zero.props.insert("content".into(), text_prop("Zero"));
        zero.props
            .insert("lines".into(), bern_ir::Prop::Number { value: 0.0 });
        let zero_code = generator.element(&zero, "c").unwrap();
        assert!(zero_code.contains("lines: None"), "{zero_code}");

        let mut negative = test_element("Text");
        negative.props.insert("content".into(), text_prop("Neg"));
        negative
            .props
            .insert("lines".into(), bern_ir::Prop::Number { value: -3.0 });
        let neg_code = generator.element(&negative, "c").unwrap();
        assert!(neg_code.contains("lines: None"), "{neg_code}");

        let mut two = test_element("Text");
        two.props.insert("content".into(), text_prop("Two"));
        two.props
            .insert("lines".into(), bern_ir::Prop::Number { value: 2.0 });
        let two_code = generator.element(&two, "c").unwrap();
        assert!(two_code.contains("lines: Some(2)"), "{two_code}");
    }
}
