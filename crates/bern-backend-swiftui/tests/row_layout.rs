//! Lay out `BernRow` in a hosting view, without an application window.
#[test]
#[cfg(target_os = "macos")]
fn a_spacer_takes_no_room_from_the_texts_of_a_narrow_row() {
    use std::{path::Path, process::Command};
    let style = include_str!("../templates/BernStyle.swift");
    let start = style.find("struct BernRowSpacer:").unwrap();
    let end = style.find("struct BernFlow:").unwrap();
    let output = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bern-test/row-layout");
    std::fs::create_dir_all(&output).unwrap();
    let source = format!(
        "import AppKit\nimport SwiftUI\n{}\n{}",
        &style[start..end],
        r#"
nonisolated(unsafe) var ideal: [String: CGFloat] = [:]
nonisolated(unsafe) var placed: [String: CGFloat] = [:]

/// Notes the width a text wants and the width it is given.
struct Measured: Layout {
    let name: String
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        ideal[name] = subviews[0].sizeThatFits(.unspecified).width
        return subviews[0].sizeThatFits(proposal)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        placed[name] = bounds.width
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

func text(_ name: String, size: CGFloat, weight: Font.Weight) -> some View {
    Measured(name: name) { Text(verbatim: name).font(.system(size: size, weight: weight)).lineLimit(1) }
}

/// A spacer as tvOS measures `Spacer()`: at least 60 points.
func spacer() -> some View {
    Spacer(minLength: 60).layoutValue(key: BernRowSpacer.self, value: true)
}

/// A day's heading in its 86-point column: a 16-point inset, then the day
/// and its count, each a row that ends in a spacer.
struct Heading: View {
    var body: some View {
        BernRow(alignment: .center, spacing: 0) {
            Color.clear.frame(width: 16, height: 39)
            VStack(alignment: .leading, spacing: 0) {
                BernRow(alignment: .center, spacing: 0) {
                    text("Mon", size: 22, weight: .bold)
                    spacer()
                }
                .frame(width: nil, height: 28, alignment: .leading)
                BernRow(alignment: .center, spacing: 3) {
                    text("Today", size: 13.5, weight: .medium)
                    text("· 3", size: 13.5, weight: .medium)
                    spacer()
                }
                .frame(width: nil, height: 18, alignment: .leading)
            }
        }
        .frame(width: 86, alignment: .topLeading)
    }
}

@main struct RowLayoutTest {
    @MainActor static func main() {
        let view = NSHostingView(rootView: Heading())
        view.frame = CGRect(x: 0, y: 0, width: 86, height: 80)
        view.layoutSubtreeIfNeeded()
        for name in ["Mon", "Today", "· 3"] {
            guard let wanted = ideal[name], let given = placed[name] else {
                fatalError("\(name) was not laid out")
            }
            precondition(wanted > 0 && wanted < 50, "\(name) wants \(wanted)")
            precondition(given >= wanted - 0.5, "\(name) wants \(wanted) but is given \(given)")
        }
    }
}
"#
    );
    let file = output.join("main.swift");
    let executable = output.join("row-layout");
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

#[test]
#[cfg(target_os = "macos")]
fn a_divider_fills_its_row_height_without_stretching_an_unsized_row_to_its_parent() {
    use std::{path::Path, process::Command};
    let style = include_str!("../templates/BernStyle.swift");
    let start = style.find("struct BernRowSpacer:").unwrap();
    let end = style.find("struct BernFlow:").unwrap();
    let output =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bern-test/row-divider-layout");
    std::fs::create_dir_all(&output).unwrap();
    let source = format!(
        "import AppKit\nimport SwiftUI\n{}\n{}",
        &style[start..end],
        r#"
nonisolated(unsafe) var heights: [String: CGFloat] = [:]

struct TrackHeight: Layout {
    let name: String
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        subviews[0].sizeThatFits(proposal)
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        heights[name] = bounds.height
        subviews[0].place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

func rowDivider(_ name: String) -> some View {
    TrackHeight(name: name) {
        SwiftUI.HStack(spacing: 0) {
            SwiftUI.Divider()
        }
    }
    .layoutValue(key: BernRowDivider.self, value: true)
}

struct FloatingStrip: View {
    var body: some View {
        ZStack(alignment: .top) {
            Color.clear.frame(width: 400, height: 360)
            VStack(spacing: 6) {
                TrackHeight(name: "strip") {
                    BernRow(alignment: .center, spacing: 6) {
                        Color.gray.frame(width: 48, height: 24)
                        rowDivider("strip-divider")
                        Color.gray.frame(width: 48, height: 24)
                    }
                    .padding(.vertical, 5)
                }
            }
            .padding(8)
        }
        .frame(width: 400, height: 360)
    }
}

struct SplitColumns: View {
    var body: some View {
        TrackHeight(name: "split") {
            BernRow(alignment: .top, spacing: 0) {
                Color.clear.frame(width: 80, height: 260)
                rowDivider("split-divider")
                Color.clear.frame(width: 120, height: 260)
            }
        }
        .frame(width: 240, height: 260)
    }
}

struct DividerOnly: View {
    var body: some View {
        BernRow(alignment: .center, spacing: 0) {
            rowDivider("solo-divider")
        }
        .frame(width: 20, height: 20)
    }
}

struct FixedHeightRow: View {
    var body: some View {
        TrackHeight(name: "fixed-row") {
            BernRow(alignment: .center, spacing: 6, fillsHeight: true) {
                Color.gray.frame(width: 40, height: 16)
                rowDivider("fixed-divider")
                Color.gray.frame(width: 40, height: 16)
            }
        }
        .frame(width: nil, height: 34, alignment: .leading)
    }
}

@main struct RowDividerLayoutTest {
    @MainActor static func main() {
        let strip = NSHostingView(rootView: FloatingStrip())
        strip.frame = CGRect(x: 0, y: 0, width: 400, height: 360)
        strip.layoutSubtreeIfNeeded()
        let stripH = heights["strip"] ?? -1
        let stripDivH = heights["strip-divider"] ?? -1
        precondition(abs(stripH - 34) < 1.0, "expected strip height ~34, got \(stripH)")
        precondition(abs(stripDivH - 24) < 1.0, "expected strip divider height ~24, got \(stripDivH)")

        let split = NSHostingView(rootView: SplitColumns())
        split.frame = CGRect(x: 0, y: 0, width: 240, height: 260)
        split.layoutSubtreeIfNeeded()
        let splitH = heights["split"] ?? -1
        let splitDivH = heights["split-divider"] ?? -1
        precondition(abs(splitH - 260) < 1.0, "expected split height ~260, got \(splitH)")
        precondition(abs(splitDivH - 260) < 1.0, "expected split divider height ~260, got \(splitDivH)")

        let solo = NSHostingView(rootView: DividerOnly())
        solo.frame = CGRect(x: 0, y: 0, width: 20, height: 20)
        solo.layoutSubtreeIfNeeded()
        let soloDivH = heights["solo-divider"] ?? -1
        precondition(abs(soloDivH - 20) < 1.0, "expected solo divider height ~20, got \(soloDivH)")

        let fixed = NSHostingView(rootView: FixedHeightRow())
        fixed.frame = CGRect(x: 0, y: 0, width: 160, height: 34)
        fixed.layoutSubtreeIfNeeded()
        let fixedRowH = heights["fixed-row"] ?? -1
        let fixedDivH = heights["fixed-divider"] ?? -1
        precondition(abs(fixedRowH - 34) < 1.0, "expected fixed row height ~34, got \(fixedRowH)")
        precondition(abs(fixedDivH - 34) < 1.0, "expected fixed row divider height ~34, got \(fixedDivH)")
    }
}
"#
    );
    let file = output.join("main.swift");
    let executable = output.join("row-divider-layout");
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
