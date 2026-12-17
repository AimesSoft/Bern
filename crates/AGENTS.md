# Bern `crates/` Guardrails

> [!IMPORTANT]
> **YOU ARE EDITING BERN CORE / COMPILER / RUNTIME / BACKEND SOURCE.**
> Before finishing any edit under `crates/`, you MUST run `node scripts/bern-watchdog.mjs audit` and complete the 6-dimension anti-regression blind audit (`Bern Watchdog Auditor`). See [`../AGENTS.md`](../AGENTS.md).

## Mandatory Pre-Edit & Post-Edit Rules
1. **Enumerate every caller first (Blast Radius Check)**: before touching any shared helper, Backdrop (`ThemedAcrylicBackdrop`, `TintOpacity`/`LuminosityOpacity`), Presenter (`PresenterTheme`, `ThemeMenu`), `Header`/`Layers` default margins or spacing, Window/Fullscreen/TitleBar drag region, Focus, or Scroll/Input router, list all callers in the repo and isolate scene-specific behavior with explicit parameters or presets.
2. **Keep native controls (`bern-keep-native`)**: do not replace system controls or native navigation/window chrome with custom-drawn workarounds.
3. **Check seven-backend parity & hygiene**: verify `swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, and `web` where applicable, sync bilingual docs, and never introduce any specific application name or local path.
4. **Run Watchdog before finishing**:
   ```sh
   node scripts/bern-watchdog.mjs audit
   ```
   Complete the 6-dimension blind audit (`PASS` / `WARN` / `FAIL`); any `CRITICAL` finding or `FAIL` verdict blocks finishing or merging.

Full rules and regression post-mortems: [`../AGENTS.md`](../AGENTS.md) and [`../.agents/skills/bern-regression-guard/SKILL.md`](../.agents/skills/bern-regression-guard/SKILL.md).
