#!/usr/bin/env bash
# Format (or check formatting of) every first-party Rust workspace and
# standalone crate in the repository, skipping vendored third-party crates.
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/.." && pwd)"

if [[ "${1:-}" == "--" ]]; then
  shift
fi

manifests=(
  "Cargo.toml"
  "crates/bern-gtk/Cargo.toml"
  "crates/bern-gpui/Cargo.toml"
  "crates/bern-gpui-md3e/Cargo.toml"
  "benchmarks/apps/gpui/Cargo.toml"
  "benchmarks/apps/dioxus/Cargo.toml"
  "benchmarks/apps/tauri/Cargo.toml"
)

for manifest in "${manifests[@]}"; do
  if [[ $# -gt 0 ]]; then
    cargo fmt --manifest-path "$repo_root/$manifest" -- "$@"
  else
    cargo fmt --manifest-path "$repo_root/$manifest"
  fi
done

# `benchmarks/apps/exact/data/Cargo.toml` inherits workspace fields from the
# generated `.exact/shells/Cargo.toml` shell when exact benchmarks are unpacked;
# on a clean checkout, invoke `rustfmt` directly on its crate sources.
exact_manifest="$repo_root/benchmarks/apps/exact/data/Cargo.toml"
if [[ -f "$repo_root/benchmarks/apps/exact/.exact/shells/Cargo.toml" ]]; then
  if [[ $# -gt 0 ]]; then
    cargo fmt --manifest-path "$exact_manifest" -- "$@"
  else
    cargo fmt --manifest-path "$exact_manifest"
  fi
else
  rustfmt --edition 2024 "$@" "$repo_root/benchmarks/apps/exact/data/src/lib.rs"
fi
