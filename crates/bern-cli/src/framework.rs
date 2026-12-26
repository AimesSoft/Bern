//! Where a project takes the Bern crates from: the source of the `bern`
//! dependency of its engine, as Cargo reads the workspace. Generated crates
//! take every Bern crate from the same source; when the project's Cargo
//! configuration patches `bern` to a checkout, from that checkout.

use bern_target_api::Framework;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The source of the `bern` dependency of `package` in the workspace at
/// `workspace`, verified against this `bern` CLI's own version when `bern`
/// comes from crates.io.
pub fn detect(workspace: &Path, package: &str) -> Result<Framework, String> {
    detect_for_cli(workspace, package, env!("CARGO_PKG_VERSION"))
}

fn detect_for_cli(workspace: &Path, package: &str, cli_version: &str) -> Result<Framework, String> {
    let output = Command::new("cargo")
        .args([
            "metadata",
            "--no-deps",
            "--offline",
            "--format-version",
            "1",
        ])
        .arg("--manifest-path")
        .arg(workspace.join("Cargo.toml"))
        .current_dir(workspace)
        .output()
        .map_err(|error| format!("cannot run `cargo metadata`: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "`cargo metadata` failed:\n{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cannot read `cargo metadata`: {error}"))?;
    check_script_host(&metadata)?;
    let dependency = metadata["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|candidate| candidate["name"] == package)
        .ok_or_else(|| format!("the workspace has no package `{package}`"))?["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|dependency| dependency["name"] == "bern" && dependency["kind"].is_null())
        .ok_or_else(|| format!("the package `{package}` does not depend on `bern`"))?;
    let declared = from_dependency(dependency)?;
    if matches!(declared, Framework::Path(_)) {
        return Ok(declared);
    }
    if let Some(checkout) = patched_checkout(workspace) {
        return Ok(Framework::Path(checkout));
    }
    match declared {
        Framework::Registry(req) => align_registry_version(workspace, package, &req, cli_version),
        other => Ok(other),
    }
}

/// Which JavaScript host a target runs is Bern's choice: a package that
/// picks one itself would bring it to every target, whatever the system
/// has. Tests may, having no target to run in.
fn check_script_host(metadata: &Value) -> Result<(), String> {
    for package in metadata["packages"].as_array().into_iter().flatten() {
        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let features = dependency["features"].as_array().map_or(0, Vec::len);
            if dependency["name"] == "bern-script" && dependency["kind"] != "dev" && features > 0 {
                return Err(format!(
                    "the package `{}` sets features on `bern-script`: Bern picks the JavaScript host of each target. Remove them, and set `javascript = true` on the targets that run scripts",
                    package["name"].as_str().unwrap_or_default()
                ));
            }
        }
    }
    Ok(())
}

/// The checkout a `[patch]` puts in place of the declared source of `bern`,
/// as Cargo resolves the workspace: offline first, then fetching what a
/// computer that never built the workspace lacks when a `[patch]` table is
/// configured. Nothing when no `[patch]` redirects `bern` to a local checkout.
fn patched_checkout(workspace: &Path) -> Option<PathBuf> {
    let has_patch = may_have_cargo_patch(workspace);
    let local_lock = lockfile_has_local_bern(workspace);
    if !has_patch && !local_lock {
        return None;
    }
    let resolve = |offline: bool| {
        let mut command = Command::new("cargo");
        command.args(["metadata", "--format-version", "1"]);
        if offline {
            command.arg("--offline");
        }
        let output = command
            .arg("--manifest-path")
            .arg(workspace.join("Cargo.toml"))
            .current_dir(workspace)
            .output()
            .ok()?;
        output.status.success().then_some(output.stdout)
    };
    let metadata = resolve(true).or_else(|| has_patch.then(|| resolve(false)).flatten())?;
    checkout_of(&serde_json::from_slice(&metadata).ok()?)
}

/// Whether the workspace `Cargo.toml`, any `.cargo/config(.toml)` in the
/// directory hierarchy or `CARGO_HOME`, or `CARGO_PATCH_*` environment
/// variables declare a `[patch]` override.
fn may_have_cargo_patch(workspace: &Path) -> bool {
    if std::env::vars_os().any(|(key, _)| {
        key.to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("CARGO_PATCH_")
    }) {
        return true;
    }
    let file_has_patch = |path: &Path| {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| text.parse::<toml::Value>().ok())
            .is_some_and(|doc| doc.get("patch").is_some())
    };
    if file_has_patch(&workspace.join("Cargo.toml")) {
        return true;
    }
    for ancestor in workspace.ancestors() {
        if file_has_patch(&ancestor.join(".cargo/config.toml"))
            || file_has_patch(&ancestor.join(".cargo/config"))
        {
            return true;
        }
    }
    if let Some(cargo_home) = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .or_else(|| std::env::var_os("USERPROFILE").map(|home| PathBuf::from(home).join(".cargo")))
        && (file_has_patch(&cargo_home.join("config.toml"))
            || file_has_patch(&cargo_home.join("config")))
    {
        return true;
    }
    false
}

/// Whether `Cargo.lock` already records a local (sourceless) `bern` package.
fn lockfile_has_local_bern(workspace: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(workspace.join("Cargo.lock")) else {
        return false;
    };
    let Ok(lock) = text.parse::<toml::Value>() else {
        return false;
    };
    lock.get("package")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .any(|pkg| {
            pkg.get("name").and_then(toml::Value::as_str) == Some("bern")
                && pkg.get("source").is_none()
        })
}

/// Verify that a crates.io `bern` dependency aligns with `cli_version`, and
/// pin generated target glue to `=cli_version` so generated code and runtime
/// crates (`bern-gtk`, `bern-ffi`, `bern-adapter-cli`, `bern-script`) never
/// drift across patch releases.
fn align_registry_version(
    workspace: &Path,
    package: &str,
    req: &str,
    cli_version: &str,
) -> Result<Framework, String> {
    if let Some(cli) = SemVer::parse(cli_version)
        && let Ok(false) = version_req_matches(req, &cli)
    {
        return Err(format!(
            "the package `{package}` requires `bern` `{req}` from crates.io, which does not match `bern` CLI {cli_version}; generated target glue and `bern-cli` must use the exact same Bern release (set `bern = \"={cli_version}\"` in Cargo.toml or install `bern-cli` matching `{req}`)"
        ));
    }
    if let Some(locked) = locked_registry_bern_version(workspace, package)
        && locked != cli_version
    {
        return Err(format!(
            "Cargo.lock resolves `bern` {locked} from crates.io, but `bern` CLI is {cli_version}; generated target glue and `bern-cli` must use the exact same Bern release (run `cargo update -p bern --precise {cli_version}` or install `bern-cli` {locked})"
        ));
    }
    Ok(Framework::Registry(format!("={cli_version}")))
}

/// Read the crates.io `bern` version resolved for `package` in `Cargo.lock`,
/// if `Cargo.lock` exists.
fn locked_registry_bern_version(workspace: &Path, package: &str) -> Option<String> {
    let text = std::fs::read_to_string(workspace.join("Cargo.lock")).ok()?;
    let lock: toml::Value = text.parse().ok()?;
    locked_registry_bern_in_doc(&lock, package)
}

fn locked_registry_bern_in_doc(lock: &toml::Value, package: &str) -> Option<String> {
    let packages = lock.get("package")?.as_array()?;
    let is_registry = |source: Option<&str>| {
        source.is_some_and(|s| s.starts_with("registry+") || s.starts_with("sparse+"))
    };
    let registry_berns: Vec<(&str, &str)> = packages
        .iter()
        .filter_map(|pkg| {
            if pkg.get("name")?.as_str()? != "bern" {
                return None;
            }
            let source = pkg.get("source").and_then(toml::Value::as_str);
            is_registry(source).then(|| (pkg.get("version").and_then(toml::Value::as_str), source))
        })
        .filter_map(|(ver, src)| Some((ver?, src?)))
        .collect();
    if registry_berns.is_empty() {
        return None;
    }
    if let Some(owner) = packages
        .iter()
        .find(|pkg| pkg.get("name").and_then(toml::Value::as_str) == Some(package))
        && let Some(deps) = owner.get("dependencies").and_then(toml::Value::as_array)
    {
        for dep in deps.iter().filter_map(toml::Value::as_str) {
            if dep == "bern" {
                if registry_berns.len() == 1 {
                    return Some(registry_berns[0].0.to_string());
                }
            } else if let Some(rest) = dep.strip_prefix("bern ") {
                let mut parts = rest.splitn(2, ' ');
                let ver = parts.next().unwrap_or("");
                let src_hint = parts
                    .next()
                    .map(|s| s.trim_start_matches('(').trim_end_matches(')'));
                if registry_berns.iter().any(|(cand_ver, cand_src)| {
                    *cand_ver == ver && src_hint.is_none_or(|hint| hint == *cand_src)
                }) {
                    return Some(ver.to_string());
                }
            }
        }
    }
    let first = registry_berns[0].0;
    registry_berns
        .iter()
        .all(|(ver, _)| *ver == first)
        .then(|| first.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<String>,
}

impl SemVer {
    fn parse(text: &str) -> Option<Self> {
        let without_build = text.trim().split('+').next()?;
        let (core, pre) = match without_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (
                c,
                p.split('.').map(ToOwned::to_owned).collect::<Vec<String>>(),
            ),
            Some(_) => return None,
            None => (without_build, Vec::new()),
        };
        let mut nums = core.split('.');
        let major = nums.next()?.parse().ok()?;
        let minor = nums.next()?.parse().ok()?;
        let patch = nums.next()?.parse().ok()?;
        if nums.next().is_some() {
            return None;
        }
        Some(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    fn core(&self) -> (u64, u64, u64) {
        (self.major, self.minor, self.patch)
    }
}

impl Ord for SemVer {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match self.core().cmp(&other.core()) {
            Ordering::Equal => match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(&other.pre) {
                        let ord = match (a.parse::<u64>(), b.parse::<u64>()) {
                            (Ok(na), Ok(nb)) => na.cmp(&nb),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => a.cmp(b),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            },
            ord => ord,
        }
    }
}

impl PartialOrd for SemVer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Caret,
    Tilde,
    Exact,
    Gt,
    Gte,
    Lt,
    Lte,
    Wildcard,
}

#[derive(Clone, Debug)]
struct Comparator {
    op: Op,
    major: Option<u64>,
    minor: Option<u64>,
    patch: Option<u64>,
    pre: Vec<String>,
}

impl Comparator {
    fn parse(raw: &str) -> Result<Self, ()> {
        let s = raw.trim();
        if s == "*" || s.eq_ignore_ascii_case("x") {
            return Ok(Self {
                op: Op::Wildcard,
                major: None,
                minor: None,
                patch: None,
                pre: Vec::new(),
            });
        }
        let (op, rest) = if let Some(r) = s.strip_prefix(">=") {
            (Op::Gte, r)
        } else if let Some(r) = s.strip_prefix("<=") {
            (Op::Lte, r)
        } else if let Some(r) = s.strip_prefix('>') {
            (Op::Gt, r)
        } else if let Some(r) = s.strip_prefix('<') {
            (Op::Lt, r)
        } else if let Some(r) = s.strip_prefix('=') {
            (Op::Exact, r)
        } else if let Some(r) = s.strip_prefix('~') {
            (Op::Tilde, r)
        } else if let Some(r) = s.strip_prefix('^') {
            (Op::Caret, r)
        } else {
            (Op::Caret, s)
        };
        let without_build = rest.trim().split('+').next().ok_or(())?;
        let (core, pre) = match without_build.split_once('-') {
            Some((c, p)) if !p.is_empty() => (
                c,
                p.split('.').map(ToOwned::to_owned).collect::<Vec<String>>(),
            ),
            Some(_) => return Err(()),
            None => (without_build, Vec::new()),
        };
        let parts: Vec<&str> = core.split('.').collect();
        if parts.is_empty() || parts.len() > 3 {
            return Err(());
        }
        let is_wild = |p: &str| p == "*" || p.eq_ignore_ascii_case("x");
        if is_wild(parts[0]) {
            return Ok(Self {
                op: Op::Wildcard,
                major: None,
                minor: None,
                patch: None,
                pre: Vec::new(),
            });
        }
        let major: u64 = parts[0].parse().map_err(|_| ())?;
        if parts.len() == 1 {
            return Ok(Self {
                op,
                major: Some(major),
                minor: None,
                patch: None,
                pre: Vec::new(),
            });
        }
        if is_wild(parts[1]) {
            if op != Op::Caret && op != Op::Exact {
                return Err(());
            }
            return Ok(Self {
                op: Op::Wildcard,
                major: Some(major),
                minor: None,
                patch: None,
                pre: Vec::new(),
            });
        }
        let minor: u64 = parts[1].parse().map_err(|_| ())?;
        if parts.len() == 2 {
            return Ok(Self {
                op,
                major: Some(major),
                minor: Some(minor),
                patch: None,
                pre: Vec::new(),
            });
        }
        if is_wild(parts[2]) {
            if op != Op::Caret && op != Op::Exact {
                return Err(());
            }
            return Ok(Self {
                op: Op::Wildcard,
                major: Some(major),
                minor: Some(minor),
                patch: None,
                pre: Vec::new(),
            });
        }
        let patch: u64 = parts[2].parse().map_err(|_| ())?;
        Ok(Self {
            op,
            major: Some(major),
            minor: Some(minor),
            patch: Some(patch),
            pre,
        })
    }

    fn matches(&self, v: &SemVer) -> bool {
        let ver = |maj, min, pat, pre: &[String]| SemVer {
            major: maj,
            minor: min,
            patch: pat,
            pre: pre.to_vec(),
        };
        match self.op {
            Op::Wildcard => match (self.major, self.minor) {
                (None, _) => true,
                (Some(maj), None) => v.major == maj,
                (Some(maj), Some(min)) => v.major == maj && v.minor == min,
            },
            Op::Exact => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => v == &ver(maj, min, pat, &self.pre),
                (Some(maj), Some(min), None) => {
                    v >= &ver(maj, min, 0, &[]) && v < &ver(maj, min + 1, 0, &[])
                }
                (Some(maj), None, _) => v >= &ver(maj, 0, 0, &[]) && v < &ver(maj + 1, 0, 0, &[]),
                _ => false,
            },
            Op::Tilde => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => {
                    v >= &ver(maj, min, pat, &self.pre) && v < &ver(maj, min + 1, 0, &[])
                }
                (Some(maj), Some(min), None) => {
                    v >= &ver(maj, min, 0, &[]) && v < &ver(maj, min + 1, 0, &[])
                }
                (Some(maj), None, _) => v >= &ver(maj, 0, 0, &[]) && v < &ver(maj + 1, 0, 0, &[]),
                _ => false,
            },
            Op::Caret => match (self.major, self.minor, self.patch) {
                (Some(maj), None, _) => v >= &ver(maj, 0, 0, &[]) && v < &ver(maj + 1, 0, 0, &[]),
                (Some(maj), Some(min), None) => {
                    let upper = if maj > 0 {
                        ver(maj + 1, 0, 0, &[])
                    } else {
                        ver(0, min + 1, 0, &[])
                    };
                    v >= &ver(maj, min, 0, &[]) && v < &upper
                }
                (Some(maj), Some(min), Some(pat)) => {
                    let upper = if maj > 0 {
                        ver(maj + 1, 0, 0, &[])
                    } else if min > 0 {
                        ver(0, min + 1, 0, &[])
                    } else {
                        ver(0, 0, pat + 1, &[])
                    };
                    v >= &ver(maj, min, pat, &self.pre) && v < &upper
                }
                _ => false,
            },
            Op::Gte => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => v >= &ver(maj, min, pat, &self.pre),
                (Some(maj), Some(min), None) => v >= &ver(maj, min, 0, &[]),
                (Some(maj), None, _) => v >= &ver(maj, 0, 0, &[]),
                _ => false,
            },
            Op::Gt => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => v > &ver(maj, min, pat, &self.pre),
                (Some(maj), Some(min), None) => v >= &ver(maj, min + 1, 0, &[]),
                (Some(maj), None, _) => v >= &ver(maj + 1, 0, 0, &[]),
                _ => false,
            },
            Op::Lte => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => v <= &ver(maj, min, pat, &self.pre),
                (Some(maj), Some(min), None) => v < &ver(maj, min + 1, 0, &[]),
                (Some(maj), None, _) => v < &ver(maj + 1, 0, 0, &[]),
                _ => false,
            },
            Op::Lt => match (self.major, self.minor, self.patch) {
                (Some(maj), Some(min), Some(pat)) => v < &ver(maj, min, pat, &self.pre),
                (Some(maj), Some(min), None) => v < &ver(maj, min, 0, &[]),
                (Some(maj), None, _) => v < &ver(maj, 0, 0, &[]),
                _ => false,
            },
        }
    }
}

