**English** · [简体中文](../zh-CN/Topics/Backend-Audit.md)

# Backend & GPUI Kit Conformance Audit (`bern audit`)

While `scripts/bern-watchdog.mjs` guards incremental Git diffs against regressions, `bern audit` (powered by the `bern-audit` crate) performs a **full-surface conformance scan** over any built-in Bern backend or third-party GPUI kit crate, pinpointing missing capabilities and contract defects down to `file:line`.

## Four-layer audit pipeline (L0–L3)

| Layer | Scope | What it detects |
| --- | --- | --- |
| **L0 — Canonical Spec** | `bern-ir::spec::COMPONENTS` + `bern-target-api::feature::ALL` | Single source of truth covering every built-in component, property, keyword variant, action rule, motion/placement prop, feature flag, and the 15 GPUI kit domains |
| **L1 — Static & AST Honesty** | `TargetDescriptor`, backend sources, `bern-kit.toml`, `syn` AST | Missing components/features, missing or delegated GPUI kit domains, `bern-kit.toml` vs `delegate_gpui_kit!` drift, `todo!()` / empty stubs, unconsumed or discarded `*Props` fields, interactive controls missing `Control` registration, hardcoded hex colors, native boundary signals, and local path leaks |
| **L2 — Synthetic Kitchen-Sink** | Auto-synthesized `ir::Application` | Positive `Target::check` on supported subsets, reverse unsupported-component probes (catching silent drops), `Target::generate_with` verification, and optional real `--compile` (`cargo check`) |
| **L3 — Offscreen Runtime Probe** | GPUI targets & GPUI kits (`--runtime`) | Offscreen launch (`BERN_WINDOW_OFFSCREEN=1`, `BERN_MOTION=reduce`) in both `BERN_APPEARANCE=light` and `dark`, IPC `window.list` / `ui.inspect`, `BERN_LAYOUT_DUMP` 0×0 collapse checks, interactive `ui.activate` / `ui.set_bool` / `ui.edit` state round-trips, and Light vs. Dark PNG screenshot contrast checks |

## CLI usage

```bash
# Audit all registered built-in backends (L0-L2 summary table)
bern audit

# Audit one specific built-in target (text / json / markdown)
bern audit --target qt-linux --format markdown --out audit-qt.md

# Audit a GPUI kit crate directory (built-in MD3E or third-party kit)
bern audit --kit crates/bern-gpui-md3e

# Include real L2 compiler checks and L3 offscreen runtime probe
bern audit --kit crates/bern-gpui-md3e --compile --runtime

# Save a baseline snapshot and fail CI if coverage drops or new defects appear
bern audit --kit crates/bern-gpui-md3e --write-baseline audit-baseline.json
bern audit --kit crates/bern-gpui-md3e --baseline audit-baseline.json
```

## Using `bern-audit` inside a third-party kit's `cargo test`

Third-party GPUI kit crates can depend on `bern-audit` as a dev-dependency and enforce conformance in CI:

```rust
use bern_audit::{ConformancePolicy, assert_kit_conformance};
use std::path::Path;

#[test]
fn kit_conforms_to_bern_contract() {
    assert_kit_conformance(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        ConformancePolicy::allow_delegated(),
    );
}
```

Use `ConformancePolicy::strict()` to disallow delegated domains and warnings, or `ConformancePolicy::allow_delegated()` to permit explicit `delegate_gpui_kit!` domains while still blocking stubs, unconsumed `*Props` fields, missing `Control` registrations, manifest mismatches, and path leaks.
