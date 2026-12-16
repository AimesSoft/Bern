//! Material 3 Expressive (`ui = "gpui-md3e"`) runtime integration.
//!
//! Compiled only when the `md3e` feature is enabled. Keeps default
//! `ui = "gpui"` builds completely free of `gpui-component` and
//! `gpui-kit-material` while preserving every Bern runtime, session,
//! state/draft, shortcut, focus, and accessibility contract.

pub(crate) mod behaviors;
pub(crate) mod chrome;
pub(crate) mod content;
pub(crate) mod controls;
pub(crate) mod extra;
pub(crate) mod form;
pub(crate) mod icons;
pub(crate) mod layout;
pub(crate) mod menus;
pub(crate) mod misc;
pub(crate) mod navigation;
pub(crate) mod overlay;
pub(crate) mod search;
pub(crate) mod table;
pub(crate) mod theme;

use gpui::{App, AssetSource, SharedString};
use std::borrow::Cow;

/// Composite asset source for `gpui-md3e` applications: resolves Bern's
/// application-owned icons first (`icons/<name>.svg`), then falls back to
/// `gpui-kit-material`'s embedded Material Symbols (`material-symbols/...`).
pub(crate) struct CompositeAssets {
    bern: crate::icons::Assets,
    material: gpui_kit_material::icons::Assets<()>,
}

impl CompositeAssets {
    pub(crate) fn new(icons: &'static [(&'static str, &'static str)]) -> Self {
        Self {
            bern: crate::icons::Assets(icons),
            material: gpui_kit_material::icons::Assets::new(),
        }
    }
}

impl AssetSource for CompositeAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = self.bern.load(path)? {
            return Ok(Some(bytes));
        }
        self.material.load(path)
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut items = self.bern.list(path)?;
        if let Ok(material) = self.material.list(path) {
            items.extend(material);
        }
        Ok(items)
    }
}

