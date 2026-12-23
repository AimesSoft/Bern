//! Co-located `NativeView` source resolution, validation and l10n linting.
//!
//! Each backend file property on a `NativeView` (`swiftui`, `winui3`,
//! `compose`, `gtk`, `gpui`, `web`) is written relative to the `.rs` file that
//! declares the `NativeView`. This pass resolves those paths on disk, reads
//! their contents into [`ir::native::NativeFileDef`], checks cross-view symbol
//! collisions, and warns on obvious hardcoded user-visible text that bypasses
//! `NativeText(content: tr! { ... })`.

use crate::config::{self, Config};
use bern_ir::{self as ir, SourceLocation, native};
use bern_target_api::Diagnostic;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

struct ResolvedEntry {
    resolved: PathBuf,
    allowed_root: PathBuf,
    owner_source: SourceLocation,
    backend: &'static str,
}

/// Resolve co-located native UI files on every `NativeView` in `components`
/// and `root`, updating each `Prop::NativeFile { path }` to its normalized
/// project-relative path and returning the collected [`ir::native::NativeFileDef`]s.
pub fn resolve_and_lint(
    config: &Config,
    components: &mut [ir::ComponentDef],
    root: Option<&mut ir::Element>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<ir::native::NativeFileDef> {
    let source_map = build_source_map(config);
    let mut files: BTreeMap<String, ir::native::NativeFileDef> = BTreeMap::new();
    let mut entries: BTreeMap<String, ResolvedEntry> = BTreeMap::new();
    let mut declared_entries: BTreeSet<PathBuf> = BTreeSet::new();
    let mut swift_symbols: BTreeMap<String, SourceLocation> = BTreeMap::new();

    for component in components.iter_mut() {
        resolve_in_node(
            &config.dir,
            &source_map,
            &mut component.body,
            &mut files,
            &mut entries,
            &mut declared_entries,
            &mut swift_symbols,
            diagnostics,
        );
    }
    if let Some(root) = root {
        resolve_in_element(
            &config.dir,
            &source_map,
            root,
            &mut files,
            &mut entries,
            &mut declared_entries,
            &mut swift_symbols,
            diagnostics,
        );
    }

    for (normalized, entry) in &entries {
        let companions = discover_companions(&config.dir, entry, &declared_entries, diagnostics);
        if let Some(def) = files.get_mut(normalized) {
            def.companions = companions;
        }
    }

    files.into_values().collect()
}

fn build_source_map(config: &Config) -> BTreeMap<String, (PathBuf, PathBuf)> {
    // display path -> (disk path of .rs file, allowed root directory)
    let mut map = BTreeMap::new();
    for file in &config.ui_sources {
        map.insert(
            file.display.clone(),
            (file.path.clone(), config.dir.clone()),
        );
    }
    for module in &config.modules {
        for file in &module.ui_sources {
            map.insert(
                file.display.clone(),
                (file.path.clone(), config.dir.clone()),
            );
        }
    }
    for manifest in &config.libraries {
        if let Ok(lib) = config::load_library(manifest) {
            for file in lib.sources {
                let display = format!("{}/{}", lib.package.name, file.display);
                map.insert(display, (file.path, lib.dir.clone()));
            }
        }
    }
    map
}

#[allow(clippy::too_many_arguments)]
fn resolve_in_node(
    project_dir: &Path,
    source_map: &BTreeMap<String, (PathBuf, PathBuf)>,
    node: &mut ir::Node,
    files: &mut BTreeMap<String, ir::native::NativeFileDef>,
    entries: &mut BTreeMap<String, ResolvedEntry>,
    declared_entries: &mut BTreeSet<PathBuf>,
    swift_symbols: &mut BTreeMap<String, SourceLocation>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match node {
        ir::Node::Element(element) => resolve_in_element(
            project_dir,
            source_map,
            element,
            files,
            entries,
            declared_entries,
            swift_symbols,
            diagnostics,
        ),
        ir::Node::Component(_) => {}
        ir::Node::If(if_node) => {
            for (_, body) in &mut if_node.branches {
                for child in body {
                    resolve_in_node(
                        project_dir,
                        source_map,
                        child,
                        files,
                        entries,
                        declared_entries,
                        swift_symbols,
                        diagnostics,
                    );
                }
            }
            for child in &mut if_node.otherwise {
                resolve_in_node(
                    project_dir,
                    source_map,
                    child,
                    files,
                    entries,
                    declared_entries,
                    swift_symbols,
                    diagnostics,
                );
            }
        }
        ir::Node::IfLet(if_let) => {
            for child in &mut if_let.then {
                resolve_in_node(
                    project_dir,
                    source_map,
                    child,
                    files,
                    entries,
                    declared_entries,
                    swift_symbols,
                    diagnostics,
                );
            }
            for child in &mut if_let.otherwise {
                resolve_in_node(
                    project_dir,
                    source_map,
                    child,
                    files,
                    entries,
                    declared_entries,
                    swift_symbols,
                    diagnostics,
                );
            }
        }
        ir::Node::Match(m) => {
            for arm in &mut m.arms {
                for child in &mut arm.body {
                    resolve_in_node(
                        project_dir,
                        source_map,
                        child,
                        files,
                        entries,
                        declared_entries,
                        swift_symbols,
                        diagnostics,
                    );
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_in_element(
    project_dir: &Path,
    source_map: &BTreeMap<String, (PathBuf, PathBuf)>,
    element: &mut ir::Element,
    files: &mut BTreeMap<String, ir::native::NativeFileDef>,
    entries: &mut BTreeMap<String, ResolvedEntry>,
    declared_entries: &mut BTreeSet<PathBuf>,
    swift_symbols: &mut BTreeMap<String, SourceLocation>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if element.kind == "NativeView" {
        if let Some(id) = element.id.clone()
            && element.props.contains_key("swiftui")
        {
            let type_name = format!("{}NativeView", native::pascal_ident(&id));
            if let Some(prev) = swift_symbols.insert(type_name.clone(), element.source.clone()) {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "two `NativeView` elements with `swiftui` produce the same Swift view type `{type_name}` (first at {}:{}); use distinct `id` values",
                        prev.file, prev.line
                    ))
                    .at(element.source.clone()),
                );
            }
        }

        let owner_source = element.source.clone();
        for &backend in native::NATIVE_BACKENDS {
            let Some(ir::Prop::NativeFile { path: written }) = element.props.get(backend).cloned()
            else {
                continue;
            };
            let Some((rs_path, allowed_root)) = source_map.get(&owner_source.file) else {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "cannot locate declaring source `{}` on disk to resolve `{backend}: \"{written}\"`",
                        owner_source.file
                    ))
                    .at(owner_source.clone()),
                );
                continue;
            };
            let Some(rs_dir) = rs_path.parent() else {
                continue;
            };
            let Some(resolved) = resolve_relative(rs_dir, &written, allowed_root) else {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "`{backend}: \"{written}\"` must be a relative path inside the project"
                    ))
                    .at(owner_source.clone()),
                );
                continue;
            };
            let source = match std::fs::read_to_string(&resolved) {
                Ok(text) => text,
                Err(error) => {
                    diagnostics.push(
                        Diagnostic::error(format!(
                            "cannot read native view file `{written}` (resolved to {}): {error}",
                            resolved.display()
                        ))
                        .at(owner_source.clone()),
                    );
                    continue;
                }
            };
            let normalized =
                normalize_path(project_dir, allowed_root, &resolved, &owner_source.file);
            element.props.insert(
                backend.to_string(),
                ir::Prop::NativeFile {
                    path: normalized.clone(),
                },
            );
            declared_entries.insert(resolved.clone());
            if !files.contains_key(&normalized) {
                lint_hardcoded_text(backend, &normalized, &source, diagnostics);
                entries.insert(
                    normalized.clone(),
                    ResolvedEntry {
                        resolved,
                        allowed_root: allowed_root.clone(),
                        owner_source: owner_source.clone(),
                        backend,
                    },
                );
                files.insert(
                    normalized.clone(),
                    ir::native::NativeFileDef {
                        path: normalized,
                        backend: backend.to_string(),
                        source,
                        companions: Vec::new(),
                    },
                );
            }
        }
    }

    for child in &mut element.children {
        resolve_in_node(
            project_dir,
            source_map,
            child,
            files,
            entries,
            declared_entries,
            swift_symbols,
            diagnostics,
        );
    }
}

