//! Bern's intermediate representation.
//!
//! The IR states cross-platform semantics only: no DOM, SwiftUI, GTK or
//! WinUI types appear here. Every target module consumes the same
//! [`Application`] and decides privately how to realize it.

pub mod native;
pub mod skeleton;
pub mod spec;
pub mod style;

pub use skeleton::lower_skeletons;

use bern_protocol::{LocalizedText, ProtocolDescriptor, Type, TypeTable, Value};

mod corners;
mod television;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Version of the IR layout. Targets declare the range they consume.
pub const IR_VERSION: u32 = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Application {
    pub ir_version: u32,
    pub app: AppInfo,
    pub languages: Languages,
    pub theme: Theme,
    /// The engine protocol the UI binds to.
    pub protocol: ProtocolDescriptor,
    /// Protocol types merged with UI-only value types.
    pub types: TypeTable,
    pub sessions: Vec<SessionDef>,
    pub windows: WindowCatalog,
    /// Media players owned by the application, shared by every window.
    pub players: Vec<PlayerDef>,
    pub components: Vec<ComponentDef>,
    /// Every localized text with its stable resource key.
    pub texts: Vec<LocalizedText>,
    /// Files shipped with the application, sorted by name.
    pub resources: Vec<ResourceDef>,
    /// Layout breakpoints from `[layouts]`, when the application declares
    /// them.
    pub layouts: Option<LayoutConfig>,
    /// Feature contracts with the coverage the compiler proved.
    pub contracts: Vec<FeatureContract>,
    /// Style overrides and motion tokens from `style!`.
    #[serde(default)]
    pub style: style::StyleSheet,
    /// Co-located native UI implementation files referenced by `NativeView`
    /// elements, sorted by path.
    #[serde(default)]
    pub native_files: Vec<native::NativeFileDef>,
}

impl Application {
    /// The kinds of file the application opens: those of `[[app.opens]]`
    /// and of every `Drop` with `opens: true`, in components and in the
    /// content written directly in a window, each once, in a stable order.
    pub fn opened_kinds(&self) -> Vec<String> {
        let mut kinds = std::collections::BTreeSet::new();
        for opens in &self.app.opens {
            kinds.extend(opens.kinds().map(str::to_string));
        }
        self.walk(&mut |node, _| {
            if let Node::Element(element) = node
                && element.kind == "Drop"
                && element.keyword("opens") == Some("true")
            {
                for word in element.keyword("files").unwrap_or("any").split(' ') {
                    kinds.insert(word.to_string());
                }
            }
        });
        kinds.into_iter().collect()
    }

    /// The kinds of file the engine takes: those of `[[app.opens]]`,
    /// separated by spaces, each once. Hosts hand it what no `Drop` takes.
    pub fn engine_kinds(&self) -> String {
        let mut kinds: Vec<&str> = Vec::new();
        for opens in &self.app.opens {
            for kind in opens.kinds() {
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
        }
        kinds.join(" ")
    }

    /// Visit the nodes of every component and then of every window's
    /// content, depth first, each with the kind of the nearest element
    /// around it.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Node, Option<&'a str>)) {
        for component in &self.components {
            component.body.walk_in(None, visit);
        }
        for window in &self.windows.windows {
            window.content.walk_in(None, visit);
        }
    }

    pub fn component(&self, name: &str) -> Option<&ComponentDef> {
        self.components
            .iter()
            .find(|component| component.name == name)
    }

    /// Whether a component (including a chain of forwarding components)
    /// emits only a `Query` with a presentation condition. Layout applied at
    /// the call site must then wait for the query to emit its content.
    pub fn has_query_presentation_root<'a>(&'a self, mut node: &'a Node) -> bool {
        for _ in 0..=self.components.len() {
            match node {
                Node::Element(element) => return element.query_presentation().is_some(),
                Node::Component(reference) => match self.component(&reference.component) {
                    Some(component) => node = &component.body,
                    None => return false,
                },
                _ => return false,
            }
        }
        false
    }

    pub fn session(&self, name: &str) -> Option<&SessionDef> {
        self.sessions.iter().find(|session| session.name == name)
    }

    pub fn window(&self, id: &str) -> Option<&WindowDef> {
        self.windows.windows.iter().find(|window| window.id == id)
    }

    /// Whether any declaration plays media.
    pub fn uses_media(&self) -> bool {
        let mut uses = !self.players.is_empty();
        let mut visit = |node: &Node| {
            if let Node::Element(element) = node
                && element.kind == "Video"
            {
                uses = true;
            }
        };
        for component in &self.components {
            component.body.walk(&mut visit);
        }
        for window in &self.windows.windows {
            window.content.walk(&mut visit);
        }
        uses
    }

    /// Engine state fields read while rendering `window_id`, including
    /// through the components it places and the `WindowSet` properties.
    pub fn window_engine_fields(&self, window_id: &str) -> std::collections::BTreeSet<usize> {
        let mut fields = std::collections::BTreeSet::new();
        let collect_expr = |expr: &Expr, fields: &mut std::collections::BTreeSet<usize>| {
            expr.walk(&mut |sub| {
                if let ExprKind::Binding {
                    binding: Binding::Engine { field, .. },
                } = &sub.kind
                {
                    fields.insert(*field);
                }
            });
        };
        for expr in [
            &self.windows.accent,
            &self.windows.palette,
            &self.windows.dynamic_color,
            &self.windows.appearance,
            &self.windows.icon,
            &self.windows.font_family,
        ]
        .into_iter()
        .flatten()
        {
            collect_expr(expr, &mut fields);
        }
        let Some(window) = self.window(window_id) else {
            return fields;
        };
        for expr in [
            &window.immersive,
            &window.idle_enabled,
            &window.landscape,
            &window.keep_screen_on,
            &window.always_on_top,
            &window.hide_on_deactivate,
            &window.snap_to_edges,
            &window.backdrop,
            &window.appearance,
            &window.dynamic_height,
            &window.shown,
        ]
        .into_iter()
        .flatten()
        {
            collect_expr(expr, &mut fields);
        }
        if let Some(close) = &window.close {
            collect_expr(&close.when, &mut fields);
            if let Text::Dynamic { expr } = &close.message {
                collect_expr(expr, &mut fields);
            } else if let Text::Localized { args, .. } = &close.message {
                for (_, expr) in args {
                    collect_expr(expr, &mut fields);
                }
            }
        }
        fields.extend(window.content.engine_fields());
        if window_id == self.windows.primary
            && let Some(menu_bar) = &self.windows.menu_bar
        {
            fields.extend(Node::Element(menu_bar.clone()).engine_fields());
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = Vec::new();
        window.content.walk(&mut |node| {
            if let Node::Component(call) = node {
                pending.push(call.component.clone());
            }
        });
        while let Some(name) = pending.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if let Some(component) = self.component(&name) {
                fields.extend(component.body.engine_fields());
                component.body.walk(&mut |node| {
                    if let Node::Component(call) = node {
                        pending.push(call.component.clone());
                    }
                });
            }
        }
        fields
    }

    /// Whether this window's content tree (including reachable components)
    /// contains a `WindowDragArea`.
    pub fn window_has_drag_area(&self, window_id: &str) -> bool {
        let Some(window) = self.window(window_id) else {
            return false;
        };
        if window.has_drag_area() {
            return true;
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut pending = Vec::new();
        window.content.walk(&mut |node| {
            if let Node::Component(call) = node {
                pending.push(call.component.clone());
            }
        });
        while let Some(name) = pending.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            if let Some(component) = self.component(&name) {
                let mut found = false;
                component.body.walk(&mut |node| match node {
                    Node::Element(element) if element.kind == "WindowDragArea" => {
                        found = true;
                    }
                    Node::Component(call) => {
                        pending.push(call.component.clone());
                    }
                    _ => {}
                });
                if found {
                    return true;
                }
            }
        }
        false
    }
}

/// Breakpoints choosing between layout sizes, from `[layouts]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutConfig {
    /// Available width, in logical units, below which `compact` applies.
    pub compact_below: f64,
    /// Below which `medium` applies; without it there is no `medium`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medium_below: Option<f64>,
    /// Below which `expanded` applies, and `large` from it; without it
    /// there is no `large`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded_below: Option<f64>,
}

impl LayoutConfig {
    /// The size for an available width: every width maps to exactly one.
    pub fn size(&self, width: f64) -> LayoutSize {
        if width < self.compact_below {
            LayoutSize::Compact
        } else if self.medium_below.is_some_and(|below| width < below) {
            LayoutSize::Medium
        } else if self.expanded_below.is_none_or(|below| width < below) {
            LayoutSize::Expanded
        } else {
            LayoutSize::Large
        }
    }

    /// Whether the breakpoints give `size` a range of widths.
    pub fn has(&self, size: LayoutSize) -> bool {
        match size {
            LayoutSize::Compact | LayoutSize::Expanded | LayoutSize::Watch => true,
            LayoutSize::Medium => self.medium_below.is_some(),
            LayoutSize::Large => self.expanded_below.is_some(),
        }
    }
}

/// A layout size of `Adaptive`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutSize {
    Compact,
    Medium,
    Expanded,
    Large,
    /// A device layout, never selected from width breakpoints.
    Watch,
}

impl LayoutSize {
    /// Every size, narrowest first.
    pub const ALL: [LayoutSize; 4] = [
        LayoutSize::Compact,
        LayoutSize::Medium,
        LayoutSize::Expanded,
        LayoutSize::Large,
    ];

    /// Sizes every `Adaptive` gives a layout of its own, and feature
    /// contracts are checked in; the others borrow one.
    pub const REQUIRED: [LayoutSize; 2] = [LayoutSize::Compact, LayoutSize::Expanded];

    pub fn name(self) -> &'static str {
        match self {
            LayoutSize::Compact => "compact",
            LayoutSize::Medium => "medium",
            LayoutSize::Expanded => "expanded",
            LayoutSize::Large => "large",
            LayoutSize::Watch => "watch",
        }
    }

    /// The size whose layout this one shows when it has none of its own:
    /// the next larger declared size, else the next smaller.
    pub fn shown(self, declared: &[LayoutSize]) -> Option<LayoutSize> {
        if declared.contains(&self) {
            return Some(self);
        }
        let larger = Self::ALL.iter().copied().filter(|size| *size > self);
        let smaller = Self::ALL.iter().rev().copied().filter(|size| *size < self);
        larger.chain(smaller).find(|size| declared.contains(size))
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .chain([Self::Watch])
            .find(|size| size.name() == name)
    }
}

