//! Multi-frame GIF and WebP decoding and playback in `BernImage`:
//! - A 2-frame GIF or WebP decodes into `frames?.count == 2` with per-frame delays
//!   (and delays `< 0.011s` clamped to `0.1s` per browser convention).
//! - A 1-frame PNG, 1-frame GIF, or 1-frame WebP keeps `frames == nil` on the static path.
//! - `BernImage` advances through animated GIF and WebP frames on screen, while `blur >= 4`
//!   stays on the static blurred first frame.

#[test]
fn runtime_template_supports_animated_gif_and_webp() {
    let runtime = include_str!("../templates/BernRuntime.swift");
    for symbol in [
        "com.compuserve.gif",
        "org.webmproject.webp",
        "kCGImagePropertyGIFDictionary",
        "kCGImagePropertyGIFUnclampedDelayTime",
        "kCGImagePropertyGIFDelayTime",
        "kCGImagePropertyWebPDictionary",
        "kCGImagePropertyWebPUnclampedDelayTime",
        "kCGImagePropertyWebPDelayTime",
    ] {
        assert!(
            runtime.contains(symbol),
            "BernRuntime.swift missing `{symbol}`"
        );
    }
}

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
    let reduce_motion = "@Environment(\\.accessibilityReduceMotion) private var reduceMotion";
    assert!(runtime[start..end].contains(reduce_motion));
    let image_runtime = runtime[start..end]
        .replace(monitor, "")
        // Headless CI macOS VMs (and hosts with Reduce Motion enabled) set
        // accessibilityReduceMotion to true, which intentionally freezes
        // BernImage on frame 0; pin it false here so live playback is tested
        // deterministically, matching spin.rs.
        .replace(reduce_motion, "private var reduceMotion: Bool { false }");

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
    let picture: BernPicture?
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

struct WebPBitWriter {
    var bytes: [UInt8] = []
    var cur: UInt64 = 0
    var bitCount: Int = 0

    mutating func write(_ value: UInt64, bits: Int) {
        cur |= (value & ((1 << bits) - 1)) << bitCount
        bitCount += bits
        while bitCount >= 8 {
            bytes.append(UInt8(cur & 0xFF))
            cur >>= 8
            bitCount -= 8
        }
    }

    mutating func finish() -> [UInt8] {
        if bitCount > 0 {
            bytes.append(UInt8(cur & 0xFF))
            cur = 0
            bitCount = 0
        }
        return bytes
    }
}

func makeVP8LPayload(r: UInt8, g: UInt8, b: UInt8, size: Int) -> [UInt8] {
    var w = WebPBitWriter()
    w.write(0, bits: 1) // no transforms
    w.write(0, bits: 1) // no color cache
    w.write(0, bits: 1) // no meta prefix codes
    for sym in [g, r, b, 255, 0] {
        w.write(1, bits: 1) // simple code
        w.write(0, bits: 1) // 1 symbol
        w.write(1, bits: 1) // 8-bit symbol
        w.write(UInt64(sym), bits: 8)
    }
    var payload: [UInt8] = [0x2F]
    let header = UInt32(size - 1) | (UInt32(size - 1) << 14)
    payload.append(UInt8(header & 0xFF))
    payload.append(UInt8((header >> 8) & 0xFF))
    payload.append(UInt8((header >> 16) & 0xFF))
    payload.append(UInt8((header >> 24) & 0xFF))
    payload.append(contentsOf: w.finish())
    if payload.count % 2 != 0 {
        payload.append(0)
    }
    return payload
}

func appendU24LE(_ out: inout [UInt8], _ value: UInt32) {
    out.append(UInt8(value & 0xFF))
    out.append(UInt8((value >> 8) & 0xFF))
    out.append(UInt8((value >> 16) & 0xFF))
}

func appendU32LE(_ out: inout [UInt8], _ value: UInt32) {
    out.append(UInt8(value & 0xFF))
    out.append(UInt8((value >> 8) & 0xFF))
    out.append(UInt8((value >> 16) & 0xFF))
    out.append(UInt8((value >> 24) & 0xFF))
}