/// Initialize GPUI Component and Material 3 Expressive runtime state on the
/// GPUI application context, including the initial HCT dynamic color scheme.
///
/// `gpui_component::init(cx)` also initializes `gpui_base`, matching
/// `gpui_kit::init(cx)` without declaring `gpui-kit` as a direct dependency of
/// `bern-gpui`.
pub(crate) fn init(brand_seed: Option<(u8, u8, u8)>, cx: &mut App) {
    gpui_component::init(cx);
    gpui_kit_material::init(cx);
    let dark = gpui_kit_material::theme::system_dark(cx);
    let initial = theme::scheme_for(dark, brand_seed);
    theme::init_motion(cx);
    gpui_kit_material::theme::init_component_theme(initial, 1.0, cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ctx::{Ctx, Model, Win};
    use crate::protocol::Value;
    use crate::session::Control;
    use gpui::{
        AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render,
        StatefulInteractiveElement, Styled, TestAppContext, Window, div,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn md3e_dynamic_theme_and_palette_override_cover_all_roles() {
        let custom_palette = r##"{
            "accent": { "light": "#2E7D32", "dark": "#81C784" },
            "canvas": { "light": "#F7FBF2", "dark": "#101510" },
            "surface.card": { "light": "#EEF5E8", "dark": "#1A211A" },
            "text.primary": { "light": "#141D14", "dark": "#E2E9DF" },
            "text.secondary": { "light": "#425042", "dark": "#B6C4B3" },
            "separator": { "light": "#C2D0BD", "dark": "#3A4639" },
            "status.error": { "light": "#B3261E", "dark": "#F2B8B5" }
        }"##;
        crate::theme::set_palette(custom_palette);
        for dark in [false, true] {
            let t = crate::theme::of(dark, Some((0x2E, 0x7D, 0x32)));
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
        crate::theme::set_palette("");
    }

    #[gpui::test]
    fn md3e_stage4b_controls_render_and_register_session_controls(cx: &mut TestAppContext) {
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
            crate::theme::of(false, None),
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

                let sb = crate::navigation::sidebar(
                    c,
                    Some(220.0),
                    vec![div().child("Header").into_any_element()],
                    vec![crate::navigation::sidebar_item(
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
                let det = crate::navigation::detail(
                    c,
                    Some("Overview".into()),
                    None,
                    vec![
                        crate::search::toolbar(
                            c,
                            vec![div().child("Lead").into_any_element()],
                            vec![crate::menus::menu(
                                c,
                                "main_menu",
                                "Actions".into(),
                                crate::menus::MenuProps::default(),
                                vec![crate::menus::menu_item(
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
                        crate::layout::divider(c),
                        crate::layout::tabs(
                            c,
                            "main_tabs",
                            vec![
                                (Value::Int(0), "First".into(), Some("star"), false),
                                (Value::Int(1), "Second".into(), Some("heart"), false),
                            ],
                            Value::Int(0),
                            tab_model,
                            vec![crate::form::form(
                                c,
                                crate::form::FormProps::default(),
                                Some("Preferences".into()),
                                vec![crate::form::section(
                                    c,
                                    Some("General".into()),
                                    Some("Updated automatically".into()),
                                    crate::form::SectionProps::default(),
                                    vec![
                                        crate::extra::number_input(
                                            c,
                                            "qty",
                                            crate::extra::NumberInputProps {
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
                                        crate::extra::date_picker(
                                            c,
                                            "due_date",
                                            crate::extra::DatePickerProps {
                                                label: "Due".into(),
                                                label_hidden: false,
                                                min: None,
                                                max: None,
                                                enabled: true,
                                            },
                                            date_model,
                                        ),
                                        crate::extra::time_picker(
                                            c,
                                            "alarm_time",
                                            crate::extra::TimePickerProps {
                                                label: "Alarm".into(),
                                                label_hidden: false,
                                                min: 0.0,
                                                max: 1439.0,
                                                step: 5.0,
                                                enabled: true,
                                            },
                                            time_model,
                                        ),
                                        crate::extra::disclosure(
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
                        crate::menus::control_group(
                            c,
                            None,
                            vec![
                                crate::overlay::popover_button(
                                    c,
                                    "pop_btn",
                                    "Options".into(),
                                    Some("slider.horizontal.3"),
                                    crate::overlay::PopoverProps::default(),
                                    || vec![div().child("Inside").into_any_element()],
                                ),
                                crate::overlay::split_button(
                                    c,
                                    "split_btn",
                                    "Auto".into(),
                                    bool_model,
                                    crate::overlay::SplitProps {
                                        more_label: "More".into(),
                                        ..Default::default()
                                    },
                                    || vec![div().child("More").into_any_element()],
                                ),
                            ],
                        ),
                        crate::table::table(
                            c,
                            "data_tbl",
                            crate::table::TableProps {
                                label: "Items".into(),
                                selection: None,
                            },
                            vec![crate::table::TableRowData {
                                key_text: "r1".into(),
                                key_value: Value::Text("r1".into()),
                                item: Value::Text("Alpha".into()),
                            }],
                            vec![crate::table::TableColumnDef {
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
                        crate::extra::banner(
                            c,
                            crate::extra::BannerProps {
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
                        crate::extra::badge(c, "5".into(), "accent", None),
                        crate::extra::avatar(
                            c,
                            crate::extra::AvatarProps {
                                label: "Ada Lovelace".into(),
                                resource: None,
                                url: None,
                                size: 36.0,
                                rounded: false,
                            },
                        ),
                        crate::extra::empty_state(
                            c,
                            "Nothing here".into(),
                            Some("Add an item to begin".into()),
                            Some("tray"),
                            vec![],
                        ),
                        crate::extra::refreshable(
                            c,
                            "feed_refresh",
                            true,
                            crate::skeleton::skeleton(
                                c,
                                crate::skeleton::SkeletonProps {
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
                let full_row = self.ctx.grown(crate::Grow {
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
                    crate::controls::PickerStyle::Menu,
                    crate::look::Shape::Default,
                    None,
                );
                let seg_picker = controls::picker(
                    &full_row,
                    "mode_picker",
                    "Appearance".into(),
                    false,
                    Model::Controlled(Value::Text("a".into()), Rc::new(|_, _| {})),
                    options,
                    crate::controls::PickerStyle::Segmented,
                    crate::look::Shape::Default,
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
            crate::theme::of(false, Some((0x3B, 0x6A, 0xA8))),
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
}
