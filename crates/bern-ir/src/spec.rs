//! Built-in component specifications.
//!
//! This table is the single definition of which components exist, which
//! properties they accept and how their children and actions are shaped.
//! The macros, the compiler and every target read it, so a component is
//! described once and never inferred from one backend's behaviour.

/// How a property value is written and checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    /// Stable control identity: an identifier or a text literal.
    Id,
    /// One of a fixed set of keywords.
    Keyword(&'static [&'static str]),
    /// `tr!` text or a displayable binding (text, int, float, labelled enum).
    DisplayText,
    /// Only `tr!` text; used where data would make no sense (window titles).
    LocalizedText,
    /// Icon name literal from the Bern icon set (SF Symbols naming).
    Icon,
    /// Name literal of a declared image resource (PNG or JPEG), such as
    /// `"images/cover.png"`.
    ImageResource,
    /// A bundled SVG document, with CSS/SMIL and document-local scripts.
    SvgResource,
    /// Numeric literal in logical units.
    Number,
    /// A keyboard shortcut: a literal such as `"cmd+k"`, `"space"` or
    /// `"cmd+shift+p"`, checked when the application is built (see
    /// [`parse_shortcut`]), or a text the shortcut follows while the
    /// application runs, such as `app.keys.open`, read by the same rules;
    /// a text that is empty or no shortcut gives none.
    Shortcut,
    /// A length in logical units: a literal, or a numeric expression the
    /// length follows, such as `if window.idle { 0 } else { 24 }`.
    Length,
    /// The kinds of file a control accepts, a literal such as
    /// `"video .ass .srt"`; see [`parse_file_kinds`].
    FileKinds,
    /// Writable session field holding a `MediaSource`, `Option<MediaSource>`,
    /// or `Vec<MediaSource>`: the file(s) the user chose or dropped.
    FileField,
    /// Writable session field holding a `MediaSource`, `Option<MediaSource>`,
    /// or `String`: the destination chosen in a save dialog.
    SaveFileField,
    /// Writable session `CalendarDate` field.
    DateField,
    /// Read-only `CalendarDate` expression.
    DateValue,
    /// Writable session `i64` or `String` field holding the key of the
    /// item a scroll view stands at.
    PositionField,
    /// A literal `true` or `false`, fixed when the application is built.
    Flag,
    /// Numeric restricted expression (int or float), read only.
    NumberValue,
    /// Boolean restricted expression.
    Bool,
    /// Text restricted expression, read only, such as `app.name`.
    TextValue,
    /// Writable session text field.
    TextField,
    /// Writable session bool field.
    BoolField,
    /// Writable session float field.
    NumberField,
    /// Writable session integer (`i64`) field, such as reorder indices.
    IntField,
    /// Writable session `Option<f64>` field, written by the element and
    /// cleared to `None` when what it reports ends.
    OptionalNumberField,
    /// Writable session enum field whose variants all carry labels.
    PickerField,
    /// Writable session enum field selecting among child items.
    SelectionField,
    /// Value matching the enclosing selection field's enum.
    SelectionValue,
    /// List binding of records feeding a row template.
    Items,
    /// Field name of the row record used as stable key.
    KeyField,
    /// Writable session list of a route enum.
    PathField,
    /// Writable session list of `String` or `i64` keys: the rows of a
    /// `Table` that are chosen.
    KeysField,
    /// Route value for the enclosing navigation path.
    Route,
    /// Window kind identifier.
    WindowId,
    /// Name of the generated window handle type.
    TypeName,
    /// Name of a slot that modules contribute to.
    SlotName,
    /// Name of a style variant the application declares in `style!`.
    StyleVariant,
    /// Name of a transition from `style!`, such as `pop` or `fade`.
    Transition,
    /// Name of a motion token, such as `smooth`.
    MotionToken,
    /// Name pairing two elements as one shared element.
    HeroName,
    /// A text, number or enum value identifying something, read only.
    KeyValue,
    /// A value an element follows, read only: a bool, number, text or
    /// enum, or an optional or a list of them, such as `draft.selected`.
    Watched,
    /// A semantic color role, such as `accent` or `fill.subtle`.
    ColorRole,
    /// A list of numbers, read only, such as the values a `Series` draws.
    NumberList,
    /// Name of a pattern from `style!`.
    PatternName,
    /// Binding of a `MediaSource`, optional or not, followed by the player
    /// the declaration creates.
    MediaSource,
    /// An application player from the `#[bern::players]` catalog.
    Player,
    /// A typed query call such as `app.search(draft.text)`, whose result
    /// feeds the element's template.
    Query,
    /// A feature of the enclosing contract, such as `MediaFeature::Clip`.
    Feature,
    /// Relative path literal to a co-located native UI implementation file
    /// next to the declaring `.rs` file.
    NativeFile,
    /// Identifier naming a prop or draft slot exposed to a `NativeView`.
    NativeName,
    /// Read-only scalar expression passed into a `NativeView`: `bool`, `i64`,
    /// `f64`, `String`, or an optional of `i64`, `f64`, or `String`.
    NativeScalar,
    /// Writable session draft field exposed to a `NativeView`: `bool`, `i64`,
    /// `f64`, `String`, or `Option<f64>`.
    NativeDraftField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PropSpec {
    pub name: &'static str,
    pub kind: PropKind,
    pub required: bool,
}

/// What kind of children a component accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Children {
    None,
    /// Any nodes.
    Any,
    /// Exactly one node.
    One,
    /// Only the listed components (conditional nodes are not allowed).
    Only(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionRule {
    None,
    Required,
    Optional,
}

/// Where a component may appear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    Anywhere,
    /// Only as the root of a component body.
    Root,
    /// Only directly inside one of the listed parents.
    Within(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentSpec {
    pub name: &'static str,
    pub props: &'static [PropSpec],
    pub children: Children,
    pub template: bool,
    pub action: ActionRule,
    pub placement: Placement,
    /// Whether the component is an operable control that needs an `id`.
    pub interactive: bool,
    pub summary: &'static str,
}

impl ComponentSpec {
    pub fn prop(&self, name: &str) -> Option<&'static PropSpec> {
        self.props
            .iter()
            .find(|prop| prop.name == name)
            .or_else(|| {
                self.moves()
                    .then(|| {
                        MOTION_PROPS
                            .iter()
                            .chain(PLACEMENT_PROPS)
                            .find(|prop| prop.name == name)
                    })
                    .flatten()
            })
    }

    /// Whether the element takes the motion properties: everything shown
    /// in a layout, not window, slot or navigation structure.
    pub fn moves(&self) -> bool {
        !matches!(
            self.name,
            "WindowSet"
                | "Window"
                | "Layout"
                | "Slot"
                | "Pages"
                | "PageContent"
                | "Destination"
                | "Detail"
                | "Tab"
                | "MenuItem"
                | "AlertAction"
                | "SidebarItem"
                | "Section"
                | "MenuBar"
                | "StatusItem"
                | "CommandMenu"
                | "CommandItem"
                | "TableColumn"
                | "TableMenu"
                | "QueryStatusHeader"
                | "ContextMenu"
                | "DoubleTap"
                | "WheelUp"
                | "WheelDown"
                | "Hover"
                | "OnCommit"
                | "ScreenBrightness"
                | "NativeValue"
                | "NativeText"
                | "NativeDraft"
                | "NativeAction"
                | "NativeNumber"
                | "NativeBool"
                | "NativeInput"
                | "Fallback"
        )
    }
}

pub use bern_protocol::shortcut::{SHORTCUT_KEYS, parse_shortcut};

/// Pointer events an element declares as children: a double click or
/// tap, a secondary-click menu, wheel turns and pointer hover. They are
/// not visual content, and an element has at most one of each.
pub const POINTER_EVENTS: &[&str] = &["DoubleTap", "ContextMenu", "WheelUp", "WheelDown", "Hover"];

/// The elements that take [`POINTER_EVENTS`]: a `Button`, a `NavLink`,
/// the visual leaves and the layout containers. Menus, pickers, text input
/// and structure keep their own pointer behaviour; wrap such content in a
/// `Stack` to give it events.
pub const POINTER_OWNERS: &[&str] = &[
    "Button",
    "NavLink",
    "Video",
    "NativeView",
    "Slider",
    "Image",
    "Svg",
    "Text",
    "Label",
    "Progress",
    "Column",
    "Row",
    "Grid",
    "Stack",
    "Flow",
    "ScaleBox",
    "Positioned",
];

/// File categories a control may accept besides `.ext` extensions.
pub const FILE_KINDS: &[&str] = &["any", "video", "audio", "picture", "photo", "folder"];

const PICTURE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "heic", "heif", "webp", "avif", "gif", "bmp", "tif", "tiff", "jxl",
];

/// Extensions each file category takes besides the system's own types,
/// since a system may not know some, such as Matroska. Every target uses
/// this table.
pub const FILE_KIND_EXTENSIONS: &[(&str, &[&str])] = &[
    (
        "video",
        &[
            "mp4", "m4v", "mov", "mkv", "webm", "flv", "f4v", "avi", "wmv", "rmvb", "rm", "ts",
            "m2ts", "mts", "ogv", "3gp", "vob", "mpg", "mpeg",
        ],
    ),
    (
        "audio",
        &[
            "mp3", "m4a", "aac", "flac", "ape", "opus", "ogg", "oga", "wav", "aiff", "wma", "dsf",
            "dff",
        ],
    ),
    ("picture", PICTURE_EXTENSIONS),
    ("photo", PICTURE_EXTENSIONS),
];

/// The extensions of a file category from [`FILE_KIND_EXTENSIONS`].
pub fn file_kind_extensions(kind: &str) -> &'static [&'static str] {
    FILE_KIND_EXTENSIONS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or(&[], |(_, extensions)| extensions)
}

/// The media type of an extension outside the file categories, for the
/// systems that offer applications by media type; `None` for one without a
/// known type.
pub fn file_extension_type(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "srt" => "application/x-subrip",
        "ass" | "ssa" => "text/x-ssa",
        "vtt" => "text/vtt",
        "xml" => "text/xml",
        "json" => "application/json",
        "txt" => "text/plain",
        "pdf" => "application/pdf",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mp4" | "m4v" => "video/mp4",
        "flac" => "audio/flac",
        "mp3" => "audio/mpeg",
        _ => return None,
    })
}

/// Normalize the kinds of file a control accepts: categories from
/// [`FILE_KINDS`] and extensions such as `.ass`, separated by spaces or
/// commas, each once.
pub fn parse_file_kinds(text: &str) -> Result<String, String> {
    let mut kinds: Vec<String> = Vec::new();
    for word in text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
    {
        let word = word.to_lowercase();
        let known = match word.strip_prefix('.') {
            Some(ext) => {
                !ext.is_empty()
                    && ext.len() <= 16
                    && ext
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            }
            None => FILE_KINDS.contains(&word.as_str()),
        };
        if !known {
            return Err(format!(
                "`{word}` is neither a kind ({}) nor an extension such as `.srt`",
                FILE_KINDS.join(", ")
            ));
        }
        if kinds.contains(&word) {
            return Err(format!("`{word}` is written twice"));
        }
        kinds.push(word);
    }
    if kinds.is_empty() {
        return Err("name at least one kind, such as \"video\"".into());
    }
    if kinds.len() > 1 && kinds.iter().any(|kind| kind == "any") {
        return Err("`any` already takes every file".into());
    }
    Ok(kinds.join(" "))
}

/// Properties every element shown in a layout takes: how it appears and
/// disappears, how its children make room, and which shared element it is.
/// Containers whose items may sit in `if`, `if let`, `match`
/// and `ForEach`; each branch and template holds only allowed items.
pub const DYNAMIC_ITEMS: &[&str] = &[
    "Sidebar",
    "Tabs",
    "Toolbar",
    "CommandMenu",
    "StatusItem",
    "Menu",
];

/// Roles of a `CommandMenu` in the menu bar: the system's menu of that
/// name takes the items, and the menu shows no title of its own. `about`
/// is the application menu's About item: the items stand in its place.
pub const MENU_ROLES: &[&str] = &["app", "about", "file", "edit", "view", "window", "help"];

/// Drawing components: a target without a canvas lists none of them.
pub const DRAWING: &[&str] = &["Canvas", "Shape", "Series", "Pattern"];

pub const MOTION_PROPS: &[PropSpec] = &[
    opt("appear", PropKind::Transition),
    opt("appear_delay", PropKind::Number),
    opt("disappear", PropKind::Transition),
    opt("reflow", PropKind::MotionToken),
    opt("hero", PropKind::HeroName),
    opt("hero_key", PropKind::KeyValue),
    opt("anchor", PropKind::HeroName),
    opt("reveal", PropKind::Keyword(&["hover"])),
    opt("animate", PropKind::MotionToken),
    opt("appearance", PropKind::Keyword(&["light", "dark"])),
    opt("glass", PropKind::Bool),
    opt("tint", PropKind::ColorRole),
    opt("scroll_scale", PropKind::Number),
    opt("scroll_opacity", PropKind::Number),
    opt("scroll_origin_x", PropKind::Number),
    opt("scroll_origin_y", PropKind::Number),
    opt("nudge", PropKind::Bool),
    opt("nudge_key", PropKind::KeyValue),
    opt("nudge_scale", PropKind::Number),
    opt("nudge_motion", PropKind::MotionToken),
    opt("reduce_motion", PropKind::Bool),
    // While the condition holds the element turns about its center, one
    // turn every `spin_period` seconds (1 unless given), clockwise, or
    // counterclockwise below zero; it stops where it is, and stays still
    // with reduced motion.
    opt("spin", PropKind::Bool),
    opt("spin_period", PropKind::Number),
    // A white light that follows the pointer (a finger while it presses)
    // over the element, even where other elements lie on top of it: its
    // radius is the element's shorter side times `glow`, its centre as
    // opaque as `glow_opacity` (0.4 unless given); it adds to what is
    // drawn and stays inside the element's bounds and corners.
    opt("glow", PropKind::Number),
    opt("glow_opacity", PropKind::Number),
    // The element's picture blurred with this radius in points, kept
    // inside its bounds; it may follow state, with `animate` changing it
    // with that motion.
    opt("blur", PropKind::Length),
    // Opacity from 0 to 1; follows state and animates with `animate`.
    // Elements with their own `opacity` prop (`Marquee`, `Skeleton`,
    // `Shape`, `Series`, `Pattern`) handle it themselves.
    opt("opacity", PropKind::NumberValue),
    opt("stagger", PropKind::Number),
    // Seconds a mouse rests over the element, such as a player's picture,
    // before its window goes idle; with such areas on screen a mouse
    // anywhere else keeps the window awake.
    opt("idle_area", PropKind::Number),
    // While true, hides the pointer cursor over the element, such as a
    // custom-drawn surface or an idle media view.
    opt("cursor_hidden", PropKind::Bool),
    // While true, shows a compile-time projected skeleton placeholder in place
    // of this element after a brief anti-flicker delay, fading smoothly into
    // the real content once ready.
    opt("skeleton", PropKind::Bool),
    // Sample item count (1..=30) for repeated containers (`ForEach`, `List`,
    // `Grid`, `Table`, `PreviewList`) inside a `skeleton` or `Query`.
    opt("skeleton_count", PropKind::Number),
];

