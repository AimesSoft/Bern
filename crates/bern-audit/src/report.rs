//! Unified conformance audit reports, formatting, and baseline regression comparison.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Severity of an audit finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditSeverity {
    /// Blocking hygiene, security, or version incompatibility issue.
    Critical,
    /// Contract violation: stubbed implementation, unconsumed props, missing control registration, etc.
    Defect,
    /// Non-blocking quality or portability concern.
    Warn,
    /// Informational metric or declared capability gap.
    Info,
}

impl AuditSeverity {
    pub fn label(self) -> &'static str {
        match self {
            AuditSeverity::Critical => "CRITICAL",
            AuditSeverity::Defect => "DEFECT",
            AuditSeverity::Warn => "WARN",
            AuditSeverity::Info => "INFO",
        }
    }

    pub fn is_failure(self) -> bool {
        matches!(self, AuditSeverity::Critical | AuditSeverity::Defect)
    }
}

/// High-level classification of an audit finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditCategory {
    /// Declared capability or domain coverage gap.
    Missing,
    /// Implementation dishonesty, spec mismatch, or broken contract.
    Defect,
    /// Repository hygiene, native-control boundaries, or hardcoded theme violations.
    Hygiene,
    /// Live runtime, IPC, layout geometry, or visual contrast verification.
    Runtime,
}

impl AuditCategory {
    pub fn label(self) -> &'static str {
        match self {
            AuditCategory::Missing => "missing",
            AuditCategory::Defect => "defect",
            AuditCategory::Hygiene => "hygiene",
            AuditCategory::Runtime => "runtime",
        }
    }
}

/// Final gate verdict for an audit report.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditVerdict {
    Pass,
    Warn,
    Fail,
}

impl AuditVerdict {
    pub fn label(self) -> &'static str {
        match self {
            AuditVerdict::Pass => "PASS",
            AuditVerdict::Warn => "WARN",
            AuditVerdict::Fail => "FAIL",
        }
    }
}

/// A single actionable finding produced by any audit layer (L0-L3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    /// Stable diagnostic code, e.g. `KIT030`, `HYG001`, `RT020`.
    pub code: String,
    pub severity: AuditSeverity,
    pub category: AuditCategory,
    /// Target, domain, component, or control that the finding pertains to.
    pub subject: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

impl AuditFinding {
    pub fn new(
        code: impl Into<String>,
        severity: AuditSeverity,
        category: AuditCategory,
        subject: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            severity,
            category,
            subject: subject.into(),
            message: message.into(),
            file: None,
            line: None,
            remediation: None,
        }
    }

    pub fn with_location(mut self, file: impl Into<String>, line: usize) -> Self {
        self.file = Some(file.into());
        self.line = Some(line);
        self
    }

    pub fn with_file(mut self, file: impl Into<String>) -> Self {
        self.file = Some(file.into());
        self
    }

    pub fn with_remediation(mut self, remediation: impl Into<String>) -> Self {
        self.remediation = Some(remediation.into());
        self
    }

    /// Stable key used when diffing findings against a baseline snapshot.
    pub fn fingerprint(&self) -> String {
        format!(
            "{}:{}:{}:{}",
            self.code,
            self.severity.label(),
            self.subject,
            self.message
        )
    }

    pub fn location_display(&self) -> Option<String> {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => Some(format!("{file}:{line}")),
            (Some(file), None) => Some(file.clone()),
            _ => None,
        }
    }
}

/// Coverage ratio and list of missing items for a canonical surface.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageSummary {
    pub supported: usize,
    pub total: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
}

impl CoverageSummary {
    pub fn percent(&self) -> f64 {
        if self.total == 0 {
            100.0
        } else {
            (self.supported as f64 / self.total as f64) * 100.0
        }
    }
}

/// Implementation status of one GPUI Kit domain trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitDomainState {
    /// Custom native GPUI implementation provided by the kit.
    Implemented,
    /// Explicitly delegated to the default kit via `delegate_gpui_kit!`.
    Delegated,
    /// Neither implemented nor delegated.
    Missing,
}

impl KitDomainState {
    pub fn label(self) -> &'static str {
        match self {
            KitDomainState::Implemented => "implemented",
            KitDomainState::Delegated => "delegated",
            KitDomainState::Missing => "missing",
        }
    }
}

