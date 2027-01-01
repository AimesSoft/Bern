// Bern SwiftUI runtime: the iOS part. Generated build input; do not edit.
//
// Where the app can open several windows (iPad), every Bern window but
// settings is a window of its own; settings, and on iPhone every window,
// is a virtual window in the primary window's scene, presented as iOS
// presents them: the primary window fills the scene and the other windows
// are sheets over it, the latest on top. Covered windows keep their drafts
// but cannot come forward until the windows over them close, so they
// report neither `activate` nor `close` as available. What the system
// does — a window or sheet closed by the user, a scene going to the
// background — is reported to the session runtime as a fact.

import AVKit
#if os(iOS)
import Photos
import PhotosUI
#endif
import SwiftUI
import UIKit
import UIKit.UIGestureRecognizerSubclass
import UniformTypeIdentifiers

// MARK: - Platform state

/// Where a window instance shows, its scene's phase, and whether its root
/// declared a close check, which decides whether its sheet may be swiped
/// away.
@MainActor
@Observable
final class BernWindowPlatform {
    var hasCloseCheck = false
    #if os(iOS)
    /// Whether this iPad window is currently in windowed / multi-window mode
    /// where the system top menu bar is available; always `false` in
    /// single-window full-screen mode and on iPhone.
    var isWindowed = false
    /// Leading horizontal inset reserved for iPadOS 26+ window traffic-light
    /// controls in windowed / multi-window mode; `0` otherwise.
    var windowControlsLeadingInset: CGFloat = 0
    #endif
    /// The root's frame in its window, in points.
    @ObservationIgnored var frame: CGRect = .zero
    /// The system window the root is in: its own, or the primary's for a
    /// sheet.
    @ObservationIgnored weak var window: UIWindow?
    @ObservationIgnored var phase: ScenePhase = .active
    /// Whether the window appears active: iPadOS keeps the scenes of
    /// several windows active, and only the front one appears active.
    @ObservationIgnored var appearsActive = true
    @ObservationIgnored var observers: [NSObjectProtocol] = []

    #if os(iOS)
    /// Recomputes `isWindowed` and `windowControlsLeadingInset` from `window`
    /// and its `windowScene`, writing back only when a value changes past the
    /// convergence threshold so layout callbacks never form a write-back loop.
    func updateWindowingState() {
        guard UIDevice.current.userInterfaceIdiom == .pad, let window else {
            if isWindowed { isWindowed = false }
            if windowControlsLeadingInset != 0 { windowControlsLeadingInset = 0 }
            return
        }
        let screenBounds = window.windowScene?.screen.bounds ?? .zero
        let isSmallerThanScreen: Bool
        if screenBounds.width > 0, screenBounds.height > 0,
            window.bounds.width > 0, window.bounds.height > 0
        {
            isSmallerThanScreen =
                window.bounds.width < screenBounds.width - 1.0
                || window.bounds.height < screenBounds.height - 1.0
        } else {
            isSmallerThanScreen = false
        }
        var cornerLeading: CGFloat = 0
        if #available(iOS 26.0, *) {
            cornerLeading = window.directionalEdgeInsets(
                for: .safeArea(cornerAdaptation: .horizontal)
            ).leading
        }
        let hasTrafficLightsInset = cornerLeading >= 44.0
        let windowed = isSmallerThanScreen || hasTrafficLightsInset
        let inset: CGFloat
        if windowed, #available(iOS 26.0, *) {
            inset = max(76.0, cornerLeading)
        } else {
            inset = 0
        }
        if isWindowed != windowed {
            isWindowed = windowed
        }
        if abs(inset - windowControlsLeadingInset) > 0.5 {
            windowControlsLeadingInset = inset
        }
    }
    #endif
}

/// The windows of the app: whether they can be windows of their own, and
/// the virtual ones in the primary window's scene.
@MainActor
@Observable
final class BernHostPlatform {
    /// Windows other than settings are windows of their own: the app runs
    /// where it can open several windows (iPad).
    @ObservationIgnored var nativeWindows = false
    /// Without windows of their own: whether the primary window fills the
    /// scene; closed, the scene offers to open it again.
    var primaryOpen = true
    /// Window kinds shown as sheets over the primary window, bottom first.
    var sheets: [String] = []
    /// Non-modal floating utility windows hosted inside the primary scene,
    /// kept in insertion order so SwiftUI preserves each card's view identity.
    var floatingWindows: [String] = []
    /// Stacking order of `floatingWindows`, bottom first (last is frontmost).
    var floatingWindowOrder: [String] = []
    #if !os(tvOS)
    @ObservationIgnored var openWindow: OpenWindowAction?
    @ObservationIgnored var dismissWindow: DismissWindowAction?
    #endif
}

extension BernWindowContext {
    func reportFacts() {
        BernHost.shared.reportFacts(self)
    }

    func closeCheckChanged() {
        platform.hasCloseCheck = closeCheck != nil
    }

    /// The room the window has before its first layout measures it. Where
    /// every window is in the one scene, the scene's size: the primary
    /// window fills it, and nothing over it is larger. Windows of their
    /// own (iPad) may open at any size, so the largest screen's. Never
    /// less than the window gets, so a wide window never builds a narrow
    /// layout first.
    var unmeasuredSize: CGSize {
        let scenes = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.session.role == .windowApplication }
        if !BernHost.shared.platform.nativeWindows, scenes.count == 1 {
            let size = scenes[0].coordinateSpace.bounds.size
            if size.width > 0, size.height > 0 { return size }
        }
        let screens = scenes.map(\.screen.bounds.size)
        guard let width = screens.map(\.width).max(), let height = screens.map(\.height).max(), width > 0 else {
            return CGSize(width: CGFloat.infinity, height: CGFloat.infinity)
        }
        return CGSize(width: width, height: height)
    }

    /// The system window the root is in; its key status is the window's
    /// focus.
    func found(_ window: UIWindow?) {
        guard let window, window !== platform.window else { return }
        platform.window = window
        #if os(iOS)
        platform.updateWindowingState()
        #endif
        for observer in platform.observers { NotificationCenter.default.removeObserver(observer) }
        platform.observers = [UIWindow.didBecomeKeyNotification, UIWindow.didResignKeyNotification].map { name in
            NotificationCenter.default.addObserver(forName: name, object: window, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.reportFacts() }
            }
        }
        reportFacts()
    }
}

// MARK: - Windows

extension BernHost {
    /// Secondary and utility windows on iOS/iPadOS stay inside the primary
    /// scene as virtual sheets or in-app floating panels instead of spawning
    /// separate full-screen scenes.
    func platformWillStart() {
        platform.nativeWindows = false
        bern_app_native_windows(0)
        // Set the playback audio session before the Rust engine opens any
        // CoreAudio output unit, so iOS marks the stream Now Playing eligible
        // for the Lock Screen, Control Center and Dynamic Island.
        if (Bundle.main.object(forInfoDictionaryKey: "UIBackgroundModes") as? [String])?.contains("audio") == true {
            try? AVAudioSession.sharedInstance().setCategory(.playback)
            try? AVAudioSession.sharedInstance().setActive(true)
            UIApplication.shared.beginReceivingRemoteControlEvents()
        }
    }

    func platformDidStart() {}

    #if !os(tvOS)
    func registerActions(openWindow: OpenWindowAction, dismissWindow: DismissWindowAction) {
        platform.openWindow = openWindow
        platform.dismissWindow = dismissWindow
    }
    #endif

    /// Whether a window kind is a window of its own rather than virtual.
    func isNative(_ kindID: String) -> Bool {
        guard let kind = kinds.first(where: { $0.id == kindID }) else { return platform.nativeWindows }
        return platform.nativeWindows && !kind.isSettings && !kind.isDialog && !kind.isUtility
    }

    func bringFloatingToFront(_ slot: String) {
        guard platform.floatingWindows.contains(slot) else { return }
        if platform.floatingWindowOrder.last == slot { return }
        platform.floatingWindowOrder.removeAll { $0 == slot }
        platform.floatingWindowOrder.append(slot)
    }

    /// Open a window kind. Utility windows open as non-modal in-app floating
    /// panels on iOS/iPadOS; other secondary windows open as sheets over the
    /// primary window.
    func open(_ kindID: String, key: String = "") {
        guard let kind = kinds.first(where: { $0.id == kindID }), !kind.isAttached else { return }
        let resolvedKey = kind.isMulti ? key : ""
        if isNative(kindID) {
            // The value identifies the window, so an open one comes forward.
            #if !os(tvOS)
            let sceneValue = kind.isMulti ? resolvedKey : kindID
            platform.openWindow?(id: kindID, value: sceneValue)
            #endif
        } else if kindID == primary {
            platform.primaryOpen = true
        } else {
            let slot = Self.instanceSlot(kindID, key: resolvedKey)
            #if !os(tvOS)
            if kind.isUtility {
                if !platform.floatingWindows.contains(slot) {
                    platform.floatingWindows.append(slot)
                }
                bringFloatingToFront(slot)
                return
            }
            #endif
            if !platform.sheets.contains(slot) {
                platform.sheets.append(slot)
            }
        }
    }

    /// Whether a sheet covers the window: modal sheets cover the primary
    /// window, floating panels, and the sheets below them.
    func isCovered(_ context: BernWindowContext) -> Bool {
        if let index = platform.sheets.firstIndex(of: context.instanceSlot) {
            return index < platform.sheets.count - 1
        }
        if context.kindID == primary || platform.floatingWindows.contains(context.instanceSlot) {
            return !platform.sheets.isEmpty
        }
        return false
    }

    private func covered(_ context: BernWindowContext) -> BernCommandFailure {
        BernCommandFailure(
            code: "target_unavailable",
            message: "`\(context.id)` is covered by another window; close the windows over it first")
    }

    /// A window of its own comes forward; a floating panel moves to the front
    /// of the overlay stack; a covered window cannot, as iOS cannot bring it
    /// over the sheets above it.
    func activate(_ context: BernWindowContext) throws {
        guard !isCovered(context) else { throw covered(context) }
        #if !os(tvOS)
        if platform.floatingWindows.contains(context.instanceSlot) {
            bringFloatingToFront(context.instanceSlot)
            refreshFacts()
            return
        }
        if isNative(context.kindID) {
            let isMulti = kinds.first(where: { $0.id == context.kindID })?.isMulti ?? false
            let sceneValue = isMulti ? context.key : context.kindID
            platform.openWindow?(id: context.kindID, value: sceneValue)
        }
        #endif
    }

    func syncOverlay(_ overlayID: String) {}

    /// Windows of their own, floating panels and the primary can close; a
    /// covered sheet holds the sheets over it.
    func checkClosable(_ context: BernWindowContext) throws {
        guard isNative(context.kindID)
            || context.kindID == primary
            || platform.floatingWindows.contains(context.instanceSlot)
            || !isCovered(context)
        else {
            throw covered(context)
        }
    }

    func finishClose(_ context: BernWindowContext) {
        context.allowsClose = true
        if isNative(context.kindID) {
            #if !os(tvOS)
            let isMulti = kinds.first(where: { $0.id == context.kindID })?.isMulti ?? false
            let sceneValue = isMulti ? context.key : context.kindID
            platform.dismissWindow?(id: context.kindID, value: sceneValue)
            #endif
        } else if context.kindID == primary {
            platform.primaryOpen = false
        } else if platform.floatingWindows.contains(context.instanceSlot) {
            platform.floatingWindows.removeAll { $0 == context.instanceSlot }
            platform.floatingWindowOrder.removeAll { $0 == context.instanceSlot }
        } else if let index = platform.sheets.firstIndex(of: context.instanceSlot) {
            platform.sheets.removeSubrange(index...)
        }
    }

    /// Report a window: visible while its scene is on screen, its frame on
    /// the screen, focused when it appears active, its system window is key
    /// in an active scene and nothing covers it. Uncovered windows activate;
    /// windows of their own, floating panels, the primary and the top sheet close.
    func reportFacts(_ context: BernWindowContext) {
        guard let handle, context.generation > 0 else { return }
        let window = context.platform.window
        let phase = context.platform.phase
        let covered = isCovered(context)
        let closable = isNative(context.kindID)
            || context.kindID == primary
            || platform.floatingWindows.contains(context.instanceSlot)
            || !covered
        let actions: UInt32 = (covered ? 0 : 1 << 0) | (closable ? 1 << 1 : 0)
        var frame = context.platform.frame
        if let window, let screen = window.windowScene?.screen {
            frame = window.convert(frame, to: screen.coordinateSpace)
        }
        let focused = phase == .active && context.platform.appearsActive
            && (window?.isKeyWindow ?? true) && !covered
        _ = bern_window_facts(
            handle, context.kind, context.generation, context.commandInFlight ? 0 : 1,
            phase == .background ? 2 : 0, 0, frame.minX, frame.minY, frame.width, frame.height,
            focused ? 1 : 0, actions)
    }

    func refreshFacts() {
        for context in windows.values { context.reportFacts() }
    }

    func minimize(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        throw unavailable(context, "minimize")
    }

    func restore(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        throw unavailable(context, "restore")
    }

    func maximize(_ context: BernWindowContext, request: UInt64, command: UInt32) throws {
        throw unavailable(context, "maximize")
    }

    func move(_ context: BernWindowContext, x: Double, y: Double, request: UInt64, command: UInt32) throws {
        throw unavailable(context, "move")
    }

    func resize(
        _ context: BernWindowContext, width: Double, height: Double, request: UInt64, command: UInt32
    ) throws {
        throw unavailable(context, "resize")
    }

    func screenshot(_ context: BernWindowContext) throws -> BernScreenshotResult {
        let window: UIWindow? = context.platform.window ?? UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
            .first(where: { $0.isKeyWindow }) ?? UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
            .first
        guard let window else {
            throw BernCommandFailure(code: "capture_failed", message: "`\(context.id)` has no UIWindow to capture")
        }
        window.layoutIfNeeded()
        let bounds = window.bounds
        guard bounds.width > 0, bounds.height > 0 else {
            throw BernCommandFailure(code: "capture_failed", message: "`\(context.id)` has empty bounds")
        }
        let scale = window.traitCollection.displayScale > 0 ? window.traitCollection.displayScale : 1.0
        let format = UIGraphicsImageRendererFormat()
        format.scale = scale
        format.opaque = false
        let renderer = UIGraphicsImageRenderer(bounds: bounds, format: format)
        let image = renderer.image { _ in
            window.drawHierarchy(in: bounds, afterScreenUpdates: true)
        }
        guard let png = image.pngData() else {
            throw BernCommandFailure(code: "capture_failed", message: "cannot encode PNG for `\(context.id)`")
        }
        return BernScreenshotResult(
            window: context.id,
            width: Int64((bounds.width * scale).rounded()),
            height: Int64((bounds.height * scale).rounded()),
            scale: Double(scale),
            data: png.base64EncodedString()
        )
    }
}

