//! ScrollView `page`, `wheel: cross`, and `drag_scroll` code generation,
//! exact viewport-paging arithmetic, and cross-platform Swift 6 type checks.

use bern_backend_swiftui::{SwiftUiIos, SwiftUiMacos, SwiftUiTvos, SwiftUiWatchos};
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

mod support;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn target_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR") {
        return PathBuf::from(dir);
    }
    let root = workspace();
    let common = Command::new("git")
        .args(["rev-parse", "--git-common-dir"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(common.status.success());
    let common = root
        .join(String::from_utf8(common.stdout).unwrap().trim())
        .canonicalize()
        .unwrap();
    common.parent().unwrap().join("target")
}

fn project(dir: &Path, with_browsing: bool) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    let protocol = r#"
#[bern::protocol(namespace = "shelf", version = 1)]
pub mod shelf {
    use bern::prelude::*;
    #[value]
    pub struct Card {
        pub id: i64,
        #[content]
        pub title: String,
    }
    #[state]
    pub struct State {
        pub cards: Vec<Card>,
    }
    #[commands]
    pub trait Commands {
        fn open(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let browsing_prop = if with_browsing {
        "\n                        browsing: draft.browsing,"
    } else {
        ""
    };
    let ui = format!(
        r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {{
    pub page_only: i64,
    pub page_full: i64,
    pub selected: i64,
    pub browsing: bool,
    pub drag_enabled: bool,
}}

#[component]
pub fn app(app: shelf::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {{
    ui! {{
        WindowSet(handle: AppWindows, primary: main) {{
            Window(id: main, title: tr! {{ "en" => "Shelf" }}, initial: open) {{
                Column(gap: 12) {{
                    // 1. Paging without `position` still tracks items for paging.
                    ScrollView(axis: horizontal, page: draft.page_only, wheel: cross, drag_scroll: true) {{
                        Row(gap: 12) {{
                            ForEach(items: app.cards, key: id) |card| {{
                                Button(id: open_page_card, label: card.title) => app.open(card.id)
                            }}
                        }}
                    }}
                    // 2. Full combination: snap + position + browsing (when supported) + page + wheel + dynamic drag + open_at.
                    ScrollView(
                        axis: horizontal,
                        snap: start,
                        position: draft.selected,{browsing_prop}
                        page: draft.page_full,
                        wheel: cross,
                        drag_scroll: draft.drag_enabled,
                        open_at: 0.0
                    ) {{
                        Row(gap: 12) {{
                            ForEach(items: app.cards, key: id) |card| {{
                                Button(id: open_full_card, label: card.title) => app.open(card.id)
                            }}
                        }}
                    }}
                    // 3. Vertical scroll with `wheel: cross` does not emit horizontal wheel mapping,
                    //    and literal `drag_scroll: false` emits no drag modifier.
                    ScrollView(wheel: cross, drag_scroll: false) {{
                        Column(gap: 8) {{
                            Text(content: tr! {{ "en" => "Vertical" }})
                        }}
                    }}
                    // 4. Vertical drag scroll only.
                    ScrollView(drag_scroll: true) {{
                        Column(gap: 8) {{
                            Text(content: tr! {{ "en" => "Draggable vertical" }})
                        }}
                    }}
                }}
            }}
        }}
    }}
}}
"#
    );
    for (package, source) in [
        ("shelf-protocol", protocol),
        ("shelf-ui", ui.as_str()),
        ("shelf-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "shelf"
bundle_id = "dev.bern.shelf"
version = "0.1.0"
name = { "en" = "Shelf" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "shelf-protocol"
source = "shelf-protocol/src/lib.rs"

[engine]
package = "shelf-core"
type = "shelf_core::Engine"

[ui]
package = "shelf-ui"
sources = ["shelf-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
frontends = ["swiftui", "swiftui-16"]

[targets.tvos]
platform = "tvos"

[targets.watchos]
platform = "watchos"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    (config, compiled)
}

#[test]
fn scroll_page_wheel_and_drag_generate_and_typecheck_across_apple_targets() {
    let root = workspace();
    let output = target_dir().join("bern-test/scroll-paging-wheel-drag");
    let _ = std::fs::remove_dir_all(&output);
    let (config, compiled) = project(&output.join("project"), true);
    let (tv_config, tv_compiled) = project(&output.join("project-tv"), false);

    for (platform, backend) in [
        ("macos", &SwiftUiMacos as &dyn Target),
        ("ios", &SwiftUiIos as &dyn Target),
        ("tvos", &SwiftUiTvos as &dyn Target),
        ("watchos", &SwiftUiWatchos as &dyn Target),
    ] {
        let (config, compiled) = if platform == "tvos" {
            (&tv_config, &tv_compiled)
        } else {
            (&config, &compiled)
        };
        let target = config.targets.iter().find(|t| t.name == platform).unwrap();
        let platform_out = output.join(platform);
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: platform_out.clone(),
            target: target.clone(),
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
        let app = match platform {
            "tvos" => compiled.app.on_television(),
            "watchos" => compiled.app.on_watch(),
            _ => compiled.app.on_platform(platform),
        };
        let problems = backend.check(&app, target);
        assert!(
            problems.iter().all(|p| !p.is_error()),
            "{platform}: {problems:?}"
        );
        let files = backend.generate(&app, &context).unwrap();
        for file in &files {
            let path = platform_out.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let source_dirs: &[&str] = if platform == "ios" {
            &["Sources", "Sources17"]
        } else {
            &["Sources"]
        };

        for sources_dir in source_dirs {
            let swift = support::collect_generated_swift(&files, sources_dir);
            // Paging without position and paging with position.
            assert!(
                swift.contains(
                    ".bernScrollPage(session_Draft.pageOnly, axis: .horizontal, hasPosition: false)"
                ),
                "{platform}:\n{swift}"
            );
            assert!(
                swift.contains(
                    ".bernScrollPage(session_Draft.pageFull, axis: .horizontal, hasPosition: true)"
                ),
                "{platform}:\n{swift}"
            );
            // Both paged scroll views emit `.bernScrollItem(...)` for ForEach items.
            assert_eq!(
                swift.matches(".bernScrollItem(").count(),
                2,
                "{platform}:\n{swift}"
            );
            // Cross-axis wheel only emitted for the two horizontal scroll views, never the vertical one.
            assert_eq!(
                swift.matches(".bernScrollWheelCross()").count(),
                2,
                "{platform}:\n{swift}"
            );
            // Drag scroll emitted for literal true, dynamic bool, and vertical true (not literal false).
            assert!(
                swift.contains(".bernScrollDrag(true, axis: .horizontal)"),
                "{platform}:\n{swift}"
            );
            assert!(
                swift.contains(".bernScrollDrag(session_Draft.dragEnabled, axis: .horizontal)"),
                "{platform}:\n{swift}"
            );
            assert!(
                swift.contains(".bernScrollDrag(true, axis: .vertical)"),
                "{platform}:\n{swift}"
            );
            assert!(
                !swift.contains(".bernScrollDrag(false"),
                "{platform}:\n{swift}"
            );
            // Interaction probe content sits inside the 3 active scroll views.
            assert_eq!(
                swift.matches(".bernScrollInteractionContent()").count(),
                3,
                "{platform}:\n{swift}"
            );
            assert_eq!(
                swift.matches(".bernScrollInteraction(").count(),
                3,
                "{platform}:\n{swift}"
            );
            // Verify `.bernScrollInteractionContent()` is always nested inside a ScrollView.
            let mut open_scrolls = Vec::new();
            let mut depth = 0;
            for line in swift.lines() {
                if line.trim_start().starts_with("SwiftUI.ScrollView(") {
                    open_scrolls.push(depth);
                }
                if line.contains(".bernScrollInteractionContent()") {
                    assert!(
                        open_scrolls.last().is_some_and(|outer| depth > *outer),
                        "{platform}: probe outside ScrollView:\n{line}"
                    );
                }
                depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
                while open_scrolls.last().is_some_and(|outer| depth <= *outer) {
                    open_scrolls.pop();
                }
            }
        }
    }

    // Type-check iOS 16 and iOS 17+ front ends via simulator SDK when installed.
    support::check_ios(&root, &output.join("ios"));

    // Type-check macOS generated Swift with Swift 6 strict concurrency.
    #[cfg(target_os = "macos")]
    {
        let mac_sources = output.join("macos/Sources");
        let mut swift_files: Vec<PathBuf> = std::fs::read_dir(&mac_sources)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "swift"))
            .collect();
        swift_files.extend(support::generated_swift_files(&mac_sources));
        let header = mac_sources.join("bern.h");
        let cache = target_dir().join("bern-swift-module-cache");
        std::fs::create_dir_all(&cache).unwrap();
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-swift-version",
                "6",
                "-parse-as-library",
                "-wmo",
                "-emit-sil",
                "-o",
                "/dev/null",
                "-import-objc-header",
            ])
            .arg(&header)
            .arg("-module-cache-path")
            .arg(&cache)
            .args(&swift_files)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "macOS Swift 6 check failed:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

#[test]
#[cfg(target_os = "macos")]
fn scroll_paging_algorithm_matches_exact_viewport_item_boundaries() {
    let style = include_str!("../templates/BernStyle.swift");
    let start = style.find("struct BernScrollPageItem {").unwrap();
    let end = start
        + style[start..]
            .find("\n/// Shared per-scroll-view interaction coordinator")
            .unwrap();
    let paging_code = &style[start..end];

    let output = target_dir().join("bern-test/scroll-paging-math");
    let cache = target_dir().join("bern-swift-module-cache");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::create_dir_all(&cache).unwrap();

    let source = format!(
        "import SwiftUI\n{paging_code}\n{}",
        r#"
@main struct ScrollPagingMathTest {
    static func main() {
        // 10 items: leading padding 24, width 200, gap 16 -> start_i = 24 + 216*i, end_i = 224 + 216*i
        // Viewport W = 900, trailing padding 24 -> contentWidth = 2168 + 24 = 2192, maxOffset = 1292
        let items: [BernScrollPageItem] = (0..<10).map { i in
            let s = CGFloat(24 + 216 * i)
            return BernScrollPageItem(key: AnyHashable(Int64(i)), start: s, end: s + 200)
        }
        let W: CGFloat = 900
        let maxOffset: CGFloat = 1292

        // Page 1 -> Page 2: item 4 is first with r_i > 902 (start = 888, end = 1088)
        let r1 = BernScrollPaging.target(
            items: items, originOffset: 0, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: 1
        )!
        precondition(r1.moved && abs(r1.offset - 888) < 0.01 && r1.key == AnyHashable(Int64(4)))

        // Page 2 -> Page 3 (clamped to maxOffset = 1292)
        let r2 = BernScrollPaging.target(
            items: items, originOffset: r1.offset, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: 1
        )!
        precondition(r2.moved && abs(r2.offset - maxOffset) < 0.01 && r2.key == AnyHashable(Int64(8)))

        // At end -> stays at end without moving
        let rEnd = BernScrollPaging.target(
            items: items, originOffset: maxOffset, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: 1
        )!
        precondition(!rEnd.moved && abs(rEnd.offset - maxOffset) < 0.01)

        // Prev from end (1292): cur = 6 (l_6 = 1320 - 1292 = 28 >= -2), anchorRight = 5 (end = 1304)
        // Earliest k with 1304 - start[k] <= 902 is k = 2 (start = 456, 1304 - 456 = 848 <= 902)
        let b1 = BernScrollPaging.target(
            items: items, originOffset: maxOffset, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: -1
        )!
        precondition(b1.moved && abs(b1.offset - 456) < 0.01 && b1.key == AnyHashable(Int64(2)))

        // Prev from 456: cur = 2, anchorRight = 1 (end = 440); k = 0 satisfies 440 - 0 <= 902 -> offset = 0 (preserves leading padding)
        let b2 = BernScrollPaging.target(
            items: items, originOffset: b1.offset, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: -1
        )!
        precondition(b2.moved && abs(b2.offset - 0) < 0.01 && b2.key == AnyHashable(Int64(0)))

        // Prev from 0: stays at 0
        let bStart = BernScrollPaging.target(
            items: items, originOffset: 0, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: -1
        )!
        precondition(!bStart.moved && abs(bStart.offset - 0) < 0.01)

        // Prev when snapped flush to item 0 (origin = 24, cur == 0 && origin > eps) -> returns to 0
        let bFlush = BernScrollPaging.target(
            items: items, originOffset: 24, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: -1
        )!
        precondition(bFlush.moved && abs(bFlush.offset - 0) < 0.01 && bFlush.key == AnyHashable(Int64(0)))

        // Rapid double-click accumulation: delta = +2 from 0 jumps directly to 1292
        let dblFwd = BernScrollPaging.target(
            items: items, originOffset: 0, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: 2
        )!
        precondition(dblFwd.moved && abs(dblFwd.offset - maxOffset) < 0.01 && dblFwd.key == AnyHashable(Int64(8)))

        // Rapid double-click backward: delta = -2 from 1292 jumps directly to 0
        let dblBack = BernScrollPaging.target(
            items: items, originOffset: maxOffset, viewportLength: W,
            minOffset: 0, maxOffset: maxOffset, delta: -2
        )!
        precondition(dblBack.moved && abs(dblBack.offset - 0) < 0.01 && dblBack.key == AnyHashable(Int64(0)))

        // Oversized single items (item width 400 > viewport 300): never stalls
        let wide: [BernScrollPageItem] = (0..<3).map { i in
            let s = CGFloat(416 * i)
            return BernScrollPageItem(key: AnyHashable(Int64(i)), start: s, end: s + 400)
        }
        let w1 = BernScrollPaging.target(
            items: wide, originOffset: 0, viewportLength: 300,
            minOffset: 0, maxOffset: 932, delta: 1
        )!
        precondition(w1.moved && abs(w1.offset - 416) < 0.01 && w1.key == AnyHashable(Int64(1)))

        let w2 = BernScrollPaging.target(
            items: wide, originOffset: 832, viewportLength: 300,
            minOffset: 0, maxOffset: 932, delta: -1
        )!
        precondition(w2.moved && abs(w2.offset - 416) < 0.01 && w2.key == AnyHashable(Int64(1)))
    }
}
"#
    );

    let file = output.join("main.swift");
    let executable = output.join("scroll-paging-math");
    std::fs::write(&file, source).unwrap();
    let compile = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "6",
            "-parse-as-library",
            "-module-cache-path",
        ])
        .arg(&cache)
        .arg(&file)
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compile.status.success(),
        "{}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&executable).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}

#[test]
fn scroll_view_clip_generation_and_ios16_compat() {
    let root = workspace();
    let dir = target_dir().join("bern-test/swiftui-scroll-clip");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "strip", version = 1)]
pub mod strip {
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

#[bern::session]
pub struct ClipDraft {
    pub clipped: bool,
}

#[component]
pub fn app(app: strip::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Strip" }, initial: open) {
                Column(gap: 12) {
                    // 1. Default horizontal: keeps `.scrollClipDisabled()` and no `.clipped()`.
                    ScrollView(axis: horizontal) {
                        Row(gap: 8) { Text(content: tr! { "en" => "DefaultHorizontal" }) }
                    }
                    // 2. Explicit `clip: true` horizontal: omits `.scrollClipDisabled()` and emits `.clipped()`.
                    ScrollView(axis: horizontal, clip: true) {
                        Row(gap: 8) { Text(content: tr! { "en" => "ClippedHorizontal" }) }
                    }
                    // 3. Explicit `clip: false` horizontal: emits `.scrollClipDisabled()`.
                    ScrollView(axis: horizontal, clip: false) {
                        Row(gap: 8) { Text(content: tr! { "en" => "UnclippedHorizontal" }) }
                    }
                    // 4. Dynamic `clip` horizontal: emits `.bernScrollClip(...)`.
                    ScrollView(axis: horizontal, clip: draft.clipped) {
                        Row(gap: 8) { Text(content: tr! { "en" => "DynamicHorizontal" }) }
                    }
                    // 5. Explicit `clip: true` vertical: emits `.clipped()`.
                    ScrollView(clip: true) {
                        Column(gap: 8) { Text(content: tr! { "en" => "ClippedVertical" }) }
                    }
                    // 6. Explicit `clip: false` vertical: emits `.scrollClipDisabled()`.
                    ScrollView(clip: false) {
                        Column(gap: 8) { Text(content: tr! { "en" => "UnclippedVertical" }) }
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("strip-protocol", protocol),
        ("strip-ui", ui),
        ("strip-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "strip"
bundle_id = "dev.bern.strip"
version = "0.1.0"
name = { "en" = "Strip" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "strip-protocol"
source = "strip-protocol/src/lib.rs"

[engine]
package = "strip-core"
type = "strip_core::Engine"

[ui]
package = "strip-ui"
sources = ["strip-ui/src/lib.rs"]
root = "app"

[targets.macos]
platform = "macos"

[targets.ios]
platform = "ios"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let output = target_dir().join("bern-test/swiftui-scroll-clip-out");
    let _ = std::fs::remove_dir_all(&output);

    for (platform, backend) in [
        ("macos", &SwiftUiMacos as &dyn Target),
        ("ios", &SwiftUiIos as &dyn Target),
    ] {
        let app = compiled.app.on_platform(platform);
        let target = config
            .targets
            .iter()
            .find(|t| t.platform == platform)
            .unwrap()
            .clone();
        let problems = backend.check(&app, &target);
        assert!(problems.is_empty(), "{platform}: {problems:?}");
        let platform_out = output.join(platform);
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: platform_out.clone(),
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
        let files = backend.generate(&app, &context).unwrap();
        for file in &files {
            let path = platform_out.join(&file.path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, &file.contents).unwrap();
        }
        let source_dirs: &[&str] = if platform == "ios" {
            &["Sources", "Sources17"]
        } else {
            &["Sources"]
        };
        for sources_dir in source_dirs {
            let swift = support::collect_generated_swift(&files, sources_dir);
            let is_ios16 = platform == "ios" && *sources_dir == "Sources";
            // ClippedHorizontal & ClippedVertical emit `.clipped()` and never `.scrollClipDisabled()`.
            assert_eq!(
                swift.matches(".clipped()").count(),
                2,
                "{platform}:\n{swift}"
            );
            assert!(
                swift.contains(".bernScrollClip(session_ClipDraft.clipped)"),
                "{platform}:\n{swift}"
            );
            if is_ios16 {
                // iOS 16 rewrite strips bare `.scrollClipDisabled()`.
                assert!(
                    !swift.contains(".scrollClipDisabled()"),
                    "iOS 16 must strip bare .scrollClipDisabled():\n{swift}"
                );
            } else {
                // DefaultHorizontal, UnclippedHorizontal, UnclippedVertical -> 3 calls.
                assert_eq!(
                    swift.matches(".scrollClipDisabled()").count(),
                    3,
                    "{platform}:\n{swift}"
                );
            }
        }
    }

    // Type-check iOS 16 and iOS 17+ front ends via simulator SDK when installed.
    support::check_ios(&root, &output.join("ios"));

    // Type-check macOS generated Swift with Swift 6 strict concurrency.
    #[cfg(target_os = "macos")]
    {
        let mac_sources = output.join("macos/Sources");
        let mut swift_files: Vec<PathBuf> = std::fs::read_dir(&mac_sources)
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|ext| ext == "swift"))
            .collect();
        swift_files.extend(support::generated_swift_files(&mac_sources));
        let header = mac_sources.join("bern.h");
        let cache = target_dir().join("bern-swift-module-cache");
        std::fs::create_dir_all(&cache).unwrap();
        let result = Command::new("xcrun")
            .args([
                "swiftc",
                "-swift-version",
                "6",
                "-parse-as-library",
                "-wmo",
                "-emit-sil",
                "-o",
                "/dev/null",
                "-import-objc-header",
            ])
            .arg(&header)
            .arg("-module-cache-path")
            .arg(&cache)
            .args(&swift_files)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "macOS Swift 6 check failed:\n{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
