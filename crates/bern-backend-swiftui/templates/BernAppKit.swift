// Bern SwiftUI runtime: the macOS part. Generated build input; do not edit.
//
// Every Bern window is a SwiftUI scene in its own NSWindow. What AppKit and
// the user do to a window is reported to the session runtime as a fact;
// window commands from external entries run AppKit's own actions and
// answer once AppKit is done.

import AppKit
import AVKit
import Observation
import QuartzCore
import ServiceManagement
import SwiftUI

// MARK: - Menu bar

/// Live reactive snapshot of a native AppKit `StatusItem`.
struct BernNativeStatusState: Equatable {
    var shown: Bool
    var label: String
    var sourceURL: String
    var template: Bool
    var title: String
}

/// Declarative entry built for a native AppKit `StatusItem`'s `NSMenu`.
enum BernStatusMenuEntry {
    case item(
        target: String,
        label: String,
        enabled: Bool,
        checked: Bool?,
        action: @MainActor () -> Void
    )
    case submenu(label: String, items: [BernStatusMenuEntry])
    case divider
}

/// Static + reactive configuration for a native AppKit `NSStatusItem`.
struct BernNativeStatusConfig {
    let primaryWindowID: String
    let primaryTitleKey: String
    let panelWindowID: String?
    let fallbackImage: Bool
    let fallbackIcon: String?
    let sourceResource: String?
    let loginItem: Bool
    let readState: @MainActor () -> BernNativeStatusState
    let buildMenuEntries: @MainActor () -> [BernStatusMenuEntry]
}

/// Retains and dispatches an `NSMenuItem`'s MainActor action closure.
@MainActor
private final class BernStatusMenuActionBox: NSObject {
    let run: @MainActor () -> Void

    init(_ run: @escaping @MainActor () -> Void) {
        self.run = run
    }

    @objc func invoke(_ sender: Any?) {
        run()
    }
}

/// Native AppKit `NSStatusItem` controller used when `StatusItem` declares
/// `source`, `title`, or `panel`. Tracks observable engine state and updates
/// only the properties whose values actually changed.
@MainActor
final class BernNativeStatusItemController: NSObject, NSMenuDelegate {
    let config: BernNativeStatusConfig
    private(set) var statusItem: NSStatusItem?
    private var started = false
    private var syncScheduled = false
    private var showingMenu = false
    private var lastState: BernNativeStatusState?
    private var showingSourceImage = false
    private var requestedSourceKey: String?
    private var currentImage: NSImage?
    private var loadGeneration: UInt64 = 0
    private var resignActiveObserver: NSObjectProtocol?

    var statusButton: NSStatusBarButton? { statusItem?.button }

    init(config: BernNativeStatusConfig) {
        self.config = config
    }

    func start() {
        guard !started else { return }
        started = true
        if config.panelWindowID != nil {
            resignActiveObserver = NotificationCenter.default.addObserver(
                forName: NSApplication.didResignActiveNotification,
                object: nil,
                queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated {
                    self?.handleAppDidResignActive()
                }
            }
        }
        observeAndSync()
    }

    func stop() {
        started = false
        syncScheduled = false
        loadGeneration &+= 1
        if let observer = resignActiveObserver {
            NotificationCenter.default.removeObserver(observer)
            resignActiveObserver = nil
        }
        if let item = statusItem {
            NSStatusBar.system.removeStatusItem(item)
            statusItem = nil
        }
        currentImage = nil
        showingSourceImage = false
        requestedSourceKey = nil
        lastState = nil
    }

    private func handleAppDidResignActive() {
        guard let panelID = config.panelWindowID else { return }
        let host = BernHost.shared
        let slot = BernHost.instanceSlot(panelID, key: "")
        if let controller = host.platform.floatingPanels[slot],
           let panel = controller.panel,
           panel.hidesOnDeactivate
        {
            controller.close()
        } else if let window = host.systemWindow(panelID),
                  window.hidesOnDeactivate
        {
            window.orderOut(nil)
            host.close(panelID)
        }
    }

    private func scheduleSync() {
        guard started, !syncScheduled else { return }
        syncScheduled = true
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.started else { return }
                self.syncScheduled = false
                self.observeAndSync()
            }
        }
    }

    private func observeAndSync() {
        guard started else { return }
        let state = withObservationTracking {
            let snapshot = config.readState()
            let entries = config.buildMenuEntries()
            Self.registerMenuItems(entries)
            return snapshot
        } onChange: { [weak self] in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    self?.scheduleSync()
                }
            }
        }
        apply(state)
    }

    private func apply(_ state: BernNativeStatusState) {
        BernStatusArea.shown = state.shown
        BernStatusArea.quits = !state.shown

        guard state.shown else {
            if let item = statusItem {
                NSStatusBar.system.removeStatusItem(item)
                statusItem = nil
            }
            loadGeneration &+= 1
            currentImage = nil
            showingSourceImage = false
            requestedSourceKey = nil
            lastState = state
            if BernStatusArea.hasDockWindow, NSApplication.shared.activationPolicy() != .regular {
                NSApplication.shared.setActivationPolicy(.regular)
                NSApplication.shared.dockTile.display()
            }
            return
        }

        let newlyCreated: Bool
        if statusItem == nil {
            let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
            if let button = item.button {
                button.target = self
                button.action = #selector(statusButtonClicked(_:))
                button.sendAction(on: [.leftMouseUp, .rightMouseUp])
            }
            statusItem = item
            newlyCreated = true
            BernStatusArea.windowsChanged(anyOpen: BernStatusArea.hasDockWindow)
        } else {
            newlyCreated = false
        }

        guard let button = statusItem?.button else {
            lastState = state
            return
        }

        if newlyCreated || lastState?.label != state.label {
            button.toolTip = state.label
            button.setAccessibilityLabel(state.label)
        }

        if newlyCreated || lastState?.title != state.title {
            if state.title.isEmpty {
                button.title = ""
                button.imagePosition = .imageOnly
            } else {
                button.font = NSFont.monospacedDigitSystemFont(ofSize: 12, weight: .medium)
                button.imagePosition = .imageLeading
                button.title = " " + state.title
            }
        }

        let previousTemplate = lastState?.template
        lastState = state

        if !state.sourceURL.isEmpty {
            let key = "url:\(state.sourceURL)"
            if newlyCreated || requestedSourceKey != key {
                if newlyCreated && currentImage == nil {
                    let fallback = makeFallbackImage(label: state.label)
                    currentImage = fallback
                    showingSourceImage = false
                    button.image = fallback
                }
                requestedSourceKey = key
                loadSourceImage(url: state.sourceURL, template: state.template, label: state.label)
            } else if showingSourceImage, previousTemplate != state.template {
                currentImage?.isTemplate = state.template
                button.image = currentImage
            }
        } else if let resource = config.sourceResource, !resource.isEmpty {
            let key = "res:\(resource)"
            if newlyCreated || requestedSourceKey != key {
                loadGeneration &+= 1
                requestedSourceKey = key
                if let url = Bundle.main.resourceURL?.appendingPathComponent(resource),
                   let data = try? Data(contentsOf: url),
                   let image = Self.makeStatusImage(from: data, isTemplate: state.template)
                {
                    image.accessibilityDescription = state.label
                    currentImage = image
                    showingSourceImage = true
                    button.image = image
                } else {
                    let fallback = makeFallbackImage(label: state.label)
                    currentImage = fallback
                    showingSourceImage = false
                    button.image = fallback
                }
            } else if showingSourceImage, previousTemplate != state.template {
                currentImage?.isTemplate = state.template
                button.image = currentImage
            }
        } else if newlyCreated || showingSourceImage || requestedSourceKey != nil || currentImage == nil {
            loadGeneration &+= 1
            requestedSourceKey = nil
            showingSourceImage = false
            let fallback = makeFallbackImage(label: state.label)
            currentImage = fallback
            button.image = fallback
        }
    }

    private func loadSourceImage(url: String, template: Bool, label: String) {
        loadGeneration &+= 1
        let generation = loadGeneration
        DispatchQueue.global(qos: .userInitiated).async {
            let data = Self.readSourceData(url)
            DispatchQueue.main.async {
                MainActor.assumeIsolated { [weak self] in
                    guard let self,
                          self.started,
                          self.loadGeneration == generation,
                          let button = self.statusItem?.button
                    else { return }
                    let effectiveTemplate = self.lastState?.template ?? template
                    let effectiveLabel = self.lastState?.label ?? label
                    if let data, let image = Self.makeStatusImage(from: data, isTemplate: effectiveTemplate) {
                        image.accessibilityDescription = effectiveLabel
                        self.currentImage = image
                        self.showingSourceImage = true
                        button.image = image
                    } else {
                        self.showingSourceImage = false
                        let fallback = self.makeFallbackImage(label: effectiveLabel)
                        self.currentImage = fallback
                        button.image = fallback
                    }
                }
            }
        }
    }

    private nonisolated static func readSourceData(_ url: String) -> Data? {
        var address = url
        let isServed = address.withUTF8 { bern_files_served($0.baseAddress, $0.count) } != 0
        if isServed {
            let buffer = address.withUTF8 { bern_files_read($0.baseAddress, $0.count) }
            defer { bern_buffer_free(buffer) }
            guard let ptr = buffer.ptr, buffer.len > 0 else { return nil }
            return Data(bytes: ptr, count: buffer.len)
        }
        if let fileURL = URL(string: url), fileURL.isFileURL {
            return try? Data(contentsOf: fileURL)
        }
        if url.hasPrefix("/") {
            return try? Data(contentsOf: URL(fileURLWithPath: url))
        }
        return nil
    }

    /// Constructs a Retina-sharp status bar `NSImage` scaled to 18 pt height
    /// while preserving original bitmap pixel representations.
    static func makeStatusImage(from data: Data, isTemplate: Bool) -> NSImage? {
        guard let image = NSImage(data: data), !image.representations.isEmpty else { return nil }
        let targetHeight: CGFloat = 18
        let targetSize: NSSize
        if let rep = image.representations.first, rep.pixelsWide > 0, rep.pixelsHigh > 0 {
            if rep.pixelsWide == rep.pixelsHigh {
                targetSize = NSSize(width: targetHeight, height: targetHeight)
            } else {
                let ratio = CGFloat(rep.pixelsWide) / CGFloat(rep.pixelsHigh)
                let width = min(max(1, (targetHeight * ratio).rounded()), 72)
                targetSize = NSSize(width: width, height: targetHeight)
            }
        } else {
            targetSize = NSSize(width: targetHeight, height: targetHeight)
        }
        for rep in image.representations {
            rep.size = targetSize
        }
        image.size = targetSize
        image.isTemplate = isTemplate
        return image
    }

    private func makeFallbackImage(label: String) -> NSImage {
        if config.fallbackImage {
            return BernStatusArea.picture
        }
        if let icon = config.fallbackIcon {
            if let custom = BernAppIcons.nsTemplateImage(icon, side: 18) {
                return custom
            }
            if let symbol = NSImage(
                systemSymbolName: BernAppIcons.systemName(icon),
                accessibilityDescription: label
            ) {
                symbol.isTemplate = true
                return symbol
            }
        }
        if let appIcon = NSApplication.shared.applicationIconImage?.copy() as? NSImage {
            appIcon.size = NSSize(width: 18, height: 18)
            appIcon.isTemplate = false
            return appIcon
        }
        return NSImage(size: NSSize(width: 18, height: 18))
    }

    @objc private func statusButtonClicked(_ sender: NSStatusBarButton) {
        guard !showingMenu else { return }
        let event = NSApp.currentEvent
        let isRightClick: Bool = {
            guard let event else { return false }
            if event.type == .rightMouseUp || event.type == .rightMouseDown {
                return true
            }
            return event.type == .leftMouseUp && event.modifierFlags.contains(.control)
        }()

        if let panelID = config.panelWindowID, !isRightClick {
            togglePanel(panelID, from: sender)
        } else {
            if let panelID = config.panelWindowID {
                BernStatusArea.closePanelIfVisible(panelID)
            }
            showMenu(from: sender)
        }
    }

    private func togglePanel(_ panelID: String, from button: NSStatusBarButton) {
        if BernStatusArea.isPanelVisible(panelID) {
            BernStatusArea.closePanel(panelID)
            return
        }
        if BernStatusArea.consumePopoverClosedByStatusButton() {
            return
        }
        BernStatusArea.openAnchoredPanel(panelID, from: button)
    }

    private func showMenu(from button: NSStatusBarButton) {
        guard let statusItem else { return }
        let menu = buildMenu()
        showingMenu = true
        defer {
            statusItem.menu = nil
            showingMenu = false
        }
        statusItem.menu = menu
        button.performClick(nil)
    }

    func menuDidClose(_ menu: NSMenu) {
        statusItem?.menu = nil
    }

    private func buildMenu() -> NSMenu {
        let menu = NSMenu()
        menu.autoenablesItems = false
        menu.delegate = self

        let primaryTitle = BernText.format(
            "bern.window.open",
            [BernText.string(config.primaryTitleKey)]
        )
        let primaryID = config.primaryWindowID
        menu.addItem(makeMenuItem(title: primaryTitle) {
            BernStatusArea.open(primaryID)
        })

        let entries = config.buildMenuEntries()
        Self.registerMenuItems(entries)
        if !entries.isEmpty {
            menu.addItem(.separator())
            populateMenu(menu, entries: entries)
        }

        menu.addItem(.separator())
        if config.loginItem {
            BernLoginItemState.shared.refresh()
            let on = BernLoginItem.isOn
            menu.addItem(makeMenuItem(
                title: BernText.string("bern.app.open_at_login"),
                state: on ? .on : .off
            ) {
                BernLoginItem.set(!BernLoginItem.isOn)
            })
        }
        menu.addItem(makeMenuItem(title: BernText.string("bern.app.quit")) {
            NSApplication.shared.terminate(nil)
        })
        return menu
    }

    private func makeMenuItem(
        title: String,
        enabled: Bool = true,
        state: NSControl.StateValue = .off,
        action: @escaping @MainActor () -> Void
    ) -> NSMenuItem {
        let box = BernStatusMenuActionBox(action)
        let item = NSMenuItem(
            title: title,
            action: #selector(BernStatusMenuActionBox.invoke(_:)),
            keyEquivalent: ""
        )
        item.target = box
        item.representedObject = box
        item.isEnabled = enabled
        item.state = state
        return item
    }

    private func populateMenu(_ menu: NSMenu, entries: [BernStatusMenuEntry]) {
        for entry in entries {
            switch entry {
            case let .item(_, label, enabled, checked, action):
                let state: NSControl.StateValue = checked == true ? .on : .off
                menu.addItem(makeMenuItem(title: label, enabled: enabled, state: state, action: action))
            case let .submenu(label, items):
                let parent = NSMenuItem(title: label, action: nil, keyEquivalent: "")
                let sub = NSMenu(title: label)
                sub.autoenablesItems = false
                populateMenu(sub, entries: items)
                parent.submenu = sub
                menu.addItem(parent)
            case .divider:
                menu.addItem(.separator())
            }
        }
    }

    private static func registerMenuItems(_ entries: [BernStatusMenuEntry]) {
        for entry in entries {
            switch entry {
            case let .item(target, label, enabled, _, action):
                _ = BernMenuItems.register(target, label: label, enabled: enabled, activate: action)
            case let .submenu(_, items):
                registerMenuItems(items)
            case .divider:
                break
            }
        }
    }
}

/// The application's `StatusItem` in the menu bar. With one, closing the
/// last window leaves the application running there, without a Dock icon
/// until a window opens again, as menu bar applications do.
@MainActor
enum BernStatusArea {
    static var shown = false
    /// `StatusItem(shown:)` said no: the application ends with its last
    /// window, as there is nowhere it stays.
    static var quits = false
    /// Optional `StatusItem(panel:)` window ID anchored beneath the status icon.
    static var panelWindowID: String? = nil
    private static var didFinishLaunching = false
    private(set) static var nativeController: BernNativeStatusItemController? = nil
    private static var pendingAnchor: (windowID: String, rect: NSRect)? = nil
    private static var lastPopoverClosedByStatusButtonUptime: TimeInterval = 0

    static func notePopoverClosedByStatusButton() {
        lastPopoverClosedByStatusButtonUptime = ProcessInfo.processInfo.systemUptime
    }

    static func consumePopoverClosedByStatusButton() -> Bool {
        let elapsed = ProcessInfo.processInfo.systemUptime - lastPopoverClosedByStatusButtonUptime
        guard elapsed >= 0 && elapsed < 0.25 else { return false }
        lastPopoverClosedByStatusButtonUptime = 0
        return true
    }

    /// Whether any regular Dock-visible window is currently open.
    /// Excludes attached strips, `skip_taskbar: true` windows, and the status item's `panel`.
    static var hasDockWindow: Bool {
        BernHost.shared.windows.values.contains { ctx in
            if let panelID = panelWindowID, ctx.kindID == panelID {
                return false
            }
            guard let kind = BernHost.shared.kinds.first(where: { $0.id == ctx.kindID }) else {
                return true
            }
            return !kind.skipTaskbar && !kind.isAttached
        }
    }

    /// Install the native AppKit `NSStatusItem` controller for a `StatusItem`
    /// using `source`, `title`, or `panel`.
    static func installNative(_ config: BernNativeStatusConfig) {
        nativeController?.stop()
        panelWindowID = config.panelWindowID
        let initial = config.readState()
        shown = initial.shown
        quits = !initial.shown
        let controller = BernNativeStatusItemController(config: config)
        nativeController = controller
        if didFinishLaunching {
            controller.start()
        }
    }

    /// Computes a panel frame centered horizontally beneath `anchorRect`,
    /// clamped within `visibleFrame` with 8 pt horizontal padding and placed
    /// 4 pt below the menu bar.
    static func anchoredFrame(size: NSSize, anchorRect: NSRect, visibleFrame: NSRect) -> NSRect {
        let edgeInset: CGFloat = 8
        let topGap: CGFloat = 4
        let minX = visibleFrame.minX + edgeInset
        let maxX = max(minX, visibleFrame.maxX - edgeInset - size.width)
        let x = min(max(anchorRect.midX - size.width / 2, minX), maxX)
        let topY = min(anchorRect.minY, visibleFrame.maxY) - topGap
        let minY = visibleFrame.minY + edgeInset
        let y = max(minY, topY - size.height)
        return NSRect(x: x, y: y, width: size.width, height: size.height)
    }

    static func screenForAnchor(_ anchorRect: NSRect, fallbackWindow: NSWindow?) -> NSScreen? {
        let center = NSPoint(x: anchorRect.midX, y: anchorRect.midY)
        return NSScreen.screens.first(where: { $0.frame.contains(center) })
            ?? NSScreen.screens.first(where: { $0.frame.intersects(anchorRect) })
            ?? fallbackWindow?.screen
            ?? NSScreen.main
            ?? NSScreen.screens.first
    }

    static func isPanelVisible(_ panelID: String) -> Bool {
        let host = BernHost.shared
        let slot = BernHost.instanceSlot(panelID, key: "")
        if let controller = host.platform.floatingPanels[slot] {
            return controller.isVisible
        }
        return host.systemWindow(panelID)?.isVisible ?? false
    }

    static func closePanel(_ panelID: String) {
        let host = BernHost.shared
        let slot = BernHost.instanceSlot(panelID, key: "")
        if let controller = host.platform.floatingPanels[slot] {
            controller.close()
            return
        }
        if let window = host.systemWindow(panelID), window.isVisible {
            host.close(panelID)
        }
    }

    static func closePanelIfVisible(_ panelID: String) {
        guard isPanelVisible(panelID) else { return }
        closePanel(panelID)
    }

    @discardableResult
    static func openStatusPanel(_ panelID: String) -> Bool {
        guard let button = nativeController?.statusButton else { return false }
        openAnchoredPanel(panelID, from: button)
        return true
    }

    static func openAnchoredPanel(_ panelID: String, from button: NSStatusBarButton) {
        hidingAtLaunch = false
        let host = BernHost.shared
        let slot = BernHost.instanceSlot(panelID, key: "")
        if let factory = host.platform.panelFactories[panelID] {
            if let existing = host.platform.floatingPanels[slot], existing.spec.isStatusPanel {
                existing.showPopover(from: button)
                return
            }
            let controller = factory("")
            host.platform.floatingPanels[slot] = controller
            if controller.spec.isStatusPanel {
                controller.showPopover(from: button)
                return
            }
            let anchorRect: NSRect = {
                guard let buttonWindow = button.window else { return .zero }
                return buttonWindow.convertToScreen(button.convert(button.bounds, to: nil))
            }()
            let screen = screenForAnchor(anchorRect, fallbackWindow: button.window)
            controller.show(
                cascadeIndex: 0,
                anchorBelow: anchorRect,
                anchorScreen: screen,
                activateForStatusPanel: true
            )
            return
        }
        let anchorRect: NSRect = {
            guard let buttonWindow = button.window else { return .zero }
            return buttonWindow.convertToScreen(button.convert(button.bounds, to: nil))
        }()
        openAnchoredPanel(panelID, below: anchorRect, buttonWindow: button.window)
    }

    static func openAnchoredPanel(_ panelID: String, below anchorRect: NSRect, buttonWindow: NSWindow?) {
        hidingAtLaunch = false
        let host = BernHost.shared
        let slot = BernHost.instanceSlot(panelID, key: "")
        let screen = screenForAnchor(anchorRect, fallbackWindow: buttonWindow)
        if let factory = host.platform.panelFactories[panelID] {
            if let existing = host.platform.floatingPanels[slot], let panel = existing.panel {
                let visible = (screen ?? panel.screen ?? NSScreen.main ?? NSScreen.screens.first)?.visibleFrame
                    ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
                let frame = anchoredFrame(size: panel.frame.size, anchorRect: anchorRect, visibleFrame: visible)
                panel.setFrame(frame, display: false)
                host.windowOpened(existing.context)
                if !existing.spec.noActivate || panel.hidesOnDeactivate {
                    NSApplication.shared.activate()
                    panel.makeKeyAndOrderFront(nil)
                } else {
                    panel.orderFront(nil)
                }
                return
            }
            let controller = factory("")
            host.platform.floatingPanels[slot] = controller
            controller.show(
                cascadeIndex: 0,
                anchorBelow: anchorRect,
                anchorScreen: screen,
                activateForStatusPanel: true
            )
            return
        }
        if let window = host.systemWindow(panelID) {
            let visible = (screen ?? window.screen ?? NSScreen.main ?? NSScreen.screens.first)?.visibleFrame
                ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
            let frame = anchoredFrame(size: window.frame.size, anchorRect: anchorRect, visibleFrame: visible)
            window.setFrame(frame, display: false)
            NSApplication.shared.activate()
            window.makeKeyAndOrderFront(nil)
            return
        }
        pendingAnchor = (windowID: panelID, rect: anchorRect)
        open(panelID)
    }

    static func applyPendingAnchorIfNeeded(to window: NSWindow, kindID: String) {
        guard let pending = pendingAnchor, pending.windowID == kindID else { return }
        pendingAnchor = nil
        let screen = screenForAnchor(pending.rect, fallbackWindow: window)
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let frame = anchoredFrame(size: window.frame.size, anchorRect: pending.rect, visibleFrame: visible)
        window.setFrame(frame, display: false)
    }

    /// What `StatusItem(shown:)` says now, for the scene.
    static func follow(_ now: Bool) -> SwiftUI.Binding<Bool> {
        shown = now
        quits = !now
        return .constant(now)
    }
    /// `StatusItem(image:)`: the picture the build drew from the SVG at one
    /// and two pixels per point, which the menu bar tints as a template.
    static let picture: NSImage = {
        let image = NSImage(named: "BernStatusIcon") ?? NSImage(size: NSSize(width: 18, height: 18))
        image.size = NSSize(width: 18, height: 18)
        image.isTemplate = true
        return image
    }()
    /// Opened at login: the windows the launch opens close as they appear,
    /// until the user opens one.
    static var hidingAtLaunch = false
    /// Whether at least one regular Dock-visible window has attached during
    /// this launch. Prevents demoting a normal launch to `.accessory` before
    /// the initial primary window finishes mounting.
    private static var hasObservedDockWindow = false

    private static var expectsInitialDockWindow: Bool {
        let primaryID = BernHost.shared.primary
        guard !primaryID.isEmpty else { return false }
        if let panelID = panelWindowID, primaryID == panelID { return false }
        guard let kind = BernHost.shared.kinds.first(where: { $0.id == primaryID }) else { return true }
        return !kind.skipTaskbar && !kind.isAttached
    }

    /// The Dock icon follows whether any regular window is open.
    static func windowsChanged(anyOpen: Bool) {
        if anyOpen {
            hasObservedDockWindow = true
        }
        guard shown else { return }
        // On a normal launch whose primary window is Dock-visible, keep the
        // initial `.regular` policy until that window has mounted and later
        // closed. Rapid `.regular -> .accessory -> .regular` transitions during
        // startup leave macOS Dock with a blank tile and only its running dot.
        if !anyOpen && !hidingAtLaunch && !hasObservedDockWindow && expectsInitialDockWindow {
            return
        }
        let policy: NSApplication.ActivationPolicy = anyOpen && !hidingAtLaunch ? .regular : .accessory
        if NSApplication.shared.activationPolicy() != policy {
            NSApplication.shared.setActivationPolicy(policy)
            if policy == .regular {
                NSApplication.shared.dockTile.display()
            }
        }
    }

    /// The system opened the application at login (“Open at Login”): only
    /// the menu bar item shows.
    static func launched() {
        didFinishLaunching = true
        if shown, let event = NSAppleEventManager.shared().currentAppleEvent,
           event.eventID == AEEventID(kAEOpenApplication),
           event.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue == OSType(keyAELaunchedAsLogInItem)
        {
            hidingAtLaunch = true
            for context in BernHost.shared.windows.values { context.nsWindow?.close() }
            windowsChanged(anyOpen: false)
        }
        nativeController?.start()
    }

    /// A window the launch opened while hiding closes once it appears.
    static func appeared(_ window: NSWindow) {
        guard hidingAtLaunch else { return }
        DispatchQueue.main.async { window.close() }
    }

    /// The user opens a window: the launch is over.
    static func open(_ kindID: String) {
        hidingAtLaunch = false
        let isDockWindow: Bool = {
            if let panelID = panelWindowID, kindID == panelID { return false }
            guard let kind = BernHost.shared.kinds.first(where: { $0.id == kindID }) else { return true }
            return !kind.skipTaskbar && !kind.isAttached
        }()
        if isDockWindow {
            windowsChanged(anyOpen: true)
        }
        BernHost.shared.open(kindID)
    }
}

/// “Open at Login”: the application as the login item of `SMAppService`.
/// One the user turned off in System Settings needs their approval there,
/// which turning it on opens.
@MainActor
enum BernLoginItem {
    static var isOn: Bool { BernLoginItemState.shared.on }

    static func set(_ on: Bool) {
        do {
            if on {
                try SMAppService.mainApp.register()
            } else {
                try SMAppService.mainApp.unregister()
            }
        } catch {
            NSLog("Bern: “Open at Login” cannot change: %@", error.localizedDescription)
            bernLog(3, "bern.swiftui", "Open at Login cannot change: \(error.localizedDescription)")
        }
        BernLoginItemState.shared.refresh()
        if on && SMAppService.mainApp.status == .requiresApproval {
            SMAppService.openSystemSettingsLoginItems()
        }
    }
}

/// Whether the login item is on, as last read. The service answers over
/// XPC, too slowly to ask on every view update (a settings window with
/// the switch took tens of milliseconds more for each), so it is read at
/// launch, when the application becomes active, when a toggle appears and
/// after each change.
@MainActor
@Observable
final class BernLoginItemState {
    static let shared = BernLoginItemState()
    private(set) var on = SMAppService.mainApp.status == .enabled
    @ObservationIgnored private var observer: NSObjectProtocol?

    private init() {
        observer = NotificationCenter.default.addObserver(
            forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { BernLoginItemState.shared.refresh() }
        }
    }

    func refresh() {
        let now = SMAppService.mainApp.status == .enabled
        if now != on { on = now }
    }
}

/// “Open at Login” in the menu of the `StatusItem`, and
/// `Switch(login_item: true)` with the application's own label.
struct BernLoginItemToggle: View {
    var label = BernText.string("bern.app.open_at_login")

    var body: some View {
        let on = BernLoginItemState.shared.on
        SwiftUI.Toggle(label, isOn: Binding(get: { on }, set: { BernLoginItem.set($0) }))
            // System Settings or the other toggle may have changed it.
            .onAppear { BernLoginItemState.shared.refresh() }
    }
}

// MARK: - Platform state

/// What a window instance keeps about its NSWindow.
@MainActor
final class BernWindowPlatform {
    struct ResizeLimits: Equatable {
        var minWidth: CGFloat? = nil
        var minHeight: CGFloat? = nil
        var maxWidth: CGFloat? = nil
        var maxHeight: CGFloat? = nil
        var resizable: BernWindowResizable = .both

        var needsDelegate: Bool {
            resizable != .both || minWidth != nil || minHeight != nil || maxWidth != nil || maxHeight != nil
        }

        func clamp(_ proposed: NSSize, current: NSSize) -> NSSize {
            func clampAxis(_ value: CGFloat, min minV: CGFloat?, max maxV: CGFloat?) -> CGFloat {
                var out = value
                if let minV { out = max(out, minV) }
                if let maxV { out = min(out, maxV) }
                return max(1, out)
            }
            switch resizable {
            case .none:
                return current
            case .horizontal:
                return NSSize(
                    width: clampAxis(proposed.width, min: minWidth, max: maxWidth),
                    height: current.height
                )
            case .vertical:
                return NSSize(
                    width: current.width,
                    height: clampAxis(proposed.height, min: minHeight, max: maxHeight)
                )
            case .both:
                return NSSize(
                    width: clampAxis(proposed.width, min: minWidth, max: maxWidth),
                    height: clampAxis(proposed.height, min: minHeight, max: maxHeight)
                )
            }
        }
    }

    weak var nsWindow: NSWindow?
    var closeGuard: BernCloseGuard?
    var observers: [NSObjectProtocol] = []
    var visibility: NSKeyValueObservation?
    let toolbarBackdrop = BernFullScreenToolbarBackdrop()
    /// The frame `window.maximize` left, for `window.restore`.
    var restoreFrame: NSRect?
    /// Whether the pointer is currently hidden for an idle, immersive window.
    var pointerHidden = false
    /// Resize axes and bounds enforced by the window delegate and AppKit min/max sizes.
    var resizeLimits = ResizeLimits()
    /// Seconds to wait after pointer exit before clearing `window.hovered`.
    var hoverLeaveDelay: Double = 0
    /// Whether this window persists `(x, topY, width)` in `UserDefaults`.
    var persistFrameEnabled = false
    /// True once initial persisted-frame restoration has run for this window instance.
    var frameRestored = false
    /// Last applied content height for `dynamic_height`.
    var appliedDynamicHeight: CGFloat? = nil
    /// Generation counter for overlapping animated dynamic-height transitions.
    var heightAnimationToken: Int = 0
    /// Debounce timer for saving moved frames to `UserDefaults`.
    var persistTimer: Timer? = nil
    /// Called once when `found(_:)` attaches an `NSWindow`.
    var onWindowFound: (@MainActor (NSWindow) -> Void)? = nil
    /// Attached child strip panels anchored to this host window.
    var attachedPanels: [BernAttachedPanelController] = []
    /// Non-nil when this window is hosted by a standalone `BernFloatingPanelController`.
    weak var floatingPanel: BernFloatingPanelController? = nil
    /// Whether `snap_to_edges` is currently active for this window.
    var snapToEdgesEnabled = false
    /// True while a `BernWindowDragAreaView` manual drag loop owns window movement.
    var isManualDragging = false
    /// Re-entrancy guard while applying an edge-snapped window origin.
    private var isSnappingToEdges = false
    /// Settle timer ensuring native background/performDrag moves snap cleanly on release.
    private var snapSettleTimer: Timer? = nil
    /// Remaining poll attempts before timing out a stuck settle timer (~30s at 60ms).
    private var snapSettleAttempts = 0
    /// One-shot mouse-up monitor catching the release of a native background drag.
    private var snapMouseUpMonitor: Any? = nil

    static func context(for window: NSWindow) -> BernWindowContext? {
        BernHost.shared.windows.values.first(where: { $0.platform.nsWindow === window })
    }

    static func screen(for frame: NSRect, fallback: NSWindow?) -> NSScreen? {
        let center = NSPoint(x: frame.midX, y: frame.midY)
        if let containing = NSScreen.screens.first(where: { $0.frame.contains(center) }) {
            return containing
        }
        var bestScreen: NSScreen? = nil
        var bestArea: CGFloat = 0
        for candidate in NSScreen.screens {
            let intersection = candidate.frame.intersection(frame)
            if !intersection.isNull {
                let area = intersection.width * intersection.height
                if area > bestArea {
                    bestArea = area
                    bestScreen = candidate
                }
            }
        }
        return bestScreen ?? fallback?.screen ?? NSScreen.main
    }

    static func snappedOrigin(
        for frame: NSRect,
        window: NSWindow? = nil,
        threshold: CGFloat = 14
    ) -> NSPoint? {
        guard !NSEvent.modifierFlags.contains(.option) else { return nil }
        guard let screen = screen(for: frame, fallback: window) else { return nil }
        let visible = screen.visibleFrame
        let full = screen.frame

        func snapAxis(_ value: CGFloat, targets: [CGFloat]) -> CGFloat {
            var best = value
            var bestDist = threshold + 1
            for target in targets {
                let d = abs(value - target)
                if d < bestDist {
                    bestDist = d
                    best = target
                }
            }
            return best
        }

        let snappedX = snapAxis(frame.origin.x, targets: [
            visible.minX, full.minX, visible.maxX - frame.width, full.maxX - frame.width
        ])
        let snappedY = snapAxis(frame.origin.y, targets: [
            visible.minY, full.minY, visible.maxY - frame.height, full.maxY - frame.height
        ])
        if abs(snappedX - frame.origin.x) > 0.5 || abs(snappedY - frame.origin.y) > 0.5 {
            return NSPoint(x: snappedX, y: snappedY)
        }
        return nil
    }

    func canSnapWindow(_ window: NSWindow) -> Bool {
        snapToEdgesEnabled
            && !window.styleMask.contains(.titled)
            && !window.styleMask.contains(.fullScreen)
            && !window.inLiveResize
    }

    func cancelPendingEdgeSnap() {
        snapSettleTimer?.invalidate()
        snapSettleTimer = nil
        snapSettleAttempts = 0
        if let monitor = snapMouseUpMonitor {
            NSEvent.removeMonitor(monitor)
            snapMouseUpMonitor = nil
        }
    }

    func applyEdgeSnapNow(_ window: NSWindow, kindID: String? = nil) {
        guard !isSnappingToEdges, canSnapWindow(window) else { return }
        guard let target = Self.snappedOrigin(for: window.frame, window: window) else { return }
        isSnappingToEdges = true
        defer { isSnappingToEdges = false }
        window.setFrameOrigin(target)
        syncAttachedPanels()
        if let kindID {
            savePersistedFrameNow(window, kindID: kindID)
        }
    }

