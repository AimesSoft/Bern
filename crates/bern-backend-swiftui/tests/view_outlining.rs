//! Automatic SwiftUI sub-view outlining keeps generic `View` value-type sizes
//! bounded below the 1 MB iOS/iPadOS main-thread stack limit without introducing
//! `AnyView` type erasure or altering native container hierarchy.

use bern_backend_swiftui::SwiftUiIos;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicUsize = AtomicUsize::new(0);
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "bern-view-outlining-{tag}-{}-{id}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn compile_and_generate(tag: &str, protocol: &str, ui: &str) -> (String, Vec<(String, String)>) {
    let dir = temp_dir(tag);
    std::fs::create_dir_all(dir.join("app-protocol/src")).unwrap();
    std::fs::create_dir_all(dir.join("app-ui/src")).unwrap();
    std::fs::create_dir_all(dir.join("app-core/src")).unwrap();
    for pkg in ["app-protocol", "app-ui", "app-core"] {
        std::fs::write(
            dir.join(format!("{pkg}/Cargo.toml")),
            format!("[package]\nname = \"{pkg}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .unwrap();
    }
    std::fs::write(dir.join("app-protocol/src/lib.rs"), protocol).unwrap();
    std::fs::write(dir.join("app-ui/src/lib.rs"), ui).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"[app]
id = "outlining"
bundle_id = "com.example.outlining"
version = "0.1.0"
name = { "en" = "Outlining" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "app-protocol"
source = "app-protocol/src/lib.rs"

[engine]
package = "app-core"
type = "app_core::Engine"

[ui]
package = "app-ui"
sources = ["app-ui/src/lib.rs"]
root = "app"

[targets.ios]
platform = "ios"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let root = workspace();
    let output = dir.join("out");
    let target = config.targets[0].clone();
    let ctx = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let generated = SwiftUiIos.generate(&compiled.app, &ctx).expect("generate");
    let main_swift = generated
        .iter()
        .find(|f| f.path == Path::new("Sources/BernGenerated.swift"))
        .map(|f| String::from_utf8(f.contents.clone()).expect("utf8"))
        .expect("BernGenerated.swift");
    let eject_options = bern_target_api::EjectOptions {
        engine: bern_target_api::EjectEngine::Source,
        with_cli: false,
        release: false,
        staging_dir: dir.join("staging"),
    };
    let ejected = SwiftUiIos
        .eject(&compiled.app, &ctx, &eject_options)
        .expect("eject")
        .files
        .into_iter()
        .map(|f| {
            (
                f.path.to_string_lossy().into_owned(),
                String::from_utf8_lossy(&f.contents).into_owned(),
            )
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    (main_swift, ejected)
}

#[test]
fn small_component_is_not_outlined() {
    let protocol = r#"
#[bern::protocol(namespace = "small", version = 1)]
pub mod small {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: small::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Small" }, initial: open) {
                small_bar(app: app)
            }
        }
    }
}

#[component]
pub fn small_bar(app: small::Client) -> impl View {
    ui! {
        Row(gap: 4) {
            Button(id: b1, label: tr! { "en" => "One" }) => app.ping()
            Button(id: b2, label: tr! { "en" => "Two" }) => app.ping()
        }
    }
}
"#;
    let (swift, _) = compile_and_generate("small", protocol, ui);
    assert!(
        !swift.contains("AppView_small_bar__Sub"),
        "small components should stay inline without helper structs"
    );
}

#[test]
fn heavy_scroll_menu_bar_outlines_into_concrete_subviews_without_anyview() {
    let protocol = r#"
#[bern::protocol(namespace = "heavy", version = 1)]
pub mod heavy {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub ready: bool,
    }

    #[commands]
    pub trait Commands {
        fn run(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let mut menus = String::new();
    for m in 0..5 {
        menus.push_str(&format!(
            "Menu(id: m_{m}, label: tr! {{ \"en\" => \"Menu {m}\" }}) {{\n"
        ));
        for i in 0..10 {
            let idx = m * 10 + i;
            menus.push_str(&format!(
                "    MenuItem(id: item_{idx}, label: tr! {{ \"en\" => \"Item {idx}\" }}) => app.run({idx})\n"
            ));
        }
        menus.push_str("}\n");
    }
    let ui = format!(
        r#"
use bern::prelude::*;

#[component]
pub fn app(app: heavy::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Heavy" }}, initial: open) {{
                heavy_menu_bar(app: app, compact: true)
            }}
        }}
    }}
}}

