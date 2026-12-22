//! Exercise the scroll tracker without launching an application window.
#[test]
#[cfg(target_os = "macos")]
fn scroll_tracking_batches_geometry_and_ignores_unrelated_keys() {
    use std::{path::Path, process::Command};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let style = include_str!("../templates/BernStyle.swift");
    let start = style
        .find("@MainActor\n@Observable\nfinal class BernScrollItems")
        .unwrap();
    let end = style[start..]
        .find("\nprivate struct BernScrollItemsKey")
        .unwrap()
        + start;
    let output = root.join("../../target/bern-test/scroll-tracking");
    std::fs::create_dir_all(&output).unwrap();
    let source = format!(
        "import SwiftUI\nstruct BernMotion {{}}\n{}\n{}",
        &style[start..end],
        r#"
@main struct ScrollTrackingTest {
    // Wait for the tracker to publish, even when the main actor is busy.
    @MainActor static func waitUntil(
        _ ready: @MainActor () -> Bool, line: UInt = #line
    ) async throws {
        let deadline = ContinuousClock.now + .seconds(3)
        while !ready() {
            precondition(ContinuousClock.now < deadline, "scroll tracker timed out", line: line)
            try await Task.sleep(for: .milliseconds(5))
        }
    }

    @MainActor static func main() async throws {
        let items = BernScrollItems(keyType: Int64.self)
        items.viewport = CGSize(width: 100, height: 100)
        let first = AnyHashable(Int64(1)), second = AnyHashable(Int64(2))
        let near = CGRect(x: 40, y: 40, width: 20, height: 20)
        let far = CGRect(x: 40, y: 150, width: 20, height: 20)
        items.report(first, near)
        items.report(second, far)
        try await waitUntil { items.nearest == first }

        // An alphabet index next to the cards is not a numeric scroll target.
        items.report(AnyHashable("A"), near)
        items.report(first, far)
        items.report(second, near)
        precondition(items.nearest == first, "do not publish a half-measured layout")
        try await waitUntil { items.nearest == second }
        items.remove(second)
        try await waitUntil { items.nearest == first }

        // Initial positioning stays quiet, deliberate navigation nudges,
        // and taking over the scroll cancels a pending arrival.
        items.expect(first, nudge: false)
        try await waitUntil { items.stops >= 1 }
        precondition(items.stops == 1 && items.arrivals == 0)
        items.expect(first)
        items.report(first, near)
        try await waitUntil { items.stops >= 2 }
        precondition(items.arrived == first && items.arrivals == 1)
        items.expect(second)
        items.cancelArrival()
        try await Task.sleep(for: .milliseconds(180))
        precondition(items.stops == 2 && items.arrivals == 1)

        // Rapid followed position writes never race with `.onChange`, and
        // coalesced intermediate keys are pruned once a later key is consumed.
        let third = AnyHashable(Int64(3))
        items.recordFollowed(first)
        items.recordFollowed(second)
        items.recordFollowed(third)
        precondition(items.consumeFollowed(first))
        precondition(items.consumeFollowed(second))
        precondition(items.consumeFollowed(third))
        precondition(!items.consumeFollowed(first))

        items.recordFollowed(first)
        items.recordFollowed(second)
        items.recordFollowed(third)
        precondition(items.consumeFollowed(third))
        precondition(!items.consumeFollowed(first), "coalesced earlier key must be pruned")
        precondition(!items.consumeFollowed(second), "coalesced earlier key must be pruned")

        items.recordFollowed(first)
        items.clearFollowed()
        precondition(!items.consumeFollowed(first))

        // Clearing the programmatic target cancels pending arrival and notifies the hook.
        var clearedCount = 0
        items.onClearTarget = { clearedCount += 1 }
        items.expect(second)
        items.clearTarget()
        precondition(clearedCount == 1)
        try await Task.sleep(for: .milliseconds(180))
        precondition(items.stops == 2 && items.arrivals == 1)

        items.remove(first)
        try await waitUntil { items.nearest == nil }
    }
}
"#,
    );
    let file = output.join("main.swift");
    let executable = output.join("scroll-tracking");
    std::fs::write(&file, source).unwrap();
    let result = Command::new("xcrun")
        .args(["swiftc", "-swift-version", "6", "-parse-as-library"])
        .arg(&file)
        .arg("-o")
        .arg(&executable)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result = Command::new(executable).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
