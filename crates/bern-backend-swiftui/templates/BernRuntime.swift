// Bern SwiftUI runtime. Generated build input; do not edit.
//
// This file connects generated views to the in-process Rust runtime. It
// decodes typed values, mirrors engine state into observable objects,
// mirrors window-scoped session drafts, and runs session commands from
// external entries through the same control bindings the user operates.
// It contains no business logic; without style overrides every surface
// keeps the system appearance. What differs between macOS and iOS — windows,
// lifecycle, snapshots and the video view — is in BernAppKit.swift and
// BernUIKit.swift, of which a build compiles the one for its platform.

#if canImport(Darwin)
import Darwin
#endif
#if canImport(CoreImage)
import CoreImage
#endif
#if !os(watchOS)
import GameController
#endif
import ImageIO
import Network
import SwiftUI
#if os(macOS) || os(iOS)
import CoreText
#endif
import UniformTypeIdentifiers
#if os(watchOS)
import WatchKit
#endif
#if os(macOS)
import AppKit
#elseif canImport(UIKit) && !os(watchOS)
import UIKit
#endif

// MARK: - Runtime logs

func bernLog(_ level: UInt8, _ target: String, _ message: String) {
    guard level >= bern_log_level() else { return }
    let targetBytes = Array(target.utf8)
    let messageBytes = Array(message.utf8)
    targetBytes.withUnsafeBufferPointer { targetBuf in
        messageBytes.withUnsafeBufferPointer { messageBuf in
            bern_log(level, targetBuf.baseAddress, targetBuf.count, messageBuf.baseAddress, messageBuf.count)
        }
    }
}

// MARK: - Binary values

struct BernDecodeError: Error {
    let message: String
}

struct BernWriter {
    var bytes: [UInt8] = []

    mutating func u8(_ value: UInt8) { bytes.append(value) }

    mutating func u32(_ value: UInt32) {
        withUnsafeBytes(of: value.littleEndian) { bytes.append(contentsOf: $0) }
    }

    mutating func u64(_ value: UInt64) {
        withUnsafeBytes(of: value.littleEndian) { bytes.append(contentsOf: $0) }
    }

    mutating func i64(_ value: Int64) { u64(UInt64(bitPattern: value)) }

    mutating func f64(_ value: Double) { u64(value.bitPattern) }

    mutating func text(_ value: String) {
        let utf8 = Array(value.utf8)
        u32(UInt32(utf8.count))
        bytes.append(contentsOf: utf8)
    }
}

struct BernReader {
    private let bytes: [UInt8]
    private var position = 0

    init(_ bytes: [UInt8]) { self.bytes = bytes }

    var isAtEnd: Bool { position == bytes.count }

    private mutating func take(_ count: Int) throws -> ArraySlice<UInt8> {
        guard count >= 0, position + count <= bytes.count else {
            throw BernDecodeError(message: "unexpected end of data")
        }
        defer { position += count }
        return bytes[position..<(position + count)]
    }

    mutating func u8() throws -> UInt8 { try take(1).first! }

    mutating func u32() throws -> UInt32 {
        var value: UInt32 = 0
        for (index, byte) in try take(4).enumerated() { value |= UInt32(byte) << (8 * UInt32(index)) }
        return value
    }

    mutating func u64() throws -> UInt64 {
        var value: UInt64 = 0
        for (index, byte) in try take(8).enumerated() { value |= UInt64(byte) << (8 * UInt64(index)) }
        return value
    }

    mutating func i64() throws -> Int64 { Int64(bitPattern: try u64()) }

    mutating func f64() throws -> Double { Double(bitPattern: try u64()) }

    mutating func text() throws -> String {
        let count = Int(try u32())
        guard let value = String(bytes: try take(count), encoding: .utf8) else {
            throw BernDecodeError(message: "text is not UTF-8")
        }
        return value
    }

    mutating func keyedList<Element>(
        _ current: [Element],
        _ decode: (inout BernReader) throws -> Element
    ) throws -> [Element] {
        switch try u8() {
        case 0:
            let count = Int(try u32())
            var items: [Element] = []
            items.reserveCapacity(min(count, 4096))
            for _ in 0..<count { items.append(try decode(&self)) }
            return items
        case 1:
            let total = Int(try u32())
            let segments = Int(try u32())
            var out: [Element] = []
            out.reserveCapacity(min(total, 4096))
            for _ in 0..<segments {
                switch try u8() {
                case 0:
                    let start = Int(try u32())
                    let len = Int(try u32())
                    guard start >= 0, len >= 0, start + len <= current.count else {
                        throw BernDecodeError(message: "keyed list copy out of bounds")
                    }
                    out.append(contentsOf: current[start..<(start + len)])
                case 1:
                    let len = Int(try u32())
                    for _ in 0..<len { out.append(try decode(&self)) }
                case let tag:
                    throw BernDecodeError(message: "invalid keyed list segment \(tag)")
                }
            }
            guard out.count == total else {
                throw BernDecodeError(message: "keyed list length mismatch")
            }
            return out
        case let mode:
            throw BernDecodeError(message: "invalid keyed list mode \(mode)")
        }
    }
}

protocol BernCodable {
    init(bern reader: inout BernReader) throws
    func encode(bern writer: inout BernWriter)
}

extension Bool: BernCodable {
    init(bern reader: inout BernReader) throws {
        switch try reader.u8() {
        case 0: self = false
        case 1: self = true
        default: throw BernDecodeError(message: "invalid bool")
        }
    }

    func encode(bern writer: inout BernWriter) { writer.u8(self ? 1 : 0) }
}

extension Int64: BernCodable {
    init(bern reader: inout BernReader) throws { self = try reader.i64() }
    func encode(bern writer: inout BernWriter) { writer.i64(self) }
}

extension Double: BernCodable {
    init(bern reader: inout BernReader) throws { self = try reader.f64() }
    func encode(bern writer: inout BernWriter) { writer.f64(self) }
}

extension String: BernCodable {
    init(bern reader: inout BernReader) throws { self = try reader.text() }
    func encode(bern writer: inout BernWriter) { writer.text(self) }
}

extension Optional: BernCodable where Wrapped: BernCodable {
    init(bern reader: inout BernReader) throws {
        switch try reader.u8() {
        case 0: self = .none
        case 1: self = .some(try Wrapped(bern: &reader))
        default: throw BernDecodeError(message: "invalid optional")
        }
    }

    func encode(bern writer: inout BernWriter) {
        switch self {
        case .none: writer.u8(0)
        case .some(let value):
            writer.u8(1)
            value.encode(bern: &writer)
        }
    }
}

extension Array: BernCodable where Element: BernCodable {
    init(bern reader: inout BernReader) throws {
        let count = Int(try reader.u32())
        var values: [Element] = []
        values.reserveCapacity(Swift.min(count, 4096))
        for _ in 0..<count { values.append(try Element(bern: &reader)) }
        self = values
    }

    func encode(bern writer: inout BernWriter) {
        writer.u32(UInt32(count))
        for value in self { value.encode(bern: &writer) }
    }
}

// MARK: - Text

/// Enums whose variants declare localized labels.
protocol BernLabeled {
    var bernLabel: String { get }
}

/// A value a translated text shows.
enum BernArg {
    case text(String)
    /// A number, and the way Bern writes it.
    case number(Double, String)
    case date(year: Int64, month: Int64, day: Int64)
}

/// One part of a parsed text.
enum BernPiece {
    case text(String)
    case value(String)
    /// `#` in a plural branch: the number.
    case number
    case plural(String, [(String, [BernPiece])])
    case date(String, String)
    case duration(String, String)
}

/// Parses a translated text. The compiler checked the format, so the
/// parser trusts its shape.
struct BernTextParser {
    private let chars: [Character]
    private var at = 0

    init(_ text: String) { chars = Array(text) }

    private mutating func word(_ stops: Set<Character>) -> String {
        let start = at
        while at < chars.count, !stops.contains(chars[at]) { at += 1 }
        return String(chars[start..<at]).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Pieces up to the end, or up to the `}` that closes a plural branch.
    mutating func message(branch: Bool) -> [BernPiece] {
        var pieces: [BernPiece] = []
        func push(_ c: Character) {
            if case .text(let text)? = pieces.last {
                pieces[pieces.count - 1] = .text(text + String(c))
            } else {
                pieces.append(.text(String(c)))
            }
        }
        while at < chars.count {
            let c = chars[at]
            let next: Character? = at + 1 < chars.count ? chars[at + 1] : nil
            if c == "{" && next == "{" {
                push("{")
                at += 2
            } else if c == "}" && branch {
                return pieces
            } else if c == "}" && next == "}" {
                push("}")
                at += 2
            } else if c == "#" && branch {
                pieces.append(.number)
                at += 1
            } else if c == "{" {
                at += 1
                pieces.append(placeholder())
            } else {
                push(c)
                at += 1
            }
        }
        return pieces
    }

    private mutating func placeholder() -> BernPiece {
        let name = word([",", "{", "}"])
        guard at < chars.count, chars[at] == "," else {
            at += 1
            return .value(name)
        }
        at += 1
        let kind = word([",", "{", "}"])
        at += 1
        if kind != "plural" {
            let pattern = word(["{", "}"])
            at += 1
            return kind == "date" ? .date(name, pattern) : .duration(name, pattern)
        }
        var branches: [(String, [BernPiece])] = []
        while true {
            while at < chars.count, chars[at].isWhitespace { at += 1 }
            if at >= chars.count || chars[at] == "}" {
                at += 1
                return .plural(name, branches)
            }
            let selector = word(["{", "}"])
            at += 1
            branches.append((selector, message(branch: true)))
            at += 1
        }
    }
}

/// The session's interface language. Every localized text reads its
/// strings through it, so switching re-renders them in one update while
/// drafts, navigation and windows stay. Changed on the main actor only.
@Observable
final class BernLanguage: @unchecked Sendable {
    static let shared = BernLanguage()

    /// The languages the bundle is localized for.
    let supported: [String]
    private(set) var current: String
    private(set) var followsSystem: Bool
    private(set) var bundle: Bundle

    /// The tag shown in `LanguagePicker`: `"system"` while following the OS.
    var selection: String { followsSystem ? "system" : current }

    private static func systemLanguage(in declared: [String]) -> String {
        Bundle.main.preferredLocalizations.first { declared.contains($0) }
            ?? Bundle.main.preferredLocalizations.first
            ?? declared.first
            ?? "en"
    }

    private init() {
        // The bundle lists a language once per source of localizations.
        var declared: [String] = []
        for language in Bundle.main.localizations where language != "Base" && !declared.contains(language) {
            declared.append(language)
        }
        supported = declared
        let kept = UserDefaults.standard.string(forKey: Self.keptLanguage).flatMap { declared.contains($0) ? $0 : nil }
        followsSystem = kept == nil
        let initial = kept ?? Self.systemLanguage(in: declared)
        current = initial
        bundle = Self.bundle(for: initial)
        Self.publish(initial)
    }

    private static func publish(_ tag: String) {
        Array(tag.utf8).withUnsafeBufferPointer { bern_platform_language($0.baseAddress, $0.count) }
    }

    /// Where the language chosen in the app is kept: it stays through a restart.
    private static let keptLanguage = "bern.language"

    private static func bundle(for language: String) -> Bundle {
        Bundle.main.path(forResource: language, ofType: "lproj").flatMap(Bundle.init(path:)) ?? .main
    }

    /// Switch to a supported language or `"system"`; false for any other tag.
    @discardableResult
    func select(_ language: String) -> Bool {
        if language == "system" {
            let resolved = Self.systemLanguage(in: supported)
            followsSystem = true
            bundle = Self.bundle(for: resolved)
            current = resolved
            Self.publish(resolved)
            UserDefaults.standard.removeObject(forKey: Self.keptLanguage)
            return true
        }
        guard supported.contains(language) else { return false }
        followsSystem = false
        bundle = Self.bundle(for: language)
        current = language
        Self.publish(language)
        UserDefaults.standard.set(language, forKey: Self.keptLanguage)
        return true
    }

    /// A language's own name for itself, such as “简体中文” or “English”.
    static func autonym(_ language: String) -> String {
        Locale(identifier: language).localizedString(forIdentifier: language) ?? language
    }
}

/// Localized resources and Bern's basic, locale-independent formatting.
enum BernText {
    static func string(_ key: String) -> String {
        BernLanguage.shared.bundle.localizedString(forKey: key, value: nil, table: nil)
    }

    /// A framework text with positional `%@` arguments.
    static func format(_ key: String, _ arguments: [String]) -> String {
        String(format: string(key), arguments: arguments.map { $0 as CVarArg })
    }

    /// A translated text with its arguments, in the current language:
    /// text and numbers as they are, plural branches by the number's
    /// category, dates and durations by their patterns. The format is the
    /// one the compiler checks (`bern_protocol::format`).
    static func format(_ key: String, _ arguments: [String: BernArg]) -> String {
        var parser = BernTextParser(string(key))
        let pieces = parser.message(branch: false)
        return write(pieces, BernLanguage.shared.current, arguments, hash: nil)
    }

    static func arg(_ value: String) -> BernArg { .text(value) }

    static func arg(_ value: Int64) -> BernArg { .number(Double(value), String(value)) }

    static func arg(_ value: Double) -> BernArg { .number(value, text(value)) }

    static func arg(_ value: some BernLabeled) -> BernArg { .text(value.bernLabel) }

    private static func write(
        _ pieces: [BernPiece], _ language: String, _ arguments: [String: BernArg], hash: String?
    ) -> String {
        var out = ""
        for piece in pieces {
            switch piece {
            case .text(let text):
                out += text
            case .number:
                out += hash ?? ""
            case .value(let name):
                switch arguments[name] {
                case .text(let text)?: out += text
                case .number(_, let text)?: out += text
                case .date(let year, let month, let day)?:
                    out += "\(year)-\(pad2(month))-\(pad2(day))"
                case nil: break
                }
            case .plural(let name, let branches):
                let (value, shown) = number(arguments[name])
                let exact = "=" + (value.rounded() == value && abs(value) < 1e15 ? String(Int64(value)) : String(value))
                let category = pluralCategory(language, value)
                let chosen = branches.first { $0.0 == exact }
                    ?? branches.first { $0.0 == category }
                    ?? branches.first { $0.0 == "other" }
                if let chosen { out += write(chosen.1, language, arguments, hash: shown) }
            case .date(let name, let pattern):
                if case .date(let year, let month, let day)? = arguments[name] {
                    out += formatDate(pattern, year, month, day)
                }
            case .duration(let name, let pattern):
                out += formatDuration(pattern, number(arguments[name]).0)
            }
        }
        return out
    }

    private static func number(_ arg: BernArg?) -> (Double, String) {
        switch arg {
        case .number(let value, let text)?: return (value, text)
        case .text(let text)?: return (Double(text) ?? 0, text)
        default: return (0, "")
        }
    }

    private static func pluralCategory(_ language: String, _ number: Double) -> String {
        let base = language.split(whereSeparator: { $0 == "-" || $0 == "_" }).first.map(String.init) ?? language
        let oneForm = ["zh", "ja", "ko", "vi", "th", "id", "ms"].contains(base)
        return !oneForm && number == 1 ? "one" : "other"
    }

    private static func pad2(_ value: Int64) -> String {
        value >= 0 && value < 10 ? "0\(value)" : String(value)
    }

    /// Runs of one pattern letter, and the characters between them.
    private static func runs(_ pattern: String) -> [(Character, Int)] {
        var out: [(Character, Int)] = []
        for c in pattern {
            if let last = out.last, last.0 == c, c.isASCII, c.isLetter {
                out[out.count - 1].1 += 1
            } else {
                out.append((c, 1))
            }
        }
        return out
    }

    /// The day of the week, 0 for Monday.
    private static func weekday(_ year: Int64, _ month: Int64, _ day: Int64) -> Int64 {
        func div(_ a: Int64, _ b: Int64) -> Int64 {
            let quotient = a / b
            return a % b != 0 && (a < 0) != (b < 0) ? quotient - 1 : quotient
        }
        let offsets: [Int64] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4]
        let m = min(12, max(1, month))
        let y = m < 3 ? year - 1 : year
        let sundayFirst = ((y + div(y, 4) - div(y, 100) + div(y, 400) + offsets[Int(m - 1)] + day) % 7 + 7) % 7
        return (sundayFirst + 6) % 7
    }

    private static func formatDate(_ pattern: String, _ year: Int64, _ month: Int64, _ day: Int64) -> String {
        var out = ""
        for (c, count) in runs(pattern) {
            switch (c, count) {
            case ("y", 2): out += pad2((year % 100 + 100) % 100)
            case ("y", _): out += String(year)
            case ("M", 1): out += String(month)
            case ("M", 2): out += pad2(month)
            case ("M", 3): out += string("bern.date.month.\(month)")
            case ("M", _): out += string("bern.date.month_long.\(month)")
            case ("d", 1): out += String(day)
            case ("d", _): out += pad2(day)
            case ("E", 3): out += string("bern.date.weekday.\(weekday(year, month, day) + 1)")
            case ("E", _): out += string("bern.date.weekday_long.\(weekday(year, month, day) + 1)")
            default: out += String(repeating: c, count: count)
            }
        }
        return out
    }

    /// Seconds as `h`, `m` and `s` fields; the largest field written takes
    /// what the larger ones would hold.
    private static func formatDuration(_ pattern: String, _ seconds: Double) -> String {
        let total = seconds.isFinite ? Int64(max(0, seconds).rounded(.down)) : 0
        let hours = pattern.contains("h")
        let minutes = pattern.contains("m")
        var out = ""
        for (c, count) in runs(pattern) {
            let value: Int64? = switch c {
            case "h": total / 3600
            case "m": hours ? total % 3600 / 60 : total / 60
            case "s": hours || minutes ? total % 60 : total
            default: nil
            }
            if let value {
                out += count == 2 ? pad2(value) : String(value)
            } else {
                out += String(repeating: c, count: count)
            }
        }
        return out
    }

    static func text(_ value: String) -> String { value }

    static func text(_ value: Int64) -> String { String(value) }

    static func text(_ value: Double) -> String {
        if value.rounded() == value, abs(value) < 1e15 { return String(Int64(value)) }
        return String(value)
    }

    static func text(_ value: some BernLabeled) -> String { value.bernLabel }
}

// MARK: - Session state

/// Implemented by generated session state classes.
@MainActor
protocol BernSessionState: AnyObject {
    static var bernIndex: UInt32 { get }
    var window: BernWindowContext? { get set }
    func load(_ reader: inout BernReader) throws
}

/// Whether a hardware keyboard is attached, for `window.keyboard`: a Mac
/// always has one; iOS and tvOS follow keyboards as they connect.
@MainActor @Observable
final class BernKeyboard {
    static let shared = BernKeyboard()
    private(set) var attached: Bool

    private init() {
        #if os(macOS)
        attached = true
        #elseif os(watchOS)
        attached = false
        #else
        attached = GCKeyboard.coalesced != nil
        for name in [Notification.Name.GCKeyboardDidConnect, .GCKeyboardDidDisconnect] {
            NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in
                MainActor.assumeIsolated { BernKeyboard.shared.attached = GCKeyboard.coalesced != nil }
            }
        }
        #endif
    }
}

/// Resize axes allowed for a window.
enum BernWindowResizable: Equatable, Sendable {
    case both, horizontal, vertical, none
}

/// Host edge to which an attached floating strip window anchors.
enum BernAttachEdge: Equatable, Sendable {
    case top, bottom
}

/// Weak box for child contexts attached to a host window.
@MainActor
final class BernWeakWindowContext {
    weak var value: BernWindowContext?
    init(_ value: BernWindowContext) { self.value = value }
}

/// One window instance: its kind, generation and session drafts.
@MainActor
@Observable
final class BernWindowContext {
    let kind: UInt32
    let kindID: String
    let key: String
    let isSettings: Bool
    let isAttached: Bool
    @ObservationIgnored let sessions: [any BernSessionState]
    @ObservationIgnored var dismiss: DismissAction?
    /// Stack of open transient popovers in this window. Opening a sibling
    /// popover dismisses non-ancestor popovers; opening a nested popover inside
    /// an existing popover preserves its ancestors.
    @ObservationIgnored var popoverStack: [(id: UUID, ancestors: Set<UUID>, dismiss: () -> Void)] = []
    var popoverOwner: UUID? { popoverStack.last?.id }
    var dismissPopover: (() -> Void)? { popoverStack.last?.dismiss }

    func registerPopover(id: UUID, ancestors: Set<UUID>, dismiss: @escaping () -> Void) {
        let toClose = popoverStack.filter { $0.id != id && !ancestors.contains($0.id) }
        popoverStack.removeAll { $0.id == id || !ancestors.contains($0.id) }
        for entry in toClose.reversed() {
            entry.dismiss()
        }
        popoverStack.append((id: id, ancestors: ancestors, dismiss: dismiss))
    }

    func releasePopover(id: UUID) {
        let descendants = popoverStack.filter { $0.ancestors.contains(id) }
        popoverStack.removeAll { $0.id == id || $0.ancestors.contains(id) }
        for entry in descendants.reversed() {
            entry.dismiss()
        }
    }

    func hasDescendantPopover(of id: UUID) -> Bool {
        popoverStack.contains { $0.ancestors.contains(id) }
    }

    func isTopPopover(_ id: UUID) -> Bool {
        popoverStack.last?.id == id
    }
    /// Persisted scroll offsets along the scroll axis for `ScrollView(restore_key:)`.
    @ObservationIgnored var scrollOffsets: [String: Double] = [:]
    /// The window's declared close check, set by the generated window root.
    @ObservationIgnored var closeCheck: BernCloseCheck? {
        didSet { closeCheckChanged() }
    }
    /// The close confirmation shown as this window's dialog. While it is
    /// pending, the window's controls are blocked for every entry.
    var pendingClose: BernPendingClose?
    /// What the platform keeps about the window: the system window on
    /// macOS, the presentation on iOS.
    @ObservationIgnored let platform = BernWindowPlatform()
    /// Set while a window command runs, so the facts it causes are
    /// reported as caused by a command rather than by the user.
    @ObservationIgnored var commandInFlight = false
    @ObservationIgnored var allowsClose = false
    /// Set once a one-shot floating panel controller tears down after close so
    /// deferred SwiftUI callbacks can never re-attach a closed panel.
    @ObservationIgnored var isReleased = false
    /// Whether the window had no input for its `idle_after` seconds.
    var idle = false
    /// Whether the pointer is currently inside the window (`window.hovered`).
    var hovered = false
    /// Follows native full-screen notifications, including the window zoom button.
    var fullscreen = false
    /// Child attached windows mirroring this window's hover state.
    @ObservationIgnored var attachedContexts: [BernWeakWindowContext] = []
    /// The `idle_area` elements on screen, and the seconds of those the
    /// pointer is over: while there are any, the window goes idle only
    /// while the pointer rests over one, after its seconds.
    /// `idleAreasChanged` updates eligibility while awake; only input wakes
    /// an idle window, not hover changes caused by layout or drawing.
    @ObservationIgnored var idleAreas: Set<UUID> = []
    @ObservationIgnored var idleAreasHovered: [UUID: Double] = [:]
    @ObservationIgnored var pointerInsideWindow = false
    @ObservationIgnored var idleAreasChanged: (() -> Void)?
    #if os(macOS)
    /// Mounted `Shortcut(quiet: true)` entries in this window: their key
    /// presses do not wake `window.idle` or restart its countdown.
    final class QuietShortcut {
        var shortcut: KeyboardShortcut?
        var enabled: Bool
        init(shortcut: KeyboardShortcut?, enabled: Bool) {
            self.shortcut = shortcut
            self.enabled = enabled
        }
    }
    @ObservationIgnored var quietShortcuts: [QuietShortcut] = []
    /// Mounted window-level and control shortcuts intercepted before a focused
    /// button or menu can swallow a plain key (such as Space).
    final class WindowShortcut {
        var shortcut: KeyboardShortcut?
        var enabled: Bool
        var quiet: Bool
        var action: () -> Void
        init(shortcut: KeyboardShortcut?, enabled: Bool, quiet: Bool, action: @escaping () -> Void) {
            self.shortcut = shortcut
            self.enabled = enabled
            self.quiet = quiet
            self.action = action
        }
    }
    @ObservationIgnored var mountedShortcuts: [WindowShortcut] = []
    /// Active `Shortcut(hold:)` matchers in this window, which take priority
    /// over plain single-tap shortcuts for the same key.
    @ObservationIgnored var holdShortcutMatchers: [UUID: (NSEvent) -> Bool] = [:]
    /// Wakes `window.idle` when a non-quiet shortcut consumes a key event
    /// before `BernEventMonitor` observes it.
    @ObservationIgnored var wakeIdle: (() -> Void)?
    /// Whether an in-window `BernModalHost` modal is currently presented.
    @ObservationIgnored var modalOpen = false
    /// Whether an in-window `BernSearchPaletteHost` search palette is currently presented.
    @ObservationIgnored var searchPaletteOpen = false
    #endif
    /// The width of the window's content, for `window.compact` and its
    /// siblings; 0 until its first layout measures it.
    var width: CGFloat = 0
    /// The height of the window's content, for `window.short`; 0 until
    /// measured.
    var height: CGFloat = 0
    /// Whether the window has shown its first frame: elements appearing
    /// after it move in, those of the first frame do not.
    var settled = false

    /// How far a foldable's hinge is open; nil on a device without one.
    var hinge: BernHinge?
    /// Where the system divides the window at the fold, from its left edge.
    var division: CGFloat?

    /// A foldable open with its fold down the middle: each half counts as a
    /// window of its own for the breakpoints, as two columns fit it.
    var unfolded: Bool {
        (hinge == .open || hinge == .partiallyOpen) && layoutWidth > layoutHeight
    }
    /// A foldable resting half open with its fold across: the top half is
    /// out of reach, the bottom half under the hand.
    var tabletop: Bool { hinge == .partiallyOpen && layoutHeight > layoutWidth }
    /// How far from the window's left edge the fold lies, the status bar of
    /// an open foldable keeping the window from centring on it.
    var fold: Double { Double(division ?? layoutWidth / 2) }
    /// A sidebar drawn as a navigation rail: Material's, not on this target.
    var rail: Bool { false }

    private var size: String { bernAppBreakpoints.size(of: unfolded ? layoutWidth / 2 : layoutWidth) }
    var compact: Bool { size == "compact" }
    var medium: Bool { size == "medium" }
    var expanded: Bool { size == "expanded" }
    var large: Bool { size == "large" }
    /// Shorter than the compact breakpoint, as a phone on its side.
    var short: Bool { layoutHeight < bernAppBreakpoints.compact }
    /// On a television: `window.tv`.
    var tv: Bool { bernTelevision }
    /// On a watch: `window.watch`.
    var watch: Bool { bernWatch }
    /// A hardware keyboard is attached: `window.keyboard`.
    var keyboard: Bool { BernKeyboard.shared.attached }
    /// UIKit on a phone/tablet and WatchKit on a watch supply direct touch;
    /// a TV remote and a Mac trackpad are not a touch screen.
    var touch: Bool {
        #if os(iOS)
        !ProcessInfo.processInfo.isiOSAppOnMac
        #elseif os(watchOS)
        true
        #else
        false
        #endif
    }
    /// Whether the host reports a low-RAM device (`window.low_ram`).
    var lowRam: Bool { false }
    /// Whether the application's `MenuBar` shows natively: always on macOS,
    /// on iPad in windowed / multi-window mode on iOS, never in single-window
    /// full-screen mode or on iPhone, tvOS, or watchOS.
    var menuBar: Bool {
        #if os(macOS)
        true
        #elseif os(iOS)
        platform.isWindowed
        #else
        false
        #endif
    }
    private(set) var generation: UInt64 = 0
    private(set) var id: String = ""

    init(
        kind: UInt32,
        kindID: String,
        key: String = "",
        isSettings: Bool,
        isAttached: Bool = false,
        sessions: [any BernSessionState]
    ) {
        self.kind = kind
        self.kindID = kindID
        self.key = key
        self.isSettings = isSettings
        self.isAttached = isAttached
        self.sessions = sessions
        for session in sessions { session.window = self }
    }

