//! Support for macro expansions. Not a public API.
//!
//! The functions here only exist to give `rustc` something to type-check:
//! component bodies expand into code that is never executed but fails to
//! compile when a binding, command argument or property has the wrong type.

#![allow(clippy::missing_panics_doc)]

use crate::bind::*;

pub use bern_command as command;
pub use bern_protocol as protocol;

/// The value every component function returns.
pub struct Declared;

impl crate::View for Declared {}

/// The type of `tr!` text inside type-checked declarations.
pub struct Localized;

impl Displayable for Localized {}

pub fn localized() -> Localized {
    Localized
}

pub fn value_of<T, R: Readable<T>>(_: &R) -> T {
    unreachable!("declarations are only type-checked")
}

pub fn reref<T: BernValue>(_: &T) -> T::Ref {
    T::reference()
}

pub fn to_ref<R: ToRef>(reference: &R) -> R::Ref {
    reference.to_ref()
}

pub fn display<D: Displayable + ?Sized>(_: &D) {}

/// Values a `tr!` argument can be: what `Text` shows, and dates, which
/// only a translation writes out.
pub trait Interpolated {}

impl<D: Displayable + ?Sized> Interpolated for D {}
impl Interpolated for crate::date::CalendarDateRef {}
impl Interpolated for crate::date::CalendarDate {}
impl Interpolated for Binding<crate::date::CalendarDate> {}
impl Interpolated for SessionField<crate::date::CalendarDate> {}

pub fn interpolate<D: Interpolated + ?Sized>(_: &D) {}

pub fn text_field(_: &SessionField<String>) {}

pub fn bool_field(_: &SessionField<bool>) {}

pub fn number_field(_: &SessionField<f64>) {}

pub fn int_field(_: &SessionField<i64>) {}

pub fn optional_number_field(_: &SessionField<Option<f64>>) {}

pub fn file_field<T: FileValue>(_: &SessionField<T>) {}

pub fn save_file_field<T: SaveFileValue>(_: &SessionField<T>) {}

pub fn date_field(_: &SessionField<crate::date::CalendarDate>) {}

pub fn date_value(_: &crate::date::CalendarDate) {}

pub fn position_field<T: PositionValue>(_: &SessionField<T>) {}

pub fn keys_field<T: PositionValue>(_: &SessionField<Vec<T>>) {}

pub fn number_value<N: Numeric>(_: &N) {}

pub fn native_scalar<V: NativeScalar>(_: &V) {}

pub fn native_draft_field<V: NativeDraftValue>(_: &SessionField<V>) {}

pub fn picker_field<E: LabeledEnum>(_: &SessionField<E>) {}

pub fn selection_field<E: BernEnum>(_: &SessionField<E>) -> E {
    unreachable!("declarations are only type-checked")
}

pub fn path_field<R: BernEnum>(_: &SessionField<Vec<R>>) -> R {
    unreachable!("declarations are only type-checked")
}

pub fn list_item<T: BernValue, L: Readable<Vec<T>>>(_: &L) -> T::Ref {
    T::reference()
}

pub fn key<K: ListKey>(_: &K) {}

pub fn parent_key<K: ParentKey>(_: &K) {}

pub fn same_type<T>(_: &T, _: &T) {}

pub fn command(_: CommandRef) {}

pub fn query_result<T, S: BernValue>(_: &QueryRef<T, S>) -> S::Ref {
    S::reference()
}

pub fn query_empty<T: EmptyResult, S>(_: &QueryRef<T, S>) {}

pub fn enum_value<E: BernEnum>(_: &E) {}

pub fn assert_value<T: BernValue>() {}

pub fn media_source<S: SourceBinding>(_: &S) {}

pub fn player(_: &PlayerRef) {}

pub fn feature<F: crate::Features>(_: &F) {}

pub fn features<F: crate::Features>() {}

/// The hosting window's UI state, as `window.idle` reads it.
pub struct WindowState {
    /// Whether the hosting window is currently full screen.
    pub fullscreen: <bool as BernValue>::Ref,
    /// Whether the window had no input for its `idle_after` seconds.
    pub idle: <bool as BernValue>::Ref,
    /// Whether the pointer is currently inside the hosting window.
    pub hovered: <bool as BernValue>::Ref,
    /// The size of the window's width, by the breakpoints of `[layouts]`:
    /// exactly one is true.
    pub compact: <bool as BernValue>::Ref,
    pub medium: <bool as BernValue>::Ref,
    pub expanded: <bool as BernValue>::Ref,
    pub large: <bool as BernValue>::Ref,
    /// Whether the window is shorter than the compact breakpoint, as a
    /// phone on its side.
    pub short: <bool as BernValue>::Ref,
    /// A split view shows its sidebar as a navigation rail.
    pub rail: <bool as BernValue>::Ref,
    /// A foldable open with its fold down the middle.
    pub unfolded: <bool as BernValue>::Ref,
    /// A foldable resting half open with its fold across.
    pub tabletop: <bool as BernValue>::Ref,
    /// How far from the window's left edge a foldable's fold lies.
    pub fold: <f64 as BernValue>::Ref,
    /// Whether the window is a television's.
    pub tv: <bool as BernValue>::Ref,
    /// Whether this target is a watch, independent of its screen width.
    pub watch: <bool as BernValue>::Ref,
    /// Build-time availability of a web document engine.
    pub webview: <bool as BernValue>::Ref,
    /// Whether the application's `MenuBar` shows in a system menu bar,
    /// known when the application is built for a platform.
    pub menu_bar: <bool as BernValue>::Ref,
    /// Whether a hardware keyboard is connected; always on a computer.
    pub keyboard: <bool as BernValue>::Ref,
    /// The host has a direct touch screen, not merely a trackpad.
    pub touch: <bool as BernValue>::Ref,
    /// Whether the host reports a low-RAM device (e.g. Android `ActivityManager.isLowRamDevice`).
    pub low_ram: <bool as BernValue>::Ref,
    /// `version` of `[app]` in `Bern.toml`.
    pub app_version: <String as BernValue>::Ref,
    /// Instance key of the hosting window (`""` for single-instance windows).
    pub key: <String as BernValue>::Ref,
}

pub fn window() -> WindowState {
    WindowState {
        fullscreen: bool::reference(),
        idle: bool::reference(),
        hovered: bool::reference(),
        compact: bool::reference(),
        medium: bool::reference(),
        expanded: bool::reference(),
        large: bool::reference(),
        short: bool::reference(),
        rail: bool::reference(),
        unfolded: bool::reference(),
        tabletop: bool::reference(),
        fold: f64::reference(),
        tv: bool::reference(),
        watch: bool::reference(),
        webview: bool::reference(),
        menu_bar: bool::reference(),
        keyboard: bool::reference(),
        touch: bool::reference(),
        low_ram: bool::reference(),
        app_version: String::reference(),
        key: String::reference(),
    }
}
