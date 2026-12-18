//! Changing a `BernImage` URL from one non-empty address to another keeps the
//! previous decoded frame on screen while the replacement decodes off-thread
//! (stale-while-revalidate), swaps atomically without flashing blank or
//! placeholder, and clears only on an empty URL or load failure.
#[cfg(target_os = "macos")]
#[test]
fn image_source_swap_retains_previous_frame_and_bounds_average_cache() {
    use std::{fs, process::Command};

    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/bern-test/image-source-swap");
    fs::create_dir_all(&root).unwrap();

    let runtime = include_str!("../templates/BernRuntime.swift");
    let start = runtime.find("enum BernImageFit {").unwrap();
    let end = runtime.find("// MARK: - Files").unwrap();
    let monitor =
        r#"network.start(queue: DispatchQueue(label: "dev.bern.pictures.network", qos: .utility))"#;
    assert!(runtime[start..end].contains(monitor));
    let image_runtime = runtime[start..end].replace(monitor, "");

    let prelude = r#"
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
    let picture: BernImage.Picture?
    let fit: BernImageFit
    let corner: CGFloat
    let motion: BernMotion
    func body(content: Content) -> some View { content }
}
struct BernBuffer { var ptr: UnsafeMutablePointer<UInt8>! = nil; var len = 0 }

final class MockServedStore: @unchecked Sendable {
    static let shared = MockServedStore()
    let lock = NSLock()
    final class Gate: @unchecked Sendable {
        var started = false
        let release = DispatchSemaphore(value: 0)
    }
    var entries: [String: (data: Data, gate: Gate?)] = [:]

    func set(_ url: String, data: Data, gated: Bool = false) {
        lock.lock()
        entries[url] = (data, gated ? Gate() : nil)
        lock.unlock()
    }

    func hasReadStarted(_ url: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        return entries[url]?.gate?.started == true
    }

    func release(_ url: String) {
        lock.lock()
        let gate = entries[url]?.gate
        lock.unlock()
        gate?.release.signal()
    }

    func contains(_ url: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        return entries[url] != nil || url.hasPrefix("bern-test://")
    }

    func read(_ url: String) -> Data? {
        lock.lock()
        let entry = entries[url]
        entry?.gate?.started = true
        lock.unlock()
        guard let entry else { return nil }
        if let gate = entry.gate {
            _ = gate.release.wait(timeout: .now() + 10)
        }
        return entry.data
    }
}

func bern_files_served(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> UInt8 {
    guard let ptr, len > 0 else { return 0 }
    let url = String(decoding: UnsafeBufferPointer(start: ptr, count: len), as: UTF8.self)
    return MockServedStore.shared.contains(url) ? 1 : 0
}

func bern_files_read(_ ptr: UnsafePointer<UInt8>?, _ len: Int) -> BernBuffer {
    guard let ptr, len > 0 else { return BernBuffer() }
    let url = String(decoding: UnsafeBufferPointer(start: ptr, count: len), as: UTF8.self)
    guard let data = MockServedStore.shared.read(url), !data.isEmpty else { return BernBuffer() }
    let buf = UnsafeMutablePointer<UInt8>.allocate(capacity: data.count)
    data.copyBytes(to: buf, count: data.count)
    return BernBuffer(ptr: buf, len: data.count)
}

func bern_buffer_free(_ buffer: BernBuffer) {
    buffer.ptr?.deallocate()
}
"#;

    let tests = r#"
func makePNG(r: UInt8, g: UInt8, b: UInt8, size: Int = 16) -> Data {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    let ctx = CGContext(
        data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
        space: space, bitmapInfo: info
    )!
    ctx.setFillColor(CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: size, height: size))
    let cg = ctx.makeImage()!
    let data = NSMutableData()
    let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, cg, nil)
    CGImageDestinationFinalize(dest)
    return data as Data
}

@MainActor @Observable final class Model {
    var url: String = "bern-test://v1.png"
}

struct HostView: View {
    let model: Model
    var body: some View {
        BernImage(url: model.url, label: nil, width: 40, height: 40, fit: .fill, oneSize: true) {
            Color(red: 1, green: 1, blue: 0)
        }
        .background(Color.black)
        .frame(width: 40, height: 40)
    }
}

@MainActor func captureCenter(_ view: NSView) -> (r: CGFloat, g: CGFloat, b: CGFloat) {
    view.layoutSubtreeIfNeeded()
    let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
    view.cacheDisplay(in: view.bounds, to: rep)
    let c = rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2)!.usingColorSpace(.sRGB)!
    return (c.redComponent, c.greenComponent, c.blueComponent)
}

@MainActor func pump(_ seconds: Double) async {
    try? await Task.sleep(for: .milliseconds(Int(seconds * 1000)))
    RunLoop.main.run(until: Date().addingTimeInterval(0.01))
}

