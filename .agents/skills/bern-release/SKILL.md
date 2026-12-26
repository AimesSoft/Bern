---
name: bern-release
description: Automated release sizing (patch vs. minor), manifest version syncing, and bilingual release notes workflow for Bern. Load whenever preparing, sizing, or publishing a new release of Bern.
---

# Bern Release Sizing & Publishing Workflow

Every Bern release updates all workspace and standalone runtime crates together at one exact version (`=x.y.z`), ships a bilingual release note in `.github/releases/v<version>.md`, and triggers `.github/workflows/release.yml` via an annotated `v<version>` tag on `master`.

## 1. Automatic Patch vs. Minor Version Selection

When asked to publish a new Bern release **without** an explicit version number from the user, **do not stop to ask whether to cut a patch or minor version**—evaluate the unreleased scope automatically:

1. Run the repository release analyzer from the latest `origin/master`:
   ```sh
   python3 .github/scripts/release-plan.py --json
   ```
2. Review both the quantitative report and the semantic meaning of every commit since the last `vX.Y.Z` tag:
   - **Choose a Minor release (`0.(x+1).0`, 中版本)** when **any** of the following holds:
     1. **Breaking changes** to application-facing `bern` DSL syntax, protocol/engine macros, `Bern.toml` schema, or `IR_VERSION` in `crates/bern-ir`.
     2. **New architecture or subsystem**: a new UI backend (`crates/bern-backend-*`), a new first-party crate (`crates/bern-*/Cargo.toml`), a new top-level `bern` CLI subcommand, or a new embedded runtime subsystem.
     3. **Milestone multi-pillar feature volume**: 3 or more new built-in UI components in `bern-ir`, 3 or more cross-backend feature pillars totaling `>= 4,500` core implementation lines, or `>= 30,000` core implementation lines added (excluding tests, docs, examples, benchmarks, and `vendor/`).
   - **Choose a Patch release (`0.x.(y+1)`, 小版本)** otherwise:
     - Bug fixes, regression fixes, performance and binary-size optimizations, packaging/CI/watchdog improvements, documentation updates, and backward-compatible incremental additions (such as 1–2 optional component properties or runtime helper functions).
3. If the user explicitly names a target version (for example `0.8.0` or `0.7.5`), honor the user's explicit version.

## 2. Atomic Version Sync Across All Manifests

Never hand-edit only root `Cargo.toml`. Sync every workspace crate, standalone runtime crate (`bern-gtk`, `bern-gpui`, `bern-gpui-md3e`), and `bern-kit.toml` together:

```sh
python3 .github/scripts/release-plan.py --bump <version>
cargo update --workspace
```

## 3. Bilingual Release Notes (`.github/releases/v<version>.md`)

`release.yml` fails if `.github/releases/v<version>.md` is missing. Follow these strict rules:
1. **English first, Simplified Chinese second**, separated by a standalone `---` horizontal rule (`# Bern <version>` at the top of each half).
2. Summarize user-visible capabilities, platform/backend improvements, performance wins, and tooling fixes clearly by theme—do not paste raw commit logs.
3. **Zero application names or local paths**: never mention any specific internal or third-party application built with Bern anywhere in release notes, commits, or PR descriptions.
4. Verify alignment before committing:
   ```sh
   python3 .github/scripts/release-plan.py --verify <version>
   python3 .github/scripts/publish-crates.py --dry-run
   node scripts/bern-watchdog.mjs audit
   ```

## 4. Merging & Tagging

1. Open and merge the release PR (`发布 Bern <version>`) into `master` once CI passes.
2. Tag the merged `master` commit with an annotated tag `v<version>` (`git tag -a v<version> <merge_sha> -m "Bern <version>"`) and push `refs/tags/v<version>` to `origin` so `.github/workflows/release.yml` builds signed/cross-platform CLI archives, creates the GitHub Release, and publishes all crates to crates.io.