/// Where an element sits on the `Rail` it stands in: at a fraction of its
/// length, or between two.
pub const PLACEMENT_PROPS: &[PropSpec] = &[
    opt("at", PropKind::NumberValue),
    opt("from", PropKind::NumberValue),
    opt("to", PropKind::NumberValue),
];

/// Containers that may stagger the appearing of their children.
pub const STAGGERING: &[&str] = &["Column", "Row", "Grid", "Stack", "ForEach", "List"];

/// Whether the component has its own `opacity` prop, so generic motion
/// wrappers must not apply `opacity` a second time.
pub fn has_own_opacity(kind: &str) -> bool {
    matches!(
        kind,
        "Marquee" | "Skeleton" | "Shape" | "Series" | "Pattern"
    )
}

const fn req(name: &'static str, kind: PropKind) -> PropSpec {
    PropSpec {
        name,
        kind,
        required: true,
    }
}

const fn opt(name: &'static str, kind: PropKind) -> PropSpec {
    PropSpec {
        name,
        kind,
        required: false,
    }
}

pub const TEXT_STYLES: &[&str] = &[
    "large_title",
    "title",
    "title2",
    "title3",
    "headline",
    "subheadline",
    "body",
    "callout",
    "footnote",
    "caption",
    "caption2",
    // The platform's control font, as a button's title has it: the text
    // of a capsule button's content matches the platform's own buttons.
    "control",
    // The platform's monospaced font, a little smaller than body: code,
    // commands, file contents.
    "code",
];

pub const EMPHASIS: &[&str] = &["primary", "secondary", "tertiary"];

/// Layout sizes of `Adaptive`, as written in `Layout(size: …)`: the four
/// sizes of the available width, `tv` (for a television), and `watch` (for
/// a watch, regardless of width).
pub const LAYOUT_SIZES: &[&str] = &["compact", "medium", "expanded", "large", "tv", "watch"];

/// The feature an entry with a business action reaches.
const FEATURE: PropSpec = opt("feature", PropKind::Feature);

/// How video fills its frame: keep the aspect ratio and letterbox, keep it
/// and crop, or stretch.
pub const VIDEO_FIT: &[&str] = &["contain", "cover", "fill"];

/// Where the layers of a `Stack` sit when they are smaller than it.
pub const STACK_ALIGN: &[&str] = &[
    "top_leading",
    "top",
    "top_trailing",
    "leading",
    "center",
    "trailing",
    "bottom_leading",
    "bottom",
    "bottom_trailing",
];

/// File extensions an `Image` resource may have.
pub const IMAGE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg"];

const fn spec(
    name: &'static str,
    props: &'static [PropSpec],
    children: Children,
    summary: &'static str,
) -> ComponentSpec {
    ComponentSpec {
        name,
        props,
        children,
        template: false,
        action: ActionRule::None,
        placement: Placement::Anywhere,
        interactive: false,
        summary,
    }
}

/// Where a popover, menu or tip opens beside what opens it.
pub const PLACEMENTS: &[&str] = &["above", "below"];

