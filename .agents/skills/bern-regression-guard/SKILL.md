---
name: bern-regression-guard
description: Anti-regression engineering rules and post-task Watchdog audit SOP for Bern. Load before editing crates/bern-* backends, templates, IR, compiler, runtime, or CLI—especially shared backdrops, presenters, overlay headers/layers, window/fullscreen chrome, scroll, or focus handling—and whenever running the Bern Watchdog audit.
---

# Bern Regression Guard & Watchdog Audit SOP

This skill prevents framework-level regressions where fixing one UI scenario silently breaks other controls or pages. Use it alongside native-control boundaries (`bern-keep-native`) and repository rules in [`AGENTS.md`](../../../AGENTS.md).

## 1. Five Iron Rules

1. **Isolate Shared Facility Changes by Scope**
   Never modify a shared class, constant, backdrop, presenter, or base style to satisfy one control or one page at the expense of other callers. Introduce explicit parameters, named presets, or scoped overrides while preserving the shared default contract.
2. **Run a Blast Radius Check Before Editing**
   Before modifying any shared helper, Backdrop, Presenter, `Header`, `Layers`, Window chrome, Focus, or Scroll/Input dispatcher, search the entire repository for every reference, list all affected controls and scenes, and verify impact on non-target callers.
3. **Treat Default Visual & Layout Contracts as Public API**
   Minor releases must not silently alter default margins, padding, item spacing, surface fills, tint/luminosity opacities, or base styles of existing controls. Any intentional default change requires explicit justification and review of breaking impact.
4. **Verify Desktop High-Risk Interaction Zones**
   Any change touching WinUI 3, SwiftUI, GTK, Qt 6, or GPUI fullscreen transitions, title-bar drag regions, immersive mode, scroll-wheel pass-through, layout-time write-backs, keyboard focus/shortcuts, or light/dark overlay surfaces must be checked item by item against Section 4.
5. **Pass the Post-Task Watchdog Gate Before Finishing**
   The editing agent must never self-approve without evidence. Run `node scripts/bern-watchdog.mjs audit` and complete an independent 6-dimension cold-start blind audit (`Bern Watchdog Auditor`) yielding `PASS`, `WARN`, or `FAIL` before finishing, committing, or merging.

---

## 2. Historical Regression Post-Mortems (`v0.3.2` to `v0.3.3`)

These real regressions from Bern's history illustrate why shared defaults must stay isolated:

### Case 1: Global Shared Backdrop Pollution (`#170`, `#171`)
- **What happened**: To make a high-translucency search suggestion dropdown look lighter, the shared `ThemedAcrylicBackdrop` defaults were lowered directly (`TintOpacity` down to `0.05` / `0.0`, `LuminosityOpacity` down to `0.45` / `0.25`).
- **Collateral damage**: Every other surface sharing `ThemedAcrylicBackdrop`—including `PopoverButton` (e.g., a player volume popover) and dark-mode `Menu` (e.g., a playback speed menu)—became overly transparent with severely degraded text legibility.
- **Correct pattern (parameterized scene isolation)**:
  - Keep `ThemedAcrylicBackdrop`'s default `TintOpacity` and `LuminosityOpacity` intact.
  - Split backdrop strength into explicit parameters or named presets (e.g., standard popover/menu preset vs. lightweight dropdown preset) and opt into the lighter configuration only at the search suggestion dropdown call site.

### Case 2: Overlay Header Default Margin & Spacing Zeroed (`#166`)
- **What happened**: To fit an edge-to-edge immersive overlay layout, the shared overlay header builder changed `bar.Margin` from `{16, top, inset + 12, 0}` directly to `{0, 0, inset, 0}` and zeroed tool-group spacing.
- **Collateral damage**: Standard overlay navigation bars lost horizontal breathing room, sticking flush to the left edge and crowding window controls on the right.
- **Correct pattern (explicit opt-in layout flag)**:
  - Preserve the default `Margin` and tool-group spacing for standard overlay headers.
  - Add an explicit layout flag or optional margin override on the overlay header configuration so only pages opting into an edge-to-edge mode zero those margins; never rewrite shared `Header` / `Layers` defaults.

### Other High-Risk Interaction Reminders (`#165`, `#169`, `#119`, `#141`)
- **Fullscreen, immersive mode, and title-bar drag regions (`#165`, `#169`)**: changes to fullscreen toggling, extended title bars, or caption-button inset calculations can easily drop drag regions after exiting fullscreen, misalign header height, or let custom controls swallow hit-testing.
- **Layout-time write-backs, scroll dispatch, and focus routing (`#119`, `#141`)**: unconditional state updates inside layout/size callbacks can trigger infinite relayout loops; overlay and scroll-container event handlers must be verified for nested wheel pass-through, light-dismiss focus restoration, and keyboard shortcut capture.

---

## 3. Pre-Edit Blast Radius Check (4 Steps)

