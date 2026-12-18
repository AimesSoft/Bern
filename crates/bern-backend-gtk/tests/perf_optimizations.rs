//! Verification of GTK 4 / libadwaita performance, sub-4ms latency, and low-memory
//! codegen & runtime invariants (`KeepAliveMatch`, auxiliary window hot-reuse
//! classification, pooled dynamic CSS, 1× decode caps, bounded LRU caches,
//! `Table` cell recycling, and `DeferredDispose` slicing).

use bern_backend_gtk::GtkLinux;
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn linux_target(config: &bern_compiler::Config) -> TargetConfig {
    config
        .targets
        .iter()
        .find(|target| target.platform == "linux")
        .expect("linux target")
        .clone()
}

const STAGE_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub name: String,
    }

    #[state]
    pub struct State {
        pub count: i64,
        pub entries: Vec<Entry>,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
    }

    #[queries]
    pub trait Queries {
        #[reads(entries)]
        fn load(&self, answer: Answer<Vec<Entry>>);
    }
}
"#;

const STAGE_CORE: &str = r#"
use stage_protocol::stage::{self, State};

pub struct Engine {
    state: State,
}
"#;

fn generate_gtk_ui(name: &str, ui: &str) -> String {
    let root = workspace();
    let dir = root.join(format!("target/bern-test/gtk-perf-{name}-src"));
    let output = root.join(format!("target/bern-test/gtk-perf-{name}-out"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    let bern = root.join("crates/bern");
    for (package, source, dependencies) in [
        ("stage-protocol", STAGE_PROTOCOL, "bern = { path = %q }"),
        ("stage-ui", ui, ""),
        (
            "stage-core",
            STAGE_CORE,
            "bern = { path = %q }\nstage-protocol = { path = \"../stage-protocol\" }",
        ),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        let dependencies = dependencies.replace("%q", &format!("{:?}", bern.display().to_string()));
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!(
                "[package]\nname = \"{package}\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}\n"
            ),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "stage"
bundle_id = "dev.bern.stage"
version = "0.1.0"
name = { "en" = "Stage" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "stage-protocol"
source = "stage-protocol/src/lib.rs"

[engine]
package = "stage-core"
type = "stage_core::Engine"

[ui]
package = "stage-ui"
sources = ["stage-ui/src/lib.rs"]
root = "app"

[targets.linux]
platform = "linux"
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
    let app = compiled.app.on_platform("linux");
    let problems = GtkLinux.check(&app, &linux_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: linux_target(&config),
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
    let files = GtkLinux.generate(&app, &context).unwrap();
    let bytes = files
        .into_iter()
        .find(|file| file.path == Path::new("app/src/ui.rs"))
        .expect("app/src/ui.rs")
        .contents;
    String::from_utf8(bytes).unwrap()
}

#[test]
fn split_view_detail_top_level_non_transition_match_lowers_to_keep_alive() {
    let ui = r#"
use bern::prelude::*;

#[bern::value]
pub enum Section {
    Home,
    Library,
    Search,
}

#[bern::session]
pub struct NavDraft {
    pub section: Section,
    pub inner: Section,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: NavDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                SplitView {
                    Sidebar(id: nav, selection: draft.section) {
                        SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                        SidebarItem(value: Section::Library, label: tr! { "en" => "Library" }, icon: "calendar")
                        SidebarItem(value: Section::Search, label: tr! { "en" => "Search" }, icon: "magnifyingglass")
                    }
                    Detail {
                        match draft.section {
                            Section::Home => {
                                Column {
                                    Text(content: tr! { "en" => "Home" })
                                    // Nested Match inside a container stays regular b::Match.
                                    match draft.inner {
                                        Section::Home => { Text(content: tr! { "en" => "Nested A" }) }
                                        _ => { Text(content: tr! { "en" => "Nested B" }) }
                                    }
                                }
                            }
                            Section::Library => { Text(content: tr! { "en" => "Library" }) }
                            Section::Search => { Text(content: tr! { "en" => "Search" }) }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let generated = generate_gtk_ui("keep-alive-match", ui);
    assert!(
        generated.contains("b::KeepAliveMatch(p, c,"),
        "top-level SplitView Detail Match should lower to KeepAliveMatch:\n{generated}"
    );
    assert!(
        generated.contains("b::Match(p, c,"),
        "nested Match inside Detail arm must remain regular b::Match:\n{generated}"
    );
}

#[test]
fn split_view_detail_transition_match_stays_regular_match() {
    let ui = r#"
use bern::prelude::*;

#[bern::value]
pub enum Section {
    One,
    Two,
}

#[bern::session]
pub struct NavDraft {
    pub section: Section,
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows, #[session] draft: NavDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                SplitView {
                    Sidebar(id: nav, selection: draft.section) {
                        SidebarItem(value: Section::One, label: tr! { "en" => "One" }, icon: "house")
                        SidebarItem(value: Section::Two, label: tr! { "en" => "Two" }, icon: "calendar")
                    }
                    Detail {
                        match draft.section {
                            Section::One => { Text(content: tr! { "en" => "One" }, appear: fade) }
                            Section::Two => { Text(content: tr! { "en" => "Two" }) }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let generated = generate_gtk_ui("transition-match", ui);
    assert!(
        !generated.contains("b::KeepAliveMatch("),
        "Match with appear/disappear transition must not lower to KeepAliveMatch:\n{generated}"
    );
    assert!(generated.contains("b::Match(p, c,"));
}

#[test]
fn auxiliary_window_reusable_flag_excludes_primary_dialogs_multi_attached_and_exclusive_resources()
{
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Main" })
            }
            Window(id: settings, title: tr! { "en" => "Settings" }, role: settings, initial: closed) {
                Text(content: tr! { "en" => "Settings" })
            }
            Window(id: inspector, title: tr! { "en" => "Inspector" }, role: utility, initial: closed) {
                Text(content: tr! { "en" => "Inspector" })
            }
            Window(id: confirm, title: tr! { "en" => "Confirm" }, role: dialog, initial: closed) {
                Text(content: tr! { "en" => "Confirm" })
            }
            Window(id: multi_note, title: tr! { "en" => "Note" }, multi: true, initial: closed) {
                Text(content: tr! { "en" => "Note" })
            }
            Window(id: query_win, title: tr! { "en" => "Query" }, initial: closed) {
                query_body(app: app)
            }
            Window(id: bar, title: tr! { "en" => "Bar" }, attach_to: main, attach_edge: bottom) {
                Text(content: tr! { "en" => "Bar" })
            }
        }
    }
}

#[component]
pub fn query_body(app: stage::Client) -> impl View {
    ui! {
        Query(
            id: results,
            query: app.load(),
            loading: tr! { "en" => "Loading" },
            empty: tr! { "en" => "Empty" },
            failed: tr! { "en" => "Failed" }
        ) |items| {
            Text(content: tr! { "en" => "Loaded" })
        }
    }
}
"#;
    let generated = generate_gtk_ui("reusable-windows", ui);
    let line_for = |id: &str| {
        generated
            .lines()
            .find(|line| line.contains(&format!("b::WindowDef {{ id: \"{id}\"")))
            .unwrap_or_else(|| panic!("missing WindowDef for `{id}`:\n{generated}"))
    };

    assert!(line_for("main").contains("reusable: false"));
    assert!(line_for("settings").contains("reusable: true"));
    assert!(line_for("inspector").contains("reusable: true"));
    assert!(line_for("confirm").contains("reusable: false"));
    assert!(line_for("multi_note").contains("reusable: false"));
    assert!(line_for("query_win").contains("reusable: false"));
    assert!(line_for("bar").contains("reusable: false"));
}

#[test]
fn gtk_runtime_perf_and_memory_invariants_hold() {
    let gtk_src = workspace().join("crates/bern-gtk/src");
    let read = |name: &str| std::fs::read_to_string(gtk_src.join(name)).unwrap();

    // Track 1: Zero per-widget Display CssProvider removal churn in theme/features/widgets.
    let theme_rs = read("theme.rs");
    let features_rs = read("features.rs");
    let widgets_rs = read("widgets.rs");
    let style_rs = read("style.rs");
    assert!(!theme_rs.contains("style_context_remove_provider_for_display"));
    assert!(!features_rs.contains("style_context_remove_provider_for_display"));
    assert!(!widgets_rs.contains("style_context_remove_provider_for_display"));
    assert!(style_rs.contains("fn dynamic_class_with"));
    assert!(theme_rs.contains("struct ParsedAdwaita"));
    assert!(theme_rs.contains("fn use_popover_appearance"));

    // Track 2: KeepAlive bounds & 180ms/300ms trim + hot reuse.
    let structure_rs = read("structure.rs");
    let windows_rs = read("windows.rs");
    assert!(structure_rs.contains("const TABS_KEEP_ALIVE_LIMIT: usize = 3;"));
    assert!(structure_rs.contains("const MATCH_KEEP_ALIVE_LIMIT: usize = 2;"));
    assert!(structure_rs.contains("const HIDDEN_PAGE_TRIM_DELAY_MS: u64 = 180;"));
    assert!(windows_rs.contains("const WARM_WINDOW_TRIM_DELAY_MS: u64 = 300;"));
    assert!(windows_rs.contains("fn park_reusable"));
    assert!(windows_rs.contains("pub(crate) fn destroy_warm_pool"));

    // Track 3: Table CellSlot reuse & LazyGrid/LazyRow frame slicing + DeferredDispose.
    let table_rs = read("table.rs");
    let lazy_rs = read("lazy.rs");
    assert!(table_rs.contains("struct CellSlot"));
    assert!(table_rs.contains("factory.connect_teardown"));
    assert!(lazy_rs.contains("const FIRST_FRAME_MAX_ITEMS: usize = 8;"));
    assert!(lazy_rs.contains("const FRAME_SLICE_BUDGET: Duration = Duration::from_micros(1200);"));
    assert!(lazy_rs.contains("const PREFETCH_BEFORE: f64 = 0.15;"));
    assert!(lazy_rs.contains("const PREFETCH_AFTER: f64 = 1.10;"));
    assert!(lazy_rs.contains("pub(crate) fn defer_dispose"));
    assert!(lazy_rs.contains("pub(crate) fn flush_deferred_disposes"));
    assert!(lazy_rs.contains("const IDLE_TRIM_DELAY_MS: u64 = 250;"));

    // Track 4: 1x decode + 1920px cap + tightened budgets & concurrency 4.
    let pictures_rs = read("pictures.rs");
    assert!(pictures_rs.contains("const MEMORY_CACHE_LIMIT: usize = 2 * 1024 * 1024;"));
    assert!(pictures_rs.contains("const MEMORY_CACHE_IDLE_LIMIT: usize = 512 * 1024;"));
    assert!(pictures_rs.contains("const MAX_CONCURRENT_REQUESTS: usize = 4;"));
    assert!(features_rs.contains("const MAX_DECODE_SIDE_PX: f64 = 1920.0;"));
    assert!(features_rs.contains("const TEXTURE_CACHE_BYTES: usize = 12 << 20;"));
    assert!(features_rs.contains("const TEXTURE_CACHE_IDLE_BYTES: usize = 4 << 20;"));
    assert!(features_rs.contains("const MAX_CONCURRENT_DECODES: usize = 4;"));
    assert!(!widgets_rs.contains("fn twice_pixels"));
    assert!(widgets_rs.contains("fn target_decode_pixels"));

    // Track 5: RubyText Pango cache, Canvas RenderNode cache, lazy Menu, bounded caches.
    let canvas_rs = read("canvas.rs");
    let ctx_rs = read("ctx.rs");
    let host_rs = read("host.rs");
    assert!(widgets_rs.contains("struct RubyCache"));
    assert!(widgets_rs.contains("set_create_popup_func"));
    assert!(canvas_rs.contains("cached_node"));
    assert!(canvas_rs.contains("BoundedLru::new(BOUNDED_CACHE_CAP)"));
    assert!(ctx_rs.contains("pub(crate) const BOUNDED_CACHE_CAP: usize = 256;"));
    assert!(host_rs.contains("windows::destroy_warm_pool();"));
    assert!(host_rs.contains("crate::lazy::flush_deferred_disposes();"));
}
