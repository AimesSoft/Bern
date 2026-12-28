//! A toolbar extracted into a component still attaches to its owning page.
use bern_backend_swiftui::{Generator, Platform};
use std::{fs, path::Path};

mod support;

const UI: &str = r#"
use bern::prelude::*;
#[bern::value]
pub enum Mode {
    #[label(tr! { "en" => "All" })]
    All,
    #[label(tr! { "en" => "Recent" })]
    Recent,
}
#[bern::session]
pub struct Draft { pub query: String, pub detail: bool, pub mode: Mode }

#[component]
pub fn app(app: probe::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Probe" }, initial: open) {
                page(app: app)
            }
        }
    }
}

#[component]
pub fn page(app: probe::Client, #[session] draft: Draft) -> impl View {
    ui! {
        if draft.detail {
            Stack {
                alias(app: app, title: app.title)
                Text(content: tr! { "en" => "Detail content" })
            }
        } else {
            Column {
                palette(app: app, title: app.title)
                Text(content: tr! { "en" => "List content" })
                nested(app: app)
                Stack {
                    icon_palette(app: app)
                    default_picker()
                }
            }
        }
    }
}

#[component]
pub fn alias(app: probe::Client, #[content] title: String) -> impl View {
    ui! { palette(app: app, title: title) }
}

#[component]
pub fn palette(app: probe::Client, #[content] title: String, #[session] draft: Draft) -> impl View {
    ui! {
        Toolbar {
            if draft.detail {
                Button(id: back, label: title, shortcut: "cmd+[") => draft.detail.set(false)
            }
            Spacer
            Search(id: search, value: draft.query, style: palette, shortcut: "cmd+k") {
                Text(content: title)
            }
            Button(id: add, label: title) => app.add()
        }
    }
}

#[component]
pub fn nested(app: probe::Client) -> impl View {
    ui! {
        Column {
            field(app: app)
            Text(content: tr! { "en" => "Nested content" })
        }
    }
}

#[component]
pub fn field(app: probe::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Toolbar {
            Search(id: field, value: draft.query, prompt: tr! { "en" => "Find" })
            Button(id: add, label: tr! { "en" => "Add" }) => app.add()
        }
    }
}

#[component]
pub fn icon_palette(app: probe::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Toolbar {
            Spacer
            Search(id: search_icon, value: draft.query, style: palette, display: icon, prompt: tr! { "en" => "Search" })
            IconButton(id: open, icon: "folder", label: tr! { "en" => "Open" }) => app.add()
        }
    }
}

#[component]
pub fn default_picker(#[session] draft: Draft) -> impl View {
    ui! {
        Column {
            Picker(id: kind, label: tr! { "en" => "Kind" }, value: draft.mode)
        }
    }
}
"#;