    var instanceSlot: String {
        BernHost.instanceSlot(kindID, key: key)
    }

    var persistFrameID: String {
        key.isEmpty ? kindID : "\(kindID).\(key)"
    }

    func registerAttached(_ child: BernWindowContext) {
        attachedContexts.removeAll { $0.value == nil || $0.value === child }
        attachedContexts.append(BernWeakWindowContext(child))
        if child.hovered != hovered {
            child.hovered = hovered
        }
    }

    func unregisterAttached(_ child: BernWindowContext) {
        attachedContexts.removeAll { $0.value == nil || $0.value === child }
    }

    func setHovered(_ value: Bool) {
        guard hovered != value else { return }
        hovered = value
        attachedContexts.removeAll { $0.value == nil }
        for entry in attachedContexts {
            entry.value?.hovered = value
        }
    }

    /// The window's title in the interface language.
    var title: String {
        BernHost.shared.kinds.first { $0.id == kindID }.map { BernText.string($0.title) } ?? ""
    }

    func session<S: BernSessionState>(_ type: S.Type) -> S {
        sessions.first { $0 is S } as! S
    }

    func attached(generation: UInt64, id: String) {
        // A new instance starts without a pending or finished close.
        if generation != self.generation {
            allowsClose = false
            pendingClose = nil
        }
        self.generation = generation
        self.id = id
    }

    func detached() {
        generation = 0
        id = ""
        allowsClose = false
        pendingClose = nil
    }

    /// Write one session field through Rust, which validates it.
    func set(session: UInt32, field: UInt32, _ encode: (inout BernWriter) -> Void) -> Bool {
        BernHost.shared.sessionSet(self, session: session, field: field, encode)
    }
}

// MARK: - Controls

/// What an external entry may do with a mounted control. The closures are
/// the same ones the control runs for user input.
struct BernControlActions {
    var activate: (@MainActor () -> Void)? = nil
    var edit: (@MainActor (String) -> Void)? = nil
    var submit: (@MainActor () -> Void)? = nil
    var setBool: (@MainActor (Bool) -> Void)? = nil
    var setNumber: (@MainActor (Double) -> Void)? = nil
    var select: (@MainActor (String) -> Bool)? = nil
    var back: (@MainActor () -> Bool)? = nil
    var value: (@MainActor () -> String?)? = nil
    var focus: (@MainActor () -> Void)? = nil
    /// Takes a file as if the user chose or dropped it.
    var setFile: (@MainActor (URL) -> Void)? = nil
    /// The kinds of file `setFile` takes, as `files:` names them.
    var fileKinds = "any"
}

struct BernControlEntry {
    let target: String
    let window: String
    let role: String
    let label: String
    let enabled: Bool
    let actions: BernControlActions
}

struct BernCommandFailure: Error {
    let code: String
    let message: String
}

@MainActor
final class BernControls {
    private var entries: [UUID: BernControlEntry] = [:]

    func register(_ token: UUID, _ entry: BernControlEntry) { entries[token] = entry }

    func remove(_ token: UUID) { entries[token] = nil }

    var all: [BernControlEntry] {
        entries.values.sorted { ($0.window, $0.target) < ($1.window, $1.target) }
    }

    func find(_ target: String) throws -> BernControlEntry {
        let matches = entries.values.filter { $0.target == target }
        if matches.isEmpty {
            throw BernCommandFailure(code: "target_not_found", message: "no mounted control `\(target)`; see ui.inspect")
        }
        if matches.count > 1 {
            throw BernCommandFailure(code: "target_ambiguous", message: "`\(target)` is mounted in several places")
        }
        if BernHost.shared.isBlocked(matches[0].window) {
            throw BernCommandFailure(
                code: "target_blocked",
                message: "`\(target)` is blocked by the close confirmation of `\(matches[0].window)`; decide it with window.confirm_close")
        }
        guard matches[0].enabled else {
            throw BernCommandFailure(code: "target_unavailable", message: "`\(target)` is disabled")
        }
        return matches[0]
    }
}

private struct BernItemKeysKey: EnvironmentKey {
    static let defaultValue = ""
}

extension EnvironmentValues {
    /// Keys of the rows around a view, outermost first, as `[a][b]`.
    var bernItemKeys: String {
        get { self[BernItemKeysKey.self] }
        set { self[BernItemKeysKey.self] = newValue }
    }
}

extension View {
    /// A row of a repetition: controls inside it, also in components it
    /// places, add `[key]` to their targets.
    func bernItemKey(_ key: some CustomStringConvertible) -> some View {
        transformEnvironment(\.bernItemKeys) { $0 += "[\(key)]" }
    }
}

/// A mounted control's registration: its token, and whether it is on
/// screen. A reference, so marking it does not draw the control again.
@MainActor
private final class BernControlMount {
    let token = UUID()
    var mounted = false
}

private struct BernControl: ViewModifier {
    let name: String
    let role: String
    let label: String
    let enabled: Bool
    let actions: BernControlActions
    @Environment(BernWindowContext.self) private var window
    @Environment(\.bernItemKeys) private var keys
    // Disabled from around it as well, as under a page that covers it.
    @Environment(\.isEnabled) private var reachable
    @State private var mount = BernControlMount()

    init(target: String, role: String, label: String, enabled: Bool, actions: BernControlActions) {
        self.name = target
        self.role = role
        self.label = label
        self.enabled = enabled
        self.actions = actions
    }

    private var target: String { name + keys }

    private func register() {
        BernHost.shared.controls.register(
            mount.token,
            BernControlEntry(
                target: target, window: window.id, role: role, label: label,
                enabled: enabled && reachable, actions: actions))
    }

    func body(content: Content) -> some View {
        // Listed as the control appears and dropped as it disappears, both
        // at once. A task registering it may start later (iOS 26 does): for
        // a control that came and went in one update, as a layout shown
        // until the width is measured, it ran after the control had been
        // dropped and left it listed for good.
        content
            .accessibilityIdentifier(target)
            .onAppear {
                mount.mounted = true
                register()
            }
            .onChange(of: "\(window.id)|\(target)|\(label)|\(enabled)|\(reachable)") {
                if mount.mounted { register() }
            }
            .onDisappear {
                mount.mounted = false
                BernHost.shared.controls.remove(mount.token)
            }
    }
}

/// Chooses one layout by the available width. Engine state and session
/// drafts live outside the view tree, so switching keeps them, and controls
/// keep their identity through the same `id` in both layouts.
/// The breakpoints of `[layouts]`: below `compact` the size is compact,
/// below `medium` medium, below `expanded` expanded, and large beyond.
/// Whether the app runs on a television, which shows an `Adaptive`'s
/// `tv` layout whatever its width.
let bernTelevision: Bool = {
    #if os(tvOS)
    true
    #else
    false
    #endif
}()

let bernWatch: Bool = {
    #if os(watchOS)
    true
    #else
    false
    #endif
}()

struct BernBreakpoints: Sendable {
    let compact: CGFloat
    let medium: CGFloat?
    let expanded: CGFloat?

    static let sizes = ["compact", "medium", "expanded", "large"]

    func size(of width: CGFloat) -> String {
        if width < compact { return "compact" }
        if let medium, width < medium { return "medium" }
        if let expanded, width >= expanded { return "large" }
        return "expanded"
    }

    /// The layout a size shows: its own, else the next larger declared
    /// one, else the next smaller.
    static func layout(for size: String, declared: [String]) -> String {
        if declared.contains(size) { return size }
        let at = sizes.firstIndex(of: size) ?? 2
        let order = Array(sizes[(at + 1)...]) + Array(sizes[..<at].reversed())
        return order.first(where: declared.contains) ?? "expanded"
    }
}

extension BernWindowContext {
    /// The width the window's layouts go by: the measured one, else the
    /// width the platform says the window gets, so a phone's first layout
    /// is already the phone's. Where nothing is known it is unbounded and
    /// the widest layout comes first.
    var layoutWidth: CGFloat { width > 0 ? width : unmeasuredSize.width }
    /// The height `window.short` goes by, the same way.
    var layoutHeight: CGFloat { height > 0 ? height : unmeasuredSize.height }
}

/// One layout per size of the available width. The content builds the
/// layout named; external entries read the size.
/// The positions of a foldable's hinge that a layout tells apart.
enum BernHinge {
    case closed, partiallyOpen, open
}

struct BernAdaptive<Content: View>: View {
    /// The size external entries read; a reference, so the registered
    /// control always reports the current one.
    @MainActor
    final class Current {
        var size = "expanded"
    }

    let breakpoints: BernBreakpoints
    let declared: [String]
    let target: String?
    let content: (String) -> Content
    @State private var width: CGFloat?
    @State private var current = Current()
    @Environment(BernWindowContext.self) private var window: BernWindowContext?

    init(
        breakpoints: BernBreakpoints, declared: [String], target: String?,
        @ViewBuilder content: @escaping (String) -> Content
    ) {
        self.breakpoints = breakpoints
        self.declared = declared
        self.target = target
        self.content = content
    }

    /// A television shows the `tv` layout where there is one; elsewhere
    /// the width chooses. Until the layout has measured the room it is
    /// given, the window's width stands in: the room is no wider, so a
    /// layout inserted into a phone's window, or built as the app starts
    /// there, is the phone's from its first build.
    private var size: String {
        if bernTelevision && declared.contains("tv") { return "tv" }
        if bernWatch && declared.contains("watch") { return "watch" }
        return breakpoints.size(of: width ?? window?.layoutWidth ?? .infinity)
    }

    var body: some View {
        // The width measured is the room given, not the layout's own: a
        // frame without a minimum is at least as wide as its content, so a
        // wide layout chosen first would keep measuring itself wide.
        let chosen = content(BernBreakpoints.layout(for: size, declared: declared))
            .frame(minWidth: 0, maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width = $0 }
            .onChange(of: size, initial: true) { current.size = size }
        if let target {
            let current = self.current
            chosen.bernControl(
                target, role: "adaptive", label: "", actions: BernControlActions(value: { current.size }))
        } else {
            chosen
        }
    }
}

extension View {
    func bernControl(
        _ target: String, role: String, label: String, enabled: Bool = true,
        actions: BernControlActions
    ) -> some View {
        modifier(BernControl(target: target, role: role, label: label, enabled: enabled, actions: actions))
    }
}

// MARK: - Host

/// What to do when the reply of a command arrives.
struct BernPendingReply {
    let window: String?
    var success: ((inout BernReader) throws -> Void)? = nil
    var completion: (@MainActor (BernCommandFailure?) -> Void)? = nil
}

struct BernFailure: Identifiable {
    let id = UUID()
    let window: String?
    let code: String
    let message: String
}

/// Window kinds of the application, generated from the window catalog.
struct BernWindowKind {
    let id: String
    /// The localization key of the window's title.
    let title: String
    let isSettings: Bool
    /// Shown modally over the primary window.
    var isDialog = false
    /// Compact floating utility window.
    var isUtility = false
    /// Attached to a host window rather than opened as a standalone window.
    var isAttached = false
    /// Name of a `bern::overlay` this utility window anchors beside.
    var overlay: String? = nil
    /// The declared content size, used when a window has no other size to
    /// return to.
    let defaultSize: CGSize?
    /// Minimum declared content size for resizable utility / floating windows.
    var minSize: CGSize? = nil
    /// Whether this window kind allows multiple keyed instances at once.
    var isMulti = false
    /// Whether this window kind stays out of the Dock / taskbar.
    var skipTaskbar = false
}

private func bernCopy(_ bytes: UnsafePointer<UInt8>?, _ count: Int) -> [UInt8] {
    guard let bytes, count > 0 else { return [] }
    return Array(UnsafeBufferPointer(start: bytes, count: count))
}

private func bernOnState(_ context: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernHost.shared.receiveState(data) } }
}

private func bernOnReply(
    _ context: UnsafeMutableRawPointer?, _ token: UInt64, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernHost.shared.receiveReply(token, data) } }
}

private func bernOnSessionRequest(
    _ context: UnsafeMutableRawPointer?, _ request: UInt64, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernHost.shared.receiveSessionRequest(request, data) } }
}

private func bernOnMediaRequest(_ context: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernMedia.shared.backend.perform(data) } }
}

private func bernOnMediaState(_ context: UnsafeMutableRawPointer?, _ bytes: UnsafePointer<UInt8>?, _ count: Int) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernMedia.shared.receive(data) } }
}

/// The engine's platform requests: `copy_text` and `copy_image` write to the
/// clipboard, `read_clipboard_image` returns base64 PNG data when the clipboard
/// holds an image, `system_fonts` enumerates installed font families and local
/// file paths via CoreText, `save_image` and `save_video` save to the photo library, and
/// `open_path` / `reveal_path` / `make_default_opener` delegate to the system.
private func bernPlatformRequest(
    _ context: UnsafeMutableRawPointer?, _ operation: UnsafePointer<UInt8>?, _ operationLength: Int,
    _ first: UnsafePointer<UInt8>?, _ firstLength: Int, _ second: UnsafePointer<UInt8>?, _ secondLength: Int,
    _ replyContext: UnsafeMutableRawPointer?, _ reply: BernPlatformReply?
) -> Int32 {
    func text(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> String {
        guard let pointer else { return "" }
        return String(decoding: UnsafeBufferPointer(start: pointer, count: length), as: UTF8.self)
    }
    func writeReply(_ value: String) {
        guard let reply else { return }
        let bytes = Array(value.utf8)
        bytes.withUnsafeBufferPointer { buffer in
            reply(replyContext, buffer.baseAddress, buffer.count)
        }
    }
    let name = text(operation, operationLength)
    switch name {
    #if os(macOS) || os(iOS)
    case "can_open_https", "open_https":
        guard let url = URL(string: text(first, firstLength)), url.scheme == "https", url.host != nil else { return 1 }
        #if os(macOS)
        // `urlForApplication(toOpen:)` is thread-safe; avoid `DispatchQueue.main.sync`
        // from the engine thread so a synchronous UI->engine call cannot deadlock.
        guard NSWorkspace.shared.urlForApplication(toOpen: url) != nil else { return 1 }
        if name == "open_https" {
            DispatchQueue.main.async { NSWorkspace.shared.open(url) }
        }
        return 0
        #else
        if name == "can_open_https" {
            if Thread.isMainThread {
                return MainActor.assumeIsolated { UIApplication.shared.canOpenURL(url) ? 0 : 1 }
            }
            return 0
        }
        DispatchQueue.main.async { MainActor.assumeIsolated { UIApplication.shared.open(url) } }
        return 0
        #endif
    case "can_open_local_http", "open_local_http":
        let raw = text(first, firstLength)
        guard raw.hasPrefix("http://"),
              !raw.contains("\\"),
              !raw.contains("\0"),
              let url = URL(string: raw),
              url.scheme?.lowercased() == "http",
              url.user == nil,
              url.password == nil,
              let host = url.host?.lowercased(),
              host == "127.0.0.1" || host == "localhost" || host == "::1" || host == "[::1]"
        else { return 1 }
        if let port = url.port, !(1...65535).contains(port) { return 1 }
        #if os(macOS)
        guard NSWorkspace.shared.urlForApplication(toOpen: url) != nil else { return 1 }
        if name == "open_local_http" {
            DispatchQueue.main.async { NSWorkspace.shared.open(url) }
        }
        return 0
        #else
        if name == "can_open_local_http" {
            if Thread.isMainThread {
                return MainActor.assumeIsolated { UIApplication.shared.canOpenURL(url) ? 0 : 1 }
            }
            return 0
        }
        DispatchQueue.main.async { MainActor.assumeIsolated { UIApplication.shared.open(url) } }
        return 0
        #endif
    case "system_fonts":
        let families = (CTFontManagerCopyAvailableFontFamilyNames() as? [String]) ?? []
        var entries: [[String: Any]] = []
        entries.reserveCapacity(families.count)
        for family in families {
            let descriptor = CTFontDescriptorCreateWithAttributes(
                [kCTFontFamilyNameAttribute: family] as CFDictionary
            )
            var pathValue: Any = NSNull()
            if let matches = CTFontDescriptorCreateMatchingFontDescriptors(descriptor, nil) as? [CTFontDescriptor] {
                for match in matches {
                    if let url = CTFontDescriptorCopyAttribute(match, kCTFontURLAttribute) as? URL, url.isFileURL {
                        pathValue = url.path
                        break
                    }
                }
            }
            entries.append(["family": family, "path": pathValue])
        }
        guard let json = try? JSONSerialization.data(withJSONObject: entries) else { return 3 }
        writeReply(String(decoding: json, as: UTF8.self))
        return 0
    case "register_font":
        let path = text(first, firstLength)
        guard !path.isEmpty, FileManager.default.fileExists(atPath: path) else { return 3 }
        let url = URL(fileURLWithPath: path)
        var cfError: Unmanaged<CFError>?
        let registered = CTFontManagerRegisterFontsForURL(url as CFURL, .process, &cfError)
        if !registered {
            let errCode: CFIndex? = cfError.map { CFErrorGetCode($0.takeRetainedValue()) }
            if errCode != CTFontManagerError.alreadyRegistered.rawValue {
                return 3
            }
        }
        var families: [String] = []
        var seen = Set<String>()
        if let descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor] {
            for descriptor in descriptors {
                if let name = CTFontDescriptorCopyAttribute(descriptor, kCTFontFamilyNameAttribute) as? String {
                    let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
                    if !trimmed.isEmpty && seen.insert(trimmed.lowercased()).inserted {
                        families.append(trimmed)
                    }
                }
            }
        }
        guard let json = try? JSONSerialization.data(withJSONObject: families) else { return 3 }
        writeReply(String(decoding: json, as: UTF8.self))
        return 0
    case "unregister_font":
        let path = text(first, firstLength)
        guard !path.isEmpty else { return 3 }
        let url = URL(fileURLWithPath: path)
        var cfError: Unmanaged<CFError>?
        let unregistered = CTFontManagerUnregisterFontsForURL(url as CFURL, .process, &cfError)
        if !unregistered {
            let errCode: CFIndex? = cfError.map { CFErrorGetCode($0.takeRetainedValue()) }
            if errCode != CTFontManagerError.notRegistered.rawValue
                && errCode != CTFontManagerError.fileNotFound.rawValue
            {
                return 3
            }
        }
        return 0
    #endif
    case "copy_text" where BernClipboard.available:
        let copied = text(first, firstLength)
        DispatchQueue.main.async { BernClipboard.copy(copied) }
        return 0
    case "copy_image" where BernClipboard.available:
        guard let data = Data(base64Encoded: text(first, firstLength), options: .ignoreUnknownCharacters),
              !data.isEmpty
        else { return 3 }
        BernClipboard.copyImage(data)
        return 0
    case "has_clipboard_image" where BernClipboard.available:
        writeReply(BernClipboard.hasImage() ? "1" : "0")
        return 0
    case "read_clipboard_image" where BernClipboard.available:
        if let png = BernClipboard.readImagePNG(), !png.isEmpty {
            writeReply(png.base64EncodedString())
        }
        return 0
    case "save_image":
        return BernPhotos.save(text(first, firstLength))
    case "save_video":
        return BernPhotos.saveVideo(text(first, firstLength), writeReply: writeReply)
    #if os(iOS)
    case "open_path":
        return BernFiles.openPath(text(first, firstLength))
    case "export_path":
        return BernFiles.exportPath(text(first, firstLength), to: text(second, secondLength))
    #endif
    #if os(macOS)
    case "open_path":
        let path = text(first, firstLength)
        guard FileManager.default.fileExists(atPath: path) else { return 3 }
        let url = URL(fileURLWithPath: path)
        DispatchQueue.main.async { NSWorkspace.shared.open(url) }
        return 0
    case "reveal_path":
        let path = text(first, firstLength)
        guard FileManager.default.fileExists(atPath: path) else { return 3 }
        let url = URL(fileURLWithPath: path)
        DispatchQueue.main.async { NSWorkspace.shared.activateFileViewerSelecting([url]) }
        return 0
    case "make_default_opener":
        DispatchQueue.main.async { MainActor.assumeIsolated { BernFiles.makeDefault() } }
        return 0
    #endif
    default:
        return 1
    }
}

private func bernOnQuery(
    _ context: UnsafeMutableRawPointer?, _ subscription: UInt64, _ bytes: UnsafePointer<UInt8>?, _ count: Int
) {
    let data = bernCopy(bytes, count)
    DispatchQueue.main.async { MainActor.assumeIsolated { BernHost.shared.receiveQuery(subscription, data) } }
}

/// The items of the application's `MenuBar` as external entries see them:
/// `ui.inspect` lists them, and `ui.activate` runs one as choosing it in
/// the menu does. The menu bar registers each item as it shows it.
@MainActor
enum BernMenuItems {
    private static var tokens: [String: UUID] = [:]
    #if os(macOS)
    final class MenuShortcut {
        var shortcut: KeyboardShortcut
        var enabled: Bool
        var action: @MainActor () -> Void
        init(shortcut: KeyboardShortcut, enabled: Bool, action: @escaping @MainActor () -> Void) {
            self.shortcut = shortcut
            self.enabled = enabled
            self.action = action
        }
    }
    private static var shortcutOrder: [String] = []
    private static var shortcutsByTarget: [String: MenuShortcut] = [:]

    static func matchingPlainShortcut(for event: NSEvent) -> MenuShortcut? {
        for target in shortcutOrder.reversed() {
            guard let entry = shortcutsByTarget[target],
                  entry.enabled,
                  entry.shortcut.modifiers.isDisjoint(with: [.command, .control, .option]),
                  BernShortcuts.matches(event: event, shortcut: entry.shortcut)
            else { continue }
            return entry
        }
        return nil
    }

    static func matchingShortcut(for event: NSEvent) -> MenuShortcut? {
        for target in shortcutOrder.reversed() {
            guard let entry = shortcutsByTarget[target],
                  entry.enabled,
                  BernShortcuts.matches(event: event, shortcut: entry.shortcut)
            else { continue }
            return entry
        }
        return nil
    }
    #endif

    #if !os(watchOS) && !os(tvOS)
    static func register(
        _ target: String,
        label: String,
        enabled: Bool,
        shortcut: KeyboardShortcut? = nil,
        activate: @escaping @MainActor () -> Void
    ) -> Bool {
        let token = tokens[target] ?? UUID()
        tokens[target] = token
        BernHost.shared.controls.register(
            token,
            BernControlEntry(target: target, window: "", role: "menu_item", label: label, enabled: enabled,
                             actions: BernControlActions(activate: activate)))
        #if os(macOS)
        if let shortcut {
            if let existing = shortcutsByTarget[target] {
                existing.shortcut = shortcut
                existing.enabled = enabled
                existing.action = activate
            } else {
                if !shortcutOrder.contains(target) {
                    shortcutOrder.append(target)
                }
                shortcutsByTarget[target] = MenuShortcut(shortcut: shortcut, enabled: enabled, action: activate)
            }
            BernPlainShortcutMonitor.install()
        } else {
            shortcutsByTarget.removeValue(forKey: target)
            shortcutOrder.removeAll { $0 == target }
        }
        #endif
        return true
    }
    #else
    static func register(
        _ target: String,
        label: String,
        enabled: Bool,
        activate: @escaping @MainActor () -> Void
    ) -> Bool {
        let token = tokens[target] ?? UUID()
        tokens[target] = token
        BernHost.shared.controls.register(
            token,
            BernControlEntry(target: target, window: "", role: "menu_item", label: label, enabled: enabled,
                             actions: BernControlActions(activate: activate)))
        return true
    }
    #endif
}

/// Media functions of the bridge that answer at once.
enum BernMediaCall {
    case attachExecutor, create, bind, attachKernel
}

/// Media functions of the bridge that answer later or not at all.
enum BernMediaPost {
    case release, view, complete, event, surfaceAttach, surfaceResize, surfaceDetach
}

@MainActor
@Observable
final class BernHost {
    static let shared = BernHost()

    @ObservationIgnored private(set) var handle: OpaquePointer?
    @ObservationIgnored private var replies: [UInt64: BernPendingReply] = [:]
    @ObservationIgnored private var nextToken: UInt64 = 1
    @ObservationIgnored private var revision: UInt64 = 0
    @ObservationIgnored private var apply: ((UInt32, inout BernReader) throws -> Void)?
    @ObservationIgnored private(set) var kinds: [BernWindowKind] = []
    @ObservationIgnored private(set) var primary = ""
    @ObservationIgnored private(set) var windows: [String: BernWindowContext] = [:]
    @ObservationIgnored private var pendingOpens: [String: [UInt64]] = [:]
    /// How the platform presents windows.
    @ObservationIgnored let platform = BernHostPlatform()
    @ObservationIgnored private var openedInitial = false
    @ObservationIgnored private var queries: [UInt64: @MainActor ([UInt8]) -> Void] = [:]
    @ObservationIgnored let controls = BernControls()

    var failure: BernFailure?
    /// Changes as windows open and close, for what follows the open ones,
    /// such as the menu bar's items, which act on the primary window.
    private(set) var windowRevision: UInt64 = 0
    private(set) var startupError: String?
    private(set) var engineID = ""
    private(set) var channel = ""

    /// Start the engine in this process and load the first state snapshot.
    func start(
        fingerprint: UInt64, kinds: [BernWindowKind], primary: String,
        apply: @escaping (UInt32, inout BernReader) throws -> Void
    ) {
        guard handle == nil else { return }
        platformWillStart()
        self.kinds = kinds
        self.primary = primary
        self.apply = apply
        var error = BernBuffer(ptr: nil, len: 0, capacity: 0)
        let callbacks = BernCallbacks(
            context: nil, on_state: bernOnState, on_reply: bernOnReply,
            on_session_request: bernOnSessionRequest, on_media_request: bernOnMediaRequest,
            on_media_state: bernOnMediaState, on_query: bernOnQuery)
        bern_platform_install_with_reply(nil, bernPlatformRequest)
        // Declared resources live in the bundle's Resources directory; the
        // engine resolves them by name through the host.
        let resources = Array((Bundle.main.resourceURL?.path ?? "").utf8)
        let started = resources.withUnsafeBufferPointer { pointer in
            bern_app_start(fingerprint, pointer.baseAddress, pointer.count, callbacks, &error)
        }
        guard let app = started else {
            startupError = String(decoding: Self.take(error), as: UTF8.self)
            return
        }
        _ = Self.take(error)
        handle = app
        engineID = String(decoding: Self.take(bern_app_engine_id(app)), as: UTF8.self)
        channel = String(decoding: Self.take(bern_app_channel(app)), as: UTF8.self)
        receiveState(Self.take(bern_app_snapshot(app)))
        #if !os(watchOS)
        BernKernelClock.shared.serve(app)
        #endif
        BernMedia.shared.attachExecutor()
        BernMedia.shared.receive(Self.take(bern_media_snapshot(app)))
        platformDidStart()
    }

    func stop() {
        // No kernel frame may reach the app once it is gone.
        #if !os(watchOS)
        BernKernelClock.shared.serve(nil)
        #endif
        if let handle { bern_app_stop(handle) }
        handle = nil
    }

    private static func take(_ buffer: BernBuffer) -> [UInt8] {
        defer { bern_buffer_free(buffer) }
        guard let pointer = buffer.ptr, buffer.len > 0 else { return [] }
        return Array(UnsafeBufferPointer(start: pointer, count: Int(buffer.len)))
    }

    // MARK: Engine state and commands

    func receiveState(_ bytes: [UInt8]) {
        var reader = BernReader(bytes)
        do {
            let next = try reader.u64()
            guard next >= revision else { return }
            revision = next
            let count = try reader.u32()
            BernTiming.note("state \(next), \(count) fields")
            for _ in 0..<count {
                let field = try reader.u32()
                try apply?(field, &reader)
            }
        } catch {
            failure = BernFailure(window: nil, code: "invalid_state", message: "\(error)")
        }
    }

    /// Dispatch an engine command; `window` receives a failure alert.
    func dispatch(
        _ command: UInt32, window: String?, _ encode: (inout BernWriter) -> Void,
        success: ((inout BernReader) throws -> Void)? = nil
    ) {
        send(command, window: window, encode: encode, reply: BernPendingReply(window: window, success: success))
    }

