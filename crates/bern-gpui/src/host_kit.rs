//! Public host primitives and runtime state accessors for external
//! [`crate::kit::GpuiKit`] crates.
//!
//! External kits (including `bern-gpui-md3e` and any third-party kit) build
//! exclusively against this module and `bern-gpui`'s public API, with zero
//! `pub(crate)` coupling.

pub use crate::chrome::Frame;
pub use crate::ctx::{Act, Commit, Content, Ctx, Field, Model, Press, Win};
pub use crate::gestures::{
    ButtonGesture, RepeatConfig, button_gesture_suppressing_release, cancel_button_gesture,
    dispatch_button_gesture_click,
};
pub use crate::icons::Assets;
pub use crate::look::{Colors, ControlSize, ControlStyle, Look, Shape};
pub use crate::session::{Actions, Control, Select};
pub use crate::theme::Theme;
pub use crate::units::{px, scale};

/// Host-level runtime hooks (redraw, file-drop opener registration, text weight
/// overrides, and window close requests).
pub mod host {
    #[cfg(feature = "test-support")]
    pub use crate::host::{TEST_STRINGS, install_test_host};
    pub use crate::host::{redraw, register_opener, text_weights, window_command_request_close_id};
}

/// Theme lookup and runtime `WindowSet(palette:)` override accessors.
pub mod theme {
    pub use crate::theme::{
        Theme, for_each_palette_override, of, palette_revision, rgba, rgba8, set_palette,
    };
}

/// Window chrome helpers (title-bar drag wrapper, toolbar row height, and
/// Windows caption font lookup).
pub mod chrome {
    #[cfg(target_os = "windows")]
    pub use crate::chrome::caption_font;
    pub use crate::chrome::{Frame, TOOLBAR_ROW, drag};
}

/// Blur filter helpers for icons rendered inside blurred scopes.
pub mod filters {
    pub use crate::filters::{blurred_icon, building_blur};
}

/// Icon rendering helper delegating to the active [`crate::kit::IconKit`].
pub mod icons {
    pub use crate::icons::{Assets, icon};
}

/// Typography rendering helper shared by kits that customize font metrics or
/// emphasis colors while preserving markdown, ruby, blur, and text-mark layout.
pub mod content {
    pub use crate::content::render_text_with;
}

/// Behavior helper utilities.
pub mod behaviors {
    pub use crate::behaviors::written;
}

/// Shared control state, focus handoff, shortcut registration, props, and styling hooks.
pub mod controls {
    pub use crate::controls::{
        ButtonProps, FilePrompt, Hooks, IconButtonProps, InputKind, InputProps, PickerStyle,
        Prominence, Role, States, SwitchProps, SwitchStyle, apply_clear_key, button, file_actions,
        focused, hooked, painted, painted_face, press, press_with_paste, register_input_editor,
        register_shortcut, register_textarea_editor, request_focus, take_focus_request, text_input,
        write_picked_paths,
    };
}

/// Styled look helpers.
pub mod look {
    pub use crate::look::{Colors, ControlSize, ControlStyle, Look, Shape, metrics, paint};
}

/// Layout helpers, props, and preview-list height measurements.
pub mod layout {
    pub use crate::layout::{
        AccordionProps, Grow, PreviewProps, REVEAL, Style, color, preview_height,
        record_preview_height, styled,
    };
}

/// Motion helpers (reduced motion check and spring interpolation).
pub mod motion {
    pub use crate::motion::{reduced, spring_from, spring_to};
}

/// Popover stack, placement math, open state, props, and anchor bounds.
pub mod overlay {
    pub use crate::overlay::{
        Entry, ModalProps, POPOVER_GAP, POPOVER_MARGIN, POPOVER_MIN_MAX_HEIGHT, PopoverProps,
        SplitProps, clear_open_popover, compute_popover_placement, has_open_descendant, is_open,
        modal_corner, modal_inner_corner, open_at, opener_bounds, opener_place, panel,
        panel_placed, panel_with, popover_stack_depth, popup_corner, popup_inner_corner,
        record_open_popover, set_open, with_popover_scope,
    };
}

/// Search palette state, props, and navigation item collection.
pub mod search {
    pub use crate::search::{
        GROWTH, SearchItemProps, SearchProps, begin_collecting, clear_palette, close,
        collect_nav_item, field_bounds, finish_collecting, mark_bar_toolbar_built, open_key,
        palette_closing, palette_highlight, palette_items_len, record_field_bounds,
        set_palette_highlight, set_palette_open, shortcut_text, take_collected,
    };
}

/// Table selection, props, and shift-click anchor helpers.
pub mod table {
    pub use crate::table::{
        TableColumnDef, TableMenuFn, TableProps, TableRowData, get_anchor, key_matches,
        read_selection, set_anchor,
    };
}

/// Media player seek-bar bounds and runtime state helpers.
pub mod media {
    pub use crate::media::{
        MediaOp, format_media_time, media, player_field, record_seek_bounds, seek_bounds,
    };
}

/// Skeleton quad painter helper.
pub mod skeleton {
    pub use crate::skeleton::paint_skeleton_quad;
}

/// Shared stateful helpers and props for the 15 extended controls.
pub mod extra {
    pub use crate::extra::{
        AlertActionSpec, AvatarProps, BannerProps, BottomSheetProps, DatePickerProps,
        NumberInputProps, ReorderableProps, SplitPaneProps, TimePickerProps, TooltipProps,
        TreeViewProps, clamp_time_minutes, date_value, date_ymd, days_in_month, disclosure_open,
        format_iso_date, format_shortcut_keys, format_time_minutes, native_tooltip_card,
        parse_iso_date, parse_time_minutes, reorder_active_drag, reorder_cancel_drag,
        reorder_finish_drag, reorder_start_drag, reorder_update_over, set_disclosure_open,
        shift_date, split_bounds, split_is_dragging, split_ratio_get, split_ratio_set,
        split_record_bounds, split_set_dragging, standard_tooltip, tooltip_bounds,
        tooltip_handle_hover, tooltip_handle_mouse_down, tooltip_is_expanded, tooltip_is_hovered,
        tooltip_record_bounds, tree_expanded_get, tree_expanded_set, tree_selection_get,
        tree_selection_set,
    };
}