fn discover_companions(
    project_dir: &Path,
    entry: &ResolvedEntry,
    declared_entries: &BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<ir::native::NativeCompanionFile> {
    let Some(entry_dir) = entry.resolved.parent() else {
        return Vec::new();
    };
    let Some(file_name) = entry.resolved.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };
    let exts = native::backend_companion_extensions(entry.backend);
    if exts.is_empty() {
        return Vec::new();
    }
    let canonical_root = entry
        .allowed_root
        .canonicalize()
        .unwrap_or_else(|_| entry.allowed_root.clone());

    let mut companions = Vec::new();
    let mut visited_dirs = BTreeSet::new();

    if is_dedicated_dir_entry(file_name, entry.backend) {
        // Rule B: dedicated directory entry (`mod.<backend>.<ext>`, `index.<backend>.<ext>`,
        // or `entry.<backend>.<ext>`): recursively collect matching companion files in the
        // entry directory, skipping declared entries and files belonging to other backends.
        collect_companions_in_dir(
            project_dir,
            entry,
            &canonical_root,
            entry_dir,
            "",
            exts,
            true,
            declared_entries,
            &mut visited_dirs,
            &mut companions,
            diagnostics,
        );
    } else if let Some(stem) = entry.resolved.file_stem().and_then(|s| s.to_str()) {
        // Rule A: sibling companion subdirectory `<dir>/<stem>/` (e.g. `canvas.gtk/`
        // alongside `canvas.gtk.rs`).
        let companion_dir = entry_dir.join(stem);
        if companion_dir.is_dir() {
            collect_companions_in_dir(
                project_dir,
                entry,
                &canonical_root,
                &companion_dir,
                stem,
                exts,
                false,
                declared_entries,
                &mut visited_dirs,
                &mut companions,
                diagnostics,
            );
        }
    }

    companions.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    companions
}

