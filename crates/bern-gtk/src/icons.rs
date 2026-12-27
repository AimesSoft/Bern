//! Bern icon names (SF Symbols naming) as freedesktop symbolic icons of
//! Adwaita, which the application keeps as its icon theme where it is
//! installed (other themes, Breeze on KDE among them, lack many of these
//! names or color them). Every name is in Adwaita 46 and in the releases
//! after it, which dropped some emblems. `bern-backend-gtk` keeps the same
//! table, and its check rejects the names it lacks;
//! `image-missing-symbolic` is only a last resort.

use std::cell::RefCell;
use std::path::Path;

const ICONS: &[(&str, &str)] = include!("icon_table.rs");

/// Built-in 20×20 symbolic SVG path outlines (`d="..."`, nonzero fill) for
/// outline/fill icon pairs that Adwaita does not ship in matching weights.
/// Registered into `GtkIconTheme` under `hicolor/scalable/actions` so native
/// GTK widgets tint and scale them identically to system symbolic icons.
/// Derived from Microsoft Fluent System Icons (MIT License).
const BUILTIN_SYMBOLIC_PATHS: &[(&str, &str)] = &[
    (
        "bern-info-circle-fill-symbolic",
        "M10 2C14.4183 2 18 5.58172 18 10C18 14.4183 14.4183 18 10 18C5.58172 18 2 14.4183 2 10C2 5.58172 5.58172 2 10 2ZM10 8.5C9.72386 8.5 9.5 8.72386 9.5 9V13.5C9.5 13.7761 9.72386 14 10 14C10.2761 14 10.5 13.7761 10.5 13.5V9C10.5 8.72386 10.2761 8.5 10 8.5ZM10 6C9.58579 6 9.25 6.33579 9.25 6.75C9.25 7.16421 9.58579 7.5 10 7.5C10.4142 7.5 10.75 7.16421 10.75 6.75C10.75 6.33579 10.4142 6 10 6Z",
    ),
    (
        "bern-info-circle-symbolic",
        "M10 2C14.4183 2 18 5.58172 18 10C18 14.4183 14.4183 18 10 18C5.58172 18 2 14.4183 2 10C2 5.58172 5.58172 2 10 2ZM10 3C6.13401 3 3 6.13401 3 10C3 13.866 6.13401 17 10 17C13.866 17 17 13.866 17 10C17 6.13401 13.866 3 10 3ZM10 8.5C10.2761 8.5 10.5 8.72386 10.5 9V13.5C10.5 13.7761 10.2761 14 10 14C9.72386 14 9.5 13.7761 9.5 13.5V9C9.5 8.72386 9.72386 8.5 10 8.5ZM10 6C10.4142 6 10.75 6.33579 10.75 6.75C10.75 7.16421 10.4142 7.5 10 7.5C9.58579 7.5 9.25 7.16421 9.25 6.75C9.25 6.33579 9.58579 6 10 6Z",
    ),
    (
        "bern-quote-bubble-fill-symbolic",
        "M13 4C13 2.89543 12.1046 2 11 2C9.89543 2 9 2.89543 9 4C9 5.10457 9.89543 6 11 6C11.309 6 11.6015 5.92995 11.8628 5.80486C11.7521 6.47377 11.5779 7.05617 11.3527 7.58352C10.9446 8.53915 10.3576 9.34113 9.6255 10.1687C9.44254 10.3755 9.46188 10.6915 9.66871 10.8745C9.87554 11.0575 10.1915 11.0381 10.3745 10.8313C11.1424 9.96322 11.8054 9.06955 12.2723 7.97626C12.7404 6.88025 13 5.6107 13 4ZM15.433 7.19078C15.4649 7.11624 15.4956 7.04024 15.5251 6.96263C14.8696 6.85837 14.2847 6.54174 13.8434 6.08545C13.7093 6.91778 13.4905 7.67001 13.192 8.369C12.6663 9.59993 11.9272 10.5853 11.1235 11.4939C10.5746 12.1144 9.62663 12.1724 9.00614 11.6235C8.38565 11.0746 8.32761 10.1266 8.87651 9.50614C9.57281 8.71901 10.0837 8.00872 10.433 7.19078C10.4649 7.11624 10.4956 7.04024 10.5251 6.96263C9.09394 6.73503 8 5.49527 8 4C8 3.64936 8.06015 3.31278 8.17071 3H4.6C3.16406 3 2 4.14876 2 5.56582V12.2764C2 13.6935 3.16406 14.8423 4.6 14.8423H5.19937L5.2 17.0133C5.2 17.2262 5.26989 17.4335 5.39921 17.6042C5.73 18.0406 6.35668 18.1298 6.79895 17.8034L10.81 14.8423H15.4C16.8359 14.8423 18 13.6935 18 12.2764V8.78907C17.4934 9.82824 16.8337 10.691 16.1235 11.4939C15.5746 12.1144 14.6266 12.1724 14.0061 11.6235C13.3856 11.0746 13.3276 10.1266 13.8765 9.50614C14.5728 8.71901 15.0837 8.00872 15.433 7.19078ZM16 2C17.1046 2 18 2.89543 18 4C18 5.6107 17.7404 6.88025 17.2723 7.97626C16.8054 9.06955 16.1424 9.96322 15.3745 10.8313C15.1915 11.0381 14.8755 11.0575 14.6687 10.8745C14.4619 10.6915 14.4425 10.3755 14.6255 10.1687C15.3576 9.34113 15.9446 8.53915 16.3527 7.58352C16.5779 7.05617 16.7521 6.47377 16.8628 5.80486C16.6015 5.92995 16.309 6 16 6C14.8954 6 14 5.10457 14 4C14 2.89543 14.8954 2 16 2Z",
    ),
    (
        "bern-quote-bubble-symbolic",
        "M13 4C13 2.89543 12.1046 2 11 2C9.89543 2 9 2.89543 9 4C9 5.10457 9.89543 6 11 6C11.309 6 11.6015 5.92995 11.8628 5.80486C11.7521 6.47377 11.5779 7.05617 11.3527 7.58352C10.9446 8.53915 10.3576 9.34113 9.6255 10.1687C9.44254 10.3755 9.46188 10.6915 9.66871 10.8745C9.87554 11.0575 10.1915 11.0381 10.3745 10.8313C11.1424 9.96322 11.8054 9.06955 12.2723 7.97626C12.7404 6.88025 13 5.6107 13 4ZM18 8.78907V12.2764C18 13.6935 16.8359 14.8423 15.4 14.8423H10.81L6.79895 17.8034C6.35668 18.1298 5.73 18.0406 5.39921 17.6042C5.26989 17.4335 5.2 17.2262 5.2 17.0133L5.19937 14.8423H4.6C3.16406 14.8423 2 13.6935 2 12.2764V5.56582C2 4.14876 3.16406 3 4.6 3H8.17071C8.06015 3.31278 8 3.64936 8 4H4.6C3.70383 4 3 4.71348 3 5.56582V12.2764C3 13.1288 3.70383 13.8423 4.6 13.8423H6.19908L6.2 17L6.20346 16.9997L6.20502 16.9988L10.4809 13.8423H15.4C16.2962 13.8423 17 13.1288 17 12.2764V10.4204C17.3706 9.91978 17.7103 9.38326 18 8.78907ZM16 2C17.1046 2 18 2.89543 18 4C18 5.6107 17.7404 6.88025 17.2723 7.97626C16.8054 9.06955 16.1424 9.96322 15.3745 10.8313C15.1915 11.0381 14.8755 11.0575 14.6687 10.8745C14.4619 10.6915 14.4425 10.3755 14.6255 10.1687C15.3576 9.34113 15.9446 8.53915 16.3527 7.58352C16.5779 7.05617 16.7521 6.47377 16.8628 5.80486C16.6015 5.92995 16.309 6 16 6C14.8954 6 14 5.10457 14 4C14 2.89543 14.8954 2 16 2Z",
    ),
    (
        "bern-text-bubble-fill-symbolic",
        "M5.39921 17.6042C5.73 18.0406 6.35668 18.1298 6.79895 17.8034L10.81 14.8423H15.4C16.8359 14.8423 18 13.6935 18 12.2764V5.56582C18 4.14876 16.8359 3 15.4 3H4.6C3.16406 3 2 4.14876 2 5.56582V12.2764C2 13.6935 3.16406 14.8423 4.6 14.8423H5.19937L5.2 17.0133C5.2 17.2262 5.26989 17.4335 5.39921 17.6042ZM9.5 10C9.22386 10 9 9.77614 9 9.5C9 9.22386 9.22386 9 9.5 9H15C15.2761 9 15.5 9.22386 15.5 9.5C15.5 9.77614 15.2761 10 15 10H9.5ZM7.5 9C7.77614 9 8 9.22386 8 9.5C8 9.77614 7.77614 10 7.5 10H5C4.72386 10 4.5 9.77614 4.5 9.5C4.5 9.22386 4.72386 9 5 9H7.5ZM5 11H10.5C10.7761 11 11 11.2239 11 11.5C11 11.7761 10.7761 12 10.5 12H5C4.72386 12 4.5 11.7761 4.5 11.5C4.5 11.2239 4.72386 11 5 11ZM12.5 12C12.2239 12 12 11.7761 12 11.5C12 11.2239 12.2239 11 12.5 11H15C15.2761 11 15.5 11.2239 15.5 11.5C15.5 11.7761 15.2761 12 15 12H12.5Z",
    ),
    (
        "bern-text-bubble-symbolic",
        "M15.4 13.8423H10.4809L6.20502 16.9988L6.20346 16.9997L6.2 17L6.19908 13.8423H4.6C3.70383 13.8423 3 13.1288 3 12.2764V5.56582C3 4.71348 3.70383 4 4.6 4H15.4C16.2962 4 17 4.71348 17 5.56582V12.2764C17 13.1288 16.2962 13.8423 15.4 13.8423ZM5.39921 17.6042C5.73 18.0406 6.35668 18.1298 6.79895 17.8034L10.81 14.8423H15.4C16.8359 14.8423 18 13.6935 18 12.2764V5.56582C18 4.14876 16.8359 3 15.4 3H4.6C3.16406 3 2 4.14876 2 5.56582V12.2764C2 13.6935 3.16406 14.8423 4.6 14.8423H5.19937L5.2 17.0133C5.2 17.2262 5.26989 17.4335 5.39921 17.6042ZM9.5 10H15C15.2761 10 15.5 9.77614 15.5 9.5C15.5 9.22386 15.2761 9 15 9H9.5C9.22386 9 9 9.22386 9 9.5C9 9.77614 9.22386 10 9.5 10ZM7.5 9H5C4.72386 9 4.5 9.22386 4.5 9.5C4.5 9.77614 4.72386 10 5 10H7.5C7.77614 10 8 9.77614 8 9.5C8 9.22386 7.77614 9 7.5 9ZM5 11C4.72386 11 4.5 11.2239 4.5 11.5C4.5 11.7761 4.72386 12 5 12H10.5C10.7761 12 11 11.7761 11 11.5C11 11.2239 10.7761 11 10.5 11H5ZM12.5 12C12.2239 12 12 11.7761 12 11.5C12 11.2239 12.2239 11 12.5 11H15C15.2761 11 15.5 11.2239 15.5 11.5C15.5 11.7761 15.2761 12 15 12H12.5Z",
    ),
];

