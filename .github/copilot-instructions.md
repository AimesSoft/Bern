# GitHub Copilot Instructions for Bern

> [!IMPORTANT]
> **MANDATORY**: Follow [`AGENTS.md`](../AGENTS.md) on every change in Bern, and run `node scripts/bern-watchdog.mjs audit` plus the 6-dimension anti-regression check before finishing or opening a PR.

## Core Rules
- **Keep Native Controls**: Use native platform controls and containers across all seven backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`). Never replace system controls with custom-drawn views.
- **Never Mutate Shared Defaults for One Scene**: Before modifying shared backdrops (`ThemedAcrylicBackdrop`, `TintOpacity`/`LuminosityOpacity`), `PresenterTheme`, `ThemeMenu`, `Header`/`Layers` default margins/spacing, or window/fullscreen/drag-region/focus/scroll behavior, enumerate every caller and isolate scene-specific behavior with explicit parameters or presets.
- **Bilingual Docs & Repo Hygiene**: Update English and Simplified Chinese docs together (`cargo test -p bern --test docs`). Never mention any specific application name or local path anywhere in the repository.

## Mandatory Post-Task Watchdog Gate
1. Run:
   ```sh
   node scripts/bern-watchdog.mjs audit
   ```
2. Audit the full diff and scanner report across all 6 dimensions (using an independent read-only reviewer when supported, or direct `file:line` verification):
   1. Shared default / backdrop / presenter / margin pollution;
   2. Full caller enumeration & non-target control regressions (`PopoverButton`, light/dark `Menu`, overlay headers, dialogs);
   3. Desktop high-risk interactions (fullscreen, title-bar drag regions, immersive mode, nested scroll, layout write-back loops, focus/shortcuts, light/dark overlay legibility);
   4. Seven-backend parity & bilingual documentation sync;
   5. Native control boundaries & zero application-name or local-path leaks;
   6. Explicit `PASS`, `WARN`, or `FAIL` verdict with `file:line` evidence (`CRITICAL` or `FAIL` blocks completion).

Full rules: [`AGENTS.md`](../AGENTS.md) · Regression guard: [`.agents/skills/bern-regression-guard/SKILL.md`](../.agents/skills/bern-regression-guard/SKILL.md).
