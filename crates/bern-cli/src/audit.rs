//! `bern audit`: full-surface backend and GPUI kit conformance auditor (L0-L3).

use crate::{Options, registry};
use bern_audit::{
    AuditReport, AuditSeverity, AuditVerdict, BaselineSnapshot, KitAuditOptions, L2Options,
    ProbeBinarySource, RuntimeProbeConfig, SpecMatrix, audit_kit_crate, audit_target_with_sources,
    compare_with_baseline, load_kit_manifest, run_gpui_runtime_probe, run_l2_target_audit,
};
use bern_target_api::{KitConfig, KitSource, Target, TargetConfig};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AuditFormat {
    Text,
    Json,
    Markdown,
}

fn find_bern_root() -> Option<PathBuf> {
    let mut cur = std::env::current_dir().ok()?;
    loop {
        if cur.join("crates/bern-ir/src/spec.rs").is_file()
            && cur.join("crates/bern-target-api/src/lib.rs").is_file()
        {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

fn backend_source_dirs(bern_root: &Path, ui: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let crates = bern_root.join("crates");
    match ui {
        "swiftui" => dirs.push(crates.join("bern-backend-swiftui")),
        "winui3" => dirs.push(crates.join("bern-backend-winui3")),
        "gtk" => {
            dirs.push(crates.join("bern-backend-gtk"));
            dirs.push(crates.join("bern-gtk"));
        }
        "qt" => dirs.push(crates.join("bern-backend-qt")),
        "gpui" => {
            dirs.push(crates.join("bern-backend-gpui"));
            dirs.push(crates.join("bern-gpui"));
        }
        "gpui-md3e" => {
            dirs.push(crates.join("bern-backend-gpui"));
            dirs.push(crates.join("bern-gpui"));
            dirs.push(crates.join("bern-gpui-md3e"));
        }
        "compose" => dirs.push(crates.join("bern-backend-compose")),
        "web" => dirs.push(crates.join("bern-backend-web")),
        _ => {}
    }
    dirs.into_iter().filter(|d| d.exists()).collect()
}

fn format_report(report: &AuditReport, format: AuditFormat) -> String {
    match format {
        AuditFormat::Text => report.to_terminal_string(),
        AuditFormat::Json => report.to_json_pretty(),
        AuditFormat::Markdown => report.to_markdown(),
    }
}

fn resolve_kit_config_for_runtime(kit_dir: &Path) -> KitConfig {
    let loaded = load_kit_manifest(kit_dir, None);
    if let Some(m) = loaded.manifest {
        if m.id == "md3e" {
            return KitConfig::builtin_md3e();
        }
        if m.id == "default" {
            return KitConfig::builtin_default();
        }
        let canonical = std::fs::canonicalize(kit_dir).unwrap_or_else(|_| kit_dir.to_path_buf());
        let package = kit_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&m.id)
            .to_string();
        return KitConfig {
            name: m.id.clone(),
            package,
            entry: m.entry,
            features: Vec::new(),
            default_features: None,
            source: KitSource::Path { path: canonical },
        };
    }
    let name = kit_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("custom-kit")
        .to_string();
    let canonical = std::fs::canonicalize(kit_dir).unwrap_or_else(|_| kit_dir.to_path_buf());
    KitConfig {
        name: name.clone(),
        package: name.clone(),
        entry: format!("{}::Kit", name.replace('-', "_")),
        features: Vec::new(),
        default_features: None,
        source: KitSource::Path { path: canonical },
    }
}

fn maybe_run_runtime_probe(report: &mut AuditReport, bern_root: Option<&Path>, kit: KitConfig) {
    let Some(root) = bern_root else {
        report.findings.push(bern_audit::AuditFinding::new(
            "RT000",
            bern_audit::AuditSeverity::Warn,
            bern_audit::AuditCategory::Runtime,
            "runtime_probe",
            "cannot locate Bern repository root for --runtime probe; run inside a Bern checkout",
        ));
        report.recompute_verdict();
        return;
    };
    let bern_cli_binary = std::env::current_exe().ok();
    let cargo_target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(root.join("target")));
    let cfg = RuntimeProbeConfig {
        source: ProbeBinarySource::GenerateAndBuild {
            bern_root: root.to_path_buf(),
            kit: Box::new(kit),
            bern_cli_binary,
            cargo_target_dir,
        },
        ..RuntimeProbeConfig::default()
    };
    let res = run_gpui_runtime_probe(&cfg);
    report.extend(res.findings.clone());
    if let Ok(val) = serde_json::to_value(&res) {
        report.metrics.insert("runtime_probe".into(), val);
    }
    report.recompute_verdict();
}

fn check_baseline(report: &AuditReport, baseline_path: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(baseline_path)
        .map_err(|e| format!("cannot read baseline {}: {e}", baseline_path.display()))?;
    let baseline: BaselineSnapshot = serde_json::from_str(&text)
        .map_err(|e| format!("invalid baseline JSON {}: {e}", baseline_path.display()))?;
    let cmp = compare_with_baseline(report, &baseline);
    if cmp.regressed {
        eprintln!(
            "Baseline regressions detected against {}:",
            baseline_path.display()
        );
        for note in &cmp.notes {
            eprintln!("  - {note}");
        }
        return Ok(false);
    }
    eprintln!(
        "Baseline check passed against {} (component delta: {:+}, feature delta: {:+}, new failures: {}, resolved: {})",
        baseline_path.display(),
        cmp.component_delta,
        cmp.feature_delta,
        cmp.new_failures.len(),
        cmp.resolved_failures.len()
    );
    Ok(true)
}

fn write_output(content: &str, out_path: Option<&Path>) -> Result<(), String> {
    if let Some(path) = out_path {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        std::fs::write(path, content)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    } else {
        println!("{content}");
    }
    Ok(())
}

fn audit_single_target(
    target: &dyn Target,
    matrix: &SpecMatrix,
    bern_root: Option<&Path>,
    options: &Options,
) -> AuditReport {
    let desc = target.descriptor();
    let src_dirs = bern_root
        .map(|root| backend_source_dirs(root, desc.ui))
        .unwrap_or_default();
    let mut report = audit_target_with_sources(target, matrix, &src_dirs);

    let platform = desc
        .platforms
        .first()
        .copied()
        .unwrap_or("macos")
        .to_string();
    let mut l2_opts = L2Options {
        target_config: TargetConfig {
            name: desc.id.replace('-', "_"),
            platform,
            ui: Some(desc.ui.to_string()),
            ..TargetConfig::default()
        },
        framework_crates_dir: bern_root.map(|r| r.join("crates")),
        kit: (desc.ui == "gpui-md3e").then(KitConfig::builtin_md3e),
        compile: options.audit_compile,
        cargo_target_dir: std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .or_else(|| bern_root.map(|r| r.join("target"))),
        max_unsupported_probes: Some(12),
    };
    if desc.ui == "web" {
        l2_opts.target_config.web_mode = Some("app".into());
    }
    let l2 = run_l2_target_audit(target, &l2_opts);
    report.extend(l2.findings.clone());
    if let Ok(val) = serde_json::to_value(&l2) {
        report.metrics.insert("l2".into(), val);
    }
    report.recompute_verdict();

    if options.audit_runtime && matches!(desc.ui, "gpui" | "gpui-md3e") {
        let kit = if desc.ui == "gpui-md3e" {
            KitConfig::builtin_md3e()
        } else {
            KitConfig::builtin_default()
        };
        maybe_run_runtime_probe(&mut report, bern_root, kit);
    }

    report
}

pub(crate) fn run(options: &Options) -> ExitCode {
    let format = options.audit_format.unwrap_or(AuditFormat::Text);
    let bern_root = options.bern_path.clone().or_else(find_bern_root);

    // Mode 1: Audit a GPUI kit crate directory (`bern audit --kit <path>`)
    if let Some(kit_dir) = &options.audit_kit {
        let mut kit_opts = KitAuditOptions::default();
        if let Some(root) = &bern_root {
            let gpui_src = root.join("crates/bern-gpui/src");
            if gpui_src.is_dir() {
                kit_opts.bern_gpui_src = Some(gpui_src);
            }
        }
        let mut report = audit_kit_crate(kit_dir, &kit_opts);

        if options.audit_runtime {
            let kit_cfg = resolve_kit_config_for_runtime(kit_dir);
            maybe_run_runtime_probe(&mut report, bern_root.as_deref(), kit_cfg);
        }

        if let Some(write_base) = &options.audit_write_baseline {
            match serde_json::to_string_pretty(&report.to_baseline()) {
                Ok(json) => {
                    if let Err(e) = write_output(&json, Some(write_base)) {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                }
                Err(e) => {
                    eprintln!("error: cannot serialize baseline: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }

        let formatted = format_report(&report, format);
        if let Err(e) = write_output(&formatted, options.out.as_deref()) {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }

        let mut ok = report.verdict != AuditVerdict::Fail;
        if let Some(base_path) = &options.audit_baseline {
            match check_baseline(&report, base_path) {
                Ok(passed) => ok = ok && passed,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        return if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    // Mode 2: Audit one or all built-in Bern targets (`bern audit [--target <id>]`)
    let reg = registry();
    let all_targets: Vec<&dyn Target> = reg.targets().collect();
    let selected: Vec<&dyn Target> = if let Some(filter) = &options.target {
        let matched: Vec<&dyn Target> = all_targets
            .into_iter()
            .filter(|t| {
                let d = t.descriptor();
                d.id == filter || d.ui == filter
            })
            .collect();
        if matched.is_empty() {
            let ids: Vec<&str> = reg.targets().map(|t| t.descriptor().id).collect();
            eprintln!(
                "error: unknown audit target `{filter}`; available targets: {}",
                ids.join(", ")
            );
            return ExitCode::FAILURE;
        }
        matched
    } else {
        all_targets
    };

    let matrix = SpecMatrix::canonical();
    let reports: Vec<AuditReport> = selected
        .into_iter()
        .map(|target| audit_single_target(target, &matrix, bern_root.as_deref(), options))
        .collect();

    if reports.len() == 1 {
        let report = &reports[0];
        if let Some(write_base) = &options.audit_write_baseline {
            match serde_json::to_string_pretty(&report.to_baseline()) {
                Ok(json) => {
                    if let Err(e) = write_output(&json, Some(write_base)) {
                        eprintln!("error: {e}");
                        return ExitCode::FAILURE;
                    }
                }
                Err(e) => {
                    eprintln!("error: cannot serialize baseline: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        let formatted = format_report(report, format);
        if let Err(e) = write_output(&formatted, options.out.as_deref()) {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
        let mut ok = report.verdict != AuditVerdict::Fail;
        if let Some(base_path) = &options.audit_baseline {
            match check_baseline(report, base_path) {
                Ok(passed) => ok = ok && passed,
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        return if ok {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }

    // Multi-target summary
    let output = match format {
        AuditFormat::Json => serde_json::to_string_pretty(&reports)
            .unwrap_or_else(|e| format!("{{\"error\": \"{e}\"}}")),
        AuditFormat::Markdown => reports
            .iter()
            .map(AuditReport::to_markdown)
            .collect::<Vec<_>>()
            .join("\n---\n\n"),
        AuditFormat::Text => {
            let mut lines = Vec::new();
            lines.push(format!(
                "Bern Full-Surface Backend Audit ({} targets)",
                reports.len()
            ));
            lines.push(format!(
                "{:<20} {:<10} {:<14} {:<14} {:<10} {}",
                "TARGET", "VERDICT", "COMPONENTS", "FEATURES", "DEFECTS", "WARNINGS"
            ));
            lines.push("-".repeat(82));
            for r in &reports {
                let comp = r
                    .target_coverage
                    .as_ref()
                    .map(|c| {
                        format!(
                            "{}/{} ({:.0}%)",
                            c.components.supported,
                            c.components.total,
                            c.components.percent()
                        )
                    })
                    .unwrap_or_else(|| "-".into());
                let feat = r
                    .target_coverage
                    .as_ref()
                    .map(|c| {
                        format!(
                            "{}/{} ({:.0}%)",
                            c.features.supported,
                            c.features.total,
                            c.features.percent()
                        )
                    })
                    .unwrap_or_else(|| "-".into());
                lines.push(format!(
                    "{:<20} {:<10} {:<14} {:<14} {:<10} {}",
                    r.subject,
                    format!("{:?}", r.verdict).to_uppercase(),
                    comp,
                    feat,
                    r.count(AuditSeverity::Defect) + r.count(AuditSeverity::Critical),
                    r.count(AuditSeverity::Warn)
                ));
            }
            lines.join("\n")
        }
    };
    if let Err(e) = write_output(&output, options.out.as_deref()) {
        eprintln!("error: {e}");
        return ExitCode::FAILURE;
    }

    let any_failed = reports.iter().any(|r| r.verdict == AuditVerdict::Fail);
    if any_failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