const HICOLOR_INDEX_THEME: &str = "[Icon Theme]\nName=Hicolor\nHidden=true\nDirectories=scalable/actions\n\n[scalable/actions]\nSize=20\nContext=Actions\nType=Scalable\n";

fn symbolic_svg(path_data: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path fill="currentColor" fill-rule="nonzero" d="{}"/></svg>"#,
        path_data.trim()
    )
}

fn builtin_fingerprint() -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &(theme_name, path_data) in BUILTIN_SYMBOLIC_PATHS {
        for &byte in theme_name
            .as_bytes()
            .iter()
            .chain(b"\0")
            .chain(path_data.as_bytes())
        {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    hash
}

fn prepare_symbolic_theme_dir(dir: &Path) -> std::path::PathBuf {
    // Place symbolic SVGs under the standard freedesktop `hicolor/scalable/actions`
    // hierarchy so GTK 4's `GtkIconTheme` marks them `is_symbolic == true` and
    // tints them dynamically with the active light/dark foreground color.
    let icons_dir = dir.join("hicolor").join("scalable").join("actions");
    let _ = std::fs::create_dir_all(&icons_dir);
    let _ = std::fs::write(dir.join("hicolor").join("index.theme"), HICOLOR_INDEX_THEME);
    icons_dir
}

fn install_builtin_symbolic_icons() {
    let dir = gtk::glib::user_cache_dir()
        .join("bern-icons")
        .join(format!("builtin-v1-{:016x}", builtin_fingerprint()));
    let icons_dir = prepare_symbolic_theme_dir(&dir);
    for &(theme_name, path_data) in BUILTIN_SYMBOLIC_PATHS {
        let file = icons_dir.join(format!("{theme_name}.svg"));
        if !file.is_file() {
            let _ = std::fs::write(&file, symbolic_svg(path_data).as_bytes());
        }
    }
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_search_path(&dir);
    }
}