/// The window root's iOS part: finds the system window, follows the
/// scene's phase, reports where the window shows, keeps SwiftUI's window
/// actions for the host, and keeps a sheet whose closing needs a decision
/// from being swiped away; its close button asks instead.
struct BernWindowPlatformModifier: ViewModifier {
    let context: BernWindowContext
    #if !os(tvOS)
    @Environment(\.openWindow) private var openWindow
    @Environment(\.dismissWindow) private var dismissWindow
    #endif
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        let confirms = context.platform.hasCloseCheck && (context.closeCheck?.needsConfirmation() ?? false)
        content
            .overlay(alignment: .topLeading) {
                BernWindowReader { [context] window in context.found(window) }
                    .frame(width: 0, height: 0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { frame in
                context.platform.frame = frame
                #if os(iOS)
                context.platform.updateWindowingState()
                #endif
                context.reportFacts()
            }
            .onChange(of: scenePhase, initial: true) { _, phase in
                context.platform.phase = phase
                #if os(iOS)
                context.platform.updateWindowingState()
                #endif
                context.reportFacts()
            }
            .modifier(BernAppearsActiveReader(context: context))
            #if os(tvOS)
            .modifier(BernRemoteCommands(context: context))
            .modifier(BernFocusScope())
            #endif
            .interactiveDismissDisabled(confirms)
            // Files another app opens with this one ("Open In"), where
            // they are.
            .onOpenURL { url in
                BernFiles.keepScoped([url])
                BernFiles.open([url])
            }
            #if !os(tvOS)
            .onAppear {
                BernHost.shared.registerActions(openWindow: openWindow, dismissWindow: dismissWindow)
            }
            #endif
    }
}

/// Follows whether the window appears active, from iOS 18; before it, an
/// active scene's key window counts as the front one.
private struct BernAppearsActiveReader: ViewModifier {
    let context: BernWindowContext

    func body(content: Content) -> some View {
        if #available(iOS 18.0, tvOS 18.0, *) {
            content.modifier(Reader(context: context))
        } else {
            content
        }
    }

    @available(iOS 18.0, tvOS 18.0, *)
    private struct Reader: ViewModifier {
        let context: BernWindowContext
        @Environment(\.appearsActive) private var appearsActive

        func body(content: Content) -> some View {
            content.onChange(of: appearsActive, initial: true) { _, active in
                context.platform.appearsActive = active
                context.reportFacts()
            }
        }
    }
}

/// Reports the system window a root is in.
private struct BernWindowReader: UIViewRepresentable {
    let found: @MainActor (UIWindow?) -> Void

    final class ReaderView: UIView {
        var found: (@MainActor (UIWindow?) -> Void)?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            found?(window)
        }
    }

    func makeUIView(context: Context) -> ReaderView {
        let view = ReaderView()
        view.isUserInteractionEnabled = false
        view.found = found
        return view
    }

    func updateUIView(_ view: ReaderView, context: Context) {
        view.found = found
        if let window = view.window { found(window) }
    }
}

extension View {
    /// A window's declared minimum size, where people resize windows (iPad).
    func bernMinimumSize(width: CGFloat?, height: CGFloat?) -> some View {
        modifier(BernMinimumSize(width: width, height: height))
    }
}

struct BernMinimumSize: ViewModifier {
    let width: CGFloat?
    let height: CGFloat?

    func body(content: Content) -> some View {
        if BernHost.shared.platform.nativeWindows {
            content.frame(minWidth: width, minHeight: height)
        } else {
            content
        }
    }
}

// MARK: - Scene

/// The primary window's scene: the primary window fills it and the
/// virtual windows are sheets over it. `window` makes the root of a window
/// kind.
struct BernVirtualHost<Window: View>: View {
    let initial: [String]
    let window: (String) -> Window

    init(initial: [String], @ViewBuilder window: @escaping (String) -> Window) {
        self.initial = initial
        self.window = window
    }

    var body: some View {
        let host = BernHost.shared
        let platform = host.platform
        Group {
            // A primary window of its own closes with its scene.
            if platform.primaryOpen || platform.nativeWindows {
                window(host.primary)
            } else {
                BernClosedPrimary()
            }
        }
        .bernWindowInsetsRoot()
        #if !os(tvOS)
        .overlay {
            BernFloatingWindowsOverlay(window: window)
        }
        #endif
        .modifier(BernSheets(depth: 0, window: window))
        .modifier(BernSnapshotScheme())
        .task { host.openInitial(initial) }
        .onChange(of: platform.sheets) { host.refreshFacts() }
        .onChange(of: platform.floatingWindows) { host.refreshFacts() }
        .onChange(of: platform.primaryOpen) { host.refreshFacts() }
    }
}

/// What the scene shows while its primary window is closed.
struct BernClosedPrimary: View {
    var body: some View {
        let host = BernHost.shared
        let title = host.kinds.first { $0.id == host.primary }.map { BernText.string($0.title) } ?? ""
        ContentUnavailableView {
            Label(title, systemImage: "rectangle.portrait")
        } actions: {
            Button(BernText.format("bern.window.open", [title])) { host.open(host.primary) }
                .buttonStyle(.borderedProminent)
        }
    }
}

struct BernSheetItem: Identifiable {
    let id: String
}

/// The sheet at `depth`, presented over the one below it; dismissing a
/// sheet also dismisses the sheets it presented.
struct BernSheets<Window: View>: ViewModifier {
    let depth: Int
    let window: (String) -> Window

    func body(content: Content) -> some View {
        let platform = BernHost.shared.platform
        let item = Binding(
            get: { platform.sheets.count > depth ? BernSheetItem(id: platform.sheets[depth]) : nil },
            set: { (item: BernSheetItem?) in
                // The system dismissed it, for example by a swipe or the
                // remote's Back: that is a fact, and the windows are
                // already gone.
                if item == nil, platform.sheets.count > depth {
                    platform.sheets.removeSubrange(depth...)
                }
            })
        #if os(tvOS)
        // A television shows another window over the whole screen, as
        // tvOS presents its own screens.
        content.fullScreenCover(item: item) { item in
            window(item.id)
                .modifier(BernSheets(depth: depth + 1, window: window))
                .background(.background)
        }
        #else
        content.sheet(item: item) { item in
            window(item.id)
                .modifier(BernSheets(depth: depth + 1, window: window))
                .modifier(BernDialogHeight(kind: item.id))
        }
        #endif
    }
}

/// A dialog window is as tall as its declared content and its title bar,
/// not a full-height sheet.
private struct BernDialogHeight: ViewModifier {
    let kind: String

    func body(content: Content) -> some View {
        let kindID = BernHost.splitInstanceSlot(kind).kind
        if let kind = BernHost.shared.kinds.first(where: { $0.id == kindID }), kind.isDialog,
            let size = kind.defaultSize
        {
            content.presentationDetents([.height(size.height + 64)])
        } else {
            content
        }
    }
}

/// A window shown as a sheet: titled, with a button that asks to close it
/// through the close protocol.
struct BernSheetChrome<Content: View>: View {
    let kind: String
    let key: String
    let title: String
    let content: Content

    init(kind: String, key: String = "", title: String, @ViewBuilder content: () -> Content) {
        self.kind = kind
        self.key = key
        self.title = title
        self.content = content()
    }

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(BernText.string(title))
                #if !os(tvOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button(BernText.string("bern.window.done")) { BernHost.shared.close(kind, key: key) }
                    }
                }
        }
    }
}

/// A non-modal utility window hosted inside the primary scene with a compact
/// draggable title bar and close button when it is not borderless.
struct BernFloatingChrome<Content: View>: View {
    let kind: String
    let key: String
    let title: String
    let content: Content

    init(kind: String, key: String = "", title: String, @ViewBuilder content: () -> Content) {
        self.kind = kind
        self.key = key
        self.title = title
        self.content = content()
    }

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Text(verbatim: BernText.string(title))
                    .font(.subheadline.weight(.semibold))
                    .lineLimit(1)
                Spacer(minLength: 8)
                Button {
                    BernHost.shared.close(kind, key: key)
                } label: {
                    Image(systemName: "xmark")
                        .font(.caption.weight(.semibold))
                        .frame(width: 24, height: 24)
                }
                .buttonStyle(.plain)
            }
            .padding(.horizontal, 12)
            .frame(height: 36)
            .background(.regularMaterial)
            .modifier(BernWindowDragArea())
            Divider()
            content
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .background(.background)
    }
}

#if !os(tvOS)
private struct BernFloatingWindowDragKey: EnvironmentKey {
    static let defaultValue: (@MainActor (CGSize?, Bool) -> Void)? = nil
}

private struct BernFloatingWindowFocusKey: EnvironmentKey {
    static let defaultValue: (@MainActor () -> Void)? = nil
}

extension EnvironmentValues {
    var bernFloatingWindowDrag: (@MainActor (CGSize?, Bool) -> Void)? {
        get { self[BernFloatingWindowDragKey.self] }
        set { self[BernFloatingWindowDragKey.self] = newValue }
    }

    var bernFloatingWindowFocus: (@MainActor () -> Void)? {
        get { self[BernFloatingWindowFocusKey.self] }
        set { self[BernFloatingWindowFocusKey.self] = newValue }
    }
}

/// Hosts non-modal utility windows inside the primary scene on iOS/iPadOS so
/// they float over the primary content without creating separate full-screen
/// scenes or blocking interaction with the main canvas.
private struct BernFloatingWindowsOverlay<Window: View>: View {
    let window: (String) -> Window

    var body: some View {
        let host = BernHost.shared
        let platform = host.platform
        if !platform.floatingWindows.isEmpty {
            GeometryReader { geo in
                ZStack(alignment: .topLeading) {
                    ForEach(platform.floatingWindows, id: \.self) { slot in
                        let insertionIndex = platform.floatingWindows.firstIndex(of: slot) ?? 0
                        let zRank = platform.floatingWindowOrder.firstIndex(of: slot) ?? insertionIndex
                        BernFloatingWindowCard(
                            slot: slot,
                            cascadeIndex: insertionIndex,
                            hostSize: geo.size,
                            content: window(slot)
                        )
                        .zIndex(Double(zRank + 1))
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .coordinateSpace(name: "BernFloatingHostSpace")
            }
        }
    }
}

private struct BernFloatingWindowCard<Content: View>: View {
    let slot: String
    let cascadeIndex: Int
    let hostSize: CGSize
    let content: Content

    @State private var initialized = false
    @State private var origin: CGPoint = .zero
    @State private var size: CGSize = CGSize(width: 340, height: 380)
    @State private var dragStartOrigin: CGPoint?
    @State private var resizeStartSize: CGSize?

    private var kindSpec: BernWindowKind? {
        let kindID = BernHost.splitInstanceSlot(slot).kind
        return BernHost.shared.kinds.first { $0.id == kindID }
    }

    private func clampedSize(_ proposed: CGSize, in bounds: CGSize) -> CGSize {
        let maxW = max(180, bounds.width - 24)
        let maxH = max(160, bounds.height - 24)
        let declaredMin = kindSpec?.minSize ?? CGSize(width: 220, height: 180)
        let minW = min(max(180, declaredMin.width), maxW)
        let minH = min(max(160, declaredMin.height), maxH)
        return CGSize(
            width: min(max(proposed.width, minW), maxW),
            height: min(max(proposed.height, minH), maxH)
        )
    }

    private func clampedOrigin(_ proposed: CGPoint, size cardSize: CGSize, in bounds: CGSize) -> CGPoint {
        let margin: CGFloat = 12
        let minX = margin
        let maxX = max(minX, bounds.width - cardSize.width - margin)
        let minY = margin
        let maxY = max(minY, bounds.height - cardSize.height - margin)
        return CGPoint(
            x: min(max(proposed.x, minX), maxX),
            y: min(max(proposed.y, minY), maxY)
        )
    }

    private func ensureInitialFrame(in bounds: CGSize) {
        guard bounds.width > 1, bounds.height > 1 else { return }
        if !initialized {
            let preferred = kindSpec?.defaultSize ?? CGSize(width: 340, height: 380)
            let initialSize = clampedSize(preferred, in: bounds)
            let step = CGFloat(cascadeIndex % 6) * 28.0
            let defaultX = max(12, bounds.width - initialSize.width - 48 - step)
            let defaultY = max(48, min(bounds.height - initialSize.height - 24, 68 + step))
            size = initialSize
            origin = clampedOrigin(CGPoint(x: defaultX, y: defaultY), size: initialSize, in: bounds)
            initialized = true
        } else {
            let nextSize = clampedSize(size, in: bounds)
            let nextOrigin = clampedOrigin(origin, size: nextSize, in: bounds)
            if abs(nextSize.width - size.width) > 0.5 || abs(nextSize.height - size.height) > 0.5 {
                size = nextSize
            }
            if abs(nextOrigin.x - origin.x) > 0.5 || abs(nextOrigin.y - origin.y) > 0.5 {
                origin = nextOrigin
            }
        }
    }

    var body: some View {
        let effectiveSize = initialized ? size : clampedSize(kindSpec?.defaultSize ?? CGSize(width: 340, height: 380), in: hostSize)
        let effectiveOrigin = initialized
            ? origin
            : clampedOrigin(
                CGPoint(
                    x: max(12, hostSize.width - effectiveSize.width - 48 - CGFloat(cascadeIndex % 6) * 28.0),
                    y: max(48, 68 + CGFloat(cascadeIndex % 6) * 28.0)
                ),
                size: effectiveSize,
                in: hostSize
            )
        content
            .environment(\.bernFloatingWindowFocus, {
                BernHost.shared.bringFloatingToFront(slot)
            })
            .environment(\.bernFloatingWindowDrag, { translation, ended in
                guard let translation else {
                    dragStartOrigin = nil
                    return
                }
                BernHost.shared.bringFloatingToFront(slot)
                if dragStartOrigin == nil {
                    dragStartOrigin = effectiveOrigin
                }
                let base = dragStartOrigin ?? effectiveOrigin
                let target = CGPoint(x: base.x + translation.width, y: base.y + translation.height)
                origin = clampedOrigin(target, size: effectiveSize, in: hostSize)
                if !initialized {
                    size = effectiveSize
                    initialized = true
                }
                if ended {
                    dragStartOrigin = nil
                }
            })
            .frame(width: effectiveSize.width, height: effectiveSize.height)
            .background(.background)
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .strokeBorder(Color.primary.opacity(0.16), lineWidth: 1)
                    .allowsHitTesting(false)
            )
            .overlay(alignment: .bottomTrailing) {
                BernFloatingResizeHandle { translation, ended in
                    guard let translation else {
                        resizeStartSize = nil
                        return
                    }
                    BernHost.shared.bringFloatingToFront(slot)
                    if resizeStartSize == nil {
                        resizeStartSize = effectiveSize
                    }
                    let base = resizeStartSize ?? effectiveSize
                    let nextSize = clampedSize(
                        CGSize(width: base.width + translation.width, height: base.height + translation.height),
                        in: hostSize
                    )
                    size = nextSize
                    origin = clampedOrigin(effectiveOrigin, size: nextSize, in: hostSize)
                    initialized = true
                    if ended {
                        resizeStartSize = nil
                    }
                }
            }
            .shadow(color: Color.black.opacity(0.28), radius: 18, x: 0, y: 8)
            .simultaneousGesture(
                TapGesture().onEnded {
                    BernHost.shared.bringFloatingToFront(slot)
                }
            )
            .position(
                x: effectiveOrigin.x + effectiveSize.width * 0.5,
                y: effectiveOrigin.y + effectiveSize.height * 0.5
            )
            .onAppear {
                ensureInitialFrame(in: hostSize)
            }
            .onChange(of: hostSize) {
                ensureInitialFrame(in: hostSize)
            }
    }
}

private struct BernFloatingResizeHandle: View {
    let onDrag: @MainActor (CGSize?, Bool) -> Void
    @GestureState private var active = false

