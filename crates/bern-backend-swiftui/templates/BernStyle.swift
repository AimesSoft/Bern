// Bern SwiftUI runtime: style overrides. Generated build input; do not edit.
//
// Controls keep their platform look unless the application's `style!`
// says otherwise. The generated `BernStyles` describes each rule as a
// `BernStyle`: a look at rest, a look per state (hover, pressed, selected,
// disabled) and the springs that move between them. Colors are semantic
// roles mapped to the system's colors, or explicit pairs for light and
// dark. When the system asks for reduced motion, transforms stay still and
// colors change with a short fade.

import SwiftUI
import CoreText
#if os(macOS)
import AppKit
#else
import UIKit
#if os(iOS)
import UIKit.UIGestureRecognizerSubclass
#endif
#endif

// MARK: - Pointer, keyboard and focus

/// A keyboard shortcut. tvOS and watchOS have none: the generated code gives
/// controls none there, and on tvOS the Siri Remote's buttons stand for the
/// keys they have (`bernRemoteShortcut`).
#if os(tvOS) || os(watchOS)
typealias BernKeyboardShortcut = Never
#else
typealias BernKeyboardShortcut = KeyboardShortcut
#endif

/// Shortcuts in Bern's form, `cmd+shift+k`: those that follow state, read
/// as the application runs, how Apple's systems write them, and what a
/// key pressed for a `ShortcutInput` is. A text that is empty or no
/// shortcut is none.
@MainActor
enum BernShortcuts {
    private static let modifierOrder = ["cmd", "ctrl", "alt", "shift"]
    private static let named = [
        "space", "escape", "return", "tab", "delete", "up", "down", "left", "right", "home", "end",
        "pageup", "pagedown",
    ]

    /// The text as Bern writes it: modifiers in order, the key in lower
    /// case; "" for an empty text, nil for one that is no shortcut.
    static func normalized(_ text: String) -> String? {
        let parts = text.split(separator: "+", omittingEmptySubsequences: false)
            .map { $0.trimmingCharacters(in: .whitespaces).lowercased() }
        if parts == [""] { return "" }
        guard let key = parts.last else { return nil }
        let modifiers = parts.dropLast()
        guard modifiers.allSatisfy(modifierOrder.contains), Set(modifiers).count == modifiers.count else { return nil }
        let printable = key.count == 1 && key.unicodeScalars.allSatisfy { $0.isASCII && $0.value > 32 && $0.value < 127 }
        guard printable || named.contains(key) else { return nil }
        return (modifierOrder.filter(modifiers.contains) + [key]).joined(separator: "+")
    }

    /// The modifiers and the key of a shortcut.
    private static func parts(_ text: String) -> (key: String, modifiers: [String])? {
        guard let normal = normalized(text), !normal.isEmpty else { return nil }
        var parts = normal.split(separator: "+").map(String.init)
        let key = parts.removeLast()
        return (key, parts)
    }

    #if !os(tvOS) && !os(watchOS)
    /// The keyboard shortcut a text stands for.
    static func keyboard(_ text: String) -> KeyboardShortcut? {
        guard let (key, modifiers) = parts(text) else { return nil }
        let equivalent: KeyEquivalent
        switch key {
        case "space": equivalent = .space
        case "escape": equivalent = .escape
        case "return": equivalent = .return
        case "tab": equivalent = .tab
        case "delete": equivalent = .delete
        case "up": equivalent = .upArrow
        case "down": equivalent = .downArrow
        case "left": equivalent = .leftArrow
        case "right": equivalent = .rightArrow
        case "home": equivalent = .home
        case "end": equivalent = .end
        case "pageup": equivalent = .pageUp
        case "pagedown": equivalent = .pageDown
        default: equivalent = KeyEquivalent(Character(key))
        }
        var flags: EventModifiers = []
        if modifiers.contains("cmd") { flags.insert(.command) }
        if modifiers.contains("ctrl") { flags.insert(.control) }
        if modifiers.contains("alt") { flags.insert(.option) }
        if modifiers.contains("shift") { flags.insert(.shift) }
        return KeyboardShortcut(equivalent, modifiers: flags)
    }

    /// How a keyboard shortcut reads, as `display` writes its text.
    static func display(_ shortcut: KeyboardShortcut) -> String {
        var parts: [String] = []
        if shortcut.modifiers.contains(.command) { parts.append("cmd") }
        if shortcut.modifiers.contains(.control) { parts.append("ctrl") }
        if shortcut.modifiers.contains(.option) { parts.append("alt") }
        if shortcut.modifiers.contains(.shift) { parts.append("shift") }
        let keys: [(KeyEquivalent, String)] = [
            (.space, "space"), (.escape, "escape"), (.return, "return"), (.tab, "tab"), (.delete, "delete"),
            (.upArrow, "up"), (.downArrow, "down"), (.leftArrow, "left"), (.rightArrow, "right"),
            (.home, "home"), (.end, "end"), (.pageUp, "pageup"), (.pageDown, "pagedown"),
        ]
        let key = keys.first { $0.0 == shortcut.key }?.1 ?? String(shortcut.key.character).lowercased()
        return display((parts + [key]).joined(separator: "+"))
    }
    #endif

    #if os(iOS)
    /// Converts a SwiftUI `KeyboardShortcut` into UIKit `UIKeyCommand` input
    /// and modifier flags for native `UIMenuBuilder` menu items.
    /// Uses `==` lookup rather than `switch` so the `swiftui-16` frontend
    /// (where `KeyEquivalent: Equatable` is iOS 17+) compiles cleanly.
    static func uiKeyCommand(_ shortcut: KeyboardShortcut) -> (input: String, modifiers: UIKeyModifierFlags)? {
        let keys: [(KeyEquivalent, String)] = [
            (.space, " "), (.escape, UIKeyCommand.inputEscape), (.return, "\r"),
            (.tab, "\t"), (.delete, "\u{8}"),
            (.upArrow, UIKeyCommand.inputUpArrow), (.downArrow, UIKeyCommand.inputDownArrow),
            (.leftArrow, UIKeyCommand.inputLeftArrow), (.rightArrow, UIKeyCommand.inputRightArrow),
            (.home, UIKeyCommand.inputHome), (.end, UIKeyCommand.inputEnd),
            (.pageUp, UIKeyCommand.inputPageUp), (.pageDown, UIKeyCommand.inputPageDown),
        ]
        let input: String
        if let mapped = keys.first(where: { $0.0 == shortcut.key })?.1 {
            input = mapped
        } else {
            let ch = String(shortcut.key.character)
            guard !ch.isEmpty else { return nil }
            input = ch
        }
        var flags: UIKeyModifierFlags = []
        if shortcut.modifiers.contains(.command) { flags.insert(.command) }
        if shortcut.modifiers.contains(.control) { flags.insert(.control) }
        if shortcut.modifiers.contains(.option) { flags.insert(.alternate) }
        if shortcut.modifiers.contains(.shift) { flags.insert(.shift) }
        return (input, flags)
    }
    #endif

    #if os(tvOS)
    /// The Siri Remote's button for a text: Back for `escape`, Play/Pause
    /// for `space`, the clickpad's edges for the arrows; none for others.
    static func remote(_ text: String) -> BernRemoteKey? {
        switch normalized(text) {
        case "escape": return .back
        case "space": return .playPause
        case "left": return .left
        case "right": return .right
        case "up": return .up
        case "down": return .down
        default: return nil
        }
    }
    #endif

    /// How Apple's systems write a shortcut: ⌃⌥⇧⌘ and the key, letters in
    /// capitals and named keys as their symbols; "" for none.
    static func display(_ text: String) -> String {
        guard let (key, modifiers) = parts(text) else { return "" }
        var out = ""
        if modifiers.contains("ctrl") { out += "⌃" }
        if modifiers.contains("alt") { out += "⌥" }
        if modifiers.contains("shift") { out += "⇧" }
        if modifiers.contains("cmd") { out += "⌘" }
        let symbols = [
            "escape": "⎋", "return": "↩", "tab": "⇥", "delete": "⌫", "up": "↑", "down": "↓",
            "left": "←", "right": "→", "home": "↖", "end": "↘", "pageup": "⇞", "pagedown": "⇟",
        ]
        if key == "space" { return out + BernText.string("bern.shortcut.space") }
        return out + (symbols[key] ?? key.uppercased())
    }

    /// The modifiers held, in Bern's order, for a key pressed.
    static func modifiers(command: Bool, control: Bool, option: Bool, shift: Bool) -> [String] {
        var parts: [String] = []
        if command { parts.append("cmd") }
        if control { parts.append("ctrl") }
        if option { parts.append("alt") }
        if shift { parts.append("shift") }
        return parts
    }

    #if os(macOS)
    /// Tokens of `ShortcutInput`s currently waiting for a key.
    @MainActor private static var recordingTokens: Set<UUID> = []
    @MainActor static var isRecording: Bool { !recordingTokens.isEmpty }
    @MainActor static func beginRecording(_ token: UUID) {
        let wasEmpty = recordingTokens.isEmpty
        recordingTokens.insert(token)
        if wasEmpty { bern_global_shortcut_set_suspended(1) }
    }
    @MainActor static func endRecording(_ token: UUID) {
        let had = recordingTokens.remove(token) != nil
        if had && recordingTokens.isEmpty { bern_global_shortcut_set_suspended(0) }
    }

    /// AppKit's key codes of the keys Bern names.
    static let macKeyCodes: [UInt16: String] = [
        53: "escape", 49: "space", 36: "return", 76: "return", 48: "tab", 51: "delete", 117: "delete",
        123: "left", 124: "right", 125: "down", 126: "up", 115: "home", 119: "end",
        116: "pageup", 121: "pagedown",
    ]

    /// Whether a macOS key-down event presses `shortcut`.
    static func matches(event: NSEvent, shortcut: KeyboardShortcut) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        let held = modifiers(
            command: flags.contains(.command), control: flags.contains(.control),
            option: flags.contains(.option), shift: flags.contains(.shift))
        guard let key = macKeyCodes[event.keyCode]
                ?? event.characters(byApplyingModifiers: [])?.lowercased(),
              let pressed = normalized((held + [key]).joined(separator: "+")),
              !pressed.isEmpty,
              let candidate = keyboard(pressed)
        else { return false }
        return candidate.key == shortcut.key && candidate.modifiers == shortcut.modifiers
    }
    #endif
}

extension View {
    /// Follows the pointer over the view. A television has no pointer:
    /// there the focus is what stands over a control
    /// (`bernTelevisionFocus`).
    @ViewBuilder func bernHover(_ action: @escaping (Bool) -> Void) -> some View {
        #if os(tvOS) || os(watchOS)
        self
        #else
        onHover(perform: action)
        #endif
    }

    /// Follows a press anywhere on the view without taking part in its
    /// gestures. On tvOS presses reach only buttons, which report their
    /// own.
    @ViewBuilder func bernPressWatch(_ action: @escaping (Bool) -> Void) -> some View {
        #if os(tvOS)
        self
        #else
        simultaneousGesture(
            DragGesture(minimumDistance: 0)
                .onChanged { _ in action(true) }
                .onEnded { _ in action(false) })
        #endif
    }

    /// Content shown over the view from it: a popover, or on tvOS, which
    /// has none, a sheet over the screen, as tvOS shows such content.
    @ViewBuilder func bernPopover<Content: View>(
        isPresented: Binding<Bool>,
        placement: String? = nil,
        scheme: ColorScheme? = nil,
        background: BernColor? = nil,
        @ViewBuilder content: @escaping () -> Content
    ) -> some View {
        modifier(BernPopoverPresentation(
            requested: isPresented,
            placement: placement,
            scheme: scheme,
            background: background,
            panel: content
        ))
    }

    /// A toggle shown as a button that stays down while on: the platform's
    /// button toggle, or on tvOS, whose toggles are buttons already, its
    /// own toggle.
    @ViewBuilder func bernButtonToggle() -> some View {
        #if os(tvOS)
        self
        #else
        toggleStyle(.button)
        #endif
    }

    /// A list row without the separator below it; tvOS and watchOS lists have none.
    @ViewBuilder func bernListRowSeparatorHidden() -> some View {
        #if os(tvOS) || os(watchOS)
        self
        #else
        listRowSeparator(.hidden)
        #endif
    }

    /// A list or form whose own background gives way to what is behind
    /// it; on tvOS lists and forms have none of their own.
    @ViewBuilder func bernScrollContentBackgroundHidden() -> some View {
        #if os(tvOS)
        self
        #else
        scrollContentBackground(.hidden)
        #endif
    }

    /// A keyboard shortcut on a hidden button that runs `action`.
    @ViewBuilder func bernHiddenShortcut(_ shortcut: BernKeyboardShortcut?, action: @escaping () -> Void) -> some View {
        #if os(tvOS) || os(watchOS)
        self
        #else
        background {
            if let shortcut {
                Button(action: action) { EmptyView() }
                    .buttonStyle(.plain)
                    .keyboardShortcut(shortcut)
                    .opacity(0)
                    .frame(width: 0, height: 0)
                    .accessibilityHidden(true)
            }
        }
        #endif
    }
}

private struct BernPopoverAncestorsKey: EnvironmentKey {
    static let defaultValue: Set<UUID> = []
}

extension EnvironmentValues {
    var bernPopoverAncestors: Set<UUID> {
        get { self[BernPopoverAncestorsKey.self] }
        set { self[BernPopoverAncestorsKey.self] = newValue }
    }
}

/// Keep the old binding and the platform presentation in agreement when
/// a command in one popover opens another (quick settings → full settings),
/// while allowing nested popovers to keep their ancestor popovers open.
private struct BernPopoverPresentation<Panel: View>: ViewModifier {
    @Binding var requested: Bool
    var placement: String? = nil
    var scheme: ColorScheme? = nil
    var background: BernColor? = nil
    @ViewBuilder let panel: () -> Panel
    @Environment(BernWindowContext.self) private var window
    @Environment(\.bernPopoverAncestors) private var popoverAncestors
    #if os(macOS)
    @Environment(\.self) private var environment
    @Environment(\.colorScheme) private var colorScheme
    #endif
    @State private var id = UUID()
    #if !os(macOS)
    @State private var presented = false
    #endif

    func body(content: Content) -> some View {
        #if os(macOS)
        presentation(content)
            .onDisappear {
                if requested { requested = false }
                release()
            }
        #else
        presentation(content)
            .onChange(of: requested, initial: true) {
                if requested {
                    window.registerPopover(id: id, ancestors: popoverAncestors) {
                        presented = false
                        requested = false
                    }
                    presented = true
                } else {
                    presented = false
                    release()
                }
            }
            .onChange(of: presented) {
                if !presented {
                    if requested { requested = false }
                    release()
                }
            }
            .onDisappear {
                presented = false
                if requested { requested = false }
                release()
            }
        #endif
    }

    @ViewBuilder private func presentation(_ content: Content) -> some View {
        #if os(tvOS) || os(watchOS)
        content.sheet(isPresented: $presented) {
            panel().environment(\.bernPopoverAncestors, popoverAncestors.union([id]))
        }
        #elseif os(macOS)
        let effectiveDark = (scheme ?? colorScheme) == .dark
        content
            .background(
                BernAppKitPopoverAnchor(
                    requested: $requested,
                    placement: placement,
                    dark: effectiveDark,
                    background: background,
                    windowContext: window,
                    ownerId: id,
                    ancestors: popoverAncestors,
                    environment: environment,
                    panel: panel
                )
                .allowsHitTesting(false)
            )
            .background(
                BernPopoverOutsidePress(active: requested, isTop: { window.isTopPopover(id) }) {
                    if window.isTopPopover(id) || window.hasDescendantPopover(of: id) {
                        window.dismissPopover?()
                    } else if requested {
                        requested = false
                    }
                }
                .allowsHitTesting(false)
            )
        #else
        // iOS takes the arrow's edge as asked from iOS 18 on, where it
        // ignored it before: one asked of a button near the top of the
        // screen put the popover above it, off the screen. Without one the
        // system puts the popover where it fits, as it always did.
        if #available(iOS 18.0, *) {
            let edge: Edge? = switch placement {
            case "above": .bottom
            case "below": .top
            default: nil
            }
            content.popover(isPresented: $presented, attachmentAnchor: .rect(.bounds), arrowEdge: edge) {
                panel().environment(\.bernPopoverAncestors, popoverAncestors.union([id]))
            }
        } else {
            let edge: Edge = placement == "above" ? .bottom : .top
            content.popover(isPresented: $presented, attachmentAnchor: .rect(.bounds), arrowEdge: edge) {
                panel().environment(\.bernPopoverAncestors, popoverAncestors.union([id]))
            }
        }
        #endif
    }

    private func release() {
        window.releasePopover(id: id)
    }
}

// MARK: - Motion

/// A spring from `style!`: undamped period and damping ratio.
struct BernMotion: Equatable, Sendable {
    let period: Double
    let damping: Double

    var animation: Animation {
        .spring(response: period * bernMotionScale, dampingFraction: damping)
    }
}

/// An application may request reduced motion without overriding the
/// user's accessibility setting. Descendants honor either preference.
private struct BernReduceMotionKey: EnvironmentKey { static let defaultValue = false }
extension EnvironmentValues {
    var bernReduceMotion: Bool {
        get { self[BernReduceMotionKey.self] }
        set { self[BernReduceMotionKey.self] = newValue }
    }
}
@propertyWrapper
struct BernReducedMotion: DynamicProperty {
    @Environment(\.accessibilityReduceMotion) private var system
    @Environment(\.bernReduceMotion) private var application
    var wrappedValue: Bool { system || application }
}

/// Whether motion is reduced: by the system, or by `BERN_MOTION=reduce`
/// for repeatable screenshots.
let bernForcedReduceMotion = ProcessInfo.processInfo.environment["BERN_MOTION"] == "reduce"

/// How much slower springs and staggering run: ten times with
/// `BERN_MOTION=slow`, so motion can be checked frame by frame.
let bernMotionScale: Double = ProcessInfo.processInfo.environment["BERN_MOTION"] == "slow" ? 10 : 1

// MARK: - Colors

/// A semantic color role or an explicit pair for light and dark.
enum BernColor: Equatable, Sendable {
    case role(String)
    case fixed(light: UInt32, dark: UInt32)

    var color: Color {
        switch self {
        case .role(let role):
            if let custom = MainActor.assumeIsolated({ BernThemeState.shared.palette[role] }) { return custom.color }
            return Self.system(role)
        case .fixed(let light, let dark):
            return Self.dynamic(light: light, dark: dark)
        }
    }

    /// Text and icons drawn on this color: the paired role, or black or
    /// white, whichever reads better.
    var onTop: Color {
        switch self {
        case .role("accent"):
            return BernColor.role("on_accent").color
        case .role("selection.background"):
            return BernColor.role("selection.foreground").color
        case .role("selection.container"), .role("selection.container.hover"):
            return BernColor.role("selection.on_container").color
        case .role(let role) where role.hasPrefix("status."):
            return .white
        case .role:
            return BernColor.role("text.primary").color
        case .fixed(let light, let dark):
            return Self.dynamic(
                light: Self.luminance(light) > 0.4 ? 0x111114 : 0xFFFFFF,
                dark: Self.luminance(dark) > 0.4 ? 0x111114 : 0xFFFFFF)
        }
    }

    /// Resolves `onTop` with local accent/on-accent context when applicable.
    func onTop(accent: Color?, onAccent: Color?, scheme: ColorScheme) -> Color {
        switch self {
        case .role("accent"), .role("focus.indicator"):
            return Self.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
        default:
            return onTop
        }
    }

    /// Resolves this color with local tint and on-accent context when applicable.
    func resolved(accent: Color?, onAccent: Color?, scheme: ColorScheme) -> Color {
        switch self {
        case .role("accent"), .role("focus.indicator"):
            return accent ?? color
        case .role("on_accent"):
            return Self.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
        default:
            return color
        }
    }

    /// Resolves a semantic role used as a local control tint.
    static func tintColor(role: String, scheme: ColorScheme) -> Color {
        switch role {
        case "text.primary", "icon.primary":
            return scheme == .dark ? .white : Color(red: 0.067, green: 0.067, blue: 0.078)
        default:
            return BernColor.role(role).color
        }
    }

    /// Contrasting foreground for controls drawn on the active accent.
    static func onAccent(accent: Color?, onAccent: Color? = nil, scheme: ColorScheme) -> Color {
        if let onAccent {
            return onAccent
        }
        if let accent {
            return contrasting(accent, scheme: scheme)
        }
        return contrasting(MainActor.assumeIsolated { accentColor }, scheme: scheme)
    }

    private static func rgb(_ value: UInt32) -> (Double, Double, Double) {
        (Double((value >> 16) & 0xFF) / 255, Double((value >> 8) & 0xFF) / 255, Double(value & 0xFF) / 255)
    }

    /// Relative luminance of an sRGB color.
    private static func luminance(_ value: UInt32) -> Double {
        let (red, green, blue) = rgb(value)
        func linear(_ channel: Double) -> Double {
            channel <= 0.04045 ? channel / 12.92 : pow((channel + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    private static func dynamic(light: UInt32, dark: UInt32) -> Color {
        let (lr, lg, lb) = rgb(light)
        let (dr, dg, db) = rgb(dark)
        #if os(macOS)
        return Color(nsColor: NSColor(name: nil) { appearance in
            appearance.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua
                ? NSColor(srgbRed: dr, green: dg, blue: db, alpha: 1)
                : NSColor(srgbRed: lr, green: lg, blue: lb, alpha: 1)
        })
        #elseif os(watchOS)
        let _ = (lr, lg, lb)
        return Color(red: dr, green: dg, blue: db)
        #else
        return Color(uiColor: UIColor { traits in
            traits.userInterfaceStyle == .dark
                ? UIColor(red: dr, green: dg, blue: db, alpha: 1)
                : UIColor(red: lr, green: lg, blue: lb, alpha: 1)
        })
        #endif
    }

    /// Black or white, whichever contrasts more with `color` as the system
    /// resolves it in `scheme` (or the current appearance when `scheme` is nil).
    static func contrasting(_ color: Color, scheme: ColorScheme? = nil) -> Color {
        #if os(macOS)
        let resolve: () -> NSColor? = {
            NSColor(color).usingColorSpace(.sRGB)
        }
        let resolved: NSColor?
        if let scheme, let appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua) {
            var matched: NSColor?
            appearance.performAsCurrentDrawingAppearance {
                matched = resolve()
            }
            resolved = matched
        } else {
            resolved = resolve()
        }
        let red = min(max(Double(resolved?.redComponent ?? 0), 0), 1)
        let green = min(max(Double(resolved?.greenComponent ?? 0), 0), 1)
        let blue = min(max(Double(resolved?.blueComponent ?? 0), 0), 1)
        #elseif os(watchOS)
        let _ = scheme
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        UIColor(color).getRed(&r, green: &g, blue: &b, alpha: &a)
        let red = min(max(Double(r), 0), 1)
        let green = min(max(Double(g), 0), 1)
        let blue = min(max(Double(b), 0), 1)
        #else
        let uiColor: UIColor
        if let scheme {
            let traits = UITraitCollection(userInterfaceStyle: scheme == .dark ? .dark : .light)
            uiColor = UIColor(color).resolvedColor(with: traits)
        } else {
            uiColor = UIColor(color)
        }
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        uiColor.getRed(&r, green: &g, blue: &b, alpha: &a)
        let red = min(max(Double(r), 0), 1)
        let green = min(max(Double(g), 0), 1)
        let blue = min(max(Double(b), 0), 1)
        #endif
        let value = (UInt32((red * 255).rounded()) << 16) | (UInt32((green * 255).rounded()) << 8) | UInt32((blue * 255).rounded())
        return luminance(value) > 0.4 ? Color(red: 0.067, green: 0.067, blue: 0.078) : .white
    }

    /// The accent: the one the application chose, or the system's.
    @MainActor
    static var accentColor: Color {
        BernThemeState.shared.accent?.color ?? .accentColor
    }

    private static func system(_ role: String) -> Color {
        switch role {
        case "accent", "focus.indicator": return MainActor.assumeIsolated { accentColor }
        case "on_accent": return contrasting(MainActor.assumeIsolated { accentColor })
        case "text.primary", "icon.primary": return .primary
        case "text.secondary", "icon.secondary": return .secondary
        case "status.success": return .green
        case "status.warning": return .orange
        case "status.error": return .red
        case "fill.subtle", "disabled.surface": return Color.primary.opacity(0.06)
        case "fill.strong", "control.track": return Color.primary.opacity(0.12)
        case "control.thumb": return .white
        case "selection.container": return MainActor.assumeIsolated { accentColor }.opacity(0.22)
        case "selection.on_container": return .primary
        case "selection.container.hover": return MainActor.assumeIsolated { accentColor }.opacity(0.30)
        default: break
        }
        #if os(macOS)
        switch role {
        case "text.placeholder": return Color(nsColor: .placeholderTextColor)
        case "surface.canvas": return Color(nsColor: .windowBackgroundColor)
        case "surface.panel": return Color(nsColor: .controlBackgroundColor)
        case "surface.raised": return Color(nsColor: .textBackgroundColor)
        case "control.border": return Color(nsColor: .separatorColor)
        case "selection.background": return Color(nsColor: .selectedContentBackgroundColor)
        case "selection.foreground": return Color(nsColor: .alternateSelectedControlTextColor)
        case "disabled.foreground": return Color(nsColor: .disabledControlTextColor)
        default: return .primary
        }
        #elseif os(watchOS)
        switch role {
        case "text.placeholder": return Color.secondary.opacity(0.6)
        case "surface.canvas": return Color.black
        case "surface.panel": return Color(white: 0.14)
        case "surface.raised": return Color(white: 0.2)
        case "control.border": return Color.white.opacity(0.18)
        case "selection.background": return MainActor.assumeIsolated { accentColor }
        case "selection.foreground": return .white
        case "disabled.foreground": return Color.secondary.opacity(0.5)
        default: return .primary
        }
        #else
        switch role {
        case "text.placeholder": return Color(uiColor: .placeholderText)
        #if os(tvOS)
        // A television's surfaces are the screen and the system's
        // materials, which have no named colors.
        case "surface.canvas": return Color.clear
        case "surface.panel": return Color.primary.opacity(0.06)
        case "surface.raised": return Color.primary.opacity(0.1)
        #else
        case "surface.canvas": return Color(uiColor: .systemBackground)
        case "surface.panel": return Color(uiColor: .secondarySystemBackground)
        case "surface.raised": return Color(uiColor: .tertiarySystemBackground)
        #endif
        case "control.border": return Color(uiColor: .separator)
        case "selection.background": return MainActor.assumeIsolated { accentColor }
        case "selection.foreground": return .white
        case "disabled.foreground": return Color(uiColor: .tertiaryLabel)
        default: return .primary
        }
        #endif
    }
}

// MARK: - Styles

/// How a control looks in one state. Unset fields keep the look below it.
struct BernLook: Sendable {
    var background: BernColor?
    var foreground: BernColor?
    var border: BernColor?
    var borderWidth: Double = 1
    /// A selected item filled with this color.
    var fill: BernColor?
    /// A selected item marked by a bar on one edge.
    var indicator: BernColor?
    var indicatorEdge: Edge = .leading
    var indicatorWidth: Double = 3
    var scale: CGSize?
    var offset: CGSize?
    var opacity: Double?
    /// A shadow below the control, as if lifted.
    var shadow: BernShadow?
    /// The spring entering this state.
    var motion: BernMotion?
    /// `none`: this state shows nothing of its own.
    var nothing = false

    /// `other` laid over this look.
    func covered(by other: BernLook) -> BernLook {
        if other.nothing {
            return self
        }
        var look = self
        look.background = other.background ?? background
        look.foreground = other.foreground ?? foreground
        if other.border != nil {
            look.border = other.border
            look.borderWidth = other.borderWidth
        }
        if other.fill != nil {
            look.fill = other.fill
        }
        if other.indicator != nil {
            look.indicator = other.indicator
            look.indicatorEdge = other.indicatorEdge
            look.indicatorWidth = other.indicatorWidth
        }
        look.scale = other.scale ?? scale
        look.offset = other.offset ?? offset
        look.opacity = other.opacity ?? opacity
        look.shadow = other.shadow ?? shadow
        look.motion = other.motion ?? motion
        return look
    }
}

/// A shadow of `radius` blur, `y` down, black at `opacity`.
struct BernShadow: Sendable {
    let radius: Double
    let y: Double
    let opacity: Double
}

/// The size of a control in `style!`. A control the style draws takes its
/// padding from it, the platform's own control the nearest size it has.
enum BernControlSize: Sendable {
    case small, regular, large, extraLarge

    var system: ControlSize {
        switch self {
        case .small: return .small
        case .regular: return .regular
        case .large: return .large
        case .extraLarge: return .extraLarge
        }
    }
}

/// A control's style overrides from `style!`.
struct BernStyle: Sendable {
    var base = BernLook()
    var corner: Double?
    var padding: Double?
    var size: BernControlSize?
    var hover: BernLook?
    var pressed: BernLook?
    var selected: BernLook?
    var disabled: BernLook?
    /// The spring back to rest.
    var settle = BernMotion(period: 0.45, damping: 1)
    /// `focus: none`: no focus effect of the platform's own.
    var showsFocus = true

    /// What the control is under a television's focus: a row of a list,
    /// which only the pointer lights (a background on hover); a control
    /// drawn on a background of its own, as a key; or a picture.
    var focusKind: BernFocusKind {
        if base.background != nil { return .control }
        if hover?.background != nil { return .row }
        return .picture
    }

    /// Whether the style draws the control itself instead of keeping the
    /// platform's look, which only moves.
    var drawsLook: Bool {
        let looks = [base, hover, pressed, disabled].compactMap { $0 }
        return corner != nil || padding != nil
            || looks.contains { $0.background != nil || $0.foreground != nil || $0.border != nil }
    }

    /// Whether any state in this style defines a drop shadow.
    var hasShadow: Bool {
        base.shadow != nil || hover?.shadow != nil || pressed?.shadow != nil
            || selected?.shadow != nil || disabled?.shadow != nil
    }

    /// Whether any state in this style defines scale, offset, or opacity transforms.
    var hasGeometricTransform: Bool {
        let has: (BernLook?) -> Bool = { look in
            guard let look else { return false }
            return look.scale != nil || look.offset != nil || look.opacity != nil
        }
        return has(base) || has(hover) || has(pressed) || has(selected) || has(disabled)
    }

    /// Whether any state in this style defines an explicit transition motion.
    var hasExplicitMotion: Bool {
        base.motion != nil || hover?.motion != nil || pressed?.motion != nil
            || selected?.motion != nil || disabled?.motion != nil
    }

    /// Whether any state in this style defines a background color.
    var hasBackground: Bool {
        base.background != nil || hover?.background != nil || pressed?.background != nil
            || selected?.background != nil || disabled?.background != nil
    }

    /// Whether this style has hover, pressed, selected, or disabled state overrides.
    var hasInteractiveStates: Bool {
        hover != nil || pressed != nil || selected != nil || disabled != nil
    }

    /// Whether any interactive state overrides the foreground color.
    var hasInteractiveForeground: Bool {
        hover?.foreground != nil || pressed?.foreground != nil
            || selected?.foreground != nil || disabled?.foreground != nil
    }

    /// Whether any interactive state overrides the border color.
    var hasInteractiveBorder: Bool {
        hover?.border != nil || pressed?.border != nil
            || selected?.border != nil || disabled?.border != nil
    }

    /// The look for a combination of states and the spring reaching it:
    /// disabled covers pressed, which covers hover; selection lies below
    /// them.
    func look(selected isSelected: Bool, hover isHovered: Bool, pressed isPressed: Bool, enabled: Bool) -> (BernLook, BernMotion) {
        var look = base
        var motion: BernMotion?
        for (active, state) in [(isSelected, selected), (isHovered && enabled, hover), (isPressed && enabled, pressed), (!enabled, disabled)] {
            if active, let state {
                look = look.covered(by: state)
                motion = state.motion ?? motion
            }
        }
        return (look, motion ?? settle)
    }

    /// Default padding of a drawn control at its size.
    var insets: EdgeInsets {
        if let padding {
            return EdgeInsets(top: padding / 2, leading: padding, bottom: padding / 2, trailing: padding)
        }
        switch size {
        case .small: return EdgeInsets(top: 3, leading: 8, bottom: 3, trailing: 8)
        case .large: return EdgeInsets(top: 9, leading: 18, bottom: 9, trailing: 18)
        case .extraLarge: return EdgeInsets(top: 14, leading: 24, bottom: 14, trailing: 24)
        default: return EdgeInsets(top: 5, leading: 12, bottom: 5, trailing: 12)
        }
    }
}

/// A state as a number, so a change of state starts its spring.
private func bernStateKey(_ selected: Bool, _ hover: Bool, _ pressed: Bool, _ enabled: Bool) -> Int {
    (selected ? 1 : 0) | (hover ? 2 : 0) | (pressed ? 4 : 0) | (enabled ? 0 : 8)
}

extension View {
    /// The look's scale, offset and opacity, moved by `motion` when `key`
    /// changes; still and faded instead when motion is reduced.
    @ViewBuilder
    func bernTransform(
        _ look: BernLook,
        _ motion: BernMotion,
        key: Int,
        reduce: Bool,
        hasShadow: Bool = true,
        hasTransform: Bool = true,
        animates: Bool = true
    ) -> some View {
        let shadow = look.shadow ?? BernShadow(radius: 0, y: 0, opacity: 0)
        if reduce || bernForcedReduceMotion {
            let shadowed = self.bernOptionalShadow(hasShadow ? shadow : nil)
            if animates {
                shadowed.animation(.easeInOut(duration: 0.15), value: key)
            } else {
                shadowed
            }
        } else {
            let transformed = self
                .bernOptionalShadow(hasShadow ? shadow : nil)
                .bernOptionalGeometricTransform(look, enabled: hasTransform)
            if animates {
                transformed.animation(motion.animation, value: key)
            } else {
                transformed
            }
        }
    }

    @ViewBuilder
    private func bernOptionalShadow(_ shadow: BernShadow?) -> some View {
        if let shadow {
            self.shadow(color: .black.opacity(shadow.opacity), radius: shadow.radius, y: shadow.y)
        } else {
            self
        }
    }

    @ViewBuilder
    private func bernOptionalGeometricTransform(_ look: BernLook, enabled: Bool) -> some View {
        if enabled {
            self
                .scaleEffect(look.scale ?? CGSize(width: 1, height: 1))
                .offset(look.offset ?? .zero)
                .opacity(look.opacity ?? 1)
        } else {
            self
        }
    }

    /// Hover and press feedback of a style around a control that keeps its
    /// platform look.
    func bernFeedback(_ style: BernStyle) -> some View {
        modifier(BernFeedback(style: style))
    }

    /// The platform's own control at the size of a style.
    func bernControlSize(_ size: BernControlSize) -> some View {
        controlSize(size.system)
    }
}

/// Feedback for a control that keeps its platform look: the style's
/// transforms follow the pointer and presses.
private struct BernFeedback: ViewModifier {
    let style: BernStyle
    @Environment(\.isEnabled) private var enabled
    @BernReducedMotion private var reduce
    @State private var hover = false
    @State private var pressed = false

    func body(content: Content) -> some View {
        let (look, motion) = style.look(selected: false, hover: hover, pressed: pressed, enabled: enabled)
        content
            .bernTransform(look, motion, key: bernStateKey(false, hover, pressed, enabled), reduce: reduce)
            .bernHover { hover = $0 }
            .bernPressWatch { pressed = $0 }
    }
}

/// A button the style draws itself.
struct BernButtonStyle: ButtonStyle {
    let style: BernStyle
    var square: CGFloat? = nil

    func makeBody(configuration: Configuration) -> some View {
        BernStyledButton(configuration: configuration, style: style, square: square)
    }
}

private struct BernStyledButton: View {
    let configuration: ButtonStyle.Configuration
    let style: BernStyle
    var square: CGFloat? = nil
    @Environment(\.isEnabled) private var enabled
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.colorScheme) private var scheme
    @BernReducedMotion private var reduce
    @State private var hover = false

    @ViewBuilder
    private var sizedLabel: some View {
        if let square {
            if style.padding != nil {
                configuration.label
                    .padding(style.insets)
                    .frame(minWidth: square, minHeight: square)
            } else {
                configuration.label
                    .frame(width: square, height: square)
            }
        } else {
            configuration.label
                .padding(style.insets)
        }
    }

    var body: some View {
        let pressed = configuration.isPressed
        let (look, motion) = style.look(selected: false, hover: hover, pressed: pressed, enabled: enabled)
        let shape = RoundedRectangle(cornerRadius: style.corner ?? 6, style: .continuous)
        let foreground = look.foreground?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
            ?? look.background?.onTop(accent: accent, onAccent: onAccent, scheme: scheme)
            ?? BernColor.role("text.primary").color
        sizedLabel
            .foregroundStyle(foreground)
            .background(shape.fill(look.background?.resolved(accent: accent, onAccent: onAccent, scheme: scheme) ?? Color.clear))
            .overlay(shape.strokeBorder(look.border?.resolved(accent: accent, onAccent: onAccent, scheme: scheme) ?? Color.clear, lineWidth: look.borderWidth))
            .contentShape(shape)
            .bernTransform(look, motion, key: bernStateKey(false, hover, pressed, enabled), reduce: reduce)
            .bernHover { hover = $0 }
            .bernTelevisionFocus(.control, corner: style.corner ?? 6, shown: style.showsFocus)
    }
}

/// A button that shows its content: nothing of the platform's bezel, the
/// style's look and motion around it, or a dimmed press without a style.
struct BernContentButtonStyle: ButtonStyle {
    let style: BernStyle?

    func makeBody(configuration: Configuration) -> some View {
        BernContentButton(configuration: configuration, style: style)
    }
}

private struct BernContentButton: View {
    let configuration: ButtonStyle.Configuration
    let style: BernStyle?
    @Environment(\.isEnabled) private var enabled
    @BernReducedMotion private var reduce
    @State private var hover = false

    var body: some View {
        let pressed = configuration.isPressed
        if let style {
            let (look, motion) = style.look(selected: false, hover: hover, pressed: pressed, enabled: enabled)
            let stateKey = bernStateKey(false, hover, pressed, enabled)
            let corner = style.corner ?? 0
            let needsOuterTransform = style.hasShadow
                || style.hasGeometricTransform
                || style.hasExplicitMotion
                || style.hasInteractiveForeground
            let bgAnimation: Animation? = (style.hasInteractiveStates && !needsOuterTransform)
                ? ((reduce || bernForcedReduceMotion) ? .easeInOut(duration: 0.15) : motion.animation)
                : nil
            // The corner clips the content, so a picture takes it too; the
            // shadow then follows the clipped shape. Skip continuous-corner
            // path clipping when corner == 0 (using rectangular `.clipped()`
            // instead of continuous squircle path clipping) and keep
            // non-transforming labels outside outer `.animation` so scrolling
            // rows avoid InterpolatorLayer re-rasterization on every frame.
            let padded = configuration.label
                .padding(style.padding ?? 0)
                .bernForeground(look.foreground?.color)
            let styled = Group {
                if corner > 0 {
                    let shape = RoundedRectangle(cornerRadius: corner, style: .continuous)
                    padded
                        .background {
                            if let bg = look.background?.color {
                                bg.animation(bgAnimation, value: stateKey)
                            } else if style.hasBackground && bgAnimation != nil {
                                Color.clear.animation(bgAnimation, value: stateKey)
                            }
                        }
                        .clipShape(shape)
                        .overlay {
                            if let border = look.border?.color, look.borderWidth > 0 {
                                shape.strokeBorder(border, lineWidth: look.borderWidth)
                                    .animation(style.hasInteractiveBorder ? bgAnimation : nil, value: stateKey)
                            } else if style.hasInteractiveBorder && bgAnimation != nil {
                                Color.clear.animation(bgAnimation, value: stateKey)
                            }
                        }
                        .contentShape(shape)
                } else {
                    padded
                        .background {
                            if let bg = look.background?.color {
                                bg.animation(bgAnimation, value: stateKey)
                            } else if style.hasBackground && bgAnimation != nil {
                                Color.clear.animation(bgAnimation, value: stateKey)
                            }
                        }
                        .clipped()
                        .overlay {
                            if let border = look.border?.color, look.borderWidth > 0 {
                                Rectangle().strokeBorder(border, lineWidth: look.borderWidth)
                                    .animation(style.hasInteractiveBorder ? bgAnimation : nil, value: stateKey)
                            } else if style.hasInteractiveBorder && bgAnimation != nil {
                                Color.clear.animation(bgAnimation, value: stateKey)
                            }
                        }
                        .contentShape(Rectangle())
                }
            }
            styled
                .bernTransform(
                    look,
                    motion,
                    key: stateKey,
                    reduce: reduce,
                    hasShadow: style.hasShadow,
                    hasTransform: style.hasGeometricTransform,
                    animates: needsOuterTransform && style.hasInteractiveStates
                )
                .bernHover { hover = $0 }
                .bernTelevisionFocus(style.focusKind, corner: corner, shown: style.showsFocus)
        } else {
            configuration.label
                .contentShape(Rectangle())
                .opacity(pressed ? 0.75 : enabled ? 1 : 0.5)
                .bernTelevisionFocus(.picture, corner: 0)
        }
    }
}

/// What a control the style draws is, for the focus a television shows on
/// it (the design's Apple TV focus, after tvOS's own).
enum BernFocusKind {
    /// A button the style draws: under the focus it turns white with a
    /// dark label and grows by a tenth.
    case control
    /// A row of a list: it turns white, its content dark, and lifts.
    case row
    /// A picture, such as a poster or a frame: it lifts with a shadow.
    case picture
}

extension View {
    /// The focus a television shows on a control the style draws; nothing
    /// elsewhere, and nothing while the control is not focused.
    @ViewBuilder func bernTelevisionFocus(_ kind: BernFocusKind, corner: Double, shown: Bool = true) -> some View {
        #if os(tvOS)
        modifier(BernTelevisionFocus(kind: kind, corner: corner, shown: shown))
        #else
        self
        #endif
    }
}

#if os(tvOS)
/// The focus of a button's content: the button tells it.
private struct BernTelevisionFocus: ViewModifier {
    let kind: BernFocusKind
    let corner: Double
    let shown: Bool
    @Environment(\.isFocused) private var isFocused

    func body(content: Content) -> some View {
        content.modifier(BernTelevisionFocusLook(kind: kind, corner: corner, focused: isFocused && shown))
    }
}

/// A row that takes the focus itself, as a sidebar's: it is focusable and
/// shows its focus as a row.
struct BernFocusableRow: ViewModifier {
    let corner: Double
    @FocusState private var focused: Bool

    func body(content: Content) -> some View {
        content
            .modifier(BernTelevisionFocusLook(kind: .row, corner: corner, focused: focused))
            .focusable()
            .focused($focused)
    }
}

private struct BernTelevisionFocusLook: ViewModifier {
    let kind: BernFocusKind
    let corner: Double
    let focused: Bool
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: corner, style: .continuous)
        content
            // A row or a control turns white under the focus; what it
            // shows reads dark on it, as on a light page.
            .environment(\.colorScheme, focused && kind != .picture ? .light : .dark)
            .background { if focused && kind != .picture { shape.fill(Color.white) } }
            .scaleEffect(focused ? (kind == .picture ? 1.08 : kind == .row ? 1.03 : 1.1) : 1)
            .shadow(color: .black.opacity(focused ? (kind == .picture ? 0.65 : 0.5) : 0),
                    radius: focused ? (kind == .picture ? 22 : 17) : 0, y: focused ? (kind == .picture ? 13 : 8) : 0)
            .zIndex(focused ? 1 : 0)
            .animation(
                reduce || bernForcedReduceMotion
                    ? .easeInOut(duration: 0.15)
                    : .spring(response: 0.3, dampingFraction: focused ? 0.6 : 1),
                value: focused)
    }
}
#endif

extension View {
    /// `color` for text and icons when there is one; what lies above
    /// otherwise.
    @ViewBuilder
    func bernForeground(_ color: Color?) -> some View {
        if let color {
            self
                .foregroundStyle(color)
                .environment(\.bernForeground, color)
        } else {
            self
        }
    }
}

// MARK: - Accent and system controls

private struct BernAccentKey: EnvironmentKey {
    static let defaultValue: Color? = nil
}

private struct BernOnAccentKey: EnvironmentKey {
    static let defaultValue: Color? = nil
}

private struct BernForegroundKey: EnvironmentKey {
    static let defaultValue: Color? = nil
}

extension EnvironmentValues {
    /// The accent the application chose, for the controls that show one.
    var bernAccent: Color? {
        get { self[BernAccentKey.self] }
        set { self[BernAccentKey.self] = newValue }
    }

    /// The contrasting foreground paired with the local accent, if set.
    var bernOnAccent: Color? {
        get { self[BernOnAccentKey.self] }
        set { self[BernOnAccentKey.self] = newValue }
    }

    /// The explicit foreground color set by an ancestor surface, if any.
    var bernForeground: Color? {
        get { self[BernForegroundKey.self] }
        set { self[BernForegroundKey.self] = newValue }
    }
}

/// Applies a local semantic tint and its contrasting on-accent foreground,
/// resolved against the active `colorScheme`.
struct BernTintModifier: ViewModifier {
    let role: String
    @Environment(\.colorScheme) private var scheme

    func body(content: Content) -> some View {
        let resolved = BernColor.tintColor(role: role, scheme: scheme)
        let onTint = BernColor.contrasting(resolved, scheme: scheme)
        content
            .environment(\.bernAccent, resolved)
            .environment(\.bernOnAccent, onTint)
            .tint(resolved)
    }
}

/// Tints a control with the application's accent; without one the system's
/// accent stays.
struct BernAccentTint: ViewModifier {
    @Environment(\.bernAccent) private var accent

    func body(content: Content) -> some View {
        if let accent {
            content.tint(accent)
        } else {
            content
        }
    }
}

/// Which system button a button is: the platform's own styles, Liquid Glass
/// on macOS and iOS 26 and the bordered styles before.
enum BernButtonLook {
    case secondary, prominent, icon
    /// An icon with no background, in the secondary color.
    case flat
}

extension View {
    /// Sets a local semantic accent tint and its contrasting foreground.
    func bernTint(role: String) -> some View {
        modifier(BernTintModifier(role: role))
    }

    /// Takes the application's accent: the main button, switches, sliders,
    /// progress and sidebar icons.
    func bernAccentTint() -> some View {
        modifier(BernAccentTint())
    }

    /// A real system glass capsule around a native button or pull-down.
    /// Explicit height keeps neighboring actions the same size regardless
    /// of the different default AppKit button and menu bezels.
    func bernCapsuleControl(height: CGFloat, prominent: Bool = false, filled: Bool = false, style: BernStyle? = nil) -> some View {
        modifier(BernCapsuleControl(height: height, prominent: prominent, filled: filled, style: style))
    }

    func bernButtonLook(_ look: BernButtonLook) -> some View {
        modifier(BernSystemButtonLook(look: look))
    }

}

private struct BernControlGroupHeightKey: EnvironmentKey {
    static let defaultValue: CGFloat? = nil
}
extension EnvironmentValues {
    var bernControlGroupHeight: CGFloat? {
        get { self[BernControlGroupHeightKey.self] }
        set { self[BernControlGroupHeightKey.self] = newValue }
    }
}

/// Controls on a bar the system draws, such as a `TabAccessory`: the bar
/// is the surface, so icon buttons are glyphs on it, without glass of
/// their own.
private struct BernOnBarKey: EnvironmentKey {
    static let defaultValue = false
}
extension EnvironmentValues {
    var bernOnBar: Bool {
        get { self[BernOnBarKey.self] }
        set { self[BernOnBarKey.self] = newValue }
    }
}

private struct BernGroupedButtonStyle: ButtonStyle {
    let height: CGFloat
    func makeBody(configuration: Configuration) -> some View {
        #if os(tvOS)
        BernFocusedGroupButton(configuration: configuration, height: height)
        #else
        configuration.label
            .frame(minWidth: height, minHeight: height)
            .contentShape(Rectangle())
            .opacity(configuration.isPressed ? 0.55 : 1)
        #endif
    }
}

#if os(tvOS)
/// A button of a group's shared glass on tvOS: under the focus its part
/// of the glass turns white with a dark label and lifts, as the focus of
/// tvOS's own buttons shows.
private struct BernFocusedGroupButton: View {
    let configuration: ButtonStyle.Configuration
    let height: CGFloat
    @Environment(\.isFocused) private var focused

    var body: some View {
        configuration.label
            .frame(minWidth: height, minHeight: height)
            .foregroundStyle(focused ? Color.black : Color.primary)
            .background { Capsule().fill(Color.white).opacity(focused ? 1 : 0) }
            .contentShape(Capsule())
            .scaleEffect(configuration.isPressed ? 0.94 : focused ? 1.1 : 1)
            .shadow(color: .black.opacity(focused ? 0.4 : 0), radius: focused ? 12 : 0, y: focused ? 6 : 0)
            .animation(.spring(response: 0.35, dampingFraction: focused ? 0.6 : 1), value: focused)
    }
}
#endif

private struct BernSceneScaledKey: EnvironmentKey {
    static let defaultValue = false
}

private struct BernSceneScaleKey: EnvironmentKey {
    static let defaultValue: CGFloat = 1
}

extension EnvironmentValues {
    /// Inside a `ScaleBox`: a scene laid out at fixed coordinates and
    /// scaled to its room.
    var bernSceneScaled: Bool {
        get { self[BernSceneScaledKey.self] }
        set { self[BernSceneScaledKey.self] = newValue }
    }

    /// How much a `ScaleBox` around enlarges its scene; 1 outside one.
    var bernSceneScale: CGFloat {
        get { self[BernSceneScaleKey.self] }
        set { self[BernSceneScaleKey.self] = newValue }
    }

    /// The scene a layer is placed in and the room around it; none inside
    /// a layer, which places its own layers in its own space.
    var bernSceneRoom: BernSceneRoom? {
        get { self[BernSceneRoomKey.self] }
        set { self[BernSceneRoomKey.self] = newValue }
    }
}

/// A `ScaleBox` scene's size and the room the box has around it on each
/// side, in scene points.
struct BernSceneRoom: Equatable {
    var width: CGFloat
    var height: CGFloat
    var x: CGFloat
    var y: CGFloat
}

private struct BernSceneRoomKey: EnvironmentKey {
    static let defaultValue: BernSceneRoom? = nil
}

/// A `Positioned` layer that bleeds: each side that reaches the edge of its
/// scene continues past it to the edge of the room around the scene, so
/// the layer meets the window's edges whatever the window's shape.
struct BernBleedingLayer: ViewModifier {
    let x: CGFloat
    let y: CGFloat
    let width: CGFloat
    let height: CGFloat
    let bleed: Bool
    /// Its pointer events take the layer's box before it moves to its
    /// place: what comes after the move measures where it was laid out.
    var events: BernPointerEvents? = nil
    @Environment(\.bernSceneRoom) private var room

    func body(content: Content) -> some View {
        // Half a point of slack: a layer laid out to the edge reaches it.
        let room = bleed ? room : nil
        let left = room.map { x <= 0.5 ? $0.x : 0 } ?? 0
        let right = room.map { x + width >= $0.width - 0.5 ? $0.x : 0 } ?? 0
        let top = room.map { y <= 0.5 ? $0.y : 0 } ?? 0
        let bottom = room.map { y + height >= $0.height - 0.5 ? $0.y : 0 } ?? 0
        let layer = content
            .environment(\.bernSceneRoom, nil)
            .frame(width: max(0, width + left + right), height: max(0, height + top + bottom))
        if let events {
            layer.modifier(events).offset(x: x - left, y: y - top)
        } else {
            layer.offset(x: x - left, y: y - top)
        }
    }
}

/// The coordinate space of what a vertical scroll view scrolls, whose top
/// is the top of its content however far it has scrolled.
let bernScrollContentSpace = "bern.scrollContent"

private struct BernScrollTopRoomKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}

extension EnvironmentValues {
    /// The room a vertical scroll view keeps above its content: the part
    /// of the status bar's safe area it reaches into. None elsewhere.
    var bernScrollTopRoom: CGFloat {
        get { self[BernScrollTopRoomKey.self] }
        set { self[BernScrollTopRoomKey.self] = newValue }
    }
}

extension View {
    /// A vertical scroll view tells what it scrolls how much room it
    /// keeps above it.
    func bernScrollTopRoom() -> some View {
        modifier(BernScrollTopRoom())
    }

    /// `drawing` behind this view, reaching past each edge of the safe
    /// area the view reaches. At the top of a vertical scroll view's
    /// content it also fills the room the scroll view keeps above that,
    /// under the status bar, and scrolls with the content.
    func bernBleed(@ViewBuilder _ drawing: () -> some View) -> some View {
        modifier(BernBleed(drawing: drawing()))
    }
}

private struct BernScrollTopRoom: ViewModifier {
    @State private var room: CGFloat = 0

    func body(content: Content) -> some View {
        content
            .environment(\.bernScrollTopRoom, room)
            .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.top } action: { room = $0 }
            .modifier(BernStatusBarEdge(reaches: room > 0))
    }
}

/// What scrolls up under the status bar fades into the system's scroll
/// edge effect there, as it does under a bar, so the time and the icons
/// stay legible over it (iOS 26 and later). The system draws the effect
/// only behind the content of a bar, never under the status bar alone,
/// and not for an empty bar or one of clear color: the scroll view gets a
/// bar holding a blank text that takes no height, so the effect covers
/// the status bar and the page keeps its place. The effect also reaches a
/// little below the status bar, where a page that hasn't scrolled has its
/// header, and darkens what bleeds up under the status bar: it shows only
/// once the content has scrolled. A scroll view that doesn't reach the
/// status bar keeps an empty bar, which draws nothing, rather than
/// changing what it is and losing its scroll.
private struct BernStatusBarEdge: ViewModifier {
    let reaches: Bool
    @State private var scrolled = false

    @ViewBuilder func body(content: Content) -> some View {
        #if os(iOS)
        if #available(iOS 26.0, *) {
            content
                .onScrollGeometryChange(for: Bool.self) { geometry in
                    geometry.contentOffset.y + geometry.contentInsets.top > 0.5
                } action: { _, now in
                    withAnimation(.easeInOut(duration: 0.2)) { scrolled = now }
                }
                .safeAreaBar(edge: .top, spacing: 0) {
                    if reaches && scrolled {
                        Text(verbatim: " ").frame(height: 0).accessibilityHidden(true)
                    }
                }
        } else {
            content
        }
        #else
        content
        #endif
    }
}

private struct BernBleed<Drawing: View>: ViewModifier {
    let drawing: Drawing
    @Environment(\.bernScrollTopRoom) private var room
    /// The view starts where its scroll view's content starts.
    @State private var opensContent = false

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: Bool.self) { proxy in
                // Half a point of slack, as for a scene's layers.
                proxy.frame(in: .named(bernScrollContentSpace)).minY < 0.5
            } action: { opensContent = $0 }
            .background {
                drawing
                    .padding(.top, opensContent ? -room : 0)
                    .ignoresSafeArea(.container)
            }
    }
}

private struct BernSystemButtonLook: ViewModifier {
    let look: BernButtonLook
    @Environment(\.bernControlGroupHeight) private var groupHeight
    @Environment(\.bernOnBar) private var onBar
    @Environment(\.bernInForm) private var inForm
    @Environment(\.bernSceneScaled) private var scaled
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.bernForeground) private var foreground
    @Environment(\.colorScheme) private var scheme
    @Environment(\.controlSize) private var controlSize
    @Environment(\.isEnabled) private var isEnabled
    #if os(macOS)
    @Environment(\.controlActiveState) private var activeState
    #endif

    private var prominentForeground: Color? {
        // When a native prominent button is disabled or its macOS window is
        // inactive, the system strips the accent fill and draws a neutral
        // grey bezel. Keeping a forced on-accent foreground (such as white
        // for a dark tint) makes the label vanish on that neutral bezel; let
        // the system supply the matching disabled/inactive label color.
        guard isEnabled else { return nil }
        #if os(macOS)
        guard activeState != .inactive else { return nil }
        #endif
        guard accent != nil || onAccent != nil else { return nil }
        return BernColor.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
    }

    @ViewBuilder private func applyProminentForeground<V: View>(_ view: V) -> some View {
        if let fg = prominentForeground {
            view.foregroundStyle(fg)
        } else {
            view
        }
    }

    @ViewBuilder func body(content: Content) -> some View {
        #if os(tvOS)
        // tvOS's own buttons take a television's sizes, which a scene that
        // is scaled up as a whole would enlarge again: there a button keeps
        // the design's sizes for a television (46 points, 52 for a large
        // one, on 16 and 17-point type) and shows the focus as tvOS's own.
        if scaled && groupHeight == nil && !onBar {
            let large = controlSize == .large || controlSize == .extraLarge
            switch look {
            case .icon:
                content.buttonStyle(BernFocusShapeStyle(
                    prominent: false, accent: accent ?? .accentColor, circle: true, height: 46, padding: 0))
                    .font(.system(size: 20))
            case .prominent, .secondary:
                content.buttonStyle(BernFocusShapeStyle(
                    prominent: look == .prominent, accent: accent ?? .accentColor, circle: false,
                    height: large ? 52 : 46, padding: large ? 28 : 22))
                    .font(.system(size: large ? 17 : 16, weight: look == .prominent ? .semibold : .medium))
            case .flat:
                // A plain button is its label, as a link reads in the text.
                content.buttonStyle(BernFocusShapeStyle(
                    prominent: false, accent: accent ?? .accentColor, circle: false, height: 0, padding: 0,
                    plain: true))
                    .font(.system(size: 16))
            }
        } else {
            standard(content)
        }
        #elseif os(watchOS)
        // A watchOS Form already wraps each row in a rounded platter card:
        // secondary buttons keep that single row platter instead of nesting a
        // capsule bezel inside it, while prominent/icon/flat buttons clear the
        // outer row card so only their own control surface appears.
        if inForm && groupHeight == nil && !onBar {
            switch look {
            case .secondary:
                content.bernPrimaryLabel()
            case .prominent:
                if #available(watchOS 26.0, *) {
                    applyProminentForeground(
                        content.buttonStyle(.glassProminent).bernAccentTint()
                    ).listRowBackground(Color.clear)
                } else {
                    applyProminentForeground(
                        content.buttonStyle(.borderedProminent).bernAccentTint()
                    ).listRowBackground(Color.clear)
                }
            case .icon:
                if #available(watchOS 26.0, *) {
                    content.buttonStyle(.glass).buttonBorderShape(.circle).bernPrimaryLabel().listRowBackground(Color.clear)
                } else {
                    content.buttonStyle(.bordered).buttonBorderShape(.circle).bernPrimaryLabel().listRowBackground(Color.clear)
                }
            case .flat:
                content.buttonStyle(.borderless).foregroundStyle(.secondary).listRowBackground(Color.clear)
            }
        } else {
            standard(content)
        }
        #else
        standard(content)
        #endif
    }

    @ViewBuilder private func standard(_ content: Content) -> some View {
        if let groupHeight {
            content.buttonStyle(BernGroupedButtonStyle(height: groupHeight)).foregroundStyle(foreground ?? Color.primary)
        } else if onBar && (look == .icon || look == .flat) {
            content.buttonStyle(BernGroupedButtonStyle(height: 0)).foregroundStyle(foreground ?? Color.primary)
        } else if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            switch look {
            case .secondary: content.buttonStyle(.glass).bernPrimaryLabel()
            case .prominent: applyProminentForeground(content.buttonStyle(.glassProminent).bernAccentTint())
            case .icon: content.buttonStyle(.glass).buttonBorderShape(.circle).bernPrimaryLabel()
            case .flat: content.buttonStyle(.borderless).foregroundStyle(.secondary)
            }
        } else {
            switch look {
            case .secondary: content.buttonStyle(.bordered).bernPrimaryLabel()
            case .prominent: applyProminentForeground(content.buttonStyle(.borderedProminent).bernAccentTint())
            case .icon: content.buttonStyle(.bordered).buttonBorderShape(.circle).bernPrimaryLabel()
            case .flat: content.buttonStyle(.borderless).foregroundStyle(.secondary)
            }
        }
    }
}

extension View {
    /// iOS colors a plain button's label with the surrounding tint, the
    /// application's accent under a tab bar; macOS 26 likewise tints `.glass`
    /// buttons inside popovers when a window tint is active. Keep the accent
    /// to prominent buttons (`8.1`) and leave secondary and icon buttons neutral.
    @ViewBuilder func bernPrimaryLabel() -> some View {
        #if os(iOS)
        tint(.primary)
        #elseif os(macOS)
        tint(nil as Color?)
        #else
        self
        #endif
    }
}

/// One system glass surface for related buttons. The controls remain
/// native Buttons, Menus and popovers, with independent hit targets.
struct BernControlGroup<Content: View>: View {
    let height: CGFloat
    @ViewBuilder let content: Content
    var body: some View {
        HStack(spacing: 0) { content }
            .font(.system(size: 18, weight: .regular))
            .frame(height: height)
            .environment(\.bernControlGroupHeight, height)
            .modifier(BernGlassCapsule(prominent: false))
            .accessibilityElement(children: .contain)
    }
}

private struct BernGlassCapsule: ViewModifier {
    var prominent = false
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.bernForeground) private var foreground
    @Environment(\.colorScheme) private var scheme
    @ViewBuilder func body(content: Content) -> some View {
        let onAccentColor = BernColor.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
        let neutralForeground = foreground ?? Color.primary
        if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            if prominent {
                content.foregroundStyle(onAccentColor)
                    .background(accent ?? .accentColor, in: Capsule())
                    .glassEffect(.regular.tint(accent ?? .accentColor).interactive(), in: Capsule())
            } else {
                content.foregroundStyle(neutralForeground)
                    .glassEffect(.regular.interactive(), in: Capsule())
            }
        } else {
            content.foregroundStyle(prominent ? onAccentColor : neutralForeground)
                .background(prominent ? AnyShapeStyle(accent ?? .accentColor) : AnyShapeStyle(.regularMaterial), in: Capsule())
        }
    }
}

extension View {
    /// Keeps the title out of the title bar; the window keeps it for its
    /// menus and the window list.
    @ViewBuilder
    func bernToolbarTitleHidden() -> some View {
        #if os(tvOS)
        self
        #elseif os(watchOS)
        navigationBarTitleDisplayMode(.inline)
        #elseif os(iOS)
        // A large title is drawn with the content, out of the toolbar's reach.
        if #available(iOS 18.0, *) {
            navigationBarTitleDisplayMode(.inline).toolbar(removing: .title)
        } else {
            navigationBarTitleDisplayMode(.inline)
        }
        #else
        if #available(macOS 15.0, *) {
            toolbar(removing: .title)
        } else {
            self
        }
        #endif
    }

    /// Scroll views in this view draw no edge effect where the window's bars
    /// would be (macOS and iOS 26 on), and no background of those bars.
    @ViewBuilder func bernScrollEdgeEffectHidden() -> some View {
        #if os(tvOS)
        self
        #else
        // The bar's background too, which a scroll view draws in its own
        // frame, in the window's appearance rather than the layer's.
        #if os(macOS)
        if #available(macOS 26.0, *) {
            scrollEdgeEffectHidden(true, for: .all)
                .toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        } else if #available(macOS 15.0, *) {
            toolbarBackgroundVisibility(.hidden, for: .windowToolbar)
        } else {
            self
        }
        #else
        if #available(iOS 26.0, watchOS 26.0, *) {
            scrollEdgeEffectHidden(true, for: .all)
        } else {
            self
        }
        #endif
        #endif
    }

    /// This view covers the window: while it shows, the split view under it
    /// has no button to show or hide its sidebar. A layer inside the split
    /// view's own detail column does not cover the sidebar and leaves its
    /// toggle in place.
    func bernSidebarToggleHidden() -> some View {
        modifier(BernSidebarToggleHidden())
    }

    /// A sidebar's list, whose split view drops its button to show or hide
    /// the sidebar while a layer covers the window. The button belongs to
    /// the sidebar column: only removed from there does it go.
    func bernSidebarToggleFollowsCover() -> some View {
        modifier(BernSidebarToggleFollowsCover())
    }

    /// A split view column, which macOS hosts apart from the views around
    /// the split view: what disables and hides the split view for
    /// accessibility has to be applied again inside it.
    func bernColumnFollowsInert() -> some View {
        modifier(BernColumnFollowsInert())
    }

    /// Where a window learns whether a layer covers it.
    func bernCoverRoot() -> some View {
        modifier(BernCoverRoot())
    }
}

@available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *)
private struct BernSidebarIcon: View {
    let systemImage: String
    @Environment(\.bernAccent) private var accent
    @Environment(\.backgroundProminence) private var prominence

    var body: some View {
        if prominence == .increased {
            BernIcon(name: systemImage).foregroundStyle(.primary)
        } else {
            BernIcon(name: systemImage).foregroundStyle(accent ?? Color.accentColor)
        }
    }
}

/// A sidebar destination: its icon takes the application's accent, as the
/// system's sidebars take the system's, and switches to primary foreground
/// when the row sits on an increased-prominence selection background.
struct BernSidebarLabel: View {
    let title: String
    let systemImage: String
    @Environment(\.bernAccent) private var accent

    var body: some View {
        Label {
            Text(verbatim: title)
        } icon: {
            if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
                BernSidebarIcon(systemImage: systemImage)
            } else {
                BernIcon(name: systemImage).foregroundStyle(accent ?? Color.accentColor)
            }
        }
    }
}

// MARK: - Theme

/// The accent the application chose at run time, read by the `accent`
/// role; views that draw with it follow its changes.
@MainActor
@Observable
final class BernThemeState {
    static let shared = BernThemeState()
    var accent: BernColor?
    var palette: [String: BernColor] = [:]
}

/// Malformed values never reach a platform color constructor.
private func bernPalette(_ text: String) -> [String: BernColor] {
    guard !text.isEmpty,
          let data = text.data(using: .utf8),
          let input = try? JSONSerialization.jsonObject(with: data) as? [String: [String: String]] else { return [:] }
    func hex(_ value: String?) -> UInt32? {
        guard let value, value.count == 7, value.first == "#" else { return nil }
        return UInt32(value.dropFirst(), radix: 16)
    }
    return input.reduce(into: [:]) { result, item in
        if let light = hex(item.value["light"]), let dark = hex(item.value["dark"]) {
            result[item.key] = .fixed(light: light, dark: dark)
        }
    }
}

@MainActor
private enum BernThemePaletteCache {
    private static var lastRuntimePaletteJson: String?
    private static var parsedPalette: [String: BernColor] = [:]

    static func parse(_ text: String) -> [String: BernColor] {
        if lastRuntimePaletteJson == text {
            return parsedPalette
        }
        let colors = bernPalette(text)
        lastRuntimePaletteJson = text
        parsedPalette = colors
        return colors
    }
}

/// The accent and appearance of `WindowSet`, applied to a window. The
/// accent is the window's tint, as the design maps a chosen accent to the
/// platform's: system controls take it (menus, pickers, links, the glass
/// buttons' tint), as do the UIKit windows for what UIKit presents; drawn
/// parts take it through the `accent` role. Without a chosen accent the
/// system's stays. The appearance is the application's (`system`,
/// `light`, `dark`).
private struct BernWindowSchemeKey: EnvironmentKey {
    static let defaultValue: ColorScheme? = nil
}
private struct BernFontFamilyKey: EnvironmentKey {
    static let defaultValue: String = ""
}
extension EnvironmentValues {
    var bernWindowScheme: ColorScheme? {
        get { self[BernWindowSchemeKey.self] }
        set { self[BernWindowSchemeKey.self] = newValue }
    }
    var bernFontFamily: String {
        get { self[BernFontFamilyKey.self] }
        set { self[BernFontFamilyKey.self] = newValue }
    }
}

struct BernThemeChoice: ViewModifier {
    @Environment(\.colorScheme) private var scheme
    let accent: BernColor?
    let appearance: String?
    var palette: String = ""
    var fontFamily: String = ""

    func body(content: Content) -> some View {
        let colors = BernThemePaletteCache.parse(palette)
        let chosen = colors["accent"] ?? accent
        content
            .environment(\.bernWindowScheme, appearance?.lowercased() == "dark" ? .dark : appearance?.lowercased() == "light" ? .light : scheme)
            .environment(\.bernAccent, chosen?.color)
            .environment(\.bernFontFamily, fontFamily.trimmingCharacters(in: .whitespacesAndNewlines))
            .tint(chosen?.color)
            .onChange(of: chosen, initial: true) {
                if BernThemeState.shared.accent != chosen {
                    BernThemeState.shared.accent = chosen
                }
                #if canImport(UIKit) && !os(watchOS)
                let tint = chosen.map { UIColor($0.color) }
                for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
                    for window in scene.windows { window.tintColor = tint }
                }
                #endif
            }
            .onChange(of: palette, initial: true) {
                if BernThemeState.shared.palette != colors {
                    BernThemeState.shared.palette = colors
                }
            }
        #if os(macOS)
            .onChange(of: appearance, initial: true) {
                switch appearance?.lowercased() {
                case "light": NSApplication.shared.appearance = NSAppearance(named: .aqua)
                case "dark": NSApplication.shared.appearance = NSAppearance(named: .darkAqua)
                case "system": NSApplication.shared.appearance = nil
                default: break
                }
            }
        #else
            .preferredColorScheme(
                appearance?.lowercased() == "light" ? .light : appearance?.lowercased() == "dark" ? .dark : nil)
        #endif
    }
}

/// Applies a Bern text font with optional local or window-level custom font family.
/// Priority: local `family` > `@Environment(\.bernFontFamily)` (skipped when `style == "code"`)
/// > native SwiftUI `.font(...)` path (identical to the default when resolved family is empty).
struct BernFontModifier: ViewModifier {
    @Environment(\.bernFontFamily) private var envFontFamily
    let style: String?
    let size: CGFloat?
    let weight: Font.Weight?
    let monospaced: Bool
    let family: String

    private var resolvedFamily: String {
        let local = family.trimmingCharacters(in: .whitespacesAndNewlines)
        if !local.isEmpty { return local }
        if style == "code" { return "" }
        return envFontFamily.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func textStyle(for style: String?) -> Font.TextStyle {
        switch style {
        case "large_title": return .largeTitle
        case "title": return .title
        case "title2": return .title2
        case "title3": return .title3
        case "headline": return .headline
        case "subheadline": return .subheadline
        case "callout": return .callout
        case "footnote": return .footnote
        case "caption": return .caption
        case "caption2": return .caption2
        case "code": return .callout
        default: return .body
        }
    }

    static func defaultPointSize(for style: String?) -> CGFloat {
        let key = style ?? "body"
        #if os(macOS)
        let styles: [String: NSFont.TextStyle] = [
            "large_title": .largeTitle, "title": .title1, "title2": .title2, "title3": .title3,
            "headline": .headline, "subheadline": .subheadline, "callout": .callout,
            "footnote": .footnote, "caption": .caption1, "caption2": .caption2, "code": .callout,
            "control": .body,
        ]
        return NSFont.preferredFont(forTextStyle: styles[key] ?? .body).pointSize
        #else
        #if os(tvOS)
        if key == "large_title" { return 68 }
        #elseif os(watchOS)
        if key == "large_title" { return 24 }
        #else
        if key == "large_title" { return UIFont.preferredFont(forTextStyle: .largeTitle).pointSize }
        #endif
        let styles: [String: UIFont.TextStyle] = [
            "title": .title1, "title2": .title2, "title3": .title3,
            "headline": .headline, "subheadline": .subheadline, "callout": .callout,
            "footnote": .footnote, "caption": .caption1, "caption2": .caption2, "code": .callout,
            "control": .body,
        ]
        return UIFont.preferredFont(forTextStyle: styles[key] ?? .body).pointSize
        #endif
    }

    private static func defaultWeight(for style: String?) -> Font.Weight? {
        switch style {
        case "headline": return .semibold
        default: return nil
        }
    }

    private func nativeFont() -> Font? {
        if style == "control" {
            if let size { return .system(size: size) }
            return nil
        }
        guard let style else { return nil }
        if let size {
            if let weight {
                return .system(size: size, weight: weight, design: monospaced ? .monospaced : .default)
            }
            return .system(size: size, design: monospaced ? .monospaced : .default)
        }
        let base: Font
        switch style {
        case "large_title": base = .largeTitle
        case "title": base = .title
        case "title2": base = .title2
        case "title3": base = .title3
        case "headline": base = .headline
        case "subheadline": base = .subheadline
        case "callout": base = .callout
        case "footnote": base = .footnote
        case "caption": base = .caption
        case "caption2": base = .caption2
        case "code": base = .system(.callout, design: .monospaced)
        default: base = .body
        }
        if let weight {
            return base.weight(weight)
        }
        return base
    }

    @ViewBuilder
    func body(content: Content) -> some View {
        let custom = resolvedFamily
        if custom.isEmpty {
            if let font = nativeFont() {
                content.font(font)
            } else {
                content
            }
        } else {
            let effectiveSize = size ?? Self.defaultPointSize(for: style)
            let textStyle = Self.textStyle(for: style)
            let effectiveWeight = weight ?? Self.defaultWeight(for: style)
            if let effectiveWeight {
                content.font(Font.custom(custom, size: effectiveSize, relativeTo: textStyle).weight(effectiveWeight))
            } else {
                content.font(Font.custom(custom, size: effectiveSize, relativeTo: textStyle))
            }
        }
    }
}

extension View {
    func bernFont(
        style: String? = nil,
        size: CGFloat? = nil,
        weight: Font.Weight? = nil,
        monospaced: Bool = false,
        family: String = ""
    ) -> some View {
        modifier(BernFontModifier(style: style, size: size, weight: weight, monospaced: monospaced, family: family))
    }
}

/// Per-window appearance override (`"dark"`, `"light"`, `"system"`), applied
/// inside `BernWindowBehavior` so SwiftUI text and icons match the window's
/// native appearance without changing other windows.
struct BernWindowAppearanceOverride: ViewModifier {
    let appearance: String?

    @ViewBuilder
    func body(content: Content) -> some View {
        if let appearance {
            let trimmed = appearance.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
            if trimmed == "dark" {
                content
                    .preferredColorScheme(.dark)
                    .environment(\.bernWindowScheme, .dark)
            } else if trimmed == "light" {
                content
                    .preferredColorScheme(.light)
                    .environment(\.bernWindowScheme, .light)
            } else {
                content.preferredColorScheme(nil)
            }
        } else {
            content
        }
    }
}

// MARK: - Search

/// A search field with its results below it. External entries edit,
/// submit and focus it; `shortcut` focuses it from the keyboard. Focus
/// needs macOS 15 or iOS 18; before them the field cannot be focused by
/// command or shortcut. On iOS the results, when the search has any, take
/// the place of what it searches while something is typed, as the
/// system's own searches show what they find.
struct BernSearchable<Results: View>: ViewModifier {
    let text: Binding<String>
    let placement: SearchFieldPlacement
    let prompt: String?
    let target: String
    var submit: (@MainActor () -> Void)? = nil
    var shortcut: BernKeyboardShortcut? = nil
    var hasResults = false
    var autoFocus = false
    @ViewBuilder let results: () -> Results
    @FocusState private var focused: Bool
    @State private var didAutoFocus = false

    func body(content: Content) -> some View {
        #if os(iOS) || os(macOS)
        let replaced = hasResults && !text.wrappedValue.isEmpty
        let field = content
            .opacity(replaced ? 0 : 1)
            .accessibilityHidden(replaced)
            .overlay {
                if replaced { BernSearchResults(results: results) }
            }
            .searchable(text: text, placement: placement, prompt: prompt.map { Text(verbatim: $0) })
            .onSubmit(of: .search) { submit?() }
        #else
        let field = content
            .searchable(text: text, placement: placement, prompt: prompt.map { Text(verbatim: $0) })
            .searchSuggestions { results() }
            .onSubmit(of: .search) { submit?() }
        #endif
        SwiftUI.Group {
            #if os(tvOS) || os(watchOS)
            // tvOS and watchOS search on a screen of their own, which takes
            // focus when it opens.
            field
            #else
            if #available(macOS 15.0, iOS 18.0, *) {
                field.searchFocused($focused)
            } else {
                field
            }
            #endif
        }
        .onAppear {
            guard autoFocus, !didAutoFocus else { return }
            didAutoFocus = true
            DispatchQueue.main.async { focused = true }
        }
        .bernHiddenShortcut(shortcut) { focused = true }
        .bernControl(
            target, role: "search", label: prompt ?? "",
            actions: BernControlActions(
                edit: { text.wrappedValue = $0 }, submit: submit, value: { text.wrappedValue },
                focus: { focused = true }))
    }
}

#if os(iOS) || os(macOS)
/// What a search finds, in place of the page it searches: a list in the
/// platform's style. A query that finds nothing says so in the middle of
/// the page, not in a row of the list.
struct BernSearchResults<Results: View>: View {
    @ViewBuilder let results: () -> Results
    @State private var empty: String?

    var body: some View {
        List { results() }
            .environment(\.bernSearchEmpty, { empty = $0 })
            .overlay {
                if let empty {
                    ContentUnavailableView(empty, systemImage: "magnifyingglass")
                        .allowsHitTesting(false)
                }
            }
    }
}
#endif

/// Where a query in a search's results says that it found nothing, in
/// place of its own empty view; `nil` once it finds something.
private struct BernSearchEmptyKey: EnvironmentKey {
    static let defaultValue: (@MainActor (String?) -> Void)? = nil
}
extension EnvironmentValues {
    var bernSearchEmpty: (@MainActor (String?) -> Void)? {
        get { self[BernSearchEmptyKey.self] }
        set { self[BernSearchEmptyKey.self] = newValue }
    }
}

// MARK: - Split buttons

/// A toggle linked with a button that shows `content` in a popover; one
/// control for external entries: `set_bool` turns it on or off,
/// `activate` opens the popover.
struct BernSplitButton<Content: View>: View {
    let label: String
    let systemImage: String?
    let more: String
    @Binding var isOn: Bool
    let capsule: Bool
    let height: CGFloat
    let target: String
    @ViewBuilder let content: Content
    @Environment(\.colorScheme) private var scheme
    @State private var showing = false

    init(
        label: String, systemImage: String?, more: String, isOn: Binding<Bool>, capsule: Bool = false, height: CGFloat = 34, target: String,
        @ViewBuilder content: () -> Content
    ) {
        self.label = label
        self.systemImage = systemImage
        self.more = more
        self._isOn = isOn
        self.capsule = capsule
        self.height = height
        self.target = target
        self.content = content()
    }

    @ViewBuilder private var toggleLabel: some View {
        if let systemImage {
            BernIconLabel(title: label, icon: systemImage).labelStyle(.titleAndIcon)
        } else {
            Text(verbatim: label)
        }
    }

    /// The design's split button (6.3): the symbol in a 16-point box, 6
    /// before the words.
    @ViewBuilder private var capsuleLabel: some View {
        if let systemImage {
            HStack(spacing: 6) {
                BernIcon(name: systemImage, size: 16).frame(width: 16, height: 16).accessibilityHidden(true)
                Text(verbatim: label)
            }
        } else {
            Text(verbatim: label)
        }
    }

    @ViewBuilder private var buttons: some View {
        if capsule {
            HStack(spacing: 0) {
                Toggle(isOn: $isOn) { capsuleLabel }
                    .toggleStyle(BernSplitToggleStyle(height: height))
                Rectangle().fill(.primary.opacity(0.18)).frame(width: 0.5, height: height - 14)
                Button { showing = true } label: {
                    Image(systemName: "chevron.down").font(.system(size: 11, weight: .semibold))
                        .frame(width: 30, height: height).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(verbatim: more))
                .bernDefaultTooltip(more)
            }
            .font(.system(size: 13, weight: .medium))
            .modifier(BernGlassCapsule(prominent: isOn))
        } else {
            #if os(watchOS)
            HStack(spacing: 4) {
                Toggle(isOn: $isOn) { toggleLabel }.bernButtonToggle()
                Button { showing = true } label: { Image(systemName: "chevron.down") }
                    .accessibilityLabel(Text(verbatim: more)).bernDefaultTooltip(more)
            }
            #else
            ControlGroup {
                Toggle(isOn: $isOn) { toggleLabel }.bernButtonToggle()
                Button { showing = true } label: { Image(systemName: "chevron.down") }
                    .accessibilityLabel(Text(verbatim: more)).bernDefaultTooltip(more)
            }
            #endif
        }
    }

    var body: some View {
        buttons
        .bernAccentTint()
        .fixedSize()
        // A control group turns its buttons into segments of one control,
        // which anchors the popover.
        .bernPopover(isPresented: $showing) {
            VStack(alignment: .leading, spacing: 12) { content }
                .padding(16)
                .frame(minWidth: 240, alignment: .leading)
                // A popover also on iPhone, which would make it a sheet,
                // drawn in the appearance of where it opens, as the
                // content is.
                .presentationCompactAdaptation(.popover)
                .bernPopoverBackground(nil, scheme: scheme)
                .environment(\.colorScheme, scheme)
                .environment(\.bernControlGroupHeight, nil)
                .environment(\.bernHasTooltip, false)
        }
        .bernControl(
            target, role: "split_button", label: label,
            actions: BernControlActions(
                activate: { showing = true }, setBool: { isOn = $0 }, value: { isOn ? "true" : "false" }))
    }
}

private struct BernSplitToggleStyle: ToggleStyle {
    let height: CGFloat
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            // 14 from the capsule's end, 10 before the divider.
            configuration.label.padding(.leading, 14).padding(.trailing, 10).frame(height: height).contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(configuration.isOn ? [.isSelected] : [])
    }
}

// MARK: - Notices

/// A short notice: it rises in when it appears or its key changes and sinks
/// out after `duration` seconds; a newer notice restarts the time.
struct BernToast: View {
    let text: String
    let systemImage: String?
    let key: AnyHashable
    let duration: Double
    let motion: BernMotion
    @BernReducedMotion private var reduce
    @State private var shown = false

    var body: some View {
        SwiftUI.Group {
            if let systemImage {
                BernIconLabel(title: text, icon: systemImage)
            } else {
                SwiftUI.Text(verbatim: text)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(.regularMaterial, in: Capsule())
        .compositingGroup()
        .shadow(color: .black.opacity(0.12), radius: 10, y: 4)
        .opacity(shown ? 1 : 0)
        .offset(y: shown || reduce || bernForcedReduceMotion ? 0 : 24)
        .allowsHitTesting(false)
        .accessibilityAddTraits(.updatesFrequently)
        .task(id: key) {
            withAnimation(reduce || bernForcedReduceMotion ? .easeInOut(duration: 0.15) : motion.animation) { shown = true }
            try? await Task.sleep(for: .seconds(duration))
            guard !Task.isCancelled else { return }
            withAnimation(.easeInOut(duration: 0.25)) { shown = false }
        }
    }
}

// MARK: - Reveal on hover

private struct BernHoverScopeKey: EnvironmentKey {
    /// Without a pointer, revealed content always shows.
    #if os(macOS)
    static let defaultValue = false
    #else
    static let defaultValue = true
    #endif
}

extension EnvironmentValues {
    /// Whether the pointer is over the container of content marked
    /// `reveal: hover`.
    var bernHoverScope: Bool {
        get { self[BernHoverScopeKey.self] }
        set { self[BernHoverScopeKey.self] = newValue }
    }
}

extension View {
    /// A container whose content marked `reveal: hover` shows while the
    /// pointer is over it.
    func bernHoverScope() -> some View {
        modifier(BernHoverScope())
    }

    /// Shown while the pointer is over the enclosing container, or while
    /// it has the keyboard focus; still there for assistive technologies.
    func bernReveal(_ motion: BernMotion) -> some View {
        modifier(BernReveal(motion: motion))
    }
}

private struct BernHoverScope: ViewModifier {
    @State private var hover = false

    func body(content: Content) -> some View {
        #if os(macOS)
        content
            .environment(\.bernHoverScope, hover)
            .onHover { hover = $0 }
        #else
        content
        #endif
    }
}

private struct BernReveal: ViewModifier {
    let motion: BernMotion
    @Environment(\.bernHoverScope) private var hover
    @BernReducedMotion private var reduce
    @FocusState private var focused: Bool

    func body(content: Content) -> some View {
        let shown = hover || focused
        content
            .focused($focused)
            .opacity(shown ? 1 : 0)
            .allowsHitTesting(shown)
            .animation(reduce || bernForcedReduceMotion ? .easeInOut(duration: 0.15) : motion.animation, value: shown)
    }
}

/// Styled rows draw selection themselves, so on iOS and tvOS the list no
/// longer owns it. Keep arrow-key navigation scoped to the focused sidebar,
/// using only currently visible destinations (including conditional module
/// pages). The Mac's list keeps its selection (`BernListHighlightOff`).
private struct BernSidebarNavigation<Value: Hashable>: ViewModifier {
    @Binding var selection: Value
    let values: [Value]
    @FocusState private var focused: Bool

    func body(content: Content) -> some View {
        content
            .focusable()
            .focused($focused)
            .focusEffectDisabled()
            .simultaneousGesture(TapGesture().onEnded { focused = true })
            #if !os(watchOS)
            .onKeyPress(.upArrow) { move(-1) }
            .onKeyPress(.downArrow) { move(1) }
            #endif
    }

    #if !os(watchOS)
    private func move(_ offset: Int) -> KeyPress.Result {
        guard !values.isEmpty else { return .ignored }
        let current = values.firstIndex(of: selection) ?? (offset > 0 ? -1 : values.count)
        let next = min(max(current + offset, 0), values.count - 1)
        selection = values[next]
        return .handled
    }
    #endif
}

extension View {
    func bernSidebarNavigation<Value: Hashable>(selection: Binding<Value>, values: [Value]) -> some View {
        modifier(BernSidebarNavigation(selection: selection, values: values))
    }
}

/// A sidebar destination the style draws: hover, press and selection
/// follow the style instead of the system's highlight.
struct BernSidebarRow: View {
    let label: String
    let systemImage: String?
    let isSelected: Bool
    let onSelect: () -> Void
    let style: BernStyle
    var badge: Int = 0
    @Environment(\.bernAccent) private var accent
    @BernReducedMotion private var reduce
    @State private var hover = false
    @State private var pressed = false

    var body: some View {
        let (look, motion) = style.look(selected: isSelected, hover: hover, pressed: pressed, enabled: true)
        let fill = isSelected ? look.fill : nil
        let shape = RoundedRectangle(cornerRadius: style.corner ?? 6, style: .continuous)
        let foreground = look.foreground?.color ?? fill?.onTop ?? look.background?.onTop ?? Color.primary
        // Neutral fills keep the platform's accent-colored navigation icons;
        // colored fills and explicit foregrounds keep their contrast pairing.
        let neutralFill = fill == nil || fill == .role("fill.subtle") || fill == .role("fill.strong")
        let iconForeground = look.foreground?.color ?? (neutralFill ? accent ?? Color.accentColor : foreground)
        HStack(spacing: 7) {
            if let systemImage {
                BernIcon(name: systemImage)
                    .frame(width: 18)
                    .foregroundStyle(iconForeground)
            }
            Text(verbatim: label)
                .fontWeight(isSelected ? .bold : nil)
            Spacer(minLength: 0)
            if badge > 0 { Text(verbatim: String(badge)).font(.system(size: 11, weight: .medium)).foregroundStyle(.secondary) }
        }
        .padding(.vertical, (style.padding ?? 8) * 0.6)
        .padding(.horizontal, style.padding ?? 8)
        .foregroundStyle(foreground)
        .background {
            ZStack(alignment: bernAlignment(look.indicatorEdge)) {
                shape.fill(fill?.color ?? look.background?.color ?? Color.clear)
                if isSelected, let indicator = look.indicator {
                    bernIndicator(indicator.color, edge: look.indicatorEdge, width: look.indicatorWidth)
                }
            }
        }
        .contentShape(Rectangle())
        .bernTransform(look, motion, key: bernStateKey(isSelected, hover, pressed, true), reduce: reduce)
        // List can disable implicit animations for its cells. Re-enable
        // them at this row's boundary so bernTransform's state animation
        // interpolates both the background and the scale on hover/press.
        .transaction { $0.disablesAnimations = false }
        .bernHover { updateInteraction(hover: $0, pressed: $0 && pressed) }
        #if os(tvOS)
        // A row takes the focus, turns white under it, and the remote's
        // select chooses it.
        .modifier(BernFocusableRow(corner: style.corner ?? 6))
        #endif
        #if os(macOS)
        // The list selects the row, as the system's sidebars do, also with
        // the click that brings the window forward (a gesture of the row's
        // own never gets that click); the row keeps only its own look. A
        // gesture on the row would keep the list from selecting, so the
        // probe reports presses.
        .background(BernListRowProbe { updateInteraction(hover: hover, pressed: $0) })
        #else
        .onTapGesture { onSelect() }
        .bernPressWatch { updateInteraction(hover: hover, pressed: $0) }
        #endif
        .listRowBackground(Color.clear)
        .bernListRowSeparatorHidden()
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? [.isButton, .isSelected] : .isButton)
        .accessibilityAction { onSelect() }
    }

    private func updateInteraction(hover nextHover: Bool, pressed nextPressed: Bool) {
        guard hover != nextHover || pressed != nextPressed else { return }
        let (_, motion) = style.look(selected: isSelected, hover: nextHover, pressed: nextPressed, enabled: true)
        let animation = reduce || bernForcedReduceMotion ? Animation.easeInOut(duration: 0.15) : motion.animation
        withAnimation(animation) {
            hover = nextHover
            pressed = nextPressed
        }
    }
}

#if os(macOS)
/// Under a styled sidebar row: turns off the highlight of the list it sits
/// in (the list still selects, and the row draws the selection itself),
/// and reports presses on the row by watching the window's clicks, which
/// the list keeps receiving.
private struct BernListRowProbe: NSViewRepresentable {
    let pressed: (Bool) -> Void
    func makeNSView(context: Context) -> BernListRowProbeView { BernListRowProbeView() }
    func updateNSView(_ view: BernListRowProbeView, context: Context) {
        view.pressed = pressed
        view.clearTableSelectionHighlight()
    }
    static func dismantleNSView(_ view: BernListRowProbeView, coordinator: ()) {
        view.removeMonitor()
    }
}

final class BernListRowProbeView: NSView {
    var pressed: (Bool) -> Void = { _ in }
    nonisolated(unsafe) private var monitor: Any?
    private var down = false

    override func hitTest(_ point: NSPoint) -> NSView? { nil }

    deinit {
        if let monitor {
            nonisolated(unsafe) let token = monitor
            if Thread.isMainThread {
                MainActor.assumeIsolated { NSEvent.removeMonitor(token) }
            } else {
                DispatchQueue.main.async { NSEvent.removeMonitor(token) }
            }
        }
    }

    func removeMonitor() {
        if let monitor {
            NSEvent.removeMonitor(monitor)
            self.monitor = nil
        }
        if down {
            down = false
            DispatchQueue.main.async { [weak self] in
                self?.pressed(false)
            }
        }
    }

    private func enclosingTableView() -> NSTableView? {
        var view = superview
        while let current = view {
            if let table = current as? NSTableView {
                return table
            }
            view = current.superview
        }
        return nil
    }

    func clearTableSelectionHighlight() {
        if let table = enclosingTableView(), table.selectionHighlightStyle != .none {
            table.selectionHighlightStyle = .none
        }
    }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        super.viewWillMove(toWindow: newWindow)
        if newWindow == nil {
            removeMonitor()
        }
    }

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        clearTableSelectionHighlight()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        removeMonitor()
        guard window != nil else { return }
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.leftMouseDown, .leftMouseUp]) { [weak self] event in
            self?.watch(event)
            return event
        }
        clearTableSelectionHighlight()
        // The row's cell may join the table after the row joins the window.
        DispatchQueue.main.async { [weak self] in
            self?.clearTableSelectionHighlight()
        }
    }

    private func watch(_ event: NSEvent) {
        guard event.window === window else { return }
        if event.type == .leftMouseDown {
            guard !isHiddenOrHasHiddenAncestor,
                  window?.attachedSheet == nil,
                  bounds.contains(convert(event.locationInWindow, from: nil)),
                  let contentView = window?.contentView,
                  let table = enclosingTableView()
            else { return }
            let hitPoint = contentView.superview?.convert(event.locationInWindow, from: nil) ?? event.locationInWindow
            guard let hit = contentView.hitTest(hitPoint), hit.isDescendant(of: table) else { return }
            down = true
            // Defer the press animation past NSOutlineView.mouseDown: so row
            // state updates never re-enter AppKit's selection tracking.
            DispatchQueue.main.async { [weak self] in
                guard let self, self.down else { return }
                self.pressed(true)
            }
        } else if down {
            down = false
            DispatchQueue.main.async { [weak self] in
                self?.pressed(false)
            }
        }
    }
}
#endif

private func bernAlignment(_ edge: Edge) -> Alignment {
    switch edge {
    case .leading: return .leading
    case .trailing: return .trailing
    case .top: return .top
    case .bottom: return .bottom
    }
}

@ViewBuilder
private func bernIndicator(_ color: Color, edge: Edge, width: Double) -> some View {
    switch edge {
    case .leading, .trailing:
        Capsule().fill(color).frame(width: width).padding(.vertical, 6)
    case .top, .bottom:
        Capsule().fill(color).frame(height: width).padding(.horizontal, 6)
    }
}

// MARK: - Transitions and shared elements

extension View {
    /// How the element appears and disappears, each moved by its spring;
    /// a short fade when motion is reduced.
    /// A page across the whole window (`whole`) stops at its edge as it
    /// comes in: see `BernWholeMoveTransition`.
    func bernTransition(
        insertion: AnyTransition?, insertionMotion: BernMotion?,
        removal: AnyTransition?, removalMotion: BernMotion?, appear: BernAppear? = nil,
        delay: Double? = nil, whole: Bool = false
    ) -> some View {
        modifier(BernTransitionModifier(
            insertion: insertion, insertionMotion: insertionMotion,
            removal: removal, removalMotion: removalMotion, appear: appear, delay: delay, whole: whole))
    }

    /// One of the elements sharing `id` in a window: when one replaces
    /// another, it grows from where the other was, on `motion`.
    func bernHero(_ id: String, motion: BernMotion = BernMotion(period: 0.48, damping: 0.86)) -> some View {
        modifier(BernHero(id: id, motion: motion))
    }

    /// Lines of `height` points for text set at `size`: the extra over the
    /// font's own line goes between the lines and, halved, above the first
    /// and below the last, as CSS's line-height.
    func bernLineHeight(_ height: CGFloat, size: CGFloat) -> some View {
        #if os(macOS)
        let font = NSFont.systemFont(ofSize: size)
        let natural = font.ascender - font.descender + font.leading
        #else
        let natural = UIFont.systemFont(ofSize: size).lineHeight
        #endif
        let extra = max(0, height - natural)
        return lineSpacing(extra).padding(.vertical, extra / 2)
    }

    /// A form's or scroll view's entrance: see `BernScrollEntrance`.
    func bernScrollEntrance(motion: BernMotion, delay: Double) -> some View {
        modifier(BernScrollEntrance(motion: motion, delay: delay))
    }

    /// Where the shared elements of one window record their frames.
    func bernHeroRoot() -> some View {
        modifier(BernHeroRoot())
    }
}

/// A scroll view draws the background of the bar above it, the title bar
/// on macOS and the navigation bar elsewhere, in its own frame. It enters
/// by fading in only what lies below the top safe area, so that background
/// and the bar stay as they are. The scroll view itself never moves.
private struct BernScrollEntrance: ViewModifier {
    let motion: BernMotion
    let delay: Double
    @BernReducedMotion private var reduce
    @State private var shown = false

    func body(content: Content) -> some View {
        content
            .mask {
                GeometryReader { geometry in
                    VStack(spacing: 0) {
                        Color.black.frame(height: geometry.safeAreaInsets.top)
                        Color.black.opacity(shown ? 1 : 0)
                    }
                    .ignoresSafeArea()
                }
            }
            .onAppear {
                let animation = reduce || bernForcedReduceMotion
                    ? Animation.easeInOut(duration: 0.15) : motion.animation
                withAnimation(animation.delay(delay)) { shown = true }
            }
    }
}

// MARK: - Progress ring

/// `Progress(style: ring)`: how far `value` is of `total`, as an arc in the
/// accent from the top, clockwise, with round ends, `width` across and
/// `lineWidth` thick; at nothing yet, a dot at the top, so it is seen to
/// have started. It lies over what it rings, such as a symbol's own
/// circle, and takes no input.
struct BernProgressRing: View {
    let value: Double
    let total: Double
    let width: Double
    let lineWidth: Double
    let label: String?
    @Environment(\.bernAccent) private var accent

    var body: some View {
        let fraction = total > 0 ? min(max(value / total, 0), 1) : 0
        Circle()
            .trim(from: 0, to: max(fraction, 0.0001))
            .stroke(accent ?? .accentColor, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
            .rotationEffect(.degrees(-90))
            .padding(lineWidth / 2)
            .frame(width: width, height: width)
            .animation(.easeOut(duration: 0.25), value: fraction)
            .allowsHitTesting(false)
            .accessibilityElement()
            .accessibilityLabel(SwiftUI.Text(verbatim: label ?? ""))
            .accessibilityValue(SwiftUI.Text(verbatim: "\(Int((fraction * 100).rounded()))%"))
    }
}

// MARK: - Whole-window pages

private struct BernWindowInsetsKey: EnvironmentKey {
    static let defaultValue = EdgeInsets()
}

extension EnvironmentValues {
    /// How far the window's bars reach in, such as a phone's status bar and
    /// home indicator.
    var bernWindowInsets: EdgeInsets {
        get { self[BernWindowInsetsKey.self] }
        set { self[BernWindowInsetsKey.self] = newValue }
    }
}

extension View {
    /// Where a window measures its bars, for the pages moving across it.
    func bernWindowInsetsRoot() -> some View {
        modifier(BernWindowInsetsRoot())
    }

    /// A page moving across the whole window: see `BernWholeWindow`.
    func bernWholeWindow() -> some View {
        modifier(BernWholeWindow())
    }
}

/// The window's bars, measured on a layer under them that never moves.
private struct BernWindowInsetsRoot: ViewModifier {
    @State private var insets = EdgeInsets()

    func body(content: Content) -> some View {
        content
            .environment(\.bernWindowInsets, insets)
            .background {
                Color.clear
                    .ignoresSafeArea(.container)
                    .onGeometryChange(for: EdgeInsets.self) { $0.safeAreaInsets } action: { insets = $0 }
            }
    }
}

/// A page that moves in or out across the window, as a sheet comes up,
/// fills the window under its bars and keeps its content out from under
/// them itself. Laid out within the bars, it would move only its own
/// height, leaving what it draws under the bars on screen at the end; and
/// what it draws there would come and go on the way, as whether it
/// reaches the bars is decided where it stands at each moment.
private struct BernWholeWindow: ViewModifier {
    @Environment(\.bernWindowInsets) private var insets

    func body(content: Content) -> some View {
        content
            .safeAreaPadding(insets)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .ignoresSafeArea(.container)
    }
}

/// A page across the whole window moving in from or out to `edge`: rendered
/// through `visualEffect` so painted coordinates never alter layout or which
/// safe areas the page reaches, while Core Animation composites the translation
/// at native display refresh rate.
@available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *)
private struct BernWholeMoveTransition: Transition {
    let edge: Edge
    let distanceFactor: Double

    func body(content: Content, phase: TransitionPhase) -> some View {
        content.visualEffect { content, proxy in
            let offset = phase.isIdentity ? CGSize.zero : bernAway(edge, size: proxy.size, by: distanceFactor)
            return content.offset(offset)
        }
        .ignoresSafeArea(.container)
    }
}

/// `by` times `size` away beyond `edge`.
nonisolated private func bernAway(_ edge: Edge, size: CGSize, by fraction: Double) -> CGSize {
    switch edge {
    case .top: CGSize(width: 0, height: -size.height * fraction)
    case .bottom: CGSize(width: 0, height: size.height * fraction)
    case .leading: CGSize(width: -size.width * fraction, height: 0)
    case .trailing: CGSize(width: size.width * fraction, height: 0)
    }
}

extension AnyTransition {
    /// In from `edge` across the whole window without overshooting past it.
    static func bernWholeMoveIn(edge: Edge) -> AnyTransition {
        if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            return AnyTransition(BernWholeMoveTransition(edge: edge, distanceFactor: 1.0))
        }
        return .move(edge: edge)
    }

    /// Out to a tenth of its size past `edge`, so the spring tail passes off
    /// screen instead of lingering at the edge.
    static func bernWholeMoveOut(edge: Edge) -> AnyTransition {
        if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            return AnyTransition(BernWholeMoveTransition(edge: edge, distanceFactor: 1.1))
        }
        return .move(edge: edge)
    }
}

private struct BernHeroScopesKey: EnvironmentKey {
    static let defaultValue: Set<UUID> = []
}

private struct BernTransitionExitingKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var bernHeroScopes: Set<UUID> {
        get { self[BernHeroScopesKey.self] }
        set { self[BernHeroScopesKey.self] = newValue }
    }

    var bernTransitionExiting: Bool {
        get { self[BernTransitionExitingKey.self] }
        set { self[BernTransitionExitingKey.self] = newValue }
    }
}

@available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *)
private struct BernHeroScopeModifier: ViewModifier {
    let scope: UUID
    let exiting: Bool
    @Environment(\.bernHeroScopes) private var parentScopes

    func body(content: Content) -> some View {
        content
            .environment(\.bernHeroScopes, parentScopes.union([scope]))
            .environment(\.bernTransitionExiting, exiting)
            #if os(macOS)
            .background(BernHeroScopeExitProbe(scope: scope, exiting: exiting))
            #endif
    }
}

@available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *)
private struct BernRemovalExitSignal: Transition {
    let scope = UUID()

    func body(content: Content, phase: TransitionPhase) -> some View {
        content
            .allowsHitTesting(phase != .didDisappear)
            .modifier(BernHeroScopeModifier(scope: scope, exiting: phase == .didDisappear))
    }
}

private struct BernTransitionModifier: ViewModifier {
    let insertion: AnyTransition?
    let insertionMotion: BernMotion?
    let removal: AnyTransition?
    let removalMotion: BernMotion?
    /// The appearing, for when a staggering container sets the turns.
    let appear: BernAppear?
    let delay: Double?
    let whole: Bool
    @BernReducedMotion private var reduce
    @Environment(\.bernStagger) private var stagger

    private func tracked(_ base: AnyTransition) -> AnyTransition {
        guard removal != nil else { return base }
        if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            return AnyTransition(BernRemovalExitSignal()).combined(with: base)
        }
        return base
    }

    func body(content: Content) -> some View {
        let effectiveInsertionMotion = whole && appear?.isMove == true
            ? insertionMotion.map { BernMotion(period: $0.period, damping: max($0.damping, 1.0)) }
            : insertionMotion
        if let appear, stagger != nil || delay != nil || appear.entersItself {
            content
                .modifier(BernEntrance(appear: appear, motion: effectiveInsertionMotion, clock: stagger, delay: delay))
                .transition(tracked(.asymmetric(
                    insertion: .identity,
                    removal: (removal ?? .identity).animation(removalMotion?.animation))))
        } else if reduce || bernForcedReduceMotion {
            content.transition(tracked(.opacity.animation(.easeInOut(duration: 0.15))))
        } else {
            content.transition(tracked(.asymmetric(
                insertion: (insertion ?? .identity).animation(effectiveInsertionMotion?.animation),
                removal: (removal ?? .identity).animation(removalMotion?.animation))))
        }
    }
}

/// Where each shared element of a window was last laid out, in window
/// coordinates, so the one replacing it knows where to grow from.
@MainActor
final class BernHeroFrames {
    var last: [String: CGRect] = [:]
    var stack: [String: [CGRect]] = [:]
    /// How many elements of each id are on screen, and when the last one
    /// of an id went away.
    var mounted: [String: Int] = [:]
    var departed: [String: Date] = [:]

    /// The frame of the element an element of `id` appearing now replaces:
    /// one still on screen or gone in the last half second. An element
    /// that only comes back, such as a list row scrolled back into view,
    /// replaces nothing.
    func replaced(_ id: String) -> CGRect? {
        let recent = mounted[id, default: 0] > 0
            || departed[id].map { -$0.timeIntervalSinceNow < 0.5 } == true
        return recent ? last[id] : nil
    }
}

private struct BernHeroFramesKey: EnvironmentKey {
    static let defaultValue: BernHeroFrames? = nil
}

extension EnvironmentValues {
    var bernHeroFrames: BernHeroFrames? {
        get { self[BernHeroFramesKey.self] }
        set { self[BernHeroFramesKey.self] = newValue }
    }
}

private struct BernHeroRoot: ViewModifier {
    @State private var frames = BernHeroFrames()

    func body(content: Content) -> some View {
        content.environment(\.bernHeroFrames, frames)
    }
}

/// The element replacing another of the same id grows from where that one
/// was. `matchedGeometryEffect` would change their layout on the way, and
/// a split view laid out like that on macOS loses its toolbar safe area for
/// good, its columns ending up under the title bar. On macOS a picture of
/// the two flies above the window instead (`BernViewHero`). Elsewhere the
/// replacing element is first laid out untouched and unseen, then drawn
/// moved and scaled onto the other's frame, springing back to its own;
/// its layout never changes.
private struct BernHero: ViewModifier {
    let id: String
    let motion: BernMotion
    @Environment(\.bernHeroFrames) private var frames
    @Environment(\.bernTransitionExiting) private var exiting
    @BernReducedMotion private var reduce
    @State private var scale = CGSize(width: 1, height: 1)
    @State private var offset = CGSize.zero
    @State private var ownFrame = CGRect.zero
    @State private var measured = false
    @State private var shown = false

    func body(content: Content) -> some View {
        #if os(macOS)
        content.modifier(BernViewHero(id: id, motion: motion))
        #else
        if let frames, !(reduce || bernForcedReduceMotion) {
            // An element with one to replace waits for its first layout.
            let waiting = !shown && (measured || frames.replaced(id) != nil)
            content
                .scaleEffect(x: scale.width, y: scale.height)
                .offset(offset)
                .opacity(waiting ? 0 : 1)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { grow(to: $0) }
                .onChange(of: exiting) { _, isExiting in
                    guard isExiting, measured, ownFrame.width > 0, ownFrame.height > 0,
                          let list = frames.stack[id], list.count >= 2
                    else { return }
                    let target = list[list.count - 2]
                    withAnimation(motion.animation) {
                        scale = CGSize(width: target.width / ownFrame.width, height: target.height / ownFrame.height)
                        offset = CGSize(width: target.midX - ownFrame.midX, height: target.midY - ownFrame.midY)
                    }
                }
                .onDisappear {
                    guard measured else { return }
                    frames.mounted[id, default: 1] -= 1
                    frames.stack[id]?.removeAll { $0 == ownFrame }
                    if let remaining = frames.stack[id]?.last {
                        frames.last[id] = remaining
                    }
                    frames.departed[id] = Date()
                }
        } else {
            content
        }
        #endif
    }

    /// After the first layout, start on the frame of the element it
    /// replaces and spring to its own.
    private func grow(to frame: CGRect) {
        guard let frames else { return }
        let previous = measured ? nil : frames.replaced(id)
        ownFrame = frame
        frames.last[id] = frame
        guard !measured else { return }
        measured = true
        frames.mounted[id, default: 0] += 1
        frames.stack[id, default: []].append(frame)
        guard let previous, frame.width > 0, frame.height > 0, previous != frame else {
            shown = true
            return
        }
        var still = Transaction()
        still.disablesAnimations = true
        DispatchQueue.main.async {
            withTransaction(still) {
                scale = CGSize(width: previous.width / frame.width, height: previous.height / frame.height)
                offset = CGSize(width: previous.midX - frame.midX, height: previous.midY - frame.midY)
                shown = true
            }
            DispatchQueue.main.async {
                withAnimation(motion.animation) {
                    scale = CGSize(width: 1, height: 1)
                    offset = .zero
                }
            }
        }
    }
}

/// Images travel above the native split-view columns on macOS. Other
/// Apple platforms retain SwiftUI's shared-element implementation.
struct BernPictureHero: ViewModifier {
    let id: String?
    let picture: BernPicture?
    let fit: BernImageFit
    let corner: CGFloat
    let motion: BernMotion
    @BernReducedMotion private var reduce
    @Environment(BernWindowContext.self) private var window
    @Environment(\.bernHeroScopes) private var heroScopes
    @Environment(\.bernTransitionExiting) private var exiting
    @Environment(\.bernInert) private var inert
    @State private var flying = false
    @State private var entered = false

    func body(content: Content) -> some View {
        if let id {
            #if os(macOS)
            let reduced = reduce || bernForcedReduceMotion
            // Due to fly in from an element still on screen: hidden from
            // the first frame, not shown in place for a frame before.
            let awaiting = !entered && !reduced && window.platform.nsWindow.map {
                BernWindowImageHeroes.forWindow($0).expects(id)
            } == true
            let willFlyBack = exiting && !reduced && window.platform.nsWindow.map {
                BernWindowImageHeroes.forWindow($0).isFlyingOrLayered(id)
            } == true
            let hidden = flying || awaiting || willFlyBack
            content
                .opacity(hidden ? 0 : 1)
                .animation(nil, value: hidden)
                .background(BernPictureHeroProbe(id: id, scopes: heroScopes, picture: picture, fit: fit,
                    corner: corner, motion: motion, reduced: reduced, exiting: exiting, inert: inert,
                    visibility: { hidden in
                        var transaction = Transaction()
                        transaction.disablesAnimations = true
                        withTransaction(transaction) { flying = hidden }
                    },
                    entered: {
                        var transaction = Transaction()
                        transaction.disablesAnimations = true
                        withTransaction(transaction) { entered = true }
                    }))
            #else
            content.bernHero(id)
            #endif
        } else {
            content
        }
    }
}

// MARK: - Drawing

/// A band of a pattern: `width` points of `color`, or a gap when `color`
/// is nil.
struct BernBand: Sendable {
    let color: BernColor?
    let width: Double
    let opacity: Double
}

/// A woven check: the bands repeat across and down, and their colors add
/// up where they cross; `twill` lays fine diagonal lines over it.
struct BernPatternDef: Sendable {
    let bands: [BernBand]
    let twill: Bool
}

/// What `Canvas` children draw, in canvas points.
enum BernDraw {
    static func shape(
        _ context: inout GraphicsContext, _ kind: String, _ rect: CGRect, corner: Double,
        fill: BernColor?, fade: String? = nil, stroke: BernColor?, strokeWidth: Double,
        dash: [Double] = [], opacity: Double
    ) {
        let path: Path
        switch kind {
        case "rounded":
            path = Path(roundedRect: rect, cornerRadius: corner, style: .continuous)
        case "capsule":
            path = Path(
                roundedRect: rect, cornerRadius: min(rect.width, rect.height) / 2,
                style: .continuous)
        case "ellipse":
            path = Path(ellipseIn: rect)
        default:
            path = Path(rect)
        }
        var layer = context
        layer.opacity = opacity
        if fill != nil || stroke == nil {
            let color = (fill ?? .role("fill.strong")).color
            if let fade {
                // The fill fades out toward the named edge.
                let (start, end): (CGPoint, CGPoint) = switch fade {
                case "up": (CGPoint(x: rect.midX, y: rect.maxY), CGPoint(x: rect.midX, y: rect.minY))
                case "left": (CGPoint(x: rect.maxX, y: rect.midY), CGPoint(x: rect.minX, y: rect.midY))
                case "right": (CGPoint(x: rect.minX, y: rect.midY), CGPoint(x: rect.maxX, y: rect.midY))
                default: (CGPoint(x: rect.midX, y: rect.minY), CGPoint(x: rect.midX, y: rect.maxY))
                }
                layer.fill(
                    path,
                    with: .linearGradient(
                        Gradient(colors: [color, color.opacity(0)]), startPoint: start, endPoint: end))
            } else {
                layer.fill(path, with: .color(color))
            }
        }
        if let stroke {
            layer.stroke(
                path, with: .color(stroke.color),
                style: StrokeStyle(lineWidth: strokeWidth, dash: dash.map { CGFloat($0) }))
        }
    }

    /// Values across the full width, scaled so `max` (or the largest
    /// value) reaches the top.
    static func series(
        _ context: inout GraphicsContext, _ size: CGSize, values: [Double], max top: Double?,
        area: Bool, fill: BernColor?, stroke: BernColor?, strokeWidth: Double, opacity: Double
    ) {
        guard !values.isEmpty else { return }
        let peak = top ?? values.max() ?? 1
        let scale = peak > 0 ? peak : 1
        let step = values.count > 1 ? size.width / Double(values.count - 1) : 0
        let points = values.enumerated().map { index, value in
            CGPoint(
                x: values.count > 1 ? Double(index) * step : size.width / 2,
                y: size.height - size.height * Swift.min(Swift.max(value / scale, 0), 1))
        }
        var line = Path()
        line.addLines(points)
        var layer = context
        layer.opacity = opacity
        let style = StrokeStyle(lineWidth: strokeWidth, lineCap: .round, lineJoin: .round)
        if area {
            var shape = line
            shape.addLine(to: CGPoint(x: points[points.count - 1].x, y: size.height))
            shape.addLine(to: CGPoint(x: points[0].x, y: size.height))
            shape.closeSubpath()
            layer.fill(shape, with: .color((fill ?? .role("accent")).color))
            if let stroke {
                layer.stroke(line, with: .color(stroke.color), style: style)
            }
        } else {
            layer.stroke(line, with: .color((stroke ?? .role("accent")).color), style: style)
        }
    }

    static func pattern(
        _ context: inout GraphicsContext, _ size: CGSize, _ pattern: BernPatternDef,
        opacity: Double
    ) {
        let sett = pattern.bands.reduce(0) { $0 + Swift.max($1.width, 0) }
        guard sett > 0 else { return }
        var layer = context
        layer.opacity = opacity
        for across in [true, false] {
            let extent = across ? size.width : size.height
            var offset = 0.0
            while offset < extent {
                for band in pattern.bands where band.width > 0 {
                    if let color = band.color {
                        let rect = across
                            ? CGRect(x: offset, y: 0, width: band.width, height: size.height)
                            : CGRect(x: 0, y: offset, width: size.width, height: band.width)
                        layer.fill(Path(rect), with: .color(color.color.opacity(band.opacity)))
                    }
                    offset += band.width
                    if offset >= extent { break }
                }
            }
        }
        if pattern.twill {
            var lines = Path()
            var start = -size.height
            while start < size.width {
                lines.move(to: CGPoint(x: start, y: size.height))
                lines.addLine(to: CGPoint(x: start + size.height, y: 0))
                start += 3
            }
            layer.stroke(lines, with: .color(Color.primary.opacity(0.05)), lineWidth: 0.5)
        }
    }
}

// MARK: - Ruby text

/// Public ranges count Unicode scalars, never UTF-16 code units or ruby glyphs.
/// Reject malformed, overlapping and out-of-bounds ranges before Core Text sees them.
struct BernRubySpan: Equatable, Sendable {
    var range: NSRange
    var scalars: Range<Int>
    var reading: String

    private struct ParseKey: Hashable {
        let text: String
        let json: String
    }

    private static let parseLock = NSLock()
    private nonisolated(unsafe) static var parseCache: [ParseKey: [BernRubySpan]] = [:]
    private nonisolated(unsafe) static var parseOrder: [ParseKey] = []

    static func parse(_ json: String, text: String) -> [BernRubySpan] {
        if json.isEmpty || json == "[]" { return [] }
        let key = ParseKey(text: text, json: json)
        if let cached = parseLock.withLock({ parseCache[key] }) { return cached }
        guard let data = json.data(using: .utf8),
              let rows = try? JSONSerialization.jsonObject(with: data) as? [[Any]] else { return [] }
        let offsets = scalarOffsets(text)
        var result: [BernRubySpan] = []
        for row in rows {
            guard row.count == 3, let start = row[0] as? NSNumber,
                  let end = row[1] as? NSNumber, let reading = row[2] as? String,
                  CFGetTypeID(start) != CFBooleanGetTypeID(), CFGetTypeID(end) != CFBooleanGetTypeID(),
                  start.doubleValue.isFinite, end.doubleValue.isFinite,
                  start.doubleValue.rounded() == start.doubleValue,
                  end.doubleValue.rounded() == end.doubleValue,
                  start.doubleValue >= 0, end.doubleValue < Double(offsets.count),
                  start.doubleValue < end.doubleValue, !reading.isEmpty else { continue }
            let s = start.intValue, e = end.intValue
            let a = offsets[s], b = offsets[e]
            let range = NSRange(location: a, length: b - a)
            guard !result.contains(where: { NSIntersectionRange($0.range, range).length > 0 }),
                  !(text as NSString).substring(with: range).contains(where: { $0.isNewline }) else { continue }
            result.append(BernRubySpan(range: range, scalars: s..<e, reading: reading))
        }
        let sorted = result.sorted { $0.range.location < $1.range.location }
        parseLock.withLock {
            if parseCache[key] == nil {
                parseOrder.append(key)
            }
            parseCache[key] = sorted
            while parseOrder.count > 256 {
                let oldest = parseOrder.removeFirst()
                parseCache.removeValue(forKey: oldest)
            }
        }
        return sorted
    }

    static func scalarOffsets(_ text: String) -> [Int] {
        var offsets = [0]
        for scalar in text.unicodeScalars { offsets.append(offsets.last! + (scalar.value > 0xFFFF ? 2 : 1)) }
        return offsets
    }
}

/// Empty ruby takes the original SwiftUI Text path, including its modifiers.
/// Core Text supplies the same shaping and annotation layout on older systems.
struct BernRubyText<Plain: View>: View, Animatable {
    let text: String
    let ruby: String
    nonisolated var size: CGFloat?
    nonisolated let style: String
    nonisolated let weight: String
    nonisolated let bold: Bool
    let color: Color
    let lineHeight: CGFloat?
    let lines: Int?
    let mark: Color?
    let lit: @MainActor () -> Double
    let path: @MainActor () -> String
    let clock: @MainActor () -> Double
    let since: @MainActor () -> Double
    var fontFamily: String = ""
    var align: TextAlignment = .leading
    @ViewBuilder var plain: () -> Plain
    #if os(macOS) || os(watchOS)
    @Environment(\.self) private var environment
    #endif
    @Environment(\.dynamicTypeSize) private var dynamicTypeSize
    @Environment(\.bernFontFamily) private var envFontFamily
    nonisolated var animatedWeight: CGFloat? = nil

    // The glyphs and their measured bounds must use the same interpolated font.
    // Otherwise Canvas draws the destination font inside the old animated height.
    nonisolated var animatableData: AnimatablePair<CGFloat, CGFloat> {
        get { AnimatablePair(size ?? 0, resolvedWeight) }
        set {
            size = newValue.first == 0 ? nil : max(1, newValue.first)
            animatedWeight = newValue.second
        }
    }

    nonisolated private var resolvedWeight: CGFloat {
        if let animatedWeight { return animatedWeight }
        #if os(macOS)
        typealias Weight = NSFont.Weight
        #else
        typealias Weight = UIFont.Weight
        #endif
        let weights: [String: Weight] = ["ultralight": .ultraLight, "thin": .thin, "light": .light,
            "medium": .medium, "semibold": .semibold, "bold": .bold, "heavy": .heavy, "black": .black]
        return (bold ? Weight.bold : (weights[weight] ?? (style == "headline" ? .semibold : .regular))).rawValue
    }

    var body: some View {
        let spans = BernRubySpan.parse(ruby, text: text)
        if spans.isEmpty {
            plain()
        } else {
            let document = BernRubyDocument(text: text, spans: spans, font: nativeFont,
                                            lineHeight: lineHeight, limit: lines, align: align)
            let number = lit()
            let route = BernLitRoute(number >= 0 ? path() : "")
            let clock = clock(), since = since()
            BernRubyLayout(document: document) {
                if route.isEmpty || since <= 0 {
                    let place = route.isEmpty ? number : route.place(at: clock)
                    rubyInk(document: document, place: place)
                } else {
                    TimelineView(.animation) { timeline in
                        let place = route.place(at: clock + timeline.date.timeIntervalSince1970 - since)
                        rubyInk(document: document, place: place)
                    }
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Text(verbatim: text))
        }
    }

    @ViewBuilder private func rubyInk(document: BernRubyDocument, place: Double) -> some View {
        #if os(macOS) || os(watchOS)
        Canvas { graphics, size in
            let layout = document.layout(width: size.width, color: color.resolve(in: environment).cgColor)
            graphics.withCGContext { context in
                layout.draw(in: context, mark: mark?.resolve(in: environment).cgColor, lit: place)
            }
        }
        #else
        // SwiftUI resolves tint in this view's complete environment. On older
        // systems UIColor(Color).cgColor loses semantic colors before Core Text
        // sees them; changing UIKit's current traits cannot recover that context.
        ZStack(alignment: .topLeading) {
            if let mark {
                BernRubyInk(document: document, lit: -1, marks: true).tint(mark)
            }
            BernRubyInk(document: document, lit: place, marks: false).tint(color)
        }
        #endif
    }

    private var resolvedFontFamily: String {
        let local = fontFamily.trimmingCharacters(in: .whitespacesAndNewlines)
        if !local.isEmpty { return local }
        if style == "code" { return "" }
        return envFontFamily.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var nativeFont: CTFont {
        // Reading this environment value invalidates layout when accessibility size changes.
        let _ = dynamicTypeSize
        let customFamily = resolvedFontFamily
        #if os(macOS)
        let styles: [String: NSFont.TextStyle] = [
            "large_title": .largeTitle, "title": .title1, "title2": .title2, "title3": .title3,
            "headline": .headline, "subheadline": .subheadline, "callout": .callout,
            "footnote": .footnote, "caption": .caption1, "caption2": .caption2, "code": .callout]
        let pointSize = size ?? NSFont.preferredFont(forTextStyle: styles[style] ?? .body).pointSize
        let w = NSFont.Weight(rawValue: resolvedWeight)
        if !customFamily.isEmpty {
            let weightedDesc = NSFontDescriptor(fontAttributes: [
                .family: customFamily,
                .traits: [NSFontDescriptor.TraitKey.weight: w],
            ])
            if let custom = NSFont(descriptor: weightedDesc, size: pointSize) {
                return custom as CTFont
            }
            let baseDesc = NSFontDescriptor(fontAttributes: [.family: customFamily])
            if let custom = NSFont(descriptor: baseDesc, size: pointSize) {
                return custom as CTFont
            }
            if let custom = NSFont(name: customFamily, size: pointSize) {
                return custom as CTFont
            }
        }
        let font = style == "code" ? NSFont.monospacedSystemFont(ofSize: pointSize, weight: w) : NSFont.systemFont(ofSize: pointSize, weight: w)
        #else
        // SwiftUI's tvOS large title is 68 pt. UIKit has no largeTitle style;
        // its title1 is 76 pt and must not stand in for the SwiftUI style.
        #if os(tvOS)
        let largeTitleSize: CGFloat = 68
        #elseif os(watchOS)
        let largeTitleSize: CGFloat = 24
        #else
        let largeTitleSize = UIFont.preferredFont(forTextStyle: .largeTitle).pointSize
        #endif
        let styles: [String: UIFont.TextStyle] = [
            "title": .title1, "title2": .title2, "title3": .title3,
            "headline": .headline, "subheadline": .subheadline, "callout": .callout,
            "footnote": .footnote, "caption": .caption1, "caption2": .caption2, "code": .callout]
        let pointSize = size ?? (style == "large_title" ? largeTitleSize : UIFont.preferredFont(forTextStyle: styles[style] ?? .body).pointSize)
        let w = UIFont.Weight(rawValue: resolvedWeight)
        if !customFamily.isEmpty {
            let familyDesc = UIFontDescriptor(fontAttributes: [.family: customFamily])
            if !familyDesc.matchingFontDescriptors(withMandatoryKeys: [.family]).isEmpty {
                let weightedDesc = UIFontDescriptor(fontAttributes: [
                    .family: customFamily,
                    .traits: [UIFontDescriptor.TraitKey.weight: w],
                ])
                return UIFont(descriptor: weightedDesc, size: pointSize) as CTFont
            }
            if let custom = UIFont(name: customFamily, size: pointSize) {
                return custom as CTFont
            }
        }
        let font = style == "code" ? UIFont.monospacedSystemFont(ofSize: pointSize, weight: w) : UIFont.systemFont(ofSize: pointSize, weight: w)
        #endif
        // Bridge the actual system font. Recreating it from its private name
        // loses its descriptor, including the weight and CJK fallback cascade.
        return font as CTFont
    }
}

#if !os(macOS) && !os(watchOS)
/// Keep native text shaping intact, including ruby and color glyphs. SwiftUI's
/// native-view bridge supplies the resolved color through tintColor, without
/// inspecting Color providers or rasterizing SwiftUI to discover a color.
private struct BernRubyInk: UIViewRepresentable {
    let document: BernRubyDocument
    let lit: Double
    let marks: Bool

    func makeUIView(context: Context) -> BernRubyInkView {
        let view = BernRubyInkView()
        view.isOpaque = false
        view.backgroundColor = .clear
        view.isUserInteractionEnabled = false
        view.tintAdjustmentMode = .normal
        view.contentMode = .redraw
        return view
    }

    func updateUIView(_ view: BernRubyInkView, context: Context) {
        let same = view.lastText == document.text
            && view.lastSpans == document.spans
            && view.lastFont.map { CFEqual($0, document.font) } == true
            && view.lastLineHeight == document.lineHeight
            && view.lastLimit == document.limit
            && view.lastAlign == document.align
            && view.lastLit == lit
            && view.lastMarks == marks
        view.document = document
        view.lit = lit
        view.marks = marks
        if !same {
            view.lastText = document.text
            view.lastSpans = document.spans
            view.lastFont = document.font
            view.lastLineHeight = document.lineHeight
            view.lastLimit = document.limit
            view.lastAlign = document.align
            view.lastLit = lit
            view.lastMarks = marks
            view.setNeedsDisplay()
        }
    }
}

private final class BernRubyInkView: UIView {
    var document: BernRubyDocument?
    var lit: Double = -1
    var marks = false
    var lastText: String?
    var lastSpans: [BernRubySpan]?
    var lastFont: CTFont?
    var lastLineHeight: CGFloat?
    var lastLimit: Int?
    var lastAlign: TextAlignment?
    var lastLit: Double?
    var lastMarks: Bool?

    override func tintColorDidChange() {
        super.tintColorDidChange()
        setNeedsDisplay()
    }

    override func traitCollectionDidChange(_ previous: UITraitCollection?) {
        super.traitCollectionDidChange(previous)
        setNeedsDisplay()
    }

    override func draw(_ rect: CGRect) {
        guard let document, let context = UIGraphicsGetCurrentContext() else { return }
        let color = tintColor.resolvedColor(with: traitCollection).cgColor
        let layout = document.layout(width: bounds.width, color: color)
        if marks {
            layout.drawMarks(in: context, color: color)
        } else {
            layout.draw(in: context, mark: nil, lit: lit)
        }
    }
}
#endif

/// A single shaped paragraph, not a row of independently laid-out characters.
/// CTFont is an immutable, thread-safe Core Text handle without a Sendable annotation.
struct BernRubyDocument: @unchecked Sendable {
    let text: String
    let spans: [BernRubySpan]
    let font: CTFont
    let lineHeight: CGFloat?
    let limit: Int?
    var align: TextAlignment = .leading

    private struct LayoutEntry: @unchecked Sendable {
        let text: String
        let spans: [BernRubySpan]
        let font: CTFont
        let lineHeight: CGFloat?
        let limit: Int?
        let align: TextAlignment
        let width: CGFloat
        let color: CGColor
        let drawing: BernRubyDrawing
    }

    private static let layoutLock = NSLock()
    private nonisolated(unsafe) static var layoutCache: [LayoutEntry] = []

    func layout(width proposed: CGFloat, color: CGColor = CGColor(gray: 0, alpha: 1)) -> BernRubyDrawing {
        let width = proposed.isFinite ? max(1, proposed) : 1_000_000
        if let hit = Self.layoutLock.withLock({
            Self.layoutCache.first {
                $0.width == width
                    && $0.lineHeight == lineHeight
                    && $0.limit == limit
                    && $0.align == align
                    && $0.text == text
                    && $0.spans == spans
                    && CFEqual($0.font, font)
                    && CFEqual($0.color, color)
            }?.drawing
        }) {
            return hit
        }
        // Shape the base paragraph directly without CTRubyAnnotation: Core Text
        // splits fallback fonts into separate CTRuns before resolving ruby
        // attributes and attaches a multi-run annotation to a single fallback
        // run, inflating inter-glyph advances and miscentering the reading.
        let attributed = NSAttributedString(string: text, attributes: [
            NSAttributedString.Key(kCTFontAttributeName as String): font,
            NSAttributedString.Key(kCTForegroundColorAttributeName as String): color])
        let typesetter = CTTypesetterCreateWithAttributedString(attributed)
        let rubyPointSize = max(1, CTFontGetSize(font) * 0.45)
        let defaultRubyFont = CTFontCreateCopyWithAttributes(font, rubyPointSize, nil, nil)
        let defaultRubyDescent = CTFontGetDescent(defaultRubyFont)
        var rows: [BernRubyDrawing.Row] = []
        var start = 0
        var y: CGFloat = 0
        var measuredWidth: CGFloat = 0
        let offsets = BernRubySpan.scalarOffsets(text)
        while start < attributed.length && rows.count < (limit ?? Int.max) {
            let suggested = CTTypesetterSuggestLineBreak(typesetter, start, Double(width))
            let count = suggested > 0 ? suggested : (text as NSString).rangeOfComposedCharacterSequence(at: start).length
            let end = min(attributed.length, start + count)
            var line = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: end - start))
            var visibleEnd = end
            if rows.count + 1 == limit && end < attributed.length {
                // Build the remaining text and truncate it with a tagged ellipsis
                // token so the ellipsis never acquires a source character index.
                let remaining = CTTypesetterCreateLine(typesetter, CFRange(location: start, length: attributed.length - start))
                let token = CTLineCreateWithAttributedString(NSAttributedString(string: "…", attributes: [
                    NSAttributedString.Key(kCTFontAttributeName as String): font,
                    NSAttributedString.Key(kCTForegroundColorAttributeName as String): color,
                    NSAttributedString.Key("BernRubyTruncation"): true]))
                if let truncated = CTLineCreateTruncatedLine(remaining, Double(width), .end, token) {
                    line = truncated
                    visibleEnd = attributed.length
                }
            }
            var ascent: CGFloat = 0, descent: CGFloat = 0, leading: CGFloat = 0
            let advance = CGFloat(CTLineGetTypographicBounds(line, &ascent, &descent, &leading))
            let baseAscent = max(ascent, CTFontGetAscent(font))
            let range = NSRange(location: start, length: visibleEnd - start)
            let visible: [NSRange] = (CTLineGetGlyphRuns(line) as! [CTRun]).compactMap { run in
                let attributes = CTRunGetAttributes(run) as NSDictionary
                guard attributes["BernRubyTruncation"] == nil else { return nil }
                let runRange = CTRunGetStringRange(run)
                return NSRange(location: runRange.location, length: runRange.length)
            }
            var readings: [BernRubyDrawing.Reading] = []
            for span in spans where NSIntersectionRange(span.range, range).length > 0 {
                let slice = span.scalars.filter { index in
                    visible.contains(where: { NSLocationInRange(offsets[index], $0) })
                }
                guard let first = slice.first, let last = slice.last else { continue }
                let readingScalars = Array(span.reading.unicodeScalars)
                let rStart = readingScalars.count * (first - span.scalars.lowerBound) / span.scalars.count
                let rEnd = readingScalars.count * (last + 1 - span.scalars.lowerBound) / span.scalars.count
                guard rStart < rEnd else { continue }
                let sliceText = String(String.UnicodeScalarView(readingScalars[rStart..<rEnd]))
                var left = CGFloat.infinity, right = -CGFloat.infinity
                for index in slice {
                    let a = CTLineGetOffsetForStringIndex(line, offsets[index], nil)
                    let b = CTLineGetOffsetForStringIndex(line, offsets[index + 1], nil)
                    left = min(left, min(a, b))
                    right = max(right, max(a, b))
                }
                let spanWidth = right - left
                guard spanWidth > 0, left.isFinite, right.isFinite else { continue }
                func shapeReading(_ pointSize: CGFloat, font candidate: CTFont? = nil) -> (CTLine, CGFloat, CGFloat, CGFloat) {
                    let rFont = candidate ?? CTFontCreateCopyWithAttributes(font, pointSize, nil, nil)
                    let rLine = CTLineCreateWithAttributedString(NSAttributedString(string: sliceText, attributes: [
                        NSAttributedString.Key(kCTFontAttributeName as String): rFont,
                        NSAttributedString.Key(kCTForegroundColorAttributeName as String): color]))
                    var rAscent: CGFloat = 0, rDescent: CGFloat = 0
                    let rWidth = CGFloat(CTLineGetTypographicBounds(rLine, &rAscent, &rDescent, nil))
                    return (rLine, rWidth, rAscent, rDescent)
                }
                var (rLine, rWidth, rAscent, rDescent) = shapeReading(rubyPointSize, font: defaultRubyFont)
                if rWidth > spanWidth {
                    (rLine, rWidth, rAscent, rDescent) = shapeReading(max(1, rubyPointSize * spanWidth / rWidth))
                }
                guard rWidth > 0 else { continue }
                let scale = min(1, spanWidth / rWidth)
                let drawnWidth = rWidth * scale
                let rubyY = baseAscent + max(defaultRubyDescent, rDescent)
                ascent = max(ascent, rubyY + rAscent, CTFontGetAscent(font) + rubyPointSize + 1)
                readings.append(.init(line: rLine, x: left + (spanWidth - drawnWidth) / 2, y: rubyY, scale: scale))
            }
            if spans.contains(where: { NSIntersectionRange($0.range, range).length > 0 }) {
                ascent = max(ascent, CTFontGetAscent(font) + rubyPointSize + 1)
            }
            let natural = ascent + descent + leading
            let height = max(natural, lineHeight ?? natural)
            rows.append(.init(line: line, readings: readings, baseline: y + (height - natural) / 2 + ascent,
                              top: y, height: height, range: range, width: advance, visible: visible))
            measuredWidth = max(measuredWidth, advance)
            y += height
            start = end
        }
        let boxWidth = proposed.isFinite ? width : ceil(measuredWidth)
        if align != .leading {
            for index in rows.indices {
                switch align {
                case .leading: rows[index].xOffset = 0
                case .center: rows[index].xOffset = max(0, (boxWidth - rows[index].width) / 2)
                case .trailing: rows[index].xOffset = max(0, boxWidth - rows[index].width)
                }
            }
        }
        let drawing = BernRubyDrawing(rows: rows, offsets: offsets,
                                      size: CGSize(width: boxWidth, height: ceil(y)))
        Self.layoutLock.withLock {
            Self.layoutCache.append(LayoutEntry(
                text: text, spans: spans, font: font, lineHeight: lineHeight,
                limit: limit, align: align, width: width, color: color, drawing: drawing))
            if Self.layoutCache.count > 128 {
                Self.layoutCache.removeFirst()
            }
        }
        return drawing
    }
}

struct BernRubyDrawing: @unchecked Sendable {
    struct Reading {
        var line: CTLine
        var x: CGFloat
        var y: CGFloat
        var scale: CGFloat
    }
    struct Row {
        var line: CTLine
        var readings: [Reading]
        var baseline: CGFloat
        var top: CGFloat
        var height: CGFloat
        var range: NSRange
        var width: CGFloat
        var visible: [NSRange]
        var xOffset: CGFloat = 0

        var imageBounds: CGRect {
            var bounds = CTLineGetImageBounds(line, nil)
            for reading in readings {
                let ink = CTLineGetImageBounds(reading.line, nil)
                    .applying(CGAffineTransform(scaleX: reading.scale, y: 1))
                    .offsetBy(dx: reading.x, dy: reading.y)
                bounds = bounds.union(ink)
            }
            return bounds
        }
    }
    var rows: [Row]
    var offsets: [Int]
    var size: CGSize

    func drawMarks(in context: CGContext, color: CGColor) {
        context.saveGState()
        defer { context.restoreGState() }
        context.setFillColor(color)
        for row in rows {
            let band = CGRect(x: row.xOffset, y: row.baseline + 1, width: row.width, height: row.height * 0.15)
            context.addPath(CGPath(roundedRect: band, cornerWidth: band.height / 2, cornerHeight: band.height / 2, transform: nil))
            context.fillPath()
        }
    }

    func draw(in context: CGContext, mark: CGColor?, lit: Double) {
        context.saveGState()
        defer { context.restoreGState() }
        context.textMatrix = .identity
        if let mark { drawMarks(in: context, color: mark) }
        for row in rows {
            let xOffset = row.xOffset
            func drawLine(alpha: CGFloat) {
                context.saveGState()
                context.setAlpha(alpha)
                context.translateBy(x: xOffset, y: row.baseline)
                context.scaleBy(x: 1, y: -1)
                context.textPosition = .zero
                CTLineDraw(row.line, context)
                for reading in row.readings {
                    context.saveGState()
                    context.translateBy(x: reading.x, y: reading.y)
                    context.scaleBy(x: reading.scale, y: 1)
                    context.textPosition = .zero
                    CTLineDraw(reading.line, context)
                    context.restoreGState()
                }
                context.restoreGState()
            }
            guard lit >= 0 else { drawLine(alpha: 1); continue }
            // Map source scalar boundaries to shaped positions. Surrogate pairs,
            // ligatures and ruby do not add extra steps to the highlight clock.
            var intervals: [(CGFloat, CGFloat)] = []
            for index in 0..<(offsets.count - 1) where offsets[index] >= row.range.location && offsets[index] < NSMaxRange(row.range) {
                let fraction = min(1, max(0, lit - Double(index)))
                guard fraction > 0, row.visible.contains(where: { NSLocationInRange(offsets[index], $0) }) else { continue }
                let a = CTLineGetOffsetForStringIndex(row.line, offsets[index], nil)
                let b = CTLineGetOffsetForStringIndex(row.line, offsets[index + 1], nil)
                let edge = a + (b - a) * fraction
                let width = abs(edge - a)
                guard width > 0 else { continue }
                intervals.append((min(a, edge), max(a, edge)))
            }
            // Paint disjoint dim and bright regions. Drawing bright over dim would
            // increase the requested alpha of translucent text and color emoji.
            // Merge overlapping bidi/ligature intervals before taking the inverse.
            var merged: [(CGFloat, CGFloat)] = []
            for interval in intervals.sorted(by: { $0.0 < $1.0 }) {
                if let last = merged.last, interval.0 <= last.1 {
                    merged[merged.count - 1].1 = max(last.1, interval.1)
                } else {
                    merged.append(interval)
                }
            }
            guard !merged.isEmpty else { drawLine(alpha: 0.4); continue }
            let highlight = CGMutablePath()
            for interval in merged {
                highlight.addRect(CGRect(x: xOffset + interval.0, y: row.top, width: interval.1 - interval.0, height: row.height))
            }
            context.saveGState()
            context.addRect(context.boundingBoxOfClipPath)
            context.addPath(highlight)
            context.clip(using: .evenOdd)
            drawLine(alpha: 0.4)
            context.restoreGState()
            context.saveGState()
            context.addPath(highlight)
            context.clip()
            drawLine(alpha: 1)
            context.restoreGState()
        }
    }
}

private struct BernRubyLayout: Layout {
    let document: BernRubyDocument

    final class Cache {
        var text = ""
        var spans: [BernRubySpan] = []
        var font: CTFont?
        var lineHeight: CGFloat?
        var limit: Int?
        var align: TextAlignment = .leading
        var width: CGFloat?
        var size: CGSize = .zero
    }

    func makeCache(subviews: Subviews) -> Cache { Cache() }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        let width = proposal.width ?? .infinity
        let sameWidth = cache.width == width || (cache.width?.isInfinite == true && width.isInfinite)
        if sameWidth,
           cache.text == document.text,
           cache.spans == document.spans,
           cache.lineHeight == document.lineHeight,
           cache.limit == document.limit,
           cache.align == document.align,
           cache.font.map({ CFEqual($0, document.font) }) == true
        {
            return cache.size
        }
        let size = document.layout(width: width).size
        cache.text = document.text
        cache.spans = document.spans
        cache.font = document.font
        cache.lineHeight = document.lineHeight
        cache.limit = document.limit
        cache.align = document.align
        cache.width = width
        cache.size = size
        return size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        for view in subviews {
            view.place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(bounds.size))
        }
    }
}

// MARK: - Text marks

extension View {
    /// `Text(mark:)`: a capsule of the color under each line, from 74% to
    /// 98% of the line's height and 0.4 of a character past its end,
    /// behind the glyphs and outside the layout.
    func bernMark(_ color: BernColor) -> some View {
        modifier(BernMark(color: color))
    }
}

private struct BernMark: ViewModifier {
    let color: BernColor

    func body(content: Content) -> some View {
        if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, *) {
            content.textRenderer(BernMarkRenderer(color: color.color))
        } else {
            // Before text renderers there are no line positions: underline.
            content.underline(true, color: color.color)
        }
    }
}

@available(macOS 15, iOS 18, tvOS 18, watchOS 11, *)
private struct BernMarkRenderer: TextRenderer {
    let color: Color

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        for line in layout {
            let bounds = line.typographicBounds
            let rect = bounds.rect
            let em = bounds.ascent + bounds.descent
            let band = CGRect(
                x: rect.minX, y: rect.minY + rect.height * 0.74,
                width: rect.width + em * 0.4, height: rect.height * 0.24)
            context.fill(
                Path(roundedRect: band, cornerRadius: band.height / 2, style: .continuous),
                with: .color(color))
            context.draw(line)
        }
    }
}

extension View {
    /// `Text(lit:)`: lit as far as `lit`, into a character from its left.
    /// Read in here and not by the view around it, which would lay itself
    /// out again every time the value moves.
    func bernLitting(_ lit: @escaping @MainActor () -> Double) -> some View {
        modifier(BernLitting(lit: lit))
    }
}

private struct BernLitting: ViewModifier {
    let lit: @MainActor () -> Double

    func body(content: Content) -> some View {
        if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, *) {
            content.textRenderer(BernLitRenderer(lit: lit()))
        } else {
            content
        }
    }
}

#if os(macOS)
private typealias BernLitPlatformView = NSView
#elseif !os(watchOS)
private typealias BernLitPlatformView = UIView
#endif

/// `Text(lit_path:)`: seconds and characters, in order, apart by spaces. The
/// place moves evenly from each to the next, and stays at the first before
/// it and the last after it.
struct BernLitRoute: Equatable {
    private var points: [BernLitPoint] = []

    private struct BernLitPoint: Equatable {
        var second: Double
        var place: Double
    }

    init(_ path: String) {
        let numbers = path.split(separator: " ").compactMap { Double($0) }
        for at in stride(from: 0, to: numbers.count - 1, by: 2) {
            points.append(BernLitPoint(second: numbers[at], place: numbers[at + 1]))
        }
    }

    var isEmpty: Bool { points.isEmpty }

    /// The seconds and places it passes from `second` on, one at each whole
    /// character too: characters are not all as wide.
    func steps(from second: Double) -> [(second: Double, place: Double)] {
        var steps = [(second: second, place: place(at: second))]
        for index in points.indices.dropFirst() {
            let (from, to) = (points[index - 1], points[index])
            guard to.second > second else { continue }
            if from.second > second { steps.append((from.second, from.place)) }
            if to.place > from.place {
                var character = place(at: max(second, from.second)).rounded(.down) + 1
                while character < to.place {
                    let part = (character - from.place) / (to.place - from.place)
                    steps.append((from.second + (to.second - from.second) * part, character))
                    character += 1
                }
            }
            steps.append((to.second, to.place))
        }
        return steps
    }

    func place(at second: Double) -> Double {
        guard let first = points.first else { return 0 }
        guard second > first.second else { return first.place }
        for index in points.indices.dropFirst() where second < points[index].second {
            let (from, to) = (points[index - 1], points[index])
            return from.place + (to.place - from.place) * (second - from.second) / (to.second - from.second)
        }
        return points[points.count - 1].place
    }
}

/// A `Text` lit along `lit_path`: it moves every frame by itself, and state
/// only changes when the route or the clock does. `clock` is the second it
/// showed at `since`, in seconds since the Unix epoch; a `since` of zero
/// stands still. Where text renderers exist the lit text is a picture on a
/// layer, and Core Animation moves its edge off the main thread: a frame
/// costs this process nothing.
struct BernLitText: View {
    let text: String
    let lit: @MainActor () -> Double
    let path: @MainActor () -> String
    let clock: @MainActor () -> Double
    let since: @MainActor () -> Double
    #if !os(watchOS)
    @StateObject private var measured = BernLitMeasured()
    #endif

    var body: some View {
        let number = lit()
        let route = BernLitRoute(number >= 0 ? path() : "")
        if number < 0 {
            SwiftUI.Text(verbatim: text)
        } else if route.isEmpty {
            bernLit(text, number).bernLitting { number }
        } else {
            let (clock, since) = (clock(), since())
            if since <= 0 {
                let place = route.place(at: clock)
                if #available(macOS 15, iOS 18, tvOS 18, watchOS 11, *) {
                    SwiftUI.Text(verbatim: text).textRenderer(BernLitRenderer(lit: place))
                } else {
                    bernLit(text, place)
                }
            } else {
                #if os(watchOS)
                TimelineView(.animation(minimumInterval: 1.0 / 30)) { timeline in
                    let place = route.place(at: clock + timeline.date.timeIntervalSince1970 - since)
                    SwiftUI.Text(verbatim: text).textRenderer(BernLitRenderer(lit: place))
                }
                #else
                if #available(macOS 15, iOS 18, tvOS 18, *) {
                    SwiftUI.Text(verbatim: text)
                        .textRenderer(BernLitMeasure(measured: measured))
                        .opacity(0.4)
                        .overlay {
                            BernLitLayer(text: text, measured: measured, route: route, clock: clock, since: since)
                                .allowsHitTesting(false)
                        }
                } else {
                    TimelineView(.animation) { timeline in
                        bernLit(text, route.place(at: clock + timeline.date.timeIntervalSince1970 - since))
                    }
                }
                #endif
            }
        }
    }
}

/// A `Text` with `streaming`: newly appended characters fade in left-to-right
/// with a smooth cubic ease-out opacity transition while `streaming` holds.
/// Historical/static mounts (`streaming == false` on appear) and reduced-motion
/// environments render directly with zero animation overhead.
private struct BernStreamFadeSlice: Equatable {
    let start: Int
    let end: Int
    let bornAt: Double
}

struct BernStreamText: View {
    let content: String
    let markdown: Bool
    let streaming: Bool
    let baseColor: Color

    @BernReducedMotion private var reduce
    @State private var committedCount: Int = 0
    @State private var slices: [BernStreamFadeSlice] = []
    @State private var initialized: Bool = false
    @State private var cleanupToken: Int = 0
    @State private var animatingUntil: Double = 0

    private static let fadeDuration: Double = 0.28
    private static let sliceSize: Int = 3
    private static let staggerStep: Double = 0.016
    private static let maxBurstStagger: Double = 0.12

    private func parsedAttributed(_ source: String) -> AttributedString {
        markdown ? bernMarkdown(source) : AttributedString(source)
    }

    private func enqueueSlices(from start: Int, to end: Int, now: Double) {
        guard end > start else { return }
        slices.removeAll { now - $0.bornAt >= Self.fadeDuration }

        let totalNew = end - start
        let sliceCount = max(1, (totalNew + Self.sliceSize - 1) / Self.sliceSize)
        let step: Double = sliceCount > 1
            ? min(Self.staggerStep, Self.maxBurstStagger / Double(sliceCount - 1))
            : 0

        var cursor = start
        var idx = 0
        var latestEnd = animatingUntil
        while cursor < end {
            let next = min(end, cursor + Self.sliceSize)
            let bornAt = now + Double(idx) * step
            slices.append(BernStreamFadeSlice(start: cursor, end: next, bornAt: bornAt))
            latestEnd = max(latestEnd, bornAt + Self.fadeDuration)
            cursor = next
            idx += 1
        }
        animatingUntil = latestEnd

        cleanupToken += 1
        let token = cleanupToken
        let delayNs = UInt64(max(0.05, latestEnd - now + 0.05) * 1_000_000_000)
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: delayNs)
            guard cleanupToken == token else { return }
            slices.removeAll()
            animatingUntil = 0
        }
    }

    private func renderedText(base: AttributedString, now: Double) -> AttributedString {
        if reduce || slices.isEmpty {
            return base
        }
        let total = base.characters.count
        guard total > 0 else { return base }

        var output = base
        for slice in slices {
            let elapsed = now - slice.bornAt
            if elapsed >= Self.fadeDuration {
                continue
            }
            let s = min(slice.start, total)
            let e = min(slice.end, total)
            guard s < e else { continue }

            let alpha: Double
            if elapsed <= 0 {
                alpha = 0
            } else {
                let p = min(1.0, max(0.0, elapsed / Self.fadeDuration))
                alpha = 1.0 - pow(1.0 - p, 3.0)
            }

            let startIdx = output.characters.index(output.startIndex, offsetBy: s)
            let endIdx = output.characters.index(output.startIndex, offsetBy: e)
            var cursor = startIdx
            while cursor < endIdx {
                let runRange = output[cursor..<endIdx].runs.first?.range ?? (cursor..<endIdx)
                let clampedEnd = min(runRange.upperBound, endIdx)
                let seg = cursor..<clampedEnd
                if output[seg].link != nil {
                    output[seg].foregroundColor = Color.accentColor.opacity(alpha)
                } else {
                    output[seg].foregroundColor = baseColor.opacity(alpha)
                }
                if clampedEnd <= cursor { break }
                cursor = clampedEnd
            }
        }
        return output
    }

    private func handleAppear() {
        guard !initialized else { return }
        initialized = true
        let count = parsedAttributed(content).characters.count
        committedCount = count
        if streaming && !reduce && count > 0 {
            enqueueSlices(from: 0, to: count, now: Date.timeIntervalSinceReferenceDate)
        }
    }

    private func handleContentChange(_ newContent: String) {
        let count = parsedAttributed(newContent).characters.count
        if !initialized {
            initialized = true
            committedCount = count
            if streaming && !reduce && count > 0 {
                enqueueSlices(from: 0, to: count, now: Date.timeIntervalSinceReferenceDate)
            }
            return
        }
        if count < committedCount {
            committedCount = count
            slices = slices.compactMap { slice in
                guard slice.start < count else { return nil }
                return BernStreamFadeSlice(
                    start: slice.start,
                    end: min(slice.end, count),
                    bornAt: slice.bornAt
                )
            }
            return
        }
        if count > committedCount {
            if !reduce && (streaming || !slices.isEmpty) {
                enqueueSlices(
                    from: committedCount,
                    to: count,
                    now: Date.timeIntervalSinceReferenceDate
                )
            }
            committedCount = count
        }
    }

    var body: some View {
        let base = parsedAttributed(content)
        TimelineView(.animation(minimumInterval: 1.0 / 60.0, paused: slices.isEmpty || reduce)) { context in
            let now = context.date.timeIntervalSinceReferenceDate
            SwiftUI.Text(renderedText(base: base, now: now))
        }
        .onAppear(perform: handleAppear)
        .onChange(of: content) { _, newValue in
            handleContentChange(newValue)
        }
    }
}

#if !os(watchOS)
/// A line of text as `BernLitMeasure` found it: its bounds, and where each
/// glyph starts, then where the last ends.
struct BernLitGlyphs: Equatable {
    var bounds: CGRect
    var edges: [CGFloat]
}

/// Where the glyphs of a `Text` stand.
final class BernLitMeasured: ObservableObject, @unchecked Sendable {
    @Published var lines: [BernLitGlyphs] = []
    nonisolated(unsafe) var lastReported: [BernLitGlyphs] = []
}

/// Draws the text as it is, and tells where it stands.
@available(macOS 15, iOS 18, tvOS 18, *)
private struct BernLitMeasure: TextRenderer {
    let measured: BernLitMeasured

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        var lines: [BernLitGlyphs] = []
        for line in layout {
            var edges: [CGFloat] = []
            for run in line {
                for glyph in run {
                    let rect = glyph.typographicBounds.rect
                    if edges.isEmpty { edges.append(rect.minX) }
                    edges.append(rect.maxX)
                }
            }
            lines.append(BernLitGlyphs(bounds: line.typographicBounds.rect, edges: edges))
            context.draw(line)
        }
        let found = lines
        guard measured.lastReported != found else { return }
        measured.lastReported = found
        DispatchQueue.main.async { [measured] in
            if measured.lines != found { measured.lines = found }
        }
    }
}

/// The text as it is, on a layer shown only as far as it is lit.
@available(macOS 15, iOS 18, tvOS 18, *)
@MainActor
private final class BernLitSurface: BernLitPlatformView {
    /// What it shows, and what changes the picture.
    struct Shown {
        var text: String
        var lines: [BernLitGlyphs]
        var route: BernLitRoute
        var clock: Double
        var since: Double
        var environment: EnvironmentValues
    }

    var shown: Shown? {
        didSet { refresh() }
    }
    private let picture = CALayer()
    private let cuts = CALayer()
    /// What the picture is of, and what the cuts follow.
    private var drawn: (text: String, lines: [BernLitGlyphs], size: CGSize, dark: Bool, align: TextAlignment)?
    private var playing: (route: BernLitRoute, clock: Double, since: Double, width: CGFloat)?

    init() {
        super.init(frame: .zero)
        #if os(macOS)
        wantsLayer = true
        layer?.isGeometryFlipped = true
        layer?.addSublayer(picture)
        #else
        isUserInteractionEnabled = false
        backgroundColor = .clear
        layer.addSublayer(picture)
        #endif
        picture.mask = cuts
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { nil }

    #if os(macOS)
    override func layout() {
        super.layout()
        refresh()
    }
    #else
    override func layoutSubviews() {
        super.layoutSubviews()
        refresh()
    }
    #endif

    private func refresh() {
        guard let shown, bounds.width > 0, bounds.height > 0, !shown.lines.isEmpty else { return }
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        let dark = shown.environment.colorScheme == .dark
        let align = shown.environment.multilineTextAlignment
        let old = drawn
        if old?.text != shown.text || old?.lines != shown.lines || old?.size != bounds.size || old?.dark != dark || old?.align != align {
            let frameAlignment: Alignment = align == .center ? .center : align == .trailing ? .trailing : .leading
            let content = SwiftUI.Text(verbatim: shown.text)
                .environment(\.self, shown.environment)
                .frame(width: bounds.width, height: bounds.height, alignment: frameAlignment)
            let renderer = ImageRenderer(content: content)
            renderer.scale = shown.environment.displayScale
            renderer.isOpaque = false
            picture.contents = renderer.cgImage
            picture.contentsScale = shown.environment.displayScale
            picture.frame = bounds
            cuts.frame = bounds
            drawn = (shown.text, shown.lines, bounds.size, dark, align)
            playing = nil
        }
        let same = playing.map {
            $0.route == shown.route && $0.clock == shown.clock && $0.since == shown.since && $0.width == bounds.width
        }
        if same != true { play(shown) }
    }

    /// One rectangle per line of text, each as wide as it is lit, and if the
    /// clock runs, on their way along the route.
    private func play(_ shown: Shown) {
        playing = (shown.route, shown.clock, shown.since, bounds.width)
        cuts.sublayers?.forEach { $0.removeFromSuperlayer() }
        let now = shown.clock + (shown.since > 0 ? Date().timeIntervalSince1970 - shown.since : 0)
        let steps = shown.since > 0 ? shown.route.steps(from: now) : [(second: now, place: shown.route.place(at: now))]
        let length = (steps.last?.second ?? now) - now
        var before = 0.0
        for line in shown.lines {
            let glyphs = Double(line.edges.count - 1)
            let start = before
            before += glyphs
            let origin = line.edges.first ?? line.bounds.minX
            let width: (Double) -> CGFloat = { [bounds] place in
                let left = place - start
                if left <= 0 { return 0 }
                if left >= glyphs { return max(0, bounds.width - origin) }
                let whole = Int(left)
                return max(0, line.edges[whole] + (line.edges[whole + 1] - line.edges[whole]) * (left - Double(whole)) - origin)
            }
            let cut = CALayer()
            cut.backgroundColor = CGColor(gray: 0, alpha: 1)
            cut.anchorPoint = .zero
            cut.bounds = CGRect(x: 0, y: 0, width: width(steps.last?.place ?? 0), height: line.bounds.height)
            cut.position = CGPoint(x: origin, y: line.bounds.minY)
            cuts.addSublayer(cut)
            guard length > 0.002 else { continue }
            let motion = CAKeyframeAnimation(keyPath: "bounds.size.width")
            motion.values = steps.map { width($0.place) }
            motion.keyTimes = steps.map { NSNumber(value: ($0.second - now) / length) }
            motion.duration = length
            cut.add(motion, forKey: "lit")
        }
    }
}

#if os(macOS)
@available(macOS 15, iOS 18, tvOS 18, *)
private struct BernLitLayer: NSViewRepresentable {
    let text: String
    @ObservedObject var measured: BernLitMeasured
    let route: BernLitRoute
    let clock: Double
    let since: Double

    func makeNSView(context: Context) -> BernLitSurface { BernLitSurface() }

    func updateNSView(_ view: BernLitSurface, context: Context) {
        view.shown = .init(text: text, lines: measured.lines, route: route, clock: clock, since: since, environment: context.environment)
    }
}
#else
@available(macOS 15, iOS 18, tvOS 18, *)
private struct BernLitLayer: UIViewRepresentable {
    let text: String
    @ObservedObject var measured: BernLitMeasured
    let route: BernLitRoute
    let clock: Double
    let since: Double

    func makeUIView(context: Context) -> BernLitSurface { BernLitSurface() }

    func updateUIView(_ view: BernLitSurface, context: Context) {
        view.shown = .init(text: text, lines: measured.lines, route: route, clock: clock, since: since, environment: context.environment)
    }
}
#endif
#endif

@available(macOS 15, iOS 18, tvOS 18, watchOS 11, *)
private struct BernLitRenderer: TextRenderer {
    let lit: Double

    func draw(layout: Text.Layout, in context: inout GraphicsContext) {
        guard lit >= 0 else {
            for line in layout { context.draw(line) }
            return
        }
        var left = lit
        for line in layout {
            let glyphs = line.reduce(0) { $0 + $1.count }
            defer { left -= Double(glyphs) }
            if left >= Double(glyphs) {
                context.draw(line)
            } else if left <= 0 {
                draw(line, cut: nil, in: context)
            } else {
                draw(line, cut: cut(in: line, after: left), in: context)
            }
        }
    }

    /// Where `place` glyphs of `line` end, inside the one it stops in.
    private func cut(in line: Text.Layout.Line, after place: Double) -> CGFloat {
        var left = place
        for run in line {
            guard left < Double(run.count) else {
                left -= Double(run.count)
                continue
            }
            let rect = run[Int(left)].typographicBounds.rect
            return rect.minX + rect.width * (left - left.rounded(.down))
        }
        return line.typographicBounds.rect.maxX
    }

    /// A line faded, and over it the same line up to `cut`. A frame draws a
    /// line or two of text like this, whatever its length.
    private func draw(_ line: Text.Layout.Line, cut: CGFloat?, in context: GraphicsContext) {
        var faded = context
        faded.opacity *= 0.4
        faded.draw(line)
        guard let cut else { return }
        let rect = line.typographicBounds.rect.insetBy(dx: -2, dy: -2)
        var lit = context
        lit.clip(to: Path(CGRect(x: rect.minX, y: rect.minY, width: cut - rect.minX, height: rect.height)))
        lit.draw(line)
    }
}

// MARK: - Linked to scrolling and gestures

extension View {
    /// Follows scrolling: `scale` at the center of the scroll view around
    /// it, 1 at its edges; `opacity` at its edges, 1 at the center. The
    /// platform computes every frame; with reduced motion nothing changes.
    /// `anchor` is the point of the view the scale grows from.
    func bernScrollEffect(scale: Double, opacity: Double, anchor: UnitPoint = .center) -> some View {
        modifier(BernScrollEffect(scale: scale, opacity: opacity, anchor: anchor))
    }

    /// Scrolling comes to rest with an item at the start or the center.
    func bernSnap(center: Bool, axis: Axis) -> some View {
        modifier(BernSnap(center: center, axis: axis))
    }

    /// The scroll bar only while a mouse is in use: on macOS while the
    /// system draws scroll bars that stay (a mouse is connected, or they
    /// are set to always show), on iPadOS once a pointer hovers over the
    /// scroll view; never for touch alone.
    func bernMouseIndicators() -> some View {
        modifier(BernMouseIndicators())
    }

    /// An item of a scroll view that comes to rest at its center: its size
    /// leaves room for the first and last item to reach the center.
    func bernSnapItem() -> some View {
        modifier(BernSnapItem())
    }

    /// `position` holds the key of the item the scroll view stands at:
    /// scrolling updates it, and setting it scrolls there with `motion`;
    /// with `arrival`, the item gives that nudge once it is there.
    func bernScrollPosition<ID: Hashable & Sendable>(
        _ position: Binding<ID>, anchor: UnitPoint, motion: BernMotion, arrival: BernMotion? = nil
    ) -> some View {
        modifier(BernScrollPosition(position: position, anchor: anchor, motion: motion, arrival: arrival))
    }

    /// Opens a scroll view at `anchor` of its scrollable range without pushing
    /// under-sized content away from the leading/top edge (matching every other
    /// backend). Uses `.initialOffset` where supported so short content stays
    /// top/leading-aligned while overflowing content starts at `anchor`.
    @ViewBuilder
    func bernOpenAt(_ anchor: UnitPoint) -> some View {
        if #available(macOS 15.0, iOS 18.0, tvOS 18.0, watchOS 11.0, *) {
            defaultScrollAnchor(anchor, for: .initialOffset)
        } else if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            defaultScrollAnchor(anchor)
        } else {
            self
        }
    }

    /// Scrolls on demand to `target` at `anchor` whenever `key` changes after
    /// mount, playing `arrival` when set without interfering with initial mount
    /// or writing back during manual scrolling.
    func bernScrollTo<Target: Hashable & Sendable, Trigger: Equatable>(
        _ target: Target, key: Trigger, anchor: UnitPoint, motion: BernMotion, arrival: BernMotion? = nil, hasItems: Bool = false
    ) -> some View {
        modifier(BernScrollTo(target: target, key: key, anchor: anchor, motion: motion, arrival: arrival, hasItems: hasItems))
    }

    /// While `on` holds the view turns about its center, one turn every
    /// `period` seconds, counterclockwise below zero; it stops where it is,
    /// and stays still with reduced motion.
    func bernSpin(_ on: Bool, period: Double) -> some View {
        modifier(BernSpin(on: on, period: period))
    }

    /// A white light follows the pointer over the view, `radius` times its
    /// shorter side, `opacity` at its centre, inside `corner`. It goes by
    /// where the view is, so what lies on top does not keep it dark.
    func bernGlow(_ radius: Double, opacity: Double, corner: Double) -> some View {
        modifier(BernGlow(radius: radius, opacity: opacity, corner: corner))
    }

    /// The view's picture blurred with `radius` points, kept inside its
    /// bounds and `corner`; bypassed at zero so sharp rows allocate no
    /// offscreen rasterization layer, and clipped without a rounded-rectangle
    /// mask layer when `corner <= 0`.
    @ViewBuilder func bernBlur(_ radius: Double, corner: Double) -> some View {
        if radius > 0.01 {
            if corner > 0 {
                blur(radius: radius).clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
            } else {
                blur(radius: radius).clipped()
            }
        } else {
            self
        }
    }

    /// While the person scrolls the view by hand `browsing` holds, until
    /// the scrolling stops; scrolling to a set position does not count.
    func bernScrollBrowsing(_ browsing: Binding<Bool>) -> some View {
        modifier(BernScrollBrowsing(browsing: browsing))
    }

    /// Placed inside the scroll content, never behind the scroll view itself.
    /// Older systems find the nearest native scroll ancestor from here.
    func bernScrollBrowsingContent() -> some View {
        modifier(BernScrollBrowsingContent())
    }

    /// Persists and restores the scroll offset along `axis` for non-empty `key`
    /// across mounts and key switches within the enclosing window.
    func bernScrollRestore(_ key: String, axis: Axis, hasPosition: Bool) -> some View {
        modifier(BernScrollRestore(key: key, axis: axis, hasPosition: hasPosition))
    }

    /// Placed inside the scroll content so native AppKit/UIKit scroll views can
    /// attach directly to the enclosing scroll view.
    func bernScrollRestoreContent() -> some View {
        modifier(BernScrollRestoreContent())
    }

    /// Coordinates paging, cross-axis mouse wheel, and desktop pointer-drag
    /// scrolling for one scroll view.
    func bernScrollInteraction(axis: Axis, hasSnap: Bool, hasPosition: Bool, hasBrowsing: Bool) -> some View {
        modifier(BernScrollInteraction(axis: axis, hasSnap: hasSnap, hasPosition: hasPosition, hasBrowsing: hasBrowsing))
    }

    /// Placed inside the scroll content so desktop platforms can attach
    /// directly to the enclosing native scroll view.
    func bernScrollInteractionContent() -> some View {
        modifier(BernScrollInteractionContent())
    }

    /// Steps across laid-out items in the viewport whenever `page` changes.
    func bernScrollPage(_ page: Int64, axis: Axis, hasPosition: Bool) -> some View {
        modifier(BernScrollPage(page: page, axis: axis, hasPosition: hasPosition))
    }

    /// Maps vertical mouse wheel turns to horizontal scrolling on desktop
    /// while leaving native trackpad gestures untouched.
    func bernScrollWheelCross() -> some View {
        modifier(BernScrollWheelCross())
    }

    /// Lets desktop left-button pointer dragging scroll content like touch.
    func bernScrollDrag(_ enabled: Bool, axis: Axis) -> some View {
        modifier(BernScrollDrag(enabled: enabled, axis: axis))
    }

    /// Controls whether a scroll view clips overflowing content to its bounds.
    @ViewBuilder func bernScrollClip(_ clipped: Bool) -> some View {
        if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            if clipped {
                self.scrollClipDisabled(false).clipped()
            } else {
                self.scrollClipDisabled(true)
            }
        } else {
            if clipped {
                self.clipped()
            } else {
                self
            }
        }
    }

    /// Where the pointer is over this window, for the views in it that glow.
    func bernGlowRoot() -> some View {
        modifier(BernGlowRoot())
    }

    /// A short nudge each time `when` turns true: the view swells a little
    /// and springs back with `motion`.
    func bernNudge(_ when: Bool, motion: BernMotion) -> some View {
        modifier(BernNudge(when: when, motion: motion))
    }

    /// Replay feedback on each event revision, even when the selection stays
    /// the same. A new event cancels the previous release; mounting is quiet.
    /// `key` is read in here: what changes it leaves the page around it be.
    func bernNudge<Key: Equatable>(
        key: @autoclosure @escaping @MainActor () -> Key, scale: Double, motion: BernMotion
    ) -> some View {
        modifier(BernKeyedNudge(key: key, peak: scale, motion: motion))
    }

    /// Pinching scales `value` within `range`; `commit` runs when the
    /// fingers lift. Assistive technologies adjust it in tenths.
    func bernPinch(
        _ value: Binding<Double>, in range: ClosedRange<Double>, commit: @escaping @MainActor () -> Void
    ) -> some View {
        modifier(BernPinch(value: value, range: range, commit: commit))
    }

    /// Dragging along `axis` moves `value` within `range`: up or right
    /// raises it, and `distance` points cross the whole range. With `track`,
    /// pressing or dragging maps the pointer directly across the view's bounds.
    func bernSwipe(
        _ value: Binding<Double>, in range: ClosedRange<Double>, axis: Axis, distance: Double,
        track: Bool = false, continuous: Bool = false, active: Binding<Bool>? = nil,
        change: @escaping @MainActor () -> Void, commit: @escaping @MainActor () -> Void = {}
    ) -> some View {
        modifier(BernSwipe(value: value, range: range, axis: axis, distance: distance,
                           track: track, continuous: continuous, active: active, change: change, commit: commit))
    }
}

private struct BernScrollEffect: ViewModifier {
    let scale: Double
    let opacity: Double
    let anchor: UnitPoint
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        if reduce || bernForcedReduceMotion {
            content
        } else {
            let (scale, opacity, anchor) = (scale, opacity, anchor)
            content.scrollTransition(.interactive.threshold(.centered)) { effect, phase in
                let near = 1 - min(abs(phase.value), 1)
                return effect
                    .scaleEffect(1 + (scale - 1) * near, anchor: anchor)
                    .opacity(opacity + (1 - opacity) * near)
            }
        }
    }
}

private struct BernMouseIndicators: ViewModifier {
    #if os(macOS)
    /// The style macOS picks follows the mouse: scroll bars that stay
    /// while one is connected, overlay bars that fade for a trackpad.
    @State private var mouse = NSScroller.preferredScrollerStyle == .legacy
    #elseif os(iOS)
    @State private var mouse = false
    #endif

    func body(content: Content) -> some View {
        #if os(macOS)
        // `.never`, not `.hidden`: `.hidden` still shows the bar when
        // scroll bars are set to always show.
        content
            .scrollIndicators(mouse ? .automatic : .never)
            .onReceive(NotificationCenter.default.publisher(for: NSScroller.preferredScrollerStyleDidChangeNotification)) { _ in
                mouse = NSScroller.preferredScrollerStyle == .legacy
            }
        #elseif os(iOS)
        // Only a pointer hovers; a finger never does.
        content
            .scrollIndicators(mouse ? .automatic : .never)
            .onContinuousHover { phase in
                if case .active = phase, !mouse { mouse = true }
            }
        #else
        content.scrollIndicators(.never)
        #endif
    }
}

/// The items of a scroll view that comes to rest on them: their frames in
/// the content, read while the platform picks where a scroll stops (which
/// may be off the main thread), and the largest size, which sets the
/// margins that let the first and last item reach the center.
final class BernSnapItems: @unchecked Sendable {
    /// The largest item, which views follow.
    let largest: BernSnapLargest
    private let lock = NSLock()
    private var frames: [UUID: CGRect] = [:]

    @MainActor
    init() {
        largest = BernSnapLargest()
    }

    @MainActor
    func report(_ id: UUID, _ frame: CGRect) {
        lock.withLock { frames[id] = frame }
        refreshSizes()
    }

    @MainActor
    func remove(_ id: UUID) {
        lock.withLock { frames[id] = nil }
        refreshSizes()
    }

    @MainActor
    private func refreshSizes() {
        let current = lock.withLock { Array(frames.values) }
        let ends = CGSize(
            width: current.max(by: { $0.minX < $1.minX })?.width ?? 0,
            height: current.max(by: { $0.minY < $1.minY })?.height ?? 0
        )
        if largest.ends != ends { largest.ends = ends }
    }

    /// Where along `axis` a scroll stopping at `start` comes to rest: with
    /// the item nearest the anchor at it.
    func rest(_ start: CGFloat, length: CGFloat, axis: Axis, center: Bool) -> CGFloat? {
        lock.withLock {
            guard !frames.isEmpty else { return nil }
            if !center && start <= 2.0 {
                return 0
            }
            let horizontal = axis == .horizontal
            // The target and the frames share the content's origin; the
            // margins lie before it.
            let point = { (frame: CGRect) -> CGFloat in
                let from = horizontal ? frame.minX : frame.minY
                let size = horizontal ? frame.width : frame.height
                return from + (center ? size / 2 : 0)
            }
            let anchor = start + (center ? length / 2 : 0)
            guard let nearest = frames.values.min(by: { abs(point($0) - anchor) < abs(point($1) - anchor) })
            else { return nil }
            return point(nearest) - (center ? length / 2 : 0)
        }
    }

    /// Sorted item spans along `axis` in content coordinates.
    func orderedFrames(horizontal: Bool) -> [(start: CGFloat, end: CGFloat)] {
        lock.withLock {
            frames.values
                .map { frame in
                    horizontal ? (frame.minX, frame.maxX) : (frame.minY, frame.maxY)
                }
                .sorted { lhs, rhs in
                    lhs.start != rhs.start ? lhs.start < rhs.start : lhs.end < rhs.end
                }
        }
    }

}

@MainActor
@Observable
final class BernSnapLargest {
    private(set) var size: CGSize = .zero
    var ends: CGSize = .zero

    func grow(_ next: CGSize) {
        let grown = CGSize(width: max(size.width, next.width), height: max(size.height, next.height))
        if grown != size { size = grown }
    }
}

private struct BernSnapItemsKey: EnvironmentKey {
    static let defaultValue: BernSnapItems? = nil
}

extension EnvironmentValues {
    var bernSnapItems: BernSnapItems? {
        get { self[BernSnapItemsKey.self] }
        set { self[BernSnapItemsKey.self] = newValue }
    }
}

private let bernSnapSpace = "bern.snap"

/// Stops a scroll with the item nearest the anchor at it, wherever the
/// platform would have stopped it, so a fling still carries on to a later
/// item.
private struct BernSnapBehavior: ScrollTargetBehavior {
    let items: BernSnapItems
    let center: Bool
    let axis: Axis

    func updateTarget(_ target: inout ScrollTarget, context: TargetContext) {
        let horizontal = axis == .horizontal
        let start = horizontal ? target.rect.minX : target.rect.minY
        let length = horizontal ? target.rect.width : target.rect.height
        guard let rest = items.rest(start, length: length, axis: axis, center: center) else { return }
        if horizontal { target.rect.origin.x = rest } else { target.rect.origin.y = rest }
    }
}

private struct BernSnapTailKey: EnvironmentKey {
    static let defaultValue: CGFloat = 0
}
private struct BernSnapHorizontalKey: EnvironmentKey {
    static let defaultValue = true
}
private struct BernSnapCenterKey: EnvironmentKey {
    static let defaultValue = false
}
extension EnvironmentValues {
    var bernSnapTail: CGFloat {
        get { self[BernSnapTailKey.self] }
        set { self[BernSnapTailKey.self] = newValue }
    }
    var bernSnapHorizontal: Bool {
        get { self[BernSnapHorizontalKey.self] }
        set { self[BernSnapHorizontalKey.self] = newValue }
    }
    var bernSnapCenter: Bool {
        get { self[BernSnapCenterKey.self] }
        set { self[BernSnapCenterKey.self] = newValue }
    }
}

private struct BernSnap: ViewModifier {
    let center: Bool
    let axis: Axis
    @State private var items = BernSnapItems()
    @State private var viewport: CGFloat = 0
    /// The margin in effect when `viewport` was measured.
    @State private var measuredWith: CGFloat = 0

    func body(content: Content) -> some View {
        let horizontal = axis == .horizontal
        let item = horizontal ? items.largest.size.width : items.largest.size.height
        let margin = center ? max(0, (viewport - item) / 2) : 0
        let last = horizontal ? items.largest.ends.width : items.largest.ends.height
        let tail = center ? margin : (last > 0 ? max(0, viewport - last) : 0)
        content
            .environment(\.bernSnapItems, items)
            .environment(\.bernSnapTail, center ? 0 : tail)
            .environment(\.bernSnapHorizontal, horizontal)
            .environment(\.bernSnapCenter, center)
            .scrollTargetBehavior(BernSnapBehavior(items: items, center: center, axis: axis))
            .contentMargins(horizontal ? .leading : .top, margin, for: .scrollContent)
            .contentMargins(horizontal ? .trailing : .bottom, center ? margin : 0, for: .scrollContent)
            .onGeometryChange(for: CGFloat.self) { horizontal ? $0.size.width : $0.size.height } action: { length in
                // A scroll view as long as its content grows with its own
                // margins: growth that only echoes a change of the margin
                // is not more room, and following it would grow the scroll
                // view forever.
                let grown = length - viewport
                let total = center ? (margin * 2) : margin
                if grown > 0, abs(grown - (total - measuredWith)) < 1 { return }
                viewport = length
                measuredWith = total
            }
    }
}

private struct BernSnapItem: ViewModifier {
    @Environment(\.bernSnapItems) private var items
    @State private var id = UUID()

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .named(bernSnapSpace)) } action: { frame in
                items?.report(id, frame)
                items?.largest.grow(frame.size)
            }
            .onDisappear { items?.remove(id) }
    }
}

private struct BernSnapContentPadding: ViewModifier {
    @Environment(\.bernSnapTail) private var tail
    @Environment(\.bernSnapHorizontal) private var horizontal
    func body(content: Content) -> some View {
        content
            .padding(horizontal ? .trailing : .bottom, tail)
            .coordinateSpace(.named(bernSnapSpace))
    }
}

extension View {
    /// The content of a scroll view that comes to rest on its items: the
    /// space their frames are measured in.
    func bernSnapContent() -> some View {
        modifier(BernSnapContentPadding())
    }
}

/// Where the keyed items of a scroll view are, in its visible area, and
/// which one is nearest its anchor.
@MainActor
@Observable
final class BernScrollItems {
    @ObservationIgnored private var frames: [AnyHashable: CGRect] = [:]
    @ObservationIgnored private var contentFrames: [AnyHashable: CGRect] = [:]
    @ObservationIgnored private let accepts: (AnyHashable) -> Bool
    @ObservationIgnored private var settling = false

    init() {
        accepts = { _ in true }
    }

    init<ID: Hashable>(keyType: ID.Type) {
        accepts = { $0.base is ID }
    }

    func tracks(_ key: AnyHashable) -> Bool { accepts(key) }

    @ObservationIgnored var anchor = UnitPoint.center
    @ObservationIgnored var viewport = CGSize.zero
    private(set) var nearest: AnyHashable?
    /// The nudge an item gives when setting the position scrolled to it.
    @ObservationIgnored var arrival: BernMotion?
    /// The item the position last scrolled to, and how many arrivals there
    /// have been.
    private(set) var arrived: AnyHashable?
    private(set) var arrivals = 0
    /// How many scrolls to a set position have come to rest.
    private(set) var stops = 0
    /// Callback hooks for `BernScrollPosition` so its body does not subscribe
    /// to `@Observable` properties and re-render the entire scroll view.
    @ObservationIgnored var onStopsChanged: (@MainActor () -> Void)?
    @ObservationIgnored var onNearestChanged: (@MainActor () -> Void)?
    @ObservationIgnored var onSelectPosition: (@MainActor (AnyHashable) -> Void)?
    @ObservationIgnored var onClearTarget: (@MainActor () -> Void)?
    @ObservationIgnored var suppressFollow = false
    @ObservationIgnored private var arrivalHandlers: [AnyHashable: @MainActor () -> Void] = [:]
    @ObservationIgnored var placed = false
    /// The item being scrolled to; it arrives once it has stopped moving.
    @ObservationIgnored private var coming: AnyHashable?
    @ObservationIgnored private var nudges = false
    @ObservationIgnored private var watch = 0
    /// Pending on-demand `scroll_to` arrival state, kept separate from
    /// `BernScrollPosition`'s `coming`/`stops` tracking.
    @ObservationIgnored private var scrollToTarget: AnyHashable?
    @ObservationIgnored private var scrollToEpoch = 0
    @ObservationIgnored private var scrollToReady = false

    func registerArrival(_ key: AnyHashable, _ handler: @escaping @MainActor () -> Void) {
        arrivalHandlers[key] = handler
        if key == scrollToTarget && scrollToReady {
            scrollToEpoch += 1
            scrollToReady = false
            scheduleScrollToArrival(epoch: scrollToEpoch, delayMs: 80)
        }
    }

    func unregisterArrival(_ key: AnyHashable) {
        arrivalHandlers.removeValue(forKey: key)
    }

    func nextScrollToToken() -> Int {
        scrollToEpoch += 1
        scrollToTarget = nil
        scrollToReady = false
        return scrollToEpoch
    }

    func isCurrentScrollTo(_ token: Int) -> Bool {
        scrollToEpoch == token
    }

    func beginScrollToArrival(_ key: AnyHashable, token: Int, reduced: Bool) {
        guard scrollToEpoch == token else { return }
        scrollToTarget = key
        scrollToReady = false
        scheduleScrollToArrival(epoch: token, delayMs: reduced ? 50 : 180)
    }

    func cancelScrollToArrival() {
        scrollToEpoch += 1
        scrollToTarget = nil
        scrollToReady = false
    }

    private func scheduleScrollToArrival(epoch: Int, delayMs: Int) {
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(delayMs))
            guard let self, self.scrollToEpoch == epoch, let key = self.scrollToTarget else { return }
            if let handler = self.arrivalHandlers[key] {
                self.scrollToTarget = nil
                self.scrollToReady = false
                self.arrived = key
                self.arrivals += 1
                handler()
            } else {
                // Lazy stack/grid row has not materialized yet: wait briefly
                // for `.onAppear` to register its arrival handler.
                self.scrollToReady = true
                Task { @MainActor [weak self] in
                    try? await Task.sleep(for: .milliseconds(800))
                    guard let self, self.scrollToEpoch == epoch else { return }
                    self.scrollToTarget = nil
                    self.scrollToReady = false
                }
            }
        }
    }

    /// Setting the position scrolls to `key`: it arrives once it stops,
    /// with a nudge unless it is where the view starts.
    func expect(_ key: AnyHashable, nudge: Bool = true) {
        cancelScrollToArrival()
        coming = key
        nudges = nudge
        wait()
    }

    /// Set while the position clears itself to scroll again to the same
    /// item, which is not the person scrolling.
    @ObservationIgnored var clearing = false
    /// Values recently written back to `position` by scrolling, keyed with a
    /// monotonic epoch so rapid writes never race with `.onChange` and
    /// coalesced intermediate entries are pruned once a later value arrives.
    @ObservationIgnored private var followedValues: [AnyHashable: Int] = [:]
    @ObservationIgnored private var followEpoch = 0

    func recordFollowed(_ key: AnyHashable) {
        followEpoch += 1
        let epoch = followEpoch
        followedValues[key] = epoch
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(250))
            self?.pruneFollowed(upTo: epoch)
        }
    }

    func consumeFollowed(_ key: AnyHashable) -> Bool {
        guard let recorded = followedValues.removeValue(forKey: key) else { return false }
        followedValues = followedValues.filter { $0.value > recorded }
        return true
    }

    func clearFollowed() {
        followedValues.removeAll()
    }

    private func pruneFollowed(upTo epoch: Int) {
        followedValues = followedValues.filter { $0.value > epoch }
    }

    /// Clears any active programmatic scroll target so user or AppKit-driven
    /// scrolling is never pulled back on a later view refresh.
    func clearTarget() {
        cancelArrival()
        onClearTarget?()
    }

    /// The person took over the scrolling; nothing arrives.
    func cancelArrival() {
        if !clearing {
            coming = nil
            cancelScrollToArrival()
        }
    }

    private func wait() {
        watch += 1
        let current = watch
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .milliseconds(150))
            guard let self, current == self.watch, let key = self.coming else { return }
            self.coming = nil
            self.stops += 1
            self.onStopsChanged?()
            if self.nudges {
                self.arrived = key
                self.arrivals += 1
                self.arrivalHandlers[key]?()
            }
        }
    }

    func report(_ key: AnyHashable, _ frame: CGRect) {
        guard tracks(key), !frame.isNull, frames[key] != frame else { return }
        frames[key] = frame
        scheduleSettle()
        if key == coming { wait() }
        if key == scrollToTarget {
            scrollToEpoch += 1
            scrollToReady = false
            scheduleScrollToArrival(epoch: scrollToEpoch, delayMs: 150)
        }
    }

    func reportContent(_ key: AnyHashable, _ frame: CGRect) {
        guard tracks(key), !frame.isNull, contentFrames[key] != frame else { return }
        contentFrames[key] = frame
    }

    func remove(_ key: AnyHashable) {
        let removedContent = contentFrames.removeValue(forKey: key) != nil
        let removedFrame = frames.removeValue(forKey: key) != nil
        guard removedFrame || removedContent else { return }
        if removedFrame { scheduleSettle() }
    }

    func selectPosition(_ key: AnyHashable) {
        onSelectPosition?(key)
    }

    func syncNearestPosition() {
        settle()
        if let nearest {
            selectPosition(nearest)
        }
    }

    /// Sorted item spans along `axis` in content coordinates. Uses the
    /// scroll-invariant content coordinate space when available and distinct,
    /// otherwise derives content spans from viewport frames plus `fallbackOffset`.
    func orderedItems(horizontal: Bool, fallbackOffset: CGFloat) -> [(key: AnyHashable, start: CGFloat, end: CGFloat)] {
        let useContent: Bool = {
            guard !contentFrames.isEmpty, contentFrames.count >= frames.count else { return false }
            if contentFrames.count < 2 { return true }
            var lo = CGFloat.greatestFiniteMagnitude
            var hi = -CGFloat.greatestFiniteMagnitude
            for rect in contentFrames.values {
                let s = horizontal ? rect.minX : rect.minY
                lo = min(lo, s)
                hi = max(hi, s)
            }
            return hi - lo > 0.5
        }()
        let entries: [(key: AnyHashable, start: CGFloat, end: CGFloat)]
        if useContent {
            entries = contentFrames.map { key, rect in
                let start = horizontal ? rect.minX : rect.minY
                let end = horizontal ? rect.maxX : rect.maxY
                return (key, start, end)
            }
        } else {
            entries = frames.map { key, rect in
                let start = (horizontal ? rect.minX : rect.minY) + fallbackOffset
                let end = (horizontal ? rect.maxX : rect.maxY) + fallbackOffset
                return (key, start, end)
            }
        }
        return entries.sorted { lhs, rhs in
            lhs.start != rhs.start ? lhs.start < rhs.start : lhs.end < rhs.end
        }
    }

    /// Infers the current scroll offset from the difference between a tracked
    /// item's content-space frame and its viewport-space frame.
    func inferredOffset(horizontal: Bool) -> CGFloat? {
        for (key, contentRect) in contentFrames {
            guard let viewRect = frames[key] else { continue }
            return horizontal ? (contentRect.minX - viewRect.minX) : (contentRect.minY - viewRect.minY)
        }
        return nil
    }

    /// Geometry arrives once per item. Compare the completed batch once,
    /// rather than scanning all items and publishing intermediate nearest
    /// positions after every individual report.
    private func scheduleSettle() {
        guard !settling else { return }
        settling = true
        Task { @MainActor [weak self] in
            guard let self else { return }
            self.settling = false
            self.settle()
        }
    }

    func settle() {
        let point = CGPoint(x: viewport.width * anchor.x, y: viewport.height * anchor.y)
        let distance = { (frame: CGRect) -> CGFloat in
            let x = frame.minX + frame.width * self.anchor.x - point.x
            let y = frame.minY + frame.height * self.anchor.y - point.y
            return x * x + y * y
        }
        let found = frames.min { distance($0.value) < distance($1.value) }?.key
        if found != nearest {
            nearest = found
            onNearestChanged?()
        }
    }
}

private struct BernScrollItemsKey: EnvironmentKey {
    static let defaultValue: BernScrollItems? = nil
}

extension EnvironmentValues {
    var bernScrollItems: BernScrollItems? {
        get { self[BernScrollItemsKey.self] }
        set { self[BernScrollItemsKey.self] = newValue }
    }
}

extension View {
    /// A keyed item of a scroll view whose `position` is bound: it reports
    /// where it is.
    func bernScrollItem(_ key: some Hashable & Sendable) -> some View {
        modifier(BernScrollItem(key: AnyHashable(key)))
    }
}

private struct BernOptionalNudgeEffect: ViewModifier {
    let active: Bool
    let count: Int
    let motion: BernMotion?

    @ViewBuilder func body(content: Content) -> some View {
        if active {
            content.modifier(BernNudgeEffect(count: count, motion: motion))
        } else {
            content
        }
    }
}

private struct BernScrollItem: ViewModifier {
    let key: AnyHashable
    @Environment(\.bernScrollItems) private var items
    @State private var arrivalCount = 0

    func body(content: Content) -> some View {
        let tracked = items?.tracks(key) == true
        let hasArrival = items?.arrival != nil
        return content
            .modifier(BernOptionalNudgeEffect(active: hasArrival, count: arrivalCount, motion: items?.arrival))
            .onAppear {
                if hasArrival, tracked {
                    let countBinding = $arrivalCount
                    items?.registerArrival(key) { countBinding.wrappedValue += 1 }
                }
            }
            .onGeometryChange(for: CGRect.self) {
                tracked ? $0.frame(in: .named(bernScrollSpace)) : .null
            } action: { frame in
                items?.report(key, frame)
            }
            .onGeometryChange(for: CGRect.self) {
                tracked ? $0.frame(in: .named(bernScrollContentOriginSpace)) : .null
            } action: { frame in
                items?.reportContent(key, frame)
            }
            .onDisappear {
                items?.unregisterArrival(key)
                items?.remove(key)
            }
    }
}

private let bernScrollSpace = "bern.scroll"
let bernScrollContentOriginSpace = "bern.scrollContentOrigin"

/// Content that opens with the point at `at` of it in the middle of its
/// scroll view, or as near the middle as the content reaches. A probe in
/// its background finds the platform scroll view around it and sets the
/// offset once, when the content has its size: `ScrollViewReader` moved
/// to marks inside a background unreliably.
struct BernOpenCenter<Content: View>: View {
    let at: Double
    let horizontal: Bool
    @ViewBuilder let content: () -> Content
    #if !os(watchOS)
    @Environment(\.bernScrollRestore) private var restoreSession
    #endif

    init(at: Double, horizontal: Bool, @ViewBuilder content: @escaping () -> Content) {
        self.at = at
        self.horizontal = horizontal
        self.content = content
    }

    var body: some View {
        #if os(watchOS)
        content()
            .defaultScrollAnchor(
                UnitPoint(
                    x: horizontal ? min(max(at, 0), 1) : 0.5,
                    y: horizontal ? 0.5 : min(max(at, 0), 1)))
        #else
        if restoreSession?.hasSavedTarget == true {
            content()
        } else {
            content()
                .background(BernOpenCenterProbe(at: min(max(at, 0), 1), horizontal: horizontal))
        }
        #endif
    }
}

#if os(macOS)
private struct BernOpenCenterProbe: NSViewRepresentable {
    let at: Double
    let horizontal: Bool
    func makeNSView(context: Context) -> BernOpenCenterView {
        BernOpenCenterView(at: at, horizontal: horizontal)
    }
    func updateNSView(_ view: BernOpenCenterView, context: Context) {
        view.at = at
    }
}

final class BernOpenCenterView: NSView {
    var at: Double
    let horizontal: Bool
    private var opened = false
    private var tries = 0

    init(at: Double, horizontal: Bool) {
        self.at = at
        self.horizontal = horizontal
        super.init(frame: .zero)
    }
    required init?(coder: NSCoder) { nil }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if window != nil { open() }
    }

    /// Until the scroll view has measured its content, try again shortly.
    private func open() {
        guard !opened, window != nil else { return }
        guard let scroll = enclosingScrollView, let document = scroll.documentView else { return retry() }
        let clip = scroll.contentView.bounds
        let length = horizontal ? document.frame.width : document.frame.height
        let port = horizontal ? clip.width : clip.height
        guard length > 0, port > 0 else { return retry() }
        opened = true
        guard length > port else { return }
        let middle = min(max(at * length - port / 2, 0), length - port)
        scroll.contentView.scroll(to: horizontal ? NSPoint(x: middle, y: clip.origin.y) : NSPoint(x: clip.origin.x, y: middle))
        scroll.reflectScrolledClipView(scroll.contentView)
    }

    private func retry() {
        tries += 1
        guard tries < 40 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in self?.open() }
    }
}
#elseif !os(watchOS)
private struct BernOpenCenterProbe: UIViewRepresentable {
    let at: Double
    let horizontal: Bool
    func makeUIView(context: Context) -> BernOpenCenterView {
        BernOpenCenterView(at: at, horizontal: horizontal)
    }
    func updateUIView(_ view: BernOpenCenterView, context: Context) {
        view.at = at
    }
}

final class BernOpenCenterView: UIView {
    var at: Double
    let horizontal: Bool
    private var opened = false
    private var tries = 0

    init(at: Double, horizontal: Bool) {
        self.at = at
        self.horizontal = horizontal
        super.init(frame: .zero)
        isUserInteractionEnabled = false
    }
    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window != nil { open() }
    }

    /// Until the scroll view has measured its content, try again shortly.
    private func open() {
        guard !opened, window != nil else { return }
        let scroll = sequence(first: superview, next: { $0?.superview })
            .lazy.compactMap { $0 as? UIScrollView }.first
        guard let scroll else { return retry() }
        let inset = scroll.adjustedContentInset
        let length = horizontal ? scroll.contentSize.width : scroll.contentSize.height
        let port = horizontal
            ? scroll.bounds.width - inset.left - inset.right
            : scroll.bounds.height - inset.top - inset.bottom
        guard length > 0, port > 0 else { return retry() }
        opened = true
        guard length > port else { return }
        let middle = min(max(at * length - port / 2, 0), length - port)
        var offset = scroll.contentOffset
        if horizontal { offset.x = middle - inset.left } else { offset.y = middle - inset.top }
        scroll.setContentOffset(offset, animated: false)
    }

    private func retry() {
        tries += 1
        guard tries < 40 else { return }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in self?.open() }
    }
}
#endif

/// Scrolling sets `position` to the item nearest the anchor; setting
/// `position` scrolls to that item. The platform's own scroll position
/// moves the view, but does not tell which item the person scrolled to:
/// it only clears itself once the person scrolls, which is when the item
/// nearest the anchor starts to count.
private struct BernScrollPosition<ID: Hashable & Sendable>: ViewModifier {
    let position: Binding<ID>
    let anchor: UnitPoint
    let motion: BernMotion
    let arrival: BernMotion?
    @State private var target: ID?
    @State private var items = BernScrollItems(keyType: ID.self)
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        if items.anchor != anchor { items.anchor = anchor }
        if items.arrival != arrival { items.arrival = arrival }
        let positionBinding = position
        let itemsRef = items
        items.onSelectPosition = { key in
            guard let id = key.base as? ID, positionBinding.wrappedValue != id else { return }
            itemsRef.recordFollowed(key)
            positionBinding.wrappedValue = id
        }
        return content
            .environment(\.bernScrollItems, items)
            .coordinateSpace(.named(bernScrollSpace))
            .scrollPosition(id: $target, anchor: anchor)
            .onGeometryChange(for: CGSize.self) { $0.size } action: { size in
                items.viewport = size
                items.settle()
            }
            .onAppear {
                let targetBinding = $target
                items.onClearTarget = {
                    items.cancelArrival()
                    guard targetBinding.wrappedValue != nil else { return }
                    items.clearing = true
                    targetBinding.wrappedValue = nil
                    Task { @MainActor in items.clearing = false }
                }
                items.onStopsChanged = {
                    items.clearing = true
                    targetBinding.wrappedValue = nil
                    Task { @MainActor in items.clearing = false }
                }
                items.onNearestChanged = {
                    follow(target: targetBinding.wrappedValue)
                }
                let initial = position.wrappedValue
                if (initial as? String)?.isEmpty != true {
                    items.expect(AnyHashable(initial), nudge: false)
                    target = initial
                }
                items.placed = true
            }
            .onChange(of: position.wrappedValue) { _, wanted in
                let wasFollowed = items.consumeFollowed(AnyHashable(wanted))
                if wasFollowed || items.suppressFollow {
                    return
                }
                guard wanted != target, target != nil || AnyHashable(wanted) != items.nearest else { return }
                scroll(to: wanted)
            }
            .onChange(of: target) { _, current in
                if current == nil { items.cancelArrival() }
                follow(target: current)
            }
    }

    /// While the person scrolls, `position` follows the item nearest the
    /// anchor.
    private func follow(target: ID?) {
        guard items.placed, target == nil, !items.suppressFollow, let nearest = items.nearest?.base as? ID,
            nearest != position.wrappedValue
        else { return }
        items.recordFollowed(AnyHashable(nearest))
        position.wrappedValue = nearest
    }

    private func scroll(to wanted: ID) {
        items.clearFollowed()
        let animation = reduce || bernForcedReduceMotion ? nil : motion.animation
        let items = items
        let go = {
            items.clearing = false
            items.expect(AnyHashable(wanted))
            withAnimation(animation) { target = wanted }
        }
        if target == wanted {
            // The platform only scrolls when its position changes.
            items.clearing = true
            target = nil
            Task { @MainActor in go() }
        } else {
            go()
        }
    }
}

/// On-demand scroll to `target` at `anchor` each time `key` changes after
/// mount. Initial mount only records `key` so `restore_key`, `open_at`,
/// `open_center`, and `position` remain untouched.
private struct BernScrollTo<Target: Hashable & Sendable, Trigger: Equatable>: ViewModifier {
    let target: Target
    let key: Trigger
    let anchor: UnitPoint
    let motion: BernMotion
    let arrival: BernMotion?
    let hasItems: Bool
    @Environment(\.bernScrollItems) private var parentItems
    @State private var ownItems = BernScrollItems()
    @State private var mounted = false
    @State private var lastKey: Trigger?
    @State private var scrollTask: Task<Void, Never>?
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        let usesParent = hasItems && parentItems != nil
        let items = usesParent ? (parentItems ?? ownItems) : ownItems
        if let arrival {
            if !usesParent {
                if ownItems.arrival != arrival { ownItems.arrival = arrival }
            } else if items.arrival == nil {
                items.arrival = arrival
            }
        } else if !usesParent, ownItems.arrival != nil {
            ownItems.arrival = nil
        }
        return ScrollViewReader { proxy in
            scrollContent(content, items: items, usesParent: usesParent)
                .onAppear {
                    if !mounted {
                        mounted = true
                        lastKey = key
                    }
                }
                .onDisappear {
                    cancelPending(items: items)
                }
                .onChange(of: key) { _, next in
                    guard mounted else {
                        lastKey = next
                        return
                    }
                    guard lastKey != next else { return }
                    lastKey = next
                    triggerScroll(proxy: proxy, items: items)
                }
        }
    }

    @ViewBuilder
    private func scrollContent(_ content: Content, items: BernScrollItems, usesParent: Bool) -> some View {
        let wrapped = phaseObserved(content, items: items)
        if usesParent {
            wrapped
        } else {
            wrapped
                .environment(\.bernScrollItems, ownItems)
                .coordinateSpace(.named(bernScrollSpace))
        }
    }

    @ViewBuilder
    private func phaseObserved(_ content: Content, items: BernScrollItems) -> some View {
        #if os(watchOS)
        content.onScrollPhaseChange { _, phase in
            if phase == .tracking || phase == .interacting || phase == .decelerating {
                cancelPending(items: items)
            }
        }
        #else
        if #available(macOS 15.0, iOS 18.0, tvOS 18.0, *) {
            content.onScrollPhaseChange { _, phase in
                if phase == .tracking || phase == .interacting || phase == .decelerating {
                    cancelPending(items: items)
                }
            }
        } else {
            content
        }
        #endif
    }

    private func cancelPending(items: BernScrollItems) {
        scrollTask?.cancel()
        scrollTask = nil
        items.cancelScrollToArrival()
    }

    private func triggerScroll(proxy: ScrollViewProxy, items: BernScrollItems) {
        scrollTask?.cancel()
        items.clearTarget()
        let token = items.nextScrollToToken()
        let wanted = target
        let reduced = reduce || bernForcedReduceMotion
        let animation = reduced ? nil : motion.animation
        let wantsArrival = arrival != nil
        let targetAnchor = anchor
        scrollTask = Task { @MainActor in
            await Task.yield()
            guard !Task.isCancelled, items.isCurrentScrollTo(token) else { return }
            if wantsArrival {
                items.beginScrollToArrival(AnyHashable(wanted), token: token, reduced: reduced)
            }
            withAnimation(animation) {
                proxy.scrollTo(wanted, anchor: targetAnchor)
            }
        }
    }
}

// MARK: - Scroll paging, wheel and drag

struct BernScrollPageItem {
    let key: AnyHashable?
    let start: CGFloat
    let end: CGFloat
}

struct BernScrollPageResult {
    let offset: CGFloat
    let key: AnyHashable?
    let moved: Bool
}

/// Exact item-aware viewport paging across sorted item spans `[start, end]`.
enum BernScrollPaging {
    static let eps: CGFloat = 2.0

    static func target(
        items: [BernScrollPageItem],
        originOffset: CGFloat,
        viewportLength: CGFloat,
        minOffset: CGFloat,
        maxOffset: CGFloat,
        delta: Int
    ) -> BernScrollPageResult? {
        guard delta != 0, viewportLength > 0 else { return nil }
        let lo = min(minOffset, maxOffset)
        let hi = max(minOffset, maxOffset)
        let initial = min(max(originOffset, lo), hi)
        var origin = initial
        var chosenKey: AnyHashable?
        var moved = false
        let steps = abs(delta)
        let forward = delta > 0

        guard !items.isEmpty else {
            let next = min(max(origin + CGFloat(delta) * viewportLength, lo), hi)
            return BernScrollPageResult(offset: next, key: nil, moved: abs(next - initial) > 0.5)
        }

        for _ in 0..<steps {
            if forward {
                var foundIndex: Int?
                for i in 0..<items.count {
                    let r = items[i].end - origin
                    if r > viewportLength + eps {
                        foundIndex = i
                        break
                    }
                }
                guard let i = foundIndex else {
                    // Lazy containers may have unmeasured content past the last mounted item.
                    let lastEnd = items.last?.end ?? 0
                    if hi > origin + eps, lastEnd - origin <= viewportLength + eps, hi > lastEnd - viewportLength + eps {
                        let next = min(origin + viewportLength, hi)
                        if abs(next - origin) > 0.5 {
                            origin = next
                            chosenKey = nil
                            moved = true
                            continue
                        }
                    }
                    break
                }
                let l = items[i].start - origin
                let targetIndex = (l <= eps && i + 1 < items.count) ? (i + 1) : i
                let item = items[targetIndex]
                let next = min(max(lo, item.start), hi)
                if abs(next - origin) > 0.5 || item.key != chosenKey {
                    origin = next
                    chosenKey = item.key
                    moved = true
                }
            } else {
                var curIndex: Int?
                for i in 0..<items.count {
                    let l = items[i].start - origin
                    if l >= -eps {
                        curIndex = i
                        break
                    }
                }
                let cur = curIndex ?? items.count
                if cur == 0 {
                    if origin > lo + eps {
                        origin = lo
                        chosenKey = items[0].key
                        moved = true
                    } else {
                        break
                    }
                } else {
                    let anchorRight = cur - 1
                    let rightEdge = items[anchorRight].end
                    var bestK = anchorRight
                    for k in 0...anchorRight {
                        let leftEdge = (k == 0) ? lo : items[k].start
                        if rightEdge - leftEdge <= viewportLength + eps {
                            bestK = k
                            break
                        }
                    }
                    let next = (bestK == 0) ? lo : min(max(lo, items[bestK].start), hi)
                    if abs(next - origin) > 0.5 || items[bestK].key != chosenKey {
                        origin = next
                        chosenKey = items[bestK].key
                        moved = true
                    }
                }
            }
        }
        return BernScrollPageResult(offset: origin, key: chosenKey, moved: moved)
    }
}

/// Shared per-scroll-view interaction coordinator for `page`, `wheel: cross`,
/// and `drag_scroll`. Has no `@Published` properties so updates from view
/// bodies never schedule redundant SwiftUI refreshes.
@MainActor
final class BernScrollInteractionHost: ObservableObject {
    var axis: Axis = .vertical
    var wheelCross = false
    var dragScroll = false
    var snapItems: BernSnapItems?
    var snapCenter = false
    var items: BernScrollItems?
    var browsingSink: BernScrollBrowsingSink?
    var reduceMotion = false

    var pendingPageOffset: CGFloat?
    var pendingPageKey: AnyHashable?
    var pageToken = 0
    var wheelActive = false
    var dragActive = false
    var inertiaActive = false

    var isDriven: Bool {
        pendingPageOffset != nil || wheelActive || dragActive || inertiaActive
    }

    func updateDrivingState() {
        items?.suppressFollow = isDriven
    }

    func clearScrollTarget() {
        items?.clearTarget()
    }

    #if os(macOS)
    private var appKitControllerStorage: BernAppKitScrollController?

    var appKitController: BernAppKitScrollController? { appKitControllerStorage }

    func ensureAppKitController() -> BernAppKitScrollController {
        if let existing = appKitControllerStorage { return existing }
        let created = BernAppKitScrollController(host: self)
        appKitControllerStorage = created
        return created
    }
    #endif

    func setWheelCross(_ enabled: Bool) {
        wheelCross = enabled
        #if os(macOS)
        appKitControllerStorage?.syncRegistration()
        #endif
    }

    func setDragScroll(_ enabled: Bool) {
        dragScroll = enabled
        #if os(macOS)
        appKitControllerStorage?.syncRegistration()
        #endif
    }

    func setBrowsing(_ active: Bool) {
        browsingSink?.set(active)
    }

    func syncPositionAfterSettle() {
        items?.syncNearestPosition()
    }

    func cancelPendingPage() {
        pageToken += 1
        pendingPageOffset = nil
        pendingPageKey = nil
        updateDrivingState()
    }

    func clearPendingPage(token: Int) {
        guard pageToken == token else { return }
        pendingPageOffset = nil
        pendingPageKey = nil
        updateDrivingState()
    }

    func pageItems(horizontal: Bool, fallbackOffset: CGFloat) -> [BernScrollPageItem] {
        if let items {
            let ordered = items.orderedItems(horizontal: horizontal, fallbackOffset: fallbackOffset)
            if !ordered.isEmpty {
                return ordered.map { BernScrollPageItem(key: $0.key, start: $0.start, end: $0.end) }
            }
        }
        if let snapItems {
            let ordered = snapItems.orderedFrames(horizontal: horizontal)
            if !ordered.isEmpty {
                return ordered.map { BernScrollPageItem(key: nil, start: $0.start, end: $0.end) }
            }
        }
        return []
    }

    func performPage(delta: Int, scrollToKey: @MainActor (AnyHashable, Bool) -> Void) {
        guard delta != 0 else { return }
        #if os(macOS)
        if let controller = appKitControllerStorage, controller.performPage(delta: delta) {
            return
        }
        #endif
        let horizontal = axis == .horizontal
        let viewport = items?.viewport ?? .zero
        let viewLength = horizontal ? viewport.width : viewport.height
        guard viewLength > 0 else { return }
        let currentOffset = pendingPageOffset ?? items?.inferredOffset(horizontal: horizontal) ?? 0
        let sorted = pageItems(horizontal: horizontal, fallbackOffset: currentOffset)
        guard !sorted.isEmpty else { return }
        let lastEnd = sorted.last?.end ?? 0
        let maxOffset = max(0, lastEnd - viewLength)
        guard let result = BernScrollPaging.target(
            items: sorted,
            originOffset: currentOffset,
            viewportLength: viewLength,
            minOffset: 0,
            maxOffset: maxOffset,
            delta: delta
        ), result.moved, let key = result.key else { return }
        pageToken += 1
        let token = pageToken
        pendingPageOffset = result.offset
        pendingPageKey = key
        updateDrivingState()
        clearScrollTarget()
        items?.selectPosition(key)
        scrollToKey(key, !reduceMotion)
        let delay: Duration = reduceMotion ? .milliseconds(50) : .milliseconds(320)
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: delay)
            self?.clearPendingPage(token: token)
        }
    }
}

private struct BernScrollInteractionKey: EnvironmentKey {
    static let defaultValue: BernScrollInteractionHost? = nil
}

extension EnvironmentValues {
    var bernScrollInteraction: BernScrollInteractionHost? {
        get { self[BernScrollInteractionKey.self] }
        set { self[BernScrollInteractionKey.self] = newValue }
    }
}

private struct BernScrollInteraction: ViewModifier {
    let axis: Axis
    let hasSnap: Bool
    let hasPosition: Bool
    let hasBrowsing: Bool
    @Environment(\.bernSnapItems) private var snapItems
    @Environment(\.bernSnapCenter) private var snapCenter
    @Environment(\.bernScrollItems) private var scrollItems
    @Environment(\.bernScrollBrowsingSink) private var browsingSink
    @BernReducedMotion private var reduce
    @StateObject private var host = BernScrollInteractionHost()

    func body(content: Content) -> some View {
        host.axis = axis
        host.snapItems = hasSnap ? snapItems : nil
        host.snapCenter = hasSnap ? snapCenter : false
        if hasPosition {
            host.items = scrollItems
            host.updateDrivingState()
        }
        host.browsingSink = hasBrowsing ? browsingSink : nil
        host.reduceMotion = reduce || bernForcedReduceMotion
        #if os(macOS)
        host.appKitController?.syncRegistration()
        #endif
        return content.environment(\.bernScrollInteraction, host)
    }
}

private struct BernScrollInteractionContent: ViewModifier {
    @Environment(\.bernScrollInteraction) private var host

    func body(content: Content) -> some View {
        #if os(macOS)
        content.background {
            if let host {
                BernScrollInteractionProbe(host: host)
                    .frame(width: 0, height: 0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
        #else
        content
        #endif
    }
}

private struct BernScrollPage: ViewModifier {
    let page: Int64
    let axis: Axis
    let hasPosition: Bool
    @Environment(\.bernScrollInteraction) private var host
    @Environment(\.bernScrollItems) private var parentItems
    @State private var ownItems = BernScrollItems()
    @State private var lastPage: Int64?

    func body(content: Content) -> some View {
        let items = hasPosition ? parentItems : ownItems
        if let host, let items {
            host.items = items
            host.updateDrivingState()
        }
        return ScrollViewReader { proxy in
            pagedContent(content)
                .onAppear {
                    if lastPage == nil { lastPage = page }
                }
                .onChange(of: page) { previous, next in
                    let from = lastPage ?? previous
                    lastPage = next
                    let delta = Int(next - from)
                    guard delta != 0 else { return }
                    host?.performPage(delta: delta) { key, animated in
                        let anchor: UnitPoint = axis == .horizontal ? .leading : .top
                        if animated {
                            withAnimation(.easeInOut(duration: 0.28)) {
                                proxy.scrollTo(key, anchor: anchor)
                            }
                        } else {
                            proxy.scrollTo(key, anchor: anchor)
                        }
                    }
                }
        }
    }

    @ViewBuilder
    private func pagedContent(_ content: Content) -> some View {
        if hasPosition {
            content
        } else {
            content
                .environment(\.bernScrollItems, ownItems)
                .coordinateSpace(.named(bernScrollSpace))
                .onGeometryChange(for: CGSize.self) { $0.size } action: { size in
                    ownItems.viewport = size
                }
        }
    }
}

private struct BernScrollWheelCross: ViewModifier {
    #if os(macOS)
    @Environment(\.bernScrollInteraction) private var host
    #endif

    func body(content: Content) -> some View {
        #if os(macOS)
        host?.setWheelCross(true)
        return content
            .onAppear { host?.setWheelCross(true) }
            .onDisappear { host?.setWheelCross(false) }
        #else
        content
        #endif
    }
}

private struct BernScrollDrag: ViewModifier {
    let enabled: Bool
    let axis: Axis
    #if os(macOS)
    @Environment(\.bernScrollInteraction) private var host
    #endif

    func body(content: Content) -> some View {
        #if os(macOS)
        host?.setDragScroll(enabled)
        return content
            .onAppear { host?.setDragScroll(enabled) }
            .onChange(of: enabled) { _, now in host?.setDragScroll(now) }
            .onDisappear { host?.setDragScroll(false) }
        #else
        let _ = (enabled, axis)
        return content
        #endif
    }
}

struct BernCoversWindow: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

private struct BernInSplitDetailKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Inside a `SplitView` detail column, which sits beside the sidebar
    /// rather than covering it.
    var bernInSplitDetail: Bool {
        get { self[BernInSplitDetailKey.self] }
        set { self[BernInSplitDetailKey.self] = newValue }
    }
}

private struct BernSidebarToggleHidden: ViewModifier {
    @Environment(\.bernInSplitDetail) private var inSplitDetail

    func body(content: Content) -> some View {
        content.preference(key: BernCoversWindow.self, value: !inSplitDetail)
    }
}

private struct BernWindowCoveredKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var bernWindowCovered: Bool {
        get { self[BernWindowCoveredKey.self] }
        set { self[BernWindowCoveredKey.self] = newValue }
    }
}

struct BernHasActiveToolbar: PreferenceKey {
    static let defaultValue = false
    static func reduce(value: inout Bool, nextValue: () -> Bool) { value = value || nextValue() }
}

private struct BernHasActiveToolbarKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var bernHasActiveToolbar: Bool {
        get { self[BernHasActiveToolbarKey.self] }
        set { self[BernHasActiveToolbarKey.self] = newValue }
    }
}

@MainActor
@Observable
final class BernCover {
    var covered = false
    var hasActiveToolbar = false
}

private struct BernCoverRoot: ViewModifier {
    @State private var cover = BernCover()

    func body(content: Content) -> some View {
        content
            .onPreferenceChange(BernCoversWindow.self) { covered in
                cover.covered = covered
            }
            .onPreferenceChange(BernHasActiveToolbar.self) { hasActiveToolbar in
                cover.hasActiveToolbar = hasActiveToolbar
            }
            .environment(\.bernWindowCovered, cover.covered)
            .environment(\.bernHasActiveToolbar, cover.hasActiveToolbar)
    }
}

private struct BernInertKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Inside a `Stack` that is not enabled: covered by another page,
    /// mounted but out of reach.
    var bernInert: Bool {
        get { self[BernInertKey.self] }
        set { self[BernInertKey.self] = newValue }
    }
}

private struct BernColumnFollowsInert: ViewModifier {
    @Environment(\.bernInert) private var inert

    func body(content: Content) -> some View {
        content.disabled(inert).accessibilityHidden(inert)
    }
}

/// Evaluates `bernInert` at the toolbar's exact position in the view
/// hierarchy so inline toolbars inside a covered `SplitView` detail
/// column yield just like toolbar modifier components.
struct BernActiveToolbarGate<Content: View>: View {
    @Environment(\.bernInert) private var inert
    @ViewBuilder let content: () -> Content

    var body: some View {
        if !inert {
            content()
        }
    }
}

#if os(macOS)
/// Shared geometry between a macOS `SplitView`'s persistent `DetailFooter`
/// and the detail column (including pushed `NavigationStack` destinations).
@MainActor
@Observable
final class BernDetailFooterState {
    var height: CGFloat = 0
    var trailing: CGFloat = 0
}

private struct BernDetailFooterKey: EnvironmentKey {
    static let defaultValue: BernDetailFooterState? = nil
}

extension EnvironmentValues {
    var bernDetailFooter: BernDetailFooterState? {
        get { self[BernDetailFooterKey.self] }
        set { self[BernDetailFooterKey.self] = newValue }
    }
}
#endif

/// The detail column's main body (and pushed navigation destinations inside
/// it): on macOS, when the enclosing `SplitView` has a `DetailFooter`, leaves
/// room for it at the bottom and tracks any trailing inspector inset; on other
/// platforms, passes the content straight through.
struct BernDetailContent<Content: View>: View {
    #if os(macOS)
    @Environment(\.bernDetailFooter) private var footer
    #endif
    @ViewBuilder let content: () -> Content

    var body: some View {
        #if os(macOS)
        if let footer {
            VStack(spacing: 0) {
                content()
            }
            .padding(.bottom, footer.height)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .onGeometryChange(for: CGFloat.self) { $0.safeAreaInsets.trailing } action: { trailing in
                if abs(footer.trailing - trailing) > 0.5 {
                    footer.trailing = trailing
                }
            }
        } else {
            content()
        }
        #else
        content()
        #endif
    }
}

/// A split view whose sidebar column collapses without animation while a
/// covering layer hides it on macOS, so the sidebar's tracking separator
/// does not push the covering page's toolbar items inward; the previous
/// column visibility returns when the cover leaves.
///
/// An optional `DetailFooter` stays pinned at the bottom of the detail column
/// even when a `NavigationStack` inside it pushes a destination (on macOS,
/// `NavigationSplitView` replaces the whole detail column on push, so the
/// footer sits alongside the split view and reserves room via the environment).
enum BernSplitViewPersistence {
    static let minWidth: CGFloat = 180
    static let defaultWidth: CGFloat = 210
    static let maxWidth: CGFloat = 480

    static func defaultsKey(
        forKey persistKey: String,
        bundleID: String? = Bundle.main.bundleIdentifier
    ) -> String {
        let bundle = (bundleID?.isEmpty == false ? bundleID! : "app")
        return "BernSidebarWidth.\(bundle).\(persistKey)"
    }

    static func savedWidth(forKey persistKey: String) -> CGFloat? {
        #if os(macOS)
        let key = defaultsKey(forKey: persistKey)
        guard let value = UserDefaults.standard.object(forKey: key) as? Double,
              value.isFinite, value > 0
        else { return nil }
        return min(max(CGFloat(value), minWidth), maxWidth).rounded()
        #else
        return nil
        #endif
    }

    static func initialWidth(forKey persistKey: String) -> CGFloat {
        savedWidth(forKey: persistKey) ?? defaultWidth
    }

    static func saveWidth(_ width: CGFloat, forKey persistKey: String) {
        #if os(macOS)
        guard width.isFinite, width >= minWidth, width <= maxWidth else { return }
        let clamped = Double(min(max(width, minWidth), maxWidth).rounded())
        UserDefaults.standard.set(clamped, forKey: defaultsKey(forKey: persistKey))
        #endif
    }
}

struct BernSplitView<Sidebar: View, Detail: View, Footer: View>: View {
    var collapsed: Binding<Bool>? = nil
    var selectionID: AnyHashable? = nil
    var persistWidth: Bool = false
    var persistKey: String? = nil
    let hasFooter: Bool
    @ViewBuilder let sidebar: () -> Sidebar
    @ViewBuilder let detail: () -> Detail
    @ViewBuilder let footer: () -> Footer
    @State private var visibility: NavigationSplitViewVisibility
    @Environment(\.bernWindowCovered) private var windowCovered
    @Environment(\.bernInert) private var inert
    private var covered: Bool { windowCovered || inert }
    #if os(macOS)
    @State private var savedVisibility: NavigationSplitViewVisibility
    @State private var holding = false
    @State private var sidebarWidth: CGFloat = 0
    @State private var detailFooter = BernDetailFooterState()
    #elseif os(iOS)
    @Environment(\.horizontalSizeClass) private var sizeClass
    #endif

    init(
        collapsed: Binding<Bool>? = nil,
        selectionID: AnyHashable? = nil,
        persistWidth: Bool = false,
        persistKey: String? = nil,
        @ViewBuilder sidebar: @escaping () -> Sidebar,
        @ViewBuilder detail: @escaping () -> Detail,
        @ViewBuilder footer: @escaping () -> Footer
    ) {
        self.collapsed = collapsed
        self.selectionID = selectionID
        self.persistWidth = persistWidth
        self.persistKey = persistKey
        self.hasFooter = true
        self.sidebar = sidebar
        self.detail = detail
        self.footer = footer
        let initial: NavigationSplitViewVisibility = collapsed?.wrappedValue == true ? .detailOnly : .all
        _visibility = State(initialValue: initial)
        #if os(macOS)
        _savedVisibility = State(initialValue: initial)
        #endif
    }

    init(
        collapsed: Binding<Bool>? = nil,
        selectionID: AnyHashable? = nil,
        persistWidth: Bool = false,
        persistKey: String? = nil,
        @ViewBuilder sidebar: @escaping () -> Sidebar,
        @ViewBuilder detail: @escaping () -> Detail
    ) where Footer == EmptyView {
        self.collapsed = collapsed
        self.selectionID = selectionID
        self.persistWidth = persistWidth
        self.persistKey = persistKey
        self.hasFooter = false
        self.sidebar = sidebar
        self.detail = detail
        self.footer = { EmptyView() }
        let initial: NavigationSplitViewVisibility = collapsed?.wrappedValue == true ? .detailOnly : .all
        _visibility = State(initialValue: initial)
        #if os(macOS)
        _savedVisibility = State(initialValue: initial)
        #endif
    }

    var body: some View {
        #if os(macOS)
        ZStack {
            ZStack(alignment: .bottomLeading) {
                NavigationSplitView(
                    columnVisibility: $visibility,
                    sidebar: {
                        if hasFooter {
                            sidebar()
                                .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { width in
                                    if abs(sidebarWidth - width) > 0.5 {
                                        sidebarWidth = width
                                    }
                                }
                                .environment(\.bernInert, covered)
                        } else {
                            sidebar()
                                .environment(\.bernInert, covered)
                        }
                    },
                    detail: {
                        detail()
                            .toolbar(removing: covered ? .sidebarToggle : nil)
                            .environment(\.bernInert, covered)
                    }
                )
                .environment(\.bernDetailFooter, hasFooter ? detailFooter : nil)
                .background {
                    if persistWidth, let persistKey {
                        BernSplitWidthObserver(
                            persistKey: persistKey,
                            collapsed: visibility == .detailOnly,
                            covered: covered
                        )
                    }
                }
                if hasFooter {
                    footer()
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { height in
                            if abs(detailFooter.height - height) > 0.5 {
                                detailFooter.height = height
                            }
                        }
                        .bernColumnFollowsInert()
                        .environment(\.bernInert, covered)
                        .padding(.leading, visibility == .detailOnly ? 0 : sidebarWidth)
                        .padding(.trailing, detailFooter.trailing)
                }
            }
            .opacity(holding ? 0 : 1)
            .onChange(of: collapsed?.wrappedValue) { _, want in
                guard let want else { return }
                let target: NavigationSplitViewVisibility = want ? .detailOnly : .all
                if covered {
                    savedVisibility = target
                } else if visibility != target {
                    visibility = target
                }
            }
            .onChange(of: visibility) { _, now in
                guard !covered, let collapsed else { return }
                let isCollapsed = (now == .detailOnly)
                if collapsed.wrappedValue != isCollapsed {
                    collapsed.wrappedValue = isCollapsed
                }
            }
            BernSplitHold(
                covered: covered,
                onHold: { active in holding = active },
                collapse: {
                    var transaction = Transaction()
                    transaction.disablesAnimations = true
                    withTransaction(transaction) {
                        savedVisibility = visibility
                        visibility = .detailOnly
                    }
                },
                restore: {
                    var transaction = Transaction()
                    transaction.disablesAnimations = true
                    withTransaction(transaction) {
                        visibility = savedVisibility
                    }
                }
            )
            .ignoresSafeArea(.container)
        }
        #else
        NavigationSplitView(columnVisibility: $visibility, sidebar: {
            sidebar().environment(\.bernInert, covered)
        }) {
            if hasFooter {
                VStack(alignment: .leading, spacing: 0) {
                    detail()
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    footer()
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .environment(\.bernInert, covered)
            } else {
                detail()
                    .environment(\.bernInert, covered)
            }
        }
            .onChange(of: collapsed?.wrappedValue) { _, want in
                guard let want else { return }
                let target: NavigationSplitViewVisibility = want ? .detailOnly : .all
                if visibility != target {
                    visibility = target
                }
            }
            .onChange(of: visibility) { _, now in
                guard let collapsed else { return }
                #if os(iOS)
                guard sizeClass == .regular else { return }
                #endif
                let isCollapsed = (now == .detailOnly)
                if collapsed.wrappedValue != isCollapsed {
                    collapsed.wrappedValue = isCollapsed
                }
            }
        #endif
    }
}

private struct BernSidebarToggleFollowsCover: ViewModifier {
    @Environment(\.bernWindowCovered) private var windowCovered
    @Environment(\.bernInert) private var inert
    @Environment(\.bernHasActiveToolbar) private var hasActiveToolbar
    // A split view out of reach has no button to show its sidebar either.
    private var covered: Bool { windowCovered || inert }

    func body(content: Content) -> some View {
        #if os(tvOS)
        content
        #elseif os(macOS)
        // A toolbar left with no item shrinks to the title bar and moves
        // the window's content up; when a covering layer leaves no active
        // toolbar over the hidden split view, a 1pt item holds its height.
        let holdHeight = covered && !hasActiveToolbar
        if #available(macOS 26.0, *) {
            content
                .toolbar(removing: covered ? .sidebarToggle : nil)
                .toolbar {
                    if holdHeight {
                        ToolbarItem(placement: .navigation) { BernToolbarSpace() }
                            .sharedBackgroundVisibility(.hidden)
                    }
                }
        } else {
            content
                .toolbar(removing: covered ? .sidebarToggle : nil)
                .toolbar {
                    if holdHeight {
                        ToolbarItem(placement: .navigation) { BernToolbarSpace() }
                    }
                }
        }
        #else
        content.toolbar(removing: covered ? .sidebarToggle : nil)
        #endif
    }
}

#if os(macOS)
/// Room in a toolbar that shows nothing and takes no clicks.
private struct BernToolbarSpace: View {
    var body: some View {
        Color.clear
            .frame(width: 1, height: 28)
            .allowsHitTesting(false)
            .accessibilityHidden(true)
    }
}
#endif

// MARK: - Scroll browsing

/// Allows interaction controllers to publish active wheel/drag scrolling to
/// the scroll view's `browsing` binding on all system versions.
@MainActor
struct BernScrollBrowsingSink {
    let binding: Binding<Bool>

    func set(_ active: Bool) {
        if binding.wrappedValue != active {
            binding.wrappedValue = active
        }
    }
}

private struct BernScrollBrowsingSinkKey: EnvironmentKey {
    static let defaultValue: BernScrollBrowsingSink? = nil
}

extension EnvironmentValues {
    var bernScrollBrowsingSink: BernScrollBrowsingSink? {
        get { self[BernScrollBrowsingSinkKey.self] }
        set { self[BernScrollBrowsingSinkKey.self] = newValue }
    }
}

/// Modern SwiftUI reports phases itself. Earlier systems observe the native
/// scroll view from inside its content, without installing another gesture.
private struct BernScrollBrowsing: ViewModifier {
    let browsing: Binding<Bool>
    #if !os(watchOS)
    @StateObject private var activity = BernScrollBrowsingActivity()
    #endif

    func body(content: Content) -> some View {
        let sink = BernScrollBrowsingSink(binding: browsing)
        #if os(watchOS)
        content.onScrollPhaseChange { _, phase in
            let byHand = phase == .tracking || phase == .interacting || phase == .decelerating
            if browsing.wrappedValue != byHand { browsing.wrappedValue = byHand }
        }
        .environment(\.bernScrollBrowsingSink, sink)
        #else
        if #available(macOS 15.0, iOS 18.0, tvOS 18.0, *) {
            content.onScrollPhaseChange { _, phase in
                let byHand = phase == .tracking || phase == .interacting || phase == .decelerating
                if browsing.wrappedValue != byHand { browsing.wrappedValue = byHand }
            }
            .environment(\.bernScrollBrowsingSink, sink)
        } else {
            content.environment(\.bernScrollBrowsingContext,
                BernScrollBrowsingContext(activity: activity, binding: browsing))
                .environment(\.bernScrollBrowsingSink, sink)
        }
        #endif
    }
}

#if os(watchOS)
private struct BernScrollBrowsingContent: ViewModifier {
    func body(content: Content) -> some View { content }
}
#else
@MainActor
private struct BernScrollBrowsingContext {
    let activity: BernScrollBrowsingActivity
    let binding: Binding<Bool>
}

private struct BernScrollBrowsingContextKey: EnvironmentKey {
    static let defaultValue: BernScrollBrowsingContext? = nil
}

private extension EnvironmentValues {
    var bernScrollBrowsingContext: BernScrollBrowsingContext? {
        get { self[BernScrollBrowsingContextKey.self] }
        set { self[BernScrollBrowsingContextKey.self] = newValue }
    }
}

private struct BernScrollBrowsingContent: ViewModifier {
    @Environment(\.bernScrollBrowsingContext) private var context

    func body(content: Content) -> some View {
        content.background {
            if let context {
                BernScrollBrowsingProbe(context: context)
                    .frame(width: 0, height: 0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
    }
}

#if os(macOS)
private typealias BernBrowsingScrollView = NSScrollView
#else
private typealias BernBrowsingScrollView = UIScrollView
#endif

/// One session per SwiftUI scroll view. Group content may mount several
/// probes; they share a native observer and only the last removal detaches it.
/// Publications are coalesced on the main queue: layout and dismantle must
/// never publish synchronously, nor may an old release clear a new owner.
@MainActor
private final class BernScrollBrowsingActivity: ObservableObject {
    private var binding: Binding<Bool>?
    private var sources: [UUID: Bool] = [:]
    private var observers: [ObjectIdentifier: BernNativeScrollBrowsingObserver] = [:]
    private var pending = false

    func bind(_ binding: Binding<Bool>) {
        self.binding = binding
        publish()
    }

    func acquire() -> UUID {
        let id = UUID()
        sources[id] = false
        publish()
        return id
    }

    func report(_ id: UUID, _ active: Bool) {
        guard let old = sources[id], old != active else { return }
        sources[id] = active
        publish()
    }

    func release(_ id: UUID) {
        guard sources.removeValue(forKey: id) != nil else { return }
        publish()
    }

    private func publish() {
        guard !pending else { return }
        pending = true
        // Keep the final idle publication alive after the view is dismantled.
        // Read the current sources and binding, not an obsolete snapshot.
        DispatchQueue.main.async { [self] in
            pending = false
            let active = sources.values.contains(true)
            if let binding, binding.wrappedValue != active { binding.wrappedValue = active }
        }
    }

    func attach(to scroll: BernBrowsingScrollView, owner: UUID) {
        let key = ObjectIdentifier(scroll)
        if let observer = observers[key], observer.scrollView === scroll {
            observer.owners.insert(owner)
            return
        }
        // Object identifiers can be reused after a native scroll view dies.
        if let old = observers.removeValue(forKey: key) {
            old.stop()
            release(old.source)
        }
        let observer = BernNativeScrollBrowsingObserver(scrollView: scroll, activity: self, source: acquire())
        observer.owners.insert(owner)
        observers[key] = observer
        observer.start()
    }

    func detach(from key: ObjectIdentifier, owner: UUID) {
        guard let observer = observers[key], observer.owners.remove(owner) != nil,
              observer.owners.isEmpty else { return }
        observer.stop()
        observers.removeValue(forKey: key)
        release(observer.source)
    }
}

/// A mounted probe owns a lease, not the binding. Updating or moving it
/// releases only that lease; callbacks queued by older observers are inert.
@MainActor
private final class BernScrollBrowsingAttachment {
    private let owner = UUID()
    private var context: BernScrollBrowsingContext?
    private var scroll: ObjectIdentifier?
    private var dismantled = false

    func update(_ context: BernScrollBrowsingContext) {
        guard !dismantled else { return }
        if self.context?.activity !== context.activity { connect(to: nil) }
        self.context = context
        context.activity.bind(context.binding)
    }

    func connect(to view: BernBrowsingScrollView?) {
        guard !dismantled else { return }
        let key = view.map(ObjectIdentifier.init)
        guard key != scroll else { return }
        if let scroll { context?.activity.detach(from: scroll, owner: owner) }
        scroll = key
        if let view { context?.activity.attach(to: view, owner: owner) }
    }

    func dismantle() {
        connect(to: nil)
        context = nil
        dismantled = true
    }
}

#if os(macOS)
private struct BernScrollBrowsingProbe: NSViewRepresentable {
    let context: BernScrollBrowsingContext

    func makeNSView(context: Context) -> BernScrollBrowsingProbeView { BernScrollBrowsingProbeView() }
    func updateNSView(_ view: BernScrollBrowsingProbeView, context: Context) {
        view.attachment.update(self.context)
        view.connect()
    }
    static func dismantleNSView(_ view: BernScrollBrowsingProbeView, coordinator: ()) {
        view.attachment.dismantle()
    }
}

@MainActor
private final class BernScrollBrowsingProbeView: NSView {
    let attachment = BernScrollBrowsingAttachment()

    override var intrinsicContentSize: NSSize { .zero }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow !== window { attachment.connect(to: nil) }
        super.viewWillMove(toWindow: newWindow)
    }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); connect() }
    override func viewDidMoveToSuperview() { super.viewDidMoveToSuperview(); connect() }
    override func layout() { super.layout(); connect() }

    func connect() {
        attachment.connect(to: window == nil ? nil : enclosingScrollView)
    }
}

/// AppKit documents these notifications as main-thread, user-initiated
/// live scrolling (gestures and scroller tracking), not clip-view movement.
/// Legacy wheel devices need not send a start/end pair: an unbracketed
/// didLiveScroll is a discrete action, not an indefinitely active gesture.
@MainActor
private final class BernNativeScrollBrowsingObserver: NSObject {
    weak var scrollView: NSScrollView?
    var owners: Set<UUID> = []
    let source: UUID
    private weak var activity: BernScrollBrowsingActivity?
    private var observing = false
    private var live = false
    private var revision = 0

    init(scrollView: NSScrollView, activity: BernScrollBrowsingActivity, source: UUID) {
        self.scrollView = scrollView
        self.activity = activity
        self.source = source
        super.init()
    }

    func start() {
        guard !observing, let scrollView else { return }
        observing = true
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(began(_:)), name: NSScrollView.willStartLiveScrollNotification, object: scrollView)
        center.addObserver(self, selector: #selector(changed(_:)), name: NSScrollView.didLiveScrollNotification, object: scrollView)
        center.addObserver(self, selector: #selector(ended(_:)), name: NSScrollView.didEndLiveScrollNotification, object: scrollView)
        center.addObserver(self, selector: #selector(inactive(_:)), name: NSApplication.didResignActiveNotification, object: nil)
    }

    func stop() {
        observing = false
        revision += 1
        live = false
        NotificationCenter.default.removeObserver(self)
        activity?.report(source, false)
    }

    @objc private func began(_ note: Notification) {
        guard observing, note.object as? NSScrollView === scrollView else { return }
        revision += 1
        live = true
        activity?.report(source, true)
    }

    @objc private func changed(_ note: Notification) {
        guard observing, note.object as? NSScrollView === scrollView else { return }
        activity?.report(source, true)
        guard !live else { return }
        revision += 1
        let current = revision
        // No timeout guesses an end that AppKit never reports for a wheel
        // tick. Publish the action, then finish it on the following turn.
        DispatchQueue.main.async { [weak self] in
            guard let self, self.observing, !self.live, self.revision == current else { return }
            self.activity?.report(self.source, false)
        }
    }

    @objc private func ended(_ note: Notification) {
        guard observing, note.object as? NSScrollView === scrollView else { return }
        finish()
    }

    @objc private func inactive(_ note: Notification) { finish() }

    private func finish() {
        revision += 1
        live = false
        activity?.report(source, false)
    }
}
#else
private struct BernScrollBrowsingProbe: UIViewRepresentable {
    let context: BernScrollBrowsingContext

    func makeUIView(context: Context) -> BernScrollBrowsingProbeView { BernScrollBrowsingProbeView() }
    func updateUIView(_ view: BernScrollBrowsingProbeView, context: Context) {
        view.attachment.update(self.context)
        view.connect()
    }
    static func dismantleUIView(_ view: BernScrollBrowsingProbeView, coordinator: ()) {
        view.attachment.dismantle()
    }
}

@MainActor
private final class BernScrollBrowsingProbeView: UIView {
    let attachment = BernScrollBrowsingAttachment()

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        accessibilityElementsHidden = true
    }
    required init?(coder: NSCoder) { nil }
    override var intrinsicContentSize: CGSize { .zero }
    override func willMove(toWindow newWindow: UIWindow?) {
        if newWindow !== window { attachment.connect(to: nil) }
        super.willMove(toWindow: newWindow)
    }
    override func didMoveToWindow() { super.didMoveToWindow(); connect() }
    override func didMoveToSuperview() { super.didMoveToSuperview(); connect() }
    override func layoutSubviews() { super.layoutSubviews(); connect() }

    func connect() {
        let scroll = window == nil ? nil : sequence(first: superview, next: { $0?.superview })
            .lazy.compactMap { $0 as? UIScrollView }.first
        attachment.connect(to: scroll)
    }
}

/// CADisplayLink retains its target. Keep the observer weak so that a removed
/// probe cannot retain its view tree through the run loop, even during teardown.
@MainActor
private final class BernScrollBrowsingDisplayTarget: NSObject {
    weak var observer: BernNativeScrollBrowsingObserver?

    init(_ observer: BernNativeScrollBrowsingObserver) {
        self.observer = observer
        super.init()
    }
    @objc func tick(_ link: CADisplayLink) {
        guard let observer else { link.invalidate(); return }
        observer.tick()
    }
}

@MainActor
private final class BernNativeScrollBrowsingObserver: NSObject {
    weak var scrollView: UIScrollView?
    var owners: Set<UUID> = []
    let source: UUID
    private weak var activity: BernScrollBrowsingActivity?
    private weak var pan: UIPanGestureRecognizer?
    private var displayLink: CADisplayLink?
    private var observing = false
    private var suspended = false

    init(scrollView: UIScrollView, activity: BernScrollBrowsingActivity, source: UUID) {
        self.scrollView = scrollView
        self.activity = activity
        self.source = source
        super.init()
    }

    func start() {
        guard !observing, let scrollView else { return }
        observing = true
        suspended = !isForeground
        pan = scrollView.panGestureRecognizer
        pan?.addTarget(self, action: #selector(panChanged(_:)))
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(suspend(_:)), name: UIApplication.willResignActiveNotification, object: nil)
        center.addObserver(self, selector: #selector(resume(_:)), name: UIApplication.didBecomeActiveNotification, object: nil)
        if let scene = scrollView.window?.windowScene {
            center.addObserver(self, selector: #selector(suspend(_:)), name: UIScene.willDeactivateNotification, object: scene)
            center.addObserver(self, selector: #selector(resume(_:)), name: UIScene.didActivateNotification, object: scene)
        }
        // A replacement probe may arrive during a drag or its momentum.
        // isTracking alone can mean a touch that has not become a scroll.
        if scrollView.isDragging || scrollView.isDecelerating || pan?.state == .began || pan?.state == .changed {
            begin()
        }
    }

    func stop() {
        observing = false
        pan?.removeTarget(self, action: #selector(panChanged(_:)))
        pan = nil
        NotificationCenter.default.removeObserver(self)
        finish()
    }

    @objc private func panChanged(_ sender: UIPanGestureRecognizer) {
        guard observing, !suspended, sender === pan else { return }
        switch sender.state {
        case .began, .changed: begin()
        // UIKit may not have installed its deceleration state when targets
        // see ended/cancelled. The active link samples after event delivery.
        default: break
        }
    }

    private func begin() {
        guard observing, !suspended else { return }
        activity?.report(source, true)
        guard displayLink == nil else { return }
        let link = CADisplayLink(target: BernScrollBrowsingDisplayTarget(self), selector: #selector(BernScrollBrowsingDisplayTarget.tick(_:)))
        displayLink = link
        link.add(to: .main, forMode: .common)
    }

    func tick() {
        guard observing, !suspended, let scrollView, scrollView.window != nil,
              scrollView.isDragging || scrollView.isTracking || scrollView.isDecelerating else {
            finish()
            return
        }
    }

    @objc private func suspend(_ note: Notification) {
        suspended = true
        finish()
    }

    @objc private func resume(_ note: Notification) { suspended = !isForeground }

    private var isForeground: Bool {
        if let scene = scrollView?.window?.windowScene { return scene.activationState == .foregroundActive }
        return UIApplication.shared.applicationState == .active
    }

    private func finish() {
        displayLink?.invalidate()
        displayLink = nil
        activity?.report(source, false)
    }
}
#endif
#endif

private struct BernKeyedNudge<Key: Equatable>: ViewModifier {
    let key: @MainActor () -> Key
    let peak: Double
    let motion: BernMotion
    @State private var mounted = false
    @State private var scale = 1.0
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        content
            .scaleEffect(reduce || bernForcedReduceMotion ? 1 : scale)
            .task(id: key()) {
                guard mounted else { mounted = true; return }
                guard !(reduce || bernForcedReduceMotion) else { scale = 1; return }
                withAnimation(.easeOut(duration: 0.09)) { scale = peak }
                do { try await Task.sleep(for: .seconds(0.09)) } catch { return }
                guard !Task.isCancelled else { return }
                withAnimation(motion.animation) { scale = 1 }
            }
    }
}

// MARK: - Scroll offset restoration

@MainActor
private var bernFallbackScrollOffsets: [String: Double] = [:]

@MainActor
private func bernLoadScrollOffset(_ key: String, window: BernWindowContext?) -> Double? {
    if let window {
        return window.scrollOffsets[key]
    }
    return bernFallbackScrollOffsets[key]
}

@MainActor
private func bernSaveScrollOffset(_ key: String, offset: Double, window: BernWindowContext?) {
    guard !key.isEmpty, offset.isFinite else { return }
    let clamped = max(0, offset)
    if let window {
        window.scrollOffsets[key] = clamped
    } else {
        bernFallbackScrollOffsets[key] = clamped
    }
}

#if os(watchOS)
private struct BernWatchScrollMetrics: Equatable, Sendable {
    let offset: Double
    let maxOffset: Double
    let viewLength: Double
}

private struct BernScrollRestore: ViewModifier {
    let key: String
    let axis: Axis
    let hasPosition: Bool
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @State private var scrollPosition = ScrollPosition(edge: .top)
    @State private var activeKey = ""
    @State private var initialized = false
    @State private var pendingTarget: Double?
    @State private var lastApplied: Double?
    @State private var userInteracting = false
    @State private var lastOffset: Double = 0

    func body(content: Content) -> some View {
        let horizontal = axis == .horizontal
        let base = content
            .onScrollPhaseChange { _, phase in
                let byHand = phase == .tracking || phase == .interacting || phase == .decelerating
                userInteracting = byHand
                if byHand, pendingTarget != nil {
                    pendingTarget = nil
                    lastApplied = nil
                }
            }
            .onScrollGeometryChange(for: BernWatchScrollMetrics.self) { geometry in
                let offset = horizontal
                    ? geometry.contentOffset.x + geometry.contentInsets.leading
                    : geometry.contentOffset.y + geometry.contentInsets.top
                let contentLen = horizontal ? geometry.contentSize.width : geometry.contentSize.height
                let viewLen = horizontal ? geometry.containerSize.width : geometry.containerSize.height
                let maxOffset = max(0, contentLen - viewLen)
                return BernWatchScrollMetrics(offset: max(0, offset), maxOffset: maxOffset, viewLength: viewLen)
            } action: { _, metrics in
                lastOffset = metrics.offset
                if let target = pendingTarget {
                    if userInteracting {
                        pendingTarget = nil
                        lastApplied = nil
                        if !activeKey.isEmpty {
                            bernSaveScrollOffset(activeKey, offset: metrics.offset, window: window)
                        }
                    } else {
                        applyPending(target: target, metrics: metrics, horizontal: horizontal)
                    }
                } else if !activeKey.isEmpty {
                    bernSaveScrollOffset(activeKey, offset: metrics.offset, window: window)
                }
            }
            .onAppear { switchKey(to: key) }
            .onChange(of: key) { _, next in switchKey(to: next) }
            .onDisappear {
                if !activeKey.isEmpty, pendingTarget == nil {
                    bernSaveScrollOffset(activeKey, offset: lastOffset, window: window)
                }
            }
        if hasPosition {
            base
        } else {
            base.scrollPosition($scrollPosition)
        }
    }

    private func switchKey(to next: String) {
        if initialized, next == activeKey { return }
        if initialized, !activeKey.isEmpty, pendingTarget == nil {
            bernSaveScrollOffset(activeKey, offset: lastOffset, window: window)
        }
        let hadKey = initialized && !activeKey.isEmpty
        initialized = true
        activeKey = next
        userInteracting = false
        lastApplied = nil
        if !next.isEmpty {
            if let saved = bernLoadScrollOffset(next, window: window) {
                pendingTarget = max(0, saved)
            } else if hadKey {
                pendingTarget = 0
            } else {
                pendingTarget = nil
            }
        } else {
            pendingTarget = nil
        }
    }

    private func applyPending(target: Double, metrics: BernWatchScrollMetrics, horizontal: Bool) {
        guard !hasPosition, metrics.viewLength > 0 else { return }
        if target <= 0 {
            var tx = Transaction()
            tx.disablesAnimations = true
            withTransaction(tx) {
                if horizontal { scrollPosition.scrollTo(x: 0) } else { scrollPosition.scrollTo(y: 0) }
            }
            pendingTarget = nil
            lastApplied = nil
            return
        }
        guard metrics.maxOffset > 0 else { return }
        let clamped = min(target, metrics.maxOffset)
        if lastApplied != clamped {
            lastApplied = clamped
            var tx = Transaction()
            tx.disablesAnimations = true
            withTransaction(tx) {
                if horizontal { scrollPosition.scrollTo(x: clamped) } else { scrollPosition.scrollTo(y: clamped) }
            }
        }
        if metrics.maxOffset >= target - 0.5 && abs(metrics.offset - clamped) <= 2.0 {
            pendingTarget = nil
            lastApplied = nil
        }
    }
}

private struct BernScrollRestoreContent: ViewModifier {
    func body(content: Content) -> some View { content }
}
#else
#if os(macOS)
private typealias BernRestoreScrollView = NSScrollView
#else
private typealias BernRestoreScrollView = UIScrollView
#endif

private struct BernScrollRestoreKey: EnvironmentKey {
    static let defaultValue: BernScrollRestoreSession? = nil
}

private extension EnvironmentValues {
    var bernScrollRestore: BernScrollRestoreSession? {
        get { self[BernScrollRestoreKey.self] }
        set { self[BernScrollRestoreKey.self] = newValue }
    }
}

private struct BernScrollRestore: ViewModifier {
    let key: String
    let axis: Axis
    let hasPosition: Bool
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @StateObject private var session = BernScrollRestoreSession()

    func body(content: Content) -> some View {
        let _ = hasPosition
        session.configure(key: key, axis: axis, window: window)
        return content
            .environment(\.bernScrollRestore, session)
            .onChange(of: key) { _, next in
                session.configure(key: next, axis: axis, window: window)
            }
            .onDisappear {
                session.flush()
            }
    }
}

private struct BernScrollRestoreContent: ViewModifier {
    @Environment(\.bernScrollRestore) private var session

    func body(content: Content) -> some View {
        content.background {
            if let session {
                BernScrollRestoreProbe(session: session)
                    .frame(width: 0, height: 0)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
    }
}

@MainActor
private final class BernScrollRestoreSession: ObservableObject {
    private weak var window: BernWindowContext?
    private var axis: Axis = .vertical
    private var activeKey = ""
    private var initialized = false
    private var pendingTarget: Double?
    private var lastApplied: Double?
    private var applying = false
    private var userInteracting = false
    private var restoreToken = 0
    private var observers: [ObjectIdentifier: BernNativeScrollRestoreObserver] = [:]

    var hasSavedTarget: Bool { pendingTarget != nil }

    func configure(key: String, axis: Axis, window: BernWindowContext?) {
        self.window = window
        let axisChanged = self.axis != axis
        self.axis = axis
        if initialized && key == activeKey && !axisChanged {
            return
        }
        if initialized && !activeKey.isEmpty && pendingTarget == nil {
            flush()
        }
        let hadKey = initialized && !activeKey.isEmpty
        initialized = true
        activeKey = key
        userInteracting = false
        lastApplied = nil
        restoreToken += 1
        if !key.isEmpty {
            if let saved = bernLoadScrollOffset(key, window: window) {
                pendingTarget = max(0, saved)
            } else if hadKey {
                pendingTarget = 0
            } else {
                pendingTarget = nil
            }
        } else {
            pendingTarget = nil
        }
        for observer in observers.values {
            observer.horizontal = axis == .horizontal
        }
        applyPendingIfReady()
    }

    func flush() {
        guard !activeKey.isEmpty, pendingTarget == nil else { return }
        if let observer = observers.values.first, let logical = observer.logicalOffset() {
            bernSaveScrollOffset(activeKey, offset: logical, window: window)
        }
    }

    func attach(to scroll: BernRestoreScrollView, owner: UUID) {
        let key = ObjectIdentifier(scroll)
        if let observer = observers[key], observer.scrollView === scroll {
            observer.owners.insert(owner)
            observer.horizontal = axis == .horizontal
            applyPendingIfReady()
            return
        }
        if let old = observers.removeValue(forKey: key) {
            old.stop()
        }
        let observer = BernNativeScrollRestoreObserver(
            scrollView: scroll,
            horizontal: axis == .horizontal,
            session: self
        )
        observer.owners.insert(owner)
        observers[key] = observer
        observer.start()
        applyPendingIfReady()
        let token = restoreToken
        DispatchQueue.main.async { [weak self] in
            guard let self, self.restoreToken == token else { return }
            self.applyPendingIfReady()
        }
    }

    func detach(from key: ObjectIdentifier, owner: UUID) {
        guard let observer = observers[key], observer.owners.remove(owner) != nil,
              observer.owners.isEmpty else { return }
        if !activeKey.isEmpty, pendingTarget == nil, let logical = observer.logicalOffset() {
            bernSaveScrollOffset(activeKey, offset: logical, window: window)
        }
        observer.stop()
        observers.removeValue(forKey: key)
    }

    func userScrollBegan() {
        userInteracting = true
        if pendingTarget != nil {
            pendingTarget = nil
            lastApplied = nil
            restoreToken += 1
        }
    }

    func userScrollEnded() {
        userInteracting = false
    }

    func handleLayoutChange() {
        if pendingTarget != nil {
            applyPendingIfReady()
        }
    }

    func handleOffsetChange(logical: Double, isUserActive: Bool) {
        guard !applying, !activeKey.isEmpty else { return }
        if pendingTarget != nil {
            let diverged: Bool
            if let applied = lastApplied {
                diverged = abs(logical - applied) > 2.0 && (logical > 1.0 || applied > 2.0)
            } else {
                diverged = false
            }
            if userInteracting || isUserActive || diverged {
                userInteracting = isUserActive
                pendingTarget = nil
                lastApplied = nil
                restoreToken += 1
                bernSaveScrollOffset(activeKey, offset: logical, window: window)
            }
            return
        }
        bernSaveScrollOffset(activeKey, offset: logical, window: window)
    }

    private func applyPendingIfReady() {
        guard let target = pendingTarget, !userInteracting else { return }
        guard let observer = observers.values.first,
              let metrics = observer.metrics(),
              metrics.viewLength > 0 else { return }
        let maxScroll = max(0, metrics.maxOffset - metrics.minOffset)
        if target <= 0 {
            applying = true
            observer.scrollImmediate(to: metrics.minOffset)
            applying = false
            pendingTarget = nil
            lastApplied = nil
            return
        }
        guard maxScroll > 0 else { return }
        let clampedLogical = min(target, maxScroll)
        let rawTarget = metrics.minOffset + clampedLogical
        if abs(metrics.currentOffset - rawTarget) > 0.5 || lastApplied == nil {
            applying = true
            lastApplied = clampedLogical
            observer.scrollImmediate(to: rawTarget)
            applying = false
        }
        if maxScroll >= target - 0.5 {
            let token = restoreToken
            DispatchQueue.main.async { [weak self] in
                guard let self, self.restoreToken == token, let stillTarget = self.pendingTarget, !self.userInteracting else { return }
                guard let obs = self.observers.values.first, let now = obs.metrics() else { return }
                let nowMax = max(0, now.maxOffset - now.minOffset)
                let nowLogical = max(0, now.currentOffset - now.minOffset)
                if nowMax >= stillTarget - 0.5 && abs(nowLogical - stillTarget) <= 2.0 {
                    self.pendingTarget = nil
                    self.lastApplied = nil
                } else {
                    self.applyPendingIfReady()
                }
            }
        }
    }
}

@MainActor
private final class BernScrollRestoreAttachment {
    private let owner = UUID()
    private var session: BernScrollRestoreSession?
    private var scroll: ObjectIdentifier?
    private var dismantled = false

    func update(_ session: BernScrollRestoreSession) {
        guard !dismantled else { return }
        if self.session !== session { connect(to: nil) }
        self.session = session
    }

    func connect(to view: BernRestoreScrollView?) {
        guard !dismantled else { return }
        let key = view.map(ObjectIdentifier.init)
        guard key != scroll else { return }
        if let scroll { session?.detach(from: scroll, owner: owner) }
        scroll = key
        if let view { session?.attach(to: view, owner: owner) }
    }

    func dismantle() {
        connect(to: nil)
        session = nil
        dismantled = true
    }
}

private struct BernScrollRestoreMetrics {
    let minOffset: Double
    let maxOffset: Double
    let viewLength: Double
    let currentOffset: Double
}

#if os(macOS)
private struct BernScrollRestoreProbe: NSViewRepresentable {
    let session: BernScrollRestoreSession

    func makeNSView(context: Context) -> BernScrollRestoreProbeView { BernScrollRestoreProbeView() }
    func updateNSView(_ view: BernScrollRestoreProbeView, context: Context) {
        view.attachment.update(session)
        view.connect()
    }
    static func dismantleNSView(_ view: BernScrollRestoreProbeView, coordinator: ()) {
        view.attachment.dismantle()
    }
}

@MainActor
private final class BernScrollRestoreProbeView: NSView {
    let attachment = BernScrollRestoreAttachment()

    override var intrinsicContentSize: NSSize { .zero }
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if newWindow !== window { attachment.connect(to: nil) }
        super.viewWillMove(toWindow: newWindow)
    }
    override func viewDidMoveToWindow() { super.viewDidMoveToWindow(); connect() }
    override func viewDidMoveToSuperview() { super.viewDidMoveToSuperview(); connect() }
    override func layout() { super.layout(); connect() }

    func connect() {
        attachment.connect(to: window == nil ? nil : enclosingScrollView)
    }
}

@MainActor
private final class BernNativeScrollRestoreObserver: NSObject {
    weak var scrollView: NSScrollView?
    weak var observedDocument: NSView?
    var horizontal: Bool
    var owners: Set<UUID> = []
    private weak var session: BernScrollRestoreSession?
    private var observing = false

    init(scrollView: NSScrollView, horizontal: Bool, session: BernScrollRestoreSession) {
        self.scrollView = scrollView
        self.horizontal = horizontal
        self.session = session
        super.init()
    }

    func start() {
        guard !observing, let scrollView else { return }
        observing = true
        let clipView = scrollView.contentView
        clipView.postsBoundsChangedNotifications = true
        clipView.postsFrameChangedNotifications = true
        let center = NotificationCenter.default
        center.addObserver(self, selector: #selector(boundsChanged(_:)), name: NSView.boundsDidChangeNotification, object: clipView)
        center.addObserver(self, selector: #selector(frameChanged(_:)), name: NSView.frameDidChangeNotification, object: clipView)
        center.addObserver(self, selector: #selector(liveBegan(_:)), name: NSScrollView.willStartLiveScrollNotification, object: scrollView)
        center.addObserver(self, selector: #selector(liveChanged(_:)), name: NSScrollView.didLiveScrollNotification, object: scrollView)
        center.addObserver(self, selector: #selector(liveEnded(_:)), name: NSScrollView.didEndLiveScrollNotification, object: scrollView)
        observeDocumentIfNeeded()
    }

    func stop() {
        observing = false
        observedDocument = nil
        NotificationCenter.default.removeObserver(self)
    }

    private func observeDocumentIfNeeded() {
        guard observing, let document = scrollView?.documentView else { return }
        if observedDocument === document { return }
        let center = NotificationCenter.default
        if let prev = observedDocument {
            center.removeObserver(self, name: NSView.frameDidChangeNotification, object: prev)
        }
        observedDocument = document
        document.postsFrameChangedNotifications = true
        center.addObserver(self, selector: #selector(frameChanged(_:)), name: NSView.frameDidChangeNotification, object: document)
    }

    func metrics() -> BernScrollRestoreMetrics? {
        guard let scroll = scrollView else { return nil }
        observeDocumentIfNeeded()
        let clipView = scroll.contentView
        let insets = clipView.contentInsets
        if horizontal {
            let minOffset = Double(-insets.left)
            let docLen = Double(scroll.documentView?.frame.width ?? 0)
            let viewLen = Double(clipView.bounds.width)
            let maxOffset = max(minOffset, docLen - viewLen + Double(insets.right))
            return BernScrollRestoreMetrics(
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: Double(clipView.bounds.origin.x)
            )
        } else {
            let minOffset = Double(-insets.top)
            let docLen = Double(scroll.documentView?.frame.height ?? 0)
            let viewLen = Double(clipView.bounds.height)
            let maxOffset = max(minOffset, docLen - viewLen + Double(insets.bottom))
            return BernScrollRestoreMetrics(
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: Double(clipView.bounds.origin.y)
            )
        }
    }

    func logicalOffset() -> Double? {
        guard let m = metrics() else { return nil }
        return max(0, m.currentOffset - m.minOffset)
    }

    func scrollImmediate(to rawOffset: Double) {
        guard let scroll = scrollView else { return }
        let clipView = scroll.contentView
        let origin = clipView.bounds.origin
        let next = horizontal
            ? NSPoint(x: CGFloat(rawOffset), y: origin.y)
            : NSPoint(x: origin.x, y: CGFloat(rawOffset))
        clipView.scroll(to: next)
        scroll.reflectScrolledClipView(clipView)
    }

    @objc private func boundsChanged(_ note: Notification) {
        guard observing, let logical = logicalOffset() else { return }
        session?.handleOffsetChange(logical: logical, isUserActive: false)
    }

    @objc private func frameChanged(_ note: Notification) {
        guard observing else { return }
        session?.handleLayoutChange()
    }

    @objc private func liveBegan(_ note: Notification) {
        guard observing else { return }
        session?.userScrollBegan()
    }

    @objc private func liveChanged(_ note: Notification) {
        guard observing else { return }
        session?.userScrollBegan()
        if let logical = logicalOffset() {
            session?.handleOffsetChange(logical: logical, isUserActive: true)
        }
    }

    @objc private func liveEnded(_ note: Notification) {
        guard observing else { return }
        session?.userScrollEnded()
    }
}
#else
private struct BernScrollRestoreProbe: UIViewRepresentable {
    let session: BernScrollRestoreSession

    func makeUIView(context: Context) -> BernScrollRestoreProbeView { BernScrollRestoreProbeView() }
    func updateUIView(_ view: BernScrollRestoreProbeView, context: Context) {
        view.attachment.update(session)
        view.connect()
    }
    static func dismantleUIView(_ view: BernScrollRestoreProbeView, coordinator: ()) {
        view.attachment.dismantle()
    }
}

@MainActor
private final class BernScrollRestoreProbeView: UIView {
    let attachment = BernScrollRestoreAttachment()

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        accessibilityElementsHidden = true
    }
    required init?(coder: NSCoder) { nil }
    override var intrinsicContentSize: CGSize { .zero }
    override func willMove(toWindow newWindow: UIWindow?) {
        if newWindow !== window { attachment.connect(to: nil) }
        super.willMove(toWindow: newWindow)
    }
    override func didMoveToWindow() { super.didMoveToWindow(); connect() }
    override func didMoveToSuperview() { super.didMoveToSuperview(); connect() }
    override func layoutSubviews() { super.layoutSubviews(); connect() }

    func connect() {
        let scroll = window == nil ? nil : sequence(first: superview, next: { $0?.superview })
            .lazy.compactMap { $0 as? UIScrollView }.first
        attachment.connect(to: scroll)
    }
}

@MainActor
private final class BernNativeScrollRestoreObserver: NSObject {
    weak var scrollView: UIScrollView?
    var horizontal: Bool
    var owners: Set<UUID> = []
    private weak var session: BernScrollRestoreSession?
    private weak var pan: UIPanGestureRecognizer?
    private var offsetObs: NSKeyValueObservation?
    private var contentSizeObs: NSKeyValueObservation?
    private var boundsObs: NSKeyValueObservation?
    private var observing = false

    init(scrollView: UIScrollView, horizontal: Bool, session: BernScrollRestoreSession) {
        self.scrollView = scrollView
        self.horizontal = horizontal
        self.session = session
        super.init()
    }

    func start() {
        guard !observing, let scrollView else { return }
        observing = true
        pan = scrollView.panGestureRecognizer
        pan?.addTarget(self, action: #selector(panChanged(_:)))
        offsetObs = scrollView.observe(\.contentOffset, options: [.new]) { [weak self] _, _ in
            if Thread.isMainThread {
                MainActor.assumeIsolated { self?.onOffsetChanged() }
            } else {
                DispatchQueue.main.async { MainActor.assumeIsolated { self?.onOffsetChanged() } }
            }
        }
        contentSizeObs = scrollView.observe(\.contentSize, options: [.new]) { [weak self] _, _ in
            if Thread.isMainThread {
                MainActor.assumeIsolated { self?.onLayoutChanged() }
            } else {
                DispatchQueue.main.async { MainActor.assumeIsolated { self?.onLayoutChanged() } }
            }
        }
        boundsObs = scrollView.observe(\.bounds, options: [.new]) { [weak self] _, _ in
            if Thread.isMainThread {
                MainActor.assumeIsolated { self?.onLayoutChanged() }
            } else {
                DispatchQueue.main.async { MainActor.assumeIsolated { self?.onLayoutChanged() } }
            }
        }
    }

    func stop() {
        observing = false
        pan?.removeTarget(self, action: #selector(panChanged(_:)))
        pan = nil
        offsetObs?.invalidate()
        offsetObs = nil
        contentSizeObs?.invalidate()
        contentSizeObs = nil
        boundsObs?.invalidate()
        boundsObs = nil
    }

    func metrics() -> BernScrollRestoreMetrics? {
        guard let scroll = scrollView else { return nil }
        let inset = scroll.adjustedContentInset
        if horizontal {
            let minOffset = Double(-inset.left)
            let docLen = Double(scroll.contentSize.width)
            let viewLen = Double(scroll.bounds.width)
            let maxOffset = max(minOffset, docLen - viewLen + Double(inset.right))
            return BernScrollRestoreMetrics(
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: Double(scroll.contentOffset.x)
            )
        } else {
            let minOffset = Double(-inset.top)
            let docLen = Double(scroll.contentSize.height)
            let viewLen = Double(scroll.bounds.height)
            let maxOffset = max(minOffset, docLen - viewLen + Double(inset.bottom))
            return BernScrollRestoreMetrics(
                minOffset: minOffset,
                maxOffset: maxOffset,
                viewLength: viewLen,
                currentOffset: Double(scroll.contentOffset.y)
            )
        }
    }

    func logicalOffset() -> Double? {
        guard let m = metrics() else { return nil }
        return max(0, m.currentOffset - m.minOffset)
    }

    func scrollImmediate(to rawOffset: Double) {
        guard let scroll = scrollView else { return }
        var offset = scroll.contentOffset
        if horizontal {
            offset.x = CGFloat(rawOffset)
        } else {
            offset.y = CGFloat(rawOffset)
        }
        scroll.setContentOffset(offset, animated: false)
    }

    @objc private func panChanged(_ sender: UIPanGestureRecognizer) {
        guard observing, sender === pan else { return }
        switch sender.state {
        case .began, .changed:
            session?.userScrollBegan()
        case .ended, .cancelled, .failed:
            session?.userScrollEnded()
        default:
            break
        }
    }

    private func onOffsetChanged() {
        guard observing, let scroll = scrollView, let logical = logicalOffset() else { return }
        let active = scroll.isTracking || scroll.isDragging || scroll.isDecelerating
        session?.handleOffsetChange(logical: logical, isUserActive: active)
    }

    private func onLayoutChanged() {
        guard observing else { return }
        session?.handleLayoutChange()
    }
}
#endif
#endif

// MARK: - Glow

/// Where the pointer is over a window, in global coordinates: the mouse
/// while it is over the window, a finger while it presses. Each window's
/// root keeps one, and a view that glows compares it with its own frame,
/// so a title laid over a cover leaves the cover lit.
@MainActor
@Observable
final class BernPointer {
    var location: CGPoint?
}

private struct BernPointerKey: EnvironmentKey {
    static let defaultValue: BernPointer? = nil
}

extension EnvironmentValues {
    var bernPointer: BernPointer? {
        get { self[BernPointerKey.self] }
        set { self[BernPointerKey.self] = newValue }
    }
}

private struct BernGlowRoot: ViewModifier {
    @State private var pointer = BernPointer()

    func body(content: Content) -> some View {
        content
            #if os(macOS) || os(iOS)
            .onContinuousHover(coordinateSpace: .global) { phase in
                switch phase {
                case .active(let location): pointer.location = location
                case .ended: pointer.location = nil
                }
            }
            #endif
            #if os(iOS)
            .background(BernGlowTouches(pointer: pointer))
            #endif
            .environment(\.bernPointer, pointer)
    }
}

/// `glow`: full strength at the centre, a fifth of it at 55% of the
/// radius, none at the radius, added to what the view draws; it fades in
/// and out in 0.18 s.
private struct BernGlow: ViewModifier {
    let radius: Double
    let opacity: Double
    let corner: Double
    @Environment(\.bernPointer) private var pointer

    func body(content: Content) -> some View {
        content.overlay {
            if radius > 0, opacity > 0, let pointer {
                BernGlowTracking(pointer: pointer, radius: radius, opacity: opacity)
                    .clipShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
                    .blendMode(.plusLighter)
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
            }
        }
    }
}

/// Only the light subscribes to pointer movement. Publishing positions into
/// the window's environment refreshes unrelated native controls mid-touch.
private struct BernGlowTracking: View {
    @Bindable var pointer: BernPointer
    let radius: Double
    let opacity: Double

    var body: some View {
        GeometryReader { proxy in
            let frame = proxy.frame(in: .global)
            let at = pointer.location.flatMap { location in
                frame.contains(location) ? CGPoint(x: location.x - frame.minX, y: location.y - frame.minY) : nil
            }
            BernGlowLight(at: at, size: proxy.size, radius: radius, opacity: opacity)
        }
    }
}

/// The light, where the pointer is; while it fades out, where it last was.
private struct BernGlowLight: View {
    let at: CGPoint?
    let size: CGSize
    let radius: Double
    let opacity: Double
    @State private var last = CGPoint.zero

    var body: some View {
        let centre = at ?? last
        RadialGradient(
            stops: [
                .init(color: .white.opacity(opacity), location: 0),
                .init(color: .white.opacity(opacity * 0.2), location: 0.55),
                .init(color: .white.opacity(0), location: 1),
            ],
            center: UnitPoint(x: centre.x / max(size.width, 1), y: centre.y / max(size.height, 1)),
            startRadius: 0,
            endRadius: min(size.width, size.height) * radius
        )
        // Only the fading is animated: the light does not glide from where
        // it last was to where the pointer comes in.
        .animation(.easeInOut(duration: 0.18)) { $0.opacity(at == nil ? 0 : 1) }
        .onChange(of: at) { _, now in
            if let now { last = now }
        }
    }
}

private struct BernSpin: ViewModifier {
    let on: Bool
    let period: Double
    /// The turn the view stopped at, and when the current spin started.
    @State private var rest = 0.0
    @State private var start: Date?
    @BernReducedMotion private var reduce

    private var turning: Bool { on && !(reduce || bernForcedReduceMotion) }

    func body(content: Content) -> some View {
        TimelineView(.animation(paused: start == nil)) { timeline in
            content.rotationEffect(.degrees(turn(at: timeline.date) * 360))
        }
        .onAppear { if turning { start = .now } }
        .onChange(of: turning) { _, now in
            if now {
                start = .now
            } else {
                rest = turn(at: .now)
                start = nil
            }
        }
    }

    private func turn(at date: Date) -> Double {
        guard let start else { return rest }
        return (rest + date.timeIntervalSince(start) / period).truncatingRemainder(dividingBy: 1)
    }
}

private struct BernNudge: ViewModifier {
    let when: Bool
    let motion: BernMotion
    @State private var count = 0

    func body(content: Content) -> some View {
        content
            .modifier(BernNudgeEffect(count: count, motion: motion))
            .onChange(of: when) { _, now in
                if now { count += 1 }
            }
    }
}

/// Swells a little and springs back with `motion` each time `count` grows;
/// with reduced motion it stays still.
private struct BernNudgeEffect: ViewModifier {
    let count: Int
    let motion: BernMotion?
    @State private var scale = 1.0
    @BernReducedMotion private var reduce

    func body(content: Content) -> some View {
        content
            .scaleEffect(scale)
            .onChange(of: count) { old, new in
                guard new > old, let motion, !(reduce || bernForcedReduceMotion) else { return }
                withAnimation(.easeOut(duration: 0.08)) { scale = 1.06 } completion: {
                    withAnimation(motion.animation) { scale = 1 }
                }
            }
    }
}

private struct BernPinch: ViewModifier {
    let value: Binding<Double>
    let range: ClosedRange<Double>
    let commit: @MainActor () -> Void
    @State private var start: Double?

    func body(content: Content) -> some View {
        #if os(tvOS) || os(watchOS)
        // A television or watch has no multi-finger pinch: only the adjustment
        // of assistive technologies.
        content
            .accessibilityAdjustableAction { direction in bernAdjust(value, range, direction, commit) }
        #else
        content
            .contentShape(Rectangle())
            .simultaneousGesture(
                MagnifyGesture()
                    .onChanged { gesture in
                        let from = start ?? value.wrappedValue
                        start = from
                        value.wrappedValue = min(max(from * gesture.magnification, range.lowerBound), range.upperBound)
                    }
                    .onEnded { _ in
                        start = nil
                        commit()
                    })
            .accessibilityAdjustableAction { direction in bernAdjust(value, range, direction, commit) }
        #endif
    }
}

extension View {
    /// Native tap recognizers arbitrate before the Button's ordinary pointer
    /// activation. Keyboard shortcuts and accessibility keep the primary action.
    func bernDoubleTap(single: @escaping @MainActor () -> Void,
                       double: @escaping @MainActor () -> Void) -> some View {
        modifier(BernDoubleTap(single: single, double: double))
    }

    /// Starts a native window drag when dragged past the threshold while the
    /// window is not fullscreen, cancelling single and double taps for that
    /// press; short clicks preserve normal single/double-tap activation.
    func bernButtonWindowDrag(enabled active: Bool,
                              single: @escaping @MainActor () -> Void,
                              double: (@MainActor () -> Void)? = nil) -> some View {
        modifier(BernButtonWindowDrag(active: active, single: single, double: double))
    }
}

private struct BernButtonWindowDrag: ViewModifier {
    let active: Bool
    let single: @MainActor () -> Void
    let double: (@MainActor () -> Void)?
    @Environment(\.isEnabled) private var enabled
    #if os(macOS)
    @State private var pressActive = false
    @State private var pressEventNumber: Int = 0
    @State private var movedPastThreshold = false
    @State private var dragTriggered = false
    @State private var dragInFlight = false
    @State private var tapGeneration: UInt64 = 0
    @State private var lastTapTime: TimeInterval? = nil
    @State private var lastTapLocation: CGPoint = .zero
    @State private var pendingSingleTask: Task<Void, Never>? = nil
    #endif

    @ViewBuilder func body(content: Content) -> some View {
        #if os(macOS)
        content
            .highPriorityGesture(
                unifiedPointerGesture,
                including: (enabled && (active || double != nil)) ? .all : .none
            )
            .accessibilityAction { if enabled { single() } }
            .onChange(of: active) { _, _ in
                resetDragState()
            }
            .onChange(of: enabled) { _, isEnabled in
                if !isEnabled { resetPointerState() }
            }
            .onDisappear {
                resetPointerState()
            }
        #else
        if let double {
            content.bernDoubleTap(single: single, double: double)
        } else {
            content
        }
        #endif
    }

    #if os(macOS)
    private func cancelPendingSingleTap() {
        tapGeneration &+= 1
        pendingSingleTask?.cancel()
        pendingSingleTask = nil
        lastTapTime = nil
    }

    private func resetDragState() {
        pressActive = false
        movedPastThreshold = false
        dragTriggered = false
        dragInFlight = false
    }

    private func resetPointerState() {
        cancelPendingSingleTap()
        resetDragState()
    }

    private var unifiedPointerGesture: some Gesture {
        DragGesture(minimumDistance: 0, coordinateSpace: .global)
            .onChanged { value in
                guard enabled else { return }
                let current = NSApplication.shared.currentEvent
                let isNewPress = !pressActive
                    || (!dragInFlight
                        && current?.type == .leftMouseDown
                        && current?.eventNumber != pressEventNumber)
                if isNewPress {
                    pressActive = true
                    pressEventNumber = current?.eventNumber ?? 0
                    movedPastThreshold = false
                    dragTriggered = false
                }
                if dragTriggered { return }
                guard active else { return }
                let dx = value.translation.width
                let dy = value.translation.height
                guard dx * dx + dy * dy >= 16.0 else { return }
                movedPastThreshold = true
                cancelPendingSingleTap()
                guard let window = current?.window ?? NSApplication.shared.keyWindow,
                      !window.styleMask.contains(.fullScreen),
                      (NSEvent.pressedMouseButtons & 1) != 0 else { return }
                dragTriggered = true
                dragInFlight = true
                let windowNumber = window.windowNumber
                let isWindowMouseEvent = current != nil
                    && (current!.type == .leftMouseDragged || current!.type == .leftMouseDown)
                    && current!.windowNumber == windowNumber
                let loc = isWindowMouseEvent
                    ? current!.locationInWindow
                    : window.mouseLocationOutsideOfEventStream
                let flags = current?.modifierFlags ?? NSEvent.modifierFlags
                let timestamp = current?.timestamp ?? ProcessInfo.processInfo.systemUptime
                let eventNumber = isWindowMouseEvent ? current!.eventNumber : 0
                let pressure: Float = isWindowMouseEvent ? current!.pressure : 1.0
                Task { @MainActor in
                    if let target = NSApplication.shared.window(withWindowNumber: windowNumber) ?? NSApplication.shared.keyWindow,
                       !target.styleMask.contains(.fullScreen),
                       (NSEvent.pressedMouseButtons & 1) != 0,
                       let dragEvent = NSEvent.mouseEvent(
                           with: .leftMouseDown,
                           location: loc,
                           modifierFlags: flags,
                           timestamp: timestamp,
                           windowNumber: windowNumber,
                           context: nil,
                           eventNumber: eventNumber,
                           clickCount: 1,
                           pressure: pressure
                       ) {
                        target.performDrag(with: dragEvent)
                        BernWindowPlatform.finishEdgeSnap(for: target)
                    }
                    dragInFlight = false
                }
            }
            .onEnded { value in
                let dx = value.translation.width
                let dy = value.translation.height
                let wasDragged = dragTriggered || movedPastThreshold || (active && (dx * dx + dy * dy >= 16.0))
                pressActive = false
                movedPastThreshold = false
                dragTriggered = false
                guard enabled, !wasDragged else { return }
                if let double {
                    let now = ProcessInfo.processInfo.systemUptime
                    let loc = value.location
                    if let prevTime = lastTapTime,
                       now - prevTime <= NSEvent.doubleClickInterval {
                        let tx = loc.x - lastTapLocation.x
                        let ty = loc.y - lastTapLocation.y
                        if tx * tx + ty * ty <= 36.0 {
                            cancelPendingSingleTap()
                            double()
                            return
                        }
                    }
                    cancelPendingSingleTap()
                    lastTapTime = now
                    lastTapLocation = loc
                    let gen = tapGeneration
                    let waitNs = UInt64(max(0.05, NSEvent.doubleClickInterval) * 1_000_000_000.0)
                    pendingSingleTask = Task { @MainActor in
                        try? await Task.sleep(nanoseconds: waitNs)
                        guard !Task.isCancelled, tapGeneration == gen, enabled else { return }
                        lastTapTime = nil
                        pendingSingleTask = nil
                        single()
                    }
                } else {
                    single()
                }
            }
    }
    #endif
}

private struct BernDoubleTap: ViewModifier {
    let single: @MainActor () -> Void
    let double: @MainActor () -> Void
    @Environment(\.isEnabled) private var enabled

    func body(content: Content) -> some View {
        content.highPriorityGesture(
            TapGesture(count: 2).exclusively(before: TapGesture(count: 1))
                .onEnded { result in
                    guard enabled else { return }
                    switch result {
                    case .first: double()
                    case .second: single()
                    }
                }, including: enabled ? .all : .none
        )
        .accessibilityAction { if enabled { single() } }
    }
}

/// Coordinates press-and-hold auto-repeat for `Button` and `IconButton`
/// without disturbing native button styling, layout, focus, keyboard
/// activation or accessibility. When `repeating` is `false`, behaves
/// identically to an ordinary button.
struct BernRepeatTrigger<Content: View>: View {
    let repeating: Bool
    let enabled: Bool
    let delay: Double
    let interval: Double
    let action: @MainActor () -> Void
    @ViewBuilder let content: (_ buttonAction: @escaping @MainActor () -> Void) -> Content
    @Environment(\.isEnabled) private var envEnabled
    @Environment(\.scenePhase) private var scenePhase
    @State private var controller = BernRepeatButtonController()
    #if !os(iOS)
    @GestureState private var gestureActive = false
    #endif
    #if os(macOS) || os(watchOS)
    @State private var buttonSize: CGSize = .zero
    #endif

    private var effectiveEnabled: Bool { enabled && envEnabled }

    var body: some View {
        let isEnabled = effectiveEnabled
        let repeatActive = repeating && isEnabled
        let _ = controller.configure(
            enabled: isEnabled,
            repeating: repeating,
            delay: delay,
            interval: interval,
            action: action
        )
        let base = content {
            controller.handleButtonAction()
        }
        #if os(iOS)
        base
            .background {
                BernIOSRepeatAnchorView(
                    suppressing: repeating,
                    repeatEnabled: repeatActive,
                    controller: controller
                )
                .allowsHitTesting(false)
            }
            .onChange(of: isEnabled) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: repeating) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: scenePhase) { _, phase in
                if phase != .active { controller.cancelPress() }
            }
            .onDisappear {
                controller.teardown()
            }
        #elseif os(tvOS)
        base
            .simultaneousGesture(
                LongPressGesture(minimumDuration: 3600)
                    .updating($gestureActive) { value, state, _ in
                        state = value
                    },
                including: repeatActive ? .all : .none
            )
            .onChange(of: gestureActive) { _, active in
                if active {
                    controller.beginPress()
                } else {
                    controller.endPress()
                }
            }
            .onChange(of: isEnabled) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: repeating) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: scenePhase) { _, phase in
                if phase != .active { controller.cancelPress() }
            }
            .onDisappear {
                controller.teardown()
            }
        #else
        base
            .background {
                if repeatActive {
                    GeometryReader { proxy in
                        Color.clear
                            .onAppear { buttonSize = proxy.size }
                            .onChange(of: proxy.size) { _, next in buttonSize = next }
                    }
                }
            }
            .simultaneousGesture(
                DragGesture(minimumDistance: 0, coordinateSpace: .local)
                    .updating($gestureActive) { _, state, _ in
                        state = true
                    }
                    .onChanged { value in
                        controller.handleDragChanged(
                            location: value.location,
                            translation: value.translation,
                            boundsSize: buttonSize
                        )
                    }
                    .onEnded { _ in
                        controller.endPress()
                    },
                including: repeatActive ? .all : .none
            )
            .onChange(of: gestureActive) { _, active in
                if !active {
                    controller.endPress()
                }
            }
            .onChange(of: isEnabled) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: repeating) { _, next in
                if !next { controller.cancelPress() }
            }
            .onChange(of: scenePhase) { _, phase in
                if phase != .active { controller.cancelPress() }
            }
            .onDisappear {
                controller.teardown()
            }
        #endif
    }
}

@MainActor
fileprivate final class BernRepeatButtonController {
    private static let dragThresholdSquared: CGFloat = 100.0
    private static let releaseSuppressWindow: TimeInterval = 0.2

    private var enabled = true
    private var repeating = false
    private var delay: Double = 0.35
    private var interval: Double = 0.10
    private var action: @MainActor () -> Void = {}

    private var isPressing = false
    private var pressCancelled = false
    private var cancelledOutsideBounds = false
    private var hasRepeated = false
    private var consumedReleaseClick = false
    private var suppressReleaseUntil: TimeInterval = 0
    private var generation: UInt64 = 0
    private var repeatTask: Task<Void, Never>?
    private var lifecycleObservers: [NSObjectProtocol] = []

    var isCurrentlyPressing: Bool { isPressing }

    func configure(
        enabled: Bool,
        repeating: Bool,
        delay: Double,
        interval: Double,
        action: @escaping @MainActor () -> Void
    ) {
        self.enabled = enabled
        self.repeating = repeating
        self.delay = delay
        self.interval = interval
        self.action = action
        if !enabled || !repeating {
            cancelPress()
        }
    }

    func beginPress() {
        guard enabled, repeating, !isPressing else { return }
        suppressReleaseUntil = 0
        isPressing = true
        pressCancelled = false
        cancelledOutsideBounds = false
        hasRepeated = false
        consumedReleaseClick = false
        installLifecycleObservers()
        startRepeatTask()
    }

    func handleDragChanged(location: CGPoint, translation: CGSize, boundsSize: CGSize) {
        let movedTooFar = translation.width * translation.width + translation.height * translation.height > Self.dragThresholdSquared
        let outsideBounds = isOutside(location: location, boundsSize: boundsSize)
        if !isPressing {
            guard enabled, repeating else { return }
            if movedTooFar || outsideBounds {
                suppressReleaseUntil = 0
                isPressing = true
                pressCancelled = true
                hasRepeated = false
                consumedReleaseClick = false
                return
            }
            beginPress()
            return
        }
        guard !pressCancelled else { return }
        if !enabled || !repeating || movedTooFar || outsideBounds {
            if outsideBounds {
                cancelledOutsideBounds = true
            }
            cancelPress()
        }
    }

    func cancelPress() {
        stopRepeatTask()
        if isPressing {
            pressCancelled = true
        }
    }

    func endPress() {
        stopRepeatTask()
        removeLifecycleObservers()
        guard isPressing else { return }
        let shouldSuppressRelease = hasRepeated && !consumedReleaseClick && !cancelledOutsideBounds
        isPressing = false
        pressCancelled = false
        cancelledOutsideBounds = false
        hasRepeated = false
        consumedReleaseClick = false
        if shouldSuppressRelease {
            suppressReleaseUntil = ProcessInfo.processInfo.systemUptime + Self.releaseSuppressWindow
        }
    }

    func handleButtonAction() {
        guard enabled else { return }
        if isPressing {
            if hasRepeated {
                stopRepeatTask()
                pressCancelled = true
                consumedReleaseClick = true
                return
            }
            // Short release beat the gesture end callback; stop any pending repeat timer.
            stopRepeatTask()
            pressCancelled = true
        }
        let now = ProcessInfo.processInfo.systemUptime
        if suppressReleaseUntil > 0 {
            let suppressed = now <= suppressReleaseUntil
            suppressReleaseUntil = 0
            if suppressed { return }
        }
        action()
    }

    func teardown() {
        stopRepeatTask()
        removeLifecycleObservers()
        isPressing = false
        pressCancelled = false
        hasRepeated = false
        consumedReleaseClick = false
        suppressReleaseUntil = 0
    }

    private func isOutside(location: CGPoint, boundsSize: CGSize) -> Bool {
        guard boundsSize.width > 0.5, boundsSize.height > 0.5 else { return false }
        return location.x < 0 || location.y < 0 || location.x > boundsSize.width || location.y > boundsSize.height
    }

    private func startRepeatTask() {
        stopRepeatTask()
        let gen = generation
        let delaySec = (delay.isFinite && delay > 0) ? min(delay, 3600.0) : 0.35
        let intervalSec = (interval.isFinite && interval > 0) ? min(interval, 3600.0) : 0.10
        let delayNs = UInt64(delaySec * 1_000_000_000.0)
        let intervalNs = UInt64(intervalSec * 1_000_000_000.0)
        repeatTask = Task { @MainActor [weak self] in
            try? await Task.sleep(nanoseconds: delayNs)
            guard let self, !Task.isCancelled, self.generation == gen else { return }
            guard self.isPressing, !self.pressCancelled, self.enabled, self.repeating else {
                self.stopRepeatTask()
                return
            }
            self.hasRepeated = true
            self.action()
            while !Task.isCancelled {
                try? await Task.sleep(nanoseconds: intervalNs)
                guard !Task.isCancelled, self.generation == gen else { return }
                guard self.isPressing, !self.pressCancelled, self.enabled, self.repeating else {
                    self.stopRepeatTask()
                    return
                }
                self.action()
            }
        }
    }

    private func stopRepeatTask() {
        generation &+= 1
        repeatTask?.cancel()
        repeatTask = nil
    }

    private func installLifecycleObservers() {
        removeLifecycleObservers()
        #if os(macOS)
        let names: [Notification.Name] = [
            NSWindow.didResignKeyNotification,
            NSApplication.didResignActiveNotification,
        ]
        #elseif os(iOS)
        let names: [Notification.Name] = [
            UIApplication.willResignActiveNotification,
            UIApplication.didEnterBackgroundNotification,
        ]
        #else
        let names: [Notification.Name] = []
        #endif
        guard !names.isEmpty else { return }
        let center = NotificationCenter.default
        lifecycleObservers = names.map { name in
            center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in
                    self?.cancelPress()
                }
            }
        }
    }

    private func removeLifecycleObservers() {
        for observer in lifecycleObservers {
            NotificationCenter.default.removeObserver(observer)
        }
        lifecycleObservers.removeAll()
    }
}

/// The pointer events of an element: a double click or tap runs
/// `doubleTap` while single presses go on to the content, and turns of a
/// wheel or the two-finger scroll of a trackpad run `wheelUp` and
/// `wheelDown`, once per notch, where the system has them. `shaped` is
/// false of a button, whose own shape decides where its presses land.
/// None of it moves the element in the layout.
struct BernPointerEvents: ViewModifier {
    let doubleTap: (@MainActor () -> Void)?
    let wheelUp: (@MainActor () -> Void)?
    let wheelDown: (@MainActor () -> Void)?
    var hover: (@MainActor () -> Void)? = nil
    var hoverDelay: Double = 0
    var hoverState: SwiftUI.Binding<Bool>? = nil
    let shaped: Bool
    @Environment(\.isEnabled) private var enabled
    #if os(macOS) || os(iOS)
    @State private var hoverTask: Task<Void, Never>? = nil
    @State private var isInside = false
    #endif

    @ViewBuilder func body(content: Content) -> some View {
        let base = content
            .modifier(BernPointerShape(active: shaped && (doubleTap != nil || hover != nil || hoverState != nil)))
            .simultaneousGesture(
                TapGesture(count: 2).onEnded { _ in
                    if enabled { doubleTap?() }
                },
                including: doubleTap != nil && enabled ? .all : .none
            )
            .background(BernWheelSource(up: wheelUp, down: wheelDown, enabled: enabled))
        #if os(macOS) || os(iOS)
        if hover != nil || hoverState != nil {
            base
                .onHover { inside in
                    hoverTask?.cancel()
                    hoverTask = nil
                    let active = inside && enabled
                    if active {
                        isInside = true
                        if let hoverState, !hoverState.wrappedValue {
                            hoverState.wrappedValue = true
                        }
                    } else if isInside {
                        isInside = false
                        if let hoverState, hoverState.wrappedValue {
                            hoverState.wrappedValue = false
                        }
                    }
                    guard active, let hover else { return }
                    if hoverDelay <= 0 {
                        hover()
                    } else {
                        let delay = hoverDelay
                        hoverTask = Task { @MainActor in
                            try? await Task.sleep(for: .seconds(delay))
                            guard !Task.isCancelled, enabled else { return }
                            hoverTask = nil
                            hover()
                        }
                    }
                }
                .onChange(of: enabled) { _, isEnabled in
                    if !isEnabled {
                        hoverTask?.cancel()
                        hoverTask = nil
                        if isInside {
                            isInside = false
                            if let hoverState, hoverState.wrappedValue {
                                hoverState.wrappedValue = false
                            }
                        }
                    }
                }
                .onDisappear {
                    hoverTask?.cancel()
                    hoverTask = nil
                    if isInside {
                        isInside = false
                        if let hoverState, hoverState.wrappedValue {
                            hoverState.wrappedValue = false
                        }
                    }
                }
        } else {
            base
        }
        #else
        base
        #endif
    }
}

/// The whole box of an element hears its double tap, even where it draws
/// nothing; without a double tap the box hit-tests as it did.
private struct BernPointerShape: ViewModifier {
    let active: Bool

    func body(content: Content) -> some View {
        if active { content.contentShape(Rectangle()) } else { content }
    }
}

#if os(tvOS) || os(watchOS)
/// No wheel or trackpad scrolls on a TV or a watch: nothing to hear.
private struct BernWheelSource: View {
    let up: (() -> Void)?
    let down: (() -> Void)?
    let enabled: Bool

    var body: some View { SwiftUI.EmptyView() }
}
#endif

extension View {
    /// `hover`: where a mouse or trackpad pointer is along the slider's
    /// track while it is over it, from 0 at the minimum to 1 at the
    /// maximum, and nil once it leaves. The thumb's center travels the
    /// track less a thumb's width, so the ends of the track are 0 and 1.
    func bernSliderHover(_ hover: SwiftUI.Binding<Double?>, vertical: Bool = false) -> some View {
        modifier(BernSliderHover(hover: hover, vertical: vertical))
    }
}

private struct BernSliderHover: ViewModifier {
    let hover: SwiftUI.Binding<Double?>
    let vertical: Bool
    @Environment(\.layoutDirection) private var direction
    @State private var size: CGSize = .zero

    func body(content: Content) -> some View {
        #if os(macOS) || os(iOS)
        content
            .background(GeometryReader { proxy in
                Color.clear
                    .onAppear { size = proxy.size }
                    .onChange(of: proxy.size) { _, next in size = next }
            })
            .onContinuousHover(coordinateSpace: .local) { phase in
                switch phase {
                case .active(let at): report(vertical ? at.y : at.x)
                case .ended: report(nil)
                }
            }
            .onDisappear { report(nil) }
        #else
        content
        #endif
    }

    #if os(macOS) || os(iOS)
    /// The width of the system slider's thumb: its center travels the
    /// track less this much, half of it inside each end of the track.
    private var thumb: CGFloat {
        #if os(macOS)
        20
        #else
        28
        #endif
    }

    private func report(_ at: CGFloat?) {
        let span = vertical ? size.height : size.width
        let room = span - thumb
        let next = at.map { pos -> Double in
            let along = room > 0 ? min(1, max(0, Double((pos - thumb / 2) / room))) : 0
            if vertical { return 1 - along }
            return direction == .rightToLeft ? 1 - along : along
        }
        if hover.wrappedValue != next { hover.wrappedValue = next }
    }
    #endif
}

private struct BernSwipe: ViewModifier {
    let value: Binding<Double>
    let range: ClosedRange<Double>
    let axis: Axis
    let distance: Double
    let track: Bool
    let continuous: Bool
    let active: Binding<Bool>?
    let change: @MainActor () -> Void
    let commit: @MainActor () -> Void
    @State private var start: Double?
    @State private var rejected = false
    @State private var finishing = false
    @State private var size: CGSize = .zero
    @GestureState private var tracking = false
    @Environment(\.scenePhase) private var phase
    @Environment(\.layoutDirection) private var direction

    func body(content: Content) -> some View {
        #if os(tvOS)
        content.accessibilityAdjustableAction { direction in adjust(direction) }
        #else
        content
            .background {
                if track {
                    GeometryReader { proxy in
                        Color.clear
                            .onAppear { size = proxy.size }
                            .onChange(of: proxy.size) { _, next in size = next }
                    }
                }
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: track ? 0 : 10, coordinateSpace: .local)
                    .updating($tracking) { _, state, _ in state = true }
                    .onChanged { drag in
                        guard !finishing else { return }
                        if track {
                            let isFirst = start == nil
                            if isFirst {
                                start = value.wrappedValue
                                active?.wrappedValue = true
                            }
                            updateTrack(location: drag.location, force: isFirst)
                            return
                        }
                        guard !rejected, distance.isFinite, distance > 0 else { return }
                        let dx = drag.translation.width, dy = drag.translation.height
                        if start == nil {
                            guard axis == .vertical ? abs(dy) > abs(dx) : abs(dx) > abs(dy) else {
                                rejected = true
                                return
                            }
                            start = value.wrappedValue
                            active?.wrappedValue = true
                        }
                        guard let from = start else { return }
                        update(from: from, translation: drag.translation)
                    }
                    .onEnded { drag in
                        guard !finishing else { return }
                        if track {
                            let wasStarted = start != nil
                            if !wasStarted {
                                active?.wrappedValue = true
                            }
                            finishing = true
                            start = nil
                            bernCommitSwipe(update: {
                                updateTrack(location: drag.location, force: !wasStarted)
                            }, change: {
                                if !continuous { change() }
                            }, commit: commit, clear: {
                                finishing = false
                                cancel()
                            })
                            return
                        }
                        guard let from = start else { cancel(); return }
                        // Detach the drag before invoking observers, but retain
                        // its active binding until both actions have read it.
                        finishing = true
                        start = nil
                        bernCommitSwipe(update: {
                            update(from: from, translation: drag.translation)
                        }, change: {
                            if !continuous { change() }
                        }, commit: commit, clear: {
                            finishing = false
                            cancel()
                        })
                    })
            // GestureState resets for interruptions as well as normal endings.
            .onChange(of: tracking) { _, tracking in if !tracking { cancel() } }
            .onChange(of: phase) { _, phase in if phase != .active { cancel() } }
            .onDisappear { cancel() }
            .accessibilityAdjustableAction { direction in adjust(direction) }
        #endif
    }

    private func updateTrack(location: CGPoint, force: Bool) {
        let next = bernSwipeTrackValue(
            x: Double(location.x),
            y: Double(location.y),
            width: Double(size.width),
            height: Double(size.height),
            vertical: axis == .vertical,
            rtl: direction == .rightToLeft,
            range: range
        )
        guard next.isFinite else { return }
        if force || next != value.wrappedValue {
            value.wrappedValue = next
            if continuous { change() }
        }
    }

    private func update(from: Double, translation: CGSize) {
        let moved = axis == .vertical ? -translation.height : translation.width
        let next = min(max(from + moved / distance * (range.upperBound - range.lowerBound),
                           range.lowerBound), range.upperBound)
        guard next.isFinite, next != value.wrappedValue else { return }
        value.wrappedValue = next
        if continuous { change() }
    }

    private func cancel() {
        guard !finishing else { return }
        start = nil
        rejected = false
        if active?.wrappedValue == true { active?.wrappedValue = false }
    }

    private func adjust(_ direction: AccessibilityAdjustmentDirection) {
        guard !finishing else { return }
        finishing = true
        active?.wrappedValue = true
        bernCommitSwipe(update: {
            bernAdjust(value, range, direction) {}
        }, change: change, commit: commit, clear: {
            finishing = false
            cancel()
        })
    }
}

/// Maps a local pointer coordinate across a `Swipe(track: true)` element's bounds
/// directly onto `range` (horizontal LTR left-to-right, RTL right-to-left, vertical bottom-to-top).
func bernSwipeTrackValue(
    x: Double, y: Double, width: Double, height: Double,
    vertical: Bool, rtl: Bool, range: ClosedRange<Double>
) -> Double {
    let span = vertical ? height : width
    let fraction: Double
    if span.isFinite, span > 0 {
        if vertical {
            fraction = min(max(1.0 - y / span, 0.0), 1.0)
        } else {
            let raw = min(max(x / span, 0.0), 1.0)
            fraction = rtl ? 1.0 - raw : raw
        }
    } else {
        fraction = 0.0
    }
    return min(max(range.lowerBound + fraction * (range.upperBound - range.lowerBound),
                   range.lowerBound), range.upperBound)
}

/// Publish the idle state only after actions have consumed the final value.
/// An idle observer may synchronously restore the last committed model value.
@MainActor
func bernCommitSwipe(
    update: () throws -> Void, change: () throws -> Void,
    commit: () throws -> Void, clear: () -> Void
) rethrows {
    defer { clear() }
    try update()
    try change()
    try commit()
}

/// One step of an adjustable value for assistive technologies: a tenth of
/// its range.
@MainActor
private func bernAdjust(
    _ value: Binding<Double>, _ range: ClosedRange<Double>, _ direction: AccessibilityAdjustmentDirection,
    _ commit: @MainActor () -> Void
) {
    let step = (range.upperBound - range.lowerBound) / 10
    switch direction {
    case .increment: value.wrappedValue = min(value.wrappedValue + step, range.upperBound)
    case .decrement: value.wrappedValue = max(value.wrappedValue - step, range.lowerBound)
    @unknown default: return
    }
    commit()
}

// MARK: - Stagger

/// How an element appears, for a staggered entrance that runs by hand: a
/// container's own appearing takes its children with it, so their
/// transitions would not play.
enum BernAppear: Sendable {
    case fade
    case pop(Double)
    case slide(x: Double, y: Double)
    case grow(Edge)
    /// In from beyond the edge, its whole size away, without fading.
    case move(Edge)

    var grows: Bool {
        if case .grow = self { return true }
        return false
    }

    var isMove: Bool {
        if case .move = self { return true }
        return false
    }

    /// It comes in by itself once it has been drawn: a growing rule whose
    /// first drawing starts from zero on mount.
    var entersItself: Bool {
        if case .grow = self { return true }
        return false
    }

    var scale: Double {
        if case .pop(let from) = self { return from }
        return 1
    }

    var offset: CGSize {
        if case .slide(let x, let y) = self { return CGSize(width: x, height: y) }
        return .zero
    }
}

/// Only the axis perpendicular to the fixed edge grows; its other axis and
/// opacity stay unchanged, so a thin rule extends without swelling sideways.
private struct BernGrow: AnimatableModifier {
    let edge: Edge
    nonisolated var progress: CGFloat
    @Environment(\.layoutDirection) private var direction

    nonisolated var animatableData: CGFloat {
        get { progress }
        set { progress = newValue }
    }

    func body(content: Content) -> some View {
        let horizontal = edge == .leading || edge == .trailing
        let anchor: UnitPoint = switch edge {
        case .top: .top
        case .bottom: .bottom
        case .leading: direction == .rightToLeft ? .trailing : .leading
        case .trailing: direction == .rightToLeft ? .leading : .trailing
        }
        content.scaleEffect(x: horizontal ? progress : 1, y: horizontal ? 1 : progress, anchor: anchor)
    }
}

extension AnyTransition {
    static func bernGrow(edge: Edge) -> AnyTransition {
        .modifier(active: BernGrow(edge: edge, progress: 0), identity: BernGrow(edge: edge, progress: 1))
    }
}

private struct BernEntranceLook: ViewModifier {
    let appear: BernAppear
    let shown: Bool

    @ViewBuilder func body(content: Content) -> some View {
        if case .grow(let edge) = appear {
            content.modifier(BernGrow(edge: edge, progress: shown ? 1 : 0))
        } else if case .move(let edge) = appear {
            let shown = shown
            content.visualEffect { content, proxy in
                let away = shown ? .zero : bernAway(edge, size: proxy.size, by: 1)
                return content.offset(away)
            }
        } else {
            content
                .opacity(shown ? 1 : 0)
                .scaleEffect(shown ? 1 : appear.scale)
                .offset(shown ? .zero : appear.offset)
        }
    }
}

/// The turns of a staggering container's children: those that appear in
/// one update take turns in reading order, top to bottom and along each
/// line in the writing direction, each `step` seconds after the one
/// before; the count starts over with the next update.
@MainActor
final class BernStaggerClock {
    let step: Double
    private var waiting: [(place: BernPlace, start: (Double) -> Void)] = []
    private var rightToLeft = false

    init(step: Double) {
        self.step = step
    }

    /// Asks for a turn: `start` runs with its delay once every element
    /// appearing in this update has asked and been laid out.
    func take(place: BernPlace, rightToLeft: Bool, start: @escaping (Double) -> Void) {
        waiting.append((place, start))
        self.rightToLeft = rightToLeft
        if waiting.count == 1 {
            DispatchQueue.main.async { [self] in turn() }
        }
    }

    private func turn() {
        let rtl = rightToLeft
        let frames = waiting.map(\.place.frame)
        let order = waiting.indices.sorted { a, b in
            let one = frames[a], other = frames[b]
            // On one line when they overlap by half the shorter height.
            let overlap = min(one.maxY, other.maxY) - max(one.minY, other.minY)
            if overlap < min(one.height, other.height) / 2 {
                return one.minY < other.minY
            }
            if one.minX != other.minX {
                return rtl ? one.maxX > other.maxX : one.minX < other.minX
            }
            return a < b
        }
        let turns = waiting
        waiting = []
        for (place, index) in order.enumerated() {
            turns[index].start(Double(place) * step * bernMotionScale)
        }
    }
}

private struct BernStaggerKey: EnvironmentKey {
    static let defaultValue: BernStaggerClock? = nil
}

extension EnvironmentValues {
    var bernStagger: BernStaggerClock? {
        get { self[BernStaggerKey.self] }
        set { self[BernStaggerKey.self] = newValue }
    }
}

/// A container whose children take turns appearing.
struct BernStaggerScope<Content: View>: View {
    @State private var clock: BernStaggerClock
    let content: Content

    init(step: Double, @ViewBuilder content: () -> Content) {
        _clock = State(initialValue: BernStaggerClock(step: step))
        self.content = content()
    }

    var body: some View {
        content.environment(\.bernStagger, clock)
    }
}

/// A staggered or explicitly delayed entrance. Explicit delays and edge
/// growth also run on first mount, after layout. Waiting belongs to the view's
/// task, so leaving a page cancels it. Ordinary updates do not replay it.
struct BernEntrance: ViewModifier {
    let appear: BernAppear
    let motion: BernMotion?
    let clock: BernStaggerClock?
    let delay: Double?
    @Environment(BernWindowContext.self) private var window
    @BernReducedMotion private var reduce
    @Environment(\.layoutDirection) private var direction
    @State private var shown = false
    @State private var place = BernPlace()

    func body(content: Content) -> some View {
        let measuring = !shown && clock != nil
        return content
            .environment(\.bernStagger, nil)
            .onGeometryChange(for: CGRect.self) { measuring ? $0.frame(in: .global) : .zero } action: {
                if measuring { place.frame = $0 }
            }
            .modifier(BernEntranceLook(appear: appear, shown: shown || reduce || bernForcedReduceMotion))
            .task(id: window.settled) {
                guard !shown else { return }
                if reduce || bernForcedReduceMotion || (!window.settled && delay == nil && !appear.grows) {
                    var transaction = Transaction()
                    transaction.disablesAnimations = true
                    withTransaction(transaction) { shown = true }
                    return
                }
                guard window.settled else { return }
                let turn: Double
                if let clock {
                    turn = await withCheckedContinuation { continuation in
                        clock.take(place: place, rightToLeft: direction == .rightToLeft) { wait in
                            continuation.resume(returning: wait)
                        }
                    }
                } else {
                    turn = 0
                }
                do {
                    try await Task.sleep(for: .seconds(turn + (delay ?? 0) * bernMotionScale))
                    try Task.checkCancellation()
                } catch { return }
                withAnimation(motion?.animation ?? .default) { shown = true }
            }
    }
}

/// Where an element stands, kept without redrawing it.
@MainActor
final class BernPlace {
    var frame = CGRect.zero
}

// MARK: - Accordion

/// A vector lets an interrupted selection retain every column's current
/// width and velocity, instead of starting independent position animations.
// A preview measures its room before constructing any rows. Clipping a full
// stack would still start image requests for the omitted items.
enum BernPreviewGeometry {
    static func visible(total: Int, height: CGFloat, item: CGFloat, gap: CGFloat, more: CGFloat) -> Int {
        guard total > 0, height.isFinite, height > 0, item.isFinite, item > 0 else { return 0 }
        let gap = max(0, gap), more = max(0, more)
        if CGFloat(total) * item + CGFloat(total - 1) * gap <= height { return total }
        return min(total, max(0, Int(floor(max(0, height - more) / (item + gap)))))
    }
}

struct BernPreviewList<Item, ID: Hashable, Content: View>: View {
    let items: [Item]
    let id: KeyPath<Item, ID>
    let itemHeight: CGFloat
    let gap: CGFloat
    let moreHeight: CGFloat
    @ViewBuilder let content: (Item) -> Content

    var body: some View {
        GeometryReader { geometry in
            let count = BernPreviewGeometry.visible(total: items.count, height: geometry.size.height,
                                                   item: itemHeight, gap: gap, more: moreHeight)
            VStack(spacing: max(0, gap)) {
                ForEach(Array(items.prefix(count)), id: id) { item in
                    content(item).frame(height: itemHeight)
                }
                if count < items.count && geometry.size.height >= moreHeight {
                    Text(verbatim: "+\(items.count - count)")
                        .font(.caption).foregroundStyle(.secondary)
                        .padding(.horizontal, 6).frame(height: max(0, moreHeight))
                        .background(.quaternary, in: Capsule())
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        }
        .clipped()
    }
}

struct BernAccordionWeights: VectorArithmetic {
    var values: [Double]
    static let zero = Self(values: [])
    static func + (lhs: Self, rhs: Self) -> Self {
        Self(values: (0..<max(lhs.values.count, rhs.values.count)).map {
            (lhs.values.indices.contains($0) ? lhs.values[$0] : 0)
                + (rhs.values.indices.contains($0) ? rhs.values[$0] : 0)
        })
    }
    static func - (lhs: Self, rhs: Self) -> Self {
        var negative = rhs
        negative.scale(by: -1)
        return lhs + negative
    }
    mutating func scale(by rhs: Double) { values = values.map { $0 * rhs } }
    var magnitudeSquared: Double { values.reduce(0) { $0 + $1 * $1 } }
}

enum BernAccordionGeometry {
    static func widths(total: Double, collapsedWidth: Double, gap: Double, weights: [Double]) -> [Double] {
        guard !weights.isEmpty else { return [] }
        let available = max(0, total - max(0, gap) * Double(weights.count - 1))
        let collapsed = min(max(0, collapsedWidth), available / Double(weights.count))
        let extra = max(0, available - collapsed * Double(weights.count))
        let widths = weights.map { max(0, collapsed + extra * $0) }
        let sum = widths.reduce(0, +)
        // Large spring overshoots can hit zero. Renormalize so the row still
        // fits its bounds and never allocates negative or overlapping frames.
        return sum > 0 ? widths.map { $0 * available / sum } : widths
    }
}

private struct BernAccordionLayout: Layout {
    var weights: BernAccordionWeights
    let collapsedWidth: CGFloat
    let gap: CGFloat
    let height: CGFloat?
    var animatableData: BernAccordionWeights {
        get { weights }
        set { weights = newValue }
    }
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let proposedHeight = proposal.height.flatMap { $0.isFinite ? $0 : nil }
        return CGSize(width: proposal.width ?? (collapsedWidth * CGFloat(subviews.count) + gap * CGFloat(max(0, subviews.count - 1))), height: max(0, height ?? proposedHeight ?? 560))
    }
    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let current = subviews.indices.map { weights.values.indices.contains($0) ? weights.values[$0] : 0 }
        let widths = BernAccordionGeometry.widths(total: bounds.width, collapsedWidth: collapsedWidth, gap: gap, weights: current)
        var x = bounds.minX
        for index in subviews.indices {
            subviews[index].place(at: CGPoint(x: x, y: bounds.minY), anchor: .topLeading,
                                 proposal: ProposedViewSize(width: widths[index], height: bounds.height))
            x += widths[index] + gap
        }
    }
}

struct BernAccordionCell<Content: View>: View {
    let corner: CGFloat?
    @ViewBuilder let content: Content
    var body: some View {
        if let corner {
            GeometryReader { geometry in
                content
                    .frame(width: geometry.size.width, height: geometry.size.height, alignment: .topLeading)
                    .clipShape(RoundedRectangle(cornerRadius: max(0, corner), style: .continuous))
            }
        } else {
            content
        }
    }
}

struct BernAccordion<Content: View>: View {
    let count: Int
    let selected: Int
    let collapsedWidth: CGFloat
    let gap: CGFloat
    let height: CGFloat?
    let motion: BernMotion?
    @ViewBuilder let content: Content
    @BernReducedMotion private var reduce
    var body: some View {
        let count = max(0, count)
        let selection = min(max(0, selected), max(0, count - 1))
        let weights = BernAccordionWeights(values: (0..<count).map { $0 == selection ? 1 : 0 })
        BernAccordionLayout(weights: weights, collapsedWidth: max(0, collapsedWidth), gap: max(0, gap), height: height.map { max(0, $0) }) {
            // Width belongs to the layout. Switching a column's content must
            // not create a second, independently animated sizing transition.
            content.animation(nil, value: selected)
        }
        .frame(maxWidth: .infinity, minHeight: height == nil ? 0 : nil, maxHeight: height == nil ? .infinity : nil)
        .animation(reduce || bernForcedReduceMotion ? nil : motion?.animation, value: weights)
    }
}

// MARK: - Grids

/// A minimum column width selects a column count. Changes within the same
/// count do not change the layout or restart its spring during a pinch.
struct BernAdaptiveGrid<Content: View>: View {
    let minimum: CGFloat
    let gap: CGFloat
    let rowGap: CGFloat
    let motion: BernMotion?
    /// With a ratio, every row is the column width ÷ the ratio + `cellExtra`
    /// tall, whatever its items.
    var cellRatio: Double? = nil
    var cellExtra: Double = 0
    @ViewBuilder let content: Content
    @State private var width: CGFloat = 0
    @BernReducedMotion private var reduce

    var body: some View {
        let columns = max(1, Int((width + gap) / max(1, minimum + gap)))
        let column = max(0, (width - gap * CGFloat(columns - 1)) / CGFloat(columns))
        LazyVGrid(
            columns: Array(repeating: GridItem(.flexible(minimum: 0), spacing: gap, alignment: .top), count: columns),
            alignment: .leading, spacing: rowGap
        ) {
            content
        }
        .environment(\.bernGridCell, cellRatio.map { column / CGFloat($0) + CGFloat(cellExtra) })
        .frame(maxWidth: .infinity, alignment: .leading)
        .animation(reduce || bernForcedReduceMotion ? nil : motion?.animation,
                   value: [CGFloat(columns), gap, rowGap])
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { measured in
            guard measured.isFinite, measured != width else { return }
            if width == 0 {
                var transaction = Transaction()
                transaction.disablesAnimations = true
                withTransaction(transaction) { width = measured }
            } else {
                width = measured
            }
        }
    }
}

private struct BernGridCellKey: EnvironmentKey {
    static let defaultValue: CGFloat? = nil
}

extension EnvironmentValues {
    /// The height of a cell of the grid around, when its rows are fixed.
    var bernGridCell: CGFloat? {
        get { self[BernGridCellKey.self] }
        set { self[BernGridCellKey.self] = newValue }
    }
}

private struct BernGridCell: ViewModifier {
    @Environment(\.bernGridCell) private var height
    func body(content: Content) -> some View {
        if let height {
            // The item keeps its own height, the cell its: taller content
            // runs into the gap instead of being squeezed.
            content.fixedSize(horizontal: false, vertical: true)
                .frame(height: height, alignment: .top)
        } else {
            content
        }
    }
}

extension View {
    /// An item of a grid whose rows are fixed: as tall as the cell, at its top.
    func bernGridCell() -> some View { modifier(BernGridCell()) }
}

// MARK: - Rails

private struct BernRailAt: LayoutValueKey {
    static let defaultValue: Double? = nil
}

private struct BernRailSpan: LayoutValueKey {
    static let defaultValue: ClosedRange<Double>? = nil
}

/// A strip along an axis that places each child at a fraction of its
/// length, or between two; across it, children are centered, and those
/// between two fractions without a thickness of their own fill it. The
/// rail is as thick as its thickest child.
struct BernRail: Layout {
    let vertical: Bool
    /// Where a placed child's own extent meets its point: 0 its start, 0.5
    /// its center, 1 its end.
    let anchor: Double
    /// How far the scale runs past each end of the rail.
    var overhang: Double = 0

    /// A span is offered the thickness the rail is given; an item its own
    /// size.
    private func size(of subview: LayoutSubview, across: CGFloat?) -> CGSize {
        guard subview[BernRailSpan.self] != nil, let across, across.isFinite else {
            return subview.sizeThatFits(.unspecified)
        }
        return subview.sizeThatFits(
            vertical ? ProposedViewSize(width: across, height: nil) : ProposedViewSize(width: nil, height: across))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let across = vertical ? proposal.width : proposal.height
        var thickness: CGFloat = 0
        for subview in subviews {
            let size = size(of: subview, across: across)
            thickness = max(thickness, vertical ? size.width : size.height)
        }
        let length = (vertical ? proposal.height : proposal.width) ?? 0
        let finite = length.isFinite ? length : 0
        return vertical ? CGSize(width: thickness, height: finite) : CGSize(width: finite, height: thickness)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        // The scale: the rail's length and the overhang past both ends.
        let past = CGFloat(overhang)
        let length = (vertical ? bounds.height : bounds.width) + 2 * past
        let thickness = vertical ? bounds.width : bounds.height
        let clamp = { (value: Double) in CGFloat(min(1, max(0, value))) }
        for subview in subviews {
            if let span = subview[BernRailSpan.self] {
                let start = clamp(span.lowerBound) * length - past
                let extent = (clamp(span.upperBound) - clamp(span.lowerBound)) * length
                let offer = vertical ? CGSize(width: thickness, height: extent) : CGSize(width: extent, height: thickness)
                let own = subview.sizeThatFits(ProposedViewSize(offer))
                let across = (thickness - min(thickness, vertical ? own.width : own.height)) / 2
                let size = vertical
                    ? CGSize(width: min(thickness, own.width), height: extent)
                    : CGSize(width: extent, height: min(thickness, own.height))
                let origin = vertical
                    ? CGPoint(x: bounds.minX + across, y: bounds.minY + start)
                    : CGPoint(x: bounds.minX + start, y: bounds.minY + across)
                subview.place(at: origin, anchor: .topLeading, proposal: ProposedViewSize(size))
            } else {
                let size = subview.sizeThatFits(.unspecified)
                let point = clamp(subview[BernRailAt.self] ?? 0) * length - past
                let along = point - CGFloat(anchor) * (vertical ? size.height : size.width)
                let across = (thickness - (vertical ? size.width : size.height)) / 2
                let origin = vertical
                    ? CGPoint(x: bounds.minX + across, y: bounds.minY + along)
                    : CGPoint(x: bounds.minX + along, y: bounds.minY + across)
                subview.place(at: origin, anchor: .topLeading, proposal: ProposedViewSize(size))
            }
        }
    }
}

private struct BernFillsLayers: LayoutValueKey {
    static let defaultValue = false
}

/// A `Stack` holding a rail or a canvas without a size: its layers paint in
/// order, as in a `ZStack`, but such a layer takes the size the other
/// layers give the stack instead of adding to it, a backdrop. With only
/// such layers, the stack is as large as the largest.
struct BernLayers: Layout {
    let alignment: UnitPoint
    /// The stack's own size, where it gives one: its backdrops take it.
    var width: Double? = nil
    var height: Double? = nil
    /// With a backdrop, the stack fills the width it is offered, as a block
    /// does across a column, and keeps the height its other layers give.
    var fillsWidth = false

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let sized = subviews.filter { !$0[BernFillsLayers.self] }
        let fits = (sized.isEmpty ? Array(subviews) : sized).reduce(CGSize.zero) { (size: CGSize, subview: LayoutSubview) -> CGSize in
            let own = subview.sizeThatFits(proposal)
            return CGSize(width: max(size.width, own.width), height: max(size.height, own.height))
        }
        let offered = fillsWidth ? proposal.width.flatMap { $0.isFinite ? $0 : nil } : nil
        return CGSize(width: width.map { CGFloat($0) } ?? offered ?? fits.width, height: height.map { CGFloat($0) } ?? fits.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for subview in subviews {
            let size = subview.sizeThatFits(
                subview[BernFillsLayers.self] ? ProposedViewSize(bounds.size) : proposal)
            let origin = CGPoint(
                x: bounds.minX + (bounds.width - size.width) * alignment.x,
                y: bounds.minY + (bounds.height - size.height) * alignment.y)
            subview.place(at: origin, anchor: .topLeading, proposal: ProposedViewSize(size))
        }
    }
}

extension View {
    /// In a `BernLayers`, takes the size of the other layers.
    func bernFillsLayers() -> some View {
        layoutValue(key: BernFillsLayers.self, value: true)
    }

    /// Sits at `fraction` of the rail it stands in, moving with `motion`.
    func bernRailAt(_ fraction: Double, motion: BernMotion?) -> some View {
        layoutValue(key: BernRailAt.self, value: fraction)
            .animation(motion?.animation, value: fraction)
    }

    /// Spans the rail it stands in from one fraction to another.
    func bernRailSpan(from: Double, to: Double, motion: BernMotion?) -> some View {
        layoutValue(key: BernRailSpan.self, value: from...max(from, to))
            .animation(motion?.animation, value: [from, to])
    }
}

// MARK: - Popover buttons

extension View {
    /// Leave an unstyled popover's surface to the system, including
    /// Liquid Glass and its arrow. A custom presentation background replaces
    /// that material, so apply it only when the app supplies a fill.
    @ViewBuilder func bernPopoverBackground(_ background: BernColor?, scheme: ColorScheme) -> some View {
        if let background {
            presentationBackground {
                Rectangle().fill(background.color).environment(\.colorScheme, scheme)
            }
        } else {
            preferredColorScheme(scheme)
        }
    }
}

@MainActor
private enum BernSymbolFillCache {
    private static var cache: [String: Bool] = [:]

    static func hasFill(_ systemImage: String?) -> Bool {
        guard let systemImage, !systemImage.hasSuffix(".fill") else { return true }
        if let cached = cache[systemImage] { return cached }
        let result: Bool
        if BernAppIcons.path(systemImage) != nil {
            result = true
        } else {
            let resolved = BernAppIcons.systemName(systemImage)
            #if canImport(AppKit)
            result = NSImage(systemSymbolName: resolved + ".fill", accessibilityDescription: nil) != nil
            #elseif canImport(UIKit)
            result = UIImage(systemName: resolved + ".fill") != nil
            #else
            result = true
            #endif
        }
        cache[systemImage] = result
        return result
    }
}

/// Button styles propagate through the environment. Apply the trigger's
/// style before attaching the presenter, so the panel inherits its own context.
enum BernPopoverTriggerStyle: ViewModifier {
    case toolbar
    case button(BernButtonLook, height: CGFloat?)
    case circle(diameter: CGFloat, plain: Bool)
    case capsule(height: CGFloat, prominent: Bool)

    @ViewBuilder func body(content: Content) -> some View {
        switch self {
        case .toolbar:
            content
        case let .button(look, height):
            if let height {
                content.bernButtonLook(look).frame(height: height)
            } else {
                content.bernButtonLook(look)
            }
        case let .circle(diameter, plain):
            content.bernCircleControl(diameter: diameter, prominent: false, plain: plain)
        case let .capsule(height, prominent):
            content.bernCapsuleControl(height: height, prominent: prominent)
        }
    }
}

/// A button that shows its content in a popover, such as a volume slider.
/// The content exists while the popover shows. `presented`, when given,
/// opens and closes it and follows it; external entries open it with
/// `activate`. With an icon only the icon shows.
struct BernPopoverButton<Content: View>: View {
    let label: String
    let systemImage: String?
    let presented: Binding<Bool>?
    let target: String
    var windowTheme = false
    var style: BernStyle? = nil
    /// The icon's size in points, as an `IconButton`'s `font_size`.
    var iconSize: CGFloat? = nil
    var placement: String? = nil
    let triggerStyle: BernPopoverTriggerStyle
    @ViewBuilder let content: () -> Content
    @Environment(\.colorScheme) private var scheme
    @Environment(\.bernWindowScheme) private var windowScheme
    @Environment(\.bernControlGroupHeight) private var groupHeight
    @Environment(\.bernForeground) private var foreground
    @State private var local = false

    private var isPresented: Binding<Bool> {
        presented ?? $local
    }

    var body: some View {
        let showing = isPresented
        let isOpen = showing.wrappedValue
        let panelScheme = windowTheme ? (windowScheme ?? scheme) : scheme
        let openFg = scheme == .dark ? SwiftUI.Color.white : SwiftUI.Color.black
        let hasFill = BernSymbolFillCache.hasFill(systemImage)
        SwiftUI.Button {
            showing.wrappedValue.toggle()
        } label: {
            SwiftUI.Group {
                if let systemImage, BernAppIcons.path(systemImage) != nil {
                    BernIcon(name: systemImage, size: iconSize)
                        .accessibilityLabel(SwiftUI.Text(verbatim: label))
                } else if let systemImage, let iconSize {
                    SwiftUI.Label(label, systemImage: BernAppIcons.systemName(systemImage)).labelStyle(.iconOnly)
                        .font(.system(size: iconSize))
                } else if let systemImage {
                    SwiftUI.Label(label, systemImage: BernAppIcons.systemName(systemImage)).labelStyle(.iconOnly)
                } else {
                    SwiftUI.Text(verbatim: label)
                }
            }
            .symbolVariant(isOpen ? .fill : .none)
            .fontWeight(isOpen && !hasFill ? .bold : nil)
            .foregroundStyle(isOpen ? openFg : (foreground ?? SwiftUI.Color.primary))
            .frame(minWidth: groupHeight, minHeight: groupHeight)
            .animation(.snappy(duration: 0.18), value: isOpen)
        }
        .modifier(triggerStyle)
        .bernDefaultTooltip(label)
        .bernPopover(
            isPresented: showing,
            placement: placement,
            scheme: panelScheme,
            background: style?.base.background
        ) {
            #if os(watchOS)
            ScrollView {
                VStack(alignment: .leading, spacing: 8) { content() }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 6)
            }
            .tint(nil)
            .bernPopoverBackground(style?.base.background, scheme: panelScheme)
            .foregroundStyle(style?.base.foreground?.color ?? Color.primary)
            .environment(\.bernForeground, style?.base.foreground?.color)
            .environment(\.colorScheme, panelScheme)
            .environment(\.bernControlGroupHeight, nil)
            .environment(\.bernHasTooltip, false)
            #else
            VStack(alignment: .leading, spacing: 12) { content() }
                .padding(16)
                .frame(minWidth: 240, alignment: .leading)
                .presentationCompactAdaptation(.popover)
                .bernPopoverBackground(style?.base.background, scheme: panelScheme)
                .foregroundStyle(style?.base.foreground?.color ?? Color.primary)
                .environment(\.bernForeground, style?.base.foreground?.color)
                .environment(\.colorScheme, panelScheme)
                .environment(\.bernControlGroupHeight, nil)
                .environment(\.bernHasTooltip, false)
            #endif
        }
        .bernControl(
            target, role: "popover_button", label: label,
            actions: BernControlActions(
                activate: { showing.wrappedValue = true },
                value: { showing.wrappedValue ? "open" : "closed" }))
    }
}

// MARK: - Window search palette
/// One model per window, shared by the toolbar trigger and the overlay.
@MainActor @Observable final class BernPaletteState {
    var presented = false
    var expanded = false
    var target = ""
    var prompt = ""
    var text: Binding<String> = .constant("")
    var results: AnyView = AnyView(EmptyView())
    var source = CGRect.zero
    var detail = CGRect.zero
    var width: CGFloat = 640
    var height: CGFloat = 480
    var resultHeight: CGFloat = 420
    var selection: String?
    var navigationRevision = 0
    var entries: [BernPaletteEntry] = []
    var restoreFocus: (() -> Void)?
    var reduceMotion = false
    var closing = false
    var colorScheme: ColorScheme? = nil
    /// The results of a search field in the page, not an overlay: choosing
    /// one runs it at once.
    var inline = false

    init(inline: Bool = false) { self.inline = inline }

    func open() {
        guard !presented else { return }
        text.wrappedValue = ""
        selection = nil
        entries = []
        resultHeight = 420
        closing = false
        presented = true
        expanded = false
        DispatchQueue.main.async {
            withAnimation(self.reduceMotion ? .easeOut(duration: 0.1) : .spring(response: 0.48, dampingFraction: 0.86)) {
                self.expanded = true
            }
        }
    }

    func close(then action: (() -> Void)? = nil) {
        if inline {
            action?()
            return
        }
        guard presented, !closing else { return }
        closing = true
        withAnimation(reduceMotion ? .easeOut(duration: 0.1) : .spring(response: 0.22, dampingFraction: 0.85)) {
            expanded = false
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + (reduceMotion ? 0.1 : 0.22)) {
            self.presented = false
            self.closing = false
            self.entries = []
            self.selection = nil
            DispatchQueue.main.async { self.restoreFocus?(); action?() }
        }
    }

    func move(_ delta: Int) {
        guard !entries.isEmpty, !closing else { return }
        let old = entries.firstIndex { $0.id == selection } ?? 0
        selection = entries[min(entries.count - 1, max(0, old + delta))].id
        navigationRevision += 1
    }

    func activate() {
        guard !closing, let entry = entries.first(where: { $0.id == selection }) else { return }
        entry.activate()
    }
}

struct BernPaletteEntry: Equatable {
    let id: String
    let activate: () -> Void
    static func == (lhs: Self, rhs: Self) -> Bool { lhs.id == rhs.id }
}

struct BernPaletteEntries: PreferenceKey {
    static var defaultValue: [BernPaletteEntry] { [] }
    static func reduce(value: inout [BernPaletteEntry], nextValue: () -> [BernPaletteEntry]) {
        value += nextValue()
    }
}

private struct BernPaletteHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = max(value, nextValue()) }
}

struct BernSearchPaletteHost<Content: View>: View {
    /// The window takes its content's size, as a macOS settings window
    /// does. A geometry reader has no size of its own: around such content
    /// it would leave the window empty.
    var fits = false
    @ViewBuilder let content: () -> Content
    @State private var palette = BernPaletteState()
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @Environment(\.colorScheme) private var scheme
    @BernReducedMotion private var reduceMotion

    var body: some View {
        Group {
            if fits {
                layer(content())
            } else {
                GeometryReader { bounds in
                    // The window's content: what is smaller than the window
                    // starts at its top leading corner, as on the other
                    // targets.
                    layer(content().frame(width: bounds.size.width, height: bounds.size.height, alignment: .topLeading))
                }
            }
        }
        .environment(palette)
        .onChange(of: reduceMotion, initial: true) { palette.reduceMotion = reduceMotion }
        #if os(macOS)
        .onChange(of: palette.presented, initial: true) { _, presented in
            window?.searchPaletteOpen = presented
        }
        .onDisappear {
            window?.searchPaletteOpen = false
        }
        #endif
    }

    /// The content under the palette, which covers it while presented.
    private func layer(_ content: some View) -> some View {
        let blocking = palette.presented && !palette.closing
        return content
            .disabled(blocking)
            .accessibilityHidden(blocking)
            .overlay {
                GeometryReader { geometry in
                    if palette.presented {
                        ZStack(alignment: .topLeading) {
                            Group {
                                if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
                                    Color.clear
                                } else {
                                    Color.black.opacity(palette.expanded ? (scheme == .dark ? 0.32 : 0.2) : 0)
                                }
                            }
                            .accessibilityHidden(true)
                            #if !os(macOS)
                            .contentShape(Rectangle())
                            .onTapGesture { palette.close() }
                            #endif
                            panel(in: geometry)
                        }
                        .frame(width: geometry.size.width, height: geometry.size.height)
                        .allowsHitTesting(!palette.closing)
                        #if os(macOS)
                        .background {
                            if !palette.closing {
                                BernPaletteOutsideClicks(panel: panelBounds(in: geometry)) { palette.close() }
                            }
                        }
                        #endif
                    }
                }
                .ignoresSafeArea()
            }
    }

    private func panelBounds(in geometry: GeometryProxy) -> CGRect {
        let global = geometry.frame(in: .global)
        let available = geometry.size
        let panelWidth = min(palette.width, max(280, available.width - 32))
        // The toolbar's detail column determines the center, clamped to
        // the window so collapsed sidebars and narrow windows stay usable.
        let detailX = max(0, palette.detail.minX - global.minX)
        let centerX = min(available.width - panelWidth / 2 - 16,
                          max(panelWidth / 2 + 16, detailX + palette.detail.width / 2))
        let top: CGFloat = min(70, max(16, available.height * 0.1))
        let maxHeight = min(palette.height, max(120, available.height - top - 16))
        let panelHeight = min(maxHeight, 56 + palette.resultHeight)
        return CGRect(x: centerX - panelWidth / 2, y: top, width: panelWidth, height: panelHeight)
    }

    private func panel(in geometry: GeometryProxy) -> some View {
        let global = geometry.frame(in: .global)
        let bounds = panelBounds(in: geometry)
        let panelWidth = bounds.width
        let panelHeight = bounds.height
        let source = palette.source.offsetBy(dx: -global.minX, dy: -global.minY)
        let expanded = palette.expanded || reduceMotion
        let activeScheme = palette.colorScheme ?? scheme
        return VStack(spacing: 0) {
            HStack(spacing: 10) {
                Image(systemName: "magnifyingglass").font(.system(size: 18)).foregroundStyle(.secondary)
                BernPaletteInput(text: palette.text, prompt: palette.prompt,
                                 up: { palette.move(-1) }, down: { palette.move(1) },
                                 submit: { palette.activate() }, cancel: { palette.close() })
                    .frame(height: 28)
                Button { palette.close() } label: {
                    Text(verbatim: "esc").font(.system(size: 11.5, weight: .medium)).foregroundStyle(.tertiary)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(verbatim: "Close search"))
            }
            .padding(.horizontal, 18)
            .frame(height: 56)
            .overlay(alignment: .bottom) { Rectangle().fill(.primary.opacity(0.13)).frame(height: 0.5) }
            ScrollViewReader { scroll in
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) { palette.results }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(6)
                        .background(GeometryReader { geo in
                            Color.clear.preference(key: BernPaletteHeight.self, value: geo.size.height)
                        })
                        .id("bern-palette-results")
                }
                .scrollIndicators(.hidden)
                .onChange(of: palette.navigationRevision) {
                    if let selection = palette.selection {
                        withAnimation(reduceMotion ? nil : .easeOut(duration: 0.15)) { scroll.scrollTo(selection) }
                    }
                }
                .onChange(of: palette.text.wrappedValue) {
                    scroll.scrollTo("bern-palette-results", anchor: .top)
                }
            }
        }
        .opacity(palette.expanded ? 1 : 0)
        .frame(width: expanded ? panelWidth : max(1, source.width), height: expanded ? panelHeight : max(1, source.height), alignment: .top)
        .modifier(BernPaletteGlassSurface(cornerRadius: expanded ? 22 : 17))
        .environment(\.colorScheme, activeScheme)
        .position(x: expanded ? bounds.midX : source.midX, y: expanded ? bounds.midY : source.midY)
        .onPreferenceChange(BernPaletteHeight.self) { height in
            guard height > 0 else { return }
            withAnimation(reduceMotion ? nil : .spring(response: 0.5, dampingFraction: 0.62)) { palette.resultHeight = height }
        }
        .onPreferenceChange(BernPaletteEntries.self) { entries in
            palette.entries = entries
            if !entries.contains(where: { $0.id == palette.selection }) { palette.selection = entries.first?.id }
        }
        .onChange(of: palette.text.wrappedValue) { palette.selection = palette.entries.first?.id }
        #if os(macOS)
        .onExitCommand { palette.close() }
        #endif
    }
}

/// Native Liquid Glass container for the search palette on 26+, falling back
/// to the regular material platter on earlier OS releases.
private struct BernPaletteGlassSurface: ViewModifier {
    let cornerRadius: CGFloat
    @Environment(\.colorScheme) private var scheme

    @ViewBuilder func body(content: Content) -> some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            content
                .clipShape(shape)
                .contentShape(shape)
                .glassEffect(.regular, in: shape)
                .shadow(color: .black.opacity(scheme == .dark ? 0.28 : 0.12), radius: 24, x: 0, y: 12)
        } else {
            content
                .background { shape.fill(.regularMaterial) }
                .clipShape(shape)
                .contentShape(shape)
                .overlay { shape.strokeBorder(.primary.opacity(scheme == .dark ? 0.14 : 0.09), lineWidth: 0.5) }
                .compositingGroup()
                .shadow(color: .black.opacity(scheme == .dark ? 0.45 : 0.16), radius: 18, x: 0, y: 14)
        }
    }
}

#if os(macOS)
/// Watch the native window so clicks over disabled split-view content still
/// dismiss the overlay. The observer never takes focus or handles panel input.
private struct BernPaletteOutsideClicks: NSViewRepresentable {
    let panel: CGRect
    let dismiss: () -> Void

    func makeNSView(context: Context) -> Observer { Observer() }
    func updateNSView(_ view: Observer, context: Context) {
        view.panel = panel
        view.dismiss = dismiss
    }
    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    final class Observer: NSView {
        var panel = CGRect.zero
        var dismiss: (() -> Void)?
        private var monitor: Any?
        override var isFlipped: Bool { true }
        override func hitTest(_ point: NSPoint) -> NSView? { nil }
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
                let dismissed = MainActor.assumeIsolated {
                    guard let self, let window = self.window, event.window === window else { return false }
                    let point = self.convert(event.locationInWindow, from: nil)
                    guard self.bounds.contains(point), !self.panel.contains(point) else { return false }
                    self.dismiss?()
                    return true
                }
                return dismissed ? nil : event
            }
        }
        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}

/// Window-level Escape key monitor for `BernModalHost` so modals without a
/// focused control (empty or read-only content, or `cover: compact`) still
/// dismiss on Escape while deferring to active IME composition, sheets,
/// popovers, menus, or visible interactive child windows.
private struct BernModalEscapeMonitor: NSViewRepresentable {
    let dismiss: () -> Void

    func makeNSView(context: Context) -> Observer { Observer() }
    func updateNSView(_ view: Observer, context: Context) {
        view.dismiss = dismiss
    }
    static func dismantleNSView(_ view: Observer, coordinator: ()) { view.stop() }

    @MainActor final class Observer: NSView {
        var dismiss: (() -> Void)?
        private var monitor: Any?

        override func hitTest(_ point: NSPoint) -> NSView? { nil }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            stop()
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
                let consumed = MainActor.assumeIsolated { self?.consume(event) ?? false }
                return consumed ? nil : event
            }
        }

        private func consume(_ event: NSEvent) -> Bool {
            guard event.keyCode == 53 else { return false }
            guard event.modifierFlags.intersection([.command, .control, .option]).isEmpty else { return false }
            if BernShortcuts.isRecording { return false }
            guard let window, event.window === window else { return false }
            if window.attachedSheet != nil { return false }
            if window.childWindows?.contains(where: { $0.isVisible && !$0.ignoresMouseEvents && !($0 is BernAttachedPanel) }) == true {
                return false
            }
            if let input = window.firstResponder as? NSTextInputClient, input.hasMarkedText() {
                return false
            }
            dismiss?()
            return true
        }

        func stop() {
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
        }
    }
}

#endif

struct BernSearchPalette<Results: View>: View {
    @MainActor final class Live {
        var scheme: ColorScheme = .light
        var source = CGRect.zero
    }

    let text: Binding<String>
    let prompt: String
    let panelPrompt: String
    let target: String
    let width: CGFloat
    let height: CGFloat
    var shortcut: BernKeyboardShortcut? = nil
    var iconOnly = false
    @ViewBuilder let results: () -> Results
    @Environment(BernPaletteState.self) private var palette
    @Environment(\.colorScheme) private var scheme
    @Environment(\.bernControlGroupHeight) private var groupHeight
    @Environment(\.accessibilityReduceMotion) private var systemReduceMotion
    @Environment(\.bernReduceMotion) private var appReduceMotion
    @State private var live = Live()
    @FocusState private var focused: Bool

    private func open() {
        guard !palette.presented else { return }
        palette.reduceMotion = systemReduceMotion || appReduceMotion
        palette.colorScheme = live.scheme
        palette.text = text
        palette.prompt = panelPrompt
        palette.target = target
        palette.width = width
        palette.height = height
        palette.source = live.source
        palette.results = AnyView(results())
        palette.restoreFocus = { focused = true }
        palette.open()
    }

    @ViewBuilder var body: some View {
        Group {
        if iconOnly {
            if let groupHeight {
                Button(action: open) {
                    Label(prompt, systemImage: "magnifyingglass")
                        .labelStyle(.iconOnly)
                        .background(GeometryReader { geometry in
                            Color.clear.onChange(of: geometry.frame(in: .global), initial: true) { live.source = geometry.frame(in: .global) }
                        })
                        .bernHiddenShortcut(shortcut, action: open)
                        .bernControl(target, role: "search", label: prompt,
                                     actions: BernControlActions(activate: open, edit: { text.wrappedValue = $0 },
                                                                 submit: { palette.activate() }, value: { text.wrappedValue }, focus: open))
                }
                .buttonStyle(BernGroupedButtonStyle(height: groupHeight))
                .foregroundStyle(.primary)
                .bernDefaultTooltip(prompt)
                .focused($focused)
            } else {
                Button(action: open) {
                    Label(prompt, systemImage: "magnifyingglass")
                        .labelStyle(.iconOnly)
                        .background(GeometryReader { geometry in
                            Color.clear.onChange(of: geometry.frame(in: .global), initial: true) { live.source = geometry.frame(in: .global) }
                        })
                        .bernHiddenShortcut(shortcut, action: open)
                        .bernControl(target, role: "search", label: prompt,
                                     actions: BernControlActions(activate: open, edit: { text.wrappedValue = $0 },
                                                                 submit: { palette.activate() }, value: { text.wrappedValue }, focus: open))
                }
                .bernDefaultTooltip(prompt)
                .focused($focused)
            }
        } else {
            Button(action: open) {
                HStack(spacing: 8) {
                    Image(systemName: "magnifyingglass").font(.system(size: 14))
                    Text(verbatim: prompt).font(.system(size: 13)).lineLimit(1)
                    Spacer(minLength: 4)
                    #if !os(tvOS) && !os(watchOS)
                    if let shortcut { Text(verbatim: BernShortcuts.display(shortcut)).font(.system(size: 11.5, weight: .medium)) }
                    #endif
                }
                .foregroundStyle(.secondary)
                .padding(.horizontal, 12)
                .frame(width: 250, height: 34)
                .contentShape(Capsule())
            }
            .buttonStyle(.plain)
            .focused($focused)
            .background(GeometryReader { geometry in
                Color.clear.onChange(of: geometry.frame(in: .global), initial: true) { live.source = geometry.frame(in: .global) }
            })
            .bernHiddenShortcut(shortcut, action: open)
            .bernControl(target, role: "search", label: prompt,
                         actions: BernControlActions(activate: open, edit: { text.wrappedValue = $0 },
                                                     submit: { palette.activate() }, value: { text.wrappedValue }, focus: open))
        }
        }
        .onChange(of: scheme, initial: true) { live.scheme = scheme }
    }
}

/// Registers the content column's geometry without participating in layout.
struct BernPaletteDetail: ViewModifier {
    @Environment(BernPaletteState.self) private var palette
    func body(content: Content) -> some View {
        content.background(GeometryReader { geo in
            Color.clear.onChange(of: geo.frame(in: .global), initial: true) { palette.detail = geo.frame(in: .global) }
        })
    }
}

struct BernSearchItem<Content: View>: View {
    let target: String
    let label: String
    let navigation: Bool
    let actions: BernControlActions
    @ViewBuilder let content: () -> Content
    @Environment(BernPaletteState.self) private var palette
    @Environment(\.bernItemKeys) private var keys
    @Environment(\.colorScheme) private var scheme
    @State private var hovered = false
    @FocusState private var focused: Bool
    private var id: String { target + keys }
    private func activate() { palette.close { actions.activate?() } }
    private var controlActions: BernControlActions {
        var wrapped = actions
        wrapped.activate = activate
        if let setFile = actions.setFile { wrapped.setFile = { url in palette.close { setFile(url) } } }
        return wrapped
    }
    var body: some View {
        Button(action: activate) { content().contentShape(Rectangle()) }
            .buttonStyle(BernPaletteButtonStyle())
            .focused($focused)
            .background {
                if navigation {
                    // In the page the rows run to the list's edges and the
                    // choice stands 6 points inside them, as in the panel,
                    // whose list is inset by those 6 points.
                    RoundedRectangle(cornerRadius: 12)
                        .fill(Color(red: 120/255, green: 120/255, blue: 128/255).opacity(palette.selection == id || hovered || focused ? (scheme == .dark ? 0.24 : 0.14) : 0))
                        .padding(.horizontal, palette.inline ? 6 : 0)
                }
            }
            .scaleEffect(!navigation && hovered ? 1.03 : 1)
            .animation(.spring(response: 0.22, dampingFraction: 0.85), value: hovered)
            #if os(tvOS)
            // A television's focus: a row turns white, a picture lifts.
            .modifier(BernTelevisionFocusLook(kind: navigation ? .row : .picture, corner: 12, focused: focused))
            #endif
            .bernHover { hovered = $0 }
            .accessibilityLabel(Text(verbatim: label))
            .accessibilityAddTraits(palette.selection == id ? .isSelected : [])
            .bernControl(target, role: "button", label: label, actions: controlActions)
            .preference(key: BernPaletteEntries.self, value: navigation ? [BernPaletteEntry(id: id, activate: activate)] : [])
            .id(id)
    }
}

private struct BernPaletteButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.7 : 1)
    }
}

// MARK: - Search field in the page

/// A search field standing in the page, the platform's own
/// (`BernSearchInput`); its results are listed below it while it is in
/// use, focused or holding text. As in the palette the first result is
/// chosen, the arrow keys move the choice and return runs it.
struct BernSearchField<Results: View>: View {
    let text: Binding<String>
    let prompt: String
    let target: String
    /// The field's own height, width and text size; the platform's when
    /// not given.
    var height: CGFloat? = nil
    var fontSize: CGFloat? = nil
    var width: CGFloat? = nil
    /// The results show before anything is typed: while the field is in
    /// use, and on a television, which types with the remote beside it,
    /// always.
    var suggest = false
    var autoFocus = false
    var submit: (() -> Void)? = nil
    @ViewBuilder let results: () -> Results
    @State private var palette = BernPaletteState(inline: true)
    @State private var editing = false
    @State private var focusRequest = 0

    private func choose() {
        if palette.selection != nil { palette.activate() } else { submit?() }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            BernSearchInput(
                text: text, prompt: prompt, fontSize: fontSize, editing: $editing, focusRequest: focusRequest, autoFocus: autoFocus,
                up: { palette.move(-1) }, down: { palette.move(1) }, submit: choose,
                cancel: { text.wrappedValue = "" })
                .bernSearchSurface(height: height)
                .frame(width: width)
            if editing || !text.wrappedValue.isEmpty || (suggest && bernTelevision) {
                results()
                    .onPreferenceChange(BernPaletteEntries.self) { entries in
                        palette.entries = entries
                        if !entries.contains(where: { $0.id == palette.selection }) { palette.selection = entries.first?.id }
                    }
                    .onChange(of: text.wrappedValue) { palette.selection = palette.entries.first?.id }
            }
        }
        .environment(palette)
        .bernControl(target, role: "search", label: prompt,
                     actions: BernControlActions(edit: { text.wrappedValue = $0 }, submit: choose,
                                                 value: { text.wrappedValue }, focus: { focusRequest += 1 }))
    }
}

extension View {
    /// The search field's surface: on iOS 26 the system's glass in a
    /// capsule, as the other capsule controls; elsewhere the field's own.
    @ViewBuilder func bernSearchSurface(height: CGFloat?) -> some View {
        #if os(iOS)
        if #available(iOS 26.0, tvOS 26.0, *) {
            // The field insets its own symbol and text.
            self.frame(height: height ?? 36)
                .glassEffect(.regular.interactive(), in: Capsule())
        } else {
            // A UIKit field takes all the height it is offered.
            self.frame(height: height ?? 36)
        }
        #else
        self.frame(height: height)
        #endif
    }
}

struct BernSearchRow: View {
    let label: String
    let icon: String?
    let detail: String
    let hint: String
    /// A television reads the row from across the room: 16-point words,
    /// 13.5-point details.
    private var body_: CGFloat { bernTelevision ? 16 : 13 }
    private var small: CGFloat { bernTelevision ? 13.5 : 11.5 }
    var body: some View {
        HStack(spacing: 12) {
            if let icon {
                BernIcon(name: icon, size: bernTelevision ? 16 : 14).foregroundStyle(.secondary)
                    .frame(width: bernTelevision ? 30 : 26, height: bernTelevision ? 30 : 26)
                    .background(.primary.opacity(0.08), in: RoundedRectangle(cornerRadius: 7))
            }
            Text(verbatim: label).font(.system(size: body_)).lineLimit(1)
            if !detail.isEmpty {
                Text(verbatim: detail).font(.system(size: small, weight: .medium)).foregroundStyle(.secondary).lineLimit(1)
            }
            Spacer(minLength: 0)
            if !hint.isEmpty { Text(verbatim: hint).font(.system(size: small, weight: .medium)).foregroundStyle(.tertiary) }
        }
        .padding(.horizontal, 12)
        .frame(height: 42)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

#if os(macOS)
/// AppKit's field editor preserves Chinese IME composition and dispatches
/// navigation commands only after composition has finished.
private final class BernPaletteTextField: NSTextField {
    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        guard window != nil else { return }
        // The toolbar relinquishes focus after the overlay mounts. Focus
        // after that handoff, while the expansion is still in flight.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) { [weak self] in
            guard let self, let window = self.window else { return }
            window.makeFirstResponder(self)
        }
    }
}

struct BernPaletteInput: NSViewRepresentable {
    let text: Binding<String>
    let prompt: String
    let up: () -> Void
    let down: () -> Void
    let submit: () -> Void
    let cancel: () -> Void
    func makeCoordinator() -> Coordinator { Coordinator(self) }
    func makeNSView(context: Context) -> NSTextField {
        let field = BernPaletteTextField()
        field.isBordered = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.font = .systemFont(ofSize: 16)
        field.appearance = NSAppearance(named: context.environment.colorScheme == .dark ? .darkAqua : .aqua)
        field.textColor = .labelColor
        field.placeholderString = prompt
        field.stringValue = text.wrappedValue
        field.delegate = context.coordinator
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.setAccessibilityLabel(prompt)
        return field
    }
    func updateNSView(_ field: NSTextField, context: Context) {
        context.coordinator.owner = self
        field.appearance = NSAppearance(named: context.environment.colorScheme == .dark ? .darkAqua : .aqua)
        field.placeholderString = prompt
        if field.stringValue != text.wrappedValue && !((field.currentEditor() as? NSTextView)?.hasMarkedText() ?? false) {
            field.stringValue = text.wrappedValue
        }
    }
    final class Coordinator: NSObject, NSTextFieldDelegate {
        var owner: BernPaletteInput
        init(_ owner: BernPaletteInput) { self.owner = owner }
        func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSTextField else { return }
            owner.text.wrappedValue = field.stringValue
        }
        func control(_ control: NSControl, textView: NSTextView, doCommandBy commandSelector: Selector) -> Bool {
            guard !textView.hasMarkedText() else { return false }
            switch commandSelector {
            case #selector(NSResponder.moveUp(_:)): owner.up()
            case #selector(NSResponder.moveDown(_:)): owner.down()
            case #selector(NSResponder.insertNewline(_:)): owner.submit()
            case #selector(NSResponder.cancelOperation(_:)): owner.cancel()
            default: return false
            }
            return true
        }
    }
}
#else
/// The panel's field: the system text field, focused once the panel opens;
/// a hardware keyboard's arrows move the selection and Escape closes.
struct BernPaletteInput: View {
    let text: Binding<String>
    let prompt: String
    let up: () -> Void
    let down: () -> Void
    let submit: () -> Void
    let cancel: () -> Void
    @FocusState private var focused: Bool
    var body: some View {
        TextField(text: text, prompt: Text(verbatim: prompt)) { Text(verbatim: prompt) }
            .textFieldStyle(.plain)
            .font(.system(size: 16))
            .submitLabel(.search)
            .autocorrectionDisabled()
            .focused($focused)
            .onSubmit(submit)
            #if !os(watchOS)
            .onKeyPress(.upArrow) { up(); return .handled }
            .onKeyPress(.downArrow) { down(); return .handled }
            .onKeyPress(.escape) { cancel(); return .handled }
            #endif
            .onAppear {
                DispatchQueue.main.asyncAfter(deadline: .now() + 0.08) { focused = true }
            }
    }
}
#endif

/// A decorative surface keeps its children as native controls.
struct BernSurface: ViewModifier {
    let style: BernStyle
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.colorScheme) private var scheme
    @Environment(\.isEnabled) private var isEnabled
    @BernReducedMotion private var reduce
    @State private var hover = false

    func body(content: Content) -> some View {
        let activeHover = isEnabled && hover
        let (look, motion) = style.look(selected: false, hover: activeHover, pressed: false, enabled: isEnabled)
        if style.hover != nil {
            let corner = style.corner ?? 0
            surface(content, look: look)
                .contentShape(RoundedRectangle(cornerRadius: corner, style: .continuous))
                .bernTransform(
                    look,
                    motion,
                    key: bernStateKey(false, activeHover, false, isEnabled),
                    reduce: reduce,
                    hasShadow: style.hasShadow,
                    hasTransform: style.hasGeometricTransform,
                    animates: true
                )
                .bernHover { hover = isEnabled && $0 }
                .onChange(of: isEnabled) { _, enabled in
                    if !enabled { hover = false }
                }
        } else if let shadow = style.base.shadow {
            surface(content, look: style.base)
                .shadow(color: .black.opacity(shadow.opacity), radius: shadow.radius, y: shadow.y)
        } else {
            surface(content, look: style.base)
        }
    }

    @ViewBuilder
    private func surface(_ content: Content, look: BernLook) -> some View {
        let fg = look.foreground?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
        let bg = look.background?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
        let border = look.border?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
        if let corner = style.corner {
            if corner > 0 {
                let shape = RoundedRectangle(cornerRadius: corner, style: .continuous)
                content
                    .bernForeground(fg)
                    .background {
                        if let bg {
                            shape.fill(bg)
                        }
                    }
                    .clipShape(shape)
                    .overlay {
                        if let border, look.borderWidth > 0 {
                            shape.strokeBorder(border, lineWidth: look.borderWidth)
                        }
                    }
            } else {
                content
                    .bernForeground(fg)
                    .background {
                        if let bg {
                            Rectangle().fill(bg)
                        }
                    }
                    .clipped()
                    .overlay {
                        if let border, look.borderWidth > 0 {
                            Rectangle().strokeBorder(border, lineWidth: look.borderWidth)
                        }
                    }
            }
        } else {
            // A square surface, such as a page's, also fills the safe areas
            // around it: under the status bar and the bars of the window.
            content
                .bernForeground(fg)
                .background(bg ?? Color.clear)
                .overlay {
                    if let border, look.borderWidth > 0 {
                        Rectangle().strokeBorder(border, lineWidth: look.borderWidth)
                    }
                }
        }
    }
}


/// Keeps a native button toggle's selected label legible under local accents.
struct BernButtonToggleStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        BernButtonToggle(configuration: configuration)
    }
}

private struct BernButtonToggle: View {
    let configuration: ToggleStyle.Configuration
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        SwiftUI.Toggle(isOn: configuration.$isOn) {
            if configuration.isOn, accent != nil || onAccent != nil {
                configuration.label
                    .foregroundStyle(BernColor.onAccent(accent: accent, onAccent: onAccent, scheme: scheme))
            } else {
                configuration.label
            }
        }
        #if os(tvOS)
        .toggleStyle(.automatic)
        #else
        .toggleStyle(.button)
        #endif
    }
}

/// Keeps a chip's off state neutral and its selected label legible,
/// using the same native glass surface as neighboring capsule controls.
struct BernCapsuleToggleStyle: ToggleStyle {
    let height: CGFloat
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: { configuration.label }
            .bernCapsuleControl(height: height, prominent: configuration.isOn)
            .accessibilityAddTraits(configuration.isOn ? [.isSelected] : [])
    }
}

extension View {
    /// A round system button of an exact diameter: the system's glass (or
    /// material before 26) in a circle, as the capsule controls.
    func bernCircleControl(diameter: CGFloat, prominent: Bool, plain: Bool = false) -> some View {
        modifier(BernCircleControl(diameter: diameter, prominent: prominent, plain: plain))
    }
}

private struct BernCircleControl: ViewModifier {
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.bernForeground) private var foreground
    @Environment(\.colorScheme) private var scheme
    @Environment(\.bernOnBar) private var onBar
    let diameter: CGFloat
    let prominent: Bool
    var plain = false
    @ViewBuilder func body(content: Content) -> some View {
        #if os(tvOS)
        content.buttonStyle(BernFocusShapeStyle(
            prominent: prominent, accent: accent ?? .accentColor, circle: true, height: diameter, padding: 0,
            plain: plain && !prominent))
        #else
        let control = content.buttonStyle(.plain)
            .foregroundStyle(
                prominent
                    ? BernColor.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
                    : (plain && !onBar ? Color.secondary : (foreground ?? Color.primary))
            )
            .frame(width: diameter, height: diameter)
            .contentShape(Circle())
        if (onBar || plain) && !prominent {
            // On a bar the bar is the glass; `plain` asks for no bezel.
            control
        } else if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            if prominent {
                control
                    .background(accent ?? .accentColor, in: Circle())
                    .glassEffect(.regular.tint(accent ?? .accentColor).interactive(), in: Circle())
            } else {
                control.glassEffect(.regular.interactive(), in: Circle())
            }
        } else if prominent {
            control.background(accent ?? .accentColor, in: Circle())
        } else {
            control.background(.regularMaterial, in: Circle())
        }
        #endif
    }
}

#if os(tvOS)
/// A capsule or circle button of the design's size on tvOS. The system's
/// bordered buttons take sizes of their own, larger than a scene the
/// design lays out, so this one keeps the size and shows the focus as
/// tvOS's own buttons do: under it the button turns white with a dark
/// label, lifts by 1.08 with a shadow on a bouncy spring, and settles back
/// smoothly.
struct BernFocusShapeStyle: ButtonStyle {
    let prominent: Bool
    let accent: Color
    let circle: Bool
    let height: CGFloat
    let padding: CGFloat
    /// A plain button: its label alone, in the secondary color, until the
    /// focus puts a white capsule around it.
    var plain = false

    func makeBody(configuration: Configuration) -> some View {
        BernFocusShape(configuration: configuration, style: self)
    }
}

private struct BernFocusShape: View {
    let configuration: ButtonStyle.Configuration
    let style: BernFocusShapeStyle
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.colorScheme) private var scheme
    @BernReducedMotion private var reduce

    var body: some View {
        if style.plain {
            plain
        } else {
            shaped
        }
    }

    private var plain: some View {
        configuration.label
            .foregroundStyle(focused ? Color.black : Color.secondary)
            .background {
                if focused {
                    Capsule().fill(Color.white).padding(.horizontal, -14).padding(.vertical, -8)
                }
            }
            .contentShape(Rectangle())
            .scaleEffect(configuration.isPressed ? 0.96 : focused ? 1.1 : 1)
            .shadow(color: .black.opacity(focused ? 0.45 : 0), radius: focused ? 14 : 0, y: focused ? 8 : 0)
            .opacity(enabled ? 1 : 0.45)
            .animation(
                reduce || bernForcedReduceMotion
                    ? .easeInOut(duration: 0.15)
                    : .spring(response: 0.3, dampingFraction: focused ? 0.6 : 1),
                value: focused)
    }

    private var shaped: some View {
        let shape = style.circle ? AnyShape(Circle()) : AnyShape(Capsule())
        return configuration.label
            .padding(.horizontal, style.padding)
            .frame(width: style.circle ? style.height : nil, height: style.height)
            .foregroundStyle(
                focused
                    ? Color.black
                    : style.prominent
                        ? BernColor.onAccent(accent: style.accent, onAccent: onAccent, scheme: scheme)
                        : Color.primary
            )
            .background {
                if focused {
                    shape.fill(Color.white)
                } else if style.prominent {
                    shape.fill(style.accent)
                } else if #available(tvOS 26.0, *) {
                    Color.clear.glassEffect(.regular, in: shape)
                } else {
                    shape.fill(.regularMaterial)
                }
            }
            .contentShape(shape)
            .scaleEffect(configuration.isPressed ? 0.96 : focused ? 1.1 : 1)
            .shadow(color: .black.opacity(focused ? 0.45 : 0), radius: focused ? 14 : 0, y: focused ? 8 : 0)
            .opacity(enabled ? 1 : 0.45)
            .animation(
                reduce || bernForcedReduceMotion
                    ? .easeInOut(duration: 0.15)
                    : .spring(response: 0.3, dampingFraction: focused ? 0.6 : 1),
                value: focused)
    }
}
#endif

private struct BernCapsuleControl: ViewModifier {
    @Environment(\.bernAccent) private var accent
    @Environment(\.bernOnAccent) private var onAccent
    @Environment(\.bernForeground) private var foreground
    @Environment(\.colorScheme) private var scheme
    @Environment(\.isEnabled) private var enabled
    @BernReducedMotion private var reduce
    @State private var hover = false
    @State private var pressed = false
    let height: CGFloat
    let prominent: Bool
    /// In a form's row, on the row's own surface: a capsule of the
    /// system's fill, as a list's buttons are, where glass would cast its
    /// shadow across the row.
    var filled = false
    var style: BernStyle? = nil

    @ViewBuilder func body(content: Content) -> some View {
        #if os(tvOS)
        let tvPadding: CGFloat = height >= 56 ? 32 : height >= 48 ? 26 : height >= 40 ? 22 : height <= 30 ? 13 : 14
        let tvFontSize: CGFloat = height >= 56 ? 24 : height >= 48 ? 20 : height >= 40 ? 15 : 13
        content
            .buttonStyle(BernFocusShapeStyle(
                prominent: prominent, accent: accent ?? .accentColor, circle: false, height: height,
                padding: tvPadding))
            .font(.system(size: tvFontSize, weight: height >= 40 ? .semibold : .medium))
        #else
        let resolved = style?.look(selected: false, hover: hover, pressed: pressed, enabled: enabled)
        let customBg = resolved?.0.background?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
        let customFg = resolved?.0.foreground?.resolved(accent: accent, onAccent: onAccent, scheme: scheme)
        let resolvedOnAccent = BernColor.onAccent(accent: accent, onAccent: onAccent, scheme: scheme)
        let defaultFg = prominent ? resolvedOnAccent : (foreground ?? SwiftUI.Color.primary)
        let defaultTint = prominent ? resolvedOnAccent : (foreground ?? SwiftUI.Color.primary)
        let control = content.buttonStyle(.plain)
            .font(filled ? .system(size: 15) : height >= 40 ? .system(size: 15, weight: .semibold) : .system(size: 13, weight: .medium))
            .foregroundStyle(customFg ?? defaultFg)
            .tint(customFg ?? defaultTint)
            .padding(.horizontal, height >= 40 ? 22 : height <= 30 ? 13 : 14).frame(height: height)
            .contentShape(SwiftUI.Capsule())
        let surfaced = capsuleSurface(control, customBg: customBg)
        if style != nil, let (look, motion) = resolved {
            surfaced
                .bernTransform(look, motion, key: bernStateKey(false, hover, pressed, enabled), reduce: reduce)
                .bernHover { hover = $0 }
                .bernPressWatch { pressed = $0 }
        } else {
            surfaced
        }
        #endif
    }

    #if !os(tvOS)
    @ViewBuilder private func capsuleSurface(_ control: some View, customBg: SwiftUI.Color?) -> some View {
        if let customBg {
            control.background(customBg, in: SwiftUI.Capsule())
        } else if filled {
            control.background(.fill.tertiary, in: SwiftUI.Capsule())
        } else if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            if prominent {
                control
                    .background(accent ?? .accentColor, in: SwiftUI.Capsule())
                    .glassEffect(.regular.tint(accent ?? .accentColor).interactive(), in: SwiftUI.Capsule())
            } else {
                control.glassEffect(.regular.interactive(), in: SwiftUI.Capsule())
            }
        } else if prominent {
            control.background(accent ?? .accentColor, in: SwiftUI.Capsule())
        } else {
            control.background(.regularMaterial, in: SwiftUI.Capsule())
        }
    }
    #endif
}

/// Per-window live screen-coordinate registry for named anchors (`anchor:`).
/// Intentionally non-`@Observable` so reporting layout frames never triggers
/// SwiftUI view redraws.
@MainActor final class BernAnchorRegistry {
    private var entries: [String: [(token: UUID, rect: CGRect)]] = [:]
    private var lastActive: [String: (token: UUID, snapshot: CGRect)] = [:]

    func update(_ name: String, token: UUID, rect: CGRect) {
        var list = entries[name] ?? []
        if let index = list.firstIndex(where: { $0.token == token }) {
            list[index].rect = rect
        } else {
            list.append((token, rect))
        }
        entries[name] = list
        if lastActive[name]?.token == token, rect.width > 0, rect.height > 0 {
            lastActive[name] = (token, rect)
        }
    }

    func remove(_ name: String, token: UUID) {
        guard var list = entries[name] else { return }
        list.removeAll { $0.token == token }
        entries[name] = list.isEmpty ? nil : list
    }

    func activate(_ name: String, token: UUID) {
        let snapshot = entries[name]?.first(where: { $0.token == token })?.rect ?? .zero
        lastActive[name] = (token, snapshot)
    }

    func resolve(_ name: String, in windowBounds: CGRect) -> CGRect? {
        func usable(_ rect: CGRect?) -> CGRect? {
            guard let rect, rect.width > 0, rect.height > 0 else { return nil }
            if windowBounds.width > 0, windowBounds.height > 0, !rect.intersects(windowBounds) {
                return nil
            }
            return rect
        }
        if let active = lastActive[name],
           let live = usable(entries[name]?.first(where: { $0.token == active.token })?.rect) {
            return live
        }
        if let list = entries[name] {
            for entry in list {
                if let valid = usable(entry.rect) {
                    return valid
                }
            }
        }
        if let active = lastActive[name], let snapshot = usable(active.snapshot) {
            return snapshot
        }
        return nil
    }
}

private struct BernAnchorsKey: EnvironmentKey {
    static let defaultValue: BernAnchorRegistry? = nil
}

extension EnvironmentValues {
    var bernAnchors: BernAnchorRegistry? {
        get { self[BernAnchorsKey.self] }
        set { self[BernAnchorsKey.self] = newValue }
    }
}

/// Reports a view's live window-global frame into the window's anchor registry.
private struct BernAnchorModifier: ViewModifier {
    let name: String
    let token: UUID
    @Environment(\.bernAnchors) private var anchors

    func body(content: Content) -> some View {
        content
            .background(GeometryReader { proxy in
                let frame = proxy.frame(in: .global)
                SwiftUI.Color.clear
                    .onChange(of: frame, initial: true) { _, rect in
                        anchors?.update(name, token: token, rect: rect)
                    }
            })
            .onDisappear { anchors?.remove(name, token: token) }
    }
}

private struct BernStandaloneAnchorModifier: ViewModifier {
    let name: String
    @State private var token = UUID()

    func body(content: Content) -> some View {
        content.modifier(BernAnchorModifier(name: name, token: token))
    }
}

/// Stable per-control anchor handle: hands a button both its geometry reporter
/// and a zero-gesture `activate()` closure to invoke inside its action.
struct BernAnchorTrigger<Content: View>: View {
    let name: String
    let trackOuter: Bool
    @ViewBuilder let content: (_ activate: @escaping () -> Void, _ token: UUID) -> Content
    @Environment(\.bernAnchors) private var anchors
    @State private var token = UUID()

    var body: some View {
        let activate: () -> Void = { anchors?.activate(name, token: token) }
        if trackOuter {
            content(activate, token)
                .modifier(BernAnchorModifier(name: name, token: token))
        } else {
            content(activate, token)
        }
    }
}

extension View {
    func bernAnchor(_ name: String, token: UUID) -> some View {
        modifier(BernAnchorModifier(name: name, token: token))
    }

    func bernAnchor(_ name: String) -> some View {
        modifier(BernStandaloneAnchorModifier(name: name))
    }
}

/// Value reported up the view tree by `BernModal` and hosted once at the window root.
struct BernModalRequest {
    let id: String
    let width: CGFloat
    let height: CGFloat?
    let covers: Bool
    let scale: CGFloat
    let modalScheme: ColorScheme
    let reduceMotion: Bool
    let from: String?
    let dismiss: (() -> Void)?
    let content: AnyView
    let presentation: (AnyView) -> AnyView
}

/// Same-window modal: preserves the hero coordinate space and constrains
/// content at small window sizes. The caller disables the background tree.
struct BernModal<Content: View>: View {
    @BernReducedMotion private var reduce
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @Environment(\.colorScheme) private var scheme
    /// A modal declared in a scaled scene shows at the scene's scale.
    @Environment(\.bernSceneScale) private var scale
    var id: String = "modal"
    let width: CGFloat
    /// Without one, as tall as its content.
    let height: CGFloat?
    /// Covers the whole window where the window is compact.
    var cover = false
    /// Optional logical anchor name (`anchor:`) to morph from and back into.
    var from: String? = nil
    var dismiss: (() -> Void)? = nil
    @ViewBuilder var content: Content
    var presentation: (AnyView) -> AnyView = { $0 }
    var body: some View {
        #if os(watchOS)
        let fullScreen = true
        #else
        let fullScreen = cover && window?.compact == true
        #endif
        SwiftUI.Color.clear.frame(width: 0, height: 0)
            .preference(key: BernModalContent.self, value: BernModalRequest(
                id: id,
                width: width,
                height: height,
                covers: fullScreen,
                scale: scale,
                modalScheme: scheme,
                reduceMotion: reduce,
                from: from,
                dismiss: dismiss,
                content: AnyView(
                    content
                        .environment(\.bernReduceMotion, reduce)
                        .environment(\.bernSceneScaled, scale != 1)
                ),
                presentation: presentation
            ))
    }
}

struct BernModalContent: PreferenceKey {
    static var defaultValue: BernModalRequest? { nil }
    static func reduce(value: inout BernModalRequest?, nextValue: () -> BernModalRequest?) {
        if let next = nextValue() { value = next }
    }
}

/// Window-level single-owner presenter for `BernModal`.
/// Owns open/close spring animations so floating modals never double-gate
/// visibility through `BernEntrance` and always collapse back to their
/// live trigger anchor even when dismissed from inside the modal.
struct BernModalHost: View {
    @MainActor final class Cache {
        var last: BernModalRequest? = nil
        var activeId: String? = nil
        var windowBounds: CGRect = .zero
        var generation: UInt64 = 0
        var justDismissedId: String? = nil
    }

    let request: BernModalRequest?
    @Environment(\.bernAnchors) private var anchors
    #if os(macOS)
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    #endif
    @BernReducedMotion private var hostReduceMotion
    @State private var cache = Cache()
    @State private var closingSnapshot: BernModalRequest? = nil
    @State private var expanded = false
    @State private var closing = false
    @State private var originRect: CGRect? = nil
    @State private var cardRect = CGRect.zero
    @State private var measuredSize = CGSize.zero

    private var displayed: BernModalRequest? {
        if let closingSnapshot { return closingSnapshot }
        if let request, cache.justDismissedId == request.id { return nil }
        return request
    }

    private func resolveOrigin(for req: BernModalRequest) -> CGRect? {
        guard !req.covers, let name = req.from, let anchors else { return nil }
        return anchors.resolve(name, in: cache.windowBounds)
    }

    private func beginOpen(_ req: BernModalRequest) {
        cache.generation &+= 1
        let gen = cache.generation
        cache.justDismissedId = nil
        cache.last = req
        closingSnapshot = nil
        closing = false
        measuredSize = .zero
        cardRect = .zero
        originRect = resolveOrigin(for: req)
        let reduce = req.reduceMotion || hostReduceMotion
        if originRect != nil {
            expanded = false
            DispatchQueue.main.async {
                guard cache.generation == gen else { return }
                withAnimation(reduce ? .easeOut(duration: 0.1) : .spring(response: 0.48, dampingFraction: 0.86)) {
                    expanded = true
                }
            }
        } else if reduce {
            expanded = true
        } else {
            expanded = false
            withAnimation(.easeOut(duration: 0.14)) {
                expanded = true
            }
        }
    }

    private func beginExternalClose(_ last: BernModalRequest) {
        guard !last.covers else {
            closingSnapshot = nil
            closing = false
            expanded = false
            originRect = nil
            return
        }
        cache.generation &+= 1
        let gen = cache.generation
        originRect = resolveOrigin(for: last)
        let reduce = last.reduceMotion || hostReduceMotion
        if originRect == nil, reduce {
            closingSnapshot = nil
            closing = false
            expanded = false
            originRect = nil
            return
        }
        closingSnapshot = last
        closing = true
        let finish = {
            guard cache.generation == gen else { return }
            closingSnapshot = nil
            closing = false
            originRect = nil
        }
        if originRect != nil {
            withAnimation(reduce ? .easeOut(duration: 0.1) : .spring(response: 0.22, dampingFraction: 0.85)) {
                expanded = false
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + (reduce ? 0.1 : 0.22), execute: finish)
        } else {
            withAnimation(.easeOut(duration: 0.10)) {
                expanded = false
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.10, execute: finish)
        }
    }

    private func handleRequestChange(_ newId: String?) {
        let previousId = cache.activeId
        if newId == previousId { return }
        cache.activeId = newId
        if let req = request, newId != nil {
            if previousId == nil {
                beginOpen(req)
            } else {
                cache.justDismissedId = nil
                cache.last = req
                closingSnapshot = nil
                closing = false
                measuredSize = .zero
                cardRect = .zero
                originRect = resolveOrigin(for: req)
                if !expanded {
                    beginOpen(req)
                }
            }
        } else {
            if let prev = previousId, cache.justDismissedId == prev {
                cache.justDismissedId = nil
                closingSnapshot = nil
                closing = false
                expanded = false
                originRect = nil
                return
            }
            if closing {
                return
            }
            if let last = cache.last {
                beginExternalClose(last)
            }
        }
    }

    private func triggerDismiss() {
        guard !closing, let active = request ?? closingSnapshot, let dismiss = active.dismiss else { return }
        if active.covers {
            dismiss()
            return
        }
        cache.generation &+= 1
        let gen = cache.generation
        originRect = resolveOrigin(for: active)
        let reduce = active.reduceMotion || hostReduceMotion
        if originRect == nil, reduce {
            expanded = false
            cache.justDismissedId = active.id
            closingSnapshot = nil
            closing = false
            originRect = nil
            dismiss()
            return
        }
        closingSnapshot = active
        closing = true
        let finish = {
            guard cache.generation == gen else { return }
            cache.justDismissedId = active.id
            closingSnapshot = nil
            closing = false
            originRect = nil
            dismiss()
        }
        if originRect != nil {
            withAnimation(reduce ? .easeOut(duration: 0.1) : .spring(response: 0.22, dampingFraction: 0.85)) {
                expanded = false
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + (reduce ? 0.1 : 0.22), execute: finish)
        } else {
            withAnimation(.easeOut(duration: 0.10)) {
                expanded = false
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.10, execute: finish)
        }
    }

    var body: some View {
        let active = displayed
        if let request, !closing, cache.justDismissedId != request.id {
            cache.last = request
        }
        return SwiftUI.ZStack {
            if let active {
                if active.covers {
                    fullScreen(active)
                } else {
                    floating(active)
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .allowsHitTesting(active != nil && !closing)
        .background {
            SwiftUI.Color.clear
                .ignoresSafeArea()
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: {
                    cache.windowBounds = $0
                }
        }
        .onChange(of: request?.id, initial: true) { _, newId in
            handleRequestChange(newId)
            #if os(macOS)
            window?.modalOpen = (displayed != nil || newId != nil)
            #endif
        }
        #if os(macOS)
        .onChange(of: displayed?.id) { _, next in
            window?.modalOpen = (next != nil)
        }
        .onDisappear {
            window?.modalOpen = false
        }
        #endif
    }

    private func fullScreen(_ active: BernModalRequest) -> some View {
        // Its background reaches the edges; its content keeps to the
        // safe area as a window's does, unless a `Stack(under_bars:)`
        // in it goes under the status bar and the home indicator.
        active.presentation(AnyView(active.content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .environment(\.colorScheme, active.modalScheme)
            .background {
                #if os(watchOS)
                SwiftUI.Rectangle().fill(SwiftUI.Color.black).ignoresSafeArea()
                #else
                SwiftUI.Rectangle().fill(.background).environment(\.colorScheme, active.modalScheme).ignoresSafeArea()
                #endif
                #if os(macOS)
                if active.dismiss != nil && !closing {
                    BernModalEscapeMonitor { triggerDismiss() }
                }
                #endif
            }
            .accessibilityAddTraits(.isModal)))
    }

    @ViewBuilder
    private func floating(_ active: BernModalRequest) -> some View {
        if let origin = originRect {
            anchoredFloating(active, origin: origin)
        } else {
            centeredFloating(active)
        }
    }

    private func backdropView(scheme: ColorScheme, shown: Bool) -> some View {
        SwiftUI.Group {
            if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
                SwiftUI.Color.clear
            } else {
                SwiftUI.Color.black.opacity(shown ? (scheme == .dark ? 0.32 : 0.2) : 0)
            }
        }
        .accessibilityHidden(true)
        #if !os(macOS)
        .contentShape(SwiftUI.Rectangle())
        .onTapGesture {
            triggerDismiss()
        }
        #endif
    }

    private func anchoredFloating(_ active: BernModalRequest, origin: CGRect) -> some View {
        let reduce = active.reduceMotion || hostReduceMotion
        let shown = expanded
        let morphExpanded = reduce ? true : expanded
        return GeometryReader { outerProxy in
            let insets = outerProxy.safeAreaInsets
            GeometryReader { proxy in
                let global = proxy.frame(in: .global)
                let size = proxy.size
                #if os(macOS)
                let safe = CGRect(origin: .zero, size: size)
                #else
                let safe = CGRect(
                    x: insets.leading, y: insets.top,
                    width: max(0, size.width - insets.leading - insets.trailing),
                    height: max(0, size.height - insets.top - insets.bottom))
                #endif
                let cardWidth = min(active.width, max(0, safe.width / active.scale - 32))
                let fallbackHeight = active.height.map { wanted -> CGFloat in
                    #if os(macOS)
                    let top: CGFloat = size.height < wanted + 32 ? 52 : 0
                    let roomHeight = max(0, size.height - top)
                    #else
                    let roomHeight = safe.height
                    #endif
                    return min(wanted, max(0, roomHeight / active.scale - 32))
                } ?? min(max(120, safe.height / active.scale - 32), 420)
                let targetWidth = max(1, measuredSize.width > 0 ? measuredSize.width : cardWidth)
                let targetHeight = max(1, measuredSize.height > 0 ? measuredSize.height : fallbackHeight)
                #if os(macOS)
                let top: CGFloat = size.height < targetHeight + 32 ? 52 : 0
                let room = CGRect(x: 0, y: top, width: size.width, height: max(0, size.height - top))
                #else
                let room = safe
                #endif
                let targetMidX = room.midX
                let targetMidY = room.midY
                let targetRect = CGRect(
                    x: targetMidX - (targetWidth * active.scale) / 2,
                    y: targetMidY - (targetHeight * active.scale) / 2,
                    width: targetWidth * active.scale,
                    height: targetHeight * active.scale
                )
                let source = origin.offsetBy(dx: -global.minX, dy: -global.minY)
                let sourceCorner = min(source.height / 2, 17)
                SwiftUI.ZStack(alignment: .topLeading) {
                    backdropView(scheme: active.modalScheme, shown: shown)
                        .frame(width: size.width, height: size.height)
                    BernModalContentFit(
                        cardWidth: cardWidth,
                        declaredHeight: active.height,
                        windowHeight: size.height,
                        safeHeight: safe.height,
                        scale: active.scale
                    ) {
                        SwiftUI.ZStack(alignment: .topLeading) { active.content }
                            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    }
                    .onGeometryChange(for: CGSize.self) { $0.size } action: { resolved in
                        if resolved.width > 0, resolved.height > 0 {
                            measuredSize = resolved
                        }
                    }
                    .opacity(shown ? 1 : 0)
                    .frame(
                        width: morphExpanded ? targetWidth : max(1, source.width / active.scale),
                        height: morphExpanded ? targetHeight : max(1, source.height / active.scale),
                        alignment: .top
                    )
                    .modifier(BernPaletteGlassSurface(cornerRadius: morphExpanded ? 22 : sourceCorner / active.scale))
                    .environment(\.colorScheme, active.modalScheme)
                    .scaleEffect(active.scale)
                    .position(
                        x: morphExpanded ? targetMidX : source.midX,
                        y: morphExpanded ? targetMidY : source.midY
                    )
                    .accessibilityAddTraits(.isModal)
                    #if os(macOS)
                    .onExitCommand { triggerDismiss() }
                    #endif
                }
                .frame(width: size.width, height: size.height)
                #if os(macOS)
                .background {
                    if active.dismiss != nil && !closing {
                        SwiftUI.ZStack {
                            BernPaletteOutsideClicks(panel: targetRect) { triggerDismiss() }
                            BernModalEscapeMonitor { triggerDismiss() }
                        }
                    }
                }
                #endif
            }
            .ignoresSafeArea()
        }
    }

    private func centeredFloating(_ active: BernModalRequest) -> some View {
        let reduce = active.reduceMotion || hostReduceMotion
        let shown = expanded
        return GeometryReader { proxy in
            BernModalStage(width: active.width, height: active.height, scale: active.scale, insets: proxy.safeAreaInsets) {
                backdropView(scheme: active.modalScheme, shown: shown)
                SwiftUI.ZStack(alignment: .topLeading) { active.content }
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .modifier(BernPaletteGlassSurface(cornerRadius: 22))
                    .environment(\.colorScheme, active.modalScheme)
                    .onGeometryChange(for: CGRect.self) {
                        $0.frame(in: .named("bern-modal-space"))
                    } action: {
                        cardRect = $0
                    }
                    .opacity(shown ? 1 : 0)
                    .scaleEffect((reduce || shown ? 1.0 : 0.97) * active.scale)
                    .offset(y: (reduce || shown) ? 0 : -4)
                    .accessibilityAddTraits(.isModal)
                    #if os(macOS)
                    .onExitCommand { triggerDismiss() }
                    #endif
            }
            .coordinateSpace(name: "bern-modal-space")
            #if os(macOS)
            .background {
                if active.dismiss != nil && !closing {
                    SwiftUI.ZStack {
                        BernPaletteOutsideClicks(panel: cardRect) { triggerDismiss() }
                        BernModalEscapeMonitor { triggerDismiss() }
                    }
                }
            }
            #endif
            .ignoresSafeArea()
        }
    }
}

/// Measures a floating modal's content at `cardWidth` with an unspecified
/// height (matching `BernModalStage`, so a `ScrollView` expands to its scrolled
/// height until clamped) and keeps its inner layout fixed to that target size
/// while the outer morph frame animates.
private struct BernModalContentFit: Layout {
    let cardWidth: CGFloat
    let declaredHeight: CGFloat?
    let windowHeight: CGFloat
    let safeHeight: CGFloat
    var scale: CGFloat = 1

    private func resolvedHeight(for subview: LayoutSubview) -> CGFloat {
        let wanted = declaredHeight ?? subview.sizeThatFits(ProposedViewSize(width: cardWidth, height: nil)).height
        #if os(macOS)
        let top: CGFloat = windowHeight < wanted + 32 ? 52 : 0
        let roomHeight = max(0, windowHeight - top)
        #else
        let roomHeight = safeHeight
        #endif
        return min(wanted, max(0, roomHeight / scale - 32))
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard let subview = subviews.first else { return .zero }
        return CGSize(width: cardWidth, height: resolvedHeight(for: subview))
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard let subview = subviews.first else { return }
        let height = resolvedHeight(for: subview)
        subview.place(
            at: CGPoint(x: bounds.midX, y: bounds.midY),
            anchor: .center,
            proposal: ProposedViewSize(width: cardWidth, height: height)
        )
    }
}

/// The surface of a floating modal's card, the system's own for what it
/// presents over a window: on 26 and later the system Liquid Glass container;
/// before that the elevated background on UIKit and window background on macOS.
private struct BernModalSurface: ViewModifier {
    private let shape = RoundedRectangle(cornerRadius: 24, style: .continuous)

    @ViewBuilder func body(content: Content) -> some View {
        if #available(macOS 26.0, iOS 26.0, tvOS 26.0, watchOS 26.0, *) {
            content
                .clipShape(shape)
                .glassEffect(.regular, in: shape)
                .shadow(color: .black.opacity(0.28), radius: 32, y: 16)
        } else {
            #if os(iOS)
            drawn(content) {
                shape.fill(Color(uiColor: UIColor { traits in
                    UIColor.systemBackground.resolvedColor(with: UITraitCollection(traitsFrom: [
                        traits, UITraitCollection(userInterfaceLevel: .elevated),
                    ]))
                }))
            }
            #else
            drawn(content) { shape.fill(.background) }
            #endif
        }
    }

    /// A card drawn over `fill`, with a shadow and a hairline edge.
    private func drawn(_ content: Content, fill: () -> some View) -> some View {
        content
            .clipShape(shape)
            .background {
                fill()
                    .compositingGroup()
                    .shadow(color: .black.opacity(0.28), radius: 40, y: 20)
            }
            .overlay(shape.strokeBorder(.primary.opacity(0.12), lineWidth: 0.5))
    }
}

/// A floating modal's backdrop over the window and its card centered on
/// it: the card as wide as declared and as tall as declared or, without a
/// height, as its content at the card's width (a scroll view as tall as
/// what it scrolls), 16 points in from the edges at most. On macOS a
/// window too short for the card keeps both below its toolbar; elsewhere
/// the card keeps to the safe area — clear of the status bar, the island,
/// the home indicator and the keyboard — while the backdrop covers all.
private struct BernModalStage: Layout {
    let width: CGFloat
    let height: CGFloat?
    /// The scale of the scene the modal was declared in; the card is laid
    /// out at its own size and drawn scaled.
    var scale: CGFloat = 1
    var insets = EdgeInsets()

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        proposal.replacingUnspecifiedDimensions()
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 2 else { return }
        #if os(macOS)
        let safe = bounds
        #else
        let safe = CGRect(
            x: bounds.minX + insets.leading, y: bounds.minY + insets.top,
            width: max(0, bounds.width - insets.leading - insets.trailing),
            height: max(0, bounds.height - insets.top - insets.bottom))
        #endif
        let cardWidth = min(width, max(0, safe.width / scale - 32))
        let wanted = height ?? subviews[1].sizeThatFits(ProposedViewSize(width: cardWidth, height: nil)).height
        #if os(macOS)
        let top: CGFloat = bounds.height < wanted + 32 ? 52 : 0
        let backdrop = CGRect(x: bounds.minX, y: bounds.minY + top, width: bounds.width, height: max(0, bounds.height - top))
        let room = backdrop
        #else
        let backdrop = bounds
        let room = safe
        #endif
        let cardHeight = min(wanted, max(0, room.height / scale - 32))
        subviews[0].place(at: backdrop.origin, proposal: ProposedViewSize(backdrop.size))
        subviews[1].place(at: CGPoint(x: room.midX, y: room.midY), anchor: .center,
                          proposal: ProposedViewSize(width: cardWidth, height: cardHeight))
    }
}

/// Marks a `Spacer` in a `Row`: it takes room along the row, never the
/// row's height.
struct BernRowSpacer: LayoutValueKey {
    static let defaultValue = false
}

/// Marks a `Divider` in a `Row`: it takes its thickness along the row,
/// never stretches the row's height to a tall parent proposal, and fills
/// the row's final height when placed.
struct BernRowDivider: LayoutValueKey {
    static let defaultValue = false
}

/// Caps the width offered to its child without stretching narrower content,
/// matching CSS `max-width` and keeping `BernRow` ideal/grows checks accurate.
struct BernMaxWidth: Layout {
    var maxWidth: CGFloat

    func sizeThatFits(
        proposal: ProposedViewSize,
        subviews: Subviews,
        cache: inout ()
    ) -> CGSize {
        guard let child = subviews.first else { return .zero }
        guard maxWidth.isFinite && maxWidth > 0 else {
            return child.sizeThatFits(proposal)
        }
        if let proposed = proposal.width {
            return child.sizeThatFits(
                ProposedViewSize(width: min(proposed, maxWidth), height: proposal.height)
            )
        }
        let ideal = child.sizeThatFits(proposal)
        if ideal.width <= maxWidth {
            return ideal
        }
        return child.sizeThatFits(
            ProposedViewSize(width: maxWidth, height: proposal.height)
        )
    }

    func placeSubviews(
        in bounds: CGRect,
        proposal: ProposedViewSize,
        subviews: Subviews,
        cache: inout ()
    ) {
        guard let child = subviews.first else { return }
        child.place(
            at: bounds.origin,
            anchor: .topLeading,
            proposal: ProposedViewSize(bounds.size)
        )
    }
}

extension View {
    func bernMaxWidth(_ maxWidth: Double) -> some View {
        BernMaxWidth(maxWidth: CGFloat(maxWidth)) { self }
    }
}

/// A `Row`, laid out as rows are on the other targets: while the items
/// fit, each is as wide as it wants and the room left over is shared
/// equally by those that grow, spacers and filling frames. Only a row too
/// narrow for them shrinks its items, each by its part of their width and
/// never below its least. (`HStack` offers its items equal parts in order
/// of flexibility, which cuts a short text off though the row has room.)
struct BernRow: Layout {
    var alignment: VerticalAlignment = .center
    var spacing: CGFloat? = nil
    var fillsHeight: Bool = false

    struct Item {
        var ideal: CGFloat
        var least: CGFloat
        var most: CGFloat
        var grows: Bool
        var spacer: Bool
    }

    struct Offer: Hashable {
        var width: CGFloat?
        var height: CGFloat?
    }

    typealias Arranged = (size: CGSize, widths: [CGFloat], tops: [CGFloat], extents: [CGFloat])

    /// What one pass already asked. Each item is asked three widths: without
    /// this, a row inside a row is asked three times over, and the questions
    /// multiply with each level.
    struct Cache {
        var idealWidths: [CGFloat?: [CGFloat]] = [:]
        var items: [CGFloat?: [Item]] = [:]
        var arranged: [Offer: Arranged] = [:]
    }

    func makeCache(subviews: Subviews) -> Cache { Cache() }

    private func gaps(_ subviews: Subviews) -> [CGFloat] {
        guard subviews.count > 1 else { return [] }
        return (0..<(subviews.count - 1)).map { index in
            spacing ?? subviews[index].spacing.distance(to: subviews[index + 1].spacing, along: .horizontal)
        }
    }

    /// Ideal widths at `height`, avoiding `0` and `.infinity` probes when only
    /// an unconstrained (`width == nil`) pass is requested.
    private func idealWidths(_ height: CGFloat?, _ subviews: Subviews, _ cache: inout Cache) -> [CGFloat] {
        if let known = cache.idealWidths[height] { return known }
        if let known = cache.items[height] {
            let widths = known.map(\.ideal)
            cache.idealWidths[height] = widths
            return widths
        }
        let widths = subviews.map { subview -> CGFloat in
            if subview[BernRowSpacer.self] { return 0 }
            if subview[BernRowDivider.self] {
                return subview.sizeThatFits(ProposedViewSize(width: nil, height: nil)).width
            }
            return subview.sizeThatFits(ProposedViewSize(width: nil, height: height)).width
        }
        cache.idealWidths[height] = widths
        return widths
    }

    /// What the items want at `height`.
    private func items(_ height: CGFloat?, _ subviews: Subviews, _ cache: inout Cache) -> [Item] {
        if let known = cache.items[height] { return known }
        let cachedIdeals = cache.idealWidths[height]
        let items = subviews.enumerated().map { index, subview -> Item in
            // A spacer has no least width, as on the other targets; the
            // system's own is a gap of its idiom (60 points on tvOS), which
            // took the room of the texts beside it in a narrow row.
            if subview[BernRowSpacer.self] {
                return Item(ideal: 0, least: 0, most: .infinity, grows: true, spacer: true)
            }
            if subview[BernRowDivider.self] {
                let width = cachedIdeals?[index] ?? subview.sizeThatFits(ProposedViewSize(width: nil, height: nil)).width
                return Item(ideal: width, least: width, most: width, grows: false, spacer: false)
            }
            let ideal = cachedIdeals?[index] ?? subview.sizeThatFits(ProposedViewSize(width: nil, height: height)).width
            let least = subview.sizeThatFits(ProposedViewSize(width: 0, height: height)).width
            let most = subview.sizeThatFits(ProposedViewSize(width: .infinity, height: height)).width
            return Item(ideal: ideal, least: min(least, ideal), most: max(most, ideal), grows: most > ideal + 0.5, spacer: false)
        }
        cache.items[height] = items
        if cachedIdeals == nil {
            cache.idealWidths[height] = items.map(\.ideal)
        }
        return items
    }

    /// The width each item is offered.
    private func widths(_ width: CGFloat?, _ height: CGFloat?, _ subviews: Subviews, _ cache: inout Cache) -> [CGFloat] {
        guard let width else { return idealWidths(height, subviews, &cache) }
        let items = items(height, subviews, &cache)
        var offered = items.map { $0.grows ? $0.least : $0.ideal }
        let room = width - gaps(subviews).reduce(0, +)
        let used = offered.reduce(0, +)
        if !width.isFinite {
            return items.map { $0.grows ? $0.most : $0.ideal }
        }
        if used <= room {
            // While every item fits at its ideal width, keep growing items at
            // least at their ideal width so a flexible control (such as a
            // segmented Picker) is never compressed below its labels to feed a
            // sibling Toggle or Spacer. When the row is narrower than the sum
            // of ideals, cap each growing item at its own ideal so narrower
            // growing siblings do not expand past their natural width at the
            // expense of wider ones.
            let idealTotal = items.reduce(0) { $0 + $1.ideal }
            let fitsIdeal = idealTotal <= room
            let growing = items.indices.filter { items[$0].grows }
            if !growing.isEmpty {
                let left = room - items.indices.filter { !items[$0].grows }.reduce(0) { $0 + offered[$1] }
                let bounds: [(index: Int, floor: CGFloat, ceiling: CGFloat)] = growing.map { index in
                    let floor = fitsIdeal ? items[index].ideal : items[index].least
                    let ceiling = fitsIdeal ? items[index].most : min(items[index].most, items[index].ideal)
                    return (index, floor, max(floor, ceiling))
                }
                let floorSum = bounds.reduce(0) { $0 + $1.floor }
                let allCeilingsFinite = bounds.allSatisfy { $0.ceiling.isFinite }
                let ceilingSum = allCeilingsFinite ? bounds.reduce(0) { $0 + $1.ceiling } : CGFloat.infinity
                if left <= floorSum {
                    for entry in bounds { offered[entry.index] = entry.floor }
                } else if left >= ceilingSum {
                    for entry in bounds { offered[entry.index] = entry.ceiling }
                } else {
                    var knots: [CGFloat] = []
                    knots.reserveCapacity(bounds.count * 2)
                    for entry in bounds {
                        knots.append(entry.floor)
                        if entry.ceiling.isFinite { knots.append(entry.ceiling) }
                    }
                    knots.sort()
                    var uniqueKnots: [CGFloat] = []
                    uniqueKnots.reserveCapacity(knots.count)
                    for knot in knots {
                        if let last = uniqueKnots.last, abs(knot - last) <= 1e-9 { continue }
                        uniqueKnots.append(knot)
                    }
                    var lambda = uniqueKnots.last ?? 0
                    for knotIndex in uniqueKnots.indices {
                        let lo = uniqueKnots[knotIndex]
                        let curSum = bounds.reduce(0) { $0 + min(max(lo, $1.floor), $1.ceiling) }
                        let slope = CGFloat(bounds.filter { $0.floor <= lo + 1e-9 && lo + 1e-9 < $0.ceiling }.count)
                        if slope <= 0 { continue }
                        if knotIndex + 1 < uniqueKnots.count {
                            let hi = uniqueKnots[knotIndex + 1]
                            let nextSum = curSum + slope * (hi - lo)
                            if left <= nextSum + 1e-9 {
                                lambda = lo + (left - curSum) / slope
                                break
                            }
                        } else {
                            lambda = lo + (left - curSum) / slope
                            break
                        }
                    }
                    for entry in bounds {
                        offered[entry.index] = min(max(lambda, entry.floor), entry.ceiling)
                    }
                }
            }
        } else {
            // Too narrow: the others shrink by their part of what is
            // missing, weighed by their width, never below their least.
            // With one spacer, what leads it gives way before what trails it.
            var missing = used - room
            let spacers = items.indices.filter { items[$0].spacer }
            let shrinkable = items.indices.filter { !items[$0].grows && items[$0].ideal > items[$0].least }
            let pools: [[Int]]
            if spacers.count == 1, let at = spacers.first, shrinkable.contains(where: { $0 < at }) {
                pools = [shrinkable.filter { $0 < at }, shrinkable.filter { $0 > at }]
            } else {
                pools = [shrinkable]
            }
            for pool in pools {
                var open = pool
                while missing > 0.01, !open.isEmpty {
                    let total = open.reduce(0) { $0 + items[$1].ideal }
                    guard total > 0 else { break }
                    if let index = open.first(where: { offered[$0] - missing * items[$0].ideal / total < items[$0].least }) {
                        missing -= offered[index] - items[index].least
                        offered[index] = items[index].least
                        open.removeAll { $0 == index }
                        continue
                    }
                    for index in open { offered[index] -= missing * items[index].ideal / total }
                    missing = 0
                }
            }
        }
        return offered
    }

    private func arrange(_ width: CGFloat?, _ height: CGFloat?, _ subviews: Subviews, _ cache: inout Cache) -> Arranged {
        let offer = Offer(width: width, height: height)
        if let known = cache.arranged[offer] { return known }
        if subviews.count == 1, !subviews[0][BernRowSpacer.self], !subviews[0][BernRowDivider.self] {
            let dimensions = subviews[0].dimensions(in: ProposedViewSize(width: width, height: height))
            let arranged: Arranged = (
                CGSize(width: dimensions.width, height: dimensions.height),
                [dimensions.width],
                [0],
                [dimensions.width]
            )
            cache.arranged[offer] = arranged
            return arranged
        }
        let offered = widths(width, height, subviews, &cache)
        let gaps = gaps(subviews)
        var above: CGFloat = 0, below: CGFloat = 0
        var extents: [CGFloat] = [], guides: [CGFloat] = []
        var hasContent = false
        var hasDivider = false
        for (subview, offer) in zip(subviews, offered) {
            if subview[BernRowSpacer.self] {
                extents.append(offer)
                guides.append(0)
                continue
            }
            if subview[BernRowDivider.self] {
                hasDivider = true
                extents.append(offer)
                guides.append(0)
                continue
            }
            hasContent = true
            let dimensions = subview.dimensions(in: ProposedViewSize(width: offer, height: height))
            let guide = dimensions[alignment]
            above = max(above, guide)
            below = max(below, dimensions.height - guide)
            extents.append(dimensions.width)
            guides.append(guide)
        }
        if !hasContent {
            for (index, subview) in subviews.enumerated() where subview[BernRowDivider.self] {
                let dimensions = subview.dimensions(in: ProposedViewSize(width: offered[index], height: height))
                let guide = dimensions[alignment]
                above = max(above, guide)
                below = max(below, dimensions.height - guide)
                extents[index] = dimensions.width
            }
        }
        let contentHeight = above + below
        let rowHeight: CGFloat
        if hasContent, fillsHeight, hasDivider, let height, height.isFinite {
            rowHeight = max(contentHeight, height)
        } else {
            rowHeight = contentHeight
        }
        let slack = max(0, rowHeight - contentHeight)
        let extraTop: CGFloat
        if alignment == .top {
            extraTop = 0
        } else if alignment == .bottom {
            extraTop = slack
        } else {
            extraTop = slack / 2
        }
        let tops = zip(subviews, guides).map { subview, guide in
            (subview[BernRowSpacer.self] || subview[BernRowDivider.self]) ? 0 : extraTop + (above - guide)
        }
        let length = extents.reduce(0, +) + gaps.reduce(0, +)
        let arranged: Arranged = (CGSize(width: length, height: rowHeight), offered, tops, extents)
        cache.arranged[offer] = arranged
        return arranged
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) -> CGSize {
        arrange(proposal.width, proposal.height, subviews, &cache).size
    }

    // The default answers these two by placing every item, and a stack asks
    // for its alignment each time it lays a row out.
    func explicitAlignment(
        of guide: HorizontalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews,
        cache: inout Cache
    ) -> CGFloat? {
        nil
    }

    func explicitAlignment(
        of guide: VerticalAlignment, in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews,
        cache: inout Cache
    ) -> CGFloat? {
        guard guide == .firstTextBaseline || guide == .lastTextBaseline else { return nil }
        let layout = arrange(bounds.width, proposal.height, subviews, &cache)
        guard let index = subviews.indices.first(where: {
            !subviews[$0][BernRowSpacer.self] && !subviews[$0][BernRowDivider.self]
        }) else { return nil }
        let offer = ProposedViewSize(width: layout.widths[index], height: proposal.height)
        return bounds.minY + layout.tops[index] + subviews[index].dimensions(in: offer)[guide]
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout Cache) {
        let layout = arrange(bounds.width, proposal.height, subviews, &cache)
        let gaps = gaps(subviews)
        var x = bounds.minX
        for index in subviews.indices {
            let stretches = subviews[index][BernRowSpacer.self] || subviews[index][BernRowDivider.self]
            subviews[index].place(
                at: CGPoint(x: x, y: bounds.minY + layout.tops[index]),
                anchor: .topLeading,
                proposal: ProposedViewSize(width: layout.widths[index], height: stretches ? bounds.height : proposal.height))
            x += layout.extents[index] + (index < gaps.count ? gaps[index] : 0)
        }
    }
}

/// Adaptive vertical list container for scroll views: uses an eager `VStack`
/// for short-to-medium collections (`!lazy`) so scrolling stays pure
/// CoreAnimation compositing without `LazyVStack` view-cache churn, and falls
/// back to `LazyVStack` for large collections to bound initial mount cost and
/// memory.
struct BernScrollColumn<Content: View>: View {
    let alignment: HorizontalAlignment
    let spacing: CGFloat?
    let lazy: Bool
    @ViewBuilder let content: () -> Content

    init(
        alignment: HorizontalAlignment = .leading,
        spacing: CGFloat? = nil,
        lazy: Bool,
        @ViewBuilder content: @escaping () -> Content
    ) {
        self.alignment = alignment
        self.spacing = spacing
        self.lazy = lazy
        self.content = content
    }

    var body: some View {
        if lazy {
            SwiftUI.LazyVStack(alignment: alignment, spacing: spacing, content: content)
        } else {
            SwiftUI.VStack(alignment: alignment, spacing: spacing, content: content)
                .frame(maxWidth: .infinity, alignment: Alignment(horizontal: alignment, vertical: .top))
        }
    }
}

struct BernFlow: Layout {
    var gap: CGFloat = 8
    /// Where a line without a spacer stands in the room left on it: 0 at
    /// the leading edge, 0.5 centred, 1 at the trailing edge.
    var align: CGFloat = 0

    /// Where each child stands: lines broken at the width, a spacer taking
    /// no room there; then the spacers of a line share the room left on
    /// it, and each child is centred in its line's height.
    private func arrange(_ width: CGFloat?, _ subviews: Subviews) -> (CGSize, [CGRect]) {
        let limit = width ?? .infinity
        let spacers = subviews.map { $0[BernRowSpacer.self] }
        let sizes = subviews.indices.map { spacers[$0] ? .zero : subviews[$0].sizeThatFits(.unspecified) }
        var lines: [[Int]] = [[]]
        var x: CGFloat = 0
        for index in subviews.indices {
            if !lines[lines.count - 1].isEmpty && x + sizes[index].width > limit {
                lines.append([])
                x = 0
            }
            lines[lines.count - 1].append(index)
            x += sizes[index].width + gap
        }
        var frames = Array(repeating: CGRect.zero, count: subviews.count)
        var y: CGFloat = 0, widest: CGFloat = 0
        for (number, line) in lines.enumerated() where !line.isEmpty {
            let used = line.reduce(0) { $0 + sizes[$1].width } + gap * CGFloat(line.count - 1)
            let shares = line.filter { spacers[$0] }.count
            let share = shares > 0 && limit.isFinite ? max(0, limit - used) / CGFloat(shares) : 0
            let height = line.map { sizes[$0].height }.max() ?? 0
            let lead = shares == 0 && limit.isFinite ? max(0, limit - used) * align : 0
            var x: CGFloat = lead
            for index in line {
                let width = spacers[index] ? share : sizes[index].width
                let tall = spacers[index] ? height : sizes[index].height
                frames[index] = CGRect(x: x, y: y + (height - tall) / 2, width: width, height: tall)
                x += width + gap
            }
            widest = max(widest, x - gap - lead)
            y += height + (number < lines.count - 1 ? gap : 0)
        }
        return (CGSize(width: width ?? widest, height: y), frames)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        arrange(proposal.width, subviews).0
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let (_, frames) = arrange(bounds.width, subviews)
        for (view, frame) in zip(subviews, frames) {
            view.place(
                at: CGPoint(x: bounds.minX + frame.minX, y: bounds.minY + frame.minY), anchor: .topLeading,
                proposal: view[BernRowSpacer.self] ? ProposedViewSize(frame.size) : .unspecified)
        }
    }
}

/// `Picker(style: chips)`: a chip per option, the chosen one prominent, as
/// system glass capsules at the design's chip size (6.3). In a `Flow` the
/// chips are items of the flow; elsewhere they wrap in a flow of their own.
struct BernChips<Value: Hashable>: View {
    @Binding var selection: Value
    let options: [(String, Value)]
    /// Items of the enclosing flow.
    let flat: Bool
    let target: String
    let label: String
    let actions: BernControlActions

    var body: some View {
        if flat {
            // The flow lays each chip out; the first carries the picker's
            // identity for the control entry.
            ForEach(Array(options.enumerated()), id: \.offset) { index, option in
                if index == 0 {
                    chip(option).bernControl(target, role: "picker", label: label, actions: actions)
                } else {
                    chip(option)
                }
            }
        } else {
            BernFlow(gap: 8) {
                ForEach(Array(options.enumerated()), id: \.offset) { _, option in chip(option) }
            }
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Text(verbatim: label))
            .bernControl(target, role: "picker", label: label, actions: actions)
        }
    }

    private func chip(_ option: (String, Value)) -> some View {
        let selected = option.1 == selection
        return Button { selection = option.1 } label: { Text(verbatim: option.0).lineLimit(1) }
            #if os(tvOS)
            .bernCapsuleControl(height: 40, prominent: selected)
            #else
            .bernCapsuleControl(height: 30, prominent: selected)
            #endif
            .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

/// No publisher is retained after the owning tree disappears or is disabled.
struct BernTimer: View {
    let interval: Double
    let enabled: Bool
    let tick: () -> Void
    var body: some View {
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .modifier(BernTimerModifier(interval: interval, enabled: enabled, tick: tick))
    }
}

/// Modifier form of `BernTimer` for structural SwiftUI containers (`Section`,
/// `Group`) where inserting a child view would create an empty row or section.
struct BernTimerModifier: ViewModifier {
    let interval: Double
    let enabled: Bool
    let tick: () -> Void
    func body(content: Content) -> some View {
        content
            .task(id: enabled) {
                guard enabled else { return }
                while !Task.isCancelled {
                    do { try await Task.sleep(for: .seconds(max(0.05, interval))) } catch { return }
                    guard !Task.isCancelled else { return }
                    tick()
                }
            }
    }
}

/// `Watch`: runs its action when it appears and whenever `value` changes.
struct BernWatch<Value: Equatable>: View {
    let value: Value
    let action: () -> Void
    var body: some View {
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .onChange(of: value, initial: true) { action() }
    }
}

extension View {
    /// `default_focus`: the focus starts on the control when it appears,
    /// the remote's on a television and the keyboard's elsewhere.
    func bernDefaultFocus() -> some View {
        modifier(BernDefaultFocus())
    }

    /// `auto_focus`: focuses an input control once when it mounts, even if
    /// another control currently holds focus.
    func bernAutoFocus() -> some View {
        modifier(BernAutoFocus())
    }

    /// `cursor`: hover pointer style on desktop platforms.
    @ViewBuilder
    func bernCursor(_ cursor: String, enabled: Bool = true) -> some View {
        #if os(macOS)
        let active = enabled && cursor == "pointer"
        if #available(macOS 15.0, *) {
            self.pointerStyle(active ? .link : .default)
        } else {
            self.modifier(BernPointerCursor(active: active))
        }
        #else
        self
        #endif
    }
}

#if os(macOS)
private struct BernPointerCursor: ViewModifier {
    let active: Bool
    @State private var hovered = false
    @State private var pushed = false

    private func sync() {
        let want = active && hovered
        if want && !pushed {
            NSCursor.pointingHand.push()
            pushed = true
        } else if !want && pushed {
            NSCursor.pop()
            pushed = false
        }
    }

    func body(content: Content) -> some View {
        content
            .onHover { inside in
                hovered = inside
                sync()
            }
            .onChange(of: active) { _, _ in
                sync()
            }
            .onDisappear {
                hovered = false
                sync()
            }
    }
}
#endif

private struct BernDefaultFocus: ViewModifier {
    @FocusState private var focused: Bool
    #if os(tvOS)
    @Environment(\.bernFocusScope) private var scope
    #endif

    func body(content: Content) -> some View {
        content
            #if os(tvOS)
            // The focus engine starts here when it chooses the window's
            // focus, at launch and when what had the focus leaves.
            .modifier(BernPreferredFocus(scope: scope))
            #endif
            .focused($focused)
            // Shown later, the control takes the focus once it is in the
            // focus system.
            .onAppear { DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { focused = true } }
    }
}

private struct BernAutoFocus: ViewModifier {
    @FocusState private var focused: Bool
    @State private var didFocus = false

    func body(content: Content) -> some View {
        content
            .focused($focused)
            .onAppear {
                guard !didFocus else { return }
                didFocus = true
                DispatchQueue.main.async { focused = true }
            }
    }
}

#if os(tvOS)
private struct BernPreferredFocus: ViewModifier {
    let scope: Namespace.ID?

    func body(content: Content) -> some View {
        if let scope {
            content.prefersDefaultFocus(true, in: scope)
        } else {
            content
        }
    }
}

private struct BernFocusScopeKey: EnvironmentKey {
    static let defaultValue: Namespace.ID? = nil
}

extension EnvironmentValues {
    /// The window's focus scope on tvOS, where `default_focus` prefers.
    var bernFocusScope: Namespace.ID? {
        get { self[BernFocusScopeKey.self] }
        set { self[BernFocusScopeKey.self] = newValue }
    }
}

/// The window root's focus scope on tvOS.
struct BernFocusScope: ViewModifier {
    @Namespace private var scope

    func body(content: Content) -> some View {
        content
            .focusScope(scope)
            .environment(\.bernFocusScope, scope)
    }
}
#endif

extension View {
    /// A form section's title: in a scene laid out at the design's size on
    /// tvOS, the design's small label (12.5 points, semibold, secondary)
    /// instead of tvOS's large one; the platform's elsewhere.
    @ViewBuilder func bernSectionTitle() -> some View {
        #if os(tvOS)
        modifier(BernSceneSectionText(size: 12.5, weight: .semibold))
        #else
        self
        #endif
    }

    /// A form section's footer, as its title at the design's size.
    @ViewBuilder func bernSectionFooter() -> some View {
        #if os(tvOS)
        modifier(BernSceneSectionText(size: 12.5, weight: .regular))
        #else
        self
        #endif
    }
}

#if os(tvOS)
private struct BernSceneSectionText: ViewModifier {
    let size: CGFloat
    let weight: Font.Weight
    @Environment(\.bernSceneScaled) private var scaled

    func body(content: Content) -> some View {
        if scaled {
            content.font(.system(size: size, weight: weight)).foregroundStyle(.secondary).textCase(nil)
        } else {
            content
        }
    }
}
#endif

extension View {
    /// A text field in a scaled scene on tvOS: tvOS's own field at the
    /// design's size for a television (46 points on 16-point type) instead
    /// of tvOS's, which the scene would enlarge again. tvOS draws its
    /// platter and focus, and selecting it opens the system's keyboard.
    @ViewBuilder func bernFieldLook() -> some View {
        #if os(tvOS)
        modifier(BernTelevisionField())
        #else
        self
        #endif
    }
}

private struct BernInFormKey: EnvironmentKey {
    static let defaultValue = false
}

private struct BernInListKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    /// Inside a form, whose rows frame its fields.
    var bernInForm: Bool {
        get { self[BernInFormKey.self] }
        set { self[BernInFormKey.self] = newValue }
    }

    /// Inside a list, whose rows frame navigation links.
    var bernInList: Bool {
        get { self[BernInListKey.self] }
        set { self[BernInListKey.self] = newValue }
    }
}

/// A navigation link: inside a `Form` or `List`, keeps SwiftUI's native row
/// chrome and disclosure indicator; outside them on macOS and iOS, renders as
/// a full-width borderless row with a trailing chevron so macOS does not draw
/// a push button bezel and iOS does not tint its content like a text link.
struct BernNavLink<Value: Hashable, Content: View>: View {
    let value: Value
    @ViewBuilder let content: () -> Content
    @Environment(\.bernInForm) private var inForm
    @Environment(\.bernInList) private var inList
    #if os(macOS)
    @State private var hovered = false
    #endif

    var body: some View {
        #if os(watchOS)
        NavigationLink(value: value, label: content)
        #elseif os(tvOS)
        if inForm || inList {
            NavigationLink(value: value, label: content)
        } else {
            NavigationLink(value: value) {
                HStack(spacing: 12) {
                    content()
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right")
                        .font(.system(size: 18, weight: .semibold))
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 24)
                .padding(.vertical, 18)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            }
            .buttonStyle(BernTvRowButtonStyle())
        }
        #else
        if inForm || inList {
            NavigationLink(value: value, label: content)
        } else {
            NavigationLink(value: value) {
                HStack(spacing: 8) {
                    content()
                    Spacer(minLength: 0)
                    Image(systemName: "chevron.right")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
                #if os(macOS)
                .background(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(hovered ? Color.primary.opacity(0.06) : Color.clear)
                )
                #endif
            }
            .buttonStyle(.plain)
            #if os(macOS)
            .bernHover { hovered = $0 }
            #endif
        }
        #endif
    }
}

#if os(tvOS)
/// Full-width focusable list row style for tvOS `NavigationLink` items outside
/// a native `Form` or `List`, matching tvOS system row focus behavior instead
/// of SwiftUI's compact tinted capsule button.
private struct BernTvRowButtonStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        BernTvRowButton(configuration: configuration)
    }
}

private struct BernTvRowButton: View {
    let configuration: ButtonStyle.Configuration
    @Environment(\.isFocused) private var focused
    @Environment(\.isEnabled) private var enabled
    @Environment(\.colorScheme) private var scheme
    @BernReducedMotion private var reduce

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        configuration.label
            .foregroundStyle(focused ? Color.black : Color.primary)
            .environment(\.colorScheme, focused ? .light : scheme)
            .background {
                if focused {
                    shape.fill(Color.white)
                }
            }
            .contentShape(shape)
            .scaleEffect(configuration.isPressed ? 0.99 : focused ? 1.015 : 1)
            .shadow(color: .black.opacity(focused ? 0.35 : 0), radius: focused ? 14 : 0, y: focused ? 6 : 0)
            .opacity(enabled ? 1 : 0.45)
            .animation(
                reduce || bernForcedReduceMotion
                    ? .easeInOut(duration: 0.15)
                    : .spring(response: 0.3, dampingFraction: focused ? 0.7 : 1),
                value: focused)
    }
}
#endif

extension View {
    /// An iPhone or iPad field outside a form, which SwiftUI draws as bare
    /// text: a filled box around it, as the system's sign-in sheets have.
    func bernFieldBox() -> some View {
        modifier(BernFieldBox())
    }
}

private struct BernFieldBox: ViewModifier {
    @Environment(\.bernInForm) private var inForm

    @ViewBuilder func body(content: Content) -> some View {
        #if os(watchOS)
        // watchOS TextField draws its own rounded platter outside a form too.
        content
        #else
        if inForm {
            content
        } else {
            content
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .frame(minHeight: 46)
                #if os(iOS)
                .background(Color(uiColor: .tertiarySystemFill), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                #endif
        }
        #endif
    }
}

#if os(tvOS)
private struct BernTelevisionField: ViewModifier {
    @Environment(\.bernSceneScaled) private var scaled

    func body(content: Content) -> some View {
        if scaled {
            // tvOS's own field, which draws its platter and its focus, at
            // the design's size.
            content
                .font(.system(size: 16))
                .frame(minHeight: 46)
        } else {
            content
        }
    }
}
#endif

#if os(macOS)
/// Intercepts plain (non-Command/Control/Option) shortcuts on macOS before a
/// focused button, slider, picker, or menu button can swallow keys such as
/// Space. Yields to text editors, open native menus, modal sheets/panels,
/// `ShortcutInput` recording, open popovers closing on Escape, and active
/// hold shortcuts.
@MainActor
enum BernPlainShortcutMonitor {
    private static var monitor: Any?
    private static var observers: [NSObjectProtocol] = []
    private static var trackingMenuDepth = 0

    static func install() {
        guard monitor == nil else { return }
        let center = NotificationCenter.default
        observers.append(center.addObserver(
            forName: NSMenu.didBeginTrackingNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { trackingMenuDepth += 1 }
        })
        observers.append(center.addObserver(
            forName: NSMenu.didEndTrackingNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated { trackingMenuDepth = max(0, trackingMenuDepth - 1) }
        })
        monitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { event in
            let consumed = MainActor.assumeIsolated { handle(event) }
            return consumed ? nil : event
        }
    }

    static func isTextEditing(in window: NSWindow?) -> Bool {
        guard let responder = window?.firstResponder else { return false }
        if responder is NSText { return true }
        let name = String(describing: type(of: responder))
        return name.contains("WKContentView") || name.contains("WKWebView")
    }

    static func hasMarkedText(in window: NSWindow?) -> Bool {
        (window?.firstResponder as? NSTextInputClient)?.hasMarkedText() ?? false
    }

    static func hasOpenInteractiveChildWindow(in window: NSWindow?) -> Bool {
        window?.childWindows?.contains(where: {
            $0.isVisible && !$0.ignoresMouseEvents && !($0 is BernAttachedPanel)
        }) ?? false
    }

    private static func ownerContext(for eventWindow: NSWindow?) -> BernWindowContext? {
        guard let eventWindow else { return nil }
        let contexts = Array(BernHost.shared.windows.values)
        if let direct = contexts.first(where: { $0.platform.nsWindow === eventWindow }) {
            return direct
        }
        // Modal sheets must not fall through to the obscured parent window.
        guard eventWindow.sheetParent == nil else { return nil }
        var candidate = eventWindow.parent
        while let current = candidate {
            if let match = contexts.first(where: { $0.platform.nsWindow === current }) {
                return match
            }
            candidate = current.parent
        }
        return nil
    }

    static func canIntercept(event: NSEvent, owner: BernWindowContext?) -> Bool {
        guard !BernShortcuts.isRecording,
              trackingMenuDepth == 0,
              RunLoop.current.currentMode != .eventTracking,
              NSApp.modalWindow == nil,
              !(event.window is NSOpenPanel),
              !(event.window is NSSavePanel)
        else { return false }
        if let eventWindow = event.window, eventWindow.attachedSheet != nil {
            return false
        }
        if let owner {
            if owner.platform.nsWindow?.attachedSheet != nil {
                return false
            }
            if owner.modalOpen {
                return false
            }
        }
        return true
    }

    private static func isStandardPasteboardCommand(_ event: NSEvent, flags: NSEvent.ModifierFlags) -> Bool {
        guard flags == .command else { return false }
        guard let ch = event.charactersIgnoringModifiers?.lowercased(), ch.count == 1 else { return false }
        return ch == "x" || ch == "c" || ch == "v"
    }

    private static func handle(_ event: NSEvent) -> Bool {
        let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        let mods = flags.intersection([.command, .control, .option, .shift])
        let isPlain = flags.isDisjoint(with: [.command, .control, .option])
        let isPlainEscape = event.keyCode == 53 && mods.isEmpty
        let isPasteboardCmd = !isPlain && isStandardPasteboardCommand(event, flags: flags)
        // Modified shortcuts (Cmd/Ctrl/Option) normally route through AppKit's
        // key-equivalent dispatch ahead of focused buttons and keep native menu
        // bar feedback. However, standard pasteboard keys (Cmd+X/C/V) collide
        // with the system Edit menu's `.pasteboard` group when no native text
        // control is focused, so dispatch enabled app-registered handlers here.
        guard isPlain || isPasteboardCmd else { return false }
        if isTextEditing(in: event.window) {
            guard isPlainEscape, !hasMarkedText(in: event.window) else { return false }
        }

        let owner = ownerContext(for: event.window)
        guard canIntercept(event: event, owner: owner) else { return false }

        if isPasteboardCmd {
            if let owner {
                for entry in owner.mountedShortcuts.reversed() {
                    guard entry.enabled,
                          let shortcut = entry.shortcut,
                          BernShortcuts.matches(event: event, shortcut: shortcut)
                    else { continue }
                    if !entry.quiet {
                        owner.wakeIdle?()
                    }
                    entry.action()
                    return true
                }
            }
            if event.window?.sheetParent == nil,
               let menuMatch = BernMenuItems.matchingShortcut(for: event) {
                owner?.wakeIdle?()
                menuMatch.action()
                return true
            }
            return false
        }

        // Let an open popover, search palette, or interactive popup child window
        // dismiss on Escape before any window Escape shortcut.
        if event.keyCode == 53 {
            if let owner, !owner.popoverStack.isEmpty || owner.searchPaletteOpen {
                return false
            }
            if hasOpenInteractiveChildWindow(in: event.window) {
                return false
            }
        }
        // Hold shortcuts own their own tap/hold lifecycle.
        if let owner, owner.holdShortcutMatchers.values.contains(where: { $0(event) }) {
            return false
        }

        if let owner {
            for entry in owner.mountedShortcuts.reversed() {
                guard entry.enabled,
                      let shortcut = entry.shortcut,
                      shortcut.modifiers.isDisjoint(with: [.command, .control, .option]),
                      BernShortcuts.matches(event: event, shortcut: shortcut)
                else { continue }
                if !entry.quiet {
                    owner.wakeIdle?()
                }
                entry.action()
                return true
            }
        }

        if event.window?.sheetParent == nil,
           let menuMatch = BernMenuItems.matchingPlainShortcut(for: event) {
            owner?.wakeIdle?()
            menuMatch.action()
            return true
        }
        return false
    }
}

@MainActor
private final class BernShortcutActionBox {
    var run: () -> Void
    init(_ run: @escaping () -> Void) { self.run = run }
}

private struct BernControlShortcutModifier: ViewModifier {
    let shortcut: KeyboardShortcut?
    let enabled: Bool
    let action: () -> Void
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @Environment(\.isEnabled) private var envEnabled
    @Environment(\.bernInert) private var inert
    @State private var actionBox = BernShortcutActionBox {}
    @State private var windowEntry: BernWindowContext.WindowShortcut?

    private var effectiveEnabled: Bool { enabled && envEnabled && !inert }

    func body(content: Content) -> some View {
        let _ = { actionBox.run = action }()
        content
            .keyboardShortcut(shortcut)
            .onAppear { sync(mounted: true) }
            .onDisappear { sync(mounted: false) }
            .onChange(of: effectiveEnabled) { _, _ in sync(mounted: true) }
            .onChange(of: shortcut?.key) { _, _ in sync(mounted: true) }
            .onChange(of: shortcut?.modifiers.rawValue) { _, _ in sync(mounted: true) }
    }

    private func sync(mounted: Bool) {
        guard let window else { return }
        if !mounted || shortcut == nil {
            if let entry = windowEntry {
                window.mountedShortcuts.removeAll { $0 === entry }
                windowEntry = nil
            }
            return
        }
        BernPlainShortcutMonitor.install()
        if let entry = windowEntry {
            entry.shortcut = shortcut
            entry.enabled = effectiveEnabled
        } else {
            let box = actionBox
            let entry = BernWindowContext.WindowShortcut(
                shortcut: shortcut,
                enabled: effectiveEnabled,
                quiet: false,
                action: { box.run() }
            )
            window.mountedShortcuts.append(entry)
            windowEntry = entry
        }
    }
}

extension View {
    func bernKeyboardShortcut(_ shortcut: KeyboardShortcut?, enabled: Bool = true, action: @escaping () -> Void) -> some View {
        modifier(BernControlShortcutModifier(shortcut: shortcut, enabled: enabled, action: action))
    }
}
#endif

/// `Shortcut`: a keyboard shortcut without a control of its own; on tvOS
/// the Siri Remote's button that stands for the key.
struct BernKeyShortcut: View {
    #if os(tvOS)
    let remote: BernRemoteKey?
    #elseif !os(watchOS)
    let shortcut: KeyboardShortcut?
    #endif
    let enabled: Bool
    let quiet: Bool
    let action: () -> Void
    #if os(macOS)
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @Environment(\.isEnabled) private var envEnabled
    @Environment(\.bernInert) private var inert
    @State private var quietEntry: BernWindowContext.QuietShortcut?
    @State private var windowEntry: BernWindowContext.WindowShortcut?
    @State private var actionBox = BernShortcutActionBox {}
    private var effectiveEnabled: Bool { enabled && envEnabled && !inert }
    #endif

    /// A shortcut that follows state may be none for a while: the key
    /// does nothing then.
    #if os(tvOS)
    init(remote: BernRemoteKey?, enabled: Bool, quiet: Bool = false, action: @escaping () -> Void) {
        self.remote = remote
        self.enabled = enabled
        self.quiet = quiet
        self.action = action
    }
    #elseif !os(watchOS)
    init(shortcut: KeyboardShortcut?, enabled: Bool, quiet: Bool = false, action: @escaping () -> Void) {
        self.shortcut = shortcut
        self.enabled = enabled
        self.quiet = quiet
        self.action = action
    }
    #endif

    var body: some View {
        #if os(tvOS)
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .bernRemoteShortcut(remote, enabled: enabled, quiet: quiet, action: action)
        #elseif os(watchOS)
        EmptyView()
        #elseif os(macOS)
        let _ = { actionBox.run = action }()
        Button(action: action) { EmptyView() }
            .buttonStyle(.plain)
            .keyboardShortcut(shortcut)
            .disabled(!enabled || shortcut == nil)
            .opacity(0)
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
            .onAppear { syncRegistration(mounted: true) }
            .onDisappear { syncRegistration(mounted: false) }
            .onChange(of: effectiveEnabled) { _, _ in syncRegistration(mounted: true) }
            .onChange(of: shortcut?.key) { _, _ in syncRegistration(mounted: true) }
            .onChange(of: shortcut?.modifiers.rawValue) { _, _ in syncRegistration(mounted: true) }
        #else
        Button(action: action) { EmptyView() }
            .buttonStyle(.plain)
            .keyboardShortcut(shortcut)
            .disabled(!enabled || shortcut == nil)
            .opacity(0)
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
        #endif
    }

    #if os(macOS)
    private func syncRegistration(mounted: Bool) {
        syncQuiet(mounted: mounted)
        guard let window else { return }
        if !mounted || shortcut == nil {
            if let entry = windowEntry {
                window.mountedShortcuts.removeAll { $0 === entry }
                windowEntry = nil
            }
            return
        }
        BernPlainShortcutMonitor.install()
        if let entry = windowEntry {
            entry.shortcut = shortcut
            entry.enabled = effectiveEnabled
            entry.quiet = quiet
        } else {
            let box = actionBox
            let entry = BernWindowContext.WindowShortcut(
                shortcut: shortcut,
                enabled: effectiveEnabled,
                quiet: quiet,
                action: { box.run() }
            )
            window.mountedShortcuts.append(entry)
            windowEntry = entry
        }
    }

    private func syncQuiet(mounted: Bool) {
        guard let window else { return }
        if !mounted || !quiet {
            if let entry = quietEntry {
                window.quietShortcuts.removeAll { $0 === entry }
                quietEntry = nil
            }
            return
        }
        if let entry = quietEntry {
            entry.shortcut = shortcut
            entry.enabled = effectiveEnabled
        } else {
            let entry = BernWindowContext.QuietShortcut(shortcut: shortcut, enabled: effectiveEnabled)
            window.quietShortcuts.append(entry)
            quietEntry = entry
        }
    }
    #endif
}

/// `Shortcut(hold:, hold_after:)`: holding the key past `holdAfter` sets `hold`
/// true until release; releasing sooner fires `action` as a tap.
struct BernHoldKeyShortcut: View {
    #if !os(tvOS) && !os(watchOS)
    let shortcut: KeyboardShortcut?
    #endif
    let enabled: Bool
    let quiet: Bool
    @Binding var hold: Bool
    let holdAfter: Double
    let action: () -> Void
    #if os(macOS)
    @Environment(BernWindowContext.self) private var window: BernWindowContext?
    @State private var controller = HoldController()
    #endif

    #if !os(tvOS) && !os(watchOS)
    init(
        shortcut: KeyboardShortcut?, enabled: Bool, quiet: Bool = false,
        hold: Binding<Bool>, holdAfter: Double, action: @escaping () -> Void
    ) {
        self.shortcut = shortcut
        self.enabled = enabled
        self.quiet = quiet
        self._hold = hold
        self.holdAfter = holdAfter
        self.action = action
    }
    #endif

    var body: some View {
        #if os(macOS)
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            .onAppear { sync(mounted: true) }
            .onDisappear { sync(mounted: false) }
            .onChange(of: enabled) { _, _ in sync(mounted: true) }
            .onChange(of: shortcut?.key) { _, _ in sync(mounted: true) }
            .onChange(of: shortcut?.modifiers.rawValue) { _, _ in sync(mounted: true) }
            .onChange(of: holdAfter) { _, _ in sync(mounted: true) }
        #elseif os(iOS)
        Button(action: action) { EmptyView() }
            .buttonStyle(.plain)
            .keyboardShortcut(shortcut)
            .disabled(!enabled || shortcut == nil)
            .opacity(0)
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
        #else
        EmptyView()
        #endif
    }

    #if os(macOS)
    private func sync(mounted: Bool) {
        controller.update(
            mounted: mounted,
            window: window,
            shortcut: shortcut,
            enabled: enabled,
            quiet: quiet,
            holdAfter: holdAfter,
            setHold: { hold = $0 },
            action: action
        )
    }

    @MainActor
    private final class HoldController {
        private var monitor: Any?
        private var observers: [NSObjectProtocol] = []
        private var timer: DispatchWorkItem?
        private var activeKeyCode: UInt16?
        private var held = false
        private let holdToken = UUID()
        private weak var window: BernWindowContext?
        private var shortcut: KeyboardShortcut?
        private var enabled = false
        private var quiet = false
        private var holdAfter = 0.3
        private var setHold: (Bool) -> Void = { _ in }
        private var action: () -> Void = {}
        private var quietEntry: BernWindowContext.QuietShortcut?

        func update(
            mounted: Bool,
            window: BernWindowContext?,
            shortcut: KeyboardShortcut?,
            enabled: Bool,
            quiet: Bool,
            holdAfter: Double,
            setHold: @escaping (Bool) -> Void,
            action: @escaping () -> Void
        ) {
            let keyChanged = self.shortcut?.key != shortcut?.key
                || self.shortcut?.modifiers != shortcut?.modifiers
            if !mounted || !enabled || keyChanged {
                cancel()
            }
            self.window = window
            self.shortcut = shortcut
            self.enabled = enabled
            self.quiet = quiet
            self.holdAfter = max(0.01, holdAfter)
            self.setHold = setHold
            self.action = action
            syncQuiet(mounted: mounted)
            if mounted {
                install()
            } else {
                teardown()
            }
        }

        private func syncQuiet(mounted: Bool) {
            guard let window else { return }
            if !mounted || !quiet {
                if let entry = quietEntry {
                    window.quietShortcuts.removeAll { $0 === entry }
                    quietEntry = nil
                }
                return
            }
            if let entry = quietEntry {
                entry.shortcut = shortcut
                entry.enabled = enabled
            } else {
                let entry = BernWindowContext.QuietShortcut(shortcut: shortcut, enabled: enabled)
                window.quietShortcuts.append(entry)
                quietEntry = entry
            }
        }

        private func install() {
            if let window {
                window.holdShortcutMatchers[holdToken] = { [weak self] event in
                    guard let self, self.enabled, let shortcut = self.shortcut else { return false }
                    return BernShortcuts.matches(event: event, shortcut: shortcut)
                }
            }
            guard monitor == nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp]) { [weak self] event in
                let consume = MainActor.assumeIsolated {
                    self?.handle(event) ?? false
                }
                return consume ? nil : event
            }
            let names: [Notification.Name] = [
                NSWindow.didResignKeyNotification,
                NSApplication.didResignActiveNotification,
            ]
            observers = names.map { name in
                NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                    MainActor.assumeIsolated { self?.cancel() }
                }
            }
        }

        private func teardown() {
            cancel()
            window?.holdShortcutMatchers.removeValue(forKey: holdToken)
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            for observer in observers { NotificationCenter.default.removeObserver(observer) }
            observers.removeAll()
        }

        private func cancel() {
            timer?.cancel()
            timer = nil
            activeKeyCode = nil
            if held {
                held = false
                setHold(false)
            }
        }

        private func handle(_ event: NSEvent) -> Bool {
            if event.type == .keyUp {
                guard let active = activeKeyCode, event.keyCode == active else { return false }
                timer?.cancel()
                timer = nil
                activeKeyCode = nil
                let wasHeld = held
                held = false
                if wasHeld {
                    setHold(false)
                } else if enabled && !BernShortcuts.isRecording {
                    action()
                }
                return true
            }
            guard enabled, let shortcut,
                  BernPlainShortcutMonitor.canIntercept(event: event, owner: window),
                  let nsWindow = window?.platform.nsWindow,
                  let eventWindow = event.window
            else { return false }
            var owned = eventWindow === nsWindow
            if !owned && eventWindow.sheetParent == nil {
                var candidate = eventWindow.parent
                while let current = candidate {
                    if current === nsWindow {
                        owned = true
                        break
                    }
                    candidate = current.parent
                }
            }
            guard owned else { return false }
            if activeKeyCode == event.keyCode {
                return true
            }
            guard !event.isARepeat else { return false }
            let editing = BernPlainShortcutMonitor.isTextEditing(in: eventWindow)
            if editing && shortcut.modifiers.isDisjoint(with: [.command, .control, .option]) {
                return false
            }
            guard BernShortcuts.matches(event: event, shortcut: shortcut) else { return false }
            activeKeyCode = event.keyCode
            held = false
            timer?.cancel()
            let work = DispatchWorkItem { [weak self] in
                MainActor.assumeIsolated {
                    guard let self, self.activeKeyCode != nil else { return }
                    self.held = true
                    self.setHold(true)
                }
            }
            timer = work
            DispatchQueue.main.asyncAfter(deadline: .now() + holdAfter, execute: work)
            return true
        }
    }
    #endif
}

// MARK: - Shortcut inputs

/// `ShortcutInput`: a button showing the shortcut as the platform writes
/// it; pressed, it takes the next key with its modifiers. Escape leaves the
/// shortcut as it was, Delete alone clears it, and a press elsewhere stops
/// waiting. A keyboard is needed: on a television it only shows the
/// shortcut, and on iOS it waits for a hardware keyboard's keys.
struct BernShortcutInput: View {
    let current: String
    let label: String
    let labelHidden: Bool
    let prompt: String
    let empty: String
    let commit: (String) -> Void
    @State private var recording = false
    #if os(macOS)
    @State private var monitor: Any?
    @State private var recordingToken = UUID()
    #elseif os(iOS)
    @FocusState private var focused: Bool
    #endif

    private var shown: String {
        if recording { return prompt }
        let text = BernShortcuts.display(current)
        return text.isEmpty ? empty : text
    }

    var body: some View {
        if labelHidden {
            field.accessibilityLabel(SwiftUI.Text(verbatim: label))
        } else {
            SwiftUI.LabeledContent {
                field
            } label: {
                SwiftUI.Text(verbatim: label)
            }
        }
    }

    @ViewBuilder private var field: some View {
        #if os(tvOS) || os(watchOS)
        SwiftUI.Text(verbatim: shown).foregroundStyle(.secondary)
        #else
        SwiftUI.Button {
            recording.toggle()
        } label: {
            SwiftUI.Text(verbatim: shown)
                .monospacedDigit()
                .frame(minWidth: 72)
        }
        .bernButtonLook(.secondary)
        #if os(macOS)
        .onChange(of: recording) { _, now in now ? listen() : stop() }
        .onDisappear { recording = false; stop() }
        #else
        .focusable(recording)
        .focused($focused)
        .onChange(of: recording) { _, now in focused = now }
        .onChange(of: focused) { _, now in if !now { recording = false } }
        .onKeyPress(phases: .down) { press in
            guard recording else { return .ignored }
            take(press)
            return .handled
        }
        #endif
        #endif
    }

    private func finish(_ keys: String?) {
        recording = false
        if let keys { commit(keys) }
    }

    #if os(macOS)
    /// Take key presses before windows and menus do, while waiting: the
    /// shortcut being chosen must not run what it is bound to now. A
    /// click anywhere stops waiting.
    private func listen() {
        stop()
        BernShortcuts.beginRecording(recordingToken)
        monitor = NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .leftMouseDown, .rightMouseDown]) { event in
            guard recording else { return event }
            if event.type != .keyDown {
                recording = false
                return event
            }
            let flags = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
            let held = BernShortcuts.modifiers(
                command: flags.contains(.command), control: flags.contains(.control),
                option: flags.contains(.option), shift: flags.contains(.shift))
            if event.keyCode == 53 {
                finish(nil)
                return nil
            }
            let key = BernShortcuts.macKeyCodes[event.keyCode]
                ?? event.characters(byApplyingModifiers: [])?.lowercased()
            if key == "delete" && held.isEmpty {
                finish("")
                return nil
            }
            // Function keys and other keys Bern has no name for wait for another.
            if let key, let keys = BernShortcuts.normalized((held + [key]).joined(separator: "+")), !keys.isEmpty {
                finish(keys)
            }
            return nil
        }
    }

    private func stop() {
        BernShortcuts.endRecording(recordingToken)
        if let monitor { NSEvent.removeMonitor(monitor) }
        monitor = nil
    }
    #elseif os(iOS)
    private func take(_ press: KeyPress) {
        let named: [(KeyEquivalent, String)] = [
            (.space, "space"), (.return, "return"), (.tab, "tab"), (.delete, "delete"),
            (.upArrow, "up"), (.downArrow, "down"), (.leftArrow, "left"), (.rightArrow, "right"),
            (.home, "home"), (.end, "end"), (.pageUp, "pageup"), (.pageDown, "pagedown"),
        ]
        if press.key == .escape {
            finish(nil)
            return
        }
        let held = BernShortcuts.modifiers(
            command: press.modifiers.contains(.command), control: press.modifiers.contains(.control),
            option: press.modifiers.contains(.option), shift: press.modifiers.contains(.shift))
        let key = named.first { $0.0 == press.key }?.1 ?? String(press.key.character).lowercased()
        if key == "delete" && held.isEmpty {
            finish("")
            return
        }
        if let keys = BernShortcuts.normalized((held + [key]).joined(separator: "+")), !keys.isEmpty {
            finish(keys)
        }
    }
    #endif
}

// MARK: - Forms on their page

private struct BernFormRowKey: EnvironmentKey {
    static let defaultValue: Color? = nil
}

extension EnvironmentValues {
    /// The rows' background of the form around, when its style gives one.
    var bernFormRow: Color? {
        get { self[BernFormRowKey.self] }
        set { self[BernFormRowKey.self] = newValue }
    }
}

extension View {
    /// Color the native split columns in place, keeping the navigation
    /// container and its toolbar safe area intact. Only the paint extends
    /// under the bars; the column's content keeps its original layout.
    @ViewBuilder func bernSidebarStyle(_ style: BernStyle) -> some View {
        if let background = style.base.background?.color {
            self.bernScrollContentBackgroundHidden()
                .background { background.ignoresSafeArea(.container) }
        } else {
            self
        }
    }

    @ViewBuilder func bernDetailStyle(_ style: BernStyle) -> some View {
        if let background = style.base.background?.color {
            self.background { background.ignoresSafeArea(.container) }
        } else {
            self
        }
    }

    /// A form standing on its page: with a background in its style, its
    /// rows take that and the form's own grouped background gives way to
    /// the page's.
    @ViewBuilder func bernFormStyle(_ style: BernStyle) -> some View {
        if let row = style.base.background?.color {
            self.bernScrollContentBackgroundHidden().environment(\.bernFormRow, row)
        } else {
            self
        }
    }

    /// The room between a form's sections; with a heading, none above it,
    /// so that it stands at the top of the page.
    @ViewBuilder func bernFormLayout(gap: Double?, rowHeight: Double?, heading: Bool) -> some View {
        #if os(iOS)
        self.bernSectionSpacing(gap).bernMinRowHeight(rowHeight).bernHeadingMargin(heading)
        #else
        self.bernMinRowHeight(rowHeight)
        #endif
    }

    #if os(iOS)
    @ViewBuilder private func bernSectionSpacing(_ gap: Double?) -> some View {
        if let gap { self.listSectionSpacing(CGFloat(gap)) } else { self }
    }

    @ViewBuilder private func bernHeadingMargin(_ heading: Bool) -> some View {
        if heading { self.contentMargins(.top, 0, for: .scrollContent) } else { self }
    }
    #endif

    @ViewBuilder private func bernMinRowHeight(_ height: Double?) -> some View {
        if let height { self.environment(\.defaultMinListRowHeight, CGFloat(height)) } else { self }
    }

    /// A section's rows inset by `x` along their sides and `y` above and
    /// below, the platform's where not given.
    @ViewBuilder func bernRowInsets(x: Double?, y: Double?) -> some View {
        #if os(iOS)
        let side = CGFloat(x ?? 16), edge = CGFloat(y ?? 11)
        self.listRowInsets(EdgeInsets(top: edge, leading: side, bottom: edge, trailing: side))
        #else
        if x != nil || y != nil {
            self.listRowInsets(EdgeInsets(top: CGFloat(y ?? 6), leading: CGFloat(x ?? 10), bottom: CGFloat(y ?? 6), trailing: CGFloat(x ?? 10)))
        } else {
            self
        }
        #endif
    }

    /// The rows of a plain section stand on the page: no background, no
    /// margins, no separators, and no clipping, so that what reaches past
    /// them (the glow of a glass button) is not cut at the row's rounded
    /// edge.
    func bernPlainRows() -> some View {
        self.listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets())
            .bernListRowSeparatorHidden()
            #if canImport(UIKit) && !os(watchOS)
            .background(BernUnclippedRow())
            #endif
    }
}

#if canImport(UIKit) && !os(watchOS)
/// UIKit clips a grouped list's cells to their section's rounded shape, the
/// content too. A plain row has nothing to round: its cell and the views up
/// to it stop clipping, again whenever UIKit lays the row out.
private struct BernUnclippedRow: UIViewRepresentable {
    func makeUIView(context: Context) -> BernUnclippingView { BernUnclippingView() }
    func updateUIView(_ view: BernUnclippingView, context: Context) { view.unclip() }
}

final class BernUnclippingView: UIView {
    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
    }
    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        unclip()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        unclip()
    }

    func unclip() {
        var view = superview
        while let current = view, !(current is UICollectionView || current is UITableView) {
            current.clipsToBounds = false
            current.layer.masksToBounds = false
            if current is UICollectionViewCell || current is UITableViewCell { break }
            view = current.superview
        }
    }
}
#endif

/// The rows' insets a form gives all its sections.
struct BernFormInsets: Equatable {
    var x: Double?
    var y: Double?
}

private struct BernFormInsetsKey: EnvironmentKey {
    static let defaultValue: BernFormInsets? = nil
}

extension EnvironmentValues {
    var bernFormInsets: BernFormInsets? {
        get { self[BernFormInsetsKey.self] }
        set { self[BernFormInsetsKey.self] = newValue }
    }
}

/// The rows of a section take the form's row background and insets, when
/// it gives them.
struct BernFormRows: ViewModifier {
    @Environment(\.bernFormRow) private var row
    @Environment(\.bernFormInsets) private var insets
    @ViewBuilder func body(content: Content) -> some View {
        let filled = Group {
            if let row { content.listRowBackground(row) } else { content }
        }
        if let insets {
            filled.bernRowInsets(x: insets.x, y: insets.y)
        } else {
            filled
        }
    }
}

/// A mounted, reversible host brightness override. Unsupported hosts report
/// absence rather than drawing a dimming layer or changing monitor gamma.
struct BernScreenBrightness: View {
    let value: Binding<Double>
    let available: Binding<Bool>
    @Environment(BernWindowContext.self) private var window
    @Environment(\.scenePhase) private var phase
    @State private var mounted = false
    #if os(iOS)
    @State private var screen: UIScreen?
    @State private var hostScreen: UIScreen?
    @State private var owner = UUID()
    @State private var applied: Double?
    #endif

    var body: some View {
        Color.clear.frame(width: 0, height: 0).accessibilityHidden(true)
            #if os(iOS)
            .background(BernBrightnessScreenProbe { found in hostScreen = found })
            .onChange(of: hostScreen) { _, _ in restore(); activate() }
            #endif
            .onAppear { mounted = true; activate() }
            .onDisappear { mounted = false; restore() }
            .onChange(of: phase) { _, phase in
                if phase == .active { activate() } else { restore() }
            }
            .onChange(of: value.wrappedValue) { _, value in
                #if os(iOS)
                guard let screen, mounted, phase == .active,
                      value.isFinite, value != applied else { return }
                let next = min(max(value, 0), 1)
                BernBrightnessOverrides.shared.update(screen: ObjectIdentifier(screen), owner: owner, value: next)
                applied = next
                #endif
            }
    }

    private func activate() {
        #if os(iOS)
        guard mounted, phase == .active, screen == nil, window.touch,
              let current = hostScreen else {
            if screen == nil { available.wrappedValue = false }
            return
        }
        screen = current
        let initial = BernBrightnessOverrides.shared.acquire(
            screen: ObjectIdentifier(current), owner: owner,
            read: { Double(current.brightness) }, write: { current.brightness = $0 }
        )
        applied = initial
        value.wrappedValue = initial
        available.wrappedValue = true
        #else
        available.wrappedValue = false
        #endif
    }

    private func restore() {
        #if os(iOS)
        if let screen {
            BernBrightnessOverrides.shared.release(screen: ObjectIdentifier(screen), owner: owner)
        }
        applied = nil
        screen = nil
        #endif
        available.wrappedValue = false
    }
}

#if os(iOS)
private struct BernBrightnessScreenProbe: UIViewRepresentable {
    let changed: @MainActor (UIScreen?) -> Void
    func makeUIView(context: Context) -> Probe { Probe(changed: changed) }
    func updateUIView(_ view: Probe, context: Context) { view.changed = changed }
    final class Probe: UIView {
        var changed: @MainActor (UIScreen?) -> Void
        init(changed: @escaping @MainActor (UIScreen?) -> Void) {
            self.changed = changed
            super.init(frame: .zero)
            isUserInteractionEnabled = false
        }
        required init?(coder: NSCoder) { nil }
        override func didMoveToWindow() {
            super.didMoveToWindow()
            let screen = window?.windowScene?.screen
            // SwiftUI is mounting this representable; deliver outside its update.
            Task { @MainActor [weak self] in self?.changed(screen) }
        }
    }
}
#endif

// MARK: - Tooltip, Banner, Disclosure, NumberInput, Alert, ComboBox

@MainActor
@Observable
public final class BernTooltipSettings {
    public static let shared = BernTooltipSettings()

    public var enabled = true

    private init() {}

    public func setEnabled(_ enabled: Bool) {
        guard self.enabled != enabled else { return }
        self.enabled = enabled
        #if os(macOS)
        if !enabled {
            bernHideActiveMacProgressiveTooltip()
        }
        #elseif os(iOS)
        if !enabled {
            bernHideActiveIOSTooltip()
        }
        #endif
    }
}

private struct BernHasTooltipKey: EnvironmentKey {
    static let defaultValue = false
}

extension EnvironmentValues {
    var bernHasTooltip: Bool {
        get { self[BernHasTooltipKey.self] }
        set { self[BernHasTooltipKey.self] = newValue }
    }
}

#if os(macOS)
private struct BernMacTooltipOverlay: NSViewRepresentable {
    let text: String

    func makeNSView(context: Context) -> BernMacTooltipView {
        let view = BernMacTooltipView()
        view.update(text: text)
        return view
    }

    func updateNSView(_ nsView: BernMacTooltipView, context: Context) {
        nsView.update(text: text)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: BernMacTooltipView, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: .zero)
    }
}

@MainActor
private final class BernMacTooltipView: NSView, NSViewToolTipOwner {
    private var tooltipText = ""
    private var installedRect: NSRect = .zero
    private var hasToolTip = false

    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }

    override func layout() {
        super.layout()
        syncToolTip()
    }

    override func setFrameSize(_ newSize: NSSize) {
        super.setFrameSize(newSize)
        syncToolTip()
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        syncToolTip(force: window != nil)
    }

    func update(text: String) {
        guard tooltipText != text else { return }
        tooltipText = text
        syncToolTip(force: true)
    }

    private func syncToolTip(force: Bool = false) {
        let rect = bounds
        let active = !tooltipText.isEmpty && rect.width > 0 && rect.height > 0
        if !active {
            if hasToolTip {
                removeAllToolTips()
                hasToolTip = false
                installedRect = .zero
            }
            return
        }
        if !force && hasToolTip && installedRect == rect {
            return
        }
        removeAllToolTips()
        addToolTip(rect, owner: self, userData: nil)
        hasToolTip = true
        installedRect = rect
    }

    func view(
        _ view: NSView,
        stringForToolTip tag: NSView.ToolTipTag,
        point: NSPoint,
        userData data: UnsafeMutableRawPointer?
    ) -> String {
        tooltipText
    }
}

private final class BernMacProgressiveTooltipPanel: NSPanel {
    override var canBecomeKey: Bool { false }
    override var canBecomeMain: Bool { false }
}

private struct BernMacProgressiveTooltipContent: View {
    let title: String
    let keys: String
    let detail: String
    let expanded: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(alignment: .center, spacing: 6) {
                if !title.isEmpty {
                    Text(verbatim: title)
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(.primary)
                        .fixedSize(horizontal: true, vertical: false)
                }
                if !keys.isEmpty {
                    Text(verbatim: keys)
                        .font(.system(size: 11, weight: .medium))
                        .foregroundStyle(.secondary)
                        .padding(.horizontal, 4)
                        .padding(.vertical, 1)
                        .background(
                            RoundedRectangle(cornerRadius: 4, style: .continuous)
                                .fill(Color.primary.opacity(0.08))
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 4, style: .continuous)
                                .strokeBorder(Color.primary.opacity(0.16), lineWidth: 0.5)
                        )
                        .fixedSize(horizontal: true, vertical: false)
                }
            }
            if expanded && !detail.isEmpty {
                Text(verbatim: detail)
                    .font(.system(size: 11.5))
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.leading)
                    .lineLimit(nil)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, 9)
        .padding(.vertical, 6)
    }
}

@MainActor
func bernHideActiveMacProgressiveTooltip() {
    BernMacProgressiveTooltipController.hideIfActive(for: nil)
}

@MainActor
private final class BernMacProgressiveTooltipController {
    private static var instance: BernMacProgressiveTooltipController?
    static var shared: BernMacProgressiveTooltipController {
        if let existing = instance {
            return existing
        }
        let created = BernMacProgressiveTooltipController()
        instance = created
        return created
    }

    static func updateIfActive(for view: BernMacProgressiveTooltipView) {
        instance?.updateIfActive(for: view)
    }

    static func hideIfActive(for view: BernMacProgressiveTooltipView?) {
        instance?.hide(for: view)
    }

    private let panel: BernMacProgressiveTooltipPanel
    private let effectView: NSVisualEffectView
    private let hostingController: NSHostingController<BernMacProgressiveTooltipContent>
    private var expanded = false
    private weak var owner: BernMacProgressiveTooltipView?
    private var expandWork: DispatchWorkItem?
    private var eventMonitor: Any?
    private var resignObserver: NSObjectProtocol?

    private init() {
        let panel = BernMacProgressiveTooltipPanel(
            contentRect: NSRect(x: 0, y: 0, width: 120, height: 28),
            styleMask: [.nonactivatingPanel, .borderless],
            backing: .buffered,
            defer: true
        )
        panel.isFloatingPanel = true
        panel.becomesKeyOnlyIfNeeded = true
        panel.hidesOnDeactivate = true
        panel.ignoresMouseEvents = true
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.level = .statusBar
        panel.collectionBehavior = [.transient, .ignoresCycle, .fullScreenAuxiliary]
        panel.animationBehavior = .none

        let effect = NSVisualEffectView(frame: panel.contentRect(forFrameRect: panel.frame))
        effect.material = .toolTip
        effect.blendingMode = .behindWindow
        effect.state = .active
        effect.wantsLayer = true
        effect.layer?.cornerRadius = 7
        effect.layer?.masksToBounds = true
        effect.layer?.borderWidth = 0.5
        effect.layer?.borderColor = NSColor.separatorColor.cgColor

        let hostingController = NSHostingController(
            rootView: BernMacProgressiveTooltipContent(
                title: "",
                keys: "",
                detail: "",
                expanded: false
            )
        )
        hostingController.sizingOptions = []
        let hostingView = hostingController.view
        hostingView.translatesAutoresizingMaskIntoConstraints = true
        hostingView.frame = effect.bounds
        hostingView.autoresizingMask = [.width, .height]
        effect.addSubview(hostingView)
        panel.contentView = effect

        self.panel = panel
        self.effectView = effect
        self.hostingController = hostingController
    }

    func show(for view: BernMacProgressiveTooltipView) {
        guard view.tooltipEnabled, view.window != nil else { return }
        expandWork?.cancel()
        expandWork = nil
        owner = view

        let immediate = view.detailDelayMs <= 0 && !view.tooltipDetail.isEmpty
        expanded = immediate

        panel.appearance = view.window?.effectiveAppearance
        effectView.layer?.borderColor = NSColor.separatorColor.cgColor
        reposition(for: view)
        installDismissMonitors()
        panel.orderFront(nil)

        if !immediate && !view.tooltipDetail.isEmpty {
            let work = DispatchWorkItem { [weak self, weak view] in
                Task { @MainActor in
                    guard let self, let view, self.owner === view, view.tooltipEnabled, view.window != nil else { return }
                    guard !view.tooltipDetail.isEmpty else { return }
                    self.expanded = true
                    self.reposition(for: view)
                }
            }
            expandWork = work
            let delaySeconds = max(0.0, view.detailDelayMs) / 1000.0
            DispatchQueue.main.asyncAfter(deadline: .now() + delaySeconds, execute: work)
        }
    }

    func updateIfActive(for view: BernMacProgressiveTooltipView) {
        guard owner === view else { return }
        // A stationary pointer may gain or lose detail as content loads.
        // Reset the expansion timer only when the presentation changes.
        if hostingController.rootView.detail.isEmpty != view.tooltipDetail.isEmpty {
            show(for: view)
            return
        }
        panel.appearance = view.window?.effectiveAppearance
        reposition(for: view)
    }

    func hide(for view: BernMacProgressiveTooltipView?) {
        if let view, owner !== view {
            return
        }
        expandWork?.cancel()
        expandWork = nil
        removeDismissMonitors()
        owner = nil
        expanded = false
        panel.orderOut(nil)
    }

    private func installDismissMonitors() {
        if eventMonitor == nil {
            eventMonitor = NSEvent.addLocalMonitorForEvents(
                matching: [.leftMouseDown, .rightMouseDown, .otherMouseDown, .scrollWheel]
            ) { [weak self] event in
                Task { @MainActor in
                    self?.hide(for: nil)
                }
                return event
            }
        }
        if resignObserver == nil {
            resignObserver = NotificationCenter.default.addObserver(
                forName: NSWindow.didResignKeyNotification,
                object: nil,
                queue: .main
            ) { [weak self] _ in
                Task { @MainActor in
                    self?.hide(for: nil)
                }
            }
        }
    }

    private func removeDismissMonitors() {
        if let monitor = eventMonitor {
            NSEvent.removeMonitor(monitor)
            eventMonitor = nil
        }
        if let observer = resignObserver {
            NotificationCenter.default.removeObserver(observer)
            resignObserver = nil
        }
    }

    private func reposition(for view: BernMacProgressiveTooltipView) {
        guard let hostWindow = view.window else { return }
        let visible = (hostWindow.screen ?? NSScreen.main)?.visibleFrame
            ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let margin: CGFloat = 8
        let gap: CGFloat = 6
        let horizontalPadding: CGFloat = 9
        let maxBubbleWidth = min(280 + horizontalPadding * 2, max(120, visible.width - margin * 2))

        hostingController.rootView = BernMacProgressiveTooltipContent(
            title: view.tooltipTitle,
            keys: view.tooltipKeys,
            detail: view.tooltipDetail,
            expanded: expanded
        )
        let firstFit = hostingController.sizeThatFits(
            in: CGSize(width: maxBubbleWidth, height: .greatestFiniteMagnitude)
        )
        let resolvedWidth = max(1, ceil(firstFit.width))
        let exactFit = hostingController.sizeThatFits(
            in: CGSize(width: resolvedWidth, height: .greatestFiniteMagnitude)
        )
        let size = NSSize(
            width: max(resolvedWidth, ceil(exactFit.width)),
            height: max(1, ceil(exactFit.height))
        )

        let rectInWindow = view.convert(view.bounds, to: nil)
        let anchorScreen = hostWindow.convertToScreen(rectInWindow)

        var x = anchorScreen.midX - size.width / 2
        x = min(max(x, visible.minX + margin), max(visible.minX + margin, visible.maxX - size.width - margin))

        let aboveY = anchorScreen.maxY + gap
        let belowY = anchorScreen.minY - gap - size.height
        let fitsAbove = aboveY + size.height <= visible.maxY - margin
        let fitsBelow = belowY >= visible.minY + margin

        let preferAbove = view.tooltipPlacement == "above"
        var y: CGFloat
        if preferAbove {
            y = fitsAbove || !fitsBelow ? aboveY : belowY
        } else {
            y = fitsBelow || !fitsAbove ? belowY : aboveY
        }
        y = min(max(y, visible.minY + margin), max(visible.minY + margin, visible.maxY - size.height - margin))

        panel.setFrame(NSRect(x: floor(x), y: floor(y), width: size.width, height: size.height), display: false)
        effectView.frame = NSRect(origin: .zero, size: size)
        hostingController.view.frame = effectView.bounds
        hostingController.view.needsLayout = true
        hostingController.view.layoutSubtreeIfNeeded()
        panel.displayIfNeeded()
    }
}

// SwiftUI may offset content outside an intermediate AppKit view's bounds.
// Its tracking areas then miss the control even though SwiftUI hit-tests it.
// Let the control report hover and use the transparent view only as an anchor.
private struct BernMacProgressiveTooltip: ViewModifier {
    let title: String
    let keys: String
    let detail: String
    let placement: String?
    let detailDelayMs: Double
    var enabled: Bool = true
    @State private var hovered = false

    func body(content: Content) -> some View {
        content
            .onHover { hovered = $0 }
            .overlay {
                BernMacProgressiveTooltipOverlay(
                    title: title, keys: keys, detail: detail,
                    placement: placement, detailDelayMs: detailDelayMs,
                    hovered: hovered, enabled: enabled
                )
                .allowsHitTesting(false)
            }
    }
}

private struct BernMacProgressiveTooltipOverlay: NSViewRepresentable {
    let title: String
    let keys: String
    let detail: String
    let placement: String?
    let detailDelayMs: Double
    let hovered: Bool
    var enabled: Bool = true

    func makeNSView(context: Context) -> BernMacProgressiveTooltipView {
        BernMacProgressiveTooltipView()
    }

    func updateNSView(_ nsView: BernMacProgressiveTooltipView, context: Context) {
        nsView.setEnabled(enabled)
        guard enabled && (!title.isEmpty || !keys.isEmpty) else {
            nsView.setHovered(false)
            return
        }
        nsView.update(title: title, keys: keys, detail: detail, placement: placement, detailDelayMs: detailDelayMs)
        nsView.setHovered(hovered)
    }

    func sizeThatFits(_ proposal: ProposedViewSize, nsView: BernMacProgressiveTooltipView, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: .zero)
    }
}

@MainActor
private final class BernMacProgressiveTooltipView: NSView {
    var tooltipTitle = ""
    var tooltipKeys = ""
    var tooltipDetail = ""
    var tooltipPlacement: String?
    var detailDelayMs: Double = 500
    var tooltipEnabled = true
    private var hovered = false

    override func hitTest(_ point: NSPoint) -> NSView? {
        nil
    }

    override func viewWillMove(toWindow newWindow: NSWindow?) {
        if window != nil && newWindow !== window { setHovered(false) }
        super.viewWillMove(toWindow: newWindow)
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        if hovered { beginHover() }
    }

    func update(title: String, keys: String, detail: String, placement: String?, detailDelayMs: Double) {
        guard tooltipTitle != title
            || tooltipKeys != keys
            || tooltipDetail != detail
            || tooltipPlacement != placement
            || self.detailDelayMs != detailDelayMs
        else { return }
        tooltipTitle = title
        tooltipKeys = keys
        tooltipDetail = detail
        tooltipPlacement = placement
        self.detailDelayMs = detailDelayMs
        BernMacProgressiveTooltipController.updateIfActive(for: self)
    }

    func setEnabled(_ value: Bool) {
        guard tooltipEnabled != value else { return }
        tooltipEnabled = value
        if !value {
            stopWaitingForKeyWindow()
            BernMacProgressiveTooltipController.hideIfActive(for: self)
        }
    }

    func setHovered(_ value: Bool) {
        guard hovered != value else { return }
        hovered = value
        if value {
            beginHover()
        } else {
            stopWaitingForKeyWindow()
            BernMacProgressiveTooltipController.hideIfActive(for: self)
        }
    }

    // Hover can precede attachment or activation. Only wait for the first
    // presentation, so dismissal never reopens the panel on a focus change.
    private func beginHover() {
        guard tooltipEnabled, let window else { return }
        if window.isKeyWindow {
            BernMacProgressiveTooltipController.shared.show(for: self)
        } else {
            NotificationCenter.default.addObserver(
                self, selector: #selector(windowBecameKey),
                name: NSWindow.didBecomeKeyNotification, object: window
            )
        }
    }

    private func stopWaitingForKeyWindow() {
        NotificationCenter.default.removeObserver(self, name: NSWindow.didBecomeKeyNotification, object: window)
    }

    @objc private func windowBecameKey(_ notification: Notification) {
        stopWaitingForKeyWindow()
        guard tooltipEnabled, hovered, let window, window.isKeyWindow,
              bounds.contains(convert(window.mouseLocationOutsideOfEventStream, from: nil)) else { return }
        if let event = NSApp.currentEvent, [.leftMouseDown, .rightMouseDown, .otherMouseDown].contains(event.type) {
            return
        }
        BernMacProgressiveTooltipController.shared.show(for: self)
    }
}

private let bernMacProgressiveTooltips =
    Bundle.main.object(forInfoDictionaryKey: "BernProgressiveTooltips") as? Bool ?? false
#endif

#if os(iOS)
@MainActor
func bernHideActiveIOSTooltip() {
    BernIOSTooltipRegistry.shared.hideAll(animated: false)
}

private struct BernIOSTooltipAnchorView: UIViewRepresentable {
    let title: String
    let keys: String
    let detail: String
    let placement: String?

    func makeUIView(context: Context) -> BernIOSTooltipAnchor {
        let view = BernIOSTooltipAnchor()
        view.update(title: title, keys: keys, detail: detail, placement: placement)
        return view
    }

    func updateUIView(_ uiView: BernIOSTooltipAnchor, context: Context) {
        uiView.update(title: title, keys: keys, detail: detail, placement: placement)
    }

    static func dismantleUIView(_ uiView: BernIOSTooltipAnchor, coordinator: ()) {
        uiView.teardown()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: BernIOSTooltipAnchor, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: .zero)
    }
}

private final class BernIOSTooltipAnchor: UIView {
    var tooltipTitle = ""
    var tooltipKeys = ""
    var tooltipDetail = ""
    var tooltipPlacement: String?
    private weak var registeredWindow: UIWindow?

    var hasTooltipContent: Bool {
        !tooltipTitle.isEmpty || !tooltipKeys.isEmpty || !tooltipDetail.isEmpty
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        isOpaque = false
        isAccessibilityElement = false
    }

    required init?(coder: NSCoder) { nil }

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        nil
    }

    override func willMove(toWindow newWindow: UIWindow?) {
        if let previous = registeredWindow, newWindow !== previous {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregister(self, from: previous)
        }
        super.willMove(toWindow: newWindow)
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        syncRegistration()
    }

    func update(title: String, keys: String, detail: String, placement: String?) {
        let changed = tooltipTitle != title
            || tooltipKeys != keys
            || tooltipDetail != detail
            || tooltipPlacement != placement
        tooltipTitle = title
        tooltipKeys = keys
        tooltipDetail = detail
        tooltipPlacement = placement
        syncRegistration()
        if changed {
            BernIOSTooltipRegistry.shared.anchorDidUpdate(self)
        }
    }

    func teardown() {
        if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregister(self, from: previous)
        }
    }

    private func syncRegistration() {
        if let window, hasTooltipContent {
            if registeredWindow !== window {
                if let previous = registeredWindow {
                    BernIOSTooltipRegistry.shared.unregister(self, from: previous)
                }
                registeredWindow = window
                BernIOSTooltipRegistry.shared.register(self, in: window)
            }
        } else if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregister(self, from: previous)
        }
    }
}

private final class BernIOSTooltipLongPressRecognizer: UILongPressGestureRecognizer {
    private(set) weak var trackedTouch: UITouch?
    private(set) weak var initialView: UIView?

    override init(target: Any?, action: Selector?) {
        super.init(target: target, action: action)
        minimumPressDuration = 0.45
        allowableMovement = 10.0
        numberOfTouchesRequired = 1
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        cancelsTouchesInView = true
        allowedTouchTypes = [
            NSNumber(value: UITouch.TouchType.direct.rawValue),
            NSNumber(value: UITouch.TouchType.pencil.rawValue),
        ]
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        if trackedTouch == nil, let touch = touches.first {
            trackedTouch = touch
            // UIKit can clear touch.view when the long press cancels delivery.
            initialView = touch.view
        }
        super.touchesBegan(touches, with: event)
    }

    override func reset() {
        trackedTouch = nil
        initialView = nil
        super.reset()
    }
}

/// Passive touch watcher attached while a tooltip bubble lingers after finger lift.
/// Immediately dismisses the bubble on the next touch anywhere without delaying or
/// swallowing that touch.
private final class BernIOSTooltipDismissRecognizer: UIGestureRecognizer, UIGestureRecognizerDelegate {
    var onTouchBegan: (@MainActor () -> Void)?

    init() {
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        onTouchBegan?()
        state = .failed
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        true
    }
}

private final class BernIOSTooltipBubbleView: UIView {
    private let effectView: UIVisualEffectView
    private let contentStack: UIStackView
    private let headerStack: UIStackView
    private let titleLabel: UILabel
    private let keycapContainer: UIView
    private let keycapLabel: UILabel
    private let detailLabel: UILabel

    private static let horizontalPadding: CGFloat = 12
    private static let verticalPadding: CGFloat = 9
    private static let headerSpacing: CGFloat = 6
    private static let keycapHorizontalPadding: CGFloat = 5
    private static let keycapVerticalPadding: CGFloat = 2

    override init(frame: CGRect) {
        let effect = UIVisualEffectView(effect: UIBlurEffect(style: .systemChromeMaterial))
        effect.translatesAutoresizingMaskIntoConstraints = false
        effect.layer.cornerRadius = 12
        effect.layer.cornerCurve = .continuous
        effect.layer.borderWidth = 0.5
        effect.clipsToBounds = true
        effect.isUserInteractionEnabled = false

        let title = UILabel()
        title.font = .systemFont(ofSize: 13.5, weight: .semibold)
        title.textColor = .label
        title.numberOfLines = 0
        title.lineBreakMode = .byWordWrapping
        title.setContentCompressionResistancePriority(.defaultHigh, for: .horizontal)

        let keycapText = UILabel()
        keycapText.font = .monospacedSystemFont(ofSize: 11.5, weight: .medium)
        keycapText.textColor = .secondaryLabel
        keycapText.numberOfLines = 1
        keycapText.translatesAutoresizingMaskIntoConstraints = false
        keycapText.setContentHuggingPriority(.required, for: .horizontal)
        keycapText.setContentCompressionResistancePriority(.required, for: .horizontal)

        let keycap = UIView()
        keycap.translatesAutoresizingMaskIntoConstraints = false
        keycap.layer.cornerRadius = 5
        keycap.layer.cornerCurve = .continuous
        keycap.layer.borderWidth = 0.5
        keycap.isUserInteractionEnabled = false
        keycap.setContentHuggingPriority(.required, for: .horizontal)
        keycap.setContentCompressionResistancePriority(.required, for: .horizontal)
        keycap.addSubview(keycapText)

        let header = UIStackView(arrangedSubviews: [title, keycap])
        header.axis = .horizontal
        header.alignment = .center
        header.spacing = Self.headerSpacing
        header.isUserInteractionEnabled = false

        let detail = UILabel()
        detail.font = .systemFont(ofSize: 12.5, weight: .regular)
        detail.textColor = .secondaryLabel
        detail.numberOfLines = 0
        detail.lineBreakMode = .byWordWrapping

        let stack = UIStackView(arrangedSubviews: [header, detail])
        stack.axis = .vertical
        stack.alignment = .leading
        stack.spacing = 4
        stack.translatesAutoresizingMaskIntoConstraints = false
        stack.isUserInteractionEnabled = false

        self.effectView = effect
        self.contentStack = stack
        self.headerStack = header
        self.titleLabel = title
        self.keycapContainer = keycap
        self.keycapLabel = keycapText
        self.detailLabel = detail

        super.init(frame: frame)

        isUserInteractionEnabled = false
        isAccessibilityElement = false
        backgroundColor = .clear
        layer.shadowColor = UIColor.black.cgColor
        layer.shadowRadius = 14
        layer.shadowOffset = CGSize(width: 0, height: 6)

        addSubview(effect)
        effect.contentView.addSubview(stack)

        NSLayoutConstraint.activate([
            effect.topAnchor.constraint(equalTo: topAnchor),
            effect.leadingAnchor.constraint(equalTo: leadingAnchor),
            effect.trailingAnchor.constraint(equalTo: trailingAnchor),
            effect.bottomAnchor.constraint(equalTo: bottomAnchor),

            keycapText.topAnchor.constraint(equalTo: keycap.topAnchor, constant: Self.keycapVerticalPadding),
            keycapText.bottomAnchor.constraint(equalTo: keycap.bottomAnchor, constant: -Self.keycapVerticalPadding),
            keycapText.leadingAnchor.constraint(equalTo: keycap.leadingAnchor, constant: Self.keycapHorizontalPadding),
            keycapText.trailingAnchor.constraint(equalTo: keycap.trailingAnchor, constant: -Self.keycapHorizontalPadding),

            stack.topAnchor.constraint(equalTo: effect.contentView.topAnchor, constant: Self.verticalPadding),
            stack.bottomAnchor.constraint(equalTo: effect.contentView.bottomAnchor, constant: -Self.verticalPadding),
            stack.leadingAnchor.constraint(equalTo: effect.contentView.leadingAnchor, constant: Self.horizontalPadding),
            stack.trailingAnchor.constraint(equalTo: effect.contentView.trailingAnchor, constant: -Self.horizontalPadding),
        ])

        if #available(iOS 17.0, *) {
            registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: BernIOSTooltipBubbleView, _) in
                self.applyAppearance()
            }
        }
        applyAppearance()
    }

    required init?(coder: NSCoder) { nil }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        applyAppearance()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        applyAppearance()
        layer.shadowPath = UIBezierPath(roundedRect: bounds, cornerRadius: 12).cgPath
    }

    func configure(title: String, keys: String, detail: String, userInterfaceStyle: UIUserInterfaceStyle) {
        overrideUserInterfaceStyle = userInterfaceStyle
        titleLabel.text = title
        titleLabel.isHidden = title.isEmpty
        keycapLabel.text = keys
        keycapContainer.isHidden = keys.isEmpty
        headerStack.isHidden = title.isEmpty && keys.isEmpty
        detailLabel.text = detail
        detailLabel.isHidden = detail.isEmpty
        applyAppearance()
    }

    func preferredSize(maxWidth: CGFloat) -> CGSize {
        let clampedMaxWidth = max(120, maxWidth)
        let maxContentWidth = max(40, clampedMaxWidth - Self.horizontalPadding * 2)
        let unconstrained = CGSize(width: CGFloat.greatestFiniteMagnitude, height: CGFloat.greatestFiniteMagnitude)

        let titleNatural = titleLabel.isHidden ? 0 : ceil(titleLabel.sizeThatFits(unconstrained).width)
        let keycapNatural: CGFloat = keycapContainer.isHidden
            ? 0
            : ceil(keycapLabel.sizeThatFits(unconstrained).width) + Self.keycapHorizontalPadding * 2
        let headerNatural: CGFloat = {
            if !titleLabel.isHidden && !keycapContainer.isHidden {
                return titleNatural + Self.headerSpacing + keycapNatural
            }
            return titleNatural + keycapNatural
        }()
        let detailNatural = detailLabel.isHidden ? 0 : ceil(detailLabel.sizeThatFits(unconstrained).width)

        let desiredContentWidth = min(maxContentWidth, max(headerNatural, detailNatural))
        let targetWidth = max(44, ceil(desiredContentWidth + Self.horizontalPadding * 2))

        if !titleLabel.isHidden {
            let keycapReservation = keycapContainer.isHidden ? 0 : (keycapNatural + Self.headerSpacing)
            titleLabel.preferredMaxLayoutWidth = max(40, desiredContentWidth - keycapReservation)
        }
        if !detailLabel.isHidden {
            detailLabel.preferredMaxLayoutWidth = max(40, desiredContentWidth)
        }

        let measured = systemLayoutSizeFitting(
            CGSize(width: targetWidth, height: UIView.layoutFittingCompressedSize.height),
            withHorizontalFittingPriority: .required,
            verticalFittingPriority: .fittingSizeLevel
        )
        return CGSize(width: max(targetWidth, ceil(measured.width)), height: max(28, ceil(measured.height)))
    }

    private func applyAppearance() {
        let traits = traitCollection
        let isDark = traits.userInterfaceStyle == .dark
        effectView.layer.borderColor = UIColor.separator
            .resolvedColor(with: traits)
            .withAlphaComponent(isDark ? 0.55 : 0.4)
            .cgColor
        keycapContainer.backgroundColor = UIColor.label
            .resolvedColor(with: traits)
            .withAlphaComponent(isDark ? 0.14 : 0.08)
        keycapContainer.layer.borderColor = UIColor.label
            .resolvedColor(with: traits)
            .withAlphaComponent(isDark ? 0.22 : 0.14)
            .cgColor
        layer.shadowOpacity = isDark ? 0.36 : 0.16
    }
}

/// Computes the clamped window-coordinate frame for an iOS long-press tooltip bubble.
/// Prefers placing the bubble above the anchor (clear of the user's finger) unless
/// `placement == "below"`, falling back to the opposite edge when constrained by safe area.
func bernIOSTooltipBubbleFrame(
    anchorRect: CGRect,
    bubbleSize: CGSize,
    safeBounds: CGRect,
    placement: String?,
    margin: CGFloat = 10,
    gap: CGFloat = 10
) -> CGRect {
    let available = safeBounds.insetBy(dx: margin, dy: margin)
    let minX = available.minX
    let maxX = max(minX, available.maxX - bubbleSize.width)
    let centeredX = anchorRect.midX - bubbleSize.width / 2
    let x = min(max(centeredX, minX), maxX)

    let aboveY = anchorRect.minY - gap - bubbleSize.height
    let belowY = anchorRect.maxY + gap
    let fitsAbove = aboveY >= available.minY
    let fitsBelow = belowY + bubbleSize.height <= available.maxY

    let preferredY: CGFloat
    if placement == "below" {
        preferredY = (fitsBelow || !fitsAbove) ? belowY : aboveY
    } else {
        preferredY = (fitsAbove || !fitsBelow) ? aboveY : belowY
    }

    let minY = available.minY
    let maxY = max(minY, available.maxY - bubbleSize.height)
    let y = min(max(preferredY, minY), maxY)
    return CGRect(x: floor(x), y: floor(y), width: bubbleSize.width, height: bubbleSize.height)
}

@MainActor
private final class BernIOSTooltipRegistry {
    static let shared = BernIOSTooltipRegistry()

    private let hosts = NSMapTable<UIWindow, BernIOSTooltipWindowHost>.weakToStrongObjects()
    private let repeatHosts = NSMapTable<UIWindow, BernIOSRepeatWindowHost>.weakToStrongObjects()
    private let contextMenuAnchors = NSMapTable<UIWindow, NSHashTable<BernIOSContextMenuAnchor>>.weakToStrongObjects()

    private init() {}

    func register(_ anchor: BernIOSTooltipAnchor, in window: UIWindow) {
        let host: BernIOSTooltipWindowHost
        if let existing = hosts.object(forKey: window) {
            host = existing
        } else {
            let created = BernIOSTooltipWindowHost(window: window)
            hosts.setObject(created, forKey: window)
            host = created
        }
        host.register(anchor)
    }

    func unregister(_ anchor: BernIOSTooltipAnchor, from window: UIWindow) {
        guard let host = hosts.object(forKey: window) else { return }
        host.unregister(anchor)
        if host.isEmpty {
            host.teardown()
            hosts.removeObject(forKey: window)
        }
    }

    func anchorDidUpdate(_ anchor: BernIOSTooltipAnchor) {
        guard let window = anchor.window, let host = hosts.object(forKey: window) else { return }
        host.anchorDidUpdate(anchor)
    }

    func registerRepeat(_ anchor: BernIOSRepeatAnchor, in window: UIWindow) {
        let host: BernIOSRepeatWindowHost
        if let existing = repeatHosts.object(forKey: window) {
            host = existing
        } else {
            let created = BernIOSRepeatWindowHost(window: window)
            repeatHosts.setObject(created, forKey: window)
            host = created
        }
        host.register(anchor)
    }

    func unregisterRepeat(_ anchor: BernIOSRepeatAnchor, from window: UIWindow) {
        guard let host = repeatHosts.object(forKey: window) else { return }
        host.unregister(anchor)
        if host.isEmpty {
            host.teardown()
            repeatHosts.removeObject(forKey: window)
        }
    }

    func repeatAnchorDidUpdate(_ anchor: BernIOSRepeatAnchor) {
        guard let window = anchor.window, let host = repeatHosts.object(forKey: window) else { return }
        host.anchorDidUpdate(anchor)
    }

    func isRepeatSuppressed(at point: CGPoint, hitView: UIView, in window: UIWindow) -> Bool {
        guard let host = repeatHosts.object(forKey: window) else { return false }
        return host.isSuppressed(at: point, hitView: hitView, in: window)
    }

    func registerContextMenu(_ anchor: BernIOSContextMenuAnchor, in window: UIWindow) {
        let table: NSHashTable<BernIOSContextMenuAnchor>
        if let existing = contextMenuAnchors.object(forKey: window) {
            table = existing
        } else {
            let created = NSHashTable<BernIOSContextMenuAnchor>.weakObjects()
            contextMenuAnchors.setObject(created, forKey: window)
            table = created
        }
        table.add(anchor)
    }

    func unregisterContextMenu(_ anchor: BernIOSContextMenuAnchor, from window: UIWindow) {
        guard let table = contextMenuAnchors.object(forKey: window) else { return }
        table.remove(anchor)
        if table.allObjects.isEmpty {
            contextMenuAnchors.removeObject(forKey: window)
        }
    }

    func isContextMenuSuppressed(at point: CGPoint, hitView: UIView, in window: UIWindow) -> Bool {
        guard let table = contextMenuAnchors.object(forKey: window) else { return false }
        for anchor in table.allObjects {
            guard anchor.window === window,
                  let visibleRect = BernIOSTooltipWindowHost.visibleFrameInWindow(for: anchor),
                  visibleRect.contains(point),
                  BernIOSTooltipWindowHost.isAnchor(anchor, frame: visibleRect, reachableThrough: hitView, in: window) else {
                continue
            }
            return true
        }
        return false
    }

    func hideAll(animated: Bool) {
        let enumerator = hosts.objectEnumerator()
        while let host = enumerator?.nextObject() as? BernIOSTooltipWindowHost {
            host.hide(animated: animated)
        }
    }
}

private struct BernIOSContextMenuAnchorView: UIViewRepresentable {
    func makeUIView(context: Context) -> BernIOSContextMenuAnchor {
        BernIOSContextMenuAnchor()
    }

    func updateUIView(_ uiView: BernIOSContextMenuAnchor, context: Context) {
        uiView.syncRegistration()
    }

    static func dismantleUIView(_ uiView: BernIOSContextMenuAnchor, coordinator: ()) {
        uiView.teardown()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: BernIOSContextMenuAnchor, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: .zero)
    }
}

private final class BernIOSContextMenuAnchor: UIView {
    private weak var registeredWindow: UIWindow?

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        isOpaque = false
        isAccessibilityElement = false
    }

    required init?(coder: NSCoder) { nil }

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        nil
    }

    override func willMove(toWindow newWindow: UIWindow?) {
        if let previous = registeredWindow, newWindow !== previous {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterContextMenu(self, from: previous)
        }
        super.willMove(toWindow: newWindow)
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        syncRegistration()
    }

    func teardown() {
        if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterContextMenu(self, from: previous)
        }
    }

    func syncRegistration() {
        if let window {
            if registeredWindow !== window {
                if let previous = registeredWindow {
                    BernIOSTooltipRegistry.shared.unregisterContextMenu(self, from: previous)
                }
                registeredWindow = window
                BernIOSTooltipRegistry.shared.registerContextMenu(self, in: window)
            }
        } else if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterContextMenu(self, from: previous)
        }
    }
}

private struct BernIOSRepeatAnchorView: UIViewRepresentable {
    let suppressing: Bool
    let repeatEnabled: Bool
    let controller: BernRepeatButtonController

    func makeUIView(context: Context) -> BernIOSRepeatAnchor {
        let view = BernIOSRepeatAnchor()
        view.update(suppressing: suppressing, repeatEnabled: repeatEnabled, controller: controller)
        return view
    }

    func updateUIView(_ uiView: BernIOSRepeatAnchor, context: Context) {
        uiView.update(suppressing: suppressing, repeatEnabled: repeatEnabled, controller: controller)
    }

    static func dismantleUIView(_ uiView: BernIOSRepeatAnchor, coordinator: ()) {
        uiView.teardown()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: BernIOSRepeatAnchor, context: Context) -> CGSize? {
        proposal.replacingUnspecifiedDimensions(by: .zero)
    }
}

private final class BernIOSRepeatAnchor: UIView {
    var isSuppressing = false
    var isRepeatEnabled = false
    weak var controller: BernRepeatButtonController?
    private weak var registeredWindow: UIWindow?

    private var needsRegistration: Bool {
        isSuppressing || isRepeatEnabled || (controller?.isCurrentlyPressing ?? false)
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        isUserInteractionEnabled = false
        backgroundColor = .clear
        isOpaque = false
        isAccessibilityElement = false
    }

    required init?(coder: NSCoder) { nil }

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        nil
    }

    override func willMove(toWindow newWindow: UIWindow?) {
        if let previous = registeredWindow, newWindow !== previous {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterRepeat(self, from: previous)
        }
        super.willMove(toWindow: newWindow)
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        syncRegistration()
    }

    func update(suppressing: Bool, repeatEnabled: Bool, controller: BernRepeatButtonController) {
        let changed = isSuppressing != suppressing
            || isRepeatEnabled != repeatEnabled
            || self.controller !== controller
        isSuppressing = suppressing
        isRepeatEnabled = repeatEnabled
        self.controller = controller
        syncRegistration()
        if changed {
            BernIOSTooltipRegistry.shared.repeatAnchorDidUpdate(self)
        }
    }

    func teardown() {
        if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterRepeat(self, from: previous)
        }
    }

    func syncRegistration() {
        if let window, needsRegistration {
            if registeredWindow !== window {
                if let previous = registeredWindow {
                    BernIOSTooltipRegistry.shared.unregisterRepeat(self, from: previous)
                }
                registeredWindow = window
                BernIOSTooltipRegistry.shared.registerRepeat(self, in: window)
            }
        } else if let previous = registeredWindow {
            registeredWindow = nil
            BernIOSTooltipRegistry.shared.unregisterRepeat(self, from: previous)
        }
    }
}

/// Passive touch observer for iOS repeat buttons. Never recognizes, delays,
/// or cancels touches so `UIScrollView` scrolling and native button pressing
/// stay completely untouched.
private final class BernIOSRepeatTouchRecognizer: UIGestureRecognizer, UIGestureRecognizerDelegate {
    weak var host: BernIOSRepeatWindowHost?

    init(host: BernIOSRepeatWindowHost) {
        self.host = host
        super.init(target: nil, action: nil)
        cancelsTouchesInView = false
        delaysTouchesBegan = false
        delaysTouchesEnded = false
        delegate = self
    }

    override func canPrevent(_ preventedGestureRecognizer: UIGestureRecognizer) -> Bool {
        false
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        host?.handleTouchesBegan(touches, event: event, recognizer: self)
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        host?.handleTouchesMoved(touches, event: event, recognizer: self)
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        host?.handleTouchesEnded(touches, event: event, cancelled: false, recognizer: self)
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        host?.handleTouchesEnded(touches, event: event, cancelled: true, recognizer: self)
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        true
    }
}

@MainActor
private final class BernIOSRepeatWindowHost {
    private struct WeakAnchor {
        weak var value: BernIOSRepeatAnchor?
    }

    private static let dragThresholdSquared: CGFloat = 100.0

    weak var window: UIWindow?
    private var anchors: [WeakAnchor] = []
    private lazy var touchRecognizer = BernIOSRepeatTouchRecognizer(host: self)
    private weak var trackedTouch: UITouch?
    private weak var trackedAnchor: BernIOSRepeatAnchor?
    private weak var trackedHitView: UIView?
    private var startPoint: CGPoint = .zero

    var isEmpty: Bool {
        anchors.allSatisfy { $0.value == nil }
    }

    init(window: UIWindow) {
        self.window = window
        window.addGestureRecognizer(touchRecognizer)
    }

    func register(_ anchor: BernIOSRepeatAnchor) {
        anchors.removeAll { $0.value == nil || $0.value === anchor }
        anchors.append(WeakAnchor(value: anchor))
    }

    func unregister(_ anchor: BernIOSRepeatAnchor) {
        anchors.removeAll { $0.value == nil || $0.value === anchor }
        if trackedAnchor === anchor {
            anchor.controller?.cancelPress()
            anchor.controller?.endPress()
            clearTrackedTouch()
        }
    }

    func anchorDidUpdate(_ anchor: BernIOSRepeatAnchor) {
        if trackedAnchor === anchor && !anchor.isRepeatEnabled {
            anchor.controller?.cancelPress()
        }
    }

    func teardown() {
        if let anchor = trackedAnchor {
            anchor.controller?.cancelPress()
            anchor.controller?.endPress()
        }
        clearTrackedTouch()
        touchRecognizer.view?.removeGestureRecognizer(touchRecognizer)
        anchors.removeAll()
    }

    func isSuppressed(at point: CGPoint, hitView: UIView, in window: UIWindow) -> Bool {
        anchors.removeAll { $0.value == nil }
        for entry in anchors {
            guard let anchor = entry.value,
                  anchor.window === window,
                  anchor.isSuppressing,
                  let visibleRect = BernIOSTooltipWindowHost.visibleFrameInWindow(for: anchor),
                  visibleRect.contains(point),
                  BernIOSTooltipWindowHost.isAnchor(anchor, frame: visibleRect, reachableThrough: hitView, in: window) else {
                continue
            }
            return true
        }
        return false
    }

    func handleTouchesBegan(_ touches: Set<UITouch>, event: UIEvent, recognizer: UIGestureRecognizer) {
        guard let window else {
            recognizer.state = .failed
            return
        }
        let activeCount = activeTouchCount(in: event)
        if trackedTouch != nil || activeCount > 1 {
            trackedAnchor?.controller?.cancelPress()
            return
        }
        guard let touch = touches.first,
              touch.type == .direct || touch.type == .pencil || touch.type == .indirectPointer else {
            recognizer.state = .failed
            return
        }
        let point = touch.location(in: window)
        guard let resolved = resolveActiveAnchor(at: point, in: window) else {
            recognizer.state = .failed
            return
        }
        trackedTouch = touch
        trackedAnchor = resolved.anchor
        trackedHitView = resolved.hitView
        startPoint = point
        bernHideActiveIOSTooltip()
        resolved.anchor.controller?.beginPress()
    }

    func handleTouchesMoved(_ touches: Set<UITouch>, event: UIEvent, recognizer: UIGestureRecognizer) {
        guard let window, let trackedTouch, let anchor = trackedAnchor else { return }
        if activeTouchCount(in: event) > 1 {
            anchor.controller?.cancelPress()
            return
        }
        guard touches.contains(trackedTouch) else { return }
        if !anchor.isRepeatEnabled {
            anchor.controller?.cancelPress()
            return
        }
        let point = trackedTouch.location(in: window)
        let dx = point.x - startPoint.x
        let dy = point.y - startPoint.y
        if dx * dx + dy * dy > Self.dragThresholdSquared {
            anchor.controller?.cancelPress()
            return
        }
        if let visibleRect = BernIOSTooltipWindowHost.visibleFrameInWindow(for: anchor) {
            if !visibleRect.contains(point) {
                anchor.controller?.cancelPress()
                return
            }
        } else {
            anchor.controller?.cancelPress()
            return
        }
        if let hitView = trackedHitView, BernIOSTooltipWindowHost.hasActiveScrollDrag(along: hitView) {
            anchor.controller?.cancelPress()
        }
    }

    func handleTouchesEnded(
        _ touches: Set<UITouch>,
        event: UIEvent,
        cancelled: Bool,
        recognizer: UIGestureRecognizer
    ) {
        if let trackedTouch,
           touches.contains(trackedTouch) || trackedTouch.phase == .ended || trackedTouch.phase == .cancelled {
            let anchor = trackedAnchor
            clearTrackedTouch()
            if cancelled {
                anchor?.controller?.cancelPress()
            }
            anchor?.controller?.endPress()
            anchor?.syncRegistration()
        }
        if activeTouchCount(in: event) == 0 {
            if let anchor = trackedAnchor {
                clearTrackedTouch()
                anchor.controller?.cancelPress()
                anchor.controller?.endPress()
                anchor.syncRegistration()
            }
            recognizer.state = .failed
        }
    }

    private func resolveActiveAnchor(
        at point: CGPoint,
        in window: UIWindow
    ) -> (anchor: BernIOSRepeatAnchor, hitView: UIView)? {
        guard !window.isHidden, window.alpha > 0.01 else { return nil }
        anchors.removeAll { $0.value == nil }
        guard !anchors.isEmpty else { return nil }
        guard let hitView = window.hitTest(point, with: nil) else { return nil }
        if BernIOSTooltipWindowHost.hasBlockingContextMenuInteraction(walkingUpFrom: hitView, stopAt: window) {
            return nil
        }
        if BernIOSTooltipWindowHost.hasActiveScrollDrag(along: hitView) {
            return nil
        }
        if BernIOSTooltipRegistry.shared.isContextMenuSuppressed(at: point, hitView: hitView, in: window) {
            return nil
        }
        var candidates: [(anchor: BernIOSRepeatAnchor, rect: CGRect)] = []
        for entry in anchors {
            guard let anchor = entry.value,
                  anchor.window === window,
                  anchor.isRepeatEnabled,
                  let visibleRect = BernIOSTooltipWindowHost.visibleFrameInWindow(for: anchor),
                  visibleRect.contains(point),
                  !BernIOSTooltipWindowHost.hasBlockingContextMenuInteraction(walkingUpFrom: anchor, stopAt: window),
                  BernIOSTooltipWindowHost.isAnchor(anchor, frame: visibleRect, reachableThrough: hitView, in: window) else {
                continue
            }
            candidates.append((anchor, visibleRect))
        }
        guard !candidates.isEmpty else { return nil }
        var best = candidates[0]
        for candidate in candidates.dropFirst() {
            if BernIOSTooltipWindowHost.isCandidate(
                candidate.anchor,
                rect: candidate.rect,
                preferredOver: best.anchor,
                bestRect: best.rect,
                in: window
            ) {
                best = candidate
            }
        }
        return (best.anchor, hitView)
    }

    private func activeTouchCount(in event: UIEvent) -> Int {
        guard let all = event.allTouches else { return 0 }
        return all.reduce(into: 0) { count, touch in
            if touch.phase != .ended && touch.phase != .cancelled {
                count += 1
            }
        }
    }

    private func clearTrackedTouch() {
        trackedTouch = nil
        trackedAnchor = nil
        trackedHitView = nil
    }
}

@MainActor
private final class BernIOSTooltipWindowHost: NSObject, UIGestureRecognizerDelegate {
    private struct WeakAnchor {
        weak var value: BernIOSTooltipAnchor?
    }

    private struct ResolvedTarget {
        let anchor: BernIOSTooltipAnchor
        let hitView: UIView
    }

    private static let autoDismissDelay: TimeInterval = 3.5
    private static let maxBubbleWidth: CGFloat = 272

    weak var window: UIWindow?
    private var anchors: [WeakAnchor] = []
    private lazy var longPressRecognizer: BernIOSTooltipLongPressRecognizer = {
        let recognizer = BernIOSTooltipLongPressRecognizer(
            target: self,
            action: #selector(handleLongPress(_:))
        )
        recognizer.delegate = self
        return recognizer
    }()
    private var dismissRecognizer: BernIOSTooltipDismissRecognizer?
    private var bubbleView: BernIOSTooltipBubbleView?
    private weak var activeAnchor: BernIOSTooltipAnchor?
    private weak var pendingAnchor: BernIOSTooltipAnchor?
    private weak var pendingHitView: UIView?
    private var autoDismissWork: DispatchWorkItem?
    private var lifecycleObservers: [NSObjectProtocol] = []
    private var boundsObservation: NSKeyValueObservation?

    var isEmpty: Bool {
        anchors.allSatisfy { $0.value == nil }
    }

    init(window: UIWindow) {
        self.window = window
        super.init()
        window.addGestureRecognizer(longPressRecognizer)
    }

    func register(_ anchor: BernIOSTooltipAnchor) {
        anchors.removeAll { $0.value == nil || $0.value === anchor }
        anchors.append(WeakAnchor(value: anchor))
    }

    func unregister(_ anchor: BernIOSTooltipAnchor) {
        anchors.removeAll { $0.value == nil || $0.value === anchor }
        if activeAnchor === anchor {
            hide(animated: false)
        }
        if pendingAnchor === anchor {
            pendingAnchor = nil
            pendingHitView = nil
        }
    }

    func anchorDidUpdate(_ anchor: BernIOSTooltipAnchor) {
        guard activeAnchor === anchor, let window else { return }
        if !anchor.hasTooltipContent || !BernTooltipSettings.shared.enabled {
            hide(animated: false)
            return
        }
        updateBubbleContentAndLayout(for: anchor, in: window)
    }

    func teardown() {
        hide(animated: false)
        longPressRecognizer.view?.removeGestureRecognizer(longPressRecognizer)
        anchors.removeAll()
        pendingAnchor = nil
        pendingHitView = nil
    }

    // MARK: - UIGestureRecognizerDelegate

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard gestureRecognizer === longPressRecognizer else { return true }
        guard BernTooltipSettings.shared.enabled else { return false }
        guard touch.type == .direct || touch.type == .pencil else { return false }
        guard let window else { return false }
        let point = touch.location(in: window)
        return resolveTarget(at: point, in: window) != nil
    }

    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        guard gestureRecognizer === longPressRecognizer else { return true }
        guard BernTooltipSettings.shared.enabled else { return false }
        guard gestureRecognizer.numberOfTouches == 1 else { return false }
        guard let window else { return false }
        let point = gestureRecognizer.location(in: window)
        guard let target = resolveTarget(at: point, in: window) else {
            pendingAnchor = nil
            pendingHitView = nil
            return false
        }
        pendingAnchor = target.anchor
        pendingHitView = target.hitView
        return true
    }

    func gestureRecognizer(
        _ gestureRecognizer: UIGestureRecognizer,
        shouldRecognizeSimultaneouslyWith otherGestureRecognizer: UIGestureRecognizer
    ) -> Bool {
        true
    }

    // MARK: - Gesture handling

    @objc private func handleLongPress(_ recognizer: BernIOSTooltipLongPressRecognizer) {
        switch recognizer.state {
        case .began:
            guard BernTooltipSettings.shared.enabled, let window else {
                pendingAnchor = nil
                pendingHitView = nil
                hide(animated: false)
                return
            }
            let point = recognizer.location(in: window)
            let resolved: ResolvedTarget? = {
                if let pendingAnchor, let pendingHitView,
                   pendingAnchor.window === window,
                   pendingAnchor.hasTooltipContent {
                    return ResolvedTarget(anchor: pendingAnchor, hitView: pendingHitView)
                }
                return resolveTarget(at: point, in: window)
            }()
            pendingAnchor = nil
            pendingHitView = nil
            guard let resolved else { return }

            cancelUnderlyingPress(from: recognizer.initialView ?? resolved.hitView, in: window)
            let feedback = UIImpactFeedbackGenerator(style: .light)
            feedback.prepare()
            feedback.impactOccurred()
            showBubble(for: resolved.anchor, in: window)

        case .ended, .cancelled, .failed:
            pendingAnchor = nil
            pendingHitView = nil
            if bubbleView != nil, activeAnchor != nil, let window {
                armPostReleaseDismiss(in: window)
            }

        default:
            break
        }
    }

    /// Cancels in-flight control / SwiftUI button press recognizers along the hit
    /// path once the long-press tooltip has recognized, so lifting the finger after
    /// reading the tooltip never triggers the underlying button action.
    private func cancelUnderlyingPress(from hitView: UIView, in window: UIWindow) {
        // SwiftUI can attach a button's transient press recognizer to the touch
        // without listing it in the hosting view's gestureRecognizers. A second
        // hit test can also land on a different view behind the button.
        let recognizers = longPressRecognizer.trackedTouch?.gestureRecognizers ?? []
        var current: UIView? = hitView
        while let view = current, view !== window {
            let hasContextMenu = view.interactions.contains(where: { $0 is UIContextMenuInteraction })
            if let control = view as? UIControl, !hasContextMenu {
                control.cancelTracking(with: nil)
            }
            // Never disturb gesture recognizers belonging to a non-root view
            // with a `UIContextMenuInteraction`. On a hosting controller's root
            // view, only cancel delegate-less touch recognizers (SwiftUI's
            // button/gesture driver) so the scene-wide context-menu bridge stays
            // intact.
            if !hasContextMenu || Self.isHostingRootView(view) {
                for recognizer in recognizers where recognizer.view === view && recognizer.isEnabled {
                    if hasContextMenu && recognizer.delegate != nil { continue }
                    let state = recognizer.state
                    if state == .began || state == .changed
                        || (state == .possible && recognizer.numberOfTouches > 0) {
                        recognizer.isEnabled = false
                        recognizer.isEnabled = true
                    }
                }
            }
            current = view.superview
        }
    }

    // MARK: - Presentation & dismissal

    private func showBubble(for anchor: BernIOSTooltipAnchor, in window: UIWindow) {
        hide(animated: false)
        activeAnchor = anchor

        let bubble = BernIOSTooltipBubbleView(frame: .zero)
        bubbleView = bubble
        window.addSubview(bubble)
        updateBubbleContentAndLayout(for: anchor, in: window)
        installLifecycleMonitors(in: window)

        if UIAccessibility.isReduceMotionEnabled {
            bubble.alpha = 0
            UIView.animate(withDuration: 0.12, delay: 0, options: [.curveEaseOut, .beginFromCurrentState]) {
                bubble.alpha = 1
            }
        } else {
            let anchorRect = Self.visibleFrameInWindow(for: anchor) ?? anchor.convert(anchor.bounds, to: window)
            let isAbove = bubble.frame.midY <= anchorRect.midY
            let offsetY: CGFloat = isAbove ? 4 : -4
            bubble.alpha = 0
            bubble.transform = CGAffineTransform(translationX: 0, y: offsetY).scaledBy(x: 0.94, y: 0.94)
            UIView.animate(
                withDuration: 0.18,
                delay: 0,
                usingSpringWithDamping: 0.88,
                initialSpringVelocity: 0.2,
                options: [.curveEaseOut, .beginFromCurrentState]
            ) {
                bubble.alpha = 1
                bubble.transform = .identity
            }
        }
    }

    private func updateBubbleContentAndLayout(for anchor: BernIOSTooltipAnchor, in window: UIWindow) {
        guard let bubble = bubbleView else { return }
        let style = Self.resolvedUserInterfaceStyle(for: anchor, in: window)
        bubble.configure(
            title: anchor.tooltipTitle,
            keys: anchor.tooltipKeys,
            detail: anchor.tooltipDetail,
            userInterfaceStyle: style
        )

        let safeBounds = window.bounds.inset(by: window.safeAreaInsets)
        let availableWidth = max(120, safeBounds.width - 20)
        let bubbleSize = bubble.preferredSize(maxWidth: min(Self.maxBubbleWidth, availableWidth))
        let anchorRect = Self.visibleFrameInWindow(for: anchor) ?? anchor.convert(anchor.bounds, to: window)
        let frame = bernIOSTooltipBubbleFrame(
            anchorRect: anchorRect,
            bubbleSize: bubbleSize,
            safeBounds: safeBounds,
            placement: anchor.tooltipPlacement
        )
        let savedTransform = bubble.transform
        bubble.transform = .identity
        bubble.frame = frame
        bubble.layoutIfNeeded()
        bubble.transform = savedTransform
    }

    private func armPostReleaseDismiss(in window: UIWindow) {
        if dismissRecognizer == nil {
            let watcher = BernIOSTooltipDismissRecognizer()
            watcher.onTouchBegan = { [weak self] in
                self?.hide(animated: true)
            }
            window.addGestureRecognizer(watcher)
            dismissRecognizer = watcher
        }
        autoDismissWork?.cancel()
        let work = DispatchWorkItem { [weak self] in
            Task { @MainActor in
                self?.hide(animated: true)
            }
        }
        autoDismissWork = work
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.autoDismissDelay, execute: work)
    }

    func hide(animated: Bool) {
        autoDismissWork?.cancel()
        autoDismissWork = nil
        if let watcher = dismissRecognizer {
            watcher.view?.removeGestureRecognizer(watcher)
            dismissRecognizer = nil
        }
        removeLifecycleMonitors()
        activeAnchor = nil

        guard let outgoing = bubbleView else { return }
        bubbleView = nil
        if animated {
            let reduceMotion = UIAccessibility.isReduceMotionEnabled
            UIView.animate(
                withDuration: 0.14,
                delay: 0,
                options: [.curveEaseIn, .beginFromCurrentState]
            ) {
                outgoing.alpha = 0
                if !reduceMotion {
                    outgoing.transform = CGAffineTransform(scaleX: 0.96, y: 0.96)
                }
            } completion: { _ in
                outgoing.removeFromSuperview()
            }
        } else {
            outgoing.removeFromSuperview()
        }
    }

    private func installLifecycleMonitors(in window: UIWindow) {
        removeLifecycleMonitors()
        let center = NotificationCenter.default
        let names: [Notification.Name] = [
            UIApplication.willResignActiveNotification,
            UIApplication.didEnterBackgroundNotification,
            UIDevice.orientationDidChangeNotification,
        ]
        lifecycleObservers = names.map { name in
            center.addObserver(forName: name, object: nil, queue: .main) { [weak self] _ in
                Task { @MainActor in
                    self?.hide(animated: false)
                }
            }
        }
        boundsObservation = window.observe(\.bounds, options: [.old, .new]) { [weak self] _, change in
            let oldSize = change.oldValue?.size
            let newSize = change.newValue?.size
            guard oldSize != newSize else { return }
            Task { @MainActor in
                self?.hide(animated: false)
            }
        }
    }

    private func removeLifecycleMonitors() {
        for observer in lifecycleObservers {
            NotificationCenter.default.removeObserver(observer)
        }
        lifecycleObservers.removeAll()
        boundsObservation?.invalidate()
        boundsObservation = nil
    }

    // MARK: - Hit-testing & occlusion resolution

    private func resolveTarget(at point: CGPoint, in window: UIWindow) -> ResolvedTarget? {
        guard !window.isHidden, window.alpha > 0.01 else { return nil }
        anchors.removeAll { $0.value == nil }
        guard !anchors.isEmpty else { return nil }

        guard let hitView = window.hitTest(point, with: nil) else { return nil }
        if Self.hasBlockingContextMenuInteraction(walkingUpFrom: hitView, stopAt: window) {
            return nil
        }
        if Self.hasActiveScrollDrag(along: hitView) {
            return nil
        }
        if BernIOSTooltipRegistry.shared.isContextMenuSuppressed(at: point, hitView: hitView, in: window) {
            return nil
        }
        if BernIOSTooltipRegistry.shared.isRepeatSuppressed(at: point, hitView: hitView, in: window) {
            return nil
        }

        var candidates: [(anchor: BernIOSTooltipAnchor, rect: CGRect)] = []
        for entry in anchors {
            guard let anchor = entry.value,
                  anchor.window === window,
                  anchor.hasTooltipContent,
                  let visibleRect = Self.visibleFrameInWindow(for: anchor),
                  visibleRect.contains(point),
                  !Self.hasBlockingContextMenuInteraction(walkingUpFrom: anchor, stopAt: window),
                  Self.isAnchor(anchor, frame: visibleRect, reachableThrough: hitView, in: window) else {
                continue
            }
            candidates.append((anchor, visibleRect))
        }
        guard !candidates.isEmpty else { return nil }

        var best = candidates[0]
        for candidate in candidates.dropFirst() {
            if Self.isCandidate(candidate.anchor, rect: candidate.rect, preferredOver: best.anchor, bestRect: best.rect, in: window) {
                best = candidate
            }
        }
        return ResolvedTarget(anchor: best.anchor, hitView: hitView)
    }

    /// Identifies a `UIViewController`'s root content view (such as a SwiftUI
    /// hosting view), where SwiftUI installs a single scene-wide
    /// `UIContextMenuInteraction` shared by every view in the hierarchy.
    /// SwiftUI can insert keyboard responders between the view and its
    /// controller. Check ownership against the first controller on the chain.
    private static func isHostingRootView(_ view: UIView) -> Bool {
        !(view is UIControl) && nearestViewController(of: view)?.viewIfLoaded === view
    }

    /// Yields to any non-hosting-root long-press `UIContextMenuInteraction`
    /// along the view chain (such as a native UIKit view with its own context
    /// menu), while skipping the hosting controller's scene-wide bridge (handled
    /// per-element via `BernIOSContextMenuAnchor`) and idle primary-action menu
    /// controls (`UIControl` with `showsMenuAsPrimaryAction == true`).
    fileprivate static func hasBlockingContextMenuInteraction(
        walkingUpFrom startView: UIView,
        stopAt window: UIWindow
    ) -> Bool {
        var current: UIView? = startView
        while let view = current {
            if view.interactions.contains(where: { $0 is UIContextMenuInteraction }),
               (view as? UIControl)?.showsMenuAsPrimaryAction != true,
               !isHostingRootView(view) {
                return true
            }
            if view === window { break }
            current = view.superview
        }
        return false
    }

    fileprivate static func hasActiveScrollDrag(along hitView: UIView) -> Bool {
        var current: UIView? = hitView
        while let view = current {
            if let scrollView = view as? UIScrollView {
                let state = scrollView.panGestureRecognizer.state
                if state == .began || state == .changed {
                    return true
                }
            }
            current = view.superview
        }
        return false
    }

    /// Computes the view's visible frame in window coordinates, intersecting every
    /// `clipsToBounds` ancestor and returning `nil` if any ancestor is hidden or faded out.
    fileprivate static func visibleFrameInWindow(for view: UIView) -> CGRect? {
        guard let window = view.window else { return nil }
        var rect = view.bounds
        guard rect.width > 0.5, rect.height > 0.5 else { return nil }
        var current: UIView? = view
        while let node = current {
            if node.isHidden || node.alpha <= 0.01 {
                return nil
            }
            if node.clipsToBounds {
                rect = rect.intersection(node.bounds)
                if rect.isNull || rect.isEmpty {
                    return nil
                }
            }
            guard let parent = node.superview else {
                return node === window ? rect : nil
            }
            rect = node.convert(rect, to: parent)
            if parent === window {
                if parent.isHidden || parent.alpha <= 0.01 { return nil }
                return rect.isEmpty ? nil : rect
            }
            current = parent
        }
        return nil
    }

    private static func topWindowBranch(of view: UIView, in window: UIWindow) -> UIView? {
        var current: UIView? = view
        while let node = current {
            if node.superview === window {
                return node
            }
            current = node.superview
        }
        return nil
    }

    private static func nearestViewController(of view: UIView) -> UIViewController? {
        var responder: UIResponder? = view
        while let current = responder {
            if let controller = current as? UIViewController {
                return controller
            }
            responder = current.next
        }
        return nil
    }

    /// Verifies that `anchor` is not occluded behind a modal sheet, popover, dimming
    /// scrim, navigation bar, overlay split pane, higher z-order overlay, or foreground
    /// container within the same view controller.
    fileprivate static func isAnchor(
        _ anchor: UIView,
        frame anchorFrame: CGRect,
        reachableThrough hitView: UIView,
        in window: UIWindow
    ) -> Bool {
        if hitView === window {
            guard let anchorBranch = topWindowBranch(of: anchor, in: window) else { return false }
            let topmostVisible = window.subviews.last { !$0.isHidden && $0.alpha > 0.01 }
            return anchorBranch === topmostVisible
        }

        guard let hitBranch = topWindowBranch(of: hitView, in: window),
              let anchorBranch = topWindowBranch(of: anchor, in: window),
              hitBranch === anchorBranch else {
            return false
        }

        if anchor.isDescendant(of: hitView) {
            return true
        }

        // Sibling UIKit control (e.g. UISwitch / UIButton / UITextField) over a
        // `.background` anchor inside the same hosting controller or navigation bar.
        guard let hitVC = nearestViewController(of: hitView),
              let anchorVC = nearestViewController(of: anchor),
              hitVC === anchorVC else {
            return false
        }

        // Reject if `hitView` sits on a strictly higher CoreAnimation z-order branch
        // than `anchor` (e.g. an in-scene floating panel or `.zIndex` overlay).
        if hasHigherZPosition(hitView, over: anchor, in: window) {
            return false
        }

        // Because `.background` anchors return `nil` from `hitTest` and SwiftUI
        // flattens container surfaces (such as a toolbar strip's `_UIGraphicsView`)
        // into sibling views under `_UIHostingView`, a touch on an unoccluded
        // control's icon or transparent padding lands on a sibling painted *behind*
        // `anchor`. Since `window.hitTest` walks strictly front-to-back, hitting a
        // view behind `anchor` proves no foreground sibling occluded it.
        if let visualOrder = compareVisualOrder(hitView, anchor, in: window), visualOrder < 0 {
            return true
        }

        // A genuine foreground control owning `.background(anchor)` stays bounded
        // within the anchor's control footprint (with small tolerance for system
        // control chrome), whereas an occluding sibling card/scrim/overlay extends
        // beyond the anchor's bounds.
        let hitFrame = hitView.convert(hitView.bounds, to: window)
        guard anchorFrame.insetBy(dx: -16, dy: -16).contains(hitFrame) else {
            return false
        }

        // Reject if hitView lies inside a foreground UIScrollView that does not host
        // `anchor` (except when the tooltip is attached directly to a UITextView itself).
        var current: UIView? = hitView
        while let node = current, node !== window {
            if let scrollView = node as? UIScrollView, !anchor.isDescendant(of: scrollView) {
                let scrollFrame = scrollView.convert(scrollView.bounds, to: window)
                if !anchorFrame.insetBy(dx: -8, dy: -8).contains(scrollFrame) {
                    return false
                }
            }
            current = node.superview
        }
        return true
    }

    private static func hasHigherZPosition(_ front: UIView, over back: UIView, in window: UIWindow) -> Bool {
        let frontChain = ancestorChain(of: front, upTo: window)
        let backChain = ancestorChain(of: back, upTo: window)
        guard !frontChain.isEmpty, !backChain.isEmpty, frontChain[0] === backChain[0] else {
            return false
        }
        var sharedIndex = 0
        let limit = min(frontChain.count, backChain.count)
        while sharedIndex + 1 < limit && frontChain[sharedIndex + 1] === backChain[sharedIndex + 1] {
            sharedIndex += 1
        }
        guard sharedIndex + 1 < frontChain.count, sharedIndex + 1 < backChain.count else {
            return false
        }
        let frontBranch = frontChain[sharedIndex + 1]
        let backBranch = backChain[sharedIndex + 1]
        return frontBranch.layer.zPosition > backBranch.layer.zPosition
    }

    fileprivate static func isCandidate(
        _ candidate: UIView,
        rect candidateRect: CGRect,
        preferredOver currentBest: UIView,
        bestRect: CGRect,
        in window: UIWindow
    ) -> Bool {
        let candidateArea = candidateRect.width * candidateRect.height
        let bestArea = bestRect.width * bestRect.height

        // Nested tooltip: prefer the inner child control over an enclosing container.
        let candidateInsideBest = bestRect.insetBy(dx: -1, dy: -1).contains(candidateRect)
            && candidateArea < bestArea * 0.95
        if candidateInsideBest {
            return true
        }
        let bestInsideCandidate = candidateRect.insetBy(dx: -1, dy: -1).contains(bestRect)
            && bestArea < candidateArea * 0.95
        if bestInsideCandidate {
            return false
        }

        // Overlapping controls (e.g. floating panel over primary content): prefer frontmost.
        if let order = compareVisualOrder(candidate, currentBest, in: window), order != 0 {
            return order > 0
        }
        return candidateArea < bestArea
    }

    /// Returns `> 0` when `lhs` paints in front of `rhs`, `< 0` when behind, `0` when equal.
    private static func compareVisualOrder(_ lhs: UIView, _ rhs: UIView, in window: UIWindow) -> Int? {
        guard lhs !== rhs else { return 0 }
        let lhsChain = ancestorChain(of: lhs, upTo: window)
        let rhsChain = ancestorChain(of: rhs, upTo: window)
        guard !lhsChain.isEmpty, !rhsChain.isEmpty, lhsChain[0] === rhsChain[0] else {
            return nil
        }

        var sharedIndex = 0
        let limit = min(lhsChain.count, rhsChain.count)
        while sharedIndex + 1 < limit && lhsChain[sharedIndex + 1] === rhsChain[sharedIndex + 1] {
            sharedIndex += 1
        }
        if sharedIndex + 1 == lhsChain.count {
            return -1
        }
        if sharedIndex + 1 == rhsChain.count {
            return 1
        }

        let parent = lhsChain[sharedIndex]
        let lhsBranch = lhsChain[sharedIndex + 1]
        let rhsBranch = rhsChain[sharedIndex + 1]
        if lhsBranch.layer.zPosition != rhsBranch.layer.zPosition {
            return lhsBranch.layer.zPosition > rhsBranch.layer.zPosition ? 1 : -1
        }
        if let lhsIdx = parent.subviews.firstIndex(of: lhsBranch),
           let rhsIdx = parent.subviews.firstIndex(of: rhsBranch) {
            return lhsIdx > rhsIdx ? 1 : -1
        }
        return 0
    }

    private static func ancestorChain(of view: UIView, upTo root: UIWindow) -> [UIView] {
        var chain: [UIView] = []
        var current: UIView? = view
        while let node = current {
            chain.append(node)
            if node === root { break }
            current = node.superview
        }
        return chain.reversed()
    }

    private static func resolvedUserInterfaceStyle(
        for anchor: BernIOSTooltipAnchor,
        in window: UIWindow
    ) -> UIUserInterfaceStyle {
        var current: UIView? = anchor
        while let node = current {
            if node.overrideUserInterfaceStyle != .unspecified {
                return node.overrideUserInterfaceStyle
            }
            if node === window { break }
            current = node.superview
        }
        return window.overrideUserInterfaceStyle
    }
}
private struct BernIOSTooltipModifier: ViewModifier {
    let title: String
    let keys: String
    let detail: String
    let placement: String?
    let shown: String
    @Environment(\.bernInert) private var inert

    func body(content: Content) -> some View {
        let hasContent = !title.isEmpty || !keys.isEmpty || !detail.isEmpty
        content
            .environment(\.bernHasTooltip, true)
            .background {
                if hasContent && !inert {
                    BernIOSTooltipAnchorView(
                        title: title,
                        keys: keys,
                        detail: detail,
                        placement: placement
                    )
                    .allowsHitTesting(false)
                }
            }
            .help(BernTooltipSettings.shared.enabled ? shown : "")
            .accessibilityHint(Text(verbatim: shown))
    }
}

extension View {
    @MainActor
    func bernIOSContextMenuRegion() -> some View {
        self.background {
            BernIOSContextMenuAnchorView()
                .allowsHitTesting(false)
        }
    }
}
#endif

private struct BernDefaultTooltipModifier: ViewModifier {
    let text: String
    @Environment(\.bernHasTooltip) private var hasTooltip
    #if os(iOS)
    @Environment(\.bernInert) private var inert
    #endif

    func body(content: Content) -> some View {
        #if os(macOS)
        let presentable = !hasTooltip && !text.isEmpty
        let active = BernTooltipSettings.shared.enabled && presentable
        if bernMacProgressiveTooltips {
            content
                .modifier(BernMacProgressiveTooltip(
                    title: presentable ? text : "",
                    keys: "",
                    detail: "",
                    placement: nil,
                    detailDelayMs: 500,
                    enabled: active
                ))
                .accessibilityHint(Text(verbatim: presentable ? text : ""))
        } else {
            content
                .overlay {
                    BernMacTooltipOverlay(text: active ? text : "")
                        .allowsHitTesting(false)
                }
                .accessibilityHint(Text(verbatim: presentable ? text : ""))
        }
        #elseif os(iOS)
        let presentable = !hasTooltip && !text.isEmpty
        content
            .background {
                if presentable && !inert {
                    BernIOSTooltipAnchorView(
                        title: text,
                        keys: "",
                        detail: "",
                        placement: nil
                    )
                    .allowsHitTesting(false)
                }
            }
            .help(BernTooltipSettings.shared.enabled && presentable ? text : "")
            .accessibilityHint(Text(verbatim: presentable ? text : ""))
        #else
        content
        #endif
    }
}

extension View {
    @MainActor
    @ViewBuilder
    func bernTooltip(
        _ text: String,
        keys: String? = nil,
        placement: String? = nil,
        detail: String? = nil,
        detailDelay: Double? = nil
    ) -> some View {
        #if os(macOS)
        let enabled = BernTooltipSettings.shared.enabled
        let formattedKeys: String = {
            guard let keys, !keys.isEmpty else { return "" }
            return BernShortcuts.display(keys)
        }()
        let shown: String = {
            guard !formattedKeys.isEmpty else { return text }
            return text.isEmpty ? formattedKeys : "\(text) (\(formattedKeys))"
        }()
        let trimmedDetail = detail?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let hint = [shown, trimmedDetail].filter { !$0.isEmpty }.joined(separator: "\n")
        if !trimmedDetail.isEmpty || bernMacProgressiveTooltips {
            self
                .environment(\.bernHasTooltip, true)
                .modifier(BernMacProgressiveTooltip(
                    title: text, keys: formattedKeys, detail: trimmedDetail,
                    placement: placement, detailDelayMs: detailDelay ?? 500,
                    enabled: enabled
                ))
                .accessibilityHint(Text(verbatim: hint))
        } else {
            self
                .environment(\.bernHasTooltip, true)
                .overlay {
                    BernMacTooltipOverlay(text: enabled ? shown : "")
                        .allowsHitTesting(false)
                }
                .accessibilityHint(Text(verbatim: shown))
        }
        #elseif os(iOS)
        let formattedKeys: String = {
            guard let keys, !keys.isEmpty else { return "" }
            return BernShortcuts.display(keys)
        }()
        let headline: String = {
            guard !formattedKeys.isEmpty else { return text }
            return text.isEmpty ? formattedKeys : "\(text) (\(formattedKeys))"
        }()
        let trimmedDetail = detail?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let shown: String = {
            if trimmedDetail.isEmpty { return headline }
            return headline.isEmpty ? trimmedDetail : "\(headline)\n\(trimmedDetail)"
        }()
        self.modifier(BernIOSTooltipModifier(
            title: text,
            keys: formattedKeys,
            detail: trimmedDetail,
            placement: placement,
            shown: shown
        ))
        #else
        self
        #endif
    }

    @MainActor
    func bernDefaultTooltip(_ text: String) -> some View {
        modifier(BernDefaultTooltipModifier(text: text))
    }
}

struct BernBanner<Actions: View>: View {
    let severity: String
    let title: String?
    let content: String
    let systemImage: String
    let dismissLabel: String?
    let dismissTarget: String?
    let onDismiss: (@MainActor @Sendable () -> Void)?
    @ViewBuilder var actions: () -> Actions

    private var tint: Color {
        switch severity {
        case "success": return BernColor.role("status.success").color
        case "warning": return BernColor.role("status.warning").color
        case "error": return BernColor.role("status.error").color
        default: return BernColor.role("accent").color
        }
    }

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            BernIcon(name: systemImage, size: 16)
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(tint)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                if let title, !title.isEmpty {
                    Text(verbatim: title)
                        .font(.headline)
                        .foregroundStyle(.primary)
                }
                Text(verbatim: content)
                    .font(.subheadline)
                    .foregroundStyle(title == nil ? .primary : .secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            HStack(spacing: 8) {
                actions()
            }
            if let onDismiss {
                let closeName = dismissLabel ?? "Dismiss"
                let closeButton = Button(action: onDismiss) {
                    Image(systemName: "xmark")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                        .frame(width: 24, height: 24)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(Text(verbatim: closeName))
                .bernTooltip(closeName)
                if let dismissTarget {
                    closeButton.bernControl(
                        dismissTarget,
                        role: "button",
                        label: closeName,
                        actions: BernControlActions(activate: onDismiss)
                    )
                } else {
                    closeButton
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .background(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .fill(tint.opacity(0.11))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 10, style: .continuous)
                .strokeBorder(tint.opacity(0.26), lineWidth: 1)
        )
    }
}

struct BernDisclosure<Content: View>: View {
    let label: String
    let systemImage: String?
    let externalExpanded: Binding<Bool>?
    let onToggle: (@MainActor @Sendable (Bool) -> Void)?
    let target: String
    @ViewBuilder var content: () -> Content
    @State private var localExpanded = false

    private var binding: Binding<Bool> {
        if let externalExpanded {
            return externalExpanded
        }
        return Binding(
            get: { localExpanded },
            set: { next in
                localExpanded = next
                onToggle?(next)
            }
        )
    }

    var body: some View {
        let isExpanded = binding
        #if os(tvOS) || os(watchOS)
        VStack(alignment: .leading, spacing: 8) {
            Button {
                isExpanded.wrappedValue.toggle()
            } label: {
                HStack(spacing: 8) {
                    Image(systemName: isExpanded.wrappedValue ? "chevron.down" : "chevron.right")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(.secondary)
                    if let systemImage {
                        BernIcon(name: systemImage)
                    }
                    Text(verbatim: label)
                    Spacer(minLength: 0)
                }
            }
            if isExpanded.wrappedValue {
                content()
                    .padding(.leading, 16)
            }
        }
        .bernControl(
            target,
            role: "disclosure",
            label: label,
            actions: BernControlActions(
                activate: { isExpanded.wrappedValue.toggle() },
                setBool: { isExpanded.wrappedValue = $0 },
                value: { isExpanded.wrappedValue ? "true" : "false" }
            )
        )
        #else
        DisclosureGroup(isExpanded: isExpanded) {
            VStack(alignment: .leading, spacing: 8) {
                content()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.top, 6)
        } label: {
            if let systemImage {
                BernIconLabel(title: label, icon: systemImage)
            } else {
                Text(verbatim: label)
            }
        }
        .bernControl(
            target,
            role: "disclosure",
            label: label,
            actions: BernControlActions(
                activate: { isExpanded.wrappedValue.toggle() },
                setBool: { isExpanded.wrappedValue = $0 },
                value: { isExpanded.wrappedValue ? "true" : "false" }
            )
        )
        #endif
    }
}

struct BernNumberInput: View {
    let value: Double
    let minimum: Double?
    let maximum: Double?
    let step: Double
    let precision: Int
    let label: String
    let labelHidden: Bool
    let enabled: Bool
    let commit: @MainActor @Sendable (Double) -> Void

    @State private var text: String = ""
    @FocusState private var focused: Bool

    private func clampAndRound(_ raw: Double) -> Double {
        guard raw.isFinite else { return value }
        var v = raw
        if let minimum { v = max(v, minimum) }
        if let maximum { v = min(v, maximum) }
        let factor = pow(10.0, Double(max(0, min(6, precision))))
        return (v * factor).rounded() / factor
    }

    private func formatted(_ raw: Double) -> String {
        let p = max(0, min(6, precision))
        if p == 0 {
            return String(Int64(raw.rounded()))
        }
        return String(format: "%.\(p)f", raw)
    }

    private func applyText() {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if let parsed = Double(trimmed), parsed.isFinite {
            let next = clampAndRound(parsed)
            text = formatted(next)
            commit(next)
        } else {
            text = formatted(value)
        }
    }

    private func bump(_ delta: Double) {
        let next = clampAndRound(value + delta)
        text = formatted(next)
        commit(next)
    }

    @ViewBuilder
    private var editor: some View {
        HStack(spacing: 6) {
            TextField(text: $text) { EmptyView() }
                .focused($focused)
                .multilineTextAlignment(.trailing)
                #if os(macOS) || os(iOS)
                .textFieldStyle(.roundedBorder)
                #endif
                #if os(iOS)
                .keyboardType(precision > 0 ? .decimalPad : .numbersAndPunctuation)
                #endif
                .frame(minWidth: 68, idealWidth: 88, maxWidth: 120)
                .onSubmit { applyText() }
                .onChange(of: focused) { if !focused { applyText() } }
                .onChange(of: value, initial: true) {
                    if !focused { text = formatted(value) }
                }
            #if os(tvOS)
            Button { bump(-step) } label: { Image(systemName: "minus") }
                .disabled(minimum.map { value <= $0 } ?? false)
            Button { bump(step) } label: { Image(systemName: "plus") }
                .disabled(maximum.map { value >= $0 } ?? false)
            #else
            Stepper(onIncrement: { bump(step) }, onDecrement: { bump(-step) }) { EmptyView() }
                .labelsHidden()
            #endif
        }
    }

    var body: some View {
        Group {
            if labelHidden {
                editor
                    .accessibilityLabel(Text(verbatim: label))
            } else {
                LabeledContent {
                    editor
                } label: {
                    Text(verbatim: label)
                }
            }
        }
        .disabled(!enabled)
    }
}

struct BernAlertActionSpec: Identifiable, Sendable {
    let id: String
    let target: String
    let label: String
    let role: String
    let enabled: Bool
    let action: @MainActor @Sendable () -> Void
}

struct BernAlertView: View {
    let title: String
    let message: String?
    let actions: [BernAlertActionSpec]
    let onDismiss: (@MainActor @Sendable () -> Void)?

    @State private var presented = false
    @State private var didAct = false

    private func swiftRole(_ role: String) -> ButtonRole? {
        switch role {
        case "cancel": return .cancel
        case "destructive": return .destructive
        default: return nil
        }
    }

    private func handleDismiss() {
        guard !didAct else { return }
        if let onDismiss {
            onDismiss()
        } else if let cancel = actions.first(where: { $0.role == "cancel" && $0.enabled }) {
            cancel.action()
        }
    }

    var body: some View {
        ZStack {
            Color.clear
                .frame(width: 0, height: 0)
                .accessibilityHidden(true)
            ForEach(actions) { item in
                Color.clear
                    .frame(width: 0, height: 0)
                    .accessibilityHidden(true)
                    .bernControl(
                        item.target,
                        role: "button",
                        label: item.label,
                        enabled: item.enabled,
                        actions: BernControlActions(activate: {
                            didAct = true
                            presented = false
                            item.action()
                        })
                    )
            }
        }
        .onAppear {
            didAct = false
            Task { @MainActor in
                presented = true
            }
        }
        .alert(
            title,
            isPresented: Binding(
                get: { presented },
                set: { next in
                    presented = next
                    if !next { handleDismiss() }
                }
            )
        ) {
            ForEach(actions) { item in
                Button(role: swiftRole(item.role)) {
                    didAct = true
                    item.action()
                } label: {
                    Text(verbatim: item.label)
                }
                .disabled(!item.enabled)
            }
        } message: {
            if let message, !message.isEmpty {
                Text(verbatim: message)
            }
        }
    }
}

struct BernComboBox<Value: Hashable>: View {
    @Binding var selection: Value
    let label: String
    let labelHidden: Bool
    let prompt: String
    let options: [(String, Value)]
    let capsule: Bool
    let height: CGFloat?

    @State private var open = false
    @State private var query = ""

    private var currentLabel: String {
        if let hit = options.first(where: { $0.1 == selection }) {
            return hit.0
        }
        return prompt.isEmpty ? label : prompt
    }

    private struct OptionID: Hashable {
        let value: Value
        let occurrence: Int
    }

    private struct IdentifiedOption: Identifiable {
        let id: OptionID
        let label: String
        let value: Value
    }

    private var identifiedOptions: [IdentifiedOption] {
        var counts: [Value: Int] = [:]
        counts.reserveCapacity(options.count)
        return options.map { option in
            let occurrence = counts[option.1, default: 0]
            counts[option.1] = occurrence + 1
            return IdentifiedOption(
                id: OptionID(value: option.1, occurrence: occurrence),
                label: option.0,
                value: option.1
            )
        }
    }

    private var filtered: [IdentifiedOption] {
        let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { return identifiedOptions }
        return identifiedOptions.filter { $0.label.localizedCaseInsensitiveContains(trimmed) }
    }

    private var trigger: some View {
        Button {
            query = ""
            open.toggle()
        } label: {
            HStack(spacing: 6) {
                Text(verbatim: currentLabel)
                    .lineLimit(1)
                    .foregroundStyle(
                        options.contains(where: { $0.1 == selection }) ? .primary : .secondary
                    )
                Spacer(minLength: 4)
                Image(systemName: "chevron.up.chevron.down")
                    .font(.system(size: 11, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            .frame(minWidth: 120)
        }
        .accessibilityLabel(Text(verbatim: label))
        .modifier(BernComboTriggerStyle(capsule: capsule, height: height))
        #if os(macOS) || os(iOS)
        .popover(isPresented: $open, arrowEdge: .bottom) {
            dropdownContent
                .frame(minWidth: 240, maxWidth: 320, minHeight: 160, maxHeight: 300)
        }
        #else
        .sheet(isPresented: $open) {
            dropdownContent
        }
        #endif
    }

    private var dropdownContent: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                Image(systemName: "magnifyingglass")
                    .foregroundStyle(.secondary)
                TextField(prompt.isEmpty ? label : prompt, text: $query)
                    #if os(macOS) || os(iOS)
                    .textFieldStyle(.plain)
                    #endif
                if !query.isEmpty {
                    Button { query = "" } label: {
                        Image(systemName: "xmark.circle.fill")
                            .foregroundStyle(.secondary)
                    }
                    .buttonStyle(.plain)
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .background(Color.primary.opacity(0.06), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
            Divider()
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 2) {
                    ForEach(filtered) { option in
                        let selected = option.value == selection
                        Button {
                            selection = option.value
                            query = ""
                            open = false
                        } label: {
                            HStack(spacing: 8) {
                                Text(verbatim: option.label)
                                    .foregroundStyle(.primary)
                                    .lineLimit(1)
                                Spacer(minLength: 8)
                                if selected {
                                    Image(systemName: "checkmark")
                                        .font(.system(size: 12, weight: .semibold))
                                        .foregroundStyle(BernColor.role("accent").color)
                                }
                            }
                            .padding(.horizontal, 8)
                            .padding(.vertical, 6)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(
                                selected ? Color.primary.opacity(0.08) : Color.clear,
                                in: RoundedRectangle(cornerRadius: 6, style: .continuous)
                            )
                            .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
        }
        .padding(10)
    }

    var body: some View {
        if labelHidden {
            trigger
        } else {
            LabeledContent {
                trigger
            } label: {
                Text(verbatim: label)
            }
        }
    }
}

private struct BernComboTriggerStyle: ViewModifier {
    let capsule: Bool
    let height: CGFloat?

    func body(content: Content) -> some View {
        if capsule {
            content.bernCapsuleControl(height: height ?? 32.0, prominent: false)
        } else {
            content.bernButtonLook(.secondary)
        }
    }
}

/// Visual text treatment (`"none"`, `"shadow"`, `"outline"`), adaptive to the
/// active color scheme so captions and lyrics stay legible over glass or art.
private struct BernTextEffectModifier: ViewModifier {
    let effect: String
    @Environment(\.colorScheme) private var colorScheme

    private var normalized: String {
        effect.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    }

    @ViewBuilder
    func body(content: Content) -> some View {
        switch normalized {
        case "shadow":
            let shadowColor = colorScheme == .dark
                ? Color.black.opacity(0.68)
                : Color.black.opacity(0.28)
            content
                .shadow(color: shadowColor, radius: 2.5, x: 0, y: 1)
        case "outline":
            let strokeColor = colorScheme == .dark
                ? Color.black.opacity(0.88)
                : Color.white.opacity(0.92)
            let stroke = strokeColor
                .mask(content)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            content
                .background {
                    ZStack {
                        stroke.offset(x: -1, y: 0)
                        stroke.offset(x: 1, y: 0)
                        stroke.offset(x: 0, y: -1)
                        stroke.offset(x: 0, y: 1)
                        stroke.offset(x: -1, y: -1)
                        stroke.offset(x: 1, y: -1)
                        stroke.offset(x: -1, y: 1)
                        stroke.offset(x: 1, y: 1)
                    }
                    .allowsHitTesting(false)
                    .accessibilityHidden(true)
                }
        default:
            content
        }
    }
}

extension View {
    @ViewBuilder
    func bernSelectable() -> some View {
        #if os(macOS) || os(iOS)
        self.textSelection(.enabled)
        #else
        self
        #endif
    }

    func bernTextEffect(_ effect: String) -> some View {
        modifier(BernTextEffectModifier(effect: effect))
    }
}

enum BernDateCodec {
    private static var calendar: Calendar {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone.current
        return cal
    }

    static func normalized(_ year: Int64, _ month: Int64, _ day: Int64) -> (Int64, Int64, Int64) {
        let y = year >= 1 && year <= 9999 ? year : 2026
        let m = min(max(month, 1), 12)
        let d = min(max(day, 1), 31)
        return (y, m, d)
    }

    static func date(year: Int64, month: Int64, day: Int64) -> Date {
        let (y, m, d) = normalized(year, month, day)
        var comps = DateComponents()
        comps.calendar = calendar
        comps.timeZone = calendar.timeZone
        comps.year = Int(y)
        comps.month = Int(m)
        comps.day = Int(d)
        comps.hour = 12
        return calendar.date(from: comps) ?? Date()
    }

    static func ymd(_ date: Date) -> (Int64, Int64, Int64) {
        let comps = calendar.dateComponents([.year, .month, .day], from: date)
        return (
            Int64(comps.year ?? 2026),
            Int64(comps.month ?? 1),
            Int64(comps.day ?? 1)
        )
    }

    static func formatISO(_ year: Int64, _ month: Int64, _ day: Int64) -> String {
        let (y, m, d) = normalized(year, month, day)
        return String(format: "%04lld-%02lld-%02lld", y, m, d)
    }

    static func parseISO(_ raw: String) -> (Int64, Int64, Int64)? {
        let parts = raw.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: "-")
        guard parts.count == 3,
              let y = Int64(parts[0]),
              let m = Int64(parts[1]),
              let d = Int64(parts[2]),
              y >= 1, y <= 9999, m >= 1, m <= 12, d >= 1, d <= 31
        else { return nil }
        return ymd(date(year: y, month: m, day: d))
    }

    static func clamp(
        _ value: (Int64, Int64, Int64),
        min lower: (Int64, Int64, Int64)?,
        max upper: (Int64, Int64, Int64)?
    ) -> (Int64, Int64, Int64) {
        var result = value
        if let lower, result < lower { result = lower }
        if let upper, result > upper { result = upper }
        return result
    }

    static func addDays(_ value: (Int64, Int64, Int64), delta: Int) -> (Int64, Int64, Int64) {
        let base = date(year: value.0, month: value.1, day: value.2)
        let moved = calendar.date(byAdding: .day, value: delta, to: base) ?? base
        return ymd(moved)
    }
}

struct BernDatePicker: View {
    let year: Int64
    let month: Int64
    let day: Int64
    let minDate: (Int64, Int64, Int64)?
    let maxDate: (Int64, Int64, Int64)?
    let label: String
    let labelHidden: Bool
    let enabled: Bool
    let commit: @MainActor @Sendable (Int64, Int64, Int64) -> Void

    private var dateBinding: Binding<Date> {
        Binding(
            get: { BernDateCodec.date(year: year, month: month, day: day) },
            set: { next in
                let clamped = BernDateCodec.clamp(
                    BernDateCodec.ymd(next),
                    min: minDate,
                    max: maxDate
                )
                commit(clamped.0, clamped.1, clamped.2)
            }
        )
    }

    @ViewBuilder
    private var control: some View {
        #if os(macOS) || os(iOS)
        Group {
            if let lo = minDate, let hi = maxDate {
                let loDate = BernDateCodec.date(year: lo.0, month: lo.1, day: lo.2)
                let hiDate = BernDateCodec.date(year: hi.0, month: hi.1, day: hi.2)
                DatePicker(
                    selection: dateBinding,
                    in: min(loDate, hiDate)...max(loDate, hiDate),
                    displayedComponents: [.date]
                ) {
                    Text(verbatim: label)
                }
            } else if let lo = minDate {
                let loDate = BernDateCodec.date(year: lo.0, month: lo.1, day: lo.2)
                DatePicker(selection: dateBinding, in: loDate..., displayedComponents: [.date]) {
                    Text(verbatim: label)
                }
            } else if let hi = maxDate {
                let hiDate = BernDateCodec.date(year: hi.0, month: hi.1, day: hi.2)
                DatePicker(selection: dateBinding, in: ...hiDate, displayedComponents: [.date]) {
                    Text(verbatim: label)
                }
            } else {
                DatePicker(selection: dateBinding, displayedComponents: [.date]) {
                    Text(verbatim: label)
                }
            }
        }
        .modifier(BernHiddenLabelModifier(hidden: labelHidden, label: label))
        .bernAccentTint()
        #else
        HStack(spacing: 8) {
            if !labelHidden {
                Text(verbatim: label)
                Spacer(minLength: 8)
            }
            Button {
                let next = BernDateCodec.clamp(
                    BernDateCodec.addDays((year, month, day), delta: -1),
                    min: minDate,
                    max: maxDate
                )
                commit(next.0, next.1, next.2)
            } label: {
                Image(systemName: "chevron.left")
            }
            Text(verbatim: BernDateCodec.formatISO(year, month, day))
                .monospacedDigit()
            Button {
                let next = BernDateCodec.clamp(
                    BernDateCodec.addDays((year, month, day), delta: 1),
                    min: minDate,
                    max: maxDate
                )
                commit(next.0, next.1, next.2)
            } label: {
                Image(systemName: "chevron.right")
            }
        }
        .accessibilityLabel(Text(verbatim: label))
        #endif
    }

    var body: some View {
        control.disabled(!enabled)
    }
}

private struct BernHiddenLabelModifier: ViewModifier {
    let hidden: Bool
    let label: String

    func body(content: Content) -> some View {
        if hidden {
            content
                .labelsHidden()
                .accessibilityLabel(Text(verbatim: label))
        } else {
            content
        }
    }
}

enum BernTimeCodec {
    static func clamp(_ raw: Double, min lower: Double, max upper: Double, step: Double) -> Double {
        guard raw.isFinite else { return lower }
        let s = max(1.0, step.rounded())
        let clamped = Swift.min(Swift.max(raw, lower), upper)
        let snapped = lower + ((clamped - lower) / s).rounded() * s
        return Swift.min(Swift.max(snapped.rounded(), lower), upper)
    }

    static func format(_ minutes: Double) -> String {
        let total = Int(Swift.min(Swift.max(minutes.isFinite ? minutes.rounded() : 0.0, 0.0), 1439.0))
        return String(format: "%02d:%02d", total / 60, total % 60)
    }

    static func parse(_ raw: String) -> Double? {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        if let direct = Double(trimmed), direct.isFinite {
            return direct
        }
        let parts = trimmed.split(separator: ":")
        guard parts.count == 2,
              let h = Int(parts[0]),
              let m = Int(parts[1]),
              h >= 0, h <= 23, m >= 0, m <= 59
        else { return nil }
        return Double(h * 60 + m)
    }

    static func date(minutes: Double) -> Date {
        let total = Int(Swift.min(Swift.max(minutes.isFinite ? minutes.rounded() : 0.0, 0.0), 1439.0))
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone.current
        var comps = cal.dateComponents([.year, .month, .day], from: Date())
        comps.hour = total / 60
        comps.minute = total % 60
        comps.second = 0
        return cal.date(from: comps) ?? Date()
    }

    static func minutes(from date: Date) -> Double {
        var cal = Calendar(identifier: .gregorian)
        cal.timeZone = TimeZone.current
        let comps = cal.dateComponents([.hour, .minute], from: date)
        return Double((comps.hour ?? 0) * 60 + (comps.minute ?? 0))
    }
}

struct BernTimePicker: View {
    let minutes: Double
    let minMinutes: Double
    let maxMinutes: Double
    let step: Double
    let label: String
    let labelHidden: Bool
    let enabled: Bool
    let commit: @MainActor @Sendable (Double) -> Void

    private var timeBinding: Binding<Date> {
        Binding(
            get: { BernTimeCodec.date(minutes: minutes) },
            set: { next in
                let clamped = BernTimeCodec.clamp(
                    BernTimeCodec.minutes(from: next),
                    min: minMinutes,
                    max: maxMinutes,
                    step: step
                )
                commit(clamped)
            }
        )
    }

    @ViewBuilder
    private var control: some View {
        #if os(macOS) || os(iOS)
        let loDate = BernTimeCodec.date(minutes: minMinutes)
        let hiDate = BernTimeCodec.date(minutes: maxMinutes)
        DatePicker(
            selection: timeBinding,
            in: min(loDate, hiDate)...max(loDate, hiDate),
            displayedComponents: [.hourAndMinute]
        ) {
            Text(verbatim: label)
        }
        .modifier(BernHiddenLabelModifier(hidden: labelHidden, label: label))
        .bernAccentTint()
        #else
        HStack(spacing: 8) {
            if !labelHidden {
                Text(verbatim: label)
                Spacer(minLength: 8)
            }
            Button {
                let next = BernTimeCodec.clamp(minutes - step, min: minMinutes, max: maxMinutes, step: step)
                commit(next)
            } label: {
                Image(systemName: "minus")
            }
            Text(verbatim: BernTimeCodec.format(minutes))
                .monospacedDigit()
            Button {
                let next = BernTimeCodec.clamp(minutes + step, min: minMinutes, max: maxMinutes, step: step)
                commit(next)
            } label: {
                Image(systemName: "plus")
            }
        }
        .accessibilityLabel(Text(verbatim: label))
        #endif
    }

    var body: some View {
        control.disabled(!enabled)
    }
}

struct BernEmptyState<Actions: View>: View {
    let title: String
    let message: String?
    let systemImage: String?
    @ViewBuilder var actions: () -> Actions

    @ViewBuilder
    var body: some View {
        if #available(macOS 14.0, iOS 17.0, tvOS 17.0, watchOS 10.0, *) {
            ContentUnavailableView {
                if let systemImage, !systemImage.isEmpty {
                    BernIconLabel(title: title, icon: systemImage)
                } else {
                    Text(verbatim: title)
                }
            } description: {
                if let message, !message.isEmpty {
                    Text(verbatim: message)
                }
            } actions: {
                actions()
            }
        } else {
            VStack(spacing: 10) {
                if let systemImage, !systemImage.isEmpty {
                    BernIcon(name: systemImage, size: 36)
                        .font(.system(size: 36, weight: .regular))
                        .foregroundStyle(.secondary)
                        .accessibilityHidden(true)
                }
                Text(verbatim: title)
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(.primary)
                    .multilineTextAlignment(.center)
                if let message, !message.isEmpty {
                    Text(verbatim: message)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                }
                HStack(spacing: 8) {
                    actions()
                }
            }
            .padding(24)
            .frame(maxWidth: .infinity)
        }
    }
}

struct BernBadge: View {
    let content: String
    let tone: String
    let systemImage: String?

    private var tint: Color? {
        switch tone {
        case "accent": return BernColor.role("accent").color
        case "success": return BernColor.role("status.success").color
        case "warning": return BernColor.role("status.warning").color
        case "error": return BernColor.role("status.error").color
        default: return nil
        }
    }

    var body: some View {
        let fg: Color = tint ?? Color.secondary
        let bg: Color = tint?.opacity(0.14) ?? Color.primary.opacity(0.08)
        let border: Color = tint?.opacity(0.28) ?? Color.primary.opacity(0.14)
        HStack(spacing: 4) {
            if let systemImage, !systemImage.isEmpty {
                BernIcon(name: systemImage, size: 11)
                    .font(.caption2.weight(.semibold))
                    .accessibilityHidden(true)
            }
            Text(verbatim: content)
                .font(.caption.weight(.semibold))
                .lineLimit(1)
        }
        .foregroundStyle(fg)
        .padding(.horizontal, 8)
        .padding(.vertical, 3)
        .background(Capsule(style: .continuous).fill(bg))
        .overlay(Capsule(style: .continuous).strokeBorder(border, lineWidth: 1))
    }
}

struct BernAvatar: View {
    let label: String
    let name: String?
    let url: String?
    let size: CGFloat
    let rounded: Bool

    private static func initials(for raw: String) -> String {
        let trimmed = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "?" }
        let words = trimmed.split(whereSeparator: { $0.isWhitespace })
        if words.count >= 2,
           let first = words[0].first,
           let second = words[1].first
        {
            return String([first, second]).uppercased()
        }
        let chars = Array(trimmed.prefix(2))
        if chars.count == 2 && chars[0].isASCII && chars[1].isASCII {
            return String(chars).uppercased()
        }
        return String(chars[0]).uppercased()
    }

    private var cornerRadius: CGFloat {
        rounded ? max(4, size * 0.22) : size * 0.5
    }

    private var fallbackTint: Color {
        var hash: UInt64 = 14695981039346656037
        for byte in label.utf8 {
            hash ^= UInt64(byte)
            hash &*= 1099511628211
        }
        let hues: [Double] = [0.58, 0.44, 0.08, 0.78, 0.94, 0.34]
        let hue = hues[Int(hash % UInt64(hues.count))]
        return Color(hue: hue, saturation: 0.48, brightness: 0.76)
    }

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
        let hasImage = (name?.isEmpty == false) || (url?.isEmpty == false)
        ZStack {
            shape.fill(fallbackTint.opacity(0.22))
            Text(verbatim: Self.initials(for: label))
                .font(.system(size: max(10, size * 0.38), weight: .semibold, design: .rounded))
                .foregroundStyle(fallbackTint)
                .minimumScaleFactor(0.6)
                .lineLimit(1)
            if hasImage {
                BernImage(
                    name: name,
                    url: url,
                    label: nil,
                    width: size,
                    height: size,
                    fit: .cover
                )
            }
        }
        .frame(width: size, height: size)
        .clipShape(shape)
        .overlay(shape.strokeBorder(Color.primary.opacity(0.10), lineWidth: 1))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: label))
    }
}

// MARK: - TreeView, SplitPane, Reorderable, BottomSheet, Refreshable

struct BernTreeEntry<Item, Key: Hashable> {
    let item: Item
    let key: Key
    let parent: Key?
}

struct BernTreeView<Item, Key: Hashable, Row: View>: View {
    let target: String
    let label: String
    let entries: [BernTreeEntry<Item, Key>]
    let selection: Binding<Key>?
    let externalExpanded: Binding<[Key]>?
    let onActivate: (@MainActor @Sendable () -> Void)?
    let keyToString: (Key) -> String
    @ViewBuilder var row: (Item) -> Row

    @State private var localExpanded: Set<Key> = []

    private var expandedSet: Set<Key> {
        if let externalExpanded {
            return Set(externalExpanded.wrappedValue)
        }
        return localExpanded
    }

    private func setExpanded(_ key: Key, open: Bool) {
        if let externalExpanded {
            var list = externalExpanded.wrappedValue
            if open {
                if !list.contains(key) { list.append(key) }
            } else {
                list.removeAll { $0 == key }
            }
            externalExpanded.wrappedValue = list
        } else {
            if open {
                localExpanded.insert(key)
            } else {
                localExpanded.remove(key)
            }
        }
    }

    private struct FlatRow: Identifiable {
        let id: Key
        let item: Item
        let depth: Int
        let hasChildren: Bool
        let isExpanded: Bool
    }

    private var visibleRows: [FlatRow] {
        var known = Set<Key>()
        known.reserveCapacity(entries.count)
        for e in entries { known.insert(e.key) }
        var childrenMap: [Key: [BernTreeEntry<Item, Key>]] = [:]
        var roots: [BernTreeEntry<Item, Key>] = []
        for e in entries {
            if let p = e.parent, known.contains(p), p != e.key {
                childrenMap[p, default: []].append(e)
            } else {
                roots.append(e)
            }
        }
        let expanded = expandedSet
        var out: [FlatRow] = []
        var visited = Set<Key>()
        func visit(_ list: [BernTreeEntry<Item, Key>], depth: Int) {
            for entry in list {
                guard visited.insert(entry.key).inserted else { continue }
                let kids = childrenMap[entry.key] ?? []
                let isOpen = expanded.contains(entry.key)
                out.append(FlatRow(id: entry.key, item: entry.item, depth: depth, hasChildren: !kids.isEmpty, isExpanded: isOpen))
                if !kids.isEmpty && isOpen {
                    visit(kids, depth: depth + 1)
                }
            }
        }
        visit(roots, depth: 0)
        return out
    }

    var body: some View {
        let rows = visibleRows
        VStack(alignment: .leading, spacing: 2) {
            ForEach(rows) { entry in
                let selected = selection?.wrappedValue == entry.id
                HStack(spacing: 6) {
                    if entry.depth > 0 {
                        Color.clear.frame(width: CGFloat(entry.depth) * 18, height: 1)
                    }
                    if entry.hasChildren {
                        Button {
                            setExpanded(entry.id, open: !entry.isExpanded)
                        } label: {
                            Image(systemName: entry.isExpanded ? "chevron.down" : "chevron.right")
                                .font(.system(size: 11, weight: .semibold))
                                .foregroundStyle(.secondary)
                                .frame(width: 20, height: 20)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                    } else {
                        Color.clear.frame(width: 20, height: 20)
                    }
                    row(entry.item)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 5)
                .background(
                    RoundedRectangle(cornerRadius: 6, style: .continuous)
                        .fill(selected ? BernColor.role("accent").color.opacity(0.16) : Color.clear)
                )
                .contentShape(Rectangle())
                #if os(tvOS) || os(watchOS)
                .onTapGesture {
                    selection?.wrappedValue = entry.id
                    onActivate?()
                }
                #else
                .onTapGesture(count: 2) {
                    selection?.wrappedValue = entry.id
                    onActivate?()
                }
                .onTapGesture(count: 1) {
                    selection?.wrappedValue = entry.id
                }
                #endif
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityLabel(Text(verbatim: label))
        .bernControl(
            target,
            role: "tree_view",
            label: label,
            actions: BernControlActions(
                activate: onActivate,
                edit: { cmd in
                    let trimmed = cmd.trimmingCharacters(in: .whitespacesAndNewlines)
                    let parts = trimmed.split(separator: ":", maxSplits: 1).map(String.init)
                    if parts.count == 2 {
                        let op = parts[0].lowercased()
                        let wanted = parts[1]
                        guard let hit = entries.first(where: { keyToString($0.key) == wanted }) else { return }
                        switch op {
                        case "expand": setExpanded(hit.key, open: true)
                        case "collapse": setExpanded(hit.key, open: false)
                        case "toggle": setExpanded(hit.key, open: !expandedSet.contains(hit.key))
                        default: break
                        }
                    } else if let hit = entries.first(where: { keyToString($0.key) == trimmed }) {
                        setExpanded(hit.key, open: !expandedSet.contains(hit.key))
                    }
                },
                select: { wanted in
                    guard let hit = entries.first(where: { keyToString($0.key) == wanted }) else { return false }
                    selection?.wrappedValue = hit.key
                    return true
                },
                value: {
                    selection.map { keyToString($0.wrappedValue) }
                }
            )
        )
    }
}

struct BernSplitPane<First: View, Second: View>: View {
    let target: String?
    let vertical: Bool
    let externalRatio: Binding<Double>?
    let minFirst: CGFloat
    let minSecond: CGFloat
    @ViewBuilder var first: () -> First
    @ViewBuilder var second: () -> Second

    @State private var localRatio: Double = 0.5
    @State private var dragStartRatio: Double? = nil
    #if os(macOS)
    @State private var cursorPushed: Bool = false
    #endif

    private var currentRatio: Double {
        let raw = externalRatio?.wrappedValue ?? localRatio
        return min(max(raw.isFinite ? raw : 0.5, 0.05), 0.95)
    }

    #if os(macOS)
    private func setResizeCursor(_ active: Bool) {
        if active {
            guard !cursorPushed else { return }
            (vertical ? NSCursor.resizeUpDown : NSCursor.resizeLeftRight).push()
            cursorPushed = true
        } else {
            guard cursorPushed else { return }
            NSCursor.pop()
            cursorPushed = false
        }
    }
    #endif

    private func writeRatio(_ next: Double) {
        let clamped = min(max(next.isFinite ? next : 0.5, 0.05), 0.95)
        if let externalRatio {
            externalRatio.wrappedValue = clamped
        } else {
            localRatio = clamped
        }
    }

    private func effectiveRatio(total: CGFloat) -> CGFloat {
        let usable = max(1, total - 8)
        let minSum = minFirst + minSecond
        if usable <= minSum, minSum > 0 {
            return min(max(minFirst / minSum, 0.05), 0.95)
        }
        let lo = min(0.9, max(0.05, minFirst / usable))
        let hi = max(lo, min(0.95, 1.0 - (minSecond / usable)))
        return min(max(CGFloat(currentRatio), lo), hi)
    }

    @ViewBuilder
    private var splitContent: some View {
        GeometryReader { geo in
            let total = vertical ? geo.size.height : geo.size.width
            let usable = max(1, total - 8)
            let frac = effectiveRatio(total: total)
            let firstSize = usable * frac
            let secondSize = max(0, usable - firstSize)
            if vertical {
                VStack(spacing: 0) {
                    first()
                        .frame(maxWidth: .infinity)
                        .frame(height: firstSize)
                        .clipped()
                    dividerHandle(total: total)
                    second()
                        .frame(maxWidth: .infinity)
                        .frame(height: secondSize)
                        .clipped()
                }
            } else {
                HStack(spacing: 0) {
                    first()
                        .frame(width: firstSize)
                        .frame(maxHeight: .infinity)
                        .clipped()
                    dividerHandle(total: total)
                    second()
                        .frame(width: secondSize)
                        .frame(maxHeight: .infinity)
                        .clipped()
                }
            }
        }
        .frame(minHeight: vertical ? (minFirst + minSecond + 8) : 120)
    }

    @ViewBuilder
    private func dividerHandle(total: CGFloat) -> some View {
        let usable = max(1, total - 8)
        let handle = ZStack {
            Color.clear
            Rectangle()
                .fill(Color.primary.opacity(0.14))
                .frame(width: vertical ? nil : 1, height: vertical ? 1 : nil)
        }
        .frame(width: vertical ? nil : 8, height: vertical ? 8 : nil)
        .contentShape(Rectangle())
        #if os(macOS)
        .onHover { inside in
            setResizeCursor(inside)
        }
        .onDisappear {
            setResizeCursor(false)
        }
        #endif
        #if !os(tvOS)
        handle.gesture(
            DragGesture(minimumDistance: 0, coordinateSpace: .global)
                .onChanged { value in
                    if dragStartRatio == nil {
                        dragStartRatio = Double(effectiveRatio(total: total))
                    }
                    let base = dragStartRatio ?? Double(effectiveRatio(total: total))
                    let delta = vertical ? value.translation.height : value.translation.width
                    let raw = base + Double(delta / usable)
                    let minSum = minFirst + minSecond
                    if usable <= minSum, minSum > 0 {
                        writeRatio(Double(min(max(minFirst / minSum, 0.05), 0.95)))
                    } else {
                        let lo = Double(min(0.9, max(0.05, minFirst / usable)))
                        let hi = Double(max(CGFloat(lo), min(0.95, 1.0 - (minSecond / usable))))
                        writeRatio(min(max(raw, lo), hi))
                    }
                }
                .onEnded { _ in
                    dragStartRatio = nil
                }
        )
        #else
        handle
        #endif
    }

    @ViewBuilder
    var body: some View {
        if let target {
            splitContent.bernControl(
                target,
                role: "split_pane",
                label: target,
                actions: BernControlActions(
                    setNumber: { v in writeRatio(v) },
                    value: { String(format: "%.3f", currentRatio) }
                )
            )
        } else {
            splitContent
        }
    }
}

struct BernReorderable<Item, Key: Hashable, Row: View>: View {
    let target: String
    let label: String
    let items: [Item]
    let keyOf: (Item) -> Key
    var moveButtons: Bool = true
    let onMove: @MainActor @Sendable (Int64, Int64) -> Void
    @ViewBuilder var row: (Item) -> Row

    @State private var draggingIndex: Int? = nil
    @State private var dragOffset: CGFloat = 0

    private func triggerMove(_ from: Int, _ to: Int) {
        guard from >= 0, from < items.count, to >= 0, to < items.count, from != to else { return }
        onMove(Int64(from), Int64(to))
    }

    private func parseMove(_ raw: String) -> (Int, Int)? {
        let cleaned = raw.trimmingCharacters(in: .whitespacesAndNewlines).replacingOccurrences(of: "->", with: ":")
        let parts = cleaned.split(separator: ":").map { $0.trimmingCharacters(in: .whitespaces) }
        guard parts.count == 2, let from = Int(parts[0]), let to = Int(parts[1]) else { return nil }
        return (from, to)
    }

    private struct IndexedItem: Identifiable {
        let id: Key
        let index: Int
        let item: Item
    }

    var body: some View {
        let indexed = items.enumerated().map { IndexedItem(id: keyOf($0.element), index: $0.offset, item: $0.element) }
        VStack(alignment: .leading, spacing: 4) {
            ForEach(indexed) { entry in
                let index = entry.index
                let item = entry.item
                let isDragging = draggingIndex == index
                HStack(spacing: 8) {
                    Image(systemName: "line.3.horizontal")
                        .font(.system(size: 13, weight: .medium))
                        .foregroundStyle(.secondary)
                        .frame(width: 24, height: 24)
                        .contentShape(Rectangle())
                        #if !os(tvOS)
                        .gesture(
                            DragGesture(minimumDistance: 2)
                                .onChanged { value in
                                    draggingIndex = index
                                    dragOffset = value.translation.height
                                }
                                .onEnded { value in
                                    let steps = Int((value.translation.height / 40.0).rounded())
                                    let dest = min(max(0, index + steps), max(0, items.count - 1))
                                    draggingIndex = nil
                                    dragOffset = 0
                                    triggerMove(index, dest)
                                }
                        )
                        #endif
                    row(item)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    #if os(tvOS)
                    let showMoveButtons = true
                    #else
                    let showMoveButtons = moveButtons
                    #endif
                    if showMoveButtons {
                        HStack(spacing: 2) {
                            Button {
                                triggerMove(index, index - 1)
                            } label: {
                                Image(systemName: "chevron.up")
                                    .font(.system(size: 11, weight: .semibold))
                                    .frame(width: 22, height: 22)
                            }
                            .buttonStyle(.plain)
                            .disabled(index == 0)
                            Button {
                                triggerMove(index, index + 1)
                            } label: {
                                Image(systemName: "chevron.down")
                                    .font(.system(size: 11, weight: .semibold))
                                    .frame(width: 22, height: 22)
                            }
                            .buttonStyle(.plain)
                            .disabled(index + 1 >= items.count)
                        }
                        .foregroundStyle(.secondary)
                    }
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 6)
                .background(
                    RoundedRectangle(cornerRadius: 8, style: .continuous)
                        .fill(isDragging ? Color.primary.opacity(0.08) : Color.primary.opacity(0.03))
                )
                .offset(y: isDragging ? dragOffset : 0)
                .zIndex(isDragging ? 1 : 0)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityLabel(Text(verbatim: label))
        .bernControl(
            target,
            role: "reorderable",
            label: label,
            actions: BernControlActions(
                edit: { text in
                    if let (from, to) = parseMove(text) {
                        triggerMove(from, to)
                    }
                },
                value: { String(items.count) }
            )
        )
    }
}

struct BernBottomSheet<Content: View>: View {
    let detents: String
    let dragIndicator: Bool
    let onDismiss: (@MainActor @Sendable () -> Void)?
    @ViewBuilder var content: () -> Content

    @State private var presented = false

    @ViewBuilder
    private var sheetBody: some View {
        let base = VStack(alignment: .leading, spacing: 12) {
            content()
        }
        .frame(maxWidth: .infinity, alignment: .topLeading)
        .padding(16)
        #if os(iOS) || os(macOS) || os(watchOS)
        if #available(macOS 13.0, iOS 16.0, watchOS 9.0, *) {
            let detentSet: Set<PresentationDetent> = switch detents {
            case "large": [.large]
            case "both": [.medium, .large]
            default: [.medium]
            }
            base
                .presentationDetents(detentSet)
                .presentationDragIndicator(dragIndicator ? .visible : .hidden)
        } else {
            base
        }
        #else
        base
        #endif
    }

    var body: some View {
        Color.clear
            .frame(width: 0, height: 0)
            .accessibilityHidden(true)
            .onAppear {
                Task { @MainActor in
                    presented = true
                }
            }
            .sheet(
                isPresented: Binding(
                    get: { presented },
                    set: { next in
                        presented = next
                        if !next { onDismiss?() }
                    }
                )
            ) {
                sheetBody
            }
    }
}

struct BernRefreshable<Content: View>: View {
    let target: String
    let refreshing: Bool
    let onRefresh: @MainActor @Sendable () -> Void
    @ViewBuilder var content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if refreshing {
                HStack {
                    Spacer(minLength: 0)
                    ProgressView()
                        .controlSize(.small)
                    Spacer(minLength: 0)
                }
                .padding(.vertical, 4)
            }
            content()
                .refreshable {
                    onRefresh()
                }
        }
        .bernControl(
            target,
            role: "refreshable",
            label: target,
            actions: BernControlActions(
                activate: onRefresh,
                value: { refreshing ? "refreshing" : "idle" }
            )
        )
    }
}

/// A screen can be shared by several scenes. Removing an older override
/// must not restore through a newer one; the last release restores the host.
@MainActor
final class BernBrightnessOverrides {
    static let shared = BernBrightnessOverrides()
    private struct Entry {
        let original: Double
        let write: (Double) -> Void
        var owners: [(id: UUID, value: Double)]
    }
    private var screens: [ObjectIdentifier: Entry] = [:]

    func acquire(screen: ObjectIdentifier, owner: UUID,
                 read: () -> Double, write: @escaping (Double) -> Void) -> Double {
        if let previous = screens[screen]?.owners.first(where: { $0.id == owner }) {
            return previous.value
        }
        let initial = read()
        var entry = screens[screen] ?? Entry(original: initial, write: write, owners: [])
        entry.owners.append((owner, initial))
        screens[screen] = entry
        return initial
    }

    func update(screen: ObjectIdentifier, owner: UUID, value: Double) {
        guard value.isFinite, var entry = screens[screen],
              let index = entry.owners.firstIndex(where: { $0.id == owner }) else { return }
        let next = min(max(value, 0), 1)
        entry.owners[index].value = next
        screens[screen] = entry
        if index == entry.owners.count - 1 { entry.write(next) }
    }

    func release(screen: ObjectIdentifier, owner: UUID) {
        guard var entry = screens[screen],
              let index = entry.owners.firstIndex(where: { $0.id == owner }) else { return }
        let controlled = index == entry.owners.count - 1
        entry.owners.remove(at: index)
        if entry.owners.isEmpty {
            screens.removeValue(forKey: screen)
        } else {
            screens[screen] = entry
        }
        if controlled { entry.write(entry.owners.last?.value ?? entry.original) }
    }
}
