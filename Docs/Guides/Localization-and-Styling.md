**English** · [简体中文](../zh-CN/Guides/Localization-and-Styling.md)

# Localization, Theming & `style!`

Bern treats localization, light/dark appearance, and motion as first-class build-time declarations rather than afterthoughts.

## 1. Inline localization (`tr!`)

Declare supported languages in `Bern.toml`:

```toml
[languages]
supported = ["zh-Hans", "en"]
default = "en"
strict = true   # default; rejects missing translations (B102) and bare display literals (B103)
```

Write translations right next to the control using `tr!`:

```rust
Text(content: tr! {
    "zh-Hans" => "待办（剩余 {n} 项）",
    "en" => "{n, plural, =0 {All done} one {1 task left} other {# tasks left}}";
    n: app.remaining
})
```

- **Compile-time checks**: omitting any required language produces `error[B102]`; writing a raw string literal directly in a user-visible property produces `error[B103]` in strict mode; mismatched interpolation names across languages fail to compile.
- **Formatting**: supports named interpolation, ICU plural branches (`plural`), date formatting (`{date, date, y-MM-dd}`), and duration formatting (see [Component Guide — Text & Formatting](../Reference/UI.md#text-content-and-formatting)).
- **Runtime switching**: drop `LanguagePicker` into a settings page or call `ui set-language --language en` via the CLI. Every backend updates visible strings live without resetting window drafts.

## 2. Automatic light/dark mode & brand color

Every Bern backend supports light mode, dark mode, and high-contrast appearance automatically with zero per-widget color setup:

```toml
[theme]
mode = "system"          # "system" (default), "light", or "dark"
brand_seed = "#2F6FE4"   # optional brand accent color
dynamic_color = true     # optional: follow desktop dynamic color by default on Linux gpui / gpui-md3e / qt
```

- On **SwiftUI, WinUI 3, GTK 4, Qt 6, and Compose**, colors come from the OS theme (Qt 6 inherits the system `QPalette` and KDE Breeze style on KDE Plasma); `brand_seed` maps to the platform accent.
- On **Web and `ui = "gpui"`**, `bern-theme` derives a complete light/dark/high-contrast palette from `brand_seed` with verified contrast ratios (rendered via `bern-surface`).
- On **`ui = "gpui-md3e"`**, `gpui-kit-material` derives Material 3 Expressive light/dark color roles from `brand_seed` via Material HCT dynamic color (`Spec2025`, `TonalSpot`, or Material Baseline when omitted), with runtime `WindowSet(palette:)` JSON overrides layered on top.
- **Compile-time `[theme].dynamic_color = true`** applies to Linux `gpui` / `gpui-md3e` and `qt` (desktop system color extraction): `gpui` / `gpui-md3e` follows the system's dynamic seed (DankMaterialShell's `dms-colors.json` `colors.{light,dark}.source_color` first, then the XDG desktop portal `org.freedesktop.appearance accent-color`) and repaints open windows when it changes, while `qt` follows the desktop accent instead of `brand_seed`. **Runtime `WindowSet(dynamic_color: <bool>)`** takes direct precedence whenever bound and toggles system dynamic color live across Linux `gpui` / `gpui-md3e`, `gtk`, `qt`, and Android 12+ / Wear OS `compose` (switching between system dynamic color / desktop accent / Material You and `brand_seed`, or standard Adwaita / neutral blue / Material 3 when `brand_seed` is omitted). Explicit `WindowSet(palette:)` accents and `WindowSet(accent:)` always take precedence over dynamic color.
- Override appearance for a specific region (such as a dark video theater frame inside a light window) using `Stack(appearance: dark) { ... }`, or let users pick theme, accent, dynamic color, or full semantic palettes at runtime via `WindowSet(appearance:, accent:, dynamic_color:, palette:)`.
- During development, test either mode without changing OS settings by launching with `BERN_APPEARANCE=dark` or `BERN_APPEARANCE=light`.

## 3. Customizing visuals & motion with `style!`

When an app needs brand-specific surfaces, spring physics, or hover/pressed transitions, declare a `style!` block in your UI crate:

```rust
style! {
    motion {
        snappy: spring(period: 0.24, damping: 0.85),
        jelly: spring(period: 0.42, damping: 0.45),
    }

    transition {
        pop_in: pop(from: 0.85, jelly),
    }

    Button.hero {
        background: accent,
        corner: 10,
        size: large,
        hover: scale(1.03, snappy),
        pressed: scale(0.96, snappy),
        settle: jelly,
    }
}
```

Apply named variants via `variant: hero` on components, and structural transitions via `appear:`, `disappear:`, `stagger:`, `reflow:`, and shared-element `hero:` / `hero_key:`.

- A `Stack` can declare hover styling with the same `style!` syntax, for example `Stack.card { corner: 12, hover: scale(1.03, snappy) + shadow(16, y: 6, opacity: 0.22), settle: jelly }` or `Stack.row { background: surface.raised, hover: background(fill.subtle) }`; it takes effect on every desktop and web target, including when buttons or native views sit on top. Stack hover consistently supports `background`, `scale`, and `shadow` (with optional `settle` spring return) across all seven targets; other hover effects on a `Stack` are reported as unsupported.
- Selected rows use `selection.container` as their background and `selection.on_container` for text and icons; `selection.container.hover` marks hover on a selected row. On MD3e these map to Material `secondaryContainer` / `onSecondaryContainer`, with a blended hover tone for selected rows.
- All backends respect OS reduced-motion settings automatically (on `ui = "gpui-md3e"`, Material motion switches automatically from `MotionScheme::Expressive` to `MotionScheme::Standard`); for local testing, set `BERN_MOTION=reduce` (reduced motion) or `BERN_MOTION=slow` (10× slow motion on SwiftUI/GPUI).

## 4. Automatic compile-time skeletons

Bern projects loading skeletons directly from your real `ui!` tree at compile time — no duplicate skeleton layouts to maintain:

- Attach `skeleton: <bool>` (and optional `skeleton_count: <n>`) to containers such as `Grid`, `Column`, or `Row`, or let `Query` render skeletons automatically while loading.
- Built-in **120 ms anti-flicker delay** prevents flashes on fast queries, with staggered fade-in once real data arrives and full reduced-motion + accessibility support across all seven backends.
- For bespoke placeholders, use the explicit `Skeleton(width:, height:, shape:, tone:)` component.