#[allow(clippy::too_many_arguments)]
fn collect_companions_in_dir(
    project_dir: &Path,
    entry: &ResolvedEntry,
    canonical_root: &Path,
    dir: &Path,
    rel_prefix: &str,
    exts: &[&str],
    skip_other_backends: bool,
    declared_entries: &BTreeSet<PathBuf>,
    visited_dirs: &mut BTreeSet<PathBuf>,
    companions: &mut Vec<ir::native::NativeCompanionFile>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let canonical_dir = match dir.canonicalize() {
        Ok(path) => path,
        Err(error) => {
            diagnostics.push(
                Diagnostic::error(format!(
                    "cannot resolve native companion directory `{}`: {error}",
                    dir.display()
                ))
                .at(entry.owner_source.clone()),
            );
            return;
        }
    };
    if !canonical_dir.starts_with(canonical_root) {
        diagnostics.push(
            Diagnostic::error(format!(
                "native companion directory `{}` must stay inside the project",
                dir.display()
            ))
            .at(entry.owner_source.clone()),
        );
        return;
    }
    if !visited_dirs.insert(canonical_dir) {
        return;
    }

    let mut dir_entries: Vec<_> = match std::fs::read_dir(dir) {
        Ok(read) => read.filter_map(Result::ok).collect(),
        Err(error) => {
            diagnostics.push(
                Diagnostic::error(format!(
                    "cannot read native companion directory `{}`: {error}",
                    dir.display()
                ))
                .at(entry.owner_source.clone()),
            );
            return;
        }
    };
    dir_entries.sort_by_key(|item| item.file_name());

    for item in dir_entries {
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let child_path = item.path();
        let rel_path = if rel_prefix.is_empty() {
            name.clone()
        } else {
            format!("{rel_prefix}/{name}")
        };

        let meta = match std::fs::metadata(&child_path) {
            Ok(meta) => meta,
            Err(error) => {
                // Report unreadable/broken symlink only when it looks like a companion file or dir.
                if matches_companion_ext(&name, exts)
                    && !(skip_other_backends && has_other_backend_marker(&name, entry.backend))
                {
                    diagnostics.push(
                        Diagnostic::error(format!(
                            "cannot read native companion file `{rel_path}` ({}): {error}",
                            child_path.display()
                        ))
                        .at(entry.owner_source.clone()),
                    );
                }
                continue;
            }
        };

        if meta.is_dir() {
            if skip_other_backends && has_other_backend_dir_suffix(&name, entry.backend) {
                continue;
            }
            collect_companions_in_dir(
                project_dir,
                entry,
                canonical_root,
                &child_path,
                &rel_path,
                exts,
                skip_other_backends,
                declared_entries,
                visited_dirs,
                companions,
                diagnostics,
            );
            continue;
        }

        if !meta.is_file() || !matches_companion_ext(&name, exts) {
            continue;
        }
        if skip_other_backends && has_other_backend_marker(&name, entry.backend) {
            continue;
        }

        let canonical_file = match child_path.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "cannot resolve native companion file `{rel_path}` ({}): {error}",
                        child_path.display()
                    ))
                    .at(entry.owner_source.clone()),
                );
                continue;
            }
        };
        if !canonical_file.starts_with(canonical_root) {
            diagnostics.push(
                Diagnostic::error(format!(
                    "native companion file `{rel_path}` must stay inside the project"
                ))
                .at(entry.owner_source.clone()),
            );
            continue;
        }
        if declared_entries.contains(&canonical_file) {
            continue;
        }

        let normalized = normalize_path(
            project_dir,
            &entry.allowed_root,
            &canonical_file,
            &entry.owner_source.file,
        );
        let source = match std::fs::read_to_string(&canonical_file) {
            Ok(text) => text,
            Err(error) => {
                diagnostics.push(
                    Diagnostic::error(format!(
                        "cannot read native companion file `{normalized}` (resolved to {}): {error}",
                        canonical_file.display()
                    ))
                    .at(entry.owner_source.clone()),
                );
                continue;
            }
        };
        lint_hardcoded_text(entry.backend, &normalized, &source, diagnostics);
        companions.push(ir::native::NativeCompanionFile {
            path: normalized,
            rel_path,
            source,
        });
    }
}