pub const COMPONENTS: &[ComponentSpec] = &[
    ComponentSpec {
        placement: Placement::Root,
        ..spec(
            "WindowSet",
            &[
                req("handle", PropKind::TypeName),
                req("primary", PropKind::WindowId),
                opt("accent", PropKind::KeyValue),
                opt("palette", PropKind::KeyValue),
                opt("dynamic_color", PropKind::Bool),
                opt("appearance", PropKind::KeyValue),
                opt("icon", PropKind::KeyValue),
                opt("font_family", PropKind::TextValue),
            ],
            Children::Only(&["Window", "MenuBar", "StatusItem"]),
            "Window catalog of a session root, with the application's `MenuBar` and `StatusItem`",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["WindowSet"]),
        ..spec(
            "MenuBar",
            &[],
            Children::Only(&["CommandMenu"]),
            "The application's menus in the menu bar, where the platform has one (macOS, iPadOS, Windows, Linux, and desktop-width Web browsers; `window.menu_bar` holds there): each `CommandMenu` is a menu of its own, or with `role` adds its items to the system's menu of that name. Its items run their commands from any window; the drafts they read and write are the primary window's. Elsewhere it shows nothing",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["WindowSet"]),
        ..spec(
            "StatusItem",
            &[
                req("label", PropKind::LocalizedText),
                opt("icon", PropKind::Icon),
                opt("image", PropKind::SvgResource),
                opt("source", PropKind::ImageResource),
                opt("template", PropKind::Bool),
                opt("title", PropKind::DisplayText),
                opt("panel", PropKind::WindowId),
                opt("login_item", PropKind::Flag),
                opt("shown", PropKind::Bool),
            ],
            Children::Only(&["CommandItem", "CommandMenu", "Divider"]),
            "The application's item in the system's status area, where the platform has one. Its icon comes from `icon` (a symbol on macOS and the app icon on Windows and Linux), `image` (a declared one-colour SVG rendered in the bar's colour), or `source` (a runtime `MediaSource`, such as an in-memory PNG served via `bern::files::serve`; `icon` or `image` may also be supplied as a fallback while `source` is empty). When `template` holds on `source`, the image is tinted to match the system status bar (template image on macOS, dark/light monochrome tint on Windows and Linux); otherwise its colours are preserved. `title` draws short text beside the icon where the platform allows it (the macOS menu bar) and appends to the tooltip elsewhere. `panel` names a `Window` of the same `WindowSet` to toggle anchored near the status item on primary click while right-click keeps showing the menu. `label` is its tooltip and accessible name. Its menu opens the primary window, then has its children, then quits the application; without `panel`, a click on Windows and Linux opens the primary window. With it, closing the last window leaves the application running. `login_item: true` adds “Open at Login” before quitting: while it is checked the system starts the application when the user logs in, with no window, only this item. Its items run without a window: they read engine state and run commands, not drafts. Elsewhere it shows nothing",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["MenuBar", "CommandMenu", "StatusItem"]),
        ..spec(
            "CommandMenu",
            &[
                opt("label", PropKind::LocalizedText),
                opt("role", PropKind::Keyword(MENU_ROLES)),
            ],
            Children::Only(&["CommandItem", "CommandMenu", "Divider"]),
            "A menu of the `MenuBar` titled `label`, or with `role` the system's menu of that name (`app`, `file`, `edit`, `view`, `window`, `help`) taking its items; `about` puts its items in place of the application menu's About item, as `help` puts them in place of the help menu's help item; inside another `CommandMenu` or a `StatusItem` a submenu that opens beside its item; `Divider`s separate groups of items",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["CommandMenu", "StatusItem"]),
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "CommandItem",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("shortcut", PropKind::Shortcut),
                opt("enabled", PropKind::Bool),
                opt("checked", PropKind::Bool),
                opt("pick", PropKind::FileField),
                opt("save", PropKind::SaveFileField),
                opt("suggested_name", PropKind::DisplayText),
                opt("files", PropKind::FileKinds),
                opt("paste", PropKind::TextField),
            ],
            Children::None,
            "A command of a `CommandMenu` or `StatusItem`: the menu shows its `shortcut`, greys it out while `enabled` is false and checks it while `checked` holds; `pick` asks for file(s), `save` asks for a save destination, and `paste` reads the clipboard as `Button` does",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["WindowSet"]),
        action: ActionRule::Optional,
        ..spec(
            "Window",
            &[
                req("id", PropKind::WindowId),
                req("title", PropKind::LocalizedText),
                opt("initial", PropKind::Keyword(&["open", "closed"])),
                opt(
                    "presentation",
                    PropKind::Keyword(&["auto", "virtual", "floating", "native_required"]),
                ),
                opt(
                    "role",
                    PropKind::Keyword(&["standard", "settings", "dialog", "utility"]),
                ),
                opt("overlay", PropKind::Id),
                opt("width", PropKind::Number),
                opt("height", PropKind::Length),
                opt("min_width", PropKind::Number),
                opt("min_height", PropKind::Number),
                opt("max_width", PropKind::Number),
                opt("max_height", PropKind::Number),
                opt(
                    "resizable",
                    PropKind::Keyword(&["both", "horizontal", "vertical", "none"]),
                ),
                opt("confirm_close", PropKind::Bool),
                opt("close_message", PropKind::LocalizedText),
                opt(
                    "chrome",
                    PropKind::Keyword(&["standard", "unified", "borderless"]),
                ),
                opt("always_on_top", PropKind::Bool),
                opt("hide_on_deactivate", PropKind::Bool),
                opt("snap_to_edges", PropKind::Bool),
                opt("skip_taskbar", PropKind::Flag),
                opt("multi", PropKind::Flag),
                opt("backdrop", PropKind::TextValue),
                opt("appearance", PropKind::TextValue),
                opt("persist_frame", PropKind::Flag),
                opt("hover_leave_delay", PropKind::Number),
                opt("attach_to", PropKind::WindowId),
                opt("attach_edge", PropKind::Keyword(&["top", "bottom"])),
                opt("attach_gap", PropKind::Number),
                opt("attach_inset", PropKind::Number),
                opt("pass_through", PropKind::Flag),
                opt("no_activate", PropKind::Flag),
                opt("shown", PropKind::Bool),
                opt("immersive", PropKind::Bool),
                opt("landscape", PropKind::Bool),
                opt("keep_screen_on", PropKind::Bool),
                opt("idle_after", PropKind::Number),
                opt("idle_enabled", PropKind::Bool),
            ],
            Children::One,
            "Logical window with its own identity and state; `confirm_close` asks before closing, and the action saves",
        )
    },
    spec(
        "FocusRegion",
        &[],
        Children::One,
        "An editing region around one content view: while a text field inside is editing, the first pointer press outside ends editing without submitting or clearing and consumes the entire press; controls inside and subsequent outside presses work normally",
    ),
    spec(
        "WindowDragArea",
        &[],
        Children::One,
        "Marks a region within a borderless or custom-titlebar window that drags the window without blocking clicks on interactive controls inside it; when a window tree contains a `WindowDragArea`, desktop backends restrict window dragging to drag areas instead of making the entire window background draggable",
    ),
    spec(
        "Column",
        &[
            opt("gap", PropKind::Length),
            opt("padding", PropKind::Length),
            opt("padding_x", PropKind::Length),
            opt("padding_y", PropKind::Length),
            opt("width", PropKind::Length),
            opt("max_width", PropKind::Length),
            opt("height", PropKind::Length),
            opt(
                "align",
                PropKind::Keyword(&["leading", "center", "trailing"]),
            ),
            opt("variant", PropKind::StyleVariant),
        ],
        Children::Any,
        "Vertical arrangement; `max_width` caps its width without fixing a minimum; a `style!` variant may set its lengths per platform",
    ),
    spec(
        "Row",
        &[
            opt("gap", PropKind::Length),
            opt("padding", PropKind::Length),
            opt("padding_x", PropKind::Length),
            opt("padding_y", PropKind::Length),
            opt("width", PropKind::Length),
            opt("max_width", PropKind::Length),
            opt("height", PropKind::Length),
            opt(
                "align",
                PropKind::Keyword(&["top", "center", "bottom", "baseline"]),
            ),
            opt("variant", PropKind::StyleVariant),
        ],
        Children::Any,
        "Horizontal arrangement; `max_width` caps its width without fixing a minimum; `align: baseline` lines the texts up on the baseline of their first line; a `style!` variant may set its lengths per platform",
    ),
    spec(
        "Accordion",
        &[
            req("count", PropKind::NumberValue),
            req("selected", PropKind::NumberValue),
            req("collapsed_width", PropKind::Length),
            opt("height", PropKind::Length),
            opt("gap", PropKind::Length),
            opt("corner", PropKind::Length),
        ],
        Children::Any,
        "Horizontal accordion: one column expands into the remaining width; without height it fills the available height; animated widths share a layout and fixed gaps",
    ),
    spec(
        "Grid",
        &[
            req("min_width", PropKind::Length),
            opt("gap", PropKind::Length),
            opt("row_gap", PropKind::Length),
            opt("padding", PropKind::Length),
            opt("padding_x", PropKind::Length),
            opt("padding_y", PropKind::Length),
            opt("cell_ratio", PropKind::Number),
            opt("cell_extra", PropKind::Length),
            opt("masonry", PropKind::Flag),
        ],
        Children::Any,
        "Equal columns, as many as fit with each at least `min_width` wide; children fill them row by row; with `cell_ratio` every row is the column width ÷ `cell_ratio` + `cell_extra` tall, its children at the top, and taller content runs into the gap below; with `masonry` each child is as tall as it is and stands under the column that ends highest so far, the leftmost of those that tie",
    ),
    spec(
        "Stack",
        &[
            opt("variant", PropKind::StyleVariant),
            opt("enabled", PropKind::Bool),
            opt("align", PropKind::Keyword(STACK_ALIGN)),
            opt("width", PropKind::Length),
            opt("height", PropKind::Length),
            opt("under_bars", PropKind::Flag),
        ],
        Children::Any,
        "Layers on top of each other, later children above earlier ones; as large as the largest unless `width` or `height` says. With `under_bars: true` it fills the window to its edges while it is shown: under the title bar and toolbar of a desktop window, under a phone's status bar and home indicator, as a scene drawn in window coordinates does",
    ),
    spec(
        "Marquee",
        &[
            req("duration", PropKind::Length),
            opt("phase", PropKind::Number),
            opt("paused", PropKind::Bool),
            opt("opacity", PropKind::NumberValue),
            opt("mode", PropKind::Keyword(&["ticker", "overflow"])),
            opt(
                "align",
                PropKind::Keyword(&["leading", "center", "trailing"]),
            ),
            opt("reset_key", PropKind::KeyValue),
        ],
        Children::Any,
        "A clipped horizontal scrolling line; the renderer owns its clock and pause state. Default `mode: ticker` scrolls continuously across the frame; `mode: overflow` stays static aligned by `align` when content fits and eases back and forth only when it overflows, resetting when `reset_key` changes",
    ),
    spec(
        "ScaleBox",
        &[
            req("width", PropKind::Length),
            req("height", PropKind::Length),
        ],
        Children::Any,
        "A fixed logical coordinate space, uniformly fitted and centered in the available size",
    ),
    spec(
        "Positioned",
        &[
            req("x", PropKind::Length),
            req("y", PropKind::Length),
            req("width", PropKind::Length),
            req("height", PropKind::Length),
            opt("bleed", PropKind::Bool),
        ],
        Children::Any,
        "A layer positioned from the top leading corner of its containing coordinate space; with `bleed`, a layer of a `ScaleBox` scene continues past each scene edge it reaches, to the edge of the box",
    ),
    ComponentSpec {
        action: ActionRule::Optional,
        ..spec(
            "Modal",
            &[
                opt("width", PropKind::Length),
                opt("height", PropKind::Length),
                opt("cover", PropKind::Keyword(&["compact"])),
                opt("from", PropKind::HeroName),
            ],
            Children::Any,
            "Centered modal content, constrained to the hosting window, above a dimmed input-blocking backdrop; without `height` it is as tall as its content, a scroll view in it as tall as what it scrolls, until the window is too short; with `cover: compact` it covers the whole window where the window is compact, as a phone's full-screen flow; with `from` it expands from and collapses back to the matching `anchor` element; an optional action runs when the user clicks outside or presses Escape",
        )
    },
    spec(
        "Flow",
        &[
            opt("gap", PropKind::Length),
            opt(
                "align",
                PropKind::Keyword(&["leading", "center", "trailing"]),
            ),
        ],
        Children::Any,
        "Items wrapping onto new rows at the available width, each row at the leading edge or at `align`; each row centres its items in its height, and a `Spacer` takes the room left at the end of its row",
    ),
    ComponentSpec {
        action: ActionRule::Required,
        ..spec(
            "Timer",
            &[
                req("interval", PropKind::Number),
                opt("enabled", PropKind::Bool),
            ],
            Children::None,
            "Invoke a command at an interval in seconds while mounted and enabled; automatically cancels on removal",
        )
    },
    spec(
        "ScreenBrightness",
        &[
            req("value", PropKind::NumberField),
            req("available", PropKind::BoolField),
        ],
        Children::None,
        "A scoped host brightness override: reads the effective brightness into value on activation, applies later changes in 0..1, and restores the prior setting on deactivation or removal; available reports whether the host provides this override, never a simulated dimming layer",
    ),
    ComponentSpec {
        action: ActionRule::Required,
        ..spec(
            "Watch",
            &[req("value", PropKind::Watched)],
            Children::None,
            "Invoke a command when mounted and whenever the value changes, such as telling the engine which rows are selected",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        ..spec(
            "Shortcut",
            &[
                req("key", PropKind::Shortcut),
                opt("enabled", PropKind::Bool),
                opt("quiet", PropKind::Flag),
                opt("hold", PropKind::BoolField),
                opt("hold_after", PropKind::Number),
            ],
            Children::None,
            "A keyboard shortcut without a control of its own: the key runs the action while the shortcut is mounted and enabled; on a television, the remote's button that stands for the key; with `quiet` the key does not wake a window at rest, nor start its count toward `window.idle` again; with `hold` a press shorter than `hold_after` seconds (0.3 unless given) runs the action when the key is let go, and a longer one sets the session field `hold` true until the key is let go, without the action",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Picker"]),
        ..spec(
            "PickerOption",
            &[
                req("value", PropKind::KeyValue),
                req("label", PropKind::DisplayText),
            ],
            Children::None,
            "An explicitly labelled picker option, including live counts",
        )
    },
    spec(
        "Rail",
        &[
            opt("axis", PropKind::Keyword(&["horizontal", "vertical"])),
            opt("anchor", PropKind::Keyword(&["start", "center", "end"])),
            opt("overhang", PropKind::Length),
        ],
        Children::Any,
        "A strip along `axis` that places each child at the fraction `at` of its length, or between the fractions `from` and `to`; the fractions may follow state; with `overhang` the scale runs that far past both ends, fraction 0 standing before the rail's start",
    ),
    spec("Spacer", &[], Children::None, "Flexible space"),
    spec(
        "WindowButtons",
        &[opt("edge", PropKind::Keyword(&["leading", "trailing"]))],
        Children::None,
        "The room the window's own buttons take at `edge` (default `leading`) of content that runs under the title bar: the traffic lights at `leading` on macOS, the caption buttons at `trailing` on Windows; nothing, and no gap, where the window has no buttons at that edge",
    ),
    spec("Divider", &[], Children::None, "Separator line"),
    spec(
        "ScrollView",
        &[
            opt("axis", PropKind::Keyword(&["vertical", "horizontal"])),
            opt("snap", PropKind::Keyword(&["start", "center"])),
            opt("position", PropKind::PositionField),
            opt("anchor", PropKind::Number),
            opt("browsing", PropKind::BoolField),
            opt("arrival", PropKind::Keyword(&["nudge"])),
            opt(
                "indicators",
                PropKind::Keyword(&["automatic", "hidden", "mouse"]),
            ),
            opt("open_at", PropKind::Number),
            opt("open_center", PropKind::NumberValue),
            opt("page", PropKind::IntField),
            opt("wheel", PropKind::Keyword(&["axis", "cross"])),
            opt("drag_scroll", PropKind::Bool),
            opt("restore_key", PropKind::KeyValue),
            opt("scroll_to", PropKind::KeyValue),
            opt("scroll_key", PropKind::KeyValue),
            opt("clip", PropKind::Bool),
        ],
        Children::Any,
        "Scrolling container; `open_at` is where it opens: the point at that fraction of the content at the same fraction of the view, 0 the start, 0.5 the middle at the middle, 1 the end; `open_center` opens with the point at that fraction of the content in the middle of the view, or as near the middle as the content reaches, so the point is always in view; it may be bound, and is read once as the view opens; `restore_key` persists and restores the scroll offset along the scroll axis across mounts and key switches within the window (an empty text key disables persistence); with `snap`, scrolling comes to rest with an item at the start or center; `position` holds the key of the item at rest, and where nothing snaps also while scrolling, and setting it scrolls to that item, which with `arrival: nudge` gives a nudge when it arrives; `scroll_to` with `scroll_key` performs on-demand scrolling without interfering with `restore_key` on initial mount or writing back during user scrolling: each time `scroll_key` changes after mount, the view scrolls the item matching `scroll_to` to `anchor` (even when `scroll_to` is unchanged) and nudges it when `arrival: nudge` is set; `anchor` is where along the view, as a fraction from 0 at its start to 1 at its end, the item of `position` or `scroll_to` stands when nothing snaps, as near as the content reaches; `browsing` is a session flag that is true while the person scrolls by hand and false once the scrolling stops, not when setting `position` scrolls; `indicators: hidden` scrolls without showing the scroll bar, for a shelf that has its own paging buttons; `indicators: mouse` shows it only while a mouse is in use, which cannot drag the shelf as a finger does, and hides it for touch; `page` binds an integer session field whose increments or decrements page forward or backward across laid-out items in the viewport; `wheel: cross` also maps vertical mouse wheel turns to horizontal scrolling while preserving native trackpad gestures; `drag_scroll: true` lets desktop left-button pointer dragging scroll content like touch with a drag threshold; `clip` explicitly controls whether overflowing content is clipped to the scroll view's bounds (when omitted, each platform keeps its default: horizontal scroll views on Apple targets leave clipping disabled so shadows can extend past the frame; `clip: true` clips strictly to bounds across all backends, and `clip: false` disables scroll clipping where supported)",
    ),
    spec(
        "SplitView",
        &[],
        Children::Only(&["Sidebar", "Detail"]),
        "Sidebar and detail columns",
    ),
    ComponentSpec {
        placement: Placement::Within(&["SplitView"]),
        ..spec(
            "Sidebar",
            &[
                req("selection", PropKind::SelectionField),
                opt("width", PropKind::Length),
                opt("id", PropKind::Id),
                opt("fallback", PropKind::SelectionValue),
                opt("collapsed", PropKind::BoolField),
                opt("persist_width", PropKind::Flag),
            ],
            Children::Only(&[
                "Search",
                "Section",
                "SidebarItem",
                "Pages",
                "SidebarHeader",
                "SidebarFooter",
            ]),
            "Sidebar list selecting a destination; `collapsed` binds a session flag that hides or collapses the sidebar in the platform's native way and follows user toggles; `persist_width: true` remembers the user-dragged sidebar width across restarts when `width:` is not fixed",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Sidebar"]),
        ..spec(
            "SidebarHeader",
            &[opt("role", PropKind::Keyword(&["content", "title"]))],
            Children::Any,
            "Content pinned to the top of the sidebar, above its list, such as the application's name and icon; `role: title` says it only names the window with the application's icon and name, so platforms whose title bar already shows the application's name (Windows, Linux) leave it out",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Sidebar"]),
        ..spec(
            "SidebarFooter",
            &[],
            Children::Any,
            "Content pinned to the bottom of the sidebar, below its list, top to bottom",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["SplitView"]),
        ..spec(
            "Detail",
            &[opt("titled", PropKind::Bool)],
            Children::Any,
            "Detail column; `titled: false` keeps the selected destination's name out of its title bar, for pages that show their own title",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Detail"]),
        ..spec(
            "DetailFooter",
            &[],
            Children::Any,
            "Content pinned to the bottom of the detail column, staying visible across navigation pushes within it",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Sidebar", "Section"]),
        ..spec(
            "SidebarItem",
            &[
                req("value", PropKind::SelectionValue),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("badge", PropKind::NumberValue),
                opt("variant", PropKind::StyleVariant),
            ],
            Children::None,
            "Selectable sidebar destination",
        )
    },
    spec(
        "Section",
        &[
            opt("title", PropKind::DisplayText),
            opt("footer", PropKind::DisplayText),
            opt("style", PropKind::Keyword(&["grouped", "plain"])),
            opt("padding_x", PropKind::Length),
            opt("padding_y", PropKind::Length),
        ],
        Children::Any,
        "Titled group inside a form, list or sidebar; `style: plain` sets its rows on the page itself, without the group's background, margins or separators, as a heading that scrolls with the form, and the form's row insets do not reach them; `padding_x` and `padding_y` are its rows' insets",
    ),
    spec(
        "Slot",
        &[req("id", PropKind::SlotName)],
        Children::None,
        "Where the application's modules contribute components, in the order Bern.toml lists the modules",
    ),
    ComponentSpec {
        placement: Placement::Within(&["Sidebar", "Section", "Tabs"]),
        ..spec(
            "Pages",
            &[req("slot", PropKind::SlotName), opt("all", PropKind::Flag)],
            Children::None,
            "One sidebar item, or in `Tabs` one tab showing the page, for every page the modules contribute to a page slot",
        )
    },
    spec(
        "PageContent",
        &[
            req("slot", PropKind::SlotName),
            req("selected", PropKind::SelectionField),
        ],
        Children::None,
        "The contributed page of a page slot that `selected` names; nothing for the application's own pages",
    ),
    spec(
        "Form",
        &[
            opt("title", PropKind::DisplayText),
            opt("variant", PropKind::StyleVariant),
            opt("gap", PropKind::Length),
            opt("row_height", PropKind::Length),
            opt("padding_x", PropKind::Length),
            opt("padding_y", PropKind::Length),
        ],
        Children::Any,
        "Grouped form of labelled controls, optionally titling its page; `gap` is the room between its sections, `row_height` the least height of a row, and `padding_x` / `padding_y` the rows' insets in every section; a form opening with a plain section starts at the top of its page, also when a slot, a component or a condition gives that section",
    ),
    spec(
        "Navigation",
        &[
            req("path", PropKind::PathField),
            opt("id", PropKind::Id),
            opt("reset", PropKind::KeyValue),
        ],
        Children::Any,
        "Push navigation bound to a typed route path; optional `reset` identifies its root: mounting or changing that key clears the path, while ordinary updates preserve it",
    ),
    ComponentSpec {
        template: true,
        placement: Placement::Within(&["Navigation"]),
        ..spec(
            "Destination",
            &[],
            Children::Any,
            "Content shown for a pushed route",
        )
    },
    ComponentSpec {
        interactive: true,
        ..spec(
            "NavLink",
            &[req("id", PropKind::Id), req("route", PropKind::Route)],
            Children::Any,
            "Row that pushes a route",
        )
    },
    spec(
        "ControlGroup",
        &[
            opt("label", PropKind::DisplayText),
            opt("height", PropKind::Length),
        ],
        Children::Any,
        "Related native controls sharing one capsule surface and equal-height hit targets",
    ),
    spec(
        "Tabs",
        &[
            req("selection", PropKind::SelectionField),
            opt("id", PropKind::Id),
            opt("fallback", PropKind::SelectionValue),
            opt("bar", PropKind::Keyword(&["standard", "floating"])),
        ],
        Children::Only(&["Tab", "Pages", "TabAccessory"]),
        "Sibling pages switched by tabs; `bar: floating` floats the tab bar on phones as a capsule clear of the screen's edges",
    ),
    ComponentSpec {
        placement: Placement::Within(&["Tabs"]),
        ..spec(
            "TabAccessory",
            &[opt("shown", PropKind::Bool)],
            Children::Any,
            "A bar kept with the tabs over every page, such as what is playing",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Tabs"]),
        ..spec(
            "Tab",
            &[
                req("value", PropKind::SelectionValue),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("display", PropKind::Keyword(&["title_and_icon", "icon"])),
            ],
            Children::Any,
            "One tab page; `display: icon` shows only its icon in the tab bar, the label staying its accessible name",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "SplitButton",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("value", PropKind::BoolField),
                opt("checked", PropKind::Bool),
                opt("icon", PropKind::Icon),
                opt("shape", PropKind::Keyword(&["capsule"])),
                opt("height", PropKind::Length),
                opt("more_label", PropKind::DisplayText),
                opt("shortcut", PropKind::Shortcut),
            ],
            Children::Any,
            "A toggle with a second part beside it that shows its children in a popover, such as the settings of what it turns on; like a `Switch`, it toggles a session field (`value`) or shows engine state (`checked`) whose change runs the action",
        )
    },
    ComponentSpec {
        interactive: true,
        action: ActionRule::Optional,
        ..spec(
            "PopoverButton",
            &[
                opt(
                    "panel_appearance",
                    PropKind::Keyword(&["inherit", "window", "surface"]),
                ),
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("font_size", PropKind::Number),
                opt("shape", PropKind::Keyword(&["capsule"])),
                opt("height", PropKind::Length),
                opt("prominence", PropKind::Keyword(&["standard", "plain"])),
                opt("presented", PropKind::BoolField),
                opt("open", PropKind::Bool),
                opt("shortcut", PropKind::Shortcut),
                opt("placement", PropKind::Keyword(PLACEMENTS)),
            ],
            Children::Any,
            "A button that shows its children in a popover; `presented` binds a session field, or `open` follows engine state and commits opening and dismissal through its action; `prominence: plain` draws no background, `font_size` sizes the icon, and `height` / `shape: capsule` size and shape the trigger button as on `Menu` and `IconButton`; `placement: above` opens the popover above the button, `below` under it",
        )
    },
    spec(
        "Inspector",
        &[
            req("presented", PropKind::BoolField),
            opt("width", PropKind::Number),
        ],
        Children::Any,
        "A side panel at the trailing edge of the container it stands in, shown while `presented` is true; the container's other content makes room",
    ),
    spec(
        "Toast",
        &[
            req("content", PropKind::DisplayText),
            opt("icon", PropKind::Icon),
            opt("key", PropKind::KeyValue),
            opt("duration", PropKind::Number),
        ],
        Children::None,
        "A short notice that shows when it appears or its `key` (else its content) changes, and hides itself after `duration` seconds (3 unless given)",
    ),
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Pinch",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("value", PropKind::NumberField),
                req("min", PropKind::Number),
                req("max", PropKind::Number),
                FEATURE,
            ],
            Children::One,
            "Pinching its content scales `value` within `min` and `max`; the action runs when the fingers lift",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Swipe",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("value", PropKind::NumberField),
                req("min", PropKind::Number),
                req("max", PropKind::Number),
                opt("axis", PropKind::Keyword(&["vertical", "horizontal"])),
                opt("distance", PropKind::Number),
                opt("track", PropKind::Flag),
                opt("continuous", PropKind::Flag),
                opt("active", PropKind::BoolField),
                FEATURE,
            ],
            Children::One,
            "Dragging across its content moves `value` within `min` and `max`: up or right raises it, and `distance` points (300 unless given) cross the whole range; with `track: true`, pressing or dragging maps the pointer position directly across the element's bounds (cannot be combined with `distance`); the action runs when the finger lifts, or on value changes with `continuous: true`; optional `OnCommit` runs on release, and `active` tracks a recognized drag",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "Drop",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("value", PropKind::FileField),
                opt("files", PropKind::FileKinds),
                opt("over", PropKind::BoolField),
                opt("opens", PropKind::Flag),
                FEATURE,
            ],
            Children::One,
            "Its content accepts a file of `files` dragged onto it: `over` is true while one is held above it, and on dropping the file goes into `value` and the action runs. With `opens: true` it also takes the files the system opens with the application, which then registers for those kinds",
        )
    },
    spec(
        "Toolbar",
        &[],
        Children::Only(&[
            "Button",
            "IconButton",
            "Picker",
            "Menu",
            "Search",
            "Switch",
            "SplitButton",
            "PopoverButton",
            "ControlGroup",
            "Divider",
            "Spacer",
            "Text",
        ]),
        "Window or page level actions, and at most one search field; items between `Divider`s form one group. Items before a `Spacer` stand at the leading end, where a page's way back is, and the rest at the trailing end",
    ),
    spec(
        "Adaptive",
        &[opt("id", PropKind::Id)],
        Children::Only(&["Layout"]),
        "Chooses one `Layout` per size by the available width, the `tv` layout on a television, or the `watch` layout on a watch; state is kept across sizes",
    ),
    ComponentSpec {
        placement: Placement::Within(&["Adaptive"]),
        ..spec(
            "Layout",
            &[req("size", PropKind::Keyword(LAYOUT_SIZES))],
            Children::Any,
            "Content of one layout size",
        )
    },
    ComponentSpec {
        interactive: true,
        ..spec(
            "Menu",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("hide_disabled", PropKind::Flag),
                opt("icon", PropKind::Icon),
                opt("style", PropKind::Keyword(&["button", "icon"])),
                opt("shape", PropKind::Keyword(&["capsule"])),
                opt("height", PropKind::Length),
                opt("placement", PropKind::Keyword(PLACEMENTS)),
                opt("bold", PropKind::Flag),
            ],
            Children::Only(&["MenuItem", "Divider"]),
            "Button opening a menu of commands; `style: icon` shows only the icon, as an `IconButton`, with `label` as its accessible name, and with `height` is a round button of that diameter (without an icon, the label itself, with no arrow); `placement: above` opens the menu above the button, `below` under it; `bold: true` sets its label in bold",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Menu", "TableMenu", "ContextMenu"]),
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "MenuItem",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("role", PropKind::Keyword(&["normal", "destructive"])),
                opt("enabled", PropKind::Bool),
                opt("checked", PropKind::Bool),
                FEATURE,
                opt("shortcut", PropKind::Shortcut),
                opt("pick", PropKind::FileField),
                opt("save", PropKind::SaveFileField),
                opt("suggested_name", PropKind::DisplayText),
                opt("files", PropKind::FileKinds),
                opt("paste", PropKind::TextField),
            ],
            Children::None,
            "Menu command bound to a registered command; checks the item with the platform's mark while `checked` holds; `pick` asks for file(s), `save` asks for a save destination, and `paste` reads the clipboard as `Button` does",
        )
    },
    ComponentSpec {
        interactive: true,
        ..spec(
            "LanguagePicker",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
            ],
            Children::None,
            "Switches the interface language among the supported languages at run time; `label_hidden: true` keeps the label as its accessible name only, as on a `Picker`",
        )
    },
    ComponentSpec {
        template: true,
        ..spec(
            "List",
            &[
                opt("items", PropKind::Items),
                opt("key", PropKind::KeyField),
            ],
            Children::Any,
            "List of rows, static or keyed by data",
        )
    },
    ComponentSpec {
        template: true,
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Table",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("items", PropKind::Items),
                req("key", PropKind::KeyField),
                opt("selection", PropKind::KeysField),
            ],
            Children::Only(&["TableColumn", "TableMenu"]),
            "Rows of data in columns, one row per item, keyed by `key`; `selection` holds the keys of the chosen rows (click, shift and the platform's toggle modifier choose several); the action is the primary action of the chosen rows: a double click or Enter, a tap on touch screens",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Table"]),
        action: ActionRule::Optional,
        ..spec(
            "TableColumn",
            &[
                req("title", PropKind::DisplayText),
                opt("width", PropKind::Number),
                opt("sorted", PropKind::Bool),
                opt("descending", PropKind::Bool),
            ],
            Children::One,
            "A column of a `Table`: `title` heads it and its child is the cell of each row, written with the table's row variable; the action runs when the user clicks the heading to sort by it, and `sorted` and `descending` show the order the rows are in",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        placement: Placement::Within(POINTER_OWNERS),
        ..spec(
            "DoubleTap",
            &[],
            Children::None,
            "A double-click or double-tap action of the element it stands in; on a `Button` it is exclusive with the button's own action. It is not visual content",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        placement: Placement::Within(POINTER_OWNERS),
        ..spec(
            "WheelUp",
            &[],
            Children::None,
            "An action run once for each notch the wheel or trackpad scrolls up over the element it stands in, the way that would move a scroll view toward its top; the element then takes that scrolling. It is not visual content",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        placement: Placement::Within(POINTER_OWNERS),
        ..spec(
            "WheelDown",
            &[],
            Children::None,
            "An action run once for each notch the wheel or trackpad scrolls down over the element it stands in; the element then takes that scrolling. It is not visual content",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        placement: Placement::Within(POINTER_OWNERS),
        ..spec(
            "Hover",
            &[
                opt("delay", PropKind::Number),
                opt("hovered", PropKind::BoolField),
            ],
            Children::None,
            "Tracks pointer hover over the element it stands in: writes `hovered` while the pointer is inside and/or runs the action after `delay` seconds. It is not visual content",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        placement: Placement::Within(&["Swipe"]),
        ..spec(
            "OnCommit",
            &[],
            Children::None,
            "An action run once after its Swipe completes, never when the gesture is cancelled",
        )
    },
    ComponentSpec {
        placement: Placement::Within(POINTER_OWNERS),
        ..spec(
            "ContextMenu",
            &[],
            Children::Only(&["MenuItem", "Divider"]),
            "The menu the element it stands in opens with a secondary click or a long press, such as what can be done with a song in a list; it is not part of the element's content",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Table"]),
        ..spec(
            "TableMenu",
            &[],
            Children::Only(&["MenuItem", "Divider"]),
            "The menu a row of a `Table` opens with a secondary click or a long press; a row outside the selection becomes the selection first, so the items act on `selection`",
        )
    },
    ComponentSpec {
        template: true,
        ..spec(
            "PreviewList",
            &[
                req("items", PropKind::Items),
                req("key", PropKind::KeyField),
                req("item_height", PropKind::Number),
                opt("gap", PropKind::Number),
                opt("more_height", PropKind::Number),
            ],
            Children::Any,
            "A bounded vertical preview: creates only complete rows fitting its height, reserving a +N badge for omitted items; does not scroll",
        )
    },
    ComponentSpec {
        template: true,
        ..spec(
            "ForEach",
            &[
                req("items", PropKind::Items),
                req("key", PropKind::KeyField),
            ],
            Children::Any,
            "Keyed repetition inside any container",
        )
    },
    spec(
        "Text",
        &[
            req("content", PropKind::DisplayText),
            opt("style", PropKind::Keyword(TEXT_STYLES)),
            opt("emphasis", PropKind::Keyword(EMPHASIS)),
            opt("color", PropKind::ColorRole),
            opt("mark", PropKind::ColorRole),
            opt("lines", PropKind::Number),
            opt("font_size", PropKind::Length),
            opt("line_height", PropKind::Length),
            opt("markdown", PropKind::Flag),
            opt("bold", PropKind::Bool),
            opt("lit", PropKind::Length),
            opt("lit_path", PropKind::DisplayText),
            opt("ruby", PropKind::TextValue),
            opt("lit_clock", PropKind::Length),
            opt("lit_since", PropKind::Length),
            opt("selectable", PropKind::Flag),
            opt("streaming", PropKind::Bool),
            opt("effect", PropKind::TextValue),
            opt("font_family", PropKind::TextValue),
            opt(
                "align",
                PropKind::Keyword(&["leading", "center", "trailing"]),
            ),
        ],
        Children::None,
        "Text with a semantic style; `align` sets horizontal line alignment (`leading`, `center`, or `trailing`); `font_family` overrides the font family (`\"\"` inherits the window default or platform default); `selectable: true` lets the user select and copy the text; `streaming` fades newly appended characters in with an opacity transition while true (skipped under reduced motion and when false on initial mount); `effect` adds a visual text treatment (`\"\"`/`\"none\"`, `\"shadow\"` soft drop shadow, or `\"outline\"` 8-direction 1px contrasting stroke); `ruby` is a JSON array of [start, end, reading] ranges above the unchanged content, using half-open Unicode scalar positions; empty or [] has no annotations; `lit` keeps that much of it in its color and fades the rest, or none of it when below zero, and `lit_path` with `lit_clock` and `lit_since` has the front end move that place by itself; for words sung one by one; `color` draws it in the accent or a status color (`status.success`, `status.warning`, `status.error`); `bold` sets it bold while it holds, changing with `animate`; `mark` draws a band of the color under each line; `lines` shows at most that many lines, ending the last with an ellipsis; `line_height` sets the height of each line, the extra split above and below it as in CSS; with `markdown` the content's inline Markdown — `**strong**`, `*emphasis*`, `` `code` ``, `~~struck~~` and `[links](address)`, a backslash taking the next mark literally — shows as the platform styles it",
    ),
    spec(
        "Canvas",
        &[
            opt("width", PropKind::Length),
            opt("height", PropKind::Length),
            opt("label", PropKind::DisplayText),
            opt("bleed", PropKind::Flag),
        ],
        Children::Only(&["Shape", "Series", "Pattern"]),
        "A drawing of shapes, data series and patterns in order; `label` describes what it shows, without one it is decorative; with `bleed`, a backdrop continues past each edge of the safe area it reaches, to the edge of the screen, keeping its place in the layout",
    ),
    ComponentSpec {
        placement: Placement::Within(&["Canvas"]),
        ..spec(
            "Shape",
            &[
                req(
                    "kind",
                    PropKind::Keyword(&["rect", "rounded", "capsule", "ellipse"]),
                ),
                opt("x", PropKind::Number),
                opt("y", PropKind::Number),
                opt("width", PropKind::Number),
                opt("height", PropKind::Number),
                opt("corner", PropKind::Number),
                opt("fill", PropKind::ColorRole),
                opt("fill_from", PropKind::ImageResource),
                opt("fade", PropKind::Keyword(&["up", "down", "left", "right"])),
                opt("stroke", PropKind::ColorRole),
                opt("stroke_width", PropKind::Number),
                opt("dash", PropKind::Number),
                opt("dash_gap", PropKind::Number),
                opt("opacity", PropKind::Number),
            ],
            Children::None,
            "A shape in canvas units; without a size it fills the canvas. `fill_from` fills it with the average color of a picture; `fade` lets the fill fade out toward an edge; `dash` dashes the stroke, dashes that long with gaps of `dash_gap`, by default as long",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Canvas"]),
        ..spec(
            "Series",
            &[
                req("values", PropKind::NumberList),
                opt("kind", PropKind::Keyword(&["area", "line"])),
                opt("max", PropKind::NumberValue),
                opt("fill", PropKind::ColorRole),
                opt("stroke", PropKind::ColorRole),
                opt("stroke_width", PropKind::Number),
                opt("opacity", PropKind::Number),
            ],
            Children::None,
            "Numbers drawn across the canvas width as an area or a line, scaled to `max` (their largest without it)",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Canvas"]),
        ..spec(
            "Pattern",
            &[
                req("name", PropKind::PatternName),
                opt("opacity", PropKind::Number),
            ],
            Children::None,
            "A pattern from `style!` tiled over the canvas",
        )
    },
    spec(
        "Label",
        &[
            req("title", PropKind::DisplayText),
            req("icon", PropKind::Icon),
            opt("style", PropKind::Keyword(TEXT_STYLES)),
            opt("font_size", PropKind::Number),
            opt("color", PropKind::ColorRole),
            opt("display", PropKind::Keyword(&["title_and_icon", "icon"])),
        ],
        Children::None,
        "Icon and title; `color` draws both in that theme role; `display: icon` hides the title visually while preserving its accessible name",
    ),
    spec(
        "Svg",
        &[
            req("source", PropKind::SvgResource),
            opt("static_source", PropKind::SvgResource),
            req("width", PropKind::Length),
            req("height", PropKind::Length),
            opt("label", PropKind::DisplayText),
            opt("fit", PropKind::Keyword(VIDEO_FIT)),
            opt("playing", PropKind::Bool),
            opt("speed", PropKind::NumberValue),
            opt("restart", PropKind::NumberValue),
            opt("interactive", PropKind::Flag),
            opt("data", PropKind::DisplayText),
            opt("external_links", PropKind::Flag),
        ],
        Children::None,
        "Bundled SVG document with CSS, SMIL and script animation; explicit viewport, playing/speed controls and restart revision; document-local interaction is enabled by default; a document that neither moves nor runs is drawn as a picture when the app is built, with no document engine",
    ),
    ComponentSpec {
        action: ActionRule::Optional,
        ..spec(
            "WebPage",
            &[
                req("url", PropKind::DisplayText),
                opt("cookies_file", PropKind::DisplayText),
                opt("cookie_domain", PropKind::DisplayText),
                opt("user_agent", PropKind::DisplayText),
                opt(
                    "content_mode",
                    PropKind::Keyword(&["auto", "mobile", "desktop"]),
                ),
                opt("close_on", PropKind::DisplayText),
                opt("init_script", PropKind::DisplayText),
                opt("label", PropKind::DisplayText),
            ],
            Children::None,
            "A web page filling its place, its session gone with it; `content_mode` prefers auto (the default), mobile or desktop browsing independently of `user_agent`; `cookies_file` names a file of `name=value; name=value` to sign in with on `cookie_domain`, kept out of the state; a press on what the CSS selector `close_on` finds runs the action; `init_script` runs JavaScript in the main frame at document creation on native web views",
        )
    },
    spec(
        "Image",
        &[
            req("source", PropKind::ImageResource),
            opt("label", PropKind::DisplayText),
            opt("width", PropKind::Length),
            opt("height", PropKind::Length),
            opt("fit", PropKind::Keyword(VIDEO_FIT)),
            opt("corner", PropKind::Length),
            opt("rendering", PropKind::Keyword(&["original", "template"])),
            opt("aspect", PropKind::Number),
            opt("saturation", PropKind::NumberValue),
        ],
        Children::Any,
        "Picture from a declared resource, sized by `width` and/or `height`, its corners rounded by `corner`; an optional single child serves as placeholder while loading; `rendering: template` uses its alpha as a mask for the inherited text color, otherwise it keeps its colors; `saturation` scales color saturation from 0 (grayscale) to 1 (full color); `label` describes it, without one it is decorative",
    ),
    spec(
        "Progress",
        &[
            opt("value", PropKind::NumberValue),
            opt("total", PropKind::Number),
            opt("label", PropKind::DisplayText),
            opt("style", PropKind::Keyword(&["bar", "ring"])),
            opt("width", PropKind::Length),
            opt("stroke_width", PropKind::Number),
        ],
        Children::None,
        "Progress of `value` out of `total` (1 unless given) as a bar; without `value`, an indeterminate spinner; `style: ring` draws it as an arc in the accent color from the top, clockwise, with round ends, `width` across and `stroke_width` thick, laid over what it rings",
    ),
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "Button",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("shape", PropKind::Keyword(&["capsule", "chip"])),
                opt("height", PropKind::Length),
                opt("width", PropKind::Keyword(&["fill"])),
                opt(
                    "role",
                    PropKind::Keyword(&["normal", "destructive", "cancel"]),
                ),
                opt(
                    "prominence",
                    PropKind::Keyword(&["standard", "prominent", "plain"]),
                ),
                opt("enabled", PropKind::Bool),
                opt("cursor", PropKind::Keyword(&["default", "pointer"])),
                opt("variant", PropKind::StyleVariant),
                FEATURE,
                opt("shortcut", PropKind::Shortcut),
                opt("pick", PropKind::FileField),
                opt("save", PropKind::SaveFileField),
                opt("suggested_name", PropKind::DisplayText),
                opt("files", PropKind::FileKinds),
                opt("paste", PropKind::TextField),
                opt("default_focus", PropKind::Flag),
                opt("clears", PropKind::TextField),
                opt("window_drag", PropKind::Bool),
                opt("repeat", PropKind::Bool),
                opt("repeat_delay", PropKind::Number),
                opt("repeat_interval", PropKind::Number),
            ],
            Children::Any,
            "Button bound to a registered command; with one child, the child is what it shows and `label` its accessible name; `width: fill` stretches the system button across its container; with `pick`, it first asks for file(s) of `files` (multiple when bound to `Vec<MediaSource>`) and runs the action once chosen; with `save`, it asks for a save destination (optionally prefilled with `suggested_name:`) and runs the action once chosen; with `paste: draft.text`, it first puts the text on the clipboard into that draft and runs the action when there was some; `default_focus: true` starts the focus on it when it appears (a television's remote, or a keyboard); `clears: draft.text` empties that draft after the action and gives the keyboard back to the window, as a composer's send button does; with `window_drag: true`, dragging past the drag threshold while the window is not fullscreen moves the window and cancels single/double clicks while short clicks keep normal activation; with `repeat: true`, holding the button pressed fires its action repeatedly after `repeat_delay` seconds (0.35 unless given) every `repeat_interval` seconds (0.1 unless given) without firing an extra click on release, while short taps and keyboard activation fire once as usual",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "IconButton",
            &[
                req("id", PropKind::Id),
                req("icon", PropKind::Icon),
                opt("font_size", PropKind::Number),
                opt("icon_progress", PropKind::NumberValue),
                opt("badge_icon", PropKind::Icon),
                opt("badge_visible", PropKind::Bool),
                opt("height", PropKind::Length),
                opt("color", PropKind::ColorRole),
                req("label", PropKind::DisplayText),
                opt(
                    "prominence",
                    PropKind::Keyword(&["standard", "prominent", "plain"]),
                ),
                opt("enabled", PropKind::Bool),
                opt("variant", PropKind::StyleVariant),
                FEATURE,
                opt("shortcut", PropKind::Shortcut),
                opt("pick", PropKind::FileField),
                opt("save", PropKind::SaveFileField),
                opt("suggested_name", PropKind::DisplayText),
                opt("files", PropKind::FileKinds),
                opt("paste", PropKind::TextField),
                opt("default_focus", PropKind::Flag),
                opt("repeat", PropKind::Bool),
                opt("repeat_delay", PropKind::Number),
                opt("repeat_interval", PropKind::Number),
            ],
            Children::None,
            "Icon-only button with an accessible name; `color` draws its icon in that theme role; `icon_progress` colors the actual icon in the theme accent from top to bottom (0–1, non-finite values treated as zero); `badge_icon` overlays a small icon at its bottom-right, shown unless `badge_visible` is false; these decorations never change layout or hit testing; `prominence: plain` draws no background, as the icons at the foot of a sidebar; `height` makes it a round system button of that diameter; `pick` asks for file(s), `save` asks for a save destination, and `paste` reads the clipboard as `Button` does; `default_focus: true` starts the focus on it as `Button` does; `repeat`, `repeat_delay`, and `repeat_interval` repeat the action while held as `Button` does",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "TextInput",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::TextField),
                opt("current", PropKind::TextValue),
                opt("prompt", PropKind::DisplayText),
                opt("kind", PropKind::Keyword(&["plain", "secure", "multiline"])),
                opt("submit", PropKind::Keyword(&["clear"])),
                opt("clear_key", PropKind::NumberValue),
                opt("auto_focus", PropKind::Flag),
                FEATURE,
            ],
            Children::None,
            "Text editing bound to a session draft (`value`) or showing engine state (`current`); with `value` the action runs on submit, and with `submit: clear` the draft then empties and the field gives up the keyboard, as a message composer does; with `current` each edit runs the action, in which the same expression is the text typed, and the engine's text does not replace the user's while the field is being edited; `auto_focus: true` focuses the field once when it mounts, even when another control already holds focus",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Search",
            &[
                req("id", PropKind::Id),
                req("value", PropKind::TextField),
                opt("prompt", PropKind::DisplayText),
                FEATURE,
                opt("shortcut", PropKind::Shortcut),
                opt("style", PropKind::Keyword(&["automatic", "palette"])),
                opt("display", PropKind::Keyword(&["automatic", "icon"])),
                opt("panel_prompt", PropKind::DisplayText),
                opt("width", PropKind::Number),
                opt("height", PropKind::Number),
                opt("font_size", PropKind::Number),
                opt("suggest", PropKind::Flag),
                opt("auto_focus", PropKind::Flag),
            ],
            Children::Any,
            "Search text bound to a session draft; the action runs on submit; children are the results shown below the field while it is in use; with `suggest: true` they show before anything is typed too (on a television, whose search page types with the remote, always); a palette's `width` and `height` size its panel, a field in the page's its field, and `font_size` its text; `auto_focus: true` focuses the search field once when it mounts, even when another control already holds focus",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "SearchItem",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("detail", PropKind::DisplayText),
                opt("hint", PropKind::DisplayText),
                opt("navigation", PropKind::Bool),
                opt("pick", PropKind::FileField),
                opt("files", PropKind::FileKinds),
                FEATURE,
            ],
            Children::Any,
            "A palette result; activates and dismisses the search; optional content replaces the row; navigation false excludes it from arrow navigation",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Switch",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("value", PropKind::BoolField),
                opt("checked", PropKind::Bool),
                opt("label_hidden", PropKind::Flag),
                opt("shape", PropKind::Keyword(&["capsule", "chip"])),
                opt("height", PropKind::Length),
                opt(
                    "style",
                    PropKind::Keyword(&["switch", "checkbox", "button"]),
                ),
                opt("icon", PropKind::Icon),
                opt("shortcut", PropKind::Shortcut),
                opt("login_item", PropKind::Flag),
                opt("variant", PropKind::StyleVariant),
            ],
            Children::None,
            "Boolean state; `style: button` is a button that stays pressed while on; `login_item: true` is whether the system opens the application at login, left out where there is no such thing; a `style!` variant's `foreground` colors the knob while it is on",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "ShortcutInput",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                req("current", PropKind::Shortcut),
                opt("prompt", PropKind::DisplayText),
                opt("empty", PropKind::DisplayText),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "A keyboard shortcut chosen by pressing it: a button showing `current` as the platform writes shortcuts (`empty` while there is none); pressed, it shows `prompt` and takes the next key with its modifiers, Escape leaving it as it was and Delete alone clearing it; the action receives the new shortcut in place of `current`",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Slider",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::NumberField),
                opt("current", PropKind::NumberValue),
                opt("continuous", PropKind::Flag),
                opt("hover", PropKind::OptionalNumberField),
                req("min", PropKind::Number),
                req("max", PropKind::Number),
                opt("step", PropKind::Number),
                opt("min_icon", PropKind::Icon),
                opt("max_icon", PropKind::Icon),
                opt("axis", PropKind::Keyword(&["horizontal", "vertical"])),
                FEATURE,
            ],
            Children::None,
            "Range value previewed in the session; the action runs on commit. `hover` holds where the pointer is along the track, from 0 at `min` to 1 at `max`, while it is over the slider, and `None` otherwise. `axis: vertical` stands it upright, `min` at the bottom, filling the height it is given",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "ColorPicker",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::NumberField),
                opt("current", PropKind::NumberValue),
                opt("width", PropKind::Number),
                opt("height", PropKind::Number),
                opt("corner", PropKind::Number),
                FEATURE,
            ],
            Children::None,
            "24-bit sRGB color (`0xRRGGBB`) previewed in the session or driven by engine state; the action runs when chosen; optional `width`, `height` and `corner` customize the swatch size and corner radius",
        )
    },
    ComponentSpec {
        interactive: true,
        ..spec(
            "Video",
            &[
                req("id", PropKind::Id),
                opt("source", PropKind::MediaSource),
                opt("player", PropKind::Player),
                opt("label", PropKind::DisplayText),
                opt("controls", PropKind::Keyword(&["standard", "none"])),
                opt("fit", PropKind::Keyword(VIDEO_FIT)),
                opt("sizing", PropKind::Keyword(&["standard", "fill"])),
                opt("corner", PropKind::Length),
            ],
            Children::None,
            "Video of a player created from `source` or attached with `player`; `sizing: fill` fills a bounded container independently of the picture's `fit`; `corner` rounds the picture",
        )
    },
    ComponentSpec {
        template: true,
        interactive: true,
        ..spec(
            "Query",
            &[
                req("id", PropKind::Id),
                req("query", PropKind::Query),
                opt("presented", PropKind::Bool),
                opt("loading", PropKind::DisplayText),
                opt(
                    "loading_style",
                    PropKind::Keyword(&["automatic", "skeleton", "spinner"]),
                ),
                opt("empty", PropKind::DisplayText),
                opt("failed", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
            ],
            Children::Any,
            "Result of an asynchronous query: loading, ready, refreshing, failed and empty states; the template shows the data; by default shows a compile-time projected skeleton on initial load unless `loading:` text or `loading_style: spinner` is given; `presented: false` keeps the subscription but builds no views",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Query"]),
        ..spec(
            "QueryStatusHeader",
            &[],
            Children::One,
            "Optional first child of a Query: its content precedes the native loading or failure/retry state when there is no previous answer; it sees the surrounding scope, not the result variable",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Picker",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("value", PropKind::PickerField),
                opt("selected", PropKind::KeyValue),
                opt("items", PropKind::Items),
                opt("key", PropKind::KeyField),
                opt("item_label", PropKind::KeyField),
                opt("prompt", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("shape", PropKind::Keyword(&["capsule"])),
                opt("height", PropKind::Length),
                opt(
                    "style",
                    PropKind::Keyword(&[
                        "automatic",
                        "menu",
                        "segmented",
                        "radio",
                        "inline",
                        "chips",
                        "combobox",
                    ]),
                ),
            ],
            Children::Only(&["PickerOption"]),
            "Single choice among the labelled variants of an enum (with optional `PickerOption` labels) or a dynamic list of records (`items:`, `key:`, `item_label:`); `style: chips` shows a chip per option, which in a `Flow` are items of the flow; `style: combobox` presents a searchable dropdown with optional `prompt:` placeholder",
        )
    },
    ComponentSpec {
        interactive: true,
        ..spec(
            "NativeView",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("swiftui", PropKind::NativeFile),
                opt("winui3", PropKind::NativeFile),
                opt("compose", PropKind::NativeFile),
                opt("gtk", PropKind::NativeFile),
                opt("qt", PropKind::NativeFile),
                opt("gpui", PropKind::NativeFile),
                opt("web", PropKind::NativeFile),
            ],
            Children::Only(&[
                "NativeValue",
                "NativeText",
                "NativeDraft",
                "NativeAction",
                "NativeNumber",
                "NativeBool",
                "NativeInput",
                "Fallback",
                "DoubleTap",
                "ContextMenu",
                "WheelUp",
                "WheelDown",
                "Hover",
            ]),
            "Platform-native UI view implemented in co-located native source files beside the declaring `.rs` file; its functional entries are declared here so Bern's CLI and feature contracts stay intact",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeValue",
            &[
                req("name", PropKind::NativeName),
                req("value", PropKind::NativeScalar),
            ],
            Children::None,
            "Read-only typed value passed into its `NativeView`'s generated props",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeText",
            &[
                req("name", PropKind::NativeName),
                req("content", PropKind::DisplayText),
            ],
            Children::None,
            "Localized display text passed into its `NativeView`'s generated props",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeDraft",
            &[
                req("name", PropKind::NativeName),
                req("value", PropKind::NativeDraftField),
            ],
            Children::None,
            "Writable session draft field read by and writable from its `NativeView`",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeAction",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Command entry declared on a `NativeView`, exposed to native code and Bern's CLI (`ui activate`)",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeNumber",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("current", PropKind::NumberValue),
                req("min", PropKind::Number),
                req("max", PropKind::Number),
                opt("step", PropKind::Number),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Numeric value entry declared on a `NativeView`, exposed to native code and Bern's CLI (`ui set-number`); the action receives the new value in place of `current`",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeBool",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("checked", PropKind::Bool),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Boolean toggle entry declared on a `NativeView`, exposed to native code and Bern's CLI (`ui set-bool`); the action receives the new bool in place of `checked`",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "NativeInput",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("current", PropKind::TextValue),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Text entry declared on a `NativeView`, exposed to native code and Bern's CLI (`ui edit` / `ui submit`); the action receives the new text in place of `current`",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["NativeView"]),
        ..spec(
            "Fallback",
            &[],
            Children::Any,
            "Standard Bern subtree rendered when a target has no co-located native implementation file for its `NativeView`",
        )
    },
    spec(
        "Skeleton",
        &[
            opt("width", PropKind::Length),
            opt("height", PropKind::Length),
            opt("fraction", PropKind::Number),
            opt("max_width", PropKind::Length),
            opt("aspect", PropKind::Number),
            opt("corner", PropKind::Length),
            opt("shape", PropKind::Keyword(&["rect", "capsule", "circle"])),
            opt(
                "tone",
                PropKind::Keyword(&["primary", "secondary", "media"]),
            ),
            opt("opacity", PropKind::Number),
            opt("pulse", PropKind::Flag),
        ],
        Children::None,
        "Non-interactive placeholder shape drawn in `text.primary` at low opacity (`primary` 0.09, `media` 0.07, `secondary` 0.06, or explicit `opacity`) with a gentle pulse that stops under reduced motion; `fraction` sizes its width relative to the available room (capped by `max_width`) so it never overflows narrow screens",
    ),
    spec(
        "Tooltip",
        &[
            req("content", PropKind::DisplayText),
            opt("keys", PropKind::Shortcut),
            opt("placement", PropKind::Keyword(PLACEMENTS)),
            opt("detail", PropKind::DisplayText),
            opt("detail_delay", PropKind::Number),
        ],
        Children::One,
        "Native hover or long-press help text attached to its single child; `keys` shows a shortcut after the text in key caps, as the platform writes it (it does not register the shortcut); `placement: above` shows the tip above the child, `below` under it; `detail` enables a progressive two-stage tip that shows `content` (and `keys`) immediately on hover and expands `detail` beneath it after `detail_delay` milliseconds (default `500`)",
    ),
    ComponentSpec {
        action: ActionRule::Optional,
        ..spec(
            "Banner",
            &[
                opt("id", PropKind::Id),
                opt(
                    "severity",
                    PropKind::Keyword(&["info", "success", "warning", "error"]),
                ),
                opt("title", PropKind::DisplayText),
                req("content", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("dismiss_label", PropKind::DisplayText),
            ],
            Children::Any,
            "Persistent inline semantic status banner (`info`, `success`, `warning` or `error`) with optional `title`, custom `icon`, trailing action children, and an optional dismiss action (`=> ...`) that requires `id:`",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "Disclosure",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("icon", PropKind::Icon),
                opt("expanded", PropKind::BoolField),
                opt("open", PropKind::Bool),
                FEATURE,
            ],
            Children::Any,
            "Collapsible section with a native disclosure header; binds a session flag (`expanded`), follows engine state (`open` with an action), or manages local collapsed state when neither is given",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "NumberInput",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::NumberField),
                opt("current", PropKind::NumberValue),
                opt("min", PropKind::Number),
                opt("max", PropKind::Number),
                opt("step", PropKind::Number),
                opt("precision", PropKind::Number),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Numeric field with stepper controls bound to a session field (`value`) or engine state (`current` with an action), optionally clamped to `min`..`max` with `step` and decimal `precision` (0..=6)",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        ..spec(
            "Alert",
            &[
                req("title", PropKind::DisplayText),
                opt("message", PropKind::DisplayText),
            ],
            Children::Only(&["AlertAction"]),
            "System confirmation dialog shown while mounted, with `title`, optional `message`, one or more `AlertAction` buttons, and an optional dismiss action",
        )
    },
    ComponentSpec {
        placement: Placement::Within(&["Alert"]),
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "AlertAction",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt(
                    "role",
                    PropKind::Keyword(&["default", "cancel", "destructive"]),
                ),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Action button inside an `Alert`, with `default`, `cancel` or `destructive` semantic role",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "DatePicker",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::DateField),
                opt("current", PropKind::DateValue),
                opt("min", PropKind::DateValue),
                opt("max", PropKind::DateValue),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Native calendar date picker bound to a `CalendarDate` session field (`value`) or engine state (`current` with an action), optionally bounded by `min` and `max` dates",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "TimePicker",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                opt("label_hidden", PropKind::Flag),
                opt("value", PropKind::NumberField),
                opt("current", PropKind::NumberValue),
                opt("min", PropKind::Number),
                opt("max", PropKind::Number),
                opt("step", PropKind::Number),
                opt("enabled", PropKind::Bool),
                FEATURE,
            ],
            Children::None,
            "Native time-of-day picker storing minutes since midnight (0–1439) in a session field (`value`) or engine state (`current` with an action), optionally clamped to `min`..`max` with a `step` in minutes (1–60)",
        )
    },
    spec(
        "EmptyState",
        &[
            req("title", PropKind::DisplayText),
            opt("message", PropKind::DisplayText),
            opt("icon", PropKind::Icon),
        ],
        Children::Any,
        "Centered placeholder view with an optional icon, `title`, optional `message`, and optional action children",
    ),
    spec(
        "Badge",
        &[
            req("content", PropKind::DisplayText),
            opt(
                "tone",
                PropKind::Keyword(&["neutral", "accent", "success", "warning", "error"]),
            ),
            opt("icon", PropKind::Icon),
        ],
        Children::None,
        "Compact semantic status or count capsule (`neutral`, `accent`, `success`, `warning` or `error`) with optional leading `icon`",
    ),
    spec(
        "Avatar",
        &[
            req("label", PropKind::DisplayText),
            opt("source", PropKind::ImageResource),
            opt("size", PropKind::Length),
            opt("shape", PropKind::Keyword(&["circle", "rounded"])),
        ],
        Children::None,
        "User or entity avatar showing an optional image (`source`, declared resource or `MediaSource`) with automatic initials fallback from `label`, sized by `size` (40 unless given) in a `circle` or `rounded` frame",
    ),
    ComponentSpec {
        template: true,
        action: ActionRule::Optional,
        interactive: true,
        ..spec(
            "TreeView",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("items", PropKind::Items),
                req("key", PropKind::KeyField),
                req("parent", PropKind::KeyField),
                opt("selection", PropKind::PositionField),
                opt("expanded", PropKind::KeysField),
                FEATURE,
            ],
            Children::Any,
            "Hierarchical collapsible tree built from flat records linked by `key` and optional `parent`; optional `selection` tracks the selected key, optional `expanded` stores expanded node keys (local state when omitted), and an optional action runs when a row is activated",
        )
    },
    spec(
        "SplitPane",
        &[
            opt("id", PropKind::Id),
            opt("axis", PropKind::Keyword(&["horizontal", "vertical"])),
            opt("ratio", PropKind::NumberField),
            opt("min_first", PropKind::Length),
            opt("min_second", PropKind::Length),
        ],
        Children::Any,
        "Resizable two-pane container split `horizontal` (left/right, default) or `vertical` (top/bottom) with a draggable divider; optional `ratio` binds the first pane's fraction (0.05–0.95) and `min_first` / `min_second` set minimum pane sizes in points",
    ),
    ComponentSpec {
        template: true,
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "Reorderable",
            &[
                req("id", PropKind::Id),
                req("label", PropKind::DisplayText),
                req("items", PropKind::Items),
                req("key", PropKind::KeyField),
                req("move_from", PropKind::IntField),
                req("move_to", PropKind::IntField),
                opt("move_buttons", PropKind::Flag),
                FEATURE,
            ],
            Children::Any,
            "Drag-to-reorder list whose rows can be moved by dragging or accessible controls; optional `move_buttons` (true unless false) hides the trailing up/down buttons on drag-capable backends; writes the source and destination zero-based indices into `move_from` and `move_to` before running the required action",
        )
    },
    ComponentSpec {
        action: ActionRule::Optional,
        ..spec(
            "BottomSheet",
            &[
                opt("detents", PropKind::Keyword(&["medium", "large", "both"])),
                opt("drag_indicator", PropKind::Flag),
            ],
            Children::Any,
            "Bottom-anchored modal sheet shown while mounted, with configurable `detents` (`medium`, `large` or `both`), optional `drag_indicator` (true unless false), and an optional dismiss action",
        )
    },
    ComponentSpec {
        action: ActionRule::Required,
        interactive: true,
        ..spec(
            "Refreshable",
            &[
                req("id", PropKind::Id),
                opt("refreshing", PropKind::Bool),
                FEATURE,
            ],
            Children::One,
            "Pull-to-refresh wrapper around a single scrollable or content child; runs the required action on pull-to-refresh or CLI activation and shows a native refresh indicator while `refreshing` is true",
        )
    },
];