    /// Dispatch an engine command and learn whether it succeeded.
    func dispatch(
        _ command: UInt32, window: String?, encode: (inout BernWriter) -> Void,
        completion: (@MainActor (BernCommandFailure?) -> Void)?
    ) {
        send(command, window: window, encode: encode, reply: BernPendingReply(window: window, completion: completion))
    }

    private func send(
        _ command: UInt32, window: String?, encode: (inout BernWriter) -> Void, reply: BernPendingReply
    ) {
        guard let handle else {
            reply.completion?(BernCommandFailure(code: "engine_stopped", message: "the engine is not running"))
            return
        }
        var writer = BernWriter()
        encode(&writer)
        let token = nextToken
        nextToken += 1
        replies[token] = reply
        BernTiming.note("command \(command)")
        writer.bytes.withUnsafeBufferPointer { buffer in
            bern_app_dispatch(handle, command, buffer.baseAddress, buffer.count, token)
        }
    }

    /// Dispatch a media command; `window` receives a failure alert.
    func dispatchMedia(_ command: UInt32, window: String?, _ encode: (inout BernWriter) -> Void) {
        guard let handle else { return }
        var writer = BernWriter()
        encode(&writer)
        let token = nextToken
        nextToken += 1
        replies[token] = BernPendingReply(window: window)
        writer.bytes.withUnsafeBufferPointer { buffer in
            bern_media_dispatch(handle, command, buffer.baseAddress, buffer.count, token)
        }
    }

    func mediaCall(_ call: BernMediaCall, _ bytes: [UInt8]) -> [UInt8] {
        guard let handle else { return [] }
        let buffer = bytes.withUnsafeBufferPointer { pointer in
            switch call {
            case .attachExecutor: bern_media_executor_attached(handle, pointer.baseAddress, pointer.count)
            case .create: bern_media_create(handle, pointer.baseAddress, pointer.count)
            case .bind: bern_media_bind(handle, pointer.baseAddress, pointer.count)
            case .attachKernel: bern_media_kernel_attach(handle, pointer.baseAddress, pointer.count)
            }
        }
        return Self.take(buffer)
    }

    func mediaPost(_ post: BernMediaPost, _ bytes: [UInt8]) {
        guard let handle else { return }
        bytes.withUnsafeBufferPointer { pointer in
            switch post {
            case .release: bern_media_release(handle, pointer.baseAddress, pointer.count)
            case .view: bern_media_view(handle, pointer.baseAddress, pointer.count)
            case .complete: bern_media_complete(handle, pointer.baseAddress, pointer.count)
            case .event: bern_media_event(handle, pointer.baseAddress, pointer.count)
            case .surfaceAttach: bern_media_surface_attach(handle, pointer.baseAddress, pointer.count)
            case .surfaceResize: bern_media_surface_resize(handle, pointer.baseAddress, pointer.count)
            case .surfaceDetach: bern_media_surface_detach(handle, pointer.baseAddress, pointer.count)
            }
        }
    }

    /// Read a `0` or `1, code, message` answer.
    func status(_ bytes: [UInt8]) -> BernCommandFailure? {
        var reader = BernReader(bytes)
        guard let status = try? reader.u8() else {
            return BernCommandFailure(code: "engine_stopped", message: "the engine is not running")
        }
        guard status != 0 else { return nil }
        return BernCommandFailure(code: (try? reader.text()) ?? "failed", message: (try? reader.text()) ?? "")
    }

    func receiveReply(_ token: UInt64, _ bytes: [UInt8]) {
        guard let pending = replies.removeValue(forKey: token) else { return }
        var reader = BernReader(bytes)
        do {
            let status = try reader.u8()
            _ = try reader.u64()
            if status == 0 {
                try pending.success?(&reader)
                pending.completion?(nil)
            } else {
                let code = try reader.text()
                let message = try reader.text()
                failure = BernFailure(window: pending.window, code: code, message: message)
                pending.completion?(BernCommandFailure(code: code, message: message))
            }
        } catch {
            failure = BernFailure(window: pending.window, code: "invalid_reply", message: "\(error)")
            pending.completion?(BernCommandFailure(code: "invalid_reply", message: "\(error)"))
        }
    }

    // MARK: Queries

    /// Open a subscription to catalog query `index` for a window instance;
    /// later states of it go to `receive`.
    func queryOpen(
        _ context: BernWindowContext, index: UInt32, receive: @escaping @MainActor ([UInt8]) -> Void
    ) throws -> UInt64 {
        guard let handle, context.generation > 0 else {
            throw BernCommandFailure(code: "target_not_found", message: "the window is not attached")
        }
        var reader = BernReader(Self.take(bern_query_open(handle, context.kind, context.generation, index)))
        guard try reader.u8() == 0 else {
            throw BernCommandFailure(code: try reader.text(), message: try reader.text())
        }
        let subscription = try reader.u64()
        queries[subscription] = receive
        return subscription
    }

    /// Ask for new parameters; returns the subscription's state right away.
    func queryRequest(_ subscription: UInt64, _ params: [UInt8]) throws -> [UInt8] {
        guard let handle else {
            throw BernCommandFailure(code: "engine_stopped", message: "the engine is not running")
        }
        let bytes = params.withUnsafeBufferPointer { buffer in
            Self.take(bern_query_request(handle, subscription, buffer.baseAddress, buffer.count))
        }
        var reader = BernReader(bytes)
        guard try reader.u8() == 0 else {
            throw BernCommandFailure(code: try reader.text(), message: try reader.text())
        }
        return Array(bytes.dropFirst())
    }

    func queryClose(_ subscription: UInt64) {
        queries[subscription] = nil
        if let handle { bern_query_close(handle, subscription) }
    }

    func receiveQuery(_ subscription: UInt64, _ bytes: [UInt8]) {
        queries[subscription]?(bytes)
    }

    // MARK: Windows

    static func instanceSlot(_ kindID: String, key: String = "") -> String {
        key.isEmpty ? kindID : "\(kindID)\0\(key)"
    }

    static func splitInstanceSlot(_ slot: String) -> (kind: String, key: String) {
        guard let separator = slot.firstIndex(of: "\0") else {
            return (slot, "")
        }
        return (String(slot[..<separator]), String(slot[slot.index(after: separator)...]))
    }

    func windowContext(_ kindID: String, key: String = "") -> BernWindowContext? {
        windows[Self.instanceSlot(kindID, key: key)]
    }

    func windowOpened(_ context: BernWindowContext) {
        attach(context)
    }

    func attach(_ context: BernWindowContext) {
        let slot = context.instanceSlot
        guard let handle, !context.isReleased, windows[slot] !== context else { return }
        let raw: BernBuffer
        if context.key.isEmpty {
            raw = bern_window_opened(handle, context.kind)
        } else {
            let keyBytes = Array(context.key.utf8)
            raw = keyBytes.withUnsafeBufferPointer { buffer in
                bern_window_opened_keyed(handle, context.kind, buffer.baseAddress, buffer.count)
            }
        }
        var reader = BernReader(Self.take(raw))
        do {
            guard try reader.u8() == 0 else { return }
            let generation = try reader.u64()
            let id = try reader.text()
            let count = try reader.u32()
            for _ in 0..<count {
                let index = try reader.u32()
                guard let session = context.sessions.first(where: { type(of: $0).bernIndex == index }) else {
                    throw BernDecodeError(message: "unknown session \(index)")
                }
                try session.load(&reader)
            }
            context.attached(generation: generation, id: id)
            windows[slot] = context
            windowRevision &+= 1
            #if os(macOS)
            BernStatusArea.windowsChanged(anyOpen: BernStatusArea.hasDockWindow)
            #endif
            context.reportFacts()
            BernSnapshot.schedule()
            for request in pendingOpens.removeValue(forKey: slot) ?? [] {
                complete(request, command: 8) { $0.text(id) }
            }
        } catch {
            failure = BernFailure(window: nil, code: "invalid_window", message: "\(error)")
        }
    }

    func windowClosed(_ context: BernWindowContext) {
        detach(context)
        #if os(macOS)
        releaseFloatingPanel(for: context)
        #endif
    }

    func detach(_ context: BernWindowContext) {
        let slot = context.instanceSlot
        guard let handle, windows[slot] === context else { return }
        windows[slot] = nil
        windowRevision &+= 1
        #if os(macOS)
        BernStatusArea.windowsChanged(anyOpen: BernStatusArea.hasDockWindow)
        #endif
        BernMedia.shared.windowClosed(context.id)
        let closedGeneration = context.generation
        context.detached()
        bern_window_closed(handle, context.kind, closedGeneration)
        #if os(macOS)
        quitWindowDetached()
        #endif
    }

    func sessionSet(
        _ context: BernWindowContext, session: UInt32, field: UInt32, _ encode: (inout BernWriter) -> Void
    ) -> Bool {
        guard let handle, context.generation > 0 else { return false }
        BernTiming.note("draft \(session).\(field)")
        var writer = BernWriter()
        encode(&writer)
        let result = writer.bytes.withUnsafeBufferPointer { buffer in
            Self.take(
                bern_session_set(
                    handle, context.kind, context.generation, session, field, buffer.baseAddress,
                    buffer.count))
        }
        return result.first == 0
    }

    func toggleFullscreen(_ kindID: String, key: String = "") {
        #if os(macOS)
        guard let context = windows[Self.instanceSlot(kindID, key: key)], context.pendingClose == nil,
              let window = context.platform.nsWindow, window.attachedSheet == nil else { return }
        window.toggleFullScreen(nil)
        #endif
    }

    /// Request closing a window kind's instance through the close protocol.
    func close(_ kindID: String, key: String = "") {
        let slot = Self.instanceSlot(kindID, key: key)
        guard let context = windows[slot] else {
            #if os(macOS)
            if let panel = platform.floatingPanels[slot] {
                panel.close()
            }
            #endif
            return
        }
        do {
            _ = try requestClose(context)
        } catch let problem as BernCommandFailure {
            failure = BernFailure(window: context.id, code: problem.code, message: problem.message)
        } catch {}
    }

    /// Activate an existing window instance or open it when closed.
    func activate(_ kindID: String, key: String = "") {
        let slot = Self.instanceSlot(kindID, key: key)
        if let context = windows[slot] {
            try? activate(context)
        } else {
            open(kindID, key: key)
        }
    }

    // MARK: Close protocol

    func unavailable(_ context: BernWindowContext, _ action: String) -> BernCommandFailure {
        BernCommandFailure(code: "target_unavailable", message: "`\(context.id)` cannot \(action) now")
    }

    func isBlocked(_ windowID: String) -> Bool {
        windows.values.contains { $0.id == windowID && $0.pendingClose != nil }
    }

    /// Run the window's declared close check and ask the session runtime
    /// whether to close now or to wait for a confirmation decision. A
    /// pending confirmation is returned again rather than asked twice.
    func requestClose(_ context: BernWindowContext) throws -> BernCloseResult {
        guard let handle, context.generation > 0 else {
            throw BernCommandFailure(code: "target_not_found", message: "the window is not attached")
        }
        try checkClosable(context)
        let check = context.closeCheck
        let needsConfirmation = check?.needsConfirmation() ?? false
        let canSave = check?.save != nil
        var reader = BernReader(
            Self.take(
                bern_window_request_close(
                    handle, context.kind, context.generation, needsConfirmation ? 1 : 0, canSave ? 1 : 0)))
        if try reader.u8() != 0 {
            throw BernCommandFailure(code: try reader.text(), message: try reader.text())
        }
        if try reader.u8() == 0 {
            let closedID = context.id
            finishClose(context)
            return BernCloseResult(outcome: .closed, window: closedID)
        }
        let pending = BernPendingClose(
            id: try reader.text(), message: check?.message() ?? "", canSave: canSave,
            draftRevision: try reader.u64())
        if context.pendingClose != pending { context.pendingClose = pending }
        BernSnapshot.schedule()
        return BernCloseResult(
            outcome: .confirmationRequired, window: context.id, confirmation: pending.id,
            draftRevision: pending.draftRevision, decisions: pending.decisions, message: pending.message)
    }

    /// Apply a decision from the dialog or from an external entry. A save
    /// that fails keeps the window open.
    func confirmClose(
        _ context: BernWindowContext, confirmation: String, decision: BernCloseDecision,
        completion: @escaping @MainActor (Result<BernCloseResult, BernCommandFailure>) -> Void
    ) {
        guard let handle else {
            #if os(macOS)
            cancelQuitIfPending()
            #endif
            completion(.failure(BernCommandFailure(code: "engine_stopped", message: "the engine is not running")))
            return
        }
        var writer = BernWriter()
        writer.text(confirmation)
        writer.u32(decision.rawValue)
        let bytes = writer.bytes.withUnsafeBufferPointer { buffer in
            Self.take(bern_window_confirm_close(handle, context.kind, context.generation, buffer.baseAddress, buffer.count))
        }
        var reader = BernReader(bytes)
        let revision = context.pendingClose?.draftRevision ?? 0
        do {
            if try reader.u8() != 0 {
                let problem = BernCommandFailure(code: try reader.text(), message: try reader.text())
                // A stale confirmation no longer describes the window.
                if problem.code == "stale_confirmation", context.pendingClose?.id == confirmation {
                    context.pendingClose = nil
                }
                #if os(macOS)
                cancelQuitIfPending()
                #endif
                completion(.failure(problem))
                return
            }
            let step = try reader.u8()
            context.pendingClose = nil
            BernSnapshot.schedule()
            switch step {
            case 0:
                finishClose(context)
                completion(.success(BernCloseResult(outcome: .closed, window: context.id, draftRevision: revision)))
                #if os(macOS)
                continueQuitIfPending()
                #endif
            case 1:
                guard let save = context.closeCheck?.save else {
                    #if os(macOS)
                    cancelQuitIfPending()
                    #endif
                    completion(.failure(BernCommandFailure(code: "invalid_params", message: "no save command")))
                    return
                }
                save { [weak self] problem in
                    if let problem {
                        #if os(macOS)
                        self?.cancelQuitIfPending()
                        #endif
                        completion(
                            .success(
                                BernCloseResult(
                                    outcome: .rejected, window: context.id, draftRevision: revision,
                                    reason: "save_failed: \(problem.code): \(problem.message)")))
                    } else {
                        self?.finishClose(context)
                        completion(.success(BernCloseResult(outcome: .closed, window: context.id, draftRevision: revision)))
                        #if os(macOS)
                        self?.continueQuitIfPending()
                        #endif
                    }
                }
            default:
                #if os(macOS)
                cancelQuitIfPending()
                #endif
                completion(
                    .success(
                        BernCloseResult(outcome: .rejected, window: context.id, draftRevision: revision, reason: "cancelled")))
            }
        } catch {
            #if os(macOS)
            cancelQuitIfPending()
            #endif
            completion(.failure(BernCommandFailure(code: "invalid_reply", message: "\(error)")))
        }
    }

    /// Decide from the window's own dialog.
    func decide(_ context: BernWindowContext, _ pending: BernPendingClose, _ decision: BernCloseDecision) {
        confirmClose(context, confirmation: pending.id, decision: decision) { _ in }
    }

    /// Open windows declared `initial: open` once per session.
    func openInitial(_ kindIDs: [String]) {
        guard !openedInitial else { return }
        openedInitial = true
        for kindID in kindIDs { open(kindID) }
    }

    // MARK: Session commands from external entries

    func receiveSessionRequest(_ request: UInt64, _ bytes: [UInt8]) {
        var reader = BernReader(bytes)
        do {
            let command = try reader.u32()
            try run(command, request: request, &reader)
        } catch let failure as BernCommandFailure {
            fail(request, failure)
        } catch {
            fail(request, BernCommandFailure(code: "invalid_request", message: "\(error)"))
        }
    }

    func fail(_ request: UInt64, _ failure: BernCommandFailure) {
        var writer = BernWriter()
        writer.u8(1)
        writer.text(failure.code)
        writer.text(failure.message)
        send(request, writer.bytes)
    }

    func complete(_ request: UInt64, command: UInt32, _ result: (inout BernWriter) -> Void) {
        var writer = BernWriter()
        writer.u8(0)
        writer.u32(command)
        result(&writer)
        send(request, writer.bytes)
    }

    private func send(_ request: UInt64, _ bytes: [UInt8]) {
        guard let handle else { return }
        bytes.withUnsafeBufferPointer { buffer in
            bern_session_complete(handle, request, buffer.baseAddress, buffer.count)
        }
        BernSnapshot.schedule()
    }

    private func optionalKey(_ reader: inout BernReader) throws -> String {
        guard !reader.isAtEnd else { return "" }
        return (try String?(bern: &reader)) ?? ""
    }

    private func window(_ id: String, key: String = "") throws -> BernWindowContext {
        if !key.isEmpty {
            let slot = Self.instanceSlot(id, key: key)
            if let context = windows[slot] {
                return context
            }
            throw BernCommandFailure(code: "target_not_found", message: "no open window `\(id)` with key `\(key)`")
        }
        guard let context = windows.values.first(where: { $0.id == id }) else {
            throw BernCommandFailure(code: "target_not_found", message: "no open window `\(id)`")
        }
        return context
    }

    private func defaultWindow() throws -> BernWindowContext {
        if let primary = kinds.first?.id, let context = windows[primary] {
            return context
        }
        if let first = windows.values.first {
            return first
        }
        throw BernCommandFailure(code: "target_not_found", message: "no open window")
    }

    /// Command indices follow the framework session catalog order.
    private func run(_ command: UInt32, request: UInt64, _ reader: inout BernReader) throws {
        switch command {
        case 0:  // ui.inspect
            let entries = controls.all
            complete(request, command: command) { writer in
                writer.u32(UInt32(entries.count))
                for entry in entries {
                    writer.text(entry.target)
                    writer.text(entry.window)
                    writer.text(entry.role)
                    writer.text(entry.label)
                    writer.u8(entry.enabled ? 1 : 0)
                    let value: String? = entry.actions.value.flatMap { $0() }
                    value.encode(bern: &writer)
                    let reason: String? =
                        isBlocked(entry.window) ? "blocked_by_modal" : (entry.enabled ? nil : "disabled")
                    reason.encode(bern: &writer)
                }
            }
        case 1:  // ui.activate
            let entry = try controls.find(try reader.text())
            guard let activate = entry.actions.activate else { throw unsupported(entry, "activate") }
            activate()
            complete(request, command: command) { _ in }
        case 2:  // ui.edit
            let entry = try controls.find(try reader.text())
            let value = try reader.text()
            guard let edit = entry.actions.edit else { throw unsupported(entry, "edit") }
            edit(value)
            complete(request, command: command) { _ in }
        case 3:  // ui.submit
            let entry = try controls.find(try reader.text())
            guard let submit = entry.actions.submit else { throw unsupported(entry, "submit") }
            submit()
            complete(request, command: command) { _ in }
        case 4:  // ui.set_bool
            let entry = try controls.find(try reader.text())
            let value = try Bool(bern: &reader)
            guard let set = entry.actions.setBool else { throw unsupported(entry, "set_bool") }
            set(value)
            complete(request, command: command) { _ in }
        case 5:  // ui.set_number
            let entry = try controls.find(try reader.text())
            let value = try reader.f64()
            guard let set = entry.actions.setNumber else { throw unsupported(entry, "set_number") }
            set(value)
            complete(request, command: command) { _ in }
        case 6:  // ui.select
            let entry = try controls.find(try reader.text())
            let option = try reader.text()
            guard let select = entry.actions.select else { throw unsupported(entry, "select") }
            guard select(option) else {
                throw BernCommandFailure(code: "invalid_params", message: "`\(entry.target)` has no option `\(option)`")
            }
            complete(request, command: command) { _ in }
        case 7:  // ui.back
            let entry = try controls.find(try reader.text())
            guard let back = entry.actions.back else { throw unsupported(entry, "back") }
            guard back() else {
                throw BernCommandFailure(code: "target_unavailable", message: "nothing to go back to")
            }
            complete(request, command: command) { _ in }
        case 8:  // window.open
            let kindID = try reader.text()
            let key = try optionalKey(&reader)
            guard let kind = kinds.first(where: { $0.id == kindID }) else {
                throw BernCommandFailure(code: "target_not_found", message: "no window kind `\(kindID)`")
            }
            let resolvedKey = kind.isMulti ? key : ""
            let slot = Self.instanceSlot(kindID, key: resolvedKey)
            if let existing = windows[slot] {
                open(kindID, key: resolvedKey)
                complete(request, command: command) { $0.text(existing.id) }
            } else {
                pendingOpens[slot, default: []].append(request)
                open(kindID, key: resolvedKey)
            }
        case 9:  // window.close
            let target = try reader.text()
            let key = try optionalKey(&reader)
            let context = try window(target, key: key)
            let result = try requestClose(context)
            complete(request, command: command) { result.encode(&$0) }
        case 10:  // window.activate
            let target = try reader.text()
            let key = try optionalKey(&reader)
            let context = try window(target, key: key)
            try activate(context)
            complete(request, command: command) { _ in }
        case 11:  // window.confirm_close
            let context = try window(try reader.text())
            let confirmation = try reader.text()
            guard let decision = BernCloseDecision(rawValue: try reader.u32()) else {
                throw BernCommandFailure(code: "invalid_params", message: "unknown close decision")
            }
            confirmClose(context, confirmation: confirmation, decision: decision) { [weak self] result in
                switch result {
                case .success(let result): self?.complete(request, command: command) { result.encode(&$0) }
                case .failure(let problem): self?.fail(request, problem)
                }
            }
        case 12:  // window.list is answered by the session runtime
            throw BernCommandFailure(code: "unknown_command", message: "window.list is answered by the runtime")
        case 13:  // window.minimize
            try minimize(try window(try reader.text()), request: request, command: command)
        case 14:  // window.restore
            try restore(try window(try reader.text()), request: request, command: command)
        case 15:  // window.maximize
            try maximize(try window(try reader.text()), request: request, command: command)
        case 16:  // window.move
            let context = try window(try reader.text())
            try move(context, x: try reader.f64(), y: try reader.f64(), request: request, command: command)
        case 17:  // window.resize
            let context = try window(try reader.text())
            try resize(context, width: try reader.f64(), height: try reader.f64(), request: request, command: command)
        case 18:  // ui.language
            complete(request, command: command) { writer in writer.text(BernLanguage.shared.current) }
        case 19:  // ui.set_language
            let language = try reader.text()
            guard BernLanguage.shared.select(language) else {
                throw BernCommandFailure(
                    code: "unsupported_language",
                    message: "`\(language)` is not supported; supported: \(BernLanguage.shared.supported.joined(separator: ", "))")
            }
            complete(request, command: command) { _ in }
        case 20:  // ui.focus
            let entry = try controls.find(try reader.text())
            guard let focus = entry.actions.focus else { throw unsupported(entry, "focus") }
            focus()
            complete(request, command: command) { _ in }
        case 21:  // ui.set_file
            let entry = try controls.find(try reader.text())
            let text = try reader.text()
            guard let give = entry.actions.setFile else { throw unsupported(entry, "set_file") }
            guard let url = URL(string: text), ["file", "http", "https"].contains(url.scheme?.lowercased() ?? "")
            else {
                throw BernCommandFailure(code: "invalid_url", message: "`\(text)` is not a file:// or http(s) URL")
            }
            guard BernFiles.accepts(url, kinds: entry.actions.fileKinds) else {
                throw BernCommandFailure(
                    code: "unsupported_file",
                    message: "`\(entry.target)` takes \(entry.actions.fileKinds), not `\(url.lastPathComponent)`")
            }
            give(url)
            complete(request, command: command) { _ in }
        case 25:  // window.sync_overlay
            let overlayID = try reader.text()
            syncOverlay(overlayID)
            complete(request, command: command) { _ in }
        case 26:  // window.screenshot
            let targetID = try String?(bern: &reader)
            _ = try String?(bern: &reader)
            let context = try targetID.map { try window($0) } ?? defaultWindow()
            let shot = try screenshot(context)
            complete(request, command: command) { shot.encode(&$0) }
        default:
            throw BernCommandFailure(code: "unknown_command", message: "unknown session command \(command)")
        }
    }

    private func unsupported(_ entry: BernControlEntry, _ action: String) -> BernCommandFailure {
        BernCommandFailure(code: "target_unavailable", message: "`\(entry.target)` (\(entry.role)) does not support \(action)")
    }
}

// MARK: - Close protocol types

/// A window's declared close check, generated from its `Window` declaration.
struct BernCloseCheck {
    /// Whether closing needs a decision, evaluated when closing is requested.
    let needsConfirmation: @MainActor () -> Bool
    /// The declared confirmation message.
    let message: @MainActor () -> String
    /// The declared save command; it reports whether it succeeded.
    let save: (@MainActor (@escaping @MainActor (BernCommandFailure?) -> Void) -> Void)?
}

/// A close confirmation waiting for a decision.
struct BernPendingClose: Identifiable, Equatable {
    let id: String
    let message: String
    let canSave: Bool
    let draftRevision: UInt64

    var decisions: [BernCloseDecision] { canSave ? [.save, .discard, .cancel] : [.discard, .cancel] }
}

/// Decisions in the order of the session catalog's `CloseDecision`.
enum BernCloseDecision: UInt32 {
    case save, discard, cancel
}

/// The session catalog's `CloseResult`, encoded field by field.
struct BernCloseResult {
    enum Outcome: UInt32 {
        case closed, rejected, confirmationRequired
    }

    let outcome: Outcome
    let window: String
    var confirmation: String? = nil
    var draftRevision: UInt64 = 0
    var decisions: [BernCloseDecision] = []
    var message: String? = nil
    var reason: String? = nil

    func encode(_ writer: inout BernWriter) {
        writer.u32(outcome.rawValue)
        writer.text(window)
        confirmation.encode(bern: &writer)
        writer.i64(Int64(draftRevision))
        writer.u32(UInt32(decisions.count))
        for decision in decisions { writer.u32(decision.rawValue) }
        message.encode(bern: &writer)
        reason.encode(bern: &writer)
    }
}

/// The session catalog's `WindowScreenshot`, encoded field by field.
struct BernScreenshotResult {
    let window: String
    let width: Int64
    let height: Int64
    let scale: Double
    let mime: String = "image/png"
    let data: String

    func encode(_ writer: inout BernWriter) {
        writer.text(window)
        writer.i64(width)
        writer.i64(height)
        writer.f64(scale)
        writer.text(mime)
        Optional<String>.none.encode(bern: &writer)
        Optional<String>.some(data).encode(bern: &writer)
    }
}

// MARK: - Queries

/// What a query subscription shows, as the session runtime reports it.
enum BernQueryPhase<Data> {
    case idle
    case loading
    case ready(Data)
    /// New parameters are loading; the previous data stays visible.
    case refreshing(Data)
    /// The last request failed; data from the last success stays visible.
    case failed(previous: Data?, code: String, message: String)

    var needsStatusHeader: Bool {
        switch self {
        case .idle, .loading, .failed(previous: .none, code: _, message: _): return true
        default: return false
        }
    }
}

/// A query nested in a ZStack or HStack still places its initial status
/// below its header. Once answered, the success layout stands on its own.
struct BernQueryStatusLayout<Header: View, Content: View>: View {
    let active: Bool
    @ViewBuilder let header: () -> Header
    @ViewBuilder let content: () -> Content

    var body: some View {
        Group {
            if active {
                VStack(alignment: .leading, spacing: 0) {
                    header()
                    content()
                }
            } else {
                content()
            }
        }
        .animation(nil, value: active)
    }
}

/// Releases a query subscription and its control registration when the
/// owning view's identity ends — also when its window closes.
final class BernQueryOwner: @unchecked Sendable {
    var subscription: UInt64?
    var control: UUID?

    deinit {
        let subscription = subscription
        let control = control
        DispatchQueue.main.async {
            MainActor.assumeIsolated {
                if let subscription { BernHost.shared.queryClose(subscription) }
                if let control { BernHost.shared.controls.remove(control) }
            }
        }
    }
}

