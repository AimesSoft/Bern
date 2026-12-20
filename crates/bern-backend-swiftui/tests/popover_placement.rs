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
    assert!(presentation.contains("BernPopoverOutsidePress(active: requested, isTop:"));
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

struct BernColor: Equatable { let color: Color }
final class BernWindowContext {
    var popoverStack: [(id: UUID, ancestors: Set<UUID>, dismiss: () -> Void)] = []
    var popoverOwner: UUID? { popoverStack.last?.id }
    var dismissPopover: (() -> Void)? { popoverStack.last?.dismiss }

    func registerPopover(id: UUID, ancestors: Set<UUID>, dismiss: @escaping () -> Void) {
        let toClose = popoverStack.filter { $0.id != id && !ancestors.contains($0.id) }
        popoverStack.removeAll { $0.id == id || !ancestors.contains($0.id) }
        for entry in toClose.reversed() {
            entry.dismiss()
        }
        popoverStack.append((id: id, ancestors: ancestors, dismiss: dismiss))
    }

    func releasePopover(id: UUID) {
        let descendants = popoverStack.filter { $0.ancestors.contains(id) }
        popoverStack.removeAll { $0.id == id || $0.ancestors.contains(id) }
        for entry in descendants.reversed() {
            entry.dismiss()
        }
    }

    func hasDescendantPopover(of id: UUID) -> Bool {
        popoverStack.contains { $0.ancestors.contains(id) }
    }

