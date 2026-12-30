//! Recursive loader for multi-file `#[bern::protocol]` modules.
//!
//! Shared by `bern-macros` (macro expansion and cross-module imported types)
//! and `bern-compiler` so every consumer resolves the exact same submodule
//! files, applies the exact same build-module `#[cfg]` selection, and reports
//! diagnostics against the actual subfile.

use crate::build::Modules;
use proc_macro2::Span;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use syn::spanned::Spanned;
use syn::{Attribute, Item, ItemMod, Meta};

/// Maximum submodule nesting depth allowed inside a protocol.
const MAX_DEPTH: usize = 64;

/// A `syn::Error` paired with the source file that produced its span.
#[derive(Debug)]
pub struct FileError {
    /// Absolute path of the file containing the error's span, or `None` when
    /// parsed from an in-memory source string.
    pub path: Option<PathBuf>,
    /// Span in the root module that led to loading `path` (e.g. `mod sub;`),
    /// used by proc macros when reporting errors from loaded subfiles.
    pub anchor: Option<Span>,
    pub error: syn::Error,
}

impl FileError {
    pub fn new(path: Option<PathBuf>, error: syn::Error) -> Self {
        Self {
            path,
            anchor: None,
            error,
        }
    }

    pub fn with_anchor(path: Option<PathBuf>, anchor: Span, error: syn::Error) -> Self {
        Self {
            path,
            anchor: Some(anchor),
            error,
        }
    }

    pub fn into_syn_error(self) -> syn::Error {
        self.error
    }
}

impl From<syn::Error> for FileError {
    fn from(error: syn::Error) -> Self {
        Self::new(None, error)
    }
}

/// Result of recursively loading all external submodules of a protocol module.
#[derive(Clone, Debug)]
pub struct LoadedProtocol {
    /// The protocol module with every external `mod sub;` expanded into an
    /// inline `mod sub { ... }` and with `#[path = ...]` stripped from
    /// loaded/inline submodules.
    pub module: ItemMod,
    /// Every external subfile loaded while expanding this protocol, in load
    /// order (canonicalized, deduplicated).
    pub loaded_files: Vec<PathBuf>,
    /// Maps each submodule's relative path (from the protocol root, e.g.
    /// `["commands", "canvas"]`) to the file it was loaded from.
    pub module_files: BTreeMap<Vec<String>, PathBuf>,
    /// Maps each submodule's relative path to the span of its `mod` declaration
    /// in the root file (or nearest ancestor in the root file).
    pub module_anchors: BTreeMap<Vec<String>, Span>,
}

/// Canonicalize `path` and strip the Windows verbatim prefix (`\\?\`) so paths
/// are consistent for comparisons, diagnostics, and `include_bytes!`.
pub fn canonical_path(path: &Path) -> PathBuf {
    let Ok(canonical) = path.canonicalize() else {
        return normalize_path(path);
    };
    strip_verbatim(canonical)
}

fn strip_verbatim(path: PathBuf) -> PathBuf {
    if cfg!(windows)
        && let Some(rest) = path.to_string_lossy().strip_prefix(r"\\?\")
        && !rest.starts_with(r"UNC\")
    {
        return PathBuf::from(rest);
    }
    path
}

/// Lexically normalize `.` and `..` components without touching the filesystem.
fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(component.as_os_str());
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Base directory where Rust searches for child modules declared inside `file`.
///
/// Follows standard Rust module layout:
/// - `lib.rs`, `main.rs`, `mod.rs` -> parent directory of `file`.
/// - `<stem>.rs` -> `<parent>/<stem>`.
pub fn file_base_dir(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("."));
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if matches!(stem, "lib" | "main" | "mod") {
        parent.to_path_buf()
    } else {
        parent.join(stem)
    }
}

/// Extract and validate `#[path = "..."]` from `attrs`, removing it when found.
pub(crate) fn take_path_attr(attrs: &mut Vec<Attribute>) -> syn::Result<Option<(String, Span)>> {
    let mut found: Option<(String, Span)> = None;
    let mut kept = Vec::with_capacity(attrs.len());
    for attr in std::mem::take(attrs) {
        if attr.path().is_ident("path") {
            let span = attr.span();
            if found.is_some() {
                return Err(syn::Error::new(span, "duplicate `#[path]` attribute"));
            }
            let Meta::NameValue(nv) = &attr.meta else {
                return Err(syn::Error::new(span, "expected `#[path = \"...\"]`"));
            };
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(lit),
                ..
            }) = &nv.value
            else {
                return Err(syn::Error::new(
                    nv.value.span(),
                    "expected `#[path = \"...\"]` with a string literal",
                ));
            };
            let value = lit.value();
            if value.is_empty() {
                return Err(syn::Error::new(
                    lit.span(),
                    "module `#[path]` cannot be empty",
                ));
            }
            let rel = Path::new(&value);
            if rel.is_absolute()
                || rel
                    .components()
                    .any(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
            {
                return Err(syn::Error::new(
                    lit.span(),
                    "module `#[path]` must be a relative path",
                ));
            }
            found = Some((value, lit.span()));
        } else {
            kept.push(attr);
        }
    }
    *attrs = kept;
    Ok(found)
}