/// Audit status for one of the 15 GPUI Kit domains.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitDomainStatus {
    pub domain: String,
    pub trait_name: String,
    pub state: KitDomainState,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implemented_methods: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
}

/// Static capability coverage summary for a registered Bern target backend.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetCoverageReport {
    pub target_id: String,
    pub ui: String,
    pub platforms: Vec<String>,
    pub color_source: String,
    pub components: CoverageSummary,
    pub features: CoverageSummary,
    pub style_components: Vec<String>,
    pub motion: Vec<String>,
    pub window_chrome: bool,
    pub text_marks: bool,
    pub dynamic_items: bool,
    pub has_media: bool,
    pub windows_native: bool,
    pub windows_virtual: bool,
    pub windows_floating: bool,
}

/// Complete audit report across any combination of L0-L3 checks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AuditReport {
    pub subject: String,
    pub verdict: AuditVerdict,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_coverage: Option<TargetCoverageReport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kit_domains: Vec<KitDomainStatus>,
    #[serde(default)]
    pub findings: Vec<AuditFinding>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metrics: BTreeMap<String, serde_json::Value>,
}

impl AuditReport {
    pub fn new(subject: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            verdict: AuditVerdict::Pass,
            target_coverage: None,
            kit_domains: Vec::new(),
            findings: Vec::new(),
            metrics: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, finding: AuditFinding) {
        self.findings.push(finding);
        self.recompute_verdict();
    }

    pub fn extend(&mut self, findings: impl IntoIterator<Item = AuditFinding>) {
        self.findings.extend(findings);
        self.recompute_verdict();
    }

    /// Recompute [`AuditReport::verdict`] from the current findings.
    pub fn recompute_verdict(&mut self) {
        if self.findings.iter().any(|f| f.severity.is_failure()) {
            self.verdict = AuditVerdict::Fail;
        } else if self
            .findings
            .iter()
            .any(|f| f.severity == AuditSeverity::Warn)
        {
            self.verdict = AuditVerdict::Warn;
        } else {
            self.verdict = AuditVerdict::Pass;
        }
    }

    pub fn count(&self, severity: AuditSeverity) -> usize {
        self.findings
            .iter()
            .filter(|f| f.severity == severity)
            .count()
    }

    /// Render a concise, human-readable terminal report.
    pub fn to_terminal_string(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "=== Bern Audit: {} [{}] ===",
            self.subject,
            self.verdict.label()
        );
        let _ = writeln!(
            out,
            "Summary: {} critical, {} defect, {} warn, {} info",
            self.count(AuditSeverity::Critical),
            self.count(AuditSeverity::Defect),
            self.count(AuditSeverity::Warn),
            self.count(AuditSeverity::Info),
        );

        if let Some(cov) = &self.target_coverage {
            let _ = writeln!(
                out,
                "Target: {} (ui={}, platforms={})",
                cov.target_id,
                cov.ui,
                cov.platforms.join(",")
            );
            let _ = writeln!(
                out,
                "  Components: {}/{} ({:.1}%)",
                cov.components.supported,
                cov.components.total,
                cov.components.percent()
            );
            let _ = writeln!(
                out,
                "  Features:   {}/{} ({:.1}%)",
                cov.features.supported,
                cov.features.total,
                cov.features.percent()
            );
            let _ = writeln!(
                out,
                "  Styles: {} | Motion: {} | Chrome: {} | Media: {}",
                cov.style_components.len(),
                cov.motion.join(","),
                cov.window_chrome,
                cov.has_media
            );
        }

        if !self.kit_domains.is_empty() {
            let implemented = self
                .kit_domains
                .iter()
                .filter(|d| d.state == KitDomainState::Implemented)
                .count();
            let delegated = self
                .kit_domains
                .iter()
                .filter(|d| d.state == KitDomainState::Delegated)
                .count();
            let missing = self
                .kit_domains
                .iter()
                .filter(|d| d.state == KitDomainState::Missing)
                .count();
            let _ = writeln!(
                out,
                "GPUI Kit Domains ({} total): {} implemented, {} delegated, {} missing",
                self.kit_domains.len(),
                implemented,
                delegated,
                missing
            );
            for d in &self.kit_domains {
                let loc = match (&d.file, d.line) {
                    (Some(file), Some(line)) => format!(" ({file}:{line})"),
                    _ => String::new(),
                };
                let _ = writeln!(
                    out,
                    "  - {:<12} {:<16} [{}]{}",
                    d.domain,
                    d.trait_name,
                    d.state.label(),
                    loc
                );
            }
        }

