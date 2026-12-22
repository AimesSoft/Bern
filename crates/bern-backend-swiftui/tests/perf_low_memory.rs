//! Regression and runtime tests for SwiftUI backend sub-4ms interaction
//! latency and low-memory optimizations across Apple platforms:
//! - 1× physical pixel downsampling (never upscaling, 1920 px hard cap),
//! - bounded `BernPictures` & `BernImageCodec` LRU caches with memory-pressure
//!   and background trimming,
//! - non-blocking `BernImage` declared-resource lookup and concrete generic
//!   placeholder (zero `AnyView`),
//! - `@Observable` `BernSvgController` with pixel-buffer pooling and iOS 16
//!   `ObservableObject` rewrite compatibility,
//! - `BernMarquee` width measurement and composited shadow outside 120Hz
//!   `TimelineView`,
//! - `BernMasonry` `Layout` caching,
//! - `BernAppKitPopoverAnchor` idempotent `update` without `rootView` rebuilds,
//! - event-driven `BernFullScreenToolbarBackdrop` without `willUpdateNotification`,
//! - stable option identities in `BernComboBox` and `.compositingGroup()` on
//!   large-radius/material shadowed surfaces.

#[test]
fn templates_enforce_low_memory_and_120hz_invariants() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    let svg = include_str!("../templates/BernSvg.swift");
    let style = include_str!("../templates/BernStyle.swift");
    let appkit = include_str!("../templates/BernAppKit.swift");

    // 1. BernImage concrete generic placeholder (zero AnyView) + async declared resource path.
    assert!(
        runtime.contains("struct BernImage<Placeholder: View>: View"),
        "BernImage must preserve concrete placeholder type instead of AnyView"
    );
    let image_slice = runtime
        .split_once("struct BernImage<Placeholder: View>: View")
        .unwrap()
        .1
        .split_once("final class BernPictures")
        .unwrap()
        .0;
    assert!(
        !image_slice.contains("AnyView("),
        "BernImage must not type-erase placeholders with AnyView"
    );
    assert!(
        image_slice.contains("BernImageCodec.cachedResource("),
        "BernImage.body must perform O(1) memory cache lookup for declared resources"
    );
    assert!(
        !image_slice.contains("CGImageSourceCreateWithURL"),
        "BernImage view body must not invoke CGImageSourceCreateWithURL synchronously on MainActor"
    );
    assert!(
        image_slice.contains(".onDisappear"),
        "BernImage must schedule delayed pixel release on disappear"
    );

    // 2. Tightened BernPictures budgets + platform memory pressure & pre-decode hooks.
    assert!(runtime.contains("maxPictureBytes = 6 * 1024 * 1024"));
    assert!(runtime.contains("maxRawBytes = 1 * 1024 * 1024"));
    assert!(runtime.contains("malloc_zone_pressure_relief"));
    assert!(runtime.contains("RemoteGate(limit: 4)"));
    assert!(runtime.contains("DispatchSource.makeMemoryPressureSource"));
    assert!(runtime.contains("UIApplication.didReceiveMemoryWarningNotification"));
    assert!(runtime.contains("UIApplication.didEnterBackgroundNotification"));
    assert!(runtime.contains(".preparingForDisplay()"));

    // 3. BernSvg uses @Observable + pixel pool (iOS 16 rewrite verified in ios16 unit tests).
    assert!(svg.contains("@Observable\nprivate final class BernSvgController"));
    assert!(svg.contains("@State private var controller = BernSvgController()"));
    assert!(svg.contains("private final class BernSvgPixelPool"));

    // 4. BernMarquee removes GeometryReader from 120Hz TimelineView and composites shadow outside it.
    let marquee_slice = runtime
        .split_once("struct BernMarquee<Content: View>: View")
        .unwrap()
        .1
        .split_once("// MARK: - Masonry")
        .unwrap()
        .0;
    assert!(
        !marquee_slice.contains("GeometryReader"),
        "BernMarquee must not nest GeometryReader inside its 120Hz animation loop"
    );
    assert!(
        marquee_slice.contains(".onGeometryChange(for: CGFloat.self)")
            && marquee_slice.contains(".compositingGroup()"),
        "BernMarquee must measure width via onGeometryChange and composite shadow outside TimelineView"
    );

    // 5. BernMasonry caches layout geometry across sizeThatFits and placeSubviews.
    let masonry_slice = runtime
        .split_once("struct BernMasonry: Layout")
        .unwrap()
        .1
        .split_once("func bernLit(")
        .unwrap()
        .0;
    assert!(
        masonry_slice.contains("struct Cache")
            && masonry_slice.contains("func makeCache(subviews: Subviews) -> Cache")
            && masonry_slice.contains("func updateCache(_ cache: inout Cache, subviews: Subviews)"),
        "BernMasonry must implement SwiftUI Layout caching"
    );

    // 6. BernFullScreenToolbarBackdrop is event-driven (zero willUpdateNotification polling).
    let backdrop_slice = appkit
        .split_once("final class BernFullScreenToolbarBackdrop")
        .unwrap()
        .1
        .split_once("private struct BernUnifiedBarAppearance")
        .unwrap()
        .0;
    assert!(
        !backdrop_slice.contains("willUpdateNotification"),
        "BernFullScreenToolbarBackdrop must not poll NSApplication.willUpdateNotification"
    );

    // 7. BernAppKitPopoverAnchor uses a concrete PopoverHostView and never reassigns rootView in update.
    let popover_slice = appkit
        .split_once("struct BernAppKitPopoverAnchor<Panel: View>: NSViewRepresentable")
        .unwrap()
        .1
        .split_once("// MARK: - Scroll interaction")
        .unwrap()
        .0;
    assert!(
        !popover_slice.contains("NSHostingController<AnyView>"),
        "BernAppKitPopoverAnchor must avoid AnyView erasure on NSHostingController"
    );
    assert!(
        !popover_slice.contains("hostingController?.rootView ="),
        "BernAppKitPopoverAnchor.update must not overwrite hostingController.rootView on every updateNSView"
    );
    assert!(
        !popover_slice.contains("state.panelVersion &+="),
        "BernAppKitPopoverAnchor must not read-modify-write @Observable state.panelVersion inside updateNSView"
    );
    assert!(
        popover_slice.contains("scheduleStateSync(for: sessionToken)"),
        "BernAppKitPopoverAnchor must defer PopoverState sync past updateNSView / NSDisplayCycle"
    );

    // 8. BernComboBox uses stable OptionID instead of filtered.enumerated() offset IDs.
    let combo_slice = style
        .split_once("struct BernComboBox<Value: Hashable>: View")
        .unwrap()
        .1
        .split_once("private struct BernComboTriggerStyle")
        .unwrap()
        .0;
    assert!(
        !combo_slice.contains("filtered.enumerated()") && !combo_slice.contains(r"id: \.offset"),
        "BernComboBox must use stable option identities rather than offset indices"
    );
    assert!(
        combo_slice.contains("private struct OptionID: Hashable"),
        "BernComboBox must identify filtered rows stably by value + occurrence"
    );

    // 9. Material / large-radius shadowed surfaces use .compositingGroup() before .shadow().
    for (name, start_marker, end_marker) in [
        (
            "BernToast",
            "struct BernToast: View",
            "// MARK: - Reveal on hover",
        ),
        (
            "BernPaletteGlassSurface",
            "private struct BernPaletteGlassSurface",
            "private struct BernPaletteOutsideClicks",
        ),
        (
            "BernModalSurface",
            "private struct BernModalSurface",
            "private struct BernModalStage",
        ),
    ] {
        let block = style
            .split_once(start_marker)
            .unwrap()
            .1
            .split_once(end_marker)
            .unwrap()
            .0;
        assert!(
            block.contains(".compositingGroup()"),
            "{name} must apply .compositingGroup() before large/material shadows"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn runtime_image_sampling_lru_trimming_and_popover_idempotence() {
    use std::{fs, process::Command};

    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let root = target.join("bern-test/perf-low-memory");
    fs::create_dir_all(&root).unwrap();

    // Part A: BernImageCodec 1x sampling, hard 1920 cap, LRU bounds, and BernPictures pressure trim.
    let runtime = include_str!("../templates/BernRuntime.swift");
    let img_start = runtime.find("enum BernImageFit {").unwrap();
    let img_end = runtime.find("// MARK: - Files").unwrap();
    let monitor =
        r#"network.start(queue: DispatchQueue(label: "dev.bern.pictures.network", qos: .utility))"#;
    let image_runtime = runtime[img_start..img_end].replace(monitor, "");

    let image_prelude = r#"
import AppKit
import CoreImage
import ImageIO
import Network
import SwiftUI
import UniformTypeIdentifiers

enum BernColor { case fixed(light: UInt32, dark: UInt32) }
struct BernMotion { var period: Double; var damping: Double }
@MainActor @Observable final class BernWindowContext {
    var layoutWidth: CGFloat = 200
    var layoutHeight: CGFloat = 200
}
struct BernSkeletonPulse: ViewModifier {
    var baseOpacity: Double
    var pulse: Bool
    func body(content: Content) -> some View { content.opacity(baseOpacity) }
}
struct BernPictureHero: ViewModifier {
    let id: String?
    let picture: BernPicture?
    let fit: BernImageFit
    let corner: CGFloat
    let motion: BernMotion
    func body(content: Content) -> some View { content }
}
struct BernBuffer { var ptr: UnsafeMutablePointer<UInt8>! = nil; var len = 0 }

final class MockStore: @unchecked Sendable {
    static let shared = MockStore()
    let lock = NSLock()
    var map: [String: Data] = [:]
    func set(_ url: String, _ data: Data) { lock.lock(); map[url] = data; lock.unlock() }
    func contains(_ url: String) -> Bool { lock.lock(); defer { lock.unlock() }; return map[url] != nil }
    func read(_ url: String) -> Data? { lock.lock(); defer { lock.unlock() }; return map[url] }
}
func bern_files_served(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> UInt8 {
    guard let ptr, len > 0 else { return 0 }
    let url = String(decoding: UnsafeBufferPointer(start: ptr, count: len), as: UTF8.self)
    return MockStore.shared.contains(url) ? 1 : 0
}
func bern_files_read(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> BernBuffer {
    guard let ptr, len > 0 else { return BernBuffer() }
    let url = String(decoding: UnsafeBufferPointer(start: ptr, count: len), as: UTF8.self)
    guard let data = MockStore.shared.read(url), !data.isEmpty else { return BernBuffer() }
    let buf = UnsafeMutablePointer<UInt8>.allocate(capacity: data.count)
    data.copyBytes(to: buf, count: data.count)
    return BernBuffer(ptr: buf, len: data.count)
}
func bern_buffer_free(_ buffer: BernBuffer) { buffer.ptr?.deallocate() }
"#;

    let image_tests = r#"
func makePNG(width: Int, height: Int, r: UInt8 = 180, g: UInt8 = 60, b: UInt8 = 90) -> Data {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    let ctx = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: space, bitmapInfo: info
    )!
    ctx.setFillColor(CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
    let cg = ctx.makeImage()!
    let data = NSMutableData()
    let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, cg, nil)
    CGImageDestinationFinalize(dest)
    return data as Data
}

@main struct PerfImageTest {
    @MainActor static func main() async {
        // 1. 1x physical pixel downsampling (no 2x oversampling) + 1920 px hard cap + never upscale.
        let uhdData = makePNG(width: 3840, height: 2160)
        let uhdSrc = CGImageSourceCreateWithData(uhdData as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        let pxContain = BernImageCodec.sampledPixels(uhdSrc, width: 200, height: 200, fit: .contain, scale: 2)
        precondition(pxContain == 400, "expected 1x physical 400px (not 2x 800px), got \(String(describing: pxContain))")

        let pxUnbounded = BernImageCodec.sampledPixels(uhdSrc, width: nil, height: nil, fit: .contain, scale: 0)
        precondition(pxUnbounded == 1920, "unbounded 4K source must cap at 1920px, got \(String(describing: pxUnbounded))")

        let pxLargeScale = BernImageCodec.sampledPixels(uhdSrc, width: 1500, height: 1500, fit: .contain, scale: 2)
        precondition(pxLargeScale == 1920, "oversized target must still clamp at 1920px, got \(String(describing: pxLargeScale))")

        let smallData = makePNG(width: 100, height: 100)
        let smallSrc = CGImageSourceCreateWithData(smallData as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        let pxNoUpscale = BernImageCodec.sampledPixels(smallSrc, width: 400, height: 400, fit: .contain, scale: 2)
        precondition(pxNoUpscale == nil, "small image must never upscale, got \(String(describing: pxNoUpscale))")

        let pxSmallUnbounded = BernImageCodec.sampledPixels(smallSrc, width: nil, height: nil, fit: .contain, scale: 0)
        precondition(pxSmallUnbounded == nil, "small unbounded image must not resample, got \(String(describing: pxSmallUnbounded))")

        // 2. Declared resource LRU bounds (byte + entry count) and memory pressure eviction.
        let tileData = makePNG(width: 64, height: 64)
        let tileSrc = CGImageSourceCreateWithData(tileData as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        let tilePic = BernImageCodec.decode(tileSrc)!
        for i in 0..<(BernImageCodec.maxResourceEntries + 24) {
            let key = BernImageCodec.ResourceKey(name: "tile-\(i).png", width: 64, height: 64, fit: .contain, scale: 1)
            BernImageCodec.rememberResource(key, tilePic)
        }
        precondition(
            BernImageCodec.cachedResourceCount <= BernImageCodec.maxResourceEntries,
            "resource LRU count exceeded cap: \(BernImageCodec.cachedResourceCount)"
        )
        precondition(
            BernImageCodec.cachedResourceBytes <= BernImageCodec.maxResourceBytes,
            "resource LRU bytes exceeded cap: \(BernImageCodec.cachedResourceBytes)"
        )
        let lastKey = BernImageCodec.ResourceKey(
            name: "tile-\(BernImageCodec.maxResourceEntries + 23).png",
            width: 64, height: 64, fit: .contain, scale: 1
        )
        precondition(BernImageCodec.cachedResource(lastKey) != nil, "most recent resource must hit O(1) cache")

        // 3. BernPictures tightened caps + background/memory-pressure trim.
        precondition(BernPictures.maxPictureBytes <= 16 * 1024 * 1024)
        precondition(BernPictures.maxRawBytes <= 4 * 1024 * 1024)

        let chunkData = makePNG(width: 512, height: 512) // ~1 MiB decoded
        for i in 0..<24 {
            let url = "bern-perf://img-\(i).png"
            MockStore.shared.set(url, chunkData)
            let loaded = await BernPictures.shared.load(BernPictures.Request(url: url, width: 512, height: 512, fit: .fill, scale: 1))
            precondition(loaded != nil, "expected image \(i) to decode")
        }
        precondition(
            BernPictures.shared.cachedPictureBytes > 0 && BernPictures.shared.cachedPictureBytes <= BernPictures.maxPictureBytes,
            "picture cache must stay bounded <= maxPictureBytes, got \(BernPictures.shared.cachedPictureBytes)"
        )

        BernPictures.shared.handleDidEnterBackground()
        precondition(
            BernPictures.shared.cachedPictureBytes <= BernPictures.maxPictureBytes / 4
                && BernPictures.shared.cachedRawBytes == 0,
            "background trim must clamp pictures <= 25% and clear raw bytes"
        )

        BernPictures.shared.handleMemoryPressure(critical: true)
        precondition(
            BernPictures.shared.cachedPictureBytes == 0
                && BernPictures.shared.cachedRawBytes == 0
                && BernImageCodec.cachedResourceBytes == 0
                && BernImageCodec.cachedResourceCount == 0,
            "critical memory pressure must purge picture and resource caches"
        )
    }
}
"#;

    let img_source = root.join("perf_image.swift");
    let img_bin = root.join("perf-image-test");
    fs::write(
        &img_source,
        format!("{image_prelude}\n{image_runtime}\n{image_tests}"),
    )
    .unwrap();
    let compiled = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&img_source)
        .arg("-o")
        .arg(&img_bin)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "perf_image.swift failed to compile:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(&img_bin).output().unwrap();
    assert!(
        ran.status.success(),
        "perf_image test failed:\n{}\n{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );

    // Part B: BernAppKitPopoverAnchor idempotent updateNSView (zero rootView rebuilds while open).
    let appkit = include_str!("../templates/BernAppKit.swift");
    let pop_start = appkit
        .find("struct BernAppKitPopoverAnchor<Panel: View>: NSViewRepresentable")
        .unwrap();
    let pop_end = pop_start
        + appkit[pop_start..]
            .find("// MARK: - Scroll interaction")
            .unwrap();
    // Keep the actual coordinator and hosting controller, but never present
    // a transient popover that AppKit can auto-dismiss on an inactive runner.
    let pop_snippet = &appkit[pop_start..pop_end];
    let show = "next.show(relativeTo: rect, of: anchor, preferredEdge: preferredEdge)";
    assert_eq!(pop_snippet.matches(show).count(), 1);
    let pop_snippet = pop_snippet.replace(show, "precondition(anchor.window?.isVisible == false)");

    let pop_harness = r#"
import AppKit
import SwiftUI

struct BernColor: Equatable { let color: Color }
final class BernWindowContext {
    var popoverStack: [(id: UUID, ancestors: Set<UUID>, dismiss: () -> Void)] = []
    func registerPopover(id: UUID, ancestors: Set<UUID>, dismiss: @escaping () -> Void) {
        popoverStack.removeAll { $0.id == id || !ancestors.contains($0.id) }
        popoverStack.append((id: id, ancestors: ancestors, dismiss: dismiss))
    }
    func releasePopover(id: UUID) {
        popoverStack.removeAll { $0.id == id || $0.ancestors.contains(id) }
    }
    func hasDescendantPopover(of id: UUID) -> Bool {
        popoverStack.contains { $0.ancestors.contains(id) }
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
@MainActor func bernHideActiveMacProgressiveTooltip() {}
@MainActor enum BernFocusAppearance { static func apply(to window: NSWindow) {} }

@main struct PopoverIdempotenceTest {
    @MainActor static func drainStateSync() async {
        // FIFO barrier behind the coordinator's DispatchQueue.main.async block.
        await withCheckedContinuation { continuation in
            DispatchQueue.main.async { continuation.resume() }
        }
    }

    @MainActor static func main() async {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let win = NSWindow(
            contentRect: NSRect(x: 400, y: 400, width: 320, height: 240),
            styleMask: [.titled], backing: .buffered, defer: false
        )
        win.isReleasedWhenClosed = false
        let anchor = BernAppKitPopoverAnchor<Text>.AnchorView(frame: NSRect(x: 100, y: 100, width: 40, height: 24))
        win.contentView!.addSubview(anchor)
        let ctx = BernWindowContext()
        let owner = UUID()
        var isOpen = true
        let binding = Binding(get: { isOpen }, set: { isOpen = $0 })
        let env = EnvironmentValues()
        let coord = BernAppKitPopoverAnchor<Text>.Coordinator(
            requested: binding, placement: "below", dark: true, background: nil,
            windowContext: ctx, ownerId: owner, environment: env, panel: { Text("Stable") }
        )

        coord.update(
            anchor: anchor, requested: binding, placement: "below", dark: true,
            background: nil, windowContext: ctx, ownerId: owner,
            environment: env, panel: { Text("Stable") }
        )
        precondition(coord.rootViewAssignCount == 1, "expected 1 initial rootView assignment, got \(coord.rootViewAssignCount)")

        // Simulate 25 repeated parent SwiftUI updates while the popover stays open.
        for _ in 0..<25 {
            coord.update(
                anchor: anchor, requested: binding, placement: "below", dark: true,
                background: nil, windowContext: ctx, ownerId: owner,
                environment: env, panel: { Text("Stable") }
            )
        }
        precondition(
            coord.rootViewAssignCount == 1,
            "repeated updateNSView while open must NOT reassign rootView, got \(coord.rootViewAssignCount)"
        )
        precondition(
            coord.stateSyncCount == 0,
            "updateNSView must NOT synchronously mutate @Observable PopoverState, got \(coord.stateSyncCount)"
        )
        await drainStateSync()
        precondition(
            coord.stateSyncCount == 1,
            "25 back-to-back updateNSView calls must coalesce into 1 async PopoverState sync, got \(coord.stateSyncCount)"
        )

        // Switching dark -> light while open updates state/appearance without replacing rootView.
        coord.update(
            anchor: anchor, requested: binding, placement: "below", dark: false,
            background: nil, windowContext: ctx, ownerId: owner,
            environment: env, panel: { Text("Stable") }
        )
        precondition(
            coord.rootViewAssignCount == 1,
            "appearance change while open must mutate PopoverState without replacing rootView"
        )
        precondition(
            coord.stateSyncCount == 1,
            "appearance change must still defer @Observable PopoverState sync past updateNSView"
        )
        await drainStateSync()
        precondition(
            coord.stateSyncCount == 2,
            "deferred appearance sync must run on next main turn, got \(coord.stateSyncCount)"
        )

        coord.teardown()
    }
}
"#;

    let pop_source = root.join("perf_popover.swift");
    let pop_bin = root.join("perf-popover-test");
    fs::write(&pop_source, format!("{pop_harness}\n{pop_snippet}")).unwrap();
    let pop_compiled = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&pop_source)
        .arg("-o")
        .arg(&pop_bin)
        .output()
        .unwrap();
    assert!(
        pop_compiled.status.success(),
        "perf_popover.swift failed to compile:\n{}",
        String::from_utf8_lossy(&pop_compiled.stderr)
    );
    let pop_ran = Command::new(&pop_bin).output().unwrap();
    assert!(
        pop_ran.status.success(),
        "perf_popover test failed:\n{}\n{}",
        String::from_utf8_lossy(&pop_ran.stdout),
        String::from_utf8_lossy(&pop_ran.stderr)
    );

    // Part C: Swift 6 typecheck of BernSvg.swift (@Observable + BernSvgPixelPool) and BernMarquee/BernMasonry.
    let svg = include_str!("../templates/BernSvg.swift");
    let marquee_start = runtime
        .find("struct BernMarquee<Content: View>: View")
        .unwrap();
    let marquee_end = runtime.find("/// A `Text` with `lit`").unwrap();
    let marquee_and_masonry = &runtime[marquee_start..marquee_end];
    let svg_and_layout_prelude = r#"
import Foundation
import SwiftUI

private struct BernReduceMotionKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    var bernReduceMotion: Bool {
        get { self[BernReduceMotionKey.self] }
        set { self[BernReduceMotionKey.self] = newValue }
    }
}
func bern_svg_cached(_ k: UnsafePointer<UInt8>?, _ kl: Int) -> UInt8 { 0 }
func bern_svg_open(_ k: UnsafePointer<UInt8>?, _ kl: Int, _ d: UnsafePointer<UInt8>?, _ dl: Int) -> OpaquePointer? { nil }
func bern_svg_free(_ p: OpaquePointer?) {}
func bern_svg_configure(_ p: OpaquePointer?, _ pl: UInt8, _ sp: Double, _ rs: Double, _ f: UInt8, _ i: UInt8, _ d: UInt8, _ rm: UInt8, _ c: UInt32) -> UInt8 { 0 }
func bern_svg_pointer(_ p: OpaquePointer?, _ k: UInt8, _ x: Float, _ y: Float) -> UInt8 { 0 }
func bern_svg_render(_ p: OpaquePointer?, _ now: Double, _ w: UInt32, _ h: UInt32, _ f: UInt8) -> UInt8 { 0 }
func bern_svg_pixels_ptr(_ p: OpaquePointer?) -> UnsafePointer<UInt8>? { nil }
func bern_svg_pixels_len(_ p: OpaquePointer?) -> Int { 0 }
func bernLog(_ level: UInt8, _ target: String, _ message: String) {}
"#;
    let svg_source = root.join("perf_svg_marquee_masonry.swift");
    fs::write(
        &svg_source,
        format!("{svg_and_layout_prelude}\n{svg}\n{marquee_and_masonry}"),
    )
    .unwrap();
    let svg_checked = Command::new("xcrun")
        .args([
            "swiftc",
            "-typecheck",
            "-swift-version",
            "6",
            "-parse-as-library",
        ])
        .arg(&svg_source)
        .output()
        .unwrap();
    assert!(
        svg_checked.status.success(),
        "BernSvg / BernMarquee / BernMasonry failed Swift 6 typecheck:\n{}",
        String::from_utf8_lossy(&svg_checked.stderr)
    );
}
