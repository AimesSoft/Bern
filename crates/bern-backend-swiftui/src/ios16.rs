//! The iOS 16 front end of the `swiftui + ios` target.
//!
//! As WinUI 3 and the system XAML are two front ends over one source on
//! Windows, the SwiftUI an iOS app is written in serves two front ends: the
//! one every other Apple target uses, from iOS 17, and this one. What SwiftUI
//! gained in iOS 17 is rewritten here, once the Swift is generated, to what
//! iOS 16 has, so nothing changes for the front end of iOS 17 and later.
//! `BernCompat16.swift` holds the stand-ins the rewritten source calls.
//!
//! Observation is the largest part: from iOS 17 SwiftUI notices by itself
//! what a view reads. Here a class observed through a view's environment or
//! state becomes an `ObservableObject`, and the classes any view may read
//! without saying so, such as the language and the theme, change rarely
//! enough that every view follows one signal.

/// Earliest system of this front end.
pub const MINIMUM: &str = "16.0";

/// The file of stand-ins, compiled with the rewritten sources.
pub const COMPAT: &str = include_str!("../templates/BernCompat16.swift");

/// The executable's choice of front end, in an app of both.
pub const LAUNCH: &str = include_str!("../templates/BernLaunch16.swift");

/// The way into the front end of iOS 17 and later as a framework.
pub const ENTRY: &str = include_str!("../templates/BernEntry17.swift");

/// Classes any view may read without declaring it. A change to one draws
/// every view again, so they are classes that seldom change.
const SHARED: &[&str] = &[
    "BernLanguage",
    "BernKeyboard",
    "BernHost",
    "BernHostPlatform",
    "BernWindowPlatform",
    "BernThemeState",
    "BernRemoteShortcuts",
];

/// Classes a view keeps in its state, and follows from there.
const KEPT: &[&str] = &[
    "BernScrollItems",
    "BernCover",
    "BernPointer",
    "BernPaletteState",
    "BernSvgController",
];

/// Singletons followed by the views that read what changes in them: the
/// class, the property that follows it, and those reads.
const FOLLOWED: &[(&str, &str, &[&str])] = &[
    (
        "BernMedia",
        "bernMediaFollowed",
        &[
            "BernMedia.shared.players",
            "BernMedia.shared.kernel",
            "= BernMedia.shared\n",
        ],
    ),
    (
        "BernPictures",
        "bernPicturesFollowed",
        &["BernPictures.shared.average("],
    ),
];

