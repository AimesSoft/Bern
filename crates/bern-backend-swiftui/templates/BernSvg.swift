// Native pure-Rust animated SVG presenter (`bern-svg` over C ABI).
// Works across macOS, iOS, tvOS, and watchOS without any browser view.
import CoreGraphics

private final class BernSvgPixelPool: @unchecked Sendable {
    private let lock = NSLock()
    private var slotSize: Int = 0
    private var freeBuffers: [UnsafeMutableRawPointer] = []
    private static let maxPooled = 3

    deinit {
        clear()
    }

    func acquire(size: Int) -> UnsafeMutableRawPointer {
        lock.lock()
        if slotSize != size {
            for ptr in freeBuffers { ptr.deallocate() }
            freeBuffers.removeAll(keepingCapacity: true)
            slotSize = size
        }
        if let reused = freeBuffers.popLast() {
            lock.unlock()
            return reused
        }
        lock.unlock()
        return UnsafeMutableRawPointer.allocate(byteCount: max(1, size), alignment: 16)
    }

    func recycle(_ ptr: UnsafeMutableRawPointer, size: Int) {
        lock.lock()
        if size == slotSize && freeBuffers.count < Self.maxPooled {
            freeBuffers.append(ptr)
            lock.unlock()
            return
        }
        lock.unlock()
        ptr.deallocate()
    }

    func clear() {
        lock.lock()
        let buffers = freeBuffers
        freeBuffers.removeAll(keepingCapacity: false)
        slotSize = 0
        lock.unlock()
        for ptr in buffers { ptr.deallocate() }
    }
}

private final class BernSvgBufferBox {
    let pool: BernSvgPixelPool
    let size: Int
    init(pool: BernSvgPixelPool, size: Int) {
        self.pool = pool
        self.size = size
    }
}

@MainActor
@Observable
private final class BernSvgController {
    private struct ConfigKey: Equatable {
        let playing: Bool
        let speed: Double
        let restart: Double
        let fitCode: UInt8
        let interactive: Bool
        let dark: Bool
        let reduceMotion: Bool
    }

    @ObservationIgnored nonisolated(unsafe) private var player: OpaquePointer?
    @ObservationIgnored private var loadedName: String = ""
    @ObservationIgnored private var image: CGImage?
    @ObservationIgnored private var lastWidthPx: UInt32 = 0
    @ObservationIgnored private var lastHeightPx: UInt32 = 0
    @ObservationIgnored private var lastConfig: ConfigKey?
    @ObservationIgnored private var dirty: Bool = false
    @ObservationIgnored private var pendingActive: Bool?
    @ObservationIgnored private let pixelPool = BernSvgPixelPool()
    @ObservationIgnored private let colorSpace = CGColorSpaceCreateDeviceRGB()
    var active: Bool = true
    var revision: UInt64 = 0

    deinit {
        if let player { bern_svg_free(player) }
    }

    private func ensureLoaded(_ name: String) {
        guard loadedName != name else { return }
        if let player {
            bern_svg_free(player)
            self.player = nil
        }
        loadedName = name
        image = nil
        lastWidthPx = 0
        lastHeightPx = 0
        lastConfig = nil
        dirty = true
        pixelPool.clear()
        let keyBytes = Array(name.utf8)
        let alreadyCached = keyBytes.withUnsafeBufferPointer { keyBuf in
            bern_svg_cached(keyBuf.baseAddress, keyBuf.count) != 0
        }
        if alreadyCached {
            player = keyBytes.withUnsafeBufferPointer { keyBuf in
                bern_svg_open(keyBuf.baseAddress, keyBuf.count, nil, 0)
            }
            return
        }
        guard let root = Bundle.main.resourceURL,
              let data = try? Data(contentsOf: root.appendingPathComponent(name)) else {
            NSLog("Bern SVG: unable to load %@", name)
            bernLog(3, "bern.swiftui.svg", "unable to load \(name)")
            return
        }
        player = keyBytes.withUnsafeBufferPointer { keyBuf in
            data.withUnsafeBytes { rawBuf in
                let base = rawBuf.bindMemory(to: UInt8.self).baseAddress
                return bern_svg_open(keyBuf.baseAddress, keyBuf.count, base, rawBuf.count)
            }
        }
    }