/// One subscription to a catalog query. Every parameter change is a new
/// request with a new version; the session runtime cancels the previous
/// request and forwards only the answer for the current version, and
/// states older than the last one shown are ignored here as well.
@MainActor
@Observable
final class BernQuery<Data: BernCodable> {
    private(set) var phase: BernQueryPhase<Data> = .idle
    @ObservationIgnored let index: UInt32
    @ObservationIgnored private var version: UInt64 = 0
    @ObservationIgnored private var lastReady: Data?
    @ObservationIgnored private let owner = BernQueryOwner()
    @ObservationIgnored private var generation: UInt64 = 0
    @ObservationIgnored private var requested: [UInt8]?
    @ObservationIgnored private var wanted: (window: BernWindowContext, params: [UInt8])?
    @ObservationIgnored private var registeredTarget: String?
    @ObservationIgnored private var scheduled = false
    @ObservationIgnored var count: ((Data) -> Int)?

    init(index: UInt32) {
        self.index = index
    }

    /// Called while the view renders: remember the parameters it shows and
    /// request them after the update, never during it.
    func want(_ window: BernWindowContext, params: [UInt8], target: String?) {
        guard window.generation > 0 else { return }
        // A retry target belongs to the presentation, not to the request.
        if let target {
            if registeredTarget != target || window.generation != generation {
                register(window, target: target)
                registeredTarget = target
            }
        } else if let token = owner.control {
            BernHost.shared.controls.remove(token)
            owner.control = nil
            registeredTarget = nil
        }
        if window.generation == generation, params == requested, owner.subscription != nil {
            wanted = nil
            return
        }
        wanted = (window, params)
        guard !scheduled else { return }
        scheduled = true
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated { self?.flush() }
        }
    }

    private func flush() {
        scheduled = false
        guard let (window, params) = wanted else { return }
        wanted = nil
        let host = BernHost.shared
        do {
            if owner.subscription != nil, generation != window.generation {
                close()
            }
            if owner.subscription == nil {
                owner.subscription = try host.queryOpen(window, index: index) { [weak self] bytes in
                    self?.receive(bytes)
                }
                generation = window.generation
            }
            if params != requested { request(params) }
        } catch let problem as BernCommandFailure {
            phase = .failed(previous: nil, code: problem.code, message: problem.message)
        } catch {}
    }

    private func request(_ params: [UInt8]) {
        guard let subscription = owner.subscription else { return }
        requested = params
        do {
            receive(try BernHost.shared.queryRequest(subscription, params))
        } catch let problem as BernCommandFailure {
            phase = .failed(previous: nil, code: problem.code, message: problem.message)
        } catch {}
    }

    /// Ask again with the current parameters.
    func retry() {
        if let requested { request(requested) }
    }

    private func close() {
        if let subscription = owner.subscription { BernHost.shared.queryClose(subscription) }
        owner.subscription = nil
        requested = nil
        version = 0
        lastReady = nil
    }

    /// The query as a control: `ui.inspect` reports its state and
    /// `ui.activate` asks again.
    private func register(_ window: BernWindowContext, target: String) {
        let token = owner.control ?? UUID()
        owner.control = token
        BernHost.shared.controls.register(
            token,
            BernControlEntry(
                target: target, window: window.id, role: "query", label: "", enabled: true,
                actions: BernControlActions(
                    activate: { [weak self] in self?.retry() },
                    value: { [weak self] in self?.summary })))
    }

    func receive(_ bytes: [UInt8]) {
        var reader = BernReader(bytes)
        do {
            let next = try reader.u64()
            guard next >= version else { return }
            let phase: BernQueryPhase<Data>
            switch try reader.u8() {
            case 0: phase = .idle
            case 1: phase = lastReady.map { .refreshing($0) } ?? .loading
            case 2:
                let data = try Data(bern: &reader)
                lastReady = data
                phase = .ready(data)
            case 3: phase = .refreshing(try Data(bern: &reader))
            case 4:
                let previous = try reader.u8() == 1 ? try Data(bern: &reader) : nil
                phase = .failed(previous: previous, code: try reader.text(), message: try reader.text())
            default: throw BernDecodeError(message: "unknown query phase")
            }
            version = next
            self.phase = phase
            BernSnapshot.schedule()
        } catch {
            phase = .failed(previous: nil, code: "invalid_state", message: "\(error)")
        }
    }

    /// Machine-readable state for `ui.inspect`.
    var summary: String {
        let size = { (data: Data) in self.count.map { " (\($0(data)))" } ?? "" }
        switch phase {
        case .idle: return "idle"
        case .loading: return "loading v\(version)"
        case .ready(let data): return "ready v\(version)\(size(data))"
        case .refreshing(let data): return "refreshing v\(version)\(size(data))"
        case .failed(let previous, let code, let message):
            return "failed v\(version) \(code): \(message)\(previous.map(size) ?? "")"
        }
    }
}

/// The page owns this state. Only the presentation (including layout
/// modifiers and controls) is conditional; no placeholder view is needed.
struct BernQueryScope<Data: BernCodable, Content: View>: View {
    let target: String
    let params: [UInt8]
    let isPresented: Bool
    let content: (BernQueryPhase<Data>, @escaping () -> Void) -> Content
    @Environment(BernWindowContext.self) private var window
    @Environment(\.bernItemKeys) private var keys
    @State private var query: BernQuery<Data>

    init(
        _ type: Data.Type, query index: UInt32, target: String, params: [UInt8], presented: Bool,
        count: ((Data) -> Int)?,
        @ViewBuilder content: @escaping (BernQueryPhase<Data>, @escaping () -> Void) -> Content
    ) {
        self.target = target
        self.params = params
        self.isPresented = presented
        self.content = content
        let query = BernQuery<Data>(index: index)
        query.count = count
        _query = State(initialValue: query)
    }

    var body: some View {
        let _ = query.want(window, params: params, target: isPresented ? target + keys : nil)
        Group {
            if isPresented {
                content(query.phase, query.retry)
            }
        }
        // An animated page switch must not leave the old query rows in the
        // hierarchy for an exit transition. Phase changes keep their own motion.
        .animation(nil, value: isPresented)
    }
}

/// Standard controls for one presentation of a query, without owning it.
struct BernQueryView<Data: BernCodable, Shown, Content: View, Skeleton: View>: View {
    let phase: BernQueryPhase<Data>
    let retry: () -> Void
    let loading: String
    let empty: String?
    let emptyIcon: String
    let failed: String
    let shown: (Data) -> Shown?
    let skeleton: (() -> Skeleton)?
    let content: (Shown) -> Content
    #if os(iOS)
    @Environment(\.bernSearchEmpty) private var searchEmpty
    #endif

    init(
        phase: BernQueryPhase<Data>, retry: @escaping () -> Void, loading: String,
        empty: String?, emptyIcon: String, failed: String, shown: @escaping (Data) -> Shown?,
        @ViewBuilder skeleton: @escaping () -> Skeleton,
        @ViewBuilder content: @escaping (Shown) -> Content
    ) {
        self.phase = phase
        self.retry = retry
        self.loading = loading
        self.empty = empty
        self.emptyIcon = emptyIcon
        self.failed = failed
        self.shown = shown
        self.skeleton = skeleton
        self.content = content
    }

    init(
        phase: BernQueryPhase<Data>, retry: @escaping () -> Void, loading: String,
        empty: String?, emptyIcon: String, failed: String, shown: @escaping (Data) -> Shown?,
        @ViewBuilder content: @escaping (Shown) -> Content
    ) where Skeleton == EmptyView {
        self.phase = phase
        self.retry = retry
        self.loading = loading
        self.empty = empty
        self.emptyIcon = emptyIcon
        self.failed = failed
        self.shown = shown
        self.skeleton = nil
        self.content = content
    }

    private var readyData: Data? {
        switch phase {
        case .ready(let data), .refreshing(let data): return data
        default: return nil
        }
    }

    private var isRefreshing: Bool {
        if case .refreshing = phase { return true }
        return false
    }

    var body: some View {
        if skeleton != nil, case .failed = phase {
            failedBody
        } else if let skeleton {
            let isLoading: Bool = switch phase {
            case .idle, .loading: true
            default: false
            }
            BernSkeletonHost(active: isLoading, loadingLabel: loading) {
                skeleton()
            } content: {
                if let data = readyData {
                    // Keep one structural identity while parameters refresh, so
                    // keyed grids retain their cells, scroll position and reflow.
                    presented(data)
                        .overlay(alignment: .topTrailing) {
                            if isRefreshing {
                                ProgressView().controlSize(.small).accessibilityLabel(Text(verbatim: loading))
                            }
                        }
                }
            }
        } else {
            switch phase {
            case .idle, .loading:
                BernQueryProgress(text: loading)
            case .ready(let data), .refreshing(let data):
                // Keep one structural identity while parameters refresh, so
                // keyed grids retain their cells, scroll position and reflow.
                presented(data)
                    .overlay(alignment: .topTrailing) {
                        if case .refreshing = phase {
                            ProgressView().controlSize(.small).accessibilityLabel(Text(verbatim: loading))
                        }
                    }
            case .failed:
                failedBody
            }
        }
    }

    @ViewBuilder private var failedBody: some View {
        if case .failed(let previous, _, let message) = phase {
            if let previous {
                BernQueryFailureRow(title: failed, message: message) { retry() }
                presented(previous)
            } else {
                ContentUnavailableView {
                    Label(failed, systemImage: "exclamationmark.triangle")
                } description: {
                    Text(verbatim: message)
                } actions: {
                    Button(BernText.string("bern.query.retry")) { retry() }
                }
                .frame(maxWidth: .infinity)
            }
        }
    }

    @ViewBuilder private func presented(_ data: Data) -> some View {
        if let value = shown(data) {
            content(value)
        } else if let empty {
            #if os(iOS)
            if let searchEmpty {
                // The search's results say it in the middle of the page.
                Color.clear
                    .frame(height: 0)
                    .listRowBackground(Color.clear)
                    .listRowSeparator(.hidden)
                    .onAppear { searchEmpty(empty) }
                    .onDisappear { searchEmpty(nil) }
            } else {
                ContentUnavailableView(empty, systemImage: emptyIcon)
                    .frame(maxWidth: .infinity)
            }
            #else
            ContentUnavailableView(empty, systemImage: emptyIcon)
                .frame(maxWidth: .infinity)
            #endif
        }
    }
}

/// Gentle breathing opacity modifier for skeleton placeholders, frozen under
/// Reduce Motion.
struct BernSkeletonPulse: ViewModifier {
    let baseOpacity: Double
    let pulse: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var dimmed = false

    func body(content: Content) -> some View {
        content
            .opacity(pulse && !reduceMotion && dimmed ? baseOpacity * 0.55 : baseOpacity)
            .onAppear {
                guard pulse, !reduceMotion else { return }
                withAnimation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true)) {
                    dimmed = true
                }
            }
            .onChange(of: reduceMotion) { _, reduced in
                if reduced {
                    dimmed = false
                } else if pulse {
                    withAnimation(.easeInOut(duration: 0.9).repeatForever(autoreverses: true)) {
                        dimmed = true
                    }
                }
            }
    }
}

/// Proportional width layout for flexible skeleton bars: `min(available, maxWidth) * fraction`,
/// so bars shrink naturally on narrow screens and watches without collapsing inside `HStack` + `Spacer`.
struct BernSkeletonBarLayout: Layout {
    let fraction: CGFloat
    let maxWidth: CGFloat?
    let height: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let fallback = maxWidth ?? 200
        let available = proposal.width ?? fallback
        let bounded = maxWidth.map { min(available, $0) } ?? available
        let width = bounded.isFinite ? max(0, bounded * fraction) : fallback * fraction
        return CGSize(width: width, height: height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for subview in subviews {
            subview.place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
        }
    }
}

/// Non-interactive theme-aware skeleton placeholder shape.
struct BernSkeleton: View {
    var width: CGFloat? = nil
    var height: CGFloat? = nil
    var fraction: CGFloat? = nil
    var maxWidth: CGFloat? = nil
    var aspect: CGFloat? = nil
    var corner: CGFloat = 8
    var shape: String = "rect"
    var baseOpacity: Double = 0.07
    var pulse: Bool = true

    @ViewBuilder private var fillShape: some View {
        Group {
            switch shape {
            case "capsule":
                Capsule(style: .continuous).fill(Color.primary)
            case "circle":
                Circle().fill(Color.primary)
            default:
                RoundedRectangle(cornerRadius: corner, style: .continuous).fill(Color.primary)
            }
        }
        .modifier(BernSkeletonPulse(baseOpacity: baseOpacity, pulse: pulse))
    }

    var body: some View {
        Group {
            if let width {
                if let height {
                    fillShape.frame(width: width, height: height)
                } else if let aspect, aspect > 0 {
                    fillShape.frame(width: width, height: width / aspect)
                } else if shape == "circle" {
                    fillShape.frame(width: width, height: width)
                } else {
                    fillShape.frame(width: width)
                }
            } else if let fraction {
                let h = height ?? 12
                BernSkeletonBarLayout(fraction: fraction, maxWidth: maxWidth, height: h) {
                    fillShape
                }
            } else if let aspect, aspect > 0 {
                fillShape
                    .frame(maxWidth: .infinity)
                    .aspectRatio(aspect, contentMode: .fit)
            } else if let height {
                fillShape.frame(maxWidth: .infinity).frame(height: height)
            } else {
                fillShape.frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

/// Stateful timer controller for `BernSkeletonHost`, surviving branch swaps
/// inside `Group` without cancelling the 120 ms anti-flicker task.
@MainActor
@Observable
private final class BernSkeletonDelay {
    var showSkeleton = false
    var hadContent: Bool
    var contentOpacity: Double = 1.0
    @ObservationIgnored private var lastActive: Bool?
    @ObservationIgnored private var delayTask: Task<Void, Never>?

    init(active: Bool) {
        self.hadContent = !active
    }

    func update(active: Bool, reduceMotion: Bool) {
        guard lastActive != active else { return }
        lastActive = active
        delayTask?.cancel()
        delayTask = nil
        if active {
            showSkeleton = false
            delayTask = Task { @MainActor [weak self] in
                try? await Task.sleep(nanoseconds: 120_000_000)
                guard !Task.isCancelled, let self, self.lastActive == true else { return }
                self.contentOpacity = reduceMotion ? 1.0 : 0.0
                self.showSkeleton = true
            }
        } else {
            let fromSkeleton = showSkeleton
            showSkeleton = false
            hadContent = true
            if fromSkeleton && !reduceMotion {
                withAnimation(.easeOut(duration: 0.15)) {
                    contentOpacity = 1.0
                }
            } else {
                contentOpacity = 1.0
            }
        }
    }

    deinit {
        delayTask?.cancel()
    }
}

/// Anti-flicker host switching between projected skeleton placeholders and real
/// content: waits 120 ms before revealing the skeleton so fast loads never flash,
/// and fades the real content in over 150 ms once ready.
struct BernSkeletonHost<Skeleton: View, Content: View>: View {
    let active: Bool
    let loadingLabel: String
    let skeleton: () -> Skeleton
    let content: () -> Content
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var delay: BernSkeletonDelay

    init(
        active: Bool,
        loadingLabel: String,
        @ViewBuilder skeleton: @escaping () -> Skeleton,
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.active = active
        self.loadingLabel = loadingLabel
        self.skeleton = skeleton
        self.content = content
        self._delay = State(initialValue: BernSkeletonDelay(active: active))
    }

    var body: some View {
        Group {
            if active {
                if delay.showSkeleton {
                    skeleton()
                        .allowsHitTesting(false)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel(Text(verbatim: loadingLabel))
                } else if delay.hadContent {
                    content()
                } else {
                    Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
                }
            } else {
                content()
                    .opacity(reduceMotion ? 1.0 : delay.contentOpacity)
            }
        }
        .onAppear { delay.update(active: active, reduceMotion: reduceMotion) }
        .onChange(of: active) { _, now in delay.update(active: now, reduceMotion: reduceMotion) }
    }
}

/// Small progress row shown while a query loads or refreshes.
struct BernQueryProgress: View {
    let text: String

    var body: some View {
        HStack(spacing: 8) {
            ProgressView().controlSize(.small)
            Text(verbatim: text).foregroundStyle(.secondary)
        }
        .accessibilityElement(children: .combine)
    }
}

/// A failure shown next to the data from the last success.
struct BernQueryFailureRow: View {
    let title: String
    let message: String
    let retry: () -> Void

    var body: some View {
        HStack {
            Label {
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: title)
                    Text(verbatim: message).font(.footnote).foregroundStyle(.secondary)
                }
            } icon: {
                Image(systemName: "exclamationmark.triangle")
            }
            Spacer()
            Button(BernText.string("bern.query.retry"), action: retry)
        }
    }
}

// MARK: - Window roots

/// Root of every window: attaches the instance to the session runtime,
/// provides environment objects and presents command failures.
/// `BERN_RENDER=active` draws the controls of every window as in the key
/// window, so window captures taken while another application is in front
/// show what the user sees in the window they use.
let bernRenderActive = ProcessInfo.processInfo.environment["BERN_RENDER"] == "active"

struct BernRenderActive: ViewModifier {
    func body(content: Content) -> some View {
        #if os(macOS)
        if bernRenderActive {
            content.environment(\.controlActiveState, .key)
        } else {
            content
        }
        #else
        content
        #endif
    }
}

struct BernWindowRoot<Content: View>: View {
    let context: BernWindowContext
    let content: Content
    @Environment(\.dismiss) private var dismiss
    @State private var anchors = BernAnchorRegistry()

    init(context: BernWindowContext, @ViewBuilder content: () -> Content) {
        self.context = context
        self.content = content()
    }

    var body: some View {
        let host = BernHost.shared
        Group {
            if let error = host.startupError {
                ContentUnavailableView {
                    Label(BernText.string("bern.startup.failed"), systemImage: "exclamationmark.triangle")
                } description: {
                    Text(verbatim: error)
                }
            } else {
                content
            }
        }
        .overlayPreferenceValue(BernModalContent.self) { request in
            // The modal arrives as a preference; BernModalHost drives its own
            // presentation and dismissal without an outer opacity fade compounding
            // on top of it.
            BernModalHost(request: request)
        }
        .bernHeroRoot()
        .bernGlowRoot()
        .bernCoverRoot()
        .modifier(BernRenderActive())
        .alert(
            context.pendingClose?.message ?? "",
            isPresented: Binding(get: { context.pendingClose != nil }, set: { _ in }),
            presenting: context.pendingClose
        ) { pending in
            if pending.canSave {
                Button(BernText.string("bern.close.save")) { host.decide(context, pending, .save) }
                Button(BernText.string("bern.close.dont_save"), role: .destructive) {
                    host.decide(context, pending, .discard)
                }
            } else {
                Button(BernText.string("bern.close.discard"), role: .destructive) {
                    host.decide(context, pending, .discard)
                }
            }
            Button(BernText.string("bern.close.cancel"), role: .cancel) { host.decide(context, pending, .cancel) }
        } message: { pending in
            Text(verbatim: BernText.string(pending.canSave ? "bern.close.save_detail" : "bern.close.discard_detail"))
        }
        .modifier(BernWindowPlatformModifier(context: context))
        .onGeometryChange(for: CGSize.self) { $0.size } action: {
            context.width = $0.width
            context.height = $0.height
        }
        .task {
            // After the first frame, appearing elements move in.
            await Task.yield()
            context.settled = true
        }
        .environment(context)
        .environment(\.bernAnchors, anchors)
        // The interface language, not the system's, picks localized symbol
        // variants (for example `textformat` is “Aa” in English and “格式”
        // in Chinese) and formats numbers and dates.
        .environment(\.locale, Locale(identifier: BernLanguage.shared.current))
        .onAppear {
            context.dismiss = dismiss
            if !context.isAttached { host.attach(context) }
        }
        .onDisappear {
            #if os(macOS)
            if !context.isAttached, context.platform.nsWindow?.isVisible != true {
                host.detach(context)
            }
            #else
            if !context.isAttached { host.detach(context) }
            #endif
        }
        .alert(
            BernText.string("bern.alert.failed"),
            isPresented: Binding(
                get: { host.failure.map { $0.window == nil || $0.window == context.id } ?? false },
                set: { if !$0 { host.failure = nil } }),
            presenting: host.failure
        ) { _ in
            Button(BernText.string("bern.alert.ok")) { host.failure = nil }
        } message: { failure in
            Text(verbatim: failure.message)
        }
    }
}

enum BernImageFit {
    case contain, cover, fill
}

/// Decoded image payload shared across declared resources, URL pictures, and hero flights.
struct BernPicture: @unchecked Sendable {
    let image: CGImage
    let orientation: SwiftUI.Image.Orientation
    /// Width over height as shown, after the orientation.
    let ratio: CGFloat
    /// Decoded animation frames and per-frame delays in seconds (`nil` for static images).
    let frames: [(image: CGImage, delay: Double)]?
    #if canImport(UIKit) && !os(watchOS)
    /// Display-ready pre-decoded image produced off-thread via `UIImage.preparingForDisplay()`.
    let displayImage: UIImage?
    #endif

    #if canImport(UIKit) && !os(watchOS)
    init(
        image: CGImage,
        orientation: SwiftUI.Image.Orientation,
        ratio: CGFloat,
        frames: [(image: CGImage, delay: Double)]? = nil,
        displayImage: UIImage? = nil
    ) {
        self.image = image
        self.orientation = orientation
        self.ratio = ratio
        self.frames = frames
        self.displayImage = displayImage
    }
    #else
    init(
        image: CGImage,
        orientation: SwiftUI.Image.Orientation,
        ratio: CGFloat,
        frames: [(image: CGImage, delay: Double)]? = nil
    ) {
        self.image = image
        self.orientation = orientation
        self.ratio = ratio
        self.frames = frames
    }
    #endif
}

/// Pure image decoding, 1× physical pixel sizing, and bounded LRU caches for declared
/// bundle resources and static CoreImage pre-blurred bitmaps.
enum BernImageCodec {
    /// Hard upper bound in physical pixels on the longer decoded side (strictly downsample-only).
    nonisolated static let maxDecodedSide: Int = 1920

    #if os(macOS)
    static let maxResourceBytes = 4 * 1024 * 1024
    static let maxResourceEntries = 96
    private nonisolated static let maxAnimatedBytes = 8 * 1024 * 1024
    #elseif os(watchOS)
    static let maxResourceBytes = 1 * 1024 * 1024
    static let maxResourceEntries = 24
    private nonisolated static let maxAnimatedBytes = 2 * 1024 * 1024
    #else
    static let maxResourceBytes = 4 * 1024 * 1024
    static let maxResourceEntries = 64
    private nonisolated static let maxAnimatedBytes = 6 * 1024 * 1024
    #endif
    private nonisolated static let maxAnimatedFrames = 160

    struct ResourceKey: Hashable, Sendable {
        let name: String
        let widthHalfPt: Int
        let heightHalfPt: Int
        let fit: BernImageFit
        let scaleTenths: Int
        let prepareForDisplay: Bool

        init(
            name: String,
            width: CGFloat?,
            height: CGFloat?,
            fit: BernImageFit,
            scale: CGFloat,
            prepareForDisplay: Bool = true
        ) {
            self.name = name
            self.widthHalfPt = width.flatMap { $0.isFinite && $0 > 0 ? max(1, Int(($0 * 2).rounded())) : nil } ?? 0
            self.heightHalfPt = height.flatMap { $0.isFinite && $0 > 0 ? max(1, Int(($0 * 2).rounded())) : nil } ?? 0
            self.fit = fit
            self.scaleTenths = scale.isFinite && scale > 0 ? max(1, Int((scale * 10).rounded())) : 0
            self.prepareForDisplay = prepareForDisplay
        }
    }

    @MainActor private static var resourceCache: [ResourceKey: BernPicture] = [:]
    @MainActor private static var resourceOrder: [ResourceKey] = []
    @MainActor private static var resourceBytes: Int = 0
    @MainActor private static var resourceLoading: [ResourceKey: Task<BernPicture?, Never>] = [:]

    @MainActor static var cachedResourceBytes: Int { resourceBytes }
    @MainActor static var cachedResourceCount: Int { resourceCache.count }

    nonisolated static func bytesOf(_ picture: BernPicture) -> Int {
        if let frames = picture.frames, !frames.isEmpty {
            let total = frames.reduce(0) { $0 + max(1, $1.image.bytesPerRow * $1.image.height) }
            return max(1, total)
        }
        return max(1, picture.image.bytesPerRow * picture.image.height)
    }

    /// Pure O(1) in-memory cache hit for declared resources — performs zero disk I/O
    /// or `CGImageSource` header inspection on `@MainActor`.
    @MainActor static func cachedResource(_ key: ResourceKey) -> BernPicture? {
        resourceCache[key]
    }

    @MainActor static func rememberResource(_ key: ResourceKey, _ picture: BernPicture) {
        let size = bytesOf(picture)
        guard size <= maxResourceBytes else { return }
        if let existing = resourceCache.removeValue(forKey: key) {
            resourceBytes -= bytesOf(existing)
            resourceOrder.removeAll { $0 == key }
        }
        resourceCache[key] = picture
        resourceOrder.append(key)
        resourceBytes += size
        while (resourceBytes > maxResourceBytes || resourceOrder.count > maxResourceEntries) && !resourceOrder.isEmpty {
            let oldest = resourceOrder.removeFirst()
            if let evicted = resourceCache.removeValue(forKey: oldest) {
                resourceBytes -= bytesOf(evicted)
            }
        }
    }

    @MainActor private static func touchResource(_ key: ResourceKey) {
        guard resourceOrder.last != key else { return }
        resourceOrder.removeAll { $0 == key }
        resourceOrder.append(key)
    }

    /// Loads and decodes a declared bundle resource off `@MainActor`, deduplicating
    /// concurrent requests for the same `ResourceKey` and storing results in the bounded LRU.
    @MainActor static func loadResource(
        _ key: ResourceKey,
        width: CGFloat?,
        height: CGFloat?,
        fit: BernImageFit,
        scale: CGFloat
    ) async -> BernPicture? {
        if let hit = resourceCache[key] {
            touchResource(key)
            return hit
        }
        let task = resourceLoading[key] ?? Task.detached(priority: .userInitiated) { () -> BernPicture? in
            let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
            guard let url = Bundle.main.resourceURL?.appendingPathComponent(key.name),
                  let source = CGImageSourceCreateWithURL(url as CFURL, noCache)
            else { return nil }
            let pixels = sampledPixels(source, width: width, height: height, fit: fit, scale: scale)
            return decode(source, pixels: pixels, prepareForDisplay: key.prepareForDisplay)
        }
        resourceLoading[key] = task
        let result = await task.value
        if resourceLoading[key] == task {
            resourceLoading.removeValue(forKey: key)
        }
        if let picture = result {
            rememberResource(key, picture)
        }
        return result
    }

    /// Synchronous lookup/fallback for non-view callers; checks the O(1) memory cache
    /// before touching disk and obeys the bounded LRU cap.
    @MainActor static func picture(
        _ name: String,
        width: CGFloat? = nil,
        height: CGFloat? = nil,
        fit: BernImageFit = .contain,
        scale: CGFloat = 0
    ) -> BernPicture? {
        let key = ResourceKey(name: name, width: width, height: height, fit: fit, scale: scale)
        if let hit = resourceCache[key] {
            touchResource(key)
            return hit
        }
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let url = Bundle.main.resourceURL?.appendingPathComponent(name),
              let source = CGImageSourceCreateWithURL(url as CFURL, noCache)
        else { return nil }
        let pixels = sampledPixels(source, width: width, height: height, fit: fit, scale: scale)
        guard let picture = decode(source, pixels: pixels) else { return nil }
        rememberResource(key, picture)
        return picture
    }

    @MainActor static func trimMemory(aggressive: Bool) {
        if aggressive {
            resourceCache.removeAll(keepingCapacity: false)
            resourceOrder.removeAll(keepingCapacity: false)
            resourceBytes = 0
            #if canImport(CoreImage)
            blurCache.removeAll(keepingCapacity: false)
            blurOrder.removeAll(keepingCapacity: false)
            #endif
        } else {
            let targetBytes = maxResourceBytes / 2
            while resourceBytes > targetBytes && !resourceOrder.isEmpty {
                let oldest = resourceOrder.removeFirst()
                if let evicted = resourceCache.removeValue(forKey: oldest) {
                    resourceBytes -= bytesOf(evicted)
                }
            }
            #if canImport(CoreImage)
            while blurOrder.count > 4 {
                let oldest = blurOrder.removeFirst()
                blurCache.removeValue(forKey: oldest)
            }
            #endif
        }
    }

    /// Computes the 1× physical pixel target on the longer side for `source` when displayed
    /// at `width` × `height` points on a display of `scale` pixels per point.
    /// Strictly downsample-only (never upscales) and enforces `maxSide` (default 1920 px).
    nonisolated static func sampledPixels(
        _ source: CGImageSource,
        width: CGFloat?,
        height: CGFloat?,
        fit: BernImageFit,
        scale: CGFloat,
        maxSide: Int = maxDecodedSide
    ) -> Int? {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any] else {
            return nil
        }
        let pixelsWide = (properties[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue ?? 0
        let pixelsTall = (properties[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue ?? 0
        guard pixelsWide > 0, pixelsTall > 0 else { return nil }
        let exif = (properties[kCGImagePropertyOrientation] as? UInt32) ?? 1
        let turned = (5...8).contains(exif)
        let w = turned ? pixelsTall : pixelsWide
        let h = turned ? pixelsWide : pixelsTall
        let longestSource = max(w, h)
        let hardCap = max(64, maxSide)
        var targetPixels: Double? = nil
        if scale > 0, width != nil || height != nil {
            let shown: CGSize
            switch (width, height) {
            case let (width?, height?):
                if fit == .fill {
                    shown = CGSize(width: width, height: height)
                } else {
                    let fx = width / w, fy = height / h
                    let s = fit == .cover ? max(fx, fy) : min(fx, fy)
                    shown = CGSize(width: w * s, height: h * s)
                }
            case let (width?, nil): shown = CGSize(width: width, height: width * h / w)
            case let (nil, height?): shown = CGSize(width: height * w / h, height: height)
            default: shown = .zero
            }
            if shown.width > 0, shown.height > 0 {
                // 1× physical pixels (no 2× oversampling); strictly downsample-only.
                let factor = max(shown.width * scale / w, shown.height * scale / h)
                if factor < 1 {
                    targetPixels = longestSource * factor
                }
            }
        }
        let cap = Double(hardCap)
        if let target = targetPixels {
            let clamped = min(target, cap)
            guard clamped < longestSource else { return nil }
            return max(1, Int(clamped.rounded(.up)))
        } else if longestSource > cap {
            return hardCap
        }
        return nil
    }

    private nonisolated static func detachFrame(_ image: CGImage) -> CGImage {
        guard image.bitsPerComponent <= 8 else { return image }
        let space = image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!
        let info = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
        guard let ctx = CGContext(
            data: nil,
            width: image.width,
            height: image.height,
            bitsPerComponent: 8,
            bytesPerRow: image.width * 4,
            space: space,
            bitmapInfo: info
        ) else { return image }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        return ctx.makeImage() ?? image
    }

    private nonisolated static func animatedFrameDelay(_ source: CGImageSource, at index: Int) -> Double {
        guard let properties = CGImageSourceCopyPropertiesAtIndex(source, index, nil) as? [CFString: Any] else {
            return 0.1
        }
        let raw: Double?
        if let gif = properties[kCGImagePropertyGIFDictionary] as? [CFString: Any] {
            raw = (gif[kCGImagePropertyGIFUnclampedDelayTime] as? NSNumber)?.doubleValue
                ?? (gif[kCGImagePropertyGIFDelayTime] as? NSNumber)?.doubleValue
        } else if #available(macOS 11.0, iOS 14.0, tvOS 14.0, watchOS 7.0, *),
                  let webp = properties[kCGImagePropertyWebPDictionary] as? [CFString: Any] {
            raw = (webp[kCGImagePropertyWebPUnclampedDelayTime] as? NSNumber)?.doubleValue
                ?? (webp[kCGImagePropertyWebPDelayTime] as? NSNumber)?.doubleValue
        } else {
            raw = nil
        }
        guard let raw, raw.isFinite, raw >= 0.011 else { return 0.1 }
        return raw
    }

    #if canImport(UIKit) && !os(watchOS)
    private nonisolated static func uiImageOrientation(_ orientation: SwiftUI.Image.Orientation) -> UIImage.Orientation {
        switch orientation {
        case .up: .up
        case .upMirrored: .upMirrored
        case .down: .down
        case .downMirrored: .downMirrored
        case .left: .left
        case .leftMirrored: .leftMirrored
        case .right: .right
        case .rightMirrored: .rightMirrored
        }
    }
    #endif

    /// The first picture of `source`, in HDR where the system can show it,
    /// with its EXIF orientation; with `pixels`, its longer side that many
    /// pixels, drawn down by ImageIO. Decoded here, on the caller's thread:
    /// ImageIO would otherwise decode it when it is first drawn, on the
    /// interface thread.
    nonisolated static func decode(
        _ source: CGImageSource,
        pixels: Int? = nil,
        prepareForDisplay: Bool = true
    ) -> BernPicture? {
        let count = CGImageSourceGetCount(source)
        let sourceType = CGImageSourceGetType(source)
        let isAnimatedFormat = sourceType == ("com.compuserve.gif" as CFString)
            || sourceType == ("org.webmproject.webp" as CFString)
        if count > 1, isAnimatedFormat {
            let frameCount = min(count, maxAnimatedFrames)
            let firstProps = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
            let rawW = (firstProps?[kCGImagePropertyPixelWidth] as? NSNumber)?.doubleValue ?? 0
            let rawH = (firstProps?[kCGImagePropertyPixelHeight] as? NSNumber)?.doubleValue ?? 0
            var effectivePixels = pixels
            if rawW > 0, rawH > 0 {
                let longest = max(rawW, rawH)
                let baseScale = effectivePixels.map { min(1.0, Double($0) / longest) } ?? 1.0
                let estW = max(1.0, rawW * baseScale)
                let estH = max(1.0, rawH * baseScale)
                let estTotal = estW * estH * 4.0 * Double(frameCount)
                if estTotal > Double(maxAnimatedBytes) {
                    let budgetScale = sqrt(Double(maxAnimatedBytes) / estTotal)
                    let capped = max(64, Int((longest * baseScale * budgetScale).rounded(.down)))
                    effectivePixels = effectivePixels.map { min($0, capped) } ?? capped
                }
            }
            // Read all per-frame delays before decoding pixels: interleaving
            // `CGImageSourceCopyPropertiesAtIndex` with frame decodes when
            // `kCGImageSourceShouldCache` is false resets ImageIO's WebP
            // animation decoder cursor and repeats frame 0.
            let frameDelays = (0..<frameCount).map { animatedFrameDelay(source, at: $0) }
            var decodedFrames: [(image: CGImage, delay: Double)] = []
            decodedFrames.reserveCapacity(frameCount)
            var accumulatedBytes = 0
            for index in 0..<frameCount {
                var options: [CFString: Any] = [
                    kCGImageSourceShouldCache: false,
                    kCGImageSourceShouldCacheImmediately: true,
                ]
                let raw: CGImage?
                if let limit = effectivePixels {
                    options[kCGImageSourceCreateThumbnailFromImageAlways] = true
                    options[kCGImageSourceThumbnailMaxPixelSize] = limit
                    raw = CGImageSourceCreateThumbnailAtIndex(source, index, options as CFDictionary)
                } else {
                    raw = CGImageSourceCreateImageAtIndex(source, index, options as CFDictionary)
                }
                guard let raw else { continue }
                let detached = detachFrame(raw)
                let frameBytes = max(1, detached.bytesPerRow * detached.height)
                if !decodedFrames.isEmpty && accumulatedBytes + frameBytes > maxAnimatedBytes {
                    break
                }
                accumulatedBytes += frameBytes
                decodedFrames.append((image: detached, delay: frameDelays[index]))
            }
            if let first = decodedFrames.first {
                let w = CGFloat(first.image.width), h = CGFloat(first.image.height)
                let ratio: CGFloat = w > 0 && h > 0 ? w / h : 1
                return BernPicture(
                    image: first.image,
                    orientation: .up,
                    ratio: ratio,
                    frames: decodedFrames.count > 1 ? decodedFrames : nil
                )
            }
        }
        let create = { (options: [CFString: Any]) -> CGImage? in
            var options = options
            options[kCGImageSourceShouldCache] = false
            options[kCGImageSourceShouldCacheImmediately] = true
            guard let pixels else { return CGImageSourceCreateImageAtIndex(source, 0, options as CFDictionary) }
            options[kCGImageSourceCreateThumbnailFromImageAlways] = true
            options[kCGImageSourceThumbnailMaxPixelSize] = pixels
            guard let thumb = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary) else { return nil }
            // Detach the small thumbnail from ImageIO's source provider so
            // ImageIO releases any full-resolution decode slab immediately.
            let space = thumb.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)!
            let info = CGImageAlphaInfo.premultipliedFirst.rawValue | CGBitmapInfo.byteOrder32Little.rawValue
            guard thumb.bitsPerComponent <= 8,
                  let ctx = CGContext(data: nil, width: thumb.width, height: thumb.height, bitsPerComponent: 8, bytesPerRow: thumb.width * 4, space: space, bitmapInfo: info)
            else { return thumb }
            ctx.draw(thumb, in: CGRect(x: 0, y: 0, width: thumb.width, height: thumb.height))
            return ctx.makeImage() ?? thumb
        }
        var decoded: CGImage?
        // The iOS simulator decodes gain maps to HDR as black, and cannot
        // show HDR anyway; it shows the SDR picture.
        #if !targetEnvironment(simulator)
        if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, *) {
            decoded = create([kCGImageSourceDecodeRequest: kCGImageSourceDecodeToHDR])
        }
        #endif
        guard let image = decoded ?? create([:]) else { return nil }
        // ImageIO leaves the EXIF orientation to the caller.
        let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any]
        let exif = (properties?[kCGImagePropertyOrientation] as? UInt32) ?? 1
        let orientation: SwiftUI.Image.Orientation = switch exif {
            case 2: .upMirrored
            case 3: .down
            case 4: .downMirrored
            case 5: .leftMirrored
            case 6: .right
            case 7: .rightMirrored
            case 8: .left
            default: .up
        }
        let turned = (5...8).contains(exif)
        let w = CGFloat(turned ? image.height : image.width), h = CGFloat(turned ? image.width : image.height)
        let ratio: CGFloat = w > 0 && h > 0 ? w / h : 1
        #if canImport(UIKit) && !os(watchOS)
        var preparedDisplay: UIImage? = nil
        if prepareForDisplay && image.bitsPerComponent <= 8 {
            preparedDisplay = UIImage(
                cgImage: image,
                scale: 1,
                orientation: uiImageOrientation(orientation)
            ).preparingForDisplay()
        }
        return BernPicture(
            image: image,
            orientation: orientation,
            ratio: ratio,
            frames: nil,
            displayImage: preparedDisplay
        )
        #else
        return BernPicture(image: image, orientation: orientation, ratio: ratio)
        #endif
    }

    #if canImport(CoreImage)
    private struct BlurKey: Hashable {
        let image: ObjectIdentifier
        let sigma: Int
    }

    @MainActor private static let blurCIContext = CIContext(options: [.cacheIntermediates: false])
    @MainActor private static var blurCache: [BlurKey: (source: CGImage, picture: BernPicture)] = [:]
    @MainActor private static var blurOrder: [BlurKey] = []

    @MainActor static func blurred(_ picture: BernPicture, radius: CGFloat, in size: CGSize, fit: BernImageFit) -> BernPicture {
        guard radius >= 4, size.width > 0, size.height > 0 else { return picture }
        let pw = CGFloat(picture.image.width), ph = CGFloat(picture.image.height)
        guard pw > 0, ph > 0 else { return picture }
        let turned = picture.orientation == .left || picture.orientation == .right
            || picture.orientation == .leftMirrored || picture.orientation == .rightMirrored
        let displayW = turned ? ph : pw
        let displayH = turned ? pw : ph
        let scale: CGFloat
        switch fit {
        case .contain: scale = min(size.width / displayW, size.height / displayH)
        case .cover, .fill: scale = max(size.width / displayW, size.height / displayH)
        }
        guard scale.isFinite, scale > 0 else { return picture }
        let sigma = radius / scale
        guard sigma > 0.1 else { return picture }
        let quantized = max(1, Int((sigma * 4).rounded()))
        let key = BlurKey(image: ObjectIdentifier(picture.image), sigma: quantized)
        if let entry = blurCache[key] { return entry.picture }
        let input = CIImage(cgImage: picture.image)
        let extent = input.extent
        guard let filter = CIFilter(name: "CIGaussianBlur") else { return picture }
        filter.setValue(input.clampedToExtent(), forKey: kCIInputImageKey)
        filter.setValue(Double(quantized) / 4.0, forKey: kCIInputRadiusKey)
        let format: CIFormat = picture.image.bitsPerComponent > 8 ? .RGBAh : .RGBA8
        let space = picture.image.colorSpace ?? CGColorSpace(name: CGColorSpace.sRGB)
        guard let output = filter.outputImage?.cropped(to: extent),
              let cg = blurCIContext.createCGImage(output, from: extent, format: format, colorSpace: space)
        else { return picture }
        let result = BernPicture(image: cg, orientation: picture.orientation, ratio: picture.ratio)
        if blurCache[key] == nil {
            blurOrder.append(key)
        }
        blurCache[key] = (picture.image, result)
        while blurOrder.count > 16 {
            let oldest = blurOrder.removeFirst()
            blurCache.removeValue(forKey: oldest)
        }
        return result
    }
    #endif
}

/// A picture from a declared resource in Contents/Resources. With one side
/// given, the other follows the picture's aspect ratio. A label makes it an
/// image for assistive technologies; without one it is decorative.
///
/// HDR pictures show in high dynamic range where the display has headroom:
/// a JPEG or HEIC with a gain map decodes to HDR (macOS 15 and iOS 18 and
/// later), a PQ or HLG PNG keeps its range; elsewhere they are tone mapped.
struct BernImage<Placeholder: View>: View {
    typealias Picture = BernPicture