    var body: some View {
        Path { path in
            path.move(to: CGPoint(x: 13, y: 6))
            path.addLine(to: CGPoint(x: 6, y: 13))
            path.move(to: CGPoint(x: 13, y: 10))
            path.addLine(to: CGPoint(x: 10, y: 13))
        }
        .stroke(Color.primary.opacity(0.35), style: StrokeStyle(lineWidth: 1.25, lineCap: .round))
        .frame(width: 18, height: 18)
        .padding(3)
        .contentShape(Rectangle())
        .gesture(
            DragGesture(minimumDistance: 2, coordinateSpace: .named("BernFloatingHostSpace"))
                .updating($active) { _, state, _ in state = true }
                .onChanged { value in
                    onDrag(value.translation, false)
                }
                .onEnded { value in
                    onDrag(value.translation, true)
                }
        )
        .onChange(of: active) {
            if !active {
                onDrag(nil, true)
            }
        }
    }
}
#endif

/// A window of its own (iPad) whose content brings no navigation: titled,
/// in a toolbar the window controls sit in, as iPad windows are.
struct BernWindowChrome<Content: View>: View {
    let title: String
    let content: Content

    init(title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        NavigationStack {
            content
                .navigationTitle(BernText.string(title))
                #if !os(tvOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
        }
    }
}

// MARK: - Development snapshots

/// Development aid, off unless `BERN_SNAPSHOT_DIR` is set: renders the
/// scene's windows to PNG files after launch and after each session
/// command. Video layers may render empty; the simulator's own screenshots
/// show them.
@MainActor
enum BernSnapshot {
    static let directory = ProcessInfo.processInfo.environment["BERN_SNAPSHOT_DIR"].map {
        URL(fileURLWithPath: $0, isDirectory: true)
    }
    private static var sequence = 0

    /// Development override of the appearance, `light` or `dark`.
    static var colorScheme: ColorScheme? {
        switch ProcessInfo.processInfo.environment["BERN_APPEARANCE"] {
        case "light": .light
        case "dark": .dark
        default: nil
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
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        for (index, window) in scenes.flatMap(\.windows).enumerated() where !window.isHidden {
            let image = UIGraphicsImageRenderer(bounds: window.bounds).image { _ in
                _ = window.drawHierarchy(in: window.bounds, afterScreenUpdates: false)
            }
            let file = directory.appendingPathComponent(String(format: "%03d-window-%d.png", sequence, index))
            try? image.pngData()?.write(to: file)
        }
    }
}

// MARK: - Video presenter

/// Video plays with its sound also while the ring/silent switch is on
/// silent, as video apps do.
@MainActor
func bernPrepareMediaSession() {
    try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
}

/// A view that only presents a player through its AVPlayerLayer: no
/// controls and no touch handling, so it never changes playback on its own.
final class BernPlayerView: UIView {
    override class var layerClass: AnyClass { AVPlayerLayer.self }

    private var playerLayer: AVPlayerLayer { layer as! AVPlayerLayer }

    var player: AVPlayer? {
        get { playerLayer.player }
        set { playerLayer.player = newValue }
    }

    var videoGravity: AVLayerVideoGravity {
        get { playerLayer.videoGravity }
        set { playerLayer.videoGravity = newValue }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) { nil }
}

/// Attaches a player to a view and reports the attachment to the hub.
struct BernVideoSurface: UIViewRepresentable {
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

    func makeUIView(context: Context) -> BernPlayerView {
        let view = BernPlayerView()
        view.videoGravity = gravity
        bernRoundCorners(view.layer, corner, motion: nil)
        attach(view, context.coordinator)
        return view
    }

    func updateUIView(_ view: BernPlayerView, context: Context) {
        view.videoGravity = gravity
        bernRoundCorners(view.layer, corner, motion: cornerMotion)
        if context.coordinator.playerID != playerID || context.coordinator.window != window {
            Self.detach(context.coordinator)
            attach(view, context.coordinator)
        }
    }

    static func dismantleUIView(_ view: BernPlayerView, coordinator: Coordinator) {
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
/// touches; the views around it do.
final class BernKernelView: UIView {
    override class var layerClass: AnyClass { CAMetalLayer.self }

    var metalLayer: CAMetalLayer { layer as! CAMetalLayer }
    /// How much the scenes around the view enlarge it.
    var sceneScale = 1.0 {
        didSet { if sceneScale != oldValue { report() } }
    }
    /// Called when the size on screen changes.
    var resized: ((BernSurfaceSize) -> Void)?
    private var reported: BernSurfaceSize?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        metalLayer.isOpaque = true
        backgroundColor = .black
    }

    required init?(coder: NSCoder) { nil }

    /// The size on screen, in the pixels of the view's screen.
    var size: BernSurfaceSize {
        let backing = window?.screen.scale ?? traitCollection.displayScale
        return BernSurfaceSize(points: bounds.size, backing: Double(backing), sceneScale: sceneScale)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        report()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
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
/// with a display link of the screen.
struct BernKernelVideoSurface: UIViewRepresentable {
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

    func makeUIView(context: Context) -> BernKernelView {
        let view = BernKernelView()
        view.sceneScale = sceneScale
        bernRoundCorners(view.layer, corner, motion: nil)
        attach(view, context.coordinator)
        return view
    }

    func updateUIView(_ view: BernKernelView, context: Context) {
        view.sceneScale = sceneScale
        bernRoundCorners(view.layer, corner, motion: cornerMotion)
        if context.coordinator.playerID != playerID || context.coordinator.window != window {
            Self.detach(view, context.coordinator)
            attach(view, context.coordinator)
        }
    }

    static func dismantleUIView(_ view: BernKernelView, coordinator: Coordinator) {
        detach(view, coordinator)
    }

    private func attach(_ view: BernKernelView, _ coordinator: Coordinator) {
        let token = UUID().uuidString
        coordinator.token = token
        coordinator.playerID = playerID
        coordinator.window = window
        let frames = BernKernelFrames(token: token)
        let link = CADisplayLink(target: frames, selector: #selector(BernKernelFrames.step(_:)))
        let sceneScreen = view.window?.windowScene?.screen
            ?? UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.screen }.first
        let maximum = Float(max(60, sceneScreen?.maximumFramesPerSecond ?? 120))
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

/// The first touch outside an editing region only dismisses its keyboard.
struct BernFocusRegion: ViewModifier {
    func body(content: Content) -> some View {
        content.background(BernFocusRegionPress())
    }
}

/// Marks a draggable title region: inside an in-app floating utility window
/// on iOS/iPadOS, dragging moves the floating card smoothly within the host.
struct BernWindowDragArea: ViewModifier {
    #if !os(tvOS)
    @Environment(\.bernFloatingWindowDrag) private var onFloatingDrag
    @Environment(\.bernFloatingWindowFocus) private var onFloatingFocus
    @GestureState private var dragging = false
    #endif

    func body(content: Content) -> some View {
        #if !os(tvOS)
        if let onFloatingDrag {
            content
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 2, coordinateSpace: .named("BernFloatingHostSpace"))
                        .updating($dragging) { _, state, _ in state = true }
                        .onChanged { value in
                            onFloatingDrag(value.translation, false)
                        }
                        .onEnded { value in
                            onFloatingDrag(value.translation, true)
                        }
                )
                .onChange(of: dragging) {
                    if !dragging {
                        onFloatingDrag(nil, true)
                    }
                }
                .simultaneousGesture(
                    TapGesture().onEnded {
                        onFloatingFocus?()
                    }
                )
        } else {
            content
        }
        #else
        content
        #endif
    }
}

struct BernFocusRegionPress: UIViewRepresentable {
    func makeUIView(context: Context) -> Observer { Observer() }
    func updateUIView(_ view: Observer, context: Context) {}
    static func dismantleUIView(_ view: Observer, coordinator: ()) { view.stop() }

    final class Observer: UIView {
        private var press: OutsidePress?
        override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }
        override func didMoveToWindow() {
            super.didMoveToWindow()
            stop()
            guard let window else { return }
            let press = OutsidePress()
            press.region = self
            press.cancelsTouchesInView = true
            window.addGestureRecognizer(press)
            self.press = press
        }
        func stop() {
            if let press { press.view?.removeGestureRecognizer(press) }
            press = nil
        }
    }

    final class OutsidePress: UIGestureRecognizer {
        weak var region: UIView?
        private func editor(in view: UIView) -> UIView? {
            if view.isFirstResponder && view is UITextInput { return view }
            for child in view.subviews {
                if let found = editor(in: child) { return found }
            }
            return nil
        }
        override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
            guard let region, let window = region.window, !region.isHidden,
                  let touch = touches.first, let field = editor(in: window),
                  region.bounds.contains(region.convert(CGPoint(x: field.bounds.midX, y: field.bounds.midY), from: field)),
                  !region.bounds.contains(touch.location(in: region)) else {
                state = .failed
                return
            }
            // Recognize before the target's release action; UIKit cancels the
            // underlying button/gesture while the keyboard gives up focus.
            state = .began
            field.resignFirstResponder()
        }
        override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
            if state == .began || state == .changed { state = .changed }
        }
        override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { state = .ended }
        override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { state = .cancelled }
    }
}

/// `submit: clear`: the field gives up the keyboard.
@MainActor
func bernEndEditing() {
    UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
}

extension View {
    /// `idle_area` matters where a mouse rests; touch and the remote keep
    /// the window's idleness as it was.
    func bernIdleArea(_ seconds: Double) -> some View { self }

    /// `cursor_hidden`: hides the pointer cursor over this view on iOS / iPadOS.
    @ViewBuilder func bernCursorHidden(_ hidden: Bool) -> some View {
        #if os(iOS)
        background(BernCursorHiddenHost(hidden: hidden))
        #else
        self
        #endif
    }
}

// MARK: - Tab accessory

extension View {
    /// `TabAccessory` on iOS 26.1 and later: the tab view's bottom
    /// accessory, the system's glass bar above the tab bar, as a music
    /// app shows what is playing.
    @ViewBuilder func bernTabAccessory(_ shown: Bool, _ accessory: AnyView) -> some View {
        #if os(tvOS)
        self
        #else
        if #available(iOS 26.1, tvOS 26.1, *) {
            modifier(BernTabAccessory(shown: shown, accessory: accessory))
        } else {
            self
        }
        #endif
    }

    /// Before iOS 26.1, each page keeps the bar at its bottom, above the
    /// tab bar, on a material capsule; tvOS, whose tabs are at the top,
    /// always does, inside a focus section with overscan margins.
    @ViewBuilder func bernTabAccessoryInset(_ shown: Bool, _ accessory: AnyView) -> some View {
        if bernTabAccessoryIsSystem {
            self
        } else {
            safeAreaInset(edge: .bottom) {
                if shown {
                    #if os(tvOS)
                    accessory
                        .environment(\.bernOnBar, true)
                        .padding(.horizontal, 20)
                        .padding(.vertical, 10)
                        .frame(maxWidth: 760)
                        .background(.regularMaterial, in: Capsule())
                        .focusSection()
                        .padding(.horizontal, 80)
                        .padding(.bottom, 20)
                    #else
                    accessory
                        .environment(\.bernOnBar, true)
                        .frame(height: 48)
                        .frame(maxWidth: .infinity)
                        .background(.regularMaterial, in: Capsule())
                        .padding(.horizontal, 16)
                        .padding(.bottom, 8)
                    #endif
                }
            }
        }
    }
}

#if !os(tvOS)
/// The system's accessory, its contents in the window's appearance as the
/// tab bar's are: the accessory's own glass follows what scrolls under it
/// and would turn the words white over a dark picture while it stays pale
/// itself.
@available(iOS 26.1, *)
private struct BernTabAccessory: ViewModifier {
    let shown: Bool
    let accessory: AnyView
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        content.tabViewBottomAccessory(isEnabled: shown) {
            accessory
                .environment(\.bernOnBar, true)
                .environment(\.colorScheme, scheme)
        }
    }
}
#endif

/// Whether the system shows a tab view's bottom accessory: iOS 26.1 and
/// later.
private var bernTabAccessoryIsSystem: Bool {
    #if os(tvOS)
    false
    #else
    if #available(iOS 26.1, tvOS 26.1, *) { true } else { false }
    #endif
}

// MARK: - Chrome, immersion and idleness

