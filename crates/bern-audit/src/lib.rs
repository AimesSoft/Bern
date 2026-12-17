//! Full-surface backend and GPUI kit conformance auditor for Bern (L0-L3).
//!
//! Layers:
//! - **L0 (`spec_matrix`)**: Canonical IR specification matrix (components, props,
//!   features, motion/placement props) and 15-domain GPUI Kit surface + dynamic `syn`
//!   `*Props` field schema extraction.
//! - **L1 (`ast_kit`, `manifest`, `static_scan`)**: `syn` AST honesty & field-consumption
//!   auditor for GPUI kits (stub detection, unconsumed `*Props` fields, missing `Control`
//!   registration, `delegate_gpui_kit!` cross-check, hardcoded hex colors, local path
//!   leaks) plus static capability & hygiene scanning for all built-in Bern targets.
//! - **L2 (`kitchen_sink`)**: Automated kitchen-sink IR synthesis, supported-subset
//!   positive checks, unsupported-component reverse probes, code generation, and optional
//!   `cargo check` compilation.
//! - **L3 (`runtime_probe`)**: Offscreen GPUI runtime contract probe over `bern-transport-ipc`,
//!   `BERN_LAYOUT_DUMP` 0x0 collapse detection, and Light/Dark PNG screenshot contrast analysis.
//! - **Reporting & Assertions (`report`, `audit_kit_crate`, `assert_kit_conformance`)**:
//!   Terminal / Markdown / JSON reports, baseline regression diffs, and drop-in test assertions
//!   for third-party GPUI kit crates.

pub mod ast_kit;
pub mod kitchen_sink;
pub mod manifest;
pub mod report;
pub mod runtime_probe;
pub mod spec_matrix;
pub mod static_scan;

pub use ast_kit::{KitAstAudit, apply_ast_audit_to_report, audit_kit_sources};
pub use kitchen_sink::{
    L2Options, L2Result, build_kitchen_sink_app, build_supported_subset_app,
    build_unsupported_probe_apps, run_l2_target_audit, validate_app_shapes,
};
pub use manifest::{
    KIT_MANIFEST_FILE, KitManifest, ManifestLoadResult, load_kit_manifest, parse_kit_manifest,
};
pub use report::{
    AuditCategory, AuditFinding, AuditReport, AuditSeverity, AuditVerdict, BaselineComparison,
    BaselineSnapshot, CoverageSummary, KitDomainState, KitDomainStatus, TargetCoverageReport,
    compare_with_baseline,
};
pub use runtime_probe::{
    ChildGuard, InteractionCheck, ProbeBinarySource, RuntimeProbeConfig, RuntimeProbeResult,
    ThemeContrastReport, analyze_light_dark_screenshots, decode_base64_png, generate_probe_project,
    inspect_layout_dump, run_gpui_runtime_probe,
};
pub use spec_matrix::{
    BUILTIN_PROPS_FIELDS, ComponentSpecRecord, GPUI_KIT_DOMAINS, GpuiKitDomainSpec,
    INTERACTIVE_CONTROL_METHODS, PropSpecRecord, PropsSchemaRegistry, SpecMatrix,
    find_gpui_kit_domain,
};
pub use static_scan::{audit_target_descriptor, audit_target_with_sources};

use std::path::{Path, PathBuf};

/// Options controlling [`audit_kit_crate`].
#[derive(Clone, Debug, Default)]
pub struct KitAuditOptions {
    /// Optional path to `crates/bern-gpui/src` so `*Props` fields are dynamically
    /// extracted via `syn` to supplement/override the built-in schema table.
    pub bern_gpui_src: Option<PathBuf>,
    /// Optional explicit path to `bern-kit.toml` (defaults to `<kit_dir>/bern-kit.toml`).
    pub manifest_path: Option<PathBuf>,
    /// Optional extra `*Props` struct schemas for custom kit-local prop types.
    pub extra_props: Vec<(String, Vec<String>)>,
}

