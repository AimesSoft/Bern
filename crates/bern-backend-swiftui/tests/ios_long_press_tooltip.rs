//! Native iOS/iPadOS long-press tooltip support across iOS 16 and iOS 17+ front ends.

use bern_backend_swiftui::SwiftUiIos;
use bern_target_api::{BuildContext, Framework, Target};
use std::path::{Path, PathBuf};

mod support;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

const PROTOCOL: &str = r#"
#[bern::protocol(namespace = "tips", version = 1)]
pub mod tips {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub active: bool,
    }

    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: tips::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tooltips" }, initial: open) {
                Column(gap: 12) {
                    Tooltip(
                        content: tr! { "en" => "Toggle Inspector" },
                        keys: "cmd+i",
                        placement: above,
                        detail: tr! { "en" => "Shows or hides the side inspector panel." },
                    ) {
                        IconButton(
                            id: inspector,
                            icon: "sidebar.right",
                            label: tr! { "en" => "Inspector" },
                        ) => app.toggle()
                    }
                    Tooltip(
                        content: tr! { "en" => "Refresh View" },
                        placement: below,
                    ) {
                        Button(id: refresh, label: tr! { "en" => "Refresh" }) {
                            ContextMenu {
                                MenuItem(id: ctx_toggle, label: tr! { "en" => "Toggle" }) => app.toggle()
                            }
                        } => app.toggle()
                    }
                    IconButton(
                        id: search,
                        icon: "magnifyingglass",
                        label: tr! { "en" => "Search" },
                    ) => app.toggle()
                    Switch(
                        id: snap,
                        label: tr! { "en" => "Snap" },
                        style: button,
                        checked: app.active,
                    ) => app.toggle()
                }
            }
        }
    }
}
"#;