/// A window's immersion and idleness on iOS: `immersive` hides the status
/// bar and the home indicator and lays the content over the whole screen,
/// under the safe areas, as a video player does; `idleAfter` turns `idle`
/// on after that many seconds without a touch or pointer movement. iOS
/// scenes have no title bar, so `unified` changes nothing. On tvOS a
/// television has no bars to hide: `immersive` lays the content over the
/// overscan margins, and a press of the remote or a touch of its clickpad
/// is what keeps the window from going idle.
struct BernWindowBehavior: ViewModifier {
    let context: BernWindowContext
    let unified: Bool
    var borderless: Bool = false
    let idleAfter: Double?
    let immersive: Bool
    var idleEnabled: Bool = true
    /// On a phone: landscape while true, portrait while false; `nil` lets
    /// the window follow the device.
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
    @State private var timer = BernIdleTimer()
    @State private var screenWakeToken = BernScreenWakeToken()
    #if os(iOS)
    @State private var pointerHider = BernPointerHider()
    #endif

    func body(content: Content) -> some View {
        content
            .modifier(BernWindowAppearanceOverride(appearance: appearance))
            .ignoresSafeArea(.container, edges: immersive ? .all : [])
            .onChange(of: landscape, initial: true) { _, wanted in BernOrientation.turn(landscape: wanted) }
            #if !os(tvOS)
            .statusBarHidden(immersive)
            #endif
            .persistentSystemOverlays(immersive ? .hidden : .automatic)
            // Touches are watched on the window, outside SwiftUI's gestures:
            // a drag gesture here would keep the navigation bar's buttons
            // from being tapped.
            .background(BernTouchWatcher(windowKind: context.kindID) { touched() })
            #if os(iOS)
            .background(BernHingeWatcher(window: context))
            .onChange(of: immersive && context.idle, initial: true) { _, hidden in
                pointerHider.attach(to: context.platform.window, hidden: hidden)
            }
            #endif
            #if os(tvOS)
            .onReceive(NotificationCenter.default.publisher(for: bernRemoteActivity)) { note in
                if note.object as? String == context.kindID { touched() }
            }
            #endif
            .onContinuousHover { _ in touched() }
            .onAppear {
                touched()
                screenWakeToken.setRequested(keepScreenOn)
            }
            .onChange(of: idleEnabled) { _, _ in touched() }
            .onChange(of: keepScreenOn) { _, on in screenWakeToken.setRequested(on) }
            .onDisappear {
                timer.stop(context)
                screenWakeToken.stop()
                #if os(iOS)
                pointerHider.attach(to: nil, hidden: false)
                #endif
            }
    }

    private func touched() {
        guard idleEnabled, let idleAfter else { timer.stop(context); return }
        timer.reset(context, after: idleAfter)
    }
}

@MainActor
private enum BernScreenWakeLock {
    private static var activeTokens: Set<UUID> = []

    static func setActive(_ active: Bool, id: UUID) {
        if active {
            activeTokens.insert(id)
        } else {
            activeTokens.remove(id)
        }
        UIApplication.shared.isIdleTimerDisabled = !activeTokens.isEmpty
    }
}

@MainActor
final class BernScreenWakeToken {
    private let id = UUID()
    private var requested = false
    private var appActive = true
    private nonisolated(unsafe) var observers: [NSObjectProtocol] = []

    deinit {
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
        let id = self.id
        Task { @MainActor in
            BernScreenWakeLock.setActive(false, id: id)
        }
    }

    func setRequested(_ on: Bool) {
        requested = on
        if on {
            if observers.isEmpty {
                appActive = UIApplication.shared.applicationState == .active
                ensureObservers()
            }
        } else {
            for observer in observers {
                NotificationCenter.default.removeObserver(observer)
            }
            observers.removeAll()
        }
        sync()
    }

    func stop() {
        requested = false
        for observer in observers {
            NotificationCenter.default.removeObserver(observer)
        }
        observers.removeAll()
        BernScreenWakeLock.setActive(false, id: id)
    }

    private func ensureObservers() {
        guard observers.isEmpty else { return }
        let center = NotificationCenter.default
        let become = center.addObserver(
            forName: UIApplication.didBecomeActiveNotification,
            object: nil,
            queue: .main
        ) { [weak self] _ in
            Task { @MainActor [weak self] in
                self?.appActive = true
                self?.sync()
            }
        }
        observers.append(become)
        for name in [
            UIApplication.willResignActiveNotification,
            UIApplication.didEnterBackgroundNotification,
        ] {
            let obs = center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor [weak self] in
                    self?.appActive = false
                    self?.sync()
                }
            }
            observers.append(obs)
        }
    }

    private func sync() {
        BernScreenWakeLock.setActive(requested && appActive, id: id)
    }
}

#if os(iOS)
@MainActor
final class BernPointerHider: NSObject, UIPointerInteractionDelegate {
    private var hidden = false
    private weak var view: UIView?
    private weak var regionView: UIView?
    private var interaction: UIPointerInteraction?

    func attach(to view: UIView?, hidden: Bool, regionView: UIView? = nil) {
        let changed = self.hidden != hidden || self.regionView !== regionView
        self.hidden = hidden
        self.regionView = regionView
        if self.view !== view {
            if let interaction, let oldView = self.view {
                oldView.removeInteraction(interaction)
            }
            self.view = view
            if let view {
                let interaction = UIPointerInteraction(delegate: self)
                view.addInteraction(interaction)
                self.interaction = interaction
            } else {
                self.interaction = nil
            }
        } else if changed {
            interaction?.invalidate()
        }
    }

    func pointerInteraction(
        _ interaction: UIPointerInteraction,
        regionFor request: UIPointerRegionRequest,
        defaultRegion: UIPointerRegion
    ) -> UIPointerRegion? {
        guard hidden else { return nil }
        guard let regionView else { return defaultRegion }
        guard let host = interaction.view,
              regionView.window != nil,
              !regionView.isHidden,
              regionView.alpha > 0.01
        else { return nil }
        let rect = regionView.convert(regionView.bounds, to: host)
        guard !rect.isEmpty, rect.contains(request.location) else { return nil }
        return UIPointerRegion(rect: rect)
    }

    func pointerInteraction(_ interaction: UIPointerInteraction, styleFor region: UIPointerRegion) -> UIPointerStyle? {
        hidden ? UIPointerStyle.hidden() : nil
    }
}

private struct BernCursorHiddenHost: UIViewRepresentable {
    let hidden: Bool

    final class HostView: UIView {
        var hiddenCursor = false
        let hider = BernPointerHider()

        override func didMoveToWindow() {
            super.didMoveToWindow()
            sync()
        }

        func sync() {
            if hiddenCursor, let window {
                hider.attach(to: window, hidden: true, regionView: self)
            } else {
                hider.attach(to: nil, hidden: false, regionView: nil)
            }
        }
    }

    func makeUIView(context: Context) -> HostView {
        let view = HostView()
        view.isUserInteractionEnabled = false
        view.backgroundColor = .clear
        view.hiddenCursor = hidden
        return view
    }

    func updateUIView(_ view: HostView, context: Context) {
        view.hiddenCursor = hidden
        view.sync()
    }

    static func dismantleUIView(_ view: HostView, coordinator: ()) {
        view.hiddenCursor = false
        view.sync()
    }
}
#endif

#if os(iOS)
/// The turns of a mouse wheel or the two-finger scroll of a trackpad over
/// the view: `up` and `down` run once per notch, the way that would move a
/// scroll view toward its top and its bottom under the user's scroll
/// direction setting. The view takes that scrolling, so a scroll view
/// around it does not move. Touches fall through to the content.
struct BernWheelSource: UIViewRepresentable {
    let up: (() -> Void)?
    let down: (() -> Void)?
    let enabled: Bool

    func makeUIView(context: Context) -> Observer { Observer() }

    func updateUIView(_ view: Observer, context: Context) {
        view.up = up
        view.down = down
        view.enabled = enabled
    }

    @MainActor final class Observer: UIView {
        /// The scrolling of a trackpad or a smooth wheel that adds up to
        /// one notch, in points; the web front end counts the same.
        private static let notch: CGFloat = 100
        var up: (() -> Void)?
        var down: (() -> Void)?
        var enabled = true
        /// Scrolling of the current gesture not yet a notch, in points.
        private var turned: CGFloat = 0
        /// Whether the current gesture already fired a notch.
        private var fired = false

        override init(frame: CGRect) {
            super.init(frame: frame)
            accessibilityElementsHidden = true
            let wheel = UIPanGestureRecognizer(target: self, action: #selector(wheeled(_:)))
            // Wheels and trackpads only: touches stay with the content.
            wheel.allowedScrollTypesMask = .all
            wheel.allowedTouchTypes = []
            addGestureRecognizer(wheel)
        }

        required init?(coder: NSCoder) { nil }

        /// Scroll events find the view where the pointer is; touches fall
        /// through to the content.
        override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
            guard let event, event.type == .scroll else { return nil }
            return bounds.contains(point) ? self : nil
        }

        @objc private func wheeled(_ wheel: UIPanGestureRecognizer) {
            let delta = wheel.translation(in: self).y
            wheel.setTranslation(.zero, in: self)
            switch wheel.state {
            case .began, .changed:
                guard enabled, delta != 0 else { return }
                // A turn back starts over.
                if turned != 0, (turned < 0) != (delta < 0) { turned = 0 }
                turned += delta
                while turned >= Self.notch { turned -= Self.notch; fire(up: true) }
                while turned <= -Self.notch { turned += Self.notch; fire(up: false) }
            case .ended, .cancelled:
                defer { turned = 0; fired = false }
                // A gesture that never made a notch is one notch of a wheel.
                guard !fired, turned != 0 else { return }
                fire(up: turned > 0)
            default:
                break
            }
        }

        private func fire(up toward: Bool) {
            guard enabled else { return }
            fired = true
            (toward ? up : down)?()
        }
    }
}
#endif

@MainActor
final class BernIdleTimer {
    private var timer: Timer?

    func stop(_ context: BernWindowContext) {
        timer?.invalidate()
        timer = nil
        context.idle = false
    }

    func reset(_ context: BernWindowContext, after seconds: Double) {
        if context.idle {
            context.idle = false
        }
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: seconds, repeats: false) { [weak context] _ in
            MainActor.assumeIsolated { context?.idle = true }
        }
    }
}

// MARK: - Document picker

#if os(tvOS)
extension BernFiles {
    /// tvOS has no document picker and no files to pick from; the target
    /// does not list `file_pick`, so generated code never asks.
    static func keepScoped(_ urls: [URL]) {}
    static func pick(_ kinds: String, then give: @escaping @MainActor (URL) -> Void) {}
    static func pickMany(_ kinds: String, then give: @escaping @MainActor ([URL]) -> Void) {}
    static func save(_ kinds: String, suggestedName: String?, then give: @escaping @MainActor (URL) -> Void) {}
}
#else
extension BernFiles {
    /// The picker on screen keeps its delegate here.
    private static var delegate: BernPickDelegate?
    /// Retains security-scoped URLs acquired from document pickers or "Open In"
    /// so asynchronous engine reads/writes keep sandbox access across turns.
    private static var scopedURLs: [String: URL] = [:]
    #if os(iOS)
    private static var photoDelegate: BernPhotoPickDelegate?
    #endif

    static func keepScoped(_ urls: [URL]) {
        for url in urls {
            guard url.isFileURL else { continue }
            let key = url.standardizedFileURL.path
            if scopedURLs[key] == nil, url.startAccessingSecurityScopedResource() {
                scopedURLs[key] = url
            }
        }
    }

    private static func topViewController() -> UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var top = scenes.flatMap(\.windows).first(where: \.isKeyWindow)?.rootViewController
        while let presented = top?.presentedViewController { top = presented }
        return top
    }

    #if os(iOS)
    private static func pickPhotos(multiple: Bool, then giveMany: @escaping @MainActor ([URL]) -> Void) {
        var config = PHPickerConfiguration()
        config.filter = .images
        config.selectionLimit = multiple ? 0 : 1
        config.preferredAssetRepresentationMode = .compatible
        let picker = PHPickerViewController(configuration: config)
        let delegate = BernPhotoPickDelegate(giveMany: giveMany)
        Self.photoDelegate = delegate
        picker.delegate = delegate
        topViewController()?.present(picker, animated: true)
    }
    #endif

    /// Asks for one file of `kinds` with the system's document picker (or the
    /// system photo library picker when `kinds` is `"photo"` on iOS);
    /// `give` runs once one is chosen. The file is opened where it is and
    /// stays readable while the app runs.
    static func pick(_ kinds: String, then give: @escaping @MainActor (URL) -> Void) {
        #if os(iOS)
        if words(kinds) == ["photo"] {
            pickPhotos(multiple: false) { urls in
                if let first = urls.first { give(first) }
            }
            return
        }
        #endif
        let types = words(kinds).contains("any") ? [UTType.item] : types(kinds)
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: false)
        picker.allowsMultipleSelection = false
        let delegate = BernPickDelegate(giveMany: { urls in
            if let first = urls.first { give(first) }
        })
        Self.delegate = delegate
        picker.delegate = delegate
        topViewController()?.present(picker, animated: true)
    }

    /// Asks for one or more files of `kinds` with the system's document picker
    /// (or the system photo library picker when `kinds` is `"photo"` on iOS).
    static func pickMany(_ kinds: String, then give: @escaping @MainActor ([URL]) -> Void) {
        #if os(iOS)
        if words(kinds) == ["photo"] {
            pickPhotos(multiple: true, then: give)
            return
        }
        #endif
        let types = words(kinds).contains("any") ? [UTType.item] : types(kinds)
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: false)
        picker.allowsMultipleSelection = true
        let delegate = BernPickDelegate(giveMany: give)
        Self.delegate = delegate
        picker.delegate = delegate
        topViewController()?.present(picker, animated: true)
    }

    /// Presents the system export sheet to choose a save destination.
    static func save(_ kinds: String, suggestedName: String?, then give: @escaping @MainActor (URL) -> Void) {
        let fileName = (suggestedName?.isEmpty == false ? suggestedName! : "Untitled")
        let tempURL = FileManager.default.temporaryDirectory
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
            .appendingPathComponent(fileName)
        do {
            try FileManager.default.createDirectory(
                at: tempURL.deletingLastPathComponent(),
                withIntermediateDirectories: true
            )
            FileManager.default.createFile(atPath: tempURL.path, contents: Data())
        } catch {
            return
        }
        let picker = UIDocumentPickerViewController(forExporting: [tempURL], asCopy: true)
        let cleanup: @MainActor () -> Void = {
            try? FileManager.default.removeItem(at: tempURL.deletingLastPathComponent())
        }
        let delegate = BernPickDelegate(
            giveMany: { urls in
                cleanup()
                if let first = urls.first { give(first) }
            },
            onCancel: cleanup
        )
        Self.delegate = delegate
        picker.delegate = delegate
        topViewController()?.present(picker, animated: true)
    }

    private static func presentShare(_ path: String) -> Int32 {
        guard let presenter = topViewController() else { return 1 }
        let share = UIActivityViewController(
            activityItems: [URL(fileURLWithPath: path)],
            applicationActivities: nil
        )
        if let popover = share.popoverPresentationController {
            popover.sourceView = presenter.view
            popover.sourceRect = CGRect(
                x: presenter.view.bounds.midX,
                y: presenter.view.bounds.midY,
                width: 1,
                height: 1
            )
            popover.permittedArrowDirections = []
        }
        presenter.present(share, animated: true)
        return 0
    }

    /// Presents the system share sheet for a local file (`bern::platform::open_path`).
    nonisolated static func openPath(_ path: String) -> Int32 {
        guard FileManager.default.fileExists(atPath: path) else { return 1 }
        if Thread.isMainThread {
            return MainActor.assumeIsolated { presentShare(path) }
        }
        DispatchQueue.main.async { MainActor.assumeIsolated { _ = presentShare(path) } }
        return 0
    }

    /// Copies a local file or folder into a user-selected Files folder URL
    /// (`bern::platform::export_path`). Runs on the caller's thread while
    /// holding the security-scoped grant; collisions are numbered.
    nonisolated static func exportPath(_ sourcePath: String, to directoryURL: String) -> Int32 {
        guard let directory = URL(string: directoryURL), directory.isFileURL else { return 1 }
        let access = directory.startAccessingSecurityScopedResource()
        defer { if access { directory.stopAccessingSecurityScopedResource() } }
        let source = URL(fileURLWithPath: sourcePath)
        let manager = FileManager.default
        let keys: Set<URLResourceKey> = [.isSymbolicLinkKey, .isDirectoryKey, .isRegularFileKey]
        func valid(_ item: URL) -> Bool {
            guard let values = try? item.resourceValues(forKeys: keys) else { return false }
            return values.isSymbolicLink != true
                && (values.isDirectory == true || values.isRegularFile == true)
        }
        guard valid(source) else { return 1 }
        if (try? source.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true {
            guard let entries = manager.enumerator(
                at: source,
                includingPropertiesForKeys: Array(keys),
                errorHandler: { _, _ in false }
            ) else { return 1 }
            var count = 0
            for case let item as URL in entries {
                count += 1
                guard count <= 100_000, valid(item) else { return 1 }
            }
        }
        var destination = directory.appendingPathComponent(source.lastPathComponent)
        var suffix = 1
        while manager.fileExists(atPath: destination.path) {
            let ext = source.pathExtension
            let stem = source.deletingPathExtension().lastPathComponent
            let name = stem + " (\(suffix))" + (ext.isEmpty ? "" : "." + ext)
            destination = directory.appendingPathComponent(name)
            suffix += 1
        }
        do {
            try manager.copyItem(at: source, to: destination)
            return 0
        } catch {
            return 1
        }
    }
}