Before modifying shared code:
1. **Identify shared boundaries**: check whether the target symbol lives in a shared helper, backdrop, presenter, theme/brush table, `Header`/`Layers` container, window chrome, input/focus/scroll router, IR lowering pass, or shared backend codegen template.
2. **Enumerate every caller**: grep the repository for all references to that type, function, template macro, or style key, separating the target scene from every non-target scene.
3. **Lock existing defaults**: if any non-target caller relies on current defaults (margins, spacing, opacity, brushes, event bubbling, focus policy), do not overwrite those defaults in place.
4. **Isolate the customization**: add an optional parameter, enum preset, dedicated style key, or scoped branch so non-target callers retain identical code paths and rendering output.

---

## 4. Desktop High-Risk Interaction Checklist

When touching WinUI 3, SwiftUI, GTK, Qt 6, or GPUI backends, verify every applicable item:

- [ ] **Fullscreen & window restore**: entering/exiting fullscreen, maximize/restore, and DPI scale changes restore content bounds, title-bar height, and safe-area insets cleanly.
- [ ] **Title-bar drag regions & caption insets**: non-interactive title-bar space remains draggable and double-click maximizable; interactive buttons do not fight drag rects; caption insets avoid overlap or crowding in both light and dark themes across scale factors.
- [ ] **Immersive mode & overlays**: entering and leaving immersive or overlay states leaves no stale zero margins, hidden headers, or broken z-order.
- [ ] **Scroll-wheel pass-through & nested scrolling**: wheel events inside lists, popovers, menus, and media overlays neither leak unexpectedly to background pages nor break outer scrolling.
- [ ] **Layout-time write-back guards**: any property update triggered inside layout/measure/size callbacks has convergence thresholds and re-entrancy guards to prevent infinite relayout jitter.
- [ ] **Keyboard focus & shortcuts**: opening and closing popovers/menus restores focus properly; `Esc` dismissal, `Tab` traversal, arrow keys, and global shortcuts are neither swallowed nor misrouted.
- [ ] **Light/dark overlay legibility**: menus, popovers, dialogs, and suggestion dropdowns maintain crisp contrast, borders, and surface opacity across light theme, dark theme, and busy backgrounds.

---

## 5. Post-Task Watchdog Audit SOP

Follow all three steps strictly before ending a task, committing, or merging.

### Step 1: Run the Static Impact Scanner
Run from the repository root:

```sh
node scripts/bern-watchdog.mjs audit
```

For committed changes (for example on a feature branch before merge or release):

```sh
node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
```

Read every changed file, shared-surface hit, and `CRITICAL` / `HIGH` / `MEDIUM` warning in the report.

### Step 2: Run the 6-Dimension Cold-Start Blind Audit
- **If your environment supports subagents**: launch an independent read-only review subagent (`Role: "Bern Watchdog Auditor"`) with the repository path, brief task goal, full Step 1 Watchdog report, and instructions to inspect the complete `git diff` (or `git diff <range>`).
- **If your environment does not support subagents**: perform the exact same 6-dimension audit directly and record `file:line` evidence for every dimension.

Required 6 audit dimensions:
1. **Shared class / global default style / margin pollution**: verify no unisolated mutations to shared backdrops, presenters, themes, `Header`/`Layers` default margins/spacing, or shared template defaults.
2. **Full caller trace & non-target regression analysis**: enumerate all callers of modified symbols and trace visual/behavioral impact on non-target controls (`PopoverButton`, light/dark `Menu`, standard overlay headers, dialogs, etc.).
3. **Desktop high-risk interactions**: check window/fullscreen transitions, title-bar drag regions, immersive mode, focus/shortcuts, scroll pass-through, layout write-back guards, and light/dark overlay legibility.
4. **Seven-backend parity & bilingual doc sync**: verify parity across affected backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`) and confirm paired English and Simplified Chinese docs are updated (`cargo test -p bern --test docs`).
5. **Native control boundary & repo hygiene**: confirm `bern-keep-native` compliance (no custom-drawn replacements for native system controls) and zero leaked application names or machine-specific local paths in code, comments, tests, docs, or commit messages.
6. **Final verdict & evidence**: issue one explicit verdict—`PASS`, `WARN`, or `FAIL`—backed by concrete `file:line` references (and actionable remediation steps for any `WARN`/`FAIL`).

### Step 3: Gate Enforcement & Cleanup
- **`FAIL` verdict or `CRITICAL` scanner finding**: **do not finish, commit, or merge**. Fix the root cause and re-run Steps 1 and 2 until cleared (or present the exact trade-off and obtain user approval).
- **`PASS` or `WARN` verdict**: ready to proceed. Your final reply to the user must be complete and self-contained (stating root cause, changes made, scope, and verification status) with a concise Watchdog audit summary appended (verdict, audited areas, and any remaining `WARN` notes) — especially after a `Stop`-hook continuation, never reply with only a bare "Watchdog passed" stub that drops the main explanation.
- **Subagent cleanup**: once the audit is complete and no follow-up questions remain, close the read-only `Bern Watchdog Auditor` subagent.
