//! Popover placement, native macOS NSPopover bridging, and controlled slider smoothing.
#[test]
fn popover_trigger_style_is_scoped_to_the_anchor_button() {
    let runtime = include_str!("../templates/BernStyle.swift");
    let (_, button) = runtime.split_once("struct BernPopoverButton<").unwrap();
    let (anchor, _) = button.split_once(".bernPopover(").unwrap();
    assert!(anchor.contains("SwiftUI.Button {"));
    assert!(anchor.contains(".modifier(triggerStyle)"));
}

#[test]
fn ios_popovers_leave_the_arrow_edge_to_the_system() {
    let source = include_str!("../templates/BernStyle.swift");
    let start = source
        .find("@ViewBuilder private func presentation(_ content: Content)")
        .unwrap();
    let end = source[start..].find("private func release()").unwrap() + start;
    let presentation = &source[start..end];
    assert!(presentation.contains("#if os(tvOS) || os(watchOS)\n        content.sheet("));
    assert!(presentation.contains("BernAppKitPopoverAnchor("));
    assert!(presentation.contains("BernPopoverOutsidePress(active: requested)"));
    let ios = presentation.split("#else").last().unwrap();
    assert!(ios.contains("if #available(iOS 18.0, *)"));
    assert!(ios.contains("default: nil"));
    assert!(ios.contains("attachmentAnchor: .rect(.bounds), arrowEdge: edge"));

    let appkit = include_str!("../templates/BernAppKit.swift");
    assert!(appkit.contains("struct BernAppKitPopoverAnchor<Panel: View>: NSViewRepresentable"));
    assert!(appkit.contains("case \"above\": .maxY"));
    assert!(appkit.contains("case \"below\": .minY"));
    assert!(appkit.contains("default: .minY"));
    assert!(appkit.contains("old.animates = false"));
    assert!(appkit.contains("bernHideActiveMacProgressiveTooltip()"));
    assert!(source.contains("func bernHideActiveMacProgressiveTooltip()"));
    assert!(appkit.contains("func popoverWillClose(_ notification: Notification)"));
    assert!(appkit.contains("func popoverDidClose(_ notification: Notification)"));
    assert!(source.contains("private enum BernSymbolFillCache"));
}