private final class BernPickDelegate: NSObject, UIDocumentPickerDelegate {
    let giveMany: @MainActor ([URL]) -> Void
    let onCancel: (@MainActor () -> Void)?

    init(
        giveMany: @escaping @MainActor ([URL]) -> Void,
        onCancel: (@MainActor () -> Void)? = nil
    ) {
        self.giveMany = giveMany
        self.onCancel = onCancel
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard !urls.isEmpty else { return }
        MainActor.assumeIsolated {
            BernFiles.keepScoped(urls)
            giveMany(urls)
        }
    }

    func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
        MainActor.assumeIsolated { onCancel?() }
    }
}

#if os(iOS)
private final class BernPhotoPickBuffer: @unchecked Sendable {
    private let lock = NSLock()
    private var slots: [URL?]

    init(count: Int) {
        self.slots = [URL?](repeating: nil, count: count)
    }

    func set(_ url: URL, at index: Int) {
        lock.lock()
        slots[index] = url
        lock.unlock()
    }

    func compact() -> [URL] {
        lock.lock()
        let out = slots.compactMap { $0 }
        lock.unlock()
        return out
    }
}

private final class BernPhotoPickDelegate: NSObject, PHPickerViewControllerDelegate {
    let giveMany: @MainActor ([URL]) -> Void

    init(giveMany: @escaping @MainActor ([URL]) -> Void) { self.giveMany = giveMany }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        guard !results.isEmpty else { return }
        let providers = results.map(\.itemProvider)
        let group = DispatchGroup()
        let buffer = BernPhotoPickBuffer(count: providers.count)
        let baseDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("bern-photo-pick", isDirectory: true)
            .appendingPathComponent(UUID().uuidString, isDirectory: true)
        try? FileManager.default.createDirectory(at: baseDir, withIntermediateDirectories: true)

        for (index, provider) in providers.enumerated() {
            guard provider.hasItemConformingToTypeIdentifier(UTType.image.identifier) else { continue }
            group.enter()
            let itemDir = baseDir.appendingPathComponent("\(index)", isDirectory: true)
            provider.loadFileRepresentation(forTypeIdentifier: UTType.image.identifier) { tempURL, _ in
                defer { group.leave() }
                guard let tempURL else { return }
                if let copied = Self.materializeImage(from: tempURL, into: itemDir, index: index) {
                    buffer.set(copied, at: index)
                }
            }
        }

        let giveMany = self.giveMany
        group.notify(queue: .main) {
            let urls = buffer.compact()
            guard !urls.isEmpty else { return }
            MainActor.assumeIsolated { giveMany(urls) }
        }
    }

    nonisolated private static func normalizedPNGData(for image: UIImage) -> Data? {
        guard image.imageOrientation != .up else { return image.pngData() }
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = false
        let pixelSize = CGSize(
            width: image.size.width * image.scale,
            height: image.size.height * image.scale
        )
        let renderer = UIGraphicsImageRenderer(size: pixelSize, format: format)
        let upright = renderer.image { _ in
            image.draw(in: CGRect(origin: .zero, size: pixelSize))
        }
        return upright.pngData()
    }

    nonisolated private static func materializeImage(from sourceURL: URL, into directory: URL, index: Int) -> URL? {
        let manager = FileManager.default
        try? manager.createDirectory(at: directory, withIntermediateDirectories: true)
        let ext = sourceURL.pathExtension.lowercased()
        let stem = sourceURL.deletingPathExtension().lastPathComponent
        let safeStem = stem.isEmpty ? "photo_\(index + 1)" : stem
        let passthrough = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff"]
        if passthrough.contains(ext) {
            let dest = directory.appendingPathComponent("\(safeStem).\(ext)")
            if (try? manager.copyItem(at: sourceURL, to: dest)) != nil {
                return dest
            }
        }
        if let image = UIImage(contentsOfFile: sourceURL.path), let png = normalizedPNGData(for: image) {
            let dest = directory.appendingPathComponent("\(safeStem).png")
            if (try? png.write(to: dest, options: .atomic)) != nil {
                return dest
            }
        }
        let fallbackName = ext.isEmpty ? safeStem : "\(safeStem).\(ext)"
        let dest = directory.appendingPathComponent(fallbackName)
        if (try? manager.copyItem(at: sourceURL, to: dest)) != nil {
            return dest
        }
        return nil
    }
}
#endif
#endif

/// Files opened with the app arrive in a scene that is already showing.
@MainActor
func bernShowPrimaryWindow() {}

/// The color scheme a snapshot run asks for. Outside one it leaves the
/// scheme alone: even `preferredColorScheme(nil)` here would override the
/// appearance the application chooses inside the window.
private struct BernSnapshotScheme: ViewModifier {
    func body(content: Content) -> some View {
        if let scheme = BernSnapshot.colorScheme {
            content.preferredColorScheme(scheme)
        } else {
            content
        }
    }
}

/// Calls `touched` whenever a touch begins anywhere in the window it is in,
/// without taking part in any gesture.
private struct BernTouchWatcher: UIViewRepresentable {
    var windowKind: String = ""
    let touched: @MainActor () -> Void

    func makeUIView(context: Context) -> BernTouchWatcherView {
        let view = BernTouchWatcherView()
        view.watcher.windowKind = windowKind
        view.watcher.touched = { _ in touched() }
        return view
    }

    func updateUIView(_ view: BernTouchWatcherView, context: Context) {
        view.watcher.windowKind = windowKind
        view.watcher.touched = { _ in touched() }
    }

    static func dismantleUIView(_ view: BernTouchWatcherView, coordinator: ()) {
        view.watcher.view?.removeGestureRecognizer(view.watcher)
    }
}

final class BernTouchWatcherView: UIView {
    let watcher = BernTouchRecognizer()

    override func didMoveToWindow() {
        super.didMoveToWindow()
        watcher.view?.removeGestureRecognizer(watcher)
        window?.addGestureRecognizer(watcher)
    }
}

/// Sees each touch begin and then steps aside: it never recognizes, cancels
/// or delays a touch, so every other gesture works as before.
final class BernTouchRecognizer: UIGestureRecognizer, UIGestureRecognizerDelegate {
    var windowKind: String = ""
    var touched: (@MainActor (Set<UITouch>) -> Void)?

    init() {
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        touched?(touches)
        state = .failed
    }

    #if os(tvOS)
    /// A press of the remote's buttons counts as a touch: a television
    /// has nothing else. Quiet shortcuts do not wake the window.
    override func pressesBegan(_ presses: Set<UIPress>, with event: UIPressesEvent) {
        let quiet = !presses.isEmpty && presses.allSatisfy {
            BernRemoteShortcuts.shared.isQuiet($0.type, window: windowKind)
        }
        if !quiet {
            touched?([])
        }
        super.pressesBegan(presses, with: event)
    }
    #endif

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool { true }
}

// MARK: - Glow

#if os(iOS)
/// Puts the window's fingers in its pointer for the views that glow.
struct BernGlowTouches: UIViewRepresentable {
    let pointer: BernPointer

    func makeUIView(context: Context) -> BernGlowTouchView { BernGlowTouchView() }

    func updateUIView(_ view: BernGlowTouchView, context: Context) {
        view.follower.pointer = pointer
    }
}

final class BernGlowTouchView: UIView {
    let follower = BernGlowTouchFollower()

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
    }

    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        follower.view?.removeGestureRecognizer(follower)
        window?.addGestureRecognizer(follower)
    }
}

/// Follows a finger over the window while it presses. It never recognizes,
/// cancels or delays a touch, so every other gesture works as before.
final class BernGlowTouchFollower: UIGestureRecognizer, UIGestureRecognizerDelegate {
    weak var pointer: BernPointer?

    init() {
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) { follow(touches) }
    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) { follow(touches) }
    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) { lift(event) }
    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) { lift(event) }

    private func follow(_ touches: Set<UITouch>) {
        guard let window = view as? UIWindow, let touch = touches.first else { return }
        pointer?.location = touch.location(in: window)
    }

    /// Dark once the last finger lifts, and ready for the next touch.
    private func lift(_ event: UIEvent) {
        let pressing = event.allTouches?.contains { $0.phase != .ended && $0.phase != .cancelled } ?? false
        guard !pressing else { return }
        pointer?.location = nil
        state = .failed
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith other: UIGestureRecognizer
    ) -> Bool { true }
}
#endif

// MARK: - Menus in a part with its own appearance

/// A part of a window with its own `appearance`. UIKit draws a menu with
/// the appearance of the control it opens from, and SwiftUI leaves its menu
/// buttons with the window's, so a touch that begins on a menu control in
/// such a part gives the control the part's appearance before its menu
/// opens: the innermost part around the touch and the control. A menu
/// opened before any touch, from the keyboard or VoiceOver, keeps the
/// window's.
@MainActor
final class BernAppearanceRegions {
    static let shared = BernAppearanceRegions()
    private var views: [BernAppearanceRegionView] = []
    /// The windows that already report their touches here.
    private let windows = NSHashTable<UIWindow>.weakObjects()
    /// The controls given a part's appearance, so one that leaves its part
    /// goes back to the window's.
    private let controls = NSHashTable<UIView>.weakObjects()

    func add(_ view: BernAppearanceRegionView) {
        views.removeAll { $0.window == nil && $0 !== view }
        if !views.contains(where: { $0 === view }) { views.append(view) }
        guard let window = view.window, !windows.contains(window) else { return }
        windows.add(window)
        let watcher = BernTouchRecognizer()
        watcher.touched = { touches in
            for touch in touches { BernAppearanceRegions.shared.touched(touch) }
        }
        window.addGestureRecognizer(watcher)
    }

    func remove(_ view: BernAppearanceRegionView) {
        views.removeAll { $0 === view }
    }

    /// Runs as the touch begins, before the control under it opens a menu.
    private func touched(_ touch: UITouch) {
        var control = touch.view
        while let view = control,
              !view.interactions.contains(where: { $0 is UIContextMenuInteraction }) {
            control = view.superview
        }
        guard let control, let window = control.window else { return }
        let frame = control.convert(control.bounds, to: nil)
        let point = touch.location(in: nil)
        var found: (area: CGFloat, dark: Bool)?
        for view in views where view.window === window && !view.isDescendant(of: control) {
            let part = view.convert(view.bounds, to: nil)
            let area = part.width * part.height
            if part.contains(point), part.contains(frame), area < (found?.area ?? .infinity) {
                found = (area, view.dark)
            }
        }
        if let found {
            control.overrideUserInterfaceStyle = found.dark ? .dark : .light
            controls.add(control)
        } else if controls.contains(control) {
            control.overrideUserInterfaceStyle = .unspecified
            controls.remove(control)
        } else {
            return
        }
        // The menu copies the control's appearance as it opens, which may
        // be before UIKit would bring the control's traits up to date.
        control.updateTraitsIfNeeded()
    }
}

/// Marks the part it is the background of; it takes no touches.
final class BernAppearanceRegionView: UIView {
    var dark = true

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil {
            BernAppearanceRegions.shared.remove(self)
        } else {
            BernAppearanceRegions.shared.add(self)
        }
    }
}

struct BernAppearanceRegion: UIViewRepresentable {
    let dark: Bool

    func makeUIView(context: Context) -> BernAppearanceRegionView {
        let view = BernAppearanceRegionView()
        view.dark = dark
        return view
    }

    func updateUIView(_ view: BernAppearanceRegionView, context: Context) {
        view.dark = dark
    }
}

// MARK: - Search field