@main struct ImageSourceSwapTest {
    @MainActor static func main() async {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let redPNG = makePNG(r: 255, g: 0, b: 0)
        let bluePNG = makePNG(r: 0, g: 0, b: 255)
        let greenPNG = makePNG(r: 0, g: 255, b: 0)
        MockServedStore.shared.set("bern-test://v1.png", data: redPNG)
        MockServedStore.shared.set("bern-test://v2.png", data: bluePNG, gated: true)
        MockServedStore.shared.set("bern-test://v3.png", data: greenPNG)

        let model = Model()
        let window = NSWindow(
            contentRect: NSRect(x: -10000, y: -10000, width: 60, height: 60),
            styleMask: [.borderless], backing: .buffered, defer: false
        )
        window.colorSpace = .sRGB
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: HostView(model: model))
        host.frame = NSRect(x: 0, y: 0, width: 40, height: 40)
        window.contentView = host
        window.orderBack(nil)

        // Wait for v1 (red) to finish initial load + fade-in.
        for _ in 0..<40 {
            await pump(0.03)
            let p = captureCenter(host)
            if p.r > 0.85 && p.g < 0.2 && p.b < 0.2 { break }
        }
        let afterV1 = captureCenter(host)
        precondition(afterV1.r > 0.85 && afterV1.g < 0.2 && afterV1.b < 0.2, "v1 should render red, got \(afterV1)")

        // Switch to gated v2 (blue): while v2 is blocked mid-read off-thread, screen MUST stay red (zero flash to yellow placeholder or black).
        model.url = "bern-test://v2.png"
        for _ in 0..<200 {
            if MockServedStore.shared.hasReadStarted("bern-test://v2.png") { break }
            await pump(0.01)
        }
        precondition(MockServedStore.shared.hasReadStarted("bern-test://v2.png"), "v2 read should start off-thread")
        let midSwap1 = captureCenter(host)
        precondition(midSwap1.r > 0.85 && midSwap1.g < 0.2 && midSwap1.b < 0.2, "mid-swap must retain red frame without placeholder/blank flash, got \(midSwap1)")
        await pump(0.04)
        let midSwap2 = captureCenter(host)
        precondition(midSwap2.r > 0.85 && midSwap2.g < 0.2 && midSwap2.b < 0.2, "mid-swap must still retain red frame, got \(midSwap2)")
        MockServedStore.shared.release("bern-test://v2.png")

        // Wait for v2 (blue) to complete and swap atomically.
        for _ in 0..<40 {
            await pump(0.03)
            let p = captureCenter(host)
            if p.b > 0.85 && p.r < 0.2 { break }
        }
        let afterV2 = captureCenter(host)
        precondition(afterV2.b > 0.85 && afterV2.r < 0.2 && afterV2.g < 0.2, "v2 should swap cleanly to blue, got \(afterV2)")

        // Switch to missing URL: after failure completes, stale blue must clear to yellow placeholder.
        model.url = "bern-test://missing.png"
        for _ in 0..<30 {
            await pump(0.03)
            let p = captureCenter(host)
            if p.r > 0.8 && p.g > 0.8 && p.b < 0.2 { break }
        }
        let afterMissing = captureCenter(host)
        precondition(afterMissing.r > 0.8 && afterMissing.g > 0.8 && afterMissing.b < 0.2, "failed URL must clear stale frame to placeholder, got \(afterMissing)")

        // Recover to v3 (green), then switch to empty URL: must clear immediately to placeholder.
        model.url = "bern-test://v3.png"
        for _ in 0..<40 {
            await pump(0.03)
            let p = captureCenter(host)
            if p.g > 0.85 && p.r < 0.2 && p.b < 0.2 { break }
        }
        let afterV3 = captureCenter(host)
        precondition(afterV3.g > 0.85 && afterV3.r < 0.2 && afterV3.b < 0.2, "v3 should render green, got \(afterV3)")

        model.url = ""
        await pump(0.03)
        let afterEmpty = captureCenter(host)
        precondition(afterEmpty.r > 0.8 && afterEmpty.g > 0.8 && afterEmpty.b < 0.2, "empty URL must clear immediately to placeholder, got \(afterEmpty)")

        window.orderOut(nil)

        // Verify averages cache stays bounded across > 512 unique versioned URLs.
        for i in 0..<560 {
            let url = "bern-test://version-\(i).png"
            MockServedStore.shared.set(url, data: redPNG)
            _ = await BernPictures.shared.load(BernPictures.Request(url: url))
        }
        precondition(BernPictures.shared.averages.count <= 512, "averages cache must stay bounded <= 512, got \(BernPictures.shared.averages.count)")
        print("image_source_swap passed")
    }
}
"#;

    let source = root.join("main.swift");
    let binary = root.join("image-source-swap-test");
    fs::write(&source, format!("{prelude}\n{image_runtime}\n{tests}")).unwrap();
    let compiled = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library"])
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
    let ran = Command::new(&binary).output().unwrap();
    assert!(
        ran.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
}
