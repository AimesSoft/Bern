//! Material 3 Expressive (`GpuiKit`) visual kit for Bern's GPUI runtime.
//!
//! Packaged as a standalone crate (`bern-gpui-md3e`) so default `ui = "gpui"`
//! applications never pull in `gpui-component` or `gpui-kit-material`, while
//! `ui = "gpui-md3e"` or `[targets.<name>].kit = "md3e"` activates [`Md3eKit`]
//! through `bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>(...)`.

pub(crate) mod behaviors;
pub(crate) mod chrome;
pub(crate) mod content;
pub(crate) mod controls;
pub(crate) mod extra;
pub(crate) mod form;
pub(crate) mod icons;
pub(crate) mod layout;
pub(crate) mod material_svgs;
pub(crate) mod menus;
pub(crate) mod misc;
pub(crate) mod navigation;
pub(crate) mod overlay;
pub(crate) mod search;
pub(crate) mod table;
pub(crate) mod theme;

use bern_gpui::host_kit::{
    Commit, Content, Frame, Press, Theme, overlay::Entry as MenuButtonEntry, table::TableMenuFn,
};
use bern_gpui::kit::{
    BehaviorKit, ChromeKit, CloseDecisionFn, ContentKit, ControlKit, ExtraKit, FormKit, GpuiKit,
    IconKit, KitDescriptor, LayoutKit, MenuBarPalette, MenuKit, MiscKit, NavigationKit, OverlayKit,
    SearchKit, TableKit, ThemeKit,
};
use bern_gpui::protocol::Value;
use bern_gpui::{
    AccordionProps, Act, AlertActionSpec, AvatarProps, BannerProps, BottomSheetProps, ButtonProps,
    ColorPickerProps, ControlStyle, Ctx, DatePickerProps, El, Field, FormProps, IconButtonProps,
    InputProps, MenuEntry, MenuProps, ModalProps, Model, NumberInputProps, PickerStyle,
    PopoverProps, PreviewProps, ReorderableProps, SearchItemProps, SearchProps, SectionProps,
    Shape, ShortcutInputProps, SkeletonProps, SliderProps, SplitPaneProps, SplitProps, Style,
    SwitchProps, TableColumnDef, TableProps, TableRowData, TextProps, TextStyle, TimePickerProps,
    TooltipProps, TreeViewProps,
};
use gpui::{App, AssetSource, Div, Rgba, SharedString, Stateful, Window, WindowButtonLayout};
use std::borrow::Cow;

/// Composite asset source for Material 3 Expressive applications: resolves
/// Bern's application-owned icons first (`icons/<name>.svg`), then serves the
/// compact bundled Rounded Material Symbols SVG table, and finally falls back
/// to `gpui-kit-material`'s asset source (for opt-in `embedded-symbols` or
/// runtime-provided packs).
pub struct CompositeAssets {
    bern: bern_gpui::host_kit::Assets,
    material: gpui_kit_material::icons::Assets<()>,
}

impl CompositeAssets {
    pub fn new(icons: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            bern: bern_gpui::host_kit::Assets(icons),
            material: gpui_kit_material::icons::Assets::new(),
        }
    }
}

impl AssetSource for CompositeAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = self.bern.load(path)? {
            return Ok(Some(bytes));
        }
        if let Some(bytes) = icons::load_bundled_material_svg(path) {
            return Ok(Some(bytes));
        }
        self.material.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut items = self.bern.list(path)?;
        items.extend(icons::list_bundled_material_svgs(path));
        if let Ok(material) = self.material.list(path) {
            items.extend(material);
        }
        Ok(items)
    }
}

/// Initialize GPUI Component and Material 3 Expressive runtime state on the
/// GPUI application context, including the initial HCT dynamic color scheme.
pub fn init(brand_seed: Option<(u8, u8, u8)>, cx: &mut App) {
    // Initialize `gpui-component`'s theme and the shared Base runtime directly
    // instead of calling its full `init`, which also registers the
    // `WindowState` root plugin. That plugin wraps every window in a second
    // 20px client shadow and border frame on Linux and sets the client inset
    // to 20px on every frame, fighting the frame Bern draws itself (its own
    // shadow, outline, corners and resize edges, and the window geometry it
    // reports). MD3E renders its controls through `gpui-base` and
    // `gpui-kit-material`; only their theme projection needs `gpui-component`.
    //
    // Constraint: without that init there is no `gpui-component` `Root` in
    // any window, so components that depend on it (`Input`, `Menu`,
    // `Dialog`, `Notification` and the other `WindowExt` helpers) must not
    // be used in this crate; they panic with `ROOT_MISSING`. Only
    // `gpui_component::theme` may be referenced, which the
    // `gpui_component_use_is_limited_to_theme` test enforces.
    gpui_component::theme::init(cx);
    gpui_base::init(cx);
    gpui_kit_material::init(cx);
    let dark = gpui_kit_material::theme::system_dark(cx);
    let initial = theme::scheme_for(dark, brand_seed);
    theme::init_motion(cx);
    gpui_kit_material::theme::init_component_theme(initial, 1.0, cx);
}

/// Material 3 Expressive visual kit entry point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Md3eKit;

#[cfg(any(target_os = "linux", test))]
fn pin_enabled_from_env(value: Option<&str>) -> bool {
    match value {
        Some(raw) => !matches!(
            raw.trim().to_ascii_lowercase().as_str(),
            "" | "0" | "false" | "off" | "no"
        ),
        None => true,
    }
}

#[cfg(any(target_os = "linux", test))]
fn select_performance_cores(frequencies: &[(usize, u64)]) -> Option<Vec<usize>> {
    if frequencies.len() < 2 {
        return None;
    }
    let max_freq = frequencies.iter().map(|(_, freq)| *freq).max().unwrap_or(0);
    let min_freq = frequencies.iter().map(|(_, freq)| *freq).min().unwrap_or(0);
    if max_freq == 0 || max_freq.saturating_mul(100) < min_freq.saturating_mul(115) {
        return None;
    }

    let threshold = max_freq * 85 / 100;
    let performance_cores: Vec<usize> = frequencies
        .iter()
        .filter_map(|(cpu, freq)| (*freq >= threshold).then_some(*cpu))
        .collect();
    if performance_cores.is_empty() || performance_cores.len() == frequencies.len() {
        return None;
    }
    Some(performance_cores)
}