#if os(tvOS)
/// tvOS's search field: a text field, which opens the system's keyboard
/// screen when selected, as tvOS fields do.
struct BernSearchInput: View {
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
    @FocusState private var focused: Bool
    @State private var didAutoFocus = false

    var body: some View {
        TextField(prompt, text: text)
            .font(fontSize.map { .system(size: $0) })
            .submitLabel(.search)
            .bernFieldLook()
            .focused($focused)
            .onSubmit(submit)
            .onChange(of: focused) { _, now in editing.wrappedValue = now }
            .onChange(of: focusRequest) { _, _ in focused = true }
            .onAppear {
                guard autoFocus, !didAutoFocus else { return }
                didAutoFocus = true
                DispatchQueue.main.async { focused = true }
            }
    }
}
#else
private final class BernAutoFocusSearchTextField: UISearchTextField {
    var pendingAutoFocus = false
    var onAutoFocusScheduled: (@MainActor () -> Void)?

    override func didMoveToWindow() {
        super.didMoveToWindow()
        guard pendingAutoFocus, window != nil else { return }
        pendingAutoFocus = false
        onAutoFocusScheduled?()
        DispatchQueue.main.async { [weak self] in
            guard let self, self.window != nil else { return }
            self.becomeFirstResponder()
        }
    }
}

/// The platform's search field for a `Search` in the page: UIKit's own,
/// without a search bar's margins. Chinese input is passed on only once
/// it is composed.
struct BernSearchInput: UIViewRepresentable {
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

    func makeUIView(context: Context) -> UISearchTextField {
        let field = BernAutoFocusSearchTextField()
        if let fontSize { field.font = .systemFont(ofSize: fontSize) }
        // On iOS 26 the field stands on the system's glass capsule.
        if #available(iOS 26.0, tvOS 26.0, *) {
            field.borderStyle = .none
            field.backgroundColor = .clear
        }
        field.placeholder = prompt
        field.text = text.wrappedValue
        field.returnKeyType = .search
        field.delegate = context.coordinator
        field.addTarget(context.coordinator, action: #selector(Coordinator.changed(_:)), for: .editingChanged)
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.accessibilityLabel = prompt
        field.onAutoFocusScheduled = { [weak coordinator = context.coordinator] in
            coordinator?.didAutoFocus = true
        }
        if autoFocus { field.pendingAutoFocus = true }
        return field
    }

    func updateUIView(_ field: UISearchTextField, context: Context) {
        context.coordinator.owner = self
        field.placeholder = prompt
        if field.text != text.wrappedValue && field.markedTextRange == nil { field.text = text.wrappedValue }
        if autoFocus && !context.coordinator.didAutoFocus {
            if field.window != nil {
                context.coordinator.didAutoFocus = true
                if let autoField = field as? BernAutoFocusSearchTextField {
                    autoField.pendingAutoFocus = false
                }
                DispatchQueue.main.async { field.becomeFirstResponder() }
            } else if let autoField = field as? BernAutoFocusSearchTextField {
                autoField.pendingAutoFocus = true
            }
        }
        if context.coordinator.focusRequest != focusRequest {
            context.coordinator.focusRequest = focusRequest
            DispatchQueue.main.async { field.becomeFirstResponder() }
        }
    }

    @MainActor final class Coordinator: NSObject, UITextFieldDelegate {
        var owner: BernSearchInput
        var focusRequest: Int
        var didAutoFocus = false
        init(_ owner: BernSearchInput) {
            self.owner = owner
            focusRequest = owner.focusRequest
        }
        @objc func changed(_ field: UITextField) {
            guard field.markedTextRange == nil else { return }
            owner.text.wrappedValue = field.text ?? ""
        }
        func textFieldDidBeginEditing(_ field: UITextField) { owner.editing.wrappedValue = true }
        func textFieldDidEndEditing(_ field: UITextField) { owner.editing.wrappedValue = false }
        func textFieldShouldReturn(_ field: UITextField) -> Bool {
            owner.submit()
            field.resignFirstResponder()
            return false
        }
        func textFieldShouldClear(_ field: UITextField) -> Bool {
            owner.cancel()
            return true
        }
    }
}

#endif

// MARK: - Hinge

#if os(iOS)
/// Tells the window how a foldable's hinge stands; a device without one
/// never answers. The interface came with the iOS 27.1 SDK.
struct BernHingeWatcher: UIViewRepresentable {
    let window: BernWindowContext

    func makeUIView(context: Context) -> BernHingeView {
        BernHingeView(context: window)
    }

    func updateUIView(_ view: BernHingeView, context: Context) {}
}

/// Follows the hinge, and where the system divides this view at the fold.
final class BernHingeView: UIView {
    private let context: BernWindowContext

    init(context: BernWindowContext) {
        self.context = context
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        #if compiler(>=6.4.2)
        if #available(iOS 27.1, *) {
            addInteraction(UIHingeInteraction { [weak self] _, update in
                context.hinge = update.hinge.flatMap { hinge in
                    switch hinge.status {
                    case .closed: .closed
                    case .partiallyOpen: .partiallyOpen
                    case .fullyOpen: .open
                    default: nil
                    }
                }
                self?.setNeedsLayout()
            })
        }
        #endif
    }

    required init?(coder: NSCoder) { fatalError("made in code") }

    override func layoutSubviews() {
        super.layoutSubviews()
        #if compiler(>=6.4.2)
        if #available(iOS 27.1, *) {
            // Inactive while the device lies flat: the fold is still there.
            let division = reservedRegions(kind: .division, options: .includeInactive).first?.frame.midX
            if context.division != division { context.division = division }
        }
        #endif
    }
}
#endif

// MARK: - Orientation

#if os(tvOS)
/// A television has no orientations to turn to.
@MainActor enum BernOrientation {
    static func turn(landscape: Bool?) {}
}
#else
/// The orientations the phone may show the application in: all of them,
/// until a window asks for landscape or portrait.
@MainActor enum BernOrientation {
    static var allowed: UIInterfaceOrientationMask = .all

    /// The shorter side from which a phone's screen is a tablet's: the
    /// inner screen of a foldable, which turns as the device does.
    private static let tabletSide: CGFloat = 600

    private static func isRoomy(_ scene: UIWindowScene) -> Bool {
        let bounds = scene.screen.bounds
        return min(bounds.width, bounds.height) >= tabletSide
    }

    /// What the system may show `window` in. Asked again whenever the device
    /// turns or folds, so a foldable's outer screen gets the phone's rule back.
    static func mask(for window: UIWindow?) -> UIInterfaceOrientationMask {
        guard let scene = window?.windowScene, !isRoomy(scene) else { return .all }
        return allowed
    }

    /// Turn the phone's windows to landscape or portrait; iPads, a foldable's
    /// inner screen and a window that asks nothing keep the device's
    /// orientation.
    static func turn(landscape: Bool?) {
        guard let landscape, UIDevice.current.userInterfaceIdiom == .phone else { return }
        allowed = landscape ? .landscape : .portrait
        for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
            for window in scene.windows {
                window.rootViewController?.setNeedsUpdateOfSupportedInterfaceOrientations()
            }
            if !isRoomy(scene) {
                // No error handler: a request that times out, as on a screen
                // that is just going dark, calls it off the main thread, and
                // a closure written here would trap there as main-actor code.
                scene.requestGeometryUpdate(.iOS(interfaceOrientations: allowed))
            }
        }
    }
}

// MARK: - iPadOS native menu bar (UIMenuBuilder)

/// System menu role for a top-level `CommandMenu` in `BernIOSMenuBar`.
enum BernIOSMenuRole {
    case app, about, file, edit, view, window, help
}

/// An item, divider, or nested submenu inside an iPadOS `UIMenuBuilder` menu.
indirect enum BernIOSMenuEntry {
    case divider
    case item(
        target: String,
        label: String,
        enabled: Bool,
        checked: Bool?,
        shortcut: KeyboardShortcut?,
        action: @MainActor () -> Void
    )
    case submenu(label: String, items: [BernIOSMenuEntry])
}

/// A top-level menu declared in `MenuBar` for UIKit's `UIMenuSystem.main`.
struct BernIOSMenuGroup {
    let role: BernIOSMenuRole?
    let label: String?
    let entries: [BernIOSMenuEntry]
}

/// Builds the iPadOS system menu bar directly through UIKit's `UIMenuBuilder`
/// instead of SwiftUI `CommandGroup(replacing:)`, which on UIKit turns any
/// menu containing a `Divider` into sibling inline menus without replacing
/// system File/Edit items and causes UIKitCore to reject conflicting shortcut
/// groups wholesale.
@MainActor
final class BernIOSMenuBarRuntime {
    static let shared = BernIOSMenuBarRuntime()

    private struct CommandEntry {
        let enabled: Bool
        let action: @MainActor () -> Void
    }

    private var buildGroups: (@MainActor () -> [BernIOSMenuGroup])?
    private var hasSettingsWindow = false
    private var settingsTitleKey: String?
    private var settingsWindowID: String?
    private var actions: [String: CommandEntry] = [:]
    private var rebuildScheduled = false

    var isInstalled: Bool { buildGroups != nil }