pub fn component(name: &str) -> Option<&'static ComponentSpec> {
    COMPONENTS.iter().find(|spec| spec.name == name)
}

/// One structural problem found by [`check_shape`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShapeError {
    /// Property the problem refers to, if any.
    pub prop: Option<String>,
    pub message: String,
}

/// The syntactic outline of an element, as seen by any parser.
pub struct ElementShape<'a> {
    pub name: &'a str,
    pub props: Vec<&'a str>,
    /// The properties written as a lone keyword, as `("fit", "cover")`.
    pub keywords: Vec<(&'a str, &'a str)>,
    pub has_template: bool,
    pub children: Option<Vec<ChildShape<'a>>>,
    pub has_action: bool,
    pub parent: Option<&'a str>,
    pub is_root: bool,
}

pub enum ChildShape<'a> {
    Element(&'a str),
    Other,
}

/// Validate an element against its specification. Shared by the macros
/// (for early, span-accurate errors) and the compiler.
pub fn check_shape(shape: &ElementShape<'_>) -> Vec<ShapeError> {
    let mut errors = Vec::new();
    let Some(spec) = component(shape.name) else {
        let known: Vec<_> = COMPONENTS.iter().map(|spec| spec.name).collect();
        errors.push(ShapeError {
            prop: None,
            message: format!(
                "unknown component `{}`; built-in components are: {}",
                shape.name,
                known.join(", ")
            ),
        });
        return errors;
    };
    for prop in &shape.props {
        if spec.prop(prop).is_none() {
            let known: Vec<_> = spec.props.iter().map(|prop| prop.name).collect();
            errors.push(ShapeError {
                prop: Some(prop.to_string()),
                message: if known.is_empty() {
                    format!("`{}` takes no properties", spec.name)
                } else {
                    format!(
                        "`{}` has no property `{prop}`; expected one of: {}",
                        spec.name,
                        known.join(", ")
                    )
                },
            });
        }
    }
    for prop in spec.props.iter().filter(|prop| prop.required) {
        if !shape.props.contains(&prop.name) {
            errors.push(ShapeError {
                prop: None,
                message: format!("`{}` requires the property `{}`", spec.name, prop.name),
            });
        }
    }
    let list_needs_template = spec.name == "List" && shape.props.contains(&"items");
    if shape.has_template && !spec.template {
        errors.push(ShapeError {
            prop: None,
            message: format!("`{}` does not take a row template `|item|`", spec.name),
        });
    }
    if spec.template && !shape.has_template && (spec.name != "List" || list_needs_template) {
        errors.push(ShapeError {
            prop: None,
            message: format!("`{}` needs a template variable such as `|item|`", spec.name),
        });
    }
    if spec.name == "List" && shape.has_template && !list_needs_template {
        errors.push(ShapeError {
            prop: None,
            message: "a static `List` has no row template; add `items:` and `key:`".into(),
        });
    }
    if spec.name == "List" && shape.props.contains(&"items") != shape.props.contains(&"key") {
        errors.push(ShapeError {
            prop: None,
            message: "`List` needs both `items:` and `key:` for data rows".into(),
        });
    }
    // Without a size, a picture that covers takes the room its container
    // gives.
    if spec.name == "Image"
        && !shape.props.contains(&"width")
        && !shape.props.contains(&"height")
        && !shape.props.contains(&"aspect")
        && !shape.keywords.contains(&("fit", "cover"))
    {
        errors.push(ShapeError {
            prop: None,
            message: "`Image` needs `width:`, `height:` or `aspect:`, with one the other following the picture's aspect ratio; or `fit: cover` to cover the room its container gives".into(),
        });
    }
    // Event declarations and a `ContextMenu` are not visual content.
    let content = shape.children.as_deref().map(|children| {
        children
            .iter()
            .filter(|child| !matches!(child, ChildShape::Element(name) if POINTER_EVENTS.contains(name)))
            .count()
    });
    if spec.name == "Image" && content.is_some_and(|count| count > 1) {
        errors.push(ShapeError {
            prop: None,
            message: "an `Image` takes at most one placeholder child; put several in a `Stack`, `Column` or `Row`".into(),
        });
    }
    if spec.name == "Button" && content.is_some_and(|count| count > 0) {
        if content != Some(1) {
            errors.push(ShapeError {
                prop: None,
                message: "a `Button` shows one child; put several in a `Column`, `Row` or `Stack`"
                    .into(),
            });
        }
        for prop in ["icon", "prominence"] {
            if shape.props.contains(&prop) {
                errors.push(ShapeError {
                    prop: Some(prop.into()),
                    message: format!(
                        "a `Button` with content draws no label of its own, so `{prop}:` has no effect; show it in the content"
                    ),
                });
            }
        }
    }
    if shape.props.contains(&"files")
        && !shape.props.contains(&"pick")
        && !shape.props.contains(&"save")
        && [
            "Button",
            "IconButton",
            "MenuItem",
            "SearchItem",
            "CommandItem",
        ]
        .contains(&spec.name)
    {
        errors.push(ShapeError {
            prop: Some("files".into()),
            message: format!(
                "`files:` says which files `pick:` or `save:` asks for; add `pick: draft.file` or `save: draft.dest` to the `{}`",
                spec.name
            ),
        });
    }
    if shape.props.contains(&"suggested_name") && !shape.props.contains(&"save") {
        errors.push(ShapeError {
            prop: Some("suggested_name".into()),
            message:
                "`suggested_name:` sets the default filename for `save:`; add `save: draft.dest`"
                    .into(),
        });
    }
    let file_or_paste = [
        shape.props.contains(&"pick"),
        shape.props.contains(&"save"),
        shape.props.contains(&"paste"),
    ]
    .into_iter()
    .filter(|flag| *flag)
    .count();
    if file_or_paste > 1 {
        let prop = if shape.props.contains(&"paste") {
            "paste"
        } else {
            "save"
        };
        errors.push(ShapeError {
            prop: Some(prop.into()),
            message: format!(
                "a `{}` takes at most one of `pick:`, `save:` or `paste:`",
                spec.name
            ),
        });
    }
    if spec.name == "IconButton"
        && shape.props.contains(&"badge_visible")
        && !shape.props.contains(&"badge_icon")
    {
        errors.push(ShapeError {
            prop: Some("badge_visible".into()),
            message: "`badge_visible` controls `badge_icon`; supply a badge icon".into(),
        });
    }
    if spec.name == "StatusItem" {
        let has_icon = shape.props.contains(&"icon");
        let has_image = shape.props.contains(&"image");
        let has_source = shape.props.contains(&"source");
        if has_icon && has_image {
            errors.push(ShapeError {
                prop: None,
                message: "a `StatusItem` takes `icon:` or `image:`, not both; write one of them"
                    .into(),
            });
        } else if !has_icon && !has_image && !has_source {
            errors.push(ShapeError {
                prop: None,
                message: "a `StatusItem` shows a symbol (`icon:`), a one-colour SVG (`image:`), or a runtime image (`source:`); write at least one of them".into(),
            });
        }
        if shape.props.contains(&"template") && !has_source {
            errors.push(ShapeError {
                prop: Some("template".into()),
                message: "`template` controls how `source` is tinted; supply `source:`".into(),
            });
        }
    }
    if spec.name == "TextInput" {
        let current = shape.props.contains(&"current");
        if current == shape.props.contains(&"value") {
            errors.push(ShapeError {
                prop: None,
                message: "a `TextInput` edits a draft (`value: draft.text`) or shows engine state (`current: app.text`); write one of them".into(),
            });
        }
        if current && !shape.has_action {
            errors.push(ShapeError {
                prop: Some("current".into()),
                message: "`current` needs an action to hand the edited text to, such as `=> app.rename(app.text)`".into(),
            });
        }
        for prop in ["submit", "clear_key"] {
            if current && shape.props.contains(&prop) {
                errors.push(ShapeError {
                    prop: Some(prop.into()),
                    message: format!(
                        "`{prop}` empties a draft; a field showing `current` has none"
                    ),
                });
            }
        }
    }
    if spec.name == "CommandMenu" {
        let role = shape.props.contains(&"role");
        if role == shape.props.contains(&"label") {
            errors.push(ShapeError {
                prop: None,
                message: "a `CommandMenu` takes `label:` for a menu of its own, or `role:` to add its items to the system's menu of that name (`about` in place of its About item)".into(),
            });
        }
        if role && shape.parent != Some("MenuBar") {
            errors.push(ShapeError {
                prop: Some("role".into()),
                message: "`role:` names a menu of the menu bar; a submenu takes `label:`".into(),
            });
        }
    }
    if spec.name == "ScrollView" {
        let has_scroll_to = shape.props.contains(&"scroll_to");
        let has_scroll_key = shape.props.contains(&"scroll_key");
        if has_scroll_to && !has_scroll_key {
            errors.push(ShapeError {
                prop: Some("scroll_to".into()),
                message: "`scroll_to` triggers when `scroll_key` changes; add `scroll_key: ...`"
                    .into(),
            });
        }
        if has_scroll_key && !has_scroll_to {
            errors.push(ShapeError {
                prop: Some("scroll_key".into()),
                message: "`scroll_key` triggers scrolling to `scroll_to`; add `scroll_to: ...`"
                    .into(),
            });
        }
        let has_target = shape.props.contains(&"position") || has_scroll_to;
        if shape.props.contains(&"anchor") && (!has_target || shape.props.contains(&"snap")) {
            errors.push(ShapeError {
                prop: Some("anchor".into()),
                message: "`anchor` is where the item of `position` or `scroll_to` stands without `snap`; add `position: draft.x` or `scroll_to: ...` and leave out `snap`".into(),
            });
        }
        if shape.props.contains(&"arrival") && !has_target {
            errors.push(ShapeError {
                prop: Some("arrival".into()),
                message: "`arrival` nudges the item scrolled to by `position` or `scroll_to`; add `position: draft.x` or `scroll_to: ...`".into(),
            });
        }
    }
    if spec.name == "Progress" {
        let ring = shape.keywords.contains(&("style", "ring"));
        if ring && !shape.props.contains(&"value") {
            errors.push(ShapeError {
                prop: Some("style".into()),
                message: "`style: ring` draws how far `value:` is; add `value:`".into(),
            });
        }
        for prop in ["width", "stroke_width"] {
            if !ring && shape.props.contains(&prop) {
                errors.push(ShapeError {
                    prop: Some(prop.into()),
                    message: format!("`{prop}:` sizes a ring; add `style: ring` or leave it out"),
                });
            }
        }
    }
    if spec.name == "Progress" && shape.props.contains(&"total") && !shape.props.contains(&"value")
    {
        errors.push(ShapeError {
            prop: Some("total".into()),
            message:
                "`total:` needs a `value:`; without one, `Progress` is an indeterminate spinner"
                    .into(),
        });
    }
    if shape.props.contains(&"nudge_scale") && !shape.props.contains(&"nudge_key") {
        errors.push(ShapeError {
            prop: Some("nudge_scale".into()),
            message: "`nudge_scale` needs a `nudge_key` event binding".into(),
        });
    }
    if shape.props.contains(&"nudge_motion")
        && !shape.props.contains(&"nudge")
        && !shape.props.contains(&"nudge_key")
    {
        errors.push(ShapeError {
            prop: Some("nudge_motion".into()),
            message: "`nudge_motion` needs `nudge` or `nudge_key`".into(),
        });
    }
    if shape.props.contains(&"nudge") && shape.props.contains(&"nudge_key") {
        errors.push(ShapeError {
            prop: Some("nudge_key".into()),
            message: "choose `nudge` for a condition or `nudge_key` for repeated events".into(),
        });
    }
    if shape.props.contains(&"spin_period") && !shape.props.contains(&"spin") {
        errors.push(ShapeError {
            prop: Some("spin_period".into()),
            message: "`spin_period` needs a `spin` condition".into(),
        });
    }
    if shape.props.contains(&"glow_opacity") && !shape.props.contains(&"glow") {
        errors.push(ShapeError {
            prop: Some("glow_opacity".into()),
            message: "`glow_opacity` needs a `glow` radius".into(),
        });
    }
    if shape.props.contains(&"appear_delay") && !shape.props.contains(&"appear") {
        errors.push(ShapeError {
            prop: Some("appear_delay".into()),
            message: "`appear_delay` needs an `appear` transition".into(),
        });
    }
    if shape.props.contains(&"skeleton_count")
        && !shape.props.contains(&"skeleton")
        && spec.name != "Query"
    {
        errors.push(ShapeError {
            prop: Some("skeleton_count".into()),
            message: "`skeleton_count` needs `skeleton` or a `Query`".into(),
        });
    }
    if shape.props.contains(&"skeleton") && matches!(spec.name, "Query" | "Skeleton") {
        errors.push(ShapeError {
            prop: Some("skeleton".into()),
            message: format!(
                "`{}` manages its own placeholder; omit `skeleton`",
                spec.name
            ),
        });
    }
    if matches!(spec.name, "Column" | "Row")
        && shape.props.contains(&"width")
        && shape.props.contains(&"max_width")
    {
        errors.push(ShapeError {
            prop: Some("max_width".into()),
            message: format!(
                "`max_width` caps a flexible `{}`; omit it when `width` is fixed",
                spec.name
            ),
        });
    }
    if spec.name == "Skeleton" {
        if shape.props.contains(&"width") && shape.props.contains(&"fraction") {
            errors.push(ShapeError {
                prop: Some("fraction".into()),
                message: "choose `width` or `fraction`, not both".into(),
            });
        }
        if shape.props.contains(&"width") && shape.props.contains(&"max_width") {
            errors.push(ShapeError {
                prop: Some("max_width".into()),
                message: "`max_width` caps a flexible `Skeleton`; omit it when `width` is fixed"
                    .into(),
            });
        }
    }
    if spec.name == "Slider"
        && shape.props.contains(&"continuous")
        && !shape.props.contains(&"current")
    {
        errors.push(ShapeError {
            prop: Some("continuous".into()),
            message: "`continuous` needs a controlled slider (`current`)".into(),
        });
    }
    if spec.name == "PopoverButton" {
        if shape.props.contains(&"open") && shape.props.contains(&"presented") {
            errors.push(ShapeError {
                prop: None,
                message: "choose `presented` or `open`, not both".into(),
            });
        }
        if shape.props.contains(&"open") && !shape.has_action {
            errors.push(ShapeError {
                prop: None,
                message: "`open` needs an action to commit the new value".into(),
            });
        }
        if shape.has_action && !shape.props.contains(&"open") {
            errors.push(ShapeError {
                prop: None,
                message: "a `PopoverButton` action needs `open`".into(),
            });
        }
    }
    if spec.name == "SplitPane" {
        let count = shape.children.as_ref().map_or(0, Vec::len);
        if count != 2 {
            errors.push(ShapeError {
                prop: None,
                message: format!(
                    "`SplitPane` takes exactly two children (first and second pane), found {count}"
                ),
            });
        }
    }
    if spec.name == "Disclosure" {
        if shape.props.contains(&"open") && shape.props.contains(&"expanded") {
            errors.push(ShapeError {
                prop: None,
                message: "choose `expanded` or `open`, not both".into(),
            });
        }
        if shape.props.contains(&"open") && !shape.has_action {
            errors.push(ShapeError {
                prop: None,
                message: "`open` needs an action to commit the new value".into(),
            });
        }
    }
    if spec.name == "Banner" {
        if shape.has_action && !shape.props.contains(&"id") {
            errors.push(ShapeError {
                prop: None,
                message: "a dismissible `Banner` requires an `id:`".into(),
            });
        }
        if shape.props.contains(&"dismiss_label") && !shape.has_action {
            errors.push(ShapeError {
                prop: Some("dismiss_label".into()),
                message: "`dismiss_label` needs a dismiss action `=> ...`".into(),
            });
        }
    }
    if spec.name == "Picker" {
        let has_items = shape.props.contains(&"items");
        let has_key = shape.props.contains(&"key");
        let has_label = shape.props.contains(&"item_label");
        if (has_items || has_key || has_label) && !(has_items && has_key && has_label) {
            errors.push(ShapeError {
                prop: None,
                message: "a dynamic `Picker` requires `items:`, `key:` and `item_label:` together"
                    .into(),
            });
        }
        if has_items && shape.children.as_deref().is_some_and(|c| !c.is_empty()) {
            errors.push(ShapeError {
                prop: None,
                message: "a dynamic `Picker` takes its options from `items:`; remove `PickerOption` children".into(),
            });
        }
    }
    if spec.name == "Text" && shape.props.contains(&"color") && shape.props.contains(&"emphasis") {
        errors.push(ShapeError {
            prop: Some("color".into()),
            message: "a text is drawn in its `color` or with an `emphasis`; write one of them"
                .into(),
        });
    }
    let login_item = spec.name == "Switch" && shape.props.contains(&"login_item");
    if login_item {
        for prop in ["value", "checked"] {
            if shape.props.contains(&prop) {
                errors.push(ShapeError {
                    prop: Some(prop.into()),
                    message: format!(
                        "a `login_item` switch shows the system's login item; it takes no `{prop}`"
                    ),
                });
            }
        }
        if shape.has_action {
            errors.push(ShapeError {
                prop: None,
                message: "a `login_item` switch changes the system's login item itself; it takes no action".into(),
            });
        }
    }
    if matches!(
        spec.name,
        "Switch"
            | "SplitButton"
            | "Picker"
            | "Slider"
            | "ColorPicker"
            | "NumberInput"
            | "DatePicker"
            | "TimePicker"
    ) && !login_item
    {
        let controlled = if matches!(spec.name, "Switch" | "SplitButton") {
            "checked"
        } else if matches!(
            spec.name,
            "Slider" | "ColorPicker" | "NumberInput" | "DatePicker" | "TimePicker"
        ) {
            "current"
        } else {
            "selected"
        };
        if shape.props.contains(&"value") == shape.props.contains(&controlled) {
            errors.push(ShapeError {
                prop: None,
                message: format!(
                    "`{}` needs exactly one of `value` or `{controlled}`",
                    spec.name
                ),
            });
        }
        if shape.props.contains(&controlled) && !shape.has_action {
            errors.push(ShapeError {
                prop: None,
                message: format!("`{controlled}` needs an action to commit the new value"),
            });
        }
    }
    if spec.name == "Hover" {
        if !shape.has_action && !shape.props.contains(&"hovered") {
            errors.push(ShapeError {
                prop: None,
                message: "error[B301]: UI action must bind a registered command; add `hovered:` or `=> client.command()` to `Hover`".into(),
            });
        }
        if shape.props.contains(&"delay") && !shape.has_action {
            errors.push(ShapeError {
                prop: Some("delay".into()),
                message: "`delay` on `Hover` requires an action `=> ...`".into(),
            });
        }
    }
    match (spec.action, shape.has_action) {
        (ActionRule::Required, false) => errors.push(ShapeError {
            prop: None,
            message: format!(
                "error[B301]: UI action must bind a registered command; add `=> client.command()` to `{}`",
                spec.name
            ),
        }),
        (ActionRule::None, true) => errors.push(ShapeError {
            prop: None,
            message: format!("`{}` does not take an action", spec.name),
        }),
        _ => {}
    }
    let children = shape.children.as_deref().unwrap_or(&[]);
    // Pointer events stand beside an owner's content, not in it.
    let events = POINTER_OWNERS.contains(&spec.name);
    let is_event = |child: &ChildShape<'_>| {
        events && matches!(child, ChildShape::Element(name) if POINTER_EVENTS.contains(name))
    };
    match spec.children {
        Children::None
            if shape.children.is_some() && !(events && children.iter().all(is_event)) =>
        {
            errors.push(ShapeError {
                prop: None,
                message: if events {
                    format!(
                        "`{}` does not take children other than {}",
                        spec.name,
                        POINTER_EVENTS.join(", ")
                    )
                } else {
                    format!("`{}` does not take children", spec.name)
                },
            })
        }
        Children::One
            if children
                .iter()
                .filter(|child| {
                    !(spec.name == "Swipe" && matches!(child, ChildShape::Element("OnCommit")))
                        && !is_event(child)
                })
                .count()
                != 1 =>
        {
            errors.push(ShapeError {
                prop: None,
                message: format!("`{}` takes exactly one child", spec.name),
            })
        }
        Children::Only(allowed) => {
            for child in children {
                match child {
                    ChildShape::Element(name) if allowed.contains(name) => {}
                    ChildShape::Element(name) => errors.push(ShapeError {
                        prop: None,
                        message: format!(
                            "`{}` cannot contain `{name}`; allowed children: {}",
                            spec.name,
                            allowed.join(", ")
                        ),
                    }),
                    ChildShape::Other => errors.push(ShapeError {
                        prop: None,
                        message: format!(
                            "`{}` only contains {} elements directly",
                            spec.name,
                            allowed.join(", ")
                        ),
                    }),
                }
            }
        }
        _ => {}
    }
    let count = |kind: &str| {
        children
            .iter()
            .filter(|child| matches!(child, ChildShape::Element(name) if *name == kind))
            .count()
    };
    if spec.name == "Swipe" && count("OnCommit") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Swipe` has at most one `OnCommit`".into(),
        });
    }
    if spec.name == "Swipe" && shape.props.contains(&"track") && shape.props.contains(&"distance") {
        errors.push(ShapeError {
            prop: Some("distance".into()),
            message: "`Swipe` with `track: true` maps the pointer across its own bounds and cannot also set `distance`".into(),
        });
    }
    for event in POINTER_EVENTS {
        if events && count(event) > 1 {
            errors.push(ShapeError {
                prop: None,
                message: format!("`{}` has at most one `{event}`", spec.name),
            });
        }
    }
    if spec.name == "Sidebar" && count("SidebarFooter") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Sidebar` has at most one `SidebarFooter`".into(),
        });
    }
    if spec.name == "Sidebar" && count("SidebarHeader") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Sidebar` has at most one `SidebarHeader`".into(),
        });
    }
    if spec.name == "Detail" && count("DetailFooter") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Detail` has at most one `DetailFooter`".into(),
        });
    }
    if spec.name == "Table" && count("TableColumn") == 0 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Table` needs at least one `TableColumn`".into(),
        });
    }
    if spec.name == "Alert" && count("AlertAction") == 0 {
        errors.push(ShapeError {
            prop: None,
            message: "an `Alert` needs at least one `AlertAction`".into(),
        });
    }
    if spec.name == "NativeView" {
        if !crate::native::NATIVE_BACKENDS
            .iter()
            .any(|backend| shape.props.contains(backend))
        {
            errors.push(ShapeError {
                prop: None,
                message: format!(
                    "a `NativeView` needs at least one backend file ({})",
                    crate::native::NATIVE_BACKENDS.join(", ")
                ),
            });
        }
        let entries: usize = crate::native::NATIVE_ENTRIES
            .iter()
            .map(|entry| count(entry))
            .sum();
        if entries == 0 {
            errors.push(ShapeError {
                prop: None,
                message: format!(
                    "a `NativeView` must declare at least one Bern control entry ({}) so the CLI can inspect and drive it",
                    crate::native::NATIVE_ENTRIES.join(", ")
                ),
            });
        }
        if count("Fallback") > 1 {
            errors.push(ShapeError {
                prop: None,
                message: "a `NativeView` has at most one `Fallback`".into(),
            });
        }
    }
    if spec.name == "Table" && count("TableMenu") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Table` has at most one `TableMenu`".into(),
        });
    }
    if spec.name == "TableColumn"
        && shape.props.contains(&"descending")
        && !shape.props.contains(&"sorted")
    {
        errors.push(ShapeError {
            prop: Some("descending".into()),
            message: "`descending` says which way a column sorts; add `sorted:` for when it does"
                .into(),
        });
    }
    if spec.name == "Toolbar" && count("Search") > 1 {
        errors.push(ShapeError {
            prop: None,
            message: "a `Toolbar` has at most one `Search`".into(),
        });
    }
    if spec.name == "SplitView" {
        let names: Vec<_> = children
            .iter()
            .map(|child| match child {
                ChildShape::Element(name) => *name,
                ChildShape::Other => "",
            })
            .collect();
        if names != ["Sidebar", "Detail"] {
            errors.push(ShapeError {
                prop: None,
                message: "`SplitView` contains exactly `Sidebar { … }` followed by `Detail { … }`"
                    .into(),
            });
        }
    }
    if spec.name == "Video" && shape.props.contains(&"source") == shape.props.contains(&"player") {
        errors.push(ShapeError {
            prop: None,
            message:
                "`Video` takes exactly one of `source:` (a player created for this declaration) \
                      or `player:` (an application player)"
                    .into(),
        });
    }
    if spec.name == "Query" && shape.props.contains(&"icon") && !shape.props.contains(&"empty") {
        errors.push(ShapeError {
            prop: Some("icon".into()),
            message: "`icon:` decorates the `empty:` state; declare `empty:` too".into(),
        });
    }
    if spec.name == "Window" {
        let check = shape.props.contains(&"confirm_close");
        if check != shape.props.contains(&"close_message") {
            errors.push(ShapeError {
                prop: None,
                message: "`confirm_close:` and `close_message:` are declared together".into(),
            });
        }
        if shape.has_action && !check {
            errors.push(ShapeError {
                prop: None,
                message: "a `Window` action is its save command, which needs `confirm_close:`"
                    .into(),
            });
        }
    }
    if spec.name == "Navigation" {
        let destinations = children
            .iter()
            .filter(|child| matches!(child, ChildShape::Element("Destination")))
            .count();
        if destinations != 1 {
            errors.push(ShapeError {
                prop: None,
                message: "`Navigation` contains exactly one `Destination |route| { … }`".into(),
            });
        }
    }
    match spec.placement {
        Placement::Root if !shape.is_root => errors.push(ShapeError {
            prop: None,
            message: format!("`{}` must be the root of a component", spec.name),
        }),
        Placement::Within(parents) if !shape.parent.is_some_and(|p| parents.contains(&p)) => errors
            .push(ShapeError {
                prop: None,
                message: format!(
                    "`{}` may only appear directly inside {}",
                    spec.name,
                    parents.join(" or ")
                ),
            }),
        _ => {}
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape<'a>(name: &'a str, props: Vec<&'a str>, has_action: bool) -> ElementShape<'a> {
        ElementShape {
            name,
            props,
            keywords: Vec::new(),
            has_template: false,
            children: None,
            has_action,
            parent: Some("Column"),
            is_root: false,
        }
    }

    #[test]
    fn adaptive_image_ratio_supplies_its_size() {
        assert!(check_shape(&shape("Image", vec!["source", "aspect"], false)).is_empty());
        assert!(!check_shape(&shape("Image", vec!["source"], false)).is_empty());
        assert!(check_shape(&shape("Grid", vec!["min_width", "gap", "row_gap"], false)).is_empty());
    }

    #[test]
    fn a_covering_image_needs_no_size() {
        let cover = ElementShape {
            keywords: vec![("fit", "cover")],
            ..shape("Image", vec!["source", "fit"], false)
        };
        assert!(check_shape(&cover).is_empty());
        let contain = ElementShape {
            keywords: vec![("fit", "contain")],
            ..shape("Image", vec!["source", "fit"], false)
        };
        assert!(!check_shape(&contain).is_empty());
    }

    #[test]
    fn buttons_without_actions_fail_with_b301() {
        let errors = check_shape(&shape("Button", vec!["id", "label"], false));
        assert!(errors.iter().any(|error| error.message.contains("B301")));
        assert!(check_shape(&shape("Button", vec!["id", "label"], true)).is_empty());
    }

    #[test]
    fn unknown_components_and_props_are_reported() {
        assert!(!check_shape(&shape("Marquee", vec![], false)).is_empty());
        let errors = check_shape(&shape("Text", vec!["content", "colour"], false));
        assert_eq!(errors[0].prop.as_deref(), Some("colour"));
    }

    #[test]
    fn interactive_components_require_ids() {
        for spec in COMPONENTS.iter().filter(|spec| spec.interactive) {
            assert!(
                spec.prop("id").is_some_and(|prop| prop.required),
                "{} needs a required id",
                spec.name
            );
        }
    }

    #[test]
    fn video_takes_a_source_or_a_player() {
        for props in [vec!["id"], vec!["id", "source", "player"]] {
            let errors = check_shape(&shape("Video", props, false));
            assert!(
                errors
                    .iter()
                    .any(|error| error.message.contains("exactly one"))
            );
        }
        assert!(check_shape(&shape("Video", vec!["id", "source"], false)).is_empty());
        assert!(check_shape(&shape("Video", vec!["id", "player"], false)).is_empty());
    }

    #[test]
    fn queries_need_a_call_an_id_and_a_template() {
        let mut query = shape("Query", vec!["id", "query"], false);
        assert!(
            check_shape(&query)
                .iter()
                .any(|error| error.message.contains("template"))
        );
        query.has_template = true;
        assert!(check_shape(&query).is_empty());
        query.props.push("icon");
        assert!(!check_shape(&query).is_empty());
        query.props.push("empty");
        assert!(check_shape(&query).is_empty());
        assert!(!check_shape(&shape("Query", vec!["query"], false)).is_empty());
    }

    #[test]
    fn placement_rules_apply() {
        let mut item = shape("SidebarItem", vec!["value", "label"], false);
        assert!(!check_shape(&item).is_empty());
        item.parent = Some("Section");
        assert!(check_shape(&item).is_empty());
    }

    #[test]
    fn image_takes_at_most_one_placeholder_child_besides_pointer_events() {
        let mut img = shape("Image", vec!["source", "aspect"], false);
        assert!(check_shape(&img).is_empty());
        img.children = Some(vec![
            ChildShape::Element("Skeleton"),
            ChildShape::Element("Hover"),
        ]);
        assert!(check_shape(&img).is_empty());
        img.children = Some(vec![
            ChildShape::Element("Skeleton"),
            ChildShape::Element("Text"),
        ]);
        let errors = check_shape(&img);
        assert!(errors.iter().any(|e| e.message.contains("Stack")));
    }

    #[test]
    fn hover_requires_action_or_hovered_and_valid_owner() {
        let mut hover = shape("Hover", vec!["delay"], true);
        hover.parent = Some("Image");
        assert!(check_shape(&hover).is_empty());
        hover.parent = Some("NavLink");
        assert!(check_shape(&hover).is_empty());
        hover.parent = Some("Window");
        assert!(!check_shape(&hover).is_empty());
        hover.parent = Some("Image");
        hover.has_action = false;
        let errors = check_shape(&hover);
        assert!(errors.iter().any(|e| e.message.contains("B301")));
        assert!(errors.iter().any(|e| e.message.contains("delay")));

        let mut hovered_only = shape("Hover", vec!["hovered"], false);
        hovered_only.parent = Some("Row");
        assert!(check_shape(&hovered_only).is_empty());

        let mut hovered_and_action = shape("Hover", vec!["hovered", "delay"], true);
        hovered_and_action.parent = Some("Stack");
        assert!(check_shape(&hovered_and_action).is_empty());

        let mut hovered_with_delay_only = shape("Hover", vec!["hovered", "delay"], false);
        hovered_with_delay_only.parent = Some("Column");
        assert!(
            check_shape(&hovered_with_delay_only)
                .iter()
                .any(|e| e.message.contains("delay"))
        );

        let button_drag = shape("Button", vec!["id", "label", "window_drag"], true);
        assert!(check_shape(&button_drag).is_empty());
    }

    #[test]
    fn marquee_accepts_overflow_props_and_validates_mode() {
        let marquee = ElementShape {
            keywords: vec![("mode", "overflow"), ("align", "center")],
            ..shape(
                "Marquee",
                vec!["duration", "mode", "align", "reset_key"],
                false,
            )
        };
        assert!(check_shape(&marquee).is_empty());

        let spec = component("Marquee").expect("Marquee spec exists");
        let mode = spec.prop("mode").expect("Marquee has optional mode prop");
        assert!(!mode.required);
        assert_eq!(mode.kind, PropKind::Keyword(&["ticker", "overflow"]));
        match mode.kind {
            PropKind::Keyword(allowed) => {
                assert!(allowed.contains(&"ticker"));
                assert!(allowed.contains(&"overflow"));
                assert!(!allowed.contains(&"bounce"));
            }
            other => panic!("expected keyword prop for Marquee.mode, got {other:?}"),
        }

        let align = spec.prop("align").expect("Marquee has optional align prop");
        assert!(!align.required);
        assert_eq!(
            align.kind,
            PropKind::Keyword(&["leading", "center", "trailing"])
        );

        let reset_key = spec
            .prop("reset_key")
            .expect("Marquee has optional reset_key prop");
        assert!(!reset_key.required);
        assert_eq!(reset_key.kind, PropKind::KeyValue);
    }
}