#[test]
fn macos_controlled_slider_omits_ticks_throttles_at_60hz_and_guards_release() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    let start = runtime.find("struct BernControlledSlider: View").unwrap();
    let end = start
        + runtime[start..]
            .find("struct BernSliderLabelHidden")
            .unwrap();
    let slider = &runtime[start..end];
    assert!(slider.contains("#elseif os(macOS)"));
    let mac_branch = slider
        .split("#elseif os(macOS)")
        .nth(1)
        .unwrap()
        .split("#else")
        .next()
        .unwrap();
    assert!(
        mac_branch
            .contains("Slider(value: binding, in: minimum...maximum, onEditingChanged: editing)"),
        "macOS slider must stay smooth without step tick marks"
    );
    assert!(
        !mac_branch.contains("Slider(value: binding, in: minimum...maximum, step:"),
        "macOS slider must not pass step: to SwiftUI.Slider"
    );
    assert!(slider.contains("1.0 / 60.0"));
    assert!(!slider.contains("1.0 / 30.0"));
    assert!(slider.contains("awaitingValue"));
    assert!(slider.contains("armAwaiting"));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_appkit_popover_reopens_without_cooldown_and_ignores_stale_did_close() {
    use std::{fs, process::Command};
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let root = target.join("bern-test/appkit-popover");
    fs::create_dir_all(&root).unwrap();
    let appkit = include_str!("../templates/BernAppKit.swift");
    let start = appkit
        .find("struct BernAppKitPopoverAnchor<Panel: View>: NSViewRepresentable")
        .unwrap();
    let end = start
        + appkit[start..]
            .find("// MARK: - Scroll interaction")
            .unwrap();
    let snippet = &appkit[start..end];
    let harness = r#"
import AppKit
import SwiftUI

struct BernColor { let color: Color }
final class BernWindowContext {
    var popoverOwner: UUID?
    var dismissPopover: (() -> Void)?
}
private struct BernDetailFooterKey: EnvironmentKey { static let defaultValue: Int? = nil }
extension EnvironmentValues {
    var bernDetailFooter: Int? {
        get { self[BernDetailFooterKey.self] }
        set { self[BernDetailFooterKey.self] = newValue }
    }
}
@MainActor var tooltipHideCount = 0
@MainActor func bernHideActiveMacProgressiveTooltip() { tooltipHideCount += 1 }
nonisolated(unsafe) var sawDarkPopoverBg = false
nonisolated(unsafe) var sawLightPopoverBg = false
@MainActor enum BernFocusAppearance {
    static var appliedWindows = 0
    static func apply(to window: NSWindow) { appliedWindows += 1 }
}
"#;
    let tests = r#"
@main struct AppKitPopoverTest {
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let win = NSWindow(
            contentRect: NSRect(x: 400, y: 400, width: 400, height: 300),
            styleMask: [.titled], backing: .buffered, defer: false
        )
        win.isReleasedWhenClosed = false
        win.orderBack(nil)
        let anchor = BernAppKitPopoverAnchor<Text>.AnchorView(frame: NSRect(x: 180, y: 140, width: 40, height: 24))
        win.contentView!.addSubview(anchor)
        let ctx = BernWindowContext()
        let owner = UUID()
        var isOpen = false
        let binding = Binding(get: { isOpen }, set: { isOpen = $0 })
        let coordinator = BernAppKitPopoverAnchor<Text>.Coordinator(
            requested: binding,
            placement: "above",
            dark: true,
            background: nil,
            windowContext: ctx,
            ownerId: owner,
            environment: EnvironmentValues(),
            panel: { Text("Hello") }
        )

        // Open immediately on first request.
        isOpen = true
        coordinator.update(
            anchor: anchor, requested: binding, placement: "above", dark: true,
            background: nil, windowContext: ctx, ownerId: owner,
            environment: EnvironmentValues(), panel: { Text("Hello") }
        )
        precondition(ctx.popoverOwner == owner, "popover must claim window ownership")
        precondition(tooltipHideCount == 1, "tooltip must hide before popover opens")
        precondition(BernFocusAppearance.appliedWindows >= 1, "focus ring must be suppressed on popover window")

        // Dismiss (animated) and immediately reopen (0ms cooldown): stale didClose must be ignored.
        coordinator.dismiss(animated: true)
        precondition(!isOpen, "dismiss must clear requested synchronously")
        precondition(ctx.popoverOwner == nil, "dismiss must release owner synchronously")
        isOpen = true
        coordinator.update(
            anchor: anchor, requested: binding, placement: "below", dark: false,
            background: nil, windowContext: ctx, ownerId: owner,
            environment: EnvironmentValues(), panel: { Text("Reopened") }
        )
        precondition(isOpen && ctx.popoverOwner == owner, "immediate reopen must succeed with zero cooldown")

        // Simulate a stale popoverDidClose arriving for an unrelated/previous NSPopover.
        let stale = NSPopover()
        coordinator.popoverDidClose(Notification(name: NSPopover.didCloseNotification, object: stale))
        precondition(isOpen && ctx.popoverOwner == owner, "stale popoverDidClose must not clobber active popover")

        // Verify that a dynamic popover background resolves in `dark` even when the
        // captured `EnvironmentValues` snapshot carries a stale `.light` colorScheme
        // (e.g. app switched to dark appearance while macOS system stays light).
        coordinator.dismiss(animated: false)
        sawDarkPopoverBg = false
        sawLightPopoverBg = false
        let dynamicBg = BernColor(color: Color(nsColor: NSColor(name: nil) { appearance in
            if appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua {
                sawDarkPopoverBg = true
                return NSColor(srgbRed: 0.23, green: 0.23, blue: 0.23, alpha: 1)
            } else {
                sawLightPopoverBg = true
                return NSColor(srgbRed: 0.96, green: 0.96, blue: 0.97, alpha: 1)
            }
        }))
        isOpen = true
        coordinator.update(
            anchor: anchor, requested: binding, placement: "below", dark: true,
            background: dynamicBg, windowContext: ctx, ownerId: owner,
            environment: EnvironmentValues(), panel: { Text("Dark Styled") }
        )
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        precondition(sawDarkPopoverBg && !sawLightPopoverBg, "styled popover background must resolve with dark appearance instead of stale captured light colorScheme")

        coordinator.teardown()
        precondition(ctx.popoverOwner == nil)
        win.orderOut(nil)
    }
}
"#;
    let source = root.join("main.swift");
    fs::write(&source, format!("{harness}\n{snippet}\n{tests}")).unwrap();
    let binary = root.join("appkit-popover-test");
    let compiled = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(binary).output().unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

#[test]
fn unstyled_popovers_preserve_native_material_on_every_apple_platform() {
    let source = include_str!("../templates/BernStyle.swift");
    let start = source
        .find("@ViewBuilder func bernPopoverBackground(")
        .unwrap();
    let end = start
        + source[start..]
            .find("/// A button that shows its content")
            .unwrap();
    let background = &source[start..end];
    assert!(background.contains("if let background {\n            presentationBackground {"));
    assert!(background.contains("Rectangle().fill(background.color)"));
    let native = background.split("} else {").nth(1).unwrap();
    assert!(native.contains("preferredColorScheme(scheme)"));
    assert!(!native.contains("presentationBackground"));
    assert!(!native.contains("regularMaterial"));
    assert!(
        !native.contains("#if"),
        "the system owns the surface on iOS as well as macOS"
    );
}