/// Conformance gate policy for [`assert_kit_conformance`].
#[derive(Clone, Debug)]
pub struct ConformancePolicy {
    /// Whether explicitly delegated domains (`delegate_gpui_kit!` + `bern-kit.toml`) are permitted.
    pub allow_delegated: bool,
    /// Whether missing (neither implemented nor delegated) domains fail the gate.
    pub require_all_domains: bool,
    /// Whether `Warn` findings (e.g. hardcoded hex colors or missing `bern-kit.toml`) fail the gate.
    pub fail_on_warnings: bool,
    /// Optional path to `crates/bern-gpui/src` for live `*Props` schema extraction.
    pub bern_gpui_src: Option<PathBuf>,
}

impl ConformancePolicy {
    /// Strict conformance policy: all 15 domains must be natively implemented,
    /// `bern-kit.toml` must be present and accurate, and zero defects/warnings are allowed.
    pub fn strict() -> Self {
        Self {
            allow_delegated: false,
            require_all_domains: true,
            fail_on_warnings: true,
            bern_gpui_src: None,
        }
    }

    /// Standard third-party kit policy: explicit delegation via `delegate_gpui_kit!`
    /// (matched in `bern-kit.toml`) is allowed, while all defects (stubs, unconsumed props,
    /// missing `Control` registration, manifest mismatches, path leaks) fail the gate.
    pub fn allow_delegated() -> Self {
        Self {
            allow_delegated: true,
            require_all_domains: true,
            fail_on_warnings: false,
            bern_gpui_src: None,
        }
    }

    pub fn with_bern_gpui_src(mut self, path: impl Into<PathBuf>) -> Self {
        self.bern_gpui_src = Some(path.into());
        self
    }
}

/// Audit a GPUI kit crate directory (manifest + full `syn` AST audit) and return a unified [`AuditReport`].
pub fn audit_kit_crate(kit_dir: &Path, options: &KitAuditOptions) -> AuditReport {
    let manifest_result = load_kit_manifest(kit_dir, options.manifest_path.as_deref());
    let subject = manifest_result
        .manifest
        .as_ref()
        .filter(|m| !m.id.trim().is_empty())
        .map(|m| format!("kit:{}", m.id))
        .unwrap_or_else(|| {
            let name = kit_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("gpui-kit");
            format!("kit:{name}")
        });

    let mut registry = match &options.bern_gpui_src {
        Some(src_dir) => PropsSchemaRegistry::load_from_bern_gpui_src(src_dir),
        None => PropsSchemaRegistry::builtin(),
    };
    for (struct_name, fields) in &options.extra_props {
        registry.insert(struct_name.clone(), fields.clone());
    }

    let mut report = AuditReport::new(subject);
    report.extend(manifest_result.findings);

    let ast = audit_kit_sources(kit_dir, &registry, manifest_result.manifest.as_ref());
    apply_ast_audit_to_report(&mut report, ast);
    report
}

/// Run [`audit_kit_crate`] and panic with a readable conformance failure summary if
/// the kit violates `policy`. Intended for direct use inside third-party kit `cargo test` suites.
pub fn assert_kit_conformance(kit_dir: &Path, policy: ConformancePolicy) {
    let mut report = audit_kit_crate(
        kit_dir,
        &KitAuditOptions {
            bern_gpui_src: policy.bern_gpui_src.clone(),
            manifest_path: None,
            extra_props: Vec::new(),
        },
    );

    if policy.require_all_domains {
        for domain in &report.kit_domains {
            if domain.state == KitDomainState::Missing {
                report.findings.push(AuditFinding::new(
                    "POL001",
                    AuditSeverity::Defect,
                    AuditCategory::Missing,
                    format!("domain:{}", domain.domain),
                    format!(
                        "policy requires all 15 GPUI kit domains to be covered, but `{}` (`{}`) is missing",
                        domain.domain, domain.trait_name
                    ),
                ));
            }
        }
    }

    if !policy.allow_delegated {
        for domain in &report.kit_domains {
            if domain.state == KitDomainState::Delegated {
                report.findings.push(AuditFinding::new(
                    "POL002",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    format!("domain:{}", domain.domain),
                    format!(
                        "strict policy disallows delegated domains, but `{}` (`{}`) is delegated",
                        domain.domain, domain.trait_name
                    ),
                ));
            }
        }
    }

    report.recompute_verdict();

    let failed = report.verdict == AuditVerdict::Fail
        || (policy.fail_on_warnings && report.verdict == AuditVerdict::Warn);
    if failed {
        panic!(
            "GPUI kit conformance check failed:\n{}",
            report.to_terminal_string()
        );
    }
}