/// Calls of iOS 17 and their iOS 16 form, as they stand in the source.
const CALLS: &[(&str, &str)] = &[
    (".onChange(of:", ".bernOnChange(of:"),
    (".onKeyPress(", ".bernOnKeyPress("),
    (".focusable()", ""),
    (".focusable(recording)", ""),
    (".focusEffectDisabled()", ""),
    (".scrollClipDisabled()", ""),
    (".scrollTargetLayout()", ""),
    (".allowedDynamicRange(.high)", ""),
    ("control.updateTraitsIfNeeded()", ""),
    (
        ".buttonStyle(.bordered).buttonBorderShape(.circle)",
        ".buttonStyle(BernCircleButton16())",
    ),
    (".fill.tertiary", "Color(uiColor: .tertiarySystemFill)"),
    (".safeAreaPadding(", ".bernSafeAreaPadding("),
    (
        ".presentationCompactAdaptation(.popover)",
        ".bernCompactPopover()",
    ),
    ("presentationBackground {", "bernPresentationBackground {"),
    (".scrollTargetBehavior(", ".bernScrollTargetBehavior("),
    ("contentMargins(", "bernContentMargins("),
    ("self.listSectionSpacing(", "self.bernListSectionSpacing("),
    (
        "content.toolbar(removing: covered ? .sidebarToggle : nil)",
        "content",
    ),
    (
        ".animation(.easeInOut(duration: 0.18)) { $0.opacity(at == nil ? 0 : 1) }",
        ".opacity(at == nil ? 0 : 1).animation(.easeInOut(duration: 0.18), value: at == nil)",
    ),
    (
        "withAnimation(.easeOut(duration: 0.08)) { scale = 1.06 } completion: {",
        "bernWithAnimation(.easeOut(duration: 0.08)) { scale = 1.06 } completion: {",
    ),
    (
        "content.scrollTransition(.interactive.threshold(.centered))",
        "content.bernScrollTransition",
    ),
    ("content.visualEffect {", "content.bernVisualEffect {"),
    ("MagnifyGesture()", "MagnificationGesture()"),
    ("gesture.magnification", "gesture"),
    (
        ".scrollPosition(id: $target, anchor: anchor)",
        ".bernScrollPosition16(id: $target, anchor: anchor)",
    ),
    (
        "withAnimation(animation) { target = wanted }",
        "bernScrollAnimation16 = animation; withAnimation(animation) { target = wanted }",
    ),
    (
        "@Environment(\\.dismissWindow) private var dismissWindow",
        "private let dismissWindow = DismissWindowAction()",
    ),
    (
        "@State private var query: BernQuery<Data>",
        "@StateObject private var query: BernQuery<Data>",
    ),
    (
        "_query = State(initialValue: query)",
        "_query = StateObject(wrappedValue: query)",
    ),
    (".inspector(isPresented:", ".bernInspector(isPresented:"),
    // The largest size of control iOS 16 has.
    (
        "case .extraLarge: return .extraLarge",
        "case .extraLarge: return .large",
    ),
    // Pointer changes belong to the light, not the whole window's environment.
    (
        "@Bindable var pointer: BernPointer",
        "@ObservedObject var pointer: BernPointer",
    ),
];

/// Scene and window settings iOS 16 has no form of, dropped with their line.
const DROPPED: &[&str] = &[
    ".defaultSize(",
    ".windowResizability(",
    ".inspectorColumnWidth(",
];

/// The modifiers that open a scroll view at a point of what it scrolls, as the
/// generator writes them.
const SCROLL_ANCHOR: &str = ".defaultScrollAnchor(";
const BERN_OPEN_AT: &str = ".bernOpenAt(";

/// The scroll view such a modifier applies to, as the generator opens it.
const SCROLL_VIEW: &str = "SwiftUI.ScrollView(";

/// The generated application without its entry point, which an app of both
/// front ends has elsewhere.
pub fn without_entry(source: &str) -> String {
    source.replace(
        "@main\nstruct BernApplication: App",
        "struct BernApplication: App",
    )
}

/// `Info.plist` of a framework of the bundle.
pub fn framework_plist(name: &str, identifier: &str, minimum: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key>
    <string>{name}</string>
    <key>CFBundleIdentifier</key>
    <string>{identifier}</string>
    <key>CFBundleName</key>
    <string>{name}</string>
    <key>CFBundlePackageType</key>
    <string>FMWK</string>
    <key>CFBundleShortVersionString</key>
    <string>1.0</string>
    <key>CFBundleVersion</key>
    <string>1</string>
    <key>CFBundleSupportedPlatforms</key>
    <array>
        <string>iPhoneSimulator</string>
    </array>
    <key>MinimumOSVersion</key>
    <string>{minimum}</string>
</dict>
</plist>
"#
    )
}

/// The source of the iOS 16 front end from the source of the other.
pub fn rewrite(source: &str) -> String {
    let engine_fields = extract_engine_fields(source);
    let has_engine = !engine_fields.is_empty() || source.contains("final class BernEngine");
    rewrite_with_engine_fields(source, &engine_fields, has_engine)
}