    /// A declared resource, or
    var name: String? = nil
    /// a file or http(s) URL from a `MediaSource`.
    var url: String? = nil
    /// The declared resource shown in place of `name` where the image is
    /// dark: the system's, the application's or its part's appearance.
    var darkName: String? = nil
    let label: String?
    let width: CGFloat?
    let height: CGFloat?
    let fit: BernImageFit
    var rendering: SwiftUI.Image.TemplateRenderingMode = .original
    /// An explicit width/height ratio fills the proposed grid column.
    var aspect: CGFloat? = nil
    var hero: String? = nil
    var heroMotion = BernMotion(period: 0.48, damping: 0.86)
    var heroCorner: CGFloat = 0
    /// Its sides never change: the picture, declared or from a URL, is
    /// decoded at 1× physical pixels (downsampled only).
    var oneSize = false
    /// Without a size, it covers the room its container gives, cropped.
    var covers = false
    /// Upper bound in points on the longer side needed when decoded, such as
    /// a heavily blurred backdrop or an aspect card inside a bounded grid.
    var decodeMax: CGFloat? = nil
    /// Static blur radius >= 4 baked into the downsampled bitmap instead of
    /// running a live full-viewport GPU blur every frame.
    var blur: Double = 0
    private let hasPlaceholder: Bool
    private let placeholder: () -> Placeholder
    /// The picture loaded last for a URL: retained on screen while a new
    /// non-empty URL decodes so switching sources never flashes.
    @State private var fetched: (request: BernPictures.Request, picture: BernPicture)?
    /// The declared resource picture loaded off-thread on cache miss.
    @State private var declaredFetched: (key: BernImageCodec.ResourceKey, picture: BernPicture)?
    /// The latest URL request currently being loaded by `.task(id:)`, used to
    /// discard out-of-order completions.
    @State private var activeRequest: BernPictures.Request?
    /// The last URL request whose async fetch completed (whether it yielded
    /// an image or failed), so failed URLs do not pulse forever.
    @State private var finishedRequest: BernPictures.Request?
    /// Tracks which async request missed synchronously and fades from 0 -> 1.
    @State private var fadingRequest: BernPictures.Request?
    @State private var fadeOpacity: Double = 1
    /// Tracks viewport presence so hidden/off-screen views can release large
    /// decoded pixel references after a short grace period.
    @State private var isVisible = false
    @State private var releaseTask: Task<Void, Never>?
    @Environment(\.colorScheme) private var scheme
    @Environment(\.displayScale) private var displayScale
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(BernWindowContext.self) private var window: BernWindowContext?

    init(
        name: String? = nil,
        url: String? = nil,
        darkName: String? = nil,
        label: String?,
        width: CGFloat?,
        height: CGFloat?,
        fit: BernImageFit,
        rendering: SwiftUI.Image.TemplateRenderingMode = .original,
        aspect: CGFloat? = nil,
        hero: String? = nil,
        heroMotion: BernMotion = BernMotion(period: 0.48, damping: 0.86),
        heroCorner: CGFloat = 0,
        oneSize: Bool = false,
        covers: Bool = false,
        decodeMax: CGFloat? = nil,
        blur: Double = 0,
        @ViewBuilder placeholder: @escaping () -> Placeholder
    ) {
        self.name = name
        self.url = url
        self.darkName = darkName
        self.label = label
        self.width = width
        self.height = height
        self.fit = fit
        self.rendering = rendering
        self.aspect = aspect
        self.hero = hero
        self.heroMotion = heroMotion
        self.heroCorner = heroCorner
        self.oneSize = oneSize
        self.covers = covers
        self.decodeMax = decodeMax
        self.blur = blur
        self.hasPlaceholder = true
        self.placeholder = placeholder
    }

    private var viewportSize: CGSize? {
        if let window {
            let w = window.layoutWidth, h = window.layoutHeight
            if w.isFinite, h.isFinite, w > 0, h > 0 { return CGSize(width: w, height: h) }
        }
        #if canImport(UIKit) && !os(watchOS)
        let scenes = UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .filter { $0.session.role == .windowApplication }
        if let size = scenes.first?.coordinateSpace.bounds.size, size.width > 0, size.height > 0 {
            return size
        }
        #endif
        return nil
    }

    private struct AnimatedView: View {
        let frames: [(image: CGImage, delay: Double)]
        let orientation: SwiftUI.Image.Orientation
        let fit: BernImageFit
        let rendering: SwiftUI.Image.TemplateRenderingMode
        @State private var index: Int = 0

        var body: some View {
            let current = frames[min(index, frames.count - 1)].image
            let image = SwiftUI.Image(decorative: current, scale: 1, orientation: orientation)
                .renderingMode(rendering)
            Group {
                switch fit {
                case .contain: image.resizable().aspectRatio(contentMode: .fit)
                case .cover: image.resizable().aspectRatio(contentMode: .fill)
                case .fill: image.resizable()
                }
            }
            .task(id: ObjectIdentifier(frames[0].image)) {
                index = 0
                guard frames.count > 1 else { return }
                var i = 0
                while !Task.isCancelled {
                    let delay = frames[i].delay
                    let nanos = UInt64(max(0.011, delay) * 1_000_000_000)
                    do {
                        try await Task.sleep(nanoseconds: nanos)
                    } catch {
                        break
                    }
                    guard !Task.isCancelled else { break }
                    i = (i + 1) % frames.count
                    index = i
                }
            }
        }
    }

    @ViewBuilder private func rendered(_ picture: BernPicture?, in boxSize: CGSize?, loading: Bool, fading: Bool) -> some View {
        let resolved: BernPicture? = {
            guard let picture else { return nil }
            #if canImport(CoreImage)
            if blur >= 4, let boxSize {
                return BernImageCodec.blurred(picture, radius: CGFloat(blur), in: boxSize, fit: fit)
            }
            #endif
            return picture
        }()
        Group {
            if let resolved {
                Group {
                    if let frames = resolved.frames, frames.count > 1, !reduceMotion, blur < 4 {
                        AnimatedView(
                            frames: frames,
                            orientation: resolved.orientation,
                            fit: fit,
                            rendering: rendering
                        )
                    } else {
                        #if canImport(UIKit) && !os(watchOS)
                        let image: SwiftUI.Image = if let prepared = resolved.displayImage, blur < 4 {
                            SwiftUI.Image(uiImage: prepared).renderingMode(rendering)
                        } else {
                            SwiftUI.Image(decorative: resolved.image, scale: 1, orientation: resolved.orientation)
                                .renderingMode(rendering)
                        }
                        #else
                        let image = SwiftUI.Image(decorative: resolved.image, scale: 1, orientation: resolved.orientation)
                            .renderingMode(rendering)
                        #endif
                        switch fit {
                        case .contain: image.resizable().aspectRatio(contentMode: .fit)
                        case .cover: image.resizable().aspectRatio(contentMode: .fill)
                        case .fill: image.resizable()
                        }
                    }
                }
                .opacity(fading && !reduceMotion ? fadeOpacity : 1)
                .onAppear {
                    if fading && fadeOpacity < 1 {
                        if reduceMotion {
                            fadeOpacity = 1
                        } else {
                            DispatchQueue.main.async {
                                withAnimation(.easeOut(duration: 0.25)) {
                                    fadeOpacity = 1
                                }
                            }
                        }
                    }
                }
            } else if hasPlaceholder {
                placeholder()
            } else if loading && !covers && blur == 0 {
                Rectangle()
                    .fill(Color.primary)
                    .modifier(BernSkeletonPulse(baseOpacity: 0.07, pulse: true))
            } else {
                Color.clear
            }
        }
        #if !os(watchOS)
        .allowedDynamicRange(.high)
        #endif
        #if !canImport(CoreImage)
        .bernBlur(blur, corner: 0)
        #endif
    }

    var body: some View {
        let resource = scheme == .dark ? darkName ?? name : name
        let viewportBound: (width: CGFloat, height: CGFloat)? = {
            guard width == nil, height == nil, decodeMax == nil, let size = viewportSize else { return nil }
            func bucket(_ x: CGFloat) -> CGFloat { ceil(max(64, x) / 64) * 64 }
            func heroBucket(_ x: CGFloat) -> CGFloat { min(512, ceil(max(128, x) / 256) * 256) }
            if hero != nil {
                return (heroBucket(size.width), heroBucket(size.height))
            }
            if let aspect, aspect > 0 {
                return (bucket(min(size.width, size.height * aspect)), bucket(min(size.height, size.width / aspect)))
            }
            return covers ? (bucket(size.width), bucket(size.height)) : nil
        }()
        let heroMax: CGFloat? = (hero != nil && !oneSize && decodeMax == nil && (width != nil || height != nil))
            ? min(max(max(width ?? 0, height ?? 0) * 2.5, 512), 512)
            : nil
        let samples = oneSize || decodeMax != nil || heroMax != nil || viewportBound != nil
        // 1× physical pixel decoding across all bounded sizes (no 2× oversampling).
        let decodeScale: CGFloat = samples ? displayScale : 0
        let heroScaled: (width: CGFloat?, height: CGFloat?) = {
            guard let heroMax else { return (nil, nil) }
            switch (width, height) {
            case let (w?, h?):
                let longest = max(w, h)
                guard longest > 0 else { return (heroMax, heroMax) }
                let scale = heroMax / longest
                return (w * scale, h * scale)
            case (_?, nil):
                return (heroMax, nil)
            case (nil, _?):
                return (nil, heroMax)
            case (nil, nil):
                return (nil, nil)
            }
        }()
        let decodeWidth: CGFloat? = switch (width, decodeMax, heroMax, viewportBound) {
        case let (w?, m?, _, _): min(w, m)
        case (_, nil, _?, _): heroScaled.width
        case let (w?, nil, nil, _): oneSize ? w : nil
        case let (nil, m?, _, _): m
        case let (nil, nil, nil, v?): v.width
        case (nil, nil, nil, nil): nil
        }
        let decodeHeight: CGFloat? = switch (height, decodeMax, heroMax, viewportBound) {
        case let (h?, m?, _, _): min(h, m)
        case (_, nil, _?, _): heroScaled.height
        case let (h?, nil, nil, _): oneSize ? h : nil
        case let (nil, m?, _, _): m
        case let (nil, nil, nil, v?): v.height
        case (nil, nil, nil, nil): nil
        }
        let shouldPrepare = blur < 4
        let resourceKey: BernImageCodec.ResourceKey? = resource.flatMap { name in
            name.isEmpty ? nil : BernImageCodec.ResourceKey(
                name: name,
                width: samples ? decodeWidth : nil,
                height: samples ? decodeHeight : nil,
                fit: fit,
                scale: samples ? decodeScale : 0,
                prepareForDisplay: shouldPrepare
            )
        }
        // Fast O(1) memory cache lookup; cache misses decode asynchronously in `.task`.
        let cachedDeclared = resourceKey.flatMap { BernImageCodec.cachedResource($0) }
        let matchedDeclared = resourceKey.flatMap { key in
            declaredFetched.flatMap { $0.key == key ? $0.picture : nil }
        }
        let declared = cachedDeclared ?? matchedDeclared

        // A picture from a URL with sides that never change (or a known blur,
        // grid or viewport bound) is decoded at its 1× physical size.
        let request = url.map {
            BernPictures.Request(
                url: $0,
                width: decodeWidth,
                height: decodeHeight,
                fit: fit,
                scale: samples ? decodeScale : 0,
                prepareForDisplay: shouldPrepare
            )
        }
        let activeURL = request.flatMap { $0.url.isEmpty ? nil : $0 }
        let cachedPicture = activeURL.flatMap { BernPictures.shared.cached($0) }
        let matchedFetched = activeURL.flatMap { req in
            fetched.flatMap { $0.request.url == req.url ? $0.picture : nil }
        }
        // Stale-while-revalidate: keep the last decoded picture visible while
        // a new non-empty URL decodes off-thread so updates swap atomically
        // without flashing a placeholder or blank frame.
        let staleFetched: BernPicture? = (activeURL != nil && finishedRequest != activeURL)
            ? fetched?.picture
            : nil
        let picture = declared
            ?? cachedPicture
            ?? matchedFetched
            ?? staleFetched
        let ratio = picture?.ratio ?? 1
        let isLoading = activeURL != nil
            && picture == nil
            && finishedRequest != activeURL
        let fading = activeURL != nil && fadingRequest == activeURL
        let shown = Group {
            if covers {
                Color.clear
                    .overlay {
                        if blur >= 4 {
                            GeometryReader { proxy in
                                rendered(picture, in: proxy.size, loading: false, fading: fading)
                                    .frame(width: proxy.size.width, height: proxy.size.height)
                            }
                        } else {
                            rendered(picture, in: nil, loading: false, fading: fading)
                        }
                    }
                    .clipped()
            } else if let aspect {
                Color.clear
                    .aspectRatio(max(0.01, aspect), contentMode: .fit)
                    // The overlay receives the aspect-fitted proposal directly.
                    // Measuring it and feeding that size back adds a geometry
                    // update for every image on every animated grid resize.
                    .overlay {
                        if blur >= 4 {
                            GeometryReader { proxy in
                                rendered(picture, in: proxy.size, loading: isLoading, fading: fading)
                                    .frame(width: proxy.size.width, height: proxy.size.height)
                            }
                        } else {
                            rendered(picture, in: nil, loading: isLoading, fading: fading)
                        }
                    }
                    .clipped()
                    .frame(width: width, height: height)
            } else {
                let w = width ?? height.map { $0 * ratio }
                let h = height ?? width.map { $0 / ratio }
                let box = (w != nil && h != nil) ? CGSize(width: w!, height: h!) : nil
                if fit == .contain && blur == 0 {
                    rendered(picture, in: box, loading: isLoading, fading: fading).frame(width: w, height: h)
                } else {
                    rendered(picture, in: box, loading: isLoading, fading: fading).frame(width: w, height: h).clipped()
                }
            }
        }
        .task(id: resourceKey) {
            guard let key = resourceKey else {
                if declaredFetched != nil {
                    declaredFetched = nil
                }
                return
            }
            if BernImageCodec.cachedResource(key) != nil {
                return
            }
            let loaded = await BernImageCodec.loadResource(
                key,
                width: samples ? decodeWidth : nil,
                height: samples ? decodeHeight : nil,
                fit: fit,
                scale: samples ? decodeScale : 0
            )
            if !Task.isCancelled {
                declaredFetched = loaded.map { (key, $0) }
            }
        }
        .task(id: request) {
            guard let request, !request.url.isEmpty else {
                if activeRequest != nil { activeRequest = nil }
                if fetched != nil { fetched = nil }
                if finishedRequest != nil { finishedRequest = nil }
                if fadingRequest != nil { fadingRequest = nil }
                if fadeOpacity != 1 { fadeOpacity = 1 }
                return
            }
            if BernPictures.shared.cached(request) != nil {
                if fadingRequest != nil { fadingRequest = nil }
                if fadeOpacity != 1 { fadeOpacity = 1 }
                return
            }
            activeRequest = request
            let wasMissing = picture == nil
            if wasMissing && !reduceMotion {
                fadingRequest = request
                fadeOpacity = 0
            } else {
                fadingRequest = nil
                fadeOpacity = 1
            }
            let priority: BernPictures.Priority = (hero != nil || covers || (width ?? 0) >= 180) ? .high : .normal
            let result = await BernPictures.shared.load(request, priority: priority)
            if !Task.isCancelled && activeRequest == request {
                if let image = result, wasMissing && !reduceMotion {
                    fadingRequest = request
                    fetched = (request, image)
                    finishedRequest = request
                } else {
                    fadingRequest = nil
                    fadeOpacity = 1
                    fetched = result.map { (request, $0) }
                    finishedRequest = request
                }
            }
        }
        .onAppear {
            releaseTask?.cancel()
            releaseTask = nil
            isVisible = true
        }
        .onDisappear {
            isVisible = false
            releaseTask?.cancel()
            guard fetched != nil || declaredFetched != nil else { return }
            releaseTask = Task { @MainActor in
                try? await Task.sleep(for: .seconds(1.5))
                guard !Task.isCancelled, !isVisible else { return }
                if fetched != nil {
                    fetched = nil
                    finishedRequest = nil
                }
                if declaredFetched != nil {
                    declaredFetched = nil
                }
            }
        }
        .modifier(BernPictureHero(id: hero, picture: picture, fit: fit, corner: heroCorner, motion: heroMotion))
        if let label {
            shown.accessibilityElement().accessibilityLabel(Text(verbatim: label)).accessibilityAddTraits(.isImage)
        } else {
            shown.accessibilityHidden(true)
        }
    }
}

extension BernImage where Placeholder == EmptyView {
    init(
        name: String? = nil,
        url: String? = nil,
        darkName: String? = nil,
        label: String?,
        width: CGFloat?,
        height: CGFloat?,
        fit: BernImageFit,
        rendering: SwiftUI.Image.TemplateRenderingMode = .original,
        aspect: CGFloat? = nil,
        hero: String? = nil,
        heroMotion: BernMotion = BernMotion(period: 0.48, damping: 0.86),
        heroCorner: CGFloat = 0,
        oneSize: Bool = false,
        covers: Bool = false,
        decodeMax: CGFloat? = nil,
        blur: Double = 0
    ) {
        self.name = name
        self.url = url
        self.darkName = darkName
        self.label = label
        self.width = width
        self.height = height
        self.fit = fit
        self.rendering = rendering
        self.aspect = aspect
        self.hero = hero
        self.heroMotion = heroMotion
        self.heroCorner = heroCorner
        self.oneSize = oneSize
        self.covers = covers
        self.decodeMax = decodeMax
        self.blur = blur
        self.hasPlaceholder = false
        self.placeholder = { EmptyView() }
    }
}

/// Pictures loaded from files and http(s) URLs, read and decoded in the
/// background and kept while the app runs, by URL and the size they are
/// decoded at, with the average color of each for fills drawn from a
/// picture.
///
/// An address the network could not reach, or that stays silent, is tried
/// again, each wait longer than the one before, for as long as something
/// waits for its picture.
/// After the last wait it rests until the network changes or the app comes
/// back to the front; a view that appears again starts over at once. An
/// address the server answered without a picture is not asked again on
/// the same network.
@MainActor
@Observable
final class BernPictures {
    static let shared = BernPictures()

