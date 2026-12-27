//! The icons the GTK runtime draws: its table of Bern names and theme
//! icons, the same file as in `bern-gtk` so the check and the runtime
//! agree. Each crate keeps its own copy, as published crates hold only
//! their own files.

/// `(Bern name, freedesktop symbolic icon)`, sorted by Bern name.
pub const ICONS: &[(&str, &str)] = include!("icon_table.rs");

/// Whether the runtime draws `name`.
pub fn has(name: &str) -> bool {
    ICONS
        .binary_search_by(|(known, _)| known.cmp(&name))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_sorted_and_draws_the_bern_icon_set() {
        assert!(ICONS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for name in bern_target_api::icon_set::NAMES {
            assert!(has(name), "the GTK icon table lacks {name}");
        }
        assert!(!has("no.such.symbol"));
    }

    #[test]
    fn the_table_is_the_runtime_s() {
        let runtime =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../bern-gtk/src/icon_table.rs");
        // Only in a checkout: a published crate stands alone.
        if let Ok(runtime) = std::fs::read_to_string(runtime) {
            assert_eq!(runtime, include_str!("icon_table.rs"));
        }
    }

    #[test]
    fn outline_and_fill_pairs_have_distinct_theme_icons() {
        let lookup = |name: &str| {
            ICONS
                .binary_search_by(|(known, _)| known.cmp(&name))
                .map(|index| ICONS[index].1)
                .unwrap_or_else(|_| panic!("missing icon {name}"))
        };
        for (outline, fill) in [
            ("quote.bubble", "quote.bubble.fill"),
            ("text.bubble", "text.bubble.fill"),
            ("info.circle", "info.circle.fill"),
        ] {
            let outline_icon = lookup(outline);
            let fill_icon = lookup(fill);
            assert!(outline_icon.ends_with("-symbolic"), "{outline}");
            assert!(fill_icon.ends_with("-symbolic"), "{fill}");
            assert_ne!(
                outline_icon, fill_icon,
                "{outline} and {fill} should map to distinct symbolic icons"
            );
        }
    }
}