    private func scheduleSnapSettleCheck(for window: NSWindow, kindID: String) {
        snapSettleTimer?.invalidate()
        snapSettleTimer = Timer.scheduledTimer(withTimeInterval: 0.06, repeats: false) {
            [weak self, weak window] _ in
            MainActor.assumeIsolated {
                guard let self, let window, window.isVisible, self.canSnapWindow(window) else {
                    self?.cancelPendingEdgeSnap()
                    return
                }
                if (NSEvent.pressedMouseButtons & 1) == 0 {
                    self.cancelPendingEdgeSnap()
                    self.applyEdgeSnapNow(window, kindID: kindID)
                } else if self.snapSettleAttempts > 0 {
                    self.snapSettleAttempts -= 1
                    self.scheduleSnapSettleCheck(for: window, kindID: kindID)
                } else {
                    self.cancelPendingEdgeSnap()
                }
            }
        }
    }

    func noteWindowMovedForSnap(_ window: NSWindow, kindID: String) {
        guard !isSnappingToEdges, !isManualDragging, canSnapWindow(window) else { return }
        if (NSEvent.pressedMouseButtons & 1) != 0, snapMouseUpMonitor == nil {
            snapMouseUpMonitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseUp) {
                [weak self, weak window] event in
                DispatchQueue.main.async {
                    guard let self, let window else { return }
                    self.cancelPendingEdgeSnap()
                    self.applyEdgeSnapNow(window, kindID: kindID)
                }
                return event
            }
        }
        snapSettleAttempts = 500
        scheduleSnapSettleCheck(for: window, kindID: kindID)
    }

    static func finishEdgeSnap(for window: NSWindow) {
        guard let ctx = context(for: window) else { return }
        ctx.platform.cancelPendingEdgeSnap()
        ctx.platform.applyEdgeSnapNow(window, kindID: ctx.persistFrameID)
    }

    func syncAttachedPanels() {
        guard let window = nsWindow else { return }
        for panel in attachedPanels {
            panel.syncWithHost(window)
        }
    }

    func hideAttachedPanelsForHostClose() {
        for panel in attachedPanels {
            panel.hostWillClose()
        }
    }

    func teardownAttachedPanels() {
        let panels = attachedPanels
        attachedPanels.removeAll()
        for panel in panels {
            panel.teardown()
        }
    }

    /// Performs the system-configured macOS title bar double-click action
    /// (`NSGlobalDomain.AppleActionOnDoubleClick`: Maximize, Fill, Minimize, or None).
    static func performTitlebarDoubleClick(on window: NSWindow) {
        let mask = window.styleMask
        let isAuxiliary = BernHost.shared.windows.values
            .first(where: { $0.platform.nsWindow === window })
            .flatMap { ctx in BernHost.shared.kinds.first(where: { $0.id == ctx.kindID }) }
            .map { $0.isUtility || $0.isDialog } ?? false
        guard !mask.contains(.fullScreen),
              !mask.contains(.utilityWindow),
              !mask.contains(.nonactivatingPanel),
              !isAuxiliary
        else { return }
        let action = (UserDefaults.standard.persistentDomain(
            forName: UserDefaults.globalDomain
        )?["AppleActionOnDoubleClick"] as? String) ?? ""
        switch action {
        case "None":
            return
        case "Minimize":
            if mask.contains(.miniaturizable) {
                window.miniaturize(nil)
            }
        case "Fill":
            guard mask.contains(.resizable) else { return }
            let fillSelector = Selector(("_zoomFill:"))
            if window.responds(to: fillSelector) {
                _ = window.perform(fillSelector, with: nil)
            } else {
                window.zoom(nil)
            }
        default:
            if mask.contains(.resizable) {
                window.zoom(nil)
            }
        }
    }

    static func frameDefaultsKey(windowID: String, bundleID: String? = Bundle.main.bundleIdentifier) -> String {
        let bundle = (bundleID?.isEmpty == false ? bundleID! : "app")
        return "BernWindowFrame.\(bundle).\(windowID)"
    }

    /// Compute a frame clamped to `visible` while preserving top edge `savedTopY` and desired `height`.
    static func clampedRestoredFrame(
        savedX: CGFloat,
        savedTopY: CGFloat,
        savedWidth: CGFloat,
        targetHeight: CGFloat,
        minWidth: CGFloat?,
        maxWidth: CGFloat?,
        visible: NSRect
    ) -> NSRect {
        var width = savedWidth
        if let minWidth { width = max(width, minWidth) }
        if let maxWidth { width = min(width, maxWidth) }
        width = min(max(1, width), max(1, visible.width))
        let height = min(max(1, targetHeight), max(1, visible.height))
        let x = min(max(savedX, visible.minX), max(visible.minX, visible.maxX - width))
        let y = min(max(savedTopY - height, visible.minY), max(visible.minY, visible.maxY - height))
        return NSRect(x: x, y: y, width: width, height: height)
    }

    /// Compute a new frame with height `newHeight` while keeping `frame.maxY` (the screen top edge) fixed.
    static func topAnchoredFrame(from current: NSRect, newHeight: CGFloat) -> NSRect {
        let h = max(1, newHeight)
        return NSRect(x: current.origin.x, y: current.maxY - h, width: current.width, height: h)
    }

    func schedulePersistFrame(_ window: NSWindow, kindID: String) {
        guard persistFrameEnabled, frameRestored, !window.inLiveResize else { return }
        persistTimer?.invalidate()
        persistTimer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: false) { [weak self, weak window] _ in
            MainActor.assumeIsolated {
                guard let self, let window else { return }
                self.savePersistedFrameNow(window, kindID: kindID)
            }
        }
    }

    func savePersistedFrameNow(_ window: NSWindow, kindID: String) {
        persistTimer?.invalidate()
        persistTimer = nil
        guard persistFrameEnabled, frameRestored else { return }
        guard !window.styleMask.contains(.fullScreen), !window.isMiniaturized else { return }
        let frame = window.frame
        guard frame.width > 0, frame.height > 0 else { return }
        let payload: [String: Double] = [
            "x": Double(frame.origin.x),
            "y": Double(frame.maxY),
            "width": Double(frame.width),
            "height": Double(frame.height),
        ]
        UserDefaults.standard.set(payload, forKey: Self.frameDefaultsKey(windowID: kindID))
    }

    func restorePersistedFrameIfNeeded(
        on window: NSWindow,
        kindID: String,
        targetFrameHeight: CGFloat,
        allowsPersistedHeight: Bool = false
    ) -> Bool {
        guard persistFrameEnabled, !frameRestored else { return false }
        frameRestored = true
        let key = Self.frameDefaultsKey(windowID: kindID)
        guard let saved = UserDefaults.standard.dictionary(forKey: key),
              let savedX = saved["x"] as? Double,
              let savedTopY = saved["y"] as? Double,
              let savedWidth = saved["width"] as? Double,
              savedX.isFinite, savedTopY.isFinite, savedWidth.isFinite, savedWidth > 0
        else { return false }
        var resolvedHeight = targetFrameHeight
        if allowsPersistedHeight,
           let savedHeight = saved["height"] as? Double,
           savedHeight.isFinite, savedHeight > 0
        {
            var clampedH = CGFloat(savedHeight)
            if let minH = resizeLimits.minHeight { clampedH = max(clampedH, minH) }
            if let maxH = resizeLimits.maxHeight { clampedH = min(clampedH, maxH) }
            resolvedHeight = max(1, clampedH)
        }
        let probe = NSPoint(x: savedX + savedWidth / 2, y: savedTopY)
        let screen = NSScreen.screens.first(where: { $0.frame.contains(probe) })
            ?? window.screen
            ?? NSScreen.main
            ?? NSScreen.screens.first
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let frame = Self.clampedRestoredFrame(
            savedX: CGFloat(savedX),
            savedTopY: CGFloat(savedTopY),
            savedWidth: CGFloat(savedWidth),
            targetHeight: resolvedHeight,
            minWidth: resizeLimits.minWidth,
            maxWidth: resizeLimits.maxWidth,
            visible: visible
        )
        window.minSize = NSSize(width: 1, height: 1)
        window.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        window.contentMinSize = NSSize(width: 1, height: 1)
        window.contentMaxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)
        window.setFrame(frame, display: true, animate: false)
        return true
    }

    func applySizeLimits(to window: NSWindow, lockedHeight: CGFloat? = nil) {
        let minW = max(1, resizeLimits.minWidth ?? 1)
        let maxW = max(minW, resizeLimits.maxWidth ?? CGFloat.greatestFiniteMagnitude)
        let minH = max(1, resizeLimits.minHeight ?? 1)
        let maxH = max(minH, resizeLimits.maxHeight ?? CGFloat.greatestFiniteMagnitude)
        switch resizeLimits.resizable {
        case .none:
            if window.styleMask.contains(.resizable) { window.styleMask.remove(.resizable) }
            let h = max(1, lockedHeight ?? window.frame.height)
            let w = max(1, window.frame.width)
            let size = NSSize(width: w, height: h)
            let contentSize = window.contentRect(forFrameRect: NSRect(origin: .zero, size: size)).size
            window.minSize = size
            window.maxSize = size
            window.contentMinSize = contentSize
            window.contentMaxSize = contentSize
        case .horizontal:
            if !window.styleMask.contains(.resizable) { window.styleMask.insert(.resizable) }
            let h = max(1, lockedHeight ?? window.frame.height)
            let ch = max(1, window.contentRect(forFrameRect: NSRect(x: 0, y: 0, width: max(1, window.frame.width), height: h)).height)
            window.minSize = NSSize(width: minW, height: h)
            window.maxSize = NSSize(width: maxW, height: h)
            window.contentMinSize = NSSize(width: minW, height: ch)
            window.contentMaxSize = NSSize(width: maxW, height: ch)
        case .vertical:
            if !window.styleMask.contains(.resizable) { window.styleMask.insert(.resizable) }
            let w = max(1, window.frame.width)
            let cw = max(1, window.contentRect(forFrameRect: NSRect(x: 0, y: 0, width: w, height: max(1, window.frame.height))).width)
            window.minSize = NSSize(width: w, height: minH)
            window.maxSize = NSSize(width: w, height: maxH)
            window.contentMinSize = NSSize(width: cw, height: minH)
            window.contentMaxSize = NSSize(width: cw, height: maxH)
        case .both:
            if resizeLimits.minWidth != nil || resizeLimits.minHeight != nil
                || resizeLimits.maxWidth != nil || resizeLimits.maxHeight != nil
            {
                if !window.styleMask.contains(.resizable) { window.styleMask.insert(.resizable) }
                window.minSize = NSSize(width: minW, height: minH)
                window.maxSize = NSSize(width: maxW, height: maxH)
                window.contentMinSize = NSSize(width: minW, height: minH)
                window.contentMaxSize = NSSize(width: maxW, height: maxH)
            }
        }
    }

    func applyDynamicHeight(_ contentHeight: Double, to window: NSWindow, animate: Bool) {
        guard contentHeight.isFinite else { return }
        var clamped = CGFloat(contentHeight)
        if let minH = resizeLimits.minHeight { clamped = max(clamped, minH) }
        if let maxH = resizeLimits.maxHeight { clamped = min(clamped, maxH) }
        clamped = max(1, clamped)
        let targetFrameHeight = max(
            1,
            window.frameRect(
                forContentRect: NSRect(x: 0, y: 0, width: max(1, window.frame.width), height: clamped)
            ).height
        )
        let oldFrame = window.frame
        if let applied = appliedDynamicHeight, abs(applied - clamped) < 0.5, abs(oldFrame.height - targetFrameHeight) < 0.5 {
            applySizeLimits(to: window, lockedHeight: targetFrameHeight)
            return
        }
        appliedDynamicHeight = clamped
        let newFrame = Self.topAnchoredFrame(from: oldFrame, newHeight: targetFrameHeight)
        heightAnimationToken &+= 1
        let token = heightAnimationToken
        let lowH = min(oldFrame.height, targetFrameHeight)
        let highH = max(oldFrame.height, targetFrameHeight)
        let lowCH = max(1, window.contentRect(forFrameRect: NSRect(x: 0, y: 0, width: max(1, oldFrame.width), height: lowH)).height)
        let highCH = max(lowCH, window.contentRect(forFrameRect: NSRect(x: 0, y: 0, width: max(1, oldFrame.width), height: highH)).height)
        let minW = max(1, resizeLimits.minWidth ?? 1)
        let maxW = max(minW, resizeLimits.maxWidth ?? CGFloat.greatestFiniteMagnitude)
        window.minSize = NSSize(width: minW, height: lowH)
        window.maxSize = NSSize(width: maxW, height: highH)
        window.contentMinSize = NSSize(width: minW, height: lowCH)
        window.contentMaxSize = NSSize(width: maxW, height: highCH)
        if animate {
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.18
                ctx.timingFunction = CAMediaTimingFunction(name: .easeOut)
                window.animator().setFrame(newFrame, display: true)
            }, completionHandler: {
                MainActor.assumeIsolated { [weak self, weak window] in
                    guard let self, let window, self.heightAnimationToken == token else { return }
                    self.applySizeLimits(to: window, lockedHeight: targetFrameHeight)
                    self.syncAttachedPanels()
                }
            })
        } else {
            window.setFrame(newFrame, display: true, animate: false)
            applySizeLimits(to: window, lockedHeight: targetFrameHeight)
            syncAttachedPanels()
        }
    }
}

/// SwiftUI's window actions, which the host opens windows with, and the
/// dialog windows shown as sheets over the primary window, bottom first.
@MainActor
@Observable
final class BernHostPlatform {
    @ObservationIgnored var openWindow: OpenWindowAction?
    @ObservationIgnored var openSettings: OpenSettingsAction?
    @ObservationIgnored var panelFactories: [String: @MainActor (String) -> BernFloatingPanelController] = [:]
    @ObservationIgnored var floatingPanels: [String: BernFloatingPanelController] = [:]
    @ObservationIgnored var quitPending = false
    @ObservationIgnored var quitAdvancing = false
    var dialogs: [String] = []
}

extension BernWindowContext {
    var nsWindow: NSWindow? { platform.nsWindow }

    /// Before its first layout a window's size is not known here: SwiftUI
    /// may restore its frame rather than use the declared size. Layouts
    /// take the widest size until it is measured.
    var unmeasuredSize: CGSize { CGSize(width: CGFloat.infinity, height: CGFloat.infinity) }

    func found(_ window: NSWindow?) {
        guard !isAttached, let window, window !== platform.nsWindow else { return }
        platform.nsWindow = window
        BernStatusArea.appeared(window)
        BernStatusArea.applyPendingAnchorIfNeeded(to: window, kindID: kindID)
        if platform.floatingPanel == nil,
           let kind = BernHost.shared.kinds.first(where: { $0.id == kindID }), kind.isUtility
        {
            window.level = .floating
            window.collectionBehavior.insert([.canJoinAllSpaces, .fullScreenAuxiliary])
            window.hidesOnDeactivate = false
            window.isMovableByWindowBackground = true
            window.standardWindowButton(.miniaturizeButton)?.isHidden = true
            window.standardWindowButton(.zoomButton)?.isHidden = true
            if let overlay = kind.overlay {
                BernHost.shared.placeBesideOverlay(window, overlay: overlay)
                window.orderFrontRegardless()
            }
        }
        ensureWindowDelegate(on: window)
        observe(window)
        platform.onWindowFound?(window)
        reportFacts()
    }

    /// Whatever the user or the system does to the window is reported as a
    /// fact, never turned into a command. A live resize is reported once
    /// it ends.
    private func observe(_ window: NSWindow) {
        for observer in platform.observers { NotificationCenter.default.removeObserver(observer) }
        let names: [Notification.Name] = [
            NSWindow.didMiniaturizeNotification, NSWindow.didDeminiaturizeNotification,
            NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification,
            NSWindow.didBecomeKeyNotification, NSWindow.didResignKeyNotification,
            NSWindow.didMoveNotification, NSWindow.didResizeNotification,
            NSWindow.didEndLiveResizeNotification, NSWindow.didChangeOcclusionStateNotification,
            NSWindow.willCloseNotification,
        ]
        platform.observers = names.map { name in
            NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) {
                [weak self, weak window] _ in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    switch name {
                    case NSWindow.didMoveNotification:
                        if let window {
                            self.platform.noteWindowMovedForSnap(window, kindID: self.persistFrameID)
                        }
                        self.platform.syncAttachedPanels()
                        if let window { self.platform.schedulePersistFrame(window, kindID: self.persistFrameID) }
                        self.reportFacts()
                    case NSWindow.didResizeNotification:
                        self.platform.syncAttachedPanels()
                        self.reportFacts()
                    case NSWindow.didEndLiveResizeNotification:
                        self.platform.syncAttachedPanels()
                        if let window { self.platform.savePersistedFrameNow(window, kindID: self.persistFrameID) }
                        self.reportFacts()
                    case NSWindow.willCloseNotification:
                        self.platform.cancelPendingEdgeSnap()
                        if let window { self.platform.savePersistedFrameNow(window, kindID: self.persistFrameID) }
                        self.platform.hideAttachedPanelsForHostClose()
                        self.setHovered(false)
                        BernHost.shared.windowClosed(self)
                    case NSWindow.didBecomeKeyNotification:
                        if let window, window.isVisible, !self.isAttached,
                           BernHost.shared.windows[self.instanceSlot] !== self
                        {
                            BernHost.shared.attach(self)
                            self.platform.onWindowFound?(window)
                            self.platform.syncAttachedPanels()
                        }
                        self.reportFacts()
                    default:
                        self.reportFacts()
                    }
                }
            }
        }
        // Ordering a window on or off screen posts none of the above.
        platform.visibility = window.observe(\.isVisible) { [weak self, weak window] _, _ in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let self else { return }
                    if !(window?.isVisible ?? false) {
                        self.platform.cancelPendingEdgeSnap()
                    }
                    if let window, window.isVisible, !self.isAttached,
                       BernHost.shared.windows[self.instanceSlot] !== self
                    {
                        BernHost.shared.attach(self)
                        self.platform.onWindowFound?(window)
                        self.platform.syncAttachedPanels()
                    }
                    self.reportFacts()
                }
            }
        }
    }

    func reportFacts() {
        guard let window = platform.nsWindow, generation > 0, !window.inLiveResize else { return }
        fullscreen = window.styleMask.contains(.fullScreen)
        BernHost.shared.reportFacts(self, window)
    }

    /// Windows with a close check route the system close button and
    /// File > Close through the close protocol before anything closes.
    func closeCheckChanged() {
        guard let window = platform.nsWindow else { return }
        ensureWindowDelegate(on: window)
    }

    func ensureWindowDelegate(on window: NSWindow) {
        let needs = closeCheck != nil || platform.resizeLimits.needsDelegate
        guard needs, platform.closeGuard?.window !== window else { return }
        let guardian = BernCloseGuard(window: window, context: self)
        platform.closeGuard = guardian
        window.delegate = guardian
    }
}

// MARK: - Windows

extension BernHost {
    func platformWillStart() {
        // `initial: open` windows open when the session starts. Restoring a
        // previous session's closed windows would contradict that, so window
        // open/closed state is not restored; frames are still remembered.
        UserDefaults.standard.register(defaults: [
            "ApplePersistenceIgnoreState": true,
            "NSQuitAlwaysKeepsWindows": false,
        ])
        BernFocusAppearance.install()
    }

    func platformDidStart() {
        // Hiding the app hides every window without minimizing it.
        for name in [NSApplication.didHideNotification, NSApplication.didUnhideNotification] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated {
                    for context in BernHost.shared.windows.values { context.reportFacts() }
                }
            }
        }
    }

    /// Bring a window forward; AppKit can always do that.
    func activate(_ context: BernWindowContext) throws {
        open(context.kindID, key: context.key)
    }

    /// Every window can be asked to close.
    func checkClosable(_ context: BernWindowContext) throws {}

    func registerActions(openWindow: OpenWindowAction, openSettings: OpenSettingsAction) {
        platform.openWindow = openWindow
        platform.openSettings = openSettings
    }

    func registerPanel(
        id kindID: String,
        factory: @escaping @MainActor (String) -> BernFloatingPanelController
    ) {
        platform.panelFactories[kindID] = factory
    }

    func releaseFloatingPanel(for context: BernWindowContext) {
        let slot = context.instanceSlot
        guard let controller = platform.floatingPanels[slot],
              controller.context === context
        else { return }
        platform.floatingPanels.removeValue(forKey: slot)
        controller.cleanupAfterClose()
    }

    /// Open a window kind, or bring its instance forward.
    func open(_ kindID: String, key: String = "") {
        guard let kind = kinds.first(where: { $0.id == kindID }), !kind.isAttached else { return }
        if BernStatusArea.panelWindowID == kindID {
            BernStatusArea.openStatusPanel(kindID)
            return
        }
        if let panelID = BernStatusArea.panelWindowID, panelID != kindID {
            BernStatusArea.closePanelIfVisible(panelID)
        }
        if let factory = platform.panelFactories[kindID] {
            let resolvedKey = kind.isMulti ? key : ""
            let slot = Self.instanceSlot(kindID, key: resolvedKey)
            if let existing = platform.floatingPanels[slot] {
                existing.bringToFront()
                return
            }
            let cascadeIndex = platform.floatingPanels.values.filter { $0.spec.kindID == kindID }.count
            let controller = factory(resolvedKey)
            platform.floatingPanels[slot] = controller
            controller.show(cascadeIndex: cascadeIndex)
            return
        }
        if !kind.skipTaskbar && !kind.isAttached && BernStatusArea.shown {
            BernStatusArea.windowsChanged(anyOpen: true)
        }
        if kind.isDialog {
            if !platform.dialogs.contains(kindID) { platform.dialogs.append(kindID) }
        } else if kind.isSettings {
            platform.openSettings?()
        } else {
            let slot = Self.instanceSlot(kindID, key: key)
            if kind.isUtility, let existing = windows[slot]?.nsWindow {
                existing.orderFrontRegardless()
                return
            }
            platform.openWindow?(id: kindID)
        }
        if !kind.isUtility {
            NSApplication.shared.activate()
        }
    }

    func placeBesideOverlay(_ window: NSWindow, overlay: String) {
        var ox = 0.0, oy = 0.0, ow = 0.0, oh = 0.0
        let ok = overlay.utf8CString.withUnsafeBufferPointer { buf in
            let len = max(0, buf.count - 1)
            return buf.baseAddress.map { ptr in
                ptr.withMemoryRebound(to: UInt8.self, capacity: len) { bytes in
                    bern_overlay_rect(bytes, len, &ox, &oy, &ow, &oh) != 0
                }
            } ?? false
        }
        guard ok else { return }
        let owner = NSRect(x: ox, y: oy, width: ow, height: oh)
        let screen = NSScreen.screens.first(where: { $0.frame.intersects(owner) }) ?? NSScreen.main
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let size = window.frame.size
        let gap: CGFloat = 8
        let maxX = max(visible.minX, visible.maxX - size.width)
        let maxY = max(visible.minY, visible.maxY - size.height)
        let clampX: (CGFloat) -> CGFloat = { min(max($0, visible.minX), maxX) }
        let clampY: (CGFloat) -> CGFloat = { min(max($0, visible.minY), maxY) }
        let centerX = clampX(owner.midX - size.width / 2)
        let centerY = clampY(owner.midY - size.height / 2)
        let origin: NSPoint
        if owner.maxX + gap + size.width <= visible.maxX {
            origin = NSPoint(x: owner.maxX + gap, y: centerY)
        } else if owner.minX - gap - size.width >= visible.minX {
            origin = NSPoint(x: owner.minX - gap - size.width, y: centerY)
        } else if owner.maxY + gap + size.height <= visible.maxY {
            origin = NSPoint(x: centerX, y: owner.maxY + gap)
        } else if owner.minY - gap - size.height >= visible.minY {
            origin = NSPoint(x: centerX, y: owner.minY - gap - size.height)
        } else {
            let candidates = [
                NSPoint(x: clampX(owner.maxX + gap), y: centerY),
                NSPoint(x: clampX(owner.minX - gap - size.width), y: centerY),
                NSPoint(x: centerX, y: clampY(owner.maxY + gap)),
                NSPoint(x: centerX, y: clampY(owner.minY - gap - size.height)),
            ]
            origin = candidates.min { a, b in
                let areaA = NSRect(origin: a, size: size).intersection(owner)
                let areaB = NSRect(origin: b, size: size).intersection(owner)
                let scoreA = areaA.isNull ? 0 : areaA.width * areaA.height
                let scoreB = areaB.isNull ? 0 : areaB.width * areaB.height
                return scoreA < scoreB
            } ?? NSPoint(x: clampX(owner.maxX + gap), y: centerY)
        }
        window.setFrameOrigin(origin)
    }

    func syncOverlay(_ overlayID: String) {
        var ox = 0.0, oy = 0.0, ow = 0.0, oh = 0.0
        let active = overlayID.utf8CString.withUnsafeBufferPointer { buf in
            let len = max(0, buf.count - 1)
            return buf.baseAddress.map { ptr in
                ptr.withMemoryRebound(to: UInt8.self, capacity: len) { bytes in
                    bern_overlay_rect(bytes, len, &ox, &oy, &ow, &oh) != 0
                }
            } ?? false
        }
        guard !active else { return }
        for context in Array(windows.values) {
            guard let kind = kinds.first(where: { $0.id == context.kindID }), kind.overlay == overlayID else { continue }
            _ = try? requestClose(context)
        }
    }

    /// Reopen the primary window, as clicking the Dock icon does.
    func reopenPrimary() {
        guard !primary.isEmpty, windows[primary] == nil else { return }
        open(primary)
    }

    /// The system window showing a window kind, for development aids.
    func systemWindow(_ kindID: String, key: String = "") -> NSWindow? {
        let slot = Self.instanceSlot(kindID, key: key)
        return windows[slot]?.nsWindow ?? platform.floatingPanels[slot]?.window
    }

    // MARK: Window presentation

    /// Report what AppKit shows for a window: visibility, size state, the
    /// frame with a top-left origin on the main display, focus, and the
    /// window actions available now, as bits in `WindowAction` order.
    func reportFacts(_ context: BernWindowContext, _ window: NSWindow) {
        guard let handle else { return }
        let state = BernWindowState(window)
        let frame = BernWindowState.topLeft(window.frame)
        _ = bern_window_facts(
            handle, context.kind, context.generation, context.commandInFlight ? 0 : 1,
            state.visibility, state.size, frame.minX, frame.minY, frame.width, frame.height,
            window.isKeyWindow ? 1 : 0, state.actions)
    }

    private func nsWindow(_ context: BernWindowContext) throws -> NSWindow {
        guard let window = context.nsWindow else {
            throw BernCommandFailure(code: "target_unavailable", message: "`\(context.id)` has no system window yet")
        }
        return window
    }

    /// Run a window action and answer once AppKit reports that it is done:
    /// at once for synchronous changes, or when `name` is posted for
    /// animated ones. The facts it causes are reported before the answer.
    private func perform(
        _ context: BernWindowContext, request: UInt64, command: UInt32,
        until name: Notification.Name? = nil, _ action: () -> Void
    ) {
        context.commandInFlight = true
        let finish: @MainActor (BernCommandFailure?) -> Void = { [weak self] failure in
            context.reportFacts()
            context.commandInFlight = false
            if let failure {
                self?.fail(request, failure)
            } else {
                self?.complete(request, command: command) { _ in }
            }
        }
        guard let name, let window = context.nsWindow else {
            action()
            finish(nil)
            return
        }
        let wait = BernWait()
        wait.observer = NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { _ in
            MainActor.assumeIsolated { if wait.finish() { finish(nil) } }
        }
        action()
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) {
            MainActor.assumeIsolated {
                if wait.finish() {
                    finish(BernCommandFailure(
                        code: "ui_timeout",
                        message: "AppKit did not finish the window change in time; the outcome is unknown"))
                }
            }
        }
    }

    func minimize(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        let window = try nsWindow(context)
        guard BernWindowState(window).can(.minimize) else { throw unavailable(context, "minimize") }
        perform(context, request: request, command: command, until: NSWindow.didMiniaturizeNotification) {
            window.miniaturize(nil)
        }
    }

    /// Undo one step, the most recent first: minimized, full screen, zoomed.
    func restore(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        let window = try nsWindow(context)
        if window.isMiniaturized {
            perform(context, request: request, command: command, until: NSWindow.didDeminiaturizeNotification) {
                window.deminiaturize(nil)
            }
        } else if window.styleMask.contains(.fullScreen) {
            perform(context, request: request, command: command, until: NSWindow.didExitFullScreenNotification) {
                window.toggleFullScreen(nil)
            }
        } else if BernWindowState(window).size == 1 {
            // An animated zoom returns once the animation is done. AppKit
            // has nothing to return to for a window that opened zoomed;
            // it then gets the frame maximize left or its declared size.
            let fallback = context.platform.restoreFrame ?? defaultFrame(context, window)
            context.platform.restoreFrame = nil
            perform(context, request: request, command: command) {
                window.zoom(nil)
                if window.isZoomed { window.setFrame(fallback, display: true, animate: true) }
            }
        } else {
            throw unavailable(context, "restore")
        }
    }

    func maximize(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        let window = try nsWindow(context)
        guard BernWindowState(window).can(.maximize) else { throw unavailable(context, "maximize") }
        context.platform.restoreFrame = window.frame
        perform(context, request: request, command: command) { window.zoom(nil) }
    }

    /// The declared size centred on the window's display, within its limits;
    /// two thirds of the display without a declaration.
    private func defaultFrame(_ context: BernWindowContext, _ window: NSWindow) -> NSRect {
        let visible = (window.screen ?? NSScreen.main)?.visibleFrame ?? window.frame
        let declared = kinds.first { $0.id == context.kindID }?.defaultSize.map {
            window.frameRect(forContentRect: NSRect(origin: .zero, size: $0)).size
        }
        let (minimum, maximum) = BernWindowState.limits(window)
        let wanted = declared ?? NSSize(width: visible.width * 2 / 3, height: visible.height * 2 / 3)
        let size = NSSize(
            width: min(max(wanted.width, minimum.width), maximum.width, visible.width),
            height: min(max(wanted.height, minimum.height), maximum.height, visible.height))
        return NSRect(
            x: visible.midX - size.width / 2, y: visible.midY - size.height / 2, width: size.width,
            height: size.height)
    }

    /// Move the top-left corner to `x, y`, keeping the title bar on a display.
    func move(_ context: BernWindowContext, x: Double, y: Double, request: UInt64, command: UInt32) throws {
        let window = try nsWindow(context)
        guard BernWindowState(window).can(.move) else { throw unavailable(context, "move") }
        let frame = BernWindowState.fromTopLeft(x: x, y: y, size: window.frame.size)
        let titleBar = NSRect(x: frame.minX, y: frame.maxY - 28, width: frame.width, height: 28)
        guard NSScreen.screens.contains(where: {
            let visible = $0.visibleFrame.intersection(titleBar)
            return visible.width >= 40 && visible.height >= 1
        }) else {
            throw BernCommandFailure(
                code: "out_of_range", message: "at \(x), \(y) the title bar of `\(context.id)` would be off every display")
        }
        perform(context, request: request, command: command) { window.setFrame(frame, display: true) }
    }

    /// Resize keeping the top-left corner, within the window's own limits.
    func resize(
        _ context: BernWindowContext, width: Double, height: Double, request: UInt64, command: UInt32
    ) throws {
        let window = try nsWindow(context)
        guard BernWindowState(window).can(.resize) else { throw unavailable(context, "resize") }
        let (minimum, maximum) = BernWindowState.limits(window)
        guard width >= minimum.width, height >= minimum.height, width <= maximum.width, height <= maximum.height
        else {
            let limit = maximum.width < .greatestFiniteMagnitude / 2 ? " up to \(Int(maximum.width)) × \(Int(maximum.height))" : ""
            throw BernCommandFailure(
                code: "out_of_range",
                message: "`\(context.id)` needs at least \(Int(minimum.width.rounded(.up))) × \(Int(minimum.height.rounded(.up)))\(limit)")
        }
        var frame = window.frame
        frame.origin.y = frame.maxY - height
        frame.size = NSSize(width: width, height: height)
        perform(context, request: request, command: command) { window.setFrame(frame, display: true) }
    }

    func screenshot(_ context: BernWindowContext) throws -> BernScreenshotResult {
        let window = try nsWindow(context)
        let scale = max(window.backingScaleFactor, 1.0)
        // Prefer compositing the app's own window directly through CoreGraphics
        // so vibrancy, Liquid Glass sidebars, and Metal-backed layers appear
        // accurately without needing Screen Recording permission for other apps.
        typealias WindowImageFn = @convention(c) (
            CGRect, CGWindowListOption, CGWindowID, CGWindowImageOption
        ) -> Unmanaged<CGImage>?
        if window.windowNumber > 0,
           let sym = dlsym(dlopen(nil, RTLD_NOW), "CGWindowListCreateImage")
        {
            let capture = unsafeBitCast(sym, to: WindowImageFn.self)
            if let image = capture(
                .null,
                .optionIncludingWindow,
                CGWindowID(window.windowNumber),
                [.boundsIgnoreFraming, .bestResolution]
            )?.takeRetainedValue() {
                let rep = NSBitmapImageRep(cgImage: image)
                if let png = rep.representation(using: .png, properties: [:]) {
                    return BernScreenshotResult(
                        window: context.id,
                        width: Int64(image.width),
                        height: Int64(image.height),
                        scale: Double(scale),
                        data: png.base64EncodedString()
                    )
                }
            }
        }
        guard let rootView = window.contentView?.superview ?? window.contentView else {
            throw BernCommandFailure(code: "capture_failed", message: "`\(context.id)` has no view to capture")
        }
        rootView.layoutSubtreeIfNeeded()
        let bounds = rootView.bounds
        guard bounds.width > 0, bounds.height > 0,
              let rep = rootView.bitmapImageRepForCachingDisplay(in: bounds)
        else {
            throw BernCommandFailure(code: "capture_failed", message: "cannot allocate bitmap for `\(context.id)`")
        }
        rootView.cacheDisplay(in: bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else {
            throw BernCommandFailure(code: "capture_failed", message: "cannot encode PNG for `\(context.id)`")
        }
        return BernScreenshotResult(
            window: context.id,
            width: Int64(rep.pixelsWide),
            height: Int64(rep.pixelsHigh),
            scale: Double(scale),
            data: png.base64EncodedString()
        )
    }

    func finishClose(_ context: BernWindowContext) {
        context.allowsClose = true
        if let index = platform.dialogs.firstIndex(of: context.kindID) {
            // A dialog leaves with the dialogs it presented.
            platform.dialogs.removeSubrange(index...)
        } else if let panelController = context.platform.floatingPanel {
            panelController.close()
        } else if let window = context.nsWindow {
            window.close()
        } else {
            context.dismiss?()
        }
    }

    private func sortedQuitCandidates() -> [BernWindowContext] {
        windows.values.sorted { lhs, rhs in
            let lhsPrimary = lhs.kindID == primary && lhs.key.isEmpty
            let rhsPrimary = rhs.kindID == primary && rhs.key.isEmpty
            if lhsPrimary != rhsPrimary { return lhsPrimary }
            return lhs.instanceSlot < rhs.instanceSlot
        }
    }

    private func nextQuitConfirmationCandidate() -> BernWindowContext? {
        for candidate in sortedQuitCandidates() {
            if candidate.allowsClose { continue }
            if candidate.pendingClose != nil { return candidate }
            if let check = candidate.closeCheck, check.needsConfirmation() {
                return candidate
            }
        }
        return nil
    }

    /// Run `confirm_close` checks on open windows before terminating the app
    /// (for Cmd+Q, the application menu Quit item, Dock Quit, and status item Quit).
    func requestQuit() -> NSApplication.TerminateReply {
        if platform.quitPending {
            if let pending = sortedQuitCandidates().first(where: { $0.pendingClose != nil }) {
                NSApp.activate(ignoringOtherApps: true)
                try? activate(pending)
            }
            return .terminateLater
        }
        while let candidate = nextQuitConfirmationCandidate() {
            NSApp.activate(ignoringOtherApps: true)
            try? activate(candidate)
            if candidate.pendingClose != nil {
                platform.quitPending = true
                return .terminateLater
            }
            do {
                let result = try requestClose(candidate)
                if result.outcome == .confirmationRequired {
                    platform.quitPending = true
                    return .terminateLater
                }
            } catch let problem as BernCommandFailure {
                failure = BernFailure(window: candidate.id, code: problem.code, message: problem.message)
                return .terminateCancel
            } catch {
                return .terminateCancel
            }
        }
        return .terminateNow
    }

    func continueQuitIfPending() {
        guard platform.quitPending, !platform.quitAdvancing else { return }
        platform.quitAdvancing = true
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                self.advanceQuitAfterClose()
            }
        }
    }

    private func advanceQuitAfterClose() {
        defer { platform.quitAdvancing = false }
        guard platform.quitPending else { return }
        while let candidate = nextQuitConfirmationCandidate() {
            NSApp.activate(ignoringOtherApps: true)
            try? activate(candidate)
            if candidate.pendingClose != nil {
                return
            }
            do {
                let result = try requestClose(candidate)
                if result.outcome == .confirmationRequired {
                    return
                }
            } catch let problem as BernCommandFailure {
                failure = BernFailure(window: candidate.id, code: problem.code, message: problem.message)
                cancelQuitIfPending()
                return
            } catch {
                cancelQuitIfPending()
                return
            }
        }
        platform.quitPending = false
        NSApplication.shared.reply(toApplicationShouldTerminate: true)
    }

    func cancelQuitIfPending() {
        guard platform.quitPending else { return }
        platform.quitPending = false
        platform.quitAdvancing = false
        NSApplication.shared.reply(toApplicationShouldTerminate: false)
    }

    func quitWindowDetached() {
        guard platform.quitPending else { return }
        if !windows.values.contains(where: { $0.pendingClose != nil }) {
            continueQuitIfPending()
        }
    }
}