    /// Seconds before each further try, give or take a quarter, so that
    /// pictures that failed together do not all return together.
    private static let waits: [Double] = [1, 2, 4, 8, 16, 32]
    /// Seconds a try may hear nothing before it counts as failed. A stalled
    /// connection reports no error, and the system would wait a minute.
    private static let silence: TimeInterval = 15
    /// Errors another try would only repeat. Any other is worth one.
    private nonisolated static let lasting: Set<URLError.Code> = [
        .badURL, .unsupportedURL, .appTransportSecurityRequiresSecureConnection,
        .httpTooManyRedirects, .redirectToNonExistentLocation,
        .userAuthenticationRequired, .userCancelledAuthentication,
        .serverCertificateUntrusted, .serverCertificateHasBadDate,
        .serverCertificateHasUnknownRoot, .serverCertificateNotYetValid,
    ]

    /// A picture from `url`, decoded at 1× physical pixels of `width` ×
    /// `height` points on a display of `scale` (`0`: source size up to max side cap).
    struct Request: Hashable, Sendable {
        let url: String
        var width: CGFloat? = nil
        var height: CGFloat? = nil
        var fit: BernImageFit = .contain
        var scale: CGFloat = 0
        var prepareForDisplay: Bool = true
    }

    /// What one try at decoding a request gave.
    private enum DecodeReading: Sendable {
        case picture(BernPicture, average: UInt32?)
        case unreachable
        case silent(URLSession)
        case refused
        case absent
    }

    /// What one URL-level fetch gave.
    private enum RawReading: Sendable {
        case data(Data)
        case unreachable
        case silent(URLSession)
        case refused
        case absent
    }

    enum Priority: Int, Sendable {
        case low = 0, normal = 1, high = 2
    }

    /// Bounds concurrent remote HTTP downloads without blocking cooperative threads.
    private final class RemoteGate: @unchecked Sendable {
        private let limit: Int
        private let lock = NSLock()
        private var active = 0
        private var waiters: [(id: UUID, url: String, priority: Priority, continuation: CheckedContinuation<Bool, Never>)] = []

        init(limit: Int) {
            self.limit = limit
        }

        func acquire(url: String, priority: Priority) async -> Bool {
            let fast: Bool? = {
                lock.lock()
                defer { lock.unlock() }
                if Task.isCancelled { return false }
                if active < limit {
                    active += 1
                    return true
                }
                return nil
            }()
            if let fast { return fast }
            let id = UUID()
            return await withTaskCancellationHandler {
                await withCheckedContinuation { continuation in
                    let immediate: Bool? = {
                        lock.lock()
                        defer { lock.unlock() }
                        if Task.isCancelled { return false }
                        if active < limit {
                            active += 1
                            return true
                        }
                        waiters.append((id, url, priority, continuation))
                        return nil
                    }()
                    if let immediate {
                        continuation.resume(returning: immediate)
                    }
                }
            } onCancel: {
                let cancelled: CheckedContinuation<Bool, Never>? = {
                    lock.lock()
                    defer { lock.unlock() }
                    guard let index = waiters.firstIndex(where: { $0.id == id }) else { return nil }
                    return waiters.remove(at: index).continuation
                }()
                cancelled?.resume(returning: false)
            }
        }

        func promote(url: String, to priority: Priority) {
            lock.lock()
            defer { lock.unlock() }
            for index in waiters.indices where waiters[index].url == url {
                if priority.rawValue > waiters[index].priority.rawValue {
                    waiters[index].priority = priority
                }
            }
        }

        func release() {
            let next: CheckedContinuation<Bool, Never>? = {
                lock.lock()
                defer { lock.unlock() }
                for target in [Priority.high, .normal, .low] {
                    if let index = waiters.firstIndex(where: { $0.priority == target }) {
                        return waiters.remove(at: index).continuation
                    }
                }
                active = max(0, active - 1)
                return nil
            }()
            next?.resume(returning: true)
        }
    }

    /// Persistent on-disk raw byte cache, written and evicted serially off MainActor.
    private final class DiskCache: @unchecked Sendable {
        private static let maxFileBytes = 16 * 1024 * 1024
        private static let maxTotalBytes = 256 * 1024 * 1024
        private static let targetTotalBytes = 192 * 1024 * 1024
        private static let evictInterval = 16

        private let directory: URL? = FileManager.default
            .urls(for: .cachesDirectory, in: .userDomainMask)
            .first?
            .appendingPathComponent("BernPictures", isDirectory: true)
        private let queue = DispatchQueue(label: "dev.bern.pictures.disk", qos: .utility)
        private var writeCount = 0

        /// Pure-Swift 128-bit dual FNV-1a key formatted as 32 lowercase hex digits.
        private static func key(_ url: String) -> String {
            let prime: UInt64 = 0x0000_0100_0000_01b3
            var h1: UInt64 = 0xcbf2_9ce4_8422_2325
            var h2: UInt64 = 0x6c62_272e_07bb_0142
            for byte in url.utf8 {
                h1 = (h1 ^ UInt64(byte)) &* prime
            }
            for byte in url.utf8.reversed() {
                h2 = (h2 ^ UInt64(byte)) &* prime
            }
            let digits = Array("0123456789abcdef".utf8)
            var out = [UInt8](repeating: 0, count: 32)
            for i in 0..<16 {
                out[15 - i] = digits[Int((h1 >> (i * 4)) & 0xf)]
                out[31 - i] = digits[Int((h2 >> (i * 4)) & 0xf)]
            }
            return String(decoding: out, as: UTF8.self)
        }

        func read(for url: String) async -> Data? {
            guard let dir = directory else { return nil }
            let file = dir.appendingPathComponent("\(Self.key(url)).img")
            return await withCheckedContinuation { continuation in
                DispatchQueue.global(qos: .userInitiated).async {
                    guard let data = try? Data(contentsOf: file),
                          !data.isEmpty,
                          data.count <= Self.maxFileBytes
                    else {
                        continuation.resume(returning: nil)
                        return
                    }
                    try? FileManager.default.setAttributes(
                        [.modificationDate: Date()],
                        ofItemAtPath: file.path
                    )
                    continuation.resume(returning: data)
                }
            }
        }

        func write(_ data: Data, for url: String) {
            guard let dir = directory, !data.isEmpty, data.count <= Self.maxFileBytes else { return }
            let fileName = "\(Self.key(url)).img"
            queue.async {
                let fm = FileManager.default
                try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
                let dest = dir.appendingPathComponent(fileName)
                let tmp = dir.appendingPathComponent(".tmp.\(UUID().uuidString)")
                do {
                    try data.write(to: tmp, options: [])
                    if fm.fileExists(atPath: dest.path) {
                        _ = try fm.replaceItemAt(dest, withItemAt: tmp)
                    } else {
                        try fm.moveItem(at: tmp, to: dest)
                    }
                } catch {
                    try? fm.removeItem(at: tmp)
                    return
                }
                self.writeCount += 1
                if self.writeCount >= Self.evictInterval {
                    self.writeCount = 0
                    self.evictIfNeeded(in: dir, using: fm)
                }
            }
        }

        func remove(for url: String) {
            guard let dir = directory else { return }
            let dest = dir.appendingPathComponent("\(Self.key(url)).img")
            queue.async {
                try? FileManager.default.removeItem(at: dest)
            }
        }