        if !self.findings.is_empty() {
            let _ = writeln!(out, "Findings:");
            for f in &self.findings {
                let loc = f
                    .location_display()
                    .map(|l| format!(" @ {l}"))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "  [{}][{}][{}] {}{}: {}",
                    f.severity.label(),
                    f.category.label(),
                    f.code,
                    f.subject,
                    loc,
                    f.message
                );
                if let Some(fix) = &f.remediation {
                    let _ = writeln!(out, "      fix: {fix}");
                }
            }
        }

        out
    }

    /// Render a GitHub-flavored Markdown audit report.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "# Bern Conformance Audit: `{}` (`{}`)\n",
            self.subject,
            self.verdict.label()
        );
        let _ = writeln!(
            out,
            "- **Critical**: {}\n- **Defect**: {}\n- **Warn**: {}\n- **Info**: {}\n",
            self.count(AuditSeverity::Critical),
            self.count(AuditSeverity::Defect),
            self.count(AuditSeverity::Warn),
            self.count(AuditSeverity::Info),
        );

        if let Some(cov) = &self.target_coverage {
            let _ = writeln!(out, "## Target Coverage\n");
            let _ = writeln!(out, "| Metric | Value |");
            let _ = writeln!(out, "| --- | --- |");
            let _ = writeln!(out, "| Target | `{}` (`{}`) |", cov.target_id, cov.ui);
            let _ = writeln!(out, "| Platforms | `{}` |", cov.platforms.join(", "));
            let _ = writeln!(
                out,
                "| Components | {}/{} ({:.1}%) |",
                cov.components.supported,
                cov.components.total,
                cov.components.percent()
            );
            let _ = writeln!(
                out,
                "| Features | {}/{} ({:.1}%) |",
                cov.features.supported,
                cov.features.total,
                cov.features.percent()
            );
            let _ = writeln!(out, "| Style Surfaces | {} |", cov.style_components.len());
            let _ = writeln!(out, "| Motion | `{}` |", cov.motion.join(", "));
            let _ = writeln!(out);
        }

        if !self.kit_domains.is_empty() {
            let _ = writeln!(out, "## GPUI Kit Domains\n");
            let _ = writeln!(out, "| Domain | Trait | State | Location |");
            let _ = writeln!(out, "| --- | --- | --- | --- |");
            for d in &self.kit_domains {
                let loc = match (&d.file, d.line) {
                    (Some(file), Some(line)) => format!("`{file}:{line}`"),
                    _ => "-".into(),
                };
                let _ = writeln!(
                    out,
                    "| `{}` | `{}` | `{}` | {} |",
                    d.domain,
                    d.trait_name,
                    d.state.label(),
                    loc
                );
            }
            let _ = writeln!(out);
        }

        if !self.findings.is_empty() {
            let _ = writeln!(out, "## Findings\n");
            let _ = writeln!(
                out,
                "| Severity | Code | Category | Subject | Location | Message |"
            );
            let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
            for f in &self.findings {
                let loc = f
                    .location_display()
                    .map(|l| format!("`{l}`"))
                    .unwrap_or_else(|| "-".into());
                let msg = f.message.replace('|', "\\|").replace('\n', " ");
                let _ = writeln!(
                    out,
                    "| `{}` | `{}` | `{}` | `{}` | {} | {} |",
                    f.severity.label(),
                    f.code,
                    f.category.label(),
                    f.subject,
                    loc,
                    msg
                );
            }
            let _ = writeln!(out);
        }

        out
    }

    /// Render the report as pretty-printed JSON.
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into())
    }

    /// Capture a compact baseline snapshot suitable for committing to a repository.
    pub fn to_baseline(&self) -> BaselineSnapshot {
        let (components_supported, components_total, features_supported, features_total) =
            match &self.target_coverage {
                Some(cov) => (
                    Some(cov.components.supported),
                    Some(cov.components.total),
                    Some(cov.features.supported),
                    Some(cov.features.total),
                ),
                None => (None, None, None, None),
            };
        let implemented_domains = self
            .kit_domains
            .iter()
            .filter(|d| d.state == KitDomainState::Implemented)
            .map(|d| d.domain.clone())
            .collect();
        let delegated_domains = self
            .kit_domains
            .iter()
            .filter(|d| d.state == KitDomainState::Delegated)
            .map(|d| d.domain.clone())
            .collect();
        let known_failures = self
            .findings
            .iter()
            .filter(|f| f.severity.is_failure())
            .map(AuditFinding::fingerprint)
            .collect();
        BaselineSnapshot {
            subject: self.subject.clone(),
            components_supported,
            components_total,
            features_supported,
            features_total,
            implemented_domains,
            delegated_domains,
            known_failures,
        }
    }
}