// MARK: - Dialogs

struct BernDialogItem: Identifiable {
    let id: String
}

/// Whether a tab with `display: icon` in `window` shows its symbol alone.
/// On macOS 27 a window's tab picker stands in its toolbar, which shows an
/// icon-only label's symbol; a dialog's sheet keeps the classic tab view,
/// which shows titles only, so the tab shows its title there. Earlier
/// systems, where the toolbar picker was not seen, show the title too.
@MainActor
func bernTabShowsIcon(_ window: BernWindowContext) -> Bool {
    guard #available(macOS 27.0, *) else { return false }
    return !(BernHost.shared.kinds.first { $0.id == window.kindID }?.isDialog ?? false)
}

/// The dialog window at `depth` as a sheet over the one below it, the
/// first over the primary window.
struct BernDialogs<Window: View>: ViewModifier {
    let depth: Int
    let window: (String) -> Window

    init(depth: Int, @ViewBuilder window: @escaping (String) -> Window) {
        self.depth = depth
        self.window = window
    }

    func body(content: Content) -> some View {
        let platform = BernHost.shared.platform
        content.sheet(
            item: Binding(
                get: { platform.dialogs.count > depth ? BernDialogItem(id: platform.dialogs[depth]) : nil },
                set: { item in
                    // The system dismissed it: the window is already gone.
                    if item == nil, platform.dialogs.count > depth {
                        platform.dialogs.removeSubrange(depth...)
                    }
                })
        ) { item in
            window(item.id)
                .environment(BernEngine.shared)
                .modifier(BernDialogs(depth: depth + 1, window: window))
        }
    }
}

// MARK: - Window presentation types

/// A window's AppKit state in the terms of the session catalog.
@MainActor
struct BernWindowState {
    /// `WindowAction` order of the session catalog.
    enum Action: UInt32 {
        case activate, close, minimize, restore, maximize, move, resize
    }

    let visibility: UInt8
    let size: UInt8
    let actions: UInt32

    init(_ window: NSWindow) {
        let mask = window.styleMask
        let minimized = window.isMiniaturized
        let fullScreen = mask.contains(.fullScreen)
        // A window that cannot be resized reports `isZoomed` when its fixed
        // frame equals its standard frame; only resizable windows zoom.
        let zoomed = !fullScreen && mask.contains(.resizable) && window.isZoomed
        visibility = minimized ? 1 : (window.isVisible && !NSApplication.shared.isHidden ? 0 : 2)
        size = fullScreen ? 2 : (zoomed ? 1 : 0)
        let normal = !minimized && !fullScreen
        let available: [(Action, Bool)] = [
            (.activate, true),
            (.close, mask.contains(.closable)),
            (.minimize, normal && mask.contains(.miniaturizable)),
            (.restore, minimized || fullScreen || zoomed),
            (.maximize, normal && !zoomed && mask.contains(.resizable)),
            (.move, normal),
            (.resize, normal && mask.contains(.resizable)),
        ]
        actions = available.reduce(0) { bits, entry in entry.1 ? bits | 1 << entry.0.rawValue : bits }
    }

    func can(_ action: Action) -> Bool { actions & 1 << action.rawValue != 0 }

    /// AppKit frames grow upwards from the main display's bottom-left
    /// corner; the catalog measures from its top-left corner, downwards.
    static func topLeft(_ frame: NSRect) -> NSRect {
        let top = NSScreen.screens.first?.frame.maxY ?? 0
        return NSRect(x: frame.minX, y: top - frame.maxY, width: frame.width, height: frame.height)
    }

    static func fromTopLeft(x: Double, y: Double, size: NSSize) -> NSRect {
        let top = NSScreen.screens.first?.frame.maxY ?? 0
        return NSRect(x: x, y: top - y - size.height, width: size.width, height: size.height)
    }

    /// Smallest and largest outer size: the window's frame limits combined
    /// with the content limits SwiftUI sets from the root view.
    static func limits(_ window: NSWindow) -> (NSSize, NSSize) {
        let contentMin = window.frameRect(forContentRect: NSRect(origin: .zero, size: window.contentMinSize)).size
        let contentMax = window.frameRect(forContentRect: NSRect(origin: .zero, size: window.contentMaxSize)).size
        let minimum = NSSize(
            width: max(window.minSize.width, contentMin.width, 1), height: max(window.minSize.height, contentMin.height, 1))
        let maximum = NSSize(
            width: min(window.maxSize.width, contentMax.width), height: min(window.maxSize.height, contentMax.height))
        return (minimum, maximum)
    }
}

/// Finishes a waiting window command once: by its notification or by the
/// timeout, whichever comes first.
@MainActor
final class BernWait {
    var observer: NSObjectProtocol?
    private var done = false

    func finish() -> Bool {
        guard !done else { return false }
        done = true
        if let observer { NotificationCenter.default.removeObserver(observer) }
        return true
    }
}

/// Stands in as the window's delegate so that a close the system asks for
/// first runs the close protocol. Every other delegate message goes to the
/// delegate SwiftUI installed.
@MainActor
final class BernCloseGuard: NSObject, NSWindowDelegate {
    // Read by the Objective-C runtime's forwarding, which is not isolated;
    // it is only set once, on the main thread.
    nonisolated(unsafe) private let original: (any NSWindowDelegate)?
    private(set) weak var window: NSWindow?
    private weak var context: BernWindowContext?

    init(window: NSWindow, context: BernWindowContext) {
        self.original = window.delegate
        self.window = window
        self.context = context
    }

    nonisolated override func responds(to selector: Selector!) -> Bool {
        super.responds(to: selector) || (original?.responds(to: selector) ?? false)
    }

    nonisolated override func forwardingTarget(for selector: Selector!) -> Any? {
        if original?.responds(to: selector) == true { return original }
        return super.forwardingTarget(for: selector)
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        guard let context, context.closeCheck != nil, !context.allowsClose else {
            return original?.windowShouldClose?(sender) ?? true
        }
        do {
            _ = try BernHost.shared.requestClose(context)
        } catch let problem as BernCommandFailure {
            BernHost.shared.failure = BernFailure(window: context.id, code: problem.code, message: problem.message)
        } catch {}
        return false
    }

    func windowWillResize(_ sender: NSWindow, to frameSize: NSSize) -> NSSize {
        let proposed = original?.windowWillResize?(sender, to: frameSize) ?? frameSize
        guard let context, context.platform.resizeLimits.needsDelegate else {
            return proposed
        }
        return context.platform.resizeLimits.clamp(proposed, current: sender.frame.size)
    }
}

// MARK: - Focus appearance

/// macOS controls keep their keyboard focus without drawing a system ring.
/// SwiftUI's focus effect is disabled at the window root; AppKit fields,
/// toolbar controls and newly presented panels need their native ring disabled
/// too. Apply before window updates so controls added after launch are covered.
@MainActor
enum BernFocusAppearance {
    private static var observers: [NSObjectProtocol] = []
    private static let seenWindows = NSHashTable<NSWindow>.weakObjects()

    static func install() {
        guard observers.isEmpty else { return }
        let center = NotificationCenter.default
        // Sweep each window's NSView hierarchy once when it first becomes visible;
        // on steady-state updates only check its active firstResponder in O(1).
        observers.append(center.addObserver(
            forName: NSApplication.willUpdateNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated {
                for window in NSApplication.shared.windows where window.isVisible {
                    if !seenWindows.contains(window) {
                        seenWindows.add(window)
                        apply(to: window)
                    } else {
                        suppressResponder(in: window)
                    }
                }
            }
        })
        observers.append(center.addObserver(
            forName: NSWindow.didBecomeKeyNotification, object: nil, queue: .main
        ) { note in
            let window = note.object as? NSWindow
            MainActor.assumeIsolated {
                guard let window else { return }
                if !seenWindows.contains(window) {
                    seenWindows.add(window)
                    apply(to: window)
                } else {
                    suppressResponder(in: window)
                }
            }
        })
        observers.append(center.addObserver(
            forName: NSWindow.willCloseNotification, object: nil, queue: .main
        ) { note in
            let window = note.object as? NSWindow
            MainActor.assumeIsolated {
                if let window { seenWindows.remove(window) }
            }
        })
    }

    static func apply(to window: NSWindow) {
        guard let root = window.contentView?.superview ?? window.contentView else { return }
        suppress(in: root)
    }

    private static func suppressResponder(in window: NSWindow) {
        guard let responder = window.firstResponder as? NSView else { return }
        suppressSingle(responder)
        if let text = responder as? NSText, let delegateView = text.delegate as? NSView {
            suppressSingle(delegateView)
        }
        if let superview = responder.superview {
            suppressSingle(superview)
        }
    }

    private static func suppressSingle(_ view: NSView) {
        if view.focusRingType != .none { view.focusRingType = .none }
        if let cell = (view as? NSControl)?.cell, cell.focusRingType != .none {
            cell.focusRingType = .none
        }
    }

    private static func suppress(in view: NSView) {
        suppressSingle(view)
        for child in view.subviews { suppress(in: child) }
    }
}

/// Reports the NSWindow that hosts a window root.
struct BernWindowReader: NSViewRepresentable {
    let found: @MainActor (NSWindow?) -> Void

    final class ReaderView: NSView {
        var found: (@MainActor (NSWindow?) -> Void)?

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window { BernFocusAppearance.apply(to: window) }
            found?(window)
        }
    }

    func makeNSView(context: Context) -> ReaderView {
        let view = ReaderView()
        view.found = found
        return view
    }

    func updateNSView(_ view: ReaderView, context: Context) {
        view.found = found
        if let window = view.window { found(window) }
    }
}

// MARK: - Development snapshots

/// Development aid, off unless `BERN_SNAPSHOT_DIR` is set: renders the
/// app's own windows to PNG files after launch and after each session
/// command, so tools can review layouts without screen access. System
/// materials may render without their live blur in these images.
@MainActor
enum BernSnapshot {
    static let directory = ProcessInfo.processInfo.environment["BERN_SNAPSHOT_DIR"].map {
        URL(fileURLWithPath: $0, isDirectory: true)
    }
    private static var sequence = 0

    /// Development override of the appearance, `light` or `dark`.
    static func applyAppearance() {
        switch ProcessInfo.processInfo.environment["BERN_APPEARANCE"] {
        case "light": NSApplication.shared.appearance = NSAppearance(named: .aqua)
        case "dark": NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
        default: break
        }
    }

    private static var windowSignals: [DispatchSourceSignal] = []

    /// Development aid, off unless `BERN_DEV_WINDOW_SIGNALS` names a window
    /// kind: SIGUSR1 then calls `performClose(_:)` and SIGUSR2
    /// `performMiniaturize(_:)` on that window, exactly what its title-bar
    /// buttons do, so tools without screen access can exercise the system
    /// close path and facts that come from the user.
    static func installWindowSignals() {
        guard windowSignals.isEmpty,
            let kind = ProcessInfo.processInfo.environment["BERN_DEV_WINDOW_SIGNALS"]
        else { return }
        let actions: [(Int32, @MainActor (NSWindow) -> Void)] = [
            (SIGUSR1, { $0.performClose(nil) }),
            (SIGUSR2, { $0.performMiniaturize(nil) }),
        ]
        windowSignals = actions.map { number, action in
            signal(number, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: number, queue: .main)
            source.setEventHandler {
                MainActor.assumeIsolated {
                    if let window = BernHost.shared.systemWindow(kind) { action(window) }
                }
            }
            source.resume()
            return source
        }
    }

    static func schedule() {
        guard directory != nil else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.8) {
            MainActor.assumeIsolated { capture() }
        }
    }

    static func capture() {
        guard let directory else { return }
        sequence += 1
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        for window in NSApplication.shared.windows where window.isVisible && window.frame.width > 120 {
            guard let view = window.contentView?.superview ?? window.contentView else { continue }
            guard let image = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { continue }
            view.cacheDisplay(in: view.bounds, to: image)
            BernMedia.drawFrames(in: view, onto: image)
            let name = (window.identifier?.rawValue ?? "window-\(window.windowNumber)")
                .replacingOccurrences(of: "/", with: "-")
            let file = directory.appendingPathComponent(String(format: "%03d-%@.png", sequence, name))
            try? image.representation(using: .png, properties: [:])?.write(to: file)
        }
    }
}

final class BernAppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        MainActor.assumeIsolated { BernHost.shared.requestQuit() }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        MainActor.assumeIsolated { BernStatusArea.quits }
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        MainActor.assumeIsolated {
            BernStatusArea.launched()
            // The items of `[[app.opens]]` in Finder's context menu.
            if Bundle.main.object(forInfoDictionaryKey: "NSServices") != nil {
                NSApp.servicesProvider = self
                NSUpdateDynamicServices()
            }
        }
    }

    /// An item of `[[app.opens]]` chosen in Finder's context menu.
    @objc func bernOpenFiles(
        _ pasteboard: NSPasteboard, userData: String, error: AutoreleasingUnsafeMutablePointer<NSString>
    ) {
        let urls = pasteboard.readObjects(
            forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]
        ) as? [URL] ?? []
        MainActor.assumeIsolated {
            NSApp.activate()
            BernFiles.open(urls)
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows {
            MainActor.assumeIsolated {
                BernStatusArea.hidingAtLaunch = false
                BernHost.shared.reopenPrimary()
            }
        }
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated { BernHost.shared.stop() }
    }

    /// Files opened with the app from Finder, the Dock or "Open With".
    func application(_ application: NSApplication, open urls: [URL]) {
        MainActor.assumeIsolated { BernFiles.open(urls) }
    }
}

/// Bring the primary window back for files opened with the app.
@MainActor
func bernShowPrimaryWindow() {
    BernHost.shared.reopenPrimary()
}

/// The window root's AppKit part: finds the NSWindow and keeps SwiftUI's
/// window actions for the host.
struct BernWindowPlatformModifier: ViewModifier {
    let context: BernWindowContext
    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings

    @ViewBuilder
    func body(content: Content) -> some View {
        if context.isAttached {
            content.focusEffectDisabled()
        } else {
            content
                .focusEffectDisabled()
                .background {
                    BernWindowHoverTracker(context: context)
                        .ignoresSafeArea(.all)
                }
                .overlay(alignment: .topLeading) {
                    BernWindowReader { [context] window in context.found(window) }
                        .frame(width: 0, height: 0)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
                .onAppear {
                    BernSnapshot.applyAppearance()
                    BernSnapshot.installWindowSignals()
                    BernTiming.install()
                    if context.platform.floatingPanel == nil {
                        BernHost.shared.registerActions(openWindow: openWindow, openSettings: openSettings)
                    }
                }
        }
    }
}

// MARK: - Video presenter

/// macOS has no audio session to set up.
@MainActor
func bernPrepareMediaSession() {}

/// An AVPlayerView that only presents: no controls, no keyboard or mouse
/// handling and no Now Playing integration, so it never changes playback
/// on its own.
final class BernPlayerView: AVPlayerView {
    override var acceptsFirstResponder: Bool { false }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

/// Attaches a player to a view and reports the attachment to the hub.
struct BernVideoSurface: NSViewRepresentable {
    let playerID: String
    let window: String
    let gravity: AVLayerVideoGravity
    var corner: Double = 0
    var cornerMotion: BernMotion? = nil

    final class Coordinator {
        var token: String?
        var playerID: String?
        var window: String?
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> BernPlayerView {
        let view = BernPlayerView()
        view.controlsStyle = .none
        view.updatesNowPlayingInfoCenter = false
        view.showsFullScreenToggleButton = false
        view.videoGravity = gravity
        view.wantsLayer = true
        bernRoundCorners(view.layer, corner, motion: nil)
        attach(view, context.coordinator)
        return view
    }

    func updateNSView(_ view: BernPlayerView, context: Context) {
        view.videoGravity = gravity
        bernRoundCorners(view.layer, corner, motion: cornerMotion)
        if context.coordinator.playerID != playerID || context.coordinator.window != window {
            Self.detach(context.coordinator)
            attach(view, context.coordinator)
        }
    }

    static func dismantleNSView(_ view: BernPlayerView, coordinator: Coordinator) {
        detach(coordinator)
    }

    private func attach(_ view: BernPlayerView, _ coordinator: Coordinator) {
        let token = UUID().uuidString
        coordinator.token = token
        coordinator.playerID = playerID
        coordinator.window = window
        BernMedia.shared.attach(view, token: token, player: playerID, window: window)
    }

    private static func detach(_ coordinator: Coordinator) {
        if let token = coordinator.token { BernMedia.shared.detach(token: token) }
        coordinator.token = nil
        coordinator.playerID = nil
        coordinator.window = nil
    }
}

/// The surface a video view gives the application's media kernel: a view
/// whose layer is the `CAMetalLayer` the kernel draws into. It takes no
/// input; the views around it do.
final class BernKernelView: NSView {
    let metalLayer = CAMetalLayer()
    /// How much the scenes around the view enlarge it.
    var sceneScale = 1.0 {
        didSet { if sceneScale != oldValue { report() } }
    }
    /// Called when the size on screen changes.
    var resized: ((BernSurfaceSize) -> Void)?
    private var reported: BernSurfaceSize?

    init() {
        super.init(frame: .zero)
        wantsLayer = true
        metalLayer.isOpaque = true
        metalLayer.backgroundColor = NSColor.black.cgColor
        layer = metalLayer
        layerContentsRedrawPolicy = .duringViewResize
    }

    required init?(coder: NSCoder) { nil }

    override var acceptsFirstResponder: Bool { false }

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    /// The size on screen, in the pixels of the window's display.
    var size: BernSurfaceSize {
        let backing = window?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2
        return BernSurfaceSize(points: bounds.size, backing: Double(backing), sceneScale: sceneScale)
    }

    override func layout() {
        super.layout()
        report()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        report()
    }

    override func viewDidChangeBackingProperties() {
        super.viewDidChangeBackingProperties()
        report()
    }

    private func report() {
        let size = self.size
        guard size != reported else { return }
        reported = size
        resized?(size)
    }
}

/// Gives the application's media kernel a surface to show a player in,
/// with the display link of the screen the view is on.
struct BernKernelVideoSurface: NSViewRepresentable {
    let playerID: String
    let window: String
    let fit: BernVideoFit
    var corner: Double = 0
    var cornerMotion: BernMotion? = nil
    var sceneScale = 1.0

    final class Coordinator {
        var token: String?
        var playerID: String?
        var window: String?
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> BernKernelView {
        let view = BernKernelView()
        view.sceneScale = sceneScale
        bernRoundCorners(view.layer, corner, motion: nil)
        attach(view, context.coordinator)
        return view
    }

    func updateNSView(_ view: BernKernelView, context: Context) {
        view.sceneScale = sceneScale
        bernRoundCorners(view.layer, corner, motion: cornerMotion)
        if context.coordinator.playerID != playerID || context.coordinator.window != window {
            Self.detach(view, context.coordinator)
            attach(view, context.coordinator)
        }
    }

    static func dismantleNSView(_ view: BernKernelView, coordinator: Coordinator) {
        detach(view, coordinator)
    }

    private func attach(_ view: BernKernelView, _ coordinator: Coordinator) {
        let token = UUID().uuidString
        coordinator.token = token
        coordinator.playerID = playerID
        coordinator.window = window
        let frames = BernKernelFrames(token: token)
        // The view's display link follows the window to other screens.
        let link = view.displayLink(target: frames, selector: #selector(BernKernelFrames.step(_:)))
        let maximum = Float(max(60, (view.window?.screen ?? NSScreen.main)?.maximumFramesPerSecond ?? 120))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: min(60, maximum), maximum: maximum, preferred: maximum)
        view.resized = { size in BernMedia.shared.resizeKernel(token: token, size: size) }
        BernMedia.shared.attachKernel(
            view.metalLayer, size: view.size, fit: fit, token: token, player: playerID, window: window,
            link: link, frames: frames)
    }

    private static func detach(_ view: BernKernelView, _ coordinator: Coordinator) {
        view.resized = nil
        if let token = coordinator.token { BernMedia.shared.detachKernel(token: token) }
        coordinator.token = nil
        coordinator.playerID = nil
        coordinator.window = nil
    }
}

extension BernMedia {
    /// Development snapshots: caching a view's display leaves out video
    /// layers, so draw the current frame of each local file into the image.
    static func drawFrames(in root: NSView, onto image: NSBitmapImageRep) {
        var views: [BernPlayerView] = []
        func collect(_ view: NSView) {
            if let player = view as? BernPlayerView { views.append(player) }
            view.subviews.forEach(collect)
        }
        collect(root)
        guard !views.isEmpty, let context = NSGraphicsContext(bitmapImageRep: image) else { return }
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = context
        defer { NSGraphicsContext.restoreGraphicsState() }
        for view in views where view.window != nil && !view.isHiddenOrHasHiddenAncestor {
            guard let player = view.player, let item = player.currentItem,
                let asset = item.asset as? AVURLAsset, asset.url.isFileURL
            else { continue }
            let generator = AVAssetImageGenerator(asset: asset)
            generator.appliesPreferredTrackTransform = true
            generator.requestedTimeToleranceBefore = .zero
            generator.requestedTimeToleranceAfter = .zero
            guard let frame = try? generator.copyCGImage(at: player.currentTime(), actualTime: nil) else { continue }
            var rect = view.convert(view.bounds, to: root)
            if root.isFlipped {
                rect.origin.y = root.bounds.height - rect.maxY
            }
            let size = CGSize(width: frame.width, height: frame.height)
            let fit = min(rect.width / size.width, rect.height / size.height)
            let drawn = CGRect(
                x: rect.midX - size.width * fit / 2, y: rect.midY - size.height * fit / 2,
                width: size.width * fit, height: size.height * fit)
            // The image's context is already in points.
            context.cgContext.draw(frame, in: drawn)
        }
    }
}

/// The macOS 26 slider's shape, drawn for earlier systems: a 6 pt rounded
/// track and a 20 x 16 pt white knob with a soft shadow.
struct BernScrubberShape: View {
    @SwiftUI.Binding var value: Double
    let range: ClosedRange<Double>
    let step: Double
    let onEditingChanged: (Bool) -> Void
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.controlActiveState) private var activeState
    @State private var dragging = false

    private static let knob = CGSize(width: 20, height: 16)
    private static let track: CGFloat = 6

    private var span: Double { max(range.upperBound - range.lowerBound, .ulpOfOne) }

    private func set(_ next: Double) {
        value = min(max(next, range.lowerBound), range.upperBound)
    }

    private func nudge(_ steps: Double) -> KeyPress.Result {
        guard isEnabled else { return .ignored }
        onEditingChanged(true)
        set(value + steps * step)
        onEditingChanged(false)
        return .handled
    }

    var body: some View {
        GeometryReader { geometry in
            let travel = max(geometry.size.width - Self.knob.width, 0)
            let fraction = min(max((value - range.lowerBound) / span, 0), 1)
            let x = travel * fraction
            let split = x + Self.knob.width / 2
            ZStack(alignment: .leading) {
                // The two parts meet under the knob, so neither is drawn
                // over the other.
                Capsule()
                    .fill(Color(nsColor: .quaternaryLabelColor))
                    .frame(width: max(geometry.size.width - split, 0), height: Self.track)
                    .offset(x: split)
                // Like the system slider, the played part dims in an
                // inactive window.
                Capsule()
                    .fill(
                        isEnabled && activeState != .inactive
                            ? Color.primary : Color(nsColor: .tertiaryLabelColor))
                    .frame(width: split, height: Self.track)
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(Color.white)
                    .overlay(
                        RoundedRectangle(cornerRadius: 7, style: .continuous)
                            .strokeBorder(Color.black.opacity(0.08), lineWidth: 0.5)
                    )
                    .shadow(color: .black.opacity(isEnabled ? 0.2 : 0), radius: 1.5, y: 0.5)
                    .frame(width: Self.knob.width, height: Self.knob.height)
                    .scaleEffect(dragging ? 1.1 : 1)
                    .offset(x: x)
            }
            .frame(maxHeight: .infinity)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0)
                    .onChanged { drag in
                        if !dragging {
                            dragging = true
                            onEditingChanged(true)
                        }
                        let at = (drag.location.x - Self.knob.width / 2) / max(travel, 1)
                        set(range.lowerBound + min(max(at, 0), 1) * span)
                    }
                    .onEnded { _ in
                        dragging = false
                        onEditingChanged(false)
                    }
            )
            .allowsHitTesting(isEnabled)
            .animation(.easeOut(duration: 0.15), value: dragging)
        }
        .frame(height: 22)
        .focusable(isEnabled)
        .onKeyPress(.leftArrow) { nudge(-1) }
        .onKeyPress(.downArrow) { nudge(-1) }
        .onKeyPress(.rightArrow) { nudge(1) }
        .onKeyPress(.upArrow) { nudge(1) }
    }
}

// MARK: - Tab accessory

extension View {
    /// `TabAccessory` on macOS: the tabs are at the top of the window, so
    /// the bar stays at the bottom of every page, on a material capsule.
    /// The tab view has no accessory of its own here.
    func bernTabAccessory(_ shown: Bool, _ accessory: AnyView) -> some View { self }

    func bernTabAccessoryInset(_ shown: Bool, _ accessory: AnyView) -> some View {
        safeAreaInset(edge: .bottom) {
            if shown {
                accessory
                    .environment(\.bernOnBar, true)
                    .frame(height: 48)
                    .frame(maxWidth: .infinity)
                    .background(.regularMaterial, in: Capsule())
                    .padding(.horizontal, 16)
                    .padding(.bottom, 8)
            }
        }
    }
}

// MARK: - Chrome, immersion and idleness

/// A window's chrome, immersion and idleness: `unified` lays the content
/// under a transparent title bar; `immersive` hides the title bar, its
/// controls and the toolbar, and the pointer once it rests; `idleAfter`
/// turns `idle` on after that many seconds without input in the window.
// MARK: - Full-screen toolbar backdrop

/// AppKit can move the native toolbar into a separate window that does not honor
/// the main window's transparent titlebar. The backdrop moves with the buttons;
/// AppKit can unhide it before the new host even has a parent window.
@MainActor
final class BernFullScreenToolbarBackdrop: NSObject {
    // AppKit exposes no role or public appearance setting for this decoration.
    // Match just this class; leave an unfamiliar titlebar implementation alone.
    private let backdropClass: AnyClass?
    private weak var window: NSWindow?
    private weak var button: NSButton?
    private var hostChange: NSKeyValueObservation?
    private var superviewChange: NSKeyValueObservation?
    private var toolbarChange: NSKeyValueObservation?
    private var toolbarVisibleChange: NSKeyValueObservation?
    private var styleMaskChange: NSKeyValueObservation?
    private var refreshScheduled = false
    private var transitioning = false
    private let originalAlpha = NSMapTable<NSView, NSNumber>.weakToStrongObjects()
    private(set) var refreshCount: Int = 0

    init(backdropClass: AnyClass? = NSClassFromString("NSTitlebarBackgroundView")) {
        self.backdropClass = backdropClass
    }

    func follow(_ next: NSWindow?) {
        if window !== next {
            NotificationCenter.default.removeObserver(self)
            endTrackingWindow()
            endTrackingButton()
            restore()
            window = next
            transitioning = false
            if let next, backdropClass != nil {
                let center = NotificationCenter.default
                for name in [NSWindow.willEnterFullScreenNotification, NSWindow.willExitFullScreenNotification] {
                    center.addObserver(self, selector: #selector(willTransition), name: name, object: next)
                }
                for name in [NSWindow.didEnterFullScreenNotification, NSWindow.didExitFullScreenNotification] {
                    center.addObserver(self, selector: #selector(didTransition), name: name, object: next)
                }
                for name in [NSWindow.didResizeNotification, NSWindow.didChangeScreenNotification] {
                    center.addObserver(self, selector: #selector(windowGeometryChanged(_:)), name: name, object: next)
                }
                center.addObserver(self, selector: #selector(closed(_:)), name: NSWindow.willCloseNotification, object: next)
                toolbarChange = next.observe(\.toolbar, options: [.new]) { [weak self] window, _ in
                    MainActor.assumeIsolated {
                        self?.observeToolbarVisibility(of: window)
                        self?.refreshAndSchedule()
                    }
                }
                styleMaskChange = next.observe(\.styleMask, options: [.new]) { [weak self] _, _ in
                    MainActor.assumeIsolated { self?.refreshAndSchedule() }
                }
                observeToolbarVisibility(of: next)
            }
        }
        refresh()
    }

    private func observeToolbarVisibility(of window: NSWindow) {
        toolbarVisibleChange = window.toolbar?.observe(\.isVisible, options: [.new]) { [weak self] _, _ in
            MainActor.assumeIsolated { self?.refreshAndSchedule() }
        }
    }

    @objc private func closed(_ note: Notification) { follow(nil) }
    @objc private func willTransition(_ note: Notification) { transitioning = true; refreshAndSchedule() }
    @objc private func didTransition(_ note: Notification) { transitioning = false; refreshAndSchedule() }
    @objc private func windowGeometryChanged(_ note: Notification) {
        guard let window, transitioning || window.styleMask.contains(.fullScreen) else { return }
        scheduleRefresh()
    }

    private func refreshAndSchedule() {
        refresh()
        if let window, transitioning || window.styleMask.contains(.fullScreen) {
            scheduleRefresh()
        }
    }

    /// Coalesces one follow-up pass on the next main-loop turn so subviews AppKit
    /// inserts synchronously after reparenting the titlebar controls are caught
    /// without per-event application update polling.
    private func scheduleRefresh() {
        guard !refreshScheduled else { return }
        refreshScheduled = true
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.refreshScheduled = false
                self.refresh()
            }
        }
    }

    private func refresh() {
        refreshCount += 1
        guard let window, let backdropClass, transitioning || window.styleMask.contains(.fullScreen) else {
            endTrackingButton()
            restore()
            return
        }
        guard window.toolbar?.isVisible == true, let close = window.standardWindowButton(.closeButton) else { return }
        if button !== close {
            button = close
            hostChange = close.observe(\.window) { [weak self] _, _ in
                MainActor.assumeIsolated { self?.refreshAndSchedule() }
            }
            superviewChange = close.observe(\.superview) { [weak self] _, _ in
                MainActor.assumeIsolated { self?.refreshAndSchedule() }
            }
        }
        // Search the real button's decoration ancestors, not the content view
        // (which SwiftUI can wrap), application views, or other windows.
        var branch: NSView = close
        while let container = branch.superview {
            for view in container.subviews where view !== branch && view.isMember(of: backdropClass) {
                if originalAlpha.object(forKey: view) == nil {
                    originalAlpha.setObject(NSNumber(value: Double(view.alphaValue)), forKey: view)
                }
                // Pre-arm even hidden backdrops: the system changes isHidden in flight.
                setAlpha(0, on: view)
            }
            branch = container
        }
    }

    private func endTrackingWindow() {
        toolbarChange = nil
        toolbarVisibleChange = nil
        styleMaskChange = nil
        refreshScheduled = false
    }

    private func endTrackingButton() {
        hostChange = nil
        superviewChange = nil
        button = nil
    }

    private func restore() {
        guard originalAlpha.count != 0 else { return }
        for case let view as NSView in originalAlpha.keyEnumerator() where view.alphaValue == 0 {
            if let alpha = originalAlpha.object(forKey: view) { setAlpha(CGFloat(alpha.doubleValue), on: view) }
        }
        originalAlpha.removeAllObjects()
    }

    private func setAlpha(_ alpha: CGFloat, on view: NSView) {
        guard view.alphaValue != alpha else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0
            context.allowsImplicitAnimation = false
            view.alphaValue = alpha
        }
        CATransaction.commit()
    }
}

private struct BernUnifiedBarAppearance: ViewModifier {
    let enabled: Bool
    @ViewBuilder func body(content: Content) -> some View {
        if enabled {
            content.bernScrollEdgeEffectHidden()
        } else {
            content
        }
    }
}

/// Allows borderless `SwiftUI.Window` instances (whose `styleMask` removes
/// `.titled` to avoid titled-window chrome and corner rounding) to still
/// become key so native controls such as `NSSlider` stay active and interactive.
@MainActor
private enum BernBorderlessKeySupport {
    nonisolated(unsafe) private static var installed = false
    nonisolated(unsafe) private static var flagKey: UInt8 = 0
    nonisolated(unsafe) private static var originalImp: (@convention(c) (AnyObject, Selector) -> ObjCBool)? = nil

    static func enable(on window: NSWindow) {
        objc_setAssociatedObject(window, &flagKey, NSNumber(value: true), .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
        installIfNeeded()
    }

    static func disable(on window: NSWindow) {
        objc_setAssociatedObject(window, &flagKey, nil, .OBJC_ASSOCIATION_ASSIGN)
    }

    private static func installIfNeeded() {
        guard !installed else { return }
        installed = true
        let sel = #selector(getter: NSWindow.canBecomeKey)
        guard let method = class_getInstanceMethod(NSWindow.self, sel) else { return }
        let orig = method_getImplementation(method)
        originalImp = unsafeBitCast(orig, to: (@convention(c) (AnyObject, Selector) -> ObjCBool).self)
        let block: @convention(block) (AnyObject) -> ObjCBool = { obj in
            if (objc_getAssociatedObject(obj, &flagKey) as? NSNumber)?.boolValue == true {
                return ObjCBool(true)
            }
            if let origFn = originalImp {
                return origFn(obj, sel)
            }
            return ObjCBool(false)
        }
        method_setImplementation(method, imp_implementationWithBlock(block))
    }
}

/// Frosted behind-window backdrop using `NSVisualEffectView` (`.hudWindow`,
/// `.behindWindow`, `.active`) while preserving background window dragging.
private struct BernBackdropEffectView: NSViewRepresentable {
    var cornerRadius: CGFloat = 0
    var allowBackgroundMove: Bool = true