    func isTopPopover(_ id: UUID) -> Bool {
        popoverStack.last?.id == id
    }
}
private struct BernPopoverAncestorsKey: EnvironmentKey { static let defaultValue: Set<UUID> = [] }
extension EnvironmentValues {
    var bernPopoverAncestors: Set<UUID> {
        get { self[BernPopoverAncestorsKey.self] }
        set { self[BernPopoverAncestorsKey.self] = newValue }
    }
}
private struct BernDetailFooterKey: EnvironmentKey { static let defaultValue: Int? = nil }
private struct BernAccentKey: EnvironmentKey { static let defaultValue: Color? = nil }
private struct BernForegroundKey: EnvironmentKey { static let defaultValue: Color? = nil }
private struct BernWindowSchemeKey: EnvironmentKey { static let defaultValue: ColorScheme? = nil }
private struct BernFontFamilyKey: EnvironmentKey { static let defaultValue = "" }
private struct BernReduceMotionKey: EnvironmentKey { static let defaultValue = false }
private struct BernInertKey: EnvironmentKey { static let defaultValue = false }
private struct BernSceneScaledKey: EnvironmentKey { static let defaultValue = false }
private struct BernSceneScaleKey: EnvironmentKey { static let defaultValue: CGFloat = 1 }
private struct BernInFormKey: EnvironmentKey { static let defaultValue = false }
private struct BernInListKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    var bernDetailFooter: Int? {
        get { self[BernDetailFooterKey.self] }
        set { self[BernDetailFooterKey.self] = newValue }
    }
    var bernAccent: Color? {
        get { self[BernAccentKey.self] }
        set { self[BernAccentKey.self] = newValue }
    }
    var bernForeground: Color? {
        get { self[BernForegroundKey.self] }
        set { self[BernForegroundKey.self] = newValue }
    }
    var bernWindowScheme: ColorScheme? {
        get { self[BernWindowSchemeKey.self] }
        set { self[BernWindowSchemeKey.self] = newValue }
    }
    var bernFontFamily: String {
        get { self[BernFontFamilyKey.self] }
        set { self[BernFontFamilyKey.self] = newValue }
    }
    var bernReduceMotion: Bool {
        get { self[BernReduceMotionKey.self] }
        set { self[BernReduceMotionKey.self] = newValue }
    }
    var bernInert: Bool {
        get { self[BernInertKey.self] }
        set { self[BernInertKey.self] = newValue }
    }
    var bernSceneScaled: Bool {
        get { self[BernSceneScaledKey.self] }
        set { self[BernSceneScaledKey.self] = newValue }
    }
    var bernSceneScale: CGFloat {
        get { self[BernSceneScaleKey.self] }
        set { self[BernSceneScaleKey.self] = newValue }
    }
    var bernInForm: Bool {
        get { self[BernInFormKey.self] }
        set { self[BernInFormKey.self] = newValue }
    }
    var bernInList: Bool {
        get { self[BernInListKey.self] }
        set { self[BernInListKey.self] = newValue }
    }
}
@MainActor var tooltipHideCount = 0
@MainActor func bernHideActiveMacProgressiveTooltip() { tooltipHideCount += 1 }
nonisolated(unsafe) var sawDarkPopoverBg = false
nonisolated(unsafe) var sawLightPopoverBg = false
@MainActor enum BernFocusAppearance {
    static var appliedWindows = 0
    static var lastWindow: NSWindow?
    static func apply(to window: NSWindow) {
        appliedWindows += 1
        lastWindow = window
    }
}
@MainActor func findScrollViews(_ view: NSView) -> [NSScrollView] {
    var result: [NSScrollView] = []
    if let sv = view as? NSScrollView { result.append(sv) }
    for sub in view.subviews { result.append(contentsOf: findScrollViews(sub)) }
    return result
}
struct TallScrollablePanel: View {
    let count: Int
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ScrollView(.vertical) {
                LazyVStack(alignment: .leading, spacing: 3) {
                    ForEach(0..<count, id: \.self) { i in
                        Text("Item \(i)")
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .frame(height: 30)
                    }
                }
            }
            Divider()
            Button("Manage") {}
                .frame(maxWidth: .infinity)
                .frame(height: 26)
        }
        .padding(8)
        .frame(width: 260)
    }
}
struct MediumRigidPanel: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ForEach(0..<15, id: \.self) { i in
                Text("Row \(i)")
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .frame(height: 26)
            }
        }
        .padding(8)
        .frame(width: 240)
    }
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

        // Verify nested popovers preserve their ancestor popover, block ancestor
        // transient dismissal while a descendant is open, and cleanly dismiss
        // descendants when the ancestor closes.
        let outerOwner = UUID()
        var outerOpen = true
        let outerBinding = Binding(get: { outerOpen }, set: { outerOpen = $0 })
        let outerCoord = BernAppKitPopoverAnchor<Text>.Coordinator(
            requested: outerBinding, placement: "below", dark: true, background: nil,
            windowContext: ctx, ownerId: outerOwner, ancestors: [],
            environment: EnvironmentValues(), panel: { Text("Outer") }
        )
        outerCoord.update(
            anchor: anchor, requested: outerBinding, placement: "below", dark: true,
            background: nil, windowContext: ctx, ownerId: outerOwner, ancestors: [],
            environment: EnvironmentValues(), panel: { Text("Outer") }
        )
        precondition(ctx.popoverOwner == outerOwner, "outer popover must register")

        let innerOwner = UUID()
        var innerOpen = true
        let innerBinding = Binding(get: { innerOpen }, set: { innerOpen = $0 })
        let innerCoord = BernAppKitPopoverAnchor<Text>.Coordinator(
            requested: innerBinding, placement: "below", dark: true, background: nil,
            windowContext: ctx, ownerId: innerOwner, ancestors: [outerOwner],
            environment: EnvironmentValues(), panel: { Text("Inner") }
        )
        innerCoord.update(
            anchor: anchor, requested: innerBinding, placement: "below", dark: true,
            background: nil, windowContext: ctx, ownerId: innerOwner, ancestors: [outerOwner],
            environment: EnvironmentValues(), panel: { Text("Inner") }
        )
        precondition(outerOpen && innerOpen, "opening nested popover must keep outer popover open")
        precondition(ctx.popoverOwner == innerOwner, "nested popover must be top of stack")
        precondition(ctx.hasDescendantPopover(of: outerOwner), "outer must track active descendant")

        // Closing the nested popover keeps the outer popover active.
        innerCoord.dismiss(animated: false)
        precondition(!innerOpen && outerOpen, "closing nested popover must leave outer open")
        precondition(ctx.popoverOwner == outerOwner, "outer must return to top of stack")
        precondition(!ctx.hasDescendantPopover(of: outerOwner))

        // Reopen nested popover, then close outer: descendant must also close.
        innerOpen = true
        innerCoord.update(
            anchor: anchor, requested: innerBinding, placement: "below", dark: true,
            background: nil, windowContext: ctx, ownerId: innerOwner, ancestors: [outerOwner],
            environment: EnvironmentValues(), panel: { Text("Inner 2") }
        )
        precondition(outerOpen && innerOpen && ctx.popoverOwner == innerOwner)
        outerCoord.dismiss(animated: false)
        precondition(!outerOpen && !innerOpen, "closing outer popover must dismiss nested descendant")
        precondition(ctx.popoverOwner == nil)
        innerCoord.teardown()
        outerCoord.teardown()

        // Verify tall scrollable popovers clamp to available screen height so the
        // host view never overflows past the top of `_NSPopoverWindow`, leaving the
        // inner ScrollView scrollable all the way back to the top (y == 0).
        if let visible = (win.screen ?? NSScreen.main)?.visibleFrame, visible.height >= 400 {
            let tallWin = NSWindow(
                contentRect: NSRect(
                    x: visible.minX + 60,
                    y: visible.minY + 20,
                    width: 600,
                    height: min(740, visible.height - 40)
                ),
                styleMask: [.titled], backing: .buffered, defer: false
            )
            tallWin.isReleasedWhenClosed = false
            tallWin.orderBack(nil)
            let topAnchor = BernAppKitPopoverAnchor<TallScrollablePanel>.AnchorView(
                frame: NSRect(x: 40, y: tallWin.contentLayoutRect.height - 40, width: 80, height: 24)
            )
            tallWin.contentView!.addSubview(topAnchor)

            var tallOpen = false
            let tallBinding = Binding(get: { tallOpen }, set: { tallOpen = $0 })
            let tallCoord = BernAppKitPopoverAnchor<TallScrollablePanel>.Coordinator(
                requested: tallBinding, placement: "below", dark: true, background: nil,
                windowContext: ctx, ownerId: UUID(), environment: EnvironmentValues(),
                panel: { TallScrollablePanel(count: 60) }
            )
            tallOpen = true
            tallCoord.update(
                anchor: topAnchor, requested: tallBinding, placement: "below", dark: true,
                background: nil, windowContext: ctx, ownerId: UUID(),
                environment: EnvironmentValues(), panel: { TallScrollablePanel(count: 60) }
            )
            RunLoop.main.run(until: Date().addingTimeInterval(0.15))
            let popWindow = BernFocusAppearance.lastWindow!
            let hostView = popWindow.contentView!
            precondition(
                hostView.frame.maxY <= popWindow.frame.height + 0.5,
                "tall popover host view must not overflow above the popover window"
            )
            let scrollViews = findScrollViews(hostView)
            precondition(!scrollViews.isEmpty, "tall popover must contain an NSScrollView")
            let sv = scrollViews[0]
            let docHeight = sv.documentView?.frame.height ?? 0
            precondition(
                docHeight > sv.frame.height + 100,
                "tall scrollable popover must be scrollable (doc=\(docHeight), view=\(sv.frame.height))"
            )
            let maxScrollY = max(0, docHeight - sv.contentView.bounds.height)
            sv.contentView.scroll(to: NSPoint(x: 0, y: maxScrollY))
            sv.reflectScrolledClipView(sv.contentView)
            sv.contentView.scroll(to: NSPoint(x: 0, y: 0))
            sv.reflectScrolledClipView(sv.contentView)
            precondition(
                sv.documentVisibleRect.minY <= 0.5,
                "scroll view must scroll cleanly back to the very top (y=0), got \(sv.documentVisibleRect.minY)"
            )
            tallCoord.teardown()

            // Verify small scrollable popovers stay compact instead of stretching to maxHeight.
            let smallCoord = BernAppKitPopoverAnchor<TallScrollablePanel>.Coordinator(
                requested: tallBinding, placement: "below", dark: true, background: nil,
                windowContext: ctx, ownerId: UUID(), environment: EnvironmentValues(),
                panel: { TallScrollablePanel(count: 5) }
            )
            tallOpen = true
            smallCoord.update(
                anchor: topAnchor, requested: tallBinding, placement: "below", dark: true,
                background: nil, windowContext: ctx, ownerId: UUID(),
                environment: EnvironmentValues(), panel: { TallScrollablePanel(count: 5) }
            )
            RunLoop.main.run(until: Date().addingTimeInterval(0.1))
            let smallPopWindow = BernFocusAppearance.lastWindow!
            precondition(
                smallPopWindow.frame.height < 320,
                "small scrollable popover must stay compact, got height=\(smallPopWindow.frame.height)"
            )
            smallCoord.teardown()

            // Verify a medium non-scrollable popover anchored near vertical center is not
            // squished below its rigid height when full screen height can fit it.
            if visible.height >= 600 {
                let midAnchor = BernAppKitPopoverAnchor<MediumRigidPanel>.AnchorView(
                    frame: NSRect(x: 40, y: tallWin.contentLayoutRect.height * 0.5, width: 80, height: 24)
                )
                tallWin.contentView!.addSubview(midAnchor)
                var rigidOpen = false
                let rigidBinding = Binding(get: { rigidOpen }, set: { rigidOpen = $0 })
                let rigidCoord = BernAppKitPopoverAnchor<MediumRigidPanel>.Coordinator(
                    requested: rigidBinding, placement: "below", dark: true, background: nil,
                    windowContext: ctx, ownerId: UUID(), environment: EnvironmentValues(),
                    panel: { MediumRigidPanel() }
                )
                rigidOpen = true
                rigidCoord.update(
                    anchor: midAnchor, requested: rigidBinding, placement: "below", dark: true,
                    background: nil, windowContext: ctx, ownerId: UUID(),
                    environment: EnvironmentValues(), panel: { MediumRigidPanel() }
                )
                RunLoop.main.run(until: Date().addingTimeInterval(0.1))
                let rigidPopWindow = BernFocusAppearance.lastWindow!
                precondition(
                    rigidPopWindow.frame.height >= 450,
                    "rigid non-scrollable popover must keep its full natural height when screen fits it, got \(rigidPopWindow.frame.height)"
                )
                rigidCoord.teardown()
            }

            tallWin.orderOut(nil)
        }

        // Verify popover controlActiveState merging keeps controls active when either
        // the popover window itself (e.g. focused TextField inside popover) or its
        // parent window is key, while still degrading to inactive when both are.
        precondition(
            BernAppKitPopoverAnchor<EmptyView>.Coordinator.mergedControlActiveState(live: .key, parent: .inactive) == .key,
            "key popover over inactive parent must remain .key"
        )
        precondition(
            BernAppKitPopoverAnchor<EmptyView>.Coordinator.mergedControlActiveState(live: .inactive, parent: .key) == .key,
            "popover attached to key parent must remain .key"
        )
        precondition(
            BernAppKitPopoverAnchor<EmptyView>.Coordinator.mergedControlActiveState(live: .active, parent: .inactive) == .active,
            "active popover over inactive parent must remain .active"
        )
        precondition(
            BernAppKitPopoverAnchor<EmptyView>.Coordinator.mergedControlActiveState(live: .inactive, parent: .inactive) == .inactive,
            "inactive popover over inactive parent must degrade to .inactive"
        )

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
fn prominent_button_foreground_defers_to_system_when_disabled_or_inactive() {
    let source = include_str!("../templates/BernStyle.swift");
    let start = source
        .find("struct BernSystemButtonLook")
        .expect("BernSystemButtonLook must exist in BernStyle.swift");
    let end = source[start..]
        .find("extension View {")
        .map(|off| start + off)
        .expect("BernSystemButtonLook section must terminate");
    let section = &source[start..end];
    assert!(
        section.contains("@Environment(\\.isEnabled) private var isEnabled"),
        "BernSystemButtonLook must read isEnabled before forcing prominent foreground"
    );
    assert!(
        section.contains("@Environment(\\.controlActiveState) private var activeState"),
        "BernSystemButtonLook must read macOS controlActiveState before forcing prominent foreground"
    );
    assert!(
        section.contains("guard isEnabled else { return nil }"),
        "prominentForeground must yield to system label color when disabled"
    );
    assert!(
        section.contains("guard activeState != .inactive else { return nil }"),
        "prominentForeground must yield to system label color when macOS window is inactive"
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