struct Loader<'a> {
    modules: &'a Modules,
    /// Canonicalized root source file directory; external submodules cannot
    /// escape outside this boundary.
    boundary_dir: Option<PathBuf>,
    /// Active recursion stack of canonicalized files for cycle detection.
    ancestors: Vec<PathBuf>,
    /// Every external subfile loaded, in load order.
    loaded_files: Vec<PathBuf>,
    module_files: BTreeMap<Vec<String>, PathBuf>,
    module_anchors: BTreeMap<Vec<String>, Span>,
}

impl<'a> Loader<'a> {
    fn display_rel(&self, path: &Path) -> String {
        if let Some(boundary) = &self.boundary_dir
            && let Ok(rel) = path.strip_prefix(boundary)
        {
            return rel.to_string_lossy().replace('\\', "/");
        }
        path.to_string_lossy().replace('\\', "/")
    }

    fn check_within_boundary(
        &self,
        candidate: &Path,
        span: Span,
        current_file: Option<&Path>,
        root_anchor: Span,
    ) -> Result<PathBuf, FileError> {
        let normalized = normalize_path(candidate);
        if let Some(boundary) = &self.boundary_dir {
            if !normalized.starts_with(boundary) {
                return Err(FileError::with_anchor(
                    current_file.map(Path::to_path_buf),
                    root_anchor,
                    syn::Error::new(span, "module path escapes the protocol source directory"),
                ));
            }
            if normalized.exists() {
                let canonical = canonical_path(&normalized);
                if !canonical.starts_with(boundary) {
                    return Err(FileError::with_anchor(
                        current_file.map(Path::to_path_buf),
                        root_anchor,
                        syn::Error::new(span, "module file escapes the protocol source directory"),
                    ));
                }
                return Ok(canonical);
            }
        }
        Ok(normalized)
    }

