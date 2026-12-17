//! Third-party GPUI Kit manifest (`bern-kit.toml`) parsing and validation.

use crate::report::{AuditCategory, AuditFinding, AuditSeverity};
use crate::spec_matrix::find_gpui_kit_domain;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Default filename for a GPUI kit conformance manifest.
pub const KIT_MANIFEST_FILE: &str = "bern-kit.toml";

/// Declarative manifest shipped at the root of a GPUI kit crate (`bern-kit.toml`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct KitManifest {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    /// Rust path to the type implementing `GpuiKit`, e.g. `my_kit::MyKit`.
    #[serde(default)]
    pub entry: String,
    /// Color derivation source (`bern_theme`, `native`, `dynamic`, etc.).
    #[serde(default)]
    pub color_source: String,
    /// Kit domains intentionally delegated to the default kit via `delegate_gpui_kit!`.
    #[serde(default)]
    pub delegated_domains: Vec<String>,
    /// Bern IR components explicitly declared as unsupported by this kit.
    #[serde(default)]
    pub unsupported_components: Vec<String>,
    /// Optional Bern IR features or kit capabilities explicitly advertised.
    #[serde(default)]
    pub features: Vec<String>,
}

#[derive(Deserialize)]
struct WrappedManifest {
    kit: KitManifest,
}

/// Outcome of loading `bern-kit.toml` from a kit crate directory.
#[derive(Clone, Debug)]
pub struct ManifestLoadResult {
    pub manifest: Option<KitManifest>,
    pub findings: Vec<AuditFinding>,
}

/// Parse a `bern-kit.toml` string. Accepts either top-level keys or a `[kit]` table.
pub fn parse_kit_manifest(toml_text: &str) -> Result<KitManifest, String> {
    if let Ok(wrapped) = toml::from_str::<WrappedManifest>(toml_text)
        && (!wrapped.kit.id.is_empty()
            || !wrapped.kit.entry.is_empty()
            || !wrapped.kit.name.is_empty()
            || !wrapped.kit.delegated_domains.is_empty())
    {
        return Ok(wrapped.kit);
    }
    toml::from_str::<KitManifest>(toml_text).map_err(|err| err.to_string())
}

/// Load `bern-kit.toml` from `kit_dir` (or an explicit `manifest_path`).
///
/// Missing `bern-kit.toml` does NOT abort auditing: it returns `manifest: None`
/// alongside a `Warn` finding (`KIT001`) recommending the author add one.
pub fn load_kit_manifest(kit_dir: &Path, explicit_path: Option<&Path>) -> ManifestLoadResult {
    let path = explicit_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| kit_dir.join(KIT_MANIFEST_FILE));
    let display_path = path
        .strip_prefix(kit_dir)
        .unwrap_or(&path)
        .display()
        .to_string();

    if !path.exists() {
        let finding = AuditFinding::new(
            "KIT001",
            AuditSeverity::Warn,
            AuditCategory::Missing,
            "bern-kit.toml",
            "kit crate does not ship a `bern-kit.toml` manifest; continuing with full AST audit",
        )
        .with_file(display_path)
        .with_remediation(
            "Add `bern-kit.toml` declaring `id`, `name`, `version`, `entry`, `color_source`, and any `delegated_domains`.",
        );
        return ManifestLoadResult {
            manifest: None,
            findings: vec![finding],
        };
    }

    let content = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            let finding = AuditFinding::new(
                "KIT002",
                AuditSeverity::Defect,
                AuditCategory::Defect,
                "bern-kit.toml",
                format!("failed to read `{display_path}`: {err}"),
            )
            .with_file(display_path);
            return ManifestLoadResult {
                manifest: None,
                findings: vec![finding],
            };
        }
    };

    let manifest = match parse_kit_manifest(&content) {
        Ok(manifest) => manifest,
        Err(err) => {
            let finding = AuditFinding::new(
                "KIT003",
                AuditSeverity::Defect,
                AuditCategory::Defect,
                "bern-kit.toml",
                format!("invalid TOML in `{display_path}`: {err}"),
            )
            .with_file(display_path);
            return ManifestLoadResult {
                manifest: None,
                findings: vec![finding],
            };
        }
    };

    let mut findings = Vec::new();
    for (field, value) in [
        ("id", manifest.id.as_str()),
        ("name", manifest.name.as_str()),
        ("version", manifest.version.as_str()),
        ("entry", manifest.entry.as_str()),
    ] {
        if value.trim().is_empty() {
            findings.push(
                AuditFinding::new(
                    "KIT004",
                    AuditSeverity::Warn,
                    AuditCategory::Missing,
                    format!("bern-kit.toml:{field}"),
                    format!("manifest field `{field}` is empty"),
                )
                .with_file(display_path.clone()),
            );
        }
    }

    for domain in &manifest.delegated_domains {
        if find_gpui_kit_domain(domain).is_none() {
            findings.push(
                AuditFinding::new(
                    "KIT005",
                    AuditSeverity::Defect,
                    AuditCategory::Defect,
                    format!("bern-kit.toml:delegated_domains:{domain}"),
                    format!("unknown GPUI kit domain `{domain}` listed in `delegated_domains`"),
                )
                .with_file(display_path.clone())
                .with_remediation(
                    "Use canonical domain ids (e.g. `table`, `form`, `chrome`) or trait names (e.g. `TableKit`).",
                ),
            );
        }
    }

    ManifestLoadResult {
        manifest: Some(manifest),
        findings,
    }
}
