//! Style overrides on Qt 6 (Linux): what the target shows. The generator
//! describes each rule to the runtime as a `B::StyleDef` (see `cpp/styles.rs`).

use bern_ir::style::StyleState::{Disabled, Focus, Hover, Pressed, Selected};
use bern_target_api::StyleSupport;

/// The platform name rules and exemptions use for this target.
#[allow(dead_code)]
pub const PLATFORM: &str = "linux";

const BUTTON_STATES: &[&str] = &[
    "background",
    "foreground",
    "border",
    "shadow",
    "scale",
    "offset",
    "opacity",
    "system",
    "none",
];
const ROW_STATES: &[&str] = &[
    "background",
    "foreground",
    "scale",
    "offset",
    "opacity",
    "system",
    "none",
];
const BUTTON_BASE: &[&str] = &[
    "background",
    "foreground",
    "border",
    "shadow",
    "corner",
    "padding",
    "size",
];

/// What Qt 6 Quick Controls 2 shows on Linux.
pub const SUPPORT: &[StyleSupport] = &[
    StyleSupport {
        component: "PopoverButton",
        base: &["background", "foreground"],
        states: &[],
    },
    StyleSupport {
        component: "Sidebar",
        base: &["background"],
        states: &[],
    },
    StyleSupport {
        component: "Detail",
        base: &["background"],
        states: &[],
    },
    StyleSupport {
        component: "Switch",
        base: &["foreground"],
        states: &[],
    },
    StyleSupport {
        component: "Stack",
        base: &["background", "foreground", "border", "corner", "shadow"],
        states: &[(Hover, &["background", "border", "shadow"])],
    },
    StyleSupport {
        component: "Button",
        base: BUTTON_BASE,
        states: &[
            (Hover, BUTTON_STATES),
            (Pressed, BUTTON_STATES),
            (Focus, &["system", "none"]),
            (Disabled, BUTTON_STATES),
        ],
    },
    StyleSupport {
        component: "IconButton",
        base: BUTTON_BASE,
        states: &[
            (Hover, BUTTON_STATES),
            (Pressed, BUTTON_STATES),
            (Focus, &["system", "none"]),
            (Disabled, BUTTON_STATES),
        ],
    },
    StyleSupport {
        component: "SidebarItem",
        base: &["background", "foreground", "corner", "padding"],
        states: &[
            (Hover, ROW_STATES),
            (Pressed, ROW_STATES),
            (
                Selected,
                &[
                    "fill",
                    "indicator",
                    "background",
                    "foreground",
                    "scale",
                    "offset",
                    "opacity",
                    "system",
                    "none",
                ],
            ),
        ],
    },
];