    fn resolve_external_file(
        &self,
        sub: &ItemMod,
        explicit_path: Option<(String, Span)>,
        current_dir: &Path,
        current_file: Option<&Path>,
        root_anchor: Span,
    ) -> Result<(PathBuf, PathBuf), FileError> {
        let name = sub.ident.to_string();
        if let Some((rel, path_span)) = explicit_path {
            let joined = current_dir.join(&rel);
            let checked =
                self.check_within_boundary(&joined, path_span, current_file, root_anchor)?;
            if !checked.is_file() {
                return Err(FileError::with_anchor(
                    current_file.map(Path::to_path_buf),
                    root_anchor,
                    syn::Error::new(
                        path_span,
                        format!(
                            "file not found for module `{name}` at `{}`",
                            self.display_rel(&checked)
                        ),
                    ),
                ));
            }
            // Rust rule: for a non-inline module with `#[path = "..."]`,
            // child modules are resolved relative to that file's directory.
            let child_dir = checked.parent().unwrap_or(current_dir).to_path_buf();
            return Ok((checked, child_dir));
        }

        let flat = self.check_within_boundary(
            &current_dir.join(format!("{name}.rs")),
            sub.ident.span(),
            current_file,
            root_anchor,
        )?;
        let nested = self.check_within_boundary(
            &current_dir.join(&name).join("mod.rs"),
            sub.ident.span(),
            current_file,
            root_anchor,
        )?;
        match (flat.is_file(), nested.is_file()) {
            (true, true) => Err(FileError::with_anchor(
                current_file.map(Path::to_path_buf),
                root_anchor,
                syn::Error::new(
                    sub.ident.span(),
                    format!(
                        "file for module `{name}` found at both `{}` and `{}`",
                        self.display_rel(&flat),
                        self.display_rel(&nested)
                    ),
                ),
            )),
            (true, false) => {
                let child_dir = current_dir.join(&name);
                Ok((flat, child_dir))
            }
            (false, true) => {
                let child_dir = current_dir.join(&name);
                Ok((nested, child_dir))
            }
            (false, false) => Err(FileError::with_anchor(
                current_file.map(Path::to_path_buf),
                root_anchor,
                syn::Error::new(
                    sub.ident.span(),
                    format!(
                        "file not found for module `{name}`; looked for `{}` and `{}`",
                        self.display_rel(&flat),
                        self.display_rel(&nested)
                    ),
                ),
            )),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn expand_items(
        &mut self,
        items: &mut Vec<Item>,
        current_dir: Option<&Path>,
        current_file: Option<&Path>,
        rel_mod_path: &mut Vec<String>,
        root_anchor: Option<Span>,
        depth: usize,
    ) -> Result<(), FileError> {
        if depth > MAX_DEPTH {
            let span = items.first().map_or_else(Span::call_site, Spanned::span);
            return Err(FileError::with_anchor(
                current_file.map(Path::to_path_buf),
                root_anchor.unwrap_or(span),
                syn::Error::new(span, "protocol submodule nesting exceeds maximum depth"),
            ));
        }
        // Apply build-module `#[cfg(feature = "bern-module-...")]` pruning
        // BEFORE loading external files so disabled submodules are never read.
        self.modules.items(items).map_err(|error| {
            let anchor = root_anchor.unwrap_or_else(|| error.span());
            FileError::with_anchor(current_file.map(Path::to_path_buf), anchor, error)
        })?;

        for item in items.iter_mut() {
            let Item::Mod(sub) = item else {
                continue;
            };
            let this_anchor = root_anchor.unwrap_or_else(|| sub.ident.span());
            let explicit_path = take_path_attr(&mut sub.attrs).map_err(|error| {
                FileError::with_anchor(current_file.map(Path::to_path_buf), this_anchor, error)
            })?;

            // Reject non-module `#[cfg]` / `#[cfg_attr]` on submodules (after
            // `self.modules.items` has already resolved `bern-module-*`).
            for attr in &sub.attrs {
                if attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr") {
                    return Err(FileError::with_anchor(
                        current_file.map(Path::to_path_buf),
                        this_anchor,
                        syn::Error::new(
                            attr.span(),
                            "conditional compilation on protocol submodules is not supported in \
                             this version; the collector cannot match `cfg` conditions reliably",
                        ),
                    ));
                }
            }

            rel_mod_path.push(sub.ident.to_string());
            self.module_anchors
                .insert(rel_mod_path.clone(), this_anchor);

            if let Some((_, children)) = &mut sub.content {
                let child_dir = match (current_dir, explicit_path) {
                    (Some(dir), Some((rel, path_span))) => {
                        let joined = dir.join(&rel);
                        let checked = self.check_within_boundary(
                            &joined,
                            path_span,
                            current_file,
                            this_anchor,
                        )?;
                        Some(checked)
                    }
                    (Some(dir), None) => Some(dir.join(sub.ident.to_string())),
                    (None, _) => None,
                };
                if let Some(file) = current_file {
                    self.module_files
                        .insert(rel_mod_path.clone(), file.to_path_buf());
                }
                self.expand_items(
                    children,
                    child_dir.as_deref(),
                    current_file,
                    rel_mod_path,
                    Some(this_anchor),
                    depth + 1,
                )?;
            } else {
                let Some(dir) = current_dir else {
                    rel_mod_path.pop();
                    return Err(FileError::with_anchor(
                        current_file.map(Path::to_path_buf),
                        this_anchor,
                        syn::Error::new(
                            sub.ident.span(),
                            format!(
                                "cannot resolve external module `{}` without a source file path",
                                sub.ident
                            ),
                        ),
                    ));
                };
                let (target_file, child_dir) =
                    self.resolve_external_file(sub, explicit_path, dir, current_file, this_anchor)?;
                if self.ancestors.contains(&target_file) {
                    rel_mod_path.pop();
                    return Err(FileError::with_anchor(
                        current_file.map(Path::to_path_buf),
                        this_anchor,
                        syn::Error::new(
                            sub.ident.span(),
                            format!(
                                "circular module inclusion: `{}` is already being loaded",
                                self.display_rel(&target_file)
                            ),
                        ),
                    ));
                }
                let text = std::fs::read_to_string(&target_file).map_err(|io_err| {
                    FileError::with_anchor(
                        current_file.map(Path::to_path_buf),
                        this_anchor,
                        syn::Error::new(
                            sub.ident.span(),
                            format!(
                                "cannot read module `{}` at `{}`: {io_err}",
                                sub.ident,
                                target_file.display()
                            ),
                        ),
                    )
                })?;
                let mut parsed = syn::parse_file(&text).map_err(|parse_err| {
                    FileError::with_anchor(Some(target_file.clone()), this_anchor, parse_err)
                })?;
                for attr in &parsed.attrs {
                    if attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr") {
                        return Err(FileError::with_anchor(
                            Some(target_file.clone()),
                            this_anchor,
                            syn::Error::new(
                                attr.span(),
                                "conditional compilation on protocol submodules is not supported \
                                 in this version; the collector cannot match `cfg` conditions \
                                 reliably",
                            ),
                        ));
                    }
                }
                if !self.loaded_files.contains(&target_file) {
                    self.loaded_files.push(target_file.clone());
                }
                self.module_files
                    .insert(rel_mod_path.clone(), target_file.clone());
                self.ancestors.push(target_file.clone());
                let expand_result = self.expand_items(
                    &mut parsed.items,
                    Some(&child_dir),
                    Some(&target_file),
                    rel_mod_path,
                    Some(this_anchor),
                    depth + 1,
                );
                self.ancestors.pop();
                expand_result?;

                sub.attrs.extend(parsed.attrs);
                sub.semi = None;
                sub.content = Some((syn::token::Brace::default(), parsed.items));
            }

            rel_mod_path.pop();
        }
        Ok(())
    }
}

