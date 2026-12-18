//! Exercise the actual AppKit coordinator across separate native containers.
//! No application engine or screenshot permissions are needed.
#[cfg(target_os = "macos")]
#[test]
fn image_heroes_cross_columns_reverse_and_respect_reduced_motion() {
    use std::{fs, process::Command};
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bern-test/image-hero");
    fs::create_dir_all(&root).unwrap();
    let runtime = include_str!("../templates/BernAppKit.swift")
        .split("// MARK: - Window-level image heroes")
        .nth(1)
        .unwrap();
    let prelude = r#"
import AppKit
import SwiftUI
struct BernMotion { let period: Double; let damping: Double }
let bernMotionScale: Double = 1
let bernForcedReduceMotion = false
@propertyWrapper struct BernReducedMotion: DynamicProperty { var wrappedValue: Bool { false } }
enum BernImageFit { case contain, cover, fill }
enum BernImage {
    struct Picture { let image: CGImage; let orientation: SwiftUI.Image.Orientation; let ratio: CGFloat }
}
"#;
    let tests = r#"
@main struct HeroTest {
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)
        let window = NSWindow(contentRect: NSRect(x: -10000, y: -10000, width: 800, height: 600),
            styleMask: [.titled], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.orderBack(nil)
        let root = window.contentView!
        let left = NSView(frame: NSRect(x: 0, y: 0, width: 220, height: 600))
        let right = NSView(frame: NSRect(x: 220, y: 0, width: 580, height: 600))
        root.addSubview(left); root.addSubview(right)
        let bitmap = CGContext(data: nil, width: 16, height: 9, bitsPerComponent: 8, bytesPerRow: 64,
            space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        bitmap.setFillColor(NSColor.red.cgColor); bitmap.fill(CGRect(x: 0, y: 0, width: 16, height: 9))
        let picture = BernImage.Picture(image: bitmap.makeImage()!, orientation: .up, ratio: 16.0 / 9.0)
        func anchor(_ parent: NSView, _ frame: CGRect, key: String = "frame", reduced: Bool = false) -> BernPictureHeroAnchor {
            let view = BernPictureHeroAnchor(frame: frame)
            view.key = key; view.picture = picture; view.reduced = reduced
            parent.addSubview(view)
            return view
        }
        func spin(_ seconds: Double) { RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds)) }
        func waitUntil(timeout: Double = 0.5, _ condition: () -> Bool) {
            let deadline = Date(timeIntervalSinceNow: timeout)
            while !condition() && Date() < deadline {
                RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.01))
            }
        }
        func ghosts() -> [BernHeroFlightView] {
            (root.superview?.subviews.compactMap { $0 as? BernHeroOverlay }.flatMap { $0.subviews } ?? [])
                .compactMap { $0 as? BernHeroFlightView }
        }
        var sourceHidden = false, destinationHidden = false
        let source = anchor(left, CGRect(x: 10, y: 30, width: 200, height: 112.5))
        source.visibility = { sourceHidden = $0 }
        spin(0.05)
        precondition(ghosts().isEmpty, "initial mount must not fly")
        let destination = anchor(right, CGRect(x: 20, y: 160, width: 540, height: 303.75))
        destination.visibility = { destinationHidden = $0 }
        waitUntil { ghosts().count == 1 && ghosts()[0].frame.width > 200 }
        precondition(ghosts().count == 1 && sourceHidden && destinationHidden, "one flight above both columns")
        let halfway = ghosts()[0].frame
        precondition(halfway.width > 200 && halfway.width < 540, "must interpolate geometry (got width=\(halfway.width))")
        destination.removeFromSuperview()
        let restored = anchor(left, CGRect(x: 10, y: 30, width: 200, height: 112.5))
        spin(0.04)
        precondition(ghosts().count == 1, "reverse replaces the running flight")
        precondition(ghosts()[0].frame.width < halfway.width + 50, "reverse starts near the current pixels")
        spin(1.3)
        precondition(ghosts().isEmpty && !sourceHidden && !destinationHidden, "settling restores originals and removes overlays")
        restored.removeFromSuperview()
        let reduced = anchor(right, CGRect(x: 20, y: 160, width: 540, height: 303.75), reduced: true)
        spin(0.08)
        precondition(ghosts().isEmpty && !sourceHidden, "reduced motion skips geometry animation")
        reduced.removeFromSuperview()
        let closing = anchor(right, CGRect(x: 20, y: 160, width: 540, height: 303.75))
        spin(0.08)
        closing.removeFromSuperview()
        spin(0.08)
        precondition(ghosts().isEmpty && !sourceHidden, "removing the destination cancels and cleans up")
        let overlayCard = anchor(right, CGRect(x: 20, y: 160, width: 540, height: 303.75))
        var overlayHidden = false
        overlayCard.visibility = { overlayHidden = $0 }
        spin(1.3)
        overlayCard.exiting = true
        overlayCard.detach()
        spin(0.08)
        precondition(ghosts().count == 1 && sourceHidden && overlayHidden, "exiting overlay hero flies back to underlying source")
        spin(1.3)
        precondition(ghosts().isEmpty && !sourceHidden, "reverse overlay flight settles cleanly")
        overlayCard.removeFromSuperview()
        // Collapsing a split view moves the underlying column while inert; both
        // opening and closing flights must use the visible pre-cover coordinates.
        let detailCard = anchor(right, CGRect(x: 40, y: 80, width: 120, height: 160), key: "split_card")
        spin(0.05)
        detailCard.inert = true
        let originalRight = right.frame
        right.frame = CGRect(x: 0, y: 0, width: 800, height: 600)
        spin(0.02)
        let collapsedOpen = anchor(right, CGRect(x: 300, y: 120, width: 220, height: 300), key: "split_card")
        spin(0.03)
        precondition(ghosts().count == 1, "opening while inert starts a flight")
        precondition(abs(ghosts()[0].frame.minX - 260) < 40, "opening flight starts near the pre-collapse column (x=260), not at x=40")
        spin(1.3)
        collapsedOpen.exiting = true
        collapsedOpen.detach()
        right.frame = originalRight
        detailCard.inert = false
        spin(0.04)
        precondition(ghosts().count == 1, "closing while uncovering starts a reverse flight")
        precondition(abs(ghosts()[0].frame.minX - 300) < 40, "closing flight starts at the open card, not jumped left")
        spin(1.3)
        precondition(ghosts().isEmpty, "reverse flight after split expansion settles cleanly")
        collapsedOpen.removeFromSuperview()
        detailCard.removeFromSuperview()
        // Other elements fly what the window draws where they are.
        let tile = NSView(frame: CGRect(x: 0, y: 0, width: 220, height: 600))
        tile.wantsLayer = true; tile.layer?.backgroundColor = NSColor.blue.cgColor
        left.addSubview(tile, positioned: .below, relativeTo: nil)
        func viewAnchor(_ parent: NSView, _ frame: CGRect) -> BernPictureHeroAnchor {
            let view = BernPictureHeroAnchor(frame: frame)
            view.key = "window"; view.capturesView = true
            parent.addSubview(view)
            return view
        }
        var previewHidden = false, shellHidden = false
        let preview = viewAnchor(left, CGRect(x: 10, y: 30, width: 150, height: 94))
        preview.visibility = { previewHidden = $0 }
        spin(0.05)
        precondition(ghosts().isEmpty, "a view's first mount must not fly")
        let shell = viewAnchor(right, CGRect(x: 0, y: 0, width: 580, height: 600))
        shell.visibility = { shellHidden = $0 }
        waitUntil { ghosts().count == 1 && ghosts()[0].frame.width > 150 }
        precondition(ghosts().count == 1 && previewHidden && shellHidden, "a view flies as a picture of the window")
        precondition(ghosts()[0].frame.width > 150 && ghosts()[0].frame.width < 580, "the picture grows (got width=\(ghosts()[0].frame.width))")
        spin(1.3)
        precondition(ghosts().isEmpty && !previewHidden && !shellHidden, "the view flight settles")
        window.close()
        print("image hero lifecycle passed")
    }
}
"#;
    let source = root.join("ImageHero.swift");
    let binary = root.join("image-hero-test");
    fs::write(&source, format!("{prelude}\n{runtime}\n{tests}")).unwrap();
    let result = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = Command::new(&binary).output().unwrap();
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}
