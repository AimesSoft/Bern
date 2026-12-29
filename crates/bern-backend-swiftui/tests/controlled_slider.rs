//! Keep the original gesture callbacks alive across engine snapshots, just as
//! a native slider can do from mouse-down until mouse-up.
#[cfg(target_os = "macos")]
#[test]
fn controlled_sliders_settle_on_the_latest_engine_value() {
    use std::{fs, process::Command};
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"));
    let root = target.join("bern-test/controlled-slider");
    fs::create_dir_all(&root).unwrap();
    let template = include_str!("../templates/BernRuntime.swift");
    let start = template.find("struct BernSliderInteraction<").unwrap();
    let end = template
        .find("#if os(macOS) || os(iOS)\nstruct BernControlledColorPicker")
        .unwrap();
    // Observe the real bindings without changing the gesture or update logic.
    let runtime = template[start..end].replace(
        ".bernAccentTint()",
        ".onAppear { Gesture.capture(previewBinding, edit) }",
    );
    let prelude = r#"
import AppKit
import SwiftUI

extension EnvironmentValues {
    var bernInForm: Bool { false }
    var bernAccent: Color? { nil }
}
struct BernIcon: View {
    let name: String
    var body: some View { EmptyView() }
}
@MainActor enum Gesture {
    static var thumb: Binding<Double>!
    static var edit: ((Bool) -> Void)!
    static func capture(_ binding: Binding<Double>, _ action: @escaping (Bool) -> Void) {
        thumb = binding
        edit = action
    }
}
"#;
    let test = r#"
@MainActor final class Model: ObservableObject {
    @Published var value = 0.25
    var commits: [Double] = []
    func commit(_ next: Double) { commits.append(next) }
}
struct Probe: View {
    @ObservedObject var model: Model
    let vertical: Bool
    var body: some View {
        if vertical {
            BernControlledVerticalSlider(value: model.value, minimum: 0, maximum: 1, step: nil,
                label: "", labelHidden: true, continuous: true, minimumIcon: nil,
                maximumIcon: nil, commit: model.commit)
        } else {
            BernControlledSlider(value: model.value, minimum: 0, maximum: 1, step: nil,
                label: "", labelHidden: true, continuous: true, commit: model.commit)
        }
    }
}

@main struct SliderTest {
    @MainActor static func main() {
        NSApplication.shared.setActivationPolicy(.prohibited)
        for vertical in [false, true] {
            let model = Model()
            let window = NSWindow(contentRect: NSRect(x: -10000, y: -10000, width: 180, height: 180),
                styleMask: [.borderless], backing: .buffered, defer: false)
            window.isReleasedWhenClosed = false
            window.contentView = NSHostingView(rootView: Probe(model: model, vertical: vertical))
            window.orderBack(nil)
            func tick(_ seconds: Double = 0.08) {
                RunLoop.main.run(until: Date(timeIntervalSinceNow: seconds))
            }
            tick(0.2)
            let edit = Gesture.edit!
            let thumb = Gesture.thumb!
            precondition(thumb.wrappedValue == 0.25)
            // The final acknowledgement arrives before the pointer is released.
            edit(true)
            thumb.wrappedValue = 0.75
            tick()
            model.value = 0.75
            tick()
            edit(false)
            tick(0.55)
            precondition(thumb.wrappedValue == 0.75, "release restored the drag-start snapshot")
            // An adjusted value arrives while waiting for a reply. It must not
            // interrupt the gesture, nor be lost when the wait expires.
            edit(true)
            thumb.wrappedValue = 1
            tick()
            edit(false)
            model.value = 0.875
            tick()
            precondition(thumb.wrappedValue == 1)
            tick(0.55)
            precondition(thumb.wrappedValue == 0.875, "adjusted engine value was lost")
            precondition(model.commits == [0.75, 1], "engine updates must not resubmit")
            Gesture.thumb = nil
            Gesture.edit = nil
            window.close()
        }
    }
}
"#;
    let source = root.join("Slider.swift");
    let binary = root.join("slider-test");
    fs::write(&source, format!("{prelude}\n{runtime}\n{test}")).unwrap();
    let build = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library"])
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(binary).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
}
