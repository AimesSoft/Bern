//! L1: Static capability matrix & source hygiene scanner for built-in Bern targets.

use crate::ast_kit::scan_local_path_leaks;
use crate::report::{
    AuditCategory, AuditFinding, AuditReport, AuditSeverity, CoverageSummary, TargetCoverageReport,
};
use crate::spec_matrix::SpecMatrix;
use bern_target_api::{ColorSource, Target, TargetDescriptor};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Native-control boundary heuristics (`bern-keep-native` red flags).
const KEEP_NATIVE_SIGNALS: &[(&str, &str)] = &[
    (
        "toolbar = nil",
        "clearing the native NSToolbar violates native-control boundaries; keep the platform toolbar intact",
    ),
    (
        "NSThemeFrame",
        "reaching into private AppKit `NSThemeFrame` internals is fragile and violates native-control boundaries",
    ),
    (
        "standardWindowButton(",
        "repositioning or hiding `standardWindowButton` risks breaking macOS window chrome; verify this is strictly system-sanctioned",
    ),
    (
        "NSWindowStyleMaskBorderless",
        "replacing standard window chrome with a raw borderless window should be limited to explicit `WindowChrome::Borderless` windows",
    ),
];

/// Audit a registered [`Target`]'s [`TargetDescriptor`] against the canonical L0 [`SpecMatrix`].
pub fn audit_target_descriptor(target: &dyn Target, spec: &SpecMatrix) -> AuditReport {
    let desc = target.descriptor();
    let mut report = AuditReport::new(format!("target:{}", desc.id));
    let mut findings = Vec::new();

    if !desc.supports_ir() {
        findings.push(AuditFinding::new(
            "TGT003",
            AuditSeverity::Critical,
            AuditCategory::Defect,
            desc.id,
            format!(
                "target `{}` supports IR {:?}, which does not cover current IR_VERSION {}",
                desc.id,
                desc.ir_versions,
                bern_ir::IR_VERSION
            ),
        ));
    }

    let canonical_components = spec.component_names();
    let declared_components: BTreeSet<&str> = desc.components.iter().copied().collect();

    for declared in &declared_components {
        if !canonical_components.contains(declared) {
            findings.push(AuditFinding::new(
                "TGT001",
                AuditSeverity::Defect,
                AuditCategory::Defect,
                format!("{}:component:{declared}", desc.id),
                format!(
                    "target `{}` declares unknown component `{declared}` not present in `bern_ir::spec::COMPONENTS`",
                    desc.id
                ),
            ));
        }
    }

    let missing_components: Vec<String> = canonical_components
        .iter()
        .filter(|name| !declared_components.contains(*name))
        .map(|name| (*name).to_string())
        .collect();

    for missing in &missing_components {
        findings.push(AuditFinding::new(
            "TGT101",
            AuditSeverity::Info,
            AuditCategory::Missing,
            format!("{}:component:{missing}", desc.id),
            format!(
                "component `{missing}` is not declared supported by target `{}`",
                desc.id
            ),
        ));
    }

    let canonical_features = spec.feature_names();
    let declared_features: BTreeSet<&str> = desc.features.iter().copied().collect();

    for declared in &declared_features {
        if !canonical_features.contains(declared) {
            findings.push(AuditFinding::new(
                "TGT002",
                AuditSeverity::Defect,
                AuditCategory::Defect,
                format!("{}:feature:{declared}", desc.id),
                format!(
                    "target `{}` declares unknown feature `{declared}` not present in `bern_target_api::feature::ALL`",
                    desc.id
                ),
            ));
        }
    }

    let missing_features: Vec<String> = canonical_features
        .iter()
        .filter(|name| !declared_features.contains(*name))
        .map(|name| (*name).to_string())
        .collect();

    for missing in &missing_features {
        findings.push(AuditFinding::new(
            "TGT102",
            AuditSeverity::Info,
            AuditCategory::Missing,
            format!("{}:feature:{missing}", desc.id),
            format!(
                "feature `{missing}` is not declared supported by target `{}`",
                desc.id
            ),
        ));
    }

    let valid_supported_components = declared_components
        .iter()
        .filter(|c| canonical_components.contains(*c))
        .count();
    let valid_supported_features = declared_features
        .iter()
        .filter(|f| canonical_features.contains(*f))
        .count();

    report.target_coverage = Some(build_coverage_report(
        &desc,
        CoverageSummary {
            supported: valid_supported_components,
            total: canonical_components.len(),
            missing: missing_components,
        },
        CoverageSummary {
            supported: valid_supported_features,
            total: canonical_features.len(),
            missing: missing_features,
        },
    ));

    report.extend(findings);
    report
}

