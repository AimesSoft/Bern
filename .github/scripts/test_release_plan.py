#!/usr/bin/env python3
"""Unit tests for .github/scripts/release-plan.py."""

import importlib.util
import pathlib
import tempfile
import unittest

SCRIPT_PATH = pathlib.Path(__file__).resolve().parent / "release-plan.py"
SPEC = importlib.util.spec_from_file_location("release_plan", SCRIPT_PATH)
assert SPEC and SPEC.loader
release_plan = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release_plan)


def base_metrics(**overrides):
    metrics = {
        "commit_count": 6,
        "feat_commits": 1,
        "fix_commits": 4,
        "perf_commits": 1,
        "cross_backend_feat_pillars": 0,
        "total_files_changed": 18,
        "core_files_changed": 10,
        "core_lines_added": 680,
        "core_lines_deleted": 95,
        "backends_touched": ["bern-backend-gtk", "bern-backend-winui3"],
        "breaking_commits": [],
        "ir_version_changed": False,
        "new_crates": [],
        "new_backends": [],
        "new_cli_subcommands": [],
        "new_ir_components": [],
        "new_ir_components_count": 0,
    }
    metrics.update(overrides)
    return metrics


class ReleasePlanTests(unittest.TestCase):
    def test_routine_fixes_and_incremental_props_recommend_patch(self):
        decision = release_plan.classify_metrics(
            (0, 7, 4),
            base_metrics(commit_count=12, core_lines_added=2400, cross_backend_feat_pillars=1),
        )
        self.assertEqual(decision["recommended_bump"], "patch")
        self.assertEqual(decision["recommended_version"], "0.7.5")

    def test_large_perf_overhaul_without_new_subsystems_stays_patch(self):
        decision = release_plan.classify_metrics(
            (0, 7, 0),
            base_metrics(
                commit_count=27,
                perf_commits=8,
                core_lines_added=24000,
                cross_backend_feat_pillars=0,
            ),
        )
        self.assertEqual(decision["recommended_bump"], "patch")
        self.assertEqual(decision["recommended_version"], "0.7.1")

    def test_new_crate_or_backend_recommends_minor(self):
        decision = release_plan.classify_metrics(
            (0, 6, 2),
            base_metrics(
                new_crates=["bern-backend-qt", "bern-audit"],
                new_backends=["bern-backend-qt"],
            ),
        )
        self.assertEqual(decision["recommended_bump"], "minor")
        self.assertEqual(decision["recommended_version"], "0.7.0")

    def test_breaking_or_ir_version_change_recommends_minor(self):
        decision = release_plan.classify_metrics(
            (0, 7, 4),
            base_metrics(ir_version_changed=True),
        )
        self.assertEqual(decision["recommended_bump"], "minor")
        self.assertEqual(decision["recommended_version"], "0.8.0")

    def test_multi_pillar_feature_milestone_recommends_minor(self):
        decision = release_plan.classify_metrics(
            (0, 3, 7),
            base_metrics(cross_backend_feat_pillars=3, core_lines_added=10660),
        )
        self.assertEqual(decision["recommended_bump"], "minor")
        self.assertEqual(decision["recommended_version"], "0.4.0")

    def test_bump_and_verify_sync_all_manifests(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            (root / "crates/bern-gtk").mkdir(parents=True)
            (root / "crates/bern-gpui").mkdir(parents=True)
            (root / "crates/bern-gpui-md3e").mkdir(parents=True)
            (root / ".github/releases").mkdir(parents=True)

            (root / "Cargo.toml").write_text(
                '[workspace.package]\nversion = "0.7.4"\n\n'
                '[workspace.dependencies]\n'
                'bern = { version = "=0.7.4", path = "crates/bern" }\n'
                'bern-ffi = { version = "=0.7.4", path = "crates/bern-ffi" }\n',
                encoding="utf-8",
            )
            (root / "crates/bern-gtk/Cargo.toml").write_text(
                '[package]\nname = "bern-gtk"\nversion = "0.7.4"\n\n'
                '[dependencies]\n'
                'bern-ffi = { version = "=0.7.4", path = "../bern-ffi" }\n',
                encoding="utf-8",
            )
            (root / "crates/bern-gpui/Cargo.toml").write_text(
                '[package]\nname = "bern-gpui"\nversion = "0.7.4"\n',
                encoding="utf-8",
            )
            (root / "crates/bern-gpui-md3e/Cargo.toml").write_text(
                '[package]\nname = "bern-gpui-md3e"\nversion = "0.7.4"\n',
                encoding="utf-8",
            )
            (root / "crates/bern-gpui-md3e/bern-kit.toml").write_text(
                'id = "md3e"\nversion = "0.7.4"\n',
                encoding="utf-8",
            )
            (root / ".github/releases/v0.7.5.md").write_text(
                "# Bern 0.7.5\n\n## Fixes\n- Fixed registry pin.\n\n---\n\n# Bern 0.7.5\n\n## 修复\n- 修复版本锁定。\n",
                encoding="utf-8",
            )

            release_plan.bump_versions(root, "0.7.5")
            self.assertEqual(release_plan.verify_versions(root, "0.7.5"), [])


if __name__ == "__main__":
    unittest.main()