    func install(
        hasSettingsWindow: Bool,
        settingsTitleKey: String?,
        settingsWindowID: String?,
        buildGroups: @escaping @MainActor () -> [BernIOSMenuGroup]
    ) {
        self.hasSettingsWindow = hasSettingsWindow
        self.settingsTitleKey = settingsTitleKey
        self.settingsWindowID = settingsWindowID
        self.buildGroups = buildGroups
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                self.warmRegisterAndRebuild()
            }
        }
    }

    func scheduleRebuild() {
        guard buildGroups != nil, !rebuildScheduled else { return }
        rebuildScheduled = true
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                self.rebuildScheduled = false
                UIMenuSystem.main.setNeedsRebuild()
            }
        }
    }

    private func warmRegisterAndRebuild() {
        guard buildGroups != nil else { return }
        let groups = collectObservedGroups()
        registerAllMenuItems(in: groups)
        UIMenuSystem.main.setNeedsRebuild()
    }

    private func collectObservedGroups() -> [BernIOSMenuGroup] {
        guard let buildGroups else { return [] }
        let read: @MainActor () -> [BernIOSMenuGroup] = {
            _ = BernLanguage.shared.current
            _ = BernHost.shared.windowRevision
            return buildGroups()
        }
        if #available(iOS 17.0, *) {
            return withObservationTracking {
                read()
            } onChange: {
                Task { @MainActor in
                    BernIOSMenuBarRuntime.shared.scheduleRebuild()
                }
            }
        } else {
            return read()
        }
    }

    private func registerAllMenuItems(in groups: [BernIOSMenuGroup]) {
        for group in groups {
            registerEntries(group.entries)
        }
    }

    private func registerEntries(_ entries: [BernIOSMenuEntry]) {
        for entry in entries {
            switch entry {
            case .divider:
                break
            case let .item(target, label, enabled, _, shortcut, action):
                _ = BernMenuItems.register(target, label: label, enabled: enabled, shortcut: shortcut, activate: action)
            case let .submenu(_, items):
                registerEntries(items)
            }
        }
    }

    private static func shortcutKey(input: String, modifiers: UIKeyModifierFlags) -> String {
        "\(modifiers.rawValue):\(input.lowercased())"
    }

    private func collectShortcuts(in entries: [BernIOSMenuEntry], into out: inout Set<String>) {
        for entry in entries {
            switch entry {
            case .divider:
                break
            case let .item(_, _, _, _, shortcut, _):
                if let shortcut, let (input, modifiers) = BernShortcuts.uiKeyCommand(shortcut) {
                    out.insert(Self.shortcutKey(input: input, modifiers: modifiers))
                }
            case let .submenu(_, items):
                collectShortcuts(in: items, into: &out)
            }
        }
    }

    private func filterConflictingElements(
        _ elements: [UIMenuElement],
        conflicting: Set<String>
    ) -> [UIMenuElement] {
        var result: [UIMenuElement] = []
        result.reserveCapacity(elements.count)
        for element in elements {
            if let keyCmd = element as? UIKeyCommand, let input = keyCmd.input {
                let key = Self.shortcutKey(input: input, modifiers: keyCmd.modifierFlags)
                if conflicting.contains(key) {
                    continue
                }
            }
            if let submenu = element as? UIMenu {
                let filtered = filterConflictingElements(submenu.children, conflicting: conflicting)
                if filtered.isEmpty && submenu.options.contains(.displayInline) {
                    continue
                }
                result.append(submenu.replacingChildren(filtered))
            } else {
                result.append(element)
            }
        }
        return result
    }

    private func stripConflicts(in menuID: UIMenu.Identifier, builder: any UIMenuBuilder, conflicting: Set<String>) {
        guard !conflicting.isEmpty, builder.menu(for: menuID) != nil else { return }
        builder.replaceChildren(ofMenu: menuID) { children in
            self.filterConflictingElements(children, conflicting: conflicting)
        }
    }

    private func buildElements(
        from entries: [BernIOSMenuEntry],
        usedShortcuts: inout Set<String>,
        nextCommandIndex: inout Int
    ) -> [UIMenuElement] {
        var sections: [[UIMenuElement]] = [[]]
        for entry in entries {
            switch entry {
            case .divider:
                if !(sections.last?.isEmpty ?? true) {
                    sections.append([])
                }
            case let .item(target, label, enabled, checked, shortcut, action):
                _ = BernMenuItems.register(target, label: label, enabled: enabled, shortcut: shortcut, activate: action)
                let attributes: UIMenuElement.Attributes = enabled ? [] : .disabled
                let state: UIMenuElement.State = checked == true ? .on : .off
                var addedKeyCommand = false
                if let shortcut, let (input, modifiers) = BernShortcuts.uiKeyCommand(shortcut) {
                    let dedupKey = Self.shortcutKey(input: input, modifiers: modifiers)
                    if !usedShortcuts.contains(dedupKey) {
                        usedShortcuts.insert(dedupKey)
                        let commandID = "bern.cmd.\(nextCommandIndex)"
                        nextCommandIndex += 1
                        actions[commandID] = CommandEntry(enabled: enabled, action: action)
                        let cmd = UIKeyCommand(
                            title: label,
                            image: nil,
                            action: #selector(BernOrientationDelegate.bernInvokeMenuCommand(_:)),
                            input: input,
                            modifierFlags: modifiers,
                            propertyList: commandID,
                            alternates: [],
                            discoverabilityTitle: nil,
                            attributes: attributes,
                            state: state
                        )
                        sections[sections.count - 1].append(cmd)
                        addedKeyCommand = true
                    }
                }
                if !addedKeyCommand {
                    let act = UIAction(title: label, attributes: attributes, state: state) { _ in
                        MainActor.assumeIsolated { action() }
                    }
                    sections[sections.count - 1].append(act)
                }
            case let .submenu(label, items):
                let children = buildElements(
                    from: items,
                    usedShortcuts: &usedShortcuts,
                    nextCommandIndex: &nextCommandIndex
                )
                let menu = UIMenu(title: label, image: nil, identifier: nil, options: [], children: children)
                sections[sections.count - 1].append(menu)
            }
        }
        let nonEmpty = sections.filter { !$0.isEmpty }
        if nonEmpty.isEmpty { return [] }
        if nonEmpty.count == 1 { return nonEmpty[0] }
        return nonEmpty.map { section in
            UIMenu(title: "", image: nil, identifier: nil, options: .displayInline, children: section)
        }
    }

    private func inlineGroup(_ elements: [UIMenuElement], identifier: String) -> UIMenu {
        UIMenu(
            title: "",
            image: nil,
            identifier: UIMenu.Identifier(identifier),
            options: .displayInline,
            children: elements
        )
    }

    private func nextSystemAnchor(after index: Int, in groups: [BernIOSMenuGroup]) -> UIMenu.Identifier? {
        guard index + 1 < groups.count else { return nil }
        for candidate in groups[(index + 1)...] {
            switch candidate.role {
            case .file: return .file
            case .edit: return .edit
            case .view: return .view
            case .window: return .window
            case .help: return .help
            case .app, .about, nil: continue
            }
        }
        return nil
    }

    func buildMenu(with builder: any UIMenuBuilder) {
        guard builder.system === UIMenuSystem.main, buildGroups != nil else { return }
        let groups = collectObservedGroups()
        actions.removeAll(keepingCapacity: true)

        var usedShortcuts = Set<String>()
        var nextCommandIndex = 0

        // Bern's `MenuBar` has no Format role; UIKit's default Format menu
        // reserves `Cmd+T/B/I/U`, which collides with app commands.
        builder.remove(menu: .format)

        var appShortcuts = Set<String>()
        var declaredRoles = Set<BernIOSMenuRole>()
        for group in groups {
            if let role = group.role {
                declaredRoles.insert(role)
            }
            collectShortcuts(in: group.entries, into: &appShortcuts)
        }
        if hasSettingsWindow {
            appShortcuts.insert(Self.shortcutKey(input: ",", modifiers: [.command]))
        }

        // Phase 1: clear every system menu that this `MenuBar` replaces before
        // inserting any app items or custom menus, so declaration order (e.g.
        // a custom menu binding `Cmd+A` declared before `role: edit`) can never
        // collide with still-present UIKit default commands.
        if declaredRoles.contains(.about), builder.menu(for: .about) != nil {
            builder.replaceChildren(ofMenu: .about) { _ in [] }
        }
        if (hasSettingsWindow || declaredRoles.contains(.app)), builder.menu(for: .preferences) != nil {
            builder.replaceChildren(ofMenu: .preferences) { _ in [] }
        }
        if declaredRoles.contains(.file), builder.menu(for: .file) != nil {
            builder.replaceChildren(ofMenu: .file) { _ in [] }
        }
        if declaredRoles.contains(.edit), builder.menu(for: .edit) != nil {
            builder.replaceChildren(ofMenu: .edit) { _ in [] }
        }
        if declaredRoles.contains(.help), builder.menu(for: .help) != nil {
            builder.replaceChildren(ofMenu: .help) { _ in [] }
        }

        // Strip any colliding system shortcuts from system menus that are not
        // fully replaced so UIKitCore never drops app menu groups on conflict.
        stripConflicts(in: .application, builder: builder, conflicting: appShortcuts)
        if !declaredRoles.contains(.file) {
            stripConflicts(in: .file, builder: builder, conflicting: appShortcuts)
        }
        if !declaredRoles.contains(.edit) {
            stripConflicts(in: .edit, builder: builder, conflicting: appShortcuts)
        }
        stripConflicts(in: .view, builder: builder, conflicting: appShortcuts)
        stripConflicts(in: .window, builder: builder, conflicting: appShortcuts)
        if !declaredRoles.contains(.help) {
            stripConflicts(in: .help, builder: builder, conflicting: appShortcuts)
        }

        // Install the Settings window's `⌘,` item in `.preferences` when the
        // app declares a `role: settings` window alongside a `MenuBar`.
        if hasSettingsWindow, let titleKey = settingsTitleKey, let windowID = settingsWindowID {
            let commandID = "bern.cmd.settings"
            usedShortcuts.insert(Self.shortcutKey(input: ",", modifiers: [.command]))
            actions[commandID] = CommandEntry(enabled: true) {
                BernHost.shared.open(windowID)
            }
            let settingsCmd = UIKeyCommand(
                title: BernText.string(titleKey) + "…",
                image: nil,
                action: #selector(BernOrientationDelegate.bernInvokeMenuCommand(_:)),
                input: ",",
                modifierFlags: [.command],
                propertyList: commandID
            )
            if builder.menu(for: .preferences) != nil {
                builder.replaceChildren(ofMenu: .preferences) { _ in [settingsCmd] }
            } else if builder.menu(for: .application) != nil {
                builder.insertChild(
                    inlineGroup([settingsCmd], identifier: "bern.ios.settings"),
                    atStartOfMenu: .application
                )
            }
        }

        for (index, group) in groups.enumerated() {
            let elements = buildElements(
                from: group.entries,
                usedShortcuts: &usedShortcuts,
                nextCommandIndex: &nextCommandIndex
            )
            switch group.role {
            case .about:
                if builder.menu(for: .about) != nil {
                    builder.replaceChildren(ofMenu: .about) { _ in elements }
                } else if !elements.isEmpty, builder.menu(for: .application) != nil {
                    builder.insertChild(
                        inlineGroup(elements, identifier: "bern.ios.about.\(index)"),
                        atStartOfMenu: .application
                    )
                }
            case .app:
                if hasSettingsWindow {
                    if !elements.isEmpty {
                        let inline = inlineGroup(elements, identifier: "bern.ios.app.\(index)")
                        if builder.menu(for: .preferences) != nil {
                            builder.insertSibling(inline, afterMenu: .preferences)
                        } else if builder.menu(for: .application) != nil {
                            builder.insertChild(inline, atStartOfMenu: .application)
                        }
                    }
                } else if builder.menu(for: .preferences) != nil {
                    builder.replaceChildren(ofMenu: .preferences) { _ in elements }
                } else if !elements.isEmpty, builder.menu(for: .application) != nil {
                    builder.insertChild(
                        inlineGroup(elements, identifier: "bern.ios.app.\(index)"),
                        atStartOfMenu: .application
                    )
                }
            case .file:
                if builder.menu(for: .file) != nil {
                    builder.replaceChildren(ofMenu: .file) { _ in elements }
                } else if !elements.isEmpty {
                    let menu = UIMenu(title: "File", image: nil, identifier: .file, options: [], children: elements)
                    if builder.menu(for: .application) != nil {
                        builder.insertSibling(menu, afterMenu: .application)
                    } else {
                        builder.insertChild(menu, atStartOfMenu: .root)
                    }
                }
            case .edit:
                if builder.menu(for: .edit) != nil {
                    builder.replaceChildren(ofMenu: .edit) { _ in elements }
                } else if !elements.isEmpty {
                    let menu = UIMenu(title: "Edit", image: nil, identifier: .edit, options: [], children: elements)
                    if builder.menu(for: .file) != nil {
                        builder.insertSibling(menu, afterMenu: .file)
                    } else if builder.menu(for: .application) != nil {
                        builder.insertSibling(menu, afterMenu: .application)
                    } else {
                        builder.insertChild(menu, atEndOfMenu: .root)
                    }
                }
            case .view:
                guard !elements.isEmpty else { continue }
                let inline = inlineGroup(elements, identifier: "bern.ios.view.\(index)")
                if builder.menu(for: .toolbar) != nil {
                    builder.insertSibling(inline, beforeMenu: .toolbar)
                } else if builder.menu(for: .view) != nil {
                    builder.insertChild(inline, atStartOfMenu: .view)
                } else {
                    let menu = UIMenu(title: "View", image: nil, identifier: .view, options: [], children: elements)
                    if builder.menu(for: .window) != nil {
                        builder.insertSibling(menu, beforeMenu: .window)
                    } else {
                        builder.insertChild(menu, atEndOfMenu: .root)
                    }
                }
            case .window:
                guard !elements.isEmpty else { continue }
                let inline = inlineGroup(elements, identifier: "bern.ios.window.\(index)")
                if builder.menu(for: .window) != nil {
                    builder.insertChild(inline, atEndOfMenu: .window)
                } else {
                    let menu = UIMenu(title: "Window", image: nil, identifier: .window, options: [], children: elements)
                    builder.insertChild(menu, atEndOfMenu: .root)
                }
            case .help:
                if builder.menu(for: .help) != nil {
                    builder.replaceChildren(ofMenu: .help) { _ in elements }
                } else if !elements.isEmpty {
                    let menu = UIMenu(title: "Help", image: nil, identifier: .help, options: [], children: elements)
                    builder.insertChild(menu, atEndOfMenu: .root)
                }
            case nil:
                let title = group.label ?? ""
                let menu = UIMenu(
                    title: title,
                    image: nil,
                    identifier: UIMenu.Identifier("bern.ios.menu.\(index)"),
                    options: [],
                    children: elements
                )
                if let anchor = nextSystemAnchor(after: index, in: groups), builder.menu(for: anchor) != nil {
                    builder.insertSibling(menu, beforeMenu: anchor)
                } else if builder.menu(for: .help) != nil {
                    builder.insertSibling(menu, beforeMenu: .help)
                } else {
                    builder.insertChild(menu, atEndOfMenu: .root)
                }
            }
        }
    }

    func canPerform(commandID: String) -> Bool {
        actions[commandID]?.enabled ?? false
    }

    func validate(_ command: UICommand) {
        guard let id = command.propertyList as? String, let entry = actions[id] else { return }
        command.attributes = entry.enabled ? [] : .disabled
    }

    func invoke(_ command: UICommand) {
        guard let id = command.propertyList as? String, let entry = actions[id], entry.enabled else { return }
        entry.action()
    }
}

/// Answers the system with the orientations the windows allow now and builds
/// the native iPadOS system menu bar via `UIMenuBuilder`.
final class BernOrientationDelegate: UIResponder, UIApplicationDelegate {
    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        MainActor.assumeIsolated { BernOrientation.mask(for: window) }
    }

    override func buildMenu(with builder: any UIMenuBuilder) {
        super.buildMenu(with: builder)
        BernIOSMenuBarRuntime.shared.buildMenu(with: builder)
    }

    override func canPerformAction(_ action: Selector, withSender sender: Any?) -> Bool {
        if action == #selector(bernInvokeMenuCommand(_:)) {
            if let command = sender as? UICommand, let id = command.propertyList as? String {
                return BernIOSMenuBarRuntime.shared.canPerform(commandID: id)
            }
            return BernIOSMenuBarRuntime.shared.isInstalled
        }
        return super.canPerformAction(action, withSender: sender)
    }

    override func validate(_ command: UICommand) {
        super.validate(command)
        if command.action == #selector(bernInvokeMenuCommand(_:)) {
            BernIOSMenuBarRuntime.shared.validate(command)
        }
    }

    @objc func bernInvokeMenuCommand(_ sender: UICommand) {
        BernIOSMenuBarRuntime.shared.invoke(sender)
    }
}
#endif

#if os(tvOS)
// MARK: - Television

/// The Siri Remote's buttons that stand for keys of `shortcut`s.
enum BernRemoteKey: Hashable {
    case back, playPause, left, right, up, down
}

/// The remote shortcuts on screen, the latest shown last. The root of each
/// window sends the remote's commands to its window's latest shortcut for
/// the button: Back, Play/Pause, and the clickpad's edges when the press
/// moves the focus nowhere. A window without a shortcut for Back leaves
/// the button to the system, which closes sheets and leaves the app.
@MainActor
@Observable
final class BernRemoteShortcuts {
    static let shared = BernRemoteShortcuts()

    final class Entry {
        let key: BernRemoteKey
        let window: String
        let quiet: Bool
        var action: () -> Void
        init(key: BernRemoteKey, window: String, quiet: Bool = false, action: @escaping () -> Void) {
            self.key = key
            self.window = window
            self.quiet = quiet
            self.action = action
        }
    }

    private var entries: [Entry] = []

    func add(_ entry: Entry) {
        entries.append(entry)
    }

    func remove(_ entry: Entry) {
        entries.removeAll { $0 === entry }
    }

    /// The action for the button in the window, if a shortcut on screen
    /// has one.
    func action(_ key: BernRemoteKey, window: String) -> (() -> Void)? {
        guard let entry = entries.last(where: { $0.key == key && $0.window == window }) else { return nil }
        return { entry.action() }
    }

    /// Whether `press` maps to a mounted `quiet` shortcut in `window`.
    func isQuiet(_ type: UIPress.PressType, window: String) -> Bool {
        let key: BernRemoteKey
        switch type {
        case .menu: key = .back
        case .playPause: key = .playPause
        case .leftArrow: key = .left
        case .rightArrow: key = .right
        case .upArrow: key = .up
        case .downArrow: key = .down
        default: return false
        }
        return entries.last(where: { $0.key == key && $0.window == window })?.quiet == true
    }
}

extension View {
    /// While on screen and enabled, the remote's button for `key` runs
    /// `action`.
    /// A key that follows state may be none for a while: the button
    /// does nothing then.
    func bernRemoteShortcut(_ key: BernRemoteKey?, enabled: Bool, quiet: Bool = false, action: @escaping () -> Void) -> some View {
        modifier(BernRemoteShortcut(key: key, enabled: enabled, quiet: quiet, action: action))
    }
}

private struct BernRemoteShortcut: ViewModifier {
    let key: BernRemoteKey?
    let enabled: Bool
    let quiet: Bool
    let action: () -> Void
    @Environment(BernWindowContext.self) private var window
    @State private var entry: BernRemoteShortcuts.Entry?
    @State private var shown = false

    func body(content: Content) -> some View {
        // The latest action, with the state it reads now.
        let _ = entry?.action = action
        content
            .onAppear {
                shown = true
                update()
            }
            .onDisappear {
                shown = false
                update()
            }
            .onChange(of: enabled) { update() }
            .onChange(of: key) { update() }
    }

