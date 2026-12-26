#!/usr/bin/env python3
"""Analyze unreleased Bern changes, recommend patch vs. minor bump, and sync versions.

Usage:
  python3 .github/scripts/release-plan.py [--since v0.7.4] [--to HEAD] [--json]
      Inspect commits and structural diffs since the base tag and recommend
      either a patch bump (0.x.(y+1)) or a minor bump (0.(x+1).0).

  python3 .github/scripts/release-plan.py --bump <version>
      Atomically update every Bern manifest (root workspace, bern-gtk,
      bern-gpui, bern-gpui-md3e, and bern-kit.toml) to <version>.

  python3 .github/scripts/release-plan.py --verify <version>
      Verify that every Bern manifest (and optional .github/releases/v<version>.md)
      is aligned at <version> with no stale internal `=old` version pins.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import re
import subprocess
import sys
from typing import Any

VERSION_RE = re.compile(r"^(\d+)\.(\d+)\.(\d+)$")
TAG_RE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")
BREAKING_SUBJECT_RE = re.compile(
    r"(^[a-z]+(?:\([^)]+\))?!:)|(\bBREAKING[ -]CHANGE\b)|(破坏性变更|不兼容变更)",
    re.IGNORECASE | re.MULTILINE,
)
FEAT_SUBJECT_RE = re.compile(
    r"^(feat(?:\([^)]+\))?:|新增|支持|引入|add\b|introduce\b)",
    re.IGNORECASE,
)
FIX_SUBJECT_RE = re.compile(
    r"^(fix(?:\([^)]+\))?:|修复|修正)",
    re.IGNORECASE,
)
PERF_SUBJECT_RE = re.compile(
    r"^(perf(?:\([^)]+\))?:|优化)",
    re.IGNORECASE,
)

STANDALONE_MANIFESTS = [
    "crates/bern-gtk/Cargo.toml",
    "crates/bern-gpui/Cargo.toml",
    "crates/bern-gpui-md3e/Cargo.toml",
]
KIT_MANIFEST = "crates/bern-gpui-md3e/bern-kit.toml"


def repo_root() -> pathlib.Path:
    return pathlib.Path(__file__).resolve().parents[2]


def git(root: pathlib.Path, *args: str) -> str:
    return subprocess.check_output(["git", "-C", str(root), *args], text=True)


def parse_version(text: str) -> tuple[int, int, int]:
    cleaned = text.strip().lstrip("v")
    match = VERSION_RE.match(cleaned)
    if not match:
        raise ValueError(f"invalid X.Y.Z version: {text!r}")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def workspace_version(root: pathlib.Path) -> str:
    cargo_toml = (root / "Cargo.toml").read_text(encoding="utf-8")
    in_ws_pkg = False
    for line in cargo_toml.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_ws_pkg = stripped == "[workspace.package]"
            continue
        if in_ws_pkg:
            m = re.match(r'^version\s*=\s*"([^"]+)"', stripped)
            if m:
                return m.group(1)
    raise RuntimeError("could not find [workspace.package].version in Cargo.toml")


def latest_release_tag(root: pathlib.Path, to_rev: str) -> str:
    tags_out = git(root, "tag", "--merged", to_rev, "--list", "v[0-9]*.[0-9]*.[0-9]*")
    candidates: list[tuple[tuple[int, int, int], str]] = []
    for raw in tags_out.splitlines():
        tag = raw.strip()
        m = TAG_RE.match(tag)
        if m:
            ver = (int(m.group(1)), int(m.group(2)), int(m.group(3)))
            candidates.append((ver, tag))
    if not candidates:
        raise RuntimeError(f"no vX.Y.Z release tag reachable from {to_rev}")
    # If `to_rev` itself sits directly on the latest tag (e.g. auditing a past
    # tag), step back to the previous release tag when available.
    candidates.sort()
    latest_tag = candidates[-1][1]
    to_commit = git(root, "rev-parse", f"{to_rev}^{{commit}}").strip()
    tag_commit = git(root, "rev-parse", f"{latest_tag}^{{commit}}").strip()
    if to_commit == tag_commit and len(candidates) >= 2:
        return candidates[-2][1]
    return latest_tag


def is_core_implementation_path(path: str) -> bool:
    if "/vendor/" in path or path.startswith("vendor/"):
        return False
    if path.startswith(("Docs/", "examples/", "benchmarks/", ".github/", ".agents/", "scripts/")):
        return False
    if "/tests/" in path or path.endswith(("_test.rs", ".test.mjs", "Cargo.lock")):
        return False
    if path.endswith((".md", ".svg", ".png", ".jpg", ".jpeg", ".webp", ".ico")):
        return False
    return path.startswith("crates/")


def classify_metrics(
    base_version: tuple[int, int, int],
    metrics: dict[str, Any],
) -> dict[str, Any]:
    """Decide patch vs. minor bump from structural and volume metrics."""
    maj, min_v, pat = base_version
    patch_ver = f"{maj}.{min_v}.{pat + 1}"
    minor_ver = f"{maj}.{min_v + 1}.0"

    minor_reasons: list[str] = []
    patch_notes: list[str] = []

    if metrics["breaking_commits"]:
        minor_reasons.append(
            f"breaking change markers in {len(metrics['breaking_commits'])} commit(s): "
            + "; ".join(metrics["breaking_commits"][:3])
        )
    if metrics["ir_version_changed"]:
        minor_reasons.append("IR_VERSION changed in crates/bern-ir (schema boundary change)")
    if metrics["new_crates"]:
        minor_reasons.append(
            "new first-party crate(s) added: " + ", ".join(metrics["new_crates"])
        )
    if metrics["new_backends"]:
        minor_reasons.append(
            "new UI backend crate(s) added: " + ", ".join(metrics["new_backends"])
        )
    if metrics["new_cli_subcommands"]:
        minor_reasons.append(
            "new top-level `bern` CLI subcommand(s): "
            + ", ".join(metrics["new_cli_subcommands"])
        )
    if metrics["new_ir_components_count"] >= 3:
        minor_reasons.append(
            f"{metrics['new_ir_components_count']} new built-in UI components added to bern-ir"
        )
    if metrics["core_lines_added"] >= 30_000:
        minor_reasons.append(
            f"large core implementation volume (+{metrics['core_lines_added']} core lines across "
            f"{metrics['core_files_changed']} files, >= 30,000 threshold)"
        )
    if metrics["cross_backend_feat_pillars"] >= 3 and metrics["core_lines_added"] >= 4_500:
        minor_reasons.append(
            f"{metrics['cross_backend_feat_pillars']} cross-backend feature pillars with "
            f"+{metrics['core_lines_added']} core lines (>= 3 pillars and >= 4,500 core lines)"
        )

    if minor_reasons:
        bump = "minor"
        recommended = minor_ver
        reasons = minor_reasons
    else:
        bump = "patch"
        recommended = patch_ver
        patch_notes.append(
            f"{metrics['commit_count']} commit(s), +{metrics['core_lines_added']}/"
            f"-{metrics['core_lines_deleted']} core implementation lines across "
            f"{metrics['core_files_changed']} core file(s)"
        )
        patch_notes.append(
            "no breaking markers, IR_VERSION bump, new first-party crates/backends, "
            "or multi-pillar milestone threshold triggered"
        )
        reasons = patch_notes

    return {
        "recommended_bump": bump,
        "recommended_version": recommended,
        "patch_candidate": patch_ver,
        "minor_candidate": minor_ver,
        "reasons": reasons,
    }


def analyze_range(root: pathlib.Path, since_tag: str, to_rev: str) -> dict[str, Any]:
    rev_range = f"{since_tag}..{to_rev}"
    base_tuple = parse_version(since_tag)

    raw_log = git(
        root,
        "log",
        "--no-merges",
        "--format=%h%x1f%s%x1f%b%x1e",
        rev_range,
    )
    commits: list[dict[str, str]] = []
    breaking_commits: list[str] = []
    feat_commits = 0
    fix_commits = 0
    perf_commits = 0

    for record in raw_log.split("\x1e"):
        record = record.strip()
        if not record:
            continue
        parts = record.split("\x1f")
        sha = parts[0].strip()
        subject = parts[1].strip() if len(parts) > 1 else ""
        body = parts[2].strip() if len(parts) > 2 else ""
        if re.match(r"^(发布 Bern|Release Bern)\s+\d+\.\d+\.\d+", subject, re.IGNORECASE):
            continue
        commits.append({"sha": sha, "subject": subject})
        combined = f"{subject}\n{body}"
        if BREAKING_SUBJECT_RE.search(combined):
            breaking_commits.append(f"{sha} {subject}")
        if FEAT_SUBJECT_RE.search(subject):
            feat_commits += 1
        elif FIX_SUBJECT_RE.search(subject):
            fix_commits += 1
        elif PERF_SUBJECT_RE.search(subject):
            perf_commits += 1

    # Count cross-backend feature pillars: feature commits touching >= 4 backends or bern-ir + >= 3 backends.
    cross_backend_feat_pillars = 0
    for c in commits:
        if not FEAT_SUBJECT_RE.search(c["subject"]):
            continue
        files = git(root, "show", "--pretty=format:", "--name-only", c["sha"]).splitlines()
        backends = {
            m.group(1)
            for f in files
            if (m := re.match(r"^crates/(bern-backend-[^/]+)/", f))
        }
        touches_ir = any(f.startswith("crates/bern-ir/") for f in files)
        if len(backends) >= 4 or (touches_ir and len(backends) >= 3):
            cross_backend_feat_pillars += 1

    # Core implementation diff stats
    numstat = git(root, "diff", "--numstat", rev_range).splitlines()
    core_add = 0
    core_del = 0
    core_files = 0
    total_files = 0
    backends_touched: set[str] = set()

    for line in numstat:
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        total_files += 1
        add_s, del_s, path = parts
        if m := re.match(r"^crates/(bern-backend-[^/]+)/", path):
            backends_touched.add(m.group(1))
        if add_s == "-" or del_s == "-":
            continue
        if is_core_implementation_path(path):
            core_files += 1
            core_add += int(add_s)
            core_del += int(del_s)

    # New first-party crates (excluding vendored third-party directories)
    added_manifests = git(
        root,
        "diff",
        "--name-only",
        "--diff-filter=A",
        rev_range,
        "--",
        "crates/*/Cargo.toml",
    ).splitlines()
    new_crates = sorted(
        pathlib.PurePosixPath(p).parent.name
        for p in added_manifests
        if p.strip() and "/vendor/" not in p
    )
    new_backends = [c for c in new_crates if c.startswith("bern-backend-")]

    # IR_VERSION change check
    ir_diff = git(root, "diff", "-U0", rev_range, "--", "crates/bern-ir/").splitlines()
    ir_version_changed = any(
        line.startswith(("+", "-"))
        and not line.startswith(("+++", "---"))
        and "pub const IR_VERSION" in line
        for line in ir_diff
    )

    # New built-in UI components added in crates/bern-ir/src/spec.rs
    spec_diff = git(
        root, "diff", "-U0", rev_range, "--", "crates/bern-ir/src/spec.rs"
    ).splitlines()
    added_components: set[str] = set()
    removed_components: set[str] = set()
    comp_re = re.compile(r'ComponentSpec\s*\{\s*name:\s*"([A-Z][A-Za-z0-9]*)"')
    for line in spec_diff:
        if line.startswith("+") and not line.startswith("+++"):
            if m := comp_re.search(line):
                added_components.add(m.group(1))
        elif line.startswith("-") and not line.startswith("---"):
            if m := comp_re.search(line):
                removed_components.add(m.group(1))
    net_new_components = sorted(added_components - removed_components)

    # New top-level CLI subcommands in crates/bern-cli/src/main.rs
    cli_diff = git(
        root, "diff", "-U0", rev_range, "--", "crates/bern-cli/src/main.rs"
    ).splitlines()
    cmd_re = re.compile(r'"([a-z][a-z0-9_-]*)"\s*=>')
    known_cmds = {
        "new",
        "check",
        "build",
        "run",
        "package",
        "doctor",
        "ir",
        "eject",
        "audit",
        "help",
        "version",
    }
    added_cmds: set[str] = set()
    removed_cmds: set[str] = set()
    for line in cli_diff:
        if line.startswith("+") and not line.startswith("+++"):
            for m in cmd_re.finditer(line):
                cand = m.group(1)
                if cand not in known_cmds and "command" in line:
                    added_cmds.add(cand)
        elif line.startswith("-") and not line.startswith("---"):
            for m in cmd_re.finditer(line):
                removed_cmds.add(m.group(1))
    new_cli_subcommands = sorted(added_cmds - removed_cmds)

    metrics: dict[str, Any] = {
        "commit_count": len(commits),
        "feat_commits": feat_commits,
        "fix_commits": fix_commits,
        "perf_commits": perf_commits,
        "cross_backend_feat_pillars": cross_backend_feat_pillars,
        "total_files_changed": total_files,
        "core_files_changed": core_files,
        "core_lines_added": core_add,
        "core_lines_deleted": core_del,
        "backends_touched": sorted(backends_touched),
        "breaking_commits": breaking_commits,
        "ir_version_changed": ir_version_changed,
        "new_crates": new_crates,
        "new_backends": new_backends,
        "new_cli_subcommands": new_cli_subcommands,
        "new_ir_components": net_new_components,
        "new_ir_components_count": len(net_new_components),
    }

    decision = classify_metrics(base_tuple, metrics)
    return {
        "current_workspace_version": workspace_version(root),
        "since_tag": since_tag,
        "to_rev": to_rev,
        **decision,
        "metrics": metrics,
        "commits": commits,
    }


def replace_manifest_versions(text: str, new_version: str, *, is_kit: bool = False) -> str:
    if is_kit:
        updated, count = re.subn(
            r'(?m)^(version\s*=\s*")(\d+\.\d+\.\d+)(")',
            rf"\g<1>{new_version}\3",
            text,
            count=1,
        )
        if count != 1:
            raise RuntimeError("failed to update version in bern-kit.toml")
        return updated

    lines = text.splitlines(keepends=True)
    section = ""
    out: list[str] = []
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            section = stripped
            out.append(line)
            continue
        if section in ("[package]", "[workspace.package]"):
            line = re.sub(
                r'^(\s*version\s*=\s*")(\d+\.\d+\.\d+)(")',
                rf"\g<1>{new_version}\3",
                line,
            )
        if re.match(r"^\s*bern(?:-[a-z0-9_]+)?\s*=\s*\{", line):
            line = re.sub(
                r'(version\s*=\s*"=?)(\d+\.\d+\.\d+)(")',
                rf'\g<1>{new_version}\3',
                line,
            )
            # Keep exact `=version` pinning on internal Bern crate dependencies.
            line = re.sub(
                rf'(version\s*=\s*")({re.escape(new_version)})(")',
                r'\g<1>=\2\3',
                line,
            )
        out.append(line)
    return "".join(out)


def bump_versions(root: pathlib.Path, target_version: str) -> list[str]:
    parse_version(target_version)
    touched: list[str] = []
    targets = [("Cargo.toml", False)] + [(p, False) for p in STANDALONE_MANIFESTS]
    if (root / KIT_MANIFEST).is_file():
        targets.append((KIT_MANIFEST, True))

    for rel, is_kit in targets:
        path = root / rel
        before = path.read_text(encoding="utf-8")
        after = replace_manifest_versions(before, target_version, is_kit=is_kit)
        if after != before:
            path.write_text(after, encoding="utf-8")
        touched.append(rel)
    return touched


def verify_versions(root: pathlib.Path, expected_version: str) -> list[str]:
    parse_version(expected_version)
    errors: list[str] = []
    ws_ver = workspace_version(root)
    if ws_ver != expected_version:
        errors.append(f"Cargo.toml [workspace.package].version is {ws_ver}, expected {expected_version}")

    for rel in ["Cargo.toml", *STANDALONE_MANIFESTS]:
        text = (root / rel).read_text(encoding="utf-8")
        for lineno, line in enumerate(text.splitlines(), 1):
            if re.match(r"^\s*bern(?:-[a-z0-9_]+)?\s*=\s*\{", line):
                m = re.search(r'version\s*=\s*"([^"]+)"', line)
                if m and m.group(1) != f"={expected_version}":
                    errors.append(
                        f"{rel}:{lineno}: expected version = \"={expected_version}\", found {m.group(1)!r}"
                    )
        if rel != "Cargo.toml":
            m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', text)
            if not m or m.group(1) != expected_version:
                errors.append(
                    f"{rel}: [package].version is {m.group(1) if m else None!r}, expected {expected_version}"
                )

    kit_path = root / KIT_MANIFEST
    if kit_path.is_file():
        kit_text = kit_path.read_text(encoding="utf-8")
        m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', kit_text)
        if not m or m.group(1) != expected_version:
            errors.append(
                f"{KIT_MANIFEST}: version is {m.group(1) if m else None!r}, expected {expected_version}"
            )

    notes_path = root / ".github" / "releases" / f"v{expected_version}.md"
    if notes_path.is_file():
        notes = notes_path.read_text(encoding="utf-8")
        parts = re.split(r"(?m)^---\s*$", notes)
        if len(parts) < 2:
            errors.append(
                f".github/releases/v{expected_version}.md must contain English first, a `---` separator, and Simplified Chinese second"
            )
        else:
            en_part, zh_part = parts[0], parts[1]
            if re.search(r"[\u4e00-\u9fff]", en_part.splitlines()[0] if en_part.strip() else ""):
                errors.append(
                    f".github/releases/v{expected_version}.md must place the English section before Simplified Chinese"
                )
            if not re.search(r"[\u4e00-\u9fff]", zh_part):
                errors.append(
                    f".github/releases/v{expected_version}.md second section must contain Simplified Chinese notes"
                )
    return errors


def format_human_report(plan: dict[str, Any]) -> str:
    m = plan["metrics"]
    label = (
        "MINOR (中版本)" if plan["recommended_bump"] == "minor" else "PATCH (小版本)"
    )
    lines = [
        f"Base tag:             {plan['since_tag']} (workspace: {plan['current_workspace_version']})",
        f"Target range:         {plan['since_tag']}..{plan['to_rev']}",
        f"Recommended bump:     {label} -> v{plan['recommended_version']}",
        f"Candidates:           patch=v{plan['patch_candidate']}, minor=v{plan['minor_candidate']}",
        "",
        "Reasons:",
    ]
    for reason in plan["reasons"]:
        lines.append(f"  - {reason}")
    lines.extend(
        [
            "",
            "Quantitative summary:",
            f"  - Commits:          {m['commit_count']} (feat={m['feat_commits']}, fix={m['fix_commits']}, perf={m['perf_commits']})",
            f"  - Core diff:        +{m['core_lines_added']} / -{m['core_lines_deleted']} across {m['core_files_changed']} core file(s) ({m['total_files_changed']} total files)",
            f"  - Backends touched: {', '.join(m['backends_touched']) if m['backends_touched'] else 'none'}",
            f"  - New crates:       {', '.join(m['new_crates']) if m['new_crates'] else 'none'}",
            f"  - New components:   {', '.join(m['new_ir_components']) if m['new_ir_components'] else 'none'}",
            f"  - Cross-end pillars:{m['cross_backend_feat_pillars']}",
        ]
    )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=pathlib.Path, default=repo_root())
    parser.add_argument("--since", help="Base release tag (default: latest vX.Y.Z tag)")
    parser.add_argument("--to", default="HEAD", help="Target revision (default: HEAD)")
    parser.add_argument("--json", action="store_true", help="Emit JSON analysis output")
    parser.add_argument("--bump", metavar="VERSION", help="Update all Bern manifests to VERSION")
    parser.add_argument("--verify", metavar="VERSION", help="Verify all Bern manifests match VERSION")
    args = parser.parse_args(argv)

    root = args.repo.resolve()

    if args.bump:
        touched = bump_versions(root, args.bump.lstrip("v"))
        errors = verify_versions(root, args.bump.lstrip("v"))
        if errors:
            for err in errors:
                print(f"error: {err}", file=sys.stderr)
            return 1
        print(f"Updated {len(touched)} files to {args.bump.lstrip('v')}: {', '.join(touched)}")
        return 0

    if args.verify:
        errors = verify_versions(root, args.verify.lstrip("v"))
        if errors:
            for err in errors:
                print(f"error: {err}", file=sys.stderr)
            return 1
        print(f"Verified Bern manifests at {args.verify.lstrip('v')}")
        return 0

    since = args.since or latest_release_tag(root, args.to)
    plan = analyze_range(root, since, args.to)
    if args.json:
        print(json.dumps(plan, ensure_ascii=False, indent=2))
    else:
        print(format_human_report(plan))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
