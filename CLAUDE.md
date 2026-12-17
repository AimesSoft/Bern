# Bern Rules for Claude Code

> [!IMPORTANT]
> **MANDATORY**: EVERY edit in Bern MUST follow [`AGENTS.md`](AGENTS.md) and pass the Bern Watchdog (`node scripts/bern-watchdog.mjs audit`) plus an independent read-only subagent blind audit before finishing, committing, or merging.

## Four Non-Negotiable Red Lines
1. **Keep Native Controls (`bern-keep-native`)**: Always use native platform containers and system controls (`NavigationSplitView`, `NSToolbar`, `.sidebarToggle`, WinUI 3, GTK 4 / libadwaita, Qt 6 Quick / QML & KDE Breeze, Compose, GPUI, Web). Never replace system controls with custom-drawn views, and reserve `NativeView` for genuine native surfaces or SDK widgets rather than bypassing Bern for reusable UI capabilities.
2. **Never Mutate Shared Defaults for One Scene**: Never change shared backdrop/material defaults (`ThemedAcrylicBackdrop`, `TintOpacity`, `LuminosityOpacity`), `PresenterTheme`, `ThemeMenu`, `Header`/`Layers` default margins/spacing, or window/fullscreen/drag-region/focus/scroll defaults without a **Blast Radius Check** of every caller and explicit per-scene isolation (options or named presets).
3. **Cross-Backend Parity, Bilingual Docs & Hygiene**: Check all seven backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`) when touching shared IR/compiler/runtime behavior; keep English and Simplified Chinese docs synced (`cargo test -p bern --test docs`); never mention any specific application name or local path.
4. **Mandatory Watchdog Gate Before Finishing**:
   - Run the static scanner first:
     ```sh
     node scripts/bern-watchdog.mjs audit
     # Or for committed changes:
     node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
     ```
   - **Spawn an independent read-only subagent (`Bern Watchdog Auditor`)** with the full `git diff` and Watchdog scanner report to perform the 6-dimension cold-start blind audit (shared defaults, caller/non-target regressions, desktop high-risk interactions, 7-backend & doc parity, native boundary & hygiene, `PASS`/`WARN`/`FAIL` verdict with `file:line` evidence).
   - If the scanner reports `CRITICAL` or the auditor returns `FAIL`, fix the root cause and re-run both steps before ending the task. Include the Watchdog verdict in your final report and PR summary.

## Full Specification
- Repository-wide rules: [`AGENTS.md`](AGENTS.md)
- Regression guard & post-mortems: [`.agents/skills/bern-regression-guard/SKILL.md`](.agents/skills/bern-regression-guard/SKILL.md)