thread_local! {
    /// Registered application `.svg` icons: `(bern_name, theme_symbolic_name)`.
    static APP_ICONS: RefCell<Vec<(&'static str, &'static str)>> = const { RefCell::new(Vec::new()) };
}

/// Register built-in and application `.svg` icons into per-build symbolic icon
/// directories added to GTK's icon theme search path so every widget tints them
/// natively.
pub(crate) fn install(
    app_id: &str,
    fingerprint: u64,
    icons: &'static [(&'static str, &'static str)],
) {
    install_builtin_symbolic_icons();
    if icons.is_empty() {
        return;
    }
    let dir = gtk::glib::user_cache_dir()
        .join("bern-icons")
        .join(format!("{app_id}-v2-{fingerprint:016x}"));
    let icons_dir = prepare_symbolic_theme_dir(&dir);
    let mut mapped = Vec::with_capacity(icons.len());
    for (index, (bern_name, svg)) in icons.iter().enumerate() {
        let theme_name: &'static str =
            Box::leak(format!("bern-app-icon-{index}-symbolic").into_boxed_str());
        let file = icons_dir.join(format!("{theme_name}.svg"));
        let _ = std::fs::write(&file, svg.as_bytes());
        mapped.push((*bern_name, theme_name));
    }
    APP_ICONS.with(|cell| *cell.borrow_mut() = mapped);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_search_path(&dir);
    }
}

