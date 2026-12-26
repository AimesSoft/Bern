use crate::controls::{self, ControlKind};
use crate::ir::{Axis, ColorValue, Length, SurfaceNode, SurfaceTree};
use crate::palette::SurfacePalette;
use crate::{DebugRenderer, IR_VERSION, web};
use bern_theme::{ContrastPolicy, Mode, Srgb};

fn sample_node(kind: ControlKind) -> SurfaceNode {
    match kind {
        ControlKind::Button => controls::button(controls::ButtonSpec {
            label: "Save".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::IconButton => controls::icon_button(controls::IconButtonSpec::default()),
        ControlKind::Switch => controls::switch(controls::SwitchSpec {
            label: "Auto".into(),
            checked: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::Checkbox => controls::checkbox(controls::CheckboxSpec {
            label: "Accept".into(),
            checked: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::ToggleButton => controls::toggle_button(controls::ToggleButtonSpec {
            label: "Shuffle".into(),
            checked: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::Slider => controls::slider(controls::SliderSpec {
            label: Some("Volume".into()),
            fraction: 0.42,
            min_icon: Some("speaker.fill"),
            max_icon: Some("speaker.wave.3.fill"),
            ..Default::default()
        }),
        ControlKind::MediaScrubber => controls::media_scrubber(controls::MediaScrubberSpec {
            fraction: 0.5,
            enabled: true,
            tint: None,
        }),
        ControlKind::TextInput => controls::text_input(controls::TextInputSpec {
            label: "Name".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::NumberInput => controls::number_input(controls::NumberInputSpec {
            label: "Count".into(),
            formatted: "42".into(),
            can_decrement: true,
            can_increment: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::DatePicker => controls::date_picker(controls::DatePickerSpec {
            label: "Date".into(),
            formatted: "2026-11-25".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::TimePicker => controls::time_picker(controls::TimePickerSpec {
            label: "Time".into(),
            formatted: "09:30".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::ColorPicker => controls::color_picker(controls::ColorPickerSpec {
            label: "Tint".into(),
            ..Default::default()
        }),
        ControlKind::ShortcutInput => controls::shortcut_input(controls::ShortcutInputSpec {
            label: "Play".into(),
            shown: "Space".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::PickerMenu => controls::picker_menu(controls::PickerMenuSpec {
            label: "Quality".into(),
            selected_label: "High".into(),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::PickerSegmented => controls::picker_segmented(controls::PickerSegmentedSpec {
            label: "Mode".into(),
            options: vec![
                controls::SegmentOptionSpec {
                    label: "A".into(),
                    selected: true,
                },
                controls::SegmentOptionSpec {
                    label: "B".into(),
                    selected: false,
                },
            ],
            enabled: true,
            ..Default::default()
        }),
        ControlKind::PickerChips => controls::picker_chips(controls::PickerChipsSpec {
            label: "Tags".into(),
            options: vec![
                controls::ChipOptionSpec {
                    label: "One".into(),
                    selected: true,
                },
                controls::ChipOptionSpec {
                    label: "Two".into(),
                    selected: false,
                },
            ],
            enabled: true,
            ..Default::default()
        }),
        ControlKind::MenuPanel => {
            controls::menu_panel(controls::MenuPanelSpec { min_width: 200.0 })
        }
        ControlKind::MenuItem => controls::menu_item(controls::MenuItemSpec {
            label: "Open".into(),
            icon: Some("folder"),
            checked: Some(true),
            reserve_check_column: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::ControlGroup => controls::control_group(controls::ControlGroupSpec::default()),
        ControlKind::PopoverPanel => controls::popover_panel(controls::PopoverPanelSpec::default()),
        ControlKind::SplitButton => controls::split_button(controls::SplitButtonSpec {
            height: 36.0,
            open: false,
        }),
        ControlKind::Search => controls::search(controls::SearchSpec {
            width: Some(220.0),
            has_results: true,
        }),
        ControlKind::SearchPalette => controls::search_palette(controls::SearchPaletteSpec {
            prompt: "Search".into(),
            shortcut_hint: Some("⌘K".into()),
            enabled: true,
            ..Default::default()
        }),
        ControlKind::SearchItem => controls::search_item(controls::SearchItemSpec {
            label: "Settings".into(),
            icon: Some("gear"),
            detail: Some("Preferences".into()),
            hint: Some("⌘,".into()),
            ..Default::default()
        }),
        ControlKind::Toolbar => controls::toolbar(controls::ToolbarSpec { height: 52.0 }),
        ControlKind::SplitView => controls::split_view(controls::SplitViewSpec::default()),
        ControlKind::Sidebar => controls::sidebar(controls::SidebarSpec {
            has_header: true,
            has_footer: true,
            ..Default::default()
        }),
        ControlKind::SidebarItem => controls::sidebar_item(controls::SidebarItemSpec {
            label: "Library".into(),
            icon: Some("music.note"),
            badge: Some(3),
            selected: true,
            enabled: true,
            ..Default::default()
        }),
        ControlKind::Detail => controls::detail(controls::DetailSpec {
            title: Some("Settings".into()),
            has_toggle: true,
            has_footer: true,
            ..Default::default()
        }),
        ControlKind::NavigationBar => controls::navigation_bar(controls::NavigationBarSpec {
            title: Some("Details".into()),
        }),
        ControlKind::NavLink => controls::nav_link(controls::NavLinkSpec {
            in_section: false,
            enabled: true,
        }),
        ControlKind::Tabs => controls::tabs(controls::TabsSpec {
            has_accessory: true,
        }),
        ControlKind::TabItem => controls::tab_item(controls::TabItemSpec {
            label: "Home".into(),
            icon: Some("house"),
            selected: true,
            ..Default::default()
        }),
        ControlKind::TabAccessory => controls::tab_accessory(controls::TabAccessorySpec),
        ControlKind::Inspector => controls::inspector(controls::InspectorSpec {
            presented: true,
            width: Some(280.0),
        }),
        ControlKind::Form => controls::form(controls::FormSpec {
            title: Some("Preferences".into()),
            gap: 20.0,
        }),
        ControlKind::Section => controls::section(controls::SectionSpec {
            title: Some("General".into()),
            footer: Some("Applies immediately".into()),
            ..Default::default()
        }),
        ControlKind::Divider => controls::divider(controls::DividerSpec),
        ControlKind::List => controls::list(controls::ListSpec { gap: 2.0 }),
        ControlKind::DropArea => controls::drop_area(controls::DropAreaSpec { active: true }),
        ControlKind::Modal => controls::modal(controls::ModalSpec::default()),
        ControlKind::Alert => controls::alert(controls::AlertSpec {
            title: "Delete?".into(),
            message: Some("Cannot be undone.".into()),
            width: 380.0,
        }),
        ControlKind::BottomSheet => controls::bottom_sheet(controls::BottomSheetSpec {
            width: 640.0,
            max_height: 480.0,
            drag_indicator: true,
        }),
        ControlKind::Tooltip => controls::tooltip(controls::TooltipSpec {
            content: "Play".into(),
            keys: Some("Space".into()),
            detail: None,
        }),
        ControlKind::Toast => controls::toast(controls::ToastSpec {
            content: "Saved".into(),
            icon: Some("checkmark"),
        }),
        ControlKind::Disclosure => controls::disclosure(controls::DisclosureSpec {
            label: "Advanced".into(),
            icon: Some("slider.horizontal.3"),
            expanded: true,
        }),
        ControlKind::Banner => controls::banner(controls::BannerSpec {
            severity: controls::BannerSeverity::Warning,
            title: Some("Offline".into()),
            content: "Reconnecting".into(),
            has_actions: true,
            dismissible: true,
            ..Default::default()
        }),
        ControlKind::Badge => controls::badge(controls::BadgeSpec {
            content: "Beta".into(),
            tone: controls::BadgeTone::Accent,
            icon: Some("sparkles"),
        }),
        ControlKind::EmptyState => controls::empty_state(controls::EmptyStateSpec {
            title: "Nothing here".into(),
            message: Some("Add an item to begin.".into()),
            icon: Some("tray"),
            has_actions: true,
        }),
        ControlKind::Avatar => controls::avatar(controls::AvatarSpec {
            label: "Ada Lovelace".into(),
            size: 40.0,
            rounded: false,
            has_image: true,
        }),
        ControlKind::Text => controls::text(controls::TextSpec {
            content: "Hello".into(),
            style: controls::TextStyleKind::Title,
            ..Default::default()
        }),
        ControlKind::Label => controls::label(controls::LabelSpec {
            title: "Audio".into(),
            icon: Some("waveform"),
            ..Default::default()
        }),
        ControlKind::Progress => controls::progress(controls::ProgressSpec {
            fraction: 0.65,
            label: Some("Loading".into()),
        }),
        ControlKind::ProgressRing => controls::progress_ring(controls::ProgressRingSpec {
            fraction: 0.75,
            diameter: 24.0,
            stroke_width: 2.5,
        }),
        ControlKind::Skeleton => controls::skeleton(controls::SkeletonSpec::default()),
        ControlKind::Table => controls::table(controls::TableSpec),
        ControlKind::TreeView => controls::tree_view(controls::TreeViewSpec),
        ControlKind::SplitPane => controls::split_pane(controls::SplitPaneSpec::default()),
        ControlKind::Reorderable => controls::reorderable(controls::ReorderableSpec),
        ControlKind::Refreshable => {
            controls::refreshable(controls::RefreshableSpec { refreshing: true })
        }
        ControlKind::MediaBar => controls::media_bar(controls::MediaBarSpec),
    }
}

fn verify_colors(node: &SurfaceNode, palette: &SurfacePalette, context: &str) {
    let check = |c: ColorValue| match c {
        ColorValue::Role(r) | ColorValue::RoleAlpha(r, _) => {
            assert!(
                palette.try_role(r).is_some(),
                "{context}: unknown semantic role `{r}`"
            );
        }
        ColorValue::Recipe {
            recipe,
            state,
            slot,
        } => {
            let role = SurfacePalette::slot_role(recipe, state, slot);
            assert!(
                palette.try_role(role).is_some(),
                "{context}: unknown recipe role `{role}` for {recipe}.{state}.{slot}"
            );
        }
        ColorValue::Transparent | ColorValue::Fixed { .. } | ColorValue::Rgba(_) => {}
    };
    let check_style = |s: &crate::ir::VisualStyle| {
        if let Some(bg) = s.background {
            check(bg);
        }
        if let Some(fg) = s.foreground {
            check(fg);
        }
        if let Some(b) = s.border {
            check(b.color);
        }
        for sh in &s.shadows {
            check(sh.color);
        }
    };
    match node {
        SurfaceNode::Box(b) => {
            check_style(&b.style);
            for st in [
                &b.states.hover,
                &b.states.pressed,
                &b.states.selected,
                &b.states.disabled,
            ]
            .into_iter()
            .flatten()
            {
                check_style(st);
            }
            if let Some(ring) = b.states.focus_ring {
                check(ring);
            }
            for child in &b.children {
                verify_colors(child, palette, context);
            }
        }
        SurfaceNode::Text(t) => check(t.color),
        SurfaceNode::Icon(i) => check(i.color),
        SurfaceNode::Track(t) => {
            check(t.track_color);
            check(t.fill_color);
            if let Some(thumb) = &t.thumb {
                verify_colors(&SurfaceNode::Box(thumb.clone()), palette, context);
            }
        }
        SurfaceNode::Ring(r) => check(r.color),
        SurfaceNode::Spacer | SurfaceNode::Slot(_) => {}
    }
}

#[test]
fn every_self_drawn_control_lowers_with_valid_roles_in_light_and_dark() {
    for mode in [Mode::Light, Mode::Dark] {
        let palette = SurfacePalette::generate(
            Some(Srgb::new(0xFF, 0x2E, 0x55)),
            mode,
            ContrastPolicy::Standard,
        );
        for &kind in ControlKind::ALL {
            let node = sample_node(kind);
            verify_colors(&node, &palette, &format!("{kind:?} ({mode:?})"));
            let tree = SurfaceTree::new(node);
            assert_eq!(tree.ir_version, IR_VERSION);
            let rendered = DebugRenderer::render_to_string(&tree, &palette);
            assert!(!rendered.is_empty(), "{kind:?} rendered empty");
        }
    }
}

#[test]
fn slider_thumb_is_a_white_perpendicular_pill_with_border_and_shadow() {
    for (axis, expected_w, expected_h) in [
        (
            Axis::Horizontal,
            controls::SLIDER_THUMB_THICKNESS,
            controls::SLIDER_THUMB_LENGTH,
        ),
        (
            Axis::Vertical,
            controls::SLIDER_THUMB_LENGTH,
            controls::SLIDER_THUMB_THICKNESS,
        ),
    ] {
        let thumb = controls::slider_thumb(axis, true);
        assert_eq!(thumb.layout.width, Length::Px(expected_w));
        assert_eq!(thumb.layout.height, Length::Px(expected_h));
        assert!(thumb.style.corners.unwrap().is_pill());
        assert!(thumb.style.border.is_some());
        assert!(!thumb.style.shadows.is_empty());
        for mode in [Mode::Light, Mode::Dark] {
            let palette = SurfacePalette::generate(None, mode, ContrastPolicy::Standard);
            let bg = palette.resolve(thumb.style.background.unwrap());
            assert_eq!(bg, crate::Rgba8::WHITE, "{mode:?} thumb must be white");
            let border = palette.resolve(thumb.style.border.unwrap().color);
            assert!(border.a > 0 && border.a < 80, "{mode:?} subtle border");
            let shadow = palette.resolve(thumb.style.shadows[0].color);
            assert!(shadow.a > 0 && shadow.a < 130, "{mode:?} soft shadow");
        }
    }
}

#[test]
fn translucent_overlays_separators_and_sidebar_match_across_modes() {
    for mode in [Mode::Light, Mode::Dark] {
        let palette = SurfacePalette::generate(None, mode, ContrastPolicy::Standard);
        for role in [
            "fill.subtle",
            "fill.strong",
            "hover.overlay",
            "pressed.overlay",
            "disabled.surface",
            "separator",
            "sidebar.surface",
        ] {
            let c = palette.role(role);
            assert!(
                c.a > 0 && c.a < 40,
                "{mode:?} {role} should be translucent, got alpha={}",
                c.a
            );
        }
        assert!(palette.role("fill.subtle").a < palette.role("fill.strong").a);
        assert!(palette.role("sidebar.surface").a < palette.role("fill.subtle").a);
    }
}

#[test]
fn web_emitter_produces_surface_tokens_and_pill_slider_css() {
    let snap = bern_theme::generate(None, Mode::Dark, ContrastPolicy::Standard);
    let decls = web::theme_declarations(&snap);
    for expected in [
        "--bern-sidebar-surface:",
        "--bern-slider-thumb: #ffffff;",
        "--bern-slider-thumb-border:",
        "--bern-slider-thumb-shadow:",
        "--bern-fill-subtle:",
        "--bern-separator: rgb(",
    ] {
        assert!(
            decls.contains(expected),
            "missing `{expected}` in:\n{decls}"
        );
    }
    let css = web::stylesheet();
    for expected in [
        "--bern-slider-thumb-w: 7px;",
        "--bern-slider-thumb-h: 18px;",
        "background: var(--bern-slider-thumb);",
        "border: 1px solid var(--bern-slider-thumb-border);",
        "box-shadow: var(--bern-slider-thumb-shadow-box);",
        "background: var(--bern-sidebar-surface);",
        "background: var(--bern-control-surface);",
        "background: var(--bern-popup-surface);",
    ] {
        assert!(css.contains(expected), "missing `{expected}` in:\n{css}");
    }
}

#[test]
fn align_defaults_to_stretch_and_detail_and_form_fill_width() {
    assert_eq!(crate::ir::Align::default(), crate::ir::Align::Stretch);

    let detail = controls::detail(controls::DetailSpec {
        title: Some("Settings".into()),
        has_toggle: false,
        has_footer: true,
        background: None,
    });
    let SurfaceNode::Box(detail_box) = detail else {
        panic!("detail should lower to BoxNode");
    };
    assert_eq!(detail_box.layout.align, crate::ir::Align::Stretch);
    for part in ["bern-page-header", "bern-detail-body", "bern-detail-footer"] {
        let child = detail_box
            .children
            .iter()
            .find_map(|n| match n {
                SurfaceNode::Box(b) if b.part == part => Some(b),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing `{part}` child in detail"));
        assert_eq!(child.layout.width, Length::Full, "{part} must fill width");
        assert_eq!(
            child.layout.min_width,
            Some(Length::Px(0.0)),
            "{part} must set min_width: 0 to prevent overflow"
        );
    }

    let form = controls::form(controls::FormSpec {
        title: None,
        gap: 16.0,
    });
    let SurfaceNode::Box(form_box) = form else {
        panic!("form should lower to BoxNode");
    };
    assert_eq!(form_box.layout.align, crate::ir::Align::Stretch);
    assert_eq!(form_box.layout.width, Length::Full);
    assert_eq!(form_box.layout.flex_grow, Some(1.0));
    assert_eq!(form_box.layout.min_height, Some(Length::Px(0.0)));
}

#[test]
fn translucent_control_and_popup_surfaces_preserve_opaque_canvas() {
    for mode in [Mode::Light, Mode::Dark] {
        let palette = SurfacePalette::generate(None, mode, ContrastPolicy::Standard);
        assert_eq!(
            palette.role("surface.canvas").a,
            255,
            "{mode:?} surface.canvas must remain opaque"
        );
        for role in [
            "control.surface",
            "control.surface.hover",
            "control.surface.pressed",
            "control.surface.border",
            "field.surface",
            "card.surface",
            "card.selected",
            "popup.surface",
            "popup.border",
        ] {
            let color = palette.role(role);
            assert!(
                color.a > 0 && color.a < 255,
                "{mode:?} {role} should be translucent, got alpha={}",
                color.a
            );
        }
        assert!(palette.role("control.surface").a < palette.role("control.surface.hover").a);
        assert!(
            palette.role("control.surface.hover").a < palette.role("control.surface.pressed").a
        );
        assert!(palette.role("control.surface").a < palette.role("popup.surface").a);
        assert_eq!(
            SurfacePalette::slot_role("button.standard", "rest", "background"),
            "control.surface"
        );
        assert_eq!(
            SurfacePalette::slot_role("field", "rest", "background"),
            "field.surface"
        );
        assert_eq!(
            SurfacePalette::slot_role("menu", "popup", "background"),
            "popup.surface"
        );
    }
}

#[test]
fn floating_overlays_carry_backdrop_blur_and_web_emits_backdrop_filter() {
    use crate::BackdropBlur;

    let expect_blur = |node: SurfaceNode, expected: Option<BackdropBlur>, label: &str| {
        let SurfaceNode::Box(b) = node else {
            panic!("{label} should lower to BoxNode");
        };
        assert_eq!(b.style.backdrop_blur, expected, "{label} backdrop_blur");
    };

    expect_blur(
        controls::menu_panel(controls::MenuPanelSpec::default()),
        Some(BackdropBlur::POPUP),
        "menu_panel",
    );
    expect_blur(
        controls::popover_panel(controls::PopoverPanelSpec::default()),
        Some(BackdropBlur::POPUP),
        "popover_panel",
    );
    expect_blur(
        controls::modal(controls::ModalSpec {
            cover: false,
            ..Default::default()
        }),
        Some(BackdropBlur::POPUP),
        "modal(cover: false)",
    );
    expect_blur(
        controls::modal(controls::ModalSpec {
            cover: true,
            ..Default::default()
        }),
        None,
        "modal(cover: true)",
    );
    expect_blur(
        controls::alert(controls::AlertSpec::default()),
        Some(BackdropBlur::POPUP),
        "alert",
    );
    expect_blur(
        controls::bottom_sheet(controls::BottomSheetSpec::default()),
        Some(BackdropBlur::POPUP),
        "bottom_sheet",
    );
    expect_blur(
        controls::toast(controls::ToastSpec::default()),
        Some(BackdropBlur::POPUP),
        "toast",
    );
    expect_blur(
        controls::tooltip(controls::TooltipSpec::default()),
        Some(BackdropBlur::TOOLTIP),
        "tooltip",
    );
    expect_blur(
        controls::tab_accessory(controls::TabAccessorySpec),
        Some(BackdropBlur::POPUP),
        "tab_accessory",
    );

    let search = controls::search(controls::SearchSpec {
        width: Some(240.0),
        has_results: true,
    });
    let SurfaceNode::Box(search_wrap) = search else {
        panic!("search should lower to BoxNode");
    };
    let search_results = search_wrap
        .children
        .iter()
        .find_map(|n| match n {
            SurfaceNode::Box(b) if b.part == "bern-search-results" => Some(b),
            _ => None,
        })
        .expect("search results panel");
    assert_eq!(
        search_results.style.backdrop_blur,
        Some(BackdropBlur::POPUP)
    );

    let palette_node = controls::search_palette(controls::SearchPaletteSpec::default());
    let SurfaceNode::Box(palette_host) = palette_node else {
        panic!("search_palette should lower to BoxNode");
    };
    let palette_panel = palette_host
        .children
        .iter()
        .find_map(|n| match n {
            SurfaceNode::Box(b) if b.part == "bern-search-palette" => Some(b),
            _ => None,
        })
        .expect("search palette panel");
    assert_eq!(palette_panel.style.backdrop_blur, Some(BackdropBlur::POPUP));

    // Translucent popup alpha tuned for real-time backdrop blur.
    let light = SurfacePalette::generate(None, Mode::Light, ContrastPolicy::Standard);
    let dark = SurfacePalette::generate(None, Mode::Dark, ContrastPolicy::Standard);
    assert_eq!(
        light.role("popup.surface"),
        crate::Rgba8::new(250, 250, 253, 194)
    );
    assert_eq!(
        dark.role("popup.surface"),
        crate::Rgba8::new(26, 26, 32, 184)
    );

    // Web CSS emitter outputs backdrop-filter and -webkit-backdrop-filter from VisualStyle.
    let css = web::stylesheet();
    let tooltip_rule = css
        .split(".bern-tooltip {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("missing .bern-tooltip rule");
    assert!(
        tooltip_rule.contains("backdrop-filter: blur(16px) saturate(140%);"),
        "missing tooltip backdrop-filter in:\n{tooltip_rule}"
    );
    assert!(
        tooltip_rule.contains("-webkit-backdrop-filter: blur(16px) saturate(140%);"),
        "missing tooltip -webkit-backdrop-filter in:\n{tooltip_rule}"
    );

    let toast_rule = css
        .split(".bern-toast {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("missing .bern-toast rule");
    assert!(
        toast_rule.contains("backdrop-filter: blur(24px) saturate(160%);"),
        "missing toast backdrop-filter in:\n{toast_rule}"
    );
    assert!(
        toast_rule.contains("-webkit-backdrop-filter: blur(24px) saturate(160%);"),
        "missing toast -webkit-backdrop-filter in:\n{toast_rule}"
    );
}

#[test]
fn progressive_tooltip_detail_wraps_within_padded_bubble_without_line_cap() {
    let node = controls::tooltip(controls::TooltipSpec {
        content: "Brush".into(),
        keys: Some("B".into()),
        detail: Some("Paint continuous strokes with pressure and streamline smoothing.".into()),
    });
    let SurfaceNode::Box(bubble) = node else {
        panic!("tooltip should lower to BoxNode");
    };
    assert_eq!(bubble.part, "bern-tooltip");
    assert_eq!(bubble.layout.width, Length::Px(298.0));
    assert_eq!(bubble.layout.max_width, Some(Length::Px(298.0)));
    let header = bubble
        .children
        .iter()
        .find_map(|child| match child {
            SurfaceNode::Box(b) if b.part == "bern-tooltip-header" => Some(b),
            _ => None,
        })
        .expect("missing bern-tooltip-header container");
    assert_eq!(header.layout.width, Length::Full);
    assert_eq!(header.layout.min_width, Some(Length::Px(0.0)));
    let detail_box = bubble
        .children
        .iter()
        .find_map(|child| match child {
            SurfaceNode::Box(b) if b.part == "bern-tooltip-detail" => Some(b),
            _ => None,
        })
        .expect("missing bern-tooltip-detail container");
    assert_eq!(detail_box.layout.width, Length::Full);
    assert_eq!(detail_box.layout.min_width, Some(Length::Px(0.0)));
    assert_eq!(detail_box.layout.max_width, Some(Length::Full));
    let detail_text = detail_box
        .children
        .iter()
        .find_map(|child| match child {
            SurfaceNode::Text(t) => Some(t),
            _ => None,
        })
        .expect("missing detail text node");
    assert_eq!(detail_text.lines, None);
    assert!(!detail_text.truncate);

    let zero_node = crate::controls::text(crate::controls::TextSpec {
        content: "Unlimited".into(),
        lines: Some(0),
        ..Default::default()
    });
    let SurfaceNode::Text(zero_text) = zero_node else {
        panic!("expected text node");
    };
    assert_eq!(zero_text.lines, None);
    assert!(!zero_text.truncate);

    let SurfaceNode::Box(short) = controls::tooltip(controls::TooltipSpec {
        content: "A tooltip title that can grow long without a detail body".into(),
        keys: Some("B".into()),
        detail: None,
    }) else {
        panic!("tooltip should lower to BoxNode");
    };
    assert_eq!(short.layout.max_width, Some(Length::Px(298.0)));
    let title = short
        .children
        .iter()
        .find_map(|child| match child {
            SurfaceNode::Text(t) => Some(t),
            _ => None,
        })
        .expect("missing tooltip title");
    assert_eq!(title.lines, None);
    assert!(!title.truncate);
}

#[test]
fn web_stylesheet_emits_color_picker_surface_and_swatch_reset_rules() {
    let css = web::stylesheet();
    let picker_rule = css
        .split(".bern-color-picker {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .expect("missing .bern-color-picker rule");
    for expected in [
        "appearance: none;",
        "-webkit-appearance: none;",
        "box-sizing: border-box;",
        "display: block;",
        "flex: none;",
        "width: 40px;",
        "height: 24px;",
        "padding: 0;",
        "background: transparent;",
        "border: 1px solid var(--bern-control-surface-border);",
        "border-radius: 6px;",
        "overflow: hidden;",
        "cursor: pointer;",
    ] {
        assert!(
            picker_rule.contains(expected),
            "missing `{expected}` in .bern-color-picker:\n{picker_rule}"
        );
    }
    assert!(
        !picker_rule.contains("!important"),
        ".bern-color-picker must not use !important so inline style overrides remain effective:\n{picker_rule}"
    );
    for expected in [
        ".bern-color-picker:hover:not(:disabled)",
        ".bern-color-picker:focus-visible {\n  outline: 2px solid var(--bern-focus-indicator);",
        ".bern-color-picker:disabled {\n  opacity: 0.5;\n  cursor: default;\n}",
        ".bern-color-picker::-webkit-color-swatch-wrapper {\n  padding: 0;\n}",
        ".bern-color-picker::-webkit-color-swatch {\n  border: none;\n  border-radius: 0;\n}",
        ".bern-color-picker::-moz-color-swatch {\n  border: none;\n  border-radius: 0;\n}",
    ] {
        assert!(css.contains(expected), "missing `{expected}` in:\n{css}");
    }
}