    func renderFrame(
        name: String,
        width: CGFloat,
        height: CGFloat,
        scale: CGFloat,
        fit: String,
        playing: Bool,
        speed: Double,
        restart: Double,
        interactive: Bool,
        dark: Bool,
        reduceMotion: Bool
    ) -> CGImage? {
        guard width > 0, height > 0 else { return nil }
        ensureLoaded(name)
        guard let player else { return nil }
        let fitCode: UInt8 = switch fit {
        case "cover": 1
        case "fill": 2
        default: 0
        }
        let normSpeed = speed.isFinite && speed > 0 ? speed : 1
        let normRestart = restart.isFinite ? restart : 0
        let config = ConfigKey(
            playing: playing,
            speed: normSpeed,
            restart: normRestart,
            fitCode: fitCode,
            interactive: interactive,
            dark: dark,
            reduceMotion: reduceMotion
        )
        let configChanged = lastConfig != config
        if configChanged {
            let textRgba: UInt32 = dark ? 0xFFFFFFFF : 0x000000FF
            _ = bern_svg_configure(
                player,
                playing ? 1 : 0,
                normSpeed,
                normRestart,
                fitCode,
                interactive ? 1 : 0,
                dark ? 1 : 0,
                reduceMotion ? 1 : 0,
                textRgba
            )
            lastConfig = config
        }
        let s = max(1.0, scale)
        let wPx = UInt32(max(1, Int((max(1.0, width) * s).rounded())))
        let hPx = UInt32(max(1, Int((max(1.0, height) * s).rounded())))
        let sizeChanged = lastWidthPx != wPx || lastHeightPx != hPx
        if !playing && !configChanged && !sizeChanged && !dirty, let cached = image {
            return cached
        }
        let status = bern_svg_render(player, ProcessInfo.processInfo.systemUptime, wPx, hPx, 0)
        let changed = (status & 1) != 0
        let nowActive = (status & 2) != 0
        dirty = false

        if changed || image == nil || sizeChanged {
            let ptr = bern_svg_pixels_ptr(player)
            let len = bern_svg_pixels_len(player)
            if let ptr, len == Int(wPx) * Int(hPx) * 4 {
                let dst = pixelPool.acquire(size: len)
                memcpy(dst, ptr, len)
                let box = Unmanaged.passRetained(BernSvgBufferBox(pool: pixelPool, size: len)).toOpaque()
                let release: CGDataProviderReleaseDataCallback = { info, data, _ in
                    guard let info else {
                        UnsafeMutableRawPointer(mutating: data).deallocate()
                        return
                    }
                    let entry = Unmanaged<BernSvgBufferBox>.fromOpaque(info).takeRetainedValue()
                    entry.pool.recycle(UnsafeMutableRawPointer(mutating: data), size: entry.size)
                }
                if let provider = CGDataProvider(dataInfo: box, data: dst, size: len, releaseData: release) {
                    let bitmapInfo = CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue)
                    image = CGImage(
                        width: Int(wPx),
                        height: Int(hPx),
                        bitsPerComponent: 8,
                        bitsPerPixel: 32,
                        bytesPerRow: Int(wPx) * 4,
                        space: colorSpace,
                        bitmapInfo: bitmapInfo,
                        provider: provider,
                        decode: nil,
                        shouldInterpolate: true,
                        intent: .defaultIntent
                    )
                    lastWidthPx = wPx
                    lastHeightPx = hPx
                } else {
                    let entry = Unmanaged<BernSvgBufferBox>.fromOpaque(box).takeRetainedValue()
                    entry.pool.recycle(dst, size: entry.size)
                }
            }
        }
        if nowActive != active && pendingActive != nowActive {
            pendingActive = nowActive
            Task { @MainActor [weak self] in
                guard let self else { return }
                self.pendingActive = nil
                if self.active != nowActive {
                    self.active = nowActive
                }
            }
        }
        return image
    }

    func pause(
        fit: String,
        speed: Double,
        restart: Double,
        interactive: Bool,
        dark: Bool,
        reduceMotion: Bool
    ) {
        pixelPool.clear()
        guard let player else { return }
        let fitCode: UInt8 = switch fit {
        case "cover": 1
        case "fill": 2
        default: 0
        }
        let normSpeed = speed.isFinite && speed > 0 ? speed : 1
        let normRestart = restart.isFinite ? restart : 0
        let textRgba: UInt32 = dark ? 0xFFFFFFFF : 0x000000FF
        _ = bern_svg_configure(
            player,
            0,
            normSpeed,
            normRestart,
            fitCode,
            interactive ? 1 : 0,
            dark ? 1 : 0,
            reduceMotion ? 1 : 0,
            textRgba
        )
        lastConfig = ConfigKey(
            playing: false,
            speed: normSpeed,
            restart: normRestart,
            fitCode: fitCode,
            interactive: interactive,
            dark: dark,
            reduceMotion: reduceMotion
        )
    }

    func pointer(kind: UInt8, x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat) {
        guard let player else { return }
        let nx = Float(width > 0 ? x / width : 0.5)
        let ny = Float(height > 0 ? y / height : 0.5)
        let status = bern_svg_pointer(player, kind, nx, ny)
        let changed = (status & 1) != 0
        let nowActive = (status & 2) != 0
        if active != nowActive { active = nowActive }
        if changed || nowActive {
            dirty = true
            revision &+= 1
        }
    }
}

