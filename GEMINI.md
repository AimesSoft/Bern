# Bern Rules for Gemini CLI & Antigravity

> [!IMPORTANT]
> **MANDATORY**: EVERY edit in Bern MUST follow [`AGENTS.md`](AGENTS.md) and pass the Bern Watchdog (`node scripts/bern-watchdog.mjs audit`) plus an independent read-only `research` subagent blind audit before finishing, committing, or merging.

## Four Non-Negotiable Red Lines
1. **Keep Native Controls (`bern-keep-native`)**: Always use native platform containers and system controls (`NavigationSplitView`, `NSToolbar`, `.sidebarToggle`, WinUI 3, GTK 4 / libadwaita, Qt 6 Quick / QML & KDE Breeze, Compose, GPUI, Web). Never substitute custom-drawn controls for system controls, and reserve `NativeView` for genuine native surfaces or SDK widgets rather than bypassing Bern for reusable UI capabilities.
2. **Never Mutate Shared Defaults for One Scene**: Never modify shared backdrop/material defaults (`ThemedAcrylicBackdrop`, `TintOpacity`, `LuminosityOpacity`), `PresenterTheme`, `ThemeMenu`, `Header`/`Layers` default margins/spacing, or window/fullscreen/title-bar drag/focus/scroll defaults to fit one scene. Run a full **Blast Radius Check** of all callers and isolate via explicit options or presets.
3. **Cross-Backend Parity, Bilingual Docs & Hygiene**: Verify affected backends across all seven targets (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`), update English and Simplified Chinese docs together (`cargo test -p bern --test docs`), and never write any specific application name or local path.
4. **Mandatory Watchdog Gate & Hook Enforcement**:
   - `.agents/hooks.json` automatically triggers the `[Bern Watchdog]` gate at task completion—never ignore or bypass it.
   - Run the static scanner explicitly before finishing:
     ```sh
     node scripts/bern-watchdog.mjs audit
     # Or for committed changes:
     node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
     ```
   - Launch an independent read-only `research` subagent (`Role: "Bern Watchdog Auditor"`) with the full `git diff` and Watchdog output for a 6-dimension cold-start blind audit (`PASS` / `WARN` / `FAIL` with `file:line` evidence). Fix any `CRITICAL` finding or `FAIL` verdict before finishing, include the verdict in the final report, and close the auditor subagent once finished.

## Full Specification
- Repository-wide rules: [`AGENTS.md`](AGENTS.md)
- Regression guard & SOP: [`.agents/skills/bern-regression-guard/SKILL.md`](.agents/skills/bern-regression-guard/SKILL.md)