/// Extract the `(index, prop_name)` field list and engine presence across a
/// collection of split Swift source files so every file can be rewritten with
/// full knowledge of `BernEngine`.
pub fn engine_fields_from_sources<'a>(
    sources: impl IntoIterator<Item = &'a str>,
) -> (Vec<(usize, String)>, bool) {
    let mut fields = Vec::new();
    let mut has_engine = false;
    for source in sources {
        if source.contains("final class BernEngine") {
            has_engine = true;
            let extracted = extract_engine_fields(source);
            if !extracted.is_empty() {
                fields = extracted;
            }
        }
    }
    (fields, has_engine)
}

/// Rewrite one Swift source file for the iOS 16 front end using `engine_fields`
/// and `has_engine` previously discovered from the module's `BernEngine` file.
pub fn rewrite_with_engine_fields(
    source: &str,
    engine_fields: &[(usize, String)],
    has_engine: bool,
) -> String {
    let mut text = source.to_string();
    for (call, replacement) in CALLS {
        text = text.replace(call, replacement);
    }
    let text = named_spaces(&text);
    let local_fields = if engine_fields.is_empty() {
        extract_engine_fields(&text)
    } else {
        Vec::new()
    };
    let effective_fields = if engine_fields.is_empty() {
        local_fields.as_slice()
    } else {
        engine_fields
    };
    let effective_has_engine =
        has_engine || !effective_fields.is_empty() || text.contains("final class BernEngine");
    let lines: Vec<String> = text
        .lines()
        .filter(|line| {
            !DROPPED
                .iter()
                .any(|drop| line.trim_start().starts_with(drop))
        })
        .map(|line| environment(line, effective_has_engine))
        .collect();
    let mut out = views(&classes(scroll_anchors(lines)), effective_fields).join("\n");
    out.push('\n');
    out
}

/// Extract `(index, prop_name)` pairs from `BernEngine.bernApply`.
pub fn extract_engine_fields(source: &str) -> Vec<(usize, String)> {
    let mut in_engine = false;
    let mut depth = 0i32;
    let mut fields = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if !in_engine && trimmed.starts_with("final class BernEngine") {
            in_engine = true;
            depth = braces(line);
            continue;
        }
        if in_engine {
            depth += braces(line);
            if let Some(rest) = trimmed.strip_prefix("case ")
                && let Some((idx_str, after)) = rest.split_once(": ")
                && let Ok(idx) = idx_str.trim().parse::<usize>()
                && let Some((prop, _)) = after.split_once(" = ")
            {
                fields.push((idx, prop.trim().to_string()));
            }
            if depth <= 0 {
                break;
            }
        }
    }
    fields
}