/// The theme icon of a Bern icon name or registered application `.svg` icon.
pub(crate) fn name(icon: &str) -> &'static str {
    if let Some(theme) = APP_ICONS.with(|cell| {
        cell.borrow()
            .iter()
            .find(|(bern, _)| *bern == icon)
            .map(|(_, theme)| *theme)
    }) {
        return theme;
    }
    ICONS
        .iter()
        .find(|(bern, _)| *bern == icon)
        .map(|(_, theme)| *theme)
        .unwrap_or("image-missing-symbolic")
}

pub(crate) fn image(icon: &str) -> gtk::Image {
    gtk::Image::from_icon_name(name(icon))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bern_names_map_to_symbolic_theme_icons() {
        assert_eq!(name("plus"), "list-add-symbolic");
        assert_eq!(name("star.fill"), "starred-symbolic");
        assert_eq!(name("checkmark.circle.fill"), "object-select-symbolic");
        assert_eq!(name("gearshape"), "preferences-system-symbolic");
        assert_eq!(name("no.such.icon"), "image-missing-symbolic");
    }

    #[test]
    fn every_bern_name_is_listed_once() {
        assert!(ICONS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        for (bern, theme) in ICONS {
            assert!(theme.ends_with("-symbolic"), "{bern}");
        }
    }

    #[test]
    fn builtin_symbolic_icons_cover_all_bern_entries_and_distinguish_pairs() {
        assert!(
            BUILTIN_SYMBOLIC_PATHS
                .windows(2)
                .all(|pair| pair[0].0 < pair[1].0)
        );
        for &(theme, path) in BUILTIN_SYMBOLIC_PATHS {
            assert!(
                theme.starts_with("bern-") && theme.ends_with("-symbolic"),
                "{theme}"
            );
            assert!(
                path.starts_with('M') && path.trim_end().ends_with('Z'),
                "{theme}"
            );
            assert!(
                ICONS.iter().any(|&(_, mapped)| mapped == theme),
                "unused built-in symbolic icon {theme}"
            );
        }
        for &(bern, theme) in ICONS {
            if theme.starts_with("bern-") {
                assert!(
                    BUILTIN_SYMBOLIC_PATHS
                        .binary_search_by(|(known, _)| known.cmp(&theme))
                        .is_ok(),
                    "{bern}: missing built-in symbolic SVG for {theme}"
                );
            }
        }
        for (outline, fill) in [
            ("quote.bubble", "quote.bubble.fill"),
            ("text.bubble", "text.bubble.fill"),
            ("info.circle", "info.circle.fill"),
        ] {
            let outline_theme = name(outline);
            let fill_theme = name(fill);
            assert_ne!(outline_theme, fill_theme, "{outline} vs {fill}");
            let outline_path = BUILTIN_SYMBOLIC_PATHS
                .binary_search_by(|(known, _)| known.cmp(&outline_theme))
                .map(|index| BUILTIN_SYMBOLIC_PATHS[index].1)
                .unwrap();
            let fill_path = BUILTIN_SYMBOLIC_PATHS
                .binary_search_by(|(known, _)| known.cmp(&fill_theme))
                .map(|index| BUILTIN_SYMBOLIC_PATHS[index].1)
                .unwrap();
            assert_ne!(outline_path, fill_path, "{outline} vs {fill} SVG paths");
        }
    }

    /// Where Adwaita is installed, every icon of the table is in it, in
    /// libadwaita's own resources (`adw-`), or in Bern's built-in symbolic
    /// table (`bern-`).
    #[test]
    fn every_theme_icon_is_in_adwaita() {
        let root = std::path::Path::new("/usr/share/icons/Adwaita");
        if !root.is_dir() {
            return;
        }
        fn files(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    files(&path, found);
                } else if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                    found.push(stem.to_owned());
                }
            }
        }
        let mut found = Vec::new();
        files(root, &mut found);
        for (bern, theme) in ICONS {
            let in_builtin = BUILTIN_SYMBOLIC_PATHS
                .binary_search_by(|(known, _)| known.cmp(theme))
                .is_ok();
            assert!(
                theme.starts_with("adw-") || in_builtin || found.iter().any(|stem| stem == theme),
                "{bern}: Adwaita has no {theme}"
            );
        }
    }
}