/// Persisted baseline snapshot used to detect coverage regressions and newly introduced defects.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineSnapshot {
    pub subject: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components_supported: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components_total: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features_supported: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features_total: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub implemented_domains: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub delegated_domains: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub known_failures: Vec<String>,
}

/// Result of comparing an [`AuditReport`] against a [`BaselineSnapshot`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaselineComparison {
    pub regressed: bool,
    pub component_delta: i64,
    pub feature_delta: i64,
    pub new_failures: Vec<AuditFinding>,
    pub resolved_failures: Vec<String>,
    pub regressed_domains: Vec<String>,
    pub notes: Vec<String>,
}

/// Compare a fresh [`AuditReport`] against a recorded [`BaselineSnapshot`].
///
/// Marks `regressed = true` when:
/// - component or feature coverage decreases,
/// - any previously implemented GPUI kit domain drops to delegated or missing, or
/// - any new `Critical` or `Defect` finding appears that was not in `baseline.known_failures`.
pub fn compare_with_baseline(
    report: &AuditReport,
    baseline: &BaselineSnapshot,
) -> BaselineComparison {
    let mut regressed = false;
    let mut notes = Vec::new();
    let mut component_delta = 0i64;
    let mut feature_delta = 0i64;

    if let Some(cov) = &report.target_coverage {
        if let Some(base_comp) = baseline.components_supported {
            component_delta = cov.components.supported as i64 - base_comp as i64;
            if component_delta < 0 {
                regressed = true;
                notes.push(format!(
                    "component coverage dropped from {} to {} ({})",
                    base_comp, cov.components.supported, component_delta
                ));
            }
        }
        if let Some(base_feat) = baseline.features_supported {
            feature_delta = cov.features.supported as i64 - base_feat as i64;
            if feature_delta < 0 {
                regressed = true;
                notes.push(format!(
                    "feature coverage dropped from {} to {} ({})",
                    base_feat, cov.features.supported, feature_delta
                ));
            }
        }
    }

    let current_implemented: BTreeSet<&str> = report
        .kit_domains
        .iter()
        .filter(|d| d.state == KitDomainState::Implemented)
        .map(|d| d.domain.as_str())
        .collect();
    let mut regressed_domains = Vec::new();
    if !report.kit_domains.is_empty() {
        for base_domain in &baseline.implemented_domains {
            if !current_implemented.contains(base_domain.as_str()) {
                regressed = true;
                regressed_domains.push(base_domain.clone());
                notes.push(format!(
                    "GPUI kit domain `{base_domain}` is no longer natively implemented"
                ));
            }
        }
    }

    let base_failures: BTreeSet<&str> =
        baseline.known_failures.iter().map(String::as_str).collect();
    let mut current_failure_keys = BTreeSet::new();
    let mut new_failures = Vec::new();
    for finding in &report.findings {
        if finding.severity.is_failure() {
            let key = finding.fingerprint();
            if !base_failures.contains(key.as_str()) {
                regressed = true;
                new_failures.push(finding.clone());
            }
            current_failure_keys.insert(key);
        }
    }
    if !new_failures.is_empty() {
        notes.push(format!(
            "{} new blocking finding(s) introduced compared to baseline",
            new_failures.len()
        ));
    }

    let resolved_failures: Vec<String> = baseline
        .known_failures
        .iter()
        .filter(|key| !current_failure_keys.contains(key.as_str()))
        .cloned()
        .collect();

    BaselineComparison {
        regressed,
        component_delta,
        feature_delta,
        new_failures,
        resolved_failures,
        regressed_domains,
        notes,
    }
}
