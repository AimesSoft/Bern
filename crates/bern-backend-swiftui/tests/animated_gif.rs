//! Multi-frame GIF decoding and playback in `BernImage`:
//! - A 2-frame GIF decodes into `frames?.count == 2` with per-frame delays
//!   (and delays `< 0.011s` clamped to `0.1s` per browser convention).
//! - A 1-frame PNG or 1-frame GIF keeps `frames == nil` on the static path.
//! - `BernImage` advances through animated GIF frames on screen, while `blur >= 4`
//!   stays on the static blurred first frame.
#[cfg(target_os = "macos")]
#[test]
fn animated_gif_decodes_frames_and_advances_in_bern_image() {
    use std::{fs, path::PathBuf, process::Command};

    let target_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let root = target_root.join("bern-test/animated-gif");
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
    var entries: [String: Data] = [:]

    func set(_ url: String, data: Data) {
        lock.lock()
        entries[url] = data
        lock.unlock()
    }

    func contains(_ url: String) -> Bool {
        lock.lock()
        defer { lock.unlock() }
        return entries[url] != nil
    }

    func read(_ url: String) -> Data? {
        lock.lock()
        defer { lock.unlock() }
        return entries[url]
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
func makeSolidCGImage(r: UInt8, g: UInt8, b: UInt8, size: Int = 16) -> CGImage {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    let ctx = CGContext(
        data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4,
        space: space, bitmapInfo: info
    )!
    ctx.setFillColor(CGColor(srgbRed: CGFloat(r) / 255, green: CGFloat(g) / 255, blue: CGFloat(b) / 255, alpha: 1))
    ctx.fill(CGRect(x: 0, y: 0, width: size, height: size))
    return ctx.makeImage()!
}

func makePNG(r: UInt8, g: UInt8, b: UInt8, size: Int = 16) -> Data {
    let cg = makeSolidCGImage(r: r, g: g, b: b, size: size)
    let data = NSMutableData()
    let dest = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(dest, cg, nil)
    precondition(CGImageDestinationFinalize(dest))
    return data as Data
}

func makeGIF(frames: [(r: UInt8, g: UInt8, b: UInt8, delay: Double)], size: Int = 16) -> Data {
    let data = NSMutableData()
    let dest = CGImageDestinationCreateWithData(data, UTType.gif.identifier as CFString, frames.count, nil)!
    let fileProps: [CFString: Any] = [
        kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: 0]
    ]
    CGImageDestinationSetProperties(dest, fileProps as CFDictionary)
    for f in frames {
        let cg = makeSolidCGImage(r: f.r, g: f.g, b: f.b, size: size)
        let frameProps: [CFString: Any] = [
            kCGImagePropertyGIFDictionary: [
                kCGImagePropertyGIFDelayTime: f.delay,
                kCGImagePropertyGIFUnclampedDelayTime: f.delay,
            ]
        ]
        CGImageDestinationAddImage(dest, cg, frameProps as CFDictionary)
    }
    precondition(CGImageDestinationFinalize(dest))
    return data as Data
}

func sampleRGB(_ cg: CGImage) -> (r: UInt8, g: UInt8, b: UInt8) {
    let space = CGColorSpace(name: CGColorSpace.sRGB)!
    let info = CGImageAlphaInfo.premultipliedLast.rawValue
    var px: [UInt8] = [0, 0, 0, 0]
    let ctx = CGContext(
        data: &px, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
        space: space, bitmapInfo: info
    )!
    ctx.draw(cg, in: CGRect(x: 0, y: 0, width: 1, height: 1))
    return (px[0], px[1], px[2])
}

@MainActor func captureCenter(_ view: NSView) -> (r: CGFloat, g: CGFloat, b: CGFloat) {
    view.layoutSubtreeIfNeeded()
    let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
    view.cacheDisplay(in: view.bounds, to: rep)
    let c = rep.colorAt(x: rep.pixelsWide / 2, y: rep.pixelsHigh / 2)!.usingColorSpace(.sRGB)!
    return (c.redComponent, c.greenComponent, c.blueComponent)
}

@MainActor func drainMainRunLoop() {
    RunLoop.main.run(until: Date().addingTimeInterval(0.01))
}

@MainActor func pump(_ seconds: Double) async {
    try? await Task.sleep(for: .milliseconds(Int(seconds * 1000)))
    drainMainRunLoop()
}

struct AnimatedHostView: View {
    let url: String
    let blur: Double
    var body: some View {
        BernImage(url: url, label: nil, width: 32, height: 32, fit: .fill, oneSize: true, blur: blur)
            .background(Color.black)
            .frame(width: 32, height: 32)
    }
}

@main struct AnimatedGifTest {
    @MainActor static func main() async {
        NSApplication.shared.setActivationPolicy(.prohibited)

        // 1. 2-frame animated GIF: frame 0 red (0.08s), frame 1 blue (0.0s -> clamped to 0.1s).
        let gif2 = makeGIF(frames: [(255, 0, 0, 0.08), (0, 0, 255, 0.0)], size: 16)
        let gifSource = CGImageSourceCreateWithData(gif2 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedGif = BernImage.decode(gifSource) else {
            fatalError("2-frame GIF failed to decode")
        }
        guard let frames = decodedGif.frames else {
            fatalError("2-frame GIF must populate frames")
        }
        precondition(frames.count == 2, "expected 2 frames, got \(frames.count)")
        precondition(abs(frames[0].delay - 0.08) < 0.02, "expected frame 0 delay ~0.08, got \(frames[0].delay)")
        precondition(abs(frames[1].delay - 0.1) < 0.001, "expected 0.0 delay to clamp to 0.1, got \(frames[1].delay)")
        let rgb0 = sampleRGB(frames[0].image)
        let rgb1 = sampleRGB(frames[1].image)
        precondition(rgb0.r > 200 && rgb0.b < 40, "frame 0 should be red, got \(rgb0)")
        precondition(rgb1.b > 200 && rgb1.r < 40, "frame 1 should be blue, got \(rgb1)")

        // Downsampled 2-frame GIF preserves both frames at target size.
        guard let sampledGif = BernImage.decode(gifSource, pixels: 8),
              let sampledFrames = sampledGif.frames else {
            fatalError("downsampled 2-frame GIF failed to decode")
        }
        precondition(sampledFrames.count == 2, "expected 2 downsampled frames, got \(sampledFrames.count)")
        precondition(sampledFrames[0].image.width <= 8 && sampledFrames[1].image.width <= 8, "expected downsampled width <= 8")

        // 2. Static 1-frame PNG must have frames == nil.
        let png1 = makePNG(r: 0, g: 255, b: 0, size: 16)
        let pngSource = CGImageSourceCreateWithData(png1 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedPng = BernImage.decode(pngSource) else {
            fatalError("1-frame PNG failed to decode")
        }
        precondition(decodedPng.frames == nil, "static PNG must keep frames == nil")

        // 3. Static 1-frame GIF must have frames == nil.
        let gif1 = makeGIF(frames: [(0, 255, 0, 0.1)], size: 16)
        let gif1Source = CGImageSourceCreateWithData(gif1 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedGif1 = BernImage.decode(gif1Source) else {
            fatalError("1-frame GIF failed to decode")
        }
        precondition(decodedGif1.frames == nil, "single-frame GIF must keep frames == nil")

        // 4. Live view playback advances from red (frame 0) to blue (frame 1).
        let playGif = makeGIF(frames: [(255, 0, 0, 0.08), (0, 0, 255, 0.25)], size: 16)
        MockServedStore.shared.set("bern-test://anim.gif", data: playGif)

        let window = NSWindow(
            contentRect: NSRect(x: -10000, y: -10000, width: 48, height: 48),
            styleMask: [.borderless], backing: .buffered, defer: false
        )
        window.colorSpace = .sRGB
        window.isReleasedWhenClosed = false
        let host = NSHostingView(rootView: AnimatedHostView(url: "bern-test://anim.gif", blur: 0))
        host.frame = NSRect(x: 0, y: 0, width: 32, height: 32)
        window.contentView = host
        window.orderBack(nil)

        var sawRed = false
        var sawBlue = false
        for _ in 0..<60 {
            await pump(0.025)
            let p = captureCenter(host)
            if p.r > 0.75 && p.b < 0.25 { sawRed = true }
            if p.b > 0.75 && p.r < 0.25 { sawBlue = true }
            if sawRed && sawBlue { break }
        }
        precondition(sawRed && sawBlue, "animated GIF should display both red frame 0 and blue frame 1 (sawRed=\(sawRed), sawBlue=\(sawBlue))")

        // 5. Heavy blur (blur >= 4) freezes on the blurred static first frame (red).
        let blurredHost = NSHostingView(rootView: AnimatedHostView(url: "bern-test://anim.gif", blur: 8))
        blurredHost.frame = NSRect(x: 0, y: 0, width: 32, height: 32)
        window.contentView = blurredHost
        for _ in 0..<25 {
            await pump(0.02)
            let p = captureCenter(blurredHost)
            precondition(p.b < 0.35, "blurred GIF must not advance to blue frame 1, got \(p)")
        }

        window.orderOut(nil)
        print("animated_gif passed")
    }
}
"#;

    let source = root.join("main.swift");
    let binary = root.join("animated-gif-test");
    fs::write(&source, format!("{prelude}\n{image_runtime}\n{tests}")).unwrap();
    let compiled = Command::new("xcrun")
        .args([
            "swiftc",
            "-swift-version",
            "6",
            "-warnings-as-errors",
            "-parse-as-library",
        ])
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
