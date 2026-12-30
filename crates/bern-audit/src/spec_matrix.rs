//! L0: Canonical IR specification truth source and GPUI Kit domain / props schema.

use bern_ir::spec::{
    ActionRule, COMPONENTS, Children, ComponentSpec, MOTION_PROPS, PLACEMENT_PROPS, Placement,
    PropKind, PropSpec,
};
use bern_target_api::feature;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Machine-readable description of a single IR component property.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropSpecRecord {
    pub name: String,
    pub kind: String,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
}

impl PropSpecRecord {
    fn from_spec(spec: &PropSpec) -> Self {
        let (kind, keywords) = match spec.kind {
            PropKind::Keyword(words) => (
                "keyword".to_string(),
                words.iter().map(|w| (*w).to_string()).collect(),
            ),
            other => (format!("{other:?}"), Vec::new()),
        };
        Self {
            name: spec.name.to_string(),
            kind,
            required: spec.required,
            keywords,
        }
    }
}

/// Machine-readable description of one canonical Bern component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentSpecRecord {
    pub name: String,
    pub props: Vec<PropSpecRecord>,
    pub children: String,
    pub template: bool,
    pub action: String,
    pub placement: String,
    pub interactive: bool,
    pub moves: bool,
    pub summary: String,
}

impl ComponentSpecRecord {
    fn from_spec(spec: &ComponentSpec) -> Self {
        let children = match spec.children {
            Children::None => "none".to_string(),
            Children::Any => "any".to_string(),
            Children::One => "one".to_string(),
            Children::Only(items) => format!("only({})", items.join(",")),
        };
        let action = match spec.action {
            ActionRule::None => "none",
            ActionRule::Required => "required",
            ActionRule::Optional => "optional",
        }
        .to_string();
        let placement = match spec.placement {
            Placement::Anywhere => "anywhere".to_string(),
            Placement::Root => "root".to_string(),
            Placement::Within(parents) => format!("within({})", parents.join(",")),
        };
        Self {
            name: spec.name.to_string(),
            props: spec.props.iter().map(PropSpecRecord::from_spec).collect(),
            children,
            template: spec.template,
            action,
            placement,
            interactive: spec.interactive,
            moves: spec.moves(),
            summary: spec.summary.to_string(),
        }
    }
}

/// Authoritative L0 specification matrix derived directly from `bern-ir` and `bern-target-api`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecMatrix {
    pub components: Vec<ComponentSpecRecord>,
    pub features: Vec<String>,
    pub motion_props: Vec<PropSpecRecord>,
    pub placement_props: Vec<PropSpecRecord>,
}

impl SpecMatrix {
    /// Build the canonical matrix from `bern_ir::spec::COMPONENTS`,
    /// `bern_target_api::feature::ALL`, `MOTION_PROPS`, and `PLACEMENT_PROPS`.
    pub fn canonical() -> Self {
        Self {
            components: COMPONENTS
                .iter()
                .map(ComponentSpecRecord::from_spec)
                .collect(),
            features: feature::ALL.iter().map(|f| (*f).to_string()).collect(),
            motion_props: MOTION_PROPS.iter().map(PropSpecRecord::from_spec).collect(),
            placement_props: PLACEMENT_PROPS
                .iter()
                .map(PropSpecRecord::from_spec)
                .collect(),
        }
    }

    pub fn component_names(&self) -> BTreeSet<&str> {
        self.components.iter().map(|c| c.name.as_str()).collect()
    }

    pub fn feature_names(&self) -> BTreeSet<&str> {
        self.features.iter().map(String::as_str).collect()
    }

    pub fn component(&self, name: &str) -> Option<&ComponentSpecRecord> {
        self.components.iter().find(|c| c.name == name)
    }
}

/// Specification of one of the 15 GPUI Kit visual domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuiKitDomainSpec {
    /// Short canonical domain identifier (e.g. `"controls"`, `"table"`).
    pub id: &'static str,
    /// Canonical trait name in `bern_gpui::kit` (e.g. `"ControlsKit"`).
    pub trait_name: &'static str,
    /// Accepted alias trait names or module names for resilient matching.
    pub aliases: &'static [&'static str],
    /// Core method names expected inside this domain.
    pub core_methods: &'static [&'static str],
    /// Methods in this domain that must register a `Control` in the session registry.
    pub interactive_methods: &'static [&'static str],
}

/// Interactive GPUI kit control methods that MUST register a session `Control`
/// so external CLI/IPC commands (`ui.inspect`, `ui.activate`, `ui.edit`, etc.) work.
pub const INTERACTIVE_CONTROL_METHODS: &[&str] = &[
    "button",
    "button_with",
    "icon_button",
    "switch",
    "picker",
    "text_input",
    "text_input_controlled",
    "slider",
    "number_input",
    "date_picker",
    "time_picker",
    "color_picker",
    "shortcut_input",
    "search",
    "drop_area",
];