/// A `#[bern::features]` contract: what users can do within the scope of
/// one component, and how each feature is reached in each layout size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureContract {
    /// The features enum, for example `MediaFeature`.
    pub name: String,
    /// The component whose subtree is the contract's scope.
    pub component: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    pub features: Vec<FeatureDef>,
    pub source: SourceLocation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureDef {
    /// The variant, for example `Clip`.
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
    /// Command ids implementing the feature: protocol commands such as
    /// `showcase.feature`, or standard media commands such as `media.play`.
    pub commands: Vec<String>,
    /// Sizes the feature applies to.
    pub layouts: Vec<LayoutSize>,
    /// A manual guarantee for coverage that cannot be proven statically.
    pub guaranteed: Option<String>,
    pub exemptions: Vec<Exemption>,
    /// What the compiler proved, per applicable size.
    pub coverage: Vec<SizeCoverage>,
    pub source: SourceLocation,
}

/// A platform on which a feature need not be reachable, with the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Exemption {
    pub platform: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SizeCoverage {
    pub size: LayoutSize,
    pub coverage: Coverage,
}

/// Entries found for a feature in one size, by control target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Coverage {
    /// At least one entry is present whatever the state.
    Covered {
        entries: Vec<String>,
    },
    /// Entries exist only under conditions the framework cannot prove.
    Conditional {
        entries: Vec<String>,
    },
    Missing,
}

/// The outcome for one feature in one size on one platform.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum FeatureResult {
    Covered {
        entries: Vec<String>,
    },
    /// Only conditional entries, accepted by a manual guarantee; not proven.
    Guaranteed {
        entries: Vec<String>,
        reason: String,
    },
    /// Not reachable, and exempt on this platform.
    Exempt {
        reason: String,
    },
    Missing,
    /// Only conditional entries and no guarantee.
    Unproven {
        entries: Vec<String>,
    },
}

impl FeatureResult {
    /// Whether the result fails a strict build.
    pub fn is_error(&self) -> bool {
        matches!(
            self,
            FeatureResult::Missing | FeatureResult::Unproven { .. }
        )
    }
}

impl FeatureDef {
    /// The results on `platform`, per applicable size.
    pub fn results(&self, platform: &str) -> Vec<(LayoutSize, FeatureResult)> {
        let exemption = self
            .exemptions
            .iter()
            .find(|exemption| exemption.platform == platform);
        self.coverage
            .iter()
            .filter(|row| {
                (row.size == LayoutSize::Watch) == matches!(platform, "wearos" | "watchos")
            })
            .map(|SizeCoverage { size, coverage }| {
                let result = match (coverage, exemption, &self.guaranteed) {
                    (Coverage::Covered { entries }, _, _) => FeatureResult::Covered {
                        entries: entries.clone(),
                    },
                    (_, Some(exemption), _) => FeatureResult::Exempt {
                        reason: exemption.reason.clone(),
                    },
                    (Coverage::Conditional { entries }, None, Some(reason)) => {
                        FeatureResult::Guaranteed {
                            entries: entries.clone(),
                            reason: reason.clone(),
                        }
                    }
                    (Coverage::Conditional { entries }, None, None) => FeatureResult::Unproven {
                        entries: entries.clone(),
                    },
                    (Coverage::Missing, None, _) => FeatureResult::Missing,
                };
                (*size, result)
            })
            .collect()
    }
}

/// A file the application ships with its build, declared in the
/// `[resources]` table of `Bern.toml`. Engines resolve it by name at run
/// time; each target decides where it lives in the product. Neither the
/// contents nor a build machine path are part of the IR.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceDef {
    /// The file's `/`-separated path relative to `Bern.toml`, for example
    /// `media/aurora.mp4`.
    pub name: String,
    /// The `[resources]` entry that declared the file.
    pub declared: SourceLocation,
    /// How an SVG document shows as a picture of it, with no document
    /// engine; `None` for one that moves or runs, and for other files.
    #[serde(default)]
    pub picture: Option<SvgPicture>,
}

/// How an SVG document shows as a picture of it (`bern_svg::picture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SvgPicture {
    /// In its own colors.
    Still,
    /// In the color of the text around it, as a template.
    Tinted,
    /// In colors of its own for the light and for the dark appearance: a
    /// picture of each.
    Themed,
}

/// An application player from the `#[bern::players]` catalog. Its id is
/// the stable `player_id` every entry uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerDef {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub doc: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppInfo {
    pub id: String,
    pub bundle_id: String,
    pub name: LocalizedText,
    pub version: String,
    /// The application icon from `[app].icon`: a square PNG's
    /// `/`-separated path relative to `Bern.toml`. Without one, targets use
    /// the Bern logo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Platform name to the icon that platform uses instead, from
    /// `[app.icon]`: a square PNG, or a file or folder in the platform's own
    /// form, as a `/`-separated path relative to `Bern.toml`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub platform_icons: BTreeMap<String, String>,
    /// Optional dark-mode application icon from `[app.icon].dark` or
    /// `[app.icon.dark].default`: a square PNG relative to `Bern.toml`, used
    /// by targets whose native icon format does not carry light and dark
    /// appearances together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark_icon: Option<String>,
    /// Platform name to the dark-mode icon that platform uses instead, from
    /// `[app.icon.dark]`: a square PNG, or a file or folder in the platform's
    /// own form, as a `/`-separated path relative to `Bern.toml`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dark_platform_icons: BTreeMap<String, String>,
    /// Optional window title-bar icon from `[app.icon].titlebar`: a monochrome
    /// SVG (rendered in black on light title bars and white on dark title bars),
    /// a square PNG, or an `.ico` file relative to `Bern.toml`. Used by
    /// platforms that draw an application icon in the window title bar without
    /// altering the desktop, taskbar, or switcher application icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub titlebar_icon: Option<String>,
    /// Optional dark-mode window title-bar icon from `[app.icon.dark].titlebar`:
    /// overrides the dark-title-bar rendering of `[app.icon].titlebar`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark_titlebar_icon: Option<String>,
    /// Icons the application can switch to at run time, from
    /// `[app.alternate_icons.<name>]`: name to its entries, each as
    /// `[app.icon]` has them (`default` and platform names, `/`-separated
    /// paths relative to `Bern.toml`). `WindowSet(icon:)` chooses one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub alternate_icons: BTreeMap<String, BTreeMap<String, String>>,
    /// Who publishes the application, from `[app].publisher`: shown by
    /// installers and package managers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// `[app].files_folder`: on iOS the application's Documents folder shows
    /// in the Files app, for files the user puts there for it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub files_folder: bool,
    /// `[app].cleartext_http`: the system's network stack may reach `http`
    /// addresses, which Apple's platforms and Android refuse by default, so
    /// `Image(source:)` shows them there too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cleartext_http: bool,
    /// `[app].background_audio`: the application's own audio plays on
    /// behind the lock screen and in the background (iOS's audio background
    /// mode).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub background_audio: bool,
    /// `[app].overlays`: the application draws text over other apps
    /// (`bern::overlay`), which Android asks the user to allow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overlays: bool,
    /// `[app].photos`: the application saves pictures or videos to the user's
    /// photo library (`bern::platform::save_image`, `bern::platform::save_video`),
    /// which iOS asks the user to allow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub photos: bool,
    /// `[app].local_network`: the application discovers or connects to devices
    /// on the local network, which iOS asks the user to allow.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub local_network: bool,
    /// `[[app.opens]]`: the files the system may open the application with,
    /// and what file managers show for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opens: Vec<OpensDef>,
}

/// One `[[app.opens]]`: files the system may open the application with.
/// They reach the engine through `bern::files::take_opened`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpensDef {
    /// The kinds, as `files:` of a control takes them, separated by spaces.
    pub files: String,
    /// What the context menu of a file manager shows for these files, by
    /// language; empty without an item there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub menu: BTreeMap<String, String>,
}

impl OpensDef {
    /// The kinds, one by one.
    pub fn kinds(&self) -> impl Iterator<Item = &str> {
        self.files.split(' ')
    }

    /// The text of the menu item in `language`, else in `default`; `None`
    /// without an item.
    pub fn menu_text(&self, language: &str, default: &str) -> Option<&str> {
        self.menu
            .get(language)
            .or_else(|| self.menu.get(default))
            .map(String::as_str)
    }