#[cfg(test)]
mod icon_decoration_tests {
    use super::*;

    #[test]
    fn decorations_are_optional_and_a_visibility_binding_needs_a_badge() {
        let mut shape = ElementShape {
            name: "IconButton",
            props: vec!["id", "icon", "label"],
            keywords: Vec::new(),
            has_template: false,
            children: None,
            has_action: true,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&shape).is_empty());
        shape.props.extend(["icon_progress", "badge_visible"]);
        assert!(
            check_shape(&shape)
                .iter()
                .any(|error| error.prop.as_deref() == Some("badge_visible"))
        );
        shape.props.push("badge_icon");
        assert!(check_shape(&shape).is_empty());
    }

    #[test]
    fn swipe_track_flag_is_accepted_and_rejects_distance() {
        let mut shape = ElementShape {
            name: "Swipe",
            props: vec!["id", "label", "value", "min", "max", "track"],
            keywords: Vec::new(),
            has_template: false,
            children: Some(vec![ChildShape::Element("Canvas")]),
            has_action: true,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&shape).is_empty());
        shape.props.push("distance");
        let errors = check_shape(&shape);
        assert!(
            errors
                .iter()
                .any(|error| error.prop.as_deref() == Some("distance")
                    && error.message.contains("track: true")),
            "expected track+distance conflict error, got: {errors:?}"
        );
    }

    #[test]
    fn text_align_and_container_max_width_rules() {
        for kind in ["Column", "Row"] {
            let mut shape = ElementShape {
                name: kind,
                props: vec!["max_width"],
                keywords: Vec::new(),
                has_template: false,
                children: Some(Vec::new()),
                has_action: false,
                parent: None,
                is_root: false,
            };
            assert!(check_shape(&shape).is_empty());
            shape.props.push("width");
            let errors = check_shape(&shape);
            assert!(
                errors
                    .iter()
                    .any(|error| error.prop.as_deref() == Some("max_width")),
                "expected width+max_width conflict error for {kind}, got: {errors:?}"
            );
        }
        let text = ElementShape {
            name: "Text",
            props: vec!["content", "align"],
            keywords: vec![("align", "center")],
            has_template: false,
            children: None,
            has_action: false,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&text).is_empty());
    }

    #[test]
    fn text_input_and_search_accept_auto_focus_flag() {
        for kind in ["TextInput", "Search"] {
            let spec = component(kind).expect("component spec exists");
            let prop = spec.prop("auto_focus").expect("auto_focus prop exists");
            assert!(!prop.required);
            assert_eq!(prop.kind, PropKind::Flag);
        }
        for kind in ["Button", "IconButton"] {
            let spec = component(kind).expect("button spec exists");
            assert!(spec.prop("auto_focus").is_none());
            assert_eq!(
                spec.prop("default_focus").map(|p| p.kind),
                Some(PropKind::Flag)
            );
        }
        let text_value = ElementShape {
            name: "TextInput",
            props: vec!["id", "label", "value", "auto_focus"],
            keywords: vec![("auto_focus", "true")],
            has_template: false,
            children: None,
            has_action: false,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&text_value).is_empty());
        let text_current = ElementShape {
            name: "TextInput",
            props: vec!["id", "label", "current", "auto_focus"],
            keywords: vec![("auto_focus", "true")],
            has_template: false,
            children: None,
            has_action: true,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&text_current).is_empty());
        let search = ElementShape {
            name: "Search",
            props: vec!["id", "value", "auto_focus"],
            keywords: vec![("auto_focus", "true")],
            has_template: false,
            children: Some(Vec::new()),
            has_action: false,
            parent: None,
            is_root: false,
        };
        assert!(check_shape(&search).is_empty());
    }

    #[test]
    fn window_accepts_optional_snap_to_edges_bool() {
        let spec = component("Window").expect("Window spec exists");
        let prop = spec
            .prop("snap_to_edges")
            .expect("Window snap_to_edges prop exists");
        assert!(!prop.required);
        assert_eq!(prop.kind, PropKind::Bool);

        let win = ElementShape {
            name: "Window",
            props: vec!["id", "title", "chrome", "snap_to_edges"],
            keywords: vec![("chrome", "borderless")],
            has_template: false,
            children: Some(vec![ChildShape::Element("Column")]),
            has_action: false,
            parent: Some("WindowSet"),
            is_root: false,
        };
        assert!(check_shape(&win).is_empty());
    }
}