/// `coordinateSpace(.named(x))` as `coordinateSpace(name: x)`.
fn named_spaces(text: &str) -> String {
    const OPEN: &str = "coordinateSpace(.named(";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(OPEN) {
        let after = &rest[at + OPEN.len()..];
        let Some(end) = after.find("))") else { break };
        out.push_str(&rest[..at]);
        out.push_str("coordinateSpace(name: ");
        out.push_str(&after[..end]);
        out.push(')');
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    out
}

/// A scroll view that opens at a point of what it scrolls: here what it
/// scrolls opens it there, wrapped in `BernOpenAt16`, which finds the
/// platform scroll view around it. The modifier has no form outside.
fn scroll_anchors(mut lines: Vec<String>) -> Vec<String> {
    let mut index = 0;
    while index < lines.len() {
        let trimmed = lines[index].trim();
        let anchor = trimmed
            .strip_prefix(SCROLL_ANCHOR)
            .or_else(|| trimmed.strip_prefix(BERN_OPEN_AT))
            .and_then(|rest| rest.strip_suffix(')'))
            .map(str::to_string);
        if let Some(anchor) = anchor
            && let Some((open, close)) = scroll_view_of(&lines, index)
        {
            lines[open].push_str(&format!(" BernOpenAt16(anchor: {anchor}) {{"));
            lines[close] = lines[close].replacen('}', "} }", 1);
            lines.remove(index);
            continue;
        }
        index += 1;
    }
    lines
}

/// The lines that open and close the scroll view a modifier at line `at`
/// applies to, past the other modifiers in between.
fn scroll_view_of(lines: &[String], at: usize) -> Option<(usize, usize)> {
    let mut depth = 0;
    let mut close = None;
    for index in (0..at).rev() {
        let change = braces(&lines[index]);
        if close.is_none() && change < 0 {
            close = Some(index);
        }
        depth -= change;
        if depth < 0 {
            return None;
        }
        if let Some(end) = close
            && depth == 0
        {
            if lines[index].contains(SCROLL_VIEW) {
                return Some((index, end));
            }
            // A modifier of several lines; the scroll view comes before.
            if !lines[index].trim_start().starts_with('.') {
                return None;
            }
            close = None;
        }
    }
    None
}

/// Objects of a view's environment and state, as iOS 16 follows them.
fn environment(line: &str, has_engine: bool) -> String {
    let mut line = line.to_string();
    if let Some(at) = line.find("@Environment(")
        && let Some(end) = line[at..].find(".self)")
    {
        let class = &line[at + "@Environment(".len()..at + end];
        line = if line.trim_end().ends_with('?') {
            // No object of an environment is optional here; only the
            // window is read this way, and only as it stands.
            format!(
                "{}@Environment(\\.bernWindowContext16) private var window",
                &line[..at]
            )
        } else if has_engine && class == "BernEngine" {
            let (head, tail) = (&line[..at], &line[at + end + ".self)".len()..]);
            let var_name = tail
                .trim()
                .strip_prefix("private var ")
                .unwrap_or("bernEngine")
                .trim();
            format!("{head}private var {var_name}: BernEngine {{ BernEngine.shared }}")
        } else {
            let (head, tail) = (&line[..at], &line[at + end + ".self)".len()..]);
            format!("{head}@BernObject({class}.self){tail}")
        };
    }
    for class in KEPT {
        let kept = format!(" = {class}(");
        if line.trim_start().starts_with("@State ") && line.contains(&kept) {
            line = line.replacen("@State ", "@StateObject ", 1);
        }
    }
    line
}

/// Each `@Observable` class as one iOS 16 can follow.
fn classes(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut pending = false;
    // Inside a class: the attribute for its observed properties (empty for
    // `BernEngine`, which signals per field) and how deep its braces go.
    let mut class: Option<(&str, i32, bool)> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.contains("@Observable") {
            pending = true;
            let rest = line.replace("@Observable", "");
            let rest = rest.trim_end();
            if rest.trim().is_empty() {
                continue;
            }
            if !rest.contains("final class") {
                out.push(rest.to_string());
                continue;
            }
            let is_engine = rest.contains("final class BernEngine");
            let (header, attribute) = observable_header(rest);
            pending = false;
            class = Some((
                if is_engine { "" } else { attribute },
                braces(&header),
                is_engine,
            ));
            out.push(header);
            continue;
        }
        if pending && trimmed.contains("final class") {
            pending = false;
            let is_engine = trimmed.contains("final class BernEngine");
            let (header, attribute) = observable_header(&line);
            class = Some((
                if is_engine { "" } else { attribute },
                braces(&header),
                is_engine,
            ));
            out.push(header);
            continue;
        }
        if let Some((attribute, depth, is_engine)) = class {
            let ignored = line.contains("@ObservationIgnored");
            let line = line.replace("@ObservationIgnored ", "");
            let next = depth + braces(&line);
            class = (next > 0).then_some((attribute, next, is_engine));
            if is_engine
                && line.trim_start().starts_with("func bernApply(")
                && line.trim_end().ends_with('{')
            {
                let defer = format!(
                    "{}    defer {{ BernEngineSignals16.send(Int(field)) }}",
                    &line[..line.len() - line.trim_start().len()]
                );
                out.push(line);
                out.push(defer);
            } else if depth == 1 && !ignored && !attribute.is_empty() && stored(line.trim()) {
                let indent = &line[..line.len() - line.trim_start().len()];
                out.push(format!("{indent}{attribute} {}", line.trim_start()));
            } else {
                out.push(line);
            }
            continue;
        }
        out.push(line.replace("@ObservationIgnored ", ""));
    }
    out
}