    final class EffectView: NSVisualEffectView {
        var allowBackgroundMove: Bool = true
        override var mouseDownCanMoveWindow: Bool { allowBackgroundMove }
    }

    func makeNSView(context: Context) -> EffectView {
        let view = EffectView()
        view.allowBackgroundMove = allowBackgroundMove
        view.material = .hudWindow
        view.blendingMode = .behindWindow
        view.state = .active
        view.isEmphasized = false
        view.wantsLayer = true
        view.layer?.cornerRadius = cornerRadius
        view.layer?.cornerCurve = .continuous
        view.layer?.masksToBounds = cornerRadius > 0
        view.autoresizingMask = [.width, .height]
        return view
    }

    func updateNSView(_ view: EffectView, context: Context) {
        view.allowBackgroundMove = allowBackgroundMove
        view.material = .hudWindow
        view.blendingMode = .behindWindow
        view.state = .active
        view.wantsLayer = true
        view.layer?.cornerRadius = cornerRadius
        view.layer?.cornerCurve = .continuous
        view.layer?.masksToBounds = cornerRadius > 0
    }
}

/// Renders the dynamic window backdrop (`"acrylic"`/`"material"` vs `"solid"`).
struct BernWindowBackdropView: View {
    let mode: String?
    var cornerRadius: CGFloat = 0
    var allowBackgroundMove: Bool = true

    private var normalized: String {
        (mode ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    }

    var body: some View {
        switch normalized {
        case "acrylic", "material":
            BernBackdropEffectView(cornerRadius: cornerRadius, allowBackgroundMove: allowBackgroundMove)
        case "solid":
            if cornerRadius > 0 {
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .fill(Color(nsColor: .windowBackgroundColor))
            } else {
                Color(nsColor: .windowBackgroundColor)
            }
        default:
            EmptyView()
        }
    }
}

private struct BernWindowClearContainerModifier: ViewModifier {
    let clear: Bool

    @ViewBuilder
    func body(content: Content) -> some View {
        if clear {
            if #available(macOS 15.0, *) {
                content.containerBackground(.clear, for: .window)
            } else {
                content
            }
        } else {
            content
        }
    }
}

@MainActor
final class BernScreenWakeLock {
    private var requested = false
    private weak var window: NSWindow?
    private nonisolated(unsafe) var token: NSObjectProtocol?
    private nonisolated(unsafe) var observers: [NSObjectProtocol] = []

    deinit {
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
        if let active = token {
            ProcessInfo.processInfo.endActivity(active)
        }
    }

    func update(requested: Bool, window: NSWindow?) {
        let windowChanged = self.window !== window
        self.requested = requested
        self.window = window
        if requested {
            if windowChanged || observers.isEmpty {
                reinstallObservers()
            }
        } else {
            removeObservers()
        }
        sync()
    }

    func stop() {
        requested = false
        window = nil
        removeObservers()
        sync()
    }

    private func removeObservers() {
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
        observers.removeAll()
    }

    private func reinstallObservers() {
        removeObservers()
        let center = NotificationCenter.default
        let appNames: [Notification.Name] = [
            NSApplication.didBecomeActiveNotification,
            NSApplication.didResignActiveNotification,
            NSApplication.didHideNotification,
        ]
        for name in appNames {
            let obs = center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.sync()
                }
            }
            observers.append(obs)
        }
        guard let window else { return }
        let winNames: [Notification.Name] = [
            NSWindow.didBecomeKeyNotification,
            NSWindow.didResignKeyNotification,
            NSWindow.didMiniaturizeNotification,
            NSWindow.didDeminiaturizeNotification,
        ]
        for name in winNames {
            let obs = center.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.sync()
                }
            }
            observers.append(obs)
        }
        let closeObs = center.addObserver(forName: NSWindow.willCloseNotification, object: window, queue: .main) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.window = nil
                self?.sync()
            }
        }
        observers.append(closeObs)
    }

    private func sync() {
        let want: Bool
        if let window {
            want = requested && NSApp.isActive && !NSApp.isHidden && window.isVisible && !window.isMiniaturized && window.isKeyWindow
        } else {
            want = false
        }
        if want && token == nil {
            token = ProcessInfo.processInfo.beginActivity(
                options: .idleDisplaySleepDisabled,
                reason: "Keeping screen awake"
            )
        } else if !want, let active = token {
            token = nil
            ProcessInfo.processInfo.endActivity(active)
        }
    }
}

struct BernWindowBehavior: ViewModifier {
    let context: BernWindowContext
    let unified: Bool
    var borderless: Bool = false
    let idleAfter: Double?
    let immersive: Bool
    var idleEnabled: Bool = true
    /// A phone's orientation; a Mac's window has none to turn.
    var landscape: Bool? = nil
    var keepScreenOn: Bool = false
    var minWidth: Double? = nil
    var minHeight: Double? = nil
    var maxWidth: Double? = nil
    var maxHeight: Double? = nil
    var resizable: BernWindowResizable = .both
    var dynamicHeight: Double? = nil
    var alwaysOnTop: Bool? = nil
    var hideOnDeactivate: Bool? = nil
    var snapToEdges: Bool? = nil
    var isUtility: Bool = false
    var hasDragArea: Bool = false
    var skipTaskbar: Bool = false
    var backdrop: String? = nil
    var appearance: String? = nil
    var persistFrame: Bool = false
    var hoverLeaveDelay: Double? = nil
    @State private var monitor = BernEventMonitor()
    @State private var screenWakeLock = BernScreenWakeLock()
    @State private var hasActiveToolbar = false
    @State private var windowApplyTick = 0
    @State private var appliedInitial = false

    private var hidePointer: Bool { immersive && context.idle }

    private var normalizedBackdrop: String {
        (backdrop ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    }

    private var isTranslucentBackdrop: Bool {
        normalizedBackdrop == "acrylic" || normalizedBackdrop == "material"
    }

    private var borderlessRadius: CGFloat { borderless ? 8 : 0 }

    func body(content: Content) -> some View {
        let chrome = applyChrome(to: content)
        let lifecycle = applyLifecycle(to: chrome)
        let appearance = applyAppearanceChanges(to: lifecycle)
        let geometry = applyGeometryChanges(to: appearance)
        return applyIdleChanges(to: geometry)
    }

    private func applyChrome<V: View>(to content: V) -> some View {
        let base = content
            .modifier(BernWindowAppearanceOverride(appearance: appearance))
            .background {
                BernWindowBackdropView(
                    mode: backdrop,
                    cornerRadius: borderlessRadius,
                    allowBackgroundMove: !hasDragArea
                )
                    .ignoresSafeArea(.all)
            }
            .modifier(BernWindowClearContainerModifier(clear: isTranslucentBackdrop || borderless))
        let framed = Group {
            if borderless {
                base
                    .clipShape(RoundedRectangle(cornerRadius: borderlessRadius, style: .continuous))
                    .overlay {
                        RoundedRectangle(cornerRadius: borderlessRadius, style: .continuous)
                            .strokeBorder(Color(nsColor: .separatorColor).opacity(0.45), lineWidth: 0.5)
                            .allowsHitTesting(false)
                    }
            } else {
                base
            }
        }
        return framed
            .onPreferenceChange(BernHasActiveToolbar.self) { active in
                if hasActiveToolbar != active {
                    hasActiveToolbar = active
                    apply(attempts: 5, animateHeight: false)
                }
            }
            .modifier(BernUnifiedBarAppearance(enabled: unified || borderless))
            .ignoresSafeArea(.all, edges: (immersive || borderless) ? .top : [])
            .modifier(BernPointerVisibility(hidden: hidePointer))
    }

    private func applyLifecycle<V: View>(to content: V) -> some View {
        content
            .onContinuousHover { phase in
                let inside = if case .active = phase { true } else { false }
                if context.pointerInsideWindow != inside {
                    context.pointerInsideWindow = inside
                    context.idleAreasChanged?()
                }
            }
            .onAppear {
                context.platform.hoverLeaveDelay = max(0, hoverLeaveDelay ?? 0)
                context.platform.onWindowFound = { _ in windowApplyTick &+= 1 }
                apply(attempts: 20, animateHeight: false)
                screenWakeLock.update(requested: keepScreenOn, window: context.platform.nsWindow)
                syncPointerVisibility(hidePointer)
                if let idleAfter, idleEnabled {
                    monitor.start(context: context, after: idleAfter)
                }
            }
            .onDisappear {
                context.platform.onWindowFound = nil
                context.platform.cancelPendingEdgeSnap()
                monitor.stop()
                screenWakeLock.stop()
                syncPointerVisibility(false)
            }
            .onChange(of: windowApplyTick) { _, _ in
                apply(attempts: 0, animateHeight: false)
                screenWakeLock.update(requested: keepScreenOn, window: context.platform.nsWindow)
            }
    }

    private func applyAppearanceChanges<V: View>(to content: V) -> some View {
        content
            .onChange(of: immersive) { _, _ in apply(attempts: 20, animateHeight: false) }
            .onChange(of: borderless) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: backdrop) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: appearance) { _, _ in apply(attempts: 5, animateHeight: false) }
    }

    private func applyGeometryChanges<V: View>(to content: V) -> some View {
        content
            .onChange(of: context.fullscreen) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: alwaysOnTop) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: hideOnDeactivate) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: snapToEdges) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: resizable) { _, _ in apply(attempts: 5, animateHeight: false) }
            .onChange(of: dynamicHeight) { _, _ in apply(attempts: 5, animateHeight: true) }
    }

    private func applyIdleChanges<V: View>(to content: V) -> some View {
        content
            .onChange(of: hoverLeaveDelay) { _, delay in
                context.platform.hoverLeaveDelay = max(0, delay ?? 0)
            }
            .onChange(of: idleEnabled) { _, _ in
                monitor.stop()
                context.idle = false
                if idleEnabled, let idleAfter { monitor.start(context: context, after: idleAfter) }
                apply(attempts: 20, animateHeight: false)
            }
            .onChange(of: context.idle) { _, _ in
                apply(attempts: 20, animateHeight: false)
            }
            .onChange(of: hidePointer) { _, hidden in
                syncPointerVisibility(hidden)
            }
            .onChange(of: keepScreenOn) { _, on in
                screenWakeLock.update(requested: on, window: context.platform.nsWindow)
            }
    }

    private func syncPointerVisibility(_ hidden: Bool) {
        context.platform.pointerHidden = hidden
        NSCursor.setHiddenUntilMouseMoves(hidden)
        guard hidden else { return }
        // On macOS 14, disappearing controls can tear down cursor rects after
        // the change fires; re-hide once exit transitions settle if still idle.
        if #unavailable(macOS 15.0) {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) {
                if context.platform.pointerHidden && context.idle {
                    NSCursor.setHiddenUntilMouseMoves(true)
                }
            }
        }
    }

    /// Set the window up once SwiftUI has created it.
    private func apply(attempts: Int, animateHeight: Bool) {
        context.platform.hoverLeaveDelay = max(0, hoverLeaveDelay ?? 0)
        guard let window = context.platform.nsWindow else {
            if attempts > 0 {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.1) {
                    apply(attempts: attempts - 1, animateHeight: animateHeight)
                }
            }
            return
        }

        if borderless {
            BernBorderlessKeySupport.enable(on: window)
            var desiredMask = window.styleMask
            desiredMask.remove([.titled, .miniaturizable])
            desiredMask.insert([.closable, .fullSizeContentView])
            if window.styleMask != desiredMask {
                window.styleMask = desiredMask
            }
            window.titlebarAppearsTransparent = true
            window.titleVisibility = .hidden
            window.titlebarSeparatorStyle = .none
            window.toolbar?.isVisible = false
            window.toolbar = nil
            window.isMovableByWindowBackground = !hasDragArea
            window.isOpaque = false
            window.backgroundColor = .clear
            window.hasShadow = true
            context.platform.toolbarBackdrop.follow(nil)
            for kind in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
                window.standardWindowButton(kind)?.isHidden = true
            }
        } else {
            BernBorderlessKeySupport.disable(on: window)
            let underTitle = unified || immersive
            var desiredMask = window.styleMask
            if underTitle {
                desiredMask.insert(.fullSizeContentView)
            } else {
                desiredMask.remove(.fullSizeContentView)
            }
            if window.styleMask != desiredMask {
                window.styleMask = desiredMask
            }
            window.titlebarAppearsTransparent = underTitle
            window.titleVisibility = underTitle ? .hidden : .visible
            window.titlebarSeparatorStyle = underTitle ? .none : .automatic
            // In windowed unified chrome, when an immersive layer yields all
            // active toolbar items (leaving only the invisible height placeholder),
            // keep the native NSToolbar visible so macOS holds the 52pt unified
            // titlebar height and keeps the traffic lights vertically centered at
            // 26pt instead of collapsing to the 32pt standard titlebar.
            let inFullScreen = context.fullscreen || window.styleMask.contains(.fullScreen)
            let keepUnifiedHeight = unified && immersive && !inFullScreen && !hasActiveToolbar
            let toolbarVisible = !immersive || keepUnifiedHeight
            window.toolbar?.isVisible = toolbarVisible
            context.platform.toolbarBackdrop.follow(unified && toolbarVisible ? window : nil)
            for kind in [NSWindow.ButtonType.closeButton, .miniaturizeButton, .zoomButton] {
                window.standardWindowButton(kind)?.isHidden = immersive && context.idle
            }
            if hasDragArea {
                window.isMovableByWindowBackground = false
            }
        }

        if let on = alwaysOnTop {
            if on {
                window.level = .floating
                window.collectionBehavior.insert([.canJoinAllSpaces, .fullScreenAuxiliary])
                if hideOnDeactivate == nil {
                    window.hidesOnDeactivate = false
                }
            } else {
                window.level = isUtility ? .floating : .normal
                window.collectionBehavior.remove([.canJoinAllSpaces, .fullScreenAuxiliary])
            }
        }

        if let hide = hideOnDeactivate {
            window.hidesOnDeactivate = hide
        }

        let wantSnap = snapToEdges ?? false
        context.platform.snapToEdgesEnabled = wantSnap
        if !wantSnap {
            context.platform.cancelPendingEdgeSnap()
        }

        if skipTaskbar {
            window.collectionBehavior.insert(.ignoresCycle)
            window.isExcludedFromWindowsMenu = true
        }

        if isTranslucentBackdrop || borderless {
            window.isOpaque = false
            window.backgroundColor = .clear
            window.hasShadow = true
        } else if normalizedBackdrop == "solid" {
            window.isOpaque = true
            window.backgroundColor = .windowBackgroundColor
            window.hasShadow = true
        }

        if let appearance {
            switch appearance.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
            case "dark": window.appearance = NSAppearance(named: .darkAqua)
            case "light": window.appearance = NSAppearance(named: .aqua)
            default: window.appearance = nil
            }
        }

        context.platform.resizeLimits = BernWindowPlatform.ResizeLimits(
            minWidth: minWidth.map { CGFloat($0) },
            minHeight: minHeight.map { CGFloat($0) },
            maxWidth: maxWidth.map { CGFloat($0) },
            maxHeight: maxHeight.map { CGFloat($0) },
            resizable: resizable
        )
        context.ensureWindowDelegate(on: window)

        context.platform.persistFrameEnabled = persistFrame
        let targetContentHeight: CGFloat? = dynamicHeight.flatMap { value -> CGFloat? in
            guard value.isFinite else { return nil }
            var clamped = CGFloat(value)
            if let minH = minHeight { clamped = max(clamped, CGFloat(minH)) }
            if let maxH = maxHeight { clamped = min(clamped, CGFloat(maxH)) }
            return max(1, clamped)
        }
        let targetFrameHeight: CGFloat = {
            if let targetContentHeight {
                return max(
                    1,
                    window.frameRect(
                        forContentRect: NSRect(x: 0, y: 0, width: max(1, window.frame.width), height: targetContentHeight)
                    ).height
                )
            }
            return max(1, window.frame.height)
        }()

        let restored = context.platform.restorePersistedFrameIfNeeded(
            on: window,
            kindID: context.persistFrameID,
            targetFrameHeight: targetFrameHeight,
            allowsPersistedHeight: dynamicHeight == nil && (resizable == .both || resizable == .vertical)
        )
        if restored, let targetContentHeight {
            context.platform.appliedDynamicHeight = targetContentHeight
            context.platform.applySizeLimits(to: window, lockedHeight: targetFrameHeight)
        } else if let dynamicHeight {
            context.platform.applyDynamicHeight(dynamicHeight, to: window, animate: animateHeight && appliedInitial)
        } else {
            context.platform.applySizeLimits(to: window)
        }
        appliedInitial = true
        context.platform.syncAttachedPanels()
    }
}

// MARK: - Window hover tracking

/// Tracks whether the pointer is inside a macOS window using `NSTrackingArea`
/// with `.activeAlways` so even inactive floating windows update `window.hovered`.
struct BernWindowHoverTracker: NSViewRepresentable {
    let context: BernWindowContext

    func makeNSView(context ctx: Context) -> TrackerView {
        TrackerView(windowContext: context)
    }

    func updateNSView(_ view: TrackerView, context ctx: Context) {
        view.windowContext = context
        view.refreshHover()
    }

    static func dismantleNSView(_ view: TrackerView, coordinator: ()) {
        view.teardown()
    }

    @MainActor
    final class TrackerView: NSView {
        weak var windowContext: BernWindowContext?
        private var tracking: NSTrackingArea?
        private var leaveTimer: Timer?

        init(windowContext: BernWindowContext) {
            self.windowContext = windowContext
            super.init(frame: .zero)
        }

        required init?(coder: NSCoder) { nil }

        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func accessibilityIsIgnored() -> Bool { true }

        override func updateTrackingAreas() {
            super.updateTrackingAreas()
            if let tracking { removeTrackingArea(tracking) }
            var options: NSTrackingArea.Options = [.mouseEnteredAndExited, .activeAlways, .inVisibleRect]
            if let window, window.isVisible, window.frame.contains(NSEvent.mouseLocation) {
                options.insert(.assumeInside)
            }
            let area = NSTrackingArea(
                rect: .zero,
                options: options,
                owner: self,
                userInfo: nil
            )
            addTrackingArea(area)
            tracking = area
            refreshHover()
        }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            cancelLeaveTimer()
            if window == nil {
                windowContext?.setHovered(false)
            } else {
                refreshHover()
            }
        }

        override func mouseEntered(with event: NSEvent) {
            cancelLeaveTimer()
            windowContext?.setHovered(true)
        }

        override func mouseExited(with event: NSEvent) {
            scheduleLeaveCheck()
        }

        func refreshHover() {
            guard let window, window.isVisible else { return }
            if window.frame.contains(NSEvent.mouseLocation) {
                cancelLeaveTimer()
                windowContext?.setHovered(true)
            }
        }

        private func scheduleLeaveCheck() {
            cancelLeaveTimer()
            guard let windowContext else { return }
            let delay = max(0, windowContext.platform.hoverLeaveDelay)
            if delay > 0 {
                leaveTimer = Timer.scheduledTimer(withTimeInterval: delay, repeats: false) { [weak self] _ in
                    MainActor.assumeIsolated { self?.commitLeaveIfOutside() }
                }
            } else {
                commitLeaveIfOutside()
            }
        }

        private func commitLeaveIfOutside() {
            cancelLeaveTimer()
            guard let windowContext else { return }
            guard let window else {
                windowContext.setHovered(false)
                return
            }
            let mouse = NSEvent.mouseLocation
            if window.frame.contains(mouse) {
                return
            }
            if isPointerInInteractiveChild(window, mouse: mouse) {
                let poll = max(0.12, windowContext.platform.hoverLeaveDelay)
                leaveTimer = Timer.scheduledTimer(withTimeInterval: poll, repeats: false) { [weak self] _ in
                    MainActor.assumeIsolated { self?.commitLeaveIfOutside() }
                }
                return
            }
            windowContext.setHovered(false)
        }

        private func isPointerInInteractiveChild(_ window: NSWindow, mouse: NSPoint) -> Bool {
            if let sheet = window.attachedSheet, sheet.isVisible, sheet.frame.contains(mouse) {
                return true
            }
            for child in window.childWindows ?? [] where child.isVisible && !child.ignoresMouseEvents {
                if child.frame.contains(mouse) { return true }
            }
            return false
        }

        private func cancelLeaveTimer() {
            leaveTimer?.invalidate()
            leaveTimer = nil
        }

        func teardown() {
            cancelLeaveTimer()
            if let tracking { removeTrackingArea(tracking) }
            tracking = nil
            windowContext?.setHovered(false)
        }
    }
}

// MARK: - Attached floating strip panels

/// Borderless, optionally non-activating child panel anchored to a host window.
final class BernAttachedPanel: NSPanel {
    var allowsKey = false
    override var canBecomeKey: Bool { allowsKey }
    override var canBecomeMain: Bool { false }
}

/// Manages one child `NSPanel` anchored to a host `NSWindow`'s top or bottom edge.
@MainActor
final class BernAttachedPanelController {
    private weak var hostContext: BernWindowContext?
    private weak var attachedContext: BernWindowContext?
    private weak var hostWindow: NSWindow?
    private var panel: BernAttachedPanel?
    private var hostingView: NSHostingView<AnyView>?

    var edge: BernAttachEdge = .top
    var gap: Double = 0
    var inset: Double = 0
    var explicitHeight: Double? = nil
    var minHeight: Double? = nil
    var passThrough: Bool = false
    var noActivate: Bool = true
    var shown: Bool = true
    var backdrop: String? = nil
    var appearance: String? = nil

    private var appliedShown: Bool? = nil
    private var animToken: Int = 0
    private var isAnimatingShow = false
    private var lastHostSize: NSSize = .zero
    private var contentBuilder: (() -> AnyView)?

    static func targetFrames(
        hostFrame: NSRect,
        edge: BernAttachEdge,
        gap: CGFloat,
        inset: CGFloat,
        height: CGFloat,
        slide: CGFloat = 6
    ) -> (shown: NSRect, hidden: NSRect) {
        let clampedInset = max(0, inset)
        let width = max(1, hostFrame.width - 2 * clampedInset)
        let stripHeight = max(1, height)
        let x = hostFrame.minX + clampedInset
        switch edge {
        case .top:
            let y = hostFrame.maxY + gap
            return (
                NSRect(x: x, y: y, width: width, height: stripHeight),
                NSRect(x: x, y: y - slide, width: width, height: stripHeight)
            )
        case .bottom:
            let y = hostFrame.minY - gap - stripHeight
            return (
                NSRect(x: x, y: y, width: width, height: stripHeight),
                NSRect(x: x, y: y + slide, width: width, height: stripHeight)
            )
        }
    }

    func configure(
        hostContext: BernWindowContext,
        attachedContext: BernWindowContext,
        edge: BernAttachEdge,
        gap: Double,
        inset: Double,
        explicitHeight: Double?,
        minHeight: Double?,
        passThrough: Bool,
        noActivate: Bool,
        shown: Bool,
        backdrop: String?,
        appearance: String?,
        content: @escaping () -> AnyView
    ) {
        self.hostContext = hostContext
        self.attachedContext = attachedContext
        self.edge = edge
        self.gap = gap
        self.inset = inset
        self.explicitHeight = explicitHeight
        self.minHeight = minHeight
        self.passThrough = passThrough
        self.noActivate = noActivate
        self.shown = shown
        self.backdrop = backdrop
        self.appearance = appearance
        self.contentBuilder = content
        hostContext.registerAttached(attachedContext)
        if let hostingView {
            hostingView.rootView = makeRootView()
        }
        if let hostWindow {
            applyState(on: hostWindow)
        }
    }

    func attach(to host: NSWindow) {
        if hostWindow !== host {
            detachFromHostWindow()
            hostWindow = host
            lastHostSize = host.frame.size
            if let hostContext, !hostContext.platform.attachedPanels.contains(where: { $0 === self }) {
                hostContext.platform.attachedPanels.append(self)
            }
        }
        applyState(on: host)
    }

    func syncWithHost(_ host: NSWindow) {
        guard host === hostWindow else { return }
        if panel == nil {
            if shown && host.isVisible {
                applyState(on: host)
            }
            return
        }
        guard let panel else { return }
        syncProperties(with: host, panel: panel)
        guard shown, panel.parent === host else { return }
        let sizeChanged = host.frame.size != lastHostSize
        lastHostSize = host.frame.size
        if !isAnimatingShow || sizeChanged {
            isAnimatingShow = false
            let target = frames(for: host).shown
            if panel.frame != target {
                panel.setFrame(target, display: true)
            }
        }
    }

    func hostWillClose() {
        animToken &+= 1
        isAnimatingShow = false
        appliedShown = nil
        if let panel {
            hostWindow?.removeChildWindow(panel)
            panel.orderOut(nil)
            panel.close()
        }
        panel = nil
        hostingView = nil
    }

    func teardown() {
        hostWillClose()
        if let hostContext {
            hostContext.platform.attachedPanels.removeAll { $0 === self }
            if let attachedContext {
                hostContext.unregisterAttached(attachedContext)
            }
        }
        hostWindow = nil
    }

    private func detachFromHostWindow() {
        hostWillClose()
        hostWindow = nil
    }

    private func makeRootView() -> AnyView {
        let inner = contentBuilder?() ?? AnyView(EmptyView())
        let mode = backdrop
        let overrideAppearance = appearance
        return AnyView(
            inner
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .modifier(BernWindowAppearanceOverride(appearance: overrideAppearance))
                .background {
                    BernWindowBackdropView(mode: mode, cornerRadius: 6)
                        .ignoresSafeArea(.all)
                }
                .clipShape(RoundedRectangle(cornerRadius: 6, style: .continuous))
        )
    }

    private func ensurePanel(for host: NSWindow) -> BernAttachedPanel {
        if let panel { return panel }
        let mask: NSWindow.StyleMask = noActivate
            ? [.borderless, .nonactivatingPanel]
            : [.borderless]
        let created = BernAttachedPanel(
            contentRect: NSRect(x: 0, y: 0, width: max(1, host.frame.width), height: 32),
            styleMask: mask,
            backing: .buffered,
            defer: false
        )
        created.allowsKey = !noActivate
        created.isOpaque = false
        created.backgroundColor = .clear
        created.hasShadow = false
        created.ignoresMouseEvents = passThrough
        created.hidesOnDeactivate = false
        created.isReleasedWhenClosed = false
        created.isMovableByWindowBackground = false
        created.isExcludedFromWindowsMenu = true

        let hosting = NSHostingView(rootView: makeRootView())
        hosting.sizingOptions = []
        hosting.wantsLayer = true
        hosting.layer?.backgroundColor = NSColor.clear.cgColor
        hosting.layer?.cornerRadius = 6
        hosting.layer?.cornerCurve = .continuous
        hosting.layer?.masksToBounds = true
        hosting.autoresizingMask = [.width, .height]
        created.contentView = hosting
        self.hostingView = hosting
        self.panel = created
        return created
    }

    private func computeHeight() -> CGFloat {
        if let explicitHeight, explicitHeight.isFinite, explicitHeight > 0 {
            return CGFloat(explicitHeight)
        }
        if let minHeight, minHeight.isFinite, minHeight > 0 {
            return CGFloat(minHeight)
        }
        if let fit = hostingView?.fittingSize.height, fit.isFinite, fit > 0 {
            return fit
        }
        return 32
    }

    private func frames(for host: NSWindow) -> (shown: NSRect, hidden: NSRect) {
        Self.targetFrames(
            hostFrame: host.frame,
            edge: edge,
            gap: CGFloat(gap),
            inset: CGFloat(inset),
            height: computeHeight()
        )
    }

    private func syncProperties(with host: NSWindow, panel: BernAttachedPanel) {
        panel.level = host.level
        var behavior: NSWindow.CollectionBehavior = [.ignoresCycle]
        if host.collectionBehavior.contains(.canJoinAllSpaces) {
            behavior.insert(.canJoinAllSpaces)
        }
        if host.collectionBehavior.contains(.fullScreenAuxiliary) {
            behavior.insert(.fullScreenAuxiliary)
        }
        panel.collectionBehavior = behavior
        panel.ignoresMouseEvents = passThrough
        panel.allowsKey = !noActivate
        if let appearance {
            switch appearance.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
            case "dark": panel.appearance = NSAppearance(named: .darkAqua)
            case "light": panel.appearance = NSAppearance(named: .aqua)
            default: panel.appearance = nil
            }
        } else {
            panel.appearance = host.appearance
        }
    }

    private func applyState(on host: NSWindow) {
        if appliedShown == shown {
            syncWithHost(host)
            return
        }
        let wasNil = (appliedShown == nil)
        appliedShown = shown
        animToken &+= 1
        let token = animToken

        if shown {
            let panel = ensurePanel(for: host)
            syncProperties(with: host, panel: panel)
            let pair = frames(for: host)
            lastHostSize = host.frame.size
            if panel.parent !== host {
                panel.setFrame(pair.hidden, display: false)
                panel.alphaValue = 0
                host.addChildWindow(panel, ordered: .above)
            }
            isAnimatingShow = true
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.16
                ctx.timingFunction = CAMediaTimingFunction(name: .easeOut)
                panel.animator().alphaValue = 1
                panel.animator().setFrame(pair.shown, display: true)
            }, completionHandler: {
                MainActor.assumeIsolated { [weak self] in
                    guard let self, self.animToken == token else { return }
                    self.isAnimatingShow = false
                    if let host = self.hostWindow { self.syncWithHost(host) }
                }
            })
        } else {
            isAnimatingShow = false
            if wasNil { return }
            guard let panel, panel.parent === host || panel.isVisible else { return }
            let pair = frames(for: host)
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.16
                ctx.timingFunction = CAMediaTimingFunction(name: .easeOut)
                panel.animator().alphaValue = 0
                panel.animator().setFrame(pair.hidden, display: true)
            }, completionHandler: {
                MainActor.assumeIsolated { [weak self, weak host, weak panel] in
                    guard let self, self.animToken == token, !self.shown, let panel else { return }
                    host?.removeChildWindow(panel)
                    panel.orderOut(nil)
                }
            })
        }
    }
}

/// Mounts a `BernAttachedPanelController` inside the host window's view tree.
struct BernAttachedPanelBridge<Content: View>: NSViewRepresentable {
    let hostContext: BernWindowContext
    let attachedContext: BernWindowContext
    let edge: BernAttachEdge
    let gap: Double
    let inset: Double
    let explicitHeight: Double?
    let minHeight: Double?
    let passThrough: Bool
    let noActivate: Bool
    let shown: Bool
    let backdrop: String?
    let appearance: String?
    let content: () -> Content

    func makeCoordinator() -> BernAttachedPanelController {
        BernAttachedPanelController()
    }

    func makeNSView(context: Context) -> AnchorView {
        let view = AnchorView()
        view.controller = context.coordinator
        configure(context.coordinator)
        return view
    }

    func updateNSView(_ view: AnchorView, context: Context) {
        view.controller = context.coordinator
        configure(context.coordinator)
        if let window = view.window {
            context.coordinator.attach(to: window)
        }
    }

    static func dismantleNSView(_ view: AnchorView, coordinator: BernAttachedPanelController) {
        view.controller = nil
        coordinator.teardown()
    }

    private func configure(_ controller: BernAttachedPanelController) {
        controller.configure(
            hostContext: hostContext,
            attachedContext: attachedContext,
            edge: edge,
            gap: gap,
            inset: inset,
            explicitHeight: explicitHeight,
            minHeight: minHeight,
            passThrough: passThrough,
            noActivate: noActivate,
            shown: shown,
            backdrop: backdrop,
            appearance: appearance
        ) {
            AnyView(content())
        }
    }

    @MainActor
    final class AnchorView: NSView {
        weak var controller: BernAttachedPanelController?
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func accessibilityIsIgnored() -> Bool { true }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if let window {
                controller?.attach(to: window)
            } else {
                controller?.teardown()
            }
        }
    }
}

// MARK: - Standalone floating & multi-instance panels

/// Native `NSPanel` for non-activating and/or multi-instance tool windows.
/// `becomesKeyOnlyIfNeeded = true` keeps button/slider/canvas interactions from
/// stealing main-window focus while letting `NSTextField` elevate to key on demand.
final class BernFloatingPanel: NSPanel {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { false }
}

/// Static configuration for a `BernFloatingPanelController`.
struct BernFloatingPanelSpec {
    let kind: UInt32
    let kindID: String
    let key: String
    let titleKey: String
    var isUtility: Bool = false
    var isStatusPanel: Bool = false
    var borderless: Bool = false
    var noActivate: Bool = false
    var multi: Bool = false
    var skipTaskbar: Bool = false
    var persistFrame: Bool = false
    var hasDynamicHeight: Bool = false
    var hasDragArea: Bool = false
    var width: Double? = nil
    var height: Double? = nil
    var minWidth: Double? = nil
    var minHeight: Double? = nil
    var maxWidth: Double? = nil
    var maxHeight: Double? = nil
    var resizable: BernWindowResizable = .both
    var hoverLeaveDelay: Double? = nil
    var initialAlwaysOnTop: Bool? = nil
    var initialHideOnDeactivate: Bool? = nil
    var initialSnapToEdges: Bool? = nil
}

/// Reactive runtime configuration forwarded from SwiftUI into a live floating panel.
struct BernFloatingPanelDynamicConfig: Equatable {
    var alwaysOnTop: Bool? = nil
    var hideOnDeactivate: Bool? = nil
    var snapToEdges: Bool? = nil
    var backdrop: String? = nil
    var appearance: String? = nil
    var dynamicHeight: Double? = nil
    var hoverLeaveDelay: Double? = nil
}

/// Transparent 6pt perimeter overlay providing native 4-edge and 4-corner live
/// resizing for `.borderless` floating panels while letting all interior events
/// pass through completely untouched.
@MainActor
final class BernBorderlessResizeOverlayView: NSView {
    struct ResizeEdge: OptionSet, Equatable, Sendable {
        let rawValue: Int
        static let left = ResizeEdge(rawValue: 1 << 0)
        static let right = ResizeEdge(rawValue: 1 << 1)
        static let top = ResizeEdge(rawValue: 1 << 2)
        static let bottom = ResizeEdge(rawValue: 1 << 3)
    }

    var resizeLimits = BernWindowPlatform.ResizeLimits()
    var onResizeEnd: (@MainActor () -> Void)?

    private var tracking: NSTrackingArea?
    private var activeEdge: ResizeEdge = []
    private var startMouse: NSPoint = .zero
    private var startFrame: NSRect = .zero
    private var showingResizeCursor = false

    static let edgeThickness: CGFloat = 6
    static let cornerThickness: CGFloat = 10

    static func hitEdge(
        at point: NSPoint,
        in bounds: NSRect,
        resizable: BernWindowResizable,
        edgeThickness: CGFloat = BernBorderlessResizeOverlayView.edgeThickness,
        cornerThickness: CGFloat = BernBorderlessResizeOverlayView.cornerThickness
    ) -> ResizeEdge {
        guard resizable != .none, bounds.width > 0, bounds.height > 0, bounds.contains(point) else {
            return []
        }
        let allowH = resizable == .both || resizable == .horizontal
        let allowV = resizable == .both || resizable == .vertical
        let nearLeft = allowH && point.x <= bounds.minX + edgeThickness
        let nearRight = allowH && point.x >= bounds.maxX - edgeThickness
        let nearBottom = allowV && point.y <= bounds.minY + edgeThickness
        let nearTop = allowV && point.y >= bounds.maxY - edgeThickness
        guard nearLeft || nearRight || nearBottom || nearTop else {
            return []
        }
        var edge: ResizeEdge = []
        if nearLeft || (allowH && (nearTop || nearBottom) && point.x <= bounds.minX + cornerThickness) {
            edge.insert(.left)
        } else if nearRight || (allowH && (nearTop || nearBottom) && point.x >= bounds.maxX - cornerThickness) {
            edge.insert(.right)
        }
        if nearBottom || (allowV && (nearLeft || nearRight) && point.y <= bounds.minY + cornerThickness) {
            edge.insert(.bottom)
        } else if nearTop || (allowV && (nearLeft || nearRight) && point.y >= bounds.maxY - cornerThickness) {
            edge.insert(.top)
        }
        return edge
    }

