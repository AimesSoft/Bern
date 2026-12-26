# Bern Engineering & AI Agent Rules

> [!IMPORTANT]
> **MANDATORY FOR ALL AI AGENTS**: ANY AI AGENT EDITING BERN MUST FOLLOW THESE RULES AND RUN THE BERN WATCHDOG (`node scripts/bern-watchdog.mjs audit`) BEFORE FINISHING, COMMITTING, OR MERGING.
> Do not skip the Watchdog gate, even for small fixes or single-backend tweaks.

## Hard Rules

### 1. Keep Native Controls (`bern-keep-native`)
- Always use each platform's native containers, window chrome, and system controls (`NavigationSplitView`, `NSToolbar`, `.sidebarToggle`, WinUI 3 controls, GTK 4 / libadwaita, Qt 6 Quick / QML & KDE Breeze, Jetpack Compose, GPUI, and native Web primitives).
- Never replace system controls, navigation containers, or title bars with custom-drawn views to work around styling differences or platform quirks.
- **Do not abuse `NativeView` for general UI capabilities**: reserve `NativeView` for low-level rendering/media surfaces, native SDK views, or platform-unique controls that require direct native handle control. Promote reusable UI semantics, motion, chrome, and standard control options into Bern IR and all seven backends instead (see [`Docs/Topics/Native-Views.md`](Docs/Topics/Native-Views.md#when-to-use-nativeview)).

### 2. Never Modify Shared Defaults for a Single Scene
- Never alter shared multi-control defaults to fit a single control or local visual case, including:
  - Shared backdrop/material helpers and default opacity values (e.g., `ThemedAcrylicBackdrop`, `TintOpacity`, `LuminosityOpacity`);
  - Shared `PresenterTheme`, `ThemeMenu`, flyout, popover, dialog, and menu base styles;
  - Shared `Header` / `Layers` overlay bar default margins (`bar.Margin`) and tool-group spacing;
  - Default window state, fullscreen/immersive transitions, title-bar drag regions, keyboard focus/shortcuts, and scroll-wheel dispatch.
- **Blast Radius Check first**: before editing any shared helper, style, layout container, or template, enumerate every caller across the repository. Isolate scene-specific needs behind explicit options, named presets, or scoped parameters so non-target controls and pages keep their existing contract unchanged.

### 3. Cross-Backend Parity, Bilingual Docs & Repo Hygiene
- **Seven-backend parity**: changes to IR, compiler lowering, runtime behavior, or shared widget semantics must be checked across all seven backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`).
- **Bilingual documentation**: update English and Simplified Chinese documentation in the same commit (`Docs/` & `Docs/zh-CN/`, `README.md` & `README.zh-CN.md`, `CONTRIBUTING.md` & `CONTRIBUTING.zh-CN.md`) and verify with `cargo test -p bern --test docs`.
- **Zero application names or local paths**: never write any specific external or internal application name or machine-specific local path in code, comments, tests, docs, commit messages, or PR descriptions. Use generic UI terms (e.g., "search suggestion dropdown", "overlay navigation bar", "volume popover", "playback speed menu").

### 4. MANDATORY POST-TASK WATCHDOG GATE
Every task that modifies Bern source, templates, scripts, or docs must pass this three-step gate before finishing, committing, or merging:

**Step 1 — Run the built-in static impact scanner:**
```sh
node scripts/bern-watchdog.mjs audit
# Or for committed changes:
node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
```

**Step 2 — Run the 6-dimension cold-start blind audit:**
- Inspect every `CRITICAL`, `HIGH`, and `MEDIUM` hit and shared call chain reported by the scanner.
- **Agents with subagent / multi-session support** (Claude Code, Antigravity, Gemini CLI, Codex, etc.) **MUST** spawn an independent read-only review agent (`Role: "Bern Watchdog Auditor"`) with the full `git diff` and Watchdog output to perform a cold-start blind audit and issue a `PASS`, `WARN`, or `FAIL` verdict.
- **Agents without subagent support** **MUST** execute the exact same 6-dimension checklist directly with concrete `file:line` evidence:
  1. **Shared default pollution**: no unisolated changes to shared backdrops, presenters, themes, or `Header`/`Layers` default margins/spacing.
  2. **Caller & non-target regression trace**: enumerate all callers and verify non-target controls (`PopoverButton`, light/dark `Menu`, standard overlay headers, dialogs).
  3. **Desktop high-risk interactions**: verify fullscreen/immersive transitions, title-bar drag regions, nested scroll-wheel dispatch, layout-time write-back guards, focus/shortcuts, and light/dark overlay legibility.
  4. **Seven-backend parity & bilingual docs**: verify affected backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`) and paired English/Chinese docs.
  5. **Native boundary & repo hygiene**: verify `bern-keep-native` compliance and zero application-name or local-path leaks.
  6. **Final verdict**: emit `PASS`, `WARN`, or `FAIL` with `file:line` evidence (and required fixes for any `WARN`/`FAIL`).

**Step 3 — Enforce the gate:**
- Any `CRITICAL` scanner finding or `FAIL` audit verdict **blocks** finishing, committing, or merging until fixed at the root cause (or the trade-off is explicitly reported and approved by the user).
- Include the Watchdog verdict summary in the final response and PR description. When finishing after a `Stop`-hook Watchdog continuation, keep the final user-facing reply complete and self-contained (root cause, changes, and verification status) — never drop the main report to reply only "Watchdog passed".

## Quick Reference

| Resource | Purpose |
| --- | --- |
| [`.agents/skills/bern-keep-native/SKILL.md`](.agents/skills/bern-keep-native/SKILL.md) | Native-control boundaries and `NativeView` vs. Bern promotion rules |
| [`.agents/skills/bern-regression-guard/SKILL.md`](.agents/skills/bern-regression-guard/SKILL.md) | Full regression guard rules, real post-mortems (`#166`, `#170`/`#171`), desktop checklist, and audit SOP |
| [`.agents/skills/bern-release/SKILL.md`](.agents/skills/bern-release/SKILL.md) | Automated patch vs. minor release sizing, manifest version syncing, and bilingual release workflow |
| `.github/scripts/release-plan.py` | Unreleased change volume analyzer (`patch` vs. `minor`) and atomic manifest version bumper |
| `scripts/bern-watchdog.mjs` | Zero-dependency static impact & hygiene scanner (`audit`, `--range`) |
| [`crates/AGENTS.md`](crates/AGENTS.md) | Hierarchical guardrails for edits under `crates/` |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Required local checks, test expectations, commit format, and watchdog guide (English) |
| [`CONTRIBUTING.zh-CN.md`](CONTRIBUTING.zh-CN.md) | Required local checks, test expectations, commit format, and watchdog guide (简体中文) |