#[component]
pub fn heavy_menu_bar(app: heavy::Client, compact: bool) -> impl View {{
    ui! {{
        Stack {{
            ScrollView(axis: horizontal) {{
                Row(gap: 4) {{
                    {menus}
                }}
            }}
        }}
    }}
}}
"#
    );
    let (swift, ejected) = compile_and_generate("heavy_menu", protocol, &ui);
    assert!(
        swift.contains("private struct AppView_heavy_menu_bar__Sub1: View"),
        "heavy ScrollView/Menu bar should be outlined into concrete sub-views:\n{swift}"
    );
    assert!(
        swift.contains("let compact: Bool"),
        "outlined sub-views must forward component value parameters"
    );
    assert!(
        swift.contains("compact: compact"),
        "call sites must forward value parameters to outlined sub-views"
    );
    assert!(
        !swift.contains("AnyView("),
        "outlining must use concrete View structs, never AnyView"
    );
    assert!(
        swift.contains("\"heavy_menu_bar.m_0\""),
        "control target ids must keep the owning component prefix"
    );

    let bar_file = ejected
        .iter()
        .find(|(path, _)| path.ends_with("Views/HeavyMenuBar.swift"))
        .map(|(_, content)| content.as_str())
        .expect("HeavyMenuBar.swift in ejected output");
    assert!(
        bar_file.contains("struct AppView_heavy_menu_bar: View")
            && bar_file.contains("private struct AppView_heavy_menu_bar__Sub1: View"),
        "ejected component file must contain both the owner view and its private sub-views"
    );
}