    static func resizedFrame(
        startFrame: NSRect,
        startMouse: NSPoint,
        currentMouse: NSPoint,
        edge: ResizeEdge,
        limits: BernWindowPlatform.ResizeLimits
    ) -> NSRect {
        guard !edge.isEmpty, limits.resizable != .none else { return startFrame }
        let dx = currentMouse.x - startMouse.x
        let dy = currentMouse.y - startMouse.y
        let minW = max(1, limits.minWidth ?? 40)
        let maxW = max(minW, limits.maxWidth ?? CGFloat.greatestFiniteMagnitude)
        let minH = max(1, limits.minHeight ?? 40)
        let maxH = max(minH, limits.maxHeight ?? CGFloat.greatestFiniteMagnitude)
        let allowH = limits.resizable == .both || limits.resizable == .horizontal
        let allowV = limits.resizable == .both || limits.resizable == .vertical

        var x = startFrame.origin.x
        var y = startFrame.origin.y
        var w = startFrame.width
        var h = startFrame.height

        if allowH {
            if edge.contains(.right) {
                w = min(max(startFrame.width + dx, minW), maxW)
            } else if edge.contains(.left) {
                let newW = min(max(startFrame.width - dx, minW), maxW)
                x = startFrame.maxX - newW
                w = newW
            }
        }
        if allowV {
            if edge.contains(.top) {
                h = min(max(startFrame.height + dy, minH), maxH)
            } else if edge.contains(.bottom) {
                let newH = min(max(startFrame.height - dy, minH), maxH)
                y = startFrame.maxY - newH
                h = newH
            }
        }
        return NSRect(x: x, y: y, width: w, height: h)
    }

    override var mouseDownCanMoveWindow: Bool { false }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func accessibilityIsIgnored() -> Bool { true }

    override func hitTest(_ point: NSPoint) -> NSView? {
        guard !isHidden, bounds.width > 0, bounds.height > 0 else { return nil }
        let local = convert(point, from: superview)
        let edge = Self.hitEdge(at: local, in: bounds, resizable: resizeLimits.resizable)
        return edge.isEmpty ? nil : self
    }

    override func updateTrackingAreas() {
        super.updateTrackingAreas()
        if let tracking { removeTrackingArea(tracking) }
        let area = NSTrackingArea(
            rect: .zero,
            options: [.mouseEnteredAndExited, .mouseMoved, .activeAlways, .inVisibleRect],
            owner: self,
            userInfo: nil
        )
        addTrackingArea(area)
        tracking = area
    }

    override func mouseMoved(with event: NSEvent) {
        let local = convert(event.locationInWindow, from: nil)
        let edge = Self.hitEdge(at: local, in: bounds, resizable: resizeLimits.resizable)
        applyCursor(for: edge)
    }

    override func mouseEntered(with event: NSEvent) {
        mouseMoved(with: event)
    }

    override func mouseExited(with event: NSEvent) {
        if activeEdge.isEmpty {
            applyCursor(for: [])
        }
    }

    override func mouseDown(with event: NSEvent) {
        guard let window else { return }
        let local = convert(event.locationInWindow, from: nil)
        let edge = Self.hitEdge(at: local, in: bounds, resizable: resizeLimits.resizable)
        guard !edge.isEmpty else { return }
        activeEdge = edge
        startMouse = NSEvent.mouseLocation
        startFrame = window.frame
        applyCursor(for: edge)
    }

    override func mouseDragged(with event: NSEvent) {
        guard !activeEdge.isEmpty, let window else { return }
        let next = Self.resizedFrame(
            startFrame: startFrame,
            startMouse: startMouse,
            currentMouse: NSEvent.mouseLocation,
            edge: activeEdge,
            limits: resizeLimits
        )
        if window.frame != next {
            window.setFrame(next, display: true)
        }
    }

    override func mouseUp(with event: NSEvent) {
        guard !activeEdge.isEmpty else { return }
        activeEdge = []
        onResizeEnd?()
        let local = convert(event.locationInWindow, from: nil)
        applyCursor(for: Self.hitEdge(at: local, in: bounds, resizable: resizeLimits.resizable))
    }

    private func applyCursor(for edge: ResizeEdge) {
        guard !edge.isEmpty else {
            if showingResizeCursor {
                showingResizeCursor = false
                NSCursor.arrow.set()
            }
            return
        }
        showingResizeCursor = true
        if #available(macOS 15.0, *) {
            let position: NSCursor.FrameResizePosition? = {
                switch edge {
                case [.top, .left]: return .topLeft
                case [.top, .right]: return .topRight
                case [.bottom, .left]: return .bottomLeft
                case [.bottom, .right]: return .bottomRight
                case .left: return .left
                case .right: return .right
                case .top: return .top
                case .bottom: return .bottom
                default: return nil
                }
            }()
            if let position {
                NSCursor.frameResize(position: position, directions: .all).set()
                return
            }
        }
        if edge.contains(.left) || edge.contains(.right) {
            NSCursor.resizeLeftRight.set()
        } else {
            NSCursor.resizeUpDown.set()
        }
    }
}

/// Delegate bridging native `NSPopover` lifecycle events back to `BernFloatingPanelController`.
@MainActor
private final class BernStatusPopoverDelegate: NSObject, NSPopoverDelegate {
    weak var owner: BernFloatingPanelController?

    init(owner: BernFloatingPanelController) {
        self.owner = owner
    }

    func popoverWillClose(_ notification: Notification) {
        owner?.handlePopoverWillClose()
    }

    func popoverDidClose(_ notification: Notification) {
        owner?.handlePopoverDidClose()
    }
}

/// Manages one standalone macOS floating or multi-instance `NSPanel`, or a native
/// `NSPopover` when hosting `StatusItem(panel:)`.
@MainActor
final class BernFloatingPanelController {
    let spec: BernFloatingPanelSpec
    let context: BernWindowContext
    private(set) var panel: BernFloatingPanel?
    private var statusPopover: NSPopover?
    private var popoverDelegate: BernStatusPopoverDelegate?
    private weak var popoverAnchorButton: NSStatusBarButton?
    private var globalDismissMonitor: Any?
    private var closingPopoverProgrammatically = false
    private var hostingView: NSHostingView<AnyView>?
    private var resizeOverlay: BernBorderlessResizeOverlayView?
    private let contentFactory: @MainActor (BernWindowContext) -> AnyView
    private var dynamicConfig = BernFloatingPanelDynamicConfig()
    private var appliedDynamicInitial = false

    var isVisible: Bool {
        if spec.isStatusPanel {
            return (statusPopover?.isShown ?? false) && !closingPopoverProgrammatically
        }
        return panel?.isVisible ?? false
    }

    var window: NSWindow? {
        if spec.isStatusPanel {
            return statusPopover?.contentViewController?.view.window
        }
        return panel
    }

    init(
        spec: BernFloatingPanelSpec,
        sessions: @MainActor () -> [any BernSessionState],
        content: @escaping @MainActor (BernWindowContext) -> AnyView
    ) {
        self.spec = spec
        self.context = BernWindowContext(
            kind: spec.kind,
            kindID: spec.kindID,
            key: spec.key,
            isSettings: false,
            isAttached: false,
            sessions: sessions()
        )
        self.contentFactory = content
        self.context.platform.floatingPanel = self
    }

    static func initialFrame(
        size: NSSize,
        anchorFrame: NSRect?,
        visibleFrame: NSRect,
        cascadeIndex: Int,
        cascadeStep: CGFloat = 28
    ) -> NSRect {
        let w = min(max(1, size.width), max(1, visibleFrame.width))
        let h = min(max(1, size.height), max(1, visibleFrame.height))
        let baseX: CGFloat
        let baseY: CGFloat
        if let anchor = anchorFrame {
            baseX = anchor.midX + 40 - w / 2
            baseY = anchor.midY - h / 2
        } else {
            baseX = visibleFrame.midX + 40 - w / 2
            baseY = visibleFrame.midY - h / 2
        }
        let step = CGFloat(max(0, cascadeIndex)) * cascadeStep
        let x = min(max(baseX + step, visibleFrame.minX), max(visibleFrame.minX, visibleFrame.maxX - w))
        let y = min(max(baseY - step, visibleFrame.minY), max(visibleFrame.minY, visibleFrame.maxY - h))
        return NSRect(x: x, y: y, width: w, height: h)
    }

    static func styleMask(borderless: Bool, noActivate: Bool) -> NSWindow.StyleMask {
        if borderless {
            return noActivate ? [.borderless, .resizable, .nonactivatingPanel] : [.borderless, .resizable]
        }
        return noActivate
            ? [.titled, .closable, .resizable, .utilityWindow, .nonactivatingPanel]
            : [.titled, .closable, .resizable]
    }

    func show(
        cascadeIndex: Int = 0,
        anchorBelow: NSRect? = nil,
        anchorScreen: NSScreen? = nil,
        activateForStatusPanel: Bool = false
    ) {
        let panel = ensurePanel(
            cascadeIndex: cascadeIndex,
            anchorBelow: anchorBelow,
            anchorScreen: anchorScreen
        )
        applyConfiguration(on: panel, animateHeight: false)
        if let anchorBelow {
            let visible = (anchorScreen ?? panel.screen ?? NSScreen.main ?? NSScreen.screens.first)?.visibleFrame
                ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
            let anchored = BernStatusArea.anchoredFrame(
                size: panel.frame.size,
                anchorRect: anchorBelow,
                visibleFrame: visible
            )
            panel.setFrame(anchored, display: false)
        }
        BernHost.shared.windowOpened(context)
        if activateForStatusPanel {
            if !spec.noActivate || panel.hidesOnDeactivate {
                NSApplication.shared.activate()
                panel.makeKeyAndOrderFront(nil)
            } else {
                panel.orderFront(nil)
            }
        } else {
            bringToFront()
        }
    }

    func bringToFront() {
        guard let panel else { return }
        if spec.noActivate {
            panel.orderFront(nil)
        } else {
            panel.makeKeyAndOrderFront(nil)
            if !spec.isUtility {
                NSApplication.shared.activate()
            }
        }
    }

    func showPopover(from button: NSStatusBarButton) {
        if let existing = statusPopover, existing.isShown {
            return
        }
        let popover = statusPopover ?? NSPopover()
        popover.behavior = .transient
        popover.animates = true
        popover.contentSize = popoverTargetSize()
        applyPopoverAppearance(on: popover)
        if popover.contentViewController == nil {
            let hostingController = NSHostingController(rootView: contentFactory(context))
            hostingController.sizingOptions = []
            popover.contentViewController = hostingController
        }
        let delegate = popoverDelegate ?? BernStatusPopoverDelegate(owner: self)
        popoverDelegate = delegate
        popover.delegate = delegate
        statusPopover = popover
        popoverAnchorButton = button
        closingPopoverProgrammatically = false

        popover.show(relativeTo: button.bounds, of: button, preferredEdge: .minY)
        button.highlight(true)
        if let popoverWindow = popover.contentViewController?.view.window {
            popoverWindow.collectionBehavior.insert([.canJoinAllSpaces, .fullScreenAuxiliary])
            context.found(popoverWindow)
        }
        BernHost.shared.windowOpened(context)
        installGlobalDismissMonitor()
    }

    private func popoverTargetSize() -> NSSize {
        var size = defaultSize()
        if let dynH = dynamicConfig.dynamicHeight, dynH.isFinite, dynH > 0 {
            var h = CGFloat(dynH)
            if let minH = spec.minHeight { h = max(h, CGFloat(minH)) }
            if let maxH = spec.maxHeight { h = min(h, CGFloat(maxH)) }
            size.height = max(1, h)
        }
        return size
    }

    private func installGlobalDismissMonitor() {
        removeGlobalDismissMonitor()
        globalDismissMonitor = NSEvent.addGlobalMonitorForEvents(
            matching: [.leftMouseDown, .rightMouseDown]
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.handleGlobalOutsideClick()
            }
        }
    }

    private func removeGlobalDismissMonitor() {
        if let monitor = globalDismissMonitor {
            NSEvent.removeMonitor(monitor)
            globalDismissMonitor = nil
        }
    }

    private func handleGlobalOutsideClick() {
        guard let popover = statusPopover, popover.isShown else { return }
        let mouse = NSEvent.mouseLocation
        if let popoverWindow = popover.contentViewController?.view.window,
           popoverWindow.frame.contains(mouse)
        {
            return
        }
        if let buttonWindow = popoverAnchorButton?.window,
           buttonWindow.frame.contains(mouse)
        {
            BernStatusArea.notePopoverClosedByStatusButton()
        }
        popover.performClose(nil)
    }

    fileprivate func handlePopoverWillClose() {
        if !closingPopoverProgrammatically,
           let buttonWindow = popoverAnchorButton?.window,
           buttonWindow.frame.contains(NSEvent.mouseLocation)
        {
            BernStatusArea.notePopoverClosedByStatusButton()
        }
    }

    fileprivate func handlePopoverDidClose() {
        removeGlobalDismissMonitor()
        popoverAnchorButton?.highlight(false)
        popoverAnchorButton = nil
        BernHost.shared.windowClosed(context)
    }

    private func applyPopoverAppearance(on popover: NSPopover) {
        let mode = (dynamicConfig.appearance ?? "").trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        switch mode {
        case "dark":
            popover.appearance = NSAppearance(named: .darkAqua)
        case "light":
            popover.appearance = NSAppearance(named: .aqua)
        default:
            popover.appearance = nil
        }
    }

    func updateDynamic(_ config: BernFloatingPanelDynamicConfig, animateHeight: Bool) {
        if appliedDynamicInitial && dynamicConfig == config {
            return
        }
        let heightChanged = dynamicConfig.dynamicHeight != config.dynamicHeight
        let appearanceChanged = dynamicConfig.appearance != config.appearance
        dynamicConfig = config
        if spec.isStatusPanel {
            if let popover = statusPopover {
                if heightChanged {
                    popover.contentSize = popoverTargetSize()
                }
                if appearanceChanged {
                    applyPopoverAppearance(on: popover)
                }
            }
            return
        }
        guard let panel else { return }
        applyConfiguration(on: panel, animateHeight: animateHeight && heightChanged)
    }

    func close() {
        if spec.isStatusPanel {
            removeGlobalDismissMonitor()
            popoverAnchorButton?.highlight(false)
            if let popover = statusPopover, popover.isShown {
                closingPopoverProgrammatically = true
                popover.performClose(nil)
            } else {
                BernHost.shared.windowClosed(context)
            }
            return
        }
        if let panel {
            context.platform.cancelPendingEdgeSnap()
            context.platform.savePersistedFrameNow(panel, kindID: context.persistFrameID)
            context.platform.hideAttachedPanelsForHostClose()
            context.setHovered(false)
            panel.orderOut(nil)
            panel.close()
        }
        BernHost.shared.windowClosed(context)
    }

    func cleanupAfterClose() {
        context.isReleased = true
        context.platform.cancelPendingEdgeSnap()
        context.platform.isManualDragging = false
        removeGlobalDismissMonitor()
        popoverAnchorButton?.highlight(false)
        popoverAnchorButton = nil
        statusPopover?.delegate = nil
        statusPopover?.contentViewController = nil
        statusPopover = nil
        popoverDelegate = nil
        for observer in context.platform.observers {
            NotificationCenter.default.removeObserver(observer)
        }
        context.platform.observers.removeAll()
        context.platform.visibility = nil
        resizeOverlay?.onResizeEnd = nil
        resizeOverlay = nil
        panel?.contentView = nil
        hostingView = nil
        panel = nil
        context.platform.floatingPanel = nil
    }

    private func defaultSize() -> NSSize {
        var w = CGFloat(spec.width ?? spec.minWidth ?? 320)
        var h = CGFloat(spec.height ?? spec.minHeight ?? 240)
        if let minW = spec.minWidth { w = max(w, CGFloat(minW)) }
        if let maxW = spec.maxWidth { w = min(w, CGFloat(maxW)) }
        if let minH = spec.minHeight { h = max(h, CGFloat(minH)) }
        if let maxH = spec.maxHeight { h = min(h, CGFloat(maxH)) }
        return NSSize(width: max(1, w), height: max(1, h))
    }

    private func ensurePanel(
        cascadeIndex: Int,
        anchorBelow: NSRect? = nil,
        anchorScreen: NSScreen? = nil
    ) -> BernFloatingPanel {
        if let panel { return panel }
        let initialSize = defaultSize()
        let anchorWindow = BernHost.shared.windows[BernHost.shared.primary]?.nsWindow
            ?? NSApplication.shared.mainWindow
        let screen = anchorScreen ?? anchorWindow?.screen ?? NSScreen.main ?? NSScreen.screens.first
        let visible = screen?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let frame: NSRect
        if let anchorBelow {
            frame = BernStatusArea.anchoredFrame(
                size: initialSize,
                anchorRect: anchorBelow,
                visibleFrame: visible
            )
        } else {
            frame = Self.initialFrame(
                size: initialSize,
                anchorFrame: anchorWindow?.frame,
                visibleFrame: visible,
                cascadeIndex: cascadeIndex
            )
        }
        let created = BernFloatingPanel(
            contentRect: frame,
            styleMask: Self.styleMask(borderless: spec.borderless, noActivate: spec.noActivate),
            backing: .buffered,
            defer: false
        )
        created.title = BernText.string(spec.titleKey)
        created.becomesKeyOnlyIfNeeded = spec.noActivate
        created.isFloatingPanel = spec.isUtility || (spec.initialAlwaysOnTop == true)
        created.hidesOnDeactivate = false
        created.worksWhenModal = true
        created.isReleasedWhenClosed = false
        created.hasShadow = true
        created.isMovableByWindowBackground = spec.borderless ? !spec.hasDragArea : (spec.isUtility && !spec.hasDragArea)
        if spec.borderless {
            created.isOpaque = false
            created.backgroundColor = .clear
            created.titleVisibility = .hidden
            created.titlebarAppearsTransparent = true
        }
        if spec.skipTaskbar {
            created.collectionBehavior.insert(.ignoresCycle)
            created.isExcludedFromWindowsMenu = true
        }

        let container = NSView(frame: NSRect(origin: .zero, size: frame.size))
        container.autoresizingMask = [.width, .height]
        container.wantsLayer = true
        container.layer?.backgroundColor = NSColor.clear.cgColor

        let hosting = NSHostingView(rootView: contentFactory(context))
        hosting.sizingOptions = []
        hosting.frame = container.bounds
        hosting.autoresizingMask = [.width, .height]
        hosting.wantsLayer = true
        hosting.layer?.backgroundColor = NSColor.clear.cgColor
        container.addSubview(hosting)

        let limits = BernWindowPlatform.ResizeLimits(
            minWidth: spec.minWidth.map { CGFloat($0) },
            minHeight: spec.minHeight.map { CGFloat($0) },
            maxWidth: spec.maxWidth.map { CGFloat($0) },
            maxHeight: spec.maxHeight.map { CGFloat($0) },
            resizable: spec.resizable
        )
        context.platform.resizeLimits = limits
        context.platform.hoverLeaveDelay = max(0, spec.hoverLeaveDelay ?? 0)
        context.platform.persistFrameEnabled = spec.persistFrame

        if spec.borderless {
            let overlay = BernBorderlessResizeOverlayView(frame: container.bounds)
            overlay.autoresizingMask = [.width, .height]
            overlay.resizeLimits = limits
            overlay.onResizeEnd = { [weak self, weak created] in
                guard let self, let created else { return }
                self.context.platform.savePersistedFrameNow(created, kindID: self.context.persistFrameID)
                self.context.platform.syncAttachedPanels()
                self.context.reportFacts()
            }
            container.addSubview(overlay)
            self.resizeOverlay = overlay
        }

        created.contentView = container
        self.hostingView = hosting
        self.panel = created

        context.found(created)

        let restored = anchorBelow == nil && context.platform.restorePersistedFrameIfNeeded(
            on: created,
            kindID: context.persistFrameID,
            targetFrameHeight: frame.height,
            allowsPersistedHeight: !spec.hasDynamicHeight && (spec.resizable == .both || spec.resizable == .vertical)
        )
        if !restored {
            created.setFrame(frame, display: false)
            if anchorBelow == nil,
               let overlay = BernHost.shared.kinds.first(where: { $0.id == spec.kindID })?.overlay
            {
                BernHost.shared.placeBesideOverlay(created, overlay: overlay)
            }
        }
        context.platform.applySizeLimits(to: created)
        return created
    }

    private func applyConfiguration(on panel: BernFloatingPanel, animateHeight: Bool) {
        let effectiveAlwaysOnTop = dynamicConfig.alwaysOnTop ?? spec.initialAlwaysOnTop
        let effectiveHide = dynamicConfig.hideOnDeactivate ?? spec.initialHideOnDeactivate
        let effectiveSnap = dynamicConfig.snapToEdges ?? spec.initialSnapToEdges ?? false
        context.platform.snapToEdgesEnabled = effectiveSnap
        if !effectiveSnap {
            context.platform.cancelPendingEdgeSnap()
        }
        let wantFloating = spec.isUtility || (effectiveAlwaysOnTop == true)
        if panel.isFloatingPanel != wantFloating {
            panel.isFloatingPanel = wantFloating
        }
        if panel.becomesKeyOnlyIfNeeded != spec.noActivate {
            panel.becomesKeyOnlyIfNeeded = spec.noActivate
        }
        if !panel.worksWhenModal {
            panel.worksWhenModal = true
        }
        let wantMovable = spec.borderless ? !spec.hasDragArea : (spec.isUtility && !spec.hasDragArea)
        if panel.isMovableByWindowBackground != wantMovable {
            panel.isMovableByWindowBackground = wantMovable
        }

        let targetLevel: NSWindow.Level
        var targetBehavior = panel.collectionBehavior
        if let on = effectiveAlwaysOnTop {
            if on {
                targetLevel = .floating
                targetBehavior.insert([.canJoinAllSpaces, .fullScreenAuxiliary])
            } else {
                targetLevel = spec.isUtility ? .floating : .normal
                targetBehavior.remove([.canJoinAllSpaces, .fullScreenAuxiliary])
            }
        } else {
            targetLevel = spec.isUtility ? .floating : .normal
            if spec.isUtility {
                targetBehavior.insert([.canJoinAllSpaces, .fullScreenAuxiliary])
            }
        }
        if spec.skipTaskbar {
            targetBehavior.insert(.ignoresCycle)
            if !panel.isExcludedFromWindowsMenu {
                panel.isExcludedFromWindowsMenu = true
            }
        }
        if panel.level != targetLevel {
            panel.level = targetLevel
        }
        if panel.collectionBehavior != targetBehavior {
            panel.collectionBehavior = targetBehavior
        }

        let wantHide = effectiveHide ?? false
        if panel.hidesOnDeactivate != wantHide {
            panel.hidesOnDeactivate = wantHide
        }

        let normalizedBackdrop = (dynamicConfig.backdrop ?? "")
            .trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased()
        let isTranslucent = normalizedBackdrop == "acrylic" || normalizedBackdrop == "material"
        if isTranslucent || spec.borderless {
            if panel.isOpaque { panel.isOpaque = false }
            if panel.backgroundColor != .clear { panel.backgroundColor = .clear }
            if !panel.hasShadow { panel.hasShadow = true }
        } else if normalizedBackdrop == "solid" {
            if !panel.isOpaque { panel.isOpaque = true }
            if panel.backgroundColor != .windowBackgroundColor { panel.backgroundColor = .windowBackgroundColor }
            if !panel.hasShadow { panel.hasShadow = true }
        }

        if let appearance = dynamicConfig.appearance {
            let targetAppearance: NSAppearance? = switch appearance.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
            case "dark": NSAppearance(named: .darkAqua)
            case "light": NSAppearance(named: .aqua)
            default: nil
            }
            if panel.appearance?.name != targetAppearance?.name {
                panel.appearance = targetAppearance
            }
        }

        if let delay = dynamicConfig.hoverLeaveDelay ?? spec.hoverLeaveDelay {
            context.platform.hoverLeaveDelay = max(0, delay)
        }

        resizeOverlay?.resizeLimits = context.platform.resizeLimits

        if let dynamicHeight = dynamicConfig.dynamicHeight {
            context.platform.applyDynamicHeight(
                dynamicHeight,
                to: panel,
                animate: animateHeight && appliedDynamicInitial
            )
        } else {
            context.platform.applySizeLimits(to: panel)
        }
        appliedDynamicInitial = true
        context.platform.syncAttachedPanels()
    }
}

/// Bridges SwiftUI chrome and reactive window properties to a `BernFloatingPanelController`.
struct BernFloatingPanelBehavior: ViewModifier {
    let context: BernWindowContext
    var isStatusPanel: Bool = false
    var borderless: Bool = false
    var alwaysOnTop: Bool? = nil
    var hideOnDeactivate: Bool? = nil
    var snapToEdges: Bool? = nil
    var backdrop: String? = nil
    var appearance: String? = nil
    var dynamicHeight: Double? = nil
    var hoverLeaveDelay: Double? = nil
    var hasDragArea: Bool = false

    private var borderlessRadius: CGFloat { borderless && !isStatusPanel ? 8 : 0 }

    private var dynamicConfig: BernFloatingPanelDynamicConfig {
        BernFloatingPanelDynamicConfig(
            alwaysOnTop: alwaysOnTop,
            hideOnDeactivate: hideOnDeactivate,
            snapToEdges: snapToEdges,
            backdrop: backdrop,
            appearance: appearance,
            dynamicHeight: dynamicHeight,
            hoverLeaveDelay: hoverLeaveDelay
        )
    }

    func body(content: Content) -> some View {
        let base = content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .modifier(BernWindowAppearanceOverride(appearance: appearance))
            .background {
                if !isStatusPanel || backdrop != nil {
                    BernWindowBackdropView(
                        mode: backdrop,
                        cornerRadius: borderlessRadius,
                        allowBackgroundMove: !hasDragArea
                    )
                        .ignoresSafeArea(.all)
                }
            }
        let styled = Group {
            if borderless && !isStatusPanel {
                base
                    .clipShape(RoundedRectangle(cornerRadius: borderlessRadius, style: .continuous))
                    .overlay {
                        RoundedRectangle(cornerRadius: borderlessRadius, style: .continuous)
                            .strokeBorder(Color(nsColor: .separatorColor).opacity(0.45), lineWidth: 0.5)
                            .allowsHitTesting(false)
                    }
            } else {
                base
            }
        }
        return styled
            .ignoresSafeArea(.all, edges: borderless && !isStatusPanel ? .top : [])
            .onAppear {
                context.platform.floatingPanel?.updateDynamic(dynamicConfig, animateHeight: false)
            }
            .onChange(of: dynamicConfig) { _, next in
                context.platform.floatingPanel?.updateDynamic(next, animateHeight: true)
            }
    }
}

/// Holds the pre-collapse visual pixels of a `NavigationSplitView` while
/// a covering layer hides its sidebar via `.detailOnly` so the sidebar and
/// detail column never visibly snap left or right behind a fading overlay.
struct BernSplitHold: NSViewRepresentable {
    let covered: Bool
    let onHold: @MainActor (Bool) -> Void
    let collapse: @MainActor () -> Void
    let restore: @MainActor () -> Void

    func makeNSView(context: Context) -> HoldView { HoldView() }

    func updateNSView(_ view: HoldView, context: Context) {
        view.update(covered: covered, onHold: onHold, collapse: collapse, restore: restore)
    }

    @MainActor
    final class HoldView: NSView {
        private let imageView = NSImageView()
        private var lastCovered: Bool?
        private var capturedSize = CGSize.zero
        private var generation = 0
        private var onHold: (@MainActor (Bool) -> Void)?

        override init(frame: NSRect) {
            super.init(frame: frame)
            imageView.imageScaling = .scaleAxesIndependently
            imageView.autoresizingMask = [.width, .height]
            imageView.isHidden = true
            addSubview(imageView)
        }
        required init?(coder: NSCoder) { nil }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func accessibilityIsIgnored() -> Bool { true }

        override func layout() {
            super.layout()
            imageView.frame = bounds
            if !imageView.isHidden && bounds.size != capturedSize {
                imageView.isHidden = true
                imageView.image = nil
                let notify = onHold
                DispatchQueue.main.async { notify?(false) }
            }
        }

        func update(
            covered: Bool,
            onHold: @escaping @MainActor (Bool) -> Void,
            collapse: @escaping @MainActor () -> Void,
            restore: @escaping @MainActor () -> Void
        ) {
            self.onHold = onHold
            if lastCovered == nil {
                lastCovered = covered
                if covered {
                    DispatchQueue.main.async { collapse() }
                }
                return
            }
            guard covered != lastCovered else { return }
            lastCovered = covered
            generation += 1
            let token = generation
            if covered {
                if let content = window?.contentView, bounds.width > 0, bounds.height > 0 {
                    imageView.isHidden = true
                    let rect = convert(bounds, to: content).intersection(content.bounds)
                    if rect.width > 0, rect.height > 0,
                       let pixels = content.bitmapImageRepForCachingDisplay(in: rect) {
                        content.cacheDisplay(in: rect, to: pixels)
                        let image = NSImage(size: rect.size)
                        image.addRepresentation(pixels)
                        imageView.image = image
                        imageView.frame = bounds
                        imageView.isHidden = false
                        capturedSize = bounds.size
                    }
                }
                DispatchQueue.main.async {
                    onHold(true)
                    collapse()
                }
            } else {
                DispatchQueue.main.async { restore() }
                // Keep the frozen split view visible across the initial layout
                // pass while NavigationSplitView expands back from .detailOnly.
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) { [weak self] in
                    guard let self, self.generation == token else { return }
                    self.imageView.isHidden = true
                    self.imageView.image = nil
                    onHold(false)
                }
            }
        }
    }
}

/// Restores and persists the native `NSSplitView` sidebar divider position for
/// `Sidebar(persist_width: true)` without replacing `NavigationSplitView`.
struct BernSplitWidthObserver: NSViewRepresentable {
    let persistKey: String
    let collapsed: Bool
    let covered: Bool

    func makeNSView(context: Context) -> ObserverView { ObserverView() }

    func updateNSView(_ view: ObserverView, context: Context) {
        view.update(persistKey: persistKey, collapsed: collapsed, covered: covered)
    }

    static func dismantleNSView(_ view: ObserverView, coordinator: ()) {
        view.teardown()
    }

    @MainActor
    final class ObserverView: NSView {
        private var persistKey: String = ""
        private var collapsed = false
        private var covered = false
        private var hasRestored = false
        private var isRestoring = false
        private var findAttempts = 0
        private var lastSavedWidth: CGFloat? = nil
        private weak var observedSplitView: NSSplitView?
        private var resizeObserver: NSObjectProtocol?
        private var debounceTimer: Timer?

        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func accessibilityIsIgnored() -> Bool { true }

        override func viewWillMove(toWindow newWindow: NSWindow?) {
            if newWindow == nil {
                teardown()
            }
            super.viewWillMove(toWindow: newWindow)
        }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            findAttempts = 0
            attachAndRestoreIfNeeded()
        }

        func teardown() {
            debounceTimer?.invalidate()
            debounceTimer = nil
            if let observer = resizeObserver {
                NotificationCenter.default.removeObserver(observer)
                resizeObserver = nil
            }
            observedSplitView = nil
        }

        func update(persistKey: String, collapsed: Bool, covered: Bool) {
            if self.persistKey != persistKey {
                self.persistKey = persistKey
                self.hasRestored = false
                self.lastSavedWidth = nil
                debounceTimer?.invalidate()
                debounceTimer = nil
            }
            self.collapsed = collapsed
            self.covered = covered
            if collapsed || covered {
                debounceTimer?.invalidate()
                debounceTimer = nil
            }
            findAttempts = 0
            attachAndRestoreIfNeeded()
        }

        private func findSplitView() -> NSSplitView? {
            var ancestor = superview
            while let current = ancestor {
                if let split = current as? NSSplitView {
                    return split
                }
                ancestor = current.superview
            }
            if let host = superview, let found = Self.descendantSplitView(in: host) {
                return found
            }
            if let content = window?.contentView {
                return Self.descendantSplitView(in: content)
            }
            return nil
        }

        private static func descendantSplitView(in root: NSView) -> NSSplitView? {
            if let split = root as? NSSplitView {
                return split
            }
            for child in root.subviews {
                if let found = descendantSplitView(in: child) {
                    return found
                }
            }
            return nil
        }

        private func attachAndRestoreIfNeeded() {
            guard !persistKey.isEmpty, window != nil else { return }
            guard let splitView = findSplitView() else {
                if findAttempts < 10 {
                    findAttempts += 1
                    DispatchQueue.main.async { [weak self] in
                        self?.attachAndRestoreIfNeeded()
                    }
                }
                return
            }
            findAttempts = 0
            if observedSplitView !== splitView {
                if let observer = resizeObserver {
                    NotificationCenter.default.removeObserver(observer)
                    resizeObserver = nil
                }
                observedSplitView = splitView
                resizeObserver = NotificationCenter.default.addObserver(
                    forName: NSSplitView.didResizeSubviewsNotification,
                    object: splitView,
                    queue: .main
                ) { [weak self] _ in
                    MainActor.assumeIsolated {
                        self?.handleSplitResize()
                    }
                }
            }
            guard !hasRestored, !collapsed, !covered else { return }
            guard splitView.arrangedSubviews.count >= 2 else { return }
            let sidebarView = splitView.arrangedSubviews[0]
            guard !splitView.isSubviewCollapsed(sidebarView) else { return }
            hasRestored = true
            if let saved = BernSplitViewPersistence.savedWidth(forKey: persistKey) {
                lastSavedWidth = saved
                isRestoring = true
                DispatchQueue.main.async { [weak self, weak splitView] in
                    guard let self else { return }
                    guard let splitView,
                          !self.collapsed,
                          !self.covered,
                          splitView.arrangedSubviews.count >= 2,
                          !splitView.isSubviewCollapsed(splitView.arrangedSubviews[0])
                    else {
                        self.isRestoring = false
                        return
                    }
                    if abs(splitView.arrangedSubviews[0].frame.width - saved) >= 1.0 {
                        splitView.setPosition(saved, ofDividerAt: 0)
                    }
                    DispatchQueue.main.async { [weak self] in
                        self?.isRestoring = false
                    }
                }
            } else {
                let current = sidebarView.frame.width.rounded()
                if current >= BernSplitViewPersistence.minWidth && current <= BernSplitViewPersistence.maxWidth {
                    lastSavedWidth = current
                }
            }
        }