/// Canonical 15-domain GPUI Kit surface specification.
pub const GPUI_KIT_DOMAINS: &[GpuiKitDomainSpec] = &[
    GpuiKitDomainSpec {
        id: "theme",
        trait_name: "ThemeKit",
        aliases: &["GpuiThemeKit", "KitTheme", "ThemeDomain"],
        core_methods: &[
            "init",
            "sync_window_theme",
            "palette",
            "colors",
            "typography",
        ],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "controls",
        trait_name: "ControlsKit",
        aliases: &["GpuiControlsKit", "ControlKit", "ControlsDomain"],
        core_methods: &[
            "button",
            "button_with",
            "icon_button",
            "switch",
            "picker",
            "language_picker",
            "text_input",
            "text_input_controlled",
            "drop_area",
        ],
        interactive_methods: &[
            "button",
            "button_with",
            "icon_button",
            "switch",
            "picker",
            "text_input",
            "text_input_controlled",
            "drop_area",
        ],
    },
    GpuiKitDomainSpec {
        id: "content",
        trait_name: "ContentKit",
        aliases: &["GpuiContentKit", "ContentDomain"],
        core_methods: &[
            "text",
            "label",
            "progress",
            "progress_ring",
            "image",
            "image_url",
        ],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "layout",
        trait_name: "LayoutKit",
        aliases: &["GpuiLayoutKit", "LayoutDomain"],
        core_methods: &[
            "divider",
            "tabs",
            "accordion",
            "list",
            "grid",
            "inspector",
            "window_buttons",
        ],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "navigation",
        trait_name: "NavigationKit",
        aliases: &["GpuiNavigationKit", "NavKit", "NavigationDomain"],
        core_methods: &[
            "navigation",
            "nav_link",
            "sidebar",
            "sidebar_item",
            "split_view",
            "detail",
        ],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "overlay",
        trait_name: "OverlayKit",
        aliases: &["GpuiOverlayKit", "OverlayDomain"],
        core_methods: &["modal", "popover_button", "split_button"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "menus",
        trait_name: "MenusKit",
        aliases: &["GpuiMenusKit", "MenuKit", "MenusDomain"],
        core_methods: &["menu", "menu_item", "context_menu", "control_group"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "search",
        trait_name: "SearchKit",
        aliases: &["GpuiSearchKit", "SearchDomain"],
        core_methods: &["search", "search_item", "toolbar"],
        interactive_methods: &["search"],
    },
    GpuiKitDomainSpec {
        id: "table",
        trait_name: "TableKit",
        aliases: &["GpuiTableKit", "TableDomain"],
        core_methods: &["table"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "form",
        trait_name: "FormKit",
        aliases: &["GpuiFormKit", "FormDomain"],
        core_methods: &["form", "section"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "behaviors",
        trait_name: "BehaviorsKit",
        aliases: &["GpuiBehaviorsKit", "BehaviorKit", "BehaviorsDomain"],
        core_methods: &[
            "slider",
            "color_picker",
            "shortcut_input",
            "toast",
            "window_drag_area",
        ],
        interactive_methods: &["slider", "color_picker", "shortcut_input"],
    },
    GpuiKitDomainSpec {
        id: "extra",
        trait_name: "ExtraKit",
        aliases: &["GpuiExtraKit", "ExtrasKit", "ExtraDomain"],
        core_methods: &[
            "tooltip",
            "badge",
            "banner",
            "alert",
            "avatar",
            "disclosure",
            "empty_state",
            "number_input",
            "date_picker",
            "time_picker",
            "tree_view",
            "split_pane",
            "reorderable",
            "bottom_sheet",
            "refreshable",
        ],
        interactive_methods: &["number_input", "date_picker", "time_picker"],
    },
    GpuiKitDomainSpec {
        id: "chrome",
        trait_name: "ChromeKit",
        aliases: &["GpuiChromeKit", "WindowChromeKit", "ChromeDomain"],
        core_methods: &["title_bar", "window_chrome", "header", "window_controls"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "icons",
        trait_name: "IconsKit",
        aliases: &["GpuiIconsKit", "IconKit", "IconsDomain"],
        core_methods: &["icon", "asset_source", "icon_path"],
        interactive_methods: &[],
    },
    GpuiKitDomainSpec {
        id: "misc",
        trait_name: "MiscKit",
        aliases: &["GpuiMiscKit", "SkeletonKit", "MiscDomain"],
        core_methods: &["skeleton", "query", "scroll_view", "marquee"],
        interactive_methods: &[],
    },
];

/// Look up a domain specification by domain id, trait name, or alias (case-insensitive).
pub fn find_gpui_kit_domain(name: &str) -> Option<&'static GpuiKitDomainSpec> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    GPUI_KIT_DOMAINS.iter().find(|domain| {
        domain.id.eq_ignore_ascii_case(trimmed)
            || domain.trait_name.eq_ignore_ascii_case(trimmed)
            || domain
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(trimmed))
            || lower == format!("{}kit", domain.id)
    })
}

/// Built-in fallback table of `*Props` structs and their public fields from `bern-gpui`.
pub const BUILTIN_PROPS_FIELDS: &[(&str, &[&str])] = &[
    (
        "ButtonProps",
        &[
            "double_tap",
            "label",
            "icon",
            "prominence",
            "role",
            "enabled",
            "shape",
            "height",
            "style",
            "pick",
            "paste",
            "shortcut",
            "cursor",
            "window_drag",
            "repeat",
            "repeat_delay",
            "repeat_interval",
        ],
    ),
    (
        "IconButtonProps",
        &[
            "label",
            "prominence",
            "color",
            "enabled",
            "height",
            "size",
            "style",
            "pick",
            "paste",
            "shortcut",
            "icon_progress",
            "badge_icon",
            "badge_visible",
            "repeat",
            "repeat_delay",
            "repeat_interval",
        ],
    ),
    (
        "SwitchProps",
        &[
            "style",
            "label_hidden",
            "icon",
            "shape",
            "height",
            "look",
            "shortcut",
        ],
    ),
    (
        "InputProps",
        &[
            "label",
            "label_hidden",
            "prompt",
            "kind",
            "clear_on_submit",
            "clear_key",
            "height",
            "font_size",
            "bare",
            "auto_focus",
        ],
    ),
    (
        "SliderProps",
        &[
            "tint",
            "min",
            "max",
            "step",
            "continuous",
            "label_hidden",
            "min_icon",
            "max_icon",
            "hover",
            "vertical",
        ],
    ),
    (
        "ColorPickerProps",
        &["label_hidden", "width", "height", "corner"],
    ),
    (
        "ShortcutProps",
        &["key", "enabled", "quiet", "hold", "hold_after"],
    ),
    (
        "ShortcutInputProps",
        &["label", "label_hidden", "prompt", "empty", "enabled"],
    ),
    (
        "TextProps",
        &[
            "style",
            "emphasis",
            "lines",
            "size",
            "color",
            "line_height",
            "markdown",
            "mark",
            "bold",
            "ruby",
            "selectable",
            "lit",
            "lit_path",
            "lit_clock",
            "lit_since",
            "effect",
            "font_family",
            "align",
            "streaming",
            "stream_key",
        ],
    ),
    (
        "TooltipProps",
        &["content", "keys", "placement", "detail", "detail_delay"],
    ),
    (
        "BannerProps",
        &[
            "id",
            "severity",
            "title",
            "content",
            "icon",
            "dismiss_label",
        ],
    ),
    (
        "NumberInputProps",
        &[
            "label",
            "label_hidden",
            "min",
            "max",
            "step",
            "precision",
            "enabled",
        ],
    ),
    (
        "DatePickerProps",
        &["label", "label_hidden", "min", "max", "enabled"],
    ),
    (
        "TimePickerProps",
        &["label", "label_hidden", "min", "max", "step", "enabled"],
    ),
    (
        "AvatarProps",
        &["label", "resource", "url", "size", "rounded"],
    ),
    (
        "TreeViewProps",
        &[
            "label",
            "key_field",
            "parent_field",
            "selection",
            "expanded",
        ],
    ),
    (
        "SplitPaneProps",
        &["id", "vertical", "ratio", "min_first", "min_second"],
    ),
    (
        "ReorderableProps",
        &["label", "key_field", "from", "to", "move_buttons"],
    ),
    ("BottomSheetProps", &["detents", "drag_indicator"]),
    (
        "FormProps",
        &["gap", "row_height", "padding_x", "padding_y", "style"],
    ),
    ("SectionProps", &["plain", "padding_x", "padding_y"]),
    (
        "SwipeProps",
        &[
            "min",
            "max",
            "horizontal",
            "distance",
            "track",
            "continuous",
            "active",
        ],
    ),
    (
        "GridProps",
        &[
            "min_width",
            "gap",
            "row_gap",
            "pad",
            "cell_ratio",
            "cell_extra",
            "align",
        ],
    ),
    ("PreviewProps", &["item_height", "gap", "more_height"]),
    (
        "AccordionProps",
        &[
            "id",
            "motion",
            "selected",
            "collapsed_width",
            "height",
            "gap",
            "corner",
        ],
    ),
    (
        "MarqueeProps",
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
        "VideoProps",
        &["player", "source", "label", "fit", "corner", "controls"],
    ),
    (
        "MenuProps",
        &[
            "icon",
            "icon_only",
            "shape",
            "height",
            "hide_disabled",
            "bold",
            "placement",
        ],
    ),
    (
        "PopoverProps",
        &[
            "presented",
            "dark",
            "style",
            "plain",
            "size",
            "shape",
            "height",
            "placement",
            "shortcut",
        ],
    ),
    (
        "ModalProps",
        &["width", "height", "cover_compact", "pose", "dismiss"],
    ),
    (
        "SplitProps",
        &["icon", "shape", "height", "more_label", "shortcut"],
    ),
    ("QueryProps", &["loading", "failed", "empty", "icon"]),
    (
        "ScrollProps",
        &[
            "horizontal",
            "snap",
            "position",
            "open_at",
            "open_center",
            "arrival",
            "anchor",
            "browsing",
            "page",
            "cross_wheel",
            "drag_scroll",
            "restore_key",
            "scroll_to",
            "scroll_key",
            "clip",
        ],
    ),
    (
        "SearchProps",
        &[
            "prompt",
            "panel_prompt",
            "palette",
            "icon_only",
            "width",
            "height",
            "font_size",
            "suggest",
            "shortcut",
            "auto_focus",
        ],
    ),
    (
        "SearchItemProps",
        &["label", "icon", "detail", "hint", "navigation", "pick"],
    ),
    (
        "SkeletonProps",
        &[
            "width",
            "height",
            "fraction",
            "max_width",
            "aspect",
            "corner",
            "shape",
            "base_opacity",
            "pulse",
        ],
    ),
    (
        "SvgProps",
        &[
            "element",
            "source",
            "label",
            "width",
            "height",
            "fit",
            "playing",
            "speed",
            "restart",
            "interactive",
        ],
    ),
    ("TableProps", &["label", "selection"]),
    (
        "WebPageProps",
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

/// Registry mapping `*Props` struct names to their public field names.
///
/// Starts from [`BUILTIN_PROPS_FIELDS`] and can be augmented or overridden by
/// dynamically parsing a live `bern-gpui/src` tree with `syn`.
#[derive(Clone, Debug, Default)]
pub struct PropsSchemaRegistry {
    structs: BTreeMap<String, Vec<String>>,
}

impl PropsSchemaRegistry {
    /// Construct a registry seeded with the built-in `*Props` field map.
    pub fn builtin() -> Self {
        let mut structs = BTreeMap::new();
        for (name, fields) in BUILTIN_PROPS_FIELDS {
            structs.insert(
                (*name).to_string(),
                fields.iter().map(|f| (*f).to_string()).collect(),
            );
        }
        Self { structs }
    }

    /// Parse all `.rs` files under `gpui_src_dir` with `syn` to discover
    /// `pub struct *Props` definitions and supplement/override the built-in table.
    pub fn load_from_bern_gpui_src(gpui_src_dir: &Path) -> Self {
        let mut registry = Self::builtin();
        registry.merge_from_dir(gpui_src_dir);
        registry
    }

    /// Recursively scan a directory of Rust source files for `pub struct *Props`.
    pub fn merge_from_dir(&mut self, dir: &Path) {
        let mut files = Vec::new();
        collect_rs_files(dir, &mut files);
        for path in files {
            if let Ok(source) = std::fs::read_to_string(&path)
                && let Ok(parsed) = syn::parse_file(&source)
            {
                self.collect_items(&parsed.items);
            }
        }
    }

    fn collect_items(&mut self, items: &[syn::Item]) {
        for item in items {
            match item {
                syn::Item::Struct(item_struct) => {
                    let name = item_struct.ident.to_string();
                    if name.ends_with("Props")
                        && matches!(item_struct.vis, syn::Visibility::Public(_))
                        && let syn::Fields::Named(named) = &item_struct.fields
                    {
                        let fields: Vec<String> = named
                            .named
                            .iter()
                            .filter(|field| matches!(field.vis, syn::Visibility::Public(_)))
                            .filter_map(|field| field.ident.as_ref().map(|id| id.to_string()))
                            .collect();
                        if !fields.is_empty() {
                            self.structs.insert(name, fields);
                        }
                    }
                }
                syn::Item::Mod(item_mod) => {
                    if let Some((_, nested)) = &item_mod.content {
                        self.collect_items(nested);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn fields_for(&self, struct_name: &str) -> Option<&[String]> {
        self.structs.get(struct_name).map(Vec::as_slice)
    }

    pub fn insert(&mut self, struct_name: impl Into<String>, fields: Vec<String>) {
        self.structs.insert(struct_name.into(), fields);
    }

    pub fn len(&self) -> usize {
        self.structs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.structs.is_empty()
    }
}

/// Recursively collect `.rs` files under `dir` using only `std::fs::read_dir`.
pub(crate) fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<std::path::PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name == "target" || name == "node_modules" {
            continue;
        }
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}