struct BernSvg: View {
    let name: String
    let label: String?
    let width: CGFloat
    let height: CGFloat
    var fit: String = "contain"
    var playing: Bool = true
    var speed: Double = 1
    var restart: Double = 0
    var interactive: Bool = true
    var data: String = ""
    var externalLinks: Bool = false

    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var displayScale
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var controller = BernSvgController()
    @State private var visible = true

    var body: some View {
        let _ = controller.revision
        #if os(macOS)
        let sceneLive = true
        #else
        let sceneLive = phase != .background
        #endif
        let live = playing && visible && sceneLive
        let running = controller.active && live
        let w = max(0, width)
        let h = max(0, height)
        TimelineView(.animation(minimumInterval: nil, paused: !running)) { _ in
            if let cgImage = controller.renderFrame(
                name: name,
                width: w,
                height: h,
                scale: displayScale,
                fit: fit,
                playing: live,
                speed: speed,
                restart: restart,
                interactive: interactive,
                dark: scheme == .dark,
                reduceMotion: reduceMotion
            ) {
                SwiftUI.Image(decorative: cgImage, scale: max(1.0, displayScale))
                    .interpolation(.high)
                    .resizable()
                    .frame(width: w, height: h)
            } else {
                SwiftUI.Color.clear.frame(width: w, height: h)
            }
        }
        .frame(width: w, height: h)
        .contentShape(SwiftUI.Rectangle())
        .modifier(BernSvgGestures(interactive: interactive, width: w, height: h, controller: controller))
        .clipped()
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(label ?? "")
        .accessibilityHidden(label == nil)
        .onAppear { visible = true }
        .onDisappear { visible = false }
        .onChange(of: live) { _, nowLive in
            if !nowLive {
                controller.pause(
                    fit: fit,
                    speed: speed,
                    restart: restart,
                    interactive: interactive,
                    dark: scheme == .dark,
                    reduceMotion: reduceMotion
                )
            }
        }
    }
}

private struct BernSvgGestures: ViewModifier {
    let interactive: Bool
    let width: CGFloat
    let height: CGFloat
    let controller: BernSvgController

    func body(content: Content) -> some View {
        if !interactive {
            content
        } else {
            #if os(tvOS)
            content
                .focusable(true)
                .onTapGesture {
                    controller.pointer(kind: 1, x: width * 0.5, y: height * 0.5, width: width, height: height)
                    controller.pointer(kind: 0, x: width * 0.5, y: height * 0.5, width: width, height: height)
                }
            #elseif os(watchOS)
            content
                .onTapGesture(count: 2) {
                    controller.pointer(kind: 1, x: width * 0.5, y: height * 0.5, width: width, height: height)
                }
                .onTapGesture(count: 1) {
                    controller.pointer(kind: 0, x: width * 0.5, y: height * 0.5, width: width, height: height)
                }
            #else
            content
                .onTapGesture(count: 2) {
                    controller.pointer(kind: 1, x: width * 0.5, y: height * 0.5, width: width, height: height)
                }
                .onTapGesture(count: 1) {
                    controller.pointer(kind: 0, x: width * 0.5, y: height * 0.5, width: width, height: height)
                }
                .onContinuousHover { hover in
                    switch hover {
                    case .active(let pt):
                        controller.pointer(kind: 2, x: pt.x, y: pt.y, width: width, height: height)
                    case .ended:
                        controller.pointer(kind: 3, x: 0, y: 0, width: width, height: height)
                    }
                }
            #endif
        }
    }
}