/// A class's header as iOS 16 has it, and the attribute of its properties.
fn observable_header(line: &str) -> (String, &'static str) {
    let at = line.find("final class ").unwrap_or(0) + "final class ".len();
    let name_end = line[at..]
        .find(|c: char| !c.is_alphanumeric() && c != '_')
        .map_or(line.len(), |end| at + end);
    if SHARED.contains(&&line[at..name_end]) {
        return (line.to_string(), "@BernSharedValue");
    }
    // The generics of the name come before its conformances.
    let mut after = name_end;
    if line[after..].starts_with('<') {
        let mut depth = 0;
        for (index, c) in line[after..].char_indices() {
            match c {
                '<' => depth += 1,
                '>' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                after += index + 1;
                break;
            }
        }
    }
    let header = if line[after..].starts_with(':') {
        format!(
            "{}: ObservableObject,{}",
            &line[..after],
            &line[after + 1..]
        )
    } else {
        format!("{}: ObservableObject{}", &line[..after], &line[after..])
    };
    (header, "@Published")
}

/// Whether a line declares a stored `var`.
fn stored(line: &str) -> bool {
    let mut line = line;
    for access in [
        "private(set) ",
        "fileprivate(set) ",
        "private ",
        "fileprivate ",
        "public ",
    ] {
        line = line.strip_prefix(access).unwrap_or(line);
    }
    let Some(line) = line.strip_prefix("var ") else {
        return false;
    };
    match (line.find(" = "), line.find('{')) {
        (Some(assign), Some(brace)) => assign < brace,
        (None, Some(_)) => false,
        _ => true,
    }
}

/// The braces a line opens less those it closes, outside strings and
/// comments.
fn braces(line: &str) -> i32 {
    let mut depth = 0;
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => {
                chars.next();
            }
            '"' => quoted = !quoted,
            '/' if !quoted && chars.peek() == Some(&'/') => break,
            '{' if !quoted => depth += 1,
            '}' if !quoted => depth -= 1,
            _ => {}
        }
    }
    depth
}

/// Whether a line opens a `View` or `ViewModifier`.
fn view_header(line: &str) -> bool {
    let mut line = line.trim();
    for access in ["private ", "fileprivate ", "public "] {
        line = line.strip_prefix(access).unwrap_or(line);
    }
    let Some(line) = line.strip_prefix("struct ") else {
        return false;
    };
    if !line.ends_with('{') {
        return false;
    }
    let mut depth = 0;
    let mut colon = None;
    for (index, c) in line.char_indices() {
        match c {
            '<' => depth += 1,
            '>' => depth -= 1,
            ':' if depth == 0 => {
                colon = Some(index);
                break;
            }
            _ => {}
        }
    }
    let Some(colon) = colon else { return false };
    let list = line[colon + 1..].trim_end_matches('{');
    let list = list.split(" where ").next().unwrap_or(list);
    list.split(',').any(|name| {
        matches!(
            name.trim(),
            "View" | "ViewModifier" | "SwiftUI.View" | "SwiftUI.ViewModifier"
        )
    })
}

fn reads_engine_prop(body: &str, prop: &str) -> bool {
    let needle = format!("bernEngine.{}", prop.trim_matches('`'));
    let escaped = format!("bernEngine.`{}`", prop.trim_matches('`'));
    for pat in [&needle, &escaped] {
        let mut rest = body;
        while let Some(at) = rest.find(pat.as_str()) {
            let after = &rest[at + pat.len()..];
            let next = after.chars().next();
            if !next.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '(') {
                return true;
            }
            rest = after;
        }
    }
    false
}