    /// The file extensions of the kinds, without their dots, each once.
    pub fn extensions(&self) -> Vec<&str> {
        let mut extensions = Vec::new();
        for kind in self.kinds() {
            let named = match kind.strip_prefix('.') {
                Some(ext) => vec![ext],
                None => spec::file_kind_extensions(kind).to_vec(),
            };
            for ext in named {
                if !extensions.contains(&ext) {
                    extensions.push(ext);
                }
            }
        }
        extensions
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Languages {
    pub supported: Vec<String>,
    pub default: String,
    pub strict: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Srgb {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Srgb {
    pub fn parse(hex: &str) -> Option<Self> {
        let hex = hex.strip_prefix('#')?;
        if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |index: usize| u8::from_str_radix(&hex[index..index + 2], 16).ok();
        Some(Self {
            red: byte(0)?,
            green: byte(2)?,
            blue: byte(4)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub mode: ThemeMode,
    /// Optional brand color. Native targets map it to their accent color
    /// interface; algorithm targets seed the Bern palette with it.
    pub brand_seed: Option<Srgb>,
    /// Follow the system's dynamic color seed when available.
    #[serde(default)]
    pub dynamic_color: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionFieldDef {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: Type,
    pub initial: Value,
}

/// Typed drafts owned by a UI session, one instance per hosting window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionDef {
    pub name: String,
    pub fields: Vec<SessionFieldDef>,
}

impl SessionDef {
    pub fn field_index(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|field| field.name == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowInitial {
    Open,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    /// Native where the target has system windows, otherwise the host's
    /// virtual presentation (on the web: the page, or a dialog).
    Auto,
    /// The host's in-app presentation, even where native windows exist.
    Virtual,
    /// A draggable, resizable window: a native window, or a floating panel
    /// inside the page.
    Floating,
    NativeRequired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowRole {
    Standard,
    /// Application preferences window.
    Settings,
    /// A modal window over the primary window, such as a first-run flow:
    /// a sheet where the platform has them.
    Dialog,
    /// A compact floating utility window that stays above other windows.
    Utility,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowDef {
    pub id: String,
    pub title: LocalizedText,
    pub initial: WindowInitial,
    pub presentation: Presentation,
    pub role: WindowRole,
    /// Name of a `bern::overlay` this utility window anchors beside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<String>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<f64>,
    #[serde(default)]
    pub resizable: WindowResizable,
    pub content: Node,
    /// Session state types instantiated for each instance of this window.
    pub sessions: Vec<String>,
    /// Declared close check, run whenever closing is requested.
    pub close: Option<CloseCheck>,
    /// Whether content extends under a transparent title bar, or the window
    /// has no system title bar at all.
    #[serde(default)]
    pub chrome: WindowChrome,
    /// While true, keeps this window floating above regular windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always_on_top: Option<Expr>,
    /// While true, hides this window when the application or window loses focus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_on_deactivate: Option<Expr>,
    /// While true, borderless floating windows magnetically snap to screen and taskbar edges when dragged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snap_to_edges: Option<Expr>,
    /// Hide this window from the taskbar and window switchers.
    #[serde(default, skip_serializing_if = "is_false")]
    pub skip_taskbar: bool,
    /// Whether this window supports multiple runtime instances keyed by string.
    #[serde(default, skip_serializing_if = "is_false")]
    pub multi: bool,
    /// Dynamic window backdrop (`"default"`/`""`, `"solid"`, `"acrylic"`,
    /// `"material"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Expr>,
    /// Dynamic window appearance (`"system"`/`""`, `"light"`, `"dark"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Expr>,
    /// Reactive window height in logical units (`height: <expr>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_height: Option<Expr>,
    /// Automatically persist and restore window position and width.
    #[serde(default, skip_serializing_if = "is_false")]
    pub persist_frame: bool,
    /// Seconds to wait after pointer leaves before `window.hovered` turns false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover_leave_delay: Option<f64>,
    /// Host window id this attached window anchors to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach_to: Option<String>,
    /// Edge of the host window this attached window anchors to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach_edge: Option<AttachEdge>,
    /// Gap in logical units between the host window and this attached window.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attach_gap: f64,
    /// Horizontal inset in logical units on both sides relative to the host window.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub attach_inset: f64,
    /// Let pointer clicks pass through this window.
    #[serde(default, skip_serializing_if = "is_false")]
    pub pass_through: bool,
    /// Show this window without stealing foreground focus.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_activate: bool,
    /// Reactive visibility of an attached window while its host is open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<Expr>,
    /// While true, the window hides its title bar and toolbar (and on
    /// touch platforms the status bar), and the pointer once it rests.
    #[serde(default)]
    pub immersive: Option<Expr>,
    /// Seconds without input after which `window.idle` turns true.
    #[serde(default)]
    pub idle_after: Option<f64>,
    /// Pause the idle timer while interacting with persistent controls.
    #[serde(default)]
    pub idle_enabled: Option<Expr>,
    /// On a phone, the window stands in landscape while this is true and
    /// in portrait otherwise; elsewhere it follows the device.
    #[serde(default)]
    pub landscape: Option<Expr>,
    /// While true and the window is active and visible, inhibit the system's
    /// automatic screen dimming and idle sleep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_screen_on: Option<Expr>,
}

impl WindowDef {
    /// Recursively checks whether `self.content` contains a `WindowDragArea`
    /// element.
    pub fn has_drag_area(&self) -> bool {
        let mut found = false;
        self.content.walk(&mut |node| {
            if let Node::Element(element) = node
                && element.kind == "WindowDragArea"
            {
                found = true;
            }
        });
        found
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowChrome {
    /// The platform's title bar.
    #[default]
    Standard,
    /// Content under a transparent title bar, the system window controls
    /// over it.
    Unified,
    /// No system title bar or window buttons, keeping native corners and
    /// shadow with background dragging.
    Borderless,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowResizable {
    #[default]
    Both,
    Horizontal,
    Vertical,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachEdge {
    Top,
    Bottom,
}

/// The close check of a window. When `when` holds, closing waits for a
/// decision: Save (running `save`), Discard or Cancel. The expressions are
/// evaluated against the closing window's own session drafts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloseCheck {
    pub when: Expr,
    pub message: Text,
    /// Engine command a Save decision runs; closing waits for its result.
    pub save: Option<Action>,
}

/// Static window kinds declared by the root `WindowSet`. The first version
/// supports single-instance windows only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowCatalog {
    pub handle: String,
    pub primary: String,
    pub windows: Vec<WindowDef>,
    /// The accent every window shows: an enum whose variants name accents
    /// of `style!`.
    #[serde(default)]
    pub accent: Option<Expr>,
    /// Optional JSON map of semantic roles to light/dark #RRGGBB pairs.
    /// The application supplies a complete, contrast-checked palette.
    #[serde(default)]
    pub palette: Option<Expr>,
    /// Optional runtime toggle for following the system's dynamic accent
    /// color. When absent the compile-time `[theme].dynamic_color` stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dynamic_color: Option<Expr>,
    /// The appearance every window shows: an enum of `System`, `Light`
    /// and `Dark`.
    #[serde(default)]
    pub appearance: Option<Expr>,
    /// The application icon the system shows: an enum whose `Default`
    /// variant is `[app.icon]` and whose other variants name icons of
    /// `[app.alternate_icons]` (`DarkSkin` names `dark_skin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<Expr>,
    /// Optional default font family applied across windows (`""` keeps the
    /// platform default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<Expr>,
    /// The `MenuBar`: its `CommandMenu`s, their `CommandItem`s, dividers
    /// and submenus, whose drafts are the primary window's. Only a target
    /// with a system menu bar shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub menu_bar: Option<Element>,
    /// The `StatusItem`: the application's item in the system's status
    /// area and the `CommandItem`s, dividers and submenus of its menu, which
    /// run without a window. Only a target with a status area shows it; with
    /// it, closing the last window leaves the application running.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_item: Option<Element>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
    pub column: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParamKind {
    /// The typed engine client of the application protocol (its namespace)
    /// or of one of its modules.
    Client { namespace: String },
    /// The generated window handle.
    Windows,
    /// The application's player catalog.
    Players,
    /// A value of a schema type, read-only inside the component.
    Value {
        #[serde(rename = "type")]
        ty: Type,
    },
    /// Session state owned by the hosting window.
    Session { session: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParamDef {
    pub name: String,
    pub kind: ParamKind,
    /// `#[content]`: text the component shows as data, so callers pass
    /// data and never a literal.
    #[serde(default, skip_serializing_if = "is_false")]
    pub content: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    pub name: String,
    pub module: Vec<String>,
    pub params: Vec<ParamDef>,
    pub body: Node,
    pub source: SourceLocation,
    /// `#[component(cached)]`: backend may cache this component's subtree by
    /// state dependencies and invalidate it when those dependencies change.
    #[serde(default)]
    pub cached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinaryOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

/// Where a binding reads from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum Binding {
    /// Engine state field, then record field indices.
    Engine { field: usize, path: Vec<usize> },
    /// Session state of the hosting window.
    Session {
        session: String,
        field: usize,
        path: Vec<usize>,
    },
    /// Template variable, pattern binding or component parameter, with the
    /// type of the variable itself so record paths can be resolved.
    Local {
        name: String,
        path: Vec<usize>,
        root: Type,
    },
    /// UI state of the hosting window, such as `window.idle` or `window.hovered`.
    Window { field: String },
    /// Playback state of an application player, such as
    /// `players.preview.position`: one of [`PLAYER_FIELDS`], which the
    /// frontend reads from its own media state.
    Player { player: String, field: String },
}

/// The fields of a player a declaration reads, and their types, derived
/// from the player state the media hub reports:
///
/// - `position`, `duration`: seconds; `duration` is 0 while unknown.
/// - `progress`: `position` over `duration`, from 0 to 1; 0 while the
///   duration is unknown.
/// - `position_ms`, `duration_ms`: milliseconds, as the hub reports them;
///   `duration_ms` is `None` while unknown.
/// - `playing`, `paused`, `buffering` (loading or buffering), `ended`,
///   `failed`: the phase.
/// - `seekable`, `volume` (0 to 1), `muted`.
pub const PLAYER_FIELDS: &[&str] = &[
    "position",
    "duration",
    "progress",
    "position_ms",
    "duration_ms",
    "playing",
    "paused",
    "buffering",
    "ended",
    "failed",
    "seekable",
    "volume",
    "muted",
];

/// The type of a player field of [`PLAYER_FIELDS`].
pub fn player_field_type(field: &str) -> Option<Type> {
    Some(match field {
        "position" | "duration" | "progress" | "volume" => Type::Float,
        "position_ms" => Type::Int,
        "duration_ms" => Type::optional(Type::Int),
        "playing" | "paused" | "buffering" | "ended" | "failed" | "seekable" | "muted" => {
            Type::Bool
        }
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ExprKind {
    Literal {
        value: Value,
    },
    Binding {
        binding: Binding,
    },
    Variant {
        variant: u32,
        fields: Vec<Expr>,
    },
    Not {
        expr: Box<Expr>,
    },
    Neg {
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// One of two values of the expression's type.
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        otherwise: Box<Expr>,
    },
    /// A named corner radius of `style!` (`corner { card: 22 }`), a float.
    /// `radius` is its value on every platform; [`Application::on_platform`]
    /// puts the platform's value in its place before a target generates.
    Corner {
        name: String,
        radius: f64,
    },
}

/// A type-checked restricted expression.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expr {
    pub kind: ExprKind,
    #[serde(rename = "type")]
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Text {
    /// Declared translations, with typed interpolation arguments.
    Localized {
        text: LocalizedText,
        args: Vec<(String, Expr)>,
    },
    /// Runtime data such as user input or media titles.
    Dynamic { expr: Expr },
}

/// A writable session field bound to a control.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldRef {
    pub session: String,
    pub field: usize,
    #[serde(rename = "type")]
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Prop {
    Keyword {
        value: String,
    },
    Number {
        value: f64,
    },
    Icon {
        name: String,
    },
    /// A declared resource, by its name in `[resources]`.
    Resource {
        name: String,
    },
    /// A co-located native UI implementation file referenced by a `NativeView`,
    /// normalized to a `/`-separated path relative to the project directory.
    NativeFile {
        path: String,
    },
    Text {
        text: Text,
    },
    Expr {
        expr: Expr,
    },
    Field {
        field: FieldRef,
    },
    Window {
        id: String,
    },
    TypeName {
        name: String,
    },
    Key {
        field: usize,
        name: String,
    },
    Id {
        value: String,
    },
    /// An application player.
    Player {
        id: String,
    },
    /// A typed query call whose result feeds the element's template.
    Query {
        query: QueryBinding,
    },
    /// The feature of the enclosing contract an entry reaches.
    Feature {
        contract: String,
        feature: String,
    },
}

/// A query of the engine catalog bound with its arguments. The arguments
/// are restricted expressions; when their values change, the target asks
/// again under a new parameter version and shows only the current answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueryBinding {
    /// Catalog index of the query in the protocol.
    pub query: usize,
    pub args: Vec<Expr>,
    /// The query's declared result.
    pub result: Type,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowOp {
    ToggleFullscreen,
    Open,
    Close,
    Activate,
}

/// A standard media command on an application player.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaOp {
    Open,
    Play,
    Pause,
    Seek,
    SetVolume,
    SetMuted,
}

impl MediaOp {
    pub const ALL: [MediaOp; 6] = [
        MediaOp::Open,
        MediaOp::Play,
        MediaOp::Pause,
        MediaOp::Seek,
        MediaOp::SetVolume,
        MediaOp::SetMuted,
    ];

    /// Method name in declarations, for example `open`.
    pub fn method(self) -> &'static str {
        match self {
            MediaOp::Open => "open",
            MediaOp::Play => "play",
            MediaOp::Pause => "pause",
            MediaOp::Seek => "seek",
            MediaOp::SetVolume => "set_volume",
            MediaOp::SetMuted => "set_muted",
        }
    }

    /// Command id in the media catalog, for example `media.open`.
    pub fn command(self) -> &'static str {
        match self {
            MediaOp::Open => "media.open",
            MediaOp::Play => "media.play",
            MediaOp::Pause => "media.pause",
            MediaOp::Seek => "media.seek",
            MediaOp::SetVolume => "media.set_volume",
            MediaOp::SetMuted => "media.set_muted",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Engine command by catalog index with positional arguments.
    Engine { command: usize, args: Vec<Expr> },
    /// Generated window session command.
    Window {
        op: WindowOp,
        window: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<Expr>,
    },
    /// Standard media command on an application player; the player id is
    /// the first parameter, `args` the rest.
    Media {
        player: String,
        op: MediaOp,
        args: Vec<Expr>,
    },
    /// A change of a session draft: interface state such as an open panel
    /// or a step of a flow, not engine state.
    Session { field: FieldRef, op: SessionOp },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SessionOp {
    /// `draft.field.set(value)`.
    Set { value: Expr },
    /// `draft.field.toggle()` on a `bool`.
    Toggle,
    /// `draft.field.push_str(text)` on a `String`: the text after it, as
    /// a key of an on-screen keyboard types.
    PushStr { value: Expr },
    /// `draft.field.pop()` on a `String`: without its last character, as
    /// a keyboard's delete.
    Pop,
    /// `draft.field.add(delta)` on an `i64`: adds `delta` to the integer
    /// field, such as stepping a counter or paging a scroll view.
    Add { delta: Expr },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub var: String,
    #[serde(rename = "type")]
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    /// Built-in component name from [`spec::COMPONENTS`].
    pub kind: String,
    /// Control identity for interactive components.
    pub id: Option<String>,
    /// Structural path inside the declaring component, stable for a build.
    pub path: String,
    pub props: BTreeMap<String, Prop>,
    pub template: Option<Template>,
    pub children: Vec<Node>,
    pub action: Option<Action>,
    pub source: SourceLocation,
    /// Compile-time projected skeleton subtree for `Query` (default loading)
    /// or elements carrying `skeleton: <bool>`, populated by [`lower_skeletons`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skeleton: Option<Vec<Node>>,
}

impl Element {
    pub fn prop(&self, name: &str) -> Option<&Prop> {
        self.props.get(name)
    }

    /// A mounted query owns its subscription independently of this optional
    /// presentation condition. This is not part of the query call or its key.
    pub fn query_presentation(&self) -> Option<&Expr> {
        (self.kind == "Query")
            .then(|| self.expr("presented"))
            .flatten()
    }

    /// A query's optional status header and its separate success template.
    /// Keeping the header node in `children` also keeps it visible to normal
    /// IR walks (translations, required capabilities, component references).
    pub fn query_children(&self) -> (Option<&[Node]>, &[Node]) {
        match self.children.split_first() {
            Some((Node::Element(header), body)) if header.kind == "QueryStatusHeader" => {
                (Some(&header.children), body)
            }
            _ => (None, &self.children),
        }
    }

    /// The items of its `ContextMenu`, dividers among them, if it has one.
    pub fn context_menu(&self) -> Option<Vec<&Element>> {
        self.children.iter().find_map(|node| match node {
            Node::Element(menu) if menu.kind == "ContextMenu" => Some(
                menu.children
                    .iter()
                    .filter_map(|node| match node {
                        Node::Element(item) => Some(item),
                        _ => None,
                    })
                    .collect(),
            ),
            _ => None,
        })
    }

    /// Whether it has visual content besides menus and event declarations.
    pub fn has_content(&self) -> bool {
        self.children
            .iter()
            .any(|node| !matches!(node, Node::Element(event) if event.kind == "OnCommit" || spec::POINTER_EVENTS.contains(&event.kind.as_str())))
    }

    /// Its pointer event declaration of `kind`, one of
    /// [`spec::POINTER_EVENTS`], if it has one.
    pub fn pointer_event(&self, kind: &str) -> Option<&Element> {
        self.children.iter().find_map(|node| match node {
            Node::Element(event) if event.kind == kind => Some(event),
            _ => None,
        })
    }

    /// Whether it declares any of [`spec::POINTER_EVENTS`].
    pub fn has_pointer_events(&self) -> bool {
        self.children.iter().any(
            |node| matches!(node, Node::Element(event) if spec::POINTER_EVENTS.contains(&event.kind.as_str())),
        )
    }

    /// Its visual children: the nodes besides menus and event declarations.
    pub fn content(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(|node| !matches!(node, Node::Element(event) if event.kind == "OnCommit" || spec::POINTER_EVENTS.contains(&event.kind.as_str())))
    }

    pub fn keyword(&self, name: &str) -> Option<&str> {
        match self.props.get(name) {
            Some(Prop::Keyword { value }) => Some(value),
            _ => None,
        }
    }

    pub fn window_id(&self, name: &str) -> Option<&str> {
        match self.props.get(name) {
            Some(Prop::Window { id }) => Some(id),
            _ => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<f64> {
        match self.props.get(name) {
            Some(Prop::Number { value }) => Some(*value),
            _ => None,
        }
    }

    pub fn text(&self, name: &str) -> Option<&Text> {
        match self.props.get(name) {
            Some(Prop::Text { text }) => Some(text),
            _ => None,
        }
    }

    pub fn icon(&self, name: &str) -> Option<&str> {
        match self.props.get(name) {
            Some(Prop::Icon { name }) => Some(name),
            _ => None,
        }
    }

    pub fn resource(&self, name: &str) -> Option<&str> {
        match self.props.get(name) {
            Some(Prop::Resource { name }) => Some(name),
            _ => None,
        }
    }

    /// What follows the element's action: with `submit: clear` on a
    /// `TextInput`, or `clears: draft.x` on a `Button`, the draft becomes
    /// empty, and the keyboard goes back to the window.
    pub fn clearing(&self) -> Option<Action> {
        let field = if self.keyword("submit") == Some("clear") {
            self.field("value")?
        } else {
            self.field("clears")?
        };
        Some(Action::Session {
            field: field.clone(),
            op: SessionOp::Set {
                value: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Text(String::new()),
                    },
                    ty: Type::Text,
                },
            },
        })
    }

    pub fn field(&self, name: &str) -> Option<&FieldRef> {
        match self.props.get(name) {
            Some(Prop::Field { field }) => Some(field),
            _ => None,
        }
    }

    pub fn expr(&self, name: &str) -> Option<&Expr> {
        match self.props.get(name) {
            Some(Prop::Expr { expr }) => Some(expr),
            _ => None,
        }
    }

    pub fn query(&self, name: &str) -> Option<&QueryBinding> {
        match self.props.get(name) {
            Some(Prop::Query { query }) => Some(query),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ComponentArg {
    Client,
    Windows,
    Players,
    Value { expr: Expr },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentRef {
    pub component: String,
    pub args: Vec<(String, ComponentArg)>,
    pub source: SourceLocation,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IfNode {
    pub branches: Vec<(Expr, Vec<Node>)>,
    pub otherwise: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IfLetNode {
    pub var: String,
    pub value: Expr,
    #[serde(rename = "inner_type")]
    pub inner: Type,
    pub then: Vec<Node>,
    pub otherwise: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchBinding {
    pub name: String,
    pub field: usize,
    #[serde(rename = "type")]
    pub ty: Type,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchArm {
    /// `None` for the `_` arm.
    pub variant: Option<u32>,
    pub bindings: Vec<MatchBinding>,
    pub body: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatchNode {
    pub value: Expr,
    pub enum_name: String,
    pub arms: Vec<MatchArm>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node", rename_all = "snake_case")]
pub enum Node {
    Element(Element),
    Component(ComponentRef),
    If(IfNode),
    IfLet(IfLetNode),
    Match(MatchNode),
}

impl Node {
    /// Visit this node and all descendants, depth first.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Node)) {
        self.walk_in(None, &mut |node, _| visit(node));
    }

    /// Visit every element at or under this node, depth first, to change
    /// it.
    pub fn elements_mut(&mut self, visit: &mut impl FnMut(&mut Element)) {
        let children: Vec<&mut Node> = match self {
            Node::Element(element) => {
                visit(element);
                element
                    .children
                    .iter_mut()
                    .chain(element.skeleton.iter_mut().flatten())
                    .collect()
            }
            Node::Component(_) => Vec::new(),
            Node::If(node) => node
                .branches
                .iter_mut()
                .flat_map(|(_, body)| body.iter_mut())
                .chain(node.otherwise.iter_mut())
                .collect(),
            Node::IfLet(node) => node
                .then
                .iter_mut()
                .chain(node.otherwise.iter_mut())
                .collect(),
            Node::Match(node) => node
                .arms
                .iter_mut()
                .flat_map(|arm| arm.body.iter_mut())
                .collect(),
        };
        for child in children {
            child.elements_mut(visit);
        }
    }

    /// Visit this node and all descendants, depth first, each with the kind
    /// of the nearest element around it; `parent` is the one around this
    /// node.
    pub fn walk_in<'a>(
        &'a self,
        parent: Option<&'a str>,
        visit: &mut impl FnMut(&'a Node, Option<&'a str>),
    ) {
        visit(self, parent);
        let parent = match self {
            Node::Element(element) => Some(element.kind.as_str()),
            _ => parent,
        };
        match self {
            Node::Element(element) => {
                for child in &element.children {
                    child.walk_in(parent, visit);
                }
                if let Some(skeleton) = &element.skeleton {
                    for child in skeleton {
                        child.walk_in(parent, visit);
                    }
                }
            }
            Node::Component(_) => {}
            Node::If(node) => {
                for (_, body) in &node.branches {
                    for child in body {
                        child.walk_in(parent, visit);
                    }
                }
                for child in &node.otherwise {
                    child.walk_in(parent, visit);
                }
            }
            Node::IfLet(node) => {
                for child in node.then.iter().chain(&node.otherwise) {
                    child.walk_in(parent, visit);
                }
            }
            Node::Match(node) => {
                for arm in &node.arms {
                    for child in &arm.body {
                        child.walk_in(parent, visit);
                    }
                }
            }
        }
    }

    /// Engine state fields read directly inside this node tree while
    /// rendering (excluding imperative click/submit action arguments, except
    /// `Watch` whose action runs reactively).
    pub fn engine_fields(&self) -> std::collections::BTreeSet<usize> {
        let mut fields = std::collections::BTreeSet::new();
        let mut record = |expr: &Expr| {
            expr.walk(&mut |sub| {
                if let ExprKind::Binding {
                    binding: Binding::Engine { field, .. },
                } = &sub.kind
                {
                    fields.insert(*field);
                }
            });
        };
        self.walk(&mut |node| match node {
            Node::Element(element) => {
                for prop in element.props.values() {
                    match prop {
                        Prop::Expr { expr } => record(expr),
                        Prop::Text {
                            text: Text::Dynamic { expr },
                        } => record(expr),
                        Prop::Text {
                            text: Text::Localized { args, .. },
                        } => {
                            for (_, expr) in args {
                                record(expr);
                            }
                        }
                        Prop::Query { query } => {
                            for expr in &query.args {
                                record(expr);
                            }
                        }
                        _ => {}
                    }
                }
                if element.kind == "Watch"
                    && let Some(action) = &element.action
                {
                    match action {
                        Action::Engine { args, .. } | Action::Media { args, .. } => {
                            for expr in args {
                                record(expr);
                            }
                        }
                        Action::Session {
                            op:
                                SessionOp::Set { value }
                                | SessionOp::PushStr { value }
                                | SessionOp::Add { delta: value },
                            ..
                        } => record(value),
                        Action::Window { key: Some(key), .. } => record(key),
                        _ => {}
                    }
                }
            }
            Node::Component(call) => {
                for (_, arg) in &call.args {
                    if let ComponentArg::Value { expr } = arg {
                        record(expr);
                    }
                }
            }
            Node::If(node) => {
                for (expr, _) in &node.branches {
                    record(expr);
                }
            }
            Node::IfLet(node) => record(&node.value),
            Node::Match(node) => record(&node.value),
        });
        fields
    }
}

impl Expr {
    /// Visit this expression and every sub-expression.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Expr)) {
        visit(self);
        match &self.kind {
            ExprKind::Literal { .. } | ExprKind::Binding { .. } | ExprKind::Corner { .. } => {}
            ExprKind::Variant { fields, .. } => {
                for field in fields {
                    field.walk(visit);
                }
            }
            ExprKind::Not { expr } | ExprKind::Neg { expr } => expr.walk(visit),
            ExprKind::Binary { lhs, rhs, .. } => {
                lhs.walk(visit);
                rhs.walk(visit);
            }
            ExprKind::If {
                cond,
                then,
                otherwise,
            } => {
                cond.walk(visit);
                then.walk(visit);
                otherwise.walk(visit);
            }
        }
    }

    /// Session state types this expression reads.
    pub fn sessions(&self) -> Vec<String> {
        let mut sessions = Vec::new();
        self.walk(&mut |expr| {
            if let ExprKind::Binding {
                binding: Binding::Session { session, .. },
            } = &expr.kind
                && !sessions.contains(session)
            {
                sessions.push(session.clone());
            }
        });
        sessions
    }

    /// Whether this expression reads engine state.
    pub fn reads_engine(&self) -> bool {
        let mut reads = false;
        self.walk(&mut |expr| {
            if let ExprKind::Binding {
                binding: Binding::Engine { .. },
            } = &expr.kind
            {
                reads = true;
            }
        });
        reads
    }
}

impl Text {
    /// Expressions interpolated into this text.
    pub fn exprs(&self) -> Vec<&Expr> {
        match self {
            Text::Localized { args, .. } => args.iter().map(|(_, expr)| expr).collect(),
            Text::Dynamic { expr } => vec![expr],
        }
    }
}

impl CloseCheck {
    /// Every expression the check evaluates.
    pub fn exprs(&self) -> Vec<&Expr> {
        let mut exprs = vec![&self.when];
        exprs.extend(self.message.exprs());
        if let Some(Action::Engine { args, .. }) = &self.save {
            exprs.extend(args);
        }
        exprs
    }
}

pub use bern_protocol::label_key;

/// Version of the [`ComponentLibrary`] layout.
pub const LIBRARY_DESCRIPTOR_VERSION: u32 = 1;

/// Versioned description of a component library crate, generated from its
/// sources. Applications check it against their own configuration before
/// using its components: descriptor and IR versions, the crate version it
/// was generated from, and translations for every required language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentLibrary {
    pub descriptor_version: u32,
    pub ir_version: u32,
    /// Cargo package name of the library.
    pub package: String,
    /// Cargo package version the descriptor was generated from.
    pub version: String,
    /// Fingerprint of the library sources and configuration.
    pub source_fingerprint: String,
    pub languages: Vec<String>,
    pub types: TypeTable,
    pub components: Vec<ComponentDef>,
    pub texts: Vec<LocalizedText>,
}

/// Only a row with one spacer can lend it to its leading words. With
/// several spacers, each owns a share of the free room; folding one into
/// a label would change that share and break symmetric alignment.
/// Conditions are transparent, but repeated spacers cannot be folded.
pub fn can_fold_row_spacer(nodes: &[Node]) -> bool {
    fn count(node: &Node) -> usize {
        match node {
            Node::Element(element) if element.kind == "Spacer" => 1,
            Node::Element(element) if element.kind == "ForEach" => {
                if element.children.iter().any(|child| count(child) > 0) {
                    2
                } else {
                    0
                }
            }
            Node::If(node) => node
                .branches
                .iter()
                .flat_map(|(_, body)| body)
                .chain(&node.otherwise)
                .map(count)
                .sum(),
            Node::IfLet(node) => node.then.iter().chain(&node.otherwise).map(count).sum(),
            Node::Match(node) => node.arms.iter().flat_map(|arm| &arm.body).map(count).sum(),
            _ => 0,
        }
    }
    nodes.iter().map(count).sum::<usize>() == 1
}

/// Whether `node`, followed in a row by `next`, is the words that lead the
/// row: a text, a column standing at its leading edge, a spacer-free row of
/// words, or an exhaustive condition whose branches each show one such item,
/// before a spacer. It takes the spacer's room itself, so the controls after
/// it keep their width and the words wrap in what is left, as a list row's
/// label does.
pub fn leads_row(node: &Node, next: Option<&Node>) -> bool {
    is_leading_words(node) && matches!(next, Some(Node::Element(spacer)) if spacer.kind == "Spacer")
}

fn has_spacer(node: &Node) -> bool {
    match node {
        Node::Element(element) if element.kind == "Spacer" => true,
        Node::Element(element)
            if matches!(
                element.kind.as_str(),
                "Row" | "Column" | "Stack" | "ForEach"
            ) =>
        {
            element.children.iter().any(has_spacer)
        }
        Node::If(node) => node
            .branches
            .iter()
            .flat_map(|(_, body)| body)
            .chain(&node.otherwise)
            .any(has_spacer),
        Node::IfLet(node) => node.then.iter().chain(&node.otherwise).any(has_spacer),
        Node::Match(node) => node.arms.iter().flat_map(|arm| &arm.body).any(has_spacer),
        _ => false,
    }
}

fn contains_words(node: &Node) -> bool {
    match node {
        Node::Element(element) => match element.kind.as_str() {
            "Text" => true,
            "Label" => element.keyword("display") != Some("icon"),
            "Column" | "Row" | "Stack" | "ForEach" => element.children.iter().any(contains_words),
            _ => false,
        },
        Node::If(node) => node
            .branches
            .iter()
            .flat_map(|(_, body)| body)
            .chain(&node.otherwise)
            .any(contains_words),
        Node::IfLet(node) => node.then.iter().chain(&node.otherwise).any(contains_words),
        Node::Match(node) => node
            .arms
            .iter()
            .flat_map(|arm| &arm.body)
            .any(contains_words),
        Node::Component(_) => false,
    }
}

fn holds_only_words(node: &Node) -> bool {
    match node {
        Node::Element(element) => match element.kind.as_str() {
            "Text" | "Label" | "Image" => true,
            "Column" | "Row" | "Stack" | "ForEach" => element.children.iter().all(holds_only_words),
            _ => false,
        },
        Node::If(node) => node
            .branches
            .iter()
            .flat_map(|(_, body)| body)
            .chain(&node.otherwise)
            .all(holds_only_words),
        Node::IfLet(node) => node
            .then
            .iter()
            .chain(&node.otherwise)
            .all(holds_only_words),
        Node::Match(node) => node
            .arms
            .iter()
            .flat_map(|arm| &arm.body)
            .all(holds_only_words),
        Node::Component(_) => false,
    }
}

fn exhaustive_branches_lead_row(branches: &[&[Node]]) -> bool {
    !branches.is_empty()
        && branches
            .iter()
            .all(|body| matches!(body, [only] if is_leading_words(only)))
}

fn is_leading_words(node: &Node) -> bool {
    match node {
        Node::Element(element) if element.prop("width").is_none() => match element.kind.as_str() {
            "Text" => true,
            "Column" => matches!(element.keyword("align"), None | Some("leading")),
            "Row" => {
                !element.children.iter().any(has_spacer)
                    && element.children.iter().any(contains_words)
                    && element.children.iter().all(holds_only_words)
            }
            _ => false,
        },
        Node::If(node) => {
            let branches: Vec<&[Node]> = node
                .branches
                .iter()
                .map(|(_, body)| body.as_slice())
                .chain(std::iter::once(node.otherwise.as_slice()))
                .collect();
            exhaustive_branches_lead_row(&branches)
        }
        Node::IfLet(node) => {
            exhaustive_branches_lead_row(&[node.then.as_slice(), node.otherwise.as_slice()])
        }
        Node::Match(node) => {
            let branches: Vec<&[Node]> = node.arms.iter().map(|arm| arm.body.as_slice()).collect();
            exhaustive_branches_lead_row(&branches)
        }
        _ => false,
    }
}

/// The `ForEach` of a row that, standing in a horizontal scroll view, builds
/// only the items near what is in sight: a row marked `lazy: true` by
/// [`lower_lists`], without `reflow`, whose visual content is a single keyed
/// `ForEach` without `Spacer`.
pub fn lazy_row_items(row: &Element) -> Option<&Element> {
    if row.keyword("lazy") != Some("true") {
        return None;
    }
    keyed_for_each_without_spacer(row)
}

fn keyed_for_each_without_spacer(row: &Element) -> Option<&Element> {
    if row.kind != "Row" || row.prop("reflow").is_some() {
        return None;
    }
    let mut content = row.content();
    match (content.next(), content.next()) {
        (Some(Node::Element(each)), None)
            if each.kind == "ForEach"
                && each.template.is_some()
                && each.expr("items").is_some()
                && matches!(each.prop("key"), Some(Prop::Key { .. }))
                && !nodes_have_direct_spacer(&each.children) =>
        {
            Some(each)
        }
        _ => None,
    }
}

fn nodes_have_direct_spacer(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) if element.kind == "Spacer" => true,
        Node::If(node) => {
            node.branches
                .iter()
                .any(|(_, body)| nodes_have_direct_spacer(body))
                || nodes_have_direct_spacer(&node.otherwise)
        }
        Node::IfLet(node) => {
            nodes_have_direct_spacer(&node.then) || nodes_have_direct_spacer(&node.otherwise)
        }
        Node::Match(node) => node
            .arms
            .iter()
            .any(|arm| nodes_have_direct_spacer(&arm.body)),
        _ => false,
    })
}

/// The `ForEach` of a grid that, standing in a vertical scroll view, builds
/// only the rows near what is in sight: a grid whose one child is a keyed
/// `ForEach`, not laid out as masonry. Every target builds such a grid
/// lazily; anywhere else it builds all its rows.
pub fn lazy_grid_items(grid: &Element) -> Option<&Element> {
    if grid.kind != "Grid" || grid.keyword("masonry") == Some("true") {
        return None;
    }
    let mut content = grid.content();
    match (content.next(), content.next()) {
        (Some(Node::Element(each)), None)
            if each.kind == "ForEach"
                && each.template.is_some()
                && each.expr("items").is_some()
                && matches!(each.prop("key"), Some(Prop::Key { .. })) =>
        {
            Some(each)
        }
        _ => None,
    }
}

/// The `align` a list lowered by [`lower_lists`] keeps: how its rows
/// stand across it, as in the column it came from.
pub fn lowered_list_align(grid: &Element) -> Option<&str> {
    (grid.kind == "Grid")
        .then(|| grid.keyword("align"))
        .flatten()
}

/// Whether `nodes`, the children of a column, hold a list lowered by
/// [`lower_lists`], directly or in their conditions.
pub fn holds_lowered_list(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Element(element) => lowered_list_align(element).is_some(),
        Node::If(node) => {
            node.branches
                .iter()
                .any(|(_, body)| holds_lowered_list(body))
                || holds_lowered_list(&node.otherwise)
        }
        Node::IfLet(node) => holds_lowered_list(&node.then) || holds_lowered_list(&node.otherwise),
        Node::Match(node) => node.arms.iter().any(|arm| holds_lowered_list(&arm.body)),
        Node::Component(_) => false,
    })
}

/// A list in a vertical scroll view builds only the rows near what is in
/// sight: a keyed `ForEach` among the children of a `Column` there (through
/// conditions) becomes a one-column grid of its rows, which every target
/// builds lazily (see [`lazy_grid_items`]). The grid keeps the column's
/// look: `align` says how the rows stand across it, `row_gap` is the
/// column's `gap` (absent when the column has none, for the target's own),
/// it staggers as the column does, and with no rows it takes no place. A
/// component counts as in a scroll view when every place that shows it is.
/// Columns that `reflow` keep building all their rows, since their rows
/// slide among each other.
pub fn lower_lists(app: &mut Application) {
    let mut windows: Vec<&mut Node> = app
        .windows
        .windows
        .iter_mut()
        .map(|window| &mut window.content)
        .collect();
    let mut components: Vec<(&str, &mut Node)> = app
        .components
        .iter_mut()
        .map(|component| (component.name.as_str(), &mut component.body))
        .collect();
    lower_bodies(&mut windows, &mut components);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScrollAxis {
    None,
    Vertical,
    Horizontal,
}

/// [`lower_lists`] over the contents of the windows and the bodies of the
/// components, by name.
fn lower_bodies(windows: &mut [&mut Node], components: &mut [(&str, &mut Node)]) {
    // Which scroll axis (if any) each component is uniformly shown inside,
    // found by going over the tree until nothing changes. `None` in the map
    // value means not yet reached from any concrete call site.
    let mut axes: BTreeMap<String, Option<ScrollAxis>> = components
        .iter()
        .map(|(name, _)| (name.to_string(), None))
        .collect();
    loop {
        let mut calls: BTreeMap<String, ScrollAxis> = BTreeMap::new();
        let mut note = |name: &str, incoming: Option<ScrollAxis>| {
            let Some(incoming) = incoming else {
                return;
            };
            calls
                .entry(name.to_string())
                .and_modify(|existing| {
                    if *existing != incoming {
                        *existing = ScrollAxis::None;
                    }
                })
                .or_insert(incoming);
        };
        for window in windows.iter() {
            calls_in(window, Some(ScrollAxis::None), &mut note);
        }
        for (name, body) in components.iter() {
            calls_in(body, axes[*name], &mut note);
        }
        let next: BTreeMap<String, Option<ScrollAxis>> = axes
            .keys()
            .map(|name| {
                (
                    name.clone(),
                    Some(calls.get(name).copied().unwrap_or(ScrollAxis::None)),
                )
            })
            .collect();
        if next == axes {
            break;
        }
        axes = next;
    }
    for window in windows.iter_mut() {
        lower_in(window, ScrollAxis::None);
    }
    for (name, body) in components.iter_mut() {
        lower_in(body, axes[*name].unwrap_or(ScrollAxis::None));
    }
}

/// The scroll axis of what `element` contains, given the enclosing `axis`.
fn scroll_axis(element: &Element, axis: Option<ScrollAxis>) -> Option<ScrollAxis> {
    match element.kind.as_str() {
        "ScrollView" => Some(if element.keyword("axis") == Some("horizontal") {
            ScrollAxis::Horizontal
        } else {
            ScrollAxis::Vertical
        }),
        // A layer or page of its own, shown apart from the scroll view.
        "Modal" | "Alert" | "PopoverButton" | "Menu" | "ContextMenu" | "Toolbar" | "SplitView"
        | "Sidebar" | "Detail" | "DetailFooter" | "Tabs" | "Tab" | "TabAccessory"
        | "Navigation" | "Destination" | "Window" | "WindowSet" | "Form" | "Table" => {
            Some(ScrollAxis::None)
        }
        _ => axis,
    }
}

fn calls_in(
    node: &Node,
    axis: Option<ScrollAxis>,
    note: &mut impl FnMut(&str, Option<ScrollAxis>),
) {
    match node {
        Node::Element(element) => {
            let inside = scroll_axis(element, axis);
            for child in &element.children {
                calls_in(child, inside, note);
            }
        }
        Node::Component(call) => note(&call.component, axis),
        Node::If(node) => {
            for (_, body) in &node.branches {
                body.iter().for_each(|child| calls_in(child, axis, note));
            }
            node.otherwise
                .iter()
                .for_each(|child| calls_in(child, axis, note));
        }
        Node::IfLet(node) => {
            node.then
                .iter()
                .chain(&node.otherwise)
                .for_each(|child| calls_in(child, axis, note));
        }
        Node::Match(node) => {
            for arm in &node.arms {
                arm.body
                    .iter()
                    .for_each(|child| calls_in(child, axis, note));
            }
        }
    }
}

fn lower_in(node: &mut Node, axis: ScrollAxis) {
    match node {
        Node::Element(element) => {
            let inside = scroll_axis(element, Some(axis)).unwrap_or(ScrollAxis::None);
            // What the rows hold first, so that the column a row's parts
            // are put in below is not taken for one of the app's.
            for child in &mut element.children {
                lower_in(child, inside);
            }
            if inside == ScrollAxis::Vertical
                && element.kind == "Column"
                && element.prop("reflow").is_none()
            {
                let look = ListLook {
                    gap: element.prop("gap").cloned(),
                    align: element.keyword("align").unwrap_or("leading").to_string(),
                    stagger: element.prop("stagger").cloned(),
                    path: element.path.clone(),
                };
                let mut count = 0;
                lower_rows(&mut element.children, &look, &mut count);
            } else if inside == ScrollAxis::Horizontal
                && keyed_for_each_without_spacer(element).is_some()
            {
                element.props.insert(
                    "lazy".into(),
                    Prop::Keyword {
                        value: "true".into(),
                    },
                );
            }
        }
        Node::Component(_) => {}
        Node::If(node) => {
            for (_, body) in &mut node.branches {
                body.iter_mut().for_each(|child| lower_in(child, axis));
            }
            node.otherwise
                .iter_mut()
                .for_each(|child| lower_in(child, axis));
        }
        Node::IfLet(node) => {
            node.then
                .iter_mut()
                .chain(&mut node.otherwise)
                .for_each(|child| lower_in(child, axis));
        }
        Node::Match(node) => {
            for arm in &mut node.arms {
                arm.body.iter_mut().for_each(|child| lower_in(child, axis));
            }
        }
    }
}

/// How the column a list stands in lays it out.
struct ListLook {
    gap: Option<Prop>,
    align: String,
    stagger: Option<Prop>,
    path: String,
}

/// Each keyed `ForEach` among `children` (and in the branches of the
/// conditions among them), put in a one-column grid.
fn lower_rows(children: &mut [Node], look: &ListLook, count: &mut usize) {
    for child in children.iter_mut() {
        match child {
            Node::Element(each)
                if each.kind == "ForEach"
                    && each.template.is_some()
                    && each.expr("items").is_some()
                    && matches!(each.prop("key"), Some(Prop::Key { .. })) =>
            {
                let mut props = BTreeMap::new();
                // As many columns as fit this wide: one.
                props.insert("min_width".to_string(), Prop::Number { value: 1.0e6 });
                props.insert("gap".to_string(), Prop::Number { value: 0.0 });
                if let Some(gap) = &look.gap {
                    props.insert("row_gap".to_string(), gap.clone());
                }
                props.insert(
                    "align".to_string(),
                    Prop::Keyword {
                        value: look.align.clone(),
                    },
                );
                if let Some(stagger) = &look.stagger {
                    props.insert("stagger".to_string(), stagger.clone());
                }
                let source = each.source.clone();
                let path = format!("{}/list{}", look.path, count);
                *count += 1;
                let mut each = std::mem::replace(
                    child,
                    Node::Component(ComponentRef {
                        component: String::new(),
                        args: Vec::new(),
                        source: source.clone(),
                    }),
                );
                if let Node::Element(each) = &mut each {
                    stack_parts(each, look, &path);
                }
                *child = Node::Element(Element {
                    kind: "Grid".into(),
                    id: None,
                    path,
                    props,
                    template: None,
                    children: vec![each],
                    action: None,
                    source,
                    skeleton: None,
                });
            }
            Node::If(node) => {
                for (_, body) in &mut node.branches {
                    lower_rows(body, look, count);
                }
                lower_rows(&mut node.otherwise, look, count);
            }
            Node::IfLet(node) => {
                lower_rows(&mut node.then, look, count);
                lower_rows(&mut node.otherwise, look, count);
            }
            Node::Match(node) => {
                for arm in &mut node.arms {
                    lower_rows(&mut arm.body, look, count);
                }
            }
            _ => {}
        }
    }
}

/// A row of more than one part, such as a line and the divider under it,
/// keeps its parts one under another as they stood in the column: in a
/// column of their own, as far apart as the column's children and standing
/// across it as they did. A grid's cell holds one row on every target,
/// which otherwise lays several parts over one another or apart.
fn stack_parts(each: &mut Element, look: &ListLook, path: &str) {
    if each.children.len() < 2 {
        return;
    }
    let mut props = BTreeMap::new();
    if let Some(gap) = &look.gap {
        props.insert("gap".to_string(), gap.clone());
    }
    props.insert(
        "align".to_string(),
        Prop::Keyword {
            value: look.align.clone(),
        },
    );
    each.children = vec![Node::Element(Element {
        kind: "Column".into(),
        id: None,
        path: format!("{path}/row"),
        props,
        template: None,
        children: std::mem::take(&mut each.children),
        action: None,
        source: each.source.clone(),
        skeleton: None,
    })];
}

/// Resource key of a text declared on an element property.
pub fn text_key(component: &str, node_path: &str, prop: &str) -> String {
    format!("{component}.{node_path}.{prop}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(kind: &str, children: Vec<Node>) -> Node {
        Node::Element(Element {
            kind: kind.into(),
            id: None,
            path: kind.into(),
            props: BTreeMap::new(),
            template: None,
            children,
            action: None,
            source: SourceLocation::default(),
            skeleton: None,
        })
    }

    fn with_props(node: Node, props: &[(&str, Prop)]) -> Node {
        let Node::Element(mut element) = node else {
            unreachable!()
        };
        for (name, prop) in props {
            element.props.insert(name.to_string(), prop.clone());
        }
        Node::Element(element)
    }

    #[test]
    fn row_spacers_keep_their_shares() {
        let text = || element("Text", vec![]);
        let spacer = || element("Spacer", vec![]);
        assert!(can_fold_row_spacer(&[text(), spacer(), text()]));
        assert!(!can_fold_row_spacer(&[spacer(), text(), spacer()]));
        let condition = Node::If(IfNode {
            branches: vec![(
                Expr {
                    ty: Type::Bool,
                    kind: ExprKind::Literal {
                        value: Value::Bool(true),
                    },
                },
                vec![text(), spacer()],
            )],
            otherwise: vec![],
        });
        assert!(!can_fold_row_spacer(&[spacer(), condition]));
        assert!(!can_fold_row_spacer(&[element(
            "ForEach",
            vec![text(), spacer()]
        )]));
        // A nested column's spacer belongs to that column, not the row.
        assert!(can_fold_row_spacer(&[
            element("Column", vec![text(), spacer()]),
            spacer()
        ]));
        // Leading words include a spacer-free row of words and an exhaustive
        // condition of leading words, but not a row of buttons or a one-sided
        // condition whose empty branch still needs the spacer.
        let spacer_node = spacer();
        assert!(leads_row(
            &element("Row", vec![text(), text()]),
            Some(&spacer_node)
        ));
        assert!(!leads_row(
            &element("Row", vec![element("Button", vec![])]),
            Some(&spacer_node)
        ));
        let exhaustive = Node::IfLet(IfLetNode {
            var: "item".into(),
            inner: Type::Int,
            value: Expr {
                ty: Type::Int,
                kind: ExprKind::Literal {
                    value: Value::Int(1),
                },
            },
            then: vec![element("Row", vec![text(), text()])],
            otherwise: vec![text()],
        });
        assert!(leads_row(&exhaustive, Some(&spacer_node)));
        let one_sided = Node::If(IfNode {
            branches: vec![(
                Expr {
                    ty: Type::Bool,
                    kind: ExprKind::Literal {
                        value: Value::Bool(true),
                    },
                },
                vec![text()],
            )],
            otherwise: vec![],
        });
        assert!(!leads_row(&one_sided, Some(&spacer_node)));
    }

    fn keyed_rows() -> Node {
        let Node::Element(mut each) = element("ForEach", vec![element("Text", vec![])]) else {
            unreachable!()
        };
        each.template = Some(Template {
            var: "row".into(),
            ty: Type::Int,
        });
        each.props.insert(
            "items".into(),
            Prop::Expr {
                expr: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Int(0),
                    },
                    ty: Type::Int,
                },
            },
        );
        each.props.insert(
            "key".into(),
            Prop::Key {
                field: 0,
                name: "id".into(),
            },
        );
        Node::Element(each)
    }

    fn kinds(node: &Node) -> Vec<String> {
        let Node::Element(element) = node else {
            return vec![];
        };
        element
            .children
            .iter()
            .map(|child| match child {
                Node::Element(child) => child.kind.clone(),
                Node::If(_) => "if".into(),
                _ => "other".into(),
            })
            .collect()
    }

    #[test]
    fn a_list_in_a_scroll_view_becomes_a_lazy_column_of_its_rows() {
        let column = with_props(
            element(
                "Column",
                vec![
                    element("Text", vec![]),
                    keyed_rows(),
                    element("Spacer", vec![]),
                ],
            ),
            &[
                ("gap", Prop::Number { value: 4.0 }),
                (
                    "align",
                    Prop::Keyword {
                        value: "center".into(),
                    },
                ),
            ],
        );
        let mut tree = element("ScrollView", vec![column]);
        lower_bodies(&mut [&mut tree], &mut []);
        let Node::Element(scroll) = &tree else {
            unreachable!()
        };
        assert_eq!(kinds(&scroll.children[0]), ["Text", "Grid", "Spacer"]);
        let Node::Element(column) = &scroll.children[0] else {
            unreachable!()
        };
        let Node::Element(grid) = &column.children[1] else {
            unreachable!()
        };
        assert_eq!(lowered_list_align(grid), Some("center"));
        assert_eq!(grid.number("row_gap"), Some(4.0));
        assert!(
            lazy_grid_items(grid).is_some(),
            "it is a grid every target builds lazily"
        );
    }

    #[test]
    fn a_row_of_several_parts_keeps_them_one_under_another() {
        // A line and the divider under it, and inside the row a list of
        // its own, which stays as the row's own.
        let Node::Element(mut each) = keyed_rows() else {
            unreachable!()
        };
        each.children = vec![
            element("Row", vec![]),
            element("Column", vec![element("Divider", vec![])]),
            keyed_rows(),
        ];
        let parts = each.children.clone();
        let column = with_props(
            element("Column", vec![Node::Element(each), keyed_rows()]),
            &[
                ("gap", Prop::Number { value: 4.0 }),
                (
                    "align",
                    Prop::Keyword {
                        value: "center".into(),
                    },
                ),
            ],
        );
        let mut tree = element("ScrollView", vec![column]);
        lower_bodies(&mut [&mut tree], &mut []);
        let rows_of = |at: usize| {
            let Node::Element(scroll) = &tree else {
                unreachable!()
            };
            let Node::Element(column) = &scroll.children[0] else {
                unreachable!()
            };
            let Node::Element(grid) = &column.children[at] else {
                unreachable!()
            };
            lazy_grid_items(grid).unwrap().clone()
        };
        let several = rows_of(0);
        assert_eq!(kinds(&Node::Element(several.clone())), ["Column"]);
        let Node::Element(stack) = &several.children[0] else {
            unreachable!()
        };
        assert_eq!(stack.children, parts, "the parts stay as they were");
        assert_eq!(stack.number("gap"), Some(4.0));
        assert_eq!(stack.keyword("align"), Some("center"));
        assert_eq!(stack.path, "Column/list0/row");
        // A row of one part is that part.
        assert_eq!(kinds(&Node::Element(rows_of(1))), ["Text"]);
    }

    #[test]
    fn lists_outside_scroll_views_and_reflowing_lists_stay_as_they_are() {
        let mut outside = element("Column", vec![keyed_rows()]);
        let mut sideways = with_props(
            element("ScrollView", vec![element("Column", vec![keyed_rows()])]),
            &[(
                "axis",
                Prop::Keyword {
                    value: "horizontal".into(),
                },
            )],
        );
        let mut reflowing = element(
            "ScrollView",
            vec![with_props(
                element("Column", vec![keyed_rows()]),
                &[(
                    "reflow",
                    Prop::Keyword {
                        value: "smooth".into(),
                    },
                )],
            )],
        );
        let before = (outside.clone(), sideways.clone(), reflowing.clone());
        lower_bodies(&mut [&mut outside, &mut sideways, &mut reflowing], &mut []);
        assert_eq!((outside, sideways, reflowing), before);
    }

    #[test]
    fn a_list_in_a_condition_and_in_a_component_shown_in_a_scroll_view_is_lowered() {
        let condition = Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        };
        let call = |name: &str| {
            Node::Component(ComponentRef {
                component: name.into(),
                args: vec![],
                source: SourceLocation::default(),
            })
        };
        let mut window = element("ScrollView", vec![call("songs")]);
        let mut songs = element(
            "Column",
            vec![Node::If(IfNode {
                branches: vec![(condition, vec![keyed_rows()])],
                otherwise: vec![],
            })],
        );
        // Shown both in a scroll view and outside one: left as it is.
        let mut window_two = element(
            "Column",
            vec![call("tags"), element("ScrollView", vec![call("tags")])],
        );
        let mut tags = element("Column", vec![keyed_rows()]);
        let tags_before = tags.clone();
        lower_bodies(
            &mut [&mut window, &mut window_two],
            &mut [("songs", &mut songs), ("tags", &mut tags)],
        );
        let Node::Element(column) = &songs else {
            unreachable!()
        };
        let Node::If(branch) = &column.children[0] else {
            unreachable!()
        };
        assert!(matches!(&branch.branches[0].1[0], Node::Element(grid) if grid.kind == "Grid"));
        assert_eq!(tags, tags_before);
    }

    #[test]
    fn walks_report_the_nearest_element_around_each_node() {
        let condition = Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        };
        let tree = element(
            "Sidebar",
            vec![Node::If(IfNode {
                branches: vec![(condition, vec![element("Search", vec![])])],
                otherwise: vec![element("Column", vec![element("Text", vec![])])],
            })],
        );
        let mut seen = Vec::new();
        tree.walk_in(None, &mut |node, parent| {
            let name = match node {
                Node::Element(element) => element.kind.as_str(),
                Node::If(_) => "if",
                _ => "other",
            };
            seen.push((name, parent));
        });
        assert_eq!(
            seen,
            [
                ("Sidebar", None),
                ("if", Some("Sidebar")),
                ("Search", Some("Sidebar")),
                ("Column", Some("Sidebar")),
                ("Text", Some("Column")),
            ]
        );
        let mut count = 0;
        tree.walk(&mut |_| count += 1);
        assert_eq!(count, seen.len());
    }

    #[test]
    fn walks_visit_skeleton_descendants_with_element_parent() {
        let tree = Node::Element(Element {
            kind: "Query".into(),
            id: None,
            path: "p.query".into(),
            props: BTreeMap::new(),
            template: None,
            children: vec![element("Text", vec![])],
            action: None,
            source: SourceLocation {
                file: "test.rs".into(),
                line: 1,
                column: 1,
            },
            skeleton: Some(vec![Node::Element(Element {
                kind: "Stack".into(),
                id: None,
                path: "p.query/skel".into(),
                props: [(
                    "variant".into(),
                    Prop::Keyword {
                        value: "skel_only".into(),
                    },
                )]
                .into_iter()
                .collect(),
                template: None,
                children: vec![element("Skeleton", vec![])],
                action: None,
                source: SourceLocation {
                    file: "test.rs".into(),
                    line: 1,
                    column: 1,
                },
                skeleton: None,
            })]),
        });
        let mut seen = Vec::new();
        tree.walk_in(None, &mut |node, parent| {
            if let Node::Element(el) = node {
                seen.push((el.kind.as_str(), el.keyword("variant"), parent));
            }
        });
        assert_eq!(
            seen,
            [
                ("Query", None, None),
                ("Text", None, Some("Query")),
                ("Stack", Some("skel_only"), Some("Query")),
                ("Skeleton", None, Some("Stack")),
            ]
        );
    }

    #[test]
    fn a_lazy_grid_with_pointer_events_stays_lazy() {
        let Node::Element(grid) = element(
            "Grid",
            vec![
                keyed_rows(),
                element("DoubleTap", vec![]),
                element("ContextMenu", vec![]),
                element("WheelUp", vec![]),
            ],
        ) else {
            unreachable!()
        };
        assert!(
            lazy_grid_items(&grid).is_some(),
            "pointer events stand beside the grid, not among its cells"
        );
    }

    #[test]
    fn horizontal_row_of_keyed_foreach_is_marked_lazy_unless_blocked() {
        let horiz = |children: Vec<Node>| {
            with_props(
                element("ScrollView", children),
                &[(
                    "axis",
                    Prop::Keyword {
                        value: "horizontal".into(),
                    },
                )],
            )
        };
        let mut lazy_tree = horiz(vec![element(
            "Row",
            vec![keyed_rows(), element("Hover", vec![])],
        )]);
        let mut vertical_tree = element("ScrollView", vec![element("Row", vec![keyed_rows()])]);
        let mut with_spacer = horiz(vec![element(
            "Row",
            vec![keyed_rows(), element("Spacer", vec![])],
        )]);
        let mut with_reflow = horiz(vec![with_props(
            element("Row", vec![keyed_rows()]),
            &[(
                "reflow",
                Prop::Keyword {
                    value: "smooth".into(),
                },
            )],
        )]);
        let mut multi_children = horiz(vec![element(
            "Row",
            vec![element("Text", vec![]), keyed_rows()],
        )]);
        let mut each_with_spacer = keyed_rows();
        if let Node::Element(each) = &mut each_with_spacer {
            each.children.push(element("Spacer", vec![]));
        }
        let mut row_each_spacer = horiz(vec![element("Row", vec![each_with_spacer])]);

        let vertical_before = vertical_tree.clone();
        let spacer_before = with_spacer.clone();
        let reflow_before = with_reflow.clone();
        let multi_before = multi_children.clone();
        let row_each_spacer_before = row_each_spacer.clone();

        lower_bodies(
            &mut [
                &mut lazy_tree,
                &mut vertical_tree,
                &mut with_spacer,
                &mut with_reflow,
                &mut multi_children,
                &mut row_each_spacer,
            ],
            &mut [],
        );

        let Node::Element(scroll) = &lazy_tree else {
            unreachable!()
        };
        let Node::Element(row) = &scroll.children[0] else {
            unreachable!()
        };
        assert_eq!(row.keyword("lazy"), Some("true"));
        assert!(lazy_row_items(row).is_some());

        assert_eq!(vertical_tree, vertical_before);
        assert_eq!(with_spacer, spacer_before);
        assert_eq!(with_reflow, reflow_before);
        assert_eq!(multi_children, multi_before);
        assert_eq!(row_each_spacer, row_each_spacer_before);
    }

    #[test]
    fn cross_component_horizontal_scroll_requires_uniform_axis() {
        let call = |name: &str| {
            Node::Component(ComponentRef {
                component: name.into(),
                args: vec![],
                source: SourceLocation::default(),
            })
        };
        let mut horiz_window = with_props(
            element("ScrollView", vec![call("cards")]),
            &[(
                "axis",
                Prop::Keyword {
                    value: "horizontal".into(),
                },
            )],
        );
        let mut mixed_window = element(
            "Column",
            vec![
                element("ScrollView", vec![call("mixed")]),
                with_props(
                    element("ScrollView", vec![call("mixed")]),
                    &[(
                        "axis",
                        Prop::Keyword {
                            value: "horizontal".into(),
                        },
                    )],
                ),
            ],
        );
        let mut cards = element("Row", vec![keyed_rows()]);
        let mut mixed = element("Row", vec![keyed_rows()]);
        let mixed_before = mixed.clone();

        lower_bodies(
            &mut [&mut horiz_window, &mut mixed_window],
            &mut [("cards", &mut cards), ("mixed", &mut mixed)],
        );

        let Node::Element(cards_row) = &cards else {
            unreachable!()
        };
        assert_eq!(cards_row.keyword("lazy"), Some("true"));
        assert!(lazy_row_items(cards_row).is_some());
        assert_eq!(mixed, mixed_before);
    }

    #[test]
    fn window_def_borderless_and_attached_serde_defaults_and_roundtrip() {
        let minimal_json = r#"{
            "id": "main",
            "title": { "key": "win.main", "translations": { "en": "Main" } },
            "initial": "open",
            "presentation": "auto",
            "role": "standard",
            "width": 640.0,
            "height": 480.0,
            "min_width": null,
            "min_height": null,
            "content": { "node": "element", "kind": "Spacer", "path": "0", "props": {}, "children": [], "action": null, "source": { "file": "", "line": 0, "column": 0 } },
            "sessions": [],
            "close": null
        }"#;
        let legacy: WindowDef = serde_json::from_str(minimal_json).expect("legacy WindowDef");
        assert_eq!(legacy.chrome, WindowChrome::Standard);
        assert_eq!(legacy.resizable, WindowResizable::Both);
        assert_eq!(legacy.max_width, None);
        assert_eq!(legacy.max_height, None);
        assert_eq!(legacy.always_on_top, None);
        assert_eq!(legacy.hide_on_deactivate, None);
        assert!(!legacy.skip_taskbar);
        assert!(!legacy.multi);
        assert_eq!(legacy.backdrop, None);
        assert_eq!(legacy.appearance, None);
        assert_eq!(legacy.dynamic_height, None);
        assert!(!legacy.persist_frame);
        assert_eq!(legacy.hover_leave_delay, None);
        assert_eq!(legacy.attach_to, None);
        assert_eq!(legacy.attach_edge, None);
        assert_eq!(legacy.attach_gap, 0.0);
        assert_eq!(legacy.attach_inset, 0.0);
        assert!(!legacy.pass_through);
        assert!(!legacy.no_activate);
        assert_eq!(legacy.shown, None);

        let mut modern = legacy.clone();
        modern.chrome = WindowChrome::Borderless;
        modern.resizable = WindowResizable::Horizontal;
        modern.max_width = Some(900.0);
        modern.max_height = Some(300.0);
        modern.always_on_top = Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        });
        modern.hide_on_deactivate = Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        });
        modern.skip_taskbar = true;
        modern.multi = true;
        modern.backdrop = Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Text("acrylic".into()),
            },
            ty: Type::Text,
        });
        modern.appearance = Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Text("dark".into()),
            },
            ty: Type::Text,
        });
        modern.dynamic_height = Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Float(120.0),
            },
            ty: Type::Float,
        });
        modern.persist_frame = true;
        modern.hover_leave_delay = Some(0.14);
        modern.attach_to = Some("main".into());
        modern.attach_edge = Some(AttachEdge::Top);
        modern.attach_gap = 6.0;
        modern.attach_inset = 12.0;
        modern.pass_through = true;
        modern.no_activate = true;
        modern.shown = Some(Expr {
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "hovered".into(),
                },
            },
            ty: Type::Bool,
        });

        let encoded = serde_json::to_string(&modern).expect("serialize modern WindowDef");
        let decoded: WindowDef = serde_json::from_str(&encoded).expect("deserialize modern");
        assert_eq!(decoded, modern);
    }

    #[test]
    fn action_window_serde_compat_and_drag_area_detection() {
        let legacy_action: Action =
            serde_json::from_str(r#"{ "kind": "window", "op": "open", "window": "settings" }"#)
                .expect("legacy Action::Window without key");
        assert_eq!(
            legacy_action,
            Action::Window {
                op: WindowOp::Open,
                window: "settings".into(),
                key: None,
            }
        );

        let keyed_action = Action::Window {
            op: WindowOp::Open,
            window: "panel".into(),
            key: Some(Expr {
                kind: ExprKind::Binding {
                    binding: Binding::Window {
                        field: "key".into(),
                    },
                },
                ty: Type::Text,
            }),
        };
        let encoded = serde_json::to_string(&keyed_action).expect("serialize keyed Action::Window");
        let decoded: Action =
            serde_json::from_str(&encoded).expect("deserialize keyed Action::Window");
        assert_eq!(decoded, keyed_action);

        let mut win: WindowDef = serde_json::from_str(
            r#"{
                "id": "tool",
                "title": { "key": "win.tool", "translations": { "en": "Tool" } },
                "initial": "closed",
                "presentation": "auto",
                "role": "utility",
                "width": 320.0,
                "height": 200.0,
                "min_width": null,
                "min_height": null,
                "content": { "node": "element", "kind": "Spacer", "path": "0", "props": {}, "children": [], "action": null, "source": { "file": "", "line": 0, "column": 0 } },
                "sessions": [],
                "close": null
            }"#,
        )
        .unwrap();
        assert!(!win.has_drag_area());
        win.content = element(
            "Column",
            vec![element("WindowDragArea", vec![element("Text", vec![])])],
        );
        assert!(win.has_drag_area());
    }
}