        private func handleSplitResize() {
            guard hasRestored, !isRestoring, !collapsed, !covered,
                  !persistKey.isEmpty,
                  let splitView = observedSplitView,
                  splitView.window != nil,
                  splitView.arrangedSubviews.count >= 2
            else { return }
            let sidebarView = splitView.arrangedSubviews[0]
            guard !splitView.isSubviewCollapsed(sidebarView) else { return }
            let width = sidebarView.frame.width.rounded()
            guard width >= BernSplitViewPersistence.minWidth && width <= BernSplitViewPersistence.maxWidth else {
                return
            }
            if let last = lastSavedWidth, abs(last - width) < 1.0 {
                return
            }
            debounceTimer?.invalidate()
            debounceTimer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: false) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self else { return }
                    self.debounceTimer = nil
                    guard !self.collapsed, !self.covered, !self.isRestoring,
                          !self.persistKey.isEmpty,
                          let sv = self.observedSplitView,
                          sv.window != nil,
                          sv.arrangedSubviews.count >= 2,
                          !sv.isSubviewCollapsed(sv.arrangedSubviews[0])
                    else { return }
                    let finalWidth = sv.arrangedSubviews[0].frame.width.rounded()
                    guard finalWidth >= BernSplitViewPersistence.minWidth
                        && finalWidth <= BernSplitViewPersistence.maxWidth
                    else { return }
                    if let last = self.lastSavedWidth, abs(last - finalWidth) < 1.0 {
                        return
                    }
                    self.lastSavedWidth = finalWidth
                    BernSplitViewPersistence.saveWidth(finalWidth, forKey: self.persistKey)
                }
            }
        }
    }
}

private struct BernPointerVisibility: ViewModifier {
    let hidden: Bool

    func body(content: Content) -> some View {
        if #available(macOS 15.0, *) {
            content.pointerVisibility(hidden ? .hidden : .automatic)
        } else {
            content
        }
    }
}

/// Watches input in one window and turns its `idle` on after a quiet spell.
@MainActor
final class BernEventMonitor {
    private var monitor: Any?
    private var timer: Timer?
    private weak var context: BernWindowContext?
    private var lastActivity = ProcessInfo.processInfo.systemUptime
    private var lastMouseLocation: NSPoint?

    func start(context: BernWindowContext, after seconds: Double) {
        stop()
        self.context = context
        lastMouseLocation = NSEvent.mouseLocation
        context.platform.nsWindow?.acceptsMouseMovedEvents = true
        let events: NSEvent.EventTypeMask = [
            .mouseMoved, .mouseExited, .leftMouseDown, .rightMouseDown, .otherMouseDown,
            .leftMouseDragged, .scrollWheel, .keyDown,
        ]
        monitor = NSEvent.addLocalMonitorForEvents(matching: events) { [weak self] event in
            MainActor.assumeIsolated {
                self?.handle(event: event, after: seconds)
            }
            return event
        }
        context.idleAreasChanged = { [weak self, weak context] in
            guard let context else { return }
            // Hover registration changes with layout and drawing updates too;
            // it is not input and must not wake an already idle window.
            self?.reset(context, after: seconds, activity: false)
        }
        context.wakeIdle = { [weak self] in
            self?.activity(after: seconds)
        }
        reset(context, after: seconds)
    }

    func stop() {
        if let monitor {
            NSEvent.removeMonitor(monitor)
        }
        monitor = nil
        lastMouseLocation = nil
        // A change of the areas does not start counting again while off.
        context?.idleAreasChanged = nil
        context?.wakeIdle = nil
        context = nil
        timer?.invalidate()
        timer = nil
    }

    /// Handles one local input event for this window; `quiet` shortcuts
    /// neither wake an idle window nor postpone its countdown.
    func handle(event: NSEvent, after seconds: Double) {
        guard let context, event.window === context.platform.nsWindow else { return }
        if event.type == .mouseExited {
            reset(context, after: seconds, activity: false)
            return
        }
        if event.type == .mouseMoved {
            let mouseLocation = NSEvent.mouseLocation
            if let last = lastMouseLocation,
               abs(mouseLocation.x - last.x) < 0.5,
               abs(mouseLocation.y - last.y) < 0.5,
               event.deltaX == 0,
               event.deltaY == 0 {
                return
            }
            lastMouseLocation = mouseLocation
        }
        if event.type == .keyDown {
            let editing = context.platform.nsWindow?.firstResponder is NSTextView
            let quiet = !BernShortcuts.isRecording && context.quietShortcuts.contains { entry in
                guard entry.enabled, let shortcut = entry.shortcut else { return false }
                if editing && shortcut.modifiers.isDisjoint(with: [.command, .control, .option]) {
                    return false
                }
                return BernShortcuts.matches(event: event, shortcut: shortcut)
            }
            if quiet { return }
        }
        activity(after: seconds)
    }

    /// The input monitor calls this only for an event in this window.
    func activity(after seconds: Double) {
        guard let context else { return }
        reset(context, after: seconds)
    }

    private func reset(_ context: BernWindowContext, after seconds: Double, activity: Bool = true) {
        // A redraw can make the native hover tracker leave and re-enter even
        // without a pointer event. Only actual input may wake the window.
        if !activity && context.idle { return }
        if activity { lastActivity = ProcessInfo.processInfo.systemUptime }
        context.platform.nsWindow?.acceptsMouseMovedEvents = true
        if context.idle {
            withAnimation(.easeOut(duration: 0.22)) { context.idle = false }
        }
        timer?.invalidate()
        timer = nil
        // With `idle_area`s on screen, a pointer resting over one counts
        // for that area's seconds; over a non-idle area inside the window
        // it stays awake; once the pointer leaves the window it falls back
        // to the window's `idle_after` seconds.
        var wait = seconds
        if !context.idleAreas.isEmpty {
            if let area = context.idleAreasHovered.values.min() {
                wait = area
            } else {
                let inside = context.pointerInsideWindow
                    || (context.platform.nsWindow.map { $0.frame.contains(NSEvent.mouseLocation) } ?? false)
                if inside { return }
            }
        }
        // Eligibility changes do not postpone the input deadline either:
        // frequent redraws must still let an awake window become idle.
        let remaining = max(0, wait - (ProcessInfo.processInfo.systemUptime - lastActivity))
        timer = Timer.scheduledTimer(withTimeInterval: remaining, repeats: false) { [weak context] _ in
            MainActor.assumeIsolated {
                guard let context else { return }
                if context.platform.nsWindow?.attachedSheet != nil || context.popoverOwner != nil || context.platform.nsWindow?.firstResponder is NSTextView || NSApp.mainMenu?.highlightedItem != nil {
                    self.reset(context, after: seconds)
                } else { withAnimation(.easeInOut(duration: 0.22)) { context.idle = true } }
            }
        }
    }
}

/// `submit: clear`: the field gives the keyboard back to its window.
/// Marks a region that drags its enclosing window without intercepting clicks
/// on interactive SwiftUI controls placed above it.
struct BernWindowDragArea: ViewModifier {
    func body(content: Content) -> some View {
        content
            .contentShape(Rectangle())
            .background(BernWindowDragAreaView())
    }
}

struct BernWindowDragAreaView: NSViewRepresentable {
    func makeNSView(context: Context) -> DragView { DragView() }
    func updateNSView(_ view: DragView, context: Context) {}

    @MainActor
    final class DragView: NSView {
        override var mouseDownCanMoveWindow: Bool { true }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        private var manualDragging = false
        private var didDrag = false
        private var dragStartMouse = NSPoint.zero
        private var dragStartOrigin = NSPoint.zero
        private weak var draggingWindow: NSWindow? = nil

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window == nil, manualDragging {
                if let prev = draggingWindow,
                   let ctx = BernWindowPlatform.context(for: prev)
                {
                    ctx.platform.isManualDragging = false
                }
                manualDragging = false
                didDrag = false
                draggingWindow = nil
            }
        }

        override func mouseDown(with event: NSEvent) {
            guard let window else {
                super.mouseDown(with: event)
                return
            }
            if event.clickCount == 2 {
                BernWindowPlatform.performTitlebarDoubleClick(on: window)
                return
            }
            if let ctx = BernWindowPlatform.context(for: window),
               ctx.platform.canSnapWindow(window)
            {
                ctx.platform.cancelPendingEdgeSnap()
                ctx.platform.isManualDragging = true
                manualDragging = true
                didDrag = false
                draggingWindow = window
                dragStartMouse = NSEvent.mouseLocation
                dragStartOrigin = window.frame.origin
                return
            }
            window.performDrag(with: event)
            BernWindowPlatform.finishEdgeSnap(for: window)
        }

        override func mouseDragged(with event: NSEvent) {
            guard manualDragging, let window else {
                super.mouseDragged(with: event)
                return
            }
            let now = NSEvent.mouseLocation
            let dx = now.x - dragStartMouse.x
            let dy = now.y - dragStartMouse.y
            if !didDrag && abs(dx) <= 0.5 && abs(dy) <= 0.5 {
                return
            }
            didDrag = true
            let rawOrigin = NSPoint(
                x: dragStartOrigin.x + dx,
                y: dragStartOrigin.y + dy
            )
            let proposedFrame = NSRect(origin: rawOrigin, size: window.frame.size)
            let nextOrigin = BernWindowPlatform.snappedOrigin(for: proposedFrame, window: window) ?? rawOrigin
            if abs(window.frame.origin.x - nextOrigin.x) > 0.5 || abs(window.frame.origin.y - nextOrigin.y) > 0.5 {
                window.setFrameOrigin(nextOrigin)
            }
        }

        override func mouseUp(with event: NSEvent) {
            guard manualDragging else {
                super.mouseUp(with: event)
                return
            }
            let moved = didDrag
            let targetWindow = window ?? draggingWindow
            manualDragging = false
            didDrag = false
            draggingWindow = nil
            if let targetWindow {
                if let ctx = BernWindowPlatform.context(for: targetWindow) {
                    ctx.platform.isManualDragging = false
                }
                if moved {
                    BernWindowPlatform.finishEdgeSnap(for: targetWindow)
                }
            }
        }
    }
}

@MainActor
func bernEndEditing() {
    NSApp.keyWindow?.makeFirstResponder(nil)
}

private struct BernFocusRegionKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var bernInFocusRegion: Bool {
        get { self[BernFocusRegionKey.self] }
        set { self[BernFocusRegionKey.self] = newValue }
    }
}

/// Owns outside presses while a descendant text field is editing. The region
/// includes companion controls such as Send, which keep their normal behavior.
struct BernFocusRegion: ViewModifier {
    func body(content: Content) -> some View {
        content.environment(\.bernInFocusRegion, true)
            .background(BernFocusRegionPress())
    }
}

struct BernFocusRegionPress: NSViewRepresentable {
    func makeNSView(context: Context) -> Observer { Observer() }
    func updateNSView(_ view: Observer, context: Context) {}
    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    @MainActor final class Observer: NSView {
        private var monitor: Any?
        private var swallowedRelease: NSEvent.EventType?
        private var swallowedDrag: NSEvent.EventType?
        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [
                .leftMouseDown, .leftMouseUp, .leftMouseDragged,
                .rightMouseDown, .rightMouseUp, .rightMouseDragged
            ]) { [weak self] event in
                let consumed = MainActor.assumeIsolated { self?.consume(event) ?? false }
                return consumed ? nil : event
            }
        }

        func consume(_ event: NSEvent) -> Bool {
            guard let window, event.window === window else { return false }
            if event.type == swallowedRelease {
                swallowedRelease = nil
                swallowedDrag = nil
                return true
            }
            if event.type == swallowedDrag { return true }
            guard event.type == .leftMouseDown || event.type == .rightMouseDown else { return false }
            swallowedRelease = nil
            swallowedDrag = nil
            guard !isHiddenOrHasHiddenAncestor,
                  let editor = window.firstResponder as? NSTextView else { return false }
            // An NSTextField's editor is shared by the window; its delegate is
            // the field whose geometry identifies the editing region.
            let field = (editor.delegate as? NSView) ?? editor
            guard field.window === window,
                  bounds.contains(convert(NSPoint(x: field.bounds.midX, y: field.bounds.midY), from: field)),
                  !bounds.contains(convert(event.locationInWindow, from: nil)) else { return false }
            swallowedRelease = event.type == .leftMouseDown ? .leftMouseUp : .rightMouseUp
            swallowedDrag = event.type == .leftMouseDown ? .leftMouseDragged : .rightMouseDragged
            window.makeFirstResponder(nil)
            return true
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            swallowedRelease = nil
            swallowedDrag = nil
        }
    }
}

/// A message composer relinquishes the keyboard on an outside press,
/// without submitting or clearing its draft. Keep the event for its target.
struct BernComposerFocus: ViewModifier {
    var autoFocus: Bool = false
    @FocusState private var focused: Bool
    @State private var didAutoFocus = false
    @Environment(\.bernInFocusRegion) private var inRegion

    func body(content: Content) -> some View {
        content.focused($focused)
            .background(BernComposerOutsidePress(active: focused && !inRegion) { focused = false })
            .onAppear {
                guard autoFocus, !didAutoFocus else { return }
                didAutoFocus = true
                DispatchQueue.main.async { focused = true }
            }
    }
}

struct BernComposerOutsidePress: NSViewRepresentable {
    let active: Bool
    let dismiss: () -> Void

    func makeNSView(context: Context) -> Observer { Observer() }

    func updateNSView(_ view: Observer, context: Context) {
        view.active = active
        view.dismiss = dismiss
    }

    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    @MainActor final class Observer: NSView {
        var active = false
        var dismiss: (() -> Void)?
        private var monitor: Any?

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .rightMouseDown]) { [weak self] event in
                MainActor.assumeIsolated { self?.handle(event) }
                return event
            }
        }

        func handle(_ event: NSEvent) {
            guard active, let window, event.window === window,
                  !bounds.contains(convert(event.locationInWindow, from: nil)) else { return }
            // End editing before the clicked control handles the same press,
            // so switching to another field keeps its newly acquired focus.
            window.makeFirstResponder(nil)
            dismiss?()
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}

/// The press dismissing a popover belongs to the popover, not to the
/// button or video underneath it. Observe its anchor's window so clicks
/// inside the separate popover window continue to reach its controls.
struct BernPopoverOutsidePress: NSViewRepresentable {
    let active: Bool
    var isTop: (() -> Bool)? = nil
    let dismiss: () -> Void

    func makeNSView(context: Context) -> Observer { Observer() }

    func updateNSView(_ view: Observer, context: Context) {
        view.active = active
        view.isTop = isTop
        view.dismiss = dismiss
    }

    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    @MainActor final class Observer: NSView {
        var active = false
        var isTop: (() -> Bool)?
        var dismiss: (() -> Void)?
        private var monitor: Any?
        private var swallowedRelease: NSEvent.EventType?

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [
                .leftMouseDown, .rightMouseDown, .otherMouseDown,
                .leftMouseUp, .rightMouseUp, .otherMouseUp, .keyDown
            ]) { [weak self] event in
                let consumed = MainActor.assumeIsolated { self?.consume(event) ?? false }
                return consumed ? nil : event
            }
        }

        func consume(_ event: NSEvent) -> Bool {
            if event.type == swallowedRelease {
                swallowedRelease = nil
                return true
            }
            guard active, let window else { return false }
            if event.type == .keyDown {
                guard event.keyCode == 53 else { return false }
                // Only the topmost popover's observer consumes Escape so an
                // ancestor never swallows Escape meant for a nested child popover.
                if let isTop, !isTop() { return false }
                // A popover may close before the main window's Escape shortcut
                // runs. Consume Escape here so it cannot also leave the player.
                var owner = event.window
                while let candidate = owner, candidate !== window { owner = candidate.parent }
                guard owner === window else { return false }
                active = false
                dismiss?()
                return true
            }
            guard event.window === window else { return false }
            switch event.type {
            case .leftMouseDown: swallowedRelease = .leftMouseUp
            case .rightMouseDown: swallowedRelease = .rightMouseUp
            case .otherMouseDown: swallowedRelease = .otherMouseUp
            default: return false
            }
            // Keep this ancestor observer active when a click outside both
            // popovers only dismisses the nested descendant on top.
            if isTop?() ?? true {
                active = false
            }
            dismiss?()
            return true
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            swallowedRelease = nil
        }
    }
}

/// The turns of a mouse wheel or the two-finger scroll of a trackpad over
/// the view: `up` and `down` run once per notch, the way that would move a
/// scroll view toward its top and its bottom under the user's scroll
/// direction setting. The view takes the scrolling in a direction it
/// answers, so a scroll view around it does not move; scrolling in the
/// other direction, and horizontal scrolling, passes it by.
struct BernWheelSource: NSViewRepresentable {
    let up: (() -> Void)?
    let down: (() -> Void)?
    let enabled: Bool

    func makeNSView(context: Context) -> Observer { Observer() }

    func updateNSView(_ view: Observer, context: Context) {
        view.up = up
        view.down = down
        view.enabled = enabled
    }

    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    @MainActor final class Observer: NSView {
        /// The scrolling of a trackpad or a smooth wheel that adds up to
        /// one notch, in points; the web front end counts the same.
        private static let notch: CGFloat = 100
        private static var active: [ObjectIdentifier: Observer] = [:]
        private static var sharedMonitor: Any?
        var up: (() -> Void)?
        var down: (() -> Void)?
        var enabled = true
        /// Trackpad scrolling not yet a notch, in points.
        private var turned: CGFloat = 0

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            Self.active[ObjectIdentifier(self)] = self
            Self.ensureMonitor()
        }

        private static func ensureMonitor() {
            guard sharedMonitor == nil else { return }
            sharedMonitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
                let taken = MainActor.assumeIsolated { dispatch(event) }
                return taken ? nil : event
            }
        }

        /// Pick the innermost visible observer under the pointer that answers
        /// the scroll direction so nested targets beat enclosing ones and
        /// hidden, clipped or sheet-covered views do not steal scrolling.
        private static func dispatch(_ event: NSEvent) -> Bool {
            let mods = event.modifierFlags
            if mods.contains(.control) || mods.contains(.command) { return false }
            guard let eventWindow = event.window, eventWindow.attachedSheet == nil else { return false }
            let delta = event.scrollingDeltaY
            guard delta != 0, abs(delta) >= abs(event.scrollingDeltaX) else { return false }
            var best: Observer?
            var bestArea = CGFloat.greatestFiniteMagnitude
            for observer in active.values {
                guard observer.enabled,
                      observer.window === eventWindow,
                      !observer.isHiddenOrHasHiddenAncestor,
                      (delta > 0 ? observer.up : observer.down) != nil else { continue }
                let local = observer.convert(event.locationInWindow, from: nil)
                // On macOS 14+, `NSView.clipsToBounds` defaults to `false`, so `visibleRect`
                // can expand outward to the nearest clipping ancestor; check `bounds` first
                // so a wheel target never steals scroll events outside its own frame.
                guard observer.bounds.contains(local), observer.visibleRect.contains(local) else { continue }
                let area = observer.bounds.width * observer.bounds.height
                if best == nil || area < bestArea {
                    best = observer
                    bestArea = area
                }
            }
            return best?.take(event, delta: delta) ?? false
        }

        private func take(_ event: NSEvent, delta: CGFloat) -> Bool {
            // The deltas follow the user's scroll direction setting, so a
            // positive one moves content down: toward the scroll view's top.
            guard let action = (delta > 0 ? up : down) else { return false }
            if event.hasPreciseScrollingDeltas {
                // A turn back starts over.
                if turned != 0, (turned < 0) != (delta < 0) { turned = 0 }
                turned += delta
                while turned >= Self.notch { turned -= Self.notch; action() }
                while turned <= -Self.notch { turned += Self.notch; action() }
            } else {
                // A mouse wheel reports one event per notch.
                action()
            }
            return true
        }

        func stop() {
            Self.active.removeValue(forKey: ObjectIdentifier(self))
            if Self.active.isEmpty, let monitor = Self.sharedMonitor {
                NSEvent.removeMonitor(monitor)
                Self.sharedMonitor = nil
            }
            turned = 0
        }
    }
}

/// `idle_area`: the window goes idle only while the pointer rests over
/// this view (or another `idle_area`), after `seconds`.
struct BernIdleArea: ViewModifier {
    let seconds: Double
    @Environment(BernWindowContext.self) private var window
    @State private var id = UUID()

    func body(content: Content) -> some View {
        content
            .onContinuousHover { phase in
                switch phase {
                case .active:
                    guard window.idleAreasHovered[id] == nil else { return }
                    window.idleAreasHovered[id] = seconds
                    window.idleAreasChanged?()
                case .ended:
                    guard window.idleAreasHovered.removeValue(forKey: id) != nil else { return }
                    window.idleAreasChanged?()
                }
            }
            .onAppear {
                window.idleAreas.insert(id)
                window.idleAreasChanged?()
            }
            .onDisappear {
                window.idleAreas.remove(id)
                window.idleAreasHovered.removeValue(forKey: id)
                window.idleAreasChanged?()
            }
    }
}

extension View {
    func bernIdleArea(_ seconds: Double) -> some View { modifier(BernIdleArea(seconds: seconds)) }
    func bernCursorHidden(_ hidden: Bool) -> some View { modifier(BernCursorHidden(hidden: hidden)) }
}

/// Cached local transparent `NSCursor` for views that hide the OS pointer over
/// their own bounds without touching the global `NSCursor.hide()` counter.
@MainActor
enum BernCursor {
    static let hidden: NSCursor = {
        let image = NSImage(size: NSSize(width: 1, height: 1))
        if let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: 1,
            pixelsHigh: 1,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 4,
            bitsPerPixel: 32
        ) {
            if let data = rep.bitmapData {
                data[0] = 0
                data[1] = 0
                data[2] = 0
                data[3] = 0
            }
            image.addRepresentation(rep)
        }
        return NSCursor(image: image, hotSpot: .zero)
    }()
}

/// `cursor_hidden`: hides the pointer cursor only while over this view.
private struct BernCursorHidden: ViewModifier {
    let hidden: Bool
    @State private var hovering = false
    @State private var pushed = false

    func body(content: Content) -> some View {
        if #available(macOS 15.0, *) {
            content.pointerVisibility(hidden ? .hidden : .automatic)
        } else {
            content
                .onHover { inside in
                    hovering = inside
                    sync()
                }
                .onChange(of: hidden) { _, _ in
                    sync()
                }
                .onDisappear {
                    hovering = false
                    sync()
                }
        }
    }

    @MainActor
    private func sync() {
        let want = hidden && hovering
        if want && !pushed {
            BernCursor.hidden.push()
            pushed = true
        } else if !want && pushed {
            NSCursor.pop()
            pushed = false
        }
    }
}

// MARK: - Open panel

extension BernFiles {
    /// Makes the app what opens the kinds of `[[app.opens]]`.
    static func makeDefault() {
        for type in types(engineKinds) where type != .folder && type != .item {
            NSWorkspace.shared.setDefaultApplication(at: Bundle.main.bundleURL, toOpen: type) { error in
                if let error {
                    NSLog("bern: cannot open %@ by default: %@", type.identifier, error.localizedDescription)
                    bernLog(3, "bern.swiftui", "cannot open \(type.identifier) by default: \(error.localizedDescription)")
                }
            }
        }
    }

    /// Asks for one file of `kinds` with the system's open panel, as a
    /// sheet on the key window; `give` runs once one is chosen.
    static func pick(_ kinds: String, then give: @escaping @MainActor (URL) -> Void) {
        let words = words(kinds)
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = words.contains("folder")
        panel.canChooseFiles = words != ["folder"]
        if !words.contains("any") {
            let types = types(kinds).filter { $0 != .folder }
            if !types.isEmpty { panel.allowedContentTypes = types }
        }
        let done: @MainActor (NSApplication.ModalResponse) -> Void = { response in
            if response == .OK, let url = panel.url { give(url) }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window) { response in MainActor.assumeIsolated { done(response) } }
        } else {
            panel.begin { response in MainActor.assumeIsolated { done(response) } }
        }
    }

    /// Asks for one or more files of `kinds` with the system's open panel.
    static func pickMany(_ kinds: String, then give: @escaping @MainActor ([URL]) -> Void) {
        let words = words(kinds)
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = true
        panel.canChooseDirectories = words.contains("folder")
        panel.canChooseFiles = words != ["folder"]
        if !words.contains("any") {
            let types = types(kinds).filter { $0 != .folder }
            if !types.isEmpty { panel.allowedContentTypes = types }
        }
        let done: @MainActor (NSApplication.ModalResponse) -> Void = { response in
            if response == .OK, !panel.urls.isEmpty { give(panel.urls) }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window) { response in MainActor.assumeIsolated { done(response) } }
        } else {
            panel.begin { response in MainActor.assumeIsolated { done(response) } }
        }
    }

    /// Asks for a save destination with the system's save panel.
    static func save(_ kinds: String, suggestedName: String?, then give: @escaping @MainActor (URL) -> Void) {
        let words = words(kinds)
        let panel = NSSavePanel()
        panel.canCreateDirectories = true
        if let suggestedName, !suggestedName.isEmpty {
            panel.nameFieldStringValue = suggestedName
        }
        if !words.contains("any") {
            let types = types(kinds).filter { $0 != .folder }
            if !types.isEmpty { panel.allowedContentTypes = types }
        }
        let done: @MainActor (NSApplication.ModalResponse) -> Void = { response in
            if response == .OK, let url = panel.url { give(url) }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window) { response in MainActor.assumeIsolated { done(response) } }
        } else {
            panel.begin { response in MainActor.assumeIsolated { done(response) } }
        }
    }
}

// MARK: - Menus in a part with its own appearance

/// A part of a window with its own `appearance`. AppKit draws a menu with
/// the window's appearance, so a menu that starts over such a part takes
/// the part's instead: the innermost part under the pointer.
@MainActor
final class BernAppearanceRegions {
    static let shared = BernAppearanceRegions()
    private var views: [BernAppearanceRegionView] = []
    private var observer: Any?

    func add(_ view: BernAppearanceRegionView) {
        views.removeAll { $0.window == nil && $0 !== view }
        if !views.contains(where: { $0 === view }) { views.append(view) }
        guard observer == nil else { return }
        // Delivered synchronously, before the menu is drawn.
        observer = NotificationCenter.default.addObserver(
            forName: NSMenu.didBeginTrackingNotification, object: nil, queue: nil
        ) { note in
            // Posted on the main thread, where menus track.
            nonisolated(unsafe) let menu = note.object as? NSMenu
            MainActor.assumeIsolated {
                guard let menu, menu.supermenu == nil,
                      let dark = BernAppearanceRegions.shared.dark(at: NSEvent.mouseLocation)
                else { return }
                menu.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            }
        }
    }

    func remove(_ view: BernAppearanceRegionView) {
        views.removeAll { $0 === view }
    }

    /// The appearance of the smallest part under `point`, in screen
    /// coordinates.
    private func dark(at point: NSPoint) -> Bool? {
        var found: (area: CGFloat, dark: Bool)?
        for view in views {
            guard let window = view.window, window.isVisible else { continue }
            let frame = window.convertToScreen(view.convert(view.bounds, to: nil))
            let area = frame.width * frame.height
            if frame.contains(point), area < (found?.area ?? .infinity) {
                found = (area, view.dark)
            }
        }
        return found?.dark
    }
}

/// Marks the part it is the background of; it takes no clicks.
final class BernAppearanceRegionView: NSView {
    var dark = true

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window == nil {
            BernAppearanceRegions.shared.remove(self)
        } else {
            BernAppearanceRegions.shared.add(self)
        }
    }
}

struct BernAppearanceRegion: NSViewRepresentable {
    let dark: Bool

    func makeNSView(context: Context) -> BernAppearanceRegionView {
        let view = BernAppearanceRegionView()
        view.dark = dark
        return view
    }

    func updateNSView(_ view: BernAppearanceRegionView, context: Context) {
        view.dark = dark
    }
}

/// Applies `NSAppearance` solely to a child `_NSPopoverWindow` (never to the
/// host `NSWindow`), so popovers opened inside a dark region over a light
/// window render dark glass and dark arrows without touching the window.
struct BernPopoverWindowAppearance: NSViewRepresentable {
    let dark: Bool

    func makeNSView(context: Context) -> ProbeView {
        let view = ProbeView()
        view.dark = dark
        return view
    }

    func updateNSView(_ view: ProbeView, context: Context) {
        view.dark = dark
        view.apply()
    }

    @MainActor final class ProbeView: NSView {
        var dark = false
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            apply()
        }
        func apply() {
            guard let window, window.className.contains("Popover") else { return }
            window.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
        }
    }
}

/// Native AppKit `NSPopover` bridge for macOS popovers.
/// Keeps the system popover window, material, and arrow while avoiding
/// SwiftUI `.popover`'s closing cooldown lock and extra state beat:
/// - `sessionToken` guards `popoverWillClose` / `popoverDidClose` so an old
///   popover finishing dismissal can never overwrite a newly opened one.
/// - Reopening while a previous popover is closing immediately cancels the
///   old close animation and presents a fresh `NSPopover`.
/// - `appearance` is configured before `show(relativeTo:of:preferredEdge:)`
///   to avoid post-mount `window.appearance` repaints.
struct BernAppKitPopoverAnchor<Panel: View>: NSViewRepresentable {
    @Binding var requested: Bool
    let placement: String?
    let dark: Bool
    let background: BernColor?
    let windowContext: BernWindowContext
    let ownerId: UUID
    let ancestors: Set<UUID>
    let environment: EnvironmentValues
    let panel: () -> Panel

    func makeCoordinator() -> Coordinator {
        Coordinator(
            requested: $requested,
            placement: placement,
            dark: dark,
            background: background,
            windowContext: windowContext,
            ownerId: ownerId,
            ancestors: ancestors,
            environment: environment,
            panel: panel
        )
    }

    func makeNSView(context: Context) -> AnchorView {
        let view = AnchorView()
        view.onWindowAttach = { [weak coordinator = context.coordinator] anchor in
            coordinator?.anchorDidAttach(anchor)
        }
        return view
    }

    func updateNSView(_ view: AnchorView, context: Context) {
        context.coordinator.update(
            anchor: view,
            requested: $requested,
            placement: placement,
            dark: dark,
            background: background,
            windowContext: windowContext,
            ownerId: ownerId,
            ancestors: ancestors,
            environment: environment,
            panel: panel
        )
    }

    static func dismantleNSView(_ view: AnchorView, coordinator: Coordinator) {
        view.onWindowAttach = nil
        coordinator.teardown()
    }