        private func evictIfNeeded(in dir: URL, using fm: FileManager) {
            guard let entries = try? fm.contentsOfDirectory(
                at: dir,
                includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey, .contentModificationDateKey],
                options: [.skipsHiddenFiles]
            ) else { return }
            var items: [(url: URL, size: Int, mtime: Date)] = []
            var totalBytes = 0
            for entry in entries where entry.pathExtension == "img" {
                guard let values = try? entry.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey, .contentModificationDateKey]),
                      values.isRegularFile == true
                else { continue }
                let size = values.fileSize ?? 0
                let mtime = values.contentModificationDate ?? .distantPast
                items.append((entry, size, mtime))
                totalBytes += size
            }
            guard totalBytes > Self.maxTotalBytes else { return }
            items.sort { $0.mtime < $1.mtime }
            for item in items {
                guard totalBytes > Self.targetTotalBytes else { break }
                if (try? fm.removeItem(at: item.url)) != nil {
                    totalBytes -= item.size
                }
            }
        }
    }

    /// Platform-tuned decoded pixel and encoded raw-byte cache caps.
    #if os(macOS)
    static let maxPictureBytes = 6 * 1024 * 1024
    static let maxRawBytes = 1 * 1024 * 1024
    #elseif os(watchOS)
    static let maxPictureBytes = 2 * 1024 * 1024
    static let maxRawBytes = 512 * 1024
    #else
    static let maxPictureBytes = 6 * 1024 * 1024
    static let maxRawBytes = 1 * 1024 * 1024
    #endif
    /// Cap on cached per-URL average colors so versioned URLs never grow unboundedly.
    private static let maxAverages = 256
    /// Cap on refused URL entries per network session.
    private static let maxRefused = 512
    private nonisolated static let remoteGate = RemoteGate(limit: 4)
    private nonisolated static let disk = DiskCache()

    @ObservationIgnored private var pictures: [Request: BernPicture] = [:]
    @ObservationIgnored private var pictureOrder: [Request] = []
    @ObservationIgnored private var pictureBytes = 0
    @ObservationIgnored private var rawBytes: [String: Data] = [:]
    @ObservationIgnored private var rawByteOrder: [String] = []
    @ObservationIgnored private var rawByteCount = 0
    @ObservationIgnored private var averageOrder: [String] = []
    @ObservationIgnored private var loading: [Request: Task<DecodeReading, Never>] = [:]
    @ObservationIgnored private var downloading: [String: Task<RawReading, Never>] = [:]
    @ObservationIgnored private var downloadWaiters: [String: Set<UUID>] = [:]
    @ObservationIgnored private var session = BernPictures.newSession()
    /// Addresses the server refused on this network.
    @ObservationIgnored private var refused: Set<String> = []
    /// Addresses a fill waits for: fills ask on every drawing.
    @ObservationIgnored private var averaging: Set<String> = []
    /// Loads waiting for their next try.
    @ObservationIgnored private var pauses: [UUID: CheckedContinuation<Void, Never>] = [:]
    /// Whether the network was there when last heard of; nil before that.
    @ObservationIgnored private var online: Bool?
    @ObservationIgnored private var lastCacheActivity: TimeInterval = ProcessInfo.processInfo.systemUptime
    @ObservationIgnored private var idleTrimTimer: DispatchSourceTimer?
    #if os(macOS)
    @ObservationIgnored private var memoryPressureSource: DispatchSourceMemoryPressure?
    #endif
    private let network = NWPathMonitor()
    /// Average colors as 0xRRGGBB, by URL; observed, so fills follow.
    private(set) var averages: [String: UInt32] = [:]

    var cachedPictureBytes: Int { pictureBytes }
    var cachedRawBytes: Int { rawByteCount }

    private init() {
        network.pathUpdateHandler = { path in
            let online = path.status == .satisfied
            Task { @MainActor in BernPictures.shared.networkChanged(online: online) }
        }
        network.start(queue: DispatchQueue(label: "dev.bern.pictures.network", qos: .utility))
        #if os(macOS)
        let front = NSApplication.didBecomeActiveNotification
        let pressure = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: .main)
        pressure.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                guard let self else { return }
                let critical = pressure.data.contains(.critical)
                self.handleMemoryPressure(critical: critical)
            }
        }
        pressure.resume()
        self.memoryPressureSource = pressure
        #elseif os(watchOS)
        let front = WKApplication.didBecomeActiveNotification
        #else
        let front = UIApplication.didBecomeActiveNotification
        NotificationCenter.default.addObserver(
            forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { BernPictures.shared.handleMemoryPressure(critical: true) }
        }
        NotificationCenter.default.addObserver(
            forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { BernPictures.shared.handleDidEnterBackground() }
        }
        #endif
        NotificationCenter.default.addObserver(forName: front, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { BernPictures.shared.tryAgain() }
        }
    }

    private static func bytesOf(_ picture: BernPicture) -> Int {
        BernImageCodec.bytesOf(picture)
    }

    private static func releaseSystemMemory() {
        #if canImport(Darwin)
        DispatchQueue.global(qos: .utility).async {
            _ = malloc_zone_pressure_relief(nil, 0)
        }
        #endif
    }

    private func scheduleIdleTrimIfNeeded() {
        guard idleTrimTimer == nil, pictureBytes > 0 || rawByteCount > 0 else { return }
        let timer = DispatchSource.makeTimerSource(queue: .main)
        timer.schedule(deadline: .now() + 3, repeating: 3, leeway: .milliseconds(500))
        timer.setEventHandler { [weak self] in
            MainActor.assumeIsolated {
                self?.performIdleTrim()
            }
        }
        timer.resume()
        idleTrimTimer = timer
    }

    private func stopIdleTrimTimer() {
        idleTrimTimer?.cancel()
        idleTrimTimer = nil
    }

    private func performIdleTrim() {
        let idleSeconds = ProcessInfo.processInfo.systemUptime - lastCacheActivity
        guard idleSeconds >= 3 else { return }
        // Drop in-memory encoded bytes once idle, trim decoded pixels to 25%, and return free heap pages.
        trimCaches(pictureBudget: Self.maxPictureBytes / 4, rawBudget: 0)
        BernImageCodec.trimMemory(aggressive: false)
        Self.releaseSystemMemory()
        if pictureBytes <= Self.maxPictureBytes / 4 && rawByteCount == 0 {
            stopIdleTrimTimer()
        }
    }

    /// Trims decoded pixel and raw-byte caches down to the requested byte budgets.
    func trimCaches(pictureBudget: Int, rawBudget: Int) {
        let targetPictures = max(0, pictureBudget)
        let targetRaw = max(0, rawBudget)
        while pictureBytes > targetPictures && !pictureOrder.isEmpty {
            let oldest = pictureOrder.removeFirst()
            if let evicted = pictures.removeValue(forKey: oldest) {
                pictureBytes -= Self.bytesOf(evicted)
            }
        }
        if targetPictures == 0 {
            pictures.removeAll(keepingCapacity: false)
            pictureOrder.removeAll(keepingCapacity: false)
            pictureBytes = 0
        }
        while rawByteCount > targetRaw && !rawByteOrder.isEmpty {
            let oldest = rawByteOrder.removeFirst()
            if let evicted = rawBytes.removeValue(forKey: oldest) {
                rawByteCount -= evicted.count
            }
        }
        if targetRaw == 0 {
            rawBytes.removeAll(keepingCapacity: false)
            rawByteOrder.removeAll(keepingCapacity: false)
            rawByteCount = 0
        }
        if pictureBytes == 0 && rawByteCount == 0 {
            stopIdleTrimTimer()
        }
    }

    func handleMemoryPressure(critical: Bool) {
        if critical {
            trimCaches(pictureBudget: 0, rawBudget: 0)
            BernImageCodec.trimMemory(aggressive: true)
        } else {
            trimCaches(pictureBudget: Self.maxPictureBytes / 4, rawBudget: 0)
            BernImageCodec.trimMemory(aggressive: false)
        }
        Self.releaseSystemMemory()
    }

    func handleDidEnterBackground() {
        trimCaches(pictureBudget: Self.maxPictureBytes / 4, rawBudget: 0)
        BernImageCodec.trimMemory(aggressive: false)
        Self.releaseSystemMemory()
    }

    private func remember(_ request: Request, _ picture: BernPicture) {
        lastCacheActivity = ProcessInfo.processInfo.systemUptime
        let size = Self.bytesOf(picture)
        guard size <= Self.maxPictureBytes else { return }
        if let existing = pictures.removeValue(forKey: request) {
            pictureBytes -= Self.bytesOf(existing)
            pictureOrder.removeAll { $0 == request }
        }
        pictures[request] = picture
        pictureOrder.append(request)
        pictureBytes += size
        while pictureBytes > Self.maxPictureBytes && !pictureOrder.isEmpty {
            let oldest = pictureOrder.removeFirst()
            if let evicted = pictures.removeValue(forKey: oldest) {
                pictureBytes -= Self.bytesOf(evicted)
            }
        }
        scheduleIdleTrimIfNeeded()
    }

    private func touchPicture(_ request: Request) {
        lastCacheActivity = ProcessInfo.processInfo.systemUptime
        guard pictureOrder.last != request else { return }
        pictureOrder.removeAll { $0 == request }
        pictureOrder.append(request)
    }

    private func rememberRawBytes(_ url: String, _ data: Data) {
        lastCacheActivity = ProcessInfo.processInfo.systemUptime
        guard data.count <= Self.maxRawBytes else { return }
        if let existing = rawBytes.removeValue(forKey: url) {
            rawByteCount -= existing.count
            rawByteOrder.removeAll { $0 == url }
        }
        rawBytes[url] = data
        rawByteOrder.append(url)
        rawByteCount += data.count
        while rawByteCount > Self.maxRawBytes && !rawByteOrder.isEmpty {
            let oldest = rawByteOrder.removeFirst()
            if let evicted = rawBytes.removeValue(forKey: oldest) {
                rawByteCount -= evicted.count
            }
        }
        scheduleIdleTrimIfNeeded()
    }

    private func touchRawBytes(_ url: String) {
        lastCacheActivity = ProcessInfo.processInfo.systemUptime
        guard rawByteOrder.last != url else { return }
        rawByteOrder.removeAll { $0 == url }
        rawByteOrder.append(url)
    }

    private func forgetRawBytes(_ url: String) {
        if let existing = rawBytes.removeValue(forKey: url) {
            rawByteCount -= existing.count
            rawByteOrder.removeAll { $0 == url }
        }
    }

    private func rememberAverage(_ url: String, _ value: UInt32) {
        if averages[url] != nil {
            averageOrder.removeAll { $0 == url }
        }
        averages[url] = value
        averageOrder.append(url)
        while averageOrder.count > Self.maxAverages {
            let oldest = averageOrder.removeFirst()
            averages.removeValue(forKey: oldest)
        }
    }

    private func rememberRefused(_ url: String) {
        if refused.count >= Self.maxRefused {
            refused.removeAll(keepingCapacity: true)
        }
        refused.insert(url)
    }

    func cached(_ request: Request) -> BernPicture? { pictures[request] }

    /// A picture from a file on this device of no more than 2 MB, read and
    /// decoded now, on the interface thread, unless it is kept already;
    /// pictures from the network and larger files load in the background.
    func local(_ request: Request) -> BernPicture? {
        if let picture = pictures[request] { return picture }
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let location = URL(string: request.url), location.isFileURL,
              let size = (try? location.resourceValues(forKeys: [.fileSizeKey]))?.fileSize, size <= 2_000_000,
              let source = CGImageSourceCreateWithURL(location as CFURL, noCache) else { return nil }
        let pixels = BernImageCodec.sampledPixels(source, width: request.width, height: request.height, fit: request.fit, scale: request.scale)
        guard let picture = BernImageCodec.decode(source, pixels: pixels, prepareForDisplay: request.prepareForDisplay) else { return nil }
        remember(request, picture)
        return picture
    }

    func load(_ url: String, priority: Priority = .normal) async -> BernPicture? {
        await load(Request(url: url), priority: priority)
    }

    private func releaseDownloadWaiter(url: String, id: UUID, task: Task<RawReading, Never>) {
        guard var waiters = downloadWaiters[url], waiters.remove(id) != nil else { return }
        if waiters.isEmpty {
            downloadWaiters.removeValue(forKey: url)
            if downloading[url] == task {
                downloading.removeValue(forKey: url)
                task.cancel()
            }
        } else {
            downloadWaiters[url] = waiters
        }
    }

    private func finishDownload(url: String, id: UUID, task: Task<RawReading, Never>) {
        if var waiters = downloadWaiters[url] {
            waiters.remove(id)
            if waiters.isEmpty {
                downloadWaiters.removeValue(forKey: url)
            } else {
                downloadWaiters[url] = waiters
            }
        }
        if downloading[url] == task {
            downloading.removeValue(forKey: url)
        }
    }

    /// Decodes `request` from in-memory bytes on a background task, deduplicating identical requests.
    private func decodeFromBytes(_ data: Data, request: Request) async -> DecodeReading {
        let needsAverage = averages[request.url] == nil
        let task = loading[request] ?? Task.detached(priority: .userInitiated) {
            Self.decodeData(data, request: request, computeAverage: needsAverage)
        }
        loading[request] = task
        let reading = await task.value
        if loading[request] == task {
            loading.removeValue(forKey: request)
        }
        return reading
    }

    /// The picture of `request`, when it has come; nil when there is no such
    /// file or the caller stopped waiting. A view's task ends with the view,
    /// and a view that appears again starts over.
    func load(_ request: Request, priority: Priority = .normal) async -> BernPicture? {
        var tries = 0
        while !Task.isCancelled {
            if let picture = pictures[request] {
                touchPicture(request)
                return picture
            }
            if refused.contains(request.url) {
                await pause(nil)
                continue
            }

            let reading: DecodeReading
            let isLocalSource = Self.served(request.url) || URL(string: request.url)?.isFileURL == true
            if isLocalSource {
                let needsAverage = averages[request.url] == nil
                let task = loading[request] ?? Task.detached(priority: .userInitiated) {
                    await Self.readLocal(request, computeAverage: needsAverage)
                }
                loading[request] = task
                reading = await task.value
                if loading[request] == task {
                    loading.removeValue(forKey: request)
                }
            } else if let cachedBytes = rawBytes[request.url] {
                touchRawBytes(request.url)
                reading = await decodeFromBytes(cachedBytes, request: request)
                if case .refused = reading {
                    forgetRawBytes(request.url)
                    Self.disk.remove(for: request.url)
                }
            } else {
                guard URL(string: request.url) != nil else { return nil }
                let task: Task<RawReading, Never>
                if let existing = downloading[request.url] {
                    Self.remoteGate.promote(url: request.url, to: priority)
                    task = existing
                } else {
                    let url = request.url
                    let created = Task.detached(priority: .userInitiated) {
                        await Self.fetchRaw(url, priority: priority)
                    }
                    downloading[url] = created
                    task = created
                }
                let waiterID = UUID()
                downloadWaiters[request.url, default: []].insert(waiterID)
                let raw = await withTaskCancellationHandler {
                    await task.value
                } onCancel: {
                    Task { @MainActor in
                        BernPictures.shared.releaseDownloadWaiter(url: request.url, id: waiterID, task: task)
                    }
                }
                finishDownload(url: request.url, id: waiterID, task: task)
                if Task.isCancelled { return nil }

                switch raw {
                case let .data(bytes):
                    if Self.diskCacheable(request.url) {
                        rememberRawBytes(request.url, bytes)
                    }
                    let decoded = await decodeFromBytes(bytes, request: request)
                    if case .refused = decoded {
                        forgetRawBytes(request.url)
                        Self.disk.remove(for: request.url)
                    }
                    reading = decoded
                case .unreachable:
                    reading = .unreachable
                case let .silent(used):
                    reading = .silent(used)
                case .refused:
                    reading = .refused
                case .absent:
                    reading = .absent
                }
            }

            if Task.isCancelled { return nil }
            switch reading {
            case let .picture(picture, average):
                remember(request, picture)
                if averages[request.url] == nil, let average {
                    rememberAverage(request.url, average)
                }
                return picture
            case let .silent(used):
                // Requests to one server share a connection, and the next
                // try would join the one that stalled. A session shares
                // nothing with another; the old one goes with its last task.
                if used === session {
                    used.finishTasksAndInvalidate()
                    session = Self.newSession()
                }
                fallthrough
            case .unreachable:
                let wait = tries < Self.waits.count ? Self.waits[tries] : nil
                await pause(wait.map { $0 * .random(in: 0.75...1.25) })
                tries = wait == nil ? 0 : tries + 1
            case .refused:
                rememberRefused(request.url)
            case .absent:
                return nil
            }
        }
        return nil
    }

    private static func newSession() -> URLSession {
        let configuration = URLSessionConfiguration.default
        configuration.timeoutIntervalForRequest = silence
        configuration.urlCache = nil
        return URLSession(configuration: configuration)
    }

    /// Whether `url` is a non-loopback http(s) URL eligible for on-disk caching.
    private nonisolated static func diskCacheable(_ url: String) -> Bool {
        guard !served(url),
              let location = URL(string: url),
              !location.isFileURL,
              let scheme = location.scheme?.lowercased(),
              scheme == "http" || scheme == "https",
              let host = location.host?.lowercased(),
              !host.isEmpty
        else { return false }
        return host != "127.0.0.1" && host != "localhost" && host != "::1" && host != "[::1]"
    }

    private nonisolated static func isValidImageData(_ data: Data) -> Bool {
        guard !data.isEmpty else { return false }
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let source = CGImageSourceCreateWithData(data as CFData, noCache) else { return false }
        return CGImageSourceGetCount(source) > 0
    }

    /// Whether the engine serves `url` (`bern::files::serve`).
    private nonisolated static func served(_ url: String) -> Bool {
        var address = url
        return address.withUTF8 { bern_files_served($0.baseAddress, $0.count) } != 0
    }

    /// What the engine serves at `url`, read away from the threads of Swift's
    /// tasks: a stream takes as long as it takes.
    private nonisolated static func stream(_ url: String) async -> Data? {
        await withCheckedContinuation { waiting in
            DispatchQueue.global(qos: .userInitiated).async {
                var address = url
                let buffer = address.withUTF8 { bern_files_read($0.baseAddress, $0.count) }
                defer { bern_buffer_free(buffer) }
                waiting.resume(returning: buffer.len > 0 ? Data(bytes: buffer.ptr, count: buffer.len) : nil)
            }
        }
    }

    /// Reads and decodes a local `file://` or `served()` resource off the interface thread.
    private nonisolated static func readLocal(_ request: Request, computeAverage: Bool) async -> DecodeReading {
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        let source: CGImageSource?
        if served(request.url) {
            guard let contents = await stream(request.url) else { return .absent }
            source = CGImageSourceCreateWithData(contents as CFData, noCache)
        } else if let location = URL(string: request.url), location.isFileURL {
            guard FileManager.default.fileExists(atPath: location.path) else { return .absent }
            source = CGImageSourceCreateWithURL(location as CFURL, noCache)
        } else {
            return .absent
        }
        guard let source,
              let picture = BernImageCodec.decode(
                source,
                pixels: BernImageCodec.sampledPixels(
                    source, width: request.width, height: request.height, fit: request.fit, scale: request.scale
                ),
                prepareForDisplay: request.prepareForDisplay
              )
        else { return .absent }
        let avg = computeAverage ? average(picture.image) : nil
        return .picture(picture, average: avg)
    }

    /// Fetches raw image bytes from disk cache or network (gated to 8 concurrent remote requests).
    private nonisolated static func fetchRaw(_ url: String, priority: Priority) async -> RawReading {
        let cacheable = diskCacheable(url)
        if cacheable, let diskData = await disk.read(for: url) {
            if isValidImageData(diskData) {
                return .data(diskData)
            }
            disk.remove(for: url)
        }
        guard await remoteGate.acquire(url: url, priority: priority) else { return .unreachable }
        defer { remoteGate.release() }
        if Task.isCancelled { return .unreachable }
        guard let location = URL(string: url) else { return .absent }
        let used = await MainActor.run { BernPictures.shared.session }
        do {
            let (contents, response) = try await used.data(from: location)
            if let status = (response as? HTTPURLResponse)?.statusCode, !(200..<300).contains(status) {
                return status == 408 || status == 429 || status >= 500 ? .unreachable : .refused
            }
            guard isValidImageData(contents) else { return .refused }
            if cacheable, !Task.isCancelled {
                disk.write(contents, for: url)
            }
            return .data(contents)
        } catch let error as URLError where lasting.contains(error.code) {
            return .refused
        } catch let error as URLError where error.code == .timedOut {
            return .silent(used)
        } catch {
            return .unreachable
        }
    }

    /// Decodes `data` for `request` off the interface thread.
    private nonisolated static func decodeData(_ data: Data, request: Request, computeAverage: Bool) -> DecodeReading {
        let noCache = [kCGImageSourceShouldCache: false] as CFDictionary
        guard let source = CGImageSourceCreateWithData(data as CFData, noCache),
              let picture = BernImageCodec.decode(
                source,
                pixels: BernImageCodec.sampledPixels(
                    source, width: request.width, height: request.height, fit: request.fit, scale: request.scale
                ),
                prepareForDisplay: request.prepareForDisplay
              )
        else { return .refused }
        let avg = computeAverage ? average(picture.image) : nil
        return .picture(picture, average: avg)
    }

    /// Waits `seconds`, or with nil for as long as it takes, until the
    /// network changes, the app comes to the front or the caller stops.
    private func pause(_ seconds: Double?) async {
        let id = UUID()
        await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                guard !Task.isCancelled else { return continuation.resume() }
                pauses[id] = continuation
                guard let seconds else { return }
                Task {
                    try? await Task.sleep(for: .seconds(seconds))
                    pauses.removeValue(forKey: id)?.resume()
                }
            }
        } onCancel: {
            Task { @MainActor in pauses.removeValue(forKey: id)?.resume() }
        }
    }

    /// Every load waiting for its next try goes now.
    private func tryAgain() {
        let waiting = pauses.values
        pauses = [:]
        waiting.forEach { $0.resume() }
    }

    /// The system's word on the network: once it is there after a change, a
    /// new way out may answer what the last one could not.
    private func networkChanged(online now: Bool) {
        let first = online == nil
        online = now
        guard now, !first else { return }
        refused = []
        tryAgain()
    }

    /// The average color of `url`'s picture, loading a tiny thumbnail when needed.
    func average(_ url: String?) -> BernColor? {
        guard let url else { return nil }
        if let value = averages[url] { return .fixed(light: value, dark: value) }
        let request = Request(url: url, width: 32, height: 32, fit: .contain, scale: 1)
        if pictures[request] == nil, averaging.insert(url).inserted {
            Task {
                _ = await load(request)
                averaging.remove(url)
            }
        }
        return nil
    }

    /// The mean of the picture drawn down to one pixel.
    private nonisolated static func average(_ image: CGImage) -> UInt32 {
        var pixel = [UInt8](repeating: 0, count: 4)
        guard let context = CGContext(
            data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        else { return 0x808080 }
        context.interpolationQuality = .medium
        context.draw(image, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        return (UInt32(pixel[0]) << 16) | (UInt32(pixel[1]) << 8) | UInt32(pixel[2])
    }
}

// MARK: - Files

/// The kinds of file a control takes (`files:`): categories and `.ext`
/// extensions, separated by spaces.
@MainActor
enum BernFiles {
    /// Containers a category takes besides the system's own types, since
    /// the system may not know some, such as Matroska.
    private static let extensions: [String: [String]] = [/*bern:file-extensions*/]
    private static let categories: [String: [UTType]] = [
        "any": [.item], "video": [.movie, .video], "audio": [.audio], "picture": [.image],
        "photo": [.image], "folder": [.folder],
    ]

    static func words(_ kinds: String) -> [String] {
        kinds.split(separator: " ").map(String.init)
    }

    /// The content types of `kinds`, for the open panel and for drags.
    static func types(_ kinds: String) -> [UTType] {
        var types: [UTType] = []
        for word in words(kinds) {
            let named = word.hasPrefix(".") ? [String(word.dropFirst())] : extensions[word] ?? []
            for type in (word.hasPrefix(".") ? [] : categories[word] ?? [])
                + named.compactMap({ UTType(filenameExtension: $0) })
            where !types.contains(type) {
                types.append(type)
            }
        }
        return types
    }

    /// The kinds of `[[app.opens]]`: what no drop takes goes to the engine.
    static let engineKinds = "/*bern:engine-opens*/"

    /// Drops that also take the files the system opens with the app, and
    /// files that wait for one.
    private static var openers: [UUID: (kinds: String, give: @MainActor (URL) -> Void)] = [:]
    private static var waiting: [URL] = []

    static func register(_ token: UUID, kinds: String, give: @escaping @MainActor (URL) -> Void) {
        openers[token] = (kinds, give)
        deliver()
    }

    static func unregister(_ token: UUID) {
        openers[token] = nil
    }

    /// Files the system opens with the app: each goes to a drop that takes
    /// its kind, else to the engine if `[[app.opens]]` declares it. With no
    /// drop on screen the primary window comes back and the files the
    /// engine does not take wait for one; files nothing takes are left alone.
    static func open(_ urls: [URL]) {
        waiting += urls
        if openers.isEmpty { bernShowPrimaryWindow() }
        deliver()
    }

    private static func deliver() {
        let urls = waiting
        waiting = []
        for url in urls {
            if let opener = openers.values.first(where: { accepts(url, kinds: $0.kinds) }) {
                opener.give(url)
            } else if !engineKinds.isEmpty, accepts(url, kinds: engineKinds) {
                var address = url.absoluteString
                address.withUTF8 { bern_files_opened($0.baseAddress, $0.count) }
            } else if openers.isEmpty {
                waiting.append(url)
            }
        }
    }

    /// Whether `url` names a file of `kinds`: by its extension, or by the
    /// type the system knows for it.
    static func accepts(_ url: URL, kinds: String) -> Bool {
        let words = words(kinds)
        if words.contains("any") { return true }
        let folder = url.isFileURL
            && ((try? url.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory ?? false)
        if folder { return words.contains("folder") }
        let ext = url.pathExtension.lowercased()
        if ext.isEmpty { return false }
        if words.contains("." + ext) { return true }
        let type = UTType(filenameExtension: ext)
        return words.contains { word in
            extensions[word]?.contains(ext) == true
                || (word != "folder" && type.map { type in
                    (categories[word] ?? []).contains { type.conforms(to: $0) }
                } ?? false)
        }
    }
}

/// Content that takes a file of `kinds` dropped onto it. `over` follows
/// whether such a file is held above it; files of other kinds are refused.
/// With `opens`, it also takes the files the system opens with the app.
struct BernDrop: ViewModifier {
    let kinds: String
    let over: Binding<Bool>?
    var opens = false
    let give: @MainActor (URL) -> Void
    @State private var inside = false
    @State private var accepted = false
    @State private var token = UUID()

    func body(content: Content) -> some View {
        content
            .onAppear { if opens { BernFiles.register(token, kinds: kinds, give: give) } }
            .onDisappear { BernFiles.unregister(token) }
            // A television or watch has no drag and drop: there only the files
            // the system opens with the app arrive.
            #if !os(tvOS) && !os(watchOS)
            .onDrop(
                of: [.fileURL] + BernFiles.types(kinds),
                delegate: BernDropDelegate(
                    kinds: kinds, inside: $inside, accepted: $accepted, give: give))
            #endif
            .onChange(of: accepted) { _, accepted in
                if over?.wrappedValue != accepted { over?.wrappedValue = accepted }
            }
    }
}

#if !os(tvOS) && !os(watchOS)
@MainActor
private struct BernDropDelegate: DropDelegate {
    let kinds: String
    let inside: Binding<Bool>
    let accepted: Binding<Bool>
    let give: @MainActor (URL) -> Void

    func dropEntered(info: DropInfo) {
        inside.wrappedValue = true
        if !BernFiles.words(kinds).contains("folder"),
            info.hasItemsConforming(to: BernFiles.types(kinds))
        {
            accepted.wrappedValue = true
            return
        }
        // The kind of a dragged file URL is only known from the URL.
        guard let provider = info.itemProviders(for: [.fileURL]).first else { return }
        let kinds = kinds
        let inside = inside
        let accepted = accepted
        Self.url(of: provider) { url in
            if inside.wrappedValue {
                accepted.wrappedValue = url.map { BernFiles.accepts($0, kinds: kinds) } ?? false
            }
        }
    }

    func dropExited(info: DropInfo) {
        inside.wrappedValue = false
        accepted.wrappedValue = false
    }

    func dropUpdated(info: DropInfo) -> DropProposal? {
        DropProposal(operation: accepted.wrappedValue ? .copy : .forbidden)
    }

    func validateDrop(info: DropInfo) -> Bool {
        info.hasItemsConforming(to: [.fileURL] + BernFiles.types(kinds))
    }

    func performDrop(info: DropInfo) -> Bool {
        let wanted = accepted.wrappedValue
        inside.wrappedValue = false
        accepted.wrappedValue = false
        guard wanted else { return false }
        let kinds = kinds
        let give = give
        if let provider = info.itemProviders(for: [.fileURL]).first {
            Self.url(of: provider) { url in
                if let url, BernFiles.accepts(url, kinds: kinds) { give(url) }
            }
            return true
        }
        // A file from another app's storage, such as Files on iOS, is
        // opened where it is.
        guard let provider = info.itemProviders(for: BernFiles.types(kinds)).first,
            let type = provider.registeredTypeIdentifiers.first
        else { return false }
        _ = provider.loadInPlaceFileRepresentation(forTypeIdentifier: type) { url, _, _ in
            guard let url else { return }
            Task { @MainActor in
                _ = url.startAccessingSecurityScopedResource()
                give(url)
            }
        }
        return true
    }

    private static func url(of provider: NSItemProvider, then: @escaping @MainActor (URL?) -> Void) {
        _ = provider.loadObject(ofClass: URL.self) { url, _ in
            Task { @MainActor in then(url) }
        }
    }
}
#endif

// Fixed logical scenes use a single transform so images, type and hit targets
// stay registered while fitting a smaller hosting window. No app frame clock.
struct BernScaleBox<Content: View>: View {
    let width: CGFloat
    let height: CGFloat
    @ViewBuilder var content: () -> Content
    /// The scale of a scene around this one.
    @Environment(\.bernSceneScale) private var outer
    var body: some View {
        GeometryReader { geometry in
            let scale = min(geometry.size.width / max(1, width), geometry.size.height / max(1, height))
            let fits = scale > 0 && scale.isFinite
            ZStack(alignment: .topLeading) { content() }
                .environment(\.bernSceneRoom, BernSceneRoom(
                    width: width,
                    height: height,
                    x: fits ? max(0, (geometry.size.width / scale - width) / 2) : 0,
                    y: fits ? max(0, (geometry.size.height / scale - height) / 2) : 0
                ))
                #if os(tvOS)
                // Text the scene leaves to the system reads at the design's
                // body size, not at tvOS's, which the scale would enlarge.
                .font(.system(size: bernSceneBodySize))
                #endif
                .environment(\.bernSceneScaled, true)
                .environment(\.bernSceneScale, outer * scale)
                .frame(width: width, height: height)
                .scaleEffect(scale, anchor: .topLeading)
                .frame(width: width * scale, height: height * scale, alignment: .topLeading)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
        .clipped()
    }
}

/// A native slider's interaction binding is the only source of haptic events.
/// Engine snapshots and programmatic changes bypass it. Feedback has its own
/// detents, without rounding the value sent to the control or its action.
struct BernSliderInteraction<Content: View>: View {
    @Binding var value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let onEditingChanged: (Bool) -> Void
    @ViewBuilder let content: (Binding<Double>, @escaping (Bool) -> Void) -> Content
    @Environment(\.bernInForm) private var inForm
    @State private var editing = false
    @State private var lastDetent: Double?
    @State private var feedback = 0

    private var feedbackEnabled: Bool {
        #if os(watchOS)
        return true
        #elseif os(iOS)
        if #available(iOS 26.0, *) { return true }
        return false
        #else
        return false
        #endif
    }

    private func detent(_ value: Double) -> Double? {
        let span = maximum - minimum
        guard value.isFinite, span.isFinite, span > 0 else { return nil }
        let fraction = min(max((value - minimum) / span, 0), 1)
        if let step, step.isFinite, step > 0 {
            return (fraction * span / step).rounded()
        }
        return (fraction * 100).rounded()
    }

    private var interactionBinding: Binding<Double> {
        Binding(get: { value }, set: { next in
            if feedbackEnabled && editing && next != value {
                let detent = detent(next)
                if let detent, detent != lastDetent {
                    feedback &+= 1
                }
                lastDetent = detent
            }
            value = next
        })
    }

    private func edit(_ active: Bool) {
        if feedbackEnabled && active && !editing {
            lastDetent = detent(value)
            feedback &+= 1
        }
        editing = active
        onEditingChanged(active)
    }

    var body: some View {
        #if os(watchOS)
        content(interactionBinding, edit)
            .modifier(BernSliderFeedback(trigger: feedback))
            .listRowBackground(inForm ? Color.clear : nil)
        #else
        content(interactionBinding, edit)
            .modifier(BernSliderFeedback(trigger: feedback))
        #endif
    }
}

/// SwiftUI asks the system for selection feedback, respecting its haptic
/// settings and hardware. Older systems and other platforms stay unchanged.
private struct BernSliderFeedback: ViewModifier {
    let trigger: Int

    func body(content: Content) -> some View {
        #if os(iOS)
        if #available(iOS 26.0, *) {
            content.sensoryFeedback(.selection, trigger: trigger)
        } else {
            content
        }
        #elseif os(watchOS)
        content.sensoryFeedback(.selection, trigger: trigger)
        #else
        content
        #endif
    }
}

struct BernControlledSlider: View {
    let value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let label: String
    let labelHidden: Bool
    let continuous: Bool
    let commit: (Double) -> Void
    // Native tracking can keep the edit callback from the start of a drag.
    // Remember engine updates even while the thumb owns the preview.
    @State private var latestValue = 0.0
    @State private var preview = 0.0
    @State private var editing = false
    @State private var lastSubmitted: Double?
    @State private var lastCommitAt = -Double.infinity
    @State private var pendingCommit: Task<Void, Never>?
    @State private var awaitingValue: Double?
    @State private var awaitingUntil = -Double.infinity
    @State private var awaitingClearTask: Task<Void, Never>?

    private func snap(_ raw: Double) -> Double {
        var next = min(maximum, max(minimum, raw))
        if let step, step.isFinite, step > 0 {
            next = minimum + ((next - minimum) / step).rounded() * step
            next = min(maximum, max(minimum, next))
        }
        return next
    }

    private var previewBinding: Binding<Double> {
        Binding(get: { preview }, set: { next in
            #if os(macOS)
            let snapped = snap(next)
            #else
            let snapped = next
            #endif
            preview = snapped
            if continuous { scheduleCommit() }
        })
    }

    var body: some View {
        Group {
            #if os(tvOS)
            BernFocusSlider(value: previewBinding, minimum: minimum, maximum: maximum, step: step, label: label, labelHidden: labelHidden, onEditingChanged: edit)
            #elseif os(macOS)
            // Omit `step:` from macOS `SwiftUI.Slider` so AppKit's `NSSlider`
            // never draws hundreds of tick marks along the track; `previewBinding`
            // quantizes to `step` directly while keeping the track smooth.
            BernSliderInteraction(value: previewBinding, minimum: minimum, maximum: maximum, step: step, onEditingChanged: edit) { binding, editing in
                Slider(value: binding, in: minimum...maximum, onEditingChanged: editing) { Text(verbatim: label) }
            }
            #else
            BernSliderInteraction(value: previewBinding, minimum: minimum, maximum: maximum, step: step, onEditingChanged: edit) { binding, editing in
                if let step {
                    Slider(value: binding, in: minimum...maximum, step: step, onEditingChanged: editing) { Text(verbatim: label) }
                } else {
                    Slider(value: binding, in: minimum...maximum, onEditingChanged: editing) { Text(verbatim: label) }
                }
            }
            #endif
        }
        .modifier(BernSliderLabelHidden(hidden: labelHidden))
        .bernAccentTint()
        .onAppear { latestValue = value; preview = value; lastSubmitted = value }
        .onChange(of: value) { _, newValue in
            latestValue = newValue
            guard !editing, pendingCommit == nil else { return }
            if let target = awaitingValue {
                if abs(newValue - target) <= 1e-6 {
                    clearAwaiting()
                    preview = newValue
                    lastSubmitted = newValue
                } else if ProcessInfo.processInfo.systemUptime < awaitingUntil {
                    return
                } else {
                    clearAwaiting()
                    preview = newValue
                    lastSubmitted = newValue
                }
            } else {
                preview = newValue
                lastSubmitted = newValue
            }
        }
        .onDisappear {
            pendingCommit?.cancel()
            pendingCommit = nil
            clearAwaiting()
            if continuous && editing { submit() }
        }
    }

    // Coalesce pointer events at 60 Hz, including the trailing value when the
    // pointer stops while still held. Engine snapshots never feed this binding back.
    private func scheduleCommit() {
        let remaining = 1.0 / 60.0 - (ProcessInfo.processInfo.systemUptime - lastCommitAt)
        if remaining <= 0 {
            pendingCommit?.cancel()
            pendingCommit = nil
            submit()
        } else if pendingCommit == nil {
            pendingCommit = Task { @MainActor in
                try? await Task.sleep(nanoseconds: UInt64(remaining * 1_000_000_000))
                guard !Task.isCancelled else { return }
                pendingCommit = nil
                submit()
            }
        }
    }

    private func submit() {
        guard lastSubmitted != preview else { return }
        lastSubmitted = preview
        lastCommitAt = ProcessInfo.processInfo.systemUptime
        commit(preview)
    }

    private func armAwaiting(_ target: Double) {
        clearAwaiting()
        guard abs(latestValue - target) > 1e-6 else { return }
        awaitingValue = target
        awaitingUntil = ProcessInfo.processInfo.systemUptime + 0.35
        awaitingClearTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 350_000_000)
            guard !Task.isCancelled, !editing, pendingCommit == nil, awaitingValue != nil else { return }
            clearAwaiting()
            preview = latestValue
            lastSubmitted = latestValue
        }
    }

    private func clearAwaiting() {
        awaitingClearTask?.cancel()
        awaitingClearTask = nil
        awaitingValue = nil
        awaitingUntil = -Double.infinity
    }

    private func edit(_ active: Bool) {
        editing = active
        if active {
            clearAwaiting()
        } else {
            pendingCommit?.cancel()
            pendingCommit = nil
            let target = preview
            if continuous {
                submit()
            } else {
                lastSubmitted = target
                lastCommitAt = ProcessInfo.processInfo.systemUptime
                commit(target)
            }
            armAwaiting(target)
        }
    }
}
struct BernSliderLabelHidden: ViewModifier {
    let hidden: Bool
    func body(content: Content) -> some View { if hidden { content.labelsHidden() } else { content } }
}

#if os(macOS)
private struct BernAppKitVerticalSlider: NSViewRepresentable {
    @Binding var value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let label: String
    let onEditingChanged: (Bool) -> Void

    final class Coordinator: NSObject {
        var value: Binding<Double>
        var minimum: Double
        var maximum: Double
        var step: Double?
        var onEditingChanged: (Bool) -> Void
        var editing = false

        init(value: Binding<Double>, minimum: Double, maximum: Double, step: Double?,
             onEditingChanged: @escaping (Bool) -> Void) {
            self.value = value
            self.minimum = minimum
            self.maximum = maximum
            self.step = step
            self.onEditingChanged = onEditingChanged
        }

        private func snap(_ raw: Double) -> Double {
            var next = min(maximum, max(minimum, raw))
            if let step, step.isFinite, step > 0 {
                next = minimum + ((next - minimum) / step).rounded() * step
                next = min(maximum, max(minimum, next))
            }
            return next
        }

        @MainActor @objc func changed(_ sender: NSSlider) {
            let next = snap(sender.doubleValue)
            if sender.doubleValue != next { sender.doubleValue = next }
            let eventType = NSApp.currentEvent?.type
            if eventType == .leftMouseDown || eventType == .leftMouseDragged {
                if !editing {
                    editing = true
                    onEditingChanged(true)
                }
                if value.wrappedValue != next { value.wrappedValue = next }
            } else if eventType == .leftMouseUp {
                if value.wrappedValue != next { value.wrappedValue = next }
                if editing {
                    editing = false
                    onEditingChanged(false)
                }
            } else {
                if value.wrappedValue != next { value.wrappedValue = next }
                onEditingChanged(true)
                onEditingChanged(false)
            }
        }
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(value: $value, minimum: minimum, maximum: maximum, step: step, onEditingChanged: onEditingChanged)
    }

    func makeNSView(context: Context) -> NSSlider {
        let slider = NSSlider(value: value, minValue: minimum, maxValue: maximum,
                              target: context.coordinator, action: #selector(Coordinator.changed(_:)))
        slider.isVertical = true
        slider.isContinuous = true
        slider.focusRingType = .none
        slider.setAccessibilityLabel(label)
        return slider
    }

    func updateNSView(_ slider: NSSlider, context: Context) {
        context.coordinator.value = $value
        context.coordinator.minimum = minimum
        context.coordinator.maximum = maximum
        context.coordinator.step = step
        context.coordinator.onEditingChanged = onEditingChanged
        if slider.minValue != minimum { slider.minValue = minimum }
        if slider.maxValue != maximum { slider.maxValue = maximum }
        if !context.coordinator.editing && abs(slider.doubleValue - value) > 1e-9 {
            slider.doubleValue = value
        }
        slider.setAccessibilityLabel(label)
    }
}
#endif

/// A vertical slider (`axis: vertical`): `min` at the bottom, `max` at the top,
/// using AppKit's vertical `NSSlider` on macOS and an accessible vertical drag
/// track on touch/watch platforms.
struct BernVerticalSlider: View {
    @Binding var value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let label: String
    let labelHidden: Bool
    let minimumIcon: String?
    let maximumIcon: String?
    let onEditingChanged: (Bool) -> Void
    @Environment(\.bernAccent) private var accent
    @State private var dragging = false

    private var span: Double { maximum - minimum }
    private var fraction: Double {
        guard span.isFinite, span > 0 else { return 0 }
        return min(1, max(0, (value - minimum) / span))
    }

    private func snap(_ raw: Double) -> Double {
        var next = min(maximum, max(minimum, raw))
        if let step, step.isFinite, step > 0 {
            next = minimum + ((next - minimum) / step).rounded() * step
            next = min(maximum, max(minimum, next))
        }
        return next
    }

    var body: some View {
        BernSliderInteraction(value: $value, minimum: minimum, maximum: maximum, step: step, onEditingChanged: onEditingChanged) { binding, edit in
            VStack(spacing: 6) {
                if !labelHidden && !label.isEmpty {
                    Text(verbatim: label)
                }
                if let maximumIcon {
                    BernIcon(name: maximumIcon).foregroundStyle(.secondary).accessibilityHidden(true)
                }
                #if os(macOS)
                BernAppKitVerticalSlider(
                    value: binding,
                    minimum: minimum,
                    maximum: maximum,
                    step: step,
                    label: label,
                    onEditingChanged: edit
                )
                .frame(width: 24)
                .frame(minHeight: 60, maxHeight: .infinity)
                #else
                GeometryReader { proxy in
                    let thumb: CGFloat = 22
                    let trackHeight = max(1, proxy.size.height - thumb)
                    let filled = trackHeight * fraction
                    ZStack(alignment: .bottom) {
                        Capsule()
                            .fill(Color.primary.opacity(0.18))
                            .frame(width: 4)
                            .padding(.vertical, thumb / 2)
                        Capsule()
                            .fill(accent ?? Color.accentColor)
                            .frame(width: 4, height: filled)
                            .padding(.bottom, thumb / 2)
                        Circle()
                            .fill(Color.white)
                            .frame(width: thumb, height: thumb)
                            .shadow(color: .black.opacity(0.22), radius: 2, y: 1)
                            .offset(y: -filled)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .contentShape(Rectangle())
                    #if !os(tvOS)
                    .gesture(
                        DragGesture(minimumDistance: 0)
                            .onChanged { gesture in
                                if !dragging {
                                    dragging = true
                                    edit(true)
                                }
                                let f = min(1, max(0, 1 - Double((gesture.location.y - thumb / 2) / trackHeight)))
                                let next = snap(minimum + f * span)
                                if binding.wrappedValue != next { binding.wrappedValue = next }
                            }
                            .onEnded { gesture in
                                let f = min(1, max(0, 1 - Double((gesture.location.y - thumb / 2) / trackHeight)))
                                let next = snap(minimum + f * span)
                                if binding.wrappedValue != next { binding.wrappedValue = next }
                                dragging = false
                                edit(false)
                            }
                    )
                    #endif
                }
                .frame(width: 28)
                .frame(minHeight: 60, maxHeight: .infinity)
                .accessibilityElement()
                .accessibilityLabel(Text(verbatim: label))
                .accessibilityValue(Text(verbatim: BernText.text(value)))
                .accessibilityAdjustableAction { direction in
                    let delta = step ?? (span / 20.0)
                    let next = snap(value + (direction == .increment ? delta : -delta))
                    edit(true)
                    binding.wrappedValue = next
                    edit(false)
                }
                #endif
                if let minimumIcon {
                    BernIcon(name: minimumIcon).foregroundStyle(.secondary).accessibilityHidden(true)
                }
            }
        }
    }
}

struct BernControlledVerticalSlider: View {
    let value: Double
    let minimum: Double
    let maximum: Double
    let step: Double?
    let label: String
    let labelHidden: Bool
    let continuous: Bool
    let minimumIcon: String?
    let maximumIcon: String?
    let commit: (Double) -> Void
    // Native tracking can keep the edit callback from the start of a drag.
    // Remember engine updates even while the thumb owns the preview.
    @State private var latestValue = 0.0
    @State private var preview = 0.0
    @State private var editing = false
    @State private var lastSubmitted: Double?
    @State private var lastCommitAt = -Double.infinity
    @State private var pendingCommit: Task<Void, Never>?
    @State private var awaitingValue: Double?
    @State private var awaitingUntil = -Double.infinity
    @State private var awaitingClearTask: Task<Void, Never>?