#[cfg(target_os = "linux")]
struct SavedCpuSet(libc::cpu_set_t);

// SAFETY: `libc::cpu_set_t` is a plain-old-data bitmask with no thread-affine state.
#[cfg(target_os = "linux")]
unsafe impl Send for SavedCpuSet {}
#[cfg(target_os = "linux")]
unsafe impl Sync for SavedCpuSet {}

#[cfg(target_os = "linux")]
static ORIGINAL_CPU_AFFINITY: std::sync::OnceLock<SavedCpuSet> = std::sync::OnceLock::new();

#[cfg(target_os = "linux")]
fn capture_original_cpu_affinity() -> Option<libc::cpu_set_t> {
    if let Some(saved) = ORIGINAL_CPU_AFFINITY.get() {
        return Some(saved.0);
    }
    let mut allowed = unsafe { std::mem::zeroed::<libc::cpu_set_t>() };
    if unsafe { libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &mut allowed) }
        != 0
    {
        return None;
    }
    let _ = ORIGINAL_CPU_AFFINITY.set(SavedCpuSet(allowed));
    Some(allowed)
}

/// Restore the process's original allowed CPU affinity mask for background
/// threads spawned after the UI main thread has been pinned to P-cores.
#[cfg(target_os = "linux")]
fn restore_original_cpu_affinity() {
    if let Some(saved) = ORIGINAL_CPU_AFFINITY.get() {
        unsafe {
            libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &saved.0);
        }
    }
}

/// Keep the md3e UI main thread on P-cores on hybrid Linux CPUs so animation
/// frames do not randomly drop to E-core clocks during long drawing sessions.
///
/// Only invoked from [`GpuiKit::on_main_loop_ready`] once initial worker/GPU
/// threads have spawned, and paired with [`restore_original_cpu_affinity`] on
/// `bern-wgpu-present` threads so background work can still use all allowed cores.
#[cfg(target_os = "linux")]
fn pin_main_thread_to_performance_cores() {
    use std::sync::atomic::{AtomicBool, Ordering};

    static ATTEMPTED: AtomicBool = AtomicBool::new(false);
    if ATTEMPTED.swap(true, Ordering::AcqRel) {
        return;
    }
    if !pin_enabled_from_env(std::env::var("BERN_GPUI_UNCAPPED_PIN").ok().as_deref()) {
        return;
    }

    let Some(allowed) = capture_original_cpu_affinity() else {
        return;
    };

    let mut frequencies = Vec::new();
    for cpu in 0..(libc::CPU_SETSIZE as usize) {
        if unsafe { !libc::CPU_ISSET(cpu, &allowed) } {
            continue;
        }
        let path = format!("/sys/devices/system/cpu/cpu{cpu}/cpufreq/cpuinfo_max_freq");
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let Ok(freq) = text.trim().parse::<u64>() else {
            continue;
        };
        frequencies.push((cpu, freq));
    }

    let Some(performance_cores) = select_performance_cores(&frequencies) else {
        return;
    };

    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        libc::CPU_ZERO(&mut set);
        for cpu in performance_cores {
            if cpu < libc::CPU_SETSIZE as usize {
                libc::CPU_SET(cpu, &mut set);
            }
        }
        libc::sched_setaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), &set);
    }
}

impl GpuiKit for Md3eKit {
    fn descriptor(&self) -> KitDescriptor {
        KitDescriptor {
            id: "md3e",
            name: "Material 3 Expressive",
            version: env!("CARGO_PKG_VERSION"),
            delegated_domains: &[],
        }
    }

    fn configure_runtime(&self) {
        // Configure thread-safe in-process defaults for the Linux wgpu/Wayland
        // stack before GPUI creates its GPU context. Explicit environment
        // variables (`BERN_WGPU_BACKEND`, `BERN_WGPU_ASYNC_PRESENT`,
        // `BERN_GPUI_FRAME_PACING`) always take precedence.
        #[cfg(target_os = "linux")]
        {
            let _ = capture_original_cpu_affinity();
            bern_gpui::kit::configure_linux_runtime_defaults(
                bern_gpui::kit::WgpuBackendPolicy::VulkanFirst,
                true,
                true,
                Some(restore_original_cpu_affinity),
            );
        }
    }

    fn on_main_loop_ready(&self) {
        #[cfg(target_os = "linux")]
        pin_main_thread_to_performance_cores();
    }
}

impl ThemeKit for Md3eKit {
    fn init_app(&self, brand_seed: Option<(u8, u8, u8)>, cx: &mut App) {
        init(brand_seed, cx);
    }

    fn asset_source(&self, icons: &'static [(&'static str, &'static str)]) -> Box<dyn AssetSource> {
        Box::new(CompositeAssets::new(icons))
    }

    fn sync_window_theme(
        &self,
        dark: bool,
        seed: Option<(u8, u8, u8)>,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_rem_size(gpui::px(14.0));
        theme::sync_window_theme(dark, seed, window, cx);
    }

    fn resolve_role_color(&self, theme_obj: &Theme, role: &str) -> Option<Rgba> {
        let scheme = theme::scheme_for(theme_obj.dark, theme_obj.seed);
        theme::bern_role_color(&scheme, role)
    }

    fn menu_bar_palette(&self, dark: bool, seed: Option<(u8, u8, u8)>) -> MenuBarPalette {
        theme::menu_bar_palette(dark, seed)
    }

    fn render_menu_bar_panel(&self, palette: &MenuBarPalette, list: El) -> El {
        theme::render_menu_bar_panel(palette, list)
    }
}

impl IconKit for Md3eKit {
    fn render_icon(&self, name: &str, size: f32, color: Rgba) -> El {
        icons::render_icon(name, size, color)
    }
}

impl ChromeKit for Md3eKit {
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
        chrome::platform_bar_md3e(c, frame, bar, title, hidden, layout, window)
    }
}

impl ControlKit for Md3eKit {
    fn button(&self, c: &Ctx, id: &'static str, props: ButtonProps, action: Option<Act>) -> El {
        controls::button(c, id, props, action)
    }

    fn button_with(
        &self,
        c: &Ctx,
        id: &'static str,
        props: ButtonProps,
        action: Option<Act>,
        content: Content<'_>,
    ) -> El {
        controls::button_with(c, id, props, action, content)
    }

