//! GTK 4 runtime of the `gtk + linux` target.
//!
//! Generated applications describe themselves with an [`AppDef`] and build
//! their windows from the functions in this crate. The engine, the UI
//! session runtime and this frontend share one process through the same
//! in-process interface the SwiftUI and Web targets use (`bern-ffi`):
//! values cross it in Bern's binary layout, external entries reach the
//! live UI through session requests, and media runs in the frontend's
//! executor.
//!
//! Widgets follow the GNOME platform: GTK 4 with libadwaita's standard
//! containers, rows and styles, colors from the system style manager.

mod canvas;
mod controls;
pub mod ctx;
mod features;
mod gesture_state;
mod gestures;
mod hdr;
mod host;
mod icon_glyph;
mod icons;
mod kernel;
mod layout;
mod lazy;
mod lit;
mod markdown;
mod media;
mod menu_bar;
pub mod motion;
mod overlay;
mod palette;
mod parent;
mod picture;
mod pictures;
mod pointer;
mod query;
pub mod reactive;
mod scene;
mod session;
mod skeleton;
mod snapshot;
mod status;
mod structure;
pub mod style;
mod svg;
mod table;
pub mod text;
pub mod theme;
pub mod value;
mod widgets;
pub use svg::{Svg, SvgProps};
#[cfg(feature = "webpage")]
pub use svg::{WebPage, WebPageProps};
mod windows;

pub use adw;
pub use bern_ffi;
pub use bern_ffi::protocol;
pub use canvas::{
    Band, Canvas, CanvasProps, Op, PatternDef, SeriesOp, ShapeOp, Source, numbers, url,
};
pub use controls::{NativeControlActions, register_native};
pub use ctx::{
    Ctx, Field, session_add, session_pop, session_push_str, session_set, session_toggle,
};
pub use features::{
    ContentButton, ContentButtonProps, Drop, DropProps, GestureProps, Inspector, InspectorProps,
    KeyShortcut, KeyShortcutProps, Pick, Pinch, Place, PlaceProps, PopoverButton,
    PopoverButtonProps, Rail, RailProps, RuntimeImage, RuntimeImageProps, ScreenBrightness,
    ScrollProps, ScrollView, ShortcutInput, ShortcutInputProps, SplitButton, SplitButtonProps,
    Swipe, Toast, ToastProps, activate_target, auto_focus, bound_shortcut, default_focus,
    focus_target, shortcut,
};
pub use gio;
pub use glib;
pub use gtk;
pub use host::{dispatch, prefer_gl_renderer_before_init, run};
pub use lazy::{LazyGrid, LazyRow, LazyRowProps};
pub use media::{MediaOp, Video, VideoProps, media, media_open, player_state};
pub use menu_bar::{MenuBarBuilder, MenuBarFn, MenuBarMenu};
pub use motion::{
    Curve, Decor, Decorate, Edge, Num, Transition, TransitionKind, hidden_cursor,
    set_widget_cursor_hidden, staggered,
};
pub use palette::{SearchItem, SearchItemProps, SearchPalette};
pub use parent::Parent;
pub use pointer::{Pointer, PointerProps};
pub use query::{Query, QueryProps, own_query};
pub use scene::{
    Accordion, AccordionProps, Alert, AlertActionDef, AlertProps, ControlGroup, ControlGroupProps,
    Flow, FlowProps, Marquee, MarqueeProps, Modal, ModalProps, Positioned, PositionedProps,
    ScaleBox, ScaleBoxProps, Timer, TimerProps, Watch, WatchProps,
};
pub use skeleton::{Skeleton, SkeletonHost, SkeletonProps};
pub use status::{StatusItemDef, StatusMenu, login_model};
pub use structure::*;
pub use style::{Look, StyleDef};
pub use table::{Table, TableColumn, TableProps};
pub use theme::Color;
pub use widgets::*;
pub use windows::{
    activate_window, activate_window_keyed, close_window, close_window_keyed, open_window,
    open_window_keyed, toggle_fullscreen, toggle_fullscreen_keyed,
};

use protocol::{ProtocolDescriptor, Type, TypeTable, Value};
use std::rc::Rc;

/// An expression of the declaration, evaluated in a context.
pub type Get = Rc<dyn Fn(&Ctx) -> Value>;
/// A text of the declaration.
pub type Str = Rc<dyn Fn(&Ctx) -> String>;
/// An action bound to a command.
pub type Act = Rc<dyn Fn(&Ctx)>;
/// Builds children into a parent.
pub type Build = Rc<dyn Fn(&Parent, &Ctx)>;
/// Picks the arm of conditional content, or none.
pub type Branch = Rc<dyn Fn(&Ctx) -> Option<usize>>;
/// Runs a declared save command; closing waits for its result.
pub type Save = Rc<dyn Fn(&Ctx, Done)>;

/// Callbacks the runtime keeps.
pub(crate) type Thunk = Rc<dyn Fn()>;
pub(crate) type TextFn = Rc<dyn Fn() -> String>;
pub(crate) type BytesFn = Rc<dyn Fn(&[u8])>;