/// Has every view follow the shared signal, and what it names besides.
fn views(lines: &[String], engine_fields: &[(usize, String)]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    for (index, line) in lines.iter().enumerate() {
        out.push(line.clone());
        if !view_header(line) {
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        out.push(format!(
            "{indent}    @ObservedObject var bernShared = BernShared.shared"
        ));
        let mut depth = 0;
        let mut body = String::new();
        for line in &lines[index..] {
            body.push_str(line);
            body.push('\n');
            depth += braces(line);
            if depth == 0 {
                break;
            }
        }
        for (class, property, reads) in FOLLOWED {
            if reads.iter().any(|read| body.contains(read)) {
                out.push(format!(
                    "{indent}    @ObservedObject var {property} = {class}.shared"
                ));
            }
        }
        if !engine_fields.is_empty() {
            let watched: Vec<String> = engine_fields
                .iter()
                .filter(|(_, prop)| reads_engine_prop(&body, prop))
                .map(|(idx, _)| idx.to_string())
                .collect();
            if !watched.is_empty() {
                out.push(format!(
                    "{indent}    @StateObject private var bernEngineFields = BernFieldObserver16([{}])",
                    watched.join(", ")
                ));
            }
        }
    }
    // A view handed its window follows it.
    let mut view_depth = 0;
    let mut result = Vec::with_capacity(out.len());
    for line in out {
        if view_depth == 0 && view_header(&line) {
            view_depth = braces(&line);
            result.push(line);
            continue;
        }
        if view_depth > 0 {
            let before = view_depth;
            view_depth += braces(&line);
            if before == 1 && line.trim() == "let context: BernWindowContext" {
                result.push(line.replace("let context:", "@ObservedObject var context:"));
                continue;
            }
        }
        result.push(line);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_observed_class_is_an_observable_object() {
        let source = "@MainActor\n@Observable\nfinal class Draft: Session {\n    var text = \"\"\n    @ObservationIgnored var hidden = 0\n    var size: Int { 1 }\n    private(set) var count: Int\n}\n";
        let out = rewrite(source);
        assert!(!out.contains("@Observable"), "{out}");
        assert!(
            out.contains("final class Draft: ObservableObject, Session {"),
            "{out}"
        );
        assert!(out.contains("    @Published var text = \"\""), "{out}");
        assert!(
            out.contains("    @Published private(set) var count: Int"),
            "{out}"
        );
        assert!(out.contains("\n    var hidden = 0"), "{out}");
        assert!(out.contains("\n    var size: Int { 1 }"), "{out}");
    }

    #[test]
    fn a_generic_class_keeps_its_parameters() {
        let out =
            rewrite("@Observable\nfinal class BernQuery<Data: Codable> {\n    var phase = 0\n}\n");
        assert!(
            out.contains("final class BernQuery<Data: Codable>: ObservableObject {"),
            "{out}"
        );
    }

    #[test]
    fn a_class_any_view_reads_follows_the_shared_signal() {
        let out = rewrite("@Observable\nfinal class BernThemeState {\n    var accent: Int?\n}\n");
        assert!(out.contains("final class BernThemeState {"), "{out}");
        assert!(
            out.contains("    @BernSharedValue var accent: Int?"),
            "{out}"
        );
    }

    #[test]
    fn views_follow_the_shared_signal_and_what_they_read() {
        let source = "private struct Row<Content: View>: View {\n    let context: BernWindowContext\n    var body: some View { Text(BernPictures.shared.average(url)) }\n}\nstruct Plain<Content: View>: Equatable {\n}\n";
        let out = rewrite(source);
        assert!(
            out.contains("@ObservedObject var bernShared = BernShared.shared"),
            "{out}"
        );
        assert!(
            out.contains("@ObservedObject var bernPicturesFollowed"),
            "{out}"
        );
        assert!(
            out.contains("@ObservedObject var context: BernWindowContext"),
            "{out}"
        );
        assert_eq!(out.matches("bernShared").count(), 1, "{out}");
    }

    #[test]
    fn objects_of_the_environment_and_state_are_followed() {
        let out = rewrite(
            "    @Environment(BernEngine.self) private var engine\n    @Environment(BernWindowContext.self) private var window: BernWindowContext?\n    @State private var cover = BernCover()\n",
        );
        assert!(
            out.contains("@BernObject(BernEngine.self) private var engine"),
            "{out}"
        );
        assert!(
            out.contains("@Environment(\\.bernWindowContext16) private var window"),
            "{out}"
        );
        assert!(
            out.contains("@StateObject private var cover = BernCover()"),
            "{out}"
        );
    }

    #[test]
    fn engine_views_subscribe_only_to_the_fields_they_read() {
        let source = "@MainActor\n@Observable\nfinal class BernEngine {\n    static let shared = BernEngine()\n    private(set) var title: String = \"\"\n    private(set) var progress: Double = 0.0\n    func bernApply(_ field: UInt32, _ reader: inout BernReader) throws {\n        switch field {\n        case 0: title = try String(bern: &reader)\n        case 1: progress = try Double(bern: &reader)\n        default: break\n        }\n    }\n    func toggle() {}\n}\nstruct Header: View {\n    @Environment(BernEngine.self) private var bernEngine\n    var body: some View { Text(bernEngine.title) }\n}\nstruct ActionOnly: View {\n    @Environment(BernEngine.self) private var bernEngine\n    var body: some View { Button(\"Play\") { bernEngine.toggle() } }\n}\n";
        let out = rewrite(source);
        assert!(
            !out.contains("@Published private(set) var progress"),
            "engine fields must not share one ObservableObject publisher:\n{out}"
        );
        assert!(
            out.contains("defer { BernEngineSignals16.send(Int(field)) }"),
            "{out}"
        );
        assert!(
            out.contains("BernFieldObserver16([0])"),
            "Header should follow only field 0 (`title`):\n{out}"
        );
        assert_eq!(
            out.matches("BernFieldObserver16").count(),
            1,
            "ActionOnly reads no state field and should not subscribe:\n{out}"
        );
    }

    #[test]
    fn what_a_scroll_view_scrolls_opens_it_at_its_anchor() {
        let source = "        SwiftUI.ScrollView(.vertical) {\n            SwiftUI.Group {\n                Text(\"a\")\n            }\n            .coordinateSpace(.named(bernScrollContentSpace))\n        }\n        .bernScrollTopRoom()\n        .bernScrollPosition($at, anchor: .top, motion: .init { x })\n        .defaultScrollAnchor(UnitPoint(x: 0, y: 0.3))\n        .toolbar {\n        }\n";
        let out = rewrite(source);
        assert!(!out.contains("defaultScrollAnchor"), "{out}");

        let wrapped = "SwiftUI.ScrollView(.vertical) {\n    Text(\"a\")\n}\n.bernOpenAt(UnitPoint(x: 0, y: 1.0))\n";
        let out_wrapped = rewrite(wrapped);
        assert!(
            out_wrapped.contains(
                "SwiftUI.ScrollView(.vertical) { BernOpenAt16(anchor: UnitPoint(x: 0, y: 1.0)) {"
            ),
            "{out_wrapped}"
        );
        assert!(!out_wrapped.contains(".bernOpenAt("), "{out_wrapped}");
        assert!(
            out.contains("        SwiftUI.ScrollView(.vertical) { BernOpenAt16(anchor: UnitPoint(x: 0, y: 0.3)) {\n            SwiftUI.Group {"),
            "{out}"
        );
        assert!(
            out.contains("        } }\n        .bernScrollTopRoom()\n"),
            "{out}"
        );
        assert!(
            out.contains("motion: .init { x })\n        .toolbar {"),
            "{out}"
        );
    }

    #[test]
    fn a_scroll_anchor_finds_its_scroll_view_past_a_modifier_of_several_lines() {
        let source = "SwiftUI.ScrollView(.horizontal) {\n    BernOpenCenter(at: 0.5, horizontal: true) {\n        Text(\"a\")\n    }\n}\n.modifier(Wrap {\n    Text(\"b\")\n})\n.defaultScrollAnchor(UnitPoint(x: 0.5, y: 0))\n";
        let out = rewrite(source);
        assert!(
            out.starts_with("SwiftUI.ScrollView(.horizontal) { BernOpenAt16(anchor: UnitPoint(x: 0.5, y: 0)) {\n    BernOpenCenter("),
            "{out}"
        );
        assert!(out.contains("    }\n} }\n.modifier(Wrap {\n"), "{out}");
        assert!(!out.contains("defaultScrollAnchor"), "{out}");

        let wrapped = "SwiftUI.ScrollView(.vertical) {\n    Text(\"a\")\n}\n.bernOpenAt(UnitPoint(x: 0, y: 1.0))\n";
        let out_wrapped = rewrite(wrapped);
        assert!(
            out_wrapped.contains(
                "SwiftUI.ScrollView(.vertical) { BernOpenAt16(anchor: UnitPoint(x: 0, y: 1.0)) {"
            ),
            "{out_wrapped}"
        );
        assert!(!out_wrapped.contains(".bernOpenAt("), "{out_wrapped}");
    }

    #[test]
    fn the_entry_point_moves_out_of_the_application() {
        let out = without_entry("@main\nstruct BernApplication: App {\n}\n");
        assert_eq!(out, "struct BernApplication: App {\n}\n");
    }

    /// A rewrite that no longer finds its call does nothing and says
    /// nothing; the type check only notices what iOS 16 lacks.
    #[test]
    fn every_rewrite_still_finds_its_call() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut known = String::new();
        for dir in ["templates", "src/swift"] {
            for entry in std::fs::read_dir(root.join(dir)).unwrap() {
                let path = entry.unwrap().path();
                if path.is_file()
                    && path
                        .file_name()
                        .is_some_and(|name| name != "BernCompat16.swift")
                {
                    known.push_str(&std::fs::read_to_string(path).unwrap());
                }
            }
        }
        for (call, _) in CALLS {
            // Generator sources escape what they write.
            let escaped = call.replace('{', "{{");
            assert!(
                known.contains(call) || known.contains(&escaped),
                "`{call}` is in neither the templates nor the generator"
            );
        }
        for call in DROPPED
            .iter()
            .chain([&SCROLL_ANCHOR, &BERN_OPEN_AT, &SCROLL_VIEW])
        {
            assert!(known.contains(call), "`{call}` is gone");
        }
    }

    #[test]
    fn svg_controller_rewrites_to_observable_object_and_state_object() {
        let svg = include_str!("../templates/BernSvg.swift");
        let out = rewrite(svg);
        assert!(
            out.contains("private final class BernSvgController: ObservableObject {"),
            "expected BernSvgController to become ObservableObject:\n{out}"
        );
        assert!(
            out.contains("@StateObject private var controller = BernSvgController()"),
            "expected BernSvg to hold BernSvgController via @StateObject:\n{out}"
        );
        assert!(
            out.contains("@Published var active: Bool = true")
                && out.contains("@Published var revision: UInt64 = 0"),
            "expected observed BernSvgController properties to be @Published:\n{out}"
        );
        assert!(
            !out.contains("@Observable"),
            "iOS 16 rewrite must remove @Observable:\n{out}"
        );
        assert!(
            !out.contains("@Published nonisolated(unsafe) private var player"),
            "observation-ignored SVG properties must not become @Published:\n{out}"
        );
    }
}