#[test]
fn toolbar_components_attach_search_and_actions_to_the_container() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join(format!(
        "target/bern-test/toolbar-components-{}",
        std::process::id()
    ));
    for (package, source) in [
        (
            "probe-protocol",
            r#"
#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;
    #[state] pub struct State { pub count: i64, #[content] pub title: String }
    #[commands] pub trait Commands { fn add(&mut self) -> Result<(), CommandError>; }
}
"#,
        ),
        ("probe-ui", UI),
        ("probe-core", ""),
    ] {
        fs::create_dir_all(dir.join(package).join("src")).unwrap();
        fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "toolbar_probe"
bundle_id = "dev.bern.toolbar-probe"
version = "0.1.0"
name = { en = "Toolbar Probe" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"
[engine]
package = "probe-core"
type = "probe_core::Engine"
[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    for platform in [Platform::Macos, Platform::Ios, Platform::Tvos] {
        let swift = Generator::new(&compiled.app, platform).generate(0);
        let body = |name: &str| {
            let marker = format!("/// Generated from the `{name}` component.");
            let rest = swift.split_once(&marker).unwrap().1;
            rest.split("/// Generated from")
                .next()
                .unwrap()
                .split("// MARK: - Windows")
                .next()
                .unwrap()
        };
        let palette = body("palette");
        assert!(palette.contains(": ViewModifier {"), "{palette}");
        assert!(
            palette.contains("func body(content bernContent: Content) -> some View {"),
            "{palette}"
        );
        assert!(
            palette.contains(".modifier(BernPaletteDetail())"),
            "{palette}"
        );
        assert!(palette.contains(".toolbar {"), "{palette}");
        for target in ["palette.back", "palette.search", "palette.add"] {
            assert!(palette.contains(target), "missing {target}: {palette}");
        }
        assert!(palette.contains("BernSearchPalette(text:"), "{palette}");
        assert!(palette.contains(".navigation"), "{palette}");
        assert!(palette.contains("bernEngine.add("), "{palette}");
        assert!(
            palette.contains("@Environment(BernEngine.self)"),
            "{palette}"
        );
        assert!(
            palette.contains("@Environment(App_Draft.self)"),
            "{palette}"
        );
        assert!(palette.contains("if !bernInert {"), "{palette}");
        let alias = body("alias");
        assert!(alias.contains(": ViewModifier {"), "{alias}");
        assert!(
            alias.contains(".modifier(AppView_palette(title: title))"),
            "{alias}"
        );
        let page = body("page");
        assert!(
            page.contains(".modifier(AppView_alias(title: bernEngine.title))"),
            "{page}"
        );
        assert!(
            page.contains(".modifier(AppView_palette(title: bernEngine.title))"),
            "{page}"
        );
        assert!(page.contains("AppView_nested()"), "{page}");
        assert!(!page.contains(".modifier(AppView_nested("), "{page}");
        assert!(
            !page.contains(".modifier(AppView_field("),
            "nested toolbar leaked: {page}"
        );
        let field = body("field");
        assert!(field.contains(": ViewModifier {"), "{field}");
        assert!(field.contains(".modifier(BernSearchable(text:"), "{field}");
        assert!(field.contains("field.field"), "{field}");
        let nested = body("nested");
        assert!(nested.contains(": View {"), "{nested}");
        assert!(nested.contains(".modifier(AppView_field())"), "{nested}");
        let icon_palette = body("icon_palette");
        assert!(
            icon_palette.contains("iconOnly: true"),
            "icon palette should request icon-only trigger: {icon_palette}"
        );
        if platform == Platform::Macos {
            assert!(
                icon_palette.contains("SwiftUI.ControlGroup {"),
                "macOS icon palette group should join items in ControlGroup: {icon_palette}"
            );
        }
        let default_picker = body("default_picker");
        if platform == Platform::Macos {
            assert!(
                default_picker.contains(".pickerStyle(.menu).tint(nil as SwiftUI.Color?)"),
                "default picker must drop accent tint on macOS: {default_picker}"
            );
        } else {
            assert!(
                default_picker.contains("SwiftUI.Menu {")
                    && default_picker.contains(".pickerStyle(.inline)"),
                "default picker on UIKit uses a neutral inline menu row: {default_picker}"
            );
        }
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn inert_split_view_collapses_sidebar_and_backdrop_hides_scroll_edge() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = root.join(format!(
        "target/bern-test/covered-split-{}",
        std::process::id()
    ));
    let protocol = r#"
#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;
    #[value] pub enum Tab { Home, Archive }
    #[state] pub struct State { pub covering: bool }
    #[commands] pub trait Commands { fn close(&mut self) -> Result<(), CommandError>; }
}
"#;
    let ui = r#"
use bern::prelude::*;
use probe_protocol::probe::{self, Tab};
#[bern::session]
pub struct Draft { pub tab: Tab }

#[component]
pub fn app(app: probe::Client, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Probe" }, chrome: unified, initial: open) {
                Stack {
                    Stack(enabled: !app.covering) {
                        SplitView {
                            Sidebar(id: nav, selection: draft.tab) {
                                SidebarItem(value: Tab::Home, label: tr! { "en" => "Home" }, icon: "house")
                                SidebarItem(value: Tab::Archive, label: tr! { "en" => "Archive" }, icon: "archivebox")
                            }
                            Detail(titled: false) {
                                Toolbar {
                                    Button(id: open_item, label: tr! { "en" => "Open" }) => app.close()
                                }
                                Text(content: tr! { "en" => "Body" })
                            }
                        }
                    }
                    if app.covering {
                        Stack(align: top_leading) {
                            Toolbar {
                                Button(id: back, label: tr! { "en" => "Back" }) => app.close()
                            }
                            cover_body()
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn cover_body() -> impl View {
    ui! {
        Stack(align: top_leading) {
            Stack(under_bars: true, align: top_leading) {
                Canvas { Shape(kind: rect, fill: surface.canvas) }
            }
            ScrollView {
                Text(content: tr! { "en" => "Detail" })
            }
        }
    }
}
"#;
    for (package, source) in [
        ("probe-protocol", protocol),
        ("probe-ui", ui),
        ("probe-core", ""),
    ] {
        fs::create_dir_all(dir.join(package).join("src")).unwrap();
        fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "covered_split_probe"
bundle_id = "dev.bern.covered-split-probe"
version = "0.1.0"
name = { en = "Covered Split Probe" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"
[engine]
package = "probe-core"
type = "probe_core::Engine"
[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let swift = Generator::new(&compiled.app, Platform::Macos).generate(0);
    assert!(
        swift.contains("BernSplitView(selectionID: AnyHashable("),
        "{swift}"
    );
    let cover = swift
        .split_once("/// Generated from the `cover_body` component.")
        .unwrap()
        .1;
    assert_eq!(cover.matches(".bernScrollEdgeEffectHidden()").count(), 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn covered_split_view_without_cover_toolbar_holds_toolbar_height() {
    let dir = std::env::temp_dir().join(format!(
        "bern-covered-toolbar-height-{}",
        std::process::id()
    ));
    let protocol = r#"
#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;
    #[value] pub enum Tab { Home, Archive }
    #[state] pub struct State { pub covering: bool }
    #[commands] pub trait Commands { fn open(&mut self) -> Result<(), CommandError>; }
}
"#;
    let ui = r#"
use bern::prelude::*;
use probe_protocol::probe::{self, Tab};
#[bern::session]
pub struct Draft { pub tab: Tab, pub query: String }

#[component]
pub fn app(app: probe::Client, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Probe" }, chrome: unified, initial: open) {
                Stack {
                    Stack(enabled: !app.covering) {
                        SplitView {
                            Sidebar(id: nav, selection: draft.tab) {
                                SidebarItem(value: Tab::Home, label: tr! { "en" => "Home" }, icon: "house")
                                SidebarItem(value: Tab::Archive, label: tr! { "en" => "Archive" }, icon: "archivebox")
                            }
                            Detail(titled: false) {
                                Toolbar {
                                    Button(id: open_item, label: tr! { "en" => "Open" }) => app.open()
                                }
                                Text(content: tr! { "en" => "Body" })
                            }
                        }
                    }
                    if app.covering {
                        cover_without_toolbar()
                    }
                    search_only_page()
                    empty_toolbar_page()
                }
            }
        }
    }
}

#[component]
pub fn cover_without_toolbar() -> impl View {
    ui! {
        Stack(align: top_leading) {
            Text(content: tr! { "en" => "Cover without toolbar" })
        }
    }
}

#[component]
pub fn search_only_page(#[session] draft: Draft) -> impl View {
    ui! {
        Column {
            Toolbar {
                Search(id: filter, value: draft.query, prompt: tr! { "en" => "Filter" })
            }
            Text(content: tr! { "en" => "Search only" })
        }
    }
}

#[component]
pub fn empty_toolbar_page() -> impl View {
    ui! {
        Column {
            Toolbar {}
            Text(content: tr! { "en" => "Empty toolbar" })
        }
    }
}
"#;
    for (package, source) in [
        ("probe-protocol", protocol),
        ("probe-ui", ui),
        ("probe-core", ""),
    ] {
        fs::create_dir_all(dir.join(package).join("src")).unwrap();
        fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "covered_toolbar_height_probe"
bundle_id = "dev.bern.covered-toolbar-height-probe"
version = "0.1.0"
name = { en = "Covered Toolbar Height Probe" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"
[engine]
package = "probe-core"
type = "probe_core::Engine"
[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let body = |swift: &str, name: &str| {
        let marker = format!("/// Generated from the `{name}` component.");
        let rest = swift.split_once(&marker).unwrap().1;
        rest.split("/// Generated from")
            .next()
            .unwrap()
            .split("// MARK: - Windows")
            .next()
            .unwrap()
            .to_string()
    };

    for platform in [
        Platform::Macos,
        Platform::Ios,
        Platform::Tvos,
        Platform::Watchos,
    ] {
        let swift = Generator::new(&compiled.app, platform).generate(0);
        let window = swift.split_once("// MARK: - Windows").unwrap().1;
        assert!(
            window.contains(".environment(\\.bernInert, !("),
            "covered SplitView wrapper must propagate bernInert on {platform:?}:\n{window}"
        );
        assert!(
            window.contains(".bernSidebarToggleFollowsCover()"),
            "SplitView sidebar must follow cover state on {platform:?}:\n{window}"
        );
        assert!(
            window.contains(".preference(key: BernHasActiveToolbar.self, value: true)"),
            "mounted Detail toolbar must report BernHasActiveToolbar under !bernInert on {platform:?}:\n{window}"
        );
        let cover = body(&swift, "cover_without_toolbar");
        assert!(
            !cover.contains("BernHasActiveToolbar") && !cover.contains(".toolbar {"),
            "cover page without Toolbar must not report active toolbar on {platform:?}:\n{cover}"
        );
        let search_only = body(&swift, "search_only_page");
        if platform == Platform::Macos {
            assert!(
                search_only.contains("if !bernInert {")
                    && search_only
                        .contains(".preference(key: BernHasActiveToolbar.self, value: true)"),
                "macOS toolbar search must report BernHasActiveToolbar when not inert:\n{search_only}"
            );
        } else {
            assert!(
                !search_only.contains("BernHasActiveToolbar"),
                "non-macOS automatic search must not report active toolbar on {platform:?}:\n{search_only}"
            );
        }
        let empty = body(&swift, "empty_toolbar_page");
        assert!(
            !empty.contains("BernHasActiveToolbar") && !empty.contains(".toolbar {"),
            "empty Toolbar must not report active toolbar on {platform:?}:\n{empty}"
        );
    }

    let style = include_str!("../templates/BernStyle.swift");
    assert!(style.contains("struct BernHasActiveToolbar: PreferenceKey"));
    assert!(style.contains("var bernHasActiveToolbar: Bool"));
    assert!(style.contains("var hasActiveToolbar = false"));
    assert!(style.contains(".onPreferenceChange(BernHasActiveToolbar.self)"));
    assert!(style.contains(".environment(\\.bernHasActiveToolbar, cover.hasActiveToolbar)"));
    assert!(style.contains("let holdHeight = covered && !hasActiveToolbar"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn toolbar_control_group_hides_shared_background_and_forwards_appearance() {
    let dir =
        std::env::temp_dir().join(format!("bern-toolbar-control-group-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let protocol = r#"
#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;
    #[state] pub struct State { pub show_alt: bool }
    #[commands] pub trait Commands { fn close(&mut self) -> Result<(), CommandError>; }
}
"#;
    let ui = r#"
use bern::prelude::*;
use probe_protocol::probe;

#[component]
pub fn app(app: probe::Client) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Probe" }, initial: open) {
                Stack(appearance: dark, tint: text.primary) {
                    leading_group_toolbar(app: app)
                    conditional_group_page(app: app)
                }
            }
        }
    }
}

#[component]
pub fn leading_group_toolbar(app: probe::Client) -> impl View {
    ui! {
        Toolbar {
            if window.menu_bar {
                ControlGroup(height: 36) {
                    IconButton(id: back, icon: "chevron.left", font_size: 16, label: tr! { "en" => "Back" }) => app.close()
                }
            } else {
                IconButton(id: back_plain, icon: "chevron.left", label: tr! { "en" => "Back" }) => app.close()
            }
            Spacer
        }
    }
}

#[component]
pub fn conditional_group_page(app: probe::Client) -> impl View {
    ui! {
        Column {
            Toolbar {
                if app.show_alt {
                    ControlGroup(height: 36) {
                        IconButton(id: close_alt, icon: "xmark", font_size: 16, label: tr! { "en" => "Close" }) => app.close()
                    }
                }
                Spacer
            }
            Text(content: tr! { "en" => "Body" })
        }
    }
}
"#;
    for (package, source) in [
        ("probe-protocol", protocol),
        ("probe-ui", ui),
        ("probe-core", ""),
    ] {
        fs::create_dir_all(dir.join(package).join("src")).unwrap();
        fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "toolbar_control_group_probe"
bundle_id = "dev.bern.toolbar-control-group-probe"
version = "0.1.0"
name = { en = "Toolbar ControlGroup Probe" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"
[engine]
package = "probe-core"
type = "probe_core::Engine"
[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let macos_app = compiled.app.on_platform("macos");
    let swift = Generator::new(&macos_app, Platform::Macos).generate(0);
    let body = |name: &str| {
        let marker = format!("/// Generated from the `{name}` component.");
        let rest = swift.split_once(&marker).unwrap().1;
        rest.split("/// Generated from")
            .next()
            .unwrap()
            .split("// MARK: - Windows")
            .next()
            .unwrap()
            .to_string()
    };

    let toolbar = body("leading_group_toolbar");
    assert!(
        toolbar.contains("@Environment(\\.colorScheme) private var bernColorScheme")
            && toolbar.contains("@Environment(\\.bernAccent) private var bernAccent"),
        "toolbar modifier with ControlGroup must read colorScheme and bernAccent:\n{toolbar}"
    );
    assert!(
        toolbar.contains("SwiftUI.ToolbarItem(placement: .navigation)")
            && toolbar.contains(".sharedBackgroundVisibility(.hidden)")
            && toolbar.contains("BernControlGroup(height: 36.0)")
            && toolbar.contains(".environment(\\.colorScheme, bernColorScheme)")
            && toolbar.contains(".environment(\\.bernAccent, bernAccent)")
            && toolbar.contains(".tint(bernAccent)")
            && toolbar.contains(".bernButtonLook(.icon)"),
        "toolbar ControlGroup must hide shared background, forward appearance/accent, and keep BernControlGroup button look:\n{toolbar}"
    );
    assert!(
        !toolbar.contains("ToolbarSpacer(.fixed")
            && !toolbar.contains("ToolbarItemGroup(placement: .navigation)"),
        "leading ControlGroup alone must not emit fixed spacer or empty group:\n{toolbar}"
    );

    let conditional = body("conditional_group_page");
    assert!(
        conditional.contains("if bernEngine.showAlt {")
            && conditional.contains("SwiftUI.ToolbarItem(placement: .navigation)")
            && conditional.contains(".sharedBackgroundVisibility(.hidden)")
            && conditional.contains("BernControlGroup(height: 36.0)")
            && conditional.contains(".bernButtonLook(.icon)"),
        "conditional ControlGroup inside Toolbar must emit ToolbarItem with hidden shared background:\n{conditional}"
    );

    let windows = swift
        .split_once("// MARK: - Windows")
        .expect("Windows section missing")
        .1;
    let tint_pos = windows
        .find(".bernTint(role: \"text.primary\")")
        .unwrap_or_else(|| panic!("missing .bernTint(role: \"text.primary\"):\n{windows}"));
    let scheme_pos = windows
        .find(".environment(\\.colorScheme, .dark)")
        .unwrap_or_else(|| panic!("missing .environment(\\.colorScheme, .dark):\n{windows}"));
    assert!(
        tint_pos < scheme_pos,
        ".bernTint(role:) must precede .environment(\\.colorScheme, .dark) so BernTintModifier reads the local colorScheme:\n{windows}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn conditional_toolbar_and_cover_stack_suppress_split_view() {
    let dir = std::env::temp_dir().join(format!(
        "bern-swiftui-conditional-toolbar-cover-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;
    #[state]
    pub struct State {
        pub cover_open: bool,
        pub toolbar_ready: bool,
        #[content]
        pub alt_label: Option<String>,
    }
    #[commands]
    pub trait Commands {
        fn close(&mut self) -> Result<(), CommandError>;
        fn act(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use probe_protocol::probe;

#[bern::value]
pub enum Section {
    #[label(tr! { "en" => "Home" })]
    Home,
    #[label(tr! { "en" => "Library" })]
    Library,
}

#[bern::session]
pub struct Nav {
    #[initial(Section::Home)]
    pub section: Section,
}

#[component]
pub fn shell_toolbar(app: probe::Client) -> impl View {
    ui! {
        Toolbar {
            Spacer
            IconButton(id: add, icon: "plus", label: tr! { "en" => "Add" }) => app.act()
        }
    }
}

#[component]
pub fn cover_toolbar(app: probe::Client) -> impl View {
    ui! {
        Toolbar {
            IconButton(id: back, icon: "chevron.left", label: tr! { "en" => "Back" }) => app.close()
            Spacer
        }
    }
}

#[component]
pub fn cover_backdrop() -> impl View {
    ui! {
        Canvas(width: 100, height: 100)
    }
}

#[component]
pub fn cover_body(app: probe::Client) -> impl View {
    ui! {
        Stack(align: top_leading) {
            Stack(under_bars: true, align: top_leading) {
                cover_backdrop()
            }
            Column {
                Button(id: play, label: tr! { "en" => "Play" }) => app.act()
            }
        }
    }
}

#[component]
pub fn inline_conditional_toolbar_page(app: probe::Client) -> impl View {
    ui! {
        Stack {
            if let Some(label) = app.alt_label {
                Toolbar {
                    Button(id: opt_act, label: label) => app.act()
                }
            }
            Text(content: tr! { "en" => "Body" })
        }
    }
}

#[component]
pub fn app(app: probe::Client, windows: AppWindows, #[session] nav: Nav) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "CoverDemo" }, initial: open) {
                Stack {
                    SplitView {
                        Sidebar(id: nav, selection: nav.section) {
                            SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                            SidebarItem(value: Section::Library, label: tr! { "en" => "Library" }, icon: "books.vertical")
                        }
                        Detail {
                            Stack {
                                shell_toolbar(app: app)
                                Text(content: tr! { "en" => "Main" })
                            }
                        }
                    }
                    if app.cover_open {
                        Stack(align: top_leading) {
                            if app.toolbar_ready {
                                cover_toolbar(app: app)
                            }
                            cover_body(app: app)
                        }
                    }
                    if false {
                        inline_conditional_toolbar_page(app: app)
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("probe-protocol", protocol),
        ("probe-ui", ui),
        ("probe-core", ""),
    ] {
        fs::create_dir_all(dir.join(package).join("src")).unwrap();
        fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "conditional_toolbar_cover"
bundle_id = "dev.bern.conditional-toolbar-cover"
version = "0.1.0"
name = { en = "CoverDemo" }
[languages]
supported = ["en"]
default = "en"
[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"
[engine]
package = "probe-core"
type = "probe_core::Engine"
[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"
[targets.macos]
platform = "macos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let body = |swift: &str, name: &str| {
        let marker = format!("/// Generated from the `{name}` component.");
        let rest = swift.split_once(&marker).unwrap().1;
        rest.split("/// Generated from")
            .next()
            .unwrap()
            .split("// MARK: - Windows")
            .next()
            .unwrap()
            .to_string()
    };

    for platform in [Platform::Macos, Platform::Ios] {
        let swift = Generator::new(&compiled.app, platform).generate(0);
        let windows = swift
            .split_once("// MARK: - Windows")
            .expect("Windows section missing")
            .1;
        assert!(
            windows.contains("if bernEngine.toolbarReady {")
                && windows.contains(".modifier(AppView_cover_toolbar())"),
            "conditional toolbar component inside Stack must attach modifier on {platform:?}:\n{windows}"
        );
        assert!(
            !windows.contains(
                "if bernEngine.toolbarReady {\n                        SwiftUI.EmptyView()"
            ),
            "pure-toolbar conditional must not emit dead EmptyView inside ZStack on {platform:?}:\n{windows}"
        );
        assert_eq!(
            windows.matches(".bernSidebarToggleHidden()").count(),
            1,
            "only the full-window cover Stack (not the SplitView wrapper Stack) must emit .bernSidebarToggleHidden() on {platform:?}:\n{windows}"
        );
        let inline_page = body(&swift, "inline_conditional_toolbar_page");
        assert!(
            inline_page.contains("if let label = bernEngine.altLabel {")
                && inline_page.contains("BernActiveToolbarGate {")
                && inline_page.contains(".toolbar {"),
            "inline conditional Toolbar inside if-let must mount via BernActiveToolbarGate on {platform:?}:\n{inline_page}"
        );
    }

    let style = include_str!("../templates/BernStyle.swift");
    assert!(
        style.contains("struct BernActiveToolbarGate<Content: View>: View"),
        "BernStyle.swift must define BernActiveToolbarGate"
    );
    assert!(
        style.contains(".environment(\\.bernInert, covered)"),
        "BernSplitView must propagate covered state into bernInert for its columns"
    );

    #[cfg(target_os = "macos")]
    {
        let out_dir = dir.join("out-macos");
        let target = config.targets.first().unwrap().clone();
        let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let context = bern_target_api::BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: workspace.clone(),
            output_dir: out_dir.clone(),
            target,
            protocol_package: config.protocol_package.name.clone(),
            protocol_path: config.protocol_package.dir.clone(),
            protocol_module: compiled.protocol_module.clone(),
            engine_package: config.engine_package.name.clone(),
            engine_path: config.engine_package.dir.clone(),
            engine_type: config.engine_type.clone(),
            modules: Vec::new(),
            framework: bern_target_api::Framework::Path(workspace.join("crates")),
            release: false,
        };
        let files = bern_target_api::Target::generate(
            &bern_backend_swiftui::SwiftUiMacos,
            &compiled.app,
            &context,
        )
        .unwrap();
        for file in &files {
            let path = out_dir.join(&file.path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &file.contents).unwrap();
        }
        let sources = out_dir.join("Sources");
        let result = std::process::Command::new("xcrun")
            .args([
                "swiftc",
                "-typecheck",
                "-swift-version",
                "6",
                "-parse-as-library",
                "-target",
                &format!("arm64-apple-macos{}", bern_backend_swiftui::MINIMUM_MACOS),
            ])
            .arg("-import-objc-header")
            .arg(sources.join("bern.h"))
            .arg(sources.join("BernRuntime.swift"))
            .arg(sources.join("BernMedia.swift"))
            .arg(sources.join("BernStyle.swift"))
            .arg(sources.join("BernAppKit.swift"))
            .args(support::generated_swift_files(&sources))
            .output()
            .expect("swiftc typecheck");
        assert!(
            result.status.success(),
            "swiftc -typecheck failed:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }

    let _ = fs::remove_dir_all(&dir);
}