    fn icon_button(
        &self,
        c: &Ctx,
        id: &'static str,
        icon: &'static str,
        props: IconButtonProps,
        action: Option<Act>,
    ) -> El {
        controls::icon_button(c, id, icon, props, action)
    }

    fn switch(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SwitchProps,
    ) -> El {
        controls::switch(c, id, label, model, props)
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
        controls::picker(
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
        controls::text_input(c, id, props, field, submit)
    }

    fn text_input_controlled(&self, c: &Ctx, id: &str, props: InputProps, model: Model) -> El {
        controls::text_input_controlled(c, id, props, model)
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
        controls::drop_area(c, id, label, files, opens, field, over, action, children)
    }
}

impl ContentKit for Md3eKit {
    fn text(&self, c: &Ctx, content_str: String, props: TextProps) -> El {
        content::text(c, content_str, props)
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
        content::label(c, title, icon, style, color, font_size, icon_only)
    }

    fn progress_ring(&self, c: &Ctx, value: f64, total: f64, width: f32, stroke: f32) -> El {
        content::progress_ring(c, value, total, width, stroke)
    }

    fn progress(&self, c: &Ctx, value: Option<(f64, f64)>, label: Option<String>) -> El {
        content::progress(c, value, label)
    }
}

impl BehaviorKit for Md3eKit {
    fn slider(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SliderProps,
    ) -> El {
        behaviors::slider(c, id, label, model, props)
    }

    fn color_picker(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: ColorPickerProps,
    ) -> El {
        behaviors::color_picker(c, id, label, model, props)
    }

    fn shortcut_input(
        &self,
        c: &Ctx,
        id: &'static str,
        current: String,
        props: ShortcutInputProps,
        choose: Commit,
    ) -> El {
        behaviors::shortcut_input(c, id, current, props, choose)
    }

    fn toast(
        &self,
        c: &Ctx,
        content_str: String,
        icon: Option<&'static str>,
        key: Option<String>,
        duration: Option<f64>,
    ) -> El {
        behaviors::toast(c, content_str, icon, key, duration)
    }
}

impl FormKit for Md3eKit {
    fn form(&self, c: &Ctx, props: FormProps, title: Option<String>, children: Vec<El>) -> El {
        form::form_md3e(c, props, title, children)
    }

    fn section(
        &self,
        c: &Ctx,
        title: Option<String>,
        footer: Option<String>,
        props: SectionProps,
        rows: Vec<El>,
    ) -> El {
        form::section_md3e(c, title, footer, props, rows)
    }
}

impl LayoutKit for Md3eKit {
    fn divider(&self, c: &Ctx) -> El {
        layout::divider(c)
    }

    fn list(&self, c: &Ctx, children: Vec<El>) -> El {
        layout::list(c, children)
    }

    fn inspector(
        &self,
        c: &Ctx,
        presented: Field,
        width: Option<f32>,
        body: El,
        panel: Vec<El>,
    ) -> El {
        layout::inspector(c, presented, width, body, panel)
    }

    fn tabs(
        &self,
        c: &Ctx,
        id: &'static str,
        tabs: Vec<(Value, String, Option<&'static str>, bool)>,
        selected: Value,
        model: Model,
        content_els: Vec<El>,
        accessory: Option<Vec<El>>,
    ) -> El {
        layout::tabs(c, id, tabs, selected, model, content_els, accessory)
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
        layout::preview_list(c, id, items, key, props, row)
    }

    fn accordion(&self, c: &Ctx, props: AccordionProps, columns: Vec<El>) -> El {
        layout::accordion(c, props, columns)
    }
}

impl MenuKit for Md3eKit {
    fn menu(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        props: MenuProps,
        entries: Vec<MenuEntry>,
    ) -> El {
        menus::menu(c, id, label, props, entries)
    }

    fn context_menu(
        &self,
        c: &Ctx,
        id: &'static str,
        button: &dyn Fn(&Ctx) -> El,
        entries: Vec<MenuEntry>,
    ) -> El {
        menus::context_menu(c, id, button, entries)
    }

    fn entry_list(
        &self,
        c: &Ctx,
        target: &str,
        entries: Vec<MenuEntry>,
        hide_disabled: bool,
    ) -> Stateful<Div> {
        menus::entry_list(c, target, entries, hide_disabled)
    }

    fn control_group(&self, c: &Ctx, height: Option<f32>, children: Vec<El>) -> El {
        menus::control_group(c, height, children)
    }
}

impl NavigationKit for Md3eKit {
    fn navigation(
        &self,
        c: &Ctx,
        id: Option<&'static str>,
        path: Field,
        depth: usize,
        title: Option<String>,
        content_els: Vec<El>,
    ) -> El {
        navigation::navigation(c, id, path, depth, title, content_els)
    }

    fn nav_link(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        route: Value,
        children: Vec<El>,
    ) -> El {
        navigation::nav_link(c, id, label, route, children)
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
        navigation::sidebar(c, width, header, items, footer, style)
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
        navigation::sidebar_item(c, value, label, icon, badge, style)
    }

    fn detail(
        &self,
        c: &Ctx,
        title: Option<String>,
        collapsed: Option<Field>,
        content_els: Vec<El>,
        footer: Vec<El>,
        style: Option<&'static Style>,
    ) -> El {
        navigation::detail(c, title, collapsed, content_els, footer, style)
    }
}

impl OverlayKit for Md3eKit {
    fn modal_corner(&self) -> f32 {
        overlay::MODAL_CORNER
    }

    fn popup_corner(&self) -> f32 {
        overlay::POPUP_CORNER
    }

    fn panel_with(
        &self,
        c: &Ctx,
        target: &str,
        content_el: El,
        dismiss: Option<Press>,
        style: Option<&'static Style>,
        placement: Option<&'static str>,
    ) -> El {
        overlay::panel_with(c, target, content_el, dismiss, style, placement)
    }

    fn popover_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        icon: Option<&'static str>,
        props: PopoverProps,
        content_fn: &mut dyn FnMut() -> Vec<El>,
    ) -> El {
        overlay::popover_button(c, id, label, icon, props, content_fn)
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
        overlay::menu_button(c, id, label, shape, height, items)
    }

    fn modal(&self, c: &Ctx, props: ModalProps, content_els: Vec<El>) -> El {
        overlay::modal(c, props, content_els)
    }