#[test]
fn heavy_flat_sibling_list_chunks_into_subviews() {
    let protocol = r#"
#[bern::protocol(namespace = "flat", version = 1)]
pub mod flat {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub ready: bool,
    }

    #[commands]
    pub trait Commands {
        fn run(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let mut buttons = String::new();
    for i in 0..36 {
        buttons.push_str(&format!(
            "Button(id: b_{i}, label: tr! {{ \"en\" => \"Action {i}\" }}) => app.run({i})\n"
        ));
    }
    let ui = format!(
        r#"
use bern::prelude::*;

#[component]
pub fn app(app: flat::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Flat" }}, initial: open) {{
                heavy_flat_list(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn heavy_flat_list(app: flat::Client) -> impl View {{
    ui! {{
        Column(gap: 4) {{
            {buttons}
        }}
    }}
}}
"#
    );
    let (swift, _) = compile_and_generate("flat", protocol, &ui);
    assert!(
        swift.contains("private struct AppView_heavy_flat_list__Sub1: View")
            && swift.contains("private struct AppView_heavy_flat_list__Sub2: View"),
        "flat heavy sibling lists should chunk into multiple sub-views"
    );
}

#[test]
fn foreach_local_scope_does_not_outline_item_variable_out_of_scope() {
    let protocol = r#"
#[bern::protocol(namespace = "looped", version = 1)]
pub mod looped {
    use bern::prelude::*;

    #[value]
    pub struct RowItem {
        pub id: i64,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub rows: Vec<RowItem>,
    }

    #[commands]
    pub trait Commands {
        fn pick(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let mut body = String::new();
    for i in 0..16 {
        body.push_str(&format!(
            "Button(id: item_btn_{i}, label: item.title) => app.pick(item.id)\n"
        ));
    }
    let ui = format!(
        r#"
use bern::prelude::*;

#[component]
pub fn app(app: looped::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Loop" }}, initial: open) {{
                heavy_loop(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn heavy_loop(app: looped::Client) -> impl View {{
    ui! {{
        Column(gap: 4) {{
            ForEach(items: app.rows, key: id) |item| {{
                Column(gap: 2) {{
                    {body}
                }}
            }}
        }}
    }}
}}
"#
    );
    let (swift, _) = compile_and_generate("looped", protocol, &ui);
    assert!(
        !swift.contains("AppView_heavy_loop__Sub"),
        "subtrees inside ForEach local scope must not be outlined out of loop variable scope:\n{swift}"
    );
}

#[test]
fn reorderable_and_tree_view_local_scopes_do_not_outline_item_var() {
    let protocol = r#"
#[bern::protocol(namespace = "items", version = 1)]
pub mod items {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        pub parent: Option<i64>,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub entries: Vec<Entry>,
    }

    #[commands]
    pub trait Commands {
        fn pick(&mut self, id: i64) -> Result<(), CommandError>;
        fn reorder(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let mut body = String::new();
    for i in 0..16 {
        body.push_str(&format!(
            "Button(id: row_btn_{i}, label: entry.title) => app.pick(entry.id)\n"
        ));
    }
    let mut tree_body = String::new();
    for i in 0..16 {
        tree_body.push_str(&format!(
            "Button(id: tree_btn_{i}, label: node.title) => app.pick(node.id)\n"
        ));
    }
    let ui = format!(
        r#"
use bern::prelude::*;

#[session]
pub struct ListDraft {{
    pub selected: i64,
    pub expanded: Vec<i64>,
    pub move_from: i64,
    pub move_to: i64,
}}

#[component]
pub fn app(app: items::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Items" }}, initial: open) {{
                heavy_lists(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn heavy_lists(app: items::Client, #[session] draft: ListDraft) -> impl View {{
    ui! {{
        Column(gap: 4) {{
            Reorderable(
                id: list,
                label: tr! {{ "en" => "List" }},
                items: app.entries,
                key: id,
                move_from: draft.move_from,
                move_to: draft.move_to,
            ) |entry| {{
                Column(gap: 2) {{
                    {body}
                }}
            }} => app.reorder()
            TreeView(
                id: tree,
                label: tr! {{ "en" => "Tree" }},
                items: app.entries,
                key: id,
                parent: parent,
                selection: draft.selected,
                expanded: draft.expanded,
            ) |node| {{
                Column(gap: 2) {{
                    {tree_body}
                }}
            }}
        }}
    }}
}}
"#
    );
    let (swift, _) = compile_and_generate("reorder_tree", protocol, &ui);
    assert!(
        !swift.contains("AppView_heavy_lists__Sub"),
        "subtrees inside Reorderable/TreeView local scopes must not outline template variables:\n{swift}"
    );
}

#[test]
fn fixed_ratio_grid_does_not_chunk_direct_cells_into_one_subview() {
    let protocol = r#"
#[bern::protocol(namespace = "gridapp", version = 1)]
pub mod gridapp {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub active: i64,
    }

    #[commands]
    pub trait Commands {
        fn pick(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let mut cells = String::new();
    for i in 0..12 {
        cells.push_str(&format!(
            "Column(gap: 2) {{ Button(id: c_{i}_a, label: tr! {{ \"en\" => \"A {i}\" }}) => app.pick({i})\n Button(id: c_{i}_b, label: tr! {{ \"en\" => \"B {i}\" }}) => app.pick({i})\n Button(id: c_{i}_c, label: tr! {{ \"en\" => \"C {i}\" }}) => app.pick({i}) }}\n"
        ));
    }
    let ui = format!(
        r#"
use bern::prelude::*;

#[component]
pub fn app(app: gridapp::Client, windows: AppWindows) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Grid" }}, initial: open) {{
                heavy_grid(app: app)
            }}
        }}
    }}
}}

#[component]
pub fn heavy_grid(app: gridapp::Client) -> impl View {{
    ui! {{
        Grid(min_width: 120, gap: 8, cell_ratio: 1.0) {{
            {cells}
        }}
    }}
}}
"#
    );
    let (swift, _) = compile_and_generate("fixed_grid", protocol, &ui);
    // Each of the 12 cells must stay a separate direct child inside the
    // `SwiftUI.Group { ... }.bernGridCell()` wrapper (never chunked together).
    let group_start = swift
        .find("BernAdaptiveGrid(")
        .expect("BernAdaptiveGrid emitted");
    let cell_end = swift[group_start..]
        .find(".bernGridCell()")
        .expect(".bernGridCell() emitted");
    let group_slice = &swift[group_start..group_start + cell_end];
    assert_eq!(
        group_slice.matches("SwiftUI.VStack(").count(),
        12,
        "all 12 direct cells must remain individual direct children inside SwiftUI.Group before .bernGridCell():\n{group_slice}"
    );
}
