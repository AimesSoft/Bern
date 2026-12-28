//! Strongly-typed, domain-split visual kit contract for `bern-gpui`.
//!
//! Every visual surface in `bern-gpui` delegates through the active
//! [`GpuiKit`] implementation returned by [`active`]. All 15 domain traits
//! intentionally provide **no** implicit default method bodies: a custom kit
//! must either implement a domain explicitly or opt into forwarding that
//! domain to [`DefaultKit`] via [`crate::delegate_gpui_kit!`].

use crate::behaviors::{ColorPickerProps, ShortcutInputProps, SliderProps};
use crate::chrome::Frame;
use crate::content::{TextProps, TextStyle};
use crate::controls::{ButtonProps, IconButtonProps, InputProps, PickerStyle, SwitchProps};
use crate::ctx::{Act, Commit, Content, Ctx, Field, Model, Press};
use crate::extra::{
    AlertActionSpec, AvatarProps, BannerProps, BottomSheetProps, DatePickerProps, NumberInputProps,
    ReorderableProps, SplitPaneProps, TimePickerProps, TooltipProps, TreeViewProps,
};
use crate::form::{FormProps, SectionProps};
use crate::layout::{AccordionProps, PreviewProps, Style};
use crate::look::{ControlStyle, Shape};
use crate::menus::{MenuEntry, MenuProps};
use crate::overlay::{Entry as MenuButtonEntry, ModalProps, PopoverProps, SplitProps};
use crate::protocol::Value;
use crate::search::{SearchItemProps, SearchProps};
use crate::skeleton::SkeletonProps;
use crate::table::{TableColumnDef, TableMenuFn, TableProps, TableRowData};
use crate::theme::Theme;
use crate::{AppDef, El, StartEngine};
use gpui::{App, AssetSource, Div, Rgba, SharedString, Stateful, Window, WindowButtonLayout};
use std::borrow::Cow;
use std::rc::Rc;
use std::sync::OnceLock;

/// Static metadata describing a registered [`GpuiKit`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KitDescriptor {
    /// Stable kit identifier (e.g. `"default"`, `"md3e"`).
    pub id: &'static str,
    /// Human-readable display name.
    pub name: &'static str,
    /// Semantic version string.
    pub version: &'static str,
    /// Domain trait names explicitly delegated to [`DefaultKit`], if any.
    pub delegated_domains: &'static [&'static str],
}

/// Color tokens used by the in-window desktop menu bar on Windows and Linux.
#[derive(Clone, Copy, Debug)]
pub struct MenuBarPalette {
    pub bar_bg: Rgba,
    pub fg: Rgba,
    pub fg_muted: Rgba,
    pub fg_disabled: Rgba,
    pub bar_border: Rgba,
    pub menu_bg: Rgba,
    pub menu_border: Rgba,
    pub divider: Rgba,
    pub bar_hover: Rgba,
    pub bar_active: Rgba,
    pub item_hover: Rgba,
    pub check: Rgba,
}

/// Callback invoked by an in-window close confirmation overlay (`0 = save`,
/// `1 = discard`, `2 = cancel`).
pub type CloseDecisionFn = Rc<dyn Fn(u32, &mut Window, &mut App)>;

/// Adapter wrapping a boxed dynamic [`AssetSource`] for `gpui::Application::with_assets`.
pub struct BoxedAssetSource(pub Box<dyn AssetSource>);

impl AssetSource for BoxedAssetSource {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        self.0.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        self.0.list(path)
    }
}

/// Domain 1: application bootstrap, assets, dynamic theme sync, role color
/// projection, and desktop menu bar chrome.
pub trait ThemeKit: Send + Sync {
    fn init_app(&self, brand_seed: Option<(u8, u8, u8)>, cx: &mut App);
    fn asset_source(&self, icons: &'static [(&'static str, &'static str)]) -> Box<dyn AssetSource>;
    fn sync_window_theme(
        &self,
        dark: bool,
        seed: Option<(u8, u8, u8)>,
        window: &mut Window,
        cx: &mut App,
    );
    fn resolve_role_color(&self, theme: &Theme, role: &str) -> Option<Rgba>;
    fn menu_bar_palette(&self, dark: bool, seed: Option<(u8, u8, u8)>) -> MenuBarPalette;
    fn render_menu_bar_panel(&self, palette: &MenuBarPalette, list: El) -> El;
}

/// Domain 2: semantic icon rendering.
pub trait IconKit: Send + Sync {
    fn render_icon(&self, name: &str, size: f32, color: Rgba) -> El;
}

/// Domain 3: custom desktop window title bar on Windows and Linux (macOS
/// always keeps native `NSToolbar` and system window controls).
pub trait ChromeKit: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    fn platform_bar(
        &self,
        c: &Ctx,
        frame: Frame,
        bar: Div,
        title: &str,
        hidden: bool,
        layout: Option<WindowButtonLayout>,
        window: &Window,
    ) -> El;
}