    fn split_button(
        &self,
        c: &Ctx,
        id: &'static str,
        label: String,
        model: Model,
        props: SplitProps,
        content_fn: &mut dyn FnMut() -> Vec<El>,
    ) -> El {
        overlay::split_button(c, id, label, model, props, content_fn)
    }
}

impl SearchKit for Md3eKit {
    fn search(
        &self,
        c: &Ctx,
        id: &'static str,
        field: Field,
        props: SearchProps,
        submit: Option<Act>,
        results: Option<Content<'_>>,
    ) -> El {
        search::search_md3e(c, id, field, props, submit, results)
    }

    fn search_item(
        &self,
        c: &Ctx,
        id: &'static str,
        props: SearchItemProps,
        action: Option<Act>,
        content_els: Option<Vec<El>>,
    ) -> El {
        search::search_item_md3e(c, id, props, action, content_els)
    }

    fn toolbar(&self, c: &Ctx, leading: Vec<El>, trailing: Vec<El>) -> El {
        search::toolbar_md3e(c, leading, trailing)
    }
}

impl TableKit for Md3eKit {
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
        table::table_md3e(c, id, props, rows, columns, var_name, primary, menu)
    }
}

impl ExtraKit for Md3eKit {
    fn tooltip(&self, c: &Ctx, key: &'static str, props: TooltipProps, child: El) -> El {
        extra::tooltip_md3e(c, key, props, child)
    }

    fn banner(&self, c: &Ctx, props: BannerProps, dismiss: Option<Act>, actions: Vec<El>) -> El {
        extra::banner_md3e(c, props, dismiss, actions)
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
        extra::disclosure_md3e(c, id, label, icon, model, then, children)
    }

    fn number_input(&self, c: &Ctx, id: &'static str, props: NumberInputProps, model: Model) -> El {
        extra::number_input_md3e(c, id, props, model)
    }

    fn alert(
        &self,
        c: &Ctx,
        title: String,
        message: Option<String>,
        actions: Vec<AlertActionSpec>,
        dismiss: Option<Act>,
    ) -> El {
        extra::alert_md3e(c, title, message, actions, dismiss)
    }

    fn date_picker(&self, c: &Ctx, id: &'static str, props: DatePickerProps, model: Model) -> El {
        extra::date_picker_md3e(c, id, props, model)
    }

    fn time_picker(&self, c: &Ctx, id: &'static str, props: TimePickerProps, model: Model) -> El {
        extra::time_picker_md3e(c, id, props, model)
    }

    fn empty_state(
        &self,
        _c: &Ctx,
        title: String,
        message: Option<String>,
        icon: Option<&'static str>,
        actions: Vec<El>,
    ) -> El {
        extra::empty_state_md3e(title, message, icon, actions)
    }

    fn badge(
        &self,
        c: &Ctx,
        content_str: String,
        tone: &'static str,
        icon: Option<&'static str>,
    ) -> El {
        extra::badge_md3e(c, content_str, tone, icon)
    }

    fn avatar(&self, c: &Ctx, props: AvatarProps) -> El {
        extra::avatar_md3e(c, props)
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
        extra::tree_view_md3e(c, id, props, items, row, action)
    }

    fn split_pane(
        &self,
        c: &Ctx,
        key: &'static str,
        props: SplitPaneProps,
        first: El,
        second: El,
    ) -> El {
        extra::split_pane_md3e(c, key, props, first, second)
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
        extra::reorderable_md3e(c, id, props, items, row, on_move)
    }

    fn bottom_sheet(
        &self,
        c: &Ctx,
        props: BottomSheetProps,
        children: Vec<El>,
        dismiss: Option<Act>,
    ) -> El {
        extra::bottom_sheet_md3e(c, props, children, dismiss)
    }

    fn refreshable(
        &self,
        c: &Ctx,
        id: &'static str,
        refreshing: bool,
        child: El,
        on_refresh: Option<Act>,
    ) -> El {
        extra::refreshable_md3e(c, id, refreshing, child, on_refresh)
    }
}

impl MiscKit for Md3eKit {
    fn skeleton(&self, c: &Ctx, props: SkeletonProps) -> El {
        misc::skeleton_md3e(c, props)
    }

    fn close_dialog_overlay(
        &self,
        c: &Ctx,
        message: String,
        can_save: bool,
        decide: CloseDecisionFn,
    ) -> El {
        misc::close_dialog_overlay_md3e(c, message, can_save, decide)
    }

    fn query_loading(&self, c: &Ctx, id: &str, label: String) -> El {
        misc::query_loading_md3e(c, id, label)
    }

    fn query_failed(&self, c: &Ctx, id: &str, label: String, retry: Press) -> El {
        misc::query_failed_md3e(c, id, label, retry)
    }

    fn query_empty(&self, _c: &Ctx, icon: &'static str, label: String) -> El {
        misc::query_empty_md3e(icon, label)
    }