pub fn get(f: impl Fn(&Ctx) -> Value + 'static) -> Get {
    Rc::new(f)
}

pub fn str(f: impl Fn(&Ctx) -> String + 'static) -> Str {
    Rc::new(f)
}

pub fn act(f: impl Fn(&Ctx) + 'static) -> Act {
    Rc::new(f)
}

pub fn build(f: impl Fn(&Parent, &Ctx) + 'static) -> Build {
    Rc::new(f)
}

/// A failed command, shown to the user and reported to callers.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub code: String,
    pub message: String,
}

impl Failure {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Completion of a command.
pub type Done = Box<dyn FnOnce(Result<(), Failure>)>;

/// Typed drafts of a UI session, one instance per hosting window.
pub struct SessionDef {
    pub name: &'static str,
    /// `(name, type, initial)`.
    pub fields: Vec<(&'static str, Type, Value)>,
}

/// What a window's close check found.
pub struct CloseCheck {
    pub needs_confirmation: bool,
    pub message: String,
    /// Runs the declared save command; closing waits for its result.
    pub save: Option<Save>,
}

/// Which edges of a window the user may drag to resize.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindowResizable {
    #[default]
    Both,
    Horizontal,
    Vertical,
    None,
}

/// Which edge of a host window an attached window anchors to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachEdge {
    Top,
    Bottom,
}

/// A declared window kind.
pub struct WindowDef {
    pub id: &'static str,
    /// Text key of the title.
    pub title: &'static str,
    pub settings: bool,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub min_width: Option<f64>,
    pub min_height: Option<f64>,
    pub max_width: Option<f64>,
    pub max_height: Option<f64>,
    pub resizable: WindowResizable,
    pub initial_open: bool,
    /// Global indices of the session types each instance owns.
    pub sessions: Vec<usize>,
    pub render: fn(&Parent, &Ctx),
    pub close: Option<fn(&Ctx) -> CloseCheck>,
    /// `role: dialog`: shown modally over the primary window.
    pub dialog: bool,
    /// `role: utility`: compact floating tool window.
    pub utility: bool,
    /// `overlay: "..."`: anchored to a `bern::overlay` when open.
    pub overlay: Option<&'static str>,
    /// `chrome: unified`: flat title bars over the content.
    pub unified: bool,
    /// `chrome: borderless`: no system title bar or window buttons.
    pub borderless: bool,
    /// While true, keeps this window floating above regular windows.
    pub always_on_top: Option<fn(&Ctx) -> bool>,
    /// Hide this window from the taskbar and window switchers.
    pub skip_taskbar: bool,
    /// Dynamic window backdrop (`"default"`/`""`, `"solid"`, `"acrylic"`,
    /// `"material"`).
    pub backdrop: Option<fn(&Ctx) -> String>,
    /// Dynamic window appearance (`"system"`/`""`, `"light"`, `"dark"`).
    pub appearance: Option<fn(&Ctx) -> String>,
    /// Reactive window height in logical units (`height: <expr>`).
    pub dynamic_height: Option<fn(&Ctx) -> f64>,
    /// Automatically persist and restore window width.
    pub persist_frame: bool,
    /// Seconds to wait after pointer leaves before `window.hovered` turns false.
    pub hover_leave_delay: Option<f64>,
    /// Host window id this attached window anchors to.
    pub attach_to: Option<&'static str>,
    /// Edge of the host window this attached window anchors to.
    pub attach_edge: Option<AttachEdge>,
    /// Gap in logical units between the host window and this attached window.
    pub attach_gap: f64,
    /// Horizontal inset in logical units on both sides relative to the host window.
    pub attach_inset: f64,
    /// Let pointer clicks pass through this window.
    pub pass_through: bool,
    /// Show this window without stealing foreground focus.
    pub no_activate: bool,
    /// Reactive visibility of an attached window while its host is open.
    pub shown: Option<fn(&Ctx) -> bool>,
    /// Seconds without input after which `window.idle` turns true.
    pub idle_after: Option<f64>,
    /// While true, the window hides its title bars, and the pointer once it
    /// rests.
    pub immersive: Option<fn(&Ctx) -> bool>,
    /// While false, `window.idle` stays false and no rest is counted.
    pub idle_enabled: Option<fn(&Ctx) -> bool>,
    /// While true and the window is active and visible, inhibit system screen
    /// dimming and idle sleep via `GtkApplication::inhibit(IDLE)`.
    pub keep_screen_on: Option<fn(&Ctx) -> bool>,
    /// Whether this window's content tree contains a `WindowDragArea`.
    pub has_drag_area: bool,
    /// While true, hides this window when it loses focus.
    pub hide_on_deactivate: Option<fn(&Ctx) -> bool>,
    /// While true, borderless windows magnetically snap to screen and work-area edges on X11.
    pub snap_to_edges: Option<fn(&Ctx) -> bool>,
    /// Whether this window supports multiple runtime instances keyed by string.
    pub multi: bool,
    /// Whether this auxiliary window is eligible for hot reuse across close/reopen.
    pub reusable: bool,
}