/// Domain 4: core interactive form controls.
pub trait ControlKit: Send + Sync {
    fn button(&self, c: &Ctx, id: &'static str, props: ButtonProps, action: Option<Act>) -> El;
    fn button_with(
        &self,
        c: &Ctx,
        id: &'static str,
        props: ButtonProps,
        action: Option<Act>,
        content: Content<'_>,
    ) -> El;
    fn icon_button(
        &self,
        c: &Ctx,
        id: &'static str,
        icon: &'static str,
        props: IconButtonProps,
        action: Option<Act>,
    ) -> El;
    fn switch(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SwitchProps,
    ) -> El;
    #[allow(clippy::too_many_arguments)]
    fn picker(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        label_hidden: bool,
        model: Model,
        options: Vec<(Value, String)>,
        style: PickerStyle,
        shape: Shape,
        height: Option<f32>,
    ) -> El;
    fn text_input(
        &self,
        c: &Ctx,
        id: &str,
        props: InputProps,
        field: Field,
        submit: Option<Act>,
    ) -> El;
    fn text_input_controlled(&self, c: &Ctx, id: &str, props: InputProps, model: Model) -> El;
    #[allow(clippy::too_many_arguments)]
    fn drop_area(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        files: &'static str,
        opens: bool,
        field: Field,
        over: Option<Field>,
        action: Option<Act>,
        children: Vec<El>,
    ) -> El;
}

/// Domain 5: typography, labels, and progress indicators.
pub trait ContentKit: Send + Sync {
    fn text(&self, c: &Ctx, content: String, props: TextProps) -> El;
    #[allow(clippy::too_many_arguments)]
    fn label(
        &self,
        c: &Ctx,
        title: String,
        icon: Option<&'static str>,
        style: TextStyle,
        color: Option<&'static str>,
        font_size: Option<f32>,
        icon_only: bool,
    ) -> El;
    fn progress_ring(&self, c: &Ctx, value: f64, total: f64, width: f32, stroke: f32) -> El;
    fn progress(&self, c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El;
}

/// Domain 6: interactive behavior controls.
pub trait BehaviorKit: Send + Sync {
    fn slider(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SliderProps,
    ) -> El;
    fn color_picker(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: ColorPickerProps,
    ) -> El;
    fn shortcut_input(
        &self,
        c: &Ctx,
        id: &'static str,
        current: String,
        props: ShortcutInputProps,
        choose: Commit,
    ) -> El;
    fn toast(
        &self,
        c: &Ctx,
        content: String,
        icon: Option<&'static str>,
        key: Option<String>,
        duration: Option<f64>,
    ) -> El;
}

/// Domain 7: forms and grouped sections.
pub trait FormKit: Send + Sync {
    fn form(&self, c: &Ctx, props: FormProps, title: Option<String>, children: Vec<El>) -> El;
    fn section(
        &self,
        c: &Ctx,
        title: Option<String>,
        footer: Option<String>,
        props: SectionProps,
        rows: Vec<El>,
    ) -> El;
}

/// Domain 8: structural and styled layout widgets.
pub trait LayoutKit: Send + Sync {
    fn divider(&self, c: &Ctx) -> El;
    fn list(&self, c: &Ctx, children: Vec<El>) -> El;
    fn inspector(
        &self,
        c: &Ctx,
        presented: Field,
        width: Option<f32>,
        body: El,
        panel: Vec<El>,
    ) -> El;
    #[allow(clippy::too_many_arguments)]
    fn tabs(
        &self,
        c: &Ctx,
        id: &'static str,
        tabs: Vec<(Value, String, Option<&'static str>, bool)>,
        selected: Value,
        model: Model,
        content: Vec<El>,
        accessory: Option<Vec<El>>,
    ) -> El;
    fn preview_list(
        &self,
        c: &Ctx,
        id: &str,
        items: Vec<Value>,
        key: usize,
        props: PreviewProps,
        row: &dyn Fn(&Ctx, Value) -> Vec<El>,
    ) -> El;
    fn accordion(&self, c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El;
}

/// Domain 9: menus, context menus, and control groups.
pub trait MenuKit: Send + Sync {
    fn menu(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        props: MenuProps,
        entries: Vec<MenuEntry>,
    ) -> El;
    fn context_menu(
        &self,
        c: &Ctx,
        id: &'static str,
        button: &dyn Fn(&Ctx) -> El,
        entries: Vec<MenuEntry>,
    ) -> El;
    fn entry_list(
        &self,
        c: &Ctx,
        target: &str,
        entries: Vec<MenuEntry>,
        hide_disabled: bool,
    ) -> Stateful<Div>;
    fn control_group(&self, c: &Ctx, height: Option<f32>, children: Vec<El>) -> El;
}

/// Domain 10: navigation stacks, sidebars, and detail panes.
pub trait NavigationKit: Send + Sync {
    fn navigation(
        &self,
        c: &Ctx,
        id: Option<&'static str>,
        path: Field,
        depth: usize,
        title: Option<String>,
        content: Vec<El>,
    ) -> El;
    fn nav_link(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        route: Value,
        children: Vec<El>,
    ) -> El;
    fn sidebar(
        &self,
        c: &Ctx,
        width: Option<f32>,
        header: Vec<El>,
        items: Vec<El>,
        footer: Vec<El>,
        style: Option<&'static Style>,
    ) -> El;
    fn sidebar_item(
        &self,
        c: &Ctx,
        value: Value,
        label: String,
        icon: Option<&'static str>,
        badge: Option<i64>,
        style: Option<&'static ControlStyle>,
    ) -> El;
    fn detail(
        &self,
        c: &Ctx,
        title: Option<String>,
        collapsed: Option<Field>,
        content: Vec<El>,
        footer: Vec<El>,
        style: Option<&'static Style>,
    ) -> El;
}

/// Domain 11: popovers, dropdown panels, modals, and split buttons.
pub trait OverlayKit: Send + Sync {
    fn modal_corner(&self) -> f32;
    fn popup_corner(&self) -> f32;
    fn panel_with(
        &self,
        c: &Ctx,
        target: &str,
        content: El,
        dismiss: Option<Press>,
        style: Option<&'static Style>,
        placement: Option<&'static str>,
    ) -> El;
    fn popover_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        props: PopoverProps,
        content: &mut dyn FnMut() -> Vec<El>,
    ) -> El;
    fn menu_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        shape: Shape,
        height: Option<f32>,
        items: Vec<MenuButtonEntry>,
    ) -> El;
    fn modal(&self, c: &Ctx, props: ModalProps, content: Vec<El>) -> El;
    fn split_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SplitProps,
        content: &mut dyn FnMut() -> Vec<El>,
    ) -> El;
}

/// Domain 12: search fields, search palettes, and toolbars.
pub trait SearchKit: Send + Sync {
    fn search(
        &self,
        c: &Ctx,
        id: &'static str,
        field: Field,
        props: SearchProps,
        submit: Option<Act>,
        results: Option<Content<'_>>,
    ) -> El;
    fn search_item(
        &self,
        c: &Ctx,
        id: &'static str,
        props: SearchItemProps,
        action: Option<Act>,
        content: Option<Vec<El>>,
    ) -> El;
    fn toolbar(&self, c: &Ctx, leading: Vec<El>, trailing: Vec<El>) -> El;
}

/// Domain 13: data tables.
pub trait TableKit: Send + Sync {
    #[allow(clippy::too_many_arguments)]
    fn table(
        &self,
        c: &Ctx,
        id: &'static str,
        props: TableProps,
        rows: Vec<TableRowData>,
        columns: Vec<TableColumnDef>,
        var_name: &'static str,
        primary: Option<Act>,
        menu: Option<TableMenuFn>,
    ) -> El;
}

/// Domain 14: extended high-level controls (all 15 widgets).
pub trait ExtraKit: Send + Sync {
    fn tooltip(&self, c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El;
    fn banner(&self, c: &Ctx, props: BannerProps, dismiss: Option<Act>, actions: Vec<El>) -> El;
    #[allow(clippy::too_many_arguments)]
    fn disclosure(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        model: Option<Model>,
        then: Option<Act>,
        children: &mut dyn FnMut() -> Vec<El>,
    ) -> El;
    fn number_input(&self, c: &Ctx, id: &'static str, props: NumberInputProps, model: Model) -> El;
    fn alert(
        &self,
        c: &Ctx,
        title: String,
        message: Option<String>,
        actions: Vec<AlertActionSpec>,
        dismiss: Option<Act>,
    ) -> El;
    fn date_picker(&self, c: &Ctx, id: &'static str, props: DatePickerProps, model: Model) -> El;
    fn time_picker(&self, c: &Ctx, id: &'static str, props: TimePickerProps, model: Model) -> El;
    fn empty_state(
        &self,
        c: &Ctx,
        title: String,
        message: Option<String>,
        icon: Option<&'static str>,
        actions: Vec<El>,
    ) -> El;
    fn badge(&self, c: &Ctx, content: String, tone: &'static str, icon: Option<&'static str>)
    -> El;
    fn avatar(&self, c: &Ctx, props: AvatarProps) -> El;
    fn tree_view(
        &self,
        c: &Ctx,
        id: &'static str,
        props: TreeViewProps,
        items: Vec<Value>,
        row: &dyn Fn(&Ctx, Value) -> El,
        action: Option<Act>,
    ) -> El;
    fn split_pane(
        &self,
        c: &Ctx,
        key: &'static str,
        props: SplitPaneProps,
        first: El,
        second: El,
    ) -> El;
    fn reorderable(
        &self,
        c: &Ctx,
        id: &'static str,
        props: ReorderableProps,
        items: Vec<Value>,
        row: &dyn Fn(&Ctx, Value) -> Vec<El>,
        on_move: Option<Act>,
    ) -> El;
    fn bottom_sheet(
        &self,
        c: &Ctx,
        props: BottomSheetProps,
        children: Vec<El>,
        dismiss: Option<Act>,
    ) -> El;
    fn refreshable(
        &self,
        c: &Ctx,
        id: &'static str,
        refreshing: bool,
        child: El,
        on_refresh: Option<Act>,
    ) -> El;
}

/// Domain 15: skeletons, window close confirmation, query states, and media controls.
pub trait MiscKit: Send + Sync {
    fn skeleton(&self, c: &Ctx, props: SkeletonProps) -> El;
    fn close_dialog_overlay(
        &self,
        c: &Ctx,
        message: String,
        can_save: bool,
        decide: CloseDecisionFn,
    ) -> El;
    fn query_loading(&self, c: &Ctx, id: &str, label: String) -> El;
    fn query_failed(&self, c: &Ctx, id: &str, label: String, retry: Press) -> El;
    fn query_empty(&self, c: &Ctx, icon: &'static str, label: String) -> El;
    fn media_control_bar(&self, c: &Ctx, id: &'static str, player: &str) -> El;
}

/// Root visual kit trait combining all 15 domain contracts.
pub trait GpuiKit:
    ThemeKit
    + IconKit
    + ChromeKit
    + ControlKit
    + ContentKit
    + BehaviorKit
    + FormKit
    + LayoutKit
    + MenuKit
    + NavigationKit
    + OverlayKit
    + SearchKit
    + TableKit
    + ExtraKit
    + MiscKit
    + Send
    + Sync
    + 'static
{
    fn descriptor(&self) -> KitDescriptor;

    /// Called by the Bern GPUI host immediately before creating the platform
    /// backend when running an application (never called by `Default::default()`
    /// or unit tests). Kits may configure process-wide runtime defaults here.
    fn configure_runtime(&self) {}

    /// Called by the Bern GPUI host on the UI main thread after the main event
    /// loop is running and initial engine/GPU/background threads have been
    /// spawned (never called by `Default::default()` or unit tests).
    fn on_main_loop_ready(&self) {}
}

/// Preferred wgpu backend selection policy that a [`GpuiKit`] can request as
/// its process-wide default before the GPU context is created. Explicit
/// environment variables (`BERN_WGPU_BACKEND`) always take precedence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WgpuBackendPolicy {
    #[default]
    Auto,
    Gl,
    Vulkan,
    VulkanFirst,
}

/// Configure Linux GPUI/wgpu process-wide defaults without mutating process
/// environment variables. Explicit environment variables always override these
/// defaults. No-op on non-Linux targets or when the `linux` feature is disabled.
#[allow(unused_variables)]
pub fn configure_linux_runtime_defaults(
    backend: WgpuBackendPolicy,
    async_present: bool,
    refresh_aware_frame_pacing: bool,
    async_presenter_thread_init: Option<fn()>,
) {
    #[cfg(all(any(target_os = "linux", target_os = "freebsd"), feature = "linux"))]
    {
        let pref = match backend {
            WgpuBackendPolicy::Auto => gpui_linux::WgpuBackendPreference::Auto,
            WgpuBackendPolicy::Gl => gpui_linux::WgpuBackendPreference::Gl,
            WgpuBackendPolicy::Vulkan => gpui_linux::WgpuBackendPreference::Vulkan,
            WgpuBackendPolicy::VulkanFirst => gpui_linux::WgpuBackendPreference::VulkanFirst,
        };
        gpui_linux::set_default_wgpu_backend_preference(pref);
        gpui_linux::set_default_async_present(async_present);
        gpui_linux::set_default_refresh_aware_pacing(refresh_aware_frame_pacing);
        if let Some(hook) = async_presenter_thread_init {
            gpui_linux::set_async_presenter_thread_init(hook);
        }
    }
}

/// Bern's built-in visual specification backed by `bern-surface`.
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultKit;

impl GpuiKit for DefaultKit {
    fn descriptor(&self) -> KitDescriptor {
        KitDescriptor {
            id: "default",
            name: "Bern Default",
            version: env!("CARGO_PKG_VERSION"),
            delegated_domains: &[],
        }
    }
}

impl ThemeKit for DefaultKit {
    fn init_app(&self, _brand_seed: Option<(u8, u8, u8)>, cx: &mut App) {
        gpui_base::init(cx);
    }

    fn asset_source(&self, icons: &'static [(&'static str, &'static str)]) -> Box<dyn AssetSource> {
        Box::new(crate::icons::Assets(icons))
    }

    fn sync_window_theme(
        &self,
        _dark: bool,
        _seed: Option<(u8, u8, u8)>,
        _window: &mut Window,
        _cx: &mut App,
    ) {
    }

    fn resolve_role_color(&self, _theme: &Theme, _role: &str) -> Option<Rgba> {
        None
    }

    fn menu_bar_palette(&self, dark: bool, seed: Option<(u8, u8, u8)>) -> MenuBarPalette {
        let theme = crate::theme::of(dark, seed);
        MenuBarPalette {
            bar_bg: theme.color("surface.panel"),
            fg: theme.color("text.primary"),
            fg_muted: theme.color("text.secondary"),
            fg_disabled: theme.color("disabled.foreground"),
            bar_border: theme.color("separator"),
            menu_bg: theme.color("popup.surface"),
            menu_border: theme.color("popup.border"),
            divider: theme.color("separator"),
            bar_hover: theme.color("hover.overlay"),
            bar_active: theme.color("pressed.overlay"),
            item_hover: theme.color("hover.overlay"),
            check: theme.color("accent"),
        }
    }

    fn render_menu_bar_panel(&self, palette: &MenuBarPalette, list: El) -> El {
        crate::bar::default_menu_bar_panel(palette, list)
    }
}

impl IconKit for DefaultKit {
    fn render_icon(&self, name: &str, size: f32, color: Rgba) -> El {
        crate::icons::default_render_icon(name, size, color)
    }
}

impl ChromeKit for DefaultKit {
    fn platform_bar(
        &self,
        c: &Ctx,
        frame: Frame,
        bar: Div,
        title: &str,
        hidden: bool,
        layout: Option<WindowButtonLayout>,
        window: &Window,
    ) -> El {
        crate::chrome::default_platform_bar(c, frame, bar, title, hidden, layout, window)
    }
}

impl ControlKit for DefaultKit {
    fn button(&self, c: &Ctx, id: &'static str, props: ButtonProps, action: Option<Act>) -> El {
        crate::controls::default_button(c, id, props, action)
    }

    fn button_with(
        &self,
        c: &Ctx,
        id: &'static str,
        props: ButtonProps,
        action: Option<Act>,
        content: Content<'_>,
    ) -> El {
        crate::controls::default_button_with(c, id, props, action, content)
    }

    fn icon_button(
        &self,
        c: &Ctx,
        id: &'static str,
        icon: &'static str,
        props: IconButtonProps,
        action: Option<Act>,
    ) -> El {
        crate::controls::default_icon_button(c, id, icon, props, action)
    }

    fn switch(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SwitchProps,
    ) -> El {
        crate::controls::default_switch(c, id, label, model, props)
    }

    fn picker(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        label_hidden: bool,
        model: Model,
        options: Vec<(Value, String)>,
        style: PickerStyle,
        shape: Shape,
        height: Option<f32>,
    ) -> El {
        crate::controls::default_picker(
            c,
            id,
            label,
            label_hidden,
            model,
            options,
            style,
            shape,
            height,
        )
    }

    fn text_input(
        &self,
        c: &Ctx,
        id: &str,
        props: InputProps,
        field: Field,
        submit: Option<Act>,
    ) -> El {
        crate::controls::default_text_input(c, id, props, field, submit)
    }

    fn text_input_controlled(&self, c: &Ctx, id: &str, props: InputProps, model: Model) -> El {
        crate::controls::default_text_input_controlled(c, id, props, model)
    }

    fn drop_area(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        files: &'static str,
        opens: bool,
        field: Field,
        over: Option<Field>,
        action: Option<Act>,
        children: Vec<El>,
    ) -> El {
        crate::controls::default_drop_area(
            c, id, label, files, opens, field, over, action, children,
        )
    }
}

impl ContentKit for DefaultKit {
    fn text(&self, c: &Ctx, content: String, props: TextProps) -> El {
        crate::content::default_text(c, content, props)
    }

    fn label(
        &self,
        c: &Ctx,
        title: String,
        icon: Option<&'static str>,
        style: TextStyle,
        color: Option<&'static str>,
        font_size: Option<f32>,
        icon_only: bool,
    ) -> El {
        crate::content::default_label(c, title, icon, style, color, font_size, icon_only)
    }

    fn progress_ring(&self, c: &Ctx, value: f64, total: f64, width: f32, stroke: f32) -> El {
        crate::content::default_progress_ring(c, value, total, width, stroke)
    }

    fn progress(&self, c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El {
        crate::content::default_progress(c, value, label)
    }
}

impl BehaviorKit for DefaultKit {
    fn slider(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SliderProps,
    ) -> El {
        crate::behaviors::default_slider(c, id, label, model, props)
    }

    fn color_picker(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: ColorPickerProps,
    ) -> El {
        crate::behaviors::default_color_picker(c, id, label, model, props)
    }

    fn shortcut_input(
        &self,
        c: &Ctx,
        id: &'static str,
        current: String,
        props: ShortcutInputProps,
        choose: Commit,
    ) -> El {
        crate::behaviors::default_shortcut_input(c, id, current, props, choose)
    }

    fn toast(
        &self,
        c: &Ctx,
        content: String,
        icon: Option<&'static str>,
        key: Option<String>,
        duration: Option<f64>,
    ) -> El {
        crate::behaviors::default_toast(c, content, icon, key, duration)
    }
}

impl FormKit for DefaultKit {
    fn form(&self, c: &Ctx, props: FormProps, title: Option<String>, children: Vec<El>) -> El {
        crate::form::default_form(c, props, title, children)
    }

    fn section(
        &self,
        c: &Ctx,
        title: Option<String>,
        footer: Option<String>,
        props: SectionProps,
        rows: Vec<El>,
    ) -> El {
        crate::form::default_section(c, title, footer, props, rows)
    }
}

impl LayoutKit for DefaultKit {
    fn divider(&self, c: &Ctx) -> El {
        crate::layout::default_divider(c)
    }

    fn list(&self, c: &Ctx, children: Vec<El>) -> El {
        crate::layout::default_list(c, children)
    }

    fn inspector(
        &self,
        c: &Ctx,
        presented: Field,
        width: Option<f32>,
        body: El,
        panel: Vec<El>,
    ) -> El {
        crate::layout::default_inspector(c, presented, width, body, panel)
    }

    fn tabs(
        &self,
        c: &Ctx,
        id: &'static str,
        tabs: Vec<(Value, String, Option<&'static str>, bool)>,
        selected: Value,
        model: Model,
        content: Vec<El>,
        accessory: Option<Vec<El>>,
    ) -> El {
        crate::layout::default_tabs(c, id, tabs, selected, model, content, accessory)
    }

    fn preview_list(
        &self,
        c: &Ctx,
        id: &str,
        items: Vec<Value>,
        key: usize,
        props: PreviewProps,
        row: &dyn Fn(&Ctx, Value) -> Vec<El>,
    ) -> El {
        crate::layout::default_preview_list(c, id, items, key, props, row)
    }

    fn accordion(&self, c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El {
        crate::layout::default_accordion(c, props, columns)
    }
}

impl MenuKit for DefaultKit {
    fn menu(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        props: MenuProps,
        entries: Vec<MenuEntry>,
    ) -> El {
        crate::menus::default_menu(c, id, label, props, entries)
    }

    fn context_menu(
        &self,
        c: &Ctx,
        id: &'static str,
        button: &dyn Fn(&Ctx) -> El,
        entries: Vec<MenuEntry>,
    ) -> El {
        crate::menus::default_context_menu(c, id, button, entries)
    }

    fn entry_list(
        &self,
        c: &Ctx,
        target: &str,
        entries: Vec<MenuEntry>,
        hide_disabled: bool,
    ) -> Stateful<Div> {
        crate::menus::default_entry_list(c, target, entries, hide_disabled)
    }

    fn control_group(&self, c: &Ctx, height: Option<f32>, children: Vec<El>) -> El {
        crate::menus::default_control_group(c, height, children)
    }
}

impl NavigationKit for DefaultKit {
    fn navigation(
        &self,
        c: &Ctx,
        id: Option<&'static str>,
        path: Field,
        depth: usize,
        title: Option<String>,
        content: Vec<El>,
    ) -> El {
        crate::navigation::default_navigation(c, id, path, depth, title, content)
    }

    fn nav_link(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        route: Value,
        children: Vec<El>,
    ) -> El {
        crate::navigation::default_nav_link(c, id, label, route, children)
    }

    fn sidebar(
        &self,
        c: &Ctx,
        width: Option<f32>,
        header: Vec<El>,
        items: Vec<El>,
        footer: Vec<El>,
        style: Option<&'static Style>,
    ) -> El {
        crate::navigation::default_sidebar(c, width, header, items, footer, style)
    }

    fn sidebar_item(
        &self,
        c: &Ctx,
        value: Value,
        label: String,
        icon: Option<&'static str>,
        badge: Option<i64>,
        style: Option<&'static ControlStyle>,
    ) -> El {
        crate::navigation::default_sidebar_item(c, value, label, icon, badge, style)
    }

    fn detail(
        &self,
        c: &Ctx,
        title: Option<String>,
        collapsed: Option<Field>,
        content: Vec<El>,
        footer: Vec<El>,
        style: Option<&'static Style>,
    ) -> El {
        crate::navigation::default_detail(c, title, collapsed, content, footer, style)
    }
}

impl OverlayKit for DefaultKit {
    fn modal_corner(&self) -> f32 {
        bern_surface::controls::overlay::MODAL_CORNER
    }

    fn popup_corner(&self) -> f32 {
        bern_surface::controls::overlay::POPUP_CORNER
    }

    fn panel_with(
        &self,
        c: &Ctx,
        target: &str,
        content: El,
        dismiss: Option<Press>,
        style: Option<&'static Style>,
        placement: Option<&'static str>,
    ) -> El {
        crate::overlay::default_panel_with(c, target, content, dismiss, style, placement)
    }

    fn popover_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        props: PopoverProps,
        content: &mut dyn FnMut() -> Vec<El>,
    ) -> El {
        crate::overlay::default_popover_button(c, id, label, icon, props, content)
    }

    fn menu_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        shape: Shape,
        height: Option<f32>,
        items: Vec<MenuButtonEntry>,
    ) -> El {
        crate::overlay::default_menu_button(c, id, label, shape, height, items)
    }

    fn modal(&self, c: &Ctx, props: ModalProps, content: Vec<El>) -> El {
        crate::overlay::default_modal(c, props, content)
    }

    fn split_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SplitProps,
        content: &mut dyn FnMut() -> Vec<El>,
    ) -> El {
        crate::overlay::default_split_button(c, id, label, model, props, content)
    }
}

impl SearchKit for DefaultKit {
    fn search(
        &self,
        c: &Ctx,
        id: &'static str,
        field: Field,
        props: SearchProps,
        submit: Option<Act>,
        results: Option<Content<'_>>,
    ) -> El {
        crate::search::default_search(c, id, field, props, submit, results)
    }

    fn search_item(
        &self,
        c: &Ctx,
        id: &'static str,
        props: SearchItemProps,
        action: Option<Act>,
        content: Option<Vec<El>>,
    ) -> El {
        crate::search::default_search_item(c, id, props, action, content)
    }

    fn toolbar(&self, c: &Ctx, leading: Vec<El>, trailing: Vec<El>) -> El {
        crate::search::default_toolbar(c, leading, trailing)
    }
}

impl TableKit for DefaultKit {
    fn table(
        &self,
        c: &Ctx,
        id: &'static str,
        props: TableProps,
        rows: Vec<TableRowData>,
        columns: Vec<TableColumnDef>,
        var_name: &'static str,
        primary: Option<Act>,
        menu: Option<TableMenuFn>,
    ) -> El {
        crate::table::default_table(c, id, props, rows, columns, var_name, primary, menu)
    }
}

impl ExtraKit for DefaultKit {
    fn tooltip(&self, c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
        crate::extra::default_tooltip(c, key, props, child)
    }

    fn banner(&self, c: &Ctx, props: BannerProps, dismiss: Option<Act>, actions: Vec<El>) -> El {
        crate::extra::default_banner(c, props, dismiss, actions)
    }

    fn disclosure(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        model: Option<Model>,
        then: Option<Act>,
        children: &mut dyn FnMut() -> Vec<El>,
    ) -> El {
        crate::extra::default_disclosure(c, id, label, icon, model, then, children)
    }

    fn number_input(&self, c: &Ctx, id: &'static str, props: NumberInputProps, model: Model) -> El {
        crate::extra::default_number_input(c, id, props, model)
    }

    fn alert(
        &self,
        c: &Ctx,
        title: String,
        message: Option<String>,
        actions: Vec<AlertActionSpec>,
        dismiss: Option<Act>,
    ) -> El {
        crate::extra::default_alert(c, title, message, actions, dismiss)
    }

    fn date_picker(&self, c: &Ctx, id: &'static str, props: DatePickerProps, model: Model) -> El {
        crate::extra::default_date_picker(c, id, props, model)
    }

    fn time_picker(&self, c: &Ctx, id: &'static str, props: TimePickerProps, model: Model) -> El {
        crate::extra::default_time_picker(c, id, props, model)
    }

    fn empty_state(
        &self,
        c: &Ctx,
        title: String,
        message: Option<String>,
        icon: Option<&'static str>,
        actions: Vec<El>,
    ) -> El {
        crate::extra::default_empty_state(c, title, message, icon, actions)
    }

    fn badge(
        &self,
        c: &Ctx,
        content: String,
        tone: &'static str,
        icon: Option<&'static str>,
    ) -> El {
        crate::extra::default_badge(c, content, tone, icon)
    }

    fn avatar(&self, c: &Ctx, props: AvatarProps) -> El {
        crate::extra::default_avatar(c, props)
    }

    fn tree_view(
        &self,
        c: &Ctx,
        id: &'static str,
        props: TreeViewProps,
        items: Vec<Value>,
        row: &dyn Fn(&Ctx, Value) -> El,
        action: Option<Act>,
    ) -> El {
        crate::extra::default_tree_view(c, id, props, items, row, action)
    }

    fn split_pane(
        &self,
        c: &Ctx,
        key: &'static str,
        props: SplitPaneProps,
        first: El,
        second: El,
    ) -> El {
        crate::extra::default_split_pane(c, key, props, first, second)
    }

    fn reorderable(
        &self,
        c: &Ctx,
        id: &'static str,
        props: ReorderableProps,
        items: Vec<Value>,
        row: &dyn Fn(&Ctx, Value) -> Vec<El>,
        on_move: Option<Act>,
    ) -> El {
        crate::extra::default_reorderable(c, id, props, items, row, on_move)
    }

    fn bottom_sheet(
        &self,
        c: &Ctx,
        props: BottomSheetProps,
        children: Vec<El>,
        dismiss: Option<Act>,
    ) -> El {
        crate::extra::default_bottom_sheet(c, props, children, dismiss)
    }

    fn refreshable(
        &self,
        c: &Ctx,
        id: &'static str,
        refreshing: bool,
        child: El,
        on_refresh: Option<Act>,
    ) -> El {
        crate::extra::default_refreshable(c, id, refreshing, child, on_refresh)
    }
}

impl MiscKit for DefaultKit {
    fn skeleton(&self, c: &Ctx, props: SkeletonProps) -> El {
        crate::skeleton::default_skeleton(c, props)
    }

    fn close_dialog_overlay(
        &self,
        c: &Ctx,
        message: String,
        can_save: bool,
        decide: CloseDecisionFn,
    ) -> El {
        crate::windows::default_close_dialog_overlay(c, message, can_save, decide)
    }

    fn query_loading(&self, c: &Ctx, id: &str, label: String) -> El {
        crate::query::default_query_loading(c, id, label)
    }

    fn query_failed(&self, c: &Ctx, id: &str, label: String, retry: Press) -> El {
        crate::query::default_query_failed(c, id, label, retry)
    }

    fn query_empty(&self, c: &Ctx, icon: &'static str, label: String) -> El {
        crate::query::default_query_empty(c, icon, label)
    }

    fn media_control_bar(&self, c: &Ctx, id: &'static str, player: &str) -> El {
        crate::media::default_media_control_bar(c, id, player)
    }
}

static ACTIVE_KIT: OnceLock<&'static dyn GpuiKit> = OnceLock::new();
static DEFAULT_KIT: DefaultKit = DefaultKit;

/// Return the currently active [`GpuiKit`], falling back to [`DefaultKit`]
/// when no kit has been explicitly registered (e.g. in unit tests).
#[inline]
pub fn active() -> &'static dyn GpuiKit {
    ACTIVE_KIT.get().copied().unwrap_or(&DEFAULT_KIT)
}

/// Register `K` as the process-wide active kit. Subsequent calls after a kit
/// is already installed are ignored.
pub fn install<K: GpuiKit + Default>() {
    let _ = ACTIVE_KIT.get_or_init(|| Box::leak(Box::new(K::default())));
}

/// Register `K` as the active [`GpuiKit`] and start the Bern GPUI host loop.
pub fn run_with_kit<K: GpuiKit + Default>(def: AppDef, start: StartEngine) {
    install::<K>();
    let def: &'static AppDef = Box::leak(Box::new(def));
    crate::host::run(def, start);
}

/// Explicitly delegate one or more [`GpuiKit`] domain traits on a kit type to
/// [`DefaultKit`].
///
/// ```ignore
/// bern_gpui::delegate_gpui_kit!(MyKit, TableKit, FormKit);
/// ```
#[macro_export]
macro_rules! delegate_gpui_kit {
    ($kit:ty, $($domain:ident),+ $(,)?) => {
        $(
            $crate::__delegate_gpui_kit_domain!($kit, $domain);
        )+
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __delegate_gpui_kit_domain {
    ($kit:ty, ThemeKit) => {
        impl $crate::kit::ThemeKit for $kit {
            fn init_app(&self, brand_seed: Option<(u8, u8, u8)>, cx: &mut $crate::gpui::App) {
                $crate::kit::ThemeKit::init_app(&$crate::kit::DefaultKit, brand_seed, cx)
            }
            fn asset_source(
                &self,
                icons: &'static [(&'static str, &'static str)],
            ) -> Box<dyn $crate::gpui::AssetSource> {
                $crate::kit::ThemeKit::asset_source(&$crate::kit::DefaultKit, icons)
            }
            fn sync_window_theme(
                &self,
                dark: bool,
                seed: Option<(u8, u8, u8)>,
                window: &mut $crate::gpui::Window,
                cx: &mut $crate::gpui::App,
            ) {
                $crate::kit::ThemeKit::sync_window_theme(
                    &$crate::kit::DefaultKit,
                    dark,
                    seed,
                    window,
                    cx,
                )
            }
            fn resolve_role_color(
                &self,
                theme: &$crate::host_kit::Theme,
                role: &str,
            ) -> Option<$crate::gpui::Rgba> {
                $crate::kit::ThemeKit::resolve_role_color(&$crate::kit::DefaultKit, theme, role)
            }
            fn menu_bar_palette(
                &self,
                dark: bool,
                seed: Option<(u8, u8, u8)>,
            ) -> $crate::kit::MenuBarPalette {
                $crate::kit::ThemeKit::menu_bar_palette(&$crate::kit::DefaultKit, dark, seed)
            }
            fn render_menu_bar_panel(
                &self,
                palette: &$crate::kit::MenuBarPalette,
                list: $crate::El,
            ) -> $crate::El {
                $crate::kit::ThemeKit::render_menu_bar_panel(
                    &$crate::kit::DefaultKit,
                    palette,
                    list,
                )
            }
        }
    };
    ($kit:ty, IconKit) => {
        impl $crate::kit::IconKit for $kit {
            fn render_icon(&self, name: &str, size: f32, color: $crate::gpui::Rgba) -> $crate::El {
                $crate::kit::IconKit::render_icon(&$crate::kit::DefaultKit, name, size, color)
            }
        }
    };
    ($kit:ty, ChromeKit) => {
        impl $crate::kit::ChromeKit for $kit {
            fn platform_bar(
                &self,
                c: &$crate::Ctx,
                frame: $crate::host_kit::Frame,
                bar: $crate::gpui::Div,
                title: &str,
                hidden: bool,
                layout: Option<$crate::gpui::WindowButtonLayout>,
                window: &$crate::gpui::Window,
            ) -> $crate::El {
                $crate::kit::ChromeKit::platform_bar(
                    &$crate::kit::DefaultKit,
                    c,
                    frame,
                    bar,
                    title,
                    hidden,
                    layout,
                    window,
                )
            }
        }
    };
    ($kit:ty, ControlKit) => {
        impl $crate::kit::ControlKit for $kit {
            fn button(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::ButtonProps,
                action: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ControlKit::button(&$crate::kit::DefaultKit, c, id, props, action)
            }
            fn button_with(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::ButtonProps,
                action: Option<$crate::Act>,
                content: $crate::host_kit::Content<'_>,
            ) -> $crate::El {
                $crate::kit::ControlKit::button_with(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    action,
                    content,
                )
            }
            fn icon_button(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                icon: &'static str,
                props: $crate::IconButtonProps,
                action: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ControlKit::icon_button(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    icon,
                    props,
                    action,
                )
            }
            fn switch(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                model: $crate::Model,
                props: $crate::SwitchProps,
            ) -> $crate::El {
                $crate::kit::ControlKit::switch(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    model,
                    props,
                )
            }
            fn picker(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                label_hidden: bool,
                model: $crate::Model,
                options: Vec<($crate::protocol::Value, String)>,
                style: $crate::PickerStyle,
                shape: $crate::Shape,
                height: Option<f32>,
            ) -> $crate::El {
                $crate::kit::ControlKit::picker(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    label_hidden,
                    model,
                    options,
                    style,
                    shape,
                    height,
                )
            }
            fn text_input(
                &self,
                c: &$crate::Ctx,
                id: &str,
                props: $crate::InputProps,
                field: $crate::Field,
                submit: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ControlKit::text_input(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    field,
                    submit,
                )
            }
            fn text_input_controlled(
                &self,
                c: &$crate::Ctx,
                id: &str,
                props: $crate::InputProps,
                model: $crate::Model,
            ) -> $crate::El {
                $crate::kit::ControlKit::text_input_controlled(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    model,
                )
            }
            fn drop_area(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                files: &'static str,
                opens: bool,
                field: $crate::Field,
                over: Option<$crate::Field>,
                action: Option<$crate::Act>,
                children: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::ControlKit::drop_area(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    files,
                    opens,
                    field,
                    over,
                    action,
                    children,
                )
            }
        }
    };
    ($kit:ty, ContentKit) => {
        impl $crate::kit::ContentKit for $kit {
            fn text(
                &self,
                c: &$crate::Ctx,
                content: String,
                props: $crate::TextProps,
            ) -> $crate::El {
                $crate::kit::ContentKit::text(&$crate::kit::DefaultKit, c, content, props)
            }
            fn label(
                &self,
                c: &$crate::Ctx,
                title: String,
                icon: Option<&'static str>,
                style: $crate::TextStyle,
                color: Option<&'static str>,
                font_size: Option<f32>,
                icon_only: bool,
            ) -> $crate::El {
                $crate::kit::ContentKit::label(
                    &$crate::kit::DefaultKit,
                    c,
                    title,
                    icon,
                    style,
                    color,
                    font_size,
                    icon_only,
                )
            }
            fn progress_ring(
                &self,
                c: &$crate::Ctx,
                value: f64,
                total: f64,
                width: f32,
                stroke: f32,
            ) -> $crate::El {
                $crate::kit::ContentKit::progress_ring(
                    &$crate::kit::DefaultKit,
                    c,
                    value,
                    total,
                    width,
                    stroke,
                )
            }
            fn progress(
                &self,
                c: &$crate::Ctx,
                value: Option<(f64, f64)>,
                label: Option<String>,
            ) -> $crate::El {
                $crate::kit::ContentKit::progress(&$crate::kit::DefaultKit, c, value, label)
            }
        }
    };
    ($kit:ty, BehaviorKit) => {
        impl $crate::kit::BehaviorKit for $kit {
            fn slider(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                model: $crate::Model,
                props: $crate::SliderProps,
            ) -> $crate::El {
                $crate::kit::BehaviorKit::slider(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    model,
                    props,
                )
            }
            fn color_picker(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                model: $crate::Model,
                props: $crate::ColorPickerProps,
            ) -> $crate::El {
                $crate::kit::BehaviorKit::color_picker(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    model,
                    props,
                )
            }
            fn shortcut_input(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                current: String,
                props: $crate::ShortcutInputProps,
                choose: $crate::host_kit::Commit,
            ) -> $crate::El {
                $crate::kit::BehaviorKit::shortcut_input(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    current,
                    props,
                    choose,
                )
            }
            fn toast(
                &self,
                c: &$crate::Ctx,
                content: String,
                icon: Option<&'static str>,
                key: Option<String>,
                duration: Option<f64>,
            ) -> $crate::El {
                $crate::kit::BehaviorKit::toast(
                    &$crate::kit::DefaultKit,
                    c,
                    content,
                    icon,
                    key,
                    duration,
                )
            }
        }
    };
    ($kit:ty, FormKit) => {
        impl $crate::kit::FormKit for $kit {
            fn form(
                &self,
                c: &$crate::Ctx,
                props: $crate::FormProps,
                title: Option<String>,
                children: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::FormKit::form(&$crate::kit::DefaultKit, c, props, title, children)
            }
            fn section(
                &self,
                c: &$crate::Ctx,
                title: Option<String>,
                footer: Option<String>,
                props: $crate::SectionProps,
                rows: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::FormKit::section(
                    &$crate::kit::DefaultKit,
                    c,
                    title,
                    footer,
                    props,
                    rows,
                )
            }
        }
    };
    ($kit:ty, LayoutKit) => {
        impl $crate::kit::LayoutKit for $kit {
            fn divider(&self, c: &$crate::Ctx) -> $crate::El {
                $crate::kit::LayoutKit::divider(&$crate::kit::DefaultKit, c)
            }
            fn list(&self, c: &$crate::Ctx, children: Vec<$crate::El>) -> $crate::El {
                $crate::kit::LayoutKit::list(&$crate::kit::DefaultKit, c, children)
            }
            fn inspector(
                &self,
                c: &$crate::Ctx,
                presented: $crate::Field,
                width: Option<f32>,
                body: $crate::El,
                panel: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::LayoutKit::inspector(
                    &$crate::kit::DefaultKit,
                    c,
                    presented,
                    width,
                    body,
                    panel,
                )
            }
            fn tabs(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                tabs: Vec<($crate::protocol::Value, String, Option<&'static str>, bool)>,
                selected: $crate::protocol::Value,
                model: $crate::Model,
                content: Vec<$crate::El>,
                accessory: Option<Vec<$crate::El>>,
            ) -> $crate::El {
                $crate::kit::LayoutKit::tabs(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    tabs,
                    selected,
                    model,
                    content,
                    accessory,
                )
            }
            fn preview_list(
                &self,
                c: &$crate::Ctx,
                id: &str,
                items: Vec<$crate::protocol::Value>,
                key: usize,
                props: $crate::PreviewProps,
                row: &dyn Fn(&$crate::Ctx, $crate::protocol::Value) -> Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::LayoutKit::preview_list(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    items,
                    key,
                    props,
                    row,
                )
            }
            fn accordion(
                &self,
                c: &$crate::Ctx,
                props: $crate::AccordionProps,
                columns: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::LayoutKit::accordion(&$crate::kit::DefaultKit, c, props, columns)
            }
        }
    };
    ($kit:ty, MenuKit) => {
        impl $crate::kit::MenuKit for $kit {
            fn menu(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                props: $crate::MenuProps,
                entries: Vec<$crate::MenuEntry>,
            ) -> $crate::El {
                $crate::kit::MenuKit::menu(&$crate::kit::DefaultKit, c, id, label, props, entries)
            }
            fn context_menu(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                button: &dyn Fn(&$crate::Ctx) -> $crate::El,
                entries: Vec<$crate::MenuEntry>,
            ) -> $crate::El {
                $crate::kit::MenuKit::context_menu(&$crate::kit::DefaultKit, c, id, button, entries)
            }
            fn entry_list(
                &self,
                c: &$crate::Ctx,
                target: &str,
                entries: Vec<$crate::MenuEntry>,
                hide_disabled: bool,
            ) -> $crate::gpui::Stateful<$crate::gpui::Div> {
                $crate::kit::MenuKit::entry_list(
                    &$crate::kit::DefaultKit,
                    c,
                    target,
                    entries,
                    hide_disabled,
                )
            }
            fn control_group(
                &self,
                c: &$crate::Ctx,
                height: Option<f32>,
                children: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::MenuKit::control_group(&$crate::kit::DefaultKit, c, height, children)
            }
        }
    };
    ($kit:ty, NavigationKit) => {
        impl $crate::kit::NavigationKit for $kit {
            fn navigation(
                &self,
                c: &$crate::Ctx,
                id: Option<&'static str>,
                path: $crate::Field,
                depth: usize,
                title: Option<String>,
                content: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::NavigationKit::navigation(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    path,
                    depth,
                    title,
                    content,
                )
            }
            fn nav_link(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                route: $crate::protocol::Value,
                children: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::NavigationKit::nav_link(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    route,
                    children,
                )
            }
            fn sidebar(
                &self,
                c: &$crate::Ctx,
                width: Option<f32>,
                header: Vec<$crate::El>,
                items: Vec<$crate::El>,
                footer: Vec<$crate::El>,
                style: Option<&'static $crate::Style>,
            ) -> $crate::El {
                $crate::kit::NavigationKit::sidebar(
                    &$crate::kit::DefaultKit,
                    c,
                    width,
                    header,
                    items,
                    footer,
                    style,
                )
            }
            fn sidebar_item(
                &self,
                c: &$crate::Ctx,
                value: $crate::protocol::Value,
                label: String,
                icon: Option<&'static str>,
                badge: Option<i64>,
                style: Option<&'static $crate::ControlStyle>,
            ) -> $crate::El {
                $crate::kit::NavigationKit::sidebar_item(
                    &$crate::kit::DefaultKit,
                    c,
                    value,
                    label,
                    icon,
                    badge,
                    style,
                )
            }
            fn detail(
                &self,
                c: &$crate::Ctx,
                title: Option<String>,
                collapsed: Option<$crate::Field>,
                content: Vec<$crate::El>,
                footer: Vec<$crate::El>,
                style: Option<&'static $crate::Style>,
            ) -> $crate::El {
                $crate::kit::NavigationKit::detail(
                    &$crate::kit::DefaultKit,
                    c,
                    title,
                    collapsed,
                    content,
                    footer,
                    style,
                )
            }
        }
    };
    ($kit:ty, OverlayKit) => {
        impl $crate::kit::OverlayKit for $kit {
            fn modal_corner(&self) -> f32 {
                $crate::kit::OverlayKit::modal_corner(&$crate::kit::DefaultKit)
            }
            fn popup_corner(&self) -> f32 {
                $crate::kit::OverlayKit::popup_corner(&$crate::kit::DefaultKit)
            }
            fn panel_with(
                &self,
                c: &$crate::Ctx,
                target: &str,
                content: $crate::El,
                dismiss: Option<$crate::host_kit::Press>,
                style: Option<&'static $crate::Style>,
                placement: Option<&'static str>,
            ) -> $crate::El {
                $crate::kit::OverlayKit::panel_with(
                    &$crate::kit::DefaultKit,
                    c,
                    target,
                    content,
                    dismiss,
                    style,
                    placement,
                )
            }
            fn popover_button(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                icon: Option<&'static str>,
                props: $crate::PopoverProps,
                content: &mut dyn FnMut() -> Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::OverlayKit::popover_button(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    icon,
                    props,
                    content,
                )
            }
            fn menu_button(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                shape: $crate::Shape,
                height: Option<f32>,
                items: Vec<$crate::host_kit::overlay::Entry>,
            ) -> $crate::El {
                $crate::kit::OverlayKit::menu_button(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    shape,
                    height,
                    items,
                )
            }
            fn modal(
                &self,
                c: &$crate::Ctx,
                props: $crate::ModalProps,
                content: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::OverlayKit::modal(&$crate::kit::DefaultKit, c, props, content)
            }
            fn split_button(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                model: $crate::Model,
                props: $crate::SplitProps,
                content: &mut dyn FnMut() -> Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::OverlayKit::split_button(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    model,
                    props,
                    content,
                )
            }
        }
    };
    ($kit:ty, SearchKit) => {
        impl $crate::kit::SearchKit for $kit {
            fn search(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                field: $crate::Field,
                props: $crate::SearchProps,
                submit: Option<$crate::Act>,
                results: Option<$crate::host_kit::Content<'_>>,
            ) -> $crate::El {
                $crate::kit::SearchKit::search(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    field,
                    props,
                    submit,
                    results,
                )
            }
            fn search_item(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::SearchItemProps,
                action: Option<$crate::Act>,
                content: Option<Vec<$crate::El>>,
            ) -> $crate::El {
                $crate::kit::SearchKit::search_item(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    action,
                    content,
                )
            }
            fn toolbar(
                &self,
                c: &$crate::Ctx,
                leading: Vec<$crate::El>,
                trailing: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::SearchKit::toolbar(&$crate::kit::DefaultKit, c, leading, trailing)
            }
        }
    };
    ($kit:ty, TableKit) => {
        impl $crate::kit::TableKit for $kit {
            fn table(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::TableProps,
                rows: Vec<$crate::TableRowData>,
                columns: Vec<$crate::TableColumnDef>,
                var_name: &'static str,
                primary: Option<$crate::Act>,
                menu: Option<$crate::host_kit::table::TableMenuFn>,
            ) -> $crate::El {
                $crate::kit::TableKit::table(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    rows,
                    columns,
                    var_name,
                    primary,
                    menu,
                )
            }
        }
    };
    ($kit:ty, ExtraKit) => {
        impl $crate::kit::ExtraKit for $kit {
            fn tooltip(
                &self,
                c: &$crate::Ctx,
                key: &'static str,
                props: $crate::TooltipProps,
                child: $crate::El,
            ) -> $crate::El {
                $crate::kit::ExtraKit::tooltip(&$crate::kit::DefaultKit, c, key, props, child)
            }
            fn banner(
                &self,
                c: &$crate::Ctx,
                props: $crate::BannerProps,
                dismiss: Option<$crate::Act>,
                actions: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::banner(&$crate::kit::DefaultKit, c, props, dismiss, actions)
            }
            fn disclosure(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                label: String,
                icon: Option<&'static str>,
                model: Option<$crate::Model>,
                then: Option<$crate::Act>,
                children: &mut dyn FnMut() -> Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::disclosure(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    label,
                    icon,
                    model,
                    then,
                    children,
                )
            }
            fn number_input(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::NumberInputProps,
                model: $crate::Model,
            ) -> $crate::El {
                $crate::kit::ExtraKit::number_input(&$crate::kit::DefaultKit, c, id, props, model)
            }
            fn alert(
                &self,
                c: &$crate::Ctx,
                title: String,
                message: Option<String>,
                actions: Vec<$crate::AlertActionSpec>,
                dismiss: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::alert(
                    &$crate::kit::DefaultKit,
                    c,
                    title,
                    message,
                    actions,
                    dismiss,
                )
            }
            fn date_picker(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::DatePickerProps,
                model: $crate::Model,
            ) -> $crate::El {
                $crate::kit::ExtraKit::date_picker(&$crate::kit::DefaultKit, c, id, props, model)
            }
            fn time_picker(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::TimePickerProps,
                model: $crate::Model,
            ) -> $crate::El {
                $crate::kit::ExtraKit::time_picker(&$crate::kit::DefaultKit, c, id, props, model)
            }
            fn empty_state(
                &self,
                c: &$crate::Ctx,
                title: String,
                message: Option<String>,
                icon: Option<&'static str>,
                actions: Vec<$crate::El>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::empty_state(
                    &$crate::kit::DefaultKit,
                    c,
                    title,
                    message,
                    icon,
                    actions,
                )
            }
            fn badge(
                &self,
                c: &$crate::Ctx,
                content: String,
                tone: &'static str,
                icon: Option<&'static str>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::badge(&$crate::kit::DefaultKit, c, content, tone, icon)
            }
            fn avatar(&self, c: &$crate::Ctx, props: $crate::AvatarProps) -> $crate::El {
                $crate::kit::ExtraKit::avatar(&$crate::kit::DefaultKit, c, props)
            }
            fn tree_view(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::TreeViewProps,
                items: Vec<$crate::protocol::Value>,
                row: &dyn Fn(&$crate::Ctx, $crate::protocol::Value) -> $crate::El,
                action: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::tree_view(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    items,
                    row,
                    action,
                )
            }
            fn split_pane(
                &self,
                c: &$crate::Ctx,
                key: &'static str,
                props: $crate::SplitPaneProps,
                first: $crate::El,
                second: $crate::El,
            ) -> $crate::El {
                $crate::kit::ExtraKit::split_pane(
                    &$crate::kit::DefaultKit,
                    c,
                    key,
                    props,
                    first,
                    second,
                )
            }
            fn reorderable(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                props: $crate::ReorderableProps,
                items: Vec<$crate::protocol::Value>,
                row: &dyn Fn(&$crate::Ctx, $crate::protocol::Value) -> Vec<$crate::El>,
                on_move: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::reorderable(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    props,
                    items,
                    row,
                    on_move,
                )
            }
            fn bottom_sheet(
                &self,
                c: &$crate::Ctx,
                props: $crate::BottomSheetProps,
                children: Vec<$crate::El>,
                dismiss: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::bottom_sheet(
                    &$crate::kit::DefaultKit,
                    c,
                    props,
                    children,
                    dismiss,
                )
            }
            fn refreshable(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                refreshing: bool,
                child: $crate::El,
                on_refresh: Option<$crate::Act>,
            ) -> $crate::El {
                $crate::kit::ExtraKit::refreshable(
                    &$crate::kit::DefaultKit,
                    c,
                    id,
                    refreshing,
                    child,
                    on_refresh,
                )
            }
        }
    };
    ($kit:ty, MiscKit) => {
        impl $crate::kit::MiscKit for $kit {
            fn skeleton(&self, c: &$crate::Ctx, props: $crate::SkeletonProps) -> $crate::El {
                $crate::kit::MiscKit::skeleton(&$crate::kit::DefaultKit, c, props)
            }
            fn close_dialog_overlay(
                &self,
                c: &$crate::Ctx,
                message: String,
                can_save: bool,
                decide: $crate::kit::CloseDecisionFn,
            ) -> $crate::El {
                $crate::kit::MiscKit::close_dialog_overlay(
                    &$crate::kit::DefaultKit,
                    c,
                    message,
                    can_save,
                    decide,
                )
            }
            fn query_loading(&self, c: &$crate::Ctx, id: &str, label: String) -> $crate::El {
                $crate::kit::MiscKit::query_loading(&$crate::kit::DefaultKit, c, id, label)
            }
            fn query_failed(
                &self,
                c: &$crate::Ctx,
                id: &str,
                label: String,
                retry: $crate::host_kit::Press,
            ) -> $crate::El {
                $crate::kit::MiscKit::query_failed(&$crate::kit::DefaultKit, c, id, label, retry)
            }
            fn query_empty(
                &self,
                c: &$crate::Ctx,
                icon: &'static str,
                label: String,
            ) -> $crate::El {
                $crate::kit::MiscKit::query_empty(&$crate::kit::DefaultKit, c, icon, label)
            }
            fn media_control_bar(
                &self,
                c: &$crate::Ctx,
                id: &'static str,
                player: &str,
            ) -> $crate::El {
                $crate::kit::MiscKit::media_control_bar(&$crate::kit::DefaultKit, c, id, player)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct SampleDelegatedKit;

    crate::delegate_gpui_kit!(
        SampleDelegatedKit,
        ThemeKit,
        IconKit,
        ChromeKit,
        ControlKit,
        ContentKit,
        BehaviorKit,
        FormKit,
        LayoutKit,
        MenuKit,
        NavigationKit,
        OverlayKit,
        SearchKit,
        TableKit,
        ExtraKit,
        MiscKit,
    );

    impl GpuiKit for SampleDelegatedKit {
        fn descriptor(&self) -> KitDescriptor {
            KitDescriptor {
                id: "sample",
                name: "Sample Kit",
                version: "0.1.0",
                delegated_domains: &[
                    "ThemeKit",
                    "IconKit",
                    "ChromeKit",
                    "ControlKit",
                    "ContentKit",
                    "BehaviorKit",
                    "FormKit",
                    "LayoutKit",
                    "MenuKit",
                    "NavigationKit",
                    "OverlayKit",
                    "SearchKit",
                    "TableKit",
                    "ExtraKit",
                    "MiscKit",
                ],
            }
        }
    }

    #[test]
    fn default_kit_is_active_by_default_and_object_safe() {
        let kit: &dyn GpuiKit = active();
        assert_eq!(kit.descriptor().id, "default");
        assert!(kit.descriptor().delegated_domains.is_empty());

        let sample: &dyn GpuiKit = &SampleDelegatedKit;
        assert_eq!(sample.descriptor().id, "sample");
        assert_eq!(sample.descriptor().delegated_domains.len(), 15);
        assert_eq!(sample.modal_corner(), DefaultKit.modal_corner());
        assert_eq!(sample.popup_corner(), DefaultKit.popup_corner());
    }
}