fn is_dedicated_dir_entry(file_name: &str, backend: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    let exts = native::backend_extensions(backend);
    for prefix in ["mod", "index", "entry"] {
        let head = format!("{prefix}.{backend}");
        if let Some(rest) = lower.strip_prefix(&head)
            && exts.contains(&rest)
        {
            return true;
        }
    }
    false
}

fn matches_companion_ext(file_name: &str, exts: &[&str]) -> bool {
    let lower = file_name.to_ascii_lowercase();
    exts.iter().any(|ext| lower.ends_with(ext))
}

fn has_other_backend_marker(file_name: &str, backend: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    let segments: Vec<&str> = lower.split('.').collect();
    if segments.len() < 3 {
        return false;
    }
    segments[1..segments.len() - 1]
        .iter()
        .any(|seg| *seg != backend && native::NATIVE_BACKENDS.contains(seg))
}

fn has_other_backend_dir_suffix(dir_name: &str, backend: &str) -> bool {
    let lower = dir_name.to_ascii_lowercase();
    native::NATIVE_BACKENDS
        .iter()
        .any(|&other| other != backend && lower.ends_with(&format!(".{other}")))
}

fn resolve_relative(base_dir: &Path, written: &str, allowed_root: &Path) -> Option<PathBuf> {
    let rel = Path::new(written);
    if rel.is_absolute() {
        return None;
    }
    let mut joined = base_dir.to_path_buf();
    for comp in rel.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => joined.push(part),
            Component::ParentDir => {
                if !joined.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    let root = allowed_root
        .canonicalize()
        .unwrap_or_else(|_| allowed_root.to_path_buf());
    let candidate = joined.canonicalize().unwrap_or(joined);
    if !candidate.starts_with(&root) {
        return None;
    }
    Some(candidate)
}

fn normalize_path(
    project_dir: &Path,
    allowed_root: &Path,
    resolved: &Path,
    owner_display: &str,
) -> String {
    let project_root = project_dir
        .canonicalize()
        .unwrap_or_else(|_| project_dir.to_path_buf());
    if let Ok(rel) = resolved.strip_prefix(&project_root) {
        return path_to_slash(rel);
    }
    let lib_root = allowed_root
        .canonicalize()
        .unwrap_or_else(|_| allowed_root.to_path_buf());
    if let Ok(rel) = resolved.strip_prefix(&lib_root) {
        let prefix = owner_display.split('/').next().unwrap_or("library");
        return format!("{prefix}/{}", path_to_slash(rel));
    }
    path_to_slash(resolved)
}

fn path_to_slash(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Lightweight heuristic lint catching obvious hardcoded user-visible text
/// literals in co-located native files. Suppress a line with `bern-ignore-l10n`.
pub fn lint_hardcoded_text(
    backend: &str,
    path: &str,
    source: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let patterns: &[&str] = match backend {
        "swiftui" => &["Text(\"", "Label(\""],
        "winui3" => &[
            ".Text(L\"",
            ".Header(winrt::box_value(L\"",
            ".Header(box_value(L\"",
            ".Content(winrt::box_value(L\"",
            ".Content(box_value(L\"",
        ],
        "compose" => &["Text(\"", "Text(text = \""],
        "gtk" => &["Label::new(Some(\"", ".set_label(\"", ".set_text(\""],
        "qt" => &[
            "text: \"",
            "title: \"",
            "placeholderText: \"",
            ".setText(QStringLiteral(\"",
            ".setTitle(QStringLiteral(\"",
        ],
        "gpui" => &[".child(\""],
        "web" => &[
            ".textContent = \"",
            ".textContent = '",
            ".innerText = \"",
            ".innerText = '",
        ],
        _ => &[],
    };
    if patterns.is_empty() {
        return;
    }

    let mut reported = BTreeSet::new();
    for (idx, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
            || line.contains("bern-ignore-l10n")
        {
            continue;
        }
        for &pat in patterns {
            let Some(pos) = line.find(pat) else {
                continue;
            };
            let quote = pat.chars().last().unwrap_or('"');
            let rest = &line[pos + pat.len()..];
            let Some(lit) = extract_literal(rest, quote) else {
                continue;
            };
            if !looks_like_human_text(&lit) {
                continue;
            }
            let line_no = idx as u32 + 1;
            if reported.insert((line_no, lit.clone())) {
                diagnostics.push(
                    Diagnostic::warning(format!(
                        "hardcoded display text \"{lit}\" in native `{backend}` view; pass localized strings from Rust via `NativeText(name: ..., content: tr! {{ ... }})` (or suppress with `// bern-ignore-l10n`)"
                    ))
                    .at(SourceLocation {
                        file: path.to_string(),
                        line: line_no,
                        column: pos as u32 + 1,
                    }),
                );
            }
        }
    }
}

fn extract_literal(rest: &str, quote: char) -> Option<String> {
    let mut out = String::new();
    let mut escaped = false;
    for ch in rest.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == quote {
            return Some(out);
        }
        out.push(ch);
    }
    None
}

fn looks_like_human_text(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    // Swift string interpolation / JS template-like placeholders with only variables
    if trimmed.starts_with("\\(") && trimmed.ends_with(')') {
        return false;
    }
    // Purely numeric, punctuation or symbols (e.g. "%", "—", "100") are fine.
    trimmed.chars().any(char::is_alphabetic)
}

/// Reserved identifiers across Swift, C++, Kotlin, Rust and JS that cannot be
/// used as `NativeValue`/`NativeText`/`NativeDraft` names or entry ids.
pub fn is_reserved_native_ident(name: &str) -> bool {
    matches!(
        name,
        "props"
            | "actions"
            | "theme"
            | "effect"
            | "on_cleanup"
            | "self"
            | "Self"
            | "super"
            | "crate"
            | "fn"
            | "let"
            | "mut"
            | "type"
            | "match"
            | "if"
            | "else"
            | "for"
            | "while"
            | "loop"
            | "return"
            | "in"
            | "class"
            | "struct"
            | "enum"
            | "var"
            | "val"
            | "fun"
            | "func"
            | "const"
            | "static"
            | "public"
            | "private"
            | "default"
            | "switch"
            | "case"
            | "new"
            | "delete"
            | "this"
            | "null"
            | "true"
            | "false"
            | "void"
            | "int"
            | "double"
            | "bool"
            | "string"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Package, SourceFile};
    use bern_ir::{ComponentDef, Element, Node, Prop, ThemeMode};

    fn make_test_dir(tag: &str) -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "bern-native-test-{tag}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap_or(dir)
    }

    fn write_file(dir: &Path, rel: &str, contents: &[u8]) {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, contents).unwrap();
    }

    fn test_config(dir: &Path, ui_display: &str) -> Config {
        Config {
            dir: dir.to_path_buf(),
            app_id: "demo".into(),
            bundle_id: "dev.bern.demo".into(),
            version: "0.1.0".into(),
            name: BTreeMap::from([("en".into(), "Demo".into())]),
            icon: None,
            platform_icons: BTreeMap::new(),
            dark_icon: None,
            dark_platform_icons: BTreeMap::new(),
            titlebar_icon: None,
            dark_titlebar_icon: None,
            alternate_icons: BTreeMap::new(),
            publisher: None,
            files_folder: false,
            cleartext_http: false,
            background_audio: false,
            overlays: false,
            photos: false,
            local_network: false,
            opens: Vec::new(),
            languages: vec!["en".into()],
            default_language: "en".into(),
            strict: true,
            theme_mode: ThemeMode::System,
            brand_seed: None,
            dynamic_color: false,
            protocol_package: Package {
                name: "demo-protocol".into(),
                dir: dir.join("protocol"),
            },
            protocol_source: SourceFile {
                display: "protocol/src/lib.rs".into(),
                path: dir.join("protocol/src/lib.rs"),
                module: vec![],
            },
            engine_package: Package {
                name: "demo-engine".into(),
                dir: dir.join("engine"),
            },
            engine_type: "demo_engine::Engine".into(),
            ui_package: Package {
                name: "demo-ui".into(),
                dir: dir.join("ui"),
            },
            ui_sources: vec![SourceFile {
                display: ui_display.into(),
                path: dir.join(ui_display),
                module: vec![],
            }],
            root: "app".into(),
            targets: Vec::new(),
            kits: BTreeMap::new(),
            libraries: Vec::new(),
            modules: Vec::new(),
            build_modules: bern_syntax::build::Modules::default(),
            contributes: BTreeMap::new(),
            resources: Vec::new(),
            layouts: None,
        }
    }

    fn native_view_component(ui_display: &str, id: &str, files: &[(&str, &str)]) -> ComponentDef {
        let mut props = BTreeMap::new();
        for &(backend, path) in files {
            props.insert(
                backend.to_string(),
                Prop::NativeFile {
                    path: path.to_string(),
                },
            );
        }
        let loc = SourceLocation {
            file: ui_display.to_string(),
            line: 10,
            column: 5,
        };
        ComponentDef {
            name: format!("host_{id}"),
            module: vec!["demo_ui".into()],
            params: vec![],
            body: Node::Element(Element {
                kind: "NativeView".into(),
                id: Some(id.into()),
                path: "0".into(),
                props,
                children: vec![],
                template: None,
                skeleton: None,
                action: None,
                source: loc.clone(),
            }),
            source: loc,
            cached: false,
        }
    }

    #[test]
    fn rule_a_discovers_companion_subdir_and_skips_flat_siblings() {
        let dir = make_test_dir("rule-a");
        let ui_display = "ui/src/lib.rs";
        write_file(&dir, ui_display, b"// ui\n");
        write_file(&dir, "ui/src/native/canvas.gtk.rs", b"// entry\n");
        write_file(
            &dir,
            "ui/src/native/canvas.gtk/mip.rs",
            b"pub fn mip() {}\n",
        );
        write_file(
            &dir,
            "ui/src/native/canvas.gtk/sub/gl.rs",
            b"pub fn gl() {}\n",
        );
        // Should be ignored: hidden file, hidden dir, non-matching extension.
        write_file(&dir, "ui/src/native/canvas.gtk/.hidden.rs", b"// hidden\n");
        write_file(
            &dir,
            "ui/src/native/canvas.gtk/.cache/tmp.rs",
            b"// hidden dir\n",
        );
        write_file(&dir, "ui/src/native/canvas.gtk/notes.txt", b"readme\n");
        // Flat siblings in the same directory must NOT be picked up.
        write_file(&dir, "ui/src/native/sibling.rs", b"// flat sibling\n");
        write_file(&dir, "ui/src/native/other.gtk.rs", b"// other entry\n");

        let config = test_config(&dir, ui_display);
        let mut components = vec![native_view_component(
            ui_display,
            "canvas",
            &[("gtk", "native/canvas.gtk.rs")],
        )];
        let mut diagnostics = Vec::new();
        let resolved = resolve_and_lint(&config, &mut components, None, &mut diagnostics);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(resolved.len(), 1);
        let def = &resolved[0];
        assert_eq!(def.path, "ui/src/native/canvas.gtk.rs");
        let rels: Vec<&str> = def.companions.iter().map(|c| c.rel_path.as_str()).collect();
        let paths: Vec<&str> = def.companions.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(rels, vec!["canvas.gtk/mip.rs", "canvas.gtk/sub/gl.rs"]);
        assert_eq!(
            paths,
            vec![
                "ui/src/native/canvas.gtk/mip.rs",
                "ui/src/native/canvas.gtk/sub/gl.rs"
            ]
        );
    }

    #[test]
    fn rule_b_discovers_dedicated_dir_and_skips_other_backends_and_declared_entries() {
        let dir = make_test_dir("rule-b");
        let ui_display = "ui/src/lib.rs";
        write_file(&dir, ui_display, b"// ui\n");
        // Dedicated dir shared across backends.
        write_file(&dir, "ui/src/native/canvas/mod.gtk.rs", b"// gtk entry\n");
        write_file(&dir, "ui/src/native/canvas/mip.rs", b"pub fn mip() {}\n");
        write_file(&dir, "ui/src/native/canvas/sub/gl.rs", b"pub fn gl() {}\n");
        write_file(
            &dir,
            "ui/src/native/canvas/extra.gtk.rs",
            b"pub fn extra() {}\n",
        );
        // Other backend files and directories must be skipped for gtk.
        write_file(&dir, "ui/src/native/canvas/mod.gpui.rs", b"// gpui entry\n");
        write_file(
            &dir,
            "ui/src/native/canvas/helper.gpui.rs",
            b"// gpui helper\n",
        );
        write_file(
            &dir,
            "ui/src/native/canvas/sub.gpui/shader.rs",
            b"// gpui subdir\n",
        );
        write_file(
            &dir,
            "ui/src/native/canvas/view.swiftui.swift",
            b"// swiftui\n",
        );
        // Another NativeView entry inside the same directory must not become a companion.
        write_file(
            &dir,
            "ui/src/native/canvas/secondary.rs",
            b"// second declared entry\n",
        );
        // Hidden files must be skipped.
        write_file(&dir, "ui/src/native/canvas/.secret.rs", b"// hidden\n");

        let config = test_config(&dir, ui_display);
        let mut components = vec![
            native_view_component(
                ui_display,
                "canvas",
                &[
                    ("gtk", "native/canvas/mod.gtk.rs"),
                    ("gpui", "native/canvas/mod.gpui.rs"),
                ],
            ),
            native_view_component(
                ui_display,
                "secondary",
                &[("gtk", "native/canvas/secondary.rs")],
            ),
        ];
        let mut diagnostics = Vec::new();
        let resolved = resolve_and_lint(&config, &mut components, None, &mut diagnostics);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let gtk_def = resolved
            .iter()
            .find(|f| f.path == "ui/src/native/canvas/mod.gtk.rs")
            .unwrap();
        let gtk_rels: Vec<&str> = gtk_def
            .companions
            .iter()
            .map(|c| c.rel_path.as_str())
            .collect();
        assert_eq!(gtk_rels, vec!["extra.gtk.rs", "mip.rs", "sub/gl.rs"]);

        let gpui_def = resolved
            .iter()
            .find(|f| f.path == "ui/src/native/canvas/mod.gpui.rs")
            .unwrap();
        let gpui_rels: Vec<&str> = gpui_def
            .companions
            .iter()
            .map(|c| c.rel_path.as_str())
            .collect();
        assert_eq!(
            gpui_rels,
            vec![
                "helper.gpui.rs",
                "mip.rs",
                "sub.gpui/shader.rs",
                "sub/gl.rs"
            ]
        );

        // Flat entry `secondary.rs` has no `secondary/` subdir, so no companions.
        let secondary_def = resolved
            .iter()
            .find(|f| f.path == "ui/src/native/canvas/secondary.rs")
            .unwrap();
        assert!(secondary_def.companions.is_empty());
    }

    #[test]
    fn rule_b_supports_index_and_entry_and_backend_companion_extensions() {
        let dir = make_test_dir("rule-b-exts");
        let ui_display = "ui/src/lib.rs";
        write_file(&dir, ui_display, b"// ui\n");

        // Web with `index.web.js` + `.mjs` + `.css`
        write_file(&dir, "ui/src/web_view/index.web.js", b"export {};\n");
        write_file(&dir, "ui/src/web_view/util.mjs", b"export const x = 1;\n");
        write_file(&dir, "ui/src/web_view/style.css", b".canvas {}\n");

        // WinUI3 with `entry.winui3.cpp` + `.h` + `.hpp` + `.inl`
        write_file(&dir, "ui/src/win_view/entry.winui3.cpp", b"// cpp\n");
        write_file(&dir, "ui/src/win_view/state.h", b"// h\n");
        write_file(&dir, "ui/src/win_view/math.hpp", b"// hpp\n");
        write_file(&dir, "ui/src/win_view/render.inl", b"// inl\n");

        let config = test_config(&dir, ui_display);
        let mut components = vec![native_view_component(
            ui_display,
            "surface",
            &[
                ("web", "web_view/index.web.js"),
                ("winui3", "win_view/entry.winui3.cpp"),
            ],
        )];
        let mut diagnostics = Vec::new();
        let resolved = resolve_and_lint(&config, &mut components, None, &mut diagnostics);
        let _ = std::fs::remove_dir_all(&dir);

        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let web_def = resolved.iter().find(|f| f.backend == "web").unwrap();
        let web_rels: Vec<&str> = web_def
            .companions
            .iter()
            .map(|c| c.rel_path.as_str())
            .collect();
        assert_eq!(web_rels, vec!["style.css", "util.mjs"]);

        let win_def = resolved.iter().find(|f| f.backend == "winui3").unwrap();
        let win_rels: Vec<&str> = win_def
            .companions
            .iter()
            .map(|c| c.rel_path.as_str())
            .collect();
        assert_eq!(win_rels, vec!["math.hpp", "render.inl", "state.h"]);
    }

    #[test]
    fn companions_run_l10n_lint_and_report_invalid_utf8() {
        let dir = make_test_dir("lint-utf8");
        let ui_display = "ui/src/lib.rs";
        write_file(&dir, ui_display, b"// ui\n");
        write_file(&dir, "ui/src/native/panel.gtk.rs", b"// entry\n");
        write_file(
            &dir,
            "ui/src/native/panel.gtk/label.rs",
            b"let _ = Label::new(Some(\"Hardcoded Title\"));\n",
        );
        write_file(&dir, "ui/src/native/panel.gtk/bad.rs", &[0xff, 0xfe]);

        let config = test_config(&dir, ui_display);
        let mut components = vec![native_view_component(
            ui_display,
            "panel",
            &[("gtk", "native/panel.gtk.rs")],
        )];
        let mut diagnostics = Vec::new();
        let resolved = resolve_and_lint(&config, &mut components, None, &mut diagnostics);
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].companions.len(), 1);
        assert!(
            diagnostics
                .iter()
                .any(|d| !d.is_error() && d.message.contains("Hardcoded Title")),
            "expected l10n warning on companion: {diagnostics:?}"
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.is_error() && d.message.contains("cannot read native companion file")),
            "expected UTF-8 read error on companion: {diagnostics:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn companion_symlink_escaping_project_root_is_rejected() {
        let outside = make_test_dir("outside");
        write_file(&outside, "secret.rs", b"pub fn leaked() {}\n");

        let dir = make_test_dir("symlink");
        let ui_display = "ui/src/lib.rs";
        write_file(&dir, ui_display, b"// ui\n");
        write_file(&dir, "ui/src/native/canvas.gtk.rs", b"// entry\n");
        let comp_dir = dir.join("ui/src/native/canvas.gtk");
        std::fs::create_dir_all(&comp_dir).unwrap();
        std::os::unix::fs::symlink(outside.join("secret.rs"), comp_dir.join("escape.rs")).unwrap();

        let config = test_config(&dir, ui_display);
        let mut components = vec![native_view_component(
            ui_display,
            "canvas",
            &[("gtk", "native/canvas.gtk.rs")],
        )];
        let mut diagnostics = Vec::new();
        let resolved = resolve_and_lint(&config, &mut components, None, &mut diagnostics);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);

        assert_eq!(resolved.len(), 1);
        assert!(resolved[0].companions.is_empty());
        assert!(
            diagnostics
                .iter()
                .any(|d| d.is_error() && d.message.contains("must stay inside the project")),
            "expected escape error: {diagnostics:?}"
        );
    }
}