    private func update() {
        let wanted = shown && enabled ? key : nil
        if let entry, entry.key != wanted || entry.quiet != quiet {
            BernRemoteShortcuts.shared.remove(entry)
            self.entry = nil
        }
        if let wanted, entry == nil {
            let made = BernRemoteShortcuts.Entry(key: wanted, window: window.kindID, quiet: quiet, action: action)
            BernRemoteShortcuts.shared.add(made)
            entry = made
        }
    }
}

/// A press of the remote that no shortcut took: input that keeps the
/// window from going idle. The notification's object is the window's id.
let bernRemoteActivity = Notification.Name("BernRemoteActivity")

/// The root of a window on tvOS: the remote's commands reach the window's
/// shortcuts. The arrows act only where they move the focus nowhere, as
/// SwiftUI sends a move command to the focused view's ancestors then; an
/// arrow no shortcut takes is input that wakes an idle window.
struct BernRemoteCommands: ViewModifier {
    let context: BernWindowContext

    func body(content: Content) -> some View {
        let remote = BernRemoteShortcuts.shared
        let window = context.kindID
        content
            .onExitCommand(perform: remote.action(.back, window: window))
            .onPlayPauseCommand(perform: remote.action(.playPause, window: window))
            .onMoveCommand { direction in
                let key: BernRemoteKey
                switch direction {
                case .left: key = .left
                case .right: key = .right
                case .up: key = .up
                case .down: key = .down
                @unknown default: return
                }
                if let action = remote.action(key, window: window) {
                    action()
                } else {
                    NotificationCenter.default.post(name: bernRemoteActivity, object: window)
                }
            }
    }
}

/// tvOS has no switch, only a button that says On or Off. The switch of
/// the other platforms, drawn: the label, and at the row's end a capsule
/// filled with the accent while on, its white knob at the end it stands
/// for. The remote's select flips it; under the focus a ring stands
/// around the switch and it grows by a tenth. A scene laid out at the
/// design's size takes it at that size (64 × 28), the screen's own layout
/// half as large again.
struct BernFocusSwitchStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        BernFocusSwitch(configuration: configuration)
    }
}

private struct BernFocusSwitch: View {
    let configuration: ToggleStyle.Configuration
    @Environment(\.bernSceneScaled) private var scaled
    @Environment(\.bernAccent) private var accent
    @Environment(\.labelsVisibility) private var labels
    @FocusState private var focused: Bool

    var body: some View {
        let k: CGFloat = scaled ? 1 : 1.5
        let on = configuration.isOn
        Button {
            configuration.isOn.toggle()
        } label: {
            HStack(spacing: 12 * k) {
                if labels != .hidden {
                    configuration.label.foregroundStyle(.primary)
                    Spacer(minLength: 12 * k)
                }
                Capsule()
                    .fill(on ? (accent ?? Color.accentColor) : Color(white: 0.47, opacity: 0.32))
                    .overlay(alignment: on ? .trailing : .leading) {
                        Circle().fill(Color.white)
                            .padding(2 * k)
                            .shadow(color: .black.opacity(0.25), radius: 2 * k, y: 1 * k)
                    }
                    .frame(width: 64 * k, height: 28 * k)
                    .overlay {
                        if focused {
                            Capsule().strokeBorder(Color.primary, lineWidth: 3 * k).padding(-8 * k)
                        }
                    }
                    .scaleEffect(focused ? 1.1 : 1)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(BernBareButtonStyle())
        .focused($focused)
        .animation(.spring(response: 0.3, dampingFraction: 0.7), value: on)
        .animation(.spring(response: 0.3, dampingFraction: 0.6), value: focused)
        .accessibilityValue(Text(verbatim: on ? "1" : "0"))
    }
}

/// A segmented picker in a scene laid out at the design's size: tvOS's own
/// takes a television's size, which the scene would enlarge again, so
/// there the segments are drawn at the design's (40 points, 15-point
/// words) on a capsule track; the chosen one stands raised, the focused
/// one turns white and grows by a tenth. Elsewhere tvOS's own.
struct BernSegments<Value: Hashable>: View {
    @Binding var selection: Value
    let options: [(String, Value)]
    @Environment(\.bernSceneScaled) private var scaled

    var body: some View {
        if scaled {
            HStack(spacing: 2) {
                ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                    BernSegment(label: option.0, selected: option.1 == selection) { selection = option.1 }
                }
            }
            .padding(2)
            .background(Capsule().fill(Color(white: 0.47, opacity: 0.24)))
        } else {
            Picker(selection: $selection) {
                ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                    Text(verbatim: option.0).tag(option.1)
                }
            } label: {
                EmptyView()
            }
            .pickerStyle(.segmented)
        }
    }
}

private struct BernSegment: View {
    let label: String
    let selected: Bool
    let action: () -> Void
    @FocusState private var focused: Bool

    var body: some View {
        Button(action: action) {
            Text(verbatim: label)
                .font(.system(size: 15, weight: .medium))
                .lineLimit(1)
                .padding(.horizontal, 18)
                .frame(height: 36)
                .foregroundStyle(focused ? Color.black : Color.primary)
                .background(Capsule().fill(focused ? Color.white : selected ? Color(white: 0.39) : Color.clear))
                .contentShape(Capsule())
        }
        .buttonStyle(BernBareButtonStyle())
        .focused($focused)
        .scaleEffect(focused ? 1.1 : 1)
        .shadow(color: .black.opacity(focused ? 0.45 : 0), radius: focused ? 14 : 0, y: focused ? 8 : 0)
        .zIndex(focused ? 1 : 0)
        .animation(.spring(response: 0.3, dampingFraction: 0.6), value: focused)
        .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// A button that shows its label and nothing of the platform's.
struct BernBareButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.8 : 1)
    }
}

/// tvOS has no slider control. The television's own form: a track that
/// takes the focus like any control, lifts under it as focused controls
/// do, and moves by one step for each press of the remote's left or right
/// (a twentieth of its range without a step). A burst of presses is one
/// edit: it ends half a second after the last.
struct BernFocusSlider: View {
    @Binding var value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let label: String
    var minimumIcon: String? = nil
    var maximumIcon: String? = nil
    var labelHidden: Bool = false
    var onEditingChanged: (Bool) -> Void = { _ in }
    @FocusState private var focused: Bool
    @State private var editing = false
    @State private var settle: Task<Void, Never>?
    @Environment(\.isEnabled) private var enabled
    @Environment(\.bernSceneScaled) private var scaled
    @Environment(\.bernAccent) private var accent

    private var fraction: Double {
        maximum > minimum ? min(1, max(0, (value - minimum) / (maximum - minimum))) : 0
    }
    private var increment: Double { step ?? (maximum - minimum) / 20 }

    var body: some View {
        // The slider of the system's other platforms: a thin track filled
        // with the accent up to a white thumb. A scene laid out at the
        // design's size takes it at that size; the screen's own layout at
        // a television's (half as large again). Under the focus a ring
        // stands around it; it keeps its size, as a long one would cover
        // what stands beside it.
        let k: CGFloat = scaled ? 1 : 1.5
        HStack(spacing: 12 * k) {
            if !labelHidden {
                Text(verbatim: label)
            }
            if let minimumIcon {
                BernIcon(name: minimumIcon).foregroundStyle(.secondary)
            }
            GeometryReader { geometry in
                let thumb = CGSize(width: 40 * k, height: 24 * k)
                let x = max(0, geometry.size.width - thumb.width) * fraction
                ZStack(alignment: .leading) {
                    Capsule().fill(Color(white: 0.47, opacity: 0.36)).frame(height: 7 * k)
                    Capsule().fill(accent ?? Color.accentColor).frame(width: x + thumb.width / 2, height: 7 * k)
                    Capsule().fill(Color.white)
                        .frame(width: thumb.width, height: thumb.height)
                        .shadow(color: .black.opacity(0.3), radius: 4 * k, y: 2 * k)
                        .offset(x: x)
                }
                .frame(maxHeight: .infinity)
            }
            .frame(minWidth: 60 * k, maxWidth: .infinity)
            .frame(height: 31 * k)
            .contentShape(Rectangle())
            if let maximumIcon {
                BernIcon(name: maximumIcon).foregroundStyle(.secondary)
            }
        }
        .overlay {
            if focused {
                Capsule().strokeBorder(Color.primary, lineWidth: 3 * k).padding(-8 * k)
            }
        }
        .animation(.spring(response: 0.3, dampingFraction: 0.6), value: focused)
        .focusable(enabled)
        .focused($focused)
        .onMoveCommand { direction in
            switch direction {
            case .left: nudge(-1)
            case .right: nudge(1)
            default: break
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label)
        .accessibilityValue(Text(verbatim: BernText.text(value)))
        .accessibilityAdjustableAction { direction in
            switch direction {
            case .increment: nudge(1)
            case .decrement: nudge(-1)
            @unknown default: break
            }
        }
    }

    private func nudge(_ sign: Double) {
        let next = min(maximum, max(minimum, value + sign * increment))
        if !editing {
            editing = true
            onEditingChanged(true)
        }
        value = next
        settle?.cancel()
        settle = Task { @MainActor in
            try? await Task.sleep(for: .milliseconds(500))
            guard !Task.isCancelled else { return }
            editing = false
            onEditingChanged(false)
        }
    }
}
#endif

// MARK: - Application icon

/// The icon `WindowSet(icon:)` chooses: the system's alternate icon of that
/// asset name, `nil` for the primary one. iOS confirms the change itself.
struct BernIconChoice: ViewModifier {
    let icon: String?

    func body(content: Content) -> some View {
        content.onChange(of: icon, initial: true) {
            let application = UIApplication.shared
            guard application.supportsAlternateIcons, application.alternateIconName != icon else { return }
            application.setAlternateIconName(icon) { error in
                if let error {
                    NSLog("Bern: the icon %@ cannot be shown: %@", icon ?? "AppIcon", error.localizedDescription)
                    bernLog(3, "bern.swiftui", "the icon \(icon ?? "AppIcon") cannot be shown: \(error.localizedDescription)")
                }
            }
        }
    }
}


// MARK: - Photos

#if os(iOS)
/// The engine's `save_image` and `save_video`: save media into the photo
/// library, asking only to add to it. The engine asks from a worker thread
/// and waits here for the user's answer and the library's; without
/// `[app].photos` the Info.plist does not say why, and iOS would end the
/// app for asking.
enum BernPhotos {
    private final class Answer: @unchecked Sendable {
        var status: Int32 = 1
        var errorMessage: String = ""
    }

    static func save(_ path: String) -> Int32 {
        guard !Thread.isMainThread,
              Bundle.main.object(forInfoDictionaryKey: "NSPhotoLibraryAddUsageDescription") != nil,
              FileManager.default.fileExists(atPath: path)
        else { return 1 }
        let answer = Answer()
        let done = DispatchSemaphore(value: 0)
        PHPhotoLibrary.requestAuthorization(for: .addOnly) { access in
            guard access == .authorized || access == .limited else {
                answer.status = 2
                done.signal()
                return
            }
            PHPhotoLibrary.shared().performChanges {
                _ = PHAssetChangeRequest.creationRequestForAssetFromImage(atFileURL: URL(fileURLWithPath: path))
            } completionHandler: { saved, _ in
                answer.status = saved ? 0 : 1
                done.signal()
            }
        }
        done.wait()
        return answer.status
    }

    static func saveVideo(_ path: String, writeReply: (String) -> Void) -> Int32 {
        guard !Thread.isMainThread,
              Bundle.main.object(forInfoDictionaryKey: "NSPhotoLibraryAddUsageDescription") != nil
        else { return 1 }
        guard FileManager.default.fileExists(atPath: path) else {
            writeReply("The video file does not exist")
            return 3
        }
        let answer = Answer()
        let done = DispatchSemaphore(value: 0)
        PHPhotoLibrary.requestAuthorization(for: .addOnly) { access in
            guard access == .authorized || access == .limited else {
                answer.status = 2
                done.signal()
                return
            }
            PHPhotoLibrary.shared().performChanges {
                _ = PHAssetChangeRequest.creationRequestForAssetFromVideo(atFileURL: URL(fileURLWithPath: path))
            } completionHandler: { saved, error in
                answer.status = saved ? 0 : 3
                if !saved, let message = error?.localizedDescription, !message.isEmpty {
                    answer.errorMessage = message
                }
                done.signal()
            }
        }
        done.wait()
        if answer.status == 3, !answer.errorMessage.isEmpty {
            writeReply(answer.errorMessage)
        }
        return answer.status
    }
}
#else
/// tvOS keeps no photos for other apps.
enum BernPhotos {
    static func save(_ path: String) -> Int32 { 1 }
    static func saveVideo(_ path: String, writeReply: (String) -> Void) -> Int32 { 1 }
}
#endif

// MARK: - Clipboard

#if os(tvOS)
/// tvOS has no clipboard; the target lists neither `paste` nor a way for
/// the engine to copy.
@MainActor
enum BernClipboard {
    nonisolated static let available = false
    static func copy(_ text: String) {}
    nonisolated static func copyImage(_ pngData: Data) {}
    nonisolated static func hasImage() -> Bool { false }
    nonisolated static func readImagePNG() -> Data? { nil }
    static func paste(then give: @escaping @MainActor (String) -> Void) {}
}
#else
/// The general pasteboard: `copy_text` / `copy_image` / `read_clipboard_image`
/// of the engine, `paste:` of controls.
/// Reading it asks the user the first time, as iOS does for any app.
@MainActor
enum BernClipboard {
    nonisolated static let available = true

    static func copy(_ text: String) { UIPasteboard.general.string = text }

    nonisolated static func copyImage(_ pngData: Data) {
        UIPasteboard.general.setData(pngData, forPasteboardType: "public.png")
    }

    /// Metadata-only check that does not trigger the iOS paste permission alert.
    nonisolated static func hasImage() -> Bool {
        UIPasteboard.general.hasImages
    }

    nonisolated static func readImagePNG() -> Data? {
        if let png = UIPasteboard.general.data(forPasteboardType: "public.png"), !png.isEmpty {
            return png
        }
        return UIPasteboard.general.image?.pngData()
    }

    /// The text on the clipboard goes to `give`, unless there is none.
    static func paste(then give: @escaping @MainActor (String) -> Void) {
        if let text = UIPasteboard.general.string, !text.isEmpty { give(text) }
    }
}
#endif