func appendRIFFChunk(_ out: inout [UInt8], fourCC: String, payload: [UInt8]) {
    precondition(fourCC.utf8.count == 4)
    out.append(contentsOf: fourCC.utf8)
    appendU32LE(&out, UInt32(payload.count))
    out.append(contentsOf: payload)
    if payload.count % 2 != 0 {
        out.append(0)
    }
}

func wrapWebP(_ body: [UInt8]) -> Data {
    var out: [UInt8] = Array("RIFF".utf8)
    appendU32LE(&out, UInt32(4 + body.count))
    out.append(contentsOf: "WEBP".utf8)
    out.append(contentsOf: body)
    return Data(out)
}

func makeStaticWebP(r: UInt8, g: UInt8, b: UInt8, size: Int = 16) -> Data {
    var body: [UInt8] = []
    appendRIFFChunk(&body, fourCC: "VP8L", payload: makeVP8LPayload(r: r, g: g, b: b, size: size))
    return wrapWebP(body)
}

func makeAnimatedWebP(frames: [(r: UInt8, g: UInt8, b: UInt8, durationMs: UInt32)], size: Int = 16) -> Data {
    var body: [UInt8] = []
    var vp8x: [UInt8] = [0x02, 0x00, 0x00, 0x00]
    appendU24LE(&vp8x, UInt32(size - 1))
    appendU24LE(&vp8x, UInt32(size - 1))
    appendRIFFChunk(&body, fourCC: "VP8X", payload: vp8x)
    appendRIFFChunk(&body, fourCC: "ANIM", payload: [0, 0, 0, 0, 0, 0])
    for f in frames {
        var anmf: [UInt8] = []
        appendU24LE(&anmf, 0)
        appendU24LE(&anmf, 0)
        appendU24LE(&anmf, UInt32(size - 1))
        appendU24LE(&anmf, UInt32(size - 1))
        appendU24LE(&anmf, f.durationMs)
        anmf.append(0x02) // do not blend, do not dispose
        appendRIFFChunk(&anmf, fourCC: "VP8L", payload: makeVP8LPayload(r: f.r, g: f.g, b: f.b, size: size))
        appendRIFFChunk(&body, fourCC: "ANMF", payload: anmf)
    }
    return wrapWebP(body)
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
        guard let decodedGif = BernImageCodec.decode(gifSource) else {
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
        guard let sampledGif = BernImageCodec.decode(gifSource, pixels: 8),
              let sampledFrames = sampledGif.frames else {
            fatalError("downsampled 2-frame GIF failed to decode")
        }
        precondition(sampledFrames.count == 2, "expected 2 downsampled frames, got \(sampledFrames.count)")
        precondition(sampledFrames[0].image.width <= 8 && sampledFrames[1].image.width <= 8, "expected downsampled width <= 8")

        // 2. Static 1-frame PNG must have frames == nil.
        let png1 = makePNG(r: 0, g: 255, b: 0, size: 16)
        let pngSource = CGImageSourceCreateWithData(png1 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedPng = BernImageCodec.decode(pngSource) else {
            fatalError("1-frame PNG failed to decode")
        }
        precondition(decodedPng.frames == nil, "static PNG must keep frames == nil")

        // 3. Static 1-frame GIF must have frames == nil.
        let gif1 = makeGIF(frames: [(0, 255, 0, 0.1)], size: 16)
        let gif1Source = CGImageSourceCreateWithData(gif1 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedGif1 = BernImageCodec.decode(gif1Source) else {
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

        // 6. 2-frame animated WebP: frame 0 red (80ms), frame 1 blue (0ms -> clamped to 0.1s).
        let webp2 = makeAnimatedWebP(frames: [(255, 0, 0, 80), (0, 0, 255, 0)], size: 16)
        let webpSource = CGImageSourceCreateWithData(webp2 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedWebp = BernImageCodec.decode(webpSource) else {
            fatalError("2-frame WebP failed to decode")
        }
        guard let webpFrames = decodedWebp.frames else {
            fatalError("2-frame WebP must populate frames")
        }
        precondition(webpFrames.count == 2, "expected 2 WebP frames, got \(webpFrames.count)")
        precondition(abs(webpFrames[0].delay - 0.08) < 0.02, "expected WebP frame 0 delay ~0.08, got \(webpFrames[0].delay)")
        precondition(abs(webpFrames[1].delay - 0.1) < 0.001, "expected WebP 0.0 delay to clamp to 0.1, got \(webpFrames[1].delay)")
        let webpRgb0 = sampleRGB(webpFrames[0].image)
        let webpRgb1 = sampleRGB(webpFrames[1].image)
        precondition(webpRgb0.r > 200 && webpRgb0.b < 40, "WebP frame 0 should be red, got \(webpRgb0)")
        precondition(webpRgb1.b > 200 && webpRgb1.r < 40, "WebP frame 1 should be blue, got \(webpRgb1)")

        // Downsampled 2-frame WebP preserves both frames at target size.
        guard let sampledWebp = BernImageCodec.decode(webpSource, pixels: 8),
              let sampledWebpFrames = sampledWebp.frames else {
            fatalError("downsampled 2-frame WebP failed to decode")
        }
        precondition(sampledWebpFrames.count == 2, "expected 2 downsampled WebP frames, got \(sampledWebpFrames.count)")
        precondition(sampledWebpFrames[0].image.width <= 8 && sampledWebpFrames[1].image.width <= 8, "expected downsampled WebP width <= 8")

        // 7. Static 1-frame WebP must have frames == nil.
        let webp1 = makeStaticWebP(r: 0, g: 255, b: 0, size: 16)
        let webp1Source = CGImageSourceCreateWithData(webp1 as CFData, [kCGImageSourceShouldCache: false] as CFDictionary)!
        guard let decodedWebp1 = BernImageCodec.decode(webp1Source) else {
            fatalError("1-frame WebP failed to decode")
        }
        precondition(decodedWebp1.frames == nil, "static WebP must keep frames == nil")

        // 8. Live view playback advances animated WebP from red (frame 0) to blue (frame 1).
        let playWebp = makeAnimatedWebP(frames: [(255, 0, 0, 80), (0, 0, 255, 250)], size: 16)
        MockServedStore.shared.set("bern-test://anim.webp", data: playWebp)
        let webpHost = NSHostingView(rootView: AnimatedHostView(url: "bern-test://anim.webp", blur: 0))
        webpHost.frame = NSRect(x: 0, y: 0, width: 32, height: 32)
        window.contentView = webpHost

        var sawWebpRed = false
        var sawWebpBlue = false
        for _ in 0..<60 {
            await pump(0.025)
            let p = captureCenter(webpHost)
            if p.r > 0.75 && p.b < 0.25 { sawWebpRed = true }
            if p.b > 0.75 && p.r < 0.25 { sawWebpBlue = true }
            if sawWebpRed && sawWebpBlue { break }
        }
        precondition(sawWebpRed && sawWebpBlue, "animated WebP should display both red frame 0 and blue frame 1 (sawRed=\(sawWebpRed), sawBlue=\(sawWebpBlue))")

        // 9. Heavy blur (blur >= 4) freezes animated WebP on the blurred static first frame (red).
        let blurredWebpHost = NSHostingView(rootView: AnimatedHostView(url: "bern-test://anim.webp", blur: 8))
        blurredWebpHost.frame = NSRect(x: 0, y: 0, width: 32, height: 32)
        window.contentView = blurredWebpHost
        for _ in 0..<25 {
            await pump(0.02)
            let p = captureCenter(blurredWebpHost)
            precondition(p.b < 0.35, "blurred WebP must not advance to blue frame 1, got \(p)")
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