/// Evaluate a Cargo `VersionReq` string against `version`.
fn version_req_matches(req: &str, version: &SemVer) -> Result<bool, ()> {
    let trimmed = req.trim();
    if trimmed.is_empty() {
        return Err(());
    }
    let mut comparators = Vec::new();
    for part in trimmed.split(',') {
        comparators.push(Comparator::parse(part)?);
    }
    if !comparators.iter().all(|c| c.matches(version)) {
        return Ok(false);
    }
    if !version.pre.is_empty() {
        let pre_allowed = comparators.iter().any(|c| {
            !c.pre.is_empty()
                && c.major == Some(version.major)
                && c.minor == Some(version.minor)
                && c.patch == Some(version.patch)
        });
        if !pre_allowed {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The `crates` directory of the resolved `bern` package in `metadata`
/// when it is a local Bern checkout.
fn checkout_of(metadata: &Value) -> Option<PathBuf> {
    let bern = metadata["packages"]
        .as_array()?
        .iter()
        .find(|package| package["name"] == "bern" && package["source"].is_null())?;
    let crates = Path::new(bern["manifest_path"].as_str()?)
        .parent()?
        .parent()?;
    crates
        .join("bern-ffi/Cargo.toml")
        .is_file()
        .then(|| crates.to_path_buf())
}

/// Read one dependency entry of `cargo metadata`.
fn from_dependency(dependency: &Value) -> Result<Framework, String> {
    if let Some(path) = dependency["path"].as_str() {
        let crates = Path::new(path)
            .parent()
            .ok_or_else(|| format!("`bern` at {path} is not in a directory"))?;
        if !crates.join("bern-ffi/Cargo.toml").is_file() {
            return Err(format!(
                "`bern` at {path} is not in a Bern checkout: {} has no bern-ffi",
                crates.display()
            ));
        }
        return Ok(Framework::Path(crates.to_path_buf()));
    }
    let source = dependency["source"].as_str().unwrap_or_default();
    if let Some(git) = source.strip_prefix("git+") {
        let (url, query) = git.split_once('?').unwrap_or((git, ""));
        let reference = query.split('&').find_map(|pair| {
            let (kind, value) = pair.split_once('=')?;
            matches!(kind, "branch" | "tag" | "rev").then(|| (kind.to_string(), decode(value)))
        });
        return Ok(Framework::Git {
            url: url.to_string(),
            reference,
        });
    }
    let crates_io = source == "registry+https://github.com/rust-lang/crates.io-index"
        || source == "sparse+https://index.crates.io/";
    if crates_io {
        let version = dependency["req"].as_str().unwrap_or("*");
        return Ok(Framework::Registry(version.to_string()));
    }
    Err(format!(
        "`bern` comes from {source}; Bern builds with a checkout, a Git repository or crates.io"
    ))
}

/// Undo the percent-encoding of a query value.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let hex = bytes
            .get(index + 1..index + 3)
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (byte, _) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_kind_of_source_is_read() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let path = json!({ "name": "bern", "path": crates.join("bern").display().to_string() });
        assert_eq!(
            from_dependency(&path).unwrap(),
            Framework::Path(crates.to_path_buf())
        );
        let git = json!({
            "name": "bern",
            "source": "git+https://github.com/AimesSoft/Bern?branch=feature%2Fnew",
        });
        assert_eq!(
            from_dependency(&git).unwrap(),
            Framework::Git {
                url: "https://github.com/AimesSoft/Bern".into(),
                reference: Some(("branch".into(), "feature/new".into())),
            }
        );
        let plain = json!({ "name": "bern", "source": "git+https://github.com/AimesSoft/Bern" });
        assert_eq!(
            from_dependency(&plain).unwrap(),
            Framework::Git {
                url: "https://github.com/AimesSoft/Bern".into(),
                reference: None,
            }
        );
        let release = json!({ "name": "bern", "source": "registry+https://github.com/rust-lang/crates.io-index", "req": "^0.2" });
        assert_eq!(
            from_dependency(&release).unwrap(),
            Framework::Registry("^0.2".into())
        );
        let elsewhere = json!({ "name": "bern", "path": "/nowhere/bern" });
        assert!(from_dependency(&elsewhere).is_err());
    }

    #[test]
    fn the_javascript_host_is_not_the_applications_to_pick() {
        let metadata = |features: Value, kind: Value| {
            json!({ "packages": [{
                "name": "my-core",
                "dependencies": [{ "name": "bern-script", "features": features, "kind": kind }],
            }] })
        };
        assert!(check_script_host(&metadata(json!([]), Value::Null)).is_ok());
        let error = check_script_host(&metadata(json!(["quickjs"]), Value::Null)).unwrap_err();
        assert!(
            error.contains("`my-core`") && error.contains("javascript = true"),
            "{error}"
        );
        assert!(check_script_host(&metadata(json!(["quickjs"]), Value::Null)).is_err());
        // A test has no target to run in.
        assert!(check_script_host(&metadata(json!(["quickjs"]), json!("dev"))).is_ok());
    }

    #[test]
    fn a_patched_bern_is_taken_from_its_checkout() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let manifest = crates.join("bern/Cargo.toml").display().to_string();
        let patched = json!({ "packages": [
            { "name": "serde", "source": "registry+https://github.com/rust-lang/crates.io-index", "manifest_path": "/registry/serde/Cargo.toml" },
            { "name": "bern", "source": null, "manifest_path": manifest },
        ] });
        assert_eq!(checkout_of(&patched), Some(crates.to_path_buf()));
        let declared = json!({ "packages": [
            { "name": "bern", "source": "git+https://github.com/AimesSoft/Bern?rev=abc#abc", "manifest_path": "/git/bern/crates/bern/Cargo.toml" },
        ] });
        assert_eq!(checkout_of(&declared), None);
        let elsewhere = json!({ "packages": [
            { "name": "bern", "source": null, "manifest_path": "/nowhere/crates/bern/Cargo.toml" },
        ] });
        assert_eq!(checkout_of(&elsewhere), None);
    }

    #[test]
    fn this_workspace_uses_its_own_checkout() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let Framework::Path(crates) = detect(&root, "showcase-core").unwrap() else {
            panic!("a path dependency");
        };
        // Compared canonically: Windows spells the same directory with and
        // without the verbatim prefix.
        assert_eq!(
            crates.canonicalize().unwrap(),
            root.join("crates").canonicalize().unwrap()
        );
    }

    #[test]
    fn cargo_version_requirements_match_cli_semver() {
        let v = |s| SemVer::parse(s).unwrap();
        assert_eq!(version_req_matches("*", &v("0.7.1")), Ok(true));
        assert_eq!(version_req_matches("^0.7.1", &v("0.7.1")), Ok(true));
        assert_eq!(version_req_matches("^0.7.1", &v("0.7.4")), Ok(true));
        assert_eq!(version_req_matches("^0.7.1", &v("0.7.0")), Ok(false));
        assert_eq!(version_req_matches("^0.7.1", &v("0.8.0")), Ok(false));
        assert_eq!(version_req_matches("=0.7.1", &v("0.7.1")), Ok(true));
        assert_eq!(version_req_matches("=0.7.1", &v("0.7.2")), Ok(false));
        assert_eq!(version_req_matches("~0.7.1", &v("0.7.9")), Ok(true));
        assert_eq!(version_req_matches("~0.7.1", &v("0.8.0")), Ok(false));
        assert_eq!(version_req_matches("0.7.*", &v("0.7.3")), Ok(true));
        assert_eq!(version_req_matches("0.7.*", &v("0.8.0")), Ok(false));
        assert_eq!(
            version_req_matches(">=0.7.1, <0.7.4", &v("0.7.3")),
            Ok(true)
        );
        assert_eq!(
            version_req_matches(">=0.7.1, <0.7.4", &v("0.7.4")),
            Ok(false)
        );
        assert_eq!(version_req_matches("^0.7.1", &v("0.7.4-rc.1")), Ok(false));
        assert_eq!(
            version_req_matches("^0.7.4-rc.1", &v("0.7.4-rc.2")),
            Ok(true)
        );
    }

    #[test]
    fn registry_version_alignment_pins_to_cli_and_rejects_mismatches() {
        let dir = std::env::temp_dir().join(format!(
            "bern-framework-align-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        // No Cargo.lock yet: `^0.7.1` with CLI 0.7.1 pins glue to `=0.7.1`.
        assert_eq!(
            align_registry_version(&dir, "demo-core", "^0.7.1", "0.7.1").unwrap(),
            Framework::Registry("=0.7.1".into())
        );

        // Incompatible Cargo.toml requirement is rejected immediately.
        let err = align_registry_version(&dir, "demo-core", "=0.7.1", "0.7.4").unwrap_err();
        assert!(
            err.contains("requires `bern` `=0.7.1`") && err.contains("0.7.4"),
            "{err}"
        );
        let err_old_cli = align_registry_version(&dir, "demo-core", "^0.7.4", "0.7.1").unwrap_err();
        assert!(
            err_old_cli.contains("requires `bern` `^0.7.4`") && err_old_cli.contains("0.7.1"),
            "{err_old_cli}"
        );

        // Matching Cargo.lock at 0.7.1 with CLI 0.7.1 succeeds and pins `=0.7.1`.
        std::fs::write(
            dir.join("Cargo.lock"),
            r#"version = 4

[[package]]
name = "bern"
version = "0.7.1"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "demo-core"
version = "0.1.0"
dependencies = [
 "bern",
]
"#,
        )
        .unwrap();
        assert_eq!(
            align_registry_version(&dir, "demo-core", "^0.7.1", "0.7.1").unwrap(),
            Framework::Registry("=0.7.1".into())
        );

        // Mismatched Cargo.lock (0.7.1 locked vs 0.7.4 CLI) fails with an actionable fix.
        let lock_err = align_registry_version(&dir, "demo-core", "^0.7.1", "0.7.4").unwrap_err();
        assert!(
            lock_err.contains("Cargo.lock resolves `bern` 0.7.1")
                && lock_err.contains("--precise 0.7.4"),
            "{lock_err}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