    @MainActor final class AnchorView: NSView {
        var onWindowAttach: ((AnchorView) -> Void)?

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            if window != nil {
                onWindowAttach?(self)
            }
        }
    }

    /// Reactive state box hosted inside `NSHostingController<PopoverHostView>` so
    /// `updateNSView` updates only changed appearance/environment properties without
    /// replacing `hostingController.rootView` or tearing down SwiftUI view identity.
    @MainActor @Observable final class PopoverState {
        var dark: Bool
        var background: BernColor?
        var ownerId: UUID
        var ancestors: Set<UUID>
        var environment: EnvironmentValues
        var maxSize: CGSize?
        var panelVersion: UInt64 = 0
        @ObservationIgnored var panel: () -> Panel

        init(
            dark: Bool,
            background: BernColor?,
            ownerId: UUID,
            ancestors: Set<UUID>,
            environment: EnvironmentValues,
            maxSize: CGSize?,
            panel: @escaping () -> Panel
        ) {
            self.dark = dark
            self.background = background
            self.ownerId = ownerId
            self.ancestors = ancestors
            self.environment = environment
            self.maxSize = maxSize
            self.panel = panel
        }
    }

    struct PopoverHostView: View {
        let state: PopoverState
        let onDismiss: () -> Void

        var body: some View {
            let _ = state.panelVersion
            let captured = state.environment
            let resolvedScheme: ColorScheme = state.dark ? .dark : .light
            let fill = state.background
            let maxSize = state.maxSize
            state.panel()
                .frame(maxWidth: maxSize?.width, maxHeight: maxSize?.height)
                .environment(\.bernDetailFooter, nil)
                .onExitCommand { onDismiss() }
                .background {
                    if let fill {
                        fill.color
                    }
                }
                .environment(\.bernPopoverAncestors, state.ancestors.union([state.ownerId]))
                .environment(\.colorScheme, resolvedScheme)
                .transformEnvironment(\.self) { env in
                    let liveActiveState = env.controlActiveState
                    env = captured
                    env.controlActiveState = Coordinator.mergedControlActiveState(
                        live: liveActiveState,
                        parent: captured.controlActiveState
                    )
                }
        }
    }

    /// Value-type `EnvironmentValues` snapshot used to detect real environment
    /// changes while a popover is open without blindly rewriting `state.environment`
    /// on every parent `updateNSView` pass.
    private struct EnvironmentSignature: Equatable {
        let locale: Locale
        let controlActiveState: ControlActiveState
        let reduceMotion: Bool
        let reduceTransparency: Bool
        let legibilityWeight: LegibilityWeight?
        let dynamicTypeSize: DynamicTypeSize
        let layoutDirection: LayoutDirection
        let isEnabled: Bool
        let bernAccent: Color?
        let bernForeground: Color?
        let bernWindowScheme: ColorScheme?
        let bernFontFamily: String
        let bernReduceMotion: Bool
        let bernInert: Bool
        let bernSceneScaled: Bool
        let bernSceneScale: CGFloat
        let bernInForm: Bool
        let bernInList: Bool

        init(_ env: EnvironmentValues) {
            self.locale = env.locale
            self.controlActiveState = env.controlActiveState
            self.reduceMotion = env.accessibilityReduceMotion
            self.reduceTransparency = env.accessibilityReduceTransparency
            self.legibilityWeight = env.legibilityWeight
            self.dynamicTypeSize = env.dynamicTypeSize
            self.layoutDirection = env.layoutDirection
            self.isEnabled = env.isEnabled
            self.bernAccent = env.bernAccent
            self.bernForeground = env.bernForeground
            self.bernWindowScheme = env.bernWindowScheme
            self.bernFontFamily = env.bernFontFamily
            self.bernReduceMotion = env.bernReduceMotion
            self.bernInert = env.bernInert
            self.bernSceneScaled = env.bernSceneScaled
            self.bernSceneScale = env.bernSceneScale
            self.bernInForm = env.bernInForm
            self.bernInList = env.bernInList
        }
    }

    @MainActor final class Coordinator: NSObject, NSPopoverDelegate {
        private var requested: Binding<Bool>
        private var placement: String?
        private var dark: Bool
        private var background: BernColor?
        private var windowContext: BernWindowContext
        private var ownerId: UUID
        private var ancestors: Set<UUID>
        private var environment: EnvironmentValues
        private var panel: () -> Panel

        private weak var anchor: AnchorView?
        private var popover: NSPopover?
        private var hostingController: NSHostingController<PopoverHostView>?
        private var rootState: PopoverState?
        private var sessionToken: UInt64 = 0
        private var activeToken: UInt64?
        private var appliedDark: Bool?
        private var appliedStateDark: Bool?
        private var appliedBackground: BernColor?
        private var appliedOwnerId: UUID?
        private var appliedAncestors: Set<UUID> = []
        private var appliedEnvSignature: EnvironmentSignature?
        private var activeMaxSize: CGSize?
        private var isUpdatingView = false
        private var nextPanelVersion: UInt64 = 0
        private var pendingStateSync = false
        private(set) var rootViewAssignCount: Int = 0
        private(set) var stateSyncCount: Int = 0

        init(
            requested: Binding<Bool>,
            placement: String?,
            dark: Bool,
            background: BernColor?,
            windowContext: BernWindowContext,
            ownerId: UUID,
            ancestors: Set<UUID> = [],
            environment: EnvironmentValues,
            panel: @escaping () -> Panel
        ) {
            self.requested = requested
            self.placement = placement
            self.dark = dark
            self.background = background
            self.windowContext = windowContext
            self.ownerId = ownerId
            self.ancestors = ancestors
            self.environment = environment
            self.panel = panel
        }

        private var preferredEdge: NSRectEdge {
            switch placement {
            case "above": .maxY
            case "below": .minY
            default: .minY
            }
        }

        /// Computes maximum content dimensions for `NSPopover` on the anchor's screen.
        /// Without a finite upper bound, `NSHostingController` with `.preferredContentSize`
        /// expands scrollable panels to their full unconstrained height; AppKit then clamps
        /// `_NSPopoverWindow` to `screen.visibleFrame` while leaving the non-flipped host
        /// view overflowing past the top edge, clipping the top items out of scroll reach.
        private func popoverSizeBounds(for anchor: AnchorView, rect: NSRect) -> (preferred: CGSize, screenMax: CGSize)? {
            guard let window = anchor.window,
                  let visible = (window.screen ?? NSScreen.main)?.visibleFrame,
                  visible.width > 0, visible.height > 0 else { return nil }
            // Reserve AppKit's popover frame chrome (~13 pt per edge, plus arrow/margin).
            let chrome: CGFloat = 44
            let screenMaxW = max(1, min(visible.width, max(240, visible.width - chrome)))
            let screenMaxH = max(1, min(visible.height, max(120, visible.height - chrome)))

            let anchorInWindow = anchor.convert(rect, to: nil)
            let anchorOnScreen = window.convertToScreen(anchorInWindow)
            let spaceBelow = anchorOnScreen.minY - visible.minY - chrome
            let spaceAbove = visible.maxY - anchorOnScreen.maxY - chrome
            let chosenSide: CGFloat
            switch preferredEdge {
            case .maxY:
                chosenSide = (spaceAbove >= 160 || spaceAbove >= spaceBelow) ? spaceAbove : spaceBelow
            default:
                chosenSide = (spaceBelow >= 160 || spaceBelow >= spaceAbove) ? spaceBelow : spaceAbove
            }
            let preferredH = min(screenMaxH, max(min(120, screenMaxH), chosenSide))
            return (CGSize(width: screenMaxW, height: preferredH), CGSize(width: screenMaxW, height: screenMaxH))
        }

        static func mergedControlActiveState(
            live: ControlActiveState,
            parent: ControlActiveState
        ) -> ControlActiveState {
            if live == .key || parent == .key {
                return .key
            }
            if live == .active || parent == .active {
                return .active
            }
            return .inactive
        }

        func anchorDidAttach(_ anchor: AnchorView) {
            self.anchor = anchor
            if requested.wrappedValue && activeToken == nil {
                show(from: anchor)
            }
        }

        func update(
            anchor: AnchorView,
            requested: Binding<Bool>,
            placement: String?,
            dark: Bool,
            background: BernColor?,
            windowContext: BernWindowContext,
            ownerId: UUID,
            ancestors: Set<UUID> = [],
            environment: EnvironmentValues,
            panel: @escaping () -> Panel
        ) {
            isUpdatingView = true
            defer { isUpdatingView = false }
            self.anchor = anchor
            self.requested = requested
            self.placement = placement
            self.dark = dark
            self.background = background
            self.windowContext = windowContext
            self.ownerId = ownerId
            self.ancestors = ancestors
            self.environment = environment
            self.panel = panel

            if requested.wrappedValue {
                if activeToken == nil {
                    if anchor.window != nil {
                        show(from: anchor)
                    }
                } else {
                    if let state = rootState {
                        // `panel` is `@ObservationIgnored`, so refreshing the closure
                        // here never triggers observation reads or synchronous mutations
                        // inside SwiftUI's `updateNSView` / `NSDisplayCycle` layout pass.
                        state.panel = panel
                    }
                    if appliedDark != dark, let popover {
                        let appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
                        popover.appearance = appearance
                        hostingController?.view.appearance = appearance
                        hostingController?.view.window?.appearance = appearance
                        appliedDark = dark
                    }
                    // Defer `@Observable PopoverState` mutations past `updateNSView`
                    // (and avoid reading `state.panelVersion` via `&+=`) so parent
                    // layout passes never trigger re-entrant `NSDisplayCycle`
                    // constraint updates or self-invalidating observation loops.
                    scheduleStateSync(for: sessionToken)
                }
            } else if activeToken != nil {
                dismiss(animated: true)
            }
        }

        private func scheduleStateSync(for token: UInt64) {
            guard !pendingStateSync else { return }
            pendingStateSync = true
            DispatchQueue.main.async { [weak self] in
                guard let self,
                      self.sessionToken == token,
                      self.activeToken == token,
                      let state = self.rootState
                else { return }
                self.pendingStateSync = false
                state.panel = self.panel
                let nextEnv = EnvironmentSignature(self.environment)
                if self.appliedEnvSignature != nextEnv {
                    state.environment = self.environment
                    self.appliedEnvSignature = nextEnv
                }
                if self.appliedStateDark != self.dark {
                    state.dark = self.dark
                    self.appliedStateDark = self.dark
                }
                if self.appliedBackground != self.background {
                    state.background = self.background
                    self.appliedBackground = self.background
                }
                if self.appliedOwnerId != self.ownerId {
                    state.ownerId = self.ownerId
                    self.appliedOwnerId = self.ownerId
                }
                if self.appliedAncestors != self.ancestors {
                    state.ancestors = self.ancestors
                    self.appliedAncestors = self.ancestors
                }
                self.nextPanelVersion &+= 1
                state.panelVersion = self.nextPanelVersion
                self.stateSyncCount += 1
            }
        }

        private func show(from anchor: AnchorView) {
            guard anchor.window != nil else { return }
            if let old = popover {
                old.delegate = nil
                old.animates = false
                old.close()
                popover = nil
                hostingController = nil
                rootState = nil
                appliedDark = nil
                appliedStateDark = nil
                appliedBackground = nil
                appliedOwnerId = nil
                appliedAncestors = []
                appliedEnvSignature = nil
                pendingStateSync = false
                activeMaxSize = nil
            }
            bernHideActiveMacProgressiveTooltip()

            sessionToken &+= 1
            let token = sessionToken
            activeToken = token
            windowContext.registerPopover(id: ownerId, ancestors: ancestors) { [weak self] in
                self?.dismiss(animated: false)
            }

            let appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
            let rect = anchor.bounds.isEmpty ? NSRect(x: 0, y: 0, width: 1, height: 1) : anchor.bounds
            let state = PopoverState(
                dark: dark,
                background: background,
                ownerId: ownerId,
                ancestors: ancestors,
                environment: environment,
                maxSize: nil,
                panel: panel
            )
            let hostView = PopoverHostView(state: state) { [weak self] in
                self?.dismiss(animated: true)
            }
            let host = NSHostingController(rootView: hostView)
            rootViewAssignCount += 1
            host.view.appearance = appearance
            host.sizingOptions = [.preferredContentSize]

            var resolvedMaxSize: CGSize? = nil
            if let bounds = popoverSizeBounds(for: anchor, rect: rect) {
                let fit = host.sizeThatFits(in: bounds.preferred)
                let maxH = fit.height <= bounds.preferred.height + 0.5
                    ? bounds.preferred.height
                    : bounds.screenMax.height
                resolvedMaxSize = CGSize(width: bounds.screenMax.width, height: maxH)
                state.maxSize = resolvedMaxSize
            }

            let next = NSPopover()
            next.behavior = .transient
            next.animates = true
            next.delegate = self
            next.appearance = appearance
            next.contentViewController = host

            self.hostingController = host
            self.rootState = state
            self.popover = next
            self.appliedDark = dark
            self.appliedStateDark = dark
            self.appliedBackground = background
            self.appliedOwnerId = ownerId
            self.appliedAncestors = ancestors
            self.appliedEnvSignature = EnvironmentSignature(environment)
            self.pendingStateSync = false
            self.activeMaxSize = resolvedMaxSize

            next.show(relativeTo: rect, of: anchor, preferredEdge: preferredEdge)
            if let popWindow = host.view.window {
                popWindow.appearance = appearance
                BernFocusAppearance.apply(to: popWindow)
            }
        }

        func dismiss(animated: Bool) {
            let token = sessionToken
            activeToken = nil
            pendingStateSync = false
            releaseOwner()
            syncRequestedFalse(for: token)
            guard let current = popover else { return }
            if !animated {
                current.delegate = nil
                current.animates = false
                current.close()
                popover = nil
                hostingController = nil
                rootState = nil
                appliedDark = nil
                appliedStateDark = nil
                appliedBackground = nil
                appliedOwnerId = nil
                appliedAncestors = []
                appliedEnvSignature = nil
                activeMaxSize = nil
            } else {
                current.close()
            }
        }

        func teardown() {
            activeToken = nil
            releaseOwner()
            if let current = popover {
                current.delegate = nil
                current.animates = false
                current.close()
            }
            popover = nil
            hostingController = nil
            rootState = nil
            appliedDark = nil
            appliedStateDark = nil
            appliedBackground = nil
            appliedOwnerId = nil
            appliedAncestors = []
            appliedEnvSignature = nil
            pendingStateSync = false
            activeMaxSize = nil
        }

        private func releaseOwner() {
            windowContext.releasePopover(id: ownerId)
        }

        private func syncRequestedFalse(for token: UInt64) {
            guard sessionToken == token, requested.wrappedValue else { return }
            if isUpdatingView {
                DispatchQueue.main.async { [weak self] in
                    guard let self, self.sessionToken == token, self.activeToken == nil,
                          self.requested.wrappedValue else { return }
                    self.requested.wrappedValue = false
                }
            } else {
                requested.wrappedValue = false
            }
        }

        func popoverShouldClose(_ popover: NSPopover) -> Bool {
            guard popover === self.popover else { return true }
            return !windowContext.hasDescendantPopover(of: ownerId)
        }

        func popoverWillClose(_ notification: Notification) {
            guard let closing = notification.object as? NSPopover, closing === popover else { return }
            let token = sessionToken
            if activeToken == token {
                activeToken = nil
            }
            releaseOwner()
            syncRequestedFalse(for: token)
        }

        func popoverDidClose(_ notification: Notification) {
            guard let closing = notification.object as? NSPopover, closing === popover else { return }
            let token = sessionToken
            popover = nil
            hostingController = nil
            rootState = nil
            appliedDark = nil
            appliedStateDark = nil
            appliedBackground = nil
            appliedOwnerId = nil
            appliedAncestors = []
            appliedEnvSignature = nil
            pendingStateSync = false
            activeMaxSize = nil
            if activeToken == token {
                activeToken = nil
            }
            releaseOwner()
            syncRequestedFalse(for: token)
        }
    }
}

// MARK: - Scroll interaction (page, wheel, drag)

/// Zero-size probe mounted inside a scroll view's content so it reliably finds
/// the nearest enclosing `NSScrollView`, including in nested scroll views.
struct BernScrollInteractionProbe: NSViewRepresentable {
    let host: BernScrollInteractionHost

    func makeNSView(context: Context) -> BernScrollInteractionProbeView {
        BernScrollInteractionProbeView()
    }

    func updateNSView(_ view: BernScrollInteractionProbeView, context: Context) {
        view.update(host: host)
        view.connect()
    }

    static func dismantleNSView(_ view: BernScrollInteractionProbeView, coordinator: ()) {
        view.dismantle()
    }
}

@MainActor
final class BernScrollInteractionProbeView: NSView {
    private let owner = UUID()
    private weak var controller: BernAppKitScrollController?
    private var dismantled = false

    override var intrinsicContentSize: NSSize { .zero }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    func update(host: BernScrollInteractionHost) {
        guard !dismantled else { return }
        let next = host.ensureAppKitController()
        if controller !== next {
            controller?.detach(owner: owner)
            controller = next
        }
    }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow !== window {
            controller?.detach(owner: owner)
        }
        super.viewWillMove(toWindow: newWindow)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        connect()
    }

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        connect()
    }

    override func layout() {
        super.layout()
        connect()
    }

    func connect() {
        guard !dismantled else { return }
        if window != nil, let scroll = enclosingScrollView {
            controller?.attach(scrollView: scroll, owner: owner)
        } else {
            controller?.detach(owner: owner)
        }
    }

    func dismantle() {
        dismantled = true
        controller?.detach(owner: owner)
        controller = nil
    }
}

/// Native AppKit vertical `NSScrollView` hosting a persistent flipped
/// `NSHostingController` document. Scrolling translates the AppKit clip view
/// directly on the GPU without marking the enclosing `NSHostingView` dirty or
/// running `AttributeGraph` invalidation on every scroll tick.
struct BernMacScrollView<Content: View>: NSViewRepresentable {
    let showsIndicators: Bool
    @ViewBuilder let content: () -> Content

    @MainActor @Observable final class DocumentState {
        var environment: EnvironmentValues
        var version: UInt64 = 0
        @ObservationIgnored var content: () -> Content

        init(environment: EnvironmentValues, content: @escaping () -> Content) {
            self.environment = environment
            self.content = content
        }
    }

    struct DocumentHostView: View {
        let state: DocumentState
        let onHeightChange: (CGFloat) -> Void

        var body: some View {
            let _ = state.version
            let captured = state.environment
            state.content()
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .fixedSize(horizontal: false, vertical: true)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height in
                    onHeightChange(height)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .transformEnvironment(\.self) { env in
                    let liveActiveState = env.controlActiveState
                    env = captured
                    if liveActiveState == .key
                        || (liveActiveState == .active && captured.controlActiveState == .inactive)
                    {
                        env.controlActiveState = liveActiveState
                    }
                }
        }
    }

    final class FlippedClipView: NSClipView {
        override var isFlipped: Bool { true }
    }

    final class DocumentContainerView: NSView {
        let hostingController: NSHostingController<DocumentHostView>
        private(set) var lastMeasuredSize: CGSize = .zero

        init(hostingController: NSHostingController<DocumentHostView>) {
            self.hostingController = hostingController
            super.init(frame: .zero)
            wantsLayer = true
            let hosted = hostingController.view
            hosted.wantsLayer = true
            addSubview(hosted)
        }

        @available(*, unavailable)
        required init?(coder: NSCoder) { nil }

        override var isFlipped: Bool { true }

        func updateWidth(_ viewportWidth: CGFloat) {
            let targetW = max(1, floor(viewportWidth))
            let targetH = max(1, lastMeasuredSize.height > 0 ? lastMeasuredSize.height : frame.height)
            if abs(frame.width - targetW) > 0.5 || abs(frame.height - targetH) > 0.5 {
                let rect = NSRect(x: 0, y: 0, width: targetW, height: targetH)
                frame = rect
                hostingController.view.frame = rect
            }
            lastMeasuredSize.width = targetW
        }

        func updateHeight(_ contentHeight: CGFloat) {
            guard contentHeight.isFinite, contentHeight >= 0 else { return }
            let targetH = ceil(contentHeight)
            let liveViewportW = enclosingScrollView?.contentView.bounds.width ?? 0
            let fallbackW = lastMeasuredSize.width > 0 ? lastMeasuredSize.width : frame.width
            let targetW = max(1, floor(liveViewportW > 1 ? liveViewportW : fallbackW))
            lastMeasuredSize = CGSize(width: targetW, height: targetH)
            if abs(frame.width - targetW) > 0.5 || abs(frame.height - targetH) > 0.5 {
                let rect = NSRect(x: 0, y: 0, width: targetW, height: targetH)
                frame = rect
                hostingController.view.frame = rect
                if let sv = enclosingScrollView {
                    sv.tile()
                    let tiledW = sv.contentView.bounds.width
                    if tiledW > 1 && abs(frame.width - floor(tiledW)) > 0.5 {
                        let adjustedW = max(1, floor(tiledW))
                        let adjustedRect = NSRect(x: 0, y: 0, width: adjustedW, height: targetH)
                        frame = adjustedRect
                        hostingController.view.frame = adjustedRect
                        lastMeasuredSize.width = adjustedW
                    }
                    let minY = -sv.contentInsets.top
                    let maxY = max(minY, targetH + sv.contentInsets.bottom - sv.contentView.bounds.height)
                    if sv.contentView.bounds.origin.y > maxY + 0.5 {
                        sv.contentView.scroll(to: NSPoint(x: 0, y: maxY))
                        sv.reflectScrolledClipView(sv.contentView)
                    }
                }
            }
        }
    }

    final class ScrollView: NSScrollView {
        var onWidthChange: ((CGFloat) -> Void)?
        private var lastWidth: CGFloat = -1

        private func syncContentWidthIfNeeded() {
            let w = contentView.bounds.width
            if w > 1 && abs(w - lastWidth) > 0.5 {
                lastWidth = w
                let callback = onWidthChange
                DispatchQueue.main.async {
                    callback?(w)
                }
            }
        }

        override func tile() {
            super.tile()
            syncContentWidthIfNeeded()
        }

        override func layout() {
            super.layout()
            syncContentWidthIfNeeded()
        }
    }

    @MainActor final class Coordinator {
        var state: DocumentState?
        var hostingController: NSHostingController<DocumentHostView>?
        var documentContainer: DocumentContainerView?
        private var pendingEnvironment: EnvironmentValues?
        private var pendingContent: (() -> Content)?
        private var updateScheduled = false

        func ensureInitialized(environment: EnvironmentValues, content: @escaping () -> Content) -> DocumentContainerView {
            if let existing = documentContainer {
                return existing
            }
            let state = DocumentState(environment: environment, content: content)
            self.state = state
            let controller = NSHostingController(
                rootView: DocumentHostView(state: state) { [weak self] height in
                    DispatchQueue.main.async { [weak self] in
                        self?.documentContainer?.updateHeight(height)
                    }
                }
            )
            controller.sizingOptions = []
            self.hostingController = controller
            let container = DocumentContainerView(hostingController: controller)
            self.documentContainer = container
            return container
        }

        /// Defer `@Observable` mutations out of SwiftUI's `updateNSView` pass
        /// (which runs inside `NSWindow._layoutViewTree`) so the nested
        /// `NSHostingView` never calls `setNeedsUpdateConstraints(true)` during
        /// an active AppKit display-cycle layout pass.
        func scheduleUpdate(environment: EnvironmentValues, content: @escaping () -> Content) {
            pendingEnvironment = environment
            pendingContent = content
            guard !updateScheduled else { return }
            updateScheduled = true
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.updateScheduled = false
                guard let state = self.state else { return }
                if let env = self.pendingEnvironment {
                    state.environment = env
                    self.pendingEnvironment = nil
                }
                if let pending = self.pendingContent {
                    state.content = pending
                    self.pendingContent = nil
                }
                state.version &+= 1
            }
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    func makeNSView(context: Context) -> ScrollView {
        let sv = ScrollView()
        sv.wantsLayer = true
        sv.drawsBackground = false
        sv.borderType = .noBorder
        sv.hasVerticalScroller = showsIndicators
        sv.hasHorizontalScroller = false
        sv.autohidesScrollers = true
        sv.scrollerStyle = .overlay

        let clip = FlippedClipView()
        clip.wantsLayer = true
        clip.drawsBackground = false
        sv.contentView = clip

        let container = context.coordinator.ensureInitialized(
            environment: context.environment,
            content: content
        )
        sv.documentView = container
        sv.onWidthChange = { [weak container] width in
            container?.updateWidth(width)
        }
        return sv
    }

    func updateNSView(_ sv: ScrollView, context: Context) {
        if sv.hasVerticalScroller != showsIndicators {
            sv.hasVerticalScroller = showsIndicators
        }
        context.coordinator.scheduleUpdate(environment: context.environment, content: content)
        let w = sv.contentView.bounds.width
        if w > 1, let container = context.coordinator.documentContainer {
            if abs(container.lastMeasuredSize.width - floor(w)) > 0.5 {
                DispatchQueue.main.async { [weak container] in
                    container?.updateWidth(w)
                }
            }
        }
    }

    static func dismantleNSView(_ sv: ScrollView, coordinator: Coordinator) {
        sv.onWidthChange = nil
        sv.documentView = nil
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: ScrollView, context: Context) -> CGSize? {
        let cached = context.coordinator.documentContainer?.lastMeasuredSize ?? .zero
        let w: CGFloat
        if let pw = proposal.width {
            w = pw.isFinite ? pw : max(cached.width, 0)
        } else {
            w = cached.width > 0 ? cached.width : 200
        }
        let h: CGFloat
        if let ph = proposal.height {
            h = ph.isFinite ? ph : max(cached.height, 0)
        } else {
            h = cached.height > 0 ? cached.height : 200
        }
        return CGSize(width: max(0, w), height: max(0, h))
    }
}

/// Switches between the native AppKit `BernMacScrollView` for short-to-medium
/// collections (`!lazy`) and SwiftUI's `ScrollView` for large lazy collections.
struct BernMacAdaptiveScrollView<Content: View>: View {
    let showsIndicators: Bool
    let lazy: Bool
    @ViewBuilder let content: () -> Content

    var body: some View {
        if lazy {
            SwiftUI.ScrollView(.vertical, content: content)
                .scrollIndicators(showsIndicators ? .automatic : .never)
        } else {
            BernMacScrollView(showsIndicators: showsIndicators, content: content)
        }
    }
}

/// AppKit controller attached to one `NSScrollView` for smooth paging,
/// cross-axis mouse wheel scrolling, and left-button touch-like drag scrolling.
@MainActor
final class BernAppKitScrollController {
    weak var host: BernScrollInteractionHost?
    private(set) weak var scrollView: NSScrollView?
    private var owners: Set<UUID> = []
    private var liveScrollObserver: NSObjectProtocol?

    private var glideTimer: Timer?
    private var glideTarget: CGFloat?
    private var glideLastTime: CFTimeInterval = 0
    private var glideFinishPending = false
    private var wheelDebounceWork: DispatchWorkItem?
    private var wheelActive = false {
        didSet {
            host?.wheelActive = wheelActive
            host?.updateDrivingState()
        }
    }
    private var dragActive = false {
        didSet {
            host?.dragActive = dragActive
            host?.updateDrivingState()
        }
    }
    private var dragStartOffset: CGFloat?

    private var inertiaActive = false {
        didSet {
            host?.inertiaActive = inertiaActive
            host?.updateDrivingState()
        }
    }
    private var inertiaStartOffset: CGFloat = 0
    private var inertiaTargetOffset: CGFloat = 0
    private var inertiaStartTime: CFTimeInterval = 0
    private var inertiaDuration: CFTimeInterval = 0

    init(host: BernScrollInteractionHost) {
        self.host = host
    }

    func attach(scrollView: NSScrollView, owner: UUID) {
        owners.insert(owner)
        if self.scrollView !== scrollView {
            detachObserver()
            self.scrollView = scrollView
            liveScrollObserver = NotificationCenter.default.addObserver(
                forName: NSScrollView.willStartLiveScrollNotification,
                object: scrollView,
                queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated {
                    self?.host?.clearScrollTarget()
                    self?.host?.cancelPendingPage()
                    self?.stopMotion(clearBrowsing: false)
                }
            }
        }
        syncRegistration()
    }

    func detach(owner: UUID) {
        guard owners.remove(owner) != nil else { return }
        guard owners.isEmpty else { return }
        stopMotion(clearBrowsing: true)
        detachObserver()
        scrollView = nil
        BernAppKitScrollCenter.shared.unregister(self)
    }

    func syncRegistration() {
        guard let host, scrollView != nil, !owners.isEmpty,
              host.wheelCross || host.dragScroll
        else {
            BernAppKitScrollCenter.shared.unregister(self)
            return
        }
        BernAppKitScrollCenter.shared.register(self)
    }

    private func detachObserver() {
        if let liveScrollObserver {
            NotificationCenter.default.removeObserver(liveScrollObserver)
            self.liveScrollObserver = nil
        }
    }

    struct ScrollMetrics {
        let scroll: NSScrollView
        let clipView: NSClipView
        let minOffset: CGFloat
        let maxOffset: CGFloat
        let viewLength: CGFloat
        let currentOffset: CGFloat
        let horizontal: Bool
    }

    func scrollMetrics() -> ScrollMetrics? {
        guard let host, let scroll = scrollView else { return nil }
        let clipView = scroll.contentView
        let horizontal = host.axis == .horizontal
        let insets = clipView.contentInsets
        if horizontal {
            let minOffset = -insets.left
            let docLen = scroll.documentView?.frame.width ?? 0
            let viewLen = clipView.bounds.width
            let maxOffset = max(minOffset, docLen - viewLen + insets.right)
            return ScrollMetrics(
                scroll: scroll,
                clipView: clipView,
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: clipView.bounds.origin.x,
                horizontal: true
            )
        } else {
            let minOffset = -insets.top
            let docLen = scroll.documentView?.frame.height ?? 0
            let viewLen = clipView.bounds.height
            let maxOffset = max(minOffset, docLen - viewLen + insets.bottom)
            return ScrollMetrics(
                scroll: scroll,
                clipView: clipView,
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: clipView.bounds.origin.y,
                horizontal: false
            )
        }
    }

    func scrollImmediate(to offset: CGFloat) {
        guard let metrics = scrollMetrics() else { return }
        let clamped = min(max(offset, metrics.minOffset), metrics.maxOffset)
        let origin = metrics.clipView.bounds.origin
        let next = metrics.horizontal
            ? NSPoint(x: clamped, y: origin.y)
            : NSPoint(x: origin.x, y: clamped)
        metrics.clipView.scroll(to: next)
        metrics.scroll.reflectScrolledClipView(metrics.clipView)
    }

    private func snapOffset(for offset: CGFloat, metrics: ScrollMetrics) -> CGFloat {
        let clamped = min(max(offset, metrics.minOffset), metrics.maxOffset)
        guard let host, let snapItems = host.snapItems else { return clamped }
        if !host.snapCenter && clamped <= metrics.minOffset + 2.0 {
            return metrics.minOffset
        }
        if clamped >= metrics.maxOffset - 2.0 {
            return metrics.maxOffset
        }
        guard let rest = snapItems.rest(
            clamped,
            length: metrics.viewLength,
            axis: host.axis,
            center: host.snapCenter
        ) else {
            return clamped
        }
        let snapped = min(max(rest, metrics.minOffset), metrics.maxOffset)
        if !host.snapCenter && abs(clamped - metrics.minOffset) <= abs(clamped - snapped) {
            return metrics.minOffset
        }
        return snapped
    }

    func performPage(delta: Int) -> Bool {
        guard let host, let metrics = scrollMetrics(), metrics.viewLength > 0 else { return false }
        let origin = host.pendingPageOffset ?? metrics.currentOffset
        let sorted = host.pageItems(horizontal: metrics.horizontal, fallbackOffset: metrics.currentOffset)
        guard let result = BernScrollPaging.target(
            items: sorted,
            originOffset: origin,
            viewportLength: metrics.viewLength,
            minOffset: metrics.minOffset,
            maxOffset: metrics.maxOffset,
            delta: delta
        ) else {
            return true
        }
        stopMotion(clearBrowsing: true)
        guard result.moved else { return true }

        host.pageToken += 1
        let token = host.pageToken
        host.pendingPageOffset = result.offset
        host.pendingPageKey = result.key
        host.updateDrivingState()
        host.clearScrollTarget()

        let targetPoint = metrics.horizontal
            ? NSPoint(x: result.offset, y: metrics.clipView.bounds.origin.y)
            : NSPoint(x: metrics.clipView.bounds.origin.x, y: result.offset)
        let scroll = metrics.scroll
        let clipView = metrics.clipView

        if host.reduceMotion {
            clipView.scroll(to: targetPoint)
            scroll.reflectScrolledClipView(clipView)
            if let key = host.pendingPageKey {
                host.items?.selectPosition(key)
            } else {
                host.syncPositionAfterSettle()
            }
            host.clearPendingPage(token: token)
        } else {
            NSAnimationContext.runAnimationGroup({ ctx in
                ctx.duration = 0.28
                ctx.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
                ctx.allowsImplicitAnimation = true
                clipView.animator().setBoundsOrigin(targetPoint)
            }, completionHandler: { [weak host, weak scroll] in
                Task { @MainActor in
                    if let scroll {
                        scroll.reflectScrolledClipView(scroll.contentView)
                    }
                    guard let host, host.pageToken == token else { return }
                    if let key = host.pendingPageKey {
                        host.items?.selectPosition(key)
                    } else {
                        host.syncPositionAfterSettle()
                    }
                    host.clearPendingPage(token: token)
                }
            })
            scroll.reflectScrolledClipView(clipView)
        }
        return true
    }

    func handleWheel(_ event: NSEvent) -> Bool {
        guard let host, host.wheelCross, host.axis == .horizontal,
              let metrics = scrollMetrics(),
              metrics.maxOffset > metrics.minOffset + 0.5
        else {
            return false
        }
        wheelActive = true
        inertiaActive = false
        host.cancelPendingPage()
        host.clearScrollTarget()

        let base = glideTarget ?? metrics.currentOffset
        let step: CGFloat = event.hasPreciseScrollingDeltas
            ? event.scrollingDeltaY * 1.2
            : event.scrollingDeltaY * 60.0
        let nextX = min(max(base - step, metrics.minOffset), metrics.maxOffset)

        host.setBrowsing(true)
        if host.reduceMotion {
            glideTarget = nil
            glideFinishPending = false
            stopGlideTimer()
            scrollImmediate(to: nextX)
        } else {
            glideTarget = nextX
            glideFinishPending = false
            startGlideTimer()
        }

        wheelDebounceWork?.cancel()
        let work = DispatchWorkItem { [weak self] in
            MainActor.assumeIsolated {
                self?.wheelDidPause()
            }
        }
        wheelDebounceWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.14, execute: work)
        return true
    }

    private func wheelDidPause() {
        wheelDebounceWork = nil
        guard wheelActive else { return }
        guard let host, let metrics = scrollMetrics() else {
            stopMotion(clearBrowsing: true)
            return
        }
        // Rest smoothly at the accumulated wheel target without bouncing back.
        if host.reduceMotion {
            finishWheelAndSync()
            return
        }
        if let target = glideTarget, abs(target - metrics.currentOffset) >= 0.4 {
            glideFinishPending = true
            startGlideTimer()
        } else {
            if let target = glideTarget {
                scrollImmediate(to: target)
            }
            finishWheelAndSync()
        }
    }

    private func finishWheelAndSync() {
        glideTarget = nil
        glideFinishPending = false
        stopGlideTimer()
        host?.syncPositionAfterSettle()
        wheelActive = false
        host?.setBrowsing(false)
    }

    func beginDrag(startOffset: CGFloat) {
        dragStartOffset = startOffset
        dragActive = true
        wheelDebounceWork?.cancel()
        wheelDebounceWork = nil
        wheelActive = false
        inertiaActive = false
        glideTarget = nil
        glideFinishPending = false
        stopGlideTimer()
        host?.cancelPendingPage()
        host?.clearScrollTarget()
        host?.setBrowsing(true)
    }

    func cancelDrag() {
        dragStartOffset = nil
        guard dragActive else { return }
        host?.syncPositionAfterSettle()
        dragActive = false
        host?.setBrowsing(false)
    }

    func beginInertia(velocity: CGFloat) {
        let startOffset = dragStartOffset
        dragStartOffset = nil
        guard let host, let metrics = scrollMetrics() else {
            dragActive = false
            host?.setBrowsing(false)
            return
        }
        let current = metrics.currentOffset
        let clampedVelocity = min(max(velocity, -3500), 3500)
        let projected: CGFloat
        if host.reduceMotion || abs(clampedVelocity) < 40 {
            projected = current
        } else {
            projected = min(max(current + clampedVelocity / 5.0, metrics.minOffset), metrics.maxOffset)
        }
        let target: CGFloat
        if host.snapItems != nil {
            let snapped = snapOffset(for: projected, metrics: metrics)
            if abs(clampedVelocity) < 40, let start = startOffset {
                let dragDelta = current - start
                if (dragDelta > 0 && snapped < start) || (dragDelta < 0 && snapped > start) {
                    target = current
                } else {
                    target = snapped
                }
            } else {
                target = snapped
            }
        } else {
            target = projected
        }
        if host.reduceMotion || abs(target - current) < 0.5 {
            if abs(target - current) >= 0.1 {
                scrollImmediate(to: target)
            }
            host.syncPositionAfterSettle()
            dragActive = false
            host.setBrowsing(false)
            return
        }
        inertiaStartOffset = current
        inertiaTargetOffset = target
        inertiaStartTime = CACurrentMediaTime()
        let dist = abs(target - current)
        let speed = max(abs(clampedVelocity), 450.0)
        inertiaDuration = min(0.45, max(0.18, Double(dist / speed) * 1.8))
        inertiaActive = true
        dragActive = false
        glideTarget = nil
        glideFinishPending = false
        startGlideTimer()
    }

    func stopMotion(clearBrowsing: Bool) {
        let wasActive = wheelActive || inertiaActive || dragActive || glideTimer != nil
        wheelDebounceWork?.cancel()
        wheelDebounceWork = nil
        glideTarget = nil
        glideFinishPending = false
        dragStartOffset = nil
        stopGlideTimer()
        wheelActive = false
        inertiaActive = false
        dragActive = false
        if clearBrowsing && wasActive {
            host?.setBrowsing(false)
        }
    }

    private func startGlideTimer() {
        glideLastTime = CACurrentMediaTime()
        guard glideTimer == nil else { return }
        let timer = Timer(timeInterval: 1.0 / 120.0, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated {
                self?.tickGlide()
            }
        }
        glideTimer = timer
        RunLoop.main.add(timer, forMode: .common)
    }

    private func stopGlideTimer() {
        glideTimer?.invalidate()
        glideTimer = nil
    }

    private func tickGlide() {
        if inertiaActive {
            let elapsed = CACurrentMediaTime() - inertiaStartTime
            let t = min(1.0, max(0.0, elapsed / max(inertiaDuration, 0.01)))
            let eased = 1.0 - pow(1.0 - t, 3.0)
            let next = inertiaStartOffset + (inertiaTargetOffset - inertiaStartOffset) * CGFloat(eased)
            scrollImmediate(to: next)
            if t >= 1.0 {
                stopGlideTimer()
                host?.syncPositionAfterSettle()
                inertiaActive = false
                host?.setBrowsing(false)
            }
            return
        }
        if let target = glideTarget, let metrics = scrollMetrics() {
            let now = CACurrentMediaTime()
            let dt = min(0.05, max(1.0 / 240.0, now - glideLastTime))
            glideLastTime = now
            let factor = CGFloat(1.0 - exp(-dt * 18.0))
            let next = metrics.currentOffset + (target - metrics.currentOffset) * factor
            if abs(target - next) < 0.4 {
                scrollImmediate(to: target)
                glideTarget = nil
                stopGlideTimer()
                if glideFinishPending {
                    finishWheelAndSync()
                }
            } else {
                scrollImmediate(to: next)
            }
            return
        }
        stopGlideTimer()
    }
}

/// Process-wide singleton managing shared local `NSEvent` monitors for
/// `wheel: cross` and `drag_scroll: true` across all mounted scroll views.
@MainActor
final class BernAppKitScrollCenter {
    static let shared = BernAppKitScrollCenter()

    private var controllers: [ObjectIdentifier: BernAppKitScrollController] = [:]
    private var wheelMonitor: Any?
    private var mouseMonitor: Any?
    private var resignObserver: NSObjectProtocol?
    private var suppressMonitor = false

    private struct DragCandidate {
        let controller: BernAppKitScrollController
        let area: CGFloat
    }

    private struct VelocitySample {
        let time: TimeInterval
        let offset: CGFloat
    }

    private struct ActiveDrag {
        let controller: BernAppKitScrollController
        let horizontal: Bool
        let isFlipped: Bool
        let anchorScreen: NSPoint
        let anchorOrigin: NSPoint
        var samples: [VelocitySample]
    }

    private var pendingCandidates: [DragCandidate] = []
    private var downScreen: NSPoint = .zero
    private weak var downWindow: NSWindow?
    private var activeDrag: ActiveDrag?
    private var cursorPushed = false

    private init() {}

    func register(_ controller: BernAppKitScrollController) {
        controllers[ObjectIdentifier(controller)] = controller
        syncMonitors()
    }