/// Recursively resolve external `mod sub;` items inside a `#[bern::protocol]`
/// module, applying build-module `#[cfg]` selection at every level.
///
/// - `source_file`: path of the file containing the `#[bern::protocol]` module
///   (`None` for in-memory parses without external submodules).
/// - `enclosing_dir`: directory containing `module` when it sits inside outer
///   inline modules; defaults to `file_base_dir(source_file)` when `None`.
pub fn load_protocol_module(
    mut module: ItemMod,
    source_file: Option<&Path>,
    enclosing_dir: Option<&Path>,
    modules: &Modules,
) -> Result<LoadedProtocol, FileError> {
    let canonical_root = source_file.map(canonical_path);
    let boundary_dir = canonical_root
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf);

    let root_explicit_path = take_path_attr(&mut module.attrs)
        .map_err(|error| FileError::new(canonical_root.clone(), error))?;

    let mut loader = Loader {
        modules,
        boundary_dir,
        ancestors: canonical_root.iter().cloned().collect(),
        loaded_files: Vec::new(),
        module_files: BTreeMap::new(),
        module_anchors: BTreeMap::new(),
    };

    let base_dir = match enclosing_dir {
        Some(dir) => Some(canonical_path(dir)),
        None => canonical_root.as_deref().map(file_base_dir),
    };
    let root_mod_dir = match (base_dir.as_deref(), root_explicit_path) {
        (Some(dir), Some((rel, path_span))) => {
            let checked = loader.check_within_boundary(
                &dir.join(&rel),
                path_span,
                canonical_root.as_deref(),
                module.ident.span(),
            )?;
            Some(checked)
        }
        (Some(dir), None) => Some(dir.join(module.ident.to_string())),
        (None, _) => None,
    };

    if let Some((_, items)) = &mut module.content {
        let mut rel_mod_path = Vec::new();
        loader.expand_items(
            items,
            root_mod_dir.as_deref(),
            canonical_root.as_deref(),
            &mut rel_mod_path,
            None,
            0,
        )?;
    }

    Ok(LoadedProtocol {
        module,
        loaded_files: loader.loaded_files,
        module_files: loader.module_files,
        module_anchors: loader.module_anchors,
    })
}