fn project(dir: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("tips-protocol", PROTOCOL),
        ("tips-ui", UI),
        ("tips-core", ""),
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
id = "tips"
bundle_id = "dev.bern.tips"
version = "0.1.0"
name = { "en" = "Tooltips" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "tips-protocol"
source = "tips-protocol/src/lib.rs"

[engine]
package = "tips-core"
type = "tips_core::Engine"

[ui]
package = "tips-ui"
sources = ["tips-ui/src/lib.rs"]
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
    (config, compiled)
}

#[test]
fn ios_long_press_tooltips_compile_for_both_ios_frontends() {
    let root = workspace();
    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let (config, compiled) = project(&build_root.join("bern-test/ios-tooltip-project"));
    let target = config
        .targets
        .iter()
        .find(|target| target.name == "ios")
        .unwrap()
        .clone();
    assert_eq!(target.frontends, ["swiftui", "swiftui-16"]);
    let app = compiled.app.on_platform(&target.platform);
    let output = build_root.join("bern-test/ios-tooltip");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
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
    let problems = SwiftUiIos.check(&app, &context.target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    for file in SwiftUiIos.generate(&app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let read = |path: &str| std::fs::read_to_string(output.join(path)).unwrap();

    for sources in ["Sources", "Sources17"] {
        let generated = support::read_generated_swift(&output.join(sources));
        assert_eq!(
            generated.matches(".bernTooltip(").count(),
            2,
            "expected two explicit .bernTooltip wrappers:\n{generated}"
        );
        assert_eq!(
            generated.matches(".bernDefaultTooltip(").count(),
            3,
            "expected IconButton and button-style Switch controls to emit .bernDefaultTooltip:\n{generated}"
        );
        assert!(generated.contains("keys: \"cmd+i\""), "{generated}");
        assert!(generated.contains("placement: \"above\""), "{generated}");
        assert!(generated.contains("placement: \"below\""), "{generated}");
        assert_eq!(
            generated.matches(".bernIOSContextMenuRegion()").count(),
            1,
            "expected ContextMenu element to register an iOS context-menu region:\n{generated}"
        );
    }

    for path in ["Sources/BernStyle.swift", "Sources17/BernStyle.swift"] {
        let style = read(path);
        for expected in [
            "func bernHideActiveIOSTooltip()",
            "private struct BernIOSTooltipAnchorView: UIViewRepresentable",
            "private final class BernIOSTooltipAnchor: UIView",
            "private final class BernIOSTooltipLongPressRecognizer: UILongPressGestureRecognizer",
            "private final class BernIOSTooltipDismissRecognizer: UIGestureRecognizer, UIGestureRecognizerDelegate",
            "private final class BernIOSTooltipBubbleView: UIView",
            "private final class BernIOSTooltipRegistry",
            "private final class BernIOSTooltipWindowHost: NSObject, UIGestureRecognizerDelegate",
            "private struct BernIOSTooltipModifier: ViewModifier",
            "@Environment(\\.bernInert) private var inert",
            "if hasContent && !inert {",
            "if presentable && !inert {",
            "let hasContent = !title.isEmpty || !keys.isEmpty || !detail.isEmpty",
            "hasBlockingContextMenuInteraction(",
            "isHostingRootView(",
            "BernIOSContextMenuAnchorView",
            "BernIOSContextMenuAnchor",
            "isContextMenuSuppressed(at: point, hitView: hitView, in: window)",
            "func bernIOSContextMenuRegion() -> some View",
            "view.interactions.contains(where: { $0 is UIContextMenuInteraction })",
            "initialView = touch.view",
            "longPressRecognizer.trackedTouch?.gestureRecognizers",
            "recognizer.view === view && recognizer.isEnabled",
            "showsMenuAsPrimaryAction",
            "control.cancelTracking(with: nil)",
            "hasHigherZPosition(hitView, over: anchor, in: window)",
            "minimumPressDuration = 0.45",
            "allowableMovement = 10.0",
            "delaysTouchesBegan = false",
            "cancelsTouchesInView = true",
            "UITouch.TouchType.direct.rawValue",
            "UITouch.TouchType.pencil.rawValue",
            "UIBlurEffect(style: .systemChromeMaterial)",
            "UIImpactFeedbackGenerator(style: .light)",
            "BernTooltipSettings.shared.enabled",
            ".help(BernTooltipSettings.shared.enabled ? shown : \"\")",
            ".accessibilityHint(Text(verbatim: shown))",
        ] {
            assert!(style.contains(expected), "{path} lacks `{expected}`");
        }
        let ios_section_start = style.find("func bernHideActiveIOSTooltip()").unwrap();
        let ios_section_end = style[ios_section_start..]
            .find("private struct BernDefaultTooltipModifier:")
            .unwrap();
        let ios_section = &style[ios_section_start..ios_section_start + ios_section_end];
        assert!(
            !ios_section.contains("LongPressGesture("),
            "iOS tooltips must not attach preemptive SwiftUI LongPressGesture"
        );
        assert!(
            !ios_section.contains("DragGesture("),
            "iOS tooltips must not attach preemptive SwiftUI DragGesture"
        );
        assert!(
            !ios_section.contains(".contains(\"ContextMenu\")"),
            "iOS tooltip context-menu detection must rely on public UIContextMenuInteraction APIs rather than private class names"
        );
        assert!(
            !ios_section.contains("menuAppearance != .unknown"),
            "iOS tooltip/repeat context-menu detection must not block on idle UIContextMenuInteraction.menuAppearance"
        );
    }

    support::check_ios(&root, &output);
}

#[test]
#[cfg(target_os = "macos")]
fn ios_tooltip_and_repeat_yield_only_to_local_context_menus() {
    // Run the template's actual filter on a deterministic responder graph.
    // UIKit can insert non-view responders even with no hardware keyboard.
    let style = include_str!("../templates/BernStyle.swift");
    let method = |name: &str| {
        let start = style.find(name).unwrap();
        &style[start..start + style[start..].find("\n    }").unwrap() + 6]
    };
    let source = [
        r#"
class UIResponder { var next: UIResponder? }
class UIView: UIResponder {
    var superview: UIView?
    var interactions: [Any] = []
}
class UIWindow: UIView {}
class UIViewController: UIResponder { var viewIfLoaded: UIView? }
class UIControl: UIView { var showsMenuAsPrimaryAction = false }
class UIContextMenuInteraction {}

@main struct MenuTest {
    static func main() {
        let window = UIWindow()
        let root = UIView()
        let child = UIControl()
        let controller = UIViewController()
        let keyboardResponder = UIResponder()
        root.superview = window
        root.next = keyboardResponder
        keyboardResponder.next = controller
        controller.viewIfLoaded = root
        root.interactions = [UIContextMenuInteraction()]
        child.superview = root
        child.next = root
        func blocked() -> Bool {
            hasBlockingContextMenuInteraction(walkingUpFrom: child, stopAt: window)
        }
        precondition(!blocked(), "the shared menu bridge must not block unrelated buttons")
        child.interactions = [UIContextMenuInteraction()]
        precondition(blocked(), "a local long-press menu must win")
        child.showsMenuAsPrimaryAction = true
        precondition(!blocked(), "an idle primary-action menu must not block")
        controller.viewIfLoaded = nil
        precondition(blocked(), "a non-root ancestor's own menu must win")
    }
"#,
        method("private static func isHostingRootView("),
        method("private static func nearestViewController("),
        method("fileprivate static func hasBlockingContextMenuInteraction("),
        "}",
    ]
    .join("\n");
    run_swift_test("ios-tooltip-menu", &source);
}

#[test]
#[cfg(target_os = "macos")]
fn ios_tooltip_bubble_frame_prefers_above_flips_on_edges_and_clamps_safe_area() {
    let style = include_str!("../templates/BernStyle.swift");
    let start = style.find("func bernIOSTooltipBubbleFrame(").unwrap();
    let end = start
        + style[start..]
            .find("\n@MainActor\nprivate final class BernIOSTooltipRegistry")
            .unwrap();
    let source = format!(
        "import CoreGraphics\nimport Foundation\n{}\n{}",
        &style[start..end],
        r#"
@main struct TooltipFrameTest {
    static func main() {
        let safe = CGRect(x: 0, y: 59, width: 390, height: 751)
        let bubble = CGSize(width: 200, height: 60)

        // Default placement (nil) prefers above anchor to clear the user's finger.
        let centerAnchor = CGRect(x: 173, y: 400, width: 44, height: 44)
        let above = bernIOSTooltipBubbleFrame(
            anchorRect: centerAnchor, bubbleSize: bubble, safeBounds: safe, placement: nil
        )
        precondition(above.maxY == centerAnchor.minY - 10, "expected above anchor: \(above)")
        precondition(above.minX == 95, "expected centered x: \(above)")

        // Explicit placement "below" places under anchor when room exists.
        let below = bernIOSTooltipBubbleFrame(
            anchorRect: centerAnchor, bubbleSize: bubble, safeBounds: safe, placement: "below"
        )
        precondition(below.minY == centerAnchor.maxY + 10, "expected below anchor: \(below)")

        // Near top safe area: default/above automatically flips below.
        let topAnchor = CGRect(x: 173, y: 64, width: 44, height: 44)
        let flippedBelow = bernIOSTooltipBubbleFrame(
            anchorRect: topAnchor, bubbleSize: bubble, safeBounds: safe, placement: "above"
        )
        precondition(flippedBelow.minY == topAnchor.maxY + 10, "expected flip below top edge: \(flippedBelow)")

        // Near bottom safe area: below automatically flips above.
        let bottomAnchor = CGRect(x: 173, y: 760, width: 44, height: 44)
        let flippedAbove = bernIOSTooltipBubbleFrame(
            anchorRect: bottomAnchor, bubbleSize: bubble, safeBounds: safe, placement: "below"
        )
        precondition(flippedAbove.maxY == bottomAnchor.minY - 10, "expected flip above bottom edge: \(flippedAbove)")

        // Left and right edges clamp cleanly inside safe area + 10pt margin.
        let leftAnchor = CGRect(x: 8, y: 400, width: 44, height: 44)
        let clampedLeft = bernIOSTooltipBubbleFrame(
            anchorRect: leftAnchor, bubbleSize: bubble, safeBounds: safe, placement: nil
        )
        precondition(clampedLeft.minX == 10, "expected left clamp: \(clampedLeft)")

        let rightAnchor = CGRect(x: 340, y: 400, width: 44, height: 44)
        let clampedRight = bernIOSTooltipBubbleFrame(
            anchorRect: rightAnchor, bubbleSize: bubble, safeBounds: safe, placement: nil
        )
        precondition(clampedRight.maxX == 380, "expected right clamp: \(clampedRight)")
    }
}
"#
    );

    run_swift_test("ios-tooltip-frame", &source);
}

#[cfg(target_os = "macos")]
fn run_swift_test(name: &str, source: &str) {
    use std::process::Command;

    let build_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace().join("target"));
    let output = build_root.join("bern-test").join(name);
    std::fs::create_dir_all(&output).unwrap();
    let file = output.join("main.swift");
    let executable = output.join(name);
    std::fs::write(&file, source).unwrap();
    let compiled = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&file)
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "swiftc failed:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&executable).output().unwrap();
    assert!(
        ran.status.success(),
        "{name} failed:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}