/// The accent and appearance of `WindowSet`, chosen at run time.
pub struct ThemeDef {
    pub palette: Option<fn(&Ctx) -> protocol::Value>,
    /// `WindowSet(dynamic_color:)`: runtime toggle for following the system accent.
    pub dynamic_color: Option<fn(&Ctx) -> protocol::Value>,
    /// Fallback accent used when dynamic color is disabled and no explicit accent is set.
    pub fallback_accent: ((u8, u8, u8), (u8, u8, u8)),
    /// The accent enum value; its variant names an accent of `style!`.
    pub accent: Option<fn(&Ctx) -> protocol::Value>,
    pub accents: theme::Accents,
    /// The appearance enum value: `system`, `light` or `dark` by variant.
    pub appearance: Option<fn(&Ctx) -> protocol::Value>,
    pub appearances: &'static [(u32, &'static str)],
    /// The application icon enum value, `WindowSet(icon:)`; its variants'
    /// icon names, the application's own for `Default`.
    pub icon: Option<fn(&Ctx) -> protocol::Value>,
    pub icons: &'static [(u32, &'static str)],
    /// Optional default font family applied across windows (`""` keeps the
    /// platform default).
    pub font_family: Option<fn(&Ctx) -> protocol::Value>,
}

/// The engine of a generated application, started with the frontend's
/// callbacks and the directory holding the declared resources.
pub type StartEngine = Box<
    dyn FnOnce(bern_ffi::BernCallbacks, &str, *mut bern_ffi::BernBuffer) -> *mut bern_ffi::BernApp,
>;

/// Everything the runtime needs to know about a generated application.
pub struct AppDef {
    pub id: &'static str,
    pub bundle_id: &'static str,
    /// Text key of the application name.
    pub name: &'static str,
    pub version: &'static str,
    pub fingerprint: u64,
    pub languages: &'static [&'static str],
    pub default_language: &'static str,
    pub strings: text::StringTable,
    pub descriptor: ProtocolDescriptor,
    /// Value types of the protocol and the UI declarations.
    pub types: TypeTable,
    pub sessions: Vec<SessionDef>,
    pub windows: Vec<WindowDef>,
    pub primary: &'static str,
    pub players: Vec<&'static str>,
    /// Available width below which `Adaptive` uses its compact layout.
    pub compact_below: Option<f64>,
    /// Below which the `medium` size applies, if the application has it.
    pub medium_below: Option<f64>,
    /// Below which `expanded` applies and `large` from it, if the
    /// application has `large`.
    pub expanded_below: Option<f64>,
    /// Brand color, mapped to the accent color.
    pub brand_seed: Option<(u8, u8, u8)>,
    /// Style overrides of `style!`.
    pub styles: &'static [StyleDef],
    /// Outlined application `.svg` icons: `(bern_name, svg_document)`.
    pub app_icons: &'static [(&'static str, &'static str)],
    /// The weights and sizes of text styles from `text { … }`.
    pub text_styles: &'static [style::TextStyle],
    pub theme: Option<ThemeDef>,
    /// Extensions of the file kinds `files:` names.
    pub file_kinds: &'static [(&'static str, &'static [&'static str])],
    /// The kinds of `[[app.opens]]`, separated by spaces: what no drop area
    /// takes goes to the engine.
    pub opens: &'static str,
    /// The media types the application can be made the default for.
    pub opened_types: &'static [&'static str],
    /// The context menu items of `[[app.opens]]`: language and text, the
    /// default language first.
    pub file_menus: &'static [&'static [(&'static str, &'static str)]],
    /// The `StatusItem` in the desktop's status area.
    pub status_item: Option<StatusItemDef>,
    /// The `MenuBar` shown at the top of the primary window.
    pub menu_bar: Option<MenuBarFn>,
}

#[cfg(feature = "script")]
mod script;

/// The checks that need a display (Broadway on the Linux test machine),
/// one after another on the thread that set GTK up: GTK lives on one
/// thread, and the test harness runs each test on a thread of its own, so
/// tests that each set GTK up would race, or find it on another thread.
/// Without a display nothing draws, and there is nothing to check.
#[cfg(test)]
#[test]
fn on_a_display() {
    if gtk::init().is_err() {
        return;
    }
    motion::tests::a_spinning_box_turns_stops_where_it_is_and_goes_on();
    motion::tests::a_glowing_box_lights_under_the_pointer_and_fades();
    lazy::tests::a_long_grid_builds_only_the_rows_near_the_view();
    lazy::tests::a_long_row_builds_only_the_items_near_the_view();
    menu_bar::tests::popover_open_detection_and_deferred_model_swap();
    windows::tests::window_body_stays_below_menu_bar_after_render();
    windows::tests::unified_menu_bar_routes_into_split_header_and_restores();
}