    fn media_control_bar(&self, c: &Ctx, id: &'static str, player: &str) -> El {
        misc::media_control_bar_md3e(c, id, player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bern_gpui::host_kit::{Control, Win};
    use bern_gpui::kit::OverlayKit;
    use gpui::{
        AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
        StatefulInteractiveElement, Styled, TestAppContext, Window, div,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    /// `init` registers no `gpui-component` `Root`, so this crate may only
    /// use the theme module; components that need a `Root` panic.
    #[test]
    fn gpui_component_use_is_limited_to_theme() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut offending = Vec::new();
        let mut files = vec![src];
        while let Some(path) = files.pop() {
            if path.is_dir() {
                for entry in std::fs::read_dir(&path).unwrap() {
                    files.push(entry.unwrap().path());
                }
                continue;
            }
            if path.extension().is_none_or(|ext| ext != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (index, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or_default();
                // Split so the needle does not match this test's own source.
                let needle = concat!("gpui_", "component::");
                let mut rest = code;
                while let Some(at) = rest.find(needle) {
                    let after = &rest[at + needle.len()..];
                    if !after.starts_with("theme") {
                        offending.push(format!(
                            "{}:{}: {}",
                            path.display(),
                            index + 1,
                            line.trim()
                        ));
                        break;
                    }
                    rest = after;
                }
            }
        }
        assert!(
            offending.is_empty(),
            "only `gpui_component::theme` may be used without a `Root`:\n{}",
            offending.join("\n")
        );
    }

    #[test]
    fn md3e_kit_descriptor_and_overlay_corners_match_material_tokens() {
        bern_gpui::kit::install::<Md3eKit>();
        let desc = Md3eKit.descriptor();
        assert_eq!(desc.id, "md3e");
        assert!(desc.delegated_domains.is_empty());

        use gpui_kit_material::tokens::shape::{RADIUS_EXTRA_LARGE, RADIUS_LARGE};
        assert_eq!(gpui::px(Md3eKit.modal_corner()), RADIUS_EXTRA_LARGE);
        assert_eq!(gpui::px(Md3eKit.popup_corner()), RADIUS_LARGE);
        assert_eq!(bern_gpui::host_kit::overlay::modal_inner_corner(), 27.0);
        assert_eq!(bern_gpui::host_kit::overlay::popup_inner_corner(), 15.0);
    }

    #[test]
    fn md3e_dynamic_theme_and_palette_override_cover_all_roles() {
        bern_gpui::kit::install::<Md3eKit>();
        let custom_palette = r##"{
            "accent": { "light": "#2E7D32", "dark": "#81C784" },
            "canvas": { "light": "#F7FBF2", "dark": "#101510" },
            "surface.card": { "light": "#EEF5E8", "dark": "#1A211A" },
            "text.primary": { "light": "#141D14", "dark": "#E2E9DF" },
            "text.secondary": { "light": "#425042", "dark": "#B6C4B3" },
            "separator": { "light": "#C2D0BD", "dark": "#3A4639" },
            "status.error": { "light": "#B3261E", "dark": "#F2B8B5" }
        }"##;
        bern_gpui::host_kit::theme::set_palette(custom_palette);
        for dark in [false, true] {
            let t = bern_gpui::host_kit::theme::of(dark, Some((0x2E, 0x7D, 0x32)));
            let accent = t.color("accent");
            let canvas = t.color("canvas");
            let text_primary = t.color("text.primary");
            assert!(accent.a > 0.99);
            assert!(canvas.a > 0.99);
            assert!(text_primary.a > 0.99);
            if dark {
                assert!(canvas.r < 0.2 && canvas.g < 0.2 && canvas.b < 0.2);
                assert!(text_primary.r > 0.7 && text_primary.g > 0.7);
            } else {
                assert!(canvas.r > 0.85 && canvas.g > 0.85);
                assert!(text_primary.r < 0.25 && text_primary.g < 0.25);
            }
        }
        bern_gpui::host_kit::theme::set_palette("");
    }

    #[gpui::test]
    fn md3e_stage4b_controls_render_and_register_session_controls(cx: &mut TestAppContext) {
        bern_gpui::kit::install::<Md3eKit>();
        cx.update(|cx| {
            super::init(Some((0x3B, 0x6A, 0xA8)), cx);
        });

        let listed: Rc<RefCell<Vec<Control>>> = Rc::new(RefCell::new(Vec::new()));
        let win = Win::new(
            0,
            1,
            Rc::from("md3e-stage4b"),
            Vec::new(),
            (960.0, 680.0),
            None,
        );
        let root_ctx = Ctx::root(
            bern_gpui::host_kit::theme::of(false, None),
            (None, None),
            win,
            "md3e-stage4b",
            Some(Rc::clone(&listed)),
        );

        struct Stage4BHarness {
            ctx: Ctx,
            listed: Rc<RefCell<Vec<Control>>>,
        }

        impl Render for Stage4BHarness {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.listed.borrow_mut().clear();
                theme::sync_window_theme(false, Some((0x3B, 0x6A, 0xA8)), window, cx);
                let c = &self.ctx;

                let tab_model = Model::Controlled(Value::Int(0), Rc::new(|_, _| {}));
                let bool_model = Model::Controlled(Value::Bool(false), Rc::new(|_, _| {}));
                let num_model = Model::Controlled(Value::Float(42.0), Rc::new(|_, _| {}));
                let date_model = Model::Controlled(
                    Value::Record(vec![Value::Int(2026), Value::Int(5), Value::Int(12)]),
                    Rc::new(|_, _| {}),
                );
                let time_model = Model::Controlled(Value::Float(570.0), Rc::new(|_, _| {}));

                let sb = bern_gpui::sidebar(
                    c,
                    Some(220.0),
                    vec![div().child("Header").into_any_element()],
                    vec![bern_gpui::sidebar_item(
                        c,
                        Value::Text("home".into()),
                        "Home".into(),
                        Some("house"),
                        Some(3),
                        None,
                    )],
                    vec![],
                    None,
                );
                let det = bern_gpui::detail(
                    c,
                    Some("Overview".into()),
                    None,
                    vec![
                        bern_gpui::toolbar(
                            c,
                            vec![div().child("Lead").into_any_element()],
                            vec![bern_gpui::menu(
                                c,
                                "main_menu",
                                "Actions".into(),
                                MenuProps::default(),
                                vec![bern_gpui::menu_item(
                                    c,
                                    "act_one",
                                    "Run".into(),
                                    Some("play"),
                                    false,
                                    Some(true),
                                    true,
                                    None,
                                    None,
                                    None,
                                    None,
                                )],
                            )],
                        ),
                        bern_gpui::divider(c),
                        bern_gpui::tabs(
                            c,
                            "main_tabs",
                            vec![
                                (Value::Int(0), "First".into(), Some("star"), false),
                                (Value::Int(1), "Second".into(), Some("heart"), false),
                            ],
                            Value::Int(0),
                            tab_model,
                            vec![bern_gpui::form(
                                c,
                                FormProps::default(),
                                Some("Preferences".into()),
                                vec![bern_gpui::section(
                                    c,
                                    Some("General".into()),
                                    Some("Updated automatically".into()),
                                    SectionProps::default(),
                                    vec![
                                        bern_gpui::number_input(
                                            c,
                                            "qty",
                                            NumberInputProps {
                                                label: "Quantity".into(),
                                                label_hidden: false,
                                                min: Some(0.0),
                                                max: Some(100.0),
                                                step: 1.0,
                                                precision: 0,
                                                enabled: true,
                                            },
                                            num_model,
                                        ),
                                        bern_gpui::date_picker(
                                            c,
                                            "due_date",
                                            DatePickerProps {
                                                label: "Due".into(),
                                                label_hidden: false,
                                                min: None,
                                                max: None,
                                                enabled: true,
                                            },
                                            date_model,
                                        ),
                                        bern_gpui::time_picker(
                                            c,
                                            "alarm_time",
                                            TimePickerProps {
                                                label: "Alarm".into(),
                                                label_hidden: false,
                                                min: 0.0,
                                                max: 1439.0,
                                                step: 5.0,
                                                enabled: true,
                                            },
                                            time_model,
                                        ),
                                        bern_gpui::disclosure(
                                            c,
                                            "advanced",
                                            "Advanced".into(),
                                            Some("gearshape"),
                                            None,
                                            None,
                                            || vec![div().child("Body").into_any_element()],
                                        ),
                                    ],
                                )],
                            )],
                            None,
                        ),
                        bern_gpui::control_group(
                            c,
                            None,
                            vec![
                                bern_gpui::popover_button(
                                    c,
                                    "pop_btn",
                                    "Options".into(),
                                    Some("slider.horizontal.3"),
                                    PopoverProps::default(),
                                    || vec![div().child("Inside").into_any_element()],
                                ),
                                bern_gpui::split_button(
                                    c,
                                    "split_btn",
                                    "Auto".into(),
                                    bool_model,
                                    SplitProps {
                                        more_label: "More".into(),
                                        ..Default::default()
                                    },
                                    || vec![div().child("More").into_any_element()],
                                ),
                            ],
                        ),
                        bern_gpui::table(
                            c,
                            "data_tbl",
                            TableProps {
                                label: "Items".into(),
                                selection: None,
                            },
                            vec![TableRowData {
                                key_text: "r1".into(),
                                key_value: Value::Text("r1".into()),
                                item: Value::Text("Alpha".into()),
                            }],
                            vec![TableColumnDef {
                                title: "Name".into(),
                                width: Some(180.0),
                                sorted: true,
                                descending: false,
                                sort: None,
                                cell: Rc::new(|_| div().child("Alpha").into_any_element()),
                            }],
                            "row",
                            None,
                            None,
                        ),
                        bern_gpui::banner(
                            c,
                            BannerProps {
                                id: Some("warn_banner"),
                                severity: "warning",
                                title: Some("Notice".into()),
                                content: "Sync pending".into(),
                                icon: None,
                                dismiss_label: Some("Dismiss".into()),
                            },
                            Some(Rc::new(|_| {})),
                            vec![],
                        ),
                        bern_gpui::badge(c, "5".into(), "accent", None),
                        bern_gpui::avatar(
                            c,
                            AvatarProps {
                                label: "Ada Lovelace".into(),
                                resource: None,
                                url: None,
                                size: 36.0,
                                rounded: false,
                            },
                        ),
                        bern_gpui::empty_state(
                            c,
                            "Nothing here".into(),
                            Some("Add an item to begin".into()),
                            Some("tray"),
                            vec![],
                        ),
                        bern_gpui::refreshable(
                            c,
                            "feed_refresh",
                            true,
                            bern_gpui::skeleton(
                                c,
                                SkeletonProps {
                                    width: Some(120.0),
                                    height: Some(16.0),
                                    pulse: false,
                                    ..Default::default()
                                },
                            ),
                            Some(Rc::new(|_| {})),
                        ),
                    ],
                    vec![],
                    None,
                );

                div().flex().flex_row().size_full().child(sb).child(det)
            }
        }

        let window = cx.add_window({
            let listed = Rc::clone(&listed);
            move |_, _| Stage4BHarness {
                ctx: root_ctx,
                listed,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();

        let controls = listed.borrow();
        let has_role = |role: &str| controls.iter().any(|ctrl| ctrl.role == role);
        assert!(has_role("sidebar_item"), "sidebar_item must register");
        assert!(has_role("menu"), "menu must register");
        assert!(has_role("menu_item"), "menu_item must register");
        assert!(has_role("tab"), "tab must register");
        assert!(has_role("number_input"), "number_input must register");
        assert!(has_role("date_picker"), "date_picker must register");
        assert!(has_role("time_picker"), "time_picker must register");
        assert!(has_role("disclosure"), "disclosure must register");
        assert!(has_role("popover_button"), "popover_button must register");
        assert!(has_role("table"), "table must register");
        assert!(has_role("refreshable"), "refreshable must register");
    }

    #[gpui::test]
    fn labeled_pickers_stay_within_fixed_width_container_without_overflow(cx: &mut TestAppContext) {
        bern_gpui::kit::install::<Md3eKit>();
        cx.update(|cx| {
            super::init(Some((0x3B, 0x6A, 0xA8)), cx);
        });

        struct LabeledPickerHarness {
            ctx: Ctx,
            menu_scroll: gpui::ScrollHandle,
            seg_scroll: gpui::ScrollHandle,
        }

        impl Render for LabeledPickerHarness {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                theme::sync_window_theme(false, Some((0x3B, 0x6A, 0xA8)), window, cx);
                let full_row = self.ctx.grown(bern_gpui::Grow {
                    flex: false,
                    width: true,
                    height: false,
                    keep: false,
                });
                let options = vec![
                    (Value::Text("a".into()), "Option A".into()),
                    (Value::Text("b".into()), "Option B".into()),
                ];
                let menu_picker = controls::picker(
                    &full_row,
                    "lang_picker",
                    "Language".into(),
                    false,
                    Model::Controlled(Value::Text("a".into()), Rc::new(|_, _| {})),
                    options.clone(),
                    PickerStyle::Menu,
                    Shape::Default,
                    None,
                );
                let seg_picker = controls::picker(
                    &full_row,
                    "mode_picker",
                    "Appearance".into(),
                    false,
                    Model::Controlled(Value::Text("a".into()), Rc::new(|_, _| {})),
                    options,
                    PickerStyle::Segmented,
                    Shape::Default,
                    None,
                );
                div()
                    .flex()
                    .flex_col()
                    .w(gpui::px(480.0))
                    .child(
                        div()
                            .id("menu_picker_overflow_probe")
                            .w(gpui::px(480.0))
                            .overflow_x_scroll()
                            .track_scroll(&self.menu_scroll)
                            .child(menu_picker),
                    )
                    .child(
                        div()
                            .id("seg_picker_overflow_probe")
                            .w(gpui::px(480.0))
                            .overflow_x_scroll()
                            .track_scroll(&self.seg_scroll)
                            .child(seg_picker),
                    )
            }
        }

        let win = Win::new(
            0,
            1,
            Rc::from("md3e-labeled-picker"),
            Vec::new(),
            (800.0, 600.0),
            None,
        );
        let root_ctx = Ctx::root(
            bern_gpui::host_kit::theme::of(false, Some((0x3B, 0x6A, 0xA8))),
            (Some((0x3B, 0x6A, 0xA8)), Some((0x3B, 0x6A, 0xA8))),
            win,
            "main",
            None,
        );
        let menu_scroll = gpui::ScrollHandle::new();
        let seg_scroll = gpui::ScrollHandle::new();
        let window = cx.add_window({
            let menu_scroll = menu_scroll.clone();
            let seg_scroll = seg_scroll.clone();
            move |_, _| LabeledPickerHarness {
                ctx: root_ctx,
                menu_scroll,
                seg_scroll,
            }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.update_window(handle, |_, window, cx| {
            window.draw(cx).clear(cx);
        })
        .unwrap();
        let menu_overflow = f32::from(menu_scroll.max_offset().x);
        let seg_overflow = f32::from(seg_scroll.max_offset().x);
        assert!(
            menu_overflow <= 0.5,
            "labeled menu picker must not overflow 480px container, got overflow={menu_overflow}"
        );
        assert!(
            seg_overflow <= 0.5,
            "labeled segmented picker must not overflow 480px container, got overflow={seg_overflow}"
        );
    }

    #[gpui::test]
    fn md3e_modal_scrim_blocks_top_bar_and_close_dialog_works_over_nested_popover(
        cx: &mut TestAppContext,
    ) {
        use gpui::{
            Bounds, InputEvent as _, InteractiveElement, Modifiers, MouseButton, MouseDownEvent,
            MouseUpEvent, Pixels, StatefulInteractiveElement, canvas, deferred, point, px, size,
        };
        use std::cell::Cell;

        bern_gpui::host_kit::host::install_test_host(Vec::new());
        bern_gpui::kit::install::<Md3eKit>();
        cx.update(|cx| {
            super::init(Some((0x3B, 0x6A, 0xA8)), cx);
        });

        struct State {
            topbar_clicks: Cell<usize>,
            modal_dismisses: Cell<usize>,
            popover_dismisses: Cell<usize>,
            close_decision: Cell<Option<u32>>,
            topbar_bounds: Cell<Option<Bounds<Pixels>>>,
            caption_close_bounds: Cell<Option<Bounds<Pixels>>>,
            show_close_dialog: Cell<bool>,
        }

        struct Harness {
            win: Rc<Win>,
            state: Rc<State>,
        }

        impl Render for Harness {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                theme::sync_window_theme(false, Some((0x3B, 0x6A, 0xA8)), window, cx);
                let viewport = window.viewport_size();
                let top = 46.0;
                self.win.title_bar.set(top);
                self.win.inset.set(0.0);
                self.win.width.set(f32::from(viewport.width));
                self.win.height.set(f32::from(viewport.height) - top);
                let ctx = Ctx::root(
                    bern_gpui::host_kit::theme::of(false, Some((0x3B, 0x6A, 0xA8))),
                    (Some((0x3B, 0x6A, 0xA8)), Some((0x3B, 0x6A, 0xA8))),
                    Rc::clone(&self.win),
                    "main",
                    None,
                );

                let s_top = Rc::clone(&self.state);
                let s_top_bounds = Rc::clone(&self.state);
                let topbar = div()
                    .h(px(top))
                    .w_full()
                    .flex()
                    .flex_row()
                    .items_center()
                    .px(px(12.0))
                    .child(
                        div()
                            .id("md3e-topbar-btn")
                            .relative()
                            .w(px(120.0))
                            .h(px(28.0))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                cx.stop_propagation();
                                s_top.topbar_clicks.set(s_top.topbar_clicks.get() + 1);
                            })
                            .child(
                                canvas(
                                    move |bounds, _, _| {
                                        s_top_bounds.topbar_bounds.set(Some(bounds))
                                    },
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            ),
                    );

                let s_pop = Rc::clone(&self.state);
                let nested_popover = overlay::panel_with(
                    &ctx,
                    "md3e-nested-popover",
                    div().w(px(500.0)).h(px(360.0)).into_any_element(),
                    Some(Rc::new(move |_| {
                        s_pop
                            .popover_dismisses
                            .set(s_pop.popover_dismisses.get() + 1);
                    })),
                    None,
                    None,
                );

                let s_modal = Rc::clone(&self.state);
                let modal_el = overlay::modal(
                    &ctx,
                    bern_gpui::ModalProps {
                        width: Some(380.0),
                        height: Some(220.0),
                        dismiss: Some(bern_gpui::act(move |_: &Ctx| {
                            s_modal
                                .modal_dismisses
                                .set(s_modal.modal_dismisses.get() + 1);
                        })),
                        ..bern_gpui::ModalProps::default()
                    },
                    vec![nested_popover],
                );

                let s_cap = Rc::clone(&self.state);
                let s_cap_bounds = Rc::clone(&self.state);
                let win_cap = Rc::clone(&self.win);
                let caption = deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(top))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .px(px(10.0))
                        .child(
                            div()
                                .id("md3e-caption-close")
                                .relative()
                                .size(px(24.0))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    s_cap.show_close_dialog.set(true);
                                    win_cap.set_test_pending_close(Some("md3e-confirm"), false);
                                    window.refresh();
                                })
                                .child(
                                    canvas(
                                        move |bounds, _, _| {
                                            s_cap_bounds.caption_close_bounds.set(Some(bounds))
                                        },
                                        |_, _, _, _| {},
                                    )
                                    .absolute()
                                    .inset_0(),
                                ),
                        ),
                )
                .with_priority(10);

                let close_el = self.state.show_close_dialog.get().then(|| {
                    let s_dec = Rc::clone(&self.state);
                    let win_dec = Rc::clone(&self.win);
                    deferred(misc::close_dialog_overlay_md3e(
                        &ctx,
                        "Unsaved changes".into(),
                        false,
                        Rc::new(move |decision, window, _| {
                            s_dec.close_decision.set(Some(decision));
                            s_dec.show_close_dialog.set(false);
                            win_dec.set_test_pending_close(None, false);
                            window.refresh();
                        }),
                    ))
                    .with_priority(usize::MAX)
                    .into_any_element()
                });

                div()
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(topbar)
                    .child(modal_el)
                    .child(caption)
                    .children(close_el)
            }
        }