    private var previewBinding: Binding<Double> {
        Binding(get: { preview }, set: { next in
            preview = next
            if continuous { scheduleCommit() }
        })
    }

    var body: some View {
        BernVerticalSlider(
            value: previewBinding,
            minimum: minimum,
            maximum: maximum,
            step: step,
            label: label,
            labelHidden: labelHidden,
            minimumIcon: minimumIcon,
            maximumIcon: maximumIcon,
            onEditingChanged: edit
        )
        .bernAccentTint()
        .onAppear { latestValue = value; preview = value; lastSubmitted = value }
        .onChange(of: value) { _, newValue in
            latestValue = newValue
            guard !editing, pendingCommit == nil else { return }
            if let target = awaitingValue {
                if abs(newValue - target) <= 1e-6 {
                    clearAwaiting()
                    preview = newValue
                    lastSubmitted = newValue
                } else if ProcessInfo.processInfo.systemUptime < awaitingUntil {
                    return
                } else {
                    clearAwaiting()
                    preview = newValue
                    lastSubmitted = newValue
                }
            } else {
                preview = newValue
                lastSubmitted = newValue
            }
        }
        .onDisappear {
            pendingCommit?.cancel()
            pendingCommit = nil
            clearAwaiting()
            if continuous && editing { submit() }
        }
    }

    private func scheduleCommit() {
        let remaining = 1.0 / 60.0 - (ProcessInfo.processInfo.systemUptime - lastCommitAt)
        if remaining <= 0 {
            pendingCommit?.cancel()
            pendingCommit = nil
            submit()
        } else if pendingCommit == nil {
            pendingCommit = Task { @MainActor in
                try? await Task.sleep(nanoseconds: UInt64(remaining * 1_000_000_000))
                guard !Task.isCancelled else { return }
                pendingCommit = nil
                submit()
            }
        }
    }

    private func submit() {
        guard lastSubmitted != preview else { return }
        lastSubmitted = preview
        lastCommitAt = ProcessInfo.processInfo.systemUptime
        commit(preview)
    }

    private func armAwaiting(_ target: Double) {
        clearAwaiting()
        guard abs(latestValue - target) > 1e-6 else { return }
        awaitingValue = target
        awaitingUntil = ProcessInfo.processInfo.systemUptime + 0.35
        awaitingClearTask = Task { @MainActor in
            try? await Task.sleep(nanoseconds: 350_000_000)
            guard !Task.isCancelled, !editing, pendingCommit == nil, awaitingValue != nil else { return }
            clearAwaiting()
            preview = latestValue
            lastSubmitted = latestValue
        }
    }

    private func clearAwaiting() {
        awaitingClearTask?.cancel()
        awaitingClearTask = nil
        awaitingValue = nil
        awaitingUntil = -Double.infinity
    }

    private func edit(_ active: Bool) {
        editing = active
        if active {
            clearAwaiting()
        } else {
            pendingCommit?.cancel()
            pendingCommit = nil
            let target = preview
            if continuous {
                submit()
            } else {
                lastSubmitted = target
                lastCommitAt = ProcessInfo.processInfo.systemUptime
                commit(target)
            }
            armAwaiting(target)
        }
    }
}

#if os(macOS) || os(iOS)
struct BernControlledColorPicker: View {
    let value: Double
    let label: String
    let labelHidden: Bool
    var width: CGFloat? = nil
    var height: CGFloat? = nil
    var corner: CGFloat? = nil
    let commit: (Double) -> Void

    private static func clampRgb(_ raw: Double) -> Int {
        guard raw.isFinite else { return 0xffffff }
        return min(max(Int(raw.rounded()), 0), 0xffffff)
    }

    private static func toRgb(_ color: Color) -> Int {
        #if os(macOS)
        let native = NSColor(color).usingColorSpace(.sRGB) ?? NSColor.white
        let r = native.redComponent
        let g = native.greenComponent
        let b = native.blueComponent
        #else
        var r: CGFloat = 1, g: CGFloat = 1, b: CGFloat = 1, a: CGFloat = 1
        UIColor(color).getRed(&r, green: &g, blue: &b, alpha: &a)
        #endif
        let byte = { (v: CGFloat) in min(max(Int((v * 255.0).rounded()), 0), 255) }
        return (byte(r) << 16) | (byte(g) << 8) | byte(b)
    }

    private var colorBinding: Binding<Color> {
        Binding(
            get: {
                let rgb = Self.clampRgb(value)
                let r = Double((rgb >> 16) & 0xff) / 255.0
                let g = Double((rgb >> 8) & 0xff) / 255.0
                let b = Double(rgb & 0xff) / 255.0
                return Color(.sRGB, red: r, green: g, blue: b, opacity: 1.0)
            },
            set: { next in
                let rgb = Self.toRgb(next)
                if rgb != Self.clampRgb(value) {
                    commit(Double(rgb))
                }
            }
        )
    }

    @ViewBuilder
    var body: some View {
        let base = SwiftUI.ColorPicker(label, selection: colorBinding, supportsOpacity: false)
            .modifier(BernSliderLabelHidden(hidden: labelHidden))
        if width != nil || height != nil || corner != nil {
            let sized = base.frame(width: width, height: height)
            if let corner {
                sized.clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
            } else {
                sized
            }
        } else {
            base
        }
    }
}
#endif

struct BernMarquee<Content: View>: View {
    let duration: Double
    let phase: Double
    let paused: Bool
    let opacity: Double
    var mode: BernMarqueeMode = .ticker
    var align: BernMarqueeAlign = .leading
    var resetKey: String = ""
    @ViewBuilder var content: () -> Content
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @Environment(\.bernReduceMotion) private var reduceMotion
    @State private var start = Date()
    @State private var elapsed = 0.0
    @State private var containerWidth: CGFloat = 0
    @State private var textWidth: CGFloat = 240
    @State private var contentSize: CGSize = .zero
    @State private var isVisible = true

    private func overflowOffset(time: Double, overflow: CGFloat) -> CGFloat {
        let d = max(1.0, duration)
        let hold = min(1.2, max(0.45, d * 0.16))
        let budget = max(0.6, d - 2.0 * hold)
        let travel = max(0.5, min(budget, Double(overflow) / 28.0))
        let cycle = 2.0 * hold + 2.0 * travel
        var pos = time.truncatingRemainder(dividingBy: cycle)
        if pos < 0 { pos += cycle }
        let u: Double
        if pos < hold {
            u = 0.0
        } else if pos < hold + travel {
            u = (pos - hold) / travel
        } else if pos < 2.0 * hold + travel {
            u = 1.0
        } else {
            u = 1.0 - (pos - 2.0 * hold - travel) / travel
        }
        let eased = u * u * (3.0 - 2.0 * u)
        return CGFloat(-Double(overflow) * eased)
    }

    var body: some View {
        let reduced = reduceMotion || systemReduceMotion
        if mode == .overflow {
            let measuredWidth = contentSize.width
            let textHeight = contentSize.height
            let overflow = measuredWidth - containerWidth
            let overflows = containerWidth > 1 && overflow > 1
            let stopClock = paused || reduced || !isVisible || !overflows
            let slack = max(0, containerWidth - measuredWidth)
            let staticX: CGFloat = {
                switch align {
                case .leading: return 0
                case .center: return slack * 0.5
                case .trailing: return slack
                }
            }()
            let measured = content()
                .fixedSize()
                .onGeometryChange(for: CGSize.self) { $0.size } action: { size in
                    if abs(contentSize.width - size.width) > 0.5 || abs(contentSize.height - size.height) > 0.5 {
                        contentSize = size
                    }
                }
            Color.clear
                .frame(height: max(1, textHeight + 4))
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                    if abs(containerWidth - width) > 0.5 {
                        containerWidth = width
                    }
                }
                .overlay(alignment: .leading) {
                    if !overflows {
                        measured
                            .offset(x: staticX)
                    } else if reduced {
                        measured
                    } else {
                        SwiftUI.TimelineView(.animation(paused: stopClock)) { clock in
                            let time = elapsed + (paused ? 0 : clock.date.timeIntervalSince(start))
                            measured
                                .offset(x: overflowOffset(time: time, overflow: overflow))
                        }
                    }
                }
                .opacity(min(1, max(0, opacity)))
                .clipped()
                .onAppear { isVisible = true }
                .onDisappear { isVisible = false }
                .onChange(of: paused) { _, nowPaused in
                    if nowPaused {
                        if overflows { elapsed += Date().timeIntervalSince(start) }
                    } else {
                        start = Date()
                    }
                }
                .onChange(of: resetKey) { _, _ in
                    elapsed = 0
                    start = Date()
                }
                .onChange(of: overflows) { _, _ in
                    elapsed = 0
                    start = Date()
                }
        } else {
            let stopClock = paused || reduced || !isVisible || containerWidth <= 0
            // Measure width via `.onGeometryChange` and composite the shadow once
            // outside the 120Hz `TimelineView` loop so each animation tick only
            // computes a single horizontal translation.
            let measured = content()
                .fixedSize()
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                    if width > 0, abs(textWidth - width) > 0.5 {
                        textWidth = width
                    }
                }
                .shadow(color: .black, radius: 1, y: 1)
                .compositingGroup()
            Color.clear
                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                    if abs(containerWidth - width) > 0.5 {
                        containerWidth = width
                    }
                }
                .overlay(alignment: .topLeading) {
                    if reduced {
                        measured
                            .offset(x: containerWidth * 0.28)
                    } else {
                        SwiftUI.TimelineView(.animation(paused: stopClock)) { clock in
                            let time = elapsed + (paused ? 0 : clock.date.timeIntervalSince(start))
                            let progress = (phase + time / max(1, duration)).truncatingRemainder(dividingBy: 1)
                            measured
                                .offset(x: containerWidth - (containerWidth + textWidth) * progress)
                        }
                    }
                }
                .opacity(min(1, max(0, opacity)))
                .clipped()
                .onAppear { isVisible = true }
                .onDisappear { isVisible = false }
                .onChange(of: paused) { _, nowPaused in
                    if nowPaused { elapsed += Date().timeIntervalSince(start) }
                    else { start = Date() }
                }
                .onChange(of: resetKey) { _, _ in
                    elapsed = 0
                    start = Date()
                }
        }
    }
}

enum BernMarqueeMode {
    case ticker
    case overflow
}

enum BernMarqueeAlign {
    case leading
    case center
    case trailing
}

// MARK: - Masonry and inline Markdown

/// A `Grid` with `masonry`: as many columns as fit at `minimum` wide, each
/// item as tall as it is, under the column that ends highest so far, the
/// leftmost of those that tie. Caches computed geometry across `sizeThatFits`
/// and `placeSubviews` passes for the same width and subview set.
struct BernMasonry: Layout {
    let minimum: CGFloat
    let gap: CGFloat
    let rowGap: CGFloat

    struct Cache {
        var width: CGFloat = -1
        var columnWidth: CGFloat = 0
        var totalHeight: CGFloat = 0
        var origins: [CGPoint] = []
        var itemHeights: [CGFloat] = []
        var count: Int = 0
        var valid: Bool = false
    }

    func makeCache(subviews: Subviews) -> Cache {
        Cache()
    }

    func updateCache(_ cache: inout Cache, subviews: Subviews) {
        cache.valid = false
    }

    private func columns(_ width: CGFloat) -> (count: Int, width: CGFloat) {
        let count = max(1, Int((width + gap) / max(1, minimum + gap)))
        return (count, max(0, (width - gap * CGFloat(count - 1)) / CGFloat(count)))
    }

    private func ensureArranged(_ width: CGFloat, _ subviews: Subviews, cache: inout Cache) {
        if cache.valid && abs(cache.width - width) < 0.25 && cache.count == subviews.count {
            return
        }
        let (colCount, colWidth) = columns(width)
        var ends = Array(repeating: CGFloat(0), count: colCount)
        var filled = Array(repeating: false, count: colCount)
        var origins: [CGPoint] = []
        var heights: [CGFloat] = []
        origins.reserveCapacity(subviews.count)
        heights.reserveCapacity(subviews.count)
        let proposal = ProposedViewSize(width: colWidth, height: nil)
        for subview in subviews {
            let height = subview.sizeThatFits(proposal).height
            var minIndex = 0
            var minEnd = ends[0]
            if colCount > 1 {
                for index in 1..<colCount where ends[index] < minEnd {
                    minEnd = ends[index]
                    minIndex = index
                }
            }
            let top = filled[minIndex] ? ends[minIndex] + rowGap : 0
            origins.append(CGPoint(x: CGFloat(minIndex) * (colWidth + gap), y: top))
            heights.append(height)
            ends[minIndex] = top + height
            filled[minIndex] = true
        }
        cache.width = width
        cache.columnWidth = colWidth
        cache.totalHeight = ends.max() ?? 0
        cache.origins = origins
        cache.itemHeights = heights
        cache.count = subviews.count
        cache.valid = true
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        let width = proposal.width.flatMap { $0.isFinite ? $0 : nil } ?? minimum
        ensureArranged(width, subviews, cache: &cache)
        return CGSize(width: width, height: cache.totalHeight)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        ensureArranged(bounds.width, subviews, cache: &cache)
        let fallbackProposal = ProposedViewSize(width: cache.columnWidth, height: nil)
        for (index, subview) in subviews.enumerated() {
            guard index < cache.origins.count else { break }
            let origin = cache.origins[index]
            let proposal = index < cache.itemHeights.count
                ? ProposedViewSize(width: cache.columnWidth, height: cache.itemHeights[index])
                : fallbackProposal
            subview.place(
                at: CGPoint(x: bounds.minX + origin.x, y: bounds.minY + origin.y),
                anchor: .topLeading,
                proposal: proposal)
        }
    }
}

/// A `Text` with `lit`: as far as `lit` as it is, the rest faded; all of it
/// below zero. Where text renderers exist, `bernLitting` does this and goes
/// into a character from its left; before them a character comes up whole.
/// `lit` is read only then: it changes many times a second, and whatever
/// reads it is drawn again each time.
@MainActor
func bernLit(_ text: String, _ lit: @autoclosure () -> Double) -> SwiftUI.Text {
    if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, *) { return SwiftUI.Text(verbatim: text) }
    let lit = lit()
    let scalars = text.unicodeScalars
    guard lit >= 0 else { return SwiftUI.Text(verbatim: text) }
    let at = scalars.index(scalars.startIndex, offsetBy: Int(lit), limitedBy: scalars.endIndex) ?? scalars.endIndex
    guard at < scalars.endIndex else { return SwiftUI.Text(verbatim: String(scalars[..<at])) }
    let next = scalars.index(after: at)
    var out = AttributedString(String(scalars[..<at]))
    var now = AttributedString(String(scalars[at..<next]))
    now.foregroundColor = SwiftUI.Color.primary.opacity(0.4 + 0.6 * (lit - lit.rounded(.down)))
    var rest = AttributedString(String(scalars[next...]))
    rest.foregroundColor = SwiftUI.Color.primary.opacity(0.4)
    out.append(now)
    out.append(rest)
    return SwiftUI.Text(out)
}

/// A `Text` with `markdown`: its inline Markdown as the system styles it,
/// links opening as the platform opens them; the words as they are where
/// they do not parse.
func bernMarkdown(_ source: String) -> AttributedString {
    let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
    return (try? AttributedString(markdown: source, options: options)) ?? AttributedString(source)
}


// MARK: - Fields showing engine state

/// A text field showing engine state (`TextInput(current:)`): each edit
/// goes to `commit`; while the field has the focus the user's text stays
/// whatever the engine shows, and the engine's text comes back when the
/// focus leaves.
struct BernHeldText<Field: View>: View {
    let value: String
    let commit: @MainActor (String) -> Void
    var autoFocus: Bool = false
    let field: (SwiftUI.Binding<String>) -> Field
    @State private var text: String
    @State private var didAutoFocus = false
    @FocusState private var focused: Bool

    init(value: String, commit: @escaping @MainActor (String) -> Void, autoFocus: Bool = false,
         @ViewBuilder field: @escaping (SwiftUI.Binding<String>) -> Field) {
        self.value = value
        self.commit = commit
        self.autoFocus = autoFocus
        self.field = field
        _text = State(initialValue: value)
    }

    var body: some View {
        field($text)
            .focused($focused)
            .onAppear {
                guard autoFocus, !didAutoFocus else { return }
                didAutoFocus = true
                DispatchQueue.main.async { focused = true }
            }
            .onChange(of: text) { _, edited in
                if edited != value { commit(edited) }
            }
            .onChange(of: value) { _, shown in
                if !focused && text != shown { text = shown }
            }
            .onChange(of: focused) { _, now in
                if !now && text != value { text = value }
            }
    }
}

// MARK: - Tables

/// A row of a `Table`: its item and the key the selection holds.
struct BernTableRow<Value, Key: Hashable>: Identifiable {
    let id: Key
    let value: Value
}

/// The sort order a `Table` shows: which column, which way. It compares
/// nothing, since the engine orders the rows; a click on a heading changes
/// it, which the table turns into that column's action.
struct BernColumnOrder<Row>: SortComparator {
    var column: Int
    var order: SortOrder = .forward

    func compare(_ lhs: Row, _ rhs: Row) -> ComparisonResult { .orderedSame }

    static func == (lhs: Self, rhs: Self) -> Bool { lhs.column == rhs.column && lhs.order == rhs.order }

    func hash(into hasher: inout Hasher) {
        hasher.combine(column)
        hasher.combine(order == .forward)
    }
}

/// The keys of `rows` that `chosen` holds, in the rows' order: what a
/// table's selection writes to its draft.
func bernChosen<Key: Hashable>(_ chosen: Set<Key>, in rows: [Key]) -> [Key] {
    rows.filter { chosen.contains($0) }
}

// MARK: - Development timing

/// Development aid, off unless `BERN_TIMING` is set: prints to standard
/// error, in milliseconds of system uptime (the clock other tools on the
/// machine read too), each mouse click and key the app receives, each
/// draft write, engine command and state the engine sends, and each turn
/// of the main run loop that kept it busy more than 4 ms, so a slow
/// interaction splits into waiting and work.
@MainActor
enum BernTiming {
    static let on = ProcessInfo.processInfo.environment["BERN_TIMING"] != nil
    private static var installed = false
    private static var turnStart = 0.0
    private static var observer: CFRunLoopObserver?

    static func now() -> Double { Double(DispatchTime.now().uptimeNanoseconds) / 1e6 }

    static func note(_ text: @autoclosure () -> String) {
        guard on else { return }
        FileHandle.standardError.write(Data(String(format: "bern-timing %.1f %@\n", now(), text()).utf8))
    }

    static func install() {
        guard on, !installed else { return }
        installed = true
        #if os(macOS)
        NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp, .keyDown]) { event in
            note("event \(event.type == .leftMouseDown ? "down" : event.type == .leftMouseUp ? "up" : "key")")
            return event
        }
        #endif
        let activities: CFRunLoopActivity = [.afterWaiting, .beforeWaiting]
        observer = CFRunLoopObserverCreateWithHandler(nil, activities.rawValue, true, 0) { _, activity in
            MainActor.assumeIsolated {
                if activity == .afterWaiting {
                    turnStart = now()
                } else if turnStart > 0 {
                    let took = now() - turnStart
                    if took > 4 { note(String(format: "busy %.1f", took)) }
                    turnStart = 0
                }
            }
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
    }
}

// MARK: - Application icons

/// Registry of application `.svg` icons outlined in a 20×20 coordinate square.
@MainActor
enum BernAppIcons {
    private static var lookup: ((String) -> SwiftUI.Path?)?
    #if os(macOS)
    private static var cache: [String: NSImage] = [:]
    #elseif os(iOS)
    private static var cache: [String: UIImage] = [:]
    #else
    private static var cache: [String: CGImage] = [:]
    #endif

    static func install(_ provider: @escaping (String) -> SwiftUI.Path?) {
        lookup = provider
        cache.removeAll()
    }

    static func path(_ name: String) -> SwiftUI.Path? {
        lookup?(name)
    }

    static func systemName(_ name: String) -> String {
        switch name {
        case "line.2.horizontal": return "equal"
        default: return name
        }
    }

    #if os(macOS)
    /// Renders an outlined 20×20 application icon as a template `NSImage`.
    static func nsTemplateImage(_ name: String, side: CGFloat) -> NSImage? {
        guard let path = lookup?(name), side > 0 else { return nil }
        let key = "\(name)|\(Int((side * 10).rounded()))"
        if let cached = cache[key] {
            return cached
        }
        let cgPath = path.cgPath
        let image = NSImage(size: NSSize(width: side, height: side), flipped: true) { _ in
            guard let ctx = NSGraphicsContext.current?.cgContext else { return false }
            let factor = side / 20.0
            ctx.saveGState()
            ctx.scaleBy(x: factor, y: factor)
            ctx.addPath(cgPath)
            ctx.setFillColor(CGColor(gray: 0, alpha: 1))
            ctx.fillPath(using: .winding)
            ctx.restoreGState()
            return true
        }
        image.isTemplate = true
        cache[key] = image
        return image
    }
    #endif

    /// Renders an outlined 20×20 application icon into a native template image
    /// so SwiftUI buttons (including iOS 26 Liquid Glass), menus, and toolbars
    /// tint it identically to SF Symbols.
    static func templateImage(_ name: String, side: CGFloat, scale: CGFloat) -> SwiftUI.Image? {
        guard let path = lookup?(name), side > 0 else { return nil }
        let safeScale = max(1, scale)
        #if os(macOS)
        let _ = (path, safeScale)
        guard let image = nsTemplateImage(name, side: side) else { return nil }
        return SwiftUI.Image(nsImage: image).renderingMode(.template)
        #elseif os(iOS)
        let key = "\(name)|\(Int((side * 10).rounded()))|\(Int((safeScale * 10).rounded()))"
        if let cached = cache[key] {
            return SwiftUI.Image(uiImage: cached).renderingMode(.template)
        }
        let format = UIGraphicsImageRendererFormat()
        format.opaque = false
        format.scale = safeScale
        let cgPath = path.cgPath
        let rendered = UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).image { rendererCtx in
            let ctx = rendererCtx.cgContext
            let factor = side / 20.0
            ctx.scaleBy(x: factor, y: factor)
            ctx.addPath(cgPath)
            ctx.setFillColor(UIColor.black.cgColor)
            ctx.fillPath(using: .winding)
        }.withRenderingMode(.alwaysTemplate)
        cache[key] = rendered
        return SwiftUI.Image(uiImage: rendered).renderingMode(.template)
        #else
        let pixels = max(1, Int((side * safeScale).rounded()))
        let key = "\(name)|\(pixels)"
        if let cached = cache[key] {
            return SwiftUI.Image(decorative: cached, scale: safeScale).renderingMode(.template)
        }
        let colorSpace = CGColorSpaceCreateDeviceRGB()
        guard let ctx = CGContext(
            data: nil,
            width: pixels,
            height: pixels,
            bitsPerComponent: 8,
            bytesPerRow: 0,
            space: colorSpace,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
        ) else {
            return nil
        }
        let factor = CGFloat(pixels) / 20.0
        ctx.translateBy(x: 0, y: CGFloat(pixels))
        ctx.scaleBy(x: factor, y: -factor)
        ctx.addPath(path.cgPath)
        ctx.setFillColor(CGColor(gray: 0, alpha: 1))
        ctx.fillPath(using: .winding)
        guard let cgImage = ctx.makeImage() else { return nil }
        cache[key] = cgImage
        return SwiftUI.Image(decorative: cgImage, scale: safeScale).renderingMode(.template)
        #endif
    }
}

struct BernVectorIconShape: Shape {
    let source: SwiftUI.Path

    func path(in rect: CGRect) -> SwiftUI.Path {
        let side = min(rect.width, rect.height)
        guard side > 0 else { return SwiftUI.Path() }
        let scale = side / 20.0
        let dx = rect.minX + (rect.width - side) * 0.5
        let dy = rect.minY + (rect.height - side) * 0.5
        var transform = CGAffineTransform(translationX: dx, y: dy)
        transform = transform.scaledBy(x: scale, y: scale)
        return source.applying(transform)
    }
}

/// Renders either an outlined application `.svg` icon or a system SF Symbol.
struct BernIcon: View {
    let name: String
    var size: CGFloat? = nil
    @Environment(\.displayScale) private var displayScale

    var body: some View {
        if let path = BernAppIcons.path(name) {
            let side = size ?? 16
            if let image = BernAppIcons.templateImage(name, side: side, scale: displayScale) {
                image
                    .frame(width: side, height: side)
            } else {
                BernVectorIconShape(source: path)
                    .fill(style: FillStyle(eoFill: false))
                    .frame(width: side, height: side)
            }
        } else if let size {
            SwiftUI.Image(systemName: BernAppIcons.systemName(name))
                .font(.system(size: size))
        } else {
            SwiftUI.Image(systemName: BernAppIcons.systemName(name))
        }
    }
}

/// A title + icon label that accepts both application `.svg` icons and SF Symbols.
struct BernIconLabel: View {
    let title: String
    let icon: String
    var bold: Bool = false
    var iconFontSize: CGFloat? = nil
    var iconStyle: String? = nil
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize

    var body: some View {
        let customIconSide: CGFloat? = {
            guard BernAppIcons.path(icon) != nil else { return nil }
            if let iconFontSize {
                return max(1, iconFontSize * 1.15)
            }
            if let iconStyle {
                let _ = dynamicTypeSize
                return max(1, BernFontModifier.defaultPointSize(for: iconStyle) * 1.15)
            }
            return nil
        }()
        SwiftUI.Label {
            SwiftUI.Text(verbatim: title)
                .fontWeight(bold ? .bold : nil)
        } icon: {
            BernIcon(name: icon, size: customIconSide)
        }
    }
}

/// Decorations share the symbol's own bounds; neither changes button layout.
struct BernIconGlyph: View {
    let name: String
    let progress: Double?
    let badge: String?
    let badgeVisible: Bool
    @Environment(\.bernAccent) private var accent

    private var fraction: Double {
        guard let progress, progress.isFinite else { return 0 }
        return min(1, max(0, progress))
    }

    var body: some View {
        BernIcon(name: name)
            .symbolRenderingMode(.monochrome)
            .overlay {
                GeometryReader { geometry in
                    BernIcon(name: name)
                        .symbolRenderingMode(.monochrome)
                        .foregroundStyle(accent ?? Color.accentColor)
                        .frame(width: geometry.size.width, height: geometry.size.height)
                        .mask(alignment: .top) {
                            Rectangle().frame(height: geometry.size.height * fraction)
                        }
                }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
            .overlay(alignment: .bottomTrailing) {
                if let badge, badgeVisible {
                    GeometryReader { geometry in
                        let side = min(geometry.size.width, geometry.size.height)
                        BernIcon(name: badge, size: side * 0.4)
                            .foregroundStyle(accent ?? Color.accentColor)
                            .frame(width: side * 0.4, height: side * 0.4)
                            .padding(side * 0.06)
                            .background(BernColor.role("surface.canvas").color, in: Circle())
                            .position(x: geometry.size.width * 0.85, y: geometry.size.height * 0.85)
                    }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
                }
            }
    }
}