    func unregister(_ controller: BernAppKitScrollController) {
        controllers.removeValue(forKey: ObjectIdentifier(controller))
        if activeDrag?.controller === controller {
            abortActiveDrag()
        }
        pendingCandidates.removeAll { $0.controller === controller }
        syncMonitors()
    }

    private func syncMonitors() {
        let needsWheel = controllers.values.contains { $0.host?.wheelCross == true && $0.scrollView != nil }
        let needsDrag = controllers.values.contains { $0.host?.dragScroll == true && $0.scrollView != nil }

        if needsWheel && wheelMonitor == nil {
            wheelMonitor = NSEvent.addLocalMonitorForEvents(matching: .scrollWheel) { event in
                let consumed = MainActor.assumeIsolated {
                    BernAppKitScrollCenter.shared.dispatchWheel(event)
                }
                return consumed ? nil : event
            }
        } else if !needsWheel, let monitor = wheelMonitor {
            NSEvent.removeMonitor(monitor)
            wheelMonitor = nil
        }

        if needsDrag && mouseMonitor == nil {
            mouseMonitor = NSEvent.addLocalMonitorForEvents(
                matching: [.leftMouseDown, .leftMouseDragged, .leftMouseUp]
            ) { event in
                let consumed = MainActor.assumeIsolated {
                    BernAppKitScrollCenter.shared.dispatchMouse(event)
                }
                return consumed ? nil : event
            }
            resignObserver = NotificationCenter.default.addObserver(
                forName: NSApplication.didResignActiveNotification,
                object: nil,
                queue: .main
            ) { _ in
                MainActor.assumeIsolated {
                    BernAppKitScrollCenter.shared.abortActiveDrag()
                }
            }
        } else if !needsDrag, let monitor = mouseMonitor {
            abortActiveDrag()
            NSEvent.removeMonitor(monitor)
            mouseMonitor = nil
            if let resignObserver {
                NotificationCenter.default.removeObserver(resignObserver)
                self.resignObserver = nil
            }
        }
    }

    private func dispatchWheel(_ event: NSEvent) -> Bool {
        let mods = event.modifierFlags
        if mods.contains(.control) || mods.contains(.command) || mods.contains(.shift) {
            return false
        }
        guard let eventWindow = event.window, eventWindow.isVisible, eventWindow.attachedSheet == nil else {
            return false
        }
        // Preserve native trackpad two-finger scrolling and horizontal wheels.
        guard event.scrollingDeltaX == 0, event.scrollingDeltaY != 0 else { return false }
        let isMouseWheel = !event.hasPreciseScrollingDeltas
            || (event.phase.isEmpty && event.momentumPhase.isEmpty)
        guard isMouseWheel else { return false }

        var best: BernAppKitScrollController?
        var bestArea = CGFloat.greatestFiniteMagnitude
        for controller in controllers.values {
            guard let host = controller.host, host.wheelCross, host.axis == .horizontal,
                  let scroll = controller.scrollView,
                  scroll.window === eventWindow,
                  !scroll.isHiddenOrHasHiddenAncestor
            else { continue }
            let local = scroll.convert(event.locationInWindow, from: nil)
            // Check `bounds` as well as `visibleRect` so macOS 14+ non-clipping
            // `visibleRect` expansion never steals vertical wheels outside the scroll view.
            guard scroll.bounds.contains(local), scroll.visibleRect.contains(local) else { continue }
            let area = scroll.bounds.width * scroll.bounds.height
            if best == nil || area < bestArea {
                best = controller
                bestArea = area
            }
        }
        return best?.handleWheel(event) ?? false
    }

    private func dispatchMouse(_ event: NSEvent) -> Bool {
        if suppressMonitor { return false }
        switch event.type {
        case .leftMouseDown:
            handleMouseDown(event)
            return false
        case .leftMouseDragged:
            return handleMouseDragged(event)
        case .leftMouseUp:
            return handleMouseUp(event)
        default:
            return false
        }
    }

    private func handleMouseDown(_ event: NSEvent) {
        abortActiveDrag()
        pendingCandidates.removeAll()
        downWindow = nil

        let mods = event.modifierFlags
        if mods.contains(.control) || mods.contains(.command) { return }
        guard event.clickCount <= 1,
              let eventWindow = event.window,
              eventWindow.isVisible,
              eventWindow.attachedSheet == nil
        else { return }
        guard let hitView = eventWindow.contentView?.hitTest(event.locationInWindow) else { return }

        var matches: [DragCandidate] = []
        for controller in controllers.values {
            guard let host = controller.host, host.dragScroll,
                  let scroll = controller.scrollView,
                  scroll.window === eventWindow,
                  !scroll.isHiddenOrHasHiddenAncestor,
                  isValidDragTarget(hitView: hitView, locationInWindow: event.locationInWindow, scrollView: scroll),
                  let metrics = controller.scrollMetrics(),
                  metrics.maxOffset > metrics.minOffset + 0.5
            else { continue }
            let area = scroll.bounds.width * scroll.bounds.height
            matches.append(DragCandidate(controller: controller, area: area))
        }
        guard !matches.isEmpty else { return }
        matches.sort { $0.area < $1.area }
        matches[0].controller.stopMotion(clearBrowsing: true)
        pendingCandidates = matches
        downScreen = NSEvent.mouseLocation
        downWindow = eventWindow
    }

    private func handleMouseDragged(_ event: NSEvent) -> Bool {
        let screen = NSEvent.mouseLocation
        if activeDrag == nil {
            guard !pendingCandidates.isEmpty,
                  let eventWindow = event.window,
                  eventWindow === downWindow
            else { return false }

            let dx = screen.x - downScreen.x
            let dy = screen.y - downScreen.y
            guard hypot(dx, dy) >= 5.0 else { return false }

            let chosen = pendingCandidates.first { candidate in
                guard let host = candidate.controller.host else { return false }
                return host.axis == .horizontal ? abs(dx) > abs(dy) : abs(dy) > abs(dx)
            }
            pendingCandidates.removeAll()
            guard let chosen, let metrics = chosen.controller.scrollMetrics() else {
                return false
            }
            chosen.controller.beginDrag(startOffset: metrics.currentOffset)
            cancelUnderlyingPress(in: eventWindow, event: event)

            let flipped = metrics.scroll.documentView?.isFlipped ?? true
            let origin = metrics.clipView.bounds.origin
            activeDrag = ActiveDrag(
                controller: chosen.controller,
                horizontal: metrics.horizontal,
                isFlipped: flipped,
                anchorScreen: screen,
                anchorOrigin: origin,
                samples: [VelocitySample(time: event.timestamp, offset: metrics.currentOffset)]
            )
            if !cursorPushed {
                NSCursor.closedHand.push()
                cursorPushed = true
            }
            return true
        }

        guard var drag = activeDrag, let metrics = drag.controller.scrollMetrics() else {
            abortActiveDrag()
            return false
        }
        let targetOffset: CGFloat
        if drag.horizontal {
            targetOffset = drag.anchorOrigin.x - (screen.x - drag.anchorScreen.x)
        } else {
            let deltaY = screen.y - drag.anchorScreen.y
            targetOffset = drag.anchorOrigin.y + (drag.isFlipped ? deltaY : -deltaY)
        }
        let clamped = min(max(targetOffset, metrics.minOffset), metrics.maxOffset)
        drag.controller.scrollImmediate(to: clamped)

        let now = event.timestamp
        drag.samples.append(VelocitySample(time: now, offset: clamped))
        drag.samples.removeAll { now - $0.time > 0.08 }
        activeDrag = drag
        return true
    }

    private func handleMouseUp(_ event: NSEvent) -> Bool {
        pendingCandidates.removeAll()
        downWindow = nil
        guard let drag = activeDrag else { return false }
        activeDrag = nil
        popCursorIfNeeded()

        let velocity = computeVelocity(samples: drag.samples, releaseTime: event.timestamp)
        drag.controller.beginInertia(velocity: velocity)
        return true
    }

    private func abortActiveDrag() {
        pendingCandidates.removeAll()
        downWindow = nil
        popCursorIfNeeded()
        if let drag = activeDrag {
            activeDrag = nil
            drag.controller.cancelDrag()
        }
    }

    private func popCursorIfNeeded() {
        if cursorPushed {
            NSCursor.pop()
            cursorPushed = false
        }
    }

    private func computeVelocity(samples: [VelocitySample], releaseTime: TimeInterval) -> CGFloat {
        guard let last = samples.last, releaseTime - last.time <= 0.08,
              let first = samples.first
        else { return 0 }
        let dt = last.time - first.time
        guard dt > 0.004 else { return 0 }
        return (last.offset - first.offset) / CGFloat(dt)
    }

    private func isValidDragTarget(hitView: NSView, locationInWindow: NSPoint, scrollView: NSScrollView) -> Bool {
        let clipView = scrollView.contentView
        guard hitView.isDescendant(of: clipView) else { return false }

        let inScroll = scrollView.convert(locationInWindow, from: nil)
        if let h = scrollView.horizontalScroller, !h.isHidden, h.frame.contains(inScroll) {
            return false
        }
        if let v = scrollView.verticalScroller, !v.isHidden, v.frame.contains(inScroll) {
            return false
        }

        var cursor: NSView? = hitView
        while let view = cursor, view !== clipView {
            if view is NSTextView || view is NSScroller || view is NSSlider
                || view is NSStepper || view is NSComboBox || view is NSColorWell
                || view is NSSegmentedControl
            {
                return false
            }
            if let field = view as? NSTextField, field.isEditable {
                return false
            }
            cursor = view.superview
        }
        return true
    }

    /// Cancels any SwiftUI Button or press-watch tracking started on mouseDown
    /// without firing the button action or leaving pressed highlights stuck.
    private func cancelUnderlyingPress(in window: NSWindow, event: NSEvent) {
        let offscreen = NSPoint(x: -100_000, y: -100_000)
        guard let cancelDrag = NSEvent.mouseEvent(
            with: .leftMouseDragged,
            location: offscreen,
            modifierFlags: [],
            timestamp: event.timestamp,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: event.eventNumber,
            clickCount: 1,
            pressure: 0
        ), let cancelUp = NSEvent.mouseEvent(
            with: .leftMouseUp,
            location: offscreen,
            modifierFlags: [],
            timestamp: event.timestamp,
            windowNumber: window.windowNumber,
            context: nil,
            eventNumber: event.eventNumber,
            clickCount: 1,
            pressure: 0
        ) else { return }
        suppressMonitor = true
        window.sendEvent(cancelDrag)
        window.sendEvent(cancelUp)
        suppressMonitor = false
    }
}

// MARK: - Window-level image heroes

struct BernHeroScopeExitProbe: NSViewRepresentable {
    let scope: UUID
    let exiting: Bool

    func makeNSView(context: Context) -> ProbeView {
        let view = ProbeView()
        view.scope = scope
        view.exiting = exiting
        return view
    }

    func updateNSView(_ view: ProbeView, context: Context) {
        view.scope = scope
        view.exiting = exiting
        view.fireIfNeeded()
    }

    @MainActor final class ProbeView: NSView {
        var scope = UUID()
        var exiting = false
        private var fired = false

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            fireIfNeeded()
        }

        func fireIfNeeded() {
            guard exiting, !fired, let window else { return }
            fired = true
            let scope = self.scope
            DispatchQueue.main.async { [weak window] in
                guard let window else { return }
                BernWindowImageHeroes.forWindow(window).exitScope(scope)
            }
        }
    }
}

/// A geometry probe leaves the SwiftUI image's layout and accessibility
/// intact. Only its pixels move to the window overlay during a flight.
struct BernPictureHeroProbe: NSViewRepresentable {
    let id: String
    var scopes: Set<UUID> = []
    let picture: BernPicture?
    let fit: BernImageFit
    let corner: CGFloat
    let motion: BernMotion
    let reduced: Bool
    var exiting = false
    var inert = false
    /// Fly what the window shows where the element is, for elements other
    /// than images.
    var capturesView = false
    let visibility: (Bool) -> Void
    /// The element has been handed to the window's flights, flying or not.
    var entered: () -> Void = {}

    func makeNSView(context: Context) -> BernPictureHeroAnchor { BernPictureHeroAnchor() }
    func updateNSView(_ view: BernPictureHeroAnchor, context: Context) {
        if view.key != id { view.detach() }
        view.key = id
        view.scopes = scopes
        if let picture { view.picture = picture }
        view.capturesView = capturesView
        view.fit = fit
        view.corner = corner
        view.motion = motion
        view.reduced = reduced
        view.inert = inert
        view.visibility = visibility
        view.entered = entered
        if exiting {
            view.exiting = true
            view.detach()
        } else if !view.exiting {
            view.schedule()
        }
    }
    static func dismantleNSView(_ view: BernPictureHeroAnchor, coordinator: ()) { view.detach() }
}

@MainActor
final class BernPictureHeroAnchor: NSView {
    var key = ""
    var scopes: Set<UUID> = []
    var picture: BernPicture?
    var fit = BernImageFit.cover
    var corner: CGFloat = 0
    var motion = BernMotion(period: 0.48, damping: 0.86)
    var reduced = false
    var exiting = false
    var inert = false
    var capturesView = false
    var visibility: ((Bool) -> Void)?
    var entered: (() -> Void)?
    weak var heroes: BernWindowImageHeroes?
    var attached = false
    /// Where the element was at its last layout, in the overlay, for when
    /// its container leaves the window before it does.
    var lastRect: CGRect?
    private var scheduled = false
    private var clipObserver: NSObjectProtocol?

    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow !== window {
            if let clipObserver {
                NotificationCenter.default.removeObserver(clipObserver)
                self.clipObserver = nil
            }
            detach()
        }
        super.viewWillMove(toWindow: newWindow)
    }
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if let clipObserver {
            NotificationCenter.default.removeObserver(clipObserver)
            self.clipObserver = nil
        }
        if let clip = enclosingScrollView?.contentView {
            clip.postsBoundsChangedNotifications = true
            clipObserver = NotificationCenter.default.addObserver(
                forName: NSView.boundsDidChangeNotification, object: clip, queue: .main
            ) { [weak self] _ in
                MainActor.assumeIsolated {
                    guard let self, !self.inert, !self.exiting, let heroes = self.heroes else { return }
                    self.lastRect = heroes.rect(of: self)
                }
            }
        }
        schedule()
    }
    override func layout() { super.layout(); schedule() }

    func schedule() {
        guard !exiting, !scheduled else { return }
        scheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self, !self.exiting else { return }
            self.scheduled = false
            guard let window = self.window, self.bounds.width > 0, self.bounds.height > 0 else { return }
            let heroes = BernWindowImageHeroes.forWindow(window)
            if self.picture == nil && !self.capturesView {
                self.picture = heroes.existingPicture(for: self.key)
            }
            guard self.picture != nil || self.capturesView else { return }
            self.heroes = heroes
            if !self.inert {
                self.lastRect = heroes.rect(of: self)
            }
            if self.reduced { heroes.finish(self.key) }
            guard !self.attached else { return }
            self.attached = true
            heroes.enter(self)
            self.entered?()
        }
    }

    func detach() {
        guard attached else { return }
        heroes?.leave(self)
        attached = false
    }

    fileprivate func snapshot(in overlay: NSView) -> BernHeroPicture? {
        if capturesView { return capture(in: overlay) }
        guard let picture, window != nil, bounds.width > 0, bounds.height > 0 else { return nil }
        let rect = convert(bounds, to: overlay)
        guard rect.width > 0, rect.height > 0 else { return nil }
        let image = SwiftUI.Image(decorative: picture.image, scale: 1, orientation: picture.orientation).resizable()
        let fitted: AnyView
        switch fit {
        case .cover: fitted = AnyView(image.aspectRatio(contentMode: .fill))
        case .contain: fitted = AnyView(image.aspectRatio(contentMode: .fit))
        case .fill: fitted = AnyView(image)
        }
        let renderer = ImageRenderer(content: fitted.frame(width: bounds.width, height: bounds.height).clipped())
        renderer.scale = window?.backingScaleFactor ?? 2
        guard let pixels = renderer.cgImage else { return nil }
        return BernHeroPicture(rect: rect, image: NSImage(cgImage: pixels, size: bounds.size),
            corner: corner * rect.width / bounds.width)
    }
}

extension BernPictureHeroAnchor {
    /// What the window draws over the element's frame.
    fileprivate func capture(in overlay: NSView) -> BernHeroPicture? {
        guard let content = window?.contentView, bounds.width > 0, bounds.height > 0 else { return nil }
        let rect = convert(bounds, to: content).intersection(content.bounds)
        guard rect.width > 0, rect.height > 0,
              let pixels = content.bitmapImageRepForCachingDisplay(in: rect) else { return nil }
        content.cacheDisplay(in: rect, to: pixels)
        let image = NSImage(size: rect.size)
        image.addRepresentation(pixels)
        return BernHeroPicture(rect: content.convert(rect, to: overlay), image: image, corner: corner)
    }
}

/// A shared element other than an image on macOS: during the change the
/// element is hidden and a picture of it flies above the window, from the
/// element it replaces, cross-fading between the two. The element itself
/// is never moved or scaled: a split view laid out or transformed on the
/// way loses its toolbar safe area for good, its columns ending up under
/// the title bar.
struct BernViewHero: ViewModifier {
    let id: String
    let motion: BernMotion
    @BernReducedMotion private var reduce
    @State private var flying = false

    func body(content: Content) -> some View {
        content
            .opacity(flying ? 0 : 1)
            .background(BernPictureHeroProbe(id: id, picture: nil, fit: .fill, corner: 0,
                motion: motion, reduced: reduce || bernForcedReduceMotion, capturesView: true,
                visibility: { hidden in
                    var transaction = Transaction()
                    transaction.disablesAnimations = true
                    withTransaction(transaction) { flying = hidden }
                }))
    }
}

private struct BernHeroPicture {
    var rect: CGRect
    let image: NSImage
    var corner: CGFloat
}

/// Native view above every hosting view of the split. It never takes
/// clicks, focus or accessibility away from the real controls.
private final class BernHeroOverlay: NSView {
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func accessibilityIsIgnored() -> Bool { true }
}

private final class BernHeroFlightView: NSView {
    let from: NSImage
    let to: NSImage
    var progress: CGFloat = 0
    var corner: CGFloat = 0
    init(from: NSImage, to: NSImage) {
        self.from = from; self.to = to
        super.init(frame: .zero)
        // Layer-backed, so the picture can fade out once it has landed.
        wantsLayer = true
    }
    required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }
    override var isFlipped: Bool { true }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func draw(_ dirtyRect: NSRect) {
        NSBezierPath(roundedRect: bounds, xRadius: max(0, corner), yRadius: max(0, corner)).addClip()
        from.draw(in: bounds, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
        to.draw(in: bounds, from: .zero, operation: .sourceOver, fraction: min(1, max(0, progress)), respectFlipped: true, hints: nil)
    }
}

@MainActor
final class BernWindowImageHeroes {
    private static let windows = NSMapTable<NSWindow, BernWindowImageHeroes>.weakToStrongObjects()
    static func forWindow(_ window: NSWindow) -> BernWindowImageHeroes {
        if let existing = windows.object(forKey: window) { return existing }
        let heroes = BernWindowImageHeroes()
        heroes.window = window
        windows.setObject(heroes, forKey: window)
        return heroes
    }
    private weak var window: NSWindow?
    private let overlay = BernHeroOverlay()
    private class Entry {
        weak var anchor: BernPictureHeroAnchor?
        init(_ anchor: BernPictureHeroAnchor) { self.anchor = anchor }
    }
    private struct Departure {
        let picture: BernHeroPicture
        let time: TimeInterval
    }
    @MainActor private class Flight {
        let view: BernHeroFlightView
        let from: BernHeroPicture
        var to: BernHeroPicture
        weak var source: BernPictureHeroAnchor?
        weak var destination: BernPictureHeroAnchor?
        let motion: BernMotion
        let started = ProcessInfo.processInfo.systemUptime
        var progress: Double = 0
        init(from: BernHeroPicture, to: BernHeroPicture, source: BernPictureHeroAnchor?, destination: BernPictureHeroAnchor) {
            self.from = from; self.to = to; self.source = source; self.destination = destination
            self.motion = destination.motion
            view = BernHeroFlightView(from: from.image, to: to.image)
            view.frame = from.rect; view.corner = from.corner
        }
    }
    private var entries: [String: [Entry]] = [:]
    private var departed: [String: Departure] = [:]
    private var flights: [String: Flight] = [:]
    private var timer: Timer?

    private func prepareOverlay() -> Bool {
        guard let parent = window?.contentView?.superview ?? window?.contentView else { return false }
        if overlay.superview !== parent {
            overlay.removeFromSuperview()
            overlay.frame = parent.bounds
            overlay.autoresizingMask = [.width, .height]
            parent.addSubview(overlay, positioned: .above, relativeTo: nil)
        }
        return true
    }

    func enter(_ anchor: BernPictureHeroAnchor) {
        guard prepareOverlay() else { return }
        let key = anchor.key
        var previous = entries[key]?.last?.anchor
        var from = previous?.snapshot(in: overlay)
        if let previous, previous.inert, let saved = previous.lastRect {
            from?.rect = saved
        }
        if let departure = departed.removeValue(forKey: key),
           ProcessInfo.processInfo.systemUptime - departure.time < 0.3 {
            from = departure.picture
            previous = nil
        }
        // Reverse from the pixels currently on screen, including when
        // another state change arrives before the first flight settles.
        if let flight = flights[key] {
            from = BernHeroPicture(rect: flight.view.frame, image: flight.to.image, corner: flight.view.corner)
            previous = flight.destination
            finish(key)
        }
        entries[key, default: []].removeAll { $0.anchor == nil || $0.anchor === anchor }
        entries[key, default: []].append(Entry(anchor))
        guard !anchor.reduced, let from, let to = anchor.snapshot(in: overlay),
              from.rect != to.rect else { return }
        let flight = Flight(from: from, to: to, source: previous, destination: anchor)
        flights[key] = flight
        previous?.visibility?(true)
        anchor.visibility?(true)
        overlay.addSubview(flight.view)
        if timer == nil {
            let clock = Timer(timeInterval: 1 / 120.0, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated { self?.tick() }
            }
            timer = clock
            RunLoop.main.add(clock, forMode: .common)
        }
    }

    func existingPicture(for key: String) -> BernPicture? {
        entries[key]?.last(where: { $0.anchor?.picture != nil })?.anchor?.picture
    }

    func isFlyingOrLayered(_ key: String) -> Bool {
        if flights[key] != nil { return true }
        let live = entries[key]?.filter { $0.anchor?.attached == true }.count ?? 0
        return live >= 2
    }

    func exitScope(_ scope: UUID) {
        var matching: [BernPictureHeroAnchor] = []
        for list in entries.values {
            for entry in list {
                if let anchor = entry.anchor, anchor.scopes.contains(scope), anchor.attached {
                    matching.append(anchor)
                }
            }
        }
        for anchor in matching {
            anchor.exiting = true
            anchor.detach()
        }
    }

    /// Whether an element with `key` that mounts now will fly in: another
    /// one with the key is on screen, or left it a moment ago. The new
    /// element stays hidden from its first frame until its flight begins,
    /// rather than showing for a frame in its own place.
    func expects(_ key: String) -> Bool {
        if let departure = departed[key],
           ProcessInfo.processInfo.systemUptime - departure.time < 0.3 {
            return true
        }
        return entries[key]?.contains { $0.anchor?.attached == true } == true
    }

    /// Where `anchor` is in the overlay.
    func rect(of anchor: BernPictureHeroAnchor) -> CGRect? {
        guard prepareOverlay() else { return nil }
        return anchor.convert(anchor.bounds, to: overlay)
    }

    func leave(_ anchor: BernPictureHeroAnchor) {
        let key = anchor.key
        // An element whose container has already left the window no longer
        // converts to it; it departs from where it was last laid out.
        let connected = anchor.window?.contentView.map { anchor.isDescendant(of: $0) } == true
        let wasTop = entries[key]?.last?.anchor === anchor
        var fromPicture: BernHeroPicture?
        if let active = flights[key], active.destination === anchor {
            fromPicture = BernHeroPicture(rect: active.view.frame, image: active.to.image, corner: active.view.corner)
            finish(key)
        } else if wasTop,
                  let from = (anchor.exiting ? anchor.lastRect : nil) ?? (connected ? rect(of: anchor) : anchor.lastRect),
                  var picture = anchor.snapshot(in: overlay) {
            picture.rect = from
            fromPicture = picture
        }
        entries[key]?.removeAll { $0.anchor == nil || $0.anchor === anchor }
        if entries[key]?.isEmpty == true { entries.removeValue(forKey: key) }

        // When an upper overlay hero leaves in a `disappear:` transition while
        // an underlying anchor of the same key remains mounted below it, fly
        // back into that anchor at once.
        if anchor.exiting,
           wasTop,
           let underlying = entries[key]?.last?.anchor,
           underlying.attached,
           !anchor.reduced && !underlying.reduced,
           prepareOverlay(),
           let from = fromPicture,
           var to = underlying.snapshot(in: overlay) {
            if let saved = underlying.lastRect,
               underlying.inert || to.rect != saved {
                to.rect = saved
            }
            if from.rect == to.rect { return }
            let flight = Flight(from: from, to: to, source: anchor, destination: underlying)
            flights[key] = flight
            anchor.visibility?(true)
            underlying.visibility?(true)
            overlay.addSubview(flight.view)
            if timer == nil {
                let clock = Timer(timeInterval: 1 / 120.0, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.tick() }
                }
                timer = clock
                RunLoop.main.add(clock, forMode: .common)
            }
            return
        }

        if let picture = fromPicture {
            departed[key] = Departure(picture: picture, time: ProcessInfo.processInfo.systemUptime)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
                guard let self, let record = self.departed[key],
                      ProcessInfo.processInfo.systemUptime - record.time >= 0.3 else { return }
                self.departed.removeValue(forKey: key)
            }
        }
        // A replacement may mount later in this layout pass. Let it
        // retarget before retiring a flight whose destination was removed.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
            guard let self, let flight = self.flights[key], flight.destination?.attached != true else { return }
            self.finish(key)
        }
    }

    func finish(_ key: String) {
        guard let flight = flights.removeValue(forKey: key) else { return }
        flight.source?.visibility?(false)
        flight.destination?.visibility?(false)
        flight.view.removeFromSuperview()
        if flights.isEmpty { timer?.invalidate(); timer = nil }
    }

    /// The flight has reached its place: the elements show again and the
    /// picture fades out over them, so whatever came in over the element
    /// meanwhile (controls, a video) is not cut in all at once.
    private func land(_ key: String) {
        guard let flight = flights.removeValue(forKey: key) else { return }
        flight.source?.visibility?(false)
        flight.destination?.visibility?(false)
        let view = flight.view
        let duration = 0.15 * bernMotionScale
        NSAnimationContext.runAnimationGroup { context in
            context.duration = duration
            view.animator().alphaValue = 0
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + duration) { view.removeFromSuperview() }
        if flights.isEmpty { timer?.invalidate(); timer = nil }
    }

    private func tick() {
        let now = ProcessInfo.processInfo.systemUptime
        for (key, flight) in flights {
            guard window?.isVisible == true, flight.destination?.reduced != true else { finish(key); continue }
            // Keep the last pixels while the next layout pass mounts a
            // replacement; leave() retires abandoned destinations.
            guard let destination = flight.destination, destination.attached else { continue }
            if !destination.inert && !destination.exiting,
               destination.window != nil,
               let live = rect(of: destination),
               live.width > 0 && live.height > 0 {
                flight.to.rect = live
            }
            let t = (now - flight.started) / bernMotionScale
            let omega = 2 * Double.pi / max(0.01, flight.motion.period)
            let damping = max(0.01, flight.motion.damping)
            let p: Double
            if damping < 1 {
                let frequency = omega * sqrt(1 - damping * damping)
                p = 1 - exp(-damping * omega * t) * (cos(frequency * t) + damping * omega / frequency * sin(frequency * t))
            } else if damping == 1 {
                p = 1 - exp(-omega * t) * (1 + omega * t)
            } else {
                let root = sqrt(damping * damping - 1)
                let a = -omega * (damping - root), b = -omega * (damping + root)
                p = 1 - (b * exp(a * t) - a * exp(b * t)) / (b - a)
            }
            let mix = { (a: CGFloat, b: CGFloat) in a + (b - a) * p }
            flight.view.frame = CGRect(x: mix(flight.from.rect.minX, flight.to.rect.minX),
                y: mix(flight.from.rect.minY, flight.to.rect.minY),
                width: max(1, mix(flight.from.rect.width, flight.to.rect.width)),
                height: max(1, mix(flight.from.rect.height, flight.to.rect.height)))
            flight.view.corner = mix(flight.from.corner, flight.to.corner)
            flight.view.progress = p
            flight.view.needsDisplay = true
            // Settled once no edge is half a point from its place or moved
            // more than that since the last tick: the spring's long tail
            // would keep the picture over the window for no visible change.
            let from = flight.from.rect, to = flight.to.rect
            let travel = max(abs(to.minX - from.minX), abs(to.minY - from.minY),
                             abs(to.maxX - from.maxX), abs(to.maxY - from.maxY), 1)
            let settled = abs(p - 1) * travel < 0.5 && abs(p - flight.progress) * travel < 0.5
            flight.progress = p
            if (t > flight.motion.period && settled) || t > 5 { land(key) }
        }
    }
}

// MARK: - Search field

private final class BernAutoFocusSearchField: NSSearchField {
    var pendingAutoFocus = false
    var onAutoFocusScheduled: (@MainActor () -> Void)?

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard pendingAutoFocus, window != nil else { return }
        pendingAutoFocus = false
        onAutoFocusScheduled?()
        DispatchQueue.main.async { [weak self] in
            guard let self, let window = self.window else { return }
            window.makeFirstResponder(self)
        }
    }
}

/// The platform's search field for a `Search` in the page: AppKit's own,
/// whose field editor keeps Chinese input composing until it is done.
struct BernSearchInput: NSViewRepresentable {
    let text: Binding<String>
    let prompt: String
    var fontSize: CGFloat? = nil
    let editing: Binding<Bool>
    let focusRequest: Int
    var autoFocus: Bool = false
    let up: () -> Void
    let down: () -> Void
    let submit: () -> Void
    let cancel: () -> Void

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    func makeNSView(context: Context) -> NSSearchField {
        let field = BernAutoFocusSearchField()
        if let fontSize { field.font = .systemFont(ofSize: fontSize) }
        field.placeholderString = prompt
        field.stringValue = text.wrappedValue
        field.delegate = context.coordinator
        field.sendsSearchStringImmediately = true
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.setAccessibilityLabel(prompt)
        field.onAutoFocusScheduled = { [weak coordinator = context.coordinator] in
            coordinator?.didAutoFocus = true
        }
        if autoFocus { field.pendingAutoFocus = true }
        return field
    }

    func updateNSView(_ field: NSSearchField, context: Context) {
        context.coordinator.owner = self
        field.placeholderString = prompt
        if field.stringValue != text.wrappedValue && !((field.currentEditor() as? NSTextView)?.hasMarkedText() ?? false) {
            field.stringValue = text.wrappedValue
        }
        if autoFocus && !context.coordinator.didAutoFocus {
            if let window = field.window {
                context.coordinator.didAutoFocus = true
                if let autoField = field as? BernAutoFocusSearchField {
                    autoField.pendingAutoFocus = false
                }
                DispatchQueue.main.async { window.makeFirstResponder(field) }
            } else if let autoField = field as? BernAutoFocusSearchField {
                autoField.pendingAutoFocus = true
            }
        }
        if context.coordinator.focusRequest != focusRequest {
            context.coordinator.focusRequest = focusRequest
            DispatchQueue.main.async { field.window?.makeFirstResponder(field) }
        }
    }

    @MainActor final class Coordinator: NSObject, NSSearchFieldDelegate {
        var owner: BernSearchInput
        var focusRequest: Int
        var didAutoFocus = false
        init(_ owner: BernSearchInput) {
            self.owner = owner
            focusRequest = owner.focusRequest
        }
        func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSSearchField else { return }
            owner.text.wrappedValue = field.stringValue
        }
        func controlTextDidBeginEditing(_ notification: Notification) { owner.editing.wrappedValue = true }
        func controlTextDidEndEditing(_ notification: Notification) { owner.editing.wrappedValue = false }
        func control(_ control: NSControl, textView: NSTextView, doCommandBy selector: Selector) -> Bool {
            guard !textView.hasMarkedText() else { return false }
            switch selector {
            case #selector(NSResponder.moveUp(_:)): owner.up(); return true
            case #selector(NSResponder.moveDown(_:)): owner.down(); return true
            case #selector(NSResponder.insertNewline(_:)): owner.submit(); return true
            case #selector(NSResponder.cancelOperation(_:)): owner.cancel(); return true
            default: return false
            }
        }
    }
}

// MARK: - Application icon

/// The icon `WindowSet(icon:)` chooses: the Dock shows the alternate icon
/// of that asset name while the app runs; `nil` goes back to the bundle's
/// icon. Finder and the Dock show the bundle's icon while it is closed:
/// changing that would change the signed bundle.
struct BernIconChoice: ViewModifier {
    let icon: String?

    func body(content: Content) -> some View {
        content.onChange(of: icon, initial: true) {
            NSApplication.shared.applicationIconImage = icon.flatMap { NSImage(named: $0) }
            NSApplication.shared.dockTile.display()
        }
    }
}


// MARK: - Photos

/// A Mac's pictures and videos are files the user saves where they like; the
/// engine's `save_image` and `save_video` are for phones.
enum BernPhotos {
    static func save(_ path: String) -> Int32 { 1 }
    static func saveVideo(_ path: String, writeReply: (String) -> Void) -> Int32 { 1 }
}

// MARK: - Clipboard

/// The general pasteboard: `copy_text` of the engine, `paste:` of controls.
@MainActor
enum BernClipboard {
    nonisolated static let available = true

    static func copy(_ text: String) {
        let board = NSPasteboard.general
        board.clearContents()
        board.setString(text, forType: .string)
    }

    nonisolated static func copyImage(_ pngData: Data) {
        let board = NSPasteboard.general
        board.clearContents()
        board.setData(pngData, forType: .png)
        if let image = NSImage(data: pngData), let tiff = image.tiffRepresentation {
            board.setData(tiff, forType: .tiff)
        }
    }

    /// Lightweight check for whether the pasteboard currently contains an image.
    nonisolated static func hasImage() -> Bool {
        let board = NSPasteboard.general
        if let types = board.types {
            if types.contains(.png) || types.contains(.tiff) {
                return true
            }
        }
        return board.canReadObject(forClasses: [NSImage.self], options: nil)
    }

    /// Read PNG bytes from the pasteboard, converting TIFF/image payloads to PNG when needed.
    nonisolated static func readImagePNG() -> Data? {
        let board = NSPasteboard.general
        if let png = board.data(forType: .png), !png.isEmpty { return png }
        if let tiff = board.data(forType: .tiff),
           let rep = NSBitmapImageRep(data: tiff),
           let png = rep.representation(using: .png, properties: [:])
        {
            return png
        }
        if let image = NSImage(pasteboard: board),
           let tiff = image.tiffRepresentation,
           let rep = NSBitmapImageRep(data: tiff),
           let png = rep.representation(using: .png, properties: [:])
        {
            return png
        }
        return nil
    }

    /// The text on the clipboard goes to `give`, unless there is none.
    static func paste(then give: @escaping @MainActor (String) -> Void) {
        if let text = NSPasteboard.general.string(forType: .string), !text.isEmpty { give(text) }
    }
}