/// Audit a registered [`Target`] together with one or more backend/runtime source directories.
///
/// Scans source trees for:
/// - `todo!()` / `unimplemented!()` placeholders outside `#[cfg(test)]`,
/// - machine-local absolute path leaks (`HYG001`),
/// - `bern-keep-native` high-risk heuristics (`NAT001`).
pub fn audit_target_with_sources(
    target: &dyn Target,
    spec: &SpecMatrix,
    source_dirs: &[PathBuf],
) -> AuditReport {
    let mut report = audit_target_descriptor(target, spec);
    let mut files_scanned = 0usize;
    let mut findings = Vec::new();

    for dir in source_dirs {
        let mut files = Vec::new();
        collect_source_files(dir, &mut files);
        files_scanned += files.len();
        for path in files {
            let rel = path
                .strip_prefix(dir)
                .unwrap_or(&path)
                .display()
                .to_string()
                .replace('\\', "/");
            let label = match dir.file_name().and_then(|n| n.to_str()) {
                Some(prefix) => format!("{prefix}/{rel}"),
                None => rel,
            };
            let Ok(source) = std::fs::read_to_string(&path) else {
                continue;
            };

            scan_local_path_leaks(&label, &source, &mut findings);
            scan_keep_native_signals(&label, &source, &mut findings);

            if path.extension().is_some_and(|ext| ext == "rs") {
                scan_rust_placeholders(&label, &source, &mut findings);
            }
        }
    }

    report.metrics.insert(
        "source_files_scanned".into(),
        serde_json::Value::from(files_scanned),
    );
    report.extend(findings);
    report
}

fn build_coverage_report(
    desc: &TargetDescriptor,
    components: CoverageSummary,
    features: CoverageSummary,
) -> TargetCoverageReport {
    let color_source = match desc.color_source {
        ColorSource::Native => "native",
        ColorSource::BernTheme => "bern_theme",
    }
    .to_string();

    TargetCoverageReport {
        target_id: desc.id.to_string(),
        ui: desc.ui.to_string(),
        platforms: desc.platforms.iter().map(|p| (*p).to_string()).collect(),
        color_source,
        components,
        features,
        style_components: desc
            .styles
            .iter()
            .map(|s| s.component.to_string())
            .collect(),
        motion: desc.motion.iter().map(|m| (*m).to_string()).collect(),
        window_chrome: desc.window_chrome,
        text_marks: desc.text_marks,
        dynamic_items: desc.dynamic_items,
        has_media: desc.media.is_some(),
        windows_native: desc.windows.native,
        windows_virtual: desc.windows.virtual_windows,
        windows_floating: desc.windows.floating,
    }
}

fn scan_keep_native_signals(rel_file: &str, source: &str, findings: &mut Vec<AuditFinding>) {
    for (idx, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            continue;
        }
        for (pattern, note) in KEEP_NATIVE_SIGNALS {
            if line.contains(pattern) {
                findings.push(
                    AuditFinding::new(
                        "NAT001",
                        AuditSeverity::Warn,
                        AuditCategory::Hygiene,
                        rel_file.to_string(),
                        format!("keep-native heuristic matched `{pattern}`: {note}"),
                    )
                    .with_location(rel_file, idx + 1),
                );
            }
        }
    }
}

fn scan_rust_placeholders(rel_file: &str, source: &str, findings: &mut Vec<AuditFinding>) {
    let Ok(parsed) = syn::parse_file(source) else {
        return;
    };
    scan_items_for_placeholders(rel_file, &parsed.items, findings);
}

fn scan_items_for_placeholders(
    rel_file: &str,
    items: &[syn::Item],
    findings: &mut Vec<AuditFinding>,
) {
    use quote::ToTokens;
    use syn::visit::Visit;

    struct PlaceholderVisitor<'a> {
        rel_file: &'a str,
        findings: &'a mut Vec<AuditFinding>,
    }

    impl<'ast> Visit<'ast> for PlaceholderVisitor<'_> {
        fn visit_macro(&mut self, mac: &'ast syn::Macro) {
            if let Some(last) = mac.path.segments.last() {
                let name = last.ident.to_string();
                if name == "todo" || name == "unimplemented" {
                    let line = last.ident.span().start().line;
                    self.findings.push(
                        AuditFinding::new(
                            "SRC001",
                            AuditSeverity::Warn,
                            AuditCategory::Defect,
                            self.rel_file.to_string(),
                            format!("non-test backend source contains `{name}!()` placeholder"),
                        )
                        .with_location(self.rel_file, line),
                    );
                }
            }
        }
    }

    for item in items {
        let is_test = match item {
            syn::Item::Mod(m) => m.attrs.iter().any(|a| {
                a.path().is_ident("cfg") && a.meta.to_token_stream().to_string().contains("test")
            }),
            syn::Item::Fn(f) => f.attrs.iter().any(|a| {
                a.path().is_ident("cfg") && a.meta.to_token_stream().to_string().contains("test")
            }),
            syn::Item::Impl(i) => i.attrs.iter().any(|a| {
                a.path().is_ident("cfg") && a.meta.to_token_stream().to_string().contains("test")
            }),
            _ => false,
        };
        if is_test {
            continue;
        }
        match item {
            syn::Item::Mod(m) => {
                if let Some((_, nested)) = &m.content {
                    scan_items_for_placeholders(rel_file, nested, findings);
                }
            }
            other => {
                let mut visitor = PlaceholderVisitor { rel_file, findings };
                visitor.visit_item(other);
            }
        }
    }
}

fn collect_source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') || name == "target" || name == "node_modules" || name == "vendor" {
            continue;
        }
        if path.is_dir() {
            collect_source_files(&path, out);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
            && matches!(
                ext,
                "rs" | "swift" | "kt" | "cpp" | "h" | "hpp" | "qml" | "ts" | "js" | "cs" | "xaml"
            )
        {
            out.push(path);
        }
    }
}