        let win = Win::new(
            0,
            1,
            Rc::from("md3e-modal-close"),
            Vec::new(),
            (800.0, 600.0),
            None,
        );
        let state = Rc::new(State {
            topbar_clicks: Cell::new(0),
            modal_dismisses: Cell::new(0),
            popover_dismisses: Cell::new(0),
            close_decision: Cell::new(None),
            topbar_bounds: Cell::new(None),
            caption_close_bounds: Cell::new(None),
            show_close_dialog: Cell::new(false),
        });
        let window = cx.open_window(size(px(800.0), px(600.0)), {
            let win = Rc::clone(&win);
            let state = Rc::clone(&state);
            move |_, _| Harness { win, state }
        });
        let handle = gpui::AnyWindowHandle::from(window);
        cx.simulate_window_active_status_change(handle, true);
        cx.simulate_window_hover_status_change(handle, true);

        let redraw = |cx: &mut TestAppContext| {
            cx.update_window(handle, |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            })
            .unwrap();
            cx.run_until_parked();
        };
        let click = |cx: &mut TestAppContext, pos: gpui::Point<Pixels>, button: MouseButton| {
            cx.update_window(handle, |_, window, cx| {
                window.dispatch_event(
                    MouseDownEvent {
                        button,
                        position: pos,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                        first_mouse: false,
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(
                    MouseUpEvent {
                        button,
                        position: pos,
                        modifiers: Modifiers::default(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    cx,
                );
            })
            .unwrap();
            cx.run_until_parked();
        };

        redraw(cx);

        // 1. Caption close button (priority 10) must not dismiss MD3E modal and activates pending_close.
        let cap_pos = state
            .caption_close_bounds
            .get()
            .expect("caption close laid out")
            .center();
        click(cx, cap_pos, MouseButton::Left);
        assert_eq!(state.modal_dismisses.get(), 0);
        assert!(state.show_close_dialog.get());
        assert!(win.has_pending_close());

        // 2. While pending_close is active, MD3E close dialog backdrop blocks left/right clicks,
        //    nested popover is suppressed (no round-2 hitbox occlusion), and Discard/Cancel buttons
        //    fire their decisions with popover_dismisses == 0 and modal_dismisses == 0.
        state.popover_dismisses.set(0);
        redraw(cx);
        click(cx, point(px(20.0), px(20.0)), MouseButton::Left);
        click(cx, point(px(20.0), px(20.0)), MouseButton::Right);
        assert_eq!(state.modal_dismisses.get(), 0);
        assert_eq!(state.popover_dismisses.get(), 0);

        for expected in [1u32, 2u32] {
            state.close_decision.set(None);
            state.show_close_dialog.set(true);
            win.set_test_pending_close(Some("md3e-confirm"), false);
            redraw(cx);
            let mut hit = false;
            for y in (310..=395).step_by(8) {
                for x in (220..=580).step_by(14) {
                    click(cx, point(px(x as f32), px(y as f32)), MouseButton::Left);
                    if state.close_decision.get() == Some(expected) {
                        hit = true;
                        break;
                    }
                    if !state.show_close_dialog.get() {
                        state.close_decision.set(None);
                        state.show_close_dialog.set(true);
                        win.set_test_pending_close(Some("md3e-confirm"), false);
                        redraw(cx);
                    }
                }
                if hit {
                    break;
                }
            }
            assert_eq!(
                state.close_decision.get(),
                Some(expected),
                "MD3E close confirmation decision {expected} must be clickable over modal + nested popover"
            );
            assert_eq!(
                state.popover_dismisses.get(),
                0,
                "clicking MD3E close confirmation must not dismiss underlying nested popover"
            );
            assert_eq!(
                state.modal_dismisses.get(),
                0,
                "clicking MD3E close confirmation must not dismiss underlying modal"
            );
        }

        // 3. Clicking top-bar content while only Modal is open is blocked by full-window scrim.
        state.show_close_dialog.set(false);
        win.set_test_pending_close(None, false);
        redraw(cx);
        let top_pos = state
            .topbar_bounds
            .get()
            .expect("topbar button laid out")
            .center();
        click(cx, top_pos, MouseButton::Left);
        assert_eq!(state.topbar_clicks.get(), 0);
        assert_eq!(state.modal_dismisses.get(), 1);
    }
}

#[cfg(test)]
mod runtime_policy_tests {
    use super::{Md3eKit, pin_enabled_from_env, select_performance_cores};
    use bern_gpui::kit::GpuiKit;

    #[test]
    fn md3e_default_is_pure_and_pin_env_parses_boolean_values() {
        #[allow(clippy::default_constructed_unit_structs)]
        let kit = Md3eKit::default();
        assert_eq!(kit.descriptor().id, "md3e");

        assert!(pin_enabled_from_env(None));
        assert!(pin_enabled_from_env(Some("1")));
        assert!(pin_enabled_from_env(Some("true")));
        assert!(!pin_enabled_from_env(Some("0")));
        assert!(!pin_enabled_from_env(Some("false")));
        assert!(!pin_enabled_from_env(Some("FALSE")));
        assert!(!pin_enabled_from_env(Some("off")));
        assert!(!pin_enabled_from_env(Some(" no ")));
        assert!(!pin_enabled_from_env(Some("")));
    }

    #[test]
    fn performance_core_selection_detects_hybrid_cpus_only() {
        // Single core or homogeneous CPU -> no pinning.
        assert_eq!(select_performance_cores(&[(0, 4_000_000)]), None);
        assert_eq!(
            select_performance_cores(&[(0, 4_000_000), (1, 4_000_000), (2, 3_900_000)]),
            None
        );

        // Hybrid P-core / E-core CPU -> selects P-cores only.
        assert_eq!(
            select_performance_cores(&[
                (0, 5_000_000),
                (1, 5_000_000),
                (2, 4_600_000),
                (3, 3_200_000),
                (4, 3_200_000),
            ]),
            Some(vec![0, 1, 2])
        );
    }
}
